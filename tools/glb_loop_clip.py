"""Cut a stretch out of a clip, optionally closed into a seamless loop.

Usage:
  python -I tools/glb_loop_clip.py <in.glb> <out.glb> --from <s> --to <s> [--anim N] [--blend <s>]

A generated motion (Meshy text-to-motion) is not periodic: no two moments of a crawl are
quite the same pose, so repeating any stretch of it pops. With --blend, the last seconds
of the stretch are eased into what came just before its start, so its end is its beginning
and it can go round for ever. --blend must not be longer than --from. Without --blend the
stretch is cut out as it is: one half of a clip, say.

The output holds one animation, resampled at 30 keys a second, starting at time 0. Only
rotations are blended round the loop exactly; translations are blended too, which is right
for a body animated in place (the game pins the hips over the capsule).
"""
import json
import struct
import sys
from pathlib import Path

args = sys.argv[1:]
src, dst = Path(args[0]), Path(args[1])


def option(name, default=None):
    return next((args[i + 1] for i, a in enumerate(args) if a == name), default)


start, end = float(option("--from")), float(option("--to"))
blend = float(option("--blend", "0"))
index = int(option("--anim", "0"))
if not 0 <= blend <= start + 1e-6 or end <= start:
    raise SystemExit("need --from < --to and 0 <= --blend <= --from")

data = src.read_bytes()
offset, doc, binary = 12, None, bytearray()
while offset < len(data):
    n, kind = struct.unpack_from("<I4s", data, offset)
    body = data[offset + 8: offset + 8 + n]
    if kind == b"JSON":
        doc = json.loads(body)
    elif kind == b"BIN\x00":
        binary = bytearray(body)
    offset += 8 + n


def read(accessor):
    a = doc["accessors"][accessor]
    v = doc["bufferViews"][a["bufferView"]]
    comps = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}[a["type"]]
    at = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    stride = v.get("byteStride", comps * 4)
    return [list(struct.unpack_from("<" + "f" * comps, binary, at + k * stride)) for k in range(a["count"])]


def mix(a, b, f, rotation):
    if rotation:
        # The short way round, then back to unit length.
        sign = 1.0 if sum(x * y for x, y in zip(a, b)) >= 0 else -1.0
        q = [x + (sign * y - x) * f for x, y in zip(a, b)]
        length = sum(c * c for c in q) ** 0.5 or 1.0
        return [c / length for c in q]
    return [x + (y - x) * f for x, y in zip(a, b)]


def sample(times, values, t, rotation):
    if t <= times[0]:
        return list(values[0])
    if t >= times[-1]:
        return list(values[-1])
    lo, hi = 0, len(times) - 1
    while hi - lo > 1:
        mid = (lo + hi) // 2
        lo, hi = (mid, hi) if times[mid] <= t else (lo, mid)
    return mix(values[lo], values[hi], (t - times[lo]) / (times[hi] - times[lo]), rotation)


def append(values, kind):
    """Add an accessor of floats to the end of the buffer and return its index."""
    comps = len(values[0])
    binary.extend(b"\x00" * (-len(binary) % 4))
    view = {"buffer": 0, "byteOffset": len(binary), "byteLength": len(values) * comps * 4}
    for value in values:
        binary.extend(struct.pack("<" + "f" * comps, *value))
    doc["bufferViews"].append(view)
    accessor = {"bufferView": len(doc["bufferViews"]) - 1, "componentType": 5126, "count": len(values), "type": kind}
    if kind == "SCALAR":
        accessor["min"], accessor["max"] = [values[0][0]], [values[-1][0]]
    doc["accessors"].append(accessor)
    return len(doc["accessors"]) - 1


length = end - start
keys = max(2, round(length * 30) + 1)
clock = [length * k / (keys - 1) for k in range(keys)]
time_accessor = append([[t] for t in clock], "SCALAR")
anim = doc["animations"][index]
samplers = []
for channel in anim["channels"]:
    old = anim["samplers"][channel["sampler"]]
    times, values = [t[0] for t in read(old["input"])], read(old["output"])
    rotation = channel["target"]["path"] == "rotation"
    out = []
    for t in clock:
        pose = sample(times, values, start + t, rotation)
        if blend > 0 and t > length - blend:
            f = (t - (length - blend)) / blend
            before = sample(times, values, start + t - length, rotation)
            pose = mix(pose, before, f * f * (3.0 - 2.0 * f), rotation)
        out.append(pose)
    samplers.append({
        "input": time_accessor,
        "output": append(out, "VEC4" if rotation else "VEC3"),
        "interpolation": "LINEAR",
    })
    channel["sampler"] = len(samplers) - 1
anim["samplers"] = samplers
doc["animations"] = [anim]
doc["buffers"][0]["byteLength"] = len(binary) + (-len(binary) % 4)

json_bytes = json.dumps(doc, separators=(",", ":")).encode()
json_bytes += b" " * (-len(json_bytes) % 4)
blob = bytes(binary) + b"\x00" * (-len(binary) % 4)
with dst.open("wb") as f:
    f.write(struct.pack("<4sII", b"glTF", 2, 12 + 8 + len(json_bytes) + 8 + len(blob)))
    f.write(struct.pack("<I4s", len(json_bytes), b"JSON") + json_bytes)
    f.write(struct.pack("<I4s", len(blob), b"BIN\x00") + blob)
print(f"{dst.name}: {length:.2f} s from {start:.2f}-{end:.2f} of {anim.get('name')}, {keys} keys"
      + (f", looped over the last {blend:.2f} s" if blend else ""))
