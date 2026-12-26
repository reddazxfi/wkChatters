//! Local-only SFX playback via Win32 `PlaySoundW(SND_MEMORY | SND_ASYNC)`.
//! Never touches WA's `DSSound` or simulation RNG -> zero desync.

use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    Tomato,
    Confetti,
    Fah,
    ThoughtPop,
    VineBoom,
    LaughingCat,
}

const WAV_TOMATO: &[u8] = include_bytes!("../assets/sounds/tomato.wav");
const WAV_CONFETTI: &[u8] = include_bytes!("../assets/sounds/confetti.wav");
const WAV_FAH: &[u8] = include_bytes!("../assets/sounds/fah.wav");
const WAV_POP: &[u8] = include_bytes!("../assets/sounds/pop.wav");
const WAV_VINE: &[u8] = include_bytes!("../assets/sounds/vine.wav");
const WAV_LAUGHING_CAT: &[u8] = include_bytes!("../assets/sounds/laughing_cat.wav");

struct SoundBank {
    tomato: Vec<u8>,
    confetti: Vec<u8>,
    fah: Vec<u8>,
    pop: Vec<u8>,
    vine: Vec<u8>,
    laughing_cat: Vec<u8>,
}

impl SoundBank {
    fn load() -> Self {
        let dir = crate::paths::custom_sounds_dir();
        let load_or = |file: &str, fallback: &[u8]| -> Vec<u8> {
            let p = dir.join(file);
            if let Ok(bytes) = std::fs::read(&p) {
                if bytes.len() > 44 && &bytes[0..4] == b"RIFF" {
                    return bytes;
                }
            }
            fallback.to_vec()
        };
        Self {
            tomato: load_or("tomato.wav", WAV_TOMATO),
            confetti: load_or("confetti.wav", WAV_CONFETTI),
            fah: load_or("fah.wav", WAV_FAH),
            pop: load_or("pop.wav", WAV_POP),
            vine: load_or("vine.wav", WAV_VINE),
            laughing_cat: load_or("laughing_cat.wav", WAV_LAUGHING_CAT),
        }
    }
}

static BANK: OnceLock<SoundBank> = OnceLock::new();

pub fn play(kind: SoundKind) {
    let cfg = crate::config::get();
    if !cfg.sounds_enabled {
        return;
    }
    let allowed = match kind {
        SoundKind::Tomato => cfg.sound_tomato,
        SoundKind::Confetti => cfg.sound_confetti,
        SoundKind::Fah => cfg.sound_fah,
        SoundKind::ThoughtPop => cfg.sound_thought_pop,
        SoundKind::VineBoom => cfg.sound_vine,
        SoundKind::LaughingCat => cfg.sound_laughing_cat,
    };
    if !allowed {
        return;
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        let bank = BANK.get_or_init(SoundBank::load);
        let buf = match kind {
            SoundKind::Tomato => &bank.tomato,
            SoundKind::Confetti => &bank.confetti,
            SoundKind::Fah => &bank.fah,
            SoundKind::ThoughtPop => &bank.pop,
            SoundKind::VineBoom => &bank.vine,
            SoundKind::LaughingCat => &bank.laughing_cat,
        };
        if !buf.is_empty() {
            let _ = PlaySoundW(buf.as_ptr() as *const u16, std::ptr::null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (kind, &BANK);
    }
}
