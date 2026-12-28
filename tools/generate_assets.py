#!/usr/bin/env python3
"""Generate bundled sprites, cleaned WA thought bubble frames, and local-only SFX for wkChatters."""

import math
import os
import random
import struct
import wave
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
ASSETS = ROOT / "assets"
EMOTES = ASSETS / "emotes"
SOUNDS = ASSETS / "sounds"

SRC_THOUGHT = Path(
    r"C:\Users\lucia\.gemini\antigravity\brain\3873a8a4-eb72-4ac1-9598-6b971207791e\.user_uploaded\media_1798244233975_06602316.png"
)


def make_dirs():
    EMOTES.mkdir(parents=True, exist_ok=True)
    SOUNDS.mkdir(parents=True, exist_ok=True)


def extract_thought_bubble():
    """Extract frames 5..33 from WA's TCloud strip into uniform 55x55 RGBA frames with '?' removed."""
    if not SRC_THOUGHT.exists():
        raise FileNotFoundError(f"Missing uploaded thought bubble strip: {SRC_THOUGHT}")
    src = Image.open(SRC_THOUGHT).convert("RGBA")
    bg = src.getpixel((0, 0))
    # Frame pitch is 55.5 px, active frames 5..33 (29 frames).
    # Pop-in: 0..16 (17 frames), Hold: 17 (cleaned full cloud), Burst-out: 18..24 (7 frames).
    # Actually emit 17 pop-in + 1 hold + 7 burst = 25 frames, or all 29 frames cleaned!
    # Emitting 29 cleaned frames gives authentic cloud puff expansion too.
    frame_w, frame_h = 55, 55
    keep_indices = list(range(5, 34))  # 29 frames: 0..16 pop-in, 17..21 hold, 22..28 burst
    out = Image.new("RGBA", (frame_w, frame_h * len(keep_indices)), (0, 0, 0, 0))

    total_red_removed = 0
    for out_idx, fi in enumerate(keep_indices):
        y0 = int(round(fi * 55.5))
        y1 = min(y0 + frame_h, src.height)
        tile = Image.new("RGBA", (frame_w, frame_h), (0, 0, 0, 0))
        for y in range(y0, y1):
            for x in range(min(frame_w, src.width)):
                r, g, b, a = src.getpixel((x, y))
                # Background chroma key (192,192,128) or near-bg fringe
                if (
                    abs(r - bg[0]) <= 3
                    and abs(g - bg[1]) <= 3
                    and abs(b - bg[2]) <= 3
                ):
                    continue
                # Remove the red '?' mark and its pinkish anti-aliased fringe inside the cloud
                is_red = (r > 135 and (r - g) > 32 and (r - b) > 32) or (
                    r > 170 and g < 145 and b < 145
                )
                # For burst frames (fi >= 28), also wipe tiny interior '?' remnants
                # that sit in the cloud center box (18..36, 12..30)
                if is_red:
                    if fi <= 29:
                        r, g, b, a = 248, 248, 255, 255
                    else:
                        continue
                    total_red_removed += 1
                tile.putpixel((x, y - y0), (r, g, b, 255))

        # On the late burst frames (fi >= 29), remove any pale leftover '?' dots
        # strictly inside the center of the ring (the outer puffs sit near radius >= 14).
        if fi >= 29:
            for ty in range(13, 29):
                for tx in range(21, 33):
                    # Center puff at fi 29-31 is dead-center (26..28, 19..23); wait - inspect if center puff exists!
                    pass

        # Clean up any single isolated residual pinkish pixels inside the cloud for hold/early-burst
        if 17 <= fi <= 29:
            # 2-pass neighbor-aware red fringe sweep inside interior
            for _ in range(2):
                to_white = []
                for ty in range(10, 34):
                    for tx in range(16, 40):
                        px = tile.getpixel((tx, ty))
                        if px[3] == 0:
                            continue
                        r, g, b, _ = px
                        if r - b > 20 and r - g > 20:
                            to_white.append((tx, ty))
                for tx, ty in to_white:
                    tile.putpixel((tx, ty), (248, 248, 255, 255))
                    total_red_removed += 1

        out.paste(tile, (0, out_idx * frame_h))

    # Double-check zero red pixels remain anywhere in thought_bubble.png
    rem_red = 0
    for y in range(out.height):
        for x in range(out.width):
            r, g, b, a = out.getpixel((x, y))
            if a > 0 and r > 140 and (r - g) > 35 and (r - b) > 35:
                rem_red += 1
    out_path = ASSETS / "thought_bubble.png"
    out.save(out_path)
    print(f"thought_bubble.png: {out.size[0]}x{out.size[1]} ({len(keep_indices)} frames), red_removed={total_red_removed}, red_remaining={rem_red}")


def make_mini_bubble():
    """16x16 white thinking cloud with blue-grey outline & 2 tiny trailing dots for chat :t_emote:."""
    im = Image.new("RGBA", (16, 16), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    ol = (90, 105, 165, 255)
    wh = (248, 248, 255, 255)
    # Main cloud puffs (outline then fill)
    puffs = [(2, 1, 14, 11), (1, 3, 7, 10), (9, 3, 15, 10), (4, 0, 12, 7)]
    for b in puffs:
        d.ellipse(b, fill=ol)
    # Inner fills
    fills = [(3, 2, 13, 10), (2, 4, 6, 9), (10, 4, 14, 9), (5, 1, 11, 6)]
    for b in fills:
        d.ellipse(b, fill=wh)
    # Trailing dots at bottom-left
    d.ellipse((3, 11, 5, 13), fill=ol)
    im.putpixel((4, 12), wh)
    d.ellipse((1, 13, 3, 15), fill=ol)
    im.putpixel((2, 14), wh)
    im.save(ASSETS / "mini_bubble.png")


def make_tomato_splat():
    """32x32 rich red tomato splat with darker edges and yellow seeds."""
    im = Image.new("RGBA", (32, 32), (0, 0, 0, 0))
    d = ImageDraw.Draw(im)
    dark = (140, 18, 18, 255)
    mid = (218, 32, 24, 255)
    bright = (245, 72, 48, 255)
    seed = (248, 214, 92, 255)
    blobs = [
        (7, 8, 25, 24),
        (3, 13, 11, 20),
        (21, 10, 29, 17),
        (10, 3, 18, 11),
        (13, 20, 21, 28),
        (22, 19, 28, 25),
        (5, 6, 10, 11),
        (19, 4, 24, 9),
    ]
    for (x0, y0, x1, y1) in blobs:
        d.ellipse((x0, y0, x1, y1), fill=dark)
    for (x0, y0, x1, y1) in blobs:
        d.ellipse((x0 + 1, y0 + 1, x1 - 1, y1 - 1), fill=mid)
    # Bright inner sheen
    d.ellipse((10, 10, 20, 18), fill=bright)
    d.ellipse((12, 11, 16, 14), fill=(255, 130, 105, 255))
    # Drops
    for x, y in [(2, 9), (29, 20), (8, 27), (26, 5), (15, 30)]:
        d.ellipse((x - 1, y - 1, x + 1, y + 1), fill=dark)
        im.putpixel((x, y), mid)
    # Yellow tomato seeds
    for x, y in [(12, 18), (19, 14), (16, 21), (10, 13)]:
        im.putpixel((x, y), seed)
        im.putpixel((x + 1, y), seed)
    im.save(ASSETS / "tomato_splat.png")


def make_worm_icon():
    """12x12 classic pink WA worm facing right, drawn next to the 1-8 HUD pills."""
    # Exact 12x12 hand-pixeled sprite:
    # . = transparent, O = outline, P = pink, S = shade, H = highlight, W = eye white, K = pupil, B = brow/mouth
    grid = [
        "....OOOO....",
        "...OHPPPO...",
        "..OPWPWWO...",
        "..OPWKWKO...",
        "..OPWPWWO...",
        "..OPPPPPO...",
        "..OSPPBPO...",
        "...OSPPPO...",
        ".OO.OSPPPO..",
        "OPOO.OSPPPO.",
        "OSPPSSSPPPSO",
        ".OOOOOOOOOO.",
    ]
    pal = {
        ".": (0, 0, 0, 0),
        "O": (48, 24, 34, 255),
        "P": (246, 170, 184, 255),
        "S": (198, 114, 134, 255),
        "H": (255, 220, 228, 255),
        "W": (252, 252, 255, 255),
        "K": (20, 20, 24, 255),
        "B": (132, 48, 66, 255),
    }
    im = Image.new("RGBA", (12, 12), (0, 0, 0, 0))
    for y, row in enumerate(grid):
        for x, ch in enumerate(row):
            im.putpixel((x, y), pal[ch])
    im.save(ASSETS / "worm_icon.png")
    print("worm_icon.png: 12x12")


def new_emote():
    return Image.new("RGBA", (24, 24), (0, 0, 0, 0))


def save_emote(im, name):
    im.save(EMOTES / f"{name}.png")


def draw_circle_face(base_color, shade_color, outline=(28, 20, 16, 255)):
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.ellipse((1, 1, 22, 22), fill=outline)
    d.ellipse((2, 2, 21, 21), fill=shade_color)
    d.ellipse((2, 2, 20, 19), fill=base_color)
    # subtle highlight
    d.arc((4, 4, 15, 13), 195, 280, fill=(255, 255, 220, 255))
    return im, d


def gen_emotes():
    bk = (20, 20, 24, 255)
    wh = (250, 250, 255, 255)
    gy = (180, 185, 195, 255)
    yl = (252, 212, 42, 255)
    yl_d = (218, 160, 18, 255)
    rd = (228, 36, 30, 255)
    rd_d = (155, 18, 18, 255)
    bl = (48, 148, 248, 255)
    gn = (56, 190, 62, 255)
    gn_d = (30, 118, 38, 255)
    or_ = (250, 128, 24, 255)
    pk = (248, 96, 150, 255)
    br = (156, 98, 52, 255)
    br_d = (98, 56, 28, 255)
    br_l = (208, 146, 86, 255)

    # 1. trollface (high-contrast iconic grin)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Outer lumpy chin/cheek silhouette
    d.polygon(
        [(3, 7), (7, 3), (17, 3), (22, 7), (22, 13), (19, 19), (12, 22), (5, 19), (2, 13)],
        fill=bk,
    )
    d.polygon(
        [(4, 8), (8, 4), (16, 4), (21, 8), (21, 13), (18, 18), (12, 21), (6, 18), (3, 13)],
        fill=wh,
    )
    # Wrinkled brow + squinting mischievous eyes
    d.line((5, 6, 11, 7), fill=bk)
    d.line((13, 7, 19, 6), fill=bk)
    d.rectangle((5, 8, 10, 10), fill=bk)
    d.rectangle((6, 9, 9, 9), fill=wh)
    d.point((8, 9), fill=bk)
    d.rectangle((14, 8, 19, 10), fill=bk)
    d.rectangle((15, 9, 18, 9), fill=wh)
    d.point((17, 9), fill=bk)
    # Smirk cheeks & nose
    d.line((11, 10, 13, 11), fill=bk)
    d.line((13, 11, 11, 12), fill=bk)
    d.line((4, 12, 6, 11), fill=gy)
    d.line((18, 11, 20, 12), fill=gy)
    # Huge iconic toothy troll grin
    d.polygon([(4, 13), (20, 12), (18, 18), (6, 18)], fill=bk)
    d.polygon([(5, 14), (19, 13), (17, 17), (7, 17)], fill=wh)
    d.line((6, 15, 18, 15), fill=bk)
    for tx in [8, 11, 14, 16]:
        d.line((tx, 14, tx, 17), fill=bk)
    # Strong chin wrinkle
    d.line((9, 19, 15, 19), fill=bk)
    save_emote(im, "trollface")

    # 2. eyes (fun side-glancing 👀)
    im = new_emote()
    d = ImageDraw.Draw(im)
    for cx in [6, 17]:
        d.ellipse((cx - 5, 3, cx + 5, 20), fill=bk)
        d.ellipse((cx - 4, 4, cx + 4, 19), fill=wh)
        # Side-glancing dark iris + specular glint
        d.ellipse((cx - 4, 8, cx + 1, 15), fill=bk)
        d.ellipse((cx - 3, 9, cx, 14), fill=(36, 48, 80, 255))
        d.point((cx - 2, 10), fill=wh)
        d.point((cx - 3, 10), fill=wh)
    save_emote(im, "eyes")

    # 3. moai (Easter Island stone head 🗿 — replaces old tiki mask)
    im = new_emote()
    d = ImageDraw.Draw(im)
    st_bk = (34, 36, 40, 255)
    st_d = (78, 82, 90, 255)
    st_m = (132, 136, 144, 255)
    st_l = (176, 180, 188, 255)
    st_hi = (212, 216, 222, 255)
    # Outer carved silhouette (slightly angled iconic side-front Moai profile)
    d.polygon(
        [(6, 1), (17, 1), (19, 5), (19, 10), (20, 14), (18, 21), (14, 22), (7, 22), (4, 18), (5, 7)],
        fill=st_bk,
    )
    # Base shadow stone body
    d.polygon(
        [(7, 2), (16, 2), (18, 6), (18, 10), (19, 14), (17, 20), (14, 21), (8, 21), (5, 17), (6, 7)],
        fill=st_d,
    )
    # Main lit front/left stone plane
    d.polygon(
        [(7, 2), (14, 2), (15, 7), (14, 20), (8, 20), (6, 17), (7, 7)],
        fill=st_m,
    )
    # Flat sunlit forehead / crown
    d.polygon([(7, 2), (15, 2), (16, 5), (6, 5)], fill=st_l)
    d.line((7, 2, 14, 2), fill=st_hi)
    # Heavy overhanging brow ridge
    d.rectangle((6, 5, 17, 7), fill=st_l)
    d.line((6, 5, 16, 5), fill=st_hi)
    # Deep recessed eye sockets
    d.rectangle((6, 7, 10, 9), fill=st_bk)
    d.rectangle((13, 7, 17, 9), fill=st_bk)
    d.line((6, 9, 9, 9), fill=st_d)
    d.line((13, 9, 16, 9), fill=st_d)
    # Prominent long triangular Moai nose
    d.polygon([(10, 7), (13, 7), (14, 14), (9, 14)], fill=st_l)
    d.line((10, 7, 10, 14), fill=st_hi)
    d.line((13, 7, 14, 14), fill=st_d)
    d.line((9, 14, 14, 14), fill=st_bk)
    # Side carved ear
    d.rectangle((17, 9, 18, 15), fill=st_m)
    d.line((17, 9, 17, 15), fill=st_d)
    # Stoic stern mouth & jaw ridge
    d.line((7, 17, 15, 17), fill=st_bk)
    d.line((8, 16, 14, 16), fill=st_l)
    d.line((8, 18, 14, 18), fill=st_d)
    # Strong flat chin highlight
    d.line((8, 20, 13, 20), fill=st_m)
    # Subtle stone crack / texture specks
    im.putpixel((7, 12), st_d)
    im.putpixel((15, 12), st_m)
    save_emote(im, "moai")
    old_tiki = EMOTES / "tiki.png"
    if old_tiki.exists():
        old_tiki.unlink()

    # 4. tomato (glossy bright red tomato with leafy stem)
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.ellipse((2, 5, 21, 22), fill=rd_d)
    d.ellipse((3, 6, 20, 21), fill=rd)
    d.ellipse((5, 7, 17, 17), fill=(242, 62, 46, 255))
    # Specular highlight
    d.ellipse((6, 9, 9, 12), fill=(255, 175, 160, 255))
    d.point((7, 9), fill=wh)
    # Green calyx leaves & stem
    d.polygon([(11, 2), (13, 2), (13, 7), (11, 7)], fill=gn_d)
    d.polygon([(6, 6), (11, 5), (12, 8), (8, 9)], fill=gn)
    d.polygon([(17, 6), (12, 5), (11, 8), (15, 9)], fill=gn)
    d.point((12, 1), fill=gn_d)
    d.line((9, 6, 14, 6), fill=gn_d)
    save_emote(im, "tomato")

    # 5. confetti (party popper 🎉)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Gold cone
    d.polygon([(2, 21), (6, 8), (15, 17)], fill=bk)
    d.polygon([(4, 19), (7, 10), (13, 16)], fill=yl)
    d.line((6, 13, 10, 17), fill=or_)
    d.line((5, 16, 8, 19), fill=or_)
    # Bursting streamers & confetti squares
    d.line((11, 11, 17, 4), fill=rd)
    d.line((13, 13, 21, 9), fill=bl)
    d.line((9, 9, 10, 3), fill=pk)
    for x, y, c in [
        (14, 3, yl),
        (19, 3, gn),
        (21, 6, pk),
        (18, 13, yl),
        (14, 8, gn),
        (22, 14, rd),
        (7, 3, bl),
        (20, 17, pk),
    ]:
        d.rectangle((x, y, x + 1, y + 1), fill=c)
    save_emote(im, "confetti")

    # 6. fah (dramatic comic FAH! yell burst)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Spiky red/yellow comic starburst
    pts = []
    for k in range(16):
        ang = k * math.pi / 8.0
        rad = 11.5 if k % 2 == 0 else 7.2
        pts.append((11.5 + rad * math.cos(ang), 11.5 + rad * math.sin(ang)))
    d.polygon(pts, fill=rd_d)
    pts2 = []
    for k in range(16):
        ang = k * math.pi / 8.0
        rad = 9.8 if k % 2 == 0 else 5.8
        pts2.append((11.5 + rad * math.cos(ang), 11.5 + rad * math.sin(ang)))
    d.polygon(pts2, fill=yl)
    # Bold screaming mouth / FAH! block letters in center
    # F
    d.rectangle((4, 8, 5, 15), fill=bk)
    d.rectangle((4, 8, 8, 9), fill=bk)
    d.rectangle((4, 11, 7, 12), fill=bk)
    # A
    d.rectangle((9, 8, 10, 15), fill=bk)
    d.rectangle((13, 8, 14, 15), fill=bk)
    d.rectangle((9, 8, 14, 9), fill=bk)
    d.rectangle((9, 11, 14, 12), fill=bk)
    # H
    d.rectangle((15, 8, 16, 15), fill=bk)
    d.rectangle((18, 8, 19, 15), fill=bk)
    d.rectangle((15, 11, 19, 12), fill=bk)
    # !
    d.rectangle((20, 8, 21, 12), fill=rd)
    d.rectangle((20, 14, 21, 15), fill=rd)
    save_emote(im, "fah")

    # 7. smile
    im, d = draw_circle_face(yl, yl_d)
    d.rectangle((7, 7, 9, 10), fill=bk)
    d.rectangle((14, 7, 16, 10), fill=bk)
    d.arc((6, 9, 17, 18), 15, 165, fill=bk, width=2)
    save_emote(im, "smile")

    # 8. laugh (tears of joy 😂)
    im, d = draw_circle_face(yl, yl_d)
    d.line((6, 9, 9, 7), fill=bk, width=2)
    d.line((17, 9, 14, 7), fill=bk, width=2)
    d.pieslice((5, 11, 18, 20), 0, 180, fill=bk)
    d.rectangle((7, 12, 16, 13), fill=wh)
    # Blue tears on sides
    d.ellipse((1, 10, 5, 16), fill=bl)
    d.ellipse((18, 10, 22, 16), fill=bl)
    d.point((2, 12), fill=wh)
    d.point((19, 12), fill=wh)
    save_emote(im, "laugh")

    # 9. cry (loud crying 😭)
    im, d = draw_circle_face(yl, yl_d)
    # Tear streams
    d.rectangle((6, 10, 9, 21), fill=bl)
    d.rectangle((14, 10, 17, 21), fill=bl)
    d.line((7, 11, 7, 20), fill=(150, 215, 255, 255))
    d.line((15, 11, 15, 20), fill=(150, 215, 255, 255))
    d.rectangle((5, 8, 10, 10), fill=bk)
    d.rectangle((13, 8, 18, 10), fill=bk)
    d.rectangle((9, 14, 14, 19), fill=bk)
    d.rectangle((10, 15, 13, 18), fill=rd_d)
    save_emote(im, "cry")

    # 10. angry
    im, d = draw_circle_face((245, 78, 42, 255), rd_d)
    d.line((5, 7, 10, 10), fill=bk, width=2)
    d.line((18, 7, 13, 10), fill=bk, width=2)
    d.rectangle((7, 10, 9, 12), fill=bk)
    d.rectangle((14, 10, 16, 12), fill=bk)
    d.arc((7, 15, 16, 22), 195, 345, fill=bk, width=2)
    save_emote(im, "angry")

    # 11. skull
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.ellipse((3, 1, 20, 16), fill=bk)
    d.rectangle((7, 13, 16, 22), fill=bk)
    d.ellipse((4, 2, 19, 15), fill=wh)
    d.rectangle((8, 14, 15, 21), fill=wh)
    # Eyes
    d.ellipse((6, 7, 10, 12), fill=bk)
    d.ellipse((13, 7, 17, 12), fill=bk)
    # Nose
    d.polygon([(11, 12), (13, 12), (12, 15)], fill=bk)
    # Teeth lines
    for tx in [9, 12, 14]:
        d.line((tx, 18, tx, 21), fill=bk)
    save_emote(im, "skull")

    # 12. clown
    im, d = draw_circle_face(wh, gy)
    # Rainbow hair tufts
    d.ellipse((0, 4, 6, 12), fill=rd)
    d.ellipse((17, 4, 23, 12), fill=bl)
    d.ellipse((1, 1, 6, 7), fill=yl)
    d.ellipse((17, 1, 22, 7), fill=gn)
    # Eyes & big red nose
    d.ellipse((7, 7, 9, 10), fill=bk)
    d.ellipse((14, 7, 16, 10), fill=bk)
    d.ellipse((9, 10, 14, 15), fill=rd)
    d.point((11, 11), fill=wh)
    # Wide red smile
    d.arc((5, 11, 18, 20), 15, 165, fill=rd, width=2)
    save_emote(im, "clown")

    # 13. pog (shocked O face)
    im, d = draw_circle_face((242, 194, 144, 255), (192, 138, 92, 255))
    d.ellipse((6, 5, 10, 9), fill=wh, outline=bk)
    d.ellipse((13, 5, 17, 9), fill=wh, outline=bk)
    d.point((8, 7), fill=bk)
    d.point((15, 7), fill=bk)
    # Big surprised O mouth
    d.ellipse((8, 11, 15, 20), fill=bk)
    d.ellipse((9, 12, 14, 19), fill=rd_d)
    d.ellipse((10, 16, 13, 19), fill=pk)
    save_emote(im, "pog")

    # 14. sweat (awkward 😅)
    im, d = draw_circle_face(yl, yl_d)
    d.arc((5, 7, 10, 12), 190, 350, fill=bk, width=2)
    d.arc((13, 7, 18, 12), 190, 350, fill=bk, width=2)
    d.pieslice((6, 11, 17, 19), 0, 180, fill=bk)
    d.rectangle((7, 12, 16, 13), fill=wh)
    # Big sweat drop
    d.polygon([(19, 3), (22, 9), (19, 12), (16, 9)], fill=(30, 90, 180, 255))
    d.polygon([(19, 5), (21, 9), (19, 11), (17, 9)], fill=bl)
    d.point((19, 7), fill=wh)
    save_emote(im, "sweat")

    # 15. fire
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.polygon(
        [(12, 1), (18, 8), (20, 15), (16, 22), (8, 22), (4, 15), (6, 9), (9, 11)],
        fill=rd_d,
    )
    d.polygon(
        [(12, 3), (17, 9), (18, 15), (15, 21), (9, 21), (6, 15), (7, 10), (10, 12)],
        fill=rd,
    )
    d.polygon([(12, 7), (16, 13), (15, 20), (9, 20), (8, 14)], fill=or_)
    d.polygon([(12, 12), (14, 17), (12, 20), (10, 17)], fill=yl)
    save_emote(im, "fire")

    # 16. heart
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.ellipse((1, 4, 12, 15), fill=rd_d)
    d.ellipse((11, 4, 22, 15), fill=rd_d)
    d.polygon([(2, 11), (21, 11), (12, 22)], fill=rd_d)
    d.ellipse((3, 5, 11, 13), fill=rd)
    d.ellipse((12, 5, 20, 13), fill=rd)
    d.polygon([(3, 11), (20, 11), (12, 20)], fill=rd)
    d.ellipse((5, 7, 8, 9), fill=(255, 170, 170, 255))
    save_emote(im, "heart")

    # 17. thumbsup
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Cuff
    d.rectangle((1, 11, 6, 21), fill=bk)
    d.rectangle((2, 12, 5, 20), fill=bl)
    # Hand & thumb
    d.rectangle((6, 9, 19, 21), fill=bk)
    d.polygon([(9, 9), (12, 2), (16, 2), (16, 9)], fill=bk)
    d.rectangle((7, 10, 18, 20), fill=yl)
    d.polygon([(10, 10), (13, 3), (15, 3), (15, 10)], fill=yl)
    for y in [13, 16, 18]:
        d.line((13, y, 18, y), fill=yl_d)
    save_emote(im, "thumbsup")

    # 18. gg (golden GG badge)
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((1, 3, 22, 20), radius=4, fill=bk)
    d.rounded_rectangle((2, 4, 21, 19), radius=3, fill=(36, 128, 64, 255))
    d.rounded_rectangle((3, 5, 20, 18), radius=2, fill=gn)
    # G (left)
    d.rectangle((5, 7, 10, 8), fill=wh)
    d.rectangle((5, 7, 6, 16), fill=wh)
    d.rectangle((5, 15, 10, 16), fill=wh)
    d.rectangle((9, 11, 10, 16), fill=wh)
    d.rectangle((8, 11, 10, 12), fill=wh)
    # G (right)
    d.rectangle((13, 7, 18, 8), fill=wh)
    d.rectangle((13, 7, 14, 16), fill=wh)
    d.rectangle((13, 15, 18, 16), fill=wh)
    d.rectangle((17, 11, 18, 16), fill=wh)
    d.rectangle((16, 11, 18, 12), fill=wh)
    save_emote(im, "gg")

    # 19. rip (tombstone)
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.rounded_rectangle((4, 2, 19, 21), radius=6, fill=bk)
    d.rounded_rectangle((5, 3, 18, 20), radius=5, fill=gy)
    d.rectangle((3, 19, 20, 22), fill=bk)
    d.rectangle((4, 20, 19, 21), fill=gn_d)
    # RIP pixels
    # R
    d.rectangle((6, 9, 6, 14), fill=bk)
    d.rectangle((6, 9, 8, 9), fill=bk)
    d.rectangle((6, 11, 8, 11), fill=bk)
    d.point((8, 10), fill=bk)
    d.point((7, 12), fill=bk)
    d.point((8, 13), fill=bk)
    d.point((8, 14), fill=bk)
    # I
    d.rectangle((11, 9, 11, 14), fill=bk)
    # P
    d.rectangle((14, 9, 14, 14), fill=bk)
    d.rectangle((14, 9, 16, 9), fill=bk)
    d.rectangle((14, 11, 16, 11), fill=bk)
    d.point((16, 10), fill=bk)
    save_emote(im, "rip")

    # 20. 100 (red underlined 100)
    im = new_emote()
    d = ImageDraw.Draw(im)
    d.rectangle((2, 17, 21, 18), fill=rd)
    d.rectangle((2, 20, 21, 21), fill=rd)
    # 1
    d.rectangle((4, 5, 5, 14), fill=rd)
    d.point((3, 6), fill=rd)
    # 0
    d.rectangle((8, 5, 12, 14), fill=rd)
    d.rectangle((9, 7, 11, 12), fill=(0, 0, 0, 0))
    # 0
    d.rectangle((15, 5, 19, 14), fill=rd)
    d.rectangle((16, 7, 18, 12), fill=(0, 0, 0, 0))
    save_emote(im, "100")

    # 21. salt (salt shaker)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Metal cap
    d.rounded_rectangle((7, 2, 16, 7), radius=2, fill=bk)
    d.rounded_rectangle((8, 3, 15, 6), radius=1, fill=gy)
    for hx in [10, 12, 14]:
        d.point((hx, 4), fill=bk)
    # Glass bottle
    d.polygon([(7, 7), (16, 7), (18, 21), (5, 21)], fill=bk)
    d.polygon([(8, 8), (15, 8), (17, 20), (6, 20)], fill=(195, 225, 245, 255))
    # White salt inside
    d.polygon([(7, 13), (16, 13), (17, 20), (6, 20)], fill=wh)
    d.line((10, 9, 9, 18), fill=wh)
    save_emote(im, "salt")

    # 22. thinking (🤔)
    im, d = draw_circle_face(yl, yl_d)
    d.line((6, 6, 10, 7), fill=bk)
    d.line((14, 8, 18, 7), fill=bk)
    d.ellipse((7, 8, 9, 11), fill=bk)
    d.ellipse((14, 9, 16, 12), fill=bk)
    d.line((8, 15, 14, 14), fill=bk, width=2)
    # Chin hand
    d.polygon([(4, 21), (10, 16), (13, 17), (12, 22), (5, 22)], fill=bk)
    d.polygon([(5, 20), (10, 17), (12, 18), (11, 21), (6, 21)], fill=yl)
    save_emote(im, "thinking")

    # 23. anger (classic anime/comic popping vein mark 💢)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # 4 curved brackets facing inward: top-left, top-right, bottom-left, bottom-right
    arcs = [
        ((-1, -1, 10, 10), 0, 90),
        ((13, -1, 24, 10), 90, 180),
        ((-1, 13, 10, 24), 270, 360),
        ((13, 13, 24, 24), 180, 270),
    ]
    # Dark outer stroke
    for box, a0, a1 in arcs:
        d.arc((box[0] - 1, box[1] - 1, box[2] + 1, box[3] + 1), a0, a1, fill=rd_d, width=5)
    # Bright red main stroke
    for box, a0, a1 in arcs:
        d.arc(box, a0, a1, fill=rd, width=3)
    # Highlight dots on inner elbows
    for px, py in [(8, 8), (15, 8), (8, 15), (15, 15)]:
        im.putpixel((px, py), (255, 140, 120, 255))
    save_emote(im, "anger")

    # 24. question (bold red comic '?' matching WA's classic thinking mark)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Dark outline silhouette
    d.arc((5, 1, 19, 13), 180, 40, fill=bk, width=7)
    d.line((15, 8, 12, 11), fill=bk, width=7)
    d.line((12, 11, 12, 15), fill=bk, width=7)
    d.ellipse((8, 16, 15, 23), fill=bk)
    # Bright red fill
    d.arc((6, 2, 18, 12), 185, 35, fill=rd, width=4)
    d.line((14, 8, 12, 11), fill=rd, width=4)
    d.line((12, 11, 12, 14), fill=rd, width=4)
    d.ellipse((9, 17, 14, 22), fill=rd)
    # Specular highlights
    d.point((9, 4), fill=(255, 175, 165, 255))
    d.point((10, 3), fill=(255, 175, 165, 255))
    d.point((11, 18), fill=(255, 175, 165, 255))
    save_emote(im, "question")

    # 25. woozy_face (dizzy asymmetric eyes & wavy mouth)
    im, d = draw_circle_face(yl, yl_d)
    # Asymmetric brows (left arched high, right slanted above wide eye)
    d.line((5, 7, 7, 5), fill=bk)
    d.line((7, 5, 10, 6), fill=bk)
    d.line((14, 5, 18, 6), fill=bk)
    # Left narrow squinting eye, right wide woozy eye
    d.rectangle((6, 9, 10, 10), fill=bk)
    d.ellipse((13, 8, 17, 12), fill=bk)
    d.ellipse((14, 9, 16, 11), fill=wh)
    d.point((15, 10), fill=bk)
    # Rosy dizzy cheeks
    d.rectangle((4, 13, 5, 14), fill=(248, 144, 72, 255))
    d.rectangle((18, 13, 19, 14), fill=(248, 144, 72, 255))
    # Crisp 2px wavy squiggly mouth
    wave_pts = [
        (6, 16), (7, 16), (8, 15), (9, 15),
        (10, 16), (11, 17), (12, 17), (13, 16),
        (14, 15), (15, 15), (16, 16), (17, 16),
    ]
    for wx, wy in wave_pts:
        im.putpixel((wx, wy), bk)
        im.putpixel((wx, wy + 1), bk)
    save_emote(im, "woozy_face")

    # 26. cold_face (freezing icy blue face with icicles & chattering teeth)
    ice_ol = (18, 42, 86, 255)
    ice_base = (74, 174, 248, 255)
    ice_shade = (34, 110, 204, 255)
    ice_hi = (210, 242, 255, 255)
    im, d = draw_circle_face(ice_base, ice_shade, outline=ice_ol)
    # Forehead & cheek frost sheen
    d.arc((4, 4, 15, 13), 195, 280, fill=ice_hi)
    # Worried slanted brows
    d.line((5, 8, 9, 6), fill=ice_ol, width=2)
    d.line((18, 8, 14, 6), fill=ice_ol, width=2)
    # Dark eyes
    d.rectangle((7, 9, 9, 11), fill=ice_ol)
    d.rectangle((14, 9, 16, 11), fill=ice_ol)
    # Wide clenched white chattering teeth grille
    d.rounded_rectangle((5, 13, 18, 19), radius=2, fill=ice_ol)
    d.rounded_rectangle((6, 14, 17, 18), radius=1, fill=wh)
    d.line((6, 16, 17, 16), fill=ice_shade)
    for tx in (9, 12, 15):
        d.line((tx, 14, tx, 18), fill=ice_shade)
    # Hanging icicles on forehead & cheeks (tucked to read as frost drip, not horns)
    for ix, iy, ih in [(3, 11, 6), (20, 10, 7), (7, 2, 4), (16, 2, 3)]:
        d.polygon([(ix - 1, iy), (ix + 1, iy), (ix, iy + ih + 1)], fill=ice_ol)
        d.line((ix, iy, ix, iy + ih - 1), fill=ice_hi)
    save_emote(im, "cold_face")

    # 27. face_with_raised_eyebrow (skeptical Rock face)
    im, d = draw_circle_face(yl, yl_d)
    # Left low flat eyebrow with crisp yellow gap above the eye
    d.line((5, 7, 10, 7), fill=bk, width=1)
    d.line((6, 8, 10, 8), fill=bk, width=1)
    # Right high dramatically arched eyebrow
    d.line((13, 7, 15, 5), fill=bk, width=1)
    d.line((14, 4, 17, 4), fill=bk, width=1)
    d.line((15, 5, 18, 5), fill=bk, width=1)
    d.point((19, 6), fill=bk)
    # Eyes (clearly separated below both eyebrows!)
    d.rectangle((7, 10, 9, 12), fill=bk)
    d.rectangle((14, 9, 16, 11), fill=bk)
    # Flat skeptical mouth slightly smirked on right
    d.rectangle((7, 16, 16, 17), fill=bk)
    im.putpixel((16, 15), bk)
    save_emote(im, "face_with_raised_eyebrow")

    # 28. nerd (thick glasses & buck teeth)
    im, d = draw_circle_face(yl, yl_d)
    lens_bg = (218, 240, 255, 255)
    # Glasses bridge & side arms
    d.line((2, 9, 5, 9), fill=bk, width=2)
    d.line((18, 9, 21, 9), fill=bk, width=2)
    d.rectangle((10, 8, 13, 10), fill=bk)
    # Left & right thick rectangular frames
    d.rectangle((4, 6, 11, 13), fill=bk)
    d.rectangle((12, 6, 19, 13), fill=bk)
    d.rectangle((5, 7, 10, 12), fill=lens_bg)
    d.rectangle((13, 7, 18, 12), fill=lens_bg)
    # Pupils + specular lens glint
    d.rectangle((7, 9, 9, 11), fill=bk)
    d.rectangle((14, 9, 16, 11), fill=bk)
    im.putpixel((6, 8), wh)
    im.putpixel((14, 8), wh)
    # Happy grin with two prominent buck teeth
    d.arc((6, 11, 17, 20), 15, 165, fill=bk, width=2)
    d.rectangle((9, 16, 14, 20), fill=bk)
    d.rectangle((10, 16, 11, 19), fill=wh)
    d.rectangle((12, 16, 13, 19), fill=wh)
    save_emote(im, "nerd")

    # 29. robot (retro boxy steel-blue robot head)
    rb_fill = (96, 156, 212, 255)
    rb_shade = (58, 102, 156, 255)
    rb_hi = (168, 212, 245, 255)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Antenna + glowing red tip
    d.rectangle((11, 3, 12, 6), fill=bk)
    d.ellipse((9, 0, 14, 4), fill=bk)
    d.ellipse((10, 1, 13, 3), fill=rd)
    im.putpixel((11, 1), (255, 180, 170, 255))
    # Side orange/gold ear bolts
    d.rounded_rectangle((1, 10, 5, 17), radius=1, fill=bk)
    d.rectangle((2, 11, 4, 16), fill=or_)
    d.line((2, 11, 4, 11), fill=yl)
    d.rounded_rectangle((18, 10, 22, 17), radius=1, fill=bk)
    d.rectangle((19, 11, 21, 16), fill=or_)
    d.line((19, 11, 21, 11), fill=yl)
    # Beveled boxy head
    d.rounded_rectangle((4, 5, 19, 22), radius=3, fill=bk)
    d.rounded_rectangle((5, 6, 18, 21), radius=2, fill=rb_shade)
    d.rounded_rectangle((5, 6, 18, 19), radius=2, fill=rb_fill)
    d.line((7, 6, 16, 6), fill=rb_hi)
    d.line((5, 8, 5, 16), fill=rb_hi)
    # Eyes (white circular sockets with glowing red pupils)
    d.ellipse((6, 8, 11, 13), fill=bk)
    d.ellipse((7, 9, 10, 12), fill=wh)
    d.rectangle((8, 10, 9, 11), fill=rd)
    d.ellipse((12, 8, 17, 13), fill=bk)
    d.ellipse((13, 9, 16, 12), fill=wh)
    d.rectangle((14, 10, 15, 11), fill=rd)
    # Gridded vent mouth
    d.rectangle((6, 15, 17, 20), fill=bk)
    d.rectangle((7, 16, 16, 19), fill=wh)
    d.line((7, 17, 16, 17), fill=rb_shade)
    for mx in (9, 12, 14):
        d.line((mx, 16, mx, 19), fill=rb_shade)
    save_emote(im, "robot")

    # 30. handshake (bold-outline clasped golden hands with blue & red cuffs)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Outer silhouette for hands & cuffs
    d.polygon(
        [(0, 9), (5, 7), (10, 6), (14, 6), (19, 7), (23, 9),
         (22, 16), (18, 16), (14, 19), (10, 19), (6, 16), (1, 16)],
        fill=bk,
    )
    # Left blue cuff
    d.polygon([(1, 10), (4, 8), (5, 15), (2, 15)], fill=bl)
    d.line((2, 10, 4, 9), fill=(130, 195, 255, 255))
    # Right red cuff
    d.polygon([(22, 10), (19, 8), (18, 15), (21, 15)], fill=rd)
    d.line((19, 9, 21, 10), fill=(255, 130, 120, 255))
    # Clasped golden palms
    d.polygon(
        [(5, 9), (10, 7), (14, 7), (18, 9), (17, 15), (14, 18), (10, 18), (6, 15)],
        fill=yl,
    )
    # Shaded lower right hand
    d.polygon([(9, 11), (17, 9), (17, 15), (14, 18), (10, 18), (7, 15)], fill=yl_d)
    # Upper left overlapping thumb/palm
    d.polygon([(5, 9), (10, 7), (14, 9), (11, 11), (6, 11)], fill=yl)
    d.line((7, 8, 10, 8), fill=(255, 242, 160, 255))
    # Clean diagonal divider under top hand + 3 neat parallel finger ridges
    d.line((10, 10, 13, 8), fill=bk)
    d.line((8, 12, 12, 11), fill=bk)
    d.line((7, 14, 11, 17), fill=bk)
    d.line((10, 13, 14, 17), fill=bk)
    d.line((13, 12, 16, 15), fill=bk)
    # Bright knuckle ridges between dark finger lines
    d.line((9, 14, 11, 16), fill=yl)
    d.line((12, 13, 14, 15), fill=yl)
    d.line((15, 12, 16, 13), fill=yl)
    save_emote(im, "handshake")

    # 31. v (peace sign, matching thumbsup bold-outline style)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Index & middle fingers in V shape (outline)
    d.polygon([(5, 2), (9, 2), (12, 11), (7, 11)], fill=bk)
    d.polygon([(14, 2), (18, 2), (16, 11), (11, 11)], fill=bk)
    # Palm & curled knuckles (outline)
    d.rounded_rectangle((5, 9, 19, 22), radius=4, fill=bk)
    # Index & middle fingers (fill)
    d.polygon([(6, 3), (8, 3), (11, 11), (8, 11)], fill=yl)
    d.polygon([(15, 3), (17, 3), (15, 11), (12, 11)], fill=yl)
    d.line((6, 3, 8, 10), fill=(255, 242, 160, 255))
    d.line((15, 3, 13, 10), fill=(255, 242, 160, 255))
    # Palm fill
    d.rounded_rectangle((6, 10, 18, 21), radius=3, fill=yl)
    d.rectangle((7, 17, 17, 21), fill=yl_d)
    # Curled ring & pinky fingers on right
    d.rounded_rectangle((12, 11, 18, 15), radius=1, fill=yl_d)
    d.line((12, 11, 17, 11), fill=bk)
    d.line((15, 11, 15, 15), fill=bk)
    d.line((12, 15, 17, 15), fill=bk)
    # Tucked thumb crossing center-left
    d.rounded_rectangle((6, 12, 13, 17), radius=2, fill=yl)
    d.line((6, 12, 12, 12), fill=bk)
    d.line((13, 13, 13, 16), fill=bk)
    d.line((7, 17, 12, 17), fill=bk)
    d.line((7, 13, 11, 13), fill=(255, 242, 160, 255))
    save_emote(im, "v")

    # 32. speaking_head (crisp blue profile silhouette + orange/red sound waves)
    sp_base = (56, 122, 206, 255)
    sp_hi = (106, 172, 245, 255)
    sp_d = (28, 62, 122, 255)
    im = new_emote()
    d = ImageDraw.Draw(im)
    head_poly = [
        (2, 10), (2, 6), (5, 3), (10, 3), (13, 6),
        (13, 9), (16, 11), (13, 12), (11, 13),
        (14, 15), (12, 17), (10, 18), (11, 21),
        (3, 21), (3, 17), (4, 14),
    ]
    # Dark outline
    for ox, oy in [(-1, 0), (1, 0), (0, -1), (0, 1)]:
        d.polygon([(x + ox, y + oy) for x, y in head_poly], fill=bk)
    # Main blue silhouette
    d.polygon(head_poly, fill=sp_base)
    # Subtle depth shadow on lower neck & rim highlight on crown/back
    d.rectangle((4, 18, 10, 20), fill=sp_d)
    d.line((3, 6, 5, 4), fill=sp_hi)
    d.line((6, 4, 10, 4), fill=sp_hi)
    d.line((3, 7, 3, 10), fill=sp_hi)
    d.line((13, 9, 15, 11), fill=sp_hi)
    # 3 bold orange/red sound-wave rays bursting right from the open mouth
    rays = [
        ((16, 10), (21, 7), or_),
        ((16, 13), (22, 13), rd),
        ((16, 16), (21, 19), or_),
    ]
    for p0, p1, col in rays:
        d.line((p0[0], p0[1], p1[0], p1[1]), fill=bk, width=3)
        d.line((p0[0], p0[1], p1[0], p1[1]), fill=col, width=1)
        im.putpixel(p1, yl)
    save_emote(im, "speaking_head")

    # 33. smirk (sly angled brows, side-glancing eyes, asymmetric smirk)
    im, d = draw_circle_face(yl, yl_d)
    # Sly angled eyebrows
    d.line((5, 7, 10, 6), fill=bk, width=2)
    d.line((14, 7, 19, 6), fill=bk, width=2)
    # Narrow side-glancing eyes (white sclera + dark pupils shifted right)
    d.rectangle((5, 9, 10, 11), fill=bk)
    d.rectangle((6, 10, 9, 10), fill=wh)
    d.rectangle((8, 9, 9, 11), fill=bk)
    d.rectangle((13, 9, 18, 11), fill=bk)
    d.rectangle((14, 10, 17, 10), fill=wh)
    d.rectangle((16, 9, 17, 11), fill=bk)
    # Asymmetric cocky smirk curving up on right side
    d.arc((6, 11, 17, 18), 10, 135, fill=bk, width=2)
    im.putpixel((17, 13), bk)
    im.putpixel((17, 14), bk)
    save_emote(im, "smirk")

    # 34. pinched_fingers (Italian hand gesture leaning right, matching thumbsup style)
    im = new_emote()
    d = ImageDraw.Draw(im)
    hand_poly = [
        (14, 3), (17, 4), (19, 10), (19, 17),
        (16, 21), (7, 21), (4, 18), (4, 12),
        (8, 7), (12, 3),
    ]
    for ox, oy in [(-1, 0), (1, 0), (0, -1), (0, 1)]:
        d.polygon([(x + ox, y + oy) for x, y in hand_poly], fill=bk)
    d.polygon(hand_poly, fill=yl)
    # Warm shaded bottom/right curve of curled fingers & heel of palm
    d.polygon([(14, 11), (19, 10), (19, 17), (16, 21), (9, 21), (11, 16)], fill=yl_d)
    # Curved highlight along left back-of-hand & thumb slope
    d.line((5, 16, 5, 12), fill=(255, 242, 160, 255))
    d.line((6, 11, 12, 4), fill=(255, 242, 160, 255))
    d.point((14, 4), fill=(255, 242, 160, 255))
    # Distinct inner thumb silhouette curving up on the left to pinch the gathered fingertips
    d.line((13, 4, 10, 9), fill=bk)
    d.line((10, 9, 9, 14), fill=bk)
    d.line((9, 14, 11, 16), fill=bk)
    d.line((11, 16, 13, 14), fill=bk)
    # Small shadow crease under pinched fingertips meeting at top
    d.line((13, 8, 16, 5), fill=yl_d)
    d.line((15, 5, 16, 11), fill=bk)
    d.line((17, 7, 18, 14), fill=yl_d)
    save_emote(im, "pinched_fingers")

    # 35. cat (full-body standing orange tabby cat facing left)
    ct_base = (248, 162, 38, 255)
    ct_sh = (210, 108, 18, 255)
    ct_hi = (255, 220, 130, 255)
    im = new_emote()
    d = ImageDraw.Draw(im)
    # Build silhouette on mask so every edge gets a crisp 1px dark outline
    body = new_emote()
    bd = ImageDraw.Draw(body)
    # Tail curling up on the right
    bd.line((18, 13, 21, 10), fill=ct_base, width=3)
    bd.line((21, 10, 21, 5), fill=ct_base, width=3)
    bd.ellipse((19, 3, 22, 6), fill=ct_base)
    # Four distinct legs (1px gap between back legs for clarity)
    bd.rectangle((6, 15, 8, 21), fill=ct_sh)
    bd.rectangle((10, 15, 11, 21), fill=ct_base)
    bd.rectangle((14, 15, 15, 21), fill=ct_sh)
    bd.rectangle((17, 15, 18, 21), fill=ct_base)
    # Rounded torso
    bd.rounded_rectangle((6, 11, 19, 16), radius=3, fill=ct_base)
    # Head facing left + pointy ears
    bd.polygon([(4, 7), (5, 2), (8, 5)], fill=ct_base)
    bd.polygon([(7, 6), (10, 2), (11, 7)], fill=ct_base)
    bd.ellipse((3, 5, 12, 13), fill=ct_base)
    # Crisp 1px outline around non-transparent body pixels
    bpix = body.load()
    opix = im.load()
    for y in range(24):
        for x in range(24):
            if bpix[x, y][3] == 0:
                if any(
                    0 <= x + ox < 24 and 0 <= y + oy < 24 and bpix[x + ox, y + oy][3] > 0
                    for ox, oy in ((-1, 0), (1, 0), (0, -1), (0, 1))
                ):
                    opix[x, y] = bk
            else:
                opix[x, y] = bpix[x, y]
    # Tabby stripes, chest highlight, ear detail, eyes, and pink nose
    d.line((11, 12, 11, 15), fill=ct_sh)
    d.line((14, 12, 14, 14), fill=ct_sh)
    d.line((17, 12, 17, 15), fill=ct_sh)
    d.line((20, 7, 22, 7), fill=ct_sh)
    d.line((20, 9, 22, 9), fill=ct_sh)
    d.point((6, 4), fill=pk)
    d.point((9, 4), fill=pk)
    # Highlights on head, back, and tail
    d.line((6, 6, 9, 6), fill=ct_hi)
    d.line((12, 11, 16, 11), fill=ct_hi)
    d.point((20, 4), fill=ct_hi)
    # Eyes & cute pink nose
    im.putpixel((5, 8), bk)
    im.putpixel((8, 8), bk)
    im.putpixel((4, 10), pk)
    im.putpixel((5, 10), bk)
    save_emote(im, "cat")

    print(f"Generated {len(list(EMOTES.glob('*.png')))} emotes in {EMOTES}")


def write_wav(path: Path, samples, rate=22050):
    if path.exists():
        print(f"  sound {path.name}: already exists ({path.stat().st_size} bytes), preserving custom file")
        return
    peak = max(1e-6, max(abs(s) for s in samples))
    scale = min(1.0, 0.90 / peak)
    with wave.open(str(path), "wb") as wf:
        wf.setnchannels(1)
        wf.setsampwidth(2)
        wf.setframerate(rate)
        data = b"".join(
            struct.pack("<h", max(-32767, min(32767, int(s * scale * 32767.0))))
            for s in samples
        )
        wf.writeframes(data)
    print(f"  sound {path.name}: {len(samples)/rate:.2f}s, {path.stat().st_size} bytes")


def gen_sounds():
    rate = 22050
    rng = random.Random(1337)

    # 1. tomato.wav — wet thud + squelch
    n = int(rate * 0.34)
    samples = []
    lp1 = 0.0
    lp2 = 0.0
    phase = 0.0
    for i in range(n):
        t = i / rate
        freq = 165.0 * math.exp(-t * 14.0) + 42.0
        phase += 2.0 * math.pi * freq / rate
        thud = math.sin(phase) * math.exp(-t * 16.0) * 0.95
        noise = rng.uniform(-1.0, 1.0)
        lp1 += 0.28 * (noise - lp1)
        lp2 += 0.14 * (lp1 - lp2)
        squelch_env = math.exp(-t * 11.0) * (1.0 - math.exp(-t * 180.0))
        splat = (lp1 - lp2) * 3.0 * squelch_env
        samples.append(thud + splat)
    write_wav(SOUNDS / "tomato.wav", samples, rate)

    # 2. confetti.wav — party popper snap + sparkly chime arpeggio
    n = int(rate * 0.65)
    samples = [0.0] * n
    # Snap
    for i in range(min(n, int(rate * 0.09))):
        t = i / rate
        samples[i] += rng.uniform(-1.0, 1.0) * math.exp(-t * 75.0) * 0.9
        samples[i] += math.sin(2.0 * math.pi * (950 - 7000 * t) * t) * math.exp(-t * 60.0) * 0.6
    # Sparkly arpeggio
    notes = [(0.04, 1046.5), (0.09, 1318.5), (0.14, 1568.0), (0.19, 2093.0)]
    for start, freq in notes:
        si = int(start * rate)
        for i in range(si, n):
            t = (i - si) / rate
            samples[i] += math.sin(2.0 * math.pi * freq * t) * math.exp(-t * 7.5) * 0.35
    # Fizz shimmer
    hp_prev = 0.0
    for i in range(int(0.03 * rate), n):
        t = i / rate
        nz = rng.uniform(-1.0, 1.0)
        hp = nz - hp_prev
        hp_prev = nz
        samples[i] += hp * math.exp(-t * 4.5) * 0.14
    write_wav(SOUNDS / "confetti.wav", samples, rate)

    # 3. fah.wav — dramatic comedic "FAHHHHHHHHH!" formant vocal synth
    n = int(rate * 1.08)
    samples = [0.0] * n
    # Simple 2-pole resonant bandpass filter helper
    def biquad_bp(x_buf, f0, q):
        w0 = 2.0 * math.pi * f0 / rate
        alpha = math.sin(w0) / (2.0 * q)
        b0 = alpha
        b1 = 0.0
        b2 = -alpha
        a0 = 1.0 + alpha
        a1 = -2.0 * math.cos(w0)
        a2 = 1.0 - alpha
        b0 /= a0; b2 /= a0; a1 /= a0; a2 /= a0
        y = [0.0] * len(x_buf)
        x1 = x2 = y1 = y2 = 0.0
        for idx, x0 in enumerate(x_buf):
            yi = b0 * x0 + b2 * x2 - a1 * y1 - a2 * y2
            x2, x1 = x1, x0
            y2, y1 = y1, yi
            y[idx] = yi
        return y

    raw = [0.0] * n
    phase = 0.0
    for i in range(n):
        t = i / rate
        # Slight upward yell onset then dramatic downward droop + vibrato
        vib = 4.5 * math.sin(2.0 * math.pi * 6.2 * t) * min(1.0, t / 0.25)
        f0 = 330.0 * (1.0 + 0.18 * math.exp(-t * 18.0)) - 72.0 * (t ** 1.15) + vib
        f0 = max(160.0, f0)
        phase += f0 / rate
        phase -= math.floor(phase)
        # Band-limited-ish glottal sawtooth + breathy edge
        glottal = (2.0 * phase - 1.0) + 0.35 * math.sin(2.0 * math.pi * phase)
        # 'F' fricative burst 0..75ms
        fric = rng.uniform(-1.0, 1.0) * math.exp(-((t - 0.025) / 0.032) ** 2) * 1.4
        env = min(1.0, max(0.0, (t - 0.035) / 0.03))
        if t > 0.72:
            env *= math.exp(-(t - 0.72) * 9.0)
        raw[i] = glottal * env + fric * (1.0 if t < 0.12 else 0.0)

    # Vowel "AH" formants
    f1 = biquad_bp(raw, 740.0, 6.0)
    f2 = biquad_bp(raw, 1140.0, 8.0)
    f3 = biquad_bp(raw, 2500.0, 10.0)
    for i in range(n):
        t = i / rate
        fric_add = raw[i] * 0.45 if t < 0.085 else 0.0
        samples[i] = 1.6 * f1[i] + 1.2 * f2[i] + 0.5 * f3[i] + fric_add
    # Short room slapback echo for dramatic flair
    delay = int(rate * 0.11)
    for i in range(delay, n):
        samples[i] += 0.28 * samples[i - delay]
    # Gentle soft clip
    samples = [math.tanh(s * 1.45) for s in samples]
    write_wav(SOUNDS / "fah.wav", samples, rate)

    # 4. pop.wav — soft ascending bubble pop for :t_emote:
    n = int(rate * 0.12)
    samples = []
    phase = 0.0
    for i in range(n):
        t = i / rate
        freq = 260.0 + 2600.0 * t
        phase += 2.0 * math.pi * freq / rate
        env = math.sin(math.pi * min(1.0, t / 0.12)) * math.exp(-t * 14.0)
        samples.append(math.sin(phase) * env)
    write_wav(SOUNDS / "pop.wav", samples, rate)


def main():
    make_dirs()
    extract_thought_bubble()
    make_mini_bubble()
    make_tomato_splat()
    make_worm_icon()
    gen_emotes()
    gen_sounds()


if __name__ == "__main__":
    main()
