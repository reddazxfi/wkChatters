//! Non-destructive Win32 `SetWindowSubclass` hook for the keyboard-only Reaction HUD.
//! Zero prologue detours and zero mouse/cursor hooks — chains cleanly via `DefSubclassProc`
//! alongside `wkD3D9Wnd`, `wkRemapKeys`, `wkZoom`, `wkSuperFrontend`, and WormBench.

#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::offsets::*;
use crate::wa::signatures::ResolvedAddrs;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::world::{current_runtime, read_i32, runtime_world_root};
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicUsize, Ordering};
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};

#[cfg(all(target_os = "windows", target_arch = "x86"))]
const SUBCLASS_ID: usize = 0x574B_4348; // "WKCH"

#[cfg(all(target_os = "windows", target_arch = "x86"))]
static G_WA_GAME_HWND_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ATTACHED_HWND: AtomicIsize = AtomicIsize::new(0);
#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ALT_SOLO_PENDING: AtomicBool = AtomicBool::new(false);

#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub fn install(addrs: &ResolvedAddrs) -> Result<(), String> {
    G_WA_GAME_HWND_ADDR.store(addrs.g_wa_game_hwnd, Ordering::SeqCst);
    Ok(())
}

#[cfg(not(all(target_os = "windows", target_arch = "x86")))]
pub fn install(_addrs: &ResolvedAddrs) -> Result<(), String> {
    Ok(())
}

/// Lazily attach our Win32 window subclass to WA's live game HWND once created.
#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub unsafe fn ensure_attached() {
    use windows_sys::Win32::UI::Shell::SetWindowSubclass;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

    let hwnd_slot = G_WA_GAME_HWND_ADDR.load(Ordering::Relaxed);
    if hwnd_slot == 0 {
        return;
    }
    let hwnd = *(hwnd_slot as *const isize);
    if hwnd == 0 || ATTACHED_HWND.load(Ordering::Relaxed) == hwnd {
        return;
    }
    let prev = ATTACHED_HWND.swap(0, Ordering::SeqCst);
    if prev != 0 && IsWindow(prev as HWND) != 0 {
        use windows_sys::Win32::UI::Shell::RemoveWindowSubclass;
        let _ = RemoveWindowSubclass(prev as HWND, Some(subclass_proc), SUBCLASS_ID);
    }
    if IsWindow(hwnd as HWND) != 0
        && SetWindowSubclass(hwnd as HWND, Some(subclass_proc), SUBCLASS_ID, 0) != 0
    {
        ATTACHED_HWND.store(hwnd, Ordering::SeqCst);
    }
}

/// Detach our Win32 window subclass cleanly on match shutdown.
#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub unsafe fn detach() {
    use windows_sys::Win32::UI::Shell::RemoveWindowSubclass;
    use windows_sys::Win32::UI::WindowsAndMessaging::IsWindow;

    let prev = ATTACHED_HWND.swap(0, Ordering::SeqCst);
    if prev != 0 && IsWindow(prev as HWND) != 0 {
        let _ = RemoveWindowSubclass(prev as HWND, Some(subclass_proc), SUBCLASS_ID);
    }
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe extern "system" fn subclass_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _uid: usize,
    _ref_data: usize,
) -> LRESULT {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetKeyState;
    use windows_sys::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        WM_ACTIVATE, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS, WM_NCDESTROY, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    if msg == WM_NCDESTROY {
        ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
        let _ = RemoveWindowSubclass(hwnd, Some(subclass_proc), SUBCLASS_ID);
        let _ = ATTACHED_HWND.compare_exchange(
            hwnd as isize,
            0,
            Ordering::SeqCst,
            Ordering::Relaxed,
        );
        return DefSubclassProc(hwnd, msg, wparam, lparam);
    }

    if msg == WM_KILLFOCUS || (msg == WM_ACTIVATE && (wparam & 0xFFFF) == 0) {
        ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
        return DefSubclassProc(hwnd, msg, wparam, lparam);
    }

    const VK_SHIFT: usize = 0x10;
    const VK_RETURN: usize = 0x0D;
    const VK_CONTROL: i32 = 0x11;
    const VK_MENU: usize = 0x12; // Alt
    const VK_ESCAPE: usize = 0x1B;
    const VK_LEFT: usize = 0x25;
    const VK_UP: usize = 0x26;
    const VK_RIGHT: usize = 0x27;
    const VK_DOWN: usize = 0x28;

    let consume = std::panic::catch_unwind(|| -> bool {
        let is_key_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let is_key_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if !is_key_down && !is_key_up {
            return false;
        }
        let cfg = crate::config::get();
        if !cfg.enabled {
            ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
            return false;
        }
        let g_session = crate::hud::g_game_session();
        let Some(runtime) = current_runtime(g_session) else {
            ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
            return false;
        };
        let Some((world, root)) = runtime_world_root(runtime) else {
            ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
            return false;
        };
        if read_i32(runtime, GAME_RUNTIME_MENU_STATE) != 0
            || read_i32(runtime, GAME_RUNTIME_CHAT_OPEN) != 0
        {
            ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
            crate::hud::close();
            return false;
        }

        // Handle solo Alt tap on key-up so Alt+1..8 / Alt+Enter / Alt+F4 / Alt+Tab don't misfire.
        if is_key_up {
            if wparam == VK_MENU {
                let fire = ALT_SOLO_PENDING.swap(false, Ordering::SeqCst);
                if fire && crate::hud::is_open() {
                    crate::hud::send_selected_spam_remembered();
                    return true;
                }
            }
            return false;
        }

        let is_repeat = (lparam & (1 << 30)) != 0;
        let ctrl_down = (GetKeyState(VK_CONTROL) as u16 & 0x8000) != 0;
        let alt_down = (GetKeyState(VK_MENU as i32) as u16 & 0x8000) != 0
            || (lparam & (1 << 29)) != 0;

        let allow_open = || -> bool {
            if crate::wa::world::is_replay(world) {
                false
            } else if !crate::wa::world::is_networked(world) || cfg.allow_hud_on_own_turn {
                true
            } else if let Some(w) = crate::wa::world::active_turn_worm(world, root) {
                let me = crate::wa::world::local_machine(world);
                let my_team =
                    me.and_then(|m| crate::wa::world::resolve_sender_team(world, root, m));
                Some(w.team) != my_team
            } else {
                true
            }
        };

        // T: open HUD (passing T through to WA so '?' shows natively on your turn),
        // or close if already open.
        if !ctrl_down && !alt_down && wparam == cfg.hotkey_vk as usize {
            ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
            if is_repeat {
                return crate::hud::is_open();
            }
            if crate::hud::is_open() {
                crate::hud::close();
                return true;
            }
            if allow_open() {
                crate::hud::open();
            }
            return false;
        }

        if !crate::hud::is_open() {
            ALT_SOLO_PENDING.store(false, Ordering::SeqCst);
            return false;
        }

        // Alt = spam on remembered worm (fires on key-up if tapped solo, or immediately with 0..8).
        if wparam == VK_MENU {
            if !is_repeat {
                ALT_SOLO_PENDING.store(true, Ordering::SeqCst);
            }
            return true;
        }

        // Any other key cancels a pending solo Alt tap.
        ALT_SOLO_PENDING.store(false, Ordering::SeqCst);

        // Pass Alt chords other than Alt+0..8 through (preserves Alt+Enter fullscreen, Alt+F4, etc.).
        if alt_down && !(0x30..=0x38).contains(&wparam) {
            return false;
        }

        match wparam {
            // Arrow keys navigate the 7-column emote grid (allow key-repeat)
            VK_LEFT => crate::hud::move_cursor(-1, 0),
            VK_RIGHT => crate::hud::move_cursor(1, 0),
            VK_UP => crate::hud::move_cursor(0, -1),
            VK_DOWN => crate::hud::move_cursor(0, 1),
            // Shift = Thinking on remembered worm (avoids Ctrl+Shift layout-switch conflict)
            VK_SHIFT => {
                if !is_repeat {
                    crate::hud::send_selected_think_remembered();
                }
                true
            }
            // Enter = post plain emote in chat (:emote:)
            VK_RETURN => {
                if !is_repeat {
                    crate::hud::send_selected_chat();
                }
                true
            }
            // 1..8 = Thinking on worm N; Alt+1..8 (or Ctrl+1..8) = Spam on worm N
            0x31..=0x38 => {
                if !is_repeat {
                    let slot = Some((wparam - 0x30) as u32);
                    if alt_down || ctrl_down {
                        crate::hud::send_selected_spam(slot);
                    } else {
                        crate::hud::send_selected_think(slot);
                    }
                }
                true
            }
            // 0 = Thinking on first alive; Alt+0 (or Ctrl+0) = Spam on first alive
            0x30 => {
                if !is_repeat {
                    if alt_down || ctrl_down {
                        crate::hud::send_selected_spam(None);
                    } else {
                        crate::hud::send_selected_think(None);
                    }
                }
                true
            }
            VK_ESCAPE => {
                if !is_repeat {
                    crate::hud::close();
                }
                true
            }
            _ => false,
        }
    });

    if matches!(consume, Ok(true)) {
        return 0;
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}
