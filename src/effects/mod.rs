//! Draw-only world effects engine & chaining `RQ_DISPATCH` call-site hook (`0x005340AF`).
//!
//! Uses its own local `xorshift32` PRNG and wall-clock `Instant` — NEVER reads/writes
//! WA's `game_rng` or simulation state.

use crate::audio::{self, SoundKind};
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::emotes::registry::{self, THOUGHT_BURST_START, THOUGHT_HOLD_FRAME};
#[cfg(not(all(target_os = "windows", target_arch = "x86")))]
#[cfg(test)]
use crate::emotes::registry::{THOUGHT_BURST_START, THOUGHT_HOLD_FRAME};
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use crate::wa::bitgrid::rq_push_sprite;
use crate::wa::offsets::*;
use crate::wa::signatures::ResolvedAddrs;
use crate::wa::world::{
    active_turn_worm, first_alive_enemy_worm, read_i32, resolve_sender_team, resolve_team_worm,
    runtime_world_root, worm_alive_ptr,
};
use std::collections::HashMap;
#[cfg(all(target_os = "windows", target_arch = "x86"))]
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[cfg(all(target_os = "windows", target_arch = "x86"))]
static ORIG_RQ_DISPATCH: AtomicUsize = AtomicUsize::new(0);
#[cfg(all(target_os = "windows", target_arch = "x86"))]
static G_GAME_SESSION_ADDR: AtomicUsize = AtomicUsize::new(0);

/// Local-only PRNG (never touches WA RNG).
struct XorShift32(u32);
impl XorShift32 {
    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        if x == 0 {
            x = 0xCAFE_BABE;
        }
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn next_f32(&mut self) -> f32 {
        (self.next_u32() & 0x00FF_FFFF) as f32 / (0x0100_0000 as f32)
    }
    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.next_f32()
    }
}

#[derive(Debug, Clone, Copy)]
struct AnchorWorm {
    team: u32,
    idx: u32,
    last_x_px: f32,
    last_y_px: f32,
    #[allow(dead_code)]
    facing: i32,
}

/// Compute centered world-pixel coordinates for the 55x55 thought bubble
/// and the 18x18 emote inside its cloud interior (matching WA's un-flipped TCloud).
#[cfg(any(test, all(target_os = "windows", target_arch = "x86")))]
fn thought_bubble_positions(worm_x: f32, worm_y: f32, bob: f32) -> ((f32, f32), (f32, f32)) {
    let bx = worm_x + 6.0;
    let by = worm_y - 32.0 + bob;
    let ex = bx + 5.5;
    let ey = by - 12.0;
    ((bx, by), (ex, ey))
}

#[cfg_attr(not(all(target_os = "windows", target_arch = "x86")), allow(dead_code))]
struct ThoughtBubble {
    anchor: AnchorWorm,
    emote_id: usize,
    age: f32,
    total_dur: f32,
}

#[derive(Debug, Clone, Copy)]
pub enum ParticleKind {
    Emote(usize),
    JuiceDroplet,
    Confetti(usize), // color index 0..6
}

struct Particle {
    kind: ParticleKind,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    gravity: f32,
    flutter_phase: f32,
    age: f32,
    max_age: f32,
}

#[cfg_attr(not(all(target_os = "windows", target_arch = "x86")), allow(dead_code))]
struct TomatoProjectile {
    start_x: f32,
    start_y: f32,
    target: AnchorWorm,
    sender_machine: i32,
    age: f32,
    flight_dur: f32,
}

#[cfg_attr(not(all(target_os = "windows", target_arch = "x86")), allow(dead_code))]
struct TomatoSplat {
    anchor: AnchorWorm,
    age: f32,
    max_age: f32,
}

#[cfg_attr(not(all(target_os = "windows", target_arch = "x86")), allow(dead_code))]
struct FahPop {
    anchor: AnchorWorm,
    emote_id: usize,
    age: f32,
    max_age: f32,
}

/// Per-player cooldown between tomato throws (enforced in `spawn_tomato`).
pub const TOMATO_COOLDOWN: Duration = Duration::from_secs(3);

struct EffectsState {
    rng: XorShift32,
    last_tick: Option<Instant>,
    last_turn_worm: Option<AnchorWorm>,
    prev_team_turn_worm: Option<AnchorWorm>,
    thoughts: Vec<ThoughtBubble>,
    particles: Vec<Particle>,
    tomatoes: Vec<TomatoProjectile>,
    splats: Vec<TomatoSplat>,
    fahs: Vec<FahPop>,
    sender_cooldowns: HashMap<i32, Instant>,
    tomato_cooldowns: HashMap<i32, Instant>,
    /// Current viewport in world pixels (updated each frame).
    view_cx: f32,
    view_cy: f32,
    view_w: f32,
    view_h: f32,
}

impl EffectsState {
    fn new() -> Self {
        Self {
            rng: XorShift32(0x1337_C0DE),
            last_tick: None,
            last_turn_worm: None,
            prev_team_turn_worm: None,
            thoughts: Vec::new(),
            particles: Vec::new(),
            tomatoes: Vec::new(),
            splats: Vec::new(),
            fahs: Vec::new(),
            sender_cooldowns: HashMap::new(),
            tomato_cooldowns: HashMap::new(),
            view_cx: 960.0,
            view_cy: 348.0,
            view_w: 800.0,
            view_h: 600.0,
        }
    }

    fn clear(&mut self) {
        self.last_tick = None;
        self.last_turn_worm = None;
        self.prev_team_turn_worm = None;
        self.thoughts.clear();
        self.particles.clear();
        self.tomatoes.clear();
        self.splats.clear();
        self.fahs.clear();
        self.sender_cooldowns.clear();
        self.tomato_cooldowns.clear();
    }

    fn can_throw_tomato(&mut self, sender: i32, now: Instant) -> bool {
        if let Some(&prev) = self.tomato_cooldowns.get(&sender) {
            if now.saturating_duration_since(prev) < TOMATO_COOLDOWN {
                return false;
            }
        }
        self.tomato_cooldowns.insert(sender, now);
        true
    }

    fn tomato_cooldown_remaining(&self, sender: i32, now: Instant) -> f32 {
        match self.tomato_cooldowns.get(&sender) {
            Some(&prev) => {
                let elapsed = now.saturating_duration_since(prev);
                TOMATO_COOLDOWN.saturating_sub(elapsed).as_secs_f32()
            }
            None => 0.0,
        }
    }

    fn can_spam(&mut self, sender: i32, cooldown_ms: u64) -> bool {
        if cooldown_ms == 0 {
            return true;
        }
        let now = Instant::now();
        if let Some(&prev) = self.sender_cooldowns.get(&sender) {
            if now.duration_since(prev) < Duration::from_millis(cooldown_ms) {
                return false;
            }
        }
        self.sender_cooldowns.insert(sender, now);
        true
    }

    fn push_particle(&mut self, p: Particle, cap: usize) {
        if self.particles.len() >= cap {
            let drop_n = self.particles.len() + 1 - cap;
            self.particles.drain(0..drop_n);
        }
        self.particles.push(p);
    }

    /// Spawn `count` emote particles evenly distributed across the upper hemisphere
    /// (`180°` left -> `90°` up -> `0°` right), NEVER downward (`vy <= 0`).
    fn spawn_cone_particles(&mut self, emote_id: usize, x: f32, y: f32, count: usize, cap: usize) {
        let n = count.max(1);
        for i in 0..n {
            let base_ang = if n == 1 {
                std::f32::consts::FRAC_PI_2
            } else {
                std::f32::consts::PI * (1.0 - i as f32 / (n - 1) as f32)
            };
            let jitter = self.rng.range(-0.08, 0.08);
            // Clamp strictly to [0, PI] so sin(ang) >= 0 -> vy <= 0 always!
            let ang = (base_ang + jitter).clamp(0.0, std::f32::consts::PI);
            let speed = self.rng.range(95.0, 165.0);
            let vx = speed * ang.cos();
            let vy = -speed * ang.sin();
            let max_age = self.rng.range(1.4, 2.0);
            self.push_particle(
                Particle {
                    kind: ParticleKind::Emote(emote_id),
                    x,
                    y,
                    vx,
                    vy,
                    gravity: 220.0,
                    flutter_phase: 0.0,
                    age: 0.0,
                    max_age,
                },
                cap,
            );
        }
    }

    fn spawn_confetti_burst(&mut self, x: f32, y: f32, cap: usize) {
        for i in 0..28 {
            let ang = self.rng.range(0.18, std::f32::consts::PI - 0.18);
            let speed = self.rng.range(70.0, 195.0);
            let flutter_phase = self.rng.range(0.0, std::f32::consts::TAU);
            let max_age = self.rng.range(1.6, 2.5);
            self.push_particle(
                Particle {
                    kind: ParticleKind::Confetti(i % 6),
                    x,
                    y,
                    vx: speed * ang.cos(),
                    vy: -speed * ang.sin(),
                    gravity: 130.0,
                    flutter_phase,
                    age: 0.0,
                    max_age,
                },
                cap,
            );
        }
    }

    fn spawn_juice_droplets(&mut self, x: f32, y: f32, cap: usize) {
        for _ in 0..8 {
            let ang = self.rng.range(0.1, std::f32::consts::PI - 0.1);
            let speed = self.rng.range(55.0, 130.0);
            let max_age = self.rng.range(0.45, 0.8);
            self.push_particle(
                Particle {
                    kind: ParticleKind::JuiceDroplet,
                    x,
                    y,
                    vx: speed * ang.cos(),
                    vy: -speed * ang.sin(),
                    gravity: 340.0,
                    flutter_phase: 0.0,
                    age: 0.0,
                    max_age,
                },
                cap,
            );
        }
    }

    fn step(&mut self, dt: f32, splat_dur: f32, cap: usize) {
        // Thought bubbles
        for t in &mut self.thoughts {
            t.age += dt;
        }
        self.thoughts.retain(|t| t.age < t.total_dur);

        // Particles
        for p in &mut self.particles {
            p.age += dt;
            p.vy += p.gravity * dt;
            match p.kind {
                ParticleKind::Confetti(_) => {
                    p.vx *= (1.0 - 1.2 * dt).max(0.0);
                    p.flutter_phase += dt * 9.0;
                    p.x += (p.vx + p.flutter_phase.sin() * 28.0) * dt;
                    p.y += p.vy * dt;
                }
                _ => {
                    p.vx *= (1.0 - 0.5 * dt).max(0.0);
                    p.x += p.vx * dt;
                    p.y += p.vy * dt;
                }
            }
        }
        self.particles.retain(|p| p.age < p.max_age);

        // Flying tomatoes -> impact splat + juice + SFX
        let mut impacts = Vec::new();
        for t in &mut self.tomatoes {
            t.age += dt;
            if t.age >= t.flight_dur {
                impacts.push((t.target, t.sender_machine));
            }
        }
        self.tomatoes.retain(|t| t.age < t.flight_dur);
        for (anchor, sender_machine) in impacts {
            audio::play_for_sender(sender_machine, SoundKind::Tomato);
            self.splats.push(TomatoSplat {
                anchor,
                age: 0.0,
                max_age: splat_dur,
            });
            self.spawn_juice_droplets(anchor.last_x_px, anchor.last_y_px - 6.0, cap);
        }

        // Splats
        for s in &mut self.splats {
            s.age += dt;
        }
        self.splats.retain(|s| s.age < s.max_age);

        // Fah pop reactions
        for f in &mut self.fahs {
            f.age += dt;
        }
        self.fahs.retain(|f| f.age < f.max_age);
    }

    fn thought_frame_for(age: f32, total_dur: f32, total_frames: usize) -> usize {
        let pop_in = 0.42f32;
        let burst = 0.50f32;
        let hold_end = (total_dur - burst).max(pop_in);
        if age < pop_in {
            let p = (age / pop_in).clamp(0.0, 1.0);
            ((p * THOUGHT_HOLD_FRAME as f32) as usize).min(THOUGHT_HOLD_FRAME)
        } else if age < hold_end {
            THOUGHT_HOLD_FRAME
        } else {
            let p = ((age - hold_end) / burst).clamp(0.0, 1.0);
            let burst_len = total_frames.saturating_sub(THOUGHT_BURST_START).max(1);
            let idx = THOUGHT_BURST_START + (p * (burst_len - 1) as f32).round() as usize;
            idx.min(total_frames.saturating_sub(1))
        }
    }
}

static STATE: Mutex<Option<EffectsState>> = Mutex::new(None);

fn with_state<R>(f: impl FnOnce(&mut EffectsState) -> R) -> Option<R> {
    let mut g = STATE.lock().ok()?;
    let st = g.get_or_insert_with(EffectsState::new);
    Some(f(st))
}

pub fn clear() {
    if let Ok(mut g) = STATE.lock() {
        if let Some(st) = g.as_mut() {
            st.clear();
        }
    }
}

unsafe fn resolve_anchor(runtime: usize, sender_machine: i32, preferred_slot: Option<u32>) -> Option<AnchorWorm> {
    let (world, root) = runtime_world_root(runtime)?;
    let team = resolve_sender_team(world, root, sender_machine)?;
    let w = resolve_team_worm(world, root, team, preferred_slot)?;
    Some(AnchorWorm {
        team: w.team,
        idx: w.index,
        last_x_px: (w.x_fixed >> 16) as f32,
        last_y_px: (w.y_fixed >> 16) as f32,
        facing: w.facing,
    })
}

unsafe fn refresh_anchor(world: usize, root: usize, anchor: &mut AnchorWorm) {
    if let Some(ptr) = worm_alive_ptr(world, root, anchor.team, anchor.idx) {
        anchor.last_x_px = (read_i32(ptr, ENT_POS_X) >> 16) as f32;
        anchor.last_y_px = (read_i32(ptr, ENT_POS_Y) >> 16) as f32;
        anchor.facing = read_i32(ptr, WORM_FACING);
    }
}

pub fn spawn_think(
    runtime: usize,
    sender_machine: i32,
    preferred_slot: Option<u32>,
    emote_id: usize,
) {
    let cfg = crate::config::get();
    let Some(anchor) = (unsafe { resolve_anchor(runtime, sender_machine, preferred_slot) }) else {
        return;
    };
    let total_dur = (cfg.thought_duration_ms as f32 / 1000.0).max(1.0);
    with_state(|st| {
        st.thoughts
            .retain(|t| !(t.anchor.team == anchor.team && t.anchor.idx == anchor.idx));
        st.thoughts.push(ThoughtBubble {
            anchor,
            emote_id,
            age: 0.0,
            total_dur,
        });
    });
}

pub fn spawn_spam(runtime: usize, sender_machine: i32, preferred_slot: Option<u32>, emote_id: usize) {
    let cfg = crate::config::get();
    let Some(anchor) = (unsafe { resolve_anchor(runtime, sender_machine, preferred_slot) }) else {
        return;
    };
    with_state(|st| {
        if !st.can_spam(sender_machine, cfg.cooldown_ms) {
            return;
        }
        st.spawn_cone_particles(
            emote_id,
            anchor.last_x_px,
            anchor.last_y_px - 16.0,
            cfg.spam_count,
            cfg.max_particles,
        );
    });
}

pub fn tomato_cooldown_remaining_secs(sender_machine: i32) -> f32 {
    let now = Instant::now();
    STATE
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|st| st.tomato_cooldown_remaining(sender_machine, now)))
        .unwrap_or(0.0)
}

pub fn tomato_flight_duration(dist_px: f32) -> f32 {
    (0.95 + dist_px / 450.0).clamp(1.0, 2.2)
}

fn pick_tomato_target(
    thrower_team: Option<u32>,
    live_active: Option<AnchorWorm>,
    last_turn: Option<AnchorWorm>,
    prev_other_team: Option<AnchorWorm>,
    first_enemy: Option<AnchorWorm>,
) -> Option<AnchorWorm> {
    if let Some(tt) = thrower_team {
        if let Some(a) = live_active {
            if a.team != tt {
                return Some(a);
            }
        }
        if let Some(lt) = last_turn {
            if lt.team != tt {
                return Some(lt);
            }
        }
        if let Some(pt) = prev_other_team {
            if pt.team != tt {
                return Some(pt);
            }
        }
        if first_enemy.is_some() {
            return first_enemy;
        }
    }
    live_active.or(last_turn)
}

pub fn spawn_tomato(runtime: usize, sender_machine: i32, preferred_slot: Option<u32>) {
    let Some((world, root)) = (unsafe { runtime_world_root(runtime) }) else {
        return;
    };
    let live_target = unsafe { active_turn_worm(world, root) }.map(|w| AnchorWorm {
        team: w.team,
        idx: w.index,
        last_x_px: (w.x_fixed >> 16) as f32,
        last_y_px: (w.y_fixed >> 16) as f32,
        facing: w.facing,
    });
    let thrower = unsafe { resolve_anchor(runtime, sender_machine, preferred_slot) };
    let first_enemy = thrower.and_then(|src| {
        unsafe { first_alive_enemy_worm(world, root, src.team) }.map(|w| AnchorWorm {
            team: w.team,
            idx: w.index,
            last_x_px: (w.x_fixed >> 16) as f32,
            last_y_px: (w.y_fixed >> 16) as f32,
            facing: w.facing,
        })
    });
    with_state(|st| {
        if !st.can_throw_tomato(sender_machine, Instant::now()) {
            return;
        }
        let prev_other = st.prev_team_turn_worm.and_then(|mut prev| {
            unsafe {
                worm_alive_ptr(world, root, prev.team, prev.idx)?;
                refresh_anchor(world, root, &mut prev);
            }
            Some(prev)
        });
        let Some(target) = pick_tomato_target(
            thrower.map(|s| s.team),
            live_target,
            st.last_turn_worm,
            prev_other,
            first_enemy,
        ) else {
            return;
        };
        let (start_x, start_y) = if let Some(src) = thrower {
            (src.last_x_px, src.last_y_px - 14.0)
        } else {
            // No alive worm for this sender: randomize throw origin along viewport sides/top.
            let half_w = st.view_w * 0.5;
            let half_h = st.view_h * 0.5;
            let left_x = st.view_cx - half_w + 20.0;
            let right_x = st.view_cx + half_w - 20.0;
            let top_y = st.view_cy - half_h + 24.0;
            let mid_y = st.view_cy + half_h * 0.15;
            match st.rng.next_u32() % 3 {
                0 => (left_x, st.rng.range(top_y, mid_y)),
                1 => (right_x, st.rng.range(top_y, mid_y)),
                _ => (st.rng.range(left_x, right_x), top_y),
            }
        };
        let dist = (target.last_x_px - start_x).hypot(target.last_y_px - start_y);
        let flight_dur = tomato_flight_duration(dist);
        st.tomatoes.push(TomatoProjectile {
            start_x,
            start_y,
            target,
            sender_machine,
            age: 0.0,
            flight_dur,
        });
    });
}

pub fn spawn_confetti(runtime: usize, sender_machine: i32) {
    let cfg = crate::config::get();
    let Some(anchor) = (unsafe { resolve_anchor(runtime, sender_machine, None) }) else {
        return;
    };
    with_state(|st| {
        st.spawn_confetti_burst(anchor.last_x_px, anchor.last_y_px - 14.0, cfg.max_particles);
    });
    audio::play_for_sender(sender_machine, SoundKind::Confetti);
}

pub fn spawn_fah(runtime: usize, sender_machine: i32, emote_id: usize) {
    let cfg = crate::config::get();
    let Some(anchor) = (unsafe { resolve_anchor(runtime, sender_machine, None) }) else {
        return;
    };
    with_state(|st| {
        st.fahs.push(FahPop {
            anchor,
            emote_id,
            age: 0.0,
            max_age: 1.2,
        });
        st.spawn_cone_particles(emote_id, anchor.last_x_px, anchor.last_y_px - 16.0, 6, cfg.max_particles);
    });
    audio::play_for_sender(sender_machine, SoundKind::Fah);
}

/// Chaining `E8 rel32` wrap at `RQ_DISPATCH_CALL` (`0x005340AF`).
#[cfg(all(target_os = "windows", target_arch = "x86"))]
pub fn install(addrs: &ResolvedAddrs, batch: &mut crate::wa::patch::PatchBatch) -> Result<(), String> {
    G_GAME_SESSION_ADDR.store(addrs.g_game_session, Ordering::SeqCst);
    unsafe {
        batch.patch(
            addrs.rq_dispatch_call,
            rq_dispatch_wrapper as *const () as usize,
            &ORIG_RQ_DISPATCH,
        )
    }
}

#[cfg(not(all(target_os = "windows", target_arch = "x86")))]
pub fn install(_addrs: &ResolvedAddrs, _batch: &mut crate::wa::patch::PatchBatch) -> Result<(), String> {
    Ok(())
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
#[unsafe(naked)]
unsafe extern "C" fn rq_dispatch_wrapper() {
    core::arch::naked_asm!(
        "pushfd",
        "pushad",
        // pushfd (4) + pushad (32) = 36; original ret addr at [esp+36], display at [esp+40], clip at [esp+44]
        "push dword ptr [esp + 40]", // display
        "push eax",                  // rq
        "call {enqueue}",
        "add esp, 8",
        "popad",
        "popfd",
        "jmp dword ptr [{orig}]",
        enqueue = sym enqueue_world_effects,
        orig = sym ORIG_RQ_DISPATCH,
    );
}

#[cfg(all(target_os = "windows", target_arch = "x86"))]
unsafe extern "C" fn enqueue_world_effects(rq: usize, display: usize) {
    let _ = std::panic::catch_unwind(|| unsafe {
        if !crate::config::get().enabled || rq == 0 || display == 0 {
            return;
        }
        let g_session = G_GAME_SESSION_ADDR.load(Ordering::SeqCst);
        let Some(runtime) = crate::wa::world::current_runtime(g_session) else {
            return;
        };
        let Some((world, root)) = runtime_world_root(runtime) else {
            return;
        };
        let cfg = crate::config::get();

        // Depth placed in front of worms (~0xD0000) and strictly behind HUD (<= 0x100).
        const DEPTH_WORLD_FX: u32 = 0x40000;
        const DEPTH_WORLD_FX_FRONT: u32 = 0x3F000;
        // Thought bubbles sit at the back of the <= 0x100 band so they draw in
        // front of worm health/name/team labels (0xD01xx, promoted into the HUD
        // pass by WormBench/wkFOW) while staying behind WA's screen HUD and our
        // POST_HUD Reaction HUD.
        const DEPTH_THOUGHT_BUBBLE: u32 = 0xFC;
        const DEPTH_THOUGHT_EMOTE: u32 = 0xFB;

        let now = Instant::now();
        let active_now = active_turn_worm(world, root);
        let view_cx = (read_i32(world, GAME_WORLD_VIEW_CX) >> 16) as f32;
        let view_cy = (read_i32(world, GAME_WORLD_VIEW_CY) >> 16) as f32;
        let view_w = read_i32(world, GAME_WORLD_VIEWPORT_W).max(320) as f32;
        let view_h = read_i32(world, GAME_WORLD_VIEWPORT_H).max(200) as f32;

        with_state(|st| {
            st.view_cx = view_cx;
            st.view_cy = view_cy;
            st.view_w = view_w;
            st.view_h = view_h;

            if let Some(w) = active_now {
                if let Some(prev) = st.last_turn_worm {
                    if prev.team != w.team {
                        st.prev_team_turn_worm = Some(prev);
                    }
                }
                st.last_turn_worm = Some(AnchorWorm {
                    team: w.team,
                    idx: w.index,
                    last_x_px: (w.x_fixed >> 16) as f32,
                    last_y_px: (w.y_fixed >> 16) as f32,
                    facing: w.facing,
                });
            }

            let dt = match st.last_tick {
                Some(prev) => now.duration_since(prev).as_secs_f32().clamp(0.0, 0.1),
                None => 0.0,
            };
            st.last_tick = Some(now);

            // Track live positions of anchored worms before stepping.
            for t in &mut st.thoughts {
                refresh_anchor(world, root, &mut t.anchor);
            }
            for tom in &mut st.tomatoes {
                refresh_anchor(world, root, &mut tom.target);
            }
            for s in &mut st.splats {
                refresh_anchor(world, root, &mut s.anchor);
            }
            for f in &mut st.fahs {
                refresh_anchor(world, root, &mut f.anchor);
            }

            let splat_dur = (cfg.tomato_splat_ms as f32 / 1000.0).max(0.5);
            st.step(dt, splat_dur, cfg.max_particles);

            let has_any = !st.thoughts.is_empty()
                || !st.particles.is_empty()
                || !st.tomatoes.is_empty()
                || !st.splats.is_empty()
                || !st.fahs.is_empty();
            if !has_any {
                return;
            }

            let _ = registry::with_cache(display, |cache| {
                let total_frames = cache.thought_frames.len();
                // 1. Thought bubbles (:t_emote:)
                for t in &st.thoughts {
                    if total_frames == 0 {
                        continue;
                    }
                    let frame_idx =
                        EffectsState::thought_frame_for(t.age, t.total_dur, total_frames);
                    let bob = if frame_idx == THOUGHT_HOLD_FRAME {
                        (t.age * 4.0).sin() * 1.5
                    } else {
                        0.0
                    };
                    let ((bx, by), (ex, ey)) =
                        thought_bubble_positions(t.anchor.last_x_px, t.anchor.last_y_px, bob);
                    let fg = &cache.thought_frames[frame_idx];
                    rq_push_sprite(
                        rq,
                        DEPTH_THOUGHT_BUBBLE,
                        (bx * 65536.0) as i32,
                        (by * 65536.0) as i32,
                        fg.raw_ptr(),
                        fg.width,
                        fg.height,
                        0,
                    );
                    // Draw the emote centered inside the cloud during hold phase
                    if frame_idx == THOUGHT_HOLD_FRAME {
                        if let Some(em) = cache.emotes.get(t.emote_id) {
                            rq_push_sprite(
                                rq,
                                DEPTH_THOUGHT_EMOTE,
                                (ex * 65536.0) as i32,
                                (ey * 65536.0) as i32,
                                em.thought_18.raw_ptr(),
                                em.thought_18.width,
                                em.thought_18.height,
                                0,
                            );
                        }
                    }
                }

                // 2. Tomato splats (dripping slightly downward)
                for s in &st.splats {
                    let drip = (s.age / s.max_age) * 6.0;
                    rq_push_sprite(
                        rq,
                        DEPTH_WORLD_FX,
                        (s.anchor.last_x_px * 65536.0) as i32,
                        ((s.anchor.last_y_px - 6.0 + drip) * 65536.0) as i32,
                        cache.tomato_splat.raw_ptr(),
                        cache.tomato_splat.width,
                        cache.tomato_splat.height,
                        0,
                    );
                }

                // 3. Flying tomatoes (slow spinning Worms-style parabolic arc)
                for tom in &st.tomatoes {
                    let u = (tom.age / tom.flight_dur).clamp(0.0, 1.0);
                    let tx = tom.target.last_x_px;
                    let ty = tom.target.last_y_px - 6.0;
                    let dist = (tx - tom.start_x).hypot(ty - tom.start_y);
                    let arc_lift = (95.0 + dist * 0.22).clamp(110.0, 240.0);
                    let peak_y = tom.start_y.min(ty) - arc_lift;
                    let inv = 1.0 - u;
                    let mid_x = (tom.start_x + tx) * 0.5;
                    let x = inv * inv * tom.start_x + 2.0 * inv * u * mid_x + u * u * tx;
                    let y = inv * inv * tom.start_y + 2.0 * inv * u * peak_y + u * u * ty;
                    let rot = ((tom.age * 9.0) as usize) & 3;
                    let g = &cache.tomato_spin[rot];
                    rq_push_sprite(
                        rq,
                        DEPTH_WORLD_FX_FRONT,
                        (x * 65536.0) as i32,
                        (y * 65536.0) as i32,
                        g.raw_ptr(),
                        g.width,
                        g.height,
                        0,
                    );
                }

                // 4. FAH! comic shake pop
                for f in &st.fahs {
                    if let Some(em) = cache.emotes.get(f.emote_id) {
                        let shake_x = (f.age * 62.0).sin() * 3.5;
                        let shake_y = (f.age * 48.0).cos() * 2.5 - f.age * 16.0;
                        let x = f.anchor.last_x_px + shake_x;
                        let y = f.anchor.last_y_px - 28.0 + shake_y;
                        rq_push_sprite(
                            rq,
                            DEPTH_WORLD_FX_FRONT,
                            (x * 65536.0) as i32,
                            (y * 65536.0) as i32,
                            em.world_24.raw_ptr(),
                            em.world_24.width,
                            em.world_24.height,
                            0,
                        );
                    }
                }

                // 5. Particles (cone spam, confetti, tomato juice droplets)
                for p in &st.particles {
                    let g = match p.kind {
                        ParticleKind::Emote(id) => match cache.emotes.get(id) {
                            Some(e) => &e.thought_18,
                            None => continue,
                        },
                        ParticleKind::JuiceDroplet => &cache.droplet,
                        ParticleKind::Confetti(c) => &cache.confetti_bits[c % cache.confetti_bits.len()],
                    };
                    rq_push_sprite(
                        rq,
                        DEPTH_WORLD_FX_FRONT,
                        (p.x * 65536.0) as i32,
                        (p.y * 65536.0) as i32,
                        g.raw_ptr(),
                        g.width,
                        g.height,
                        0,
                    );
                }
            });
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cone_spam_emits_12_upper_hemisphere_particles() {
        let mut st = EffectsState::new();
        st.spawn_cone_particles(0, 100.0, 200.0, 12, 128);
        assert_eq!(st.particles.len(), 12);
        for p in &st.particles {
            assert!(
                p.vy <= 0.001,
                "cone particle must never launch downward, got vy={}",
                p.vy
            );
        }
        // Check left/right spread spans from left (vx < 0) to right (vx > 0)
        assert!(st.particles.iter().any(|p| p.vx < -50.0));
        assert!(st.particles.iter().any(|p| p.vx > 50.0));
    }

    #[test]
    fn particle_cap_is_enforced() {
        let mut st = EffectsState::new();
        for _ in 0..20 {
            st.spawn_cone_particles(0, 0.0, 0.0, 12, 64);
        }
        assert!(st.particles.len() <= 64);
    }

    #[test]
    fn tomato_arc_transitions_to_splat_and_droplets() {
        assert!(tomato_flight_duration(0.0) >= 1.0);
        assert!(tomato_flight_duration(450.0) > 1.8);
        assert!(tomato_flight_duration(2000.0) <= 2.2);

        let mut st = EffectsState::new();
        let dur = tomato_flight_duration(360.0);
        st.tomatoes.push(TomatoProjectile {
            start_x: 0.0,
            start_y: 0.0,
            target: AnchorWorm {
                team: 1,
                idx: 1,
                last_x_px: 300.0,
                last_y_px: 200.0,
                facing: 1,
            },
            sender_machine: 0,
            age: 0.0,
            flight_dur: dur,
        });
        st.step(0.50, 2.6, 128);
        assert_eq!(st.tomatoes.len(), 1, "tomato should still be mid-flight at 0.5s");
        st.step(dur, 2.6, 128);
        assert!(st.tomatoes.is_empty());
        assert_eq!(st.splats.len(), 1);
        assert_eq!(st.particles.len(), 8); // 8 juice droplets
    }

    #[test]
    fn thought_bubble_timeline_progresses_cleanly() {
        assert!(EffectsState::thought_frame_for(0.0, 3.2, 29) < THOUGHT_HOLD_FRAME);
        assert_eq!(EffectsState::thought_frame_for(1.0, 3.2, 29), THOUGHT_HOLD_FRAME);
        assert!(EffectsState::thought_frame_for(3.0, 3.2, 29) >= THOUGHT_BURST_START);
        assert_eq!(EffectsState::thought_frame_for(3.2, 3.2, 29), 28);
    }

    #[test]
    fn thought_bubble_aligns_with_wa_cloud_and_emote_center() {
        let ((bx, by), (ex, ey)) = thought_bubble_positions(100.0, 200.0, 0.0);
        assert_eq!((bx, by), (106.0, 168.0));
        assert_eq!((ex, ey), (111.5, 156.0));
        assert_eq!((ex - bx, ey - by), (5.5, -12.0));

        let ((bx2, by2), (ex2, ey2)) = thought_bubble_positions(100.0, 200.0, 1.5);
        assert_eq!(by2 - by, 1.5);
        assert_eq!(ey2 - ey, 1.5);
        assert_eq!((bx2, ex2), (bx, ex));
    }

    #[test]
    fn tomato_target_prefers_enemy_worm_over_self() {
        let mk = |team: u32, idx: u32| AnchorWorm {
            team,
            idx,
            last_x_px: team as f32 * 100.0,
            last_y_px: 200.0,
            facing: 1,
        };
        let ally = mk(1, 1);
        let enemy_active = mk(2, 2);
        let enemy_prev = mk(2, 1);
        let enemy_first = mk(3, 1);

        // Active enemy turn -> hits active enemy
        let got = pick_tomato_target(Some(1), Some(enemy_active), Some(ally), Some(enemy_prev), Some(enemy_first)).unwrap();
        assert_eq!((got.team, got.idx), (2, 2));

        // Own turn with previous enemy turn recorded -> hits previous enemy instead of self
        let got = pick_tomato_target(Some(1), Some(ally), Some(ally), Some(enemy_prev), Some(enemy_first)).unwrap();
        assert_eq!((got.team, got.idx), (2, 1));

        // Turn 1 own turn with no previous enemy turn -> hits first alive enemy
        let got = pick_tomato_target(Some(1), Some(ally), Some(ally), None, Some(enemy_first)).unwrap();
        assert_eq!((got.team, got.idx), (3, 1));

        // Solo 1-team map -> falls back to live active
        let got = pick_tomato_target(Some(1), Some(ally), Some(ally), None, None).unwrap();
        assert_eq!((got.team, got.idx), (1, 1));

        // Dead sender (no thrower team) -> hits live active or last turn
        let got = pick_tomato_target(None, Some(enemy_active), Some(ally), None, None).unwrap();
        assert_eq!((got.team, got.idx), (2, 2));
        let got = pick_tomato_target(None, None, Some(ally), None, None).unwrap();
        assert_eq!((got.team, got.idx), (1, 1));
    }

    #[test]
    fn tomato_cooldown_enforces_3s_per_sender() {
        let mut st = EffectsState::new();
        let t0 = Instant::now();
        assert_eq!(st.tomato_cooldown_remaining(0, t0), 0.0);
        assert!(st.can_throw_tomato(0, t0));
        assert!(!st.can_throw_tomato(0, t0 + Duration::from_millis(1500)));
        assert!((st.tomato_cooldown_remaining(0, t0 + Duration::from_millis(1500)) - 1.5).abs() < 0.05);
        // Different sender is independent
        assert!(st.can_throw_tomato(1, t0 + Duration::from_millis(1500)));
        // After 3s sender 0 can throw again
        assert_eq!(st.tomato_cooldown_remaining(0, t0 + Duration::from_secs(3)), 0.0);
        assert!(st.can_throw_tomato(0, t0 + Duration::from_secs(3)));
    }
}
