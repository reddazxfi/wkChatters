//! Local-only SFX playback via Win32 `PlaySoundW(SND_MEMORY | SND_ASYNC)`.
//!
//! Scales PCM samples dynamically to match WA's live `DSSound` master SFX volume
//! (`0x00573D50` / `+0x8A4`, exact 65-entry centibel curve from `WA.exe 0x6A6A60`)
//! with an additional 25% dampening so meme SFX sit comfortably in the mix.
//! Never writes to WA's `DSSound` or simulation RNG -> zero desync.

use std::collections::HashSet;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Default)]
struct TurnSoundGate {
    last_active: Option<(u32, u32)>,
    played_senders: HashSet<i32>,
}

impl TurnSoundGate {
    fn observe_active_turn(&mut self, active: Option<(u32, u32)>) {
        if let Some(cur) = active {
            if self.last_active != Some(cur) {
                self.played_senders.clear();
            }
        }
        self.last_active = active;
    }

    fn try_claim(&mut self, sender: i32) -> bool {
        self.played_senders.insert(sender)
    }

    #[cfg(target_os = "windows")]
    fn reset(&mut self) {
        self.last_active = None;
        self.played_senders.clear();
    }
}

static TURN_GATE: Mutex<Option<TurnSoundGate>> = Mutex::new(None);

pub fn observe_active_turn(active: Option<(u32, u32)>) {
    if let Ok(mut g) = TURN_GATE.lock() {
        g.get_or_insert_with(TurnSoundGate::default)
            .observe_active_turn(active);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundKind {
    Tomato,
    Confetti,
    Fah,
    VineBoom,
    LaughingCat,
}

/// Extra 25% dampening applied on top of WA's live SFX volume.
pub const DAMPEN_FACTOR: f32 = 0.75;

/// WA 3.8.1's attenuation table (`WA.exe 0x6A6A60`): DirectSound centibels
/// (`1000 * log2(i / 64)`, hundredths of a dB). Entry 0 is silence, 64 is 0 dB.
const DB_TABLE: [i16; 65] = [
    -10000, -6000, -5000, -4415, -4000, -3678, -3415, -3192, -3000, -2830, -2678, -2540, -2415,
    -2299, -2192, -2093, -2000, -1912, -1830, -1752, -1678, -1607, -1540, -1476, -1415, -1356,
    -1299, -1245, -1192, -1142, -1093, -1045, -1000, -955, -912, -870, -830, -790, -752, -714,
    -678, -642, -607, -573, -540, -508, -476, -445, -415, -385, -356, -327, -299, -272, -245,
    -218, -192, -167, -142, -117, -93, -69, -45, -22, 0,
];

/// Convert WA's `DSSound` master volume (Fixed 16.16, `0..=0x10000`) to linear PCM
/// amplitude using WA's own centibel curve, then apply 25% additional dampening.
pub fn effective_gain_from_wa_fixed(raw_master: i32) -> f32 {
    let clamped = raw_master.clamp(0, 0x10000);
    let idx = (clamped >> 10) as usize;
    if clamped <= 0 || idx == 0 {
        return 0.0;
    }
    let centibels = DB_TABLE[idx.min(64)] as f32;
    let wa_gain = 10.0_f32.powf(centibels / 2000.0);
    (wa_gain * DAMPEN_FACTOR).clamp(0.0, 1.0)
}

/// Scale uncompressed PCM samples in a RIFF/WAVE buffer by `gain` (supports 8-bit and 16-bit PCM).
pub fn scale_wav_pcm(src: &[u8], gain: f32) -> Option<Vec<u8>> {
    if src.len() < 44 || &src[0..4] != b"RIFF" || &src[8..12] != b"WAVE" {
        return None;
    }
    let g = gain.clamp(0.0, 1.0);
    let mut audio_format: Option<u16> = None;
    let mut bits_per_sample: Option<u16> = None;
    let mut data_range: Option<(usize, usize)> = None;

    let mut pos = 12usize;
    while pos + 8 <= src.len() {
        let id = &src[pos..pos + 4];
        let size = u32::from_le_bytes([src[pos + 4], src[pos + 5], src[pos + 6], src[pos + 7]]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(size).min(src.len());
        if id == b"fmt " && payload_end - payload_start >= 16 {
            audio_format = Some(u16::from_le_bytes([src[payload_start], src[payload_start + 1]]));
            bits_per_sample = Some(u16::from_le_bytes([
                src[payload_start + 14],
                src[payload_start + 15],
            ]));
        } else if id == b"data" {
            data_range = Some((payload_start, payload_end));
        }
        // Chunks are word-aligned (padded to even size).
        pos = payload_start.saturating_add(size + (size & 1));
    }

    if audio_format != Some(1) {
        return None;
    }
    let (start, end) = data_range?;
    let bps = bits_per_sample?;
    let mut out = src.to_vec();
    match bps {
        16 => {
            for sample in out[start..end].chunks_exact_mut(2) {
                let s = i16::from_le_bytes([sample[0], sample[1]]) as f32;
                let v = (s * g).round().clamp(i16::MIN as f32, i16::MAX as f32) as i16;
                let b = v.to_le_bytes();
                sample[0] = b[0];
                sample[1] = b[1];
            }
            Some(out)
        }
        8 => {
            for byte in &mut out[start..end] {
                let centered = *byte as f32 - 128.0;
                *byte = (centered * g + 128.0).round().clamp(0.0, 255.0) as u8;
            }
            Some(out)
        }
        _ => None,
    }
}

const WAV_TOMATO: &[u8] = include_bytes!("../assets/sounds/tomato.wav");
const WAV_CONFETTI: &[u8] = include_bytes!("../assets/sounds/confetti.wav");
const WAV_FAH: &[u8] = include_bytes!("../assets/sounds/fah.wav");
const WAV_VINE: &[u8] = include_bytes!("../assets/sounds/vine.wav");
const WAV_LAUGHING_CAT: &[u8] = include_bytes!("../assets/sounds/laughing_cat.wav");

struct SoundBank {
    tomato: Vec<u8>,
    confetti: Vec<u8>,
    fah: Vec<u8>,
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
            vine: load_or("vine.wav", WAV_VINE),
            laughing_cat: load_or("laughing_cat.wav", WAV_LAUGHING_CAT),
        }
    }
}

static BANK: OnceLock<SoundBank> = OnceLock::new();
static G_GAME_SESSION_ADDR: AtomicUsize = AtomicUsize::new(0);
#[cfg(target_os = "windows")]
static ACTIVE_BUF: Mutex<Vec<u8>> = Mutex::new(Vec::new());

pub fn init(g_game_session: usize) {
    G_GAME_SESSION_ADDR.store(g_game_session, Ordering::SeqCst);
}

pub fn stop() {
    if let Ok(mut g) = TURN_GATE.lock() {
        if let Some(gate) = g.as_mut() {
            gate.reset();
        }
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Media::Audio::PlaySoundW;
        if let Ok(mut guard) = ACTIVE_BUF.lock() {
            let _ = PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
            guard.clear();
        }
    }
}

/// Play a local meme SFX at most once per turn per `sender_machine`, scaled to WA's
/// live `DSSound` master volume with 25% additional dampening.
pub fn play_for_sender(sender_machine: i32, kind: SoundKind) {
    let cfg = crate::config::get();
    if !cfg.sounds_enabled {
        return;
    }
    let allowed = match kind {
        SoundKind::Tomato => cfg.sound_tomato,
        SoundKind::Confetti => cfg.sound_confetti,
        SoundKind::Fah => cfg.sound_fah,
        SoundKind::VineBoom => cfg.sound_vine,
        SoundKind::LaughingCat => cfg.sound_laughing_cat,
    };
    if !allowed {
        return;
    }
    #[cfg(target_os = "windows")]
    unsafe {
        use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
        let vol = crate::wa::world::current_sfx_volume_fixed(
            G_GAME_SESSION_ADDR.load(Ordering::Relaxed),
        );
        let gain = effective_gain_from_wa_fixed(vol.unwrap_or(0x10000));
        if gain <= 0.0005 {
            return;
        }
        // Only claim the sender's per-turn slot once we know the sound will actually play.
        let claimed = TURN_GATE
            .lock()
            .ok()
            .map(|mut g| g.get_or_insert_with(TurnSoundGate::default).try_claim(sender_machine))
            .unwrap_or(true);
        if !claimed {
            return;
        }
        let bank = BANK.get_or_init(SoundBank::load);
        let buf = match kind {
            SoundKind::Tomato => &bank.tomato,
            SoundKind::Confetti => &bank.confetti,
            SoundKind::Fah => &bank.fah,
            SoundKind::VineBoom => &bank.vine,
            SoundKind::LaughingCat => &bank.laughing_cat,
        };
        if buf.is_empty() {
            return;
        }
        let Some(scaled) = scale_wav_pcm(buf, gain) else {
            return;
        };
        if let Ok(mut guard) = ACTIVE_BUF.lock() {
            // Stop previous async playback BEFORE replacing the backing buffer.
            let _ = PlaySoundW(std::ptr::null(), std::ptr::null_mut(), 0);
            *guard = scaled;
            let _ = PlaySoundW(
                guard.as_ptr() as *const u16,
                std::ptr::null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            );
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (sender_machine, kind, &BANK, &G_GAME_SESSION_ADDR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wa_volume_curve_and_25pct_dampening() {
        assert_eq!(effective_gain_from_wa_fixed(0), 0.0);
        assert_eq!(effective_gain_from_wa_fixed(-500), 0.0);
        assert!((effective_gain_from_wa_fixed(0x10000) - 0.75).abs() < 1e-5);
        // 0x8000 -> idx 32 -> -1000 cB (-10 dB) -> ~0.31623 * 0.75
        let half = effective_gain_from_wa_fixed(0x8000);
        assert!((half - 10.0_f32.powf(-1000.0 / 2000.0) * 0.75).abs() < 1e-5);
        // 0xC000 -> idx 48 -> -415 cB (-4.15 dB) -> ~0.62015 * 0.75
        let three_quarter = effective_gain_from_wa_fixed(0xC000);
        assert!((three_quarter - 10.0_f32.powf(-415.0 / 2000.0) * 0.75).abs() < 1e-5);
    }

    #[test]
    fn scale_wav_pcm_scales_16bit_samples_cleanly() {
        let mut wav = Vec::new();
        let samples: [i16; 4] = [0, 10000, -10000, 20000];
        let data_len = (samples.len() * 2) as u32;
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + data_len).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
        wav.extend_from_slice(&1u16.to_le_bytes()); // mono
        wav.extend_from_slice(&22050u32.to_le_bytes());
        wav.extend_from_slice(&44100u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            wav.extend_from_slice(&s.to_le_bytes());
        }

        let s75 = scale_wav_pcm(&wav, 0.75).expect("scale 0.75");
        assert_eq!(&s75[0..4], b"RIFF");
        assert_eq!(&s75[8..12], b"WAVE");
        let got: Vec<i16> = s75[44..]
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(got, vec![0, 7500, -7500, 15000]);

        let s50 = scale_wav_pcm(&wav, 0.5).expect("scale 0.5");
        let got50: Vec<i16> = s50[44..]
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(got50, vec![0, 5000, -5000, 10000]);
    }

    #[test]
    fn turn_sound_gate_limits_once_per_sender_per_turn() {
        let mut gate = TurnSoundGate::default();
        gate.observe_active_turn(Some((1, 1)));
        assert!(gate.try_claim(0));
        assert!(!gate.try_claim(0));
        assert!(gate.try_claim(1));
        assert!(!gate.try_claim(1));

        // Brief None during retreat / turn end must not reset until a new active worm starts.
        gate.observe_active_turn(None);
        assert!(!gate.try_claim(0));

        // New worm starts -> both senders allowed once again.
        gate.observe_active_turn(Some((2, 1)));
        assert!(gate.try_claim(0));
        assert!(!gate.try_claim(0));
        assert!(gate.try_claim(1));

        // Direct switch to another worm resets too.
        gate.observe_active_turn(Some((1, 2)));
        assert!(gate.try_claim(0));

        // None -> same worm later counts as a new turn.
        gate.observe_active_turn(None);
        gate.observe_active_turn(Some((1, 1)));
        assert!(gate.try_claim(0));
    }
}
