# wkChatters

Emotes, thought-bubble reactions, confetti, tomato throws, and meme sounds for **Worms Armageddon 3.8.1** — **zero desync, draw-only, and ridiculously easy to use.**

<!-- Replace these placeholders with your GIFs/screenshots later -->
<!-- ![Reaction HUD preview](docs/hud.png) -->
<!-- ![Enemy turn reaction GIF](docs/reaction.gif) -->

---

## Why it's great

- **React during your enemy's turn** — waiting for your opponent to aim? Press **`T`**, pick an emote, and pop a thinking bubble, particle burst, or throw a tomato at them right from your own worms.
- **No typing needed** — 100% keyboard-driven Quick-Reaction HUD (never interferes with your mouse or game cursor).
- **Stays open while spectating or waiting** — send as many reactions as you want; the HUD closes automatically the instant your turn starts so you never lose control.
- **Remembers your last pick** — reopen the HUD and your last emote & worm are already selected.
- **100% desync-free** — everything goes through normal WA chat. Vanilla players just see `:trollface:` in chat; players with `wkChatters` see the full pixel-art emotes, animations, and sounds.

---

## Install (2 steps)

1. Copy **`wkChatters.dll`** and **`wkChatters.ini`** from `dist/` into your Worms Armageddon folder.
2. Make sure **Load WormKit modules** is enabled in WA's Advanced Options.

That's it! (If `wkChatters.ini` is missing, it creates one automatically with sensible defaults.)

---

## How to Use

Press **`T`** anytime during a match (enemy turn, spectating, offline, or your own turn) to open the HUD in the top-left corner.

| Key | What it does |
| --- | --- |
| **`T`** | Open / close the Reaction HUD |
| **`Arrow keys`** | Pick an emote (7×5 grid, 35 emotes) |
| **`Shift`** | **Thinking bubble** on your remembered worm (or throws a tomato on `:tomato:`) |
| **`Alt`** | **Spam burst** on your remembered worm (12 upward particles + 3 emotes in chat) |
| **`Enter`** | Post the emote in chat only (`:emote:`) |
| **`1`–`8`** | Select worm `#1`–`#8` & send **Thinking** (shows each worm's initials under its number!) |
| **`0`** | Select **Auto** (first alive worm) & send **Thinking** |
| **`Alt` + `1`–`8`** | Select worm `#1`–`#8` & send **Spam** (on `:tomato:`, throws from worm `#N` at the enemy!) |
| **`Alt` + `0`** | Select **Auto** & send **Spam** (or throw a tomato) |
| **`Esc`** | Close the HUD |

*(Secondary shortcut: `Ctrl + 1–8` / `Ctrl + 0` also works for spam. Using `Alt` avoids Windows' `Ctrl+Shift` keyboard-layout switch!)*

---

## Chat Commands (optional)

Prefer typing? Live `:...` autocomplete pops up while you type in chat:

| Command | Effect |
| --- | --- |
| `:trollface:` | Inline emote in chat |
| `:t_trollface:` | Thinking bubble on your first alive worm + emote in chat |
| `:t3_trollface:` | Thinking bubble on worm `#3` (falls back to first alive if dead) |
| `:s_eyes:` | 12-particle upward cone spam on your first alive worm + 3 emotes in chat |
| `:s2_eyes:` | Spam burst on worm `#2` |
| `:tomato:` | Throws a spinning tomato from your worm at the enemy + splat + sound |
| `:tomato4:` | Throws a tomato specifically from worm `#4` at the enemy |
| `:confetti:` | Confetti fountain on your worm + party popper sound |
| `:fah:` / `FAHHHHH` | Comic burst reaction + dramatic yell sound |

---

## Included Emotes (35)

`trollface` · `eyes` · `moai` · `tomato` · `confetti` · `fah` · `smile` · `laugh` · `cry` · `angry` · `skull` · `clown` · `pog` · `sweat` · `fire` · `heart` · `thumbsup` · `gg` · `rip` · `100` · `salt` · `thinking` · `anger` · `question` · `woozy_face` · `cold_face` · `face_with_raised_eyebrow` · `nerd` · `robot` · `handshake` · `v` · `speaking_head` · `smirk` · `pinched_fingers` · `cat`

Handy aliases:
- `tiki`, `moyai`, `vine`, `boom` → `moai`
- `sus`, `eyebrow` → `face_with_raised_eyebrow`
- `woozy` → `woozy_face` · `cold` → `cold_face` · `peace` → `v`
- `speaking`, `yapping` → `speaking_head` · `pinched`, `italian` → `pinched_fingers`
- `laughing_cat` → `cat` · `fahh`, `fahhh` → `fah`

### Sounds & Cooldowns

Local SFX automatically follow **WA's own SFX volume & mute setting** (with an extra 25% dampening so they never overpower the game). Thinking bubbles are completely silent.

| Trigger | Sound | Cooldown |
| --- | --- | --- |
| `:moai:` / `:face_with_raised_eyebrow:` | Vine Boom | 10s per player |
| `:cat:` | Laughing Cat | 10s per player |
| `:confetti:` | Party Popper | 10s per player |
| `:fah:` / `FAHHHH+` | FAH | 10s per player |
| `:tomato:` | Impact Splat | 3s per player |

The HUD shows a small **ready dot** on sound emotes and a live **countdown bar** (`XS`) whenever a sound or tomato is on cooldown.

---

## Custom Emotes & Sounds

Drop your own files into your Worms Armageddon folder:

- **Emotes:** `wkChatters\emotes\<name>.png` (any size — auto-resized and palette-matched)
- **Sounds:** `wkChatters\sounds\<tomato|confetti|fah|vine|laughing_cat>.wav`

---

## Configuration (`wkChatters.ini`)

Everything works great out of the box. Common toggles:

- `hotkey=T` — change the HUD key
- `allow_hud_on_own_turn=1` — set to `0` to only allow opening the HUD when it's not your turn
- `auto_unignore_emotes=1` — prevents WA's 5-msgs/sec flood filter from auto-ignoring emote spam (manual `/ignore` and plain-text spam protection still work normally!)
- `[sounds]` `enabled=1` — toggle all SFX or individual sounds (`tomato`, `confetti`, `fah`, `vine`, `laughing_cat`)
- `spam_count=12`, `max_particles=128`, `cooldown_ms=800`

---

## Compatibility

- **Zero desync** — draw-only presentation and local audio; never touches WA's RNG, physics, or network protocol.
- **Safe with other WormKit modules** — uses only non-destructive `E8` call-site chains and Win32 `SetWindowSubclass` (**0 prologue detours**). Works alongside WormBench, `wkHatFun`, `wkFOW`, `wkZoom`, `wkSuperFrontend`, etc.
- **All renderers** — DirectDraw, D3D7, D3D9 (software & shader), and OpenGL.
- **All WA 3.8.1 builds** — checks `FileVersion 3.8.1` and scans in memory (works on Steam, GOG, CD, etc.).
- **Resolution-aware HUD** — crisp integer scaling at `1×` (480p–720p), `2×` (1080p–1440p), and `3×` (4K).

---

## Build from Source

Requires Rust with the `i686-pc-windows-msvc` target (and Python + Pillow if regenerating assets):

```powershell
powershell -ExecutionPolicy Bypass -File tools\build.ps1
```

Outputs `dist\wkChatters.dll`, `dist\wkChatters.ini`, and `dist\README.txt`.
