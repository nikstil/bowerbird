//! The player: whatever plays, with the same buttons for all of it. A page of its own, a small one in the corner while you do something
//! else, and your own songs.
use crate::{
    app::*, base::*, gfx::*, home::*, media::length, pages::*, pics::*, playing::*, sounds::Sound, store::Own, things::*, ui::*, vault::*,
    video::Player, win,
};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
    time::Instant,
};
use windows::Win32::{
    Media::MediaFoundation::*,
    UI::Shell::{FOLDERID_Desktop, FOLDERID_Downloads, FOLDERID_Music},
};

pub const MUSIC: &str = "Music";
/// Websites that play music and films. They open here in the app and go on playing when you leave them.
pub const SERVICES: [(&str, &str, &str); 4] = [
    ("YouTube", "https://www.youtube.com/", "tv-minimal-play"),
    ("YouTube Music", "https://music.youtube.com/", "disc-3"),
    ("Spotify", "https://open.spotify.com/", "audio-lines"),
    ("SoundCloud", "https://soundcloud.com/", "cloud"),
];
pub fn players(now: i64, data: &Path) -> Vec<Rc<Thing>> {
    SERVICES
        .iter()
        .map(|(title, url, _)| {
            Rc::new(own_thing(
                &Own { target: url.to_string(), title: title.to_string(), kind: "site".into(), ..Default::default() },
                now,
                data,
            ))
        })
        .collect()
}
/// The name of a website that plays, by its address.
pub fn service(url: &str) -> Option<&'static str> {
    let h = crate::web::host(url).trim_start_matches("www.").trim_start_matches("m.").to_string();
    SERVICES.iter().find(|s| crate::web::host(s.1).trim_start_matches("www.") == h).map(|s| s.0)
}
pub fn is_song(p: &str) -> bool {
    ["mp3", "m4a", "flac", "wav", "ogg", "opus", "wma", "aac", "aiff"].contains(&ext(p).to_lowercase().as_str())
}

/* ---------- Your own songs ---------- */

#[derive(Clone, PartialEq, Debug)]
pub struct Song {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub secs: f32,
}
#[derive(Default)]
pub struct Songs {
    pub list: Rc<Vec<Song>>,
    door: Option<mpsc::Receiver<Vec<Song>>>,
    at: Option<f64>,
}
/// The song that plays, and the ones around it.
pub struct Tune {
    pub heard: Heard,
    list: Rc<Vec<Song>>,
    at: usize,
    come: Option<mpsc::Receiver<(windows::core::Result<Player>, Option<Shot>)>>,
    p: Option<Player>,
    /// How many before it, one after the other, couldn't be played.
    failed: u32,
}

fn song(p: &Path) -> Song {
    let (title, artist, album, secs) = win::song_facts(p);
    let path = p.to_string_lossy().into_owned();
    let title = if title.is_empty() { stem(last(&path.replace('\\', "/"))).to_string() } else { title };
    Song { path, title, artist, album, secs }
}
/// Every song in your folders, the newest first. A short sound among your downloads isn't a song.
fn find_songs(folders: Vec<(PathBuf, u32, bool)>, added: Vec<String>) -> Vec<Song> {
    let mut all: Vec<(i64, PathBuf, bool)> =
        added.into_iter().map(|p| (i64::MAX, p.into(), true)).filter(|x: &(i64, PathBuf, bool)| x.1.is_file()).collect();
    let mut had: std::collections::HashSet<PathBuf> = all.iter().map(|x| x.1.clone()).collect();
    for (folder, deep, sure) in folders {
        if folder.as_os_str().is_empty() || win::far(&folder) {
            continue;
        }
        let mut todo = vec![(folder, 0)];
        while let Some((f, d)) = todo.pop() {
            for e in std::fs::read_dir(f).into_iter().flatten().flatten() {
                let p = e.path();
                let Ok(m) = e.metadata() else { continue };
                if m.is_dir() {
                    if d < deep {
                        todo.push((p, d + 1));
                    }
                } else if is_song(&p.to_string_lossy()) && m.len() > 20_000 && had.insert(p.clone()) {
                    let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
                    all.push((at, p, sure));
                }
            }
        }
    }
    all.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    all.truncate(2000);
    // What's in a file is read once, as long as the file stays as it is.
    type Read = std::collections::HashMap<PathBuf, (Option<std::time::SystemTime>, Song)>;
    static READ: std::sync::LazyLock<std::sync::Mutex<Read>> = std::sync::LazyLock::new(Default::default);
    let facts = |p: &Path| {
        let time = std::fs::metadata(p).and_then(|m| m.modified()).ok();
        if let Some((t, s)) = READ.lock().unwrap().get(p)
            && *t == time
        {
            return s.clone();
        }
        let s = song(p);
        READ.lock().unwrap().insert(p.into(), (time, s.clone()));
        s
    };
    all.into_iter().map(|(_, p, sure)| (facts(&p), sure)).filter(|(s, sure)| *sure || s.secs >= 45.0).map(|x| x.0).collect()
}

impl App {
    /// Looks for your songs, in the background, while something shows them.
    pub fn look_for_songs(&mut self) {
        if let Some(d) = &self.mine.door {
            match d.try_recv() {
                Ok(l) => {
                    self.mine.door = None;
                    if *self.mine.list != l {
                        self.mine.list = Rc::new(l);
                        if self.showing() == MUSIC {
                            self.renew_home();
                        }
                    }
                    self.ui.moving = true;
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(_) => self.mine.door = None,
            }
            return;
        }
        if self.mine.at.is_some_and(|x| self.t - x < 120.0) {
            return;
        }
        self.mine.at = Some(self.t);
        let (say, door) = mpsc::channel();
        let (real, test, added, wake) = (self.os.real, self.data.join("media"), self.s.added_songs.clone(), self.wake.clone());
        self.mine.door = Some(door);
        std::thread::spawn(move || {
            let at = |id: &windows::core::GUID, name: &str| if real { win::known_folder(id).unwrap_or_default() } else { test.join(name) };
            let l = find_songs(
                vec![
                    (at(&FOLDERID_Music, "Music"), 5, true),
                    (at(&FOLDERID_Downloads, "Downloads"), 0, false),
                    (at(&FOLDERID_Desktop, "Desktop"), 0, false),
                ],
                added,
            );
            let _ = say.send(l);
            wake();
        });
    }
    /// Plays one of these songs, and then the ones after it.
    pub fn play_songs(&mut self, list: Rc<Vec<Song>>, at: usize) {
        let Some(s) = list.get(at).cloned() else { return };
        self.end_tune();
        let (say, come) = mpsc::channel();
        let (wake, silent, path) = (self.wake.clone(), self.testing || !self.os.real, s.path.clone());
        std::thread::spawn(move || {
            let made = unsafe { Player::open(None, &path, silent, Default::default(), wake.clone()) };
            let _ = say.send((made, song_cover(Path::new(&path))));
            wake();
        });
        let heard = Heard {
            whose: Whose::File,
            app: "Your music".into(),
            id: s.path,
            title: s.title,
            artist: s.artist,
            album: s.album,
            art: None,
            on: true,
            back: true,
            next: at + 1 < list.len(),
            secs: s.secs,
            at: 0.0,
            since: Instant::now(),
            rate: 1.0,
            seek: true,
            level: Some(if self.s.film_mute { 0.0 } else { self.s.film_level as f32 / 100.0 }),
            film: 0.0,
        };
        self.tune = Some(Tune { heard, list, at, come: Some(come), p: None, failed: 0 });
        self.web.news = true;
    }
    pub fn end_tune(&mut self) {
        let Some(t) = self.tune.take() else { return };
        self.web.news = true;
        match (t.p, t.come) {
            (Some(p), _) => p.close(),
            (None, Some(c)) => {
                std::thread::spawn(move || {
                    if let Ok((Ok(p), _)) = c.recv() {
                        p.close();
                    }
                });
            }
            _ => {}
        }
    }
    fn tune_level(&self) {
        if let Some(p) = self.tune.as_ref().and_then(|t| t.p.as_ref()) {
            unsafe {
                let _ = p.e.SetVolume((self.s.film_level.min(100) as f64 / 100.0).powf(1.6));
                let _ = p.e.SetMuted(self.s.film_mute);
            }
        }
    }
    /// Looks after your song. Also while nothing is drawn, so the next one starts when it should.
    pub fn tend_tune(&mut self) {
        if self.mine.looking() {
            self.look_for_songs();
        }
        let Some(t) = &mut self.tune else { return };
        let (mut bad, mut done) = (false, false);
        if let Some(c) = &t.come {
            match c.try_recv() {
                Ok((Ok(p), art)) => {
                    t.come = None;
                    t.heard.art = art;
                    t.heard.since = Instant::now();
                    if t.heard.on {
                        unsafe {
                            let _ = p.e.Play();
                        }
                    }
                    if t.heard.at > 0.0 {
                        unsafe {
                            let _ = p.e.SetCurrentTime(t.heard.at as f64);
                        }
                    }
                    t.p = Some(p);
                    self.web.news = true;
                    self.tune_level();
                }
                Err(mpsc::TryRecvError::Empty) => return,
                _ => {
                    t.come = None;
                    bad = true;
                }
            }
        }
        let t = self.tune.as_mut().unwrap();
        if let Some(p) = &t.p {
            for (e, _) in std::mem::take(&mut *p.line.lock().unwrap()) {
                match MF_MEDIA_ENGINE_EVENT(e as i32) {
                    MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
                        t.heard.secs = p.length() as f32;
                        self.web.news = true;
                    }
                    MF_MEDIA_ENGINE_EVENT_PLAYING | MF_MEDIA_ENGINE_EVENT_SEEKED => {
                        t.heard.at = p.now() as f32;
                        t.heard.since = Instant::now();
                        self.web.news = true;
                    }
                    MF_MEDIA_ENGINE_EVENT_ENDED => done = true,
                    MF_MEDIA_ENGINE_EVENT_ERROR => bad = true,
                    _ => {}
                }
            }
        }
        let (list, at, title) = (t.list.clone(), t.at, t.heard.title.clone());
        if !bad && !done {
            return;
        }
        // After three in a row it stops trying, instead of going through all of them.
        let failed = if bad { t.failed + 1 } else { 0 };
        if bad {
            let more = if failed == 3 && at + 1 < list.len() { " That's three in a row, so I've stopped." } else { "" };
            self.toasts.problem(format!("Windows can't play {title}.{more}"));
        }
        if at + 1 < list.len() && failed < 3 {
            self.play_songs(list, at + 1);
            if let Some(t) = &mut self.tune {
                t.failed = failed;
            }
        } else if bad {
            self.end_tune();
        } else {
            let t = self.tune.as_mut().unwrap();
            t.heard.on = false;
            t.heard.at = 0.0;
            if let Some(p) = &t.p {
                unsafe {
                    let _ = p.e.Pause();
                    let _ = p.e.SetCurrentTime(0.0);
                }
            }
            self.web.news = true;
        }
    }
    pub fn tune_asked(&mut self, ask: Ask) {
        let Some(t) = &self.tune else { return };
        let (list, at, on, place) = (t.list.clone(), t.at, t.heard.on, t.heard.place());
        let to = |s: f64| {
            if let Some(p) = &t.p {
                unsafe {
                    let _ = p.e.SetCurrentTime(s);
                }
            }
        };
        match ask {
            Ask::Toggle | Ask::Pause => {
                if let Some(p) = &t.p {
                    unsafe {
                        let _ = if on { p.e.Play() } else { p.e.Pause() };
                    }
                }
            }
            Ask::Seek(s) => to(s as f64),
            Ask::Next => self.play_songs(list, at + 1),
            Ask::Back if at == 0 || place > 4.0 => {
                to(0.0);
                let h = &mut self.tune.as_mut().unwrap().heard;
                h.at = 0.0;
                h.since = Instant::now();
            }
            Ask::Back => self.play_songs(list, at - 1),
            Ask::Level(v) => {
                self.s.film_level = (v.within(0.0, 1.0) * 100.0).round() as u32;
                self.s.film_mute = false;
                self.s.dirty = true;
                self.tune_level();
            }
            _ => {}
        }
    }
    /// Sound files from anywhere: they play right away, and stay in the list.
    pub fn play_files(&mut self, files: &[String]) {
        let new: Vec<String> = files.iter().filter(|p| is_song(p) && Path::new(p).is_file()).map(|p| p.replace('/', "\\")).collect();
        if new.is_empty() {
            return self.toasts.problem("That isn't a sound file.");
        }
        let read = |new: &[String]| new.iter().map(|p| song(Path::new(p))).collect::<Vec<Song>>();
        if new.len() > 3 && !self.testing {
            // (Each file has to be opened for its name and its artist.)
            return self.in_background(move || {
                let list = read(&new);
                Box::new(move |a: &mut App| a.play_read(list, new))
            });
        }
        self.play_read(read(&new), new);
    }
    fn play_read(&mut self, mut list: Vec<Song>, new: Vec<String>) {
        let n = list.len();
        list.extend(self.mine.list.iter().filter(|s| !new.contains(&s.path)).cloned());
        self.s.added_songs.retain(|p| !new.contains(p));
        self.s.added_songs.splice(0..0, new);
        self.s.added_songs.truncate(300);
        self.s.dirty = true;
        let list = Rc::new(list);
        self.mine.list = list.clone();
        self.sound(Sound::Choose);
        self.play_songs(list, 0);
        self.open_playing();
        if n > 1 {
            self.toasts.plain(format!("{} added to your music.", capital(&amount(n, "song"))));
        }
        if self.showing() == MUSIC {
            self.renew_home();
        }
    }
    pub fn choose_songs(&mut self) {
        let l = self.os.choose(
            "Play a sound file",
            false,
            &[("Sound files", "*.mp3;*.m4a;*.flac;*.wav;*.ogg;*.opus;*.wma;*.aac;*.aiff")],
            true,
            None,
        );
        if !l.is_empty() {
            self.play_files(&l);
        }
    }

    /* ---------- What to do with it ---------- */

    /// The page of the player. The same key closes it again.
    pub fn open_playing(&mut self) {
        if self.top_view().is_some_and(|v| v.name() == "player") {
            return self.back();
        }
        self.page(PlayerPage::default());
    }
    pub fn open_songs(&mut self) {
        self.page(PlayerPage { songs: true, ..Default::default() });
    }
    /// Ends what plays here. What another program plays only leaves the corner.
    pub fn stop_playing(&mut self) {
        let Some(h) = &self.playing.now else { return };
        let w = h.whose;
        self.sound(Sound::Close);
        match w {
            Whose::Page(n) => self.web.stop(n),
            Whose::File => self.end_tune(),
            Whose::Other => self.playing.hid = Some(w),
        }
        self.merge_playing();
    }
    /// Goes on with something else that was paused.
    fn switch_to(&mut self, w: Whose) {
        self.playing.lead = Some(w);
        let on = self.playing.rest.iter().any(|h| h.whose == w && h.on);
        self.merge_playing();
        if on {
            self.sound(Sound::Choose);
        } else {
            self.player(Ask::Toggle);
        }
    }
    /// The film of a page was pressed, where only the film is shown.
    pub fn tapped(&mut self, _n: u32) {
        if self.top_view().is_some_and(|v| v.name() == "player") {
            self.player(Ask::Toggle);
        } else if self.small_shown() {
            self.open_playing();
        }
    }
    pub fn small_shown(&self) -> bool {
        self.playing.small
    }

    /* ---------- What you see of it ---------- */

    /// The tiles in the section Music.
    pub fn music_items(&self) -> Vec<Item> {
        let mut l: Vec<Item> = self.music_item().into_iter().collect();
        l.extend(SERVICES.iter().filter_map(|s| {
            self.things.find(&format!("own:{}", s.1)).map(|t| Item {
                section: MUSIC.into(),
                label: "Plays here".into(),
                icon: s.2,
                ..self.thing_item(t)
            })
        }));
        let n = self.mine.list.len();
        l.push(Item {
            section: MUSIC.into(),
            fixed: true,
            text: if n == 0 {
                "Songs in your Music folder show up here. You can also drop sound files on the app.".into()
            } else {
                format!("{} on this computer.", capital(&amount(n, "song")))
            },
            ..self.plain_item("songs", "Your music", What::Songs, "list-music", "ribbons", Some(6))
        });
        l
    }
    pub fn songs_info(&mut self, info: &mut Info) {
        let button =
            |label: &str, icon: &'static str, act: Act| Button { key: id(("songs", icon)), label: label.into(), icon: Some(icon), act };
        if !self.mine.list.is_empty() {
            info.buttons.push(button(
                "Play all",
                "play",
                act(|a| {
                    let l = a.mine.list.clone();
                    a.sound(Sound::Choose);
                    a.play_songs(l, 0);
                }),
            ));
            info.buttons.push(button("See them", "list-music", act(|a| a.open_songs())));
        }
        info.buttons.push(button("Choose a file", "folder-open", act(|a| a.choose_songs())));
    }
    /// Its film, playing right here, or else its cover. The website draws the film itself, on top of everything, so while something else is
    /// in front a picture takes its place.
    fn draw_playing(&mut self, h: &Heard, b: R, rad: f32, over: bool) {
        if h.film > 0.0
            && let Whose::Page(n) = h.whose
        {
            let (_, still) = self.web.solo_of(n);
            if !self.ui.off {
                self.web.small = Some((n, over, b));
            }
            self.g.block(b, 0.0, rgba(0, 0, 0, 1.0));
            if let Some(p) = still.and_then(|s| self.pics.get(&s, Size::Whole)) {
                return self.g.part(&p, b, 0.0, 1.0, b);
            }
            self.art(&h.src(), Size::Card, b, 0.0, (0.5, 0.5));
            return;
        }
        self.art(&h.src(), Size::Card, b, rad, (0.5, 0.5));
    }
    /// A round button.
    fn knob(&mut self, key: u64, c: (f32, f32), rad: f32, icon: &str, main: bool, can: bool, f: Act) -> &mut Spot {
        let b = r(c.0 - rad, c.1 - rad, rad * 2.0, rad * 2.0);
        let on = can && (self.ui.hot(key) || self.ui.lit(key) && self.ui.keys);
        let e = self.ui.ease(key ^ 3, on as u8 as f32, 0.14);
        let z = if self.ui.pressed(key) { 0.94 } else { 1.0 + 0.05 * e };
        let full = if main { 1.0 } else { e };
        if can || main {
            self.g.dot(c.0, c.1, rad * z, mix(white(0.15), white(1.0), full));
        }
        let s = rad * if main { 0.86 } else { 0.92 } * z;
        let ink = if can { mix(white(1.0), INK, full) } else { white(0.3) };
        self.g.icon(icon, c.0 - s / 2.0 + if icon == "play" { rad * 0.05 } else { 0.0 }, c.1 - s / 2.0, s, 2.2, ink);
        self.ring(key, b, rad);
        self.ui.put(&self.g, key, b, if can { f } else { act(|a| a.sound(Sound::End)) })
    }
    /// In the corner while you do something else. On the page or menu that's in front, but under whatever pops up over that.
    pub fn draw_small(&mut self, layer: usize) {
        const FULL: [&str; 9] = ["web", "film", "viewer", "map", "showcase", "player", "crop", "form", "focus"];
        let now = self.playing.now.clone();
        let page = layer.checked_sub(1).and_then(|i| self.views[i].view.as_ref()).map(|v| v.name());
        let fresh = now.as_ref().is_some_and(|h| h.on) || self.t - self.playing.heard_at < 300.0 && self.playing.heard_at > 0.0;
        let want = self.s.small_player
            && fresh
            && now.as_ref().is_some_and(|h| self.playing.hid != Some(h.whose))
            && page.is_none_or(|p| !FULL.contains(&p))
            && self.intro.is_none()
            && !self.making_room()
            && self.g.w > 700.0 * self.dpi
            && self.g.h > 420.0 * self.dpi;
        if let Some(h) = now {
            if want {
                self.playing.was = Some(h);
            }
        }
        let k = self.ui.ease(id("small player"), want as u8 as f32, 0.28);
        self.playing.small = want;
        if k < 0.004 {
            self.playing.was = None;
            return;
        }
        if want && !self.playing.was.as_ref().unwrap().on {
            let t = self.playing.heard_at + 300.1;
            self.ui.wake_at(t);
        }
        let Some(h) = self.playing.was.clone() else { return };
        let u = self.u;
        let film = h.film > 0.0;
        let strip = self.m(50.0, 66.0);
        let wide = if film { self.m(228.0, 336.0) } else { self.m(240.0, 340.0) };
        let vh = if film { (wide / h.film).min(self.g.h * 0.34) } else { 0.0 };
        let b = r(
            (self.g.w - self.edge() - wide).round(),
            (self.g.h - self.m(46.0, 72.0) - strip - vh).round(),
            wide.round(),
            (strip + vh).round(),
        );
        let rad = if film { 6.0 * u } else { 14.0 * u };
        let (old, off) = (self.ui.layer, self.ui.off);
        self.ui.layer = layer as u32;
        self.ui.off = off || !want;
        let over = (layer as u32) < self.ui.top;
        self.g.save();
        self.g.fade(k);
        self.g.shift(0.0, 26.0 * u * (1.0 - glide(k)));
        self.g.shadow(b.moved(0.0, 10.0 * u), 30.0 * u, 0.5);
        self.g.glass(b, rad, PANEL, 0.18);
        let key = id("small player card");
        self.ui.put(&self.g, key, b, act(|a| a.open_playing())).mouse_only = true;
        if film {
            let v = r(b.x, b.y, b.w, vh.round());
            if k > 0.995 {
                self.draw_playing(&h, v, 0.0, over);
            } else {
                self.art(&h.src(), Size::Card, v, 0.0, (0.5, 0.5));
            }
        }
        let s = r(b.x, b.bottom() - strip, b.w, strip);
        self.playing.place = b;
        let pad = self.m(8.0, 11.0);
        let mut x = s.x + pad;
        if !film {
            let c = r(x, s.y + pad, strip - pad * 2.0, strip - pad * 2.0);
            self.art(&h.src(), Size::Tile, c, 7.0 * u, (0.5, 0.5));
            x = c.right() + pad;
        } else {
            x += 3.0 * u;
        }
        // From the right: away with it, the next one, and pause.
        let d = self.m(12.5, 17.0);
        let mut bx = s.right() - pad - d;
        let cy = s.cy() - 1.0 * u;
        self.knob(id("small x"), (bx, cy), d, "x", false, true, act(|a| a.stop_playing())).mouse_only = true;
        bx -= d * 2.0 + 6.0 * u;
        if h.next {
            self.knob(id("small next"), (bx, cy), d, "skip-forward", false, true, act(|a| a.player(Ask::Next))).mouse_only = true;
            bx -= d * 2.0 + 6.0 * u;
        }
        self.knob(id("small pause"), (bx, cy), d, if h.on { "pause" } else { "play" }, true, true, act(|a| a.player(Ask::Toggle)))
            .mouse_only = true;
        bx -= d + 10.0 * u;
        let tw = bx - x;
        let (big, little) = (font(self.m(11.5, 15.5)).weight(600), font(self.m(10.5, 13.5)));
        let by = if h.artist.is_empty() { h.app.clone() } else { h.artist.clone() };
        let t = self.g.words(&h.title, big, tw);
        let q = self.g.words(&by, little, tw);
        let y = s.cy() - (t.h + q.h) / 2.0 - 1.0 * u;
        self.g.say(&t, x, y, white(1.0));
        self.g.say(&q, x, y + t.h, QUIET);
        let (_, part) = self.music_time(&h);
        if h.secs > 0.0 {
            let l = r(s.x + rad * 0.6, s.bottom() - self.m(2.0, 3.0), s.w - rad * 1.2, self.m(2.0, 3.0));
            self.g.block(l, l.h / 2.0, white(0.16));
            self.g.block(r(l.x, l.y, (l.w * part).max(l.h), l.h), l.h / 2.0, white(0.85));
        }
        self.g.restore();
        self.ui.layer = old;
        self.ui.off = off;
    }
}

/* ---------- The page ---------- */

#[derive(Default)]
pub struct PlayerPage {
    body: Body,
    /// Start at your songs.
    songs: bool,
    begun: bool,
    pull: Option<Pull>,
    /// Where you're pulling it to.
    to: f32,
    time: R,
    loud: R,
}
#[derive(Clone, Copy, PartialEq)]
enum Pull {
    Time,
    Level,
}
/// Something to play: an icon or picture, its name, what it is, and what it does.
type Choose = (u64, &'static str, Option<Src>, String, String, Act);
impl PlayerPage {
    fn choices(a: &App) -> Vec<Choose> {
        let mut l: Vec<Choose> = a
            .playing
            .rest
            .iter()
            .map(|h| {
                let w = h.whose;
                (
                    id(("player other", &h.id)),
                    if h.on { "pause" } else { "play" },
                    Some(h.src()),
                    h.title.clone(),
                    format!("{} in {}", if h.on { "Playing" } else { "Paused" }, h.app),
                    act(move |a| a.switch_to(w)),
                )
            })
            .collect();
        l.extend(SERVICES.iter().enumerate().filter_map(|(i, s)| {
            let t = a.things.find(&format!("own:{}", s.1))?.clone();
            Some((
                id(("service", i)),
                s.2,
                t.face.clone(),
                s.0.to_string(),
                "Plays here in the app".to_string(),
                act(move |a| a.open_web(&t, None)),
            ))
        }));
        l
    }
    fn pulled(&mut self, a: &mut App, x: f32) {
        match self.pull {
            Some(Pull::Time) => {
                let all = a.playing.now.as_ref().map_or(0.0, |h| h.secs);
                self.to = ((x - self.time.x) / self.time.w.max(1.0)).within(0.0, 1.0) * all;
                a.ui.moving = true;
            }
            Some(Pull::Level) => {
                let v = ((x - self.loud.x) / self.loud.w.max(1.0)).within(0.0, 1.0);
                a.player(Ask::Level(v));
            }
            None => {}
        }
    }
}
impl View for PlayerPage {
    fn name(&self) -> &'static str {
        "player"
    }
    fn look(&self, _a: &App) -> Look {
        Look { blur: 1.0, dim: 0.46, shade: 0.35, banner: 0.0, scroll: 0.0, near: 0.05 }
    }
    fn scene(&self, a: &App) -> Option<Src> {
        a.playing.now.as_ref().map(|h| h.src())
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Choose"), (Cap::Back, "Back")];
        if let Some(h) = &a.playing.now
            && a.pad.is_none()
        {
            l.insert(0, (Cap::Text("P"), if h.on { "Pause" } else { "Play" }));
        }
        l
    }
    fn draw(&mut self, a: &mut App) {
        a.look_for_songs();
        let now = a.playing.now.clone();
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let songs = a.mine.list.clone();
        let row = |s: &Song| id(("song", &s.path));
        let first = if self.songs && !songs.is_empty() {
            row(&songs[0])
        } else if now.is_some() {
            id("player toggle")
        } else {
            id(("service", 0usize))
        };
        if !self.begun && (!self.songs || !songs.is_empty()) {
            self.begun = true;
            a.ui.want = Some(first);
            a.ui.keys |= self.songs;
        }
        a.ui.fallback = first;
        let y = a.page_head("Player", "", vec![(Some("folder-open"), "Play a file".into(), act(|a| a.choose_songs()))]);
        let (room, view, gap) = (w - edge * 2.0, h - y, 14.0 * u);
        let film = now.as_ref().map_or(0.0, |n| n.film);
        let shape = if film > 0.0 { film } else { 1.0 };
        let mut tall = (view * 0.6).min(480.0 * u);
        let mut pw = tall * shape;
        if pw > room * 0.6 {
            pw = room * 0.6;
            tall = pw / shape;
        }
        let list = Self::choices(a);
        let cols = (((room + gap) / (a.m(180.0, 272.0) + gap)).floor() as usize).max(1);
        let (cw, ch) = ((room - gap * (cols - 1) as f32) / cols as f32, a.m(58.0, 84.0));
        let hs = a.m(16.0, 23.0);
        let t1 = if now.is_some() { 12.0 * u + tall + 44.0 * u } else { a.m(70.0, 104.0) };
        let c1 = t1 + hs * 1.33 + 16.0 * u;
        let t2 = c1 + list.len().div_ceil(cols) as f32 * (ch + gap) + 28.0 * u;
        let s1 = t2 + hs * 1.33 + 14.0 * u;
        let (lh, lg) = (a.m(40.0, 58.0), 6.0 * u);
        let end = s1 + if songs.is_empty() { 44.0 * u } else { songs.len() as f32 * (lh + lg) } + 100.0 * u;
        self.body.follow(a, view);
        let at = self.body.scroll.step(&mut a.ui, end - view);
        self.body.begin(a, y);
        let off = y - at;
        match &now {
            Some(n) => {
                let b = r(edge.round(), (off + 12.0 * u).round(), pw.round(), tall.round());
                a.g.shadow(b.moved(0.0, 16.0 * u), 50.0 * u, 0.5);
                if b.bottom() > 0.0 {
                    let over = a.ui.layer < a.ui.top || b.y < y - 14.0 * u;
                    a.draw_playing(n, b, 14.0 * u, over);
                }
                let x = b.right() + 52.0 * u;
                let tw = w - edge - x;
                let small = font(a.m(12.5, 18.0));
                let kicker = format!("{} in {}", if n.on { "Playing" } else { "Paused" }, n.app);
                let title = a.g.words(&n.title, font(a.m(20.0, 36.0)).bold().apart(-0.01).height(1.16).lines(3), tw);
                let by = [&n.artist, &n.album]
                    .into_iter()
                    .filter(|s| !s.is_empty() && **s != n.title)
                    .map(|s| s.as_str())
                    .collect::<Vec<_>>()
                    .join("   ·   ");
                let line = small.size * 1.33;
                let big = a.m(25.0, 37.0);
                let total = line
                    + 8.0 * u
                    + title.h
                    + if by.is_empty() { 0.0 } else { 8.0 * u + line }
                    + if n.secs > 0.0 { 34.0 * u + 6.0 * u + 12.0 * u + line } else { 0.0 }
                    + 26.0 * u
                    + big * 2.0
                    + 26.0 * u
                    + a.m(34.0, 44.0);
                let mut ty = (b.cy() - total / 2.0).max(b.y);
                self.body.at(id("player toggle"), 0.0, 12.0 * u + tall);
                a.ui.row = 3;
                a.g.text(&kicker, x, ty, small.weight(600), tw, white(0.86));
                ty += line + 8.0 * u;
                a.g.say(&title, x, ty, white(1.0));
                ty += title.h;
                if !by.is_empty() {
                    ty += 8.0 * u;
                    a.g.text(&by, x, ty, small, tw, QUIET);
                    ty += line;
                }
                if n.secs > 0.0 {
                    ty += 34.0 * u;
                    let k = id("player time");
                    let bar = r(x, ty, tw, 6.0 * u);
                    self.time = bar;
                    let on = a.ui.ease(k ^ 3, (a.ui.hot(k) || a.ui.lit(k) || self.pull == Some(Pull::Time)) as u8 as f32, 0.14);
                    let sec = if self.pull == Some(Pull::Time) { self.to } else { n.place() };
                    let part = (sec / n.secs).within(0.0, 1.0);
                    if n.on {
                        let t = a.ui.t;
                        a.ui.wake_at(t + if tw / n.secs > 4.0 { 0.1 } else { 0.5 });
                    }
                    if n.seek {
                        a.ui.put(&a.g, k, bar.grow(12.0 * u), Act::None);
                        self.body.at(k, 0.0, 12.0 * u + tall);
                    }
                    let fat = r(bar.x, bar.y - on * u, bar.w, bar.h + 2.0 * on * u);
                    a.g.block(fat, fat.h / 2.0, white(0.22));
                    a.g.block(r(fat.x, fat.y, (fat.w * part).max(fat.h), fat.h), fat.h / 2.0, white(1.0));
                    if n.seek {
                        a.g.dot(bar.x + bar.w * part, bar.cy(), (7.0 + 3.0 * on) * u, white(1.0));
                    }
                    a.ring(k, bar.grow(7.0 * u), 10.0 * u);
                    ty += 18.0 * u;
                    let q = small.digits();
                    a.g.text(&length(sec), x, ty, q, tw, white(0.86));
                    a.g.text(&format!("−{}", length((n.secs - sec).max(0.0))), x, ty, q.right(), tw, white(0.86));
                    ty += line;
                }
                ty += 26.0 * u;
                a.ui.row = 4;
                let cy = ty + big;
                let little = big * 0.74;
                a.knob(id("player back"), (x + little, cy), little, "skip-back", false, n.back, act(|a| a.player(Ask::Back)));
                let c = x + little * 2.0 + 16.0 * u + big;
                a.knob(
                    id("player toggle"),
                    (c, cy),
                    big,
                    if n.on { "pause" } else { "play" },
                    true,
                    true,
                    act(|a| a.player(Ask::Toggle)),
                )
                .first = true;
                a.knob(
                    id("player next"),
                    (c + big + 16.0 * u + little, cy),
                    little,
                    "skip-forward",
                    false,
                    n.next,
                    act(|a| a.player(Ask::Next)),
                );
                for k in ["player back", "player next", "player level"] {
                    self.body.at(id(k), 0.0, 12.0 * u + tall);
                }
                if let Some(v) = n.level {
                    let k = id("player level");
                    let x0 = c + big + 16.0 * u + little * 2.0 + 34.0 * u;
                    let i = 22.0 * u;
                    let l = r(x0 + i + 14.0 * u, cy - 2.5 * u, (x + tw - x0 - i - 24.0 * u).min(170.0 * u), 5.0 * u);
                    if l.w > 50.0 * u {
                        self.loud = l;
                        a.ui.put(&a.g, k, r(x0 - 8.0 * u, cy - 20.0 * u, l.right() - x0 + 18.0 * u, 40.0 * u), Act::None);
                        a.g.icon(
                            if v <= 0.0 {
                                "volume-x"
                            } else if v < 0.5 {
                                "volume-1"
                            } else {
                                "volume-2"
                            },
                            x0,
                            cy - i / 2.0,
                            i,
                            2.0,
                            white(0.9),
                        );
                        a.g.block(l, l.h / 2.0, white(0.22));
                        if v > 0.0 {
                            a.g.block(r(l.x, l.y, (l.w * v).max(l.h), l.h), l.h / 2.0, white(1.0));
                        }
                        a.g.dot(l.x + l.w * v, l.cy(), 7.0 * u, white(1.0));
                        a.ring(k, r(x0 - 8.0 * u, cy - 20.0 * u, l.right() - x0 + 18.0 * u, 40.0 * u), 20.0 * u);
                    }
                }
                ty += big * 2.0 + 26.0 * u;
                a.ui.row = 5;
                let ph = a.m(34.0, 44.0);
                let mut px = x;
                let mut pill = |a: &mut App, body: &mut Body, key: &str, label: String, icon: &'static str, f: Act| {
                    let pw = a.g.wide(&label, font(15.5 * a.px()).weight(500)) + 62.0 * a.px();
                    if px + pw > x + tw + 2.0 {
                        return;
                    }
                    a.small(id(key), r(px, ty, pw, ph), &label, Some(icon), false, f);
                    body.at(id(key), 0.0, 12.0 * u + tall);
                    px += pw + 10.0 * u;
                };
                if n.whose != Whose::File {
                    pill(
                        a,
                        &mut self.body,
                        "player open",
                        format!("Open {}", n.app),
                        if matches!(n.whose, Whose::Page(_)) { "globe" } else { "app-window" },
                        act(|a| a.open_player()),
                    );
                }
                if n.whose != Whose::Other {
                    pill(a, &mut self.body, "player stop", "Stop".into(), "x", act(|a| a.stop_playing()));
                }
            }
            None => {
                let t = a.g.text("Nothing is playing", edge, off + 12.0 * u, font(a.m(20.0, 32.0)).bold(), room, white(1.0));
                a.g.text(
                    "Choose something below. It plays here, and goes on while you look at the rest of the app.",
                    edge,
                    off + 16.0 * u + t.1,
                    font(a.m(12.5, 18.0)),
                    room,
                    QUIET,
                );
            }
        }
        a.g.text(
            if a.playing.rest.is_empty() { "Play something" } else { "Something else" },
            edge,
            off + t1,
            font(hs).weight(600),
            room,
            white(1.0),
        );
        for (n, (k, icon, face, title, about, f)) in list.into_iter().enumerate() {
            let top = c1 + (n / cols) as f32 * (ch + gap);
            let b = r(edge + (n % cols) as f32 * (cw + gap), off + top, cw, ch);
            a.ui.row = 6 + (n / cols) as u32;
            self.body.at(k, top, top + ch);
            a.ui.put(&a.g, k, b, f);
            if b.y > h || b.bottom() < y - 30.0 * u {
                continue;
            }
            let hot = a.ui.ease(k ^ 3, (a.ui.hot(k) || a.ui.lit(k)) as u8 as f32, 0.15);
            a.g.glass(b, 14.0 * u, mix(GLASS, GLASS_HOT, hot), 0.1 + 0.2 * hot);
            let i = ch * 0.5;
            let c = r(b.x + ch * 0.25, b.cy() - i / 2.0, i, i);
            match &face {
                Some(s) => {
                    a.art(s, Size::Tile, c, 8.0 * u, (0.5, 0.5));
                }
                None => {
                    let s = i * 0.72;
                    a.g.icon(icon, c.cx() - s / 2.0, c.cy() - s / 2.0, s, 1.9, white(0.95));
                }
            }
            let x = c.right() + ch * 0.22;
            let tw = b.right() - x - 14.0 * u;
            let t = a.g.words(&title, font(a.m(13.5, 18.5)).weight(600), tw);
            let q = a.g.words(&about, font(a.m(11.0, 14.5)), tw);
            let ty = b.cy() - (t.h + q.h + u) / 2.0;
            a.g.say(&t, x, ty, white(1.0));
            a.g.say(&q, x, ty + t.h + u, QUIET);
            a.ring(k, b, 14.0 * u);
        }
        let t = a.g.text("Your music", edge, off + t2, font(hs).weight(600), room, white(1.0));
        if !songs.is_empty() {
            a.g.text(
                &capital(&amount(songs.len(), "song")),
                edge + t.0 + 14.0 * u,
                off + t2 + hs * 0.36,
                font(a.m(12.0, 16.0)),
                room * 0.5,
                QUIET,
            );
        } else {
            a.g.text(
                if a.mine.looking() {
                    "Looking for songs…"
                } else {
                    "Songs in your Music folder show up here. You can also drop sound files on this page."
                },
                edge,
                off + s1,
                font(a.m(12.5, 17.0)),
                room,
                QUIET,
            );
        }
        for (n, s) in songs.iter().enumerate() {
            let k = row(s);
            let top = s1 + n as f32 * (lh + lg);
            let b = r(edge, off + top, room, lh);
            a.ui.row = 30 + n as u32;
            self.body.at(k, top, top + lh);
            if n > 0 && !self.body.near(a, k, top, top + lh) {
                continue;
            }
            a.ui.put(&a.g, k, b, Act::Tell(100 + n as u32));
            if b.y > h || b.bottom() < y - 30.0 * u {
                continue;
            }
            let on = now.as_ref().is_some_and(|x| x.whose == Whose::File && x.id == s.path);
            let hot = a.ui.ease(k ^ 3, (a.ui.hot(k) || a.ui.lit(k)) as u8 as f32, 0.12);
            if hot > 0.01 || on {
                a.g.block(b, 10.0 * u, white(0.05 * on as u8 as f32 + 0.11 * hot));
            }
            let i = lh * 0.34;
            let c = b.x + lh * 0.5;
            if on || hot > 0.5 {
                a.g.icon(
                    if on && now.as_ref().unwrap().on { "audio-lines" } else { "play" },
                    c - i / 2.0,
                    b.cy() - i / 2.0,
                    i,
                    2.2,
                    white(1.0),
                );
            } else {
                let q = font(a.m(11.5, 15.5)).digits().centre();
                a.g.text(&(n + 1).to_string(), b.x, b.cy() - q.size * 0.665, q, lh, white(0.6));
            }
            let (t, q) = (font(a.m(13.0, 17.5)).weight(if on { 700 } else { 500 }), font(a.m(12.0, 15.5)));
            let x = b.x + lh;
            let third = (b.right() - x - 90.0 * u) / 2.0;
            a.g.text(&s.title, x, b.cy() - t.size * 0.665, t, third - 20.0 * u, white(1.0));
            let by = [&s.artist, &s.album].into_iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join("   ·   ");
            a.g.text(&by, x + third, b.cy() - q.size * 0.665, q, third - 20.0 * u, QUIET);
            if s.secs > 0.0 {
                a.g.text(&length(s.secs), b.right() - 100.0 * u, b.cy() - q.size * 0.665, q.digits().right(), 82.0 * u, QUIET);
            }
            a.ring(k, b, 10.0 * u);
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let l = a.mine.list.clone();
        let i = n as usize - 100;
        let Some(s) = l.get(i) else { return };
        if a.playing.now.as_ref().is_some_and(|h| h.whose == Whose::File && h.id == s.path) {
            return a.player(Ask::Toggle);
        }
        a.play_songs(l, i);
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0 * a.u);
    }
    fn dropped(&mut self, a: &mut App, l: &[String]) -> bool {
        if !l.iter().any(|p| is_song(p)) {
            return false;
        }
        a.play_files(l);
        true
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let d = match p.key {
            Key::Left => -1.0,
            Key::Right => 1.0,
            _ => 0.0,
        };
        if d != 0.0
            && let Some(h) = a.playing.now.clone()
        {
            if a.ui.focus == id("player time") && h.seek {
                a.player(Ask::Seek((h.place() + d * if h.secs < 300.0 { 5.0 } else { 10.0 }).within(0.0, h.secs)));
                return true;
            }
            if a.ui.focus == id("player level")
                && let Some(v) = h.level
            {
                let to = (v + d * 0.05).within(0.0, 1.0);
                if to == v {
                    if !p.again {
                        a.sound(Sound::End);
                    }
                } else {
                    a.player(Ask::Level(to));
                }
                return true;
            }
        }
        if p.key == Key::Space && p.plain() {
            if !p.again {
                a.player(Ask::Toggle);
            }
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                let on = a.ui.under(x, y).map(|s| s.id);
                self.pull = if on == Some(id("player time")) {
                    Some(Pull::Time)
                } else if on == Some(id("player level")) {
                    Some(Pull::Level)
                } else {
                    None
                };
                self.pulled(a, x);
                self.pull.is_some()
            }
            Mouse::Move(x, _) => {
                if self.pull.is_none() {
                    return false;
                }
                self.pulled(a, x);
                true
            }
            Mouse::Up(..) => {
                let was = self.pull.take();
                if was == Some(Pull::Time) {
                    a.player(Ask::Seek(self.to));
                }
                was.is_some()
            }
        }
    }
}
impl Songs {
    fn looking(&self) -> bool {
        self.door.is_some()
    }
}
