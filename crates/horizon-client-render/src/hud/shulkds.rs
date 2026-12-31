//! ShulkDS & Starling HUD sprites, Dark Mode helpers, and preview images.
use super::{PackedImage, decode_bytes};
use std::collections::HashMap;

pub(super) fn android_utility_sprites(images: &[PackedImage]) -> Vec<PackedImage> {
    const GEAR: [&str; 13] = [
        ".....###.....",
        "..##.###.##..",
        ".###########.",
        ".###########.",
        "..###...###..",
        "####.....####",
        "####.....####",
        "####.....####",
        "..###...###..",
        ".###########.",
        ".###########.",
        "..##.###.##..",
        ".....###.....",
    ];
    let mut out = Vec::new();
    for name in ["pause", "inventory", "settings"] {
        for pressed in [false, true] {
            let suffix = if pressed { "_pressed" } else { "" };
            let source = if name == "settings" {
                "custom_blank"
            } else {
                name
            };
            let key = format!("starling:gui/sprites/touch/{source}{suffix}");
            let Some((_, w, h, pixels)) = images.iter().find(|i| i.0 == key).or_else(|| {
                images
                    .iter()
                    .find(|i| i.0 == format!("starling:gui/sprites/touch/{source}"))
            }) else {
                continue;
            };
            let mut pixels = pixels.clone();
            if name == "settings" && *w >= 13 && *h >= 13 {
                let ox = (*w - 13) / 2;
                let oy = (*h - 13) / 2;
                for (y, row) in GEAR.iter().enumerate() {
                    for (x, pixel) in row.bytes().enumerate() {
                        if pixel == b'#' {
                            let index = (((oy + y as u32) * w + ox + x as u32) * 4) as usize;
                            let ink = if pressed { 230 } else { 0 };
                            pixels[index..index + 3].fill(ink);
                        }
                    }
                }
            }
            if name != "inventory" {
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    pixel[3] = (u16::from(pixel[3]) * 204 / 255) as u8;
                }
            }
            out.push((
                format!("starling:android-controls/{name}{suffix}"),
                *w,
                *h,
                pixels,
            ));
        }
    }
    out
}

const SHULKDS_DIM_SPRITE_SIZE: usize = 14;

/// Tints the default grey `widget/button` sprite into classic Minecraft's
/// purplish-blue highlighted button while keeping its 1px black outline intact.
pub(super) fn shulkds_classic_button_highlighted(src: &[u8]) -> Vec<u8> {
    let mut out = src.to_vec();
    for px in out.chunks_exact_mut(4) {
        if px[3] == 0 || (px[0] < 24 && px[1] < 24 && px[2] < 24) {
            continue;
        }
        px[0] = ((f32::from(px[0]) * 1.06).round() as u16).min(255) as u8;
        px[1] = ((f32::from(px[1]) * 1.18).round() as u16).min(255) as u8;
        px[2] = ((f32::from(px[2]) * 1.75).round() as u16).min(255) as u8;
    }
    out
}

/// Unified 14x14 pixel-art dimension thumbnails baked at atlas load time from
/// the active pack's textures so every element snaps to the same coarse grid.
pub(super) fn shulkds_dimension_sprites(images: &[PackedImage]) -> Vec<PackedImage> {
    struct DimCanvas {
        px: [[u8; 4]; SHULKDS_DIM_SPRITE_SIZE * SHULKDS_DIM_SPRITE_SIZE],
    }

    impl DimCanvas {
        fn new(bg: [u8; 4]) -> Self {
            Self {
                px: [[bg[0], bg[1], bg[2], 255]; SHULKDS_DIM_SPRITE_SIZE * SHULKDS_DIM_SPRITE_SIZE],
            }
        }

        fn mul_u8(a: u8, b: u8) -> u8 {
            ((u16::from(a) * u16::from(b)) / 255) as u8
        }

        fn blend_over(dst: &mut [u8; 4], src: [u8; 4]) {
            let a = src[3];
            if a == 255 {
                *dst = [src[0], src[1], src[2], 255];
            } else if a > 0 {
                let ia = 255 - u16::from(a);
                let sa = u16::from(a);
                *dst = [
                    ((u16::from(src[0]) * sa + u16::from(dst[0]) * ia) / 255) as u8,
                    ((u16::from(src[1]) * sa + u16::from(dst[1]) * ia) / 255) as u8,
                    ((u16::from(src[2]) * sa + u16::from(dst[2]) * ia) / 255) as u8,
                    255,
                ];
            }
        }

        fn fill_rect(&mut self, dx: usize, dy: usize, dw: usize, dh: usize, color: [u8; 4]) {
            let y_end = (dy + dh).min(SHULKDS_DIM_SPRITE_SIZE);
            let x_end = (dx + dw).min(SHULKDS_DIM_SPRITE_SIZE);
            for y in dy..y_end {
                for x in dx..x_end {
                    Self::blend_over(&mut self.px[y * SHULKDS_DIM_SPRITE_SIZE + x], color);
                }
            }
        }

        fn map_edge(i: usize, d_len: usize, s0: u32, s_len: u32) -> u32 {
            if d_len <= 1 || s_len <= 1 {
                s0 + s_len / 2
            } else {
                let num = i as u32 * (s_len - 1) + (d_len as u32 - 1) / 2;
                s0 + num / (d_len as u32 - 1)
            }
        }

        fn blit_sprite(
            &mut self,
            map: &HashMap<&str, (u32, u32, &[u8])>,
            name: &str,
            dest: [usize; 4],
            src: [u32; 4],
            tint: [u8; 4],
            alpha_blend: bool,
        ) {
            let Some(&(iw, ih, data)) = map.get(name) else {
                return;
            };
            let eff_h = if name.starts_with("block/") || name.starts_with("item/") {
                ih.min(iw)
            } else {
                ih
            };
            let [dx, dy, dw, dh] = dest;
            let [sx0, sy0, sw, sh] = src;
            if iw == 0 || eff_h == 0 || dw == 0 || dh == 0 {
                return;
            }
            for y in 0..dh {
                let ty = dy + y;
                if ty >= SHULKDS_DIM_SPRITE_SIZE {
                    continue;
                }
                let sy = Self::map_edge(y, dh, sy0, sh).min(eff_h - 1);
                for x in 0..dw {
                    let tx = dx + x;
                    if tx >= SHULKDS_DIM_SPRITE_SIZE {
                        continue;
                    }
                    let sx = Self::map_edge(x, dw, sx0, sw).min(iw - 1);
                    let idx = ((sy * iw + sx) * 4) as usize;
                    let Some(p) = data.get(idx..idx + 4) else {
                        continue;
                    };
                    if alpha_blend {
                        let c = [
                            Self::mul_u8(p[0], tint[0]),
                            Self::mul_u8(p[1], tint[1]),
                            Self::mul_u8(p[2], tint[2]),
                            Self::mul_u8(p[3], tint[3]),
                        ];
                        Self::blend_over(&mut self.px[ty * SHULKDS_DIM_SPRITE_SIZE + tx], c);
                    } else if p[3] >= 128 {
                        self.px[ty * SHULKDS_DIM_SPRITE_SIZE + tx] = [
                            Self::mul_u8(p[0], tint[0]),
                            Self::mul_u8(p[1], tint[1]),
                            Self::mul_u8(p[2], tint[2]),
                            255,
                        ];
                    }
                }
            }
        }

        fn into_rgba(self) -> Vec<u8> {
            self.px.into_iter().flatten().collect()
        }
    }

    let map: HashMap<&str, (u32, u32, &[u8])> = images
        .iter()
        .map(|(name, w, h, data)| (name.as_str(), (*w, *h, data.as_slice())))
        .collect();
    let n = SHULKDS_DIM_SPRITE_SIZE as u32;
    let mut out = Vec::with_capacity(3);

    if map.contains_key("block/grass_block_side") {
        let mut c = DimCanvas::new([0x72, 0xA4, 0xFE, 255]);
        c.fill_rect(0, 5, 14, 5, [0x9E, 0xC4, 0xFF, 255]);
        c.fill_rect(8, 3, 3, 1, [0xF6, 0xFA, 0xFF, 255]);
        c.fill_rect(7, 4, 5, 1, [0xE6, 0xF0, 0xFF, 255]);
        c.fill_rect(10, 1, 3, 3, [0xFF, 0xEC, 0x8B, 255]);
        c.fill_rect(11, 1, 2, 2, [0xFF, 0xFF, 0xEA, 255]);
        c.blit_sprite(
            &map,
            "block/grass_block_side",
            [0, 10, 14, 4],
            [0, 0, 14, 6],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/grass_block_side_overlay",
            [0, 10, 14, 4],
            [0, 0, 14, 6],
            [126, 200, 92, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "gui/sprites/toast/tree",
            [0, 1, 8, 5],
            [2, 0, 15, 10],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "gui/sprites/toast/tree",
            [3, 6, 2, 4],
            [8, 10, 4, 10],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/poppy",
            [9, 6, 3, 2],
            [6, 7, 5, 2],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/poppy",
            [9, 8, 3, 2],
            [6, 11, 5, 4],
            [255, 255, 255, 255],
            false,
        );
        out.push(("shulkds/dim_overworld".to_owned(), n, n, c.into_rgba()));
    }

    if map.contains_key("block/netherrack") {
        let mut c = DimCanvas::new([42, 10, 12, 255]);
        c.blit_sprite(
            &map,
            "block/netherrack",
            [0, 0, 14, 10],
            [0, 0, 14, 10],
            [124, 52, 52, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/netherrack",
            [0, 0, 14, 2],
            [0, 0, 14, 2],
            [178, 82, 82, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/glowstone",
            [8, 1, 5, 3],
            [2, 1, 12, 9],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/lava_still",
            [10, 4, 2, 6],
            [6, 0, 4, 12],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/lava_still",
            [8, 10, 6, 4],
            [0, 0, 12, 8],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/crimson_nylium_side",
            [0, 10, 8, 4],
            [0, 0, 12, 6],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/crimson_fungus",
            [1, 3, 6, 7],
            [3, 4, 10, 12],
            [255, 255, 255, 255],
            false,
        );
        out.push(("shulkds/dim_nether".to_owned(), n, n, c.into_rgba()));
    }

    if map.contains_key("block/end_stone") {
        let mut c = DimCanvas::new([18, 11, 30, 255]);
        c.blit_sprite(
            &map,
            "environment/end_sky",
            [0, 0, 14, 14],
            [0, 0, 28, 28],
            [145, 98, 210, 150],
            true,
        );
        c.fill_rect(2, 1, 1, 1, [232, 212, 255, 255]);
        c.fill_rect(6, 2, 1, 1, [205, 178, 248, 255]);
        c.fill_rect(1, 4, 1, 1, [190, 160, 240, 255]);
        c.blit_sprite(
            &map,
            "block/obsidian",
            [8, 5, 5, 5],
            [2, 2, 10, 10],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "item/end_crystal",
            [8, 0, 5, 5],
            [2, 1, 13, 14],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/chorus_plant",
            [3, 8, 2, 2],
            [5, 2, 6, 10],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/chorus_flower",
            [2, 5, 4, 3],
            [2, 3, 12, 10],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/end_stone",
            [1, 10, 12, 3],
            [0, 0, 14, 5],
            [255, 255, 255, 255],
            false,
        );
        c.blit_sprite(
            &map,
            "block/end_stone",
            [3, 13, 8, 1],
            [2, 5, 10, 2],
            [192, 186, 140, 255],
            false,
        );
        out.push(("shulkds/dim_end".to_owned(), n, n, c.into_rgba()));
    }

    out
}

/// Atlas slots for armour trim textures made at run time (`trims`), each the
/// size of the largest trim texture.

pub static SHULKDS_DARK_MODE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// True when ShulkDS Dark Mode is enabled.
#[inline]
pub fn shulkds_dark_mode() -> bool {
    SHULKDS_DARK_MODE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Update ShulkDS Dark Mode state from `Extras::shulkds_dark_mode`.
#[inline]
pub fn set_shulkds_dark_mode(enabled: bool) {
    SHULKDS_DARK_MODE.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

/// ShulkDS active UI flag (mirrors `Game::shulkds.config.enabled`).
/// Defaults to `false` so vanilla/disabled runs never inherit Legacy4J dialog frames.
pub static SHULKDS_UI_ACTIVE: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// True when ShulkDS dual-screen UI theming is active.
#[inline]
pub fn shulkds_ui_active() -> bool {
    SHULKDS_UI_ACTIVE.load(std::sync::atomic::Ordering::Relaxed)
}

/// Update ShulkDS active UI theming state.
#[inline]
pub fn set_shulkds_ui_active(enabled: bool) {
    SHULKDS_UI_ACTIVE.store(enabled, std::sync::atomic::Ordering::Relaxed);
}

#[inline]
fn mul_rgba(color: u32, tint: u32) -> u32 {
    if color == u32::MAX {
        return tint;
    }
    let a = color.to_le_bytes();
    let b = tint.to_le_bytes();
    u32::from_le_bytes([
        ((a[0] as u16 * b[0] as u16 + 127) / 255) as u8,
        ((a[1] as u16 * b[1] as u16 + 127) / 255) as u8,
        ((a[2] as u16 * b[2] as u16 + 127) / 255) as u8,
        ((a[3] as u16 * b[3] as u16 + 127) / 255) as u8,
    ])
}

/// Map a Legacy4J sprite name to its dedicated crisp dark-mode PNG asset.
fn legacy_dark_sprite_name(sprite: &str) -> Option<&'static str> {
    Some(match sprite {
        "legacy/tiles/panel" => "legacy_dark/tiles/panel",
        "legacy/tiles/small_panel" => "legacy_dark/tiles/small_panel",
        "legacy/tiles/creative_panel" => "legacy_dark/tiles/creative_panel",
        "legacy/tiles/high_tab_left" => "legacy_dark/tiles/high_tab_left",
        "legacy/tiles/high_tab_middle" => "legacy_dark/tiles/high_tab_middle",
        "legacy/tiles/high_tab_right" => "legacy_dark/tiles/high_tab_right",
        "legacy/tiles/low_tab" => "legacy_dark/tiles/low_tab",
        "legacy/tiles/panel_recess" => "legacy_dark/tiles/panel_recess",
        "legacy/tiles/square_recessed_panel" => "legacy_dark/tiles/square_recessed_panel",
        "legacy/tiles/entity_panel" => "legacy_dark/tiles/entity_panel",
        "legacy/tiles/square_entity_panel" => "legacy_dark/tiles/square_entity_panel",
        "legacy/container/icon_holder" => "legacy_dark/container/icon_holder",
        "legacy/container/sizeable_icon_holder" => "legacy_dark/container/sizeable_icon_holder",
        "legacy/container/gray_icon_holder" => "legacy_dark/container/gray_icon_holder",
        "legacy/container/red_icon_holder" => "legacy_dark/container/red_icon_holder",
        "legacy/container/crafter_slot" => "legacy_dark/container/crafter_slot",
        "legacy/container/disabled_crafter_slot" => "legacy_dark/container/disabled_crafter_slot",
        "legacy/container/non_interactive_result_slot" => {
            "legacy_dark/container/non_interactive_result_slot"
        }
        "legacy/container/brewing_slots" => "legacy_dark/container/brewing_slots",
        "legacy/container/brewing_coil_flame" => "legacy_dark/container/brewing_coil_flame",
        "legacy/container/crafting_selection" => "legacy_dark/container/crafting_selection",
        "legacy/container/crafting_2_slots_selection" => {
            "legacy_dark/container/crafting_2_slots_selection"
        }
        "legacy/container/head_slot" => "legacy_dark/container/head_slot",
        "legacy/container/armor_slot" => "legacy_dark/container/armor_slot",
        "legacy/container/legs_slot" => "legacy_dark/container/legs_slot",
        "legacy/container/feet_slot" => "legacy_dark/container/feet_slot",
        "legacy/container/shield_slot" => "legacy_dark/container/shield_slot",
        "legacy/container/chest_slot" => "legacy_dark/container/chest_slot",
        "legacy/container/saddle_slot" => "legacy_dark/container/saddle_slot",
        "legacy/container/llama_armor_slot" => "legacy_dark/container/llama_armor_slot",
        "legacy/container/enchanting_slot" => "legacy_dark/container/enchanting_slot",
        "legacy/container/brewing_fuel_slot" => "legacy_dark/container/brewing_fuel_slot",
        "legacy/container/arrow" => "legacy_dark/container/arrow",
        "legacy/container/small_arrow" => "legacy_dark/container/small_arrow",
        "legacy/container/lit" => "legacy_dark/container/lit",
        "legacy/container/combiner_plus" => "legacy_dark/container/combiner_plus",
        _ => return None,
    })
}

/// Resolve a sprite name and tint for Dark Mode: swaps Legacy4J sprites to their
/// dedicated `legacy_dark/` assets with crisp bevels, or falls back to tinting.
#[inline]
pub fn dark_mode_sprite<'a>(sprite: &'a str, color: u32) -> (&'a str, u32) {
    if !shulkds_dark_mode() {
        return (sprite, color);
    }
    if let Some(dark) = legacy_dark_sprite_name(sprite) {
        return (dark, color);
    }
    (sprite, dark_mode_sprite_tint(sprite, color))
}

/// Apply dark-gray theme tinting to light-gray UI chrome sprites when Dark Mode is enabled.
#[inline]
pub fn dark_mode_sprite_tint(sprite: &str, color: u32) -> u32 {
    if !shulkds_dark_mode() {
        return color;
    }
    let tint = if sprite.starts_with("legacy/tiles/panel_recess")
        || sprite.starts_with("legacy/tiles/entity_panel")
        || sprite.starts_with("legacy/tiles/square_entity_panel")
        || sprite.starts_with("legacy/tiles/square_recessed_panel")
    {
        // Recessed wells (`#8B8B8B`) -> deep charcoal (`#303135`).
        u32::from_le_bytes([88, 90, 96, 255])
    } else if sprite.starts_with("legacy/tiles/") {
        // Outer light-gray panels & tabs (`#C6C6C6`) -> sleek dark gray (`#3A3C41`).
        u32::from_le_bytes([76, 78, 84, 255])
    } else if sprite.starts_with("legacy/container/")
        || sprite.starts_with("gui/sprites/container/")
        || sprite.starts_with("gui/container/")
    {
        // Keep flames, arrows, bubbles, highlights, warnings, and slot icons vibrant.
        let keep_bright = sprite.contains("highlight")
            || sprite.contains("selection")
            || sprite.contains("arrow")
            || sprite.contains("progress")
            || sprite.contains("burn")
            || sprite.contains("lit")
            || sprite.contains("fuel")
            || sprite.contains("bubble")
            || sprite.contains("warning")
            || sprite.contains("padlock")
            || sprite.contains("error")
            || (sprite.contains("icon") && !sprite.contains("icon_holder"))
            || sprite.contains("experience_bar");
        if keep_bright {
            return color;
        }
        u32::from_le_bytes([94, 96, 104, 255])
    } else if sprite.starts_with("gui/sprites/widget/button_highlighted")
        || sprite.starts_with("gui/sprites/widget/tab_highlighted")
    {
        u32::from_le_bytes([188, 194, 210, 255])
    } else if sprite.starts_with("gui/sprites/widget/button")
        || sprite.starts_with("gui/sprites/widget/tab")
    {
        u32::from_le_bytes([158, 162, 172, 255])
    } else {
        return color;
    };
    mul_rgba(color, tint)
}

/// Flip unshadowed dark-gray panel heading text to readable soft white in Dark Mode.
#[inline]
pub fn dark_mode_text_color(color: u32, shadow: bool) -> u32 {
    if !shulkds_dark_mode() || shadow {
        return color;
    }
    let [r, g, b, a] = color.to_le_bytes();
    let max_c = r.max(g).max(b);
    let min_c = r.min(g).min(b);
    // Skip near-black text (`max_c < 24`) so unshadowed black outlines (such as
    // the XP level number) stay black instead of turning white in Dark Mode.
    if a == 255 && (24..=112).contains(&max_c) && (max_c - min_c) <= 14 {
        u32::from_le_bytes([228, 230, 236, 255])
    } else {
        color
    }
}

/// Shared atlas slot for ShulkDS dual-screen settings preview screenshots.
pub const SHULKDS_OPTION_PREVIEW_SPRITE: &str = "shulkds/options_preview";
/// Second reusable atlas slot used to crossfade full-frame settings preview pairs.
pub const SHULKDS_OPTION_PREVIEW_B_SPRITE: &str = "shulkds/options_preview_b";
/// Width of the ShulkDS settings preview patch slot in pixels.
pub const SHULKDS_OPTION_PREVIEW_W: u32 = 512;
/// Height of the ShulkDS settings preview patch slot in pixels.
pub const SHULKDS_OPTION_PREVIEW_H: u32 = 288;
/// Shared atlas slot for ShulkDS widescreen world preview screenshots.
pub const SHULKDS_WORLD_PREVIEW_SPRITE: &str = "shulkds/world_preview";
/// Width of the ShulkDS widescreen world preview image in pixels.
pub const SHULKDS_WORLD_PREVIEW_W: u32 = 480;
/// Height of the ShulkDS widescreen world preview image in pixels.
pub const SHULKDS_WORLD_PREVIEW_H: u32 = 270;
/// File name inside a world save directory for the widescreen preview PNG.
pub const SHULKDS_WORLD_PREVIEW_FILE: &str = "shulkds_preview.png";

/// One frame inside a bundled multi-variation ShulkDS settings preview sequence.
#[derive(Clone, Copy)]
pub struct ShulkdsOptionPreviewFrame {
    pub label: &'static str,
    pub png: &'static [u8],
}

macro_rules! preview_frames {
    ($($label:expr => $file:expr),* $(,)?) => {
        &[
            $(
                ShulkdsOptionPreviewFrame {
                    label: $label,
                    png: include_bytes!(concat!("../../assets/shulkds/options_previews/", $file)),
                },
            )*
        ]
    };
}

/// Complete list of all bundled ShulkDS settings preview keys.
pub const SHULKDS_OPTION_PREVIEW_KEYS: &[&str] = &[
    "fov",
    "preset",
    "render_distance",
    "lod_distance",
    "entity_distance",
    "gui_scale",
    "brightness",
    "resolution_scale",
    "fsr_upscaling",
    "antialiasing",
    "upscaling",
    "upscaling_sharpness",
    "menu_blur",
    "attack_indicator",
    "overlay",
    "sky",
    "clouds",
    "cloud_range",
    "fog",
    "weather",
    "weather_radius",
    "smooth_lighting",
    "dynamic_lights",
    "fullbright",
    "entity_shadows",
    "cutout_leaves",
    "better_grass",
    "biome_blend",
    "improved_transparency",
    "mipmaps",
    "texture_filtering",
    "max_anisotropy",
    "dither_cutout_mips",
    "particles",
    "vignette",
    "leaf_culling",
    "opaque_ice",
    "simple_distant_chunks",
    "dark_mode",
    "shulkds_hotbar",
    "classic_crafting",
    "classic_inventory",
    "shulkds_panorama",
    "shulkds_backdrop",
    "high_contrast",
    "high_contrast_outline",
    "glint_strength",
    "force_unicode",
    "text_background_opacity",
    "chat_scale",
    "hide_splash_texts",
    "own_name_tag",
    "clear_water",
    "clear_lava",
    "view_time",
    "view_weather",
    "custom_crosshair",
    "pvp_hud",
    "camera_perspective",
];

/// Ordered variation frames for a bundled ShulkDS settings preview key.
pub fn shulkds_option_preview_frames(id: &str) -> &'static [ShulkdsOptionPreviewFrame] {
    match id {
        "fov" => preview_frames!(
            "FOV 50" => "fov__50.png",
            "FOV 70" => "fov__70.png",
            "FOV 90" => "fov__90.png",
            "FOV 110" => "fov__110.png",
        ),
        "preset" => preview_frames!(
            "Fastest" => "preset__fastest.png",
            "Balanced" => "preset__balanced.png",
            "Ultra" => "preset__ultra.png",
        ),
        "render_distance" => preview_frames!(
            "4 chunks" => "render_distance__4.png",
            "8 chunks" => "render_distance__8.png",
            "14 chunks" => "render_distance__14.png",
            "20 chunks" => "render_distance__20.png",
        ),
        "lod_distance" => preview_frames!(
            "Off" => "lod_distance__off.png",
            "32 chunks" => "lod_distance__32.png",
        ),
        "entity_distance" => preview_frames!(
            "50%" => "entity_distance__50.png",
            "100%" => "entity_distance__100.png",
            "200%" => "entity_distance__200.png",
        ),
        "gui_scale" => preview_frames!(
            "Scale 2" => "gui_scale__2.png",
            "Scale 3" => "gui_scale__3.png",
            "Scale 4" => "gui_scale__4.png",
        ),
        "brightness" => preview_frames!(
            "Moody" => "brightness__moody.png",
            "Default" => "brightness__default.png",
            "Bright" => "brightness__bright.png",
        ),
        "resolution_scale" => preview_frames!(
            "50%" => "resolution_scale__50.png",
            "75%" => "resolution_scale__75.png",
            "100%" => "resolution_scale__100.png",
        ),
        "fsr_upscaling" => preview_frames!(
            "Off" => "fsr_upscaling__off.png",
            "Quality" => "fsr_upscaling__quality.png",
            "Balanced" => "fsr_upscaling__balanced.png",
            "Performance" => "fsr_upscaling__performance.png",
        ),
        "antialiasing" => preview_frames!(
            "Off" => "antialiasing__off.png",
            "FXAA" => "antialiasing__fxaa.png",
            "TAA" => "antialiasing__taa.png",
            "4x MSAA" => "antialiasing__msaa4x.png",
        ),
        "upscaling" => preview_frames!(
            "Native" => "upscaling__native.png",
            "Quality" => "upscaling__quality.png",
            "Balanced" => "upscaling__balanced.png",
            "Performance" => "upscaling__performance.png",
        ),
        "upscaling_sharpness" => preview_frames!(
            "0% (Soft)" => "upscaling_sharpness__0.png",
            "50%" => "upscaling_sharpness__50.png",
            "100% (Sharp)" => "upscaling_sharpness__100.png",
        ),
        "menu_blur" => preview_frames!(
            "Off" => "menu_blur__0.png",
            "Default (5)" => "menu_blur__5.png",
            "Max (10)" => "menu_blur__10.png",
        ),
        "attack_indicator" => preview_frames!(
            "Off" => "attack_indicator__off.png",
            "Crosshair" => "attack_indicator__crosshair.png",
            "Hotbar" => "attack_indicator__hotbar.png",
        ),
        "overlay" => preview_frames!(
            "Off" => "overlay__off.png",
            "FPS" => "overlay__fps.png",
            "Graph" => "overlay__graph.png",
        ),
        "sky" => preview_frames!(
            "Off" => "sky__off.png",
            "On" => "sky__on.png",
        ),
        "clouds" => preview_frames!(
            "Off" => "clouds__off.png",
            "Fast" => "clouds__fast.png",
            "Fancy" => "clouds__fancy.png",
        ),
        "cloud_range" => preview_frames!(
            "16 chunks" => "cloud_range__16.png",
            "64 chunks" => "cloud_range__64.png",
            "128 chunks" => "cloud_range__128.png",
        ),
        "fog" => preview_frames!(
            "Off" => "fog__off.png",
            "On" => "fog__on.png",
        ),
        "weather" => preview_frames!(
            "Off" => "weather__off.png",
            "On" => "weather__on.png",
        ),
        "weather_radius" => preview_frames!(
            "3 blocks" => "weather_radius__3.png",
            "6 blocks" => "weather_radius__6.png",
            "10 blocks" => "weather_radius__10.png",
        ),
        "smooth_lighting" => preview_frames!(
            "Off" => "smooth_lighting__off.png",
            "On" => "smooth_lighting__on.png",
        ),
        "dynamic_lights" => preview_frames!(
            "Off" => "dynamic_lights__off.png",
            "On" => "dynamic_lights__on.png",
        ),
        "fullbright" => preview_frames!(
            "Off" => "fullbright__off.png",
            "On" => "fullbright__on.png",
        ),
        "entity_shadows" => preview_frames!(
            "Off" => "entity_shadows__off.png",
            "On" => "entity_shadows__on.png",
        ),
        "cutout_leaves" => preview_frames!(
            "Fast" => "cutout_leaves__fast.png",
            "Fancy" => "cutout_leaves__fancy.png",
        ),
        "better_grass" => preview_frames!(
            "Off" => "better_grass__off.png",
            "Fast" => "better_grass__fast.png",
            "Fancy" => "better_grass__fancy.png",
        ),
        "biome_blend" => preview_frames!(
            "Off (1x1)" => "biome_blend__off.png",
            "5x5" => "biome_blend__5x5.png",
            "15x15" => "biome_blend__15x15.png",
        ),
        "improved_transparency" => preview_frames!(
            "Off" => "improved_transparency__off.png",
            "On" => "improved_transparency__on.png",
        ),
        "mipmaps" => preview_frames!(
            "Off (0)" => "mipmaps__0.png",
            "Level 2" => "mipmaps__2.png",
            "Level 4" => "mipmaps__4.png",
        ),
        "texture_filtering" => preview_frames!(
            "None" => "texture_filtering__none.png",
            "RGSS" => "texture_filtering__rgss.png",
            "Anisotropic" => "texture_filtering__anisotropic.png",
        ),
        "max_anisotropy" => preview_frames!(
            "2x" => "max_anisotropy__2x.png",
            "4x" => "max_anisotropy__4x.png",
            "8x" => "max_anisotropy__8x.png",
        ),
        "dither_cutout_mips" => preview_frames!(
            "Off" => "dither_cutout_mips__off.png",
            "On" => "dither_cutout_mips__on.png",
        ),
        "particles" => preview_frames!(
            "Minimal" => "particles__minimal.png",
            "Decreased" => "particles__decreased.png",
            "All" => "particles__all.png",
        ),
        "vignette" => preview_frames!(
            "Off" => "vignette__off.png",
            "On" => "vignette__on.png",
        ),
        "leaf_culling" => preview_frames!(
            "Off" => "leaf_culling__off.png",
            "Solid" => "leaf_culling__solid.png",
            "Solid Agg." => "leaf_culling__solid_aggressive.png",
            "Hollow" => "leaf_culling__hollow.png",
        ),
        "opaque_ice" => preview_frames!(
            "Off" => "opaque_ice__off.png",
            "On" => "opaque_ice__on.png",
        ),
        "simple_distant_chunks" => preview_frames!(
            "Off" => "simple_distant_chunks__off.png",
            "8 chunks" => "simple_distant_chunks__8.png",
        ),
        "dark_mode" => preview_frames!(
            "Light" => "dark_mode__light.png",
            "Dark" => "dark_mode__dark.png",
        ),
        "shulkds_hotbar" => preview_frames!(
            "Bottom (Low)" => "shulkds_hotbar__bottom.png",
            "Bottom (Top)" => "shulkds_hotbar__top.png",
            "Top Classic" => "shulkds_hotbar__classic.png",
        ),
        "classic_crafting" => preview_frames!(
            "Console" => "classic_crafting__console.png",
            "Classic" => "classic_crafting__classic.png",
        ),
        "classic_inventory" => preview_frames!(
            "Console" => "classic_inventory__console.png",
            "Classic" => "classic_inventory__classic.png",
        ),
        "shulkds_panorama" => preview_frames!(
            "Vanilla" => "shulkds_panorama__vanilla.png",
            "ShulkDS End" => "shulkds_panorama__shulkds_end.png",
            "Console TU19" => "shulkds_panorama__console_tu19.png",
            "Aquatic" => "shulkds_panorama__aquatic.png",
        ),
        "shulkds_backdrop" => preview_frames!(
            "Dirt" => "shulkds_backdrop__dirt.png",
            "Stone Bricks" => "shulkds_backdrop__stone_bricks.png",
            "Deepslate" => "shulkds_backdrop__deepslate_bricks.png",
            "Purpur" => "shulkds_backdrop__purpur_block.png",
        ),
        "high_contrast" => preview_frames!(
            "Off" => "high_contrast__off.png",
            "On" => "high_contrast__on.png",
        ),
        "high_contrast_outline" => preview_frames!(
            "Off" => "high_contrast_outline__off.png",
            "On" => "high_contrast_outline__on.png",
        ),
        "glint_strength" => preview_frames!(
            "Off" => "glint_strength__off.png",
            "50%" => "glint_strength__50.png",
            "100%" => "glint_strength__100.png",
        ),
        "force_unicode" => preview_frames!(
            "Default" => "force_unicode__off.png",
            "Unicode" => "force_unicode__on.png",
        ),
        "text_background_opacity" => preview_frames!(
            "0%" => "text_background_opacity__0.png",
            "50%" => "text_background_opacity__50.png",
            "100%" => "text_background_opacity__100.png",
        ),
        "chat_scale" => preview_frames!(
            "50%" => "chat_scale__50.png",
            "100%" => "chat_scale__100.png",
        ),
        "hide_splash_texts" => preview_frames!(
            "Shown" => "hide_splash_texts__shown.png",
            "Hidden" => "hide_splash_texts__hidden.png",
        ),
        "own_name_tag" => preview_frames!(
            "Hidden" => "own_name_tag__hidden.png",
            "Shown" => "own_name_tag__shown.png",
        ),
        "clear_water" => preview_frames!(
            "Off" => "clear_water__off.png",
            "On" => "clear_water__on.png",
        ),
        "clear_lava" => preview_frames!(
            "Off" => "clear_lava__off.png",
            "On" => "clear_lava__on.png",
        ),
        "view_time" => preview_frames!(
            "Morning" => "view_time__morning.png",
            "Noon" => "view_time__noon.png",
            "Sunset" => "view_time__sunset.png",
            "Midnight" => "view_time__midnight.png",
        ),
        "view_weather" => preview_frames!(
            "Clear" => "view_weather__clear.png",
            "Rain" => "view_weather__rain.png",
            "Thunder" => "view_weather__thunder.png",
        ),
        "custom_crosshair" => preview_frames!(
            "Vanilla" => "custom_crosshair__vanilla.png",
            "Circle" => "custom_crosshair__circle.png",
            "T-Shape" => "custom_crosshair__t.png",
        ),
        "pvp_hud" => preview_frames!(
            "Off" => "pvp_hud__off.png",
            "On" => "pvp_hud__on.png",
        ),
        "camera_perspective" => preview_frames!(
            "1st Person" => "camera_perspective__first.png",
            "3rd Back" => "camera_perspective__third_back.png",
            "3rd Front" => "camera_perspective__third_front.png",
        ),
        _ => &[],
    }
}

/// Decode one ShulkDS settings preview frame, validating exact `512x288` dimensions.
pub fn shulkds_option_preview_frame_rgba(frame: &ShulkdsOptionPreviewFrame) -> Option<Vec<u8>> {
    decode_bytes(frame.png)
        .ok()
        .filter(|(w, h, _)| *w == SHULKDS_OPTION_PREVIEW_W && *h == SHULKDS_OPTION_PREVIEW_H)
        .map(|(_, _, rgba)| rgba)
}

/// Decode the first bundled ShulkDS in-game settings preview image by key.
pub fn shulkds_option_preview_rgba(id: &str) -> Option<(u32, u32, Vec<u8>)> {
    let first = shulkds_option_preview_frames(id).first()?;
    decode_bytes(first.png)
        .ok()
        .filter(|(w, h, _)| *w == SHULKDS_OPTION_PREVIEW_W && *h == SHULKDS_OPTION_PREVIEW_H)
}

/// True when a ShulkDS settings preview has at least two variation frames to crossfade.
pub fn shulkds_option_preview_has_fade(id: &str) -> bool {
    shulkds_option_preview_frames(id).len() >= 2
}

/// Decode the first and last variation frames for a ShulkDS settings preview key.
pub fn shulkds_option_preview_fade_pair_rgba(id: &str) -> Option<(Vec<u8>, Vec<u8>)> {
    let frames = shulkds_option_preview_frames(id);
    if frames.len() < 2 {
        return None;
    }
    let rgba_a = shulkds_option_preview_frame_rgba(&frames[0])?;
    let rgba_b = shulkds_option_preview_frame_rgba(frames.last()?)?;
    Some((rgba_a, rgba_b))
}


const TOUCH_SPRITES: &[(&str, &[u8])] = &[
    (
        "custom_blank",
        include_bytes!("../../../horizon-client/assets/touch/custom_blank.png"),
    ),
    (
        "custom_star",
        include_bytes!("../../../horizon-client/assets/touch/custom_star.png"),
    ),
    (
        "custom_star_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_star_pressed.png"),
    ),
    (
        "custom_heart",
        include_bytes!("../../../horizon-client/assets/touch/custom_heart.png"),
    ),
    (
        "custom_heart_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_heart_pressed.png"),
    ),
    (
        "custom_shield",
        include_bytes!("../../../horizon-client/assets/touch/custom_shield.png"),
    ),
    (
        "custom_shield_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_shield_pressed.png"),
    ),
    (
        "custom_pickaxe",
        include_bytes!("../../../horizon-client/assets/touch/custom_pickaxe.png"),
    ),
    (
        "custom_pickaxe_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_pickaxe_pressed.png"),
    ),
    (
        "custom_potion",
        include_bytes!("../../../horizon-client/assets/touch/custom_potion.png"),
    ),
    (
        "custom_potion_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_potion_pressed.png"),
    ),
    (
        "custom_apple",
        include_bytes!("../../../horizon-client/assets/touch/custom_apple.png"),
    ),
    (
        "custom_apple_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_apple_pressed.png"),
    ),
    (
        "custom_home",
        include_bytes!("../../../horizon-client/assets/touch/custom_home.png"),
    ),
    (
        "custom_home_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_home_pressed.png"),
    ),
    (
        "custom_flag",
        include_bytes!("../../../horizon-client/assets/touch/custom_flag.png"),
    ),
    (
        "custom_flag_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_flag_pressed.png"),
    ),
    (
        "custom_fire",
        include_bytes!("../../../horizon-client/assets/touch/custom_fire.png"),
    ),
    (
        "custom_fire_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_fire_pressed.png"),
    ),
    (
        "custom_skull",
        include_bytes!("../../../horizon-client/assets/touch/custom_skull.png"),
    ),
    (
        "custom_skull_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_skull_pressed.png"),
    ),
    (
        "custom_crown",
        include_bytes!("../../../horizon-client/assets/touch/custom_crown.png"),
    ),
    (
        "custom_crown_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_crown_pressed.png"),
    ),
    (
        "custom_plus",
        include_bytes!("../../../horizon-client/assets/touch/custom_plus.png"),
    ),
    (
        "custom_plus_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_plus_pressed.png"),
    ),
    (
        "custom_check",
        include_bytes!("../../../horizon-client/assets/touch/custom_check.png"),
    ),
    (
        "custom_check_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_check_pressed.png"),
    ),
    (
        "custom_cross",
        include_bytes!("../../../horizon-client/assets/touch/custom_cross.png"),
    ),
    (
        "custom_cross_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_cross_pressed.png"),
    ),
    (
        "custom_music",
        include_bytes!("../../../horizon-client/assets/touch/custom_music.png"),
    ),
    (
        "custom_music_pressed",
        include_bytes!("../../../horizon-client/assets/touch/custom_music_pressed.png"),
    ),
    (
        "attack",
        include_bytes!("../../../horizon-client/assets/touch/attack.png"),
    ),
    (
        "attack_pressed",
        include_bytes!("../../../horizon-client/assets/touch/attack_pressed.png"),
    ),
    (
        "camera",
        include_bytes!("../../../horizon-client/assets/touch/camera.png"),
    ),
    (
        "camera_pressed",
        include_bytes!("../../../horizon-client/assets/touch/camera_pressed.png"),
    ),
    (
        "chat",
        include_bytes!("../../../horizon-client/assets/touch/chat.png"),
    ),
    (
        "chat_pressed",
        include_bytes!("../../../horizon-client/assets/touch/chat_pressed.png"),
    ),
    (
        "command",
        include_bytes!("../../../horizon-client/assets/touch/command.png"),
    ),
    (
        "command_pressed",
        include_bytes!("../../../horizon-client/assets/touch/command_pressed.png"),
    ),
    (
        "debug",
        include_bytes!("../../../horizon-client/assets/touch/debug.png"),
    ),
    (
        "debug_pressed",
        include_bytes!("../../../horizon-client/assets/touch/debug_pressed.png"),
    ),
    (
        "dpad_down",
        include_bytes!("../../../horizon-client/assets/touch/dpad_down.png"),
    ),
    (
        "dpad_down_pressed",
        include_bytes!("../../../horizon-client/assets/touch/dpad_down_pressed.png"),
    ),
    (
        "dpad_left",
        include_bytes!("../../../horizon-client/assets/touch/dpad_left.png"),
    ),
    (
        "dpad_left_pressed",
        include_bytes!("../../../horizon-client/assets/touch/dpad_left_pressed.png"),
    ),
    (
        "dpad_middle",
        include_bytes!("../../../horizon-client/assets/touch/dpad_middle.png"),
    ),
    (
        "dpad_right",
        include_bytes!("../../../horizon-client/assets/touch/dpad_right.png"),
    ),
    (
        "dpad_right_pressed",
        include_bytes!("../../../horizon-client/assets/touch/dpad_right_pressed.png"),
    ),
    (
        "dpad_up",
        include_bytes!("../../../horizon-client/assets/touch/dpad_up.png"),
    ),
    (
        "dpad_up_pressed",
        include_bytes!("../../../horizon-client/assets/touch/dpad_up_pressed.png"),
    ),
    (
        "drop",
        include_bytes!("../../../horizon-client/assets/touch/drop.png"),
    ),
    (
        "drop_pressed",
        include_bytes!("../../../horizon-client/assets/touch/drop_pressed.png"),
    ),
    (
        "inventory",
        include_bytes!("../../../horizon-client/assets/touch/inventory.png"),
    ),
    (
        "inventory_pressed",
        include_bytes!("../../../horizon-client/assets/touch/inventory_pressed.png"),
    ),
    (
        "jump",
        include_bytes!("../../../horizon-client/assets/touch/jump.png"),
    ),
    (
        "jump_pressed",
        include_bytes!("../../../horizon-client/assets/touch/jump_pressed.png"),
    ),
    (
        "offhand",
        include_bytes!("../../../horizon-client/assets/touch/offhand.png"),
    ),
    (
        "offhand_pressed",
        include_bytes!("../../../horizon-client/assets/touch/offhand_pressed.png"),
    ),
    (
        "pause",
        include_bytes!("../../../horizon-client/assets/touch/pause.png"),
    ),
    (
        "pause_pressed",
        include_bytes!("../../../horizon-client/assets/touch/pause_pressed.png"),
    ),
    (
        "pick",
        include_bytes!("../../../horizon-client/assets/touch/pick.png"),
    ),
    (
        "pick_pressed",
        include_bytes!("../../../horizon-client/assets/touch/pick_pressed.png"),
    ),
    (
        "players",
        include_bytes!("../../../horizon-client/assets/touch/players.png"),
    ),
    (
        "players_pressed",
        include_bytes!("../../../horizon-client/assets/touch/players_pressed.png"),
    ),
    (
        "sneak",
        include_bytes!("../../../horizon-client/assets/touch/sneak.png"),
    ),
    (
        "sneak_pressed",
        include_bytes!("../../../horizon-client/assets/touch/sneak_pressed.png"),
    ),
    (
        "stick",
        include_bytes!("../../../horizon-client/assets/touch/stick.png"),
    ),
    (
        "stick_knob",
        include_bytes!("../../../horizon-client/assets/touch/stick_knob.png"),
    ),
    (
        "use",
        include_bytes!("../../../horizon-client/assets/touch/use.png"),
    ),
    (
        "use_pressed",
        include_bytes!("../../../horizon-client/assets/touch/use_pressed.png"),
    ),
];

/// The names of [`TOUCH_SPRITES`]: every sprite the touch controls draw.
pub fn touch_sprite_names() -> impl Iterator<Item = &'static str> {
    TOUCH_SPRITES.iter().map(|(name, _)| *name)
}

/// [`TOUCH_SPRITES`] a pack has not drawn already (a pack's `starling:touch/jump` wins).
pub(super) fn builtin_touch_sprites(images: &[PackedImage]) -> Vec<PackedImage> {
    TOUCH_SPRITES
        .iter()
        .filter_map(|(name, png)| {
            let key = format!("starling:gui/sprites/touch/{name}");
            if images.iter().any(|(k, ..)| *k == key) {
                return None;
            }
            let (w, h, mut pixels) = decode_bytes(png).ok()?;
            if matches!(*name, "pause" | "inventory") {
                for pixel in pixels.as_chunks_mut::<4>().0 {
                    if pixel[0] >= 245 && pixel[1] >= 245 && pixel[2] >= 245 {
                        pixel[..3].copy_from_slice(&[32, 32, 32]);
                    }
                }
            }
            Some((key, w, h, pixels))
        })
        // A slot for each custom button's own images, whichever it has now.
        .chain(
            (0..crate::own_buttons::pressed_slot(crate::own_buttons::SLOTS)).map(|id| {
                let side = crate::own_buttons::SIZE;
                let blank = || vec![0; (side * side * 4) as usize];
                let pixels = crate::own_buttons::load(id).unwrap_or_else(blank);
                (crate::own_buttons::sprite(id), side, side, pixels)
            }),
        )
        .collect()
}

/// `MissingTextureAtlasSprite`: what a sprite the atlas lacks draws as.

pub fn touch_sprite(name: &str) -> Option<Vec<u8>> {
    let (_, png) = TOUCH_SPRITES.iter().find(|(n, _)| *n == name)?;
    decode_bytes(png).ok().map(|(_, _, pixels)| pixels)
}

/// The used width of each Standard Galactic letter (A-Z, a-z) in the
/// `font/ascii_sga` sheet: one past its last column with a texel that isn't
/// transparent.

pub(super) fn shulkds_slots(images: &mut Vec<PackedImage>) {
        // ShulkDS dual-screen settings: reusable dynamic slots for in-game previews & crossfades.
        images.push((
            SHULKDS_OPTION_PREVIEW_SPRITE.into(),
            SHULKDS_OPTION_PREVIEW_W,
            SHULKDS_OPTION_PREVIEW_H,
            Vec::new(),
        ));
        images.push((
            SHULKDS_OPTION_PREVIEW_B_SPRITE.into(),
            SHULKDS_OPTION_PREVIEW_W,
            SHULKDS_OPTION_PREVIEW_H,
            Vec::new(),
        ));
        // ShulkDS singleplayer: single reusable dynamic slot for widescreen world previews.
        images.push((
            SHULKDS_WORLD_PREVIEW_SPRITE.into(),
            SHULKDS_WORLD_PREVIEW_W,
            SHULKDS_WORLD_PREVIEW_H,
            Vec::new(),
        ));
        // Legacy4J UI sprites embedded for ShulkDS bottom-screen & controller menus.
        let legacy_sprites: &[(&str, &[u8])] = &[
            (
                "legacy/tiles/panel",
                include_bytes!("../../assets/legacy/tiles/panel.png"),
            ),
            (
                "legacy/tiles/panel_recess",
                include_bytes!("../../assets/legacy/tiles/panel_recess.png"),
            ),
            (
                "legacy/tiles/entity_panel",
                include_bytes!("../../assets/legacy/tiles/entity_panel.png"),
            ),
            (
                "legacy/tiles/high_tab_left",
                include_bytes!("../../assets/legacy/tiles/high_tab_left.png"),
            ),
            (
                "legacy/tiles/high_tab_middle",
                include_bytes!("../../assets/legacy/tiles/high_tab_middle.png"),
            ),
            (
                "legacy/tiles/high_tab_right",
                include_bytes!("../../assets/legacy/tiles/high_tab_right.png"),
            ),
            (
                "legacy/tiles/low_tab",
                include_bytes!("../../assets/legacy/tiles/low_tab.png"),
            ),
            (
                "legacy/container/button_slot",
                include_bytes!("../../assets/legacy/container/button_slot.png"),
            ),
            (
                "legacy/container/button_slot_highlighted",
                include_bytes!("../../assets/legacy/container/button_slot_highlighted.png"),
            ),
            (
                "legacy/container/button_slot_selected",
                include_bytes!("../../assets/legacy/container/button_slot_selected.png"),
            ),
            (
                "legacy/container/crafting_selection",
                include_bytes!("../../assets/legacy/container/crafting_selection.png"),
            ),
            (
                "legacy/container/arrow",
                include_bytes!("../../assets/legacy/container/arrow.png"),
            ),
            (
                "legacy/container/full_arrow",
                include_bytes!("../../assets/legacy/container/full_arrow.png"),
            ),
            (
                "legacy/container/head_slot",
                include_bytes!("../../assets/legacy/container/head_slot.png"),
            ),
            (
                "legacy/container/armor_slot",
                include_bytes!("../../assets/legacy/container/armor_slot.png"),
            ),
            (
                "legacy/container/brewing_slots",
                include_bytes!("../../assets/legacy/container/brewing_slots.png"),
            ),
            (
                "legacy/container/anvil_hammer",
                include_bytes!("../../assets/legacy/container/anvil_hammer.png"),
            ),
            (
                "legacy/hud/hotbar_selection",
                include_bytes!("../../assets/legacy/hud/hotbar_selection.png"),
            ),
            (
                "legacy/container/lit",
                include_bytes!("../../assets/legacy/container/lit.png"),
            ),
            (
                "legacy/container/lit_progress",
                include_bytes!("../../assets/legacy/container/lit_progress.png"),
            ),
            (
                "legacy/container/combiner_plus",
                include_bytes!("../../assets/legacy/container/combiner_plus.png"),
            ),
            (
                "legacy/container/error_cross",
                include_bytes!("../../assets/legacy/container/error_cross.png"),
            ),
            (
                "legacy/container/smithing_hammer",
                include_bytes!("../../assets/legacy/container/smithing_hammer.png"),
            ),
            (
                "legacy/container/brewing_coil_flame",
                include_bytes!("../../assets/legacy/container/brewing_coil_flame.png"),
            ),
            (
                "legacy/container/brewing_fuel_slot",
                include_bytes!("../../assets/legacy/container/brewing_fuel_slot.png"),
            ),
            (
                "legacy/container/enchanting_slot",
                include_bytes!("../../assets/legacy/container/enchanting_slot.png"),
            ),
            (
                "legacy/container/enchantment_button_active",
                include_bytes!("../../assets/legacy/container/enchantment_button_active.png"),
            ),
            (
                "legacy/container/enchantment_button_empty",
                include_bytes!("../../assets/legacy/container/enchantment_button_empty.png"),
            ),
            (
                "legacy/container/enchantment_button_selected",
                include_bytes!("../../assets/legacy/container/enchantment_button_selected.png"),
            ),
            (
                "legacy/container/cartography_table_copy",
                include_bytes!("../../assets/legacy/container/cartography_table_copy.png"),
            ),
            (
                "legacy/container/cartography_table_empty",
                include_bytes!("../../assets/legacy/container/cartography_table_empty.png"),
            ),
            (
                "legacy/container/cartography_table_glass",
                include_bytes!("../../assets/legacy/container/cartography_table_glass.png"),
            ),
            (
                "legacy/container/cartography_table_map",
                include_bytes!("../../assets/legacy/container/cartography_table_map.png"),
            ),
            (
                "legacy/container/cartography_table_zoom",
                include_bytes!("../../assets/legacy/container/cartography_table_zoom.png"),
            ),
            (
                "legacy/container/beacon_1",
                include_bytes!("../../assets/legacy/container/beacon_1.png"),
            ),
            (
                "legacy/container/beacon_2",
                include_bytes!("../../assets/legacy/container/beacon_2.png"),
            ),
            (
                "legacy/container/beacon_3",
                include_bytes!("../../assets/legacy/container/beacon_3.png"),
            ),
            (
                "legacy/container/beacon_4",
                include_bytes!("../../assets/legacy/container/beacon_4.png"),
            ),
            (
                "legacy/container/beacon_check",
                include_bytes!("../../assets/legacy/container/beacon_check.png"),
            ),
            (
                "legacy/container/crafter_slot",
                include_bytes!("../../assets/legacy/container/crafter_slot.png"),
            ),
            (
                "legacy/container/disabled_crafter_slot",
                include_bytes!("../../assets/legacy/container/disabled_crafter_slot.png"),
            ),
            (
                "legacy/container/non_interactive_result_slot",
                include_bytes!("../../assets/legacy/container/non_interactive_result_slot.png"),
            ),
            (
                "legacy/container/chest_slot",
                include_bytes!("../../assets/legacy/container/chest_slot.png"),
            ),
            (
                "legacy/container/legs_slot",
                include_bytes!("../../assets/legacy/container/legs_slot.png"),
            ),
            (
                "legacy/container/feet_slot",
                include_bytes!("../../assets/legacy/container/feet_slot.png"),
            ),
            (
                "legacy/container/shield_slot",
                include_bytes!("../../assets/legacy/container/shield_slot.png"),
            ),
            (
                "legacy/container/saddle_slot",
                include_bytes!("../../assets/legacy/container/saddle_slot.png"),
            ),
            (
                "legacy/container/llama_armor_slot",
                include_bytes!("../../assets/legacy/container/llama_armor_slot.png"),
            ),
            (
                "legacy/container/slot_highlight",
                include_bytes!("../../assets/legacy/container/slot_highlight.png"),
            ),
            (
                "legacy/tiles/small_panel",
                include_bytes!("../../assets/legacy/tiles/small_panel.png"),
            ),
            (
                "legacy/tiles/creative_panel",
                include_bytes!("../../assets/legacy/tiles/creative_panel.png"),
            ),
            (
                "legacy/tiles/square_recessed_panel",
                include_bytes!("../../assets/legacy/tiles/square_recessed_panel.png"),
            ),
            (
                "legacy/tiles/square_entity_panel",
                include_bytes!("../../assets/legacy/tiles/square_entity_panel.png"),
            ),
            (
                "legacy/container/icon_holder",
                include_bytes!("../../assets/legacy/container/icon_holder.png"),
            ),
            (
                "legacy/container/sizeable_icon_holder",
                include_bytes!("../../assets/legacy/container/sizeable_icon_holder.png"),
            ),
            (
                "legacy/container/red_icon_holder",
                include_bytes!("../../assets/legacy/container/red_icon_holder.png"),
            ),
            (
                "legacy/container/gray_icon_holder",
                include_bytes!("../../assets/legacy/container/gray_icon_holder.png"),
            ),
            (
                "legacy/container/icon_warning",
                include_bytes!("../../assets/legacy/container/icon_warning.png"),
            ),
            (
                "legacy/container/crafting_2_slots_selection",
                include_bytes!("../../assets/legacy/container/crafting_2_slots_selection.png"),
            ),
            (
                "legacy/container/select_icon_highlight",
                include_bytes!("../../assets/legacy/container/select_icon_highlight.png"),
            ),
            (
                "legacy/container/small_arrow",
                include_bytes!("../../assets/legacy/container/small_arrow.png"),
            ),
            (
                "legacy/container/full_small_arrow",
                include_bytes!("../../assets/legacy/container/full_small_arrow.png"),
            ),
            (
                "legacy/container/padlock",
                include_bytes!("../../assets/legacy/container/padlock.png"),
            ),
            (
                "legacy/container/experience_bar_result",
                include_bytes!("../../assets/legacy/container/experience_bar_result.png"),
            ),
            (
                "legacy/icon/structures",
                include_bytes!("../../assets/legacy/icon/structures.png"),
            ),
            (
                "legacy/icon/decoration",
                include_bytes!("../../assets/legacy/icon/decoration.png"),
            ),
            (
                "legacy/icon/redstone_and_transport",
                include_bytes!("../../assets/legacy/icon/redstone_and_transport.png"),
            ),
            (
                "legacy/icon/materials",
                include_bytes!("../../assets/legacy/icon/materials.png"),
            ),
            (
                "legacy/icon/food",
                include_bytes!("../../assets/legacy/icon/food.png"),
            ),
            (
                "legacy/icon/tools",
                include_bytes!("../../assets/legacy/icon/tools.png"),
            ),
            (
                "legacy/icon/armour",
                include_bytes!("../../assets/legacy/icon/armour.png"),
            ),
            (
                "legacy/icon/mechanisms",
                include_bytes!("../../assets/legacy/icon/mechanisms.png"),
            ),
            (
                "legacy/icon/transport",
                include_bytes!("../../assets/legacy/icon/transport.png"),
            ),
            (
                "legacy/icon/brewing",
                include_bytes!("../../assets/legacy/icon/brewing.png"),
            ),
            (
                "legacy/icon/misc",
                include_bytes!("../../assets/legacy/icon/misc.png"),
            ),
            (
                "legacy/icon/search",
                include_bytes!("../../assets/legacy/icon/search.png"),
            ),
            (
                "legacy/widget/scroll_left",
                include_bytes!("../../assets/legacy/widget/scroll_left.png"),
            ),
            (
                "legacy/widget/scroll_right",
                include_bytes!("../../assets/legacy/widget/scroll_right.png"),
            ),
            (
                "legacy/widget/scroll_up",
                include_bytes!("../../assets/legacy/widget/scroll_up.png"),
            ),
            (
                "legacy/widget/scroll_down",
                include_bytes!("../../assets/legacy/widget/scroll_down.png"),
            ),
            (
                "shulkds/logo_dualscreen",
                include_bytes!("../../assets/shulkds/logo_dualscreen.png"),
            ),
            (
                "shulkds/logo_dualscreen_dev",
                include_bytes!("../../assets/shulkds/logo_dualscreen_dev.png"),
            ),
            (
                "shulkds/server_logo",
                include_bytes!("../../assets/shulkds/server_logo.png"),
            ),
            (
                "shulkds/featured_server_icon",
                include_bytes!("../../assets/shulkds/featured_server_icon.png"),
            ),
            (
                "shulkds/logo_loading",
                include_bytes!("../../assets/shulkds/logo_loading.png"),
            ),
            (
                "shulkds/virtual_mouse",
                include_bytes!("../../assets/shulkds/virtual_mouse.png"),
            ),
            (
                "shulkds/icon_settings",
                include_bytes!("../../assets/shulkds/icon_settings.png"),
            ),
            // Dedicated crisp dark-mode Legacy4J UI sprites.
            (
                "legacy_dark/tiles/panel",
                include_bytes!("../../assets/legacy_dark/tiles/panel.png"),
            ),
            (
                "legacy_dark/tiles/small_panel",
                include_bytes!("../../assets/legacy_dark/tiles/small_panel.png"),
            ),
            (
                "legacy_dark/tiles/creative_panel",
                include_bytes!("../../assets/legacy_dark/tiles/creative_panel.png"),
            ),
            (
                "legacy_dark/tiles/high_tab_left",
                include_bytes!("../../assets/legacy_dark/tiles/high_tab_left.png"),
            ),
            (
                "legacy_dark/tiles/high_tab_middle",
                include_bytes!("../../assets/legacy_dark/tiles/high_tab_middle.png"),
            ),
            (
                "legacy_dark/tiles/high_tab_right",
                include_bytes!("../../assets/legacy_dark/tiles/high_tab_right.png"),
            ),
            (
                "legacy_dark/tiles/low_tab",
                include_bytes!("../../assets/legacy_dark/tiles/low_tab.png"),
            ),
            (
                "legacy_dark/tiles/panel_recess",
                include_bytes!("../../assets/legacy_dark/tiles/panel_recess.png"),
            ),
            (
                "legacy_dark/tiles/square_recessed_panel",
                include_bytes!("../../assets/legacy_dark/tiles/square_recessed_panel.png"),
            ),
            (
                "legacy_dark/tiles/entity_panel",
                include_bytes!("../../assets/legacy_dark/tiles/entity_panel.png"),
            ),
            (
                "legacy_dark/tiles/square_entity_panel",
                include_bytes!("../../assets/legacy_dark/tiles/square_entity_panel.png"),
            ),
            (
                "legacy_dark/container/icon_holder",
                include_bytes!("../../assets/legacy_dark/container/icon_holder.png"),
            ),
            (
                "legacy_dark/container/sizeable_icon_holder",
                include_bytes!("../../assets/legacy_dark/container/sizeable_icon_holder.png"),
            ),
            (
                "legacy_dark/container/gray_icon_holder",
                include_bytes!("../../assets/legacy_dark/container/gray_icon_holder.png"),
            ),
            (
                "legacy_dark/container/red_icon_holder",
                include_bytes!("../../assets/legacy_dark/container/red_icon_holder.png"),
            ),
            (
                "legacy_dark/container/crafter_slot",
                include_bytes!("../../assets/legacy_dark/container/crafter_slot.png"),
            ),
            (
                "legacy_dark/container/disabled_crafter_slot",
                include_bytes!("../../assets/legacy_dark/container/disabled_crafter_slot.png"),
            ),
            (
                "legacy_dark/container/non_interactive_result_slot",
                include_bytes!("../../assets/legacy_dark/container/non_interactive_result_slot.png"),
            ),
            (
                "legacy_dark/container/brewing_slots",
                include_bytes!("../../assets/legacy_dark/container/brewing_slots.png"),
            ),
            (
                "legacy_dark/container/brewing_coil_flame",
                include_bytes!("../../assets/legacy_dark/container/brewing_coil_flame.png"),
            ),
            (
                "legacy_dark/container/crafting_selection",
                include_bytes!("../../assets/legacy_dark/container/crafting_selection.png"),
            ),
            (
                "legacy_dark/container/crafting_2_slots_selection",
                include_bytes!("../../assets/legacy_dark/container/crafting_2_slots_selection.png"),
            ),
            (
                "legacy_dark/container/head_slot",
                include_bytes!("../../assets/legacy_dark/container/head_slot.png"),
            ),
            (
                "legacy_dark/container/armor_slot",
                include_bytes!("../../assets/legacy_dark/container/armor_slot.png"),
            ),
            (
                "legacy_dark/container/legs_slot",
                include_bytes!("../../assets/legacy_dark/container/legs_slot.png"),
            ),
            (
                "legacy_dark/container/feet_slot",
                include_bytes!("../../assets/legacy_dark/container/feet_slot.png"),
            ),
            (
                "legacy_dark/container/shield_slot",
                include_bytes!("../../assets/legacy_dark/container/shield_slot.png"),
            ),
            (
                "legacy_dark/container/chest_slot",
                include_bytes!("../../assets/legacy_dark/container/chest_slot.png"),
            ),
            (
                "legacy_dark/container/saddle_slot",
                include_bytes!("../../assets/legacy_dark/container/saddle_slot.png"),
            ),
            (
                "legacy_dark/container/llama_armor_slot",
                include_bytes!("../../assets/legacy_dark/container/llama_armor_slot.png"),
            ),
            (
                "legacy_dark/container/enchanting_slot",
                include_bytes!("../../assets/legacy_dark/container/enchanting_slot.png"),
            ),
            (
                "legacy_dark/container/brewing_fuel_slot",
                include_bytes!("../../assets/legacy_dark/container/brewing_fuel_slot.png"),
            ),
            (
                "legacy_dark/container/arrow",
                include_bytes!("../../assets/legacy_dark/container/arrow.png"),
            ),
            (
                "legacy_dark/container/small_arrow",
                include_bytes!("../../assets/legacy_dark/container/small_arrow.png"),
            ),
            (
                "legacy_dark/container/lit",
                include_bytes!("../../assets/legacy_dark/container/lit.png"),
            ),
            (
                "legacy_dark/container/combiner_plus",
                include_bytes!("../../assets/legacy_dark/container/combiner_plus.png"),
            ),
        ];
        for &(name, bytes) in legacy_sprites {
            if let Ok((w, h, rgba)) = decode_bytes(bytes) {
                images.push((name.into(), w, h, rgba));
            }
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shulkds_dimension_sprites_bake_opaque_14x14_grids() {
        assert!(shulkds_dimension_sprites(&[]).is_empty());

        let solid = |r: u8, g: u8, b: u8| -> Vec<u8> {
            std::iter::repeat_n([r, g, b, 255], 16 * 16)
                .flatten()
                .collect()
        };
        let images = vec![
            (
                "block/grass_block_side".to_owned(),
                16,
                16,
                solid(112, 82, 56),
            ),
            ("block/netherrack".to_owned(), 16, 16, solid(104, 42, 42)),
            ("block/end_stone".to_owned(), 16, 16, solid(218, 214, 158)),
        ];
        let baked = shulkds_dimension_sprites(&images);
        assert_eq!(baked.len(), 3);
        let expected_names = [
            "shulkds/dim_overworld",
            "shulkds/dim_nether",
            "shulkds/dim_end",
        ];
        for (idx, (name, w, h, pixels)) in baked.iter().enumerate() {
            assert_eq!(name, expected_names[idx]);
            assert_eq!((*w, *h), (14, 14));
            assert_eq!(pixels.len(), 14 * 14 * 4);
            assert!(pixels.chunks_exact(4).all(|px| px[3] == 255));
        }
    }

    #[test]
    fn shulkds_classic_button_highlighted_tints_stone_and_preserves_black() {
        let src = [
            0, 0, 0, 255, // black border
            111, 111, 111, 255, // grey stone body
            170, 170, 170, 255, // light bevel
            0, 0, 0, 0, // transparent
        ];
        let tinted = shulkds_classic_button_highlighted(&src);
        assert_eq!(&tinted[0..4], &[0, 0, 0, 255]);
        assert!(tinted[6] > tinted[5] && tinted[5] > tinted[4]);
        assert!(tinted[10] > tinted[9] && tinted[9] > tinted[8]);
        assert_eq!(&tinted[12..16], &[0, 0, 0, 0]);
    }

    #[test]
    fn shulkds_option_previews_all_decode_at_exact_512x288() {
        let expected_bytes = (SHULKDS_OPTION_PREVIEW_W * SHULKDS_OPTION_PREVIEW_H * 4) as usize;
        assert_eq!(SHULKDS_OPTION_PREVIEW_KEYS.len(), 59);
        let mut total_frames = 0usize;
        for &key in SHULKDS_OPTION_PREVIEW_KEYS {
            let frames = shulkds_option_preview_frames(key);
            assert!(
                frames.len() >= 2,
                "preview '{key}' should include at least 2 variations"
            );
            assert!(shulkds_option_preview_has_fade(key));
            for frame in frames {
                assert!(!frame.label.is_empty(), "empty label in preview '{key}'");
                let rgba = shulkds_option_preview_frame_rgba(frame).unwrap_or_else(|| {
                    panic!(
                        "preview '{key}' frame '{}' did not decode at 512x288",
                        frame.label
                    )
                });
                assert_eq!(rgba.len(), expected_bytes);
                total_frames += 1;
            }
        }
        assert_eq!(total_frames, 160);
        assert!(shulkds_option_preview_frames("nonexistent_key").is_empty());
        assert!(!shulkds_option_preview_has_fade("nonexistent_key"));
        assert!(shulkds_option_preview_rgba("nonexistent_key").is_none());
    }
}
