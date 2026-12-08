"""Quick look at a GLB: blender -b --factory-startup --python tools/render_glb.py -- in.glb out.png [elev_deg] [size]"""
import bpy, sys, math, mathutils
argv = sys.argv[sys.argv.index("--") + 1:]
src, out = argv[0], argv[1]
elev = float(argv[2]) if len(argv) > 2 else 25
size = int(argv[3]) if len(argv) > 3 else 640
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.import_scene.gltf(filepath=src)
pts = [o.matrix_world @ mathutils.Vector(c) for o in bpy.data.objects if o.type == 'MESH' for c in o.bound_box]
lo = mathutils.Vector((min(p.x for p in pts), min(p.y for p in pts), min(p.z for p in pts)))
hi = mathutils.Vector((max(p.x for p in pts), max(p.y for p in pts), max(p.z for p in pts)))
c = (lo + hi) / 2
r = (hi - lo).length / 2
print("BOUNDS", tuple(lo), tuple(hi))
cam = bpy.data.objects.new("cam", bpy.data.cameras.new("cam"))
bpy.context.scene.collection.objects.link(cam)
e = math.radians(elev)
cam.location = c + mathutils.Vector((r * 1.2, -r * 2.2 * math.cos(e), r * 2.2 * math.sin(e) + r * 0.2))
cam.rotation_euler = (c - cam.location).to_track_quat('-Z', 'Y').to_euler()
bpy.context.scene.camera = cam
sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", 'SUN'))
sun.data.energy = 4
sun.rotation_euler = (0.8, 0.2, 0.6)
bpy.context.scene.collection.objects.link(sun)
s = bpy.context.scene
s.render.engine = 'BLENDER_WORKBENCH'
s.display.shading.light = 'STUDIO'
s.display.shading.color_type = 'TEXTURE'
s.render.resolution_x = size
s.render.resolution_y = size
s.render.filepath = out
bpy.ops.render.render(write_still=True)
