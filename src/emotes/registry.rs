//! Embedded + custom emote registry and per-match quantized `OwnedBitGrid` cache.

use super::quantize::{
    composite_centered, hud_scale_for_height, nearest_index, palette_hash, quantize_rgba,
    resize_rgba, rotate_90, upscale_nearest_indexed,
};
use crate::wa::bitgrid::OwnedBitGrid;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

pub const THOUGHT_FRAME_W: usize = 55;
pub const THOUGHT_FRAME_H: usize = 55;
pub const THOUGHT_FRAME_COUNT: usize = 29;
pub const THOUGHT_HOLD_FRAME: usize = 17;
pub const THOUGHT_BURST_START: usize = 22;

#[derive(Debug, Clone)]
pub struct EmoteDef {
    pub id: usize,
    pub name: String,
    pub rgba_24: Vec<u8>, // 24x24 RGBA
}

pub struct EmoteRegistry {
    pub emotes: Vec<EmoteDef>,
    by_name: HashMap<String, usize>,
    pub thought_strip_rgba: Vec<u8>,
    pub thought_frames: usize,
    pub mini_bubble_rgba: Vec<u8>, // 16x16
    pub tomato_splat_rgba: Vec<u8>, // 32x32
    pub worm_icon_rgba: Vec<u8>,    // 12x12
}

fn decode_png(bytes: &[u8]) -> Result<(usize, usize, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| format!("png header: {e}"))?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("png frame: {e}"))?;
    let raw = &buf[..info.buffer_size()];
    let (w, h) = (info.width as usize, info.height as usize);
    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in raw.chunks_exact(3) {
                out.extend_from_slice(&[chunk[0], chunk[1], chunk[2], 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(w * h * 4);
            for chunk in raw.chunks_exact(2) {
                out.extend_from_slice(&[chunk[0], chunk[0], chunk[0], chunk[1]]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(w * h * 4);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        other => return Err(format!("unsupported png color type: {other:?}")),
    };
    Ok((w, h, rgba))
}

const BUNDLED_EMOTES: &[(&str, &[u8])] = &[
    ("trollface", include_bytes!("../../assets/emotes/trollface.png")),
    ("eyes", include_bytes!("../../assets/emotes/eyes.png")),
    ("moai", include_bytes!("../../assets/emotes/moai.png")),
    ("tomato", include_bytes!("../../assets/emotes/tomato.png")),
    ("confetti", include_bytes!("../../assets/emotes/confetti.png")),
    ("fah", include_bytes!("../../assets/emotes/fah.png")),
    ("smile", include_bytes!("../../assets/emotes/smile.png")),
    ("laugh", include_bytes!("../../assets/emotes/laugh.png")),
    ("cry", include_bytes!("../../assets/emotes/cry.png")),
    ("angry", include_bytes!("../../assets/emotes/angry.png")),
    ("skull", include_bytes!("../../assets/emotes/skull.png")),
    ("clown", include_bytes!("../../assets/emotes/clown.png")),
    ("pog", include_bytes!("../../assets/emotes/pog.png")),
    ("sweat", include_bytes!("../../assets/emotes/sweat.png")),
    ("fire", include_bytes!("../../assets/emotes/fire.png")),
    ("heart", include_bytes!("../../assets/emotes/heart.png")),
    ("thumbsup", include_bytes!("../../assets/emotes/thumbsup.png")),
    ("gg", include_bytes!("../../assets/emotes/gg.png")),
    ("rip", include_bytes!("../../assets/emotes/rip.png")),
    ("100", include_bytes!("../../assets/emotes/100.png")),
    ("salt", include_bytes!("../../assets/emotes/salt.png")),
    ("thinking", include_bytes!("../../assets/emotes/thinking.png")),
    ("anger", include_bytes!("../../assets/emotes/anger.png")),
    ("question", include_bytes!("../../assets/emotes/question.png")),
    ("woozy_face", include_bytes!("../../assets/emotes/woozy_face.png")),
    ("cold_face", include_bytes!("../../assets/emotes/cold_face.png")),
    ("face_with_raised_eyebrow", include_bytes!("../../assets/emotes/face_with_raised_eyebrow.png")),
    ("nerd", include_bytes!("../../assets/emotes/nerd.png")),
    ("robot", include_bytes!("../../assets/emotes/robot.png")),
    ("handshake", include_bytes!("../../assets/emotes/handshake.png")),
    ("v", include_bytes!("../../assets/emotes/v.png")),
    ("speaking_head", include_bytes!("../../assets/emotes/speaking_head.png")),
    ("smirk", include_bytes!("../../assets/emotes/smirk.png")),
    ("pinched_fingers", include_bytes!("../../assets/emotes/pinched_fingers.png")),
    ("cat", include_bytes!("../../assets/emotes/cat.png")),
];

const THOUGHT_PNG: &[u8] = include_bytes!("../../assets/thought_bubble.png");
const MINI_BUBBLE_PNG: &[u8] = include_bytes!("../../assets/mini_bubble.png");
const TOMATO_SPLAT_PNG: &[u8] = include_bytes!("../../assets/tomato_splat.png");
const WORM_ICON_PNG: &[u8] = include_bytes!("../../assets/worm_icon.png");

impl EmoteRegistry {
    pub fn load(load_custom: bool) -> Self {
        let mut emotes = Vec::new();
        let mut by_name = HashMap::new();

        for &(name, bytes) in BUNDLED_EMOTES {
            if let Ok((w, h, rgba)) = decode_png(bytes) {
                let rgba_24 = resize_rgba(&rgba, w, h, 24, 24);
                let id = emotes.len();
                by_name.insert(name.to_string(), id);
                emotes.push(EmoteDef {
                    id,
                    name: name.to_string(),
                    rgba_24,
                });
            }
        }

        if load_custom {
            let dir = crate::paths::custom_emotes_dir();
            if let Ok(entries) = std::fs::read_dir(dir) {
                let mut paths: Vec<_> = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.extension()
                            .and_then(|s| s.to_str())
                            .is_some_and(|s| s.eq_ignore_ascii_case("png"))
                    })
                    .collect();
                paths.sort();
                for path in paths {
                    let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                        continue;
                    };
                    let clean: String = stem
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .map(|c| c.to_ascii_lowercase())
                        .collect();
                    if clean.is_empty() || clean.len() > 24 {
                        continue;
                    }
                    let Ok(bytes) = std::fs::read(&path) else {
                        continue;
                    };
                    let Ok((w, h, rgba)) = decode_png(&bytes) else {
                        crate::log::log_error(&format!("custom emote failed to decode: {}", path.display()));
                        continue;
                    };
                    if w == 0 || h == 0 || w > 512 || h > 512 {
                        continue;
                    }
                    let rgba_24 = resize_rgba(&rgba, w, h, 24, 24);
                    if let Some(&existing_id) = by_name.get(&clean) {
                        emotes[existing_id].rgba_24 = rgba_24;
                    } else {
                        let id = emotes.len();
                        by_name.insert(clean.clone(), id);
                        emotes.push(EmoteDef {
                            id,
                            name: clean,
                            rgba_24,
                        });
                    }
                }
            }
        }

        let (_, th, thought_strip_rgba) =
            decode_png(THOUGHT_PNG).unwrap_or((THOUGHT_FRAME_W, THOUGHT_FRAME_H, vec![0u8; THOUGHT_FRAME_W * THOUGHT_FRAME_H * 4]));
        let thought_frames = (th / THOUGHT_FRAME_H).max(1);
        let (_, _, mini_bubble_rgba) =
            decode_png(MINI_BUBBLE_PNG).unwrap_or((16, 16, vec![0u8; 16 * 16 * 4]));
        let (_, _, tomato_splat_rgba) =
            decode_png(TOMATO_SPLAT_PNG).unwrap_or((32, 32, vec![0u8; 32 * 32 * 4]));
        let (_, _, worm_icon_rgba) =
            decode_png(WORM_ICON_PNG).unwrap_or((12, 12, vec![0u8; 12 * 12 * 4]));

        Self {
            emotes,
            by_name,
            thought_strip_rgba,
            thought_frames,
            mini_bubble_rgba,
            tomato_splat_rgba,
            worm_icon_rgba,
        }
    }

    pub fn find_id(&self, name: &str) -> Option<usize> {
        let lower = name.to_ascii_lowercase();
        if let Some(&id) = self.by_name.get(&lower) {
            return Some(id);
        }
        let alias = match lower.as_str() {
            "fahh" | "fahhh" => "fah",
            "moyai" | "tiki" | "vine" | "boom" => "moai",
            "woozy" => "woozy_face",
            "cold" => "cold_face",
            "eyebrow" | "sus" => "face_with_raised_eyebrow",
            "peace" => "v",
            "speaking" | "yapping" => "speaking_head",
            "pinched" | "italian" => "pinched_fingers",
            "laughing_cat" => "cat",
            _ => return None,
        };
        self.by_name.get(alias).copied()
    }

    pub fn get(&self, id: usize) -> Option<&EmoteDef> {
        self.emotes.get(id)
    }

    pub fn suggest(&self, prefix: &str, limit: usize) -> Vec<&EmoteDef> {
        let p = prefix.to_ascii_lowercase();
        let mut exact_prefix: Vec<&EmoteDef> = self
            .emotes
            .iter()
            .filter(|e| e.name.starts_with(&p))
            .collect();
        if exact_prefix.len() < limit && !p.is_empty() {
            for e in &self.emotes {
                if !e.name.starts_with(&p) && e.name.contains(&p) {
                    exact_prefix.push(e);
                    if exact_prefix.len() >= limit {
                        break;
                    }
                }
            }
        }
        exact_prefix.truncate(limit);
        exact_prefix
    }
}

static REGISTRY: OnceLock<EmoteRegistry> = OnceLock::new();

pub fn registry() -> &'static EmoteRegistry {
    REGISTRY.get_or_init(|| {
        let load_custom = crate::config::get().custom_emotes;
        EmoteRegistry::load(load_custom)
    })
}

/// UI colors matched against the live WA match palette.
#[derive(Debug, Clone, Copy)]
pub struct UiPalette {
    pub bg_dark: u8,
    pub bg_panel: u8,
    pub border: u8,
    pub accent: u8,
    pub tab_active: u8,
    pub tab_idle: u8,
    pub danger: u8,
    pub success: u8,
    pub text_white: u8,
    pub text_dim: u8,
    pub confetti: [u8; 6],
    pub tomato_juice: u8,
}

pub struct EmoteBitGrids {
    pub world_24: OwnedBitGrid,
    pub hud_icon: OwnedBitGrid, // 24*hud_scale x 24*hud_scale nearest-upscaled
    pub thought_18: OwnedBitGrid,
    pub chat_12: Vec<u8>, // 12x12 indexed
    pub chat_16: Vec<u8>, // 16x16 indexed
    #[allow(dead_code)]
    pub chat_think_12: Vec<u8>, // 12x12 mini bubble + emote
    #[allow(dead_code)]
    pub chat_think_16: Vec<u8>, // 16x16 mini bubble + emote
}

/// Per-match palette-quantized sprite cache. Freshly allocated whenever the
/// match palette or HUD scale changes (so WormBench's pointer-keyed GPU raster
/// cache never displays stale textures from a previous round).
pub struct MatchPaletteCache {
    pub palette_hash: u64,
    pub bitgrid_vtable: usize,
    pub hud_scale: usize,
    pub emotes: Vec<EmoteBitGrids>,
    pub thought_frames: Vec<OwnedBitGrid>, // 55x55 each
    pub tomato_spin: [OwnedBitGrid; 4],    // 20x20 rotated 0/90/180/270
    pub tomato_splat: OwnedBitGrid,        // 32x32
    pub worm_icon: OwnedBitGrid,           // 12*hud_scale x 12*hud_scale
    pub droplet: OwnedBitGrid,             // 4x4 red tomato juice
    pub confetti_bits: [OwnedBitGrid; 6],  // 6x4 colorful confetti flakes
    pub ui: UiPalette,
}

impl MatchPaletteCache {
    pub fn build(
        palette: &[[u8; 3]; 256],
        bitgrid_vtable: usize,
        hud_scale: usize,
        dither: bool,
    ) -> Self {
        let reg = registry();
        let ph = palette_hash(palette);
        let hs = hud_scale.clamp(1, 3);

        let ui = UiPalette {
            bg_dark: nearest_index(palette, 18, 22, 34),
            bg_panel: nearest_index(palette, 32, 38, 56),
            border: nearest_index(palette, 118, 146, 200),
            accent: nearest_index(palette, 250, 210, 60),
            tab_active: nearest_index(palette, 58, 112, 198),
            tab_idle: nearest_index(palette, 48, 56, 78),
            danger: nearest_index(palette, 220, 48, 42),
            success: nearest_index(palette, 52, 186, 82),
            text_white: nearest_index(palette, 250, 250, 255),
            text_dim: nearest_index(palette, 145, 152, 170),
            confetti: [
                nearest_index(palette, 248, 58, 58),
                nearest_index(palette, 252, 214, 48),
                nearest_index(palette, 58, 212, 92),
                nearest_index(palette, 58, 168, 252),
                nearest_index(palette, 248, 98, 212),
                nearest_index(palette, 252, 138, 38),
            ],
            tomato_juice: nearest_index(palette, 225, 32, 24),
        };

        let mini_12 = resize_rgba(&reg.mini_bubble_rgba, 16, 16, 12, 12);
        let mini_16 = reg.mini_bubble_rgba.clone();

        let mut emotes = Vec::with_capacity(reg.emotes.len());
        for em in &reg.emotes {
            let idx_24 = quantize_rgba(&em.rgba_24, 24, 24, palette, dither);
            let world_24 = OwnedBitGrid::new(bitgrid_vtable, 24, 24, &idx_24);
            let hud_px = upscale_nearest_indexed(&idx_24, 24, 24, hs);
            let hud_icon = OwnedBitGrid::new(bitgrid_vtable, 24 * hs, 24 * hs, &hud_px);

            let rgba_18 = resize_rgba(&em.rgba_24, 24, 24, 18, 18);
            let idx_18 = quantize_rgba(&rgba_18, 18, 18, palette, dither);
            let thought_18 = OwnedBitGrid::new(bitgrid_vtable, 18, 18, &idx_18);

            let rgba_12 = resize_rgba(&em.rgba_24, 24, 24, 12, 12);
            let chat_12 = quantize_rgba(&rgba_12, 12, 12, palette, false);

            let rgba_16 = resize_rgba(&em.rgba_24, 24, 24, 16, 16);
            let chat_16 = quantize_rgba(&rgba_16, 16, 16, palette, false);

            // Mini thinking bubble with emote inside for chat :t_emote:
            let tiny_8 = resize_rgba(&em.rgba_24, 24, 24, 8, 8);
            let comp_12 = composite_centered(&mini_12, 12, 12, &tiny_8, 8, 8, 2, 1);
            let chat_think_12 = quantize_rgba(&comp_12, 12, 12, palette, false);

            let tiny_10 = resize_rgba(&em.rgba_24, 24, 24, 10, 10);
            let comp_16 = composite_centered(&mini_16, 16, 16, &tiny_10, 10, 10, 3, 1);
            let chat_think_16 = quantize_rgba(&comp_16, 16, 16, palette, false);

            emotes.push(EmoteBitGrids {
                world_24,
                hud_icon,
                thought_18,
                chat_12,
                chat_16,
                chat_think_12,
                chat_think_16,
            });
        }

        // Thought bubble frames (55x55 each)
        let mut thought_frames = Vec::with_capacity(reg.thought_frames);
        let frame_bytes = THOUGHT_FRAME_W * THOUGHT_FRAME_H * 4;
        for f in 0..reg.thought_frames {
            let start = f * frame_bytes;
            let end = start + frame_bytes;
            let slice = if end <= reg.thought_strip_rgba.len() {
                &reg.thought_strip_rgba[start..end]
            } else {
                continue;
            };
            let idx = quantize_rgba(slice, THOUGHT_FRAME_W, THOUGHT_FRAME_H, palette, false);
            thought_frames.push(OwnedBitGrid::new(
                bitgrid_vtable,
                THOUGHT_FRAME_W,
                THOUGHT_FRAME_H,
                &idx,
            ));
        }

        // Tomato spin frames (20x20, 4 rotations)
        let tomato_rgba_24 = reg
            .find_id("tomato")
            .and_then(|id| reg.get(id))
            .map(|e| e.rgba_24.clone())
            .unwrap_or_else(|| vec![0u8; 24 * 24 * 4]);
        let tomato_20 = resize_rgba(&tomato_rgba_24, 24, 24, 20, 20);
        let tomato_spin = [0, 1, 2, 3].map(|rot| {
            let r = rotate_90(&tomato_20, 20, rot);
            let idx = quantize_rgba(&r, 20, 20, palette, dither);
            OwnedBitGrid::new(bitgrid_vtable, 20, 20, &idx)
        });

        // Tomato splat (32x32)
        let splat_idx = quantize_rgba(&reg.tomato_splat_rgba, 32, 32, palette, dither);
        let tomato_splat = OwnedBitGrid::new(bitgrid_vtable, 32, 32, &splat_idx);

        // Worm header icon (12x12 nearest-upscaled by hud_scale)
        let worm_idx = quantize_rgba(&reg.worm_icon_rgba, 12, 12, palette, false);
        let worm_up = upscale_nearest_indexed(&worm_idx, 12, 12, hs);
        let worm_icon = OwnedBitGrid::new(bitgrid_vtable, 12 * hs, 12 * hs, &worm_up);

        // 4x4 rounded red juice droplet
        let dj = ui.tomato_juice;
        let droplet_px = [
            0, dj, dj, 0,
            dj, dj, dj, dj,
            dj, dj, dj, dj,
            0, dj, dj, 0,
        ];
        let droplet = OwnedBitGrid::new(bitgrid_vtable, 4, 4, &droplet_px);

        // 6x4 colorful confetti flakes
        let confetti_bits = std::array::from_fn(|i| {
            let c = ui.confetti[i];
            let px = vec![c; 6 * 4];
            OwnedBitGrid::new(bitgrid_vtable, 6, 4, &px)
        });

        Self {
            palette_hash: ph,
            bitgrid_vtable,
            hud_scale: hs,
            emotes,
            thought_frames,
            tomato_spin,
            tomato_splat,
            worm_icon,
            droplet,
            confetti_bits,
            ui,
        }
    }
}

static CACHE: Mutex<Option<MatchPaletteCache>> = Mutex::new(None);

/// Clear the match palette cache on match shutdown so stale `BitGrid`s are freed.
pub fn clear_cache() {
    if let Ok(mut g) = CACHE.lock() {
        *g = None;
    }
}

/// Execute `f` with the live `MatchPaletteCache`, rebuilding it if the match palette
/// or `DisplayBitGrid` vtable changed.
///
/// # Safety
/// `display` must point to a valid live WA `DisplayGfx`.
pub unsafe fn with_cache<R>(display: usize, f: impl FnOnce(&MatchPaletteCache) -> R) -> Option<R> {
    if display == 0 {
        return None;
    }
    let layer0 = crate::wa::world::read_u32(display, crate::wa::offsets::DISPLAY_LAYER_0) as usize;
    if layer0 == 0 {
        return None;
    }
    let vtable = *(layer0 as *const usize);
    if vtable == 0 {
        return None;
    }
    let pal_ptr = (display + crate::wa::offsets::DISPLAY_PALETTE_ENTRIES) as *const u8;
    let mut palette = [[0u8; 3]; 256];
    for (i, entry) in palette.iter_mut().enumerate() {
        let p = pal_ptr.add(i * 4);
        entry[0] = *p;
        entry[1] = *p.add(1);
        entry[2] = *p.add(2);
    }
    let sh = crate::wa::world::read_i32(display, crate::wa::offsets::DISPLAY_HEIGHT);
    let hud_scale = hud_scale_for_height(sh);
    let ph = palette_hash(&palette);
    let dither = crate::config::get().dither;

    let mut guard = CACHE.lock().ok()?;
    let needs_rebuild = match guard.as_ref() {
        Some(c) => c.palette_hash != ph || c.bitgrid_vtable != vtable || c.hud_scale != hud_scale,
        None => true,
    };
    if needs_rebuild {
        *guard = Some(MatchPaletteCache::build(&palette, vtable, hud_scale, dither));
    }
    guard.as_ref().map(f)
}
