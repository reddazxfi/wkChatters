//! Keyboard-driven, resolution-scaled Quick-Reaction HUD and live `:...` chat autocomplete strip.
//!
//! Hooked at `GAME_RENDER_POST_HUD` (`0x00534E00`, completely untouched by WormBench),
//! drawing strictly through WA's native `DisplayGfx` slots 18 & 20 and our crisp
//! integer-scaled 5×7 bitmap font (1x at 480p–720p, 2x at 900p–1440p, 3x at 4K).
//! Zero mouse/cursor hooks — never interferes with WA DirectInput or WormBench cursors.

pub mod font;

#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::chat::parser::parse_autocomplete_tail;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::emotes::quantize::hud_scale_for_height;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::emotes::registry;
use crate::emotes::registry::registry as emote_registry;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::offsets::*;
use crate::wa::signatures::ResolvedAddrs;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::world::{
    chat_bar_height, is_local_players_turn, list_team_worms, local_machine, read_chat_edit_text,
    read_i32, read_u32, resolve_sender_team, runtime_world_root,
};
use crate::wa::world::WormSlotInfo;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ORIG_POST_HUD: AtomicUsize = AtomicUsize::new(0);
static G_GAME_SESSION_ADDR: AtomicUsize = AtomicUsize::new(0);
static HUD_OPEN_ATOMIC: AtomicBool = AtomicBool::new(false);

const COLS: usize = 7;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
const BASE_CELL: i32 = 30;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
const BASE_PAD: i32 = 8;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
const BASE_HEADER_H: i32 = 16;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
const BASE_FOOTER_H: i32 = 22;

#[derive(Debug, Clone)]
pub struct HudState {
    pub open: bool,
    pub was_local_turn: bool,
    /// Currently highlighted emote index in the 7-column grid.
    pub selected_idx: usize,
    pub surf_w: i32,
    pub surf_h: i32,
    pub worms_cache: Vec<WormSlotInfo>,
}

impl Default for HudState {
    fn default() -> Self {
        Self {
            open: false,
            was_local_turn: false,
            selected_idx: 0,
            surf_w: 800,
            surf_h: 600,
            worms_cache: Vec::new(),
        }
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
#[derive(Debug, Clone, Copy)]
struct Rect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
struct HudLayout {
    scale: i32,
    panel: Rect,
    header_y: i32,
    worm_icon_pos: (i32, i32),
    worm_pills: Vec<(u32, Rect, bool)>,
    emote_cells: Vec<(usize, Rect)>,
    footer: Rect,
}

impl HudState {
    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    fn compute_layout(&self, emote_count: usize, scale: i32, chat_h: i32) -> HudLayout {
        let s = scale.clamp(1, 3);
        let pad = BASE_PAD * s;
        let cell = BASE_CELL * s;
        let header_h = BASE_HEADER_H * s;
        let footer_h = BASE_FOOTER_H * s;
        let gap = 4 * s;

        let rows = ((emote_count + COLS - 1) / COLS) as i32;
        let grid_w = COLS as i32 * cell;
        let min_content_w = font::text_width("0/CTRL+0:AUTO ARROWS:PICK ESC:QUIT", s)
            .max(font::text_width("SHF:CHAT 1-8:THINK CTRL+1-8:THROW", s))
            + 8 * s;
        let content_w = grid_w.max(min_content_w);
        let w = content_w + pad * 2;
        let h = pad + header_h + gap + rows * cell + gap + footer_h + pad;

        // Top-left placement (below WA's live chat bar when open).
        let x = (8 * s).min((self.surf_w - w - 2).max(2));
        let y = (chat_h.max(0) + 8 * s).min((self.surf_h - h - 4).max(2));
        let panel = Rect { x, y, w, h };

        let header_y = y + pad;
        let pill_w = 11 * s;
        let pill_gap = 2 * s;
        let pill_h = 11 * s;
        let total_pills_w = 8 * pill_w + 7 * pill_gap;
        let px0 = x + w - pad - total_pills_w;
        let worm_icon_pos = (px0 - 12 * s - 3 * s, header_y + (pill_h - 12 * s) / 2);
        let mut worm_pills = Vec::with_capacity(8);
        for i in 0..8u32 {
            let slot = i + 1;
            let alive = self
                .worms_cache
                .iter()
                .any(|w| w.index == slot && w.alive);
            worm_pills.push((
                slot,
                Rect {
                    x: px0 + i as i32 * (pill_w + pill_gap),
                    y: header_y,
                    w: pill_w,
                    h: pill_h,
                },
                alive,
            ));
        }

        let grid_x = x + (w - grid_w) / 2;
        let gy = header_h + header_y + gap;
        let mut emote_cells = Vec::with_capacity(emote_count);
        for idx in 0..emote_count {
            let r = (idx / COLS) as i32;
            let c = (idx % COLS) as i32;
            emote_cells.push((
                idx,
                Rect {
                    x: grid_x + c * cell,
                    y: gy + r * cell,
                    w: cell,
                    h: cell,
                },
            ));
        }

        let footer = Rect {
            x: x + pad,
            y: gy + rows * cell + gap,
            w: content_w,
            h: footer_h,
        };

        HudLayout {
            scale: s,
            panel,
            header_y,
            worm_icon_pos,
            worm_pills,
            emote_cells,
            footer,
        }
    }

    /// Move `selected_idx` cleanly across a `COLS`-wide grid, wrapping edges and
    /// handling partial last rows safely.
    pub fn move_cursor(&mut self, dx: i32, dy: i32, emote_count: usize) {
        if emote_count == 0 {
            self.selected_idx = 0;
            return;
        }
        if self.selected_idx >= emote_count {
            self.selected_idx = emote_count - 1;
        }
        let rows = (emote_count + COLS - 1) / COLS;
        let mut row = self.selected_idx / COLS;
        let mut col = self.selected_idx % COLS;

        if dx != 0 {
            let row_start = row * COLS;
            let row_len = (emote_count - row_start).min(COLS);
            col = ((col as i32 + dx).rem_euclid(row_len as i32)) as usize;
        }
        if dy != 0 {
            row = ((row as i32 + dy).rem_euclid(rows as i32)) as usize;
            let row_start = row * COLS;
            let row_len = (emote_count - row_start).min(COLS);
            if col >= row_len {
                col = row_len - 1;
            }
        }
        self.selected_idx = (row * COLS + col).min(emote_count - 1);
    }

    pub fn format_chat(emote_name: &str) -> String {
        format!(":{emote_name}:")
    }

    pub fn format_think(emote_name: &str, worm_slot: Option<u32>) -> String {
        match worm_slot {
            Some(n) => format!(":t{n}_{emote_name}:"),
            None => format!(":t_{emote_name}:"),
        }
    }

    pub fn format_spam(emote_name: &str, worm_slot: Option<u32>) -> String {
        if emote_name == "tomato" {
            return match worm_slot {
                Some(n) => format!(":tomato{n}:"),
                None => ":tomato:".to_string(),
            };
        }
        match worm_slot {
            Some(n) => format!(":s{n}_{emote_name}:"),
            None => format!(":s_{emote_name}:"),
        }
    }
}

static HUD: Mutex<HudState> = Mutex::new(HudState {
    open: false,
    was_local_turn: false,
    selected_idx: 0,
    surf_w: 800,
    surf_h: 600,
    worms_cache: Vec::new(),
});

pub fn is_open() -> bool {
    HUD_OPEN_ATOMIC.load(Ordering::Relaxed)
}

pub fn open() {
    if let Ok(mut h) = HUD.lock() {
        h.open = true;
        HUD_OPEN_ATOMIC.store(true, Ordering::Relaxed);
    }
}

pub fn close() {
    HUD_OPEN_ATOMIC.store(false, Ordering::Relaxed);
    if let Ok(mut h) = HUD.lock() {
        h.open = false;
    }
}

pub fn clear() {
    HUD_OPEN_ATOMIC.store(false, Ordering::Relaxed);
    if let Ok(mut h) = HUD.lock() {
        *h = HudState::default();
    }
}

/// Arrow key navigation across the 6-column emote grid.
pub fn move_cursor(dx: i32, dy: i32) -> bool {
    let count = emote_registry().emotes.len();
    if let Ok(mut h) = HUD.lock() {
        if !h.open {
            return false;
        }
        h.move_cursor(dx, dy, count);
        return true;
    }
    false
}

/// Send the highlighted emote as chat (`:emote:`), thinking (`:t_:` / `:tN_:`),
/// or spam (`:s_:` / `:sN_:`), then close the HUD.
pub fn send_selected_chat() -> bool {
    send_with(|name| HudState::format_chat(name))
}

pub fn send_selected_think(worm_slot: Option<u32>) -> bool {
    send_with(|name| HudState::format_think(name, worm_slot))
}

pub fn send_selected_spam(worm_slot: Option<u32>) -> bool {
    send_with(|name| HudState::format_spam(name, worm_slot))
}

fn send_with(fmt: impl FnOnce(&str) -> String) -> bool {
    let reg = emote_registry();
    let g = G_GAME_SESSION_ADDR.load(Ordering::SeqCst);
    let runtime = unsafe { crate::wa::world::current_runtime(g) };
    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    let close_after_send = runtime
        .and_then(|rt| unsafe { runtime_world_root(rt) })
        .map(|(w, r)| unsafe { is_local_players_turn(w, r) })
        .unwrap_or(true);
    #[cfg(not(all(target_os = "windows", target_arch = "x86")))]
    let close_after_send = true;

    let cmd = match HUD.lock() {
        Ok(mut h) => {
            if !h.open {
                return false;
            }
            let idx = h.selected_idx.min(reg.emotes.len().saturating_sub(1));
            let Some(em) = reg.get(idx) else {
                h.open = false;
                HUD_OPEN_ATOMIC.store(false, Ordering::Relaxed);
                return true;
            };
            if close_after_send {
                h.open = false;
                HUD_OPEN_ATOMIC.store(false, Ordering::Relaxed);
            }
            fmt(&em.name)
        }
        Err(_) => return false,
    };
    if let Some(rt) = runtime {
        crate::chat::hooks::queue_send(rt, cmd);
    }
    true
}

pub fn g_game_session() -> usize {
    G_GAME_SESSION_ADDR.load(Ordering::SeqCst)
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub fn install(addrs: &ResolvedAddrs, batch: &mut crate::wa::patch::PatchBatch) -> Result<(), String> {
    G_GAME_SESSION_ADDR.store(addrs.g_game_session, Ordering::SeqCst);
    unsafe {
        batch.patch(
            addrs.post_hud_call,
            hook_post_hud as *const () as usize,
            &ORIG_POST_HUD,
        )
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86")))]
pub fn install(_addrs: &ResolvedAddrs, _batch: &mut crate::wa::patch::PatchBatch) -> Result<(), String> {
    Ok(())
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
#[unsafe(naked)]
unsafe extern "C" fn hook_post_hud() {
    core::arch::naked_asm!(
        "pushfd",
        "pushad",
        "push eax",
        "call {draw}",
        "add esp, 4",
        "popad",
        "popfd",
        "jmp dword ptr [{orig}]",
        draw = sym render_overlays,
        orig = sym ORIG_POST_HUD,
    );
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe extern "C" fn render_overlays(runtime: usize) {
    let _ = std::panic::catch_unwind(|| unsafe {
        let cfg = crate::config::get();
        if !cfg.enabled || runtime == 0 {
            return;
        }
        crate::input::wndproc::ensure_attached();
        if read_i32(runtime, GAME_RUNTIME_MENU_STATE) != 0 {
            close();
            return;
        }
        let Some((world, root)) = runtime_world_root(runtime) else {
            return;
        };
        let display = read_u32(world, GAME_WORLD_DISPLAY) as usize;
        if display == 0 {
            return;
        }
        let sw = read_i32(display, DISPLAY_WIDTH).max(320);
        let sh = read_i32(display, DISPLAY_HEIGHT).max(200);
        let cam_x = read_i32(display, DISPLAY_VIEW_X);
        let cam_y = read_i32(display, DISPLAY_VIEW_Y);
        let scale = hud_scale_for_height(sh) as i32;

        let local_turn = is_local_players_turn(world, root);
        let chat_h = chat_bar_height(runtime);
        if let Ok(mut h) = HUD.lock() {
            h.surf_w = sw;
            h.surf_h = sh;
            // Auto-close if your own turn just started so you regain controls immediately.
            if h.open && !h.was_local_turn && local_turn {
                h.open = false;
                HUD_OPEN_ATOMIC.store(false, Ordering::Relaxed);
            }
            h.was_local_turn = local_turn;
            if h.open {
                let me = local_machine(world).unwrap_or(0);
                if let Some(team) = resolve_sender_team(world, root, me) {
                    h.worms_cache = list_team_worms(world, root, team);
                } else {
                    h.worms_cache.clear();
                }
            }
        }

        let draw_hud = is_open();
        let autocomplete_text = if cfg.autocomplete && !draw_hud {
            read_chat_edit_text(runtime)
        } else {
            None
        };

        if !draw_hud && autocomplete_text.is_none() {
            return;
        }

        let _ = registry::with_cache(display, |cache| {
            let ui = cache.ui;
            if draw_hud {
                if let Ok(h) = HUD.lock() {
                    draw_reaction_hud(display, cam_x, cam_y, &h, cache, ui, scale, chat_h);
                }
            } else if let Some(typed) = autocomplete_text {
                draw_autocomplete(runtime, display, cam_x, cam_y, &typed, cache, ui, scale);
            }
        });
    });
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn fill_screen_rect(display: usize, cam_x: i32, cam_y: i32, r: Rect, color: u8) {
    let vt = *(display as *const usize);
    if vt == 0 {
        return;
    }
    let slot = *((vt + DISPLAY_VT_FILL_RECT) as *const usize);
    if slot == 0 {
        return;
    }
    let fill: unsafe extern "thiscall" fn(usize, i32, i32, i32, i32, u32) =
        std::mem::transmute(slot);
    fill(
        display,
        r.x - cam_x,
        r.y - cam_y,
        r.x + r.w - cam_x,
        r.y + r.h - cam_y,
        color as u32,
    );
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn draw_screen_border(display: usize, cam_x: i32, cam_y: i32, r: Rect, t: i32, color: u8) {
    fill_screen_rect(display, cam_x, cam_y, Rect { x: r.x, y: r.y, w: r.w, h: t }, color);
    fill_screen_rect(display, cam_x, cam_y, Rect { x: r.x, y: r.y + r.h - t, w: r.w, h: t }, color);
    fill_screen_rect(display, cam_x, cam_y, Rect { x: r.x, y: r.y, w: t, h: r.h }, color);
    fill_screen_rect(display, cam_x, cam_y, Rect { x: r.x + r.w - t, y: r.y, w: t, h: r.h }, color);
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn draw_bitmap_text(
    display: usize,
    cam_x: i32,
    cam_y: i32,
    x: i32,
    y: i32,
    scale: i32,
    text: &str,
    fg: u8,
    shadow: u8,
) {
    // 1-px (scaled) drop shadow for instant readability over any palette
    font::draw_text_runs(text, x + scale, y + scale, scale, |rx, ry, rw, rh| {
        fill_screen_rect(display, cam_x, cam_y, Rect { x: rx, y: ry, w: rw, h: rh }, shadow);
    });
    font::draw_text_runs(text, x, y, scale, |rx, ry, rw, rh| {
        fill_screen_rect(display, cam_x, cam_y, Rect { x: rx, y: ry, w: rw, h: rh }, fg);
    });
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn blit_screen_grid(
    display: usize,
    cam_x: i32,
    cam_y: i32,
    sx: i32,
    sy: i32,
    grid_ptr: usize,
    w: i32,
    h: i32,
    flags: u32,
) {
    let vt = *(display as *const usize);
    if vt == 0 {
        return;
    }
    let slot = *((vt + DISPLAY_VT_DRAW_SCALED) as *const usize);
    if slot == 0 {
        return;
    }
    let draw: unsafe extern "thiscall" fn(usize, i32, i32, usize, i32, i32, i32, i32, u32) =
        std::mem::transmute(slot);
    let x = (sx - cam_x + w / 2) << 16;
    let y = (sy - cam_y + h / 2) << 16;
    draw(display, x, y, grid_ptr, 0, 0, w, h, flags);
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn draw_reaction_hud(
    display: usize,
    cam_x: i32,
    cam_y: i32,
    h: &HudState,
    cache: &registry::MatchPaletteCache,
    ui: registry::UiPalette,
    scale: i32,
    chat_h: i32,
) {
    let reg = emote_registry();
    let count = reg.emotes.len();
    let layout = h.compute_layout(count, scale, chat_h);
    let s = layout.scale;
    let sel_idx = h.selected_idx.min(count.saturating_sub(1));

    // Panel backdrop + scaled border
    fill_screen_rect(display, cam_x, cam_y, layout.panel, ui.bg_dark);
    draw_screen_border(display, cam_x, cam_y, layout.panel, s, ui.border);

    // Header: selected emote name on left (truncated cleanly before the worm icon)
    if let Some(em) = reg.get(sel_idx) {
        let title_x = layout.panel.x + BASE_PAD * s;
        let avail_w = (layout.worm_icon_pos.0 - title_x - 4 * s).max(0);
        let max_chars = ((avail_w / s + 1) / 6).max(0) as usize;
        let mut title = format!(":{}:", em.name);
        if title.chars().count() > max_chars && max_chars >= 4 {
            let truncated: String = title.chars().take(max_chars - 2).collect();
            title = format!("{truncated}..");
        } else if title.chars().count() > max_chars {
            title.clear();
        }
        if !title.is_empty() {
            draw_bitmap_text(
                display,
                cam_x,
                cam_y,
                title_x,
                layout.header_y + 2 * s,
                s,
                &title,
                ui.accent,
                ui.bg_dark,
            );
        }
    }

    // Header right: pixel-art WA worm icon immediately left of [1]..[8] pills
    blit_screen_grid(
        display,
        cam_x,
        cam_y,
        layout.worm_icon_pos.0,
        layout.worm_icon_pos.1,
        cache.worm_icon.raw_ptr(),
        cache.worm_icon.width,
        cache.worm_icon.height,
        0,
    );

    // Header right: alive/dead worm slot indicator pills [1]..[8]
    for &(slot, rect, alive) in &layout.worm_pills {
        fill_screen_rect(
            display,
            cam_x,
            cam_y,
            rect,
            if alive { ui.success } else { ui.bg_panel },
        );
        draw_screen_border(
            display,
            cam_x,
            cam_y,
            rect,
            1.max(s - 1),
            if alive { ui.text_white } else { ui.text_dim },
        );
        let d = format!("{slot}");
        let tx = rect.x + (rect.w - font::text_width(&d, s)) / 2;
        let ty = rect.y + (rect.h - 7 * s) / 2;
        draw_bitmap_text(
            display,
            cam_x,
            cam_y,
            tx,
            ty,
            s,
            &d,
            if alive { ui.text_white } else { ui.text_dim },
            ui.bg_dark,
        );
    }

    // Emote grid (6 columns, integer-scaled icons)
    for &(idx, rect) in &layout.emote_cells {
        if idx == sel_idx {
            fill_screen_rect(display, cam_x, cam_y, rect, ui.bg_panel);
            draw_screen_border(display, cam_x, cam_y, rect, 2 * s, ui.accent);
        }
        if let Some(em_g) = cache.emotes.get(idx) {
            let icon = &em_g.hud_icon;
            let ix = rect.x + (rect.w - icon.width) / 2;
            let iy = rect.y + (rect.h - icon.height) / 2;
            blit_screen_grid(display, cam_x, cam_y, ix, iy, icon.raw_ptr(), icon.width, icon.height, 0);
        }
    }

    // 2-line footer legend
    fill_screen_rect(display, cam_x, cam_y, layout.footer, ui.bg_panel);
    draw_screen_border(display, cam_x, cam_y, layout.footer, 1.max(s - 1), ui.border);
    let is_tomato = reg.get(sel_idx).is_some_and(|e| e.name == "tomato");
    let line1 = if is_tomato {
        "SHF:CHAT 1-8:THINK CTRL+1-8:THROW"
    } else {
        "SHF:CHAT 1-8:THINK CTRL+1-8:SPAM"
    };
    let line2 = "0/CTRL+0:AUTO ARROWS:PICK ESC:QUIT";
    draw_bitmap_text(
        display,
        cam_x,
        cam_y,
        layout.footer.x + 4 * s,
        layout.footer.y + 3 * s,
        s,
        line1,
        ui.text_white,
        ui.bg_dark,
    );
    draw_bitmap_text(
        display,
        cam_x,
        cam_y,
        layout.footer.x + 4 * s,
        layout.footer.y + 12 * s,
        s,
        line2,
        ui.text_dim,
        ui.bg_dark,
    );
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn draw_autocomplete(
    runtime: usize,
    display: usize,
    cam_x: i32,
    cam_y: i32,
    typed: &str,
    cache: &registry::MatchPaletteCache,
    ui: registry::UiPalette,
    scale: i32,
) {
    let Some((mode_prefix, emote_prefix)) = parse_autocomplete_tail(typed) else {
        return;
    };
    let reg = emote_registry();
    let matches = reg.suggest(&emote_prefix, 6);
    if matches.is_empty() {
        return;
    }
    let s = scale.clamp(1, 3);
    let y = chat_bar_height(runtime) + 6 * s;
    let icon_sz = 24 * s;
    let chip_h = icon_sz + 4 * s;
    let mut x = 6 * s;
    for em in matches {
        let label = format!("{mode_prefix}{}", em.name);
        let short = if label.len() > 11 { &label[..11] } else { &label };
        let chip_w = icon_sz + 6 * s + font::text_width(short, s) + 6 * s;
        if x + chip_w > read_i32(display, DISPLAY_WIDTH) - 4 {
            break;
        }
        let r = Rect { x, y, w: chip_w, h: chip_h };
        fill_screen_rect(display, cam_x, cam_y, r, ui.bg_dark);
        draw_screen_border(display, cam_x, cam_y, r, 1.max(s - 1), ui.border);
        if let Some(em_g) = cache.emotes.get(em.id) {
            let icon = &em_g.hud_icon;
            blit_screen_grid(
                display,
                cam_x,
                cam_y,
                x + 2 * s,
                y + 2 * s,
                icon.raw_ptr(),
                icon.width,
                icon.height,
                0,
            );
        }
        let ty = y + (chip_h - 7 * s) / 2;
        draw_bitmap_text(
            display,
            cam_x,
            cam_y,
            x + icon_sz + 6 * s,
            ty,
            s,
            short,
            ui.text_white,
            ui.bg_dark,
        );
        x += chip_w + 3 * s;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrow_navigation_wraps_cleanly_on_35_grid() {
        // 35 emotes = exact 7x5 grid
        let mut h = HudState::default();
        h.selected_idx = 0;
        h.move_cursor(-1, 0, 35);
        assert_eq!(h.selected_idx, 6);
        h.move_cursor(1, 0, 35);
        assert_eq!(h.selected_idx, 0);
        h.move_cursor(0, -1, 35);
        assert_eq!(h.selected_idx, 28);
        h.move_cursor(0, 1, 35);
        assert_eq!(h.selected_idx, 0);

        // Partial last row safety (33 emotes)
        h.selected_idx = 6;
        h.move_cursor(0, -1, 33);
        assert_eq!(h.selected_idx, 32);
    }

    #[test]
    fn simplified_key_formats_match_spec() {
        assert_eq!(HudState::format_chat("trollface"), ":trollface:");
        assert_eq!(HudState::format_think("trollface", None), ":t_trollface:");
        assert_eq!(HudState::format_think("trollface", Some(1)), ":t1_trollface:");
        assert_eq!(HudState::format_think("anger", Some(4)), ":t4_anger:");
        assert_eq!(HudState::format_spam("question", None), ":s_question:");
        assert_eq!(HudState::format_spam("eyes", Some(3)), ":s3_eyes:");
        assert_eq!(HudState::format_spam("tomato", None), ":tomato:");
        assert_eq!(HudState::format_spam("tomato", Some(3)), ":tomato3:");
    }

    #[test]
    fn bundled_registry_includes_moai_aliases_and_all_35_emotes() {
        let reg = crate::emotes::registry::EmoteRegistry::load(false);
        assert_eq!(reg.emotes.len(), 35);
        let moai = reg.find_id("moai").expect("moai");
        assert_eq!(reg.find_id("tiki"), Some(moai));
        assert_eq!(reg.find_id("moyai"), Some(moai));
        for name in [
            "trollface",
            "eyes",
            "anger",
            "question",
            "woozy_face",
            "cold_face",
            "face_with_raised_eyebrow",
            "nerd",
            "robot",
            "handshake",
            "v",
            "speaking_head",
            "smirk",
            "pinched_fingers",
            "cat",
        ] {
            assert!(reg.find_id(name).is_some(), "missing emote: {name}");
        }
    }
}
