//! What's drawn behind the stars, like a plate from an old star atlas: two hemispheres with a rim that is the year, the figures, the moon
//! as it is tonight, and what the stars mean.
use super::{figures::*, place::RIM, *};
use crate::base::{DAY, MONTHS, Within, amount, civil, days_from};
use std::{
    borrow::Cow,
    f32::consts::{PI, TAU},
    fmt::Write,
};

pub const IVORY: Colour = rgba(239, 228, 201, 1.0);
pub const GOLD: Colour = rgba(232, 192, 122, 1.0);
const NIGHT: Colour = rgba(10, 16, 41, 1.0);

fn key(what: &str, n: usize) -> u64 {
    id(("sky art", what, n))
}
pub fn with(c: Colour, a: f32) -> Colour {
    [c[0], c[1], c[2], a]
}
/// The day of the year, from 0.
pub fn day_of_year(t: i64) -> i64 {
    let (y, ..) = civil(t);
    t.div_euclid(DAY) - days_from(y, 1, 1)
}
/// Where a day is on the rim: the year begins at the top.
pub fn on_rim(day: i64) -> f32 {
    day as f32 / 366.0 * TAU - PI / 2.0
}
/// How far the moon is on its way from new moon (0) over full moon (0.5) to the next one.
fn moon(t: i64) -> f64 {
    // The new moon of 6 January 2000, and how long it takes until the next one on average.
    ((t as f64 / 86400.0 - 10962.76) / 29.530588853).rem_euclid(1.0)
}
/// What to say about the moon.
fn moon_says(t: i64) -> String {
    let p = moon(t);
    let days = |to: f64| ((to - p).rem_euclid(1.0) * 29.53).round() as i64;
    let near = |to: f64| ((p - to + 0.5).rem_euclid(1.0) - 0.5).abs() * 29.53 < 1.0;
    if near(0.5) {
        "Full moon".into()
    } else if near(0.0) {
        "New moon".into()
    } else if p < 0.5 {
        format!("Full in {}", amount(days(0.5).max(1) as usize, "day"))
    } else {
        format!("New in {}", amount(days(1.0).max(1) as usize, "day"))
    }
}
/// The part of the moon that's lit, 100 from its middle.
fn lit_part(p: f64) -> String {
    let (grows, k) = (p < 0.5, (p * std::f64::consts::TAU).cos());
    let mut s = String::from("M");
    let mut to = |x: f64, y: f64, first: bool| {
        let _ = write!(s, "{}{:.2} {:.2}", if first { "" } else { "L" }, x * 100.0, y * 100.0);
    };
    let side = if grows { 1.0 } else { -1.0 };
    for i in 0..=60 {
        let a = i as f64 / 60.0 * std::f64::consts::PI;
        to(side * a.sin(), -a.cos(), i == 0);
    }
    for i in 0..=60 {
        let a = (1.0 - i as f64 / 60.0) * std::f64::consts::PI;
        to(side * k * a.sin(), -a.cos(), false);
    }
    s + "Z"
}
fn round(s: &mut String, r: f32) {
    let _ = write!(s, "M{r} 0A{r} {r} 0 0 1 {} 0A{r} {r} 0 0 1 {r} 0Z", -r);
}
/// The strong lines of a rim, for a hemisphere of 1000.
fn rim() -> String {
    let (mut s, out) = (String::new(), 1000.0 * (1.0 + RIM));
    round(&mut s, 1000.0);
    round(&mut s, out);
    for m in 1..=12 {
        let a = on_rim(days_from(2028, m, 1) - days_from(2028, 1, 1));
        let _ = write!(s, "M{:.1} {:.1}L{:.1} {:.1}", a.cos() * 1000.0, a.sin() * 1000.0, a.cos() * out, a.sin() * out);
    }
    s
}
/// Its fine lines: a mark for every day.
fn days() -> String {
    let mut s = String::new();
    round(&mut s, 1000.0 + 170.0 * RIM);
    round(&mut s, 1000.0 + 905.0 * RIM);
    for d in 0..366 {
        let a = on_rim(d);
        let _ = write!(s, "M{:.1} {:.1}L{:.1} {:.1}", a.cos() * 1000.0, a.sin() * 1000.0, a.cos() * 1014.0, a.sin() * 1014.0);
    }
    s
}
/// The net over a hemisphere.
fn net() -> String {
    let mut s = String::new();
    for r in [250.0, 500.0, 750.0] {
        round(&mut s, r);
    }
    for i in 0..24 {
        let (a, from) = (i as f32 / 24.0 * TAU, if i % 2 == 0 { 250.0 } else { 750.0 });
        let _ = write!(s, "M{:.1} {:.1}L{:.1} {:.1}", a.cos() * from, a.sin() * from, a.cos() * 1000.0, a.sin() * 1000.0);
    }
    s
}
/// The path of the sun: a dashed circle that's a little off.
fn way() -> String {
    let mut s = String::new();
    for i in 0..120 {
        for (k, op) in [(0.0, 'M'), (0.3, 'L'), (0.6, 'L')] {
            let a = (i as f32 + k) / 120.0 * TAU;
            let _ = write!(s, "{op}{:.1} {:.1}", 90.0 + a.cos() * 760.0, -120.0 + a.sin() * 760.0);
        }
    }
    s
}
/// The milky way and the stars without a name, in dots like in an engraving.
fn dust(half: usize) -> String {
    let mut rand = crate::paint::Rand::new(77 + half as u32);
    let mut n = || rand.next() as f32;
    let mut s = String::new();
    let mut dot = |x: f32, y: f32, r: f32| {
        if x.hypot(y) < 985.0 {
            let _ = write!(s, "M{:.1} {:.1}", x + r, y);
            for k in 1..8 {
                let a = k as f32 / 8.0 * TAU;
                let _ = write!(s, "L{:.1} {:.1}", x + a.cos() * r, y + a.sin() * r);
            }
            s.push('Z');
        }
    };
    let (sa, ca) = (if half == 0 { -0.62f32 } else { -0.55 }).sin_cos();
    for _ in 0..2100 {
        let (t, k) = (n() * 2.0 - 1.0, (n() + n() + n() + n() - 2.0) * 0.62);
        let (x, y) = (t * 1.05, k * 0.42 + 0.12 * (t * 4.0).sin());
        let r = 1.0 + n() * 1.1;
        dot((x * ca - y * sa) * 1000.0, (x * sa + y * ca) * 1000.0, r);
    }
    for _ in 0..170 {
        let (a, d, r) = (n() * TAU, n().sqrt() * 970.0, 1.7 + n() * 2.2);
        dot(a.cos() * d, a.sin() * d, r);
    }
    s
}
/// A star with this many points, 100 from its middle.
fn pointed(n: usize, inner: f32) -> String {
    let mut s = String::from("M");
    for i in 0..n * 2 {
        let (a, r) = (i as f32 * PI / n as f32 - PI / 2.0, if i % 2 == 0 { 100.0 } else { 100.0 * inner });
        let _ = write!(s, "{}{:.2} {:.2}", if i == 0 { "" } else { "L" }, a.cos() * r, a.sin() * r);
    }
    s + "Z"
}
/// How many points the star of a note has, and how far in it goes between them: the more links, the more points.
fn points(links: usize) -> (usize, f32) {
    match links {
        8.. => (8, 0.46),
        5..8 => (6, 0.44),
        2..5 => (5, 0.42),
        _ => (4, 0.34),
    }
}
/// The same as `star`, for the list of what's drawn together. p: one point on this screen.
pub fn stars(list: &mut Vec<Thread>, links: usize, (x, y): (f32, f32), size: f32, turn: f32, c: Colour, p: f32) {
    let (n, inner) = points(links);
    list.push(Thread::star(x, y, size, n, inner, turn * PI / n as f32, c));
    if n > 5 && size > 5.0 * p {
        list.push(Thread::dot(x, y, size * 0.21, with(NIGHT, c[3])));
    }
}
/// A star the way star charts draw them. x, y, how large, turned by how much, in which colour.
pub fn star(a: &mut App, links: usize, (x, y): (f32, f32), size: f32, turn: f32, c: Colour) {
    let (n, inner) = points(links);
    if turn != 0.0 {
        a.g.save();
        a.g.spin(x, y, turn * 180.0 / n as f32);
    }
    if !a.g.stamp(key("star", n), || Cow::Owned(pointed(n, inner)), (x, y), size / 100.0, c) {
        a.ui.moving = true;
    }
    if turn != 0.0 {
        a.g.restore();
    }
    // The brightest have a hole in the middle, like in old charts.
    if n > 5 && size > 5.0 * a.px() {
        a.g.dot(x, y, size * 0.21, with(NIGHT, c[3]));
    }
}
/// Marks around a circle, for the web of one note.
fn orbit() -> String {
    let mut s = String::new();
    round(&mut s, 1000.0);
    for i in 0..120 {
        let (a, k) = (i as f32 / 120.0 * TAU, if i % 10 == 0 { 1034.0 } else { 1016.0 });
        let _ = write!(s, "M{:.1} {:.1}L{:.1} {:.1}", a.cos() * 1000.0, a.sin() * 1000.0, a.cos() * k, a.sin() * k);
    }
    s
}
/// which: 0 for the inner ring, 1 for the outer one.
pub fn draw_orbit(a: &mut App, which: usize, (x, y): (f32, f32), r: f32, k: f32) {
    if !a.g.etch(key("orbit", which), || Cow::Owned(orbit()), (x, y), r / 1000.0, Some(0.9 * a.px()), with(IVORY, 0.34 * k)) {
        a.ui.moving = true;
    }
}

/// Everything the drawing needs to know.
pub struct Chart<'a> {
    pub sky: &'a Heaven,
    pub halves: &'a [(f32, f32, f32)],
    pub groups: &'a [(f32, f32, f32)],
    pub free: &'a [(f32, f32, usize)],
    /// The camera: what's in the middle, where that is on the screen, and how large everything is.
    pub mid: (f32, f32),
    pub centre: (f32, f32),
    pub scale: f32,
    /// How much of it is there.
    pub there: f32,
    pub born: f64,
    /// The figure that shines, and how much the others step back.
    pub lit: Option<usize>,
    pub back: f32,
    /// Days on the rims on which notes were changed: which hemisphere, which day, how many.
    pub marks: &'a [(usize, i64, usize)],
    /// The day on which the star you're on was changed: hemisphere, day of the year, moment.
    pub mark: Option<(usize, i64, i64)>,
}
impl Chart<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.centre.0 + (x - self.mid.0) * self.scale, self.centre.1 + (y - self.mid.1) * self.scale)
    }
    /// The small rounds between or beside the hemispheres: the moon above, and what the stars mean below.
    pub fn small(halves: &[(f32, f32, f32)]) -> Option<[(f32, f32, f32); 2]> {
        let (x, y, r) = *halves.first()?;
        let r = r * (1.0 + RIM);
        Some(if halves.len() > 1 {
            // Exactly as large as fits between two circles that nearly touch.
            let half = halves[1].0;
            let q = (half * half + 2.0 * r * r - 2.0 * r * r) / (4.0 * r) * 0.9;
            let d = r - q;
            [(0.0, -d, q), (0.0, d, q)]
        } else {
            let (q, far) = (r * 0.2, r * 1.26);
            [(x + far * 0.82, y - far * 0.57, q), (x + far * 0.82, y + far * 0.57, q)]
        })
    }
    pub fn draw(&self, a: &mut App, dots: &mut Vec<Thread>) {
        let (p, s) = (a.px(), self.scale);
        let mut ready = true;
        // It opens like an instrument: the rims turn into place, then the figures are drawn, line by line.
        let since = |wait: f32, secs: f32| {
            if a.less || a.testing && a.t - self.born > 3.0 {
                1.0
            } else {
                smooth((((a.t - self.born) as f32 - wait) / secs).within(0.0, 1.0))
            }
        };
        let (open, turn) = (since(0.0, 0.5), 1.0 - glide(since(0.0, 1.1)));
        let born: Vec<[f32; 3]> =
            (0..self.groups.len()).map(|g| [0.0, 0.16, 0.34].map(|w| since(0.22 + g as f32 * 0.045 + w, 0.45))).collect();
        if (a.t - self.born) < 2.2 && !a.less {
            a.ui.moving = true;
        }
        let quiet = 1.0 - 0.42 * self.back;
        a.g.save();
        a.g.fade(self.there * open);
        for (half, (x, y, r)) in self.halves.iter().enumerate() {
            let ((x, y), r) = (self.at(*x, *y), r * s);
            let out = r * (1.0 + RIM);
            if x + out < 0.0 || x - out > a.g.w || y + out < 0.0 || y - out > a.g.h {
                continue;
            }
            a.g.disc(x, y, out, (x, y), out, &[(0.0, with(NIGHT, 0.92)), (1.0, with(NIGHT, 0.92))]);
            a.g.disc(
                x,
                y,
                r,
                (x, y - r * 0.12),
                r * 1.16,
                &[(0.0, rgba(32, 50, 106, 0.96)), (0.62, rgba(20, 32, 74, 0.96)), (1.0, rgba(12, 20, 50, 0.96))],
            );
            let k = r / 1000.0;
            let mut art = |what: &str, n: usize, d: &dyn Fn() -> String, w: Option<f32>, c: Colour| {
                ready &= a.g.etch(key(what, n), || Cow::Owned(d()), (x, y), k, w.map(|w| w * p), c)
            };
            art("dust", half, &|| dust(half), None, with(IVORY, 0.26 * quiet));
            art("net", 0, &net, Some(0.6), with(IVORY, 0.10));
            art("way", 0, &way, Some(0.8), with(GOLD, 0.26 * quiet));
            // The rims turn against each other when it opens.
            let way = if half == 0 { -1.0 } else { 1.0 };
            a.g.save();
            a.g.spin(x, y, turn * 62.0 * way);
            let mut art = |what: &str, d: &dyn Fn() -> String, w: f32, c: Colour| {
                ready &= a.g.etch(key(what, 0), || Cow::Owned(d()), (x, y), k, Some(w * p), c)
            };
            art("days", &days, 0.55, with(IVORY, 0.42));
            art("rim", &rim, 1.15, with(IVORY, 0.72));
            let size = ((r * RIM * 0.36).within(5.0 * a.dpi, 26.0 * a.dpi) * 2.0).round() / 2.0;
            if size > 7.0 * a.dpi {
                for m in 0..12usize {
                    let from = days_from(2028, 1, 1);
                    let first = days_from(2028, m as i64 + 1, 1) - from;
                    let next = if m == 11 { 366 } else { days_from(2028, m as i64 + 2, 1) - from };
                    let mid = (on_rim(first) + on_rim(next)) / 2.0;
                    let low = mid.sin() > 0.15;
                    // The letters stand in the middle of the rim, from whichever side they're read.
                    let at = r * (1.0 + RIM * 0.545) + if low { size * 0.36 } else { -size * 0.36 };
                    let (px, py) = (x + mid.cos() * at, y + mid.sin() * at);
                    if turn < 0.01 && (px < -90.0 * p || px > a.g.w + 90.0 * p || py < -60.0 * p || py > a.g.h + 60.0 * p) {
                        continue;
                    }
                    a.g.say_round(&MONTHS[m].to_uppercase(), font(size).weight(500), (x, y), at, mid, low, size * 0.22, with(IVORY, 0.62));
                }
            }
            a.g.restore();
            // The days on which you changed something, and today.
            for (_, day, many) in self.marks.iter().filter(|m| m.0 == half) {
                let ang = on_rim(*day);
                let d = r * (1.0 - 0.012) - 1.0 * p;
                a.g.dot(x + ang.cos() * d, y + ang.sin() * d, (1.2 + 0.5 * (*many as f32).sqrt().min(3.0)) * p, with(GOLD, 0.8 * quiet));
            }
            if let Some((_, day, t)) = self.mark.filter(|m| m.0 == half) {
                let ang = on_rim(day);
                let (dx, dy) = (ang.cos(), ang.sin());
                a.g.ring(x + dx * r * 0.988, y + dy * r * 0.988, 5.0 * p, 1.4 * p, GOLD);
                a.g.line(x + dx * r, y + dy * r, x + dx * out, y + dy * out, 1.6 * p, GOLD);
                let (year, m, d) = civil(t);
                let month = &MONTHS[m as usize - 1][..3];
                let says = if year == civil(a.now).0 { format!("{d} {month}") } else { format!("{d} {month} {year}") };
                let size = ((r * RIM * 0.42).within(9.0 * a.dpi, 16.0 * a.dpi) * 2.0).round() / 2.0;
                let v = a.g.words(&says, font(size).weight(700).centre(), 120.0 * a.dpi);
                let (tx, ty) = (x + dx * (out + 14.0 * p + size), y + dy * (out + 4.0 * p + size));
                a.g.say(&v, tx - 60.0 * a.dpi, ty - v.h / 2.0, GOLD);
            }
            let ang = on_rim(day_of_year(a.now));
            let (hx, hy) = (x + ang.cos() * out, y + ang.sin() * out);
            a.g.save();
            a.g.spin(hx, hy, ang.to_degrees() + 90.0);
            let w = (r * 0.019).within(4.0 * p, 11.0 * p);
            ready &= a.g.etch(key("hand", 0), || Cow::Borrowed("M0 22L-60 -76L60 -76Z"), (hx, hy), w / 60.0, None, with(GOLD, 0.95));
            a.g.restore();
        }
        // The figures.
        for (g, group) in self.sky.groups.iter().enumerate() {
            let Some((gx, gy, size)) = self.groups.get(g).copied() else { continue };
            let ((x, y), r) = (self.at(gx, gy), size * s);
            if x + r * 1.2 < 0.0 || x - r * 1.2 > a.g.w || y + r * 1.2 < 0.0 || y - r * 1.2 > a.g.h {
                continue;
            }
            let on = a.ui.ease(id(("sky figure", g)), (self.lit == Some(g)) as u8 as f32, 0.28);
            let [b, f, h] = born[g];
            // Drawings you're close to step back a little, because you look at the notes then.
            let far = 1.0 - 0.34 * ((r / a.g.h - 0.24) / 0.2).within(0.0, 1.0);
            let strong = (1.0 + 0.62 * on) * (1.0 - 0.45 * self.back * (1.0 - on)) * far * if group.stars == 0 { 0.74 } else { 1.0 };
            let (i, k, tint) = match group.figure {
                Some(i) => (i, r / 104.0, group.colour),
                None => (figure("rose"), super::place::ROSE * s / 100.0, GOLD),
            };
            let art = &FIGURES[i];
            let rose = group.figure.is_none();
            let mut line = |part: usize, d: &'static str, w: Option<f32>, c: Colour| {
                ready &= a.g.etch(key(art.name, part), || Cow::Borrowed(d), (x, y), k, w.map(|w| w * p), c)
            };
            if rose {
                line(4, art.shape, None, with(rgba(20, 32, 74, 1.0), 0.0));
                line(0, art.shape, None, with(tint, 0.52 * b * strong.min(1.2)));
            } else {
                line(0, art.shape, None, with(tint, (0.12 + 0.05 * on) * b * strong));
            }
            let pale = mix(tint, IVORY, 0.72);
            line(1, art.bold, Some(1.05), with(pale, (0.58 * strong).min(1.0) * b));
            line(2, art.fine, Some(0.7), with(pale, (0.42 * strong).min(0.9) * f));
            line(3, art.hatch, Some(0.55), with(mix(tint, IVORY, 0.35), (0.44 * strong).min(0.9) * h));
        }
        // Places where a note could still stand.
        let k = 0.34 * quiet * since(0.9, 0.5);
        for (x, y, g) in self.free {
            let (x, y) = self.at(*x, *y);
            if x > -4.0 && x < a.g.w + 4.0 && y > -4.0 && y < a.g.h + 4.0 {
                dots.push(Thread::dot(x, y, 1.35 * p, with(IVORY, if self.lit == Some(*g) { k * 1.8 } else { k })));
            }
        }
        if let Some([up, down]) = Self::small(self.halves) {
            let (moon, key) = (since(0.35, 0.7), since(0.55, 0.6));
            self.draw_moon(a, up, moon, quiet);
            self.draw_key(a, down, key, quiet);
        }
        a.g.restore();
        if !ready {
            a.ui.moving = true;
        }
    }
    fn plate(&self, a: &mut App, (x, y, r): (f32, f32, f32), k: f32) -> Option<(f32, f32, f32)> {
        let ((x, y), r) = (self.at(x, y), r * self.scale);
        if k < 0.01 || r < 22.0 * a.dpi || x + r < 0.0 || x - r > a.g.w || y + r < 0.0 || y - r > a.g.h {
            return None;
        }
        let p = a.px();
        a.g.disc(x, y, r, (x, y - r * 0.2), r * 1.2, &[(0.0, rgba(24, 38, 84, 0.96)), (1.0, rgba(11, 18, 46, 0.96))]);
        a.g.ring(x, y, r - 0.6 * p, 1.15 * p, with(IVORY, 0.7));
        a.g.ring(x, y, r - (r * 0.05).max(3.0 * p), 0.6 * p, with(IVORY, 0.4));
        Some((x, y, r))
    }
    /// The moon as it is tonight.
    fn draw_moon(&self, a: &mut App, at: (f32, f32, f32), k: f32, quiet: f32) {
        a.g.save();
        a.g.fade(k * (0.55 + 0.45 * quiet));
        if let Some((x, y, r)) = self.plate(a, at, k) {
            let p = a.px();
            let words = r > 46.0 * a.dpi;
            let (m, y) = if words { (r * 0.62, y - r * 0.12) } else { (r * 0.74, y) };
            let art = &FIGURES[figure("moon")];
            let phase = moon(a.now);
            a.g.disc(x, y, m, (x, y), m, &[(0.0, rgba(38, 54, 104, 1.0)), (1.0, rgba(28, 42, 86, 1.0))]);
            a.g.spark(x, y, m * 1.9, with(IVORY, 0.22 * (1.0 - (phase as f32 * 2.0 - 1.0).abs())));
            let mut ok = a.g.etch(
                key("moon lit", (phase * 60.0) as usize),
                || Cow::Owned(lit_part(phase)),
                (x, y),
                m / 100.0,
                None,
                rgba(243, 234, 210, 1.0),
            );
            let ink = rgba(70, 72, 96, 1.0);
            ok &= a.g.etch(key(art.name, 0), || Cow::Borrowed(art.shape), (x, y), m / 100.0, None, with(ink, 0.24));
            ok &= a.g.etch(key(art.name, 2), || Cow::Borrowed(art.fine), (x, y), m / 100.0, Some(0.7 * p), with(ink, 0.6));
            ok &= a.g.etch(key(art.name, 3), || Cow::Borrowed(art.hatch), (x, y), m / 100.0, Some(0.55 * p), with(ink, 0.5));
            a.g.ring(x, y, m, 0.8 * p, with(IVORY, 0.55));
            if !ok {
                a.ui.moving = true;
            }
            if words {
                let size = (r * 0.125).within(8.5 * a.dpi, 20.0 * a.dpi);
                let t = a.g.words(&moon_says(a.now), font(size).weight(600).centre(), r * 1.6);
                a.g.say(&t, x - r * 0.8, y + m + r * 0.055, with(IVORY, 0.86));
            }
        }
        a.g.restore();
    }
    /// What the stars mean.
    fn draw_key(&self, a: &mut App, at: (f32, f32, f32), k: f32, quiet: f32) {
        a.g.save();
        a.g.fade(k * (0.55 + 0.45 * quiet));
        if let Some((x, y, r)) = self.plate(a, at, k).filter(|p| p.2 > 46.0 * a.dpi) {
            let size = (r * 0.125).within(8.5 * a.dpi, 20.0 * a.dpi);
            let t = a.g.words("Links of a note", font(size).weight(600).centre(), r * 1.7);
            a.g.say(&t, x - r * 0.85, y - r * 0.56, with(IVORY, 0.86));
            for (i, (links, says)) in [(8, "8+"), (5, "5"), (2, "2"), (0, "0")].into_iter().enumerate() {
                let sx = x + (i as f32 - 1.5) * r * 0.37;
                star(a, links, (sx, y - r * 0.02), r * (0.135 - i as f32 * 0.017), 0.0, rgba(255, 246, 223, 1.0));
                let t = a.g.words(says, font(size).weight(500).centre(), r * 0.4);
                a.g.say(&t, sx - r * 0.2, y + r * 0.2, white(0.8));
            }
        }
        a.g.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_moon_is_right() {
        let at = |y, m, d| days_from(y, m, d) * DAY + 12 * 3600;
        // Full moons and new moons that are known.
        for (t, p) in [(at(2024, 4, 8), 0.0), (at(2026, 8, 12), 0.0), (at(2026, 8, 28), 0.5), (at(2025, 3, 14), 0.5), (at(2027, 8, 2), 0.0)]
        {
            let far = ((moon(t) - p + 0.5).rem_euclid(1.0) - 0.5).abs() * 29.53;
            assert!(far < 1.0, "{} is off by {far:.2} days", iso(t));
        }
        assert_eq!(moon_says(at(2026, 8, 28)), "Full moon");
        assert_eq!(moon_says(at(2026, 8, 12)), "New moon");
        assert!(moon_says(at(2026, 8, 20)).starts_with("Full in "), "{}", moon_says(at(2026, 8, 20)));
    }
    #[test]
    fn the_year_goes_once_around() {
        assert_eq!(day_of_year(days_from(2026, 1, 1) * DAY), 0);
        assert_eq!(day_of_year(days_from(2027, 12, 31) * DAY + 80000), 364);
        assert!((on_rim(0) + PI / 2.0).abs() < 0.001 && on_rim(365) < on_rim(0) + TAU);
    }
}
