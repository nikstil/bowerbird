//! Taking a small window somewhere else with the mouse. It never leaves the screen it's on, and an edge that's close pulls it in, also
//! when you only throw it that way.
use crate::{base::*, panes::Which, ui::glide};

/// From this far away an edge takes it: while you pull it, and once you let go.
const NEAR: f32 = 26.0;
const FAR: f32 = 88.0;
/// Between its card and the edge of the screen.
const GAP: f32 = 10.0;
/// Where it would be after this many seconds if you didn't hold it any more.
const THROW: f32 = 0.17;

/// Where a window of this size can be along one side of the screen.
pub fn room(w: i32, from: i32, all: i32, edge: f32, dpi: f32) -> (f32, f32) {
    let gap = GAP * dpi;
    let (a, b) = (from as f32 + gap - edge, (from + all) as f32 - gap + edge - w as f32);
    (a.min(b), a.max(b))
}
/// The nearest place inside, and whether an edge has it.
fn held(x: f32, (low, high): (f32, f32), near: f32) -> (f32, bool) {
    let x = x.within(low, high);
    if x - low < near && x - low <= high - x {
        (low, true)
    } else if high - x < near {
        (high, true)
    } else {
        (x, false)
    }
}
/// The nearest place where all of it is on the screen. edge: the room around its card.
pub fn inside(at: [i32; 4], free: [i32; 4], edge: f32, dpi: f32) -> [i32; 4] {
    let one = |i: usize| {
        let (low, high) = room(at[i + 2], free[i], free[i + 2], edge, dpi);
        (at[i] as f32).within(low, high).round() as i32
    };
    [one(0), one(1), at[2], at[3]]
}

/// What you have hold of.
#[derive(Clone, Copy, Debug)]
pub struct Carry {
    pub which: Which,
    /// Where the mouse holds it: pixels from its left and its top.
    hold: (f32, f32),
    from: (f32, f32),
    /// It's really being pulled. Before that, it could still be a click on a button.
    pub on: bool,
    /// Whether an edge has it: at the side, and at the top or bottom.
    stuck: (bool, bool),
    /// The screen it's on.
    free: [i32; 4],
    /// Where the mouse was, when, and how fast it goes, in pixels a second.
    last: (f32, f32),
    at: f64,
    speed: (f32, f32),
}
/// How far a window still is from where it belongs.
#[derive(Clone, Copy, Debug)]
pub struct Slide {
    pub which: Which,
    off: (f32, f32),
    start: f64,
    secs: f32,
}
impl Slide {
    pub fn new(which: Which, off: (f32, f32), start: f64, secs: f32) -> Slide {
        Slide { which, off, start, secs }
    }
    /// How far it still is at this moment. None: it's there.
    pub fn now(&self, t: f64) -> Option<(f32, f32)> {
        let k = ((t - self.start) as f32 / self.secs).within(0.0, 1.0);
        if k >= 1.0 {
            return None;
        }
        let left = 1.0 - glide(k);
        Some((self.off.0 * left, self.off.1 * left))
    }
}

impl Carry {
    /// p: the mouse. shown: where the window is right now.
    pub fn new(which: Which, p: (f32, f32), shown: (f32, f32), on: bool, t: f64) -> Carry {
        let hold = (p.0 - shown.0, p.1 - shown.1);
        Carry { which, hold, from: p, on, stuck: (false, false), free: [0; 4], last: p, at: t, speed: (0.0, 0.0) }
    }
    /// Lets go where it is: a large window isn't thrown.
    pub fn still(&mut self) {
        self.speed = (0.0, 0.0);
    }
    /// Whether the mouse went far enough to be sure that you're pulling.
    pub fn far(&self, p: (f32, f32), dpi: f32) -> bool {
        (p.0 - self.from.0).hypot(p.1 - self.from.1) >= 6.0 * dpi
    }
    /// It's on a screen now that shows everything this much larger, so the mouse holds the same place of it.
    pub fn rescale(&mut self, k: f32) {
        self.hold = (self.hold.0 * k, self.hold.1 * k);
    }
    /// Where the point is that you hold, from 0 to 1.
    pub fn anchor(&self, w: i32, h: i32) -> (f32, f32) {
        ((self.hold.0 / w.max(1) as f32).within(0.0, 1.0), (self.hold.1 / h.max(1) as f32).within(0.0, 1.0))
    }
    /// The mouse is here now. Returns where the window belongs, and whether it jumped: an edge took it or let it go, or it's on another
    /// screen.
    pub fn pull(&mut self, p: (f32, f32), t: f64, size: (i32, i32), free: [i32; 4], edge: f32, dpi: f32) -> ((f32, f32), bool) {
        let dt = (t - self.at) as f32;
        if dt > 0.001 {
            let k = (dt / 0.04).min(1.0);
            let now = ((p.0 - self.last.0) / dt, (p.1 - self.last.1) / dt);
            self.speed = (self.speed.0 + (now.0 - self.speed.0) * k, self.speed.1 + (now.1 - self.speed.1) * k);
            (self.last, self.at) = (p, t);
        }
        let x = held(p.0 - self.hold.0, room(size.0, free[0], free[2], edge, dpi), NEAR * dpi);
        let y = held(p.1 - self.hold.1, room(size.1, free[1], free[3], edge, dpi), NEAR * dpi);
        let stuck = (x.1, y.1);
        let was = std::mem::replace(&mut self.free, free);
        let jumps = std::mem::replace(&mut self.stuck, stuck) != stuck || was != free && was != [0; 4];
        ((x.0, y.0), jumps)
    }
    /// You let go: where it ends up. An edge pulls from further away now, and even further if you threw it there.
    pub fn end(&self, at: (f32, f32), t: f64, size: (i32, i32), free: [i32; 4], edge: f32, dpi: f32) -> (f32, f32) {
        let fast = if t - self.at < 0.07 { THROW } else { 0.0 };
        let one = |x: f32, v: f32, (low, high): (f32, f32)| {
            let to = held(x + v * fast, (low, high), FAR * dpi);
            if to.1 { to.0 } else { x.within(low, high) }
        };
        (
            one(at.0, self.speed.0, room(size.0, free[0], free[2], edge, dpi)),
            one(at.1, self.speed.1, room(size.1, free[1], free[3], edge, dpi)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FREE: [i32; 4] = [0, 0, 1920, 1032];
    fn at(c: &mut Carry, x: f32, y: f32, t: f64) -> (f32, f32) {
        c.pull((x, y), t, (300, 200), FREE, 20.0, 1.0).0
    }
    #[test]
    fn never_leaves_the_screen() {
        let mut c = Carry::new(Which::Mini, (850.0, 450.0), (800.0, 400.0), true, 0.0);
        // The card is 20 pixels smaller than the window on each side and stays 10 away from the edge.
        for i in 0..400 {
            let k = i as f32 * 0.13;
            let p = at(&mut c, 960.0 + 1600.0 * k.sin(), 500.0 + 900.0 * (k * 1.7).cos(), i as f64 * 0.01);
            assert!((-10.0..=1630.0).contains(&p.0) && (-10.0..=842.0).contains(&p.1), "{p:?}");
        }
        assert_eq!(at(&mut c, 5000.0, 5000.0, 9.0), (1630.0, 842.0));
        assert_eq!(at(&mut c, -5000.0, 450.0, 9.1), (-10.0, 400.0));
    }
    #[test]
    fn edges_pull() {
        let mut c = Carry::new(Which::Mini, (850.0, 450.0), (800.0, 400.0), true, 0.0);
        assert_eq!(at(&mut c, 860.0, 450.0, 0.1), (810.0, 400.0));
        assert_eq!(at(&mut c, 62.0, 450.0, 0.2), (-10.0, 400.0));
        assert_eq!(at(&mut c, 70.0, 450.0, 0.3), (20.0, 400.0));
        // Let go near an edge, it goes there. In the middle it stays.
        let end = |c: &Carry, x: f32, y: f32, t: f64| c.end((x, y), t, (300, 200), FREE, 20.0, 1.0);
        assert_eq!(end(&c, 60.0, 400.0, 9.0), (-10.0, 400.0));
        assert_eq!(end(&c, 600.0, 400.0, 9.0), (600.0, 400.0));
    }
    #[test]
    fn a_throw_reaches_the_edge() {
        let mut c = Carry::new(Which::Mini, (850.0, 450.0), (800.0, 400.0), true, 0.0);
        let mut p = (0.0, 0.0);
        for i in 1..=10 {
            p = at(&mut c, 850.0 + 40.0 * i as f32, 450.0, i as f64 * 0.01);
        }
        assert_eq!(c.end(p, 0.11, (300, 200), FREE, 20.0, 1.0), (1630.0, 400.0));
        // Held still before you let go, it stays.
        assert_eq!(c.end(p, 0.5, (300, 200), FREE, 20.0, 1.0), p);
    }
    #[test]
    fn slides_arrive() {
        let s = Slide::new(Which::Mini, (40.0, -20.0), 1.0, 0.2);
        assert_eq!(s.now(1.0), Some((40.0, -20.0)));
        assert!(s.now(1.1).is_some_and(|p| p.0 > 0.0 && p.0 < 20.0));
        assert_eq!(s.now(1.21), None);
        // Something larger than the screen still has a place.
        assert_eq!(inside([-3000, 40, 2600, 200], FREE, 20.0, 1.0), [-670, 40, 2600, 200]);
        assert_eq!(inside([1900, 1000, 300, 200], FREE, 20.0, 1.0), [1630, 842, 300, 200]);
    }
}
