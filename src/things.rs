//! Everything that isn't a note: your games, programs, websites, folders and files, each as a tile.
use crate::{
    app::*,
    base::*,
    cups::Cups,
    home::*,
    pics::*,
    store::Own,
    ui::*,
    vault::{ext, folder_of, is_picture, last, site_of, stem, type_name},
    win,
};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Game,
    Program,
    /// A website on the internet.
    Site,
    /// Web pages on this computer.
    Page,
    Folder,
    File,
}
impl Sort {
    pub fn section(self) -> &'static str {
        if self == Sort::Game { "Games" } else { "Apps" }
    }
    pub fn label(self) -> &'static str {
        match self {
            Sort::Game => "Game",
            Sort::Program => "Program",
            Sort::Site | Sort::Page => "Website",
            Sort::Folder => "Folder",
            Sort::File => "File",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Sort::Game => "gamepad-2",
            Sort::Program => "app-window",
            Sort::Site => "globe",
            Sort::Page => "graduation-cap",
            Sort::Folder => "folder",
            Sort::File => "file",
        }
    }
    pub fn is_game(self) -> bool {
        self == Sort::Game
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub id: String,
    pub title: String,
    pub sort: Sort,
    pub target: String,
    pub args: String,
    pub art: Src,
    pub cover: Option<Src>,
    pub hero: Option<Src>,
    pub logo: Option<Src>,
    pub face: Option<Src>,
    pub played: i64,
    /// Minutes.
    pub time: i64,
    /// Minutes in the last two weeks, if Steam says so.
    pub lately: i64,
    pub about: String,
    pub folder: PathBuf,
    pub own: bool,
    pub waiting: bool,
}
impl Thing {
    /// When you last played it, or used it if it's not a game.
    pub fn when(&self, now: i64) -> String {
        format!("{} {}", if self.sort.is_game() { "Played" } else { "Used" }, time_ago(self.played, now))
    }
}
#[derive(Default)]
pub struct Things {
    pub games: Vec<Rc<Thing>>,
    pub apps: Vec<Rc<Thing>>,
    pub own: Vec<Rc<Thing>>,
    /// Websites that play music and films.
    pub players: Vec<Rc<Thing>>,
    /// Everything in the Start menu, for the search.
    pub programs: Vec<(String, String)>,
    pub ready: bool,
}
impl Things {
    pub fn all(&self) -> impl Iterator<Item = &Rc<Thing>> {
        self.games.iter().chain(&self.own).chain(&self.apps).chain(&self.players)
    }
    pub fn find(&self, id: &str) -> Option<&Rc<Thing>> {
        self.all().find(|t| t.id == id)
    }
    /// What belongs in Games, or in Apps: what you added yourself, and what was found.
    pub fn of(&self, games: bool) -> impl Iterator<Item = &Rc<Thing>> {
        self.own.iter().filter(move |t| t.sort.is_game() == games).chain(if games { &self.games } else { &self.apps })
    }
    pub fn site(&self) -> Option<&Rc<Thing>> {
        self.own.iter().find(|t| t.sort == Sort::Page)
    }
}
/// What was found on this computer. Made on another thread.
#[derive(Default)]
pub struct Found {
    pub games: Vec<Thing>,
    pub apps: Vec<Thing>,
    pub programs: Vec<(String, String)>,
}

/// What's in the folder of a tile, and whether it's gone.
#[derive(Default, Clone, PartialEq)]
pub struct Inside {
    pub gone: bool,
    pub files: Vec<(PathBuf, i64)>,
    /// What there is to earn in a game.
    pub cups: Option<Arc<Cups>>,
}
pub struct Peeks {
    seen: HashMap<String, (f64, Rc<Inside>)>,
    /// Still being read: a drive that's far away can take its time.
    busy: std::collections::HashSet<String>,
    door: (mpsc::Sender<(String, Inside)>, mpsc::Receiver<(String, Inside)>),
    /// The tile you started last, and when you'd used it before that.
    tried: Option<(String, Option<(usize, i64)>)>,
}
impl Peeks {
    /// What there is to earn in a game, if it has been read already.
    pub fn cups(&self, id: &str) -> Option<Arc<Cups>> {
        self.seen.get(id)?.1.cups.clone()
    }
}
impl Default for Peeks {
    fn default() -> Peeks {
        Peeks { seen: HashMap::new(), busy: Default::default(), door: mpsc::channel(), tried: None }
    }
}
/// Looks into the folder of a tile: the latest files, or your screenshots of a game. old is what was seen before.
fn inside(t: &Thing, old: &Inside) -> Inside {
    let newest = |ok: &dyn Fn(&str) -> bool| {
        let mut l: Vec<(PathBuf, i64)> = fs::read_dir(&t.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                if n.starts_with('.') || n == "desktop.ini" || n == "thumbs.db" || !ok(&n) {
                    return None;
                }
                let m = e.metadata().ok().filter(|m| m.is_file())?;
                let time = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
                Some((e.path(), time))
            })
            .collect();
        l.sort_by_key(|p| std::cmp::Reverse(p.1));
        l.truncate(12);
        l
    };
    let files = match t.sort {
        Sort::Folder => newest(&|_| true),
        Sort::Game => newest(&|n| n.ends_with(".jpg") || n.ends_with(".png")),
        Sort::Program if t.title.starts_with("Blender") => blender_files(t.title.trim_start_matches("Blender").trim())
            .into_iter()
            .map(|p| {
                let time = time_of(&p);
                (p, time)
            })
            .collect(),
        _ => vec![],
    };
    // <Steam>/userdata/<you>/760/remote/<game>/screenshots
    let cups = t.id.strip_prefix("steam:").and_then(|game| {
        let you = t.folder.ancestors().nth(4)?;
        crate::cups::read(you.parent()?.parent()?, &you.file_name()?.to_string_lossy(), game, old.cups.as_ref())
    });
    Inside { gone: matches!(t.sort, Sort::Folder | Sort::File | Sort::Page) && !Path::new(&t.target).exists(), files, cups }
}
pub fn time_of(p: &Path) -> i64 {
    fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs() as i64)
}
fn file(p: PathBuf) -> Option<Src> {
    p.is_file().then(|| {
        let t = time_of(&p);
        Src::File(p, t)
    })
}
pub fn thing(id: String, title: String, sort: Sort, target: String) -> Thing {
    Thing {
        art: Src::Paint("aurora", title.clone(), None),
        id,
        title,
        sort,
        target,
        args: String::new(),
        cover: None,
        hero: None,
        logo: None,
        face: None,
        played: 0,
        time: 0,
        lately: 0,
        about: String::new(),
        folder: PathBuf::new(),
        own: false,
        waiting: false,
    }
}
/// The values in one of Steam's own files: each with the names of the groups it's in.
fn values(text: &str, mut each: impl FnMut(&[String], &str, &str)) {
    let mut path: Vec<String> = vec![];
    let mut before = String::new();
    for l in text.lines() {
        let l = l.trim();
        if l == "{" {
            path.push(std::mem::take(&mut before));
        } else if l == "}" {
            path.pop();
        } else {
            let p: Vec<&str> = l.split('"').collect();
            if p.len() >= 5 {
                each(&path, p[1], &p[3].replace("\\\\", "\\"));
            } else if p.len() >= 3 {
                before = p[1].into();
            }
        }
    }
}
const TOOLS: [&str; 5] = ["431960", "993090", "365670", "250820", "1905180"];
/// Where Steam is, wherever you installed it.
pub fn steam_root() -> Option<PathBuf> {
    win::registry(true, "Software\\Valve\\Steam", "SteamPath").map(|p| PathBuf::from(p.replace('/', "\\"))).filter(|p| p.is_dir())
}
fn steam() -> Vec<Thing> {
    steam_root().map_or(vec![], |root| steam_in(&root))
}
/// The games of the Steam in this folder.
pub fn steam_in(root: &Path) -> Vec<Thing> {
    let mut folders = vec![root.to_path_buf()];
    let mut time: HashMap<String, i64> = HashMap::new();
    let mut lately: HashMap<String, i64> = HashMap::new();
    let mut shots = PathBuf::new();
    if let Ok(t) = fs::read_to_string(root.join("steamapps\\libraryfolders.vdf")) {
        values(&t, |_, k, v| {
            if k == "path" {
                let p = PathBuf::from(v);
                if !folders.iter().any(|f| f.to_string_lossy().eq_ignore_ascii_case(v)) {
                    folders.push(p);
                }
            }
        });
    }
    let user = fs::read_dir(root.join("userdata"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .max_by_key(|p| time_of(&p.join("config\\localconfig.vdf")));
    if let Some(u) = user {
        shots = u.join("760\\remote");
        if let Ok(t) = fs::read(u.join("config\\localconfig.vdf")) {
            values(&String::from_utf8_lossy(&t), |p, k, v| {
                let into = match k {
                    "Playtime" => &mut time,
                    "Playtime2wks" => &mut lately,
                    _ => return,
                };
                if let Some(id) = p.last() {
                    into.insert(id.clone(), v.parse().unwrap_or(0));
                }
            });
        }
    }
    let mut out = vec![];
    for f in folders {
        for e in fs::read_dir(f.join("steamapps")).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !name.starts_with("appmanifest_") || !name.ends_with(".acf") {
                continue;
            }
            let Ok(t) = fs::read_to_string(e.path()) else { continue };
            let mut v: HashMap<String, String> = HashMap::new();
            values(&t, |p, k, x| {
                if p.len() == 1 {
                    v.insert(k.to_lowercase(), x.into());
                }
            });
            let (Some(id), Some(name)) = (v.get("appid").cloned(), v.get("name").cloned()) else { continue };
            if ["228980", "480"].contains(&id.as_str())
                || ["Redistributable", "Proton ", "Steam Linux Runtime", "Dedicated Server"].iter().any(|x| name.contains(x))
            {
                continue;
            }
            let state: u32 = v.get("stateflags").and_then(|s| s.parse().ok()).unwrap_or(4);
            if state & 4 == 0 {
                continue;
            }
            let title: String = name.replace(['™', '®'], "").split_whitespace().collect::<Vec<_>>().join(" ");
            let mut g = thing(
                format!("steam:{id}"),
                title,
                if TOOLS.contains(&id.as_str()) { Sort::Program } else { Sort::Game },
                format!("steam://rungameid/{id}"),
            );
            let cache = root.join("appcache\\librarycache").join(&id);
            let mut places = vec![cache.clone()];
            let mut subs: Vec<PathBuf> =
                fs::read_dir(&cache).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
            subs.sort_by_key(|p| std::cmp::Reverse(time_of(p)));
            places.extend(subs);
            let find = |names: &[&str]| names.iter().flat_map(|n| places.iter().map(move |p| p.join(n))).find_map(file);
            g.cover = find(&["library_600x900_2x.jpg", "library_capsule.jpg", "library_600x900.jpg", "library_header.jpg", "header.jpg"]);
            g.hero = find(&["library_hero.jpg", "library_header.jpg", "header.jpg"]);
            g.logo = find(&["logo.png"]);
            g.played = v.get("lastplayed").and_then(|s| s.parse::<i64>().ok()).filter(|t| *t > 0).map_or(0, |t| t + offset());
            g.time = time.get(&id).copied().unwrap_or(0);
            g.lately = lately.get(&id).copied().unwrap_or(0);
            g.waiting = state & 2 != 0;
            g.folder = shots.join(&id).join("screenshots");
            if g.cover.is_none() {
                g.art = Src::Paint("lights", g.title.clone(), None);
            }
            out.push(g);
        }
    }
    out
}
fn gog() -> Vec<Thing> {
    let mut out = vec![];
    let pictures = PathBuf::from("C:\\ProgramData\\GOG.com\\Galaxy\\webcache");
    let users: Vec<PathBuf> =
        fs::read_dir(pictures).into_iter().flatten().flatten().map(|e| e.path().join("gog")).filter(|p| p.is_dir()).collect();
    let client = win::registry(false, "SOFTWARE\\WOW6432Node\\GOG.com\\GalaxyClient\\paths", "client")
        .map(|p| format!("{p}\\GalaxyClient.exe"))
        .unwrap_or("C:\\Program Files (x86)\\GOG Galaxy\\GalaxyClient.exe".into());
    for id in win::registry_keys("SOFTWARE\\WOW6432Node\\GOG.com\\Games") {
        let at = format!("SOFTWARE\\WOW6432Node\\GOG.com\\Games\\{id}");
        let of = |n: &str| win::registry(false, &at, n).unwrap_or_default();
        let (name, path) = (of("gameName"), of("path"));
        if name.is_empty() || !of("dependsOn").is_empty() || !Path::new(&path).is_dir() {
            continue;
        }
        let mut g = thing(format!("gog:{id}"), name, Sort::Game, client.clone());
        g.args = format!("/command=runGame /gameId={id} /path=\"{path}\"");
        if !Path::new(&client).is_file() {
            g.target = of("launchCommand");
            g.args = of("launchParam");
        }
        let all: Vec<PathBuf> =
            users.iter().flat_map(|u| fs::read_dir(u.join(&id)).into_iter().flatten().flatten().map(|e| e.path())).collect();
        let find = |part: &str| all.iter().find(|p| p.to_string_lossy().contains(part)).cloned().and_then(file);
        g.cover = find("_glx_vertical_cover");
        g.hero = find("_glx_bg");
        if g.cover.is_none() {
            icon(&mut g, format!("{path}\\goggame-{id}.ico"));
        }
        out.push(g);
    }
    out
}
fn epic() -> Vec<Thing> {
    fs::read_dir("C:\\ProgramData\\Epic\\EpicGamesLauncher\\Data\\Manifests")
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "item"))
        .filter_map(|e| {
            let j: serde_json::Value = serde_json::from_slice(&fs::read(e.path()).ok()?).ok()?;
            let s = |k: &str| j[k].as_str().unwrap_or("").to_string();
            if !j["bIsApplication"].as_bool().unwrap_or(false) || s("AppName") != s("MainGameAppName") {
                return None;
            }
            let mut g = thing(
                format!("epic:{}", s("AppName")),
                s("DisplayName"),
                Sort::Game,
                format!(
                    "com.epicgames.launcher://apps/{}%3A{}%3A{}?action=launch&silent=true",
                    s("CatalogNamespace"),
                    s("CatalogItemId"),
                    s("AppName")
                ),
            );
            icon(&mut g, format!("{}\\{}", s("InstallLocation"), s("LaunchExecutable")).replace('/', "\\"));
            Some(g)
        })
        .collect()
}
/// A tile without a cover: its own icon in front of a glow in the icon's colours.
fn icon(t: &mut Thing, of: String) {
    let p = PathBuf::from(of);
    t.art = Src::Aura(p.clone(), t.title.clone());
    t.face = Some(Src::Shell(p));
}
/// Games that only the Start menu knows.
const GAMES: [&str; 14] = [
    "VALORANT",
    "osu!",
    "Minecraft Launcher",
    "Prism Launcher",
    "League of Legends",
    "Roblox Player",
    "Fortnite",
    "Genshin Impact",
    "Overwatch",
    "Rocket League",
    "Battle.net",
    "Xbox",
    "Teamfight Tactics",
    "Honkai: Star Rail",
];
/// Programs that get a tile by themselves, if you have them. The rest is one search away.
const PROGRAMS: [&str; 26] = [
    "Blender",
    "Adobe Photoshop",
    "Adobe Illustrator",
    "Adobe InDesign",
    "Figma",
    "Adobe After Effects",
    "Adobe Premiere",
    "Adobe Lightroom",
    "Maxon Cinema 4D",
    "CLIP STUDIO",
    "PureRef",
    "Krita",
    "Affinity",
    "ZBrush",
    "Adobe Substance 3D Painter",
    "DaVinci Resolve",
    "OBS Studio",
    "Spotify",
    "Discord",
    "Firefox",
    "Visual Studio Code",
    "Audacity",
    "VLC media player",
    "Word",
    "PowerPoint",
    "Obsidian",
];
fn nice(name: &str) -> String {
    let n = name.trim_start_matches("Adobe ").trim_start_matches("Maxon ").replace(" (Beta)", "");
    let n = n.trim();
    let n = n.rsplit_once(' ').filter(|(_, y)| y.len() == 4 && y.starts_with("20")).map_or(n, |x| x.0);
    match n {
        "CLIP STUDIO" => "Clip Studio".into(),
        "VLC media player" => "VLC".into(),
        n => n.into(),
    }
}

/// Looks through this computer for games and programs. Takes a moment, so not on the main thread.
pub fn look() -> Found {
    let mut f = Found { games: steam(), ..Default::default() };
    f.games.extend(gog());
    f.games.extend(epic());
    let mut programs = win::programs();
    programs.retain(|p| {
        !p.0.to_lowercase().starts_with("uninstall")
            && !p.1.contains("AppsFolder\\http")
            && !p.0.contains("Documentation")
            && !p.0.contains(" - reset ")
    });
    programs.sort_by_key(|p| p.0.to_lowercase());
    for g in GAMES {
        if let Some(p) = programs.iter().find(|p| p.0 == g)
            && !f.games.iter().any(|x| x.title.eq_ignore_ascii_case(g))
        {
            let mut t = thing(format!("app:{}", p.1), g.replace(" Launcher", ""), Sort::Game, p.1.clone());
            icon(&mut t, p.1.clone());
            f.games.push(t);
        }
    }
    let (tools, games): (Vec<Thing>, Vec<Thing>) = f.games.into_iter().partition(|g| g.sort != Sort::Game);
    f.games = games;
    for name in PROGRAMS {
        let mut hits: Vec<&(String, String)> = programs
            .iter()
            .filter(|p| {
                p.0 == name
                    || (p.0.starts_with(name)
                        && p.0[name.len()..].trim_start_matches(" Pro").trim().chars().all(|c| c.is_ascii_digit() || c == '.'))
                    || p.0.starts_with(name) && p.0.contains("(Beta)")
            })
            .collect();
        if hits.iter().any(|h| !h.0.contains("(Beta)")) {
            hits.retain(|h| !h.0.contains("(Beta)"));
        }
        hits.sort_by(|a, b| natural(&b.0, &a.0));
        for p in hits.into_iter().take(if name == "Blender" { 3 } else { 1 }) {
            let mut t = thing(format!("app:{}", p.1), nice(&p.0), Sort::Program, p.1.clone());
            icon(&mut t, p.1.clone());
            if nice(&p.0) != p.0 {
                t.about = p.0.clone();
            }
            f.apps.push(t);
        }
    }
    f.apps.extend(tools);
    f.programs = programs;
    f
}
/// The files you had open last in Blender, the latest first.
pub fn blender_files(version: &str) -> Vec<PathBuf> {
    let root = win::env_path("APPDATA", "Blender Foundation\\Blender");
    let mut all: Vec<PathBuf> = fs::read_dir(&root).into_iter().flatten().flatten().map(|e| e.path()).collect();
    all.sort_by(|a, b| {
        let own = |p: &PathBuf| !p.ends_with(version);
        own(a).cmp(&own(b)).then(natural(&b.to_string_lossy(), &a.to_string_lossy()))
    });
    let mut out: Vec<PathBuf> = vec![];
    for f in all {
        for l in fs::read_to_string(f.join("config\\recent-files.txt")).unwrap_or_default().lines() {
            let p = PathBuf::from(l.trim());
            if p.is_file() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out.truncate(12);
    out
}

/// "fonts.google.com" is Google Fonts, "www.behance.net" is Behance.
fn site_name(s: &str) -> String {
    let p: Vec<&str> = s.split('.').collect();
    let n = p.len();
    let at = if n > 2 && p[n - 1].len() == 2 && p[n - 2].len() <= 3 {
        n - 3
    } else if n > 1 {
        n - 2
    } else {
        0
    };
    let part = p.get(at.wrapping_sub(1)).filter(|x| {
        x.len() > 3
            && x.chars().all(|c| c.is_ascii_alphabetic())
            && !["apps", "home", "open", "login", "account", "accounts", "store", "shop", "mobile", "beta", "about", "portal"].contains(x)
    });
    match part {
        Some(x) => format!("{} {}", capital(p[at]), capital(x)),
        None => capital(p[at]),
    }
}
/// What kind of tile an address or a path becomes.
pub fn own_of(target: &str, now: i64) -> Option<Own> {
    let t = target.trim().trim_matches('"');
    let p = Path::new(t);
    let made = |target: &str, title: String, kind: &str| {
        Some(Own { target: target.into(), title, kind: kind.into(), added: now, ..Default::default() })
    };
    let low = t.to_lowercase();
    if low.starts_with("http://") || low.starts_with("https://") || (low.starts_with("www.") && !low.contains(' ')) {
        let url = if low.starts_with("www.") { format!("https://{t}") } else { t.into() };
        let s = site_of(&url);
        return made(&url, site_name(&s), "site");
    }
    if low.contains("://") && !low.contains(' ') {
        return made(
            t,
            capital(low.split("://").next()?),
            if low.starts_with("steam:") || low.contains("epicgames") { "game" } else { "program" },
        );
    }
    if low.ends_with(".url") {
        let text = fs::read_to_string(p).ok()?;
        let url = text.lines().find_map(|l| l.strip_prefix("URL="))?.trim().to_string();
        let mut o = own_of(&url, now)?;
        o.title = stem(t).into();
        if let Some(i) = text.lines().find_map(|l| l.strip_prefix("IconFile=")) {
            o.picture = i.trim().into();
        }
        return Some(o);
    }
    if low.ends_with(".lnk") {
        let title = stem(t).trim_end_matches(" - Shortcut").to_string();
        return match win::shortcut(t) {
            Some((to, args)) if Path::new(&to).exists() => {
                let mut o = own_of(&to, now)?;
                o.title = title;
                o.args = args;
                Some(o)
            }
            _ => made(t, title, "program"),
        };
    }
    if p.is_dir() {
        let i = p.join("index.html");
        return if i.is_file() { made(&i.to_string_lossy(), last(t).into(), "page") } else { made(t, last(t).into(), "folder") };
    }
    if !p.is_file() {
        return None;
    }
    match ext(t).as_str() {
        "exe" | "bat" | "cmd" | "msc" => made(t, capital(stem(t)), "program"),
        "html" | "htm" => {
            made(t, if stem(t) == "index" { last(folder_of(&t.replace('\\', "/"))).into() } else { capital(stem(t)) }, "page")
        }
        _ => made(t, stem(t).into(), "file"),
    }
}
/// Finds the pictures for a tile of your own.
pub fn own_thing(o: &Own, now: i64, data: &Path) -> Thing {
    let sort = match o.kind.as_str() {
        "game" => Sort::Game,
        "site" => Sort::Site,
        "page" => Sort::Page,
        "folder" => Sort::Folder,
        "file" => Sort::File,
        _ => Sort::Program,
    };
    let mut t = thing(format!("own:{}", o.target), o.title.clone(), sort, o.target.clone());
    t.args = o.args.clone();
    t.own = true;
    let p = Path::new(&o.target);
    match sort {
        Sort::Program | Sort::Game => {
            icon(&mut t, if !o.picture.is_empty() && !is_picture(&o.picture) { o.picture.clone() } else { o.target.clone() })
        }
        Sort::Site => {
            t.art = Src::Paint("trails", site_of(&o.target), None);
            t.about = site_of(&o.target);
            let p = crate::web::icon_file(data, &o.target);
            if let Ok(m) = fs::metadata(&p) {
                let time = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
                t.art = Src::Aura(p.clone(), o.title.clone());
                t.face = Some(Src::File(p, time));
            }
        }
        Sort::Page => {
            // web pages of your own: a picture from them, another one each day
            t.art = Src::Paint("aurora", o.title.clone(), Some(7));
            let folder = p.parent().unwrap_or(p);
            t.folder = folder.into();
            let mut all: Vec<(PathBuf, u64)> = vec![];
            let mut todo = if win::far(folder) { vec![] } else { vec![(folder.to_path_buf(), 0)] };
            while let Some((f, deep)) = todo.pop() {
                for e in fs::read_dir(f).into_iter().flatten().flatten() {
                    let (p, n) = (e.path(), e.file_name().to_string_lossy().to_lowercase());
                    let Ok(m) = e.metadata() else { continue };
                    if n.starts_with('.') || n == "og.png" {
                        continue;
                    }
                    if m.is_dir() {
                        if deep < 2 && n != "th" {
                            todo.push((p, deep + 1));
                        }
                    } else if n.ends_with(".jpg") || n.ends_with(".jpeg") || n.ends_with(".webp") {
                        all.push((p, m.len()));
                    }
                }
            }
            all.sort_by_key(|f| std::cmp::Reverse(f.1));
            all.truncate(40);
            // The largest ones.
            all.sort();
            if !all.is_empty() {
                let i = (now.div_euclid(DAY) * 7919).rem_euclid(all.len() as i64) as usize;
                t.hero = file(all[i].0.clone());
                t.cover = t.hero.clone();
            }
        }
        Sort::Folder => {
            t.art = Src::Paint("contours", o.title.clone(), None);
            t.folder = p.into();
        }
        Sort::File => {
            if is_picture(&o.target) && !win::far(p) {
                t.cover = file(p.into());
            } else {
                t.cover = Some(Src::Thumb(p.into()));
            }
            t.about = type_name(&ext(&o.target));
        }
    }
    if is_picture(&o.picture) {
        t.cover = file(PathBuf::from(&o.picture));
        t.hero = t.cover.clone();
    }
    t
}

impl App {
    /// Takes in what was found on this computer.
    pub fn found(&mut self, f: Found) {
        let (own, players) = (self.things.own.clone(), self.things.players.clone());
        self.things = Rc::new(Things {
            players,
            games: f.games.into_iter().map(Rc::new).collect(),
            apps: f.apps.into_iter().map(Rc::new).collect(),
            own,
            programs: f.programs,
            ready: true,
        });
        self.dress_up();
        self.renew_home();
    }
    /// Your own pictures and names for games and programs.
    fn dress_up(&mut self) {
        let mut t = std::mem::take(&mut self.things);
        let all = Rc::get_mut(&mut t);
        let Some(all) = all else { return };
        for x in all.games.iter_mut().chain(&mut all.apps).chain(&mut all.own) {
            if let Some(c) = self.s.covers.get(&x.id)
                && let Some(f) = file(self.picture_path(c))
            {
                let y = Rc::make_mut(x);
                y.cover = Some(f.clone());
                y.hero = Some(f);
                y.logo = None;
            }
        }
        self.things = t;
    }
    /// Looks for games and programs again, in the background.
    pub fn look_again(&mut self) {
        self.renew_own();
        self.asks.push("look");
        let t = &self.things;
        self.things = Rc::new(Things {
            games: t.games.clone(),
            apps: t.apps.clone(),
            programs: t.programs.clone(),
            ready: t.ready,
            own: t.own.clone(),
            players: t.players.clone(),
        });
        self.dress_up();
        self.renew_home();
    }
    /// A picture is either in the vault or somewhere else on this computer.
    pub fn picture_path(&self, p: &str) -> PathBuf {
        let q = PathBuf::from(p);
        if q.is_absolute() { q } else { self.v.full(p) }
    }
    /// Reads your own tiles again.
    pub fn renew_own(&mut self) {
        let own: Vec<Rc<Thing>> = self.s.own.iter().map(|o| Rc::new(own_thing(o, self.now, &self.data))).collect();
        let t = &self.things;
        self.things = Rc::new(Things {
            games: t.games.clone(),
            apps: t.apps.clone(),
            programs: t.programs.clone(),
            ready: t.ready,
            own,
            players: crate::player::players(self.now, &self.data),
        });
        self.dress_up();
    }

    /// Reads the folder of a tile on the side, because a drive can be asleep or far away. It's nearly always there before you notice.
    pub fn peek(&mut self, t: &Rc<Thing>) -> Rc<Inside> {
        let old = self.peeks.seen.get(&t.id).cloned();
        if let Some((at, i)) = &old
            && self.t - at < 2.0
        {
            return i.clone();
        }
        let old = old.map_or_else(Rc::default, |o| o.1);
        self.peeks.seen.insert(t.id.clone(), (self.t, old.clone()));
        if !self.peeks.busy.insert(t.id.clone()) {
            return old;
        }
        let (door, wake, x, was) = (self.peeks.door.0.clone(), self.wake.clone(), (**t).clone(), (*old).clone());
        std::thread::spawn(move || {
            let i = inside(&x, &was);
            let _ = door.send((x.id, i));
            wake();
        });
        let end = Instant::now() + Duration::from_millis(if self.testing { 3000 } else { 6 });
        while let Some(left) = end.checked_duration_since(Instant::now())
            && let Ok((k, i)) = self.peeks.door.1.recv_timeout(left)
        {
            let i = Rc::new(i);
            let mine = k == t.id;
            self.peeks.busy.remove(&k);
            self.compare_cups(&k, &i);
            self.peeks.seen.insert(k, (self.t, i.clone()));
            if mine {
                return i;
            }
        }
        old
    }
    /// Something was earned since the last look.
    fn compare_cups(&mut self, k: &str, i: &Inside) {
        if let (Some(was), Some(is)) = (self.peeks.cups(k), &i.cups)
            && is.earned() > was.earned()
        {
            self.new_cups(k, &was, is);
        }
    }
    /// Reads what you've earned in all your games, one after the other, on a thread of its own.
    pub fn read_all_cups(&mut self) {
        let mut l: Vec<(Thing, Inside)> = vec![];
        for t in self.things.of(true).filter(|t| t.id.starts_with("steam:")) {
            if self.peeks.busy.insert(t.id.clone()) {
                l.push(((**t).clone(), self.peeks.seen.get(&t.id).map_or_else(Inside::default, |o| (*o.1).clone())));
            }
        }
        let (door, wake) = (self.peeks.door.0.clone(), self.wake.clone());
        std::thread::spawn(move || {
            for (t, was) in l {
                let i = inside(&t, &was);
                let _ = door.send((t.id, i));
                wake();
            }
        });
    }
    /// Takes in what took longer.
    pub fn peeked(&mut self) {
        let mut new = false;
        while let Ok((k, i)) = self.peeks.door.1.try_recv() {
            let i = Rc::new(i);
            self.peeks.busy.remove(&k);
            self.compare_cups(&k, &i);
            if self.peeks.seen.insert(k, (self.t, i.clone())).is_none_or(|o| o.1 != i) {
                new = true;
            }
        }
        if new {
            self.renew_info();
            self.with_view::<crate::pages::TrophyPage, _>(|v, a| v.games_changed(a));
        }
        let l = self.os.failed.lock().map(|mut l| std::mem::take(&mut *l)).unwrap_or_default();
        if !l.is_empty() {
            self.menu_back();
            if let Some((id_, was)) = self.peeks.tried.take()
                && l.iter().any(|t| t.is_empty() || self.things.find(&id_).is_some_and(|x| x.target == *t))
            {
                // it never opened, so it doesn't count as used
                self.s.opened.retain(|o| o.0 != id_);
                if let Some((n, at)) = was {
                    let n = n.min(self.s.opened.len());
                    self.s.opened.insert(n, (id_, at));
                }
                self.s.dirty = true;
                self.renew_home();
            }
        }
        // An empty one: you said no.
        for t in l.into_iter().filter(|t| !t.is_empty()) {
            let name = self
                .things
                .all()
                .find(|x| x.target == t)
                .map_or_else(|| if t.contains("://") { site_of(&t) } else { last(&t).to_string() }, |x| x.title.clone());
            self.sound(crate::sounds::Sound::Problem);
            self.toasts.hurry(self.t);
            self.toasts.problem(format!("{name} couldn't be opened."));
        }
    }
    pub fn thing_info(&mut self, t: &Rc<Thing>, info: &mut Info) {
        let mut meta = vec![t.sort.label().to_string()];
        if t.waiting {
            meta.push("Update waiting".into());
        }
        if t.played > 0 {
            meta.push(t.when(self.now));
        } else if let Some(o) = self.s.opened.iter().find(|o| o.0 == t.id) {
            meta.push(format!("Opened {}", time_ago(o.1, self.now)));
        }
        if t.time >= 60 {
            meta.push(format!("{} in all", amount((t.time / 60) as usize, "hour")));
        } else if t.time > 0 {
            meta.push(format!("{} in all", amount(t.time as usize, "minute")));
        }
        if t.sort.is_game() {
            let today = self.used_since(&t.id, self.now.div_euclid(DAY));
            let week = self.used_since(&t.id, self.now.div_euclid(DAY) - 6);
            if today >= 60 {
                meta.push(format!("{} today", crate::focus::spent(today)));
            } else if week >= 60 {
                meta.push(format!("{} in 7 days", crate::focus::spent(week)));
            }
            if t.time == 0 {
                let all = self.used_since(&t.id, 0);
                if all > week {
                    meta.push(format!("{} in all", crate::focus::spent(all)));
                }
            }
        }
        info.meta = meta.join("   ·   ");
        info.logo = t.logo.clone();
        let button =
            |label: &str, icon: Option<&'static str>, act: Act| Button { key: id(("thing", label)), label: label.into(), icon, act };
        let th = t.clone();
        info.buttons.push(button(
            if t.sort.is_game() {
                "Play"
            } else if t.sort == Sort::Page && self.s.pages.contains_key(&t.id) {
                "Continue"
            } else {
                "Open"
            },
            None,
            act(move |a| a.launch(&th)),
        ));
        let inside = self.peek(t);
        info.text =
            if inside.gone { "This isn't where it was. You can remove the tile or drop it here again.".into() } else { t.about.clone() };
        let now = self.now;
        let files = |title: &str| -> Row {
            Row {
                key: "files",
                title: title.into(),
                widgets: false,
                cards: inside
                    .files
                    .iter()
                    .cloned()
                    .map(|(p, when)| {
                        let src = if is_picture(&p.to_string_lossy()) { Src::File(p.clone(), when) } else { Src::Thumb(p.clone()) };
                        let q = p.clone();
                        Card {
                            key: id(("file", &p)),
                            wide: (236.0, 160.0),
                            face: Face::Note {
                                kicker: capital(&time_ago(when + offset(), now)),
                                title: stem(&p.to_string_lossy()).into(),
                                src,
                                at: (0.5, 0.3),
                            },
                            act: act(move |a| {
                                let s = q.to_string_lossy().to_string();
                                if is_picture(&s) { a.show_file(&s) } else { a.open_outside(&s) }
                            }),
                            alt: {
                                let p = p.clone();
                                act(move |a| a.os.reveal(&p))
                            },
                            todo: None,
                        }
                    })
                    .collect(),
            }
        };
        match t.sort {
            Sort::Page => {
                let exams = self.facts.exams.clone();
                info.rows.push(Row {
                    key: "now",
                    title: String::new(),
                    widgets: false,
                    cards: exams.iter().take(5).map(|e| self.exam_card(e)).collect(),
                });
                if info.text.is_empty() {
                    info.text = if exams.is_empty() { "Opens right here.".into() } else { today_in_words(&[], &exams, now, false) };
                }
                let f = t.folder.clone();
                let th = t.clone();
                let parts: Vec<Card> = fs::read_dir(&f)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .filter(|e| e.path().join("index.html").is_file())
                    .map(|e| {
                        let n = e.file_name().to_string_lossy().into_owned();
                        let (th, m) = (th.clone(), n.clone());
                        Card {
                            key: id(("part", &n)),
                            wide: (252.0, 160.0),
                            face: Face::Thing {
                                icon: "book-open",
                                about: self
                                    .progress
                                    .get(&n)
                                    .filter(|p| p.0 > 0)
                                    .map_or("Go straight to".into(), |p| format!("{} of {} known", p.0, p.1)),
                                title: capital(&n.replace('-', " ")),
                            },
                            act: act(move |a| a.open_web(&th, Some(&format!("{m}/index.html")))),
                            alt: Act::None,
                            todo: None,
                        }
                    })
                    .collect();
                if let Some(r) = info.rows.last_mut() {
                    r.cards.splice(0..0, parts);
                }
            }
            Sort::Folder => info.rows.push(files("Latest files")),
            Sort::Game => self.game_rows(t, &inside, info),
            Sort::Program if t.title.starts_with("Blender") => info.rows.push(files("Latest files")),
            _ => {}
        }
    }
    /// Starts a game or program, or opens a website, folder or file.
    pub fn launch(&mut self, t: &Rc<Thing>) {
        if t.sort == Sort::Page && !Path::new(&t.target).exists() {
            return self.toasts.problem(format!("{} isn't where it was.", t.title));
        }
        if matches!(t.sort, Sort::Page | Sort::Site)
            || t.sort == Sort::File && ext(&t.target.to_lowercase()) == "pdf" && Path::new(&t.target).exists()
        {
            return self.open_web(t, None);
        }
        if t.sort == Sort::File && crate::media::is_film(&t.target) && Path::new(&t.target).exists() {
            self.s.note_opened(&t.id, self.now);
            let p = t.target.replace('/', "\\");
            return self.open_film(&p);
        }
        if !self.os.open(&t.target, &t.args) {
            return self.toasts.problem(format!("{} couldn't be opened.", t.title));
        }
        self.peeks.tried = Some((t.id.clone(), self.s.opened.iter().position(|o| o.0 == t.id).map(|n| (n, self.s.opened[n].1))));
        self.s.note_opened(&t.id, self.now);
        if t.sort.is_game() {
            self.s.add("games");
            self.check_trophies();
            self.remind_where(&t.title);
        }
        self.leave(&t.id);
        if !self.making_room() {
            let verb = if matches!(t.sort, Sort::Folder | Sort::File) { "Opening" } else { "Starting" };
            self.toasts.with(t.sort.icon(), format!("{verb} {}…", t.title), Act::None);
        }
        self.renew_home();
    }
    /// Starts a game or program, or opens a file, folder or website, without the big window.
    pub fn launch_out(&mut self, t: &Rc<Thing>) {
        if !self.os.open(&t.target, &t.args) {
            return self.toasts.problem(format!("{} couldn't be opened.", t.title));
        }
        self.s.note_opened(&t.id, self.now);
        if t.sort.is_game() {
            self.s.add("games");
            self.check_trophies();
        }
        self.sound(crate::sounds::Sound::Open);
        self.toasts.with(
            t.sort.icon(),
            format!("{} {}…", if matches!(t.sort, Sort::Folder | Sort::File | Sort::Site) { "Opening" } else { "Starting" }, t.title),
            Act::None,
        );
    }
    /// The controller says how full its battery is. It says so once when little is left.
    pub fn pad_has(&mut self, n: u8, charging: bool) {
        let low = |x: Option<(u8, bool)>| x.is_some_and(|x| x.0 <= 15 && !x.1);
        let was = low(self.pad_power);
        self.pad_power = Some((n, charging));
        if low(self.pad_power) && !was {
            self.toasts.with("gamepad-2", &format!("Your controller's battery is at {n} %."), Act::None);
        }
    }
    pub fn open_outside(&mut self, target: &str) {
        if !self.os.open(target, "") {
            self.toasts.problem(format!("{} couldn't be opened.", last(target)));
        } else {
            self.toasts.with(
                "external-link",
                format!("Opening {}…", if target.contains("://") { site_of(target) } else { last(target).to_string() }),
                Act::None,
            );
        }
    }

    /// Adds tiles for what you dropped or chose. Returns how many are new.
    pub fn add_things(&mut self, targets: &[String], game: bool) -> usize {
        let mut new = vec![];
        for t in targets {
            let Some(mut o) = own_of(t, self.now) else { continue };
            if game && o.kind == "program" {
                o.kind = "game".into();
            }
            let id_ = format!("own:{}", o.target);
            self.s.hidden.retain(|h| *h != id_);
            if self.s.own.iter().any(|x| x.target == o.target && x.args == o.args) {
                new.push((id_, o.title, false));
                continue;
            }
            new.push((id_, o.title.clone(), true));
            self.s.own.insert(0, o);
        }
        let n = new.iter().filter(|x| x.2).count();
        if let Some((id_, title, fresh)) = new.last().cloned() {
            self.s.dirty = true;
            self.renew_own();
            let tab = self.things.find(&id_).map_or("Apps", |t| t.sort.section());
            self.home.tabs = self.tabs();
            if self.home.tabs.iter().any(|t| t == tab) {
                self.go_to(tab, &id_);
            }
            if fresh {
                self.toasts.plain(if n > 1 { format!("{} added.", amount(n, "tile")) } else { format!("{title} is a tile now.") });
            } else {
                self.toasts.plain(format!("{title} is already here."));
            }
            self.check_trophies();
        }
        n
    }
    /// Takes a tile away. Something that was found by itself is only hidden.
    pub fn hide_thing(&mut self, id_: &str) {
        let Some(t) = self.things.find(id_).cloned() else { return };
        let before = (self.s.own.clone(), self.s.hidden.clone(), self.s.pinned.clone());
        if t.own {
            self.s.own.retain(|o| format!("own:{}", o.target) != id_);
            self.renew_own();
        } else {
            self.s.hidden.push(id_.into());
        }
        self.s.pinned.retain(|p| p != id_);
        self.s.dirty = true;
        self.renew_home();
        let at = self.home.at;
        self.select(at, true);
        self.undo_with(format!("{} is back.", t.title), move |a| {
            (a.s.own, a.s.hidden, a.s.pinned) = before.clone();
            a.s.dirty = true;
            a.renew_own();
            a.renew_home();
            true
        });
        self.toasts.with("undo-2", format!("{} removed from here. Ctrl+Z brings it back.", t.title), act(|a| a.undo()));
    }
    /// Something from the Start menu becomes a tile.
    pub fn add_program(&mut self, name: &str, target: &str) {
        let id_ = format!("own:{target}");
        if !self.s.own.iter().any(|o| o.target == target) {
            self.s.own.insert(
                0,
                Own { target: target.into(), title: name.into(), kind: "program".into(), added: self.now, ..Default::default() },
            );
            self.s.hidden.retain(|h| *h != id_);
            self.s.dirty = true;
        }
        self.close_all();
        self.settle();
        self.renew_own();
        self.home.tabs = self.tabs();
        self.go_to("Apps", &id_);
        self.toasts.plain(format!("{name} is a tile now."));
        self.check_trophies();
    }
    pub fn choose_program(&mut self, game: bool) {
        let start = win::env_path("USERPROFILE", "Desktop");
        let l = self.os.choose(
            if game { "Choose a game" } else { "Choose a program or file" },
            false,
            &[("Programs and shortcuts", "*.exe;*.lnk;*.url;*.bat"), ("Everything", "*.*")],
            true,
            Some(&start),
        );
        if !l.is_empty() {
            self.add_things(&l, game);
        }
    }
    pub fn choose_folder(&mut self) {
        let l = self.os.choose("Choose a folder", true, &[], false, None);
        self.add_things(&l, false);
    }
}
