//! Owned WA 8-bit `DisplayBitGrid` wrapper and direct pixel blitter.

use super::offsets::*;

/// Matches WA 3.8.1 `DisplayBitGrid` layout (`0x2C` bytes).
#[repr(C)]
pub struct RawBitGrid {
    pub vtable: usize,
    pub external_buffer: u32,
    pub data: *mut u8,
    pub bpp: u32,
    pub stride: u32,
    pub width: u32,
    pub height: u32,
    pub clip_l: i32,
    pub clip_t: i32,
    pub clip_r: i32,
    pub clip_b: i32,
}

/// Rust-owned `DisplayBitGrid` + pixel buffer.
/// Boxed so its address stays stable for WA's `RenderQueue` and WormBench's
/// pointer-keyed GPU raster cache for the entire lifetime of a match.
pub struct OwnedBitGrid {
    grid: Box<RawBitGrid>,
    pixels: Box<[u8]>,
    pub width: i32,
    pub height: i32,
}

// Safety: OwnedBitGrid is only read by WA's render thread; allocation/drop happens
// on that same thread (inside match setup / shutdown).
unsafe impl Send for OwnedBitGrid {}
unsafe impl Sync for OwnedBitGrid {}

impl OwnedBitGrid {
    pub fn new(vtable: usize, width: usize, height: usize, indexed: &[u8]) -> Self {
        debug_assert_eq!(indexed.len(), width * height);
        let stride = (width + 3) & !3;
        let mut buf = vec![0u8; stride * height + 16].into_boxed_slice();
        for y in 0..height {
            let src = &indexed[y * width..(y + 1) * width];
            let dst = &mut buf[y * stride..y * stride + width];
            dst.copy_from_slice(src);
        }
        let data_ptr = buf.as_mut_ptr();
        let grid = Box::new(RawBitGrid {
            vtable,
            external_buffer: 1,
            data: data_ptr,
            bpp: 8,
            stride: stride as u32,
            width: width as u32,
            height: height as u32,
            clip_l: 0,
            clip_t: 0,
            clip_r: width as i32,
            clip_b: height as i32,
        });
        Self {
            grid,
            pixels: buf,
            width: width as i32,
            height: height as i32,
        }
    }

    pub fn raw_ptr(&self) -> usize {
        (&*self.grid) as *const RawBitGrid as usize
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn stride(&self) -> usize {
        self.grid.stride as usize
    }

    pub fn copy_to_vec(&self) -> Vec<u8> {
        let w = self.width as usize;
        let h = self.height as usize;
        let s = self.stride();
        let mut out = vec![0u8; w * h];
        for y in 0..h {
            out[y * w..(y + 1) * w].copy_from_slice(&self.pixels[y * s..y * s + w]);
        }
        out
    }
}

/// Blit an 8-bit indexed sprite (index `0` = transparent) onto a WA `DisplayBitGrid`
/// (e.g. `GAME_RUNTIME_CHAT_LOG` at `runtime + 0x18`). Clips safely to the grid bounds.
///
/// # Safety
/// `dst_grid` must point to a valid live 8-bit WA `DisplayBitGrid`.
pub unsafe fn blit_onto_wa_bitgrid(
    dst_grid: usize,
    dst_x: i32,
    dst_y: i32,
    src: &[u8],
    src_w: i32,
    src_h: i32,
) -> bool {
    if dst_grid == 0 || src_w <= 0 || src_h <= 0 {
        return false;
    }
    let bpp = *((dst_grid + BITGRID_BPP) as *const u32);
    if bpp != 8 {
        return false;
    }
    let dst_data = *((dst_grid + BITGRID_DATA) as *const *mut u8);
    let dst_stride = *((dst_grid + BITGRID_STRIDE) as *const i32);
    let dst_w = *((dst_grid + BITGRID_W) as *const i32);
    let dst_h = *((dst_grid + BITGRID_H) as *const i32);
    if dst_data.is_null() || dst_stride <= 0 || dst_w <= 0 || dst_h <= 0 {
        return false;
    }
    if src.len() < (src_w * src_h) as usize {
        return false;
    }

    let x0 = dst_x.max(0);
    let y0 = dst_y.max(0);
    let x1 = (dst_x + src_w).min(dst_w);
    let y1 = (dst_y + src_h).min(dst_h);
    if x0 >= x1 || y0 >= y1 {
        return false;
    }

    for y in y0..y1 {
        let sy = (y - dst_y) as usize;
        let dst_row = dst_data.add((y * dst_stride) as usize);
        let src_row = &src[sy * src_w as usize..];
        for x in x0..x1 {
            let sx = (x - dst_x) as usize;
            let px = src_row[sx];
            if px != 0 {
                *dst_row.add(x as usize) = px;
            }
        }
    }
    true
}

/// Append a `type 2` (`DRAW_TEXTBOX_LOCAL`) command into WA's `RenderQueue`.
/// Uses `flags = 0` (index-0 transparent blit). Keeps `RQ_RESERVE_HEADROOM` slots
/// free so WA's own sprites are never starved.
///
/// # Safety
/// `rq` must point to a valid live WA `RenderQueue`, and `grid_ptr` to a live
/// `RawBitGrid` that stays valid through `RQ_DISPATCH`.
pub unsafe fn rq_push_sprite(
    rq: usize,
    depth: u32,
    world_x_fixed: i32,
    world_y_fixed: i32,
    grid_ptr: usize,
    w: i32,
    h: i32,
    flags: u32,
) -> bool {
    if rq == 0 || grid_ptr == 0 || w <= 0 || h <= 0 {
        return false;
    }
    let count = *((rq + RQ_COUNT) as *const u32) as usize;
    if count >= RQ_MAX_ENTRIES - RQ_RESERVE_HEADROOM {
        return false;
    }
    let buf_off = *((rq + RQ_BUFFER_OFFSET) as *const i32);
    const CMD_BYTES: i32 = 13 * 4;
    let new_off = buf_off - CMD_BYTES;
    if new_off < 0 {
        return false;
    }
    *((rq + RQ_BUFFER_OFFSET) as *mut i32) = new_off;
    let cmd = (rq + 4 + new_off as usize) as *mut u32;
    *cmd.add(0) = 2; // DRAW_TEXTBOX_LOCAL
    *cmd.add(1) = depth;
    *cmd.add(2) = 0; // mode 0: single clip call
    *cmd.add(3) = world_x_fixed as u32;
    *cmd.add(4) = world_y_fixed as u32;
    *cmd.add(5) = 0;
    *cmd.add(6) = 0;
    *cmd.add(7) = grid_ptr as u32;
    *cmd.add(8) = 0; // src_x
    *cmd.add(9) = 0; // src_y
    *cmd.add(10) = w as u32;
    *cmd.add(11) = h as u32;
    *cmd.add(12) = flags; // 0 = transparent index 0, 0x10_0000 = opaque copy
    let ptrs = (rq + RQ_PTRS) as *mut u32;
    *ptrs.add(count) = cmd as u32;
    *((rq + RQ_COUNT) as *mut u32) = (count + 1) as u32;
    true
}
