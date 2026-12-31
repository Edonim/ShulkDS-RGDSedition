//! Top-screen Shulk Server menu for `shulk.sensh.in` (opened with D-Pad Right).
//!
//! Styled in the `shulk.sensh.in` Royal Shulker Obsidian theme: deep velvety
//! shulker-plum surfaces, crisp pixel-snapped amethyst borders, `shulkds/server_logo`,
//! integrated segmented tabs, framed `shulkds/dim_*` dimension icons, 12x12 player
//! heads, master-detail Enchants browser, sleek scrollbars, and context-aware
//! controller keycaps.
//!
//! Full controller, keyboard, mouse, and touch navigation:
//! - `LB` / `RB` / `Tab`: switch tabs (`Homes`, `TPA`, `Enchants`, `Commands`)
//! - `D-Pad` / `Left Stick` / `WASD` / `Arrows` / `Wheel`: move & scroll
//! - `A` / `Enter` / tap: activate focused control
//! - `X`: quick Delete selected home / Deny selected TPA request
//! - `Y` / `R`: refresh live snapshot from `ShulkCore`
//! - `B` / `Start` / `Esc` / tap outside / `×`: close menu (or cancel Set Home)

use super::{Game, Screen};
use horizon_client::gamepad::Button;
use horizon_client::hud::HudBatch;
use serde::Deserialize;

pub(super) const HELLO_CHANNEL: &str = "shulkds:hello";
pub(super) const SERVER_MENU_CHANNEL: &str = "shulkds:server_menu";
pub(super) const SHULK_SERVER_ADDR: &str = "shulk.sensh.in";

const VISIBLE_HOME_ROWS: usize = 4;
const VISIBLE_TPA_ROWS: usize = 5;
const VISIBLE_ENCHANT_ROWS: usize = 6;
const VISIBLE_COMMAND_ROWS: usize = 4;
const LOGO_ASPECT: f32 = 1024.0 / 259.0;

const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_le_bytes([r, g, b, a])
}

// Royal Shulker Obsidian palette matching `shulk.sensh.in` branding with calm hierarchy.
const BACKDROP_DIM: u32 = rgba(8, 4, 15, 172);
const SHADOW_SOFT: u32 = rgba(0, 0, 0, 118);
const SHADOW_OUTER: u32 = rgba(0, 0, 0, 52);

// Shell & chrome.
const FRAME_OUTER: u32 = rgba(11, 6, 19, 255);
const FRAME_BEVEL_HI: u32 = rgba(154, 102, 224, 232);
const FRAME_BEVEL_LO: u32 = rgba(62, 34, 98, 255);
const FRAME_CORNER_GLINT: u32 = rgba(226, 188, 255, 225);
const SHELL_BG: u32 = rgba(24, 15, 38, 248);

const HEADER_TOP: u32 = rgba(54, 26, 90, 255);
const HEADER_BOT: u32 = rgba(38, 18, 66, 255);
const HEADER_DIVIDER: u32 = rgba(138, 86, 206, 220);

const TAB_BAR_BG: u32 = rgba(17, 10, 28, 255);
const TAB_BAR_DIVIDER: u32 = rgba(74, 44, 112, 185);
const TAB_ACTIVE_BG: u32 = rgba(64, 34, 106, 255);
const TAB_HOVER_BG: u32 = rgba(44, 26, 70, 220);
const TAB_ACCENT: u32 = rgba(208, 154, 255, 255);

const WELL_BG: u32 = rgba(14, 8, 23, 238);
const WELL_BORDER_HI: u32 = rgba(7, 3, 13, 255);
const WELL_BORDER_LO: u32 = rgba(72, 44, 110, 155);

const FOOTER_BG: u32 = rgba(18, 11, 30, 255);
const FOOTER_DIVIDER: u32 = rgba(66, 40, 100, 175);

// Interactive card / row surfaces.
const ROW_BG: u32 = rgba(34, 22, 52, 242);
const ROW_BORDER: u32 = rgba(68, 44, 102, 175);
const ROW_HOVER_BG: u32 = rgba(47, 30, 72, 248);
const ROW_HOVER_BORDER: u32 = rgba(118, 78, 172, 215);
const ROW_FOCUS_BG: u32 = rgba(64, 36, 102, 255);
const ROW_FOCUS_BORDER: u32 = rgba(196, 142, 255, 245);
const ROW_ACCENT: u32 = rgba(226, 184, 255, 255);

// Detail card & inset surfaces.
const DETAIL_BG: u32 = rgba(28, 18, 44, 246);
const DETAIL_BORDER: u32 = rgba(92, 58, 140, 195);
const DETAIL_DIVIDER: u32 = rgba(84, 52, 128, 145);
const OBTAIN_BG: u32 = rgba(18, 11, 30, 240);

// Primary action button (`+ Set Home Here`).
const PRIMARY_BG: u32 = rgba(78, 42, 126, 250);
const PRIMARY_BORDER: u32 = rgba(142, 92, 208, 225);
const PRIMARY_FOCUS_BG: u32 = rgba(108, 56, 174, 255);
const PRIMARY_FOCUS_BORDER: u32 = rgba(222, 178, 255, 255);

// Quiet danger button (unfocused subtle rose -> focused vivid crimson).
const DANGER_QUIET_BG: u32 = rgba(54, 22, 34, 232);
const DANGER_QUIET_BORDER: u32 = rgba(114, 48, 66, 180);
const DANGER_QUIET_FG: u32 = rgba(224, 144, 158, 255);
const DANGER_FOCUS_BG: u32 = rgba(176, 42, 56, 255);
const DANGER_FOCUS_BORDER: u32 = rgba(255, 134, 146, 255);

// Success / TPA accept surfaces.
const SUCCESS_BG: u32 = rgba(24, 58, 44, 246);
const SUCCESS_BORDER: u32 = rgba(64, 148, 98, 200);
const SUCCESS_FOCUS_BG: u32 = rgba(36, 94, 66, 255);
const SUCCESS_FOCUS_BORDER: u32 = rgba(118, 238, 162, 255);
const SUCCESS_ACCENT: u32 = rgba(102, 236, 152, 255);

// Keycaps, utility buttons & scrollbars.
const KEYCAP_BG: u32 = rgba(48, 28, 76, 255);
const KEYCAP_BORDER: u32 = rgba(122, 82, 178, 210);
const UTIL_BG: u32 = rgba(38, 20, 64, 230);
const UTIL_HOVER_BG: u32 = rgba(76, 42, 122, 255);
const UTIL_BORDER: u32 = rgba(112, 74, 166, 195);
const SCROLL_TRACK: u32 = rgba(28, 17, 44, 225);
const SCROLL_THUMB: u32 = rgba(146, 98, 212, 230);

// Text hierarchy.
const TEXT_WHITE: u32 = rgba(252, 248, 255, 255);
const TEXT_FOCUS: u32 = rgba(255, 236, 124, 255);
const TEXT_SUB: u32 = rgba(186, 170, 212, 255);
const TEXT_MUTED: u32 = rgba(142, 124, 170, 255);
const TEXT_LAVENDER: u32 = rgba(224, 192, 255, 255);
const TEXT_CURSE: u32 = rgba(255, 114, 118, 255);
const TEXT_MINT: u32 = rgba(146, 242, 180, 255);
const TEXT_BANNER: u32 = rgba(255, 236, 176, 255);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(super) enum ServerMenuTab {
    #[default]
    Homes,
    Tpa,
    Enchants,
    Commands,
}

impl ServerMenuTab {
    pub(super) const ALL: [Self; 4] = [Self::Homes, Self::Tpa, Self::Enchants, Self::Commands];

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Homes => "Homes",
            Self::Tpa => "TPA",
            Self::Enchants => "Enchants",
            Self::Commands => "Commands",
        }
    }

    pub(super) fn next(self) -> Self {
        match self {
            Self::Homes => Self::Tpa,
            Self::Tpa => Self::Enchants,
            Self::Enchants => Self::Commands,
            Self::Commands => Self::Homes,
        }
    }

    pub(super) fn prev(self) -> Self {
        match self {
            Self::Homes => Self::Commands,
            Self::Tpa => Self::Homes,
            Self::Enchants => Self::Tpa,
            Self::Commands => Self::Enchants,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct ServerHomeEntry {
    pub(super) name: String,
    #[serde(default)]
    pub(super) world: String,
    #[serde(default)]
    pub(super) x: i32,
    #[serde(default)]
    pub(super) y: i32,
    #[serde(default)]
    pub(super) z: i32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct ServerTpaRequest {
    pub(super) name: String,
    #[serde(default, rename = "expiresIn")]
    pub(super) expires_in: u32,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct ServerPlayerEntry {
    pub(super) name: String,
    #[serde(default)]
    pub(super) prefix: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct ServerEnchantEntry {
    #[serde(default)]
    pub(super) id: String,
    #[serde(default)]
    pub(super) name: String,
    #[serde(default)]
    pub(super) item: String,
    #[serde(default, rename = "maxLevel")]
    pub(super) max_level: u32,
    #[serde(default)]
    pub(super) curse: bool,
    #[serde(default)]
    pub(super) summary: String,
    #[serde(default)]
    pub(super) obtain: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CommandMode {
    Run,
    Suggest,
    Url,
}

fn default_command_mode() -> String {
    "run".to_string()
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct ServerCommandEntry {
    #[serde(default)]
    pub(super) cmd: String,
    #[serde(default)]
    pub(super) label: String,
    #[serde(default)]
    pub(super) desc: String,
    #[serde(default = "default_command_mode")]
    pub(super) mode: String,
}

impl ServerCommandEntry {
    fn command_mode(&self) -> CommandMode {
        match self.mode.trim().to_ascii_lowercase().as_str() {
            "suggest" => CommandMode::Suggest,
            "url" => CommandMode::Url,
            _ => CommandMode::Run,
        }
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub(super) struct ServerBadgeEntry {
    #[serde(default)]
    pub(super) label: String,
    #[serde(default)]
    pub(super) value: String,
    #[serde(default)]
    pub(super) color: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
struct ServerMenuSnapshot {
    #[serde(default)]
    server: String,
    #[serde(default, rename = "combatSeconds")]
    combat_seconds: u32,
    #[serde(default, rename = "maxHomes")]
    max_homes: i32,
    #[serde(default, rename = "unlimitedHomes")]
    unlimited_homes: bool,
    #[serde(default)]
    homes: Vec<ServerHomeEntry>,
    #[serde(default, rename = "tpaRequests")]
    tpa_requests: Vec<ServerTpaRequest>,
    #[serde(default)]
    players: Vec<ServerPlayerEntry>,
    #[serde(default)]
    enchants: Vec<ServerEnchantEntry>,
    #[serde(default)]
    commands: Vec<ServerCommandEntry>,
    #[serde(default)]
    banner: String,
    #[serde(default)]
    badges: Vec<ServerBadgeEntry>,
}

#[derive(Clone, Debug)]
struct HitRect {
    rect: [f32; 4],
    action: MenuAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum MenuAction {
    Tab(ServerMenuTab),
    Refresh,
    Close,
    TpHome(String),
    DelHome(String),
    StartSetHome,
    SubmitSetHome,
    CancelSetHome,
    FocusHomeInput,
    AcceptTpa(String),
    DenyTpa(String),
    SendTpa(String),
    SelectEnchant(usize),
    RunCommand(String),
    SuggestCommand(String),
    OpenUrl(String),
}

struct QuickCommand {
    title: &'static str,
    subtitle: &'static str,
    badge: &'static str,
    command: &'static str,
    sync_only: bool,
}

const QUICK_COMMANDS: &[QuickCommand] = &[
    QuickCommand {
        title: "Spawn Hub",
        subtitle: "Return to the sky-island sanctuary (5s)",
        badge: "/spawn",
        command: "/spawn",
        sync_only: false,
    },
    QuickCommand {
        title: "Homes List",
        subtitle: "Print all saved homes in chat",
        badge: "/homes",
        command: "/homes",
        sync_only: false,
    },
    QuickCommand {
        title: "Server Rules",
        subtitle: "Display Shulk Server rules in chat",
        badge: "/rules",
        command: "/rules",
        sync_only: false,
    },
    QuickCommand {
        title: "Sync Server Data",
        subtitle: "Refresh live homes, TPA & players",
        badge: "SYNC",
        command: "",
        sync_only: true,
    },
];

#[derive(Clone, Debug, Default)]
pub(super) struct ServerMenuState {
    pub(super) tab: ServerMenuTab,
    pub(super) selected: usize,
    focus_col: usize,
    scroll: usize,
    pub(super) server_name: String,
    pub(super) combat_seconds: u32,
    pub(super) max_homes: i32,
    pub(super) unlimited_homes: bool,
    pub(super) homes: Vec<ServerHomeEntry>,
    pub(super) tpa_requests: Vec<ServerTpaRequest>,
    pub(super) players: Vec<ServerPlayerEntry>,
    pub(super) enchants: Vec<ServerEnchantEntry>,
    pub(super) commands: Vec<ServerCommandEntry>,
    pub(super) banner: String,
    pub(super) badges: Vec<ServerBadgeEntry>,
    pub(super) loaded: bool,
    pub(super) setting_home: bool,
    pub(super) home_name_input: String,
    panel_bounds: [f32; 4],
    hits: Vec<HitRect>,
}

impl ServerMenuState {
    pub(super) fn apply_payload(&mut self, bytes: &[u8]) -> bool {
        let Ok(snap) = serde_json::from_slice::<ServerMenuSnapshot>(bytes) else {
            return false;
        };
        if !snap.server.is_empty() {
            self.server_name = snap.server;
        }
        self.combat_seconds = snap.combat_seconds;
        self.max_homes = snap.max_homes;
        self.unlimited_homes = snap.unlimited_homes;
        self.homes = snap.homes;
        self.tpa_requests = snap.tpa_requests;
        self.players = snap.players;
        self.enchants = snap.enchants;
        self.commands = snap.commands;
        self.banner = snap.banner;
        self.badges = snap.badges;
        self.loaded = true;
        self.clamp_selection();
        true
    }

    pub(super) fn command_count(&self) -> usize {
        if self.commands.is_empty() {
            QUICK_COMMANDS.len()
        } else {
            self.commands.len()
        }
    }

    pub(super) fn reset_for_disconnect(&mut self) {
        *self = Self::default();
    }

    pub(super) fn item_count(&self) -> usize {
        match self.tab {
            ServerMenuTab::Homes => {
                if self.setting_home {
                    1
                } else {
                    self.homes.len() + 1
                }
            }
            ServerMenuTab::Tpa => self.tpa_requests.len() + self.players.len(),
            ServerMenuTab::Enchants => self.enchants.len(),
            ServerMenuTab::Commands => self.command_count(),
        }
    }

    fn row_col_count(&self, row: usize) -> usize {
        match self.tab {
            ServerMenuTab::Homes => {
                if self.setting_home || row < self.homes.len() {
                    2
                } else {
                    1
                }
            }
            ServerMenuTab::Tpa => {
                if row < self.tpa_requests.len() {
                    2
                } else {
                    1
                }
            }
            ServerMenuTab::Enchants | ServerMenuTab::Commands => 1,
        }
    }

    fn visible_rows(&self) -> usize {
        match self.tab {
            ServerMenuTab::Homes => VISIBLE_HOME_ROWS,
            ServerMenuTab::Tpa => VISIBLE_TPA_ROWS,
            ServerMenuTab::Enchants => VISIBLE_ENCHANT_ROWS,
            ServerMenuTab::Commands => VISIBLE_COMMAND_ROWS,
        }
    }

    fn scrollable_total(&self) -> usize {
        match self.tab {
            ServerMenuTab::Homes if !self.setting_home => self.homes.len(),
            ServerMenuTab::Tpa => self.tpa_requests.len() + self.players.len(),
            ServerMenuTab::Enchants => self.enchants.len(),
            ServerMenuTab::Commands => self.command_count(),
            _ => 0,
        }
    }

    fn scroll_by(&mut self, delta_rows: isize) -> bool {
        let total = self.scrollable_total();
        let vis = self.visible_rows();
        let max_scroll = total.saturating_sub(vis);
        if max_scroll == 0 {
            return false;
        }
        let next = (self.scroll as isize + delta_rows).clamp(0, max_scroll as isize) as usize;
        if next != self.scroll {
            self.scroll = next;
            true
        } else {
            false
        }
    }

    fn ensure_visible(&mut self) {
        match self.tab {
            ServerMenuTab::Homes if !self.setting_home => {
                let home_count = self.homes.len();
                if self.selected < home_count {
                    if self.selected < self.scroll {
                        self.scroll = self.selected;
                    } else if self.selected >= self.scroll + VISIBLE_HOME_ROWS {
                        self.scroll = self.selected + 1 - VISIBLE_HOME_ROWS;
                    }
                }
                let max_scroll = home_count.saturating_sub(VISIBLE_HOME_ROWS);
                self.scroll = self.scroll.min(max_scroll);
            }
            ServerMenuTab::Tpa => {
                let total = self.item_count();
                if self.selected < self.scroll {
                    self.scroll = self.selected;
                } else if self.selected >= self.scroll + VISIBLE_TPA_ROWS {
                    self.scroll = self.selected + 1 - VISIBLE_TPA_ROWS;
                }
                let max_scroll = total.saturating_sub(VISIBLE_TPA_ROWS);
                self.scroll = self.scroll.min(max_scroll);
            }
            ServerMenuTab::Enchants => {
                let total = self.enchants.len();
                if self.selected < self.scroll {
                    self.scroll = self.selected;
                } else if self.selected >= self.scroll + VISIBLE_ENCHANT_ROWS {
                    self.scroll = self.selected + 1 - VISIBLE_ENCHANT_ROWS;
                }
                let max_scroll = total.saturating_sub(VISIBLE_ENCHANT_ROWS);
                self.scroll = self.scroll.min(max_scroll);
            }
            ServerMenuTab::Commands => {
                let total = self.command_count();
                if self.selected < self.scroll {
                    self.scroll = self.selected;
                } else if self.selected >= self.scroll + VISIBLE_COMMAND_ROWS {
                    self.scroll = self.selected + 1 - VISIBLE_COMMAND_ROWS;
                }
                let max_scroll = total.saturating_sub(VISIBLE_COMMAND_ROWS);
                self.scroll = self.scroll.min(max_scroll);
            }
            _ => {
                self.scroll = 0;
            }
        }
    }

    fn clamp_selection(&mut self) {
        let count = self.item_count();
        if count == 0 {
            self.selected = 0;
            self.focus_col = 0;
            self.scroll = 0;
            return;
        }
        if self.selected >= count {
            self.selected = count - 1;
        }
        let cols = self.row_col_count(self.selected);
        if self.focus_col >= cols {
            self.focus_col = cols - 1;
        }
        self.ensure_visible();
    }
}

pub(super) fn is_shulk_server_address(addr: &str) -> bool {
    let trimmed = addr.trim();
    let host = trimmed
        .split(':')
        .next()
        .unwrap_or(trimmed)
        .trim_end_matches('.');
    host.eq_ignore_ascii_case(SHULK_SERVER_ADDR)
        || host.eq_ignore_ascii_case(&format!("mc.{SHULK_SERVER_ADDR}"))
}

fn wrap_text_lines(
    atlas: &horizon_client::hud::HudAtlas,
    text: &str,
    max_w: f32,
    scale: f32,
    max_lines: usize,
) -> Vec<String> {
    if max_lines == 0 || text.trim().is_empty() {
        return Vec::new();
    }
    let limit = (max_w / scale.max(0.1)).max(16.0);
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let candidate = if current.is_empty() {
            word.to_string()
        } else {
            format!("{current} {word}")
        };
        if HudBatch::text_width(atlas, &candidate) <= limit || current.is_empty() {
            current = candidate;
        } else {
            lines.push(current);
            if lines.len() >= max_lines {
                if let Some(last) = lines.last_mut() {
                    while !last.is_empty()
                        && HudBatch::text_width(atlas, &format!("{last}...")) > limit
                    {
                        last.pop();
                    }
                    last.push_str("...");
                }
                return lines;
            }
            current = word.to_string();
        }
    }
    if !current.is_empty() && lines.len() < max_lines {
        if HudBatch::text_width(atlas, &current) > limit {
            while !current.is_empty()
                && HudBatch::text_width(atlas, &format!("{current}...")) > limit
            {
                current.pop();
            }
            current.push_str("...");
        }
        lines.push(current);
    }
    lines
}

fn fit_single_line(
    atlas: &horizon_client::hud::HudAtlas,
    text: &str,
    max_w: f32,
    scale: f32,
) -> String {
    let limit = (max_w / scale.max(0.1)).max(12.0);
    if HudBatch::text_width(atlas, text) <= limit {
        return text.to_string();
    }
    let mut out = text.to_string();
    while !out.is_empty() && HudBatch::text_width(atlas, &format!("{out}...")) > limit {
        out.pop();
    }
    if out.is_empty() {
        text.chars().take(1).collect()
    } else {
        format!("{out}...")
    }
}

fn badge_bg_color(color: &str) -> u32 {
    match color.trim().to_ascii_lowercase().as_str() {
        "red" | "dark_red" | "crimson" | "danger" => rgba(138, 34, 34, 245),
        "green" | "dark_green" | "lime" | "success" => rgba(34, 98, 54, 245),
        "yellow" | "gold" | "amber" | "orange" | "warn" | "warning" => rgba(148, 98, 22, 245),
        "blue" | "dark_blue" | "aqua" | "cyan" | "info" => rgba(34, 78, 128, 245),
        "purple" | "dark_purple" | "light_purple" | "magenta" | "pink" => rgba(92, 42, 134, 245),
        _ => rgba(88, 82, 96, 245),
    }
}

fn badge_border_color(color: &str) -> u32 {
    match color.trim().to_ascii_lowercase().as_str() {
        "red" | "dark_red" | "crimson" | "danger" => rgba(218, 92, 96, 225),
        "green" | "dark_green" | "lime" | "success" => rgba(90, 198, 122, 220),
        "yellow" | "gold" | "amber" | "orange" | "warn" | "warning" => rgba(236, 182, 76, 225),
        "blue" | "dark_blue" | "aqua" | "cyan" | "info" => rgba(96, 166, 236, 220),
        "purple" | "dark_purple" | "light_purple" | "magenta" | "pink" => rgba(176, 118, 238, 225),
        _ => rgba(142, 132, 158, 210),
    }
}

fn command_action(entry: &ServerCommandEntry) -> Option<MenuAction> {
    match entry.command_mode() {
        CommandMode::Run => {
            let trimmed = entry.cmd.trim();
            (!trimmed.is_empty()).then(|| MenuAction::RunCommand(trimmed.to_string()))
        }
        CommandMode::Suggest => {
            let kept = entry.cmd.trim_start();
            (!kept.trim().is_empty()).then(|| MenuAction::SuggestCommand(kept.to_string()))
        }
        CommandMode::Url => {
            let trimmed = entry.cmd.trim();
            (!trimmed.is_empty()).then(|| MenuAction::OpenUrl(trimmed.to_string()))
        }
    }
}

fn world_info(world: &str) -> (&'static str, &'static str, u32) {
    let w = world.to_ascii_lowercase();
    if w.contains("nether") {
        ("Nether", "shulkds/dim_nether", rgba(208, 78, 72, 255))
    } else if w.contains("end") {
        ("End", "shulkds/dim_end", rgba(176, 118, 242, 255))
    } else {
        ("Overworld", "shulkds/dim_overworld", rgba(92, 196, 112, 255))
    }
}

fn sanitize_home_name(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(16)
        .collect::<String>()
        .to_ascii_lowercase()
}

fn panel_rect(w: f32, h: f32) -> [f32; 4] {
    let pw = 368.0_f32.min((w - 16.0).max(248.0)).floor();
    let ph = 224.0_f32.min((h - 14.0).max(176.0)).floor();
    let px = ((w - pw) * 0.5).round();
    let py = ((h - ph) * 0.5).round();
    [px, py, pw, ph]
}

fn rect_contains([x, y, w, h]: [f32; 4], px: f32, py: f32) -> bool {
    px >= x && px <= x + w && py >= y && py <= y + h
}

/// Crisp 1px-bordered box with optional top inner highlight.
fn draw_outlined_box(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    [x, y, w, h]: [f32; 4],
    bg: u32,
    border: u32,
    top_glint: Option<u32>,
) {
    batch.fill(atlas, x, y, w, h, border);
    let iw = (w - 2.0).max(0.0);
    let ih = (h - 2.0).max(0.0);
    if iw > 0.0 && ih > 0.0 {
        batch.fill(atlas, x + 1.0, y + 1.0, iw, ih, bg);
        if let Some(glint) = top_glint {
            batch.fill(atlas, x + 1.0, y + 1.0, iw, 1.0, glint);
        }
    }
}

/// Interactive row card with optional bright 2px left accent stripe when focused.
fn draw_card_row(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    rect: [f32; 4],
    focused: bool,
    hovered: bool,
    bg: u32,
    border: u32,
    accent: Option<u32>,
) {
    let glint = if focused {
        Some(rgba(255, 255, 255, 26))
    } else if hovered {
        Some(rgba(255, 255, 255, 14))
    } else {
        None
    };
    draw_outlined_box(batch, atlas, rect, bg, border, glint);
    if let Some(col) = accent {
        batch.fill(
            atlas,
            rect[0] + 1.0,
            rect[1] + 1.0,
            2.0,
            (rect[3] - 2.0).max(0.0),
            col,
        );
    }
}

/// Clean centered action button (used for Del, Deny, Save, Cancel, + Set Home Here).
#[allow(clippy::too_many_arguments)]
fn draw_action_btn(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    rect: [f32; 4],
    label: &str,
    bg: u32,
    border: u32,
    fg: u32,
    highlighted: bool,
) {
    let glint = if highlighted {
        Some(rgba(255, 255, 255, 34))
    } else {
        Some(rgba(255, 255, 255, 12))
    };
    draw_outlined_box(batch, atlas, rect, bg, border, glint);
    let lw = HudBatch::text_width(atlas, label);
    let fit_w = (rect[2] - 6.0).max(4.0) / lw.max(1.0);
    let fit_h = (rect[3] - 5.0).max(4.0) / 8.0;
    let scale = fit_w.min(fit_h).min(0.9).clamp(0.55, 0.9);
    let lx = rect[0] + ((rect[2] - lw * scale) * 0.5).max(2.0);
    let ly = rect[1] + (rect[3] - 8.0 * scale) * 0.5 + 0.5;
    batch.text_scaled(atlas, label, lx, ly, scale, fg, true);
}

/// Compact bordered chip/pill with scaled text. Returns total width drawn.
#[allow(clippy::too_many_arguments)]
fn draw_chip(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    x: f32,
    y: f32,
    h: f32,
    label: &str,
    scale: f32,
    bg: u32,
    border: u32,
    fg: u32,
) -> f32 {
    let tw = HudBatch::text_width(atlas, label) * scale;
    let w = (tw + 8.0).round();
    draw_outlined_box(batch, atlas, [x, y, w, h], bg, border, None);
    let ly = y + (h - 8.0 * scale) * 0.5 + 0.5;
    batch.text_scaled(atlas, label, x + 4.0, ly, scale, fg, true);
    w
}

/// Thin vertical scrollbar track + proportional thumb when `total > visible`.
fn draw_scrollbar(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    x: f32,
    y: f32,
    h: f32,
    total: usize,
    visible: usize,
    scroll: usize,
) {
    if total <= visible || h < 12.0 {
        return;
    }
    let w = 3.0;
    batch.fill(atlas, x, y, w, h, SCROLL_TRACK);
    let max_scroll = total - visible;
    let frac_h = (visible as f32 / total as f32).clamp(0.14, 1.0);
    let thumb_h = (h * frac_h).max(12.0).min(h);
    let travel = (h - thumb_h).max(0.0);
    let frac_pos = (scroll.min(max_scroll) as f32) / (max_scroll as f32);
    let thumb_y = y + (travel * frac_pos).round();
    batch.fill(atlas, x, thumb_y, w, thumb_h, SCROLL_THUMB);
    batch.fill(atlas, x, thumb_y, w, 1.0, rgba(226, 192, 255, 220));
}

/// Pixel-crisp 7x7 close `×` icon centered inside `rect`.
fn draw_close_icon(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    rect: [f32; 4],
    col: u32,
) {
    let cx = (rect[0] + rect[2] * 0.5).floor();
    let cy = (rect[1] + rect[3] * 0.5).floor();
    for d in -2..=2 {
        let f = d as f32;
        batch.fill(atlas, cx + f, cy + f, 1.0, 1.0, col);
        batch.fill(atlas, cx + f, cy - f, 1.0, 1.0, col);
    }
}

/// Pixel-crisp refresh loop icon centered inside `rect`.
fn draw_sync_icon(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    rect: [f32; 4],
    col: u32,
) {
    let x = (rect[0] + (rect[2] - 7.0) * 0.5).floor();
    let y = (rect[1] + (rect[3] - 7.0) * 0.5).floor();
    // Top arc + right arrow tip.
    batch.fill(atlas, x + 1.0, y, 4.0, 1.0, col);
    batch.fill(atlas, x, y + 1.0, 1.0, 2.0, col);
    batch.fill(atlas, x + 5.0, y + 1.0, 1.0, 2.0, col);
    batch.fill(atlas, x + 4.0, y + 2.0, 3.0, 1.0, col);
    // Bottom arc + left arrow tip.
    batch.fill(atlas, x + 2.0, y + 6.0, 4.0, 1.0, col);
    batch.fill(atlas, x + 6.0, y + 4.0, 1.0, 2.0, col);
    batch.fill(atlas, x + 1.0, y + 4.0, 1.0, 2.0, col);
    batch.fill(atlas, x, y + 4.0, 3.0, 1.0, col);
}

/// Draw context-aware controller keycap hints centered inside the footer bar.
fn draw_footer_legend(
    batch: &mut HudBatch,
    atlas: &horizon_client::hud::HudAtlas,
    [px, footer_y, pw, footer_h]: [f32; 4],
    items: &[(&str, &str)],
) {
    let cap_scale = 0.68;
    let lbl_scale = 0.72;
    let cap_h = 10.0;
    let item_gap = 9.0;
    let cap_lbl_gap = 3.0;

    let mut total_w = 0.0;
    for (i, (key, label)) in items.iter().enumerate() {
        let kw = (HudBatch::text_width(atlas, key) * cap_scale + 6.0).round();
        let lw = HudBatch::text_width(atlas, label) * lbl_scale;
        total_w += kw + cap_lbl_gap + lw;
        if i + 1 < items.len() {
            total_w += item_gap;
        }
    }

    let max_w = (pw - 18.0).max(120.0);
    let shrink = (max_w / total_w.max(1.0)).min(1.0);
    let cs = cap_scale * shrink;
    let ls = lbl_scale * shrink;
    let gap = item_gap * shrink;
    let inner_gap = cap_lbl_gap * shrink;
    let drawn_w = total_w * shrink;

    let mut x = px + ((pw - drawn_w) * 0.5).max(8.0);
    let cap_y = footer_y + (footer_h - cap_h) * 0.5;
    let lbl_y = footer_y + (footer_h - 8.0 * ls) * 0.5 + 0.5;

    for (key, label) in items {
        let kw = (HudBatch::text_width(atlas, key) * cs + 6.0 * shrink).round();
        draw_outlined_box(
            batch,
            atlas,
            [x, cap_y, kw, cap_h],
            KEYCAP_BG,
            KEYCAP_BORDER,
            None,
        );
        let ktw = HudBatch::text_width(atlas, key) * cs;
        batch.text_scaled(
            atlas,
            key,
            x + (kw - ktw) * 0.5,
            cap_y + (cap_h - 8.0 * cs) * 0.5 + 0.5,
            cs,
            TEXT_LAVENDER,
            true,
        );
        x += kw + inner_gap;
        batch.text_scaled(atlas, label, x, lbl_y, ls, TEXT_SUB, true);
        x += HudBatch::text_width(atlas, label) * ls + gap;
    }
}

impl Game<'_> {
    pub(super) fn is_on_shulk_server(&self) -> bool {
        self.remote.is_some()
            && (self.server_address().is_some_and(is_shulk_server_address)
                || self
                    .remote
                    .as_ref()
                    .is_some_and(|r| is_shulk_server_address(&r.session.address))
                || self.shulkds_server_menu.loaded)
    }

    pub(super) fn send_shulkds_hello(&mut self) {
        if self.remote.is_none() {
            return;
        }
        let version = {
            #[cfg(target_os = "android")]
            {
                crate::android::app_version().map_or_else(
                    || {
                        option_env!("HORIZON_VERSION")
                            .unwrap_or(env!("CARGO_PKG_VERSION"))
                            .to_owned()
                    },
                    |(v, _)| v,
                )
            }
            #[cfg(not(target_os = "android"))]
            {
                option_env!("HORIZON_VERSION")
                    .unwrap_or(env!("CARGO_PKG_VERSION"))
                    .to_owned()
            }
        };
        let dev = {
            #[cfg(target_os = "android")]
            {
                crate::android::package_id().is_some_and(|id| id.ends_with(".dev"))
                    || version.contains("-dev")
            }
            #[cfg(not(target_os = "android"))]
            {
                version.contains("-dev")
            }
        };
        let data = serde_json::json!({
            "client": "shulkds",
            "version": version,
            "dev": dev,
        })
        .to_string()
        .into_bytes();
        self.send(horizon_protocol::packets::play::Serverbound::CustomPayload(
            horizon_protocol::packets::configuration::CustomPayload {
                channel: HELLO_CHANNEL.to_string(),
                data,
            },
        ));
    }

    pub(super) fn request_shulkds_server_menu(&mut self) {
        if self.remote.is_none() {
            return;
        }
        self.send(horizon_protocol::packets::play::Serverbound::CustomPayload(
            horizon_protocol::packets::configuration::CustomPayload {
                channel: SERVER_MENU_CHANNEL.to_string(),
                data: b"request".to_vec(),
            },
        ));
    }

    pub(super) fn remote_shulkds_server_menu(&mut self, data: &[u8]) {
        if !self.shulkds_server_menu.apply_payload(data) {
            log::warn!(
                "ShulkDS: failed to parse {SERVER_MENU_CHANNEL} payload ({} bytes)",
                data.len()
            );
        }
    }

    pub(super) fn open_shulkds_server_menu(&mut self) {
        self.shulkds_server_menu.focus_col = 0;
        self.shulkds_server_menu.setting_home = false;
        self.shulkds_server_menu.home_name_input.clear();
        self.shulkds_server_menu.clamp_selection();
        self.set_screen(Screen::ServerMenu);
        self.capture(false);
        self.release_use_for_keybind_screen();
        self.audio.play_button_click();
        self.request_shulkds_server_menu();
    }

    pub(super) fn open_shulkds_home_keyboard(&mut self) {
        if self.shulkds.config.enabled {
            self.pad.menu.osk_dismissed = false;
            self.pad.menu.osk_screen = self.key_screen();
            if self.pad.menu.osk.is_none() {
                self.pad.menu.osk = Some(horizon_client::osk::Keyboard::default());
            }
        }
    }

    pub(super) fn shulkds_server_menu_osk(
        &mut self,
        key: Option<winit::keyboard::KeyCode>,
        text: Option<&str>,
        backspace: bool,
    ) {
        if backspace {
            self.shulkds_server_menu.home_name_input.pop();
        } else if key == Some(winit::keyboard::KeyCode::Enter) {
            self.execute_server_menu_action(MenuAction::SubmitSetHome);
        } else if let Some(t) = text {
            for ch in t.chars() {
                self.shulkds_server_menu_char(ch);
            }
        }
    }

    pub(super) fn close_shulkds_server_menu(&mut self) {
        self.shulkds_server_menu.setting_home = false;
        self.pad.menu.close_osk();
        self.set_screen(Screen::Playing);
        self.audio.play_ui_back();
        if self.focused {
            self.capture(true);
        }
    }

    pub(super) fn shulkds_server_menu_scroll(&mut self, delta_y: f32) {
        if self.screen != Screen::ServerMenu || self.shulkds_server_menu.setting_home {
            return;
        }
        let step = if delta_y > 0.0 { -1 } else { 1 };
        if self.shulkds_server_menu.scroll_by(step) {
            self.audio.play_ui_focus();
        }
    }

    fn execute_server_menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::Tab(tab) => {
                self.shulkds_server_menu.tab = tab;
                self.shulkds_server_menu.setting_home = false;
                self.pad.menu.close_osk();
                self.shulkds_server_menu.selected = 0;
                self.shulkds_server_menu.focus_col = 0;
                self.shulkds_server_menu.scroll = 0;
                self.shulkds_server_menu.clamp_selection();
                self.audio.play_ui_focus();
            }
            MenuAction::Refresh => {
                self.audio.play_button_click();
                self.request_shulkds_server_menu();
            }
            MenuAction::Close => {
                self.close_shulkds_server_menu();
            }
            MenuAction::TpHome(name) => {
                self.audio.play_button_click();
                let cmd = format!("/home {name}");
                self.shulkds_server_menu.setting_home = false;
                self.screen = Screen::Playing;
                if self.focused {
                    self.capture(true);
                }
                let _ = self.send_chat(&cmd);
            }
            MenuAction::DelHome(name) => {
                self.audio.play_button_click();
                let cmd = format!("/delhome {name}");
                let _ = self.send_chat(&cmd);
                self.request_shulkds_server_menu();
            }
            MenuAction::StartSetHome => {
                self.audio.play_button_click();
                self.shulkds_server_menu.setting_home = true;
                self.shulkds_server_menu.home_name_input = "home".to_string();
                self.shulkds_server_menu.selected = 0;
                self.shulkds_server_menu.focus_col = 0;
                self.open_shulkds_home_keyboard();
            }
            MenuAction::FocusHomeInput => {
                self.audio.play_button_click();
                self.open_shulkds_home_keyboard();
            }
            MenuAction::SubmitSetHome => {
                self.audio.play_button_click();
                self.pad.menu.close_osk();
                let name = sanitize_home_name(&self.shulkds_server_menu.home_name_input);
                let final_name = if name.is_empty() {
                    "home".to_string()
                } else {
                    name
                };
                self.shulkds_server_menu.setting_home = false;
                self.shulkds_server_menu.home_name_input.clear();
                self.shulkds_server_menu.focus_col = 0;
                let _ = self.send_chat(&format!("/sethome {final_name}"));
                self.request_shulkds_server_menu();
            }
            MenuAction::CancelSetHome => {
                self.audio.play_ui_back();
                self.pad.menu.close_osk();
                self.shulkds_server_menu.setting_home = false;
                self.shulkds_server_menu.home_name_input.clear();
                self.shulkds_server_menu.focus_col = 0;
                self.shulkds_server_menu.clamp_selection();
            }
            MenuAction::AcceptTpa(name) => {
                self.audio.play_button_click();
                let cmd = format!("/tpaccept {name}");
                self.shulkds_server_menu.setting_home = false;
                self.screen = Screen::Playing;
                if self.focused {
                    self.capture(true);
                }
                let _ = self.send_chat(&cmd);
            }
            MenuAction::DenyTpa(name) => {
                self.audio.play_button_click();
                let _ = self.send_chat(&format!("/tpdeny {name}"));
                self.request_shulkds_server_menu();
            }
            MenuAction::SendTpa(name) => {
                self.audio.play_button_click();
                let cmd = format!("/tpa {name}");
                self.shulkds_server_menu.setting_home = false;
                self.screen = Screen::Playing;
                if self.focused {
                    self.capture(true);
                }
                let _ = self.send_chat(&cmd);
            }
            MenuAction::SelectEnchant(idx) => {
                if idx < self.shulkds_server_menu.enchants.len() {
                    self.shulkds_server_menu.selected = idx;
                    self.shulkds_server_menu.ensure_visible();
                    self.audio.play_ui_focus();
                }
            }
            MenuAction::RunCommand(cmd) => {
                self.audio.play_button_click();
                self.shulkds_server_menu.setting_home = false;
                self.screen = Screen::Playing;
                if self.focused {
                    self.capture(true);
                }
                let _ = self.send_chat(&cmd);
            }
            MenuAction::SuggestCommand(cmd) => {
                self.audio.play_button_click();
                self.shulkds_server_menu.setting_home = false;
                self.pad.menu.close_osk();
                self.screen = Screen::Playing;
                let _ = self.open_chat(&cmd);
            }
            MenuAction::OpenUrl(url) => {
                self.audio.play_button_click();
                let trimmed = url.trim();
                let is_web_url = trimmed.starts_with("https://") || trimmed.starts_with("http://");
                if is_web_url {
                    self.open_external_url(trimmed);
                } else {
                    use horizon_client::clipboard::Clipboard;
                    self.clipboard.set(trimmed);
                    self.shulkds_server_menu.setting_home = false;
                    self.pad.menu.close_osk();
                    self.screen = Screen::Playing;
                    if self.focused {
                        self.capture(true);
                    }
                    self.chat_line(horizon_client::text::Text::literal(format!(
                        "Copied: {trimmed}"
                    )));
                }
            }
        }
    }

    pub(super) fn shulkds_server_menu_char(&mut self, ch: char) -> bool {
        if self.screen != Screen::ServerMenu || !self.shulkds_server_menu.setting_home {
            return false;
        }
        if (ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
            && self.shulkds_server_menu.home_name_input.len() < 16
        {
            self.shulkds_server_menu
                .home_name_input
                .push(ch.to_ascii_lowercase());
            return true;
        }
        false
    }

    pub(super) fn shulkds_server_menu_key(&mut self, key: winit::keyboard::KeyCode) -> bool {
        use winit::keyboard::KeyCode as K;
        if self.screen != Screen::ServerMenu {
            return false;
        }
        if self.shulkds_server_menu.setting_home {
            match key {
                K::Backspace => {
                    self.shulkds_server_menu.home_name_input.pop();
                    return true;
                }
                K::ArrowLeft => {
                    self.shulkds_server_menu_move_x(-1);
                    return true;
                }
                K::ArrowRight => {
                    self.shulkds_server_menu_move_x(1);
                    return true;
                }
                K::Enter | K::NumpadEnter => {
                    self.shulkds_server_menu_activate();
                    return true;
                }
                K::Escape => {
                    self.execute_server_menu_action(MenuAction::CancelSetHome);
                    return true;
                }
                _ => return false,
            }
        }
        match key {
            K::Escape => {
                self.close_shulkds_server_menu();
                true
            }
            K::ArrowUp | K::KeyW => {
                self.shulkds_server_menu_move_y(-1);
                true
            }
            K::ArrowDown | K::KeyS => {
                self.shulkds_server_menu_move_y(1);
                true
            }
            K::ArrowLeft | K::KeyA => {
                self.shulkds_server_menu_move_x(-1);
                true
            }
            K::ArrowRight | K::KeyD => {
                self.shulkds_server_menu_move_x(1);
                true
            }
            K::Tab => {
                self.execute_server_menu_action(MenuAction::Tab(
                    self.shulkds_server_menu.tab.next(),
                ));
                true
            }
            K::Enter | K::NumpadEnter => {
                self.shulkds_server_menu_activate();
                true
            }
            K::KeyR => {
                self.execute_server_menu_action(MenuAction::Refresh);
                true
            }
            _ => false,
        }
    }

    pub(super) fn shulkds_server_menu_pad_button(&mut self, button: Button) -> bool {
        if self.screen != Screen::ServerMenu {
            return false;
        }
        match button {
            Button::East | Button::Start => {
                if self.shulkds_server_menu.setting_home {
                    self.execute_server_menu_action(MenuAction::CancelSetHome);
                } else {
                    self.close_shulkds_server_menu();
                }
                true
            }
            Button::LeftBumper => {
                if !self.shulkds_server_menu.setting_home {
                    self.execute_server_menu_action(MenuAction::Tab(
                        self.shulkds_server_menu.tab.prev(),
                    ));
                }
                true
            }
            Button::RightBumper => {
                if !self.shulkds_server_menu.setting_home {
                    self.execute_server_menu_action(MenuAction::Tab(
                        self.shulkds_server_menu.tab.next(),
                    ));
                }
                true
            }
            Button::DPadUp => {
                self.shulkds_server_menu_move_y(-1);
                true
            }
            Button::DPadDown => {
                self.shulkds_server_menu_move_y(1);
                true
            }
            Button::DPadLeft => {
                self.shulkds_server_menu_move_x(-1);
                true
            }
            Button::DPadRight => {
                self.shulkds_server_menu_move_x(1);
                true
            }
            Button::South => {
                self.shulkds_server_menu_activate();
                true
            }
            Button::West => {
                if !self.shulkds_server_menu.setting_home {
                    match self.shulkds_server_menu.tab {
                        ServerMenuTab::Homes => {
                            if let Some(home) = self
                                .shulkds_server_menu
                                .homes
                                .get(self.shulkds_server_menu.selected)
                                .cloned()
                            {
                                self.execute_server_menu_action(MenuAction::DelHome(home.name));
                            }
                        }
                        ServerMenuTab::Tpa => {
                            if let Some(req) = self
                                .shulkds_server_menu
                                .tpa_requests
                                .get(self.shulkds_server_menu.selected)
                                .cloned()
                            {
                                self.execute_server_menu_action(MenuAction::DenyTpa(req.name));
                            }
                        }
                        ServerMenuTab::Enchants | ServerMenuTab::Commands => {}
                    }
                }
                true
            }
            Button::North => {
                self.execute_server_menu_action(MenuAction::Refresh);
                true
            }
            _ => true,
        }
    }

    fn shulkds_server_menu_move_y(&mut self, delta: isize) {
        let count = self.shulkds_server_menu.item_count();
        if count == 0 {
            return;
        }
        let next = (self.shulkds_server_menu.selected as isize + delta)
            .rem_euclid(count as isize) as usize;
        if next != self.shulkds_server_menu.selected {
            self.shulkds_server_menu.selected = next;
            let cols = self.shulkds_server_menu.row_col_count(next);
            if self.shulkds_server_menu.focus_col >= cols {
                self.shulkds_server_menu.focus_col = cols - 1;
            }
            self.shulkds_server_menu.ensure_visible();
            self.audio.play_ui_focus();
        }
    }

    fn shulkds_server_menu_move_x(&mut self, delta: isize) {
        let cols = self
            .shulkds_server_menu
            .row_col_count(self.shulkds_server_menu.selected);
        if cols <= 1 {
            return;
        }
        let next = (self.shulkds_server_menu.focus_col as isize + delta)
            .clamp(0, cols.saturating_sub(1) as isize) as usize;
        if next != self.shulkds_server_menu.focus_col {
            self.shulkds_server_menu.focus_col = next;
            self.audio.play_ui_focus();
        }
    }

    fn shulkds_server_menu_activate(&mut self) {
        let idx = self.shulkds_server_menu.selected;
        let col = self.shulkds_server_menu.focus_col;
        match self.shulkds_server_menu.tab {
            ServerMenuTab::Homes => {
                if self.shulkds_server_menu.setting_home {
                    let act = if col == 0 {
                        MenuAction::SubmitSetHome
                    } else {
                        MenuAction::CancelSetHome
                    };
                    self.execute_server_menu_action(act);
                } else if let Some(home) = self.shulkds_server_menu.homes.get(idx).cloned() {
                    if col == 1 {
                        self.execute_server_menu_action(MenuAction::DelHome(home.name));
                    } else {
                        self.execute_server_menu_action(MenuAction::TpHome(home.name));
                    }
                } else {
                    self.execute_server_menu_action(MenuAction::StartSetHome);
                }
            }
            ServerMenuTab::Tpa => {
                let req_len = self.shulkds_server_menu.tpa_requests.len();
                if idx < req_len {
                    if let Some(req) = self.shulkds_server_menu.tpa_requests.get(idx).cloned() {
                        if col == 1 {
                            self.execute_server_menu_action(MenuAction::DenyTpa(req.name));
                        } else {
                            self.execute_server_menu_action(MenuAction::AcceptTpa(req.name));
                        }
                    }
                } else if let Some(p) = self
                    .shulkds_server_menu
                    .players
                    .get(idx - req_len)
                    .cloned()
                {
                    self.execute_server_menu_action(MenuAction::SendTpa(p.name));
                }
            }
            ServerMenuTab::Enchants => {
                self.request_shulkds_server_menu();
            }
            ServerMenuTab::Commands => {
                if !self.shulkds_server_menu.commands.is_empty() {
                    if let Some(action) = self
                        .shulkds_server_menu
                        .commands
                        .get(idx)
                        .and_then(command_action)
                    {
                        self.execute_server_menu_action(action);
                    }
                } else if let Some(cmd) = QUICK_COMMANDS.get(idx) {
                    if cmd.sync_only {
                        self.execute_server_menu_action(MenuAction::Refresh);
                    } else {
                        self.execute_server_menu_action(MenuAction::RunCommand(
                            cmd.command.to_string(),
                        ));
                    }
                }
            }
        }
    }

    pub(super) fn shulkds_server_menu_click(&mut self, x: f32, y: f32) -> bool {
        if self.screen != Screen::ServerMenu {
            return false;
        }
        let hit = self
            .shulkds_server_menu
            .hits
            .iter()
            .rev()
            .find(|h| rect_contains(h.rect, x, y))
            .map(|h| h.action.clone());
        if let Some(action) = hit {
            self.execute_server_menu_action(action);
            return true;
        }
        // Clicking outside the modal closes it cleanly (unless editing a home name).
        let bounds = self.shulkds_server_menu.panel_bounds;
        if bounds[2] > 0.0
            && !self.shulkds_server_menu.setting_home
            && !rect_contains(bounds, x, y)
        {
            self.close_shulkds_server_menu();
            return true;
        }
        false
    }

    pub(super) fn draw_shulkds_server_menu(&mut self, batch: &mut HudBatch) {
        let (tpa_skins, player_skins) = if self.shulkds_server_menu.tab == ServerMenuTab::Tpa {
            self.flush_skin_slots();
            self.update_remote_skins();
            let req_names: Vec<String> = self
                .shulkds_server_menu
                .tpa_requests
                .iter()
                .map(|r| r.name.clone())
                .collect();
            let player_names: Vec<String> = self
                .shulkds_server_menu
                .players
                .iter()
                .map(|p| p.name.clone())
                .collect();
            let t_skins: Vec<(String, bool)> = req_names
                .iter()
                .map(|n| self.resolve_server_menu_skin(n))
                .collect();
            let p_skins: Vec<(String, bool)> = player_names
                .iter()
                .map(|n| self.resolve_server_menu_skin(n))
                .collect();
            (t_skins, p_skins)
        } else {
            (Vec::new(), Vec::new())
        };

        let a = &self.gui.atlas;
        let (w, h) = (batch.width, batch.height);
        let t = self.started.elapsed().as_secs_f32();
        let hover_pt = (!self.pad.in_use).then(|| self.cursor.input());
        let is_hovered = |rect: [f32; 4]| -> bool {
            hover_pt.is_some_and(|(mx, my)| rect_contains(rect, mx, my))
        };

        self.shulkds_server_menu.hits.clear();

        // Calm dim backdrop.
        batch.fill(a, 0.0, 0.0, w, h, BACKDROP_DIM);

        let [px, py, pw, ph] = panel_rect(w, h);
        self.shulkds_server_menu.panel_bounds = [px, py, pw, ph];

        // Soft layered drop shadow + crisp pixel-stepped obsidian-amethyst shell.
        batch.fill(a, px + 4.0, py + 5.0, pw, ph, SHADOW_OUTER);
        batch.fill(a, px + 2.0, py + 3.0, pw, ph, SHADOW_SOFT);
        batch.fill(a, px, py, pw, ph, FRAME_OUTER);
        // 1px inner bevel (amethyst top/left, deep plum bottom/right).
        batch.fill(a, px + 1.0, py + 1.0, pw - 2.0, 1.0, FRAME_BEVEL_HI);
        batch.fill(a, px + 1.0, py + 1.0, 1.0, ph - 2.0, FRAME_BEVEL_HI);
        batch.fill(a, px + 1.0, py + ph - 2.0, pw - 2.0, 1.0, FRAME_BEVEL_LO);
        batch.fill(a, px + pw - 2.0, py + 1.0, 1.0, ph - 2.0, FRAME_BEVEL_LO);
        // Subtle bright top-corner glints echoing `shulk.sensh.in` card identity.
        batch.fill(a, px + 1.0, py + 1.0, 2.0, 1.0, FRAME_CORNER_GLINT);
        batch.fill(a, px + 1.0, py + 1.0, 1.0, 2.0, FRAME_CORNER_GLINT);
        batch.fill(a, px + pw - 3.0, py + 1.0, 2.0, 1.0, FRAME_CORNER_GLINT);
        batch.fill(a, px + pw - 2.0, py + 1.0, 1.0, 2.0, FRAME_CORNER_GLINT);
        // Main shell body.
        batch.fill(a, px + 2.0, py + 2.0, pw - 4.0, ph - 4.0, SHELL_BG);

        // --- Header Strip (24px) ---
        let hdr_x = px + 2.0;
        let hdr_y = py + 2.0;
        let hdr_w = pw - 4.0;
        let hdr_h = 24.0;
        batch.fill(a, hdr_x, hdr_y, hdr_w, 12.0, HEADER_TOP);
        batch.fill(a, hdr_x, hdr_y + 12.0, hdr_w, hdr_h - 12.0, HEADER_BOT);
        batch.fill(a, hdr_x, hdr_y + hdr_h, hdr_w, 1.0, HEADER_DIVIDER);

        // Restrained ambient header stardust (4 subtle twinkling pixels).
        for (i, (fx, fy)) in [(0.24, 5.0), (0.43, 17.0), (0.61, 6.0), (0.76, 16.0)]
            .into_iter()
            .enumerate()
        {
            let twk = 0.5 + 0.5 * (t * (1.8 + i as f32 * 0.45) + i as f32 * 1.9).sin();
            let alpha = (34.0 + 76.0 * twk) as u8;
            let sx = (hdr_x + hdr_w * fx).floor();
            let sy = (hdr_y + fy).floor();
            batch.fill(a, sx, sy, 1.0, 1.0, rgba(236, 206, 255, alpha));
        }

        // Left: Crisp white `SHULK` wordmark.
        let logo_h = 12.0;
        let logo_w = logo_h * LOGO_ASPECT;
        let logo_x = px + 9.0;
        let logo_y = hdr_y + (hdr_h - logo_h) * 0.5;
        if a.sprites.contains_key("shulkds/server_logo") {
            batch.sprite_scaled(
                a,
                "shulkds/server_logo",
                logo_x,
                logo_y,
                logo_w,
                logo_h,
                u32::MAX,
            );
        } else {
            batch.text(a, "SHULK", logo_x, logo_y + 2.0, TEXT_WHITE, true);
        }

        // Right utility buttons: Close (`×`) and Sync (`↻`).
        let util_sz = 14.0;
        let util_y = hdr_y + (hdr_h - util_sz) * 0.5;
        let close_rect = [px + pw - 8.0 - util_sz, util_y, util_sz, util_sz];
        let sync_rect = [close_rect[0] - 4.0 - util_sz, util_y, util_sz, util_sz];

        let close_hov = is_hovered(close_rect);
        draw_outlined_box(
            batch,
            a,
            close_rect,
            if close_hov { DANGER_FOCUS_BG } else { UTIL_BG },
            if close_hov { DANGER_FOCUS_BORDER } else { UTIL_BORDER },
            None,
        );
        draw_close_icon(
            batch,
            a,
            close_rect,
            if close_hov { TEXT_WHITE } else { TEXT_LAVENDER },
        );
        self.shulkds_server_menu.hits.push(HitRect {
            rect: close_rect,
            action: MenuAction::Close,
        });

        let sync_hov = is_hovered(sync_rect);
        draw_outlined_box(
            batch,
            a,
            sync_rect,
            if sync_hov { UTIL_HOVER_BG } else { UTIL_BG },
            if sync_hov { ROW_FOCUS_BORDER } else { UTIL_BORDER },
            None,
        );
        draw_sync_icon(
            batch,
            a,
            sync_rect,
            if sync_hov { TEXT_FOCUS } else { TEXT_LAVENDER },
        );
        self.shulkds_server_menu.hits.push(HitRect {
            rect: sync_rect,
            action: MenuAction::Refresh,
        });

        // Status pills right-aligned left of utility icons (combat warning first, then badges).
        {
            let min_x = logo_x + logo_w + 10.0;
            let mut right_x = sync_rect[0] - 6.0;
            let pill_h = 12.0;
            let pill_y = hdr_y + (hdr_h - pill_h) * 0.5;
            let badge_scale = 0.72;

            if self.shulkds_server_menu.combat_seconds > 0 {
                let ctext = format!("Combat {}s", self.shulkds_server_menu.combat_seconds);
                let cw = (HudBatch::text_width(a, &ctext) * badge_scale + 8.0).round();
                let cx = right_x - cw;
                if cx >= min_x {
                    draw_chip(
                        batch,
                        a,
                        cx,
                        pill_y,
                        pill_h,
                        &ctext,
                        badge_scale,
                        rgba(148, 30, 42, 248),
                        rgba(236, 98, 110, 235),
                        TEXT_WHITE,
                    );
                    right_x = cx - 4.0;
                }
            }

            for badge in self.shulkds_server_menu.badges.iter().rev() {
                let lbl = badge.label.trim();
                let val = badge.value.trim();
                let text = match (lbl.is_empty(), val.is_empty()) {
                    (true, true) => continue,
                    (false, true) => lbl.to_string(),
                    (true, false) => val.to_string(),
                    (false, false) => format!("{lbl}: {val}"),
                };
                let bw = (HudBatch::text_width(a, &text) * badge_scale + 8.0).round();
                let bx = right_x - bw;
                if bx < min_x {
                    break;
                }
                draw_chip(
                    batch,
                    a,
                    bx,
                    pill_y,
                    pill_h,
                    &text,
                    badge_scale,
                    badge_bg_color(&badge.color),
                    badge_border_color(&badge.color),
                    TEXT_WHITE,
                );
                right_x = bx - 4.0;
            }
        }

        // --- Integrated Segmented Tab Bar (20px) ---
        let tab_bar_y = hdr_y + hdr_h + 1.0;
        let tab_bar_h = 20.0;
        batch.fill(a, hdr_x, tab_bar_y, hdr_w, tab_bar_h, TAB_BAR_BG);
        batch.fill(
            a,
            hdr_x,
            tab_bar_y + tab_bar_h,
            hdr_w,
            1.0,
            TAB_BAR_DIVIDER,
        );

        let cap_h = 12.0;
        let cap_y = tab_bar_y + (tab_bar_h - cap_h) * 0.5;
        let lb_w = draw_chip(
            batch,
            a,
            px + 8.0,
            cap_y,
            cap_h,
            "LB",
            0.72,
            KEYCAP_BG,
            KEYCAP_BORDER,
            TEXT_LAVENDER,
        );
        let rb_w = (HudBatch::text_width(a, "RB") * 0.72 + 8.0).round();
        draw_chip(
            batch,
            a,
            px + pw - 8.0 - rb_w,
            cap_y,
            cap_h,
            "RB",
            0.72,
            KEYCAP_BG,
            KEYCAP_BORDER,
            TEXT_LAVENDER,
        );

        let tabs_x = px + 8.0 + lb_w + 5.0;
        let tabs_total_w = pw - 16.0 - lb_w - rb_w - 10.0;
        let tab_count = ServerMenuTab::ALL.len() as f32;
        let tab_gap = 3.0;
        let tab_w = ((tabs_total_w - tab_gap * (tab_count - 1.0)) / tab_count).floor();
        let tab_y = tab_bar_y + 2.0;
        let tab_h = tab_bar_h - 2.0;

        for (i, tab) in ServerMenuTab::ALL.iter().enumerate() {
            let tx = tabs_x + i as f32 * (tab_w + tab_gap);
            let rect = [tx, tab_y, tab_w, tab_h];
            let active = self.shulkds_server_menu.tab == *tab;
            let hov = is_hovered(rect);

            if active {
                batch.fill(a, tx, tab_y, tab_w, tab_h, TAB_ACTIVE_BG);
                batch.fill(a, tx, tab_y, tab_w, 1.0, rgba(146, 98, 214, 150));
                batch.fill(a, tx, tab_y + tab_h - 2.0, tab_w, 2.0, TAB_ACCENT);
            } else if hov {
                batch.fill(a, tx, tab_y, tab_w, tab_h, TAB_HOVER_BG);
            }

            let tpa_pending = if *tab == ServerMenuTab::Tpa {
                self.shulkds_server_menu.tpa_requests.len()
            } else {
                0
            };
            let label = tab.label();
            let t_scale = 0.85;
            let lw = HudBatch::text_width(a, label) * t_scale;
            let count_str = (tpa_pending > 0).then(|| tpa_pending.to_string());
            let count_w = count_str
                .as_ref()
                .map_or(0.0, |s| (HudBatch::text_width(a, s) * 0.65 + 6.0).round() + 3.0);
            let total_lbl_w = lw + count_w;
            let lx = tx + ((tab_w - total_lbl_w) * 0.5).max(3.0);
            let ly = tab_y + (tab_h - 8.0 * t_scale) * 0.5;
            let fg = if active {
                TEXT_FOCUS
            } else if hov {
                TEXT_WHITE
            } else {
                TEXT_SUB
            };
            batch.text_scaled(a, label, lx, ly, t_scale, fg, true);

            if let Some(cs) = count_str {
                let bx = lx + lw + 3.0;
                let bw = (HudBatch::text_width(a, &cs) * 0.65 + 6.0).round();
                let bh = 9.0;
                let by = tab_y + (tab_h - bh) * 0.5;
                draw_outlined_box(
                    batch,
                    a,
                    [bx, by, bw, bh],
                    rgba(36, 128, 72, 255),
                    rgba(110, 232, 154, 230),
                    None,
                );
                batch.text_scaled(
                    a,
                    &cs,
                    bx + 3.0,
                    by + (bh - 8.0 * 0.65) * 0.5 + 0.5,
                    0.65,
                    TEXT_WHITE,
                    true,
                );
            }

            self.shulkds_server_menu.hits.push(HitRect {
                rect,
                action: MenuAction::Tab(*tab),
            });
        }

        // --- Optional Notice Banner + Calm Recessed Content Well ---
        let footer_h = 17.0;
        let footer_y = py + ph - 2.0 - footer_h;

        let cx = px + 8.0;
        let cw = pw - 16.0;
        let mut cy = tab_bar_y + tab_bar_h + 6.0;

        let banner_trimmed = self.shulkds_server_menu.banner.trim();
        let has_banner = !banner_trimmed.is_empty();
        if has_banner {
            let bh = 13.0;
            draw_outlined_box(
                batch,
                a,
                [cx, cy, cw, bh],
                rgba(48, 28, 74, 240),
                rgba(116, 78, 168, 185),
                None,
            );
            batch.fill(a, cx + 1.0, cy + 1.0, 2.0, bh - 2.0, TEXT_FOCUS);
            let shown = fit_single_line(a, banner_trimmed, cw - 14.0, 0.72);
            let lw = HudBatch::text_width(a, &shown) * 0.72;
            let lx = cx + ((cw - lw) * 0.5).max(7.0);
            batch.text_scaled(
                a,
                &shown,
                lx,
                cy + (bh - 8.0 * 0.72) * 0.5 + 0.5,
                0.72,
                TEXT_BANNER,
                true,
            );
            cy += bh + 4.0;
        }

        let ch = (footer_y - 5.0 - cy).max(60.0);
        // Inset recessed well.
        batch.fill(a, cx, cy, cw, ch, WELL_BG);
        batch.fill(a, cx, cy, cw, 1.0, WELL_BORDER_HI);
        batch.fill(a, cx, cy, 1.0, ch, WELL_BORDER_HI);
        batch.fill(a, cx, cy + ch - 1.0, cw, 1.0, WELL_BORDER_LO);
        batch.fill(a, cx + cw - 1.0, cy, 1.0, ch, WELL_BORDER_LO);

        let ix = cx + 6.0;
        let iy = cy + 5.0;
        let iw = cw - 12.0;
        let ih = ch - 10.0;

        match self.shulkds_server_menu.tab {
            ServerMenuTab::Homes => {
                if self.shulkds_server_menu.setting_home {
                    let form_w = 264.0_f32.min(iw);
                    let fx = ix + ((iw - form_w) * 0.5).floor();
                    let form_h = 92.0;
                    let fy = iy + ((ih - form_h) * 0.5).max(2.0).floor();

                    batch.text(a, "Save Current Location", fx, fy, TEXT_WHITE, true);
                    batch.text_scaled(
                        a,
                        "Letters, numbers, '-' and '_' (max 16 chars)",
                        fx,
                        fy + 12.0,
                        0.72,
                        TEXT_MUTED,
                        true,
                    );

                    let box_y = fy + 24.0;
                    let field_rect = [fx, box_y, form_w, 22.0];
                    draw_outlined_box(
                        batch,
                        a,
                        field_rect,
                        rgba(11, 6, 20, 255),
                        ROW_FOCUS_BORDER,
                        Some(rgba(196, 142, 255, 55)),
                    );

                    let blink = ((t * 2.4) as u64).is_multiple_of(2);
                    let input_text = &self.shulkds_server_menu.home_name_input;
                    let tx = fx + 7.0;
                    let ty = box_y + 7.0;
                    batch.text(a, input_text, tx, ty, TEXT_WHITE, true);
                    if blink {
                        let caret_x = tx + HudBatch::text_width(a, input_text) + 1.0;
                        batch.fill(a, caret_x, box_y + 5.0, 1.0, 12.0, ROW_ACCENT);
                    }

                    let count_str = format!("{}/16", input_text.len());
                    let csw = HudBatch::text_width(a, &count_str) * 0.72;
                    batch.text_scaled(
                        a,
                        &count_str,
                        fx + form_w - csw - 7.0,
                        box_y + 8.0,
                        0.72,
                        TEXT_MUTED,
                        true,
                    );
                    self.shulkds_server_menu.hits.push(HitRect {
                        rect: field_rect,
                        action: MenuAction::FocusHomeInput,
                    });

                    let sanitized = sanitize_home_name(input_text);
                    let preview_name = if sanitized.is_empty() {
                        "home"
                    } else {
                        sanitized.as_str()
                    };
                    let preview = format!("Command: /sethome {preview_name}");
                    batch.text_scaled(
                        a,
                        &preview,
                        fx + 1.0,
                        box_y + 26.0,
                        0.72,
                        TEXT_LAVENDER,
                        true,
                    );

                    let bw = ((form_w - 8.0) * 0.5).floor();
                    let btn_y = box_y + 42.0;
                    let save_rect = [fx, btn_y, bw, 20.0];
                    let cancel_rect = [fx + bw + 8.0, btn_y, form_w - bw - 8.0, 20.0];
                    let save_focus =
                        self.shulkds_server_menu.focus_col == 0 || is_hovered(save_rect);
                    let cancel_focus =
                        self.shulkds_server_menu.focus_col == 1 || is_hovered(cancel_rect);

                    draw_action_btn(
                        batch,
                        a,
                        save_rect,
                        "Save Home",
                        if save_focus {
                            SUCCESS_FOCUS_BG
                        } else {
                            SUCCESS_BG
                        },
                        if save_focus {
                            SUCCESS_FOCUS_BORDER
                        } else {
                            SUCCESS_BORDER
                        },
                        if self.shulkds_server_menu.focus_col == 0 {
                            TEXT_FOCUS
                        } else {
                            TEXT_WHITE
                        },
                        save_focus,
                    );
                    draw_action_btn(
                        batch,
                        a,
                        cancel_rect,
                        "Cancel",
                        if cancel_focus {
                            DANGER_FOCUS_BG
                        } else {
                            ROW_BG
                        },
                        if cancel_focus {
                            DANGER_FOCUS_BORDER
                        } else {
                            ROW_BORDER
                        },
                        if self.shulkds_server_menu.focus_col == 1 {
                            TEXT_FOCUS
                        } else {
                            TEXT_SUB
                        },
                        cancel_focus,
                    );
                    self.shulkds_server_menu.hits.push(HitRect {
                        rect: save_rect,
                        action: MenuAction::SubmitSetHome,
                    });
                    self.shulkds_server_menu.hits.push(HitRect {
                        rect: cancel_rect,
                        action: MenuAction::CancelSetHome,
                    });
                } else {
                    // Sub-header row: label + compact home quota counter.
                    batch.text_scaled(a, "SAVED HOMES", ix + 1.0, iy + 2.0, 0.72, TEXT_MUTED, true);
                    let limit = if self.shulkds_server_menu.unlimited_homes {
                        "Unlimited".to_string()
                    } else if self.shulkds_server_menu.max_homes > 0 {
                        self.shulkds_server_menu.max_homes.to_string()
                    } else {
                        "?".to_string()
                    };
                    let count_badge = if self.shulkds_server_menu.loaded {
                        format!("{} / {limit}", self.shulkds_server_menu.homes.len())
                    } else {
                        "Syncing...".to_string()
                    };
                    let cbw = (HudBatch::text_width(a, &count_badge) * 0.72 + 8.0).round();
                    draw_chip(
                        batch,
                        a,
                        ix + iw - cbw,
                        iy,
                        11.0,
                        &count_badge,
                        0.72,
                        KEYCAP_BG,
                        KEYCAP_BORDER,
                        TEXT_LAVENDER,
                    );

                    let homes = self.shulkds_server_menu.homes.clone();
                    let add_h = 19.0;
                    let add_rect = [ix, iy + ih - add_h, iw, add_h];
                    let list_y = iy + 14.0;
                    let list_h = (add_rect[1] - 4.0 - list_y).max(20.0);
                    let row_gap = if has_banner { 2.0 } else { 3.0 };
                    let row_h = ((list_h - row_gap * (VISIBLE_HOME_ROWS as f32 - 1.0))
                        / VISIBLE_HOME_ROWS as f32)
                        .floor()
                        .clamp(19.0, 24.0);

                    if homes.is_empty() {
                        let title_msg = if self.shulkds_server_menu.loaded {
                            "No homes saved yet"
                        } else {
                            "Connecting to ShulkCore..."
                        };
                        let sub_msg = if self.shulkds_server_menu.loaded {
                            "Select '+ Set Home Here' below to save this spot."
                        } else {
                            "Waiting for live server menu snapshot."
                        };
                        let tw = HudBatch::text_width(a, title_msg) * 0.9;
                        let sw = HudBatch::text_width(a, sub_msg) * 0.74;
                        let mid_y = list_y + (list_h - 20.0) * 0.5;
                        batch.text_scaled(
                            a,
                            title_msg,
                            ix + ((iw - tw) * 0.5).max(0.0),
                            mid_y,
                            0.9,
                            TEXT_SUB,
                            true,
                        );
                        batch.text_scaled(
                            a,
                            sub_msg,
                            ix + ((iw - sw) * 0.5).max(0.0),
                            mid_y + 12.0,
                            0.74,
                            TEXT_MUTED,
                            true,
                        );
                    } else {
                        let needs_scroll = homes.len() > VISIBLE_HOME_ROWS;
                        let row_total_w = if needs_scroll { iw - 7.0 } else { iw };
                        let del_w = 32.0;
                        let tp_w = (row_total_w - del_w - 4.0).max(80.0);
                        let end =
                            (self.shulkds_server_menu.scroll + VISIBLE_HOME_ROWS).min(homes.len());
                        let compact = row_h < 22.0;

                        for (slot, i) in (self.shulkds_server_menu.scroll..end).enumerate() {
                            let home = &homes[i];
                            let ry = list_y + slot as f32 * (row_h + row_gap);
                            let row_sel = self.shulkds_server_menu.selected == i;
                            let tp_rect = [ix, ry, tp_w, row_h];
                            let del_rect = [ix + tp_w + 4.0, ry, del_w, row_h];
                            let tp_hov = is_hovered(tp_rect);
                            let del_hov = is_hovered(del_rect);
                            let tp_focus = row_sel && self.shulkds_server_menu.focus_col == 0;
                            let del_focus = row_sel && self.shulkds_server_menu.focus_col == 1;

                            draw_card_row(
                                batch,
                                a,
                                tp_rect,
                                tp_focus,
                                tp_hov,
                                if tp_focus {
                                    ROW_FOCUS_BG
                                } else if tp_hov {
                                    ROW_HOVER_BG
                                } else {
                                    ROW_BG
                                },
                                if tp_focus {
                                    ROW_FOCUS_BORDER
                                } else if tp_hov {
                                    ROW_HOVER_BORDER
                                } else {
                                    ROW_BORDER
                                },
                                tp_focus.then_some(ROW_ACCENT),
                            );

                            // Left framed 14x14 pixel-art dimension icon.
                            let (dim_name, dim_sprite, dim_color) = world_info(&home.world);
                            let icon_sz = if compact { 12.0 } else { 14.0 };
                            let frame_sz = icon_sz + 2.0;
                            let icon_fx = tp_rect[0] + 6.0;
                            let icon_fy = ry + ((row_h - frame_sz) * 0.5).floor();
                            batch.fill(
                                a,
                                icon_fx,
                                icon_fy,
                                frame_sz,
                                frame_sz,
                                rgba(10, 6, 18, 255),
                            );
                            if a.sprites.contains_key(dim_sprite) {
                                batch.sprite_scaled(
                                    a,
                                    dim_sprite,
                                    icon_fx + 1.0,
                                    icon_fy + 1.0,
                                    icon_sz,
                                    icon_sz,
                                    u32::MAX,
                                );
                            } else {
                                batch.fill(
                                    a,
                                    icon_fx + 2.0,
                                    icon_fy + 2.0,
                                    icon_sz - 2.0,
                                    icon_sz - 2.0,
                                    dim_color,
                                );
                            }

                            // Home title + coordinates & dimension subtitle.
                            let text_x = icon_fx + frame_sz + 6.0;
                            let cue_w = if tp_focus || tp_hov { 24.0 } else { 6.0 };
                            let text_max_w = (tp_rect[0] + tp_rect[2] - text_x - cue_w).max(40.0);
                            let name_scale = if compact { 0.84 } else { 0.92 };
                            let sub_scale = if compact { 0.68 } else { 0.72 };
                            let shown_name =
                                fit_single_line(a, &home.name, text_max_w, name_scale);
                            batch.text_scaled(
                                a,
                                &shown_name,
                                text_x,
                                ry + if compact { 2.5 } else { 3.5 },
                                name_scale,
                                if tp_focus { TEXT_FOCUS } else { TEXT_WHITE },
                                true,
                            );
                            let coords = format!(
                                "{}, {}, {}  \u{00B7}  {dim_name}",
                                home.x, home.y, home.z
                            );
                            let shown_coords =
                                fit_single_line(a, &coords, text_max_w, sub_scale);
                            batch.text_scaled(
                                a,
                                &shown_coords,
                                text_x,
                                ry + if compact { 11.5 } else { 13.5 },
                                sub_scale,
                                TEXT_SUB,
                                true,
                            );

                            if tp_focus || tp_hov {
                                let cue = "TP";
                                let cw = HudBatch::text_width(a, cue) * 0.72;
                                batch.text_scaled(
                                    a,
                                    cue,
                                    tp_rect[0] + tp_rect[2] - cw - 6.0,
                                    ry + (row_h - 8.0 * 0.72) * 0.5 + 0.5,
                                    0.72,
                                    if tp_focus { TEXT_FOCUS } else { TEXT_LAVENDER },
                                    true,
                                );
                            }

                            // Quiet delete action button (illuminates crimson only on focus/hover).
                            let del_active = del_focus || del_hov;
                            draw_action_btn(
                                batch,
                                a,
                                del_rect,
                                "Del",
                                if del_active {
                                    DANGER_FOCUS_BG
                                } else {
                                    DANGER_QUIET_BG
                                },
                                if del_active {
                                    DANGER_FOCUS_BORDER
                                } else {
                                    DANGER_QUIET_BORDER
                                },
                                if del_focus {
                                    TEXT_FOCUS
                                } else if del_hov {
                                    TEXT_WHITE
                                } else {
                                    DANGER_QUIET_FG
                                },
                                del_active,
                            );

                            self.shulkds_server_menu.hits.push(HitRect {
                                rect: tp_rect,
                                action: MenuAction::TpHome(home.name.clone()),
                            });
                            self.shulkds_server_menu.hits.push(HitRect {
                                rect: del_rect,
                                action: MenuAction::DelHome(home.name.clone()),
                            });
                        }

                        if needs_scroll {
                            draw_scrollbar(
                                batch,
                                a,
                                ix + iw - 3.0,
                                list_y,
                                list_h,
                                homes.len(),
                                VISIBLE_HOME_ROWS,
                                self.shulkds_server_menu.scroll,
                            );
                        }
                    }

                    // Pinned bottom `+ Set Home Here` primary CTA.
                    let add_idx = homes.len();
                    let add_focus = self.shulkds_server_menu.selected == add_idx;
                    let add_hov = is_hovered(add_rect);
                    let add_active = add_focus || add_hov;
                    draw_action_btn(
                        batch,
                        a,
                        add_rect,
                        "+ Set Home Here",
                        if add_active {
                            PRIMARY_FOCUS_BG
                        } else {
                            PRIMARY_BG
                        },
                        if add_active {
                            PRIMARY_FOCUS_BORDER
                        } else {
                            PRIMARY_BORDER
                        },
                        if add_focus { TEXT_FOCUS } else { TEXT_WHITE },
                        add_active,
                    );
                    if add_focus {
                        batch.fill(
                            a,
                            add_rect[0] + 1.0,
                            add_rect[1] + 1.0,
                            2.0,
                            add_rect[3] - 2.0,
                            ROW_ACCENT,
                        );
                    }
                    self.shulkds_server_menu.hits.push(HitRect {
                        rect: add_rect,
                        action: MenuAction::StartSetHome,
                    });
                }
            }
            ServerMenuTab::Tpa => {
                let reqs = self.shulkds_server_menu.tpa_requests.clone();
                let players = self.shulkds_server_menu.players.clone();
                let total = reqs.len() + players.len();

                // Sub-header row with clear incoming/online summary.
                let heading = if !reqs.is_empty() && !players.is_empty() {
                    "REQUESTS & PLAYERS"
                } else if !reqs.is_empty() {
                    "INCOMING REQUESTS"
                } else {
                    "ONLINE PLAYERS"
                };
                batch.text_scaled(a, heading, ix + 1.0, iy + 2.0, 0.72, TEXT_MUTED, true);

                let mut badge_right = ix + iw;
                let online_lbl = format!("{} online", players.len());
                let ow = (HudBatch::text_width(a, &online_lbl) * 0.72 + 8.0).round();
                badge_right -= ow;
                draw_chip(
                    batch,
                    a,
                    badge_right,
                    iy,
                    11.0,
                    &online_lbl,
                    0.72,
                    KEYCAP_BG,
                    KEYCAP_BORDER,
                    TEXT_LAVENDER,
                );
                if !reqs.is_empty() {
                    let req_lbl = format!("{} pending", reqs.len());
                    let rw = (HudBatch::text_width(a, &req_lbl) * 0.72 + 8.0).round();
                    badge_right -= rw + 4.0;
                    draw_chip(
                        batch,
                        a,
                        badge_right,
                        iy,
                        11.0,
                        &req_lbl,
                        0.72,
                        SUCCESS_BG,
                        SUCCESS_BORDER,
                        TEXT_MINT,
                    );
                }

                let list_y = iy + 14.0;
                let list_h = (iy + ih - list_y).max(20.0);
                let row_gap = if has_banner { 2.0 } else { 3.0 };
                let row_h = ((list_h - row_gap * (VISIBLE_TPA_ROWS as f32 - 1.0))
                    / VISIBLE_TPA_ROWS as f32)
                    .floor()
                    .clamp(19.0, 23.0);

                if total == 0 {
                    let title_msg = if self.shulkds_server_menu.loaded {
                        "No other players online"
                    } else {
                        "Connecting to ShulkCore..."
                    };
                    let sub_msg = if self.shulkds_server_menu.loaded {
                        "Incoming TPA requests and online players appear here."
                    } else {
                        "Waiting for live server menu snapshot."
                    };
                    let tw = HudBatch::text_width(a, title_msg) * 0.9;
                    let sw = HudBatch::text_width(a, sub_msg) * 0.74;
                    let mid_y = list_y + (list_h - 20.0) * 0.5;
                    batch.text_scaled(
                        a,
                        title_msg,
                        ix + ((iw - tw) * 0.5).max(0.0),
                        mid_y,
                        0.9,
                        TEXT_SUB,
                        true,
                    );
                    batch.text_scaled(
                        a,
                        sub_msg,
                        ix + ((iw - sw) * 0.5).max(0.0),
                        mid_y + 12.0,
                        0.74,
                        TEXT_MUTED,
                        true,
                    );
                } else {
                    let needs_scroll = total > VISIBLE_TPA_ROWS;
                    let row_total_w = if needs_scroll { iw - 7.0 } else { iw };
                    let mut faces = Vec::new();
                    let end = (self.shulkds_server_menu.scroll + VISIBLE_TPA_ROWS).min(total);

                    for (slot, row_idx) in (self.shulkds_server_menu.scroll..end).enumerate() {
                        let ry = list_y + slot as f32 * (row_h + row_gap);
                        let row_sel = self.shulkds_server_menu.selected == row_idx;

                        if row_idx < reqs.len() {
                            let req = &reqs[row_idx];
                            let (skin, show_hat) = tpa_skins
                                .get(row_idx)
                                .map(|(s, h)| (s.as_str(), *h))
                                .unwrap_or(("entity/player/wide/steve", true));
                            let deny_w = 38.0;
                            let acc_rect = [ix, ry, (row_total_w - deny_w - 4.0).max(80.0), row_h];
                            let deny_rect = [ix + acc_rect[2] + 4.0, ry, deny_w, row_h];
                            let acc_hov = is_hovered(acc_rect);
                            let deny_hov = is_hovered(deny_rect);
                            let acc_focus = row_sel && self.shulkds_server_menu.focus_col == 0;
                            let deny_focus = row_sel && self.shulkds_server_menu.focus_col == 1;

                            draw_card_row(
                                batch,
                                a,
                                acc_rect,
                                acc_focus,
                                acc_hov,
                                if acc_focus {
                                    SUCCESS_FOCUS_BG
                                } else if acc_hov {
                                    rgba(30, 76, 54, 250)
                                } else {
                                    SUCCESS_BG
                                },
                                if acc_focus {
                                    SUCCESS_FOCUS_BORDER
                                } else {
                                    SUCCESS_BORDER
                                },
                                Some(SUCCESS_ACCENT),
                            );

                            let face_x = acc_rect[0] + 7.0;
                            let face_y = ry + ((row_h - 12.0) * 0.5).floor();
                            batch.fill(
                                a,
                                face_x - 1.0,
                                face_y - 1.0,
                                14.0,
                                14.0,
                                rgba(10, 6, 18, 255),
                            );
                            horizon_client::tab_list::face(
                                &mut faces,
                                skin,
                                face_x.round() as i32,
                                face_y.round() as i32,
                                12,
                                show_hat,
                                false,
                                u32::MAX,
                            );

                            let exp = format!("{}s", req.expires_in);
                            let exp_w = (HudBatch::text_width(a, &exp) * 0.72 + 8.0).round();
                            let exp_x = acc_rect[0] + acc_rect[2] - exp_w - 5.0;
                            draw_chip(
                                batch,
                                a,
                                exp_x,
                                ry + ((row_h - 11.0) * 0.5).floor(),
                                11.0,
                                &exp,
                                0.72,
                                rgba(18, 56, 36, 245),
                                SUCCESS_BORDER,
                                TEXT_MINT,
                            );

                            let tx = face_x + 17.0;
                            let avail = (exp_x - tx - 6.0).max(32.0);
                            let label = fit_single_line(
                                a,
                                &format!("Accept {}", req.name),
                                avail,
                                0.9,
                            );
                            batch.text_scaled(
                                a,
                                &label,
                                tx,
                                ry + (row_h - 8.0 * 0.9) * 0.5 + 0.5,
                                0.9,
                                if acc_focus { TEXT_FOCUS } else { TEXT_WHITE },
                                true,
                            );

                            let deny_active = deny_focus || deny_hov;
                            draw_action_btn(
                                batch,
                                a,
                                deny_rect,
                                "Deny",
                                if deny_active {
                                    DANGER_FOCUS_BG
                                } else {
                                    DANGER_QUIET_BG
                                },
                                if deny_active {
                                    DANGER_FOCUS_BORDER
                                } else {
                                    DANGER_QUIET_BORDER
                                },
                                if deny_focus {
                                    TEXT_FOCUS
                                } else if deny_hov {
                                    TEXT_WHITE
                                } else {
                                    DANGER_QUIET_FG
                                },
                                deny_active,
                            );

                            self.shulkds_server_menu.hits.push(HitRect {
                                rect: acc_rect,
                                action: MenuAction::AcceptTpa(req.name.clone()),
                            });
                            self.shulkds_server_menu.hits.push(HitRect {
                                rect: deny_rect,
                                action: MenuAction::DenyTpa(req.name.clone()),
                            });
                        } else {
                            let p_idx = row_idx - reqs.len();
                            let p = &players[p_idx];
                            let (skin, show_hat) = player_skins
                                .get(p_idx)
                                .map(|(s, h)| (s.as_str(), *h))
                                .unwrap_or(("entity/player/wide/steve", true));
                            let rect = [ix, ry, row_total_w, row_h];
                            let hov = is_hovered(rect);

                            draw_card_row(
                                batch,
                                a,
                                rect,
                                row_sel,
                                hov,
                                if row_sel {
                                    ROW_FOCUS_BG
                                } else if hov {
                                    ROW_HOVER_BG
                                } else {
                                    ROW_BG
                                },
                                if row_sel {
                                    ROW_FOCUS_BORDER
                                } else if hov {
                                    ROW_HOVER_BORDER
                                } else {
                                    ROW_BORDER
                                },
                                row_sel.then_some(ROW_ACCENT),
                            );

                            let face_x = ix + 7.0;
                            let face_y = ry + ((row_h - 12.0) * 0.5).floor();
                            batch.fill(
                                a,
                                face_x - 1.0,
                                face_y - 1.0,
                                14.0,
                                14.0,
                                rgba(10, 6, 18, 255),
                            );
                            horizon_client::tab_list::face(
                                &mut faces,
                                skin,
                                face_x.round() as i32,
                                face_y.round() as i32,
                                12,
                                show_hat,
                                false,
                                u32::MAX,
                            );

                            let chip_lbl = "/tpa";
                            let chip_w = (HudBatch::text_width(a, chip_lbl) * 0.72 + 8.0).round();
                            let chip_x = rect[0] + rect[2] - chip_w - 6.0;
                            draw_chip(
                                batch,
                                a,
                                chip_x,
                                ry + ((row_h - 11.0) * 0.5).floor(),
                                11.0,
                                chip_lbl,
                                0.72,
                                if row_sel || hov {
                                    PRIMARY_FOCUS_BG
                                } else {
                                    KEYCAP_BG
                                },
                                if row_sel || hov {
                                    PRIMARY_FOCUS_BORDER
                                } else {
                                    KEYCAP_BORDER
                                },
                                if row_sel { TEXT_FOCUS } else { TEXT_LAVENDER },
                            );

                            let mut tx = face_x + 17.0;
                            let trimmed_prefix = p.prefix.trim();
                            if !trimmed_prefix.is_empty() {
                                let pw_chip = draw_chip(
                                    batch,
                                    a,
                                    tx,
                                    ry + ((row_h - 11.0) * 0.5).floor(),
                                    11.0,
                                    trimmed_prefix,
                                    0.7,
                                    rgba(44, 24, 70, 240),
                                    rgba(104, 68, 152, 180),
                                    TEXT_LAVENDER,
                                );
                                tx += pw_chip + 5.0;
                            }
                            let avail = (chip_x - tx - 6.0).max(28.0);
                            let name_shown = fit_single_line(a, &p.name, avail, 0.9);
                            batch.text_scaled(
                                a,
                                &name_shown,
                                tx,
                                ry + (row_h - 8.0 * 0.9) * 0.5 + 0.5,
                                0.9,
                                if row_sel { TEXT_FOCUS } else { TEXT_WHITE },
                                true,
                            );

                            self.shulkds_server_menu.hits.push(HitRect {
                                rect,
                                action: MenuAction::SendTpa(p.name.clone()),
                            });
                        }
                    }
                    horizon_client::hud_layout::paint(batch, a, &faces);

                    if needs_scroll {
                        draw_scrollbar(
                            batch,
                            a,
                            ix + iw - 3.0,
                            list_y,
                            list_h,
                            total,
                            VISIBLE_TPA_ROWS,
                            self.shulkds_server_menu.scroll,
                        );
                    }
                }
            }
            ServerMenuTab::Enchants => {
                let enchants = self.shulkds_server_menu.enchants.clone();
                if enchants.is_empty() {
                    let title_msg = if self.shulkds_server_menu.loaded {
                        "No custom enchantments"
                    } else {
                        "Connecting to ShulkCore..."
                    };
                    let sub_msg = if self.shulkds_server_menu.loaded {
                        "Custom server enchantments will be listed here."
                    } else {
                        "Waiting for live server menu snapshot."
                    };
                    let tw = HudBatch::text_width(a, title_msg) * 0.9;
                    let sw = HudBatch::text_width(a, sub_msg) * 0.74;
                    let mid_y = iy + (ih - 20.0) * 0.5;
                    batch.text_scaled(
                        a,
                        title_msg,
                        ix + ((iw - tw) * 0.5).max(0.0),
                        mid_y,
                        0.9,
                        TEXT_SUB,
                        true,
                    );
                    batch.text_scaled(
                        a,
                        sub_msg,
                        ix + ((iw - sw) * 0.5).max(0.0),
                        mid_y + 12.0,
                        0.74,
                        TEXT_MUTED,
                        true,
                    );
                } else {
                    // Clean two-column master-detail layout: scrollable enchant list on left,
                    // readable detail card on right.
                    let needs_scroll = enchants.len() > VISIBLE_ENCHANT_ROWS;
                    let col_gap = 6.0;
                    let left_total_w = ((iw - col_gap) * 0.43).floor().max(96.0);
                    let list_w = if needs_scroll {
                        left_total_w - 6.0
                    } else {
                        left_total_w
                    };
                    let detail_x = ix + left_total_w + col_gap;
                    let detail_w = (ix + iw - detail_x).max(110.0);

                    let row_gap = 2.0;
                    let row_h = ((ih - row_gap * (VISIBLE_ENCHANT_ROWS as f32 - 1.0))
                        / VISIBLE_ENCHANT_ROWS as f32)
                        .floor()
                        .clamp(17.0, 22.0);
                    let end = (self.shulkds_server_menu.scroll + VISIBLE_ENCHANT_ROWS)
                        .min(enchants.len());

                    for (slot, i) in (self.shulkds_server_menu.scroll..end).enumerate() {
                        let e = &enchants[i];
                        let ry = iy + slot as f32 * (row_h + row_gap);
                        let focused = self.shulkds_server_menu.selected == i;
                        let rect = [ix, ry, list_w, row_h];
                        let hov = is_hovered(rect);

                        let accent = if focused {
                            Some(if e.curse { TEXT_CURSE } else { ROW_ACCENT })
                        } else if e.curse {
                            Some(rgba(196, 62, 68, 175))
                        } else {
                            None
                        };
                        draw_card_row(
                            batch,
                            a,
                            rect,
                            focused,
                            hov,
                            if focused {
                                ROW_FOCUS_BG
                            } else if hov {
                                ROW_HOVER_BG
                            } else {
                                ROW_BG
                            },
                            if focused {
                                if e.curse {
                                    DANGER_FOCUS_BORDER
                                } else {
                                    ROW_FOCUS_BORDER
                                }
                            } else if hov {
                                ROW_HOVER_BORDER
                            } else {
                                ROW_BORDER
                            },
                            accent,
                        );

                        let tier_txt = (e.max_level > 1)
                            .then(|| horizon_client::enchant::level_name(e.max_level).to_string());
                        let tier_w = tier_txt
                            .as_ref()
                            .map_or(0.0, |s| HudBatch::text_width(a, s) * 0.68 + 6.0);

                        let name_raw = if e.name.trim().is_empty() {
                            e.id.as_str()
                        } else {
                            e.name.as_str()
                        };
                        let name_scale = 0.8;
                        let name_max_w = (list_w - 11.0 - tier_w).max(36.0);
                        let shown_name = fit_single_line(a, name_raw, name_max_w, name_scale);
                        let fg = if e.curse {
                            TEXT_CURSE
                        } else if focused {
                            TEXT_FOCUS
                        } else {
                            TEXT_WHITE
                        };
                        batch.text_scaled(
                            a,
                            &shown_name,
                            ix + 6.0,
                            ry + (row_h - 8.0 * name_scale) * 0.5 + 0.5,
                            name_scale,
                            fg,
                            true,
                        );

                        if let Some(tier) = tier_txt {
                            let tw = HudBatch::text_width(a, &tier) * 0.68;
                            batch.text_scaled(
                                a,
                                &tier,
                                ix + list_w - tw - 5.0,
                                ry + (row_h - 8.0 * 0.68) * 0.5 + 0.5,
                                0.68,
                                if focused { TEXT_LAVENDER } else { TEXT_MUTED },
                                true,
                            );
                        }

                        self.shulkds_server_menu.hits.push(HitRect {
                            rect,
                            action: MenuAction::SelectEnchant(i),
                        });
                    }

                    if needs_scroll {
                        draw_scrollbar(
                            batch,
                            a,
                            ix + left_total_w - 3.0,
                            iy,
                            ih,
                            enchants.len(),
                            VISIBLE_ENCHANT_ROWS,
                            self.shulkds_server_menu.scroll,
                        );
                    }

                    // Right detail pane for the selected enchantment.
                    let sel_idx = self
                        .shulkds_server_menu
                        .selected
                        .min(enchants.len().saturating_sub(1));
                    let e = &enchants[sel_idx];
                    let detail_rect = [detail_x, iy, detail_w, ih];
                    draw_outlined_box(
                        batch,
                        a,
                        detail_rect,
                        DETAIL_BG,
                        DETAIL_BORDER,
                        Some(rgba(196, 142, 255, 28)),
                    );

                    let dx = detail_x + 8.0;
                    let dw = (detail_w - 16.0).max(60.0);
                    let mut dy = iy + 7.0;

                    let title_raw = if e.name.trim().is_empty() {
                        e.id.as_str()
                    } else {
                        e.name.as_str()
                    };
                    let title_col = if e.curse { TEXT_CURSE } else { TEXT_WHITE };
                    let title_shown = fit_single_line(a, title_raw, dw, 1.0);
                    batch.text(a, &title_shown, dx, dy, title_col, true);
                    dy += 12.0;

                    // Metadata chips row (Curse / Max Tier / Applicable Item).
                    let mut mx = dx;
                    let chip_h = 11.0;
                    if e.curse {
                        let cw = draw_chip(
                            batch,
                            a,
                            mx,
                            dy,
                            chip_h,
                            "Curse",
                            0.7,
                            rgba(124, 28, 36, 245),
                            rgba(226, 92, 98, 225),
                            TEXT_WHITE,
                        );
                        mx += cw + 4.0;
                    }
                    if e.max_level > 1 {
                        let tier = format!("I-{}", horizon_client::enchant::level_name(e.max_level));
                        let cw = draw_chip(
                            batch,
                            a,
                            mx,
                            dy,
                            chip_h,
                            &tier,
                            0.7,
                            KEYCAP_BG,
                            KEYCAP_BORDER,
                            TEXT_LAVENDER,
                        );
                        mx += cw + 4.0;
                    }
                    if !e.item.trim().is_empty() {
                        let item_avail = (dx + dw - mx).max(24.0);
                        let item_shown =
                            fit_single_line(a, e.item.trim(), (item_avail - 8.0).max(16.0), 0.7);
                        draw_chip(
                            batch,
                            a,
                            mx,
                            dy,
                            chip_h,
                            &item_shown,
                            0.7,
                            rgba(34, 52, 86, 240),
                            rgba(94, 134, 198, 210),
                            rgba(216, 232, 255, 255),
                        );
                    }
                    dy += chip_h + 5.0;

                    // Subtle divider line.
                    batch.fill(a, dx, dy, dw, 1.0, DETAIL_DIVIDER);
                    dy += 5.0;

                    // Bottom obtain box (reserved first so summary never collides with it).
                    let has_obtain = !e.obtain.trim().is_empty();
                    let obtain_lines = if has_obtain {
                        wrap_text_lines(a, e.obtain.trim(), dw - 10.0, 0.76, 2)
                    } else {
                        Vec::new()
                    };
                    let obtain_box_h = if obtain_lines.is_empty() {
                        0.0
                    } else {
                        13.0 + obtain_lines.len() as f32 * 8.5 + 4.0
                    };
                    let summary_bottom = if obtain_box_h > 0.0 {
                        iy + ih - 7.0 - obtain_box_h - 5.0
                    } else {
                        iy + ih - 7.0
                    };

                    // Readable wrapped summary text at 0.82 scale.
                    let line_step = 9.5;
                    let max_sum_lines = ((summary_bottom - dy) / line_step).floor().max(1.0) as usize;
                    let sum_lines = wrap_text_lines(a, &e.summary, dw, 0.82, max_sum_lines);
                    let mut sy = dy;
                    for line in &sum_lines {
                        batch.text_scaled(a, line, dx, sy, 0.82, rgba(232, 224, 246, 255), true);
                        sy += line_step;
                    }

                    // Obtain footer inset.
                    if !obtain_lines.is_empty() {
                        let oy = iy + ih - 7.0 - obtain_box_h;
                        draw_outlined_box(
                            batch,
                            a,
                            [dx, oy, dw, obtain_box_h],
                            OBTAIN_BG,
                            rgba(76, 48, 114, 175),
                            None,
                        );
                        batch.text_scaled(
                            a,
                            "HOW TO OBTAIN",
                            dx + 5.0,
                            oy + 3.5,
                            0.64,
                            TEXT_MUTED,
                            true,
                        );
                        let mut ly = oy + 12.0;
                        for line in &obtain_lines {
                            batch.text_scaled(a, line, dx + 5.0, ly, 0.76, TEXT_LAVENDER, true);
                            ly += 8.5;
                        }
                    }

                    // Subtle index counter in top-right corner of detail card when scrolling.
                    if enchants.len() > 1 {
                        let idx_txt = format!("{}/{}", sel_idx + 1, enchants.len());
                        let itw = HudBatch::text_width(a, &idx_txt) * 0.68;
                        batch.text_scaled(
                            a,
                            &idx_txt,
                            detail_x + detail_w - itw - 7.0,
                            iy + 8.0,
                            0.68,
                            TEXT_MUTED,
                            true,
                        );
                    }
                }
            }
            ServerMenuTab::Commands => {
                let use_server = !self.shulkds_server_menu.commands.is_empty();
                let server_cmds = if use_server {
                    self.shulkds_server_menu.commands.clone()
                } else {
                    Vec::new()
                };
                let total = if use_server {
                    server_cmds.len()
                } else {
                    QUICK_COMMANDS.len()
                };
                let needs_scroll = total > VISIBLE_COMMAND_ROWS;
                let row_w = if needs_scroll { iw - 7.0 } else { iw };
                let gap = if has_banner { 3.0 } else { 4.0 };
                let card_h = ((ih - gap * (VISIBLE_COMMAND_ROWS as f32 - 1.0))
                    / VISIBLE_COMMAND_ROWS as f32)
                    .floor()
                    .clamp(25.0, 32.0);
                let end = (self.shulkds_server_menu.scroll + VISIBLE_COMMAND_ROWS).min(total);

                for (slot, i) in (self.shulkds_server_menu.scroll..end).enumerate() {
                    let ry = iy + slot as f32 * (card_h + gap);
                    let focused = self.shulkds_server_menu.selected == i;
                    let rect = [ix, ry, row_w, card_h];
                    let hov = is_hovered(rect);

                    draw_card_row(
                        batch,
                        a,
                        rect,
                        focused,
                        hov,
                        if focused {
                            ROW_FOCUS_BG
                        } else if hov {
                            ROW_HOVER_BG
                        } else {
                            ROW_BG
                        },
                        if focused {
                            ROW_FOCUS_BORDER
                        } else if hov {
                            ROW_HOVER_BORDER
                        } else {
                            ROW_BORDER
                        },
                        focused.then_some(ROW_ACCENT),
                    );

                    let (title, subtitle, badge, badge_bg, badge_border, action) = if use_server {
                        let entry = &server_cmds[i];
                        let cmd = entry.cmd.trim();
                        let label = if entry.label.trim().is_empty() {
                            cmd
                        } else {
                            entry.label.trim()
                        };
                        let desc = entry.desc.trim();
                        let mode = entry.command_mode();
                        let (badge_txt, bg, border) = match mode {
                            CommandMode::Run => (cmd, KEYCAP_BG, KEYCAP_BORDER),
                            CommandMode::Suggest => (
                                cmd,
                                rgba(28, 60, 102, 245),
                                rgba(92, 152, 224, 220),
                            ),
                            CommandMode::Url => {
                                let is_http =
                                    cmd.starts_with("https://") || cmd.starts_with("http://");
                                (
                                    if is_http { "OPEN LINK" } else { "COPY" },
                                    SUCCESS_BG,
                                    SUCCESS_BORDER,
                                )
                            }
                        };
                        let act = command_action(entry)
                            .unwrap_or_else(|| MenuAction::RunCommand(cmd.to_string()));
                        (label, desc, badge_txt, bg, border, act)
                    } else {
                        let entry = &QUICK_COMMANDS[i];
                        let action = if entry.sync_only {
                            MenuAction::Refresh
                        } else {
                            MenuAction::RunCommand(entry.command.to_string())
                        };
                        (
                            entry.title,
                            entry.subtitle,
                            entry.badge,
                            KEYCAP_BG,
                            KEYCAP_BORDER,
                            action,
                        )
                    };

                    let chip_scale = 0.74;
                    let max_badge_w = (row_w * 0.36).max(54.0);
                    let shown_badge = fit_single_line(
                        a,
                        badge,
                        (max_badge_w - 8.0).max(32.0),
                        chip_scale,
                    );
                    let bw = (HudBatch::text_width(a, &shown_badge) * chip_scale + 8.0).round();
                    let bx = ix + row_w - bw - 6.0;
                    draw_chip(
                        batch,
                        a,
                        bx,
                        ry + ((card_h - 12.0) * 0.5).floor(),
                        12.0,
                        &shown_badge,
                        chip_scale,
                        badge_bg,
                        if focused { ROW_FOCUS_BORDER } else { badge_border },
                        if focused { TEXT_FOCUS } else { TEXT_LAVENDER },
                    );

                    let text_x = ix + 8.0;
                    let text_max_w = (bx - text_x - 8.0).max(60.0);
                    let title_scale = 0.92;
                    let shown_title = fit_single_line(a, title, text_max_w, title_scale);
                    let has_sub = !subtitle.is_empty();
                    let title_y = if has_sub {
                        ry + if card_h < 28.0 { 4.0 } else { 5.5 }
                    } else {
                        ry + (card_h - 8.0 * title_scale) * 0.5 + 0.5
                    };
                    batch.text_scaled(
                        a,
                        &shown_title,
                        text_x,
                        title_y,
                        title_scale,
                        if focused { TEXT_FOCUS } else { TEXT_WHITE },
                        true,
                    );
                    if has_sub {
                        let desc_scale = 0.76;
                        let shown_desc = fit_single_line(a, subtitle, text_max_w, desc_scale);
                        batch.text_scaled(
                            a,
                            &shown_desc,
                            text_x,
                            ry + if card_h < 28.0 { 14.5 } else { 17.5 },
                            desc_scale,
                            TEXT_SUB,
                            true,
                        );
                    }

                    self.shulkds_server_menu.hits.push(HitRect { rect, action });
                }

                if needs_scroll {
                    draw_scrollbar(
                        batch,
                        a,
                        ix + iw - 3.0,
                        iy,
                        ih,
                        total,
                        VISIBLE_COMMAND_ROWS,
                        self.shulkds_server_menu.scroll,
                    );
                }
            }
        }

        // --- Context-Aware Controller Keycap Footer (17px) ---
        batch.fill(a, hdr_x, footer_y, hdr_w, footer_h, FOOTER_BG);
        batch.fill(a, hdr_x, footer_y, hdr_w, 1.0, FOOTER_DIVIDER);

        let legend: &[(&str, &str)] = if self.shulkds_server_menu.setting_home {
            &[("L/R", "Switch"), ("A", "Confirm"), ("B", "Cancel")]
        } else {
            match self.shulkds_server_menu.tab {
                ServerMenuTab::Homes => {
                    if self.shulkds_server_menu.selected < self.shulkds_server_menu.homes.len() {
                        &[
                            ("A", "Teleport"),
                            ("X", "Delete"),
                            ("Y", "Sync"),
                            ("B", "Close"),
                        ]
                    } else {
                        &[("A", "Set Home"), ("Y", "Sync"), ("B", "Close")]
                    }
                }
                ServerMenuTab::Tpa => {
                    if self.shulkds_server_menu.selected
                        < self.shulkds_server_menu.tpa_requests.len()
                    {
                        &[
                            ("A", "Accept"),
                            ("X", "Deny"),
                            ("Y", "Sync"),
                            ("B", "Close"),
                        ]
                    } else if !self.shulkds_server_menu.players.is_empty() {
                        &[("A", "Send TPA"), ("Y", "Sync"), ("B", "Close")]
                    } else {
                        &[("Y", "Sync"), ("B", "Close")]
                    }
                }
                ServerMenuTab::Enchants => {
                    &[("D-Pad", "Browse"), ("Y", "Sync"), ("B", "Close")]
                }
                ServerMenuTab::Commands => &[("A", "Run"), ("Y", "Sync"), ("B", "Close")],
            }
        };
        draw_footer_legend(batch, a, [px, footer_y + 1.0, pw, footer_h - 1.0], legend);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_shulk_server_addresses() {
        assert!(is_shulk_server_address("shulk.sensh.in"));
        assert!(is_shulk_server_address("SHULK.SENSH.IN:25565"));
        assert!(is_shulk_server_address("mc.shulk.sensh.in:9005"));
        assert!(!is_shulk_server_address("play.example.com"));
    }

    #[test]
    fn parses_server_menu_snapshot_json() {
        let mut state = ServerMenuState::default();
        let json = br#"{"server":"Shulk Server","combatSeconds":12,"maxHomes":2,"unlimitedHomes":false,"homes":[{"name":"base","world":"world","x":10,"y":64,"z":-20}],"tpaRequests":[{"name":"Alex","expiresIn":41}],"players":[{"name":"Alex","prefix":"[Member] "}]}"#;
        assert!(state.apply_payload(json));
        assert!(state.loaded);
        assert_eq!(state.combat_seconds, 12);
        assert_eq!(state.max_homes, 2);
        assert_eq!(state.homes.len(), 1);
        assert_eq!(state.homes[0].name, "base");
        assert_eq!(state.tpa_requests.len(), 1);
        assert_eq!(state.players[0].prefix, "[Member] ");
    }

    #[test]
    fn sanitizes_home_names_to_shulkcore_rules() {
        assert_eq!(sanitize_home_name(" My Base_1! "), "mybase_1");
        assert_eq!(
            sanitize_home_name("abcdefghijklmnopqrst"),
            "abcdefghijklmnop"
        );
    }

    #[test]
    fn parses_server_menu_enchants_array() {
        let mut state = ServerMenuState::default();
        let json = br#"{"server":"Shulk Server","enchants":[{"id":"shulk:vein_miner","name":"Vein Miner","item":"Pickaxes","maxLevel":3,"curse":false,"summary":"Breaks connected matching ores.","obtain":"Enchanting Table"},{"id":"shulk:fragility_curse","name":"Curse of Fragility","item":"Gear","maxLevel":1,"curse":true,"summary":"Takes extra durability damage.","obtain":"Loot chests"}]}"#;
        assert!(state.apply_payload(json));
        assert_eq!(state.enchants.len(), 2);
        assert_eq!(state.enchants[0].name, "Vein Miner");
        assert_eq!(state.enchants[0].max_level, 3);
        assert!(!state.enchants[0].curse);
        assert_eq!(state.enchants[1].name, "Curse of Fragility");
        assert_eq!(state.enchants[1].max_level, 1);
        assert!(state.enchants[1].curse);
    }

    #[test]
    fn parses_server_menu_commands_and_falls_back_when_missing_or_empty() {
        let mut state = ServerMenuState::default();
        state.tab = ServerMenuTab::Commands;

        // Missing commands -> fallback to QUICK_COMMANDS.
        let missing = br#"{"server":"Shulk Server"}"#;
        assert!(state.apply_payload(missing));
        assert!(state.commands.is_empty());
        assert_eq!(state.item_count(), QUICK_COMMANDS.len());

        // Populated commands -> preserves server order and scrolls.
        let full = br#"{"server":"Shulk Server","commands":[{"cmd":"/spawn","label":"Spawn","desc":"Teleport back to Spawn (5s countdown)"},{"cmd":"/clearlag time","label":"ClearLag Time","desc":"Check time until next entity clear"},{"cmd":"/trade","label":"Trade","desc":"Trade with a nearby player"},{"cmd":"/homes","label":"Homes","desc":"List saved homes"},{"cmd":"/rules","label":"Rules","desc":"Show server rules"}]}"#;
        assert!(state.apply_payload(full));
        assert_eq!(state.commands.len(), 5);
        assert_eq!(state.item_count(), 5);
        assert_eq!(state.commands[0].cmd, "/spawn");
        assert_eq!(state.commands[1].label, "ClearLag Time");
        assert_eq!(state.commands[2].desc, "Trade with a nearby player");

        // Scrolling down to the last entry updates scroll offset.
        state.selected = 4;
        state.ensure_visible();
        assert_eq!(state.scroll, 1);

        // Live reload with fewer entries clamps selection and scroll immediately.
        let shorter = br#"{"server":"Shulk Server","commands":[{"cmd":"/spawn","label":"Spawn","desc":"Back to spawn"},{"cmd":"/trade","label":"Trade","desc":"Open trade"}]}"#;
        assert!(state.apply_payload(shorter));
        assert_eq!(state.commands.len(), 2);
        assert_eq!(state.selected, 1);
        assert_eq!(state.scroll, 0);

        // Empty commands array -> falls back to QUICK_COMMANDS.
        let empty = br#"{"server":"Shulk Server","commands":[]}"#;
        assert!(state.apply_payload(empty));
        assert!(state.commands.is_empty());
        assert_eq!(state.item_count(), QUICK_COMMANDS.len());
    }

    #[test]
    fn parses_command_modes_banner_and_badges() {
        let mut state = ServerMenuState::default();
        let json = br#"{
            "server": "Shulk Server",
            "banner": "Event tonight at 8pm!",
            "badges": [
                {"label": "End", "value": "Closed", "color": "red"},
                {"label": "TPS", "value": "20", "color": "unknown_color"}
            ],
            "commands": [
                {"cmd": "/spawn", "label": "Spawn", "desc": "Go to spawn"},
                {"cmd": "/trade ", "label": "Trade", "desc": "Trade with player", "mode": "suggest"},
                {"cmd": "https://shulk.sensh.in", "label": "Website", "desc": "Open site", "mode": "url"}
            ]
        }"#;
        assert!(state.apply_payload(json));
        assert_eq!(state.banner, "Event tonight at 8pm!");
        assert_eq!(state.badges.len(), 2);
        assert_eq!(state.badges[0].label, "End");
        assert_eq!(badge_bg_color(&state.badges[0].color), rgba(138, 34, 34, 245));
        assert_eq!(badge_bg_color(&state.badges[1].color), rgba(88, 82, 96, 245));

        assert_eq!(state.commands[0].command_mode(), CommandMode::Run);
        assert_eq!(
            command_action(&state.commands[0]),
            Some(MenuAction::RunCommand("/spawn".to_string()))
        );
        assert_eq!(state.commands[1].command_mode(), CommandMode::Suggest);
        assert_eq!(
            command_action(&state.commands[1]),
            Some(MenuAction::SuggestCommand("/trade ".to_string()))
        );
        assert_eq!(state.commands[2].command_mode(), CommandMode::Url);
        assert_eq!(
            command_action(&state.commands[2]),
            Some(MenuAction::OpenUrl("https://shulk.sensh.in".to_string()))
        );
    }

    #[test]
    fn home_and_tpa_rows_expose_two_horizontal_controls() {
        let mut state = ServerMenuState::default();
        state.homes.push(ServerHomeEntry {
            name: "base".into(),
            world: "world".into(),
            x: 0,
            y: 64,
            z: 0,
        });
        assert_eq!(state.row_col_count(0), 2);
        assert_eq!(state.row_col_count(1), 1);

        state.tab = ServerMenuTab::Tpa;
        state.tpa_requests.push(ServerTpaRequest {
            name: "Alex".into(),
            expires_in: 30,
        });
        state.players.push(ServerPlayerEntry {
            name: "Steve".into(),
            prefix: "[Member] ".into(),
        });
        assert_eq!(state.row_col_count(0), 2);
        assert_eq!(state.row_col_count(1), 1);
    }

    #[test]
    fn scroll_by_clamps_to_list_bounds_across_tabs() {
        let mut state = ServerMenuState::default();
        for i in 0..8 {
            state.enchants.push(ServerEnchantEntry {
                id: format!("shulk:e{i}"),
                name: format!("Enchant {i}"),
                item: "Sword".into(),
                max_level: 3,
                curse: false,
                summary: "Test summary".into(),
                obtain: "Table".into(),
            });
        }
        state.tab = ServerMenuTab::Enchants;
        assert!(!state.scroll_by(-1));
        assert!(state.scroll_by(1));
        assert_eq!(state.scroll, 1);
        assert!(state.scroll_by(10));
        assert_eq!(state.scroll, 8 - VISIBLE_ENCHANT_ROWS);
        assert!(!state.scroll_by(1));
        assert!(state.scroll_by(-2));
        assert_eq!(state.scroll, 0);
    }

    #[test]
    fn panel_rect_fits_handheld_top_and_swapped_resolutions() {
        // Retroid Pocket Duo / AYN Thor top screen at 4x GUI scale (480x270).
        let top = panel_rect(480.0, 270.0);
        assert_eq!(top, [56.0, 23.0, 368.0, 224.0]);
        assert!(top[0] >= 8.0 && top[0] + top[2] <= 472.0);
        assert!(top[1] >= 7.0 && top[1] + top[3] <= 263.0);

        // Swapped RP Duo bottom screen at 4x GUI scale (320x240).
        let swapped = panel_rect(320.0, 240.0);
        assert!(swapped[0] >= 0.0 && swapped[0] + swapped[2] <= 320.0);
        assert!(swapped[1] >= 0.0 && swapped[1] + swapped[3] <= 240.0);
    }
}
