//! Perceptual RGB palette quantizer for WA's 8-bit indexed sprites.
//!
//! Index `0` is ALWAYS reserved for transparency in WA `DisplayBitGrid` blits:
//! - pixels with `alpha < 128` map to `0`
//! - pixels with `alpha >= 128` map to the nearest palette entry in `1..=255`.

const BAYER_2X2: [[i32; 2]; 2] = [[-6, 6], [10, -2]];

#[inline]
pub fn rgb_dist_sq(r1: i32, g1: i32, b1: i32, r2: i32, g2: i32, b2: i32) -> i32 {
    let dr = r1 - r2;
    let dg = g1 - g2;
    let db = b1 - b2;
    2 * dr * dr + 4 * dg * dg + 3 * db * db
}

pub fn nearest_index(palette: &[[u8; 3]; 256], r: u8, g: u8, b: u8) -> u8 {
    let (ri, gi, bi) = (r as i32, g as i32, b as i32);
    let mut best_idx = 1u8;
    let mut best_dist = i32::MAX;
    for i in 1..=255usize {
        let [pr, pg, pb] = palette[i];
        let d = rgb_dist_sq(ri, gi, bi, pr as i32, pg as i32, pb as i32);
        if d < best_dist {
            best_dist = d;
            best_idx = i as u8;
            if d == 0 {
                break;
            }
        }
    }
    best_idx
}

pub fn quantize_rgba(
    rgba: &[u8],
    w: usize,
    h: usize,
    palette: &[[u8; 3]; 256],
    dither: bool,
) -> Vec<u8> {
    let mut out = vec![0u8; w * h];
    for y in 0..h {
        for x in 0..w {
            let p = (y * w + x) * 4;
            let a = rgba[p + 3];
            if a < 128 {
                out[y * w + x] = 0;
                continue;
            }
            let bias = if dither { BAYER_2X2[y & 1][x & 1] } else { 0 };
            let r = (rgba[p] as i32 + bias).clamp(0, 255) as u8;
            let g = (rgba[p + 1] as i32 + bias).clamp(0, 255) as u8;
            let b = (rgba[p + 2] as i32 + bias).clamp(0, 255) as u8;
            out[y * w + x] = nearest_index(palette, r, g, b);
        }
    }
    out
}

/// Resize RGBA image using area-averaging for clean downscales (or nearest for upscales).
pub fn resize_rgba(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    if sw == dw && sh == dh {
        return src.to_vec();
    }
    let mut out = vec![0u8; dw * dh * 4];
    for dy in 0..dh {
        let sy0 = dy as f32 * sh as f32 / dh as f32;
        let sy1 = ((dy + 1) as f32 * sh as f32 / dh as f32).max(sy0 + 1.0);
        let y0 = (sy0.floor() as usize).min(sh.saturating_sub(1));
        let y1 = (sy1.ceil() as usize).min(sh);
        for dx in 0..dw {
            let sx0 = dx as f32 * sw as f32 / dw as f32;
            let sx1 = ((dx + 1) as f32 * sw as f32 / dw as f32).max(sx0 + 1.0);
            let x0 = (sx0.floor() as usize).min(sw.saturating_sub(1));
            let x1 = (sx1.ceil() as usize).min(sw);
            let mut r = 0.0f32;
            let mut g = 0.0f32;
            let mut b = 0.0f32;
            let mut a = 0.0f32;
            let mut cnt = 0.0f32;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = (sy * sw + sx) * 4;
                    let pa = src[p + 3] as f32 / 255.0;
                    r += src[p] as f32 * pa;
                    g += src[p + 1] as f32 * pa;
                    b += src[p + 2] as f32 * pa;
                    a += pa;
                    cnt += 1.0;
                }
            }
            let dp = (dy * dw + dx) * 4;
            let avg_a = if cnt > 0.0 { a / cnt } else { 0.0 };
            if a > 0.001 && avg_a >= 0.38 {
                out[dp] = (r / a).clamp(0.0, 255.0) as u8;
                out[dp + 1] = (g / a).clamp(0.0, 255.0) as u8;
                out[dp + 2] = (b / a).clamp(0.0, 255.0) as u8;
                out[dp + 3] = 255;
            }
        }
    }
    out
}

/// Composite `fg` centered over `bg` (RGBA, both `w x h`, or `fg` centered inside `bg`).
pub fn composite_centered(
    bg: &[u8],
    bw: usize,
    bh: usize,
    fg: &[u8],
    fw: usize,
    fh: usize,
    ox: i32,
    oy: i32,
) -> Vec<u8> {
    let mut out = bg.to_vec();
    for fy in 0..fh {
        let dy = oy + fy as i32;
        if dy < 0 || dy >= bh as i32 {
            continue;
        }
        for fx in 0..fw {
            let dx = ox + fx as i32;
            if dx < 0 || dx >= bw as i32 {
                continue;
            }
            let sp = (fy * fw + fx) * 4;
            let sa = fg[sp + 3];
            if sa < 128 {
                continue;
            }
            let dp = (dy as usize * bw + dx as usize) * 4;
            out[dp] = fg[sp];
            out[dp + 1] = fg[sp + 1];
            out[dp + 2] = fg[sp + 2];
            out[dp + 3] = 255;
        }
    }
    out
}

/// Rotate a square RGBA sprite by multiples of 90 degrees clockwise (`rot = 0..4`).
pub fn rotate_90(src: &[u8], size: usize, rot: usize) -> Vec<u8> {
    let mut out = vec![0u8; size * size * 4];
    let r = rot & 3;
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = match r {
                0 => (x, y),
                1 => (size - 1 - y, x),
                2 => (size - 1 - x, size - 1 - y),
                _ => (y, size - 1 - x),
            };
            let sp = (y * size + x) * 4;
            let dp = (dy * size + dx) * 4;
            out[dp..dp + 4].copy_from_slice(&src[sp..sp + 4]);
        }
    }
    out
}

/// Compute integer HUD UI scale from the active WA display height.
/// 480p–720p -> 1x, 900p–1440p -> 2x, 1600p+ (4K 2160p) -> 3x.
pub fn hud_scale_for_height(sh: i32) -> usize {
    if sh > 1600 {
        3
    } else if sh >= 900 {
        2
    } else {
        1
    }
}

/// Crisp nearest-neighbor integer upscale for an 8-bit indexed sprite.
pub fn upscale_nearest_indexed(src: &[u8], sw: usize, sh: usize, scale: usize) -> Vec<u8> {
    if scale <= 1 {
        return src.to_vec();
    }
    let dw = sw * scale;
    let dh = sh * scale;
    let mut out = vec![0u8; dw * dh];
    for sy in 0..sh {
        for sx in 0..sw {
            let px = src[sy * sw + sx];
            if px == 0 {
                continue;
            }
            for dy in 0..scale {
                let row = (sy * scale + dy) * dw + sx * scale;
                out[row..row + scale].fill(px);
            }
        }
    }
    out
}

/// Compute a fast FNV-1a hash of the live 256-color RGB palette.
pub fn palette_hash(palette: &[[u8; 3]; 256]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for entry in palette {
        for &b in entry {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_maps_to_zero_and_opaque_never_maps_to_zero() {
        let mut pal = [[0u8; 3]; 256];
        pal[0] = [255, 0, 255]; // exact match that MUST be skipped for opaque pixels
        pal[1] = [0, 0, 0];
        pal[2] = [255, 255, 255];
        pal[3] = [230, 30, 30];
        let rgba = [
            255, 0, 255, 0,   // transparent
            255, 0, 255, 100, // alpha < 128 -> transparent
            255, 0, 255, 255, // opaque -> must NOT pick 0!
            225, 35, 35, 255, // opaque red -> should pick 3
            250, 250, 250, 255, // opaque white -> should pick 2
            10, 10, 10, 255,  // opaque black -> should pick 1
        ];
        let idx = quantize_rgba(&rgba, 6, 1, &pal, false);
        assert_eq!(idx[0], 0);
        assert_eq!(idx[1], 0);
        assert_ne!(idx[2], 0);
        assert_eq!(idx[3], 3);
        assert_eq!(idx[4], 2);
        assert_eq!(idx[5], 1);
    }

    #[test]
    fn hud_scale_and_nearest_upscale_behave_cleanly() {
        assert_eq!(hud_scale_for_height(480), 1);
        assert_eq!(hud_scale_for_height(600), 1);
        assert_eq!(hud_scale_for_height(720), 1);
        assert_eq!(hud_scale_for_height(900), 2);
        assert_eq!(hud_scale_for_height(1080), 2);
        assert_eq!(hud_scale_for_height(1440), 2);
        assert_eq!(hud_scale_for_height(2160), 3);

        let src = [1u8, 0, 2, 3];
        assert_eq!(upscale_nearest_indexed(&src, 2, 2, 1), src);
        assert_eq!(
            upscale_nearest_indexed(&src, 2, 2, 2),
            vec![
                1, 1, 0, 0,
                1, 1, 0, 0,
                2, 2, 3, 3,
                2, 2, 3, 3,
            ]
        );
    }

    #[test]
    fn rotate_90_four_times_is_identity() {
        let mut src = vec![0u8; 4 * 4 * 4];
        src[0..4].copy_from_slice(&[255, 0, 0, 255]);
        let r1 = rotate_90(&src, 4, 1);
        let r2 = rotate_90(&src, 4, 2);
        let r3 = rotate_90(&src, 4, 3);
        let r4 = rotate_90(&r1, 4, 3);
        assert_eq!(r4, src);
        assert_ne!(r1, src);
        assert_ne!(r2, src);
        assert_ne!(r3, src);
    }
}
