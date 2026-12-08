"""Summarise a GLB: nodes, skins, meshes, materials, images and animations.

Usage: python -I tools/glb_info.py <file.glb> [--nodes]
Root-bone travel per clip is reported so walk/run root motion can be spotted.
"""
import json
import struct
import sys
from pathlib import Path


def load(path):
    data = Path(path).read_bytes()
    magic, version, length = struct.unpack_from("<4sII", data, 0)
    assert magic == b"glTF", "not a GLB"
    offset, doc, binary = 12, None, b""
    while offset < length:
        chunk_len, chunk_type = struct.unpack_from("<I4s", data, offset)
        body = data[offset + 8: offset + 8 + chunk_len]
        if chunk_type == b"JSON":
            doc = json.loads(body)
        elif chunk_type == b"BIN\x00":
            binary = body
        offset += 8 + chunk_len
    return doc, binary


def accessor(doc, binary, index):
    acc = doc["accessors"][index]
    view = doc["bufferViews"][acc["bufferView"]]
    comps = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[acc["type"]]
    fmt = {5126: "f", 5123: "H", 5125: "I", 5121: "B"}[acc["componentType"]]
    size = struct.calcsize(fmt)
    stride = view.get("byteStride", size * comps)
    start = view.get("byteOffset", 0) + acc.get("byteOffset", 0)
    return [struct.unpack_from(f"<{comps}{fmt}", binary, start + i * stride) for i in range(acc["count"])]


def main():
    path = sys.argv[1]
    doc, binary = load(path)
    nodes = doc.get("nodes", [])
    print(f"{path}: {len(nodes)} nodes, {len(doc.get('meshes', []))} meshes, "
          f"{len(doc.get('skins', []))} skins, {len(doc.get('animations', []))} animations, "
          f"{len(doc.get('materials', []))} materials, {len(doc.get('images', []))} images")
    for scene in doc.get("scenes", []):
        print("scene roots:", [nodes[i].get("name") for i in scene.get("nodes", [])])
    parent = {c: i for i, n in enumerate(nodes) for c in n.get("children", [])}

    def path_of(i):
        names = []
        while i is not None:
            names.append(nodes[i].get("name", f"#{i}"))
            i = parent.get(i)
        return "/".join(reversed(names))

    for skin in doc.get("skins", []):
        joints = skin["joints"]
        print(f"skin: {len(joints)} joints, first: {path_of(joints[0])}")
        if "--nodes" in sys.argv:
            print("joints:", [nodes[j].get("name") for j in joints])
    for m in doc.get("materials", []):
        pbr = m.get("pbrMetallicRoughness", {})
        print(f"material {m.get('name')}: baseColorTex={'baseColorTexture' in pbr} mrTex={'metallicRoughnessTexture' in pbr} "
              f"normal={'normalTexture' in m} emissiveTex={'emissiveTexture' in m} emissiveFactor={m.get('emissiveFactor')} "
              f"ext={list(m.get('extensions', {}).keys())}")
    for img in doc.get("images", []):
        print(f"image {img.get('name')}: {img.get('mimeType')}")
    for mesh in doc.get("meshes", []):
        for prim in mesh["primitives"]:
            pos = doc["accessors"][prim["attributes"]["POSITION"]]
            print(f"mesh {mesh.get('name')}: verts={pos['count']} attrs={sorted(prim['attributes'])} "
                  f"min={[round(v, 3) for v in pos.get('min', [])]} max={[round(v, 3) for v in pos.get('max', [])]}")
    for anim in doc.get("animations", []):
        times = [doc["accessors"][s["input"]].get("max", [0])[0] for s in anim["samplers"]]
        line = f"animation {anim.get('name')}: {len(anim['channels'])} channels, {max(times):.2f}s"
        for ch in anim["channels"]:
            target = ch["target"]
            if target.get("path") == "translation" and nodes[target["node"]].get("name", "").lower() in ("hips", "mixamorig:hips", "root", "pelvis"):
                keys = accessor(doc, binary, anim["samplers"][ch["sampler"]]["output"])
                span = [round(max(k[a] for k in keys) - min(k[a] for k in keys), 3) for a in range(3)]
                line += f" | {nodes[target['node']].get('name')} translation span xyz={span}"
        print(line)


main()
