param(
    [switch]$RegenAssets
)

$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
Push-Location $Root
try {
    $NeedAssets = $RegenAssets -or -not (Test-Path "$Root\assets\thought_bubble.png") -or -not (Test-Path "$Root\assets\sounds\fah.wav")
    if ($NeedAssets) {
        Write-Host "==> Generating bundled assets..."
        python "$Root\tools\generate_assets.py"
        if ($LASTEXITCODE -ne 0) { throw "generate_assets.py failed" }
    }

    Write-Host "==> Running unit tests..."
    cargo test
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }

    Write-Host "==> Building release wkChatters.dll (i686-pc-windows-msvc)..."
    cargo build --release --target i686-pc-windows-msvc
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }

    $Dist = Join-Path $Root "dist"
    New-Item -ItemType Directory -Force -Path $Dist | Out-Null
    Copy-Item "$Root\target\i686-pc-windows-msvc\release\wk_chatters.dll" "$Dist\wkChatters.dll" -Force

    $IniPath = Join-Path $Dist "wkChatters.ini"
    if (-not (Test-Path $IniPath)) {
        @"
[general]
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
"@ | Set-Content -Path $IniPath -Encoding ASCII
    }

    @"
wkChatters v0.1.0 — Worms Armageddon 3.8.1
==========================================
Draw-only, zero-desync WormKit module compatible with WormBench, wkHatFun,
wkFOW, wkZoom, and all WA renderers (DirectDraw, D3D7, D3D9, OpenGL).

Install:
  Copy wkChatters.dll and wkChatters.ini into your Worms Armageddon folder
  (with "Load WormKit modules" enabled in Advanced Options).

Optional custom packs:
  Drop 24x24 (or any size) PNGs into:  wkChatters\emotes\<name>.png
  Drop override WAVs into:             wkChatters\sounds\<tomato|confetti|fah|pop|vine|laughing_cat>.wav

Chat commands (sent via normal WA chat, zero desync):
  :trollface:        Inline emote in chat
  :t_trollface:      Thinking bubble with emote on your first alive worm
  :t2_trollface:     Thinking bubble on worm #2 (falls back to first alive if dead)
  :s_eyes:           12-particle upward cone spam (180..0 deg) on your first alive worm
  :s3_eyes:          Particle cone spam on worm #3
  :tomato:           Throws a visual tomato at enemy/turn worm + splat + SFX
  :tomato3:          Throws a visual tomato from your worm #3 at the enemy worm
  :confetti:         Confetti burst on your worm + party popper SFX
  :fah:              FAHHHHHHHHH reaction + dramatic SFX (also triggers on FAHHHH+)

Hotkeys (100% keyboard, zero mouse interference, auto-scales 1x/2x/3x up to 4K):
  T                  Open Reaction HUD (top-left, remembers last emote & worm)
  Arrow keys         Move highlight across the 7x5 emote grid (35 emotes)
  Shift              Thinking on remembered worm (:t_emote:, or tomato throw on :tomato:)
  Alt                Spam on remembered worm (:s_emote: -> 3 emotes in chat + 12 particles)
  Enter              Post highlighted emote in chat (:emote:)
  1..8               Select worm 1..8 & send Thinking (:t1_emote: .. :t8_emote:, or :tomato1:..:tomato8:)
  0                  Select auto (first alive) & send Thinking (:t_emote:, or :tomato:)
  Alt + 1..8         Select worm 1..8 & send Spam (or throw tomato from worm 1..8 to enemy)
  Alt + 0            Select auto & send Spam (or throw tomato)
  (Ctrl + 1..8 / Ctrl + 0 also work as secondary spam bindings)
  Esc                Close Reaction HUD (stays open when spectating or not your turn)

Cooldowns (shown live on HUD cards):
  Meme SFX           10s per player (respects WA SFX volume/mute, -25% dampened)
  Tomato throw       3s per player
"@ | Set-Content -Path (Join-Path $Dist "README.txt") -Encoding ASCII

    Write-Host "==> Done! Output in $Dist\wkChatters.dll"
} finally {
    Pop-Location
}
