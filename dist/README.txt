wkChatters v0.1.0 ? Worms Armageddon 3.8.1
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
  T                  Open Reaction HUD (or close if open)
  Arrow keys         Move highlight across the 7x5 emote grid (35 emotes)
  Shift              Post highlighted emote in chat (:emote:)
  1..8               Send Thinking on worm 1..8 (:t1_emote: .. :t8_emote:)
  0                  Send Thinking on first alive worm (:t_emote:)
  Ctrl + 1..8        Send Spam on worm 1..8 (:s1_emote: .. :s8_emote:, or :tomato1:..:tomato8: throw from worm 1..8 to enemy)
  Ctrl + 0 / Shift   Send Spam on first alive worm (:s_emote:, or :tomato:)
  Esc                Close Reaction HUD
