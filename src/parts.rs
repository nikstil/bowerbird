//! Parts that several pages share: sliders, rows that are wider than the window, and cards with a picture.
use crate::base::Within;
use crate::{app::*, gfx::*, pics::*, ui::*};

/// A slider on a page: where its track is and what it's set to.
struct Track {
    key: u64,
    b: R,
    value: f32,
    /// How far one press goes.
    step: f32,
}
/// All sliders of a page. The mouse can pull them, left and right move the one you're on.
#[derive(Default)]
pub struct Sliders {
    list: Vec<Track>,
    held: Option<u64>,
}
/// What a slider looks like.
pub struct Slide<'a> {
    pub label: &'a str,
    /// Its value as words, at the right.
    pub said: &'a str,
    /// From 0 to 1.
    pub value: f32,
    pub step: f32,
    /// What it means at the left and at the right end.
    pub ends: Option<(&'a str, &'a str)>,
    /// Where it is when nothing was changed: it's filled from there.
    pub zero: f32,
    pub act: Act,
}
impl Default for Slide<'_> {
    fn default() -> Self {
        Slide { label: "", said: "", value: 0.0, step: 0.05, ends: None, zero: 0.0, act: Act::None }
    }
}
/// How high a slider is.
pub fn slider_height(a: &App, ends: bool) -> f32 {
    let t = a.m(13.0, 16.5) * 1.35;
    t + a.m(24.0, 30.0) + if ends { a.m(11.5, 13.5) * 1.35 } else { 0.0 }
}
impl Sliders {
    /// Call it before they're drawn again.
    pub fn begin(&mut self) {
        self.list.clear();
    }
    pub fn draw(&mut self, a: &mut App, key: u64, (x, y, w): (f32, f32, f32), s: Slide) {
        let (u, t, small) = (a.u, font(a.m(13.0, 16.5)).label().weight(550), font(a.m(11.5, 13.5)));
        let line = t.size * 1.35;
        let high = slider_height(a, s.ends.is_some());
        let track = r(x, y + line + a.m(24.0, 30.0) / 2.0 - a.m(3.0, 4.0), w, a.m(6.0, 8.0));
        a.ui.put(&a.g, key, r(x - 10.0 * u, y - 6.0 * u, w + 20.0 * u, high + 10.0 * u), s.act);
        let hot = a.ui.hot(key) || a.ui.is(key) && a.ui.keys && !a.ui.off || self.held == Some(key);
        let k = a.ui.ease(key ^ 3, hot as u8 as f32, 0.15);
        let said = a.g.wide(s.said, t);
        a.g.text(s.label, x, y, t, w - said - 12.0 * u, white(0.86 + 0.14 * k));
        a.g.text(s.said, x, y, t.digits().right(), w, mix(QUIET, white(1.0), k));
        let grown = track.grow(1.5 * k * u);
        a.g.block(grown, grown.h, white(0.14 + 0.06 * k));
        let (from, to) = (s.zero.within(0.0, 1.0) * w, s.value.within(0.0, 1.0) * w);
        let (l, h) = (from.min(to), from.max(to));
        if h - l > 0.5 {
            a.g.block(r(grown.x + l, grown.y, (h - l + 3.0 * k * u).max(grown.h), grown.h), grown.h, mix(accent(0.72), accent(1.0), k));
        }
        if s.zero > 0.0 {
            a.g.block(r(x + from - a.px(), track.y - 4.0 * u, 2.0 * a.px(), track.h + 8.0 * u), 0.0, white(0.35));
        }
        let knob = a.m(6.0, 8.0) * (1.0 + 0.35 * k);
        a.g.dot(x + to, track.cy(), knob, accent(1.0));
        if let Some((low, high)) = s.ends {
            let ty = track.bottom() + a.m(9.0, 11.0);
            a.g.text(low, x, ty, small, w * 0.5, QUIET);
            a.g.text(high, x, ty, small.right(), w, QUIET);
        }
        a.ring(key, r(x - 10.0 * u, y - 6.0 * u, w + 20.0 * u, high + 10.0 * u), 12.0 * u);
        self.list.push(Track { key, b: track, value: s.value, step: s.step });
    }
    /// The mouse on one of them: which one, and what it should be now.
    pub fn mouse(&mut self, a: &mut App, m: Mouse) -> Option<(u64, f32)> {
        let to = |t: &Track, x: f32| ((x - t.b.x) / t.b.w.max(1.0)).within(0.0, 1.0);
        match m {
            Mouse::Down(x, y) => {
                let under = a.ui.under(x, y)?.id;
                let t = self.list.iter().find(|t| t.key == under)?;
                self.held = Some(under);
                let v = to(t, x);
                a.ui.set(under);
                Some((under, v))
            }
            Mouse::Move(x, _) => {
                let t = self.list.iter().find(|t| Some(t.key) == self.held)?;
                Some((t.key, to(t, x)))
            }
            // Letting go still belongs to it. Otherwise it would also press the button that's under it.
            Mouse::Up(x, _) => {
                let held = self.held.take()?;
                let t = self.list.iter().find(|t| t.key == held)?;
                Some((held, to(t, x)))
            }
        }
    }
    pub fn holds(&self) -> bool {
        self.held.is_some()
    }
    /// Left and right, or L2 and R2, on the one you're on.
    pub fn key(&self, a: &App, p: Press) -> Option<(u64, f32)> {
        let t = self.list.iter().find(|t| t.key == a.ui.focus)?;
        let by = match p.key {
            Key::Left => -t.step,
            Key::Right => t.step,
            Key::PageUp => -t.step * 4.0,
            Key::PageDown => t.step * 4.0,
            _ => return None,
        };
        let by = if p.shift { by / 5.0 } else { by };
        Some((t.key, (t.value + by).within(0.0, 1.0)))
    }
    /// The wheel over one of them.
    pub fn wheel(&self, a: &App, dy: f32) -> Option<(u64, f32)> {
        let (x, y) = a.ui.mouse();
        let under = a.ui.under(x, y)?.id;
        let t = self.list.iter().find(|t| t.key == under)?;
        Some((t.key, (t.value - dy.signum() * t.step).within(0.0, 1.0)))
    }
}

/// A row that's wider than the page. It follows what you're on.
#[derive(Default)]
pub struct Rail {
    pub scroll: Scroll,
    last: u64,
    cells: Vec<(u64, f32, f32)>,
    b: R,
    seen: Option<R>,
}
impl Rail {
    /// Begins the row in this place and returns how far it has scrolled. all: how wide everything in it is.
    pub fn begin(&mut self, a: &mut App, b: R, all: f32) -> f32 {
        let u = a.u;
        if a.ui.focus != self.last {
            self.last = a.ui.focus;
            if a.ui.keys
                && let Some(c) = self.cells.iter().find(|c| c.0 == self.last)
            {
                self.scroll.max = f32::MAX;
                self.scroll.show(c.1, c.2, b.w, 90.0 * u, 90.0 * u);
            }
        }
        self.cells.clear();
        self.b = b;
        let at = self.scroll.step(&mut a.ui, all - b.w);
        let edge = 26.0 * u;
        let out = r(b.x - edge, b.y - 14.0 * u, b.w + edge * 2.0, b.h + 28.0 * u);
        a.g.soft_clip(out, [edge, 0.0, edge, 0.0]);
        self.seen = a.ui.seen;
        a.ui.seen = Some(match self.seen {
            Some(s) => {
                let (x, y) = (out.x.max(s.x), out.y.max(s.y));
                r(x, y, (out.right().min(s.right()) - x).max(0.0), (out.bottom().min(s.bottom()) - y).max(0.0))
            }
            None => out,
        });
        at
    }
    /// Remembers where something is, counted from the beginning of the row.
    pub fn at(&mut self, key: u64, from: f32, to: f32) {
        self.cells.push((key, from, to));
    }
    pub fn end(&mut self, a: &mut App) {
        a.ui.seen = self.seen;
        a.g.unsoft();
    }
    /// The wheel moves it when the mouse is over it and there's more to see.
    pub fn wheel(&mut self, a: &App, d: f32) -> bool {
        let (x, y) = a.ui.mouse();
        if self.scroll.max < 1.0 || !self.b.has(x, y) {
            return false;
        }
        self.scroll.by(d * 160.0 * a.u);
        true
    }
}

impl App {
    /// A card that's all picture, with its name at the bottom. on: it's the one that plays or that's chosen.
    pub fn picture_card(&mut self, key: u64, b: R, src: &Src, (title, line): (&str, &str), on: bool, act: Act) {
        let u = self.u;
        self.ui.put(&self.g, key, b, act);
        let (hot, on_) = ((self.ui.hot(key) || self.ui.lit(key)) as u8 as f32, on as u8 as f32);
        let k = self.ui.ease(key ^ 3, hot, 0.18);
        let on_ = self.ui.ease(key ^ 5, on_, 0.2);
        let rad = 14.0 * u;
        let b2 = b.grow(3.0 * u * k);
        self.art_near(src, Size::Card, b2, rad, (0.5, 0.5), k);
        self.g.blend(
            b2,
            rad,
            (0.0, b2.y + b2.h * 0.25),
            (0.0, b2.bottom()),
            &[(0.0, rgba(6, 9, 15, 0.0)), (0.55, rgba(6, 9, 15, 0.55)), (1.0, rgba(6, 9, 15, 0.88))],
        );
        let t = font(self.m(13.5, 17.0)).weight(600);
        let small = font(self.m(11.5, 13.5));
        let mut y = b2.bottom() - 11.0 * u;
        if !line.is_empty() {
            y -= small.size * 1.35;
            self.g.text(line, b2.x + 14.0 * u, y, small, b2.w - 28.0 * u, white(0.7));
        }
        y -= t.size * 1.3;
        let bars = if on { t.size * 1.5 } else { 0.0 };
        self.g.text(title, b2.x + 14.0 * u, y, t, b2.w - 28.0 * u - bars, white(1.0));
        if on_ > 0.01 {
            self.g.frame(b2.grow(-1.0 * self.px()), rad, 2.0 * self.px(), accent(0.9 * on_));
        }
        self.ring(key, b2, rad);
    }
    /// Three small bars that dance: something plays here. (x, y): the bottom at the right.
    pub fn dancing(&mut self, x: f32, y: f32, size: f32, c: Colour) {
        let w = size * 0.2;
        for i in 0..3 {
            let k = if self.less { 0.6 } else { 0.35 + 0.65 * (self.t as f32 * (5.1 + 1.7 * i as f32) + i as f32 * 2.1).sin().abs() };
            let h = size * k;
            self.g.block(r(x - size + i as f32 * w * 1.9, y - h, w, h), w / 2.0, c);
        }
        if !self.less {
            self.ui.wake_at(self.t + 1.0 / 30.0);
        }
    }
}

/// A column that scrolls inside a panel. It follows what you're on.
#[derive(Default)]
pub struct Column {
    pub scroll: Scroll,
    last: u64,
    cells: Vec<(u64, f32, f32)>,
    b: R,
    high: f32,
    top: f32,
}
impl Column {
    /// Begins the column in this place. Returns where its first thing goes.
    pub fn begin(&mut self, a: &mut App, b: R) -> f32 {
        let u = a.u;
        if a.ui.focus != self.last {
            self.last = a.ui.focus;
            // Where it stood in the last picture, for whatever didn't say so itself.
            let stood = || {
                let s = a.ui.spot(self.last).filter(|s| s.layer == a.ui.top && s.seen.is_some())?;
                Some((s.r.y - self.top, s.r.bottom() - self.top))
            };
            if a.ui.keys
                && let Some((from, to)) = self.cells.iter().find(|c| c.0 == self.last).map(|c| (c.1, c.2)).or_else(stood)
            {
                self.scroll.max = f32::MAX;
                self.scroll.show(from, to, b.h, 40.0 * u, 40.0 * u);
            }
        }
        self.cells.clear();
        self.b = b;
        let off = self.scroll.step(&mut a.ui, self.high - b.h);
        let edge = 12.0 * u;
        let out = r(b.x - edge, b.y - edge, b.w + edge * 2.0, b.h + edge);
        // It fades at the bottom only while there's more to come.
        a.g.soft_clip(out, [0.0, edge, 0.0, (self.scroll.max - off).within(0.0, 40.0 * u)]);
        a.ui.seen = Some(r(out.x, b.y - 2.0 * u, out.w, b.h + 2.0 * u));
        self.top = b.y - off;
        self.top
    }
    /// Remembers where something is on the screen, so it can be brought into view.
    pub fn at(&mut self, key: u64, from: f32, to: f32) {
        self.cells.push((key, from - self.top, to - self.top));
    }
    /// bottom: where its last thing ends.
    pub fn end(&mut self, a: &mut App, bottom: f32) {
        let high = bottom - self.top + 18.0 * a.u;
        if (high - self.high).abs() > 0.5 {
            self.high = high;
            a.ui.moving = true;
        }
        a.ui.seen = None;
        a.g.unsoft();
    }
    pub fn wheel(&mut self, a: &App, dy: f32) {
        self.scroll.by(dy * 120.0 * a.u);
    }
    pub fn to_top(&mut self) {
        self.scroll = Scroll::default();
    }
}
impl App {
    /// How far something leans towards the mouse: from -1 to 1 both ways.
    pub fn leans(&mut self, key: u64, b: R) -> (f32, f32) {
        let on = self.s.style.tilt
            && !self.less
            && !self.ui.calm
            && !self.ui.off
            && !self.ui.keys
            && self.ui.mouse_in
            && self.dragging.is_none()
            && self.ui.hot(key);
        let (mx, my) = if on { self.ui.mouse() } else { (0.0, 0.0) };
        let to =
            if on { (((mx - b.cx()) / b.w * 2.0).within(-1.0, 1.0), ((my - b.cy()) / b.h * 2.0).within(-1.0, 1.0)) } else { (0.0, 0.0) };
        (self.ui.ease(key ^ 0x51, to.0, 0.22), self.ui.ease(key ^ 0x53, to.1, 0.22))
    }
    /// A line with a switch at its end. Returns how high it is.
    pub fn switch_row(&mut self, key: u64, (x, y, w): (f32, f32, f32), icon: Option<&'static str>, label: &str, on: bool, act: Act) -> f32 {
        let (u, size) = (self.u, self.m(13.5, 17.0));
        let h = self.m(38.0, 48.0);
        let b = r(x, y, w, h);
        self.ui.put(&self.g, key, b, act);
        let hot = self.ui.hot(key) || self.ui.lit(key);
        let k = self.ui.ease(key ^ 3, hot as u8 as f32, 0.15);
        let on = self.ui.ease(key ^ 5, on as u8 as f32, 0.18);
        self.g.block(b, 12.0 * u, white(0.05 + 0.07 * k));
        let mut tx = b.x + 14.0 * u;
        if let Some(i) = icon {
            let s = size * 1.15;
            self.g.icon(i, tx, b.cy() - s / 2.0, s, 1.9, white(0.8 + 0.2 * k));
            tx += s + 11.0 * u;
        }
        let (tw, th) = (self.m(34.0, 44.0), self.m(19.0, 25.0));
        let t = self.g.words(label, font(size).weight(500), b.right() - tx - tw - 26.0 * u);
        self.g.say(&t, tx, b.cy() - t.h / 2.0, white(0.9 + 0.1 * k));
        let track = r(b.right() - tw - 13.0 * u, b.cy() - th / 2.0, tw, th);
        self.g.pill_shape(track, mix(white(0.18), accent(0.95), on));
        self.g.dot(track.x + th / 2.0 + (tw - th) * on, track.cy(), th * 0.36, mix(white(1.0), on_accent(), on));
        self.ring(key, b, 12.0 * u);
        h
    }
    /// A small heading inside a panel. Returns how high it is.
    pub fn small_head(&mut self, text: &str, (x, y, w): (f32, f32, f32)) -> f32 {
        let t = font(self.m(12.5, 15.5)).label().weight(600);
        self.g.text(text, x, y, t, w, QUIET);
        t.size * 1.35 + 9.0 * self.u
    }
}
