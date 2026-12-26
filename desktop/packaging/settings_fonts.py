"""Build the settings faces and icon font from the bundled font and SVG sources.
Offline build tool only. Requires fonttools and skia-pathops. The original
Schibsted OFL and copyright accompany the static instances in Resources/Fonts.
"""
import sys
from pathlib import Path
from xml.etree import ElementTree as ET

import pathops
from fontTools.fontBuilder import FontBuilder
from fontTools.pens.cu2quPen import Cu2QuPen
from fontTools.pens.ttGlyphPen import TTGlyphPen
from fontTools.svgLib import SVGPath
from fontTools.ttLib import TTFont
from fontTools.varLib.instancer import instantiateVariableFont

resources = Path(sys.argv[1])
out = Path(sys.argv[2])
out.mkdir(exist_ok=True)
# CoreText R8 renders the same nominal weights more lightly than the Rust
# renderer. Match apparent stem widths while retaining the original advances.
for weight, optical in [(400, 565), (500, 660), (550, 655), (600, 760)]:
    font = TTFont(resources / "Fonts/SchibstedGrotesk.ttf")
    metrics = instantiateVariableFont(font, {"wght": weight})["hmtx"].metrics
    instantiateVariableFont(font, {"wght": optical}, inplace=True)
    for name, (width, left) in font["hmtx"].metrics.items():
        advance = metrics[name][0]
        if weight == 550 and advance:
            advance = max(0, advance - round(font["head"].unitsPerEm * 0.6 / 26))
        font["hmtx"][name] = (advance, left + round((advance - width) / 2))
    family = f"TrellisUI{weight}"
    for record in font["name"].names:
        names = {1: family, 2: "Regular", 3: family, 4: family,
                 6: family, 16: family, 17: "Regular"}
        if record.nameID in names:
            record.string = names[record.nameID].encode(record.getEncoding())
    font.save(out / (family + ".ttf"))

# Keep the marks used in settings, navigation and product pages. Preserve the 20 pt coordinate grid.
ids = Path(__file__).with_name("marks.txt").read_text().split()
sprite = ET.parse(resources / "TrellisMarks.svg").getroot()
marks = {symbol.attrib["id"]: symbol for symbol in sprite}
if len(marks) != len(sprite) or set(marks) != {"u" + code for code in ids}:
    raise ValueError("TrellisMarks.svg must define each code in marks.txt exactly once")
glyphs = {".notdef": TTGlyphPen(None).glyph()}
metrics = {".notdef": (1000, 0)}
cmap = {}
for code in ids:
    result = pathops.Path()
    for element in marks["u" + code]:
        path = pathops.Path()
        SVGPath.fromstring(b"<svg>" + ET.tostring(element) + b"</svg>").draw(path.getPen())
        path = path.transform(50, 0, 0, -50, 0, 800)
        if element.get("stroke") != "none":
            path.stroke(float(element.get("stroke-width", "1.7")) * 50,
                        pathops.LineCap.ROUND_CAP, pathops.LineJoin.ROUND_JOIN, 4)
        path.convertConicsToQuads(0.5)
        result = pathops.op(result, path, pathops.PathOp.UNION)
    pen = TTGlyphPen(None)
    result.draw(Cu2QuPen(pen, 0.6))
    name = "uni" + code
    glyphs[name] = pen.glyph()
    metrics[name] = (1000, round(result.bounds[0]))
    cmap[int(code, 16)] = name
builder = FontBuilder(1000, isTTF=True)
builder.setupGlyphOrder(list(glyphs))
builder.setupCharacterMap(cmap)
builder.setupGlyf(glyphs)
builder.setupHorizontalMetrics(metrics)
builder.setupHorizontalHeader(ascent=800, descent=-200)
builder.setupNameTable({"familyName": "TrellisMarks", "styleName": "Regular",
                        "fullName": "TrellisMarks", "psName": "TrellisMarks",
                        "copyright": "Trellis Desktop contributors, GPL-3.0-or-later"})
builder.setupOS2(sTypoAscender=800, sTypoDescender=-200, usWinAscent=800, usWinDescent=200)
builder.setupPost()
builder.save(out / "TrellisMarks.ttf")
