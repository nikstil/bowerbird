//! What the app remembers: settings, pins, tiles, trophies and where you were. A plain file beside the program.
use crate::base::Within;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs, io,
    path::{Path, PathBuf},
};

/// A tile you added yourself: a program, a website, a folder or a file.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Own {
    pub target: String,
    pub title: String,
    pub kind: String,
    pub picture: String,
    pub args: String,
    pub added: i64,
}
/// Where you were in a note.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Spot {
    pub line: usize,
    pub heading: String,
}

/// Goes up when Welcome gets new cards.
const KNOWN: u32 = 6;
/// Hours in which the menu is quiet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Night {
    pub on: bool,
    pub from: i32,
    pub to: i32,
    /// Without any sound at all.
    pub silent: bool,
}
impl Default for Night {
    fn default() -> Night {
        Night { on: false, from: 22 * 60, to: 7 * 60, silent: false }
    }
}
impl Night {
    pub fn is(&self, minute: i32) -> bool {
        self.on && if self.from <= self.to { (self.from..self.to).contains(&minute) } else { minute >= self.from || minute < self.to }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub name: String,
    pub colours: Vec<String>,
    /// Where they are in the picture.
    pub places: Vec<(f32, f32)>,
    /// The picture.
    pub from: String,
    pub at: i64,
}
/// What the study timer is set to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timer {
    /// A note, or a page of yours.
    pub what: String,
    pub minutes: u32,
    pub rounds: u32,
}
impl Default for Timer {
    fn default() -> Self {
        Timer { what: String::new(), minutes: 25, rounds: 1 }
    }
}
/// A day you're waiting for: its name, and the day counted from 1970.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CountTo {
    pub title: String,
    pub day: i64,
}
/// A round that was running when this was written down.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Going {
    pub set: Timer,
    pub round: u32,
    pub rest: bool,
    pub left: f32,
    pub worked: f32,
    pub at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Store {
    /// The colour you mixed yourself last, so it stays on the Look page.
    pub own_accent: String,
    /// Look for a new version of the app now and then.
    pub updates: bool,
    /// When the last crash you've been told of happened.
    pub crash_seen: i64,
    pub vault: String,
    pub name: String,
    pub sections: Vec<String>,
    pub games: bool,
    pub apps: bool,
    pub media: bool,
    pub tools: bool,
    /// Folders with pictures that you added to Media.
    pub albums: Vec<String>,
    /// Where you left off in a film.
    pub films: Vec<(String, f32)>,
    pub film_level: u32,
    pub film_mute: bool,
    pub pinned: Vec<String>,
    pub widgets: Vec<String>,
    pub welcome: String,
    pub sound: bool,
    pub volume: u32,
    pub start_sound: bool,
    pub intro: bool,
    pub full: bool,
    pub effects: String,
    pub showcase: u32,
    /// Whether closing it from Home asks if you're sure, and whether Yes is chosen then.
    pub close_ask: bool,
    pub close_yes: bool,
    pub text: u32,
    pub rumble: bool,
    /// A keyboard comes up when you type with a controller.
    pub screen_keys: bool,
    pub hotkey: String,
    /// The key for the quick bar, from anywhere.
    pub quick_key: String,
    /// One key that keeps whatever window is in front on top, or lets it go.
    pub ontop_key: String,
    /// The key that snips the screen from any program.
    pub snip_key: String,
    /// Floating windows kept under a name.
    pub layouts: Vec<crate::layouts::Layout>,
    /// More folders the work shelf looks in.
    pub shelf_folders: Vec<String>,
    /// Files a dated copy is kept of each time they're saved.
    pub safe_files: Vec<String>,
    /// The revision plan of each exam.
    pub revision: std::collections::BTreeMap<String, crate::revise::Revision>,
    /// Where the web is searched, and whether that opens here or in your browser.
    pub engine: String,
    pub web_here: bool,
    /// Which websites were taken over from Firefox, and when.
    pub brought: BTreeMap<String, i64>,
    /// Ads and trackers are kept out of web pages, except on the sites in `ads_allowed`.
    pub block_ads: bool,
    pub ads_allowed: BTreeSet<String>,
    /// Ctrl + Enter in the quick bar asks Google's AI, and the answer comes up in a card. How many seconds that stays (0: until you close
    /// it), and where you put it.
    pub answers: bool,
    pub answer_secs: u32,
    pub answer_at: Option<[i32; 2]>,
    /// Where each floating window was the last time.
    pub float_places: BTreeMap<String, [i32; 4]>,
    pub trophy_messages: bool,
    pub place: Option<[i32; 4]>,
    pub large: bool,
    /// Start on what was open last.
    pub start_last: bool,
    /// Songs of notes play.
    pub songs: bool,
    /// What other programs play is shown, with buttons for it.
    pub playing: bool,
    /// The section Music.
    pub music: bool,
    /// What plays stays in the corner while you do something else.
    pub small_player: bool,
    /// Songs you put on the player yourself.
    pub added_songs: Vec<String>,
    /// Words the spelling check has learned.
    pub words: Vec<String>,
    /// Words to write in one go in writing mode. 0: the usual 300.
    pub word_goal: u32,
    /// Windows opens the app when you sign in.
    pub autostart: bool,
    /// The first time: show them around.
    pub tour_due: bool,
    pub trophies: Option<BTreeMap<String, String>>,
    pub counts: BTreeMap<String, i64>,
    pub last_day: String,
    pub question: String,
    pub about: String,
    pub asked: Vec<String>,
    /// Notes, games and tiles you opened, the latest first: what and when.
    pub opened: Vec<(String, i64)>,
    pub spots: HashMap<String, Spot>,
    pub last: HashMap<String, String>,
    /// Which group of tools is showing (0: the ones you use most), whether unused ones are hidden, which have been opened and how often.
    pub tool_row: u8,
    pub tool_uses: std::collections::BTreeMap<String, u32>,
    /// The categories of the menu in your own order, and how often you opened something in each.
    pub menu_order: Vec<String>,
    pub visits: std::collections::BTreeMap<String, u32>,
    /// Home starts on the category that suits the time of day.
    pub by_hour: bool,
    /// 0: the cross. 1: blades. 2: a grid. 3: a row.
    pub home_style: u8,
    pub tidy_tools: bool,
    pub tools_used: std::collections::BTreeSet<String>,
    pub own: Vec<Own>,
    pub hidden: Vec<String>,
    pub covers: HashMap<String, String>,
    pub focal: HashMap<String, (f32, f32)>,
    pub names: HashMap<String, Vec<String>>,
    pub moved_in: bool,
    /// Which cards on Welcome were handed out: newer ones are added once to settings from before them.
    #[serde(default)]
    pub known: u32,
    /// Where you were in your own pages, such as the study site.
    pub pages: HashMap<String, String>,
    pub loved_fonts: Vec<String>,
    /// Your own words to look at fonts with.
    pub font_text: String,
    pub font_size: f32,
    pub palettes: Vec<Saved>,
    /// The last colours you picked somewhere.
    pub picked: Vec<String>,
    pub timer: Timer,
    pub going: Option<Going>,
    /// Seconds of work with the timer: per day, and for what.
    pub study: BTreeMap<String, BTreeMap<String, u32>>,
    /// The soundscape: its sounds, and the mixes you kept.
    pub scape: crate::scapes::Kept,
    pub scenes: crate::scenes::Scenes,
    pub mini: crate::mini::MiniSet,
    /// What you planned, and the lectures that come back every week.
    pub plan: crate::plan::Plan,
    /// Which timeline you looked at last, and how well you put things in order.
    pub times: crate::times::TimesSet,
    /// Pairs of notes that shouldn't be linked.
    pub sky: crate::stars::SkySet,
    /// What the check-up found and you said is fine.
    pub fine: Vec<String>,
    /// The study session that runs, or how the last one was set.
    pub session: crate::session::Session,
    /// The app is newer than the last time: what's new opens once.
    pub news: bool,
    /// How long the last starts took, in milliseconds.
    pub starts: Vec<u32>,
    /// The last things you copied are remembered while the app runs.
    pub remember_copied: bool,
    pub backup: crate::backup::Backup,
    /// Left alone, it shows the large clock instead of your pictures.
    pub idle_clock: bool,
    /// Calmer pictures while the computer runs on its battery.
    pub saver: bool,
    /// How long games and programs were in front.
    pub used: crate::used::Used,
    /// When the menu is quiet: from and to in minutes of the day, and whether it's silent then.
    pub night: Night,
    /// The menu's sounds step back while music plays.
    pub under_music: bool,
    /// Habits, sticky notes and what you did each day.
    pub daily: crate::daily::Daily,
    /// How often it said that it goes on out of sight.
    pub rested: u32,
    /// Timers and reminders that still have to ring.
    pub alarms: Vec<crate::alarms::Alarm>,
    /// Days you count down to.
    pub counts_to: Vec<CountTo>,
    /// How it looks, and the looks you kept.
    pub style: crate::looks::Style,
    pub styles: Vec<crate::looks::Style>,
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(skip)]
    pub dirty: bool,
    /// The file couldn't be read at the start, so it isn't kept as the spare.
    #[serde(skip)]
    broken: bool,
}
impl Default for Store {
    fn default() -> Self {
        Store {
            broken: false,
            own_accent: String::new(),
            tool_row: 0,
            tool_uses: Default::default(),
            menu_order: vec![],
            visits: Default::default(),
            by_hour: false,
            home_style: 0,
            tidy_tools: false,
            tools_used: Default::default(),
            updates: false,
            crash_seen: 0,
            vault: String::new(),
            name: String::new(),
            sections: ["World", "School", "Projects"].map(String::from).to_vec(),
            games: true,
            apps: true,
            media: true,
            tools: true,
            albums: vec![],
            films: vec![],
            film_level: 80,
            film_mute: false,
            pinned: vec![],
            widgets: [
                "stickies", "day", "continue", "next", "exams", "cards", "until", "habits", "studied", "music", "game", "question",
                "world", "trophy",
            ]
            .map(String::from)
            .to_vec(),
            welcome: String::new(),
            sound: true,
            volume: 70,
            start_sound: true,
            intro: true,
            full: false,
            effects: "auto".into(),
            showcase: 5,
            close_ask: true,
            close_yes: false,
            text: 100,
            rumble: true,
            screen_keys: true,
            hotkey: String::new(),
            quick_key: String::new(),
            ontop_key: String::new(),
            snip_key: String::new(),
            layouts: vec![],
            shelf_folders: vec![],
            safe_files: vec![],
            revision: Default::default(),
            engine: "Google".into(),
            web_here: false,
            brought: BTreeMap::new(),
            block_ads: true,
            ads_allowed: BTreeSet::new(),
            answers: true,
            answer_secs: 15,
            answer_at: None,
            float_places: BTreeMap::new(),
            trophy_messages: true,
            place: None,
            large: false,
            start_last: false,
            songs: true,
            playing: true,
            music: true,
            small_player: true,
            added_songs: vec![],
            words: vec![],
            word_goal: 0,
            autostart: false,
            tour_due: false,
            trophies: None,
            counts: BTreeMap::new(),
            last_day: String::new(),
            question: String::new(),
            about: String::new(),
            asked: vec![],
            opened: vec![],
            spots: HashMap::new(),
            last: HashMap::new(),
            own: vec![],
            hidden: vec![],
            covers: HashMap::new(),
            focal: HashMap::new(),
            names: HashMap::new(),
            moved_in: false,
            known: KNOWN,
            pages: HashMap::new(),
            loved_fonts: vec![],
            font_text: String::new(),
            font_size: 38.0,
            palettes: vec![],
            timer: Timer::default(),
            going: None,
            study: BTreeMap::new(),
            scape: Default::default(),
            scenes: Default::default(),
            mini: Default::default(),
            plan: Default::default(),
            times: Default::default(),
            sky: Default::default(),
            fine: vec![],
            session: Default::default(),
            news: false,
            starts: vec![],
            remember_copied: false,
            backup: Default::default(),
            idle_clock: false,
            saver: true,
            used: Default::default(),
            night: Night::default(),
            under_music: true,
            daily: Default::default(),
            picked: vec![],
            alarms: vec![],
            rested: 0,
            counts_to: vec![],
            style: Default::default(),
            styles: vec![],
            path: PathBuf::new(),
            dirty: false,
        }
    }
}
impl Store {
    pub fn load(folder: &Path) -> Store {
        let path = folder.join("settings.json");
        let read = |p: &Path| fs::read(p).ok().and_then(|b| Store::read(&b));
        let own = read(&path);
        let broken = own.is_none();
        let old = own.or_else(|| read(&path.with_extension("bak")));
        let there = old.is_some();
        let mut s = old.unwrap_or_default();
        s.broken = broken;
        s.path = path;
        if !there {
            (s.tour_due, s.dirty) = (true, true);
        }
        s.reorder();
        if s.known < KNOWN {
            s.news = there;
            s.new_cards();
            s.known = KNOWN;
            s.dirty = true;
        }
        s
    }
    /// Settings from before 3.8: what you've opened so far tells which tools you use most, and the sections take their new order unless you
    /// had chosen one yourself.
    fn reorder(&mut self) {
        if !self.tool_uses.is_empty() || self.tools_used.is_empty() {
            return;
        }
        for k in &self.tools_used {
            let said = match k.as_str() {
                "cartography" => "map studio",
                "times" => "timeline",
                "quick" => "quickbar",
                k => k,
            };
            let n = self.counts.get(said).map_or(1, |n| (*n as u32).max(1));
            self.tool_uses.insert(k.clone(), n);
        }
        if self.sections == ["World", "Projects", "School"] {
            self.sections = ["World", "School", "Projects"].map(String::from).to_vec();
        }
        self.dirty = true;
    }
    /// Puts the cards that came later in their places. An empty row was meant to be empty.
    fn new_cards(&mut self) {
        if self.widgets.is_empty() {
            return;
        }
        for (w, after) in [
            ("music", "continue"),
            ("studied", "exams"),
            ("cards", "exams"),
            ("day", ""),
            ("stickies", ""),
            ("until", "next"),
            ("habits", "next"),
            ("year", "-"),
            ("game", "music"),
        ] {
            if !self.widgets.iter().any(|x| x == w) {
                let at =
                    self.widgets.iter().position(|x| x == after).map_or(if after.is_empty() { 0 } else { self.widgets.len() }, |i| i + 1);
                self.widgets.insert(at, w.into());
            }
        }
    }
    /// One entry that can't be understood doesn't cost you the rest: it goes back to what it is at first.
    fn read(b: &[u8]) -> Option<Store> {
        if let Ok(s) = serde_json::from_slice(b) {
            return Some(s);
        }
        let serde_json::Value::Object(all) = serde_json::from_slice(b).ok()? else { return None };
        let mut good = serde_json::to_value(Store::default()).ok()?;
        for (k, v) in all {
            let was = good[&k].clone();
            good[&k] = v;
            if Store::deserialize(&good).is_err() {
                good[&k] = was;
            }
        }
        serde_json::from_value(good).ok()
    }
    /// Takes over what you set in the Obsidian menu, once. Only reads it.
    pub fn move_in(&mut self, vault: &Path) {
        if std::mem::replace(&mut self.moved_in, true) {
            return;
        }
        self.dirty = true;
        let Some(j) = fs::read(vault.join(".obsidian/plugins/console-menu/data.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        else {
            return;
        };
        let list = |k: &str| j[k].as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect::<Vec<_>>());
        let text = |k: &str| j[k].as_str().map(String::from);
        let yes = |k: &str| j[k].as_bool();
        let num = |k: &str| j[k].as_u64().map(|v| v as u32);
        if let Some(mut v) = list("pinned") {
            for p in std::mem::take(&mut self.pinned) {
                if !v.contains(&p) {
                    v.push(p);
                }
            }
            self.pinned = v;
        }
        if let Some(v) = list("widgets") {
            self.widgets = v;
        }
        if let Some(v) = list("asked") {
            self.asked = v;
        }
        if let Some(v) = text("welcome") {
            self.welcome = v;
        }
        if let Some(v) = text("name") {
            self.name = v;
        }
        if self.own.iter().any(|o| o.kind == "page") && !self.widgets.iter().any(|w| w == "study") {
            self.widgets.insert(1.min(self.widgets.len()), "study".into());
        }
        self.new_cards();
        if let Some(v) = text("sections") {
            self.sections = v.split(',').map(|s| s.trim().trim_matches('/').to_string()).filter(|s| !s.is_empty()).collect();
        }
        if let Some(v) = yes("sound") {
            self.sound = v;
        }
        if let Some(v) = yes("startSound") {
            self.start_sound = v;
        }
        if let Some(v) = yes("intro") {
            self.intro = v;
        }
        if let Some(v) = yes("fullScreen") {
            self.full = v;
        }
        if let Some(v) = yes("trophyMessages") {
            self.trophy_messages = v;
        }
        if let Some(v) = num("volume") {
            self.volume = v.min(100);
        }
        if let Some(v) = num("textSize") {
            self.text = v.within(70, 200);
        }
        if let Some(v) = num("showcase") {
            self.showcase = v;
        }
        if let Some(t) = j["trophies"].as_object() {
            self.trophies = Some(t.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect());
        }
        for k in ["answers", "quick", "days"] {
            if let Some(n) = j["counts"][k].as_i64() {
                self.counts.insert(k.into(), n);
            }
        }
        if let Some(d) = j["counts"]["lastDay"].as_str() {
            self.last_day = d.into();
        }
        if let Some(q) = j["question"]["text"].as_str() {
            self.question = q.into();
        }
        if let Some(q) = j["question"]["path"].as_str() {
            self.about = q.into();
        }
    }
    pub fn count(&self, what: &str) -> i64 {
        self.counts.get(what).copied().unwrap_or(0)
    }
    pub fn add(&mut self, what: &str) {
        *self.counts.entry(what.into()).or_default() += 1;
        self.dirty = true;
    }
    pub fn note_opened(&mut self, id: &str, now: i64) {
        self.opened.retain(|o| o.0 != id);
        self.opened.insert(0, (id.into(), now));
        self.opened.truncate(120);
        self.dirty = true;
    }
    /// Writes a new file first and then swaps it in, so a power cut can't leave half a file.
    pub fn save(&mut self) -> io::Result<()> {
        if !self.dirty || self.path.as_os_str().is_empty() {
            return Ok(());
        }
        self.focal.retain(|_, f| f.0.is_finite() && f.1.is_finite());
        let (to, b, whole) = (self.path.clone(), serde_json::to_vec_pretty(self)?, !self.broken);
        crate::later::write(&self.path, move || crate::base::put_with_spare(&to, &b, whole && crate::base::is_whole(&to)))?;
        self.broken = false;
        self.dirty = false;
        Ok(())
    }
}
