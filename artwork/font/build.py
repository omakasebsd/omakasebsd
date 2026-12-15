#!/usr/bin/env python3
"""Build omakasebsd.ttf, OmakaseBSD's icon font, and its text versions.

The glyphs are drawn on a pixel grid in the SVG files in src/: each <rect>
is a run of filled pixels, 10 units a pixel. This script takes the union
of the pixels of each source and writes it as one outline per glyph, so a
glyph has no seams between its pixels at any size.

    U+E900  fugu       src/fugu.svg, the mark (15 x 15 pixels)
    U+E901  wordmark   src/wordmark.svg, OMAKASEBSD (88 x 9)
    U+E902  lockup     the fugu with the wordmark beside it (107 x 15)
    U+E903  fugu.large src/fugu-large.svg, more detail for large sizes

The fugu is a drop-in for the Omarchy mark at U+E900 of omarchy.ttf: the
same 1024-unit square em, the glyph filling it. The family name is
"omakasebsd".

It also writes the marks as text for terminals to ../ascii/: fugu.txt,
fugu-large.txt, lockup.txt and logo.txt (the fugu above the wordmark) in
Unicode half blocks, a terminal cell for two pixels, and about.txt, the
large fugu at two full blocks a pixel. And lockup.svg here: the lockup as
one path, a pixel one unit.

The port wayland/omarchy installs copies, which this script writes to its
files/: omakasebsd.ttf, omakasebsd-icon.txt (about.txt; Omarchy's icon.txt,
the About window's logo) and omakasebsd-logo.txt (logo.txt; Omarchy's
logo.txt, shown above commands run in a terminal and by the screensaver).

Run it from the repository's top directory, with fonttools in a virtual
environment, for example:

    uv run --with fonttools==4.69.1 python3 artwork/font/build.py

With --specimen FILE (needs Pillow: --with pillow) it also renders the
glyphs at 16, 24, 64 and 432 pixels into FILE. The output is the same
for the same sources: no time stamps from the clock.
"""

import os
import re
import shutil
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.ttGlyphPen import TTGlyphPen

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, "src")
UPM = 1024
# 2026-12-15 00:00 UTC, in seconds since 1904: the head table's dates.
STAMP = 3880137600
VERSION = "1.0"
LICENSE = (
    "Copyright (c) 2026 OmakaseBSD contributors\n\n"
    "Permission to use, copy, modify, and distribute this software for any "
    "purpose with or without fee is hereby granted, provided that the above "
    "copyright notice and this permission notice appear in all copies.\n\n"
    'THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES '
    "WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF "
    "MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR "
    "ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES "
    "WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN "
    "ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF "
    "OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE."
)


def read_pixels(name):
    """The filled pixels of src/NAME.svg as a set of (x, y), y downwards,
    and the grid's width and height in pixels."""
    text = open(os.path.join(SRC, name + ".svg")).read()
    vb = re.search(r'viewBox="0 0 (\d+) (\d+)"', text)
    width, height = int(vb.group(1)) // 10, int(vb.group(2)) // 10
    cells = set()
    for x, y, w, h in re.findall(
        r'<rect x="(\d+)" y="(\d+)" width="(\d+)" height="(\d+)"', text
    ):
        x, y, w, h = (int(v) for v in (x, y, w, h))
        if x % 10 or y % 10 or w % 10 or h % 10:
            sys.exit("%s.svg: rect not on the 10-unit grid" % name)
        for cx in range(x // 10, (x + w) // 10):
            for cy in range(y // 10, (y + h) // 10):
                cells.add((cx, cy))
    return cells, width, height


def outline(cells):
    """The boundary of a set of pixels as closed loops of grid points,
    clockwise on the screen (y downwards), holes the other way round."""
    edges = {}
    for x, y in cells:
        for a, b in (((x, y), (x + 1, y)), ((x + 1, y), (x + 1, y + 1)),
                     ((x + 1, y + 1), (x, y + 1)), ((x, y + 1), (x, y))):
            if (b, a) in edges:
                del edges[(b, a)]
            else:
                edges[(a, b)] = True
    out = {}
    for a, b in edges:
        out.setdefault(a, []).append(b)
    loops = []
    while out:
        start = min(out)
        loop = [start]
        prev, cur = None, start
        while True:
            nexts = out[cur]
            if len(nexts) == 1:
                nxt = nexts[0]
            else:
                # Two pixels that touch only at a corner: turn right, so
                # that each stays a loop of its own.
                dx, dy = cur[0] - prev[0], cur[1] - prev[1]
                right = (cur[0] - dy, cur[1] + dx)
                nxt = right if right in nexts else nexts[0]
            nexts.remove(nxt)
            if not nexts:
                del out[cur]
            prev, cur = cur, nxt
            if cur == start:
                break
            loop.append(cur)
        # Drop the points in the middle of straight lines.
        n = len(loop)
        corners = []
        for i in range(n):
            p, c, q = loop[i - 1], loop[i], loop[(i + 1) % n]
            if (c[0] - p[0]) * (q[1] - c[1]) != (c[1] - p[1]) * (q[0] - c[0]):
                corners.append(c)
        loops.append(corners)
    return loops


def place(parts, cell, x0, y0, grid_height):
    """A TrueType glyph of pixel sets placed on one grid: parts are
    (cells, dx, dy) with dx, dy the offset in pixels; the grid's pixel
    (0, 0) is at the top left, its bottom edge at font units (x0, y0)."""
    pen = TTGlyphPen(None)
    for cells, dx, dy in parts:
        moved = {(x + dx, y + dy) for x, y in cells}
        for loop in outline(moved):
            # y up in the font: the screen's clockwise loops turn round, so
            # reverse them to keep outer contours clockwise.
            pts = [(x0 + x * cell, y0 + (grid_height - y) * cell)
                   for x, y in reversed(loop)]
            pen.moveTo(pts[0])
            for p in pts[1:]:
                pen.lineTo(p)
            pen.closePath()
    return pen.glyph()


def svg_path(cells):
    """The outline of a set of pixels as SVG path data, a pixel one unit."""
    d = []
    for loop in outline(cells):
        d.append("M%d %d" % loop[0])
        prev = loop[0]
        for x, y in loop[1:]:
            d.append("H%d" % x if y == prev[1] else "V%d" % y)
            prev = (x, y)
        d.append("Z")
    return "".join(d)


def fullblocks(cells, width, height):
    """Two full blocks a pixel, a terminal row a pixel row."""
    return "\n".join(
        "".join("██" if (x, y) in cells else "  " for x in range(width)).rstrip()
        for y in range(height)) + "\n"


def halfblocks(cells, width, height):
    # From the row above the first: the wordmark, which starts on an odd
    # row, then fills whole cells.
    rows = []
    for y in range(-1, height, 2):
        line = ""
        for x in range(width):
            top, bottom = (x, y) in cells, (x, y + 1) in cells
            line += "█" if top and bottom else "▀" if top else "▄" if bottom else " "
        rows.append(line.rstrip())
    return "\n".join(rows) + "\n"


def main():
    fugu, fw, fh = read_pixels("fugu")
    large, lw, lh = read_pixels("fugu-large")
    word, ww, wh = read_pixels("wordmark")
    # The lockup: the wordmark four pixels right of the fugu, on the
    # height of its body.
    gap = 4
    word_dy = (fh - wh) // 2
    lockup_w = fw + gap + ww

    glyphs, advances = {}, {}
    pen = TTGlyphPen(None)
    glyphs[".notdef"] = pen.glyph()
    advances[".notdef"] = UPM // 2
    glyphs["space"] = TTGlyphPen(None).glyph()
    advances["space"] = UPM // 4

    cell = 64  # 15 pixels: 960 units, centred in the em
    glyphs["fugu"] = place([(fugu, 0, 0)], cell, (UPM - fw * cell) // 2,
                           (UPM - fh * cell) // 2, fh)
    advances["fugu"] = UPM
    glyphs["wordmark"] = place([(word, 0, 0)], cell, cell // 2,
                               (UPM - wh * cell) // 2, wh)
    advances["wordmark"] = ww * cell + cell
    glyphs["lockup"] = place([(fugu, 0, 0), (word, fw + gap, word_dy)], cell,
                             cell // 2, (UPM - fh * cell) // 2, fh)
    advances["lockup"] = lockup_w * cell + cell
    lcell = 40  # 24 x 25 pixels: 960 x 1000 units
    glyphs["fugu.large"] = place([(large, 0, 0)], lcell, (UPM - lw * lcell) // 2,
                                 (UPM - lh * lcell) // 2, lh)
    advances["fugu.large"] = UPM

    order = [".notdef", "space", "fugu", "wordmark", "lockup", "fugu.large"]
    fb = FontBuilder(UPM, isTTF=True)
    fb.setupGlyphOrder(order)
    fb.setupCharacterMap({0x20: "space", 0xE900: "fugu", 0xE901: "wordmark",
                          0xE902: "lockup", 0xE903: "fugu.large"})
    fb.setupGlyf(glyphs)
    metrics = {}
    for name in order:
        g = glyphs[name]
        g.recalcBounds(fb.font["glyf"])
        metrics[name] = (advances[name], getattr(g, "xMin", 0))
    fb.setupHorizontalMetrics(metrics)
    fb.setupHorizontalHeader(ascent=UPM, descent=0)
    fb.setupNameTable({
        "copyright": "Copyright (c) 2026 OmakaseBSD contributors",
        "familyName": "omakasebsd",
        "styleName": "Regular",
        "uniqueFontIdentifier": "omakasebsd " + VERSION,
        "fullName": "omakasebsd",
        "version": "Version " + VERSION,
        "psName": "omakasebsd",
        "description": "OmakaseBSD's marks: the fugu, the wordmark and the two "
                       "together, in the Private Use Area from U+E900.",
        "vendorURL": "https://omakasebsd.org/",
        "licenseDescription": LICENSE,
        "licenseInfoURL": "https://opensource.org/license/isc-license-txt",
    })
    fb.setupOS2(sTypoAscender=UPM, sTypoDescender=0, sTypoLineGap=0,
                usWinAscent=UPM, usWinDescent=0, fsType=0,
                achVendID="OMKS")
    fb.setupPost()
    fb.setupHead(unitsPerEm=UPM, created=STAMP, modified=STAMP,
                 fontRevision=float(VERSION))
    fb.font.recalcTimestamp = False
    ttf = os.path.join(HERE, "omakasebsd.ttf")
    fb.save(ttf)

    ascii_dir = os.path.join(os.path.dirname(HERE), "ascii")
    os.makedirs(ascii_dir, exist_ok=True)
    lock = set(fugu) | {(x + fw + gap, y + word_dy) for x, y in word}
    # The fugu above the wordmark, two pixel rows between them (so that the
    # letters fill whole cells of the half blocks): narrower than
    # the lockup, for terminals.
    fx = (ww - fw) // 2
    stack = {(x + fx, y) for x, y in fugu} | {(x, y + fh + 2) for x, y in word}
    texts = {
        "fugu.txt": halfblocks(fugu, fw, fh),
        "fugu-large.txt": halfblocks(large, lw, lh),
        "lockup.txt": halfblocks(lock, lockup_w, fh),
        "logo.txt": halfblocks(stack, ww, fh + 2 + wh),
        "about.txt": fullblocks(large, lw, lh),
    }
    for name, text in texts.items():
        with open(os.path.join(ascii_dir, name), "w") as f:
            f.write(text)
    # The lockup as one path, for drawing it elsewhere (the startup cover's
    # Logo.qml carries this path).
    with open(os.path.join(HERE, "lockup.svg"), "w") as f:
        f.write('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 %d %d">\n'
                '<path d="%s"/>\n</svg>\n' % (lockup_w, fh, svg_path(lock)))
    # The copies the wayland/omarchy port installs.
    port = os.path.join(os.path.dirname(os.path.dirname(HERE)),
                        "ports", "wayland", "omarchy", "files")
    if os.path.isdir(port):
        shutil.copyfile(ttf, os.path.join(port, "omakasebsd.ttf"))
        for name, dest in (("about.txt", "omakasebsd-icon.txt"),
                           ("logo.txt", "omakasebsd-logo.txt")):
            shutil.copyfile(os.path.join(ascii_dir, name),
                            os.path.join(port, dest))
    print(ttf)

    if len(sys.argv) == 3 and sys.argv[1] == "--specimen":
        specimen(ttf, sys.argv[2])


def specimen(ttf, path):
    from PIL import Image, ImageDraw, ImageFont
    rows = []
    for size in (16, 24, 64):
        font = ImageFont.truetype(ttf, size)
        rows.append((size, font, "      "))
    big = ImageFont.truetype(ttf, 432)
    width = 2600
    height = sum(s * 2 + 20 for s, _, _ in rows) + 432 + 80
    img = Image.new("RGB", (width, height), "#1a1b26")
    d = ImageDraw.Draw(img)
    label = ImageFont.load_default()
    y = 20
    for size, font, text in rows:
        d.text((10, y), "%d px" % size, fill="#888888", font=label)
        d.text((80, y), text, fill="#7aa2f7", font=font)
        y += size * 2 + 20
    d.text((10, y), "432 px", fill="#888888", font=label)
    d.text((80, y), " ", fill="#7aa2f7", font=big)
    img.save(path)
    print(path)


if __name__ == "__main__":
    main()
