//! `wkChatters.dll` — Draw-only, zero-desync WormKit module for Worms Armageddon 3.8.1.

pub mod audio;
pub mod chat;
pub mod config;
pub mod effects;
pub mod emotes;
pub mod hud;
pub mod input;
pub mod log;
pub mod paths;
pub mod wa;

#[cfg(all(target_os = "windows", target_arch = "x86"))]
mod runtime {
    use crate::log::{log_error, log_line};
    use crate::wa::pe::PeImage;
    use crate::wa::signatures;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use windows_sys::Win32::Foundation::{BOOL, HINSTANCE, TRUE};
    use windows_sys::Win32::System::LibraryLoader::{DisableThreadLibraryCalls, GetModuleHandleW};
    use windows_sys::Win32::System::SystemServices::DLL_PROCESS_ATTACH;

    static INITIALIZED: AtomicBool = AtomicBool::new(false);
    static ORIG_SHUTDOWN: AtomicUsize = AtomicUsize::new(0);

    #[no_mangle]
    pub extern "system" fn DllMain(module: HINSTANCE, reason: u32, _reserved: *mut c_void) -> BOOL {
        if reason == DLL_PROCESS_ATTACH {
            unsafe {
                DisableThreadLibraryCalls(module);
            }
            if !INITIALIZED.swap(true, Ordering::SeqCst) {
                if let Err(e) = std::panic::catch_unwind(init) {
                    log_error(&format!("panic during init: {e:?}"));
                }
            }
        }
        TRUE
    }

    fn init() {
        let cfg = crate::config::load();
        if !cfg.enabled {
            log_line("disabled by wkChatters.ini");
            return;
        }
        let exe_path = match std::env::current_exe() {
            Ok(p) => p,
            Err(e) => {
                log_error(&format!("current_exe failed: {e}"));
                return;
            }
        };
        let bytes = match std::fs::read(&exe_path) {
            Ok(b) => b,
            Err(e) => {
                log_error(&format!("read WA.exe failed: {e}"));
                return;
            }
        };
        let pe = match PeImage::parse(&bytes) {
            Ok(p) => p,
            Err(e) => {
                log_error(&format!("PE parse failed: {e}"));
                return;
            }
        };
        let base = unsafe { GetModuleHandleW(std::ptr::null()) as usize };
        if base == 0 {
            log_error("GetModuleHandleW(NULL) returned 0");
            return;
        }
        // Verify live PE header matches disk image before resolving or patching code.
        let live_ok = unsafe {
            let hdr = std::slice::from_raw_parts(base as *const u8, 0x400);
            if &hdr[0..2] == b"MZ" {
                let pe_off = u32::from_le_bytes([hdr[0x3C], hdr[0x3D], hdr[0x3E], hdr[0x3F]]) as usize;
                if pe_off + 24 + 60 <= hdr.len() && &hdr[pe_off..pe_off + 4] == b"PE\0\0" {
                    let ts = u32::from_le_bytes([
                        hdr[pe_off + 8],
                        hdr[pe_off + 9],
                        hdr[pe_off + 10],
                        hdr[pe_off + 11],
                    ]);
                    let sz = u32::from_le_bytes([
                        hdr[pe_off + 24 + 56],
                        hdr[pe_off + 24 + 57],
                        hdr[pe_off + 24 + 58],
                        hdr[pe_off + 24 + 59],
                    ]);
                    ts == pe.timestamp && sz == pe.image_size
                } else {
                    false
                }
            } else {
                false
            }
        };
        if !live_ok {
            log_error("WA.exe on disk differs from loaded image; disabling safely");
            return;
        }
        let addrs = match signatures::resolve_all(&pe, base) {
            Ok(a) => a,
            Err(e) => {
                log_error(&format!("unsupported WA build (signature check failed): {e}"));
                return;
            }
        };

        let hook_result = (|| -> Result<(), String> {
            unsafe {
                let orig_sd = minhook::MinHook::create_hook(
                    addrs.game_engine_shutdown as *mut c_void,
                    hook_shutdown as *mut c_void,
                )
                .map_err(|e| format!("GAME_ENGINE_SHUTDOWN hook: {e:?}"))?;
                ORIG_SHUTDOWN.store(orig_sd as usize, Ordering::SeqCst);
            }
            crate::chat::hooks::install(&addrs)?;
            crate::effects::install(&addrs)?;
            crate::hud::install(&addrs)?;
            crate::input::wndproc::install(&addrs)?;
            unsafe {
                minhook::MinHook::enable_all_hooks()
                    .map_err(|e| format!("enable_all_hooks: {e:?}"))?;
            }
            Ok(())
        })();

        match hook_result {
            Ok(()) => {
                let count = crate::emotes::registry::registry().emotes.len();
                log_line(&format!(
                    "wkChatters initialized cleanly ({count} emotes loaded, draw-only mode)"
                ));
            }
            Err(e) => {
                unsafe {
                    let _ = minhook::MinHook::disable_all_hooks();
                }
                log_error(&format!("hook install failed, disabled safely: {e}"));
            }
        }
    }

    unsafe extern "system" fn hook_shutdown(state_buf: *mut u8) {
        // Clear all cached pointers, active effects, and match BitGrids BEFORE WA frees game state.
        let _ = std::panic::catch_unwind(|| {
            crate::hud::clear();
            crate::effects::clear();
            crate::chat::hooks::clear_pending();
            crate::emotes::registry::clear_cache();
        });
        let orig_addr = ORIG_SHUTDOWN.load(Ordering::SeqCst);
        if orig_addr != 0 {
            let orig: unsafe extern "system" fn(*mut u8) = std::mem::transmute(orig_addr);
            orig(state_buf);
        }
    }
}
