//! The page with a timeline: cards above the line, stretches of time below it.
use super::*;
use crate::base::Within;

const LINES: u32 = 1;
const RUN: u32 = 2;
const ORDER: u32 = 3;
const ADD: u32 = 4;
const FIT: u32 = 5;
const OUT: u32 = 6;
const IN: u32 = 7;
const ENTRY: u32 = 1000;
const ERA: u32 = 100_000;
/// How long each thing stays when it runs by itself.
const STAY: f64 = 7.0;

fn entry_key(i: usize) -> u64 {
    id(("time", i))
}
fn era_key(i: usize) -> u64 {
    id(("time era", i))
}
/// Where everything goes at one zoom. It doesn't change while you move along the line, so nothing jumps.
#[derive(Default)]
struct Lay {
    /// Which row of cards something is in, or none if there's no room for its card.
    lane: Vec<Option<u8>>,
    /// Where it was last, for while it fades.
    was: Vec<u8>,
    /// How many dots are below its own.
    stack: Vec<u16>,
    row: Vec<u8>,
    rows: usize,
    lanes: usize,
    /// How wide and how high a card is.
    card: (f32, f32),
}
enum Doing {
    Pull { x: f32, mid: f32, spot: u64, moved: bool, last: (f64, f32), speed: f32 },
    Map,
}
#[derive(Default)]
pub struct TimesPage {
    line: Option<Rc<Line>>,
    begun: bool,
    edits: u64,
    /// The year in the middle of the screen, and how wide a year is, as a logarithm. Where both are, and where they go.
    mid: f32,
    zoom: f32,
    to_mid: f32,
    to_zoom: f32,
    gm: Glider,
    gz: Glider,
    /// While it zooms, this year stays at this place.
    anchor: Option<(f32, f32)>,
    slow: bool,
    at: usize,
    era: Option<usize>,
    only: Option<usize>,
    before: Option<(f32, f32, usize)>,
    lay: Lay,
    lay_for: (i64, i32, i32, Option<usize>),
    doing: Option<Doing>,
    throw: f32,
    stage: Option<Src>,
    moved: f64,
    run: Option<f64>,
    was: Option<(usize, f64)>,
    area: R,
    axis: f32,
    map: R,
    again: u32,
}
impl TimesPage {
    pub fn new(line: Option<Rc<Line>>) -> TimesPage {
        TimesPage { line, ..Default::default() }
    }
    pub fn start_at(&mut self, i: usize) {
        self.at = i;
    }
    fn line(&self) -> Rc<Line> {
        self.line.clone().unwrap_or_default()
    }
    pub fn show_line(&mut self, a: &mut App, id_: &str) {
        let Some(l) = a.time_lines().into_iter().find(|l| l.id == id_) else { return };
        a.s.times.last = l.id.clone();
        a.s.dirty = true;
        *self = TimesPage::new(Some(l));
        a.sound(Sound::Section);
    }
    /// How many pixels a year takes.
    fn wide(&self, a: &App, zoom: f32) -> f32 {
        zoom.exp() * a.u
    }
    fn x(&self, a: &App, y: f64) -> f32 {
        a.g.w / 2.0 + (y as f32 - self.mid) * self.wide(a, self.zoom)
    }
    /// The least and the most it zooms.
    fn limits(&self, a: &App) -> (f32, f32) {
        let l = self.line();
        let (from, to) = l.span();
        let span = ((to - from) as f32).max(8.0);
        let fine = l.entries.iter().any(|e| e.at.fine);
        let w = a.g.w / a.u;
        (((w - 330.0).max(w * 0.6) / span).ln(), (w / if fine { 0.35 } else { 5.0 }).ln().max(((w * 0.8) / span).ln() + 0.5))
    }
    fn fit(&mut self, a: &App, from: f64, to: f64) {
        let span = ((to - from) as f32).max(8.0);
        let (lo, hi) = self.limits(a);
        self.to_zoom = ((a.g.w / a.u - 340.0).max(a.g.w / a.u * 0.6) / span).ln().within(lo, hi);
        self.to_mid = ((from + to) / 2.0) as f32;
        self.anchor = None;
        self.throw = 0.0;
    }
    fn zoom_by(&mut self, a: &mut App, by: f32, x: Option<f32>) {
        let (lo, hi) = self.limits(a);
        let to = (self.to_zoom + by).within(lo, hi);
        if to == self.to_zoom {
            return a.sound(Sound::End);
        }
        // What's under the mouse, or what you're on, stays where it is.
        let x = x.unwrap_or_else(|| {
            self.line()
                .entries
                .get(self.at)
                .filter(|_| a.ui.keys && self.era.is_none())
                .map_or(a.g.w / 2.0, |e| self.x(a, e.pos))
                .within(0.0, a.g.w)
        });
        let off = x - a.g.w / 2.0;
        let y = self.mid + off / self.wide(a, self.zoom);
        self.anchor = Some((y, off));
        self.to_zoom = to;
        self.to_mid = y - off / self.wide(a, to);
        self.throw = 0.0;
        self.slow = false;
    }
    fn shown(&self, l: &Line, i: usize) -> bool {
        self.only.is_none_or(|o| l.entries[i].era == Some(o))
    }
    /// Goes to something and brings it into view.
    fn go(&mut self, a: &mut App, i: usize) {
        let l = self.line();
        let Some(e) = l.entries.get(i) else { return };
        if self.run.is_some() {
            self.was = Some((self.at, a.t));
        }
        self.at = i;
        self.era = None;
        self.moved = a.t;
        a.ui.want = Some(entry_key(i));
        let s = self.wide(a, self.to_zoom);
        let free = a.g.w * if self.run.is_some() { 0.0 } else { 0.24 };
        let off = (e.pos as f32 - self.to_mid) * s;
        if off.abs() > free {
            self.to_mid = e.pos as f32 - off.within(-free, free) / s;
            self.anchor = None;
        }
        self.throw = 0.0;
        self.slow = self.run.is_some();
    }
    fn step(&mut self, a: &mut App, d: i32) {
        let l = self.line();
        let n = l.entries.len() as i32;
        let mut i = self.at as i32;
        // Held down, it gets faster.
        let mut left = 1 + self.again as i32 / 14;
        let mut to = None;
        loop {
            i += d;
            if i < 0 || i >= n {
                break;
            }
            if self.shown(&l, i as usize) {
                to = Some(i as usize);
                left -= 1;
                if left == 0 {
                    break;
                }
            }
        }
        match to {
            Some(i) => {
                a.sound(Sound::Move);
                self.go(a, i);
            }
            None => a.sound(Sound::End),
        }
    }
    fn go_era(&mut self, a: &mut App, i: usize) {
        let l = self.line();
        let Some(e) = l.eras.get(i) else { return };
        self.era = Some(i);
        a.ui.want = Some(era_key(i));
        let s = self.wide(a, self.to_zoom);
        let half = a.g.w / 2.0 - 90.0 * a.u;
        let (x0, x1) = ((e.from as f32 - self.to_mid) * s, (e.to as f32 - self.to_mid) * s);
        let by = if x0 < -half {
            x0 + half
        } else if x1 > half {
            (x1 - half).min(x0 + half)
        } else {
            0.0
        };
        if by != 0.0 {
            self.to_mid += by / s;
            self.anchor = None;
        }
        self.throw = 0.0;
        self.slow = false;
    }
    /// Shows only what belongs to one stretch, or everything again.
    fn only(&mut self, a: &mut App, era: Option<usize>) {
        let l = self.line();
        match era {
            Some(i) => {
                if self.only.is_none() {
                    self.before = Some((self.to_mid, self.to_zoom, self.at));
                }
                self.only = Some(i);
                let e = &l.eras[i];
                let mine = l.entries.iter().filter(|x| x.era == Some(i));
                let (from, to) = mine.fold((e.from, e.to), |r, x| (r.0.min(x.pos), r.1.max(x.pos)));
                self.fit(a, from, to);
                a.sound(Sound::Select);
                match l.entries.iter().position(|x| x.era == Some(i)) {
                    Some(i) => {
                        self.at = i;
                        self.era = None;
                        self.moved = a.t;
                        a.ui.want = Some(entry_key(i));
                    }
                    None => a.ui.want = Some(era_key(i)),
                }
            }
            None => {
                let was = self.only.take();
                if let Some((mid, zoom, at)) = self.before.take() {
                    (self.to_mid, self.to_zoom, self.at) = (mid, zoom, at);
                    self.anchor = None;
                }
                a.sound(Sound::Back);
                if let Some(i) = was {
                    self.era = Some(i);
                    a.ui.want = Some(era_key(i));
                }
            }
        }
        self.slow = false;
    }
    fn open(&mut self, a: &mut App, i: usize) {
        let l = self.line();
        let Some(e) = l.entries.get(i) else { return };
        self.at = i;
        self.moved = a.t;
        match (&e.src, e.line) {
            (Some(Src::File(p, _)), Some(_)) => {
                // All pictures in the order of time, with their names.
                let mut list = vec![];
                a.captions.clear();
                for e in l.entries.iter().enumerate().filter(|(i, _)| self.shown(&l, *i)).map(|x| x.1) {
                    if let Some(Src::File(p, _)) = &e.src {
                        let p = p.to_string_lossy().to_string();
                        let about = if e.about.is_empty() { l.said(e.at) } else { format!("{}, {}", e.about, l.said(e.at)) };
                        a.captions.insert(p.clone(), (e.title.clone(), about));
                        list.push(p);
                    }
                }
                let p = p.to_string_lossy().to_string();
                a.show_list(list, &p);
            }
            _ => a.open_note(&e.path, e.line),
        }
    }
    fn options(&mut self, a: &mut App, i: usize) {
        let l = self.line();
        let Some(e) = l.entries.get(i).cloned() else { return };
        let mut o = Options::new(&e.title, a.options_place(false));
        let me = |f: Box<dyn Fn(&mut TimesPage, &mut App)>| {
            move |a: &mut App| {
                a.with_view::<TimesPage, _>(|v, a| f(v, a));
            }
        };
        if e.line.is_some() && matches!(e.src, Some(Src::File(..))) {
            o.add("image", "Look at the picture", me(Box::new(move |v, a| v.open(a, i))));
        }
        let (p, n) = (e.path.clone(), e.line);
        o.add("book-open", &format!("Open {}", stem(&e.path)), move |a| a.open_note(&p, n));
        if e.line.is_none() {
            let e = e.clone();
            o.add("hourglass", "Change when it was…", move |a| a.change_time(&e));
        }
        if let (Some(era), None) = (e.era, self.only) {
            o.add("layers", &format!("Only {}", l.eras[era].name), me(Box::new(move |v, a| v.only(a, Some(era)))));
        }
        a.open(o);
    }
    /// Which cards have room, and how the dots and the stretches are stacked.
    fn arrange(&mut self, a: &App, l: &Line, room: f32) {
        let u = a.u;
        let zoom = (self.to_zoom * 50.0).round() as i64;
        let new = (zoom, a.g.w as i32, room as i32, self.only);
        if self.lay_for == new && self.lay.lane.len() == l.entries.len() {
            return;
        }
        self.lay_for = new;
        let gap = 12.0 * u;
        let least = a.m(118.0, 146.0);
        let most = (1..=3).rev().find(|n| room / *n as f32 - gap >= least).unwrap_or(1);
        let s = self.wide(a, self.to_zoom) as f64;
        let from = l.span().0;
        let n = l.entries.len();
        // The first of its stretch and pictures come first, the rest by a fixed kind of luck.
        let mut order: Vec<(i32, u32, usize)> = (0..n)
            .filter(|i| self.shown(l, *i))
            .map(|i| {
                let e = &l.entries[i];
                let first = e.era.is_some() && l.entries[..i].iter().rev().take(60).all(|x| x.era != e.era);
                (-(first as i32 * 3 + matches!(e.src, Some(Src::File(..))) as i32 * 2), crate::paint::seed_of(&e.title), i)
            })
            .collect();
        order.sort();
        let was = std::mem::take(&mut self.lay);
        let mut lay = Lay {
            lane: vec![],
            was: if was.was.len() == n { was.was } else { vec![0; n] },
            stack: vec![0; n],
            row: vec![0; l.eras.len()],
            rows: 0,
            lanes: 0,
            card: (0.0, 0.0),
        };
        // Few things get large cards, many get small ones in more rows.
        for lanes in 1..=most {
            let high = (room / lanes as f32 - gap).min(330.0 * u).max(40.0 * u);
            let cw = (high * 0.92).max(a.m(130.0, 166.0)).min(a.g.w * 0.8);
            let mut taken: Vec<Vec<(f64, f64)>> = vec![vec![]; lanes];
            let mut lane = vec![None; n];
            let mut all = true;
            for (_, _, i) in &order {
                let x = (l.entries[*i].pos - from) * s;
                let (x0, x1) = (x - (cw / 2.0 + 5.0 * u) as f64, x + (cw / 2.0 + 5.0 * u) as f64);
                match (0..lanes).find(|k| taken[*k].iter().all(|t| x1 <= t.0 || x0 >= t.1)) {
                    Some(k) => {
                        taken[k].push((x0, x1));
                        lane[*i] = Some(k as u8);
                    }
                    None => all = false,
                }
            }
            if all || lanes == most {
                (lay.lane, lay.lanes, lay.card) = (lane, lanes, (cw, high));
                break;
            }
        }
        for (was, lane) in lay.was.iter_mut().zip(&lay.lane) {
            *was = lane.unwrap_or(*was);
        }
        let (mut last, mut up) = (f64::MIN, 0);
        for i in 0..n {
            let x = (l.entries[i].pos - from) * s;
            if x - last < 7.0 * u as f64 {
                up += 1;
            } else {
                (last, up) = (x, 0);
            }
            lay.stack[i] = up.min(16);
        }
        let mut ends: Vec<f64> = vec![];
        for (i, e) in l.eras.iter().enumerate() {
            let k = ends.iter().position(|t| *t <= e.from).unwrap_or(ends.len());
            if k == ends.len() {
                ends.push(e.to);
            } else {
                ends[k] = e.to;
            }
            lay.row[i] = k.min(255) as u8;
        }
        lay.rows = ends.len();
        self.lay = lay;
    }

    /* ---------- Drawing ---------- */

    fn draw_card(&self, a: &mut App, l: &Line, i: usize, b: R, k: f32, near: f32) {
        let u = a.u;
        let e = &l.entries[i];
        let c = e.era.map_or(white(0.7), |x| l.eras[x].colour);
        let rad = 13.0 * u;
        let more = (b.w / (190.0 * u)).within(1.0, 1.4);
        let (pad, ys, ts, os) = (11.0 * u * more, a.m(10.5, 12.5) * more, a.m(11.5, 14.5) * more, a.m(10.0, 12.0) * more);
        a.g.save();
        a.g.fade(k);
        if near > 0.01 {
            a.g.shadow(b.moved(0.0, 10.0 * u), 30.0 * u, 0.55 * near);
        }
        a.g.block(b, rad, rgba(20, 25, 36, 1.0));
        let year_ = a.g.words(&l.said(e.at), font(ys).weight(600).digits(), b.w - pad * 2.0);
        let title = a.g.words(&e.title, font(ts).weight(600).lines(2).height(1.2), b.w - pad * 2.0);
        let about = (!e.about.is_empty()).then(|| a.g.words(&e.about, font(os), b.w - pad * 2.0));
        let th = year_.h + title.h + about.as_ref().map_or(0.0, |t| t.h + 1.0 * u) + pad * 1.5;
        if let Some(src) = &e.src
            && b.h - th > 24.0 * u
        {
            let p = r(b.x, b.y, b.w, b.h - th);
            // Its lower corners stay square, where the words begin.
            a.g.clip(p);
            a.art_near(src, Size::Tile, r(p.x, p.y, p.w, p.h + rad), rad, (0.5, 0.42), near);
            a.g.unclip();
        }
        let mut y = b.bottom() - th + pad * 0.65;
        a.g.say(&year_, b.x + pad, y, mix(c, white(1.0), 0.35));
        y += year_.h;
        a.g.say(&title, b.x + pad, y, white(1.0));
        y += title.h + 1.0 * u;
        if let Some(t) = about {
            a.g.say(&t, b.x + pad, y, QUIET);
        }
        a.g.frame(b.grow(-0.5), rad, 1.0, white(0.13 + 0.2 * near));
        a.g.restore();
    }
    fn draw_line(&mut self, a: &mut App, l: &Rc<Line>, cards: f32) {
        let u = a.u;
        let w = a.g.w;
        let area = self.area;
        let axis = self.axis;
        let s = self.wide(a, self.zoom);
        let hot_era = (0..l.eras.len()).find(|i| a.ui.hot(era_key(*i))).or(self.era.filter(|_| a.ui.keys));
        let lit = |e: &Entry| hot_era.is_none_or(|x| e.era == Some(x));
        // The years.
        let size = a.m(11.0, 13.0);
        let least = (a.m(52.0, 84.0) / s) as f64;
        let fine = l.real && l.entries.iter().any(|e| e.at.fine);
        let steps: [f64; 15] = [1.0 / 12.0, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 25.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 5000.0];
        let step = steps.iter().copied().find(|x| *x >= least && (fine || *x >= 1.0)).unwrap_or(10_000.0);
        let first = ((self.mid - (w / 2.0) / s) as f64 / step).floor() as i64;
        let last = ((self.mid + (w / 2.0) / s) as f64 / step).ceil() as i64;
        for n in first..=last {
            let y = n as f64 * step;
            let x = self.x(a, y).round();
            a.g.fill(r(x, axis - 4.0 * u, 1.0, 9.0 * u), white(0.4));
            a.g.fill(r(x, area.y, 1.0, axis - area.y), white(0.035));
            let text = if step < 0.99 && y.rem_euclid(1.0) > 0.001 {
                MONTHS[((y.rem_euclid(1.0) * 12.0).round() as usize).min(11)][..3].to_string()
            } else {
                l.year(y + 0.0001)
            };
            let t = a.g.words(&text, font(size).digits(), 120.0 * u);
            a.g.say(&t, x - t.w / 2.0, axis + 8.0 * u, white(0.55));
        }
        // Stretches of time.
        let (rows, top) = (self.lay.rows, axis + 8.0 * u + size * 1.6);
        let bh = ((self.map.y - 14.0 * u - top) / rows.max(1) as f32 - 4.0 * u).min(a.m(20.0, 25.0));
        let es = a.m(11.0, 13.5).min(bh * 0.7);
        for (i, e) in l.eras.iter().enumerate() {
            let (x0, x1) = (self.x(a, e.from), self.x(a, e.to));
            let key = era_key(i);
            let b = r(x0, top + self.lay.row[i] as f32 * (bh + 4.0 * u), (x1 - x0).max(5.0 * u), bh);
            let on = self.only == Some(i);
            let focus = a.ui.focus == key;
            if (b.right() < -4.0 || b.x > w + 4.0) && !focus {
                continue;
            }
            a.ui.row = 20;
            let seen = r(b.x.max(4.0 * u), b.y, b.right().min(w - 4.0 * u) - b.x.max(4.0 * u), b.h);
            let spot = a.ui.put(&a.g, key, seen, Act::Tell(ERA + i as u32));
            spot.first = false;
            let k = a.ui.ease(key, (hot_era == Some(i) || on) as u8 as f32, 0.16);
            let dim = if self.only.is_some() && !on { 0.28 } else { 0.72 };
            if k > 0.01 && cards > 0.0 {
                let c = e.colour;
                a.g.blend(
                    r(b.x, area.y, b.w, axis - area.y),
                    0.0,
                    (0.0, axis),
                    (0.0, area.y),
                    &[(0.0, [c[0], c[1], c[2], 0.26 * k * cards]), (1.0, [c[0], c[1], c[2], 0.0])],
                );
            }
            let c = mix(e.colour, white(1.0), 0.14 * k);
            a.g.block(b, bh * 0.42, [c[0], c[1], c[2], dim + (1.0 - dim) * k]);
            // Its name stays in sight for as long as any of it is.
            let from = b.x.max(area.x + 10.0 * u) + 9.0 * u;
            let room = b.right() - from - 7.0 * u;
            if room > 24.0 * u && bh > 11.0 * u {
                let t = a.g.words(&e.name, font(es).weight(600), room);
                a.g.say(&t, from, b.cy() - t.h / 2.0, white(if self.only.is_some() && !on { 0.5 } else { 1.0 }));
            }
            a.ring(key, seen, bh * 0.42);
        }
        a.g.fill(r(0.0, axis - 0.75 * u, w, (1.5 * u).max(1.0)), white(0.42));
        // Now.
        if l.real {
            let x = self.x(a, a.this_year());
            if x > 0.0 && x < w {
                a.g.fill(r(x, area.y, (1.5 * u).max(1.0), axis - area.y), accent(0.6));
                let t = a.g.words("Today", font(size).weight(600), 100.0 * u);
                a.g.say(&t, (x + 7.0 * u).min(w - t.w - 8.0 * u), area.y, accent(1.0));
            }
        }
        // Dots, lines and cards.
        let (cw, ch) = self.lay.card;
        let gap = 12.0 * u;
        let floor = axis - 26.0 * u;
        let hover = (0..l.entries.len()).find(|i| a.ui.hot(entry_key(*i)));
        let near = if a.ui.keys { Some(self.at).filter(|_| a.ui.focus == entry_key(self.at)) } else { hover };
        let mut list: Vec<(usize, R, f32, f32)> = vec![];
        a.ui.row = 10;
        for (i, e) in l.entries.iter().enumerate() {
            let x = self.x(a, e.pos);
            let key = entry_key(i);
            let on = near == Some(i);
            let far = cw + 30.0 * u;
            // The one you're on always has its place, even while it's still on its way here.
            let mine = i == self.at || a.ui.focus == key;
            if (x < -far || x > w + far) && !on && !mine {
                continue;
            }
            let shown = self.shown(l, i);
            let light = a.ui.ease(id((key, "lit")), if shown && lit(e) { 1.0 } else { 0.2 }, 0.2);
            let c = e.era.map_or(white(1.0), |x| mix(l.eras[x].colour, white(1.0), 0.2));
            let dot = axis - 7.0 * u - self.lay.stack[i] as f32 * 6.6 * u;
            let near_k = a.ui.ease(id((key, "near")), on as u8 as f32, 0.17);
            a.g.dot(x, dot, (2.7 + 1.6 * near_k) * u, [c[0], c[1], c[2], light]);
            if let Some(to) = e.at.to.filter(|_| near_k > 0.01) {
                let (x0, x1) = (self.x(a, e.at.from), self.x(a, to));
                a.g.block(r(x0, axis - 2.5 * u, (x1 - x0).max(5.0 * u), 5.0 * u), 2.5 * u, [c[0], c[1], c[2], 0.85 * near_k]);
            }
            let lane = self.lay.lane[i];
            let k = a.ui.ease(id((key, "card")), (lane.is_some() && shown) as u8 as f32, 0.24);
            let at = a.ui.ease(id((key, "lane")), lane.unwrap_or(self.lay.was[i]) as f32, 0.28);
            let k = k.max(near_k) * cards;
            let has_picture = e.src.is_some();
            let h = if has_picture { ch } else { (ch * 0.62).max(a.m(74.0, 88.0)).min(ch) };
            let bottom = floor - at * (ch + gap);
            let b = r(x - cw / 2.0, bottom - h, cw, h);
            if lane.is_some() && shown || on {
                let b = if on { r(b.x.within(8.0 * u, (w - cw - 8.0 * u).max(8.0 * u)), b.y, b.w, b.h) } else { b };
                let spot = a.ui.put(&a.g, key, b, Act::Tell(ENTRY + i as u32));
                spot.first = i == self.at;
                spot.alt = act(move |a| {
                    a.with_view::<TimesPage, _>(|v, a| v.options(a, i));
                });
                if k > 0.01 {
                    a.g.fill(r(x - 0.5, bottom, 1.0, (dot - bottom).max(0.0)), [c[0], c[1], c[2], 0.55 * light * k]);
                    list.push((i, b, k * (0.25 + 0.75 * light), near_k));
                }
            } else {
                if shown && cards > 0.5 {
                    let spot = a.ui.put(&a.g, key, r(x - 5.0 * u, dot - 3.4 * u, 10.0 * u, 6.8 * u), Act::Tell(ENTRY + i as u32));
                    spot.mouse_only = !mine;
                    spot.first = i == self.at;
                }
                if k > 0.01 {
                    list.push((i, b, k * light, near_k));
                }
            }
        }
        // The one you're on is in front of all others.
        list.sort_by(|p, q| p.3.total_cmp(&q.3));
        for (i, b, k, near) in list {
            let b = r(b.x, b.y - 5.0 * u * near, b.w, b.h).zoomed(1.0 + 0.09 * near);
            self.draw_card(a, l, i, b, k, near);
            a.ring(entry_key(i), b, 13.0 * u);
        }
    }
    /// The whole of it, very small, and which part you see.
    fn draw_map(&mut self, a: &mut App, l: &Line) {
        let u = a.u;
        let b = self.map;
        let (from, to) = l.span();
        let span = (to - from).max(1.0);
        a.g.block(b, 9.0 * u, white(0.07));
        let n = (b.w / (4.0 * u)).max(1.0) as usize;
        let mut bins = vec![(0u32, INK); n];
        for (i, e) in l.entries.iter().enumerate() {
            if self.shown(l, i) {
                let k = (((e.pos - from) / span) * (n - 1) as f64) as usize;
                let k = k.min(n - 1);
                bins[k].0 += 1;
                bins[k].1 = e.era.map_or(white(0.8), |x| l.eras[x].colour);
            }
        }
        let most = bins.iter().map(|x| x.0).max().unwrap_or(1).max(1) as f32;
        let all = r(b.x.floor(), b.y.floor(), b.w.ceil() + 1.0, b.h.ceil() + 1.0);
        let same: Vec<(u32, [u32; 4])> = bins.iter().map(|x| (x.0, if x.0 > 0 { x.1.map(f32::to_bits) } else { [0; 4] })).collect();
        a.g.resting(id(("times map", same, [b.x, b.y, b.w, b.h, u].map(f32::to_bits))), all, |g| {
            for (i, (k, c)) in bins.iter().enumerate().filter(|x| x.1.0 > 0) {
                let h = (b.h - 8.0 * u) * (0.25 + 0.75 * (*k as f32 / most).sqrt());
                g.block(
                    r(b.x + i as f32 * b.w / n as f32 + 0.5 * u, b.bottom() - 4.0 * u - h, 3.0 * u, h),
                    1.5 * u,
                    [c[0], c[1], c[2], 0.9],
                );
            }
        });
        let half = a.g.w / 2.0 / self.wide(a, self.zoom);
        let at = |y: f32| b.x + ((y as f64 - from) / span) as f32 * b.w;
        let (x0, x1) = (at(self.mid - half).within(b.x, b.right() - 12.0 * u), at(self.mid + half).within(b.x + 12.0 * u, b.right()));
        let f = r(x0, b.y, x1 - x0, b.h);
        if f.w < b.w - 2.0 {
            a.g.block(f, 9.0 * u, white(0.12));
            a.g.frame(f, 9.0 * u, 1.5 * u, white(0.75));
        }
    }
    /// It runs by itself: one thing after the other, large, while the years go by.
    fn draw_run(&mut self, a: &mut App, l: &Line, k: f32) {
        let u = a.u;
        let (w, edge) = (a.g.w, a.edge());
        let Some(e) = l.entries.get(self.at) else { return };
        let top = a.top_y() + 6.0 * u;
        let b = r(edge, top, w - edge * 2.0, self.axis - 44.0 * u - top);
        a.g.save();
        a.g.fade(k);
        let pw = b.w * 0.56;
        let place = r(b.x, b.y, pw, b.h);
        let old = self.was.filter(|w| a.t - w.1 < 0.6).map(|w| w.0);
        for (i, into) in [(old, false), (Some(self.at), true)] {
            let Some(i) = i else { continue };
            let t = if into {
                a.ui.ease_from(id(("times run", i, self.moved.to_bits())), 0.0, 1.0, 0.7)
            } else {
                1.0 - a.ui.since(self.was.map_or(0.0, |w| w.1), 0.0, 0.5)
            };
            if let Some(src) = &l.entries[i].src
                && t > 0.0
            {
                let drift = if a.less { 1.0 } else { 1.0 + 0.02 * ((a.t - self.moved) / STAY).within(0.0, 1.0) as f32 };
                match a.pics.get(src, Size::Whole) {
                    Some(p) => {
                        let s = (place.w / p.w as f32).min(place.h / p.h as f32).min(2.2 * u.max(1.0));
                        let q = r(place.right() - p.w as f32 * s, place.cy() - p.h as f32 * s / 2.0, p.w as f32 * s, p.h as f32 * s)
                            .zoomed(drift);
                        a.g.save();
                        a.g.fade(t);
                        a.g.shadow(q.moved(0.0, 14.0 * u), 44.0 * u, 0.6);
                        a.g.image(&p, q, 14.0 * u, 1.0, (0.5, 0.5));
                        a.g.restore();
                    }
                    None if into => a.ui.moving = true,
                    None => {}
                }
            }
        }
        // The years count along.
        let x = place.right() + 54.0 * u;
        let tw = b.right() - x;
        let there = (self.mid - self.to_mid).abs() * self.wide(a, self.zoom) < 3.0;
        let year_ = if there { l.said(e.at) } else { l.year(self.mid as f64) };
        let big = font((tw * 0.27).min(104.0 * u)).bold().digits().apart(-0.02);
        let yw = a.g.words(&year_, if year_.chars().count() > 9 { font(40.0 * u).bold().lines(2) } else { big }, tw);
        let title = a.g.words(&e.title, font(a.m(19.0, 31.0)).weight(600).lines(4).height(1.18), tw);
        let about = a.g.words(&e.about, font(a.m(13.0, 19.0)).lines(3), tw);
        let era = e.era.map(|i| &l.eras[i]);
        let th = yw.h + 10.0 * u + title.h + 8.0 * u + about.h + if era.is_some() { 54.0 * u } else { 0.0 };
        let mut y = b.cy() - th / 2.0;
        a.g.say(&yw, x, y, white(1.0));
        y += yw.h + 10.0 * u;
        let t = a.ui.since(self.moved, 0.35, 0.6);
        a.g.save();
        a.g.fade(t);
        a.g.shift(0.0, 14.0 * u * (1.0 - glide(t)));
        a.g.say(&title, x, y, white(1.0));
        y += title.h + 8.0 * u;
        a.g.say(&about, x, y, white(0.72));
        y += about.h + 18.0 * u;
        if let Some(era) = era {
            let t = a.g.words(&era.name, font(a.m(12.0, 15.0)).weight(600), tw - 30.0 * u);
            let q = r(x, y, t.w + 28.0 * u, t.h + 12.0 * u);
            a.g.block(q, q.h, era.colour);
            a.g.say(&t, q.x + 14.0 * u, q.cy() - t.h / 2.0, white(1.0));
        }
        a.g.restore();
        a.g.restore();
    }
    fn start_run(&mut self, a: &mut App) {
        if self.line().entries.is_empty() {
            return a.sound(Sound::End);
        }
        self.run = Some(a.t);
        self.era = None;
        if self.at + 1 >= self.line().entries.len() {
            self.at = 0;
        }
        a.sound(Sound::Open);
        let at = self.at;
        self.close_in(a);
        self.go(a, at);
        self.was = None;
    }
    /// Zooms so that a handful of neighbours are in sight.
    fn close_in(&mut self, a: &App) {
        let l = self.line();
        let n = l.entries.len();
        if n == 0 {
            return;
        }
        let (from, to) = (l.entries[self.at.saturating_sub(5).min(n - 1)].pos, l.entries[(self.at + 5).min(n - 1)].pos);
        let span = ((to - from) as f32).max(3.0);
        let (lo, hi) = self.limits(a);
        self.to_zoom = (a.g.w / a.u * 0.8 / span).ln().within(lo, hi);
        self.anchor = None;
    }
    fn stop_run(&mut self, a: &mut App) {
        self.run = None;
        a.sound(Sound::Back);
        self.slow = false;
        let at = self.at;
        self.go(a, at);
    }
}
impl View for TimesPage {
    fn name(&self) -> &'static str {
        "times"
    }
    fn state(&self) -> String {
        let l = self.line();
        let cards = self.lay.lane.iter().flatten().count();
        format!(
            "{} | at {} ({}) | {} cards in {} rows | {} stretches in {} | only {:?} | run {}",
            l.name,
            l.entries.get(self.at).map_or("-", |e| &e.title),
            l.entries.get(self.at).map_or("-".into(), |e| l.said(e.at)),
            cards,
            self.lay.lanes,
            l.eras.len(),
            self.lay.rows,
            self.only.map(|i| l.eras[i].name.clone()),
            self.run.is_some()
        )
    }
    fn changed(&mut self, a: &mut App) {
        let was = self.line();
        let title = was.entries.get(self.at).map(|e| (e.title.clone(), e.path.clone()));
        self.line = a.time_lines().into_iter().find(|l| l.id == was.id).or(self.line.take());
        self.lay_for = (i64::MIN, 0, 0, None);
        let l = self.line();
        // Something new, or what you were on.
        let new = l
            .entries
            .iter()
            .position(|e| !was.entries.iter().any(|o| o.title == e.title))
            .filter(|_| l.entries.len() == was.entries.len() + 1 && self.begun);
        let at = new
            .or_else(|| title.and_then(|t| l.entries.iter().position(|e| (e.title.clone(), e.path.clone()) == t)))
            .unwrap_or(self.at.min(l.entries.len().saturating_sub(1)));
        if self.only.is_some_and(|o| o >= l.eras.len()) {
            self.only = None;
        }
        self.era = None;
        // What's new has to be in sight.
        if let Some(e) = new.map(|i| &l.entries[i])
            && self.x(a, e.pos).within(0.0, a.g.w) != self.x(a, e.pos)
        {
            let (from, to) = l.span();
            self.fit(a, from, to);
        }
        if new.is_some() || l.entries.get(at).map(|e| e.pos) != was.entries.get(self.at).map(|e| e.pos) {
            self.go(a, at);
        }
        self.at = at;
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        self.stage.clone()
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.42, ..PAGE_LOOK }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        if self.run.is_some() {
            return vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Another one"), (Cap::Open, "Look closer"), (Cap::Back, "Stop")];
        }
        let mut l = vec![
            (Cap::Open, if self.era.is_some() { "Only this" } else { "Open" }),
            (Cap::Text("←"), ""),
            (Cap::Text("→"), "Through time"),
            (Cap::Text("PgUp"), ""),
            (Cap::Text("PgDn"), "Zoom"),
            (Cap::Text("Space"), "Let it run"),
            (Cap::Options, "Options"),
        ];
        l.push((Cap::Back, if self.only.is_some() { "Everything" } else { "Back" }));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let Some(l) = self.line.clone() else {
            let y = a.page_head("Timeline", "", vec![(Some("plus"), "New event".into(), act(|a| a.choose_kind(None)))]);
            let t = a.g.words(
                "Nothing has a year yet. Give an event in your world one, or begin four lines of a note with a year.",
                font(a.m(15.0, 20.0)).lines(4),
                (w - a.edge() * 2.0).min(620.0 * u),
            );
            a.g.say(&t, a.edge(), y + 10.0 * u, QUIET);
            a.ui.fallback = id("page back");
            if a.top_view_is_drawn() {
                a.draw_hints(&[(Cap::Back, "Back")]);
            }
            return;
        };
        if !std::mem::replace(&mut self.begun, true) {
            let (from, to) = l.span();
            self.fit(a, from, to);
            self.mid = self.to_mid;
            self.zoom = self.to_zoom - 0.3;
            self.gm.stand(self.mid);
            self.gz.stand(self.zoom);
            self.edits = a.edits;
            self.moved = a.t;
            a.ui.want = Some(if l.entries.is_empty() { era_key(0) } else { entry_key(self.at) });
        }
        // Where the focus went by itself.
        if a.ui.keys && self.run.is_none() {
            if let Some(i) = (0..l.eras.len()).find(|i| a.ui.focus == era_key(*i)) {
                self.era = Some(i);
            } else if a.ui.focus == entry_key(self.at) {
                self.era = None;
            }
        }
        // On its way.
        let secs = if self.slow { 1.5 } else { 0.42 };
        if self.throw.abs() > 6.0 && self.doing.is_none() {
            let s = self.wide(a, self.zoom);
            self.mid -= self.throw * a.ui.dt / s;
            self.throw *= (-3.6 * a.ui.dt).exp();
            self.to_mid = self.mid;
            self.gm.stand(self.mid);
            a.ui.moving = true;
        }
        let (from, to) = l.span();
        self.to_mid = self.to_mid.within(from as f32, to.max(from + 1.0) as f32);
        self.gz.step(&mut self.zoom, self.to_zoom, secs, &mut a.ui);
        match self.anchor {
            Some((y, off)) if self.zoom != self.to_zoom => {
                self.mid = y - off / self.wide(a, self.zoom);
                self.gm.stand(self.mid);
            }
            _ => {
                self.anchor = None;
                self.gm.step(&mut self.mid, self.to_mid, secs, &mut a.ui);
            }
        }
        // By itself.
        if let Some(since) = self.run
            && a.top_view_is_drawn()
        {
            let next = since + STAY;
            if a.t >= next {
                let l2 = l.clone();
                match (self.at + 1..l2.entries.len()).find(|i| self.shown(&l2, *i)) {
                    Some(i) => {
                        self.run = Some(a.t);
                        self.was = Some((self.at, a.t));
                        self.at = i;
                        self.close_in(a);
                        let was = self.was;
                        self.go(a, i);
                        self.was = was;
                    }
                    None => self.stop_run(a),
                }
            } else {
                a.ui.wake_at(next);
            }
        }
        // The picture of what you're on fills the background, once you rest on it.
        let rest = self.moved + 0.3;
        if a.t >= rest {
            if let Some(src) = l.entries.get(self.at).and_then(|e| e.src.clone())
                && self.stage.as_ref() != Some(&src)
            {
                self.stage = Some(src);
                a.ui.moving = true;
            }
        } else {
            a.ui.wake_at(rest);
        }

        let run = a.ui.ease(id("times run"), self.run.is_some() as u8 as f32, 0.5);
        let era = self.era.filter(|_| a.ui.keys).or((0..l.eras.len()).find(|i| a.ui.hot(era_key(*i)))).or(self.only);
        let (title, about) = match era {
            Some(i) => {
                let e = &l.eras[i];
                let mut about = l.said(When { from: e.from, to: Some(e.to), fine: false });
                if !e.about.is_empty() {
                    about += &format!(", {}", e.about);
                }
                if self.only.is_some() { (e.name.clone(), about) } else { (l.name.clone(), format!("{}, {about}", e.name)) }
            }
            None => (l.name.clone(), l.about()),
        };
        // One stretch needs the room for its own name.
        let name = |t: &str| if self.only.is_some() { String::new() } else { t.to_string() };
        let mut buttons = vec![];
        if a.time_lines().len() > 1 {
            buttons.push((Some("layers"), String::new(), Act::Tell(LINES)));
        }
        if l.entries.len() > 1 {
            buttons.push((Some("play"), name("Let it run"), Act::Tell(RUN)));
        }
        if l.entries.len() >= 4 {
            buttons.push((Some("list-ordered"), name("Put them in order"), Act::Tell(ORDER)));
        }
        buttons.push((Some("plus"), "Add…".into(), Act::Tell(ADD)));
        a.g.save();
        a.g.fade(1.0 - run);
        let off = a.ui.off;
        a.ui.off = off || self.run.is_some();
        let y = a.page_head(&title, &about, buttons);
        a.ui.off = off;
        a.g.restore();
        a.ui.fallback = if self.run.is_some() { entry_key(self.at) } else { id("page back") };

        let edge = a.edge();
        let foot = 66.0 * u;
        let zb = a.m(26.0, 32.0);
        let mh = a.m(26.0, 32.0);
        self.map = r(edge, h - foot - mh, w - edge * 2.0 - (zb + 7.0 * u) * 3.0 - 8.0 * u, mh);
        let line_h = a.m(20.0, 25.0) + 4.0 * u;
        let least = a.m(130.0, 160.0);
        let years = a.m(11.0, 13.0) * 1.6 + 8.0 * u;
        let most = (self.map.y - 14.0 * u - years - y - 26.0 * u - least).max(line_h);
        let below = (self.lay.rows.max(!l.eras.is_empty() as usize) as f32 * line_h).min(most);
        self.axis = self.map.y - 14.0 * u - below - years;
        self.area = r(0.0, y - 8.0 * u, w, self.axis - y);
        self.arrange(a, &l, self.axis - 26.0 * u - y);
        self.draw_line(a, &l, 1.0 - run);
        self.draw_map(a, &l);
        for (i, (icon, n)) in [("minus", OUT), ("maximize-2", FIT), ("plus", IN)].into_iter().enumerate() {
            let key = id(("times zoom", i));
            a.ui.row = 30;
            a.small(
                key,
                r(self.map.right() + 8.0 * u + (zb + 7.0 * u) * i as f32 + 7.0 * u, self.map.cy() - zb / 2.0, zb, zb),
                "",
                Some(icon),
                false,
                Act::Tell(n),
            );
            if let Some(s) = a.ui.spot_mut(key) {
                s.mouse_only = true;
            }
        }
        if run > 0.005 {
            self.draw_run(a, &l, run);
        }
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let l = self.line();
        match n {
            LINES => a.choose_line(),
            RUN => self.start_run(a),
            ORDER => a.open_order(&l),
            ADD => {
                let at = l.entries.get(self.at).filter(|_| a.ui.keys).map_or(self.mid as f64, |e| e.pos);
                a.add_time(&l, Some(at.round()));
            }
            FIT => {
                let (from, to) = l.span();
                self.slow = false;
                self.fit(a, from, to);
                a.sound(Sound::Move);
            }
            OUT => self.zoom_by(a, -0.5, Some(a.g.w / 2.0)),
            IN => self.zoom_by(a, 0.5, Some(a.g.w / 2.0)),
            n if n >= ERA => {
                let i = (n - ERA) as usize;
                self.only(a, Some(i).filter(|i| self.only != Some(*i)));
            }
            n if n >= ENTRY => {
                let i = (n - ENTRY) as usize;
                // A dot first shows its card.
                if self.lay.lane.get(i).copied().flatten().is_none() && self.at != i {
                    a.sound(Sound::Move);
                    self.go(a, i);
                } else {
                    self.open(a, i);
                }
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.line.is_none() || !p.plain() {
            return false;
        }
        self.again = if p.again { self.again + 1 } else { 0 };
        if self.run.is_some() {
            match p.key {
                Key::Left | Key::Right => {
                    self.run = Some(a.t);
                    self.step(a, if p.key == Key::Left { -1 } else { 1 });
                    self.close_in(a);
                    let at = self.at;
                    let was = self.was;
                    self.go(a, at);
                    self.was = was;
                }
                Key::Enter => {
                    self.stop_run(a);
                    let at = self.at;
                    self.open(a, at);
                }
                _ => self.stop_run(a),
            }
            return true;
        }
        let on_entry = a.ui.focus == entry_key(self.at) || a.ui.focus == 0;
        match p.key {
            Key::Left | Key::Right if on_entry => self.step(a, if p.key == Key::Left { -1 } else { 1 }),
            Key::Left | Key::Right if self.era.is_some() && a.ui.focus == era_key(self.era.unwrap()) => {
                let to = self.era.unwrap() as i32 + if p.key == Key::Left { -1 } else { 1 };
                if to < 0 || to as usize >= self.line().eras.len() {
                    a.sound(Sound::End);
                } else {
                    a.sound(Sound::Move);
                    self.go_era(a, to as usize);
                }
            }
            Key::Down if on_entry && !self.line().eras.is_empty() => {
                // To the stretch it's in, or the nearest one.
                let l = self.line();
                let i = l.entries.get(self.at).map_or(0, |e| {
                    let far =
                        |x: &Era| if x.from <= e.pos && e.pos <= x.to { 0.0 } else { (x.from - e.pos).abs().min((x.to - e.pos).abs()) };
                    e.era.unwrap_or_else(|| (0..l.eras.len()).min_by(|p, q| far(&l.eras[*p]).total_cmp(&far(&l.eras[*q]))).unwrap_or(0))
                });
                a.sound(Sound::Move);
                self.go_era(a, i);
            }
            Key::Down if self.era.is_some() => a.sound(Sound::End),
            Key::Up if self.era.is_some() && !self.line().entries.is_empty() => {
                a.sound(Sound::Move);
                let l = self.line();
                let era = self.era.unwrap();
                let i = if l.entries[self.at].era == Some(era) {
                    self.at
                } else {
                    l.entries.iter().position(|e| e.era == Some(era)).unwrap_or(self.at)
                };
                self.go(a, i);
            }
            Key::Home | Key::End => {
                let l = self.line();
                let mut all = (0..l.entries.len()).filter(|i| self.shown(&l, *i));
                if let Some(i) = if p.key == Key::Home { all.next() } else { all.next_back() } {
                    a.sound(Sound::Section);
                    self.go(a, i);
                }
            }
            Key::PageUp | Key::Char('-' | '−') => self.zoom_by(a, -0.45, None),
            Key::PageDown | Key::Char('+' | '=') => self.zoom_by(a, 0.45, None),
            Key::Space => self.start_run(a),
            Key::Char('n') => self.press(a, ADD),
            Key::Char('o') if on_entry && self.era.is_none() => {
                let at = self.at;
                self.options(a, at);
            }
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if self.run.is_some() {
            return;
        }
        if dx.abs() > dy.abs() {
            self.to_mid += dx * 120.0 * a.u / self.wide(a, self.to_zoom);
            self.anchor = None;
            self.throw = 0.0;
            self.slow = false;
        } else {
            let x = a.ui.mouse().0;
            self.zoom_by(a, -dy * 0.28, Some(x));
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                if self.run.is_some() {
                    self.run = Some(a.t);
                    self.step(a, 1);
                    return true;
                }
                self.throw = 0.0;
                if self.map.grow(6.0 * a.u).has(x, y) {
                    self.doing = Some(Doing::Map);
                    self.look_at(a, x);
                    return true;
                }
                if self.line.is_none() || y < self.area.y || y > self.map.y {
                    return false;
                }
                let spot = a.ui.under(x, y).map_or(0, |s| s.id);
                if spot != 0 {
                    a.ui.set(spot);
                }
                self.doing = Some(Doing::Pull { x, mid: self.mid, spot, moved: false, last: (a.t, x), speed: 0.0 });
                true
            }
            Mouse::Move(x, _) => match &mut self.doing {
                None => false,
                Some(Doing::Map) => {
                    self.look_at(a, x);
                    true
                }
                Some(Doing::Pull { x: from, mid, moved, last, speed, .. }) => {
                    if !*moved && (x - *from).abs() > 5.0 * a.dpi {
                        *moved = true;
                        *from = x;
                        *mid = self.mid;
                    }
                    let dt = (a.t - last.0) as f32;
                    if dt > 0.004 {
                        let now = (x - last.1) / dt;
                        *speed = *speed * 0.4 + now * 0.6;
                        *last = (a.t, x);
                    }
                    if *moved {
                        let to = *mid - (x - *from) / (self.zoom.exp() * a.u);
                        self.mid = to;
                        self.to_mid = to;
                        self.anchor = None;
                        self.gm.stand(to);
                        a.ui.moving = true;
                    }
                    true
                }
            },
            Mouse::Up(..) => match self.doing.take() {
                None => false,
                Some(Doing::Map) => true,
                Some(Doing::Pull { spot, moved, last, speed, .. }) => {
                    if moved {
                        self.throw = if a.t - last.0 < 0.07 && !a.ui.calm { speed.within(-6000.0, 6000.0) } else { 0.0 };
                        a.ui.moving = true;
                    } else if let Some(s) = a.ui.spot(spot).cloned() {
                        match s.act {
                            Act::Tell(n) => self.press(a, n),
                            act => a.run(act, s.layer),
                        }
                    }
                    true
                }
            },
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.run.is_some() {
            self.stop_run(a);
            return true;
        }
        if self.only.is_some() {
            self.only(a, None);
            return true;
        }
        false
    }
}
impl TimesPage {
    /// Goes to a place on the small one below.
    fn look_at(&mut self, a: &mut App, x: f32) {
        let l = self.line();
        let (from, to) = l.span();
        self.to_mid = (from + (to - from) * ((x - self.map.x) / self.map.w).within(0.0, 1.0) as f64) as f32;
        self.anchor = None;
        self.slow = false;
        a.ui.moving = true;
    }
}
