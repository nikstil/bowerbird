import bpy, mathutils
def say(*a): print('BB', *a, flush=True)
try:
    unit = bpy.context.scene.unit_settings.scale_length or 1.0
    deps = bpy.context.evaluated_depsgraph_get()
    for o in bpy.context.scene.objects:
        if o.type not in {'MESH', 'CURVE', 'FONT', 'SURFACE', 'META'} or o.hide_render:
            continue
        e = o.evaluated_get(deps)
        pts = [e.matrix_world @ mathutils.Vector(c) for c in e.bound_box]
        xs = [p.x for p in pts]; ys = [p.y for p in pts]; zs = [p.z for p in pts]
        dx, dy, dz = (max(xs) - min(xs)) * unit, (max(ys) - min(ys)) * unit, (max(zs) - min(zs)) * unit
        s = o.scale
        odd = abs(s.x - 1) > 0.01 or abs(s.y - 1) > 0.01 or abs(s.z - 1) > 0.01
        say('obj', '%.4f' % dx, '%.4f' % dy, '%.4f' % dz, 1 if odd else 0, o.name.replace('\n', ' '))
except Exception as ex:
    say('error', ex)
