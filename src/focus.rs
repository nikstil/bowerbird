//! A study timer: for what, for how long, and what came of it.
use crate::{
    app::*,
    base::*,
    gfx::*,
    pages::*,
    pics::*,
    sounds::Sound,
    store::{Going, Timer},
    ui::*,
    vault::*,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Work,
    Rest,
    /// The break is over. The next round waits until you're back.
    Ready,
    Done,
}
/// A round that runs, or the break after it.
pub struct Run {
    pub phase: Phase,
    pub set: Timer,
    pub round: u32,
    pub left: f64,
    all: f64,
    seen: f64,
    pub paused: bool,
    /// Seconds of work so far, and those not written down yet.
    pub worked: f64,
    owed: f64,
    pub ticked: usize,
    shown: Option<(u32, u8)>,
}
/// How long a break is. A long round gets a longer one.
pub fn rest_after(minutes: u32) -> u32 {
    if minutes >= 45 { 10 } else { 5 }
}
/// "24:59"
pub fn digits(left: f64) -> String {
    let s = left.max(0.0).ceil() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}
/// "1 h 20 min"
pub fn spent(secs: u32) -> String {
    let m = secs / 60;
    match (m / 60, m % 60) {
        (0, 0) => {
            if secs == 0 {
                "nothing".into()
            } else {
                "less than a minute".into()
            }
        }
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

impl App {
    /* ---------- Running ---------- */

    /// Goes on with what was running when the app closed: it waits, so nothing counts that you didn't do.
    pub fn timer_back(&mut self) {
        let Some(g) = self.s.going.clone() else { return };
        if !(0..12 * 3600).contains(&(self.now - g.at)) {
            self.s.going = None;
            self.s.dirty = true;
            return;
        }
        let all = if g.rest { rest_after(g.set.minutes) } else { g.set.minutes } as f64 * 60.0;
        self.timer = Some(Run {
            phase: if g.rest { Phase::Rest } else { Phase::Work },
            round: g.round,
            left: g.left as f64,
            all,
            seen: self.t,
            paused: self.now - g.at > 60,
            worked: g.worked as f64,
            owed: 0.0,
            ticked: 0,
            shown: None,
            set: g.set,
        });
    }
    pub fn timer_start(&mut self) {
        let set = self.s.timer.clone();
        let all = set.minutes as f64 * 60.0;
        self.timer = Some(Run {
            phase: Phase::Work,
            round: 1,
            left: all,
            all,
            seen: self.t,
            paused: false,
            worked: 0.0,
            owed: 0.0,
            ticked: 0,
            shown: None,
            set,
        });
        self.used = self.t;
        self.sound(Sound::Choose);
        self.timer_changed();
    }
    pub fn timer_pause(&mut self) {
        self.tend_timer();
        let t = self.t;
        let Some(r) = &mut self.timer else { return };
        if matches!(r.phase, Phase::Ready | Phase::Done) {
            return self.timer_next();
        }
        r.paused = !r.paused;
        r.seen = t;
        self.used = t;
        self.sound(Sound::Choose);
        self.timer_changed();
    }
    /// The next round, also when the break isn't over yet.
    pub fn timer_next(&mut self) {
        let t = self.t;
        let Some(r) = &mut self.timer else { return };
        if r.phase == Phase::Done {
            return self.timer_start();
        }
        if r.phase == Phase::Work {
            return;
        }
        r.phase = Phase::Work;
        r.round += 1;
        r.all = r.set.minutes as f64 * 60.0;
        r.left = r.all;
        r.seen = t;
        r.paused = false;
        self.used = t;
        self.sound(Sound::Choose);
        self.timer_changed();
    }
    /// Stops early. What you did counts.
    pub fn timer_runs(&self) -> bool {
        self.timer.as_ref().is_some_and(|r| r.phase != Phase::Done)
    }
    pub fn timer_stop(&mut self) {
        self.tend_timer();
        self.write_down();
        let Some(r) = &mut self.timer else { return };
        if r.worked >= 60.0 && r.phase != Phase::Done {
            r.phase = Phase::Done;
            r.left = 0.0;
        } else {
            self.timer = None;
        }
        self.sound(Sound::Back);
        self.timer_changed();
        if self.s.session.on {
            self.session_over();
        }
    }
    pub fn timer_close(&mut self) {
        self.timer = None;
        self.s.session.on = false;
        self.sound(Sound::Back);
        self.timer_changed();
    }
    fn write_down(&mut self) {
        let day = iso(self.now);
        let Some(r) = &mut self.timer else { return };
        let n = r.owed as u32;
        if n > 0 {
            r.owed -= n as f64;
            *self.s.study.entry(day).or_default().entry(r.set.what.clone()).or_default() += n;
            self.s.dirty = true;
        }
    }
    pub fn timer_changed(&mut self) {
        self.panes_stale();
        self.write_down();
        let now = self.now;
        self.s.going = self.timer.as_ref().filter(|r| matches!(r.phase, Phase::Work | Phase::Rest)).map(|r| Going {
            set: r.set.clone(),
            round: r.round,
            rest: r.phase == Phase::Rest,
            left: r.left as f32,
            worked: r.worked as f32,
            at: now,
        });
        self.s.dirty = true;
        self.ui.moving = true;
        self.taskbar();
        if self.views.is_empty() || self.top_view().is_some_and(|v| v.name() == "focus") {
            self.renew_info();
        }
        for i in 0..self.views.len() {
            if self.views[i].view.as_ref().is_some_and(|v| v.name() == "focus") {
                self.with(i, |v, a| v.changed(a));
            }
        }
    }
    /// The program's picture on the taskbar fills up as the time goes by.
    fn taskbar(&mut self) {
        let now = self.timer.as_ref().filter(|r| matches!(r.phase, Phase::Work | Phase::Rest)).map(|r| {
            (
                ((1.0 - r.left / r.all) * 100.0) as u32,
                if r.paused {
                    2
                } else if r.phase == Phase::Rest {
                    1
                } else {
                    0
                },
            )
        });
        if let Some(r) = &mut self.timer {
            if r.shown == now {
                return;
            }
            r.shown = now;
        }
        self.os.progress(now);
    }
    /// Lets the time go by. Runs with every picture, and every two seconds while the window is out of sight.
    pub fn tend_timer(&mut self) {
        let t = self.t;
        let Some(r) = &mut self.timer else { return };
        let gone = (t - r.seen).max(0.0);
        r.seen = t;
        if r.paused || !matches!(r.phase, Phase::Work | Phase::Rest) {
            return;
        }
        if gone > 60.0 {
            return;
        }
        // The computer slept meanwhile.
        let did = gone.min(r.left);
        r.left -= gone;
        if r.phase == Phase::Work {
            r.worked += did;
            r.owed += did;
        }
        if r.left > 0.0 {
            if r.owed >= 30.0 {
                self.write_down();
                let now = self.now;
                if let (Some(g), Some(r)) = (&mut self.s.going, &self.timer) {
                    g.left = r.left as f32;
                    g.worked = r.worked as f32;
                    g.at = now;
                }
            }
            self.taskbar();
            return;
        }
        let (was, set, round) = (r.phase, r.set.clone(), r.round);
        let rest = rest_after(set.minutes);
        r.left = 0.0;
        if was == Phase::Rest {
            r.phase = Phase::Ready;
        } else if round >= set.rounds {
            r.phase = Phase::Done;
        } else {
            r.phase = Phase::Rest;
            r.all = rest as f64 * 60.0;
            r.left = r.all;
        }
        let (phase, worked) = (r.phase, r.worked as u32);
        self.audio.held = false;
        self.ring_out(if was == Phase::Rest { Sound::Home } else { Sound::Trophy });
        if !self.in_front {
            self.os.flash();
        }
        self.timer_changed();
        if phase == Phase::Done {
            self.s.add("focus");
            if self.s.session.on {
                self.s.add("over");
                self.session_over();
                self.check_trophies();
                return;
            }
            self.check_trophies();
        }
        let seen = self.in_front && self.top_view().is_some_and(|v| v.name() == "focus");
        if !seen {
            let of = if set.what.is_empty() { String::new() } else { format!(" for {}", self.study_name(&set.what)) };
            let said = match phase {
                Phase::Rest => format!("Time for a break: {}.", crate::base::amount(rest as usize, "minute")),
                Phase::Ready => format!("The break is over. Ready for round {}?", round + 1),
                _ => format!("Time's up. You worked {}{of}.", spent(worked)),
            };
            self.toasts.hurry(self.t);
            self.toasts.with("timer", &said, act(|a| a.open_focus(None)));
        }
    }

    /* ---------- What came of it ---------- */

    /// What you study for: a note, a tile, or an exam in a note ("Projects/Exams.md#Art History").
    pub fn study_name(&self, what: &str) -> String {
        if what.is_empty() {
            "Something else".into()
        } else if let Some((_, name)) = what.split_once(".md#") {
            name.into()
        } else if self.v.note(what).is_some() {
            stem(what).to_string()
        } else {
            self.things.find(what).map_or_else(|| last(what).trim_end_matches(".md").to_string(), |t| t.title.clone())
        }
    }
    pub fn studied_on(&self, day: i64) -> u32 {
        self.s.study.get(&iso(day * DAY)).map_or(0, |d| d.values().sum())
    }
    /// The last days up to today, the oldest first.
    pub fn studied_days(&self, n: i64) -> Vec<(i64, u32)> {
        let today = self.now.div_euclid(DAY);
        (0..n)
            .map(|i| {
                let d = today - n + 1 + i;
                (d, self.studied_on(d))
            })
            .collect()
    }
    /// For what, in these days, the most first.
    pub fn studied_for(&self, days: &[(i64, u32)]) -> Vec<(String, u32)> {
        let mut m: BTreeMap<&str, u32> = BTreeMap::new();
        for (d, _) in days {
            if let Some(x) = self.s.study.get(&iso(d * DAY)) {
                for (k, n) in x {
                    *m.entry(k).or_default() += n;
                }
            }
        }
        let mut l: Vec<(String, u32)> = m.into_iter().map(|(k, n)| (k.to_string(), n)).collect();
        l.sort_by(|a, b| b.1.cmp(&a.1));
        l
    }
    /// "2 h for Art History, 40 min for My Shed"
    pub fn studied_said(&self, days: &[(i64, u32)], most: usize) -> String {
        let l = self.studied_for(days);
        let mut out: Vec<String> = l
            .iter()
            .take(most)
            .map(|(k, n)| format!("{} for {}", spent(*n), if k.is_empty() { "something else".into() } else { self.study_name(k) }))
            .collect();
        if l.len() > most {
            out.push(format!("{} more", l.len() - most));
        }
        out.join(", ")
    }

    /* ---------- What you see of it ---------- */

    pub fn open_focus(&mut self, what: Option<&str>) {
        if let Some(w) = what
            && self.timer.as_ref().is_none_or(|r| r.phase == Phase::Done)
        {
            self.timer = None;
            self.s.timer.what = w.into();
            self.s.dirty = true;
        }
        if self.top_view().is_some_and(|v| v.name() == "focus") {
            return;
        }
        self.page(FocusPage::default());
    }
    /// What the small clock in the top bar says, and how much of it is left.
    pub fn timer_said(&mut self) -> Option<(String, f32, bool)> {
        let r = self.timer.as_ref()?;
        let out = match r.phase {
            Phase::Work | Phase::Rest => (digits(r.left), (r.left / r.all) as f32, r.phase == Phase::Rest),
            Phase::Ready => ("Ready".into(), 1.0, true),
            Phase::Done => return None,
        };
        if !r.paused && r.phase != Phase::Ready {
            let t = self.t + (r.left.fract() + 0.01).min(1.0);
            self.ui.wake_at(t);
        }
        Some(out)
    }
    pub fn draw_timer_pill(&mut self, right: f32, y: f32, h: f32) -> f32 {
        if self.views.iter().any(|l| !l.closing && l.view.as_ref().is_none_or(|v| v.name() == "focus")) {
            return right;
        }
        let Some((said, part, rest)) = self.timer_said() else { return right };
        let paused = self.timer.as_ref().is_some_and(|r| r.paused);
        let u = self.u;
        let t = font(self.m(13.0, 17.0)).weight(600).digits();
        let d = h * 0.44;
        let tw = self.g.wide(&"0".repeat(said.len().max(4)), t);
        let b = r(right - tw - d - 38.0 * u, y + h * 0.08, tw + d + 38.0 * u, h * 0.84);
        let key = id("timer pill");
        let hot = self.ui.ease(key ^ 3, (self.ui.hot(key) || self.ui.lit(key)) as u8 as f32, 0.15);
        self.g.block(b, b.h, white(0.13 + 0.14 * hot));
        let (cx, cy) = (b.x + 12.0 * u + d / 2.0, b.cy());
        let w = self.m(2.0, 3.0);
        self.g.ring(cx, cy, d / 2.0 - w / 2.0, w, white(0.24));
        let c = if rest { REST } else { white(1.0) };
        if paused {
            let s = d * 0.56;
            self.g.icon("pause", cx - s / 2.0, cy - s / 2.0, s, 3.0, white(1.0));
        } else {
            self.g.arc(cx, cy, d / 2.0 - w / 2.0, part, w, c);
        }
        self.g.text(&said, b.x + 12.0 * u + d + 9.0 * u, cy - t.size * 0.665, t, tw + 6.0, white(if paused { 0.7 } else { 1.0 }));
        self.ui.put(&self.g, key, b, act(|a| a.open_focus(None)));
        self.ring(key, b, b.h / 2.0);
        b.x - 16.0 * u
    }
    /// The last seven days as bars. The one you point at says what it was for.
    pub fn draw_week(&mut self, b: R, of: &'static str, small: bool) {
        let days = self.studied_days(7);
        let u = self.u;
        let most = days.iter().map(|d| d.1).max().unwrap_or(0).max(1800) as f32;
        let size = if small { self.m(10.5, 13.5) } else { self.m(12.0, 15.0) };
        let foot = size * 1.33 + 7.0 * u;
        let head = if small { 0.0 } else { size * 1.33 + 5.0 * u };
        let step = b.w / 7.0;
        let bw = (step * 0.46).min(self.m(24.0, 40.0));
        let room = b.h - foot - head;
        let base = b.bottom() - foot;
        let grow = glide(self.ui.ease_from(id((of, "grown")), 0.0, 1.0, 0.6));
        self.g.line(b.x, base + 0.5, b.right(), base + 0.5, self.px().max(1.0), white(0.16));
        for (i, (d, n)) in days.iter().enumerate() {
            let cx = b.x + step * (i as f32 + 0.5);
            let key = id((of, i));
            let place = r(cx - step / 2.0, b.y, step, b.h);
            if !small {
                let day = *d;
                let to = act(move |a| a.open_studied(day));
                let s = self.ui.put(&self.g, key, place, to);
                s.mouse_only = true;
            }
            let hot = !small && self.ui.hot(key);
            let today = i == 6;
            let k = self.ui.ease(key ^ 3, if hot { 1.0 } else { 0.0 }, 0.12);
            let high = if *n == 0 { 0.0 } else { (room * *n as f32 / most * grow).max(4.0 * u) };
            let c = mix(white(if today { 0.96 } else { 0.42 }), white(1.0), k);
            if high > 0.0 {
                let q = r(cx - bw / 2.0, base - high, bw, high);
                let rad = (4.0 * self.px()).min(high);
                self.g.block(q, rad, c);
                if high > rad * 2.0 {
                    self.g.fill(r(q.x, base - rad, bw, rad), c);
                }
                if !small && *n >= 60 && (today || hot || *n as f32 == most) {
                    let (h, m) = (n / 3600, n % 3600 / 60);
                    let t = if h > 0 { format!("{h}:{m:02} h") } else { format!("{m} min") };
                    self.g.text(&t, cx - step, q.y - size * 1.33 - 4.0 * u, font(size).weight(600).centre(), step * 2.0, white(0.95));
                }
            }
            let name = if today { "Today" } else { &WEEKDAYS[weekday(d * DAY)][..3] };
            let wide = if small { 1 } else { 5 };
            let name: String = if small { WEEKDAYS[weekday(d * DAY)].chars().take(wide).collect() } else { name.into() };
            self.g.text(
                &name,
                cx - step,
                base + 7.0 * u,
                font(size).weight(if today { 600 } else { 400 }).centre(),
                step * 2.0,
                white(if today { 0.95 } else { 0.62 }),
            );
        }
    }
    /// On Welcome: the week, and how long it was together.
    pub fn draw_studied_card(&mut self, inner: R, kicker: Type) {
        let days = self.studied_days(7);
        let all: u32 = days.iter().map(|d| d.1).sum();
        let u = self.u;
        self.g.text("Focus, last 7 days", inner.x, inner.y, kicker, inner.w, QUIET);
        let big = self.m(20.0, 30.0);
        let y = inner.y + kicker.size * 1.33 + 2.0 * u;
        self.g.text(&spent(all), inner.x, y, font(big).weight(500), inner.w, white(1.0));
        let top = y + big * 1.33 + 6.0 * u;
        self.draw_week(r(inner.x - 6.0 * u, top, inner.w + 12.0 * u, inner.bottom() - top + 3.0 * u), "studied", true);
    }
    /// What you can work on: classes, projects and your own pages, what you used last first.
    pub fn subjects(&self) -> Vec<Subject> {
        let mut l: Vec<(usize, Subject)> = vec![];
        let place = |id: &str| {
            self.s
                .study
                .values()
                .rev()
                .position(|d| d.contains_key(id))
                .or_else(|| self.s.opened.iter().position(|o| o.0 == id).map(|n| n + 100))
                .unwrap_or(9999)
        };
        for t in self.things.own.iter().filter(|t| t.sort == crate::things::Sort::Page) {
            l.push((place(&t.id), Subject { id: t.id.clone(), title: t.title.clone(), src: t.cover.clone().unwrap_or(t.art.clone()) }));
        }
        for p in self
            .v
            .notes_in("School")
            .into_iter()
            .filter(|p| self.v.is_class(p))
            .chain(self.v.notes_in("Projects").into_iter().filter(|p| !self.v.is_index(p)))
        {
            let i = self.note_item(&p);
            l.push((place(&p), Subject { src: i.picture().clone(), title: i.title, id: p }));
        }
        // An exam that isn't a note of its own is still something to study for.
        for e in self.facts.exams.iter().filter(|e| e.due.at >= self.now - DAY && !fold(&e.title).contains(&fold(stem(&e.path)))) {
            let id = format!("{}#{}", e.path, e.title);
            let art = ["trails", "facets", "contours", "lights"][(crate::paint::seed_of(&e.title) % 4) as usize];
            l.push((place(&id).min(50), Subject { src: Src::Paint(art, e.title.clone(), None), title: e.title.clone(), id }));
        }
        l.sort_by_key(|x| x.0);
        let mut l: Vec<Subject> = l.into_iter().map(|x| x.1).collect();
        let on = self.s.timer.what.clone();
        if !on.is_empty()
            && !l.iter().take(7).any(|s| s.id == on)
            && let Some(i) = self.item_of(&on)
        {
            l.retain(|s| s.id != on);
            l.insert(0, Subject { src: i.picture().clone(), title: i.title.clone(), id: on });
        }
        l.truncate(7);
        l
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        assert_eq!(spent(0), "nothing");
        assert_eq!(spent(59), "less than a minute");
        assert_eq!(spent(60), "1 min");
        assert_eq!(spent(3600), "1 h");
        assert_eq!(spent(4830), "1 h 20 min");
        assert_eq!(digits(1500.0), "25:00");
        assert_eq!(digits(1499.2), "25:00");
        assert_eq!(digits(59.9), "1:00");
        assert_eq!(digits(-3.0), "0:00");
        assert_eq!((rest_after(25), rest_after(45)), (5, 10));
    }
}
/// The colour of a break.
pub const REST: Colour = [0.45, 0.86, 0.66, 1.0];
#[derive(Clone)]
pub struct Subject {
    pub id: String,
    pub title: String,
    pub src: Src,
}

#[derive(Default)]
pub struct FocusPage {
    list: Vec<Subject>,
    todos: Vec<Todo>,
    body: Body,
    begun: bool,
}
const LONG: [u32; 5] = [15, 25, 45, 60, 90];
impl FocusPage {
    fn fill(&mut self, a: &mut App) {
        self.list = a.subjects();
        let what = a.timer.as_ref().map(|r| r.set.what.clone()).unwrap_or(a.s.timer.what.clone());
        let l = if a.v.note(&what).is_some() {
            a.v.todos_in(&what, a.now)
        } else if a.timer.is_some() {
            a.facts.todos.iter().take(5).cloned().collect()
        } else {
            vec![]
        };
        let of = a.v.note(&what).is_some().then_some(what);
        self.todos = a.with_done(l.into_iter().filter(|t| !t.done).collect(), of.as_deref());
    }
    fn main(a: &App) -> u64 {
        id(("focus go", a.timer.is_some()))
    }
}
impl View for FocusPage {
    fn name(&self) -> &'static str {
        "focus"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.fill(a);
        }
    }
    fn scene(&self, a: &App) -> Option<Src> {
        let what = a.timer.as_ref().map_or(&a.s.timer.what, |r| &r.set.what);
        if what.is_empty() {
            return Some(Src::Paint("horizon", "focus".into(), Some(2)));
        }
        self.list.iter().find(|s| s.id == *what).map(|s| s.src.clone())
    }
    fn look(&self, _a: &App) -> Look {
        Look { blur: 1.0, dim: 0.42, shade: 0.35, near: 0.05, ..PAGE_LOOK }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Choose")];
        if a.timer.is_some() {
            l.push((Cap::Text("Space"), "Pause and go on"));
        } else {
            l.extend([(Cap::Text("+"), ""), (Cap::Text("−"), "5 minutes more or less")]);
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let begun = std::mem::replace(&mut self.begun, true);
        if !begun {
            self.fill(a);
            a.ui.want = Some(Self::main(a));
        }
        a.ui.fallback = Self::main(a);
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let set = a.timer.as_ref().map_or(a.s.timer.clone(), |r| r.set.clone());
        let run = a.timer.as_ref().map(|r| (r.phase, r.left, r.all, r.round, r.paused, r.worked, r.ticked));
        let going = run.is_some_and(|r| matches!(r.0, Phase::Work | Phase::Rest) && !r.4);
        let live = !a.ui.off && a.ui.layer == a.ui.top;
        // After a while without a key or the mouse, only the clock stays.
        const WAIT: f64 = 9.0;
        let still = going && live && a.t - a.used >= WAIT;
        if going && live && !still {
            let t = a.used + WAIT;
            a.ui.wake_at(t);
        }
        let q = glide(a.ui.ease(id("focus still"), still as u8 as f32, if still { 1.4 } else { 0.3 }));
        let rest_of = 1.0 - (q * 1.6).min(1.0);
        a.g.save();
        a.g.fade(rest_of);
        let y = a.page_head("Focus", "", vec![]);
        a.g.restore();
        let two = w / u > 1240.0;
        let gap = 64.0 * u;
        let lw = if two { (w - edge * 2.0 - gap) * 0.43 } else { w - edge * 2.0 };
        let view = h - y - 118.0 * u;
        let d = if two { (400.0 * u).min(view - 170.0 * u).max(150.0 * u) } else { (330.0 * u).min(lw * 0.7) };
        let ph = a.m(38.0, 56.0);
        let left_h = d + 34.0 * u + ph + 10.0 * u;
        let (x0, rw) = if two { (edge + lw + gap, w - edge * 2.0 - lw - gap) } else { (edge, lw) };
        self.body.follow(a, h - y);
        let all = if two { self.right_height(a, rw).max(left_h) } else { left_h + 40.0 * u + self.right_height(a, rw) } + 118.0 * u;
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        if rest_of > 0.0 {
            self.body.begin(a, y);
        }
        // The clock.
        let ry = y + 6.0 * u - at;
        let (cx, cy) = (edge + lw / 2.0, ry + d / 2.0);
        let (qx, qy, qd) = (w / 2.0, h * 0.47, (h * 0.62).min(w * 0.7));
        let (cx, cy, d2) = (cx + (qx - cx) * q, cy + (qy - cy) * q, d + (qd - d) * q);
        if rest_of > 0.0 && q > 0.0 {
            a.g.unsoft();
        }
        self.clock(a, cx, cy, d2, &set, run, q);
        if rest_of > 0.0 && q > 0.0 {
            self.body.begin(a, y);
        }
        if rest_of <= 0.0 {
            a.ui.seen = None;
            return self.quiet(a, qx, qy, qd);
        }
        a.g.save();
        a.g.fade(rest_of);
        let by = ry + d + 34.0 * u;
        let top_row = 4;
        // On the right: what for and how long, or what there is to do. Below it the week.
        let below = self.right(
            a,
            x0,
            if two { y + 6.0 * u - at } else { by + ph + 40.0 * u },
            rw,
            &set,
            run.is_some(),
            if two { view.max(left_h) } else { 0.0 },
            top_row,
            at - y,
        );
        // The buttons come after everything you can choose, and that's where you start.
        a.ui.row = if two { 60 } else { 3 };
        let mut l: Vec<(u64, String, Option<&'static str>, bool, u32)> = vec![];
        let main = Self::main(a);
        match run {
            None => l.push((main, "Start".into(), Some("play"), true, 1)),
            Some((Phase::Work | Phase::Rest, _, _, _, paused, ..)) => {
                l.push((main, if paused { "Go on" } else { "Pause" }.into(), Some(if paused { "play" } else { "pause" }), true, 2));
                if run.unwrap().0 == Phase::Rest {
                    l.push((id("focus skip"), "Skip the break".into(), Some("skip-forward"), false, 4));
                }
                l.push((id("focus stop"), "Stop".into(), Some("square"), false, 3));
            }
            Some((Phase::Ready, _, _, n, ..)) => {
                l.push((main, format!("Start round {}", n + 1), Some("play"), true, 4));
                l.push((id("focus stop"), "That's enough".into(), None, false, 3));
            }
            Some((Phase::Done, ..)) => {
                l.push((main, "Done".into(), Some("check"), true, 5));
                l.push((id("focus again"), "Once more".into(), Some("rotate-ccw"), false, 1));
            }
        }
        let widths: Vec<f32> = l.iter().map(|b| a.pill_width(&b.1, b.2.is_some()).max(if b.3 { 170.0 * u } else { 0.0 })).collect();
        let mut x = edge + lw / 2.0 - (widths.iter().sum::<f32>() + 14.0 * u * (l.len() - 1) as f32) / 2.0;
        for ((key, label, icon, main, n), bw) in l.into_iter().zip(widths) {
            self.body.at(key, by - y + at - 30.0 * u, by - y + at + ph);
            a.pill(key, (x, by), &label, icon, if main { 170.0 * u } else { 0.0 }, main, Act::Tell(n));
            x += bw + 14.0 * u;
        }
        let _ = below;
        let l = self.hints(a);
        self.body.end(a, &l);
        a.g.restore();
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => {
                a.timer = None;
                a.timer_start();
                a.ui.want = Some(Self::main(a));
            }
            2 => a.timer_pause(),
            3 => {
                a.timer_stop();
                a.ui.want = Some(Self::main(a));
            }
            4 => {
                a.timer_next();
                a.ui.want = Some(Self::main(a));
            }
            5 => {
                a.timer_close();
                a.ui.want = Some(Self::main(a));
            }
            10..30 => self.minutes(a, LONG[n as usize - 10]),
            30..40 => {
                a.s.timer.rounds = n - 29;
                a.sound(Sound::Choose);
            }
            50 => a.add_todo(a.timer.as_ref().map(|r| r.set.what.clone()).filter(|w| a.v.note(w).is_some()).as_deref()),
            51 => {
                if let Some(t) = a.timer.as_ref().and_then(|r| a.things.find(&r.set.what)).cloned() {
                    a.launch(&t);
                }
            }
            52 => {
                let l: Vec<String> = a.v.notes.keys().filter(|p| a.v.section_of(p).is_some()).cloned().collect();
                a.note_box("What will you work on?", l, None, |a: &mut App, p: &str| {
                    a.s.timer.what = p.into();
                    a.s.dirty = true;
                    a.renew();
                });
            }
            100.. => {
                let i = n as usize - 100;
                a.s.timer.what = if i == 0 { String::new() } else { self.list.get(i - 1).map_or(String::new(), |s| s.id.clone()) };
                a.sound(Sound::Choose);
            }
            _ => {}
        }
        a.s.dirty = true;
        self.fill(a);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.plain() {
            return false;
        }
        match p.key {
            Key::Space if !p.again => {
                if a.timer.is_none() {
                    self.press(a, 1);
                } else {
                    a.timer_pause();
                    self.fill(a);
                }
                true
            }
            Key::Char('x') if !p.again => {
                let t = self.todos.iter().find(|t| todo_id(t) == a.ui.focus).cloned();
                match t {
                    Some(t) => a.tick(&t),
                    None => a.sound(Sound::End),
                }
                true
            }
            Key::Char(c @ ('+' | '=' | '-' | '−')) if a.timer.is_none() => {
                let m = a.s.timer.minutes as i32 + if matches!(c, '+' | '=') { 5 } else { -5 };
                self.minutes(a, m.within(5, 180) as u32);
                a.s.dirty = true;
                true
            }
            _ => page_key(a, &mut self.body, p),
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0 * a.u);
    }
}
fn todo_id(t: &Todo) -> u64 {
    id(("focus todo", t.id()))
}
impl FocusPage {
    fn minutes(&mut self, a: &mut App, n: u32) {
        a.sound(if a.s.timer.minutes == n { Sound::End } else { Sound::Choose });
        a.s.timer.minutes = n;
    }
    /// The ring with the time in it. It empties as the time goes by.
    fn clock(&self, a: &mut App, cx: f32, cy: f32, d: f32, set: &Timer, run: Option<(Phase, f64, f64, u32, bool, f64, usize)>, q: f32) {
        let u = a.u;
        let wide = d * 0.026;
        let rad = d / 2.0 - wide / 2.0;
        let (phase, left, all) = run.map_or((Phase::Work, set.minutes as f64 * 60.0, set.minutes as f64 * 60.0), |r| (r.0, r.1, r.2));
        let paused = run.is_some_and(|r| r.4);
        let part = match phase {
            Phase::Ready => 1.0,
            Phase::Done => 1.0,
            _ => (left / all) as f32,
        };
        let part = part * glide(a.ui.ease_from(id(("focus ring", run.is_some(), phase as u8, run.map_or(0, |r| r.3))), 0.0, 1.0, 0.9));
        // It draws itself once, and then it only follows the clock.
        let c = match phase {
            Phase::Rest | Phase::Ready | Phase::Done => REST,
            _ => white(1.0),
        };
        let c = if paused { [c[0], c[1], c[2], 0.5] } else { c };
        a.g.dot(cx, cy, rad, night(0.3 * (1.0 - 0.4 * q)));
        a.g.ring(cx, cy, rad, wide, white(0.13));
        if part > 0.001 {
            a.g.arc(cx, cy, rad, part, wide, c);
        }
        if !matches!(phase, Phase::Done | Phase::Ready) && part > 0.004 && part < 0.998 {
            let e = part * std::f32::consts::TAU;
            a.g.dot(cx + rad * e.sin(), cy - rad * e.cos(), wide * 0.95, [c[0], c[1], c[2], 1.0]);
        }
        let room = d * 0.72;
        let name = if set.what.is_empty() { String::new() } else { a.study_name(&set.what) };
        let small = font((d * 0.05).max(a.m(12.0, 14.0))).centre();
        if phase == Phase::Done {
            let s = d * 0.2;
            a.g.icon("check", cx - s / 2.0, cy - d * 0.27, s, 2.0, REST);
            a.g.text(
                &spent(run.map_or(0, |r| r.5 as u32)),
                cx - room / 2.0,
                cy - d * 0.05,
                font(d * 0.105).weight(600).centre(),
                room,
                white(1.0),
            );
            let n = run.map_or(0, |r| r.6);
            let mut said = if name.is_empty() { "Well done".to_string() } else { format!("for {name}") };
            if n > 0 {
                said += &format!("\\n{} ticked off", amount(n, "to-do"));
            }
            a.g.text(&said, cx - room / 2.0, cy + d * 0.1, small.lines(3), room, white(0.86));
            return;
        }
        let big = if phase == Phase::Ready { "Ready?".to_string() } else { digits(left) };
        let t = font(d * if big.len() > 5 { 0.19 } else { 0.235 }).weight(500).digits().centre();
        let k = a.g.words(&big, t, d * 0.94);
        a.g.say(&k, cx - d * 0.47, cy - k.h / 2.0 - d * 0.015, white(if paused { 0.6 } else { 1.0 }));
        let over = match (run.is_some(), phase, paused) {
            (_, Phase::Rest, false) => "Break".to_string(),
            (_, Phase::Ready, _) => "The break is over".into(),
            (_, _, true) => "Paused".into(),
            _ => name,
        };
        if !over.is_empty() {
            let w = a.g.words(&over, small.weight(600).lines(2), room * 0.92);
            a.g.say(
                &w,
                cx - room * 0.46,
                cy - k.h * 0.46 - w.h,
                if phase == Phase::Rest || phase == Phase::Ready { REST } else { white(0.92) },
            );
        }
        let secs = if run.is_some() {
            left
        } else {
            set.minutes as f64 * 60.0 * set.rounds as f64 + rest_after(set.minutes) as f64 * 60.0 * (set.rounds - 1) as f64
        };
        let mut under = vec![];
        if set.rounds > 1
            && let Some(r) = run
        {
            under.push(format!("Round {} of {}", r.3 + (phase == Phase::Ready) as u32, set.rounds));
        }
        if !paused && phase != Phase::Ready {
            under.push(format!("until {}", clock(a.now + secs.round() as i64 + 30)));
        }
        if !under.is_empty() {
            let mut s = under.join("   ·   ");
            if let Some(c) = s.get_mut(0..1) {
                c.make_ascii_uppercase();
            }
            a.g.text(&s, cx - d * 0.45, cy + k.h * 0.45, small.digits(), d * 0.9, QUIET);
        }
        let _ = u;
    }
    /// Only the clock: its button still works, and so do the keys.
    fn quiet(&mut self, a: &mut App, cx: f32, cy: f32, d: f32) {
        a.ui.row = 60;
        let key = Self::main(a);
        a.ui.put(&a.g, key, r(cx - d / 2.0, cy - d / 2.0, d, d), Act::Tell(2));
    }
    fn head(a: &mut App, x: f32, y: f32, w: f32, t: &str, more: &str) -> f32 {
        let s = a.m(14.0, 20.0);
        let q = a.g.words(t, font(s).weight(600), w);
        a.g.say(&q, x, y, white(1.0));
        if !more.is_empty() {
            let m = a.m(12.0, 15.5);
            a.g.text(more, x + q.w + 16.0 * a.u, y + (s - m) * 1.05, font(m), (w - q.w - 16.0 * a.u).max(10.0), QUIET);
        }
        s * 1.33 + 14.0 * a.u
    }
    fn week_height(a: &App) -> f32 {
        a.m(14.0, 20.0) * 1.33 + 14.0 * a.u + a.m(110.0, 158.0)
    }
    fn right_height(&self, a: &App, rw: f32) -> f32 {
        let u = a.u;
        let head = a.m(14.0, 20.0) * 1.33 + 14.0 * u;
        let week = 26.0 * u + Self::week_height(a);
        if a.timer.is_some() {
            let n = self.todos.len().min(4).max(1) as f32;
            return head + n * (a.m(46.0, 58.0) + 9.0 * u) + a.m(32.0, 40.0) + 10.0 * u + week;
        }
        let cols = Self::cols(a, rw);
        let lines = (self.list.len() + 2).div_ceil(cols) as f32;
        let chip = a.m(32.0, 40.0);
        head + lines * (a.m(50.0, 64.0) + 10.0 * u)
            + 12.0 * u
            + if Self::beside(a, rw) { head + chip } else { (22.0 * u + head + chip * if rw < 460.0 * a.px() { 2.0 } else { 1.0 }) * 2.0 }
            + week
    }
    /// Whether the length and the number of rounds fit on one line.
    fn beside(a: &App, rw: f32) -> bool {
        rw >= Self::long_width(a)
            + 34.0 * a.u
            + a.choices_width(&["1", "2", "3", "4"])
                .max(a.g.wide("Rounds", font(a.m(14.0, 20.0)).weight(600)) + 16.0 * a.u + a.g.wide("10 min breaks", font(a.m(12.0, 15.5))))
    }
    fn long_width(a: &App) -> f32 {
        let l: Vec<String> = LONG.iter().map(|m| format!("{m} min")).collect();
        a.choices_width(&l.iter().map(|s| s.as_str()).collect::<Vec<_>>())
    }
    fn cols(a: &App, rw: f32) -> usize {
        ((rw + 10.0 * a.u) / (a.m(168.0, 226.0) + 10.0 * a.u)).floor().max(1.0) as usize
    }
    /// off: what to add to a place on the screen to get its place on the whole page.
    #[allow(clippy::too_many_arguments)]
    fn right(&mut self, a: &mut App, x: f32, y: f32, w: f32, set: &Timer, on: bool, room: f32, row: u32, off: f32) -> f32 {
        let u = a.u;
        let (x_, w_) = (x, w);
        let mut y0 = y;
        let mut row = row;
        if on {
            let thing = a.things.find(&set.what).cloned();
            let note = a.v.note(&set.what).is_some();
            let title = if note {
                a.study_name(&set.what)
            } else if let Some(t) = &thing {
                t.title.clone()
            } else {
                "What's next".into()
            };
            let n = self.todos.iter().filter(|t| !t.done).count();
            y0 += Self::head(a, x, y0, w, &title, &if note && n > 0 { amount(n, "open to-do") } else { String::new() });
            let lh = a.m(46.0, 58.0);
            let size = a.m(14.0, 18.0);
            if self.todos.is_empty() {
                a.g.text(
                    if note { "No open to-dos in this note." } else { "No open to-dos anywhere." },
                    x,
                    y0 + lh * 0.25,
                    font(size),
                    w,
                    QUIET,
                );
                y0 += lh + 9.0 * u;
            }
            for t in self.todos.iter().take(4).cloned().collect::<Vec<_>>() {
                a.ui.row = row;
                row += 1;
                let key = todo_id(&t);
                let b = r(x, y0, w, lh);
                self.body.at(key, y0 + off - 40.0 * u, y0 + off + lh);
                let (t2, t3) = (t.clone(), t.clone());
                {
                    let s = a.ui.put(&a.g, key, b, act(move |a| a.tick(&t2)));
                    s.alt = act(move |a| a.todo_options(t3.clone()));
                }
                a.todo_line(&t, key, b, size, !note);
                y0 += lh + 9.0 * u;
            }
            y0 += 4.0 * u;
            a.ui.row = row;
            let mut l: Vec<Choice> = vec![(Some("plus"), "Add a to-do".into(), false, Act::Tell(50))];
            if let Some(t) = &thing {
                l.insert(0, (Some("book-open"), format!("Open {}", t.title), false, Act::Tell(51)));
            }
            for i in 0..l.len() {
                self.body.at(id(("focus more", i)), y0 + off, y0 + off + a.m(32.0, 40.0));
            }
            y0 += a.choices("focus more", x, y0, w, &l) + 6.0 * u;
        } else {
            y0 += Self::head(a, x, y0, w, "What for?", "");
            let cols = Self::cols(a, w);
            let (ch, gap) = (a.m(50.0, 64.0), 10.0 * u);
            let cw = (w - gap * (cols - 1) as f32) / cols as f32;
            let n = self.list.len() + 2;
            for i in 0..n {
                let b = r(x + (i % cols) as f32 * (cw + gap), y0 + (i / cols) as f32 * (ch + gap), cw, ch);
                a.ui.row = row + (i / cols) as u32;
                let last = i == n - 1;
                let key = id(("focus for", i));
                let s = if i == 0 || last { None } else { Some(self.list[i - 1].clone()) };
                let chosen = !last && set.what == s.as_ref().map_or("", |s| &s.id);
                self.body.at(key, b.y + off - 40.0 * u, b.bottom() + off);
                {
                    let p = a.ui.put(&a.g, key, b, Act::Tell(if last { 52 } else { 100 + i as u32 }));
                    p.first = chosen;
                }
                let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
                let k = a.ui.ease(key ^ 5, chosen as u8 as f32, 0.18);
                let rad = 14.0 * u;
                a.g.glass(b, rad, mix(mix(GLASS, GLASS_HOT, hot), white(0.95), k), 0.1 + 0.2 * hot);
                let ink = mix(white(1.0), INK, k);
                let p = 8.0 * u;
                let e = ch - p * 2.0;
                let q = r(b.x + p, b.y + p, e, e);
                match &s {
                    Some(s) => {
                        a.art(&s.src, Size::Tile, q, 9.0 * u, (0.5, 0.3));
                    }
                    None => {
                        a.g.block(q, 9.0 * u, mix(white(0.12), night(0.1), k));
                        let i = e * 0.46;
                        a.g.icon(if last { "ellipsis" } else { "circle-dashed" }, q.cx() - i / 2.0, q.cy() - i / 2.0, i, 2.0, ink);
                    }
                }
                let t = a.g.words(
                    &s.map_or(if last { "Another note…".to_string() } else { "Nothing in particular".into() }, |s| s.title),
                    font(a.m(12.5, 16.0)).weight(500).height(1.2).lines(2),
                    b.right() - q.right() - 22.0 * u,
                );
                a.g.say(&t, q.right() + 11.0 * u, b.cy() - t.h / 2.0, ink);
                a.ring(key, b, rad);
            }
            row += n.div_ceil(cols) as u32;
            y0 += n.div_ceil(cols) as f32 * (ch + gap) + 12.0 * u;
            y0 += Self::head(a, x, y0, w, "How long?", "");
            a.ui.row = row;
            for i in 0..LONG.len() {
                self.body.at(id(("focus long", i)), y0 + off - 40.0 * u, y0 + off + a.m(32.0, 40.0));
            }
            let l: Vec<Choice> =
                LONG.iter().enumerate().map(|(i, m)| (None, format!("{m} min"), set.minutes == *m, Act::Tell(10 + i as u32))).collect();
            let beside = Self::beside(a, w);
            let lw = if beside { Self::long_width(a) } else { w };
            let high = a.choices("focus long", x, y0, lw, &l);
            let (x, w) = if beside {
                (x + lw + 34.0 * u, w - lw - 34.0 * u)
            } else {
                y0 += high + 22.0 * u;
                row = a.ui.row + 1;
                (x, w)
            };
            let top = if beside { y0 - (a.m(14.0, 20.0) * 1.33 + 14.0 * u) } else { y0 };
            y0 = top;
            y0 += Self::head(
                a,
                x,
                y0,
                w,
                "Rounds",
                &if set.rounds > 1 { format!("{} min breaks", rest_after(set.minutes)) } else { String::new() },
            );
            a.ui.row = row;
            for i in 0..4 {
                self.body.at(id(("focus rounds", i as usize)), y0 + off - 40.0 * u, y0 + off + a.m(32.0, 40.0));
            }
            let l: Vec<Choice> = (1..5).map(|n| (None, n.to_string(), set.rounds == n, Act::Tell(29 + n))).collect();
            y0 += a.choices("focus rounds", x, y0, w, &l) + 6.0 * u;
            // A small window with the timer, while you use other programs.
            y0 += 10.0 * u;
            a.ui.row += 1;
            let key = id("focus mini");
            self.body.at(key, y0 + off - 40.0 * u, y0 + off + a.m(40.0, 50.0));
            let on = a.s.mini.comes;
            y0 += a.switch_row(
                key,
                (x_, y0, w_),
                Some("picture-in-picture"),
                "Show it above other programs",
                on,
                act(|a| {
                    a.s.mini.comes = !a.s.mini.comes;
                    a.s.dirty = true;
                    a.sound(if a.s.mini.comes { Sound::Tick } else { Sound::Untick });
                }),
            ) + 6.0 * u;
        }
        // The week stands at the bottom if there's room.
        let (x, w) = (x_, w_);
        let wh = Self::week_height(a);
        let wy = (y0 + 20.0 * u).max(y + room - wh);
        let days = a.studied_days(7);
        let all: u32 = days.iter().map(|d| d.1).sum();
        let at = (0..7usize).find(|i| a.ui.hot(id(("focus week", *i))));
        let said = match at {
            Some(i) if days[i].1 >= 60 => {
                let (d, n) = days[i];
                let name = if i == 6 { "Today" } else { WEEKDAYS[weekday(d * DAY)] };
                if a.studied_for(&days[i..i + 1]).iter().all(|x| x.0.is_empty()) {
                    format!("{name}: {}", spent(n))
                } else {
                    format!("{name}: {}", a.studied_said(&days[i..i + 1], 2))
                }
            }
            _ if all < 60 => "Your first round shows up here.".into(),
            _ => match a.studied_for(&days).as_slice() {
                [(k, _)] if k.is_empty() => spent(all),
                [_] => a.studied_said(&days, 1),
                _ => format!("{}: {}", spent(all), a.studied_said(&days, 2)),
            },
        };
        let head = Self::head(a, x, wy, w, "Last 7 days", &said);
        a.ui.row = 70;
        a.draw_week(r(x, wy + head, w, wh - head), "focus week", false);
        wy + wh
    }
}
