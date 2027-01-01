//! The mini window: a small card above other programs with what you'd otherwise have to switch for: the timer, the music, a soundscape and
//! the next to-dos.
//! And pictures that stay on top while you draw or model, which you can even trace over.
use crate::{
    app::*,
    base::*,
    carry::{inside, room},
    eyes::*,
    focus::{Phase, REST},
    gfx::*,
    panes::*,
    pics::*,
    playing::Ask,
    sounds::Sound,
    ui::*,
    vault::*,
};
use serde::{Deserialize, Serialize};
use std::{path::Path, rc::Rc};

/// Room around the card for its shadow.
pub const EDGE: f32 = 20.0;
const WIDE: f32 = 292.0;
/// What it can show: the name it's kept under, what it's called, and its icon.
pub const PARTS: [(&str, &str, &str); 4] =
    [("timer", "Timer", "timer"), ("music", "Music", "music"), ("scape", "Soundscape", "waves"), ("todos", "Next to-dos", "list-checks")];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MiniSet {
    pub parts: Vec<String>,
    /// Where its window is on the screen.
    pub at: Option<[i32; 2]>,
    /// Shrunk to one line.
    pub pill: bool,
    /// It comes by itself while the timer runs and you're in another program.
    pub comes: bool,
    /// It fades a little while the mouse is somewhere else.
    pub faint: bool,
    /// Where the last picture on top was, and how wide.
    pub keep_at: Option<[i32; 2]>,
    pub keep_wide: f32,
}
impl Default for MiniSet {
    fn default() -> MiniSet {
        MiniSet {
            parts: ["timer", "music", "todos"].map(String::from).to_vec(),
            at: None,
            pill: false,
            comes: false,
            faint: true,
            keep_at: None,
            keep_wide: 380.0,
        }
    }
}

#[derive(Default)]
pub struct Mini {
    /// The other side of the card, where you choose what's on it.
    back: bool,
    /// To-dos as they're shown, and when one was ticked. It stays for a moment before the next one moves up.
    todos: Vec<(Todo, Option<f64>)>,
    edits: Option<u64>,
}
/// Buttons on the card.
const PILL: u32 = 1;
const TURN: u32 = 2;
const AWAY: u32 = 3;
const TODO: u32 = 100;
const PART: u32 = 200;

impl Mini {
    fn fill(&mut self, a: &App) {
        if self.todos.iter().any(|t| t.1.is_some_and(|x| a.t - x < 1.0)) {
            return;
        }
        let stale = self.edits != Some(a.edits) || self.todos.iter().any(|t| t.1.is_some());
        if stale {
            self.edits = Some(a.edits);
            self.todos = a.facts.todos.iter().filter(|t| !t.done).take(3).map(|t| (t.clone(), None)).collect();
        }
    }
    /// A small round button with an icon.
    fn round(a: &mut App, key: u64, b: R, icon: &str, strong: f32, act: Act) {
        a.ui.put(&a.g, key, b.grow(2.0 * a.dpi), act).mouse_only = true;
        let v = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.12);
        let z = if a.ui.pressed(key) { 0.92 } else { 1.0 };
        a.g.dot(b.cx(), b.cy(), b.w / 2.0 * z, mix(white(strong), white(1.0), v));
        let s = b.w * 0.5 * z;
        a.g.icon(icon, b.cx() - s / 2.0, b.cy() - s / 2.0, s, 2.3, mix(white(0.95), INK, v));
    }
    /// The ring of the timer with its button in the middle.
    fn ring(a: &mut App, key: u64, (x, y): (f32, f32), radius: f32) {
        let d = a.dpi;
        let run = a.timer.as_ref().map(|r| (r.phase, r.paused));
        let (part, rest) = a.timer_said().map_or((0.0, false), |s| (s.1, s.2));
        let colour = if rest { REST } else { accent(1.0) };
        let w = (radius * 0.15).max(2.0 * d);
        a.g.ring(x, y, radius - w / 2.0, w, white(0.16));
        if part > 0.0 {
            a.g.arc(x, y, radius - w / 2.0, part, w, colour);
        }
        let icon = match run {
            Some((Phase::Work | Phase::Rest, false)) => "pause",
            _ => "play",
        };
        let q = r(x - radius, y - radius, radius * 2.0, radius * 2.0);
        a.ui.put(&a.g, key, q.grow(2.0 * d), act(|a| if a.timer_runs() { a.timer_pause() } else { a.timer_start() })).mouse_only = true;
        let v = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.12);
        a.g.dot(x, y, radius - w * 1.7, white(0.9 * v));
        let s = radius * 0.86;
        a.g.icon(icon, x - s / 2.0, y - s / 2.0, s, 2.5, mix(white(1.0), INK, v));
    }
    fn draw_pill(&mut self, a: &mut App) {
        let d = a.dpi;
        let h = 38.0 * d;
        let over = a.ui.mouse_in;
        let small = font(12.5 * d);
        let strong = font(15.0 * d).weight(650).digits();
        // The most important thing there is right now.
        let alarm = a.next_alarm().filter(|n| n.0.secs > 0).map(|n| (n.0.title.clone(), crate::alarms::left(n.1), n.2));
        let timer = a.timer_said();
        let music = a.playing.now.clone().filter(|h| !h.title.is_empty());
        let (text, about, kind) = if let Some(t) = &timer {
            (t.0.clone(), a.timer.as_ref().map_or(String::new(), |r| r.set.what.clone()), 1)
        } else if let Some(x) = &alarm {
            (x.1.clone(), capital(&x.0), 2)
        } else if let Some(m) = &music {
            (String::new(), m.title.clone(), 3)
        } else {
            let next = a.facts.todos.iter().find(|t| !t.done).map_or(String::new(), |t| t.label.clone());
            (clock(a.now), next, 0)
        };
        let main = a.g.words(&text, strong, 200.0 * d);
        let side = a.g.words(&about, small, 150.0 * d);
        let gap = if text.is_empty() || about.is_empty() { 0.0 } else { 9.0 * d };
        let buttons = 26.0 * d;
        let w = h + main.w + gap + side.w + 16.0 * d + buttons * a.ui.ease(id("pill more"), over as u8 as f32, 0.16);
        let b = r(EDGE * d, EDGE * d, w, h);
        a.g.shadow(b.moved(0.0, 5.0 * d), 14.0 * d, 0.5);
        a.g.pill_shape(b, card_ground());
        a.g.blend_frame(b.grow(-0.5 * d), h / 2.0, d, (0.0, b.y), (0.0, b.bottom()), &[(0.0, white(0.24)), (1.0, white(0.08))]);
        a.ui.row = 1;
        a.ui.put(&a.g, id("pill"), b, Act::Tell(PILL)).mouse_only = true;
        let c = (b.x + h / 2.0, b.cy());
        match kind {
            1 => Self::ring(a, id("pill ring"), c, h / 2.0 - 7.0 * d),
            2 => {
                let s = 18.0 * d;
                a.g.arc(c.0, c.1, h / 2.0 - 8.0 * d, alarm.map_or(0.0, |x| x.2), 2.5 * d, accent(1.0));
                a.g.icon("alarm-clock", c.0 - s * 0.3, c.1 - s * 0.3, s * 0.6, 2.6, white(1.0));
            }
            3 => {
                let on = music.as_ref().is_some_and(|m| m.on);
                Self::round(
                    a,
                    id("pill music"),
                    r(c.0 - 12.0 * d, c.1 - 12.0 * d, 24.0 * d, 24.0 * d),
                    if on { "pause" } else { "play" },
                    0.14,
                    act(|a| a.player(Ask::Toggle)),
                );
            }
            _ => {
                let s = 17.0 * d;
                a.g.icon("clock", c.0 - s / 2.0, c.1 - s / 2.0, s, 2.2, white(0.85));
                let next = 60 - a.now.rem_euclid(60);
                let t = a.t + next as f64;
                a.ui.wake_at(t);
            }
        }
        let x = b.x + h - 1.0 * d;
        a.g.say(&main, x, b.cy() - main.h / 2.0, white(1.0));
        a.g.say(&side, x + main.w + gap, b.cy() - side.h / 2.0, if text.is_empty() { white(1.0) } else { QUIET });
        if over {
            let s = 22.0 * d;
            Self::round(a, id("pill away"), r(b.right() - s - 8.0 * d, b.cy() - s / 2.0, s, s), "x", 0.1, Act::Tell(AWAY));
        }
        a.wish.size = Some((w + 2.0 * EDGE * d, h + 2.0 * EDGE * d));
    }
    fn draw_timer(&mut self, a: &mut App, b: R) {
        let d = a.dpi;
        let radius = 23.0 * d;
        Self::ring(a, id("mini ring"), (b.x + radius, b.cy()), radius);
        let x = b.x + radius * 2.0 + 13.0 * d;
        let run = a.timer.as_ref().map(|r| (r.phase, r.round, r.set.rounds, r.set.what.clone(), r.paused));
        let (time, about) = match (&run, a.timer_said()) {
            (Some((phase, round, rounds, what, paused)), Some((time, ..))) => {
                let what = if what.is_empty() { "Focus" } else { stem(what) };
                let about = match phase {
                    Phase::Ready => "The break is over".into(),
                    _ if *paused => "Paused".into(),
                    Phase::Rest => "Break".into(),
                    _ if *rounds > 1 => format!("{what}, round {round} of {rounds}"),
                    _ => what.to_string(),
                };
                (time, about)
            }
            _ => (
                amount(a.s.timer.minutes as usize, "minute"),
                if a.s.timer.what.is_empty() { "Focus".into() } else { stem(&a.s.timer.what).to_string() },
            ),
        };
        let runs = a.timer_runs();
        let room = b.right() - x - if runs { 34.0 * d } else { 0.0 };
        let small = a.g.words(&about, font(12.5 * d), room);
        let big = a.g.words(&time, font(if runs { 25.0 } else { 17.0 } * d).weight(650).digits(), room);
        let y = b.cy() - (small.h + big.h) / 2.0;
        a.g.say(&small, x, y, QUIET);
        a.g.say(&big, x, y + small.h, white(1.0));
        if runs {
            let rest = run.is_some_and(|r| r.0 != Phase::Work);
            let s = 28.0 * d;
            let q = r(b.right() - s, b.cy() - s / 2.0, s, s);
            if rest {
                Self::round(a, id("mini next"), q, "skip-forward", 0.1, act(|a| a.timer_next()));
            } else {
                Self::round(a, id("mini stop"), q, "square", 0.1, act(|a| a.timer_stop()));
            }
        }
    }
    fn draw_music(&mut self, a: &mut App, b: R) {
        let Some(h) = a.playing.now.clone() else { return };
        let d = a.dpi;
        let s = 56.0 * d;
        let c = r(b.x, b.y + 2.0 * d, s, s);
        a.art(&h.src(), Size::Tile, c, 9.0 * d, (0.5, 0.5));
        let x = c.right() + 12.0 * d;
        let w = b.right() - x;
        let title = a.g.words(&h.title, font(14.0 * d).weight(600), w);
        a.g.say(&title, x, b.y - 1.0 * d, white(1.0));
        let by = if h.artist.is_empty() { &h.app } else { &h.artist };
        a.g.text(by, x, b.y - 1.0 * d + title.h, font(12.0 * d), w, QUIET);
        let cy = b.y + 48.0 * d;
        let mut bx = x;
        for (n, icon, can, what) in [
            (0, "skip-back", h.back, Ask::Back),
            (1, if h.on { "pause" } else { "play" }, true, Ask::Toggle),
            (2, "skip-forward", h.next, Ask::Next),
        ] {
            if can {
                let s = 24.0 * d;
                Self::round(a, id(("mini music", n)), r(bx, cy - s / 2.0, s, s), icon, 0.12, act(move |a| a.player(what)));
                bx += s + 7.0 * d;
            }
        }
        let (time, part) = a.music_time(&h);
        if !time.is_empty() {
            let ty = font(11.5 * d).digits();
            let tw = a.g.wide(&time, ty);
            if bx + tw < b.right() {
                a.g.text(&time, b.right() - tw, cy - 8.0 * d, ty, tw + 2.0, QUIET);
            }
            let l = r(b.x, b.bottom() - 3.0 * d, b.w, 3.0 * d);
            a.g.pill_shape(l, white(0.14));
            a.g.pill_shape(r(l.x, l.y, (l.w * part).max(l.h), l.h), white(0.85));
        }
    }
    fn draw_scape(&mut self, a: &mut App, b: R) {
        let d = a.dpi;
        let on = a.scape_plays();
        let s = 30.0 * d;
        Self::round(
            a,
            id("mini scape"),
            r(b.x + 8.0 * d, b.cy() - s / 2.0, s, s),
            if on { "pause" } else { "play" },
            if on { 0.24 } else { 0.12 },
            act(|a| a.switch_scape()),
        );
        let x = b.x + 59.0 * d;
        let name = if a.s.scape.parts.is_empty() { crate::scapes::mix::PLACES[0].name.into() } else { a.scape_name() };
        let w = b.right() - x - 34.0 * d;
        let title = a.g.words(&name, font(14.0 * d).weight(600), w);
        let about = a.g.words(if on { "Soundscape" } else { "Soundscape, silent" }, font(12.0 * d), w);
        let y = b.cy() - (title.h + about.h) / 2.0;
        a.g.say(&title, x, y, white(1.0));
        a.g.say(&about, x, y + title.h, QUIET);
        let s = 28.0 * d;
        Self::round(a, id("mini place"), r(b.right() - s, b.cy() - s / 2.0, s, s), "chevron-right", 0.1, act(|a| a.next_place()));
    }
    fn draw_todos(&mut self, a: &mut App, b: R) {
        let d = a.dpi;
        let row = 32.0 * d;
        if self.todos.is_empty() {
            let w = a.g.words("Nothing left to do.", font(13.5 * d), b.w);
            a.g.say(&w, b.x + 8.0 * d, b.cy() - w.h / 2.0, QUIET);
        }
        for (i, (t, ticked)) in self.todos.iter().enumerate() {
            let q = r(b.x, b.y + i as f32 * row, b.w, row);
            let (tick, key) = (id(("mini tick", i)), id(("mini todo", i)));
            let mut done = ticked.is_some();
            if let Some(t0) = ticked {
                a.ui.wake_at(t0 + 1.0);
                done = true;
            }
            a.ui.put(&a.g, key, q, Act::Tell(TODO + 50 + i as u32)).mouse_only = true;
            let s = 19.0 * d;
            a.ui.put(&a.g, tick, r(q.x, q.y, 38.0 * d, row), Act::Tell(TODO + i as u32)).mouse_only = true;
            let v = a.ui.ease(key, (a.ui.hot(key) || a.ui.hot(tick)) as u8 as f32, 0.12);
            a.g.block(r(q.x - 4.0 * d, q.y, q.w + 8.0 * d, q.h), 9.0 * d, white(0.09 * v));
            a.tick_mark(q.x + 8.0 * d, q.cy() - s / 2.0, s, done, a.ui.hot(tick));
            let mut right = q.right();
            if let Some(due) = t.due {
                let (text, level) = countdown(due, a.now);
                let w = a.g.words(&text, font(11.5 * d).weight(600), 120.0 * d);
                right -= w.w;
                a.g.say(&w, right, q.cy() - w.h / 2.0, level_colour(level));
                right -= 8.0 * d;
            }
            let x = q.x + 38.0 * d;
            let w = a.g.words(&t.label, font(13.5 * d).strike(done), right - x);
            a.g.say(&w, x, q.cy() - w.h / 2.0, white(if done { 0.5 } else { 0.95 }));
        }
    }
    /// The other side: what's on the card.
    fn draw_back(&mut self, a: &mut App, b: R) -> f32 {
        let d = a.dpi;
        let row = 36.0 * d;
        let mut y = b.y;
        let set = a.s.mini.clone();
        let options = [("Comes with the timer", "timer-reset", set.comes), ("Fades while you work", "eye", set.faint)];
        let rows = PARTS.iter().map(|p| (p.1, p.2, set.parts.iter().any(|x| x == p.0))).chain(options);
        for (i, (label, icon, on)) in rows.enumerate() {
            if i == PARTS.len() {
                a.g.fill(r(b.x, y + 5.0 * d, b.w, d.max(1.0)), white(0.1));
                y += 11.0 * d;
            }
            let q = r(b.x, y, b.w, row);
            let key = id(("mini part", i));
            a.ui.put(&a.g, key, q, Act::Tell(PART + i as u32)).mouse_only = true;
            let v = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.12);
            a.g.block(r(q.x - 4.0 * d, q.y, q.w + 8.0 * d, q.h), 9.0 * d, white(0.09 * v));
            let s = 17.0 * d;
            a.g.icon(icon, q.x + 8.0 * d, q.cy() - s / 2.0, s, 2.0, white(0.85));
            let w = a.g.words(label, font(13.5 * d), q.w - 90.0 * d);
            a.g.say(&w, q.x + 38.0 * d, q.cy() - w.h / 2.0, white(0.95));
            let k = a.ui.ease(key ^ 7, on as u8 as f32, 0.16);
            let t = r(q.right() - 36.0 * d, q.cy() - 10.0 * d, 36.0 * d, 20.0 * d);
            a.g.pill_shape(t, mix(white(0.18), accent(1.0), k));
            a.g.dot(t.x + 10.0 * d + 16.0 * d * k, t.cy(), 7.5 * d, mix(white(1.0), on_accent(), k));
            y += row;
        }
        y
    }
}
impl View for Mini {
    fn name(&self) -> &'static str {
        "mini"
    }
    fn sort(&self) -> Sort {
        Sort::Page
    }
    fn draw(&mut self, a: &mut App) {
        let d = a.dpi;
        let over = a.ui.mouse_in;
        let solid = a.ui.ease(id("mini solid"), if over || !a.s.mini.faint || self.back { 1.0 } else { 0.8 }, 0.24);
        a.g.save();
        a.g.fade(solid);
        if a.s.mini.pill && !self.back {
            self.draw_pill(a);
            return a.g.restore();
        }
        self.fill(a);
        let has = |p: &str| a.s.mini.parts.iter().any(|x| x == p);
        let mut l: Vec<(&str, f32)> = vec![];
        for (part, ..) in PARTS {
            match part {
                "timer" if has(part) => l.push((part, 52.0)),
                "music" if has(part) && a.playing.now.as_ref().is_some_and(|h| !h.title.is_empty()) => l.push((part, 72.0)),
                "scape" if has(part) => l.push((part, 38.0)),
                "todos" if has(part) => l.push((part, 32.0 * self.todos.len().max(1) as f32)),
                _ => {}
            }
        }
        let (pad, head, gap) = (16.0, 36.0, 21.0);
        let inside: f32 = if self.back {
            36.0 * 6.0 + 11.0
        } else if l.is_empty() {
            34.0
        } else {
            l.iter().map(|x| x.1).sum::<f32>() + gap * (l.len() - 1) as f32
        };
        let h = head + inside + pad;
        a.wish.size = Some(((WIDE + 2.0 * EDGE) * d, (h + 2.0 * EDGE) * d));
        let b = r(EDGE * d, EDGE * d, WIDE * d, h * d);
        a.g.shadow(b.moved(0.0, 7.0 * d), 18.0 * d, 0.55);
        a.g.block(b, 18.0 * d, card_ground());
        a.g.blend_frame(b.grow(-0.5 * d), 17.5 * d, d, (0.0, b.y), (0.0, b.bottom()), &[(0.0, white(0.22)), (1.0, white(0.07))]);

        // At the top: the clock, and the buttons while the mouse is on the card.
        let cy = b.y + (head / 2.0 + 2.0) * d;
        let x = b.x + pad * d;
        let show = a.ui.ease(id("mini buttons"), (over || self.back) as u8 as f32, 0.16);
        if self.back {
            let w = a.g.words("What's on it", font(13.5 * d).weight(650), 200.0 * d);
            a.g.say(&w, x, cy - w.h / 2.0, white(1.0));
        } else {
            let time = a.g.words(&clock(a.now), font(13.5 * d).weight(650).digits(), 100.0 * d);
            a.g.say(&time, x, cy - time.h / 2.0, white(1.0));
            let day = a.g.words(&short_day(a.now), font(12.5 * d), 140.0 * d);
            a.g.say(&day, x + time.w + 8.0 * d, cy - day.h / 2.0, [QUIET[0], QUIET[1], QUIET[2], QUIET[3] * (1.0 - show * 0.5)]);
            let t = a.t + (60 - a.now.rem_euclid(60)) as f64;
            a.ui.wake_at(t);
        }
        if show > 0.01 {
            a.g.save();
            a.g.fade(show);
            let s = 22.0 * d;
            let mut bx = b.right() - (pad - 5.0) * d - s;
            let l: &[(&str, &str, Act)] = &[
                ("x", "mini x", Act::Tell(AWAY)),
                ("minus", "mini less", Act::Tell(PILL)),
                (if self.back { "check" } else { "sliders-horizontal" }, "mini turn", Act::Tell(TURN)),
                ("maximize-2", "mini app", act(|a| a.show_main())),
            ];
            for (icon, key, act) in l {
                Self::round(a, id(*key), r(bx, cy - s / 2.0, s, s), icon, 0.0, act.clone());
                bx -= s + 3.0 * d;
            }
            a.g.restore();
        }
        let mut y = b.y + head * d;
        let inner = |y: f32, h: f32| r(x, y, (WIDE - pad * 2.0) * d, h * d);
        if self.back {
            self.draw_back(a, inner(y, inside));
            return a.g.restore();
        }
        if l.is_empty() {
            let w = a.g.words("Choose what's on it with the sliders above.", font(12.5 * d).lines(2), (WIDE - pad * 2.0) * d);
            a.g.say(&w, x, y, QUIET);
        }
        for (i, (part, h)) in l.iter().enumerate() {
            if i > 0 {
                a.g.fill(r(x, y + gap * d / 2.0, (WIDE - pad * 2.0) * d, d.max(1.0)), white(0.09));
                y += gap * d;
            }
            let q = inner(y, *h);
            a.ui.row = i as u32 + 1;
            match *part {
                "timer" => self.draw_timer(a, q),
                "music" => self.draw_music(a, q),
                "scape" => self.draw_scape(a, q),
                _ => self.draw_todos(a, q),
            }
            y += h * d;
        }
        a.g.restore();
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            PILL => {
                a.s.mini.pill = !a.s.mini.pill;
                self.back = false;
                a.sound(if a.s.mini.pill { Sound::Close } else { Sound::Popup });
            }
            TURN => {
                self.back = !self.back;
                a.sound(Sound::Choose);
            }
            AWAY => {
                a.sound(Sound::Close);
                // It came by itself: then it stays away until the next round.
                a.mini_no = std::mem::take(&mut a.mini_auto);
                a.close(true);
            }
            n if (TODO..TODO + 50).contains(&n) => {
                if let Some((t, at)) = self.todos.get_mut((n - TODO) as usize)
                    && at.is_none()
                {
                    *at = Some(a.t);
                    let t = t.clone();
                    a.later.push((act(move |a| a.tick(&t)), false));
                }
            }
            n if (TODO + 50..PART).contains(&n) => {
                if let Some((t, _)) = self.todos.get((n - TODO - 50) as usize) {
                    let (p, line) = (t.path.clone(), t.line);
                    a.sound(Sound::Select);
                    a.later.push((act(move |a| a.open_note(&p, Some(line))), true));
                }
            }
            n if n >= PART => {
                let i = (n - PART) as usize;
                let m = &mut a.s.mini;
                let on = match PARTS.get(i) {
                    Some(p) => {
                        let was = m.parts.len();
                        m.parts.retain(|x| x != p.0);
                        if m.parts.len() == was {
                            m.parts.push(p.0.into());
                        }
                        m.parts.len() > was
                    }
                    None if i == PARTS.len() => {
                        m.comes = !m.comes;
                        m.comes
                    }
                    None => {
                        m.faint = !m.faint;
                        m.faint
                    }
                };
                a.sound(if on { Sound::Tick } else { Sound::Untick });
            }
            _ => {}
        }
        a.s.dirty = true;
        a.ui.moving = true;
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, _a: &mut App, _m: Mouse) -> bool {
        false
    }
}
/// "Fri 25 Dec"
fn short_day(now: i64) -> String {
    let (_, m, d) = civil(now);
    format!("{} {d} {}", &WEEKDAYS[weekday(now) as usize][..3], &MONTHS[m as usize - 1][..3])
}

/* ---------- A picture on top ---------- */

/// Pictures that stay above other programs.
pub struct Keep {
    list: Vec<String>,
    at: usize,
    eye: Eye,
    pic: Option<(usize, Rc<Pic>)>,
    /// Width of the picture, in units that don't depend on the screen.
    wide: f32,
    /// How solid it is, from 0.1 to 1.
    solid: f32,
    /// Clicks go through it to the program below, so you can trace over it.
    trace: bool,
    said: Option<(String, f64)>,
    /// Its corner is being pulled.
    pull: bool,
    /// Where the mouse was when the wheel turned: that point stays where it is.
    hold: (f32, f32),
}
const GRIP: u32 = 90;
const LOCK: u32 = 91;
const GONE: u32 = 92;
impl Keep {
    fn tools(&self, wide: f32) -> Vec<Tool> {
        // As many as there's room for, the most useful first.
        let n = ((wide - 20.0) / 34.0).floor().max(0.0) as usize;
        let mut l = vec![Tool::Trace, Tool::Mirror, Tool::Grey, Tool::Grid, Tool::Squint, Tool::Sight];
        if self.list.len() > 1 {
            l.splice(0..0, [Tool::Back, Tool::Next]);
        }
        l.truncate(n);
        if l.first() == Some(&Tool::Back)
            && let Some(i) = l.iter().position(|t| *t == Tool::Next)
        {
            // One arrow at each end.
            let t = l.remove(i);
            l.push(t);
        }
        l
    }
    fn tell(&mut self, a: &App, t: String) {
        self.said = Some((t, a.t));
    }
    fn size_by(&mut self, a: &mut App, by: f32) {
        let was = self.wide;
        self.wide = (was * by).within(110.0, 2400.0);
        if self.wide == was {
            a.sound(Sound::End);
        }
        a.s.mini.keep_wide = self.wide;
        a.s.dirty = true;
        a.ui.moving = true;
    }
    fn solid_by(&mut self, a: &mut App, by: f32) {
        self.solid = ((self.solid + by) * 20.0).round() / 20.0;
        self.solid = self.solid.within(0.1, 1.0);
        self.tell(a, format!("{:.0} % solid", self.solid * 100.0));
        a.ui.moving = true;
    }
    fn go(&mut self, a: &mut App, d: i32) {
        self.at = (self.at as i32 + d).rem_euclid(self.list.len() as i32) as usize;
        a.sound(Sound::Move);
        a.ui.moving = true;
    }
}
impl View for Keep {
    fn name(&self) -> &'static str {
        "keep"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn draw(&mut self, a: &mut App) {
        let d = a.dpi;
        let p = &self.list[self.at];
        let src = if Path::new(p).is_absolute() { Src::File(p.into(), 0) } else { a.file_src(p) };
        if self.pic.as_ref().is_none_or(|x| x.0 != self.at) {
            match a.pics.get(&src, Size::Whole) {
                Some(p) => self.pic = Some((self.at, p)),
                None if a.pics.failed(&src, Size::Whole) => self.tell(a, "This picture can't be shown.".into()),
                None => a.ui.moving = true,
            }
        }
        let shape = self.pic.as_ref().map_or(1.5, |p| p.1.shape());
        let (w, h) = (self.wide * d, (self.wide * d / shape).max(40.0 * d));
        let b = r(EDGE * d, EDGE * d, w, h);
        a.wish.size = Some((w + 2.0 * EDGE * d, h + 2.0 * EDGE * d));
        a.wish.anchor = Some(if self.pull { (0.0, 0.0) } else { self.hold });
        let lock = r(b.x + 8.0 * d, b.y + 8.0 * d, 30.0 * d, 30.0 * d);
        let mut over = a.ui.mouse_in;
        if self.trace {
            // Everything goes through it except its little lock, so it has to see for itself where the mouse is.
            let (x, y) = a.os.pointer();
            let (x, y) = ((x - a.wish.place[0]) as f32, (y - a.wish.place[1]) as f32);
            let on = lock.grow(5.0 * d).has(x, y);
            a.wish.through = !on;
            over = false;
            let t = a.t + 0.1;
            a.ui.wake_at(t);
        }
        let solid = a.ui.ease(id("keep solid"), self.solid, 0.12);
        a.g.shadow(b.moved(0.0, 6.0 * d), 15.0 * d, 0.5 * solid);
        let squint = a.ui.ease(id("keep squint"), self.eye.squint as u8 as f32, 0.3);
        let radius = 9.0 * d;
        match &self.pic {
            Some((_, p)) => {
                let eye = self.eye;
                a.g.look_at(p, b, b, radius, solid, &eye, squint);
                let k = a.ui.ease(id("keep grid"), 1.0, 0.0) * solid;
                a.g.clip(b);
                a.g.draw_grid(eye.grid, b, d, k);
                a.g.unclip();
            }
            None => a.g.block(b, radius, card_ground()),
        }
        a.g.frame(b.grow(-0.5 * d), radius, d, white(0.16 * solid));
        a.ui.row = 1;
        if self.trace {
            let key = id("keep lock");
            a.ui.put(&a.g, key, lock, Act::Tell(LOCK)).mouse_only = true;
            a.g.dot(lock.cx(), lock.cy(), lock.w / 2.0, accent(1.0));
            let s = 15.0 * d;
            a.g.icon("lock", lock.cx() - s / 2.0, lock.cy() - s / 2.0, s, 2.3, on_accent());
        }
        // The tools, while the mouse is on it.
        let show = a.ui.ease(id("keep tools"), (over && !self.pull) as u8 as f32, 0.16);
        if show > 0.01 {
            let l = self.tools(self.wide);
            let l: Vec<(Tool, bool, &str)> = l.into_iter().map(|t| (t, self.eye.on(t), self.eye.label(t))).collect();
            if !l.is_empty() {
                a.draw_tools("keep tool", (b.cx(), b.bottom() - 40.0 * d), 28.0 * d, &l, 0, None, show);
            }
            a.g.save();
            a.g.fade(show);
            let s = 26.0 * d;
            let q = r(b.right() - s - 8.0 * d, b.y + 8.0 * d, s, s);
            a.g.dot(q.cx(), q.cy(), s / 2.0, night(0.62));
            Mini::round(a, id("keep away"), q, "x", 0.06, Act::Tell(GONE));
            // The corner to pull.
            let c = r(b.right() - 20.0 * d, b.bottom() - 20.0 * d, 24.0 * d, 24.0 * d);
            a.ui.put(&a.g, id("keep grip"), c, Act::Tell(GRIP)).mouse_only = true;
            for k in [5.0, 10.0] {
                a.g.line(
                    b.right() - (k + 4.0) * d,
                    b.bottom() - 4.0 * d,
                    b.right() - 4.0 * d,
                    b.bottom() - (k + 4.0) * d,
                    1.6 * d,
                    white(0.9),
                );
            }
            a.g.restore();
        }
        if let Some((t, t0)) = &self.said {
            let left = 1.6 - (a.t - t0);
            if left <= 0.0 {
                self.said = None;
            } else {
                let k = (left / 0.25).min(1.0) as f32;
                if k < 1.0 {
                    a.ui.moving = true;
                } else {
                    let t = a.t + left - 0.25;
                    a.ui.wake_at(t);
                }
                let w = a.g.words(t, font(14.0 * d).weight(600), b.w - 40.0 * d);
                let q = r(b.cx() - w.w / 2.0 - 14.0 * d, b.cy() - 17.0 * d, w.w + 28.0 * d, 34.0 * d);
                a.g.pill_shape(q, night(0.8 * k));
                a.g.say(&w, q.x + 14.0 * d, q.cy() - w.h / 2.0, white(k));
            }
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            GRIP => {}
            GONE => {
                a.sound(Sound::Close);
                a.close(true);
            }
            LOCK => {
                self.trace = false;
                self.solid = 1.0;
                a.sound(Sound::Untick);
                self.tell(a, "You can hold it again".into());
            }
            n => match self.tools(self.wide).get(n as usize) {
                Some(Tool::Back) => self.go(a, -1),
                Some(Tool::Next) => self.go(a, 1),
                Some(Tool::Trace) => {
                    self.trace = true;
                    self.solid = self.solid.min(0.5);
                    a.sound(Sound::Tick);
                    self.tell(a, "Clicks go through it now".into());
                }
                Some(t) => {
                    let t = *t;
                    self.eye.press(t);
                    a.sound(if self.eye.on(t) { Sound::Tick } else { Sound::Untick });
                }
                None => {}
            },
        }
        a.ui.moving = true;
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        if a.ui.mods.0 {
            return self.solid_by(a, -dy * 0.1);
        }
        let (x, y) = a.ui.mouse();
        self.hold = ((x / a.g.w).within(0.0, 1.0), (y / a.g.h).within(0.0, 1.0));
        self.size_by(a, (-dy * 0.12).exp());
    }
    fn key(&mut self, _a: &mut App, _p: Press) -> bool {
        false
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) if a.ui.under(x, y).is_some_and(|s| s.id == id("keep grip")) => {
                self.pull = true;
                true
            }
            Mouse::Move(x, _) if self.pull => {
                let d = a.dpi;
                let by = ((x - EDGE * d) / d).within(110.0, 2400.0) / self.wide;
                self.size_by(a, by);
                true
            }
            Mouse::Up(..) => std::mem::take(&mut self.pull),
            _ => false,
        }
    }
}

impl App {
    /// Opens the mini window, or puts it away.
    pub fn switch_mini(&mut self) {
        if self.pane_open(Which::Mini) {
            self.mini_no = std::mem::take(&mut self.mini_auto);
            self.sound(Sound::Close);
            if self.in_front {
                self.toasts.with("picture-in-picture", "The mini window is closed.", Act::None);
            }
            return self.close_pane(Which::Mini);
        }
        if self.open_mini() {
            self.s.add("mini");
            self.sound(Sound::Popup);
            if self.in_front {
                self.toasts.with("picture-in-picture", "It stays above other programs, and hides while you're here.", Act::None);
            }
        }
    }
    pub fn open_mini(&mut self) -> bool {
        self.mini_auto = false;
        let (at, dpi) = self.place_for(self.s.mini.at, (WIDE + 2.0 * EDGE, 240.0), (1.0, 1.0));
        let ok = self.open_pane(Which::Mini, at, dpi, false, Box::new(Mini::default()));
        if ok && let Some(i) = self.pane_at(Which::Mini) {
            self.panes[i].anchor = self.anchor_of(self.panes[i].at);
        }
        ok
    }
    /// Where a small window goes: where it was the last time, or in a corner of the screen. corner goes from 0 to 1.
    fn place_for(&self, was: Option<[i32; 2]>, (w, h): (f32, f32), corner: (f32, f32)) -> ([i32; 4], f32) {
        let s = was.map_or_else(|| self.os.screen(), |p| self.os.screen_at(p[0] + 40, p[1] + 40));
        let d = s.dpi;
        let (w, h) = ((w * d) as i32, (h * d) as i32);
        let along = |i: usize, size: i32, k: f32| {
            let (low, high) = room(size, s.free[i], s.free[i + 2], EDGE * d, d);
            (low + (high - low) * k) as i32
        };
        let [x, y] = was.unwrap_or([along(0, w, corner.0), along(1, h, corner.1)]);
        (inside([x, y, w, h], s.free, EDGE * d, d), d)
    }
    /// Which side of a small window stays when it gets larger: the one that's closer to an edge of the screen.
    pub fn anchor_of(&self, at: [i32; 4]) -> (f32, f32) {
        let s = self.os.screen_at(at[0] + at[2] / 2, at[1] + at[3] / 2);
        let side = |x: i32, w: i32, from: i32, all: i32| if x + w / 2 > from + all / 2 { 1.0 } else { 0.0 };
        (side(at[0], at[2], s.free[0], s.free[2]), side(at[1], at[3], s.free[1], s.free[3]))
    }
    /// You put a small window somewhere else.
    pub fn pane_put(&mut self, which: Which, at: [i32; 4]) {
        let anchor = self.anchor_of(at);
        if let Some(i) = self.pane_at(which) {
            self.panes[i].anchor = anchor;
        }
        let to = Some([at[0], at[1]]);
        match which {
            Which::Mini => self.s.mini.at = to,
            Which::Keep => self.s.mini.keep_at = to,
            Which::Answer => self.s.answer_at = to,
            _ => return,
        }
        self.s.dirty = true;
    }
    /// Lets the mini window come and go by itself with the timer, and hides it while you're in the app.
    pub fn tend_mini(&mut self) {
        let runs = self.timer_runs();
        if self.s.mini.comes && runs && !self.in_front && self.framed && !self.pane_open(Which::Mini) && !self.mini_no {
            self.mini_auto = self.open_mini();
        }
        if !runs {
            self.mini_no = false;
            if std::mem::take(&mut self.mini_auto) {
                self.close_pane(Which::Mini);
            }
        }
    }
    /// The app got to the front, or something else did.
    pub fn mini_hides(&mut self, front: bool) {
        if let Some(i) = self.pane_at(Which::Mini) {
            self.panes[i].hidden = front;
            self.panes[i].due = 0.0;
        }
    }
    /// The big window was closed, but something still has to happen: it says so, the first times or if there's a reason you may not think of.
    pub fn say_resting(&mut self) {
        let small = [Which::Mini, Which::Keep].iter().any(|w| self.pane_open(*w));
        let rings = self.next_alarm().map(|(x, left, _)| (x.title.clone(), left, x.at));
        let about = match rings {
            Some((title, left, at)) if left < DAY / 2 => {
                let what = if title.is_empty() { "Your timer".into() } else { format!("“{}”", capital(&title)) };
                format!("{what} still rings at {}.", clock(at))
            }
            _ if self.s.rested >= 2 => return,
            _ if small => "Until you close the small window.".into(),
            _ if !self.s.quick_key.is_empty() => format!("{} still opens the quick bar.", self.s.quick_key.replace('+', " + ")),
            _ if !self.s.hotkey.is_empty() => format!("{} brings it back.", self.s.hotkey.replace('+', " + ")),
            _ => return,
        };
        self.s.rested += 1;
        self.s.dirty = true;
        self.say_out(
            "moon",
            "Bowerbird goes on out of sight",
            &about,
            vec![("Quit".into(), act(|a| a.asks.push("quit"))), ("Fine".into(), Act::None)],
            act(|a| a.asks.push("front")),
            9.0,
        );
    }
    /// The next place to listen to, after the one that's on.
    pub fn next_place(&mut self) {
        let l: Vec<String> =
            crate::scapes::mix::PLACES.iter().map(|p| p.name.to_string()).chain(self.s.scape.own.iter().map(|m| m.name.clone())).collect();
        let i = l.iter().position(|n| *n == self.scape_name()).map_or(0, |i| (i + 1) % l.len());
        self.play_place(&l[i]);
    }
    /// Keeps pictures above other programs, starting with one of them.
    pub fn keep_on_top(&mut self, list: Vec<String>, at: usize) {
        if list.is_empty() {
            return self.sound(Sound::End);
        }
        let list: Vec<String> = list
            .into_iter()
            .map(|p| if Path::new(&p).is_absolute() { p } else { self.v.full(&p).to_string_lossy().into_owned() })
            .collect();
        let wide = self.s.mini.keep_wide.within(110.0, 2400.0);
        let (place, dpi) = self.place_for(self.s.mini.keep_at, (wide + 2.0 * EDGE, wide / 1.5 + 2.0 * EDGE), (1.0, 0.12));
        let k = Keep {
            at: at.min(list.len() - 1),
            list,
            eye: Eye::default(),
            pic: None,
            wide,
            solid: 1.0,
            trace: false,
            said: None,
            pull: false,
            hold: (0.5, 0.5),
        };
        if self.open_pane(Which::Keep, place, dpi, false, Box::new(k)) {
            self.s.add("kept");
            self.sound(Sound::Popup);
            self.toasts.with(
                "picture-in-picture",
                "It stays above other programs. Drag it anywhere, and turn the wheel for its size.",
                Act::None,
            );
        }
    }
    /// Keeps the picture you copied above other programs, a cut-out of the screen for example.
    pub fn keep_copied(&mut self) {
        let Some(png) = self.os.paste_picture() else {
            self.sound(Sound::Problem);
            return self.toasts.problem("There's no picture among the things you copied.");
        };
        let folder = self.data.join("kept");
        let _ = std::fs::create_dir_all(&folder);
        // Only the last few stay.
        let mut old: Vec<_> = std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()).collect();
        old.sort();
        for p in old.iter().rev().skip(11) {
            let _ = std::fs::remove_file(p);
        }
        let path = folder.join(format!("{}.png", self.now));
        if std::fs::write(&path, png).is_err() {
            return self.toasts.problem("The picture couldn't be saved.");
        }
        self.keep_on_top(vec![path.to_string_lossy().into_owned()], 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days() {
        assert_eq!(short_day(days_from(2026, 12, 25) * DAY + 3600), "Fri 25 Dec");
    }
}
