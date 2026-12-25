//! The day plan: a day as hours. To-dos are pulled onto them, lectures come back every week by themselves, and a line says how late it is.
//! The hours are the app's own. Your notes only change when you tick something off.
use crate::{app::*, base::*, boxes::*, sounds::Sound, ui::*, vault::Todo};
use serde::{Deserialize, Serialize};

mod page;
mod words;
pub use words::{length, read, time};

/// Something you put on a day. Times are minutes since midnight, days are counted from 1970.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slot {
    pub n: u32,
    pub day: i64,
    pub from: i32,
    pub long: i32,
    pub title: String,
    /// The to-do it stands for: its note and its text.
    pub todo: Option<(String, String)>,
    /// What it belongs to, such as a class.
    pub note: Option<String>,
    pub done: bool,
}
/// Something that comes back every week, such as a lecture.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Lesson {
    pub n: u32,
    /// Sunday is 0.
    pub weekday: usize,
    pub from: i32,
    pub long: i32,
    pub title: String,
    pub note: Option<String>,
    pub place: String,
    /// The days it doesn't take place.
    pub off: Vec<i64>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Plan {
    pub slots: Vec<Slot>,
    pub lessons: Vec<Lesson>,
    pub last: u32,
    /// Says when something begins.
    pub says: bool,
    pub week: bool,
    /// How long you gave to-dos: the latest first.
    pub longs: Vec<(String, i32)>,
    /// When it plans for you: not before, and not after.
    pub begins: i32,
    pub ends: i32,
    /// What it already said, and on which day.
    pub said: (i64, Vec<u32>),
}
impl Default for Plan {
    fn default() -> Plan {
        Plan {
            slots: vec![],
            lessons: vec![],
            last: 0,
            says: true,
            week: false,
            longs: vec![],
            begins: 9 * 60,
            ends: 22 * 60,
            said: (0, vec![]),
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Slot,
    Lesson,
    Exam,
    /// A to-do with a time of its own.
    Due,
}
/// Something on a day, wherever it comes from.
#[derive(Clone, Debug)]
pub struct Piece {
    pub kind: Kind,
    pub n: u32,
    pub from: i32,
    pub long: i32,
    pub title: String,
    pub about: String,
    pub note: Option<String>,
    pub todo: Option<(String, String)>,
    pub done: bool,
}
impl Piece {
    pub fn to(&self) -> i32 {
        self.from + self.long
    }
}

/// The steps things snap to.
pub const STEP: i32 = 15;
const DAY_LONG: i32 = 24 * 60;
/// Time to eat stays free when it plans for you.
const MEALS: [(i32, i32); 2] = [(750, 795), (1140, 1185)];

/// Side by side where they overlap: which column each one gets, and out of how many.
pub fn side_by_side(l: &[(i32, i32)]) -> Vec<(usize, usize)> {
    let mut order: Vec<usize> = (0..l.len()).collect();
    order.sort_by_key(|i| (l[*i].0, -l[*i].1));
    let mut out = vec![(0, 1); l.len()];
    let mut group: Vec<usize> = vec![];
    let mut ends: Vec<i32> = vec![];
    let mut last = i32::MIN;
    let close = |group: &mut Vec<usize>, ends: &mut Vec<i32>, out: &mut Vec<(usize, usize)>| {
        for i in group.drain(..) {
            out[i].1 = ends.len();
        }
        ends.clear();
    };
    for i in order {
        let (from, to) = l[i];
        if from >= last {
            close(&mut group, &mut ends, &mut out);
        }
        let col = ends.iter().position(|e| *e <= from).unwrap_or(ends.len());
        if col == ends.len() {
            ends.push(to);
        } else {
            ends[col] = to;
        }
        out[i].0 = col;
        group.push(i);
        last = last.max(to);
    }
    close(&mut group, &mut ends, &mut out);
    out
}
/// The free stretches between two times.
pub fn gaps(busy: &[(i32, i32)], from: i32, to: i32) -> Vec<(i32, i32)> {
    let mut busy: Vec<(i32, i32)> = busy.to_vec();
    busy.sort();
    let (mut at, mut l) = (from, vec![]);
    for (a, b) in busy {
        if a > at && at < to {
            l.push((at, a.min(to)));
        }
        at = at.max(b);
    }
    if at < to {
        l.push((at, to));
    }
    l
}
/// Finds room for things that take this long, with a break after an hour and a half and time to eat.
pub fn fit(wants: &[i32], busy: &[(i32, i32)], from: i32, to: i32) -> Vec<Option<i32>> {
    let mut busy = busy.to_vec();
    for m in MEALS {
        if busy.iter().all(|b| b.1 <= m.0 || b.0 >= m.1) {
            busy.push(m);
        }
    }
    let mut mine: Vec<(i32, i32)> = vec![];
    wants
        .iter()
        .map(|want| {
            let all: Vec<(i32, i32)> = busy.iter().chain(&mine).copied().collect();
            let at = gaps(&all, from, to).into_iter().find_map(|(a, b)| {
                // How long you'd have been at it without a break.
                let (mut run, mut end) = (0, a);
                while let Some(m) = mine.iter().find(|m| m.1 == end) {
                    run += m.1 - m.0;
                    end = m.0;
                }
                let a = if run >= 90 { a + 15 } else { a };
                let a = (a + 4) / 5 * 5;
                (b - a >= *want).then_some(a)
            })?;
            mine.push((at, at + want));
            Some(at)
        })
        .collect()
}

impl App {
    /// Everything on one day, in order.
    pub fn day_of(&self, day: i64) -> Vec<Piece> {
        let p = &self.s.plan;
        let mut l: Vec<Piece> = vec![];
        for s in p.slots.iter().filter(|s| s.day == day) {
            // Ticked off somewhere else counts as well.
            let gone = s.todo.as_ref().is_some_and(|(path, text)| !self.facts.todos.iter().any(|t| t.path == *path && t.text == *text));
            l.push(Piece {
                kind: Kind::Slot,
                n: s.n,
                from: s.from,
                long: s.long,
                title: s.title.clone(),
                about: String::new(),
                note: s.note.clone().or(s.todo.as_ref().map(|t| t.0.clone())),
                todo: s.todo.clone(),
                done: s.done || gone,
            });
        }
        let weekday = weekday(day * DAY);
        for s in p.lessons.iter().filter(|s| s.weekday == weekday && !s.off.contains(&day)) {
            l.push(Piece {
                kind: Kind::Lesson,
                n: s.n,
                from: s.from,
                long: s.long,
                title: s.title.clone(),
                about: s.place.clone(),
                note: s.note.clone(),
                todo: None,
                done: false,
            });
        }
        let on = |at: i64| at.div_euclid(DAY) == day;
        let minute = |at: i64| (at.rem_euclid(DAY) / 60) as i32;
        for e in self.facts.exams.iter().filter(|e| e.due.timed && on(e.due.at)) {
            l.push(Piece {
                kind: Kind::Exam,
                n: 0,
                from: minute(e.due.at),
                long: 120,
                title: e.title.clone(),
                about: "Exam".into(),
                note: Some(e.path.clone()),
                todo: None,
                done: false,
            });
        }
        for t in self.facts.todos.iter().filter(|t| t.due.is_some_and(|d| d.timed && on(d.at))) {
            let at = minute(t.due.unwrap().at);
            let there = p.slots.iter().any(|s| s.todo.as_ref().is_some_and(|x| x.0 == t.path && x.1 == t.text))
                || self.facts.exams.iter().any(|e| e.path == t.path && e.due == t.due.unwrap());
            if !there {
                l.push(Piece {
                    kind: Kind::Due,
                    n: 0,
                    from: at,
                    long: 30.min(DAY_LONG - at),
                    title: t.label.clone(),
                    about: "Due".into(),
                    note: Some(t.path.clone()),
                    todo: Some((t.path.clone(), t.text.clone())),
                    done: false,
                });
            }
        }
        l.sort_by_key(|p| (p.from, -p.long));
        l
    }
    pub fn today(&self) -> i64 {
        self.now.div_euclid(DAY)
    }
    fn minute_now(&self) -> i32 {
        (self.now.rem_euclid(DAY) / 60) as i32
    }
    /// The to-dos that aren't on a day yet, the most urgent ones first.
    pub fn unplanned(&self) -> Vec<Todo> {
        let today = self.today();
        self.facts
            .todos
            .iter()
            .filter(|t| {
                !self.s.plan.slots.iter().any(|s| s.day >= today && s.todo.as_ref().is_some_and(|x| x.0 == t.path && x.1 == t.text))
            })
            .cloned()
            .collect()
    }
    /// How long a to-do takes: what you gave it before, what it says itself, or half an hour.
    pub fn takes(&self, t: &Todo) -> i32 {
        self.s
            .plan
            .longs
            .iter()
            .find(|l| l.0 == t.label)
            .map(|l| l.1)
            .or_else(|| read(&t.label).long.filter(|_| read(&t.label).from.is_none()))
            .unwrap_or(30)
    }
    fn remember_long(&mut self, label: &str, long: i32) {
        let l = &mut self.s.plan.longs;
        l.retain(|x| x.0 != label);
        l.insert(0, (label.into(), long));
        l.truncate(120);
        self.s.dirty = true;
    }
    fn plan_number(&mut self) -> u32 {
        self.s.plan.last += 1;
        self.s.plan.last
    }
    /// The plan was changed: cards and small windows show it.
    fn plan_changed(&mut self) {
        self.s.dirty = true;
        self.edits += 1;
        self.panes_stale();
        self.renew_info();
    }
    /// The slots as they are now, to take a change back.
    fn plan_undo(&mut self, said: &str) {
        let was = (self.s.plan.slots.clone(), self.s.plan.lessons.clone());
        self.undo_with(said.into(), move |a| {
            (a.s.plan.slots, a.s.plan.lessons) = was.clone();
            a.plan_changed();
            true
        });
    }
    pub fn plan_put(&mut self, mut s: Slot) -> u32 {
        s.n = self.plan_number();
        s.long = s.long.within(5, DAY_LONG);
        s.from = s.from.within(0, DAY_LONG - s.long);
        let n = s.n;
        self.s.plan.slots.push(s);
        // What was long ago isn't needed any more.
        let old = self.today() - 90;
        self.s.plan.slots.retain(|s| s.day > old);
        self.s.add("planned");
        self.plan_changed();
        n
    }
    pub fn plan_todo(&mut self, t: &Todo, day: i64, from: i32, long: i32) -> u32 {
        self.plan_put(Slot { day, from, long, title: t.label.clone(), todo: Some((t.path.clone(), t.text.clone())), ..Default::default() })
    }
    /// The first free time on a day for something that takes this long.
    pub fn free_at(&self, day: i64, long: i32) -> Option<i32> {
        let busy: Vec<(i32, i32)> = self.day_of(day).iter().map(|p| (p.from, p.to())).collect();
        let now = if day == self.today() { (self.minute_now() + STEP) / STEP * STEP } else { 0 };
        gaps(&busy, self.s.plan.begins.max(now), DAY_LONG).into_iter().find(|g| g.1 - g.0 >= long).map(|g| g.0)
    }
    /// Fills the free hours of a day: what's late or due first, then cards to practise, then the next exams.
    pub fn plan_for_me(&mut self, day: i64) {
        let today = self.today();
        let there = self.day_of(day);
        let busy: Vec<(i32, i32)> = there.iter().map(|p| (p.from, p.to())).collect();
        let from = if day == today { self.s.plan.begins.max((self.minute_now() + 19) / STEP * STEP) } else { self.s.plan.begins };
        let mut wants: Vec<Slot> = vec![];
        for t in self.unplanned() {
            if t.due.is_some_and(|d| d.at.div_euclid(DAY) <= day + 7) {
                wants.push(Slot {
                    long: self.takes(&t),
                    title: t.label.clone(),
                    todo: Some((t.path.clone(), t.text.clone())),
                    ..Default::default()
                });
            }
        }
        wants.truncate(8);
        let named = |l: &[Piece], w: &[Slot], t: &str| l.iter().any(|p| p.title == t) || w.iter().any(|s| s.title == t);
        if day == today {
            let mut l = vec![];
            for d in self.decks() {
                let n = self.plan_of(&d).today();
                if n > 0 {
                    l.push((n, d));
                }
            }
            if let Some((_, d)) = l.iter().max_by_key(|x| x.0) {
                let n: usize = l.iter().map(|x| x.0).sum();
                let title = if l.len() == 1 { format!("Practise {}", d.name) } else { "Practise your cards".into() };
                if !named(&there, &wants, &title) {
                    wants.push(Slot { long: (n as i32 / 3 / 5 * 5).within(20, 45), title, note: Some(d.id.clone()), ..Default::default() });
                }
            }
        }
        let exams: Vec<(String, String)> = self
            .facts
            .exams
            .iter()
            .filter(|e| (1..=35).contains(&(e.due.at.div_euclid(DAY) - day)))
            .map(|e| (format!("Study for {}", e.title.trim_start_matches("Exam: ")), e.path.clone()))
            .collect();
        for (title, path) in &exams {
            if !named(&there, &wants, title) {
                wants.push(Slot { long: 50, title: title.clone(), note: Some(path.clone()), ..Default::default() });
            }
        }
        // Five hours of work are enough for one day.
        let mut left = 300 - there.iter().filter(|p| !p.done).map(|p| p.long).sum::<i32>();
        wants.retain(|w| {
            left -= w.long;
            left >= 0
        });
        let places = fit(&wants.iter().map(|w| w.long).collect::<Vec<_>>(), &busy, from, self.s.plan.ends);
        let l: Vec<Slot> = wants.into_iter().zip(places).filter_map(|(w, at)| Some(Slot { day, from: at?, ..w })).collect();
        if l.is_empty() {
            self.sound(Sound::End);
            let why = if from + 30 > self.s.plan.ends {
                "The day is over. Try tomorrow."
            } else if left < 0 {
                "This day is full enough."
            } else {
                "There's nothing left to plan."
            };
            return self.toasts.plain(why);
        }
        self.plan_undo("The plan is as it was.");
        let n = l.len();
        for s in l {
            self.plan_put(s);
        }
        self.sound(Sound::Saved);
        self.toasts.with("wand-sparkles", &format!("{} planned, with breaks.", capital(&amount(n, "thing"))), act(|a| a.undo()));
    }
    fn slot(&mut self, n: u32) -> Option<&mut Slot> {
        self.s.plan.slots.iter_mut().find(|s| s.n == n)
    }
    /// Ticks something off, and its to-do in your notes with it.
    pub fn plan_tick(&mut self, p: &Piece) {
        if let Some((path, text)) = &p.todo {
            let todo = self
                .facts
                .todos
                .iter()
                .find(|t| t.path == *path && t.text == *text)
                .cloned()
                .or_else(|| self.home.done.values().find(|t| t.path == *path && t.text == *text).cloned());
            match todo {
                Some(t) => self.tick(&t),
                None => {
                    self.sound(Sound::Problem);
                    self.toasts.problem("That to-do isn't in the note any more.");
                }
            }
            return self.plan_changed();
        }
        let Some(s) = self.slot(p.n) else { return self.sound(Sound::End) };
        s.done = !s.done;
        let done = s.done;
        self.sound(if done { Sound::Tick } else { Sound::Untick });
        self.plan_changed();
    }
    /// The timer, for exactly this long.
    pub fn plan_timer(&mut self, p: &Piece) {
        self.s.timer.what = p.note.clone().unwrap_or_default();
        self.s.timer.minutes = (p.long as u32).within(5, 180);
        self.s.timer.rounds = 1;
        self.s.dirty = true;
        self.timer_start();
        self.sound(Sound::Start);
    }
    /// One line that says what and when: for your own things, and for lectures that come back.
    pub fn plan_add(&mut self, day: i64, text: &str) {
        let what = move |a: &App, t: &str| -> Result<(words::Said, Option<String>, i32, i32), String> {
            let s = read(t);
            if s.title.is_empty() {
                return Err("Write what it is, and when.".into());
            }
            let low = fold(&s.title);
            let note =
                a.v.notes_in("School")
                    .into_iter()
                    .find(|p| a.v.is_class(p) && fold(crate::vault::stem(p)) == low)
                    .or_else(|| a.v.notes_in("Projects").into_iter().find(|p| fold(crate::vault::stem(p)) == low));
            let long = s.long.unwrap_or(60);
            let from = s.from.or_else(|| a.free_at(day, long)).unwrap_or(a.s.plan.begins);
            Ok((s, note, from, long))
        };
        // A class comes back every week, even if you don't say so.
        let weekly = |s: &words::Said, note: &Option<String>| {
            !s.days.is_empty() && (s.every || note.as_ref().is_some_and(|n| n.starts_with("School/")))
        };
        self.open(
            Form::new("plan add", "What, and when?", "Add")
                .icon("calendar-plus")
                .kicker("gym 18:00 1h, or Art History every Monday 9-10:45 @ 2.14")
                .fill("Lunch 12:30 for 45 min", text, 1)
                .at_start(text.starts_with(' '))
                .says(move |a, f| match what(a, f.text(0)) {
                    Err(_) => String::new(),
                    Ok((s, note, from, long)) => {
                        let place = if s.place.is_empty() { String::new() } else { format!(", in {}", s.place) };
                        let when = if weekly(&s, &note) {
                            let l: Vec<&str> = s.days.iter().map(|d| WEEKDAYS[*d]).collect();
                            format!("Every {}", if l.len() == 7 { "day".into() } else { l.join(" and ") })
                        } else {
                            let d = s.days.first().map_or(day, |w| next_on(a.today(), *w));
                            capital(&day_name(d, a.today()))
                        };
                        format!("{when}, {} to {}: {}{place}", time(from), time(from + long), capital(&s.title))
                    }
                })
                .save(move |a, f| {
                    let (s, note, from, long) = what(a, f.text(0))?;
                    a.plan_undo("It's off the plan again.");
                    if weekly(&s, &note) {
                        for d in &s.days {
                            let n = a.plan_number();
                            a.s.plan.lessons.push(Lesson {
                                n,
                                weekday: *d,
                                from,
                                long,
                                title: capital(&s.title),
                                note: note.clone(),
                                place: s.place.clone(),
                                off: vec![],
                            });
                        }
                        a.s.add("lessons");
                        a.plan_changed();
                    } else {
                        let day = s.days.first().map_or(day, |w| next_on(a.today(), *w));
                        a.plan_put(Slot { day, from, long, title: capital(&s.title), note, ..Default::default() });
                    }
                    a.sound(Sound::Saved);
                    Ok(())
                }),
        );
    }
    /// What comes next today, or what's on right now.
    pub fn next_thing(&self) -> Option<Piece> {
        let now = self.minute_now();
        self.day_of(self.today()).into_iter().filter(|p| !p.done && p.to() > now).min_by_key(|p| p.from)
    }
    /// One line for below the clock, and whether it's on right now. Only what comes in the next hours.
    pub fn next_said(&mut self) -> Option<(String, bool)> {
        let key = (self.edits, self.now.div_euclid(60));
        if self.plan_next.0 != key {
            let now = self.minute_now();
            let said = self.next_thing().filter(|p| p.from - now <= 180).map(|p| {
                let place = if p.kind == Kind::Lesson && !p.about.is_empty() { format!(", in {}", p.about) } else { String::new() };
                let title = crate::change::natural_short(&p.title, 34);
                if p.from <= now {
                    (format!("{title}{place} until {}", time(p.to())), true)
                } else {
                    (format!("{} {title}{place}", time(p.from)), false)
                }
            });
            self.plan_next = (key, said);
        }
        self.plan_next.1.clone()
    }
    /// Says when something begins. A lecture is said ten minutes before.
    pub fn tend_plan(&mut self) {
        let minute = self.now.div_euclid(60);
        if std::mem::replace(&mut self.plan_seen, minute) == minute
            || !self.s.plan.says
            || self.s.plan.slots.is_empty() && self.s.plan.lessons.is_empty()
        {
            return;
        }
        let (today, now) = (self.today(), self.minute_now());
        if self.s.plan.said.0 != today {
            self.s.plan.said = (today, vec![]);
        }
        for p in self.day_of(today) {
            let early = if p.kind == Kind::Lesson { 10 } else { 0 };
            let since = now - (p.from - early);
            if p.done || !matches!(p.kind, Kind::Slot | Kind::Lesson) || !(0..=4).contains(&since) || self.s.plan.said.1.contains(&p.n) {
                continue;
            }
            self.s.plan.said.1.push(p.n);
            self.s.dirty = true;
            self.sound(Sound::Popup);
            let (q, n) = (p.clone(), p.n);
            if p.kind == Kind::Lesson {
                let about = format!("At {}{}", time(p.from), if p.about.is_empty() { String::new() } else { format!(", in {}", p.about) });
                let mut buttons = vec![];
                if let Some(c) = p.note.clone().filter(|c| self.v.is_class(c)) {
                    buttons.push((
                        "Make the note".to_string(),
                        act(move |a: &mut App| {
                            a.show_main();
                            a.new_lecture(&c);
                        }),
                    ));
                }
                self.say_out(
                    "graduation-cap",
                    &p.title,
                    &about,
                    buttons,
                    act(|a| {
                        a.show_main();
                        a.open_plan(None);
                    }),
                    20.0,
                );
            } else {
                let start = act(move |a: &mut App| a.plan_timer(&q));
                let later = act(move |a: &mut App| {
                    if let Some(s) = a.slot(n) {
                        s.from = (s.from + 10).min(DAY_LONG - s.long);
                        a.s.plan.said.1.retain(|x| *x != n);
                        a.plan_changed();
                    }
                });
                self.say_out(
                    "calendar-clock",
                    &p.title,
                    &format!("Until {}", time(p.to())),
                    vec![("Start the timer".into(), start), ("In 10 minutes".into(), later)],
                    act(|a| {
                        a.show_main();
                        a.open_plan(None);
                    }),
                    25.0,
                );
            }
        }
    }
}
/// The next day with this name, today included.
fn next_on(today: i64, on: usize) -> i64 {
    today + (on as i64 - weekday(today * DAY) as i64).rem_euclid(7)
}
/// "today", "tomorrow", "Monday", "Monday 11 January"
pub fn day_name(day: i64, today: i64) -> String {
    match day - today {
        0 => "today".into(),
        1 => "tomorrow".into(),
        -1 => "yesterday".into(),
        2..=6 => WEEKDAYS[weekday(day * DAY)].into(),
        _ => long_date(day * DAY),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stands_side_by_side() {
        assert_eq!(side_by_side(&[(0, 60), (60, 90)]), [(0, 1), (0, 1)]);
        assert_eq!(side_by_side(&[(0, 60), (30, 90), (60, 120), (200, 210)]), [(0, 2), (1, 2), (0, 2), (0, 1)]);
    }
    #[test]
    fn finds_what_is_free() {
        assert_eq!(gaps(&[(60, 120), (100, 150), (200, 400)], 0, 300), [(0, 60), (150, 200)]);
        assert_eq!(gaps(&[], 10, 20), [(10, 20)]);
    }
    #[test]
    fn plans_with_breaks_and_meals() {
        // Three things of 50 minutes from nine: after the second one there's a break.
        assert_eq!(fit(&[50, 50, 50], &[], 540, 1320), [Some(540), Some(590), Some(655)]);
        // Lunch stays free, and what's too long goes behind it.
        assert_eq!(fit(&[60], &[], 720, 1320), [Some(795)]);
        // Something short goes into the hole that was left.
        assert_eq!(fit(&[60, 30], &[], 720, 1320), [Some(795), Some(720)]);
        assert_eq!(fit(&[60], &[], 1300, 1320), [None]);
    }
    #[test]
    fn names_days() {
        let d = days_from(2026, 12, 25);
        assert_eq!(
            [day_name(d, d), day_name(d + 1, d), day_name(d + 3, d), day_name(d + 27, d)],
            ["today", "tomorrow", "Monday", "Thursday 21 January"]
        );
        assert_eq!(next_on(d, 1), d + 3);
        assert_eq!(next_on(d, 5), d);
    }
}
