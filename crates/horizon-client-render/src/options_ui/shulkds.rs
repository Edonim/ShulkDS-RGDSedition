//! ShulkDS dual-screen options adapter over `OptionsUi`, `settings_shell::Shell`,
//! `PackScreen`, and `ModsScreen`.
use super::{
    Act, Event, MOD_KEY, OptionsUi, Page, WKind, drag_slider, mod_mapping, pages, tooltip_text, tr,
};
use crate::{
    hud::HudAtlas,
    keybinds::KeyBinds,
    lang,
    settings::{Opt, Settings},
    settings_shell::{self as shell, Hosted, ShulkdsShellItem, ShulkdsShellValue},
};
use std::time::Instant;

/// Kind of control inside a ShulkDS dual-screen options row.
#[derive(Clone, Debug)]
pub enum ShulkdsOptKind {
    Header,
    Note,
    Action {
        act_idx: usize,
        value: Option<String>,
        has_submenu: bool,
    },
    Toggle {
        act_idx: usize,
        on: bool,
        value_text: String,
    },
    Slider {
        opt: Opt,
        pos: f32,
        value_text: String,
    },
    ShaderSlider {
        name: String,
        pos: f32,
        value_text: String,
    },
    GraphicsSlider {
        item: crate::graphics_ui::Item,
        pos: f32,
        value_text: String,
    },
    GraphicsToggle {
        item: crate::graphics_ui::Item,
        on: bool,
        value_text: String,
    },
    GraphicsAction {
        item: crate::graphics_ui::Item,
        value_text: String,
    },
    Language {
        code: String,
        selected: bool,
    },
    Pack {
        index: usize,
        selected: bool,
        can_toggle: bool,
        can_up: bool,
        can_down: bool,
    },
}

/// One row rendered in the ShulkDS bottom-screen options menu.
#[derive(Clone, Debug)]
pub struct ShulkdsOptRow {
    pub label: String,
    pub tooltip: String,
    pub active: bool,
    pub preview_key: &'static str,
    pub icon: Option<&'static str>,
    pub badge: Option<&'static str>,
    pub kind: ShulkdsOptKind,
}

impl ShulkdsOptRow {
    fn header(text: &str) -> Self {
        Self {
            label: text.to_owned(),
            tooltip: String::new(),
            active: false,
            preview_key: "",
            icon: None,
            badge: None,
            kind: ShulkdsOptKind::Header,
        }
    }
    fn note(text: &str) -> Self {
        Self {
            label: text.to_owned(),
            tooltip: String::new(),
            active: false,
            preview_key: "",
            icon: None,
            badge: None,
            kind: ShulkdsOptKind::Note,
        }
    }
}

/// Structured page snapshot exported by `OptionsUi` for ShulkDS dual-screen rendering.
#[derive(Clone, Debug)]
pub struct ShulkdsPageModel {
    pub page: Page,
    pub is_root: bool,
    pub title: String,
    pub description: String,
    pub breadcrumbs: Vec<String>,
    pub can_back: bool,
    pub rows: Vec<ShulkdsOptRow>,
    pub acts: Vec<Act>,
}

impl OptionsUi {
    /// Execute a single `Act` (shared by classic options clicks/keys and ShulkDS dual-screen UI).
    pub(super) fn run_act(
        &mut self,
        s: &mut Settings,
        act: Act,
        back: bool,
        framebuffer: [i32; 2],
        events: &mut Vec<Event>,
    ) {
        match act {
            Act::Push(p) => {
                if p == Page::ShaderPacks {
                    events.push(Event::ListShaderPacks);
                    s.shader_options = None;
                    events.push(Event::OpenShaderOptions);
                }
                if p == Page::Music {
                    events.push(Event::ListMusicTracks);
                }
                if p == Page::ModBrowser {
                    events.push(Event::BrowseMods);
                }
                self.push(p);
            }
            Act::Done => events.extend(self.back(s)),
            Act::Cycle(opt) => {
                events.extend(self.cycle_option(s, opt, back, framebuffer));
            }
            Act::Extra(item) => {
                if let Some(name) = item.key_name() {
                    self.selected_key = Some(name);
                } else {
                    item.cycle(&mut s.extras, back);
                    events.push(Event::Changed);
                }
            }
            Act::PlayMusicTrack(event, track) => {
                events.push(Event::PlayMusicTrack(event, track));
            }
            Act::MusicTrackOn(track, was_on) => {
                s.extras
                    .music_off
                    .retain(|off| off.as_str() != track.as_str());
                if was_on {
                    s.extras.music_off.push(track);
                }
                events.push(Event::Changed);
            }
            Act::Key(name) => self.selected_key = Some(name),
            Act::ResetKey(name) => {
                s.bind_key(name, KeyBinds::default_of(name));
                events.push(Event::Changed);
            }
            Act::ResetKeys => {
                s.reset_bindings();
                s.mods.keys.clear();
                events.push(Event::Changed);
            }
            Act::ModKey(i, k) => {
                self.selected_key = Some(MOD_KEY);
                self.selected_mod_key = Some((i, k));
                self.pending_mod_key = None;
            }
            Act::ResetModKey(i, k) => {
                if let Some((id, mapping)) = mod_mapping(s, i, k) {
                    s.mods.reset_binding(&id, &mapping);
                    events.push(Event::Changed);
                }
            }
            Act::NativeSetting(i, j) => {
                let setting = s
                    .mods
                    .installed
                    .get_mut(i)
                    .and_then(|m| m.native.as_mut())
                    .and_then(|page| page.settings.get_mut(j));
                if let Some(setting) = setting {
                    setting.value.click();
                    events.push(Event::NativeSetting(i, j));
                }
            }
            Act::ToggleMod(i) => {
                if s.mods.installed.get(i).is_some() {
                    s.mods.toggle(i);
                    events.push(Event::Changed);
                }
            }
            Act::ModSettings(i) => {
                self.push(Page::NativeMod(i));
                events.push(Event::NativeSettings(i));
            }
            Act::ModProject(i) => {
                if let Some(listing) = self.mod_browser.listings.get(i) {
                    self.mod_project = listing.id.clone();
                    self.push(Page::ModProject);
                }
            }
            Act::InstallMod => {
                self.mod_browser.message = None;
                events.push(Event::InstallMod(self.mod_project.clone()));
            }
            Act::OpenModPage => {
                if let Some(l) = self.mod_browser.listing(&self.mod_project) {
                    events.push(Event::OpenModPage(l.page.clone()));
                }
            }
            Act::OpenModFolder => events.push(Event::OpenModFolder),
            Act::OpenPackFolder => events.push(Event::OpenPackFolder),
            Act::PvpPreset => {
                crate::pvp::apply_preset(s);
                events.push(Event::Changed);
            }
            Act::HudEditor => events.push(Event::HudEditor),
            Act::AccessibilityHelp => events.push(Event::AccessibilityHelp),
            Act::Credits => events.push(Event::Credits),
            Act::CopyAgentDetails => events.push(Event::CopyAgentDetails),
            Act::CheckUpdates => events.push(Event::CheckUpdates),
            Act::OpenFriends => events.push(Event::OpenFriends),
            Act::ToggleRecording => events.push(Event::ToggleRecording),
            Act::ExportRepro => events.push(Event::ExportRepro),
            Act::ShellRow(row_idx) => {
                self.framebuffer = framebuffer;
                self.shell_framebuffers();
                if let Some(shell) = self.shell_mut() {
                    let outputs = shell.shulkds_activate_row(s, row_idx, back);
                    let ev = self.shell_events(s, outputs);
                    events.extend(ev);
                }
            }
            Act::None => {}
        }
    }

    /// True when the current page should render inside the ShulkDS bottom-screen split UI.
    pub fn shulkds_split_supported(&self) -> bool {
        self.resource_error.is_none()
            && !matches!(
                self.page(),
                Page::HdrCalibration | Page::SplitSetup | Page::SplitProfiles
            )
    }

    /// Current active graphics sub-page.
    pub fn graphics_page_active(&self) -> crate::graphics_ui::Page {
        self.graphics
            .active_page()
            .unwrap_or(crate::graphics_ui::Page::General)
    }

    /// Numeric identifier of the active Graphics sub-tab for bottom-screen redraw hashing.
    pub fn shulkds_graphics_page_id(&self) -> u8 {
        self.graphics_page_active() as u8
    }

    /// Breadcrumb trail from Options root down to the active page.
    pub fn shulkds_breadcrumbs(&self, s: &Settings) -> Vec<String> {
        let mut out = Vec::with_capacity(self.stack.len().max(1));
        let active_page = self.page();
        for &p in &self.stack {
            if p == active_page && Self::graphics_page(p).is_some() {
                out.push(self.graphics_page_active().name().to_owned());
            } else {
                out.push(Self::shulkds_page_title_for(s, p));
            }
        }
        if out.is_empty() {
            out.push(Self::shulkds_page_title_for(s, Page::Main));
        }
        out
    }

    pub fn shulkds_page_title_for(s: &Settings, page: Page) -> String {
        if let Page::NativeMod(i) = page
            && let Some(m) = s.mods.installed.get(i)
        {
            return m.title.clone();
        }
        if let Page::Added(i) = page
            && let Some(p) = super::pages::registered().get(i)
        {
            return tr(p.title()).plain();
        }
        let key = match page {
            Page::Graphics => return crate::graphics_ui::Page::General.name().to_owned(),
            Page::GraphicsAdvanced => return crate::graphics_ui::Page::Advanced.name().to_owned(),
            Page::GraphicsHdr => return crate::graphics_ui::Page::Hdr.name().to_owned(),
            other => Self::title(other),
        };
        tr(key).plain()
    }

    pub fn shulkds_page_title(&self, s: &Settings) -> String {
        if Self::graphics_page(self.page()).is_some() {
            return self.graphics_page_active().name().to_owned();
        }
        Self::shulkds_page_title_for(s, self.page())
    }

    pub fn shulkds_page_description(&mut self, s: &Settings) -> String {
        let page = self.page();
        if Self::graphics_page(page).is_some() {
            return self.graphics_page_active().about().to_owned();
        }
        if let Some(shell) = self.shell_mut()
            && let Some(about) = shell.shulkds_page_about(s)
            && !about.is_empty()
        {
            return about;
        }
        if let Some(k) = pages::horizon_page_tooltip(page) {
            return tr(k).plain();
        }
        let fallback = match page {
            Page::Main => {
                "Customize video, audio, controls, mods, and handheld dual-screen preferences."
            }
            Page::Video => "Tune render distance, FOV, clouds, brightness, and frame rate limits.",
            Page::Sound => {
                "Adjust master volume, music, sound effects, subtitles, and audio output."
            }
            Page::Controls => {
                "Configure movement feel, mouse, key binds, and controller options."
            }
            Page::KeyBinds => {
                "Rebind keyboard and keypad actions. Conflicts appear highlighted below."
            }
            Page::Mouse => "Adjust pointer sensitivity, raw input, and scroll behavior.",
            Page::Controller => {
                "Tune thumbstick curves, vibration, deadzones, and handheld controls."
            }
            Page::PadBinds => "Rebind gamepad buttons and triggers to in-game actions.",
            Page::Chat => "Control chat visibility, text scale, opacity, and link behavior.",
            Page::Accessibility => {
                "Readability, contrast, subtitles, narrator, and visual comfort options."
            }
            Page::Language => "Choose the display language for menus, items, and tooltips.",
            Page::Font => "Toggle Unicode font rendering and text style preferences.",
            Page::Packs => "Enable, disable, and reorder resource packs or data packs.",
            Page::ShaderPacks => {
                "Pick a shader pack, change its profile, or adjust render resolution."
            }
            Page::ShaderOptions => {
                "Fine-tune options exposed by the currently selected shader pack."
            }
            Page::Skin => "Preview your avatar, switch player model, and manage custom skins.",
            Page::Online => {
                "Manage server listing privacy, realms notifications, and friend options."
            }
            Page::Credits => "Credits, licenses, and attribution notices.",
            Page::Mods => "Enable, disable, and configure installed mods.",
            _ => "Adjust settings below. Changes preview and apply immediately where supported.",
        };
        if page == Page::Language && lang::has("options.language.tooltip") {
            return tr("options.language.tooltip").plain();
        }
        if page == Page::Accessibility && lang::has("options.accessibility.tooltip") {
            return tr("options.accessibility.tooltip").plain();
        }
        fallback.to_owned()
    }

    pub fn shulkds_waiting_for_bind(&self) -> Option<String> {
        if let Some(k) = self.selected_key {
            return Some(lang::get(k));
        }
        if let Some(a) = self.selected_pad_action {
            return Some(a.to_owned());
        }
        None
    }

    pub fn shulkds_cancel_bind(&mut self) {
        self.selected_key = None;
        self.selected_mod_key = None;
        self.selected_page_key = None;
        self.selected_pad_action = None;
    }

    pub fn shulkds_search_supported(&self) -> bool {
        self.shell().is_some()
            || matches!(
                self.page(),
                Page::Video | Page::Controls | Page::KeyBinds | Page::Language | Page::Packs
            )
    }

    pub fn shulkds_search_value(&self) -> &str {
        if let Some(shell) = self.shell() {
            return shell.shulkds_search_value();
        }
        match self.page() {
            Page::Language => &self.language_search.value,
            Page::Packs => self
                .pack_screen
                .as_ref()
                .map_or("", |p| p.search_field().value.as_str()),
            _ => &self.settings_search.value,
        }
    }

    pub fn shulkds_set_search_focused(&mut self, atlas: &HudAtlas, focused: bool) {
        if let Some(shell) = self.shell_mut() {
            shell.shulkds_set_search_focused(focused);
            return;
        }
        match self.page() {
            Page::Language => self.language_search.focused = focused,
            Page::Packs => {
                let p = self.packs(atlas, (420.0, 270.0));
                if focused {
                    let v = p.search_field().value.clone();
                    let len = v.chars().count();
                    let m = crate::screen_draw::Measure(&atlas.font);
                    p.set_search(&m, &v, len, len);
                }
            }
            _ => self.settings_search.focused = focused,
        }
    }

    pub fn shulkds_clear_search(&mut self, atlas: &HudAtlas) {
        if let Some(shell) = self.shell_mut() {
            shell.shulkds_clear_search();
            return;
        }
        match self.page() {
            Page::Language => {
                self.language_search.set_value("");
                self.language_search.focused = false;
            }
            Page::Packs => {
                let m = crate::screen_draw::Measure(&atlas.font);
                self.packs(atlas, (420.0, 270.0)).set_search(&m, "", 0, 0);
            }
            _ => {
                self.settings_search.set_value("");
                self.settings_search.focused = false;
            }
        }
    }

    pub fn shulkds_graphics_pages(&mut self, s: &Settings) -> Vec<(crate::graphics_ui::Page, bool)> {
        let active = self.graphics_page_active();
        crate::graphics_ui::Page::ALL
            .into_iter()
            .filter(|&p| self.graphics.has_page(s, p))
            .map(|p| (p, active == p))
            .collect()
    }

    pub fn shulkds_set_graphics_page(&mut self, page: crate::graphics_ui::Page) {
        self.graphics.set_page(page);
    }

    pub fn shulkds_open_root_page(
        &mut self,
        s: &mut Settings,
        page: Page,
        framebuffer: [i32; 2],
    ) -> Vec<Event> {
        let mut events = vec![Event::ButtonClick];
        self.framebuffer = framebuffer;
        self.stack.clear();
        self.stack.push(Page::Main);
        if page != Page::Main {
            if page == Page::ShaderPacks {
                events.push(Event::ListShaderPacks);
                s.shader_options = None;
                events.push(Event::OpenShaderOptions);
            }
            if page == Page::Music {
                events.push(Event::ListMusicTracks);
            }
            if page == Page::ModBrowser {
                events.push(Event::BrowseMods);
            }
            self.push(page);
        }
        events
    }

    pub fn shulkds_can_reset_keys(&self) -> bool {
        matches!(self.page(), Page::KeyBinds | Page::PadBinds)
    }

    pub fn shulkds_reset_all_keys(&mut self, s: &mut Settings) -> Vec<Event> {
        match self.page() {
            Page::KeyBinds => {
                s.reset_bindings();
                s.mods.keys.clear();
                vec![Event::ButtonClick, Event::Changed]
            }
            Page::PadBinds => {
                s.controller.reset_bindings();
                vec![Event::ButtonClick, Event::Changed]
            }
            _ => Vec::new(),
        }
    }

    pub fn shulkds_can_undo_graphics(&self) -> bool {
        self.shell().is_some_and(Hosted::shulkds_can_undo)
    }

    pub fn shulkds_undo_graphics(&mut self, s: &mut Settings) -> Vec<Event> {
        let Some(shell) = self.shell_mut() else {
            return Vec::new();
        };
        let outputs = shell.shulkds_undo(s);
        self.shell_events(s, outputs)
    }

    /// Build the structured dual-screen options model for the current page.
    pub fn shulkds_page_model(&mut self, s: &Settings, atlas: &HudAtlas) -> ShulkdsPageModel {
        let page = self.page();
        let mut rows = Vec::new();
        let mut acts = Vec::new();
        let title = self.shulkds_page_title(s);
        let description = self.shulkds_page_description(s);
        let breadcrumbs = self.shulkds_breadcrumbs(s);
        let can_back = self.stack.len() > 1;
        let is_root = page == Page::Main;

        // 1. Graphics pages (with sub-page tabs, cost badges, and live option previews)
        if Self::graphics_page(page).is_some() {
            self.graphics.screen.output = self.output;
            let out = self.output;
            let active_gp = self.graphics_page_active();
            let q = self.graphics.shulkds_search_value().trim().to_lowercase();
            for (gp, groups) in crate::graphics_ui::rows() {
                if q.is_empty() && gp != active_gp {
                    continue;
                }
                let mut page_added = false;
                for (group_name, settings) in groups {
                    let matched: Vec<_> = settings
                        .into_iter()
                        .filter(|st| {
                            if q.is_empty() {
                                return true;
                            }
                            let cap = st.item.shulkds_caption(s, &out).to_lowercase();
                            cap.contains(&q) || st.text.to_lowercase().contains(&q)
                        })
                        .collect();
                    if matched.is_empty() {
                        continue;
                    }
                    if !q.is_empty() && !page_added {
                        rows.push(ShulkdsOptRow::header(gp.name()));
                        page_added = true;
                    }
                    rows.push(ShulkdsOptRow::header(group_name));
                    for st in matched {
                        let blocked = st.item.shulkds_blocked(s, &out);
                        let active = st.item.shulkds_available() && blocked.is_none();
                        let full = st.item.label(s, &out).plain();
                        let (label, value) = split_option_label(&full);
                        let mut tip = st.text.to_owned();
                        if let Some(reason) = blocked {
                            tip = format!("{reason}\n\n{tip}");
                        }
                        let preview = preview_key_for_graphics(st.item);
                        let kind = if let Some(pos) = st.item.slider(s) {
                            ShulkdsOptKind::GraphicsSlider {
                                item: st.item,
                                pos,
                                value_text: value.unwrap_or_default(),
                            }
                        } else if let Some(on) = st.item.switch(s) {
                            ShulkdsOptKind::GraphicsToggle {
                                item: st.item,
                                on,
                                value_text: value
                                    .unwrap_or_else(|| if on { "ON" } else { "OFF" }.to_owned()),
                            }
                        } else {
                            ShulkdsOptKind::GraphicsAction {
                                item: st.item,
                                value_text: value.unwrap_or_default(),
                            }
                        };
                        rows.push(ShulkdsOptRow {
                            label,
                            tooltip: tip,
                            active,
                            preview_key: preview,
                            icon: None,
                            badge: cost_badge(st.cost),
                            kind,
                        });
                    }
                }
            }
            return ShulkdsPageModel {
                page,
                is_root: false,
                title,
                description,
                breadcrumbs,
                can_back,
                rows,
                acts,
            };
        }

        // 2. All other `settings_shell::Shell` pages (Extras, Controller, PadBinds, Shaders,
        // PackOptions, Radial, Added).
        if let Some(shell) = self.shell_mut() {
            let items = shell.shulkds_items(s);
            for item in items {
                match item {
                    ShulkdsShellItem::Header(h) => rows.push(ShulkdsOptRow::header(&h)),
                    ShulkdsShellItem::Note(n) => rows.push(ShulkdsOptRow::note(&n)),
                    ShulkdsShellItem::Row {
                        row_idx,
                        name,
                        value,
                        about,
                        live,
                        cost,
                        has_link,
                        conflict,
                    } => {
                        let preview = preview_key_for_shell_name(page, &name);
                        let badge = if conflict {
                            Some("Conflict")
                        } else {
                            cost.and_then(cost_badge)
                        };
                        let kind = match value {
                            ShulkdsShellValue::Switch(on) => {
                                let act_idx = acts.len();
                                acts.push(Act::ShellRow(row_idx));
                                ShulkdsOptKind::Toggle {
                                    act_idx,
                                    on,
                                    value_text: if on { "ON" } else { "OFF" }.to_owned(),
                                }
                            }
                            ShulkdsShellValue::Slider { position, text } => {
                                ShulkdsOptKind::ShaderSlider {
                                    name: format!("__shell:{row_idx}"),
                                    pos: position,
                                    value_text: text,
                                }
                            }
                            ShulkdsShellValue::Choice(text)
                            | ShulkdsShellValue::Binding(text)
                            | ShulkdsShellValue::Read(text) => {
                                let act_idx = acts.len();
                                acts.push(Act::ShellRow(row_idx));
                                ShulkdsOptKind::Action {
                                    act_idx,
                                    value: Some(text),
                                    has_submenu: has_link,
                                }
                            }
                            ShulkdsShellValue::Press => {
                                let act_idx = acts.len();
                                acts.push(Act::ShellRow(row_idx));
                                ShulkdsOptKind::Action {
                                    act_idx,
                                    value: None,
                                    has_submenu: has_link,
                                }
                            }
                        };
                        rows.push(ShulkdsOptRow {
                            label: name,
                            tooltip: about,
                            active: live,
                            preview_key: preview,
                            icon: None,
                            badge,
                            kind,
                        });
                    }
                }
            }
            return ShulkdsPageModel {
                page,
                is_root: false,
                title,
                description,
                breadcrumbs,
                can_back,
                rows,
                acts,
            };
        }

        // 3. Mods screen (Horizon 26.4.1 `ModsScreen`)
        if page == Page::Mods {
            rows.push(ShulkdsOptRow::header("Installed Mods"));
            if s.mods.installed.is_empty() {
                rows.push(ShulkdsOptRow::note("No mods installed in mods/."));
            } else {
                for (i, m) in s.mods.installed.iter().enumerate() {
                    let enabled = s.mods.is_on(i);
                    let act_idx = acts.len();
                    acts.push(Act::ToggleMod(i));
                    let version = s
                        .mods
                        .info
                        .get(&m.id)
                        .map(|info| info.version.as_str())
                        .filter(|v| !v.is_empty());
                    let id_line = match version {
                        Some(v) => format!("{} ({v})", m.id),
                        None => m.id.clone(),
                    };
                    let desc = if m.description.is_empty() {
                        id_line
                    } else {
                        format!("{}\n\n{id_line}", m.description)
                    };
                    rows.push(ShulkdsOptRow {
                        label: m.title.clone(),
                        tooltip: desc,
                        active: !self.in_world || m.native.is_some(),
                        preview_key: "",
                        icon: Some("item/command_block_minecart"),
                        badge: if enabled { Some("Active") } else { None },
                        kind: ShulkdsOptKind::Toggle {
                            act_idx,
                            on: enabled,
                            value_text: if enabled { "ON" } else { "OFF" }.to_owned(),
                        },
                    });
                    if let Some(native) = &m.native
                        && !native.settings.is_empty()
                    {
                        let settings_idx = acts.len();
                        acts.push(Act::ModSettings(i));
                        rows.push(ShulkdsOptRow {
                            label: format!("  {} Settings", m.title),
                            tooltip: format!("Configure settings for {}.", m.title),
                            active: true,
                            preview_key: "",
                            icon: Some("shulkds/icon_settings"),
                            badge: None,
                            kind: ShulkdsOptKind::Action {
                                act_idx: settings_idx,
                                value: None,
                                has_submenu: true,
                            },
                        });
                    }
                }
            }
            rows.push(ShulkdsOptRow::header("Manage"));
            let browse_idx = acts.len();
            acts.push(Act::Push(Page::ModBrowser));
            rows.push(ShulkdsOptRow {
                label: tr("horizon.mods.browse").plain(),
                tooltip: "Browse and install mods from the online registry.".to_owned(),
                active: true,
                preview_key: "",
                icon: Some("item/ender_eye"),
                badge: None,
                kind: ShulkdsOptKind::Action {
                    act_idx: browse_idx,
                    value: None,
                    has_submenu: true,
                },
            });
            let folder_idx = acts.len();
            acts.push(Act::OpenModFolder);
            rows.push(ShulkdsOptRow {
                label: tr("horizon.mods.open_folder").plain(),
                tooltip: "Open the local mods folder.".to_owned(),
                active: true,
                preview_key: "",
                icon: Some("item/chest_minecart"),
                badge: None,
                kind: ShulkdsOptKind::Action {
                    act_idx: folder_idx,
                    value: None,
                    has_submenu: false,
                },
            });
            return ShulkdsPageModel {
                page,
                is_root: false,
                title,
                description,
                breadcrumbs,
                can_back,
                rows,
                acts,
            };
        }

        // 4. Resource / Data Packs screen
        if page == Page::Packs {
            let p = self.packs(atlas, (420.0, 270.0));
            let q = p.search_field().value.trim().to_lowercase();
            let selected_list = p.model.selected.clone();
            let unselected_list = p.model.unselected.clone();
            let info_by_id = |id: &str| {
                p.packs
                    .iter()
                    .find(|i| i.id == id)
                    .map(|i| (i.title.plain(), i.description.plain(), i.compat))
            };
            rows.push(ShulkdsOptRow::header("Selected Packs"));
            for (idx, sel) in selected_list.iter().enumerate() {
                let (name, desc, compat) = info_by_id(sel.id.as_str()).unwrap_or_else(|| {
                    (
                        sel.id.clone(),
                        String::new(),
                        crate::pack_screen::Compat::Compatible,
                    )
                });
                if !q.is_empty()
                    && !name.to_lowercase().contains(&q)
                    && !desc.to_lowercase().contains(&q)
                {
                    continue;
                }
                let can_remove = p.model.can_unselect(true, idx);
                let can_up = p.model.can_move_up(true, idx);
                let can_down = p.model.can_move_down(true, idx);
                rows.push(ShulkdsOptRow {
                    label: name,
                    tooltip: desc,
                    active: true,
                    preview_key: "",
                    icon: Some("item/chest_minecart"),
                    badge: (compat != crate::pack_screen::Compat::Compatible).then_some("Outdated"),
                    kind: ShulkdsOptKind::Pack {
                        index: idx,
                        selected: true,
                        can_toggle: can_remove,
                        can_up,
                        can_down,
                    },
                });
            }
            rows.push(ShulkdsOptRow::header("Available Packs"));
            let mut any_avail = false;
            for (idx, avail) in unselected_list.iter().enumerate() {
                let (name, desc, compat) = info_by_id(avail.id.as_str()).unwrap_or_else(|| {
                    (
                        avail.id.clone(),
                        String::new(),
                        crate::pack_screen::Compat::Compatible,
                    )
                });
                if !q.is_empty()
                    && !name.to_lowercase().contains(&q)
                    && !desc.to_lowercase().contains(&q)
                {
                    continue;
                }
                any_avail = true;
                let can_add = p.model.can_select(false, idx);
                rows.push(ShulkdsOptRow {
                    label: name,
                    tooltip: desc,
                    active: can_add,
                    preview_key: "",
                    icon: Some("item/bundle"),
                    badge: (compat != crate::pack_screen::Compat::Compatible).then_some("Outdated"),
                    kind: ShulkdsOptKind::Pack {
                        index: idx,
                        selected: false,
                        can_toggle: can_add,
                        can_up: false,
                        can_down: false,
                    },
                });
            }
            if !any_avail {
                rows.push(ShulkdsOptRow::note(
                    "No extra packs found in resourcepacks/.",
                ));
            }
            return ShulkdsPageModel {
                page,
                is_root: false,
                title,
                description,
                breadcrumbs,
                can_back,
                rows,
                acts,
            };
        }

        // 5. Classic widget-based pages (Main, Horizon, Video, Sound, Controls, KeyBinds,
        // Mouse, Chat, Accessibility, Language, Font, Skin, Online, Credits, Agent, Music,
        // Pvp, ModBrowser, ModProject, NativeMod).
        let (widgets, _, _, _) = self.layout(s, 420.0, 270.0);
        let page_preview = preview_key_for_page(page);
        let mut last_key_name: Option<String> = None;
        for wd in widgets {
            match &wd.kind {
                WKind::Header { text } => {
                    let plain = text.plain().trim().to_owned();
                    if !plain.is_empty() && plain != title {
                        rows.push(ShulkdsOptRow::header(&plain));
                    }
                }
                WKind::Text {
                    text, centered, ..
                } => {
                    let plain = text.plain().trim().to_owned();
                    if plain.is_empty() || plain == title {
                        continue;
                    }
                    if matches!(page, Page::KeyBinds | Page::PadBinds) && !wd.list {
                        continue;
                    }
                    if wd.list && matches!(page, Page::KeyBinds | Page::PadBinds) && !*centered {
                        last_key_name = Some(plain);
                        continue;
                    }
                    let is_header =
                        wd.h <= 10.5 && wd.w >= 180.0 && plain.len() <= 32 && !plain.ends_with('.');
                    if is_header {
                        rows.push(ShulkdsOptRow::header(&plain));
                    } else {
                        rows.push(ShulkdsOptRow::note(&plain));
                    }
                }
                WKind::Slider { label, value, opt } => {
                    let full = label.plain();
                    let (cap, val) = split_option_label(&full);
                    let tip = tooltip_text(self, s, &wd).map_or_else(String::new, |t| t.plain());
                    rows.push(ShulkdsOptRow {
                        label: cap,
                        tooltip: tip,
                        active: true,
                        preview_key: preview_key_for_opt(*opt, page_preview),
                        icon: None,
                        badge: None,
                        kind: ShulkdsOptKind::Slider {
                            opt: *opt,
                            pos: self.slider_shown(*opt, *value),
                            value_text: val.unwrap_or_default(),
                        },
                    });
                }
                WKind::LanguageRow {
                    label,
                    selected,
                    code,
                } => {
                    rows.push(ShulkdsOptRow {
                        label: label.plain(),
                        tooltip: if *selected {
                            "Currently active language.".to_owned()
                        } else {
                            "Tap or press A to select this language.".to_owned()
                        },
                        active: true,
                        preview_key: "",
                        icon: None,
                        badge: selected.then_some("Active"),
                        kind: ShulkdsOptKind::Language {
                            code: code.clone(),
                            selected: *selected,
                        },
                    });
                }
                WKind::Button {
                    label, active, act, ..
                } => {
                    if matches!(act, Act::Done) && !wd.list {
                        continue;
                    }
                    if matches!(act, Act::ResetKeys) && !wd.list {
                        continue;
                    }
                    if matches!(act, Act::ResetKey(_) | Act::ResetModKey(..)) {
                        continue;
                    }
                    let tip = tooltip_text(self, s, &wd).map_or_else(String::new, |t| t.plain());
                    let full = label.plain();
                    let (mut cap, mut val) = split_option_label(&full);
                    let mut icon = None;
                    let preview = match act {
                        Act::Cycle(opt) => preview_key_for_opt(*opt, page_preview),
                        Act::Push(p) => preview_key_for_page(*p),
                        Act::Extra(item) => preview_key_for_extra(*item, page_preview),
                        Act::Key("key.togglePerspective") => "camera_perspective",
                        Act::Key(_) | Act::ModKey(..) => "",
                        _ => page_preview,
                    };
                    if let Act::Key(_) | Act::ModKey(..) = act
                        && let Some(kname) = last_key_name.take()
                    {
                        val = Some(cap);
                        cap = kname;
                    }
                    if matches!(act, Act::Extra(crate::extras::Item::ShulkdsHotbar)) {
                        val = Some(s.extras.shulkds_hotbar.compact_label().to_owned());
                    }
                    let has_submenu = matches!(
                        act,
                        Act::Push(_) | Act::ModSettings(_) | Act::ModProject(_)
                    );
                    if let Act::Push(p) = act {
                        icon = icon_for_page(*p);
                    }
                    let act_idx = acts.len();
                    acts.push(act.clone());
                    let kind = match val.as_deref() {
                        Some("ON" | "On") if !has_submenu => ShulkdsOptKind::Toggle {
                            act_idx,
                            on: true,
                            value_text: "ON".to_owned(),
                        },
                        Some("OFF" | "Off") if !has_submenu => ShulkdsOptKind::Toggle {
                            act_idx,
                            on: false,
                            value_text: "OFF".to_owned(),
                        },
                        _ => ShulkdsOptKind::Action {
                            act_idx,
                            value: val,
                            has_submenu,
                        },
                    };
                    let badge = match act {
                        Act::Key(name) if !s.keys.conflicts(name).is_empty() => Some("Conflict"),
                        _ => None,
                    };
                    rows.push(ShulkdsOptRow {
                        label: cap,
                        tooltip: tip,
                        active: *active,
                        preview_key: preview,
                        icon,
                        badge,
                        kind,
                    });
                }
            }
        }
        ShulkdsPageModel {
            page,
            is_root,
            title,
            description,
            breadcrumbs,
            can_back,
            rows,
            acts,
        }
    }

    pub fn shulkds_activate_act(
        &mut self,
        s: &mut Settings,
        _atlas: &HudAtlas,
        act: Act,
        right: bool,
        framebuffer: [i32; 2],
    ) -> Vec<Event> {
        let mut events = vec![Event::ButtonClick];
        self.run_act(s, act, right, framebuffer, &mut events);
        events
    }

    pub fn shulkds_activate_graphics(
        &mut self,
        s: &mut Settings,
        item: crate::graphics_ui::Item,
        right: bool,
        framebuffer: [i32; 2],
    ) -> Vec<Event> {
        self.graphics.screen.output = self.output;
        self.graphics.screen.framebuffer = framebuffer;
        let out = self.output;
        if item.shulkds_blocked(s, &out).is_some() {
            return Vec::new();
        }
        self.graphics.ensure_undo_snapshot(s);
        let outputs = if item.slider(s).is_some() {
            item.step_slider(s, !right, 100.0, &out);
            vec![
                shell::Output::Event(Event::SliderDrag),
                shell::Output::Event(Event::Changed),
            ]
        } else {
            let mut o = vec![shell::Output::Event(Event::ButtonClick)];
            o.extend(shell::Screen::press(&mut self.graphics.screen, s, item, right));
            o
        };
        self.graphics.record_outputs(&outputs);
        self.shell_events(s, outputs)
    }

    pub fn shulkds_set_opt_slider(&mut self, s: &mut Settings, opt: Opt, pos: f32) -> Vec<Event> {
        let v = pos.clamp(0.0, 1.0);
        let mut events = Vec::new();
        self.slider_value = Some((opt, v, Instant::now()));
        drag_slider(opt, s, v, &mut events);
        events
    }

    pub fn shulkds_set_graphics_slider(
        &mut self,
        s: &mut Settings,
        item: crate::graphics_ui::Item,
        pos: f32,
    ) -> Vec<Event> {
        self.graphics.screen.output = self.output;
        let out = self.output;
        if item.shulkds_blocked(s, &out).is_some() {
            return Vec::new();
        }
        self.graphics.ensure_undo_snapshot(s);
        item.set_slider(s, pos.clamp(0.0, 1.0), &out);
        let outputs = vec![
            shell::Output::Event(Event::SliderDrag),
            shell::Output::Event(Event::Changed),
        ];
        self.graphics.record_outputs(&outputs);
        self.shell_events(s, outputs)
    }

    pub fn shulkds_set_shader_slider(
        &mut self,
        s: &mut Settings,
        name: &str,
        pos: f32,
    ) -> Vec<Event> {
        if let Some(idx) = name.strip_prefix("__shell:").and_then(|n| n.parse::<usize>().ok()) {
            if let Some(shell) = self.shell_mut() {
                let outputs = shell.shulkds_slide_row(s, idx, pos.clamp(0.0, 1.0));
                return self.shell_events(s, outputs);
            }
            return Vec::new();
        }
        if let Some(options) = &mut s.shader_options {
            options.set_position(name, pos.clamp(0.0, 1.0));
        }
        Vec::new()
    }

    pub fn shulkds_pick_language(&mut self, s: &mut Settings, code: &str) -> Vec<Event> {
        self.language_choice = Some(code.to_owned());
        if s.language == code {
            return vec![Event::ButtonClick];
        }
        s.language = code.to_owned();
        vec![Event::ButtonClick, Event::Language(code.to_owned())]
    }

    pub fn shulkds_pack_toggle(
        &mut self,
        atlas: &HudAtlas,
        selected: bool,
        index: usize,
    ) -> Vec<Event> {
        let p = self.packs(atlas, (420.0, 270.0));
        if p.model.activate(selected, index, true) {
            p.changed = true;
            return vec![Event::ButtonClick];
        }
        Vec::new()
    }

    pub fn shulkds_pack_move(&mut self, atlas: &HudAtlas, index: usize, up: bool) -> Vec<Event> {
        let p = self.packs(atlas, (420.0, 270.0));
        if p.model.move_by(true, index, up) {
            p.changed = true;
            return vec![Event::ButtonClick];
        }
        Vec::new()
    }

    pub fn shulkds_pack_icon(&self, selected: bool, index: usize) -> Option<std::sync::Arc<[u8]>> {
        self.pack_screen.as_ref()?.icon_for(selected, index)
    }
}

fn split_option_label(full: &str) -> (String, Option<String>) {
    if let Some((k, v)) = full.split_once(": ") {
        (k.trim().to_owned(), Some(v.trim().to_owned()))
    } else {
        (full.trim().to_owned(), None)
    }
}

fn cost_badge(cost: crate::graphics_style::Cost) -> Option<&'static str> {
    use crate::graphics_style::Cost;
    match cost {
        Cost::High => Some("Heavy"),
        Cost::Medium => Some("Med"),
        _ => None,
    }
}

fn preview_key_for_page(page: Page) -> &'static str {
    match page {
        Page::Skin => "skin",
        _ => "",
    }
}

fn preview_key_for_opt(opt: Opt, fallback: &'static str) -> &'static str {
    match opt {
        Opt::RenderDistance => "render_distance",
        Opt::Fov => "fov",
        Opt::Preset => "preset",
        Opt::EntityDistance => "entity_distance",
        Opt::Clouds => "clouds",
        Opt::CloudRange => "cloud_range",
        Opt::WeatherRadius => "weather_radius",
        Opt::Gamma => "brightness",
        Opt::Vignette => "vignette",
        Opt::CutoutLeaves => "cutout_leaves",
        Opt::BetterGrass => "better_grass",
        Opt::SmoothLighting => "smooth_lighting",
        Opt::EntityShadows => "entity_shadows",
        Opt::BiomeBlend => "biome_blend",
        Opt::ImprovedTransparency => "improved_transparency",
        Opt::Mipmaps => "mipmaps",
        Opt::TextureFiltering => "texture_filtering",
        Opt::MaxAnisotropy => "max_anisotropy",
        Opt::Particles => "particles",
        Opt::AttackIndicator => "attack_indicator",
        Opt::GuiScale => "gui_scale",
        Opt::MenuBlur => "menu_blur",
        Opt::HighContrast => "high_contrast",
        Opt::HighContrastBlockOutlines => "high_contrast_outline",
        Opt::GlintStrength => "glint_strength",
        Opt::ForceUnicode => "force_unicode",
        Opt::TextBackgroundOpacity => "text_background_opacity",
        Opt::ChatScale => "chat_scale",
        Opt::HideSplashTexts => "hide_splash_texts",
        _ => {
            if fallback == "skin" {
                "skin"
            } else {
                ""
            }
        }
    }
}

fn preview_key_for_graphics(item: crate::graphics_ui::Item) -> &'static str {
    use crate::graphics_ui::{H, Item};
    match item {
        Item::Vanilla(opt) => preview_key_for_opt(opt, ""),
        Item::Horizon(h) => match h {
            H::Preset => "preset",
            H::LodDistance => "lod_distance",
            H::ResolutionScale => "resolution_scale",
            H::FsrUpscaling => "fsr_upscaling",
            H::Antialiasing => "antialiasing",
            H::Upscaling => "upscaling",
            H::UpscalingSharpness => "upscaling_sharpness",
            H::Overlay => "overlay",
            H::Sky => "sky",
            H::Fog => "fog",
            H::Weather => "weather",
            H::LeafCulling => "leaf_culling",
            H::DitherCutoutMips => "dither_cutout_mips",
            H::OpaqueIce => "opaque_ice",
            H::SimpleDistantChunks => "simple_distant_chunks",
            _ => "",
        },
        Item::Extra(e) => preview_key_for_extra(e, ""),
        Item::Benchmark(_) => "",
    }
}

fn preview_key_for_extra(item: crate::extras::Item, _fallback: &'static str) -> &'static str {
    use crate::extras::Item;
    use crate::pvp::Opt as Pvp;
    match item {
        Item::Fullbright => "fullbright",
        Item::DynamicLights => "dynamic_lights",
        Item::ShulkdsDarkMode => "dark_mode",
        Item::ShulkdsHotbar => "shulkds_hotbar",
        Item::ShulkdsClassicCrafting => "classic_crafting",
        Item::ShulkdsClassicInventory => "classic_inventory",
        Item::ShulkdsPanorama => "shulkds_panorama",
        Item::ShulkdsBackdrop => "shulkds_backdrop",
        Item::Pvp(pvp) => match pvp {
            Pvp::ClearWater => "clear_water",
            Pvp::ClearLava => "clear_lava",
            Pvp::ViewTime => "view_time",
            Pvp::ViewWeather => "view_weather",
            Pvp::Crosshair
            | Pvp::CrosshairShape
            | Pvp::CrosshairSize
            | Pvp::CrosshairGap
            | Pvp::CrosshairThickness
            | Pvp::CrosshairColour
            | Pvp::CrosshairOutline
            | Pvp::CrosshairDot
            | Pvp::CrosshairHover => "custom_crosshair",
            Pvp::HudArmour
            | Pvp::HudArmourCorner
            | Pvp::HudArmourPercent
            | Pvp::HudEffects
            | Pvp::HudEffectsCorner
            | Pvp::HudHeld
            | Pvp::HudHeldCorner
            | Pvp::HudPing
            | Pvp::HudPingCorner
            | Pvp::HudCoords
            | Pvp::HudCoordsCorner
            | Pvp::HudServer
            | Pvp::HudServerCorner
            | Pvp::HudCombo
            | Pvp::HudComboCorner
            | Pvp::HudFps
            | Pvp::HudFpsCorner
            | Pvp::HudCps
            | Pvp::HudCpsCorner
            | Pvp::HudKeys
            | Pvp::HudKeysCorner
            | Pvp::HudClock
            | Pvp::HudClockCorner
            | Pvp::HudReach
            | Pvp::HudReachCorner
            | Pvp::HudSpeed
            | Pvp::HudSpeedCorner
            | Pvp::HudBackground
            | Pvp::HudOpacity
            | Pvp::HudTextColour
            | Pvp::HudShadow => "pvp_hud",
            _ => "",
        },
        _ => "",
    }
}

fn preview_key_for_shell_name(page: Page, name: &str) -> &'static str {
    let low = name.to_ascii_lowercase();
    if page == Page::Extras {
        use crate::extras::Item;
        for (item, key) in [
            (Item::Fullbright, "fullbright"),
            (Item::DynamicLights, "dynamic_lights"),
            (Item::ShulkdsDarkMode, "dark_mode"),
            (Item::ShulkdsHotbar, "shulkds_hotbar"),
            (Item::ShulkdsClassicCrafting, "classic_crafting"),
            (Item::ShulkdsClassicInventory, "classic_inventory"),
            (Item::ShulkdsPanorama, "shulkds_panorama"),
            (Item::ShulkdsBackdrop, "shulkds_backdrop"),
        ] {
            if name == lang::get(item.caption_key()) {
                return key;
            }
        }
        if name == lang::get("horizon.extras.own_name_tag") || low.contains("name tag") {
            return "own_name_tag";
        }
        if low.contains("fullbright") {
            return "fullbright";
        }
        if low.contains("dynamic light") {
            return "dynamic_lights";
        }
        if low.contains("dark mode") {
            return "dark_mode";
        }
        if low.contains("hotbar position") || (low.contains("hotbar") && !low.contains("drag")) {
            return "shulkds_hotbar";
        }
        if low.contains("classic crafting") {
            return "classic_crafting";
        }
        if low.contains("classic inventory") {
            return "classic_inventory";
        }
        if low.contains("panorama") {
            return "shulkds_panorama";
        }
        if low.contains("backdrop") {
            return "shulkds_backdrop";
        }
    } else if page == Page::PadBinds
        && (name == lang::get("key.togglePerspective") || low.contains("perspective"))
    {
        return "camera_perspective";
    }
    ""
}

fn icon_for_page(page: Page) -> Option<&'static str> {
    Some(match page {
        Page::Video | Page::Graphics => "item/ender_eye",
        Page::GraphicsAdvanced | Page::GraphicsHdr => "item/amethyst_shard",
        Page::Sound | Page::Music => "item/music_disc_cat",
        Page::Controls | Page::KeyBinds => "item/compass_16",
        Page::Mouse => "item/feather",
        Page::Controller | Page::PadBinds | Page::ControllerRadial => "item/carrot_on_a_stick",
        Page::Skin => "item/armor_stand",
        Page::Language => "item/writable_book",
        Page::Font => "item/name_tag",
        Page::Chat => "item/paper",
        Page::Accessibility => "item/totem_of_undying",
        Page::Packs | Page::PackOptions => "item/chest_minecart",
        Page::Mods | Page::ModBrowser | Page::ModProject | Page::NativeMod(_) => {
            "item/command_block_minecart"
        }
        Page::ShaderPacks | Page::ShaderOptions => "item/glowstone_dust",
        Page::Horizon => "shulkds/icon_settings",
        Page::Extras | Page::Added(_) => "item/nether_star",
        Page::Pvp => "item/diamond_sword",
        Page::Online => "item/ender_pearl",
        Page::Credits => "item/enchanted_book",
        Page::Agent => "item/redstone",
        _ => return None,
    })
}
