# Renders the current frame with the file's own settings and says how long it took, and how many frames the animation has.
import bpy, sys, os, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *

try:
    scene = bpy.context.scene
    quiet_outputs()
    if scene.camera is None:
        raise ValueError("The scene has no camera to render from.")
    r = scene.render
    frames = (scene.frame_end - scene.frame_start) // max(scene.frame_step, 1) + 1
    say("total", 1)
    began = time.perf_counter()
    bpy.ops.render.render(write_still=False)
    took = time.perf_counter() - began
    say("frame", 1)
    w, h = r.resolution_x * r.resolution_percentage // 100, r.resolution_y * r.resolution_percentage // 100
    name = {"CYCLES": "Cycles", "BLENDER_EEVEE": "EEVEE", "BLENDER_EEVEE_NEXT": "EEVEE", "BLENDER_WORKBENCH": "Workbench"}.get(r.engine, r.engine)
    samples = scene.cycles.samples if r.engine == "CYCLES" else getattr(scene.eevee, "taa_render_samples", 0)
    say("guess", f"{took:.2f}", frames, f"{w} x {h}, {samples} samples, {name}")
except Exception as e:
    say("error", str(e).splitlines()[0][:200])
