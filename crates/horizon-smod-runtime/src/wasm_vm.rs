//! Sandboxed WebAssembly runtime for standalone `.smod` modules (`smod.wasm` / `mod.wasm`).
//!
//! Uses Wasmtime's Pulley64 bytecode interpreter on Android `arm64-v8a` so mods run without
//! needing JIT executable memory (W^X / SELinux safe), and Cranelift JIT on desktop.
//! Every callback runs with a strict fuel budget and 16 MiB linear memory ceiling.

use crate::{
    actions::{BlockReader, MAX_ACTIONS_PER_CALL, SmodAction, SmodContext, SmodEvent},
    storage::ModStorage,
    ui::{
        BottomTabDef, ControllerActionDef, HudOverlayDef, ModScreenDef, RadialEntryDef, UiRegistry,
    },
};
use wasmtime::{Caller, Config, Engine, Instance, Linker, Module, ResourceLimiter, Store};

/// Maximum linear memory per `.smod` Wasm instance (16 MiB).
pub const WASM_MEMORY_LIMIT_BYTES: usize = 16 << 20;
/// Maximum Wasm fuel per event callback before trapping cleanly.
pub const WASM_FUEL_BUDGET: u64 = 5_000_000;
const MAX_STRING_LEN: usize = 64 * 1024;

struct WasmLimits;
impl ResourceLimiter for WasmLimits {
    fn memory_growing(
        &mut self,
        _current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(desired <= WASM_MEMORY_LIMIT_BYTES && maximum.is_none_or(|m| desired <= m))
    }

    fn table_growing(
        &mut self,
        _current: usize,
        desired: usize,
        maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(desired <= 65_536 && maximum.is_none_or(|m| desired <= m))
    }
}

struct WasmState {
    mod_id: String,
    limits: WasmLimits,
    ctx: SmodContext,
    actions: Vec<SmodAction>,
    storage: ModStorage,
    ui: UiRegistry,
    block_lookup: Option<*const dyn Fn(i32, i32, i32) -> String>,
}

// SAFETY: `WasmModVm` is owned and invoked synchronously on one thread at a time (`block_lookup`
// is only set during `dispatch` and cleared before returning).
unsafe impl Send for WasmState {}

impl WasmState {
    fn push_action(&mut self, action: SmodAction) {
        if self.actions.len() < MAX_ACTIONS_PER_CALL {
            self.actions.push(action);
        }
    }

    fn read_block(&self, x: i32, y: i32, z: i32) -> String {
        if let Some(ptr) = self.block_lookup {
            unsafe { (*ptr)(x, y, z) }
        } else {
            "minecraft:air".to_owned()
        }
    }
}

pub struct WasmModVm {
    pub mod_id: String,
    store: Store<WasmState>,
    instance: Instance,
}

fn read_guest_str(caller: &mut Caller<'_, WasmState>, ptr: i32, len: i32) -> Option<String> {
    if ptr < 0 || len < 0 || len as usize > MAX_STRING_LEN {
        return None;
    }
    let mem = caller.get_export("memory")?.into_memory()?;
    let data = mem.data(caller);
    let start = ptr as usize;
    let end = start.checked_add(len as usize)?;
    let slice = data.get(start..end)?;
    Some(String::from_utf8_lossy(slice).into_owned())
}

fn write_guest_bytes(
    caller: &mut Caller<'_, WasmState>,
    out_ptr: i32,
    out_cap: i32,
    bytes: &[u8],
) -> i32 {
    if out_ptr < 0 || out_cap <= 0 {
        return -1;
    }
    let Some(mem) = caller.get_export("memory").and_then(|e| e.into_memory()) else {
        return -1;
    };
    let n = bytes.len().min(out_cap as usize);
    let start = out_ptr as usize;
    let Some(end) = start.checked_add(n) else {
        return -1;
    };
    let data = mem.data_mut(caller);
    let Some(dst) = data.get_mut(start..end) else {
        return -1;
    };
    dst.copy_from_slice(&bytes[..n]);
    n as i32
}

fn build_engine() -> Result<Engine, String> {
    let mut config = Config::new();
    config.consume_fuel(true);
    config.shared_memory(false);
    #[cfg(target_os = "android")]
    {
        config
            .target("pulley64")
            .map_err(|e| format!("pulley64 target unavailable: {e}"))?;
    }
    Engine::new(&config).map_err(|e| format!("wasmtime engine init failed: {e}"))
}

impl WasmModVm {
    /// Compile and instantiate a standalone `.smod` WebAssembly module.
    pub fn new(mod_id: String, bytes: &[u8], storage: ModStorage) -> Result<Self, String> {
        let engine = build_engine()?;
        let module = Module::new(&engine, bytes)
            .map_err(|e| format!("{mod_id}: wasm compile failed: {e}"))?;
        let mut store = Store::new(
            &engine,
            WasmState {
                mod_id: mod_id.clone(),
                limits: WasmLimits,
                ctx: SmodContext::default(),
                actions: Vec::new(),
                storage,
                ui: UiRegistry::default(),
                block_lookup: None,
            },
        );
        store.limiter(|s| &mut s.limits);
        store
            .set_fuel(WASM_FUEL_BUDGET)
            .map_err(|e| e.to_string())?;

        let mut linker: Linker<WasmState> = Linker::new(&engine);
        register_shulk_imports(&mut linker)?;

        let instance = linker
            .instantiate(&mut store, &module)
            .map_err(|e| format!("{mod_id}: wasm instantiate failed: {e}"))?;

        Ok(Self {
            mod_id,
            store,
            instance,
        })
    }

    fn alloc_and_write(&mut self, text: &str) -> Option<(i32, i32)> {
        let bytes = text.as_bytes();
        let len = i32::try_from(bytes.len()).ok()?;
        let alloc = self
            .instance
            .get_typed_func::<i32, i32>(&mut self.store, "smod_alloc")
            .ok()?;
        let ptr = alloc.call(&mut self.store, len).ok()?;
        if ptr < 0 {
            return None;
        }
        let mem = self.instance.get_memory(&mut self.store, "memory")?;
        let start = ptr as usize;
        let end = start.checked_add(bytes.len())?;
        mem.data_mut(&mut self.store)
            .get_mut(start..end)?
            .copy_from_slice(bytes);
        Some((ptr, len))
    }

    /// Dispatch `event` to matching optional `smod_on_*` exports in the guest Wasm module.
    pub fn dispatch(
        &mut self,
        event: &SmodEvent<'_>,
        ctx: &SmodContext,
        ui: &mut UiRegistry,
        blocks: Option<BlockReader<'_>>,
    ) -> Result<(bool, Vec<SmodAction>), String> {
        if let SmodEvent::UiAction { mod_id, .. } | SmodEvent::ControllerAction { mod_id, .. } =
            event
            && *mod_id != self.mod_id
        {
            return Ok((false, Vec::new()));
        }

        // Prepare state & fuel budget.
        {
            let data = self.store.data_mut();
            data.ctx = ctx.clone();
            data.actions.clear();
            std::mem::swap(&mut data.ui, ui);
            data.block_lookup = blocks.map(|f| unsafe {
                std::mem::transmute::<
                    *const (dyn Fn(i32, i32, i32) -> String + '_),
                    *const (dyn Fn(i32, i32, i32) -> String + 'static),
                >(f as *const _)
            });
        }
        let _ = self.store.set_fuel(WASM_FUEL_BUDGET);

        let mut handled = false;
        let call_res: Result<(), String> = (|| {
            match event {
                SmodEvent::Load => {
                    if let Ok(f) = self
                        .instance
                        .get_typed_func::<(), ()>(&mut self.store, "smod_on_load")
                    {
                        f.call(&mut self.store, ())
                            .map_err(|e| format!("{}: smod_on_load: {e}", self.mod_id))?;
                    }
                }
                SmodEvent::Tick { tick } => {
                    if let Ok(f) = self
                        .instance
                        .get_typed_func::<i64, ()>(&mut self.store, "smod_on_tick")
                    {
                        f.call(&mut self.store, *tick as i64)
                            .map_err(|e| format!("{}: smod_on_tick: {e}", self.mod_id))?;
                    }
                }
                SmodEvent::BlockBreak { pos, block, .. } => {
                    if let Ok(f) = self
                        .instance
                        .get_typed_func::<(i32, i32, i32, i32, i32), ()>(
                            &mut self.store,
                            "smod_on_block_break",
                        )
                    {
                        let (ptr, len) = self.alloc_and_write(block).unwrap_or((0, 0));
                        f.call(&mut self.store, (pos[0], pos[1], pos[2], ptr, len))
                            .map_err(|e| format!("{}: smod_on_block_break: {e}", self.mod_id))?;
                    }
                }
                SmodEvent::BlockPlace { pos, block } => {
                    if let Ok(f) = self
                        .instance
                        .get_typed_func::<(i32, i32, i32, i32, i32), ()>(
                            &mut self.store,
                            "smod_on_block_place",
                        )
                    {
                        let (ptr, len) = self.alloc_and_write(block).unwrap_or((0, 0));
                        f.call(&mut self.store, (pos[0], pos[1], pos[2], ptr, len))
                            .map_err(|e| format!("{}: smod_on_block_place: {e}", self.mod_id))?;
                    }
                }
                SmodEvent::ItemUse { item, .. } => {
                    if let Ok(f) = self
                        .instance
                        .get_typed_func::<(i32, i32), ()>(&mut self.store, "smod_on_item_use")
                    {
                        let (ptr, len) = self.alloc_and_write(item).unwrap_or((0, 0));
                        f.call(&mut self.store, (ptr, len))
                            .map_err(|e| format!("{}: smod_on_item_use: {e}", self.mod_id))?;
                    }
                }
                SmodEvent::EntityHurt { entity, amount, .. } => {
                    if let Ok(f) = self.instance.get_typed_func::<(i32, i32, f32), ()>(
                        &mut self.store,
                        "smod_on_entity_hurt",
                    ) {
                        let (ptr, len) = self.alloc_and_write(entity).unwrap_or((0, 0));
                        f.call(&mut self.store, (ptr, len, *amount))
                            .map_err(|e| format!("{}: smod_on_entity_hurt: {e}", self.mod_id))?;
                    }
                }
                SmodEvent::Command { command, args } => {
                    if let Ok(f) = self
                        .instance
                        .get_typed_func::<(i32, i32), i32>(&mut self.store, "smod_on_command")
                    {
                        let full = if args.is_empty() {
                            (*command).to_owned()
                        } else {
                            format!("{command} {}", args.join(" "))
                        };
                        let (ptr, len) = self.alloc_and_write(&full).unwrap_or((0, 0));
                        let ret = f
                            .call(&mut self.store, (ptr, len))
                            .map_err(|e| format!("{}: smod_on_command: {e}", self.mod_id))?;
                        if ret != 0 {
                            handled = true;
                        }
                    }
                }
                SmodEvent::UiAction { action, .. } => {
                    if let Ok(f) = self
                        .instance
                        .get_typed_func::<(i32, i32), ()>(&mut self.store, "smod_on_ui_action")
                    {
                        let (ptr, len) = self.alloc_and_write(action).unwrap_or((0, 0));
                        f.call(&mut self.store, (ptr, len))
                            .map_err(|e| format!("{}: smod_on_ui_action: {e}", self.mod_id))?;
                        handled = true;
                    }
                }
                SmodEvent::ControllerAction { action, .. } => {
                    if let Ok(f) = self.instance.get_typed_func::<(i32, i32), ()>(
                        &mut self.store,
                        "smod_on_controller_action",
                    ) {
                        let (ptr, len) = self.alloc_and_write(action).unwrap_or((0, 0));
                        f.call(&mut self.store, (ptr, len)).map_err(|e| {
                            format!("{}: smod_on_controller_action: {e}", self.mod_id)
                        })?;
                        handled = true;
                    }
                }
            }
            Ok(())
        })();

        let actions = {
            let data = self.store.data_mut();
            data.block_lookup = None;
            std::mem::swap(&mut data.ui, ui);
            std::mem::take(&mut data.actions)
        };

        call_res?;
        Ok((handled, actions))
    }

    pub fn flush_storage(&mut self) -> Result<(), String> {
        self.store.data_mut().storage.flush()
    }
}

fn register_shulk_imports(linker: &mut Linker<WasmState>) -> Result<(), String> {
    let err = |e: wasmtime::Error| e.to_string();

    linker
        .func_wrap(
            "shulk",
            "log",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(msg) = read_guest_str(&mut caller, ptr, len) {
                    log::info!("[smod-wasm:{}] {msg}", caller.data().mod_id);
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "chat",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(text) = read_guest_str(&mut caller, ptr, len) {
                    caller
                        .data_mut()
                        .push_action(SmodAction::ChatMessage { text });
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "action_bar",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(text) = read_guest_str(&mut caller, ptr, len) {
                    caller
                        .data_mut()
                        .push_action(SmodAction::ActionBar { text });
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap("shulk", "player_x", |c: Caller<'_, WasmState>| {
            c.data().ctx.player_pos[0]
        })
        .map_err(err)?;
    linker
        .func_wrap("shulk", "player_y", |c: Caller<'_, WasmState>| {
            c.data().ctx.player_pos[1]
        })
        .map_err(err)?;
    linker
        .func_wrap("shulk", "player_z", |c: Caller<'_, WasmState>| {
            c.data().ctx.player_pos[2]
        })
        .map_err(err)?;
    linker
        .func_wrap("shulk", "player_health", |c: Caller<'_, WasmState>| {
            c.data().ctx.player_health
        })
        .map_err(err)?;
    linker
        .func_wrap("shulk", "player_is_sneaking", |c: Caller<'_, WasmState>| {
            i32::from(c.data().ctx.player_sneaking)
        })
        .map_err(err)?;
    linker
        .func_wrap("shulk", "world_time", |c: Caller<'_, WasmState>| {
            c.data().ctx.world_time
        })
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "get_block",
            |mut caller: Caller<'_, WasmState>,
             x: i32,
             y: i32,
             z: i32,
             out_ptr: i32,
             out_cap: i32|
             -> i32 {
                let block = caller.data().read_block(x, y, z);
                write_guest_bytes(&mut caller, out_ptr, out_cap, block.as_bytes())
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "set_block",
            |mut caller: Caller<'_, WasmState>, x: i32, y: i32, z: i32, ptr: i32, len: i32| {
                if let Some(block) = read_guest_str(&mut caller, ptr, len) {
                    caller
                        .data_mut()
                        .push_action(SmodAction::SetBlock { x, y, z, block });
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "give_item",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32, count: i32| {
                if let Some(item) = read_guest_str(&mut caller, ptr, len) {
                    let count = count.clamp(1, 64) as u8;
                    caller
                        .data_mut()
                        .push_action(SmodAction::GiveItem { item, count });
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "play_sound",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32, volume: f32, pitch: f32| {
                if let Some(sound) = read_guest_str(&mut caller, ptr, len) {
                    caller.data_mut().push_action(SmodAction::PlaySound {
                        sound,
                        volume,
                        pitch,
                    });
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "spawn_particle",
            |mut caller: Caller<'_, WasmState>,
             ptr: i32,
             len: i32,
             x: f64,
             y: f64,
             z: f64,
             count: i32| {
                if let Some(particle) = read_guest_str(&mut caller, ptr, len) {
                    caller.data_mut().push_action(SmodAction::SpawnParticle {
                        particle,
                        x,
                        y,
                        z,
                        count: count.clamp(1, 64) as u32,
                    });
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "rumble",
            |mut caller: Caller<'_, WasmState>, low: f32, high: f32, duration_ms: i32| {
                caller.data_mut().push_action(SmodAction::Rumble {
                    low: low.clamp(0.0, 1.0),
                    high: high.clamp(0.0, 1.0),
                    duration_ms: duration_ms.clamp(10, 2000) as u32,
                });
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "storage_get",
            |mut caller: Caller<'_, WasmState>,
             kptr: i32,
             klen: i32,
             out_ptr: i32,
             out_cap: i32|
             -> i32 {
                let Some(key) = read_guest_str(&mut caller, kptr, klen) else {
                    return -1;
                };
                let Some(val) = caller.data().storage.get(&key).cloned() else {
                    return -1;
                };
                let encoded = match val {
                    serde_json::Value::String(s) => s.into_bytes(),
                    other => other.to_string().into_bytes(),
                };
                write_guest_bytes(&mut caller, out_ptr, out_cap, &encoded)
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "storage_set",
            |mut caller: Caller<'_, WasmState>, kptr: i32, klen: i32, vptr: i32, vlen: i32| {
                if let (Some(key), Some(raw)) = (
                    read_guest_str(&mut caller, kptr, klen),
                    read_guest_str(&mut caller, vptr, vlen),
                ) {
                    let val = serde_json::from_str(&raw).unwrap_or(serde_json::Value::String(raw));
                    let _ = caller.data_mut().storage.set(key, val);
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "ui_set_hud_json",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(raw) = read_guest_str(&mut caller, ptr, len)
                    && let Ok(def) = serde_json::from_str::<HudOverlayDef>(&raw)
                {
                    let data = caller.data_mut();
                    let mod_id = data.mod_id.clone();
                    data.ui.upsert_hud(def, &mod_id);
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "ui_set_tab_json",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(raw) = read_guest_str(&mut caller, ptr, len)
                    && let Ok(def) = serde_json::from_str::<BottomTabDef>(&raw)
                {
                    let data = caller.data_mut();
                    let mod_id = data.mod_id.clone();
                    data.ui.upsert_bottom_tab(def, &mod_id);
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "ui_open_screen_json",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(raw) = read_guest_str(&mut caller, ptr, len)
                    && let Ok(mut def) = serde_json::from_str::<ModScreenDef>(&raw)
                {
                    let data = caller.data_mut();
                    let mod_id = data.mod_id.clone();
                    if def.mod_id.is_empty() {
                        def.mod_id = mod_id.clone();
                    }
                    data.ui.open_screen(def.clone(), &mod_id);
                    data.push_action(SmodAction::OpenScreen { screen: def });
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "ui_register_radial_json",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(raw) = read_guest_str(&mut caller, ptr, len)
                    && let Ok(def) = serde_json::from_str::<RadialEntryDef>(&raw)
                {
                    let data = caller.data_mut();
                    let mod_id = data.mod_id.clone();
                    data.ui.upsert_radial(def, &mod_id);
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "input_register_action_json",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(raw) = read_guest_str(&mut caller, ptr, len)
                    && let Ok(def) = serde_json::from_str::<ControllerActionDef>(&raw)
                {
                    let data = caller.data_mut();
                    let mod_id = data.mod_id.clone();
                    data.ui.upsert_controller_action(def, &mod_id);
                }
            },
        )
        .map_err(err)?;

    linker
        .func_wrap(
            "shulk",
            "action_json",
            |mut caller: Caller<'_, WasmState>, ptr: i32, len: i32| {
                if let Some(raw) = read_guest_str(&mut caller, ptr, len)
                    && let Ok(action) = serde_json::from_str::<SmodAction>(&raw)
                {
                    caller.data_mut().push_action(action);
                }
            },
        )
        .map_err(err)?;

    Ok(())
}
