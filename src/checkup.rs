//! A check-up of your notes: links that lead nowhere, pictures that aren't there, names that exist twice, notes with nothing in them, dates
//! that don't exist and to-dos from long ago. Each one comes with a button that puts it right.
use crate::{
    app::*,
    base::*,
    boxes::*,
    change::natural_short,
    gfx::*,
    pages::{Body, page_key},
    sounds::Sound,
    ui::*,
    vault::*,
};
use std::{
    collections::{HashMap, HashSet},
    path::Path,
    rc::Rc,
};

/// What can be wrong, in the order it's shown.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum What {
    Links,
    Pictures,
    Unwritten,
    Twice,
    Empty,
    Dates,
    Past,
    Unused,
}
/// Its name, its icon, and what it says when all is well.
const CHECKS: [(What, &str, &str, &str); 8] = [
    (What::Links, "Links", "link-2", "Every link leads somewhere"),
    (What::Pictures, "Pictures and files", "image", "Every picture is where it should be"),
    (What::Unwritten, "Not written yet", "file-plus", "No name is still waiting for its note"),
    (What::Twice, "Names", "files", "Every name exists only once"),
    (What::Empty, "Empty notes", "file", "Every note has something in it"),
    (What::Dates, "Dates", "calendar", "Every date exists"),
    (What::Past, "Old to-dos", "hourglass", "No to-do is over a month late"),
    (What::Unused, "Files without a note", "folder-open", "Every file belongs to a note"),
];
fn check_of(w: What) -> &'static (What, &'static str, &'static str, &'static str) {
    CHECKS.iter().find(|c| c.0 == w).unwrap()
}
/// A to-do that's this many days late probably isn't wanted any more.
const LONG_AGO: i64 = 30;

/// One thing that isn't right.
#[derive(Clone, Debug)]
pub struct Finding {
    pub what: What,
    /// The note it's in, or the file it's about.
    pub path: String,
    pub line: Option<usize>,
    /// What stands there: the name in the link, the date.
    pub word: String,
    /// The heading a link asks for, if only that is missing.
    pub head: Option<String>,
    /// What was probably meant, or the other one of two.
    pub near: Option<String>,
    /// So alike that it must be a slip of the pen.
    pub sure: bool,
    /// All the notes it's in.
    pub all: Vec<String>,
    pub size: u64,
    pub todo: Option<Todo>,
}
impl Finding {
    fn new(what: What, path: &str, word: &str) -> Finding {
        Finding {
            what,
            path: path.into(),
            line: None,
            word: word.into(),
            head: None,
            near: None,
            sure: false,
            all: vec![path.into()],
            size: 0,
            todo: None,
        }
    }
    /// To remember that it's fine like this.
    pub fn key(&self) -> String {
        let place = if self.what == What::Unwritten { "" } else { &self.path };
        format!("{:?}|{place}|{}{}", self.what, self.word, self.head.as_deref().unwrap_or(""))
    }
    /// The app can put this one right by itself.
    pub fn simple(&self) -> bool {
        self.sure && self.near.is_some() && matches!(self.what, What::Links | What::Pictures)
    }
}
/// What a check-up found, and how much it looked at.
#[derive(Default, Debug)]
pub struct Report {
    pub found: Vec<Finding>,
    pub links: usize,
    pub pictures: usize,
    pub notes: usize,
}

/* ---------- Links in a text ---------- */

/// A link the way it stands in a text.
pub struct Link<'a> {
    wiki: bool,
    /// "!" in front: what it leads to is shown there.
    shown: bool,
    pub name: String,
    /// "#Trade", or nothing.
    head: &'a str,
    /// The words that are shown instead of the name.
    words: &'a str,
}
impl Link<'_> {
    /// The same link to something else.
    fn to(&self, name: &str, path: &str, head: &str) -> String {
        let bang = if self.shown { "!" } else { "" };
        if self.wiki {
            let words = if self.words.is_empty() { String::new() } else { format!("|{}", self.words) };
            format!("{bang}[[{name}{head}{words}]]")
        } else {
            format!("{bang}[{}]({}{})", self.words, path.replace(' ', "%20"), head.replace(' ', "%20"))
        }
    }
    /// Only its words.
    fn without(&self) -> String {
        if self.shown {
            String::new()
        } else if self.words.is_empty() {
            last(&self.name).trim_end_matches(".md").to_string()
        } else {
            self.words.to_string()
        }
    }
}
/// Goes through the links of a text. `change` says what should stand there instead, or nothing to leave it as it is.
pub fn relinked(text: &str, mut change: impl FnMut(&Link) -> Option<String>) -> String {
    crate::pattern!(WIKI, r"(!?)\[\[([^\]|#]*)(#[^\]|]*)?(?:\|([^\]]*))?\]\]");
    crate::pattern!(MARK, r"(!?)\[([^\]\[]*)\]\(<?([^)>#]*)(#[^)>]*)?>?\)");
    let part = |m: &regex_lite::Captures, i: usize| m.get(i).map_or("", |x| x.as_str()).to_string();
    let one = WIKI.replace_all(text, |m: &regex_lite::Captures| {
        let (head, words) = (part(m, 3), part(m, 4));
        let l = Link { wiki: true, shown: !part(m, 1).is_empty(), name: part(m, 2).trim().into(), head: &head, words: &words };
        change(&l).unwrap_or_else(|| m[0].to_string())
    });
    MARK.replace_all(&one, |m: &regex_lite::Captures| {
        let (words, head) = (part(m, 2), decode(&part(m, 4)));
        let l = Link { wiki: false, shown: !part(m, 1).is_empty(), name: decode(part(m, 3).trim()), head: &head, words: &words };
        change(&l).unwrap_or_else(|| m[0].to_string())
    })
    .into_owned()
}

/* ---------- Looking ---------- */

/// Notes that aren't looked at: templates, finished files, and what's written for AI apps.
fn skipped(p: &str) -> bool {
    p.starts_with("Templates/") || p.starts_with("Files/") || matches!(p, "AGENTS.md" | "CLAUDE.md" | "GEMINI.md")
}
/// "https:", "mailto:", "obsidian:" and so on. "C:/" is a drive.
fn is_address(l: &str) -> bool {
    l.split_once(':')
        .is_some_and(|(a, b)| a.len() > 1 && !b.starts_with(' ') && a.chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)))
}
/// A line without what only looks like a link: examples in code marks, and comments.
fn plain_line(l: &str) -> std::borrow::Cow<'_, str> {
    crate::pattern!(ASIDE, r"`[^`]*`|%%.*?%%|<!--.*?-->");
    if l.contains(['`', '%', '<']) { ASIDE.replace_all(l, "") } else { l.into() }
}
/// "map.png", but not "Mr. Smith" or "Version 1.2".
fn is_file(l: &str) -> bool {
    let e = ext(l);
    (2..=5).contains(&e.len()) && e != "md" && e.chars().all(|c| c.is_ascii_alphanumeric()) && e.chars().any(|c| c.is_ascii_alphabetic())
}
/// A note without a word in it: only headings, empty lists and places to write something.
fn is_empty(n: &Note) -> bool {
    crate::pattern!(LABEL, r"\*\*[^*]+:\*\*|\*\*[^*]+\*\*:|^\s*(?:[-*+]|\d+[.)])\s+(?:\[.\])?");
    const OWN: [&str; 9] = ["tags", "aliases", "created", "date", "type", "kind", "cssclasses", "status", "template"];
    if !n.embeds.is_empty() || !n.links.is_empty() {
        return false;
    }
    if n.props.iter().any(|(k, v)| !OWN.contains(&k.to_lowercase().as_str()) && v.iter().any(|x| !x.trim().is_empty())) {
        return false;
    }
    let mut letters = 0;
    for l in n.lines().skip(n.body) {
        let t = l.trim();
        if t.starts_with("```") || t.contains("://") {
            return false;
        }
        if t.starts_with('#') {
            continue;
        }
        letters += LABEL.replace_all(t, "").chars().filter(|c| c.is_alphanumeric()).count();
        if letters > 2 {
            return false;
        }
    }
    true
}
/// How many letters are different between two names, if it's no more than `most`.
fn apart(a: &str, b: &str, most: usize) -> Option<usize> {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > most {
        return None;
    }
    // Two letters the wrong way round count as one slip.
    let mut before: Vec<usize> = vec![0; b.len() + 1];
    let mut last: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut now = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let same = a[i - 1] == b[j - 1];
            now[j] = (last[j - 1] + !same as usize).min(last[j] + 1).min(now[j - 1] + 1);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                now[j] = now[j].min(before[j - 2] + 1);
            }
        }
        before = std::mem::replace(&mut last, now);
    }
    (last[b.len()] <= most).then_some(last[b.len()])
}
/// The name without "The" and without its accents.
fn core(name: &str) -> String {
    let f = fold(name);
    f.strip_prefix("the ").map_or(f.clone(), String::from).trim().to_string()
}
/// The one that was probably meant, and whether that's nearly certain.
fn nearest<'a>(word: &str, all: impl Iterator<Item = &'a (String, String)>) -> Option<(String, bool)> {
    let w = core(word);
    let n = w.chars().count();
    if n < 3 {
        return None;
    }
    let most = if n < 5 { 1 } else { (n / 5).within(1, 3) };
    let mut best: Option<(usize, &str)> = None;
    for (name, path) in all {
        // Part of a longer name, such as "Frostgate" for "Frostgate Harbour", is worth asking but not certain.
        let part = n > 3 && (name.starts_with(&format!("{w} ")) || w.starts_with(&format!("{name} ")) && name.chars().count() > 3);
        let d = match apart(&w, name, most) {
            Some(d) => d,
            None if part => 20,
            None => continue,
        };
        if best.is_none_or(|b| d < b.0) {
            best = Some((d, path));
        }
    }
    best.map(|(d, p)| (p.to_string(), d < 20))
}

/// Goes through the notes a few at a time, so that nothing ever has to wait for it.
pub struct Scan {
    paths: Vec<String>,
    at: usize,
    /// The names of all notes and of all other files, made simple.
    notes: Vec<(String, String)>,
    files: Vec<(String, String)>,
    used: HashSet<String>,
    unwritten: HashMap<String, usize>,
    out: Report,
}
impl Scan {
    pub fn begin(v: &Vault) -> Scan {
        let paths: Vec<String> = v.notes.keys().filter(|p| !skipped(p)).cloned().collect();
        let notes = paths.iter().map(|p| (core(stem(p)), p.clone())).collect();
        let files = v.files.keys().filter(|p| !p.ends_with(".md")).map(|p| (core(stem(p)), p.clone())).collect();
        Scan { paths, at: 0, notes, files, used: HashSet::new(), unwritten: HashMap::new(), out: Report::default() }
    }
    /// How far it has come, from 0 to 1.
    pub fn far(&self) -> f32 {
        if self.paths.is_empty() { 1.0 } else { self.at as f32 / self.paths.len() as f32 }
    }
    /// Goes on for about so many seconds. Returns whether it's through.
    pub fn go(&mut self, v: &Vault, now: i64, secs: f64) -> bool {
        let start = std::time::Instant::now();
        while self.at < self.paths.len() {
            if let Some(n) = v.note(&self.paths[self.at]).cloned() {
                self.look(v, &n, now);
            }
            self.at += 1;
            if self.at.is_multiple_of(8) && start.elapsed().as_secs_f64() > secs {
                return false;
            }
        }
        true
    }
    pub fn whole(v: &Vault, now: i64) -> Report {
        let mut s = Scan::begin(v);
        s.go(v, now, f64::MAX);
        s.end(v)
    }
    fn look(&mut self, v: &Vault, n: &Note, now: i64) {
        self.out.notes += 1;
        let mut seen: HashSet<&str> = HashSet::new();
        for (l, shown) in n.links.iter().map(|l| (l, false)).chain(n.embeds.iter().map(|l| (l, true))) {
            if seen.insert(l) {
                self.link(v, n, l, shown);
            }
        }
        if n.path != "Inbox.md" && !v.is_index(&n.path) && is_empty(n) {
            self.out.found.push(Finding::new(What::Empty, &n.path, ""));
        }
        for t in v.todos_in(&n.path, now) {
            if t.done {
                continue;
            }
            if let Some(w) = wrong_due(&t.text, now) {
                self.out.found.push(Finding { line: Some(t.line), todo: Some(t.clone()), ..Finding::new(What::Dates, &n.path, &w) });
            } else if t.due.is_some_and(|d| now - d.at > LONG_AGO * DAY) {
                self.out.found.push(Finding { line: Some(t.line), todo: Some(t.clone()), ..Finding::new(What::Past, &n.path, &t.text) });
            }
        }
    }
    fn link(&mut self, v: &Vault, n: &Note, raw: &str, shown: bool) {
        let raw = raw.trim();
        let cut = raw.find(['|', '#']).unwrap_or(raw.len());
        let (name, rest) = (raw[..cut].trim(), &raw[cut..]);
        let head =
            rest.strip_prefix('#').map(|h| h.split('|').next().unwrap_or("").trim()).filter(|h| !h.is_empty() && !h.starts_with('^'));
        if is_address(name) || name.starts_with("\\\\") {
            return;
        }
        // On which line it stands, and whether it's only an example in code marks.
        let line = |word: &str| {
            let ways = [format!("[[{word}"), format!("]({}", word.replace(' ', "%20")), format!("](<{word}")];
            let has = |l: &str| ways.iter().any(|w| l.contains(w.as_str()));
            let at = n.lines().position(|l| has(l) && has(&plain_line(l)));
            (at, at.is_none() && n.lines().any(has))
        };
        // Only the part of a note that a link asks for can be missing, too.
        let headless = |to: &Note, h: &str| {
            let want: Vec<String> = h.split('#').map(fold).collect();
            !want.iter().all(|h| to.heads.iter().any(|x| fold(&x.text).trim() == h.trim()))
        };
        if name.is_empty() {
            if let Some(h) = head
                && headless(n, h)
            {
                self.out.found.push(Finding { line: line(raw).0, head: Some(h.into()), ..Finding::new(What::Links, &n.path, "") });
            }
            return;
        }
        if shown || is_file(name) {
            self.out.pictures += 1;
        } else {
            self.out.links += 1;
        }
        if let Some(to) = v.linked(name, &n.path) {
            if let Some(h) = head
                && let Some(t) = v.note(&to)
                && headless(t, h)
            {
                let heads: Vec<(String, String)> = t.heads.iter().map(|x| (core(&x.text), x.text.clone())).collect();
                let near = nearest(h, heads.iter());
                self.out.found.push(Finding {
                    line: line(name).0,
                    head: Some(h.into()),
                    sure: near.as_ref().is_some_and(|x| x.1),
                    near: near.map(|x| x.0),
                    ..Finding::new(What::Links, &n.path, name)
                });
            }
            self.used.insert(to);
            return;
        }
        let (at, example) = line(name);
        if example {
            return;
        }
        // A folder, or something that isn't a note: settings, a file beside them.
        let clean = name.trim_end_matches('/');
        let there = |p: &Path| p.exists();
        if v.has_folder(clean) || there(&v.full(clean)) || there(&v.full(&format!("{}/{clean}", folder_of(&n.path)))) {
            return;
        }
        let file = is_file(name);
        let near = if file { nearest(stem(name), self.files.iter()) } else { nearest(stem(name), self.notes.iter()) };
        // The same name, only a different kind of picture.
        let near = near.filter(|x| !file || is_picture(name) == is_picture(&x.0));
        let what = match () {
            _ if file || shown => What::Pictures,
            _ if near.is_some() || name.contains('/') => What::Links,
            _ => What::Unwritten,
        };
        if what == What::Unwritten {
            if let Some(i) = self.unwritten.get(&fold(name)) {
                let f = &mut self.out.found[*i];
                if !f.all.contains(&n.path) {
                    f.all.push(n.path.clone());
                }
                return;
            }
            self.unwritten.insert(fold(name), self.out.found.len());
        }
        self.out.found.push(Finding {
            line: at,
            sure: near.as_ref().is_some_and(|x| x.1),
            near: near.map(|x| x.0),
            ..Finding::new(what, &n.path, name)
        });
    }
    /// What only shows once all notes were looked at.
    pub fn end(mut self, v: &Vault) -> Report {
        let mut names: HashMap<String, Vec<&String>> = HashMap::new();
        for p in &self.paths {
            names.entry(fold(stem(p))).or_default().push(p);
        }
        let mut twice: Vec<&Vec<&String>> =
            names.iter().filter(|x| x.1.len() > 1 && x.0.chars().any(char::is_alphabetic)).map(|x| x.1).collect();
        twice.sort();
        for l in twice {
            let mut f = Finding::new(What::Twice, l[1], stem(l[0]));
            f.near = Some(l[0].clone());
            f.all = l.iter().map(|p| p.to_string()).collect();
            self.out.found.push(f);
        }
        // Boards and tables name their files in a text of their own.
        let mut said = String::new();
        for p in v.files.keys().filter(|p| matches!(ext(p).as_str(), "canvas" | "base")) {
            said += &std::fs::read_to_string(v.full(p)).unwrap_or_default();
        }
        for n in v.notes.values().filter(|n| skipped(&n.path)) {
            for l in n.links.iter().chain(&n.embeds) {
                self.used.extend(v.linked(l, &n.path));
            }
        }
        let folders: HashSet<String> = v.notes.keys().map(|p| p.trim_end_matches(".md").to_string()).collect();
        let belongs = |p: &str| {
            let mut f = folder_of(p);
            while !f.is_empty() {
                if folders.contains(f) || f.starts_with("Files/") && v.named(last(f)) {
                    return true;
                }
                f = folder_of(f);
            }
            false
        };
        let mut unused: Vec<&File> = v
            .files
            .values()
            .filter(|f| !matches!(ext(&f.path).as_str(), "md" | "canvas" | "base") && !f.path.starts_with("Templates/"))
            .filter(|f| !self.used.contains(&f.path) && !belongs(&f.path) && !said.contains(last(&f.path)))
            .collect();
        unused.sort_by_key(|f| std::cmp::Reverse(f.size));
        for f in unused.into_iter().take(60) {
            self.out.found.push(Finding { size: f.size, ..Finding::new(What::Unused, &f.path, "") });
        }
        self.out.found.sort_by_key(|f| f.what as usize);
        self.out
    }
}

/* ---------- Putting it right ---------- */

/// The last check-up, and the state of the notes it's about.
#[derive(Default)]
pub struct Checked {
    pub report: Option<Rc<Report>>,
    of: Option<u64>,
}
impl App {
    pub fn open_checkup(&mut self) {
        self.s.add("checkup");
        self.page(Checkup::default());
    }
    /// What's still to look at.
    pub fn to_check(&self) -> Vec<Finding> {
        let Some(r) = &self.check.report else { return vec![] };
        r.found.iter().filter(|f| !self.s.fine.contains(&f.key())).cloned().collect()
    }
    /// "5 things", or that all is well. It only looks again when a note has changed.
    pub fn check_said(&mut self) -> Option<String> {
        if self.check.of != Some(self.edits) && self.v.notes.len() < 800 {
            self.check = Checked { report: Some(Rc::new(Scan::whole(&self.v, self.now))), of: Some(self.edits) };
        }
        self.check.report.as_ref()?;
        let n = self.to_check().len();
        Some(if n == 0 { "All in order".into() } else { amount(n, "thing") })
    }
    /// How a note is written in a link: its name, or its whole path if there are two of that name.
    fn link_name(&self, path: &str) -> String {
        let name = if path.ends_with(".md") { stem(path) } else { last(path) };
        let twice =
            self.v.files.keys().filter(|p| if path.ends_with(".md") { stem(p) == name && p.ends_with(".md") } else { last(p) == name });
        if twice.count() > 1 { path.trim_end_matches(".md").to_string() } else { name.to_string() }
    }
    /// Lets the links of a finding lead somewhere else. Nothing: takes them away and leaves their words.
    fn lead_to(&mut self, f: &Finding, to: Option<&str>) -> bool {
        let since = self.undos.len();
        let named = to.map(|p| (self.link_name(p), p.to_string()));
        let mut any = false;
        for p in f.all.clone() {
            let (word, named) = (f.word.clone(), named.clone());
            any |= self.change(&p, "", move |t| {
                let new = relinked(t, |l| {
                    (l.name == word).then(|| match &named {
                        Some((name, path)) => l.to(name, path, l.head),
                        None => l.without(),
                    })
                });
                (new != t).then_some(new)
            });
        }
        let what = last(&f.word).to_string();
        self.as_one(since, if to.is_some() { format!("“{what}” is as it was.") } else { format!("The link to “{what}” is back.") });
        any
    }
    /// Only the heading in a link is wrong.
    fn lead_to_head(&mut self, f: &Finding, head: Option<&str>) -> bool {
        let (word, old, new) = (f.word.clone(), f.head.clone().unwrap_or_default(), head.map(|h| format!("#{h}")).unwrap_or_default());
        self.change(&f.path, &format!("The link to “{old}” is as it was."), move |t| {
            let n = relinked(t, |l| {
                let same = l.name == word && l.head.trim_start_matches('#').trim() == old;
                same.then(|| if l.name.is_empty() && new.is_empty() { l.without() } else { l.to(&l.name, &l.name, &new) })
            });
            (n != t).then_some(n)
        })
    }
    fn put_right_said(&mut self, ok: bool, said: String) {
        if ok {
            self.sound(Sound::Saved);
            self.toasts.take_back();
            self.toasts.with("circle-check", said, act(|a| a.undo()));
        } else {
            self.sound(Sound::End);
        }
    }
    /// Does what its button says.
    fn put_right(&mut self, f: &Finding) {
        match (f.what, &f.near) {
            (What::Links, Some(h)) if f.head.is_some() => {
                let ok = self.lead_to_head(f, Some(h));
                self.put_right_said(ok, format!("The link leads to “{h}” now. Ctrl+Z undoes it."));
            }
            (What::Links, None) if f.head.is_some() => {
                let ok = self.lead_to_head(f, None);
                self.put_right_said(ok, "The link leads to the whole note now. Ctrl+Z undoes it.".into());
            }
            (What::Links | What::Pictures, Some(to)) => {
                let ok = self.lead_to(f, Some(to));
                let name = if f.what == What::Links { stem(to) } else { last(to) }.to_string();
                self.put_right_said(ok, format!("It's {name} now. Ctrl+Z undoes it."));
            }
            (What::Links, None) => self.choose_for(f),
            (What::Pictures, None) => self.choose_for(f),
            (What::Unwritten, _) => self.missing_note(&f.word, &f.path),
            (What::Twice, _) => self.rename(&f.path),
            (What::Empty, _) => self.write_at(&f.path, usize::MAX),
            (What::Dates, _) => {
                if let Some(t) = &f.todo {
                    self.change_todo(t);
                }
            }
            (What::Past, _) => {
                if let Some(t) = &f.todo {
                    self.due_on(t, self.now.div_euclid(DAY));
                }
            }
            (What::Unused, _) => {
                let p = self.v.full(&f.path);
                self.os.reveal(&p);
            }
        }
    }
    /// You say where the link should lead.
    fn choose_for(&mut self, f: &Finding) {
        let g = f.clone();
        if f.what == What::Pictures && is_picture(&f.word) {
            let folder = format!("Files/{}", stem(&f.path));
            return self.picture_box(&format!("What should be there instead of {}?", last(&f.word)), &folder, None, move |a, p| {
                if let Some(p) = p {
                    let ok = a.lead_to(&g, Some(p));
                    a.put_right_said(ok, format!("It's {} now. Ctrl+Z undoes it.", last(p)));
                }
            });
        }
        let mut list: Vec<String> = self.v.notes.keys().filter(|p| !skipped(p) && !f.all.contains(p)).cloned().collect();
        list.sort_by_key(|p| fold(stem(p)));
        self.note_box(&format!("Where should “{}” lead?", last(&f.word)), list, None, move |a, p| {
            let ok = a.lead_to(&g, Some(p));
            a.put_right_said(ok, format!("It leads to {} now. Ctrl+Z undoes it.", stem(p)));
        });
    }
    /// It's fine like this: it isn't shown again.
    fn leave_it(&mut self, f: &Finding) {
        let key = f.key();
        self.s.fine.push(key.clone());
        self.s.dirty = true;
        self.sound(Sound::Tick);
        self.undo_with("It's on the list again.".into(), move |a| {
            a.s.fine.retain(|k| *k != key);
            a.s.dirty = true;
            true
        });
        self.toasts.take_back();
        self.toasts.with("circle-check", "It won't be shown again. Ctrl+Z undoes it.", act(|a| a.undo()));
    }
    /// All that's only a slip of the pen, in one go.
    fn put_all_right(&mut self) {
        let l: Vec<Finding> = self.to_check().into_iter().filter(Finding::simple).collect();
        let since = self.undos.len();
        let mut n = 0;
        for f in &l {
            let near = f.near.as_deref();
            n += if f.head.is_some() { self.lead_to_head(f, near) } else { self.lead_to(f, near) } as usize;
        }
        self.as_one(since, format!("{} as before.", if n == 1 { "One link is".into() } else { format!("{n} links are") }));
        self.put_right_said(n > 0, format!("{} put right. Ctrl+Z undoes it.", amount(n, "link")));
    }
    fn finding_menu(&mut self, f: &Finding) {
        let at = self.options_place(false);
        let name = if f.word.is_empty() || f.what == What::Past { stem(&f.path) } else { last(&f.word) };
        let mut o = Options::new(&natural_short(name, 40), at);
        let g = Rc::new(f.clone());
        let on = |f: &'static dyn Fn(&mut App, &Finding)| {
            let g = g.clone();
            move |a: &mut App| f(a, &g)
        };
        let b = button_of(f);
        o.add(b.1, b.0, on(&|a, f| a.put_right(f)));
        let linked = matches!(f.what, What::Links | What::Pictures | What::Unwritten) && f.head.is_none();
        if linked && b.0 != "Choose…" {
            o.add("search", "Choose something else…", on(&|a, f| a.choose_for(f)));
        }
        if f.what == What::Links && f.head.is_none() && !f.word.contains('/') {
            o.add("file-plus", "Write this note…", on(&|a, f| a.missing_note(&f.word, &f.path)));
        }
        if linked {
            o.add(
                "x",
                if f.what == What::Pictures { "Take it out" } else { "Take the link away" },
                on(&|a, f| {
                    let ok = a.lead_to(f, None);
                    a.put_right_said(ok, "The link is gone, its words are still there. Ctrl+Z undoes it.".into());
                }),
            );
        }
        if let Some(t) = &f.todo {
            let (x, y) = (t.clone(), t.clone());
            o.add("check", "It's done", move |a| a.tick(&x));
            o.add("trash-2", "Delete it", move |a| {
                a.rewrite_todo(&y, None);
            });
        }
        if f.what == What::Empty {
            o.add("trash-2", "Delete the note…", on(&|a, f| a.delete_note(&f.path)));
        }
        o.gap();
        if f.what == What::Unused {
            o.add("file-text", "Open it", on(&|a, f| a.show_file(&f.path)));
        } else {
            for p in f.all.iter().take(4) {
                let (q, line) = (p.clone(), f.line.filter(|_| *p == f.path));
                o.add("file-text", &format!("Open {}", natural_short(stem(p), 34)), move |a| a.open_note(&q, line));
            }
        }
        o.add("eye", "It's fine like this", on(&|a, f| a.leave_it(f)));
        self.open(o);
    }
}
/// What the button of a finding says, and its icon.
fn button_of(f: &Finding) -> (&'static str, &'static str) {
    match f.what {
        What::Links if f.head.is_some() && f.near.is_none() => ("Link to all of it", "link-2"),
        What::Links | What::Pictures if f.near.is_some() => ("Put it right", "wand-sparkles"),
        What::Links | What::Pictures => ("Choose…", "search"),
        What::Unwritten => ("Write it…", "file-plus"),
        What::Twice => ("Rename…", "pencil"),
        What::Empty => ("Write in it", "pencil"),
        What::Dates => ("Change it…", "calendar"),
        What::Past => ("Do it today", "calendar-check"),
        What::Unused => ("Show it", "folder-open"),
    }
}
/// What's wrong, and where, in words.
fn said(f: &Finding, now: i64) -> (String, String) {
    let short = |t: &str, n: usize| natural_short(t, n);
    let name = |p: &str| stem(p).to_string();
    let line = f.line.map_or(String::new(), |l| format!(", line {}", l + 1));
    let here = format!("In {}{line}.", name(&f.path));
    match f.what {
        What::Links if f.head.is_some() => {
            let h = short(f.head.as_deref().unwrap_or(""), 40);
            let who = if f.word.is_empty() { name(&f.path) } else { last(&f.word).to_string() };
            let near = f.near.as_ref().map_or(String::new(), |n| format!(" It has “{}”.", short(n, 40)));
            (format!("{who} has no part called “{h}”"), here + &near)
        }
        What::Links => {
            let near = f.near.as_ref().map_or(String::new(), |n| format!(" You probably mean {}.", name(n)));
            (format!("“{}” leads nowhere", short(last(&f.word), 50)), here + &near)
        }
        What::Pictures => {
            let near = f.near.as_ref().map_or(String::new(), |n| format!(" There is a {}.", last(n)));
            (format!("{} isn't there", short(last(&f.word), 50)), here + &near)
        }
        What::Unwritten => {
            let l: Vec<String> = f.all.iter().take(3).map(|p| name(p)).collect();
            let more = if f.all.len() > 3 { format!(" and {} more", f.all.len() - 3) } else { String::new() };
            (format!("{} isn't written yet", short(&f.word, 50)), format!("Linked in {}{more}.", l.join(", ")))
        }
        What::Twice => {
            let l: Vec<String> =
                f.all.iter().map(|p| folder_of(p)).map(|p| if p.is_empty() { "your vault".into() } else { p.into() }).collect();
            (
                format!("{} notes are called {}", f.all.len(), short(&f.word, 50)),
                format!("In {}. A link only finds one of them.", l.join(" and in ")),
            )
        }
        What::Empty => (
            format!("{} has nothing in it yet", short(&name(&f.path), 50)),
            match folder_of(&f.path) {
                "" => "In your vault.".into(),
                p => format!("In {p}."),
            },
        ),
        What::Dates => {
            let t = f.todo.as_ref().map_or(String::new(), |t| short(&t.text, 60));
            (format!("“{}” doesn't exist", f.word), format!("{t} · {}", name(&f.path)))
        }
        What::Past => {
            let t = f.todo.as_ref();
            let late = t.and_then(|t| t.due).map_or(String::new(), |d| capital(&countdown(d, now).0));
            (t.map_or(String::new(), |t| short(&t.label, 70)), format!("{late} · {}", name(&f.path)))
        }
        What::Unused => (short(last(&f.path), 50), {
            let at = folder_of(&f.path);
            format!("{} · {}", crate::settings::megabytes(f.size), if at.is_empty() { "In your vault" } else { at })
        }),
    }
}

/* ---------- The page ---------- */

const AGAIN: u32 = 1;
const RIGHT: u32 = 2;
const ALL: u32 = 10;
const FIX: u32 = 1000;
/// The looking around takes at least this long, so you can see what's looked at.
const SHOW: f32 = 1.1;

#[derive(Default)]
pub struct Checkup {
    begun: bool,
    /// When it began to look, and what's still looking.
    since: f64,
    scan: Option<Scan>,
    done: bool,
    list: Vec<Finding>,
    /// What the list was made from: the report, and how much of it was fine with you.
    of: Option<(Rc<Report>, usize)>,
    only: Option<What>,
    body: Body,
}
fn row_key(f: &Finding) -> u64 {
    id(("check row", f.key()))
}
fn line_key(i: usize) -> u64 {
    id(("check line", i))
}
impl Checkup {
    fn look(&mut self, a: &mut App) {
        self.scan = Some(Scan::begin(&a.v));
        self.since = a.t;
        self.done = false;
        self.only = None;
    }
    fn fill(&mut self, a: &App) {
        self.list = a.to_check();
        self.of = a.check.report.clone().map(|r| (r, a.s.fine.len()));
        if self.only.is_some_and(|w| !self.list.iter().any(|f| f.what == w)) {
            self.only = None;
        }
    }
    fn shown(&self) -> Vec<Finding> {
        self.list.iter().filter(|f| self.only.is_none_or(|w| f.what == w)).cloned().collect()
    }
    fn on(&self, a: &App) -> Option<Finding> {
        self.list.iter().find(|f| row_key(f) == a.ui.focus).cloned()
    }
    /// The checks at the left: what's fine has a tick, the others say how many.
    fn draw_checks(&mut self, a: &mut App, b: R, far: f32) {
        let u = a.u;
        let d = a.m(118.0, 190.0).min(b.h * 0.34);
        let (cx, cy) = (b.x + d / 2.0 + 4.0 * u, b.y + d / 2.0 + 6.0 * u);
        let n = self.list.len();
        let good = rgba(140, 230, 165, 1.0);
        let looking = far < 1.0;
        let width = a.m(8.0, 13.0);
        a.g.ring(cx, cy, d / 2.0 - width / 2.0, width, white(0.10));
        let whole = a.check.report.as_ref().map_or(1, |r| (r.links + r.pictures + r.notes).max(1));
        let part = if looking { far } else { 1.0 - (n as f32 / whole as f32).within(0.0, 1.0) };
        let part = a.ui.ease(id("check ring"), part, if looking { 0.12 } else { 0.5 });
        a.g.arc(cx, cy, d / 2.0 - width / 2.0, part, width, if !looking && n == 0 { good } else { accent(0.95) });
        if !looking && n == 0 {
            let s = d * 0.42;
            let k = a.ui.ease_from(id("check all well"), 0.0, 1.0, 0.35);
            a.g.icon("check", cx - s / 2.0, cy - s / 2.0, s, 2.6, [good[0], good[1], good[2], k]);
        } else {
            let t = if looking { format!("{:.0}%", far * 100.0) } else { n.to_string() };
            let w = a.g.words(&t, font(d * if t.len() > 2 { 0.26 } else { 0.36 }).weight(700).digits(), d);
            a.g.say(&w, cx - w.w / 2.0, cy - w.h / 2.0, white(1.0));
        }
        let tx = b.x + d + 26.0 * u;
        let room = b.right() - tx;
        let (title, about) = if looking {
            ("Looking…".to_string(), "Through every note, link and picture.".to_string())
        } else {
            let r = a.check.report.clone().unwrap_or_default();
            let t = match n {
                0 => "All in order".to_string(),
                1 => "One thing to look at".into(),
                _ => format!("{n} things to look at"),
            };
            (t, format!("{}, {} and {} looked at.", amount(r.notes, "note"), amount(r.links, "link"), amount(r.pictures, "picture")))
        };
        let t = a.g.words(&title, font(a.m(17.0, 25.0)).weight(700).lines(2), room);
        let q = a.g.words(&about, font(a.m(12.5, 16.0)).lines(3), room);
        let ty = cy - (t.h + 5.0 * u + q.h) / 2.0;
        a.g.say(&t, tx, ty, white(1.0));
        a.g.say(&q, tx, ty + t.h + 5.0 * u, QUIET);
        let mut y = b.y + d + 28.0 * u;
        let h = a.m(38.0, 54.0).min((b.bottom() - y) / CHECKS.len() as f32 - 3.0 * u);
        for (i, (what, name, icon, well)) in CHECKS.iter().enumerate() {
            let key = line_key(i);
            let q = r(b.x, y, b.w, h);
            y += h + 3.0 * u;
            let n = self.list.iter().filter(|f| f.what == *what).count();
            // One after the other says what it found.
            let known = !looking || far > (i + 1) as f32 / (CHECKS.len() + 1) as f32;
            let k = a.ui.ease(key ^ 9, known as u8 as f32, 0.2);
            let on = self.only == Some(*what);
            if n > 0 && !looking {
                a.ui.row = 10 + i as u32;
                a.ui.put(&a.g, key, q, Act::Tell(ALL + i as u32));
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            if on || hot > 0.0 {
                a.g.block(q, 12.0 * u, white(if on { 0.14 } else { 0.09 * hot }));
            }
            let s = a.m(17.0, 24.0);
            let size = a.m(13.5, 18.0);
            a.g.icon(icon, q.x + 12.0 * u, q.cy() - s / 2.0, s, 2.0, white(0.45 + 0.45 * k));
            let said = if n == 0 && known { well } else { name };
            let pw = a.m(34.0, 48.0);
            let t = a.g.words(said, font(size).weight(if n > 0 { 600 } else { 400 }), q.w - s - 34.0 * u - pw);
            a.g.say(&t, q.x + s + 26.0 * u, q.cy() - t.h / 2.0, white((if n > 0 { 1.0 } else { 0.62 }) * (0.5 + 0.5 * k)));
            if k > 0.01 {
                if n == 0 {
                    let c = a.m(16.0, 23.0);
                    a.g.icon("check", q.right() - 12.0 * u - c, q.cy() - c / 2.0, c, 2.6, [good[0], good[1], good[2], k]);
                } else {
                    let t = a.g.words(&n.to_string(), font(size * 0.92).weight(700).digits(), 80.0 * u);
                    let ph = size * 1.62;
                    let pw = (t.w + 16.0 * u).max(ph);
                    let p = r(q.right() - 10.0 * u - pw, q.cy() - ph / 2.0, pw, ph);
                    a.g.block(p, ph / 2.0, [SOON[0], SOON[1], SOON[2], 0.92 * k]);
                    a.g.say(&t, p.cx() - t.w / 2.0, p.cy() - t.h / 2.0, INK);
                }
            }
            a.ring(key, q, 12.0 * u);
        }
    }
}
impl View for Checkup {
    fn name(&self) -> &'static str {
        "checkup"
    }
    fn state(&self) -> String {
        self.list.iter().map(|f| format!("{:?} {} {} {:?} {:?}", f.what, f.path, f.word, f.head, f.near)).collect::<Vec<_>>().join(" | ")
    }
    fn changed(&mut self, a: &mut App) {
        if self.done {
            a.check = Checked { report: Some(Rc::new(Scan::whole(&a.v, a.now))), of: Some(a.edits) };
            self.fill(a);
        } else {
            self.look(a);
        }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        if let Some(f) = self.on(a) {
            l.push((Cap::Open, button_of(&f).0.trim_end_matches('…')));
            l.push((Cap::Tick, "It's fine like this"));
            l.push((Cap::Options, "Options"));
        } else if (0..CHECKS.len()).any(|i| line_key(i) == a.ui.focus) {
            l.push((Cap::Open, "Only these"));
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            self.look(a);
            a.ui.want = Some(id("page back"));
        }
        // It looks a little in every picture, and never faster than you can follow.
        let mut far = 1.0;
        if !self.done {
            let through = match &mut self.scan {
                Some(s) => s.go(&a.v, a.now, 0.004),
                None => true,
            };
            let k = a.ui.since(self.since, 0.1, SHOW);
            far = self.scan.as_ref().map_or(1.0, Scan::far).min(k);
            a.ui.moving = true;
            if through && k >= 1.0 {
                if let Some(s) = self.scan.take() {
                    a.check = Checked { report: Some(Rc::new(s.end(&a.v))), of: Some(a.edits) };
                }
                self.done = true;
                self.fill(a);
                if self.list.is_empty() {
                    a.s.add("in order");
                    a.check_trophies();
                }
                a.sound(if self.list.is_empty() { Sound::Trophy } else { Sound::Popup });
                if a.ui.focus == id("page back")
                    && let Some(f) = self.list.first()
                {
                    a.ui.want = Some(row_key(f));
                }
            }
        } else if !self.of.as_ref().is_some_and(|(r, n)| *n == a.s.fine.len() && a.check.report.as_ref().is_some_and(|x| Rc::ptr_eq(x, r)))
        {
            self.fill(a);
        }
        let simple = self.list.iter().filter(|f| f.simple()).count();
        let mut buttons = vec![];
        if simple > 1 {
            buttons.push((Some("wand-sparkles"), format!("Put {simple} right"), Act::Tell(RIGHT)));
        }
        buttons.push((Some("rotate-ccw"), "Look again".to_string(), Act::Tell(AGAIN)));
        let y = a.page_head("Check-up", "", buttons);
        a.ui.fallback = self.shown().first().map_or(id("page back"), row_key);
        let two = w > 900.0 * a.dpi;
        let lw = if two { a.m(330.0, 480.0) } else { 0.0 };
        if two {
            self.draw_checks(a, r(edge, y, lw, h - y - 54.0 * u), far);
        }
        let x = if two { edge + lw + 44.0 * u } else { edge };
        let wide = (w - edge - x).min(1100.0 * u);
        let list = self.shown();
        if !self.done {
            if !two {
                a.g.text("Looking through your notes…", x, y + 8.0 * u, font(a.m(15.0, 20.0)), wide, QUIET);
            }
            a.draw_hints(&self.hints(a));
            return;
        }
        if list.is_empty() {
            let k = a.ui.ease_from(id("check well said"), 0.0, 1.0, 0.4);
            let t = a.g.words("Your notes are in order", font(a.m(24.0, 38.0)).weight(700).lines(2), wide);
            let q = a.g.words(
                "Every link leads somewhere, every picture is there and nothing is long overdue. This page checks again each time you open it.",
                font(a.m(15.0, 20.0)).lines(4),
                wide.min(620.0 * u),
            );
            let ty = y + (h - y - t.h - q.h) * 0.3 + (1.0 - k) * 14.0 * u;
            a.g.say(&t, x, ty, white(k));
            a.g.say(&q, x, ty + t.h + 10.0 * u, white(0.7 * k));
            a.draw_hints(&self.hints(a));
            return;
        }
        let rh = a.m(64.0, 90.0);
        let head = a.m(32.0, 46.0);
        let gap = 8.0 * u;
        let heads = (0..list.len()).filter(|i| *i == 0 || list[i - 1].what != list[*i].what).count();
        let all = list.len() as f32 * (rh + gap) + heads as f32 * head + 110.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let mut cy = 0.0;
        for (i, f) in list.iter().enumerate() {
            let key = row_key(f);
            if i == 0 || list[i - 1].what != f.what {
                a.g.text(check_of(f.what).1, x + 4.0 * u, y + cy - at + head * 0.22, font(a.m(13.0, 17.0)).weight(600), wide, QUIET);
                cy += head;
            }
            // What's left moves up into the free place.
            let ry = a.ui.ease(key ^ 0x71, cy, 0.3);
            let b = r(x, y + ry - at, wide, rh);
            self.body.at(key, cy, cy + rh);
            cy += rh + gap;
            a.ui.row = 10 + i as u32;
            {
                let g = Rc::new(f.clone());
                let s = a.ui.put(&a.g, key, b, Act::Tell(FIX + i as u32));
                s.alt = act(move |a| a.finding_menu(&g));
                s.first = true;
            }
            if b.bottom() < y - 20.0 * u || b.y > h {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.card_glass(b, hot, 14.0 * u);
            let d = rh * 0.56;
            let ix = b.x + 14.0 * u;
            a.g.dot(ix + d / 2.0, b.cy(), d / 2.0, white(0.10 + 0.06 * hot));
            let s = d * 0.5;
            a.g.icon(check_of(f.what).2, ix + (d - s) / 2.0, b.cy() - s / 2.0, s, 2.0, white(0.95));
            let ts = a.m(14.5, 19.0);
            let (label, icon) = button_of(f);
            let bh = a.m(32.0, 42.0);
            let bw = a.g.wide(label, font(15.5 * a.px()).weight(500)) + bh * 1.75;
            let tx = ix + d + 16.0 * u;
            let room = b.right() - bw - 32.0 * u - tx;
            let (title, about) = said(f, a.now);
            let t = a.g.words(&title, font(ts).weight(600), room);
            let q = a.g.words(&about, font(ts * 0.82), room);
            let ty = b.cy() - (t.h + q.h + 2.0 * u) / 2.0;
            a.g.say(&t, tx, ty, white(1.0));
            a.g.say(&q, tx, ty + t.h + 2.0 * u, QUIET);
            let fix = id(("check fix", i));
            a.small(fix, r(b.right() - bw - 14.0 * u, b.cy() - bh / 2.0, bw, bh), label, Some(icon), false, Act::Tell(FIX + i as u32));
            if let Some(s) = a.ui.spot_mut(fix) {
                s.mouse_only = true;
            }
            a.ring(key, b, 14.0 * u);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            AGAIN => {
                self.look(a);
                a.sound(Sound::Choose);
                a.ui.want = Some(id("page back"));
            }
            RIGHT => a.put_all_right(),
            FIX.. => {
                if let Some(f) = self.shown().get((n - FIX) as usize) {
                    a.put_right(f);
                }
            }
            ALL.. => {
                let Some(c) = CHECKS.get((n - ALL) as usize) else { return };
                self.only = if self.only == Some(c.0) { None } else { Some(c.0) };
                self.body.scroll.to = 0.0;
                a.sound(Sound::Choose);
            }
            _ => {}
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0 * a.u);
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, true)
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let line = (0..CHECKS.len()).find(|i| line_key(*i) == a.ui.focus);
        if p.plain() && !p.again {
            match p.key {
                Key::Char('x') => {
                    if let Some(f) = self.on(a) {
                        // The next one takes its place.
                        let l = self.shown();
                        let i = l.iter().position(|x| x.key() == f.key()).unwrap_or(0);
                        let next = l.get(i + 1).or_else(|| i.checked_sub(1).and_then(|i| l.get(i))).map(row_key);
                        a.leave_it(&f);
                        a.ui.want = Some(next.unwrap_or(id("page back")));
                        return true;
                    }
                }
                // From the list to the checks and back.
                Key::Left if self.on(a).is_some() => {
                    let what = self.on(a).map(|f| f.what);
                    if let Some(i) = CHECKS.iter().position(|c| Some(c.0) == what)
                        && a.ui.spot(line_key(i)).is_some()
                    {
                        a.ui.set(line_key(i));
                        a.sound(Sound::Move);
                        return true;
                    }
                }
                Key::Right if line.is_some() => {
                    let what = line.map(|i| CHECKS[i].0);
                    let l = self.shown();
                    if let Some(f) = l.iter().find(|f| Some(f.what) == what).or(l.first()) {
                        a.ui.set(row_key(f));
                        a.sound(Sound::Move);
                        return true;
                    }
                }
                _ => {}
            }
        }
        page_key(a, &mut self.body, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_change_and_the_rest_stays() {
        let t = "See [[Frostgat]], [[Frostgat|the port]], ![[Frostgat#Trade|300]] and [her](Frostgat). Not [[Frostgate]] or [x](https://a.b/Frostgat).";
        let new = relinked(t, |l| (l.name == "Frostgat").then(|| l.to("Frostgate Harbour", "World/Frostgate Harbour.md", l.head)));
        assert_eq!(
            new,
            "See [[Frostgate Harbour]], [[Frostgate Harbour|the port]], ![[Frostgate Harbour#Trade|300]] and \
             [her](World/Frostgate%20Harbour.md). Not [[Frostgate]] or [x](https://a.b/Frostgat)."
        );
        let gone = relinked(t, |l| (l.name == "Frostgat").then(|| l.without()));
        assert_eq!(gone, "See Frostgat, the port,  and her. Not [[Frostgate]] or [x](https://a.b/Frostgat).");
        assert_eq!(relinked("- [ ] Draw (soon) [[A]] ()", |_| None), "- [ ] Draw (soon) [[A]] ()");
        assert_eq!(relinked("[a](My%20map.png)", |l| (l.name == "My map.png").then(|| "yes".into())), "yes");
    }
    #[test]
    fn what_was_meant() {
        let all: Vec<(String, String)> = ["Frostgate Harbour", "The Ember Court", "Mira Vale", "Orin Dusk", "Port Sorrel"]
            .iter()
            .map(|n| (core(n), format!("{n}.md")))
            .collect();
        let near = |w: &str| nearest(w, all.iter());
        assert_eq!(near("Ember Cuort"), Some(("The Ember Court.md".into(), true)));
        assert_eq!(near("mira vále"), Some(("Mira Vale.md".into(), true)));
        assert_eq!(near("Frostgate"), Some(("Frostgate Harbour.md".into(), false)));
        assert_eq!(near("The Long Winter"), None);
        assert_eq!(near("Or"), None);
        assert_eq!(apart("harbour", "harbuor", 2), Some(1));
        assert_eq!(apart("abc", "xyz", 2), None);
    }
    #[test]
    fn notes_without_a_word() {
        let empty = |t: &str| is_empty(&Note::read("a.md", 0, t.into()));
        assert!(empty(""));
        assert!(empty("---\ntype: place\ntags: [world]\n---\n# Name\n\n## Goal\n\n- **Where:**\n- [ ] \n"));
        assert!(!empty("---\nruler: Mira\n---\n# Name\n"));
        assert!(!empty("# Name\nA port where the ice never melts.\n"));
        assert!(!empty("![[map.png]]"));
        assert!(!empty("- **Where:** north\n"));
    }
    #[test]
    fn days_that_do_not_exist() {
        let now = days_from(2026, 12, 25) * DAY;
        assert_eq!(wrong_due("Hand it in, due 31 February", now).as_deref(), Some("due 31 February"));
        assert_eq!(wrong_due("Hand it in, due 28 February", now), None);
        assert_eq!(wrong_due("Draw 31 birds", now), None);
    }
    #[test]
    fn names_and_files() {
        assert!(is_file("map.png") && is_file("a/b.pdf") && !is_file("Mr. Smith") && !is_file("Version 1.2") && !is_file("a.md"));
        assert_eq!(plain_line("like `[[Name]]` or [[Other]] %%[[no]]%%"), "like  or [[Other]] ");
        assert!(is_address("https://a.b") && is_address("mailto:a@b.c") && !is_address("C:/a") && !is_address("Frostgate: a port"));
    }
}
