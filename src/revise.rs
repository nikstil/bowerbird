//! The revision plan: what's on each exam, spread over the days before it. What you miss moves on to the days that are left.
use crate::{
    app::*,
    base::*,
    boxes::Form,
    gfx::*,
    pages::Body,
    sounds::Sound,
    ui::*,
    vault::{Exam, stem},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Revision {
    /// What you wrote is on it. With none, the chapters of its study cards are used.
    pub topics: Vec<String>,
    /// Each topic you've ticked off, and the day.
    pub done: BTreeMap<String, i64>,
    /// What was on the plan the last day you looked.
    pub day: i64,
    pub planned: Vec<String>,
}

/// What's on the plan.
#[derive(Default, Debug, PartialEq)]
pub struct Plan {
    /// For today, and whether each is done.
    pub today: Vec<(String, bool)>,
    /// For each day after it.
    pub later: Vec<(i64, Vec<String>)>,
    pub left: usize,
    /// How many from an earlier day were still to do.
    pub missed: usize,
}

/// Spreads what's left evenly. The last day before the exam is kept for looking everything over, when there's more than one.
pub fn plan(topics: &[String], r: &Revision, today: i64, exam: i64) -> Plan {
    let days = (exam - today - 1).max(1);
    let done_today: Vec<&String> = topics.iter().filter(|t| r.done.get(*t) == Some(&today)).collect();
    let left: Vec<&String> = topics.iter().filter(|t| !r.done.contains_key(*t)).collect();
    // Ticking one off doesn't bring a new one into today.
    let each = (left.len() + done_today.len()).div_ceil(days as usize);
    let more = each.saturating_sub(done_today.len()).min(left.len());
    let mut p = Plan { left: left.len(), ..Default::default() };
    p.today = done_today.iter().map(|t| ((*t).clone(), true)).chain(left[..more].iter().map(|t| ((*t).clone(), false))).collect();
    let rest = &left[more..];
    let after = (days - 1).max(1) as usize;
    let each = rest.len().div_ceil(after).max(1);
    p.later = rest.chunks(each).enumerate().map(|(i, c)| (today + 1 + i as i64, c.iter().map(|t| (*t).clone()).collect())).collect();
    if r.day > 0 && r.day < today {
        p.missed = r.planned.iter().filter(|t| !r.done.contains_key(*t) && topics.contains(t)).count();
    }
    p
}

struct Block {
    key: String,
    title: String,
    day: i64,
    deck: Option<String>,
    topics: Vec<String>,
    plan: Plan,
}

#[derive(Default)]
pub struct RevisePage {
    body: Body,
    begun: bool,
    blocks: Vec<Block>,
    /// What each row's press is for: the exam and the topic.
    rows: Vec<(usize, String)>,
}

impl RevisePage {
    fn read(&mut self, a: &mut App) {
        let today = a.now.div_euclid(DAY);
        let exams: Vec<Exam> = a.facts.exams.iter().filter(|e| e.due.at.div_euclid(DAY) >= today).cloned().collect();
        let decks = a.decks();
        let kept: Vec<(usize, i64)> = self.blocks.iter().map(|b| (b.plan.missed, b.day)).collect();
        self.blocks = exams
            .iter()
            .map(|e| {
                let key = e.title.to_lowercase();
                let mine: Vec<_> = decks.iter().filter(|d| a.exam_of(d).is_some_and(|x| x.title == e.title)).collect();
                let r = a.s.revision.get(&key).cloned().unwrap_or_default();
                let mut topics = r.topics.clone();
                if topics.is_empty() {
                    for d in &mine {
                        // (A note's own title as a heading isn't a topic.)
                        for c in d.chapters.iter().filter(|c| !c.is_empty() && **c != d.name && **c != stem(&d.id)) {
                            if !topics.contains(c) {
                                topics.push(c.clone());
                            }
                        }
                    }
                }
                let day = e.due.at.div_euclid(DAY);
                let mut p = plan(&topics, &r, today, day);
                if let Some(k) = kept.iter().find(|k| k.1 == day) {
                    p.missed = k.0;
                }
                Block { key, title: e.title.clone(), day, deck: mine.first().map(|d| d.id.clone()), topics, plan: p }
            })
            .collect();
        // Today's list is remembered, to see tomorrow what was left of it.
        for b in &self.blocks {
            if b.topics.is_empty() {
                continue;
            }
            let r = a.s.revision.entry(b.key.clone()).or_default();
            if r.day != today {
                r.day = today;
                r.planned = b.plan.today.iter().map(|t| t.0.clone()).collect();
                a.s.dirty = true;
            }
        }
    }
    fn tick(&mut self, a: &mut App, n: usize) {
        let Some((i, topic)) = self.rows.get(n).cloned() else { return };
        let Some(b) = self.blocks.get(i) else { return };
        let today = a.now.div_euclid(DAY);
        let r = a.s.revision.entry(b.key.clone()).or_default();
        if r.done.remove(&topic).is_some() {
            a.sound(Sound::Untick);
        } else {
            r.done.insert(topic, today);
            a.sound(Sound::Tick);
            a.s.add("revised");
        }
        a.s.dirty = true;
        self.read(a);
    }
}

impl App {
    pub fn open_revise(&mut self) {
        self.s.add("revise");
        self.open(RevisePage::default());
    }
    fn edit_topics(&mut self, key: String, title: String, now: Vec<String>) {
        let f = Form::new("topics", &format!("What's on {title}?"), "Save")
            .icon("list-checks")
            .fill("One topic on each line", &now.join("\n"), 8)
            .says(|_, f| {
                let n = f.text(0).lines().filter(|l| !l.trim().is_empty()).count();
                if n == 0 { "One topic on each line.".into() } else { format!("{}, spread over the days left.", amount(n, "topic")) }
            })
            .save(move |a, f| {
                let mut topics: Vec<String> = vec![];
                for l in f.text(0).lines() {
                    let t = l.trim().trim_start_matches(['-', '*', '•']).trim().to_string();
                    if !t.is_empty() && !topics.contains(&t) {
                        topics.push(t);
                    }
                }
                let r = a.s.revision.entry(key.clone()).or_default();
                r.topics = topics;
                r.day = 0;
                a.s.dirty = true;
                a.sound(Sound::Saved);
                a.renew();
                Ok(())
            });
        self.open(f);
    }
}

impl View for RevisePage {
    fn name(&self) -> &'static str {
        "revise"
    }
    fn state(&self) -> String {
        self.blocks
            .iter()
            .map(|b| {
                let today: Vec<String> = b.plan.today.iter().map(|t| format!("{}{}", t.0, if t.1 { " (done)" } else { "" })).collect();
                format!(
                    "{}: {} topics, today {}, {} later days, {} missed",
                    b.title,
                    b.topics.len(),
                    today.join(" + "),
                    b.plan.later.len(),
                    b.plan.missed
                )
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.read(a);
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Tick it off"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            self.read(a);
            a.ui.want = Some(id(("revise row", 0)));
        }
        let today = a.now.div_euclid(DAY);
        a.ui.fallback = if self.blocks.iter().any(|b| !b.plan.today.is_empty()) { id(("revise row", 0)) } else { id("page back") };
        let n: usize = self.blocks.iter().map(|b| b.plan.today.iter().filter(|t| !t.1).count()).sum();
        let count = if self.blocks.is_empty() {
            String::new()
        } else if n == 0 {
            "Done for today".into()
        } else {
            format!("{} for today", amount(n, "topic"))
        };
        let y = a.page_head("Revision plan", &count, vec![]);
        let wide = (w - edge * 2.0).min(980.0 * u);
        let rh = a.m(44.0, 62.0);
        let small = font(a.m(12.5, 17.0));
        self.body.follow(a, h - y);
        let total: f32 = self
            .blocks
            .iter()
            .map(|b| {
                a.m(86.0, 116.0)
                    + b.plan.today.len() as f32 * (rh + 6.0 * u)
                    + b.plan.later.len().min(5) as f32 * a.m(22.0, 30.0)
                    + 30.0 * u
            })
            .sum();
        let at = self.body.scroll.step(&mut a.ui, total + 90.0 * u - (h - y));
        self.body.begin(a, y);
        if self.blocks.is_empty() {
            a.g.text(
                "No exam with a date yet. Write one as a to-do, like “Design exam, due 21 Jan”, and it shows up here.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)),
                wide,
                QUIET,
            );
        }
        self.rows.clear();
        let mut cy = y - at;
        let start = cy;
        for i in 0..self.blocks.len() {
            let b = &self.blocks[i];
            let days = b.day - today;
            a.g.text(&b.title, edge, cy, font(a.m(19.0, 27.0)).bold().lines(1), wide - 340.0 * u, white(1.0));
            let when = match days {
                0 => "today".to_string(),
                1 => "tomorrow".into(),
                n => format!("in {n} days"),
            };
            let about = format!(
                "{} · {when}{}",
                long_date(b.day * DAY),
                match b.plan.left {
                    0 if !b.topics.is_empty() => " · everything ticked off".to_string(),
                    0 => String::new(),
                    n => format!(" · {} left", amount(n, "topic")),
                }
            );
            a.g.text(&about, edge, cy + a.m(27.0, 38.0), small, wide, QUIET);
            // Its buttons, on the right.
            let (key, title, topics, deck) = (b.key.clone(), b.title.clone(), b.topics.clone(), b.deck.clone());
            let label = if topics.is_empty() { "Add what's on it" } else { "Change topics" };
            let bw = a.pill_width(label, true);
            let mut right = edge + wide - bw;
            let key_edit = id(("revise topics", i));
            self.body.at(key_edit, cy - y + at, cy - y + at + a.m(46.0, 62.0));
            a.pill(key_edit, (right, cy), label, Some("pencil"), 0.0, false, {
                let (key, title, topics) = (key.clone(), title.clone(), topics.clone());
                act(move |a| a.edit_topics(key.clone(), title.clone(), topics.clone()))
            });
            if let Some(d) = deck {
                right -= a.pill_width("Study cards", true) + 12.0 * u;
                let key_study = id(("revise study", i));
                self.body.at(key_study, cy - y + at, cy - y + at + a.m(46.0, 62.0));
                a.pill(key_study, (right, cy), "Study cards", Some("graduation-cap"), 0.0, false, act(move |a| a.open_practise(Some(&d))));
            }
            cy += a.m(58.0, 80.0);
            if b.plan.missed > 0 {
                let t = format!("{} from before moved on to the days left.", amount(b.plan.missed, "topic"));
                a.g.text(&t, edge, cy, small.weight(600), wide, accent(1.0));
                cy += a.m(22.0, 30.0);
            }
            for (topic, done) in &b.plan.today {
                let n = self.rows.len();
                self.rows.push((i, topic.clone()));
                let row = r(edge, cy, wide, rh);
                let key = id(("revise row", n));
                self.body.at(key, cy - y + at, cy - y + at + rh);
                a.ui.put(&a.g, key, row, Act::Tell(n as u32));
                let hot = a.ui.ease(key ^ 3, a.ui.lit(key) as u8 as f32, 0.14);
                a.card_glass(row, hot, 12.0 * u);
                let s = a.m(22.0, 30.0);
                let tick = r(row.x + 14.0 * u, row.cy() - s / 2.0, s, s);
                if *done {
                    a.g.block(tick, s / 2.0, accent(0.95));
                    a.g.icon("check", tick.x + s * 0.18, tick.y + s * 0.18, s * 0.64, 3.0, on_accent());
                } else {
                    a.g.frame(tick, s / 2.0, 2.0 * u, white(0.55));
                }
                let ty = font(a.m(15.0, 21.0)).lines(1);
                a.g.text(
                    topic,
                    tick.right() + 14.0 * u,
                    row.cy() - ty.size * 0.67,
                    ty,
                    wide - s - 56.0 * u,
                    white(if *done { 0.55 } else { 0.97 }),
                );
                a.ring(key, row, 12.0 * u);
                cy += rh + 6.0 * u;
            }
            for (day, list) in b.plan.later.iter().take(5) {
                let when = if *day == today + 1 { "Tomorrow".to_string() } else { long_date(day * DAY) };
                a.g.text(&format!("{when}:  {}", list.join(", ")), edge + 14.0 * u, cy + 4.0 * u, small.lines(1), wide - 20.0 * u, QUIET);
                cy += a.m(22.0, 30.0);
            }
            cy += 30.0 * u;
        }
        let _ = start;
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.tick(a, n as usize);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain()
            && p.key == Key::Char('x')
            && let Some(n) = (0..self.rows.len()).find(|n| id(("revise row", *n)) == a.ui.focus)
        {
            self.tick(a, n);
            return true;
        }
        crate::pages::page_key(a, &mut self.body, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn topics(n: usize) -> Vec<String> {
        (1..=n).map(|i| format!("T{i}")).collect()
    }
    #[test]
    fn spreads_and_replans() {
        let all = topics(10);
        let mut r = Revision::default();
        // Six days to go: five to study in, two topics a day.
        let p = plan(&all, &r, 100, 106);
        assert_eq!(p.today, [("T1".to_string(), false), ("T2".to_string(), false)]);
        assert_eq!(p.later.len(), 4);
        assert_eq!(p.later.iter().map(|d| d.1.len()).sum::<usize>(), 8);
        // Ticking one off keeps today at two.
        r.done.insert("T1".into(), 100);
        let p = plan(&all, &r, 100, 106);
        assert_eq!(p.today, [("T1".to_string(), true), ("T2".to_string(), false)]);
        // T2 was missed: it comes back the next day, and the days get fuller.
        r.day = 100;
        r.planned = vec!["T1".into(), "T2".into()];
        let p = plan(&all, &r, 102, 106);
        assert_eq!(p.missed, 1);
        assert_eq!(p.today.len(), 3);
        assert_eq!(p.today[0].0, "T2");
        // The day before, and the day itself: everything still left is for now (T1 is done).
        assert_eq!(plan(&all, &r, 105, 106).today.len(), 9);
        assert_eq!(plan(&all, &r, 106, 106).today.len(), 9);
        assert_eq!(plan(&[], &r, 100, 106), Plan { missed: 0, ..Default::default() });
    }
}
