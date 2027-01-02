//! The workbench: keeps every sound as it is now, makes the changed ones out of sight, and remembers every step.

use super::check::{self, Trouble};
use super::effects::{pcm, points, render};
use super::knobs::{M, Recipe};
use super::listen::{self, Heard, Line, hear};
use super::packs::{self, PACKS};
use super::synth::Point;
use crate::sounds::SOUNDS;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock, atomic::AtomicUsize, atomic::Ordering, mpsc};
use std::time::{Duration, SystemTime};

/// Raise this when the same recipe sounds different from before, so nothing old is played.
const ENGINE: u32 = 1;
pub const COUNT: usize = SOUNDS.len();
pub const LINES: usize = 640;
pub const CURVE: usize = 180;

/// What a sound is made for.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum For {
    /// The menu plays it from now on.
    Menu(usize),
    /// Only to look at and listen to. The number is up to whoever asks.
    Ear(u64),
    /// Nothing to hear: the sound check repairs what it found.
    Mend,
}
/// All sounds, for the sound check to repair. One of them, or everything that's wrong.
struct Mend {
    recipes: Vec<Recipe>,
    heard: Vec<Heard>,
    only: Option<usize>,
}
/// What it changed, and what it says about it.
pub struct Mended {
    pub recipes: Vec<(usize, Recipe)>,
    pub say: Vec<String>,
}
enum Out {
    Made(Made),
    Mended(Mended),
}
/// How it looks, for the studio.
pub struct Look {
    pub heard: Heard,
    /// The whole of it, also what's cut off or faded, and how long that is.
    pub lines: Vec<Line>,
    pub secs: f32,
    pub curve: Vec<f32>,
}
pub struct Made {
    pub what: For,
    pub sound: usize,
    turn: u64,
    pub pcm: Arc<Vec<u8>>,
    pub gain: f32,
    pub look: Option<Look>,
}
impl Made {
    pub fn secs(&self) -> f32 {
        self.pcm.len() as f32 / 192_000.0
    }
}
/// How a sound differs from one time to the next.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Feel {
    pub cents: f32,
    pub softer: f32,
    pub side: f32,
    pub lean_side: f32,
    pub lean_cents: f32,
}
impl Feel {
    pub fn of(r: &Recipe) -> Feel {
        Feel {
            cents: r[M::VaryPitch],
            softer: r[M::VaryLoud],
            side: r[M::VarySide] / 100.0,
            lean_side: r[M::LeanSide] / 100.0,
            lean_cents: r[M::LeanPitch],
        }
    }
}

type Reader = fn(&Path) -> Option<Vec<u8>>;
type Wake = Arc<dyn Fn() + Send + Sync>;
struct Job {
    what: For,
    sound: usize,
    turn: u64,
    recipe: Recipe,
    only: Option<usize>,
    look: bool,
    /// Where to keep it, so it doesn't have to be made again next time.
    keep: Option<(PathBuf, u64)>,
    mend: Option<Box<Mend>>,
}
/// The hands: a few threads that come when there's something to make and leave when there isn't.
struct Hands {
    jobs: Mutex<VecDeque<Job>>,
    bell: Condvar,
    there: AtomicUsize,
    /// How many are at work right now.
    busy: AtomicUsize,
    shelf: Mutex<HashMap<String, Option<Arc<Vec<Point>>>>>,
    /// Your own files: in the folder of the studio, and those that lie in your notes.
    files: PathBuf,
    own: Mutex<HashMap<String, PathBuf>>,
    read: Reader,
    out: Mutex<mpsc::Sender<Out>>,
    wake: Wake,
}
/// How loud a sound was when it came, which is how loud it should stay.
fn natural(i: usize) -> f32 {
    static ALL: [OnceLock<f32>; COUNT] = [const { OnceLock::new() }; COUNT];
    *ALL[i].get_or_init(|| listen::loudness(&points(SOUNDS[i].1.pcm, SOUNDS[i].1.gain)))
}
impl Hands {
    fn source(&self, from: &str) -> Option<Arc<Vec<Point>>> {
        if let Some(x) = self.shelf.lock().unwrap().get(from) {
            return x.clone();
        }
        let x = match from.split_once(':')? {
            ("made", n) => SOUNDS.iter().find(|s| s.1.name == n).map(|s| points(s.1.pcm, s.1.gain)),
            ("own", n) => self.own.lock().unwrap().get(n).cloned().and_then(|p| (self.read)(&p)).map(|b| points(&b, 1.0)),
            // Only a name, never a way to somewhere else on the computer.
            ("file", n) if !n.contains(['/', '\\', ':']) => (self.read)(&self.files.join(n)).map(|b| points(&b, 1.0)),
            _ => None,
        }
        .map(Arc::new);
        self.shelf.lock().unwrap().insert(from.to_string(), x.clone());
        x
    }
    fn make(&self, j: Job) -> Made {
        let kept = j.keep.as_ref().filter(|_| !j.look).and_then(|(p, stamp)| open(p, *stamp));
        let (pcm, gain, look) = match kept {
            Some((pcm, gain)) => (pcm, gain, None),
            None => {
                let mut x = render(&j.recipe, &|n| self.source(n), Some(natural(j.sound)), j.only);
                let look = j.look.then(|| {
                    let bare =
                        [M::Skip, M::Cut, M::FadeIn, M::FadeOut].into_iter().fold(j.recipe.clone(), |r, k| r.with(k, k.knob().start));
                    let mut all =
                        if bare == j.recipe { x.clone() } else { render(&bare, &|n| self.source(n), Some(natural(j.sound)), j.only) };
                    all.truncate((pcm(&all).len() / 4).max(1));
                    Look {
                        heard: hear(&x),
                        lines: listen::picture(&all, LINES),
                        secs: all.len() as f32 / 48_000.0,
                        curve: listen::spectrum(&x, CURVE),
                    }
                });
                // Kept as large as it can be, so quiet sounds stay as fine as loud ones.
                let gain = (listen::peak(&x) / 0.98).max(1e-4);
                x.iter_mut().flatten().for_each(|v| *v /= gain);
                let pcm = pcm(&x);
                if let Some((p, stamp)) = &j.keep {
                    let _ = keep(p, *stamp, gain, &pcm);
                }
                (pcm, gain, look)
            }
        };
        Made { what: j.what, sound: j.sound, turn: j.turn, pcm: Arc::new(pcm), gain, look }
    }
    /// Repairs one thing after the other, and keeps only what really helps.
    fn mend(&self, mut m: Mend) -> Mended {
        let listen = |i: usize, r: &Recipe| hear(&render(r, &|n| self.source(n), Some(natural(i)), None));
        let mut hopeless: Vec<(usize, Trouble)> = vec![];
        let mut done = Mended { recipes: vec![], say: vec![] };
        for _ in 0..40 {
            let found = check::check(&m.heard);
            let Some(f) = found.iter().find(|f| m.only.is_none_or(|i| i == f.sound) && !hopeless.contains(&(f.sound, f.what))) else {
                break;
            };
            let i = f.sound;
            let (r, say) = check::repair(&m.recipes[i], f, &m.heard, &|r| listen(i, r));
            let was = std::mem::replace(&mut m.heard[i], listen(i, &r));
            if check::check(&m.heard).len() < found.len() {
                done.recipes.retain(|x| x.0 != i);
                done.recipes.push((i, r.clone()));
                done.say.push(say);
                m.recipes[i] = r;
            } else {
                hopeless.push((i, f.what));
                m.heard[i] = was;
            }
        }
        done
    }
    fn work(self: Arc<Self>) {
        loop {
            let mut l = self.jobs.lock().unwrap();
            while l.is_empty() {
                let (again, out) = self.bell.wait_timeout(l, Duration::from_secs(12)).unwrap();
                l = again;
                if out.timed_out() && l.is_empty() {
                    self.there.fetch_sub(1, Ordering::SeqCst);
                    return;
                }
            }
            let j = l.pop_front();
            self.busy.fetch_add(1, Ordering::SeqCst);
            drop(l);
            if let Some(mut j) = j {
                let out = match j.mend.take() {
                    Some(m) => Out::Mended(self.mend(*m)),
                    None => Out::Made(self.make(j)),
                };
                let _ = self.out.lock().unwrap().send(out);
            }
            self.busy.fetch_sub(1, Ordering::SeqCst);
            (self.wake)();
        }
    }
}
fn keep(p: &Path, stamp: u64, gain: f32, pcm: &[u8]) -> std::io::Result<()> {
    let mut b = b"CMS1".to_vec();
    b.extend(stamp.to_le_bytes());
    b.extend(gain.to_le_bytes());
    b.extend(pcm);
    write(p, &b)
}
fn open(p: &Path, stamp: u64) -> Option<(Vec<u8>, f32)> {
    let mut b = std::fs::read(p).ok()?;
    if b.len() < 16 || &b[..4] != b"CMS1" || b[4..12] != stamp.to_le_bytes() {
        return None;
    }
    let gain = f32::from_le_bytes(b[12..16].try_into().ok()?);
    b.drain(..16);
    Some((b, gain))
}
/// Writes beside it first, so a file is never half there.
fn write(p: &Path, b: &[u8]) -> std::io::Result<()> {
    crate::base::put_file(p, b)
}

/// A whole set in one file, also to give to somebody else. It takes your own sound files along.
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Set {
    #[serde(default)]
    pub name: String,
    pub sounds: BTreeMap<String, Recipe>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    files: BTreeMap<String, String>,
}
type Before = Vec<(usize, Option<Recipe>)>;
struct Step {
    say: String,
    merge: Option<u64>,
    before: Before,
    after: Before,
}

pub struct Bench {
    dir: PathBuf,
    /// Only the ones that differ from how they came.
    now: BTreeMap<usize, Recipe>,
    /// The set they came from, if nothing was changed since.
    pub set: String,
    own: HashMap<usize, u64>,
    hands: Arc<Hands>,
    door: mpsc::Receiver<Out>,
    /// What the sound check repaired, until somebody fetches it.
    pub mended: Option<Mended>,
    /// Goes up with every change, to see whether anything is new.
    pub turns: u64,
    turn: u64,
    last: HashMap<For, u64>,
    steps: Vec<Step>,
    undone: Vec<Step>,
    pub unsaved: bool,
    saved: RefCell<Saved>,
}
/// The sets in the folder, and when the folder last changed.
/// The sets in the folder, when that was changed, and when it was last looked at.
#[derive(Default)]
struct Saved {
    stamp: Option<SystemTime>,
    at: Option<std::time::Instant>,
    list: Vec<(String, PathBuf)>,
}
impl Bench {
    pub fn new(dir: PathBuf, read: Reader, wake: Wake) -> Bench {
        let (out, door) = mpsc::channel();
        let set: Set = std::fs::read(dir.join("now.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let now = set.sounds.into_iter().filter_map(|(n, r)| Some((number(&n)?, r))).collect();
        let hands = Hands {
            jobs: Default::default(),
            bell: Condvar::new(),
            there: AtomicUsize::new(0),
            busy: AtomicUsize::new(0),
            shelf: Default::default(),
            files: dir.join("files"),
            own: Default::default(),
            read,
            out: Mutex::new(out),
            wake,
        };
        Bench {
            dir,
            now,
            set: set.name,
            own: Default::default(),
            hands: Arc::new(hands),
            door,
            mended: None,
            turns: 0,
            turn: 0,
            last: Default::default(),
            steps: vec![],
            undone: vec![],
            unsaved: false,
            saved: Default::default(),
        }
    }
    /// How a sound is when nobody touches it: your own file if there is one, or else the one that came with the app.
    pub fn base(&self, i: usize) -> Recipe {
        let name = SOUNDS[i].1.name;
        if self.own.contains_key(&i) {
            Recipe::new(vec![super::knobs::Layer::sample(format!("own:{name}"))]).with(M::VaryPitch, 0.0)
        } else {
            Recipe::made(name)
        }
    }
    pub fn recipe(&self, i: usize) -> Recipe {
        self.now.get(&i).cloned().unwrap_or_else(|| self.base(i))
    }
    pub fn changed(&self, i: usize) -> bool {
        self.now.contains_key(&i)
    }
    pub fn any_changed(&self) -> bool {
        !self.now.is_empty()
    }
    /// It sounds exactly as it came, so there's nothing to make.
    pub fn plain(&self, i: usize) -> bool {
        !self.now.contains_key(&i) && !self.own.contains_key(&i)
    }
    pub fn feel(&self, i: usize) -> Feel {
        Feel::of(&self.recipe(i))
    }
    /// Which sounds have a file of your own in your notes, and when each file was changed.
    pub fn own_files(&mut self, l: Vec<(usize, PathBuf, u64)>) {
        *self.hands.own.lock().unwrap() = l.iter().map(|(i, p, _)| (SOUNDS[*i].1.name.to_string(), p.clone())).collect();
        self.hands.shelf.lock().unwrap().retain(|n, _| !n.starts_with("own:"));
        self.own = l.into_iter().map(|(i, _, stamp)| (i, stamp)).collect();
    }
    fn stamp(&self, i: usize, r: &Recipe) -> u64 {
        let mut h = std::hash::DefaultHasher::new();
        (ENGINE, serde_json::to_string(r).unwrap_or_default(), self.own.get(&i), SOUNDS[i].1.pcm.len(), SOUNDS[i].1.gain.to_bits())
            .hash(&mut h);
        h.finish()
    }
    fn place(&self, i: usize) -> PathBuf {
        self.dir.join("made").join(format!("{}.bin", SOUNDS[i].1.name))
    }
    /// A changed sound that's lying ready from last time. The opening sound can't wait for anything.
    pub fn ready(&self, i: usize) -> Option<(Arc<Vec<u8>>, f32)> {
        if self.plain(i) {
            return None;
        }
        open(&self.place(i), self.stamp(i, &self.recipe(i))).map(|(b, g)| (Arc::new(b), g))
    }
    fn ask(&mut self, j: Job) {
        let mut l = self.hands.jobs.lock().unwrap();
        l.retain(|o| o.what != j.what);
        self.last.insert(j.what, j.turn);
        l.push_back(j);
        let (waiting, there) = (l.len(), self.hands.there.load(Ordering::SeqCst));
        drop(l);
        if there < waiting.min(4) {
            self.hands.there.fetch_add(1, Ordering::SeqCst);
            let h = self.hands.clone();
            if std::thread::Builder::new().name("sound studio".into()).spawn(move || h.work()).is_err() {
                self.hands.there.fetch_sub(1, Ordering::SeqCst);
            }
        }
        self.hands.bell.notify_one();
    }
    /// Has a sound of the menu made as it is now.
    pub fn make(&mut self, i: usize, look: bool) {
        self.turn += 1;
        let recipe = self.recipe(i);
        let keep = (!self.plain(i)).then(|| (self.place(i), self.stamp(i, &recipe)));
        self.ask(Job { what: For::Menu(i), sound: i, turn: self.turn, recipe, only: None, look, keep, mend: None });
    }
    /// Has something made just to hear it.
    pub fn try_out(&mut self, key: u64, i: usize, recipe: Recipe, only: Option<usize>) {
        self.turn += 1;
        self.ask(Job { what: For::Ear(key), sound: i, turn: self.turn, recipe, only, look: true, keep: None, mend: None });
    }
    /// Has the sound check repair one sound or all of them. `heard` is how they sound now.
    pub fn mend(&mut self, heard: Vec<Heard>, only: Option<usize>) {
        self.turn += 1;
        let recipes = (0..COUNT).map(|i| self.recipe(i)).collect();
        self.ask(Job {
            what: For::Mend,
            sound: 0,
            turn: self.turn,
            recipe: Recipe::new(vec![]),
            only: None,
            look: false,
            keep: None,
            mend: Some(Box::new(Mend { recipes, heard, only })),
        });
    }
    /// What's been made since the last time. What nobody waits for any more is left out.
    pub fn come(&mut self) -> Vec<Made> {
        let mut l: Vec<Made> = vec![];
        while let Ok(m) = self.door.try_recv() {
            match m {
                Out::Made(m) if self.last.get(&m.what) == Some(&m.turn) => l.push(m),
                Out::Made(_) => {}
                Out::Mended(m) => self.mended = Some(m),
            }
        }
        l
    }
    pub fn waiting(&self) -> bool {
        !self.hands.jobs.lock().unwrap().is_empty() || self.hands.busy.load(Ordering::SeqCst) > 0
    }

    fn put(&mut self, l: &Before) {
        self.turns += 1;
        for (i, r) in l {
            match r {
                Some(r) if *r != self.base(*i) => self.now.insert(*i, r.clone()),
                _ => self.now.remove(i),
            };
        }
        self.unsaved = true;
    }
    /// Changes sounds and remembers how they were. Changes with the same number are one step, like everything a slider does while it's held.
    pub fn change(&mut self, l: Before, say: &str, merge: Option<u64>) {
        let before: Before = l.iter().map(|(i, _)| (*i, self.now.get(i).cloned())).collect();
        self.put(&l);
        self.undone.clear();
        self.set.clear();
        let after: Before = l.iter().map(|(i, _)| (*i, self.now.get(i).cloned())).collect();
        if let Some(s) = self
            .steps
            .last_mut()
            .filter(|s| merge.is_some() && s.merge == merge && s.before.iter().map(|x| x.0).eq(after.iter().map(|x| x.0)))
        {
            s.after = after;
            return;
        }
        if before == after {
            return;
        }
        self.steps.push(Step { say: say.into(), merge, before, after });
        if self.steps.len() > 200 {
            self.steps.remove(0);
        }
    }
    /// The next change is a step of its own.
    pub fn done(&mut self) {
        if let Some(s) = self.steps.last_mut() {
            s.merge = None;
        }
    }
    /// One step back, or on again. Returns which sounds changed and what the step was.
    pub fn undo(&mut self, back: bool) -> Option<(Vec<usize>, String)> {
        let s = if back { self.steps.pop() } else { self.undone.pop() }?;
        let l = if back { s.before.clone() } else { s.after.clone() };
        self.put(&l);
        self.set.clear();
        let say = s.say.clone();
        if back {
            self.undone.push(s)
        } else {
            self.steps.push(s)
        }
        Some((l.into_iter().map(|x| x.0).collect(), say))
    }
    #[cfg(test)]
    pub fn can_undo(&self, back: bool) -> bool {
        !if back { &self.steps } else { &self.undone }.is_empty()
    }

    fn bundle(&self, name: &str) -> Set {
        Set {
            name: name.into(),
            sounds: self.now.iter().map(|(i, r)| (SOUNDS[*i].1.name.to_string(), r.clone())).collect(),
            files: Default::default(),
        }
    }
    pub fn save(&mut self) -> std::io::Result<()> {
        self.unsaved = false;
        let p = self.dir.join("now.json");
        if self.now.is_empty() && self.set.is_empty() {
            return if p.exists() { std::fs::remove_file(p) } else { Ok(()) };
        }
        write(&p, &serde_json::to_vec_pretty(&self.bundle(&self.set))?)
    }
    fn sets_folder(&self) -> PathBuf {
        self.dir.join("sets")
    }
    /// The sets you saved, by name. The folder is looked at once a second, and only read again when something in it changed.
    pub fn sets(&self) -> Vec<(String, PathBuf)> {
        let mut kept = self.saved.borrow_mut();
        if kept.at.is_none_or(|t| t.elapsed().as_secs_f32() > 1.0) {
            let stamp = std::fs::metadata(self.sets_folder()).and_then(|m| m.modified()).ok();
            if kept.stamp != stamp || stamp.is_none() {
                kept.list = self.read_sets();
            }
            (kept.stamp, kept.at) = (stamp, Some(std::time::Instant::now()));
        }
        kept.list.clone()
    }
    /// One was saved or taken away: the folder is looked at again straight away.
    pub fn sets_changed(&self) {
        self.saved.borrow_mut().at = None;
    }
    fn read_sets(&self) -> Vec<(String, PathBuf)> {
        let mut l: Vec<(String, PathBuf)> = std::fs::read_dir(self.sets_folder())
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .filter_map(|p| Some((p.file_stem()?.to_string_lossy().into_owned(), p)))
            .collect();
        l.sort();
        l
    }
    /// The sounds as they are now, with any sound files of yours inside, so it works on another computer.
    pub fn portable(&self, name: &str) -> Set {
        let mut s = self.bundle(name);
        // Sounds that lie in your notes go along too, or the set would be silent somewhere else.
        for i in self.own.keys() {
            s.sounds.entry(SOUNDS[*i].1.name.into()).or_insert_with(|| self.base(*i));
        }
        for from in s.sounds.values_mut().flat_map(|r| &mut r.layers).map(|l| &mut l.from) {
            let (p, name) = match from.split_once(':') {
                Some(("file", n)) => (self.hands.files.join(n), n.to_string()),
                Some(("own", n)) => match self.hands.own.lock().unwrap().get(n).cloned() {
                    Some(p) => {
                        let name = p.file_name().map_or(n.to_string(), |f| f.to_string_lossy().into_owned());
                        (p, name)
                    }
                    None => continue,
                },
                _ => continue,
            };
            if let Ok(b) = std::fs::read(&p) {
                s.files.insert(name.clone(), base64(&b));
                *from = format!("file:{name}");
            }
        }
        s
    }
    /// Saves all sounds as they are now under a name. Returns the file.
    pub fn save_set(&mut self, name: &str) -> std::io::Result<PathBuf> {
        let clean: String = name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c) && !c.is_control()).collect();
        let clean = clean.trim().trim_end_matches('.').to_string();
        let clean = if clean.is_empty() { "My sounds".to_string() } else { clean };
        let s = self.portable(&clean);
        let p = self.sets_folder().join(format!("{clean}.json"));
        write(&p, &serde_json::to_vec_pretty(&s)?)?;
        self.sets_changed();
        self.set = clean;
        self.unsaved = true;
        Ok(p)
    }
    /// Puts a set in place of all sounds. As one step, so it can be undone.
    pub fn take(&mut self, s: Set, name: &str) {
        for (n, b) in &s.files {
            if let Some(b) = from_base64(b).filter(|_| !n.contains(['/', '\\', ':'])) {
                let _ = write(&self.hands.files.join(n), &b);
                self.hands.shelf.lock().unwrap().remove(&format!("file:{n}"));
            }
        }
        let l: Before = (0..COUNT).map(|i| (i, s.sounds.get(SOUNDS[i].1.name).cloned())).collect();
        self.change(l, &if name.is_empty() { "All sounds as they came".to_string() } else { format!("The set {name}") }, None);
        self.set = name.into();
    }
    pub fn take_pack(&mut self, n: usize) {
        let p = &PACKS[n];
        self.take(
            Set {
                name: p.name.into(),
                sounds: SOUNDS.iter().map(|s| (s.1.name.to_string(), packs::sound(p, s.0))).collect(),
                files: Default::default(),
            },
            p.name,
        );
    }
    pub fn take_file(&mut self, p: &Path) -> Option<String> {
        let s: Set = serde_json::from_slice(&std::fs::read(p).ok()?).ok()?;
        if s.sounds.keys().all(|n| number(n).is_none()) {
            return None;
        }
        let name = p.file_stem()?.to_string_lossy().into_owned();
        self.take(s, &name);
        Some(name)
    }
    /// Copies a sound file into the studio, so it stays when the original goes. Returns what a layer calls it.
    pub fn bring(&mut self, p: &Path) -> Option<String> {
        let b = std::fs::read(p).ok()?;
        (self.hands.read)(p)?;
        let mut h = std::hash::DefaultHasher::new();
        b.hash(&mut h);
        let (stem, end) =
            (p.file_stem()?.to_string_lossy().into_owned(), p.extension().map_or("wav".into(), |e| e.to_string_lossy().to_lowercase()));
        let mut name = format!("{stem}.{end}");
        if std::fs::read(self.hands.files.join(&name)).is_ok_and(|old| old != b) {
            name = format!("{stem} {:04x}.{end}", h.finish() as u16);
        }
        write(&self.hands.files.join(&name), &b).ok()?;
        self.hands.shelf.lock().unwrap().remove(&format!("file:{name}"));
        Some(format!("file:{name}"))
    }
    /// Writes finished sounds as files any program can open. Returns their folder.
    pub fn export(&self, l: &[(usize, Arc<Vec<u8>>, f32)]) -> std::io::Result<PathBuf> {
        let d = self.dir.join("exported");
        for (i, pcm, gain) in l {
            // As loud as it can be without crackling, so it's useful elsewhere.
            let _ = gain;
            write(&d.join(format!("{}.wav", SOUNDS[*i].1.name)), &super::effects::wav(pcm))?;
        }
        Ok(d)
    }
}
pub fn number(name: &str) -> Option<usize> {
    SOUNDS.iter().position(|s| s.1.name == name)
}

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
fn base64(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            s.push(if k > c.len() { '=' } else { LETTERS[(n >> (18 - 6 * k)) as usize & 63] as char });
        }
    }
    s
}
fn from_base64(s: &str) -> Option<Vec<u8>> {
    let (mut out, mut n, mut have) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes().filter(|c| *c != b'=' && !c.is_ascii_whitespace()) {
        n = n << 6 | LETTERS.iter().position(|l| *l == c)? as u32;
        have += 6;
        if have >= 8 {
            have -= 8;
            out.push((n >> have) as u8);
            n &= (1 << have) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    /// Three sounds are spoiled on purpose. The sound check has to find them and put them right without touching the others.
    #[test]
    fn repairs_what_is_wrong() {
        let mut b = bench("mend");
        let l: Vec<(usize, Option<Recipe>)> = vec![
            (2, Some(b.recipe(2).with(M::Gain, 14.0).with(M::Match, 0.0))),
            (5, Some(b.recipe(5).with(M::FadeIn, 90.0))),
            (9, Some(b.recipe(8))),
        ];
        b.change(l, "spoiled", None);
        (0..COUNT).for_each(|i| b.make(i, true));
        let mut heard: Vec<Option<Heard>> = vec![None; COUNT];
        for m in wait(&mut b, COUNT) {
            if let (For::Menu(i), Some(l)) = (m.what, m.look) {
                heard[i] = Some(l.heard);
            }
        }
        let heard: Vec<Heard> = heard.into_iter().flatten().collect();
        let found = check::check(&heard);
        assert!(found.len() >= 2, "{found:?}");
        b.mend(heard, None);
        let from = Instant::now();
        while b.mended.is_none() && from.elapsed().as_secs() < 20 {
            b.come();
            std::thread::sleep(Duration::from_millis(2));
        }
        let m = b.mended.take().expect("it says when it's done");
        assert!(!m.say.is_empty() && m.recipes.len() <= found.len());
        b.change(m.recipes.into_iter().map(|(i, r)| (i, Some(r))).collect(), "repaired", None);
        (0..COUNT).for_each(|i| b.make(i, true));
        let mut heard: Vec<(usize, Heard)> = wait(&mut b, COUNT)
            .into_iter()
            .filter_map(|m| if let (For::Menu(i), Some(l)) = (m.what, m.look) { Some((i, l.heard)) } else { None })
            .collect();
        heard.sort_by_key(|h| h.0);
        let left = check::check(&heard.into_iter().map(|h| h.1).collect::<Vec<_>>());
        assert!(left.is_empty(), "still wrong: {left:?}");
    }
    use super::super::knobs::{L, Layer};
    use super::*;
    use std::time::Instant;
    fn raw(p: &Path) -> Option<Vec<u8>> {
        std::fs::read(p).ok().filter(|b| b.len() > 44).map(|b| b[44..].to_vec())
    }
    fn bench(name: &str) -> Bench {
        let d = std::env::temp_dir().join(format!("bowerbird-bench-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Bench::new(d, raw, Arc::new(|| {}))
    }
    fn wait(b: &mut Bench, n: usize) -> Vec<Made> {
        let (mut l, from) = (vec![], Instant::now());
        while l.len() < n && from.elapsed().as_secs() < 20 {
            l.extend(b.come());
            std::thread::sleep(Duration::from_millis(2));
        }
        l
    }
    #[test]
    fn every_step_can_be_undone() {
        let mut b = bench("undo");
        let r = b.recipe(0).with(M::Room, 40.0);
        b.change(vec![(0, Some(r.clone()))], "Room", Some(1));
        b.change(vec![(0, Some(r.clone().with(M::Room, 60.0)))], "Room", Some(1));
        assert_eq!((b.steps.len(), b.recipe(0)[M::Room]), (1, 60.0), "a slider is one step");
        b.done();
        b.change(vec![(0, Some(r.clone()))], "Room", Some(1));
        assert_eq!(b.steps.len(), 2);
        b.undo(true);
        assert_eq!(b.recipe(0)[M::Room], 60.0);
        b.undo(true);
        assert!(!b.changed(0) && b.can_undo(false) && !b.can_undo(true));
        b.undo(false);
        assert_eq!(b.recipe(0)[M::Room], 60.0);
        b.take_pack(1);
        assert_eq!((b.set.as_str(), b.now.len()), ("Glass", COUNT));
        b.undo(true);
        assert_eq!(b.now.len(), 1);
        b.change(vec![(0, Some(Recipe::made("move")))], "Back to how it was", None);
        assert!(b.plain(0), "a sound that's the same as before counts as untouched");
        let _ = std::fs::remove_dir_all(&b.dir);
    }
    #[test]
    fn sounds_are_kept_and_found_again() {
        let mut b = bench("keep");
        b.change(vec![(18, Some(b.recipe(18).with(M::Pitch, 5.0)))], "Higher", None);
        assert!(b.ready(18).is_none());
        b.make(18, false);
        let m = wait(&mut b, 1);
        let (kept, gain) = b.ready(18).unwrap();
        assert!(m[0].what == For::Menu(18) && kept == m[0].pcm && gain == m[0].gain && kept.len() > 100_000);
        b.save().unwrap();
        let c = Bench::new(b.dir.clone(), raw, Arc::new(|| {}));
        assert_eq!((c.recipe(18), c.ready(18).is_some()), (b.recipe(18), true));
        b.change(vec![(18, Some(b.recipe(18).with(M::Pitch, 6.0)))], "Higher", None);
        assert!(b.ready(18).is_none(), "an old one is never played for a new recipe");
        let _ = std::fs::remove_dir_all(&b.dir);
    }
    #[test]
    fn a_set_takes_its_files_along() {
        let mut b = bench("set");
        let tap = b.dir.join("tap.wav");
        let pcm: Vec<u8> = (0..4800).flat_map(|i| ((((i as f32) * 0.1).sin() * 9000.0) as i16).to_le_bytes().repeat(2)).collect();
        write(&tap, &super::super::effects::wav(&pcm)).unwrap();
        let from = b.bring(&tap).unwrap();
        assert_eq!(from, "file:tap.wav");
        b.change(vec![(3, Some(Recipe::new(vec![Layer::sample(from), Layer::wave(7, 90.0).with(L::Level, -12.0)])))], "Mine", None);
        let p = b.save_set("Mine: 1").unwrap();
        assert!(p.ends_with("Mine 1.json") && b.sets().len() == 1);
        let mut c = bench("set2");
        assert_eq!(c.take_file(&p).as_deref(), Some("Mine 1"));
        c.try_out(5, 3, c.recipe(3), Some(0));
        let m = wait(&mut c, 1);
        assert!((m[0].secs() - 0.1).abs() < 0.01 && m[0].look.as_ref().unwrap().heard.peak > 0.2, "the file came along");
        assert!(c.take_file(&tap).is_none(), "something else isn't a set");
        for d in [&b.dir, &c.dir] {
            let _ = std::fs::remove_dir_all(d);
        }
    }
    #[test]
    fn only_the_newest_counts() {
        let mut b = bench("newest");
        for i in 0..40 {
            b.try_out(1, 0, Recipe::made("start").with(M::Pitch, (i % 12) as f32), None);
        }
        let from = Instant::now();
        let l = wait(&mut b, 1);
        assert_eq!(l.len(), 1);
        assert!(from.elapsed().as_millis() < 1500, "{:?}", from.elapsed());
        assert_eq!(from_base64(&base64(b"any carnal pleas")).unwrap(), b"any carnal pleas");
        let _ = std::fs::remove_dir_all(&b.dir);
    }
}
