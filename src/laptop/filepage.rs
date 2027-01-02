//! Make a file fit a size limit, convert it, or rename many at once. What's made goes beside your files.
use super::files::{self, Naming, Sort};
use crate::{app::*, base::*, boxes::Form, gfx::*, pages::*, sounds::Sound, ui::*};
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
};

const CHOOSE: u32 = 1;
const DO: u32 = 2;
const WORDS: u32 = 3;
const UNDO: u32 = 4;
const SHOW: u32 = 5;
const PICK: u32 = 100;
/// The sizes places ask for, in megabytes.
const LIMITS: [u64; 7] = [1, 5, 8, 10, 25, 100, 500];
const NAMINGS: [(Naming, &str); 6] = [
    (Naming::Numbered, "Numbered"),
    (Naming::Prefix, "Add in front"),
    (Naming::Replace, "Replace a word"),
    (Naming::Lower, "Small letters"),
    (Naming::Dashes, "Dashes for spaces"),
    (Naming::Dated, "Date in front"),
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Fit,
    Convert,
    Rename,
}
type Made = Vec<(PathBuf, Result<PathBuf, String>)>;
pub struct FilePage {
    job: Job,
    files: Vec<PathBuf>,
    days: Vec<String>,
    sizes: Vec<u64>,
    pick: usize,
    words: (String, String),
    /// The names were just changed: show them as they are until something is picked again.
    renamed: bool,
    done: Made,
    /// How large each new file is.
    large: Vec<u64>,
    working: Option<mpsc::Receiver<Made>>,
    body: Body,
}
fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}
fn file_name(p: &Path) -> String {
    p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}
impl FilePage {
    pub fn new(job: Job) -> FilePage {
        let pick = if job == Job::Fit { 3 } else { 0 };
        FilePage {
            job,
            files: vec![],
            days: vec![],
            sizes: vec![],
            pick,
            words: Default::default(),
            renamed: false,
            done: vec![],
            large: vec![],
            working: None,
            body: Default::default(),
        }
    }
    fn take(&mut self, a: &mut App, paths: &[String]) {
        let list: Vec<PathBuf> = paths.iter().map(PathBuf::from).filter(|p| p.is_file()).collect();
        if list.is_empty() {
            return a.toasts.problem("Choose files, not folders.");
        }
        self.files = list;
        self.done.clear();
        self.renamed = false;
        self.sizes = self.files.iter().map(|f| std::fs::metadata(f).map_or(0, |m| m.len())).collect();
        self.days = self
            .files
            .iter()
            .map(|f| {
                let t = std::fs::metadata(f).and_then(|m| m.modified()).ok();
                let t = t.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
                let (y, m, d) = civil(local(t));
                format!("{y}-{m:02}-{d:02}")
            })
            .collect();
        if self.job == Job::Convert {
            self.pick = 0;
        }
        self.body = Default::default();
    }
    fn choices(&self) -> Vec<String> {
        match self.job {
            Job::Fit => LIMITS.iter().map(|l| format!("{l} MB")).collect(),
            Job::Convert => self
                .files
                .first()
                .map(|f| files::targets(files::sort_of(f)).iter().map(|t| format!("To {t}")).collect())
                .unwrap_or_default(),
            Job::Rename => NAMINGS.iter().map(|n| n.1.to_string()).collect(),
        }
    }
    fn naming(&self) -> Naming {
        NAMINGS[self.pick.min(NAMINGS.len() - 1)].0
    }
    fn names(&self) -> Vec<String> {
        let old: Vec<String> = self.files.iter().map(|f| file_name(f)).collect();
        if self.renamed {
            return old;
        }
        files::new_names(&old, self.naming(), &self.words.0, &self.words.1, &self.days)
    }
    /// The words a way of renaming needs typed.
    fn asks(&self) -> Option<(&'static str, Option<&'static str>)> {
        match self.naming() {
            Naming::Numbered => Some(("What they are, such as Room study (empty keeps each name)", None)),
            Naming::Prefix => Some(("What to add in front", None)),
            Naming::Replace => Some(("The word to find", Some("What to put instead (can be empty)"))),
            _ => None,
        }
    }
    fn go(&mut self, a: &mut App) {
        if self.files.is_empty() || self.working.is_some() {
            return;
        }
        match self.job {
            Job::Rename => self.rename(a),
            _ => {
                let (job, list, pick) = (self.job, self.files.clone(), self.pick);
                let work = move || -> Made {
                    list.into_iter()
                        .map(|f| {
                            let made = match job {
                                Job::Fit => files::fit(&f, LIMITS[pick.min(LIMITS.len() - 1)] * 1_048_576),
                                _ => {
                                    let to = files::targets(files::sort_of(&f));
                                    to.get(pick).map_or_else(|| Err("This file can't become that.".to_string()), |t| files::convert(&f, t))
                                }
                            };
                            (f, made)
                        })
                        .collect()
                };
                self.done.clear();
                if a.testing {
                    let made = work();
                    return self.finished(a, made);
                }
                let (send, got) = mpsc::channel();
                let wake = a.wake.clone();
                std::thread::spawn(move || {
                    let _ = send.send(work());
                    wake();
                });
                self.working = Some(got);
            }
        }
    }
    fn finished(&mut self, a: &mut App, made: Made) {
        let good = made.iter().filter(|m| m.1.is_ok()).count();
        if good > 0 {
            a.s.add("files-made");
            a.sound(Sound::Saved);
            a.toasts.plain(format!("Made {} beside your files.", count(good, "file")));
        } else if let Some((_, Err(why))) = made.first() {
            a.toasts.problem(why.clone());
        }
        self.large = made.iter().map(|d| d.1.as_ref().ok().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len())).collect();
        self.done = made;
    }
    fn rename(&mut self, a: &mut App) {
        let names = self.names();
        if self.files.iter().zip(&names).all(|(f, n)| file_name(f) == *n) {
            return a.toasts.plain("Those are already their names.");
        }
        match files::rename_all(&self.files, &names) {
            Ok(done) => {
                let back: Vec<(String, String)> =
                    done.iter().map(|(f, t)| (f.to_string_lossy().into_owned(), t.to_string_lossy().into_owned())).collect();
                let _ = crate::base::keep_in(&a.data.join("renames.json"), &back);
                self.files = done.into_iter().map(|d| d.1).collect();
                self.renamed = true;
                a.s.add("files-renamed");
                a.sound(Sound::Saved);
                a.toasts.plain(format!(
                    "Renamed {}. Undo puts the old {} back.",
                    count(self.files.len(), "file"),
                    if self.files.len() == 1 { "name" } else { "names" }
                ));
            }
            Err(why) => a.toasts.problem(why),
        }
    }
    fn undo(&mut self, a: &mut App) {
        let file = a.data.join("renames.json");
        let list: Vec<(String, String)> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let here: Vec<&(String, String)> = list.iter().filter(|(_, now)| Path::new(now).is_file()).collect();
        if here.is_empty() {
            return a.toasts.plain("There's nothing to put back.");
        }
        let now: Vec<PathBuf> = here.iter().map(|x| PathBuf::from(&x.1)).collect();
        let names: Vec<String> = here.iter().map(|x| file_name(Path::new(&x.0))).collect();
        match files::rename_all(&now, &names) {
            Ok(done) => {
                self.files = done.into_iter().map(|d| d.1).collect();
                self.renamed = true;
                let _ = std::fs::remove_file(file);
                a.toasts.plain(format!("Put {} back.", count(self.files.len(), "name")));
            }
            Err(why) => a.toasts.problem(why),
        }
    }
    fn ask_words(&self, a: &mut App) {
        let Some((first, second)) = self.asks() else { return };
        let mut form = Form::new("rename words", "What words?", "Use them").icon("pencil").fill(first, &self.words.0, 1);
        if let Some(s) = second {
            form = form.fill(s, &self.words.1, 1);
        }
        a.open(form.save(move |a, f| {
            let words = (f.text(0).to_string(), f.text(1).to_string());
            a.with_view::<FilePage, _>(|v, _| (v.words, v.renamed) = (words, false));
            Ok(())
        }));
    }
    fn words_page(&self) -> (&'static str, &'static str, &'static str) {
        match self.job {
            Job::Fit => (
                "fit",
                "Make it fit",
                "Drop a picture, film or sound, choose the size it has to be under, and a smaller copy is made beside it.",
            ),
            Job::Convert => {
                ("convert", "Convert", "Drop a picture, film, sound or Word file and turn it into another kind. HEIC and MOV work too.")
            }
            Job::Rename => {
                ("rename", "Rename many", "Drop files or choose them, see the new names first, and undo if you change your mind.")
            }
        }
    }
}
impl View for FilePage {
    fn name(&self) -> &'static str {
        self.words_page().0
    }
    fn state(&self) -> String {
        let made: Vec<String> = self.done.iter().map(|d| d.1.as_ref().map_or_else(|e| e.clone(), |p| file_name(p))).collect();
        let shown: Vec<String> = if self.job == Job::Rename { self.names() } else { self.files.iter().map(|f| file_name(f)).collect() };
        format!("{} files: {}; made: {}", self.files.len(), shown.join(", "), made.join(", "))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        self.take(a, paths);
        true
    }
    fn draw(&mut self, a: &mut App) {
        if let Some(made) = self.working.as_ref().and_then(|r| r.try_recv().ok()) {
            self.working = None;
            self.finished(a, made);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("folder"), "Choose files".to_string(), Act::Tell(CHOOSE))];
        if !self.files.is_empty() {
            let label = match self.job {
                Job::Fit => "Make it fit",
                Job::Convert => "Convert",
                Job::Rename => "Rename",
            };
            buttons.push((Some("zap"), label.to_string(), Act::Tell(DO)));
        }
        if self.job == Job::Rename {
            buttons.push((Some("repeat"), "Undo last".to_string(), Act::Tell(UNDO)));
        }
        if self.done.iter().any(|d| d.1.is_ok()) {
            buttons.push((Some("eye"), "Show in folder".to_string(), Act::Tell(SHOW)));
        }
        let (_, title, about) = self.words_page();
        let total: u64 = self.sizes.iter().sum();
        let count = match self.files.len() {
            0 => String::new(),
            1 => format!("{}, {}", file_name(&self.files[0]), files::size_said(total)),
            n => format!("{n} files, {}", files::size_said(total)),
        };
        let mut y = a.page_head(title, &count, buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = (w - edge * 2.0).min(1100.0 * u);
        let mut x = edge;
        a.ui.row = 3;
        let high = a.m(34.0, 48.0);
        for (i, label) in self.choices().iter().enumerate() {
            let bw = a.pill_width(label, false);
            if x + bw > edge + wide {
                x = edge;
                y += high + 8.0 * u;
                a.ui.row += 1;
            }
            a.small(id(("file step", i)), r(x, y, bw, high), label, None, i == self.pick, Act::Tell(PICK + i as u32));
            x += bw + 8.0 * u;
        }
        if self.job == Job::Rename && self.asks().is_some() {
            let label = match (self.words.0.is_empty(), self.naming()) {
                (true, _) => "Type the words".to_string(),
                (false, Naming::Replace) => format!("“{}” → “{}”", self.words.0, self.words.1),
                _ => format!("“{}”", self.words.0),
            };
            let bw = a.pill_width(&label, true);
            x = edge;
            y += high + 10.0 * u;
            a.ui.row = 5;
            a.small(id("file words"), r(x, y, bw, high), &label, Some("pencil"), false, Act::Tell(WORDS));
        }
        if !self.choices().is_empty() {
            y += high + 18.0 * u;
        }
        if self.files.is_empty() {
            a.g.text(about, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        if self.working.is_some() {
            a.g.text("Working on it. Films can take a while.", edge, y, font(a.m(15.0, 20.0)), wide, white(0.9));
            y += a.m(28.0, 36.0);
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let each = a.m(48.0, 64.0);
        let gap = 6.0 * u;
        let names = if self.job == Job::Rename { self.names() } else { vec![] };
        for (i, f) in self.files.iter().enumerate() {
            let cy = top + i as f32 * (each + gap);
            let row = r(edge, cy, wide, each);
            let key = id(("file row", i));
            a.ui.row = 7 + i as u32;
            a.ui.put(&a.g, key, row, Act::None);
            self.body.at(key, cy - top, cy - top + each + gap);
            if cy > h || row.bottom() < y - each {
                continue;
            }
            a.g.block(row, 10.0 * u, white(if a.ui.lit(key) { 0.12 } else { 0.06 }));
            let (line, under, colour) = match self.job {
                Job::Rename if self.renamed => (file_name(f), String::new(), accent(1.0)),
                Job::Rename => (format!("{}  →  {}", file_name(f), names[i]), String::new(), white(0.95)),
                _ => match self.done.iter().enumerate().find(|d| d.1.0 == *f).map(|(n, d)| (n, &d.1)) {
                    Some((n, Ok(p))) => {
                        let size = self.large.get(n).copied().unwrap_or(0);
                        (file_name(f), format!("Made {}, {}", file_name(p), files::size_said(size)), accent(1.0))
                    }
                    Some((_, Err(why))) => (file_name(f), why.clone(), rgba(255, 140, 120, 1.0)),
                    None => {
                        let what = match files::sort_of(f) {
                            Sort::Picture => "Picture",
                            Sort::Film => "Film",
                            Sort::Sound => "Sound",
                            Sort::Word => "Word file",
                            Sort::Other => "This kind can't be changed",
                        };
                        (file_name(f), format!("{what}, {}", files::size_said(self.sizes[i])), QUIET)
                    }
                },
            };
            let pad = 16.0 * u;
            if under.is_empty() {
                a.g.text(&line, edge + pad, cy + each / 2.0 - a.m(9.0, 12.0), font(a.m(14.0, 18.0)), wide - pad * 2.0, colour);
            } else {
                a.g.text(&line, edge + pad, cy + a.m(7.0, 10.0), font(a.m(14.0, 18.0)).weight(600), wide - pad * 2.0, white(0.95));
                a.g.text(&under, edge + pad, cy + a.m(27.0, 36.0), font(a.m(12.0, 15.0)), wide - pad * 2.0, colour);
            }
            a.ring(key, row, 10.0 * u);
        }
        let all = self.files.len() as f32 * (each + gap);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                let picked = a.os.choose("Choose files", false, &[("All files", "*.*")], true, None);
                if !picked.is_empty() {
                    self.take(a, &picked);
                }
            }
            DO => self.go(a),
            WORDS => self.ask_words(a),
            UNDO => self.undo(a),
            SHOW => {
                if let Some(p) = self.done.iter().find_map(|d| d.1.as_ref().ok()) {
                    a.os.reveal(p);
                }
            }
            n if n >= PICK => {
                self.pick = (n - PICK) as usize;
                self.done.clear();
                self.renamed = false;
                a.sound(Sound::Tick);
                if self.job == Job::Rename && self.asks().is_some() && self.words.0.is_empty() && !self.files.is_empty() {
                    self.ask_words(a);
                }
            }
            _ => {}
        }
    }
}
