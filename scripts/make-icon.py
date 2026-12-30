#!/usr/bin/env python3
"""Draws assets/icon.svg, icon.png and icon.ico.

The letters are outlined from Source Sans 3 Bold (SIL Open Font License) into
plain paths, so the SVG needs no font. Needs fonttools and playwright with
Chromium. Run:  python3 scripts/make-icon.py [path to SourceSans3[wght].ttf]
"""
import base64
import struct
import sys
from pathlib import Path

from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont
from playwright.sync_api import sync_playwright

FONT = "/usr/share/fonts/truetype/google-fonts/ofl/sourcesans3/SourceSans3[wght].ttf"
ASSETS = Path(__file__).resolve().parent.parent / "assets"
CAP_PX, TRACKING = 112, -10  # capital height in the 256 box; tightening between letters
TEXT = "Pg"
TILE = ("#d94a00", "#8f2a00")  # gradient, top left to bottom right
INK = "#ffb55e"


def letters(font_path, text=TEXT, cap_px=CAP_PX):
    f = TTFont(font_path)
    if "fvar" in f:  # a variable font: pick the bold master
        f = instantiateVariableFont(f, {"wght": 700}, inplace=False)
    glyphs, cmap = f.getGlyphSet(), f.getBestCmap()
    k = cap_px / f["OS/2"].sCapHeight
    x, placed = 0, []
    for ch in text:
        name = cmap[ord(ch)]
        placed.append((name, x))
        x += glyphs[name].width + TRACKING / k
    bounds = BoundsPen(glyphs)
    for name, ox in placed:
        glyphs[name].draw(TransformPen(bounds, (1, 0, 0, 1, ox, 0)))
    x0, y0, x1, y1 = bounds.bounds
    tx, ty = 128 - (x0 + x1) / 2 * k, 128 + (y0 + y1) / 2 * k  # ink centred
    pen = SVGPathPen(glyphs, ntos=lambda v: ("%.2f" % v).rstrip("0").rstrip("."))
    for name, ox in placed:
        glyphs[name].draw(TransformPen(pen, (k, 0, 0, -k, tx + ox * k, ty)))
    return pen.getCommands()


def svg(path_data, tile=TILE, ink=INK):
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" width="256" height="256" viewBox="0 0 256 256">\n'
        '  <defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1">'
        f'<stop offset="0" stop-color="{tile[0]}"/><stop offset="1" stop-color="{tile[1]}"/>'
        "</linearGradient></defs>\n"
        '  <rect x="8" y="8" width="240" height="240" rx="56" fill="url(#g)"/>\n'
        f'  <path d="{path_data}" fill="{ink}"/>\n</svg>\n'
    )


def ico(images):  # images: {size: png bytes}; PNG-compressed entries
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    body = b""
    for size, data in sorted(images.items()):
        out += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
        body += data
    return out + body


def main():
    font = sys.argv[1] if len(sys.argv) > 1 else FONT
    source = svg(letters(font))
    (ASSETS / "icon.svg").write_text(source)
    sizes = (16, 24, 32, 48, 64, 128, 256)
    encoded = base64.b64encode(source.encode()).decode()
    shots = {}
    with sync_playwright() as p:
        browser = p.chromium.launch()
        for s in sizes:  # each size drawn from the SVG, not shrunk from one picture
            page = browser.new_page(viewport={"width": s, "height": s})
            page.set_content(
                f'<body style="margin:0;background:transparent"><img width="{s}" height="{s}" '
                f'src="data:image/svg+xml;base64,{encoded}"></body>'
            )
            shots[s] = page.screenshot(omit_background=True)
        browser.close()
    (ASSETS / "icon.png").write_bytes(shots[256])
    (ASSETS / "icon.ico").write_bytes(ico(shots))


if __name__ == "__main__":
    main()
