//! The page with the sky: flying around, the web of one note, finding stars, and connecting what belongs together.
use super::{chart::*, loose::*, place::*, *};
use crate::base::{Within, offset};
use crate::typing::{Done, Writes};
use std::f32::consts::PI;
use std::sync::mpsc::{Receiver, channel};

const FIND: u32 = 1;
const CONNECT: u32 = 2;
const WHOLE: u32 = 3;
const OUT: u32 = 4;
const IN: u32 = 5;
const OPEN: u32 = 6;
const WEB: u32 = 7;
const LINK: u32 = 8;
const YES: u32 = 10;
const NO: u32 = 11;
const ALL: u32 = 12;
const FIELD: u32 = 13;
const STAR: u32 = 1000;
/// From this zoom on, stars turn into small planets with the picture of their note.
const NEAR: (f32, f32) = (1.15, 1.75);
/// How close it flies to a star.
const CLOSE: f32 = 2.05;

fn blend_to(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn star_key(i: usize) -> u64 {
    id(("star", i))
}
fn name(s: &Star) -> String {
    if s.ghost() { format!("?{}", s.name) } else { s.path.clone() }
}
/// How large a star is: the more links, the larger.
fn magnitude(links: usize) -> f32 {
    match links {
        8.. => 9.8,
        5..8 => 8.4,
        2..5 => 7.0,
        1 => 6.0,
        _ => 4.8,
    }
}
/// Stars grow a little as you come closer, though not as fast as the space between them.
fn grown(zoom: f32) -> f32 {
    (0.5 + 0.9 * zoom).within(0.6, 2.0)
}
/// How large the picture of a note is, when you're close. Those next to each other don't touch.
fn medallion(links: usize) -> f32 {
    10.0 + 0.7 * (links as f32).sqrt().min(6.0)
}
/// When a note was changed, by the clock here. Only within the last year, because the rims are one.
fn changed_on(a: &App, path: &str) -> Option<i64> {
    let t = a.v.note(path)?.time + offset();
    (a.now - t < 365 * 86400).then_some(t)
}
/// Something that could be connected.
#[derive(Clone)]
enum Open {
    /// One note names another one without a link.
    Named(Loose),
    /// A note without any link.
    Alone(String),
}
enum Doing {
    Pull { from: (f32, f32), mid: (f32, f32), star: Option<usize>, moved: bool, last: (f64, f32, f32), speed: (f32, f32) },
}
#[derive(Default)]
pub struct SkyPage {
    sky: Rc<Heaven>,
    around: Option<String>,
    begun: bool,
    /// The places in the whole sky, the middle and size of each group, the hemispheres, and the places nobody has yet.
    home: Vec<(f32, f32)>,
    groups: Vec<(f32, f32, f32)>,
    halves: Vec<(f32, f32, f32)>,
    free: Vec<(f32, f32, usize)>,
    /// How large the two rings are when only what's around one note is shown.
    rings: (f32, f32),
    /// Days of the last year on which notes of a hemisphere were changed, and how many.
    marks: Vec<(usize, i64, usize)>,
    /// The figure under the mouse.
    over: Option<usize>,
    /// Grows with every new set of places, so the drawing of the links is made anew.
    /// Which drawing of the links is kept.
    /// Where each star is now, where it was before it moved, and where it goes. The third number is how much of it is there.
    at: Vec<[f32; 3]>,
    was: Vec<[f32; 3]>,
    to: Vec<[f32; 3]>,
    since: f64,
    long: f32,
    born: f64,
    placed: Option<Receiver<Placed>>,
    /// The camera.
    mid: (f32, f32),
    zoom: f32,
    to_mid: (f32, f32),
    to_zoom: f32,
    glide: [Glider; 3],
    anchor: Option<((f32, f32), (f32, f32))>,
    throw: (f32, f32),
    slow: bool,
    /// Where the stars are on the screen, and how large.
    on_screen: Vec<(f32, f32, f32)>,
    /// Its links and smallest dots in this picture. Kept, so the room for them is only found once.
    threads: Vec<Thread>,
    on: usize,
    /// You chose a star, so what it is stands beside the sky.
    chosen: bool,
    hover: Option<usize>,
    /// The star that shines with its lines, and since when.
    shine: (Option<usize>, f64),
    web: Option<usize>,
    doing: Option<Doing>,
    find: Option<Field>,
    found: Vec<usize>,
    field_at: R,
    /// What could be connected, and which one you're at.
    open: Vec<Open>,
    open_door: Option<Receiver<Vec<Loose>>>,
    connect: Option<usize>,
    /// The question that's shown. It stays while its line is being drawn.
    asked: Option<Open>,
    /// Just linked: since when.
    linked: Option<(usize, usize, f64)>,
    after: Option<f64>,
    names: Vec<bool>,
    names_for: i32,
    art: HashMap<usize, (Src, (f32, f32))>,
    area: R,
    panel: R,
}
impl SkyPage {
    pub fn new(around: Option<&str>) -> SkyPage {
        SkyPage { around: around.map(String::from), names_for: i32::MIN, ..Default::default() }
    }

    /* ---------- What there is ---------- */

    fn read(&mut self, a: &mut App) {
        let old = std::mem::replace(&mut self.sky, Rc::new(Heaven::of(&a.v)));
        let sky = self.sky.clone();
        let find = |s: Option<&Star>| {
            s.and_then(|s| {
                sky.stars
                    .iter()
                    .position(|n| name(n) == name(s))
                    .or_else(|| sky.stars.iter().position(|n| s.ghost() && fold(&n.name) == fold(&s.name)))
            })
        };
        let from: HashMap<String, [f32; 3]> = old.stars.iter().zip(&self.at).map(|(s, p)| (name(s), *p)).collect();
        self.on = find(old.stars.get(self.on)).unwrap_or(0);
        self.web = self.web.and_then(|w| find(old.stars.get(w)));
        self.linked = self.linked.and_then(|l| Some((find(old.stars.get(l.0))?, find(old.stars.get(l.1))?, l.2)));
        self.hover = None;
        self.shine = (None, 0.0);
        self.art.clear();
        self.names_for = i32::MIN;
        self.found.clear();
        // Until the new places are known, everything stays where it was.
        self.at = sky.stars.iter().map(|s| from.get(&name(s)).copied().unwrap_or([0.0, 0.0, 0.0])).collect();
        self.home = self.at.iter().map(|p| (p[0], p[1])).collect();
        self.was = self.at.clone();
        self.to = self.at.clone();
        self.on_screen.clear();
        let plan = Plan {
            groups: sky.groups.iter().map(|g| (g.half, g.figure)).collect(),
            group: sky.stars.iter().map(|s| s.group).collect(),
            hub: sky.groups.iter().map(|g| g.hub).collect(),
            links: sky.lines.clone(),
            was: sky.stars.iter().map(|s| a.s.sky.at.get(&name(s)).copied()).collect(),
            ghost: sky.stars.iter().map(|s| s.ghost()).collect(),
        };
        let mut marks: std::collections::BTreeMap<(usize, i64), usize> = Default::default();
        for s in &sky.stars {
            if let Some(t) = changed_on(a, &s.path) {
                *marks.entry((sky.groups[s.group].half, day_of_year(t))).or_default() += 1;
            }
        }
        self.marks = marks.into_iter().map(|((half, day), n)| (half, day, n)).collect();
        let (tx, rx) = channel();
        let (wake, notes) = (a.wake.clone(), Notes::of(&a.v));
        let left = a.s.sky.left.clone();
        let (tx2, rx2) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(place(&plan));
            wake();
            let _ = tx2.send(find_loose(&notes, &left));
            wake();
        });
        self.placed = Some(rx);
        self.open_door = Some(rx2);
    }
    /// What the threads have found.
    fn arrive(&mut self, a: &mut App) {
        if let Some(p) = self.placed.as_ref().and_then(|d| d.try_recv().ok()) {
            self.placed = None;
            self.home = p.at;
            self.groups = p.groups;
            self.halves = p.halves;
            self.free = p.free;
            // Each note remembers its place.
            let at: std::collections::BTreeMap<String, u16> = self.sky.stars.iter().map(name).zip(p.place).collect();
            if at != a.s.sky.at {
                a.s.sky.at = at;
                a.s.dirty = true;
            }
            let first = self.born == 0.0;
            if first {
                self.born = a.t;
                let sky = self.sky.clone();
                let start = self.around.take().and_then(|p| sky.stars.iter().position(|s| s.path == p));
                // The star with the most lines, if you didn't come from a note.
                self.on = start.unwrap_or_else(|| (0..sky.stars.len()).max_by_key(|i| sky.stars[*i].near.len()).unwrap_or(0));
                self.at = (0..self.home.len())
                    .map(|i| {
                        let (p, h) = (self.home[i], self.half_of(i));
                        [h.0 + (p.0 - h.0) * 0.82, h.1 + (p.1 - h.1) * 0.82, 0.0]
                    })
                    .collect();
                self.web = start;
                self.chosen = start.is_some();
                if a.ui.keys {
                    a.ui.want = Some(star_key(self.on));
                }
            }
            self.arrange(a, if first { 1.1 } else { 0.7 });
            if first {
                self.fit(a);
                self.mid = self.to_mid;
                self.zoom = self.to_zoom - 0.25;
                self.glide[0].stand(self.mid.0);
                self.glide[1].stand(self.mid.1);
                self.glide[2].stand(self.zoom);
                self.slow = true;
            }
        }
        if let Some(l) = self.open_door.as_ref().and_then(|d| d.try_recv().ok()) {
            self.open_door = None;
            let at = self.connect.and_then(|i| self.open.get(i).cloned());
            self.open = l.into_iter().map(Open::Named).collect();
            let sky = self.sky.clone();
            self.open.extend(
                sky.alone()
                    .map(|i| &sky.stars[i])
                    .filter(|s| !s.ghost() && s.path != "Inbox.md" && !a.s.sky.left.iter().any(|l| l.0 == s.path && l.1.is_empty()))
                    .map(|s| Open::Alone(s.path.clone())),
            );
            // The one you were at, or the one that came after it.
            if let (Some(i), Some(was)) = (self.connect, at) {
                let same = |o: &Open| match (o, &was) {
                    (Open::Named(x), Open::Named(y)) => x.from == y.from && x.to == y.to,
                    (Open::Alone(x), Open::Alone(y)) => x == y,
                    _ => false,
                };
                let at = self.open.iter().position(same).unwrap_or(i.min(self.open.len().saturating_sub(1)));
                self.connect = Some(at).filter(|_| !self.open.is_empty());
                if self.connect.is_some() && self.after.is_none() {
                    self.show_open(a);
                }
            }
        }
    }
    /// The hemisphere a star is in.
    fn half_of(&self, i: usize) -> (f32, f32, f32) {
        let half = self.sky.stars.get(i).map_or(0, |s| self.sky.groups[s.group].half);
        self.halves.get(half).copied().unwrap_or((0.0, 0.0, 600.0))
    }
    /// Sends every star to where it belongs: its place in the sky, or in the web around one note.
    fn arrange(&mut self, a: &App, secs: f32) {
        self.was = self.at.clone();
        self.to = match self.web {
            None => self.home.iter().map(|p| [p.0, p.1, 1.0]).collect(),
            Some(c) => {
                let (to, rings) = self.web_places(c);
                self.rings = rings;
                to
            }
        };
        self.since = a.t;
        self.long = secs;
        self.names_for = i32::MIN;
    }
    /// The web around one note: what's linked with it in a ring, and what's linked with that in another one further out.
    fn web_places(&self, c: usize) -> (Vec<[f32; 3]>, (f32, f32)) {
        let sky = &self.sky;
        let mid = self.home[c];
        // The others make room.
        let mut to: Vec<[f32; 3]> = self.home.iter().map(|p| [mid.0 + (p.0 - mid.0) * 1.5, mid.1 + (p.1 - mid.1) * 1.5, 0.0]).collect();
        to[c] = [mid.0, mid.1, 1.0];
        let turn = |i: usize| (self.home[i].1 - mid.1).atan2(self.home[i].0 - mid.0);
        let mut first: Vec<usize> = sky.stars[c].near.clone();
        first.sort_by(|a, b| turn(*a).total_cmp(&turn(*b)));
        let tau = std::f32::consts::TAU;
        let r1 = (first.len() as f32 * 78.0 / tau).max(132.0);
        let start = first.first().map_or(0.0, |i| turn(*i));
        // So many that a ring would be larger than the screen: they fill a disc instead, like the seeds of a sunflower.
        if first.len() > 48 {
            for (k, i) in first.iter().enumerate() {
                let (d, angle) = (92.0 + 62.0 * (k as f32 + 0.5).sqrt(), k as f32 * 2.399_963);
                to[*i] = [mid.0 + d * angle.cos(), mid.1 + d * angle.sin(), 1.0];
            }
            return (to, (0.0, 0.0));
        }
        let mut done = vec![false; sky.stars.len()];
        done[c] = true;
        for i in &first {
            done[*i] = true;
        }
        let mut second = vec![];
        for (k, i) in first.iter().enumerate() {
            let angle = start + k as f32 * tau / first.len() as f32;
            to[*i] = [mid.0 + r1 * angle.cos(), mid.1 + r1 * angle.sin(), 1.0];
            // The note about the section is linked with everything, which says nothing here.
            if sky.stars[*i].hub {
                continue;
            }
            for j in &sky.stars[*i].near {
                if !std::mem::replace(&mut done[*j], true) {
                    second.push((*j, angle));
                }
            }
        }
        let r2 = (second.len() as f32 * 62.0 / tau).max(r1 + 104.0);
        if let Some(from) = second.first().map(|s| s.1) {
            // Each stays near the one it's linked with, but none too close to the next.
            let gap = (64.0 / r2).min(tau / second.len() as f32);
            let mut at = from - gap;
            for (j, angle) in &second {
                at = (at + gap).max(*angle - gap);
                to[*j] = [mid.0 + r2 * at.cos(), mid.1 + r2 * at.sin(), 0.7];
            }
        }
        let rings = (if first.is_empty() { 0.0 } else { r1 }, if second.is_empty() { 0.0 } else { r2 });
        (to, rings)
    }

    /* ---------- The camera ---------- */

    fn scale(&self, a: &App) -> f32 {
        self.zoom.exp() * a.u
    }
    /// The middle of the part of the screen that's free.
    fn centre(&self, a: &App) -> (f32, f32) {
        let k = if self.panel.w > 0.0 && a.g.w > 900.0 * a.dpi { self.panel.right() / 2.0 } else { 0.0 };
        (a.g.w / 2.0 + k, self.area.cy())
    }
    /// How far out and in it goes.
    fn limits(&self, a: &App) -> (f32, f32) {
        let b = self.bounds();
        // The chart itself needs no room around it. Names under the stars do.
        let (less_w, less_h) = if self.web.is_some() { (150.0, 40.0) } else { (40.0, -8.0) };
        let free = (a.g.w - if self.web.is_some() { self.panel.right().max(0.0) } else { 0.0 }, self.area.h);
        let all = ((free.0 - less_w * a.u) / b.w).min((free.1 - less_h * a.u) / b.h) / a.u;
        (all.within(0.02, 1.5).ln(), 5.2f32.ln())
    }
    /// What's there of the sky.
    fn bounds(&self) -> R {
        let mut b = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        let mut add = |x: f32, y: f32, r: f32| b = (b.0.min(x - r), b.1.max(x + r), b.2.min(y - r), b.3.max(y + r));
        if self.web.is_none() && !self.halves.is_empty() {
            for h in &self.halves {
                add(h.0, h.1, h.2 * (1.0 + RIM));
            }
            for c in Chart::small(&self.halves).into_iter().flatten() {
                add(c.0, c.1, c.2);
            }
        } else {
            for p in self.to.iter().filter(|p| p[2] > 0.0) {
                add(p[0], p[1], 50.0);
            }
        }
        if b.0 > b.1 {
            return r(-100.0, -100.0, 200.0, 200.0);
        }
        r(b.0, b.2, b.1 - b.0, b.3 - b.2)
    }
    fn fit(&mut self, a: &App) {
        let b = self.bounds();
        self.to_mid = (b.cx(), b.cy());
        self.to_zoom = self.limits(a).0;
        self.anchor = None;
        self.throw = (0.0, 0.0);
        self.slow = false;
    }
    fn fly(&mut self, at: (f32, f32), zoom: f32) {
        self.to_mid = at;
        self.to_zoom = zoom;
        self.anchor = None;
        self.throw = (0.0, 0.0);
        self.slow = true;
    }
    fn zoom_by(&mut self, a: &mut App, by: f32, at: Option<(f32, f32)>) {
        let (lo, hi) = self.limits(a);
        let to = (self.to_zoom + by).within(lo.min(self.to_zoom), hi);
        if (to - self.to_zoom).abs() < 0.01 {
            if by.abs() > 0.3 {
                a.sound(Sound::End);
            }
            return;
        }
        if by.abs() > 0.3 {
            a.sound(Sound::Move);
        }
        self.slow = false;
        self.throw = (0.0, 0.0);
        self.to_zoom = to;
        let c = self.centre(a);
        // The star you're on stays where it is, or what's under the mouse.
        let at = at.or_else(|| self.on_screen.get(self.on).filter(|_| a.ui.keys).map(|p| (p.0, p.1))).unwrap_or(c);
        let s = self.scale(a);
        let off = (at.0 - c.0, at.1 - c.1);
        let point = (self.mid.0 + off.0 / s, self.mid.1 + off.1 / s);
        self.anchor = Some((point, off));
        let s = to.exp() * a.u;
        self.to_mid = (point.0 - off.0 / s, point.1 - off.1 / s);
        a.ui.moving = true;
    }
    fn travel(&mut self, a: &mut App) {
        // Stars on their way.
        let k = a.ui.since(self.since, 0.0, self.long.max(0.01));
        let first = self.since == self.born;
        if self.at.len() == self.to.len() {
            // They come out one after the other, from the middle of their hemisphere outwards.
            let out: Vec<f32> = if first {
                (0..self.at.len())
                    .map(|i| {
                        let h = self.half_of(i);
                        ((self.home[i].0 - h.0).hypot(self.home[i].1 - h.1) / h.2.max(1.0)).min(1.0)
                    })
                    .collect()
            } else {
                vec![]
            };
            for (i, at) in self.at.iter_mut().enumerate() {
                let (w, t) = (self.was[i], self.to[i]);
                let e = if first { smooth(((k * 2.25) - out[i] - 0.25).within(0.0, 1.0)) } else { glide(k) };
                for n in 0..3 {
                    at[n] = w[n] + (t[n] - w[n]) * e;
                }
            }
        }
        // The camera.
        let secs = if self.slow { 0.85 } else { 0.4 };
        if self.throw.0.hypot(self.throw.1) > 6.0 && self.doing.is_none() {
            let s = self.scale(a);
            self.to_mid = (self.mid.0 - self.throw.0 * a.ui.dt / s, self.mid.1 - self.throw.1 * a.ui.dt / s);
            self.mid = self.to_mid;
            let slower = (-3.6 * a.ui.dt).exp();
            self.throw = (self.throw.0 * slower, self.throw.1 * slower);
            self.glide[0].stand(self.mid.0);
            self.glide[1].stand(self.mid.1);
            a.ui.moving = true;
        }
        // Not further out than the last star.
        let b = self.bounds();
        self.to_mid = (self.to_mid.0.within(b.x, b.right()), self.to_mid.1.within(b.y, b.bottom()));
        self.glide[2].step(&mut self.zoom, self.to_zoom, secs, &mut a.ui);
        match self.anchor {
            Some((p, off)) if self.zoom != self.to_zoom => {
                let s = self.scale(a);
                self.mid = (p.0 - off.0 / s, p.1 - off.1 / s);
                self.glide[0].stand(self.mid.0);
                self.glide[1].stand(self.mid.1);
            }
            _ => {
                self.anchor = None;
                self.glide[0].step(&mut self.mid.0, self.to_mid.0, secs, &mut a.ui);
                self.glide[1].step(&mut self.mid.1, self.to_mid.1, secs, &mut a.ui);
            }
        }
        // On the screen.
        let (c, s) = (self.centre(a), self.scale(a));
        let near = self.planets(a);
        let web = a.ui.ease(id("sky web"), self.web.is_some() as u8 as f32, 0.5);
        let z = s / a.u;
        self.on_screen.clear();
        for (i, p) in self.at.iter().enumerate() {
            let star = &self.sky.stars[i];
            let small = magnitude(star.near.len()) * grown(z);
            // In the web there's more room, so they can be larger, and the one in the middle most of all.
            let large = (medallion(star.near.len()) + web * if self.web == Some(i) { 22.0 } else { 9.0 }) * z;
            let size = if star.ghost() { small * 0.7 } else { blend_to(small, large, near) };
            self.on_screen.push((c.0 + (p[0] - self.mid.0) * s, c.1 + (p[1] - self.mid.1) * s, size * a.u));
        }
    }
    /// How much the stars have turned into planets.
    fn planets(&self, a: &mut App) -> f32 {
        let web = a.ui.ease(id("sky web"), self.web.is_some() as u8 as f32, 0.5);
        smooth(((self.scale(a) / a.u - NEAR.0) / (NEAR.1 - NEAR.0)).within(0.0, 1.0)).max(web)
    }

    /* ---------- What you do ---------- */

    /// Goes to a star. `fly`: until you're close to it. Otherwise only as far as needed to see it.
    fn go(&mut self, a: &mut App, i: usize, fly: bool) {
        if i >= self.to.len() {
            return;
        }
        self.on = i;
        self.chosen = true;
        self.hover = None;
        if a.ui.keys {
            a.ui.want = Some(star_key(i));
        }
        let p = self.to[i];
        if fly && self.web.is_none() {
            let zoom = self.to_zoom.max(CLOSE.ln()).min(self.limits(a).1);
            return self.fly((p[0], p[1]), zoom);
        }
        let s = self.to_zoom.exp() * a.u;
        let (px, py) = ((p[0] - self.to_mid.0) * s, (p[1] - self.to_mid.1) * s);
        let free = ((a.g.w - self.panel.right().max(0.0)) * 0.30, self.area.h * 0.27);
        let (nx, ny) = (px.within(-free.0, free.0), py.within(-free.1, free.1));
        if (nx, ny) != (px, py) {
            self.to_mid = (p[0] - nx / s, p[1] - ny / s);
            self.anchor = None;
            self.throw = (0.0, 0.0);
            self.slow = false;
        }
    }
    /// The nearest star in a direction.
    fn next(&self, dir: (f32, f32)) -> Option<usize> {
        let from = *self.on_screen.get(self.on)?;
        let mut best = (f32::MAX, None);
        for (i, p) in self.on_screen.iter().enumerate() {
            if i == self.on || self.to[i][2] < 0.3 || !self.found.is_empty() && !self.found.contains(&i) {
                continue;
            }
            let (dx, dy) = (p.0 - from.0, p.1 - from.1);
            let along = dx * dir.0 + dy * dir.1;
            let across = (dx * dir.1 - dy * dir.0).abs();
            if along < 3.0 || across > along * 1.7 {
                continue;
            }
            // One it's linked with is a little closer than it looks.
            let k = if self.sky.stars[self.on].near.contains(&i) { 0.75 } else { 1.0 };
            let cost = (along + across * 1.8) * k;
            if cost < best.0 {
                best = (cost, Some(i));
            }
        }
        best.1
    }
    fn set_web(&mut self, a: &mut App, web: Option<usize>) {
        a.sound(if web.is_some() { Sound::Section } else { Sound::Back });
        self.web = web;
        self.find = None;
        self.found.clear();
        self.connect = None;
        self.chosen = true;
        self.arrange(a, 0.75);
        match web {
            Some(i) => {
                self.on = i;
                let b = self.bounds();
                let at = (b.cx(), b.cy());
                let zoom = self.limits(a).0.within(-1.6, CLOSE.ln());
                self.fly(at, zoom);
            }
            None => {
                let p = self.home[self.on];
                self.fly(p, CLOSE.ln().min(0.35));
            }
        }
        if a.ui.keys {
            a.ui.want = Some(star_key(self.on));
        }
    }
    fn open(&mut self, a: &mut App, i: usize) {
        let s = &self.sky.stars[i];
        if s.ghost() {
            return a.choose_kind(Some(&s.name.clone()));
        }
        let p = s.path.clone();
        a.open_note(&p, None);
    }
    fn options(&mut self, a: &mut App, i: usize) {
        let s = &self.sky.stars[i];
        let mut o = Options::new(&s.name, a.options_place(true));
        if s.ghost() {
            let n = s.name.clone();
            o.add("circle-plus", "Make a note for it…", move |a| a.choose_kind(Some(&n)));
        } else {
            let p = s.path.clone();
            o.add("file-text", "Open", move |a| a.open_note(&p, None));
            if self.web != Some(i) {
                o.add("waypoints", "Only what's around it", move |a| {
                    a.with_view::<SkyPage, _>(|v, a| v.set_web(a, Some(i)));
                });
            }
            let p = s.path.clone();
            o.add("link-2", "Link it with…", move |a| a.choose_link(&p));
            let p = s.path.clone();
            o.add("ellipsis", "More for this note…", move |a| {
                let i = a.note_item(&p);
                a.options(i, true);
            });
        }
        a.open(o);
    }
    fn look_for(&mut self, a: &mut App) {
        let words: Vec<String> = self.find.as_ref().map_or(vec![], |f| fold(&f.text).split_whitespace().map(String::from).collect());
        self.found.clear();
        if words.is_empty() {
            return;
        }
        let sky = self.sky.clone();
        let mut hits: Vec<(bool, usize, usize)> = (0..sky.stars.len())
            .filter(|i| self.to.get(*i).is_some_and(|t| t[2] > 0.0))
            .filter_map(|i| {
                let name = fold(&sky.stars[i].name);
                words.iter().all(|w| name.contains(w.as_str())).then(|| (!name.starts_with(&words[0]), name.len(), i))
            })
            .collect();
        hits.sort();
        self.found = hits.into_iter().map(|h| h.2).collect();
        if let Some(i) = self.found.first() {
            self.on = *i;
        }
        // All that were found are in sight.
        if !self.found.is_empty() {
            let b = self.found.iter().take(12).fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |b, i| {
                let p = self.to[*i];
                (b.0.min(p[0]), b.1.max(p[0]), b.2.min(p[1]), b.3.max(p[1]))
            });
            let zoom = ((a.g.w * 0.6 / (b.1 - b.0 + 60.0)).min(self.area.h * 0.6 / (b.3 - b.2 + 60.0)) / a.u).ln();
            let zoom = zoom.within(self.limits(a).0, 0.45);
            self.fly(((b.0 + b.1) / 2.0, (b.2 + b.3) / 2.0), zoom);
        }
    }
    fn next_found(&mut self, a: &mut App, d: i32) {
        if self.found.is_empty() {
            return a.sound(Sound::End);
        }
        let i = self.found.iter().position(|i| *i == self.on).unwrap_or(0) as i32 + d;
        a.sound(Sound::Move);
        let i = self.found[i.rem_euclid(self.found.len() as i32) as usize];
        self.go(a, i, true);
        a.ui.want = Some(id("sky find"));
    }

    /* ---------- Connecting ---------- */

    fn star(&self, path: &str) -> Option<usize> {
        self.sky.stars.iter().position(|s| s.path == path)
    }
    fn start_connecting(&mut self, a: &mut App) {
        if self.open.is_empty() {
            return a.sound(Sound::End);
        }
        a.sound(Sound::Section);
        if self.web.is_some() {
            self.web = None;
            self.arrange(a, 0.75);
        }
        self.find = None;
        self.found.clear();
        self.connect = Some(0);
        self.show_open(a);
        a.ui.want = Some(id("sky yes"));
    }
    /// Flies to the pair it's about.
    fn show_open(&mut self, a: &mut App) {
        let Some(o) = self.connect.and_then(|i| self.open.get(i)) else { return };
        let (from, to) = match o {
            Open::Named(l) => (self.star(&l.from), self.star(&l.to)),
            Open::Alone(p) => (self.star(p), None),
        };
        let Some(i) = from.or(to) else { return };
        self.on = i;
        self.asked = Some(o.clone());
        let (p, q) = (self.to[i], self.to[to.unwrap_or(i)]);
        let far = ((p[0] - q[0]).abs() + 90.0, (p[1] - q[1]).abs() + 90.0);
        let zoom = ((a.g.w * 0.62 / far.0).min((self.area.h - 180.0 * a.u) * 0.72 / far.1) / a.u).ln();
        let s = zoom.within(self.limits(a).0, CLOSE.ln());
        // A little higher, because the question stands below.
        self.fly(((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0 + 74.0 / s.exp()), s);
    }
    fn say_yes(&mut self, a: &mut App) {
        let Some(i) = self.connect.filter(|_| self.after.is_none()) else { return };
        match self.open[i].clone() {
            Open::Alone(p) => a.choose_link(&p),
            Open::Named(l) => {
                let said = format!("{} is linked with {}", stem(&l.from), stem(&l.to));
                if a.change(&l.from, &said, |t| link(t, &l)) {
                    a.s.add("linked");
                    a.sound(Sound::Tick);
                    if let (Some(x), Some(y)) = (self.star(&l.from), self.star(&l.to)) {
                        self.linked = Some((x, y, a.t));
                    }
                    self.after = Some(a.t + 0.9);
                    a.check_trophies();
                } else {
                    a.toasts.problem("That line has changed since. I'll look again.");
                    self.read(a);
                }
            }
        }
    }
    fn say_no(&mut self, a: &mut App) {
        let Some(i) = self.connect.filter(|_| self.after.is_none()) else { return };
        a.sound(Sound::Untick);
        a.s.sky.left.push(match self.open.remove(i) {
            Open::Named(l) => (l.from, l.to),
            Open::Alone(p) => (p, String::new()),
        });
        a.s.dirty = true;
        self.go_on(a);
    }
    /// To the next pair, or it's done.
    fn go_on(&mut self, a: &mut App) {
        if self.open.is_empty() {
            self.connect = None;
            a.sound(Sound::Trophy);
            a.toasts.with("waypoints", "Everything that belongs together is linked.", Act::None);
            self.fit(a);
            self.slow = true;
            a.ui.want = Some(star_key(self.on));
            return;
        }
        self.connect = self.connect.map(|i| i.min(self.open.len() - 1));
        self.show_open(a);
    }
    /// Links everything that's named in one go.
    fn link_all(&mut self, a: &mut App) {
        let mut by: std::collections::BTreeMap<String, Vec<Loose>> = Default::default();
        for o in &self.open {
            if let Open::Named(l) = o {
                by.entry(l.from.clone()).or_default().push(l.clone());
            }
        }
        let (from, mut n) = (a.undos.len(), 0);
        for (path, mut list) in by {
            // From the end of the note to its beginning, so places stay right.
            list.sort_by_key(|l| std::cmp::Reverse((l.line, l.at)));
            let mut here = 0;
            let done = a.change(&path, &format!("Links in {}", stem(&path)), |t| {
                let mut text = t.to_string();
                for l in &list {
                    if let Some(t) = link(&text, l) {
                        text = t;
                        here += 1;
                    }
                }
                (here > 0).then_some(text)
            });
            if done {
                n += here;
            }
        }
        if n == 0 {
            return a.sound(Sound::End);
        }
        a.as_one(from, format!("{} made", amount(n, "link")));
        for _ in 0..n {
            a.s.add("linked");
        }
        a.check_trophies();
        a.sound(Sound::Saved);
        a.toasts.take_back();
        a.toasts.with("waypoints", format!("{} made. Ctrl+Z takes them back.", amount(n, "link")), act(|a| a.undo()));
        self.open.retain(|o| matches!(o, Open::Alone(_)));
        self.connect = None;
        self.fit(a);
        self.slow = true;
        a.ui.want = Some(star_key(self.on));
    }

    /* ---------- Drawing ---------- */

    /// Which stars show their names at this zoom, so that no two of them overlap. It only depends on the zoom, so nothing flickers while
    /// you move.
    fn name_stars(&mut self, a: &App) {
        let z = self.scale(a) / a.u;
        let key = (z.ln() * 14.0).round() as i32;
        if key == self.names_for || self.at.len() != self.to.len() {
            return;
        }
        self.names_for = key;
        let sky = &self.sky;
        let mut order: Vec<usize> = (0..sky.stars.len()).filter(|i| self.to[*i][2] > 0.0).collect();
        order.sort_by_key(|i| (!sky.stars[*i].hub, std::cmp::Reverse(sky.stars[*i].near.len()), *i));
        self.names = vec![false; sky.stars.len()];
        let size = 13.0;
        let mut taken: HashMap<(i32, i32), Vec<R>> = HashMap::new();
        let most = if z < 0.5 { 40 } else { usize::MAX };
        let mut n = 0;
        for i in order {
            let p = self.to[i];
            let w = sky.stars[i].name.chars().count() as f32 * size * 0.52 + 16.0;
            // Below the star, or below its planet when it's close.
            let links = sky.stars[i].near.len();
            let rad = if z > NEAR.0 { medallion(links) * z } else { magnitude(links) * grown(z) };
            let b = r(p[0] * z - w / 2.0, p[1] * z + rad + 3.0, w, size * 1.7);
            let cells = |b: &R| {
                let (x0, x1, y0, y1) = (
                    (b.x / 200.0).floor() as i32,
                    (b.right() / 200.0).floor() as i32,
                    (b.y / 60.0).floor() as i32,
                    (b.bottom() / 60.0).floor() as i32,
                );
                (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
            };
            if n >= most || cells(&b).any(|c| taken.get(&c).is_some_and(|l| l.iter().any(|o| o.meets(&b)))) {
                continue;
            }
            for c in cells(&b) {
                taken.entry(c).or_default().push(b);
            }
            self.names[i] = true;
            n += 1;
        }
    }
    fn picture(&mut self, a: &App, i: usize) -> (Src, (f32, f32)) {
        let sky = self.sky.clone();
        self.art
            .entry(i)
            .or_insert_with(|| {
                let p = &sky.stars[i].path;
                (a.note_item(p).picture().clone(), a.focal(p))
            })
            .clone()
    }
    /// The figure at a point of the screen, as long as they're small enough to choose between.
    fn figure_at(&self, a: &App, x: f32, y: f32) -> Option<usize> {
        if self.web.is_some() {
            return None;
        }
        let (c, s) = (self.centre(a), self.scale(a));
        (0..self.groups.len().min(self.sky.groups.len())).filter(|g| self.sky.groups[*g].figure.is_some()).find(|g| {
            let p = self.groups[*g];
            let r = p.2 * s * 0.9;
            r < self.area.h * 0.45 && (c.0 + (p.0 - self.mid.0) * s - x).hypot(c.1 + (p.1 - self.mid.1) * s - y) < r
        })
    }
    /// Flies to a figure. One of your world that has no star yet asks for its first.
    fn choose_figure(&mut self, a: &mut App, g: usize) {
        let group = &self.sky.groups[g];
        if let Some(k) = group.kind.filter(|_| group.stars == 0) {
            return a.new_note_with(k.id, None, "", None);
        }
        let Some(p) = self.groups.get(g).copied() else { return };
        a.sound(Sound::Select);
        let (lo, hi) = self.limits(a);
        self.chosen = false;
        self.fly((p.0, p.1), (self.area.h * 0.40 / p.2.max(1.0) / a.u).ln().within(lo, hi));
    }
    fn draw_sky(&mut self, a: &mut App) {
        let (u, w, h, p) = (a.u, a.g.w, a.g.h, a.px());
        let sky = self.sky.clone();
        let (c, s) = (self.centre(a), self.scale(a));
        let z = s / u;
        let near = self.planets(a);
        // The star under the mouse. The nearest one counts, so small ones are easy to hit too.
        self.hover = None;
        self.over = None;
        if !a.ui.keys
            && a.ui.mouse_in
            && a.top_view_is_drawn()
            && self.doing.is_none()
            && !self.panel.has(a.ui.mouse().0, a.ui.mouse().1)
            && self.connect.is_none()
        {
            let (mx, my) = a.ui.mouse();
            if a.ui.under(mx, my).is_none_or(|s| s.id == id("sky star")) {
                let far = |p: &(f32, f32, f32)| (p.0 - mx).hypot(p.1 - my) - p.2;
                self.hover = (0..self.on_screen.len())
                    .filter(|i| self.at[*i][2] > 0.3 && far(&self.on_screen[*i]) < 13.0 * p)
                    .min_by(|x, y| far(&self.on_screen[*x]).total_cmp(&far(&self.on_screen[*y])));
                if self.hover.is_none() && a.ui.under(mx, my).is_none() {
                    self.over = self.figure_at(a, mx, my);
                }
            }
        }
        let keys = a.ui.keys && a.ui.focus == star_key(self.on) && self.connect.is_none();
        let shine = self.hover.or(Some(self.on).filter(|_| keys || self.chosen && self.connect.is_none())).filter(|i| *i < sky.stars.len());
        if shine != self.shine.0 {
            self.shine = (shine, a.t);
        }
        let grow = a.ui.since(self.shine.1, 0.0, 0.32);
        let lit = a.ui.ease(id("sky lit"), (shine.is_some() || !self.found.is_empty() || self.connect.is_some()) as u8 as f32, 0.25);
        let pair = self.asked.as_ref().filter(|_| self.connect.is_some()).map(|o| match o {
            Open::Named(l) => (self.star(&l.from), self.star(&l.to)),
            Open::Alone(p) => (self.star(p), None),
        });
        let found: std::collections::HashSet<usize> = self.found.iter().copied().collect();
        let mine = |i: usize| match pair {
            Some(p) => p.0 == Some(i) || p.1 == Some(i),
            None if !found.is_empty() => found.contains(&i),
            None => shine.is_some_and(|s| s == i || sky.stars[s].near.contains(&i)),
        };
        let web = a.ui.ease(id("sky web"), self.web.is_some() as u8 as f32, 0.5);
        let whole = 1.0 - web;
        let lit_group = self
            .over
            .or_else(|| pair.and_then(|p| p.0.or(p.1)).or(shine.filter(|_| found.is_empty())).map(|i| sky.stars[i].group))
            .filter(|g| sky.groups[*g].figure.is_some());
        // At the head and at the keys below, everything fades away.
        let (top, foot) = (self.area.y, self.area.bottom());
        let (all, soft) = (r(0.0, top - 40.0 * u, w, foot - top + 68.0 * u), [0.0, 34.0 * u, 0.0, 22.0 * u]);
        a.g.soft_clip(all, soft);
        // The links and the smallest dots: so many that they're drawn together.
        let mut threads = std::mem::take(&mut self.threads);
        threads.clear();
        // What's behind: the hemispheres with their figures.
        if whole > 0.01 && self.born > 0.0 {
            let mark = shine.filter(|i| !sky.stars[*i].ghost()).and_then(|i| {
                let t = changed_on(a, &sky.stars[i].path)?;
                Some((sky.groups[sky.stars[i].group].half, day_of_year(t), t))
            });
            let chart = Chart {
                sky: &sky,
                halves: &self.halves,
                groups: &self.groups,
                free: &self.free,
                mid: self.mid,
                centre: c,
                scale: s,
                there: whole,
                born: self.born,
                lit: lit_group,
                back: lit,
                marks: &self.marks,
                mark,
            };
            chart.draw(a, &mut threads);
        }
        if web > 0.01
            && let Some(i) = self.web.filter(|i| *i < self.on_screen.len())
        {
            let at = self.on_screen[i];
            for (which, ring) in [self.rings.0, self.rings.1].into_iter().enumerate() {
                if ring > 0.0 {
                    draw_orbit(a, which, (at.0, at.1), ring * s, web);
                }
            }
        }
        // The links. The more there are, the fainter each one, or they'd cover the sky.
        let thin = (sky.lines.len() as f32 / 300.0).within(1.0, 24.0).sqrt();
        let quiet = 0.46 / thin * (1.0 - 0.55 * lit);
        let view = r(0.0, 0.0, w, h);
        // Thousands of links blur into a haze, so there they're straight, and the tiniest aren't drawn at all.
        let haze = sky.lines.len() > 1500;
        for (i, j) in &sky.lines {
            let there = self.at[*i][2].min(self.at[*j][2]);
            if there < 0.02 || shine == Some(*i) || shine == Some(*j) {
                continue;
            }
            let (m, n) = (self.on_screen[*i], self.on_screen[*j]);
            let hub = sky.stars[*i].hub || sky.stars[*j].hub;
            let k = quiet * there * if hub { 0.42 } else { 1.0 };
            if sky.stars[*i].ghost() || sky.stars[*j].ghost() {
                if m.0.max(n.0) >= 0.0 && m.0.min(n.0) <= w && m.1.max(n.1) >= 0.0 && m.1.min(n.1) <= h {
                    dashes(a, m, n, 1.0, 1.0 * p, with(IVORY, k));
                }
            } else if haze {
                let off = m.0.max(n.0) < 0.0 || m.0.min(n.0) > w || m.1.max(n.1) < 0.0 || m.1.min(n.1) > h;
                if !off && (m.0 - n.0).abs() + (m.1 - n.1).abs() > 12.0 * p {
                    threads.push(Thread::line((m.0, m.1), (n.0, n.1), 0.9 * p, with(GOLD, k)));
                }
            } else if let Some(c) = bent((m.0, m.1), (n.0, n.1), 52.0 * s, (14.0 * s, 14.0 * s)) {
                weave(&mut threads, c, view, if hub { 0.8 * p } else { 0.9 * p }, with(GOLD, k));
            }
        }
        // Those of the star you're on grow out of it.
        if let Some(i) = shine {
            let m = self.on_screen[i];
            let k = glide(grow);
            let many = sky.stars[i].near.len() > 48;
            for j in &sky.stars[i].near {
                let n = self.on_screen[*j];
                let there = self.at[*j][2].min(self.at[i][2]);
                if there < 0.02 {
                    continue;
                }
                if many {
                    let n = (blend_to(m.0, n.0, k), blend_to(m.1, n.1, k));
                    let each = 0.32 / (sky.stars[i].near.len() as f32 / 48.0).sqrt();
                    threads.push(Thread::line((m.0, m.1), (n.0, n.1), 1.0 * p, with(GOLD, each.max(0.05) * there)));
                } else if let Some((f, mid, t)) = bent((m.0, m.1), (n.0, n.1), 26.0 * u, (m.2 + 3.0 * p, n.2 + 3.0 * p)) {
                    // The first part of the curve, as far as it has grown.
                    let lerp = |a: (f32, f32), b: (f32, f32)| (blend_to(a.0, b.0, k), blend_to(a.1, b.1, k));
                    let mid_k = lerp(f, mid);
                    let end = lerp(mid_k, lerp(mid, t));
                    // Those of the note about a whole section are so many that they stay thin.
                    if sky.stars[i].hub || sky.stars[*j].hub {
                        weave(&mut threads, (f, mid_k, end), view, 1.0 * p, with(GOLD, 0.62 * there));
                    } else {
                        weave(&mut threads, (f, mid_k, end), view, 5.0 * p, with(GOLD, 0.16 * there));
                        weave(&mut threads, (f, mid_k, end), view, 1.7 * p, with(mix(GOLD, IVORY, 0.3), there));
                    }
                }
            }
        }
        // Where a star is, how large, how much of it is there, and how much it stands out. None: not on the screen.
        let dim = |i: usize| if mine(i) { 1.0 } else { 1.0 - lit * if found.is_empty() && pair.is_none() { 0.36 } else { 0.7 } };
        let many = sky.stars.len() > 700 && z < 0.6;
        let cream = rgba(255, 246, 223, 1.0);
        let (places, spots) = (&self.at, &self.on_screen);
        let seen = |i: usize| {
            let ((x, y, rad), there) = (spots[i], places[i][2]);
            if there < 0.02 || x < -rad * 3.0 || x > w + rad * 3.0 || y < -rad * 3.0 || y > h + rad * 3.0 {
                return None;
            }
            let big = if shine == Some(i) { grow } else { 0.0 };
            Some((x, y, rad * (1.0 + 0.16 * big) * (0.4 + 0.6 * there), there * dim(i), big))
        };
        let light = |i: usize, rad: f32, k: f32, big: f32| {
            let glow: f32 = 1.0 - near;
            (!many || sky.stars[i].near.len() > 4 || shine == Some(i))
                .then(|| (rad * (3.4 + 1.6 * big) * glow.max(0.45), with(sky.stars[i].colour, (0.46 + 0.25 * big) * k * glow.max(0.7))))
        };
        // From further away, where no star shows its picture, all of them go along with the links in one go.
        let links = threads.len();
        let together = near <= 0.005 && pair.is_none() && self.linked.is_none();
        for i in 0..if together { sky.stars.len() } else { 0 } {
            let Some((x, y, rad, k, big)) = seen(i) else { continue };
            if sky.stars[i].ghost() {
                threads.push(Thread::round(x, y, rad + 2.0 * u, 1.3 * p, with(IVORY, 0.55 * k)));
                continue;
            }
            if let Some((r, c)) = light(i, rad, k, big) {
                threads.push(Thread::glow(x, y, r, c));
            }
            let turn = if shine == Some(i) { glide(grow) * 2.0 } else { 0.0 };
            chart::stars(&mut threads, sky.stars[i].near.len(), (x, y), rad, turn, with(cream, k * (1.0 - near * 0.9)), a.px());
        }
        a.g.unsoft();
        let done = a.g.threads(&threads, [all.y, soft[1], all.bottom(), soft[3]]);
        a.g.soft_clip(all, soft);
        if !done {
            // While the page comes in, and in tests.
            threads[..links].iter().for_each(|t| t.draw(&a.g));
        }
        // What could become a line.
        if let Some((Some(i), Some(j))) = pair
            && self.linked.is_none()
        {
            let (m, n) = (self.on_screen[i], self.on_screen[j]);
            let run = if a.less || a.testing { 0.0 } else { (a.t * 0.9).fract() as f32 };
            dashes(a, m, n, run, 1.8 * p, white(0.85));
            if !a.less && !a.testing {
                a.ui.moving = true;
            }
        }
        if let Some((i, j, since)) = self.linked {
            let k = a.ui.since(since, 0.0, 0.45);
            let (m, n) = (self.on_screen[i], self.on_screen[j]);
            let e = glide(k);
            let q = (blend_to(m.0, n.0, e), blend_to(m.1, n.1, e));
            a.g.line(m.0, m.1, q.0, q.1, 7.0 * p, with(GOLD, 0.3 * (1.0 - 0.6 * k)));
            a.g.line(m.0, m.1, q.0, q.1, 2.4 * p, white(1.0));
            a.g.lamp(q.0, q.1, 30.0 * u * (1.4 - 0.4 * k), white(0.8 * (1.0 - k * 0.6)));
        }
        // The stars.
        let rest: Vec<_> = (0..if together && done { 0 } else { sky.stars.len() }).filter_map(|i| Some((i, seen(i)?))).collect();
        self.threads = threads;
        for (i, (x, y, rad, k, big)) in rest {
            let star = &sky.stars[i];
            let me = shine == Some(i);
            let tint = star.colour;
            if star.ghost() {
                a.g.ring(x, y, rad + 2.0 * u, 1.3 * p, with(IVORY, 0.55 * k));
                continue;
            }
            if let Some((r, c)) = light(i, rad, k, big) {
                a.g.spark(x, y, r, c);
            }
            if near < 0.995 {
                chart::star(a, star.near.len(), (x, y), rad, if me { glide(grow) * 2.0 } else { 0.0 }, with(cream, k * (1.0 - near * 0.9)));
            }
            if near > 0.005 {
                let (src, at) = self.picture(a, i);
                let b = r(x - rad, y - rad, rad * 2.0, rad * 2.0);
                a.g.save();
                a.g.fade(near * k);
                a.art(&src, if rad > 58.0 { Size::Tile } else { Size::Small }, b, rad, at);
                a.g.ring(x, y, rad - 0.9 * p, 1.8 * p, with(tint, 0.95));
                a.g.ring(x, y, rad + 3.0 * p, 0.7 * p, with(IVORY, 0.45));
                // A mark on its rim for each note it's linked with, on the side where that one is.
                for j in star.near.iter().take(32) {
                    let n = self.on_screen[*j];
                    let long = (n.0 - x).hypot(n.1 - y).max(1.0);
                    let (dx, dy) = ((n.0 - x) / long, (n.1 - y) / long);
                    let (from, to) = (rad + 3.0 * p, rad + 8.0 * p);
                    a.g.line(x + dx * from, y + dy * from, x + dx * to, y + dy * to, 1.4 * p, with(GOLD, 0.9));
                }
                a.g.restore();
            }
        }
        // A ring around the one you're on, and one that spreads when you come to it.
        if let Some(i) = Some(self.on).filter(|i| keys && *i < self.on_screen.len()) {
            let (x, y, rad) = self.on_screen[i];
            let rad = rad * 1.16 + 6.0 * p;
            a.g.ring(x, y, rad, 2.4 * p, accent(1.0));
            if grow < 1.0 && !a.ui.calm {
                a.g.ring(x, y, rad + 26.0 * u * glide(grow), 1.6 * p, accent(0.7 * (1.0 - grow)));
            }
        }
        // Names of the figures, curved around them like in an atlas.
        let far = whole
            * (1.0 - smooth(((z - 1.3) / 0.9).within(0.0, 1.0)))
            * (1.0 - 0.2 * lit)
            * smooth(((a.t - self.born) as f32 - 0.6).within(0.0, 1.0));
        if far > 0.01 && self.born > 0.0 {
            for (g, group) in sky.groups.iter().enumerate() {
                if group.figure.is_none() {
                    continue;
                }
                let (Some(at), Some(half)) = (self.groups.get(g).copied(), self.halves.get(group.half).copied()) else { continue };
                let (x, y, radius) = (c.0 + (at.0 - self.mid.0) * s, c.1 + (at.1 - self.mid.1) * s, at.2 * s);
                if x + radius * 1.3 < 0.0 || x - radius * 1.3 > w || y + radius * 1.3 < 0.0 || y - radius * 1.3 > h {
                    continue;
                }
                let low = at.1 > half.1 + half.2 * 0.04;
                let on = lit_group == Some(g);
                // (In steps of half a point, or every letter would be made anew for each picture while you zoom.)
                let size = ((radius * 0.11).within(a.m(9.5, 12.0), a.m(13.0, 19.0)) * 2.0).round() / 2.0;
                // A long name by a small figure goes around it on a wider circle, so it stays readable.
                let long = group.name.chars().count() as f32 * size * 0.95;
                let around = (radius * 0.97 + size * if low { 1.0 } else { 0.1 }).max(long / 2.4);
                let k = far
                    * if on {
                        1.0
                    } else if group.stars == 0 {
                        0.5
                    } else {
                        0.82
                    };
                a.g.say_round(
                    &group.name.to_uppercase(),
                    font(size).weight(600),
                    (x, y),
                    around,
                    if low { PI / 2.0 } else { -PI / 2.0 },
                    low,
                    size * 0.28,
                    with(mix(group.colour, IVORY, if on { 0.4 } else { 0.0 }), k),
                );
                // A figure of your world that waits for its first star.
                if on && group.stars == 0 && self.over == Some(g) {
                    let wide = 220.0 * u;
                    let none =
                        a.g.words(&format!("No {} yet", group.name.to_lowercase()), font(a.m(13.0, 16.0)).weight(700).centre(), wide);
                    let add = a.g.words("Click to add the first", font(a.m(11.5, 14.0)).centre(), wide);
                    let b = r(x - wide / 2.0, y - none.h, wide, none.h + add.h + 8.0 * u);
                    a.g.glass(b.grow(4.0 * u), 12.0 * u, [0.04, 0.06, 0.13, 0.82], 0.2);
                    a.g.say(&none, b.x, b.y + 3.0 * u, IVORY);
                    a.g.say(&add, b.x, b.y + 5.0 * u + none.h, with(IVORY, 0.7));
                }
            }
        }
        // Before your world has a single note, its half says how to begin.
        let mut kinds = sky.groups.iter().filter(|g| g.kind.is_some()).peekable();
        let bare = kinds.peek().is_some() && kinds.all(|g| g.stars == 0);
        if let Some(half) = self.halves.first().copied().filter(|_| bare && a.pad.is_none() && self.over.is_none() && far > 0.01) {
            let (x, y, radius) = (c.0 + (half.0 - self.mid.0) * s, c.1 + (half.1 - self.mid.1) * s, half.2 * s);
            let t = a.g.words("Click a figure to start your world", font(a.m(11.5, 15.0)).weight(600).centre(), radius * 0.9);
            a.g.say(&t, x - radius * 0.45, y + radius * 0.17, with(IVORY, 0.72 * far));
        }
        // Names of the stars.
        self.name_stars(a);
        let t = font(a.m(11.5, 14.0)).weight(500).centre();
        let hub = shine.is_some_and(|s| sky.stars[s].hub);
        for i in 0..sky.stars.len() {
            let (x, y, rad) = self.on_screen[i];
            if self.at[i][2] < 0.2 || x < -120.0 * u || x > w + 120.0 * u || y < top - 60.0 * u || y > h {
                continue;
            }
            // The one about a whole section is linked with so many that their names would cover each other.
            let own = mine(i) && (pair.is_some() || found.len() < 30) && (!hub || shine == Some(i) || self.names.get(i) == Some(&true));
            let want = own || self.names.get(i) == Some(&true) && (lit < 0.5 || self.web.is_some() || z > 1.0);
            let k = a.ui.ease(id(("star name", i)), want as u8 as f32, 0.2);
            if k < 0.01 {
                continue;
            }
            let k = k * self.at[i][2] * if own { 1.0 } else { 0.8 * dim(i) };
            // In steps, so a name isn't laid out again for every picture while you zoom.
            let wide = (150.0 * u * (z.within(0.9, 1.6) * 8.0).ceil() / 8.0).max(120.0 * a.dpi).round();
            let v = a.g.words(&sky.stars[i].name, if shine == Some(i) { t.weight(700) } else { t }, wide);
            let (tx, ty) = (x - wide / 2.0, y + rad + 4.0 * u);
            a.g.say(&v, tx + 1.0 * p, ty + 1.0 * p, [0.0, 0.0, 0.0, 0.75 * k]);
            a.g.say(&v, tx, ty, white(k));
        }
        a.g.unsoft();
        // For the mouse and the keys.
        if let Some(i) = self.hover {
            let (x, y, rad) = self.on_screen[i];
            a.ui.row = 10;
            let rad = rad.max(12.0 * p);
            let s = a.ui.put(&a.g, id("sky star"), r(x - rad, y - rad, rad * 2.0, rad * 2.0), Act::Tell(STAR + i as u32));
            s.mouse_only = true;
        }
        if !sky.stars.is_empty() && self.connect.is_none() {
            let (x, y, rad) = self.on_screen[self.on];
            a.ui.row = 10;
            let s = a.ui.put(&a.g, star_key(self.on), r(x - rad, y - rad, rad * 2.0, rad * 2.0), Act::Tell(STAR + self.on as u32));
            s.first = true;
        }
    }
    /// What the star you chose is.
    fn draw_panel(&mut self, a: &mut App) {
        let show = self.chosen && self.connect.is_none() && self.on < self.sky.stars.len() && self.find.is_none();
        let k = a.ui.ease(id("sky panel"), show as u8 as f32, 0.28);
        if k < 0.005 {
            self.panel = R::default();
            return;
        }
        let (u, on) = (a.u, self.on);
        let sky = self.sky.clone();
        let star = &sky.stars[on];
        let pw = a.m(240.0, 330.0).min(a.g.w * 0.4);
        let pad = 18.0 * u;
        let inner = pw - pad * 2.0;
        let (title, about, label) = if star.ghost() {
            let from: Vec<&str> = star.near.iter().map(|i| sky.stars[*i].name.as_str()).collect();
            (star.name.clone(), format!("Named in {}, but it has no note yet.", and_more(&from, 2)), String::new())
        } else {
            let i = a.note_item(&star.path);
            (star.name.clone(), a.v.summary_of(&star.path), i.label.clone())
        };
        let n = star.near.len();
        let links = if n == 0 { "Not linked with anything yet".to_string() } else { format!("Linked with {}", amount(n, "note")) };
        let kind = if star.ghost() || label.is_empty() { links } else { format!("{label}   ·   {links}") };
        let tf = font(a.m(18.0, 24.0)).weight(700).apart(-0.01).lines(2);
        let (tw, aw) = (a.g.words(&title, tf, inner), a.g.words(&about, font(a.m(12.5, 15.5)).lines(4), inner));
        let kw = a.g.words(&kind, font(a.m(11.0, 13.0)).lines(2), inner);
        let art_h = if star.ghost() || a.g.h < 620.0 * a.dpi { 0.0 } else { pw * 0.5 };
        let bh = a.m(30.0, 38.0);
        let full = art_h
            + pad * 0.9
            + tw.h
            + 4.0 * u
            + kw.h
            + if about.is_empty() { 0.0 } else { 10.0 * u + aw.h }
            + 16.0 * u
            + (bh + 8.0 * u) * 2.0
            + pad * 0.7;
        let bottom = self.area.bottom() - 6.0 * u;
        let b = r(a.edge() - (1.0 - k) * 40.0 * u, bottom - full, pw, full);
        self.panel = if show { b } else { R::default() };
        a.g.save();
        a.g.fade(k);
        a.g.glass(b, 20.0 * u, [0.07, 0.08, 0.12, 0.72], 0.16);
        if art_h > 0.0 {
            let (src, at) = self.picture(a, on);
            a.g.clip(b);
            a.art(&src, Size::Card, r(b.x, b.y, pw, art_h), 20.0 * u, at);
            a.g.unclip();
        }
        let mut y = b.y + art_h + pad * 0.9;
        a.g.say(&tw, b.x + pad, y, white(1.0));
        y += tw.h + 4.0 * u;
        a.g.say(&kw, b.x + pad, y, mix(star.colour, white(1.0), 0.35));
        y += kw.h;
        if !about.is_empty() {
            y += 10.0 * u;
            a.g.say(&aw, b.x + pad, y, white(0.78));
            y += aw.h;
        }
        y += 16.0 * u;
        let off = a.ui.off;
        a.ui.off = off || !show;
        a.ui.row = 30;
        let half = (inner - 8.0 * u) / 2.0;
        let put = |a: &mut App, key: &'static str, b: R, label: &str, icon: &'static str, main: bool, n: u32| {
            a.small(id(key), b, label, Some(icon), main, Act::Tell(n));
            if let Some(s) = a.ui.spot_mut(id(key)) {
                s.mouse_only = true;
            }
        };
        if star.ghost() {
            put(a, "sky open", r(b.x + pad, y, inner, bh), "Make a note for it…", "circle-plus", true, OPEN);
        } else {
            put(a, "sky open", r(b.x + pad, y, half, bh), "Open", "file-text", true, OPEN);
            put(a, "sky link", r(b.x + pad + half + 8.0 * u, y, half, bh), "Link…", "link-2", false, LINK);
            y += bh + 8.0 * u;
            let whole = self.web == Some(on);
            put(
                a,
                "sky around",
                r(b.x + pad, y, inner, bh),
                if whole { "The whole sky" } else { "Only what's around it" },
                if whole { "sparkles" } else { "waypoints" },
                false,
                if whole { WHOLE } else { WEB },
            );
        }
        a.ui.off = off;
        a.g.restore();
    }
    fn draw_find(&mut self, a: &mut App) {
        let k = a.ui.ease(id("sky find in"), self.find.is_some() as u8 as f32, 0.2);
        let Some(f) = &mut self.find else { return };
        let (u, size) = (a.u, a.m(15.0, 20.0));
        let (w, h) = (a.m(300.0, 460.0).min(a.g.w - a.edge() * 2.0), a.m(42.0, 54.0));
        let b = r((a.g.w - w) / 2.0, self.area.y + 6.0 * u - (1.0 - k) * 14.0 * u, w, h);
        a.g.save();
        a.g.fade(k);
        a.g.shadow(b, 30.0 * u, 0.4);
        a.g.glass(b, h / 2.0, [0.10, 0.11, 0.16, 0.86], 0.25);
        a.g.icon("search", b.x + 18.0 * u, b.cy() - size * 0.55, size * 1.1, 2.0, white(0.8));
        a.ui.row = 5;
        a.ui.put(&a.g, id("sky find"), b, Act::Tell(FIELD)).first = true;
        let n = if f.text.trim().is_empty() { String::new() } else { self.found.len().to_string() };
        let nw = a.g.wide(&n, font(size * 0.8));
        a.g.text(&n, b.right() - 20.0 * u - nw, b.cy() - size * 0.55, font(size * 0.8), nw + 4.0, QUIET);
        self.field_at = r(b.x + 18.0 * u + size * 1.1 + 12.0 * u, b.cy() - size * 0.725, w - 60.0 * u - size * 1.1 - nw, size * 1.45);
        a.draw_field(f, self.field_at, size, true);
        a.g.restore();
    }
    /// The question whether two notes belong together.
    fn draw_question(&mut self, a: &mut App) {
        let (Some(i), Some(asked)) = (self.connect, self.asked.clone()) else { return };
        let (u, w) = (a.u, a.m(380.0, 700.0).min(a.g.w - a.edge() * 2.0));
        let pad = 24.0 * u;
        let inner = w - pad * 2.0;
        let named = self.open.iter().filter(|o| matches!(o, Open::Named(_))).count();
        let done = self.linked.is_some();
        let (title, line, mark) = match &asked {
            Open::Named(l) => {
                let from = l.around.find(l.words.as_str()).map(|p| l.around[..p].encode_utf16().count() as u32);
                let mark =
                    from.map(|f| Mark { from: f, to: f + l.words.encode_utf16().count() as u32, bold: true, ink: 5, ..Default::default() });
                (
                    if done {
                        format!("{} and {} are linked", stem(&l.from), stem(&l.to))
                    } else {
                        format!("Link {} with {}?", stem(&l.from), stem(&l.to))
                    },
                    l.around.clone(),
                    mark,
                )
            }
            Open::Alone(p) => (format!("{} isn't linked with anything", stem(p)), "What does it belong to?".into(), None),
        };
        let tw = a.g.words(&title, font(a.m(17.0, 24.0)).weight(700).lines(2), inner);
        let lw = a.g.rich(&line, mark.as_slice(), font(a.m(13.5, 17.5)).lines(3), inner);
        let bh = a.m(36.0, 46.0);
        let h = pad + tw.h + 8.0 * u + lw.h + 18.0 * u + bh + pad * 0.9;
        let b = r((a.g.w - w) / 2.0, self.area.bottom() - h - 8.0 * u, w, h);
        a.g.shadow(b, 40.0 * u, 0.45);
        a.g.glass(b, 22.0 * u, [0.08, 0.09, 0.14, 0.84], 0.2);
        a.g.say(&tw, b.x + pad, b.y + pad, white(1.0));
        a.g.say(&lw, b.x + pad, b.y + pad + tw.h + 8.0 * u, white(0.82));
        let y = b.bottom() - pad * 0.9 - bh;
        let mut x = b.x + pad;
        a.ui.row = 20;
        let is_named = matches!(asked, Open::Named(_));
        let many = named > 1 && is_named;
        let yes = if done {
            ("Linked", "check")
        } else if is_named {
            ("Link them", "link-2")
        } else {
            ("Choose…", "waypoints")
        };
        let mut l = vec![(id("sky yes"), yes.0.to_string(), yes.1, true, YES), (id("sky no"), "Leave it".into(), "x", false, NO)];
        if many {
            l.push((id("sky all"), format!("Link all {named}"), "list-checks", false, ALL));
        }
        for (key, label, icon, main, n) in l {
            let bw = a.pill_width(&label, true) * 0.86;
            a.small(key, r(x, y, bw, bh), &label, Some(icon), main, Act::Tell(n));
            if main && let Some(s) = a.ui.spot_mut(key) {
                s.first = true;
            }
            x += bw + 10.0 * u;
        }
        let t = if done { String::new() } else { format!("{} of {}", i + 1, self.open.len()) };
        let tw = a.g.wide(&t, font(a.m(12.5, 15.5)));
        a.g.text(&t, b.right() - pad - tw, y + bh / 2.0 - a.m(12.5, 15.5) * 0.7, font(a.m(12.5, 15.5)), tw + 4.0, QUIET);
        a.ui.fallback = id("sky yes");
    }
}
/// A link as a soft curve: where it begins, what it bends towards and where it ends. stop: how much room it leaves at either end.
#[allow(clippy::type_complexity)]
fn bent(p: (f32, f32), q: (f32, f32), most: f32, stop: (f32, f32)) -> Option<((f32, f32), (f32, f32), (f32, f32))> {
    let long = (q.0 - p.0).hypot(q.1 - p.1);
    if long < stop.0 + stop.1 + 4.0 {
        return None;
    }
    let (x, y) = ((q.0 - p.0) / long, (q.1 - p.1) / long);
    let bow = (long * 0.1).min(most);
    let from = (p.0 + x * stop.0, p.1 + y * stop.0);
    let to = (q.0 - x * stop.1, q.1 - y * stop.1);
    Some((from, ((from.0 + to.0) / 2.0 - y * bow, (from.1 + to.1) / 2.0 + x * bow), to))
}
/// Adds a curve, if any of it is on the screen.
fn weave(to: &mut Vec<Thread>, (f, m, t): ((f32, f32), (f32, f32), (f32, f32)), view: R, width: f32, c: Colour) {
    let view = view.grow(width);
    let out = f.0.max(m.0).max(t.0) < view.x
        || f.0.min(m.0).min(t.0) > view.right()
        || f.1.max(m.1).max(t.1) < view.y
        || f.1.min(m.1).min(t.1) > view.bottom();
    if !out {
        to.push(Thread::curve(f, m, t, width, c));
    }
}
/// A line of dashes. `run`: how far they have moved.
fn dashes(a: &App, p: (f32, f32, f32), q: (f32, f32, f32), run: f32, width: f32, c: Colour) {
    let long = (q.0 - p.0).hypot(q.1 - p.1);
    let step = 11.0 * a.px();
    if long < step || long > 6000.0 {
        return;
    }
    let (ux, uy) = ((q.0 - p.0) / long, (q.1 - p.1) / long);
    let mut at = p.2 + step * run;
    while at < long - q.2 {
        let to = (at + step * 0.5).min(long - q.2);
        a.g.line(p.0 + ux * at, p.1 + uy * at, p.0 + ux * to, p.1 + uy * to, width, c);
        at += step;
    }
}
/// "A", "A and B", "A, B and 3 more".
fn and_more(l: &[&str], most: usize) -> String {
    match l.len() {
        0 => String::new(),
        1 => l[0].into(),
        n if n <= most => format!("{} and {}", l[..n - 1].join(", "), l[n - 1]),
        n => format!("{} and {} more", l[..most].join(", "), n - most),
    }
}
fn find_loose(notes: &Notes, left: &[(String, String)]) -> Vec<Loose> {
    super::loose::find(notes, left, 400)
}

impl View for SkyPage {
    fn name(&self) -> &'static str {
        "sky"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        let name = |i: usize| self.sky.stars.get(i).map_or("-", |s| &s.name);
        let ghosts = self.sky.stars.iter().filter(|s| s.ghost()).count();
        format!(
            "{} stars, {} without a note, {} lines, {} groups | on {} | web {} | found {} | open {} at {:?} | zoom {:.2} | placed {} | figure {}",
            self.sky.stars.len(),
            ghosts,
            self.sky.lines.len(),
            self.sky.groups.len(),
            name(self.on),
            self.web.map_or("-", name),
            self.found.len(),
            self.open.len(),
            self.connect,
            self.zoom.exp(),
            self.placed.is_none(),
            self.over.map_or("-", |g| &self.sky.groups[g].name)
        )
    }
    fn changed(&mut self, a: &mut App) {
        self.read(a);
    }
    fn typing(&self) -> bool {
        self.find.is_some()
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        Some(Writes { done: Done::Press(Press::of(Key::Enter), "Go there".into()), ..Writes::find(self.find.as_mut()?) })
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("atlas", "Sky of notes".into(), Some(1)))
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.0, shade: 0.0, near: 0.0, ..PAGE_LOOK }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        if self.connect.is_some() {
            return vec![(Cap::Open, "Choose"), (Cap::Tick, "Leave it"), (Cap::Back, "Stop")];
        }
        if self.find.is_some() {
            return vec![(Cap::Text("↑"), ""), (Cap::Text("↓"), "Another one"), (Cap::Open, "Go there"), (Cap::Back, "Done")];
        }
        let mut l = vec![
            (Cap::Open, "Open"),
            (Cap::Tick, if self.web.is_some() && self.web == Some(self.on) { "Whole sky" } else { "Only what's around it" }),
            (Cap::Search, "Find"),
            (Cap::Text("PgUp"), ""),
            (Cap::Text("PgDn"), "Zoom"),
            (Cap::Options, "Options"),
        ];
        l.push((Cap::Back, if self.web.is_some() { "Whole sky" } else { "Back" }));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let y = a.top_y() + a.m(34.0, 44.0) + 30.0 * u + a.m(38.0, 56.0) + 18.0 * u;
        self.area = r(0.0, y, w, h - 64.0 * u - y);
        if !std::mem::replace(&mut self.begun, true) {
            self.read(a);
        }
        self.arrive(a);
        // On to the next pair, a moment after the last one.
        if let Some(t) = self.after {
            if a.t >= t {
                self.after = None;
                self.linked = None;
                self.go_on_after(a);
            } else {
                a.ui.wake_at(t);
            }
        }
        if self.born > 0.0 {
            self.travel(a);
            if self.on_screen.len() == self.sky.stars.len() && self.to.len() == self.sky.stars.len() {
                self.draw_sky(a);
            }
        }
        let sky = self.sky.clone();
        let (title, about) = match self.web.filter(|_| self.connect.is_none()) {
            Some(i) => (
                sky.stars[i].name.clone(),
                match sky.stars[i].near.len() {
                    0 => "Not linked with anything yet".into(),
                    n => format!("Linked with {}", amount(n, "note")),
                },
            ),
            None => ("Sky of notes".into(), format!("{}, {}", amount(sky.notes(), "note"), amount(sky.lines.len(), "link"))),
        };
        let mut buttons = vec![];
        if self.connect.is_none() {
            if self.web.is_some() {
                buttons.push((Some("sparkles"), "Whole sky".into(), Act::Tell(WHOLE)));
            }
            buttons.push((Some("search"), "Find".into(), Act::Tell(FIND)));
            if !self.open.is_empty() {
                buttons.push((Some("waypoints"), format!("Connect {}", self.open.len()), Act::Tell(CONNECT)));
            }
        }
        a.page_head(&title, &about, buttons);
        a.ui.fallback = if sky.stars.is_empty() || self.connect.is_some() { id("page back") } else { star_key(self.on) };
        self.draw_panel(a);
        self.draw_question(a);
        self.draw_find(a);
        if sky.stars.is_empty() && self.placed.is_none() {
            a.g.text(
                "There are no notes yet. Every one you make becomes a star here.",
                a.edge(),
                y + 10.0 * u,
                font(a.m(15.0, 20.0)),
                w - a.edge() * 2.0,
                QUIET,
            );
        }
        let zb = a.m(26.0, 32.0);
        for (i, (icon, n)) in [("minus", OUT), ("maximize-2", WHOLE), ("plus", IN)].into_iter().enumerate() {
            let key = id(("sky zoom", i));
            a.ui.row = 40;
            a.small(
                key,
                r(w - a.edge() - zb, self.area.bottom() - (zb + 7.0 * u) * (i + 1) as f32, zb, zb),
                "",
                Some(icon),
                false,
                Act::Tell(n),
            );
            if let Some(s) = a.ui.spot_mut(key) {
                s.mouse_only = true;
            }
        }
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            FIND => {
                a.sound(Sound::Popup);
                self.find = Some(Field::new("", "Find a star", false));
                self.connect = None;
                a.ui.want = Some(id("sky find"));
            }
            CONNECT => self.start_connecting(a),
            WHOLE if self.web.is_some() => self.set_web(a, None),
            WHOLE => {
                a.sound(Sound::Move);
                self.fit(a);
                self.slow = true;
            }
            OUT => self.zoom_by(a, -0.5, Some(self.centre(a))),
            IN => self.zoom_by(a, 0.5, Some(self.centre(a))),
            OPEN => self.open(a, self.on),
            WEB => self.set_web(a, Some(self.on)),
            LINK => {
                let p = self.sky.stars[self.on].path.clone();
                a.choose_link(&p);
            }
            YES => self.say_yes(a),
            NO => self.say_no(a),
            ALL => self.link_all(a),
            n if n >= STAR => {
                let i = (n - STAR) as usize;
                // The first press shows what it is, the next one opens it.
                if a.ui.keys || self.chosen && self.on == i {
                    self.open(a, i);
                } else {
                    a.sound(Sound::Select);
                    self.go(a, i, true);
                }
            }
            _ => {}
        }
    }
    fn text(&mut self, a: &mut App, t: &str) {
        if let Some(f) = &mut self.find {
            f.put(t);
            f.blink = a.t;
            self.look_for(a);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.sky.stars.is_empty() || self.born == 0.0 {
            return false;
        }
        if let Some(f) = &mut self.find {
            match p.key {
                Key::Up if p.plain() => self.next_found(a, -1),
                Key::Down | Key::Tab if p.plain() => self.next_found(a, 1),
                Key::Enter => {
                    self.find = None;
                    let i = self.on;
                    let any = !self.found.is_empty();
                    self.found.clear();
                    a.ui.want = Some(star_key(i));
                    if any {
                        a.sound(Sound::Select);
                        self.go(a, i, true);
                        a.ui.want = Some(star_key(i));
                    }
                }
                Key::Esc => return false,
                _ => match f.key(p, &mut a.os, a.t) {
                    Did::Changed => self.look_for(a),
                    Did::Nothing => return false,
                    _ => {}
                },
            }
            return true;
        }
        if !p.plain() {
            return false;
        }
        if self.connect.is_some() {
            if matches!(p.key, Key::Char('x')) {
                self.say_no(a);
                return true;
            }
            return false;
        }
        let on_star = a.ui.focus == star_key(self.on) || a.ui.focus == 0;
        let dir = match p.key {
            Key::Left => Some((-1.0, 0.0)),
            Key::Right => Some((1.0, 0.0)),
            Key::Up => Some((0.0, -1.0)),
            Key::Down => Some((0.0, 1.0)),
            _ => None,
        };
        if let Some(d) = dir.filter(|_| on_star) {
            match self.next(d) {
                Some(i) => {
                    a.sound(Sound::Move);
                    self.go(a, i, false);
                }
                None if p.key == Key::Up && !p.again => return false,
                None => a.sound(Sound::End),
            }
            return true;
        }
        match p.key {
            Key::PageUp | Key::Char('-' | '−') => self.zoom_by(a, -0.45, None),
            Key::PageDown | Key::Char('+' | '=') => self.zoom_by(a, 0.45, None),
            Key::Home => self.press(a, WHOLE),
            Key::Char('/') => self.press(a, FIND),
            Key::Char('x') if on_star => {
                let on = self.on;
                let web = if self.web == Some(on) { None } else { Some(on) };
                self.set_web(a, web);
            }
            Key::Char('o') if on_star => self.options(a, self.on),
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if dx.abs() > dy.abs() {
            self.to_mid.0 += dx * 120.0 * a.u / (self.to_zoom.exp() * a.u);
            self.anchor = None;
            self.throw = (0.0, 0.0);
            self.slow = false;
        } else {
            let at = a.ui.mouse();
            self.zoom_by(a, -dy * 0.24, Some(at));
        }
        a.ui.moving = true;
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                if let Some(f) = &mut self.find
                    && self.field_at.grow(8.0 * a.u).has(x, y)
                {
                    a.click_field(f, self.field_at, a.m(15.0, 20.0), x, y, false);
                    return true;
                }
                self.throw = (0.0, 0.0);
                // Buttons work as everywhere.
                if a.ui.under(x, y).is_some_and(|s| s.id != id("sky star") && s.id != star_key(self.on))
                    || self.panel.has(x, y)
                    || self.born == 0.0
                {
                    return self.panel.has(x, y) && a.ui.under(x, y).is_none();
                }
                let far = |p: &(f32, f32, f32)| (p.0 - x).hypot(p.1 - y) - p.2;
                let star = (0..self.on_screen.len())
                    .filter(|i| self.at[*i][2] > 0.3 && far(&self.on_screen[*i]) < 13.0 * a.px())
                    .min_by(|p, q| far(&self.on_screen[*p]).total_cmp(&far(&self.on_screen[*q])));
                self.doing = Some(Doing::Pull { from: (x, y), mid: self.mid, star, moved: false, last: (a.t, x, y), speed: (0.0, 0.0) });
                true
            }
            Mouse::Move(x, y) => match &mut self.doing {
                None => false,
                Some(Doing::Pull { from, mid, moved, last, speed, .. }) => {
                    if !*moved && (x - from.0).hypot(y - from.1) > 5.0 * a.dpi {
                        *moved = true;
                        *from = (x, y);
                        *mid = self.mid;
                    }
                    let dt = (a.t - last.0) as f32;
                    if dt > 0.004 {
                        *speed = (speed.0 * 0.4 + (x - last.1) / dt * 0.6, speed.1 * 0.4 + (y - last.2) / dt * 0.6);
                        *last = (a.t, x, y);
                    }
                    if *moved {
                        let s = self.zoom.exp() * a.u;
                        let to = (mid.0 - (x - from.0) / s, mid.1 - (y - from.1) / s);
                        self.mid = to;
                        self.to_mid = to;
                        self.anchor = None;
                        self.glide[0].stand(to.0);
                        self.glide[1].stand(to.1);
                        a.ui.moving = true;
                    }
                    true
                }
            },
            Mouse::Up(x, y) => match self.doing.take() {
                None => false,
                Some(Doing::Pull { star, moved, last, speed, .. }) => {
                    if moved {
                        let v = |s: f32| s.within(-6000.0, 6000.0);
                        self.throw = if a.t - last.0 < 0.07 && !a.ui.calm { (v(speed.0), v(speed.1)) } else { (0.0, 0.0) };
                        a.ui.moving = true;
                    } else if self.connect.is_none() {
                        match star {
                            Some(i) => {
                                a.ui.keys = false;
                                self.press(a, STAR + i as u32);
                            }
                            // Beside all stars: a figure, or nothing is chosen any more.
                            None => match self.figure_at(a, x, y) {
                                Some(g) => self.choose_figure(a, g),
                                None => self.chosen = false,
                            },
                        }
                    }
                    true
                }
            },
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.find.is_some() {
            self.find = None;
            self.found.clear();
            a.sound(Sound::Cancel);
            a.ui.want = Some(star_key(self.on));
            return true;
        }
        if self.connect.is_some() {
            self.connect = None;
            self.after = None;
            self.linked = None;
            a.sound(Sound::Back);
            self.fit(a);
            self.slow = true;
            a.ui.want = Some(star_key(self.on));
            return true;
        }
        if self.web.is_some() {
            self.set_web(a, None);
            return true;
        }
        false
    }
}
impl SkyPage {
    /// The pair is linked: it's no longer in the list, and the next one comes.
    fn go_on_after(&mut self, a: &mut App) {
        if self.connect.is_none() {
            return;
        }
        // The search after the change has already left it out, or it's still under way.
        if self.open_door.is_some() {
            self.after = Some(a.t + 0.05);
            return;
        }
        self.go_on(a);
    }
}
