use super::*;
use horizon_client::hud::HudAtlas;
use horizon_client::level_loading;
use mod_api::{LoadingOverlayPhase, LoadingOverlayStyle};

impl Game<'_> {
    /// A branded loading overlay is about to paint its background, bar and logo.
    pub(in crate::game) fn native_loading_overlay_style(
        phase: LoadingOverlayPhase,
        progress: f32,
        style: &mut LoadingOverlayStyle,
    ) {
        Self::fire_loading_overlay_style(phase, progress, style);
    }

    pub(in crate::game) fn native_loading_overlay_shulkds_style(
        phase: LoadingOverlayPhase,
        progress: f32,
    ) -> LoadingOverlayStyle {
        let mut style = level_loading::shulkds_style();
        Self::native_loading_overlay_style(phase, progress, &mut style);
        style
    }

    pub(in crate::game) fn draw_native_loading_overlay(
        batch: &mut HudBatch,
        atlas: &HudAtlas,
        line: &str,
        progress: f32,
        _dark: bool,
        phase: LoadingOverlayPhase,
    ) {
        let style = Self::native_loading_overlay_shulkds_style(phase, progress);
        level_loading::draw_shulkds_loading_overlay_with_style(
            batch,
            atlas,
            line,
            progress,
            &style,
            255,
            255,
            Some(255),
        );
    }
}
