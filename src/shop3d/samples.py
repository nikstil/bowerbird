import bpy, sys, time, os
def say(*a): print('BB', *a, flush=True)
try:
    out = sys.argv[sys.argv.index('--') + 1]
    scene = bpy.context.scene
    if scene.camera is None:
        raise RuntimeError('This file has no camera.')
    r = scene.render
    # The middle part of the picture, at full detail.
    r.use_border = True
    r.use_crop_to_border = True
    r.border_min_x, r.border_max_x = 0.35, 0.65
    r.border_min_y, r.border_max_y = 0.35, 0.65
    try:
        r.image_settings.media_type = 'IMAGE'
    except Exception:
        pass
    r.image_settings.file_format = 'PNG'
    # File Output nodes would write over pictures of yours.
    trees = list(bpy.data.node_groups) + [s.node_tree for s in bpy.data.scenes if getattr(s, 'node_tree', None)]
    for tree in trees:
        for node in tree.nodes:
            if node.bl_idname == 'CompositorNodeOutputFile':
                node.mute = True
    counts = [16, 32, 64, 128, 256]
    say('total', len(counts))
    for i, n in enumerate(counts):
        if r.engine == 'CYCLES':
            scene.cycles.samples = n
            scene.cycles.use_adaptive_sampling = False
        else:
            if hasattr(scene, 'eevee'):
                scene.eevee.taa_render_samples = n
        r.filepath = os.path.join(out, 'samples-%d.png' % n)
        began = time.time()
        bpy.ops.render.render(write_still=True)
        say('crop', n, '%.1f' % (time.time() - began), r.filepath)
        say('frame', i + 1)
except Exception as ex:
    say('error', ex)
