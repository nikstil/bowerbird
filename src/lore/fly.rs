//! Flying and walking over your map, as if you were there. Also turns it into a landscape for Blender.
use crate::{
    app::*,
    base::Within,
    blender,
    boxes::{Cell, Chooser, Options},
    gfx::{
        ground::{Eye, Ground, PEAK, Sky, WIDE},
        *,
    },
    open::{fits, words_of},
    pics::{Px, Size, Src, pixels, png},
    sounds::Sound,
    ui::*,
};
use std::{
    path::{Path, PathBuf},
    process::Command,
    rc::Rc,
    sync::mpsc,
};

const PLACES: u32 = 1;
const WALK: u32 = 2;
const HOURS: u32 = 3;
const MORE: u32 = 4;
const MINI: u32 = 5;
const OPEN: u32 = 6;

/// The times of day you can choose: name, hour, icon.
const TIMES: [(&str, f32, &str); 4] =
    [("Morning", 7.1, "sunrise"), ("Midday", 12.4, "sun"), ("Evening", 17.8, "sunset"), ("Night", 23.5, "moon")];

/* ---------- What can be held down ---------- */

const AHEAD: usize = 0;
const BACK: usize = 1;
const LEFT: usize = 2;
const RIGHT: usize = 3;
const UP: usize = 4;
const DOWN: usize = 5;
const TURN_LEFT: usize = 6;
const TURN_RIGHT: usize = 7;
/// The keys for it, as Windows numbers them: W and ↑, S and ↓, A, D, E and the space bar, Q, ← and →.
const KEYS: [&[i32]; 8] = [&[0x57, 0x26], &[0x53, 0x28], &[0x41], &[0x44], &[0x45, 0x20], &[0x51], &[0x25], &[0x27]];
const SHIFT: i32 = 0x10;

/// A picture that wasn't drawn in Map studio: water lies flat, and land rises with how light it is, so snow and bare rock stand up.
pub fn land_of(px: &Px) -> Vec<u64> {
    let (w, h) = (px.w as usize, px.h as usize);
    let seen = |p: &[u8]| (p[2] as f32, p[1] as f32, p[0] as f32);
    let wet: Vec<bool> = px.px.chunks_exact(4).map(seen).map(|(r, g, b)| b > r + 14.0 && b > g - 10.0).collect();
    let mut height: Vec<f32> = (px.px.chunks_exact(4).map(seen))
        .zip(&wet)
        .map(|((r, g, b), wet)| {
            let light = (r * 0.3 + g * 0.55 + b * 0.15) / 255.0;
            // Near white is ice and snow fields, which lie lower than bare rock.
            if *wet {
                0.0
            } else if light > 0.82 {
                0.2
            } else {
                0.06 + (light - 0.3).max(0.0).powf(1.3) * 1.1
            }
        })
        .collect();
    // Smoothed, so single bright points aren't needles.
    for _ in 0..9 {
        let from = height.clone();
        for y in 1..h.saturating_sub(1) {
            for x in 1..w - 1 {
                let i = y * w + x;
                height[i] = (from[i] * 4.0 + from[i - 1] + from[i + 1] + from[i - w] + from[i + w]) / 8.0;
            }
        }
    }
    (px.px.chunks_exact(4).map(seen))
        .enumerate()
        .map(|(i, (r, g, b))| {
            let wood = if wet[i] { 0.0 } else { ((g - r.max(b)) / 40.0).clamp(0.0, 1.0) * ((150.0 - g) / 40.0).clamp(0.0, 1.0) };
            crate::terrain::four([height[i], if wet[i] { 1.0 } else { 0.0 }, 0.0, wood])
        })
        .collect()
}
/// The script that builds the landscape: a grid lifted by the heights, wearing the map.
fn script(heights: &Path, colour: &Path, out: &Path) -> String {
    let q = |p: &Path| p.to_string_lossy().replace('\\', "/").replace('\'', "\\'");
    format!(
        r#"import bpy
bpy.ops.wm.read_factory_settings(use_empty=True)
hi = bpy.data.images.load('{h}')
hi.colorspace_settings.name = 'Non-Color'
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
        at = (y * hw + x) * 4
        z = (hp[at] * 65280.0 + hp[at + 1] * 255.0) / 65535.0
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
fn make_blend(exe: &Path, work: &Path, land: &Ground, out: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    std::fs::create_dir_all(work).map_err(|e| e.to_string())?;
    let heights = Px {
        px: land
            .fours
            .iter()
            .flat_map(|f| {
                // Two bytes for each height, the high one in red and the low one in green: with one, smooth hills would be terraces.
                [0, *f as u8, (f >> 8) as u8, 255]
            })
            .collect(),
        w: land.w as u32,
        h: land.h as u32,
    };
    let (hp, cp, sp) = (work.join("heights.png"), work.join("colour.png"), work.join("map.py"));
    std::fs::write(&hp, png(&heights).ok_or("The height picture couldn't be made.")?).map_err(|e| e.to_string())?;
    let flat = Px { px: land.skin.clone(), w: land.w as u32, h: land.h as u32 };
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

/// The land of a map. One that was drawn here knows its heights, any other one has to be guessed from its colours.
fn raise(name: u64, full: &Path, drawn: Option<&Path>) -> Option<Ground> {
    if let Some((px, fours, walled)) = drawn.and_then(|d| crate::cartography::drawn_land(d, 1.6)) {
        return Some(Ground::new(name, px.w as usize, px.h as usize, px.px, fours, walled));
    }
    let px = pixels(&Src::File(full.to_string_lossy().to_string().into(), 0), 2048)?;
    let fours = land_of(&px);
    Some(Ground::new(name, px.w as usize, px.h as usize, px.px, fours, false))
}
/// Where you begin: south of the middle of the land, looking over it.
fn begin(l: &Ground) -> ([f32; 3], f32, f32) {
    let (mut sx, mut sy, mut n) = (0.0f32, 0.0f32, 0.0f32);
    for i in (0..l.fours.len()).step_by(37) {
        let (wet, cloud) = ((l.fours[i] >> 16) & 0xffff, (l.fours[i] >> 32) & 0xffff);
        let ice = l.skin.get(i * 4 + 2).is_some_and(|r| *r > 205);
        if wet < 20000 && cloud < 9000 && !ice {
            sx += (i % l.w) as f32;
            sy += (i / l.w) as f32;
            n += 1.0;
        }
    }
    let k = WIDE / l.w as f32;
    let (x, y) = if n > 0.0 { (sx / n * k, sy / n * k) } else { (WIDE / 2.0, l.tall() / 2.0) };
    let y = (y + l.tall() * 0.17).min(l.tall() * 0.9);
    ([x, y, l.high(x, y).max(PEAK * 0.5) + 12.0], 0.0, -0.16)
}
/// A place with a pin on the map.
struct Place {
    path: String,
    name: String,
    about: String,
    colour: Colour,
    at: [f32; 3],
    /// How much of its name shows.
    shows: f32,
}
/// Being taken somewhere.
struct Way {
    from: [f32; 3],
    to: [f32; 3],
    look: [f32; 3],
    at: f32,
    secs: f32,
}
#[derive(Default)]
pub struct FlyPage {
    read: bool,
    loading: Option<mpsc::Receiver<Option<Ground>>>,
    land: Option<Rc<Ground>>,
    places: Vec<Place>,
    edits: u64,
    at: [f32; 3],
    turn: f32,
    lift: f32,
    /// What's still to come of a look around: it follows the hand a moment later, so it's never jerky.
    to_turn: f32,
    to_lift: f32,
    speed: [f32; 3],
    /// How long each of the keys still counts, for those that can't be asked whether they're down.
    pushed: [f64; 8],
    walk: bool,
    way: Option<Way>,
    /// The place you're looking at.
    seen: Option<usize>,
    hour: f32,
    to_hour: f32,
    time: f32,
    /// The pointer belongs to the page: it's hidden, and moving the mouse looks around.
    grab: bool,
    drag: Option<(f32, f32, f64, f32)>,
    /// When you last did something else than move.
    touched: f64,
    /// How much of the title and the buttons shows.
    head: f32,
    sharp: f32,
    mini: R,
    making: Option<mpsc::Receiver<Result<PathBuf, String>>>,
}
/// The shortest way from one direction to another.
fn short(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (to - from + PI).rem_euclid(TAU) - PI
}
impl FlyPage {
    pub fn new() -> FlyPage {
        FlyPage { hour: 17.3, to_hour: 17.3, head: 1.0, sharp: 1.0, ..Default::default() }
    }
    /// Reads the map and raises its land away from the screen, so opening never waits.
    fn load(&mut self, a: &App) {
        self.read = true;
        let Some(map) = a.v.map_picture() else { return };
        let full = a.v.full(&map);
        let (json, made) = crate::cartography::DRAWN;
        let stem_ = made.rsplit_once('.').map_or(made, |m| m.0);
        let drawn = map.starts_with(stem_).then(|| a.v.full(json)).filter(|f| f.is_file());
        let name = id((&map, std::fs::metadata(&full).and_then(|m| m.modified()).ok()));
        if a.os.window.is_invalid() {
            if let Some(l) = raise(name, &full, drawn.as_deref()) {
                self.take(a, l);
            }
            return;
        }
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send(raise(name, &full, drawn.as_deref()));
            wake();
        });
        self.loading = Some(got);
    }
    fn take(&mut self, a: &App, l: Ground) {
        (self.at, self.turn, self.lift) = begin(&l);
        (self.to_turn, self.to_lift) = (self.turn, self.lift);
        self.land = Some(Rc::new(l));
        self.touched = a.t;
        self.pins(a);
    }
    /// The places that have a pin.
    fn pins(&mut self, a: &App) {
        let Some(l) = &self.land else { return };
        self.edits = a.edits;
        self.seen = None;
        self.places = (a.v.notes_in("World").into_iter())
            .filter_map(|p| {
                let (x, y) = a.v.pin_of(&p)?;
                let (x, y) = (x / 100.0 * WIDE, y / 100.0 * l.tall());
                let i = a.note_item(&p);
                Some(Place {
                    name: i.title,
                    about: a.v.summary_of(&p),
                    colour: crate::stars::colour_of(a.v.kind_of(&p)),
                    at: [x, y, l.high(x, y)],
                    path: p,
                    shows: 0.0,
                })
            })
            .collect();
    }
    fn eye(&self) -> Eye {
        Eye { at: self.at, turn: self.turn, lift: self.lift, open: 0.62, time: self.time, sky: Sky::at(self.hour) }
    }
    /// How high above the ground you are at least.
    fn least(&self) -> f32 {
        if self.walk { 0.62 } else { 0.9 }
    }
    fn look(&mut self, turn: f32, lift: f32) {
        self.to_turn += turn;
        self.to_lift = (self.to_lift + lift).within(-1.45, 1.35);
        self.way = None;
    }
    /// Takes you to where you see a place well.
    fn visit(&mut self, a: &mut App, x: f32, y: f32) {
        let Some(l) = &self.land else { return };
        let (dx, dy) = (self.at[0] - x, self.at[1] - y);
        let far = dx.hypot(dy);
        let mut side = if far > 4.0 { (dx / far, dy / far) } else { (0.0, 1.0) };
        let mut off = if self.walk { 9.0 } else { 17.0 };
        // A storm is best seen from outside.
        let cloud = |x: f32, y: f32| l.four(x, y)[2] > 0.03;
        let stormy = cloud(x, y);
        if stormy {
            let (cx, cy) = (WIDE / 2.0 - x, l.tall() / 2.0 - y);
            let long = cx.hypot(cy).max(1.0);
            side = (cx / long, cy / long);
            while off < long && cloud(x + side.0 * off, y + side.1 * off) {
                off += 8.0;
            }
            off += 90.0;
        }
        let (tx, ty) = ((x + side.0 * off).within(2.0, WIDE - 2.0), (y + side.1 * off).within(2.0, l.tall() - 2.0));
        let ground = l.high(x, y);
        let to = [tx, ty, if self.walk { l.high(tx, ty) + 0.62 } else { l.high(tx, ty).max(ground) + if stormy { 24.0 } else { 6.5 } }];
        self.way = Some(Way {
            from: self.at,
            to,
            look: [x, y, ground + if stormy { 22.0 } else { 1.0 }],
            at: 0.0,
            secs: (1.5 + far / 150.0).within(1.5, 6.0),
        });
        self.speed = [0.0; 3];
        self.touched = 0.0;
        a.sound(Sound::Section);
    }
    /// What's held down now: along, to the side, up, how far it turns and lifts, and whether it goes faster.
    fn hands(&self, a: &App) -> ([f32; 3], [f32; 2], bool) {
        if !a.top_view_is_drawn() {
            return ([0.0; 3], [0.0; 2], false);
        }
        let on = |i: usize| (self.pushed[i] > a.t || a.in_front && KEYS[i].iter().any(|k| a.os.down(*k))) as u32 as f32;
        let (mut go, mut look) = ([on(AHEAD) - on(BACK), on(RIGHT) - on(LEFT), on(UP) - on(DOWN)], [on(TURN_RIGHT) - on(TURN_LEFT), 0.0]);
        let mut fast = a.in_front && a.os.down(SHIFT);
        if a.pad.is_some() {
            let g = crate::pad::grip();
            go[0] -= g.left.1;
            go[1] += g.left.0;
            let held = |b: u32| (g.on & b != 0) as u32 as f32;
            go[2] += held(crate::pad::R2) - held(crate::pad::L2);
            look[0] += g.right.0 * 1.25;
            look[1] -= g.right.1 * 0.85;
            fast |= g.on & (crate::pad::R1 | crate::pad::L3) != 0;
        }
        (go, look, fast)
    }
    /// Moves on by the time that went by. Says whether anything moves.
    fn step(&mut self, a: &mut App, dt: f32) -> bool {
        let Some(l) = self.land.clone() else { return false };
        let (go, look, fast) = self.hands(a);
        let busy = go != [0.0; 3] || look != [0.0; 2];
        if busy {
            self.way = None;
        }
        self.look_on(look, dt);
        let low = l.high(self.at[0], self.at[1]);
        let least = self.least();
        if let Some(w) = &mut self.way {
            w.at += dt;
            let k = (w.at / w.secs).min(1.0);
            let s = k * k * k * (k * (k * 6.0 - 15.0) + 10.0);
            let far = (w.to[0] - w.from[0]).hypot(w.to[1] - w.from[1]);
            self.at = std::array::from_fn(|i| w.from[i] + (w.to[i] - w.from[i]) * s);
            self.at[2] += (std::f32::consts::PI * s).sin() * far * 0.13;
            self.at[2] = self.at[2].max(l.high(self.at[0], self.at[1]) + least);
            let d: [f32; 3] = std::array::from_fn(|i| w.look[i] - self.at[i]);
            let close = d[0].hypot(d[1]);
            if close > 3.0 {
                let on = 1.0 - (-dt * (1.5 + 5.0 * k)).exp();
                self.to_turn += short(self.to_turn, d[0].atan2(-d[1])) * on;
                self.to_lift += ((d[2] / close).atan().max(-0.9) - self.to_lift) * on;
            }
            if k >= 1.0 {
                self.way = None;
            }
            return true;
        }
        // The higher up, the faster, so it always feels the same.
        let above = (self.at[2] - low).max(0.0);
        let most = if self.walk { 3.4 } else { 7.5 + above * 0.95 } * if fast { 3.2 } else { 1.0 };
        let long = (go[0] * go[0] + go[1] * go[1] + go[2] * go[2]).sqrt().max(1.0);
        let (s, c) = self.turn.sin_cos();
        let (flat, rise) = if self.walk { (1.0, 0.0) } else { (self.lift.cos(), self.lift.sin()) };
        let want = [
            (s * flat * go[0] + c * go[1]) * most / long,
            (-c * flat * go[0] + s * go[1]) * most / long,
            if self.walk { 0.0 } else { (rise * go[0] + go[2] * 0.8) * most / long },
        ];
        let on = 1.0 - (-dt / if busy { 0.16 } else { 0.24 }).exp();
        for i in 0..3 {
            self.speed[i] += (want[i] - self.speed[i]) * on;
            self.at[i] += self.speed[i] * dt;
        }
        self.at[0] = self.at[0].within(0.0, WIDE);
        self.at[1] = self.at[1].within(0.0, l.tall());
        let floor = l.high(self.at[0], self.at[1]) + least;
        if self.walk {
            let off = floor - self.at[2];
            self.at[2] += off * (1.0 - (-dt / if off.abs() > 3.0 { 0.35 } else { 0.09 }).exp());
            self.at[2] = self.at[2].max(floor - 0.35);
        } else {
            self.at[2] = self.at[2].within(floor.min(168.0), 170.0);
        }
        let quick = self.speed.iter().map(|s| s.abs()).fold(0.0, f32::max);
        if !busy && quick < 0.02 {
            self.speed = [0.0; 3];
        }
        let down = self.walk && (floor - self.at[2]).abs() > 0.004;
        busy || self.speed != [0.0; 3] || down || (self.to_turn - self.turn).abs() + (self.to_lift - self.lift).abs() > 0.0004
    }
    fn look_on(&mut self, look: [f32; 2], dt: f32) {
        self.to_turn += look[0] * 1.9 * dt;
        self.to_lift = (self.to_lift + look[1] * 1.9 * dt).within(-1.45, 1.35);
        let on = 1.0 - (-dt / 0.045).exp();
        self.turn += (self.to_turn - self.turn) * on;
        self.lift += (self.to_lift - self.lift) * on;
    }
    /// Whether nothing stands between you and a place.
    fn free(&self, l: &Ground, p: [f32; 3]) -> bool {
        (1..40).all(|i| {
            let k = i as f32 / 40.0;
            let q: [f32; 3] = std::array::from_fn(|n| self.at[n] + (p[n] - self.at[n]) * k);
            l.four(q[0], q[1])[0] * PEAK < q[2] + 0.4
        })
    }
    fn blend(&mut self, a: &mut App) {
        if self.making.is_some() {
            return;
        }
        let Some(land) = self.land.clone() else { return };
        let Some(exe) = blender::find() else { return a.toasts.problem("Blender isn't installed.") };
        let dir = a.v.full("Files/Map");
        let out = blender::free_name(&dir, "Map landscape", "blend");
        let work = a.data.join("mapblend");
        let (name, w, h, skin, fours, walled) = (land.name, land.w, land.h, land.skin.clone(), land.fours.clone(), land.walled);
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        let job = move || {
            let land = Ground::new(name, w, h, skin, fours, walled);
            let r = make_blend(&exe, &work, &land, &out).map(|_| out.clone());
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
    fn picture(&mut self, a: &mut App) {
        let Some(l) = self.land.clone() else { return };
        let (w, h) = (3840, 2160);
        let Some(px) = a.g.ground_picture(&l, &self.eye(), w, h) else { return a.toasts.problem("The picture couldn't be made.") };
        a.toasts.plain("Making the picture…");
        a.in_background(move || {
            let bytes = png(&Px { px, w, h });
            Box::new(move |a: &mut App| {
                let kept = bytes.and_then(|b| crate::paintshop::save_bytes(a, "Maps", "From above", "png", &b));
                match kept {
                    Some(p) => {
                        a.sound(Sound::Saved);
                        let q = p.clone();
                        a.toasts.with("image-down", format!("Kept as {p}"), act(move |a| a.show_picture(&q)));
                    }
                    None => a.toasts.problem("The picture couldn't be saved."),
                }
            })
        });
    }
    fn choose_place(&mut self, a: &mut App) {
        if self.places.is_empty() {
            return a.toasts.plain("No place has a pin on the map yet. Put some on it under World, Map.");
        }
        self.grab = false;
        let at = self.at;
        let mut l: Vec<(String, String, Colour, [f32; 3], f32)> = self
            .places
            .iter()
            .map(|p| (p.path.clone(), p.name.clone(), p.colour, p.at, (p.at[0] - at[0]).hypot(p.at[1] - at[1])))
            .collect();
        l.sort_by(|x, y| x.4.total_cmp(&y.4));
        let b = Chooser::new("fly to", "Fly to a place", 820.0, (236.0, 84.0), move |a, find| {
            let w = words_of(find);
            l.iter()
                .filter(|m| fits(&m.1, &w))
                .take(160)
                .map(|m| {
                    let (x, y) = (m.3[0], m.3[1]);
                    Cell {
                        key: id(("fly to", &m.0)),
                        title: m.1.clone(),
                        about: a.note_item(&m.0).label,
                        icon: "map-pin",
                        act: act(move |a| {
                            a.close(true);
                            a.with_view::<FlyPage, _>(|v, a| v.visit(a, x, y));
                        }),
                        ..Default::default()
                    }
                })
                .collect()
        })
        .about("The closest come first.")
        .filter("Find a place");
        a.open(b);
    }
    fn hours(&mut self, a: &mut App, at: R) {
        self.grab = false;
        let mut o = Options::new("Time of day", at);
        for (name, hour, icon) in TIMES {
            o.add(if (self.to_hour - hour).abs() < 0.6 { "check" } else { icon }, name, move |a| {
                a.with_view::<FlyPage, _>(|v, _| v.to_hour = hour);
            });
        }
        a.open(o);
    }
    fn more(&mut self, a: &mut App, at: R) {
        fn on(o: &mut Options, icon: &'static str, label: &str, f: impl Fn(&mut FlyPage, &mut App) + Copy + 'static) {
            o.add(icon, label, move |a| {
                a.with_view::<FlyPage, _>(|v, a| f(v, a));
            });
        }
        self.grab = false;
        let mut o = Options::new("Your land", at);
        on(&mut o, "map-pin", "Fly to a place…", |v, a| v.choose_place(a));
        on(&mut o, if self.walk { "bird" } else { "footprints" }, if self.walk { "Fly again" } else { "Walk on the ground" }, |v, a| {
            v.press(a, WALK)
        });
        on(&mut o, "sun", "Time of day…", |v, a| {
            let at = under_button(a, 2);
            v.hours(a, at);
        });
        on(&mut o, "rotate-ccw", "Back to the start", |v, a| v.again(a));
        o.gap();
        on(&mut o, "image-down", "Keep what you see as a picture", |v, a| v.picture(a));
        on(&mut o, "box", "Make a landscape for Blender", |v, a| v.blend(a));
        a.open(o);
    }
    fn again(&mut self, a: &mut App) {
        let Some(l) = self.land.clone() else { return };
        self.walk = false;
        self.way = None;
        self.speed = [0.0; 3];
        (self.at, self.to_turn, self.to_lift) = begin(&l);
        (self.turn, self.lift) = (self.to_turn, self.to_lift);
        a.sound(Sound::Back);
    }
    fn open_seen(&mut self, a: &mut App) -> bool {
        let Some(p) = self.seen.and_then(|i| self.places.get(i)) else { return false };
        let p = p.path.clone();
        self.grab = false;
        a.open_note(&p, None);
        true
    }
}
fn tinted(c: Colour, k: f32) -> Colour {
    [c[0], c[1], c[2], c[3] * k]
}
/// Where a menu opens that belongs to a button at the top.
fn under_button(a: &App, n: usize) -> R {
    a.ui.spot(id(("page button", n))).map_or_else(|| r(a.g.w / 2.0, a.g.h * 0.3, 1.0, 1.0), |s| s.r)
}
impl View for FlyPage {
    fn name(&self) -> &'static str {
        "flyover"
    }
    fn state(&self) -> String {
        if self.land.is_none() {
            return "no map".into();
        }
        format!(
            "at {:.0} {:.0}, {:.1} up, turned {:.0}, looks {:.0} up, {}, {} places, sees {}, {}hour {:.1}",
            self.at[0],
            self.at[1],
            self.at[2],
            self.turn.to_degrees().rem_euclid(360.0),
            self.lift.to_degrees(),
            if self.walk { "walks" } else { "flies" },
            self.places.len(),
            self.seen.and_then(|i| self.places.get(i)).map_or("-", |p| &p.name),
            if self.way.is_some() { "on its way, " } else { "" },
            self.hour
        )
    }
    fn flies(&self) -> bool {
        true
    }
    fn grabs(&self) -> bool {
        self.grab
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let walk = if self.walk { "Fly" } else { "Walk" };
        if a.pad.is_some() {
            return vec![
                (Cap::Text("L"), "Move"),
                (Cap::Text("R"), "Look"),
                (Cap::Text("L2 R2"), "Down, up"),
                (Cap::Text("R1"), "Faster"),
                (Cap::Tick, walk),
                (Cap::Search, "Places"),
                (Cap::Options, "More"),
                (Cap::Back, "Back"),
            ];
        }
        vec![
            (Cap::Text("W A S D"), "Move"),
            (Cap::Text("Mouse"), if self.grab { "Look" } else { "Click to look" }),
            (Cap::Text("Q E"), "Down, up"),
            (Cap::Text("Shift"), "Faster"),
            (Cap::Text("F"), walk),
            (Cap::Text("T"), "Time"),
            (Cap::Search, "Places"),
            (Cap::Back, if self.grab { "Free the mouse" } else { "Back" }),
        ]
    }
    fn turned(&mut self, a: &mut App, dx: f32, dy: f32) {
        let k = 0.0021 / a.dpi;
        self.look(dx * k, -dy * k);
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        // Higher and lower, or for someone who walks a step ahead.
        let on = if self.walk {
            if dy < 0.0 { AHEAD } else { BACK }
        } else if dy < 0.0 {
            UP
        } else {
            DOWN
        };
        self.pushed[on] = a.t + 0.14;
        self.pushed[on ^ 1] = 0.0;
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.ctrl || p.alt {
            return false;
        }
        let on = match p.key {
            Key::Up | Key::Char('w') => AHEAD,
            Key::Down | Key::Char('s') => BACK,
            Key::Char('a') => LEFT,
            Key::Char('d') => RIGHT,
            // On a controller these two are the buttons at the top, which mean other things here.
            Key::Char('e') | Key::Char('q') if p.pad => return true,
            Key::Space | Key::Char('e') | Key::PageUp => UP,
            Key::Char('q') | Key::PageDown => DOWN,
            Key::Left => TURN_LEFT,
            Key::Right => TURN_RIGHT,
            Key::Enter => {
                if !self.open_seen(a) && !p.pad {
                    self.press(a, 0);
                }
                return true;
            }
            Key::Char('f') | Key::Char('x') => {
                self.press(a, WALK);
                return true;
            }
            Key::Char('/') => {
                self.choose_place(a);
                return true;
            }
            Key::Char('t') => {
                // On to the next time of day.
                let n = TIMES.iter().position(|t| (t.1 - self.to_hour).abs() < 0.6).map_or(0, |n| (n + 1) % TIMES.len());
                self.to_hour = TIMES[n].1;
                a.sound(Sound::Tick);
                return true;
            }
            Key::Char('o') => {
                self.press(a, MORE);
                return true;
            }
            Key::Home => {
                self.again(a);
                return true;
            }
            _ => return false,
        };
        if !(p.pad && matches!(p.key, Key::PageUp | Key::PageDown)) {
            self.pushed[on] = a.t + if p.again { 0.12 } else { 0.22 };
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let k = 0.0021 / a.dpi;
        match m {
            Mouse::Down(x, y) if self.land.is_some() && (self.grab || a.ui.under(x, y).is_none()) => {
                self.drag = Some((x, y, a.t, 0.0));
                true
            }
            Mouse::Move(x, y) => {
                if let Some((px, py, _, far)) = &mut self.drag {
                    let (dx, dy) = (x - *px, y - *py);
                    (*px, *py) = (x, y);
                    *far += dx.hypot(dy);
                    // The land follows the hand, like a map you pull along.
                    self.look(-dx * k * 1.25, dy * k * 1.25);
                    return true;
                }
                self.touched = a.t;
                false
            }
            Mouse::Up(..) => {
                let Some((_, _, t, far)) = self.drag.take() else { return false };
                if far < 5.0 * a.dpi && a.t - t < 0.4 {
                    if self.grab {
                        self.open_seen(a);
                    } else {
                        self.grab = true;
                        self.touched = 0.0;
                    }
                }
                true
            }
            _ => false,
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.grab {
            self.grab = false;
            self.touched = a.t;
            return true;
        }
        false
    }
    fn leave(&mut self, a: &mut App) {
        a.g.ground_gone();
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 1.0, ..PAGE_LOOK }
    }
    fn changed(&mut self, a: &mut App) {
        self.pins(a);
    }
    fn draw(&mut self, a: &mut App) {
        if let Some(found) = self.loading.as_ref().and_then(|r| r.try_recv().ok()) {
            self.loading = None;
            if let Some(l) = found {
                self.take(a, l);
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
        let Some(land) = self.land.clone() else {
            let y = a.page_head("Fly over your map", "", vec![]);
            let t = if self.loading.is_some() {
                "Raising the land…"
            } else {
                "Your world has no map yet. Draw one in Map studio and press “Use as my map”."
            };
            a.g.text(t, edge, y, font(a.m(15.0, 20.0)).lines(3), (w - edge * 2.0).min(900.0 * u), QUIET);
            a.draw_hints(&[(Cap::Back, "Back")]);
            return;
        };
        if self.edits != a.edits {
            self.pins(a);
        }
        if !a.in_front || !a.top_view_is_drawn() {
            self.grab = false;
        }
        let dt = a.ui.dt.within(0.0, 0.05);
        let moves = self.step(a, dt);
        let turns = (self.to_hour - self.hour).abs() > 0.01;
        if turns {
            // Always onwards, as time does.
            let left = (self.to_hour - self.hour).rem_euclid(24.0);
            self.hour = (self.hour + (left * (1.0 - (-dt * 2.2).exp())).max(0.02).min(left)).rem_euclid(24.0);
        }
        if !a.ui.calm {
            self.time += dt;
        }
        // While it moves it has to be quick. Once it stands still, there's time to draw it finer.
        let goes = moves || turns;
        if a.os.window.is_invalid() {
            // (Tests draw without a graphics chip, where every point takes long.)
            self.sharp = if a.ui.fine { 1.0 } else { 0.25 };
        } else if goes {
            self.sharp = (self.sharp
                + if dt > 1.0 / 52.0 {
                    -0.04
                } else if dt < 1.0 / 85.0 {
                    0.01
                } else {
                    0.0
                })
            .within(0.45, 1.0);
        }
        let eye = self.eye();
        if !a.g.ground(&land, &eye, r(0.0, 0.0, w, h), self.sharp) {
            let y = a.page_head("Fly over your map", "", vec![]);
            a.g.text("The graphics chip couldn't draw it.", edge, y, font(a.m(15.0, 20.0)), w - edge * 2.0, QUIET);
            return;
        }
        if goes {
            a.ui.moving = true;
        } else if !a.ui.calm && a.in_front && !a.testing {
            a.ui.wake_at(a.t + 1.0 / 30.0);
        }

        // The title and the buttons make room while you're on your way.
        let quiet = (moves || self.grab) && a.t - self.touched > 1.1;
        let want = if quiet { 0.0 } else { 1.0 };
        self.head += (want - self.head) * (1.0 - (-dt * if quiet { 4.0 } else { 9.0 }).exp());
        if (want - self.head).abs() < 0.01 {
            self.head = want;
        } else {
            a.ui.moving = true;
        }
        // What the keys are on is the land itself.
        a.ui.put(&a.g, id("fly land"), r(w / 2.0, h / 2.0, 0.0, 0.0), Act::None);
        a.ui.fallback = id("fly land");
        if a.top_view_is_drawn() && a.ui.keys {
            a.ui.want = Some(id("fly land"));
        }
        self.draw_places(a, &land, &eye, dt);
        if self.head < 1.0 {
            self.draw_compass(a, 1.0 - self.head);
        }
        if self.head > 0.02 {
            a.g.save();
            a.g.fade(self.head);
            a.g.blend(
                r(0.0, 0.0, w, 250.0 * u),
                0.0,
                (0.0, 0.0),
                (0.0, 250.0 * u),
                &[(0.0, night(0.72)), (0.5, night(0.36)), (1.0, night(0.0))],
            );
            let time = TIMES.iter().min_by(|a, b| (a.1 - self.to_hour).abs().total_cmp(&(b.1 - self.to_hour).abs())).unwrap_or(&TIMES[0]);
            a.page_head(
                "Fly over your map",
                "",
                vec![
                    (Some("map-pin"), "Places".to_string(), Act::Tell(PLACES)),
                    (
                        Some(if self.walk { "bird" } else { "footprints" }),
                        if self.walk { "Fly" } else { "Walk" }.to_string(),
                        Act::Tell(WALK),
                    ),
                    (Some(time.2), time.0.to_string(), Act::Tell(HOURS)),
                    (Some("ellipsis"), String::new(), Act::Tell(MORE)),
                ],
            );
            a.g.restore();
        }
        self.draw_mini(a, &land);
        let low = self.head.max(0.0);
        if low > 0.02 {
            a.g.save();
            a.g.fade(low);
            a.g.blend(r(0.0, h - 120.0 * u, w, 120.0 * u), 0.0, (0.0, h), (0.0, h - 120.0 * u), &[(0.0, night(0.6)), (1.0, night(0.0))]);
            a.draw_hints(&self.hints(a));
            a.g.restore();
        }
        if self.grab {
            a.g.dot(w / 2.0, h / 2.0, 1.8 * u, white(0.7));
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            PLACES => self.choose_place(a),
            WALK => {
                self.walk = !self.walk;
                a.s.add("flew");
                self.way = None;
                if !self.walk {
                    self.pushed[UP] = a.t + 0.5;
                }
                a.sound(Sound::Tick);
            }
            HOURS => {
                let at = under_button(a, 2);
                self.hours(a, at);
            }
            MORE => {
                let at = under_button(a, 3);
                self.more(a, at);
            }
            MINI => {
                let ((x, y), b) = (a.ui.mouse(), self.mini);
                if let Some(l) = self.land.clone()
                    && b.has(x, y)
                {
                    self.visit(a, (x - b.x) / b.w * WIDE, (y - b.y) / b.h * l.tall());
                }
            }
            OPEN => {
                self.open_seen(a);
            }
            _ => {}
        }
    }
}
impl FlyPage {
    /// The names of the places, above where they are. What a mountain hides doesn't show.
    fn draw_places(&mut self, a: &mut App, land: &Ground, eye: &Eye, dt: f32) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let mut best: (f32, Option<usize>) = (0.34, None);
        let mut l: Vec<(usize, f32, f32, f32, f32)> = vec![];
        for i in 0..self.places.len() {
            let p = self.places[i].at;
            let top = [p[0], p[1], p[2] + 1.6];
            let far = ((p[0] - eye.at[0]).powi(2) + (p[1] - eye.at[1]).powi(2) + (p[2] - eye.at[2]).powi(2)).sqrt();
            let on = eye.shows(top, w, h).filter(|s| s.0 > -60.0 * u && s.0 < w + 60.0 * u && s.1 > 0.0 && s.1 < h);
            let want = if on.is_some() && self.free(land, top) { 1.0 } else { 0.0 };
            let shows = &mut self.places[i].shows;
            *shows += (want - *shows) * (1.0 - (-dt * 9.0).exp());
            if (want - *shows).abs() < 0.02 {
                *shows = want;
            } else {
                a.ui.moving = true;
            }
            let Some((x, y, _)) = on.filter(|_| *shows > 0.02) else { continue };
            let off = ((x - w / 2.0) / h).hypot((y - h / 2.0) / h);
            if want > 0.0 && off < best.0 && far < 420.0 {
                best = (off, Some(i));
            }
            l.push((i, x, y, far, *shows));
        }
        self.seen = best.1;
        // The furthest first, so near names lie over them. And where two would touch, the further one stays a dot.
        l.sort_by(|a, b| b.3.total_cmp(&a.3));
        let mut taken: Vec<R> = vec![];
        let size = a.m(13.0, 16.5);
        for &(i, x, y, far, shows) in l.iter().rev() {
            let p = &self.places[i];
            let on = self.seen == Some(i);
            // Under the title and the buttons there's no room for them.
            let free = 1.0 - self.head * ((240.0 * u - y) / (60.0 * u)).within(0.0, 1.0);
            let k = shows * (1.15 - far / 900.0).within(0.25, 1.0) * free;
            if k < 0.02 {
                continue;
            }
            let t = a.g.words(&p.name, font(size).weight(if on { 700 } else { 600 }), 340.0 * u);
            let b = r(x - t.w / 2.0 - 10.0 * u, y - 30.0 * u - t.h, t.w + 20.0 * u, t.h + 9.0 * u);
            a.g.line(x, y - 21.0 * u, x, y + 3.0 * u, 1.6 * u, white(0.55 * k));
            a.g.dot(x, y + 3.0 * u, 3.4 * u, tinted(p.colour, k));
            if !on && taken.iter().any(|o| o.meets(&b)) {
                continue;
            }
            a.g.block(b, b.h / 2.0, night(if on { 0.86 } else { 0.5 } * k));
            if on {
                a.g.frame(b, b.h / 2.0, 1.5 * u, tinted(p.colour, 0.9 * k));
            }
            a.g.say(&t, b.x + 10.0 * u, b.y + (b.h - t.h) / 2.0, white(k));
            taken.push(b.grow(3.0 * u));
        }
        // What it is, for the one you look at, once you're close.
        if let Some(i) = self.seen
            && let Some(&(_, _, _, far, shows)) = l.iter().find(|p| p.0 == i)
            && far < 130.0
        {
            let (p, k) = (&self.places[i], shows * (2.2 - far / 60.0).within(0.0, 1.0));
            let wide = (560.0 * u).min(w * 0.6);
            let name = a.g.words(&p.name, font(a.m(19.0, 26.0)).bold(), wide - 190.0 * u);
            let text = a.g.words(&p.about, font(a.m(13.5, 16.5)).lines(2), wide - 190.0 * u);
            let high = name.h + text.h + 42.0 * u;
            let b = r((w - wide) / 2.0, h - high - 84.0 * u, wide, high);
            a.g.save();
            a.g.fade(k);
            a.g.glass(b, 20.0 * u, night(0.66), 1.0);
            a.g.block(r(b.x + 20.0 * u, b.y + 20.0 * u, 4.0 * u, b.h - 40.0 * u), 2.0 * u, p.colour);
            a.g.say(&name, b.x + 38.0 * u, b.y + 18.0 * u, white(1.0));
            a.g.say(&text, b.x + 38.0 * u, b.y + 23.0 * u + name.h, QUIET);
            let bw = a.pill_width("Open", true).min(150.0 * u);
            a.small(
                id("fly open"),
                r(b.right() - bw - 20.0 * u, b.cy() - 20.0 * u, bw, 40.0 * u),
                "Open",
                Some("file-text"),
                true,
                Act::Tell(OPEN),
            );
            a.g.restore();
        }
    }
    /// Where you look, along the top.
    fn draw_compass(&self, a: &mut App, k: f32) {
        let (u, w) = (a.u, a.g.w);
        let (y, half) = (34.0 * u, 230.0 * u);
        for (i, name) in ["N", "NE", "E", "SE", "S", "SW", "W", "NW"].iter().enumerate() {
            let off = short(self.turn, i as f32 * std::f32::consts::FRAC_PI_4) / 1.1;
            if off.abs() < 1.0 {
                let big = i % 2 == 0;
                let t = a.g.words(name, font(a.m(13.0, if big { 19.0 } else { 14.0 })).weight(if big { 700 } else { 500 }), 90.0 * u);
                a.g.say(
                    &t,
                    w / 2.0 + off * half - t.w / 2.0,
                    y - t.h / 2.0,
                    white(k * (1.0 - off.abs().powi(2)) * if big { 0.95 } else { 0.6 }),
                );
            }
        }
        a.g.line(w / 2.0, y + 17.0 * u, w / 2.0, y + 24.0 * u, 2.0 * u, white(0.8 * k));
    }
    /// A small map with where you are. Press it to go somewhere.
    fn draw_mini(&mut self, a: &mut App, land: &Ground) {
        let (u, h, edge) = (a.u, a.g.h, a.edge());
        let mw = a.m(150.0, 236.0);
        let mh = mw * land.tall() / WIDE;
        let b = r(edge, h - mh - 36.0 * u, mw, mh);
        self.mini = b;
        a.g.block(b.grow(4.0 * u), 12.0 * u, night(0.55));
        let src = a.file_src(&a.v.map_picture().unwrap_or_default());
        if let Some(p) = a.pics.get(&src, Size::Card) {
            a.g.image(&p, b, 9.0 * u, 0.95, (0.5, 0.5));
        }
        let on = |x: f32, y: f32| (b.x + x / WIDE * b.w, b.y + y / land.tall() * b.h);
        for p in &self.places {
            let (x, y) = on(p.at[0], p.at[1]);
            a.g.dot(x, y, 2.2 * u, tinted(p.colour, 0.95));
        }
        let (x, y) = on(self.at[0], self.at[1]);
        for side in [-0.5f32, 0.5] {
            let (s, c) = (self.turn + side).sin_cos();
            a.g.line(x, y, x + s * 20.0 * u, y - c * 20.0 * u, 1.6 * u, white(0.75));
        }
        a.g.dot(x, y, 4.6 * u, night(0.8));
        a.g.dot(x, y, 3.4 * u, white(1.0));
        a.ui.put(&a.g, id("fly mini"), b, Act::Tell(MINI));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn picture() -> Px {
        let mut px = vec![];
        for x in 0..32 {
            // BGRA: blue sea on the left, grey rock on the right
            px.extend_from_slice(if x < 16 { &[180, 90, 20, 255] } else { &[150, 165, 175, 255] });
        }
        Px { px: px.iter().cycle().take(32 * 32 * 4).cloned().collect(), w: 32, h: 32 }
    }
    #[test]
    fn water_lies_flat_and_light_land_rises() {
        let px = picture();
        let l = Ground::new(1, 32, 32, px.px.clone(), land_of(&px), false);
        let (sea, rock) = (l.four(200.0, 800.0), l.four(1400.0, 800.0));
        assert!(sea[0] < 0.02 && sea[1] > 0.95, "{sea:?}");
        assert!(rock[0] > 0.2 && rock[1] < 0.05, "{rock:?}");
        assert!(l.high(1400.0, 800.0) > 5.0);
        assert!(script(Path::new("a.png"), Path::new("b.png"), Path::new("c.blend")).contains("save_as_mainfile(filepath='c.blend')"));
    }
    #[test]
    fn what_is_ahead_shows_in_the_middle() {
        let mut eye = Eye { at: [100.0, 100.0, 10.0], turn: 0.0, lift: 0.0, open: 0.6, time: 0.0, sky: Sky::at(12.0) };
        let (x, y, far) = eye.shows([100.0, 50.0, 10.0], 1600.0, 900.0).unwrap();
        assert!((x - 800.0).abs() < 0.1 && (y - 450.0).abs() < 0.1 && (far - 50.0).abs() < 0.01);
        // North is ahead, so east is on the right, and what's higher is further up.
        assert!(eye.shows([110.0, 50.0, 10.0], 1600.0, 900.0).unwrap().0 > 800.0);
        assert!(eye.shows([100.0, 50.0, 20.0], 1600.0, 900.0).unwrap().1 < 450.0);
        assert!(eye.shows([100.0, 150.0, 10.0], 1600.0, 900.0).is_none());
        eye.turn = std::f32::consts::FRAC_PI_2;
        assert!((eye.shows([150.0, 100.0, 10.0], 1600.0, 900.0).unwrap().0 - 800.0).abs() < 0.1);
    }
    #[test]
    fn the_light_goes_round_without_jumps() {
        let mut was = Sky::at(0.0);
        for i in 1..=2400 {
            let s = Sky::at(i as f32 / 100.0);
            let d = (0..3).map(|k| (s.sun[k] - was.sun[k]).abs() + (s.light[k] - was.light[k]).abs()).fold(0.0, f32::max);
            assert!(d < 0.06, "at {} it jumps by {d}", i as f32 / 100.0);
            assert!(s.sun[2] > 0.0);
            was = s;
        }
    }
    #[test]
    fn directions_take_the_short_way() {
        assert!((short(0.1, std::f32::consts::TAU - 0.1) + 0.2).abs() < 1e-5);
        assert!((short(-3.0, 3.0) + 0.2832).abs() < 1e-3);
    }
}
