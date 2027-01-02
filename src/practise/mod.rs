//! Practise: cards made from your own notes, asked again just before you'd forget them, and planned
//! towards your exams.
pub mod cards;
pub mod memory;
mod page;
mod round;
pub use round::confetti;

use crate::{
    app::*,
    base::*,
    pics::Src,
    ui::*,
    vault::{Exam, stem},
};
use cards::*;
use memory::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
};

/// The deck about your own world.
pub const WORLD: &str = "deck:world";

/// What you've learned so far. It has a file of its own beside the settings.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Learned {
    pub cards: BTreeMap<u64, Trace>,
    /// For each day: how many answers, and how many of them were right.
    pub days: BTreeMap<i64, (u32, u32)>,
    /// Notes you added, and decks you took away.
    pub own: Vec<String>,
    pub hidden: Vec<String>,
    /// New cards a day, where you chose that yourself.
    pub pace: BTreeMap<String, u32>,
    /// The last mock exams of each deck, out of 20.
    pub mocks: BTreeMap<String, Vec<(i64, f32)>>,
    #[serde(skip)]
    path: PathBuf,
    #[serde(skip)]
    pub dirty: bool,
    /// The file couldn't be read at the start, so it isn't kept as the spare.
    #[serde(skip)]
    broken: bool,
    /// Goes up with every answer.
    #[serde(skip)]
    pub turn: u64,
}
impl Learned {
    pub fn load(folder: &Path) -> Learned {
        let path = folder.join("practise.json");
        let read = |p: &Path| fs::read(p).ok().and_then(|b| serde_json::from_slice::<Learned>(&b).ok());
        let own = read(&path);
        let broken = own.is_none();
        let mut l = own.or_else(|| read(&path.with_extension("bak"))).unwrap_or_default();
        (l.path, l.broken) = (path, broken);
        l
    }
    /// Writes a new file first and then swaps it in, so a power cut can't leave half a file.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty || self.path.as_os_str().is_empty() {
            return Ok(());
        }
        let (to, b, whole) = (self.path.clone(), serde_json::to_vec(self)?, !self.broken);
        crate::later::write(&self.path, move || crate::base::put_with_spare(&to, &b, whole && crate::base::is_whole(&to)))?;
        self.broken = false;
        self.dirty = false;
        Ok(())
    }
    pub fn answer(&mut self, key: u64, g: Grade, now: i64, until: Option<i64>) {
        let t = self.cards.entry(key).or_default();
        *t = t.after(g, now, until);
        let d = self.days.entry(now.div_euclid(DAY)).or_default();
        d.0 += 1;
        d.1 += (g != Grade::Again) as u32;
        self.changed();
    }
    pub fn changed(&mut self) {
        self.turn += 1;
        self.dirty = true;
    }
    /// How many days in a row you've practised, today or up to yesterday.
    pub fn streak(&self, now: i64) -> usize {
        let today = now.div_euclid(DAY);
        let from = if self.days.contains_key(&today) { today } else { today - 1 };
        (0..).take_while(|n| self.days.contains_key(&(from - n))).count()
    }
}

/// How a deck stands, and what to do today to be ready in time.
#[derive(Clone, Debug, Default)]
pub struct Plan {
    /// 0 to 1: how much of it you'd still know right now.
    pub known: f32,
    pub seen: usize,
    pub all: usize,
    /// Cards that come back today, new ones for today, and those that keep going wrong.
    pub due: usize,
    pub fresh: usize,
    pub weak: usize,
    /// New cards a day.
    pub daily: usize,
    pub exam: Option<(String, i64)>,
    /// What you'd know at the end of each day from today, if you go on, and if you stop.
    pub on: Vec<f32>,
    pub off: Vec<f32>,
    /// When you'll have seen every card.
    pub ready: i64,
    /// For each chapter: known, seen and all.
    pub chapters: Vec<(f32, usize, usize)>,
}
impl Plan {
    pub fn today(&self) -> usize {
        self.due + self.fresh
    }
}
#[derive(Default)]
pub struct Practise {
    pub learned: Learned,
    /// The cards of each note, and the time of the note they were read from.
    read: HashMap<String, (i64, Option<Rc<Deck>>)>,
    plans: HashMap<String, ((u64, i64, usize), Rc<Plan>)>,
    pub decks: Vec<Rc<Deck>>,
    looked: Option<u64>,
}

impl Practise {
    pub fn load(folder: &Path) -> Practise {
        Practise { learned: Learned::load(folder), ..Default::default() }
    }
}

/// A file from the way it's written in a note.
fn file_of(v: &crate::vault::Vault, from: &str, name: &str) -> Option<PathBuf> {
    if let Some(p) = name.strip_prefix("file:///") {
        return Some(PathBuf::from(unescape(p).replace('/', "\\")));
    }
    if name.as_bytes().get(1) == Some(&b':') {
        return Some(PathBuf::from(name.replace('/', "\\")));
    }
    (!name.contains("://")).then(|| v.linked(&unescape(name), from).map(|p| v.full(&p))).flatten()
}
/// "%20" as a space, and the like.
fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match (b[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(c) => {
                o.push(c);
                i += 3;
            }
            None => {
                o.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(o).unwrap_or_else(|_| s.into())
}
/// "Art History cards" is the deck "Art History".
fn deck_name(path: &str) -> String {
    let n = stem(path);
    n.strip_suffix(" cards").or(n.strip_suffix(" Cards")).unwrap_or(n).to_string()
}

impl App {
    /// All decks: notes with cards in them, and your world. Only what changed is read again.
    pub fn decks(&mut self) -> Vec<Rc<Deck>> {
        if self.practise.looked == Some(self.edits) {
            return self.practise.decks.clone();
        }
        self.practise.looked = Some(self.edits);
        let mut list = vec![];
        let mut read = std::mem::take(&mut self.practise.read);
        read.retain(|p, _| self.v.notes.contains_key(p));
        for (p, n) in &self.v.notes {
            let own = self.practise.learned.own.contains(p);
            let school = p.starts_with("School/");
            if self.practise.learned.hidden.contains(p) || p.starts_with("Templates/") || !(own || school || n.text.contains(" ::")) {
                continue;
            }
            let have = read.get(p).filter(|r| r.0 == n.time).map(|r| r.1.clone());
            let deck = have.unwrap_or_else(|| {
                let (chapters, cards) = cards::read(&n.text, &|x| file_of(&self.v, p, x));
                let d = (!cards.is_empty()).then(|| Rc::new(Deck { id: p.clone(), name: deck_name(p), chapters, cards }));
                read.insert(p.clone(), (n.time, d.clone()));
                d
            });
            if let Some(d) = deck
                && (own || d.cards.len() >= 4 || d.cards.iter().filter(|c| c.kind != Kind::Term).count() >= 3)
            {
                list.push(d);
            }
        }
        self.practise.read = read;
        if !self.practise.learned.hidden.iter().any(|h| h == WORLD) {
            list.extend(self.world_deck());
        }
        // The one with the first exam comes first, then the ones with the most cards.
        let exam: HashMap<String, i64> = list.iter().filter_map(|d| Some((d.id.clone(), self.exam_of(d)?.due.at))).collect();
        list.sort_by_key(|d| (exam.get(&d.id).copied().unwrap_or(i64::MAX), d.id == WORLD, usize::MAX - d.cards.len()));
        self.practise.decks = list.clone();
        list
    }
    /// Who is who in your own world.
    fn world_deck(&self) -> Option<Rc<Deck>> {
        let mut d = Deck { id: WORLD.into(), name: "Your world".into(), chapters: vec![String::new()], cards: vec![] };
        for p in self.v.notes_in("World") {
            let (Some(k), sum) = (self.v.kind_of(&p), self.v.summary_of(&p)) else { continue };
            if sum.len() < 12 {
                continue;
            }
            let chapter = match d.chapters.iter().position(|c| c == k.many) {
                Some(n) => n,
                None => {
                    d.chapters.push(k.many.into());
                    d.chapters.len() - 1
                }
            };
            let name = stem(&p).to_string();
            let picture = self.v.cover_of(&p).map(|c| self.v.full(&c));
            d.cards.push(Card {
                key: key_of(&format!("world\n{name}")),
                kind: Kind::Term,
                front: name,
                picture,
                back: plain(&sum),
                more: String::new(),
                points: vec![],
                chapter,
                line: 0,
            });
        }
        (d.cards.len() >= 6).then(|| Rc::new(d))
    }
    /// The exam this deck is for.
    pub fn exam_of(&self, d: &Deck) -> Option<&Exam> {
        let n = fold(&d.name);
        self.facts.exams.iter().find(|e| {
            let t = fold(&e.title);
            e.path == d.id || !t.is_empty() && (n.contains(&t) || t.contains(&n))
        })
    }
    /// The last day it's of use to see a card again: spread over the days before the exam.
    fn until(&self, d: &Deck, key: u64) -> Option<i64> {
        let day = self.exam_of(d)?.due.at.div_euclid(DAY);
        Some((day - 1 - (key % 5) as i64) * DAY + DAY / 2)
    }
    pub fn plan_of(&mut self, d: &Rc<Deck>) -> Rc<Plan> {
        let tag = (self.practise.learned.turn, self.now.div_euclid(3600), d.cards.len());
        if let Some((t, p)) = self.practise.plans.get(&d.id)
            && *t == tag
        {
            return p.clone();
        }
        let p = Rc::new(self.make_plan(d));
        self.practise.plans.insert(d.id.clone(), (tag, p.clone()));
        p
    }
    fn make_plan(&self, d: &Deck) -> Plan {
        let (now, today) = (self.now, self.now.div_euclid(DAY));
        let mem = &self.practise.learned.cards;
        let mut p = Plan { all: d.cards.len(), chapters: vec![(0.0, 0, 0); d.chapters.len()], ..Default::default() };
        let mut begun = 0;
        let mut traces: Vec<(Trace, Option<i64>)> = vec![];
        for c in &d.cards {
            let t = mem.get(&c.key).copied().unwrap_or_default();
            let k = t.knows(now);
            p.known += k;
            let ch = &mut p.chapters[c.chapter];
            ch.0 += k;
            ch.2 += 1;
            if t.seen > 0 {
                p.seen += 1;
                ch.1 += 1;
                p.due += (t.due.div_euclid(DAY) <= today) as usize;
                p.weak += t.weak() as usize;
                begun += (t.first.div_euclid(DAY) == today) as usize;
            }
            traces.push((t, self.until(d, c.key)));
        }
        for c in &mut p.chapters {
            c.0 /= c.2.max(1) as f32;
        }
        p.known /= p.all.max(1) as f32;
        let left = p.all - p.seen;
        let exam = self.exam_of(d).map(|e| (e.title.clone(), e.due.at));
        let days = exam.as_ref().map(|e| e.1.div_euclid(DAY) - today);
        // All new cards are seen a few days before the exam, so there's time to see them again.
        p.daily = match days {
            Some(n) => ((left + begun) as f32 / (n - 4).max(1) as f32).ceil().within(5.0, 80.0) as usize,
            None => 12,
        };
        if let Some(n) = self.practise.learned.pace.get(&d.id) {
            p.daily = *n as usize;
        }
        p.fresh = p.daily.saturating_sub(begun).min(left);
        p.ready = today + if left == 0 { 0 } else { ((left - p.fresh) as f32 / p.daily as f32).ceil() as i64 };
        p.exam = exam;
        // How it goes from here: with your cards every day, and without.
        let span = days.unwrap_or(30).within(7, 60);
        for n in 0..=span {
            let at = (today + n) * DAY + DAY * 5 / 6;
            p.off.push(
                traces.iter().zip(&d.cards).map(|(_, c)| mem.get(&c.key).map_or(0.0, |t| t.knows(at.max(now)))).sum::<f32>()
                    / p.all.max(1) as f32,
            );
            let mut new = if n == 0 { p.fresh } else { p.daily };
            for (i, (t, until)) in traces.iter_mut().enumerate() {
                if t.seen == 0 {
                    if new == 0 {
                        continue;
                    }
                    new -= 1;
                } else if t.due.div_euclid(DAY) > today + n {
                    continue;
                }
                // Now and then one goes wrong, and right the second time.
                if (i as i64 * 7 + n * 3) % 9 == 0 {
                    *t = t.after(Grade::Again, at, *until);
                }
                *t = t.after(Grade::Good, at, *until);
            }
            p.on.push(traces.iter().map(|(t, _)| t.knows(at)).sum::<f32>() / p.all.max(1) as f32);
        }
        p
    }
    /// The cards for today, in the order they're asked: what comes back first, then what's new.
    fn for_today(&mut self, d: &Rc<Deck>, chapter: Option<usize>) -> Vec<usize> {
        let plan = self.plan_of(d);
        let today = self.now.div_euclid(DAY);
        let mem = &self.practise.learned.cards;
        let of = |i: &usize| chapter.is_none_or(|c| d.cards[*i].chapter == c);
        let t = |i: usize| mem.get(&d.cards[i].key).copied().unwrap_or_default();
        let mut due: Vec<usize> = (0..d.cards.len()).filter(of).filter(|i| t(*i).seen > 0 && t(*i).due.div_euclid(DAY) <= today).collect();
        due.sort_by(|a, b| t(*a).knows(self.now).total_cmp(&t(*b).knows(self.now)));
        let new: Vec<usize> = (0..d.cards.len()).filter(of).filter(|i| t(*i).seen == 0).collect();
        // New cards come from all over the deck, not all from its beginning.
        let want = if chapter.is_some() { new.len().min(20) } else { plan.fresh.min(new.len()) };
        let mut rand = crate::paint::Rand::new((today as u32).wrapping_mul(31) ^ d.cards.len() as u32);
        let mut picks: Vec<(usize, f64)> = new.into_iter().map(|i| (i, d.cards[i].chapter as f64 * 0.35 + rand.next() * 3.0)).collect();
        picks.sort_by(|a, b| a.1.total_cmp(&b.1));
        let new: Vec<usize> = picks.into_iter().take(want).map(|x| x.0).collect();
        // Every third one is new.
        let mut out = vec![];
        let (mut a, mut b) = (due.into_iter(), new.into_iter());
        loop {
            let n = out.len();
            out.extend(a.by_ref().take(2));
            out.extend(b.next());
            if out.len() == n {
                return out;
            }
        }
    }
    /// How many cards wait today, in all decks that have an exam or that you've begun with.
    pub fn cards_today(&mut self) -> (usize, Option<Rc<Deck>>) {
        let mut all = 0;
        let mut first = None;
        for d in self.decks() {
            let p = self.plan_of(&d);
            if p.exam.is_none() && p.seen == 0 {
                continue;
            }
            if p.today() > 0 && first.is_none() {
                first = Some(d.clone());
            }
            all += p.today();
        }
        (all, first)
    }
    /// The first question of today, in words.
    pub fn next_card(&mut self, d: &Rc<Deck>) -> Option<String> {
        let l = self.for_today(d, None);
        let c = l.iter().map(|i| &d.cards[*i]).find(|c| c.front.len() > 3 && c.picture.is_none()).or(l.first().map(|i| &d.cards[*i]))?;
        Some(if c.kind == Kind::Truth { format!("True or false? {}", c.front) } else { c.front.clone() })
    }
    /// A picture for a deck: one of its own, or a painting.
    pub fn deck_art(&self, d: &Deck) -> Src {
        let pics: Vec<&PathBuf> = d.cards.iter().filter_map(|c| c.picture.as_ref()).collect();
        let seed = crate::paint::seed_of(&d.name) as usize;
        match pics.len() {
            0 => Src::Paint(["facets", "contours", "lights", "ribbons", "halo"][seed % 5], d.name.clone(), Some(seed / 5 % 12)),
            n => self.pics.file(pics[seed % n]),
        }
    }
    pub fn deck_called(&mut self, id: &str) -> Option<Rc<Deck>> {
        self.decks().into_iter().find(|d| d.id == id)
    }
    /// Adds a card to a note, under a heading of its own.
    pub fn add_card(&mut self, path: &str) {
        let p = path.to_string();
        self.open(
            crate::boxes::Form::new("card", "A new card", "Add it")
                .icon("square-stack")
                .kicker(&format!("It's written in {}.", stem(path)))
                .field("The question, or a word", 2)
                .field("The answer", 3)
                .save(move |a, f| {
                    let one = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
                    let (q, w) = (one(f.text(0)), one(f.text(1)));
                    if q.is_empty() || w.is_empty() {
                        return Err("A card needs both.".into());
                    }
                    let line = format!("- {q} :: {w}");
                    let name = stem(&p).to_string();
                    a.change(&p, &format!("The card is out of {name} again."), |t| {
                        let line = line.as_str();
                        let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
                        Some(match t.lines().position(|l| l.trim() == "## Cards") {
                            Some(at) => {
                                let mut l: Vec<&str> = t.lines().collect();
                                let mut end = at + 1;
                                while end < l.len() && !l[end].starts_with('#') {
                                    end += 1;
                                }
                                while end > at + 1 && l[end - 1].trim().is_empty() {
                                    end -= 1;
                                }
                                l.insert(end, line);
                                l.join(nl) + nl
                            }
                            None => format!("{}{nl}{nl}## Cards{nl}{line}{nl}", t.trim_end()),
                        })
                    });
                    if !a.practise.learned.own.contains(&p) {
                        a.practise.learned.own.push(p.clone());
                        a.practise.learned.changed();
                    }
                    a.practise.looked = None;
                    a.sound(crate::sounds::Sound::Saved);
                    Ok(())
                }),
        );
    }
    /// For the tests.
    pub fn practise_said(&mut self) -> String {
        let l: Vec<String> = self
            .decks()
            .iter()
            .map(|d| {
                let p = self.plan_of(d);
                format!("{}: {} cards, {} due, {} new, {}% known", d.name, p.all, p.due, p.fresh, (p.known * 100.0).round())
            })
            .collect();
        format!("{}; answers {:?}", l.join("; "), self.practise.learned.days.values().last())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days_in_a_row() {
        let mut l = Learned::default();
        let now = 20_000 * DAY + 100;
        assert_eq!(l.streak(now), 0);
        for d in [19_996, 19_998, 19_999] {
            l.days.insert(d, (1, 1));
        }
        assert_eq!(l.streak(now), 2);
        l.answer(7, Grade::Again, now, None);
        assert_eq!((l.streak(now), l.days[&20_000]), (3, (1, 0)));
        let back: Learned = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!((back.cards, back.days), (l.cards, l.days));
    }
    #[test]
    fn names_of_files() {
        assert_eq!(unescape("a%20b%C3%A9%2"), "a bé%2");
        assert_eq!(deck_name("Files/x/Art History cards.md"), "Art History");
    }
}
