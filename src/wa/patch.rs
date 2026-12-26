//! Non-destructive `E8 rel32` call-site chaining helper with rollback support.
//!
//! Never touches WA function prologues — reads the existing `rel32` target at each
//! caller's `CALL` instruction, stores it for chaining, and rewrites only the 4-byte
//! displacement. Legacy WormKit modules scanning or detouring function entries stay intact.

#[cfg(all(target_os = "windows", target_arch = "x86"))]
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug, Clone, Copy)]
pub struct PatchedCall {
    pub site: usize,
    pub orig_target: usize,
}

#[derive(Debug, Default)]
pub struct PatchBatch {
    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    applied: Vec<PatchedCall>,
}

impl PatchBatch {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    pub unsafe fn patch(
        &mut self,
        site: usize,
        hook_fn: usize,
        orig_slot: &AtomicUsize,
    ) -> Result<(), String> {
        let p = patch_call_e8(site, hook_fn, orig_slot)?;
        self.applied.push(p);
        Ok(())
    }

    #[cfg(all(target_os = "windows", target_arch = "x86"))]
    pub unsafe fn rollback(self) {
        for p in self.applied.into_iter().rev() {
            let _ = restore_call_e8(p);
        }
    }

    #[cfg(not(all(target_os = "windows", target_arch = "x86")))]
    pub unsafe fn rollback(self) {}
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub unsafe fn patch_call_e8(
    site: usize,
    hook_fn: usize,
    orig_slot: &AtomicUsize,
) -> Result<PatchedCall, String> {
    let opcode = std::ptr::read_unaligned(site as *const u8);
    if opcode != 0xE8 {
        return Err(format!("expected 0xE8 CALL at {site:#x}, got {opcode:#04x}"));
    }
    let old_rel = std::ptr::read_unaligned((site + 1) as *const i32);
    let old_target = (site + 5).wrapping_add(old_rel as usize);
    // Publish original target BEFORE rewriting the call operand.
    orig_slot.store(old_target, Ordering::SeqCst);

    write_rel32(site, hook_fn)?;
    Ok(PatchedCall {
        site,
        orig_target: old_target,
    })
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub unsafe fn restore_call_e8(p: PatchedCall) -> Result<(), String> {
    write_rel32(p.site, p.orig_target)
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe fn write_rel32(site: usize, target: usize) -> Result<(), String> {
    use windows_sys::Win32::System::Diagnostics::Debug::FlushInstructionCache;
    use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    let new_rel = (target as isize - (site as isize + 5)) as i32;
    let mut old_prot = 0u32;
    if VirtualProtect(
        site as *const std::ffi::c_void,
        5,
        PAGE_EXECUTE_READWRITE,
        &mut old_prot,
    ) == 0
    {
        return Err(format!("VirtualProtect failed at {site:#x}"));
    }
    std::ptr::write_unaligned((site + 1) as *mut i32, new_rel);
    let mut ignored = 0u32;
    let _ = VirtualProtect(site as *const std::ffi::c_void, 5, old_prot, &mut ignored);
    FlushInstructionCache(GetCurrentProcess(), site as *const std::ffi::c_void, 5);
    Ok(())
}
