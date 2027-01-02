//! Timelines: everything that has a year, on one line through time.
//!
//! They make themselves. Your world gives its events and the lives of its characters, a set of study cards gives
//! its movements and works, and any note with four or more lines that begin with a year is a timeline as well.
mod game;
mod page;
pub mod when;

use crate::{app::*, base::*, boxes::*, gfx::*, pics::*, sounds::Sound, ui::*, vault::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    rc::Rc,
};
pub use when::When;
use when::{last_year, when_at, when_in, year};

/// So many lines have to begin with a year before a note counts as a timeline.
const LEAST: usize = 4;

/// Something that happened.
#[derive(Clone, Debug)]
pub struct Entry {
    pub at: When,
    /// Where it stands on the line: where it begins, or the middle for a work that's only known to be from about that time.
    pub pos: f64,
    pub title: String,
    pub about: String,
    pub src: Option<Src>,
    /// Which stretch of time it belongs to.
    pub era: Option<usize>,
    /// The note it's in, and on which line. No line: the note is about it.
    pub path: String,
    pub line: Option<usize>,
}
/// A stretch of time: a movement, a war, a life.
#[derive(Clone, Debug)]
pub struct Era {
    pub name: String,
    pub about: String,
    pub from: f64,
    pub to: f64,
    pub path: String,
    pub colour: Colour,
    /// How many entries it has.
    pub n: usize,
}
#[derive(Clone, Debug, Default)]
pub struct Line {
    /// "world", or the note it comes from.
    pub id: String,
    pub name: String,
    pub entries: Vec<Entry>,
    pub eras: Vec<Era>,
    /// Its years are ours, not those of an invented world.
    pub real: bool,
}
impl Line {
    pub fn world(&self) -> bool {
        self.id == "world"
    }
    /// From the first year to the last.
    pub fn span(&self) -> (f64, f64) {
        let all = self.entries.iter().map(|e| (e.at.from, e.at.to.unwrap_or(e.at.from))).chain(self.eras.iter().map(|e| (e.from, e.to)));
        let (from, to) = all.fold((f64::MAX, f64::MIN), |x, y| (x.0.min(y.0), x.1.max(y.1)));
        if from > to { (0.0, 10.0) } else { (from, to) }
    }
    pub fn year(&self, y: f64) -> String {
        year(y, self.real)
    }
    /// A time in words: "1919", "1919 to 1933", "12 March 1919".
    pub fn said(&self, w: When) -> String {
        let one = |y: f64| {
            if !w.fine {
                return self.year(y);
            }
            let m = (y.rem_euclid(1.0) * 12.0 + 0.001).floor();
            let d = ((y.rem_euclid(1.0) * 12.0 - m) * 31.0).round() as i32 + 1;
            let m = MONTHS[(m as usize).min(11)];
            if d == 1 { format!("{m} {}", self.year(y)) } else { format!("{d} {m} {}", self.year(y)) }
        };
        match w.to {
            // The 1920s, the 19th century.
            Some(to) if (to - w.from - 9.99).abs() < 0.001 => format!("{}s", self.year(w.from)),
            Some(to) if (to - w.from - 99.98).abs() < 0.001 => format!("{}s", self.year(w.from)),
            Some(to) if (to - w.from - 99.99).abs() < 0.001 && w.from >= 0.0 => {
                let n = w.from as i64 / 100 + 1;
                format!("{n}{} century", if (n / 10) % 10 == 1 { "th" } else { ["th", "st", "nd", "rd", "th"][(n % 10).min(4) as usize] })
            }
            Some(to) if one(to) != one(w.from) => format!("{} to {}", one(w.from), one(to)),
            _ => one(w.from),
        }
    }
    pub fn about(&self) -> String {
        let (from, to) = self.span();
        let n = if self.entries.is_empty() {
            amount(self.eras.len(), "stretch").replace("stretchs", "stretches")
        } else {
            amount(self.entries.len(), "thing")
        };
        format!("{n}, {} to {}", self.year(from), self.year(to))
    }
    fn finish(mut self) -> Line {
        self.eras.sort_by(|a, b| a.from.total_cmp(&b.from).then(b.to.total_cmp(&a.to)));
        for (i, e) in self.eras.iter_mut().enumerate() {
            e.colour = hue(i);
        }
        self
    }
}
/// A colour for each stretch, so that neighbours never look alike.
fn hue(i: usize) -> Colour {
    let h = (0.56 + i as f32 * 0.618_034).fract() * 6.0;
    let x = |shift: f32| {
        let k = (h + shift).rem_euclid(6.0);
        (k.min(4.0 - k)).within(0.0, 1.0)
    };
    let (r, g, b) = (x(2.0), x(0.0), x(4.0));
    // Soft, so that white can be read on it.
    let soft = |c: f32| 0.34 + 0.46 * c;
    [soft(r), soft(g) * 0.92, soft(b), 1.0]
}

#[derive(Clone, Serialize, Deserialize, Default, Debug)]
#[serde(default)]
pub struct TimesSet {
    /// The one you looked at last.
    pub last: String,
    /// How many you got right in a row of ten, for each.
    pub best: BTreeMap<String, u32>,
}
/// What's been read so far.
#[derive(Default)]
pub struct Times {
    looked: Option<u64>,
    lines: Vec<Rc<Line>>,
    read: HashMap<String, (i64, Vec<Raw>)>,
}
/// A line in a note that begins with a year.
#[derive(Clone, Debug, PartialEq)]
struct Raw {
    at: When,
    title: String,
    about: String,
    picture: Option<String>,
    line: usize,
}

/// The picture a line shows, and the line without it.
fn without_picture(t: &str) -> (Option<String>, String) {
    if let Some(i) = t.find("![[")
        && let Some(n) = t[i..].find("]]")
    {
        let name = t[i + 3..i + n].split('|').next().unwrap_or("").trim().to_string();
        return (is_picture(&name).then_some(name), format!("{}{}", &t[..i], &t[i + n + 2..]));
    }
    (None, t.to_string())
}
/// Finds the lines of a note that begin with a year, also in tables and headings.
fn read_note(text: &str, now: f64) -> Vec<Raw> {
    let mut out: Vec<Raw> = vec![];
    let mut code = false;
    let mut front = text.starts_with("---");
    for (i, raw) in text.lines().enumerate() {
        let t = raw.trim();
        if front {
            front = i == 0 || t != "---";
            continue;
        }
        if t.starts_with("```") {
            code = !code;
        }
        if code || t.is_empty() {
            continue;
        }
        let table = t.starts_with('|');
        let t = t.trim_start_matches(['#', '>', '|']).trim_start();
        let t = ["- ", "* ", "+ "].iter().find_map(|m| t.strip_prefix(m)).unwrap_or(t).trim_start();
        if t.starts_with("[ ]") || t.starts_with("[x]") {
            continue;
        }
        let t = t.trim_start_matches(['*', '_']);
        if !t.starts_with(|c: char| c.is_ascii_digit() || c.is_alphabetic() || c == '~') {
            continue;
        }
        let Some((at, n)) = when_at(t, false, now) else { continue };
        let rest = &t[n..];
        // What follows has to look like the thing itself: "1919: …", "1919 Bauhaus", not "1919 was a good year for …" in a sentence.
        let after = rest.trim_start_matches(['*', '_', ')', ' ']);
        let marked = after.starts_with([':', '–', '—', '-', '|', ',']) || rest.starts_with("**");
        let begins = after.trim_start_matches([':', '–', '—', '-', '|', ',', '*', '_', ' ']);
        if begins.is_empty() || !(marked || begins.starts_with(|c: char| c.is_uppercase() || c == '[' || c == '!')) {
            continue;
        }
        let (picture, words) = without_picture(begins);
        let (title, about) = if table {
            let mut cells = words.split('|').map(|c| c.trim());
            (cells.next().unwrap_or("").to_string(), cells.next().unwrap_or("").to_string())
        } else if let Some((a, b)) =
            [" — ", " – ", ": ", ". "].iter().find_map(|s| words.split_once(s)).filter(|(a, _)| a.chars().count() > 2)
        {
            (a.to_string(), b.to_string())
        } else {
            (words.clone(), String::new())
        };
        let title = plain(&title).trim().trim_end_matches('.').to_string();
        if !title.is_empty() {
            out.push(Raw { at, title: capital(&title), about: plain(&about).trim().to_string(), picture, line: i });
        }
    }
    out
}
/// What a card asks about a time: "Art Deco: from when to when?" is about Art Deco.
fn asks_when(front: &str) -> Option<String> {
    let f = front.trim().trim_end_matches('?').trim();
    let low = f.to_lowercase();
    for tail in [": from when to when", ": when", ", when", ": what year", ": which year"] {
        if low.ends_with(tail) {
            return Some(f[..f.len() - tail.len()].to_string());
        }
    }
    for head in [
        "when was ",
        "when were ",
        "when did ",
        "when is ",
        "in which year was ",
        "in which year did ",
        "in what year was ",
        "in what year did ",
    ] {
        if low.starts_with(head) {
            return Some(capital(&f[head.len()..]));
        }
    }
    None
}
/// "William Morris, Strawberry Thief, 1883" is a work and who made it.
fn work(more: &str, year_at: usize) -> (String, String) {
    let t = more[..year_at].trim_end_matches(|c: char| c == ',' || c == '(' || c.is_whitespace());
    let t = t.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '"' && c != ')' && c != '”' && c != '.' && c != '!');
    match t.split_once(", ") {
        Some((who, what)) if !what.trim().is_empty() => (capital(what.trim()), who.trim().to_string()),
        _ => (t.to_string(), String::new()),
    }
}
/// Which properties of a world note are a time, and how to say it.
const TIMES: [(&str, &str); 14] = [
    ("when", ""),
    ("year", ""),
    ("date", ""),
    ("born", " is born"),
    ("died", " dies"),
    ("founded", " is founded"),
    ("built", " is built"),
    ("made", " is made"),
    ("created", " is made"),
    ("discovered", " is discovered"),
    ("lost", " is lost"),
    ("destroyed", " is destroyed"),
    ("fallen", " falls"),
    ("ended", " ends"),
];

impl App {
    fn this_year(&self) -> f64 {
        let (y, m, d) = civil(self.now);
        y as f64 + (m as f64 - 1.0) / 12.0 + (d as f64 - 1.0) / 372.0
    }
    /// All timelines there are: your world first, then the ones with the most on them.
    pub fn time_lines(&mut self) -> Vec<Rc<Line>> {
        if self.times.looked == Some(self.edits) {
            return self.times.lines.clone();
        }
        self.times.looked = Some(self.edits);
        let mut lines: Vec<Line> = self.world_line().into_iter().collect();
        let now = self.this_year();
        for d in self.decks() {
            if let Some(l) = self.deck_line(&d, now) {
                lines.push(l);
            }
        }
        let mut read = std::mem::take(&mut self.times.read);
        read.retain(|p, _| self.v.notes.contains_key(p));
        let new: Vec<(&String, i64, &str)> = (self.v.notes.iter())
            .filter(|(p, n)| !(p.starts_with("Templates/") || p.starts_with("World/")) && read.get(*p).is_none_or(|r| r.0 != n.time))
            .map(|(p, n)| (p, n.time, &*n.text))
            .collect();
        read.extend(crate::vault::in_parts(&new, 60, |l| l.iter().map(|(p, t, x)| ((*p).clone(), (*t, read_note(x, now)))).collect()));
        for (p, n) in &self.v.notes {
            if p.starts_with("Templates/") || p.starts_with("World/") || lines.iter().any(|l| l.id == *p) {
                continue;
            }
            let entry = read.entry(p.clone()).or_insert((i64::MIN, vec![]));
            if entry.0 != n.time {
                *entry = (n.time, read_note(&n.text, now));
            }
            if entry.1.len() < LEAST {
                continue;
            }
            let mut l = Line { id: p.clone(), name: stem(p).to_string(), real: true, ..Default::default() };
            for x in &entry.1 {
                let src = x.picture.as_ref().and_then(|n| self.v.linked(n, p)).map(|f| self.file_src(&f));
                match x.at.to {
                    Some(to) if src.is_none() => l.eras.push(Era {
                        name: x.title.clone(),
                        about: x.about.clone(),
                        from: x.at.from,
                        to,
                        path: p.clone(),
                        colour: INK,
                        n: 0,
                    }),
                    _ => l.entries.push(Entry {
                        at: x.at,
                        pos: x.at.from,
                        title: x.title.clone(),
                        about: x.about.clone(),
                        src,
                        era: None,
                        path: p.clone(),
                        line: Some(x.line),
                    }),
                }
            }
            l = l.finish();
            // What happened within a stretch belongs to the shortest one around it.
            for e in &mut l.entries {
                e.era = (0..l.eras.len())
                    .filter(|i| l.eras[*i].from <= e.pos && e.pos <= l.eras[*i].to)
                    .min_by(|a, b| (l.eras[*a].to - l.eras[*a].from).total_cmp(&(l.eras[*b].to - l.eras[*b].from)));
            }
            lines.push(l);
        }
        self.times.read = read;
        for l in &mut lines {
            l.entries.sort_by(|a, b| a.pos.total_cmp(&b.pos));
            for i in 0..l.eras.len() {
                l.eras[i].n = l.entries.iter().filter(|e| e.era == Some(i)).count();
            }
        }
        let from = lines.first().is_some_and(|l| l.world()) as usize;
        lines[from..].sort_by_key(|l| std::cmp::Reverse(l.entries.len() + l.eras.len()));
        self.times.lines = lines.into_iter().map(Rc::new).collect();
        self.times.lines.clone()
    }
    fn world_line(&mut self) -> Option<Line> {
        if !self.v.has_folder("World") {
            return None;
        }
        let mut l = Line { id: "world".into(), name: "Your world".into(), ..Default::default() };
        for p in self.v.notes_in("World") {
            let Some(n) = self.v.note(&p).cloned() else { continue };
            let time = |name: &str| n.prop(name).filter(|v| !v.trim().is_empty()).and_then(|v| when_in(v, f64::MAX));
            let about = self.v.summary_of(&p);
            let mut put = |at: When, title: String, a: &App| {
                l.entries.push(Entry {
                    at,
                    pos: at.from,
                    title,
                    about: about.clone(),
                    src: Some(a.note_item(&p).picture().clone()),
                    era: None,
                    path: p.clone(),
                    line: None,
                });
            };
            for (name, said) in TIMES {
                if let Some(mut at) = time(name) {
                    at.to = at.to.filter(|t| *t < 1e12);
                    put(at, format!("{}{said}", n.name), self);
                }
            }
            // A war that lasted, or a life.
            let lasted = time("when").and_then(|w| Some((w.from, w.to.filter(|t| *t < 1e12)?)));
            let life = time("born")
                .zip(time("died"))
                .or(time("founded").zip(time("destroyed").or(time("ended")).or(time("fallen"))))
                .map(|(a, b)| (a.from, b.from));
            if let Some((from, to)) = lasted.or(life).filter(|x| x.1 > x.0) {
                l.eras.push(Era { name: n.name.clone(), about, from, to, path: p.clone(), colour: INK, n: 0 });
            }
        }
        if l.entries.is_empty() {
            return None;
        }
        let mut l = l.finish();
        for e in &mut l.entries {
            e.era = l.eras.iter().position(|x| x.path == e.path);
        }
        Some(l)
    }
    /// The movements and works in a set of study cards.
    fn deck_line(&self, d: &crate::practise::cards::Deck, now: f64) -> Option<Line> {
        let mut l = Line { id: d.id.clone(), name: d.name.clone(), real: true, ..Default::default() };
        let mut names: Vec<(Entry, String)> = vec![];
        for c in &d.cards {
            let entry = |at: When, title: String, about: String| Entry {
                at,
                pos: at.middle(),
                title,
                about,
                src: c.picture.as_ref().map(|p| self.pics.file(p)),
                era: None,
                path: d.id.clone(),
                line: Some(c.line),
            };
            if let Some(what) = asks_when(&c.front) {
                let Some((at, _)) = when_at(&c.back, false, now) else { continue };
                match at.to {
                    Some(to) if c.picture.is_none() => {
                        l.eras.push(Era { name: what, about: c.more.clone(), from: at.from, to, path: d.id.clone(), colour: INK, n: 0 })
                    }
                    _ => names.push((entry(at, what, c.more.clone()), String::new())),
                }
            } else if c.picture.is_some() {
                let text = if c.more.is_empty() { &c.back } else { &c.more };
                let Some((at, i)) = last_year(text, now) else { continue };
                let (title, about) = work(text, i);
                if !title.is_empty() {
                    names.push((entry(at, title, about), c.back.clone()));
                }
            }
        }
        if names.len() + l.eras.len() < LEAST {
            return None;
        }
        // One picture can be on several cards.
        let mut seen = std::collections::HashSet::new();
        names.retain(|(e, _)| seen.insert((e.title.clone(), e.at.from as i64)));
        let mut l = l.finish();
        for (mut e, name) in names {
            e.era = l.eras.iter().position(|x| fold(&x.name) == fold(&name));
            l.entries.push(e);
        }
        Some(l)
    }
    /// Opens a timeline, or the one you looked at last.
    pub fn open_times(&mut self, id: Option<&str>) {
        let lines = self.time_lines();
        let want = id.unwrap_or(&self.s.times.last).to_string();
        let line = lines.iter().find(|l| l.id == want).or(lines.first()).cloned();
        if let Some(l) = &line {
            self.s.times.last = l.id.clone();
            self.s.dirty = true;
        }
        self.s.add("timeline");
        self.page(page::TimesPage::new(line));
        self.check_trophies();
    }
    /// The timeline a note has or is on, as far as they have been read.
    pub fn line_with(&self, path: &str) -> Option<&Rc<Line>> {
        let name = fold(stem(path));
        self.times.lines.iter().find(|l| l.id == path || (!l.world() && fold(&l.name) == name) || l.entries.iter().any(|e| e.path == path))
    }
    /// Opens the timeline a note is on, at its place.
    pub fn show_on_line(&mut self, path: &str) {
        self.time_lines();
        let Some(l) = self.line_with(path).cloned() else { return };
        self.open_times(Some(&l.id));
        let at = l.entries.iter().position(|e| e.path == path && e.line.is_none());
        self.settle();
        if let Some(i) = at {
            self.with_view::<page::TimesPage, _>(|v, _| v.start_at(i));
        }
    }
    pub fn choose_line(&mut self) {
        let b = Chooser::new("lines", "Which timeline?", 860.0, (256.0, 168.0), move |a, _| {
            a.time_lines()
                .into_iter()
                .map(|l| {
                    let src = l.entries.iter().find_map(|e| e.src.clone()).unwrap_or(Src::Paint("horizon", l.name.clone(), None));
                    let id_ = l.id.clone();
                    Cell {
                        key: id(("line cell", &l.id)),
                        title: l.name.clone(),
                        about: l.about(),
                        src: Some(src),
                        at: (0.5, 0.5),
                        act: act(move |a| {
                            a.close(true);
                            a.settle();
                            if a.with_view::<page::TimesPage, _>(|v, a| v.show_line(a, &id_)).is_none() {
                                a.open_times(Some(&id_));
                            }
                        }),
                        ..Default::default()
                    }
                })
                .collect()
        })
        .about("Any note with four or more lines that begin with a year is a timeline too.");
        self.open(b);
    }
    /// Asks for something new on a timeline.
    fn add_time(&mut self, l: &Line, at: Option<f64>) {
        let year_ = at.map_or(String::new(), |y| l.year(y));
        let real = l.real;
        let now = self.this_year();
        let read = move |t: &str| if real { when_at(t.trim(), false, now).map(|w| w.0) } else { when_in(t, f64::MAX) };
        let id_ = l.id.clone();
        let line = l.clone();
        let world = l.world();
        self.open(
            Form::new("time", if world { "What happened?" } else { "Add something" }, "Add")
                .icon("hourglass")
                .field(if world { "The name, such as The Long Winter" } else { "What it is" }, 1)
                .fill(if world { "When: 212, or 212 to 215" } else { "When: 1919, or 1919 to 1933" }, &year_, 1)
                .field("One line about it (you can leave this empty)", 1)
                .says(move |_, f| match read(f.text(1)) {
                    Some(w) => format!("It goes at {}.", line.said(When { to: w.to.filter(|t| *t < 1e12), ..w })),
                    None if f.text(1).trim().is_empty() => String::new(),
                    None => "Write the year as a number.".into(),
                })
                .save(move |a, f| {
                    let (name, when, about) = (f.text(0).trim().to_string(), f.text(1).trim().to_string(), f.text(2).trim().to_string());
                    if name.is_empty() {
                        return Err("It needs a name.".into());
                    }
                    if read(&when).is_none() {
                        return Err("Write the year as a number.".into());
                    }
                    if world {
                        let path = a.make_note(
                            "World/Events",
                            &name,
                            "Event",
                            "---\ntype: event\ncover:\nsummary:\nwhen:\nwhere:\n---\nPart of [[World]]\n\n## What happened\n\n",
                            "event",
                            |t| {
                                let t = with_prop(&t, "when", Some(&when));
                                if about.is_empty() { t } else { with_prop(&t, "summary", Some(&about)) }
                            },
                        )?;
                        a.renew();
                        a.toasts.plain(format!("{} is on the timeline, with a note of its own.", stem(&path)));
                    } else {
                        let deck = a.decks().iter().any(|d| d.id == id_);
                        let line = match (deck, about.is_empty()) {
                            (true, true) => format!("- {name}: when? :: {when}"),
                            (true, false) => format!("- {name}: when? :: {when} — {about}"),
                            (false, true) => format!("- {when}: {name}"),
                            (false, false) => format!("- {when}: {name} — {about}"),
                        };
                        let y = read(&when).map_or(0.0, |w| w.from);
                        let below = if deck {
                            None
                        } else {
                            read_note(&a.v.note(&id_).map_or(String::new(), |n| n.text.clone()), now)
                                .iter()
                                .filter(|r| r.at.from <= y)
                                .map(|r| r.line)
                                .max()
                        };
                        a.change(&id_, "It's off the timeline again.", |t| Some(put_below(t, below, &line)));
                    }
                    a.sound(Sound::Saved);
                    Ok(())
                }),
        );
    }
    /// Another year for something in your world.
    fn change_time(&mut self, e: &Entry) {
        let Some((name, value)) = self.v.note(&e.path).and_then(|n| {
            TIMES
                .iter()
                .find(|(p, said)| {
                    n.prop(p).and_then(|v| when_in(v, f64::MAX)).is_some_and(|w| w.from == e.at.from) && e.title.ends_with(said)
                })
                .map(|(p, _)| (*p, n.prop(p).unwrap_or_default().to_string()))
        }) else {
            return;
        };
        let path = e.path.clone();
        self.open(
            Form::new("time change", &format!("When was it? {}", e.title), "Save")
                .icon("hourglass")
                .fill("212, or 212 to 215", &value, 1)
                .save(move |a, f| {
                    let when = f.text(0).trim().to_string();
                    if when_in(&when, 0.0).is_none() {
                        return Err("Write the year as a number.".into());
                    }
                    a.change(&path, "It's back where it was.", |t| Some(with_prop(t, name, Some(&when))));
                    a.sound(Sound::Saved);
                    Ok(())
                }),
        );
    }
}
/// Puts a line below another one, or at the end.
fn put_below(text: &str, line: Option<usize>, new: &str) -> String {
    let mut l: Vec<&str> = text.lines().collect();
    match line {
        Some(i) if i < l.len() => l.insert(i + 1, new),
        _ => {
            while l.last().is_some_and(|x| x.trim().is_empty()) {
                l.pop();
            }
            l.push(new);
        }
    }
    l.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lines_that_begin_with_a_year() {
        let t = "---\ndate: 2027\n---\n# Poster history\n\n- 1890: Mucha arrives in Paris\n- **1919** Bauhaus opens in Weimar. It lasts fourteen years.\n* 1919–1933 — Bauhaus — a school\n## 1925 Futura\n| 1957 | Helvetica | Max Miedinger |\n- [ ] 1960 not a to-do\n1984 was a good year for computers\n- 30 minutes of reading\n- 1972: ![[munich.png]] Munich Olympics\n```\n1999: code\n```\n";
        let l = read_note(t, 2027.0);
        let said: Vec<String> = l
            .iter()
            .map(|r| {
                format!(
                    "{}{}|{}|{}|{}|{}",
                    r.at.from,
                    r.at.to.map_or(String::new(), |t| format!("-{t}")),
                    r.title,
                    r.about,
                    r.picture.clone().unwrap_or_default(),
                    r.line
                )
            })
            .collect();
        assert_eq!(
            said,
            [
                "1890|Mucha arrives in Paris|||5",
                "1919|Bauhaus opens in Weimar|It lasts fourteen years.||6",
                "1919-1933|Bauhaus|a school||7",
                "1925|Futura|||8",
                "1957|Helvetica|Max Miedinger||9",
                "1972|Munich Olympics||munich.png|13",
            ]
        );
        assert_eq!(put_below("a\nb\nc\n", Some(1), "x"), "a\nb\nx\nc\n");
        assert_eq!(put_below("a\n\n", None, "x"), "a\nx\n");
    }
    #[test]
    fn cards_about_a_time() {
        assert_eq!(asks_when("Art Deco: from when to when?").as_deref(), Some("Art Deco"));
        assert_eq!(asks_when("When was the Bauhaus founded?").as_deref(), Some("The Bauhaus founded"));
        assert_eq!(asks_when("Which movement is this?"), None);
        let l = "Walter Crane, Season ticket, New Gallery, 1890";
        assert_eq!(work(l, l.len() - 4), ("Season ticket, New Gallery".into(), "Walter Crane".into()));
        assert_eq!(work("Snakeshead, 1876", 12), ("Snakeshead".into(), String::new()));
    }
    #[test]
    fn times_in_words() {
        let l = Line { real: true, ..Default::default() };
        let w = |t: &str| l.said(when_at(t, false, 2027.0).unwrap().0);
        assert_eq!(
            (w("1920s"), w("18th century"), w("1800s"), w("21st century")),
            ("1920s".into(), "18th century".into(), "1800s".into(), "21st century".into())
        );
        assert_eq!(
            (w("1919"), w("1919-33"), w("12 March 1919"), w("March 1919"), w("300 BC")),
            ("1919".into(), "1919 to 1933".into(), "12 March 1919".into(), "March 1919".into(), "300 BC".into())
        );
    }
}
