//! Byte-verified WA 3.8.1 signatures and runtime resolver.
//!
//! Every runtime hook uses a non-destructive `E8 rel32` call site instead of a
//! function-prologue detour so legacy WormKit modules can scan and hook freely.

use super::pe::{find_unique, parse_pattern, PeImage};

#[derive(Debug, Clone, Copy)]
pub enum Derive {
    Match,
    Abs32 { operand: usize },
    CallSite { opcode_offset: usize },
    Rel32Target { opcode_offset: usize },
}

#[derive(Debug, Clone, Copy)]
pub struct Locator {
    pub name: &'static str,
    pub section: &'static str,
    pub pattern: &'static str,
    pub derive: Derive,
    pub reference_va: u32,
}

pub const LOCATORS: &[Locator] = &[
    Locator {
        name: "G_GAME_SESSION",
        section: ".text",
        pattern: "75 49 80 3D ?? ?? ?? ?? 00 74 29 A1 ?? ?? ?? ?? 85 C0 74 0A 83 78 2C 00 75 04 33 C0 EB 05 B8 01 00 00 00 33 C9 85 C0 0F",
        derive: Derive::Abs32 { operand: 12 },
        reference_va: 0x007A_0884,
    },
    Locator {
        name: "G_WA_GAME_HWND",
        section: ".text",
        pattern: "8B 15 ?? ?? ?? ?? 68 ?? ?? ?? ?? 6A FC 52 A3 ?? ?? ?? ?? FF 15",
        derive: Derive::Abs32 { operand: 2 },
        reference_va: 0x006B_390C,
    },
    Locator {
        name: "GAME_ON_CHAT_INPUT",
        section: ".text",
        pattern: "C6 44 01 28 00 83 C0 28 52 8B CD E8 ?? ?? ?? ?? 85 C0 0F 84 ?? ?? ?? ?? 8B 4D 24",
        derive: Derive::Rel32Target { opcode_offset: 11 },
        reference_va: 0x0052_B730,
    },
    Locator {
        name: "RQ_DISPATCH_CALL",
        section: ".text",
        pattern: "8B 51 04 8D 44 24 20 50 8B 81 24 05 00 00 52 E8 ?? ?? ?? ?? 8B B7 88 04 00 00 8B 96",
        derive: Derive::CallSite { opcode_offset: 0x0F },
        reference_va: 0x0053_40AF,
    },
    Locator {
        name: "SHUTDOWN_CALL",
        section: ".text",
        pattern: "8B 42 20 6A 01 FF D0 8B 4C 24 34 51 E8 ?? ?? ?? ?? 8B 0D ?? ?? ?? ?? 3B CB 74 08",
        derive: Derive::CallSite { opcode_offset: 12 },
        reference_va: 0x0057_313F,
    },
    Locator {
        name: "POST_HUD_CALL",
        section: ".text",
        pattern: "8B C7 E8 ?? ?? ?? ?? 8B C7 E8 ?? ?? ?? ?? 57 E8 ?? ?? ?? ?? 57 E8 ?? ?? ?? ?? 5F 5E 5D",
        derive: Derive::CallSite { opcode_offset: 9 },
        reference_va: 0x0053_4492,
    },
    Locator {
        name: "PCD_CALL_1",
        section: ".text",
        pattern: "8D 4C 24 24 51 50 8B 44 24 20 52 8B FE E8 ?? ?? ?? ?? 8B 84 24 28 04 00 00",
        derive: Derive::CallSite { opcode_offset: 13 },
        reference_va: 0x0052_B59C,
    },
    Locator {
        name: "PCD_CALL_2",
        section: ".text",
        pattern: "8B 44 24 14 51 52 C7 45 1C 64 00 00 00 E8 ?? ?? ?? ?? 38 9F 91 04 00 00",
        derive: Derive::CallSite { opcode_offset: 13 },
        reference_va: 0x0052_F210,
    },
    Locator {
        name: "SHOW_IN_PCD_CALL",
        section: ".text",
        pattern: "97 98 02 00 00 83 C4 14 53 50 52 57 E8 ?? ?? ?? ?? 5E 5D 5B 81 C4 0C 04 00 00 C2 0C 00",
        derive: Derive::CallSite { opcode_offset: 12 },
        reference_va: 0x0052_B097,
    },
    Locator {
        name: "SHOW_IN_ME_CALL",
        section: ".text",
        pattern: "83 C4 0C 6A 01 8D 44 24 1C 50 53 57 E8 ?? ?? ?? ?? 5E 5D 5B 81 C4 0C 04 00 00 C2 0C 00",
        derive: Derive::CallSite { opcode_offset: 12 },
        reference_va: 0x0052_B423,
    },
    Locator {
        name: "PROC_CHAT_OFFLINE",
        section: ".text",
        pattern: "AE 10 04 00 00 74 34 8B 46 28 50 56 E8 ?? ?? ?? ?? 8B 46 28 39 68 18",
        derive: Derive::CallSite { opcode_offset: 12 },
        reference_va: 0x0052_CB1C,
    },
    Locator {
        name: "PROC_CHAT_ONLINE",
        section: ".text",
        pattern: "84 04 00 00 02 74 62 8B 47 28 50 57 E8 ?? ?? ?? ?? 8B 47 28 39 70 18 74 50",
        derive: Derive::CallSite { opcode_offset: 12 },
        reference_va: 0x0052_DD45,
    },
];

#[derive(Debug, Clone, Copy, Default)]
pub struct ResolvedAddrs {
    pub g_game_session: usize,
    pub g_wa_game_hwnd: usize,
    pub game_on_chat_input: usize,
    pub rq_dispatch_call: usize,
    pub shutdown_call: usize,
    pub post_hud_call: usize,
    pub pcd_call_1: usize,
    pub pcd_call_2: usize,
    pub show_in_pcd_call: usize,
    pub show_in_me_call: usize,
    pub proc_chat_offline: usize,
    pub proc_chat_online: usize,
}

pub fn resolve_va(pe: &PeImage<'_>, loc: &Locator) -> Result<u32, String> {
    let sec = pe
        .section(loc.section)
        .ok_or_else(|| format!("{}: missing section {}", loc.name, loc.section))?;
    let data = pe
        .section_bytes(sec)
        .ok_or_else(|| format!("{}: unreadable section {}", loc.name, loc.section))?;
    let pat = parse_pattern(loc.pattern)?;
    let off = find_unique(data, &pat).map_err(|e| format!("{}: {e}", loc.name))?;
    let base = pe.base_addr() as u32;
    match loc.derive {
        Derive::Match => Ok(base + sec.virtual_address + off as u32),
        Derive::Abs32 { operand } => {
            let at = off + operand;
            if at + 4 > data.len() {
                return Err(format!("{}: abs32 operand out of bounds", loc.name));
            }
            let va = u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
            Ok(va)
        }
        Derive::CallSite { opcode_offset } => {
            Ok(base + sec.virtual_address + off as u32 + opcode_offset as u32)
        }
        Derive::Rel32Target { opcode_offset } => {
            let at = off + opcode_offset;
            if at + 5 > data.len() {
                return Err(format!("{}: rel32 call out of bounds", loc.name));
            }
            if data[at] != 0xE8 {
                return Err(format!("{}: expected 0xE8 CALL, got {:#04x}", loc.name, data[at]));
            }
            let rel = i32::from_le_bytes([
                data[at + 1],
                data[at + 2],
                data[at + 3],
                data[at + 4],
            ]);
            let site_va = base + sec.virtual_address + at as u32;
            Ok((site_va + 5).wrapping_add(rel as u32))
        }
    }
}

pub fn resolve_all(pe: &PeImage<'_>, runtime_base: usize) -> Result<ResolvedAddrs, String> {
    let delta = if pe.is_mapped() {
        0
    } else {
        runtime_base.wrapping_sub(pe.image_base as usize)
    };
    let get = |name: &str| -> Result<usize, String> {
        let loc = LOCATORS
            .iter()
            .find(|l| l.name == name)
            .ok_or_else(|| format!("unknown locator {name}"))?;
        let va = resolve_va(pe, loc)? as usize;
        Ok(va.wrapping_add(delta))
    };
    Ok(ResolvedAddrs {
        g_game_session: get("G_GAME_SESSION")?,
        g_wa_game_hwnd: get("G_WA_GAME_HWND")?,
        game_on_chat_input: get("GAME_ON_CHAT_INPUT")?,
        rq_dispatch_call: get("RQ_DISPATCH_CALL")?,
        shutdown_call: get("SHUTDOWN_CALL")?,
        post_hud_call: get("POST_HUD_CALL")?,
        pcd_call_1: get("PCD_CALL_1")?,
        pcd_call_2: get("PCD_CALL_2")?,
        show_in_pcd_call: get("SHOW_IN_PCD_CALL")?,
        show_in_me_call: get("SHOW_IN_ME_CALL")?,
        proc_chat_offline: get("PROC_CHAT_OFFLINE")?,
        proc_chat_online: get("PROC_CHAT_ONLINE")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn all_signatures_match_wa_381_uniquely() {
        let wa_path = Path::new(r"C:\Users\lucia\Documents\GitHub\WormForgeNew\myre\WA.exe");
        if !wa_path.exists() {
            return;
        }
        let bytes = std::fs::read(wa_path).expect("read WA.exe");
        let pe = PeImage::parse(&bytes).expect("parse WA.exe PE");
        for loc in LOCATORS {
            let va = resolve_va(&pe, loc).unwrap_or_else(|e| panic!("failed {e}"));
            assert_eq!(
                va, loc.reference_va,
                "locator {} resolved to {va:#010x}, expected {:#010x}",
                loc.name, loc.reference_va
            );
        }

        // Verify every CallSite locator has opcode 0xE8 and targets the exact WA 3.8.1 function.
        let text = pe.section(".text").unwrap();
        let data = pe.section_bytes(text).unwrap();
        let expected_targets = [
            ("RQ_DISPATCH_CALL", 0x0054_2350u32),
            ("SHUTDOWN_CALL", 0x0056_DCD0u32),
            ("POST_HUD_CALL", 0x0053_4E00u32),
            ("PCD_CALL_1", 0x0052_AF70u32),
            ("PCD_CALL_2", 0x0052_AF70u32),
            ("SHOW_IN_PCD_CALL", 0x0052_ACB0u32),
            ("SHOW_IN_ME_CALL", 0x0052_ACB0u32),
            ("PROC_CHAT_OFFLINE", 0x0052_C140u32),
            ("PROC_CHAT_ONLINE", 0x0052_C140u32),
        ];
        for (name, exp_target) in expected_targets {
            let loc = LOCATORS.iter().find(|l| l.name == name).unwrap();
            let site_va = resolve_va(&pe, loc).unwrap();
            let off = (site_va - pe.image_base - text.virtual_address) as usize;
            assert_eq!(data[off], 0xE8, "{name}: expected CALL rel32 (0xE8)");
            let rel = i32::from_le_bytes([
                data[off + 1],
                data[off + 2],
                data[off + 3],
                data[off + 4],
            ]);
            let target = (site_va + 5).wrapping_add(rel as u32);
            assert_eq!(
                target, exp_target,
                "{name}: expected call target {exp_target:#010x}, got {target:#010x}"
            );
        }
    }
}
