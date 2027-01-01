# Every material of the file on a ball of its own, as small pictures with a list of their names.
import bpy, sys, os, math, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *

try:
    found = [m for m in bpy.data.materials if not m.is_grease_pencil]
    if not found:
        raise ValueError("That file has no materials.")
    found = found[:96]
    os.makedirs(OUT, exist_ok=True)
    scene = bpy.data.scenes.new("bowerbird balls")
    mesh = bpy.data.meshes.new("bowerbird ball")
    import bmesh
    b = bmesh.new()
    bmesh.ops.create_uvsphere(b, u_segments=96, v_segments=48, radius=1.0, calc_uvs=True)
    for f in b.faces:
        f.smooth = True
    b.to_mesh(mesh)
    b.free()
    ball = bpy.data.objects.new("bowerbird ball", mesh)
    scene.collection.objects.link(ball)
    camera = bpy.data.cameras.new("bowerbird camera")
    camera.type = "ORTHO"
    camera.ortho_scale = 2.2
    eye = bpy.data.objects.new("bowerbird camera", camera)
    eye.location = (0, -6, 0)
    eye.rotation_euler = (math.radians(90), 0, 0)
    scene.collection.objects.link(eye)
    scene.camera = eye
    light(scene, 3.5)
    engine(scene)
    r = scene.render
    r.resolution_x = r.resolution_y = 320
    r.resolution_percentage = 100
    r.film_transparent = True
    r.image_settings.file_format = "PNG"
    r.image_settings.color_mode = "RGBA"
    mesh.materials.append(found[0])
    say("total", len(found))
    listed = []
    for i, m in enumerate(found):
        mesh.materials[0] = m
        r.filepath = os.path.join(OUT, f"{i:03}.png")
        bpy.ops.render.render(write_still=True, scene=scene.name)
        listed.append({"name": m.name, "picture": f"{i:03}.png"})
        say("frame", i + 1)
    with open(os.path.join(OUT, "list.json"), "w", encoding="utf-8") as f:
        json.dump(listed, f)
except Exception as e:
    say("error", str(e).splitlines()[0][:200])
