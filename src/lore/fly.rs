//! Flying over your map, and turning it into a landscape for Blender.
use crate::{
    app::*,
    blender,
    gfx::*,
    pages::*,
    pics::{Px, Size, Src, at_once, pixels, png},
    sounds::Sound,
    ui::*,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::mpsc,
};

const FLY: u32 = 1;
const UP: u32 = 2;
const DOWN: u32 = 3;
const BLEND: u32 = 4;
const OUT: (u32, u32) = (960, 540);

/// The map with a height for every point.
pub struct Land {
    pub w: usize,
    pub h: usize,
    pub colour: Vec<[u8; 3]>,
    pub height: Vec<f32>,
}
/// Water lies flat; land rises with how light it is, so snow and bare rock stand up as mountains.
pub fn land_of(px: &Px) -> Land {
    let (w, h) = (px.w as usize, px.h as usize);
    let colour: Vec<[u8; 3]> = px.px.chunks_exact(4).map(|p| [p[2], p[1], p[0]]).collect();
    let mut height: Vec<f32> = colour
        .iter()
        .map(|&[r, g, b]| {
            let water = b as i32 > r as i32 + 14 && b as i32 > g as i32 - 10;
            if water {
                0.0
            } else {
                let light = (r as f32 * 0.3 + g as f32 * 0.55 + b as f32 * 0.15) / 255.0;
                // Near white is ice and snow fields, which lie lower than bare rock.
                if light > 0.82 { 0.2 } else { 0.06 + (light - 0.3).max(0.0).powf(1.3) * 1.1 }
            }
        })
        .collect();
    // Smoothed, so single bright points aren't needles.
    for _ in 0..7 {
        let from = height.clone();
        for y in 1..h.saturating_sub(1) {
            for x in 1..w - 1 {
                let i = y * w + x;
                height[i] = (from[i] * 4.0 + from[i - 1] + from[i + 1] + from[i - w] + from[i + w]) / 8.0;
            }
        }
    }
    Land { w, h, colour, height }
}
#[derive(Clone, Copy)]
pub struct Eye {
    pub x: f32,
    pub y: f32,
    /// Radians; 0 looks north.
    pub angle: f32,
    pub high: f32,
}
/// What you'd see from the eye, drawn column by column from near to far.
pub fn view(land: &Land, eye: Eye, w: u32, h: u32) -> Px {
    let (w, h) = (w as usize, h as usize);
    let mut out = vec![0u8; w * h * 4];
    let horizon = h as f32 * 0.26;
    for y in 0..h {
        let k = (y as f32 / horizon).min(1.0);
        let sky = [(40.0 + 150.0 * k) as u8, (60.0 + 150.0 * k) as u8, (110.0 + 120.0 * k) as u8];
        for x in 0..w {
            out[(y * w + x) * 4..(y * w + x) * 4 + 4].copy_from_slice(&[sky[2], sky[1], sky[0], 255]);
        }
    }
    let scale = land.w as f32 * 0.07;
    let far = land.w as f32 * 0.9;
    let proj = h as f32 * 0.9;
    let fog = [190.0f32, 210.0, 230.0];
    for col in 0..w {
        let a = eye.angle + ((col as f32 / w as f32 - 0.5) * 1.15).atan();
        let (dx, dy) = (a.sin(), -a.cos());
        let mut lowest = h;
        let mut z = 2.0f32;
        while z < far && lowest > 0 {
            let (mx, my) = (eye.x + dx * z, eye.y + dy * z);
            let inside = mx >= 0.0 && my >= 0.0 && (mx as usize) < land.w && (my as usize) < land.h;
            let (ht, c) = if inside {
                let i = my as usize * land.w + mx as usize;
                // Between the four points around, so slopes are smooth.
                let (x0, y0) = (mx as usize, my as usize);
                let (x1, y1) = ((x0 + 1).min(land.w - 1), (y0 + 1).min(land.h - 1));
                let (fx, fy) = (mx.fract(), my.fract());
                let row = |y: usize| land.height[y * land.w + x0] * (1.0 - fx) + land.height[y * land.w + x1] * fx;
                (row(y0) * (1.0 - fy) + row(y1) * fy, land.colour[i])
            } else {
                (0.0, [30, 60, 100])
            };
            let sy = ((eye.high - ht * 2.4) * scale / z * proj / 10.0 + horizon) as isize;
            let sy = sy.clamp(0, h as isize) as usize;
            if sy < lowest {
                let k = (z / far).powi(2);
                // Slopes facing you are lit a little.
                let shade = 0.85 + ht * 0.25;
                let mix = |v: u8, f: f32| ((v as f32 * shade).min(255.0) * (1.0 - k) + f * k) as u8;
                let px = [mix(c[2], fog[2]), mix(c[1], fog[1]), mix(c[0], fog[0]), 255];
                for y in sy..lowest {
                    out[(y * w + col) * 4..(y * w + col) * 4 + 4].copy_from_slice(&px);
                }
                lowest = sy;
            }
            z += (z * 0.008).max(0.8);
        }
    }
    Px { px: out, w: w as u32, h: h as u32 }
}
/// The script that builds the landscape: a grid lifted by the heights, wearing the map.
fn script(heights: &Path, colour: &Path, out: &Path) -> String {
    let q = |p: &Path| p.to_string_lossy().replace('\\', "/").replace('\'', "\\'");
    format!(
        r#"import bpy
bpy.ops.wm.read_factory_settings(use_empty=True)
hi = bpy.data.images.load('{h}')
hw, hh = hi.size
hp = list(hi.pixels)
nx = min(hw, 512)
ny = max(2, int(nx * hh / hw))
verts, uvs, faces = [], [], []
for j in range(ny):
    v = j / (ny - 1)
    for i in range(nx):
        u = i / (nx - 1)
        x = min(hw - 1, int(u * hw)); y = min(hh - 1, int(v * hh))
        z = hp[(y * hw + x) * 4]
        verts.append(((u - 0.5) * 20.0, (v - 0.5) * 20.0 * hh / hw, z * 1.2))
        uvs.append((u, v))
for j in range(ny - 1):
    for i in range(nx - 1):
        a = j * nx + i
        faces.append((a, a + 1, a + nx + 1, a + nx))
me = bpy.data.meshes.new('Map')
me.from_pydata(verts, [], faces)
uv = me.uv_layers.new(name='UVMap')
for f in me.polygons:
    for li in f.loop_indices:
        uv.data[li].uv = uvs[me.loops[li].vertex_index]
    f.use_smooth = True
ob = bpy.data.objects.new('Map', me)
bpy.context.scene.collection.objects.link(ob)
mat = bpy.data.materials.new('Map')
mat.use_nodes = True
tex = mat.node_tree.nodes.new('ShaderNodeTexImage')
tex.image = bpy.data.images.load('{c}')
tex.image.pack()
bsdf = mat.node_tree.nodes.get('Principled BSDF')
mat.node_tree.links.new(tex.outputs['Color'], bsdf.inputs['Base Color'])
bsdf.inputs['Roughness'].default_value = 0.9
me.materials.append(mat)
sun = bpy.data.objects.new('Sun', bpy.data.lights.new('Sun', 'SUN'))
sun.data.energy = 3.0
sun.rotation_euler = (0.9, 0.0, 0.7)
bpy.context.scene.collection.objects.link(sun)
cam = bpy.data.objects.new('Camera', bpy.data.cameras.new('Camera'))
cam.location = (0.0, -18.0, 12.0)
cam.rotation_euler = (1.0, 0.0, 0.0)
bpy.context.scene.collection.objects.link(cam)
bpy.context.scene.camera = cam
bpy.ops.wm.save_as_mainfile(filepath='{o}')
"#,
        h = q(heights),
        c = q(colour),
        o = q(out)
    )
}
/// Writes the two pictures and runs Blender out of sight. Your own Blender settings aren't touched.
fn make_blend(exe: &Path, work: &Path, px: &Px, land: &Land, out: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let heights = Px {
        px: land
            .height
            .iter()
            .flat_map(|h| {
                let v = (h.clamp(0.0, 1.0) * 255.0) as u8;
                [v, v, v, 255]
            })
            .collect(),
        w: px.w,
        h: px.h,
    };
    let (hp, cp, sp) = (work.join("heights.png"), work.join("colour.png"), work.join("map.py"));
    std::fs::write(&hp, png(&heights).ok_or("The height picture couldn't be made.")?).map_err(|e| e.to_string())?;
    let flat = Px { px: px.px.clone(), w: px.w, h: px.h };
    std::fs::write(&cp, png(&flat).ok_or("The map picture couldn't be made.")?).map_err(|e| e.to_string())?;
    std::fs::write(&sp, script(&hp, &cp, out)).map_err(|e| e.to_string())?;
    if let Some(d) = out.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let done = Command::new(exe)
        .args(["--background", "--factory-startup", "--disable-autoexec", "--python-exit-code", "1", "--python"])
        .arg(&sp)
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| e.to_string())?;
    if !done.status.success() || !out.is_file() {
        return Err("Blender couldn't build it.".into());
    }
    Ok(())
}

/// The map's picture, its land and where you start flying.
fn raise(full: &std::path::Path) -> Option<(Px, Land, Eye)> {
    let px = pixels(&Src::File(full.to_string_lossy().to_string().into(), 0), 1200)?;
    let land = land_of(&px);
    // Start a little south of the middle of the land, looking north over it.
    let (mut sx, mut sy, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for (i, h) in land.height.iter().enumerate() {
        let c = land.colour[i];
        if *h > 0.02 && !(c[0] > 200 && c[1] > 200 && c[2] > 200) {
            sx += (i % land.w) as f32;
            sy += (i / land.w) as f32;
            n += 1.0;
        }
    }
    let (cx, cy) = if n > 0.0 { (sx / n, sy / n) } else { (land.w as f32 / 2.0, land.h as f32 / 2.0) };
    let eye = Eye { x: cx, y: (cy + land.h as f32 * 0.3).min(land.h as f32 * 0.9), angle: 0.0, high: 3.0 };
    Some((px, land, eye))
}
#[derive(Default)]
pub struct FlyPage {
    read: bool,
    loading: Option<mpsc::Receiver<Option<(Px, Land, Eye)>>>,
    px: Option<Rc<Px>>,
    land: Option<Rc<Land>>,
    eye: Option<Eye>,
    flying: bool,
    last: f64,
    shot: Option<Rc<Pic>>,
    dirty: bool,
    frame: R,
    drag: Option<(f32, f32)>,
    making: Option<mpsc::Receiver<Result<PathBuf, String>>>,
    body: Body,
}
impl FlyPage {
    /// Reads the map and raises its land away from the screen, so opening never waits.
    fn load(&mut self, a: &App) {
        self.read = true;
        let Some(map) = a.v.map_picture() else { return };
        let full = a.v.full(&map);
        if a.testing {
            if let Some(found) = raise(&full) {
                self.take(found);
            }
            return;
        }
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send(raise(&full));
            wake();
        });
        self.loading = Some(got);
    }
    fn take(&mut self, (px, land, eye): (Px, Land, Eye)) {
        self.eye = Some(eye);
        self.px = Some(Rc::new(px));
        self.land = Some(Rc::new(land));
        self.dirty = true;
    }
    fn go(&mut self, ahead: f32, turn: f32, up: f32) {
        let (Some(e), Some(land)) = (&mut self.eye, &self.land) else { return };
        e.angle += turn;
        e.x = (e.x + e.angle.sin() * ahead).clamp(-40.0, land.w as f32 + 40.0);
        e.y = (e.y - e.angle.cos() * ahead).clamp(-40.0, land.h as f32 + 40.0);
        e.high = (e.high + up).clamp(0.8, 6.0);
        self.dirty = true;
    }
    fn blend(&mut self, a: &mut App) {
        if self.making.is_some() {
            return;
        }
        let (Some(px), Some(land)) = (self.px.clone(), self.land.clone()) else { return };
        let Some(exe) = blender::find() else { return a.toasts.problem("Blender isn't installed.") };
        let dir = a.v.full("Files/Map");
        let out = blender::free_name(&dir, "Map landscape", "blend");
        let work = a.data.join("mapblend");
        let colour = Px { px: px.px.clone(), w: px.w, h: px.h };
        let land = Land { w: land.w, h: land.h, colour: vec![], height: land.height.clone() };
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        let job = move || {
            let r = make_blend(&exe, &work, &colour, &land, &out).map(|_| out.clone());
            let _ = send.send(r);
            wake();
        };
        self.making = Some(got);
        if a.testing {
            job();
        } else {
            std::thread::spawn(job);
        }
        a.toasts.plain("Blender is building your landscape.");
    }
}
impl View for FlyPage {
    fn name(&self) -> &'static str {
        "flyover"
    }
    fn state(&self) -> String {
        self.eye.map_or_else(
            || "no map".into(),
            |e| format!("at {:.0} {:.0}, turned {:.0}, height {:.1}", e.x, e.y, e.angle.to_degrees(), e.high),
        )
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Text("↑ ↓ ← →"), "Fly"), (Cap::Text("Drag"), "Look"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.go(0.0, 0.0, -dy * 0.12);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.plain() {
            return false;
        }
        match p.key {
            Key::Up => self.go(14.0, 0.0, 0.0),
            Key::Down => self.go(-14.0, 0.0, 0.0),
            Key::Left => self.go(0.0, -0.1, 0.0),
            Key::Right => self.go(0.0, 0.1, 0.0),
            _ => return page_key(a, &mut self.body, p),
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, _a: &mut App, m: Mouse) -> bool {
        let f = self.frame;
        match m {
            Mouse::Down(x, y) if x >= f.x && x <= f.right() && y >= f.y && y <= f.bottom() => {
                self.drag = Some((x, y));
                true
            }
            Mouse::Move(x, y) => {
                let Some((px, py)) = self.drag else { return false };
                self.go((y - py) * 0.4, (x - px) * 0.004, 0.0);
                self.drag = Some((x, y));
                true
            }
            Mouse::Up(..) => self.drag.take().is_some(),
            _ => false,
        }
    }
    fn draw(&mut self, a: &mut App) {
        if let Some(found) = self.loading.as_ref().and_then(|r| r.try_recv().ok()) {
            self.loading = None;
            if let Some(f) = found {
                self.take(f);
            }
        }
        if !self.read {
            self.load(a);
        }
        if let Some(r) = self.making.as_ref().and_then(|c| c.try_recv().ok()) {
            self.making = None;
            match r {
                Ok(p) => {
                    a.sound(Sound::Saved);
                    let shown = p.clone();
                    a.toasts.with("box", "Your landscape is ready. Press to show it.", act(move |a| a.os.reveal(&shown)));
                }
                Err(why) => a.toasts.problem(why),
            }
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if self.flying {
            let dt = (a.t - self.last).clamp(0.0, 0.1) as f32;
            self.last = a.t;
            self.go(dt * 36.0, 0.0, 0.0);
            a.ui.wake_at(a.t + 0.016);
        }
        let buttons = if self.land.is_some() {
            vec![
                (
                    Some(if self.flying { "square" } else { "circle-play" }),
                    if self.flying { "Stop".to_string() } else { "Fly".to_string() },
                    Act::Tell(FLY),
                ),
                (Some("arrow-up"), "Higher".to_string(), Act::Tell(UP)),
                (Some("arrow-down"), "Lower".to_string(), Act::Tell(DOWN)),
                (Some("box"), "Make a .blend".to_string(), Act::Tell(BLEND)),
            ]
        } else {
            vec![]
        };
        let y = a.page_head("Fly over your map", "", buttons);
        a.ui.fallback = id(("page button", 0));
        let Some(land) = self.land.clone() else {
            let t = if self.loading.is_some() {
                "Raising the land…"
            } else {
                "Your world has no map yet. Draw one in Map studio and press “Use as my map”."
            };
            a.g.text(t, edge, y, font(a.m(15.0, 20.0)).lines(3), (w - edge * 2.0).min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        };
        if std::mem::take(&mut self.dirty)
            && let Some(eye) = self.eye
        {
            self.shot = at_once(&a.g, &view(&land, eye, OUT.0, OUT.1));
        }
        let room = r(edge, y, w - edge * 2.0, h - y - 70.0 * u);
        let k = (room.w / OUT.0 as f32).min(room.h / OUT.1 as f32).max(0.1);
        self.frame = r(room.x + (room.w - OUT.0 as f32 * k) / 2.0, room.y, OUT.0 as f32 * k, OUT.1 as f32 * k);
        if let Some(pic) = &self.shot {
            a.g.image(pic, self.frame, 16.0 * u, 1.0, (0.5, 0.5));
        }
        // A small map, with where you are.
        if let (Some(e), Some(_)) = (self.eye, &self.px) {
            let mw = 180.0 * u;
            let mh = mw * land.h as f32 / land.w as f32;
            let mini = r(self.frame.right() - mw - 12.0 * u, self.frame.y + 12.0 * u, mw, mh);
            a.g.block(mini, 8.0 * u, night(0.5));
            let src = Src::File(a.v.full(&a.v.map_picture().unwrap_or_default()).to_string_lossy().to_string().into(), 0);
            if let Some(p) = a.pics.get(&src, Size::Card) {
                a.g.image(&p, mini, 8.0 * u, 0.9, (0.5, 0.5));
            }
            let (px, py) = (mini.x + e.x / land.w as f32 * mini.w, mini.y + e.y / land.h as f32 * mini.h);
            a.g.dot(px, py, 4.0 * u, accent(1.0));
            a.g.line(px, py, px + e.angle.sin() * 14.0 * u, py - e.angle.cos() * 14.0 * u, 2.0 * u, white(0.95));
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            FLY => {
                self.flying = !self.flying;
                self.last = a.t;
                a.sound(Sound::Tick);
            }
            UP => self.go(0.0, 0.0, 0.25),
            DOWN => self.go(0.0, 0.0, -0.25),
            BLEND => self.blend(a),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn water_lies_flat_and_light_land_rises() {
        let mut px = vec![];
        for x in 0..8 {
            // BGRA: blue sea on the left, grey rock on the right
            px.extend_from_slice(if x < 4 { &[180, 90, 20, 255] } else { &[150, 165, 175, 255] });
        }
        let px: Vec<u8> = px.iter().cycle().take(8 * 8 * 4).cloned().collect();
        let land = land_of(&Px { px, w: 8, h: 8 });
        assert!(land.height[3 * 8 + 1] < 0.05);
        assert!(land.height[3 * 8 + 6] > 0.25);
        let v = view(&land, Eye { x: 4.0, y: 7.0, angle: 0.0, high: 1.0 }, 64, 36);
        assert_eq!(v.px.len(), 64 * 36 * 4);
        assert!(script(Path::new("a.png"), Path::new("b.png"), Path::new("c.blend")).contains("save_as_mainfile(filepath='c.blend')"));
    }
}
