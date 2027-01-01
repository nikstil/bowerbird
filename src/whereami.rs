//! Where was I: a game is noticed while it runs, however it was started. When it closes, one line about where you got to,
//! shown again the next time you start it.
use crate::{app::*, base::*, boxes::Form, gfx::*, pages::Body, sounds::Sound, ui::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::{Arc, Mutex, atomic::AtomicU32, atomic::Ordering::Relaxed},
    time::{Duration, Instant},
};

/// A session shorter than this isn't worth a line.
const WORTH: Duration = Duration::from_secs(150);

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Lines {
    /// By game: when, and what you wrote. The newest last.
    pub lines: BTreeMap<String, Vec<(i64, String)>>,
    /// Games that closed and haven't been asked about yet.
    pub pending: Vec<String>,
}
pub fn load(data: &Path) -> Lines {
    crate::base::kept_in(&data.join("where.json"))
}
/// Goes up with every change, so the page knows to look again.
static CHANGED: AtomicU32 = AtomicU32::new(0);
fn keep(data: &Path, l: &Lines) {
    CHANGED.fetch_add(1, Relaxed);
    let _ = crate::base::keep_in(&data.join("where.json"), l);
}
pub fn last_line(data: &Path, title: &str) -> Option<(i64, String)> {
    load(data).lines.get(title).and_then(|l| l.last().cloned())
}

/// Games you added yourself: the file, small letters, and what it's called.
pub static OWN: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());
static ENDED: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// Games that began (true) or closed, for your rules.
pub static EVENTS: Mutex<Vec<(bool, String)>> = Mutex::new(Vec::new());

/// The folder of a game in a path from one of the game shops: ("steamapps\common", "Hades").
pub fn folder_game(path: &str) -> Option<(&'static str, &str)> {
    let lower = path.to_ascii_lowercase();
    for shop in ["steamapps\\common\\", "riot games\\", "epic games\\", "xboxgames\\"] {
        let Some(at) = lower.find(shop) else { continue };
        let rest = &path[at + shop.len()..];
        let Some((dir, file)) = rest.split_once('\\') else { continue };
        let (d, f) = (dir.to_ascii_lowercase(), file.to_ascii_lowercase());
        // The shops' own programs, and helpers that aren't the game.
        if ["riot client", "launcher", "directxredist", "steam controller configs", "steamworks shared", "wallpaper_engine"]
            .contains(&d.as_str())
            || ["crashhandler", "crashreport", "redist", "setup", "install"].iter().any(|x| f.contains(x))
        {
            return None;
        }
        return Some((shop, dir));
    }
    None
}
/// What Steam calls the game in this folder.
fn steam_name(path: &str, dir: &str) -> Option<String> {
    let lower = path.to_ascii_lowercase();
    let at = lower.find("steamapps\\")?;
    let apps = &path[..at + "steamapps".len()];
    for e in std::fs::read_dir(apps).ok()?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
            continue;
        }
        let Ok(t) = std::fs::read_to_string(e.path()) else { continue };
        let field = |key: &str| {
            t.lines().find_map(|l| {
                let mut q = l.trim().split('"').filter(|s| !s.trim().is_empty());
                q.next()?.eq_ignore_ascii_case(key).then(|| q.next().unwrap_or("").to_string())
            })
        };
        if field("installdir").is_some_and(|d| d.eq_ignore_ascii_case(dir)) {
            return field("name").map(|n| n.replace(['™', '®'], "").split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    None
}
pub fn own_game(path: &str) -> bool {
    let lower = path.to_lowercase();
    OWN.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|o| o.0 == lower)
}
/// The game a running program's file belongs to.
pub fn game_of(path: &str) -> Option<String> {
    let lower = path.to_lowercase();
    if let Some(own) = OWN.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|o| o.0 == lower) {
        return Some(own.1.clone());
    }
    let (shop, dir) = folder_game(path)?;
    if shop.starts_with("steamapps") {
        return Some(steam_name(path, dir).unwrap_or_else(|| dir.to_string()));
    }
    Some(dir.to_string())
}

#[derive(Default)]
pub struct Watch {
    /// The programs already looked at, and which game each is.
    seen: HashMap<u32, Option<String>>,
    playing: BTreeMap<String, Instant>,
    /// What began and what closed at the last look, however short it was played.
    pub started: Vec<String>,
    pub closed: Vec<String>,
    looked: bool,
}
impl Watch {
    /// One look at what runs. Returns the games that have closed after being played a while.
    pub fn turn(&mut self, running: &[u32], name: impl Fn(u32) -> Option<String>, at: Instant) -> Vec<String> {
        self.seen.retain(|p, _| running.contains(p));
        for p in running {
            self.seen.entry(*p).or_insert_with(|| name(*p));
        }
        let now: Vec<&String> = self.seen.values().flatten().collect();
        self.started.clear();
        for g in &now {
            if !self.playing.contains_key(*g) {
                // What already ran when the app opened didn't just start.
                if self.looked {
                    self.started.push((*g).clone());
                }
                self.playing.insert((*g).clone(), at);
            }
        }
        let gone: Vec<String> = self.playing.keys().filter(|g| !now.contains(g)).cloned().collect();
        self.closed = gone.clone();
        self.looked = true;
        gone.into_iter().filter(|g| self.playing.remove(g).is_some_and(|since| at.duration_since(since) >= WORTH)).collect()
    }
}

/// The number of every program that runs. A list with their names would take Windows fifty times as long to write.
pub fn processes() -> Vec<u32> {
    let mut out = vec![0u32; 1024];
    loop {
        let (room, mut got) = (std::mem::size_of_val(&out[..]) as u32, 0);
        let good = unsafe { windows::Win32::System::ProcessStatus::EnumProcesses(out.as_mut_ptr(), room, &mut got) };
        if good.is_err() {
            return vec![];
        }
        if got < room {
            out.truncate(got as usize / 4);
            return out;
        }
        out.resize(out.len() * 2, 0);
    }
}

/// Looks every ten seconds for as long as the app runs.
pub fn watch(wake: Arc<dyn Fn() + Send + Sync>) {
    let _ = std::thread::Builder::new().name("games".into()).spawn(move || {
        let mut w = Watch::default();
        // Not while the app is still starting.
        std::thread::sleep(Duration::from_secs(4));
        loop {
            let gone = w.turn(&processes(), |p| crate::pc::path_of(p).and_then(|f| game_of(&f)), Instant::now());
            if !w.started.is_empty() || !w.closed.is_empty() {
                let mut e = EVENTS.lock().unwrap_or_else(|e| e.into_inner());
                e.extend(w.started.iter().map(|g| (true, g.clone())));
                e.extend(w.closed.iter().map(|g| (false, g.clone())));
                drop(e);
                wake();
            }
            if !gone.is_empty() {
                ENDED.lock().unwrap_or_else(|e| e.into_inner()).extend(gone);
                wake();
            }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}

impl App {
    /// The games you added yourself, so they're noticed too.
    pub fn own_games(&self) {
        let l = self.s.own.iter().filter(|o| o.kind == "game" && o.target.to_lowercase().ends_with(".exe"));
        *OWN.lock().unwrap_or_else(|e| e.into_inner()) = l.map(|o| (o.target.replace('/', "\\").to_lowercase(), o.title.clone())).collect();
    }
    /// A game closed: ask once you're back.
    pub fn tend_whereami(&mut self) {
        let ended: Vec<String> = std::mem::take(&mut *ENDED.lock().unwrap_or_else(|e| e.into_inner()));
        for g in ended {
            self.game_ended(&g);
        }
        if !self.in_front || !self.asking_where {
            return;
        }
        let mut l = load(&self.data);
        self.asking_where = false;
        let Some(title) = l.pending.pop() else { return };
        // Only the latest one is asked about.
        l.pending.clear();
        keep(&self.data, &l);
        if self.top_view().is_none() {
            self.ask_where(&title);
        } else {
            let t = title.clone();
            self.toasts.with("flag", format!("Where did you get to in {title}? Press to note it."), act(move |a| a.ask_where(&t)));
        }
    }
    pub fn game_ended(&mut self, title: &str) {
        let mut l = load(&self.data);
        l.pending.retain(|p| p != title);
        l.pending.push(title.to_string());
        keep(&self.data, &l);
        self.asking_where = true;
    }
    pub fn ask_where(&mut self, title: &str) {
        let game = title.to_string();
        let form = Form::new("where", &format!("Where did you get to in {title}?"), "Keep it")
            .icon("flag")
            .field("One line: the boss you're stuck on, what to do next", 1)
            .save(move |a, f| {
                let line = f.text(0).trim().to_string();
                if line.is_empty() {
                    return Err("Write a few words, or press Esc.".into());
                }
                let mut l = load(&a.data);
                l.lines.entry(game.clone()).or_default().push((a.now, line));
                keep(&a.data, &l);
                a.s.add("where");
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(form);
    }
    /// Starting a game: what you wrote last time.
    pub fn remind_where(&mut self, title: &str) {
        if let Some((_, line)) = last_line(&self.data, title) {
            self.toasts.with("flag", format!("Last time: {line}"), Act::None);
        }
    }
    pub fn open_whereami(&mut self) {
        self.s.add("where page");
        self.page(WherePage { body: Default::default(), list: None });
    }
}

pub struct WherePage {
    body: Body,
    /// The list as last read, and what it was read after.
    list: Option<((u32, usize), Vec<(String, Option<(i64, String)>)>)>,
}
const GAME: u32 = 100;

/// Games with a line first, the latest first, then the others.
fn listed(a: &App) -> Vec<(String, Option<(i64, String)>)> {
    let l = load(&a.data);
    let mut titles: Vec<String> = a.things.of(true).map(|t| t.title.clone()).collect();
    titles.extend(l.lines.keys().cloned());
    titles.sort_by_key(|t| t.to_lowercase());
    titles.dedup();
    let mut out: Vec<(String, Option<(i64, String)>)> =
        titles.into_iter().map(|t| (t.clone(), l.lines.get(&t).and_then(|x| x.last().cloned()))).collect();
    out.sort_by_key(|x| std::cmp::Reverse(x.1.as_ref().map_or(0, |y| y.0)));
    out
}

impl View for WherePage {
    fn name(&self) -> &'static str {
        "whereami"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Write a line"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        crate::pages::page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let key = (CHANGED.load(Relaxed), a.things.of(true).count());
        if self.list.as_ref().is_none_or(|l| l.0 != key) {
            self.list = Some((key, listed(a)));
        }
        let list = self.list.as_ref().map(|l| l.1.clone()).unwrap_or_default();
        let y = a.page_head("Where was I", "", vec![]);
        let wide = (w - edge * 2.0).min(a.m(1000.0, 1600.0));
        if list.is_empty() {
            a.g.text(
                "No games yet. Once you have some, close one and you'll be asked where you got to.",
                edge,
                y,
                font(a.m(15.0, 20.0)).lines(3),
                wide,
                QUIET,
            );
            a.draw_hints(&self.hints(a));
            return;
        }
        a.ui.fallback = id(("where", 0usize));
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let start = y - at;
        let mut ly = start;
        let high = a.m(68.0, 92.0);
        for (i, (title, line)) in list.iter().enumerate() {
            let b = r(edge, ly, wide, high);
            let key = id(("where", i));
            a.ui.row = 5 + i as u32;
            a.ui.put(&a.g, key, b, Act::Tell(GAME + i as u32));
            self.body.at(key, ly - start, ly - start + high);
            if b.bottom() > y - 40.0 * u && b.y < h {
                a.g.block(b, 14.0 * u, white(if a.ui.lit(key) { 0.14 } else { 0.07 }));
                a.g.text(title, b.x + 20.0 * u, b.y + high * 0.14, font(a.m(15.0, 20.0)).weight(700), wide - 40.0 * u, white(1.0));
                let (said, c) = match line {
                    Some((when, l)) => {
                        let (_, m, d) = civil(*when);
                        (format!("{l}  ·  {d} {}", MONTHS[m as usize - 1]), accent(1.0))
                    }
                    None => ("Nothing noted yet".to_string(), white(0.5)),
                };
                a.g.text(&said, b.x + 20.0 * u, b.y + high * 0.56, font(a.m(12.5, 16.0)), wide - 40.0 * u, c);
                a.ring(key, b, 14.0 * u);
            }
            ly += high + 10.0 * u;
        }
        self.body.scroll.step(&mut a.ui, ly - start + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= GAME {
            if let Some((title, _)) = listed(a).get((n - GAME) as usize) {
                a.ask_where(title);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn games_are_told_from_their_folders() {
        assert_eq!(folder_game("D:\\SteamLibrary\\steamapps\\common\\Hades\\x64\\Hades.exe"), Some(("steamapps\\common\\", "Hades")));
        assert_eq!(folder_game("C:\\Riot Games\\VALORANT\\live\\VALORANT.exe"), Some(("riot games\\", "VALORANT")));
        assert_eq!(folder_game("C:\\Riot Games\\Riot Client\\RiotClientServices.exe"), None);
        assert_eq!(folder_game("C:\\Program Files\\Epic Games\\Launcher\\Portal\\EpicGamesLauncher.exe"), None);
        assert_eq!(folder_game("C:\\x\\steamapps\\common\\Game\\UnityCrashHandler64.exe"), None);
        assert_eq!(folder_game("C:\\Program Files\\Mozilla Firefox\\firefox.exe"), None);
    }
    #[test]
    fn a_game_that_closes_after_a_while_is_asked_about() {
        let mut w = Watch::default();
        let name = |p: u32| (p == 7).then(|| "Hades".to_string());
        let t = Instant::now();
        assert!(w.turn(&[1, 7], name, t).is_empty());
        assert!(w.turn(&[1, 7], name, t + Duration::from_secs(600)).is_empty());
        assert_eq!(w.turn(&[1], name, t + Duration::from_secs(610)), ["Hades"]);
        // A quick look in and out isn't.
        assert!(w.turn(&[7], name, t + Duration::from_secs(700)).is_empty());
        assert!(w.turn(&[], name, t + Duration::from_secs(720)).is_empty());
    }
    #[test]
    fn running_programs_are_listed() {
        assert!(processes().contains(&std::process::id()));
    }
}
