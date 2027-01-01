//! What happens when you open something, the options of tiles and to-dos, and the boxes to choose from.
use crate::{
    app::*,
    base::*,
    boxes::*,
    gfx::*,
    home::*,
    media::*,
    pics::*,
    sounds::Sound,
    things::{Sort as Of, Thing},
    ui::*,
    vault::*,
    viewer::*,
};
use std::{path::Path, rc::Rc};

pub const WIDGETS: [(&str, &str, &str, &str); 19] = [
    ("game", "Your last game", "gamepad-2", "One press and you play on"),
    ("stickies", "Sticky notes", "sticky-note", "A few words on coloured paper"),
    ("habits", "Habits", "repeat", "One press a day keeps them up"),
    ("until", "Days until", "hourglass", "What you're waiting for"),
    ("year", "Your year", "grid-3x3", "One square for each day"),
    ("day", "Your day", "calendar-clock", "What you planned, hour by hour"),
    ("cards", "Cards for today", "square-stack", "What you'd forget next"),
    ("continue", "Carry on", "play", "What you had open last"),
    ("next", "To-dos", "list-checks", "The next three of them"),
    ("exams", "Exams", "graduation-cap", "How many days are left"),
    ("study", "Study site", "book-open", "Straight to practising"),
    ("week", "This week", "calendar-days", "What's due on which day"),
    ("question", "A question", "message-circle-question", "To decide about your world"),
    ("world", "Your world", "globe", "What you've made so far"),
    ("trophy", "Next trophy", "trophy", "The one you're closest to"),
    ("inbox", "Inbox", "inbox", "Quick notes left to sort"),
    ("music", "Music", "music", "What's playing, to pause it"),
    ("studied", "Focus", "timer", "Your last seven days"),
    ("picture", "Picture of the day", "image", "One of your own each day"),
];
pub fn words_of(t: &str) -> Vec<String> {
    fold(t).split_whitespace().map(String::from).collect()
}
pub fn fits(text: &str, words: &[String]) -> bool {
    let t = fold(text);
    words.iter().all(|w| t.contains(w))
}
/// An address part that's safe to put in a link.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
/// "2026-12-24 14.03.22" as a time.
fn stamp(s: &str) -> i64 {
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect();
    if n.len() < 6 {
        return 0;
    }
    days_from(n[0], n[1], n[2]) * DAY + n[3] * 3600 + n[4] * 60 + n[5]
}

impl App {
    /* ---------- Opening ---------- */

    /// A page of the app, by the name it has in the search.
    pub fn open_named(&mut self, name: &str) -> bool {
        crate::search::Search::open_page_of(self, name)
    }
    pub fn open_item(&mut self, i: &Item) {
        // So the menu can be put in order by what you use.
        if !matches!(i.what, What::Welcome | What::Empty | What::Place(_)) {
            let from = if i.section.is_empty() { self.home.tab.clone() } else { i.section.clone() };
            *self.s.visits.entry(from).or_default() += 1;
            self.s.dirty = true;
        }
        match i.what.clone() {
            What::Empty if i.id == "add:Games" => self.choose_program(true),
            What::Empty if i.id == "add:Media" => self.add_album(),
            What::Album(x) => self.open_gallery(&x, None),
            What::Shot(o) => self.open_media(&o.text(), None),
            What::Music => self.open_playing(),
            What::Songs => self.open_songs(),
            What::Tool(t) => self.open_tool(t),
            // On Home there's only its name, so it opens where the rest of it is.
            What::Welcome | What::Empty if self.home.tab == HOME => {
                let (tab, i) = (self.cat().to_string(), i.clone());
                self.show_tab(&tab);
                self.go_to(&tab, &i.id);
                if i.what == What::Empty
                    && let Some(k) = self.home.info.buttons.first().map(|b| b.key)
                {
                    self.ui.want = Some(k);
                }
            }
            What::Place(n) => self.go_place(n),
            What::Welcome | What::Empty => {
                let to = self.home.info.rows.first().and_then(|r| r.cards.first()).map(|c| c.key).or(self
                    .home
                    .info
                    .buttons
                    .first()
                    .map(|b| b.key));
                if let Some(k) = to {
                    self.ui.set(k);
                }
            }
            What::Note(p) => self.open_note(&p, None),
            What::Todos => self.open_todos(),
            What::Library => self.open_shelf("", None),
            What::More if i.id == "all:Tools" => {
                self.show_tab(crate::tools::TOOLS);
                self.set_tool_group(crate::groups::EVERY);
            }
            What::More => self.open_shelf(&i.section, None),
            What::Thing(t) => self.launch(&t),
        }
    }
    pub fn edit_note(&mut self, path: &str) {
        self.open_note(path, None);
        if let Some(i) = self.views.iter().rposition(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.name() == "note")) {
            self.with(i, |v, a| {
                if let Some(p) = v.any().and_then(|p| p.downcast_mut::<crate::note::NotePage>()) {
                    p.edit(a, None);
                }
            });
        }
    }
    /// A link in a note: a website, a file, or a page that has its own tile here.
    pub fn open_target(&mut self, u: &str) {
        let path = u.strip_prefix("file:///").map(|p| decode(p).replace('/', "\\")).unwrap_or(u.to_string());
        let low = path.trim_end_matches(['/', '\\']).to_lowercase();
        let mine = self
            .things
            .own
            .iter()
            .find(|t| {
                let f = t.folder.to_string_lossy().to_lowercase();
                t.target.trim_end_matches('/').to_lowercase() == low || (t.sort == Of::Page && !f.is_empty() && f == low)
            })
            .cloned();
        if let Some(t) = mine {
            return self.launch(&t);
        }
        if is_picture(&path.replace('\\', "/")) && Path::new(&path).is_absolute() {
            return self.show_picture(&path);
        }
        if Path::new(&path).is_absolute() && !Path::new(&path).exists() {
            return self.toasts.problem(format!("{} isn't there any more.", last(&path.replace('\\', "/"))));
        }
        if low.ends_with(".pdf") && Path::new(&path).is_absolute() {
            return self.open_pdf(&path);
        }
        if low.ends_with(".canvas")
            && let Ok(p) = Path::new(&path).strip_prefix(&self.v.root)
        {
            let p = p.to_string_lossy().replace('\\', "/");
            return self.open_board(&p);
        }
        self.open_outside(&path);
    }
    pub fn show_file(&mut self, p: &str) {
        if is_picture(&p.replace('\\', "/")) && ext(p) != "svg" {
            return self.show_picture(p);
        }
        let full = self.picture_path(p);
        if !full.exists() {
            return self.toasts.problem(format!("{} isn't there any more.", last(p)));
        }
        if ext(p).eq_ignore_ascii_case("pdf") {
            return self.open_pdf(&full.to_string_lossy());
        }
        if is_film(p) {
            return self.open_film(&full.to_string_lossy().replace('/', "\\"));
        }
        self.open_outside(&full.to_string_lossy());
    }
    /// PDFs open right here, in the reader that remembers your page.
    pub fn open_pdf(&mut self, path: &str) {
        self.open_reader(Some(path.to_string()));
    }
    /// The other viewer, which can search and select the text.
    pub fn open_pdf_in_viewer(&mut self, path: &str) {
        let path = path.replace('/', "\\");
        let t = crate::things::thing(format!("pdf:{path}"), stem(&path.replace('\\', "/")).to_string(), Of::File, path);
        self.open_web(&Rc::new(t), None);
    }
    /// A tile grows until it fills the screen, while a game or program starts.
    pub fn leave(&mut self, id_: &str) {
        self.sound(Sound::Open);
        if self.ui.calm || self.s.effects == "off" {
            return;
        }
        let Some(i) = self.item_of(id_) else { return };
        let paged = self.views.iter().any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page));
        let own = !paged && self.selected().is_some_and(|i| i.id == id_);
        let near = self.thumb.take().or_else(|| {
            self.ui.spot(self.ui.focus).filter(|s| !own && s.r.w > 60.0 && s.r.h > 60.0 && s.r.w < self.g.w * 0.5).map(|s| s.r)
        });
        let from = near.unwrap_or_else(|| self.tile_place());
        let at = self.focal(id_);
        let file = i.thing().is_some_and(|t| matches!(t.sort, Of::Folder | Of::File));
        self.starting = Some(Starting {
            title: i.title.clone(),
            logo: i.thing().and_then(|t| t.logo.clone()),
            says: if file { "Opening…" } else { "Starting…" },
        });
        self.grown = Some(Grow { id: id_.into(), from, src: i.scene(), at, start: self.t, back: false, all: true });
    }
    pub fn switch_sound(&mut self) {
        self.s.sound = !self.s.sound;
        self.audio.on = self.s.sound;
        self.s.dirty = true;
        if self.s.sound {
            self.sound(Sound::Choose);
        }
        self.toasts.hurry(self.t);
        self.toasts.with(
            if self.s.sound { "volume-2" } else { "volume-x" },
            if self.s.sound { "Sounds are on." } else { "Sounds are off." },
            Act::None,
        );
    }
    pub fn full_screen(&mut self) {
        self.asks.push("full");
    }
    /// To the menu, and with the same keys back to the note you were in.
    pub fn home_and_back(&mut self) {
        if self.views.iter().any(|l| !l.closing) {
            self.close_all();
            self.sound(Sound::Home);
        } else {
            let Some(p) = self
                .s
                .opened
                .iter()
                .map(|o| o.0.clone())
                .find(|p| self.v.note(p).is_some() || self.things.find(p).is_some_and(|t| matches!(t.sort, Of::Page | Of::Site)))
            else {
                return self.sound(Sound::End);
            };
            if let Some(t) = self.things.find(&p).cloned() {
                self.launch(&t);
            } else {
                self.open_note(&p, None);
            }
        }
    }

    /* ---------- Options ---------- */

    pub fn options_place(&self, below: bool) -> R {
        if let Some(at) = self.menu_at {
            return at;
        }
        let k = self.px();
        if !below && !self.ui.keys && self.ui.mouse_in {
            return r(self.ui.mouse().0, self.ui.mouse().1 - 8.0 * k, 1.0, 1.0);
        }
        self.ui.spot(self.ui.focus).map(|s| s.r).filter(|b| b.x >= 0.0).unwrap_or(r(
            self.left_of_window() - 44.0 * k,
            14.0 * k,
            38.0 * k,
            38.0 * k,
        ))
    }
    /// The menu of a tile, a card or an open note.
    pub fn options(&mut self, i: Item, below: bool) {
        self.options_of(i, below, None);
    }
    /// The options of the note you're in. Without what makes no sense there.
    pub fn options_here(&mut self, i: Item, writing: bool) {
        self.options_of(i, false, Some(writing));
    }
    fn options_of(&mut self, i: Item, below: bool, here: Option<bool>) {
        let at = self.options_place(below);
        let mut o = Options::new("", at);
        match i.what.clone() {
            What::Welcome => {
                o.add("layout-dashboard", "Edit widgets…", |a| a.edit_widgets());
                o.add("image", "Change background…", |a| a.choose_welcome());
                if !self.s.welcome.is_empty() {
                    let w = self.s.welcome.clone();
                    o.add("crop", "Choose what shows…", move |a| a.choose_part("welcome", &w));
                }
            }
            What::Note(p) => self.note_options(&mut o, &i, &p, at, here),
            What::Thing(t) => self.thing_options(&mut o, &i, &t),
            What::Todos | What::Library => {
                let x = i.clone();
                o.add(i.icon, if i.what == What::Todos { "See all" } else { "Open" }, move |a| a.open_item(&x));
                if i.what == What::Todos {
                    o.add("list-plus", "Add a to-do…", |a| a.add_todo(None));
                }
                o.gap();
                self.pin_options(&mut o, &i);
            }
            What::Shot(x) => return self.media_options(&x, at),
            What::Music => return self.music_options(at),
            What::Tool(t) => {
                self.tool_options(&mut o, t);
                self.pin_options(&mut o, &i);
            }
            What::Album(al) => {
                let x = al.clone();
                o.add(i.icon, "Open", move |a| a.open_gallery(&x, None));
                if self.media.album(&al).is_some_and(|a| a.list.iter().filter(|o| !o.film).count() > 1) {
                    let x = al.clone();
                    o.add("gallery-horizontal-end", "Slides", move |a| a.album_slides(&x));
                }
                o.gap();
                self.pin_options(&mut o, &i);
                if Path::new(&al).is_absolute() {
                    let x = al.clone();
                    o.add("folder-open", "Show in folder", move |a| a.os.reveal(Path::new(&x)));
                    o.add("x", "Take this folder off Media", move |a| a.drop_album(&al));
                }
            }
            _ => return,
        }
        if self.can_float(&i) {
            o.gap();
            let x = i.clone();
            o.add("picture-in-picture-2", "Float it", move |a| if here.is_some() { a.pop_out() } else { a.open_floating(&x) });
        }
        if !o.is_empty() {
            self.open(o);
        }
    }
    /// Pins a tile to Home, or takes it off again.
    pub fn pin(&mut self, id_: &str) {
        if self.s.pinned.iter().any(|p| p == id_) {
            self.unpin(id_);
            self.toasts.with("pin-off", "It isn't pinned any more.", Act::None);
        } else {
            self.place_pin(id_, None);
            self.renew_home();
            let x = id_.to_string();
            self.undo_with("It isn't pinned any more.".into(), move |a| {
                a.unpin(&x);
                true
            });
            self.toasts.with("pin", "It's at the front of Today now.", act(|a| a.show_tab(HOME)));
        }
        self.sound(Sound::Choose);
    }
    fn pin_options(&self, o: &mut Options, i: &Item) {
        if !i.can_pin() {
            return;
        }
        let pinned = self.s.pinned.contains(&i.id);
        let id_ = i.id.clone();
        o.add(
            if pinned { "pin-off" } else { "pin" },
            match (i.fixed, pinned) {
                (true, true) => "Unpin from Today",
                (true, false) => "Pin to Today",
                (_, true) => "Unpin",
                _ => "Pin to the front",
            },
            move |a| {
                if pinned {
                    a.unpin(&id_);
                } else {
                    a.place_pin(&id_, None);
                    a.renew_home();
                }
                a.sound(Sound::Choose);
            },
        );
        if !i.fixed && self.views.is_empty() {
            let id_ = i.id.clone();
            o.add("move-horizontal", "Move", move |a| a.start_moving(&id_));
        }
        o.gap();
    }
    fn note_options(&self, o: &mut Options, i: &Item, p: &str, at: R, here: Option<bool>) {
        let s = || p.to_string();
        let quiet = p == "Inbox.md" || p == "Home.md";
        let q = s();
        match here {
            None => {
                o.add("file-text", "Open", move |a| a.open_note(&q, None));
                let q = s();
                o.add("pencil", "Open to edit", move |a| a.edit_note(&q));
            }
            Some(false) => {
                o.add("pencil", "Edit", move |a| a.edit_note(&q));
            }
            _ => {}
        }
        self.pin_options(o, i);
        if p == "Inbox.md" {
            o.add("list-checks", "Sort it, one by one", |a| a.sort_inbox());
        }
        let q = s();
        o.add("list-plus", "Add a to-do…", move |a| a.add_todo(Some(&q)));
        if self.practise.decks.iter().any(|d| d.id == p) {
            let q = s();
            o.add("graduation-cap", "Practise its cards", move |a| a.start_cards(&q));
        }
        if self.v.is_class(p) || i.section == "Projects" {
            let q = s();
            o.add("copy-plus", "Add a card to learn…", move |a| a.add_card(&q));
        }
        if self.v.is_class(p) || i.section == "Projects" && !i.index {
            let q = s();
            o.add("timer", "Focus on this…", move |a| a.open_focus(Some(&q)));
        }
        if !i.index && !quiet {
            let q = s();
            o.add(
                "layout-dashboard",
                if self.v.has(&crate::boards::board_path(stem(p))) { "Its board" } else { "Make a board for it" },
                move |a| a.board_for(&q),
            );
        }
        if self.v.is_class(p) {
            let q = s();
            o.add("graduation-cap", "New lecture…", move |a| a.new_lecture(&q));
            let q = s();
            o.add("camera", "Photo of the board…", move |a| a.choose_board(&q));
        }
        if i.section == "Projects" && !i.index {
            let q = s();
            o.add("scroll-text", "Add to the log…", move |a| a.add_log(&q));
        }
        if i.section == "World" && !i.index && self.v.map_picture().is_some() {
            let q = s();
            o.add("map-pin", if self.v.pin_of(p).is_some() { "Show on the map" } else { "Put on the map" }, move |a| a.open_map(Some(&q)));
        }
        {
            let q = s();
            o.add("orbit", "Show in the sky of notes", move |a| a.open_sky(Some(&q)));
        }
        if !i.index && self.line_with(p).is_some() {
            let q = s();
            o.add("hourglass", "Show on the timeline", move |a| a.show_on_line(&q));
        }
        o.gap();
        if !i.index && !quiet {
            let q = s();
            o.add("text-cursor-input", "Rename…", move |a| a.rename(&q));
        }
        let (q, x) = (s(), i.clone());
        o.add("image", "Picture…", move |a| {
            let mut m = Options::new("Picture", at);
            a.picture_options(&mut m, &x, &q);
            a.open(m);
        });
        let (q, index) = (s(), i.index || quiet);
        o.add("ellipsis", "More…", move |a| {
            let mut m = Options::new(stem(&q), at);
            let s = || q.clone();
            let x = s();
            m.add("brain", "Copy for an AI", move |a| a.copy_for_ai(&x));
            let x = s();
            m.add("history", "Older versions…", move |a| a.older(&x));
            let x = s();
            m.add("folder-open", "Show in folder", move |a| {
                let f = a.v.full(&x);
                a.os.reveal(&f);
            });
            let x = s();
            m.add("external-link", "Open in Obsidian", move |a| {
                let f = a.v.full(&x);
                a.open_outside(&format!("obsidian://open?path={}", encode(&f.to_string_lossy())));
            });
            if !index {
                m.gap();
                let x = s();
                m.add("trash-2", "Delete…", move |a| a.delete_note(&x));
            }
            a.open(m);
        });
    }
    fn picture_options(&self, o: &mut Options, i: &Item, p: &str) {
        let s = || p.to_string();
        let q = s();
        o.add("image", "Choose picture…", move |a| a.choose_cover(&q));
        let cover = self.v.cover_of(p);
        if let Some(c) = &cover {
            let (q, c) = (s(), c.clone());
            o.add("crop", "Choose what shows…", move |a| a.choose_part(&q, &c));
            let q = s();
            o.add("image-off", "Remove picture", move |a| a.set_cover(&q, None));
        } else {
            let q = s();
            o.add("palette", "Paint another one", move |a| a.paint_other(&q));
        }
        o.gap();
        let has = |n: &str| self.v.note(p).is_some_and(|x| x.prop(n).is_some_and(|v| !v.is_empty()));
        let _ = i;
        let q = s();
        o.add("type", if has("logo") { "Change the logo…" } else { "A logo in place of the name…" }, move |a| a.choose_logo(&q));
        if has("logo") {
            let q = s();
            o.add("x", "Remove the logo", move |a| {
                let _ = a.change(&q, "The logo is back.", |t| Some(with_prop(t, "logo", None)));
            });
        }
        let q = s();
        o.add("music", if has("song") { "Change the song…" } else { "Give it a song…" }, move |a| a.choose_song(&q));
        if has("song") {
            let q = s();
            o.add("volume-x", "Remove the song", move |a| {
                let _ = a.change(&q, "The song is back.", |t| Some(with_prop(t, "song", None)));
            });
        }
    }
    fn thing_options(&self, o: &mut Options, i: &Item, t: &Rc<Thing>) {
        let th = t.clone();
        o.add(if t.sort.is_game() { "play" } else { i.icon }, if t.sort.is_game() { "Play" } else { "Open" }, move |a| a.launch(&th));
        if matches!(t.sort, Of::Site | Of::Page) {
            let u = t.target.clone();
            o.add("external-link", "Open in the browser", move |a| a.open_outside(&u));
        }
        if t.sort == Of::Page {
            let q = t.id.clone();
            o.add("timer", "Focus on this…", move |a| a.open_focus(Some(&q)));
        }
        if !t.folder.as_os_str().is_empty() && t.folder.exists() {
            let (f, target) = (t.folder.clone(), t.target.clone());
            o.add("folder-open", "Show in folder", move |a| {
                let p = Path::new(&target);
                let shown = if p.is_file() { p.to_path_buf() } else { f.clone() };
                a.os.reveal(&shown);
            });
        }
        o.gap();
        self.pin_options(o, i);
        let (id_, title) = (t.id.clone(), t.title.clone());
        let own = self.s.covers.contains_key(&t.id);
        o.add("image", "Choose picture…", move |a| {
            let id_ = id_.clone();
            a.picture_box(&format!("A picture for {title}"), "Bowerbird", if own { Some("The usual one") } else { None }, move |a, p| {
                a.dress(&id_, p)
            });
        });
        if let Some(Src::File(f, _)) = &t.cover {
            let (id_, f) = (t.id.clone(), f.to_string_lossy().into_owned());
            o.add("crop", "Choose what shows…", move |a| a.choose_part(&id_, &f));
        }
        if t.own {
            let (id_, name) = (t.id.clone(), t.title.clone());
            o.add("text-cursor-input", "Rename…", move |a| {
                let id_ = id_.clone();
                let mut f = Form::new("rename tile", "Rename this tile", "Save").fill("Name", &name, 1).all_chosen().save(move |a, f| {
                    let n = f.text(0).trim().to_string();
                    if n.is_empty() {
                        return Err("It needs a name.".into());
                    }
                    if let Some(o) = a.s.own.iter_mut().find(|o| format!("own:{}", o.target) == id_) {
                        o.title = n;
                    }
                    a.s.dirty = true;
                    a.renew_own();
                    a.renew_home();
                    a.sound(Sound::Saved);
                    Ok(())
                });
                f.key.clear();
                a.open(f);
            });
        }
        o.gap();
        let id_ = t.id.clone();
        o.add(if t.own { "trash-2" } else { "eye-off" }, if t.own { "Remove this tile" } else { "Hide this tile" }, move |a| {
            a.hide_thing(&id_)
        });
    }
    pub fn todo_options(&mut self, t: Todo) {
        let at = self.options_place(false);
        let mut o = Options::new(&t.label, at);
        let x = t.clone();
        o.add(if t.done { "circle" } else { "circle-check" }, if t.done { "Not done after all" } else { "Tick off" }, move |a| a.tick(&x));
        let x = t.clone();
        o.add("pencil", "Change…", move |a| a.change_todo(&x));
        o.gap();
        let late = t.due.is_none_or(|d| d.at < self.now);
        let x = t.clone();
        o.add("sun", if late { "Tomorrow" } else { "A day later" }, move |a| a.later(&x, 1));
        let x = t.clone();
        o.add("calendar-days", if late { "In a week" } else { "A week later" }, move |a| a.later(&x, 7));
        let x = t.clone();
        o.add("calendar", "Another day…", move |a| a.pick_day(&x));
        o.gap();
        let x = t.clone();
        o.add("file-text", &format!("Open {}", stem(&t.path)), move |a| a.open_note(&x.path, Some(x.line)));
        o.add("trash-2", "Delete", move |a| a.rewrite_todo(&t, None));
        self.open(o);
    }

    /* ---------- Pictures ---------- */

    /// Choose a picture by looking at it, drop or paste one here, or take one from this computer.
    pub fn picture_box(&mut self, title: &str, folder: &str, none: Option<&str>, choose: impl Fn(&mut App, Option<&str>) + 'static) {
        let choose: Rc<dyn Fn(&mut App, Option<&str>)> = Rc::new(choose);
        let (f, c) = (folder.to_string(), choose.clone());
        let take = Rc::new(move |a: &mut App, l: &[String]| {
            let Some(p) = l.iter().find(|p| is_picture(&p.replace('\\', "/"))) else { return a.toasts.problem("That isn't a picture.") };
            if let Some(q) = a.copy_in(p, &f) {
                a.close(true);
                a.settle();
                a.v.refresh();
                c(a, Some(&q));
            }
        });
        let (f, c) = (folder.to_string(), choose.clone());
        let paste = act(move |a| match a.os.paste_picture() {
            Some(b) => {
                let name = format!("Pasted {} {}.png", iso(a.now), clock(a.now).replace(':', "."));
                if let Some(q) = a.put_in(&b, &name, &f) {
                    a.close(true);
                    a.settle();
                    a.v.refresh();
                    c(a, Some(&q));
                }
            }
            None => {
                a.sound(Sound::Problem);
                a.toasts.problem("There's no picture on the clipboard. Copy one first.");
            }
        });
        let t2 = take.clone();
        let own = act(move |a| {
            let l = a.choose_pictures("Choose a picture", false);
            if !l.is_empty() {
                t2(a, &l);
            }
        });
        let none = none.map(String::from);
        let b = Chooser::new("pictures", title, 1080.0, (176.0, 138.0), move |a, find| {
            let w = words_of(find);
            let mut out = vec![];
            if let (Some(n), true) = (&none, w.is_empty()) {
                let c = choose.clone();
                out.push(Cell {
                    key: id("no picture"),
                    title: n.clone(),
                    icon: "paintbrush",
                    act: act(move |a| {
                        a.close(true);
                        a.settle();
                        c(a, None);
                    }),
                    ..Default::default()
                });
            }
            let mut l: Vec<File> = a.v.pictures().filter(|f| ext(&f.path) != "svg" && fits(&f.path, &w)).cloned().collect();
            l.sort_by(|a, b| b.time.cmp(&a.time).then_with(|| natural(&a.path, &b.path)));
            for f in l.into_iter().take(240) {
                let src = a.file_src(&f.path);
                if a.pics.failed(&src, Size::Card) {
                    continue;
                }
                let (c, p) = (choose.clone(), f.path.clone());
                out.push(Cell {
                    key: id(("picture cell", &f.path)),
                    title: stem(&f.path).into(),
                    src: Some(src),
                    at: (0.5, 0.3),
                    act: act(move |a| {
                        a.close(true);
                        a.settle();
                        c(a, Some(&p));
                    }),
                    ..Default::default()
                });
            }
            out
        })
        .filter("Find a picture by name")
        .empty("No picture with that name. You can also drop one here.")
        .takes(move |a, l| take(a, l))
        .pastes(paste.clone())
        .button("monitor-up", "From this computer", own)
        .button("clipboard-paste", "Paste", paste);
        self.open(b);
    }
    pub fn choose_cover(&mut self, path: &str) {
        let p = path.to_string();
        let none = self.v.cover_of(path).map(|_| "A painting");
        self.picture_box(&format!("A picture for {}", stem(path)), stem(path), none, move |a, pic| a.set_cover(&p, pic));
    }
    pub fn choose_welcome(&mut self) {
        let none = (!self.s.welcome.is_empty()).then_some("A painted sky");
        self.picture_box("Background of the overview", "Welcome", none, |a, p| {
            let was = std::mem::replace(&mut a.s.welcome, p.unwrap_or("").into());
            a.s.dirty = true;
            a.renew_home();
            a.sound(Sound::Choose);
            a.undo_with("The background is as it was.".into(), move |a| {
                a.s.welcome = was.clone();
                a.s.dirty = true;
                a.renew_home();
                true
            });
        });
    }
    fn choose_logo(&mut self, path: &str) {
        let p = path.to_string();
        self.picture_box(&format!("A logo for {}", stem(path)), stem(path), None, move |a, pic| {
            let v = pic.map(|x| format!("[[{x}]]"));
            if a.change(&p, "The logo is gone again.", |t| Some(with_prop(t, "logo", v.as_deref()))) {
                a.sound(Sound::Choose);
            }
        });
    }
    fn choose_song(&mut self, path: &str) {
        let l = self.os.choose(
            "Choose a song",
            false,
            &[("Music", "*.mp3;*.m4a;*.wav;*.flac;*.ogg;*.wma")],
            false,
            Some(&crate::win::env_path("USERPROFILE", "Music")),
        );
        let Some(f) = l.first() else { return };
        let Some(q) = self.copy_in(f, stem(path)) else { return };
        let v = format!("[[{q}]]");
        if self.change(path, "The song is gone again.", |t| Some(with_prop(t, "song", Some(&v)))) {
            self.sound(Sound::Choose);
            self.toasts.with("music", format!("{} plays while {} is open.", stem(&q), stem(path)), Act::None);
        }
    }
    /// Gives a game or program another picture, or the usual one again.
    fn dress(&mut self, id_: &str, p: Option<&str>) {
        let was = match p {
            Some(p) => self.s.covers.insert(id_.into(), p.into()),
            None => self.s.covers.remove(id_),
        };
        self.s.dirty = true;
        self.look_again();
        self.sound(Sound::Choose);
        let k = id_.to_string();
        self.undo_with("The picture is as it was.".into(), move |a| {
            match &was {
                Some(w) => {
                    a.s.covers.insert(k.clone(), w.clone());
                }
                None => {
                    a.s.covers.remove(&k);
                }
            }
            a.s.dirty = true;
            a.look_again();
            true
        });
    }
    /// Another painting for a note: other colours and other shapes.
    pub fn paint_other(&mut self, path: &str) {
        let was = self.s.covers.get(path).cloned();
        let n = was
            .as_deref()
            .and_then(|c| c.strip_prefix("paint:"))
            .and_then(|c| c.split(':').nth(1))
            .and_then(|n| n.parse::<usize>().ok())
            .unwrap_or(0)
            + 1;
        let pal = crate::world::luck(12);
        self.s.covers.insert(path.into(), format!("paint:{pal}:{n}"));
        self.s.dirty = true;
        self.renew();
        self.sound(Sound::Choose);
        let p = path.to_string();
        self.undo_with("The painting is as it was.".into(), move |a| {
            match &was {
                Some(w) => {
                    a.s.covers.insert(p.clone(), w.clone());
                }
                None => {
                    a.s.covers.remove(&p);
                }
            }
            a.s.dirty = true;
            true
        });
        let p = path.to_string();
        self.toasts.hurry(self.t);
        self.toasts.with("palette", "Painted. Press here for yet another one.", act(move |a| a.paint_other(&p)));
    }

    /* ---------- Choosing ---------- */

    pub fn edit_widgets(&mut self) {
        let b = Chooser::new("widgets", "What should the overview show?", 860.0, (250.0, 74.0), |a, _| {
            WIDGETS
                .iter()
                .filter(|w| w.0 != "study" || a.things.site().is_some())
                .map(|(k, name, icon, about)| Cell {
                    key: id(("widget cell", k)),
                    title: name.to_string(),
                    about: about.to_string(),
                    icon,
                    on: Some(a.s.widgets.iter().any(|w| w == k)),
                    act: act(move |a| {
                        if let Some(i) = a.s.widgets.iter().position(|w| w == k) {
                            a.s.widgets.remove(i);
                            a.sound(Sound::Untick);
                        } else {
                            a.s.widgets.push(k.to_string());
                            a.sound(Sound::Tick);
                        }
                        a.s.dirty = true;
                        a.renew();
                    }),
                    ..Default::default()
                })
                .collect()
        })
        .about("They appear in the order you switch them on. One with nothing to show stays away until it has.");
        self.open(b);
    }
    pub fn choose_kind(&mut self, name: Option<&str>) {
        self.choose_kind_at(name, None);
    }
    /// pin: where it goes on the map.
    pub fn choose_kind_at(&mut self, name: Option<&str>, pin: Option<(f32, f32)>) {
        let name = name.map(String::from);
        let title = match &name {
            Some(n) => format!("What is {n}?"),
            None => "What are you adding?".into(),
        };
        let b = Chooser::new("kinds", &title, 860.0, (176.0, 158.0), move |_, _| {
            KINDS
                .iter()
                .map(|k| {
                    let name = name.clone();
                    Cell {
                        key: id(("kind cell", k.id)),
                        title: k.one.into(),
                        about: k.about.into(),
                        icon: k.icon,
                        src: Some(Src::Paint(k.art, k.many.into(), None)),
                        at: (0.5, 0.5),
                        act: act(move |a| {
                            a.close(true);
                            a.settle();
                            a.new_note_with(k.id, name.as_deref(), "", pin);
                        }),
                        ..Default::default()
                    }
                })
                .collect()
        });
        self.open(b);
    }
    pub fn add_website(&mut self) {
        self.open(
            Form::new("website", "Add a website", "Add")
                .icon("globe")
                .field("Address, such as youtube.com", 1)
                .field("Name (you can leave this empty)", 1)
                .says(|_, _| "It opens here in the app. If a site needs your Google sign-in, its tile can open it in your browser.".into())
                .save(|a, f| {
                    let u = f.text(0).trim().to_string();
                    if u.is_empty() || u.contains(char::is_whitespace) || !u.contains('.') {
                        return Err("That doesn't look like an address. It should be something like youtube.com.".into());
                    }
                    let u = if u.contains("://") { u } else { format!("https://{u}") };
                    let name = f.text(1).trim().to_string();
                    a.add_things(&[u.clone()], false);
                    if !name.is_empty()
                        && let Some(o) = a.s.own.iter_mut().find(|o| o.target.trim_end_matches('/') == u.trim_end_matches('/'))
                    {
                        o.title = name;
                        a.renew_own();
                        a.renew_home();
                    }
                    a.sound(Sound::Saved);
                    Ok(())
                }),
        );
    }
    /// Choose one of some notes by its picture. other: a first choice that isn't a note.
    pub fn note_box(
        &mut self,
        title: &str,
        list: Vec<String>,
        other: Option<(&'static str, &str, Act)>,
        choose: impl Fn(&mut App, &str) + 'static,
    ) {
        let choose = Rc::new(choose);
        let other = other.map(|o| (o.0, o.1.to_string(), o.2));
        let b = Chooser::new("notes", title, 1080.0, (176.0, 138.0), move |a, find| {
            let w = words_of(find);
            let mut out = vec![];
            if let (Some((icon, l, f)), true) = (&other, w.is_empty()) {
                let f = f.clone();
                out.push(Cell {
                    key: id("other"),
                    title: l.clone(),
                    icon,
                    act: act(move |a| {
                        a.close(true);
                        a.settle();
                        a.run(f.clone(), 0);
                    }),
                    ..Default::default()
                });
            }
            for p in list.iter().filter(|p| fits(stem(p), &w)).take(120) {
                let i = a.note_item(p);
                let (c, q) = (choose.clone(), p.clone());
                out.push(Cell {
                    key: id(("note cell", p)),
                    title: i.title.clone(),
                    src: Some(i.picture().clone()),
                    at: a.focal(p),
                    act: act(move |a| {
                        a.close(true);
                        a.settle();
                        c(a, &q);
                    }),
                    ..Default::default()
                });
            }
            out
        })
        .filter("Find a note by name")
        .empty("No note with that name.");
        self.open(b);
    }
    /// How a note was before. One press shows it, another brings it back.
    pub fn older(&mut self, path: &str) {
        let l = self.v.versions(path);
        if l.is_empty() {
            return self.toasts.with("history", "Nothing was changed here with this app yet, so there are no older versions.", Act::None);
        }
        let p = path.to_string();
        let b = Chooser::new("versions", &format!("Older versions of {}", stem(path)), 860.0, (380.0, 74.0), move |a, _| {
            l.iter()
                .take(60)
                .map(|(when, file)| {
                    let t = stamp(when);
                    let size = std::fs::read_to_string(file).unwrap_or_default().split_whitespace().count();
                    let (p, f, w) = (p.clone(), file.clone(), format!("{}, {}", capital(&long_date(t)), clock(t)));
                    Cell {
                        key: id(("version", file)),
                        title: capital(&time_ago(t, a.now)),
                        about: format!("{w}   ·   {}", amount(size, "word")),
                        icon: "history",
                        on: None,
                        act: act(move |a| {
                            let Ok(text) = std::fs::read_to_string(&f) else { return a.toasts.problem("That version can't be read.") };
                            let (q, t2) = (p.clone(), text.clone());
                            let paper = Paper::new(stem(&p), &w, &text).button(
                                "Bring it back",
                                true,
                                act(move |a| {
                                    a.close(true);
                                    a.settle();
                                    a.close(true);
                                    a.settle();
                                    let t = t2.clone();
                                    if a.change(&q, "The note is as it was before.", |_| Some(t)) {
                                        a.sound(Sound::Saved);
                                        a.toasts.with(
                                            "history",
                                            "That version is back. The one before it is kept as well.",
                                            act(|a| a.undo()),
                                        );
                                    }
                                }),
                            );
                            a.open(paper);
                        }),
                        ..Default::default()
                    }
                })
                .collect()
        })
        .about("A copy is kept before every change you make here. The newest is first.");
        self.open(b);
    }

    /* ---------- Dropping ---------- */

    /// Something was dropped on the menu: pictures can go to a note, everything else becomes a tile.
    pub fn dropped(&mut self, l: Vec<String>, x: f32, y: f32) {
        if l.is_empty() {
            return;
        }
        let games = self.home.tab == "Games";
        if let Some(t) = l[0].strip_prefix("text:") {
            let t = t.trim().to_string();
            if t.is_empty() {
                return;
            }
            self.drafts.insert("quick".into(), vec![t]);
            return self.quick_note();
        }
        if l.len() == 1 && l[0].to_lowercase().ends_with(".bowerpack") {
            return self.open_pack(&l[0]);
        }
        if l.iter().all(|p| crate::player::is_song(p)) && !l[0].starts_with("text:") {
            return self.play_files(&l);
        }
        if self.home.tab == MEDIA && self.views.iter().all(|v| v.closing) {
            if l.iter().all(|p| std::path::Path::new(p).is_dir()) {
                for f in &l {
                    self.add_this_album(f);
                }
                return;
            }
            if l.len() == 1 && (is_film(&l[0]) || is_picture(&l[0].replace('\\', "/")) && ext(&l[0]) != "svg") {
                let (p, q) = (l[0].clone(), format!("media:{}", l[0]));
                let film = is_film(&p);
                let mut o = Options::new(last(&p.replace('\\', "/")), r(x, y - 8.0, 1.0, 1.0));
                let p2 = p.clone();
                o.add(if film { "play" } else { "expand" }, if film { "Play" } else { "Show" }, move |a| a.open_media(&p2, None));
                if !film {
                    let p2 = p.clone();
                    o.add("palette", "Colours of this picture", move |a| a.open_colours(Some(&p2)));
                    o.add("file-plus", "Put it in a note…", move |a| a.picture_to_note(&p));
                }
                if !self.s.pinned.contains(&q) {
                    o.add("pin", "Pin to Today", move |a| a.pin(&q));
                }
                return self.open(o);
            }
        }
        let pics: Vec<String> = l.iter().filter(|p| is_picture(&p.replace('\\', "/"))).cloned().collect();
        let under = self.ui.under(x, y).map(|s| s.id);
        let on = self.home.items.iter().find(|i| Some(tile_id(&i.id)) == under).or(self.selected()).cloned();
        if self.views.iter().any(|v| !v.closing)
            || pics.len() < l.len()
            || on.as_ref().is_none_or(|i| matches!(i.what, What::More | What::Library | What::Todos | What::Empty))
        {
            self.add_things(&l, games);
            return;
        }
        let i = on.unwrap();
        let mut o = Options::new(
            &if pics.len() == 1 { last(&pics[0].replace('\\', "/")).to_string() } else { amount(pics.len(), "picture") },
            r(x, y - 8.0, 1.0, 1.0),
        );
        match &i.what {
            What::Welcome => {
                let f = pics[0].clone();
                o.add("image", "Use it as the background", move |a| {
                    if let Some(p) = a.copy_in(&f, "Welcome") {
                        a.v.refresh();
                        a.s.welcome = p;
                        a.s.dirty = true;
                        a.renew_home();
                        a.sound(Sound::Choose);
                    }
                });
            }
            What::Note(p) => {
                let (q, f) = (p.clone(), pics[0].clone());
                if p != "Inbox.md" {
                    o.add("image", &format!("Use it as the picture of {}", i.title), move |a| {
                        if let Some(c) = a.copy_in(&f, stem(&q)) {
                            a.v.refresh();
                            a.set_cover(&q, Some(&c));
                        }
                    });
                }
                let (q, f) = (p.clone(), pics.clone());
                o.add("file-plus", &format!("Put it in {}", i.title), move |a| {
                    let n = a.put_pictures(&q, &f);
                    if n > 0 {
                        a.sound(Sound::Saved);
                        let q2 = q.clone();
                        a.toasts.with(
                            "image",
                            format!("{} added to {}.", capital(&amount(n, "picture")), stem(&q)),
                            act(move |a| a.open_note(&q2, None)),
                        );
                    }
                });
                if self.v.is_class(p) {
                    let (q, f) = (p.clone(), pics.clone());
                    o.add("camera", "It's a photo of the board", move |a| a.board_photo(&q, f.clone()));
                }
            }
            What::Thing(t) => {
                let (k, f) = (t.id.clone(), pics[0].clone());
                o.add("image", &format!("Use it as the picture of {}", i.title), move |a| {
                    if let Some(c) = a.copy_in(&f, "Bowerbird") {
                        a.v.refresh();
                        a.dress(&k, Some(&c));
                    }
                });
            }
            _ => {}
        }
        if pics.len() == 1 && ext(&pics[0]) != "svg" {
            let f = pics[0].clone();
            o.add("palette", "Take its colours", move |a| a.open_colours(Some(&f)));
        }
        o.gap();
        o.add("square-plus", "Make a tile of it", move |a| {
            a.add_things(&l, games);
        });
        self.open(o);
    }
}
