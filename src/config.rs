//! `wkChatters.ini` configuration loader.

use std::sync::RwLock;

#[derive(Debug, Clone)]
pub struct Config {
    pub enabled: bool,
    pub hotkey_vk: u8,
    pub allow_hud_on_own_turn: bool,
    pub custom_emotes: bool,
    pub dither: bool,
    pub spam_count: usize,
    pub max_particles: usize,
    pub cooldown_ms: u64,
    pub thought_duration_ms: u64,
    pub tomato_splat_ms: u64,
    pub inline_emotes: bool,
    pub autocomplete: bool,
    pub auto_unignore_emotes: bool,
    pub sounds_enabled: bool,
    pub sound_tomato: bool,
    pub sound_confetti: bool,
    pub sound_fah: bool,
    #[allow(dead_code)]
    pub sound_thought_pop: bool,
    pub sound_vine: bool,
    pub sound_laughing_cat: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: true,
            hotkey_vk: b'T',
            allow_hud_on_own_turn: true,
            custom_emotes: true,
            dither: true,
            spam_count: 12,
            max_particles: 128,
            cooldown_ms: 800,
            thought_duration_ms: 3200,
            tomato_splat_ms: 2600,
            inline_emotes: true,
            autocomplete: true,
            auto_unignore_emotes: true,
            sounds_enabled: true,
            sound_tomato: true,
            sound_confetti: true,
            sound_fah: true,
            sound_thought_pop: false,
            sound_vine: true,
            sound_laughing_cat: true,
        }
    }
}

static CONFIG: RwLock<Option<Config>> = RwLock::new(None);

pub fn get() -> Config {
    if let Ok(g) = CONFIG.read() {
        if let Some(c) = g.as_ref() {
            return c.clone();
        }
    }
    Config::default()
}

pub const DEFAULT_INI: &str = r#"[general]
enabled=1
hotkey=T
allow_hud_on_own_turn=1
custom_emotes=1
dither=1

[effects]
spam_count=12
max_particles=128
cooldown_ms=800
thought_duration_ms=3200
tomato_splat_ms=2600

[chat]
inline_emotes=1
autocomplete=1
auto_unignore_emotes=1

[sounds]
enabled=1
tomato=1
confetti=1
fah=1
thought_pop=0
vine=1
laughing_cat=1
"#;

pub fn load() -> Config {
    let mut cfg = Config::default();
    let path = crate::paths::ini_path();
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            cfg = parse_ini(&text);
        }
        Err(_) => {
            if !path.exists() {
                let _ = std::fs::write(&path, DEFAULT_INI);
            }
        }
    }
    if let Ok(mut g) = CONFIG.write() {
        *g = Some(cfg.clone());
    }
    cfg
}

pub fn parse_ini(text: &str) -> Config {
    let mut cfg = Config::default();
    let mut section = String::new();
    for raw in text.lines() {
        let line = raw.split([';', '#']).next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(inner) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = inner.trim().to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        let parse_bool = |s: &str| matches!(s.to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on");
        match (section.as_str(), key.as_str()) {
            ("general", "enabled") => cfg.enabled = parse_bool(val),
            ("general", "hotkey") => {
                if let Some(vk) = parse_vk(val) {
                    cfg.hotkey_vk = vk;
                }
            }
            ("general", "allow_hud_on_own_turn") => cfg.allow_hud_on_own_turn = parse_bool(val),
            ("general", "custom_emotes") => cfg.custom_emotes = parse_bool(val),
            ("general", "dither") => cfg.dither = parse_bool(val),
            ("effects", "spam_count") => {
                if let Ok(n) = val.parse::<usize>() {
                    cfg.spam_count = n.clamp(1, 32);
                }
            }
            ("effects", "max_particles") => {
                if let Ok(n) = val.parse::<usize>() {
                    cfg.max_particles = n.clamp(12, 512);
                }
            }
            ("effects", "cooldown_ms") => {
                if let Ok(n) = val.parse::<u64>() {
                    cfg.cooldown_ms = n.clamp(0, 10_000);
                }
            }
            ("effects", "thought_duration_ms") => {
                if let Ok(n) = val.parse::<u64>() {
                    cfg.thought_duration_ms = n.clamp(1000, 10_000);
                }
            }
            ("effects", "tomato_splat_ms") => {
                if let Ok(n) = val.parse::<u64>() {
                    cfg.tomato_splat_ms = n.clamp(500, 10_000);
                }
            }
            ("chat", "inline_emotes") => cfg.inline_emotes = parse_bool(val),
            ("chat", "autocomplete") => cfg.autocomplete = parse_bool(val),
            ("chat", "auto_unignore_emotes") => cfg.auto_unignore_emotes = parse_bool(val),
            ("sounds", "enabled") => cfg.sounds_enabled = parse_bool(val),
            ("sounds", "tomato") => cfg.sound_tomato = parse_bool(val),
            ("sounds", "confetti") => cfg.sound_confetti = parse_bool(val),
            ("sounds", "fah") => cfg.sound_fah = parse_bool(val),
            ("sounds", "thought_pop") => cfg.sound_thought_pop = parse_bool(val),
            ("sounds", "vine") => cfg.sound_vine = parse_bool(val),
            ("sounds", "laughing_cat") => cfg.sound_laughing_cat = parse_bool(val),
            _ => {}
        }
    }
    cfg
}

fn parse_vk(val: &str) -> Option<u8> {
    let up = val.trim().to_ascii_uppercase();
    if up.len() == 1 {
        let b = up.as_bytes()[0];
        if b.is_ascii_alphanumeric() {
            return Some(b);
        }
    }
    if let Some(hex) = up.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16).ok();
    }
    if let Some(f) = up.strip_prefix('F') {
        if let Ok(n) = f.parse::<u8>() {
            if (1..=12).contains(&n) {
                return Some(0x6F + n); // VK_F1 = 0x70
            }
        }
    }
    up.parse::<u8>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ini_defaults_and_overrides() {
        let cfg = parse_ini(
            r#"
            [general]
            hotkey = Y
            dither = 0
            [effects]
            spam_count = 16
            cooldown_ms = 500
            [sounds]
            fah = 1
            tomato = 0
            "#,
        );
        assert_eq!(cfg.hotkey_vk, b'Y');
        assert!(!cfg.dither);
        assert_eq!(cfg.spam_count, 16);
        assert_eq!(cfg.cooldown_ms, 500);
        assert!(cfg.sound_fah);
        assert!(!cfg.sound_tomato);
        assert!(cfg.inline_emotes);
        assert!(cfg.auto_unignore_emotes);

        let off = parse_ini("[chat]\nauto_unignore_emotes = 0\n");
        assert!(!off.auto_unignore_emotes);

        let def_ini = parse_ini(DEFAULT_INI);
        assert!(def_ini.auto_unignore_emotes);
        assert!(!def_ini.sound_thought_pop);
    }
}
