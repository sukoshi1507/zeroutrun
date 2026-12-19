#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""One-time conversion of the sky data of Sunset Rush (MIT, gogoag) to binary files.

Reads src/orbit_assets.cpp of the original (generated there by tools/make_sky.cpp) and writes, next to the UI crate:
  assets/orbit_palette.bin  256 colours, RGB565 little endian (512 bytes)
  assets/orbit_atlas.bin    1024x256 indices into the palette, in the original's 16x16 tile order (262144 bytes)
  assets/orbit_corona.bin   115x115 intensities of the sun's corona (13225 bytes)

Usage: convert_orbit_assets.py path/to/orbit_assets.cpp crates/zeroutrun-ui/assets
"""
import re
import struct
import sys

src = open(sys.argv[1], encoding="utf-8").read()
out = sys.argv[2]


def rgb565(c):
    return ((c >> 8) & 0xF800) | ((c >> 5) & 0x07E0) | ((c >> 3) & 31)


# the palette: rgb(0xRRGGBB) entries between "colors[]={" and "};"
pal_text = src[src.index("const Color colors[]={") : src.index("};", src.index("const Color colors[]={"))]
colours = [int(x, 16) for x in re.findall(r"rgb\(0x([0-9a-fA-F]{6})\)", pal_text)]
assert len(colours) == 256, len(colours)


def string_array(name):
    """The bytes of `const char name[]="..." "...";` (adjacent literals with \\xNN escapes)."""
    start = src.index(f"const char {name}[]=")
    end = src.index(";", src.index('"', start) + 1)
    # the end is the first ';' after the last literal: literals contain no ';' (they are \xNN escapes)
    body = src[start:end]
    data = bytearray()
    for lit in re.findall(r'"((?:[^"\\]|\\.)*)"', body):
        i = 0
        while i < len(lit):
            if lit[i] == "\\":
                if lit[i + 1] == "x":
                    j = i + 2
                    while j < len(lit) and j < i + 4 and lit[j] in "0123456789abcdefABCDEF":
                        j += 1
                    data.append(int(lit[i + 2 : j], 16))
                    i = j
                else:
                    esc = {"n": 10, "t": 9, "r": 13, "0": 0, "\\": 92, '"': 34, "'": 39}[lit[i + 1]]
                    data.append(esc)
                    i += 2
            else:
                data.append(ord(lit[i]))
                i += 1
    return bytes(data)


atlas = string_array("atlas")
corona = string_array("corona")
assert len(atlas) == 1024 * 256, len(atlas)
assert len(corona) == 115 * 115, len(corona)
open(f"{out}/orbit_palette.bin", "wb").write(b"".join(struct.pack("<H", rgb565(c)) for c in colours))
open(f"{out}/orbit_atlas.bin", "wb").write(atlas)
open(f"{out}/orbit_corona.bin", "wb").write(corona)
print("palette", len(colours), "atlas", len(atlas), "corona", len(corona))
