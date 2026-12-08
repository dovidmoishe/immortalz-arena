"""Print each clip's length and, per clip, when each hand and foot reaches furthest from the hips.
blender -b --factory-startup --python tools/clip_report.py -- clips.glb"""
import bpy, sys
src = sys.argv[sys.argv.index("--") + 1]
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
arm = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
print("BONES", [b.name for b in arm.data.bones])
fps = bpy.context.scene.render.fps
print("FPS", fps)
ends = ["LeftHand", "RightHand", "LeftFoot", "RightFoot"]
for act in bpy.data.actions:
    arm.animation_data.action = act
    a, b = act.frame_range
    best = {}
    hip0 = None
    for f in range(int(a), int(b) + 1):
        bpy.context.scene.frame_set(f)
        hips = arm.matrix_world @ arm.pose.bones["Hips"].head
        if hip0 is None: hip0 = hips.copy()
        for e in ends:
            if e not in arm.pose.bones: continue
            p = arm.matrix_world @ arm.pose.bones[e].head
            d = (p - hips); d.z = 0
            if d.length > best.get(e, (0, 0))[0]: best[e] = (d.length, (f - a) / fps, tuple(round(x, 2) for x in (p - hips)))
    print("CLIP", act.name, "len %.2fs" % ((b - a) / fps), "hipmove", tuple(round(x, 2) for x in (hips - hip0)), {k: (round(v[0], 2), round(v[1], 2), v[2]) for k, v in best.items()})
