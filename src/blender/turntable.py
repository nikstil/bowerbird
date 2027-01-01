# A camera goes once around the model, and the film is saved beside it. Nothing in your file is changed on disk.
import bpy, sys, os, math, mathutils
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import *

FRAMES = 72
try:
    bring_in()
    scene = bpy.context.scene
    quiet_outputs()
    middle, reach = bounds(scene)
    camera = bpy.data.cameras.new("bowerbird camera")
    camera.lens = 70
    eye = bpy.data.objects.new("bowerbird camera", camera)
    scene.collection.objects.link(eye)
    scene.camera = eye
    far = reach / math.sin(camera.angle / 2) * 1.08
    camera.clip_start, camera.clip_end = far / 1000, far * 10
    light(scene)
    engine(scene)
    r = scene.render
    r.resolution_x = r.resolution_y = 1080
    r.resolution_percentage = 100
    r.fps = 24
    r.film_transparent = False
    r.use_sequencer = False
    r.use_compositing = False
    if hasattr(r.image_settings, "media_type"):
        r.image_settings.media_type = "VIDEO"
    r.image_settings.file_format = "FFMPEG"
    r.ffmpeg.format = "MPEG4"
    r.ffmpeg.codec = "H264"
    r.ffmpeg.constant_rate_factor = "HIGH"
    r.filepath = OUT
    scene.frame_start, scene.frame_end = 1, FRAMES
    for f in range(1, FRAMES + 1):
        turn = math.radians(360 * (f - 1) / FRAMES + 35)
        lift = math.radians(20)
        at = middle + mathutils.Vector((math.sin(turn) * math.cos(lift), -math.cos(turn) * math.cos(lift), math.sin(lift))) * far
        eye.location = at
        eye.rotation_euler = (middle - at).to_track_quat("-Z", "Y").to_euler()
        eye.keyframe_insert("location", frame=f)
        eye.keyframe_insert("rotation_euler", frame=f)
    say("total", FRAMES)
    done = [0]
    def written(*_):
        done[0] += 1
        say("frame", done[0])
    bpy.app.handlers.render_post.append(written)
    bpy.ops.render.render(animation=True)
    if not os.path.isfile(OUT):
        raise ValueError("The film wasn't written.")
except Exception as e:
    say("error", str(e).splitlines()[0][:200])
