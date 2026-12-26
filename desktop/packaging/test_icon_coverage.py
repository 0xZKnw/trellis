"""Check the exact icon font copied into the macOS bundle, offline."""
import hashlib
import re
import struct
import unittest
from pathlib import Path


# Original faces built with fonttools 4.69.1 and skia-pathops 0.9.2 from
# bc0dff5b. Check mappings, outlines and advances, ignoring font timestamps.
GLYPH_DIGESTS = {
    "TrellisMarks.ttf": "f099e259e945c414d8f3be09f0b3e3ed3dd1facd6943a055926913f512494610",
    "TrellisUI400.ttf": "287af12d58158b70304ea61ddfed6712593209277a2234af3007f0b7c2ff8957",
    "TrellisUI500.ttf": "876e7d6ebba934f822197f0672450a45651602829898cb4a23eb43082eeb2dd9",
    "TrellisUI550.ttf": "92cd3e30f0c4d99c9cc0b8e5a5d37a614cb8f97d1cd53e61d198ac3fe80b3c94",
    "TrellisUI600.ttf": "8cc1ed4361e6cb1d1516d1adf4328d18f166d3fa6ba2eda0c6c145056db9970b",
}


def check_font_geometry(fonts):
    for name, expected in GLYPH_DIGESTS.items():
        font = (fonts / name).read_bytes()
        tables = {}
        for i in range(struct.unpack_from(">H", font, 4)[0]):
            tag, _, start, size = struct.unpack_from(">4sIII", font, 12 + i * 16)
            tables[tag] = font[start : start + size]
        geometry = b"".join(tables[tag] for tag in (b"cmap", b"loca", b"glyf", b"hhea", b"hmtx"))
        if hashlib.sha256(geometry).hexdigest() != expected:
            raise ValueError(f"{name}: glyph mappings, outlines or metrics changed")


def unicode_ranges(font):
    # TrellisMarks uses OpenType cmap format 12 for its supplementary icons.
    for i in range(struct.unpack_from(">H", font, 4)[0]):
        tag, _, offset, _ = struct.unpack_from(">4sIII", font, 12 + i * 16)
        if tag != b"cmap":
            continue
        count = struct.unpack_from(">H", font, offset + 2)[0]
        for j in range(count):
            sub = offset + struct.unpack_from(">I", font, offset + 8 + j * 8)[0]
            if struct.unpack_from(">H", font, sub)[0] != 12:
                continue
            groups = struct.unpack_from(">I", font, sub + 12)[0]
            for k in range(groups):
                first, last, glyph = struct.unpack_from(">III", font, sub + 16 + k * 12)
                yield first + (glyph == 0), last


class IconCoverage(unittest.TestCase):
    def test_marks_used_in_navigation_and_settings(self):
        here = Path(__file__).parent
        source = (here.parent / "app/shell/settings.blood").read_text(encoding="utf-8")
        marks = source.split("fn stg_mark(", 1)[1].split("\n}", 1)[0]
        points = {int(code, 16) for code in re.findall(r"\\u\{([0-9A-Fa-f]+)\}", marks)}
        self.assertTrue(points)
        codes = (here / "marks.txt").read_text().split()
        planned = {int(code, 16) for code in codes}
        self.assertEqual(len(planned), len(codes), "Duplicate icon")
        self.assertEqual(points - planned, set(), "Add missing marks to marks.txt")


def check_code_font(path):
    source = (Path(__file__).parent.parent / "app/chat/code_marks.blood").read_text(encoding="utf-8")
    points = {int(code, 16) for code in re.findall(r"\\u\{([0-9A-Fa-f]+)\}", source)}
    if not points:
        raise ValueError("No language icons found in code_marks.blood")
    ranges = list(unicode_ranges(path.read_bytes()))
    missing = [hex(c) for c in sorted(points) if not any(a <= c <= b for a, b in ranges)]
    if missing:
        raise ValueError(f"{path.name}: missing language icons {missing}")
    return len(points)


if __name__ == "__main__":
    import sys

    fonts = Path(sys.argv[1])
    check_font_geometry(fonts)
    ranges = list(unicode_ranges((fonts / "TrellisMarks.ttf").read_bytes()))
    for code in Path(__file__).with_name("marks.txt").read_text().split():
        if not any(a <= int(code, 16) <= b for a, b in ranges):
            raise ValueError(f"TrellisMarks.ttf: missing glyph U+{code}")
    print(f"Language icon coverage: {check_code_font(fonts / 'OpenMonoNerd-Regular.ttf')} glyphs")
