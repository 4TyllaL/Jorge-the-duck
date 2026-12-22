"""Gera assets/jorge.ico. Pixel art só com ampliação inteira.

16 e 48 px usam a carinha (16x16); 32, 64, 128 e 256 px usam o pato inteiro,
lido de IDLE_FRAME em src/sprite.rs.
"""
import pathlib
import re
import struct
import zlib

ROOT = pathlib.Path(__file__).resolve().parent.parent
PALETTE = {
    "O": (59, 35, 20), "H": (255, 244, 172), "Y": (255, 212, 59), "S": (232, 168, 30),
    "D": (194, 126, 18), "T": (255, 190, 102), "B": (255, 140, 36), "b": (212, 91, 18),
    "P": (255, 178, 154), "E": (36, 23, 18), "W": (255, 255, 255),
}
HEAD = [
    ".....OOOOOO.....",
    "...OOHHHHYYOO...",
    "..OHHHHYYYYYYO..",
    ".OHHYYYYYYYYYYO.",
    ".OYYYYYYYYYYYYO.",
    "OYYWEYYYYYYWEYYO",
    "OYYEEYYYYYYEEYYO",
    "OYYEEOOOOOOEEYYO",
    "OYYYOTTTTTTOYYYO",
    "OPPOBBBBBBBBOPPO",
    "OYYObbbbbbbbOYYO",
    "OSYYOOOOOOOOYYSO",
    ".OSYYYYYYYYYYSO.",
    "..OSSYYYYYYSSO..",
    "...OODDDDDDOO...",
    ".....OOOOOO.....",
]


def full_duck():
    source = (ROOT / "src" / "sprite.rs").read_text(encoding="utf-8")
    block = source.split("pub const IDLE_FRAME")[1].split("];")[0]
    rows = re.findall(r'"([.A-Za-z]{36})"', block)
    assert len(rows) == 32
    # Recorte 32x32 centrado no pato; a sombra (G) fica de fora do ícone.
    return [r[2:34].replace("G", ".") for r in rows[1:]] + ["." * 32]


def rgba(art, scale):
    out = []
    for row in art:
        line = []
        for ch in row:
            px = (*PALETTE[ch], 255) if ch in PALETTE else (0, 0, 0, 0)
            line += [px] * scale
        out += [line] * scale
    return out


def png(pixels):
    size = len(pixels)
    raw = b"".join(b"\0" + bytes(c for px in row for c in px) for row in pixels)

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    head = struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b"")


def dib(pixels):
    size = len(pixels)
    head = struct.pack("<IiiHHIIiiII", 40, size, size * 2, 1, 32, 0, 0, 0, 0, 0, 0)
    color = b"".join(bytes((b, g, r, a)) for row in reversed(pixels) for r, g, b, a in row)
    mask = bytes(((size + 31) // 32) * 4 * size)
    return head + color + mask


def main():
    duck = full_duck()
    assert all(len(r) == 16 for r in HEAD) and len(HEAD) == 16
    images = [(HEAD, 1), (duck, 1), (HEAD, 3), (duck, 2), (duck, 4), (duck, 8)]
    blobs = []
    for art, scale in images:
        pixels = rgba(art, scale)
        blobs.append((len(pixels), png(pixels) if len(pixels) >= 128 else dib(pixels)))
    offset = 6 + 16 * len(blobs)
    entries = b""
    for size, data in blobs:
        entries += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(data), offset)
        offset += len(data)
    out = ROOT / "assets" / "jorge.ico"
    out.parent.mkdir(exist_ok=True)
    out.write_bytes(struct.pack("<HHH", 0, 1, len(blobs)) + entries + b"".join(d for _, d in blobs))
    print(out, out.stat().st_size, "bytes")


if __name__ == "__main__":
    main()
