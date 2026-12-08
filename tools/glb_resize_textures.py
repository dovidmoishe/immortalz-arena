"""Shrink every texture embedded in a GLB to at most --max pixels on a side.

Characters seen at a distance (the friends, the Dominion trooper, PIP) do not need
Meshy's 2K maps; 1K cuts download, decode and GPU memory about four times.
JPEG images stay JPEG (quality 90); PNG images stay PNG, so normal maps keep exact values.

Usage: python -I tools/glb_resize_textures.py <in.glb> <out.glb> [--max 1024]
"""
import io
import json
import struct
import sys
from pathlib import Path

from PIL import Image

args = sys.argv[1:]
limit = int(args[args.index("--max") + 1]) if "--max" in args else 1024
src, dst = Path(args[0]), Path(args[1])
data = src.read_bytes()
offset, doc, binary = 12, None, b""
while offset < len(data):
    chunk_len, chunk_type = struct.unpack_from("<I4s", data, offset)
    body = data[offset + 8: offset + 8 + chunk_len]
    if chunk_type == b"JSON":
        doc = json.loads(body)
    elif chunk_type == b"BIN\x00":
        binary = body
    offset += 8 + chunk_len

replace = {}
for img in doc.get("images", []):
    if "bufferView" not in img:
        continue
    view = doc["bufferViews"][img["bufferView"]]
    start = view.get("byteOffset", 0)
    raw = binary[start:start + view["byteLength"]]
    pic = Image.open(io.BytesIO(raw))
    if max(pic.size) <= limit:
        continue
    scale = limit / max(pic.size)
    small = pic.resize((round(pic.width * scale), round(pic.height * scale)), Image.LANCZOS)
    out = io.BytesIO()
    if img.get("mimeType") == "image/jpeg":
        small.convert("RGB").save(out, format="JPEG", quality=90)
    else:
        small.save(out, format="PNG", optimize=True)
    replace[img["bufferView"]] = out.getvalue()
    print(f"{img.get('name')}: {pic.size[0]}px {len(raw) / 1e6:.2f} MB -> {small.size[0]}px {len(out.getvalue()) / 1e6:.2f} MB")

new_bin = bytearray()
for i, view in enumerate(doc["bufferViews"]):
    start = view.get("byteOffset", 0)
    chunk = replace.get(i, binary[start:start + view["byteLength"]])
    while len(new_bin) % 4:
        new_bin.append(0)
    view["byteOffset"] = len(new_bin)
    view["byteLength"] = len(chunk)
    new_bin += chunk
new_bin += b"\x00" * (-len(new_bin) % 4)
doc["buffers"] = [{"byteLength": len(new_bin)}]
json_bytes = json.dumps(doc, separators=(",", ":")).encode()
json_bytes += b" " * (-len(json_bytes) % 4)
total = 12 + 8 + len(json_bytes) + 8 + len(new_bin)
with dst.open("wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, total))
    f.write(struct.pack("<I4s", len(json_bytes), b"JSON") + json_bytes)
    f.write(struct.pack("<I4s", len(new_bin), b"BIN\x00") + bytes(new_bin))
print(f"{dst}: {total / 1e6:.1f} MB, {len(replace)} image(s) resized")
