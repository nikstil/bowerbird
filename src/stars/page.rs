//! The page with the map: what's on it, where you are, and what the keys and the mouse do.
use super::lay::{Laid, Note, Plan, Section, Shape, THEMES};
use super::{extras::*, loose::*, *};
use crate::base::Within;
use crate::gfx::shards::{Cam, Shard, Shown};
use crate::typing::{Done, Writes};
use std::sync::mpsc::{Receiver, channel};

pub const FIND: u32 = 1;
pub const CONNECT: u32 = 2;
pub const WHOLE: u32 = 3;
pub const OUT: u32 = 4;
pub const IN: u32 = 5;
pub const OPEN: u32 = 6;
pub const WEB: u32 = 7;
pub const LINK: u32 = 8;
pub const YES: u32 = 10;
pub const NO: u32 = 11;
pub const ALL: u32 = 12;
pub const FIELD: u32 = 13;
pub const THEMES_: u32 = 14;
pub const LIGHT: u32 = 15;
pub const MORE: u32 = 16;
pub const READ: u32 = 17;
pub const MINI: u32 = 18;
pub const PLAY: u32 = 19;
pub const CLOSE: u32 = 20;
pub const ADD: u32 = 21;
pub const ONLY: u32 = 22;
pub const CLOSE_ALL: u32 = 23;
pub const PICKED: u32 = 30; // and the next few: what to do with those you picked
pub const PART: u32 = 40; // and the next four
pub const THEME: u32 = 50; // and the next nine
pub const GROUND: u32 = 100;
pub const STAR: u32 = 1000;

pub fn star_key(i: usize) -> u64 {
    id(("star", i))
}
/// Something that could be connected.
#[derive(Clone)]
pub enum Open {
    /// One note names another one without a link.
    Named(Loose),
    /// A note without any link.
    Alone(String),
}
pub enum Doing {
    Pull {
        from: (f32, f32),
        mid: (f32, f32),
        star: Option<usize>,
        moved: bool,
        last: (f64, f32, f32),
        speed: (f32, f32),
    },
    /// A frame that picks what's in it.
    Frame {
        from: (f32, f32),
        to: (f32, f32),
    },
    /// The small map in the corner, or the line of time.
    Mini,
    Time,
}
/// What of it is shown.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Show {
    pub part: Option<Part>,
    /// Only one section, by its name.
    pub section: Option<String>,
    /// Only what's around a note, and how many steps.
    pub around: Option<(String, u8)>,
}
/// Why a new map is coming, which decides where the camera goes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    First,
    Other,
    Theme,
    Edit,
}
pub struct Coming {
    sky: Rc<Heaven>,
    how: How,
    door: Receiver<(Laid, HashMap<String, i64>, Plan)>,
}
#[derive(Default)]
pub struct SkyPage {
    /// Everything there is, and what's shown of it.
    pub all: Rc<Heaven>,
    pub sky: Rc<Heaven>,
    pub show: Show,
    start: Option<String>,
    begun: bool,
    pub laid: Rc<Laid>,
    pub theme: usize,
    /// Which map this is. The chip keeps its shapes under this number.
    pub map: u64,
    pub coming: Option<Coming>,
    /// Since when this map is there.
    pub born: f64,
    /// The map before this one, while it fades: its number, its shapes, its camera and since when.
    pub old: Option<(u64, Rc<Laid>, Cam, f64)>,
    /// When each note was made, and which place that has among all of them.
    pub made: Vec<i64>,
    pub rank: Vec<f32>,
    /// The camera.
    pub mid: (f32, f32),
    pub zoom: f32,
    pub to_mid: (f32, f32),
    pub to_zoom: f32,
    /// How far out it went in the last picture.
    low: f32,
    glide: [Glider; 3],
    anchor: Option<((f32, f32), (f32, f32))>,
    throw: (f32, f32),
    pub slow: bool,
    /// How each note shows in this picture. Kept, so the room for it is only found once.
    pub shown: Vec<Shown>,
    pub over: Vec<Shard>,
    pub on: usize,
    /// You chose a note, so what it is stands beside the map.
    pub chosen: bool,
    pub hover: Option<usize>,
    /// The section under the mouse, and the one you chose.
    pub over_ground: Option<usize>,
    pub ground: Option<usize>,
    /// The note that shines with its lines, and since when.
    pub shine: (Option<usize>, f64),
    pub doing: Option<Doing>,
    pub find: Option<Field>,
    pub found: Vec<usize>,
    /// How many of those have it in their name.
    pub in_names: usize,
    pub field_at: R,
    /// What could be connected, and which one you're at.
    pub open: Vec<Open>,
    open_door: Option<Receiver<Vec<Loose>>>,
    pub connect: Option<usize>,
    pub asked: Option<Open>,
    /// Just linked: since when.
    pub linked: Option<(usize, usize, f64)>,
    after: Option<f64>,
    /// How bright each note is because of when it was changed, for which map.
    pub fresh: (u64, Vec<f32>),
    /// What the map was laid out from.
    pub plan: std::sync::Arc<Plan>,
    /// What the card beside the map was about last, while it goes away.
    pub last_panel: Option<usize>,
    pub art: HashMap<usize, (Src, (f32, f32))>,
    pub area: R,
    pub panel: R,
    pub mini: R,
    pub bar: R,
    pub extras: Extras,
}
impl SkyPage {
    pub fn new(part: Option<Part>, around: Option<&str>) -> SkyPage {
        SkyPage {
            start: around.map(String::from),
            show: Show { part, around: around.map(|p| (p.to_string(), 1)), ..Default::default() },
            ..Default::default()
        }
    }

    /* ---------- What there is ---------- */

    pub fn read(&mut self, a: &mut App) {
        self.all = Rc::new(Heaven::of(&a.v));
        // A part without a note, or a note that's gone: everything.
        if let Some((p, _)) = &self.show.around
            && !self.all.stars.iter().any(|s| s.path == *p)
        {
            self.show.around = None;
        }
        if self.show.part.is_some_and(|p| !self.all.groups.iter().any(|g| g.part == p)) {
            self.show.part = None;
        }
        let how = if self.born == 0.0 { How::First } else { How::Edit };
        self.lay(a, how);
        let (notes, left) = (Notes::of(&a.v), a.s.sky.left.clone());
        let (tx, rx) = channel();
        let wake = a.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(super::loose::find(&notes, &left, 400));
            wake();
        });
        self.open_door = Some(rx);
    }
    /// What the map shows is laid out anew.
    pub fn lay(&mut self, a: &mut App, how: How) {
        let all = &self.all;
        let near = self.show.around.as_ref().and_then(|(p, n)| Some(all.around(all.stars.iter().position(|s| s.path == *p)?, *n)));
        let sky = Rc::new(all.only(|i| {
            let g = &all.groups[all.stars[i].group];
            near.as_ref().is_none_or(|n| n.contains(&i))
                && (near.is_some() || self.show.part.is_none_or(|p| p == g.part) && self.show.section.as_ref().is_none_or(|s| *s == g.name))
        }));
        let order = a.s.sky.order;
        let wide = ((a.g.w - a.edge()) / self.area.h.max(100.0)).within(1.1, 3.2);
        let mut plan = Plan {
            notes: sky
                .stars
                .iter()
                .map(|s| Note {
                    name: s.name.clone(),
                    group: s.group,
                    words: s.words as f32,
                    links: s.near.len(),
                    ghost: s.ghost(),
                    hub: s.hub,
                    made: s.time,
                    order: 0,
                    seed: seed(&s.key()),
                })
                .collect(),
            sections: sky
                .groups
                .iter()
                .map(|g| Section {
                    name: g.name.clone(),
                    colour: g.colour,
                    kind: g.kind.and_then(|k| KINDS.iter().position(|x| x.id == k.id)).unwrap_or(seed(&g.name) as usize),
                })
                .collect(),
            links: sky.lines.clone(),
            wide,
        };
        let theme = super::lay::theme(&a.s.sky.theme);
        self.theme = theme;
        let known = (*a.stars.made).clone();
        let files: Vec<(String, std::path::PathBuf)> =
            sky.stars.iter().filter(|s| !s.ghost()).map(|s| (s.path.clone(), a.v.full(&s.path))).collect();
        let keys: Vec<String> = sky.stars.iter().map(|s| s.path.clone()).collect();
        let (tx, rx) = channel();
        let wake = a.wake.clone();
        let work = move || {
            // When a file was made never changes, so each is only asked once.
            let (mut made, here) = (HashMap::new(), offset());
            for (p, full) in files {
                let t = known.get(&p).copied().or_else(|| {
                    let t = std::fs::metadata(full).ok()?.created().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
                    Some(t.as_secs() as i64 + here)
                });
                made.insert(p, t.unwrap_or(i64::MAX));
            }
            for (n, k) in plan.notes.iter_mut().zip(&keys) {
                // A copy is made later than it was changed. Then that counts.
                n.made = made.get(k).map_or(n.made, |m| (*m).min(n.made));
            }
            let mut by: Vec<usize> = (0..plan.notes.len()).collect();
            match order {
                1 => by.sort_by(|a, b| natural(&plan.notes[*a].name, &plan.notes[*b].name)),
                2 => by.sort_by(|a, b| plan.notes[*b].words.total_cmp(&plan.notes[*a].words)),
                3 => by.sort_by_key(|i| std::cmp::Reverse(plan.notes[*i].links)),
                _ => by.sort_by_key(|i| plan.notes[*i].made),
            }
            for (n, i) in by.into_iter().enumerate() {
                plan.notes[i].order = n;
            }
            let _ = tx.send((super::lay::lay(&plan, theme), made, plan));
        };
        if a.testing {
            work();
        } else {
            std::thread::spawn(move || {
                work();
                wake();
            });
        }
        self.coming = Some(Coming { sky, how, door: rx });
    }
    /// What the threads have found.
    fn arrive(&mut self, a: &mut App) {
        if let Some((laid, made, plan)) = self.coming.as_ref().and_then(|c| c.door.try_recv().ok()) {
            let Coming { sky, how, .. } = self.coming.take().unwrap();
            self.plan = std::sync::Arc::new(plan);
            self.take(a, sky, laid, made, how);
        }
        if let Some(l) = self.open_door.as_ref().and_then(|d| d.try_recv().ok()) {
            self.open_door = None;
            let at = self.connect.and_then(|i| self.open.get(i).cloned());
            self.open = l.into_iter().map(Open::Named).collect();
            let all = self.all.clone();
            self.open.extend(
                all.alone()
                    .map(|i| &all.stars[i])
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
    /// The new map is here.
    fn take(&mut self, a: &mut App, sky: Rc<Heaven>, laid: Laid, made: HashMap<String, i64>, how: How) {
        let was = self.sky.stars.get(self.on).map(Star::key);
        let same = |k: &Option<String>| k.as_ref().and_then(|k| sky.stars.iter().position(|s| s.key() == *k));
        let before = self.laid.spots.get(self.on).map(|s| s.at);
        let close = self.to_zoom - self.limits(a).0;
        let first = self.born == 0.0;
        if !first && how != How::Edit {
            self.old = Some((self.map, self.laid.clone(), self.camera(a), a.t));
        }
        let keep = |list: &mut Vec<usize>, old: &Heaven| {
            *list = list.iter().filter_map(|i| same(&old.stars.get(*i).map(Star::key))).collect();
        };
        // The one the mouse holds has another number now.
        if let Some(Doing::Pull { star, .. }) = &mut self.doing {
            *star = None;
        }
        let old = self.sky.clone();
        keep(&mut self.extras.way, &old);
        let mut picked: Vec<usize> = self.extras.picked.iter().copied().collect();
        keep(&mut picked, &old);
        self.extras.picked = picked.into_iter().collect();
        self.linked = self.linked.and_then(|l| {
            let at = |i: usize| same(&old.stars.get(i).map(Star::key));
            Some((at(l.0)?, at(l.1)?, l.2))
        });
        self.made = sky.stars.iter().map(|s| made.get(&s.path).map_or(0, |m| (*m).min(s.time))).collect();
        // Names without a note came with the first note that has them.
        for i in 0..sky.stars.len() {
            if sky.stars[i].ghost() {
                self.made[i] = sky.stars[i].near.iter().map(|j| self.made[*j]).filter(|m| *m > 0).min().unwrap_or(0);
            }
        }
        let mut by: Vec<usize> = (0..sky.stars.len()).collect();
        by.sort_by_key(|i| (self.made[*i], sky.stars[*i].ghost(), *i));
        self.rank = vec![0.0; by.len()];
        for (n, i) in by.iter().enumerate() {
            self.rank[*i] = (n + 1) as f32 / by.len() as f32;
        }
        if !made.is_empty() && made.iter().any(|m| !a.stars.made.contains_key(m.0)) {
            let mut all = (*a.stars.made).clone();
            all.extend(made);
            a.stars.made = Rc::new(all);
        }
        // The most linked note, if you didn't come from one.
        let most = || (0..sky.stars.len()).max_by_key(|i| (sky.stars[*i].hub, sky.stars[*i].near.len())).unwrap_or(0);
        let start = self.start.take().and_then(|p| sky.stars.iter().position(|s| s.key() == p));
        self.on = start.or(same(&was)).unwrap_or_else(most);
        if start.is_some() {
            self.chosen = true;
        } else if same(&was).is_none() {
            self.chosen = false;
        }
        (self.sky, self.laid) = (sky, Rc::new(laid));
        self.map = id(("note map", a.t.to_bits(), self as *const _ as usize));
        self.born = if how == How::Edit { self.born } else { a.t };
        (self.hover, self.shine, self.ground, self.over_ground) = (None, (None, 0.0), None, None);
        self.art.clear();
        self.found.clear();
        match how {
            How::First | How::Other => self.fit(a),
            How::Theme if close < 0.45 => self.fit(a),
            // As close as you were.
            How::Theme => {
                let (lo, hi) = self.limits(a);
                if let Some(s) = self.laid.spots.get(self.on).map(|s| s.at) {
                    self.fly(s, (lo + close).within(lo, hi));
                }
            }
            // What you're on stays where it is on the screen.
            How::Edit => {
                if let (Some(b), Some(s)) = (before, self.laid.spots.get(self.on)) {
                    let d = (s.at.0 - b.0, s.at.1 - b.1);
                    self.mid = (self.mid.0 + d.0, self.mid.1 + d.1);
                    self.to_mid = (self.to_mid.0 + d.0, self.to_mid.1 + d.1);
                }
            }
        }
        if how != How::Edit {
            self.mid = self.to_mid;
            self.zoom = self.to_zoom - if a.ui.calm { 0.0 } else { 0.10 };
            self.slow = true;
        }
        for (g, x) in self.glide.iter_mut().zip([self.mid.0, self.mid.1, self.zoom]) {
            g.stand(x);
        }
        if a.ui.keys && self.find.is_none() && self.connect.is_none() {
            a.ui.want = Some(star_key(self.on));
        }
        if self.connect.is_some() {
            self.show_open(a);
        }
    }

    /// The next map starts at this note.
    pub fn start_at(&mut self, key: &str) {
        self.start = Some(key.to_string());
    }

    /* ---------- The camera ---------- */

    pub fn scale(&self, a: &App) -> f32 {
        self.zoom.exp() * a.u
    }
    /// The middle of the part of the screen that's free.
    pub fn centre(&self, a: &App) -> (f32, f32) {
        let k = if self.panel.w > 0.0 && a.g.w > 900.0 * a.dpi { self.panel.right() / 2.0 } else { 0.0 };
        (a.g.w / 2.0 + k, self.area.cy() - self.below(a) / 2.0)
    }
    pub fn camera(&self, a: &App) -> Cam {
        let (u, b) = (a.u, self.area);
        Cam {
            mid: self.mid,
            at: self.centre(a),
            scale: self.scale(a),
            time: if a.less || a.testing { 0.0 } else { (a.t % 1000.0) as f32 },
            edges: [b.y - 6.0 * u, 24.0 * u, b.bottom() + 12.0 * u, 22.0 * u],
            within: None,
        }
    }
    /// From the map to the screen.
    pub fn place(&self, a: &App, p: (f32, f32)) -> (f32, f32) {
        let (c, s) = (self.centre(a), self.scale(a));
        (c.0 + (p.0 - self.mid.0) * s, c.1 + (p.1 - self.mid.1) * s)
    }
    pub fn point(&self, a: &App, x: f32, y: f32) -> (f32, f32) {
        let (c, s) = (self.centre(a), self.scale(a));
        (self.mid.0 + (x - c.0) / s, self.mid.1 + (y - c.1) / s)
    }
    /// How much of the map's room the themes or a bar at the bottom take.
    fn below(&self, a: &App) -> f32 {
        self.extras.strip * a.m(140.0, 184.0) + self.extras.bar * a.u
    }
    /// How far out and in it goes.
    pub fn limits(&self, a: &App) -> (f32, f32) {
        let b = self.laid.bounds;
        if b.w <= 0.0 {
            return (-1.0, 1.0);
        }
        let low = self.below(a);
        // Beside a card it has less room. So a wide map gets a little smaller instead of going on behind it.
        let beside = if self.panel.w > 0.0 && a.g.w > 900.0 * a.dpi { self.panel.right() } else { 0.0 };
        let all = ((a.g.w - a.edge() * 0.8 - beside) / b.w).min((self.area.h + 18.0 * a.u - low) / b.h) / a.u;
        (all.within(0.005, 2.2).ln(), (5.5f32).ln())
    }
    pub fn fit(&mut self, a: &App) {
        let b = self.laid.bounds;
        self.to_mid = (b.cx(), b.cy());
        self.to_zoom = self.limits(a).0;
        self.anchor = None;
        self.throw = (0.0, 0.0);
        self.slow = false;
    }
    pub fn fly(&mut self, at: (f32, f32), zoom: f32) {
        self.to_mid = at;
        self.to_zoom = zoom;
        self.anchor = None;
        self.throw = (0.0, 0.0);
        self.slow = true;
    }
    /// Close to a note: so that it's easy to see, with what's next to it.
    fn near(&mut self, a: &App, i: usize) {
        let Some(s) = self.laid.spots.get(i) else { return };
        let (lo, hi) = self.limits(a);
        let zoom = (self.area.h * 0.30 / s.size / a.u).ln().within(lo.max(0.1), 1.5f32.ln()).max(self.to_zoom.min(hi));
        self.fly(s.at, zoom);
    }
    /// So that all of these are in sight.
    pub fn frame(&mut self, a: &App, l: &[usize], share: f32) {
        let b = l.iter().filter_map(|i| self.laid.spots.get(*i)).fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |b, s| {
            let m = s.size * 0.6;
            (b.0.min(s.at.0 - m), b.1.max(s.at.0 + m), b.2.min(s.at.1 - m), b.3.max(s.at.1 + m))
        });
        if b.0 > b.1 {
            return;
        }
        let (lo, hi) = self.limits(a);
        let zoom = ((a.g.w * share / (b.1 - b.0)).min(self.area.h * share / (b.3 - b.2)) / a.u).ln();
        self.fly(((b.0 + b.1) / 2.0, (b.2 + b.3) / 2.0), zoom.within(lo, hi.min(0.45)));
    }
    pub fn zoom_by(&mut self, a: &mut App, by: f32, at: Option<(f32, f32)>) {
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
        // The note you're on stays where it is, or what's under the mouse.
        let on = self.laid.spots.get(self.on).filter(|_| a.ui.keys).map(|s| self.place(a, s.at));
        let at = at.or(on.filter(|p| self.area.has(p.0, p.1))).unwrap_or(c);
        let off = (at.0 - c.0, at.1 - c.1);
        let point = self.point(a, at.0, at.1);
        self.anchor = Some((point, off));
        let s = to.exp() * a.u;
        self.to_mid = (point.0 - off.0 / s, point.1 - off.1 / s);
        a.ui.moving = true;
    }
    fn travel(&mut self, a: &mut App) {
        let secs = if self.slow { 0.85 } else { 0.4 };
        self.stick(a);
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
        // Not further out than the last note.
        let b = self.laid.bounds;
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
    }
    /// The sticks of a controller: one flies over the map, the other goes closer.
    fn stick(&mut self, a: &mut App) {
        let crate::pad::Now { left: (x, y), right: (_, z), .. } = crate::pad::grip();
        if x.hypot(y) + z.abs() < 0.01 || a.pad.is_none() || !a.top_view_is_drawn() || self.find.is_some() {
            return;
        }
        let s = self.scale(a);
        let go = 1250.0 * a.u * a.ui.dt / s;
        let (lo, hi) = self.limits(a);
        self.zoom = (self.zoom - z * 1.9 * a.ui.dt).within(lo, hi);
        self.to_zoom = self.zoom;
        self.mid = (self.mid.0 + x * go, self.mid.1 + y * go);
        self.to_mid = self.mid;
        self.anchor = None;
        self.throw = (0.0, 0.0);
        for (g, x) in self.glide.iter_mut().zip([self.mid.0, self.mid.1, self.zoom]) {
            g.stand(x);
        }
        // The note closest to the middle is the one you're on.
        let c = self.point(a, self.centre(a).0, self.centre(a).1);
        let far = |i: &usize| (self.laid.spots[*i].at.0 - c.0).hypot(self.laid.spots[*i].at.1 - c.1);
        if let Some(i) = (0..self.laid.spots.len()).min_by(|a, b| far(a).total_cmp(&far(b)))
            && i != self.on
        {
            self.on = i;
            a.ui.want = Some(star_key(i));
        }
        a.ui.moving = true;
    }

    /* ---------- What you do ---------- */

    /// Goes to a note. `fly`: until you're close to it. Otherwise only as far as needed to see it.
    pub fn go(&mut self, a: &mut App, i: usize, fly: bool) {
        if i >= self.laid.spots.len() {
            return;
        }
        if i != self.on || !self.chosen {
            self.extras.remember(self.sky.stars[i].path.clone());
            self.extras.reading = None;
        }
        self.on = i;
        self.chosen = true;
        self.ground = None;
        self.hover = None;
        if a.ui.keys {
            a.ui.want = Some(star_key(i));
        }
        if fly {
            return self.near(a, i);
        }
        let p = self.laid.spots[i].at;
        let s = self.to_zoom.exp() * a.u;
        let (px, py) = ((p.0 - self.to_mid.0) * s, (p.1 - self.to_mid.1) * s);
        let free = ((a.g.w - self.panel.right().max(0.0)) * 0.30, self.area.h * 0.27);
        let (nx, ny) = (px.within(-free.0, free.0), py.within(-free.1, free.1));
        if (nx, ny) != (px, py) {
            self.to_mid = (p.0 - nx / s, p.1 - ny / s);
            self.anchor = None;
            self.throw = (0.0, 0.0);
            self.slow = false;
        }
    }
    /// The nearest note in a direction.
    fn next(&self, dir: (f32, f32)) -> Option<usize> {
        let from = self.laid.spots.get(self.on)?.at;
        let mut best = (f32::MAX, None);
        for (i, p) in self.laid.spots.iter().enumerate() {
            if i == self.on || !self.found.is_empty() && !self.found.contains(&i) || self.shown.get(i).is_some_and(|s| s[0] < 0.05) {
                continue;
            }
            let (dx, dy) = (p.at.0 - from.0, p.at.1 - from.1);
            let along = dx * dir.0 + dy * dir.1;
            let across = (dx * dir.1 - dy * dir.0).abs();
            if along < 2.0 || across > along * 1.7 {
                continue;
            }
            let cost = along + across * 1.8;
            if cost < best.0 {
                best = (cost, Some(i));
            }
        }
        best.1
    }
    /// Only what's around a note, one step further each time, and then everything again.
    pub fn set_web(&mut self, a: &mut App, web: Option<(usize, u8)>) {
        a.sound(if web.is_some() { Sound::Section } else { Sound::Back });
        self.show.around = web.map(|(i, n)| (self.sky.stars[i].path.clone(), n));
        self.leave_modes();
        self.chosen = true;
        self.lay(a, How::Other);
    }
    pub fn leave_modes(&mut self) {
        self.find = None;
        self.found.clear();
        self.connect = None;
        self.extras.touring = None;
        self.extras.way.clear();
    }
    fn open(&mut self, a: &mut App, i: usize) {
        let s = &self.sky.stars[i];
        if s.ghost() {
            return a.choose_kind(Some(&s.name.clone()));
        }
        let p = s.path.clone();
        a.open_note(&p, None);
    }
    /// The note under a point of the screen. Of two towers, the one in front.
    pub fn note_at(&self, a: &App, x: f32, y: f32) -> Option<usize> {
        if y < self.area.y - 10.0 * a.u || y > self.area.bottom() + 10.0 * a.u {
            return None;
        }
        let (p, slack) = (self.point(a, x, y), 4.0 * a.px() / self.scale(a));
        let front = |i: usize| if let Shape::Six(c) = self.laid.spots[i].shape { c[3].1 } else { 0.0 };
        (0..self.laid.spots.len())
            .filter(|i| self.shown.get(*i).is_none_or(|s| s[0] > 0.25) && self.laid.spots[*i].shape.has(p.0, p.1, slack))
            .max_by(|a, b| front(*a).total_cmp(&front(*b)))
    }
    /// The section whose name is under a point, or whose ground, as long as its notes are too small to choose between.
    pub fn ground_at(&self, a: &App, x: f32, y: f32) -> Option<usize> {
        let (p, s) = (self.point(a, x, y), self.scale(a));
        let name = self.laid.grounds.iter().position(|g| g.tag.room.w > 0.0 && g.tag.room.grow(g.tag.size * 0.2).has(p.0, p.1));
        if name.is_some() {
            return name;
        }
        let far = |i: &usize| (self.laid.spots[*i].at.0 - p.0).hypot(self.laid.spots[*i].at.1 - p.1);
        let i = (0..self.laid.spots.len()).min_by(|a, b| far(a).total_cmp(&far(b)))?;
        let size = self.laid.spots[i].size;
        (size * s < 46.0 * a.px() && far(&i) < size * 1.5).then(|| self.sky.stars[i].group)
    }
    pub fn choose_ground(&mut self, a: &mut App, g: usize) {
        a.sound(Sound::Select);
        let b = self.laid.grounds[g].area;
        (self.chosen, self.ground) = (false, Some(g));
        let (lo, hi) = self.limits(a);
        let zoom = ((a.g.w * 0.66 / b.w.max(1.0)).min(self.area.h * 0.92 / b.h.max(1.0)) / a.u).ln();
        self.fly((b.cx(), b.cy()), zoom.within(lo, hi.min(0.5)));
    }
    pub fn note_options(&mut self, a: &mut App, i: usize) {
        let s = &self.sky.stars[i];
        let mut o = Options::new(&s.name, a.options_place(true));
        if s.ghost() {
            let n = s.name.clone();
            o.add("circle-plus", "Make a note for it…", move |a| a.choose_kind(Some(&n)));
        } else {
            let p = s.path.clone();
            o.add("file-text", "Open", move |a| a.open_note(&p, None));
            o.add("book-open", "Read it here", |a| {
                a.with_view::<SkyPage, _>(|v, a| v.press(a, READ));
            });
            if self.show.around.as_ref().is_none_or(|w| w.0 != s.path) {
                // (By its path: the numbers are others once a note has changed.)
                let p = s.path.clone();
                o.add("waypoints", "Only what's around it", move |a| {
                    a.with_view::<SkyPage, _>(|v, a| {
                        if let Some(i) = v.star(&p) {
                            v.set_web(a, Some((i, 1)));
                        }
                    });
                });
            }
            let p = s.path.clone();
            o.add("route", "The way to another note…", move |a| {
                a.with_view::<SkyPage, _>(|v, a| {
                    if let Some(i) = v.star(&p) {
                        v.ask_way(a, i);
                    }
                });
            });
            let p = s.path.clone();
            o.add("link-2", "Link it with…", move |a| a.choose_link(&p));
            let p = s.path.clone();
            o.add("ellipsis", "More for this note…", move |a| {
                let i = a.note_item(&p);
                a.options(i, true);
            });
        }
        o.gap();
        o.add("sliders-horizontal", "More for the map…", |a| {
            a.with_view::<SkyPage, _>(|v, a| v.more(a));
        });
        a.open(o);
    }
    fn look_for(&mut self, a: &mut App) {
        let words: Vec<String> = self.find.as_ref().map_or(vec![], |f| fold(&f.text).split_whitespace().map(String::from).collect());
        self.found.clear();
        self.in_names = 0;
        if words.is_empty() {
            return;
        }
        let sky = self.sky.clone();
        let mut hits: Vec<(u8, usize, usize)> = (0..sky.stars.len())
            .filter_map(|i| {
                let name = fold(&sky.stars[i].name);
                if words.iter().all(|w| name.contains(w.as_str())) {
                    return Some((!name.starts_with(&words[0]) as u8, name.len(), i));
                }
                // From three letters on, also what's written in them.
                let n = a.v.note(&sky.stars[i].path).filter(|_| words.iter().map(|w| w.len()).sum::<usize>() > 2)?;
                n.says(&words).then_some((2, name.len(), i))
            })
            .collect();
        hits.sort();
        self.in_names = hits.iter().filter(|h| h.0 < 2).count();
        self.found = hits.into_iter().map(|h| h.2).collect();
        if let Some(i) = self.found.first() {
            self.on = *i;
        }
        // All that were found are in sight.
        if !self.found.is_empty() {
            let l: Vec<usize> = self.found.iter().take(if self.in_names > 0 { self.in_names.min(12) } else { 12 }).copied().collect();
            self.frame(a, &l, 0.6);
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

    pub fn star(&self, path: &str) -> Option<usize> {
        self.sky.stars.iter().position(|s| s.path == path)
    }
    pub fn start_connecting(&mut self, a: &mut App) {
        if self.open.is_empty() {
            return a.sound(Sound::End);
        }
        a.sound(Sound::Section);
        self.leave_modes();
        self.connect = Some(0);
        if self.show != Show::default() {
            self.show = Show::default();
            self.lay(a, How::Other);
        } else {
            self.show_open(a);
        }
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
        let l: Vec<usize> = [Some(i), to].into_iter().flatten().collect();
        self.frame(a, &l, 0.58);
        // A little higher, because the question stands below.
        self.to_mid.1 += 70.0 / self.to_zoom.exp();
    }
    fn say_yes(&mut self, a: &mut App) {
        let Some(i) = self.connect.filter(|_| self.after.is_none()) else { return };
        match self.open[i].clone() {
            Open::Alone(p) => a.choose_link(&p),
            Open::Named(l) => {
                let said = format!("{} isn't linked with {} any more.", stem(&l.from), stem(&l.to));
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
    /// Links everything that's named in one go.
    fn link_all(&mut self, a: &mut App) {
        let mut by: BTreeMap<String, Vec<Loose>> = Default::default();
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
        a.as_one(from, if n == 1 { "The link is gone again." } else { "The links are gone again." });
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
    pub fn picture(&mut self, a: &App, i: usize) -> (Src, (f32, f32)) {
        let sky = self.sky.clone();
        self.art
            .entry(i)
            .or_insert_with(|| {
                let p = &sky.stars[i].path;
                (a.note_item(p).picture().clone(), a.focal(p))
            })
            .clone()
    }
    /// Another theme, from now on.
    pub fn set_theme(&mut self, a: &mut App, n: usize) {
        let n = n % THEMES.len();
        if self.theme == n && self.coming.is_none() {
            return;
        }
        a.sound(Sound::Move);
        a.s.add("sky looks");
        a.s.sky.theme = THEMES[n].0.into();
        a.s.dirty = true;
        self.lay(a, How::Theme);
    }
    fn set_part(&mut self, a: &mut App, part: Option<Part>) {
        if self.show.part == part && self.show.around.is_none() && self.show.section.is_none() {
            return;
        }
        a.sound(Sound::Section);
        self.show = Show { part, ..Default::default() };
        self.leave_modes();
        self.chosen = false;
        self.lay(a, How::Other);
    }
}

impl View for SkyPage {
    fn name(&self) -> &'static str {
        "sky"
    }
    fn state(&self) -> String {
        let name = |i: usize| self.sky.stars.get(i).map_or("-", |s| &s.name);
        let ghosts = self.sky.stars.iter().filter(|s| s.ghost()).count();
        format!(
            "{} | {} notes, {} without a note, {} lines, {} groups | on {} | around {} | part {} | section {} | found {} ({} by name) | open {} at {:?} | zoom {:.2} | placed {} | {}",
            THEMES[self.theme].0,
            self.sky.stars.len(),
            ghosts,
            self.sky.lines.len(),
            self.sky.groups.iter().filter(|g| g.stars > 0).count(),
            name(self.on),
            self.show.around.as_ref().map_or("-".into(), |w| format!("{} {}", stem(&w.0), w.1)),
            self.show.part.map_or("-", Part::name),
            self.ground.map(|g| self.sky.groups[g].name.as_str()).or(self.show.section.as_deref()).unwrap_or("-"),
            self.found.len(),
            self.in_names,
            self.open.len(),
            self.connect,
            self.zoom.exp(),
            self.coming.is_none(),
            self.extras.state(),
        )
    }
    fn changed(&mut self, a: &mut App) {
        self.read(a);
    }
    fn typing(&self) -> bool {
        self.find.is_some()
    }
    fn flies(&self) -> bool {
        self.find.is_none() && self.connect.is_none() && !self.extras.themes && self.extras.reading.is_none()
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        Some(Writes { done: Done::Press(Press::of(Key::Enter), "Go there".into()), ..Writes::find(self.find.as_mut()?) })
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 1.0, shade: 0.0, near: 0.0, ..PAGE_LOOK }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        if self.connect.is_some() {
            return vec![(Cap::Open, "Choose"), (Cap::Tick, "Leave it"), (Cap::Back, "Stop")];
        }
        if self.find.is_some() {
            return vec![(Cap::Text("↑"), ""), (Cap::Text("↓"), "Another one"), (Cap::Open, "Go there"), (Cap::Back, "Done")];
        }
        if self.extras.themes {
            return vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Another theme"), (Cap::Open, "Keep it"), (Cap::Back, "Done")];
        }
        if self.extras.time.is_some() {
            return vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Back and forth"), (Cap::Text("Space"), "Play"), (Cap::Back, "Today")];
        }
        let web = self.show.around.as_ref().map(|w| w.1);
        let mut l = vec![
            (Cap::Open, "Open"),
            (
                Cap::Tick,
                match web {
                    None => "Only what's around it",
                    Some(1) => "Two steps around",
                    Some(2) => "Three steps around",
                    Some(_) => "Everything",
                },
            ),
            (Cap::Search, "Find"),
            (Cap::Text("T"), "Themes"),
            (Cap::Text("L"), "Light up"),
            (Cap::Options, "More"),
        ];
        l.push((Cap::Back, if self.show.around.is_some() || self.show.section.is_some() { "Everything" } else { "Back" }));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let tabs = a.m(26.0, 36.0) + 10.0 * u;
        let y = if a.in_float() { 16.0 * u } else { a.top_y() + a.m(34.0, 44.0) + 30.0 * u } + a.m(38.0, 56.0) + 10.0 * u + tabs;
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
        self.extras.strip = a.ui.ease(id("sky strip"), self.extras.themes as u8 as f32, 0.35);
        let bar = match &self.extras {
            e if e.time.is_some() => 104.0,
            e if !e.picked.is_empty() || !e.way.is_empty() || e.touring.is_some() => 66.0,
            _ => 0.0,
        };
        self.extras.bar = a.ui.ease(id("sky bar room"), bar, 0.35);
        // As long as you see all of it, that stays so when there's more or less room.
        let (low, b) = (self.limits(a).0, self.laid.bounds);
        if low != self.low && (self.to_zoom - self.low).abs() < 0.002 && (self.to_mid.0 - b.cx()).hypot(self.to_mid.1 - b.cy()) < 1.0 {
            self.fit(a);
        }
        self.low = low;
        self.draw_ground(a);
        if self.born > 0.0 && self.laid.spots.len() == self.sky.stars.len() {
            self.tend(a);
            self.travel(a);
            self.draw_map(a);
        }
        self.draw_head(a, y - tabs);
        self.draw_panel(a);
        self.draw_question(a);
        self.draw_find(a);
        self.draw_mini(a);
        self.draw_time(a);
        self.draw_picked(a);
        self.draw_themes(a);
        if self.sky.stars.is_empty() && self.coming.is_none() {
            a.g.text(
                "There are no notes yet. Every one you make gets a place here.",
                a.edge(),
                y + 10.0 * u,
                font(a.m(15.0, 20.0)),
                w - a.edge() * 2.0,
                QUIET,
            );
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
                self.leave_modes();
                self.extras.themes = false;
                self.find = Some(Field::new("", "Find in names and texts", false));
                a.ui.want = Some(id("sky find"));
            }
            CONNECT => self.start_connecting(a),
            CLOSE_ALL => {
                a.sound(Sound::Back);
                self.show.around = None;
                self.show.section = None;
                self.leave_modes();
                self.ground = None;
                self.lay(a, How::Other);
            }
            WHOLE => {
                a.sound(Sound::Move);
                self.fit(a);
                self.slow = true;
            }
            OUT => self.zoom_by(a, -0.5, Some(self.centre(a))),
            IN => self.zoom_by(a, 0.5, Some(self.centre(a))),
            OPEN => self.open(a, self.on),
            WEB => {
                let n = self.show.around.as_ref().filter(|w| self.sky.stars.get(self.on).is_some_and(|s| s.path == w.0)).map_or(0, |w| w.1);
                let on = self.on;
                if self.sky.stars.get(on).is_some_and(|s| s.ghost()) {
                    return a.sound(Sound::End);
                }
                self.set_web(a, (n < 3).then_some((on, n + 1)));
            }
            LINK => {
                let p = self.sky.stars[self.on].path.clone();
                a.choose_link(&p);
            }
            YES => self.say_yes(a),
            NO => self.say_no(a),
            ALL => self.link_all(a),
            n if (PART..PART + 5).contains(&n) => {
                let part = (n > PART).then(|| Part::ALL[(n - PART - 1) as usize]);
                self.set_part(a, part);
            }
            n if (THEME..THEME + 10).contains(&n) => self.set_theme(a, (n - THEME) as usize),
            n if (GROUND..STAR).contains(&n) => self.choose_ground(a, (n - GROUND) as usize),
            n if n >= STAR => {
                let i = (n - STAR) as usize;
                if i >= self.sky.stars.len() {
                    return;
                }
                if a.ui.mods.1 && !a.ui.keys {
                    return self.pick(a, i);
                }
                // The first press shows what it is, the next one opens it.
                if a.ui.keys || self.chosen && self.on == i {
                    self.open(a, i);
                } else {
                    a.sound(Sound::Select);
                    let fly = self.laid.spots[i].size * self.scale(a) < 120.0 * a.px();
                    self.go(a, i, fly);
                }
            }
            n => self.do_extra(a, n),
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
        if self.extra_key(a, p) {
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
            Key::Home => {
                a.sound(Sound::Move);
                self.fit(a);
                self.slow = true;
            }
            Key::Char('/') => self.press(a, FIND),
            Key::Char('x') if on_star => self.press(a, WEB),
            Key::Char('o') if on_star => self.note_options(a, self.on),
            Key::Char('o') => self.more(a),
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if self.read_wheel(a, dy) {
            return;
        }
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
                if self.extras.time.is_some() && self.bar.grow(14.0 * a.u).has(x, y) {
                    self.doing = Some(Doing::Time);
                    self.time_to(a, x);
                    return true;
                }
                // Buttons work as everywhere.
                let on_button = a.ui.under(x, y).is_some_and(|s| s.id != id("sky star") && s.id != star_key(self.on));
                if !on_button && self.mini.w > 0.0 && self.mini.has(x, y) {
                    self.doing = Some(Doing::Mini);
                    self.mini_to(a, x, y);
                    return true;
                }
                if on_button
                    || self.panel.has(x, y)
                    || self.born == 0.0
                    || self.extras.strip > 0.5 && y > self.area.bottom() - a.m(140.0, 184.0)
                {
                    return self.panel.has(x, y) && a.ui.under(x, y).is_none();
                }
                if a.ui.mods.1 {
                    self.doing = Some(Doing::Frame { from: (x, y), to: (x, y) });
                    return true;
                }
                let star = self.note_at(a, x, y);
                self.doing = Some(Doing::Pull { from: (x, y), mid: self.mid, star, moved: false, last: (a.t, x, y), speed: (0.0, 0.0) });
                true
            }
            Mouse::Move(x, y) => match &mut self.doing {
                None => false,
                Some(Doing::Mini) => {
                    self.mini_to(a, x, y);
                    true
                }
                Some(Doing::Time) => {
                    self.time_to(a, x);
                    true
                }
                Some(Doing::Frame { to, .. }) => {
                    *to = (x, y);
                    a.ui.moving = true;
                    true
                }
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
                Some(Doing::Mini | Doing::Time) => true,
                Some(Doing::Frame { from, to }) => {
                    self.pick_in(a, from, to);
                    true
                }
                Some(Doing::Pull { star, moved, last, speed, .. }) => {
                    if moved {
                        let v = |s: f32| s.within(-6000.0, 6000.0);
                        self.throw = if a.t - last.0 < 0.07 && !a.ui.calm { (v(speed.0), v(speed.1)) } else { (0.0, 0.0) };
                        a.ui.moving = true;
                    } else if self.connect.is_none() {
                        a.ui.keys = false;
                        let name = self.laid.grounds.iter().position(|g| {
                            let p = self.point(a, x, y);
                            g.tag.room.w > 0.0 && g.tag.room.has(p.0, p.1)
                        });
                        match (self.ground_at(a, x, y).filter(|_| star.is_none() || name.is_none()), star) {
                            // From far away you choose a section first, then a note of it.
                            (Some(g), _) => self.choose_ground(a, g),
                            (None, Some(i)) => self.press(a, STAR + i as u32),
                            // Twice on empty ground makes a new note there.
                            _ if a.t - self.extras.clicked < 0.45 => self.add_here(a, x, y),
                            _ => {
                                self.extras.clicked = a.t;
                                self.chosen = false;
                                self.ground = None;
                                self.extras.reading = None;
                            }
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
        if self.extra_back(a) {
            return true;
        }
        if self.show.around.is_some() || self.show.section.is_some() {
            a.sound(Sound::Back);
            self.show.around = None;
            self.show.section = None;
            self.lay(a, How::Other);
            return true;
        }
        false
    }
}
