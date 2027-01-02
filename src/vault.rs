//! The notes: plain Markdown files in a folder, read once and again when they change. Obsidian can use the same folder at the same time.
use crate::{
    base::*,
    pattern,
    shelf::{self, Shelf},
};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
    time::UNIX_EPOCH,
};

pub const PICTURES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "avif", "bmp", "svg"];

/// Kinds of World notes. Each one has a template (Templates/Place.md) and a folder (World/Places).
pub struct Kind {
    pub id: &'static str,
    pub one: &'static str,
    pub many: &'static str,
    pub icon: &'static str,
    pub art: &'static str,
    pub about: &'static str,
    pub fields: &'static [&'static str],
}
pub const KINDS: [Kind; 8] = [
    Kind {
        id: "place",
        one: "Place",
        many: "Places",
        icon: "map-pin",
        art: "landscape",
        about: "A city, island, forest or room",
        fields: &["region"],
    },
    Kind {
        id: "character",
        one: "Character",
        many: "Characters",
        icon: "user-round",
        art: "lights",
        about: "Someone who wants something",
        fields: &["home", "faction"],
    },
    Kind {
        id: "faction",
        one: "Faction",
        many: "Factions",
        icon: "flag",
        art: "crest",
        about: "A group with a plan",
        fields: &["leader", "base"],
    },
    Kind {
        id: "creature",
        one: "Creature",
        many: "Creatures",
        icon: "paw-print",
        art: "forest",
        about: "An animal, monster or spirit",
        fields: &["habitat"],
    },
    Kind {
        id: "item",
        one: "Item",
        many: "Items",
        icon: "gem",
        art: "facets",
        about: "A relic, weapon, tool or treasure",
        fields: &["owner", "location"],
    },
    Kind {
        id: "event",
        one: "Event",
        many: "Events",
        icon: "hourglass",
        art: "trails",
        about: "A war, feast, disaster or discovery",
        fields: &["when", "where"],
    },
    Kind {
        id: "belief",
        one: "Belief",
        many: "Beliefs",
        icon: "sparkles",
        art: "halo",
        about: "A religion, legend or superstition",
        fields: &["followers"],
    },
    Kind {
        id: "culture",
        one: "Culture",
        many: "Cultures",
        icon: "landmark",
        art: "weave",
        about: "A people and how they live",
        fields: &["homeland", "language"],
    },
];
pub fn kind(id: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.id == id)
}

/// How a section looks: what its notes are called, icon, artwork, and palette for its main note.
pub fn style(section: &str) -> (String, &'static str, &'static str, Option<usize>) {
    match section {
        "World" => ("World".into(), "globe", "landscape", Some(1)),
        "Projects" => ("Project".into(), "hammer", "ribbons", None),
        "School" => ("Class".into(), "graduation-cap", "contours", None),
        "" => ("Note".into(), "file-text", "ribbons", None),
        s => (last(s).into(), "folder", "ribbons", None),
    }
}
/// The last part of a path: "Projects/Games" is shown as "Games".
pub fn last(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(path)
}
pub fn index_path(section: &str) -> String {
    format!("{section}/{}.md", last(section))
}
pub fn folder_of(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..i])
}
pub fn stem(path: &str) -> &str {
    let l = last(path);
    l.rfind('.').filter(|i| *i > 0).map_or(l, |i| &l[..i])
}
pub fn ext(path: &str) -> String {
    let l = last(path);
    l.rfind('.').filter(|i| *i > 0).map_or(String::new(), |i| l[i + 1..].to_lowercase())
}
pub fn is_picture(path: &str) -> bool {
    PICTURES.contains(&ext(path).as_str())
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub time: i64,
    pub size: u64,
    /// The exact moment it was last written, to notice two changes in one second.
    pub stamp: u64,
}
/// When a file was last written: on your clock, and exactly.
fn written(m: &fs::Metadata) -> (i64, u64) {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or((0, 0), |d| (d.as_secs() as i64 + crate::base::offset(), d.as_nanos() as u64))
}
#[derive(Debug, Clone)]
pub struct Head {
    pub level: usize,
    pub text: String,
    pub line: usize,
}
/// Not ticked yet; "/" is one you've started.
pub fn open_mark(mark: char) -> bool {
    mark == ' ' || mark == '/'
}
#[derive(Debug, Clone)]
pub struct Task {
    pub line: usize,
    pub mark: char,
    pub text: String,
}
/// One note, read and understood.
#[derive(Debug)]
pub struct Note {
    pub path: String,
    pub name: String,
    pub time: i64,
    pub text: String,
    pub props: Vec<(String, Vec<String>)>,
    pub body: usize,
    pub heads: Vec<Head>,
    pub tasks: Vec<Task>,
    pub links: Vec<String>,
    pub embeds: Vec<String>,
    pub listed: usize,
    /// Worked out when it's first needed.
    low: OnceLock<Low>,
    /// Its to-dos with their dates and the exams in its text, and the day that was worked out.
    dates: Mutex<Option<(i64, Arc<Dates>)>>,
}
/// A note in small letters without accents, to search in.
#[derive(Debug)]
struct Low {
    name: String,
    facts: String,
    text: String,
}
#[derive(Debug, Default)]
struct Dates {
    todos: Vec<Todo>,
    exams: Vec<(String, Due)>,
}

/// An open to-do in a note.
#[derive(Clone, Debug, PartialEq)]
pub struct Todo {
    pub path: String,
    pub line: usize,
    pub text: String,
    pub label: String,
    pub due: Option<Due>,
    pub done: bool,
}
impl Todo {
    pub fn id(&self) -> String {
        format!("todo:{}:{}:{}", self.path, self.line, self.text)
    }
    pub fn level(&self, now: i64) -> Level {
        self.due.map_or(Level::None, |d| countdown(d, now).1)
    }
}
#[derive(Clone, Debug)]
pub struct Exam {
    pub title: String,
    pub due: Due,
    pub path: String,
}
#[derive(Clone, Debug)]
pub struct Fact {
    pub name: String,
    pub text: String,
    pub note: Option<String>,
}
#[derive(Clone, Debug)]
pub struct Chapter {
    pub line: usize,
    pub title: String,
    pub about: String,
    pub empty: bool,
    pub minutes: usize,
}
/// Something that belongs to a note: a web page, a folder, a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Belonging {
    pub target: String,
    pub title: String,
    pub about: String,
    pub icon: &'static str,
}
#[derive(Clone, Debug)]
pub struct Found {
    pub path: String,
    pub line: Option<usize>,
    pub text: String,
    pub score: f32,
}

pattern!(TASK, r"^([\s>]*(?:[-*+]|\d+[.)])\s+\[)(.)(\]\s+)(.*)$");
pattern!(LIST, r"^\s*(?:[-*+]|\d+[.)])\s");
pattern!(EXAM, r"(?i)\b(?:exams?|midterms?)\b");
#[cfg(test)]
pattern!(WIKILINK, r"(!?)\[\[([^\]\n]+)\]\]");
#[cfg(test)]
pattern!(MDLINK, r"(!?)\[[^\]\n]*\]\(<?([^)>\n]+)>?\)");
pattern!(GOAL, r"(?m)^\*\*Goal:\*\*[ \t]*(\S.*)$");
pattern!(EMPTY, r"^\s*(?:[-*+]|\d+[.)])(?:\s+\[.\])?\s*$");
pattern!(SKIP, r"^\s*(#|<|!\[|[-*+]\s|\d+[.)]\s|>|\||---|\*\*[^*]+:\*\*|Part of \[\[|Back to \[\[)");
pattern!(NOTTEXT, r"^\s*(?:\||```|~~~|<|!\[|%%|---|>\s*\[!)");
pattern!(
    DATED,
    r"(?i)([^:,;().]+?)\s*\((?:[a-z]{3,9}\.?,?\s+)?(\d{1,2}\s+[a-z]{3,9}\.?\s+\d{4}(?:,?\s+(?:at\s+)?\d{1,2}[:.]\d{2})?)\s*[),]"
);
pattern!(STUDY, r"(?i)^(?:study for|practise for|prepare for|learn for|revise for)\s+(?:the\s+)?");
pattern!(ANDOR, r"(?i)^\s*(?:and|or)\s+");
pattern!(LASTEXAM, r"(?i)\s+exam$");
pattern!(SITE, r#"(!?)\[([^\]]+)\]\(<?(https?://[^\s)>]+)|(https?://[^\s)>\]"'`|]+)"#);
pattern!(CODE, r"`([^`]+)`");
pattern!(LABEL, r"^\s*(?:[-*+]\s+)?(?:\*\*)?([^:`\[\]*/]{3,28}):");
pattern!(DRIVE, r"(?i)^[a-z]:[\\/]");
pattern!(TYPED, r"(?i)\.([a-z0-9]{1,6})$");

fn values(text: &str) -> Vec<String> {
    let bare = |s: &str| {
        let s = s.trim();
        if s.len() > 1 && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\''))) {
            s[1..s.len() - 1].replace("\\\"", "\"").replace("''", "'")
        } else {
            s.to_string()
        }
    };
    let t = text.trim();
    if t.starts_with('[') && t.ends_with(']') && !t.starts_with("[[") {
        return split_list(&t[1..t.len() - 1]).iter().map(|s| bare(s)).filter(|s| !s.is_empty()).collect();
    }
    let v = bare(t);
    if v.is_empty() { vec![] } else { vec![v] }
}
fn split_list(s: &str) -> Vec<String> {
    let (mut out, mut now, mut quote) = (vec![], String::new(), None);
    for c in s.chars() {
        match (quote, c) {
            (None, '"' | '\'') => {
                quote = Some(c);
                now.push(c);
            }
            (Some(q), c) if c == q => {
                quote = None;
                now.push(c);
            }
            (None, ',') => out.push(std::mem::take(&mut now)),
            _ => now.push(c),
        }
    }
    out.push(now);
    out
}

impl Note {
    pub fn read(path: &str, time: i64, text: String) -> Note {
        let mut n = Note {
            path: path.into(),
            name: stem(path).into(),
            time,
            props: vec![],
            body: 0,
            heads: vec![],
            tasks: vec![],
            links: vec![],
            embeds: vec![],
            listed: 0,
            text: String::new(),
            low: OnceLock::new(),
            dates: Mutex::new(None),
        };
        let lines: Vec<&str> = text.lines().collect();
        if lines.first().is_some_and(|l| l.trim_end() == "---")
            && let Some(end) = lines[1..].iter().position(|l| l.trim_end() == "---")
        {
            for l in &lines[1..=end] {
                if let Some(item) = l.trim_start().strip_prefix("- ") {
                    if let Some(p) = n.props.last_mut() {
                        p.1.extend(values(item));
                    }
                } else if let Some((key, value)) = l.split_once(':')
                    && !l.starts_with([' ', '#'])
                {
                    n.props.push((key.trim().to_string(), values(value)));
                }
                n.gather(l);
            }
            n.body = end + 2;
        }
        let mut fence: Option<&str> = None;
        for (i, l) in lines.iter().enumerate().skip(n.body) {
            let t = l.trim_start();
            if let Some(f) = fence {
                if t.starts_with(f) {
                    fence = None;
                }
                continue;
            }
            if t.starts_with("```") {
                fence = Some("```");
                continue;
            } else if t.starts_with("~~~") {
                fence = Some("~~~");
                continue;
            }
            if let Some((level, text)) = heading_in(l) {
                n.heads.push(Head { level, text: plain(text), line: i });
            } else if let Some(rest) = listed_in(l) {
                if !l.starts_with([' ', '\t']) {
                    n.listed += 1;
                }
                if let Some((mark, text)) = task_in(rest) {
                    let text = plain(text);
                    if !text.is_empty() {
                        n.tasks.push(Task { line: i, mark, text });
                    }
                }
            }
            n.gather(l);
        }
        n.text = text;
        n
    }
    fn gather(&mut self, line: &str) {
        if !line.contains('[') {
            return;
        }
        wiki_links(line, |shown, to| if shown { self.embeds.push(to.into()) } else { self.links.push(to.into()) });
        if line.contains("](") {
            other_links(line, |shown, to| {
                if !to.contains("://") {
                    let to = decode(to);
                    if shown { self.embeds.push(to) } else { self.links.push(to) }
                }
            });
        }
    }
    pub fn prop(&self, name: &str) -> Option<&str> {
        self.props.iter().find(|p| p.0.eq_ignore_ascii_case(name)).and_then(|p| p.1.first()).map(|s| s.as_str())
    }
    pub fn lines(&self) -> impl Iterator<Item = &str> {
        self.text.lines()
    }
    pub fn open(&self) -> usize {
        self.tasks.iter().filter(|t| open_mark(t.mark)).count()
    }
    pub fn done(&self) -> usize {
        self.tasks.iter().filter(|t| t.mark == 'x' || t.mark == 'X').count()
    }
    fn low(&self) -> &Low {
        self.low.get_or_init(|| Low {
            name: fold(&self.name),
            facts: fold(
                &self
                    .props
                    .iter()
                    .filter(|p| !["cover", "logo", "song", "map", "pin"].contains(&p.0.to_lowercase().as_str()))
                    .flat_map(|p| p.1.iter())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" "),
            ),
            text: fold(&self.text),
        })
    }
    /// Whether all of these words, in small letters, are somewhere in it.
    pub fn says(&self, words: &[String]) -> bool {
        let low = self.low();
        words.iter().all(|w| low.text.contains(w.as_str()) || low.name.contains(w.as_str()))
    }
    fn dates(&self, now: i64) -> Arc<Dates> {
        let day = now.div_euclid(DAY);
        let mut kept = self.dates.lock().unwrap();
        if let Some((d, l)) = &*kept
            && *d == day
        {
            return l.clone();
        }
        let mut todos: Vec<Todo> = self
            .tasks
            .iter()
            .filter(|t| open_mark(t.mark))
            .map(|t| {
                let d = due_in(&t.text, now);
                Todo {
                    path: self.path.clone(),
                    line: t.line,
                    label: d.as_ref().map_or(t.text.clone(), |d| d.1.clone()),
                    text: t.text.clone(),
                    due: d.map(|d| d.0),
                    done: false,
                }
            })
            .collect();
        todos.sort_by_key(by_due);
        let mut exams = vec![];
        if may_hold_exam(&self.text) {
            for l in self.lines().filter(|l| may_hold_exam(l) && EXAM.is_match(l) && !TASK.is_match(l)) {
                for c in DATED.captures_iter(&plain(l)) {
                    if let Some((due, _)) = due_in(&format!("due {}", &c[2]), now) {
                        exams.push((ANDOR.replace(&c[1], "").trim().to_string(), due));
                    }
                }
            }
        }
        let l = Arc::new(Dates { todos, exams });
        *kept = Some((day, l.clone()));
        l
    }
}
/// A quick look before the thorough one.
fn may_hold_exam(t: &str) -> bool {
    let b = t.as_bytes();
    b.windows(4).any(|w| w.eq_ignore_ascii_case(b"exam") || w.eq_ignore_ascii_case(b"midt"))
}

// These read a line by hand, because it's done for every line of every note. They have to find exactly what the patterns above find: a test
// compares them.

fn space(b: u8) -> bool {
    matches!(b, b' ' | 9..=13)
}
fn after_space(l: &str) -> &str {
    l.trim_start_matches(|c: char| c.is_ascii() && space(c as u8))
}
fn before_space(l: &str) -> &str {
    l.trim_end_matches(|c: char| c.is_ascii() && space(c as u8))
}
/// "## Look ##": its level and its text.
fn heading_in(l: &str) -> Option<(usize, &str)> {
    let level = l.bytes().take_while(|b| *b == b'#').count();
    if !(1..=6).contains(&level) || !l.as_bytes().get(level).is_some_and(|b| space(*b)) {
        return None;
    }
    let text = before_space(after_space(&l[level..]));
    let open = text.trim_end_matches('#');
    Some((level, if open.len() < text.len() && open.as_bytes().last().is_some_and(|b| space(*b)) { before_space(open) } else { text }))
}
/// What comes after the "- " or "1. " of a list.
fn listed_in(l: &str) -> Option<&str> {
    let t = after_space(l);
    let b = t.as_bytes();
    let mark = match b.first()? {
        b'-' | b'*' | b'+' => 1,
        b'0'..=b'9' => {
            let n = b.iter().take_while(|b| b.is_ascii_digit()).count();
            if !matches!(b.get(n), Some(b'.' | b')')) {
                return None;
            }
            n + 1
        }
        _ => return None,
    };
    b.get(mark).is_some_and(|b| space(*b)).then(|| &t[mark..])
}
/// "[x] Done": what's in the box, and what the to-do says.
fn task_in(rest: &str) -> Option<(char, &str)> {
    let t = after_space(rest).strip_prefix('[')?;
    let mark = t.chars().next()?;
    let t = t[mark.len_utf8()..].strip_prefix(']')?;
    t.as_bytes().first().is_some_and(|b| space(*b)).then(|| (mark, after_space(t)))
}
/// "[[Frostgate]]" and "![[map.png]]": whether it's shown in the note, and what's between the brackets.
fn wiki_links(l: &str, mut found: impl FnMut(bool, &str)) {
    let b = l.as_bytes();
    let mut from = 0;
    while let Some(i) = l[from..].find("[[").map(|i| i + from) {
        let end = b[i + 2..].iter().position(|b| *b == b']').map_or(b.len(), |n| n + i + 2);
        if end > i + 2 && b[end..].starts_with(b"]]") {
            found(i > from && b[i - 1] == b'!', &l[i + 2..end]);
            from = end + 2;
        } else {
            from = i + 1;
        }
    }
}
/// "[the port](Places/Frostgate.md)", and the same with "!" in front.
fn other_links(l: &str, mut found: impl FnMut(bool, &str)) {
    let b = l.as_bytes();
    let mut from = 0;
    while let Some(i) = l[from..].find('[').map(|i| i + from) {
        let Some(close) = b[i + 1..].iter().position(|b| *b == b']').map(|n| n + i + 1) else { return };
        let to = if b.get(close + 1) == Some(&b'(') {
            let start = close + 2;
            let read = |s: usize| {
                let e = b[s.min(b.len())..].iter().position(|b| *b == b')' || *b == b'>').map(|n| n + s)?;
                let last = if b[e] == b'>' { e + 1 } else { e };
                (e > s && b.get(last) == Some(&b')')).then_some((s, e, last + 1))
            };
            if b.get(start) == Some(&b'<') { read(start + 1).or_else(|| read(start)) } else { read(start) }
        } else {
            None
        };
        if let Some((s, e, next)) = to {
            found(i > from && b[i - 1] == b'!', &l[s..e]);
            from = next;
        } else {
            from = i + 1;
        }
    }
}
/// "%20" back to a space.
pub fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        if b[i] == b'%'
            && let Some(v) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(v);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| s.into())
}

/// Summaries worked out so far. A copy of the notes begins without any.
#[derive(Debug, Default)]
struct Sums(std::sync::Mutex<(u64, HashMap<String, String>)>);
impl Clone for Sums {
    fn clone(&self) -> Sums {
        Sums::default()
    }
}
#[derive(Clone, Default)]
pub struct Vault {
    pub root: PathBuf,
    pub files: BTreeMap<String, File>,
    pub notes: BTreeMap<String, Arc<Note>>,
    names: HashMap<String, Vec<String>>,
    out: HashMap<String, Vec<String>>,
    back: HashMap<String, Vec<String>>,
    folders: HashSet<String>,
    pub sections: Vec<String>,
    pub history: PathBuf,
    /// How many notes weren't on the shelf when they were read at the start.
    unshelved: usize,
    /// How long the first reading took, in ms.
    pub took: f32,
    /// The folder isn't there right now, like a drive that was pulled out. What was read before stays, and nothing is written.
    pub gone: bool,
    /// How many times in a row a note couldn't be read, because another program held it.
    pub missed: u32,
    /// Goes up whenever a note or file changes, so what was worked out from them can be kept until then.
    pub rev: u64,
    /// What each note is about, in one line, as far as anybody asked since the notes last changed.
    sums: Sums,
}

fn scan(root: &Path, at: &Path, files: &mut BTreeMap<String, File>, folders: &mut HashSet<String>) {
    let Ok(list) = fs::read_dir(at) else { return };
    for e in list.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(['.', '@', '#', '~']) {
            continue;
        } // Obsidian's own, and what the NAS keeps for itself
        let (Ok(kind), path) = (e.file_type(), e.path()) else { continue };
        let short = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        if kind.is_dir() {
            folders.insert(short);
            scan(root, &path, files, folders);
        } else if let Ok(m) = e.metadata() {
            let (time, stamp) = written(&m);
            files.insert(short.clone(), File { path: short, time, size: m.len(), stamp });
        }
    }
}

/// The folder with the notes that belong to a game's tile.
pub const GAME_NOTES: &str = "Games";

impl Vault {
    pub fn load(root: &Path, sections: Vec<String>, history: PathBuf) -> Vault {
        let from = std::time::Instant::now();
        // No two vaults of one run have the same number, so what's kept by it is never another vault's.
        static VAULTS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let rev = VAULTS.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << 40;
        let mut v = Vault { root: root.into(), sections, history, rev, ..Default::default() };
        let shelf = v.shelf_file().map(|f| Shelf::open(&f)).unwrap_or_default();
        v.take_in(&shelf);
        v.took = from.elapsed().as_secs_f32() * 1000.0;
        v
    }
    /// What was read at the start, for tests.
    pub fn read_said(&self) -> String {
        format!("{} notes in {:.0} ms, {} of them from their own files", self.notes.len(), self.took, self.unshelved)
    }
    fn shelf_file(&self) -> Option<PathBuf> {
        self.history.parent().filter(|p| p.is_dir()).map(|p| p.join("notes.shelf"))
    }
    /// Once everything is calm: puts all notes on the shelf for the next start, if there are many and enough of them changed.
    pub fn tend_shelf(&mut self) {
        let Some(file) = self.shelf_file() else { return };
        let many = self.notes.len();
        if many < shelf::WORTH {
            if self.unshelved > 0 {
                self.unshelved = 0;
                let _ = fs::remove_file(file);
            }
            return;
        }
        if self.unshelved < (many / 40).max(20) {
            return;
        }
        self.unshelved = 0;
        let l: Vec<(File, Arc<Note>)> = self.notes.iter().filter_map(|(p, n)| Some((self.files.get(p)?.clone(), n.clone()))).collect();
        std::thread::spawn(move || {
            let _ = shelf::fill(&file, &l);
        });
    }
    /// Reads what changed. Returns whether anything did.
    pub fn refresh(&mut self) -> bool {
        self.take_in(&Shelf::default())
    }
    fn take_in(&mut self, shelf: &Shelf) -> bool {
        if self.there().is_err() {
            return false;
        }
        let (mut files, mut folders) = Default::default();
        scan(&self.root, &self.root, &mut files, &mut folders);
        if files == self.files && folders == self.folders {
            return false;
        }
        let mut notes = std::mem::take(&mut self.notes);
        let same = files.len() == self.files.len() && files.keys().eq(self.files.keys());
        notes.retain(|p, _| files.contains_key(p));
        let new: Vec<&File> =
            files.values().filter(|f| is_note(&f.path) && !(self.files.get(&f.path) == Some(f) && notes.contains_key(&f.path))).collect();
        let before = notes.len();
        let own = std::sync::atomic::AtomicUsize::new(0);
        let read = |l: &[&File]| -> Vec<Arc<Note>> {
            l.iter()
                .filter_map(|f| {
                    Some(Arc::new(Note::read(
                        &f.path,
                        f.time,
                        match shelf.text(f) {
                            Some(t) => t,
                            None => {
                                own.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                text_of(fs::read(self.full(&f.path)).ok()?)
                            }
                        },
                    )))
                })
                .collect()
        };
        let come: Vec<Arc<Note>> = in_parts(&new, 24, read);
        let own = own.into_inner();
        self.unshelved += own;
        let changed: Vec<String> = come.iter().map(|n| n.path.clone()).collect();
        // A note that another program holds right now stays as it was, and is read again a moment later.
        let missed: Vec<String> = if come.len() == new.len() {
            vec![]
        } else {
            let here: std::collections::HashSet<&str> = changed.iter().map(String::as_str).collect();
            new.iter().map(|f| f.path.clone()).filter(|p| !here.contains(p.as_str())).collect()
        };
        self.missed = if missed.is_empty() { 0 } else { self.missed + 1 };
        for n in come {
            notes.insert(n.path.clone(), n);
        }
        let same = same && notes.len() == before;
        let others = || files.iter().any(|(p, f)| !is_note(p) && self.files.get(p) != Some(f));
        let nothing = !missed.is_empty() && changed.is_empty() && same && folders == self.folders && !others();
        for p in &missed {
            if let Some(f) = files.get_mut(p) {
                f.stamp = 0;
            }
        }
        if nothing {
            (self.files, self.notes) = (files, notes);
            return false;
        }
        (self.files, self.folders, self.notes) = (files, folders, notes);
        self.rev += 1;
        if same {
            for p in &changed {
                self.relink(p);
            }
        } else {
            self.connect();
        }
        true
    }
    fn there(&mut self) -> io::Result<()> {
        self.gone = !self.root.is_dir();
        if self.gone { Err(io::Error::other("the folder with your notes isn't there right now")) } else { Ok(()) }
    }
    /// Works out which note links to which.
    fn connect(&mut self) {
        self.names.clear();
        let mut names: HashMap<String, Vec<String>> = HashMap::new();
        for p in self.files.keys() {
            let l = last(p).to_lowercase();
            if let Some(s) = l.strip_suffix(".md") {
                names.entry(s.into()).or_default().push(p.clone());
            }
            names.entry(l).or_default().push(p.clone());
        }
        names.values_mut().for_each(|l| nearest_first(l));
        self.names = names;
        let (mut out, mut back): (HashMap<String, Vec<String>>, HashMap<String, Vec<String>>) = Default::default();
        for n in self.notes.values() {
            let o = self.links_of(n);
            if o.is_empty() {
                continue;
            }
            for to in &o {
                back.entry(to.clone()).or_default().push(n.path.clone());
            }
            out.insert(n.path.clone(), o);
        }
        (self.out, self.back) = (out, back);
    }
    /// A file that wasn't there before. Only notes that say its name can lead to it, so only they look again where their links go.
    fn arrived(&mut self, path: &str) {
        let long = last(path).to_lowercase();
        let short = long.strip_suffix(".md").map(str::to_string);
        for name in short.iter().chain([&long]) {
            let list = self.names.entry(name.clone()).or_default();
            if !list.iter().any(|p| p == path) {
                list.push(path.into());
            }
            nearest_first(list);
        }
        let says = |link: &String| {
            let name = link_name(link).map(|l| last(&l).to_lowercase());
            name.is_some_and(|n| n == long || Some(&n) == short.as_ref())
        };
        let again: Vec<String> =
            self.notes.values().filter(|n| n.path == path || n.links.iter().chain(&n.embeds).any(says)).map(|n| n.path.clone()).collect();
        again.iter().for_each(|p| self.relink(p));
    }
    /// The files a note links to, each of them once.
    fn links_of(&self, n: &Note) -> Vec<String> {
        let mut o: Vec<String> = vec![];
        for link in n.links.iter().chain(&n.embeds) {
            if let Some(to) = self.linked(link, &n.path)
                && to != n.path
                && !o.contains(&to)
            {
                o.push(to);
            }
        }
        o
    }
    /// The same for one note whose text changed. The others still link to the same files.
    fn relink(&mut self, path: &str) {
        let new = self.note(path).cloned().map_or(vec![], |n| self.links_of(&n));
        let old = self.out.remove(path).unwrap_or_default();
        for to in old.iter().filter(|p| !new.contains(p)) {
            if let Some(l) = self.back.get_mut(to) {
                l.retain(|p| p != path);
                if l.is_empty() {
                    self.back.remove(to);
                }
            }
        }
        for to in new.iter().filter(|p| !old.contains(p)) {
            let l = self.back.entry(to.clone()).or_default();
            let at = l.partition_point(|p| p.as_str() < path);
            l.insert(at, path.into());
        }
        if !new.is_empty() {
            self.out.insert(path.into(), new);
        }
    }
    pub fn full(&self, path: &str) -> PathBuf {
        self.root.join(path.replace('/', "\\"))
    }
    pub fn note(&self, path: &str) -> Option<&Arc<Note>> {
        self.notes.get(path)
    }
    pub fn has(&self, path: &str) -> bool {
        self.files.contains_key(path)
    }
    /// The file a link points to: "[[Frostgate]]", "Frostgate" or "[[World/Places/Frostgate|the port]]".
    pub fn linked(&self, link: &str, from: &str) -> Option<String> {
        let l = link_name(link)?;
        let l = l.as_str();
        let near = self.names.get(&last(l).to_lowercase())?;
        let exact = |to: &str| near.iter().find(|p| *p == to).or_else(|| near.iter().find(|p| p.strip_suffix(".md") == Some(to))).cloned();
        if let Some(p) = exact(l).or_else(|| exact(&join(folder_of(from), l))) {
            return Some(p);
        }
        let tail = format!("/{}", l.to_lowercase());
        let fits = |p: &&String| {
            !l.contains('/') || {
                let p = format!("/{}", p.to_lowercase());
                p.ends_with(&tail) || p.ends_with(&format!("{tail}.md"))
            }
        };
        near.iter().filter(fits).find(|p| folder_of(p) == folder_of(from)).or_else(|| near.iter().find(fits)).cloned()
    }

    /* ---------- Sections and tiles ---------- */

    pub fn has_folder(&self, f: &str) -> bool {
        self.folders.contains(f)
    }
    pub fn section_list(&self) -> Vec<String> {
        self.sections.iter().filter(|s| self.folders.contains(*s)).cloned().collect()
    }
    fn within(&self, path: &str) -> Option<&String> {
        self.sections
            .iter()
            .filter(|s| path.strip_prefix(s.as_str()).is_some_and(|r| r.starts_with('/')) && self.folders.contains(*s))
            .max_by_key(|s| s.len())
    }
    pub fn section_of(&self, path: &str) -> Option<String> {
        self.within(path).cloned()
    }
    pub fn is_index(&self, path: &str) -> bool {
        self.within(path).is_some_and(|s| path[s.len() + 1..].strip_suffix(".md") == Some(last(s)))
    }
    pub fn kind_of(&self, path: &str) -> Option<&'static Kind> {
        kind(&self.note(path)?.prop("type")?.trim().to_lowercase())
    }
    pub fn is_class(&self, path: &str) -> bool {
        folder_of(path) == "School" && !self.is_index(path)
    }
    /// A section's notes without its main one.
    pub fn notes_in(&self, section: &str) -> Vec<String> {
        let (from, index) = (format!("{section}/"), index_path(section));
        self.notes.range(from.clone()..).map(|n| n.0).take_while(|p| p.starts_with(&from)).filter(|p| **p != index).cloned().collect()
    }
    /// The files in a folder and the ones in it.
    fn under<'v>(&'v self, folder: &'v str) -> impl Iterator<Item = &'v File> {
        self.files.range(folder.to_string()..).map(|f| f.1).take_while(move |f| f.path.starts_with(folder))
    }
    pub fn pictures(&self) -> impl Iterator<Item = &File> {
        self.files.values().filter(|f| is_picture(&f.path))
    }
    /// The pictures in a note's own folder in Files.
    pub fn pictures_for(&self, path: &str) -> Vec<String> {
        let from = format!("Files/{}/", stem(path));
        let mut l: Vec<_> = self.under(&from).filter(|f| is_picture(&f.path)).map(|f| f.path.clone()).collect();
        l.sort_by(|a, b| natural(a, b));
        l
    }
    /// A note's picture: its "cover" property, else the first picture in the note, else the first one in its Files folder. "cover: none"
    /// keeps the painting.
    pub fn cover_of(&self, path: &str) -> Option<String> {
        if is_picture(path) {
            return Some(path.into());
        }
        let n = self.note(path)?;
        let own = n.prop("cover");
        if own == Some("none") {
            return None;
        }
        own.and_then(|c| self.linked(c, path))
            .filter(|p| is_picture(p))
            .or_else(|| n.embeds.iter().filter_map(|e| self.linked(e, path)).find(|p| is_picture(p)))
            .or_else(|| self.pictures_for(path).into_iter().next())
    }
    /// The note whose folder in Files a picture is in.
    pub fn owner_of(&self, picture: &str) -> Option<String> {
        let name = picture.strip_prefix("Files/")?.split('/').next()?;
        self.names.get(&name.to_lowercase())?.iter().filter(|p| self.note(p).is_some_and(|n| n.name == name)).min().cloned()
    }
    pub fn map_picture(&self) -> Option<String> {
        let i = index_path("World");
        self.linked(self.note(&i)?.prop("map")?, &i).filter(|p| is_picture(p))
    }
    /// Where a note is on the map, from 0 to 100 from the top left.
    pub fn pin_of(&self, path: &str) -> Option<(f32, f32)> {
        let n = self.note(path)?;
        let p = &n.props.iter().find(|p| p.0.eq_ignore_ascii_case("pin"))?.1;
        let v: Vec<f32> = p.join(",").split(',').filter_map(|v| v.trim().parse().ok()).collect();
        (v.len() == 2 && v.iter().all(|v| (0.0..=100.0).contains(v))).then(|| (v[0], v[1]))
    }

    /* ---------- What a note says ---------- */

    pub fn todos_in(&self, path: &str, now: i64) -> Vec<Todo> {
        self.note(path).map_or(vec![], |n| n.dates(now).todos.clone())
    }
    /// Notes whose to-dos count: the sections, their main notes, those about your games and the inbox.
    pub fn todo_notes(&self) -> Vec<String> {
        let mut l = vec![];
        let mut from = self.section_list();
        if !from.iter().any(|s| s == GAME_NOTES) {
            from.push(GAME_NOTES.into());
        }
        for s in from {
            let i = index_path(&s);
            if self.has(&i) {
                l.push(i);
            }
            l.extend(self.notes_in(&s));
        }
        if self.has("Inbox.md") {
            l.push("Inbox.md".into());
        }
        l
    }
    pub fn all_todos(&self, now: i64) -> Vec<Todo> {
        let mut l: Vec<Todo> = self.todo_notes().iter().flat_map(|p| self.todos_in(p, now)).collect();
        l.sort_by_key(by_due);
        l
    }
    /// One or two lines about a note: its "summary" property, else its goal, else its first paragraph.
    pub fn summary_of(&self, path: &str) -> String {
        let mut sums = self.sums.0.lock().unwrap();
        if sums.0 != self.rev {
            *sums = (self.rev, HashMap::new());
        }
        if let Some(s) = sums.1.get(path) {
            return s.clone();
        }
        let s = self.sum_up(path);
        sums.1.insert(path.into(), s.clone());
        s
    }
    fn sum_up(&self, path: &str) -> String {
        let Some(n) = self.note(path) else { return String::new() };
        if let Some(p) = n.props.iter().find(|p| p.0.eq_ignore_ascii_case("summary") && !p.1.is_empty()) {
            return plain(&p.1.join(", "));
        }
        let mut fence = false;
        let mut hidden = false;
        let body: Vec<&str> = n
            .lines()
            .skip(n.body)
            .filter(|l| {
                let t = l.trim_start();
                if t.starts_with("```") || t.starts_with("~~~") {
                    fence = !fence;
                    return false;
                }
                if l.matches("%%").count() % 2 == 1 {
                    hidden = !hidden;
                    return false;
                }
                !fence && !hidden && !t.starts_with("%%")
            })
            .collect();
        let body = body.join("\n");
        if let Some(c) = GOAL.captures(&body) {
            return plain(&c[1]);
        }
        plain(body.lines().find(|l| !l.trim().is_empty() && !SKIP.is_match(l)).unwrap_or(""))
    }
    /// What a note says about itself in its properties, such as "home: Frostgate". Names of other notes lead there.
    pub fn facts_of(&self, path: &str) -> Vec<Fact> {
        const SKIP: [&str; 15] = [
            "type",
            "cover",
            "summary",
            "pin",
            "map",
            "tags",
            "tag",
            "aliases",
            "alias",
            "cssclasses",
            "cssclass",
            "position",
            "publish",
            "song",
            "logo",
        ];
        let Some(n) = self.note(path) else { return vec![] };
        n.props
            .iter()
            .filter(|p| !SKIP.contains(&p.0.to_lowercase().as_str()))
            .flat_map(|(name, v)| {
                v.iter().take(3).map(|v| Fact {
                    name: capital(&name.replace(['-', '_'], " ")),
                    text: plain(v),
                    note: self.linked(v, path).filter(|p| ext(p) == "md" && p != path),
                })
            })
            .filter(|f| !f.text.is_empty())
            .collect()
    }
    /// Notes this one links to, then notes that link here. The main notes of sections would only repeat the menu.
    pub fn related_to(&self, path: &str) -> Vec<String> {
        let mut l: Vec<String> = vec![];
        for p in self.out.get(path).into_iter().chain(self.back.get(path)).flatten() {
            if !l.contains(p) && ext(p) == "md" && self.section_of(p).is_some() && !self.is_index(p) {
                l.push(p.clone());
            }
        }
        l
    }
    pub fn links_in(&self, path: &str) -> &[String] {
        self.out.get(path).map_or(&[], |l| l)
    }
    pub fn links_to(&self, path: &str) -> &[String] {
        self.back.get(path).map_or(&[], |l| l)
    }
    /// The main headings of a note, how each part starts, how long it takes to read, and which ones are still empty. Only if there are at
    /// least two.
    pub fn chapters_in(&self, path: &str) -> Vec<Chapter> {
        let Some(n) = self.note(path) else { return vec![] };
        // Without the note's own title.
        let title = n.heads.iter().filter(|h| h.level == 1).count() == 1 && n.heads[0].level == 1;
        let own = if title { &n.heads[1..] } else { &n.heads[..] };
        let Some(level) = own.iter().map(|h| h.level).min() else { return vec![] };
        let main: Vec<&Head> = own.iter().filter(|h| h.level == level).collect();
        if main.len() < 2 {
            return vec![];
        }
        let lines: Vec<&str> = n.lines().collect();
        main.iter()
            .enumerate()
            .map(|(i, h)| {
                let end = main.get(i + 1).map_or(lines.len(), |m| m.line);
                let under: Vec<&str> =
                    lines[h.line + 1..end].iter().filter(|l| !l.trim().is_empty() && !EMPTY.is_match(l)).copied().collect();
                let about: Vec<String> =
                    under.iter().filter(|l| !NOTTEXT.is_match(l)).take(4).map(|l| line_text(l)).filter(|l| !l.is_empty()).collect();
                Chapter {
                    line: h.line,
                    title: h.text.clone(),
                    about: about.join("  ·  ").chars().take(160).collect(),
                    empty: under.is_empty(),
                    minutes: ((under.iter().map(|l| l.split_whitespace().count()).sum::<usize>() as f32 / 200.0).round() as usize).max(1),
                }
            })
            .collect()
    }
    /// What belongs to a note besides other notes: web links, folders and files on this computer, and other files in the vault.
    pub fn belongings_of(&self, path: &str) -> Vec<Belonging> {
        let Some(n) = self.note(path) else { return vec![] };
        let mut found: Vec<Belonging> = vec![];
        let mut add = |b: Belonging| {
            if !found.iter().any(|f| f.target == b.target) {
                found.push(b)
            }
        };
        let of_file = |p: &str| {
            (p != path
                && !["md", "base"].contains(&ext(p).as_str())
                && !is_picture(p)
                && !ext(p).ends_with(|c: char| c.is_ascii_digit() && ext(p).starts_with("blend")))
            .then(|| Belonging {
                target: self.full(p).to_string_lossy().into(),
                title: stem(p).into(),
                about: type_name(&ext(p)),
                icon: "file",
            })
        };
        let mut fence = false;
        for l in n.lines().skip(n.body) {
            if l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~") {
                fence = !fence;
            }
            if fence {
                continue;
            }
            let label = LABEL.captures(l).map(|c| c[1].trim().to_string());
            for c in SITE.captures_iter(l) {
                if c.get(1).is_some_and(|m| m.as_str() == "!") {
                    continue;
                }
                let bare = c.get(4).map(|m| m.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?']));
                let url = bare.unwrap_or_else(|| c.get(3).unwrap().as_str());
                let site = site_of(url);
                let title = match bare {
                    Some(u) => {
                        let tail = u.splitn(4, '/').nth(3).unwrap_or("").split(['?', '#']).next().unwrap_or("").trim_end_matches('/');
                        if tail.is_empty() { site.clone() } else { decode(last(tail)) }
                    }
                    None => plain(&c[2]),
                };
                if !site.is_empty() {
                    add(Belonging { target: url.into(), title: capital(&title), about: site, icon: "globe" });
                }
            }
            for c in CODE.captures_iter(l) {
                let p = c[1].trim();
                let inside = p.replace('\\', "/");
                let inside = inside.trim_matches('/');
                if DRIVE.is_match(p) {
                    let typed = TYPED.is_match(p);
                    add(Belonging {
                        target: p.replace('/', "\\"),
                        title: last(p).into(),
                        about: label
                            .clone()
                            .filter(|l| l != last(p))
                            .unwrap_or_else(|| if typed { type_name(&ext(p)) } else { "Folder".into() }),
                        icon: if typed { "file" } else { "folder-open" },
                    });
                } else if p.contains(['/', '\\']) && self.folders.contains(inside) {
                    add(Belonging {
                        target: self.full(inside).to_string_lossy().into(),
                        title: last(inside).into(),
                        about: "Folder".into(),
                        icon: "folder-open",
                    });
                } else if p.contains(['/', '\\'])
                    && self.has(inside)
                    && let Some(b) = of_file(inside)
                {
                    add(b);
                }
            }
        }
        for p in self.links_in(path) {
            if let Some(b) = of_file(p) {
                add(b);
            }
        }
        let own = format!("Files/{}/", n.name);
        for f in self.under(&own).filter(|f| !f.path[own.len()..].contains('/')) {
            if let Some(b) = of_file(&f.path) {
                add(b);
            }
        }
        found
    }
    /// Exams that are still to come, soonest first: open to-dos that mention one, and lines such as "Two exams: Drawing (Thu 21 Jan 2027)".
    #[cfg(test)]
    pub fn exams(&self, now: i64) -> Vec<Exam> {
        self.exams_with(&self.all_todos(now), now)
    }
    /// The same, if the to-dos are known already.
    pub fn exams_with(&self, todos: &[Todo], now: i64) -> Vec<Exam> {
        self.exams_since(todos, now, now.div_euclid(DAY) * DAY)
    }
    /// Everything with a date, also what's over: exams, and to-dos that are done or not.
    pub fn dated(&self, now: i64) -> (Vec<Exam>, Vec<Todo>) {
        let mut all = self.all_todos(now);
        for p in self.todo_notes() {
            let Some(n) = self.note(&p) else { continue };
            for t in n.tasks.iter().filter(|t| matches!(t.mark, 'x' | 'X') && t.text.bytes().any(|b| b.is_ascii_digit())) {
                if let Some((due, label)) = due_in(&t.text, now) {
                    all.push(Todo { path: p.clone(), line: t.line, text: t.text.clone(), label, due: Some(due), done: true });
                }
            }
        }
        let open: Vec<Todo> = all.iter().filter(|t| !t.done).cloned().collect();
        let exams = self.exams_since(&open, now, i64::MIN);
        all.retain(|t| t.due.is_some());
        all.sort_by_key(|t| (t.due.map(|d| d.at), t.done));
        (exams, all)
    }
    fn exams_since(&self, todos: &[Todo], now: i64, from: i64) -> Vec<Exam> {
        let mut found: Vec<Exam> = vec![];
        let mut add = |title: &str, due: Due, path: &str| {
            if due.at >= from
                && !title.is_empty()
                && !found.iter().any(|e| days_between(e.due.at, due.at) == 0 && e.title.eq_ignore_ascii_case(title))
            {
                found.push(Exam { title: title.into(), due, path: path.into() })
            }
        };
        for t in todos {
            if let Some(due) = t.due
                && may_hold_exam(&t.text)
                && EXAM.is_match(&t.text)
            {
                add(&LASTEXAM.replace(&STUDY.replace(&t.label, ""), ""), due, &t.path);
            }
        }
        for p in self.todo_notes().iter().filter(|p| *p != "Inbox.md" && !p.starts_with("World/")) {
            let Some(n) = self.note(p) else { continue };
            for (title, due) in &n.dates(now).exams {
                add(title, *due, p);
            }
        }
        found.sort_by_key(|e| e.due.at);
        found
    }

    /* ---------- Search ---------- */

    /// Finds notes by name, headings, facts and every line of text. Forgives a typing mistake or two in longer words.
    pub fn search(&self, query: &str, now: i64) -> Vec<Found> {
        let words: Vec<String> = fold(query).split_whitespace().map(|s| s.to_string()).collect();
        if words.is_empty() {
            return vec![];
        }
        let all: Vec<&Arc<Note>> = self.notes.values().filter(|n| !n.path.starts_with("Templates/")).collect();
        let mut out = in_parts(&all, 100, |l| l.iter().filter_map(|n| self.search_in(n, &words, now)).collect());
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        out.truncate(40);
        for f in out.iter_mut().filter(|f| f.text.is_empty() && f.line.is_none()) {
            f.text = self.why(&f.path, &words);
        }
        out
    }
    /// What a result says when it wasn't found by a line: the fact with the word in it, or what the note is about.
    fn why(&self, path: &str, words: &[String]) -> String {
        let name = fold(stem(path));
        self.facts_of(path)
            .iter()
            .find(|f| {
                let t = fold(&f.text);
                words.iter().any(|w| rate(&name, w) <= 0.0 && word_start(&t, w))
            })
            .map_or_else(|| self.summary_of(path), |f| format!("{}: {}", f.name, f.text))
    }
    fn search_in(&self, n: &Note, words: &[String], now: i64) -> Option<Found> {
        let low = n.low();
        let (mut score, mut missing) = (0.0f32, vec![]);
        for w in words {
            let s = rate(&low.name, w);
            if s > 0.0 {
                score += s * 10.0
            } else if word_start(&low.facts, w) {
                score += 3.0
            } else {
                missing.push(w)
            }
        }
        let mut best: Option<(f32, usize)> = None;
        let mut seen = vec![false; missing.len()];
        if score > 0.0 && missing.is_empty() {
            score += 5.0;
        }
        if words.iter().any(|w| low.text.contains(w.as_str())) {
            for (i, f) in low.text.lines().enumerate().skip(n.body) {
                let mut s = 0.0;
                let mut all = true;
                for w in words {
                    if f.contains(w.as_str()) {
                        s += if word_start(f, w) { 1.0 } else { 0.6 }
                    } else {
                        all = false;
                    }
                }
                for (k, w) in missing.iter().enumerate() {
                    if !seen[k] && f.contains(w.as_str()) {
                        seen[k] = true;
                    }
                }
                if s > 0.0 {
                    if all {
                        s += 2.0;
                    }
                    if f.starts_with('#') {
                        s *= 1.7;
                    }
                    if best.is_none_or(|b| s > b.0) {
                        best = Some((s, i));
                    }
                }
            }
        }
        // A mistake in a word that's nowhere in the note: compare it with the words in headings and text.
        for (k, w) in missing.iter().enumerate() {
            if !seen[k] {
                if w.chars().count() < 4 {
                    return None;
                }
                let (i, _) =
                    low.text.lines().enumerate().skip(n.body).find(|(_, l)| l.split(|c: char| !c.is_alphanumeric()).any(|x| near(x, w)))?;
                if best.is_none() {
                    best = Some((0.3, i));
                }
            }
        }
        if let Some(b) = &best {
            score += b.0;
        }
        if score <= 0.0 {
            return None;
        }
        score *= 1.0 + 0.25 / (1.0 + (now - n.time).max(0) as f32 / (30 * DAY) as f32); // what's fresh first, if the rest is equal
        if self.within(&n.path).is_none() {
            score *= 0.8;
        }
        let line = best.map(|b| b.1).filter(|_| !missing.is_empty());
        Some(Found { path: n.path.clone(), line, text: line.and_then(|i| n.lines().nth(i)).map_or(String::new(), line_text), score })
    }
    /// Whether a note has this name, no matter how it's written.
    pub fn named(&self, name: &str) -> bool {
        let name = fold(name);
        self.notes.values().any(|n| n.low().name == name)
    }
    /// Gives back what's only kept to search quickly.
    pub fn forget(&mut self) {
        if self.notes.len() > 300 {
            for n in self.notes.values_mut() {
                if let Some(n) = Arc::get_mut(n) {
                    n.low = OnceLock::new();
                }
            }
        }
    }

    /* ---------- Changing notes ---------- */

    /// Changes a note. The file is read again first, and the old version is kept, so nothing of yours gets lost. work returns the new text,
    /// or nothing to leave it.
    pub fn edit(&mut self, path: &str, work: impl FnOnce(&str) -> Option<String>) -> io::Result<bool> {
        self.there()?;
        let full = self.full(path);
        let bytes = fs::read(&full)?;
        let old = String::from_utf8(bytes).map_err(|_| io::Error::other("That file isn't plain text."))?;
        let (mark, body) = match old.strip_prefix('\u{feff}') {
            Some(b) => ("\u{feff}", b),
            None => ("", &old[..]),
        };
        let Some(new) = work(body) else { return Ok(false) };
        if new == body {
            return Ok(true);
        }
        self.keep(path, &old)?;
        fs::write(&full, format!("{mark}{new}"))?;
        self.reread(path);
        Ok(true)
    }
    /// Saves what you're typing. keep: put the version before it aside. Does nothing if someone else changed the file meanwhile, and
    /// returns false.
    pub fn write(&mut self, path: &str, before: &str, new: &str, keep: bool) -> io::Result<bool> {
        let mut same = true;
        let was = self.history.clone();
        if !keep {
            self.history = PathBuf::new();
        }
        let done = self.edit(path, |t| {
            if t == before {
                Some(new.into())
            } else {
                same = false;
                None
            }
        });
        self.history = was;
        done?;
        Ok(same)
    }
    /// Puts the current version of a note aside, before it changes.
    pub fn keep(&self, path: &str, text: &str) -> io::Result<()> {
        if self.history.as_os_str().is_empty() {
            return Ok(());
        }
        let folder = self.history.join(path.replace('/', "\\"));
        fs::create_dir_all(&folder)?;
        let t = now();
        let mut name = format!("{} {:02}.{:02}.{:02}", iso(t), hour(t), t.rem_euclid(3600) / 60, t.rem_euclid(60));
        let mut kept: Vec<String> = fs::read_dir(&folder)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        kept.sort();
        if let Some(l) = kept.last()
            && fs::read_to_string(folder.join(l)).is_ok_and(|o| o == text)
        {
            return Ok(());
        }
        while kept.contains(&format!("{name}.md")) {
            name.push('+');
        }
        fs::write(folder.join(format!("{name}.md")), text)?;
        for old in kept.iter().take((kept.len() + 1).saturating_sub(80)) {
            let _ = fs::remove_file(folder.join(old));
        }
        Ok(())
    }
    /// How many copies are kept, and how large they are together.
    pub fn history_size(&self) -> (usize, u64) {
        let (mut n, mut size, mut todo) = (0, 0, vec![self.history.clone()]);
        while let Some(f) = todo.pop() {
            for e in fs::read_dir(f).into_iter().flatten().flatten() {
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() {
                    todo.push(e.path());
                } else {
                    n += 1;
                    size += m.len();
                }
            }
        }
        (n, size)
    }
    /// The older versions of a note go along when it gets another name.
    pub fn move_versions(&self, old: &str, new: &str) {
        if self.history.as_os_str().is_empty() {
            return;
        }
        let (a, b) = (self.history.join(old.replace('/', "\\")), self.history.join(new.replace('/', "\\")));
        if a.is_dir() && !b.exists() {
            if let Some(p) = b.parent() {
                let _ = fs::create_dir_all(p);
            }
            let _ = fs::rename(a, b);
        }
    }
    /// Older versions of a note, newest first: when, and where the copy is.
    pub fn versions(&self, path: &str) -> Vec<(String, PathBuf)> {
        let folder = self.history.join(path.replace('/', "\\"));
        let mut l: Vec<_> = fs::read_dir(folder)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| (stem(&e.file_name().to_string_lossy()).trim_end_matches('+').to_string(), e.path()))
            .collect();
        l.sort_by(|a, b| b.1.cmp(&a.1));
        l
    }
    /// Makes a new file, with its folders. Fails if it's there already.
    pub fn create(&mut self, path: &str, text: &[u8]) -> io::Result<()> {
        self.rev += 1;
        use io::Write;
        self.there()?;
        let full = self.full(path);
        if let Some(f) = full.parent() {
            fs::create_dir_all(f)?;
        }
        fs::File::create_new(&full)?.write_all(text)?;
        self.reread(path);
        Ok(())
    }
    fn reread(&mut self, path: &str) {
        self.rev += 1;
        let full = self.full(path);
        // (What begins with these isn't shown at all: see `scan`.)
        let hidden = path.split('/').any(|p| p.starts_with(['.', '@', '#', '~']));
        let Some(m) = fs::metadata(&full).ok().filter(|_| !hidden) else {
            self.refresh();
            return;
        };
        let (time, stamp) = written(&m);
        let text = if is_note(path) {
            let Ok(b) = fs::read(&full) else {
                self.refresh();
                return;
            };
            Some(text_of(b))
        } else {
            None
        };
        let mut f = folder_of(path);
        while !f.is_empty() {
            self.folders.insert(f.into());
            f = folder_of(f);
        }
        let known = self.files.insert(path.into(), File { path: path.into(), time, size: m.len(), stamp }).is_some();
        let was = self.notes.contains_key(path);
        if let Some(t) = text {
            self.notes.insert(path.into(), Arc::new(Note::read(path, time, t)));
        }
        match is_note(path) {
            true if known && was => self.relink(path),
            false if known => {}
            _ => self.arrived(path),
        }
    }
    /// Ticks a to-do off, or not after all. False if it isn't there any more.
    pub fn tick(&mut self, todo: &Todo, done: bool) -> io::Result<bool> {
        self.edit(&todo.path, |text| {
            let mut lines: Vec<String> = text.split('\n').map(|l| l.into()).collect();
            let fits = |l: &String| {
                TASK.captures(l.trim_end_matches('\r'))
                    .is_some_and(|c| plain(&c[4]) == todo.text && (c[2].chars().next().is_some_and(open_mark)) == done)
            };
            let at = if lines.get(todo.line).is_some_and(fits) { todo.line } else { lines.iter().position(fits)? }; // it may have moved
            let (from, len) = {
                let c = TASK.captures(lines[at].trim_end_matches('\r'))?;
                let m = c.get(2)?;
                (m.start(), m.len())
            };
            lines[at].replace_range(from..from + len, if done { "x" } else { " " });
            Some(lines.join("\n"))
        })
    }
    /// Rewrites a to-do. An empty text takes it away.
    #[cfg(test)]
    pub fn rewrite(&mut self, todo: &Todo, new: &str) -> io::Result<bool> {
        self.edit(&todo.path, |text| {
            let mut lines: Vec<String> = text.split('\n').map(|l| l.into()).collect();
            let fits = |l: &String| TASK.captures(l.trim_end_matches('\r')).is_some_and(|c| plain(&c[4]) == todo.text);
            let at = if lines.get(todo.line).is_some_and(fits) { todo.line } else { lines.iter().position(fits)? };
            if new.trim().is_empty() {
                lines.remove(at);
            } else {
                let end = if lines[at].ends_with('\r') { "\r" } else { "" };
                let from = TASK.captures(lines[at].trim_end_matches('\r'))?.get(4)?.start();
                lines[at] = format!("{}{}{end}", &lines[at][..from], new.trim());
            }
            Some(lines.join("\n"))
        })
    }
    /// Sets a property of a note, or takes it away.
    #[cfg(test)]
    pub fn set_prop(&mut self, path: &str, name: &str, value: Option<&str>) -> io::Result<bool> {
        self.edit(path, |t| Some(with_prop(t, name, value)))
    }
}
/// Does a piece of work for many things on several processors at once, and puts the results in the same order. least: how many are worth
/// another one.
pub(crate) fn in_parts<T: Sync, U: Send>(all: &[T], least: usize, work: impl Fn(&[T]) -> Vec<U> + Sync) -> Vec<U> {
    let most = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let n = (all.len() / least).within(1, most);
    if n == 1 {
        return work(all);
    }
    let work = &work;
    std::thread::scope(|s| {
        let l: Vec<_> = all.chunks(all.len().div_ceil(n)).map(|c| s.spawn(move || work(c))).collect();
        l.into_iter().flat_map(|t| t.join().unwrap()).collect()
    })
}
/// The ones closest to the top come first.
fn nearest_first(l: &mut [String]) {
    l.sort_by(|a, b| (a.matches('/').count(), a.len()).cmp(&(b.matches('/').count(), b.len())).then_with(|| a.cmp(b)));
}
/// What a link says, without its brackets, its heading and the words shown for it.
fn link_name(link: &str) -> Option<String> {
    let l = link.trim().trim_start_matches('!').trim_start_matches("[[").trim_end_matches("]]");
    let l = l.split(['|', '#']).next()?.trim().replace('\\', "/");
    let l = l.trim_start_matches('/');
    (!l.is_empty()).then(|| l.to_string())
}
fn is_note(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() > 3 && b[b.len() - 3..].eq_ignore_ascii_case(b".md") && b[b.len() - 4] != b'/'
}
/// A file's text, without the mark some programs put in front.
fn text_of(b: Vec<u8>) -> String {
    let t = String::from_utf8(b).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    if t.starts_with('\u{feff}') { t.trim_start_matches('\u{feff}').to_string() } else { t }
}
fn by_due(t: &Todo) -> i64 {
    t.due.map_or(i64::MAX, |d| d.at)
}
fn join(folder: &str, link: &str) -> String {
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for p in link.split('/') {
        match p {
            "." | "" => {}
            ".." => {
                parts.pop();
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}
pub fn site_of(url: &str) -> String {
    url.split("://").nth(1).unwrap_or("").split(['/', '?', '#']).next().unwrap_or("").trim_start_matches("www.").to_lowercase()
}
pub fn type_name(ext: &str) -> String {
    match ext {
        "pdf" => "PDF",
        "canvas" => "Board",
        "blend" => "Blender file",
        "psd" | "psb" => "Photoshop file",
        "ai" => "Illustrator file",
        "indd" => "InDesign file",
        "docx" | "doc" => "Word file",
        "pptx" | "ppt" => "PowerPoint",
        "xlsx" | "xls" => "Excel file",
        "html" | "htm" => "Web page",
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => "Sound",
        "mp4" | "mov" | "mkv" | "webm" => "Video",
        "exe" | "lnk" => "Program",
        "zip" | "7z" | "rar" => "Archive",
        "txt" => "Text",
        "" => "File",
        e => return e.to_uppercase(),
    }
    .into()
}

/* ---------- Searching ---------- */

pub fn word_start(text: &str, w: &str) -> bool {
    text.match_indices(w).any(|(i, _)| i == 0 || !text[..i].ends_with(|c: char| c.is_alphanumeric()))
}
/// How well a word fits a name, from 0 to 1.
pub fn rate(name: &str, w: &str) -> f32 {
    if name == w {
        1.2
    } else if name.starts_with(w) {
        1.0
    } else if word_start(name, w) {
        0.85
    } else if w.len() > 1 && name.contains(w) {
        0.55
    } else if w.chars().count() > 3 && name.split(|c: char| !c.is_alphanumeric()).any(|x| near(x, w)) {
        0.4
    } else {
        0.0
    }
}
/// Whether two words are the same but for a typing mistake: one for every four letters, two at most. The first may still be growing.
fn near(word: &str, typed: &str) -> bool {
    if word.chars().next() != typed.chars().next() || word.len() < typed.chars().count().saturating_sub(2) {
        return false;
    }
    let (a, b): (Vec<char>, Vec<char>) = (word.chars().collect(), typed.chars().collect());
    let allowed = if b.len() >= 8 { 2 } else { 1 };
    if a.len() + allowed < b.len() || a.is_empty() {
        return false;
    }
    let mut rows = vec![(0..=b.len()).collect::<Vec<usize>>()];
    let mut best = usize::MAX;
    for i in 1..=a.len().min(b.len() + allowed) {
        let mut row = vec![i];
        for j in 1..=b.len() {
            let mut v = (rows[i - 1][j] + 1).min(row[j - 1] + 1).min(rows[i - 1][j - 1] + (a[i - 1] != b[j - 1]) as usize);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(rows[i - 2][j - 2] + 1);
            }
            row.push(v);
        }
        if i + allowed >= b.len() {
            best = best.min(row[b.len()]);
        }
        rows.push(row);
    }
    best <= allowed && a[0] == b[0] || best == 0
}

/* ---------- Writing into notes ---------- */

pattern!(NEXTHEAD, r"^#+\s");
pattern!(BOX, r"^\s*[-*+](\s+\[ \])?\s*$");
/// Puts a line at the end of a note. In a list it joins the list, otherwise it gets some space above it.
pub fn add_to_end(text: &str, line: &str, list: bool) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let body = text.trim_end();
    let tail = body.lines().rev().take_while(|l| !l.trim().is_empty()).any(|l| LIST.is_match(l));
    let in_list = list && tail;
    if body.is_empty() {
        return format!("{text}{line}{nl}");
    }
    format!("{body}{nl}{}{line}{nl}", if in_list { "" } else { nl })
}
/// Puts a line at the end of the list under a heading. Returns nothing if there's no such heading.
pub fn add_to_list(text: &str, line: &str, heading: impl Fn(&str) -> bool) -> Option<String> {
    let nl = if text.contains("\r\n") { "\r" } else { "" };
    let mut lines: Vec<String> = text.split('\n').map(|l| l.into()).collect();
    let head = lines.iter().position(|l| heading(l.trim()))?;
    let mut at = head + 1;
    while at < lines.len() && !NEXTHEAD.is_match(&lines[at]) {
        at += 1;
    }
    while at > head + 1 && lines[at - 1].trim().is_empty() {
        at -= 1;
    }
    if BOX.is_match(lines[at - 1].trim_end_matches('\r')) {
        lines[at - 1] = format!("{line}{nl}");
        return Some(lines.join("\n"));
    } // an empty box from the template
    if at == head + 1 || !LIST.is_match(&lines[at - 1]) {
        lines.insert(at, nl.into());
        at += 1;
    } // a list needs an empty line above it
    lines.insert(at, format!("{line}{nl}"));
    if lines.get(at + 1).is_some_and(|l| NEXTHEAD.is_match(l)) {
        lines.insert(at + 1, nl.into());
    }
    if at + 1 == lines.len() {
        lines.push(String::new());
    }
    Some(lines.join("\n"))
}
fn quoted(v: &str) -> String {
    if v.is_empty()
        || v.starts_with(['[', '{', '"', '\'', '#', '&', '*', '!', '|', '>', '%', '@', '`', '-', '?', ' '])
        || v.contains(": ")
        || v.contains(" #")
        || v.ends_with([':', ' '])
        || matches!(v.to_lowercase().as_str(), "true" | "false" | "yes" | "no" | "null")
    {
        format!("\"{}\"", v.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        v.into()
    }
}
/// A note's text with a property set, changed or taken away. Everything else stays as it is.
pub fn with_prop(text: &str, name: &str, value: Option<&str>) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<&str> = text.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let new = value.map(|v| format!("{name}: {}", quoted(v)));
    let end = if lines[0].trim_end() == "---" { lines[1..].iter().position(|l| l.trim_end() == "---").map(|i| i + 1) } else { None };
    let Some(end) = end else {
        return match new {
            Some(n) => format!(
                "---{nl}{n}{nl}---{nl}{}{text}",
                if text.starts_with('\n') || text.starts_with('\r') || text.is_empty() { "" } else { nl }
            ),
            None => text.into(),
        };
    };
    let at = (1..end)
        .find(|&i| lines[i].split_once(':').is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(name) && !lines[i].starts_with(' ')));
    let keep;
    match (at, &new) {
        (Some(i), _) => {
            let mut till = i + 1;
            while till < end && (lines[till].starts_with([' ', '\t']) || lines[till].starts_with("- ")) {
                till += 1;
            }
            match &new {
                Some(n) => {
                    keep = n.clone();
                    lines.splice(i..till, [&keep[..]]);
                }
                None => {
                    lines.drain(i..till);
                    if lines[1].trim_end() == "---" {
                        lines.drain(0..2);
                        if lines.first().is_some_and(|l| l.is_empty()) {
                            lines.remove(0);
                        }
                    }
                }
            }
        }
        (None, Some(n)) => {
            keep = n.clone();
            lines.insert(end, &keep);
        }
        _ => return text.into(),
    }
    lines.join(nl)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn world() -> (PathBuf, Vault) {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let root = std::env::temp_dir().join(format!(
            "bowerbird-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&root);
        for (p, t) in [
            ("World/World.md", "---\nmap: \"[[Files/World/map.png]]\"\n---\n# World\n\n## Next steps\n\n- [ ]\n"),
            (
                "World/Places/Frostgate.md",
                "---\ntype: place\nregion: The North\npin: 20, 40.5\n---\n# Frostgate\n\nA port of **ice**, see [[Ana Reed|Ana]].\n\n## Look\nWhite walls.\n\n## Secrets\n-\n",
            ),
            (
                "World/Characters/Ana Reed.md",
                "---\ntype: character\nhome: \"[[Frostgate]]\"\ncover: none\n---\n![[face.png]]\nA smuggler.\n",
            ),
            ("School/School.md", "# School\n\nTwo exams: Drawing (Thu 21 Jan 2027) and Printing (22 Jan 2027, 14:00).\n"),
            (
                "School/Drawing.md",
                "**Goal:** Draw better.\r\n\r\n## To-dos\r\n\r\n- [ ] Essay, due 15 Jan\r\n- [x] Old one\r\n  - [ ] Study for the Colour exam due 20 Jan\r\n```\n- [ ] not this\n```\n",
            ),
            ("Projects/Projects.md", "# Projects\n"),
            ("Projects/Poster.md", "See `C:\\Work\\poster.psd` and [the site](https://www.example.com/a%20b/). Folder: `Files/Poster/`\n"),
            ("Inbox.md", "- a thought\n- [ ] Call mum\n"),
            ("Files/Poster/first.pdf", "x"),
            ("Files/World/map.png", "x"),
            ("Files/face.png", "x"),
            (".obsidian/x.md", "[[Frostgate]]"),
            ("Templates/Place.md", "- [ ] nothing"),
        ] {
            let f = root.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, t).unwrap();
        }
        let v = Vault::load(&root, ["World", "Projects", "School", "Gone"].map(String::from).to_vec(), root.join(".history"));
        (root, v)
    }
    const NOW: i64 = 1798106400; // 24 December 2026, 10:00
    /// Adding files one by one leads to the same links as reading the whole folder again.
    #[test]
    fn a_new_file_is_found_without_reading_everything_again() {
        let (root, mut v) = world();
        for (p, t) in [
            ("World/Places/Harbour.md", "See [[Frostgate]], [[later]], ![[Shot.PNG]] and [[Files/World/Shot.png|it]].\n"),
            ("Files/World/Shot.png", "x"),
            ("Files/Shot.png", "x"),
            ("Later.md", "Back to [[Harbour#Top]].\n"),
            ("World/Places/later.md", "The nearer one.\n"),
            ("Files/A b/face.png", "x"),
            ("Odd.MD", "[[face.png]]\n"),
            ("Files/Poster/notes.txt", "x"),
        ] {
            v.create(p, t.as_bytes()).unwrap();
            let (names, out, back) = (v.names.clone(), v.out.clone(), v.back.clone());
            let (files, folders) = (v.files.keys().cloned().collect::<Vec<_>>(), v.folders.clone());
            v.connect();
            assert_eq!(names, v.names, "names after {p}");
            assert_eq!(out, v.out, "links after {p}");
            assert_eq!(back, v.back, "links back after {p}");
            assert!(!v.refresh(), "the folder isn't as it was thought to be after {p}");
            assert_eq!(files, v.files.keys().cloned().collect::<Vec<_>>());
            assert_eq!(folders, v.folders);
        }
        assert_eq!(v.linked("shot.png", "Inbox.md").as_deref(), Some("Files/Shot.png"));
        let _ = fs::remove_dir_all(root);
    }
    #[test]
    fn reads() {
        let (root, v) = world();
        assert_eq!(crate::base::iso(NOW), "2026-12-24");
        assert_eq!(v.section_list(), ["World", "Projects", "School"]);
        assert_eq!(v.notes.len(), 9);
        assert_eq!(v.kind_of("World/Places/Frostgate.md").unwrap().one, "Place");
        assert_eq!(v.pin_of("World/Places/Frostgate.md"), Some((20.0, 40.5)));
        assert_eq!(v.summary_of("World/Places/Frostgate.md"), "A port of ice, see Ana.");
        assert_eq!(v.summary_of("School/Drawing.md"), "Draw better.");
        assert_eq!(v.cover_of("World/Characters/Ana Reed.md"), None);
        assert_eq!(v.map_picture().as_deref(), Some("Files/World/map.png"));
        let f = v.facts_of("World/Characters/Ana Reed.md");
        assert_eq!((f.len(), f[0].name.as_str(), f[0].note.as_deref()), (1, "Home", Some("World/Places/Frostgate.md")));
        assert_eq!(v.related_to("World/Places/Frostgate.md"), ["World/Characters/Ana Reed.md"]);
        assert_eq!(v.links_to("World/Places/Frostgate.md").len(), 1);
        let c = v.chapters_in("World/Places/Frostgate.md");
        assert_eq!((c.len(), c[0].title.as_str(), c[0].empty, c[1].empty), (2, "Look", false, true));
        let t = v.all_todos(NOW);
        assert_eq!(t.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(), ["Essay", "Study for the Colour exam", "Call mum"]);
        assert_eq!((v.notes["School/Drawing.md"].open(), v.notes["School/Drawing.md"].done()), (2, 1));
        let e = v.exams(NOW);
        assert_eq!(
            e.iter().map(|e| (e.title.as_str(), iso(e.due.at), e.due.timed)).collect::<Vec<_>>(),
            [("Colour", "2027-01-20".into(), false), ("Drawing", "2027-01-21".into(), false), ("Printing", "2027-01-22".into(), true)]
        );
        let b = v.belongings_of("Projects/Poster.md");
        assert_eq!(
            b.iter().map(|b| (b.title.as_str(), b.about.as_str())).collect::<Vec<_>>(),
            [("The site", "example.com"), ("poster.psd", "Photoshop file"), ("Poster", "Folder"), ("first", "PDF")]
        );
        fs::remove_dir_all(root).unwrap();
    }
    /// Random numbers that are the same every time.
    struct Dice(u64);
    impl Dice {
        fn roll(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as usize % n
        }
        fn pick<'x>(&mut self, l: &[&'x str]) -> &'x str {
            l[self.roll(l.len())]
        }
    }
    /// Reading by hand finds what the patterns find, in half a million odd lines.
    #[test]
    fn reads_like_the_patterns() {
        let bits = [
            "[", "]", "(", ")", "[[", "]]", "](", "!", "<", ">", "#", "##", "-", "*", "+", "1.", "23)", " ", "  ", "\t", "x", "a b", "é",
            "://", "%20", "|", "[ ]", "[x] ", "- [ ] ", "\u{a0}", "\r", ".",
        ];
        let head = regex_lite::Regex::new(r"^(#{1,6})\s+(.*?)(?:\s+#+)?\s*$").unwrap();
        let mut d = Dice(77);
        for _ in 0..500_000 {
            let l: String = (0..d.roll(9) + 1).map(|_| d.pick(&bits)).collect();
            assert_eq!(heading_in(&l).map(|h| (h.0, h.1.to_string())), head.captures(&l).map(|c| (c[1].len(), c[2].to_string())), "{l:?}");
            assert_eq!(listed_in(&l).is_some(), LIST.is_match(&l), "{l:?}");
            if let Some(rest) = listed_in(&l) {
                assert_eq!(
                    task_in(rest).map(|t| (t.0, t.1.to_string())),
                    TASK.captures(&l).map(|c| (c[2].chars().next().unwrap(), c[4].to_string())),
                    "{l:?}"
                );
            }
            let mut a = vec![];
            wiki_links(&l, |s, t| a.push((s, t.to_string())));
            assert_eq!(a, WIKILINK.captures_iter(&l).map(|c| (&c[1] == "!", c[2].to_string())).collect::<Vec<_>>(), "{l:?}");
            let mut a = vec![];
            other_links(&l, |s, t| a.push((s, t.to_string())));
            assert_eq!(a, MDLINK.captures_iter(&l).map(|c| (&c[1] == "!", c[2].to_string())).collect::<Vec<_>>(), "{l:?}");
        }
    }
    /// How links were followed before, one possible place after the other.
    fn linked_slowly(v: &Vault, link: &str, from: &str) -> Option<String> {
        let l = link.trim().trim_start_matches('!').trim_start_matches("[[").trim_end_matches("]]");
        let l = l.split(['|', '#']).next()?.trim().replace('\\', "/");
        let l = l.trim_start_matches('/');
        if l.is_empty() {
            return None;
        }
        for p in [l.to_string(), format!("{l}.md"), join(folder_of(from), l), join(folder_of(from), &format!("{l}.md"))] {
            if v.files.contains_key(&p) {
                return Some(p);
            }
        }
        let near = v.names.get(&last(l).to_lowercase())?;
        let tail = format!("/{}", l.to_lowercase());
        let fits = |p: &&String| {
            !l.contains('/') || {
                let p = format!("/{}", p.to_lowercase());
                p.ends_with(&tail) || p.ends_with(&format!("{tail}.md"))
            }
        };
        near.iter().filter(fits).find(|p| folder_of(p) == folder_of(from)).or_else(|| near.iter().find(fits)).cloned()
    }
    fn search_slowly(v: &Vault, query: &str, now: i64) -> Vec<Found> {
        let words: Vec<String> = fold(query).split_whitespace().map(|s| s.to_string()).collect();
        if words.is_empty() {
            return vec![];
        }
        let mut out = vec![];
        for n in v.notes.values().filter(|n| !n.path.starts_with("Templates/")) {
            let name = fold(&n.name);
            let facts = fold(
                &n.props
                    .iter()
                    .filter(|p| !["cover", "logo", "song", "map", "pin"].contains(&p.0.to_lowercase().as_str()))
                    .flat_map(|p| p.1.iter())
                    .cloned()
                    .collect::<Vec<_>>()
                    .join(" "),
            );
            let (mut score, mut missing) = (0.0f32, vec![]);
            for w in &words {
                let s = rate(&name, w);
                if s > 0.0 {
                    score += s * 10.0
                } else if word_start(&facts, w) {
                    score += 3.0
                } else {
                    missing.push(w)
                }
            }
            let mut best: Option<(f32, usize, String)> = None;
            let mut seen = vec![false; missing.len()];
            if score > 0.0 && missing.is_empty() {
                score += 5.0;
            }
            for (i, l) in n.lines().enumerate().skip(n.body) {
                if l.trim().is_empty() {
                    continue;
                }
                let f = fold(l);
                let mut s = 0.0;
                let mut all = true;
                for w in &words {
                    if f.contains(w.as_str()) {
                        s += if word_start(&f, w) { 1.0 } else { 0.6 }
                    } else {
                        all = false;
                    }
                }
                for (k, w) in missing.iter().enumerate() {
                    if !seen[k] && f.contains(w.as_str()) {
                        seen[k] = true;
                    }
                }
                if s > 0.0 {
                    if all {
                        s += 2.0;
                    }
                    if l.starts_with('#') {
                        s *= 1.7;
                    }
                    if best.as_ref().is_none_or(|b| s > b.0) {
                        best = Some((s, i, line_text(l)));
                    }
                }
            }
            for (k, w) in missing.iter().enumerate() {
                if !seen[k] && w.chars().count() > 3 {
                    let hit =
                        n.lines().enumerate().skip(n.body).find(|(_, l)| fold(l).split(|c: char| !c.is_alphanumeric()).any(|x| near(x, w)));
                    if let Some((i, l)) = hit {
                        seen[k] = true;
                        if best.is_none() {
                            best = Some((0.3, i, line_text(l)));
                        }
                    }
                }
            }
            if seen.iter().any(|s| !s) {
                continue;
            }
            if let Some(b) = &best {
                score += b.0;
            }
            if score <= 0.0 {
                continue;
            }
            score *= 1.0 + 0.25 / (1.0 + (now - n.time).max(0) as f32 / (30 * DAY) as f32);
            if v.section_of(&n.path).is_none() {
                score *= 0.8;
            }
            let by_name = missing.is_empty();
            out.push(Found {
                path: n.path.clone(),
                line: best.as_ref().filter(|_| !by_name).map(|b| b.1),
                text: if by_name { v.why(&n.path, &words) } else { best.map_or(String::new(), |b| b.2) },
                score,
            });
        }
        out.sort_by(|a, b| b.score.total_cmp(&a.score));
        out.truncate(40);
        out
    }
    /// A folder of 400 notes that refer to each other in every way there is.
    #[test]
    fn finds_what_it_found_before() {
        let root = std::env::temp_dir().join(format!("bowerbird-many-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let mut d = Dice(5);
        let folders = ["World/Places", "World/Characters", "Projects", "Projects/Old", "School", "Notes", ""];
        let words = ["Frost", "gate", "harbour", "Tower", "Élan", "smuggler", "ice", "bell", "Of", "the", "deep", "due 15 Jan", "exam"];
        let name = |d: &mut Dice| format!("{} {}", d.pick(&words), d.pick(&words));
        let path = |d: &mut Dice| {
            let f = d.pick(&folders);
            let n = name(d);
            if f.is_empty() { format!("{n}.md") } else { format!("{f}/{n}.md") }
        };
        let write = |d: &mut Dice| {
            let mut t = String::new();
            if d.roll(2) == 0 {
                t += &format!("---\ntype: place\nhome: \"[[{}]]\"\n---\n", name(d));
            }
            for _ in 0..d.roll(12) + 1 {
                t += &match d.roll(8) {
                    0 => format!("## {}\n", name(d)),
                    1 => format!("- [{}] {} {}\n", d.pick(&[" ", "x"]), name(d), name(d)),
                    2 => format!("See [[{}]] and [[{}|it]].\n", name(d), path(d).trim_end_matches(".md")),
                    3 => format!("[here]({}) ![[{}]]\n", path(d).replace(' ', "%20"), name(d).to_uppercase()),
                    4 => format!("[[../{}]] [[{}#Look]]\n", path(d), name(d)),
                    _ => format!("{} {} {}, {}.\n", name(d), name(d), name(d), name(d)),
                };
            }
            t
        };
        for s in ["World", "Projects", "School"] {
            fs::create_dir_all(root.join(s)).unwrap();
            fs::write(root.join(index_path(s)), "- [ ] one\n").unwrap();
        }
        for _ in 0..400 {
            let f = root.join(path(&mut d));
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, write(&mut d)).unwrap();
        }
        let mut v = Vault::load(&root, ["World", "Projects", "School"].map(String::from).to_vec(), PathBuf::new());
        assert!(v.notes.len() > 250);
        let same_links = |v: &Vault| {
            for n in v.notes.values() {
                for l in n.links.iter().chain(&n.embeds) {
                    assert_eq!(v.linked(l, &n.path), linked_slowly(v, l, &n.path), "{l} in {}", n.path);
                }
            }
            let mut w = v.clone();
            w.connect();
            assert_eq!(v.out, w.out);
            assert_eq!(v.back, w.back);
        };
        same_links(&v);
        for q in ["frost", "f", "the", "harbour tower", "zzqqy", "smugler", "elan of", "bel", "forst gaet", "exam jan", "harbor"] {
            let (a, b) = (v.search(q, NOW), search_slowly(&v, q, NOW));
            let show = |l: &[Found]| l.iter().map(|f| format!("{} {:?} {} {}", f.path, f.line, f.text, f.score)).collect::<Vec<_>>();
            assert_eq!(show(&a), show(&b), "{q}");
        }
        // One note after the other changes, some appear and some go.
        for i in 0..60 {
            let p = if i % 5 == 4 {
                path(&mut d)
            } else {
                let l: Vec<&String> = v.notes.keys().collect();
                l[d.roll(l.len())].clone()
            };
            let t = write(&mut d);
            if v.has(&p) {
                v.edit(&p, |_| Some(t)).unwrap();
            } else {
                v.create(&p, t.as_bytes()).unwrap();
            }
            if i % 7 == 0 {
                let l: Vec<&String> = v.notes.keys().collect();
                let p = l[d.roll(l.len())].clone();
                fs::remove_file(v.full(&p)).unwrap();
                assert!(v.refresh());
                assert!(!v.has(&p));
            }
            if i % 6 == 0 {
                same_links(&v);
            }
            // Another program changes one, right after this one wrote it, and it stays just as long.
            let p = {
                let l: Vec<&String> = v.notes.keys().collect();
                l[d.roll(l.len())].clone()
            };
            let t = v.notes[&p].text.clone();
            let turned: String = t
                .chars()
                .map(|c| match c {
                    'x' => ' ',
                    ' ' => 'x',
                    'F' => 'T',
                    'T' => 'F',
                    c => c,
                })
                .collect();
            fs::write(v.full(&p), &turned).unwrap();
            assert_eq!(v.refresh(), turned != t);
            assert_eq!(v.notes[&p].text, turned);
            if i % 6 == 3 {
                same_links(&v);
            }
        }
        same_links(&v);
        for l in ["World", "Projects", "School"] {
            let from = format!("{l}/");
            assert_eq!(v.notes_in(l), v.notes.keys().filter(|p| p.starts_with(&from) && **p != index_path(l)).cloned().collect::<Vec<_>>());
        }
        for p in v.notes.keys() {
            let s = v.section_list().into_iter().filter(|s| p.starts_with(&format!("{s}/"))).max_by_key(|s| s.len());
            assert_eq!(v.section_of(p), s);
            assert_eq!(v.is_index(p), s.is_some_and(|s| *p == index_path(&s)));
        }
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn finds() {
        let (root, v) = world();
        let top = |q: &str| v.search(q, NOW).first().map(|f| v.notes[&f.path].name.clone());
        assert_eq!(top("frost").as_deref(), Some("Frostgate"));
        assert_eq!(top("forstgate").as_deref(), Some("Frostgate"));
        assert_eq!(top("smugler").as_deref(), Some("Ana Reed"));
        assert_eq!(top("white wall").as_deref(), Some("Frostgate"));
        assert_eq!(top("ana").as_deref(), Some("Ana Reed"));
        assert_eq!(top("zebra"), None);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn changes() {
        let (root, mut v) = world();
        let t = v.all_todos(NOW);
        let read = |p: &str| fs::read_to_string(root.join(p)).unwrap();
        assert!(v.tick(&t[0], true).unwrap());
        assert!(read("School/Drawing.md").contains("- [x] Essay, due 15 Jan\r\n- [x] Old"));
        assert_eq!(v.all_todos(NOW).len(), 2);
        assert!(v.tick(&t[0], false).unwrap());
        assert!(!v.tick(&t[0], false).unwrap());
        assert_eq!(v.versions("School/Drawing.md").len(), 2);
        assert!(v.rewrite(&t[1], "Study colour, due 19 Jan").unwrap());
        assert!(read("School/Drawing.md").contains("  - [ ] Study colour, due 19 Jan\r\n```"));
        assert!(v.rewrite(&t[2], "").unwrap());
        assert_eq!(read("Inbox.md"), "- a thought\n");
        v.set_prop("World/Places/Frostgate.md", "region", Some("The South: hot")).unwrap();
        assert!(read("World/Places/Frostgate.md").contains("region: \"The South: hot\"\npin"));
        v.set_prop("Inbox.md", "cover", Some("[[a.png]]")).unwrap();
        assert_eq!(read("Inbox.md"), "---\ncover: \"[[a.png]]\"\n---\n\n- a thought\n");
        v.set_prop("Inbox.md", "cover", None).unwrap();
        assert_eq!(read("Inbox.md"), "- a thought\n");
        v.create("World/Items/Bell.md", b"new").unwrap();
        assert!(v.has("World/Items/Bell.md") && v.create("World/Items/Bell.md", b"again").is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn adds() {
        assert_eq!(add_to_end("- a\n- b\n", "- c", true), "- a\n- b\n- c\n");
        assert_eq!(add_to_end("Text", "- c", true), "Text\n\n- c\n");
        assert_eq!(add_to_end("", "- c", true), "- c\n");
        let h = |l: &str| l.starts_with('#') && l.contains("steps");
        assert_eq!(
            add_to_list("# A\n\n## Next steps\n\n- [ ]\n\n## B\n", "- [ ] x", h).unwrap(),
            "# A\n\n## Next steps\n\n- [ ] x\n\n## B\n"
        );
        assert_eq!(add_to_list("## Next steps\n## B", "- [ ] x", h).unwrap(), "## Next steps\n\n- [ ] x\n\n## B");
        assert_eq!(add_to_list("## Next steps\n\n- [ ] a", "- [ ] x", h).unwrap(), "## Next steps\n\n- [ ] a\n- [ ] x\n");
        assert!(add_to_list("nothing", "x", h).is_none());
    }
}
