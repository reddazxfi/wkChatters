//! Verified WA 3.8.1 struct offsets (cross-checked against WormForgeNew & WA.exe 3.8.1).

pub const IMAGE_BASE: u32 = 0x0040_0000;

// GameSession
pub const GAME_SESSION_HWND: usize = 0x08;
pub const GAME_SESSION_RUNTIME: usize = 0xA0;
pub const GAME_SESSION_SOUND: usize = 0xA8;

// GameRuntime
pub const GAME_RUNTIME_WORLD_ROOT: usize = 0x08;
pub const GAME_RUNTIME_CHAT_LOG: usize = 0x18;
pub const GAME_RUNTIME_CHAT_BAR: usize = 0x1C;
pub const GAME_RUNTIME_CHAT_EDIT: usize = 0x24;
pub const GAME_RUNTIME_CHAT_RING: usize = 0x28;
pub const GAME_RUNTIME_CHAT_LINE_COUNT: usize = 0x2A0;
pub const GAME_RUNTIME_CHAT_ALT_COUNT: usize = 0x2A4;
pub const GAME_RUNTIME_CHAT_LINE_H: usize = 0x2B0;
pub const GAME_RUNTIME_CHAT_ALLOW: usize = 0x2B4;       // i32[13]: 1 = allowed, 0 = ignored
pub const GAME_RUNTIME_CHAT_FLOOD_COUNT: usize = 0x31C; // i32[13]: msgs in current second (5 -> auto-ignore)
pub const GAME_RUNTIME_CHAT_MAX_SLOTS: usize = 13;
pub const GAME_RUNTIME_CHAT_ANIM: usize = 0x3FC;
pub const GAME_RUNTIME_CHAT_LOG_CHANGED: usize = 0x404;
pub const GAME_RUNTIME_CHAT_OPEN: usize = 0x40C;
pub const GAME_RUNTIME_CHAT_IN_USE: usize = 0x410;
pub const GAME_RUNTIME_CHAT_EXTENDED: usize = 0x414;
pub const GAME_RUNTIME_MENU_STATE: usize = 0x434;
pub const GAME_RUNTIME_WORLD: usize = 0x488;
pub const GAME_RUNTIME_GAME_STATE: usize = 0x484;

// ChatEditBox (GameRuntime + 0x24)
pub const CHAT_EDIT_LEN: usize = 0x24;
pub const CHAT_EDIT_BUF: usize = 0x28;

// ChatRing (GameRuntime + 0x28)
pub const CHAT_RING_LEN: usize = 0x18;

// GameWorld
pub const GAME_WORLD_DISPLAY: usize = 0x04;
pub const GAME_WORLD_SOUND: usize = 0x08;
pub const GAME_WORLD_NET_SESSION: usize = 0x1C;
pub const GAME_WORLD_GAME_INFO: usize = 0x24;
pub const GAME_WORLD_RENDER_QUEUE: usize = 0x524;
pub const GAME_WORLD_TEXTBOX: usize = 0x544;
pub const GAME_WORLD_FRAME_COUNTER: usize = 0x5CC;
pub const GAME_WORLD_VIEW_CX: usize = 0x779C;
pub const GAME_WORLD_VIEW_CY: usize = 0x77A0;
pub const GAME_WORLD_VIEWPORT_W: usize = 0x77AC;
pub const GAME_WORLD_VIEWPORT_H: usize = 0x77B0;
pub const GAME_WORLD_MAP_READY: usize = 0x7EF8;
pub const GAME_WORLD_FAST_FORWARD: usize = 0x98AC; // i32: nonzero while skipping ahead in a replay
pub const GAME_WORLD_FAST_FORWARD_ACTIVE: usize = 0x98B0; // i32: nonzero during replay turbo in Game__ProcessLogic

// GameInfo (GameWorld + 0x24)
pub const GAME_INFO_REPLAY_ACTIVE: usize = 0xDB08; // u8: nonzero during replay playback (REPLAY_ACTIVE 0xDB48 - 0x40)
pub const GAME_INFO_SHOW_TIMESTAMPS: usize = 0xF3A4; // char* prefix format if non-null

// DSSound
pub const DS_SOUND_VOLUME: usize = 0x8A4; // Fixed 16.16 master SFX volume (0..=0x10000)
pub const GAME_INFO_TEAM_RECORDS: usize = 0x450;
pub const GAME_INFO_TEAM_RECORD_STRIDE: usize = 0xBB8;
pub const GAME_INFO_TEAM_OWNER: usize = 0x0;
pub const GAME_INFO_TEAM_COLOUR: usize = 0x1;
pub const GAME_INFO_TEAM_WORM_COUNT: usize = 0xBB4;
pub const GAME_INFO_LOCAL_MACHINE: usize = 0xD9DC;

// DisplayGfx
pub const DISPLAY_WIDTH: usize = 0x3548;
pub const DISPLAY_HEIGHT: usize = 0x354C;
pub const DISPLAY_VIEW_X: usize = 0x3560;
pub const DISPLAY_VIEW_Y: usize = 0x3564;
pub const DISPLAY_PALETTE_ENTRIES: usize = 0x358D;
pub const DISPLAY_LAYER_0: usize = 0x3D9C;

// DisplayGfx vtable byte offsets
pub const DISPLAY_VT_GET_FONT_METRIC: usize = 0x24; // slot 9
pub const DISPLAY_VT_FILL_RECT: usize = 0x48; // slot 18
pub const DISPLAY_VT_DRAW_SCALED: usize = 0x50; // slot 20

// Entities & Worms
pub const ENT_PARENT: usize = 0x14;
pub const ENT_SHARED_DATA: usize = 0x24;
pub const ENT_WORLD: usize = 0x2C;
pub const ENT_POS_X: usize = 0x84;
pub const ENT_POS_Y: usize = 0x88;

pub const WORM_TEAM: usize = 0xFC;
pub const WORM_INDEX: usize = 0x100;
pub const WORM_TURN_ACTIVE: usize = 0x104;
pub const WORM_NAME: usize = 0x2F0;
pub const WORM_FACING: usize = 0x3DC;

pub const TEAM_OWNER_MACHINE: usize = 0x40;
pub const WORLD_ROOT_CURRENT_TEAM: usize = 0x12C;

// SharedData / TeamArena
pub const SHARED_KEY_WORM: u32 = 0x02;
pub const ARENA_WORM_STATE: usize = 0x4090;
pub const ARENA_WORM_HP: usize = 0x40EC;
pub const WORLD_TEAM_STRIDE: usize = 0x51C;
pub const ARENA_WORM_STRIDE: usize = 0x9C;
pub const WORM_STATE_DEAD: i32 = 0x87;
pub const MAX_TEAMS: u32 = 6;
pub const MAX_WORMS_PER_TEAM: u32 = 8;

// Textbox (GameWorld + 0x544)
pub const TEXTBOX_STYLE: usize = 0x8;
pub const TEXTBOX_CACHED_SCALE: usize = 0x130;
pub const TEXTBOX_STYLE_SMALL: i32 = 0;

// RenderQueue (GameWorld + 0x524)
pub const RQ_BUFFER_OFFSET: usize = 0x0;
pub const RQ_COUNT: usize = 0x10004;
pub const RQ_PTRS: usize = 0x10008;
pub const RQ_MAX_ENTRIES: usize = 0x800;
pub const RQ_RESERVE_HEADROOM: usize = 64;

// BitGrid (0x2C bytes)
pub const BITGRID_VTABLE: usize = 0x00;
pub const BITGRID_EXTERNAL: usize = 0x04;
pub const BITGRID_DATA: usize = 0x08;
pub const BITGRID_BPP: usize = 0x0C;
pub const BITGRID_STRIDE: usize = 0x10;
pub const BITGRID_W: usize = 0x14;
pub const BITGRID_H: usize = 0x18;
pub const BITGRID_CLIP_L: usize = 0x1C;
pub const BITGRID_CLIP_T: usize = 0x20;
pub const BITGRID_CLIP_R: usize = 0x24;
pub const BITGRID_CLIP_B: usize = 0x28;
