"""Rasterize the Cardinal crow's-foot mark to PNG/ICO and a social cover image.

Geometry is in 64-unit space, identical to assets/logo/*.svg.
Usage: python generate.py <out_dir> <geist_semibold_ttf>

Every PNG and the .ico in this folder come from this script; the SVGs are
hand-written and must match SEGMENTS/BAR below.
"""
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

OUT = Path(sys.argv[1])
FONT = sys.argv[2]
SS = 8

BG = (22, 24, 28, 255)
LIGHT = (231, 233, 237, 255)
ACCENT = (196, 30, 58, 255)
ACCENT_D = (255, 92, 114, 255)
INK = (23, 26, 33, 255)

SEGMENTS = [((6, 32), (34, 32)), ((34, 32), (58, 12)), ((34, 32), (58, 32)), ((34, 32), (58, 52))]
BAR = ((20, 22), (20, 42))


def stroke(draw, a, b, width, color, tf):
    pa, pb = tf(a), tf(b)
    draw.line([pa, pb], fill=color, width=round(width))
    r = width / 2
    for p in (pa, pb):
        draw.ellipse([p[0] - r, p[1] - r, p[0] + r, p[1] + r], fill=color)


def draw_mark(draw, tf, width, color, with_bar=True, bar_color=None):
    for a, b in SEGMENTS:
        stroke(draw, a, b, width, color, tf)
    if with_bar:
        stroke(draw, *BAR, width, bar_color or color, tf)


def icon_params(size):
    table = {24: (7, 0.78, 9, True), 32: (8, 0.75, 8, True)}
    return table.get(size, (10.88, 0.66, 6, True))


def icon16():
    """16 px, hinted to the pixel grid: a 2 px stem on rows 7-8, prongs from
    the junction, and the one-bar as a crisp 2 px accent column (4-5, rows
    4-11). The accent colour, not a gap, separates the bar from the stem."""
    k = SS
    img = Image.new("RGBA", (16 * k, 16 * k), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, 16 * k - 1, 16 * k - 1], radius=3.5 * k, fill=BG)
    d.rectangle([2 * k, 7 * k, 8 * k, 9 * k - 1], fill=LIGHT)
    for end in [(13.5, 3.0), (13.5, 8.0), (13.5, 13.0)]:
        stroke(d, (8, 8), end, 1.6 * k, LIGHT, lambda p: (p[0] * k, p[1] * k))
    d.rectangle([4 * k, 4 * k, 6 * k - 1, 12 * k - 1], fill=ACCENT_D)
    return img.resize((16, 16), Image.LANCZOS)


def icon(size):
    if size == 16:
        return icon16()
    big = size * SS
    k = big / 64
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([0, 0, big - 1, big - 1], radius=14 * k, fill=BG)
    off, sc, sw, bar = icon_params(size)
    tf = lambda p: ((off + p[0] * sc) * k, (off + p[1] * sc) * k)
    draw_mark(d, tf, sw * sc * k, LIGHT, bar, ACCENT_D)
    return img.resize((size, size), Image.LANCZOS)


def mark(size, color, bar=None):
    big = size * SS
    k = big / 64
    img = Image.new("RGBA", (big, big), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    draw_mark(d, lambda p: (p[0] * k, p[1] * k), 5 * k, color, True, bar)
    return img.resize((size, size), Image.LANCZOS)


def cover(w, h, bg, fg, bar):
    big_w, big_h = w * 2, h * 2
    img = Image.new("RGBA", (big_w, big_h), bg)
    d = ImageDraw.Draw(img)
    font = ImageFont.truetype(FONT, 230)
    text = "cardinal"
    tb = d.textbbox((0, 0), text, font=font)
    tw, th = tb[2] - tb[0], tb[3] - tb[1]
    probe = Image.new("L", (400, 400), 0)
    ImageDraw.Draw(probe).text((100, 50), "l", font=font, fill=255)
    row = [probe.getpixel((x, 200)) for x in range(400)]
    stem = sum(v / 255 for v in row)
    k = th / 40
    m = 64 * k
    gap = 3.2 * stem
    total = 58 * k - 6 * k + gap + tw
    x0 = (big_w - total) / 2 - 6 * k
    my = big_h / 2 - 32 * k
    draw_mark(d, lambda p: (x0 + p[0] * k, my + p[1] * k), stem, fg, True, bar)
    m = 58 * k
    tx = x0 + m + stem / 2 + gap - tb[0]
    ty = big_h / 2 - th / 2 - tb[1]
    d.text((tx, ty), text, font=font, fill=fg)
    return img.resize((w, h), Image.LANCZOS)


OUT.mkdir(parents=True, exist_ok=True)
sizes = [16, 24, 32, 48, 64, 128, 256, 512]
icons = {s: icon(s) for s in sizes}
for s, im in icons.items():
    im.save(OUT / f"cardinal-icon-{s}.png")
icons[256].save(OUT / "cardinal.ico", sizes=[(s, s) for s in [16, 24, 32, 48, 64, 128, 256]],
                append_images=[icons[s] for s in [16, 24, 32, 48, 64, 128]])
mark(512, INK, ACCENT).save(OUT / "cardinal-mark-512.png")
mark(512, INK).save(OUT / "cardinal-mark-mono-512.png")
mark(512, LIGHT).save(OUT / "cardinal-mark-mono-dark-512.png")
mark(512, LIGHT, ACCENT_D).save(OUT / "cardinal-mark-dark-512.png")
cover(1200, 627, BG, LIGHT, ACCENT_D).save(OUT / "cardinal-cover-dark-1200x627.png")
cover(1200, 627, (255, 255, 255, 255), INK, ACCENT).save(OUT / "cardinal-cover-light-1200x627.png")
print("ok")
