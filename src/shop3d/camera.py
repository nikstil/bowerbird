import bpy, sys, mathutils
def say(*a): print('BB', *a, flush=True)
try:
    args = sys.argv[sys.argv.index('--') + 1:]
    out, photo = args[0], args[1]
    lens = float(args[2])
    m = [float(x) for x in args[3:12]]
    w, h = int(args[12]), int(args[13])
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    cam = bpy.data.cameras.new('Matched')
    cam.lens = lens
    cam.sensor_width = 36.0
    cam.sensor_fit = 'HORIZONTAL'
    ob = bpy.data.objects.new('Matched camera', cam)
    rot = mathutils.Matrix(((m[0], m[1], m[2]), (m[3], m[4], m[5]), (m[6], m[7], m[8])))
    ob.matrix_world = mathutils.Matrix.Translation((0.0, 0.0, 1.6)) @ rot.to_4x4()
    scene.collection.objects.link(ob)
    scene.camera = ob
    img = bpy.data.images.load(photo)
    img.pack()
    cam.show_background_images = True
    bg = cam.background_images.new()
    bg.image = img
    bg.alpha = 0.7
    scene.render.resolution_x, scene.render.resolution_y = w, h
    bpy.ops.mesh.primitive_grid_add(x_subdivisions=20, y_subdivisions=20, size=20)
    bpy.context.object.name = 'Floor guide'
    bpy.context.object.display_type = 'WIRE'
    bpy.ops.wm.save_as_mainfile(filepath=out)
except Exception as ex:
    say('error', ex)
