//! A study session: one press starts the timer, a sound, and what waits for a subject: its cards, its to-dos or its notes. At the end it
//! says what came of it.
use crate::{
    app::*,
    ask::near,
    base::*,
    change::natural_short,
    focus::{REST, Subject, spent},
    gfx::*,
    pages::{Body, Choice, page_key},
    practise::cards::Deck,
    sounds::Sound,
    ui::*,
    vault::stem,
};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

/// The session that runs, or how the last one was set.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub on: bool,
    pub what: String,
    pub minutes: u32,
    pub rounds: u32,
    /// The soundscape, or nothing.
    pub place: String,
    began: i64,
    /// How the day stood when it began: answers, right ones, and to-dos.
    was: (u32, u32, u32),
}
impl Default for Session {
    fn default() -> Session {
        Session { on: false, what: String::new(), minutes: 25, rounds: 1, place: "Library".into(), began: 0, was: (0, 0, 0) }
    }
}
const LONG: [(u32, u32, &str); 5] = [(15, 1, "15 min"), (25, 1, "25 min"), (25, 2, "2 × 25"), (45, 1, "45 min"), (45, 2, "2 × 45")];
const PLACES: [&str; 5] = ["Library", "Rainy window", "Café in the rain", "Night train", "By the sea"];

/// Whether this exam is what the subject is about: the subject is its note, or the exam itself.
fn exam_is(e: &crate::vault::Exam, subject: &str) -> bool {
    match subject.split_once(".md#") {
        Some((_, title)) => e.title == title,
        None => e.path == subject,
    }
}
/// Something to begin with.
struct Way {
    icon: &'static str,
    title: String,
    about: String,
    act: Act,
}

impl App {
    /// How today stands: answers, right ones, to-dos.
    fn day_so_far(&self) -> (u32, u32, u32) {
        let today = self.now.div_euclid(DAY);
        let (n, right) = self.practise.learned.days.get(&today).copied().unwrap_or_default();
        (n, right, self.s.daily.diary.get(&today).map_or(0, |d| d.todos))
    }
    /// The cards for a subject.
    fn deck_for(&mut self, id_: &str, title: &str) -> Option<Rc<Deck>> {
        let l = self.decks();
        l.iter()
            .find(|d| near(&d.name, title) || near(title, &d.name))
            .or_else(|| l.iter().find(|d| self.exam_of(d).is_some_and(|e| exam_is(e, id_))))
            .cloned()
    }
    fn exam_day(&self, id_: &str) -> Option<i64> {
        self.facts.exams.iter().find(|e| exam_is(e, id_)).map(|e| days_between(self.now, e.due.at))
    }
    /// Subjects, the next exam first.
    fn session_subjects(&self) -> Vec<Subject> {
        let mut l = self.subjects();
        // Exams first, the note they're written in after them.
        l.sort_by_key(|s| self.exam_day(&s.id).map_or(i64::MAX, |d| d * 2 + !s.id.contains(".md#") as i64 * 1000));
        l.truncate(5);
        l
    }
    pub fn open_session(&mut self, what: Option<&str>) {
        if self.s.session.on && self.timer_runs() {
            return self.open_focus(None);
        }
        let list = self.session_subjects();
        let last = self.s.session.what.clone();
        let soon = list.first().is_some_and(|s| self.exam_day(&s.id).is_some());
        let at = what
            .and_then(|w| list.iter().position(|s| s.id == w))
            .or_else(|| if soon { None } else { list.iter().position(|s| s.id == last) })
            .unwrap_or(0);
        self.page(SessionPage { list, at, ..Default::default() });
    }
    /// Starts one with whatever waits first.
    pub fn study(&mut self, s: &Subject, minutes: u32, place: &str) {
        let first = self.ways(s).into_iter().next().map_or(Act::None, |w| w.act);
        self.start_session(&s.id, minutes, 1, place, first);
    }
    /// Starts one: the timer, the sound, and what you begin with.
    pub fn start_session(&mut self, what: &str, minutes: u32, rounds: u32, place: &str, first: Act) {
        let was = self.day_so_far();
        self.s.session = Session { on: true, what: what.into(), minutes, rounds, place: place.into(), began: self.now, was };
        self.s.timer.what = what.into();
        self.s.timer.minutes = minutes;
        self.s.timer.rounds = rounds;
        self.s.dirty = true;
        self.close_all();
        self.settle();
        self.timer_start();
        if !place.is_empty() {
            self.play_place(place);
            self.toasts.take_back();
        }
        self.s.add("sessions");
        let until = clock(self.now + (minutes * rounds + crate::focus::rest_after(minutes) * (rounds - 1)) as i64 * 60);
        self.run(first, 0);
        self.toasts.hurry(self.t);
        self.toasts.with("graduation-cap", &format!("Until {until}. Good luck!"), act(|a| a.open_focus(None)));
        self.check_trophies();
    }
    /// Time's up: shows what came of it, or says so if you're in the middle of something.
    pub fn session_over(&mut self) {
        if !std::mem::replace(&mut self.s.session.on, false) {
            return;
        }
        self.s.dirty = true;
        let s = self.s.session.clone();
        let secs = self.timer.as_ref().map_or(0, |r| r.worked as u32);
        if !s.place.is_empty() && self.scape_plays() && self.scape_name() == s.place {
            self.turn_scape(false);
            self.toasts.take_back();
        }
        if secs < 60 {
            return;
        }
        let now = self.day_so_far();
        let over = Over {
            what: s.what.clone(),
            name: self.study_name(&s.what),
            secs,
            cards: now.0.saturating_sub(s.was.0),
            right: now.1.saturating_sub(s.was.1),
            todos: now.2.saturating_sub(s.was.2),
            at: 0.0,
            left: self.what_is_left(&s.what),
        };
        self.last_over = Some(over.clone());
        let busy = !self.in_front
            || self.top_view().is_some_and(|v| v.typing() || ["round", "editor", "web", "film", "order"].contains(&v.name()));
        if busy {
            self.toasts.take_back();
            self.toasts.hurry(self.t);
            self.toasts.with(
                "party-popper",
                &format!("Time's up. {} for {}. Press here to see what you did.", spent(secs), over.name),
                act(|a| a.show_over()),
            );
        } else {
            self.toasts.take_back();
            self.show_over();
        }
    }
    pub fn show_over(&mut self) {
        if let Some(o) = self.last_over.clone() {
            self.page(o);
        }
    }
    /// "27 days until Art History, and 86 cards you haven't seen."
    fn what_is_left(&mut self, what: &str) -> String {
        let name = self.study_name(what);
        let deck = self.deck_for(what, &name);
        let plan = deck.map(|d| self.plan_of(&d));
        let days = self.exam_day(what);
        let mut l = vec![];
        if let Some(n) = days {
            l.push(match n {
                n if n <= 0 => "The exam is today.".to_string(),
                1 => "The exam is tomorrow.".into(),
                n => format!("{n} days until the exam."),
            });
        }
        if let Some(p) = plan {
            l.push(match (p.today(), p.all - p.seen.min(p.all)) {
                (0, 0) => "All cards are done for today.".into(),
                (0, n) => format!("That's all for today. {} still to come, {} a day.", amount(n, "new card"), p.daily.max(1)),
                (n, _) => format!("{} left for today.", amount(n, "card")),
            });
        }
        l.join(" ")
    }
    /// What waits for a subject, the most useful first.
    fn ways(&mut self, s: &Subject) -> Vec<Way> {
        let mut l = vec![];
        if let Some(d) = self.deck_for(&s.id, &s.title) {
            let p = self.plan_of(&d);
            let (n, i) = (p.today(), d.id.clone());
            let about = if n > 0 {
                format!("{} for today, about {} min", amount(n, "card"), (n as f32 / 7.0).ceil().max(1.0))
            } else {
                "Done for today. You can go on anyway".into()
            };
            l.push(Way { icon: "square-stack", title: format!("Practise {}", d.name), about, act: act(move |a| a.start_cards(&i)) });
        }
        let note = s.id.split_once('#').map_or(s.id.clone(), |x| x.0.to_string());
        let mine = s.id.contains('#');
        for t in self.facts.clone().todos.iter().filter(|t| t.path == note && (!mine || near(&t.text, &s.title))).take(3) {
            let (path, line) = (t.path.clone(), t.line);
            let about = t.due.map_or("To-do".into(), |d| countdown(d, self.now).0);
            l.push(Way { icon: "circle", title: natural_short(&t.text, 60), about, act: act(move |a| a.open_note(&path, Some(line))) });
        }
        if mine {
            // Reading for an exam: the chapters its cards come from.
            let n = note.clone();
            l.push(Way {
                icon: "book-open",
                title: "Your notes".into(),
                about: stem(&note).to_string(),
                act: act(move |a| a.open_note(&n, None)),
            });
        }
        if self.v.note(&s.id).is_some() {
            // The last lecture, if there is one.
            let last = self
                .v
                .links_to(&s.id)
                .iter()
                .filter(|p| self.v.note(p).is_some() && !self.v.is_index(p) && !self.v.is_class(p) && p.starts_with("School/"))
                .max_by_key(|p| self.v.note(p).map_or(0, |n| n.time))
                .cloned();
            if let Some(p) = last {
                l.push(Way {
                    icon: "file-text",
                    title: stem(&p).to_string(),
                    about: "Your last lecture".into(),
                    act: act(move |a| a.open_note(&p, None)),
                });
            }
            let p = s.id.clone();
            l.push(Way { icon: "book-open", title: "Your notes".into(), about: s.title.clone(), act: act(move |a| a.open_note(&p, None)) });
        }
        let sites: Vec<_> = self
            .things
            .own
            .iter()
            .filter(|t| t.sort == crate::things::Sort::Page && (t.id == s.id || self.exam_day(&s.id).is_some()))
            .take(1)
            .cloned()
            .collect();
        for t in sites {
            l.push(Way { icon: "globe", title: t.title.clone(), about: "Opens right here".into(), act: act(move |a| a.launch(&t)) });
        }
        l.push(Way { icon: "timer", title: "Only the timer".into(), about: "No cards or sound".into(), act: act(|a| a.open_focus(None)) });
        l.truncate(6);
        l
    }
}

#[derive(Default)]
pub struct SessionPage {
    list: Vec<Subject>,
    at: usize,
    ways: Vec<Way>,
    way: usize,
    /// For which subject the ways are.
    of: Option<(usize, u64)>,
    begun: bool,
    body: Body,
}
fn way_id(i: usize) -> u64 {
    id(("session way", i))
}
impl SessionPage {
    fn start(&mut self, a: &mut App) {
        let Some(s) = self.list.get(self.at) else { return a.sound(Sound::End) };
        let first = self.ways.get(self.way).map_or(Act::None, |w| w.act.clone());
        let k = a.s.session.clone();
        a.start_session(&s.id.clone(), k.minutes, k.rounds, &k.place, first);
    }
}
impl View for SessionPage {
    fn name(&self) -> &'static str {
        "session"
    }
    fn state(&self) -> String {
        format!(
            "{}: {}",
            self.list.get(self.at).map_or("", |s| &s.title),
            self.ways
                .iter()
                .enumerate()
                .map(|(i, w)| format!("{}{} ({})", if i == self.way { "> " } else { "" }, w.title, w.about))
                .collect::<Vec<_>>()
                .join(" | ")
        )
    }
    fn scene(&self, _a: &App) -> Option<crate::pics::Src> {
        self.list.get(self.at).map(|s| s.src.clone())
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.42, ..PAGE_LOOK }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Tick, "Start"), (Cap::Back, "Back")]
    }
    fn changed(&mut self, _a: &mut App) {
        self.of = None;
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let tag = (self.at, a.edits);
        if self.of != Some(tag)
            && let Some(s) = self.list.get(self.at).cloned()
        {
            self.ways = a.ways(&s);
            self.way = self.way.min(self.ways.len() - 1);
            self.of = Some(tag);
        }
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(id("session start"));
        }
        a.ui.fallback = id("session start");
        let y = a.page_head("Study session", "", vec![]);
        if self.list.is_empty() {
            a.g.text(
                "Your classes and projects appear here as soon as there are notes for them.",
                edge,
                y + 10.0 * u,
                font(a.m(15.0, 21.0)),
                w - edge * 2.0,
                QUIET,
            );
        }
        let wide = w - edge * 2.0;
        let two = w / u > 1100.0;
        let gap = 14.0 * u;
        let n = self.list.len().max(1);
        let cols = if two { n.max(4) } else { n.min(2) };
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let ch = (cw * 0.52).min(a.m(120.0, 156.0));
        let rows = n.div_ceil(cols) as f32;
        let rh = a.m(50.0, 66.0);
        let ways = self.ways.len() as f32 * (rh + 8.0 * u);
        let left = a.m(230.0, 330.0);
        let total = rows * (ch + gap) + 24.0 * u + if two { ways.max(left) } else { ways + left } + a.m(120.0, 170.0);
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, total - (h - y));
        self.body.begin(a, y);
        let mut cy = y + 2.0 * u - at;
        // For what.
        for (i, s) in self.list.clone().into_iter().enumerate() {
            let b = r(edge + (i % cols) as f32 * (cw + gap), cy + (i / cols) as f32 * (ch + gap), cw, ch);
            a.ui.row = 3 + (i / cols) as u32;
            let key = id(("session subject", i));
            self.body.at(key, b.y - y + at - 40.0 * u, b.bottom() - y + at);
            let line = match a.exam_day(&s.id) {
                Some(0) => "The exam is today".into(),
                Some(1) => "The exam is tomorrow".into(),
                Some(n) if n > 0 => format!("The exam is in {n} days"),
                _ => String::new(),
            };
            a.picture_card(key, b, &s.src, (&s.title, &line), i == self.at, Act::Tell(10 + i as u32));
        }
        cy += rows * (ch + gap) + 20.0 * u;
        // What to begin with.
        let side = if two { (wide - 40.0 * u) * 0.56 } else { wide };
        let mut wy = cy + a.small_head("Begin with", (edge, cy, side)) + 8.0 * u;
        for (i, x) in self.ways.iter().enumerate() {
            let key = way_id(i);
            let b = r(edge, wy, side, rh);
            wy += rh + 8.0 * u;
            a.ui.row = 20 + i as u32;
            self.body.at(key, b.y - y + at, b.bottom() - y + at + 20.0 * u);
            a.ui.put(&a.g, key, b, Act::Tell(40 + i as u32));
            let on = i == self.way;
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let k = a.ui.ease(key ^ 5, on as u8 as f32, 0.2);
            a.g.glass(b, 14.0 * u, mix(GLASS, GLASS_HOT, hot.max(k * 0.7)), 0.12 + 0.2 * hot);
            if k > 0.01 {
                a.g.frame(b.grow(-a.px()), 14.0 * u, 2.0 * a.px(), accent(0.9 * k));
            }
            let s = a.m(18.0, 24.0);
            a.g.icon(x.icon, b.x + 18.0 * u, b.cy() - s / 2.0, s, 2.0, white(0.95));
            let t = font(a.m(13.5, 17.5)).weight(600);
            let tx = b.x + 18.0 * u + s + 16.0 * u;
            let small = font(a.m(11.5, 14.0));
            a.g.text(&x.title, tx, b.cy() - t.size * 1.36, t, b.right() - tx - 16.0 * u, white(1.0));
            a.g.text(&x.about, tx, b.cy() + t.size * 0.12, small, b.right() - tx - 16.0 * u, QUIET);
            a.ring(key, b, 14.0 * u);
        }
        // How long, with which sound, and go.
        let (rx, mut ry, rw) = if two { (edge + side + 40.0 * u, cy, wide - side - 40.0 * u) } else { (edge, wy + 18.0 * u, wide) };
        let k = a.s.session.clone();
        ry += a.small_head("How long", (rx, ry, rw)) + 8.0 * u;
        a.ui.row = if two { 20 } else { 30 };
        let l: Vec<Choice> = LONG
            .iter()
            .enumerate()
            .map(|(i, x)| (None, x.2.to_string(), (x.0, x.1) == (k.minutes, k.rounds), Act::Tell(60 + i as u32)))
            .collect();
        self.body.at(id("session long"), ry - y + at, ry - y + at + 60.0 * u);
        ry += a.choices("session long", rx, ry, rw, &l) + 22.0 * u;
        ry += a.small_head("With", (rx, ry, rw)) + 8.0 * u;
        a.ui.row += 2;
        let mut l: Vec<Choice> = vec![(Some("volume-x"), "Quiet".into(), k.place.is_empty(), Act::Tell(70))];
        l.extend(PLACES.iter().enumerate().map(|(i, p)| (None, p.to_string(), k.place == *p, Act::Tell(71 + i as u32))));
        ry += a.choices("session place", rx, ry, rw, &l) + 28.0 * u;
        a.ui.row = if two { 26 } else { 36 };
        let until = clock(a.now + (k.minutes * k.rounds + crate::focus::rest_after(k.minutes) * (k.rounds - 1)) as i64 * 60);
        let key = id("session start");
        let b = a.pill(key, (rx, ry), &format!("Start, until {until}"), Some("play"), a.m(220.0, 300.0), true, Act::Tell(1));
        a.ui.wake_at(a.t + 60.0 - a.now.rem_euclid(60) as f64);
        self.body.at(key, b.y - y + at, b.bottom() - y + at + 30.0 * u);
        if self.list.is_empty() {
            a.ui.want = a.ui.want.take().filter(|w| *w != key);
        }
        let hints = self.hints(a);
        self.body.end(a, &hints);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => return self.start(a),
            10..=19 => {
                self.at = n as usize - 10;
                self.way = 0;
            }
            40..=49 => self.way = n as usize - 40,
            60..=64 => (a.s.session.minutes, a.s.session.rounds) = (LONG[n as usize - 60].0, LONG[n as usize - 60].1),
            70 => a.s.session.place.clear(),
            71..=75 => a.s.session.place = PLACES[n as usize - 71].into(),
            _ => return,
        }
        a.s.dirty = true;
        a.sound(Sound::Choose);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain() && p.key == Key::Char('x') {
            self.start(a);
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 130.0 * a.u);
    }
}

/// What came of a session.
#[derive(Clone, Default)]
pub struct Over {
    what: String,
    name: String,
    secs: u32,
    cards: u32,
    right: u32,
    todos: u32,
    left: String,
    at: f64,
}
impl View for Over {
    fn name(&self) -> &'static str {
        "over"
    }
    fn state(&self) -> String {
        format!("{} for {}, {} cards, {} right, {} to-dos. {}", spent(self.secs), self.name, self.cards, self.right, self.todos, self.left)
    }
    fn scene(&self, a: &App) -> Option<crate::pics::Src> {
        a.subjects().into_iter().find(|s| s.id == self.what).map(|s| s.src)
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.45, ..PAGE_LOOK }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Done")]
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        if self.at == 0.0 {
            self.at = a.t;
            a.ui.want = Some(id("over done"));
        }
        a.ui.fallback = id("over done");
        let cx = w / 2.0;
        let come = |a: &mut App, i: usize| glide(a.ui.since(self.at, 0.12 + 0.1 * i as f32, 0.6));
        // A ring that closes, with a tick.
        let d = a.m(74.0, 104.0);
        let mut y = (h * 0.13).max(a.top_y() + 40.0 * u);
        let k = come(a, 0);
        a.g.ring(cx, y + d / 2.0, d / 2.0, 5.0 * u, white(0.14));
        a.g.arc(cx, y + d / 2.0, d / 2.0, k, 5.0 * u, REST);
        let s = d * 0.46;
        a.g.save();
        let k2 = come(a, 2);
        a.g.fade(k2);
        a.g.icon("check", cx - s / 2.0, y + d / 2.0 - s / 2.0, s, 2.6, REST);
        a.g.restore();
        y += d + 26.0 * u;
        let big = font(a.m(28.0, 46.0)).weight(650).apart(-0.015).centre();
        a.g.text("Well done", 0.0, y, big, w, white(1.0));
        y += big.size * 1.35;
        y += a.g.text(&format!("{} for {}", capital(&spent(self.secs)), self.name), 0.0, y, font(a.m(15.0, 21.0)).centre(), w, QUIET).1
            + 34.0 * u;
        // What you did, as numbers that count up.
        let share = if self.cards > 0 { format!("{} % right", self.right * 100 / self.cards) } else { String::new() };
        let today = a.now.div_euclid(DAY);
        let row = a.studied_days(30).iter().rev().take_while(|d| d.1 > 0).count();
        let l: Vec<(u32, String, String)> = [
            (self.cards, if self.cards == 1 { "card" } else { "cards" }.to_string(), share),
            (self.todos, if self.todos == 1 { "to-do ticked" } else { "to-dos ticked" }.to_string(), String::new()),
            (a.studied_on(today) / 60, "minutes today".into(), String::new()),
            (row as u32, if row == 1 { "day in a row" } else { "days in a row" }.to_string(), String::new()),
        ]
        .into_iter()
        .filter(|x| x.0 > 0)
        .collect();
        let cw = a.m(140.0, 216.0);
        let ch = a.m(100.0, 142.0);
        let gap = 16.0 * u;
        let mut x = cx - (cw * l.len() as f32 + gap * (l.len().max(1) - 1) as f32) / 2.0;
        for (i, (n, what, more)) in l.iter().enumerate() {
            let k = come(a, i + 1);
            let b = r(x, y + (1.0 - k) * 24.0 * u, cw, ch);
            x += cw + gap;
            a.g.save();
            a.g.fade(k);
            a.g.glass(b, 18.0 * u, GLASS, 0.14);
            let t = font(a.m(30.0, 46.0)).weight(600).digits().centre();
            a.g.text(&((*n as f32 * k).round() as u32).to_string(), b.x, b.y + ch * 0.14, t, b.w, white(1.0));
            a.g.text(what, b.x, b.y + ch * 0.58, font(a.m(12.0, 15.0)).weight(500).centre(), b.w, QUIET);
            if !more.is_empty() {
                a.g.text(more, b.x, b.y + ch * 0.76, font(a.m(11.0, 13.5)).centre(), b.w, REST);
            }
            a.g.restore();
        }
        if !l.is_empty() {
            y += ch + 30.0 * u;
        }
        if !self.left.is_empty() {
            y += a.g.text(&self.left, w * 0.1, y, font(a.m(13.5, 18.0)).centre().lines(2), w * 0.8, white(0.9)).1 + 30.0 * u;
        }
        // And now?
        a.ui.row = 5;
        let (l1, l2, l3) = ("Done", "Another round", "A break first");
        let (w1, w2, w3) = (a.pill_width(l1, true), a.pill_width(l2, true), a.pill_width(l3, true));
        let mut x = cx - (w1 + w2 + w3 + gap * 2.0) / 2.0;
        a.pill(id("over again"), (x, y), l2, Some("rotate-ccw"), 0.0, false, Act::Tell(1));
        x += w2 + gap;
        a.pill(id("over break"), (x, y), l3, Some("coffee"), 0.0, false, Act::Tell(2));
        x += w3 + gap;
        a.pill(id("over done"), (x, y), l1, Some("check"), 0.0, true, Act::Tell(3));
        crate::practise::confetti(a, self.at, cx, h * 0.2);
        if a.top_view_is_drawn() {
            a.draw_hints(&self.hints(a));
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        a.timer = None;
        a.timer_changed();
        a.close(true);
        match n {
            1 => {
                let k = a.s.session.clone();
                let what = self.what.clone();
                a.start_session(
                    &k.what,
                    k.minutes,
                    k.rounds,
                    &k.place,
                    act(move |a| {
                        if let Some(s) = a.subjects().into_iter().find(|s| s.id == what)
                            && let Some(w) = a.ways(&s).into_iter().next()
                        {
                            a.run(w.act, 0)
                        }
                    }),
                );
            }
            2 => {
                a.timer_for("break", 600);
                a.sound(Sound::Choose);
                let again = clock(a.now + 600);
                a.toasts.with("coffee", &format!("Until {again}. It rings when it's over."), Act::None);
            }
            _ => a.sound(Sound::Home),
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        self.press(a, 3);
        true
    }
}
