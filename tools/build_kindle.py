import base64
import json
import struct
import zlib
from pathlib import Path

from gen_assets_rom import decode, pack16


ROOT = Path(__file__).resolve().parents[1]
MAP_WIDTH = 16
MAP_ROWS = 1020
BALL_SIZE = 28


def load_bitmap(asset):
    path = ROOT / "BITMAP" / f"{asset}.bmp"
    bitmap = decode(path.read_bytes())
    if bitmap is None:
        raise ValueError(f"Unsupported bitmap: {path}")
    return bitmap


def pack_track(asset):
    width, height, pixels = load_bitmap(asset)
    if width != MAP_WIDTH or height < MAP_ROWS:
        raise ValueError(f"Invalid dimensions for map {asset}: {width}x{height}")
    gap = pack16(0x00FFFFFF)
    checkpoint = pack16(0x000000FF)
    rows = []
    checkpoints = []
    for row in range(MAP_ROWS):
        mask = 0
        for lane in range(width):
            pixel = pixels[row * width + lane]
            if pixel != gap:
                mask |= 1 << lane
            if pixel == checkpoint:
                checkpoints.append([row, lane])
        rows.append(f"{mask:04x}")
    return ["".join(rows), checkpoints]


def png_chunk(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))


def pack_ball():
    width, height, pixels = load_bitmap(310)
    if width < height or height == 0:
        raise ValueError("Invalid ball sprite sheet")
    positions = [(2 * pos + 1) * height // (2 * BALL_SIZE) for pos in range(BALL_SIZE)]
    scanlines = bytearray()
    for y_pos in positions:
        scanlines.append(0)
        for x_pos in positions:
            pixel = pixels[y_pos * width + x_pos]
            red, green, blue = pixel >> 11, (pixel >> 6) & 31, pixel & 31
            gray = (30 * red + 59 * green + 11 * blue) * 255 // 3100
            scanlines.extend((gray, 255 if pixel else 0))
    header = struct.pack(">IIBBBBB", BALL_SIZE, BALL_SIZE, 8, 4, 0, 0, 0)
    png = (b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", header) +
           png_chunk(b"IDAT", zlib.compress(scanlines, 9)) + png_chunk(b"IEND", b""))
    return base64.b64encode(png).decode("ascii")


def main():
    source = ROOT / "kindle"
    tracks = [pack_track(asset) for asset in (309, 333, 334)]
    page = (source / "index.html.in").read_text(encoding="utf-8")
    page = page.replace("@@BALL@@", pack_ball())
    page = page.replace("@@GAME@@", (source / "game.js").read_text(encoding="utf-8").rstrip())
    page = page.replace("@@TRACKS@@", json.dumps(tracks, separators=(",", ":")))
    output = ROOT / "dist" / "kindle" / "index.html"
    output.parent.mkdir(parents=True, exist_ok=True)
    with output.open("w", encoding="utf-8", newline="\n") as stream:
        stream.write(page)
    print(f"{output.relative_to(ROOT).as_posix()} ({output.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
