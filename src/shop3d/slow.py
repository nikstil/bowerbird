import bpy
def say(*a): print('BB', *a, flush=True)
try:
    scene = bpy.context.scene
    deps = bpy.context.evaluated_depsgraph_get()
    total = 0
    objs = []
    for o in scene.objects:
        if o.type != 'MESH' or o.hide_render:
            continue
        try:
            e = o.evaluated_get(deps)
            me = e.to_mesh()
            n = len(me.loop_triangles) if me.loop_triangles else 0
            if not n:
                me.calc_loop_triangles(); n = len(me.loop_triangles)
            e.to_mesh_clear()
        except Exception:
            n = 0
        total += n
        notes = []
        for m in o.modifiers:
            if m.type == 'SUBSURF' and m.render_levels > 2:
                notes.append('subdivision %d' % m.render_levels)
            if m.type == 'PARTICLE_SYSTEM':
                notes.append('particles')
            if m.type == 'NODES':
                notes.append('geometry nodes')
        objs.append((n, o.name, ', '.join(notes)))
    objs.sort(reverse=True)
    say('total', total)
    for n, name, notes in objs[:25]:
        say('mesh', n, name.replace('|', ' ') + '|' + notes)
    for im in sorted(bpy.data.images, key=lambda i: -(i.size[0] * i.size[1]))[:15]:
        w, h = im.size
        if w:
            say('image', w, h, im.name)
    say('lights', sum(1 for o in scene.objects if o.type == 'LIGHT'))
    say('engine', scene.render.engine)
    r = scene.render
    say('res', int(r.resolution_x * r.resolution_percentage / 100), int(r.resolution_y * r.resolution_percentage / 100))
    if r.engine == 'CYCLES':
        say('samples', scene.cycles.samples)
except Exception as ex:
    say('error', ex)
