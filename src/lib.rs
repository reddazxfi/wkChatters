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

    /// Read WA.exe's `VS_FIXEDFILEINFO` FileVersion resource (works identically on
    /// Steam, GOG, CD, and cracked builds without checking hashes or timestamps).
    fn read_wa_version() -> Option<(u16, u16, u16, u16)> {
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
        };
        use windows_sys::Win32::System::LibraryLoader::GetModuleFileNameW;

        let mut path_buf = [0u16; 1024];
        let len = unsafe { GetModuleFileNameW(std::ptr::null_mut(), path_buf.as_mut_ptr(), path_buf.len() as u32) };
        if len == 0 || len as usize >= path_buf.len() {
            return None;
        }
        let mut handle = 0u32;
        let info_size = unsafe { GetFileVersionInfoSizeW(path_buf.as_ptr(), &mut handle) };
        if info_size == 0 {
            return None;
        }
        let mut buf = vec![0u8; info_size as usize];
        if unsafe { GetFileVersionInfoW(path_buf.as_ptr(), 0, info_size, buf.as_mut_ptr() as *mut c_void) } == 0 {
            return None;
        }
        let sub_block: [u16; 2] = [b'\\' as u16, 0];
        let mut ptr: *mut c_void = std::ptr::null_mut();
        let mut val_len = 0u32;
        if unsafe { VerQueryValueW(buf.as_ptr() as *const c_void, sub_block.as_ptr(), &mut ptr, &mut val_len) } == 0
            || ptr.is_null()
            || (val_len as usize) < std::mem::size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        let info = unsafe { *(ptr as *const VS_FIXEDFILEINFO) };
        let maj = (info.dwFileVersionMS >> 16) as u16;
        let min = (info.dwFileVersionMS & 0xFFFF) as u16;
        let patch = (info.dwFileVersionLS >> 16) as u16;
        let build = (info.dwFileVersionLS & 0xFFFF) as u16;
        Some((maj, min, patch, build))
    }

    fn init() {
        let cfg = crate::config::load();
        if !cfg.enabled {
            log_line("disabled by wkChatters.ini");
            return;
        }
        if let Some((maj, min, patch, _)) = read_wa_version() {
            if (maj, min, patch) != (3, 8, 1) {
                log_error(&format!(
                    "unsupported WA version {maj}.{min}.{patch} (expected 3.8.1); disabling safely"
                ));
                return;
            }
        }
        let base = unsafe { GetModuleHandleW(std::ptr::null()) as usize };
        if base == 0 {
            log_error("GetModuleHandleW(NULL) returned 0");
            return;
        }
        // Scan the live mapped module directly in memory (zero disk reads, works on
        // Steam, GOG, CD, cracked, and packed/DRM-wrapped WA 3.8.1 executables).
        let pe = match unsafe { PeImage::from_loaded_module(base) } {
            Ok(p) => p,
            Err(e) => {
                log_error(&format!("PE header parse failed: {e}"));
                return;
            }
        };
        let addrs = match signatures::resolve_all(&pe, base) {
            Ok(a) => a,
            Err(e) => {
                log_error(&format!("unsupported WA build (signature check failed): {e}"));
                return;
            }
        };
        crate::audio::init(addrs.g_game_session);

        let mut batch = crate::wa::patch::PatchBatch::new();
        let hook_result = (|| -> Result<(), String> {
            unsafe {
                batch.patch(
                    addrs.shutdown_call,
                    hook_shutdown as *const () as usize,
                    &ORIG_SHUTDOWN,
                )?;
            }
            crate::chat::hooks::install(&addrs, &mut batch)?;
            crate::effects::install(&addrs, &mut batch)?;
            crate::hud::install(&addrs, &mut batch)?;
            crate::input::wndproc::install(&addrs)?;
            Ok(())
        })();

        match hook_result {
            Ok(()) => {
                let count = crate::emotes::registry::registry().emotes.len();
                log_line(&format!(
                    "wkChatters initialized cleanly ({count} emotes loaded, non-destructive call-site chains + Win32 subclass, 0 prologue detours)"
                ));
            }
            Err(e) => {
                unsafe {
                    batch.rollback();
                }
                log_error(&format!("hook install failed, rolled back safely: {e}"));
            }
        }
    }

    unsafe extern "system" fn hook_shutdown(state_buf: *mut u8) {
        // Clear all cached pointers, active effects, subclass, and match BitGrids BEFORE WA frees game state.
        let _ = std::panic::catch_unwind(|| {
            crate::audio::stop();
            crate::input::wndproc::detach();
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
