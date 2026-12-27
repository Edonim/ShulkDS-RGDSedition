use super::*;

impl Game<'_> {
    /// Draws the open station or brewing stand screen; false when none is open.
    pub(in crate::game) fn draw_station(&mut self, batch: &mut HudBatch) -> bool {
        let cursor = self.cursor.pixel();
        if self
            .station
            .as_ref()
            .is_some_and(|s| s.kind == Kind::Merchant)
        {
            return self.draw_merchant(batch);
        }
        if self
            .station
            .as_ref()
            .is_some_and(|s| s.kind == Kind::Beacon)
        {
            self.draw_beacon(batch);
            return true;
        }
        if self.legacy_stonecutter_open() {
            return self.draw_legacy_stonecutter(batch);
        }
        let brewing = self.brewing_open();
        if self.station.is_none() && !brewing {
            return false;
        }
        // `SmithingScreen.containerTick`: the icons of the empty slots follow the template.
        // `CyclingSlotBackground.extractRenderState`'s `a` is the screen's
        // `getGameTimeDeltaTicks`, not the camera residual.
        let (now, delta_ticks) = (self.visual_ticks(), self.clock.game_time_delta_ticks());
        if let Some(s) = self.station.as_mut().filter(|s| s.kind == Kind::Smithing) {
            let template = s.inputs[0].as_ref().map(|t| t.item.clone());
            let (base, base_len, additions, additions_len) =
                smithing_slot_icons(template.as_deref());
            let lists: [&[&'static str]; 3] = [
                &EMPTY_TEMPLATE_ICONS,
                &base[..base_len],
                &additions[..additions_len],
            ];
            for (cycling, icons) in s.cycling.iter_mut().zip(lists) {
                cycling.advance(now, icons);
            }
        }
        let (ox, oy) = self.inventory_origin(batch);
        let local = (cursor.0 - ox, cursor.1 - oy);
        let mut tooltip: Option<Vec<(horizon_client::text::Text, u32)>> = None;
        let mut anvil_name = false;
        // Keep item tooltips as stacks until drawing: text alone loses the
        // bundle contents component (including in the player's inventory).
        let mut tooltip_stack: Option<ItemStack> = None;
        {
            self.render_transparent_background("station", batch);
        }
        let inventory_label = self.translate_with_fallback("container.inventory", "Inventory");
        if brewing {
            let Some(BlockEntity::Brewing(b)) = self.container_kind() else {
                return true;
            };
            let (fuel, total_fuel, brew, total_brew) =
                (b.fuel, b.total_fuel, b.brew_time, b.total_brew_time);
            let fuel_len = if total_fuel > 0 {
                ((18 * fuel + total_fuel - 1) / total_fuel).clamp(0, 18)
            } else {
                0
            };
            let default = self.translate_with_fallback("container.brewing", "Brewing Stand");
            let title = self.remote_menu_title().unwrap_or_else(|| {
                let named = self
                    .station
                    .as_ref()
                    .and_then(|s| self.block_name_plain((s.pos[0], s.pos[1], s.pos[2])));
                Text::literal(named.unwrap_or(default)).resolve_legacy()
            });
            crate::game::screen_info::name_container(|| title.plain());
            if self.use_legacy_gui() {
                self.legacy_panel(batch, ox, oy, 213.0, 225.0);
                self.legacy_slot_with(
                    batch,
                    "legacy/container/brewing_slots",
                    ox + 58.5,
                    oy + 22.4,
                    96.0,
                    96.0,
                );
                self.legacy_slot_box(batch, ox + 19.0, oy + 25.0, 27.0);
                self.legacy_player_inv_21(batch, ox, oy, 13.0, 126.0, 195.0);
                self.legacy_slot_with(
                    batch,
                    "legacy/container/brewing_coil_flame",
                    ox + 43.0,
                    oy + 42.0,
                    51.0,
                    33.0,
                );
                self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
                let atlas = &self.gui.atlas;
                let tw = atlas.font.width_text(&title);
                if fuel_len > 0
                    && let Some(mut r) = atlas
                        .sprites
                        .get("gui/sprites/container/brewing_stand/fuel_length")
                        .copied()
                {
                    let frac = fuel_len as f32 / 18.0;
                    r.u1 = r.u0 + (r.u1 - r.u0) * frac;
                    batch.rect_uv(ox + 65.5, oy + 66.0, 27.0 * frac, 6.0, r, u32::MAX);
                }
                if brew > 0 && total_brew > 0 {
                    let len = (28.0 * (1.0 - brew as f32 / total_brew as f32)) as i32;
                    if len > 0
                        && let Some(mut r) = atlas
                            .sprites
                            .get("gui/sprites/container/brewing_stand/brew_progress")
                            .copied()
                    {
                        let frac = (len as f32 / 28.0).clamp(0.0, 1.0);
                        r.v1 = r.v0 + (r.v1 - r.v0) * frac;
                        batch.rect_uv(ox + 121.5, oy + 22.4, 13.5, len as f32 * 1.5, r, u32::MAX);
                    }
                    let bubble = [29, 24, 20, 16, 11, 6, 0][(brew / 2 % 7) as usize] as f32;
                    if bubble > 0.0
                        && let Some(mut r) = atlas
                            .sprites
                            .get("gui/sprites/container/brewing_stand/bubbles")
                            .copied()
                    {
                        let top = (29.0 - bubble) / 29.0;
                        r.v0 += (r.v1 - r.v0) * top;
                        batch.rect_uv(
                            ox + 71.0,
                            oy + 21.0 + (29.0 - bubble) * 1.5,
                            18.0,
                            bubble * 1.5,
                            r,
                            u32::MAX,
                        );
                    }
                }
                batch.text_styled(
                    atlas,
                    &title,
                    ox + ((213.0 - tw) * 0.5).floor(),
                    oy + 11.0,
                    GREY,
                    false,
                );
                batch.text(atlas, &inventory_label, ox + 13.0, oy + 115.0, GREY, false);
                if self.slot_mut(304).is_none() {
                    self.legacy_slot_with(
                        batch,
                        "legacy/container/brewing_fuel_slot",
                        ox + 20.5,
                        oy + 26.5,
                        24.0,
                        24.0,
                    );
                }
            } else {
                let atlas = &self.gui.atlas;
                // `BrewingStandScreen.extractBackground`: the panel is not a GUI atlas sprite.
                batch.texture_blit_baked(
                    atlas,
                    "gui/container/brewing_stand",
                    [ox, oy, 176.0, 166.0],
                    [0.0; 2],
                    [256.0; 2],
                );
                self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
                if fuel_len > 0 {
                    Self::part(
                        batch,
                        atlas,
                        "gui/sprites/container/brewing_stand/fuel_length",
                        (0.0, 0.0),
                        (fuel_len as f32, 4.0),
                        (ox + 60.0, oy + 44.0),
                    );
                }
                if brew > 0 && total_brew > 0 {
                    let len = (28.0 * (1.0 - brew as f32 / total_brew as f32)) as i32;
                    if len > 0 {
                        Self::part(
                            batch,
                            atlas,
                            "gui/sprites/container/brewing_stand/brew_progress",
                            (0.0, 0.0),
                            (9.0, len as f32),
                            (ox + 97.0, oy + 16.0),
                        );
                    }
                    let bubble = [29, 24, 20, 16, 11, 6, 0][(brew / 2 % 7) as usize] as f32;
                    if bubble > 0.0 {
                        Self::part(
                            batch,
                            atlas,
                            "gui/sprites/container/brewing_stand/bubbles",
                            (0.0, 29.0 - bubble),
                            (12.0, bubble),
                            (ox + 63.0, oy + 14.0 + 29.0 - bubble),
                        );
                    }
                }
                let tw = atlas.font.width_text(&title);
                batch.text_styled(
                    atlas,
                    &title,
                    ox + (176.0 - tw) / 2.0,
                    oy + 6.0,
                    GREY,
                    false,
                );
                batch.text(atlas, &inventory_label, ox + 8.0, oy + 72.0, GREY, false);
                // Empty-slot icons.
                for (i, icon) in [
                    (300, "potion"),
                    (301, "potion"),
                    (302, "potion"),
                    (304, "brewing_fuel"),
                ] {
                    if self.slot_mut(i).is_none()
                        && let Some((sx, sy)) = self.slot_position_any(i)
                    {
                        batch.sprite(
                            &self.gui.atlas,
                            &format!("gui/sprites/container/slot/{icon}"),
                            ox + sx,
                            oy + sy,
                        );
                    }
                }
            }
        } else if let Some(kind) = self.station.as_ref().map(|s| s.kind) {
            // A server's menu has the title it was given.
            let title = self.remote_menu_title().unwrap_or_else(|| {
                Text::literal(self.translate_with_fallback(kind.title_key(), ""))
            });
            crate::game::screen_info::name_container(|| title.plain());
            if self.use_legacy_gui() {
                if kind == Kind::Anvil {
                    self.legacy_panel(batch, ox, oy, 207.0, 215.0);
                    self.legacy_player_inv_21(batch, ox, oy, 10.0, 116.0, 185.0);
                    self.legacy_slot_with(
                        batch,
                        "legacy/container/anvil_hammer",
                        ox + 13.5,
                        oy + 9.5,
                        37.5,
                        37.5,
                    );
                    self.legacy_slot_box(batch, ox + 15.0, oy + 56.0, 30.0);
                    self.legacy_slot_with(
                        batch,
                        "legacy/container/combiner_plus",
                        ox + 53.0,
                        oy + 60.0,
                        19.5,
                        19.5,
                    );
                    self.legacy_slot_box(batch, ox + 84.0, oy + 56.0, 30.0);
                    self.legacy_arrow(batch, ox + 122.0, oy + 59.0, 33.0, 22.5, None);
                    self.legacy_slot_box(batch, ox + 167.0, oy + 56.0, 30.0);
                    self.draw_screen_phase(
                        batch,
                        horizon_client::screen_draw::RenderPhase::Background,
                    );
                    let atlas = &self.gui.atlas;
                    batch.text_styled(atlas, &title, ox + 73.0, oy + 11.0, GREY, false);
                    batch.text(atlas, &inventory_label, ox + 10.0, oy + 105.0, GREY, false);
                } else if kind == Kind::Grindstone
                    || kind == Kind::Smithing
                    || kind == Kind::Cartography
                {
                    let ph = if kind == Kind::Cartography {
                        254.0
                    } else {
                        215.0
                    };
                    self.legacy_panel(batch, ox, oy, 207.0, ph);
                    if kind == Kind::Cartography {
                        self.legacy_player_inv_21(batch, ox, oy, 10.0, 156.0, 225.0);
                    } else {
                        self.legacy_player_inv_21(batch, ox, oy, 10.0, 116.0, 185.0);
                    }
                    match kind {
                        Kind::Grindstone => {
                            self.legacy_slot_box(batch, ox + 41.0, oy + 30.0, 30.0);
                            self.legacy_slot_box(batch, ox + 41.0, oy + 65.0, 30.0);
                            self.legacy_arrow(batch, ox + 85.0, oy + 50.0, 33.0, 24.0, None);
                            self.legacy_slot_box(batch, ox + 138.0, oy + 46.0, 30.0);
                        }
                        Kind::Smithing => {
                            self.legacy_slot_with(
                                batch,
                                "legacy/container/smithing_hammer",
                                ox + 13.5,
                                oy + 9.5,
                                37.5,
                                37.5,
                            );
                            self.legacy_slot_box(batch, ox + 10.0, oy + 60.0, 21.0);
                            self.legacy_slot_box(batch, ox + 31.0, oy + 60.0, 21.0);
                            self.legacy_slot_box(batch, ox + 52.0, oy + 60.0, 21.0);
                            self.legacy_arrow(batch, ox + 82.0, oy + 59.0, 33.0, 22.5, None);
                            self.legacy_slot_box(batch, ox + 127.0, oy + 56.0, 30.0);
                        }
                        Kind::Cartography => {
                            self.legacy_recess(batch, ox + 10.0, oy + 38.0, 120.0, 18.0);
                            self.legacy_slot_box(batch, ox + 10.0, oy + 62.0, 23.0);
                            self.legacy_slot_with(
                                batch,
                                "legacy/container/combiner_plus",
                                ox + 14.0,
                                oy + 88.0,
                                13.0,
                                13.0,
                            );
                            self.legacy_slot_box(batch, ox + 10.0, oy + 105.0, 23.0);
                            self.legacy_arrow(batch, ox + 36.0, oy + 87.0, 22.0, 15.0, None);
                            self.legacy_arrow(batch, ox + 139.0, oy + 87.0, 22.0, 15.0, None);
                            self.legacy_slot_box(batch, ox + 166.0, oy + 82.0, 27.0);
                        }
                        _ => {}
                    }
                    self.draw_screen_phase(
                        batch,
                        horizon_client::screen_draw::RenderPhase::Background,
                    );
                    let atlas = &self.gui.atlas;
                    let (tx, ty) = match kind {
                        Kind::Grindstone => (10.0, 11.0),
                        Kind::Smithing => (56.0, 25.0),
                        Kind::Cartography => (
                            ((207.0 - atlas.font.width_text(&title)) * 0.5).floor(),
                            10.0,
                        ),
                        _ => (10.0, 11.0),
                    };
                    batch.text_styled(atlas, &title, ox + tx, oy + ty, GREY, false);
                    if kind == Kind::Cartography {
                        let map_name =
                            self.translate_with_fallback("legacy.container.mapName", "Map Name");
                        batch.text(atlas, &map_name, ox + 10.0, oy + 27.0, GREY, false);
                        batch.text(atlas, &inventory_label, ox + 10.0, oy + 144.0, GREY, false);
                    } else {
                        batch.text(atlas, &inventory_label, ox + 10.0, oy + 105.0, GREY, false);
                    }
                } else {
                    self.legacy_panel(batch, ox, oy, 215.0, 217.0);
                    self.legacy_player_inv_21(batch, ox, oy, 14.0, 115.0, 185.0);
                    match kind {
                        Kind::Enchanting => {
                            self.legacy_slot_box(batch, ox + 19.0, oy + 66.0, 21.0);
                            self.legacy_slot_box(batch, ox + 50.0, oy + 66.0, 21.0);
                            self.legacy_recess(batch, ox + 79.0, oy + 22.0, 123.0, 66.0);
                        }
                        Kind::Loom => {
                            self.legacy_slot_box(batch, ox + 19.0, oy + 41.0, 23.0);
                            self.legacy_slot_box(batch, ox + 45.0, oy + 41.0, 23.0);
                            self.legacy_slot_box(batch, ox + 32.0, oy + 66.0, 23.0);
                            self.legacy_recess(batch, ox + 72.0, oy + 18.0, 75.0, 75.0);
                            self.legacy_recess(batch, ox + 164.5, oy + 7.0, 32.0, 64.0);
                            self.legacy_slot_box(batch, ox + 166.0, oy + 75.0, 32.0);
                        }
                        Kind::Stonecutter
                        | Kind::Anvil
                        | Kind::Beacon
                        | Kind::Merchant
                        | Kind::Grindstone
                        | Kind::Smithing
                        | Kind::Cartography => {}
                    }
                    self.draw_screen_phase(
                        batch,
                        horizon_client::screen_draw::RenderPhase::Background,
                    );
                    let atlas = &self.gui.atlas;
                    batch.text_styled(atlas, &title, ox + 14.0, oy + 10.0, GREY, false);
                    batch.text(atlas, &inventory_label, ox + 14.0, oy + 104.0, GREY, false);
                }
            } else {
                let atlas = &self.gui.atlas;
                batch.texture_blit_baked(
                    atlas,
                    kind.texture(),
                    [ox, oy, 176.0, 166.0],
                    [0.0; 2],
                    [256.0; 2],
                );
                self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Background);
                let (tx, ty) = kind.title_pos();
                batch.text_styled(atlas, &title, ox + tx, oy + ty, GREY, false);
                batch.text(atlas, &inventory_label, ox + 8.0, oy + 72.0, GREY, false);
            }
            if kind == Kind::Cartography {
                self.draw_cartography(batch, ox, oy);
            }
            if kind == Kind::Loom {
                tooltip = self.draw_loom(batch, ox, oy, local);
            }
            let atlas = &self.gui.atlas;
            let s = self.station.as_ref().expect("open station");
            let has_input = s.inputs.iter().any(Option::is_some);
            match kind {
                Kind::Enchanting => {
                    let use_legacy = self.use_legacy_gui();
                    let (open, flip) = s.book.at(self.clock.camera_fraction() as f32);
                    if use_legacy {
                        let start = batch.vertices.len();
                        horizon_client::item_render::gui::draw_enchanting_book(
                            &self.pack.item_renderer,
                            &atlas.sprites,
                            batch,
                            ox + 14.0,
                            oy + 21.0,
                            open,
                            flip,
                        );
                        batch.scale_since(start, ox + 14.0, oy + 21.0, 1.25, 1.25);
                        if s.inputs[0].is_none() {
                            batch.sprite_scaled(
                                atlas,
                                "legacy/container/enchanting_slot",
                                ox + 21.5,
                                oy + 68.5,
                                16.0,
                                16.0,
                                u32::MAX,
                            );
                        }
                        if s.inputs[1].is_none() {
                            batch.sprite(
                                atlas,
                                "gui/sprites/container/slot/lapis_lazuli",
                                ox + 52.5,
                                oy + 68.5,
                            );
                        }
                    } else {
                        horizon_client::item_render::gui::draw_enchanting_book(
                            &self.pack.item_renderer,
                            &atlas.sprites,
                            batch,
                            ox + 14.0,
                            oy + 14.0,
                            open,
                            flip,
                        );
                        if s.inputs[1].is_none()
                            && let Some((sx, sy)) = self.slot_position_any(INPUT + 1)
                        {
                            batch.sprite(
                                atlas,
                                "gui/sprites/container/slot/lapis_lazuli",
                                ox + sx,
                                oy + sy,
                            );
                        }
                    }
                    let mut names = LegacyRandom::new(i64::from(self.level.xp_seed));
                    let gold = s.inputs[1].as_ref().map_or(0, |l| l.count as i32);
                    let level = self.experience.level;
                    let offers = s.offers.clone();
                    for i in 0..3 {
                        let (bx, by, bw, bh) = self.enchant_button_rect(i);
                        let cost = offers.costs[i];
                        if cost == 0 {
                            let empty_sp = if use_legacy {
                                "legacy/container/enchantment_button_empty"
                            } else {
                                "gui/sprites/container/enchanting_table/enchantment_slot_disabled"
                            };
                            batch.sprite_scaled(atlas, empty_sp, ox + bx, oy + by, bw, bh, u32::MAX);
                            continue;
                        }
                        let cost_text = cost.to_string();
                        let text_width = 86.0 - HudBatch::text_width(atlas, &cost_text);
                        let count = names.next_int_bound(2).unwrap_or(0) + 3;
                        let words: Vec<&str> = (0..count)
                            .map(|_| {
                                WORDS
                                    [names.next_int_bound(WORDS.len() as i32).unwrap_or(0) as usize]
                            })
                            .collect();
                        let message = words.join(" ");
                        let disabled = (gold < i as i32 + 1 || level < cost) && !self.creative;
                        let (sga_x, sga_y, cost_x, cost_y) = if use_legacy {
                            (
                                ox + bx + 24.0,
                                oy + by + 3.0,
                                ox + bx + 117.0 - HudBatch::text_width(atlas, &cost_text),
                                oy + by + 12.0,
                            )
                        } else {
                            (
                                ox + bx + 20.0,
                                oy + by + 2.0,
                                ox + bx + 20.0 + 86.0 - HudBatch::text_width(atlas, &cost_text),
                                oy + by + 9.0,
                            )
                        };
                        let col: i32 = if disabled {
                            let sp = if use_legacy {
                                "legacy/container/enchantment_button_empty"
                            } else {
                                "gui/sprites/container/enchanting_table/enchantment_slot_disabled"
                            };
                            batch.sprite_scaled(atlas, sp, ox + bx, oy + by, bw, bh, u32::MAX);
                            let orb = format!(
                                "gui/sprites/container/enchanting_table/level_{}_disabled",
                                i + 1
                            );
                            if use_legacy {
                                batch.sprite_scaled(
                                    atlas,
                                    &orb,
                                    ox + bx - 1.0,
                                    oy + by - 1.0,
                                    24.0,
                                    24.0,
                                    u32::MAX,
                                );
                            } else {
                                batch.sprite(atlas, &orb, ox + bx + 1.0, oy + by + 1.0);
                            }
                            let c = ((-9937334i32) & 16711422) >> 1;
                            let msg_color = argb(c | 0xFF00_0000u32 as i32);
                            self.galactic_deferred(
                                batch, &message, sga_x, sga_y, text_width, msg_color,
                            );
                            -12550384
                        } else {
                            let hover = inside(local, bx, by, bw, bh);
                            let sp = if use_legacy {
                                if hover {
                                    "legacy/container/enchantment_button_selected"
                                } else {
                                    "legacy/container/enchantment_button_active"
                                }
                            } else if hover {
                                "gui/sprites/container/enchanting_table/enchantment_slot_highlighted"
                            } else {
                                "gui/sprites/container/enchanting_table/enchantment_slot"
                            };
                            batch.sprite_scaled(atlas, sp, ox + bx, oy + by, bw, bh, u32::MAX);
                            let orb =
                                format!("gui/sprites/container/enchanting_table/level_{}", i + 1);
                            if use_legacy {
                                batch.sprite_scaled(
                                    atlas,
                                    &orb,
                                    ox + bx - 1.0,
                                    oy + by - 1.0,
                                    24.0,
                                    24.0,
                                    u32::MAX,
                                );
                            } else {
                                batch.sprite(atlas, &orb, ox + bx + 1.0, oy + by + 1.0);
                            }
                            let msg_color = if hover { -128 } else { -9937334 };
                            self.galactic_deferred(
                                batch,
                                &message,
                                sga_x,
                                sga_y,
                                text_width,
                                argb(msg_color),
                            );
                            -8323296
                        };
                        let atlas = &self.gui.atlas;
                        batch.text(atlas, &cost_text, cost_x, cost_y, argb(col), true);
                        // Tooltip with the clue (EnchantmentScreen.extractRenderState).
                        if inside(local, bx, by, bw, if use_legacy { bh } else { 17.0 })
                            && let Some((id, l)) = &offers.clues[i]
                        {
                            let e = self.active_enchantment_definitions();
                            let (name, _) = if e.get(id).is_some() {
                                e.full_name(id, *l)
                            } else {
                                self.synced_enchantment_full_name(id, *l)
                                    .unwrap_or_else(|| e.full_name(id, *l))
                            };
                            let clue = self
                                .translate_with_fallback("container.enchant.clue", "%s . . . ?")
                                .replace("%s", &name);
                            let mut lines =
                                vec![(horizon_client::text::Text::literal(clue), u32::MAX)];
                            if !self.creative {
                                lines.push((horizon_client::text::Text::literal(""), u32::MAX));
                                if level < cost {
                                    lines.push((
                                        horizon_client::text::Text::literal(
                                            self.translate_with_fallback(
                                                "container.enchant.level.requirement",
                                                "Level Requirement: %s",
                                            )
                                            .replace("%s", &cost.to_string()),
                                        ),
                                        rgba(255, 85, 85, 255),
                                    ));
                                } else {
                                    let n = i + 1;
                                    let lapis = if n == 1 {
                                        self.translate_with_fallback(
                                            "container.enchant.lapis.one",
                                            "1 Lapis Lazuli",
                                        )
                                    } else {
                                        self.translate_with_fallback(
                                            "container.enchant.lapis.many",
                                            "%s Lapis Lazuli",
                                        )
                                        .replace("%s", &n.to_string())
                                    };
                                    lines.push((
                                        horizon_client::text::Text::literal(lapis),
                                        if gold >= n as i32 {
                                            rgba(170, 170, 170, 255)
                                        } else {
                                            rgba(255, 85, 85, 255)
                                        },
                                    ));
                                    let levels = if n == 1 {
                                        self.translate_with_fallback(
                                            "container.enchant.level.one",
                                            "1 Enchantment Level",
                                        )
                                    } else {
                                        self.translate_with_fallback(
                                            "container.enchant.level.many",
                                            "%s Enchantment Levels",
                                        )
                                        .replace("%s", &n.to_string())
                                    };
                                    lines.push((
                                        horizon_client::text::Text::literal(levels),
                                        rgba(170, 170, 170, 255),
                                    ));
                                }
                            }
                            tooltip = Some(lines);
                        }
                    }
                }
                Kind::Anvil => {
                    let use_legacy = self.use_legacy_gui();
                    let field = if s.inputs[0].is_some() {
                        "text_field"
                    } else {
                        "text_field_disabled"
                    };
                    let (fx, fy, fw, fh) = if use_legacy {
                        (72.0, 26.0, 120.0, 18.0)
                    } else {
                        (59.0, 20.0, 110.0, 16.0)
                    };
                    batch.sprite_scaled(
                        atlas,
                        &format!("gui/sprites/container/anvil/{field}"),
                        ox + fx,
                        oy + fy,
                        fw,
                        fh,
                        u32::MAX,
                    );
                    if has_input && s.result.is_none() {
                        if use_legacy {
                            batch.sprite_scaled(
                                atlas,
                                "legacy/container/error_cross",
                                ox + 128.0,
                                oy + 59.0,
                                22.5,
                                22.5,
                                u32::MAX,
                            );
                        } else {
                            batch.sprite(
                                atlas,
                                "gui/sprites/container/anvil/error",
                                ox + 99.0,
                                oy + 45.0,
                            );
                        }
                    }
                    if s.inputs[0].is_some() {
                        // Drawn once this borrow of the station ends.
                        anvil_name = true;
                    }
                    let cost = s.anvil.cost;
                    if cost > 0 {
                        let mut color = argb(-8323296);
                        let line = if cost >= 40 && !self.creative {
                            color = argb(-40864);
                            Some(self.translate_with_fallback(
                                "container.repair.expensive",
                                "Too Expensive!",
                            ))
                        } else if s.result.is_none() {
                            None
                        } else {
                            if !self.may_take_result() {
                                color = argb(-40864);
                            }
                            Some(
                                self.translate_with_fallback(
                                    "container.repair.cost",
                                    "Enchantment Cost: %1$s",
                                )
                                .replace("%1$s", &cost.to_string()),
                            )
                        };
                        if let Some(line) = line {
                            let atlas = &self.gui.atlas;
                            let tw = HudBatch::text_width(atlas, &line);
                            if use_legacy {
                                let tx = 207.0 - 10.0 - tw;
                                batch.fill(
                                    atlas,
                                    ox + tx - 2.0,
                                    oy + 88.0,
                                    tw + 4.0,
                                    12.0,
                                    argb(1325400064),
                                );
                                batch.text(atlas, &line, ox + tx, oy + 90.0, color, true);
                            } else {
                                let tx = 176.0 - 8.0 - tw - 2.0;
                                batch.fill(
                                    atlas,
                                    ox + tx - 2.0,
                                    oy + 67.0,
                                    176.0 - 8.0 - (tx - 2.0),
                                    12.0,
                                    argb(1325400064),
                                );
                                batch.text(atlas, &line, ox + tx, oy + 69.0, color, true);
                            }
                        }
                    }
                }
                Kind::Grindstone => {
                    if has_input && s.result.is_none() {
                        if self.use_legacy_gui() {
                            batch.sprite_scaled(
                                atlas,
                                "legacy/container/error_cross",
                                ox + 88.0,
                                oy + 50.0,
                                22.5,
                                22.5,
                                u32::MAX,
                            );
                        } else {
                            batch.sprite(
                                atlas,
                                "gui/sprites/container/grindstone/error",
                                ox + 92.0,
                                oy + 31.0,
                            );
                        }
                    }
                }
                Kind::Smithing => {
                    let use_legacy = self.use_legacy_gui();
                    let stand_rect = if use_legacy {
                        [ox + 160.0, oy + 35.0, ox + 204.0, oy + 115.0]
                    } else {
                        [ox + 121.0, oy + 20.0, ox + 161.0, oy + 80.0]
                    };
                    self.draw_smithing_armor_stand(batch, s.result.as_ref(), stand_rect);
                    let mut onboarding: Option<String> = None;
                    // `CyclingSlotBackground.extractRenderState`: an empty slot shows the
                    // icons of what the template in the table takes.
                    for (i, cycling) in s.cycling.iter().enumerate() {
                        if s.inputs[i].is_some() {
                            continue;
                        }
                        let Some((sx, sy)) = self.slot_position_any(INPUT + i) else {
                            continue;
                        };
                        let (ix, iy, isz) = if use_legacy {
                            (ox + sx - 2.0, oy + sy - 2.0, 20.0)
                        } else {
                            (ox + sx, oy + sy, 16.0)
                        };
                        for (icon, alpha) in cycling.shown(delta_ticks) {
                            batch.sprite_scaled(
                                atlas,
                                &format!("gui/sprites/container/slot/{icon}"),
                                ix,
                                iy,
                                isz,
                                isz,
                                ((alpha.clamp(0.0, 1.0) * 255.0).round() as u32) << 24
                                    | 0x00FF_FFFF,
                            );
                        }
                    }
                    if s.smithing_error {
                        if use_legacy {
                            batch.sprite_scaled(
                                atlas,
                                "legacy/container/error_cross",
                                ox + 88.0,
                                oy + 59.0,
                                22.5,
                                22.5,
                                u32::MAX,
                            );
                            if inside(local, 88.0, 59.0, 22.5, 22.5) {
                                onboarding = Some(self.translate_with_fallback(
                                    "container.upgrade.error_tooltip",
                                    "Item can't be upgraded this way",
                                ));
                            }
                        } else {
                            batch.sprite(
                                atlas,
                                "gui/sprites/container/smithing/error",
                                ox + 65.0,
                                oy + 46.0,
                            );
                            if inside(local, 65.0, 46.0, 28.0, 21.0) {
                                onboarding = Some(self.translate_with_fallback(
                                    "container.upgrade.error_tooltip",
                                    "Item can't be upgraded this way",
                                ));
                            }
                        }
                    }
                    // SmithingScreen.extractOnboardingTooltips: an empty template
                    // slot asks for a template; an empty base or addition slot says
                    // what the template wants there.
                    let hovered = (0..3).find(|&i| {
                        // AbstractContainerScreen.isHovering: a pixel round the slot.
                        self.slot_position_any(INPUT + i).is_some_and(|(sx, sy)| {
                            if use_legacy {
                                inside(local, sx - 2.5, sy - 2.5, 21.0, 21.0)
                            } else {
                                inside(local, sx - 1.0, sy - 1.0, 18.0, 18.0)
                            }
                        })
                    });
                    match (hovered, &s.inputs[0]) {
                        (Some(0), None) => {
                            onboarding = Some(self.translate_with_fallback(
                                "container.upgrade.missing_template_tooltip",
                                "Add Smithing Template",
                            ));
                        }
                        (Some(slot @ (1 | 2)), Some(template))
                            if s.inputs[slot].is_none()
                                && template.item.ends_with("_smithing_template") =>
                        {
                            let name = if &*template.item
                                == "minecraft:netherite_upgrade_smithing_template"
                            {
                                "netherite_upgrade"
                            } else {
                                "armor_trim"
                            };
                            let what = if slot == 1 { "base" } else { "additions" };
                            let key = format!(
                                "item.minecraft.smithing_template.{name}.{what}_slot_description"
                            );
                            onboarding = Some(self.translate_with_fallback(&key, &key));
                        }
                        _ => {}
                    }
                    if let Some(text) = onboarding {
                        // font.split(component, 115).
                        tooltip = Some(
                            self.gui
                                .atlas
                                .font
                                .split_lines(&horizon_client::text::Text::literal(text), 115.0)
                                .into_iter()
                                .map(|(line, _)| (line, u32::MAX))
                                .collect(),
                        );
                    }
                }
                Kind::Merchant | Kind::Beacon | Kind::Cartography | Kind::Loom => {}
                Kind::Stonecutter => {
                    let display = s.inputs[0].is_some() && !s.stone.recipes.is_empty();
                    let active = display && s.stone.recipes.len() > 12;
                    let offs = if active { s.scroll } else { 0.0 };
                    let scroller = if active {
                        "scroller"
                    } else {
                        "scroller_disabled"
                    };
                    batch.sprite(
                        atlas,
                        &format!("gui/sprites/container/stonecutter/{scroller}"),
                        ox + 119.0,
                        oy + 15.0 + (41.0 * offs).floor(),
                    );
                    if display {
                        let (start, selected) = (s.start, s.selected);
                        // graphics.item: the icon only, without the count.
                        let shown: Vec<(usize, ItemStack)> = (start
                            ..(start + 12).min(s.stone.recipes.len()))
                            .filter_map(|i| {
                                let recipe = s.stone.recipes.get(i)?;
                                Some((
                                    i,
                                    ItemStack {
                                        count: 1,
                                        ..recipe.result.clone()
                                    },
                                ))
                            })
                            .collect();
                        for (index, result) in shown {
                            let p = index - start;
                            let (x, y) = (
                                52.0 + (p % 4) as f32 * 16.0,
                                14.0 + (p / 4) as f32 * 18.0 + 2.0,
                            );
                            let hover = inside(local, x, y, 16.0, 18.0);
                            let sprite = if Some(index) == selected {
                                "recipe_selected"
                            } else if hover {
                                "recipe_highlighted"
                            } else {
                                "recipe"
                            };
                            batch.sprite_scaled(
                                &self.gui.atlas,
                                &format!("gui/sprites/container/stonecutter/{sprite}"),
                                ox + x,
                                oy + y - 1.0,
                                16.0,
                                18.0,
                                u32::MAX,
                            );
                            self.draw_item(batch, &result, ox + x, oy + y);
                            if hover {
                                tooltip_stack = Some(result);
                            }
                        }
                    }
                }
            }
        }
        if anvil_name {
            self.draw_anvil_name(batch, ox, oy);
        }
        let drag = self.drag_view();
        self.draw_hovered_slot_highlight(batch, false, ox, oy);
        for i in self.station_slots().unwrap_or_default() {
            let Some((sx, sy)) = self.slot_position_any(i) else {
                continue;
            };
            horizon_client::widgets::target_as(
                [ox + sx, oy + sy, 16.0, 16.0],
                horizon_client::widgets::Kind::Slot,
            );
            let stack = self.slot_mut(i).clone();
            self.draw_legacy_slot_item(batch, drag.as_ref(), i, &stack, ox + sx, oy + sy);
        }
        self.draw_hovered_slot_highlight(batch, true, ox, oy);
        if let Some(slot) = self.slot_at(batch, cursor.0, cursor.1)
            && tooltip.is_none()
            && tooltip_stack.is_none()
            && let Some(stack) = self.slot_mut(slot).clone()
            && self.tooltip_with_carried(&stack)
        {
            tooltip_stack = Some(stack);
        }
        let browser_tip = self.draw_mod_browser(batch);
        self.draw_screen_phase(batch, horizon_client::screen_draw::RenderPhase::Foreground);
        if self.carried.is_some() {
            self.draw_carried(batch);
            if let Some(stack) = tooltip_stack.filter(|s| self.tooltip_with_carried(s)) {
                self.draw_stack_tooltip(batch, &stack, cursor.0, cursor.1);
            }
        } else if let Some(stack) = tooltip_stack {
            self.draw_stack_tooltip(batch, &stack, cursor.0, cursor.1);
        } else if let Some(lines) = tooltip {
            self.draw_tooltip_lines(batch, &lines, cursor.0, cursor.1);
        }
        if let Some(tooltip) = browser_tip {
            self.draw_mod_browser_tooltip(batch, tooltip);
        }
        true
    }
}
