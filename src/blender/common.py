# What the scripts share. Bowerbird writes them beside each other and runs one with: blender -b [file.blend] -P script.py -- out model
import bpy, sys, os, math, mathutils

args = sys.argv[sys.argv.index("--") + 1:]
OUT, MODEL = args[0], args[1] if len(args) > 1 else ""

def say(*words):
    print("BB", *words, flush=True)

def bring_in():
    """A model that isn't a .blend goes into an empty scene."""
    if not MODEL:
        return
    bpy.ops.wm.read_factory_settings(use_empty=True)
    end = os.path.splitext(MODEL)[1].lower()
    if end in (".glb", ".gltf"):
        bpy.ops.import_scene.gltf(filepath=MODEL)
    elif end == ".obj":
        bpy.ops.wm.obj_import(filepath=MODEL)
    elif end == ".stl":
        bpy.ops.wm.stl_import(filepath=MODEL)
    elif end == ".fbx":
        bpy.ops.import_scene.fbx(filepath=MODEL)
    else:
        raise ValueError("That kind of file can't be opened.")

def bounds(scene):
    """The middle of everything that's shown, and how far the furthest corner is from it."""
    corners = []
    for o in scene.objects:
        if o.type in {"MESH", "CURVE", "SURFACE", "META", "FONT"} and not o.hide_render:
            corners += [o.matrix_world @ mathutils.Vector(c) for c in o.bound_box]
    if not corners:
        raise ValueError("There's nothing to see in it.")
    low = mathutils.Vector([min(c[i] for c in corners) for i in range(3)])
    high = mathutils.Vector([max(c[i] for c in corners) for i in range(3)])
    middle = (low + high) / 2
    return middle, max((c - middle).length for c in corners) or 1.0

def engine(scene):
    for name in ("BLENDER_EEVEE_NEXT", "BLENDER_EEVEE"):
        try:
            scene.render.engine = name
            return
        except TypeError:
            pass

def light(scene, strength=3.0):
    """A soft sky and a sun, when the file has no light of its own."""
    if any(o.type == "LIGHT" for o in scene.objects):
        return
    world = bpy.data.worlds.new("bowerbird")
    world.use_nodes = True
    back = world.node_tree.nodes.get("Background")
    back.inputs[0].default_value = (0.19, 0.2, 0.23, 1.0)
    back.inputs[1].default_value = 1.0
    scene.world = world
    for turn, power in ((35, strength), (-120, strength * 0.35)):
        sun = bpy.data.lights.new("bowerbird sun", "SUN")
        sun.energy = power
        sun.angle = 0.2
        o = bpy.data.objects.new("bowerbird sun", sun)
        o.rotation_euler = (math.radians(50), 0, math.radians(turn))
        scene.collection.objects.link(o)

def quiet_outputs():
    """Mutes File Output nodes, so a render here never writes over pictures the file normally saves."""
    trees = list(bpy.data.node_groups)
    trees += [s.node_tree for s in bpy.data.scenes if getattr(s, "node_tree", None)]
    for tree in trees:
        for node in tree.nodes:
            if node.bl_idname == "CompositorNodeOutputFile":
                node.mute = True
