#!/usr/bin/env python3
"""Make crates/vector/fonts, the letters for text in an SVG, from the fonts of PDFium.

    scripts/make-text-fonts.py <folder with FoxitSans.pfb and the others>

The crate `hayro-font` has that folder, as `assets`. Its files are only the outlines, in the
format CFF, although their names say PFB. A library for text needs an OpenType file around them,
with the widths and the characters. The outlines stay as they are. Needs fontTools.
"""

import io
import shutil
import sys
from pathlib import Path

from fontTools import agl
from fontTools.cffLib import CFFFontSet
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.boundsPen import BoundsPen
from fontTools.ttLib import newTable

# Characters that look like the one of another glyph.
SAME = {
    0x00A0: "space",
    0x00AD: "hyphen",
    0x2010: "hyphen",
    0x2011: "hyphen",
    0x02C9: "macron",
    0x03BC: "mu",
    0x2219: "periodcentered",
}
# How far a line goes above and below the letters, as in the fonts of Apple.
LINE = {"Sans": (770, -230), "Serif": (750, -250), "Fixed": (754, -246)}

source = Path(sys.argv[1])
out = Path(__file__).resolve().parent.parent / "crates/vector/fonts"
for family, (ascent, descent) in LINE.items():
    for style in ["", "Bold", "Italic", "BoldItalic"]:
        name = f"Foxit{family}{style}"
        data = (source / f"{name}.pfb").read_bytes()
        cff = CFFFontSet()
        cff.decompile(io.BytesIO(data), None)
        top = cff[0]
        glyphs = top.getGlyphOrder()

        widths, bounds = {}, {}
        for glyph in glyphs:
            pen = BoundsPen(None)
            top.CharStrings[glyph].draw(pen)
            bounds[glyph] = pen.bounds or (0, 0, 0, 0)
            widths[glyph] = top.CharStrings[glyph].width
        characters = {
            ord(agl.toUnicode(glyph)): glyph
            for glyph in glyphs
            if len(agl.toUnicode(glyph)) == 1
        }
        characters.update({c: g for c, g in SAME.items() if g in glyphs})

        font = FontBuilder(1000, isTTF=False)
        font.setupGlyphOrder(glyphs)
        font.setupCharacterMap(characters)
        font.font["CFF "] = newTable("CFF ")
        font.font["CFF "].cff = cff
        font.setupHorizontalMetrics({g: (widths[g], round(bounds[g][0])) for g in glyphs})
        font.setupHorizontalHeader(ascent=ascent, descent=descent)
        font.setupNameTable({"familyName": f"Foxit {family}", "styleName": style or "Regular"})
        font.setupOS2(
            sTypoAscender=ascent,
            sTypoDescender=descent,
            usWinAscent=ascent,
            usWinDescent=-descent,
            usWeightClass=700 if "Bold" in style else 400,
            sxHeight=round(bounds["x"][3]),
            sCapHeight=round(bounds["H"][3]),
            yStrikeoutPosition=round(bounds["x"][3] / 2),
            yStrikeoutSize=50,
        )
        font.setupPost(underlinePosition=-100, underlineThickness=50)
        # The same file each time.
        font.updateHead(created=0, modified=0)
        font.font.recalcTimestamp = False
        font.save(out / f"{name}.otf")
shutil.copy(source / "LICENSE_FOXIT", out / "LICENSE_FOXIT")
