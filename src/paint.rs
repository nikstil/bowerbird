//! Artwork for everything without a picture, painted from its name: the same name always gives the same painting.
//! The same painters as the menu inside Obsidian, so nothing you know looks different. Only used on worker threads.
use crate::base::Within;
use std::f64::consts::PI;
use tiny_skia::*;

pub type Rgb = [u8; 3];
pub type Palette = [Rgb; 4];
type Ink = (Rgb, f64);

const fn hex(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}
const fn set(a: u32, b: u32, c: u32, d: u32) -> Palette {
    [hex(a), hex(b), hex(c), hex(d)]
}
const WHITE: Rgb = [255, 255, 255];
const TURN: f64 = 6.2832;

/// From darkest to lightest, then the accent.
pub const PALETTES: [Palette; 12] = [
    set(0x06131c, 0x0e3a4d, 0x4a9aa6, 0xf4bd7a), // teal and amber
    set(0x070d22, 0x1c3c80, 0x6a9be4, 0xffd0ac), // blue and peach
    set(0x08140f, 0x1c4a39, 0x74b586, 0xf2e3a6), // forest
    set(0x18090e, 0x74202f, 0xe2705e, 0xffd9b0), // crimson
    set(0x0b1216, 0x2f4e5c, 0x93bcc4, 0xf8f1e2), // slate
    set(0x150d06, 0x6d4216, 0xe2a04c, 0xffecc6), // bronze
    set(0x0d0b1c, 0x3a2f6e, 0x9086d8, 0xffc2c9), // dusk
    set(0x04161a, 0x0b5a5e, 0x3fc1b0, 0xeaf7c8), // lagoon
    set(0x170b14, 0x6a2450, 0xdc6f9f, 0xffdcc4), // berry
    set(0x0f1108, 0x474d1c, 0xb0b45c, 0xfbe9c0), // olive
    set(0x180c07, 0x7a3520, 0xee8a5e, 0xffe6c4), // coral
    set(0x06111b, 0x235a82, 0x8accec, 0xfdf3e7), // ice
];
/// A colour or place word in a name picks a matching palette. The second list also counts inside a longer word that starts with it.
const WORDS: [(&[&str], &[&str], usize); 9] = [
    (&["red"], &["crimson", "scarlet", "ruby", "blood", "fire", "flame", "ember"], 3),
    (&["ice"], &["icy", "frost", "frozen", "snow", "winter", "glacier"], 11),
    (&["wood", "woods"], &["forest", "emerald", "green", "grove", "moss", "jungle", "garden"], 2),
    (&["sea", "seas"], &["ocean", "lake", "river", "island", "harbour", "harbor", "tide", "coral", "reef"], 7),
    (&["sand", "sands", "sun"], &["desert", "gold", "amber", "bronze", "dune", "copper"], 5),
    (&[], &["shadow", "night", "dream", "moon", "violet", "ghost", "void"], 6),
    (&[], &["silver", "steel", "iron", "stone", "storm", "fog", "mist"], 4),
    (&[], &["blue", "sky", "cloud"], 1),
    (&[], &["rose", "pink", "blossom", "velvet", "wine"], 8),
];
pub fn palette_for(name: &str) -> usize {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|w| !w.is_empty()).collect();
    WORDS
        .iter()
        .find(|(whole, start, _)| words.iter().any(|w| whole.contains(w) || start.iter().any(|s| w.starts_with(s))))
        .map_or(seed_of(name) as usize % PALETTES.len(), |w| w.2)
}
pub fn seed_of(text: &str) -> u32 {
    text.chars().fold(2166136261u32, |h, c| (h ^ c as u32).wrapping_mul(16777619))
}

/// The same row of numbers for the same start.
pub struct Rand(i32);
impl Rand {
    pub fn new(seed: u32) -> Self {
        Rand(seed as i32)
    }
    pub fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b79f5);
        let s = self.0;
        let mut t = (s ^ ((s as u32) >> 15) as i32).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ ((t as u32) >> 7) as i32).wrapping_mul(61 | t)) ^ t;
        ((t ^ ((t as u32) >> 14) as i32) as u32) as f64 / 4294967296.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() * n as f64) as usize
    }
}
struct Noise(Vec<f64>);
impl Noise {
    fn new(rand: &mut Rand) -> Self {
        Noise((0..512).map(|_| rand.next()).collect())
    }
    fn at(&self, x: f64) -> f64 {
        let i = x.floor();
        let f = x - i;
        let s = f * f * (3.0 - 2.0 * f);
        let i = i as i64;
        self.0[(i & 511) as usize] * (1.0 - s) + self.0[((i + 1) & 511) as usize] * s
    }
}

pub fn blend(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f64 * (1.0 - t) + b[i] as f64 * t + 0.5).floor().within(0.0, 255.0) as u8)
}
fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}
fn step(a: f64, b: f64, v: f64) -> f64 {
    let t = ((v - a) / (b - a)).within(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn floats(c: Rgb) -> [f64; 3] {
    c.map(|v| v as f64)
}

/// A sheet to paint on, with the few commands the painters need.
struct Sheet {
    px: Pixmap,
    w: f64,
    h: f64,
    mode: BlendMode,
}
type Line = PathBuilder;
impl Sheet {
    fn colour((c, a): Ink) -> Color {
        Color::from_rgba(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, a.within(0.0, 1.0) as f32).unwrap()
    }
    fn plain(c: Rgb) -> Shader<'static> {
        Shader::SolidColor(Self::colour((c, 1.0)))
    }
    fn stops(list: &[(f64, Ink)]) -> Vec<GradientStop> {
        list.iter().map(|(at, c)| GradientStop::new(*at as f32, Self::colour(*c))).collect()
    }
    fn plain_ink(c: Rgb, a: f64) -> Shader<'static> {
        Shader::SolidColor(Sheet::colour((c, a)))
    }
    fn linear(x0: f64, y0: f64, x1: f64, y1: f64, list: &[(f64, Ink)]) -> Shader<'static> {
        LinearGradient::new(
            Point::from_xy(x0 as f32, y0 as f32),
            Point::from_xy(x1 as f32, y1 as f32),
            Self::stops(list),
            SpreadMode::Pad,
            Transform::identity(),
        )
        .unwrap_or(Self::plain(list[0].1.0))
    }
    fn radial(x: f64, y: f64, r0: f64, r1: f64, list: &[(f64, Ink)]) -> Shader<'static> {
        let c = Point::from_xy(x as f32, y as f32);
        RadialGradient::new(c, r0 as f32, c, r1 as f32, Self::stops(list), SpreadMode::Pad, Transform::identity())
            .unwrap_or(Self::plain(list[0].1.0))
    }
    fn paint<'a>(&self, shader: Shader<'a>, smooth: bool) -> Paint<'a> {
        Paint { shader, blend_mode: self.mode, anti_alias: smooth, force_hq_pipeline: false, ..Default::default() }
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, shader: Shader) {
        if let Some(r) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
            let p = self.paint(shader, true);
            self.px.fill_rect(r, &p, Transform::identity(), None);
        }
    }
    fn all(&mut self, shader: Shader) {
        let (w, h) = (self.w, self.h);
        self.rect(0.0, 0.0, w, h, shader);
    }
    fn fill(&mut self, line: Line, shader: Shader) {
        if let Some(path) = line.finish() {
            self.fill_path(&path, shader);
        }
    }
    fn fill_path(&mut self, path: &Path, shader: Shader) {
        let p = self.paint(shader, true);
        self.px.fill_path(path, &p, FillRule::Winding, Transform::identity(), None);
    }
    fn stroke(&mut self, line: Line, width: f64, round: bool, shader: Shader) {
        if let Some(path) = line.finish() {
            self.stroke_path(&path, width, round, shader);
        }
    }
    fn stroke_path(&mut self, path: &Path, width: f64, round: bool, shader: Shader) {
        let p = self.paint(shader, true);
        let (line_cap, line_join) = if round { (LineCap::Round, LineJoin::Round) } else { (LineCap::Butt, LineJoin::Miter) };
        self.px.stroke_path(
            path,
            &p,
            &Stroke { width: width as f32, line_cap, line_join, ..Default::default() },
            Transform::identity(),
            None,
        );
    }
    fn disc(&mut self, x: f64, y: f64, r: f64, shader: Shader) {
        if let Some(path) = PathBuilder::from_circle(x as f32, y as f32, r as f32) {
            self.fill_path(&path, shader);
        }
    }
    fn circle(&mut self, x: f64, y: f64, r: f64, width: f64, shader: Shader) {
        if let Some(path) = PathBuilder::from_circle(x as f32, y as f32, r as f32) {
            self.stroke_path(&path, width, false, shader);
        }
    }
    /// Works out an area point by point: at gives [red, green, blue, how solid] for a place from 0 to 1.
    fn points(&mut self, top: f64, tall: f64, at: impl Fn(f64, f64) -> [f64; 4] + Sync) {
        let (w, y0, y1) = (self.w as usize, top.round().max(0.0) as usize, ((top + tall).round() as usize).min(self.h as usize));
        rows(&mut self.px.data_mut()[y0 * w * 4..y1 * w * 4], w * 4, |j, row| {
            for (i, p) in row.chunks_exact_mut(4).enumerate() {
                let c = at((i as f64 + 0.5) / w as f64, (j as f64 + 0.5) / tall);
                let a = c[3].within(0.0, 1.0);
                for k in 0..3 {
                    p[k] = (c[k].within(0.0, 255.0) * a + p[k] as f64 * (1.0 - a) + 0.5) as u8;
                }
            }
        });
    }
}
fn to(l: &mut Line, x: f64, y: f64) {
    if l.is_empty() { l.move_to(x as f32, y as f32) } else { l.line_to(x as f32, y as f32) }
}
fn shape(points: &[(f64, f64)]) -> Line {
    let mut l = Line::new();
    for p in points {
        to(&mut l, p.0, p.1);
    }
    l.close();
    l
}
fn arc(x: f64, y: f64, r: f64, from: f64, long: f64) -> Line {
    let n = (long.abs() / (PI / 2.0)).ceil().max(1.0) as usize;
    let part = long / n as f64;
    let k = 4.0 / 3.0 * (part / 4.0).tan() * r;
    let mut l = Line::new();
    for i in 0..n {
        let (a, b) = (from + part * i as f64, from + part * (i + 1) as f64);
        let ((sa, ca), (sb, cb)) = (a.sin_cos(), b.sin_cos());
        let p = |v: f64| v as f32;
        if i == 0 {
            l.move_to(p(x + r * ca), p(y + r * sa));
        }
        l.cubic_to(
            p(x + r * ca - k * sa),
            p(y + r * sa + k * ca),
            p(x + r * cb + k * sb),
            p(y + r * sb - k * cb),
            p(x + r * cb),
            p(y + r * sb),
        );
    }
    l
}
/// Shares rows out over a few threads.
fn rows(data: &mut [u8], row: usize, work: impl Fn(usize, &mut [u8]) + Sync) {
    let many = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).within(2, 10));
    let each = (data.len() / row).div_ceil(many).max(1);
    std::thread::scope(|s| {
        for (n, part) in data.chunks_mut(row * each).enumerate() {
            let work = &work;
            s.spawn(move || {
                for (j, r) in part.chunks_mut(row).enumerate() {
                    work(n * each + j, r);
                }
            });
        }
    });
}
fn rows_f(data: &mut [f32], row: usize, work: impl Fn(usize, &mut [f32]) + Sync) {
    let many = std::thread::available_parallelism().map_or(4, |n| (n.get() / 2).within(2, 10));
    let each = (data.len() / row).div_ceil(many).max(1);
    std::thread::scope(|s| {
        for (n, part) in data.chunks_mut(row * each).enumerate() {
            let work = &work;
            s.spawn(move || {
                for (j, r) in part.chunks_mut(row).enumerate() {
                    work(n * each + j, r);
                }
            });
        }
    });
}

/// Paints a picture. The answer is blue, green, red, how solid, for every point.
pub fn paint(kind: &str, name: &str, colours: Option<Palette>, w: u32, h: u32) -> Vec<u8> {
    let mut s = Sheet { px: Pixmap::new(w.max(1), h.max(1)).unwrap(), w: w as f64, h: h as f64, mode: BlendMode::SourceOver };
    let (c, mut rand) = (colours.unwrap_or_else(|| PALETTES[palette_for(name)]), Rand::new(seed_of(name)));
    (match kind {
        "ribbons" => ribbons,
        "contours" => contours,
        "lights" => lights,
        "crest" => crest,
        "horizon" => horizon,
        "forest" => forest,
        "facets" => facets,
        "trails" => trails,
        "halo" => halo,
        "weave" => weave,
        "map" => map,
        "aurora" => aurora,
        "city" => city,
        "atlas" => atlas,
        _ => landscape,
    })(&mut s, c, &mut rand);
    // A trace of grain keeps dark gradients from showing bands.
    let mut px = s.px.take();
    let mut n = 0x2545f491u32;
    for p in px.chunks_exact_mut(4) {
        n ^= n << 13;
        n ^= n >> 17;
        n ^= n << 5;
        let g = (n >> 24) as f32 / 255.0;
        for v in &mut p[..3] {
            let b = *v as f32 / 255.0;
            let o = if b < 0.5 { 2.0 * b * g } else { 1.0 - 2.0 * (1.0 - b) * (1.0 - g) };
            *v = ((b + (o - b) * 9.0 / 255.0) * 255.0 + 0.5) as u8;
        }
        p.swap(0, 2);
        p[3] = 255;
    }
    px
}

/// Mountains under a large moon.
fn landscape(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let haze = blend(light, glow, 0.5);
    s.all(Sheet::linear(
        0.0,
        0.0,
        0.0,
        h * 0.78,
        &[(0.0, (night, 1.0)), (0.5, (dark, 1.0)), (0.85, (blend(dark, light, 0.75), 1.0)), (1.0, (haze, 1.0))],
    ));
    for _ in 0..420 {
        let y = rand.next().powf(1.5) * h * 0.55;
        let a = (0.2 + rand.next() * 0.7) * (1.0 - y / (h * 0.58));
        let x = rand.next() * w;
        s.disc(x, y, (0.4 + rand.next().powi(4) * 1.5) * h / 900.0, Shader::SolidColor(Sheet::colour((WHITE, a))));
    }
    let x = w * (0.66 + rand.next() * 0.14);
    let y = h * (0.35 + rand.next() * 0.07);
    let r = h * (0.13 + rand.next() * 0.07);
    s.all(Sheet::radial(x, y, r * 0.9, r * 4.5, &[(0.0, (glow, 0.42)), (0.25, (glow, 0.16)), (1.0, (glow, 0.0))]));
    s.disc(
        x,
        y,
        r,
        Sheet::linear(
            x - r * 0.7,
            y - r * 0.8,
            x + r * 0.6,
            y + r,
            &[(0.0, (blend(glow, WHITE, 0.35), 1.0)), (0.5, (blend(glow, light, 0.45), 1.0)), (1.0, (blend(light, dark, 0.55), 1.0))],
        ),
    );
    for l in 0..7 {
        let near = l as f64 / 6.0;
        let line = Noise::new(rand);
        let (base, tall, scale) = (h * (0.6 + near * 0.3), h * (0.34 - near * 0.17), 2.4 + near * 3.2);
        let ridge = |u: f64| {
            let (mut v, mut a, mut f) = (0.0, 0.55, scale);
            for o in 0..7 {
                let n = line.at(u * f + o as f64 * 53.0);
                v += a * if o < 4 { 1.0 - (2.0 * n - 1.0).abs() } else { n };
                a *= 0.48;
                f *= 2.05;
            }
            base + tall * 0.42 - v * tall
        };
        let mut path = Line::new();
        to(&mut path, 0.0, h);
        let mut px = 0.0;
        while px <= w {
            to(&mut path, px, ridge(px / w));
            px += 1.5;
        }
        to(&mut path, w, ridge(1.0));
        to(&mut path, w, h);
        path.close();
        let rock = blend(blend(dark, haze, 0.62), night, near.powf(0.8));
        s.fill(
            path,
            Sheet::linear(
                0.0,
                base - tall * 0.5,
                0.0,
                base + h * 0.16,
                &[(0.0, (rock, 1.0)), (1.0, (if l == 6 { night } else { blend(rock, haze, 0.42 * (1.0 - near * 0.6)) }, 1.0))],
            ),
        );
    }
}

/// Flowing bands of light.
fn ribbons(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    s.all(Sheet::linear(0.0, 0.0, w, h, &[(0.0, (blend(dark, night, 0.45), 1.0)), (0.55, (dark, 1.0)), (1.0, (night, 1.0))]));
    s.all(Sheet::radial(w * 0.76, h * 0.36, 0.0, w * 0.6, &[(0.0, (light, 0.5)), (1.0, (light, 0.0))]));
    s.mode = BlendMode::Plus;
    for b in 0..4 {
        let mid = h * (0.32 + rand.next() * 0.3);
        let swing = h * (0.1 + rand.next() * 0.16);
        let ripple = h * 0.08 * rand.next();
        let f1 = 0.7 + rand.next() * 1.1;
        let f2 = 2.0 + rand.next() * 1.8;
        let phase = rand.next() * 6.3;
        let colour = if b == 1 { glow } else { light };
        for i in 0..64 {
            let t = i as f64 / 63.0;
            let mut path = Line::new();
            for k in 0..=120 {
                let u = k as f64 / 120.0 * 6.283;
                to(
                    &mut path,
                    k as f64 / 120.0 * w,
                    mid + (u * f1 + phase + t * 1.1).sin() * swing
                        + (u * f2 + phase * 2.0 - t * 1.6).sin() * ripple
                        + (t - 0.5) * h * 0.24 * (u * 0.5 + phase).sin(),
                );
            }
            s.stroke(
                path,
                (h / 640.0).max(1.0),
                false,
                Shader::SolidColor(Sheet::colour((colour, 0.02 + 0.13 * (1.0 - (t - 0.5).abs() * 2.0).powi(3)))),
            );
        }
    }
}

/// Lines of a topographic map.
fn contours(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    s.all(Sheet::linear(0.0, 0.0, w, h, &[(0.0, (night, 1.0)), (0.6, (blend(night, dark, 0.7), 1.0)), (1.0, (dark, 1.0))]));
    let hills: Vec<[f64; 4]> = (0..6)
        .map(|i| {
            let x = w * (0.4 + rand.next() * 0.6);
            let y = h * rand.next();
            let r = h * (0.18 + rand.next() * 0.28);
            [x, y, r, if i > 0 { 0.4 + rand.next() * 0.9 } else { 1.3 }]
        })
        .collect();
    let cell = (h / 260.0).max(2.0);
    let (cols, rows, gap) = ((w / cell).ceil() as usize + 1, (h / cell).ceil() as usize + 1, 0.075);
    let mut field = vec![0f64; cols * rows];
    for j in 0..rows {
        for i in 0..cols {
            field[j * cols + i] = hills
                .iter()
                .map(|p| p[3] * (-((i as f64 * cell - p[0]).powi(2) + (j as f64 * cell - p[1]).powi(2)) / (2.0 * p[2] * p[2])).exp())
                .sum();
        }
    }
    let mut lines = std::collections::BTreeMap::<i64, Line>::new();
    for j in 0..rows - 1 {
        for i in 0..cols - 1 {
            let (a, b, c, d) = (field[j * cols + i], field[j * cols + i + 1], field[(j + 1) * cols + i + 1], field[(j + 1) * cols + i]);
            let (x, y) = (i as f64, j as f64);
            let (low, high) = (a.min(b).min(c).min(d), a.max(b).max(c).max(d));
            let mut k = ((low / gap).ceil() as i64).max(1);
            while k as f64 * gap < high {
                let at = k as f64 * gap;
                let mut hit = Vec::with_capacity(4);
                if (a < at) != (b < at) {
                    hit.push((x + (at - a) / (b - a), y));
                }
                if (b < at) != (c < at) {
                    hit.push((x + 1.0, y + (at - b) / (c - b)));
                }
                if (d < at) != (c < at) {
                    hit.push((x + (at - d) / (c - d), y + 1.0));
                }
                if (a < at) != (d < at) {
                    hit.push((x, y + (at - a) / (d - a)));
                }
                let path = lines.entry(k).or_default();
                for q in hit.chunks_exact(2) {
                    path.move_to((q[0].0 * cell) as f32, (q[0].1 * cell) as f32);
                    path.line_to((q[1].0 * cell) as f32, (q[1].1 * cell) as f32);
                }
                k += 1;
            }
        }
    }
    for (k, path) in lines {
        let main = k % 5 == 0;
        s.stroke(
            path,
            (h / if main { 480.0 } else { 760.0 }).max(1.0),
            false,
            Shader::SolidColor(Sheet::colour(if main { (glow, 0.8) } else { (light, 0.38) })),
        );
    }
}

/// Soft, out-of-focus lights.
fn lights(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    s.all(Sheet::linear(0.0, 0.0, w * 0.5, h, &[(0.0, (blend(night, dark, 0.55), 1.0)), (0.6, (dark, 1.0)), (1.0, (night, 1.0))]));
    s.mode = BlendMode::Plus;
    for _ in 0..46 {
        let r = h * (0.02 + rand.next().powi(2) * 0.15);
        let x = w * (0.2 + rand.next() * 0.85);
        let y = h * (0.05 + rand.next() * 0.8);
        let c = if rand.next() < 0.4 { glow } else { light };
        let a = 0.05 + rand.next() * 0.2;
        s.disc(x, y, r, Sheet::radial(x, y, 0.0, r, &[(0.0, (c, a * 0.7)), (0.86, (c, a)), (0.94, (c, a * 0.9)), (1.0, (c, 0.0))]));
    }
}

/// Rays and rings, like a banner.
fn crest(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let (x, y) = (w * 0.7, h * 0.42);
    let rays = 2 * (9 + rand.below(7));
    let turn = rand.next();
    s.all(Sheet::plain(blend(night, dark, 0.8)));
    for i in (0..rays).step_by(2) {
        let (a, b) = ((i as f64 + turn) / rays as f64 * TURN, (i as f64 + 1.0 + turn) / rays as f64 * TURN);
        s.fill(
            shape(&[(x, y), (x + a.cos() * w * 2.0, y + a.sin() * w * 2.0), (x + b.cos() * w * 2.0, y + b.sin() * w * 2.0)]),
            Sheet::radial(x, y, h * 0.1, w * 0.85, &[(0.0, (light, 0.75)), (0.5, (light, 0.28)), (1.0, (light, 0.0))]),
        );
    }
    for (r, c) in
        [(0.25, night), (0.235, glow), (0.222, blend(night, dark, 0.7)), (0.15, blend(dark, light, 0.5)), (0.142, blend(night, dark, 0.7))]
    {
        s.disc(x, y, h * r, Sheet::plain(c));
    }
    s.all(Sheet::radial(x, y, h * 0.3, w * 0.8, &[(0.0, (night, 0.0)), (1.0, (night, 0.75))]));
}

/// The dark paper behind the sky of notes: deep blue, a little lighter in the middle, with a few faint stars.
fn atlas(s: &mut Sheet, _: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let (mid, far) = (hex(0x0f1732), hex(0x05070f));
    s.all(Sheet::radial(w * 0.5, h * 0.55, 0.0, w * 0.66, &[(0.0, (mid, 1.0)), (0.55, (hex(0x0a1026), 1.0)), (1.0, (far, 1.0))]));
    for _ in 0..(w * h / 9000.0) as usize {
        let (x, y, r, a) = (rand.next() * w, rand.next() * h, 0.5 + rand.next() * rand.next() * 1.1, 0.08 + rand.next() * 0.2);
        s.disc(
            x,
            y,
            r * (h / 1080.0).max(0.6),
            Sheet::radial(x, y, 0.0, r * 2.0, &[(0.0, (hex(0xefe4c9), a)), (1.0, (hex(0xefe4c9), 0.0))]),
        );
    }
}

/// Broad, soft bands of colour, for programs and games. New in the app.
fn aurora(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let line = [Noise::new(rand), Noise::new(rand), Noise::new(rand)];
    let turn = rand.next() * 40.0;
    let (n, d, l, g) = (floats(night), floats(dark), floats(light), floats(glow));
    let wide = w / h;
    s.points(0.0, h, |u, v| {
        let x = u * wide;
        let warp = line[0].at(x * 1.1 + turn) * 0.5 + line[1].at(x * 2.3 + v * 1.4 + turn) * 0.22;
        let band = |mid: f64, soft: f64, k: usize| {
            let y = v - mid - (warp - 0.36) * 0.7 - (line[k].at(x * 0.7 + mid * 9.0 + turn) - 0.5) * 0.34;
            if y > 0.0 { (-(y / (soft * 0.5)).powi(2)).exp() } else { (-(y / (soft * 1.7)).powi(2)).exp() }
        };
        let (a, b, c) = (band(0.62, 0.2, 2), band(0.42, 0.13, 0) * 0.8, band(0.3, 0.07, 1) * 0.55);
        let edge = 0.35 + 0.65 * step(0.0, 0.75, u);
        let ray = 0.8 + 0.2 * line[2].at(x * 26.0 + (v * 2.0).sin());
        let (a, b, c) = (a * edge, b * edge * ray, c * edge * ray);
        let low = step(0.5, 1.0, v);
        let mut out = [0.0, 0.0, 0.0, 1.0];
        for i in 0..3 {
            let back = mix(mix(n[i], d[i], 0.55 + 0.25 * u), n[i], low);
            out[i] =
                255.0 - (255.0 - back) * (1.0 - d[i] / 255.0 * a * 0.9) * (1.0 - l[i] / 255.0 * b * 0.62) * (1.0 - g[i] / 255.0 * c * 0.42);
        }
        out
    });
}

/// The sun or the moon low over a calm sea, between two headlands. For Welcome, in the colours of the time of day.
/// A city in the rain, with a citadel floating by.
fn city(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let ink = |c: Rgb, a: f64| Sheet::plain_ink(c, a);
    s.rect(
        0.0,
        0.0,
        w,
        h,
        Sheet::linear(
            0.0,
            0.0,
            0.0,
            h,
            &[(0.0, (night, 1.0)), (0.55, (dark, 1.0)), (0.86, (blend(dark, glow, 0.6), 1.0)), (1.0, (night, 1.0))],
        ),
    );
    // The citadel: rock hanging in the air, towers on it and a ring of light under it.
    let (cx, cy, r) = (w * (0.62 + rand.next() * 0.14), h * 0.25, h * 0.085);
    s.disc(cx, cy + r * 1.7, r * 2.6, Sheet::radial(cx, cy + r * 1.7, 0.0, r * 2.6, &[(0.0, (glow, 0.45)), (1.0, (glow, 0.0))]));
    let stone = blend(night, dark, 0.35);
    let mut rock = PathBuilder::new();
    rock.move_to((cx - r * 2.0) as f32, cy as f32);
    for (dx, dy) in [(-1.5, 0.5), (-0.9, 0.55), (-0.5, 1.25), (-0.1, 1.0), (0.2, 1.7), (0.6, 0.8), (1.2, 0.75), (2.0, 0.0)] {
        rock.line_to((cx + r * dx) as f32, (cy + r * dy) as f32);
    }
    for (dx, dy) in [(1.5, -0.12), (-1.6, -0.12)] {
        rock.line_to((cx + r * dx) as f32, (cy + r * dy) as f32);
    }
    rock.close();
    s.fill(rock, ink(stone, 1.0));
    for i in 0..11 {
        let tx = cx + r * (-1.45 + i as f64 * 0.27);
        let mid = 1.0 - (i as f64 - 5.0).abs() / 6.0;
        let (tw, th) = (r * 0.13, r * (0.3 + mid * mid * 1.5 * (0.5 + rand.next())));
        s.rect(tx, cy - r * 0.12 - th, tw, th, ink(stone, 1.0));
        s.rect(tx + tw * 0.4, cy - r * 0.12 - th - r * 0.18, tw * 0.2, r * 0.18, ink(stone, 1.0));
        s.rect(tx + tw * 0.35, cy - r * 0.12 - th * 0.7, tw * 0.3, r * 0.06, ink(light, 0.85));
    }
    s.stroke(
        {
            let mut ring = PathBuilder::new();
            if let Some(o) = tiny_skia::Rect::from_xywh((cx - r * 1.7) as f32, (cy + r * 0.75) as f32, (r * 3.4) as f32, (r * 0.55) as f32)
            {
                ring.push_oval(o);
            }
            ring
        },
        (h * 0.003).max(1.0),
        true,
        ink(light, 0.7),
    );
    // Three rows of towers, the near ones darkest and with lit windows.
    for layer in 0..3 {
        let t = layer as f64 / 2.0;
        let tone = blend(blend(dark, glow, 0.28), night, 0.25 + 0.75 * t);
        let mut x = -rand.next() * w * 0.03;
        while x < w {
            let bw = w * (0.022 + rand.next() * 0.04) * (0.8 + t * 0.5);
            let tall = h * (0.13 + rand.next() * rand.next() * 0.34) * (0.75 + t * 0.35);
            let top = h * (0.84 + t * 0.07) - tall;
            s.rect(x, top, bw, h - top, ink(tone, 1.0));
            if rand.next() < 0.35 {
                s.rect(x + bw * 0.46, top - h * 0.03, (bw * 0.05).max(1.0), h * 0.03, ink(tone, 1.0));
            }
            if layer > 0 {
                let (cw, ch) = (h * 0.0055, h * 0.0085);
                let mut wy = top + ch * 2.0;
                while wy < h * 0.93 {
                    let mut wx = x + cw;
                    while wx < x + bw - cw * 1.5 {
                        if rand.next() < 0.17 {
                            let warm = rand.next() < 0.6;
                            s.rect(wx, wy, cw, ch, ink(if warm { light } else { glow }, 0.35 + rand.next() * 0.5));
                        }
                        wx += cw * 2.4;
                    }
                    wy += ch * 2.2;
                }
            }
            x += bw + w * 0.002 * rand.next();
        }
        // Mist between the rows.
        let low = h * (0.86 + t * 0.06);
        s.rect(0.0, low - h * 0.2, w, h * 0.2, Sheet::linear(0.0, low - h * 0.2, 0.0, low, &[(0.0, (glow, 0.0)), (1.0, (glow, 0.16))]));
    }
    // Rain.
    for _ in 0..((w * h / 2600.0) as usize).min(2600) {
        let (x, y) = (rand.next() * w * 1.1, rand.next() * h);
        let long = h * (0.012 + rand.next() * 0.026);
        let mut drop = PathBuilder::new();
        drop.move_to(x as f32, y as f32);
        drop.line_to((x - long * 0.22) as f32, (y + long) as f32);
        s.stroke(drop, (h * 0.0011).max(0.8), true, ink([205, 222, 255], 0.07 + rand.next() * 0.16));
    }
}

fn horizon(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let sea = (h * 0.7).round();
    let x = w * (0.6 + rand.next() * 0.12);
    let (y, r, haze) = (sea - h * 0.17, h * 0.078, blend(light, glow, 0.5));
    let grid: Vec<f32> = (0..65536).map(|_| rand.next() as f32).collect();
    let soft = |u: f64, v: f64| {
        let (i, j) = (u.floor(), v.floor());
        let (a, b) = (u - i, v - j);
        let (sa, t) = (a * a * (3.0 - 2.0 * a), b * b * (3.0 - 2.0 * b));
        let (i, j) = (i as i64, j as i64);
        let cell = |i: i64, j: i64| grid[(((j & 255) << 8) | (i & 255)) as usize] as f64;
        mix(mix(cell(i, j), cell(i + 1, j), sa), mix(cell(i, j + 1), cell(i + 1, j + 1), sa), t)
    };
    let rough = |mut u: f64, mut v: f64, n: usize| {
        let (mut sum, mut a) = (0.0, 0.5);
        for _ in 0..n {
            sum += a * soft(u, v);
            a *= 0.5;
            u = u * 2.03 + 17.3;
            v = v * 2.03 + 9.1;
        }
        sum
    };
    s.rect(
        0.0,
        0.0,
        w,
        sea,
        Sheet::linear(
            0.0,
            0.0,
            0.0,
            sea,
            &[(0.0, (blend(night, dark, 0.3), 1.0)), (0.42, (dark, 1.0)), (0.8, (blend(dark, light, 0.78), 1.0)), (1.0, (haze, 1.0))],
        ),
    );
    let [red, green, blue] = floats(dark);
    let stars = ((70.0 - red * 0.21 - green * 0.72 - blue * 0.07) / 14.0).within(0.0, 1.0); // none by day
    for _ in 0..340 {
        let sy = rand.next().powf(1.6) * h * 0.5;
        let a = stars * (0.18 + rand.next() * 0.62) * (1.0 - sy / (h * 0.52));
        let sx = rand.next() * w;
        let size = (0.4 + rand.next().powi(4) * 1.4) * h / 900.0;
        if a > 0.0 {
            s.disc(sx, sy, size, Shader::SolidColor(Sheet::colour((WHITE, a))));
        }
    }
    s.rect(
        0.0,
        0.0,
        w,
        sea,
        Sheet::radial(x, y, 0.0, h * 0.95, &[(0.0, (glow, 0.62)), (0.16, (glow, 0.27)), (0.5, (light, 0.1)), (1.0, (light, 0.0))]),
    );
    s.disc(
        x,
        y,
        r,
        Sheet::linear(0.0, y - r, 0.0, y + r, &[(0.0, (blend(glow, WHITE, 0.55), 1.0)), (1.0, (blend(glow, light, 0.12), 1.0))]),
    );
    // Long clouds, lit from below by what's on the horizon.
    let (shade, lit, long) = (floats(blend(dark, light, 0.3)), floats(blend(glow, WHITE, 0.15)), w / h * 1.5);
    s.points(0.0, sea, |u, v| {
        let band = step(0.12, 0.42, v) * (1.0 - step(0.86, 0.99, v));
        if band <= 0.0 {
            return [0.0; 4];
        }
        let n = rough(u * long, v * 7.5, 5);
        let solid = step(0.5, 0.72, n) * band * 0.72;
        if solid <= 0.0 {
            return [0.0; 4];
        }
        let under = rough(u * long, v * 7.5 + 0.16, 5);
        let near = (-((u - x / w) * w / h).powi(2) * 1.3 - ((v * sea - y) / h).powi(2) * 4.0).exp();
        let bright = (0.1 + (n - under) * 5.5 + near * 0.5).within(0.0, 1.0) * (0.45 + 0.55 * near);
        [mix(shade[0], lit[0], bright), mix(shade[1], lit[1], bright), mix(shade[2], lit[2], bright), solid]
    });
    // The sea takes the colours of the sky, with a glittering path towards you.
    let (far, mid, close, spark) =
        (floats(blend(haze, dark, 0.22)), floats(blend(dark, night, 0.18)), floats(night), floats(blend(glow, WHITE, 0.4)));
    s.points(sea, h - sea, |u, v| {
        let z = 1.0 / (v + 0.045);
        let side = (u - x / w) * w / h;
        let wave = rough(side * z * 1.5 + 40.0, z * 9.0, 4) / 0.94;
        let a = if v < 0.4 { v / 0.4 } else { 1.0 };
        let b = step(0.35, 1.0, v);
        let swell = (wave - 0.5) * (0.3 + 0.35 * v);
        let path = (-(side / (0.05 + 0.2 * v)).powi(2)).exp() * step(0.43 + v * 0.06, 0.72, wave) * (1.0 - v * 0.4);
        let sheen = (-(side / 0.75).powi(2)).exp() * (1.0 - v) * 0.16;
        let (p, q) = (a.powf(0.55), (path + sheen).min(0.95));
        let tone = |i: usize| mix(mix(mix(far[i], mid[i], p), close[i], b) * (1.0 + swell), spark[i], q);
        [tone(0), tone(1), tone(2), 1.0]
    });
    // Headlands at both sides, with their reflection.
    for (from, till, tall, tone) in
        [(1.02, 0.8, 0.085, 0.5), (-0.02, 0.3, 0.06, 0.62), (-0.02, 0.17, 0.115, 0.18), (1.02, 0.9, 0.15, 0.08f64)]
    {
        let line = Noise::new(rand);
        let (start, end) = (f64::min(from, till), f64::max(from, till));
        let land = blend(blend(night, dark, 0.45), haze, tone);
        let top = |u: f64| {
            let t = (u - till) / (from - till);
            let (mut n, mut a, mut f) = (0.0, 0.5, 15.0 * w / h / 1.78);
            for o in 0..7 {
                let v = line.at(u * f + o as f64 * 31.0 + 60.0);
                n += a * if o < 3 { 1.0 - (2.0 * v - 1.0).abs() } else { v };
                a *= 0.52;
                f *= 2.05;
            }
            h * tall * step(0.0, 0.8, t).powf(0.8) * (0.3 + 0.85 * n) * (t * 9.0).min(1.0)
        };
        let outline = |way: f64| {
            let mut l = Line::new();
            to(&mut l, start * w, sea);
            let mut u = start;
            while u <= end {
                to(&mut l, u * w, sea - way * top(u));
                u += 1.5 / w;
            }
            to(&mut l, end * w, sea);
            l.close();
            l
        };
        s.fill(outline(-0.62), Sheet::linear(0.0, sea, 0.0, sea + h * tall * 0.7, &[(0.0, (land, 0.6)), (1.0, (land, 0.0))]));
        s.fill(
            outline(1.0),
            Sheet::linear(0.0, sea - h * tall, 0.0, sea, &[(0.0, (land, 1.0)), (1.0, (blend(land, haze, 0.3 * (1.0 - tone)), 1.0))]),
        );
        if tone > 0.1 {
            continue;
        }
        // A lighthouse on the nearest one.
        let lx = w - 0.115 * h;
        let size = h * 0.058;
        let foot = sea - top(lx / w) + size * 0.08;
        let lamp = foot - size * 0.92;
        let part = |y0: f64, y1: f64, a: f64, b: f64| {
            shape(&[
                (lx - a * size, foot - y0 * size),
                (lx - b * size, foot - y1 * size),
                (lx + b * size, foot - y1 * size),
                (lx + a * size, foot - y0 * size),
            ])
        };
        s.rect(
            lx - size * 2.0,
            lamp - size * 2.0,
            size * 4.0,
            size * 4.0,
            Sheet::radial(lx, lamp, 0.0, size * 1.9, &[(0.0, (glow, 0.5)), (0.3, (glow, 0.16)), (1.0, (glow, 0.0))]),
        );
        for p in [part(0.0, 0.8, 0.1, 0.062), part(0.8, 0.845, 0.105, 0.105), part(0.98, 1.1, 0.075, 0.006)] {
            s.fill(p, Sheet::plain(land));
        }
        s.fill(part(0.845, 0.985, 0.05, 0.05), Sheet::plain(blend(glow, WHITE, 0.5)));
    }
    s.rect(
        0.0,
        sea - h * 0.012,
        w,
        h * 0.032,
        Sheet::linear(0.0, sea - h * 0.012, 0.0, sea + h * 0.02, &[(0.0, (haze, 0.0)), (0.55, (haze, 0.3)), (1.0, (haze, 0.0))]),
    );
}

/// Misty pines, with something looking back at you.
fn forest(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let haze = blend(light, glow, 0.3);
    let x = w * (0.62 + rand.next() * 0.2);
    s.all(Sheet::linear(
        0.0,
        0.0,
        0.0,
        h,
        &[(0.0, (blend(night, dark, 0.6), 1.0)), (0.55, (blend(dark, light, 0.55), 1.0)), (1.0, (dark, 1.0))],
    ));
    s.all(Sheet::radial(x, h * 0.42, 0.0, h * 0.75, &[(0.0, (haze, 0.75)), (0.4, (haze, 0.25)), (1.0, (haze, 0.0))]));
    for l in 0..6 {
        let near = l as f64 / 5.0;
        let (base, tall) = (h * (0.62 + near * 0.42), h * (0.2 + near * 0.62));
        let gap = tall * (0.2 + rand.next() * 0.05);
        let line = Noise::new(rand);
        let mut p = Line::new();
        to(&mut p, 0.0, h);
        let mut tx = -gap;
        while tx < w + gap {
            let top = base - tall * (0.62 + rand.next() * 0.38);
            let foot = base + (line.at(tx / w * 5.0) - 0.5) * h * 0.06;
            let half = tall * (0.1 + rand.next() * 0.035);
            let long = foot - top;
            to(&mut p, tx - half, foot);
            for k in (0..=9).rev() {
                let r = k as f64 / 9.0;
                let y = top + long * r;
                to(&mut p, tx - half * r * (0.72 + rand.next() * 0.4), y);
                to(&mut p, tx - half * r * 0.42, y - long * 0.035);
            }
            for k in 0..=9 {
                let r = k as f64 / 9.0;
                let y = top + long * r;
                to(&mut p, tx + half * r * 0.42, y - long * 0.035);
                to(&mut p, tx + half * r * (0.72 + rand.next() * 0.4), y);
            }
            to(&mut p, tx + half, foot);
            tx += gap * (0.55 + rand.next() * 0.9);
        }
        to(&mut p, w, h);
        p.close();
        s.fill(
            p,
            Sheet::linear(
                0.0,
                base - tall,
                0.0,
                h,
                &[
                    (0.0, (blend(blend(light, haze, 0.4), night, 0.18 + near * 0.74), 1.0)),
                    (1.0, (blend(blend(dark, haze, 0.5 * (1.0 - near)), night, 0.1 + near * 0.88), 1.0)),
                ],
            ),
        );
        if l < 5 {
            s.rect(
                0.0,
                base - h * 0.1,
                w,
                h,
                Sheet::linear(0.0, base - h * 0.1, 0.0, base + h * 0.12, &[(0.0, (haze, 0.0)), (1.0, (haze, 0.2 * (1.0 - near)))]),
            );
        }
    }
    let ex = w * (0.58 + rand.next() * 0.26);
    let ey = h * (0.6 + rand.next() * 0.08);
    let e = h * 0.011;
    for side in [-1.0, 1.0] {
        let cx = ex + side * e * 2.3;
        s.rect(
            ex - e * 12.0,
            ey - e * 8.0,
            e * 24.0,
            e * 16.0,
            Sheet::radial(cx, ey, 0.0, e * 5.0, &[(0.0, (glow, 0.55)), (1.0, (glow, 0.0))]),
        );
        let eye = Rect::from_xywh((cx - e * 1.15) as f32, (ey - e * 0.62) as f32, (e * 2.3) as f32, (e * 1.24) as f32)
            .and_then(PathBuilder::from_oval)
            .and_then(|p| p.transform(Transform::from_rotate_at((side * 0.28f64).to_degrees() as f32, cx as f32, ey as f32)));
        if let Some(eye) = eye {
            s.fill_path(&eye, Sheet::plain(blend(glow, WHITE, 0.35)));
        }
    }
}

/// A cut gemstone, very close.
fn facets(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    const COLS: usize = 13;
    const ROWS: usize = 8;
    let (cw, rh) = (w / (COLS - 2) as f64, h / (ROWS - 2) as f64);
    let lx = w * (0.55 + rand.next() * 0.25);
    let ly = h * (0.2 + rand.next() * 0.25);
    let at: Vec<Vec<(f64, f64)>> = (0..=ROWS)
        .map(|j| {
            (0..=COLS)
                .map(|i| {
                    let x = (i as f64 - 1.0 + (j % 2) as f64 * 0.5 + (rand.next() - 0.5) * 0.62) * cw;
                    (x, (j as f64 - 1.0 + (rand.next() - 0.5) * 0.62) * rh)
                })
                .collect()
        })
        .collect();
    s.all(Sheet::plain(dark));
    for j in 0..ROWS {
        for i in 0..COLS {
            let (a, b, c, d) = (at[j][i], at[j][i + 1], at[j + 1][i], at[j + 1][i + 1]);
            for t in if j % 2 == 1 { [[a, b, d], [a, d, c]] } else { [[a, b, c], [b, d, c]] } {
                let (mx, my) = ((t[0].0 + t[1].0 + t[2].0) / 3.0, (t[0].1 + t[1].1 + t[2].1) / 3.0);
                let near = (1.0 - ((mx - lx) / w).hypot((my - ly) / h) * 1.45).max(0.0);
                let v = (near * 0.85 + (rand.next() - 0.42) * 0.42).within(0.0, 1.0);
                let c = if v < 0.4 {
                    blend(night, dark, v / 0.4)
                } else if v < 0.8 {
                    blend(dark, light, (v - 0.4) / 0.4)
                } else {
                    blend(light, glow, (v - 0.8) / 0.2)
                };
                let Some(path) = shape(&t).finish() else { continue };
                s.fill_path(&path, Sheet::plain(c));
                s.stroke_path(&path, 1.0, true, Sheet::plain(c));
                if v > 0.55 {
                    s.stroke_path(&path, (h / 700.0).max(1.0), true, Shader::SolidColor(Sheet::colour((glow, (v - 0.55) * 0.7))));
                }
            }
        }
    }
    s.all(Sheet::radial(lx, ly, 0.0, h * 0.7, &[(0.0, (glow, 0.3)), (1.0, (glow, 0.0))]));
}

/// Stars turning round the pole: a long time passing.
fn trails(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let x = w * (0.64 + rand.next() * 0.14);
    let y = h * (0.4 + rand.next() * 0.1);
    let far = w.hypot(h);
    s.all(Sheet::linear(
        0.0,
        0.0,
        0.0,
        h,
        &[(0.0, (night, 1.0)), (0.6, (blend(night, dark, 0.85), 1.0)), (1.0, (blend(dark, light, 0.5), 1.0))],
    ));
    s.all(Sheet::radial(x, y, 0.0, h * 0.8, &[(0.0, (light, 0.3)), (1.0, (light, 0.0))]));
    s.mode = BlendMode::Plus;
    for i in 0..330 {
        let r = far * (0.008 + (i as f64 / 330.0).powf(1.25) * 0.86);
        let from = rand.next() * TURN;
        let long = 0.35 + rand.next() * 0.75;
        let c = if rand.next() < 0.25 { glow } else { light };
        let ink = (c, 0.1 + rand.next().powi(3) * 0.75);
        let width = (h / 800.0 * (0.6 + rand.next().powi(4) * 2.4)).max(0.8);
        s.stroke(arc(x, y, r, from, long), width, true, Shader::SolidColor(Sheet::colour(ink)));
    }
    s.mode = BlendMode::SourceOver;
    for l in 0..2 {
        let line = Noise::new(rand);
        let base = h * (0.86 + l as f64 * 0.07);
        let mut p = Line::new();
        to(&mut p, 0.0, h);
        let mut px = 0.0;
        while px <= w + 3.0 {
            to(&mut p, px, base - line.at(px / w * 5.0 + 9.0) * h * 0.13 - line.at(px / w * 17.0) * h * 0.025);
            px += 3.0;
        }
        to(&mut p, w + 3.0, h);
        p.close();
        s.fill(p, Sheet::plain(if l == 1 { night } else { blend(night, dark, 0.55) }));
    }
}

/// A sign in the sky.
fn halo(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let (x, y) = (w * 0.7, h * 0.44);
    let petals = 8 + 2 * rand.below(5);
    let turn = rand.next() * TURN;
    s.all(Sheet::radial(x, y, 0.0, w * 0.75, &[(0.0, (blend(dark, light, 0.35), 1.0)), (0.35, (dark, 1.0)), (1.0, (night, 1.0))]));
    s.mode = BlendMode::Plus;
    for i in 0..150 {
        let a = turn + i as f64 / 150.0 * TURN;
        let long = 0.5 + rand.next() * 0.6;
        let width = h / 900.0 * (0.8 + rand.next() * 1.6);
        let mut p = Line::new();
        to(&mut p, x + a.cos() * h * 0.17, y + a.sin() * h * 0.17);
        to(&mut p, x + a.cos() * h * long, y + a.sin() * h * long);
        s.stroke(p, width, false, Sheet::radial(x, y, h * 0.16, h * long, &[(0.0, (glow, 0.3)), (1.0, (glow, 0.0))]));
    }
    let width = (h / 520.0).max(1.0);
    for (size, away, c, alpha) in [(0.16, 0.14, light, 0.6), (0.1, 0.24, glow, 0.55), (0.24, 0.24, light, 0.25)] {
        for i in 0..petals {
            let a = turn + i as f64 / petals as f64 * TURN;
            s.circle(x + a.cos() * h * away, y + a.sin() * h * away, h * size, width, Shader::SolidColor(Sheet::colour((c, alpha))));
        }
    }
    for (r, alpha) in [(0.165, 0.95), (0.31, 0.5), (0.5, 0.3)] {
        s.circle(x, y, h * r, width, Shader::SolidColor(Sheet::colour((glow, alpha))));
    }
    for i in 0..petals * 2 {
        let a = turn + i as f64 / petals as f64 / 2.0 * TURN;
        let (r, size) = if i % 2 == 1 { (0.31, 0.006) } else { (0.5, 0.009) };
        let (px, py) = (x + a.cos() * h * r, y + a.sin() * h * r);
        // Faint where words are: the sections at the top, the text on the left.
        let words = py < h * 0.13 && px < w * 0.64 || py > h * 0.5 && px < w * 0.48;
        s.disc(px, py, h * size, Shader::SolidColor(Sheet::colour((glow, if words { 0.16 } else { 0.95 }))));
    }
    s.mode = BlendMode::SourceOver;
    s.disc(
        x,
        y,
        h * 0.13,
        Sheet::radial(x, y, 0.0, h * 0.13, &[(0.0, (blend(glow, WHITE, 0.6), 1.0)), (0.55, (glow, 1.0)), (1.0, (glow, 0.0))]),
    );
}

/// Woven cloth: every people has its own pattern.
fn weave(s: &mut Sheet, [night, dark, light, glow]: Palette, rand: &mut Rand) {
    let (w, h) = (s.w, s.h);
    let unit = h / 18.0;
    let tones = [dark, blend(dark, light, 0.45), light, blend(light, glow, 0.5), glow, night];
    s.all(Sheet::plain(blend(night, dark, 0.75)));
    let motif = |s: &mut Sheet, n: usize, x: f64, y: f64, z: f64, a: Rgb, b: Rgb| {
        // one motif, z high
        let p = |list: &[(f64, f64)]| shape(&list.iter().map(|p| (x + z * p.0, y + z * p.1)).collect::<Vec<_>>());
        match n {
            0 => {
                s.fill(p(&[(0.0, 0.5), (0.5, 0.0), (1.0, 0.5), (0.5, 1.0)]), Sheet::plain(a));
                s.fill(p(&[(0.27, 0.5), (0.5, 0.27), (0.73, 0.5), (0.5, 0.73)]), Sheet::plain(b));
            } // diamond
            1 => {
                s.fill(p(&[(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)]), Sheet::plain(a));
                s.fill(p(&[(0.3, 1.0), (0.5, 0.6), (0.7, 1.0)]), Sheet::plain(b));
            } // peak
            2 => s.fill(p(&[(0.0, 0.7), (0.5, 0.1), (1.0, 0.7), (1.0, 1.0), (0.5, 0.4), (0.0, 1.0)]), Sheet::plain(a)), // zigzag
            3 => {
                s.rect(x + z * 0.12, y + z * 0.12, z * 0.76, z * 0.76, Sheet::plain(a));
                s.rect(x + z * 0.36, y + z * 0.36, z * 0.28, z * 0.28, Sheet::plain(b));
            } // square
            _ => s.fill(
                p(&(0..8)
                    .map(|i| {
                        let (q, r) = (i as f64 * PI / 4.0, if i % 2 == 1 { 0.17 } else { 0.42 });
                        (0.5 + q.sin() * r, 0.5 - q.cos() * r)
                    })
                    .collect::<Vec<_>>()),
                Sheet::plain(a),
            ), // star
        }
    };
    let mut y = -unit * rand.next() * 2.0;
    while y < h {
        let tall = unit * [0.35, 0.7, 2.0, 2.6, 3.2][rand.below(5)];
        let thin = tall < unit;
        let first = rand.below(2);
        let more = if rand.next() < 0.3 { 4 } else { 0 };
        let back = tones[first + if thin { more } else { 0 }];
        let a = tones[2 + rand.below(3)];
        let b = tones[[0, 5, 1][rand.below(3)]];
        let n = rand.below(5);
        let c = if thin { tones[1 + rand.below(4)] } else { blend(back, night, 0.25) };
        s.rect(0.0, y, w, tall + 1.0, Sheet::plain(c));
        if !thin {
            let count = (w / tall / 2.0).ceil() as i64 + 1;
            for i in -count..=count {
                motif(s, n, w * 0.7 + (i as f64 - 0.5) * tall, y, tall, a, b);
            }
        }
        y += tall;
    }
    // Threads, folds and light.
    s.mode = BlendMode::Multiply;
    let mut y = 0.0;
    while y < h {
        s.rect(0.0, y, w, (h / 700.0).max(1.0), Shader::SolidColor(Sheet::colour((night, 0.16))));
        y += (h / 270.0).max(2.0);
    }
    let fold = Noise::new(rand);
    let list: Vec<(f64, Ink)> = (0..=24).map(|i| (i as f64 / 24.0, (night, 0.12 + fold.at(i as f64 * 0.55) * 0.62))).collect();
    s.all(Sheet::linear(0.0, 0.0, w, h * 0.35, &list));
    s.mode = BlendMode::SourceOver;
    s.all(Sheet::radial(w * 0.72, h * 0.4, h * 0.2, w * 0.85, &[(0.0, (night, 0.0)), (1.0, (night, 0.8))]));
}

/// A world from above: the start of a map. It looks the same at any size, so a quick preview shows what you'll get.
fn map(s: &mut Sheet, _: Palette, rand: &mut Rand) {
    let (w, h) = (s.w as usize, s.h as usize);
    let (fw, fh) = (s.w, s.h);
    let wide = fw / fh;
    let mut order: Vec<usize> = (0..256).collect();
    let leans: Vec<(f64, f64)> = (0..256)
        .map(|_| {
            let a = rand.next() * TURN;
            ((a.cos() * 1.6) as f32 as f64, (a.sin() * 1.6) as f32 as f64)
        })
        .collect();
    for i in (1..256).rev() {
        let j = rand.below(i + 1);
        order.swap(i, j);
    }
    // Smooth hills and dips. Each finer layer is turned a little, so no straight lines show.
    let flat = |x: f64, y: f64| {
        let (i, j) = (x.floor(), y.floor());
        let (a, b) = (x - i, y - j);
        let (sx, t) = (a * a * a * (a * (a * 6.0 - 15.0) + 10.0), b * b * b * (b * (b * 6.0 - 15.0) + 10.0));
        let (i, j) = (i as i64, j as i64);
        let lean = |i: i64, j: i64, a: f64, b: f64| {
            let k = leans[order[((order[(i & 255) as usize] as i64 + j) & 255) as usize]];
            k.0 * a + k.1 * b
        };
        (lean(i, j, a, b) * (1.0 - sx) + lean(i + 1, j, a - 1.0, b) * sx) * (1.0 - t)
            + (lean(i, j + 1, a, b - 1.0) * (1.0 - sx) + lean(i + 1, j + 1, a - 1.0, b - 1.0) * sx) * t
    };
    let rough = |mut x: f64, mut y: f64, n: usize| {
        let (mut sum, mut size) = (0.0, 0.5);
        for _ in 0..n {
            sum += flat(x, y) * size;
            size *= 0.5;
            (x, y) = (x * 1.62 + y * 1.21 + 17.1, y * 1.62 - x * 1.21 + 9.2);
        }
        sum
    };
    let crests = |mut x: f64, mut y: f64, n: usize| {
        let (mut sum, mut size) = (0.0, 0.5);
        for _ in 0..n {
            let v = 1.0 - flat(x, y).abs() * 1.9;
            sum += if v > 0.0 { v * v } else { 0.0 } * size;
            size *= 0.5;
            (x, y) = (x * 1.6 - y * 1.25 + 5.3, y * 1.6 + x * 1.25 + 13.7);
        }
        sum
    };
    // How high a point is. x runs from 0 to the picture's shape, y from 0 to 1, and everything below 0 is sea.
    let height = |x: f64, y: f64| {
        let (wx, wy) = (rough(x * 1.5 + 40.0, y * 1.5 + 3.0, 2) * 0.42, rough(x * 1.5 + 9.0, y * 1.5 + 70.0, 2) * 0.42);
        let edge = ((x + wx * 0.3) / wide * 2.0 - 1.0).abs().max(((y + wy * 0.3) * 2.0 - 1.0).abs());
        let land = rough((x + wx) * 1.9, (y + wy) * 1.9, 3) * 1.45 + rough(x * 11.0 + 3.0, y * 11.0 + 8.0, 6) * 0.34 + 0.17
            - (edge - 0.42).max(0.0).powi(2) * 3.6;
        if land <= 0.0 {
            return land;
        }
        let chain = 1.0 - rough((x + wx * 0.8) * 1.5 + 11.0, (y + wy * 0.8) * 1.5 + 5.0, 3).abs() * 4.2
            + rough(x * 6.0 + 60.0, y * 6.0 + 2.0, 3) * 0.7;
        let range = chain.within(0.0, 1.0);
        land * 0.3
            + range
                * range
                * (3.0 - 2.0 * range)
                * (land * 5.0).min(1.0)
                * (0.06 + crests(x * 6.5 + wx * 2.0, y * 6.5 + wy * 2.0, 6) * 0.62)
    };
    let mut high = vec![0f32; w * h];
    rows_f(&mut high, w, |j, row| {
        for (k, v) in row.iter_mut().enumerate() {
            *v = height(k as f64 / fh, j as f64 / fh) as f32;
        }
    });

    // Colours by height, looked up from tables of 512 steps: sea, dry land and green land.
    let ramp = |stops: &[(f64, u32)]| -> Vec<[f64; 3]> {
        (0..512)
            .map(|i| {
                let v = i as f64 / 511.0;
                let n = stops.iter().position(|s| s.0 >= v).unwrap_or(stops.len() - 1).max(1);
                let ((a, from), (b, till)) = (stops[n - 1], stops[n]);
                let t = (v - a) / (b - a);
                let (p, q) = (floats(hex(from)), floats(hex(till)));
                [0, 1, 2].map(|c| p[c] * (1.0 - t) + q[c] * t)
            })
            .collect()
    };
    let sea = ramp(&[(0.0, 0x4f9c9d), (0.06, 0x2f7c86), (0.3, 0x1a5264), (1.0, 0x0a2636)]);
    let dry =
        ramp(&[(0.0, 0xd8c79c), (0.05, 0xbfb07a), (0.3, 0xab935f), (0.52, 0x8b7256), (0.7, 0x94897f), (0.84, 0xe6e5e0), (1.0, 0xffffff)]);
    let green =
        ramp(&[(0.0, 0xd8c79c), (0.04, 0x8fa062), (0.25, 0x5d8250), (0.48, 0x6f7752), (0.7, 0x8b8277), (0.84, 0xe6e5e0), (1.0, 0xffffff)]);
    rows(s.px.data_mut(), w * 4, |j, row| {
        for (k, p) in row.chunks_exact_mut(4).enumerate() {
            let i = j * w + k;
            let v = high[i] as f64;
            let get = |yes: bool, i: usize| if yes { high[i] as f64 } else { v };
            let (left, right, up, down) =
                (get(k > 0, i.wrapping_sub(1)), get(k < w - 1, i + 1), get(j > 0, i.wrapping_sub(w)), get(j < h - 1, i + w));
            let mut c = [0.0; 3];
            if v <= 0.0 {
                let at = ((-v * 760.0) as usize).min(511);
                let level = (v * 11.0).floor();
                let line = if level != (right * 11.0).floor() || level != (down * 11.0).floor() { 9.0 } else { 0.0 }; // lines of equal depth
                for n in 0..3 {
                    c[n] = sea[at][n] + line;
                }
            } else {
                let at = ((v * 1000.0) as usize).min(511);
                let wet = (rough(k as f64 / fh * 3.0 + 200.0, j as f64 / fh * 3.0 + 120.0, 3) * 2.6 + 0.5).within(0.0, 1.0);
                let slope = (right - left + down - up) * fh * 0.085;
                let light = 1.0 + slope / (1.0 + slope.abs()) * if slope > 0.0 { 0.42 } else { 0.62 };
                let shore = if left <= 0.0 || right <= 0.0 || up <= 0.0 || down <= 0.0 { 0.62 } else { 1.0 };
                for n in 0..3 {
                    c[n] = (dry[at][n] * (1.0 - wet) + green[at][n] * wet) * light * shore * 0.94;
                }
            }
            for n in 0..3 {
                p[n] = (c[n] + 0.5).within(0.0, 255.0) as u8;
            }
            p[3] = 255;
        }
    });

    // Rivers: rain falls everywhere and runs down to the sea. Worked out on a small grid, starting from the sea so that no water gets stuck.
    let gh = 200usize;
    let gw = (gh as f64 * wide).round() as usize;
    let n = gw * gh;
    let g = gh as f64;
    let mut low = vec![0f32; n];
    rows_f(&mut low, gw, |j, row| {
        for (i, v) in row.iter_mut().enumerate() {
            *v = height((i as f64 + 0.5) / g, (j as f64 + 0.5) / g) as f32;
        }
    });
    let (mut next, mut rain) = (vec![-2i64; n], vec![1f32; n]);
    let (mut heap, mut sorted) = (Vec::<(f64, usize)>::new(), Vec::new());
    fn put(heap: &mut Vec<(f64, usize)>, at: f64, i: usize) {
        heap.push((at, i));
        let mut c = heap.len() - 1;
        while c > 0 {
            let p = (c - 1) >> 1;
            if heap[p].0 <= heap[c].0 {
                break;
            }
            heap.swap(p, c);
            c = p;
        }
    }
    fn take(heap: &mut Vec<(f64, usize)>) -> (f64, usize) {
        let top = heap[0];
        let last = heap.pop().unwrap();
        if !heap.is_empty() {
            heap[0] = last;
            let mut p = 0;
            loop {
                let mut c = p * 2 + 1;
                if c >= heap.len() {
                    break;
                }
                if c + 1 < heap.len() && heap[c + 1].0 < heap[c].0 {
                    c += 1;
                }
                if heap[p].0 <= heap[c].0 {
                    break;
                }
                heap.swap(p, c);
                p = c;
            }
        }
        top
    }
    for i in 0..n {
        if low[i] <= 0.0 {
            next[i] = -1;
            put(&mut heap, low[i] as f64, i);
        }
    }
    while !heap.is_empty() {
        let (at, i) = take(&mut heap);
        let (x, y) = ((i % gw) as i64, (i / gw) as i64);
        if low[i] > 0.0 {
            sorted.push(i);
        }
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (a, b) = (x + dx, y + dy);
                if a < 0 || b < 0 || a >= gw as i64 || b >= gh as i64 {
                    continue;
                }
                let m = (b * gw as i64 + a) as usize;
                if next[m] == -2 {
                    next[m] = i as i64;
                    let up = (low[m] as f64 + rand.next() * 0.004).max(at + 1e-5);
                    put(&mut heap, up, m);
                }
            }
        }
    }
    for &i in sorted.iter().rev() {
        let r = rain[i];
        rain[next[i] as usize] += r;
    }
    let shift: Vec<f64> = (0..n * 2).map(|_| rand.next() * 0.7 + 0.15).collect();
    let spot = |i: usize| (((i % gw) as f64 + shift[i * 2]) / g * fh, ((i / gw) as f64 + shift[i * 2 + 1]) / g * fh);
    for &i in &sorted {
        if rain[i] < 46.0 {
            continue;
        }
        let down = next[i] as usize;
        let ((x0, y0), (x1, y1)) = (spot(i), spot(down));
        let after = next[down];
        let (x2, y2) = if after >= 0 { spot(after as usize) } else { (x1, y1) };
        let mut p = Line::new();
        to(&mut p, (x0 + x1) / 2.0, (y0 + y1) / 2.0);
        if low[down] > 0.0 {
            p.quad_to(x1 as f32, y1 as f32, ((x1 + x2) / 2.0) as f32, ((y1 + y2) / 2.0) as f32);
        } else {
            to(&mut p, x1, y1);
        }
        s.stroke(
            p,
            fh / 900.0 * (0.55 + (rain[i] as f64).sqrt() * 0.075).min(4.2),
            true,
            Shader::SolidColor(Sheet::colour(([64, 132, 146], 0.95))),
        );
    }
    // Lines across, as on a chart, and a little dark towards the edges.
    let ink = Shader::SolidColor(Sheet::colour((WHITE, 0.075)));
    let width = (fh / 1300.0).max(1.0);
    for i in 1..16 {
        let mut p = Line::new();
        let x = (fw * i as f64 / 16.0) as f32;
        p.move_to(x, 0.0);
        p.line_to(x, fh as f32);
        if i < 9 {
            let y = (fh * i as f64 / 9.0) as f32;
            p.move_to(0.0, y);
            p.line_to(fw as f32, y);
        }
        s.stroke(p, width, false, ink.clone());
    }
    s.all(Sheet::radial(fw / 2.0, fh / 2.0, fh * 0.45, fw * 0.68, &[(0.0, ([6, 16, 26], 0.0)), (1.0, ([6, 16, 26], 0.42))]));
}
