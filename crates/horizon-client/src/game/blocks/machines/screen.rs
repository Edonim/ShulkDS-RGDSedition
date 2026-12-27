use super::*;

impl Game<'_> {
    /// `HopperScreen.extractBackground` / `DispenserScreen.extractBackground` and their labels.
    pub(in crate::game) fn draw_machine_screen(
        &self,
        batch: &mut horizon_client::hud::HudBatch,
        ox: f32,
        oy: f32,
    ) -> bool {
        let Some(screen) = self.machine_screen() else {
            return false;
        };
        let atlas = &self.gui.atlas;
        let key_is_cart = self
            .container
            .is_some_and(|k| k.1 == crate::game::minecarts::CART_KEY_Y);
        let (texture, height, key, fallback) = match screen {
            Screen::Hopper if key_is_cart => (
                "gui/container/hopper",
                133.0,
                "entity.minecraft.hopper_minecart",
                "Minecart with Hopper",
            ),
            Screen::Hopper => (
                "gui/container/hopper",
                133.0,
                "container.hopper",
                "Item Hopper",
            ),
            Screen::Dispenser => (
                "gui/container/dispenser",
                166.0,
                "container.dispenser",
                "Dispenser",
            ),
            Screen::Dropper => (
                "gui/container/dispenser",
                166.0,
                "container.dropper",
                "Dropper",
            ),
        };
        if self.use_legacy_gui() {
            let y_diff = if screen == Screen::Hopper { -42.0 } else { 0.0 };
            self.legacy_panel(batch, ox, oy, 215.0, 207.0 + y_diff);
            if screen == Screen::Hopper {
                self.legacy_slot_grid_sz(batch, ox, oy, 55.0, 26.0, 5, 1, 21.0);
            } else {
                self.legacy_slot_grid_sz(batch, ox, oy, 76.0, 26.0, 3, 3, 21.0);
            }
            self.legacy_player_inv_21(batch, ox, oy, 14.0, 107.0 + y_diff, 177.0 + y_diff);
            let atlas = &self.gui.atlas;
            let grey = horizon_client::hud::rgba(64, 64, 64, 255);
            let title = &self.remote_menu_title().unwrap_or_else(|| {
                horizon_client::text::Text::literal(
                    self.container_title(self.translate_with_fallback(key, fallback)),
                )
                .resolve_legacy()
            });
            crate::game::screen_info::name_container(|| title.plain());
            let title_x = ((215.0 - atlas.font.width_text(title)) * 0.5).floor();
            batch.text_styled(atlas, title, ox + title_x, oy + 11.0, grey, false);
            let inventory = self.translate_with_fallback("container.inventory", "Inventory");
            batch.text(
                atlas,
                &inventory,
                ox + 14.0,
                oy + 94.0 + y_diff,
                grey,
                false,
            );
            return true;
        }
        batch.texture_blit_baked(
            atlas,
            texture,
            [ox, oy, 176.0, height],
            [0.0; 2],
            [256.0; 2],
        );
        self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
        let grey = horizon_client::hud::rgba(64, 64, 64, 255);
        let title = &self.remote_menu_title().unwrap_or_else(|| {
            horizon_client::text::Text::literal(
                self.container_title(self.translate_with_fallback(key, fallback)),
            )
            .resolve_legacy()
        });
        crate::game::screen_info::name_container(|| title.plain());
        let title_x = if screen == Screen::Hopper {
            8.0
        } else {
            (176.0 - atlas.font.width_text(title)) / 2.0
        };
        batch.text_styled(atlas, title, ox + title_x, oy + 6.0, grey, false);
        let inventory = self.translate_with_fallback("container.inventory", "Inventory");
        batch.text(atlas, &inventory, ox + 8.0, oy + height - 94.0, grey, false);
        true
    }
}
