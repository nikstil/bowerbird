//! Blender, run out of sight for one job at a time: a turntable film of a model, a shelf of a file's materials, how long a render will
//! take, and a .blend turned into something the model viewer reads. A file you pick is only read, never saved over.
use crate::{app::*, base::*, gfx::*, pages::Body, pages::Choice, pics::Size, pics::Src, sounds::Sound, ui::*, vault::last};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Mutex},
};

const TURNTABLE: &str = include_str!("blender/turntable.py");
const MATERIALS: &str = include_str!("blender/materials.py");
const GUESS: &str = include_str!("blender/guess.py");
const EXPORT: &str = include_str!("blender/export.py");
const COMMON: &str = include_str!("blender/common.py");

/// What Blender can open here, for the file dialog.
pub const MODELS: &str = "*.blend;*.glb;*.gltf;*.obj;*.stl;*.fbx";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Kind {
    #[default]
    Turntable,
    Materials,
    Guess,
    Export,
}

#[derive(Clone, Default)]
pub struct Job {
    pub kind: Kind,
    pub file: String,
    pub done: u32,
    pub of: u32,
    /// What it made: a film, a folder of pictures, a model.
    pub out: String,
    pub lines: Vec<String>,
    /// How it ended, once it has.
    pub end: Option<Result<(), String>>,
    pub told: bool,
}

pub type Shared = Arc<Mutex<Option<Job>>>;

#[derive(serde::Serialize, serde::Deserialize, Clone, Default)]
#[serde(default)]
pub struct Guess {
    pub file: String,
    pub each: f32,
    pub frames: u32,
    pub about: String,
    pub at: i64,
}
#[derive(serde::Deserialize, Clone, Default)]
#[serde(default)]
pub struct Material {
    pub name: String,
    pub picture: String,
}

/// The newest Blender installed.
pub fn find() -> Option<PathBuf> {
    let roots = ["ProgramFiles", "ProgramW6432"].iter().filter_map(std::env::var_os).map(PathBuf::from);
    let mut all: Vec<(Vec<u32>, PathBuf)> = roots
        .flat_map(|r| std::fs::read_dir(r.join("Blender Foundation")).into_iter().flatten().flatten())
        .filter_map(|e| {
            let exe = e.path().join("blender.exe");
            let version =
                e.file_name().to_string_lossy().trim_start_matches("Blender ").split('.').map(|n| n.parse().unwrap_or(0)).collect();
            exe.is_file().then_some((version, exe))
        })
        .collect();
    all.sort();
    all.pop().map(|x| x.1)
}

/// A name for a file that isn't taken yet: "Chair turntable.mp4", then "Chair turntable 2.mp4".
pub fn free_name(dir: &Path, name: &str, end: &str) -> PathBuf {
    let mut p = dir.join(format!("{name}.{end}"));
    let mut n = 2;
    while p.exists() {
        p = dir.join(format!("{name} {n}.{end}"));
        n += 1;
    }
    p
}

fn key_of(file: &str) -> String {
    format!("{:016x}", kept_id(("blender file", file.to_lowercase())))
}

/// Runs Blender on a thread and keeps the job up to date from what it says.
fn run(blender: PathBuf, args: Vec<String>, job: Shared, wake: Arc<dyn Fn() + Send + Sync>) {
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        const QUIETLY: u32 = 0x0800_0000 | 0x0000_4000;
        let child = std::process::Command::new(blender)
            .args(&args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .creation_flags(QUIETLY)
            .spawn();
        let end = match child {
            Err(e) => Err(format!("Blender couldn't be started: {e}")),
            Ok(mut child) => {
                let mut problem = None;
                if let Some(out) = child.stdout.take() {
                    for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                        let line = String::from_utf8_lossy(&line);
                        let Some(said) = line.trim_end().strip_prefix("BB ") else { continue };
                        let (word, rest) = said.split_once(' ').unwrap_or((said, ""));
                        if let Some(j) = job.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                            match word {
                                "total" => j.of = rest.parse().unwrap_or(0),
                                "frame" => j.done = rest.parse().unwrap_or(j.done),
                                "error" => problem = Some(rest.to_string()),
                                _ => j.lines.push(said.to_string()),
                            }
                        }
                        wake();
                    }
                }
                let status = child.wait();
                match problem {
                    Some(p) => Err(p),
                    None if status.is_ok_and(|s| s.success()) => Ok(()),
                    None => Err("Blender stopped before it was done.".into()),
                }
            }
        };
        if let Some(j) = job.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            j.end = Some(end);
        }
        wake();
    });
}

impl App {
    pub fn blender_job(&self) -> Option<Job> {
        self.renders.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn blender_busy(&self) -> bool {
        self.blender_job().is_some_and(|j| j.end.is_none())
    }
    /// Starts a job on this file, unless one is running.
    pub fn blender_start(&mut self, kind: Kind, file: &str) -> bool {
        if self.blender_busy() {
            self.toasts.problem("Blender is still busy with the last one.");
            return false;
        }
        let file = file.replace('/', "\\");
        if !Path::new(&file).is_file() {
            self.toasts.problem("That file isn't there any more.");
            return false;
        }
        let Some(blender) = find().or_else(|| (!self.os.real).then(PathBuf::new)) else {
            self.toasts.problem("Blender isn't installed here. Get it from blender.org, then try again.");
            return false;
        };
        let dir = self.data.join("blender");
        let script = match kind {
            Kind::Turntable => ("turntable.py", TURNTABLE),
            Kind::Materials => ("materials.py", MATERIALS),
            Kind::Guess => ("guess.py", GUESS),
            Kind::Export => ("export.py", EXPORT),
        };
        let at = Path::new(&file);
        let stem = at.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let out = match kind {
            Kind::Turntable => free_name(at.parent().unwrap_or(&dir), &format!("{stem} turntable"), "mp4"),
            Kind::Materials => dir.join("materials").join(key_of(&file)),
            Kind::Guess => dir.join("guess.png"),
            Kind::Export => dir.join("models").join(format!("{}.glb", key_of(&file))),
        };
        let made = std::fs::create_dir_all(out.parent().unwrap_or(&dir))
            .and_then(|_| std::fs::create_dir_all(&dir))
            .and_then(|_| std::fs::write(dir.join("common.py"), COMMON))
            .and_then(|_| std::fs::write(dir.join(script.0), script.1));
        if let Err(e) = made {
            self.toasts.problem(format!("A folder for it couldn't be made: {e}"));
            return false;
        }
        // A .blend is opened as it is, without running the scripts inside it. Other models are brought into an empty scene.
        let blend = file.to_lowercase().ends_with(".blend");
        let mut args = vec!["-b".to_string(), "--disable-autoexec".into()];
        if blend {
            args.push(file.clone());
        }
        args.extend(["-P".into(), dir.join(script.0).to_string_lossy().into_owned(), "--".into()]);
        args.extend([out.to_string_lossy().into_owned(), if blend { String::new() } else { file.clone() }]);
        let job = Job { kind, file: file.clone(), out: out.to_string_lossy().into_owned(), ..Default::default() };
        *self.renders.lock().unwrap_or_else(|e| e.into_inner()) = Some(job);
        if self.os.real {
            run(blender, args, self.renders.clone(), self.wake.clone());
        } else {
            self.os.log.push(format!("blender {kind:?} {file}"));
        }
        true
    }
    /// Says when a job is over, and keeps what a guess found.
    pub fn tend_blender(&mut self) {
        let job = {
            let mut l = self.renders.lock().unwrap_or_else(|e| e.into_inner());
            match l.as_mut() {
                Some(j) if j.end.is_some() && !j.told => {
                    j.told = true;
                    j.clone()
                }
                _ => return,
            }
        };
        let name = last(&job.file.replace('\\', "/")).to_string();
        match (&job.end, job.kind) {
            (Some(Err(e)), _) => self.toasts.problem(e.clone()),
            (_, Kind::Turntable) => {
                self.sound(Sound::Saved);
                self.toasts.with("circle-check", format!("The turntable of {name} is next to it."), Act::None);
            }
            (_, Kind::Materials) => self.sound(Sound::Saved),
            (_, Kind::Guess) => {
                // "guess <seconds> <frames> <what it was set to>"
                if let Some(said) = job.lines.iter().find_map(|l| l.strip_prefix("guess ")) {
                    let mut p = said.splitn(3, ' ');
                    let each = p.next().and_then(|n| n.parse().ok()).unwrap_or(0.0);
                    let frames = p.next().and_then(|n| n.parse().ok()).unwrap_or(1);
                    let about = p.next().unwrap_or("").to_string();
                    let mut all: Vec<Guess> = crate::base::kept_in(&self.data.join("blender").join("guesses.json"));
                    all.retain(|g| g.file != job.file);
                    all.insert(0, Guess { file: job.file.clone(), each, frames, about, at: self.now });
                    all.truncate(20);
                    let _ = crate::base::keep_in(&self.data.join("blender").join("guesses.json"), &all);
                    self.sound(Sound::Saved);
                }
            }
            (_, Kind::Export) => self.show_exported(&job.out),
        }
        self.ui.moving = true;
    }
    /// What was read from the disk is read again every second, and when Blender has finished something.
    fn moment(&self) -> (PathBuf, i64, Option<bool>) {
        (self.data.clone(), self.t as i64, self.blender_job().map(|j| j.end.is_some()))
    }
    pub fn guesses(&self) -> Rc<Vec<Guess>> {
        type Known = Worked<(PathBuf, i64, Option<bool>), Vec<Guess>>;
        thread_local!(static KNOWN: Known = const { Known::new() });
        KNOWN.with(|k| k.get(self.moment(), || crate::base::kept_in(&self.data.join("blender").join("guesses.json"))))
    }
    pub fn materials_of(&self, file: &str) -> Rc<Vec<Material>> {
        type Known = Worked<((PathBuf, i64, Option<bool>), String), Vec<Material>>;
        thread_local!(static KNOWN: Known = const { Known::new() });
        KNOWN.with(|k| {
            k.get((self.moment(), file.to_string()), || {
                let dir = self.data.join("blender").join("materials").join(key_of(&file.replace('/', "\\")));
                let list: Vec<Material> =
                    std::fs::read(dir.join("list.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
                list.into_iter().map(|m| Material { picture: dir.join(&m.picture).to_string_lossy().into_owned(), name: m.name }).collect()
            })
        })
    }
    pub fn open_blender(&mut self, tab: Kind) {
        self.s.add("blender");
        self.open(BlenderPage { tab, ..Default::default() });
    }
}

/// "2 h 10 min", "40 s"
pub fn long_of(secs: f32) -> String {
    if secs < 90.0 { format!("{:.0} s", secs.max(1.0)) } else { crate::focus::spent(secs.round() as u32) }
}

#[derive(Default)]
pub struct BlenderPage {
    body: Body,
    tab: Kind,
    /// The file whose materials are shown.
    shelf: Option<String>,
    begun: bool,
}

const TABS: [(Kind, &str, &str); 3] =
    [(Kind::Turntable, "Turntable", "rotate-cw"), (Kind::Materials, "Materials", "circle-dot"), (Kind::Guess, "Render guess", "timer")];

impl BlenderPage {
    fn choose(a: &mut App, kind: Kind) {
        let kinds = if kind == Kind::Turntable { MODELS } else { "*.blend" };
        let title = match kind {
            Kind::Turntable => "Choose a model to turn",
            Kind::Materials => "Choose a .blend to see its materials",
            _ => "Choose a .blend to time",
        };
        let files = a.os.choose(title, false, &[("Models", kinds)], false, None);
        if let Some(f) = files.into_iter().next() {
            a.with_view::<BlenderPage, _>(|p, a| p.take(a, &f));
        }
    }
    fn take(&mut self, a: &mut App, file: &str) {
        let blend = file.to_lowercase().ends_with(".blend");
        if self.tab != Kind::Turntable && !blend {
            return a.toasts.problem("That needs a .blend file.");
        }
        if self.tab == Kind::Materials {
            self.shelf = Some(file.to_string());
            // Made before: shown right away. Choose it again to make them anew.
            if !a.materials_of(file).is_empty() && !std::mem::replace(&mut self.begun, true) {
                return;
            }
        }
        if a.blender_start(self.tab, file) {
            a.sound(Sound::Choose);
        }
    }
    /// The bar while Blender works, and how far it is.
    fn progress(a: &mut App, job: &Job, x: f32, y: f32, w: f32) -> f32 {
        let u = a.u;
        let name = last(&job.file.replace('\\', "/")).to_string();
        let what = match job.kind {
            Kind::Turntable => "Turning",
            Kind::Materials => "Painting the materials of",
            Kind::Guess => "Rendering one frame of",
            Kind::Export => "Opening",
        };
        let t = font(a.m(15.0, 19.0)).weight(600).lines(1);
        a.g.text(&format!("{what} {name}…"), x, y, t, w, white(1.0));
        let bar = r(x, y + 36.0 * u, w.min(640.0 * u), 10.0 * u);
        a.g.block(bar, 5.0 * u, white(0.14));
        let k = if job.of > 0 { (job.done as f32 / job.of as f32).within(0.0, 1.0) } else { 0.0 };
        if k > 0.0 {
            a.g.block(r(bar.x, bar.y, (bar.w * k).max(bar.h), bar.h), 5.0 * u, accent(1.0));
        }
        let said = if job.of > 1 { format!("{} of {}", job.done.min(job.of), job.of) } else { "This can take a minute.".into() };
        a.g.text(&said, x, y + 56.0 * u, font(a.m(12.5, 16.0)), w, QUIET);
        a.ui.wake_at(a.t + 0.5);
        100.0 * u
    }
}

impl View for BlenderPage {
    fn name(&self) -> &'static str {
        "blender"
    }
    fn state(&self) -> String {
        format!("{:?}", self.tab)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.take(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let tab = self.tab;
        let y = a.page_head("Blender", "", vec![(Some("folder"), "Choose a file".into(), act(move |a| BlenderPage::choose(a, tab)))]);
        a.ui.fallback = id(("page button", 0));
        a.ui.row = 3;
        let chips: Vec<Choice> =
            TABS.iter().enumerate().map(|(i, t)| (Some(t.2), t.1.to_string(), t.0 == self.tab, Act::Tell(i as u32))).collect();
        let mut top = y + a.choices("blender tabs", edge, y, w - edge * 2.0, &chips) + 22.0 * u;
        let wide = w - edge * 2.0;
        let job = a.blender_job();
        if let Some(j) = job.as_ref().filter(|j| j.end.is_none()) {
            top += Self::progress(a, j, edge, top, wide);
        }
        let text = font(a.m(14.0, 18.0)).lines(4).height(1.4);
        match self.tab {
            Kind::Materials => {
                let file = self.shelf.clone().or_else(|| job.as_ref().filter(|j| j.kind == Kind::Materials).map(|j| j.file.clone()));
                let list = file.as_deref().map(|f| a.materials_of(f)).unwrap_or_default();
                if list.is_empty() {
                    a.g.text(
                        "Choose a .blend, or drop one here: every material in it on its own ball, to browse.",
                        edge,
                        top,
                        text,
                        wide.min(900.0 * u),
                        QUIET,
                    );
                    a.draw_hints(&self.hints(a));
                    return;
                }
                let cell = a.m(150.0, 190.0);
                let gap = 14.0 * u;
                let across = ((wide + gap) / (cell + gap)).floor().max(1.0) as usize;
                self.body.follow(a, h - top);
                let tall = cell + 34.0 * u;
                let at = self.body.scroll.step(&mut a.ui, list.len().div_ceil(across) as f32 * (tall + gap) + 90.0 * u - (h - top));
                self.body.begin(a, top);
                for (i, m) in list.iter().enumerate() {
                    let row = (i / across) as f32 * (tall + gap);
                    let b = r(edge + (i % across) as f32 * (cell + gap), top + row - at, cell, cell);
                    let key = id(("material", i));
                    self.body.at(key, row, row + tall);
                    a.ui.put(&a.g, key, b, Act::Tell(100 + i as u32));
                    if b.bottom() + tall < 0.0 || b.y > h {
                        continue;
                    }
                    let hot = a.ui.ease(key ^ 3, a.ui.lit(key) as u8 as f32, 0.14);
                    a.card_glass(b, hot, 14.0 * u);
                    a.art(&Src::File(PathBuf::from(&m.picture), a.now.div_euclid(60)), Size::Card, b.grow(-8.0 * u), 10.0 * u, (0.5, 0.5));
                    a.ring(key, b, 14.0 * u);
                    a.g.text(&m.name, b.x + 2.0 * u, b.bottom() + 8.0 * u, font(a.m(12.0, 15.0)).weight(600).lines(1), cell, white(0.95));
                }
                self.body.end(a, &self.hints(a));
                return;
            }
            Kind::Guess => {
                let all = a.guesses();
                if all.is_empty() && job.is_none() {
                    a.g.text(
                        "Choose a .blend. One frame is rendered with the settings saved in it, and the whole animation is worked out from how long that took.",
                        edge,
                        top,
                        text,
                        wide.min(900.0 * u),
                        QUIET,
                    );
                }
                for (i, g) in all.iter().take(6).enumerate() {
                    let tall = a.m(74.0, 96.0);
                    let b = r(edge, top + i as f32 * (tall + 10.0 * u), wide.min(760.0 * u), tall);
                    if b.bottom() > h - 60.0 * u {
                        break;
                    }
                    a.g.block(b, 14.0 * u, white(if i == 0 { 0.10 } else { 0.05 }));
                    let total = long_of(g.each * g.frames as f32);
                    let name = last(&g.file.replace('\\', "/")).to_string();
                    a.g.text(
                        &format!("{total}  for {name}"),
                        b.x + 18.0 * u,
                        b.y + 12.0 * u,
                        font(a.m(17.0, 24.0)).weight(700).lines(1),
                        b.w - 36.0 * u,
                        white(1.0),
                    );
                    let how = format!("{} of {} each · {}", amount(g.frames as usize, "frame"), long_of(g.each), g.about);
                    a.g.text(&how, b.x + 18.0 * u, b.y + a.m(42.0, 56.0), font(a.m(12.0, 15.5)).lines(1), b.w - 36.0 * u, QUIET);
                }
            }
            _ => {
                let done = job.as_ref().filter(|j| j.kind == Kind::Turntable && j.end == Some(Ok(())));
                if let Some(j) = done {
                    let name = last(&j.out.replace('\\', "/")).to_string();
                    a.g.text(&format!("{name} is next to your model."), edge, top, text, wide, white(1.0));
                    let out = j.out.clone();
                    let shown = j.out.clone();
                    a.ui.row = 4;
                    let p = a.pill(
                        id("turn play"),
                        (edge, top + 40.0 * u),
                        "Play it",
                        Some("play"),
                        150.0 * u,
                        true,
                        act(move |a| a.open_media(&out, None)),
                    );
                    a.pill(
                        id("turn folder"),
                        (p.right() + 12.0 * u, top + 40.0 * u),
                        "Show in folder",
                        Some("folder"),
                        0.0,
                        false,
                        act(move |a| a.os.reveal(Path::new(&shown))),
                    );
                } else if job.as_ref().is_none_or(|j| j.end.is_some()) {
                    a.g.text(
                        "Choose a model (.blend, .glb, .obj, .stl or .fbx), or drop it here. Blender turns a camera once around it and saves a film beside the model.",
                        edge,
                        top,
                        text,
                        wide.min(900.0 * u),
                        QUIET,
                    );
                }
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= 100 {
            if let Some(m) = self.shelf.clone().and_then(|f| a.materials_of(&f).get((n - 100) as usize).cloned()) {
                a.show_picture(&m.picture);
            }
        } else if let Some(t) = TABS.get(n as usize) {
            self.tab = t.0;
            self.body.scroll = Default::default();
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        crate::pages::page_key(a, &mut self.body, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_that_are_taken() {
        let dir = std::env::temp_dir().join(format!("bb-blender-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(free_name(&dir, "Chair turntable", "mp4"), dir.join("Chair turntable.mp4"));
        std::fs::write(dir.join("Chair turntable.mp4"), "").unwrap();
        assert_eq!(free_name(&dir, "Chair turntable", "mp4"), dir.join("Chair turntable 2.mp4"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(long_of(31.2), "31 s");
    }
}
