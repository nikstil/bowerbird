//! The home screen: sections at the top, a row of tiles, and everything about the selected one below it.
use crate::{
    app::*,
    base::*,
    cross::*,
    gfx::*,
    media::{MEDIA, One},
    pics::*,
    player::MUSIC,
    sounds::Sound,
    things::Thing,
    tools::TOOLS,
    ui::*,
    vault::*,
    world,
};
use std::{collections::HashMap, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Welcome,
    Note(String),
    Todos,
    Library,
    More,
    Empty,
    Thing(Rc<Thing>),
    /// An album in Media.
    Album(String),
    /// A picture or a film.
    Shot(Rc<One>),
    /// What plays right now.
    Music,
    /// Your own songs.
    Songs,
    /// Something in the section Tools.
    Tool(&'static str),
    /// A place in the category Settings.
    Place(usize),
}
/// A tile.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub id: String,
    pub title: String,
    pub what: What,
    pub section: String,
    pub index: bool,
    pub label: String,
    pub icon: &'static str,
    pub art: Src,
    pub cover: Option<Src>,
    pub named: bool,
    pub pinned: bool,
    pub fixed: bool,
    pub tasks: (usize, usize),
    pub text: String,
}
impl Item {
    pub fn path(&self) -> Option<&str> {
        match &self.what {
            What::Note(p) => Some(p),
            _ => None,
        }
    }
    pub fn thing(&self) -> Option<&Rc<Thing>> {
        match &self.what {
            What::Thing(t) => Some(t),
            _ => None,
        }
    }
    /// What the background shows.
    pub fn scene(&self) -> Src {
        if let Some(t) = self.thing()
            && let Some(h) = &t.hero
        {
            return h.clone();
        }
        self.cover.clone().unwrap_or_else(|| self.art.clone())
    }
    pub fn picture(&self) -> &Src {
        self.cover.as_ref().unwrap_or(&self.art)
    }
    pub fn can_pin(&self) -> bool {
        !matches!(self.what, What::Welcome | What::More | What::Empty)
    }
}

pub struct Button {
    pub key: u64,
    pub label: String,
    pub icon: Option<&'static str>,
    pub act: Act,
}
pub struct Row {
    pub key: &'static str,
    pub title: String,
    pub widgets: bool,
    pub cards: Vec<Card>,
}
pub struct Card {
    pub key: u64,
    /// Width in a window of 1600, and at least so many points.
    pub wide: (f32, f32),
    pub face: Face,
    pub act: Act,
    pub alt: Act,
    pub todo: Option<Todo>,
}
pub enum Face {
    /// The plan for today: what's next, when, and every block from the first to the last hour. Times are minutes.
    Plan {
        next: String,
        when: String,
        blocks: Vec<(i32, i32, bool)>,
        left: usize,
    },
    Words {
        kicker: String,
        text: String,
    },
    Count {
        kicker: String,
        n: usize,
    },
    Note {
        kicker: String,
        title: String,
        src: Src,
        at: (f32, f32),
    },
    Todo {
        from: Option<String>,
    },
    Exam(Exam),
    Chapter {
        c: Chapter,
        here: bool,
    },
    Thing {
        icon: &'static str,
        about: String,
        title: String,
    },
    Picture {
        src: Src,
    },
    Film {
        src: Src,
        secs: f32,
    },
    /// Draws itself: where, how much it's pointed at, and how round.
    Own(std::rc::Rc<dyn Fn(&mut App, R, f32, f32)>),
    Continue {
        title: String,
        line: String,
        src: Src,
    },
    Next {
        list: Vec<Todo>,
        all: usize,
    },
    Exams {
        first: Exam,
        then: Option<Exam>,
    },
    Week {
        days: [(usize, usize); 7],
        line: String,
    },
    Question(String),
    /// What to learn today: how many, from which deck, how much of it you know and its first question.
    Cards {
        n: usize,
        deck: String,
        known: f32,
        front: String,
    },
    World {
        n: usize,
        kinds: Vec<(&'static str, usize)>,
    },
    Trophy {
        rank: &'static str,
        name: String,
        goal: String,
        have: usize,
        need: usize,
    },
    Inbox(usize),
    Day {
        title: String,
        src: Src,
    },
    Site {
        title: String,
        line: String,
        icon: Src,
    },
    Music,
    Studied,
    /// A board, small.
    Board {
        path: String,
    },
    Palette {
        name: String,
        colours: Vec<String>,
    },
    Font {
        name: String,
    },
}
#[derive(Default)]
pub struct Info {
    pub id: String,
    pub meta: String,
    pub title: String,
    pub text: String,
    pub logo: Option<Src>,
    pub buttons: Vec<Button>,
    pub rows: Vec<Row>,
}

#[derive(Default)]
pub struct Home {
    /// What a blade shows: its category, the names in it and when they were read.
    pub peek: (String, Vec<String>, u64),
    pub tab: String,
    pub tabs: Vec<String>,
    pub items: Rc<Vec<Item>>,
    pub at: usize,
    pub info: Rc<Info>,
    old: Option<(Rc<Info>, f64)>,
    shown: f64,
    pub deep: usize,
    pub trail: Vec<(String, String)>,
    pub done: HashMap<String, Todo>,
    order: Vec<String>,
    pub moving: Option<(String, Vec<String>)>,
    entered: f64,
    scrolls: HashMap<&'static str, Scroll>,
    last_focus: u64,
    xs: HashMap<String, f32>,
    slid: HashMap<String, (f32, f64)>,
    drag_x: f32,
    pub instant: bool,
    tabs_scroll: Scroll,
    pub wheel_at: f64,
    /// How far you pulled towards the next row.
    rolled: f32,
    /// While you turn the row of tiles with the mouse: how many tiles are left of the screen, and in which place the one you're on stays.
    turn: Option<(f32, f32)>,
    /// How many are left of the screen since then.
    kept: Option<f32>,
    /// Which way you went last: -1 left, 1 right.
    pub side: f32,
    /// Home itself: the categories.
    pub cross: Cross,
}
impl Home {
    pub fn entered(&self) -> f64 {
        self.entered
    }
    pub fn shown(&self) -> f64 {
        self.shown
    }
}
/// The sun or the moon, and the colours that go with it.
pub fn sky(hour: i64) -> (&'static str, usize) {
    match hour {
        0..6 => ("moon", 1),
        6..11 => ("sunrise", 10),
        11..17 => ("sun", 11),
        17..21 => ("sunset", 6),
        _ => ("moon", 1),
    }
}
pub const HOME: &str = "Home";
/// The menu only shows the first few to-dos, so it needn't look at more than these.
const FIRST: usize = 100;
pub fn tile_id(id_: &str) -> u64 {
    id(("tile", id_))
}

pub fn greeting(name: &str, hour: i64) -> String {
    format!(
        "{}{}",
        match hour {
            5..12 => "Good morning",
            12..18 => "Good afternoon",
            _ => "Good evening",
        },
        if name.trim().is_empty() { String::new() } else { format!(", {}", name.trim()) }
    )
}
/// One or two sentences about what matters today.
pub fn today_in_words(todos: &[Todo], exams: &[Exam], now: i64, world: bool) -> String {
    let count = |f: &dyn Fn(Level) -> bool| todos.iter().filter(|t| f(t.level(now))).count();
    let (late, soon) = (count(&|l| l == Level::Late), count(&|l| l == Level::Now || l == Level::Soon));
    let are = |n: usize| if n == 1 { "is" } else { "are" };
    let mut out: Vec<String> = vec![];
    let exam = exams.first().map(|e| (&e.title, days_between(now, e.due.at)));
    if let Some((t, 0)) = exam {
        out.push(format!("Your {t} exam is today. Good luck!"));
    }
    if let Some((t, 1)) = exam {
        out.push(format!("Your {t} exam is tomorrow."));
    }
    let due: Vec<String> = [
        (late > 0).then(|| format!("{} {} overdue", amount(late, "to-do"), are(late))),
        (soon > 0)
            .then(|| format!("{} {} due in the next 7 days", if late > 0 { soon.to_string() } else { amount(soon, "to-do") }, are(soon))),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !due.is_empty() {
        out.push(format!("{}.", due.join(" and ")));
    }
    if let Some((t, d @ 2..=60)) = exam {
        out.push(format!("Your {t} exam is in {d} days."));
    }
    if out.is_empty() {
        format!("Nothing is due in the next 7 days.{}", if world { " You could work on your world." } else { "" })
    } else {
        out.join(" ")
    }
}

impl App {
    /* ---------- Which tiles there are ---------- */

    /// The tile of a note.
    pub fn note_item(&self, path: &str) -> Item {
        let section = self.v.section_of(path).unwrap_or_default();
        let (label, icon, art, palette) = style(&section);
        let index = !section.is_empty() && path == index_path(&section);
        let kind = if index { None } else { self.v.kind_of(path) };
        let title = stem(path).to_string();
        let e = ext(path);
        let label = if e != "md" {
            if is_picture(path) { "Picture".into() } else { type_name(&e) }
        } else if index {
            String::new()
        } else if let Some(k) = kind {
            k.one.into()
        } else if section == "School" && !self.v.is_class(path) {
            "Lecture".into()
        } else {
            label
        };
        let tasks = self.v.note(path).map_or((0, 0), |n| (n.open(), n.done()));
        let own = self.s.covers.get(path).and_then(|c| c.strip_prefix("paint:")).map(|c| c.split_once(':').unwrap_or((c, "0")));
        let pal = own.and_then(|n| n.0.parse().ok());
        let seed = own.filter(|n| n.1 != "0").map_or(title.clone(), |n| format!("{title} {}", n.1));
        Item {
            id: path.into(),
            art: Src::Paint(kind.map_or(art, |k| k.art), seed, pal.or(if index { palette } else { None })),
            cover: self.v.cover_of(path).filter(|p| ext(p) != "svg").map(|p| self.file_src(&p)),
            title,
            what: What::Note(path.into()),
            section,
            index,
            label,
            icon: kind.map_or(icon, |k| k.icon),
            named: !index,
            pinned: self.s.pinned.iter().any(|p| p == path),
            fixed: false,
            tasks,
            text: String::new(),
        }
    }
    pub fn thing_item(&self, t: &Rc<Thing>) -> Item {
        Item {
            id: t.id.clone(),
            title: t.title.clone(),
            section: t.sort.section().into(),
            index: false,
            label: t.sort.label().into(),
            icon: t.sort.icon(),
            art: t.art.clone(),
            cover: t.cover.clone(),
            named: t.cover.is_none() && t.face.is_none(),
            pinned: self.s.pinned.contains(&t.id),
            fixed: false,
            tasks: (0, 0),
            text: String::new(),
            what: What::Thing(t.clone()),
        }
    }
    pub fn plain_item(&self, id: &str, title: &str, what: What, icon: &'static str, art: &'static str, palette: Option<usize>) -> Item {
        Item {
            id: id.into(),
            title: title.into(),
            what,
            section: String::new(),
            index: false,
            label: String::new(),
            icon,
            art: Src::Paint(art, title.into(), palette),
            cover: None,
            named: false,
            pinned: self.s.pinned.iter().any(|p| p == id),
            fixed: false,
            tasks: (0, 0),
            text: String::new(),
        }
    }
    pub fn welcome(&self) -> Item {
        let (icon, palette) = sky(hour(self.now));
        Item {
            cover: Some(&self.s.welcome).filter(|w| self.v.has(w)).map(|w| self.file_src(w)),
            fixed: true,
            ..self.plain_item("welcome", "Overview", What::Welcome, icon, "horizon", Some(palette))
        }
    }
    fn extras(&self) -> Vec<Item> {
        let mut l = vec![Item { tasks: (0, 0), ..self.plain_item("todos", "To-dos", What::Todos, "list-checks", "contours", Some(4)) }];
        if self.v.has("Inbox.md") {
            l.push(Item {
                named: false,
                text: "Quick notes you'll sort later.".into(),
                ..self.plain_item("Inbox.md", "Inbox", What::Note("Inbox.md".into()), "inbox", "lights", Some(1))
            });
        }
        l.push(Item {
            text: "Every note you have, section by section.".into(),
            ..self.plain_item("library", "All notes", What::Library, "library", "ribbons", Some(0))
        });
        l
    }
    /// Any tile by its name, if it still exists.
    pub fn item_of(&self, id: &str) -> Option<Item> {
        if id == "music:now" {
            return self.music_item();
        }
        if id == "songs" {
            return self.music_items().pop();
        }
        if id.starts_with("album:") || id.starts_with("media:") {
            return self.media_item(id);
        }
        if let Some(t) = id.strip_prefix("tool:") {
            return self.tool_item(t);
        }
        if let Some(x) = self.extras().into_iter().find(|x| x.id == id) {
            return Some(x);
        }
        if let Some(t) = self.things.find(id) {
            return Some(self.thing_item(t));
        }
        (self.v.note(id).is_some()).then(|| self.note_item(id))
    }
    /// Notes, games and tiles you used last, the latest first.
    pub fn recents(&self) -> Vec<(String, i64)> {
        let mut l: Vec<(String, i64)> = self.facts.recent.iter().filter_map(|p| Some((p.clone(), self.v.note(p)?.time))).collect();
        for t in self.things.all() {
            if t.played > 0 && !self.s.hidden.contains(&t.id) {
                l.push((t.id.clone(), t.played));
            }
        }
        for (id, at) in &self.s.opened {
            if let Some(e) = l.iter_mut().find(|e| e.0 == *id) {
                e.1 = e.1.max(*at);
            } else if self.things.find(id).is_some() {
                l.push((id.clone(), *at));
            }
        }
        l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        l
    }
    pub fn items_for(&self, tab: &str, keep: Option<&str>) -> Vec<Item> {
        if tab == HOME {
            return self.options_for(self.cat(), keep);
        }
        let pins: Vec<Item> = self.s.pinned.iter().filter_map(|p| self.item_of(p)).collect();
        let mut items: Vec<Item>;
        if tab == TODAY {
            // What's due comes first, then what you keep at hand, then what you used last.
            let (first, rest): (Vec<Item>, Vec<Item>) = self.extras().into_iter().filter(|x| !x.pinned).partition(|x| x.id != "library");
            items = vec![self.welcome()];
            items.extend(first.iter().filter(|x| x.id == "todos" && !self.s.pinned.contains(&x.id)).cloned());
            items.extend(pins.iter().cloned().map(|i| Item { pinned: true, ..i }));
            for x in first {
                if !items.iter().any(|i| i.id == x.id) {
                    items.push(x);
                }
            }
            let mut n = 0;
            for (id, _) in self.recents() {
                if items.iter().any(|i| i.id == id) || self.v.is_index(&id) {
                    continue;
                }
                if n < 14 || keep == Some(&id) {
                    if let Some(i) = self.item_of(&id) {
                        items.push(i);
                        n += 1;
                    }
                }
            }
            items.extend(rest.into_iter().filter(|x| !self.s.pinned.contains(&x.id)));
            items.extend(self.tool_item("sky:Days").map(|i| Item { fixed: true, ..i }));
        } else if tab == MEDIA {
            items = self.media_items();
        } else if tab == TOOLS {
            items = self.grouped();
        } else if tab == MUSIC {
            items = self.music_items();
        } else if tab == "Games" || tab == "Apps" {
            let mut list: Vec<Item> =
                self.things.of(tab == "Games").filter(|t| !self.s.hidden.contains(&t.id)).map(|t| self.thing_item(t)).collect();
            let used: HashMap<&str, i64> = self.s.opened.iter().map(|o| (o.0.as_str(), o.1)).collect();
            let when = |i: &Item| i.thing().map_or(0, |t| t.played).max(used.get(i.id.as_str()).copied().unwrap_or(0));
            let place = |i: &Item| self.s.pinned.iter().position(|p| *p == i.id).unwrap_or(usize::MAX);
            list.sort_by(|a, b| place(a).cmp(&place(b)).then(when(b).cmp(&when(a))));
            let n = list.len();
            items = list;
            if n > 10 {
                items.push(Item {
                    section: tab.into(),
                    text: "See them all at once.".into(),
                    ..self.plain_item(
                        &format!("all:{tab}"),
                        &if tab == "Games" { format!("All {n} games") } else { format!("All {n} tiles") },
                        What::More,
                        "layout-grid",
                        if tab == "Games" { "facets" } else { "weave" },
                        Some(0),
                    )
                });
            }
            items.push(Item {
                text: if tab == "Games" {
                    "Drop a game or its shortcut here, and it becomes a tile."
                } else {
                    "Drop a program, website, folder or file here, and it becomes a tile."
                }
                .into(),
                ..self.plain_item(
                    &format!("add:{tab}"),
                    if tab == "Games" { "Add a game" } else { "Add a tile" },
                    What::Empty,
                    "plus",
                    "aurora",
                    Some(if tab == "Games" { 2 } else { 1 }),
                )
            });
        } else {
            let index = index_path(tab);
            items = if self.v.has(&index) { vec![Item { fixed: true, ..self.note_item(&index) }] } else { vec![] };
            let own = |i: &Item| i.path().is_some_and(|p| p.starts_with(&format!("{tab}/")) && p != index);
            items.extend(pins.into_iter().filter(own));
            let mut rest: Vec<String> = self.v.notes_in(tab);
            let when: HashMap<String, i64> = self.recents().into_iter().collect();
            rest.sort_by_key(|p| std::cmp::Reverse(when.get(p).copied().unwrap_or(0)));
            let (total, first) = (rest.len(), items.len());
            let mut n = 0;
            for p in rest {
                if items.iter().any(|i| i.id == p) {
                    continue;
                }
                if n < 24 || keep == Some(&p) {
                    items.push(self.note_item(&p));
                }
                n += 1;
            }
            // The picture of this part of your notes comes after the few you worked on last.
            if total > 0
                && let Some(i) = self.tool_item(&format!("sky:{tab}"))
            {
                items.insert((first + 3).min(items.len()), Item { fixed: true, ..i });
            }
            let (_, icon, art, _) = style(tab);
            if n > 24 {
                items.push(Item {
                    section: tab.into(),
                    text: "See everything in this section as a grid.".into(),
                    ..self.plain_item(&format!("all:{tab}"), &format!("All {total} notes"), What::More, "layout-grid", art, None)
                });
            }
            if items.is_empty() {
                items.push(Item {
                    text: "Nothing here yet. Notes you put in this folder will show up here.".into(),
                    ..self.plain_item(&format!("empty:{tab}"), last(tab), What::Empty, icon, art, None)
                });
            }
        }
        items
    }

    /* ---------- What the selected tile says ---------- */

    /// Open to-dos plus the ones you just ticked off, in the order they were in.
    pub fn with_done(&mut self, open: Vec<Todo>, path: Option<&str>) -> Vec<Todo> {
        for t in &open {
            self.home.done.remove(&t.id());
        }
        let mut all = open;
        all.extend(self.home.done.values().filter(|t| path.is_none_or(|p| t.path == p)).cloned());
        let order: HashMap<String, usize> = self.home.order.iter().enumerate().map(|(i, s)| (s.clone(), i)).collect();
        all.sort_by_key(|t| (order.get(&t.id()).copied().unwrap_or(usize::MAX), t.due.map_or(i64::MAX, |d| d.at)));
        self.home.order = all.iter().map(|t| t.id()).collect();
        all
    }
    pub fn todo_cards(&self, todos: Vec<Todo>, from: bool) -> Vec<Card> {
        todos
            .into_iter()
            .map(|t| {
                let (p, line) = (t.path.clone(), t.line);
                Card {
                    key: id(("todo", t.id())),
                    wide: (290.0, 190.0),
                    face: Face::Todo { from: from.then(|| stem(&t.path).to_string()) },
                    act: act(move |a| a.open_note(&p, Some(line))),
                    alt: {
                        let t = t.clone();
                        act(move |a| a.todo_options(t.clone()))
                    },
                    todo: Some(t),
                }
            })
            .collect()
    }
    pub fn exam_card(&self, e: &Exam) -> Card {
        let p = e.path.clone();
        Card {
            key: id(("exam", &e.title)),
            wide: (236.0, 140.0),
            face: Face::Exam(e.clone()),
            act: act(move |a| a.open_note(&p, None)),
            alt: Act::None,
            todo: None,
        }
    }
    pub fn card(key: impl std::hash::Hash, wide: (f32, f32), face: Face, act: Act) -> Card {
        Card { key: id(key), wide, face, act, alt: Act::None, todo: None }
    }
    /// A card with another note's picture, which leads to that note.
    fn note_card(&self, key: &str, kicker: &str, path: &str) -> Card {
        let i = self.note_item(path);
        let (p, q) = (path.to_string(), path.to_string());
        let at = self.focal(path);
        Card {
            alt: act(move |a| {
                let i = a.note_item(&q);
                a.options(i, false)
            }),
            ..Self::card(
                (key, path),
                (196.0, 130.0),
                Face::Note { kicker: kicker.into(), title: i.title.clone(), src: i.picture().clone(), at },
                act(move |a| a.follow(&p)),
            )
        }
    }
    /// Which part of a note's picture stays in view.
    pub fn focal(&self, id: &str) -> (f32, f32) {
        self.s.focal.get(id).copied().unwrap_or(if id.starts_with("steam:") || id.starts_with("gog:") { (0.5, 0.0) } else { (0.5, 0.3) })
    }

    fn info_for(&mut self, item: &Item) -> Info {
        let facts = self.facts.clone();
        let now = self.now;
        let mut info = Info { id: item.id.clone(), title: item.title.clone(), text: item.text.clone(), ..Default::default() };
        let it = item.clone();
        let button =
            |label: &str, icon: Option<&'static str>, act: Act| Button { key: id(("button", label, icon)), label: label.into(), icon, act };
        let more = {
            let it = it.clone();
            button("", Some("ellipsis"), act(move |a| a.options(it.clone(), true)))
        };
        match &item.what {
            What::Welcome => {
                info.meta = long_date(now);
                info.title = greeting(&self.s.name, hour(now));
                info.text = if self.v.gone {
                    "The folder with your notes isn't there right now, so nothing can be saved in it. As soon as it's back, everything works again.".into()
                } else {
                    today_in_words(&facts.todos, &facts.exams, now, self.home.tabs.iter().any(|t| t == "World"))
                };
                info.buttons = vec![];
                if facts.exams.iter().any(|e| (0..90).contains(&days_between(now, e.due.at))) {
                    info.buttons.push(button("Study now", Some("graduation-cap"), act(|a| a.open_session(None))));
                }
                info.buttons.push(button("Edit widgets", Some("layout-dashboard"), act(|a| a.edit_widgets())));
                let (n, all) = self.news_tried();
                if n < all / 2 {
                    info.buttons.push(button("What's new", Some("sparkles"), act(|a| a.open_news())));
                } else {
                    info.buttons.push(button("Change background", Some("image"), act(|a| a.choose_welcome())));
                }
                let mut cards = vec![];
                for w in self.s.widgets.clone() {
                    match self.daily_cards(&w) {
                        Some(l) => cards.extend(l),
                        None => cards.extend(self.widget(&w, &facts)),
                    }
                }
                info.rows.push(Row { key: "widgets", title: String::new(), widgets: true, cards });
            }
            What::Todos => {
                let n = facts.todos.len();
                let (late, soon) = (
                    facts.todos.iter().filter(|t| t.level(now) == Level::Late).count(),
                    facts.todos.iter().filter(|t| matches!(t.level(now), Level::Now | Level::Soon)).count(),
                );
                if n > 0 {
                    info.meta = amount(n, "open to-do");
                }
                let parts: Vec<String> =
                    [(late > 0).then(|| format!("{late} overdue")), (soon > 0).then(|| format!("{soon} due in the next 7 days"))]
                        .into_iter()
                        .flatten()
                        .collect();
                info.text = if n == 0 {
                    "Nothing open right now.".into()
                } else if parts.is_empty() {
                    "Everything still open across your notes.".into()
                } else {
                    parts.join(", ")
                };
                info.buttons =
                    vec![button("See all", None, act(|a| a.open_todos())), button("Add", Some("plus"), act(|a| a.add_todo(None))), more];
                let list = self.with_done(facts.todos.iter().take(FIRST).cloned().collect(), None);
                info.rows.push(Row {
                    key: "now",
                    title: "To-dos".into(),
                    widgets: false,
                    cards: self.todo_cards(list.into_iter().take(12).collect(), true),
                });
            }
            What::Library | What::More => {
                let s = item.section.clone();
                info.buttons = vec![button("Open", None, act(move |a| a.open_shelf(&s, None)))];
                if item.what == What::Library {
                    info.buttons.push(more);
                }
            }
            What::Empty if item.id == "add:Media" => info.buttons = vec![button("Choose a folder", Some("folder"), act(|a| a.add_album()))],
            What::Empty => {
                if item.id.starts_with("add:") {
                    let games = item.id.ends_with("Games");
                    info.buttons = vec![
                        button("Choose a program", Some("app-window"), act(move |a| a.choose_program(games))),
                        button("Add a website", Some("globe"), act(|a| a.add_website())),
                        button("Add a folder", Some("folder"), act(|a| a.choose_folder())),
                    ];
                    if games {
                        info.buttons.truncate(1);
                    }
                }
            }
            What::Thing(t) => {
                let t = t.clone();
                self.thing_info(&t, &mut info);
                info.buttons.push(more);
            }
            What::Album(_) | What::Shot(_) => self.media_info(&it, &mut info, more),
            What::Music => self.music_info(&mut info),
            What::Songs => self.songs_info(&mut info),
            What::Tool(t) => self.tool_info(t, &mut info, more),
            What::Place(_) => {}
            What::Note(path) => {
                let path = path.clone();
                let world = item.index && item.section == "World";
                let todos: Vec<Todo> = if item.index {
                    let from = format!("{}/", item.section);
                    facts.todos.iter().filter(|t| t.path.starts_with(&from)).cloned().collect()
                } else {
                    self.v.todos_in(&path, now)
                };
                let place = self.s.spots.get(&path).map(|s| s.heading.clone()).filter(|h| !h.is_empty() && !item.index);
                let mut meta = vec![];
                if !item.label.is_empty() {
                    meta.push(item.label.clone());
                }
                if !item.index
                    && let Some(n) = self.v.note(&path)
                {
                    meta.push(format!("Edited {}", time_ago(n.time, now)));
                }
                if !todos.is_empty() {
                    meta.push(amount(todos.len(), "open to-do"));
                }
                if !item.index {
                    let days = self.studied_days(7);
                    if let Some((_, n)) = self.studied_for(&days).into_iter().find(|x| x.0 == path)
                        && n >= 60
                    {
                        meta.push(format!("{} of focus in 7 days", crate::focus::spent(n)));
                    }
                }
                if let Some(p) = &place {
                    meta.push(format!("You were at \"{p}\""));
                }
                info.meta = meta.join("   ·   ");
                let summary = self.v.summary_of(&path);
                if !summary.is_empty() {
                    info.text = summary;
                }
                info.logo = self
                    .v
                    .note(&path)
                    .and_then(|n| n.prop("logo").map(String::from))
                    .and_then(|l| self.v.linked(&l, &path))
                    .filter(|p| is_picture(p))
                    .map(|p| self.file_src(&p));
                let last = self.s.opened.iter().find(|o| self.v.note(&o.0).is_some()).is_some_and(|o| o.0 == path);
                let p = path.clone();
                info.buttons.push(button(
                    if place.is_some() || (last && !item.index) { "Continue" } else { "Open" },
                    None,
                    act(move |a| a.open_note(&p, None)),
                ));
                if world {
                    info.buttons.push(button("New", Some("plus"), act(|a| a.choose_kind(None))));
                    info.buttons.push(button("Map", Some("map"), act(|a| a.open_map(None))));
                    if self.time_lines().first().is_some_and(|l| l.world()) {
                        info.buttons.push(button("Timeline", Some("hourglass"), act(|a| a.open_times(Some("world")))));
                    }
                    info.buttons.push(button("Spark", Some("sparkles"), act(|a| a.open_sparks())));
                }
                if item.index && item.section == "Projects" {
                    info.buttons.push(button("New project", Some("plus"), act(|a| a.new_project())));
                }
                if item.index && item.section == "School" {
                    info.buttons.push(button("New class", Some("plus"), act(|a| a.new_class())));
                }
                if path == "Inbox.md" && self.v.note(&path).is_some_and(|n| n.listed > 0) {
                    info.buttons.push(button("Sort", Some("inbox"), act(|a| a.sort_inbox())));
                }
                if self.v.is_class(&path) {
                    let p = path.clone();
                    info.buttons.push(button("Lecture", Some("plus"), act(move |a| a.new_lecture(&p))));
                }
                info.buttons.push(more);
                self.note_rows(&mut info, item, &path, todos, world, &facts);
            }
        }
        info.rows.retain(|r| !r.cards.is_empty());
        info
    }
    fn note_rows(&mut self, info: &mut Info, item: &Item, path: &str, todos: Vec<Todo>, world: bool, facts: &Facts) {
        let mut first: Vec<Card> = vec![];
        let known: Vec<Fact> = if item.index { vec![] } else { self.v.facts_of(path).into_iter().take(6).collect() };
        let todos = self.with_done(todos.into_iter().take(FIRST).collect(), if item.index { None } else { Some(path) });
        if world {
            first.push(Self::card(
                "question",
                (290.0, 190.0),
                Face::Words { kicker: "A question for you".into(), text: self.question() },
                act(|a| a.ask_question()),
            ));
            let notes = self.v.notes_in("World");
            for k in &KINDS {
                let n = notes.iter().filter(|p| self.v.kind_of(p).is_some_and(|x| x.id == k.id)).count();
                first.push(Self::card(
                    ("kind", k.id),
                    (126.0, 94.0),
                    Face::Count { kicker: k.many.into(), n },
                    act(move |a| a.open_shelf("World", Some(k.id))),
                ));
            }
        }
        let exams: Vec<Card> = facts
            .exams
            .iter()
            .filter(|e| if item.index { item.section == "School" } else { e.path == path })
            .take(5)
            .map(|e| self.exam_card(e))
            .collect();
        first.extend(exams);
        for f in &known {
            first.push(match &f.note {
                Some(n) => self.note_card(&f.name, &f.name, n),
                None => {
                    let p = path.to_string();
                    Self::card(
                        ("fact", &f.name, &f.text),
                        (196.0, 130.0),
                        Face::Words { kicker: f.name.clone(), text: f.text.clone() },
                        act(move |a| a.open_note(&p, None)),
                    )
                }
            });
        }
        let cards = self.todo_cards(todos.into_iter().take(8).collect(), item.index);
        if world {
            info.rows.push(Row { key: "now", title: String::new(), widgets: false, cards: first });
            info.rows.push(Row { key: "todos", title: "To-dos".into(), widgets: false, cards });
        } else {
            first.extend(cards);
            info.rows.push(Row { key: "now", title: String::new(), widgets: false, cards: first });
        }
        if world {
            let cards = self
                .missing_names()
                .into_iter()
                .take(14)
                .map(|(name, n)| {
                    let q = name.clone();
                    Self::card(
                        ("missing", &name),
                        (216.0, 130.0),
                        Face::Thing {
                            icon: "plus",
                            about: if n > 1 { format!("Mentioned {n} times") } else { "Mentioned once".into() },
                            title: name.clone(),
                        },
                        act(move |a| a.choose_kind(Some(&q))),
                    )
                })
                .collect();
            info.rows.push(Row { key: "missing", title: "Mentioned, but not written yet".into(), widgets: false, cards });
        }
        let here = self.s.spots.get(path).map(|s| s.heading.clone());
        let chapters = self.v.chapters_in(path);
        info.rows.push(Row {
            key: "chapters",
            title: "Chapters".into(),
            widgets: false,
            cards: chapters
                .into_iter()
                .take(16)
                .map(|c| {
                    let (p, line, empty) = (path.to_string(), c.line, c.empty);
                    let on = here.as_ref() == Some(&c.title);
                    let key = id(("chapter", &c.title, c.line));
                    Self::card(
                        key,
                        (252.0, 160.0),
                        Face::Chapter { here: on, c },
                        act(move |a| if empty { a.write_at(&p, line + 1) } else { a.open_note(&p, Some(line)) }),
                    )
                })
                .collect(),
        });
        if !item.index {
            let shown: Vec<&String> = known.iter().filter_map(|f| f.note.as_ref()).collect();
            let cards = self
                .v
                .related_to(path)
                .into_iter()
                .filter(|p| !shown.contains(&p))
                .take(12)
                .map(|p| {
                    let l = self.note_item(&p).label;
                    self.note_card("related", &l, &p)
                })
                .collect();
            info.rows.push(Row { key: "related", title: "Related notes".into(), widgets: false, cards });
        }
        let boards = self.boards_with(path);
        let things = self.v.belongings_of(path);
        let title = if things.is_empty() && boards.is_empty() { "Pictures" } else { "Files and links" };
        let mut cards: Vec<Card> = boards.iter().map(|p| self.board_tile(p)).collect();
        cards.extend(things.into_iter().filter(|t| !boards.iter().any(|b| t.target.ends_with(b.as_str()))).take(12).map(|t| {
            let u = t.target.clone();
            Self::card(
                ("thing", &t.target),
                (270.0, 170.0),
                Face::Thing { icon: t.icon, about: t.about, title: t.title },
                act(move |a| a.open_target(&u)),
            )
        }));
        for p in self.v.pictures_for(path).into_iter().take(16) {
            let src = self.file_src(&p);
            let key = id(("picture", &p));
            cards.push(Self::card(key, (196.0, 130.0), Face::Picture { src }, act(move |a| a.show_picture(&p))));
        }
        info.rows.push(Row { key: "things", title: title.into(), widgets: false, cards });
    }
    /// One card on Welcome, or nothing if it has nothing to say.
    fn widget(&mut self, name: &str, facts: &Facts) -> Option<Card> {
        let now = self.now;
        let c = |wide: (f32, f32), face: Face, act: Act| Some(Self::card(("widget", name), wide, face, act));
        match name {
            "continue" => {
                let p = self
                    .s
                    .opened
                    .iter()
                    .map(|o| &o.0)
                    .chain(&facts.recent)
                    .find(|p| self.v.note(p).is_some() && self.v.section_of(p).is_some())?
                    .clone();
                let i = self.note_item(&p);
                let line = match self.s.spots.get(&p).filter(|s| !s.heading.is_empty()) {
                    Some(s) => format!("At \"{}\"", s.heading),
                    None => format!("Edited {}", time_ago(self.v.note(&p)?.time, now)),
                };
                c(
                    (330.0, 210.0),
                    Face::Continue { title: i.title.clone(), line, src: i.picture().clone() },
                    act(move |a| a.open_note(&p, None)),
                )
            }
            "game" => {
                let t = self.last_game()?;
                let line = self.played_said(&t);
                let src = t.hero.clone().or(t.cover.clone()).unwrap_or(t.art.clone());
                let th = t.clone();
                let i = self.thing_item(&t);
                let mut card = Self::card(
                    ("widget", name),
                    (330.0, 210.0),
                    Face::Continue { title: t.title.clone(), line, src },
                    act(move |a| a.launch(&th)),
                );
                card.alt = act(move |a| a.options(i.clone(), false));
                Some(card)
            }
            "next" => {
                let all = facts.todos.len();
                let list: Vec<Todo> = self.with_done(facts.todos.iter().take(FIRST).cloned().collect(), None).into_iter().take(3).collect();
                if list.is_empty() {
                    return None;
                }
                c((430.0, 290.0), Face::Next { list, all }, act(|a| a.open_todos()))
            }
            "exams" => {
                let first = facts.exams.first()?.clone();
                let p = first.path.clone();
                c((270.0, 180.0), Face::Exams { first, then: facts.exams.get(1).cloned() }, act(move |a| a.open_note(&p, None)))
            }
            "week" => {
                let mut days = [(0, 0); 7];
                let mut soon: Option<(i64, String)> = None;
                for (at, title, exam) in facts
                    .todos
                    .iter()
                    .filter_map(|t| Some((t.due?, t.label.clone(), false)))
                    .chain(facts.exams.iter().map(|e| (e.due, e.title.clone(), true)))
                {
                    let d = days_between(now, at.at);
                    if (0..7).contains(&d) {
                        if exam {
                            days[d as usize].1 += 1
                        } else {
                            days[d as usize].0 += 1
                        }
                        if soon.as_ref().is_none_or(|s| at.at < s.0) {
                            soon = Some((at.at, format!("{}: {title}", countdown(at, now).0)));
                        }
                    }
                }
                c((400.0, 270.0), Face::Week { days, line: soon.map_or("Nothing due".into(), |s| s.1) }, act(|a| a.open_todos()))
            }
            "day" => {
                let l = self.day_of(self.today());
                if l.is_empty() {
                    return None;
                }
                let next = self.next_thing();
                let left = l.iter().filter(|p| !p.done).count();
                let when =
                    next.as_ref().map_or(String::new(), |p| format!("{} – {}", crate::plan::time(p.from), crate::plan::time(p.to())));
                c(
                    (330.0, 226.0),
                    Face::Plan {
                        next: next.map_or("Nothing more for today".into(), |p| p.title),
                        when,
                        blocks: l.iter().map(|p| (p.from, p.to(), p.done)).collect(),
                        left,
                    },
                    act(|a| a.open_plan(None)),
                )
            }
            "cards" => {
                let (n, first) = self.cards_today();
                let d = first?;
                let known = self.plan_of(&d).known;
                let front = self.next_card(&d)?;
                let id_ = d.id.clone();
                c((330.0, 226.0), Face::Cards { n, deck: d.name.clone(), known, front }, act(move |a| a.start_cards(&id_)))
            }
            "studied" => {
                if self.studied_days(7).iter().all(|d| d.1 == 0) {
                    return None;
                }
                c((290.0, 196.0), Face::Studied, act(|a| a.open_focus(None)))
            }
            "music" => {
                self.playing.now.as_ref()?;
                let mut card = Self::card(("widget", name), (300.0, 200.0), Face::Music, act(|a| a.player(crate::playing::Ask::Toggle)));
                card.alt = act(|a| {
                    let at = a.options_place(false);
                    a.music_options(at);
                });
                Some(card)
            }
            "question" => {
                if !self.v.has_folder("World") {
                    return None;
                }
                let q = self.question();
                c((330.0, 220.0), Face::Question(q), act(|a| a.ask_question()))
            }
            "world" => {
                if !self.v.has_folder("World") {
                    return None;
                }
                let notes = self.v.notes_in("World");
                let kinds: Vec<(&'static str, usize)> = KINDS
                    .iter()
                    .map(|k| (k.icon, notes.iter().filter(|p| self.v.kind_of(p).is_some_and(|x| x.id == k.id)).count()))
                    .filter(|k| k.1 > 0)
                    .collect();
                let n = kinds.iter().map(|k| k.1).sum();
                c(
                    (276.0, 180.0),
                    Face::World { n, kinds },
                    if n == 0 { act(|a| a.new_note("place", None)) } else { act(|a| a.show_tab("World")) },
                )
            }
            "trophy" => {
                let t =
                    self.trophy_list().into_iter().filter(|t| t.date.is_none() && t.rank != "platinum" && !t.hidden).max_by(|a, b| {
                        (a.have as f32 / a.need as f32).total_cmp(&(b.have as f32 / b.need as f32)).then(b.need.cmp(&a.need))
                    })?;
                let key = t.id;
                c(
                    (276.0, 180.0),
                    Face::Trophy { rank: t.rank, name: t.name.into(), goal: t.goal.into(), have: t.have, need: t.need },
                    act(move |a| a.open_trophies(Some(key))),
                )
            }
            "inbox" => {
                let n = self.v.note("Inbox.md")?.listed;
                if n == 0 {
                    return None;
                }
                c((210.0, 140.0), Face::Inbox(n), act(|a| a.sort_inbox()))
            }
            "picture" => {
                let mut all: Vec<&File> = self.v.pictures().filter(|f| ext(&f.path) != "svg" && f.size > 20000).collect();
                if all.is_empty() {
                    return None;
                }
                all.sort_by(|a, b| a.path.cmp(&b.path));
                let p = all[(now.div_euclid(DAY) * 7919).rem_euclid(all.len() as i64) as usize].path.clone();
                let title = self.v.owner_of(&p).map_or(stem(&p).to_string(), |o| stem(&o).to_string());
                let src = self.file_src(&p);
                c((276.0, 180.0), Face::Day { title, src }, act(move |a| a.show_picture(&p)))
            }
            "study" => {
                let t = self.things.site()?.clone();
                let line = facts.exams.first().map_or("No exams coming up".into(), |e| match days_between(now, e.due.at) {
                    0 => format!("{} is today", e.title),
                    1 => format!("{} is tomorrow", e.title),
                    n => format!("{} in {n} days", e.title),
                });
                let th = t.clone();
                c(
                    (300.0, 200.0),
                    Face::Site { title: "Study site".into(), line, icon: t.cover.clone().unwrap_or(t.art.clone()) },
                    act(move |a| a.launch(&th)),
                )
            }
            _ => None,
        }
    }

    /* ---------- Keeping up to date ---------- */

    pub fn start_home(&mut self) {
        self.home.tab = HOME.into();
        self.renew_home();
        self.home.instant = true;
        self.select(0, true);
        self.home.entered = -10.0;
        self.home_by_hour();
        if self.s.pinned.iter().any(|p| p.starts_with("album:")) {
            self.look_at_media();
        }
    }
    /// The tiles slide in, one after another.
    pub fn enter_tiles(&mut self) {
        self.home.entered = self.t;
    }
    pub fn tabs(&self) -> Vec<String> {
        let mut t = vec![HOME.to_string(), TODAY.to_string()];
        t.extend(self.v.section_list().into_iter().filter(|s| s != TODAY));
        if self.s.tools {
            t.push(TOOLS.into());
        }
        if self.s.games && self.things.of(true).next().is_some() {
            t.push("Games".into());
        }
        if self.s.music {
            t.push(MUSIC.into());
        }
        if self.s.media {
            t.push(MEDIA.into());
        }
        if self.s.apps {
            t.push("Apps".into());
        }
        if !self.s.menu_order.is_empty() {
            // Your own order. What's new since then comes after it.
            let place = |x: &String| self.s.menu_order.iter().position(|m| m == x).unwrap_or(usize::MAX);
            t[2..].sort_by_key(place);
        }
        t
    }
    /// The order the menu has until you change it.
    pub fn menu_usual(&mut self) -> Vec<String> {
        let own = std::mem::take(&mut self.s.menu_order);
        let l = self.tabs()[2..].to_vec();
        self.s.menu_order = own;
        l
    }
    /// Builds the tiles again. Tiles that changed places glide there.
    pub fn renew_home(&mut self) {
        let keep = self.home.items.get(self.home.at).map(|i| i.id.clone());
        self.home.tabs = self.tabs();
        if !self.home.tabs.contains(&self.home.tab) {
            self.home.tab = HOME.into();
        }
        self.renew_cats();
        let items = self.items_for(&self.home.tab.clone(), keep.as_deref());
        self.home.at = keep.and_then(|k| items.iter().position(|i| i.id == k)).unwrap_or(self.home.at.min(items.len().saturating_sub(1)));
        self.home.items = Rc::new(items);
        self.sync_cross();
        self.renew_info();
    }
    pub fn renew_info(&mut self) {
        let Some(i) = self.home.items.get(self.home.at).cloned() else { return };
        let info = self.info_for(&i);
        self.home.info = Rc::new(info);
    }
    pub fn selected(&self) -> Option<&Item> {
        self.home.items.get(self.home.at)
    }
    /// Selects a tile. quiet: you didn't move, something else did.
    pub fn select(&mut self, i: usize, quiet: bool) {
        let i = i.min(self.home.items.len().saturating_sub(1));
        self.home.side = (i as f32 - self.home.at as f32).within(-1.0, 1.0);
        let Some(new) = self.home.items.get(i).map(|x| x.id.clone()) else { return };
        let other = self.home.info.id != new;
        if other && !quiet {
            self.sound(Sound::Move);
        }
        self.home.at = i;
        if self.home.tab == HOME {
            let n = self.home.items.len();
            self.home.cross.follow(i, n);
        }
        if other {
            self.home.done.clear();
            self.home.order.clear();
            self.home.scrolls.clear();
            self.home.deep = 0;
            self.home.old = Some((self.home.info.clone(), self.t));
            self.home.shown = self.t;
            self.renew_info();
        }
        if self.home.tab != HOME {
            self.s.last.insert(self.home.tab.clone(), new.clone());
        }
        if self.views.iter().all(|l| l.closing) {
            self.ui.set(tile_id(&new));
        }
        self.ui.focused_at = self.t;
    }
    pub fn show_tab(&mut self, name: &str) {
        self.close_all();
        self.settle();
        self.stop_moving(true);
        self.home.trail.clear();
        if name == MEDIA {
            self.look_at_media();
        }
        if name == MUSIC {
            self.look_for_songs();
        }
        if name != self.home.tab && self.home.tabs.iter().any(|t| t == name) {
            self.sound(Sound::Section);
            let was = self.home.tabs.iter().position(|t| *t == self.home.tab).unwrap_or(0) as f32;
            if name == HOME {
                let from = self.home.tab.clone();
                self.enter_cross(&from);
            }
            self.home.tab = name.into();
            self.home.items = Rc::new(self.items_for(name, self.s.last.get(name).map(|s| s.as_str())));
            let at = self.s.last.get(name).and_then(|l| self.home.items.iter().position(|i| i.id == *l)).unwrap_or(0);
            self.home.entered = self.t;
            self.home.xs.clear();
            (self.home.turn, self.home.kept) = (None, None);
            let side = self.home.tabs.iter().position(|t| t == name).unwrap_or(0) as f32 - was;
            self.select(at, true);
            self.home.side = side.within(-1.0, 1.0);
        }
        let id_ = self.selected().map_or(0, |i| tile_id(&i.id));
        self.ui.want = Some(id_);
    }
    pub fn turn_tab(&mut self, d: i32) {
        let n = self.home.tabs.len() as i32;
        let at = self.home.tabs.iter().position(|t| *t == self.home.tab).unwrap_or(0) as i32;
        let t = self.home.tabs[(at + d).rem_euclid(n) as usize].clone();
        self.show_tab(&t);
    }
    /// Shows a tile in its own section or on Home.
    pub fn go_to(&mut self, tab: &str, id_: &str) {
        if self.home.tab != tab {
            self.home.tab = tab.into();
            self.home.entered = self.t;
            self.home.xs.clear();
            (self.home.turn, self.home.kept) = (None, None);
        }
        self.home.items = Rc::new(self.items_for(tab, Some(id_)));
        let at = self.home.items.iter().position(|i| i.id == id_).unwrap_or(0);
        self.select(at, true);
        self.ui.want = Some(tile_id(id_));
    }
    /// Goes to another note without leaving the menu. Back returns.
    pub fn follow(&mut self, path: &str) {
        let Some(section) = self.v.section_of(path) else { return self.open_note(path, None) };
        let here = self.selected().map_or(String::new(), |i| i.id.clone());
        self.home.trail.push((self.home.tab.clone(), here));
        let tab = if self.home.items.iter().any(|i| i.id == path) || self.home.tab == section { self.home.tab.clone() } else { section };
        self.go_to(&tab, path);
    }
    pub fn back_home(&mut self) {
        if self.home.moving.is_some() {
            return self.stop_moving(false);
        }
        let tile = self.selected().map_or(0, |i| tile_id(&i.id));
        let on_tile = self.ui.focus == tile;
        if !self.home.trail.is_empty() || !on_tile {
            self.sound(Sound::Back);
        }
        if !on_tile {
            self.home.deep = 0;
            return self.ui.set(tile);
        }
        if let Some((tab, id_)) = self.home.trail.pop() {
            self.go_to(&tab, &id_);
        } else if self.home.tab == HOME {
            self.back_cross();
        } else {
            self.show_tab(HOME);
        }
    }
    pub fn key_home(&mut self, p: Press) -> bool {
        if self.home.tab == HOME
            && let Some(done) = self.key_cross(p)
        {
            return done;
        }
        let tile = self.selected().map_or(0, |i| tile_id(&i.id));
        let on_tile = self.ui.focus == tile;
        let n = self.home.items.len();
        if self.home.moving.is_some() {
            match p.key {
                Key::Left => self.move_tile(-1),
                Key::Right => self.move_tile(1),
                Key::Enter if !p.again => self.stop_moving(true),
                Key::Esc => self.stop_moving(false),
                _ => {}
            }
            return true;
        }
        let end = matches!(p.key, Key::Home | Key::End)
            .then(|| {
                self.home
                    .info
                    .rows
                    .iter()
                    .find(|r| r.cards.iter().any(|c| c.key == self.ui.focus))
                    .and_then(|r| if p.key == Key::Home { r.cards.first() } else { r.cards.last() })
                    .map(|c| c.key)
            })
            .flatten();
        match p.key {
            Key::Home | Key::End if end.is_some() => {
                if end == Some(self.ui.focus) {
                    self.sound(Sound::End);
                } else if let Some(k) = end {
                    self.ui.set(k);
                    self.sound(Sound::Move);
                }
                true
            }
            Key::Left | Key::Right if on_tile && p.plain() => {
                let to = self.home.at as i32 + if p.key == Key::Left { -1 } else { 1 };
                self.home.trail.clear();
                if to < 0 || to >= n as i32 {
                    self.sound(Sound::End);
                } else {
                    self.select(to as usize, false);
                }
                true
            }
            Key::Home | Key::End if on_tile => {
                self.home.trail.clear();
                self.select(if p.key == Key::Home { 0 } else { n - 1 }, false);
                true
            }
            Key::Char('o') if p.plain() && !p.again => {
                if let Some(s) = self.ui.spot(self.ui.focus).cloned()
                    && s.alt.some()
                {
                    self.run(s.alt, s.layer);
                } else if let Some(i) = self.selected().cloned()
                    && i.can_pin()
                {
                    self.options(i, true);
                }
                true
            }
            Key::Delete if on_tile => {
                if let Some(i) = self.selected().cloned()
                    && i.thing().is_some()
                {
                    self.hide_thing(&i.id);
                }
                true
            }
            _ => false,
        }
    }
    pub fn wheel_home(&mut self, dx: f32, dy: f32) {
        if self.home.tab == HOME {
            return self.wheel_cross(dx, dy);
        }
        let u = self.u;
        let y = self.ui.mouse().1;
        let tiles = (self.tiles_top() - 20.0 * u)..(self.tiles_top() + 190.0 * u);
        let d = if dx.abs() > dy.abs() { dx } else { dy };
        if dx.abs() > dy.abs() && !tiles.contains(&y) {
            let key = self.home.info.rows.get(self.home.deep.saturating_sub(self.below())).map(|r| r.key);
            if let Some(k) = key
                && let Some(s) = self.home.scrolls.get_mut(k)
            {
                s.by(dx * 90.0 * u);
                self.ui.moving = true;
            }
            return;
        }
        if self.home.moving.is_some() || self.t - self.home.wheel_at < if tiles.contains(&y) { 0.09 } else { 0.24 } {
            return;
        }
        self.home.wheel_at = self.t;
        if tiles.contains(&y) && self.home.deep == 0 {
            self.turn_row(d.signum());
        } else {
            let to = self.home.deep as i32 + d.signum() as i32;
            let rows = self.home.info.rows.len();
            if to >= 0 && to as usize <= if rows == 0 { 0 } else { rows - 1 + self.below() } {
                self.home.deep = to as usize;
            }
        }
    }

    /// Whether the menu goes along with the mouse where the button went down.
    pub fn pulls_home(&self) -> (bool, bool) {
        if self.home.tab == HOME {
            return (true, self.home.items.len() > 1);
        }
        (self.home.moving.is_none(), self.home.moving.is_none() && !self.home.info.rows.is_empty())
    }
    /// The row of tiles goes on by one for every tile you pull it along, the page below it by a row at a time, and a row of cards goes
    /// along exactly.
    pub fn pull_home(&mut self, d: f32, side: bool) {
        if self.home.tab == HOME {
            return self.pull_cross(d, side);
        }
        let u = self.u;
        let y = self.down_at.1;
        let tiles = self.home.deep == 0 && ((self.tiles_top() - 20.0 * u)..(self.tiles_top() + 190.0 * u)).contains(&y);
        if side && !tiles {
            let key = self.home.info.rows.get(self.home.deep.saturating_sub(self.below())).map(|r| r.key);
            if let Some(k) = key
                && let Some(s) = self.home.scrolls.get_mut(k)
            {
                s.by(d);
            }
            return;
        }
        if side {
            let (small, _, gap, _) = self.row_sizes();
            return self.turn_row(d / (small + gap));
        }
        crate::ui::went();
        self.home.rolled += d / (150.0 * u);
        let n = self.home.rolled.trunc();
        if n == 0.0 {
            return;
        }
        self.home.rolled -= n;
        let rows = self.home.info.rows.len();
        let most = if rows == 0 { 0 } else { rows - 1 + self.below() };
        self.home.deep = (self.home.deep as i32 + n as i32).within(0, most as i32) as usize;
    }
    /// Turns the row by so many tiles. The one you're on stays where it is and the others go past it. Once the row is at its beginning or
    /// its end, the choice moves along it instead.
    fn turn_row(&mut self, d: f32) {
        let n = self.home.items.len();
        if n < 2 {
            return;
        }
        let last = (n - 1) as f32;
        let (was, place) = self.home.turn.unwrap_or_else(|| {
            let from = self.row_from();
            (from, self.home.at as f32 - from)
        });
        let old = was + place;
        let end = (last - self.row_sizes().3 as f32).max(was).max(0.0);
        let from = (was + d).within(0.0, end);
        let place = (place + was + d - from).within(0.0, last - from);
        if from + place != old || from != was {
            crate::ui::went();
        }
        self.home.turn = Some((from, place));
        let at = ((from + place).round().max(0.0) as usize).min(n - 1);
        if at != self.home.at {
            self.home.trail.clear();
            self.select(at, false);
        }
    }
    /// For the tests: where the category or the tile you're on is, from the left.
    pub fn stands(&self) -> f32 {
        if self.home.tab == HOME { self.cat_stands() } else { self.tile_place().x }
    }
    pub fn row_about(&self) -> String {
        format!(
            "{} at {:.0}, {} of {}, turn {:?}, kept {:?}",
            if self.home.tab == HOME { self.cat() } else { &self.home.tab },
            self.stands(),
            self.home.at,
            self.home.items.len(),
            self.home.turn,
            self.home.kept
        )
    }
    /// How many tiles are left of the screen.
    fn row_from(&self) -> f32 {
        let (at, fits) = (self.home.at as f32, self.row_sizes().3 as f32);
        match self.home.kept {
            Some(k) if !self.ui.keys => k.within(at - fits, at).max(0.0),
            _ => (at - fits).max(0.0),
        }
    }

    /* ---------- Arranging tiles ---------- */

    /// Puts a tile among the pinned ones, before another or at the end.
    pub fn place_pin(&mut self, id_: &str, before: Option<&str>) {
        self.s.pinned.retain(|p| p != id_);
        let at = before.and_then(|b| self.s.pinned.iter().position(|p| p == b)).unwrap_or(self.s.pinned.len());
        self.s.pinned.insert(at, id_.into());
        self.s.dirty = true;
    }
    pub fn unpin(&mut self, id_: &str) {
        self.s.pinned.retain(|p| p != id_);
        self.s.dirty = true;
        self.renew_home();
    }
    pub fn start_moving(&mut self, id_: &str) {
        if self.home.tab == HOME {
            self.show_tab(TODAY);
            self.go_to(TODAY, id_);
        }
        self.home.moving = Some((id_.into(), self.s.pinned.clone()));
        if !self.s.pinned.iter().any(|p| p == id_) {
            self.place_pin(id_, None);
        }
        self.slide_tiles();
        self.renew_home();
        let at = self.home.items.iter().position(|i| i.id == id_).unwrap_or(0);
        self.select(at, true);
        self.ui.want = Some(tile_id(id_));
    }
    fn move_tile(&mut self, d: i32) {
        let Some((id_, _)) = self.home.moving.clone() else { return };
        let pins: Vec<String> = self.home.items.iter().filter(|i| i.pinned && !i.fixed).map(|i| i.id.clone()).collect();
        let Some(at) = pins.iter().position(|p| *p == id_) else { return };
        let to = at as i32 + d;
        if to < 0 || to >= pins.len() as i32 {
            return self.sound(Sound::End);
        }
        let before = if d < 0 { Some(pins[to as usize].clone()) } else { pins.get(to as usize + 1).cloned() };
        self.place_pin(&id_, before.as_deref());
        self.sound(Sound::Move);
        self.slide_tiles();
        self.renew_home();
        self.ui.set(tile_id(&id_));
    }
    pub fn stop_moving(&mut self, keep: bool) {
        let Some((_, before)) = self.home.moving.take() else { return };
        if !keep {
            self.s.pinned = before;
        }
        self.s.dirty = true;
        self.sound(if keep { Sound::Select } else { Sound::Back });
        self.slide_tiles();
        self.renew_home();
    }
    /// Tiles are about to change places: remember where they were.
    fn slide_tiles(&mut self) {
        self.home.slid = self.home.xs.iter().map(|(k, x)| (k.clone(), (*x, self.t))).collect();
    }
    pub fn hold_tile(&mut self, key: u64, x: f32) {
        if self.home.tab == HOME {
            return;
        }
        if let Some(i) = self.home.items.iter().find(|i| tile_id(&i.id) == key).cloned()
            && i.can_pin()
            && !i.fixed
            && self.home.moving.is_none()
            && let Some(s) = self.ui.spot(key)
        {
            self.dragging =
                Some(Drag { grab: (x - s.r.x) / s.r.w, id: i.id, on: false, before: self.s.pinned.clone(), since: self.t, went: false });
            self.home.drag_x = x;
        }
    }
    /// A tile you keep pressing comes off, so you can put it somewhere else. Moving right away pulls the whole row instead.
    pub fn lift_tile(&mut self) {
        const HOLD: f64 = 0.4;
        let Some(d) = &mut self.dragging else { return };
        if d.on {
            return;
        }
        if self.t - d.since < HOLD {
            let at = d.since + HOLD;
            self.ui.wake_at(at);
            return;
        }
        d.on = true;
        self.pull = None;
        self.ui.moving = true;
        self.sound(Sound::Popup);
        let t = self.t;
        self.audio.flush(t);
    }
    pub fn drag_tile(&mut self, x: f32) {
        let Some(d) = self.dragging.clone() else { return };
        if !d.on || !d.went && (x - self.home.drag_x).abs() < 6.0 * self.dpi {
            return;
        }
        if !d.went {
            self.dragging.as_mut().unwrap().went = true;
            self.ui.held = 0;
        }
        self.home.drag_x = x;
        let spots: Vec<(String, bool, f32, f32)> = self
            .home
            .items
            .iter()
            .filter(|i| i.id != d.id && !i.fixed)
            .filter_map(|i| self.ui.spot(tile_id(&i.id)).map(|s| (i.id.clone(), i.pinned, s.r.cx(), s.r.w)))
            .collect();
        let pins: Vec<&(String, bool, f32, f32)> = spots.iter().filter(|s| s.1).collect();
        let near = pins.last().map(|p| p.2 + p.3).or(spots.first().map(|s| s.2)).unwrap_or(f32::MAX);
        let was = self.s.pinned.clone();
        if d.before.contains(&d.id) || x < near {
            let before = pins.iter().find(|p| x < p.2).map(|p| p.0.clone());
            self.place_pin(&d.id, before.as_deref());
        } else {
            self.s.pinned = d.before.clone();
        }
        if self.s.pinned != was {
            self.sound(Sound::Move);
            self.slide_tiles();
            self.renew_home();
            let at = self.home.items.iter().position(|i| i.id == d.id).unwrap_or(0);
            self.select(at, true);
        }
    }
    /// Lets go of a tile. True if there was one.
    pub fn drop_tile(&mut self, keep: bool) -> bool {
        let Some(d) = self.dragging.take() else { return false };
        if !d.went {
            return false;
        }
        if !keep {
            self.s.pinned = d.before;
        }
        self.s.dirty = true;
        self.sound(if keep { Sound::Select } else { Sound::Back });
        self.slide_tiles();
        self.renew_home();
        true
    }

    /* ---------- For the background ---------- */

    pub fn look_home(&self) -> Look {
        let deep = self.home.deep > 0;
        Look {
            dim: if deep {
                0.66
            } else if self.home.tab == HOME {
                0.16
            } else {
                0.0
            },
            ..HOME_LOOK
        }
    }
    pub fn scene_home(&self) -> Option<Src> {
        self.selected().map(|i| i.scene())
    }
    pub fn painted_home(&self) -> Src {
        self.selected().map_or(Src::Paint("ribbons", "Home".into(), None), |i| i.art.clone())
    }
    /// Paint the neighbours early, so they're ready when you get there.
    pub fn near_home(&mut self) {
        self.home.instant = false;
        for d in [-1i32, 1] {
            let i = self.home.at as i32 + d;
            if i >= 0
                && let Some(it) = self.home.items.get(i as usize)
            {
                let s = it.scene();
                self.pics.get(&s, Size::Full);
            }
        }
    }

    /* ---------- Drawing ---------- */

    pub fn top_y(&self) -> f32 {
        self.m(38.0, 42.0)
    }
    pub fn tiles_top(&self) -> f32 {
        let chips = if self.home.tab == TOOLS { self.m(30.0, 42.0) + 12.0 * self.u } else { 0.0 };
        self.top_y() + self.m(34.0, 44.0) + 34.0 * self.u + chips
    }
    /// Sections, the round buttons and the clock.
    pub fn draw_top(&mut self) {
        let (u, y, h) = (self.u, self.top_y(), self.m(34.0, 44.0));
        let size = self.m(15.0, 23.0);
        self.ui.row = 1;
        let mut right = self.g.w - self.edge();
        let clock = self.g.words(&clock(self.now), font(size).digits().right(), 200.0 * u.max(self.dpi));
        let cw = clock.w;
        self.g.say(
            &self.g.words(&crate::base::clock(self.now), font(size).digits(), 400.0 * u.max(self.dpi)),
            right - cw,
            y + (h - clock.h) / 2.0,
            white(1.0),
        );
        if self.g.w > 760.0 * self.dpi
            && let Some((said, on)) = self.next_said()
        {
            // What's next stands below the clock.
            let q = self.g.words(&said, font(self.m(11.0, 13.5)).weight(500).digits(), 420.0 * u);
            let b = r(right - q.w - if on { 12.0 * u } else { 0.0 }, y + h - 1.0 * u, q.w + if on { 12.0 * u } else { 0.0 }, q.h);
            let key = id("whats next");
            self.ui
                .put(
                    &self.g,
                    key,
                    b.grow(3.0 * u),
                    act(|a| {
                        if a.top_view().is_none_or(|v| v.name() != "plan") {
                            a.open_plan(None)
                        }
                    }),
                )
                .mouse_only = true;
            let hot = self.ui.ease(key, self.ui.hot(key) as u8 as f32, 0.14);
            if on {
                self.g.dot(b.x + 3.0 * u, b.cy(), 3.0 * u, accent(1.0));
            }
            self.g.say(&q, right - q.w, b.y, white(0.62 + 0.38 * hot));
        }
        if let Some((n, charging)) = self.pad_power.filter(|_| self.pad.is_some()) {
            // The controller's battery, beside the clock.
            let s = self.m(15.0, 21.0);
            let (bw, bh) = (s * 0.92, s * 0.46);
            let x = right - cw - 16.0 * u - bw;
            let c = if n <= 15 && !charging { LATE } else { white(0.9) };
            let b = r(x, y + (h - bh) / 2.0, bw, bh);
            self.g.frame(b, 2.5 * u, 1.3 * self.px(), c);
            self.g.block(r(b.right() + 1.0 * u, b.cy() - bh * 0.2, 1.8 * u, bh * 0.4), u, c);
            let k = (n as f32 / 100.0).within(0.06, 1.0);
            self.g.block(
                r(b.x + 2.4 * u, b.y + 2.4 * u, (bw - 4.8 * u) * k, bh - 4.8 * u),
                1.2 * u,
                if charging { rgba(130, 224, 160, 1.0) } else { c },
            );
            self.g.icon("gamepad-2", x - s * 1.25, y + (h - s) / 2.0, s, 2.0, c);
            right -= bw + s * 1.25 + 18.0 * u;
        }
        right -= cw + 26.0 * u;
        let to_next = 60 - self.now.rem_euclid(60);
        let at = self.t + to_next as f64;
        self.ui.wake_at(at);
        let tools: [(&'static str, &'static str, fn(&mut App)); 4] = [
            ("settings", "Settings", |a| a.open_settings()),
            ("panel-bottom-open", "Control Centre", |a| a.open_centre()),
            ("notebook-pen", "Quick note", |a| a.quick_note()),
            ("search", "Search", |a| a.open_search()),
        ];
        for (icon, label, run) in tools {
            let a = r(right - h, y, h, h);
            let key = id(("tool", label));
            let (on, hot) = (self.ui.lit(key), self.ui.hot(key));
            let k = self.ui.ease(key ^ 3, (on || hot) as u8 as f32, 0.15);
            self.g.dot(a.cx(), a.cy(), h / 2.0, white(0.18 * k));
            let s = self.m(18.0, 23.0);
            self.g.icon(icon, a.cx() - s / 2.0, a.cy() - s / 2.0, s, 2.0, white(1.0));
            self.ui.put(&self.g, key, a, act(run));
            self.ring(key, a, h / 2.0);
            right -= h + 12.0 * u;
        }
        right = self.draw_timer_pill(right + 4.0 * u, y, h);
        let (mut x, gap, room) = (self.edge(), 34.0 * u, right - self.edge() - 20.0 * u);
        let tabs = self.home.tabs.clone();
        let widths: Vec<f32> = tabs.iter().map(|t| self.g.wide(last(t), font(size).label().bold())).collect();
        let mut total: f32 = widths.iter().sum::<f32>() + gap * (tabs.len() - 1) as f32;
        let clipped = total > room;
        if clipped {
            total += 44.0 * u;
        }
        // So the last one isn't under the soft edge.
        let on_at = tabs.iter().position(|t| *t == self.home.tab).unwrap_or(0);
        let from = widths[..on_at].iter().sum::<f32>() + gap * on_at as f32;
        let mut sc = self.home.tabs_scroll;
        sc.max = (total - room).max(0.0);
        sc.show(from, from + widths[on_at], room, 40.0 * u, 60.0 * u);
        sc.step(&mut self.ui, total - room);
        self.home.tabs_scroll = sc;
        if clipped {
            self.g.soft_clip(r(x - 12.0 * u, y - 10.0, room + 12.0 * u, h + 20.0), [sc.at.within(0.0, 40.0 * u), 0.0, 40.0 * u, 0.0]);
        }
        x -= sc.at;
        for (t, w) in tabs.iter().zip(widths) {
            let key = id(("tab", t));
            let on = *t == self.home.tab;
            let a = r(x, y, w, h);
            let hot = self.ui.hot(key) || self.ui.lit(key);
            let k = self.ui.ease(
                key ^ 5,
                if on {
                    1.0
                } else if hot {
                    0.75
                } else {
                    0.0
                },
                0.16,
            );
            let words = self.g.words(last(t), font(size).label().weight(if on { 600 } else { 400 }).centre(), w + 4.0);
            self.g.say(&words, x - 2.0, y + (h - words.h) / 2.0, white(0.8 + 0.2 * k));
            let name = t.clone();
            self.ui.put(&self.g, key, a, act(move |a| a.show_tab(&name))).first = on;
            self.ring(key, r(x - 4.0 * u, y + 3.0 * u, w + 8.0 * u, h - 6.0 * u), 6.0 * u);
            x += w + gap;
        }
        if clipped {
            self.g.unsoft();
        }
    }
    pub fn draw_home(&mut self, sheet: bool) {
        let (u, w, h, edge) = (self.u, self.g.w, self.g.h, self.edge());
        let items = self.home.items.clone();
        let info = self.home.info.clone();
        if items.is_empty() {
            return;
        }
        self.follow_focus(&info);
        let tile = tile_id(&items[self.home.at].id);
        if self.views.is_empty() {
            self.ui.fallback = tile;
        }
        if self.home.tab == HOME {
            return self.draw_cross(sheet);
        }
        self.draw_top();
        let deep = self.ui.ease(id("deep"), (self.home.deep > 0) as u8 as f32, 0.42);
        let less = self.ui.ease(id("sheet"), if sheet { 0.0 } else { 1.0 }, 0.16);
        let layout = self.lay_info(&info);
        let top = self.top_y() + self.m(34.0, 44.0) + 24.0 * u;
        let base = h - 76.0 * u - layout.first;
        let up = (base - top).max(0.0) * deep;
        if self.home.tab == TOOLS && self.home.deep == 0 {
            self.draw_groups(self.top_y() + self.m(34.0, 44.0) + 22.0 * u);
        }
        self.g.save();
        let show = self.ui.ease(id("tiles shown"), (self.home.deep == 0) as u8 as f32, 0.22);
        self.g.fade(show);
        self.g.shift(0.0, -up);
        self.draw_tiles(&items, w, edge, self.home.deep == 0);
        self.g.restore();
        self.g.save();
        self.g.fade(less);
        let intro = self.home.entered;
        let k = self.ui.since(intro, 0.1, 0.5);
        self.g.shift(0.0, 24.0 * u * (1.0 - glide(k)));
        self.g.fade(k);
        if let Some((old, at)) = self.home.old.clone() {
            let k = self.ui.since(at, 0.0, 0.1);
            if k < 1.0 {
                let l = self.lay_info(&old);
                self.g.save();
                self.g.fade(1.0 - k);
                let off = self.ui.off;
                self.ui.off = true;
                self.draw_info(&old, &l, h - 76.0 * u - l.first - up, 0);
                self.ui.off = off;
                self.g.restore();
            } else {
                self.home.old = None;
            }
        }
        let shown = self.home.shown;
        let k = self.ui.since(shown, 0.05, 0.2);
        self.g.save();
        self.g.fade(k);
        self.g.shift(0.0, 8.0 * u * (1.0 - glide(k)));
        self.draw_info(&info, &layout, base - up, self.home.deep);
        self.g.restore();
        if self.views.is_empty() {
            let hints = self.home_hints();
            self.draw_hints(&hints);
        }
        self.g.restore();
    }
    pub fn home_hints(&self) -> Vec<(Cap, &'static str)> {
        if self.home.moving.is_some() {
            return vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Move"), (Cap::Open, "Put down"), (Cap::Back, "Cancel")];
        }
        let mut l = vec![(
            Cap::Open,
            if self.selected().is_some_and(|i| i.thing().is_some_and(|t| t.sort.is_game()) && self.ui.focus == tile_id(&i.id)) {
                "Play"
            } else {
                "Open"
            },
        )];
        if let Some(t) = self.focused_todo() {
            l.push((Cap::Tick, if t.done { "Undo" } else { "Tick off" }));
        }
        if self.selected().is_some_and(|i| i.can_pin()) {
            l.push((Cap::Options, "Options"));
        }
        if !self.home.trail.is_empty() || self.home.deep > 0 {
            l.push((Cap::Back, "Back"));
        }
        l.extend([(Cap::Search, "Search"), (Cap::Centre, "Control Centre"), (Cap::Left, ""), (Cap::Right, "Switch section")]);
        l
    }
    /// The to-do on the card that's focused.
    pub fn focused_todo(&self) -> Option<Todo> {
        self.home.info.rows.iter().flat_map(|r| &r.cards).find(|c| c.key == self.ui.focus).and_then(|c| c.todo.clone())
    }
    /// The page slides up to the row of the card you're on.
    fn follow_focus(&mut self, info: &Info) {
        let f = self.ui.focus;
        if f == self.home.last_focus || !self.views.is_empty() {
            return;
        }
        self.home.last_focus = f;
        let (u, edge, w) = (self.u, self.edge(), self.g.w);
        for (n, row) in info.rows.iter().enumerate() {
            let mut x = 0.0;
            for c in &row.cards {
                let cw = self.m(c.wide.1, c.wide.0);
                if c.key == f {
                    self.home.deep = n + self.below();
                    let s = self.home.scrolls.entry(row.key).or_default();
                    s.max = f32::MAX;
                    s.show(x, x + cw, w - edge * 2.0, 40.0 * u, 40.0 * u);
                    return;
                }
                x += cw + 16.0 * u;
            }
        }
        if self.ui.keys {
            self.home.deep = 0;
        }
    }

    fn draw_tiles(&mut self, items: &Rc<Vec<Item>>, w: f32, edge: f32, live: bool) {
        let u = self.u;
        let (small, big, gap, _) = self.row_sizes();
        let y = self.tiles_top();
        let at = self.home.at;
        if !self.pulled_now().0
            && let Some((_, place)) = self.home.turn.take()
        {
            self.home.kept = Some((at as f32 - place.round()).max(0.0));
        }
        if self.ui.keys {
            self.home.kept = None;
        }
        let from = match self.home.turn {
            Some((from, _)) => self.ui.stand(id("shift"), from),
            None => self.ui.ease(id("shift"), self.row_from(), 0.34),
        };
        let shift = from * (small + gap);
        let entered = self.home.entered;
        let off = self.ui.off;
        self.ui.off |= !live;
        self.ui.row = 3;
        let mut x = edge;
        let mut last: Option<(usize, R, f32)> = None;
        let mut xs = HashMap::new();
        for (i, item) in items.iter().enumerate() {
            let key = tile_id(&item.id);
            let sel = self.ui.ease_from(key ^ 11, 0.0, (i == at) as u8 as f32, 0.3);
            let size = small + (big - small) * sel;
            let m = 8.0 * u * sel;
            if i > 0 {
                x += m;
            }
            let mut px = x - shift;
            if let Some((from, start)) = self.home.slid.get(&item.id).copied() {
                let k = self.ui.since(start, 0.0, 0.28);
                px += (from - x) * (1.0 - glide(k));
            }
            xs.insert(item.id.clone(), px + shift);
            // Also halfway, so it goes on from there if it has to move again.
            let k = self.ui.since(entered, 0.032 * i.min(12) as f32, 0.5);
            let e = glide(k);
            px += 90.0 * u * (1.0 - e);
            let mut a = r(px, y, size, size);
            x += size + gap + m;
            let held = self.dragging.as_ref().filter(|d| d.on && d.id == item.id).map(|d| d.grab);
            if let Some(g) = held {
                a.x = self.home.drag_x - g * size;
            }
            if a.right() < -20.0 || a.x > w + 20.0 {
                if a.x < w * 2.5 {
                    self.pics.get(item.picture(), Size::Tile);
                }
                let ii = i;
                self.ui.put(&self.g, key, a, act(move |a| a.press_tile(ii))).first = i == at;
                continue;
            }
            if held.is_some() {
                last = Some((i, a, sel));
                continue;
            }
            self.g.save();
            self.g.fade(e * e);
            self.draw_tile(item, i, a, sel, false);
            self.g.restore();
        }
        if let Some((i, a, sel)) = last {
            self.draw_tile(&items[i].clone(), i, a, sel, true);
        }
        self.home.xs = xs;
        self.ui.off = off;
    }
    /// Where the selected tile is.
    pub fn tile_place(&self) -> R {
        if self.home.tab == HOME {
            return self.cross_place();
        }
        let (small, big, gap, _) = self.row_sizes();
        let at = self.home.at;
        let from = self.home.turn.map_or_else(|| self.row_from(), |t| t.0);
        r(self.edge() + (at as f32 - from) * (small + gap) + if at > 0 { 8.0 * self.u } else { 0.0 }, self.tiles_top(), big, big)
    }
    /// The row of tiles: a tile, the selected one, the gap, and how many go before the selected one until the row slides.
    fn row_sizes(&self) -> (f32, f32, f32, usize) {
        let (small, big, gap) = (self.m(84.0, 104.0), self.m(128.0, 158.0), 12.0 * self.u);
        (small, big, gap, ((self.g.w * 0.62 - self.edge()) / (small + gap)).floor().max(0.0) as usize)
    }
    pub fn press_tile(&mut self, i: usize) {
        if self.home.moving.is_some() {
            return self.stop_moving(true);
        }
        if self.home.at == i {
            if let Some(it) = self.selected().cloned() {
                self.open_item(&it);
            }
        } else {
            self.home.trail.clear();
            self.select(i, false);
        }
    }
    /// What's on a tile: its picture, or a painting with its name like the title on a game's cover, or an icon.
    pub fn draw_face(&mut self, item: &Item, a: R, radius: f32, big: f32) {
        let u = self.u;
        let at = self.focal(&item.id);
        let shown = item.cover.clone().filter(|c| !self.pics.failed(c, Size::Tile));
        let src = shown.clone().unwrap_or(item.art.clone());
        self.art(&src, Size::Tile, a, radius, if shown.is_some() { at } else { (0.5, 0.5) });
        if shown.is_some() {
            if matches!(item.what, What::Album(_)) {
                let pad = self.m(8.0, 10.0) + 5.0 * u * big;
                let s = self.m(11.5, 14.5) + (self.m(15.0, 19.0) - self.m(11.5, 14.5)) * big;
                let i = s * (1.1 + 0.3 * big);
                let t = self.g.words(&item.title, font((s * 4.0).round() / 4.0).bold().height(1.16).lines(2), a.w - pad * 2.0);
                // The shade reaches as high as the words do.
                let high = ((pad + t.h + i + 5.0 * u) / a.h).min(0.8);
                self.g.blend(
                    a,
                    radius,
                    (0.0, a.bottom()),
                    (0.0, a.y),
                    &[(0.0, night(0.84)), (high * 0.7, night(0.56)), (high, night(0.36)), ((high + 0.26).min(1.0), night(0.0))],
                );
                self.g.say(&t, a.x + pad, a.bottom() - pad - t.h, white(1.0));
                self.g.icon(item.icon, a.x + pad, a.bottom() - pad - t.h - i - 5.0 * u, i, 2.0, white(0.95));
            }
            return;
        }
        if let Some(t) = item.thing()
            && let Some(f) = &t.face
            && !self.pics.failed(f, Size::Tile)
        {
            if let Some(p) = self.pics.get(f, Size::Tile) {
                let s = a.w * 0.54;
                self.g.shadow(r(a.cx() - s * 0.36, a.cy() - s * 0.3, s * 0.72, s * 0.72), s * 0.2, 0.5);
                self.g.whole(&p, r(a.cx() - s / 2.0, a.cy() - s / 2.0, s, s), 1.0, (0.5, 0.5));
            }
            return;
        }
        if item.named || item.thing().is_some()
        // no picture and no icon: then at least its name
        {
            let pad = self.m(8.0, 10.0) + (self.m(12.0, 15.0) - self.m(8.0, 10.0)) * big;
            let size = self.m(11.5, 14.5) + (self.m(16.0, 21.0) - self.m(11.5, 14.5)) * big;
            let bar = if item.tasks != (0, 0) { self.m(8.0, 9.0) + 3.0 * u * big } else { 0.0 };
            self.g.blend(a, radius, (0.0, a.bottom()), (0.0, a.y), &[(0.0, night(0.88)), (0.48, night(0.5)), (0.86, night(0.0))]);
            let t = font((size * 4.0).round() / 4.0).bold().height(1.16).lines(4);
            let words = self.g.words(&item.title, t, a.w - pad * 2.0);
            self.g.say(&words, a.x + pad, a.bottom() - pad - bar - words.h, white(1.0));
        } else {
            self.g.block(a, radius, night(0.28));
            let s = a.w * 0.4;
            self.g.icon(item.icon, a.cx() - s / 2.0, a.cy() - s / 2.0, s, 1.5, white(1.0));
        }
    }
    fn draw_tile(&mut self, item: &Item, i: usize, a: R, sel: f32, held: bool) {
        let u = self.u;
        let key = tile_id(&item.id);
        let on = i == self.home.at;
        let radius = (15.0 + 5.0 * sel) * u;
        let moving = held || self.home.moving.as_ref().is_some_and(|m| m.0 == item.id);
        let down = self.ui.pressed(key);
        let press = self.ui.ease(key ^ 13, if down { 0.96 } else { 1.0 }, 0.12);
        // Where it can be clicked stays the same while it leans or is pressed. Otherwise a mouse on its very edge would be on it, then not,
        // then on it again, without an end.
        let place = self.g.on_screen(a);
        self.g.save();
        let mut z = press;
        if moving {
            z *= 1.05;
            let sway = (self.t * std::f64::consts::PI / 0.32).sin() as f32 * 1.1;
            self.g.spin(a.cx(), a.cy(), sway);
            self.ui.moving = true;
        }
        let (lx, ly) = if moving { (0.0, 0.0) } else { self.leans(key, a) };
        let lean = (lx * lx + ly * ly).sqrt().min(1.0);
        z *= 1.0 + 0.025 * lean;
        self.g.zoom(a.cx(), a.cy(), z);
        if lean > 0.002 {
            self.g.lean(a.cx(), a.cy(), lx, ly);
        }
        if sel > 0.02 && self.s.effects != "off" {
            let src = item.cover.clone().filter(|c| !self.pics.failed(c, Size::Tile)).unwrap_or(item.art.clone());
            if let Some(p) = self.pics.get(&src, Size::Tile) {
                let since = self.ui.since(self.ui.focused_at, 0.0, 0.7);
                let k = if on && self.ui.is(key) && !self.ui.calm { 0.62 + 0.38 * (1.0 - glide(since)) } else { 0.5 };
                self.g.halo(&p, a.grow(9.0 * u), sel * k);
            }
        }
        self.g.shadow(a.moved(0.0, 6.0 * u), 22.0 * u, if moving { 0.6 } else { 0.36 });
        self.draw_face(item, a, radius, sel);
        if lean > 0.01 {
            self.g.sheen(a, radius, (a.cx() + lx * a.w * 0.5, a.cy() + ly * a.h * 0.5), a.w * 0.95, 0.22 * lean);
        }
        if on && self.ui.is(key) && !self.ui.calm {
            let f = self.ui.since(self.ui.focused_at, 0.0, 0.4);
            if f < 1.0 {
                self.g.block(a, radius, white(0.2 * (1.0 - glide(f))));
            }
        }
        let (open, done) = item.tasks;
        let all = open + done;
        if all > 0 {
            let (px, py, bh) = (self.m(8.0, 10.0) + 5.0 * u * sel, self.m(7.0, 9.0) + 4.0 * u * sel, self.m(3.0, 4.0) + u * sel);
            let b = r(a.x + px, a.bottom() - py - bh, a.w - px * 2.0, bh);
            let k = self.ui.ease(key ^ 17, done as f32 / all as f32, 0.4);
            self.g.block(b, bh, white(0.34));
            if k > 0.0 {
                self.g.block(r(b.x, b.y, (b.w * k).max(bh), bh), bh, white(1.0));
            }
        }
        if let What::Tool(t) = &item.what
            && let Some(word) = self.live_word(t)
        {
            // What it has to say right now.
            let f = font(self.m(10.5, 13.5)).weight(650).digits();
            let words = self.g.words(&word, f.lines(1), a.w - 26.0 * u);
            let b = r(a.x + 7.0 * u, a.bottom() - words.h - 15.0 * u, words.w + 16.0 * u, words.h + 8.0 * u);
            self.g.block(b, b.h / 2.0, night(0.66));
            self.g.say(&words, b.x + 8.0 * u, b.y + 4.0 * u, white(1.0));
        }
        if item.pinned && !item.fixed {
            let s = self.m(17.0, 22.0);
            let (x, y) = (a.right() - 7.0 * u - s, a.y + 7.0 * u);
            self.g.dot(x + s / 2.0, y + s / 2.0, s / 2.0, night(0.66));
            let k = s * 0.58;
            self.g.icon("pin", x + (s - k) / 2.0, y + (s - k) / 2.0, k, 2.2, white(1.0));
        }
        let it = item.clone();
        {
            let s = self.ui.put(&self.g, key, a, act(move |a| a.press_tile(i)));
            s.r = place;
            s.first = on;
            if item.can_pin() || item.what == What::Welcome {
                s.alt = act(move |a| {
                    a.select(i, true);
                    a.options(it.clone(), false)
                });
            }
        }
        if on {
            let focused = self.ui.is(key) || moving;
            self.tile_ring(a, radius, focused, sel);
        }
        self.g.restore();
        if on && !moving && sel > 0.4 {
            let size = self.m(15.0, 24.0);
            let most = (560.0 * u).min(self.g.w - self.tile_place().right() - 20.0 * u - self.edge() * 0.25).max(40.0 * u);
            let show = self.home.shown;
            let k = self.ui.since(show, 0.1, 0.25);
            if k > 0.0 {
                let t = self.g.words(&item.title, font(size).title(), most);
                let (x, y) = (a.right() + 20.0 * u, a.bottom() - t.h * 0.98);
                self.g.save();
                self.g.fade(k);
                self.g.shadow(r(x + t.w * 0.1, y + t.h * 0.4, t.w * 0.8, t.h * 0.2), 46.0 * u, 0.26);
                self.g.say_on(&t, x, y, white(1.0));
                self.g.restore();
            }
        }
    }
    /// The ring around the selected tile. Light runs round it once when you arrive.
    pub fn tile_ring(&mut self, a: R, radius: f32, focused: bool, sel: f32) {
        let u = self.u;
        let w = self.m(2.0, 3.0);
        let ring = a.grow(7.0 * u - w / 2.0);
        let rr = radius + 6.0 * u;
        let start = self.ui.focused_at;
        let k = self.ui.ease(id("tile ring"), if focused { 1.0 } else { 0.4 }, 0.15);
        self.g.save();
        self.g.fade(sel);
        self.g.frame(ring, rr, w, accent(0.74 * k));
        let shine =
            Shine { a: self.g.on_screen(a), ring: self.g.on_screen(ring), round: rr, width: w, radius, start, strong: self.g.alpha };
        self.g.restore();
        if !focused || self.ui.calm || self.t - start >= Shine::LASTS {
            return;
        }
        // Nothing lies on top of it, so it can be drawn over the finished interface: then all the rest doesn't have to be drawn again and
        // again.
        if self.views.is_empty() && self.leaving.is_empty() && self.g.upright() {
            self.shine = Some(shine);
        } else {
            self.ui.moving = true;
            self.draw_shine_now(&shine, self.t);
        }
    }
    /// The light on its way round, and the glint that crosses the picture.
    pub fn draw_shine(&mut self) {
        if let Some(s) = self.shine.take() {
            self.draw_shine_now(&s, self.t);
            self.shine = Some(s);
        }
    }
    fn draw_shine_now(&mut self, l: &Shine, t: f64) {
        let Shine { a, ring, round: rr, width: w, radius, start, strong } = *l;
        let since = |wait: f32, secs: f32| (((t - start) as f32 - wait) / secs).within(0.0, 1.0);
        self.g.save();
        self.g.plainly(strong);
        {
            let s = since(0.0, 1.3);
            if s < 1.0 {
                let e = smooth(s);
                let turn = (-60.0 + 360.0 * e).to_radians();
                let (dx, dy) = (turn.sin(), -turn.cos());
                let d = ring.w * 0.72;
                let (from, to) = ((ring.cx() - dx * d * 0.2, ring.cy() - dy * d * 0.2), (ring.cx() + dx * d, ring.cy() + dy * d));
                let out = 1.0 - (s * 1.0).powi(3);
                self.g.blend_frame(ring, rr, w * 3.2, from, to, &[(0.0, accent(0.0)), (1.0, accent(0.34 * out))]);
                self.g.blend_frame(ring, rr, w, from, to, &[(0.0, accent(0.0)), (0.7, accent(out))]);
            }
            let g = since(0.12, 0.9);
            if g > 0.0 && g < 1.0 {
                let x = a.x + a.w * (-0.6 + 2.2 * glide(g));
                let s = a.w * 0.24;
                self.g.blend(
                    a,
                    radius,
                    (x - s, a.cy() - s * 0.3),
                    (x + s, a.cy() + s * 0.3),
                    &[(0.0, white(0.0)), (0.5, white(0.24)), (1.0, white(0.0))],
                );
            }
        }
        self.g.restore();
    }
}

/// Where the parts of the text below the tiles go, counted from its top.
pub struct Lay {
    title: f32,
    title_h: f32,
    text: f32,
    buttons: f32,
    rows: Vec<(f32, f32, f32)>,
    first: f32,
    long: bool,
    by: f32,
    logo: Option<(f32, f32)>,
}
impl App {
    fn meta_type(&self) -> Type {
        font(self.m(13.0, 18.0))
    }
    fn title_type(&self, long: bool) -> Type {
        font(if long { 48.0 } else { 66.0 } * self.u).bold().apart(-0.015).height(1.1).lines(2)
    }
    fn text_type(&self) -> Type {
        font(self.m(14.0, 21.0)).height(1.45).lines(3)
    }
    /// In a very small window the cards are below it, and come up when you go down to them. Otherwise the first row is always there.
    fn below(&self) -> usize {
        (self.g.h < 620.0 * self.dpi) as usize
    }
    pub fn lay_info(&mut self, info: &Info) -> Lay {
        let u = self.u;
        let long = info.title.chars().count() > 26;
        let mut y = if info.meta.is_empty() { 0.0 } else { self.m(13.0, 18.0) * 1.33 };
        let title = y + 4.0 * u;
        let logo = info.logo.as_ref().and_then(|l| self.pics.get(l, Size::Card)).map(|p| {
            let s = (520.0 * u / p.w).min(170.0 * u / p.h);
            (p.w * s, p.h * s)
        });
        let tt = self.title_type(long);
        let title_h = match logo {
            Some((_, h)) => h + 14.0 * u,
            None => {
                let w = self.g.words(&info.title, tt, self.title_width());
                w.h + tt.size * 0.16
            }
        };
        y = title + title_h;
        let text = y;
        if !info.text.is_empty() {
            y += self.g.words(&info.text, self.text_type(), self.text_width()).h;
        }
        y += 26.0 * u;
        let buttons = y;
        if !info.buttons.is_empty() {
            y += self.m(38.0, 56.0);
        }
        let mut rows = vec![];
        let small = self.below() > 0;
        for (i, row) in info.rows.iter().enumerate() {
            let ch = if row.widgets { self.m(134.0, 204.0) } else { self.m(76.0, 116.0) };
            if i == 0 {
                let c = y + 34.0 * u;
                rows.push((y, c, ch));
                y = c + ch;
            } else {
                let t = y + 24.0 * u;
                let c = t + self.m(13.0, 18.0) * 1.4 + 16.0 * u;
                rows.push((t, c, ch));
                y = c + ch;
            }
        }
        let first = match rows.first() {
            Some(f) if !small => f.1 + f.2,
            _ => buttons + self.m(38.0, 56.0) + if small { 0.0 } else { 34.0 * u + self.m(76.0, 116.0) },
        };
        // If the row you're on doesn't fit, what's under the title makes room piece by piece.
        let under = title + title_h;
        let room = self.g.h - 64.0 * u - (self.top_y() + self.m(34.0, 44.0) + 24.0 * u);
        let n = self.home.deep.saturating_sub(small as usize).min(rows.len().saturating_sub(1));
        let by = if n > 0 || small && self.home.deep > 0 && !rows.is_empty() {
            let mut stops = vec![(text - under).max(0.0), (buttons - under - 18.0 * u).max(0.0)];
            stops.extend(rows.iter().enumerate().map(|(i, r)| (r.0 - under - if i == 0 { 0.0 } else { 18.0 * u }).max(0.0)));
            let end = rows[n].1 + rows[n].2;
            let own = stops[n + 2];
            stops.into_iter().find(|s| end - s <= room).unwrap_or(own)
        } else {
            0.0
        };
        Lay { title, title_h, text, buttons, rows, first, long, by, logo }
    }
    fn title_width(&self) -> f32 {
        (830.0 * self.u).min(self.g.w - self.edge() * 2.0)
    }
    fn text_width(&self) -> f32 {
        (690.0 * self.u).max(420.0 * self.dpi).min(self.g.w - self.edge() * 2.0)
    }
    fn draw_info(&mut self, info: &Info, l: &Lay, top: f32, deep: usize) {
        let (u, x, w) = (self.u, self.edge(), self.g.w);
        let by = self.ui.ease(id(("by", &info.id)), l.by, 0.42);
        let under = l.title + l.title_h;
        if !info.meta.is_empty() {
            self.g.text(&info.meta, x, top, self.meta_type(), w - x * 2.0, QUIET);
        }
        match (l.logo, &info.logo) {
            (Some((lw, lh)), Some(src)) => {
                if let Some(p) = self.pics.get(src, Size::Card) {
                    self.g.whole(&p, r(x, top + l.title + 4.0 * u, lw, lh), 1.0, (0.0, 0.5));
                }
            }
            _ => {
                self.g.text(&info.title, x, top + l.title, self.title_type(l.long), self.title_width(), white(1.0));
            }
        }
        let fade = |a: &mut App, at: f32, key: u64| -> f32 {
            let up = deep > 0 && at - l.by < under - 2.0;
            a.ui.ease(key, if up { 0.0 } else { 1.0 }, 0.25)
        };
        let k = fade(self, l.text, id(("fade text", &info.id)));
        if k > 0.0 && !info.text.is_empty() {
            self.g.save();
            self.g.fade(k);
            self.g.text(&info.text, x, top + l.text - by, self.text_type(), self.text_width(), white(0.88));
            self.g.restore();
        }
        let k = fade(self, l.buttons, id(("fade buttons", &info.id)));
        let off = self.ui.off;
        self.ui.row = 4;
        self.g.save();
        self.g.fade(k);
        self.ui.off |= k < 0.5;
        let mut bx = x;
        for (i, b) in info.buttons.iter().enumerate() {
            let a =
                self.pill(b.key, (bx, top + l.buttons - by), &b.label, b.icon, if i == 0 { 230.0 * u } else { 0.0 }, i == 0, b.act.clone());
            bx = a.right() + 14.0 * u;
        }
        self.ui.off = off;
        self.g.restore();
        let below = self.below();
        if below > 0 && !info.rows.is_empty() {
            let k = self.ui.ease(id("more below"), (deep == 0) as u8 as f32, 0.25);
            if k > 0.01 {
                let s = self.m(18.0, 22.0);
                self.g.icon("chevron-down", self.g.w / 2.0 - s / 2.0, self.g.h - s - self.m(10.0, 14.0), s, 2.0, white(0.6 * k));
            }
        }
        let come = self.ui.ease(id("cards come up"), (below == 0 || deep > 0) as u8 as f32, 0.3);
        for (n, row) in info.rows.iter().enumerate() {
            let (ty, cy, ch) = l.rows[n];
            self.ui.row = 5 + n as u32;
            let k = fade(self, ty, id(("fade row", &info.id, n)));
            let (ty, cy) = (top + ty - by, top + cy - by);
            if cy > self.g.h + 40.0 || cy + ch < 0.0 || come < 0.01 {
                self.row_spots(row, cy, ch);
                continue;
            }
            self.g.save();
            self.g.fade(k * come);
            self.ui.off |= k < 0.5;
            if n > 0 && !row.title.is_empty() {
                let size = self.m(13.0, 18.0);
                let t = self.g.words(&row.title, font(size).bold().height(1.4), 600.0 * u);
                self.g.say(&t, x, ty, QUIET);
                let next = self.ui.ease(id(("chevron", n)), (n + below == deep + 1) as u8 as f32, 0.25);
                self.g.icon("chevron-down", x + t.w + size * 0.35, ty + size * 0.18, size * 1.05, 2.0, white(0.8 * next));
                let key = id(("row title", n));
                let s = self.ui.put(&self.g, key, r(x, ty, t.w + size * 1.5, t.h), act(move |a| a.home.deep = n + below));
                s.mouse_only = true;
            }
            // Cards that only just peek in would lie under the keys at the bottom.
            let peek = if n + below > deep && n > 0 && self.g.w >= 760.0 * self.dpi {
                ((self.g.h - 58.0 * u - cy) / (50.0 * u)).within(0.0, 1.0)
            } else {
                1.0
            };
            if peek > 0.0 {
                self.g.fade(peek);
                self.draw_cards(row, cy, ch, w, x);
            } else {
                self.row_spots(row, cy, ch);
            }
            self.ui.off = off;
            self.g.restore();
        }
    }
    /// Cards that are below the window can still be reached with the keys.
    fn row_spots(&mut self, row: &Row, y: f32, h: f32) {
        let mut x = self.edge() - self.home.scrolls.get(row.key).map_or(0.0, |s| s.at);
        for c in &row.cards {
            let cw = self.m(c.wide.1, c.wide.0);
            self.ui.put(&self.g, c.key, r(x, y, cw, h), c.act.clone());
            x += cw + 16.0 * self.u;
        }
    }
    fn draw_cards(&mut self, row: &Row, y: f32, h: f32, w: f32, edge: f32) {
        let gap = 16.0 * self.u;
        let total: f32 = row.cards.iter().map(|c| self.m(c.wide.1, c.wide.0) + gap).sum::<f32>() - gap;
        let mut s = self.home.scrolls.get(row.key).copied().unwrap_or_default();
        s.step(&mut self.ui, total - (w - edge * 2.0));
        self.home.scrolls.insert(row.key, s);
        let mut x = edge - s.at;
        for c in &row.cards {
            let cw = self.m(c.wide.1, c.wide.0);
            let a = r(x, y, cw, h);
            x += cw + gap;
            let sp = self.ui.put(&self.g, c.key, a, c.act.clone());
            sp.alt = c.alt.clone();
            if a.right() < 0.0 || a.x > w {
                continue;
            }
            self.draw_card(c, a, row.widgets);
        }
    }
    pub fn draw_card(&mut self, c: &Card, a: R, large: bool) {
        let u = self.u;
        let (px, py, radius) = if large { (22.0 * u, 19.0 * u, 18.0 * u) } else { (18.0 * u, 15.0 * u, 14.0 * u) };
        let hot = self.ui.ease(c.key ^ 21, (self.ui.hot(c.key) || self.ui.lit(c.key)) as u8 as f32, 0.15);
        let inner = r(a.x + px, a.y + py, a.w - px * 2.0, a.h - py * 2.0);
        let (x, y, iw, bottom) = (inner.x, inner.y, inner.w, inner.bottom());
        let ks = self.m(12.0, 16.0);
        let kicker = font(ks);
        let ts = if large { self.m(14.0, 19.0) } else { self.m(13.0, 17.5) };
        let task = font(ts).height(1.3).lines(2);
        let name = font(self.m(16.0, 24.0)).bold().height(1.2).lines(2);
        let plain = |a_: &App| a_.g.glass(a, radius, mix(GLASS, GLASS_HOT, hot), 0.13 + 0.2 * hot);
        let violet = |a_: &App| {
            a_.g.glass(a, radius, GLASS, 0.16 + 0.2 * hot);
            a_.g.blend(
                a,
                radius,
                (a.x, a.cy() - a.w * 0.2),
                (a.right(), a.cy() + a.w * 0.2),
                &[
                    (0.0, mix(rgba(84, 68, 150, 0.8), rgba(104, 86, 178, 0.86), hot)),
                    (1.0, mix(rgba(52, 58, 92, 0.3), rgba(70, 78, 118, 0.4), hot)),
                ],
            );
        };
        // the brighter the picture, the more it steps back behind the words
        let picture = |a_: &mut App, src: &Src, size: Size, at: (f32, f32), dark: f32| {
            let dark = a_.pics.get(src, size).map_or(dark, |p| (dark + ((p.bright - 0.26) * 1.1).within(0.0, 0.34)).min(dark.max(0.64)));
            a_.art_near(src, size, a, radius, at, hot);
            a_.g.blend(
                a,
                radius,
                (0.0, a.bottom()),
                (0.0, a.y),
                &[(0.0, night(0.92 - 0.1 * hot)), (0.6, night(dark - 0.12 * hot)), (1.0, night(dark - 0.12 * hot))],
            );
        };
        let days_line = |a_: &App, n: String, unit: &str, big: f32, y: f32| {
            let t = a_.g.words(&n, font(big).weight(500).digits().height(1.0), 400.0 * u);
            a_.g.say(&t, x - big * 0.04, y, white(1.0));
            if !unit.is_empty() {
                let s = a_.m(13.0, 17.5);
                a_.g.text(unit, x + t.w + s * 0.45, y + big * 0.85 - s * 1.08, font(s), iw - t.w - s * 0.45, white(1.0));
            }
        };
        match &c.face {
            Face::Own(f) => {
                let f = f.clone();
                f(self, a, hot, radius);
            }
            Face::Words { kicker: k, text } => {
                plain(self);
                self.g.text(k, x, y, kicker, iw, QUIET);
                let t = self.g.words(text, task, iw);
                self.g.say(&t, x, bottom - t.h, white(1.0));
            }
            Face::Count { kicker: k, n } => {
                plain(self);
                self.g.text(k, x, y, kicker, iw + 6.0 * u, QUIET);
                days_line(self, n.to_string(), "", 42.0 * u, bottom - 42.0 * u);
            }
            Face::Note { kicker: k, title, src, at } => {
                picture(self, src, Size::Card, *at, 0.62);
                self.g.text(k, x, y, kicker, iw, QUIET);
                let t = self.g.words(title, task.bold(), iw);
                self.g.say(&t, x, bottom - t.h, white(1.0));
            }
            Face::Todo { from } => {
                let Some(t) = &c.todo else { return };
                plain(self);
                let d = self.m(19.0, 25.0);
                let tick = id((c.key, "tick"));
                self.tick_mark(x, y, d, t.done, self.ui.hot(tick));
                let td = t.clone();
                {
                    let s = self.ui.put(&self.g, tick, r(x, y, d, d).grow(9.0 * u), act(move |a| a.tick(&td)));
                    s.mouse_only = true;
                }
                let dim = if t.done { 0.62 } else { 1.0 };
                let (due, level) =
                    t.due.map_or((if from.is_some() { String::new() } else { "To do".into() }, Level::None), |d| countdown(d, self.now));
                let mut c2 = level_colour(level);
                c2[3] *= dim;
                let dx = x + d + 12.0 * u;
                let dw = if due.is_empty() {
                    0.0
                } else {
                    self.g.text(&due, dx, y + (d - ks * 1.33) / 2.0, kicker.bold(), iw - d, c2).0 + 12.0 * u
                };
                if let Some(f) = from {
                    self.g.text(f, dx + dw, y + (d - ks * 1.33) / 2.0, kicker.right(), iw - d - 12.0 * u - dw, white(0.8 * dim));
                }
                let w = self.g.words(&t.label, task.strike(t.done), iw);
                self.g.say(&w, x, bottom - w.h, white(dim));
            }
            Face::Exam(e) => {
                violet(self);
                let d = days_between(self.now, e.due.at);
                self.g.text(&e.title, x, y - 2.0 * u, kicker, iw, QUIET);
                let big = 42.0 * u;
                days_line(
                    self,
                    if d == 0 { "Today".into() } else { d.to_string() },
                    match d {
                        0 => "",
                        1 => "day to go",
                        _ => "days to go",
                    },
                    big,
                    a.cy() - big * 0.48,
                );
                self.g.text(&due_date(e.due, self.now), x, bottom - ks * 1.33 + 2.0 * u, kicker, iw, QUIET);
            }
            Face::Chapter { c: ch, here } => {
                if ch.empty {
                    self.g.glass(a, radius, mix(rgba(38, 49, 66, 0.12), GLASS_HOT, hot), 0.0);
                    self.g.frame(a.grow(-0.75 * u), radius, 1.5 * u, white(0.22));
                } else {
                    plain(self);
                }
                let top: Vec<String> = [here.then(|| "You were here".to_string()), (ch.minutes > 1).then(|| format!("{} min", ch.minutes))]
                    .into_iter()
                    .flatten()
                    .collect();
                let mut yy = y;
                if !top.is_empty() {
                    yy += self.g.text(&top.join("  ·  "), x, yy, kicker, iw, QUIET).1 + 3.0 * u;
                }
                yy += self.g.text(&ch.title, x, yy, task.bold().lines(1), iw, white(1.0)).1 + 3.0 * u;
                let about = if ch.empty {
                    "Nothing here yet"
                } else if ch.about.is_empty() && ch.minutes == 1 {
                    "Less than a minute"
                } else {
                    &ch.about
                };
                let s = self.m(12.0, 15.0);
                let n = (((bottom + 2.0 * u - yy) / (s * 1.32)).floor() as u32).within(1, 3);
                self.g.text(about, x, yy, font(s).height(1.32).lines(n), iw, QUIET);
            }
            Face::Thing { icon, about, title } => {
                plain(self);
                self.g.icon(icon, x, y + ks * 0.08, ks * 1.2, 2.0, QUIET);
                self.g.text(about, x + ks * 1.7, y, kicker, iw - ks * 1.7, QUIET);
                let t = self.g.words(title, task, iw);
                self.g.say(&t, x, bottom - t.h, white(1.0));
            }
            Face::Picture { src } => {
                self.art_near(src, Size::Card, a, radius, (0.5, 0.3), hot);
                if hot > 0.0 {
                    self.g.block(a, radius, white(0.1 * hot));
                }
            }
            Face::Film { src, secs } => {
                self.art_near(src, Size::Card, a, radius, (0.5, 0.4), hot);
                if hot > 0.0 {
                    self.g.block(a, radius, white(0.1 * hot));
                }
                crate::media::film_mark(self, a, *secs);
            }
            Face::Continue { title, line, src } => {
                picture(self, src, Size::Card, (0.5, 0.3), 0.3);
                self.g.text("Carry on", x, y, kicker, iw, QUIET);
                let t = self.g.words(title, name, iw);
                let yy = bottom - ks * 1.33;
                self.g.text(line, x, yy, kicker, iw, QUIET);
                self.g.say(&t, x, yy - t.h - 2.0 * u, white(1.0));
            }
            Face::Day { title, src } => {
                picture(self, src, Size::Card, (0.5, 0.3), 0.16);
                self.g.text("Picture of the day", x, y, kicker, iw, QUIET);
                let t = self.g.words(title, name, iw);
                self.g.say(&t, x, bottom - t.h, white(1.0));
            }
            Face::Site { title, line, icon } => {
                picture(self, icon, Size::Card, (0.5, 0.0), 0.36);
                self.g.text("Study", x, y, kicker, iw, QUIET);
                let yy = bottom - ks * 1.33;
                self.g.text(line, x, yy, kicker, iw, QUIET);
                let t = self.g.words(title, name, iw);
                self.g.say(&t, x, yy - t.h - 2.0 * u, white(1.0));
            }
            Face::Next { list, all } => {
                plain(self);
                let k = if *all > 3 { format!("Next of {all} to-dos") } else { "To-dos".into() };
                self.g.text(&k, x, y, kicker, iw, QUIET);
                let from = y + ks * 1.33 + 8.0 * u;
                let step = (bottom - from) / list.len().max(1) as f32;
                for (i, t) in list.iter().enumerate() {
                    let cy = from + step * (i as f32 + 0.5);
                    let d = self.m(19.0, 25.0);
                    let tick = id((c.key, "tick", i));
                    self.tick_mark(x, cy - d / 2.0, d, t.done, self.ui.hot(tick));
                    let td = t.clone();
                    {
                        let s = self.ui.put(&self.g, tick, r(x, cy - d / 2.0, d, d).grow(5.0 * u), act(move |a| a.tick(&td)));
                        s.mouse_only = true;
                    }
                    let dim = if t.done { 0.62 } else { 1.0 };
                    let (due, level) = t.due.map_or((stem(&t.path).to_string(), Level::None), |d| countdown(d, self.now));
                    let mut dc = level_colour(level);
                    dc[3] *= dim;
                    let dt = if level == Level::None { kicker } else { kicker.bold() };
                    let dw = self.g.wide(&due, dt).min(iw * 0.42);
                    self.g.text(&due, x + iw - dw, cy - ks * 0.665, dt.right(), dw, dc);
                    self.g.text(
                        &t.label,
                        x + d + 13.0 * u,
                        cy - ts * 0.65,
                        task.lines(1).strike(t.done),
                        iw - d - 26.0 * u - dw,
                        white(dim),
                    );
                }
            }
            Face::Plan { next, when, blocks, left } => {
                plain(self);
                let ky = self
                    .g
                    .text(
                        &if *left > 0 { format!("Your day · {left} to go") } else { "Your day".into() },
                        inner.x,
                        inner.y,
                        kicker,
                        inner.w,
                        QUIET,
                    )
                    .1;
                let t = self.g.words(next, font(self.m(15.0, 21.0)).weight(600).lines(2), inner.w);
                self.g.say(&t, inner.x, inner.y + ky + 7.0 * u, white(1.0));
                if !when.is_empty() {
                    self.g.text(when, inner.x, inner.y + ky + 10.0 * u + t.h, font(self.m(12.5, 16.0)).digits(), inner.w, QUIET);
                }
                // The whole day as one line.
                let now = (self.now.rem_euclid(DAY) / 60) as i32;
                let (from, to) = (
                    blocks.iter().map(|b| b.0).min().unwrap_or(540).min(540).min(now),
                    blocks.iter().map(|b| b.1).max().unwrap_or(1320).max(1200).max(now),
                );
                let bar = r(inner.x, inner.bottom() - 27.0 * u, inner.w, 11.0 * u);
                let x = |m: i32| bar.x + bar.w * (m - from) as f32 / (to - from) as f32;
                self.g.block(bar, bar.h, white(0.12));
                for (b0, b1, done) in blocks {
                    self.g.block(
                        r(x(*b0), bar.y, (x(*b1) - x(*b0) - 1.5 * u).max(3.0 * u), bar.h),
                        4.0 * u,
                        if *done { white(0.32) } else { accent(0.95) },
                    );
                }
                self.g.block(r(x(now) - 1.5 * u, bar.y - 5.0 * u, 3.0 * u, bar.h + 10.0 * u), 2.0 * u, white(1.0));
                let s = font(self.m(10.5, 12.5)).digits();
                self.g.text(&crate::plan::time(from), bar.x, bar.bottom() + 5.0 * u, s, 80.0 * u, white(0.5));
                let e = self.g.words(&crate::plan::time(to.min(1439)), s, 80.0 * u);
                self.g.say(&e, bar.right() - e.w, bar.bottom() + 5.0 * u, white(0.5));
            }
            Face::Cards { n, deck, known, front } => {
                plain(self);
                let ring = self.m(17.0, 25.0);
                self.g.text(
                    &if *n == 1 { "1 card for today".into() } else { format!("{n} cards for today") },
                    x,
                    y,
                    kicker,
                    iw - ring * 2.2,
                    QUIET,
                );
                let (cx, cy) = (x + iw - ring, y + ring);
                self.g.ring(cx, cy, ring, 3.5 * u, white(0.16));
                if *known > 0.004 {
                    self.g.arc(cx, cy, ring, *known, 3.5 * u, accent(1.0));
                }
                let l = self.g.words(deck, kicker, iw);
                self.g.say(&l, x, bottom - l.h, QUIET);
                let t = self.g.words(front, task.lines(3).height(1.28), iw);
                self.g.say(&t, x, bottom - l.h - t.h - 5.0 * u, white(1.0));
            }
            Face::Exams { first, then } => {
                violet(self);
                self.g.text("Next exam", x, y, kicker, iw, QUIET);
                let d = days_between(self.now, first.due.at);
                let line = match then {
                    Some(e) => {
                        let n = days_between(self.now, e.due.at);
                        format!(
                            "Then {}, {}",
                            e.title,
                            match n - d {
                                0 => "the same day".into(),
                                1 => "a day later".into(),
                                _ => format!("in {n} days"),
                            }
                        )
                    }
                    None => due_date(first.due, self.now),
                };
                let l = self.g.words(&line, kicker, iw);
                self.g.say(&l, x, bottom - l.h, QUIET);
                let t = self.g.words(&first.title, task.lines(1), iw);
                self.g.say(&t, x, bottom - l.h - t.h - 2.0 * u, white(1.0));
                let big = 68.0 * u;
                let mid = (y + ks * 1.33 + bottom - l.h - t.h) / 2.0;
                days_line(
                    self,
                    if d == 0 { "Today".into() } else { d.to_string() },
                    match d {
                        0 => "",
                        1 => "day to go",
                        _ => "days to go",
                    },
                    if d == 0 { 52.0 * u } else { big },
                    mid - big / 2.0,
                );
            }
            Face::Week { days, line } => {
                plain(self);
                self.g.text("This week", x, y, kicker, iw, QUIET);
                let l = self.g.words(line, kicker, iw);
                self.g.say(&l, x, bottom - l.h, QUIET);
                let (x0, cw) = (x - 8.0 * u, (iw + 16.0 * u) / 7.0);
                let s = self.m(11.5, 15.0);
                let n = self.m(15.0, 23.0);
                let ch = 13.0 * u + s * 1.33 + n * 1.2 + 6.0 * u + self.m(5.0, 7.0);
                let top = (y + ks * 1.33 + bottom - l.h - ch) / 2.0;
                for (i, (todos, exams)) in days.iter().enumerate() {
                    let t = self.now + i as i64 * DAY;
                    let cx = x0 + cw * i as f32;
                    if i == 0 {
                        self.g.block(r(cx + 2.0 * u, top, cw - 4.0 * u, ch), 12.0 * u, white(0.16));
                    }
                    self.g.text(
                        &WEEKDAYS[weekday(t)][..3],
                        cx,
                        top + 7.0 * u,
                        font(s).centre(),
                        cw,
                        if i == 0 { white(1.0) } else { QUIET },
                    );
                    self.g.text(
                        &civil(t).2.to_string(),
                        cx,
                        top + 7.0 * u + s * 1.33,
                        font(n).height(1.2).centre().digits(),
                        cw,
                        white(1.0),
                    );
                    let dots = (todos + exams).min(3);
                    let d = self.m(5.0, 7.0);
                    let mut dx = cx + cw / 2.0 - (dots as f32 * d + (dots.max(1) - 1) as f32 * 3.0) / 2.0 + d / 2.0;
                    for k in 0..dots {
                        self.g.dot(dx, top + ch - 6.0 * u - d / 2.0, d / 2.0, if k < *exams { rgba(184, 166, 255, 1.0) } else { NOW });
                        dx += d + 3.0;
                    }
                }
            }
            Face::Studied => {
                plain(self);
                self.draw_studied_card(inner, kicker);
            }
            Face::Palette { name, colours } => return self.draw_palette_card(c.key, a, name, colours),
            Face::Board { path } => {
                self.board_small(path, a, radius);
                let h = a.h * 0.42;
                self.g.blend(
                    r(a.x, a.bottom() - h, a.w, h),
                    radius,
                    (0.0, a.bottom() - h),
                    (0.0, a.bottom()),
                    &[(0.0, night(0.0)), (1.0, night(0.85))],
                );
                let t = self.g.words(stem(path), kicker.weight(600), iw);
                self.g.say(&t, x, bottom - t.h, white(0.97));
            }
            Face::Font { name } => {
                plain(self);
                let foot = self.g.words(name, kicker.weight(500), iw);
                self.g.say(&foot, x, bottom - foot.h, white(0.95));
                let size = self.m(19.0, 31.0);
                let t = self.g.words(&self.font_words(), font(size).family(self.g.family(name)), 20000.0);
                let room = bottom - foot.h - y;
                let ty = y + (room - t.h) / 2.0;
                if t.w > iw {
                    self.g.soft_clip(r(a.x + 4.0 * u, a.y, a.w - 8.0 * u, room + py), [0.0, 0.0, 60.0 * u, 0.0]);
                    self.g.say(&t, x, ty, white(1.0));
                    self.g.unsoft();
                } else {
                    self.g.say(&t, x, ty, white(1.0));
                }
            }
            Face::Music => self.draw_music_card(c.key, a, inner, radius, hot, kicker, name),
            Face::Question(q) => {
                plain(self);
                self.g.text("A question for you", x, y, kicker, iw, QUIET);
                let s = self.m(15.0, 22.0);
                let t = self.g.words(q, font(s).height(1.3).lines(4), iw);
                self.g.say(&t, x, bottom - t.h, white(1.0));
            }
            Face::World { n, kinds } => {
                plain(self);
                self.g.text("Your world", x, y, kicker, iw, QUIET);
                if *n == 0 {
                    let l = self.g.words("A town, a forest or just one strange room.", kicker.height(1.35).lines(2), iw);
                    self.g.say(&l, x, bottom - l.h, QUIET);
                    let t = self.g.words("Make the first place", name, iw);
                    self.g.say(&t, x, bottom - l.h - t.h - 3.0 * u, white(1.0));
                } else {
                    let s = self.m(13.0, 17.0);
                    let mut wx = x;
                    let mut lines = vec![vec![]];
                    for (icon, k) in kinds {
                        let t = k.to_string();
                        let w = s * 1.5 + self.g.wide(&t, font(s));
                        if wx + w > x + iw && wx > x {
                            lines.push(vec![]);
                            wx = x;
                        }
                        lines.last_mut().unwrap().push((*icon, t, wx));
                        wx += w + 15.0 * u;
                    }
                    let lh = s * 1.33 + 5.0 * u;
                    let mut ly = bottom - lh * lines.len() as f32 + 5.0 * u;
                    let mid = (y + ks * 1.33 + ly) / 2.0;
                    for l in lines {
                        for (icon, t, wx) in l {
                            self.g.icon(icon, wx, ly + s * 0.1, s * 1.15, 2.0, QUIET);
                            self.g.text(&t, wx + s * 1.5, ly, font(s), 80.0 * u, white(1.0));
                        }
                        ly += lh;
                    }
                    let big = 68.0 * u;
                    days_line(
                        self,
                        n.to_string(),
                        match *n {
                            1 => "thing so far",
                            2..1000 => "things so far",
                            _ => "things",
                        },
                        big,
                        mid - big / 2.0,
                    );
                }
            }
            Face::Trophy { rank, name: tn, goal, have, need } => {
                plain(self);
                let cup = self.m(30.0, 46.0);
                self.draw_cup(rank, a.right() - px - cup, y, cup, true);
                self.g.text("Next trophy", x, y, kicker, iw - cup, QUIET);
                let bar = if *need > 1 { self.m(3.0, 5.0) + 10.0 * u } else { 0.0 };
                let l = self.g.words(goal, kicker.height(1.35).lines(2), iw);
                self.g.say(&l, x, bottom - bar - l.h, QUIET);
                let t = self.g.words(tn, name, iw);
                self.g.say(&t, x, bottom - bar - l.h - t.h - 2.0 * u, white(1.0));
                if bar > 0.0 {
                    let bh = self.m(3.0, 5.0);
                    let b = r(x, bottom - bh, iw, bh);
                    self.g.block(b, bh, white(0.24));
                    let k = *have as f32 / *need as f32;
                    if k > 0.0 {
                        self.g.block(r(b.x, b.y, (b.w * k).max(bh), bh), bh, world::rank_colour(rank));
                    }
                }
            }
            Face::Inbox(n) => {
                plain(self);
                self.g.text("Inbox", x, y, kicker, iw, QUIET);
                let big = 68.0 * u;
                days_line(self, n.to_string(), "", big, bottom - big - ks * 1.5);
                self.g.text(if *n == 1 { "note to sort" } else { "notes to sort" }, x, bottom - ks * 1.33, kicker, iw, QUIET);
            }
        }
        self.ring(c.key, a, radius);
    }
    pub fn draw_cup(&self, rank: &str, x: f32, y: f32, d: f32, earned: bool) {
        let c = world::rank_colour(rank);
        let mut soft = c;
        soft[3] = 0.16;
        self.g.dot(x + d / 2.0, y + d / 2.0, d / 2.0, soft);
        let mut line = c;
        line[3] = 0.55;
        let w = self.m(1.5, 2.0);
        self.g.ring(x + d / 2.0, y + d / 2.0, d / 2.0 - w / 2.0, w, line);
        let s = d * 0.52;
        self.g.icon(if earned { "trophy" } else { "lock" }, x + (d - s) / 2.0, y + (d - s) / 2.0, s, 2.0, c);
    }
}
