# A copy of the scene as a .glb, for the model viewer.
import bpy, sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *

try:
    bring_in()
    say("total", 1)
    bpy.ops.export_scene.gltf(filepath=OUT, export_format="GLB", export_apply=True, export_animations=False, use_visible=True)
    say("frame", 1)
except Exception as e:
    say("error", str(e).splitlines()[0][:200])
