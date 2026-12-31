//! Per-world ShulkDS `.smod` loader and lifecycle manager.
//!
//! ShulkDS `.smod` mods can ONLY be enabled per world from the Mods screen in the
//! More section when creating or editing a world. They are never enabled globally
//! through `Options > Mods` or `horizon-mods.txt`, and are automatically unloaded
//! back to the base/global mod set when leaving a world.

use super::{Game, Progress, load_resources, mods, packs};
use horizon_client::{Result, hud::HudBatch};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

/// Stored inside `saves/<world>/shulkds-smods.json`.
const WORLD_FILE: &str = "shulkds-smods.json";

/// Metadata for an installed `.smod` package available to enable per world.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::game) struct InstalledSmod {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
}

fn running_cell() -> &'static Mutex<BTreeSet<String>> {
    static RUNNING: OnceLock<Mutex<BTreeSet<String>>> = OnceLock::new();
    RUNNING.get_or_init(Default::default)
}

/// The `.smod` IDs currently loaded in this process's active resources.
pub(in crate::game) fn running() -> BTreeSet<String> {
    running_cell()
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

pub(in crate::game) fn set_running(ids: BTreeSet<String>) {
    *running_cell()
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = ids;
}

fn world_dir(folder: &str) -> PathBuf {
    std::env::current_dir()
        .unwrap_or_default()
        .join("saves")
        .join(folder)
}

/// Read the per-world `.smod` IDs recorded for `folder` (empty if none configured).
pub(in crate::game) fn recorded(folder: &str) -> BTreeSet<String> {
    let path = world_dir(folder).join(WORLD_FILE);
    let Ok(text) = std::fs::read_to_string(&path) else {
        return BTreeSet::new();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
        return BTreeSet::new();
    };
    value["smods"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// Save `smods` for `folder` inside `saves/<folder>/shulkds-smods.json`.
/// Removes the file if `smods` is empty so vanilla worlds stay clean.
pub(in crate::game) fn record(folder: &str, smods: &BTreeSet<String>) -> bool {
    let dir = world_dir(folder);
    if !dir.is_dir() {
        return false;
    }
    let path = dir.join(WORLD_FILE);
    if smods.is_empty() {
        let _ = std::fs::remove_file(&path);
        return true;
    }
    let body = serde_json::json!({ "smods": smods });
    match std::fs::write(&path, format!("{body:#}\n")) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("ShulkDS: could not save per-world smods for {folder}: {e}");
            false
        }
    }
}

/// Scan `horizon-mods/` and `smods/` in `game_dir` for installed `.smod` packages.
pub(in crate::game) fn installed(game_dir: &Path) -> Vec<InstalledSmod> {
    let mut paths = horizon_mod_package::find(&game_dir.join(horizon_mod_package::mod_list::DIR));
    let smods_dir = game_dir.join("smods");
    if smods_dir.is_dir() {
        paths.extend(horizon_mod_package::find(&smods_dir));
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for path in paths {
        if !horizon_mod_package::is_smod(&path) {
            continue;
        }
        let Ok(pkg) = horizon_mod_package::Package::read(&path) else {
            continue;
        };
        if pkg.is_native() {
            continue;
        }
        let m = pkg.manifest;
        if !seen.insert(m.id.clone()) {
            continue;
        }
        out.push(InstalledSmod {
            id: m.id,
            name: m.name,
            version: m.version,
            description: m.description,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

/// Format missing `.smod` IDs for a readable error message.
pub(in crate::game) fn format_ids(ids: &BTreeSet<String>) -> String {
    ids.iter().cloned().collect::<Vec<_>>().join(", ")
}

impl Game<'_> {
    /// Reload active content resources and pack assets in-place for the target world's `.smod` set.
    pub(in crate::game) fn reload_world_smods(&mut self, smods: &BTreeSet<String>) -> Result<()> {
        if running() == *smods {
            return Ok(());
        }
        if !self.options.offscreen
            && let Some(size) = self
                .renderer
                .as_ref()
                .map(|r| [r.config.width, r.config.height])
        {
            let msg = if smods.is_empty() {
                "Unloading mods..."
            } else {
                "Loading mods..."
            };
            let animate_fade_out =
                self.shulkds.config.enabled && self.shulkds_bottom_ui_fade.has_menu_snapshot();
            let fade_deadline = Instant::now() + std::time::Duration::from_millis(360);
            loop {
                let mut hud = HudBatch::new(size, self.settings.gui_scale_inputs());
                horizon_client::level_loading::draw_shulkds_loading_overlay(
                    &mut hud,
                    &self.gui.atlas,
                    msg,
                    0.25,
                );
                let _ = self.present_loading_screen(hud);
                if !animate_fade_out
                    || !self.shulkds_bottom_ui_fade.is_fading_out()
                    || Instant::now() >= fade_deadline
                {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(12));
            }
            if animate_fade_out && !self.shulkds_bottom_ui_fade.is_hidden_loading() {
                self.shulkds_bottom_ui_fade.invalidate_snapshot();
                let mut hud = HudBatch::new(size, self.settings.gui_scale_inputs());
                horizon_client::level_loading::draw_shulkds_loading_overlay(
                    &mut hud,
                    &self.gui.atlas,
                    msg,
                    0.25,
                );
                let _ = self.present_loading_screen(hud);
            }
        }

        let game_dir = Self::game_dir();
        let vanilla = self.vanilla_root();
        let enabled = self.applied_mods();
        self.mods.select_with_smods(&game_dir, &enabled, smods);

        let new_root = mods::content_root(&vanilla, &self.mods)?;
        self.options.resources = new_root.prepared().to_path_buf();

        let mut loaded = load_resources(
            new_root,
            Vec::new(),
            None,
            &vanilla,
            &self.settings,
            Instant::now(),
            false,
            self.options.execution_role,
            &Progress::new(),
            &mut |_, _| {},
        )?;
        if let Some(rest) = loaded.rest_loader.take() {
            let _ = rest.handle.join();
        }
        let res_static: &'static Arc<super::Resources> =
            Box::leak(Box::new(loaded.resources));
        self.res = Arc::clone(res_static);
        self.collision = res_static.collision();
        self.motion = res_static.motion();
        self.world = Game::world_for_mods(self.res.facts().air, 0);
        self.rest_loader = None;
        if let Some(cpu) = loaded.game_cpu {
            self.painting_variants = cpu.painting_variants;
            self.frame_model = cpu.frame_model;
            self.glow_frame_model = cpu.glow_frame_model;
            self.map_frame_model = cpu.map_frame_model;
            self.glow_map_frame_model = cpu.glow_map_frame_model;
            self.armor_stand_assets = cpu.armor_stand_assets;
            self.waypoint_styles = cpu.waypoint_styles;
            self.boat_models = cpu.boat_models;
            self.crystal_model = cpu.crystal_model;
            self.cushion_model = cpu.cushion_model;
            self.entity_models = cpu.entity_models;
            self.dragon_model = cpu.dragon_model;
        }
        let client_listeners = self.register_client_reload_listeners();
        let runtime_sprites = super::client_reload::collect_runtime_sprites();
        let texture_atlases = super::client_reload::collect_texture_atlases();
        let staged = packs::stage_pack(
            &vanilla,
            &self.settings.resource_packs,
            &self.server_packs.active,
            &self.mods,
            client_listeners,
            &runtime_sprites,
            &texture_atlases,
            &loaded.pack.assets,
            &self.res,
            &loaded.pack.context,
            self.settings.force_unicode,
            self.settings.japanese_glyphs,
            &Progress::new(),
        )?;
        self.apply_staged_pack(staged)?;
        set_running(smods.clone());
        Ok(())
    }
}
