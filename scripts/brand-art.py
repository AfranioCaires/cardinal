"""Draws the README banners and the social share image from the brand mark and the Geist font.

Usage: python scripts/brand-art.py
Writes assets/readme/banner-dark.svg, banner-light.svg and share.svg. GitHub shows a README image without loading
fonts, so every word is turned into outlines here. share.svg is rasterized to PNG by scripts/brand-art.sh.
"""
from pathlib import Path

from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

ROOT = Path(__file__).resolve().parent.parent
FONTS = ROOT / "crates/cardinal/assets/fonts"
OUT = ROOT / "assets/readme"

# The tokens of the approved book: graphite neutrals and cardinal red.
THEMES = {
    "dark": dict(bg="#0A0A0A", panel="#111111", line="#2A2A2A", dot="#262626", ink="#EDEDED", muted="#8F8F8F",
                 accent="#FF5C72", node="#161616"),
    "light": dict(bg="#FFFFFF", panel="#FAFAFA", line="#E2E2E2", dot="#E6E6E6", ink="#171717", muted="#6B6B6B",
                  accent="#C41E3A", node="#FFFFFF"),
}

# The mark as the title bar draws it: 64-unit grid, round-capped strokes 5 units wide.
SEGMENTS = [((6, 32), (34, 32)), ((34, 32), (58, 12)), ((34, 32), (58, 32)), ((34, 32), (58, 52))]
BAR = ((20, 22), (20, 42))


def text_path(font_file, text, x, baseline, size, tracking=0.0):
    """Returns an SVG path of `text` in outlines and the advance width it took."""
    font = TTFont(FONTS / font_file)
    glyphs = font.getGlyphSet()
    cmap = font.getBestCmap()
    scale = size / font["head"].unitsPerEm
    pen = SVGPathPen(glyphs)
    cursor = 0.0
    for char in text:
        name = cmap[ord(char)]
        glyphs[name].draw(TransformPen(pen, (scale, 0, 0, -scale, x + cursor, baseline)))
        cursor += glyphs[name].width * scale + tracking * size
    return pen.getCommands(), cursor - tracking * size


def mark(x, y, unit, ink, accent):
    """The crow's foot, its 64-unit grid placed at (x, y) with `unit` pixels per unit."""
    at = lambda p: (x + p[0] * unit, y + p[1] * unit)
    lines = "".join(f"M{at(a)[0]:.1f} {at(a)[1]:.1f}L{at(b)[0]:.1f} {at(b)[1]:.1f}" for a, b in SEGMENTS)
    (bx1, by1), (bx2, by2) = at(BAR[0]), at(BAR[1])
    common = f'fill="none" stroke-width="{5 * unit:.1f}" stroke-linecap="round" stroke-linejoin="round"'
    return (f'<path d="{lines}" stroke="{ink}" {common}/>'
            f'<path d="M{bx1:.1f} {by1:.1f}L{bx2:.1f} {by2:.1f}" stroke="{accent}" {common}/>')


def box(x, y, w, h, label, t, selected=False, shape="rect"):
    """A diagram shape with a centred label, as the canvas draws a flowchart or architecture node."""
    if shape == "store":
        body = (f'<path d="M{x} {y + 8}V{y + h - 8}A{w / 2} 8 0 0 0 {x + w} {y + h - 8}V{y + 8}" fill="{t["node"]}" '
                f'stroke="{t["line"]}" stroke-width="1.5"/>'
                f'<ellipse cx="{x + w / 2}" cy="{y + 8}" rx="{w / 2}" ry="8" fill="{t["node"]}" stroke="{t["line"]}" '
                f'stroke-width="1.5"/>')
    else:
        body = (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="8" fill="{t["node"]}" stroke="{t["line"]}" '
                f'stroke-width="1.5"/>')
    _, width = text_path("Geist-SemiBold.ttf", label, 0, 0, 14)
    drop = 4 if shape == "store" else 0
    label_d, _ = text_path("Geist-SemiBold.ttf", label, x + (w - width) / 2, y + h / 2 + 5 + drop, 14)
    parts = [body, f'<path d="{label_d}" fill="{t["ink"]}"/>']
    if selected:
        parts.append(f'<rect x="{x - 4}" y="{y - 4}" width="{w + 8}" height="{h + 8}" rx="11" fill="none" '
                     f'stroke="{t["accent"]}" stroke-width="1.5"/>')
        for hx, hy in ((x - 4, y - 4), (x + w + 4, y - 4), (x - 4, y + h + 4), (x + w + 4, y + h + 4)):
            parts.append(f'<rect x="{hx - 4}" y="{hy - 4}" width="8" height="8" rx="2" fill="{t["bg"]}" '
                         f'stroke="{t["accent"]}" stroke-width="1.5"/>')
    return "".join(parts)


def arrow(points, t):
    """A connector through `points`, with an arrowhead at the last one."""
    d = "M" + "L".join(f"{x} {y}" for x, y in points)
    (px, py), (ex, ey) = points[-2], points[-1]
    dx, dy = (ex > px) - (ex < px), (ey > py) - (ey < py)
    head = (f"M{ex} {ey}L{ex - 8 * dx - 4 * dy} {ey - 8 * dy - 4 * dx}"
            f"L{ex - 8 * dx + 4 * dy} {ey - 8 * dy + 4 * dx}Z")
    return (f'<path d="{d}" stroke="{t["muted"]}" stroke-width="1.5" fill="none" stroke-linejoin="round"/>'
            f'<path d="{head}" fill="{t["muted"]}"/>')


def diagram(ox, oy, t):
    """A small architecture flow: a request through a gateway to two services and their store; the gateway is selected."""
    return "".join([
        box(ox, oy + 72, 120, 52, "Web app", t),
        box(ox + 190, oy + 72, 140, 52, "API gateway", t, selected=True),
        box(ox + 410, oy + 10, 130, 52, "Orders", t),
        box(ox + 410, oy + 134, 130, 52, "Billing", t),
        box(ox + 600, oy + 62, 90, 72, "Postgres", t, shape="store"),
        arrow([(ox + 120, oy + 98), (ox + 186, oy + 98)], t),
        arrow([(ox + 334, oy + 98), (ox + 370, oy + 98), (ox + 370, oy + 36), (ox + 410, oy + 36)], t),
        arrow([(ox + 370, oy + 98), (ox + 370, oy + 160), (ox + 410, oy + 160)], t),
        arrow([(ox + 540, oy + 36), (ox + 570, oy + 36), (ox + 570, oy + 84), (ox + 600, oy + 84)], t),
        arrow([(ox + 540, oy + 160), (ox + 570, oy + 160), (ox + 570, oy + 112), (ox + 600, oy + 112)], t),
    ])


def dots(w, h, t, fade_from):
    """The canvas dot grid, fading out toward the left so the words sit on a clean ground."""
    return (f'<defs><pattern id="grid" width="24" height="24" patternUnits="userSpaceOnUse">'
            f'<circle cx="1.5" cy="1.5" r="1.2" fill="{t["dot"]}"/></pattern>'
            f'<linearGradient id="fade" x1="0" x2="1"><stop offset="{fade_from}" stop-color="#fff" stop-opacity="0"/>'
            f'<stop offset="1" stop-color="#fff"/></linearGradient>'
            f'<mask id="m"><rect width="{w}" height="{h}" fill="url(#fade)"/></mask></defs>'
            f'<rect width="{w}" height="{h}" fill="url(#grid)" mask="url(#m)"/>')


def lockup(x, baseline, size, t):
    """The mark followed by the lowercase wordmark, with the mark's height matched to the letters' x-height span."""
    unit = size * 1.05 / 45
    m = mark(x, baseline - size * 0.86, unit, t["ink"], t["accent"])
    word, width = text_path("Geist-SemiBold.ttf", "cardinal", x + 64 * unit + size * 0.18, baseline, size, -0.03)
    return m + f'<path d="{word}" fill="{t["ink"]}"/>', 64 * unit + size * 0.18 + width


def banner(theme):
    t = THEMES[theme]
    w, h = 1280, 360
    logo, _ = lockup(72, 160, 64, t)
    tag1, _ = text_path("Geist-Regular.ttf", "Diagrams and documents in one native app,", 74, 222, 22)
    tag2, _ = text_path("Geist-Regular.ttf", "on the desktop and in the browser.", 74, 254, 22)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" role="img" '
            f'aria-label="Cardinal: diagrams and documents in one native app, on the desktop and in the browser">'
            f'<rect width="{w}" height="{h}" rx="16" fill="{t["bg"]}"/>'
            f'{dots(w, h, t, 0.35)}{diagram(548, 82, t)}{logo}'
            f'<path d="{tag1}" fill="{t["muted"]}"/><path d="{tag2}" fill="{t["muted"]}"/></svg>\n')


def share():
    t = THEMES["dark"]
    w, h = 1200, 630
    logo, _ = lockup(80, 230, 88, t)
    lines = ["Diagrams and documents in one", "native app, on the desktop", "and in the browser."]
    tags = "".join(f'<path d="{text_path("Geist-Regular.ttf", line, 84, 318 + i * 42, 32)[0]}" fill="{t["muted"]}"/>'
                   for i, line in enumerate(lines))
    kinds, _ = text_path("FragmentMono-Regular.ttf", "FLOWCHARTS · ARCHITECTURE · UML · BPMN · WHITEBOARDS · DOCUMENTS", 84, 540, 17)
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w} {h}" width="{w}" height="{h}">'
            f'<rect width="{w}" height="{h}" fill="{t["bg"]}"/>{dots(w, h, t, 0.45)}'
            f'<g transform="translate(600 250) scale(0.82)">{diagram(0, 0, t)}</g>'
            f'{logo}{tags}<path d="{kinds}" fill="{t["muted"]}"/></svg>\n')


OUT.mkdir(parents=True, exist_ok=True)
for theme in THEMES:
    (OUT / f"banner-{theme}.svg").write_text(banner(theme), encoding="utf-8", newline="\n")
(OUT / "share.svg").write_text(share(), encoding="utf-8", newline="\n")
print("written to", OUT)
