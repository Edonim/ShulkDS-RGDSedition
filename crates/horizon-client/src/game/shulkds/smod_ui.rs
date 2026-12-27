//! ShulkDS `.smod` custom UI, HUD overlay, dual-screen bottom-tab, interactive modal
//! screen, and controller-binding engine.
//!
//! Scales cleanly across 4x/6x dual-screen handheld resolutions (Retroid Pocket Duo
//! 1920x1080 + 1280x960 and AYN Thor 1920x1080 + 1240x1080) and automatically adapts
//! to ShulkDS Dark Mode.

use super::{Game, Screen, smod_runtime, smod_runtime::OwnedSmodEvent};
use horizon_client::{hud::HudBatch, ui::nine_slice};
use horizon_client_input::gamepad::Button;
use horizon_smod_runtime::{
    BottomTabDef, HudAnchor, HudOverlayDef, HudWidget, ModScreenDef, UiWidget,
};

#[inline]
fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_le_bytes([r, g, b, a])
}

/// Convert a `0xRRGGBB` or `0xAARRGGBB` integer color to little-endian RGBA bytes.
#[inline]
fn rgb_or_argb_to_rgba(c: u32) -> u32 {
    let a = if c > 0x00FF_FFFF {
        ((c >> 24) & 0xFF) as u8
    } else {
        0xFF
    };
    let r = ((c >> 16) & 0xFF) as u8;
    let g = ((c >> 8) & 0xFF) as u8;
    let b = (c & 0xFF) as u8;
    rgba(r, g, b, a)
}

#[derive(Clone, Debug)]
struct HitBox {
    rect: [f32; 4],
    mod_id: String,
    action: String,
    value: Option<String>,
}

/// Per-frame hit-test caches for `.smod` modal screens and bottom-screen tabs.
#[derive(Default)]
pub(in crate::game) struct SmodUiState {
    modal_hits: Vec<HitBox>,
    modal_close_rect: Option<[f32; 4]>,
    bottom_hits: Vec<HitBox>,
}

struct SmodPalette {
    panel_bg: u32,
    panel_border: u32,
    inner_bg: u32,
    btn_bg: u32,
    btn_border: u32,
    btn_accent: u32,
    slot_bg: u32,
    bar_bg: u32,
    text_primary: u32,
    text_muted: u32,
    text_on_btn: u32,
    hud_border: u32,
    shadow: bool,
}

impl SmodPalette {
    fn for_dark(dark: bool) -> Self {
        if dark {
            Self {
                panel_bg: rgba(28, 31, 38, 245),
                panel_border: rgba(78, 86, 104, 255),
                inner_bg: rgba(20, 22, 28, 235),
                btn_bg: rgba(46, 52, 64, 255),
                btn_border: rgba(96, 108, 130, 255),
                btn_accent: rgba(62, 134, 214, 255),
                slot_bg: rgba(36, 40, 50, 255),
                bar_bg: rgba(16, 18, 24, 255),
                text_primary: rgba(235, 238, 246, 255),
                text_muted: rgba(164, 172, 188, 255),
                text_on_btn: rgba(255, 255, 255, 255),
                hud_border: rgba(72, 82, 104, 200),
                shadow: true,
            }
        } else {
            Self {
                panel_bg: rgba(198, 198, 198, 255),
                panel_border: rgba(20, 20, 20, 255),
                inner_bg: rgba(173, 173, 173, 255),
                btn_bg: rgba(122, 122, 122, 255),
                btn_border: rgba(58, 58, 58, 255),
                btn_accent: rgba(84, 134, 206, 255),
                slot_bg: rgba(139, 139, 139, 255),
                bar_bg: rgba(64, 64, 64, 255),
                text_primary: rgba(63, 63, 63, 255),
                text_muted: rgba(92, 92, 92, 255),
                text_on_btn: rgba(255, 255, 255, 255),
                hud_border: rgba(120, 128, 146, 175),
                shadow: false,
            }
        }
    }
}

fn hit_contains(r: [f32; 4], x: f32, y: f32) -> bool {
    x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3]
}

fn button_name(button: Button) -> Option<&'static str> {
    Some(match button {
        Button::South => "a",
        Button::East => "b",
        Button::West => "x",
        Button::North => "y",
        Button::LeftBumper => "lb",
        Button::RightBumper => "rb",
        Button::LeftTrigger => "lt",
        Button::RightTrigger => "rt",
        Button::DPadUp => "dpad_up",
        Button::DPadDown => "dpad_down",
        Button::DPadLeft => "dpad_left",
        Button::DPadRight => "dpad_right",
        Button::LeftStick => "l3",
        Button::RightStick => "r3",
        Button::Select => "select",
        Button::Start => "start",
    })
}

fn button_from_name(name: &str) -> Option<Button> {
    match name.trim().to_ascii_lowercase().as_str() {
        "a" | "south" | "cross" => Some(Button::South),
        "b" | "east" | "circle" => Some(Button::East),
        "x" | "west" | "square" => Some(Button::West),
        "y" | "north" | "triangle" => Some(Button::North),
        "lb" | "l1" | "left_bumper" => Some(Button::LeftBumper),
        "rb" | "r1" | "right_bumper" => Some(Button::RightBumper),
        "lt" | "l2" | "left_trigger" => Some(Button::LeftTrigger),
        "rt" | "r2" | "right_trigger" => Some(Button::RightTrigger),
        "dpad_up" | "up" => Some(Button::DPadUp),
        "dpad_down" | "down" => Some(Button::DPadDown),
        "dpad_left" | "left" => Some(Button::DPadLeft),
        "dpad_right" | "right" => Some(Button::DPadRight),
        "l3" | "left_thumb" | "left_stick" => Some(Button::LeftStick),
        "r3" | "right_thumb" | "right_stick" => Some(Button::RightStick),
        "select" | "back" | "minus" => Some(Button::Select),
        "start" | "plus" => Some(Button::Start),
        _ => None,
    }
}

impl Game<'_> {
    /// Draw an item sprite by ID (`"minecraft:compass"` or `"my_mod:staff"`), falling back
    /// cleanly to a crisp colored badge if the texture is not present in the GUI atlas.
    pub(in crate::game) fn draw_smod_item_icon(
        &self,
        batch: &mut HudBatch,
        item_id: &str,
        x: f32,
        y: f32,
        size: f32,
    ) {
        let stripped = item_id.strip_prefix("minecraft:").unwrap_or(item_id);
        let candidates: [String; 6] = if let Some((ns, path)) = item_id.split_once(':') {
            if ns == "minecraft" {
                [
                    format!("item/{path}"),
                    format!("item/{path}_16"),
                    format!("item/{path}_00"),
                    format!("block/{path}"),
                    path.to_owned(),
                    "item/compass_16".to_owned(),
                ]
            } else {
                [
                    format!("{ns}:item/{path}"),
                    format!("{ns}:block/{path}"),
                    format!("item/{path}"),
                    format!("item/{path}_16"),
                    format!("block/{path}"),
                    "item/compass_16".to_owned(),
                ]
            }
        } else {
            [
                format!("item/{stripped}"),
                format!("item/{stripped}_16"),
                format!("item/{stripped}_00"),
                format!("block/{stripped}"),
                stripped.to_owned(),
                "item/compass_16".to_owned(),
            ]
        };
        for key in &candidates {
            if self.gui.atlas.sprites.contains_key(key.as_str()) {
                batch.sprite_scaled(&self.gui.atlas, key, x, y, size, size, u32::MAX);
                return;
            }
        }
        batch.fill(
            &self.gui.atlas,
            x + 1.0,
            y + 1.0,
            size - 2.0,
            size - 2.0,
            rgba(96, 148, 224, 255),
        );
    }

    fn draw_smod_outline(&self, batch: &mut HudBatch, x: f32, y: f32, w: f32, h: f32, color: u32) {
        batch.fill(&self.gui.atlas, x, y, w, 1.0, color);
        batch.fill(&self.gui.atlas, x, y + h - 1.0, w, 1.0, color);
        batch.fill(&self.gui.atlas, x, y, 1.0, h, color);
        batch.fill(&self.gui.atlas, x + w - 1.0, y, 1.0, h, color);
    }

    /// Draw all `.smod` custom HUD overlays anchored to the top display.
    pub(in crate::game) fn draw_smod_hud_overlays(&self, batch: &mut HudBatch) {
        if self.title.is_some() {
            return;
        }
        let snap = smod_runtime::ui_snapshot();
        if snap.huds.is_empty() {
            return;
        }
        let pal = SmodPalette::for_dark(self.settings.extras.shulkds_dark_mode);
        let (tx, ty, tw, th) = self.shulkds_top_gui_rect(batch.scale);

        for overlay in &snap.huds {
            if !overlay.visible || (overlay.widgets.is_empty() && overlay.title.is_none()) {
                continue;
            }
            self.draw_single_smod_hud(batch, overlay, tx, ty, tw, th, &pal);
        }
    }

    fn draw_single_smod_hud(
        &self,
        batch: &mut HudBatch,
        overlay: &HudOverlayDef,
        tx: f32,
        ty: f32,
        tw: f32,
        th: f32,
        pal: &SmodPalette,
    ) {
        let pad = 4.0;
        let row_gap = 2.0;
        let mut content_w: f32 = 44.0;
        let mut content_h: f32 = 0.0;
        if let Some(title) = overlay.title.as_deref() {
            content_w = content_w.max(HudBatch::text_width(&self.gui.atlas, title));
            content_h += 10.0;
        }
        for (idx, w) in overlay.widgets.iter().enumerate() {
            if idx > 0 || overlay.title.is_some() {
                content_h += row_gap;
            }
            match w {
                HudWidget::Label { text, scale, .. } => {
                    let s = (*scale).clamp(0.6, 2.0);
                    content_w = content_w.max(HudBatch::text_width(&self.gui.atlas, text) * s);
                    content_h += (9.0 * s).ceil();
                }
                HudWidget::ProgressBar { label, .. } => {
                    let lw = if label.is_empty() {
                        0.0
                    } else {
                        HudBatch::text_width(&self.gui.atlas, label)
                    };
                    content_w = content_w.max(88.0_f32.max(lw));
                    content_h += if label.is_empty() { 7.0 } else { 15.0 };
                }
                HudWidget::ItemIcon { count, label, .. } => {
                    let cw = if let Some(lbl) = label {
                        HudBatch::text_width(&self.gui.atlas, lbl) + 4.0
                    } else if *count > 1 {
                        HudBatch::text_width(&self.gui.atlas, &format!("x{count}")) + 4.0
                    } else {
                        0.0
                    };
                    content_w = content_w.max(16.0 + cw);
                    content_h += 16.0;
                }
            }
        }
        let box_w = (content_w + pad * 2.0).min((tw - 12.0).max(52.0));
        let box_h = content_h + pad * 2.0;
        let margin = 6.0;
        let (bx, by) = match overlay.anchor {
            HudAnchor::TopLeft => (tx + margin + overlay.offset_x, ty + margin + overlay.offset_y),
            HudAnchor::TopRight => (
                tx + tw - margin - box_w + overlay.offset_x,
                ty + margin + overlay.offset_y,
            ),
            HudAnchor::BottomLeft => (
                tx + margin + overlay.offset_x,
                ty + th - margin - box_h + overlay.offset_y,
            ),
            HudAnchor::BottomRight => (
                tx + tw - margin - box_w + overlay.offset_x,
                ty + th - margin - box_h + overlay.offset_y,
            ),
            HudAnchor::TopCenter => (
                tx + (tw - box_w) * 0.5 + overlay.offset_x,
                ty + margin + overlay.offset_y,
            ),
        };

        if overlay.bg_alpha > 0 {
            let bg = if self.settings.extras.shulkds_dark_mode {
                rgba(16, 18, 24, overlay.bg_alpha)
            } else {
                rgba(24, 26, 32, overlay.bg_alpha)
            };
            batch.fill(&self.gui.atlas, bx, by, box_w, box_h, bg);
            self.draw_smod_outline(batch, bx, by, box_w, box_h, pal.hud_border);
        }

        let mut cy = by + pad;
        let cx = bx + pad;
        let inner_w = (box_w - pad * 2.0).max(20.0);
        if let Some(title) = overlay.title.as_deref() {
            batch.text(&self.gui.atlas, title, cx, cy, rgba(160, 212, 255, 255), true);
            cy += 10.0;
        }
        for (idx, w) in overlay.widgets.iter().enumerate() {
            if idx > 0 || overlay.title.is_some() {
                cy += row_gap;
            }
            match w {
                HudWidget::Label { text, color, scale } => {
                    let s = (*scale).clamp(0.6, 2.0);
                    let fg = color.map_or(rgba(255, 255, 255, 255), rgb_or_argb_to_rgba);
                    batch.text_scaled(&self.gui.atlas, text, cx, cy, s, fg, true);
                    cy += (9.0 * s).ceil();
                }
                HudWidget::ProgressBar { label, value, color } => {
                    if !label.is_empty() {
                        batch.text(&self.gui.atlas, label, cx, cy, rgba(235, 240, 250, 255), true);
                        cy += 9.0;
                    }
                    let bw = inner_w.clamp(32.0, 140.0);
                    let bh = 6.0;
                    let frac = value.clamp(0.0, 1.0);
                    let fill_col = rgb_or_argb_to_rgba(*color);
                    batch.fill(&self.gui.atlas, cx, cy, bw, bh, pal.bar_bg);
                    if frac > 0.0 {
                        batch.fill(
                            &self.gui.atlas,
                            cx + 1.0,
                            cy + 1.0,
                            (bw - 2.0) * frac,
                            bh - 2.0,
                            fill_col,
                        );
                    }
                    self.draw_smod_outline(batch, cx, cy, bw, bh, pal.hud_border);
                    cy += bh;
                }
                HudWidget::ItemIcon { item, count, label } => {
                    self.draw_smod_item_icon(batch, item, cx, cy, 16.0);
                    if let Some(lbl) = label {
                        batch.text(
                            &self.gui.atlas,
                            lbl,
                            cx + 18.0,
                            cy + 4.0,
                            rgba(255, 255, 255, 255),
                            true,
                        );
                    } else if *count > 1 {
                        batch.text(
                            &self.gui.atlas,
                            &format!("x{count}"),
                            cx + 18.0,
                            cy + 4.0,
                            rgba(255, 255, 255, 255),
                            true,
                        );
                    }
                    cy += 16.0;
                }
            }
        }
    }

    /// Render a vertical stack of interactive `.smod` [`UiWidget`]s into `(x, y, w, h)`
    /// and append clickable hit rects to `hits`.
    fn draw_smod_widgets(
        &self,
        batch: &mut HudBatch,
        mod_id: &str,
        widgets: &[UiWidget],
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        pal: &SmodPalette,
        hits: &mut Vec<HitBox>,
    ) {
        let mut cy = y;
        let max_y = y + h;
        let gap = 4.0;
        for widget in widgets {
            if cy >= max_y - 4.0 {
                break;
            }
            let used =
                self.draw_one_smod_widget(batch, mod_id, widget, x, cy, w, max_y - cy, pal, hits);
            cy += used + gap;
        }
    }

    fn draw_one_smod_widget(
        &self,
        batch: &mut HudBatch,
        mod_id: &str,
        widget: &UiWidget,
        x: f32,
        y: f32,
        w: f32,
        avail_h: f32,
        pal: &SmodPalette,
        hits: &mut Vec<HitBox>,
    ) -> f32 {
        match widget {
            UiWidget::Label {
                text,
                scale,
                color,
                centered,
            } => {
                let fg = color.map_or(pal.text_primary, rgb_or_argb_to_rgba);
                let tw = HudBatch::text_width(&self.gui.atlas, text).max(1.0);
                let base_scale = (*scale).clamp(0.65, 1.5);
                let fit_scale = if tw * base_scale > w {
                    (w / tw).clamp(0.65, base_scale)
                } else {
                    base_scale
                };
                let tx = if *centered {
                    x + (w - tw * fit_scale) * 0.5
                } else {
                    x
                };
                batch.text_scaled(&self.gui.atlas, text, tx, y + 1.0, fit_scale, fg, pal.shadow);
                (10.0 * fit_scale).ceil()
            }
            UiWidget::Button {
                id: _,
                label,
                action,
                accent,
                enabled,
            } => {
                let bh = 18.0_f32.min(avail_h.max(12.0));
                let bg = if !*enabled {
                    pal.inner_bg
                } else if let Some(acc) = accent {
                    rgb_or_argb_to_rgba(*acc)
                } else {
                    pal.btn_bg
                };
                let fg = if *enabled {
                    pal.text_on_btn
                } else {
                    pal.text_muted
                };
                batch.fill(&self.gui.atlas, x, y, w, bh, bg);
                self.draw_smod_outline(batch, x, y, w, bh, pal.btn_border);
                if *enabled {
                    batch.fill(
                        &self.gui.atlas,
                        x + 1.0,
                        y + 1.0,
                        (w - 2.0).max(0.0),
                        1.0,
                        rgba(255, 255, 255, 55),
                    );
                }
                let tw = HudBatch::text_width(&self.gui.atlas, label).max(1.0);
                let scale = ((w - 8.0).max(12.0) / tw).clamp(0.68, 1.0);
                let tx = x + (w - tw * scale) * 0.5;
                let ty = y + (bh - 7.0 * scale) * 0.5;
                batch.text_scaled(&self.gui.atlas, label, tx, ty, scale, fg, true);
                if *enabled {
                    hits.push(HitBox {
                        rect: [x, y, w, bh],
                        mod_id: mod_id.to_owned(),
                        action: action.clone(),
                        value: None,
                    });
                }
                bh
            }
            UiWidget::Toggle {
                id: _,
                label,
                action,
                value,
            } => {
                let bh = 18.0_f32.min(avail_h.max(12.0));
                let bg = if *value { pal.btn_accent } else { pal.btn_bg };
                batch.fill(&self.gui.atlas, x, y, w, bh, bg);
                self.draw_smod_outline(batch, x, y, w, bh, pal.btn_border);
                let state_str = if *value { "ON" } else { "OFF" };
                let full = format!("{label}: {state_str}");
                let tw = HudBatch::text_width(&self.gui.atlas, &full).max(1.0);
                let scale = ((w - 8.0).max(12.0) / tw).clamp(0.68, 1.0);
                let tx = x + (w - tw * scale) * 0.5;
                let ty = y + (bh - 7.0 * scale) * 0.5;
                batch.text_scaled(&self.gui.atlas, &full, tx, ty, scale, pal.text_on_btn, true);
                hits.push(HitBox {
                    rect: [x, y, w, bh],
                    mod_id: mod_id.to_owned(),
                    action: action.clone(),
                    value: Some(if *value { "false".into() } else { "true".into() }),
                });
                bh
            }
            UiWidget::ProgressBar {
                label,
                value,
                color,
            } => {
                let mut cy = y;
                if !label.is_empty() {
                    batch.text(&self.gui.atlas, label, x, cy, pal.text_primary, pal.shadow);
                    cy += 9.0;
                }
                let bh = 8.0;
                let frac = value.clamp(0.0, 1.0);
                let fill_col = rgb_or_argb_to_rgba(*color);
                batch.fill(&self.gui.atlas, x, cy, w, bh, pal.bar_bg);
                if frac > 0.0 {
                    batch.fill(
                        &self.gui.atlas,
                        x + 1.0,
                        cy + 1.0,
                        (w - 2.0) * frac,
                        bh - 2.0,
                        fill_col,
                    );
                }
                self.draw_smod_outline(batch, x, cy, w, bh, pal.btn_border);
                (cy - y) + bh
            }
            UiWidget::ItemSlot {
                id,
                item,
                count,
                label,
                action,
            } => {
                let slot_sz = 20.0_f32.min(avail_h.max(16.0));
                batch.fill(&self.gui.atlas, x, y, slot_sz, slot_sz, pal.slot_bg);
                self.draw_smod_outline(batch, x, y, slot_sz, slot_sz, pal.btn_border);
                if !item.is_empty() {
                    self.draw_smod_item_icon(batch, item, x + 2.0, y + 2.0, slot_sz - 4.0);
                    if *count > 1 {
                        let cstr = count.to_string();
                        let cw = HudBatch::text_width(&self.gui.atlas, &cstr);
                        batch.text(
                            &self.gui.atlas,
                            &cstr,
                            x + slot_sz - cw - 1.0,
                            y + slot_sz - 8.0,
                            rgba(255, 255, 255, 255),
                            true,
                        );
                    }
                }
                if let Some(lbl) = label {
                    let tx = x + slot_sz + 5.0;
                    let max_lw = (w - slot_sz - 6.0).max(16.0);
                    let lw = HudBatch::text_width(&self.gui.atlas, lbl).max(1.0);
                    let scale = (max_lw / lw).clamp(0.68, 1.0);
                    batch.text_scaled(
                        &self.gui.atlas,
                        lbl,
                        tx,
                        y + (slot_sz - 7.0 * scale) * 0.5,
                        scale,
                        pal.text_primary,
                        pal.shadow,
                    );
                }
                if let Some(act) = action {
                    hits.push(HitBox {
                        rect: [x, y, w, slot_sz],
                        mod_id: mod_id.to_owned(),
                        action: act.clone(),
                        value: Some(if item.is_empty() { id.clone() } else { item.clone() }),
                    });
                }
                slot_sz
            }
            UiWidget::Spacer { height } => (*height).clamp(0.0, 64.0),
            UiWidget::Row { widgets } => {
                if widgets.is_empty() {
                    return 0.0;
                }
                let col_gap = 4.0;
                let n = widgets.len() as f32;
                let col_w = ((w - (n - 1.0) * col_gap) / n).max(16.0);
                let mut max_h: f32 = 0.0;
                for (i, child) in widgets.iter().enumerate() {
                    let cx = x + i as f32 * (col_w + col_gap);
                    let ch = self.draw_one_smod_widget(
                        batch, mod_id, child, cx, y, col_w, avail_h, pal, hits,
                    );
                    max_h = max_h.max(ch);
                }
                max_h
            }
        }
    }

    /// Draw a `.smod`-registered bottom-screen dashboard tab inside the beveled panel.
    pub(in crate::game) fn draw_smod_bottom_tab(
        &mut self,
        batch: &mut HudBatch,
        tab: &BottomTabDef,
        ix: f32,
        iy: f32,
        iw: f32,
        ih: f32,
    ) {
        self.smod_ui.bottom_hits.clear();
        let pal = SmodPalette::for_dark(self.settings.extras.shulkds_dark_mode);
        let mut cy = iy + 2.0;

        batch.text(
            &self.gui.atlas,
            &tab.title,
            ix + 3.0,
            cy,
            pal.text_primary,
            pal.shadow,
        );
        cy += 11.0;
        batch.fill(
            &self.gui.atlas,
            ix + 2.0,
            cy,
            (iw - 4.0).max(0.0),
            1.0,
            pal.btn_border,
        );
        cy += 4.0;

        let mut hits = Vec::new();
        self.draw_smod_widgets(
            batch,
            &tab.mod_id,
            &tab.widgets,
            ix + 3.0,
            cy,
            (iw - 6.0).max(20.0),
            (iy + ih - cy - 3.0).max(16.0),
            &pal,
            &mut hits,
        );
        for hit in &hits {
            self.shulkds.dashboard.focus_rects.push(hit.rect);
            self.shulkds.dashboard.focus_slots.push(None);
            self.shulkds.dashboard.focus_buttons.push(true);
        }
        self.smod_ui.bottom_hits = hits;
    }

    /// Handle a touch/mouse tap inside an active `.smod` bottom-screen dashboard tab.
    pub(in crate::game) fn handle_smod_bottom_tab_tap(&mut self, lx: f32, ly: f32) -> bool {
        let matched = self
            .smod_ui
            .bottom_hits
            .iter()
            .find(|h| hit_contains(h.rect, lx, ly))
            .cloned();
        if let Some(hit) = matched {
            self.audio.play_button_click();
            self.smod_emit_client_event(OwnedSmodEvent::UiAction {
                mod_id: hit.mod_id,
                action: hit.action,
                value: hit.value,
            });
            return true;
        }
        false
    }

    /// Whether a `.smod` interactive modal screen is currently open on the top display.
    pub(in crate::game) fn smod_modal_open(&self) -> bool {
        self.title.is_none()
            && self.screen == Screen::Playing
            && smod_runtime::ui_snapshot().active_screen.is_some()
    }

    /// Draw the active `.smod` interactive modal screen on the top display (if open).
    pub(in crate::game) fn draw_smod_modal_screen(&mut self, batch: &mut HudBatch) {
        self.smod_ui.modal_hits.clear();
        self.smod_ui.modal_close_rect = None;
        if self.title.is_some() || self.screen != Screen::Playing {
            return;
        }
        let Some(screen) = smod_runtime::ui_snapshot().active_screen else {
            return;
        };
        let pal = SmodPalette::for_dark(self.settings.extras.shulkds_dark_mode);
        let (tx, ty, tw, th) = self.shulkds_top_gui_rect(batch.scale);

        batch.fill(&self.gui.atlas, tx, ty, tw, th, rgba(0, 0, 0, 130));

        let pw = screen.width.clamp(120.0, (tw - 20.0).max(120.0));
        let ph = screen.height.clamp(80.0, (th - 16.0).max(80.0));
        let px = (tx + (tw - pw) * 0.5).floor();
        let py = (ty + (th - ph) * 0.5).floor();

        if !self.settings.extras.shulkds_dark_mode
            && self.gui.atlas.sprites.contains_key("legacy/tiles/panel")
        {
            nine_slice(
                batch,
                &self.gui.atlas,
                "legacy/tiles/panel",
                px,
                py,
                pw,
                ph,
                u32::MAX,
            );
        } else {
            batch.fill(&self.gui.atlas, px, py, pw, ph, pal.panel_bg);
            self.draw_smod_outline(batch, px, py, pw, ph, pal.panel_border);
        }

        let close_sz = 14.0;
        let close_x = px + pw - close_sz - 6.0;
        let close_y = py + 5.0;
        batch.text(
            &self.gui.atlas,
            &screen.title,
            px + 8.0,
            py + 8.0,
            pal.text_primary,
            pal.shadow,
        );
        batch.fill(&self.gui.atlas, close_x, close_y, close_sz, close_sz, pal.btn_bg);
        self.draw_smod_outline(batch, close_x, close_y, close_sz, close_sz, pal.btn_border);
        let xw = HudBatch::text_width(&self.gui.atlas, "X");
        batch.text(
            &self.gui.atlas,
            "X",
            close_x + (close_sz - xw) * 0.5,
            close_y + 3.0,
            pal.text_on_btn,
            true,
        );
        self.smod_ui.modal_close_rect = Some([close_x, close_y, close_sz, close_sz]);

        let body_y = py + 23.0;
        batch.fill(
            &self.gui.atlas,
            px + 6.0,
            body_y - 2.0,
            pw - 12.0,
            1.0,
            pal.btn_border,
        );

        let mut hits = Vec::new();
        self.draw_smod_widgets(
            batch,
            &screen.mod_id,
            &screen.widgets,
            px + 8.0,
            body_y + 2.0,
            (pw - 16.0).max(20.0),
            (py + ph - body_y - 10.0).max(20.0),
            &pal,
            &mut hits,
        );
        self.smod_ui.modal_hits = hits;
    }

    /// Handle a primary click/tap on the top screen while a `.smod` modal screen is open.
    pub(in crate::game) fn handle_smod_modal_click(&mut self) -> bool {
        if !self.smod_modal_open() {
            return false;
        }
        let (mx, my) = (self.cursor.position.0 as f32, self.cursor.position.1 as f32);
        if let Some(close_r) = self.smod_ui.modal_close_rect
            && hit_contains(close_r, mx, my)
        {
            self.close_smod_modal_screen();
            return true;
        }
        let matched = self
            .smod_ui
            .modal_hits
            .iter()
            .find(|h| hit_contains(h.rect, mx, my))
            .cloned();
        if let Some(hit) = matched {
            self.audio.play_button_click();
            self.smod_emit_client_event(OwnedSmodEvent::UiAction {
                mod_id: hit.mod_id,
                action: hit.action,
                value: hit.value,
            });
            return true;
        }
        true
    }

    /// Close an open `.smod` modal screen and resume gameplay focus.
    pub(in crate::game) fn close_smod_modal_screen(&mut self) {
        smod_runtime::close_active_screen();
        self.audio.play_button_click();
        self.capture(true);
    }

    /// Check `.smod`-registered controller action bindings on a button press edge.
    pub(in crate::game) fn check_smod_controller_actions(
        &mut self,
        button: Button,
        down: bool,
    ) -> bool {
        if !down || self.screen != Screen::Playing || self.title.is_some() {
            return false;
        }
        let Some(pressed_name) = button_name(button) else {
            return false;
        };
        let actions = smod_runtime::ui_snapshot().controller_actions;
        if actions.is_empty() {
            return false;
        }
        for binding in actions {
            if button_from_name(&binding.button) != Some(button)
                && !binding.button.eq_ignore_ascii_case(pressed_name)
            {
                continue;
            }
            if let Some(chord_name) = binding.chord.as_deref() {
                let Some(chord_btn) = button_from_name(chord_name) else {
                    continue;
                };
                if !self.pad.edges.is_held(chord_btn) {
                    continue;
                }
            }
            self.smod_emit_client_event(OwnedSmodEvent::ControllerAction {
                mod_id: binding.mod_id,
                action: binding.action,
            });
            return true;
        }
        false
    }
}

#[allow(dead_code)]
fn _assert_screen_type(_: &ModScreenDef) {}
