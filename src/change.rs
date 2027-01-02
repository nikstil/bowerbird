//! Everything that changes your notes, and the way back from it.
use crate::{app::*, base::*, boxes::*, home::*, sounds::Sound, ui::*, vault::*, world};
use std::{io, path::Path, rc::Rc};

/// How to take something back.
pub enum Undo {
    /// A note was changed: how it was, and how it is now.
    Edit(String, String, String),
    /// A file was made.
    Made(String),
    Run(Rc<dyn Fn(&mut App) -> bool>),
}
/// Something you did, with everything that belongs to it.
pub struct Step {
    pub said: String,
    pub what: Vec<Undo>,
}

/// What went wrong, in plain words.
pub fn why(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::NotFound => "the file isn't there any more".into(),
        io::ErrorKind::PermissionDenied => "Windows doesn't allow it, or another program is using the file".into(),
        io::ErrorKind::AlreadyExists => "there's already a file with that name".into(),
        io::ErrorKind::StorageFull => "the drive is full".into(),
        _ => {
            let t = e.to_string();
            t.split(" (os error").next().unwrap_or(&t).trim_end_matches('.').to_string()
        }
    }
}
/// The name at the top of a note changes along, if it has one there.
fn retitle(t: &str, old: &str, new: &str) -> Option<String> {
    let (mut at, old) = (0, format!("# {old}"));
    for l in t.split_inclusive('\n') {
        if l.trim_end() == old {
            return Some(format!("{}# {new}{}{}", &t[..at], &l[old.len()..], &t[at + l.len()..]));
        }
        at += l.len();
    }
    None
}
/// Whether a name can be a file name. Says what's wrong with it.
pub fn bad_name(n: &str) -> Option<String> {
    let n = n.trim();
    if n.is_empty() {
        return Some("Give it a name first.".into());
    }
    if let Some(c) = n.chars().find(|c| r#"\/:*?"<>|#^[]"#.contains(*c)) {
        return Some(format!("A name can't have {c} in it."));
    }
    if n.starts_with('.') || n.ends_with('.') {
        return Some("A name can't start or end with a dot.".into());
    }
    let up = n.to_uppercase();
    let up = up.split('.').next().unwrap();
    if ["CON", "PRN", "AUX", "NUL"].contains(&up)
        || (up.len() == 4 && (up.starts_with("COM") || up.starts_with("LPT")) && up.ends_with(|c: char| c.is_ascii_digit()))
    {
        return Some("Windows keeps that name for itself.".into());
    }
    if n.chars().count() > 120 {
        return Some("That name is too long.".into());
    }
    None
}
pub fn heading(names: &'static [&'static str]) -> impl Fn(&str) -> bool {
    move |l| {
        let t = l.trim_start_matches('#');
        t.len() < l.len() && names.contains(&t.trim().to_lowercase().as_str())
    }
}

/// Puts one folder in the place of another in a text, where it's really a path.
fn other_path(t: &str, a: &str, b: &str) -> String {
    let mut o = String::with_capacity(t.len());
    let mut at = 0;
    for (i, m) in t.match_indices(a) {
        if t[..i].ends_with(|c: char| c.is_alphanumeric()) {
            continue;
        }
        o.push_str(&t[at..i]);
        o.push_str(b);
        at = i + m.len();
    }
    o.push_str(&t[at..]);
    o
}

/// How to begin a new line. The keyboard on the screen has a key for it.
fn new_line(a: &App) -> &'static str {
    if a.pad.is_some() && a.s.screen_keys { "" } else { " Shift+Enter starts a new line." }
}

impl App {
    /* ---------- Doing and undoing ---------- */

    pub fn done(&mut self, said: impl Into<String>, what: Undo) {
        self.undos.push(Step { said: said.into(), what: vec![what] });
        if self.undos.len() > 100 {
            self.undos.remove(0);
        }
    }
    pub fn undo_with(&mut self, said: String, f: impl Fn(&mut App) -> bool + 'static) {
        self.done(said, Undo::Run(Rc::new(f)));
    }
    /// Makes one thing to take back out of everything that happened since then.
    pub fn as_one(&mut self, since: usize, said: impl Into<String>) {
        if self.undos.len() <= since {
            return;
        }
        let what = self.undos.drain(since..).flat_map(|s| s.what).collect();
        self.undos.push(Step { said: said.into(), what });
    }
    /// Changes a note and remembers how it was.
    pub fn change(&mut self, path: &str, said: &str, work: impl FnOnce(&str) -> Option<String>) -> bool {
        let mut both = None;
        let done = self.v.edit(path, |t| {
            let n = work(t)?;
            both = Some((t.to_string(), n.clone()));
            Some(n)
        });
        match done {
            Ok(true) => {
                if let Some((b, a)) = both
                    && a != b
                {
                    self.done(said, Undo::Edit(path.into(), b, a));
                }
                self.renew();
                true
            }
            Ok(false) => false,
            Err(e) => {
                self.unsaved = true;
                self.toasts.problem(format!("Couldn't change {}: {}.", stem(path), why(&e)));
                self.sound(Sound::Problem);
                false
            }
        }
    }
    pub fn undo(&mut self) {
        let Some(s) = self.undos.pop() else {
            self.sound(Sound::End);
            return self.toasts.with("undo-2", "There's nothing to undo.", Act::None);
        };
        let mut ok = true;
        for u in s.what.iter().rev() {
            ok &= match u {
                Undo::Edit(p, before, after) => self.v.edit(p, |t| (t == after).then(|| before.clone())).unwrap_or(false),
                Undo::Made(p) => {
                    let f = self.v.full(p);
                    let gone = self.os.bin(&f);
                    self.v.refresh();
                    gone
                }
                Undo::Run(f) => f(self),
            };
        }
        self.renew();
        self.toasts.hurry(self.t);
        if ok {
            self.sound(Sound::Back);
            self.toasts.with("undo-2", s.said, Act::None);
        } else {
            self.sound(Sound::Problem);
            self.toasts.problem("That can't be undone any more, because the note has changed since.");
        }
    }

    /* ---------- To-dos ---------- */

    /// Ticks a to-do off, or not after all. It stays where it is until you go somewhere else.
    pub fn tick(&mut self, t: &Todo) {
        let done = !t.done;
        match self.v.tick(t, done) {
            Ok(true) => {}
            Ok(false) => {
                self.renew();
                self.sound(Sound::Problem);
                return self.toasts.problem("That to-do isn't there any more. The note was changed.");
            }
            Err(e) => {
                self.sound(Sound::Problem);
                return self.toasts.problem(format!("Couldn't change {}: {}.", stem(&t.path), why(&e)));
            }
        }
        let n = Todo { done, ..t.clone() };
        if done {
            self.home.done.insert(n.id(), n.clone());
        } else {
            self.home.done.remove(&n.id());
        }
        self.sound(if done { Sound::Tick } else { Sound::Untick });
        self.did_todo(done);
        let again = if done {
            self.next_round(t)
        } else {
            self.not_again(t);
            None
        };
        if done && let Some(r) = &mut self.timer {
            r.ticked += 1;
        }
        let short: String = natural_short(&t.label, 40);
        self.undo_with(if done { format!("\"{short}\" is open again.") } else { format!("\"{short}\" is done again.") }, move |a| {
            let ok = a.v.tick(&n, !done).unwrap_or(false);
            if ok {
                a.did_todo(!done);
                if done {
                    a.home.done.remove(&n.id());
                    if again.is_some() {
                        a.not_again(&n);
                    }
                }
            }
            ok
        });
        self.renew();
    }
    pub fn tick_focus(&mut self) {
        if self.views.is_empty() {
            match self.focused_todo() {
                Some(t) => self.tick(&t),
                None => self.sound(Sound::End),
            }
        }
    }
    /// Notes a to-do could go to: the one you're on, the last ones that have to-dos, and the Inbox.
    pub fn todo_places(&self, here: Option<&str>) -> Vec<String> {
        let fits = |p: &str| ext(p) == "md" && !self.v.is_index(p) && p != "Inbox.md" && p != "Home.md" && self.v.section_of(p).is_some();
        let mut l: Vec<String> = here.filter(|p| fits(p)).map(|p| vec![p.to_string()]).unwrap_or_default();
        let first = !l.is_empty();
        if !first {
            l.push("Inbox.md".into());
        }
        for p in &self.facts.recent {
            if l.len() >= if first { 4 } else { 5 } {
                break;
            }
            if fits(p) && !l.contains(p) && self.v.note(p).is_some_and(|n| n.open() > 0) {
                l.push(p.clone());
            }
        }
        if first {
            l.push("Inbox.md".into());
        }
        l
    }
    /// Where you are: the open note, or the selected tile's.
    pub fn here(&self) -> Option<String> {
        for l in self.views.iter().rev() {
            if !l.closing
                && let Some(p) = l.view.as_ref().and_then(|v| v.about())
            {
                return Some(p);
            }
        }
        if self.views.iter().any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page)) {
            return None;
        }
        self.selected().and_then(|i| i.path()).map(String::from)
    }
    pub fn add_todo(&mut self, path: Option<&str>) {
        let chips = self.place_chips(path);
        let f = Form::new("todo", "Add a to-do", "Add")
            .field("Print the poster tomorrow at 5pm", 1)
            .chips("Where it goes", "", chips, Some(0))
            .says(|a, f| due_says(a, f.text(0)))
            .save(|a, f| {
                let t = f.text(0).trim().to_string();
                if t.is_empty() {
                    return Err("Write what you want to do first.".into());
                }
                let p = f.chosen(0).unwrap_or("Inbox.md").to_string();
                a.put_todo(&p, &t);
                Ok(())
            });
        self.open(f);
    }
    fn place_chips(&self, path: Option<&str>) -> Vec<Chip> {
        let here = path.map(String::from).or_else(|| self.here());
        self.todo_places(here.as_deref())
            .into_iter()
            .map(|p| Chip { icon: if p == "Inbox.md" { "inbox" } else { self.note_item(&p).icon }, label: stem(&p).into(), value: p })
            .collect()
    }
    /// A to-do for one day.
    pub fn add_todo_on(&mut self, day: i64) {
        let date = said_date(day * DAY, self.now);
        let d2 = date.clone();
        let chips = self.place_chips(None);
        let f = Form::new("todo", &format!("To-do for {}", long_date(day * DAY)), "Add")
            .field("Print the poster at 5pm", 1)
            .chips("Where it goes", "", chips, Some(0))
            .says(move |a, f| {
                let t = f.text(0).trim();
                if t.is_empty() {
                    return "It gets this day, unless you write another one.".into();
                }
                due_in(&said_on(t, &date, a.now), a.now).map_or("No date.".into(), |d| due_line(d.0, a.now))
            })
            .save(move |a, f| {
                let t = f.text(0).trim().to_string();
                if t.is_empty() {
                    return Err("Write what you want to do first.".into());
                }
                let p = f.chosen(0).unwrap_or("Inbox.md").to_string();
                let t = said_on(&t, &d2, a.now);
                a.put_todo(&p, &t);
                Ok(())
            });
        self.open(f);
    }
    /// Adds a to-do to a note, with the date it mentions written the way the notes do it.
    pub fn put_todo(&mut self, path: &str, text: &str) {
        let again = crate::daily::written(text, self.now);
        let text = again.as_deref().unwrap_or(text);
        let said = due_said(text, self.now);
        let line = format!("- [ ] {}", said.as_ref().map_or(text.to_string(), |s| s.text.clone()));
        if !self.v.has(path)
            && let Err(e) = self.v.create(path, format!("# {}\n", stem(path)).as_bytes())
        {
            self.unsaved = true;
            return self.toasts.problem(format!("Couldn't make {}: {}.", stem(path), why(&e)));
        }
        if self.change(path, "The new to-do is gone again.", |t| {
            Some(
                add_to_list(
                    t,
                    &line,
                    heading(&["to do", "to-do", "todo", "to dos", "to-dos", "todos", "next steps", "tasks", "checklist"]),
                )
                .unwrap_or_else(|| add_to_end(t, &line, true)),
            )
        }) {
            self.sound(Sound::Saved);
            let when = said.map_or(String::new(), |s| format!(" {}.", countdown(s.due, self.now).0));
            let p = path.to_string();
            self.toasts.with("list-checks", format!("Added to {}.{when}", stem(path)), act(move |a| a.open_note(&p, None)));
        }
    }
    /// Changes a to-do without opening its note.
    pub fn change_todo(&mut self, t: &Todo) {
        let old = t.clone();
        let f = Form::new("change todo", "Change to-do", "Save")
            .kicker(stem(&t.path))
            .fill("Print the poster tomorrow at 5pm", &t.text, 2)
            .says(|a, f| {
                let t = f.text(0);
                let when = due_in(t, a.now).map(|d| d.0).or_else(|| due_said(t, a.now).map(|s| s.due));
                when.map_or("No date.".into(), |d| due_line(d, a.now))
            })
            .save(move |a, f| {
                let t = f.text(0).trim().to_string();
                if t.is_empty() {
                    return Err("Write something, or use Delete in its menu.".into());
                }
                let new = if due_in(&t, a.now).is_some() { t } else { due_said(&t, a.now).map_or(t, |s| s.text) };
                a.rewrite_todo(&old, Some(&new));
                Ok(())
            });
        self.open(f);
    }
    /// Gives a to-do another text, or takes it out of its note.
    pub fn rewrite_todo(&mut self, t: &Todo, new: Option<&str>) -> bool {
        let (line, text) = (t.line, t.text.clone());
        let is = |l: &str| Note::read("x.md", 0, l.into()).tasks.first().is_some_and(|k| k.text == text);
        let new = new.map(String::from);
        let ok = self.change(&t.path.clone(), if new.is_some() { "The to-do is as it was." } else { "The to-do is back." }, |all| {
            let mut l: Vec<String> = all.split('\n').map(String::from).collect();
            let at = if l.get(line).is_some_and(|x| is(x.trim_end_matches('\r'))) {
                line
            } else {
                l.iter().position(|x| is(x.trim_end_matches('\r')))?
            };
            match &new {
                Some(n) => {
                    let i = l[at].find(&text)?;
                    l[at].replace_range(i..i + text.len(), n);
                }
                None => {
                    l.remove(at);
                }
            }
            Some(l.join("\n"))
        });
        if ok {
            self.sound(if new.is_some() { Sound::Saved } else { Sound::Untick });
            if new.is_none() {
                self.toasts.with("undo-2", "Deleted. Ctrl+Z brings it back.", act(|a| a.undo()));
            }
        } else if self.v.note(&t.path).is_none_or(|n| !n.tasks.iter().any(|k| k.text == t.text)) {
            self.sound(Sound::Problem);
            self.toasts.problem("That to-do isn't there any more. The note was changed.");
        }
        ok
    }
    /// Moves a to-do's date by some days.
    pub fn later(&mut self, t: &Todo, days: i64) {
        let from = t.due.map_or(self.now, |d| d.at.max(self.now));
        self.due_on(t, from.div_euclid(DAY) + days);
    }
    /// Gives a to-do another day. It keeps its time.
    pub fn due_on(&mut self, t: &Todo, day: i64) {
        let to = day * DAY + t.due.filter(|d| d.timed).map_or(DAY - 1, |d| d.at.rem_euclid(DAY));
        let when =
            if t.due.is_some_and(|d| d.timed) { format!("{} {}", said_date(to, self.now), clock(to)) } else { said_date(to, self.now) };
        let bare = without_date(&t.text, self.now);
        let new = format!("{bare}, due {when}");
        if self.rewrite_todo(t, Some(&new)) {
            self.toasts.with("calendar-days", format!("Now due {}.", long_date(to)), act(|a| a.undo()));
        }
    }

    /* ---------- Writing things down ---------- */

    pub fn quick_note(&mut self) {
        let f = Form::new("quick", "Quick note", "Save")
            .field("An idea, a thought, something to remember", 4)
            .says(|a, _| format!("Goes to your Inbox.{}", new_line(a)))
            .save(|a, f| {
                let t = f.text(0).trim().to_string();
                if t.is_empty() {
                    return Err("Write something first.".into());
                }
                let line = if t.starts_with("- ") || t.starts_with("* ") { t } else { format!("- {}", t.replace('\n', "\n  ")) };
                if a.add_line("Inbox.md", &line, "The quick note is gone again.") {
                    a.s.add("quick");
                    a.sound(Sound::Saved);
                    a.toasts.with("inbox", "Saved to your Inbox.", act(|a| a.open_note("Inbox.md", None)));
                    a.check_trophies();
                }
                Ok(())
            });
        self.open(f);
    }
    /// Adds a line at the end of a note, and makes the note if it isn't there.
    pub fn add_line(&mut self, path: &str, line: &str, said: &str) -> bool {
        if !self.v.has(path) && self.v.create(path, format!("# {}\n", stem(path)).as_bytes()).is_err() {
            self.unsaved = true;
            self.toasts.problem(format!("Couldn't make {}.", stem(path)));
            return false;
        }
        let line = line.to_string();
        self.change(path, said, |t| Some(add_to_end(t, &line, true)))
    }
    /// A dated line in the log of a project.
    pub fn add_log(&mut self, path: &str) {
        let p = path.to_string();
        let f = Form::new("log", "Add to the log", "Save")
            .kicker(stem(path))
            .field("What happened, or what you decided", 3)
            .says(|a, _| format!("Goes under Log, with today's date ({}).", iso(a.now)))
            .save(move |a, f| {
                let t = f.text(0).trim().replace('\n', " ");
                if t.is_empty() {
                    return Err("Write something first.".into());
                }
                let line = format!("- {}: {t}", iso(a.now));
                if a.change(&p, "The line is gone from the log again.", |x| {
                    Some(
                        add_to_list(x, &line, heading(&["log", "logbook", "diary", "history"]))
                            .unwrap_or_else(|| add_to_end(x, &format!("## Log\n\n{line}"), false)),
                    )
                }) {
                    a.sound(Sound::Saved);
                    a.toasts.plain(format!("Added to the log of {}.", stem(&p)));
                }
                Ok(())
            });
        self.open(f);
    }
    pub fn ask_question(&mut self) {
        let q = self.question();
        let about = self.s.about.clone();
        self.answer_box(q, about, true);
    }
    /// Asks something about your world. fresh: it's the question on the World tile.
    fn answer_box(&mut self, q: String, about: String, fresh: bool) {
        let (q2, about2) = (q.clone(), about.clone());
        let to = if about.is_empty() { "Answers".to_string() } else { stem(&about).to_string() };
        let mut f = Form::new("answer", &q, "Save")
            .field("Whatever comes to mind first", 5)
            .says(move |a, _| format!("Saved in {to}.{}", new_line(a)))
            .save(move |a, f| {
                let t = f.text(0).trim().to_string();
                if t.is_empty() {
                    return Err("Write something first.".into());
                }
                a.save_answer(&q2, &about2, &t);
                Ok(())
            });
        f.key = format!("answer {q}");
        if fresh {
            f = f.extra("refresh-cw", "Another question", |a, _| {
                a.new_question();
                a.renew_info();
                a.close(true);
                a.settle();
                a.ask_question();
            });
        }
        self.open(f);
    }
    fn save_answer(&mut self, q: &str, about: &str, text: &str) {
        let since = self.undos.len();
        let path = if about.is_empty() || !self.v.has(about) { "World/Answers.md".to_string() } else { about.to_string() };
        let line = if path.ends_with("Answers.md") && about.is_empty() { format!("## {q}\n\n{text}") } else { format!("**{q}** {text}") };
        if !self.v.has(&path)
            && let Err(e) = self.v.create(
                &path,
                "---\nsummary: What you decided about this world, one question at a time.\n---\nPart of [[World]]\n".as_bytes(),
            )
        {
            return self.toasts.problem(format!("Couldn't save that: {}.", why(&e)));
        }
        if !self.change(&path, "The answer is gone again.", |t| Some(add_to_end(t, &line, false))) {
            return;
        }
        self.as_one(since, "The answer is gone again.");
        self.sound(Sound::Saved);
        self.s.add("answers");
        let was = self.s.question.clone();
        if was == q {
            self.new_question();
        }
        let next = self.follow_up();
        let about = path.clone();
        self.toasts.with(
            "message-circle-question",
            format!("Saved in {}. And then: {}", stem(&path), next),
            act(move |a| a.answer_box(next.clone(), about.clone(), false)),
        );
        self.renew();
        self.check_trophies();
    }

    /* ---------- New notes ---------- */

    /// Makes a note from its template. Returns its path, or what's wrong.
    pub fn make_note(
        &mut self,
        folder: &str,
        name: &str,
        template: &str,
        fallback: &str,
        what: &str,
        work: impl Fn(String) -> String,
    ) -> Result<String, String> {
        let name = name.trim();
        if let Some(w) = bad_name(name) {
            return Err(w);
        }
        let path = format!("{folder}/{name}.md");
        if self.v.files.keys().any(|k| k.eq_ignore_ascii_case(&path)) {
            return Err(format!("There's already a {what} called {name}."));
        }
        let text = self.v.note(&format!("Templates/{template}.md")).map_or(fallback.to_string(), |n| n.text.clone());
        let text = work(text).replace("{{date}}", &iso(self.now)).replace("{{time}}", &clock(self.now)).replace("{{title}}", name);
        self.v.create(&path, text.as_bytes()).map_err(|e| format!("That didn't work: {}.", why(&e)))?;
        self.done(format!("{name} is in the Recycle Bin."), Undo::Made(path.clone()));
        Ok(path)
    }
    /// Opens a new note for writing, under its first heading.
    pub fn open_new(&mut self, path: &str) {
        if let Some(f) = self.after_new.take() {
            return f(self, path);
        }
        let section = self.v.section_of(path);
        self.renew();
        if let Some(s) = section
            && self.home.tabs.contains(&s)
        {
            self.close_all();
            self.settle();
            self.go_to(&s, path);
        }
        self.sound(Sound::Open);
        let line = self.v.note(path).and_then(|n| n.lines().position(|l| l.starts_with("## "))).map(|l| l + 1);
        self.write_at(path, line.unwrap_or(usize::MAX));
        self.check_trophies();
    }
    /// Puts a link to a new note on its section's main note.
    fn link_in(&mut self, section: &str, names: &'static [&'static str], path: &str) {
        let index = index_path(section);
        let line = format!("- [[{}]]", stem(path));
        if self.v.has(&index) {
            let _ = self.change(&index, "", |t| {
                if t.contains(&line[2..]) {
                    None
                } else {
                    Some(add_to_list(t, &line, heading(names)).unwrap_or_else(|| add_to_end(t, &line, true)))
                }
            });
        }
    }
    /// Notes that can be someone's home, faction, leader and so on.
    fn fitting(&self, field: &str) -> Vec<String> {
        let k = match field {
            "home" | "region" | "base" | "habitat" | "location" | "where" | "homeland" => "place",
            "faction" => "faction",
            "leader" | "owner" => "character",
            _ => return vec![],
        };
        self.facts.recent.iter().filter(|p| self.v.kind_of(p).is_some_and(|x| x.id == k)).take(12).cloned().collect()
    }
    pub fn new_note(&mut self, kind_id: &str, name: Option<&str>) {
        self.new_note_with(kind_id, name, "", None)
    }
    pub fn new_note_with(&mut self, kind_id: &str, name: Option<&str>, about: &str, pin: Option<(f32, f32)>) {
        let Some(k) = kind(kind_id) else { return };
        let one = k.one.to_lowercase();
        let title = format!("New {one}");
        let mut f = Form::new("name", &title, "Create")
            .icon(k.icon)
            .fill("Name", name.unwrap_or(""), 1)
            .fill("In one line (you can leave this empty)", about, 1)
            .extra("dices", "Suggest a name", move |a, f| {
                let n = world::suggest(&a.v, k.id);
                f.set(0, &n);
            });
        f.key = format!("new {}", k.id);
        for field in k.fields {
            let l = self.fitting(field);
            if !l.is_empty() {
                let chips = l.iter().map(|p| Chip { icon: self.note_item(p).icon, label: stem(p).into(), value: stem(p).into() }).collect();
                f = f.chips(&capital(field), field, chips, None);
            }
        }
        self.open(f.save(move |a, f| {
            let line = f.text(1).trim().to_string();
            let picks = f.picks();
            let since = a.undos.len();
            let fallback = format!(
                "---\ntype: {}\ncover:\nsummary:\n{}---\nPart of [[World]]\n\n## Notes\n\n",
                k.id,
                k.fields.iter().map(|x| format!("{x}:\n")).collect::<String>()
            );
            let path = a.make_note(&format!("World/{}", k.many), f.text(0), k.one, &fallback, &k.one.to_lowercase(), |t| {
                let mut t = if line.is_empty() { t } else { with_prop(&t, "summary", Some(&line)) };
                for (p, v) in &picks {
                    t = with_prop(&t, p, Some(&format!("[[{v}]]")));
                }
                if let Some((x, y)) = pin {
                    t = with_prop(&t, "pin", Some(&format!("{x:.1}, {y:.1}")));
                }
                t
            })?;
            let said = format!("{} is in the Recycle Bin.", stem(&path));
            a.as_one(since, said);
            if pin.is_some() {
                a.sound(Sound::Saved);
                a.toasts.plain(format!("{} is on the map.", stem(&path)));
                a.renew();
            } else {
                a.open_new(&path);
            }
            Ok(())
        }));
    }
    pub fn new_project(&mut self) {
        self.new_project_with("")
    }
    pub fn new_project_with(&mut self, goal: &str) {
        self.open(
            Form::new("new project", "New project", "Create").icon("hammer").field("Name", 1).fill("What should it become?", goal, 1).save(
                |a, f| {
                    let goal = f.text(1).trim().to_string();
                    let since = a.undos.len();
                    let path = a.make_note(
                        "Projects",
                        f.text(0),
                        "Project",
                        "Part of [[Projects]]\n\n**Started:** {{date}}\n**Goal:** \n\n## Next steps\n\n- [ ] \n\n## Notes\n\n",
                        "project",
                        |t| fill_line(&t, "**Goal:**", &goal),
                    )?;
                    a.link_in("Projects", &["active"], &path);
                    a.as_one(since, format!("{} is in the Recycle Bin.", stem(&path)));
                    a.open_new(&path);
                    Ok(())
                },
            ),
        );
    }
    pub fn new_class(&mut self) {
        self.open(Form::new("new class", "New class", "Create").icon("graduation-cap").field("Name", 1).field("When and where?", 1).save(
            |a, f| {
                let when = f.text(1).trim().to_string();
                let since = a.undos.len();
                let path = a.make_note(
                    "School",
                    f.text(0),
                    "Class",
                    "Part of [[School]]\n\n**Teacher:**\n**When and where:**\n\n## To do\n\n- [ ] \n\n## Lecture notes\n\n",
                    "class",
                    |t| fill_line(&t, "**When and where:**", &when),
                )?;
                a.link_in("School", &["classes"], &path);
                a.as_one(since, format!("{} is in the Recycle Bin.", stem(&path)));
                a.open_new(&path);
                Ok(())
            },
        ));
    }
    fn lecture(&mut self, class: &str, name: &str) -> Result<String, String> {
        let since = self.undos.len();
        let c = stem(class).to_string();
        let path =
            self.make_note(&format!("School/{c}"), name, "Lecture", "**Date:** {{date}}\n**Class:** \n\n## Notes\n\n", "lecture", |t| {
                fill_line(&t, "**Class:**", &format!("[[{c}]]"))
            })?;
        let line = format!("- [[{}]]", stem(&path));
        let _ = self.change(class, "", |t| add_to_list(t, &line, heading(&["lecture notes"])));
        self.as_one(since, format!("{} is in the Recycle Bin.", stem(&path)));
        Ok(path)
    }
    pub fn new_lecture(&mut self, class: &str) {
        let c = class.to_string();
        let name = format!("{} {}", stem(class), iso(self.now));
        let mut f =
            Form::new("new lecture", "New lecture", "Create").icon("graduation-cap").kicker(stem(class)).fill("Name", &name, 1).save(
                move |a, f| {
                    let p = a.lecture(&c, f.text(0))?;
                    a.open_new(&p);
                    Ok(())
                },
            );
        f.key.clear();
        self.open(f);
    }
    /// Puts pictures, such as a photo of the board, into today's lecture of a class.
    pub fn board_photo(&mut self, class: &str, files: Vec<String>) {
        let today = format!("{} {}", stem(class), iso(self.now));
        let path = format!("School/{}/{today}.md", stem(class));
        let since = self.undos.len();
        let path = if self.v.has(&path) {
            path
        } else {
            match self.lecture(class, &today) {
                Ok(p) => p,
                Err(e) => return self.toasts.problem(e),
            }
        };
        let n = self.put_pictures(&path, &files);
        if n > 0 {
            self.as_one(since, "The photo is out of the lecture again.");
            self.sound(Sound::Saved);
            let p = path.clone();
            self.toasts.with(
                "image",
                format!("{} in {}.", capital(&amount(n, "picture")), stem(&path)),
                act(move |a| a.open_note(&p, None)),
            );
        }
    }
    pub fn choose_board(&mut self, class: &str) {
        let l = self.choose_pictures("Choose a photo of the board", true);
        if !l.is_empty() {
            self.board_photo(class, l);
        }
    }

    /* ---------- Pictures and names ---------- */

    pub fn choose_pictures(&mut self, title: &str, many: bool) -> Vec<String> {
        let start = crate::win::env_path("USERPROFILE", "Pictures");
        self.os.choose(title, false, &[("Pictures", "*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp;*.avif;*.heic")], many, Some(&start))
    }
    /// Copies a file into Files/<folder>, where this vault keeps what belongs to a note. Returns its new path.
    pub fn copy_in(&mut self, from: &str, folder: &str) -> Option<String> {
        let src = Path::new(from);
        if let Ok(r) = src.strip_prefix(&self.v.root) {
            return Some(r.to_string_lossy().replace('\\', "/"));
        } // it's in the vault already
        // It was copied here on the side already, so it only has to change its place.
        if let Some(part) = self.brought.remove(from) {
            let path = self.free_in(last(&from.replace('\\', "/")), folder);
            let full = self.v.full(&path);
            if full.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok())
                && (std::fs::rename(&part, &full).is_ok() || std::fs::copy(&part, &full).is_ok())
            {
                let _ = std::fs::remove_file(&part);
                self.v.refresh();
                self.done(format!("{} is in the Recycle Bin.", last(&path)), Undo::Made(path.clone()));
                return Some(path);
            }
        }
        let bytes = match std::fs::read(src) {
            Ok(b) => b,
            Err(e) => {
                self.toasts.problem(format!("Couldn't read {}: {}.", last(from), why(&e)));
                return None;
            }
        };
        self.put_in(&bytes, last(&from.replace('\\', "/")), folder)
    }
    /// A path in Files/<folder> that isn't taken yet.
    fn free_in(&self, name: &str, folder: &str) -> String {
        let name: String = name.chars().map(|c| if "#^[]|".contains(c) { '-' } else { c }).collect();
        let (s, e) = (stem(&name).to_string(), ext(&name));
        let mut path = format!("Files/{folder}/{s}.{e}");
        let mut n = 2;
        while self.v.files.keys().any(|k| k.eq_ignore_ascii_case(&path)) {
            path = format!("Files/{folder}/{s} {n}.{e}");
            n += 1;
        }
        path
    }
    pub fn put_in(&mut self, bytes: &[u8], name: &str, folder: &str) -> Option<String> {
        let path = self.free_in(name, folder);
        match self.v.create(&path, bytes) {
            Ok(()) => {
                self.done(format!("{} is in the Recycle Bin.", last(&path)), Undo::Made(path.clone()));
                Some(path)
            }
            Err(e) => {
                self.toasts.problem(format!("Couldn't save {name}: {}.", why(&e)));
                None
            }
        }
    }
    /// Copies pictures in and puts them at the end of a note, or under its notes.
    pub fn put_pictures(&mut self, path: &str, files: &[String]) -> usize {
        let mut n = 0;
        for f in files {
            if !is_picture(&f.replace('\\', "/")) {
                continue;
            }
            let Some(p) = self.copy_in(f, stem(path)) else { continue };
            let line = format!("![[{}]]", last(&p));
            if self.change(path, "The picture is out of the note again.", |t| Some(under_notes(t, &line))) {
                n += 1;
            }
        }
        n
    }
    pub fn set_cover(&mut self, path: &str, picture: Option<&str>) {
        let v = match picture {
            Some(p) => Some(format!("[[{p}]]")),
            None if self.v.pictures_for(path).is_empty() => None,
            None => Some("none".into()),
        };
        if self.change(path, "The picture is as it was.", |t| Some(with_prop(t, "cover", v.as_deref()))) {
            self.sound(Sound::Choose);
        }
    }
    /// Gives a note another name. Links to it follow.
    pub fn rename(&mut self, path: &str) {
        let p = path.to_string();
        let mut f = Form::new("rename", "Rename", "Rename")
            .fill("Name", stem(path), 1)
            .says({
                let n = self.v.links_to(path).len();
                move |_, _| {
                    if n == 0 {
                        "No other notes link to it.".into()
                    } else {
                        format!("Links in {} change along with it.", amount(n, "note"))
                    }
                }
            })
            .save(move |a, f| a.rename_to(&p, f.text(0).trim()));
        f.key.clear();
        self.open(f.all_chosen());
    }
    fn rename_to(&mut self, path: &str, name: &str) -> Result<(), String> {
        if let Some(w) = bad_name(name) {
            return Err(w);
        }
        let old = stem(path).to_string();
        if name == old {
            return Ok(());
        }
        let folder = folder_of(path);
        let new = if folder.is_empty() { format!("{name}.{}", ext(path)) } else { format!("{folder}/{name}.{}", ext(path)) };
        if !new.eq_ignore_ascii_case(path) && self.v.files.keys().any(|k| k.eq_ignore_ascii_case(&new)) {
            return Err(format!("There's already a note called {name} here."));
        }
        let from: Vec<String> = self.v.links_to(path).to_vec();
        let whole = path.strip_suffix(".md").unwrap_or(path).to_string();
        let new_whole = new.strip_suffix(".md").unwrap_or(&new).to_string();
        std::fs::rename(self.v.full(path), self.v.full(&new)).map_err(|e| format!("That didn't work: {}.", why(&e)))?;
        let since = self.undos.len();
        let (back, there) = (path.to_string(), new.clone());
        self.undo_with(format!("It's called {old} again."), move |a| {
            let ok = std::fs::rename(a.v.full(&there), a.v.full(&back)).is_ok();
            a.moved(&there, &back);
            a.v.refresh();
            ok
        });
        self.moved(path, &new);
        self.v.refresh();
        for p in from {
            let p = if p == path { new.clone() } else { p };
            let (o, n, w, nw) = (old.clone(), name.to_string(), whole.clone(), new_whole.clone());
            self.change(&p, "", move |t| Some(relink(t, &o, &n, &w, &nw)));
        }
        let (o, n) = (old.clone(), name.to_string());
        self.change(&new, "", move |t| retitle(t, &o, &n));
        if !self.v.notes.keys().any(|k| stem(k) == old) {
            self.folder_along(&format!("Files/{old}"), &format!("Files/{name}"));
        }
        if whole != path {
            self.folder_along(&whole, &new_whole);
        }
        self.as_one(since, format!("It's called {old} again."));
        self.sound(Sound::Saved);
        self.toasts.plain(format!("Now called {name}."));
        self.renew();
        if self.home.tab != HOME || self.selected().is_some_and(|i| i.id == path) {
            let tab = self.home.tab.clone();
            self.go_to(&tab, &new);
        }
        Ok(())
    }
    /// The folder that goes with a note, with its pictures or a class's lectures, gets the new name too. Links to what's in it change along.
    fn folder_along(&mut self, from: &str, to: &str) {
        let (a, b) = (format!("{from}/"), format!("{to}/"));
        if from == to
            || from == "Files/Bowerbird"
            || !self.v.files.keys().any(|k| k.starts_with(&a))
            || !from.eq_ignore_ascii_case(to) && self.v.full(to).exists()
        {
            return;
        }
        if std::fs::rename(self.v.full(from), self.v.full(to)).is_err() {
            return;
        }
        self.folder_moved(&a, &b);
        let (x, y) = (from.to_string(), to.to_string());
        self.undo_with(String::new(), move |s| {
            let ok = std::fs::rename(s.v.full(&y), s.v.full(&x)).is_ok();
            if ok {
                s.folder_moved(&format!("{y}/"), &format!("{x}/"));
            }
            ok
        });
        let (wa, wb) = (a.replace(' ', "%20"), b.replace(' ', "%20"));
        let l: Vec<String> =
            self.v.notes.iter().filter(|(_, n)| n.text.contains(&a) || n.text.contains(&wa)).map(|n| n.0.clone()).collect();
        for p in l {
            let (a, b, wa, wb) = (a.clone(), b.clone(), wa.clone(), wb.clone());
            self.change(&p, "", move |t| {
                let n = other_path(t, &a, &b);
                Some(if wa == a { n } else { other_path(&n, &wa, &wb) })
            });
        }
    }
    fn folder_moved(&mut self, a: &str, b: &str) {
        let l: Vec<String> = self.v.files.keys().filter(|k| k.starts_with(a)).cloned().collect();
        for p in l {
            let n = format!("{b}{}", &p[a.len()..]);
            self.moved(&p, &n);
        }
        self.v.refresh();
    }
    /// Everything that's remembered about a note moves along with it.
    pub fn moved(&mut self, old: &str, new: &str) {
        if let Some(r) = &mut self.timer
            && r.set.what == old
        {
            r.set.what = new.into();
        }
        if self.s.timer.what == old {
            self.s.timer.what = new.into();
        }
        for d in self.s.study.values_mut() {
            if let Some(n) = d.remove(old) {
                *d.entry(new.into()).or_default() += n;
            }
        }
        let s = &mut self.s;
        for p in s.pinned.iter_mut().chain(s.hidden.iter_mut()) {
            if p == old {
                *p = new.into();
            }
        }
        for o in &mut s.opened {
            if o.0 == old {
                o.0 = new.into();
            }
        }
        if let Some(v) = s.spots.remove(old) {
            s.spots.insert(new.into(), v);
        }
        if let Some(v) = s.focal.remove(old) {
            s.focal.insert(new.into(), v);
        }
        if let Some(v) = s.covers.remove(old) {
            s.covers.insert(new.into(), v);
        }
        for v in s.covers.values_mut() {
            if v == old {
                *v = new.into();
            }
        }
        if s.welcome == old {
            s.welcome = new.into();
        }
        if s.about == old {
            s.about = new.into();
        }
        for v in s.last.values_mut() {
            if v == old {
                *v = new.into();
            }
        }
        s.dirty = true;
        self.v.move_versions(old, new);
        self.boards_follow(old, new);
        for i in 0..self.views.len() {
            self.with(i, |v, a| v.moved(a, old, new));
        }
    }
    /// Puts a note in the Recycle Bin.
    pub fn delete_note(&mut self, path: &str) {
        let p = path.to_string();
        let n = self.v.links_to(path).len();
        let f = Form::new("delete", &format!("Delete {}?", stem(path)), "Delete")
            .says(move |_, _| {
                if n == 0 {
                    "It goes to the Recycle Bin of Windows, so you can get it back.".into()
                } else {
                    format!(
                        "It goes to the Recycle Bin of Windows, so you can get it back. {} to it.",
                        capital(&if n == 1 { "One note links".into() } else { format!("{n} notes link") })
                    )
                }
            })
            .save(move |a, _| {
                let full = a.v.full(&p);
                let text = std::fs::read(&full).map_err(|e| format!("That didn't work: {}.", why(&e)))?;
                if !a.os.bin(&full) {
                    return Err("That didn't work. Another program may be using the file.".into());
                }
                let (q, name) = (p.clone(), stem(&p).to_string());
                a.undo_with(format!("{name} is back."), move |a| a.v.create(&q, &text).is_ok());
                a.v.refresh();
                a.close_note(&p);
                a.renew();
                a.sound(Sound::Untick);
                a.toasts.with("trash-2", format!("{name} is in the Recycle Bin. Ctrl+Z brings it back."), act(|a| a.undo()));
                Ok(())
            });
        self.open(f);
    }
    /// The note and the notes it links to as one text, to paste into any AI.
    pub fn copy_for_ai(&mut self, path: &str) {
        let Some(n) = self.v.note(path).cloned() else { return };
        let mut out = format!("# {}\n\n{}\n", n.name, n.text.trim());
        let links: Vec<String> = self.v.links_in(path).iter().filter(|p| ext(p) == "md" && !self.v.is_index(p)).take(20).cloned().collect();
        let k = links.len();
        for l in links {
            if let Some(x) = self.v.note(&l) {
                out += &format!("\n---\n\n# {} (a note it links to)\n\n{}\n", x.name, x.text.trim());
            }
        }
        if self.os.copy(&out) {
            self.sound(Sound::Choose);
            self.toasts.with(
                "copy",
                if k == 0 {
                    "Copied. Paste it into any AI.".into()
                } else {
                    format!("Copied with {} it links to. Paste it into any AI.", amount(k, "note"))
                },
                Act::None,
            );
        } else {
            self.toasts.problem("Another program is using the clipboard. Try again.");
        }
    }
}
pub fn natural_short(t: &str, n: usize) -> String {
    if t.chars().count() <= n { t.into() } else { t.chars().take(n - 1).collect::<String>().trim_end().to_string() + "…" }
}
/// What a to-do is due, worked out while it's typed.
pub fn due_says(a: &App, t: &str) -> String {
    if let Some(s) = crate::daily::said_again(t, a.now) {
        return s;
    }
    match due_said(t, a.now) {
        Some(s) => due_line(s.due, a.now),
        None => {
            if t.trim().is_empty() {
                "Write a day or time in it and it gets a date by itself. \"Every Monday\" makes it come back.".into()
            } else {
                "No date.".into()
            }
        }
    }
}
/// Puts text under the first heading that has one of these words in it.
pub fn put_under(t: &str, words: &[&str], what: &str) -> String {
    let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let mut l: Vec<String> = t.split('\n').map(|x| x.trim_end_matches('\r').to_string()).collect();
    let is = |x: &str| {
        let h = x.trim_start_matches('#');
        h.len() < x.len() && h.starts_with(' ') && {
            let h = h.to_lowercase();
            words.iter().any(|w| h.contains(w))
        }
    };
    let Some(i) = l.iter().position(|x| is(x)) else { return add_to_end(t, what, false) };
    let mut at = i + 1;
    if l.get(at).is_some_and(|x| x.trim().is_empty()) {
        at += 1;
    } else {
        l.insert(at, String::new());
        at += 1;
    }
    l.insert(at, what.replace('\n', nl));
    if l.get(at + 1).is_none_or(|x| !x.trim().is_empty()) {
        l.insert(at + 1, String::new());
    }
    l.join(nl)
}
/// Puts text after a label such as "**Goal:**", if nothing's there yet.
fn fill_line(t: &str, label: &str, value: &str) -> String {
    if value.is_empty() {
        return t.into();
    }
    let mut done = false;
    t.split('\n')
        .map(|l| {
            let bare = l.trim_end();
            if !done && bare == label {
                done = true;
                format!("{label} {value}{}", if l.ends_with('\r') { "\r" } else { "" })
            } else {
                l.into()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
/// A picture goes at the end of the part called Notes, or at the end of the note.
pub fn under_notes(t: &str, line: &str) -> String {
    let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
    let l: Vec<&str> = t.split('\n').collect();
    let Some(h) = l.iter().position(|x| heading(&["notes"])(x.trim())) else { return add_to_end(t, line, false) };
    let mut end = h + 1;
    while end < l.len() && !l[end].starts_with('#') {
        end += 1;
    }
    let mut at = end;
    while at > h + 1 && l[at - 1].trim().is_empty() {
        at -= 1;
    }
    let head = l[..at].iter().map(|x| x.trim_end_matches('\r')).collect::<Vec<_>>().join(nl);
    let rest = l[end..].iter().map(|x| x.trim_end_matches('\r')).collect::<Vec<_>>().join(nl);
    if rest.is_empty() { format!("{head}{nl}{nl}{line}{nl}") } else { format!("{head}{nl}{nl}{line}{nl}{nl}{rest}") }
}
/// Lets links to a note follow it to its new name.
pub fn relink(t: &str, old: &str, new: &str, old_path: &str, new_path: &str) -> String {
    crate::pattern!(WIKI, r"\[\[([^\]|#]+)([^\]]*)\]\]");
    crate::pattern!(MARK, r"\]\(([^)\s]+)\)");
    let one = WIKI.replace_all(t, |m: &regex_lite::Captures| {
        let (to, rest) = (m[1].trim().trim_end_matches(".md"), &m[2]);
        if to.eq_ignore_ascii_case(old) {
            format!("[[{new}{rest}]]")
        } else if to.eq_ignore_ascii_case(old_path) {
            format!("[[{new_path}{rest}]]")
        } else {
            m[0].to_string()
        }
    });
    let (a, b) = (old_path.replace(' ', "%20"), new_path.replace(' ', "%20"));
    let (c, d) = (format!("{}.md", old.replace(' ', "%20")), format!("{}.md", new.replace(' ', "%20")));
    MARK.replace_all(&one, |m: &regex_lite::Captures| {
        let to = &m[1];
        if to == format!("{a}.md") {
            format!("]({b}.md)")
        } else if to == c {
            format!("]({d})")
        } else {
            m[0].to_string()
        }
    })
    .into_owned()
}
/// A date the way it's written in a to-do: 24 Dec, with the year if it's another one.
pub fn said_date(t: i64, now: i64) -> String {
    let (y, m, d) = civil(t);
    let short = format!("{d} {}", &MONTHS[m as usize - 1][..3]);
    if civil(now).0 == y && due_in(&format!("due {short}"), now).is_some_and(|x| days_between(x.0.at, t) == 0) {
        short
    } else {
        format!("{short} {y}")
    }
}
/// The text of a to-do without its date.
fn without_date(t: &str, now: i64) -> String {
    crate::pattern!(DUE, r"(?i)[\s,;(]*\b(?:due|by|before|until)\b:?\s*[^,;()]*\)?");
    if let Some(m) = DUE.find(t)
        && due_in(m.as_str(), now).is_some()
    {
        return format!("{}{}", &t[..m.start()], &t[m.end()..]).trim().trim_end_matches(',').to_string();
    }
    t.trim_end_matches(['.', ' ']).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn links_follow() {
        let t = "[[Old Town]] and [[old town|there]], [[World/Places/Old Town#Gate]], [x](World/Places/Old%20Town.md), [[Old Towns]]";
        assert_eq!(
            relink(t, "Old Town", "New Town", "World/Places/Old Town", "World/Places/New Town"),
            "[[New Town]] and [[New Town|there]], [[World/Places/New Town#Gate]], [x](World/Places/New%20Town.md), [[Old Towns]]"
        );
    }
    #[test]
    fn pictures_go_under_notes() {
        assert_eq!(
            under_notes("A\n\n## Notes\n\n## To do\n\n- [ ] x\n", "![[p.png]]"),
            "A\n\n## Notes\n\n![[p.png]]\n\n## To do\n\n- [ ] x\n"
        );
        assert_eq!(under_notes("## Notes\n\nhi\n", "![[p.png]]"), "## Notes\n\nhi\n\n![[p.png]]\n");
    }
    #[test]
    fn names() {
        assert!(bad_name("a/b").is_some() && bad_name("con").is_some() && bad_name(" ").is_some() && bad_name("The Salt Road").is_none());
    }
    #[test]
    fn names_at_the_top_follow() {
        assert_eq!(
            retitle("---\r\na: b\r\n---\r\n# Old \r\n\r\n# Old\r\n", "Old", "New").unwrap(),
            "---\r\na: b\r\n---\r\n# New \r\n\r\n# Old\r\n"
        );
        assert!(retitle("# Older\nOld\n", "Old", "New").is_none());
        assert_eq!(retitle("# Old", "Old", "é").unwrap(), "# é");
    }
    #[test]
    fn dates_go() {
        let now = days_from(2026, 12, 24) * DAY;
        assert_eq!(without_date("Print the poster, due 3 Jan 2027 22:00", now), "Print the poster");
        assert_eq!(said_date(days_from(2027, 1, 3) * DAY, now), "3 Jan 2027");
    }
}
