//! Chat hooks:
//! - `PlayerChatDisplay` call sites (`0x0052B59C`, `0x0052F210`): captures exact `sender_machine` + spawns world reactions
//! - `SHOW_CHAT_MESSAGE` call sites (`0x0052B097`, `0x0052B423`): substitutes `:emote:` with spaces and blits 8-bit icons into `CHAT_LOG`
//! - Stock chat ring pump (`GAME_ON_CHAT_INPUT` + `GAME_RUNTIME_CHAT_IN_USE`): dispatches `T`-HUD quick reactions
//!   WITHOUT patching `0x52DD45` or `0x52CB1C`, so WormBench's `NET_CHAT_SEND_GATE` (`0x52DD2F..0x52DD5A`) stays completely untouched.

#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::chat::parser::{build_substituted_line, contains_fah_shout, parse_tokens, TokenKind};
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::emotes::registry;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::emotes::registry::registry as emote_registry;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::bitgrid::blit_onto_wa_bitgrid;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::offsets::*;
use crate::wa::signatures::ResolvedAddrs;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::world::{read_i32, read_u32};
use crate::wa::world::runtime_world_root;
use std::collections::VecDeque;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use std::ffi::{CStr, CString};
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
#[cfg(not(all(target_os = "windows", target_arch = "x86")))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ORIG_PCD_CALL_1: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ORIG_PCD_CALL_2: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ORIG_SHOW_IN_PCD: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ORIG_SHOW_IN_ME: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(target_os = "windows", target_arch = "x86"))]
static GAME_ON_CHAT_INPUT_ADDR: AtomicUsize = AtomicUsize::new(0);

static PENDING_SEND: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
static ARMED_CHAT_IN_USE: AtomicBool = AtomicBool::new(false);

/// Queue a chat command (e.g. `:t_trollface:`) from the `T` Reaction HUD.
/// Pumped on WA's main game thread by [`pump_pending_send`] via `GAME_ON_CHAT_INPUT`
/// and `GAME_RUNTIME_CHAT_IN_USE` — never touches WormBench's `NET_CHAT_SEND_GATE`.
pub fn queue_send(runtime: usize, text: String) {
    if runtime == 0 || text.is_empty() {
        return;
    }
    unsafe {
        if runtime_world_root(runtime).is_none() {
            return;
        }
        if let Ok(mut q) = PENDING_SEND.lock() {
            if q.len() < 8 {
                q.push_back(text);
            }
        }
    }
}

pub fn clear_pending() {
    ARMED_CHAT_IN_USE.store(false, Ordering::SeqCst);
    if let Ok(mut q) = PENDING_SEND.lock() {
        q.clear();
    }
}

/// Drain queued HUD chat reactions on WA's main game thread into the stock chat ring
/// and arm `GAME_RUNTIME_CHAT_IN_USE (+0x410) = 1` so WA sends, displays, and records
/// the line in BOTH online and offline matches with zero patches to `0x52DD2F..0x52DD5A`.
#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub unsafe fn pump_pending_send(runtime: usize) {
    if runtime == 0 {
        return;
    }
    let chat_open = read_i32(runtime, GAME_RUNTIME_CHAT_OPEN);
    let ring = read_u32(runtime, GAME_RUNTIME_CHAT_RING) as usize;

    if ARMED_CHAT_IN_USE.load(Ordering::Relaxed) {
        if chat_open != 0 {
            // Player opened chat manually; hand ownership of +0x410 back to WA.
            ARMED_CHAT_IN_USE.store(false, Ordering::SeqCst);
            return;
        }
        if ring == 0
            || read_i32(ring, CHAT_RING_LEN) == 0
            || read_i32(runtime, GAME_RUNTIME_GAME_STATE) == 2
        {
            *((runtime + GAME_RUNTIME_CHAT_IN_USE) as *mut i32) = 0;
            ARMED_CHAT_IN_USE.store(false, Ordering::SeqCst);
        }
        return;
    }

    if chat_open != 0 || read_i32(runtime, GAME_RUNTIME_CHAT_IN_USE) != 0 || ring == 0 {
        return;
    }
    let on_chat = GAME_ON_CHAT_INPUT_ADDR.load(Ordering::SeqCst);
    if on_chat == 0 {
        return;
    }
    let Some(text) = PENDING_SEND.lock().ok().and_then(|mut q| q.pop_front()) else {
        return;
    };
    let mut bytes: Vec<u8> = text
        .bytes()
        .filter(|b| b.is_ascii() && !b.is_ascii_control())
        .take(200)
        .collect();
    if bytes.first() == Some(&b'/') {
        bytes.insert(0, b' ');
    }
    bytes.push(0);
    // Call WA's usercall GAME_ON_CHAT_INPUT: EAX=text, ECX=runtime, push ring, RET 4
    core::arch::asm!(
        "push {ring}",
        "call {on_chat}",
        ring = in(reg) ring,
        on_chat = in(reg) on_chat,
        inout("eax") bytes.as_ptr() => _,
        inout("ecx") runtime => _,
        out("edx") _,
        clobber_abi("C"),
    );
    *((runtime + GAME_RUNTIME_CHAT_IN_USE) as *mut i32) = 1;
    ARMED_CHAT_IN_USE.store(true, Ordering::SeqCst);
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
fn signature_sound(reg: &crate::emotes::registry::EmoteRegistry, emote_id: usize) -> Option<crate::audio::SoundKind> {
    let name = reg.get(emote_id)?.name.as_str();
    match name {
        "moai" | "face_with_raised_eyebrow" => Some(crate::audio::SoundKind::VineBoom),
        "cat" => Some(crate::audio::SoundKind::LaughingCat),
        "fah" => Some(crate::audio::SoundKind::Fah),
        "confetti" => Some(crate::audio::SoundKind::Confetti),
        _ => None,
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn spawn_reactions_from_tokens(
    runtime: usize,
    sender_machine: i32,
    reg: &crate::emotes::registry::EmoteRegistry,
    toks: &[crate::chat::parser::ParsedToken],
    fah_shout: bool,
) {
    let mut fired_fah = false;
    let mut last_sig_sound: Option<crate::audio::SoundKind> = None;
    for tok in toks {
        let sig = signature_sound(reg, tok.kind.emote_id());
        match &tok.kind {
            TokenKind::Think {
                worm_slot,
                emote_id,
                name,
            } => {
                if name == "tomato" {
                    crate::effects::spawn_tomato(runtime, sender_machine, *worm_slot);
                } else {
                    crate::effects::spawn_think(runtime, sender_machine, *worm_slot, *emote_id);
                }
            }
            TokenKind::Spam {
                worm_slot,
                emote_id,
                name,
            } => {
                if name == "tomato" {
                    crate::effects::spawn_tomato(runtime, sender_machine, *worm_slot);
                } else {
                    crate::effects::spawn_spam(runtime, sender_machine, *worm_slot, *emote_id);
                    if let Some(s) = sig {
                        last_sig_sound = Some(s);
                    }
                }
            }
            TokenKind::Tomato { worm_slot, .. } => {
                crate::effects::spawn_tomato(runtime, sender_machine, *worm_slot);
            }
            TokenKind::Confetti { .. } => {
                crate::effects::spawn_confetti(runtime, sender_machine);
                last_sig_sound = None; // spawn_confetti already played it
            }
            TokenKind::Fah { emote_id } => {
                crate::effects::spawn_fah(runtime, sender_machine, *emote_id);
                fired_fah = true;
                last_sig_sound = None; // spawn_fah already played it
            }
            TokenKind::Inline { .. } => {
                if let Some(s) = sig {
                    last_sig_sound = Some(s);
                }
            }
        }
    }
    if let Some(sound) = last_sig_sound {
        crate::audio::play_for_sender(sender_machine, sound);
    }
    if !fired_fah && fah_shout {
        if let Some(id) = reg.find_id("fah") {
            crate::effects::spawn_fah(runtime, sender_machine, id);
        }
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub fn install(addrs: &ResolvedAddrs, batch: &mut crate::wa::patch::PatchBatch) -> Result<(), String> {
    GAME_ON_CHAT_INPUT_ADDR.store(addrs.game_on_chat_input, Ordering::SeqCst);
    unsafe {
        batch.patch(addrs.pcd_call_1, hook_pcd_call_1 as *const () as usize, &ORIG_PCD_CALL_1)?;
        batch.patch(addrs.pcd_call_2, hook_pcd_call_2 as *const () as usize, &ORIG_PCD_CALL_2)?;
        batch.patch(addrs.show_in_pcd_call, hook_show_in_pcd as *const () as usize, &ORIG_SHOW_IN_PCD)?;
        batch.patch(addrs.show_in_me_call, hook_show_in_me as *const () as usize, &ORIG_SHOW_IN_ME)?;
    }
    Ok(())
}

#[cfg(not(all(target_os = "windows", target_arch = "x86")))]
pub fn install(_addrs: &ResolvedAddrs, _batch: &mut crate::wa::patch::PatchBatch) -> Result<(), String> {
    Ok(())
}

// ---------------------------------------------------------------------------
// PlayerChatDisplay (0x0052AF70): EAX=sender_machine, EDI=runtime, [esp+12]=raw_msg, RET 0xC
// Patched non-destructively at its 2 E8 call sites (0x0052B59C, 0x0052F210).
// ---------------------------------------------------------------------------

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe extern "C" fn on_player_chat_pre(sender: i32, runtime: usize, raw_msg: *const u8) {
    let _ = std::panic::catch_unwind(|| unsafe {
        if runtime != 0
            && ARMED_CHAT_IN_USE.load(Ordering::Relaxed)
            && read_i32(runtime, GAME_RUNTIME_CHAT_OPEN) == 0
        {
            let ring = read_u32(runtime, GAME_RUNTIME_CHAT_RING) as usize;
            if ring == 0 || read_i32(ring, CHAT_RING_LEN) == 0 {
                *((runtime + GAME_RUNTIME_CHAT_IN_USE) as *mut i32) = 0;
                ARMED_CHAT_IN_USE.store(false, Ordering::SeqCst);
            }
        }
        let cfg = crate::config::get();
        if !cfg.enabled || runtime == 0 || raw_msg.is_null() {
            return;
        }
        // Respect manual /ignore: don't reset flood counter or spawn effects/sounds for ignored senders.
        let valid_slot = sender >= 0 && (sender as usize) < GAME_RUNTIME_CHAT_MAX_SLOTS;
        if valid_slot && read_i32(runtime, GAME_RUNTIME_CHAT_ALLOW + sender as usize * 4) == 0 {
            return;
        }
        let s = CStr::from_ptr(raw_msg as *const i8).to_string_lossy();
        let reg = emote_registry();
        let toks = parse_tokens(&s, |name| reg.find_id(name));
        let fah_shout = contains_fah_shout(&s);
        // Prevent WA's 5-msgs/sec flood auto-ignore from tripping on emote messages.
        // Plain-text flooders still hit WA's normal auto-ignore unchanged.
        if cfg.auto_unignore_emotes && valid_slot && (!toks.is_empty() || fah_shout) {
            *((runtime + GAME_RUNTIME_CHAT_FLOOD_COUNT + sender as usize * 4) as *mut i32) = 0;
        }
        let fast_forwarding = runtime_world_root(runtime)
            .is_some_and(|(world, _)| crate::wa::world::is_fast_forwarding_world(world));
        if !fast_forwarding {
            spawn_reactions_from_tokens(runtime, sender, reg, &toks, fah_shout);
        }
    });
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
#[unsafe(naked)]
unsafe extern "C" fn hook_pcd_call_1() {
    core::arch::naked_asm!(
        "pushfd",
        "pushad",
        "push dword ptr [esp + 48]", // original [esp + 12] = raw_msg
        "push edi",                  // runtime
        "push eax",                  // sender_machine
        "call {pre}",
        "add esp, 12",
        "popad",
        "popfd",
        "jmp dword ptr [{orig}]",
        pre = sym on_player_chat_pre,
        orig = sym ORIG_PCD_CALL_1,
    );
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
#[unsafe(naked)]
unsafe extern "C" fn hook_pcd_call_2() {
    core::arch::naked_asm!(
        "pushfd",
        "pushad",
        "push dword ptr [esp + 48]", // original [esp + 12] = raw_msg
        "push edi",                  // runtime
        "push eax",                  // sender_machine
        "call {pre}",
        "add esp, 12",
        "popad",
        "popfd",
        "jmp dword ptr [{orig}]",
        pre = sym on_player_chat_pre,
        orig = sym ORIG_PCD_CALL_2,
    );
}

// ---------------------------------------------------------------------------
// SHOW_CHAT_MESSAGE (0x0052ACB0): stdcall(runtime, font_id, msg, flag) RET 0x10
// Patched non-destructively at player chat & /me call sites (0x0052B097, 0x0052B423).
// ---------------------------------------------------------------------------

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe extern "stdcall" fn hook_show_in_pcd(
    runtime: usize,
    font_id: i32,
    msg: *const u8,
    flag: i32,
) {
    handle_show_chat_message(ORIG_SHOW_IN_PCD.load(Ordering::SeqCst), runtime, font_id, msg, flag);
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe extern "stdcall" fn hook_show_in_me(
    runtime: usize,
    font_id: i32,
    msg: *const u8,
    flag: i32,
) {
    handle_show_chat_message(ORIG_SHOW_IN_ME.load(Ordering::SeqCst), runtime, font_id, msg, flag);
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn handle_show_chat_message(
    orig_addr: usize,
    runtime: usize,
    font_id: i32,
    msg: *const u8,
    flag: i32,
) {
    if orig_addr == 0 {
        return;
    }
    let orig: unsafe extern "stdcall" fn(usize, i32, *const u8, i32) =
        std::mem::transmute(orig_addr);

    if !crate::config::get().enabled
        || !crate::config::get().inline_emotes
        || runtime == 0
        || msg.is_null()
    {
        orig(runtime, font_id, msg, flag);
        return;
    }

    let handled = std::panic::catch_unwind(|| unsafe {
        let raw = CStr::from_ptr(msg as *const i8).to_string_lossy().into_owned();
        let reg = emote_registry();
        let toks = parse_tokens(&raw, |name| reg.find_id(name));
        if toks.is_empty() {
            orig(runtime, font_id, msg, flag);
            return;
        }
        let Some((world, _)) = runtime_world_root(runtime) else {
            orig(runtime, font_id, msg, flag);
            return;
        };
        let display = read_u32(world, GAME_WORLD_DISPLAY) as usize;
        let line_h = read_i32(runtime, GAME_RUNTIME_CHAT_LINE_H).clamp(8, 24);
        let icon_size = if line_h >= 15 { 16 } else { 12 };
        let space_w = query_char_width(display, font_id, b' ').unwrap_or(4).max(2);

        let (substituted, placeholders) =
            build_substituted_line(&raw, &toks, space_w, icon_size + 1);
        let Ok(sub_c) = CString::new(substituted.clone()) else {
            orig(runtime, font_id, msg, flag);
            return;
        };

        // Let WA render, timestamp, wrap, and scroll CHAT_LOG normally.
        orig(runtime, font_id, sub_c.as_ptr() as *const u8, flag);

        // Compute optional timestamp prefix pixel width (if WA prepends timestamp).
        let chat_log = read_u32(runtime, GAME_RUNTIME_CHAT_LOG) as usize;
        if chat_log == 0 {
            return;
        }
        let log_w = read_i32(chat_log, BITGRID_W);
        let log_h = read_i32(chat_log, BITGRID_H);
        let max_line_w = (log_w - line_h - 2).max(40);
        let ts_w = estimate_timestamp_width(runtime, world, display, font_id);

        // Simulate WA's line wrapping so we know exact (line_from_bottom, x) for every icon.
        let line_breaks = compute_wrapped_lines(&substituted, display, font_id, max_line_w, ts_w);
        let total_lines = line_breaks.len();

        let _ = registry::with_cache(display, |cache| {
            for ph in &placeholders {
                // Find which wrapped line contains ph.byte_offset
                let Some((line_idx, x_px)) =
                    locate_on_lines(&substituted, &line_breaks, ph.byte_offset, display, font_id, ts_w)
                else {
                    continue;
                };
                let lines_from_bottom = (total_lines - 1 - line_idx) as i32;
                let y = log_h - (lines_from_bottom + 1) * line_h - 2 + (line_h - icon_size) / 2;
                let Some(em_grids) = cache.emotes.get(ph.emote_id) else {
                    continue;
                };
                let pixels = if icon_size == 16 {
                    &em_grids.chat_16
                } else {
                    &em_grids.chat_12
                };
                blit_onto_wa_bitgrid(chat_log, x_px, y, pixels, icon_size, icon_size);
            }
        });
        *((runtime + GAME_RUNTIME_CHAT_LOG_CHANGED) as *mut i32) = 1;
    });

    if handled.is_err() {
        orig(runtime, font_id, msg, flag);
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn query_char_width(display: usize, font_id: i32, ch: u8) -> Option<i32> {
    if display == 0 {
        return None;
    }
    let vt = *(display as *const usize);
    if vt == 0 {
        return None;
    }
    let slot = *((vt + DISPLAY_VT_GET_FONT_METRIC) as *const usize);
    if slot == 0 {
        return None;
    }
    let get_metric: unsafe extern "thiscall" fn(usize, i32, u32, *mut u32, *mut u32) -> u32 =
        std::mem::transmute(slot);
    let mut advance = 0u32;
    let mut _unused = 0u32;
    let ok = get_metric(display, font_id, ch as u32, &mut advance, &mut _unused);
    (ok != 0 && advance > 0 && advance < 64).then_some(advance as i32)
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn measure_str(display: usize, font_id: i32, s: &str) -> i32 {
    let mut w = 0i32;
    for b in s.bytes() {
        w += query_char_width(display, font_id, b).unwrap_or(6);
    }
    w
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn estimate_timestamp_width(runtime: usize, world: usize, display: usize, font_id: i32) -> i32 {
    // Mirrors WA's SHOW_CHAT_MESSAGE check at 0x0052ACBF..0x0052AD12:
    // if [runtime + 0x490] == 0 && *(char**)(game_info + 0xF3A4) != NULL && non-empty
    if *((runtime + 0x490) as *const u8) != 0 {
        return 0;
    }
    let info = read_u32(world, GAME_WORLD_GAME_INFO) as usize;
    if info == 0 {
        return 0;
    }
    let fmt = read_u32(info, GAME_INFO_SHOW_TIMESTAMPS) as *const u8;
    if fmt.is_null() || *fmt == 0 {
        return 0;
    }
    // Typical formatted WA timestamp e.g. "21:40 " or "[21:40] "
    let f = CStr::from_ptr(fmt as *const i8).to_string_lossy();
    let sample = f
        .replace("%H", "00")
        .replace("%M", "00")
        .replace("%S", "00")
        .replace("%I", "00")
        .replace("%p", "AM");
    measure_str(display, font_id, &sample)
}

/// Split `text` into wrapped line start byte offsets (rough match to WA's width loop).
#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn compute_wrapped_lines(
    text: &str,
    display: usize,
    font_id: i32,
    max_w: i32,
    first_line_prefix_w: i32,
) -> Vec<usize> {
    let mut starts = vec![0usize];
    let mut x = first_line_prefix_w;
    let indent_w = measure_str(display, font_id, "   ");
    let mut last_space = None;
    for (i, b) in text.bytes().enumerate() {
        let cw = query_char_width(display, font_id, b).unwrap_or(6);
        if b == b' ' {
            last_space = Some(i);
        }
        if x + cw > max_w && i > *starts.last().unwrap_or(&0) {
            let next_start = match last_space {
                Some(sp) if sp > *starts.last().unwrap_or(&0) => sp + 1,
                _ => i,
            };
            starts.push(next_start);
            x = indent_w;
            last_space = None;
            // Re-add width from next_start..=i
            for k in next_start..=i {
                x += query_char_width(display, font_id, text.as_bytes()[k]).unwrap_or(6);
            }
        } else {
            x += cw;
        }
    }
    starts
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn locate_on_lines(
    text: &str,
    starts: &[usize],
    byte_offset: usize,
    display: usize,
    font_id: i32,
    first_line_prefix_w: i32,
) -> Option<(usize, i32)> {
    let mut line_idx = 0usize;
    for (i, &st) in starts.iter().enumerate() {
        if st <= byte_offset {
            line_idx = i;
        } else {
            break;
        }
    }
    let line_start = *starts.get(line_idx)?;
    let prefix = text.get(line_start..byte_offset)?;
    let base_x = if line_idx == 0 {
        first_line_prefix_w
    } else {
        measure_str(display, font_id, "   ")
    };
    Some((line_idx, base_x + measure_str(display, font_id, prefix)))
}
