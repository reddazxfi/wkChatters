//! Read-only WA 3.8.1 world, team, worm, camera, and chat-bar queries.

use super::offsets::*;

#[derive(Debug, Clone)]
pub struct WormSnapshot {
    pub team: u32,
    pub index: u32,
    pub ptr: usize,
    pub x_fixed: i32,
    pub y_fixed: i32,
    pub facing: i32,
}

#[derive(Debug, Clone)]
pub struct WormSlotInfo {
    pub index: u32, // 1..=8
    pub alive: bool,
    pub name: String,
}

#[inline]
pub unsafe fn read_i32(base: usize, off: usize) -> i32 {
    *((base + off) as *const i32)
}

#[inline]
pub unsafe fn read_u32(base: usize, off: usize) -> u32 {
    *((base + off) as *const u32)
}

#[inline]
pub unsafe fn read_u8(base: usize, off: usize) -> u8 {
    *((base + off) as *const u8)
}

pub unsafe fn lookup_shared(table: usize, key_esi: u32, key_edi: u32) -> Option<usize> {
    if table == 0 {
        return None;
    }
    let bucket = (key_esi.wrapping_mul(0x11).wrapping_add(key_edi) & 0xFF) as usize;
    let mut node = read_u32(table, bucket * 4) as usize;
    let mut guard = 0usize;
    while node != 0 && guard < 128 {
        let n_edi = read_u32(node, 4);
        let n_esi = read_u32(node, 8);
        if n_edi == key_edi && n_esi == key_esi {
            let found = read_u32(node, 12) as usize;
            if found != 0 {
                return Some(found);
            }
        }
        node = read_u32(node, 0) as usize;
        guard += 1;
    }
    None
}

pub unsafe fn read_worm_name(worm_ptr: usize) -> String {
    if worm_ptr == 0 {
        return String::new();
    }
    let slice = std::slice::from_raw_parts((worm_ptr + WORM_NAME) as *const u8, 17);
    let len = slice.iter().position(|&b| b == 0).unwrap_or(slice.len());
    String::from_utf8_lossy(&slice[..len]).into_owned()
}

pub unsafe fn worm_alive_ptr(world: usize, root: usize, team: u32, idx: u32) -> Option<usize> {
    if world == 0 || root == 0 || !(1..=MAX_TEAMS).contains(&team) || !(1..=MAX_WORMS_PER_TEAM).contains(&idx) {
        return None;
    }
    let hp_off = ARENA_WORM_HP + team as usize * WORLD_TEAM_STRIDE + idx as usize * ARENA_WORM_STRIDE;
    let st_off = ARENA_WORM_STATE + team as usize * WORLD_TEAM_STRIDE + idx as usize * ARENA_WORM_STRIDE;
    if read_i32(world, hp_off) <= 0 || read_i32(world, st_off) == WORM_STATE_DEAD {
        return None;
    }
    let shared = read_u32(root, ENT_SHARED_DATA) as usize;
    let key_esi = team.wrapping_mul(16).wrapping_add(idx);
    lookup_shared(shared, key_esi, SHARED_KEY_WORM)
}

pub unsafe fn snapshot_worm(team: u32, idx: u32, ptr: usize) -> WormSnapshot {
    WormSnapshot {
        team,
        index: idx,
        ptr,
        x_fixed: read_i32(ptr, ENT_POS_X),
        y_fixed: read_i32(ptr, ENT_POS_Y),
        facing: read_i32(ptr, WORM_FACING),
    }
}

pub unsafe fn is_networked(world: usize) -> bool {
    world != 0 && read_u32(world, GAME_WORLD_NET_SESSION) != 0
}

pub unsafe fn local_machine(world: usize) -> Option<i32> {
    if world == 0 {
        return None;
    }
    let info = read_u32(world, GAME_WORLD_GAME_INFO) as usize;
    if info == 0 {
        return None;
    }
    Some(read_u8(info, GAME_INFO_LOCAL_MACHINE) as i8 as i32)
}

/// Resolve the team that represents `sender_machine` (preferring its active-turn
/// team if it owns multiple, else its first team with an alive worm).
/// Offline (`net_session == 0`) uses the currently active turn's team.
pub unsafe fn resolve_sender_team(world: usize, root: usize, sender_machine: i32) -> Option<u32> {
    if world == 0 || root == 0 {
        return None;
    }
    let cur_team = read_i32(root, WORLD_ROOT_CURRENT_TEAM) as u32;
    if !is_networked(world) {
        return (1..=MAX_TEAMS).contains(&cur_team).then_some(cur_team);
    }
    let info = read_u32(world, GAME_WORLD_GAME_INFO) as usize;
    if info == 0 {
        return (1..=MAX_TEAMS).contains(&cur_team).then_some(cur_team);
    }
    let mut fallback: Option<u32> = None;
    for team in 1..=MAX_TEAMS {
        let rec = info + GAME_INFO_TEAM_RECORDS + (team as usize - 1) * GAME_INFO_TEAM_RECORD_STRIDE;
        let worm_count = read_u8(rec, GAME_INFO_TEAM_WORM_COUNT);
        if worm_count == 0 {
            continue;
        }
        let owner = read_u8(rec, GAME_INFO_TEAM_OWNER) as i8 as i32;
        if owner == sender_machine {
            if team == cur_team && resolve_team_worm(world, root, team, None).is_some() {
                return Some(team);
            }
            if fallback.is_none() && resolve_team_worm(world, root, team, None).is_some() {
                fallback = Some(team);
            }
        }
    }
    fallback
}

/// Find the requested worm slot (`1..=8`) if alive; otherwise fall back to the
/// team's first alive worm (1, then 2, ..., then 8).
pub unsafe fn resolve_team_worm(
    world: usize,
    root: usize,
    team: u32,
    preferred_idx: Option<u32>,
) -> Option<WormSnapshot> {
    if let Some(idx) = preferred_idx {
        if let Some(ptr) = worm_alive_ptr(world, root, team, idx) {
            return Some(snapshot_worm(team, idx, ptr));
        }
    }
    for idx in 1..=MAX_WORMS_PER_TEAM {
        if let Some(ptr) = worm_alive_ptr(world, root, team, idx) {
            return Some(snapshot_worm(team, idx, ptr));
        }
    }
    None
}

pub unsafe fn list_team_worms(world: usize, root: usize, team: u32) -> Vec<WormSlotInfo> {
    let mut out = Vec::new();
    if world == 0 || root == 0 || !(1..=MAX_TEAMS).contains(&team) {
        return out;
    }
    let shared = read_u32(root, ENT_SHARED_DATA) as usize;
    let info = read_u32(world, GAME_WORLD_GAME_INFO) as usize;
    let count = if info != 0 {
        let rec = info + GAME_INFO_TEAM_RECORDS + (team as usize - 1) * GAME_INFO_TEAM_RECORD_STRIDE;
        read_u8(rec, GAME_INFO_TEAM_WORM_COUNT).min(MAX_WORMS_PER_TEAM as u8) as u32
    } else {
        MAX_WORMS_PER_TEAM
    };
    let max_slot = count.max(1).min(MAX_WORMS_PER_TEAM);
    for idx in 1..=max_slot {
        let alive_ptr = worm_alive_ptr(world, root, team, idx);
        let name = if let Some(p) = alive_ptr {
            read_worm_name(p)
        } else {
            let key_esi = team.wrapping_mul(16).wrapping_add(idx);
            lookup_shared(shared, key_esi, SHARED_KEY_WORM)
                .map(|p| read_worm_name(p))
                .unwrap_or_else(|| format!("Worm {idx}"))
        };
        out.push(WormSlotInfo {
            index: idx,
            alive: alive_ptr.is_some(),
            name,
        });
    }
    out
}

pub unsafe fn active_turn_worm(world: usize, root: usize) -> Option<WormSnapshot> {
    for team in 1..=MAX_TEAMS {
        for idx in 1..=MAX_WORMS_PER_TEAM {
            if let Some(ptr) = worm_alive_ptr(world, root, team, idx) {
                if read_i32(ptr, WORM_TURN_ACTIVE) != 0 {
                    return Some(snapshot_worm(team, idx, ptr));
                }
            }
        }
    }
    None
}

/// Read the owning machine slot of `team` (`>= 0` human machine, `< 0` CPU/AI).
pub unsafe fn team_owner(world: usize, team: u32) -> Option<i32> {
    if world == 0 || !(1..=MAX_TEAMS).contains(&team) {
        return None;
    }
    let info = read_u32(world, GAME_WORLD_GAME_INFO) as usize;
    if info == 0 {
        return None;
    }
    let rec = info + GAME_INFO_TEAM_RECORDS + (team as usize - 1) * GAME_INFO_TEAM_RECORD_STRIDE;
    if read_u8(rec, GAME_INFO_TEAM_WORM_COUNT) == 0 {
        return None;
    }
    Some(read_u8(rec, GAME_INFO_TEAM_OWNER) as i8 as i32)
}

/// True only when a human worm owned by the local machine currently has the active turn.
/// False during opponent turns, AI turns, spectatorship, and between-turn transitions.
pub unsafe fn is_local_players_turn(world: usize, root: usize) -> bool {
    let Some(active) = active_turn_worm(world, root) else {
        return false;
    };
    let me = local_machine(world);
    let owner = team_owner(world, active.team);
    matches!((me, owner), (Some(m), Some(o)) if o >= 0 && o == m)
}

/// Find the first alive worm belonging to any team other than `exclude_team`.
pub unsafe fn first_alive_enemy_worm(
    world: usize,
    root: usize,
    exclude_team: u32,
) -> Option<WormSnapshot> {
    for team in 1..=MAX_TEAMS {
        if team == exclude_team {
            continue;
        }
        for idx in 1..=MAX_WORMS_PER_TEAM {
            if let Some(ptr) = worm_alive_ptr(world, root, team, idx) {
                return Some(snapshot_worm(team, idx, ptr));
            }
        }
    }
    None
}

pub unsafe fn chat_bar_height(runtime: usize) -> i32 {
    if runtime == 0 {
        return 0;
    }
    let anim = read_i32(runtime, GAME_RUNTIME_CHAT_ANIM);
    let extended = read_i32(runtime, GAME_RUNTIME_CHAT_EXTENDED);
    let count = read_i32(runtime, GAME_RUNTIME_CHAT_LINE_COUNT);
    let alt_count = read_i32(runtime, GAME_RUNTIME_CHAT_ALT_COUNT);
    let max_index = read_i32(runtime, GAME_RUNTIME_CHAT_LINE_H);
    let initial = if extended != 0 {
        (alt_count + 1) * max_index + 6
    } else {
        0
    };
    let target = (count + 1) * max_index;
    let delta = (((target - initial + 6) as i64 * anim as i64) >> 16) as i32;
    ((delta + initial) & !1).max(0)
}

pub unsafe fn read_chat_edit_text(runtime: usize) -> Option<String> {
    if runtime == 0 || read_i32(runtime, GAME_RUNTIME_CHAT_OPEN) == 0 {
        return None;
    }
    let edit = read_u32(runtime, GAME_RUNTIME_CHAT_EDIT) as usize;
    if edit == 0 {
        return None;
    }
    let len = read_i32(edit, CHAT_EDIT_LEN);
    if len <= 0 || len > 512 {
        return Some(String::new());
    }
    let bytes = std::slice::from_raw_parts((edit + CHAT_EDIT_BUF) as *const u8, len as usize);
    let nul = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    Some(String::from_utf8_lossy(&bytes[..nul]).into_owned())
}

pub unsafe fn current_runtime(g_game_session: usize) -> Option<usize> {
    if g_game_session == 0 {
        return None;
    }
    let session = *(g_game_session as *const usize);
    if session == 0 {
        return None;
    }
    let runtime = read_u32(session, GAME_SESSION_RUNTIME) as usize;
    (runtime != 0).then_some(runtime)
}

/// Read WA's live `DSSound` master SFX volume (`0..=0x10000` Fixed 16.16).
/// Returns `None` if no live session exists, or `Some(0)` if sound is disabled/muted.
pub unsafe fn current_sfx_volume_fixed(g_game_session: usize) -> Option<i32> {
    if g_game_session == 0 {
        return None;
    }
    let session = *(g_game_session as *const usize);
    if session == 0 {
        return None;
    }
    let mut sound = read_u32(session, GAME_SESSION_SOUND) as usize;
    if sound == 0 {
        if let Some(rt) = current_runtime(g_game_session) {
            if let Some((world, _)) = runtime_world_root(rt) {
                sound = read_u32(world, GAME_WORLD_SOUND) as usize;
            }
        }
    }
    if sound == 0 {
        return Some(0);
    }
    Some(read_i32(sound, DS_SOUND_VOLUME).clamp(0, 0x10000))
}

pub unsafe fn runtime_world_root(runtime: usize) -> Option<(usize, usize)> {
    if runtime == 0 {
        return None;
    }
    let world = read_u32(runtime, GAME_RUNTIME_WORLD) as usize;
    let root = read_u32(runtime, GAME_RUNTIME_WORLD_ROOT) as usize;
    if world == 0 || root == 0 {
        return None;
    }
    Some((world, root))
}
