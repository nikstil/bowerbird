//! What plays: in the app itself, or in another program such as Spotify or a browser. The buttons are the same for all of it. Windows tells
//! every program what the others play.
use crate::{
    app::*,
    base::*,
    boxes::*,
    gfx::*,
    home::*,
    media::{MEDIA, length},
    pics::*,
    player::MUSIC,
    sounds::Sound,
    ui::*,
    win,
};
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc,
    time::{Duration, Instant},
};
use windows::{
    Foundation::TypedEventHandler,
    Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    },
    Storage::Streams::DataReader,
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
};

/// Who plays it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Whose {
    /// Another program.
    Other,
    /// A website that's open here.
    Page(u32),
    /// A sound file of yours.
    File,
}
/// A song, a film or anything else that plays.
#[derive(Clone, Debug)]
pub struct Heard {
    pub whose: Whose,
    /// The name of the program or website, and what Windows calls it.
    pub app: String,
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub art: Option<Shot>,
    pub on: bool,
    pub back: bool,
    pub next: bool,
    /// How long it is, 0 if it doesn't say.
    pub secs: f32,
    pub at: f32,
    pub since: Instant,
    /// How fast it goes.
    pub rate: f32,
    /// You can go to another moment.
    pub seek: bool,
    /// How loud it is, if that can be changed from here.
    pub level: Option<f32>,
    /// The shape of its film, 0 without one.
    pub film: f32,
}
impl Heard {
    /// The same, except for how far it is.
    fn same(&self, o: &Heard) -> bool {
        self.whose == o.whose
            && self.seek == o.seek
            && self.film == o.film
            && self.id == o.id
            && self.title == o.title
            && self.artist == o.artist
            && self.album == o.album
            && self.art == o.art
            && self.on == o.on
            && self.back == o.back
            && self.next == o.next
            && self.secs == o.secs
    }
    pub fn place(&self) -> f32 {
        let t = self.at + if self.on { self.since.elapsed().as_secs_f32() * self.rate } else { 0.0 };
        if self.secs > 0.0 { t.min(self.secs) } else { t }
    }
    pub fn src(&self) -> Src {
        self.art.clone().map_or_else(
            || Src::Paint("ribbons", if self.album.is_empty() { self.title.clone() } else { self.album.clone() }, None),
            Src::Shot,
        )
    }
    /// "Artist   ·   Spotify"
    pub fn by(&self) -> String {
        [&self.artist, &self.app].into_iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join("   ·   ")
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    /// Pausing, going on, or how far it is.
    Look,
    /// Another song.
    Song,
    /// Another program.
    List,
    Toggle,
    Pause,
    Next,
    Back,
    /// To this second.
    Seek(f32),
    /// This loud, from 0 to 1.
    Level(f32),
    End,
}

/// What the listener has to say.
pub enum Said {
    Now(Option<Heard>),
    /// The page of this film shows something else by now, so only its sound started again. It's off. Its name, and the program's.
    Gone(String, String),
    /// This program goes on, whatever you ask for.
    Deaf(String),
}

#[derive(Default)]
pub struct Playing {
    door: Option<(mpsc::Sender<Ask>, mpsc::Receiver<Said>)>,
    /// Listening came to an end by itself: not before then again.
    again: f64,
    /// What the player shows.
    pub now: Option<Heard>,
    /// Everything else that could go on.
    pub rest: Vec<Heard>,
    /// What another program plays.
    other: Option<Heard>,
    /// Who plays right now, and who started last.
    on: Vec<Whose>,
    pub lead: Option<Whose>,
    /// When something was heard last, and what you don't want to see in the corner.
    pub heard_at: f64,
    pub hid: Option<Whose>,
    /// The small player is in the corner, and what it showed last.
    pub small: bool,
    pub was: Option<Heard>,
    /// Where it is.
    pub place: R,
    /// The first answer was there.
    known: bool,
    /// Pressed before that.
    wish: Option<Ask>,
}

/// What the listener remembers of what it heard before.
#[derive(Default)]
struct Past {
    /// Films and songs that had a length. When a page shows something else, only their name is left.
    long: HashSet<String>,
    /// What just came to its end. The next one often follows at once, so it isn't taken away that quickly.
    ended: Option<(String, Instant)>,
    /// What you started again in a browser, and where it was.
    watch: Option<(String, f64, Instant)>,
}
impl Past {
    /// It's paused, but there's nothing left to go on with.
    fn over(&self, s: &Session) -> bool {
        let (at, end) = times(s);
        if end > 0.0 { end - at < 1.2 } else { self.long.contains(&called(s)) }
    }
}
/// Where it is and how long it is, as the program said last.
fn times(s: &Session) -> (f64, f64) {
    let Ok(t) = s.GetTimelineProperties() else { return (0.0, 0.0) };
    let span = |x: windows::core::Result<windows::Foundation::TimeSpan>| x.map_or(0.0, |x| x.Duration as f64 / 1e7);
    let from = span(t.StartTime());
    ((span(t.Position()) - from).max(0.0), (span(t.EndTime()) - from).max(0.0))
}
fn called(s: &Session) -> String {
    s.TryGetMediaPropertiesAsync().and_then(|o| o.join()).and_then(|p| p.Title()).map(|t| t.to_string().trim().into()).unwrap_or_default()
}
fn known_as(s: &Session, names: &mut HashMap<String, String>) -> String {
    let id = s.SourceAppUserModelId().map(|i| i.to_string().trim().to_string()).unwrap_or_default();
    names.entry(id.clone()).or_insert_with(|| win::app_known_as(&id).map(|a| a.0).unwrap_or_else(|| plain_name(&id))).clone()
}
fn is_browser(name: &str) -> bool {
    let n = name.to_lowercase();
    ["firefox", "chrom", "edge", "brave", "opera", "vivaldi", "zen", "librewolf", "waterfox", "floorp", "browser"]
        .iter()
        .any(|b| n.contains(b))
}

/// Listens on its own thread, and only tells the app what's new. mine: which programs it listens to.
fn listen(
    me: mpsc::Sender<Ask>,
    asks: mpsc::Receiver<Ask>,
    mine: impl Fn(&Session) -> bool,
    say: impl Fn(Said),
) -> windows::core::Result<()> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let m = Manager::RequestAsync()?.join()?;
    let tell = |a: Ask| {
        let me = me.clone();
        move || {
            let _ = me.send(a);
        }
    };
    let (a, b) = (tell(Ask::List), tell(Ask::List));
    m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
        a();
        Ok(())
    }))?;
    m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
        b();
        Ok(())
    }))?;
    let mut all: Vec<(Session, [i64; 3])> = vec![];
    let mut names: HashMap<String, String> = HashMap::new();
    let mut art: Option<Shot> = None;
    let mut last: Option<Option<Heard>> = None;
    let mut again: Option<Instant> = None;
    let mut past = Past::default();
    let _ = me.send(Ask::List);
    loop {
        // What came in together is handled together.
        let mut loud = false;
        let first = match again {
            Some(t) => match asks.recv_timeout(t.saturating_duration_since(Instant::now())) {
                Ok(a) => a,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    again = None;
                    loud = true;
                    Ask::Look
                }
                Err(_) => return Ok(()),
            },
            None => match asks.recv() {
                Ok(a) => a,
                Err(_) => return Ok(()),
            },
        };
        let (mut list, mut song) = (false, false);
        let mut a = first;
        let until = Instant::now() + Duration::from_millis(120);
        loop {
            match a {
                Ask::End => {
                    for (s, t) in &all {
                        let _ = (
                            s.RemovePlaybackInfoChanged(t[0]),
                            s.RemoveMediaPropertiesChanged(t[1]),
                            s.RemoveTimelinePropertiesChanged(t[2]),
                        );
                    }
                    return Ok(());
                }
                Ask::List => list = true,
                Ask::Song => song = true,
                Ask::Look => {}
                Ask::Level(_) => {}
                Ask::Toggle | Ask::Pause | Ask::Next | Ask::Back | Ask::Seek(_) => {
                    if let Some(s) = choose(&m, &all, &mine, &past) {
                        match a {
                            Ask::Toggle | Ask::Pause if plays(&s) => {
                                past.watch = None;
                                let name = known_as(&s, &mut names);
                                if !pause(Some(&m), &s, is_browser(&name)) {
                                    say(Said::Deaf(name));
                                }
                            }
                            Ask::Toggle => {
                                let at = times(&s).0;
                                if at > 1.5 && is_browser(&known_as(&s, &mut names)) {
                                    past.watch = Some((called(&s), at, Instant::now()));
                                }
                                go_on(Some(&m), &s);
                            }
                            Ask::Pause => {}
                            Ask::Seek(t) => {
                                let from = s.GetTimelineProperties().and_then(|t| t.StartTime()).map_or(0, |x| x.Duration);
                                let _ = s.TryChangePlaybackPositionAsync(from + (t as f64 * 1e7) as i64).and_then(|o| o.join());
                            }
                            _ => {
                                let _ = if a == Ask::Next { s.TrySkipNextAsync() } else { s.TrySkipPreviousAsync() }.and_then(|o| o.join());
                            }
                        }
                    }
                    again = Some(Instant::now() + Duration::from_millis(600));
                    // Some programs say yes and do nothing: look again a bit later.
                }
            }
            let left = Duration::from_millis(30).min(until.saturating_duration_since(Instant::now()));
            match asks.recv_timeout(left) {
                Ok(n) => a = n,
                Err(_) => break,
            }
        }
        if list {
            for (s, t) in all.drain(..) {
                let _ = (s.RemovePlaybackInfoChanged(t[0]), s.RemoveMediaPropertiesChanged(t[1]), s.RemoveTimelinePropertiesChanged(t[2]));
            }
            if let Ok(l) = m.GetSessions() {
                for s in l {
                    let (a, b, c) = (tell(Ask::Look), tell(Ask::Song), tell(Ask::Look));
                    let t = [
                        s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
                            a();
                            Ok(())
                        }))
                        .unwrap_or(0),
                        s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                            b();
                            Ok(())
                        }))
                        .unwrap_or(0),
                        s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                            c();
                            Ok(())
                        }))
                        .unwrap_or(0),
                    ];
                    all.push((s, t));
                }
            }
        }
        // You wanted to go on, but it began again: its page is gone, and this is only the sound of it.
        if let Some((title, at, t)) = past.watch.take()
            && t.elapsed().as_millis() < 3000
        {
            match all.iter().map(|x| &x.0).find(|s| mine(s) && plays(s) && called(s) == title) {
                Some(s) if times(s).1 > 0.0 && times(s).0 < at.min(3.5) - 1.0 => {
                    let _ = s.TryStopAsync().and_then(|o| o.join());
                    pause(None, s, true);
                    say(Said::Gone(title, known_as(s, &mut names)));
                }
                _ => past.watch = Some((title, at, t)),
            }
            let soon = Instant::now() + Duration::from_millis(150);
            again = Some(again.map_or(soon, |a| a.min(soon)));
        }
        let mut now = choose(&m, &all, &mine, &past).and_then(|s| {
            let old = last.as_ref().and_then(|l| l.as_ref());
            let h = heard(&s, &mut names)?;
            if song || list || art.is_none() || old.is_none_or(|o| o.id != h.id || o.title != h.title || o.artist != h.artist) {
                art = picture(&s);
            }
            Some(Heard { art: art.clone(), ..h })
        });
        if let Some(h) = now.as_ref().filter(|h| h.secs > 0.0) {
            if past.long.len() > 300 {
                past.long.clear();
            }
            past.long.insert(h.title.clone());
        }
        if now.as_ref().is_none_or(|h| !h.on)
            && let Some(Some(old)) = &last
            && all.iter().any(|(s, _)| mine(s) && !plays(s) && called(s) == old.title && past.over(s))
        {
            let since = past.ended.take().filter(|e| e.0 == old.title).map_or_else(Instant::now, |e| e.1);
            let left = Duration::from_millis(2500).saturating_sub(since.elapsed());
            past.ended = Some((old.title.clone(), since));
            if !left.is_zero() {
                now = Some(Heard { on: false, at: old.secs, since: Instant::now(), ..old.clone() });
                let then = Instant::now() + left + Duration::from_millis(20);
                again = Some(again.map_or(then, |a| a.min(then)));
            }
        }
        let same = match (&last, &now) {
            (Some(Some(a)), Some(b)) => a.same(b) && (a.place() - b.place()).abs() < 1.5,
            (Some(None), None) => true,
            _ => false,
        };
        if !same || loud {
            last = Some(now.clone());
            say(Said::Now(now));
        }
    }
}
fn plays(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|p| p == Status::Playing)
}
/// Whether it plays, or doesn't, as you wanted. Not every program does what it says yes to, and some pages start again by themselves.
fn turned(s: &Session, on: bool, asked: windows::core::Result<bool>, tries: u32) -> bool {
    let yes = asked.unwrap_or(false);
    (0..if yes { tries } else { 2 }).any(|_| {
        std::thread::sleep(Duration::from_millis(50));
        plays(s) == on
    }) && {
        std::thread::sleep(Duration::from_millis(250));
        plays(s) == on
    }
}
/// Pauses it: first politely, then in every other way there is. Returns whether it's quiet now.
fn pause(m: Option<&Manager>, s: &Session, browser: bool) -> bool {
    // A browser stops things by itself. Everything else it hands to the page, and not every page still knows what to do then.
    let stop = |yes: bool| yes && turned(s, false, s.TryStopAsync().and_then(|o| o.join()), 14);
    !plays(s)
        || turned(s, false, s.TryPauseAsync().and_then(|o| o.join()), if browser { 12 } else { 24 })
        || stop(browser)
        || turned(s, false, s.TryTogglePlayPauseAsync().and_then(|o| o.join()), 14)
        || stop(!browser)
        || by_key(m, s) && turned(s, false, s.TryPauseAsync().and_then(|o| o.join()), 14)
}
fn go_on(m: Option<&Manager>, s: &Session) -> bool {
    turned(s, true, s.TryPlayAsync().and_then(|o| o.join()), 24)
        || turned(s, true, s.TryTogglePlayPauseAsync().and_then(|o| o.join()), 16)
        || by_key(m, s)
}
/// The last way: the key that many keyboards have for it. It goes to the program Windows thinks of first.
fn by_key(m: Option<&Manager>, s: &Session) -> bool {
    let Some(m) = m else { return false };
    let first = m.GetCurrentSession().and_then(|c| c.SourceAppUserModelId());
    let same = matches!((first, s.SourceAppUserModelId()), (Ok(a), Ok(b)) if a == b);
    if same {
        win::media_key();
        std::thread::sleep(Duration::from_millis(300));
    }
    same
}
/// Pages in the app tell Windows what they play as well. They're already here, so that would be the same thing twice.
fn ours(s: &Session) -> bool {
    let Ok(i) = s.SourceAppUserModelId() else { return false };
    let i = i.to_string().to_lowercase();
    i.contains("webview2")
        || std::env::current_exe().ok().and_then(|p| Some(p.file_name()?.to_string_lossy().to_lowercase())).is_some_and(|n| i.ends_with(&n))
}
/// The one that plays. If none does, the one Windows would go on with.
fn choose(m: &Manager, all: &[(Session, [i64; 3])], mine: &impl Fn(&Session) -> bool, past: &Past) -> Option<Session> {
    let how = |s: &Session| s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).ok();
    let there = |s: &Session| match how(s) {
        Some(Status::Playing | Status::Changing) => true,
        Some(Status::Paused) => !past.over(s),
        _ => false,
    };
    let first = m.GetCurrentSession().ok().filter(|s| mine(s));
    if let Some(s) = &first
        && how(s) == Some(Status::Playing)
    {
        return first;
    }
    let mut l = all.iter().map(|x| &x.0).filter(|s| mine(s));
    l.clone()
        .find(|s| how(s) == Some(Status::Playing))
        .cloned()
        .or_else(|| first.filter(|s| there(s)))
        .or_else(|| l.find(|s| there(s)).cloned())
}
fn heard(s: &Session, names: &mut HashMap<String, String>) -> Option<Heard> {
    let i = s.GetPlaybackInfo().ok()?;
    let on = i.PlaybackStatus().ok()? == Status::Playing;
    let c = i.Controls().ok();
    let p = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?;
    let text = |t: windows::core::Result<windows::core::HSTRING>| t.map(|t| t.to_string().trim().to_string()).unwrap_or_default();
    let id = text(s.SourceAppUserModelId());
    let app = known_as(s, names);
    let (mut title, artist) = (text(p.Title()), text(p.Artist()));
    if title.is_empty() {
        title = app.clone();
    }
    let (mut secs, mut at) = (0.0, 0.0);
    if let Ok(t) = s.GetTimelineProperties() {
        let span = |x: windows::core::Result<windows::Foundation::TimeSpan>| x.map_or(0.0, |x| x.Duration as f64 / 1e7);
        let from = span(t.StartTime());
        secs = (span(t.EndTime()) - from).max(0.0) as f32;
        at = (span(t.Position()) - from).max(0.0);
        let said = t.LastUpdatedTime().map_or(0, |d| d.UniversalTime);
        if on && said > 0 {
            let ago = win::file_time_now().saturating_sub(said) as f64 / 1e7;
            if (0.0..86400.0).contains(&ago) {
                at += ago;
            }
        }
        if secs > 86400.0 {
            secs = 0.0;
        }
    }
    Some(Heard {
        whose: Whose::Other,
        rate: 1.0,
        seek: secs > 0.0 && c.as_ref().is_some_and(|c| c.IsPlaybackPositionEnabled().unwrap_or(false)),
        level: None,
        film: 0.0,
        app,
        id,
        title,
        artist,
        album: text(p.AlbumTitle()),
        art: None,
        on,
        back: c.as_ref().is_some_and(|c| c.IsPreviousEnabled().unwrap_or(false)),
        next: c.as_ref().is_some_and(|c| c.IsNextEnabled().unwrap_or(false)),
        secs,
        at: at as f32,
        since: Instant::now(),
    })
}
/// Its cover, as the file the program gave to Windows.
fn picture(s: &Session) -> Option<Shot> {
    let r = s.TryGetMediaPropertiesAsync().ok()?.join().ok()?.Thumbnail().ok()?.OpenReadAsync().ok()?.join().ok()?;
    let n = r.Size().ok()?;
    if n == 0 || n > 16 << 20 {
        return None;
    }
    let d = DataReader::CreateDataReader(&r.GetInputStreamAt(0).ok()?).ok()?;
    let n = d.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    d.ReadBytes(&mut b).ok()?;
    Some(Shot(id(("cover", &b)), std::sync::Arc::new(b)))
}
/// A readable name out of what Windows calls a program: "Spotify.exe", "Maker.Player_8wek!App".
fn plain_name(id: &str) -> String {
    let t = id.rsplit(['\\', '/']).next().unwrap_or(id);
    let t = t.split('!').next().unwrap_or(t);
    let t = t.strip_suffix(".exe").or(t.strip_suffix(".EXE")).unwrap_or(t);
    let t = t.split('_').next().unwrap_or(t);
    let t = t.rsplit('.').next().unwrap_or(t);
    if t.is_empty() || t.chars().all(|c| c.is_ascii_hexdigit()) { "another app".into() } else { capital(t) }
}

impl Playing {
    /// All of it in words, for the tests.
    pub fn about(&self) -> String {
        let one = |h: &Heard| {
            format!(
                "{} \"{}\" by \"{}\" in {} ({:?}), {:.0} of {:.0} s{}{}{}",
                if h.on { "on" } else { "paused" },
                h.title,
                h.artist,
                h.app,
                h.whose,
                h.place(),
                h.secs,
                if h.film > 0.0 { format!(", film {:.2}", h.film) } else { String::new() },
                h.level.map_or(String::new(), |l| format!(", level {l:.2}")),
                if h.art.is_some() { ", cover" } else { "" }
            )
        };
        let mut l = vec![self.now.as_ref().map_or("nothing plays".into(), one)];
        if self.small {
            l.push("in the corner".into());
        }
        l.extend(self.rest.iter().map(|h| format!("also {}", one(h))));
        l.join("; ")
    }
}
impl App {
    /// Starts to listen. That costs next to nothing: Windows calls when something changes.
    pub fn playing_start(&mut self) {
        if self.playing.door.is_some() || self.testing || !self.s.playing {
            return;
        }
        let (ask, asks) = mpsc::channel();
        let (say, hear) = mpsc::channel();
        let (me, wake) = (ask.clone(), self.wake.clone());
        std::thread::spawn(move || {
            let say2 = say.clone();
            let w = wake.clone();
            if listen(
                me,
                asks,
                |s| !ours(s),
                move |h| {
                    let _ = say2.send(h);
                    w();
                },
            )
            .is_err()
            {
                let _ = say.send(Said::Now(None));
                wake();
            }
        });
        self.playing.door = Some((ask, hear));
    }
    pub fn playing_stop(&mut self) {
        if let Some((ask, _)) = self.playing.door.take() {
            let _ = ask.send(Ask::End);
        }
        self.playing.other = None;
        self.playing.known = false;
        self.merge_playing();
    }
    /// Reads what's new. Once per picture.
    pub fn playing_come(&mut self) {
        let (mut new, mut news) = (None, vec![]);
        if let Some((_, hear)) = &self.playing.door {
            loop {
                match hear.try_recv() {
                    Ok(Said::Now(h)) => new = Some(h),
                    Ok(n) => news.push(n),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.playing.door = None;
                        self.playing.again = self.t + 30.0;
                        break;
                    }
                }
            }
        } else if self.t > self.playing.again.max(2.0) {
            self.playing_start();
        }
        if let Some(h) = new {
            self.playing.other = h;
            self.playing.known = true;
            self.web.news = false;
            self.merge_playing();
            if let Some(w) = self.playing.wish.take() {
                self.player(w);
            }
        } else if std::mem::take(&mut self.web.news) {
            self.merge_playing();
        }
        if self.playing.now.as_ref().is_some_and(|h| h.on) {
            self.playing.heard_at = self.t;
        }
        for n in news {
            self.playing_said(n);
        }
    }
    /// Something didn't work the way you wanted, and what you can do about it.
    pub fn playing_said(&mut self, n: Said) {
        self.toasts.hurry(self.t);
        match n {
            Said::Now(_) => {}
            Said::Gone(title, app) => {
                let short: String = if title.chars().count() > 34 {
                    title.chars().take(32).collect::<String>().trim_end().to_string() + "…"
                } else {
                    title.clone()
                };
                let text = format!("{short} is no longer open in {app}. Press here to look for it.");
                self.toasts.with("search", text, act(move |a| a.web_search(None, &title)));
            }
            Said::Deaf(app) => {
                let text = format!("{app} doesn't want to pause. Press here to mute it.");
                self.toasts.with("volume-x", text, act(move |a| a.mute_program(&app)));
            }
        }
    }
    fn mute_program(&mut self, name: &str) {
        let Some(p) = self.os.programs_heard().into_iter().find(|p| p.name == name) else {
            self.toasts.with("volume-x", format!("{name} makes no sound right now."), Act::None);
            return;
        };
        self.os.set_program(&p.path, None, Some(true));
        self.toasts.with("volume-x", format!("{name} is muted. Press here to change that."), act(|a| a.open_mixer()));
    }
    /// Puts together what plays here and what plays elsewhere. The player shows what started last, and if that's something in the app, the
    /// rest makes room for it.
    pub fn merge_playing(&mut self) {
        let mut all: Vec<Heard> = self.tune.as_ref().map(|t| t.heard.clone()).into_iter().chain(self.web.medias().cloned()).collect();
        if let Some(h) = &self.playing.other
            && !all.iter().any(|x| x.on && x.title == h.title)
        {
            all.push(h.clone());
        }
        let on: Vec<Whose> = all.iter().filter(|h| h.on).map(|h| h.whose).collect();
        let new = on.iter().copied().rfind(|w| !self.playing.on.contains(w));
        self.playing.on = on.clone();
        if let Some(w) = new {
            self.playing.lead = Some(w);
            self.playing.hid = None;
            if w != Whose::Other && on.len() > 1 {
                self.only_plays(w);
                return self.merge_playing();
            }
        }
        let (lead, any) = (self.playing.lead, !on.is_empty());
        let find = |f: &dyn Fn(&Heard) -> bool| all.iter().position(f);
        let i = find(&|h| Some(h.whose) == lead && (h.on || !any))
            .or_else(|| find(&|h| h.on))
            .or_else(|| find(&|h| Some(h.whose) == lead))
            .or_else(|| find(&|_| true));
        let now = i.map(|i| all.remove(i));
        let rest = all.len() != self.playing.rest.len();
        self.playing.rest = all;
        let (other, moved) = match (&self.playing.now, &now) {
            (Some(a), Some(b)) => (
                a.whose != b.whose
                    || a.title != b.title
                    || a.art != b.art
                    || a.id != b.id
                    || a.back != b.back
                    || a.next != b.next
                    || a.artist != b.artist
                    || (a.film > 0.0) != (b.film > 0.0),
                a.on != b.on || a.secs != b.secs || a.level != b.level || (a.place() - b.place()).abs() > 1.0,
            ),
            (None, None) => (false, false),
            _ => (true, true),
        };
        self.playing.now = now;
        if other || moved || rest {
            self.panes_stale();
            self.playing_changed(other || rest);
        }
    }
    /// Pauses what plays in the app itself, when you close it.
    pub fn pause_here(&mut self) {
        // What floats goes on: its window stays.
        let pill = self.pill_open().is_some();
        for w in self.playing.on.clone() {
            let floating = matches!(w, Whose::Page(n) if self.web.is_out(n));
            if w != Whose::Other && !floating && !pill {
                self.ask_of(w, Ask::Pause);
            }
        }
        self.merge_playing();
    }
    /// Everything pauses except this.
    fn only_plays(&mut self, w: Whose) {
        for o in self.playing.on.clone() {
            if o != w {
                self.ask_of(o, Ask::Pause);
            }
        }
    }
    /// Tells whoever plays it what to do. What you see changes at once.
    pub fn ask_of(&mut self, w: Whose, ask: Ask) {
        let Some(h) = (match w {
            Whose::Other => self.playing.other.as_mut(),
            Whose::Page(n) => self.web.media(n),
            Whose::File => self.tune.as_mut().map(|t| &mut t.heard),
        }) else {
            return;
        };
        let at = h.place();
        match ask {
            Ask::Toggle | Ask::Pause => {
                h.at = at;
                h.since = Instant::now();
                h.on = ask == Ask::Toggle && !h.on;
            }
            Ask::Seek(t) => {
                h.at = t;
                h.since = Instant::now();
            }
            Ask::Level(v) => h.level = Some(v),
            _ => {}
        }
        let on = h.on;
        match w {
            Whose::Other => {
                if let Some((door, _)) = &self.playing.door {
                    let _ = door.send(ask);
                } else {
                    self.os.log.push(format!(
                        "music {}",
                        match ask {
                            Ask::Toggle | Ask::Pause =>
                                if on {
                                    "on".into()
                                } else {
                                    "pause".into()
                                },
                            Ask::Next => "next".into(),
                            Ask::Back => "back".into(),
                            a => format!("{a:?}"),
                        }
                    ));
                }
            }
            Whose::Page(n) => {
                let what = match ask {
                    Ask::Toggle | Ask::Pause => {
                        if on {
                            "play".into()
                        } else {
                            "pause".into()
                        }
                    }
                    Ask::Next => "next".into(),
                    Ask::Back => "back".into(),
                    Ask::Seek(t) => format!("seek {t}"),
                    Ask::Level(v) => format!("volume {v}"),
                    _ => return,
                };
                self.web.play(n, &what);
            }
            Whose::File => self.tune_asked(ask),
        }
    }
    /// Another song, or it started or stopped: everything that shows it follows.
    fn playing_changed(&mut self, other: bool) {
        self.ui.moving = true;
        let media = [MEDIA, MUSIC].contains(&self.showing());
        if media && other {
            self.renew_home();
        } else if media || [HOME, crate::cross::TODAY].contains(&self.home.tab.as_str()) {
            self.renew_info();
        }
        if other {
            for i in 0..self.views.len() {
                if self.views[i].view.as_ref().is_some_and(|v| v.name() == "centre") {
                    self.with(i, |v, a| v.changed(a));
                }
            }
        }
    }
    /// For tests: something plays, without any other program.
    pub fn playing_fake(&mut self, h: Option<Heard>) {
        self.playing.other = h;
        self.playing.known = true;
        self.merge_playing();
        self.panes_stale();
        self.playing_changed(true);
    }
    pub fn plays_elsewhere(&self) -> bool {
        self.playing.now.as_ref().is_some_and(|h| h.on)
    }
    /// Pause, go on, next or previous.
    pub fn player(&mut self, ask: Ask) {
        if self.playing.now.is_none() && !self.s.playing {
            self.toasts.hurry(self.t);
            self.toasts.with("music", "What other apps play is switched off in Settings > Sounds.", Act::None);
            return;
        }
        if self.playing.now.is_none() && !self.playing.known && !self.testing {
            self.playing_start();
            self.playing.wish = Some(ask);
            return;
        }
        let Some(h) = self.playing.now.clone() else {
            self.sound(Sound::End);
            self.toasts.hurry(self.t);
            self.toasts.with("music", "Nothing is playing right now.", Act::None);
            return;
        };
        match ask {
            Ask::Back if !h.back => {
                self.sound(Sound::End);
                return;
            }
            Ask::Next if !h.next => {
                self.sound(Sound::End);
                return;
            }
            _ => {}
        }
        if ask == Ask::Toggle && !h.on {
            self.only_plays(h.whose);
        }
        self.ask_of(h.whose, ask);
        match ask {
            Ask::Toggle => self.sound(Sound::Choose),
            Ask::Level(_) => {}
            _ => self.sound(Sound::Select),
        }
        self.merge_playing();
        self.playing_changed(false);
    }
    /// The key P: with a word about it, unless you can see it happen.
    pub fn pause_music(&mut self) {
        let was = self.playing.now.as_ref().map(|h| h.on);
        self.player(Ask::Toggle);
        let Some(h) = self.playing.now.clone() else { return };
        if was.is_none() || was == Some(h.on) {
            return;
        }
        let seen = self.top_view().is_some_and(|v| v.name() == "centre" || v.name() == "player")
            || self.small_shown()
            || self.views.is_empty()
                && self
                    .selected()
                    .is_some_and(|i| i.what == What::Music || i.what == What::Welcome && self.s.widgets.iter().any(|w| w == "music"));
        if seen {
            return;
        }
        self.toasts.hurry(self.t);
        self.toasts.with(
            if h.on { "play" } else { "pause" },
            &format!("{}: {}", if h.on { "Playing" } else { "Paused" }, h.title),
            Act::None,
        );
    }
    /// Goes to where it plays: the page here in the app, or the other program.
    pub fn open_player(&mut self) {
        let Some(h) = self.playing.now.clone() else { return };
        match h.whose {
            Whose::Page(n) => {
                return if let Some(t) = self.web.tile_of(n).and_then(|i| self.things.find(&i).cloned()) {
                    self.open_web(&t, None);
                };
            }
            Whose::File => return self.open_playing(),
            Whose::Other => {}
        }
        self.sound(Sound::Open);
        if !self.os.front(&h.id) {
            self.os.open(&format!("shell:AppsFolder\\{}", h.id), "");
        }
    }

    /* ---------- What you see of it ---------- */

    pub fn music_item(&self) -> Option<Item> {
        let h = self.playing.now.as_ref()?;
        let mut i = self.plain_item("music:now", &h.title, What::Music, "music", "ribbons", None);
        i.cover = Some(h.src());
        i.label = if h.on { "Playing now" } else { "Paused" }.into();
        i.section = MUSIC.into();
        i.fixed = true;
        Some(i)
    }
    pub fn music_info(&mut self, info: &mut Info) {
        let Some(h) = self.playing.now.clone() else {
            info.text = "Nothing is playing right now.".into();
            return;
        };
        let button =
            |label: &str, icon: Option<&'static str>, act: Act| Button { key: id(("music", icon)), label: label.into(), icon, act };
        info.meta = [if h.on { "Playing now" } else { "Paused" }, &h.app].join("   ·   ");
        if h.secs > 0.0 {
            info.meta += &format!("   ·   {}", length(h.secs));
        }
        info.title = h.title.clone();
        info.text = [&h.artist, &h.album].into_iter().filter(|s| !s.is_empty()).map(|s| s.as_str()).collect::<Vec<_>>().join("\n");
        info.buttons = vec![button(if h.on { "Pause" } else { "Play" }, Some("play"), act(|a| a.player(Ask::Toggle)))];
        if let Some(i) = &mut info.buttons[0].icon {
            *i = if h.on { "pause" } else { "play" };
        }
        info.buttons[0].key = id("music toggle");
        if h.back {
            info.buttons.push(button("Back", Some("skip-back"), act(|a| a.player(Ask::Back))));
        }
        if h.next {
            info.buttons.push(button("Next", Some("skip-forward"), act(|a| a.player(Ask::Next))));
        }
        info.buttons.push(button("Player", Some("list-music"), act(|a| a.open_playing())));
        if h.whose != Whose::File {
            info.buttons.push(button(&format!("Open {}", h.app), Some("app-window"), act(|a| a.open_player())));
        }
    }
    pub fn music_options(&mut self, at: R) {
        let Some(h) = self.playing.now.clone() else { return };
        let mut o = Options::new(&h.title, at);
        o.add(if h.on { "pause" } else { "play" }, if h.on { "Pause" } else { "Play" }, |a| a.player(Ask::Toggle));
        if h.next {
            o.add("skip-forward", "Next", |a| a.player(Ask::Next));
        }
        if h.back {
            o.add("skip-back", "Back", |a| a.player(Ask::Back));
        }
        o.gap();
        o.add("list-music", "Open the player", |a| a.open_playing());
        if h.whose != Whose::File {
            o.add("app-window", &format!("Open {}", h.app), |a| a.open_player());
        }
        if h.whose != Whose::Other {
            o.add("x", "Stop", |a| a.stop_playing());
        }
        self.open_box(Box::new(o), false);
    }
    /// "1:07 of 3:45", kept up to date while it's on the screen.
    pub fn music_time(&mut self, h: &Heard) -> (String, f32) {
        if h.secs <= 0.0 {
            return (String::new(), 0.0);
        }
        let at = h.place();
        if h.on {
            let t = self.ui.t;
            self.ui.wake_at(t + (1.0 - at.fract() as f64).max(0.05));
        }
        (format!("{} / {}", length(at), length(h.secs)), at / h.secs)
    }
    /// In the Control Centre: the cover, what it is, and three buttons.
    pub fn draw_music(&mut self, b: R) {
        let Some(h) = self.playing.now.clone() else { return };
        let u = self.u;
        let (rad, pad) = (14.0 * u, self.m(10.0, 14.0));
        let src = h.src();
        self.g.shadow(b.moved(0.0, 6.0 * u), 20.0 * u, 0.4);
        self.g.glass(b, rad, PANEL, 0.16);
        let c = r(b.x + pad, b.y + pad, b.h - pad * 2.0, b.h - pad * 2.0);
        let pic = self.pics.get(&src, Size::Tile);
        if let Some(p) = &pic {
            self.g.soft_clip(b, [0.0; 4]);
            self.g.halo(p, c, 0.55);
            self.g.unsoft();
        }
        self.art(&src, Size::Tile, c, 8.0 * u, (0.5, 0.5));
        let x = c.right() + pad * 1.25;
        let w = b.right() - pad - x;
        let (big, small) = (font(self.m(13.0, 18.0)).weight(600), font(self.m(11.0, 14.5)));
        let t = self.g.words(&h.title, big, w);
        self.g.say(&t, x, b.y + pad - 2.0 * u, white(1.0));
        let y = b.y + pad - 2.0 * u + t.h + 1.0 * u;
        self.g.text(&h.by(), x, y, small, w, QUIET);
        // The buttons: back, pause, next.
        let d = self.m(26.0, 42.0);
        let cy = b.bottom() - pad - d / 2.0 - 5.0 * u;
        let mut bx = x;
        for (n, icon, can) in [(50u32, "skip-back", h.back), (51, if h.on { "pause" } else { "play" }, true), (52, "skip-forward", h.next)]
        {
            if !can {
                continue;
            }
            let k = id(("centre music", n));
            let e = if n == 51 { d } else { d * 0.84 };
            let q = r(bx, cy - e / 2.0, e, e);
            bx += e + 10.0 * u;
            self.ui.put(&self.g, k, q.grow(3.0 * u), Act::Tell(n));
            let on = self.ui.lit(k) && !self.ui.off || self.ui.hot(k);
            let v = self.ui.ease(k ^ 3, on as u8 as f32, 0.14);
            let z = if self.ui.pressed(k) { 0.93 } else { 1.0 + 0.06 * v };
            self.g.dot(q.cx(), q.cy(), e / 2.0 * z, mix(white(0.16), white(1.0), v));
            let s = e * 0.46 * z;
            self.g.icon(icon, q.cx() - s / 2.0, q.cy() - s / 2.0, s, 2.2, mix(white(1.0), INK, v));
        }
        let (time, part) = self.music_time(&h);
        if !time.is_empty() {
            let tw = self.g.wide(&time, small.digits());
            if bx + tw < b.right() - pad {
                self.g.text(&time, b.right() - pad - tw, cy - small.size * 0.66, small.digits(), tw + 4.0, QUIET);
            }
            let l = r(x, b.bottom() - pad - 3.0 * u + 1.0 * u, w, self.m(2.0, 3.0));
            self.g.block(l, l.h, white(0.2));
            self.g.block(r(l.x, l.y, (l.w * part).max(l.h), l.h), l.h, white(0.9));
        }
    }
    /// On Welcome: the whole card is the cover, and pressing it pauses.
    pub fn draw_music_card(&mut self, key: u64, a: R, inner: R, radius: f32, hot: f32, kicker: Type, name: Type) {
        let Some(h) = self.playing.now.clone() else { return };
        let u = self.u;
        self.art_near(&h.src(), Size::Card, a, radius, (0.5, 0.4), hot);
        self.g.blend(
            a,
            radius,
            (0.0, a.bottom()),
            (0.0, a.y),
            &[(0.0, night(0.93 - 0.08 * hot)), (0.6, night(0.4 - 0.1 * hot)), (1.0, night(0.42 - 0.1 * hot))],
        );
        let d = self.m(30.0, 46.0);
        let (cx, cy) = (inner.right() - d / 2.0, inner.y + d / 2.0);
        let k = self.ui.ease(key ^ 31, h.on as u8 as f32, 0.2);
        self.g.dot(cx, cy, d / 2.0, mix(night(0.5), white(1.0), hot.max(0.0)));
        let s = d * 0.44;
        let ink = mix(white(1.0), INK, hot);
        if k > 0.01 {
            self.g.icon("pause", cx - s / 2.0, cy - s / 2.0, s, 2.4, [ink[0], ink[1], ink[2], ink[3] * k]);
        }
        if k < 0.99 {
            self.g.icon("play", cx - s / 2.0, cy - s / 2.0, s, 2.4, [ink[0], ink[1], ink[2], ink[3] * (1.0 - k)]);
        }
        self.g.text(
            &format!("{} in {}", if h.on { "Playing" } else { "Paused" }, h.app),
            inner.x,
            inner.y,
            kicker,
            inner.w - d - 8.0 * u,
            white(0.86),
        );
        let (_, part) = self.music_time(&h);
        let bar = if h.secs > 0.0 { self.m(3.0, 4.0) + 9.0 * u } else { 0.0 };
        if bar > 0.0 {
            let l = r(inner.x, inner.bottom() - self.m(3.0, 4.0), inner.w, self.m(3.0, 4.0));
            self.g.block(l, l.h, white(0.24));
            self.g.block(r(l.x, l.y, (l.w * part).max(l.h), l.h), l.h, white(0.95));
        }
        let mut y = inner.bottom() - bar;
        if !h.artist.is_empty() {
            y -= kicker.size * 1.33;
            self.g.text(&h.artist, inner.x, y, kicker, inner.w, QUIET);
        }
        let t = self.g.words(&h.title, name, inner.w);
        self.g.say(&t, inner.x, y - t.h - 1.0 * u, white(1.0));
    }
}

/// Only for trying it out: a player of our own that Windows knows, and what the listener makes of it.
#[cfg(debug_assertions)]
pub fn try_out() {
    use windows::{
        Media::{
            MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls, SystemMediaTransportControlsButton as B,
            SystemMediaTransportControlsTimelineProperties as Line,
        },
        Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference},
        Win32::{
            System::WinRT::ISystemMediaTransportControlsInterop,
            UI::{Shell::SetCurrentProcessExplicitAppUserModelID, WindowsAndMessaging::*},
        },
        core::*,
    };
    unsafe {
        let _ = CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        let me = "Bowerbird.TryOut";
        let _ = SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(me));
        let h =
            CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("try"), WINDOW_STYLE(0), 0, 0, 10, 10, None, None, None, None).unwrap();
        let c: SystemMediaTransportControls =
            windows::core::factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()
                .unwrap()
                .GetForWindow(h)
                .unwrap();
        c.SetIsEnabled(true).unwrap();
        c.SetIsPlayEnabled(true).unwrap();
        c.SetIsPauseEnabled(true).unwrap();
        c.SetIsNextEnabled(true).unwrap();
        let pressed = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
        let p = pressed.clone();
        c.ButtonPressed(&TypedEventHandler::new(
            move |s: Ref<SystemMediaTransportControls>, e: Ref<windows::Media::SystemMediaTransportControlsButtonPressedEventArgs>| {
                let b = e.as_ref().unwrap().Button()?;
                p.lock().unwrap().push(b.0);
                let s = s.as_ref().unwrap();
                if b == B::Pause {
                    s.SetPlaybackStatus(MediaPlaybackStatus::Paused)?;
                }
                if b == B::Play {
                    s.SetPlaybackStatus(MediaPlaybackStatus::Playing)?;
                }
                Ok(())
            },
        ))
        .unwrap();
        let px = crate::paint::paint("lights", "try", None, 300, 300);
        let png = crate::pics::png(&crate::pics::Px { px, w: 300, h: 300 }).unwrap();
        let m = InMemoryRandomAccessStream::new().unwrap();
        let w = DataWriter::CreateDataWriter(&m).unwrap();
        w.WriteBytes(&png).unwrap();
        w.StoreAsync().unwrap().join().unwrap();
        w.FlushAsync().unwrap().join().unwrap();
        let show = |title: &str| {
            let d = c.DisplayUpdater().unwrap();
            d.SetType(MediaPlaybackType::Music).unwrap();
            let i = d.MusicProperties().unwrap();
            i.SetTitle(&HSTRING::from(title)).unwrap();
            i.SetArtist(&HSTRING::from("Somebody")).unwrap();
            i.SetAlbumTitle(&HSTRING::from("An album")).unwrap();
            d.SetThumbnail(&RandomAccessStreamReference::CreateFromStream(&m).unwrap()).unwrap();
            d.Update().unwrap();
        };
        c.SetPlaybackStatus(MediaPlaybackStatus::Playing).unwrap();
        show("First song");
        let l = Line::new().unwrap();
        let secs = |n: i64| windows::Foundation::TimeSpan { Duration: n * 10_000_000 };
        l.SetStartTime(secs(0)).unwrap();
        l.SetEndTime(secs(200)).unwrap();
        l.SetPosition(secs(30)).unwrap();
        c.UpdateTimelineProperties(&l).unwrap();
        let (ask, asks) = mpsc::channel();
        let (say, hear) = mpsc::channel();
        let me2 = ask.clone();
        std::thread::spawn(move || {
            let s = say.clone();
            let mine = move |s: &Session| s.SourceAppUserModelId().is_ok_and(|i| i.to_string() == me);
            let r = listen(me2, asks, mine, move |h| {
                let _ = s.send(match h {
                    Said::Now(h) => h,
                    _ => None,
                });
            });
            println!("  listener ended: {r:?}");
        });
        let t0 = Instant::now();
        let mut at = 0;
        while t0.elapsed().as_secs_f32() < 6.0 {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            while let Ok(h) = hear.try_recv() {
                println!(
                    "  {:.2} s: {}",
                    t0.elapsed().as_secs_f32(),
                    match h {
                        None => "nothing".into(),
                        Some(h) => format!(
                            "{} | {} | {} | {} | {} | art {:?} | back {} next {} | {:.0} of {:.0}",
                            h.app,
                            h.title,
                            h.artist,
                            h.album,
                            if h.on { "plays" } else { "paused" },
                            h.art.as_ref().map(|a| a.1.len() == png.len()),
                            h.back,
                            h.next,
                            h.place(),
                            h.secs
                        ),
                    }
                );
            }
            let e = t0.elapsed().as_secs_f32();
            let mut step = |n: i32, after: f32, f: &dyn Fn()| {
                if at == n && e > after {
                    at += 1;
                    f();
                }
            };
            step(0, 1.0, &|| {
                println!("  asks to pause");
                let _ = ask.send(Ask::Toggle);
            });
            step(1, 2.0, &|| {
                println!("  asks to go on");
                let _ = ask.send(Ask::Toggle);
            });
            step(2, 3.0, &|| {
                println!("  asks for the next");
                let _ = ask.send(Ask::Next);
                show("Second song");
            });
            step(3, 4.0, &|| {
                println!("  the player stops");
                c.SetIsEnabled(false).unwrap();
            });
            step(4, 5.0, &|| {
                let _ = ask.send(Ask::End);
            });
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("  buttons that arrived: {:?} (0 play, 1 pause, 6 next)", pressed.lock().unwrap());
    }
}

#[cfg(test)]
mod browser {
    use super::*;
    /// Does what comes in line by line ("look", "play", "pause", "toggle", "stop", "press", "list") with everything that has the title in
    /// CM_TITLE, and says what became of it. For tests/leftover.mjs. It never touches anything that's called something else.
    #[test]
    #[ignore]
    fn by_hand() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let name = std::env::var("CM_TITLE").expect("a title");
        let m = Manager::RequestAsync().unwrap().join().unwrap();
        let title = |s: &Session| s.TryGetMediaPropertiesAsync().and_then(|o| o.join()).and_then(|p| p.Title()).map(|t| t.to_string());
        let find = || m.GetSessions().unwrap().into_iter().find(|s| title(s).is_ok_and(|t| t.contains(&name)));
        let how = |s: &Session| {
            let i = s.GetPlaybackInfo().unwrap();
            let c = i.Controls().unwrap();
            let t = s.GetTimelineProperties().unwrap();
            let secs = |d: windows::core::Result<windows::Foundation::TimeSpan>| d.map_or(-1.0, |d| d.Duration as f64 / 1e7);
            format!(
                "{:?}, at {:.1} of {:.1}, offers play {} pause {} toggle {} stop {}, current {}",
                i.PlaybackStatus().unwrap(),
                secs(t.Position()),
                secs(t.EndTime()),
                c.IsPlayEnabled().unwrap() as u8,
                c.IsPauseEnabled().unwrap() as u8,
                c.IsPlayPauseToggleEnabled().unwrap() as u8,
                c.IsStopEnabled().unwrap() as u8,
                m.GetCurrentSession().and_then(|c| title(&c)).is_ok_and(|t| t.contains(&name)) as u8
            )
        };
        // The listener of the app itself, only for this title.
        let (ask, asks) = mpsc::channel();
        let (me, only) = (ask.clone(), name.clone());
        std::thread::spawn(move || {
            let r = listen(
                me,
                asks,
                move |s| called(s).contains(&only),
                |h| match h {
                    Said::Now(None) => println!("  app: nothing"),
                    Said::Now(Some(h)) => println!("  app: {} {:.1} of {:.1}", if h.on { "PLAYS" } else { "paused" }, h.place(), h.secs),
                    Said::Gone(t, a) => println!("  app: {t} is gone in {a}"),
                    Said::Deaf(a) => println!("  app: {a} is deaf"),
                },
            );
            println!("  app: ended {r:?}");
        });
        for l in std::io::stdin().lines().map_while(|l| l.ok()) {
            let l = l.trim();
            if l == "app" {
                let _ = ask.send(Ask::Toggle);
                std::thread::sleep(Duration::from_millis(1500));
                println!("  windows, app: {}", find().map_or("gone".into(), |s| how(&s)));
                continue;
            }
            if l == "list" {
                println!("  windows: {} programs play or could", m.GetSessions().unwrap().into_iter().count());
                continue;
            }
            let Some(s) = find() else {
                println!("  windows, {l}: nothing with that title");
                continue;
            };
            let said = match l {
                "play" => s.TryPlayAsync().and_then(|o| o.join()),
                "pause" => s.TryPauseAsync().and_then(|o| o.join()),
                "toggle" => s.TryTogglePlayPauseAsync().and_then(|o| o.join()),
                "stop" => s.TryStopAsync().and_then(|o| o.join()),
                "press" => Ok(if plays(&s) { pause(None, &s, true) } else { go_on(None, &s) }),
                _ => Ok(true),
            };
            std::thread::sleep(Duration::from_millis(if l == "look" { 0 } else { 700 }));
            println!("  windows, {l}: {said:?}, {}", find().map_or("gone".into(), |s| how(&s)));
        }
    }
    /// Pauses a browser and lets it go on. It only touches something called "cm-test-tone", which tests/browser.sh plays: never what the
    /// owner listens to.
    #[test]
    #[ignore]
    fn pauses_a_browser() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let name = std::env::var("CM_TITLE").unwrap_or("cm-test-tone".into());
        let m = Manager::RequestAsync().unwrap().join().unwrap();
        let find = || {
            m.GetSessions().unwrap().into_iter().find(|s| {
                s.TryGetMediaPropertiesAsync().and_then(|o| o.join()).and_then(|p| p.Title()).is_ok_and(|t| t.to_string() == name)
            })
        };
        let mut found = None;
        for _ in 0..250 {
            found = find().filter(plays);
            if found.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        let s = found.unwrap_or_else(|| panic!("nothing called {name} plays"));
        let offers = |s: &Session| {
            let c = s.GetPlaybackInfo().unwrap().Controls().unwrap();
            format!("play {:?}, pause {:?}, toggle {:?}", c.IsPlayEnabled(), c.IsPauseEnabled(), c.IsPlayPauseToggleEnabled())
        };
        println!("while it plays it offers: {}", offers(&s));
        let long = |want: bool| {
            let t = std::time::Instant::now();
            while plays(&s) != want && t.elapsed().as_secs() < 3 {
                std::thread::sleep(Duration::from_millis(10));
            }
            (plays(&s) == want).then_some(t.elapsed().as_millis())
        };
        for go in 1..=3 {
            let t = std::time::Instant::now();
            pause(None, &s, true);
            println!("{go}: asked to pause, {} ms, plays: {}", t.elapsed().as_millis(), plays(&s));
            assert!(!plays(&s), "it still plays");
            if go == 1 {
                println!("while it's paused it offers: {}", offers(&s));
            }
            std::thread::sleep(Duration::from_millis(500));
            let t = std::time::Instant::now();
            go_on(None, &s);
            println!("{go}: asked to go on, {} ms, plays: {}", t.elapsed().as_millis(), plays(&s));
            assert!(plays(&s), "it doesn't go on");
            std::thread::sleep(Duration::from_millis(500));
        }
        let ok = s.TryTogglePlayPauseAsync().and_then(|o| o.join());
        println!("only 'the other way round': {ok:?}, paused after {:?} ms", long(false));
        std::thread::sleep(Duration::from_millis(900));
        println!("a moment later it plays: {}", plays(&s));
        if !plays(&s) {
            let ok = s.TryTogglePlayPauseAsync().and_then(|o| o.join());
            println!("and again: {ok:?}, plays after {:?} ms", long(true));
            std::thread::sleep(Duration::from_millis(900));
            println!("a moment later it plays: {}", plays(&s));
        }
    }
}
