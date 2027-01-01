//! Three helpers for painting: a ball or head under your lights, a mixer for skin under any light, and a figure to pose.
use super::*;
use crate::{app::*, gfx::*, ui::*};
use std::{rc::Rc, sync::mpsc};

pub const LIGHTS: [(&str, [u8; 3]); 9] = [
    ("Off", [0, 0, 0]),
    ("White", [255, 250, 240]),
    ("Grey", [165, 172, 184]),
    ("Red", [235, 56, 48]),
    ("Orange", [255, 148, 60]),
    ("Yellow", [255, 220, 110]),
    ("Green", [90, 220, 130]),
    ("Blue", [70, 120, 255]),
    ("Purple", [170, 90, 250]),
];
/// A named pair of lights: the first and the second, each a colour and where it comes from, in degrees round from the top.
pub const SETUPS: [(&str, [(usize, f32); 2]); 5] = [
    ("Grey left, red right", [(2, 290.0), (3, 75.0)]),
    ("Sunset", [(4, 300.0), (8, 100.0)]),
    ("Moonlight", [(7, 325.0), (2, 140.0)]),
    ("Neon", [(8, 270.0), (6, 90.0)]),
    ("Window", [(1, 315.0), (0, 90.0)]),
];

fn capsule(p: [f32; 3], a: [f32; 3], b: [f32; 3], r: f32) -> f32 {
    let pa: [f32; 3] = std::array::from_fn(|i| p[i] - a[i]);
    let ba: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let t = ((pa[0] * ba[0] + pa[1] * ba[1] + pa[2] * ba[2]) / (ba[0] * ba[0] + ba[1] * ba[1] + ba[2] * ba[2])).clamp(0.0, 1.0);
    (0..3).map(|i| (pa[i] - ba[i] * t).powi(2)).sum::<f32>().sqrt() - r
}
fn soft_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b * (1.0 - h) + a * h - k * h * (1.0 - h)
}
/// How far a point is from the shape: a ball, or a simple head with a jaw, a nose and eye sockets.
fn far(p: [f32; 3], head: bool) -> f32 {
    let len = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if !head {
        return len(p) - 0.82;
    }
    // y goes up, z towards you.
    let skull = (len([p[0] / 0.84, (p[1] - 0.14) / 0.93, p[2] / 0.9]) - 0.72) * 0.84;
    let jaw = capsule(p, [-0.14, -0.22, 0.2], [0.0, -0.56, 0.36], 0.24).min(capsule(p, [0.14, -0.22, 0.2], [0.0, -0.56, 0.36], 0.24));
    let mut d = soft_min(skull, jaw, 0.22);
    d = soft_min(d, capsule(p, [0.0, 0.1, 0.62], [0.0, -0.18, 0.8], 0.065), 0.07);
    for side in [-1.0, 1.0] {
        let eye = len([(p[0] - side * 0.23) * 0.8, p[1] - 0.1, p[2] - 0.71]) - 0.135;
        d = d.max(-eye);
        d = soft_min(d, len([p[0] - side * 0.22, p[1] - 0.1, p[2] - 0.52]) - 0.08, 0.02);
    }
    d = soft_min(d, capsule(p, [-0.13, -0.34, 0.62], [0.13, -0.34, 0.62], 0.05), 0.05);
    soft_min(d, capsule(p, [0.0, -0.5, -0.06], [0.0, -1.3, -0.1], 0.32), 0.12)
}
/// The shape under the two lights, on a dark ground.
pub fn lit(size: u32, head: bool, lights: [(usize, f32); 2], base: [u8; 3]) -> Art {
    let mut px = Vec::with_capacity((size * size * 4) as usize);
    let dirs = lights.map(|(_, deg)| {
        let (s, c) = deg.to_radians().sin_cos();
        let v = [s * 0.86, c * 0.86, 0.5];
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / l, v[1] / l, v[2] / l]
    });
    let tone = |v: u8| (v as f32 / 255.0).powf(2.2);
    let albedo = [tone(base[0]), tone(base[1]), tone(base[2])];
    for y in 0..size {
        for x in 0..size {
            let (u, v) = ((x as f32 + 0.5) / size as f32 * 2.4 - 1.2, 1.2 - (y as f32 + 0.5) / size as f32 * 2.4);
            let mut z = 2.0;
            let mut hit = None;
            for _ in 0..48 {
                let d = far([u, v, z], head);
                if d < 0.002 {
                    hit = Some([u, v, z]);
                    break;
                }
                z -= d;
                if z < -1.5 {
                    break;
                }
            }
            let ground = [0.012, 0.012, 0.018];
            let c = match hit {
                None => ground,
                Some(p) => {
                    let e = 0.004;
                    let n: [f32; 3] = std::array::from_fn(|i| {
                        let mut a = p;
                        let mut b = p;
                        a[i] += e;
                        b[i] -= e;
                        far(a, head) - far(b, head)
                    });
                    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
                    let n = [n[0] / l, n[1] / l, n[2] / l];
                    // Where the light can't get, because something is in front of it.
                    let shade = |d: [f32; 3]| {
                        let mut t = 0.03;
                        let mut k: f32 = 1.0;
                        for _ in 0..20 {
                            let h = far([p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t], head);
                            k = k.min(10.0 * h / t);
                            if k <= 0.0 || t > 1.6 {
                                break;
                            }
                            t += h.clamp(0.02, 0.2);
                        }
                        k.clamp(0.0, 1.0)
                    };
                    let mut sum = [albedo[0] * 0.018, albedo[1] * 0.018, albedo[2] * 0.026];
                    for (which, d) in lights.iter().zip(dirs) {
                        let colour = LIGHTS[which.0.min(LIGHTS.len() - 1)].1;
                        if which.0 == 0 {
                            continue;
                        }
                        let facing = (n[0] * d[0] + n[1] * d[1] + n[2] * d[2]).max(0.0);
                        let mirror = (2.0 * facing * n[2] - d[2]).max(0.0).powi(18) * 0.12;
                        let s = if facing > 0.0 { shade(d) } else { 0.0 };
                        for i in 0..3 {
                            sum[i] += tone(colour[i]) * (albedo[i] * facing + mirror * facing.min(1.0)) * s;
                        }
                    }
                    sum
                }
            };
            px.extend(c.map(|v: f32| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8));
            px.push(255);
        }
    }
    Art { w: size, h: size, px }
}

pub const SKINS: [(&str, [u8; 3]); 6] = [
    ("Porcelain", [244, 214, 196]),
    ("Fair", [230, 188, 162]),
    ("Olive", [198, 154, 116]),
    ("Tan", [172, 120, 86]),
    ("Brown", [126, 82, 58]),
    ("Deep", [82, 52, 40]),
];
/// The tones to paint skin with under a light: from the highlight to the light thrown back into the shadow.
pub fn skin_tones(skin: [u8; 3], light: [u8; 3]) -> [(&'static str, [u8; 3]); 6] {
    let lin = |v: u8| (v as f32 / 255.0).powf(2.2);
    let (s, l) = (skin.map(lin), light.map(lin));
    let out = |c: [f32; 3]| c.map(|v| (v.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0 + 0.5) as u8);
    // The shade is lit by a dim light of the opposite cast, and blood warms the line between light and shade.
    let cool = [0.5 * (1.0 - l[0]) + 0.35, 0.5 * (1.0 - l[1]) + 0.35, 0.5 * (1.0 - l[2]) + 0.45];
    let mix = |a: [f32; 3], b: [f32; 3], t: f32| -> [f32; 3] { std::array::from_fn(|i| a[i] * (1.0 - t) + b[i] * t) };
    let full: [f32; 3] = std::array::from_fn(|i| s[i] * l[i]);
    let shadow: [f32; 3] = std::array::from_fn(|i| s[i] * cool[i] * 0.22);
    let edge: [f32; 3] = [full[0] * 0.5 + 0.035, full[1] * 0.3, full[2] * 0.25];
    [
        ("Highlight", out(mix(full, l, 0.28))),
        ("Light", out(full)),
        ("Middle", out(mix(full, shadow, 0.35))),
        ("Turning edge", out(mix(edge, shadow, 0.2))),
        ("Shadow", out(shadow)),
        ("Thrown back", out(std::array::from_fn(|i| shadow[i] * 1.5 + s[i] * l[i] * 0.06))),
    ]
}

/// The joints of the figure, and what each hangs from.
pub const JOINTS: [(&str, usize, f32); 15] = [
    ("hips", 0, 0.0),
    ("chest", 0, 0.24),
    ("neck", 1, 0.08),
    ("head", 2, 0.11),
    ("left shoulder", 1, 0.11),
    ("left elbow", 4, 0.17),
    ("left hand", 5, 0.16),
    ("right shoulder", 1, 0.11),
    ("right elbow", 7, 0.17),
    ("right hand", 8, 0.16),
    ("left hip", 0, 0.08),
    ("left knee", 10, 0.24),
    ("left foot", 11, 0.23),
    ("right hip", 0, 0.08),
    ("right knee", 13, 0.24),
];
const FEET: usize = 15;
/// Directions of each bone, in degrees, 0 pointing down and turning to the right.
pub const POSES: [(&str, [f32; 16]); 4] = [
    ("Stand", [0., 180., 180., 180., 262., 8., 4., 98., -8., -4., 270., 3., 2., 90., -3., -2.]),
    ("Walk", [0., 176., 178., 180., 260., -28., -8., 100., 30., 62., 270., 26., 14., 90., -24., -44.]),
    ("Sit", [0., 172., 176., 180., 262., 18., 70., 98., -18., -70., 270., 86., 4., 90., 78., -6.]),
    ("Reach", [0., 196., 190., 184., 285., 160., 166., 112., 20., 34., 272., 14., 6., 92., -10., -4.]),
];
/// Where every joint is, in a space one unit high.
pub fn joints(angles: &[f32; 16]) -> [(f32, f32); 16] {
    let mut at = [(0.5f32, 0.49f32); 16];
    for i in 1..16 {
        let (from, long) = if i == FEET { (14, 0.23) } else { (JOINTS[i].1, JOINTS[i].2) };
        let (s, c) = angles[i].to_radians().sin_cos();
        at[i] = (at[from].0 + s * long, at[from].1 + c * long);
    }
    at
}
fn parent(i: usize) -> usize {
    if i == FEET { 14 } else { JOINTS[i].1 }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Which {
    Ball,
    Skin,
    Pose,
}
const STEP: u32 = 10;
const KEEP: u32 = 2;
const HEAD: u32 = 3;
const LEFT_NEXT: u32 = 4;
const RIGHT_NEXT: u32 = 5;
const COPY: u32 = 100;

pub struct LightPage {
    which: Which,
    head: bool,
    lights: [(usize, f32); 2],
    skin: usize,
    light: usize,
    angles: [f32; 16],
    art: Option<Art>,
    pic: Option<Rc<Pic>>,
    /// The painting asked for, and what it was asked with.
    working: Option<mpsc::Receiver<(Art, u64)>>,
    asked: u64,
    frame: R,
    held: Option<usize>,
}
impl LightPage {
    pub fn new(which: Which) -> LightPage {
        LightPage {
            which,
            head: which == Which::Ball,
            lights: SETUPS[0].1,
            skin: 2,
            light: 1,
            angles: POSES[0].1,
            art: None,
            pic: None,
            working: None,
            asked: 0,
            frame: R::default(),
            held: None,
        }
    }
    fn want(&self) -> u64 {
        id((
            "lit",
            self.head,
            self.lights[0].0,
            self.lights[0].1 as i32,
            self.lights[1].0,
            self.lights[1].1 as i32,
            self.skin,
            self.light,
            self.which == Which::Skin,
        ))
    }
    /// Paints the ball again when something changed, away from the screen.
    fn paint(&mut self, a: &mut App) {
        if self.which == Which::Pose {
            return;
        }
        if let Some((art, what)) = self.working.as_ref().and_then(|r| r.try_recv().ok()) {
            self.working = None;
            self.pic = at_once(&a.g, &pixels_of(&art));
            self.art = Some(art);
            self.asked = what;
        }
        let want = self.want();
        if self.working.is_some() || self.asked == want {
            return;
        }
        let (size, head, mut lights, base) = match self.which {
            Which::Skin => (300, true, [(self.light, 300.0), (2, 110.0)], SKINS[self.skin].1),
            _ => (420, self.head, self.lights, [205, 198, 190]),
        };
        if self.which == Which::Skin && lights[0].0 == 0 {
            lights[0].0 = 1;
        }
        if a.testing {
            let art = lit(size, head, lights, base);
            self.pic = at_once(&a.g, &pixels_of(&art));
            self.art = Some(art);
            self.asked = want;
            return;
        }
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send((lit(size, head, lights, base), want));
            wake();
        });
        self.working = Some(got);
    }
    fn chips(a: &mut App, y: f32, items: &[(String, bool, u32)]) -> f32 {
        let (u, edge, w) = (a.u, a.edge(), a.g.w);
        let high = a.m(32.0, 46.0);
        let (mut x, mut y) = (edge, y);
        for (label, on, n) in items {
            let bw = a.pill_width(label, false);
            if x + bw > w - edge {
                (x, y) = (edge, y + high + 8.0 * u);
            }
            a.small(id(("light chip", *n)), r(x, y, bw, high), label, None, *on, Act::Tell(*n));
            x += bw + 8.0 * u;
        }
        y + high + 10.0 * u
    }
    fn draw_figure(&self, a: &mut App, f: R) {
        a.g.block(f, 16.0 * a.u, rgba(34, 33, 40, 1.0));
        let k = f.h;
        let at = |p: (f32, f32)| (f.cx() + (p.0 - 0.5) * k, f.y + p.1 * k);
        let j = joints(&self.angles);
        // Light from the upper left: a shadow stroke, then a lighter one a little towards the light.
        let bone = |a: &mut App, p: (f32, f32), q: (f32, f32), wide: f32| {
            let o = wide * 0.16;
            a.g.line(p.0, p.1, q.0, q.1, wide, rgba(112, 108, 122, 1.0));
            a.g.line(p.0 - o, p.1 - o, q.0 - o, q.1 - o, wide * 0.62, rgba(176, 172, 186, 1.0));
        };
        let thick = |i: usize| match i {
            1 => 0.085,
            5 | 8 => 0.038,
            6 | 9 => 0.03,
            11 | 14 => 0.058,
            12 | FEET => 0.042,
            2 => 0.034,
            3 => 0.02,
            _ => 0.05,
        } * k;
        for i in 1..16 {
            bone(a, at(j[parent(i)]), at(j[i]), thick(i));
        }
        let head = at(j[3]);
        a.g.dot(head.0, head.1, 0.058 * k, rgba(112, 108, 122, 1.0));
        a.g.dot(head.0 - 0.012 * k, head.1 - 0.012 * k, 0.04 * k, rgba(176, 172, 186, 1.0));
        for i in 1..16 {
            let p = at(j[i]);
            let on = self.held == Some(i);
            a.g.dot(p.0, p.1, 0.01 * k, if on { accent(1.0) } else { white(0.75) });
        }
    }
}
impl View for LightPage {
    fn name(&self) -> &'static str {
        match self.which {
            Which::Ball => "lightball",
            Which::Skin => "skin",
            Which::Pose => "pose",
        }
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match self.which {
            Which::Ball => format!(
                "{} with {} and {}",
                if self.head { "head" } else { "ball" },
                LIGHTS[self.lights[0].0].0,
                LIGHTS[self.lights[1].0].0
            ),
            Which::Skin => format!("{} skin under {}", SKINS[self.skin].0, LIGHTS[self.light].0),
            Which::Pose => format!("figure, right hand at {:.2} {:.2}", joints(&self.angles)[9].0, joints(&self.angles)[9].1),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        match self.which {
            Which::Ball => vec![(Cap::Text("← →"), "Turn the first light"), (Cap::Back, "Back")],
            Which::Skin => vec![(Cap::Open, "Copy a tone"), (Cap::Back, "Back")],
            Which::Pose => vec![(Cap::Text("Drag"), "Move a joint"), (Cap::Back, "Back")],
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.which == Which::Ball && matches!(p.key, Key::Left | Key::Right) && p.plain() && !p.pad {
            self.lights[0].1 = (self.lights[0].1 + if p.key == Key::Right { 15.0 } else { -15.0 }).rem_euclid(360.0);
            a.sound(crate::sounds::Sound::Tick);
            return true;
        }
        false
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, _a: &mut App, m: Mouse) -> bool {
        let f = self.frame;
        let inside = |x: f32, y: f32| x >= f.x && x <= f.right() && y >= f.y && y <= f.bottom();
        match (self.which, m) {
            (Which::Pose, Mouse::Down(x, y)) if inside(x, y) => {
                let j = joints(&self.angles);
                let d = |i: &usize| (f.cx() + (j[*i].0 - 0.5) * f.h - x).hypot(f.y + j[*i].1 * f.h - y);
                self.held = (1..16).min_by(|a, b| d(a).total_cmp(&d(b))).filter(|i| d(i) < f.h * 0.08);
                self.held.is_some()
            }
            (Which::Pose, Mouse::Move(x, y)) if self.held.is_some() => {
                let i = self.held.unwrap();
                let from = joints(&self.angles)[parent(i)];
                let (dx, dy) = ((x - f.cx()) / f.h + 0.5 - from.0, (y - f.y) / f.h - from.1);
                let new = dx.atan2(dy).to_degrees();
                let turn = new - self.angles[i];
                // What hangs from it turns along.
                for k in i..16 {
                    let mut p = k;
                    while p != 0 && p != i {
                        p = parent(p);
                    }
                    if p == i {
                        self.angles[k] += turn;
                    }
                }
                true
            }
            (Which::Ball, Mouse::Down(x, y)) if inside(x, y) => {
                self.held = Some(0);
                self.lights[0].1 = (x - f.cx()).atan2(f.cy() - y).to_degrees().rem_euclid(360.0);
                true
            }
            (Which::Ball, Mouse::Move(x, y)) if self.held.is_some() => {
                self.lights[0].1 = ((x - f.cx()).atan2(f.cy() - y).to_degrees().rem_euclid(360.0) / 5.0).round() * 5.0;
                true
            }
            (_, Mouse::Up(..)) => self.held.take().is_some(),
            _ => false,
        }
    }
    fn draw(&mut self, a: &mut App) {
        self.paint(a);
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let (title, about) = match self.which {
            Which::Ball => ("Light ball", "Drag on the picture to move the first light."),
            Which::Skin => ("Skin mixer", "Light, middle and shadow tones under any light. Press one to copy it."),
            Which::Pose => ("Pose doll", "Drag a joint. Float it over your painting with Ctrl+P."),
        };
        let keep = (Some("save"), "Keep".to_string(), Act::Tell(KEEP));
        let y = a.page_head(title, "", vec![keep]);
        a.ui.fallback = id(("page button", 0));
        a.g.text(about, edge, y, font(a.m(13.0, 18.0)), w - edge * 2.0, QUIET);
        let mut y = y + a.m(26.0, 36.0);
        a.ui.row = 3;
        match self.which {
            Which::Ball => {
                let mut l: Vec<(String, bool, u32)> =
                    SETUPS.iter().enumerate().map(|(i, s)| (s.0.to_string(), self.lights == s.1, STEP + i as u32)).collect();
                y = Self::chips(a, y, &l);
                a.ui.row = 4;
                l = vec![
                    (format!("First light: {}", LIGHTS[self.lights[0].0].0), false, LEFT_NEXT),
                    (format!("Second light: {}", LIGHTS[self.lights[1].0].0), false, RIGHT_NEXT),
                    ((if self.head { "Head" } else { "Ball" }).to_string(), false, HEAD),
                ];
                y = Self::chips(a, y, &l);
            }
            Which::Skin => {
                let l: Vec<_> = SKINS.iter().enumerate().map(|(i, s)| (s.0.to_string(), i == self.skin, STEP + i as u32)).collect();
                y = Self::chips(a, y, &l);
                a.ui.row = 4;
                let l: Vec<_> = LIGHTS
                    .iter()
                    .enumerate()
                    .skip(1)
                    .map(|(i, s)| (format!("{} light", s.0), i == self.light, STEP + 20 + i as u32))
                    .collect();
                y = Self::chips(a, y, &l);
            }
            Which::Pose => {
                let l: Vec<_> = POSES.iter().enumerate().map(|(i, s)| (s.0.to_string(), self.angles == s.1, STEP + i as u32)).collect();
                y = Self::chips(a, y, &l);
            }
        }
        let room = (h - y - 70.0 * u).max(140.0 * u);
        match self.which {
            Which::Pose => {
                self.frame = r(edge, y, (w - edge * 2.0).min(room * 1.3), room);
                self.draw_figure(a, self.frame);
            }
            Which::Ball => {
                let side = room.min(w - edge * 2.0);
                self.frame = r((w - side) / 2.0, y, side, side);
                match &self.pic {
                    Some(p) => a.g.image(p, self.frame, 16.0 * u, 1.0, (0.5, 0.5)),
                    None => a.g.block(self.frame, 16.0 * u, night(0.5)),
                }
            }
            Which::Skin => {
                let side = room.min((w - edge * 2.0) * 0.4);
                self.frame = r(edge, y, side, side);
                if let Some(p) = &self.pic {
                    a.g.image(p, self.frame, 16.0 * u, 1.0, (0.5, 0.5));
                }
                let tones = skin_tones(SKINS[self.skin].1, LIGHTS[self.light.max(1)].1);
                let x = edge + side + 24.0 * u;
                let cw = ((w - edge - x - 2.0 * 12.0 * u) / 3.0).max(80.0 * u);
                let ch = (side - 12.0 * u) / 2.0;
                a.ui.row = 5;
                for (i, (name, c)) in tones.iter().enumerate() {
                    let b = r(x + (i % 3) as f32 * (cw + 12.0 * u), y + (i / 3) as f32 * (ch + 12.0 * u), cw, ch);
                    let key = id(("tone", i));
                    a.ui.row = 5 + (i / 3) as u32;
                    a.ui.put(&a.g, key, b, Act::Tell(COPY + i as u32));
                    a.g.block(b, 14.0 * u, rgba(c[0], c[1], c[2], 1.0));
                    let dark = flat::lum(&[c[0], c[1], c[2]]) > 140.0;
                    let ink = if dark { night(0.9) } else { white(0.95) };
                    a.g.text(name, b.x + 12.0 * u, b.bottom() - a.m(40.0, 54.0), font(a.m(13.0, 18.0)).weight(700), cw, ink);
                    let hex = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
                    a.g.text(&hex, b.x + 12.0 * u, b.bottom() - a.m(22.0, 30.0), font(a.m(12.0, 16.0)), cw, ink);
                    a.ring(key, b, 14.0 * u);
                }
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        a.sound(crate::sounds::Sound::Tick);
        match (self.which, n) {
            (_, HEAD) => self.head = !self.head,
            (_, LEFT_NEXT) => self.lights[0].0 = (self.lights[0].0 + 1) % LIGHTS.len(),
            (_, RIGHT_NEXT) => self.lights[1].0 = (self.lights[1].0 + 1) % LIGHTS.len(),
            (Which::Skin, n) if n >= COPY => {
                let c = skin_tones(SKINS[self.skin].1, LIGHTS[self.light.max(1)].1)[(n - COPY) as usize % 6].1;
                let t = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
                a.copy_text(&t, "Copied");
            }
            (Which::Ball, n) if n >= STEP => self.lights = SETUPS[(n - STEP) as usize % SETUPS.len()].1,
            (Which::Skin, n) if n >= STEP + 20 => self.light = (n - STEP - 20) as usize % LIGHTS.len(),
            (Which::Skin, n) if n >= STEP => self.skin = (n - STEP) as usize % SKINS.len(),
            (Which::Pose, n) if n >= STEP => self.angles = POSES[(n - STEP) as usize % POSES.len()].1,
            (_, KEEP) => {
                let art = match self.which {
                    Which::Pose => Some(figure_art(&self.angles)),
                    _ => self.art.clone(),
                };
                if let Some(art) = art
                    && let Some(p) = save_art(a, "Painting helpers", self.name(), &art)
                {
                    kept(a, &p);
                }
            }
            _ => {}
        }
    }
}
/// The figure as a picture, to trace over.
pub fn figure_art(angles: &[f32; 16]) -> Art {
    let (w, h) = (900u32, 1100u32);
    let mut px = tiny_skia::Pixmap::new(w, h).unwrap();
    px.fill(tiny_skia::Color::WHITE);
    let j = joints(angles);
    let at = |p: (f32, f32)| (w as f32 / 2.0 + (p.0 - 0.5) * h as f32, p.1 * h as f32);
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(60, 60, 70, 255);
    paint.anti_alias = true;
    let stroke = tiny_skia::Stroke { width: 14.0, line_cap: tiny_skia::LineCap::Round, ..Default::default() };
    for i in 1..16 {
        let (p, q) = (at(j[parent(i)]), at(j[i]));
        let mut l = tiny_skia::PathBuilder::new();
        l.move_to(p.0, p.1);
        l.line_to(q.0, q.1);
        if let Some(path) = l.finish() {
            px.stroke_path(&path, &paint, &stroke, tiny_skia::Transform::identity(), None);
        }
    }
    let head = at(j[3]);
    if let Some(c) = tiny_skia::PathBuilder::from_circle(head.0, head.1, 0.058 * h as f32) {
        px.fill_path(&c, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
    }
    Art { w, h, px: px.take() }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_light_comes_from_the_side_you_said() {
        let a = lit(60, false, [(1, 270.0), (0, 0.0)], [200, 200, 200]);
        let at = |x: usize| flat::lum(&a.px[(30 * 60 + x) * 4..]);
        assert!(at(16) > at(44) + 40.0, "{} {}", at(16), at(44));
    }
    #[test]
    fn skin_goes_from_light_to_dark() {
        let t = skin_tones(SKINS[2].1, [255, 250, 240]);
        assert!(flat::lum(&t[0].1) > flat::lum(&t[1].1) && flat::lum(&t[1].1) > flat::lum(&t[4].1));
    }
    #[test]
    fn the_figure_keeps_its_bones() {
        let a = joints(&POSES[1].1);
        for i in 1..16 {
            let (x, y) = (a[i].0 - a[parent(i)].0, a[i].1 - a[parent(i)].1);
            let long = if i == FEET { 0.23 } else { JOINTS[i].2 };
            assert!((x.hypot(y) - long).abs() < 1e-4);
        }
    }
}
