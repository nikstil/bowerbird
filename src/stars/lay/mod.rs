//! Where everything stands on the map, and what it's drawn with. There are ten themes, and each has its own way to lay out notes. They have
//! one thing in common: a note gets ground of its own, with room for its name, so nothing ever covers anything else. The more there is, the
//! larger the map becomes, and how close together things are stays the same.
//!
//! Runs on a thread. What comes out doesn't change until the notes do.
use crate::base::Within;
use crate::gfx::{Align, Colour, R, mix, r, shards::*};
use std::collections::HashMap;
use std::f32::consts::{PI, TAU};

mod built;
mod flat;
mod land;
mod round;

/// The themes, in the order you choose from: what it's called, and what it shows.
pub const THEMES: [(&str, &str, &str); 10] = [
    ("trails", "Long exposure", "Every note is the trail of a star. New ones go further out."),
    ("wafer", "Silicon wafer", "Every note is a chip with its own circuits."),
    ("city", "Night city", "Every note is a tower, as high as it is long."),
    ("stijl", "Dark De Stijl", "One painting, with a field for every note."),
    ("stacks", "Stacks", "A library, with a shelf for each section."),
    ("penrose", "Quasi-crystal", "Panes of glass in a pattern that never repeats."),
    ("airport", "Airport by night", "Every note is a plane at its gate."),
    ("islands", "Archipelago", "A sea chart. Every section is an island."),
    ("gems", "Gem trays", "Cut stones, each kind with its own cut."),
    ("score", "Score", "Sheet music, with your notes as notes."),
];
pub fn theme(id: &str) -> usize {
    THEMES.iter().position(|t| t.0 == id).unwrap_or(0)
}

#[derive(Clone, Debug, Default)]
pub struct Note {
    pub name: String,
    pub group: usize,
    pub words: f32,
    pub links: usize,
    pub ghost: bool,
    pub hub: bool,
    /// The moment it was made.
    pub made: i64,
    /// Which one it is when they're put in order.
    pub order: usize,
    pub seed: u32,
}
#[derive(Clone, Debug, Default)]
pub struct Section {
    pub name: String,
    pub colour: Colour,
    /// Which kind it is, for the cut of its stones and so on.
    pub kind: usize,
}
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub notes: Vec<Note>,
    pub sections: Vec<Section>,
    pub links: Vec<(usize, usize)>,
    /// How much wider than high the free part of the screen is.
    pub wide: f32,
}
impl Plan {
    /// The notes of each section in the order they came. The one about the whole section goes first, and names without a note last.
    fn members(&self) -> Vec<Vec<usize>> {
        let mut out = vec![vec![]; self.sections.len()];
        for (i, n) in self.notes.iter().enumerate() {
            out[n.group].push(i);
        }
        for l in &mut out {
            l.sort_by_key(|i| {
                let n = &self.notes[*i];
                (!n.hub, n.ghost, n.order, n.seed, *i)
            });
        }
        out
    }
    /// Which notes stand out: the most linked, the longest, and the newest.
    fn ranks(&self) -> Vec<u8> {
        let mut out = vec![0; self.notes.len()];
        let real: Vec<usize> = (0..self.notes.len()).filter(|i| !self.notes[*i].ghost).collect();
        let many = (real.len() as f32 * 0.075).ceil() as usize;
        let mut mark = |what: u8, by: &dyn Fn(usize) -> i64| {
            let mut l = real.clone();
            // Those that are equal come in any order, so they don't end up next to each other.
            l.sort_by_key(|i| (std::cmp::Reverse(by(*i)), (luck(self.notes[*i].seed, 5) * 1e6) as u32, *i));
            for i in l.into_iter().filter(|i| !self.notes[*i].hub).take(many) {
                if out[i] == 0 {
                    out[i] = what;
                }
            }
        };
        mark(1, &|i| self.notes[i].links as i64);
        mark(2, &|i| self.notes[i].words as i64);
        mark(3, &|i| self.notes[i].made);
        out
    }
}
/// The outline of a note, to find it under the mouse and to draw a line around it.
#[derive(Clone, Copy, Debug)]
pub enum Shape {
    Box(R),
    Disc(f32, f32, f32),
    Four([(f32, f32); 4]),
    /// A part of a ring: its middle, how far out, half its width, from which angle and how far.
    Arc((f32, f32), f32, f32, f32, f32),
    /// A tower: the corners of its outline.
    Six([(f32, f32); 6]),
}
impl Shape {
    pub fn has(&self, x: f32, y: f32, slack: f32) -> bool {
        let poly = |l: &[(f32, f32)]| {
            let (mut on, mut b) = (false, l[l.len() - 1]);
            for a in l {
                if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
                    on = !on;
                }
                b = *a;
            }
            on
        };
        match self {
            Shape::Box(b) => b.grow(slack).has(x, y),
            Shape::Disc(cx, cy, d) => (x - cx).hypot(y - cy) < d + slack,
            Shape::Four(p) => poly(p),
            Shape::Six(p) => poly(p),
            Shape::Arc(c, far, half, from, turn) => {
                let d = (x - c.0).hypot(y - c.1);
                let (lo, hi) = if *turn < 0.0 { (from + turn, *from) } else { (*from, from + turn) };
                let more = slack / far.max(1.0);
                let a = (y - c.1).atan2(x - c.0);
                (d - far).abs() < half + slack && (a - lo + more).rem_euclid(TAU) < hi - lo + more * 2.0
            }
        }
    }
    /// The line around it, `gap` further out.
    pub fn outline(&self, gap: f32, width: f32, c: Colour, out: &mut Vec<Shard>) {
        let around = |l: &[(f32, f32)], out: &mut Vec<Shard>| {
            let n = l.len() as f32;
            let m = l.iter().fold((0.0, 0.0), |m, p| (m.0 + p.0 / n, m.1 + p.1 / n));
            let p: Vec<(f32, f32)> = l
                .iter()
                .map(|p| {
                    let d = (p.0 - m.0).hypot(p.1 - m.1).max(0.1);
                    (p.0 + (p.0 - m.0) / d * gap * 1.3, p.1 + (p.1 - m.1) / d * gap * 1.3)
                })
                .collect();
            for i in 0..p.len() {
                out.push(stroke(p[i], p[(i + 1) % p.len()], width, c));
            }
        };
        match self {
            Shape::Box(b) => out.push(Shard::rect(b.grow(gap), c).frame(width)),
            Shape::Disc(x, y, d) => out.push(Shard::ring(*x, *y, d + gap, width, c)),
            Shape::Four(p) => around(p, out),
            Shape::Six(p) => around(p, out),
            Shape::Arc(m, far, half, from, turn) => {
                let w = half + gap;
                let more = gap / far * turn.signum();
                out.push(Shard::arc(m.0, m.1, far - w, width, from - more, turn + more * 2.0, c));
                out.push(Shard::arc(m.0, m.1, far + w, width, from - more, turn + more * 2.0, c));
            }
        }
    }
}
/// A straight line as a turned box: less work than a curve, and there are many.
pub fn stroke(a: (f32, f32), b: (f32, f32), width: f32, c: Colour) -> Shard {
    let (x, y) = (b.0 - a.0, b.1 - a.1);
    Shard::cube((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0, x.hypot(y) / 2.0 + width / 2.0, width / 2.0, c).turned(y.atan2(x)).round(width / 2.0)
}
/// Where a name stands. It has this much room, so it never touches another one.
#[derive(Clone, Copy, Debug)]
pub struct Tag {
    /// Its room, before it's turned around its middle.
    pub room: R,
    pub size: f32,
    pub lines: u32,
    pub align: Align,
    /// Turned by this many degrees.
    pub turn: f32,
    /// Along a circle instead: its middle, how far out, the angle of the middle of the name, and whether it's read from the other side.
    pub bow: Option<((f32, f32), f32, f32, bool)>,
    pub ink: Colour,
    pub heavy: u16,
    /// Something dark behind it, for a name over something busy.
    pub plate: bool,
}
impl Tag {
    fn new(room: R, size: f32) -> Tag {
        Tag { room, size, lines: 1, align: Align::Centre, turn: 0.0, bow: None, ink: [1.0, 1.0, 1.0, 0.92], heavy: 600, plate: false }
    }
    fn left(mut self) -> Tag {
        self.align = Align::Left;
        self
    }
    fn lines(mut self, n: u32) -> Tag {
        self.lines = n;
        self
    }
    fn ink(mut self, c: Colour) -> Tag {
        self.ink = c;
        self
    }
    fn plate(mut self) -> Tag {
        self.plate = true;
        self
    }
    fn heavy(mut self, w: u16) -> Tag {
        self.heavy = w;
        self
    }
    fn turn(mut self, t: f32) -> Tag {
        self.turn = t;
        self
    }
    fn bow(mut self, m: (f32, f32), far: f32, mid: f32, low: bool) -> Tag {
        self.bow = Some((m, far, mid, low));
        self
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    /// Its middle, and where lines to it end.
    pub at: (f32, f32),
    pub shape: Shape,
    pub tag: Tag,
    /// How large it is, roughly: how far you fly to see it well.
    pub size: f32,
}
#[derive(Clone, Copy, Debug)]
pub struct Ground {
    pub tag: Tag,
    pub area: R,
}
#[derive(Default)]
pub struct Laid {
    pub spots: Vec<Spot>,
    /// For each section its name and its area.
    pub grounds: Vec<Ground>,
    pub bounds: R,
    pub shards: Vec<Shard>,
    /// Single letters and signs that belong to the drawing, such as a clef.
    pub signs: Vec<(String, Tag)>,
}

pub fn with(c: Colour, a: f32) -> Colour {
    [c[0], c[1], c[2], a]
}
/// The box around two.
fn around_both(a: R, b: R) -> R {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    r(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}
/// Always the same number between 0 and 1 for the same two.
fn luck(seed: u32, n: u32) -> f32 {
    let mut x = seed ^ n.wrapping_mul(0x9E37_79B9);
    x = (x ^ (x >> 16)).wrapping_mul(0x7FEB_352D);
    x = (x ^ (x >> 15)).wrapping_mul(0x846C_A68B);
    ((x ^ (x >> 16)) >> 8) as f32 / 16_777_216.0
}
fn between(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn around(m: (f32, f32), far: f32, a: f32) -> (f32, f32) {
    (m.0 + far * a.cos(), m.1 + far * a.sin())
}
fn rgb(hex: u32, a: f32) -> Colour {
    [(hex >> 16 & 255) as f32 / 255.0, (hex >> 8 & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, a]
}
/// About how wide a name is. (Layouts are made on a thread of their own, where there are no fonts to ask.)
fn wide(name: &str, size: f32) -> f32 {
    let one = |c: char| match c {
        'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '’' | '|' | '!' => 0.28,
        ' ' | 'f' | 'r' | 't' | '(' | ')' | '-' | '/' => 0.37,
        'm' | 'w' | 'M' | 'W' => 0.88,
        c if c.is_uppercase() => 0.67,
        c if c as u32 > 0x2E80 => 1.0,
        _ => 0.56,
    };
    name.chars().map(one).sum::<f32>() * size
}
/// On how many lines a name goes at this width, or none if one of its words is too long for it.
fn wraps(name: &str, size: f32, room: f32) -> Option<u32> {
    let (mut lines, mut at) = (1, 0.0);
    for word in name.split_inclusive([' ', '-']) {
        let bare = wide(word.trim_end(), size) * 1.07;
        if bare > room {
            return None;
        }
        if at + bare > room {
            (lines, at) = (lines + 1, 0.0);
        }
        at += wide(word, size) * 1.07;
    }
    Some(lines)
}
/// How high a line of text is.
const LINE: f32 = 1.34;
/// The largest size at which a name fits into a box without breaking a word, and its lines.
fn best(name: &str, w: f32, h: f32, most: f32, least: f32) -> (f32, u32) {
    let mut size = most;
    while size > least {
        if let Some(n) = wraps(name, size, w).filter(|n| *n as f32 * size * LINE <= h) {
            return (size, n);
        }
        size *= 0.94;
    }
    (least, ((h / (least * LINE)) as u32).max(1))
}
/// The names of the sections are at least this large, for a map of this size, or they'd touch when you see all of it.
fn title_size(far: f32) -> f32 {
    (far + 60.0) * 0.046
}
/// The same for blocks that lie next to each other, from how much ground they take.
fn title_over(sizes: &[(f32, f32)], shape: f32) -> f32 {
    ((sizes.iter().map(|s| s.0 * s.1).sum::<f32>() * 1.3 / shape).sqrt() * 0.0235).max(20.0)
}
/// Shifts a colour a little, so two notes of a section aren't quite the same.
fn vary(c: Colour, seed: u32, k: f32) -> Colour {
    let d = |n| (luck(seed, n) - 0.5) * k;
    let l = d(1);
    [(c[0] + l + d(2) * 0.6).within(0.0, 1.0), (c[1] + l + d(3) * 0.6).within(0.0, 1.0), (c[2] + l + d(4) * 0.6).within(0.0, 1.0), c[3]]
}
/// Shares the circle out among the sections, each as much as it needs. Gives where each begins and how wide it is.
fn shares(need: &[f32], gap: f32, from: f32) -> Vec<(f32, f32)> {
    let many = need.iter().filter(|n| **n > 0.0).count();
    let sum: f32 = need.iter().sum::<f32>().max(0.001);
    let free = TAU - if many > 1 { gap * many as f32 } else { 0.0 };
    let mut at = from;
    need.iter()
        .map(|n| {
            let w = n / sum * free;
            let out = (at, w);
            if *n > 0.0 {
                at += w + if many > 1 { gap } else { 0.0 };
            }
            out
        })
        .collect()
}
/// Puts blocks next to and under each other, so that all of them together have about the shape of the screen. The largest go first.
fn pack(sizes: &[(f32, f32)], gap: f32, wide: f32) -> Vec<(f32, f32)> {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|a, b| (sizes[*b].1 * sizes[*b].0).total_cmp(&(sizes[*a].1 * sizes[*a].0)).then(a.cmp(b)));
    let all: f32 = sizes.iter().map(|s| (s.0 + gap) * (s.1 + gap)).sum();
    let widest = sizes.iter().map(|s| s.0 + gap).fold(1.0, f32::max);
    let mut best = (f32::MAX, vec![(0.0, 0.0); sizes.len()]);
    for t in 0..28 {
        let w = (all * wide).sqrt() * (0.72 + t as f32 * 0.05);
        if w < widest {
            continue;
        }
        // The line above which nothing is free, as steps: from where, how wide, how low.
        let mut line: Vec<(f32, f32, f32)> = vec![(0.0, w, 0.0)];
        let (mut at, mut right, mut low) = (vec![(0.0, 0.0); sizes.len()], 0.0f32, 0.0f32);
        for i in &order {
            let (bw, bh) = (sizes[*i].0 + gap, sizes[*i].1 + gap);
            let mut spot = (f32::MAX, 0.0, 0usize);
            for s in 0..line.len() {
                let x = line[s].0;
                if x + bw > w + 0.01 {
                    break;
                }
                let y = line[s..].iter().take_while(|l| l.0 < x + bw - 0.01).map(|l| l.2).fold(0.0, f32::max);
                if y + bh * 0.2 < spot.0 {
                    spot = (y + bh * 0.2, x, s);
                }
            }
            let (x, y) = (spot.1, spot.0 - bh * 0.2);
            at[*i] = (x, y);
            right = right.max(x + bw);
            low = low.max(y + bh);
            let mut new = vec![];
            for l in &line {
                let (a, b) = (l.0, l.0 + l.1);
                if b <= x + 0.01 || a >= x + bw - 0.01 {
                    new.push(*l);
                    continue;
                }
                if a < x - 0.01 {
                    new.push((a, x - a, l.2));
                }
                if b > x + bw + 0.01 {
                    new.push((x + bw, b - x - bw, l.2));
                }
            }
            new.push((x, bw, y + bh));
            new.sort_by(|a, b| a.0.total_cmp(&b.0));
            line = new;
        }
        let shape = right / low.max(1.0) / wide;
        // How small everything gets on the screen counts, and a little how much is left empty.
        let cost = (right / wide).max(low) * (1.0 + 0.05 * (shape.ln()).abs());
        if cost < best.0 {
            best = (cost, at);
        }
    }
    if best.0 == f32::MAX {
        // One is wider than all that: under each other.
        let mut y = 0.0;
        for i in &order {
            best.1[*i] = (0.0, y);
            y += sizes[*i].1 + gap;
        }
    }
    best.1
}
/// The box around everything.
fn bounds_of(l: &[Ground], spots: &[Spot], more: f32) -> R {
    let mut b = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for a in l.iter().map(|g| g.area).filter(|a| a.w > 0.0).chain(spots.iter().map(|s| r(s.at.0, s.at.1, 0.0, 0.0))) {
        b = (b.0.min(a.x), b.1.max(a.right()), b.2.min(a.y), b.3.max(a.bottom()));
    }
    if b.0 > b.1 { r(-200.0, -120.0, 400.0, 240.0) } else { r(b.0, b.2, b.1 - b.0, b.3 - b.2).grow(more) }
}

pub fn lay(plan: &Plan, theme: usize) -> Laid {
    let mut l = match theme {
        1 => round::wafer(plan),
        2 => built::city(plan),
        3 => flat::stijl(plan),
        4 => built::stacks(plan),
        5 => round::penrose(plan),
        6 => land::airport(plan),
        7 => land::islands(plan),
        8 => flat::gems(plan),
        9 => flat::score(plan),
        _ => round::trails(plan),
    };
    if l.bounds.w <= 0.0 {
        l.bounds = bounds_of(&l.grounds, &l.spots, 40.0);
    }
    l
}

#[cfg(test)]
pub mod tests {
    use super::*;
    /// Notes as somebody would have them: a few large sections and some small ones.
    pub fn notes(n: usize) -> Plan {
        let many = [0.30, 0.18, 0.15, 0.12, 0.09, 0.07, 0.05, 0.04];
        let mut p = Plan { wide: 2.0, ..Default::default() };
        for (g, part) in many.iter().enumerate() {
            p.sections.push(Section { name: format!("Section {g}"), colour: [0.5, 0.6, 0.9, 1.0], kind: g });
            for i in 0..((n as f32 * part) as usize).max(1) {
                let seed = (g * 7919 + i) as u32;
                p.notes.push(Note {
                    name: format!("A note of the section {g}-{i}"),
                    group: g,
                    words: 20.0 + luck(seed, 5).powi(3) * 1500.0,
                    links: (luck(seed, 6) * 12.0) as usize,
                    ghost: i % 17 == 9,
                    hub: i == 0 && g == 0,
                    made: 1000 + i as i64 * 86400,
                    order: i,
                    seed,
                });
            }
        }
        for i in 0..p.notes.len().saturating_sub(7) {
            p.links.push((i, i + 1 + (luck(i as u32, 8) * 6.0) as usize));
        }
        p
    }
    /// No note stands on another one, none is missing, and its own middle finds it.
    #[test]
    fn every_note_has_its_own_ground() {
        for theme in 0..THEMES.len() {
            for n in [1, 8, 60, 400] {
                let p = notes(n);
                let l = lay(&p, theme);
                assert_eq!(l.spots.len(), p.notes.len(), "{} {n}", THEMES[theme].1);
                assert_eq!(l.grounds.len(), p.sections.len(), "{} {n}", THEMES[theme].1);
                for (i, s) in l.spots.iter().enumerate() {
                    assert!(s.at.0.is_finite() && s.at.1.is_finite() && s.size > 0.0, "{} {n}: {i} {s:?}", THEMES[theme].1);
                    assert!(l.bounds.grow(1.0).has(s.at.0, s.at.1), "{} {n}: {i} is outside, {:?} {:?}", THEMES[theme].1, s.at, l.bounds);
                    assert!(s.shape.has(s.at.0, s.at.1, 0.5), "{} {n}: {i} isn't where it says, {s:?}", THEMES[theme].1);
                }
                // Towers may stand in front of each other, nothing else.
                if theme != 2 {
                    for (i, a) in l.spots.iter().enumerate() {
                        let over = l.spots.iter().enumerate().find(|(j, b)| *j != i && b.shape.has(a.at.0, a.at.1, -0.5));
                        assert!(over.is_none(), "{} {n}: {i} {a:?} is under {over:?}", THEMES[theme].1);
                    }
                }
            }
        }
    }
    /// The map gets larger with every note, and things stay as close together as they were.
    #[test]
    fn it_grows_with_what_you_write() {
        for theme in 0..THEMES.len() {
            let size = |n: usize| {
                let b = lay(&notes(n), theme).bounds;
                b.w * b.h / notes(n).notes.len() as f32
            };
            let (few, many) = (size(300), size(1500));
            assert!((0.6..1.35).contains(&(many / few)), "{}: {few} and {many} for each note", THEMES[theme].1);
        }
    }
    /// Thousands are ready within a moment.
    #[test]
    fn six_thousand_take_no_time() {
        let p = notes(6000);
        for theme in 0..THEMES.len() {
            let from = std::time::Instant::now();
            let l = lay(&p, theme);
            let ms = from.elapsed().as_millis();
            println!("{:16} {ms} ms, {} shapes, {:.0} x {:.0}", THEMES[theme].1, l.shards.len(), l.bounds.w, l.bounds.h);
            assert!(ms < if cfg!(debug_assertions) { 6000 } else { 600 }, "{} took {ms} ms", THEMES[theme].1);
        }
    }
}
