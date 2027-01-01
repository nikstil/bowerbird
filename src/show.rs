//! The opening animation, and your own pictures across the whole screen when nobody's doing anything.
use crate::{app::*, base::*, gfx::*, paint::Rand, pics::*, sounds::Sound, ui::*, vault::*};

const INTRO: f64 = 1.9;
/// The light of the opening, from its middle outwards.
const GLOW: [(f32, Colour); 3] = [(0.0, rgba(18, 48, 95, 1.0)), (0.42, rgba(10, 26, 56, 1.0)), (0.82, night(1.0))];
pub fn glow_at(d: f32) -> Colour {
    let i = if d < GLOW[1].0 { 0 } else { 1 };
    let (a, b) = (GLOW[i], GLOW[i + 1]);
    mix(a.1, b.1, ((d - a.0) / (b.0 - a.0)).within(0.0, 1.0))
}
/// How bright the light is, this long after it began.
pub fn lit(secs: f64) -> f32 {
    smooth((secs / 0.5).within(0.0, 1.0) as f32)
}
const SLIDE: f64 = 11.0;

impl App {
    /* ---------- Opening ---------- */

    /// The very first moment: points of light, then the menu comes up.
    /// begun: when the opening sound started. That can be before there's a picture.
    pub fn start_up(&mut self, t: f64, begun: Option<f64>) {
        self.t = t;
        self.used = t;
        if self.s.start_last
            && let Some(id) = self.s.opened.first().map(|o| o.0.clone())
        {
            self.go_to_last(&id);
        }
        if self.s.intro && !self.ui.calm && begun.is_some() {
            self.intro = begun;
        } else {
            self.enter_tiles();
        }
    }
    /// Selects what you opened last.
    fn go_to_last(&mut self, id: &str) {
        let tab = if self.v.has(id) { self.v.section_of(id) } else { self.things.find(id).map(|t| t.sort.section().to_string()) };
        if let Some(t) = tab.filter(|t| self.home.tabs.contains(t)) {
            self.go_to(&t, id);
        }
    }
    fn end_intro(&mut self) {
        if let Some(s) = self.intro.take() {
            self.intro_out = Some((s, self.t));
            self.enter_tiles();
        }
    }
    /// Any key or click goes straight to the menu.
    pub fn skip_intro(&mut self) {
        self.audio.hush();
        self.sound(Sound::Home);
        self.end_intro();
    }
    pub fn draw_intro(&mut self) {
        let t = self.t;
        if self.intro.is_some_and(|s| t - s >= INTRO) {
            self.end_intro();
        }
        let (start, left) = match (self.intro, self.intro_out) {
            (Some(s), _) => (s, 1.0),
            (None, Some((s, end))) => {
                let k = ((t - end) / 0.75) as f32;
                if k >= 1.0 || self.ui.calm {
                    self.intro_out = None;
                    return;
                }
                (s, 1.0 - smooth(k))
            }
            _ => return,
        };
        self.ui.moving = true;
        let (w, h) = (self.g.w, self.g.h);
        let s = (t - start) as f32;
        self.g.save();
        self.g.fade(left);
        self.g.fill(r(0.0, 0.0, w, h), night(1.0));
        self.g.save();
        self.g.fade(lit(t - *self.intro_seen.get_or_insert(t)));
        self.g.glow(r(0.0, 0.0, w, h), (w * 0.5, h * 0.58), (w * 0.9, h * 0.7), &GLOW);
        self.g.restore();
        // Each point drifts and blinks in its own way, the same in every frame.
        let all = (s / 0.5).min(1.0) * ((INTRO as f32 + 0.6 - s) / 0.7).within(0.0, 1.0);
        let mut q = Rand::new(start.to_bits() as u32 | 1);
        let mut n = || q.next() as f32;
        let dots: Vec<(f32, f32, f32, f32)> = (0..150)
            .map(|_| {
                let (x, y, size, vx, vy, wait, blink) = (
                    n(),
                    0.5 + (n() - 0.5) * 0.7,
                    (0.6 + n().powi(3) * 5.0) / 90.0,
                    (0.2 + n()) / 60.0,
                    (n() - 0.6) / 40.0,
                    n() * 0.4,
                    n() * 6.0,
                );
                let a = all * ((s - wait) * 2.2).within(0.0, 1.0) * (0.45 + 0.4 * (blink + s * 3.0).sin());
                ((x + vx * s) * w, (y + vy * s + (blink + s).sin() * 0.008) * h, size * h, a.max(0.0))
            })
            .collect();
        self.g.lights(&dots);
        self.g.restore();
    }

    /* ---------- Showcase ---------- */

    /// Your pictures, and paintings of notes that have none, in another order each time.
    fn slides(&self) -> Vec<Slide> {
        let mut q = Rand::new((self.now as u32).wrapping_mul(2654435761) | 1);
        let mut mix = |mut l: Vec<Slide>| {
            for i in (1..l.len()).rev() {
                l.swap(i, ((q.next() * (i + 1) as f64) as usize).min(i));
            }
            l
        };
        let photos = mix(self
            .v
            .pictures()
            .filter(|f| ext(&f.path) != "svg" && f.size > 40_000)
            .map(|f| {
                let owner = self.v.owner_of(&f.path);
                let (title, kicker) = match &owner {
                    Some(o) => {
                        let i = self.note_item(o);
                        (i.title.clone(), if i.label.is_empty() { last(&i.section).to_string() } else { i.label.clone() })
                    }
                    None => (stem(&f.path).replace(['_', '-'], " "), String::new()),
                };
                Slide { src: self.file_src(&f.path), title, kicker }
            })
            .collect());
        let paintings = mix(self
            .facts
            .recent
            .iter()
            .map(|p| self.note_item(p))
            .filter(|i| i.cover.is_none() && !i.index)
            .map(|i| Slide {
                src: i.scene(),
                title: i.title.clone(),
                kicker: if i.label.is_empty() { last(&i.section).to_string() } else { i.label.clone() },
            })
            .collect());
        let tidy = |mut s: Slide| {
            if s.kicker == s.title {
                s.kicker.clear();
            }
            s
        };
        let (mut l, mut a, mut b) = (vec![], photos.into_iter(), paintings.into_iter());
        loop {
            let n = l.len();
            l.extend(a.by_ref().take(2));
            l.extend(b.next());
            if l.len() == n {
                return l.into_iter().map(tidy).collect();
            }
        }
    }
    pub fn open_showcase(&mut self) {
        let list = self.slides();
        if list.is_empty() {
            return self.toasts.with("image", "There are no pictures or notes to show yet.", Act::None);
        }
        self.open_box(Box::new(Showcase { list, at: 0, since: self.t, from: None, hand: false }), true);
    }
    /// Pictures one after another: from an album, in its own order.
    pub fn open_slides(&mut self, l: Vec<(Src, String, String)>) {
        if l.is_empty() {
            return self.sound(Sound::End);
        }
        let list = l.into_iter().map(|(src, title, kicker)| Slide { src, title, kicker }).collect();
        self.sound(Sound::Open);
        self.open_box(Box::new(Showcase { list, at: 0, since: self.t, from: None, hand: true }), true);
    }
    /// Starts it by itself when nothing was touched for a while. Only from the menu, never over something you're reading.
    pub fn idle(&mut self) {
        if self.s.showcase == 0
            || !self.views.is_empty()
            || self.intro.is_some()
            || !self.in_front
            || self.dragging.is_some()
            || self.timer.is_some()
        {
            return;
        }
        let at = self.used + self.s.showcase as f64 * 60.0;
        if self.t < at {
            return self.ui.wake_at(at);
        }
        self.used = self.t;
        if self.s.idle_clock {
            self.open_ambient(true);
        } else if !self.slides().is_empty() {
            self.open_showcase();
        }
    }
}

struct Slide {
    src: Src,
    title: String,
    kicker: String,
}
pub struct Showcase {
    list: Vec<Slide>,
    at: usize,
    since: f64,
    from: Option<(f32, f32)>,
    /// You opened it for an album: the arrows go on and back.
    hand: bool,
}
impl Showcase {
    fn next(&mut self, a: &App) {
        self.turn(a, 1);
    }
    fn turn(&mut self, a: &App, d: i32) {
        self.at = (self.at as i32 + d).rem_euclid(self.list.len() as i32) as usize;
        self.since = a.t;
    }
}
impl View for Showcase {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        "showcase"
    }
    fn closing(&self) -> Sound {
        Sound::Home
    }
    fn look(&self, _a: &App) -> Look {
        Look::default()
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(self.list[self.at].src.clone())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        a.ui.row = 1;
        a.ui.put(&a.g, id("showcase"), r(-9.0, -9.0, 1.0, 1.0), Act::None).first = true;
        a.no_mouse = true;
        let one = self.list.len() < 2;
        if a.pics.failed(&self.list[self.at].src, Size::Full) && !one && a.t - self.since > 0.4 {
            self.next(a);
        }
        if a.t - self.since > SLIDE && !one {
            self.next(a);
        }
        if !one {
            let next = self.list[(self.at + 1) % self.list.len()].src.clone();
            if a.t - self.since > 3.0 {
                a.pics.get(&next, Size::Full);
            } else {
                a.ui.wake_at(self.since + 3.1);
            }
            a.ui.wake_at(self.since + SLIDE);
        }
        // Words never stay in exactly the same place, so nothing burns into the screen.
        a.g.blend(r(0.0, h * 0.6, w, h * 0.4), 0.0, (0.0, h * 0.6), (0.0, h), &[(0.0, night(0.0)), (0.6, night(0.34)), (1.0, night(0.66))]);
        let s = &self.list[self.at];
        let (dx, dy) = ((self.at * 37 % 41) as f32 - 20.0, (self.at * 53 % 31) as f32 - 15.0);
        let come = smooth(a.ui.since(self.since, 0.5, 1.2));
        let left = if one {
            1.0
        } else {
            let k = ((a.t - self.since - SLIDE + 0.9) / 0.8).within(0.0, 1.0) as f32;
            if k > 0.0 {
                a.ui.moving = true;
            } else {
                a.ui.wake_at(self.since + SLIDE - 0.9);
            }
            1.0 - k
        };
        let big = font(a.m(24.0, 38.0)).weight(600).lines(2).apart(-0.01);
        let small = font(a.m(14.0, 19.0));
        let clock_w = a.m(150.0, 240.0);
        let room = w - a.edge() * 2.0 - clock_w - 60.0 * u;
        let (x, base) = (a.edge() + dx * u, h - 76.0 * u + dy * u);
        a.g.save();
        a.g.fade(come * left);
        let t = a.g.words(&s.title, big, room);
        a.g.say(&t, x, base - t.h, white(1.0));
        if !s.kicker.is_empty() {
            a.g.text(&s.kicker, x, base - t.h - small.size * 1.5, small, room, QUIET);
        }
        a.g.restore();
        let c = a.g.words(&clock(a.now), font(a.m(40.0, 66.0)).weight(300).digits(), clock_w * 2.0);
        a.g.say(&c, w - a.edge() - c.w + dx * u, base - c.h + 12.0 * u, white(0.94));
        a.ui.wake_at(a.t + 60.0 - a.now.rem_euclid(60) as f64);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        match p.key {
            Key::Left if self.hand => self.turn(a, -1),
            Key::Right | Key::Enter | Key::Space if self.hand => self.turn(a, 1),
            _ => a.close(false),
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, _dy: f32) {
        a.close(false);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Move(x, y) => {
                let (x0, y0) = *self.from.get_or_insert((x, y));
                if (x - x0).hypot(y - y0) > 14.0 * a.dpi {
                    a.close(false);
                }
            }
            Mouse::Down(..) => a.close(false),
            Mouse::Up(..) => {}
        }
        true
    }
    fn text(&mut self, a: &mut App, _t: &str) {
        a.close(false);
    }
}
