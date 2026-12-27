#!/usr/bin/env python3
"""The icon of Ruztpi Al-Qur'an: a green book with an eight-pointed star, drawn in code."""
import pathlib, struct, zlib

OUT = pathlib.Path(__file__).parent
CLEAR, LINE, COVER, LIGHT, PAGE, GOLD = (0, 0, 0, 0), (20, 40, 22, 255), (41, 105, 49, 255), (92, 150, 92, 255), (255, 250, 230, 255), (232, 192, 64, 255)

def draw(n):
    u = n / 16
    def at(px, py):
        x, y = (px + .5) / u, (py + .5) / u
        if not (2 <= x < 14 and 1 <= y < 15):
            return CLEAR
        if x < 2 + 1 or x >= 14 - 1 or y < 1 + 1 or y >= 15 - 1:
            return LINE
        dx, dy = abs(x - 8.5), abs(y - 6.5)
        if max(dx, dy) <= 2.3 or dx + dy <= 3.3:
            return COVER if max(dx, dy) <= .7 else GOLD
        if y >= 11:
            return PAGE if y < 13 else COVER
        return LIGHT if x < 4.2 else COVER
    return [[at(x, y) for x in range(n)] for y in range(n)]

def png(path, rows):
    n = len(rows)
    raw = b"".join(b"\0" + bytes(c for p in row for c in p) for row in rows)
    chunk = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0))
                     + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))

for size in (16, 32, 48):
    rows = draw(size)
    png(OUT / f"ruztpi-quran-{size}.png", rows)
    if size < 48:
        (OUT / f"icon-{size}.argb").write_bytes(
            b"".join(struct.pack("<I", a << 24 | r << 16 | g << 8 | b) for row in rows for r, g, b, a in row))
