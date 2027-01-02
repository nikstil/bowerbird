//! What's focused, what's under the pointer, and everything that glides. Whatever is drawn as a button also leaves a Spot here.
use crate::base::{Quick, QuickMap, Within};
use crate::{
    app::App,
    gfx::{Gfx, R},
};
use std::{
    hash::{Hash, Hasher},
    rc::Rc,
    sync::LazyLock,
};

/// A name for something on the screen, the same in every frame. Not for anything that's kept on the disk: see `kept_id`.
pub fn id(of: impl Hash) -> u64 {
    let mut h = Quick::default();
    of.hash(&mut h);
    h.finish() | 1
}
/// The same number for the same thing in every version of the app, for what's kept under it on the disk.
pub fn kept_id(of: impl Hash) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    of.hash(&mut h);
    h.finish() | 1
}

/// What happens when something is pressed.
#[derive(Clone, Default)]
pub enum Act {
    #[default]
    None,
    Run(Rc<dyn Fn(&mut App)>),
    /// The view it belongs to deals with it.
    Tell(u32),
}
pub fn act(f: impl Fn(&mut App) + 'static) -> Act {
    Act::Run(Rc::new(f))
}
impl Act {
    pub fn some(&self) -> bool {
        !matches!(self, Act::None)
    }
}

#[derive(Clone)]
pub struct Spot {
    pub id: u64,
    pub r: R,
    pub row: u32,
    pub layer: u32,
    pub act: Act,
    pub alt: Act,
    /// Where you land when you come from another row.
    pub first: bool,
    /// Keys pass it by.
    pub mouse_only: bool,
    /// The part of the screen it's visible in.
    pub seen: Option<R>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Enter,
    Esc,
    Tab,
    Space,
    Back,
    Delete,
    F(u8),
    Char(char),
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Press {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// It's being held down.
    pub again: bool,
    pub pad: bool,
}
impl Press {
    pub fn of(key: Key) -> Press {
        Press { key, ctrl: false, shift: false, alt: false, again: false, pad: false }
    }
    pub fn plain(&self) -> bool {
        !self.ctrl && !self.alt
    }
}

/* ---------- Gliding ---------- */

fn bezier(x1: f32, y1: f32, x2: f32, y2: f32) -> [f32; 65] {
    let at = |a: f32, b: f32, t: f32| 3.0 * (1.0 - t).powi(2) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t;
    std::array::from_fn(|i| {
        let x = i as f32 / 64.0;
        let (mut lo, mut hi) = (0.0, 1.0);
        for _ in 0..24 {
            let m = (lo + hi) / 2.0;
            if at(x1, x2, m) < x { lo = m } else { hi = m }
        }
        if i == 0 {
            0.0
        } else if i == 64 {
            1.0
        } else {
            at(y1, y2, (lo + hi) / 2.0)
        }
    })
}
static CURVES: LazyLock<[[f32; 65]; 3]> =
    LazyLock::new(|| [bezier(0.2, 0.8, 0.2, 1.0), bezier(0.25, 0.1, 0.25, 1.0), bezier(0.42, 0.0, 1.0, 1.0)]);
fn curve(k: usize, t: f32) -> f32 {
    let x = t.within(0.0, 1.0) * 64.0;
    let i = (x as usize).min(63);
    let c = &CURVES[k];
    c[i] + (c[i + 1] - c[i]) * (x - i as f32)
}
/// Fast at first, then settling softly.
pub fn glide(t: f32) -> f32 {
    curve(0, t)
}
/// Starts gently, is quick in the middle and settles softly: for large things that travel far.
pub fn spring(x: f32) -> f32 {
    let at = |x: f32| 1.0 - (1.0 + 9.0 * x) * (-9.0 * x).exp();
    at(x.within(0.0, 1.0)) / at(1.0)
}
pub fn smooth(t: f32) -> f32 {
    curve(1, t)
}
pub fn ease_in(t: f32) -> f32 {
    curve(2, t)
}

/// Something on its way: a spring that never swings past where it's going. Sent somewhere else halfway, it keeps its speed, so nothing jerks.
#[derive(Clone, Copy, Default, Debug)]
pub struct Way {
    pub to: f32,
    /// How far it still had to go when it was sent, and how its speed adds to that.
    far: f32,
    push: f32,
    /// How strongly it's pulled.
    pull: f32,
    start: f64,
    least: f32,
    most: f32,
}
impl Way {
    /// Standing still.
    pub fn at(x: f32) -> Way {
        Way { to: x, least: x, most: x, ..Default::default() }
    }
    pub fn there(&self, t: f64) -> bool {
        (self.far == 0.0 && self.push == 0.0) || (t - self.start) as f32 * self.pull > 9.5
    }
    /// Where it is at a moment, and how fast it goes.
    pub fn now(&self, t: f64) -> (f32, f32) {
        if self.there(t) {
            return (self.to, 0.0);
        }
        let s = (t - self.start).max(0.0) as f32;
        let left = (-self.pull * s).exp();
        let x = self.far + self.push * s;
        ((self.to + x * left).max(self.least).min(self.most), (self.push - self.pull * x) * left)
    }
    /// Sends it somewhere. secs: after how long it looks as if it's there.
    pub fn send(&mut self, to: f32, secs: f32, t: f64) {
        let (x, speed) = self.now(t);
        let pull = 7.6 / secs.max(0.001);
        let (far, moved) = (x - to, to - self.to);
        // It sets off at half of its highest speed, so it answers at once. If it's already faster than that, it just goes on: holding a key
        // down then glides evenly.
        let kick = 0.5 * pull * moved;
        let speed = if speed * moved > 0.0 { if speed.abs() > kick.abs() { speed } else { kick } } else { speed + kick };
        // Never so fast that it would go past.
        let top = pull * far.abs();
        let speed = if speed * far < 0.0 { speed.max(-top).min(top) } else { speed };
        *self = Way { to, far, push: speed + pull * far, pull, start: t, least: x.min(to).min(self.to), most: x.max(to).max(self.to) };
    }
}
/// Lets a value follow another one. If somebody else changed it meanwhile, it goes on from there.
#[derive(Clone, Copy, Default, Debug)]
pub struct Glider {
    way: Way,
    put: f32,
}
impl Glider {
    /// Puts it somewhere at once.
    pub fn stand(&mut self, x: f32) {
        self.way = Way::at(x);
        self.put = x;
    }
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn step(&mut self, now: &mut f32, to: f32, secs: f32, ui: &mut Ui) {
        if *now != self.put {
            self.way = Way::at(*now);
        }
        if self.way.to != to {
            if ui.calm {
                self.way = Way::at(to);
            } else {
                self.way.send(to, secs, ui.t - ui.dt as f64);
            }
        }
        *now = self.way.now(ui.t).0;
        self.put = *now;
        if !self.way.there(ui.t) {
            ui.goes();
        }
    }
}
struct Known {
    way: Way,
    seen: u64,
}
#[derive(Default)]
pub struct Ui {
    pub t: f64,
    pub dt: f32,
    /// Windows is set to show no animations.
    pub calm: bool,
    /// Draw the flight in full also without a graphics chip, for a picture to show.
    pub fine: bool,
    /// How long movements take: 1 is as they were made.
    pub pace: f32,
    pub focus: u64,
    /// Keys or a controller are being used, not the mouse.
    pub keys: bool,
    pub want: Option<u64>,
    mouse: (f32, f32),
    /// Whether the picture that's being made depends on where exactly the mouse is, and whether the last one did. If not, and nothing else
    /// is under it, a mouse that moves needs no new picture.
    minds: std::cell::Cell<bool>,
    pub minded: bool,
    pub mouse_in: bool,
    /// Whether Ctrl and Shift were down when the mouse last did something, and whether it's the middle button.
    pub mods: (bool, bool),
    pub middle: bool,
    pub held: u64,
    pub over: u64,
    pub focused_at: f64,
    pub spots: Vec<Spot>,
    next: Vec<Spot>,
    none: Vec<Spot>,
    /// The boxes of the pop-ups, with their layers. Between their buttons, a click does nothing.
    boxes: Vec<(u32, R)>,
    next_boxes: Vec<(u32, R)>,
    /// Only this layer can be used, the ones below it wait.
    pub top: u32,
    /// Where the focus belongs if it has nowhere to go.
    pub fallback: u64,
    pub row: u32,
    pub layer: u32,
    pub seen: Option<R>,
    pub off: bool,
    /// The focus stays where it is, although its button isn't there for the moment.
    pub hold: bool,
    ways: QuickMap<u64, Known>,
    /// How long the screen shows one picture, in seconds.
    pub every: f64,
    pub frame: u64,
    /// Something is still moving.
    pub moving: bool,
    /// In test builds: which line of the code moved it last.
    pub by: Option<&'static std::panic::Location<'static>>,
    /// When something changes by itself.
    pub wake: f64,
}

impl Ui {
    pub fn begin(&mut self, t: f64) {
        self.dt = if self.moving {
            ((t - self.t) as f32).within(0.0, 0.1)
        } else if self.every > 0.0 {
            self.every as f32
        } else {
            1.0 / 120.0
        };
        self.t = t;
        // After a pause, what you just did began one picture ago.
        self.frame += 1;
        self.moving = false;
        self.wake = f64::MAX;
        self.row = 0;
        self.layer = 0;
        self.seen = None;
        self.off = false;
        self.next.clear();
        self.next_boxes.clear();
        self.minds.set(false);
        self.over = if self.mouse_in && !self.keys { self.under(self.mouse.0, self.mouse.1).map_or(0, |s| s.id) } else { 0 };
    }
    pub fn end(&mut self) {
        self.minded = self.minds.get();
        std::mem::swap(&mut self.spots, &mut self.next);
        std::mem::swap(&mut self.boxes, &mut self.next_boxes);
        if self.hold {
            return;
        }
        if let Some(w) = self.want.take() {
            if self.spots.iter().any(|s| s.id == w) {
                self.set(w);
            }
        }
        let top = self.top;
        if !self.spots.iter().any(|s| s.id == self.focus && s.layer == top) {
            let first = self.start();
            if first != self.focus {
                self.set(first);
                self.moving = true;
            }
        }
        // A page without buttons has nothing to select, and that's fine.
        if self.frame % 300 == 0 {
            let now = self.frame;
            self.ways.retain(|_, w| now - w.seen < 300);
        }
    }
    /// Where the focus goes if nothing else is asked for.
    pub fn start(&self) -> u64 {
        let top = self.top;
        if self.spots.iter().any(|s| s.id == self.fallback && s.layer == top) {
            return self.fallback;
        }
        let of = |f: &dyn Fn(&&Spot) -> bool| self.spots.iter().filter(|s| s.layer == top && !s.mouse_only).find(f).map(|s| s.id);
        of(&|s| s.first && s.row > 0).or_else(|| of(&|s| s.row > 0)).or_else(|| of(&|_| true)).unwrap_or(0)
    }
    pub fn set(&mut self, id: u64) {
        if self.focus != id {
            self.focus = id;
            self.focused_at = self.t;
        }
    }
    /// Where the mouse is. Whoever asks while drawing gets a new picture each time it moves.
    pub fn mouse(&self) -> (f32, f32) {
        self.minds.set(true);
        self.mouse
    }
    /// The same for something that looks no different when the mouse moves on.
    pub fn mouse_once(&self) -> (f32, f32) {
        self.mouse
    }
    pub fn mouse_to(&mut self, at: (f32, f32)) {
        self.mouse = at;
    }
    /// The button at a place, the uppermost one if there are more.
    pub fn under(&self, x: f32, y: f32) -> Option<&Spot> {
        let top = self.top;
        self.spots.iter().rev().find(|s| s.layer == top && s.r.has(x, y) && s.seen.is_none_or(|c| c.has(x, y)))
    }
    /// This part of the screen belongs to a pop-up, so a click there doesn't close it.
    pub fn cover(&mut self, g: &Gfx, b: R) {
        if !self.off {
            self.next_boxes.push((self.layer, g.on_screen(b)));
        }
    }
    /// Whether the uppermost pop-up said where it is. For tests.
    pub fn has_box(&self) -> bool {
        self.boxes.iter().any(|b| b.0 == self.top)
    }
    pub fn covered(&self, x: f32, y: f32) -> bool {
        self.boxes.iter().any(|b| b.0 == self.top && b.1.has(x, y))
    }
    /// One that was put there in this picture.
    pub fn spot_mut(&mut self, id: u64) -> Option<&mut Spot> {
        self.next.iter_mut().rev().find(|s| s.id == id)
    }
    pub fn spot(&self, id: u64) -> Option<&Spot> {
        self.spots.iter().rev().find(|s| s.id == id)
    }

    /// Leaves a button at this place.
    pub fn put(&mut self, g: &Gfx, id: u64, r: R, act: Act) -> &mut Spot {
        let s = Spot {
            id,
            r: g.on_screen(r),
            row: self.row,
            layer: self.layer,
            act,
            alt: Act::None,
            first: false,
            mouse_only: false,
            seen: self.seen,
        };
        if self.off {
            self.none.clear();
            self.none.push(s);
            return &mut self.none[0];
        }
        self.next.push(s);
        self.next.last_mut().unwrap()
    }
    /// The focus ring shows on this one.
    pub fn lit(&self, id: u64) -> bool {
        self.focus == id && self.keys
    }
    pub fn is(&self, id: u64) -> bool {
        self.focus == id
    }
    pub fn hot(&self, id: u64) -> bool {
        self.over == id
    }
    pub fn pressed(&self, id: u64) -> bool {
        self.held == id && self.over == id
    }

    /// Where to go from here. row_to_row: which one of the next row, if not the nearest.
    pub fn step(&self, dx: i32, dy: i32) -> Option<u64> {
        let top = self.top;
        let now = self.spots.iter().find(|s| s.id == self.focus && s.layer == top)?;
        let all = || self.spots.iter().filter(|s| s.layer == top && !s.mouse_only && s.id != now.id);
        if dx != 0 {
            return all()
                .filter(|s| s.row == now.row && (s.r.cx() - now.r.cx()) * dx as f32 > 0.5)
                .min_by(|a, b| (a.r.cx() - now.r.cx()).abs().total_cmp(&(b.r.cx() - now.r.cx()).abs()))
                .map(|s| s.id);
        }
        let row = if dy > 0 {
            all().map(|s| s.row).filter(|r| *r > now.row).min()?
        } else {
            all().map(|s| s.row).filter(|r| *r < now.row).max()?
        };
        let far = |s: &&Spot| {
            let (a, b) = (s.r, now.r);
            let gap = (a.x - b.right()).max(b.x - a.right()).max(0.0);
            gap * 4.0 + (a.cx() - b.cx()).abs()
        };
        all()
            .filter(|s| s.row == row && s.first)
            .min_by(|a, b| far(a).total_cmp(&far(b)))
            .or_else(|| all().filter(|s| s.row == row).min_by(|a, b| far(a).total_cmp(&far(b))))
            .map(|s| s.id)
    }

    /// Puts something at a place at once. After that, `ease` goes on from there.
    pub fn stand(&mut self, id: u64, x: f32) -> f32 {
        self.ways.insert(id, Known { way: Way::at(x), seen: self.frame });
        x
    }
    /// Glides towards a value and returns where it is now. The first time it's there at once.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn ease(&mut self, id: u64, to: f32, secs: f32) -> f32 {
        self.ease_from(id, to, to, secs)
    }
    /// The same, but the first time it comes from somewhere.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn ease_from(&mut self, id: u64, from: f32, to: f32, secs: f32) -> f32 {
        let (t, frame, calm) = (self.t, self.frame, self.calm);
        let before = t - self.dt as f64;
        let w = self.ways.entry(id).or_insert_with(|| Known { way: Way::at(from), seen: frame });
        if frame - w.seen > 1 {
            w.way = Way::at(from);
        }
        w.seen = frame;
        // It was away.
        if w.way.to != to {
            if calm {
                w.way = Way::at(to);
            } else {
                w.way.send(to, secs * if self.pace > 0.0 { self.pace } else { 1.0 }, before);
            }
        } // it began to move after the last picture, so it's already on its way in this one
        let (x, there) = (w.way.now(t).0, w.way.there(t));
        if !there {
            self.goes();
        }
        x
    }
    /// How far something that started then has come, from 0 to 1.
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn since(&mut self, start: f64, wait: f32, secs: f32) -> f32 {
        let k = if self.calm { 1.0 } else { ((self.t - start) as f32 - wait) / secs };
        if k < 1.0 {
            self.goes();
        }
        k.within(0.0, 1.0)
    }
    /// The next picture is needed at once.
    #[cfg_attr(debug_assertions, track_caller)]
    fn goes(&mut self) {
        self.moving = true;
        if cfg!(debug_assertions) {
            self.by = Some(std::panic::Location::caller());
        }
    }
    pub fn wake_at(&mut self, t: f64) {
        self.wake = self.wake.min(t.max(self.t));
    }
}

/// Something that scrolls: glides to where it should be.
#[derive(Clone, Copy, Default, Debug)]
pub struct Scroll {
    pub at: f32,
    pub to: f32,
    pub max: f32,
    /// The exact place. What's drawn stands on whole pixels, or else the lines of a text would tremble.
    exact: f32,
    put: f32,
    glider: Glider,
}
thread_local! { static PULL: std::cell::Cell<Option<(f32, bool)>> = const { std::cell::Cell::new(None) }; }
/// While a page is pulled along with the mouse, whatever it scrolls goes exactly this far, at once. Returns whether anything moved.
pub fn pulling(by: f32, f: impl FnOnce()) -> bool {
    PULL.set(Some((by, false)));
    f();
    PULL.take().is_some_and(|p| p.1)
}
/// How far something is being pulled right now.
pub fn pulled() -> Option<f32> {
    PULL.get().map(|p| p.0)
}
/// Something went along.
pub fn went() {
    if let Some((d, _)) = PULL.get() {
        PULL.set(Some((d, true)));
    }
}
impl Scroll {
    pub fn step(&mut self, ui: &mut Ui, max: f32) -> f32 {
        self.max = max.max(0.0);
        self.to = self.to.within(0.0, self.max);
        if self.at != self.put {
            self.exact = self.at;
        }
        self.glider.step(&mut self.exact, self.to, 0.33, ui);
        self.at = self.exact.round();
        self.put = self.at;
        self.at
    }
    pub fn by(&mut self, d: f32) {
        let Some(d) = pulled() else {
            self.to = (self.to + d).within(0.0, self.max);
            return;
        };
        let was = if self.at != self.put { self.at } else { self.exact };
        self.to = (was + d).within(0.0, self.max);
        if self.to != was {
            went();
        }
        self.exact = self.to;
        self.at = self.to.round();
        self.put = self.at;
        self.glider.stand(self.exact);
    }
    /// Brings a stretch into view, with some room around it.
    pub fn show(&mut self, from: f32, to: f32, view: f32, before: f32, after: f32) {
        if from - before < self.to {
            self.to = from - before;
        } else if to + after > self.to + view {
            self.to = (to + after - view).min(from - before);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's on people's disks is found by these, so a new version of Rust mustn't change them.
    #[test]
    fn kept_numbers_stay_the_same() {
        assert_eq!(kept_id(("card", 1u32)), 9_775_364_301_744_130_335);
    }
    /// Names that are much alike still get numbers of their own.
    #[test]
    fn no_two_things_have_the_same_number() {
        let mut all = std::collections::HashSet::new();
        for kind in ["tile", "tile ", "til", "card", "", "a", "aaaaaaaa", "aaaaaaaaa"] {
            for i in 0..40_000u32 {
                assert!(all.insert(id((kind, i)) >> 1));
                assert!(all.insert(id((kind, i, 7u8)) >> 1));
                assert!(all.insert(id((kind, u64::from(i) << 32)) >> 1) || i == 0);
            }
        }
        // And they're spread evenly, as the maps count on.
        let mut low = [0u32; 256];
        (0..100_000usize).for_each(|i| low[(id(("row", i)) >> 1) as usize % 256] += 1);
        assert!(low.iter().all(|n| (290..500).contains(n)), "{low:?}");
    }
}
