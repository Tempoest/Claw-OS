"""Rebuild the ASCII and Ukrainian glyph tables with Pillow and Ubuntu fonts.

Usage: python tools/fonts.py /path/to/ttfs
The generated subsets are covered by assets/UFL.txt. No host fonts are
needed to build or run the kernel.
"""
from pathlib import Path
import sys
from PIL import ImageFont

out = Path(__file__).resolve().parents[1] / "assets"
for name, face, size in [
    ("small", "Ubuntu-M", 14),
    ("ui", "Ubuntu-M", 16),
    ("heading", "Ubuntu-M", 23),
    ("mono", "UbuntuMono-R", 18),
]:
    font = ImageFont.truetype(str(Path(sys.argv[1]) / (face + ".ttf")), size)
    table = bytearray()
    charset = "".join(map(chr, range(32, 127))) + "АБВГҐДЕЄЖЗИІЇЙКЛМНОПРСТУФХЦЧШЩЬЮЯабвгґдеєжзиіїйклмнопрстуфхцчшщьюя"
    for c in charset:
        mask, (x, y) = font.getmask2(c, mode="L", anchor="ls")
        table.extend((round(font.getlength(c)), x & 255, y & 255, *mask.size))
        table.extend(bytes(mask))
    (out / (name + ".bin")).write_bytes(table)
