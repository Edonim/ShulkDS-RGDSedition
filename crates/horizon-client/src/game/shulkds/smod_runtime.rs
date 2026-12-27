//! ShulkDS `.smod` scripting & WebAssembly runtime bridge (`horizon-smod-runtime`).
//!
//! Coordinates a single process-wide [`SmodHost`] shared cleanly between the
//! integrated server thread (`serving = true`, authoritative world/gameplay events)
//! and the client window thread (`remote = Some(...)`, 60-120fps HUD/screen/bottom-tab
//! rendering and touch/controller input).

use super::{Game, Mapping};
use crate::game::creatures::section_steps;
use horizon_client::{
    effects::EffectInstance,
    items::ItemStack,
    particles::{ParticleOptions, ParticleType},
    text::Text,
};
use horizon_client_core::potions;
use horizon_client_input::gamepad::Rumble;
use horizon_core::geometry::Vec3;
use horizon_gameplay::dim::Dim;
use horizon_smod_runtime::{SmodAction, SmodContext, SmodEvent, SmodRuntime, UiRegistry};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{
        Mutex, OnceLock, PoisonError, RwLock,
        atomic::{AtomicU64, Ordering},
    },
};

/// Owned event queued from the client window thread (UI taps, radial slices, controller
/// bindings) to run on the authoritative server thread.
#[derive(Clone, Debug)]
pub(in crate::game) enum OwnedSmodEvent {
    UiAction {
        mod_id: String,
        action: String,
        value: Option<String>,
    },
    ControllerAction {
        mod_id: String,
        action: String,
    },
}

struct SmodHost {
    runtime: Mutex<SmodRuntime>,
    ui_snapshot: RwLock<UiRegistry>,
    ui_gen: AtomicU64,
    active_world: Mutex<Option<String>>,
    active_smods: Mutex<BTreeSet<String>>,
    pending_server_events: Mutex<Vec<OwnedSmodEvent>>,
    pending_server_actions: Mutex<Vec<SmodAction>>,
    pending_client_actions: Mutex<Vec<SmodAction>>,
}

impl Default for SmodHost {
    fn default() -> Self {
        Self {
            runtime: Mutex::new(SmodRuntime::new()),
            ui_snapshot: RwLock::new(UiRegistry::default()),
            ui_gen: AtomicU64::new(0),
            active_world: Mutex::new(None),
            active_smods: Mutex::new(BTreeSet::new()),
            pending_server_events: Mutex::new(Vec::new()),
            pending_server_actions: Mutex::new(Vec::new()),
            pending_client_actions: Mutex::new(Vec::new()),
        }
    }
}

fn host() -> &'static SmodHost {
    static HOST: OnceLock<SmodHost> = OnceLock::new();
    HOST.get_or_init(SmodHost::default)
}

fn publish_ui_snapshot(snap: UiRegistry) {
    let h = host();
    *h.ui_snapshot
        .write()
        .unwrap_or_else(PoisonError::into_inner) = snap;
    h.ui_gen.fetch_add(1, Ordering::Relaxed);
}

/// Monotonic revision counter incremented whenever `.smod` UI state changes.
pub(in crate::game) fn ui_generation() -> u64 {
    host().ui_gen.load(Ordering::Relaxed)
}

fn world_storage_dir(game_dir: &Path, world_folder: Option<&str>) -> PathBuf {
    if let Some(folder) = world_folder
        && !folder.is_empty()
    {
        return std::env::current_dir()
            .unwrap_or_else(|_| game_dir.to_path_buf())
            .join("saves")
            .join(folder)
            .join("smod-data");
    }
    game_dir.join("smod-data")
}

/// Snapshot of the live `.smod` UI registry (HUD overlays, bottom-screen tabs,
/// active modal screen, radial entries, controller actions) for client rendering.
pub(in crate::game) fn ui_snapshot() -> UiRegistry {
    host()
        .ui_snapshot
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Whether any `.smod` Lua script, Wasm module, or custom UI entry is currently loaded.
pub(in crate::game) fn has_active_mods() -> bool {
    let h = host();
    let active = !h
        .active_smods
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .is_empty();
    if active {
        return true;
    }
    !h.ui_snapshot
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .is_empty()
}

/// Load (or reload) `.smod` Lua scripts, Wasm modules, and declarative UI files for
/// `world_folder` and `smod_ids`.
pub(in crate::game) fn load_for_world(
    game_dir: &Path,
    world_folder: Option<&str>,
    smod_ids: &BTreeSet<String>,
) {
    let h = host();
    *h.active_world
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = world_folder.map(str::to_owned);
    *h.active_smods
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = smod_ids.clone();
    h.pending_server_events
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    h.pending_server_actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    h.pending_client_actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();

    if smod_ids.is_empty() {
        let mut rt = h.runtime.lock().unwrap_or_else(PoisonError::into_inner);
        rt.unload();
        publish_ui_snapshot(UiRegistry::default());
        return;
    }

    let data_dir = world_storage_dir(game_dir, world_folder);
    let mut rt = h.runtime.lock().unwrap_or_else(PoisonError::into_inner);
    let actions = rt.load_for_world(game_dir, smod_ids, Some(data_dir));
    for err in &rt.errors {
        log::warn!("ShulkDS smod runtime: {err}");
    }
    let snap = rt.ui.clone();
    drop(rt);

    publish_ui_snapshot(snap);
    if !actions.is_empty() {
        h.pending_server_actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(actions);
    }
    log::info!(
        "ShulkDS smod runtime: ready for world {:?} ({} smod(s) selected)",
        world_folder,
        smod_ids.len()
    );
}

/// Hot-reload all active `.smod` scripts, Wasm modules, and declarative UI files in place.
pub(in crate::game) fn reload_hot(game_dir: &Path) -> Result<(usize, usize, usize), String> {
    let h = host();
    let world_folder = h
        .active_world
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let smod_ids = h
        .active_smods
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    if smod_ids.is_empty() {
        return Ok((0, 0, 0));
    }
    let data_dir = world_storage_dir(game_dir, world_folder.as_deref());
    let mut rt = h.runtime.lock().unwrap_or_else(PoisonError::into_inner);
    let actions = rt.load_for_world(game_dir, &smod_ids, Some(data_dir));
    let errors = rt.errors.clone();
    let counts = (
        rt.lua_mod_count(),
        rt.wasm_mod_count(),
        rt.ui.bottom_tabs.len() + rt.ui.huds.len(),
    );
    let snap = rt.ui.clone();
    drop(rt);

    publish_ui_snapshot(snap);
    if !actions.is_empty() {
        h.pending_server_actions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(actions);
    }
    if !errors.is_empty() {
        return Err(errors.join("; "));
    }
    Ok(counts)
}

/// Flush storage and unload all `.smod` VMs and custom UI (called on world exit).
pub(in crate::game) fn unload() {
    let h = host();
    *h.active_world
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = None;
    h.active_smods
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    h.pending_server_events
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    h.pending_server_actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    h.pending_client_actions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
    let mut rt = h.runtime.lock().unwrap_or_else(PoisonError::into_inner);
    rt.unload();
    publish_ui_snapshot(UiRegistry::default());
}

/// Flush any dirty `.smod` persistent storage files to disk.
pub(in crate::game) fn flush_storage() {
    let mut rt = host()
        .runtime
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    rt.flush_storage();
}

/// Close the currently open `.smod` modal screen immediately on the UI snapshot.
pub(in crate::game) fn close_active_screen() {
    let h = host();
    {
        let mut rt = h.runtime.lock().unwrap_or_else(PoisonError::into_inner);
        rt.ui.close_screen();
    }
    h.ui_snapshot
        .write()
        .unwrap_or_else(PoisonError::into_inner)
        .close_screen();
    h.ui_gen.fetch_add(1, Ordering::Relaxed);
}

impl Game<'_> {
    fn smod_context(&self) -> SmodContext {
        let (pos, health, max_health, food) = match self.player.as_ref() {
            Some(p) => (
                [p.position.x, p.position.y, p.position.z],
                p.health.health(),
                20.0_f32,
                p.health.food.food,
            ),
            None => ([0.0; 3], 20.0, 20.0, 20),
        };
        let held = self.held();
        let dimension = match &self.dim {
            Dim::Overworld => "minecraft:overworld".to_owned(),
            Dim::Nether => "minecraft:the_nether".to_owned(),
            Dim::End => "minecraft:the_end".to_owned(),
            Dim::Extra(k) => format!("{k:?}"),
        };
        let world_name = host()
            .active_world
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_default();
        SmodContext {
            player_pos: pos,
            player_yaw: self.yaw,
            player_pitch: self.pitch,
            player_health: health,
            player_max_health: max_health,
            player_food: food,
            player_sneaking: self.keys.held(Mapping::Sneak),
            creative: self.creative,
            held_item: held.map(|s| s.item.to_string()),
            held_count: held.map_or(0, |s| s.count.min(u32::from(u8::MAX)) as u8),
            dimension,
            biome: String::new(),
            world_name,
            world_time: self.world.game_time,
            day_time: self.world.day_time,
            tick_count: self.world.game_time.max(0) as u64,
        }
    }

    fn smod_dispatch_and_apply(&mut self, event: &SmodEvent<'_>) -> bool {
        if !has_active_mods() {
            return false;
        }
        let ctx = self.smod_context();
        let (handled, actions, snap) = {
            let reader = |x: i32, y: i32, z: i32| -> String {
                let state = self.world.block(x, y, z);
                self.res.facts().get(state).name.to_string()
            };
            let mut rt = host()
                .runtime
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if !rt.has_code_mods() && rt.ui.is_empty() {
                return false;
            }
            let (handled, actions) = rt.dispatch(event, &ctx, Some(&reader));
            let snap = rt.ui.clone();
            (handled, actions, snap)
        };
        publish_ui_snapshot(snap);
        let acted = handled || !actions.is_empty();
        if !actions.is_empty() {
            self.smod_apply_actions(actions);
        }
        acted
    }

    /// Queue an interactive UI or controller event from the client window thread so it
    /// runs on the authoritative server thread (or inline when not connected remotely).
    pub(in crate::game) fn smod_emit_client_event(&mut self, event: OwnedSmodEvent) {
        if !has_active_mods() {
            return;
        }
        if self.remote.is_some() {
            host()
                .pending_server_events
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(event);
        } else {
            self.smod_dispatch_owned(&event);
        }
    }

    fn smod_dispatch_owned(&mut self, ev: &OwnedSmodEvent) {
        match ev {
            OwnedSmodEvent::UiAction {
                mod_id,
                action,
                value,
            } => {
                let _ = self.smod_dispatch_and_apply(&SmodEvent::UiAction {
                    mod_id,
                    action,
                    value: value.clone(),
                });
            }
            OwnedSmodEvent::ControllerAction { mod_id, action } => {
                let _ = self.smod_dispatch_and_apply(&SmodEvent::ControllerAction {
                    mod_id,
                    action,
                });
            }
        }
    }

    /// Authoritative server-side per-tick update for `.smod` scripts and pending UI events.
    pub(in crate::game) fn smod_tick_server(&mut self) {
        if !has_active_mods() {
            return;
        }
        // On Horizon's integrated server thread (`serving = Some`), the local player lives
        // in `lan.hub.guests` rather than `self.player`. Swap them in via `as_guest` so
        // `shulk.player.*` reads real health/pos/inventory and syncs mutations (heal,
        // give_item, effects, chat, action_bar) straight to the client window.
        let primary_guest = if self.serving.is_some() && self.lan_acting.is_none() {
            self.lan.as_ref().and_then(|h| {
                h.hub
                    .guests
                    .iter()
                    .find(|g| g.placed && g.loaded)
                    .or_else(|| h.hub.guests.first())
                    .map(|g| g.conn)
            })
        } else {
            None
        };
        if let Some(conn) = primary_guest {
            let _ = self.as_guest(conn, |game| game.smod_tick_server_inner());
        } else {
            self.smod_tick_server_inner();
        }
    }

    fn smod_tick_server_inner(&mut self) {
        let h = host();
        let initial_actions: Vec<SmodAction> = {
            let mut q = h
                .pending_server_actions
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *q)
        };
        if !initial_actions.is_empty() {
            self.smod_apply_actions(initial_actions);
        }

        let queued_events: Vec<OwnedSmodEvent> = {
            let mut q = h
                .pending_server_events
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *q)
        };
        for ev in queued_events {
            self.smod_dispatch_owned(&ev);
        }

        let tick = self.world.game_time.max(0) as u64;
        let _ = self.smod_dispatch_and_apply(&SmodEvent::Tick { tick });

        if tick.is_multiple_of(200) {
            flush_storage();
        }
    }

    /// Client-window per-frame drain of hardware/UI actions emitted by server-thread scripts.
    pub(in crate::game) fn smod_tick_client(&mut self) {
        if !has_active_mods() {
            return;
        }
        let actions: Vec<SmodAction> = {
            let mut q = host()
                .pending_client_actions
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if q.is_empty() {
                return;
            }
            std::mem::take(&mut *q)
        };
        for action in actions {
            match action {
                SmodAction::Rumble {
                    low,
                    high,
                    duration_ms,
                } => {
                    self.pad_rumble(Rumble::Custom {
                        low,
                        high,
                        duration_ms,
                    });
                }
                SmodAction::OpenScreen { .. } => {
                    self.capture(false);
                }
                SmodAction::CloseScreen => {
                    close_active_screen();
                }
                _ => {}
            }
        }
    }

    pub(in crate::game) fn smod_on_block_break(
        &mut self,
        pos: [i32; 3],
        block: &str,
        tool: Option<&str>,
    ) {
        if !has_active_mods() {
            return;
        }
        let sneaking = self.keys.held(Mapping::Sneak);
        let _ = self.smod_dispatch_and_apply(&SmodEvent::BlockBreak {
            pos,
            block,
            tool,
            sneaking,
        });
    }

    pub(in crate::game) fn smod_on_block_place(&mut self, pos: [i32; 3], block: &str) {
        if !has_active_mods() {
            return;
        }
        let _ = self.smod_dispatch_and_apply(&SmodEvent::BlockPlace { pos, block });
    }

    pub(in crate::game) fn smod_on_item_use(
        &mut self,
        item: &str,
        _target: Option<[i32; 3]>,
    ) -> bool {
        if !has_active_mods() {
            return false;
        }
        let count = self.held().map_or(1, |s| s.count.min(u32::from(u8::MAX)) as u8);
        let sneaking = self.keys.held(Mapping::Sneak);
        self.smod_dispatch_and_apply(&SmodEvent::ItemUse {
            item,
            count,
            sneaking,
        })
    }

    pub(in crate::game) fn smod_on_entity_hurt(&mut self, entity: &str, amount: f32) {
        if !has_active_mods() {
            return;
        }
        let _ = self.smod_dispatch_and_apply(&SmodEvent::EntityHurt {
            entity,
            amount,
            source: "minecraft:player_attack",
        });
    }

    /// Handle `/smod reload`, `/smod list`, or any custom command registered by a `.smod`.
    /// Returns `Some(ok)` if handled by the `.smod` system, or `None` to fall through to vanilla.
    pub(in crate::game) fn smod_try_command(&mut self, command: &str) -> Option<bool> {
        let trimmed = command.trim().trim_start_matches('/');
        let mut parts = trimmed.split_whitespace();
        let name = parts.next()?;
        let args: Vec<String> = parts.map(str::to_owned).collect();

        if name.eq_ignore_ascii_case("smod") {
            match args.first().map(String::as_str) {
                Some("reload") => {
                    let game_dir = Self::game_dir();
                    match reload_hot(&game_dir) {
                        Ok((lua_n, wasm_n, ui_n)) => {
                            self.system_message(Text::from(format!(
                                "Reloaded .smod runtime ({lua_n} Lua, {wasm_n} Wasm, {ui_n} UI)."
                            )));
                            return Some(true);
                        }
                        Err(e) => {
                            self.system_message(Text::from(format!("smod reload warning: {e}")));
                            return Some(true);
                        }
                    }
                }
                Some("list") | None => {
                    let active = host()
                        .active_smods
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    if active.is_empty() {
                        self.system_message(Text::from("No .smod mods enabled for this world."));
                    } else {
                        let list = active.into_iter().collect::<Vec<_>>().join(", ");
                        self.system_message(Text::from(format!("Active .smod mods: {list}")));
                    }
                    return Some(true);
                }
                _ => {
                    self.system_message(Text::from("Usage: /smod <reload|list>"));
                    return Some(true);
                }
            }
        }

        if !has_active_mods() {
            return None;
        }
        let handled = self.smod_dispatch_and_apply(&SmodEvent::Command {
            command: name,
            args: &args,
        });
        handled.then_some(true)
    }

    fn smod_apply_actions(&mut self, actions: Vec<SmodAction>) {
        for action in actions {
            match action {
                SmodAction::ChatMessage { text } => {
                    self.system_message(Text::from(text));
                }
                SmodAction::ActionBar { text } => {
                    self.send_overlay_message(Text::from(text));
                }
                SmodAction::SetBlock { x, y, z, block } => {
                    if let Some(state_id) = self.pack.assets.registry.default_state(&block) {
                        let _ = self.level_set([x, y, z], state_id);
                    }
                }
                SmodAction::BreakBlock { x, y, z, drop_loot } => {
                    if drop_loot {
                        let prev = self.in_chain_break;
                        self.in_chain_break = true;
                        let _ = self.break_block_as_player([x, y, z]);
                        self.in_chain_break = prev;
                    } else {
                        let air = self.res.facts().air;
                        let _ = self.level_set([x, y, z], air);
                    }
                }
                SmodAction::GiveItem { item, count } => {
                    let stack = ItemStack::new(&item, u32::from(count.clamp(1, 64)));
                    if let Some(leftover) = self.add_stack_to_inventory(stack) {
                        let at = self
                            .player
                            .as_ref()
                            .map_or([0.0, 64.0, 0.0], |p| [p.position.x, p.position.y + 0.5, p.position.z]);
                        self.spawn_item(leftover, at, [0.0, 0.2, 0.0], 10);
                    }
                }
                SmodAction::ConsumeHeld { count } => {
                    if !self.creative {
                        for _ in 0..count.min(64) {
                            self.consume_held();
                        }
                    }
                }
                SmodAction::PlaySound {
                    sound,
                    volume,
                    pitch,
                } => {
                    let at = self
                        .player
                        .as_ref()
                        .map(|p| [p.position.x, p.position.y, p.position.z]);
                    self.audio.play(&sound, at, volume, pitch);
                }
                SmodAction::SpawnParticle {
                    particle,
                    x,
                    y,
                    z,
                    count,
                } => {
                    let clean = particle.trim_start_matches("minecraft:");
                    if let Some(ty) = ParticleType::from_name(clean) {
                        let opts = ParticleOptions::simple(ty);
                        self.particles.send_particles(
                            &opts,
                            [x, y, z],
                            [0.35, 0.35, 0.35],
                            0.05,
                            count.clamp(1, 64),
                        );
                    }
                }
                SmodAction::TeleportPlayer { x, y, z } => {
                    section_steps::teleport_player(self, Vec3::new(x, y, z));
                }
                SmodAction::AddPlayerVelocity { vx, vy, vz } => {
                    if let Some(p) = self.player.as_mut() {
                        p.velocity.x += vx;
                        p.velocity.y += vy;
                        p.velocity.z += vz;
                    }
                }
                SmodAction::HealPlayer { amount } => {
                    if let Some(p) = self.player.as_mut() {
                        let next = (p.health.health() + amount.max(0.0)).min(20.0);
                        let _ = p.set_health(next, false);
                    }
                }
                SmodAction::DamagePlayer { amount } => {
                    self.hurt_player_by("minecraft:generic", amount.max(0.0));
                }
                SmodAction::GiveEffect {
                    effect,
                    ticks,
                    amplifier,
                } => {
                    let clean = effect.trim_start_matches("minecraft:");
                    if let Some(def) = potions::effect(clean) {
                        self.add_player_effect(EffectInstance::from_def(
                            def,
                            ticks.max(1) as i32,
                            i32::from(amplifier),
                        ));
                    }
                }
                SmodAction::RunCommand { command } => {
                    let line = command.trim().trim_start_matches('/');
                    if !line.starts_with("smod ") {
                        let _ = self.run_command(line);
                    }
                }
                SmodAction::Rumble {
                    low,
                    high,
                    duration_ms,
                } => {
                    if self.serving.is_some() {
                        host()
                            .pending_client_actions
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(SmodAction::Rumble {
                                low,
                                high,
                                duration_ms,
                            });
                    } else {
                        self.pad_rumble(Rumble::Custom {
                            low,
                            high,
                            duration_ms,
                        });
                    }
                }
                SmodAction::OpenScreen { screen } => {
                    if self.serving.is_some() {
                        host()
                            .pending_client_actions
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(SmodAction::OpenScreen { screen });
                    } else {
                        self.capture(false);
                    }
                }
                SmodAction::CloseScreen => {
                    close_active_screen();
                    if self.serving.is_some() {
                        host()
                            .pending_client_actions
                            .lock()
                            .unwrap_or_else(PoisonError::into_inner)
                            .push(SmodAction::CloseScreen);
                    }
                }
            }
        }
    }
}
