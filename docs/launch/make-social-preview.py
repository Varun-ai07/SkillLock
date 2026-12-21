#!/usr/bin/env python3
"""Generate the 1280x640 GitHub social preview PNG in the vault brand.

Mirrors docs/assets/banner.svg (green-black ink, brass, smoked jade,
bone type, vermilion only for REFUSED) at GitHub's recommended social
preview size. Rendered with Pillow at 2x and downsampled for clean edges.
Fonts: Liberation Serif / Liberation Mono (metric-compatible with the
Georgia/monospace stacks named in the SVG), falling back to DejaVu.
"""
import math
import os
import sys

from PIL import Image, ImageDraw, ImageFont

S = 2  # supersample factor
W, H = 1280 * S, 640 * S

INK = (11, 20, 17)        # #0b1411
BRASS = (176, 141, 79)    # #b08d4f
BRASS_DARK = (92, 74, 42) # #5c4a2a
BRASS_LT = (201, 168, 106)
JADE = (23, 53, 43)       # #17352b
JADE_LT = (29, 68, 54)    # #1d4436
JADE_EDGE = (46, 107, 87) # #2e6b57
BONE = (236, 228, 208)    # #ece4d0
BONE_DIM = (207, 224, 214)
MUTED = (143, 163, 152)
FAINT = (95, 114, 104)
VERMILION = (195, 61, 33) # #c33d21
FRAME2 = (44, 58, 52)

SERIF = ["/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
         "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"]
MONO = ["/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]


def font(paths, size):
    for p in paths:
        if os.path.exists(p):
            return ImageFont.truetype(p, size * S)
    return ImageFont.load_default()


def tracked(draw, xy, text, fnt, fill, tracking=0, anchor_left=True):
    """Draw letter-spaced text; returns total width (supersampled px)."""
    x, y = xy
    widths = [draw.textlength(ch, font=fnt) for ch in text]
    total = sum(widths) + tracking * S * max(0, len(text) - 1)
    if not anchor_left:
        x -= total
    for ch, w in zip(text, widths):
        draw.text((x, y), ch, font=fnt, fill=fill)
        x += w + tracking * S
    return total


def main(out):
    img = Image.new("RGB", (W, H), INK)
    d = ImageDraw.Draw(img)

    # double hairline frame
    d.rectangle([18*S, 18*S, W-18*S, H-18*S], outline=BRASS, width=1*S)
    d.rectangle([24*S, 24*S, W-24*S, H-24*S], outline=FRAME2, width=1*S)

    # ---- seal (left) ----
    cx, cy = 300*S, 320*S
    for r, col, wdt in [(190, BRASS, 3), (168, BRASS_DARK, 2), (126, BRASS, 2)]:
        d.ellipse([cx-r*S, cy-r*S, cx+r*S, cy+r*S], outline=col, width=wdt*S)
    for k in range(8):  # dial ticks
        a = math.radians(45 * k)
        x1, y1 = cx + 190*S*math.sin(a), cy - 190*S*math.cos(a)
        x2, y2 = cx + 168*S*math.sin(a), cy - 168*S*math.cos(a)
        d.line([x1, y1, x2, y2], fill=BRASS, width=3*S)
    f_num = font(SERIF, 21)
    for label, dx, dy in [("XII", 0, -146), ("VI", 0, 128), ("IX", -148, -11), ("III", 148, -11)]:
        tw = d.textlength(label, font=f_num)
        d.text((cx + dx*S - tw/2, cy + dy*S), label, font=f_num, fill=BRASS_LT)
    # jade cabochon + padlock
    d.ellipse([cx-74*S, cy-74*S, cx+74*S, cy+74*S], fill=JADE, outline=JADE_EDGE, width=2*S)
    d.ellipse([cx-48*S, cy-48*S, cx+48*S, cy+48*S], fill=JADE_LT)
    d.arc([cx-23*S, cy-30*S, cx+23*S, cy+16*S], start=180, end=360, fill=BONE, width=4*S)
    d.rectangle([cx-31*S, cy-2*S, cx+31*S, cy+42*S], outline=BONE, width=4*S)
    d.ellipse([cx-6*S, cy+14*S, cx+6*S, cy+26*S], fill=BONE)

    # ---- wordmark block (right) ----
    x0 = 580
    tracked(d, (x0*S, 150*S), "A SIGNED LOCKFILE FOR AI AGENT SKILLS",
            font(MONO, 19), MUTED, tracking=5)
    tracked(d, ((x0-4)*S, 205*S), "SKILLLOCK", font(SERIF, 108), BONE, tracking=8)
    d.line([x0*S, 352*S, 1180*S, 352*S], fill=BRASS, width=1*S)
    d.text((x0*S, 382*S), "Your agent trusts its skills.", font=font(SERIF, 34), fill=BONE_DIM)
    d.text((x0*S, 428*S), "Make them prove they haven't changed.",
           font=font(SERIF, 34), fill=BONE_DIM)
    tracked(d, (x0*S, 512*S), "PIN \u00b7 HASH \u00b7 PERMISSIONS \u00b7 BLOCK \u00b7 REVOKE",
            font(MONO, 20), BRASS_LT, tracking=4)

    # ---- REFUSED stamp, rotated ----
    stamp = Image.new("RGBA", (300*S, 90*S), (0, 0, 0, 0))
    sd = ImageDraw.Draw(stamp)
    sd.rectangle([4*S, 4*S, 296*S, 86*S], outline=VERMILION + (255,), width=3*S)
    f_stamp = font(MONO, 34)
    tw = sum(sd.textlength(c, font=f_stamp) for c in "REFUSED") + 8*S*6
    tracked(sd, ((300*S - tw)/2, 24*S), "REFUSED", f_stamp,
            VERMILION + (255,), tracking=8)
    stamp = stamp.rotate(8, expand=True, resample=Image.BICUBIC)
    img.paste(stamp, (925*S, 40*S), stamp)
    d = ImageDraw.Draw(img)

    tracked(d, (1180*S, 578*S), "FIG. 01 \u2014 THE SEAL", font(MONO, 15),
            FAINT, tracking=2, anchor_left=False)

    img = img.resize((1280, 640), Image.LANCZOS)
    img.save(out, "PNG", optimize=True)
    print(f"wrote {out}: {img.size[0]}x{img.size[1]}, {os.path.getsize(out)} bytes")


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "social-preview.png")
