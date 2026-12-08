"""Copy only the node hierarchy and animations of a GLB into a new, small GLB.

Meshy's animate and rigging outputs embed the full character mesh and textures in every
clip file. The game loads the body once from the rigged GLB and the clips from these
stripped files; Bevy matches clips to bones by their name path (e.g. Armature/Hips/Spine02).

Usage: python -I tools/glb_strip_anims.py <in.glb> <out.glb> [--rename "Old=New" ...]
"""
import json
import struct
import sys
from pathlib import Path

src, dst = Path(sys.argv[1]), Path(sys.argv[2])
renames = dict(arg.split("=", 1) for arg in sys.argv[3:] if "=" in arg)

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

# Keep only accessors referenced by animation samplers.
used = sorted({s[k] for a in doc.get("animations", []) for s in a["samplers"] for k in ("input", "output")})
new_bin = bytearray()
new_views, new_accessors, remap = [], [], {}
for new_index, old_index in enumerate(used):
    acc = dict(doc["accessors"][old_index])
    view = doc["bufferViews"][acc["bufferView"]]
    comps = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[acc["type"]]
    size = {5126: 4, 5123: 2, 5125: 4, 5121: 1, 5122: 2, 5120: 1}[acc["componentType"]] * comps
    stride = view.get("byteStride", size)
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    chunk = b"".join(binary[start + i * stride: start + i * stride + size] for i in range(acc["count"]))
    while len(new_bin) % 4:
        new_bin.append(0)
    new_views.append({"buffer": 0, "byteOffset": len(new_bin), "byteLength": len(chunk)})
    new_bin += chunk
    acc["bufferView"] = len(new_views) - 1
    acc.pop("byteOffset", None)
    new_accessors.append(acc)
    remap[old_index] = new_index

animations = []
for anim in doc.get("animations", []):
    anim = json.loads(json.dumps(anim))
    for sampler in anim["samplers"]:
        sampler["input"], sampler["output"] = remap[sampler["input"]], remap[sampler["output"]]
    anim["name"] = renames.get(anim.get("name"), anim.get("name"))
    animations.append(anim)

nodes = []
for node in doc["nodes"]:
    node = {k: v for k, v in node.items() if k not in ("mesh", "skin")}
    nodes.append(node)

out = {
    "asset": doc["asset"],
    "scene": doc.get("scene", 0),
    "scenes": doc["scenes"],
    "nodes": nodes,
    "animations": animations,
    "accessors": new_accessors,
    "bufferViews": new_views,
    "buffers": [{"byteLength": len(new_bin)}],
}
json_bytes = json.dumps(out, separators=(",", ":")).encode()
json_bytes += b" " * (-len(json_bytes) % 4)
new_bin += b"\x00" * (-len(new_bin) % 4)
total = 12 + 8 + len(json_bytes) + 8 + len(new_bin)
dst.parent.mkdir(parents=True, exist_ok=True)
with dst.open("wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, total))
    f.write(struct.pack("<I4s", len(json_bytes), b"JSON") + json_bytes)
    f.write(struct.pack("<I4s", len(new_bin), b"BIN\x00") + bytes(new_bin))
print(f"{dst}: {len(animations)} animations {[a['name'] for a in animations]}, {total / 1024:.0f} KB")
