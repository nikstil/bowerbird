//! How the map looks on the screen: the ground, everything on it, the names, and what stands around it.
use super::extras::*;
use super::lay::{self, Plan, Shape, THEMES, Tag, with};
use super::page::*;
use super::*;
use crate::base::Within;
use crate::gfx::shards::{Cam, Shard, Shown};
use std::sync::mpsc::channel;

/// Names are laid out at this size and then drawn larger or smaller, so none has to be laid out again while you zoom.
const BASE: f32 = 16.0;
/// The ground of each theme: its colour at the top and at the bottom.
const GROUNDS: [(u32, u32); 10] = [
    (0x04070F, 0x0A1020),
    (0x08090B, 0x0D0E12),
    (0x05070D, 0x0A0E1A),
    (0x0B0B0D, 0x0B0B0D),
    (0x0B0807, 0x120D0A),
    (0x05050D, 0x0A0714),
    (0x07090C, 0x0B0E13),
    (0x0A2230, 0x0E2C3C),
    (0x08080A, 0x0D0C10),
    (0x100E0C, 0x14110E),
];
const fn hex(c: u32) -> Colour {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0]
}
/// A link as a soft curve: where it begins, what it bends towards and where it ends.
fn bent(p: (f32, f32), q: (f32, f32), most: f32) -> ((f32, f32), (f32, f32), (f32, f32)) {
    let long = (q.0 - p.0).hypot(q.1 - p.1).max(0.01);
    let bow = (long * 0.12).min(most) / long;
    (p, ((p.0 + q.0) / 2.0 - (q.1 - p.1) * bow, (p.1 + q.1) / 2.0 + (q.0 - p.0) * bow), q)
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
/// Where the camera stands when names are drawn: on the screen, or over a picture that's being made.
struct Eye {
    mid: (f32, f32),
    at: (f32, f32),
    scale: f32,
    room: R,
    /// You're zooming right now.
    quick: bool,
}
impl Eye {
    fn put(&self, p: (f32, f32)) -> (f32, f32) {
        (self.at.0 + (p.0 - self.mid.0) * self.scale, self.at.1 + (p.1 - self.mid.1) * self.scale)
    }
}

impl SkyPage {
    fn ground_of(a: &App, theme: usize, b: R, radius: f32) {
        let (top, low) = GROUNDS[theme];
        a.g.blend(b, radius, (0.0, b.y), (0.0, b.bottom()), &[(0.0, hex(top)), (1.0, hex(low))]);
    }
    pub fn draw_ground(&mut self, a: &mut App) {
        let all = r(0.0, 0.0, a.g.w, a.g.h);
        a.g.fill(all, hex(GROUNDS[self.theme].0));
        Self::ground_of(a, self.theme, all, 0.0);
        if let Some((_, _, _, t)) = self.old {
            // The ground of the last theme goes along with it.
            if a.t - t > 1.0 {
                self.old = None;
            }
        }
    }

    /* ---------- How each note shows ---------- */

    /// Works out what every note is heading for, and moves it closer to that.
    pub fn tend(&mut self, a: &mut App) {
        self.tend_tour(a);
        self.tend_time(a);
        self.light_up(a);
        let sky = self.sky.clone();
        let n = sky.stars.len();
        // What's under the mouse.
        self.hover = None;
        self.over_ground = None;
        let (mx, my) = if a.ui.keys || !a.ui.mouse_in { (-1.0, -1.0) } else { a.ui.mouse() };
        if mx >= 0.0
            && a.top_view_is_drawn()
            && self.doing.is_none()
            && self.connect.is_none()
            && !self.panel.has(mx, my)
            && !(self.mini.w > 0.0 && self.mini.has(mx, my))
            && a.ui.under(mx, my).is_none_or(|s| s.id == id("sky star") || s.id == star_key(self.on))
        {
            self.over_ground = self.ground_at(a, mx, my);
            let near = self.laid.spots.first().is_some_and(|s| s.size * self.scale(a) > 7.0 * a.px());
            self.hover = self.note_at(a, mx, my).filter(|_| near);
            if self.hover.is_some()
                && self.over_ground.is_some_and(|g| self.laid.grounds[g].tag.room.has(self.point(a, mx, my).0, self.point(a, mx, my).1))
            {
                self.hover = None;
            }
        }
        let quiet = self.extras.themes || self.extras.time.is_some() || !self.extras.way.is_empty();
        let shine = self
            .hover
            .or(Some(self.on).filter(|_| !quiet && self.connect.is_none() && self.chosen))
            .filter(|i| *i < n && self.find.is_none());
        if shine != self.shine.0 {
            self.shine = (shine, a.t);
        }
        let pair: Option<(Option<usize>, Option<usize>)> = self.asked.as_ref().filter(|_| self.connect.is_some()).map(|o| match o {
            Open::Named(l) => (self.star(&l.from), self.star(&l.to)),
            Open::Alone(p) => (self.star(p), None),
        });
        let searching = self.find.as_ref().is_some_and(|f| !f.text.trim().is_empty());
        let mut found = vec![false; if searching { n } else { 0 }];
        for i in self.found.iter().filter(|_| searching) {
            found[*i] = true;
        }
        let mut near = vec![false; if shine.is_some() { n } else { 0 }];
        // Notes that are linked with nearly everything don't dim the rest.
        let wide = shine.is_some_and(|s| sky.stars[s].near.len() * 2 > n || sky.stars[s].near.is_empty());
        if let Some(s) = shine {
            for j in &sky.stars[s].near {
                near[*j] = true;
            }
        }
        let mut way = vec![false; if self.extras.way.is_empty() { 0 } else { n }];
        for i in &self.extras.way {
            way[*i] = true;
        }
        let light = self.extras.light != Light::None && self.extras.levels.len() == n;
        let only = self.ground.filter(|_| shine.is_none());
        if self.fresh.0 != self.map {
            self.fresh = (self.map, self.how_fresh(a.now));
        }
        self.shown.resize(n, [0.0, 0.0, 0.0, 0.6]);
        let age = (a.t - self.born) as f32;
        let calm = a.ui.calm || a.testing;
        let (quick, slow) = ((-a.ui.dt * 13.0).exp(), (-a.ui.dt * 9.0).exp());
        let mut moving = age < 0.7 && !calm;
        for i in 0..n {
            let (mut show, mut lit) = (if sky.stars[i].ghost() { 0.85 } else { 1.0 }, 0.0f32);
            let mut there = calm || age > self.rank[i] * 0.55;
            if let Some(t) = self.extras.time {
                there &= self.rank[i] <= t + 1e-4;
            }
            if light {
                let l = self.extras.levels[i];
                show *= 0.13 + 0.87 * l.sqrt();
                lit = lit.max(l * 0.45);
            }
            if let Some(p) = pair {
                let mine = p.0 == Some(i) || p.1 == Some(i);
                show *= if mine { 1.0 } else { 0.24 };
                lit = if mine { 0.9 } else { 0.0 };
            } else if searching {
                show *= if found[i] { 1.0 } else { 0.16 };
                lit = if found[i] { if self.on == i { 1.0 } else { 0.5 } } else { 0.0 };
            } else if !way.is_empty() {
                show *= if way[i] { 1.0 } else { 0.2 };
                lit = if way[i] { 0.8 } else { 0.0 };
            } else if let Some(s) = shine {
                if s == i {
                    lit = 1.0;
                } else if near[i] {
                    lit = lit.max(if wide { 0.0 } else { 0.32 });
                } else if !wide {
                    show *= 0.46;
                }
            } else if let Some(g) = only {
                show *= if sky.stars[i].group == g { 1.0 } else { 0.22 };
            } else if let Some(g) = self.over_ground {
                lit = lit.max((sky.stars[i].group == g) as u8 as f32 * 0.3);
            }
            if self.extras.picked.contains(&i) {
                (show, lit) = (show.max(0.9), 0.85);
            } else if !self.extras.picked.is_empty() {
                show *= 0.72;
            }
            let goal = if there { [show, lit, 1.0, self.fresh.1[i]] } else { [0.0, 0.0, 0.0, self.fresh.1[i]] };
            let now = &mut self.shown[i];
            if calm {
                *now = goal;
                continue;
            }
            for (k, f) in [(0, quick), (1, quick), (2, slow), (3, quick)] {
                let off = now[k] - goal[k];
                if off.abs() < 0.006 {
                    now[k] = goal[k];
                } else {
                    now[k] = goal[k] + off * f;
                    moving = true;
                }
            }
        }
        if moving {
            a.ui.moving = true;
        }
    }
    /// Those that were changed last are the brightest. Part of it counts days, and part of it only which came after which, so a vault that's
    /// a week old has some too.
    fn how_fresh(&self, now: i64) -> Vec<f32> {
        let n = self.sky.stars.len();
        let mut by: Vec<usize> = (0..n).collect();
        by.sort_by_key(|i| self.sky.stars[*i].time);
        let mut out = vec![0.5; n];
        for (k, i) in by.into_iter().enumerate() {
            let days = (now - self.sky.stars[i].time).max(0) as f32 / DAY as f32;
            out[i] = (0.42 + 0.30 * (-days / 40.0).exp() + 0.28 * k as f32 / n.max(1) as f32).within(0.0, 1.0);
        }
        out
    }

    /* ---------- The map ---------- */

    /// Lines and outlines that lie over it, in the measure of the map.
    fn overlay(&mut self, a: &mut App) {
        let sky = self.sky.clone();
        let (laid, p) = (self.laid.clone(), a.px() / self.scale(a));
        let mut over = std::mem::take(&mut self.over);
        over.clear();
        let at = |i: usize| laid.spots[i].at;
        let there = |i: usize| self.shown[i][0].min(1.0) * self.shown[i][2];
        let most = self.area.h * 0.10 / self.scale(a);
        let ink = mix(hex(GROUNDS[self.theme].1), [1.0; 4], 0.80);
        if a.s.sky.lines && self.extras.time.is_none_or(|t| t > 0.0) {
            // The more there are, the fainter each one.
            let k =
                (0.34 / (sky.lines.len() as f32 / 260.0).max(1.0).powf(0.42)).max(0.05) * if self.shine.0.is_some() { 0.45 } else { 1.0 };
            let few = sky.lines.len() < 6000;
            for (i, j) in &sky.lines {
                let t = there(*i).min(there(*j));
                if t < 0.05 {
                    continue;
                }
                let hub = sky.stars[*i].hub || sky.stars[*j].hub;
                let c = with(
                    mix(sky.groups[sky.stars[*i].group].colour, sky.groups[sky.stars[*j].group].colour, 0.5),
                    k * t * if hub { 0.4 } else { 1.0 },
                );
                if few {
                    let b = bent(at(*i), at(*j), most);
                    over.push(Shard::curve(b.0, b.1, b.2, 1.1 * p, c));
                } else {
                    over.push(lay::stroke(at(*i), at(*j), 1.0 * p, c));
                }
            }
        }
        if let (Some(i), since) = self.shine {
            let k = glide(a.ui.since(since, 0.0, 0.34));
            let near = &sky.stars[i].near;
            let many = near.len() > 40;
            let c = sky.groups[sky.stars[i].group].colour;
            for j in near {
                let t = there(*j);
                if t < 0.05 {
                    continue;
                }
                let (f, m, e) = bent(at(i), at(*j), most);
                // The first part of it, as far as it has grown.
                let lerp = |a: (f32, f32), b: (f32, f32)| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
                let (m1, m2) = (lerp(f, m), lerp(m, e));
                let end = lerp(m1, m2);
                let to = mix(c, sky.groups[sky.stars[*j].group].colour, 0.5);
                if many {
                    let each = (0.34 / (near.len() as f32 / 40.0).powf(0.65)).max(0.05);
                    over.push(Shard::curve(f, m1, end, 1.2 * p, with(mix(to, [1.0; 4], 0.25), each * t)));
                } else {
                    over.push(Shard::curve(f, m1, end, 7.0 * p, with(to, 0.16 * t)).as_(1, 0.0));
                    over.push(Shard::curve(f, m1, end, 1.9 * p, with(mix(to, [1.0; 4], 0.45), 0.95 * t)));
                    if k > 0.9 {
                        over.push(Shard::disc(e.0, e.1, 3.4 * p, with(mix(to, [1.0; 4], 0.6), (k - 0.9) * 10.0 * t)));
                    }
                }
            }
        }
        let run = 1.1;
        for w in self.extras.way.windows(2) {
            let (f, m, e) = bent(at(w[0]), at(w[1]), most);
            over.push(Shard::curve(f, m, e, 9.0 * p, accent(0.22)).as_(1, 0.0));
            over.push(Shard::curve(f, m, e, 2.6 * p, white(0.95)).dashed(15.0 * p).more(run));
            a.ui.moving |= !a.less && !a.testing;
        }
        let pair = self.asked.as_ref().filter(|_| self.connect.is_some()).map(|o| match o {
            Open::Named(l) => (self.star(&l.from), self.star(&l.to)),
            Open::Alone(p) => (self.star(p), None),
        });
        if let Some((i, j, since)) = self.linked {
            let k = glide(a.ui.since(since, 0.0, 0.45));
            let (f, e) = (at(i), at(j));
            let q = (f.0 + (e.0 - f.0) * k, f.1 + (e.1 - f.1) * k);
            over.push(lay::stroke(f, q, 8.0 * p, accent(0.3)));
            over.push(lay::stroke(f, q, 2.8 * p, white(1.0)));
            over.push(Shard::light(q.0, q.1, 34.0 * p, white(0.8 * (1.0 - k * 0.5))));
        } else if let Some((Some(i), Some(j))) = pair {
            let (f, m, e) = bent(at(i), at(j), most);
            over.push(Shard::curve(f, m, e, 2.4 * p, white(0.9)).dashed(13.0 * p).more(run));
            a.ui.moving |= !a.less && !a.testing;
        }
        // Lines around those that matter.
        for i in &self.extras.picked {
            laid.spots[*i].shape.outline(2.5 * p, 2.2 * p, accent(there(*i)), &mut over);
        }
        for i in self.hover.iter() {
            laid.spots[*i].shape.outline(1.5 * p, 1.6 * p, with(ink, 0.9), &mut over);
        }
        let keys = a.ui.keys && a.ui.focus == star_key(self.on);
        if (self.chosen || keys || self.find.is_some() && !self.found.is_empty())
            && self.hover != Some(self.on)
            && self.connect.is_none()
            && self.on < laid.spots.len()
            && !self.extras.themes
        {
            let k = there(self.on);
            laid.spots[self.on].shape.outline(3.0 * p, 2.4 * p, accent(k), &mut over);
        }
        // A frame that picks what's in it.
        if let Some(Doing::Frame { from, to }) = &self.doing {
            let (x, y) = (self.point(a, from.0, from.1), self.point(a, to.0, to.1));
            let b = r(x.0.min(y.0), x.1.min(y.1), (x.0 - y.0).abs(), (x.1 - y.1).abs());
            over.push(Shard::rect(b, accent(0.14)));
            over.push(Shard::rect(b, accent(0.95)).frame(1.6 * p));
        }
        self.over = over;
    }
    pub fn draw_map(&mut self, a: &mut App) {
        let (u, cam) = (a.u, self.camera(a));
        self.overlay(a);
        let fresh = smooth(a.ui.since(self.born, 0.0, 0.35));
        if let Some((key, laid, cam, since)) = self.old.clone() {
            let k = a.ui.since(since, 0.0, 0.3);
            if k < 1.0 {
                let all = vec![[1.0, 0.0, 1.0, 0.6]; laid.spots.len().max(1)];
                a.g.save();
                a.g.fade(1.0 - k);
                a.g.map(key, &laid.shards, &all, &[], cam);
                a.g.restore();
            } else {
                self.old = None;
            }
        }
        a.g.save();
        a.g.fade(fresh);
        let laid = self.laid.clone();
        a.g.map(self.map, &laid.shards, &self.shown, &self.over, cam);
        a.g.restore();
        // At the head and at the keys below, names fade away with the rest.
        let b = self.area;
        let eye = Eye {
            mid: cam.mid,
            at: cam.at,
            scale: cam.scale,
            room: r(0.0, b.y - 6.0 * u, a.g.w, b.h + 18.0 * u),
            quick: self.zoom != self.to_zoom,
        };
        a.g.soft_clip(eye.room, [0.0, 22.0 * u, 0.0, 18.0 * u]);
        a.g.save();
        a.g.fade(fresh);
        self.names(a, &eye, a.dpi);
        a.g.restore();
        a.g.unsoft();
        self.name_hovered(a, &eye);
        // For the mouse and the keys.
        let spot = |v: &SkyPage, a: &App, i: usize| {
            let (p, s) = (v.place(a, v.laid.spots[i].at), v.laid.spots[i].size * v.scale(a) / 2.0);
            let s = s.within(10.0 * a.px(), v.area.h * 0.4);
            r(p.0 - s, p.1 - s, s * 2.0, s * 2.0)
        };
        if let Some(i) = self.hover {
            let b = spot(self, a, i);
            a.ui.row = 10;
            a.ui.put(&a.g, id("sky star"), b, Act::Tell(STAR + i as u32)).mouse_only = true;
        }
        if self.connect.is_none() && self.on < self.laid.spots.len() {
            let b = spot(self, a, self.on);
            a.ui.row = 10;
            a.ui.put(&a.g, star_key(self.on), b, Act::Tell(STAR + self.on as u32)).first = true;
        }
    }
    /// Every name that's large enough to read. Each has its own room on the map, so they never meet.
    fn names(&mut self, a: &mut App, eye: &Eye, dpi: f32) {
        let (s, laid, sky) = (eye.scale, self.laid.clone(), self.sky.clone());
        let fade = |px: f32| ((px - 7.6 * dpi) / (1.8 * dpi)).within(0.0, 1.0);
        for (i, spot) in laid.spots.iter().enumerate() {
            let k = fade(spot.tag.size * s) * self.shown[i][0] * self.shown[i][2];
            if k > 0.02 {
                let bright = if self.shown[i][1] > 0.5 { 1.0 } else { 0.94 };
                write(a, eye, &spot.tag, &sky.stars[i].name, k * bright, 0.0);
            }
        }
        for (t, tag) in &laid.signs {
            let k = fade(tag.size * s * 1.3);
            if k > 0.02 {
                write(a, eye, tag, t, k, 0.0);
            }
        }
        // Sections keep a name you can read, however far away you are.
        let small = (a.m(10.5, 13.5) * (1.0 - 0.28 * self.extras.strip)).max(9.5 * dpi);
        // Where two would be on top of each other, the smaller section waits until you're closer.
        let mut order: Vec<usize> =
            (0..laid.grounds.len()).filter(|g| laid.grounds[*g].tag.room.w > 0.0 && sky.groups[*g].stars > 0).collect();
        order.sort_by_key(|g| (self.ground != Some(*g) && self.over_ground != Some(*g), std::cmp::Reverse(sky.groups[*g].stars)));
        let mut taken: Vec<([(f32, f32); 7], f32)> = vec![];
        for g in order {
            let ground = &laid.grounds[g];
            let (line, half) = line_of(a, eye, &ground.tag, &sky.groups[g].name, small);
            let free = !taken.iter().any(|(l, h)| l.iter().any(|p| line.iter().any(|q| (p.0 - q.0).hypot(p.1 - q.1) < (h + half) * 0.9)));
            let seen = a.ui.ease(id(("sky section", g)), free as u8 as f32, 0.2);
            if free {
                taken.push((line, half));
            }
            if seen < 0.02 {
                continue;
            }
            let dim = match (self.ground, self.over_ground) {
                (Some(x), _) if x != g => 0.35,
                (_, Some(x)) if x == g => 1.15,
                _ => 1.0,
            };
            let there = self.extras.time.is_none_or(|t| (0..sky.stars.len()).any(|i| sky.stars[i].group == g && self.rank[i] <= t));
            if there {
                write(a, eye, &ground.tag, &sky.groups[g].name, dim * seen, small);
            }
        }
        a.g.letters_done();
    }
    /// The name of what's under the mouse, when it's too small to read on the map.
    fn name_hovered(&mut self, a: &mut App, eye: &Eye) {
        let on = self.hover.or(Some(self.on).filter(|_| {
            self.connect.is_none()
                && self.extras.time.is_none()
                && !self.extras.themes
                && self.extras.way.is_empty()
                && (self.chosen || a.ui.keys || self.find.is_some() && !self.found.is_empty())
        }));
        let Some(i) = on.filter(|i| *i < self.laid.spots.len()) else { return };
        let spot = self.laid.spots[i];
        let k = a.ui.ease(id("sky named"), (spot.tag.size * eye.scale < 10.5 * a.dpi) as u8 as f32, 0.2) * self.shown[i][0].max(0.6);
        if k < 0.02 {
            return;
        }
        let u = a.u;
        let t = a.g.words(&self.sky.stars[i].name, font(a.m(13.0, 16.5)).weight(650), 420.0 * u);
        let p = eye.put(spot.at);
        let half = match spot.shape {
            Shape::Box(b) => b.h / 2.0,
            Shape::Disc(_, _, d) => d,
            Shape::Arc(_, _, half, _, _) => half,
            _ => spot.size / 2.0,
        } * eye.scale;
        let (w, h) = (t.w + 26.0 * u, t.h + 12.0 * u);
        let mut b = r(p.0 - w / 2.0, p.1 - half.min(self.area.h * 0.2) - h - 12.0 * u, w, h);
        if b.y < self.area.y {
            b.y = p.1 + half.min(self.area.h * 0.2) + 12.0 * u;
        }
        b.x = b.x.within(self.panel.right().max(0.0) + 10.0 * u, (a.g.w - w - 10.0 * u).max(10.0));
        let c = self.sky.groups[self.sky.stars[i].group].colour;
        a.g.save();
        a.g.fade(k);
        a.g.glass(b, h / 2.0, [0.05, 0.055, 0.08, 0.86], 0.18);
        a.g.dot(b.x + 13.0 * u, b.cy(), 3.6 * u, c);
        a.g.say(&t, b.x + 21.0 * u, b.y + 6.0 * u, white(1.0));
        a.g.restore();
    }
    /// The whole map in a picture, without anything around it.
    pub fn draw_whole(&mut self, a: &mut App, b: R, scale: f32, mid: (f32, f32)) {
        a.g.fill(b, hex(GROUNDS[self.theme].0));
        Self::ground_of(a, self.theme, b, 0.0);
        let keep = std::mem::replace(
            &mut self.shown,
            self.sky.stars.iter().zip(&self.fresh.1).map(|(s, f)| [if s.ghost() { 0.85 } else { 1.0 }, 0.0, 1.0, *f]).collect(),
        );
        let laid = self.laid.clone();
        let cam = Cam { mid, at: (b.cx(), b.cy()), scale, time: 0.0, edges: [-10.0, 1.0, b.h + 10.0, 1.0], within: None };
        a.g.map(self.map, &laid.shards, &self.shown, &[], cam);
        let (ground, over) = (self.ground.take(), self.over_ground.take());
        self.names(a, &Eye { mid, at: cam.at, scale, room: b, quick: false }, 0.7);
        (self.ground, self.over_ground) = (ground, over);
        self.shown = keep;
    }

    /* ---------- Around the map ---------- */

    pub fn draw_head(&mut self, a: &mut App, y: f32) {
        let sky = self.sky.clone();
        let (notes, links) = (amount(sky.notes(), "note"), amount(sky.lines.len(), "link"));
        let (title, about) = match &self.show.around {
            Some((p, n)) => (
                stem(p).to_string(),
                match sky.notes().saturating_sub(1) {
                    0 => "Not linked with anything yet".into(),
                    k => format!("{} within {}", amount(k, "note"), amount(*n as usize, "step")),
                },
            ),
            None => {
                let new = self.new_since(a);
                let new = if new > 0 && new < sky.notes() {
                    format!(", {new} new since {}", time_ago(a.s.sky.looked.0, a.now))
                } else {
                    String::new()
                };
                (self.show.section.clone().unwrap_or("Sky of notes".into()), format!("{notes}, {links}{new}"))
            }
        };
        let mut buttons: Vec<(Option<&'static str>, String, Act)> = vec![];
        if self.connect.is_none() {
            if self.show.around.is_some() || self.show.section.is_some() {
                buttons.push((Some("maximize-2"), "Everything".into(), Act::Tell(CLOSE_ALL)));
            }
            if !self.open.is_empty() && self.extras.time.is_none() {
                buttons.push((Some("waypoints"), format!("Connect {}", self.open.len()), Act::Tell(CONNECT)));
            }
            buttons.push((Some("palette"), THEMES[self.theme].1.into(), Act::Tell(THEMES_)));
            buttons.push((Some("lightbulb"), String::new(), Act::Tell(LIGHT)));
            buttons.push((Some("search"), String::new(), Act::Tell(FIND)));
            buttons.push((Some("ellipsis"), String::new(), Act::Tell(MORE)));
        }
        a.page_head(&title, &about, buttons);
        a.ui.fallback = if sky.stars.is_empty() || self.connect.is_some() { id("page back") } else { star_key(self.on) };
        if self.connect.is_some() || a.in_float() {
            return;
        }
        // The parts.
        let u = a.u;
        let (h, size) = (a.m(26.0, 36.0), a.m(12.0, 15.0));
        let mut x = a.edge();
        let count = |p: Option<Part>| {
            let g = &self.all.groups;
            self.all.stars.iter().filter(|s| !s.ghost() && p.is_none_or(|p| g[s.group].part == p)).count()
        };
        a.ui.row = 4;
        for n in 0..5u32 {
            let part = (n > 0).then(|| Part::ALL[n as usize - 1]);
            let many = count(part);
            if n > 0 && many == 0 {
                continue;
            }
            let on = self.show.part == part && self.show.around.is_none() && self.show.section.is_none();
            let name = part.map_or("Everything", Part::name);
            let key = id(("sky part", n));
            let t = font(size).label().weight(if on { 700 } else { 500 });
            let (nw, cw) = (a.g.wide(name, t), a.g.wide(&many.to_string(), font(size * 0.84)));
            let b = r(x, y, nw + cw + 34.0 * u, h);
            a.ui.put(&a.g, key, b, Act::Tell(PART + n)).first = on;
            let hot = a.ui.hot(key) || a.ui.lit(key);
            let k = a.ui.ease(
                key ^ 5,
                if on {
                    1.0
                } else if hot {
                    0.5
                } else {
                    0.0
                },
                0.18,
            );
            a.g.block(b, h / 2.0, white(0.05 + 0.13 * k));
            if a.ui.lit(key) && a.ui.keys {
                a.g.frame(b.grow(2.0 * u), h / 2.0 + 2.0 * u, 2.0 * a.px(), accent(1.0));
            }
            let w = a.g.words(name, t, 400.0 * u);
            a.g.say(&w, b.x + 14.0 * u, b.cy() - w.h / 2.0, white(0.66 + 0.34 * k));
            let c = a.g.words(&many.to_string(), font(size * 0.84), 100.0 * u);
            a.g.say(&c, b.x + 14.0 * u + nw + 6.0 * u, b.cy() - c.h / 2.0 + 0.5 * u, white(0.40 + 0.2 * k));
            x = b.right() + 8.0 * u;
        }
        // What's lit, and how to end that.
        if self.extras.light != Light::None {
            let (_, icon, name) = LIGHTS.into_iter().find(|l| l.0 == self.extras.light).unwrap();
            let n = self.extras.levels.iter().filter(|l| **l > 0.01).count();
            let label = format!("{name}: {n}");
            let bw = a.pill_width(&label, true) * 0.80 + 10.0 * u;
            a.small(id("sky lit by"), r(x + 8.0 * u, y, bw, h), &label, Some(icon), true, Act::Tell(CLOSE));
        }
        // How to come closer, and where you are.
        if self.extras.time.is_none() && !self.extras.themes {
            // Below the map, across from the keys, so they never lie over a note.
            let zb = a.m(26.0, 32.0);
            let low = self.area.bottom() + 15.0 * u;
            for (i, (icon, n)) in [("minus", OUT), ("maximize-2", WHOLE), ("plus", IN)].into_iter().enumerate() {
                let key = id(("sky zoom", i));
                a.ui.row = 40;
                let b = r(a.edge() + (zb + 7.0 * u) * i as f32, low, zb, zb);
                a.small(key, b, "", Some(icon), false, Act::Tell(n));
                if let Some(s) = a.ui.spot_mut(key) {
                    s.mouse_only = true;
                }
            }
        }
    }
    /// The small map in the corner. Only when you're so close that you don't see all of it.
    pub fn draw_mini(&mut self, a: &mut App) {
        let (u, b) = (a.u, self.laid.bounds);
        let close = self.to_zoom - self.limits(a).0 > 0.35;
        let want = a.s.sky.mini
            && close
            && self.born > 0.0
            && self.connect.is_none()
            && self.extras.time.is_none()
            && !self.extras.themes
            && !a.in_float();
        let k = a.ui.ease(id("sky mini in"), want as u8 as f32, 0.25);
        if k < 0.01 || b.w <= 0.0 {
            self.mini = R::default();
            return;
        }
        let most = (a.m(150.0, 230.0), a.m(100.0, 150.0));
        let s = (most.0 / b.w).min(most.1 / b.h);
        let (w, h) = (b.w * s, b.h * s);
        let pad = 9.0 * u;
        let at = r(a.g.w - a.edge() - w - pad * 2.0, self.area.bottom() - h - pad * 2.0, w + pad * 2.0, h + pad * 2.0);
        self.mini = if want { at } else { R::default() };
        a.g.save();
        a.g.fade(k);
        a.g.glass(at, 14.0 * u, [0.05, 0.055, 0.08, 0.80], 0.16);
        let inner = at.grow(-pad);
        let cam = Cam {
            mid: (b.cx(), b.cy()),
            at: (inner.cx(), inner.cy()),
            scale: s,
            time: 0.0,
            edges: [-10.0, 1.0, 1e5, 1.0],
            within: Some(inner),
        };
        let laid = self.laid.clone();
        a.g.map(self.map, &laid.shards, &self.shown, &[], cam);
        // The part you see.
        let (p, q) = (self.point(a, 0.0, self.area.y), self.point(a, a.g.w, self.area.bottom()));
        let put = |p: (f32, f32)| (inner.cx() + (p.0 - b.cx()) * s, inner.cy() + (p.1 - b.cy()) * s);
        let (p, q) = (put(p), put(q));
        let (x0, y0) = (p.0.within(inner.x, inner.right()), p.1.within(inner.y, inner.bottom()));
        let (x1, y1) = (q.0.within(inner.x, inner.right()), q.1.within(inner.y, inner.bottom()));
        let see = r(x0, y0, (x1 - x0).max(4.0 * u), (y1 - y0).max(4.0 * u));
        a.g.block(see, 3.0 * u, white(0.10));
        a.g.frame(see, 3.0 * u, 1.5 * a.px(), white(0.9));
        a.g.restore();
    }
    pub fn mini_to(&mut self, a: &mut App, x: f32, y: f32) {
        let (b, pad) = (self.laid.bounds, 9.0 * a.u);
        let inner = self.mini.grow(-pad);
        if inner.w <= 0.0 {
            return;
        }
        let k = ((x - inner.x) / inner.w, (y - inner.y) / inner.h);
        let zoom = self.to_zoom;
        self.fly((b.x + b.w * k.0, b.y + b.h * k.1), zoom);
        self.slow = false;
        a.ui.moving = true;
    }
    /// The line of time, with how much was written when.
    pub fn draw_time(&mut self, a: &mut App) {
        let k = a.ui.ease(id("sky time in"), self.extras.time.is_some() as u8 as f32, 0.25);
        if k < 0.01 {
            self.bar = R::default();
            return;
        }
        let Some(t) = self.extras.time else { return };
        let (u, w) = (a.u, (a.g.w - a.edge() * 2.0).min(a.m(560.0, 980.0)));
        let h = a.m(84.0, 112.0);
        let b = r((a.g.w - w) / 2.0, self.area.bottom() - h - 2.0 * u + (1.0 - k) * 24.0 * u, w, h);
        a.g.save();
        a.g.fade(k);
        a.g.shadow(b, 30.0 * u, 0.4);
        a.g.glass(b, 18.0 * u, [0.05, 0.055, 0.08, 0.84], 0.18);
        let pb = a.m(38.0, 50.0);
        a.ui.row = 30;
        a.small(
            id("sky play"),
            r(b.x + 18.0 * u, b.cy() - pb / 2.0, pb, pb),
            "",
            Some(if self.extras.playing { "pause" } else { "play" }),
            true,
            Act::Tell(PLAY),
        );
        let line = r(b.x + pb + 44.0 * u, b.y + a.m(48.0, 64.0), w - pb - 74.0 * u, 4.0 * u);
        self.bar = line;
        let n = self.rank.len();
        let here = (0..n).filter(|i| self.rank[*i] <= t + 1e-4 && !self.sky.stars[*i].ghost()).count();
        let day = self.day_at(t);
        let (big, small) = (font(a.m(15.0, 20.0)).weight(700), font(a.m(12.0, 15.0)));
        let d = a.g.words(&if day > 0 { day_of(day) } else { String::new() }, big, line.w * 0.6);
        a.g.say(&d, line.x, b.y + 14.0 * u, white(1.0));
        let c = format!("{here} of {}", amount(self.sky.notes(), "note"));
        let cw = a.g.wide(&c, small);
        a.g.text(&c, line.right() - cw, b.y + 17.0 * u, small, cw + 4.0, QUIET);
        a.g.block(line, 2.0 * u, white(0.18));
        a.g.block(r(line.x, line.y, line.w * t, line.h), 2.0 * u, accent(1.0));
        // A mark where another day, month or year begins, as far as there's room.
        let mut by: Vec<usize> = (0..n).collect();
        by.sort_by(|a, b| self.rank[*a].total_cmp(&self.rank[*b]));
        let days = by.first().zip(by.last()).map_or(0, |(f, l)| (self.made[*l] - self.made[*f]) / DAY);
        let of = |t: i64| {
            let (y, m, d) = civil(t);
            let (ym, md) = (y * 12 + m as i64, y * 372 + m as i64 * 31 + d as i64);
            if days > 900 {
                (y, y.to_string())
            } else if days > 50 {
                (ym, MONTHS[m as usize - 1].chars().take(3).collect())
            } else {
                (md, format!("{d} {}", &MONTHS[m as usize - 1][..3]))
            }
        };
        let (mut last, mut free) = (i64::MIN, line.x - 1.0);
        for (k, i) in by.iter().enumerate().filter(|x| self.made[*x.1] > 0) {
            let (now, name) = of(self.made[*i]);
            if now == last {
                continue;
            }
            last = now;
            let x = line.x + line.w * k as f32 / n as f32;
            let nw = a.g.wide(&name, font(a.m(10.5, 12.5)));
            if x < free || x + nw > line.right() + 6.0 * u {
                continue;
            }
            a.g.fill(r(x, line.bottom() + 3.0 * u, 1.0 * a.px(), 6.0 * u), white(0.35));
            a.g.text(&name, x + 4.0 * u, line.bottom() + 4.0 * u, font(a.m(10.5, 12.5)), nw + 4.0, white(0.6));
            free = x + nw + 16.0 * u;
        }
        a.g.dot(line.x + line.w * t, line.cy(), 8.0 * u, white(1.0));
        a.g.restore();
    }
    /// What to do with the notes you picked, and the way from one to another.
    pub fn draw_picked(&mut self, a: &mut App) {
        let (u, h) = (a.u, a.m(34.0, 44.0));
        let mut l: Vec<(u64, String, Option<&'static str>, bool, u32)> = vec![];
        let mut head = String::new();
        if !self.extras.way.is_empty() {
            let n = self.extras.way.len() - 1;
            head = amount(n, "step");
            let list = self.extras.way.clone();
            let most = if a.g.w > 1100.0 * a.dpi { 7 } else { 4 };
            for (k, i) in list.iter().enumerate() {
                if list.len() > most && k + 2 > most && k + 1 < list.len() {
                    continue;
                }
                l.push((id(("sky way", k)), self.sky.stars[*i].name.clone(), (k > 0).then_some("arrow-right"), false, STAR + *i as u32));
            }
            l.push((id("sky way end"), String::new(), Some("x"), false, CLOSE));
        } else if !self.extras.picked.is_empty() {
            head = format!("{} picked", self.extras.picked.len());
            for (k, (icon, name)) in
                [("link-2", "Link with…"), ("tag", "Tag…"), ("list", "List in a note…"), ("copy", "Copy links"), ("x", "")]
                    .into_iter()
                    .enumerate()
            {
                l.push((id(("sky picked", k)), name.into(), Some(icon), k == 0, PICKED + k as u32));
            }
        } else if let Some(t) = &self.extras.touring {
            head = format!("Stop {} of {}", t.at + 1, t.stops.len());
            l.push((id("sky tour end"), "End the tour".into(), Some("x"), false, CLOSE));
        }
        if l.is_empty() {
            return;
        }
        let size = font(a.m(13.0, 16.5)).weight(650);
        let hw = a.g.wide(&head, size);
        let wide: Vec<f32> =
            l.iter()
                .map(|b| {
                    if b.1.is_empty() {
                        h
                    } else {
                        (a.g.wide(&b.1, font(15.5 * a.px()).label().weight(600)) + 52.0 * a.px()).min(300.0 * u)
                    }
                })
                .collect();
        let w = hw + 40.0 * u + wide.iter().sum::<f32>() + 8.0 * u * l.len() as f32 + 12.0 * u;
        let left = if self.panel.w > 0.0 { self.panel.right() + 12.0 * u } else { 0.0 };
        let b = r((left + (a.g.w - left - w) / 2.0).max(left + 4.0 * u), self.area.bottom() - h - 24.0 * u, w, h + 20.0 * u);
        a.g.shadow(b, 30.0 * u, 0.4);
        a.g.glass(b, b.h / 2.0, [0.05, 0.055, 0.08, 0.86], 0.2);
        let t = a.g.words(&head, size, 400.0 * u);
        a.g.say(&t, b.x + 24.0 * u, b.cy() - t.h / 2.0, white(0.95));
        let mut x = b.x + hw + 44.0 * u;
        a.ui.row = 25;
        for ((key, label, icon, main, n), bw) in l.into_iter().zip(wide) {
            a.small(key, r(x, b.cy() - h / 2.0, bw, h), &label, icon, main, Act::Tell(n));
            x += bw + 8.0 * u;
        }
    }

    /* ---------- The themes ---------- */

    /// A small map in every theme, made on a thread.
    fn make_small(&mut self, a: &mut App) {
        if self.extras.small_for == self.map || self.plan.notes.is_empty() {
            return;
        }
        self.extras.small_for = self.map;
        self.extras.small = (0..THEMES.len()).map(|_| None).collect();
        let mut plan: Plan = (*self.plan).clone();
        // So many that you can see what it's like.
        if plan.notes.len() > 400 {
            plan.notes.sort_by_key(|n| n.order);
            plan.notes.truncate(400);
            plan.links.clear();
        }
        plan.wide = 1.5;
        let (tx, rx) = channel();
        let wake = a.wake.clone();
        let work = move || {
            for n in 0..THEMES.len() {
                if tx.send((n, lay::lay(&plan, n))).is_err() {
                    return;
                }
                wake();
            }
        };
        if a.testing {
            work();
        } else {
            std::thread::spawn(work);
        }
        self.extras.small_door = Some(rx);
    }
    pub fn draw_themes(&mut self, a: &mut App) {
        let k = self.extras.strip;
        if k < 0.01 {
            return;
        }
        self.make_small(a);
        while let Some((n, l)) = self.extras.small_door.as_ref().and_then(|d| d.try_recv().ok()) {
            self.extras.small[n] = Some((id(("sky small", self.map, n)), Rc::new(l)));
            a.ui.moving = true;
        }
        let (u, edge) = (a.u, a.edge());
        let gap = 12.0 * u;
        let w = (a.g.w - edge * 2.0 - gap * 9.0) / 10.0;
        let (h, lh) = (a.m(74.0, 104.0), a.m(20.0, 28.0));
        let y = self.area.bottom() - h - lh + (1.0 - k) * (h + lh + 80.0 * u);
        a.g.save();
        a.g.fade(k);
        let low = r(0.0, y - a.m(52.0, 70.0), a.g.w, a.g.h - y + a.m(52.0, 70.0));
        a.g.blend(low, 0.0, (0.0, low.y), (0.0, low.y + 90.0 * u), &[(0.0, [0.0, 0.0, 0.0, 0.0]), (1.0, [0.0, 0.0, 0.0, 0.62])]);
        let what = a.g.words(THEMES[self.theme].2, font(a.m(13.0, 17.0)).weight(500), a.g.w - edge * 2.0);
        a.g.say(&what, edge, y - what.h - 14.0 * u, white(0.92));
        a.ui.row = 50;
        let off = a.ui.off;
        a.ui.off = off || !self.extras.themes;
        for n in 0..THEMES.len() {
            let b = r(edge + (w + gap) * n as f32, y, w, h);
            let key = id(("sky theme", n));
            a.ui.put(&a.g, key, b, Act::Tell(THEME + n as u32)).first = n == self.theme;
            let on = self.theme == n;
            let up = a.ui.ease(
                key ^ 3,
                if on {
                    1.0
                } else if a.ui.hot(key) {
                    0.5
                } else {
                    0.0
                },
                0.2,
            );
            let b = r(b.x, b.y - 6.0 * u * up, b.w, b.h);
            Self::ground_of(a, n, b, 10.0 * u);
            if let Some(Some((m, laid))) = self.extras.small.get(n) {
                let (all, m, laid) = (laid.bounds, *m, laid.clone());
                // A part of it that fills the card.
                let s = (b.w / all.w).max(b.h / all.h) * 1.25;
                let inner = b.grow(-1.5 * u);
                let mid = if n == 0 { (all.cx(), all.cy()) } else { (all.x + all.w * 0.5, all.y + all.h * 0.46) };
                let cam =
                    Cam { mid, at: (inner.cx(), inner.cy()), scale: s, time: 0.0, edges: [-10.0, 1.0, 1e5, 1.0], within: Some(inner) };
                let shown: Vec<Shown> = vec![[1.0, 0.0, 1.0, 0.8]; laid.spots.len().max(1)];
                a.g.map(m, &laid.shards, &shown, &[], cam);
            }
            a.g.frame(b, 10.0 * u, if on { 2.6 } else { 1.0 } * a.px(), if on { accent(1.0) } else { white(0.16 + 0.3 * up) });
            let t = font(a.m(10.5, 13.5)).weight(if on { 700 } else { 500 }).centre().lines(1);
            a.g.text(THEMES[n].1, b.x - gap / 2.0, b.bottom() + 5.0 * u, t, b.w + gap, white(0.62 + 0.38 * up));
        }
        a.ui.off = off;
        a.g.restore();
    }

    /* ---------- What you're on ---------- */

    /// What the note is that you chose, the section, or the note's own words.
    pub fn draw_panel(&mut self, a: &mut App) {
        let note = self.chosen && self.on < self.sky.stars.len();
        let ground = self.ground.filter(|g| !note && self.sky.groups.get(*g).is_some());
        let show = (note || ground.is_some())
            && self.connect.is_none()
            && self.find.is_none()
            && !self.extras.themes
            && self.extras.time.is_none();
        let k = a.ui.ease(id("sky panel"), show as u8 as f32, 0.28);
        if k < 0.005 {
            self.panel = R::default();
            return;
        }
        if show {
            self.last_panel = ground;
        }
        a.g.save();
        a.g.fade(k);
        let off = a.ui.off;
        a.ui.off = off || !show;
        a.ui.row = 30;
        let b = if self.extras.reading.is_some() && note {
            self.read_panel(a, k)
        } else if let Some(g) = self.last_panel.filter(|g| *g < self.sky.groups.len()) {
            self.section_panel(a, g, k)
        } else if self.on < self.sky.stars.len() {
            self.note_panel(a, k)
        } else {
            R::default()
        };
        a.ui.off = off;
        a.g.restore();
        self.panel = if show { b } else { R::default() };
    }
    fn panel_button(a: &mut App, key: &'static str, b: R, label: &str, icon: &'static str, main: bool, n: u32) {
        a.small(id(key), b, label, Some(icon), main, Act::Tell(n));
        if let Some(s) = a.ui.spot_mut(id(key)) {
            s.mouse_only = true;
        }
    }
    fn note_panel(&mut self, a: &mut App, k: f32) -> R {
        let (u, on) = (a.u, self.on);
        let sky = self.sky.clone();
        let star = &sky.stars[on];
        let pw = a.m(250.0, 340.0).min(a.g.w * 0.4);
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
        let more = if star.ghost() {
            String::new()
        } else {
            let mut t = format!("{}   ·   changed {}", amount(star.words, "word"), time_ago(star.time, a.now));
            if star.todos > 0 {
                t += &format!("   ·   {} open", amount(star.todos, "to-do"));
            }
            t
        };
        let tf = font(a.m(18.0, 24.0)).weight(700).apart(-0.01).lines(2);
        let small = font(a.m(11.0, 13.0)).lines(2);
        let (tw, aw) = (a.g.words(&title, tf, inner), a.g.words(&about, font(a.m(12.5, 15.5)).lines(5), inner));
        let (kw, mw) = (a.g.words(&kind, small, inner), a.g.words(&more, small, inner));
        let art_h = if star.ghost() || a.g.h < 620.0 * a.dpi { 0.0 } else { pw * 0.5 };
        let bh = a.m(30.0, 38.0);
        let full = art_h
            + pad * 0.9
            + tw.h
            + 4.0 * u
            + kw.h
            + if more.is_empty() { 0.0 } else { 3.0 * u + mw.h }
            + if about.is_empty() { 0.0 } else { 10.0 * u + aw.h }
            + 16.0 * u
            + if star.ghost() { bh } else { bh * 2.0 + 8.0 * u }
            + pad;
        let b = r(a.edge() - (1.0 - k) * 40.0 * u, self.area.bottom() - 2.0 * u - full, pw, full);
        a.g.glass(b, 20.0 * u, [0.05, 0.055, 0.08, 0.80], 0.16);
        if art_h > 0.0 {
            let (src, at) = self.picture(a, on);
            a.g.clip(r(b.x, b.y, pw, art_h));
            a.art(&src, Size::Card, r(b.x, b.y, pw, art_h + 24.0 * u), 20.0 * u, at);
            a.g.unclip();
        }
        let mut y = b.y + art_h + pad * 0.9;
        a.g.say(&tw, b.x + pad, y, white(1.0));
        y += tw.h + 4.0 * u;
        let c = sky.groups[star.group].colour;
        a.g.say(&kw, b.x + pad, y, mix(c, white(1.0), 0.35));
        y += kw.h;
        if !more.is_empty() {
            y += 3.0 * u;
            a.g.say(&mw, b.x + pad, y, white(0.6));
            y += mw.h;
        }
        if !about.is_empty() {
            y += 10.0 * u;
            a.g.say(&aw, b.x + pad, y, white(0.84));
            y += aw.h;
        }
        y += 16.0 * u;
        let half = (inner - 8.0 * u) / 2.0;
        let (x, x2) = (b.x + pad, b.x + pad + half + 8.0 * u);
        if star.ghost() {
            Self::panel_button(a, "sky open", r(x, y, inner, bh), "Make a note for it…", "circle-plus", true, OPEN);
        } else {
            Self::panel_button(a, "sky open", r(x, y, half, bh), "Open", "file-text", true, OPEN);
            Self::panel_button(a, "sky read", r(x2, y, half, bh), "Read here", "book-open", false, READ);
            y += bh + 8.0 * u;
            let steps = self.show.around.as_ref().filter(|w| w.0 == star.path).map_or(0, |w| w.1);
            let (label, icon) =
                [("Around it", "waypoints"), ("2 steps", "waypoints"), ("3 steps", "waypoints"), ("Everything", "maximize-2")]
                    [steps.min(3) as usize];
            Self::panel_button(a, "sky around", r(x, y, half, bh), label, icon, false, WEB);
            Self::panel_button(a, "sky link", r(x2, y, half, bh), "Link…", "link-2", false, LINK);
        }
        b
    }
    fn section_panel(&mut self, a: &mut App, g: usize, k: f32) -> R {
        let u = a.u;
        let sky = self.sky.clone();
        let group = &sky.groups[g];
        let l: Vec<&Star> = sky.stars.iter().filter(|s| s.group == g && !s.ghost()).collect();
        let (pw, pad) = (a.m(250.0, 340.0).min(a.g.w * 0.4), 18.0 * u);
        let inner = pw - pad * 2.0;
        let words: usize = l.iter().map(|s| s.words).sum();
        let todos: usize = l.iter().map(|s| s.todos).sum();
        let name = |s: Option<&&Star>| s.map_or("–".to_string(), |s| s.name.clone());
        let real = || l.iter().filter(|s| !s.hub);
        let mut facts = vec![
            ("Words".to_string(), group_digits(words)),
            ("Most linked".into(), name(real().max_by_key(|s| s.near.len()))),
            ("Longest".into(), name(real().max_by_key(|s| s.words))),
            ("Changed last".into(), name(real().max_by_key(|s| s.time))),
        ];
        let missing = sky.stars.iter().filter(|s| s.group == g && s.ghost()).count();
        if missing > 0 {
            facts.push(("No note yet".into(), amount(missing, "name")));
        }
        if todos > 0 {
            facts.push(("Open to-dos".into(), todos.to_string()));
        }
        let t = a.g.words(&group.name, font(a.m(20.0, 28.0)).weight(700).apart(-0.01).lines(2), inner);
        let n = a.g.words(&amount(l.len(), "note"), font(a.m(12.5, 15.5)), inner);
        let (rh, bh) = (a.m(22.0, 29.0), a.m(30.0, 38.0));
        let full = pad + t.h + 2.0 * u + n.h + 14.0 * u + rh * facts.len() as f32 + 14.0 * u + bh + pad;
        let b = r(a.edge() - (1.0 - k) * 40.0 * u, self.area.bottom() - 2.0 * u - full, pw, full);
        a.g.glass(b, 20.0 * u, [0.05, 0.055, 0.08, 0.80], 0.16);
        a.g.block(r(b.x + pad, b.y + pad * 0.55, 34.0 * u, 3.5 * u), 1.75 * u, group.colour);
        let mut y = b.y + pad;
        a.g.say(&t, b.x + pad, y, white(1.0));
        y += t.h + 2.0 * u;
        a.g.say(&n, b.x + pad, y, mix(group.colour, white(1.0), 0.35));
        y += n.h + 14.0 * u;
        let f = font(a.m(11.5, 14.5));
        for (what, v) in &facts {
            let ww = a.g.words(what, f, inner * 0.42);
            let vw = a.g.words(v, f.weight(600).lines(1), inner * 0.58);
            a.g.fill(r(b.x + pad, y, inner, 1.0), white(0.08));
            a.g.say(&ww, b.x + pad, y + (rh - ww.h) / 2.0, white(0.6));
            a.g.say(&vw, b.x + pad + inner * 0.42, y + (rh - vw.h) / 2.0, white(0.95));
            y += rh;
        }
        y += 14.0 * u;
        let half = (inner - 8.0 * u) / 2.0;
        let whole = self.show.section.is_some();
        Self::panel_button(
            a,
            "sky only",
            r(b.x + pad, y, half, bh),
            if whole { "Everything" } else { "Only these" },
            if whole { "maximize-2" } else { "eye" },
            true,
            if whole { CLOSE_ALL } else { ONLY },
        );
        Self::panel_button(a, "sky add", r(b.x + pad + half + 8.0 * u, y, half, bh), "New one…", "plus", false, ADD);
        b
    }
    fn read_panel(&mut self, a: &mut App, k: f32) -> R {
        let (u, pw) = (a.u, a.m(330.0, 560.0).min(a.g.w * 0.46));
        let b = r(a.edge() - (1.0 - k) * 40.0 * u, self.area.y + 6.0 * u, pw, self.area.h - 8.0 * u);
        a.g.glass(b, 20.0 * u, [0.05, 0.055, 0.08, 0.90], 0.16);
        let pad = 26.0 * u;
        let bh = a.m(30.0, 38.0);
        let name = self.sky.stars[self.on].name.clone();
        let t = a.g.words(&name, font(a.m(19.0, 26.0)).weight(700).apart(-0.01).lines(2), pw - pad * 2.0 - bh * 2.0 - 12.0 * u);
        a.g.say(&t, b.x + pad, b.y + pad * 0.8, white(1.0));
        let (x, by) = (b.right() - pad * 0.7 - bh, b.y + pad * 0.7);
        Self::panel_button(a, "sky read end", r(x, by, bh, bh), "", "x", false, READ);
        Self::panel_button(a, "sky open", r(x - bh - 8.0 * u, by, bh, bh), "", "external-link", false, OPEN);
        let top = b.y + pad * 0.8 + t.h + 12.0 * u;
        let room = r(b.x, top, pw, b.bottom() - top - 8.0 * u);
        let Some(mut rd) = self.extras.reading.take() else { return b };
        rd.to = rd.to.min((rd.tall - room.h + 20.0 * u).max(0.0));
        rd.glide.step(&mut rd.scroll, rd.to, 0.25, &mut a.ui);
        a.g.soft_clip(room, [0.0, 16.0 * u, 0.0, 26.0 * u]);
        let size = a.m(13.5, 17.0);
        let mut y = room.y + 8.0 * u - rd.scroll;
        let from = y;
        for (kind, deep, t) in &rd.list {
            let x = b.x + pad + *deep as f32 * 20.0 * u;
            let w = b.right() - pad - x;
            let (f, before, ink) = match kind {
                0..=3 => (font(size * [1.5, 1.5, 1.25, 1.1][*kind as usize]).weight(700), 16.0, white(1.0)),
                12 => (font(size * 0.9), 10.0, white(0.72)),
                11 => (font(size).height(1.5), 4.0, white(0.90)),
                _ => (font(size).height(1.55), 10.0, white(0.90)),
            };
            let v = a.g.rich(&t.text, &t.marks, f.lines(400), w);
            y += before * u;
            if y + v.h > room.y - 40.0 && y < room.bottom() + 40.0 {
                a.g.say(&v, x, y, ink);
            }
            y += v.h;
        }
        if rd.list.is_empty() {
            a.g.text("There's nothing written in it yet.", b.x + pad, y + 10.0 * u, font(size), pw - pad * 2.0, QUIET);
        }
        a.g.unsoft();
        rd.tall = y - from + 30.0 * u;
        if rd.tall > room.h {
            let h = (room.h * room.h / rd.tall).max(30.0 * u);
            let at = room.y + (room.h - h) * rd.scroll / (rd.tall - room.h).max(1.0);
            a.g.block(r(b.right() - 9.0 * u, at, 3.0 * u, h), 1.5 * u, white(0.3));
        }
        self.extras.reading = Some(rd);
        b
    }
    pub fn draw_find(&mut self, a: &mut App) {
        let k = a.ui.ease(id("sky find in"), self.find.is_some() as u8 as f32, 0.2);
        let Some(f) = &mut self.find else { return };
        let (u, size) = (a.u, a.m(15.0, 20.0));
        let (w, h) = (a.m(330.0, 520.0).min(a.g.w - a.edge() * 2.0), a.m(42.0, 54.0));
        let b = r((a.g.w - w) / 2.0, self.area.y + 6.0 * u - (1.0 - k) * 14.0 * u, w, h);
        a.g.save();
        a.g.fade(k);
        a.g.shadow(b, 30.0 * u, 0.4);
        a.g.glass(b, h / 2.0, [0.07, 0.075, 0.11, 0.90], 0.25);
        a.g.icon("search", b.x + 18.0 * u, b.cy() - size * 0.55, size * 1.1, 2.0, white(0.8));
        a.ui.row = 5;
        a.ui.put(&a.g, id("sky find"), b, Act::Tell(FIELD)).first = true;
        let (all, named) = (self.found.len(), self.in_names);
        let n = match () {
            _ if f.text.trim().is_empty() => String::new(),
            _ if all == 0 => "None".into(),
            _ if named == all || named == 0 => all.to_string(),
            _ => format!("{named} + {} in the text", all - named),
        };
        let nw = a.g.wide(&n, font(size * 0.74));
        a.g.text(&n, b.right() - 20.0 * u - nw, b.cy() - size * 0.52, font(size * 0.74), nw + 4.0, QUIET);
        self.field_at = r(b.x + 18.0 * u + size * 1.1 + 12.0 * u, b.cy() - size * 0.725, w - 66.0 * u - size * 1.1 - nw, size * 1.45);
        a.draw_field(f, self.field_at, size, true);
        a.g.restore();
    }
    /// The question whether two notes belong together.
    pub fn draw_question(&mut self, a: &mut App) {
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
        a.g.glass(b, 22.0 * u, [0.05, 0.055, 0.09, 0.90], 0.2);
        a.g.say(&tw, b.x + pad, b.y + pad, white(1.0));
        a.g.say(&lw, b.x + pad, b.y + pad + tw.h + 8.0 * u, white(0.82));
        let y = b.bottom() - pad * 0.9 - bh;
        let mut x = b.x + pad;
        a.ui.row = 20;
        let is_named = matches!(asked, Open::Named(_));
        let yes = if done {
            ("Linked", "check")
        } else if is_named {
            ("Link them", "link-2")
        } else {
            ("Choose…", "waypoints")
        };
        let mut l = vec![(id("sky yes"), yes.0.to_string(), yes.1, true, YES), (id("sky no"), "Leave it".into(), "x", false, NO)];
        if named > 1 && is_named {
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
/// "12 345"
fn group_digits(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push('\u{202F}');
        }
        out.push(c);
    }
    out
}
/// Writes a name where the map has room for it. `least`: how large it is at least, in points of the screen.
fn write(a: &mut App, eye: &Eye, tag: &Tag, text: &str, k: f32, least: f32) {
    let b = tag.room;
    let px = tag.size * eye.scale;
    let (c, half) = (eye.put((b.cx(), b.cy())), (b.w.max(b.h) * eye.scale / 2.0).max(least * 8.0));
    let round = tag.bow.map_or(half, |_| half * 1.6);
    if c.0 + round < eye.room.x || c.0 - round > eye.room.right() || c.1 + round < eye.room.y || c.1 - round > eye.room.bottom() {
        return;
    }
    // In steps of a quarter point: every other size is a letter that has to be made from scratch.
    // (Not for letters from a sheet: those can have any size.)
    let px = if eye.quick && tag.bow.is_some() { px.max(least) } else { (px.max(least) * 4.0).round() / 4.0 };
    let (q, ink) = (px / BASE, with(tag.ink, (tag.ink[3] * k).min(1.0)));
    let t = font(BASE).weight(tag.heavy).lines(tag.lines);
    if let Some((m, far, mid, low)) = tag.bow {
        let (x, y) = eye.put(m);
        // Around the middle on the same circle, however large the letters are.
        let far = far * eye.scale / q;
        let b = r(x - far * q - 40.0, y - far * q - 40.0, far * q * 2.0 + 80.0, far * q * 2.0 + 80.0);
        if !b.meets(&eye.room) {
            return;
        }
        // A note's name is as long as its trail at most.
        let most = if least > 0.0 { f32::MAX } else { b_wide(tag) };
        let Some(text) = no_wider(a, text, t, most) else { return };
        a.g.save();
        a.g.lens(x, y, q);
        a.g.say_round(&text, t, (0.0, 0.0), far, mid, low, -1.1, ink, eye.quick);
        a.g.restore();
        return;
    }
    let grown = px / (tag.size * eye.scale).max(0.01);
    let (mut px, mut q) = (px, q);
    if grown > 1.02 && tag.align == Align::Left {
        // It may be larger than the map has it, but not wider than its room.
        let most = b.w * eye.scale / (a.g.wide(text, t.lines(1)) / BASE);
        px = (px.min(most.max(tag.size * eye.scale)) * 4.0).floor() / 4.0;
        q = px / BASE;
        if px < 5.5 * a.dpi {
            return;
        }
    }
    let wide = (b.w / tag.size * BASE).max(if grown > 1.02 { 4000.0 / BASE } else { 0.0 }).max(8.0);
    let v = a.g.words(text, if tag.align == Align::Centre { t.centre() } else { t }, wide);
    a.g.save();
    let (w, h) = (wide * q, v.h * q);
    let x = if tag.align == Align::Centre { c.0 - w / 2.0 } else { eye.put((b.x, 0.0)).0 };
    if tag.turn != 0.0 {
        a.g.spin(c.0, c.1, tag.turn);
    }
    // On more than one line it begins at the top of its room.
    let y = if tag.align == Align::Left && tag.lines > 1 { eye.put((0.0, b.y)).1 } else { c.1 - h / 2.0 };
    if tag.plate {
        let (pw, ph) = (v.w * q + 10.0 * q, h - 2.0 * q);
        a.g.fill(r(c.0 - pw / 2.0, y + q, pw, ph), [0.008, 0.010, 0.018, 0.66 * k.min(1.0)]);
    }
    a.g.lens(x, y, q);
    a.g.say(&v, 0.0, 0.0, ink);
    a.g.restore();
}
/// Seven points along a name on the screen, and half its height.
fn line_of(a: &App, eye: &Eye, tag: &Tag, text: &str, least: f32) -> ([(f32, f32); 7], f32) {
    let px = (tag.size * eye.scale).max(least);
    let wide = a.g.wide(text, font(BASE).weight(tag.heavy)) / BASE * px;
    let b = tag.room;
    let at = |i: usize| i as f32 / 6.0 - 0.5;
    let points = if let Some((m, far, mid, _)) = tag.bow {
        let (x, y) = eye.put(m);
        let far = far * eye.scale;
        std::array::from_fn(|i| {
            let turn = mid + at(i) * wide / far.max(1.0);
            (x + turn.cos() * far, y + turn.sin() * far)
        })
    } else {
        let c = eye.put((b.cx(), b.cy()));
        let wide = if tag.align == Align::Left { wide.min(b.w * eye.scale) } else { wide };
        let (sin, cos) = tag.turn.to_radians().sin_cos();
        let from = if tag.align == Align::Centre { 0.0 } else { (wide - b.w * eye.scale) / 2.0 };
        std::array::from_fn(|i| {
            let d = from + at(i) * wide;
            (c.0 + cos * d, c.1 + sin * d)
        })
    };
    (points, px * 0.6)
}
/// How wide the room of a name is, in the measure it's laid out in.
fn b_wide(tag: &Tag) -> f32 {
    tag.room.w / tag.size * BASE
}
/// The text, or as much of it as fits with dots after it. Nothing if that's hardly anything.
fn no_wider<'a>(a: &App, text: &'a str, t: Type, most: f32) -> Option<std::borrow::Cow<'a, str>> {
    if most == f32::MAX {
        return Some(text.into());
    }
    let (w, n) = (a.g.wide(text, t), text.chars().count());
    // Around a circle each letter takes a little more.
    let w = w + n as f32 * 0.4;
    if w <= most {
        return Some(text.into());
    }
    let fits = (n as f32 * most / w - 1.5) as usize;
    (fits >= 3).then(|| (text.chars().take(fits).collect::<String>().trim_end().to_string() + "…").into())
}
