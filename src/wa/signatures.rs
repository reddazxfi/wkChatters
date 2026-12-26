//! Byte-verified WA 3.8.1 signatures and runtime resolver.

use super::pe::{find_unique, parse_pattern, PeImage};

#[derive(Debug, Clone, Copy)]
pub enum Derive {
    Match,
    Abs32 { operand: usize },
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
        name: "PLAYER_CHAT_DISPLAY",
        section: ".text",
        pattern: "81 EC 0C 04 00 00 53 55 8B AC 24 1C 04 00 00 56 8B F0 85 F6 7C 26 8B 87 88 04 00 00",
        derive: Derive::Match,
        reference_va: 0x0052_AF70,
    },
    Locator {
        name: "SHOW_CHAT_MESSAGE",
        section: ".text",
        pattern: "81 EC 4C 02 00 00 53 55 8B AC 24 58 02 00 00 80 BD 90 04 00 00 00 8B 85 88 04 00 00",
        derive: Derive::Match,
        reference_va: 0x0052_ACB0,
    },
    Locator {
        name: "GAME_PROCESS_CHAT",
        section: ".text",
        pattern: "81 EC 34 04 00 00 53 55 8B AC 24 40 04 00 00 8B 85 88 04 00 00 8B 08 8B 51 04 8B 02",
        derive: Derive::Match,
        reference_va: 0x0052_C140,
    },
    Locator {
        name: "GAME_ON_CHAT_INPUT",
        section: ".text",
        pattern: "81 EC 3C 08 00 00 55 56 57 8B F8 8A 07 84 C0 8B F1 0F 84 ?? ?? ?? ?? 3C 2F 0F 85",
        derive: Derive::Match,
        reference_va: 0x0052_B730,
    },
    Locator {
        name: "GAME_RENDER_RQ_CALL",
        section: ".text",
        pattern: "8B 51 04 8D 44 24 20 50 8B 81 24 05 00 00 52 E8 ?? ?? ?? ?? 8B B7 88 04 00 00 8B 96",
        derive: Derive::Match,
        reference_va: 0x0053_40A0,
    },
    Locator {
        name: "GAME_RENDER_POST_HUD",
        section: ".text",
        pattern: "83 EC 08 53 56 57 8B F8 8B 87 84 04 00 00 83 F8 03 74 09 83 F8 02 0F 85 F0 00 00 00",
        derive: Derive::Match,
        reference_va: 0x0053_4E00,
    },
    Locator {
        name: "WA_WINDOW_PROC",
        section: ".text",
        pattern: "55 8B EC 83 E4 F8 81 EC 9C 00 00 00 83 3D ?? ?? ?? ?? 00 53 56 8B 75 0C 57 74 6B 83 3D ?? ?? ?? ?? 00 75 62",
        derive: Derive::Match,
        reference_va: 0x0057_2660,
    },
    Locator {
        name: "SET_TEXTBOX_TEXT",
        section: ".text",
        pattern: "6A FF 68 ?? ?? ?? ?? 64 A1 00 00 00 00 50 8B 44 24 18 64 89 25 00 00 00 00 83 EC 10 53 8B 5C 24",
        derive: Derive::Match,
        reference_va: 0x004F_B070,
    },
    Locator {
        name: "GAME_ENGINE_SHUTDOWN",
        section: ".text",
        pattern: "57 8B 3D ?? ?? ?? ?? 83 BF B8 00 00 00 00 C7 47 24 00 00 00 00 74 ?? E8 ?? ?? ?? ?? 8B 8F B4 00",
        derive: Derive::Match,
        reference_va: 0x0056_DCD0,
    },
];

/// Offset of the `E8 rel32` call to `RQ_DISPATCH` inside `GAME_RENDER_RQ_CALL`.
pub const RQ_CALL_OPCODE_OFFSET: usize = 0x0F;

#[derive(Debug, Clone, Copy, Default)]
pub struct ResolvedAddrs {
    pub g_game_session: usize,
    pub player_chat_display: usize,
    pub show_chat_message: usize,
    pub game_process_chat: usize,
    pub game_on_chat_input: usize,
    pub game_render_rq_call_site: usize,
    pub game_render_post_hud: usize,
    pub wa_window_proc: usize,
    pub set_textbox_text: usize,
    pub game_engine_shutdown: usize,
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
    match loc.derive {
        Derive::Match => Ok(pe.image_base + sec.virtual_address + off as u32),
        Derive::Abs32 { operand } => {
            let at = off + operand;
            if at + 4 > data.len() {
                return Err(format!("{}: abs32 operand out of bounds", loc.name));
            }
            let va = u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
            Ok(va)
        }
    }
}

pub fn resolve_all(pe: &PeImage<'_>, runtime_base: usize) -> Result<ResolvedAddrs, String> {
    let delta = runtime_base.wrapping_sub(pe.image_base as usize);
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
        player_chat_display: get("PLAYER_CHAT_DISPLAY")?,
        show_chat_message: get("SHOW_CHAT_MESSAGE")?,
        game_process_chat: get("GAME_PROCESS_CHAT")?,
        game_on_chat_input: get("GAME_ON_CHAT_INPUT")?,
        game_render_rq_call_site: get("GAME_RENDER_RQ_CALL")? + RQ_CALL_OPCODE_OFFSET,
        game_render_post_hud: get("GAME_RENDER_POST_HUD")?,
        wa_window_proc: get("WA_WINDOW_PROC")?,
        set_textbox_text: get("SET_TEXTBOX_TEXT")?,
        game_engine_shutdown: get("GAME_ENGINE_SHUTDOWN")?,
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
        // Double-check RQ_DISPATCH call site opcode
        let rq_va = resolve_va(&pe, LOCATORS.iter().find(|l| l.name == "GAME_RENDER_RQ_CALL").unwrap()).unwrap();
        let text = pe.section(".text").unwrap();
        let off = (rq_va - pe.image_base - text.virtual_address) as usize + RQ_CALL_OPCODE_OFFSET;
        let data = pe.section_bytes(text).unwrap();
        assert_eq!(data[off], 0xE8, "expected CALL rel32 at RQ_CALL_OPCODE_OFFSET");
        let rel = i32::from_le_bytes([data[off + 1], data[off + 2], data[off + 3], data[off + 4]]);
        let target = (rq_va + RQ_CALL_OPCODE_OFFSET as u32 + 5).wrapping_add(rel as u32);
        assert_eq!(target, 0x0054_2350, "expected call target RQ_DISPATCH 0x00542350");
    }
}
