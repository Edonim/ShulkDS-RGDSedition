//! Unified runtime for ShulkDS `.smod` packages:
//! - Declarative UI (`data/<id>/horizon/ui/*.json`)
//! - Sandboxed Lua 5.4 scripts (`scripts/*.lua`)
//! - Sandboxed standalone WebAssembly modules (`smod.wasm` or `mod.wasm`)
//! - Persistent per-world mod storage (`saves/<world>/smod-data/<id>.json`)

pub mod actions;
pub mod lua_vm;
pub mod storage;
pub mod ui;
pub mod wasm_vm;

pub use actions::{BlockReader, SmodAction, SmodContext, SmodEvent};
pub use storage::ModStorage;
pub use ui::{
    BottomTabDef, ControllerActionDef, DeclarativeUiFile, HudAnchor, HudOverlayDef, HudWidget,
    ModScreenDef, RadialEntryDef, UiRegistry, UiWidget,
};

use lua_vm::LuaModVm;
use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use wasm_vm::WasmModVm;

const MAX_SCRIPT_BYTES: u64 = 1 << 20;
const MAX_SMOD_WASM_BYTES: u64 = 16 << 20;

/// Descriptor of an active `.smod` package loaded by [`SmodRuntime`].
#[derive(Clone, Debug)]
pub struct LoadedSmodSource {
    pub id: String,
    pub path: PathBuf,
}

/// Manages all active Lua VMs, Wasm VMs, and registered UI for the currently open world.
#[derive(Default)]
pub struct SmodRuntime {
    sources: Vec<LoadedSmodSource>,
    storage_dir: Option<PathBuf>,
    lua_vms: Vec<LuaModVm>,
    wasm_vms: Vec<WasmModVm>,
    pub ui: UiRegistry,
    pub errors: Vec<String>,
}

impl SmodRuntime {
    pub fn new() -> Self {
        Self::default()
    }

    /// True if any script, Wasm module, or custom UI is active.
    pub fn is_active(&self) -> bool {
        !self.lua_vms.is_empty()
            || !self.wasm_vms.is_empty()
            || !self.ui.huds.is_empty()
            || !self.ui.bottom_tabs.is_empty()
            || self.ui.active_screen.is_some()
            || !self.ui.radial_entries.is_empty()
            || !self.ui.controller_actions.is_empty()
    }

    pub fn loaded_ids(&self) -> Vec<&str> {
        self.sources.iter().map(|s| s.id.as_str()).collect()
    }

    pub fn lua_mod_count(&self) -> usize {
        self.lua_vms.len()
    }

    pub fn wasm_mod_count(&self) -> usize {
        self.wasm_vms.len()
    }

    pub fn has_code_mods(&self) -> bool {
        !self.lua_vms.is_empty() || !self.wasm_vms.is_empty()
    }

    /// Unload all active VMs, flushing persistent storage first.
    pub fn unload(&mut self) {
        self.flush_storage();
        self.lua_vms.clear();
        self.wasm_vms.clear();
        self.ui.clear();
        self.sources.clear();
        self.errors.clear();
        self.storage_dir = None;
    }

    /// Discover and load all `.smod` packages whose IDs are in `enabled_smods`.
    pub fn load_for_world(
        &mut self,
        game_dir: &Path,
        enabled_smods: &BTreeSet<String>,
        world_storage_dir: Option<PathBuf>,
    ) -> Vec<SmodAction> {
        self.unload();
        self.storage_dir = world_storage_dir;
        if enabled_smods.is_empty() {
            return Vec::new();
        }

        let mut paths = horizon_mod_package::find(&game_dir.join(horizon_mod_package::mod_list::DIR));
        let smods_dir = game_dir.join("smods");
        if smods_dir.is_dir() {
            paths.extend(horizon_mod_package::find(&smods_dir));
        }

        let mut seen = BTreeSet::new();
        let mut sources = Vec::new();
        for path in paths {
            if !horizon_mod_package::is_smod(&path) {
                continue;
            }
            let Ok(pkg) = horizon_mod_package::Package::read(&path) else {
                continue;
            };
            let id = pkg.manifest.id;
            if enabled_smods.contains(&id) && seen.insert(id.clone()) {
                sources.push(LoadedSmodSource { id, path });
            }
        }
        self.load_sources(sources)
    }

    /// Load an explicit list of `.smod` package paths (used by tests and hot-reload).
    pub fn load_sources(&mut self, sources: Vec<LoadedSmodSource>) -> Vec<SmodAction> {
        let storage_dir = self.storage_dir.clone();
        self.lua_vms.clear();
        self.wasm_vms.clear();
        self.ui.clear();
        self.errors.clear();
        self.sources = sources;

        for src in &self.sources {
            match read_smod_extras(&src.path, &src.id) {
                Ok(extras) => {
                    for (file_name, ui_file) in extras.ui_files {
                        log::info!("ShulkDS smod {}: loaded declarative UI {file_name}", src.id);
                        self.ui.apply_declarative_file(&src.id, ui_file);
                    }
                    if !extras.lua_scripts.is_empty() {
                        let storage = ModStorage::open(storage_dir.as_deref(), &src.id);
                        match LuaModVm::new(src.id.clone(), &extras.lua_scripts, storage) {
                            Ok(vm) => {
                                log::info!(
                                    "ShulkDS smod {}: loaded {} Lua script(s)",
                                    src.id,
                                    extras.lua_scripts.len()
                                );
                                self.lua_vms.push(vm);
                            }
                            Err(e) => {
                                log::warn!("ShulkDS smod {} Lua load failed: {e}", src.id);
                                self.errors.push(e);
                            }
                        }
                    }
                    if let Some(wasm_bytes) = extras.wasm_bytes {
                        let storage = ModStorage::open(storage_dir.as_deref(), &src.id);
                        match WasmModVm::new(src.id.clone(), &wasm_bytes, storage) {
                            Ok(vm) => {
                                log::info!(
                                    "ShulkDS smod {}: loaded Wasm module ({} bytes)",
                                    src.id,
                                    wasm_bytes.len()
                                );
                                self.wasm_vms.push(vm);
                            }
                            Err(e) => {
                                log::warn!("ShulkDS smod {} Wasm load failed: {e}", src.id);
                                self.errors.push(e);
                            }
                        }
                    }
                }
                Err(e) => {
                    log::warn!("ShulkDS smod {} could not read extras: {e}", src.id);
                    self.errors.push(e);
                }
            }
        }

        let (_, actions) = self.dispatch(&SmodEvent::Load, &SmodContext::default(), None);
        actions
    }

    /// Hot-reload all currently loaded `.smod` scripts, Wasm modules, and declarative UI from disk.
    pub fn reload(&mut self) -> Vec<SmodAction> {
        self.flush_storage();
        let sources = self.sources.clone();
        self.load_sources(sources)
    }

    /// Dispatch an event to every loaded Lua and Wasm VM, returning `(handled, actions)`.
    pub fn dispatch(
        &mut self,
        event: &SmodEvent<'_>,
        ctx: &SmodContext,
        blocks: Option<BlockReader<'_>>,
    ) -> (bool, Vec<SmodAction>) {
        if self.lua_vms.is_empty() && self.wasm_vms.is_empty() {
            return (false, Vec::new());
        }
        let mut handled = false;
        let mut all_actions = Vec::new();

        for vm in &mut self.lua_vms {
            match vm.dispatch(event, ctx, &mut self.ui, blocks) {
                Ok((h, actions)) => {
                    handled |= h;
                    all_actions.extend(actions);
                }
                Err(e) => {
                    log::warn!("ShulkDS smod Lua error: {e}");
                }
            }
        }
        for vm in &mut self.wasm_vms {
            match vm.dispatch(event, ctx, &mut self.ui, blocks) {
                Ok((h, actions)) => {
                    handled |= h;
                    all_actions.extend(actions);
                }
                Err(e) => {
                    log::warn!("ShulkDS smod Wasm error: {e}");
                }
            }
        }
        (handled, all_actions)
    }

    pub fn flush_storage(&mut self) {
        for vm in &mut self.lua_vms {
            if let Err(e) = vm.flush_storage() {
                log::warn!("ShulkDS smod {} storage flush failed: {e}", vm.mod_id);
            }
        }
        for vm in &mut self.wasm_vms {
            if let Err(e) = vm.flush_storage() {
                log::warn!("ShulkDS smod {} storage flush failed: {e}", vm.mod_id);
            }
        }
    }
}

struct SmodExtras {
    lua_scripts: Vec<(String, String)>,
    wasm_bytes: Option<Vec<u8>>,
    ui_files: Vec<(String, DeclarativeUiFile)>,
}

fn read_smod_extras(path: &Path, mod_id: &str) -> Result<SmodExtras, String> {
    let ui_prefix = format!("data/{mod_id}/horizon/ui/");
    let mut lua_scripts = Vec::new();
    let mut wasm_bytes: Option<Vec<u8>> = None;
    let mut ui_files = Vec::new();

    if path.is_dir() {
        let scripts_dir = path.join("scripts");
        if scripts_dir.is_dir() {
            collect_dir_scripts(&scripts_dir, &scripts_dir, &mut lua_scripts)?;
        }
        for wasm_name in [
            horizon_mod_package::SMOD_WASM,
            horizon_mod_package::manifest::WASM,
        ] {
            let p = path.join(wasm_name);
            if p.is_file() {
                let meta = std::fs::metadata(&p).map_err(|e| e.to_string())?;
                if meta.len() > MAX_SMOD_WASM_BYTES {
                    return Err(format!("{wasm_name} exceeds 16 MiB"));
                }
                let bytes = std::fs::read(&p).map_err(|e| e.to_string())?;
                if bytes.starts_with(b"\0asm") {
                    wasm_bytes = Some(bytes);
                    break;
                }
            }
        }
        let ui_dir = path.join(&ui_prefix);
        if ui_dir.is_dir() {
            collect_dir_ui(&ui_dir, &ui_dir, &mut ui_files)?;
        }
    } else {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
        let mut names: Vec<String> = zip
            .file_names()
            .filter_map(|r| r.ok().map(|s| s.into_owned()))
            .collect();
        names.sort();

        for name in &names {
            if name.ends_with('/') {
                continue;
            }
            if name.starts_with("scripts/") && name.ends_with(".lua") {
                let entry = zip.by_name(name).map_err(|e| e.to_string())?;
                if entry.size() > MAX_SCRIPT_BYTES {
                    return Err(format!("{name} exceeds 1 MiB"));
                }
                let mut text = String::new();
                entry
                    .take(MAX_SCRIPT_BYTES + 1)
                    .read_to_string(&mut text)
                    .map_err(|e| format!("{name}: {e}"))?;
                lua_scripts.push((name.clone(), text));
            } else if name.starts_with(&ui_prefix) && name.ends_with(".json") {
                let entry = zip.by_name(name).map_err(|e| e.to_string())?;
                let mut buf = Vec::new();
                entry
                    .take(MAX_SCRIPT_BYTES + 1)
                    .read_to_end(&mut buf)
                    .map_err(|e| format!("{name}: {e}"))?;
                let parsed: DeclarativeUiFile =
                    serde_json::from_slice(&buf).map_err(|e| format!("{name}: {e}"))?;
                ui_files.push((name.clone(), parsed));
            }
        }
        for wasm_name in [
            horizon_mod_package::SMOD_WASM,
            horizon_mod_package::manifest::WASM,
        ] {
            if let Ok(entry) = zip.by_name(wasm_name) {
                if entry.size() > MAX_SMOD_WASM_BYTES {
                    return Err(format!("{wasm_name} exceeds 16 MiB"));
                }
                let mut buf = Vec::new();
                entry
                    .take(MAX_SMOD_WASM_BYTES + 1)
                    .read_to_end(&mut buf)
                    .map_err(|e| format!("{wasm_name}: {e}"))?;
                if buf.starts_with(b"\0asm") {
                    wasm_bytes = Some(buf);
                    break;
                }
            }
        }
    }

    lua_scripts.sort_by(|a, b| a.0.cmp(&b.0));
    ui_files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(SmodExtras {
        lua_scripts,
        wasm_bytes,
        ui_files,
    })
}

fn collect_dir_scripts(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, String)>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_dir_scripts(root, &p, out)?;
        } else if p.extension().is_some_and(|e| e == "lua") {
            let meta = std::fs::metadata(&p).map_err(|e| e.to_string())?;
            if meta.len() > MAX_SCRIPT_BYTES {
                return Err(format!("{} exceeds 1 MiB", p.display()));
            }
            let rel = p
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&p).map_err(|e| e.to_string())?;
            out.push((format!("scripts/{rel}"), text));
        }
    }
    Ok(())
}

fn collect_dir_ui(
    root: &Path,
    dir: &Path,
    out: &mut Vec<(String, DeclarativeUiFile)>,
) -> Result<(), String> {
    let entries = std::fs::read_dir(dir).map_err(|e| e.to_string())?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_dir_ui(root, &p, out)?;
        } else if p.extension().is_some_and(|e| e == "json") {
            let rel = p
                .strip_prefix(root)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            let raw = std::fs::read(&p).map_err(|e| e.to_string())?;
            let parsed: DeclarativeUiFile =
                serde_json::from_slice(&raw).map_err(|e| format!("{rel}: {e}"))?;
            out.push((rel, parsed));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_smod_zip(dir: &Path, id: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let path = dir.join(format!("{id}.smod"));
        let file = std::fs::File::create(&path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        let manifest = format!(
            "id = \"{id}\"\nname = \"{id}\"\nversion = \"1.0.0\"\napi = \"0.2\"\nside = \"both\"\ncapabilities = [\"registries\"]\n"
        );
        zip.start_file("shulk-mod.toml", opts).unwrap();
        zip.write_all(manifest.as_bytes()).unwrap();
        for (name, bytes) in files {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap();
        path
    }

    #[test]
    fn lua_sandbox_strips_os_and_catches_infinite_loop() {
        let mut vm = LuaModVm::new(
            "bad_mod".into(),
            &[(
                "scripts/main.lua".into(),
                r#"
                    assert(os == nil and io == nil and debug == nil and package == nil)
                    shulk.on("tick", function()
                        while true do end
                    end)
                "#
                .into(),
            )],
            ModStorage::default(),
        )
        .unwrap();
        let mut ui = UiRegistry::default();
        let err = vm
            .dispatch(&SmodEvent::Tick { tick: 1 }, &SmodContext::default(), &mut ui, None)
            .unwrap_err();
        assert!(err.contains("instruction budget"), "{err}");
    }

    #[test]
    fn lua_events_storage_ui_and_actions_work_end_to_end() {
        let tmp = tempfile::tempdir().unwrap();
        let script = r#"
            shulk.on("load", function()
                local count = shulk.storage.get("uses") or 0
                shulk.ui.set_hud({
                    id = "counter",
                    anchor = "top_left",
                    title = "Arcane",
                    widgets = {
                        { type = "label", text = "Uses: " .. tostring(count) }
                    }
                })
                shulk.ui.set_tab({
                    id = "arcane_tab",
                    title = "Arcane",
                    widgets = {
                        { type = "button", id = "cast", label = "Cast Boost", action = "cast_boost" }
                    }
                })
            end)
            shulk.on("item_use", function(e)
                if e.item == "arcane:staff" then
                    local count = (shulk.storage.get("uses") or 0) + 1
                    shulk.storage.set("uses", count)
                    shulk.chat("Cast #" .. tostring(count))
                    shulk.input.rumble(0.4, 0.8, 120)
                    shulk.world.play_sound("minecraft:entity.experience_orb.pickup", 1.0, 1.2)
                end
            end)
            shulk.on("ui_action", function(e)
                if e.action == "cast_boost" then
                    shulk.player.heal(4.0)
                end
            end)
        "#;
        let smod = write_smod_zip(tmp.path(), "arcane", &[("scripts/main.lua", script.as_bytes())]);
        let storage_dir = tmp.path().join("smod-data");
        let mut rt = SmodRuntime::new();
        rt.storage_dir = Some(storage_dir.clone());
        let _ = rt.load_sources(vec![LoadedSmodSource {
            id: "arcane".into(),
            path: smod.clone(),
        }]);
        assert_eq!(rt.ui.huds.len(), 1);
        assert_eq!(rt.ui.bottom_tabs.len(), 1);
        assert_eq!(rt.ui.bottom_tabs[0].title, "Arcane");

        let ctx = SmodContext::default();
        let (_, actions) = rt.dispatch(
            &SmodEvent::ItemUse {
                item: "arcane:staff",
                count: 1,
                sneaking: false,
            },
            &ctx,
            None,
        );
        assert!(actions.iter().any(|a| matches!(a, SmodAction::ChatMessage { text } if text == "Cast #1")));
        assert!(actions.iter().any(|a| matches!(a, SmodAction::Rumble { duration_ms: 120, .. })));

        let (handled, ui_actions) = rt.dispatch(
            &SmodEvent::UiAction {
                mod_id: "arcane",
                action: "cast_boost",
                value: None,
            },
            &ctx,
            None,
        );
        assert!(!handled || ui_actions.len() == 1);
        assert_eq!(ui_actions, vec![SmodAction::HealPlayer { amount: 4.0 }]);

        // Persist and reload storage to confirm durability.
        rt.flush_storage();
        assert!(storage_dir.join("arcane.json").is_file());
        let mut rt2 = SmodRuntime::new();
        rt2.storage_dir = Some(storage_dir);
        let _ = rt2.load_sources(vec![LoadedSmodSource {
            id: "arcane".into(),
            path: smod,
        }]);
        let (_, actions2) = rt2.dispatch(
            &SmodEvent::ItemUse {
                item: "arcane:staff",
                count: 1,
                sneaking: false,
            },
            &ctx,
            None,
        );
        assert!(actions2.iter().any(|a| matches!(a, SmodAction::ChatMessage { text } if text == "Cast #2")));
    }

    #[test]
    fn wasm_smod_runs_hooks_and_enforces_fuel_budget() {
        let wat_src = r#"
            (module
                (import "shulk" "chat" (func $chat (param i32 i32)))
                (import "shulk" "rumble" (func $rumble (param f32 f32 i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "hello from wasm")
                (func (export "smod_on_load")
                    (call $chat (i32.const 0) (i32.const 15))
                    (call $rumble (f32.const 0.5) (f32.const 0.7) (i32.const 80))
                )
                (func (export "smod_on_tick") (param i64)
                    (loop $inf
                        br $inf
                    )
                )
            )
        "#;
        let wasm_bytes = wat::parse_str(wat_src).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let smod = write_smod_zip(tmp.path(), "wasm_demo", &[("smod.wasm", &wasm_bytes)]);
        // Confirm horizon-mod-package accepts .smod with smod.wasm too!
        let pkg = horizon_mod_package::Package::read(&smod).unwrap();
        assert_eq!(pkg.manifest.id, "wasm_demo");

        let mut rt = SmodRuntime::new();
        let load_actions = rt.load_sources(vec![LoadedSmodSource {
            id: "wasm_demo".into(),
            path: smod,
        }]);
        assert!(load_actions
            .iter()
            .any(|a| matches!(a, SmodAction::ChatMessage { text } if text == "hello from wasm")));
        assert!(load_actions
            .iter()
            .any(|a| matches!(a, SmodAction::Rumble { duration_ms: 80, .. })));

        // Infinite loop in smod_on_tick must trap cleanly via fuel budget without hanging!
        let (_, _) = rt.dispatch(&SmodEvent::Tick { tick: 1 }, &SmodContext::default(), None);
    }
}
