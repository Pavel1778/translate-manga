#!/usr/bin/env python3
"""Generate a synthetic chapter for page_ops_bench (82 pages 800x1200 = 78.7 MP).

    python3 scripts/gen_bench_chapter.py /tmp/mem-bench/Глава_78MP
"""
import os
import struct
import sys
import zlib

WIDTH, HEIGHT = 800, 1200
PAGES = 82


def chunk(kind: bytes, data: bytes) -> bytes:
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    )


def page_png(number: int) -> bytes:
    background = (
        30 + (number * 7) % 200,
        30 + (number * 13) % 200,
        30 + (number * 17) % 200,
    )
    rows = []
    for y in range(HEIGHT):
        row = bytearray()
        for x in range(WIDTH):
            if (x // 40 + y // 30 + number) % 11 == 0:
                color = (240, 240, 240)
            elif (x // 25 + number) % 7 == 0 and (y // 25) % 5 == 0:
                color = (15, 15, 15)
            else:
                color = background
            row.extend(color)
        rows.append(b"\x00" + bytes(row))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(b"".join(rows), 1))
        + chunk(b"IEND", b"")
    )


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: gen_bench_chapter.py <output-dir>", file=sys.stderr)
        return 2
    root = sys.argv[1]
    os.makedirs(root, exist_ok=True)
    for number in range(1, PAGES + 1):
        with open(os.path.join(root, f"{number:03}.png"), "wb") as handle:
            handle.write(page_png(number))
    print(f"{PAGES} pages, {WIDTH}x{HEIGHT * PAGES} strip in {root}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
