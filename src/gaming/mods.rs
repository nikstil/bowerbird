//! What your mod manager has put in each game, now and before: for when a game breaks. Game files are only read.
use crate::{app::*, base::*, gfx::*, pages::*, sounds::Sound, ui::*};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc,
};

const SNAP: u32 = 1;
const AGAIN: u32 = 2;
const PICK: u32 = 100;

/// Every deployed file, by its place in the game, with the mod it came from.
pub type List = BTreeMap<String, String>;
#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub name: String,
    pub folder: PathBuf,
    pub files: List,
}
/// The files in a Vortex deployment list.
pub fn deployed(json: &str) -> List {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    v["files"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|f| Some((f["relPath"].as_str()?.replace('\\', "/"), f["source"].as_str().unwrap_or("?").to_string())))
                .collect()
        })
        .unwrap_or_default()
}
/// The library folders of Steam, from its list of them.
pub fn libraries(vdf: &str) -> Vec<PathBuf> {
    vdf.lines()
        .filter_map(|l| {
            let mut q = l.trim().split('"').filter(|s| !s.trim().is_empty());
            (q.next()? == "path").then(|| PathBuf::from(q.next().unwrap_or("").replace("\\\\", "\\")))
        })
        .collect()
}
fn lists_in(dir: &Path, depth: u32, out: &mut List) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        if e.file_type().is_ok_and(|t| t.is_dir()) {
            if depth > 0 {
                lists_in(&e.path(), depth - 1, out);
            }
        } else if name.starts_with("vortex.deployment")
            && name.ends_with(".json")
            && let Ok(t) = std::fs::read_to_string(e.path())
        {
            let at = e.path().parent().map(Path::to_path_buf).unwrap_or_default();
            for (rel, from) in deployed(&t) {
                out.insert(format!("{}/{rel}", at.file_name().unwrap_or_default().to_string_lossy()), from);
            }
        }
    }
}
/// The games under these Steam folders that have mods.
pub fn scan(steam: &Path) -> Vec<Game> {
    let mut libs = std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).map(|t| libraries(&t)).unwrap_or_default();
    if libs.is_empty() {
        libs.push(steam.to_path_buf());
    }
    let mut out = vec![];
    for lib in libs {
        for e in std::fs::read_dir(lib.join("steamapps/common")).into_iter().flatten().flatten() {
            let mut files = List::new();
            lists_in(&e.path(), 4, &mut files);
            if !files.is_empty() {
                out.push(Game { name: e.file_name().to_string_lossy().into_owned(), folder: e.path(), files });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}
/// What kind of change, which mod, and how many files.
type Changes = Vec<(char, String, usize)>;
/// What changed since: "+" new files, "-" gone files, "~" files now from another mod; counted by mod.
pub fn changes(before: &List, now: &List) -> Changes {
    let mut out: BTreeMap<(char, String), usize> = BTreeMap::new();
    for (f, m) in now {
        match before.get(f) {
            None => *out.entry(('+', m.clone())).or_default() += 1,
            Some(b) if b != m => *out.entry(('~', format!("{b} → {m}"))).or_default() += 1,
            _ => {}
        }
    }
    for (f, m) in before {
        if !now.contains_key(f) {
            *out.entry(('-', m.clone())).or_default() += 1;
        }
    }
    out.into_iter().map(|((k, m), n)| (k, m, n)).collect()
}
fn snaps(data: &Path, game: &str) -> PathBuf {
    let safe: String = game.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
    data.join("modsnaps").join(format!("{safe}.json"))
}
fn load_snap(data: &Path, game: &str) -> Option<(i64, List)> {
    serde_json::from_slice(&std::fs::read(snaps(data, game)).ok()?).ok()
}

#[derive(Default)]
pub struct ModPage {
    games: Vec<Game>,
    begun: bool,
    on: usize,
    working: Option<mpsc::Receiver<Vec<Game>>>,
    snap: Option<(i64, List)>,
    /// The mods with how many files each has, and what changed since the snapshot.
    known: Worked<(usize, Option<i64>, usize), (BTreeMap<String, usize>, Option<Changes>)>,
    body: Body,
}
impl ModPage {
    fn look(&mut self, a: &mut App) {
        let root = if a.testing { a.data.join("steam") } else { crate::things::steam_root().unwrap_or_default() };
        if a.testing {
            self.games = scan(&root);
            return self.pick(a, 0);
        }
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send(scan(&root));
            wake();
        });
        self.working = Some(got);
    }
    fn pick(&mut self, a: &App, i: usize) {
        self.on = i.min(self.games.len().saturating_sub(1));
        self.snap = self.games.get(self.on).and_then(|g| load_snap(&a.data, &g.name));
        self.body = Default::default();
    }
}
impl View for ModPage {
    fn name(&self) -> &'static str {
        "mods"
    }
    fn state(&self) -> String {
        let g = self.games.get(self.on);
        let c = match (&self.snap, g) {
            (Some(s), Some(g)) => changes(&s.1, &g.files).iter().map(|c| format!("{}{} {}", c.0, c.1, c.2)).collect::<Vec<_>>().join(", "),
            _ => "no snapshot".into(),
        };
        format!("{} games; {}; {c}", self.games.len(), g.map_or("", |g| g.name.as_str()))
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
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.look(a);
        }
        if let Some(g) = self.working.as_ref().and_then(|r| r.try_recv().ok()) {
            self.working = None;
            self.games = g;
            self.known = Default::default();
            self.pick(a, self.on);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("repeat"), "Look again".to_string(), Act::Tell(AGAIN))];
        if !self.games.is_empty() {
            buttons.insert(0, (Some("camera"), "Snapshot now".to_string(), Act::Tell(SNAP)));
        }
        let mut y = a.page_head("Mod snapshot", "", buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = (w - edge * 2.0).min(1100.0 * u);
        if self.games.is_empty() {
            let t = if self.working.is_some() {
                "Looking through your games…"
            } else {
                "No games with a Vortex mod list were found in Steam."
            };
            a.g.text(t, edge, y, font(a.m(15.0, 20.0)).lines(3), wide, QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        let names: Vec<String> = self.games.iter().map(|g| g.name.clone()).collect();
        y = crate::lore::pages::chips(a, "mod game", edge, y, wide, &names, self.on, PICK, 3);
        let g = &self.games[self.on];
        // (Thousands of files.)
        let known = self.known.get((self.on, self.snap.as_ref().map(|s| s.0), g.files.len()), || {
            let mut mods: BTreeMap<String, usize> = BTreeMap::new();
            for m in g.files.values() {
                *mods.entry(m.clone()).or_default() += 1;
            }
            (mods, self.snap.as_ref().map(|s| changes(&s.1, &g.files)))
        });
        let mods = &known.0;
        let head = match &self.snap {
            None => format!(
                "{} files from {} mods. Take a snapshot while the game works; later you'll see what changed.",
                g.files.len(),
                mods.len()
            ),
            Some((at, _)) => {
                format!("{} files from {} mods. Compared with the snapshot from {}.", g.files.len(), mods.len(), time_ago(*at, a.now))
            }
        };
        a.g.text(&head, edge, y, font(a.m(13.5, 18.0)).lines(2), wide, QUIET);
        y += a.m(40.0, 52.0);
        let mut rows: Vec<(String, String, Colour)> = vec![];
        if let Some(d) = &known.1 {
            if d.is_empty() {
                rows.push(("Nothing has changed since the snapshot.".into(), String::new(), accent(1.0)));
            }
            for (k, m, n) in d {
                let (word, colour) = match k {
                    '+' => ("added", rgba(110, 220, 130, 1.0)),
                    '-' => ("gone", rgba(255, 120, 110, 1.0)),
                    _ => ("now from another mod", rgba(250, 190, 80, 1.0)),
                };
                rows.push((m.clone(), format!("{n} {} {word}", if *n == 1 { "file" } else { "files" }), colour));
            }
            rows.push(("Installed now".into(), String::new(), white(0.6)));
        }
        rows.extend(mods.iter().map(|(m, n)| (m.to_string(), format!("{n} {}", if *n == 1 { "file" } else { "files" }), white(0.6))));
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let each = a.m(38.0, 52.0);
        for (i, (name, what, colour)) in rows.iter().enumerate() {
            let cy = top + i as f32 * (each + 4.0 * u);
            let row = r(edge, cy, wide, each);
            let key = id(("mod row", i));
            a.ui.row = 20 + i as u32;
            a.ui.put(&a.g, key, row, Act::None);
            self.body.at(key, cy - top, cy - top + each + 4.0 * u);
            if cy > h || row.bottom() < y - each {
                continue;
            }
            a.g.block(row, 8.0 * u, white(if a.ui.lit(key) { 0.12 } else { 0.05 }));
            a.g.block(r(row.x, row.y, 4.0 * u, each), 2.0 * u, *colour);
            let ty = cy + each / 2.0 - a.m(9.0, 12.0);
            a.g.text(name, row.x + 16.0 * u, ty, font(a.m(13.5, 18.0)), wide * 0.68, white(0.95));
            a.g.text(what, row.x + wide * 0.7, ty, font(a.m(13.0, 17.0)), wide * 0.28, *colour);
            a.ring(key, row, 8.0 * u);
        }
        let all = rows.len() as f32 * (each + 4.0 * u);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            SNAP => {
                let Some(g) = self.games.get(self.on) else { return };
                let file = snaps(&a.data, &g.name);
                match crate::base::keep_in(&file, &(a.now, &g.files)).ok() {
                    Some(()) => {
                        a.sound(Sound::Saved);
                        a.toasts.plain(format!("Snapshot of {} taken.", g.name));
                        self.snap = Some((a.now, g.files.clone()));
                    }
                    None => a.toasts.problem("The snapshot couldn't be written."),
                }
            }
            AGAIN => self.look(a),
            n if n >= PICK => {
                self.pick(a, (n - PICK) as usize);
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lists_are_read_and_compared() {
        let a = deployed(r#"{"files":[{"relPath":"a\\x.pak","source":"One"},{"relPath":"b.pak","source":"Two"}]}"#);
        assert_eq!(a.len(), 2);
        let mut b = a.clone();
        b.remove("b.pak");
        b.insert("c.pak".into(), "Three".into());
        b.insert("a/x.pak".into(), "Three".into());
        assert_eq!(changes(&a, &b), vec![('+', "Three".into(), 1), ('-', "Two".into(), 1), ('~', "One → Three".into(), 1)]);
        assert_eq!(libraries("\t\"path\"\t\t\"D:\\\\Games\"\n").len(), 1);
    }
}
