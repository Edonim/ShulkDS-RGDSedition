//! Controlify-inspired in-game HUD overlays:
//! 1. 8-slice Radial Quick-Action Wheel (hold Select in-game), with Page 0 for
//!    built-in ShulkDS actions and Page 1 for `.smod`-registered radial entries
//!    (toggle pages with LB/RB).

use super::{Game, Screen, smod_runtime, smod_runtime::OwnedSmodEvent};
use horizon_client::{
    dual_screen::DashboardTab,
    gamepad::RadialMenu,
    hud::HudBatch,
};

#[inline]
fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    u32::from_le_bytes([r, g, b, a])
}

const RADIAL_LABELS: [&str; RadialMenu::SLICES] = [
    "Next Tab",
    "Camera",
    "Coords",
    "Sort Inv",
    "Auto Equip",
    "Drop Stack",
    "Focus",
    "Pause",
];

impl Game<'_> {
    /// Execute the action for a selected Controlify radial menu slice.
    pub(super) fn execute_radial_action(&mut self, slice: usize) {
        if self.pad.shulkds_radial.page > 0 {
            let entries = smod_runtime::ui_snapshot().radial_entries;
            if let Some(entry) = entries.get(slice) {
                self.smod_emit_client_event(OwnedSmodEvent::ControllerAction {
                    mod_id: entry.mod_id.clone(),
                    action: entry.action.clone(),
                });
                self.audio.play_button_click();
            }
            return;
        }
        match slice {
            0 => {
                // Cycle 3DS bottom-screen tabs (built-in + any `.smod` tabs)
                let all = DashboardTab::ALL;
                let mod_count = smod_runtime::ui_snapshot().bottom_tabs.len();
                let total = all.len() + mod_count;
                let cur = match self.shulkds.dashboard.active_mod_tab {
                    Some(mi) if mi < mod_count => all.len() + mi,
                    _ => all
                        .iter()
                        .position(|&t| t == self.shulkds.dashboard.active_tab)
                        .unwrap_or(0),
                };
                let next = (cur + 1) % total;
                self.return_shulkds_carried_to_inventory();
                if next < all.len() {
                    self.shulkds.dashboard.active_mod_tab = None;
                    self.shulkds.dashboard.active_tab = all[next];
                } else {
                    self.shulkds.dashboard.active_mod_tab = Some(next - all.len());
                }
            }
            1 => {
                // Toggle 1st / 3rd person perspective
                self.camera_type = self.camera_type.cycle();
            }
            2 => {
                // Toggle top-screen coordinates
                self.shulkds.dashboard.show_coords = !self.shulkds.dashboard.show_coords;
            }
            3 => {
                self.execute_quick_sort();
            }
            4 => {
                self.execute_auto_equip();
            }
            5 => {
                self.drop_held(true);
            }
            6 => {
                self.handle_shulkds_input_toggle();
            }
            7 => {
                self.pause_focus = None;
                self.screen = super::Screen::Paused;
                self.pause_menu = true;
                self.capture(false);
            }
            _ => {}
        }
        self.audio.play_button_click();
    }

    /// Render the 8-slice Controlify Radial Quick-Action Wheel on the top screen.
    pub(super) fn draw_controlify_radial_menu(&self, batch: &mut HudBatch) {
        if !self.pad.shulkds_radial.open || self.screen != Screen::Playing || self.title.is_some() {
            return;
        }
        let mod_entries = smod_runtime::ui_snapshot().radial_entries;
        let show_mod_page = self.pad.shulkds_radial.page > 0 && !mod_entries.is_empty();
        let (tx, ty, tw, th) = self.shulkds_top_gui_rect(batch.scale);
        let cx = tx + tw * 0.5;
        let cy = ty + th * 0.5;
        let radius = (th.min(tw) * 0.32).clamp(52.0, 90.0);

        // Backdrop ring
        let panel_w = radius * 2.3;
        let panel_h = radius * 2.3;
        batch.fill(
            &self.gui.atlas,
            cx - panel_w * 0.5,
            cy - panel_h * 0.5,
            panel_w,
            panel_h,
            rgba(12, 14, 18, 175),
        );

        let title = if show_mod_page {
            "Mod Wheel"
        } else {
            "Quick Wheel"
        };
        let tw_lbl = HudBatch::text_width(&self.gui.atlas, title);
        batch.text(
            &self.gui.atlas,
            title,
            cx - tw_lbl * 0.5,
            cy - 6.0,
            rgba(230, 230, 240, 255),
            true,
        );
        if !mod_entries.is_empty() {
            let hint = if show_mod_page {
                "LB/RB: System"
            } else {
                "LB/RB: Mods"
            };
            let hw = HudBatch::text_width(&self.gui.atlas, hint);
            batch.text_scaled(
                &self.gui.atlas,
                hint,
                cx - hw * 0.38,
                cy + 5.0,
                0.76,
                rgba(160, 196, 240, 255),
                true,
            );
        }

        let slice_arc = std::f32::consts::TAU / RadialMenu::SLICES as f32;
        for i in 0..RadialMenu::SLICES {
            let label: &str = if show_mod_page {
                match mod_entries.get(i) {
                    Some(e) => e.label.as_str(),
                    None => continue,
                }
            } else {
                RADIAL_LABELS[i]
            };
            let angle = (i as f32) * slice_arc;
            let sx = cx + angle.sin() * radius;
            let sy = cy - angle.cos() * radius;
            let selected = self.pad.shulkds_radial.selected == Some(i);

            let lw = HudBatch::text_width(&self.gui.atlas, label);
            let bw = (lw + 10.0).max(46.0);
            let bh = 16.0;
            let bx = sx - bw * 0.5;
            let by = sy - bh * 0.5;

            let (bg, border, fg) = if selected {
                (
                    rgba(56, 140, 210, 235),
                    rgba(255, 255, 255, 255),
                    rgba(255, 255, 255, 255),
                )
            } else {
                (
                    rgba(28, 30, 38, 220),
                    rgba(75, 80, 95, 220),
                    rgba(205, 210, 220, 255),
                )
            };

            batch.fill(&self.gui.atlas, bx, by, bw, bh, bg);
            batch.fill(&self.gui.atlas, bx, by, bw, 1.0, border);
            batch.fill(&self.gui.atlas, bx, by + bh - 1.0, bw, 1.0, border);
            batch.fill(&self.gui.atlas, bx, by, 1.0, bh, border);
            batch.fill(&self.gui.atlas, bx + bw - 1.0, by, 1.0, bh, border);
            batch.text(
                &self.gui.atlas,
                label,
                bx + (bw - lw) * 0.5,
                by + 4.0,
                fg,
                true,
            );
        }
    }
}
