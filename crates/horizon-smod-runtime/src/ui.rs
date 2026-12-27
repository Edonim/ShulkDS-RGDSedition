//! Declarative and script-driven UI, HUD, dual-screen bottom-tab, radial-menu,
//! and controller-action definitions for ShulkDS `.smod` mods.

use serde::{Deserialize, Serialize};

/// Screen corner or edge anchor for a custom HUD overlay.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HudAnchor {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    TopCenter,
}

/// Element drawn inside a custom HUD overlay card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HudWidget {
    Label {
        text: String,
        #[serde(default)]
        color: Option<u32>,
        #[serde(default = "default_scale")]
        scale: f32,
    },
    ProgressBar {
        #[serde(default)]
        label: String,
        /// `0.0..=1.0` fill fraction.
        value: f32,
        #[serde(default = "default_bar_color")]
        color: u32,
    },
    ItemIcon {
        item: String,
        #[serde(default = "default_count")]
        count: u8,
        #[serde(default)]
        label: Option<String>,
    },
}

/// A custom HUD overlay registered by a `.smod`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HudOverlayDef {
    pub id: String,
    #[serde(default)]
    pub mod_id: String,
    #[serde(default)]
    pub anchor: HudAnchor,
    #[serde(default)]
    pub offset_x: f32,
    #[serde(default)]
    pub offset_y: f32,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default = "default_bg_alpha")]
    pub bg_alpha: u8,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub widgets: Vec<HudWidget>,
}

/// Interactive widget rendered inside a ShulkDS bottom-screen mod tab or top-screen modal screen.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiWidget {
    Label {
        text: String,
        #[serde(default = "default_scale")]
        scale: f32,
        #[serde(default)]
        color: Option<u32>,
        #[serde(default)]
        centered: bool,
    },
    Button {
        id: String,
        label: String,
        action: String,
        #[serde(default)]
        accent: Option<u32>,
        #[serde(default = "default_true")]
        enabled: bool,
    },
    Toggle {
        id: String,
        label: String,
        action: String,
        #[serde(default)]
        value: bool,
    },
    ProgressBar {
        #[serde(default)]
        label: String,
        /// `0.0..=1.0` fill fraction.
        value: f32,
        #[serde(default = "default_bar_color")]
        color: u32,
    },
    ItemSlot {
        id: String,
        item: String,
        #[serde(default = "default_count")]
        count: u8,
        #[serde(default)]
        label: Option<String>,
        #[serde(default)]
        action: Option<String>,
    },
    Spacer {
        #[serde(default = "default_spacer")]
        height: f32,
    },
    Row {
        widgets: Vec<UiWidget>,
    },
}

/// A ShulkDS-exclusive bottom-screen dashboard tab registered by a `.smod`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BottomTabDef {
    pub id: String,
    #[serde(default)]
    pub mod_id: String,
    pub title: String,
    #[serde(default)]
    pub icon_item: Option<String>,
    #[serde(default)]
    pub widgets: Vec<UiWidget>,
}

/// An interactive top-screen modal menu opened by a `.smod`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ModScreenDef {
    pub id: String,
    #[serde(default)]
    pub mod_id: String,
    pub title: String,
    #[serde(default = "default_screen_w")]
    pub width: f32,
    #[serde(default = "default_screen_h")]
    pub height: f32,
    #[serde(default)]
    pub widgets: Vec<UiWidget>,
}

/// A custom entry added to ShulkDS's controller radial menu.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RadialEntryDef {
    pub id: String,
    #[serde(default)]
    pub mod_id: String,
    pub label: String,
    #[serde(default)]
    pub icon_item: Option<String>,
    pub action: String,
}

/// A custom controller button action registered by a `.smod`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControllerActionDef {
    pub id: String,
    #[serde(default)]
    pub mod_id: String,
    pub label: String,
    /// Button name such as `"dpad_up"`, `"dpad_down"`, `"dpad_left"`, `"dpad_right"`,
    /// `"left_stick"`, `"right_stick"`, `"select"`, `"north"`, `"west"`.
    pub button: String,
    /// Optional modifier button that must be held simultaneously (e.g. `"left_bumper"`).
    #[serde(default)]
    pub chord: Option<String>,
    pub action: String,
}

/// Declarative `data/<id>/horizon/ui/*.json` file schema.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct DeclarativeUiFile {
    #[serde(default)]
    pub huds: Vec<HudOverlayDef>,
    #[serde(default)]
    pub bottom_tabs: Vec<BottomTabDef>,
    #[serde(default)]
    pub radial_entries: Vec<RadialEntryDef>,
    #[serde(default)]
    pub controller_actions: Vec<ControllerActionDef>,
}

/// Central registry of all active `.smod` HUD overlays, bottom-screen tabs,
/// open modal screen, radial menu entries, and controller action bindings.
#[derive(Clone, Debug, Default)]
pub struct UiRegistry {
    pub huds: Vec<HudOverlayDef>,
    pub bottom_tabs: Vec<BottomTabDef>,
    pub active_screen: Option<ModScreenDef>,
    pub radial_entries: Vec<RadialEntryDef>,
    pub controller_actions: Vec<ControllerActionDef>,
}

const MAX_HUDS: usize = 16;
const MAX_BOTTOM_TABS: usize = 4;
const MAX_RADIAL_ENTRIES: usize = 8;
const MAX_CONTROLLER_ACTIONS: usize = 16;

impl UiRegistry {
    pub fn is_empty(&self) -> bool {
        self.huds.is_empty()
            && self.bottom_tabs.is_empty()
            && self.active_screen.is_none()
            && self.radial_entries.is_empty()
            && self.controller_actions.is_empty()
    }

    pub fn clear(&mut self) {
        self.huds.clear();
        self.bottom_tabs.clear();
        self.active_screen = None;
        self.radial_entries.clear();
        self.controller_actions.clear();
    }

    pub fn upsert_hud(&mut self, mut def: HudOverlayDef, mod_id: &str) {
        if def.mod_id.is_empty() {
            def.mod_id = mod_id.to_owned();
        }
        if let Some(existing) = self
            .huds
            .iter_mut()
            .find(|h| h.mod_id == def.mod_id && h.id == def.id)
        {
            *existing = def;
        } else if self.huds.len() < MAX_HUDS {
            self.huds.push(def);
        }
    }

    pub fn remove_hud(&mut self, mod_id: &str, id: &str) {
        self.huds.retain(|h| !(h.mod_id == mod_id && h.id == id));
    }

    pub fn upsert_bottom_tab(&mut self, mut def: BottomTabDef, mod_id: &str) {
        if def.mod_id.is_empty() {
            def.mod_id = mod_id.to_owned();
        }
        if let Some(existing) = self
            .bottom_tabs
            .iter_mut()
            .find(|t| t.mod_id == def.mod_id && t.id == def.id)
        {
            *existing = def;
        } else if self.bottom_tabs.len() < MAX_BOTTOM_TABS {
            self.bottom_tabs.push(def);
        }
    }

    pub fn remove_bottom_tab(&mut self, mod_id: &str, id: &str) {
        self.bottom_tabs
            .retain(|t| !(t.mod_id == mod_id && t.id == id));
    }

    pub fn open_screen(&mut self, mut def: ModScreenDef, mod_id: &str) {
        if def.mod_id.is_empty() {
            def.mod_id = mod_id.to_owned();
        }
        self.active_screen = Some(def);
    }

    pub fn close_screen(&mut self) {
        self.active_screen = None;
    }

    pub fn upsert_radial(&mut self, mut def: RadialEntryDef, mod_id: &str) {
        if def.mod_id.is_empty() {
            def.mod_id = mod_id.to_owned();
        }
        if let Some(existing) = self
            .radial_entries
            .iter_mut()
            .find(|r| r.mod_id == def.mod_id && r.id == def.id)
        {
            *existing = def;
        } else if self.radial_entries.len() < MAX_RADIAL_ENTRIES {
            self.radial_entries.push(def);
        }
    }

    pub fn upsert_controller_action(&mut self, mut def: ControllerActionDef, mod_id: &str) {
        if def.mod_id.is_empty() {
            def.mod_id = mod_id.to_owned();
        }
        if let Some(existing) = self
            .controller_actions
            .iter_mut()
            .find(|c| c.mod_id == def.mod_id && c.id == def.id)
        {
            *existing = def;
        } else if self.controller_actions.len() < MAX_CONTROLLER_ACTIONS {
            self.controller_actions.push(def);
        }
    }

    pub fn apply_declarative_file(&mut self, mod_id: &str, file: DeclarativeUiFile) {
        for hud in file.huds {
            self.upsert_hud(hud, mod_id);
        }
        for tab in file.bottom_tabs {
            self.upsert_bottom_tab(tab, mod_id);
        }
        for radial in file.radial_entries {
            self.upsert_radial(radial, mod_id);
        }
        for bind in file.controller_actions {
            self.upsert_controller_action(bind, mod_id);
        }
    }
}

fn default_scale() -> f32 {
    1.0
}
fn default_bar_color() -> u32 {
    0xFF4CAF50
}
fn default_count() -> u8 {
    1
}
fn default_bg_alpha() -> u8 {
    170
}
fn default_true() -> bool {
    true
}
fn default_spacer() -> f32 {
    6.0
}
fn default_screen_w() -> f32 {
    240.0
}
fn default_screen_h() -> f32 {
    160.0
}
