//! Three ways to study from your own notes: explain a topic from memory and see what you left out, outline an exam answer
//! against the clock, and look at the cards you keep confusing side by side.
use crate::{app::*, base::*, boxes::Form, gfx::*, pages::*, sounds::Sound, ui::*, vault::stem};
use std::collections::BTreeSet;

/// How long an answer sprint lasts.
const SPRINT: f64 = 300.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    pub path: String,
    pub title: String,
    pub from: String,
    pub text: String,
}

/// The sections of a note that say enough to be a topic; a note without any is one itself.
pub fn topics(path: &str, text: &str) -> Vec<Topic> {
    let from = stem(path).to_string();
    let body = match text.strip_prefix("---") {
        Some(rest) => rest.split_once("\n---").map_or(text, |x| x.1),
        None => text,
    };
    let mut all: Vec<(String, String)> = vec![];
    let mut now: (String, String) = Default::default();
    for line in body.lines() {
        match line.strip_prefix("## ").or_else(|| line.strip_prefix("### ")) {
            Some(h) => {
                all.push(std::mem::replace(&mut now, (plain(h.trim()), String::new())));
            }
            None => {
                if !line.starts_with("# ") {
                    now.1.push_str(line);
                    now.1.push('\n');
                }
            }
        }
    }
    all.push(now);
    let words = |t: &str| t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
    let skip = ["next steps", "to-dos", "to do", "to-do", "links", "practice answers", "files", "log"];
    let mut out: Vec<Topic> = all
        .iter()
        .filter(|s| !s.0.is_empty() && !skip.contains(&s.0.to_lowercase().as_str()) && words(&s.1) >= 25)
        .map(|s| Topic { path: path.into(), title: s.0.clone(), from: from.clone(), text: s.1.trim().into() })
        .collect();
    if out.is_empty() && words(body) >= 25 {
        out.push(Topic { path: path.into(), title: from.clone(), from: String::new(), text: body.trim().into() });
    }
    out
}

/// A note's text as it reads, without the marks: a link says what it shows.
pub fn readable(text: &str) -> String {
    text.lines().map(|l| plain(l).replace("$\\Phi$", "Φ")).collect::<Vec<_>>().join("\n")
}

/// The words a good explanation would probably use: what's linked, bold or marked, years and names.
pub fn key_terms(text: &str, title: &str) -> Vec<String> {
    let mut found: Vec<String> = vec![];
    let mut seen = BTreeSet::new();
    let skip =
        ["The", "A", "An", "This", "These", "It", "In", "On", "At", "For", "And", "But", "Or", "As", "Its", "Their", "They", "He", "She"];
    let title = fold(title);
    let mut add = |t: &str, found: &mut Vec<String>| {
        let t = plain(t.trim().trim_matches(|c: char| !c.is_alphanumeric()));
        let t = t.strip_suffix("'s").or_else(|| t.strip_suffix("’s")).map(str::to_string).unwrap_or(t);
        let f = fold(&t);
        if t.chars().count() >= 3 && t.chars().count() <= 40 && !title.contains(&f) && seen.insert(f) {
            found.push(t);
        }
    };
    // Said on purpose in the note: bold, marked, linked.
    for (open, close) in [("**", "**"), ("==", "=="), ("[[", "]]")] {
        let mut rest = text;
        while let Some(i) = rest.find(open) {
            let after = &rest[i + open.len()..];
            let Some(j) = after.find(close) else { break };
            let inside = &after[..j];
            if !inside.contains('\n') && !text_is_file(inside) {
                add(inside.rsplit('|').next().unwrap_or(inside), &mut found);
            }
            rest = &after[j + close.len()..];
        }
    }
    let text = &readable(text);
    for y in re(r"\b(1[4-9]\d\d|20\d\d)\b").find_iter(text) {
        add(y.as_str(), &mut found);
    }
    // Names of two words or more, and capitalised words that aren't just the start of a sentence.
    for m in
        re(r"\b[A-ZÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ'’-]+(?:[ ](?:(?:and|of|de|van|der|von)[ ])?[A-ZÀ-ÖØ-Þ][A-Za-zÀ-ÖØ-öø-ÿ'’-]+)+").find_iter(text)
    {
        let mut name = m.as_str();
        while let Some((first, rest)) = name.split_once(' ') {
            if !skip.contains(&first) {
                break;
            }
            name = rest;
        }
        add(name, &mut found);
    }
    for m in re(r"[a-z,;] ([A-ZÀ-ÖØ-Þ][a-zß-öø-ÿ]{3,})").captures_iter(text) {
        if !skip.contains(&&m[1]) && !found.iter().any(|f: &String| f.contains(&m[1])) {
            add(&m[1], &mut found);
        }
    }
    // "Purges" says nothing more when "Long Purges" is there too.
    let folded: Vec<String> = found.iter().map(|t| format!(" {} ", fold(t))).collect();
    let mut i = 0;
    found.retain(|_| {
        let mine = &folded[i];
        let part = folded.iter().enumerate().any(|(j, o)| j != i && o.len() > mine.len() && o.contains(mine.as_str()));
        i += 1;
        !part
    });
    found.truncate(24);
    found
}
fn text_is_file(s: &str) -> bool {
    let s = s.split('|').next().unwrap_or(s).to_lowercase();
    [".png", ".jpg", ".jpeg", ".webp", ".gif", ".pdf", ".mp4", ".canvas"].iter().any(|e| s.ends_with(e))
}
/// Which of the terms turn up in what you wrote, and which don't. A name counts by its last word, too.
pub fn compare(terms: &[String], written: &str) -> (Vec<String>, Vec<String>) {
    let w = format!(" {} ", fold(written).split(|c: char| !c.is_alphanumeric()).collect::<Vec<_>>().join(" "));
    let has = |t: &str| w.contains(&format!(" {t} "));
    terms.iter().cloned().partition(|t| {
        let t = fold(t);
        let t = t.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        has(&t) || t.rsplit(' ').next().is_some_and(|last| last.len() > 3 && t.contains(' ') && has(last))
    })
}

/// How alike two cards look: the share of words they have in common.
pub fn alike(a: &str, b: &str) -> f32 {
    let words = |s: &str| fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 3).map(String::from).collect::<BTreeSet<_>>();
    let (a, b) = (words(a), words(b));
    let all = a.union(&b).count();
    if all == 0 { 0.0 } else { a.intersection(&b).count() as f32 / all as f32 }
}

/// Two cards to look at together.
#[derive(Clone)]
pub struct Pair {
    pub deck: String,
    pub a: (String, String),
    pub b: (String, String),
    pub missed: u16,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Explain,
    Sprint,
    Mixed,
}

struct Result_ {
    topic: Topic,
    said: Vec<String>,
    missed: Vec<String>,
    words: usize,
}

pub struct StudyPage {
    tab: Tab,
    topics: Vec<Topic>,
    pairs: Vec<Pair>,
    result: Option<Result_>,
    /// When the sprint that's running ends.
    until: Option<f64>,
    body: Body,
    edits: u64,
}

const TAB: u32 = 10;
const AGAIN: u32 = 1;
const OTHER: u32 = 2;
const NOTE: u32 = 3;
const DUEL: u32 = 4;
const TOPIC: u32 = 100;

impl App {
    fn study_topics(&mut self) -> Vec<Topic> {
        let rank = |p: &str| {
            if p.starts_with("School/") {
                0
            } else if p.starts_with("Projects/") {
                2
            } else if p.starts_with("World/") {
                1
            } else {
                3
            }
        };
        let mut paths: Vec<&String> = self
            .v
            .notes
            .keys()
            .filter(|p| rank(p) < 3 && !p.ends_with("School.md") && !p.ends_with("Projects.md") && !p.ends_with("World.md"))
            .collect();
        paths.sort_by_key(|p| (rank(p), p.to_lowercase()));
        paths.iter().flat_map(|p| topics(p, &self.v.notes[*p].text)).take(150).collect()
    }
    /// The cards you've got wrong, each beside the one it looks most like.
    fn mixed_cards(&mut self) -> Vec<Pair> {
        let decks = self.decks();
        let mut pairs = vec![];
        let mut used = BTreeSet::new();
        for d in &decks {
            for c in &d.cards {
                let missed = self.practise.learned.cards.get(&c.key).map_or(0, |t| t.missed);
                if missed == 0 || used.contains(&c.key) {
                    continue;
                }
                let both = |x: &crate::practise::cards::Card| format!("{} {}", x.front, x.back);
                let near = d
                    .cards
                    .iter()
                    .filter(|o| o.key != c.key && o.front != c.front && o.back != c.back)
                    .map(|o| (alike(&both(c), &both(o)) + if o.chapter == c.chapter { 0.1 } else { 0.0 }, o))
                    .max_by(|a, b| a.0.total_cmp(&b.0));
                let Some((score, other)) = near.filter(|n| n.0 > 0.05) else { continue };
                let _ = score;
                used.insert(other.key);
                pairs.push(Pair {
                    deck: d.name.clone(),
                    a: (c.front.clone(), c.back.clone()),
                    b: (other.front.clone(), other.back.clone()),
                    missed,
                });
            }
        }
        pairs.sort_by(|a, b| b.missed.cmp(&a.missed));
        pairs.truncate(12);
        pairs
    }
    pub fn open_study(&mut self, tab: usize) {
        self.s.add(["explained", "sprint", "mixups"][tab.min(2)]);
        let topics = self.study_topics();
        let pairs = self.mixed_cards();
        let tab = [Tab::Explain, Tab::Sprint, Tab::Mixed][tab.min(2)];
        self.page(StudyPage { tab, topics, pairs, result: None, until: None, body: Default::default(), edits: self.edits });
    }
    fn explain(&mut self, t: Topic) {
        let title = format!("Explain: {}", t.title);
        self.sound(Sound::Page);
        self.open(
            Form::new("explain", &title, "Compare with my note")
                .icon("message-circle-more")
                .field("From memory, as if to someone who missed the lecture", 10)
                .says(|_, f| amount(f.text(0).split_whitespace().count(), "word"))
                .save(move |a, f| {
                    let written = f.text(0).to_string();
                    if written.split_whitespace().count() < 5 {
                        return Err("Write a few sentences first.".into());
                    }
                    let (said, missed) = compare(&key_terms(&t.text, &t.title), &written);
                    let r = Result_ { topic: t.clone(), said, missed, words: written.split_whitespace().count() };
                    a.drafts.remove("explain");
                    a.sound(Sound::Tick);
                    a.with_view::<StudyPage, _>(|p, _| {
                        p.result = Some(r);
                        p.body = Default::default();
                    });
                    Ok(())
                }),
        );
    }
    fn sprint(&mut self, t: Topic, question: String) {
        let until = self.t + SPRINT;
        self.sound(Sound::Start);
        self.with_view::<StudyPage, _>(|p, _| p.until = Some(until));
        self.open(
            Form::new("sprint", &question, "Keep this outline")
                .icon("timer")
                .field("Your answer in one sentence", 2)
                .field("First point, and an example", 2)
                .field("Second point, and an example", 2)
                .field("Third point, and an example", 2)
                .field("How you'd end", 2)
                .says(move |a, _| {
                    let left = (until - a.t).max(0.0).ceil() as u64;
                    if left == 0 { "Time is up. Keep what you have.".into() } else { format!("{}:{:02} left", left / 60, left % 60) }
                })
                .save(move |a, f| {
                    let l: Vec<String> = (0..5).map(|i| f.text(i).trim().replace('\n', " ")).collect();
                    if l.iter().all(String::is_empty) {
                        return Err("Write at least one line first.".into());
                    }
                    let (y, m, d) = civil(a.now);
                    let mut block = format!("### {question} ({d} {} {y})\n", MONTHS[(m as usize).saturating_sub(1).min(11)]);
                    for (i, line) in l.iter().enumerate().filter(|x| !x.1.is_empty()) {
                        let lead = ["Answer: ", "1. ", "2. ", "3. ", "To end: "][i];
                        block.push_str(&format!("- {lead}{line}\n"));
                    }
                    let kept = a.change(&t.path, "The outline is out of your note again.", |text| {
                        Some(crate::worldly::add_line(
                            text,
                            "Practice answers",
                            &block.trim_end().replace('\n', if text.contains("\r\n") { "\r\n" } else { "\n" }),
                        ))
                    });
                    if !kept {
                        return Err("The note couldn't be changed.".into());
                    }
                    let (said, missed) = compare(&key_terms(&t.text, &t.title), &l.join(" "));
                    let r = Result_ { topic: t.clone(), said, missed, words: l.join(" ").split_whitespace().count() };
                    a.drafts.remove("sprint");
                    a.sound(Sound::Saved);
                    a.with_view::<StudyPage, _>(|p, _| {
                        p.until = None;
                        p.result = Some(r);
                        p.body = Default::default();
                    });
                    Ok(())
                }),
        );
    }
}

/// The question an exam might ask about a topic.
pub fn question_for(t: &Topic, i: usize) -> String {
    let about = &if t.from.is_empty() || t.from == t.title { t.title.clone() } else { format!("{}: {}", t.from, t.title.to_lowercase()) };
    match i % 3 {
        0 => format!("Explain {about}, with examples."),
        1 => format!("What mattered most about {about}, and why?"),
        _ => format!("How did {about} change what came after it?"),
    }
}

impl StudyPage {
    fn card(a: &mut App, body: &mut Body, key: u64, row: u32, b: R, top: f32, act: Act) -> f32 {
        a.ui.row = row;
        a.ui.put(&a.g, key, b, act);
        body.at(key, b.y - top, b.bottom() - top);
        let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
        a.g.glass(b, 14.0 * a.u, mix(GLASS, GLASS_HOT, hot), 0.12 + 0.2 * hot);
        a.ring(key, b, 14.0 * a.u);
        hot
    }
    /// Terms as small labels, as many to a line as fit.
    fn labels(a: &mut App, l: &[String], x: f32, y: f32, wide: f32, fill: Colour) -> f32 {
        let (u, size) = (a.u, a.m(12.5, 16.0));
        let high = size * 2.1;
        let (mut at, mut ly) = (x, y);
        for t in l {
            let w = a.g.wide(t, font(size)) + size * 1.6;
            if at + w > x + wide && at > x {
                (at, ly) = (x, ly + high + 8.0 * u);
            }
            let b = r(at, ly, w, high);
            a.g.block(b, high / 2.0, fill);
            a.g.text(t, b.x + size * 0.8, b.y + high / 2.0 - size * 0.68, font(size), w, white(1.0));
            at += w + 8.0 * u;
        }
        if l.is_empty() { 0.0 } else { ly + high - y }
    }
    fn result(&mut self, a: &mut App, top: f32, y: f32) -> f32 {
        let (u, w, edge) = (a.u, a.g.w, a.edge());
        let wide = (w - edge * 2.0).min(a.m(900.0, 1400.0));
        let Some(r_) = &self.result else { return 0.0 };
        let (said, missed, words, topic) = (r_.said.clone(), r_.missed.clone(), r_.words, r_.topic.clone());
        let head = font(a.m(14.0, 19.0)).weight(700);
        let mut ly = top + 6.0 * u;
        let all = said.len() + missed.len();
        let name = if topic.from.is_empty() || topic.from == topic.title {
            topic.title.clone()
        } else {
            format!("{}: {}", topic.from, topic.title.to_lowercase())
        };
        let title = if all == 0 { format!("{name}: {words} words written") } else { format!("{name}: {} of {all} key words", said.len()) };
        a.g.text(&title, edge, ly, font(a.m(19.0, 28.0)).bold(), wide, white(1.0));
        ly += a.m(36.0, 52.0);
        for (name, list, fill) in [("Left out", &missed, [0.62, 0.3, 0.12, 0.75]), ("You had", &said, [0.14, 0.45, 0.3, 0.75])] {
            if !list.is_empty() {
                a.g.text(name, edge, ly, head, wide, accent(1.0));
                ly += a.m(24.0, 32.0);
                ly += Self::labels(a, list, edge, ly, wide, fill) + 18.0 * u;
            }
        }
        a.g.text("Your note says", edge, ly, head, wide, accent(1.0));
        ly += a.m(24.0, 32.0);
        let text = a.g.words(&readable(&topic.text), font(a.m(13.0, 17.0)).height(1.45).lines(60), wide - 40.0 * u);
        let b = r(edge, ly, wide, text.h + 36.0 * u);
        let from = y - self.body.scroll.at;
        Self::card(a, &mut self.body, id("study note text"), 6, b, from, Act::Tell(NOTE));
        a.g.say(&text, b.x + 20.0 * u, b.y + 18.0 * u, white(0.9));
        b.bottom() + 10.0 * u - top
    }
}

impl View for StudyPage {
    fn name(&self) -> &'static str {
        "study"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match (&self.result, self.tab) {
            (Some(r), _) => format!("{}: had {} | left out {}", r.topic.title, r.said.join(", "), r.missed.join(", ")),
            (None, Tab::Mixed) => format!(
                "{} pairs: {}",
                self.pairs.len(),
                self.pairs.iter().map(|p| format!("{} / {}", p.a.0, p.b.0)).collect::<Vec<_>>().join(" | ")
            ),
            (None, _) => format!(
                "{} topics: {}",
                self.topics.len(),
                self.topics.iter().take(8).map(|t| t.title.as_str()).collect::<Vec<_>>().join(", ")
            ),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.key == Key::Esc && self.result.take().is_some() {
            self.body = Default::default();
            a.sound(Sound::Back);
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if self.edits != a.edits {
            self.edits = a.edits;
            self.topics = a.study_topics();
        }
        // Closed without keeping it: the sprint is over.
        if a.views.last().is_some_and(|l| l.view.is_none()) {
            self.until = None;
        }
        if let Some(until) = self.until {
            // The clock on the pop-up above moves each second.
            if a.t < until {
                a.ui.wake_at(a.t + (until - a.t).fract().max(0.05));
            } else {
                self.until = None;
                a.sound(Sound::Problem);
            }
        }
        let buttons = if self.result.is_some() {
            vec![(Some("rotate-ccw"), "Again".to_string(), Act::Tell(AGAIN)), (Some("list"), "Another topic".to_string(), Act::Tell(OTHER))]
        } else {
            vec![]
        };
        let mut y = a.page_head("Study", "", buttons);
        a.ui.fallback = id(("study tab", self.tab as usize));
        let tabs: Vec<Choice> = [
            (Tab::Explain, "message-circle-more", "Explain it back"),
            (Tab::Sprint, "timer", "Answer sprint"),
            (Tab::Mixed, "repeat", "Mix-ups"),
        ]
        .iter()
        .enumerate()
        .map(|(i, t)| (Some(t.1), t.2.to_string(), self.tab == t.0, Act::Tell(TAB + i as u32)))
        .collect();
        a.ui.row = 3;
        y += a.choices("study tab", edge, y, w - edge * 2.0, &tabs) + 20.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let wide = (w - edge * 2.0).min(a.m(900.0, 1400.0));
        let quiet = font(a.m(14.0, 18.0)).lines(4);
        let all = if self.result.is_some() {
            self.result(a, top, y)
        } else if self.tab == Tab::Mixed {
            let mut ly = top;
            if self.pairs.is_empty() {
                a.g.text(
                    "Nothing mixed up yet. Cards you get wrong in Practise show up here, each beside the one it looks like.",
                    edge,
                    ly + 6.0 * u,
                    quiet,
                    wide,
                    QUIET,
                );
                ly += 60.0 * u;
            }
            let gap = 14.0 * u;
            let col = (wide - gap) / 2.0;
            let pad = a.m(14.0, 20.0);
            let (front, back) = (font(a.m(14.0, 19.0)).weight(600).lines(4), font(a.m(12.5, 16.0)).height(1.4).lines(8));
            for (n, p) in self.pairs.clone().iter().enumerate() {
                a.g.text(
                    &format!("{}  ·  missed {}", p.deck, amount_times(p.missed)),
                    edge,
                    ly + 4.0 * u,
                    font(a.m(11.5, 14.0)).weight(700),
                    wide,
                    accent(1.0),
                );
                ly += a.m(24.0, 30.0);
                let said = [&p.a, &p.b].map(|c| (a.g.words(&c.0, front, col - pad * 2.0), a.g.words(&c.1, back, col - pad * 2.0)));
                let high = said.iter().map(|s| s.0.h + s.1.h).fold(0.0, f32::max) + pad * 2.0 + 8.0 * u;
                for (i, s) in said.iter().enumerate() {
                    let b = r(edge + i as f32 * (col + gap), ly, col, high);
                    Self::card(a, &mut self.body, id(("mixed", n, i)), 10 + n as u32, b, top, Act::None);
                    a.g.say(&s.0, b.x + pad, b.y + pad, white(1.0));
                    a.g.say(&s.1, b.x + pad, b.y + pad + s.0.h + 8.0 * u, white(0.85));
                }
                ly += high + 18.0 * u;
            }
            let key = id("study duel");
            a.ui.row = 40;
            let b = a.pill(key, (edge, ly + 4.0 * u), "Design movements you confuse", Some("layers"), 0.0, false, Act::Tell(DUEL));
            self.body.at(key, b.y - top, b.bottom() - top);
            b.bottom() - top
        } else {
            let about = if self.tab == Tab::Explain {
                "Pick a topic, explain it from memory, then see what you left out."
            } else {
                "Pick a question. Five minutes to outline an answer; it's kept under the topic's note."
            };
            a.g.text(about, edge, top + 2.0 * u, quiet, wide, QUIET);
            let mut ly = top + a.m(34.0, 46.0);
            if self.topics.is_empty() {
                a.g.text(
                    "No topics yet. A section of a School note with a few sentences in it becomes one.",
                    edge,
                    ly,
                    quiet,
                    wide,
                    white(0.9),
                );
                ly += 50.0 * u;
            }
            let gap = 12.0 * u;
            let cols = if wide > a.m(560.0, 880.0) { 2 } else { 1 };
            let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
            let high = a.m(62.0, 84.0);
            for (i, t) in self.topics.iter().enumerate() {
                let b = r(edge + (i % cols) as f32 * (cw + gap), ly + (i / cols) as f32 * (high + gap), cw, high);
                let key = id(("topic", i));
                self.body.at(key, b.y - top, b.bottom() - top);
                if b.bottom() < y - 40.0 * u || b.y > h {
                    a.ui.row = 10 + (i / cols) as u32;
                    a.ui.put(&a.g, key, b, Act::Tell(TOPIC + i as u32));
                    continue;
                }
                Self::card(a, &mut self.body, key, 10 + (i / cols) as u32, b, top, Act::Tell(TOPIC + i as u32));
                let name = if self.tab == Tab::Sprint { question_for(t, i) } else { t.title.clone() };
                a.g.text(&name, b.x + 16.0 * u, b.y + high * 0.17, font(a.m(14.0, 19.0)).weight(600), cw - 32.0 * u, white(1.0));
                let from = if t.from.is_empty() { stem(&t.path).to_string() } else { t.from.clone() };
                a.g.text(&from, b.x + 16.0 * u, b.y + high * 0.6, font(a.m(11.5, 14.5)), cw - 32.0 * u, QUIET);
            }
            ly + self.topics.len().div_ceil(cols) as f32 * (high + gap) - top
        };
        self.body.scroll.step(&mut a.ui, all + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            AGAIN => {
                let Some(r) = self.result.take() else { return };
                self.body = Default::default();
                let t = r.topic;
                if self.tab == Tab::Sprint {
                    let q = question_for(&t, self.topics.iter().position(|x| *x == t).unwrap_or(0));
                    a.sprint(t.clone(), q.clone());
                } else {
                    a.explain(t.clone());
                }
            }
            OTHER => {
                self.result = None;
                self.body = Default::default();
                a.sound(Sound::Back);
            }
            NOTE => {
                if let Some(path) = self.result.as_ref().map(|r| r.topic.path.clone()) {
                    a.open_note(&path, None);
                }
            }
            DUEL => a.open_duel(),
            n if (TAB..TAB + 3).contains(&n) => {
                self.tab = [Tab::Explain, Tab::Sprint, Tab::Mixed][(n - TAB) as usize];
                self.result = None;
                self.body = Default::default();
                a.sound(Sound::Section);
            }
            n if n >= TOPIC => {
                let i = (n - TOPIC) as usize;
                let Some(t) = self.topics.get(i).cloned() else { return };
                if self.tab == Tab::Sprint {
                    let q = question_for(&t, i);
                    a.sprint(t.clone(), q.clone());
                } else {
                    a.explain(t.clone());
                }
            }
            _ => {}
        }
    }
}

fn amount_times(n: u16) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOTE: &str = "---\ntype: class\n---\n# History\n\n## Bauhaus\n\nFounded in **1919** by Walter Gropius in Weimar, it joined art and craft. Marcel Breuer made the [[Wassily chair|Wassily]] there, and the school moved to Dessau.\n\n## Next steps\n\n- one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen twenty one two three four five\n\n## Short\n\nToo short.\n";
    #[test]
    fn sections_become_topics() {
        let t = topics("School/History.md", NOTE);
        assert_eq!(t.iter().map(|t| t.title.as_str()).collect::<Vec<_>>(), ["Bauhaus"]);
        assert_eq!(t[0].from, "History");
    }
    #[test]
    fn what_was_left_out_is_found() {
        let terms = key_terms(&topics("School/History.md", NOTE)[0].text, "Bauhaus");
        for want in ["1919", "Wassily", "Walter Gropius", "Marcel Breuer", "Weimar", "Dessau"] {
            assert!(terms.iter().any(|t| t == want), "{want} missing from {terms:?}");
        }
        let (had, missed) = compare(&terms, "Gropius started it in 1919, in Weimar.");
        assert!(had.contains(&"Walter Gropius".to_string()) && had.contains(&"1919".to_string()));
        assert!(missed.contains(&"Dessau".to_string()) && missed.contains(&"Marcel Breuer".to_string()));
    }
    #[test]
    fn alike_cards() {
        assert!(
            alike("Bauhaus school in Germany", "Ulm school in Germany") > alike("Bauhaus school in Germany", "Italian futurism and speed")
        );
        assert_eq!(alike("", ""), 0.0);
    }
}
