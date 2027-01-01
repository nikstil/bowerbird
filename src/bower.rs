//! The bower: the bird builds its avenue of sticks and lays out in front of it one thing for everything you've finished.
//! A feather for a to-do, a bottle cap for a session, sea glass for cards, and so on. It only ever grows.
use crate::{app::*, gfx::*, paint::Rand, pics::Px, ui::*};
use std::{path::Path, rc::Rc, sync::mpsc};
use tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path as Shape, PathBuilder, Pixmap, Point, RadialGradient, Shader, SpreadMode,
    Stroke, Transform,
};

/// The kinds of thing, what one is for, and how it's said.
pub const KINDS: [(&str, &str); 7] = [
    ("feathers", "to-dos ticked"),
    ("bottle caps", "study and focus sessions"),
    ("pieces of sea glass", "every ten cards answered"),
    ("pebbles", "notes and answers written"),
    ("crystals", "pictures, renders and boards made"),
    ("gold coins", "trophies earned"),
    ("flowers", "every five notes in your world"),
];
pub type Counts = [usize; 7];

pub fn name_of(total: usize) -> &'static str {
    match total {
        0 => "A patch of bare ground",
        1..10 => "A few twigs",
        10..30 => "A bower begun",
        30..80 => "A proper bower",
        80..200 => "A grand bower",
        _ => "The finest bower in the forest",
    }
}

/* ---------- Painting ---------- */

const VW: f32 = 1600.0;
const VH: f32 = 800.0;

struct Canvas {
    px: Pixmap,
    at: Transform,
}
fn colour(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba8(c[0], c[1], c[2], (a.clamp(0.0, 1.0) * 255.0) as u8)
}
fn shape(points: &[(f32, f32)]) -> Option<Shape> {
    let mut b = PathBuilder::new();
    b.move_to(points[0].0, points[0].1);
    for p in &points[1..] {
        b.line_to(p.0, p.1);
    }
    b.close();
    b.finish()
}
impl Canvas {
    fn fill(&mut self, points: &[(f32, f32)], c: [u8; 3], a: f32) {
        self.fill_in(points, c, a, Transform::identity());
    }
    fn fill_in(&mut self, points: &[(f32, f32)], c: [u8; 3], a: f32, t: Transform) {
        let Some(p) = shape(points) else { return };
        let mut paint = Paint::default();
        paint.set_color(colour(c, a));
        paint.anti_alias = true;
        self.px.fill_path(&p, &paint, FillRule::Winding, t.post_concat(self.at), None);
    }
    fn shade(&mut self, points: &[(f32, f32)], shader: Option<Shader<'static>>) {
        let (Some(p), Some(shader)) = (shape(points), shader) else { return };
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        self.px.fill_path(&p, &paint, FillRule::Winding, self.at, None);
    }
    fn line(&mut self, a: (f32, f32), b: (f32, f32), wide: f32, c: [u8; 3], alpha: f32) {
        let mut path = PathBuilder::new();
        path.move_to(a.0, a.1);
        path.line_to(b.0, b.1);
        let Some(p) = path.finish() else { return };
        let mut paint = Paint::default();
        paint.set_color(colour(c, alpha));
        paint.anti_alias = true;
        self.px.stroke_path(&p, &paint, &Stroke { width: wide, ..Default::default() }, self.at, None);
    }
    fn glow(&mut self, x: f32, y: f32, radius: f32, c: [u8; 3], a: f32) {
        let stops = vec![GradientStop::new(0.0, colour(c, a)), GradientStop::new(1.0, colour(c, 0.0))];
        let Some(shader) =
            RadialGradient::new(Point::from_xy(x, y), 0.0, Point::from_xy(x, y), radius, stops, SpreadMode::Pad, Transform::identity())
        else {
            return;
        };
        let paint = Paint { shader, anti_alias: true, ..Default::default() };
        if let Some(r) = tiny_skia::Rect::from_xywh(x - radius, y - radius, radius * 2.0, radius * 2.0) {
            self.px.fill_rect(r, &paint, self.at, None);
        }
    }
}
fn upright(y0: f32, y1: f32, a: [u8; 3], b: [u8; 3]) -> Option<Shader<'static>> {
    LinearGradient::new(
        Point::from_xy(0.0, y0),
        Point::from_xy(0.0, y1),
        vec![GradientStop::new(0.0, colour(a, 1.0)), GradientStop::new(1.0, colour(b, 1.0))],
        SpreadMode::Pad,
        Transform::identity(),
    )
}

/// One stick: thick at the ground, a point at the top, bending in towards the middle of the avenue.
fn stick(c: &mut Canvas, from: (f32, f32), height: f32, bend: f32, wide: f32, tone: [u8; 3], light: [u8; 3]) {
    let mid = (from.0 + bend * 0.28, from.1 - height * 0.58);
    let top = (from.0 + bend, from.1 - height);
    let half = wide / 2.0;
    c.fill(&[(from.0 - half, from.1), (mid.0 - half * 0.7, mid.1), top, (mid.0 + half * 0.7, mid.1), (from.0 + half, from.1)], tone, 1.0);
    // Light from the upper left.
    c.fill(
        &[(from.0 - half, from.1), (mid.0 - half * 0.7, mid.1), top, (mid.0 - half * 0.2, mid.1), (from.0 - half * 0.35, from.1)],
        light,
        0.85,
    );
}

/// One wall of the avenue. `lean` is +1 for the left wall (bending right) and -1 for the right.
fn wall(c: &mut Canvas, x: f32, lean: f32, ground: f32, much: f32, depth: f32, seed: u32) {
    let mut r = Rand::new(seed);
    let mut rnd = |a: f32, b: f32| a + r.next() as f32 * (b - a);
    let n = (12.0 + much * 120.0) as usize;
    const TONES: [([u8; 3], [u8; 3]); 4] =
        [([74, 48, 36], [128, 88, 58]), ([96, 66, 42], [166, 120, 74]), ([58, 40, 36], [104, 74, 62]), ([120, 88, 52], [196, 156, 96])];
    for i in 0..n {
        let k = i as f32 / n as f32;
        let at = x + rnd(-70.0, 70.0);
        let height = (130.0 + much * 210.0) * rnd(0.6, 1.0) * depth;
        let bend = lean * (30.0 + much * 80.0) * rnd(0.4, 1.3) * depth + rnd(-16.0, 16.0);
        let base = ground + rnd(-10.0, 14.0) - (1.0 - k) * 14.0;
        let (tone, light) = TONES[(rnd(0.0, 3.99)) as usize];
        stick(c, (at, base), height, bend, rnd(4.0, 9.0) * depth, tone, light);
    }
    // Loose ones lying at its foot.
    for _ in 0..(6.0 + much * 30.0) as usize {
        let from = (x + rnd(-100.0, 100.0), ground + rnd(0.0, 22.0));
        let to = (from.0 + rnd(-60.0, 60.0), from.1 + rnd(-8.0, 8.0));
        c.line(from, to, rnd(2.0, 4.5), [86, 60, 40], 1.0);
    }
}

/// The bird of the app's icon, looking back over its wing with a chip in its beak. Drawn in a 1000 square.
fn bird(c: &mut Canvas, at: (f32, f32), size: f32, flip: bool) {
    const HEAD: [(f32, f32); 15] = [
        (132.0, 372.0),
        (464.0, 346.0),
        (442.0, 236.0),
        (232.0, 252.0),
        (430.0, 138.0),
        (520.0, 84.0),
        (646.0, 74.0),
        (884.0, 30.0),
        (722.0, 156.0),
        (928.0, 186.0),
        (724.0, 262.0),
        (736.0, 372.0),
        (764.0, 404.0),
        (520.0, 369.0),
        (214.0, 429.0),
    ];
    #[rustfmt::skip]
    const BODY: [(f32, f32); 20] = [(800.0, 443.0), (892.0, 546.0), (756.0, 748.0), (560.0, 850.0), (430.0, 838.0), (178.0, 974.0), (262.0, 860.0), (52.0, 866.0), (306.0, 730.0), (640.0, 744.0), (300.0, 694.0), (110.0, 690.0), (288.0, 612.0), (712.0, 652.0), (284.0, 570.0), (84.0, 512.0), (254.0, 490.0), (676.0, 558.0), (240.0, 458.0), (520.0, 403.0)];
    let k = size / 1000.0;
    let t = if flip { Transform::from_row(-k, 0.0, 0.0, k, at.0 + size, at.1) } else { Transform::from_row(k, 0.0, 0.0, k, at.0, at.1) };
    let white = [244, 247, 255];
    c.fill_in(&HEAD, white, 1.0, t);
    c.fill_in(&BODY, white, 1.0, t);
    let deep = [20, 26, 52];
    c.fill_in(&[(486.0, 164.0), (632.0, 150.0), (604.0, 214.0), (516.0, 212.0)], deep, 1.0, t);
    c.fill_in(&[(566.0, 161.0), (589.0, 184.0), (566.0, 207.0), (543.0, 184.0)], [99, 230, 255], 1.0, t);
    // The line of the beak.
    c.fill_in(&[(437.0, 90.0), (463.0, 90.0), (462.0, 346.0), (436.0, 346.0)], deep, 0.0, t);
    // Legs.
    for x in [430.0, 560.0] {
        c.fill_in(
            &[(x, 830.0), (x + 34.0, 836.0), (x + 16.0, 980.0), (x + 58.0, 1000.0), (x - 40.0, 1000.0), (x - 8.0, 980.0)],
            [230, 190, 110],
            1.0,
            t,
        );
    }
    // The chip.
    let chip = t.pre_translate(222.0, 260.0).pre_rotate(-16.0);
    c.fill_in(&[(-21.0, -59.0), (59.0, -59.0), (59.0, 59.0), (-59.0, 59.0), (-59.0, -21.0)], [99, 230, 255], 1.0, chip);
}

const BLUES: [[u8; 3]; 4] = [[40, 102, 255], [30, 70, 200], [99, 190, 255], [60, 130, 255]];

/// One ornament, about `s` across, lying on the ground.
fn thing(c: &mut Canvas, kind: usize, x: f32, y: f32, s: f32, seed: u32) {
    let mut r = Rand::new(seed);
    let mut rnd = |a: f32, b: f32| a + r.next() as f32 * (b - a);
    let turn = Transform::from_translate(x, y).pre_rotate(rnd(-50.0, 50.0)).pre_scale(s / 30.0, s / 30.0);
    let blue = BLUES[rnd(0.0, 3.99) as usize];
    // Its shadow.
    c.fill(&[(x - s * 0.5, y + s * 0.3), (x, y + s * 0.16), (x + s * 0.55, y + s * 0.32), (x, y + s * 0.46)], [0, 0, 0], 0.42);
    match kind {
        // A feather: two sharp halves and its quill.
        0 => {
            c.fill_in(&[(-22.0, 6.0), (-6.0, -7.0), (8.0, -9.0), (22.0, -6.0), (6.0, 0.0)], blue, 1.0, turn);
            c.fill_in(&[(-22.0, 6.0), (6.0, 0.0), (22.0, -6.0), (10.0, 4.0), (-8.0, 8.0)], [20, 40, 130], 1.0, turn);
            c.fill_in(&[(-27.0, 8.0), (22.0, -6.5), (22.0, -5.0), (-26.0, 10.0)], [214, 228, 255], 1.0, turn);
        }
        // A bottle cap: a crimped ring.
        1 => {
            let ring: Vec<(f32, f32)> = (0..24)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 24.0;
                    let rr = if i % 2 == 0 { 15.0 } else { 12.5 };
                    (a.cos() * rr, a.sin() * rr * 0.6)
                })
                .collect();
            c.fill_in(&ring, blue, 1.0, turn);
            let top: Vec<(f32, f32)> = (0..12)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 12.0;
                    (a.cos() * 8.0, a.sin() * 4.6 - 1.0)
                })
                .collect();
            c.fill_in(&top, [190, 216, 255], 1.0, turn);
        }
        // Sea glass.
        2 => {
            c.fill_in(&[(-13.0, 2.0), (-5.0, -10.0), (10.0, -7.0), (14.0, 4.0), (-2.0, 8.0)], [70, 214, 220], 0.82, turn);
            c.fill_in(&[(-5.0, -10.0), (10.0, -7.0), (1.0, -1.0)], [200, 250, 255], 0.9, turn);
        }
        // A pale pebble.
        3 => {
            c.fill_in(&[(-12.0, 3.0), (-9.0, -5.0), (1.0, -8.0), (11.0, -4.0), (12.0, 3.0), (2.0, 7.0)], [178, 184, 204], 1.0, turn);
            c.fill_in(&[(-9.0, -5.0), (1.0, -8.0), (11.0, -4.0), (0.0, -2.0)], [228, 232, 244], 1.0, turn);
        }
        // A crystal, standing.
        4 => {
            let up = Transform::from_translate(x, y).pre_rotate(rnd(-14.0, 14.0)).pre_scale(s / 30.0, s / 30.0);
            c.fill_in(&[(-9.0, 2.0), (-7.0, -18.0), (0.0, -27.0), (0.0, 8.0)], [120, 196, 255], 1.0, up);
            c.fill_in(&[(9.0, 2.0), (7.0, -18.0), (0.0, -27.0), (0.0, 8.0)], blue, 1.0, up);
            c.glow(x, y - s * 0.5, s * 0.9, [99, 190, 255], 0.22);
        }
        // A coin.
        5 => {
            let oct = |rr: f32| {
                (0..8)
                    .map(move |i| {
                        let a = (i as f32 + 0.5) * std::f32::consts::TAU / 8.0;
                        (a.cos() * rr, a.sin() * rr * 0.62)
                    })
                    .collect::<Vec<_>>()
            };
            c.fill_in(&oct(14.0), [186, 134, 40], 1.0, turn);
            c.fill_in(&oct(11.0).iter().map(|p| (p.0, p.1 - 2.0)).collect::<Vec<_>>(), [246, 204, 96], 1.0, turn);
            c.fill_in(&[(0.0, -8.0), (3.0, -2.0), (0.0, 3.0), (-3.0, -2.0)], [255, 240, 190], 1.0, turn);
        }
        // A flower: five pointed petals.
        _ => {
            let up = Transform::from_translate(x, y - s * 0.2).pre_scale(s / 30.0, s / 30.0 * 0.78);
            for i in 0..5 {
                let t = up.pre_rotate(i as f32 * 72.0 + rnd(-6.0, 6.0));
                c.fill_in(
                    &[(0.0, 0.0), (-6.0, -9.0), (0.0, -16.0), (6.0, -9.0)],
                    if i % 2 == 0 { [150, 180, 255] } else { [120, 150, 250] },
                    1.0,
                    t,
                );
            }
            c.fill_in(&[(0.0, -4.0), (4.0, 0.0), (0.0, 4.0), (-4.0, 0.0)], [255, 214, 92], 1.0, up);
        }
    }
}

/// The whole picture. `new` of each kind are lit up as just added.
/// The bird alone on nothing, for the one that lives on Home.
pub fn sprite(size: u32, right: bool) -> Option<Px> {
    let mut c = Canvas { px: Pixmap::new(size, size)?, at: Transform::identity() };
    bird(&mut c, (0.0, 0.0), size as f32, right);
    let mut px = c.px.take();
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(Px { px, w: size, h: size })
}

pub fn paint(counts: Counts, new: Counts, w: u32, h: u32) -> Option<Px> {
    let mut c = Canvas { px: Pixmap::new(w.max(16), h.max(16))?, at: Transform::identity() };
    // The scene stands on the bottom edge, with what matters (from the moon to the pile) always in it; sky and ground go on
    // past it on every side.
    let k = (h as f32 / 720.0).min(w as f32 / 1300.0);
    c.at = Transform::from_row(k, 0.0, 0.0, k, w as f32 / 2.0 - 820.0 * k, h as f32 - 805.0 * k);
    let total: usize = counts.iter().sum();
    let much = (total as f32 / 140.0).min(1.0).sqrt();
    let ground = 560.0;
    let (left, right) = (-900.0, VW + 900.0);
    c.shade(&[(left, -900.0), (right, -900.0), (right, ground), (left, ground)], upright(-100.0, ground, [8, 12, 30], [34, 52, 104]));
    let mut r = Rand::new(11);
    for _ in 0..160 {
        let (x, y, s) = (left + r.next() as f32 * (right - left), r.next() as f32 * 380.0, 1.0 + r.next() as f32 * 1.6);
        c.fill(&[(x, y - s), (x + s, y), (x, y + s), (x - s, y)], [206, 220, 255], 0.3 + r.next() as f32 * 0.5);
    }
    c.glow(1270.0, 150.0, 260.0, [150, 180, 255], 0.30);
    let moon: Vec<(f32, f32)> = (0..40)
        .map(|i| {
            let a = i as f32 * std::f32::consts::TAU / 40.0;
            (1270.0 + a.cos() * 46.0, 150.0 + a.sin() * 46.0)
        })
        .collect();
    c.fill(&moon, [232, 238, 255], 1.0);
    // Far trees, two rows of pointed shapes.
    for (row, (tone, base, tall)) in [([24, 36, 76], 520.0, 190.0), ([16, 26, 56], 545.0, 140.0)].into_iter().enumerate() {
        let mut r = Rand::new(31 + row as u32);
        let mut x = left;
        while x < right {
            let (half, up) = (26.0 + r.next() as f32 * 40.0, tall * (0.45 + r.next() as f32 * 0.6));
            c.fill(
                &[
                    (x - half, base + 40.0),
                    (x - half * 0.35, base - up * 0.45),
                    (x - half * 0.55, base - up * 0.42),
                    (x, base - up),
                    (x + half * 0.55, base - up * 0.42),
                    (x + half * 0.35, base - up * 0.45),
                    (x + half, base + 40.0),
                ],
                tone,
                1.0,
            );
            x += half * 1.25;
        }
    }
    c.shade(
        &[(left, ground - 6.0), (right, ground - 14.0), (right, VH + 200.0), (left, VH + 200.0)],
        upright(ground, VH, [46, 40, 62], [14, 14, 30]),
    );
    c.glow(800.0, ground + 90.0, 520.0, [96, 130, 255], 0.16);

    // The avenue: a wall on either side, the far ends smaller.
    wall(&mut c, 705.0, 1.0, ground + 14.0, much, 0.82, 5);
    wall(&mut c, 935.0, -1.0, ground + 14.0, much, 0.82, 6);
    wall(&mut c, 610.0, 1.0, ground + 70.0, much, 1.0, 7);
    wall(&mut c, 1030.0, -1.0, ground + 70.0, much, 1.0, 8);

    // The things, laid out in front: rings round the entrance, the newest nearest.
    let mut list: Vec<(usize, usize, bool)> = vec![];
    for (kind, n) in counts.iter().enumerate() {
        for i in 0..*n {
            list.push((kind, i, i + new[kind] >= *n));
        }
    }
    // Mixed, but the same each time.
    list.sort_by_key(|x| (x.2, id(("bower", x.0 as u32, x.1 as u32))));
    let shown = list.len().min(260);
    let skip = list.len() - shown;
    let mut spots: Vec<(f32, f32, usize)> = (0..shown)
        .map(|i| {
            // A sunflower's spiral, squashed flat, keeps them apart.
            let at = i as f32 + 0.5;
            let radius = (at / 260.0).sqrt();
            let angle = at * 2.399_963;
            (820.0 + angle.cos() * radius * 600.0, ground + 132.0 + angle.sin() * radius * 76.0, i)
        })
        .collect();
    spots.sort_by(|a, b| a.1.total_cmp(&b.1));
    for (x, y, i) in spots {
        // The newest are the last of the list; put them in the middle.
        let (kind, n, fresh) = list[skip + shown - 1 - i];
        let near = 0.8 + (y - ground - 56.0) / 152.0 * 0.5;
        if fresh {
            c.glow(x, y, 44.0, [255, 230, 150], 0.5);
        }
        thing(&mut c, kind, x, y, 30.0 * near, (id(("bower thing", kind as u32, n as u32)) >> 16) as u32);
    }
    bird(&mut c, (318.0, ground - 190.0), 270.0, true);

    let (w, h) = (c.px.width(), c.px.height());
    let mut px = c.px.take();
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(Px { px, w, h })
}

/* ---------- The page ---------- */

fn seen(data: &Path) -> Counts {
    crate::base::kept_in(&data.join("bower.json"))
}

pub struct BowerPage {
    counts: Counts,
    new: Counts,
    picture: Option<Rc<Pic>>,
    /// The size last asked for, and the painting under way.
    asked: (u32, u32),
    painting: Option<mpsc::Receiver<Option<Px>>>,
    body: crate::pages::Body,
}

impl App {
    /// The story of one kind of thing in the bower.
    fn tell_bower(&mut self, kind: usize, at: R) {
        let told = self.bower_story(kind);
        let mut o = crate::boxes::Options::new(KINDS[kind].0, at);
        if told.is_empty() {
            o.add("egg", "Nothing yet", |_| {});
        }
        for (line, note) in told {
            let short: String = line.chars().take(60).collect();
            o.add(if note.is_some() { "file-text" } else { "flag" }, &short, move |a| {
                if let Some(p) = &note {
                    a.open_note(p, None);
                }
            });
        }
        self.open(o);
    }
    pub fn open_bower(&mut self) {
        self.s.add("bower");
        let counts = self.bower_counts();
        let old = seen(&self.data);
        let mut new = [0; 7];
        // The first time, nothing is singled out.
        if old != [0; 7] {
            for i in 0..7 {
                new[i] = counts[i].saturating_sub(old[i]);
            }
        }
        let _ = crate::base::keep_in(&self.data.join("bower.json"), &counts);
        self.page(BowerPage { counts, new, picture: None, asked: (0, 0), painting: None, body: Default::default() });
    }
}

impl View for BowerPage {
    fn name(&self) -> &'static str {
        "bower"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!("bower {:?}, new {:?}", self.counts, self.new)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        crate::pages::page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let total: usize = self.counts.iter().sum();
        let added: usize = self.new.iter().sum();
        let y = a.page_head("The bower", "", vec![]);
        let wide = w - edge * 2.0;
        let high = (h - y - a.m(120.0, 170.0)).max(200.0 * u);
        let frame = r(edge, y, wide, high);
        let size = (frame.w.round() as u32, frame.h.round() as u32);
        // Painted on the side: the page is there at once, and the picture a moment later.
        if let Some(job) = &self.painting {
            match job.try_recv() {
                Ok(p) => {
                    self.picture = p.and_then(|p| crate::pics::at_once(&a.g, &p));
                    self.painting = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => self.painting = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.painting.is_none() && self.asked != size {
            self.asked = size;
            let (counts, new, wake) = (self.counts, self.new, a.wake.clone());
            if a.testing {
                self.picture = paint(counts, new, size.0, size.1).and_then(|p| crate::pics::at_once(&a.g, &p));
            } else {
                let (send, job) = mpsc::channel();
                self.painting = Some(job);
                std::thread::spawn(move || {
                    let _ = send.send(paint(counts, new, size.0, size.1));
                    wake();
                });
            }
        }
        match &self.picture {
            Some(pic) => a.g.image(pic, frame, 18.0 * u, 1.0, (0.5, 0.5)),
            None => a.g.block(frame, 18.0 * u, rgba(14, 20, 44, 0.9)),
        }
        a.g.text(name_of(total), frame.x + 24.0 * u, frame.y + 20.0 * u, font(a.m(19.0, 28.0)).bold(), wide, white(1.0));
        let said = match (total, added) {
            (0, _) => "Finish anything and the first thing appears: tick a to-do, answer cards, write a note.".to_string(),
            (_, 0) => format!("{total} things collected."),
            (_, n) => format!("{total} things collected, {n} since you last looked."),
        };
        a.g.text(&said, frame.x + 24.0 * u, frame.y + a.m(50.0, 66.0), font(a.m(12.5, 16.0)), wide - 48.0 * u, white(0.8));
        // What it's made of, in columns under the picture.
        let cols = ((wide / a.m(260.0, 360.0)) as usize).clamp(1, 7);
        let cw = wide / cols as f32;
        for (i, (what, why)) in KINDS.iter().enumerate() {
            let x = edge + (i % cols) as f32 * cw;
            let ly = frame.bottom() + 12.0 * u + (i / cols) as f32 * a.m(36.0, 48.0);
            a.g.text(
                &format!("{} {what}", self.counts[i]),
                x,
                ly,
                font(a.m(12.5, 16.0)).weight(700),
                cw - 8.0 * u,
                if self.counts[i] > 0 { white(0.95) } else { white(0.45) },
            );
            a.g.text(why, x, ly + a.m(16.0, 21.0), font(a.m(10.5, 13.5)), cw - 8.0 * u, white(0.55));
            let key = id(("bower story", i));
            let b = r(x - 6.0 * u, ly - 4.0 * u, cw - 4.0 * u, a.m(34.0, 44.0));
            a.ui.row = 5 + (i / cols) as u32;
            a.ui.put(&a.g, key, b, act(move |a| a.tell_bower(i, b))).first = i == 0;
            a.ring(key, b, 10.0 * u);
        }
        a.draw_hints(&self.hints(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_paints_and_grows() {
        let none = paint([0; 7], [0; 7], 320, 160).unwrap();
        let full = paint([40, 20, 30, 20, 10, 5, 10], [3, 0, 0, 0, 0, 0, 0], 320, 160).unwrap();
        assert_eq!(none.px.len(), 320 * 160 * 4);
        assert!(none.px != full.px);
        assert_eq!(name_of(0), "A patch of bare ground");
        assert_eq!(name_of(500), "The finest bower in the forest");
    }
    /// For looking at it: BB_BOWER=<file.png> cargo test a_picture_to_look_at -- --ignored
    #[test]
    #[ignore]
    fn a_picture_to_look_at() {
        let to = std::env::var("BB_BOWER").expect("BB_BOWER");
        let p = paint([44, 18, 26, 30, 12, 9, 14], [3, 1, 0, 0, 1, 0, 0], 1600, 800).unwrap();
        let mut px = Pixmap::new(p.w, p.h).unwrap();
        px.data_mut().copy_from_slice(&p.px);
        for c in px.data_mut().chunks_exact_mut(4) {
            c.swap(0, 2);
        }
        px.save_png(to).unwrap();
    }
}
