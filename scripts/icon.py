"""Render the same four-by-four tile mark used by the desktop window."""
import struct
import sys
import zlib
from pathlib import Path


def chunk(key, data):
    return struct.pack(">I", len(data)) + key + data + struct.pack(">I", zlib.crc32(key + data))


def pixel(x, y):
    if max(0, abs(x-32)-21)**2 + max(0, abs(y-32)-21)**2 > 121:
        return bytes(4)
    i, j = (x - 10) // 12, (y - 10) // 12
    if 0 <= i < 4 and 0 <= j < 4 and (x-10) % 12 < 8 and (y-10) % 12 < 8:
        if [5, 9, 7, 12][j] & (1 << i):
            return bytes([255] * 4)
    return bytes((15, 109, 139, 255))


n = int(sys.argv[1])
grid = [i * 64 // n for i in range(n)]
rows = b"".join(b"\0" + b"".join(pixel(x, y) for x in grid) for y in grid)
header = struct.pack(">IIBBBBB", n, n, 8, 6, 0, 0, 0)
Path(sys.argv[2]).write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) +
                             chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b""))
