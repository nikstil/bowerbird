//! Your pictures, renders, screenshots and films: albums in the section Media, and a gallery sorted by day and month. It only looks and
//! never changes a file.
use crate::{
    app::*,
    base::*,
    boxes::Options,
    gfx::*,
    home::*,
    pages::{Body, Choice, page_key},
    pics::*,
    sounds::Sound,
    ui::*,
    vault::*,
    win,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
};

pub const FILMS: [&str; 9] = ["mp4", "m4v", "mov", "mkv", "webm", "avi", "wmv", "mpg", "mpeg"];
pub fn is_film(p: &str) -> bool {
    FILMS.contains(&ext(p).as_str())
}

/// A picture or a film on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct One {
    pub path: PathBuf,
    /// When it was changed last.
    pub time: i64,
    pub film: bool,
    /// How wide and high it is: 0 if that isn't known yet.
    pub size: (u32, u32),
    /// How long a film is, in seconds.
    pub secs: f32,
    pub bytes: u64,
}
impl One {
    pub fn text(&self) -> String {
        self.path.to_string_lossy().into_owned()
    }
    pub fn src(&self) -> Src {
        if self.film { Src::Thumb(self.path.clone()) } else { Src::File(self.path.clone(), self.time) }
    }
    pub fn shape(&self) -> f32 {
        if self.size.0 == 0 || self.size.1 == 0 { 16.0 / 9.0 } else { self.size.0 as f32 / self.size.1 as f32 }
    }
    pub fn when(&self) -> i64 {
        local(self.time)
    }
    /// Its name, without the date that screenshots carry in it: that's shown anyway.
    pub fn name(&self) -> String {
        let t = self.text();
        let s = stem(&t);
        if s.starts_with("Screenshot") || s.chars().all(|c| c.is_ascii_digit() || c == '_') && s.len() > 13 {
            "Screenshot".into()
        } else {
            s.replace('_', " ")
        }
    }
    pub fn facts(&self) -> String {
        let mut l = vec![format!("{}, {}", capital(&day_said(self.when(), now())), clock(self.when()))];
        if self.size.0 > 0 {
            l.push(format!("{} × {}", self.size.0, self.size.1));
        }
        if self.secs >= 1.0 {
            l.push(length(self.secs));
        }
        l.join("   ·   ")
    }
    pub fn key(&self) -> u64 {
        id(("media", &self.path))
    }
}
/// "today", "yesterday" or a date.
pub fn day_said(at: i64, now: i64) -> String {
    match days_between(at, now) {
        0 => "today".into(),
        1 => "yesterday".into(),
        _ => {
            let (y, m, d) = civil(at);
            let (this, ..) = civil(now);
            format!("{d} {}{}", MONTHS[m as usize - 1], if y == this { String::new() } else { format!(" {y}") })
        }
    }
}
/// How long something lasts: 3:07 or 1:02:45.
pub fn length(secs: f32) -> String {
    let s = secs.max(0.0).round() as u32;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

#[derive(Clone)]
pub struct Album {
    pub id: String,
    pub title: String,
    pub icon: &'static str,
    pub list: Rc<Vec<One>>,
}
/// Films known by now: how large and how long they are. Asking Windows for that takes a moment.
type Known = HashMap<(PathBuf, i64), ((u32, u32), f32)>;
type Seen = (Vec<(String, String, &'static str, Vec<One>)>, Known, bool);
#[derive(Default)]
pub struct Media {
    pub albums: Vec<Album>,
    /// It has been looked at once.
    pub ready: bool,
    /// When it was looked at last.
    pub at: f64,
    known: Known,
    /// Where a look around reports what it finds.
    door: Option<mpsc::Receiver<Seen>>,
    /// Folders you just added. What's in them isn't known yet.
    new: Vec<String>,
}
impl Media {
    pub fn busy(&self) -> bool {
        self.door.is_some()
    }
    pub fn album(&self, id: &str) -> Option<&Album> {
        self.albums.iter().find(|a| a.id == id)
    }
    /// The latest pictures and films of all albums on this computer, not those of your notes.
    pub fn latest(&self, most: usize) -> Vec<One> {
        let mut l: Vec<&One> = self.albums.iter().filter(|a| a.id != "notes").flat_map(|a| a.list.iter().take(most)).collect();
        l.sort_by(|a, b| b.time.cmp(&a.time).then(a.path.cmp(&b.path)));
        l.dedup_by(|a, b| a.path == b.path);
        l.into_iter().take(most).cloned().collect()
    }
    pub fn one(&self, path: &Path) -> Option<&One> {
        self.albums.iter().flat_map(|a| a.list.iter()).find(|o| o.path == path)
    }
}

/// Where to look.
struct Places {
    pictures: PathBuf,
    shots: Vec<PathBuf>,
    films: PathBuf,
    own: Vec<PathBuf>,
    blends: Vec<PathBuf>,
    notes: Vec<One>,
    known: Known,
}
fn time_of(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}
/// Everything that can be shown in a folder and the folders in it.
fn walk(root: &Path, deep: u32, pass_by: &[PathBuf], out: &mut Vec<One>) {
    if root.as_os_str().is_empty() || win::far(root) || out.len() > 20_000 {
        return;
    }
    for e in fs::read_dir(root).into_iter().flatten().flatten() {
        let (p, n) = (e.path(), e.file_name().to_string_lossy().to_lowercase());
        if n.starts_with(['.', '$', '~']) {
            continue;
        }
        let Ok(m) = e.metadata() else { continue };
        if m.is_dir() {
            if deep > 0 && !m.file_type().is_symlink() && !pass_by.contains(&p) {
                walk(&p, deep - 1, pass_by, out);
            }
            continue;
        }
        let film = is_film(&n);
        if !film && (!is_picture(&n) || n.ends_with(".svg")) || m.len() == 0 {
            continue;
        }
        out.push(One { path: p, time: time_of(&m), film, size: (0, 0), secs: 0.0, bytes: m.len() });
    }
}
fn look(w: Places, say: impl Fn(Seen)) {
    let mut known = w.known;
    let mut all: Vec<(String, String, &'static str, Vec<One>)> = vec![];
    let mut l = vec![];
    walk(&w.pictures, 5, &w.shots, &mut l);
    all.push(("pictures".into(), "Pictures".into(), "image", l));
    let mut l = vec![];
    for s in &w.shots {
        walk(s, 3, &[], &mut l);
    }
    let mut films = vec![];
    walk(&w.films, 5, &[], &mut films);
    let (pictures, films): (Vec<One>, Vec<One>) = films.into_iter().partition(|o| !o.film);
    l.extend(pictures);
    all.push(("screenshots".into(), "Screenshots".into(), "camera", l));
    // Renders lie next to the Blender file they come from. A file on the desktop or in a folder with everything says nothing about its
    // neighbours.
    let mut l: Vec<One> = vec![];
    let mut been: Vec<PathBuf> = vec![];
    for b in &w.blends {
        let Some(f) = b.parent() else { continue };
        let name = f.file_name().map_or(String::new(), |n| n.to_string_lossy().to_lowercase());
        if f.parent().is_none_or(|p| p.parent().is_none())
            || ["desktop", "downloads", "documents", "pictures", "onedrive"].contains(&name.as_str())
            || std::env::var_os("USERPROFILE").is_some_and(|h| f == Path::new(&h))
            || been.iter().any(|x| f.starts_with(x))
        {
            continue;
        }
        been.push(f.into());
        walk(f, 2, &[], &mut l);
    }
    l.sort_by(|a, b| a.path.cmp(&b.path));
    l.dedup_by(|a, b| a.path == b.path);
    all.push(("renders".into(), "Renders".into(), "box", l));
    all.push(("films".into(), "Videos".into(), "clapperboard", films));
    all.push(("notes".into(), "In your notes".into(), "file-text", w.notes));
    for f in w.own {
        let mut l = vec![];
        walk(&f, 4, &[], &mut l);
        let t = f.to_string_lossy().into_owned();
        all.push((t.clone(), last(&t).into(), "folder", l));
    }
    // How large they are, from the first bytes of each file.
    let size = |o: &mut One, known: &Known| {
        if let Some((s, secs)) = known.get(&(o.path.clone(), o.time)) {
            o.size = *s;
            o.secs = *secs;
        } else if !o.film
            && let Some((w, h)) = dims(&o.path)
        {
            o.size = (w as u32, h as u32);
        }
    };
    for a in &mut all {
        a.3.sort_by(|a, b| b.time.cmp(&a.time).then(a.path.cmp(&b.path)));
        a.3.truncate(6000);
        for o in &mut a.3 {
            size(o, &known);
        }
    }
    known.clear();
    for o in all.iter().flat_map(|a| &a.3) {
        if o.size.0 > 0 {
            known.insert((o.path.clone(), o.time), (o.size, o.secs));
        }
    }
    let new: Vec<(PathBuf, i64)> =
        all.iter().flat_map(|a| &a.3).filter(|o| o.film && o.size.0 == 0).map(|o| (o.path.clone(), o.time)).collect();
    say((all.clone(), known.clone(), new.is_empty()));
    if new.is_empty() {
        return;
    }
    for k in new {
        known.entry(k.clone()).or_insert_with(|| win::film_facts(&k.0).unwrap_or(((0, 0), 0.0)));
    }
    for a in &mut all {
        for o in &mut a.3 {
            if o.film {
                size(o, &known);
            }
        }
    }
    say((all, known, true));
}

impl App {
    /// Looks for new pictures and films, at most every few seconds. All of it happens out of sight.
    pub fn look_at_media(&mut self) {
        if self.media.busy() || self.media.ready && self.t - self.media.at < 15.0 {
            return;
        }
        self.media.at = self.t;
        let real = self.os.real;
        let test = std::path::absolute(self.data.join("media")).unwrap_or_default();
        let own: Vec<PathBuf> = self.s.albums.iter().map(PathBuf::from).collect();
        let mut blends: Vec<PathBuf> = self.v.files.keys().filter(|p| p.ends_with(".blend")).map(|p| self.v.full(p)).collect();
        let notes: Vec<One> = self
            .v
            .pictures()
            .filter(|f| ext(&f.path) != "svg" && f.size > 0)
            .map(|f| One { path: self.v.full(&f.path), time: f.time, film: false, size: (0, 0), secs: 0.0, bytes: f.size })
            .collect();
        let known = std::mem::take(&mut self.media.known);
        let (send, come) = mpsc::channel();
        self.media.door = Some(come);
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            use windows::Win32::UI::Shell::*;
            let at = |id: &windows::core::GUID, name: &str| if real { win::known_folder(id).unwrap_or_default() } else { test.join(name) };
            let pictures = at(&FOLDERID_Pictures, "Pictures");
            let films = at(&FOLDERID_Videos, "Videos");
            let mut shots = vec![at(&FOLDERID_Screenshots, "Pictures\\Screenshots"), pictures.join("Screenshots")];
            shots.dedup();
            shots.retain(|p| !p.as_os_str().is_empty());
            if real {
                blends.extend(crate::things::blender_files(""));
            }
            let games = if real {
                win::registry(true, "Software\\Valve\\Steam", "SteamPath")
                    .map(|p| PathBuf::from(p.replace('/', "\\")).join("userdata"))
                    .unwrap_or_default()
            } else {
                test.join("Steam")
            };
            for u in fs::read_dir(games).into_iter().flatten().flatten() {
                for g in fs::read_dir(u.path().join("760\\remote")).into_iter().flatten().flatten() {
                    let p = g.path().join("screenshots");
                    if p.is_dir() {
                        shots.push(p);
                    }
                }
            }
            look(Places { pictures, shots, films, own, blends, notes, known }, |s| {
                let _ = send.send(s);
                wake();
            });
        });
    }
    /// Takes in what was found.
    pub fn media_come(&mut self) {
        while let Some(d) = &self.media.door {
            match d.try_recv() {
                Ok((l, known, done)) => {
                    self.media.known = known;
                    self.media_seen(l);
                    if done {
                        self.media.door = None;
                    }
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => self.media.door = None,
            }
            if self.media.door.is_none() && !self.media.new.is_empty() {
                self.media.at = -99.0;
                self.look_at_media();
            }
        }
    }
    fn media_seen(&mut self, l: Vec<(String, String, &'static str, Vec<One>)>) {
        // A folder you added gets its tile now, if there's anything to show in it.
        let mut show = None;
        for f in std::mem::take(&mut self.media.new) {
            match l.iter().find(|a| a.0 == f) {
                None => self.media.new.push(f),
                Some(a) if a.3.is_empty() => {
                    self.s.albums.retain(|x| *x != f);
                    self.s.dirty = true;
                    self.toasts.problem(format!("There are no pictures or videos in {}.", last(&f)));
                }
                Some(_) => {
                    let g = f.clone();
                    self.undo_with(format!("{} isn't shown here any more.", last(&f)), move |a| {
                        a.s.albums.retain(|x| *x != g);
                        a.s.dirty = true;
                        a.media.albums.retain(|x| x.id != g);
                        a.renew_home();
                        true
                    });
                    self.toasts.with("folder", format!("{} is an album now.", last(&f)), Act::None);
                    self.sound(Sound::Saved);
                    show = Some(format!("album:{f}"));
                }
            }
        }
        let new: Vec<Album> = l
            .into_iter()
            .filter(|a| !a.3.is_empty())
            .map(|(id, title, icon, list)| {
                let same = self.media.album(&id).filter(|a| *a.list == list).map(|a| a.list.clone());
                Album { id, title, icon, list: same.unwrap_or_else(|| Rc::new(list)) }
            })
            .collect();
        let same = self.media.ready
            && new.len() == self.media.albums.len()
            && new.iter().zip(&self.media.albums).all(|(a, b)| a.id == b.id && Rc::ptr_eq(&a.list, &b.list));
        let first = !std::mem::replace(&mut self.media.ready, true);
        if same {
            return;
        }
        self.media.albums = new;
        if self.showing() == MEDIA || self.s.pinned.iter().any(|p| p.starts_with("album:")) {
            self.renew_home();
        } else if matches!(self.selected().map(|i| &i.what), Some(What::Thing(t)) if t.sort.is_game()) {
            // Your clips of a game are among its cards.
            self.renew_info();
        }
        if first && self.showing() == MEDIA {
            self.select(0, true);
            self.enter_tiles();
        }
        if let Some(i) = show
            && self.home.tab == MEDIA
            && self.views.is_empty()
        {
            self.go_to(MEDIA, &i);
        }
        for i in 0..self.views.len() {
            if self.views[i].view.as_ref().is_some_and(|v| matches!(v.name(), "gallery" | "search")) {
                self.with(i, |v, a| v.changed(a));
            }
        }
    }

    /* ---------- The section Media ---------- */

    fn album_item(&self, id_: &str) -> Item {
        let a = self.media.album(id_);
        let first = a.and_then(|a| a.list.first());
        let (title, icon) = a.map_or_else(
            || match id_ {
                "screenshots" => ("Screenshots".to_string(), "camera"),
                "renders" => ("Renders".into(), "box"),
                "films" => ("Videos".into(), "clapperboard"),
                "notes" => ("In your notes".into(), "file-text"),
                "pictures" => ("Pictures".into(), "image"),
                p => (last(p).to_string(), "folder"),
            },
            |a| (a.title.clone(), a.icon),
        );
        Item {
            cover: first.map(|o| o.src()),
            named: true,
            label: "Album".into(),
            section: MEDIA.into(),
            ..self.plain_item(&format!("album:{id_}"), &title, What::Album(id_.into()), icon, "facets", Some(3))
        }
    }
    pub fn one_item(&self, o: &One) -> Item {
        Item {
            cover: Some(o.src()),
            label: if o.film { "Video" } else { "Picture" }.into(),
            section: MEDIA.into(),
            ..self.plain_item(
                &format!("media:{}", o.text()),
                &o.name(),
                What::Shot(Rc::new(o.clone())),
                if o.film { "play" } else { "image" },
                "lights",
                None,
            )
        }
    }
    /// The tile of an album or of one picture or film.
    pub fn media_item(&self, id_: &str) -> Option<Item> {
        if let Some(a) = id_.strip_prefix("album:") {
            return Some(self.album_item(a));
        }
        let p = PathBuf::from(id_.strip_prefix("media:")?);
        if let Some(o) = self.media.one(&p) {
            return Some(self.one_item(o));
        }
        let m = fs::metadata(&p).ok()?;
        let t = p.to_string_lossy().into_owned();
        let o = One { time: time_of(&m), film: is_film(&t), size: (0, 0), secs: 0.0, bytes: m.len(), path: p };
        Some(self.one_item(&o))
    }
    pub fn media_items(&self) -> Vec<Item> {
        let mut l: Vec<Item> = self.media.albums.iter().map(|a| self.album_item(&a.id)).collect();
        l.extend(self.media.latest(16).iter().map(|o| self.one_item(o)));
        if let Some(m) = self.music_item() {
            l.insert(0, m);
        }
        for i in &mut l {
            i.fixed = true;
        }
        l.push(Item {
            text: "Show another folder with pictures or videos here. The files stay where they are.".into(),
            ..self.plain_item("add:Media", "Add a folder", What::Empty, "plus", "aurora", Some(3))
        });
        l
    }
    pub fn media_info(&mut self, item: &Item, info: &mut Info, more: Button) {
        let button =
            |label: &str, icon: Option<&'static str>, act: Act| Button { key: id(("media", label)), label: label.into(), icon, act };
        match &item.what {
            What::Album(id_) => {
                let Some(al) = self.media.album(id_).cloned() else {
                    info.text = if self.media.ready { "There's nothing in it right now.".into() } else { "Looking…".into() };
                    return;
                };
                let (films, pictures) = (al.list.iter().filter(|o| o.film).count(), al.list.iter().filter(|o| !o.film).count());
                let first = &al.list[0];
                let mut meta = vec![];
                if pictures > 0 {
                    meta.push(amount(pictures, "picture"));
                }
                if films > 0 {
                    meta.push(amount(films, "video"));
                }
                info.meta = meta.join("   ·   ");
                info.text = format!("The latest is from {}.", day_said(first.when(), self.now));
                let (i, j) = (al.id.clone(), al.id.clone());
                info.buttons = vec![button("Open", None, act(move |a| a.open_gallery(&i, None)))];
                if pictures > 1 {
                    info.buttons.push(button("Slides", Some("gallery-horizontal-end"), act(move |a| a.album_slides(&j))));
                }
                info.buttons.push(more);
                let cards = al.list.iter().take(14).map(|o| self.one_card(o, &al.id)).collect();
                info.rows.push(Row { key: "latest", title: "Latest".into(), widgets: false, cards });
            }
            What::Shot(o) => {
                let mut meta = vec![item.label.clone(), o.facts()];
                if o.bytes > 0 {
                    meta.push(crate::settings::megabytes(o.bytes));
                }
                info.meta = meta.join("   ·   ");
                let (p, q) = (o.text(), o.text());
                if o.film {
                    info.buttons = vec![button("Play", Some("play"), act(move |a| a.open_media(&p, None)))];
                } else {
                    info.buttons = vec![
                        button("Show", None, act(move |a| a.open_media(&p, None))),
                        button("Colours", Some("palette"), act(move |a| a.open_colours(Some(&q)))),
                    ];
                }
                info.buttons.push(more);
            }
            _ => {}
        }
    }
    pub fn one_card(&self, o: &One, album: &str) -> Card {
        let (p, al) = (o.text(), album.to_string());
        let q = o.clone();
        Card {
            key: id(("one", album, &o.path)),
            wide: (o.shape().within(0.7, 1.9) * 170.0, 100.0),
            face: if o.film { Face::Film { src: o.src(), secs: o.secs } } else { Face::Picture { src: o.src() } },
            act: act(move |a| a.open_media(&p, Some(&al))),
            alt: act(move |a| {
                let at = a.options_place(false);
                a.media_options(&q, at);
            }),
            todo: None,
        }
    }
    /// What can be done with a picture or film.
    pub fn media_options(&mut self, o: &One, at: R) {
        let mut m = Options::new("", at);
        let p = o.text();
        let q = p.clone();
        let film = o.film;
        m.add(if film { "play" } else { "expand" }, if film { "Play" } else { "Show" }, move |a| a.open_media(&q, None));
        if !film {
            let q = p.clone();
            m.add("palette", "Colours of this picture", move |a| a.open_colours(Some(&q)));
            let q = p.clone();
            m.add("file-plus", "Put it in a note…", move |a| a.picture_to_note(&q));
            let q = p.clone();
            m.add("picture-in-picture", "Keep it above other programs", {
                let q = p.clone();
                move |a| a.keep_on_top(vec![q.clone()], 0)
            });
            m.add("sunrise", "Use it as the background of the overview", move |a| a.picture_to_welcome(&q));
            m.gap();
        }
        let id_ = format!("media:{p}");
        let pinned = self.s.pinned.contains(&id_);
        let q = p.clone();
        m.add(if pinned { "pin-off" } else { "pin" }, if pinned { "Unpin from Today" } else { "Pin to Today" }, move |a| {
            a.pin(&format!("media:{q}"))
        });
        let q = p.clone();
        m.add("folder-open", "Show in folder", move |a| a.os.reveal(Path::new(&q)));
        m.add("external-link", "Open in another app", move |a| a.open_outside(&p));
        self.open(m);
    }
    /// Copies a picture into a note you choose.
    pub fn picture_to_note(&mut self, p: &str) {
        let p = p.to_string();
        let list = self.facts.recent.clone();
        self.note_box("Which note does it go into?", list, None, move |a: &mut App, n: &str| {
            if a.put_pictures(n, &[p.clone()]) == 0 {
                return;
            }
            a.sound(Sound::Saved);
            let q = n.to_string();
            a.toasts.with("file-plus", format!("It's in {} now.", stem(n)), act(move |a| a.open_note(&q, None)));
        });
    }
    pub fn picture_to_welcome(&mut self, p: &str) {
        if let Some(c) = self.copy_in(p, "Welcome") {
            self.v.refresh();
            self.s.welcome = c;
            self.s.dirty = true;
            self.renew_home();
            self.sound(Sound::Choose);
            self.toasts.with("sunrise", "It's the background of the overview now.", Act::None);
        }
    }

    /* ---------- Opening ---------- */

    pub fn open_gallery(&mut self, album: &str, path: Option<&str>) {
        self.look_at_media();
        self.page(Gallery {
            album: album.into(),
            films: None,
            list: Rc::new(vec![]),
            seen: 0,
            lines: vec![],
            keys: HashMap::new(),
            laid: (0, 0, 0),
            all: 0.0,
            body: Body::default(),
            begun: false,
            want: path.map(PathBuf::from),
        });
    }
    /// Shows a picture or plays a film. album: what comes before and after it.
    pub fn open_media(&mut self, path: &str, album: Option<&str>) {
        if !Path::new(path).exists() {
            return self.toasts.problem(format!("{} isn't there any more.", last(path)));
        }
        let film = is_film(path);
        let list: Vec<String> = album
            .and_then(|a| self.media.album(a))
            .map(|a| a.list.iter().filter(|o| o.film == film).map(|o| o.text()).collect())
            .filter(|l: &Vec<String>| l.iter().any(|x| x == path))
            .unwrap_or_else(|| self.media.latest(16).iter().filter(|o| o.film == film).map(|o| o.text()).collect());
        if film {
            return if list.iter().any(|x| x == path) { self.open_films(list, path) } else { self.open_film(path) };
        }
        if list.iter().any(|x| x == path) {
            self.show_list(list, path);
        } else {
            self.show_list(vec![path.into()], path);
        }
    }
    /// Takes a folder off Media. Its files stay where they are.
    pub fn drop_album(&mut self, f: &str) {
        let Some(i) = self.s.albums.iter().position(|x| x == f) else { return };
        let was = self.s.albums.remove(i);
        self.s.dirty = true;
        self.media.albums.retain(|a| a.id != f);
        self.s.pinned.retain(|p| p != &format!("album:{f}"));
        self.renew_home();
        self.sound(Sound::Saved);
        self.undo_with(format!("{} is back.", last(f)), move |a| {
            a.s.albums.insert(i.min(a.s.albums.len()), was.clone());
            a.s.dirty = true;
            a.media.at = -99.0;
            a.look_at_media();
            true
        });
        self.toasts.with(
            "undo-2",
            format!("{} isn't shown here any more. Its files are still where they were.", last(f)),
            act(|a| a.undo()),
        );
    }
    pub fn album_slides(&mut self, album: &str) {
        let Some(al) = self.media.album(album) else { return };
        let l: Vec<(Src, String, String)> = al
            .list
            .iter()
            .filter(|o| !o.film && o.bytes > 20_000)
            .take(400)
            .map(|o| {
                (
                    o.src(),
                    if al.id == "screenshots" || o.name() == "Screenshot" { String::new() } else { o.name() },
                    capital(&day_said(o.when(), self.now)),
                )
            })
            .collect();
        self.open_slides(l);
    }
    pub fn add_album(&mut self) {
        let Some(f) = self.os.choose("Choose a folder with pictures or videos", true, &[], false, None).into_iter().next() else { return };
        self.add_this_album(&f);
    }
    pub fn add_this_album(&mut self, f: &str) {
        let f = f.trim_end_matches(['\\', '/']).to_string();
        if win::far(Path::new(&f)) {
            return self.toasts.problem("That folder is on the network. Only folders on this computer can be shown here.");
        }
        if self.s.albums.iter().any(|x| x.eq_ignore_ascii_case(&f)) {
            return self.toasts.with("folder", format!("{} is already here.", last(&f)), Act::None);
        }
        self.s.albums.push(f.clone());
        self.s.dirty = true;
        self.media.new.push(f);
        self.media.at = -99.0;
        self.look_at_media();
    }
}
pub const MEDIA: &str = "Media";

/* ---------- The gallery ---------- */

/// One line of pictures: where it is, how high, the headings above it, and which pictures are where on it.
struct Line {
    y: f32,
    high: f32,
    /// Where the headings begin, or the pictures if it has none.
    top: f32,
    heads: Vec<(f32, String, usize)>,
    cells: Vec<(usize, f32, f32)>,
}
/// Pictures and films in rows, each in its own shape, sorted by day and month.
pub struct Gallery {
    album: String,
    /// Only films, or only pictures.
    films: Option<bool>,
    list: Rc<Vec<One>>,
    /// What was focused last, to notice when that changed.
    seen: u64,
    lines: Vec<Line>,
    keys: HashMap<u64, usize>,
    /// For which width and which list it's laid out.
    laid: (u32, usize, usize),
    all: f32,
    body: Body,
    begun: bool,
    want: Option<PathBuf>,
}
/// Under which heading something goes.
fn heading(at: i64, now: i64) -> String {
    match days_between(at, now) {
        ..=0 => "Today".into(),
        1 => "Yesterday".into(),
        _ => {
            let ((y, m, _), (ny, nm, _)) = (civil(at), civil(now));
            if (y, m) == (ny, nm) {
                "Earlier this month".into()
            } else if y == ny {
                MONTHS[m as usize - 1].into()
            } else {
                format!("{} {y}", MONTHS[m as usize - 1])
            }
        }
    }
}
impl Gallery {
    fn fill(&mut self, a: &mut App) {
        let Some(al) = a.media.album(&self.album).or(a.media.albums.first()).cloned() else {
            self.list = Rc::new(vec![]);
            return;
        };
        self.album = al.id.clone();
        if al.list.iter().all(|o| o.film) || !al.list.iter().any(|o| o.film) {
            self.films = None;
        }
        self.list = match self.films {
            None => al.list.clone(),
            Some(f) => Rc::new(al.list.iter().filter(|o| o.film == f).cloned().collect()),
        };
        self.keys = self.list.iter().enumerate().map(|(i, o)| (o.key(), i)).collect();
        self.laid.0 = 0;
    }
    /// Lines that fill the whole width: as many pictures as fit at about this height, then a little larger or smaller so that they end at
    /// the edge. Days and months with only a few pictures share a line.
    fn lay(&mut self, a: &App, room: f32, u: f32) {
        let sign = (room.to_bits(), Rc::as_ptr(&self.list) as usize, self.list.len());
        if self.laid == sign {
            return;
        }
        self.laid = sign;
        self.lines.clear();
        let (gap, high) = (12.0 * u, a.m(110.0, 208.0));
        let size = a.m(18.0, 28.0);
        let head = size * 1.33 + 14.0 * u;
        let shape = |o: &One| o.shape().within(0.56, 2.4);
        let mut y = 6.0 * u;
        let mut i = 0;
        let l = &self.list;
        let mut free: Option<f32> = None; // where the next heading could begin on this line
        while i < l.len() {
            let name = heading(l[i].when(), a.now);
            let end = l[i..].iter().position(|o| heading(o.when(), a.now) != name).map_or(l.len(), |n| i + n);
            let n = end - i;
            let all = l[i..end].iter().map(shape).sum::<f32>() * high + gap * (n - 1) as f32;
            let least = a.g.wide(&name, font(size).weight(600)) + size * (0.8 + 0.42 * n.to_string().len() as f32);
            let next = |x: f32| x + 46.0 * u;
            let put = |line: &mut Line, x0: f32, from: usize, to: usize, high: f32| {
                let mut x = x0;
                for k in from..to {
                    let w = shape(&l[k]) * high;
                    line.cells.push((k, x, w));
                    x += w + gap;
                }
            };
            if let Some(x) = free.map(next)
                && x + all.max(least) <= room
            {
                let line = self.lines.last_mut().unwrap();
                line.heads.push((x, name, n));
                put(line, x, i, end, high);
                free = Some(x + all.max(least));
                i = end;
                continue;
            }
            if !self.lines.is_empty() {
                y += 22.0 * u;
            }
            let mut heads = vec![(0.0, name, n)];
            if all <= room {
                let mut line = Line { y: y + head, high, top: y, heads, cells: vec![] };
                put(&mut line, 0.0, i, end, high);
                self.lines.push(line);
                y += head + high + gap;
                free = Some(all.max(least));
                i = end;
                continue;
            }
            free = None;
            while i < end {
                let (mut to, mut sum) = (i, 0.0);
                while to < end {
                    sum += shape(&l[to]);
                    to += 1;
                    if sum * high + gap * (to - i - 1) as f32 >= room {
                        break;
                    }
                }
                let fit = (room - gap * (to - i - 1) as f32) / sum;
                let h = if to == end { fit.min(high) } else { fit };
                let top = y;
                if !heads.is_empty() {
                    y += head;
                }
                let mut line = Line { y, high: h, top, heads: std::mem::take(&mut heads), cells: vec![] };
                put(&mut line, 0.0, i, to, h);
                self.lines.push(line);
                y += h + gap;
                i = to;
            }
        }
        self.all = y + 96.0 * u;
    }
    fn top_of(&self, i: usize) -> Option<(f32, f32)> {
        let l = self.lines.iter().find(|l| l.cells.first().is_some_and(|c| c.0 <= i) && l.cells.last().is_some_and(|c| c.0 >= i))?;
        Some((l.top, l.y + l.high))
    }
    fn on(&self, a: &App) -> Option<&One> {
        self.keys.get(&a.ui.focus).and_then(|i| self.list.get(*i))
    }
}
impl View for Gallery {
    fn name(&self) -> &'static str {
        "gallery"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn changed(&mut self, a: &mut App) {
        let on = self.on(a).map(|o| o.key());
        self.fill(a);
        if let Some(k) = on
            && !self.keys.contains_key(&k)
        {
            a.ui.want = self.list.first().map(|o| o.key());
        }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        match self.on(a) {
            Some(o) => l.extend([(Cap::Open, if o.film { "Play" } else { "Show" }), (Cap::Options, "Options")]),
            None => l.push((Cap::Open, "Open")),
        }
        l.extend([(Cap::Back, "Back"), (Cap::Left, ""), (Cap::Right, "Switch section")]);
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun && (a.media.ready || self.list.is_empty()) {
            self.fill(a);
            if a.media.ready {
                self.begun = true;
                a.ui.want = self
                    .want
                    .take()
                    .map(|p| id(("media", &p)))
                    .filter(|k| self.keys.contains_key(k))
                    .or(self.list.first().map(|o| o.key()));
            }
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let room = w - edge * 2.0;
        let title = a.media.album(&self.album).map_or("Media".into(), |a| a.title.clone());
        let slides = self.album.clone();
        let some = self.list.iter().filter(|o| !o.film).count() > 1;
        let mut y = a.page_head(
            &title,
            &if self.list.is_empty() { String::new() } else { self.list.len().to_string() },
            if some { vec![(Some("gallery-horizontal-end"), "Slides".into(), act(move |a| a.album_slides(&slides)))] } else { vec![] },
        );
        a.ui.row = 3;
        let mut chips: Vec<Choice> = a
            .media
            .albums
            .iter()
            .map(|x| {
                let i = x.id.clone();
                (
                    Some(x.icon),
                    x.title.clone(),
                    x.id == self.album,
                    act(move |a| {
                        a.with_view::<Gallery, _>(|g, a| g.turn_to(a, &i));
                    }),
                )
            })
            .collect();
        if let Some(al) = a.media.album(&self.album)
            && al.list.iter().any(|o| o.film)
            && al.list.iter().any(|o| !o.film)
        {
            chips.push((Some("play"), "Only videos".into(), self.films == Some(true), Act::Tell(2)));
        }
        if !chips.is_empty() {
            y += a.choices("album", edge, y, room, &chips) + 24.0 * u;
        }
        a.ui.row += 1;
        let row0 = a.ui.row;
        if self.list.is_empty() {
            let t = if a.media.ready {
                "Nothing here yet. Pictures and videos in your folders Pictures, Screenshots and Videos show up by themselves."
            } else {
                a.ui.moving = true;
                "Looking for your pictures…"
            };
            a.g.text(t, edge, y + 12.0 * u, font(a.m(15.0, 21.0)).height(1.4).lines(3), (760.0 * u).min(room), QUIET);
        }
        self.lay(a, room, u);
        a.ui.fallback = id("page back");
        let view = h - y;
        let k = a.ui.want.unwrap_or(a.ui.focus);
        if a.top_view_is_drawn() && k != self.seen {
            self.seen = k;
            if let Some((from, to)) = self.keys.get(&k).copied().and_then(|i| self.top_of(i)) {
                let s = &mut self.body.scroll;
                if to < s.to - view || from > s.to + view * 2.0 {
                    s.max = f32::MAX;
                    s.show(from, to, view, 34.0 * u, 118.0 * u);
                    s.to = s.to.within(0.0, (self.all - view).max(0.0));
                    s.at = s.to;
                }
            }
        }
        // Somewhere else at once, such as from the first to the last.
        self.body.follow(a, view);
        let at = self.body.scroll.step(&mut a.ui, self.all - view);
        let to = self.body.scroll.to;
        let fast = (to - at).abs() > view * 1.6;
        self.body.begin(a, y);
        {
            let wanted: Vec<Src> = if fast {
                vec![]
            } else {
                self.lines
                    .iter()
                    .filter(|l| l.y + l.high > at - 30.0 * u && l.y < at + view)
                    .flat_map(|l| &l.cells)
                    .map(|c| self.list[c.0].src())
                    .collect()
            };
            if a.pics.waiting > 0 {
                a.pics.only_wait_for(Size::Small, &wanted.iter().collect());
            }
            for s in wanted.iter().rev() {
                a.pics.get(s, Size::Small);
            }
        }
        let size = a.m(18.0, 28.0);
        let mut first = true;
        for n in 0..self.lines.len() {
            let l = &self.lines[n];
            let (top, ly, high) = (l.top, l.y, l.high);
            let near = |s: f32| ly + high > s - view && top < s + view * 2.0;
            if !near(at) && !near(to) {
                continue;
            }
            if top - at < view && ly - at > -20.0 * u {
                for (x, t, count) in &l.heads {
                    let q = a.g.words(t, font(size).weight(600), room);
                    a.g.say(&q, edge + x, y + top - at, white(1.0));
                    a.g.text(
                        &count.to_string(),
                        edge + x + q.w + 12.0 * u,
                        y + top - at + size * 0.3,
                        font(size * 0.62),
                        120.0 * u,
                        white(0.6),
                    );
                }
            }
            a.ui.row = row0 + n as u32;
            for c in 0..self.lines[n].cells.len() {
                let (i, x, cw) = self.lines[n].cells[c];
                let o = self.list[i].clone();
                let b = r(edge + x, y + ly - at, cw, high);
                let key = o.key();
                self.body.at(key, top, ly + high);
                let (p, al, q) = (o.text(), self.album.clone(), o.clone());
                {
                    let s = a.ui.put(&a.g, key, b, act(move |a| a.open_media(&p, Some(&al))));
                    s.alt = act(move |a| {
                        let at = a.options_place(false);
                        a.media_options(&q, at);
                    });
                    s.first = c == 0 && b.y >= y && std::mem::take(&mut first);
                }
                if b.y > h || b.bottom() < y - 30.0 * u {
                    continue;
                }
                let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
                let rad = 10.0 * u;
                let c = b.zoomed(1.0 + 0.018 * hot);
                let src = o.src();
                if fast && !a.pics.has(&src, Size::Small) {
                    a.g.block(c, rad, rgba(24, 34, 47, 1.0));
                } else {
                    if hot > 0.02
                        && let Some(p) = a.pics.now(&src, Size::Small)
                    {
                        a.g.halo(&p, c.grow(5.0 * u), 0.5 * hot);
                    }
                    a.art(&src, Size::Small, c, rad, (0.5, 0.4));
                }
                if o.film {
                    film_mark(a, c, o.secs);
                }
                if hot > 0.0 {
                    a.g.block(c, rad, white(0.05 * hot));
                }
                a.ring(key, c, rad);
            }
        }
        let l = self.hints(a);
        self.body.end(a, &l);
        if a.top_view_is_drawn()
            && let Some(o) = self.on(a)
            && w > 1000.0 * a.dpi
        {
            let s = a.m(12.0, 15.0);
            let t = a.g.words(&format!("{}   ·   {}", o.name(), o.facts()), font(s), w * 0.42);
            a.g.say(&t, edge, h - 26.0 * u - s * 1.42, QUIET);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == 2 {
            self.films = if self.films.is_some() { None } else { Some(true) };
            self.fill(a);
            self.body.scroll = Scroll::default();
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 150.0 * a.u);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if let Some(i) = match p.key {
            Key::Home => Some(0),
            Key::End => self.list.len().checked_sub(1),
            _ => None,
        } && let Some(o) = self.list.get(i)
        {
            a.ui.keys = true;
            let k = o.key();
            if a.ui.focus == k {
                a.sound(Sound::End);
            } else {
                a.ui.want = Some(k);
                a.sound(Sound::Move);
            }
            return true;
        }
        page_key(a, &mut self.body, p)
    }
}
impl Gallery {
    fn turn_to(&mut self, a: &mut App, album: &str) {
        if self.album == album {
            return;
        }
        self.album = album.into();
        self.films = None;
        self.fill(a);
        self.body.scroll = Scroll::default();
    }
}
/// What tells a film from a picture: a triangle, and how long it is.
pub fn film_mark(a: &App, b: R, secs: f32) {
    let s = a.m(11.0, 14.5);
    let t = a.g.words(&length(secs), font(s).weight(600).digits(), 200.0 * a.u);
    let u = a.u.max(0.8 * a.dpi);
    let (pw, ph) = (if secs > 0.0 { t.w + s * 1.0 + 24.0 * u } else { s + 18.0 * u }, s * 1.9);
    let c = r(b.x + 8.0 * u, b.bottom() - 8.0 * u - ph, pw, ph);
    a.g.block(c, ph / 2.0, night(0.7));
    let i = s * 0.95;
    a.g.icon("play", c.x + 9.0 * u, c.cy() - i / 2.0, i, 2.6, white(1.0));
    if secs > 0.0 {
        a.g.say(&t, c.x + 14.0 * u + i, c.cy() - t.h / 2.0, white(1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn says_lengths_and_days() {
        assert_eq!(length(187.4), "3:07");
        assert_eq!(length(3765.0), "1:02:45");
        let n = days_from(2026, 12, 24) * DAY + 3600;
        assert_eq!(day_said(n - 7200, n), "yesterday");
        assert_eq!(day_said(n - 3 * DAY, n), "21 December");
        assert_eq!(day_said(days_from(2025, 2, 3) * DAY, n), "3 February 2025");
        assert_eq!(heading(n - 3 * DAY, n), "Earlier this month");
        assert_eq!(heading(days_from(2026, 11, 3) * DAY, n), "November");
        assert_eq!(heading(days_from(2025, 11, 3) * DAY, n), "November 2025");
    }
    #[test]
    fn knows_films() {
        assert!(is_film("C:\\a\\B.MP4") && !is_film("a.png") && !is_film("mp4"));
        let o = One { path: "C:\\x\\Screenshot 2026-12-01 120000.png".into(), time: 0, film: false, size: (0, 0), secs: 0.0, bytes: 1 };
        assert_eq!(o.name(), "Screenshot");
        assert_eq!(One { path: "C:\\x\\20261201193355_1.jpg".into(), ..o.clone() }.name(), "Screenshot");
        assert_eq!(One { path: "C:\\x\\my_dog.jpg".into(), ..o }.name(), "my dog");
    }
}
