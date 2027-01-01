//! The render queue: line up .blend files and they're rendered one after another, out of sight, while you're away. Your
//! files are only read; the pictures go into a new folder beside each. The computer is kept awake until the queue is done.
use crate::{app::*, gfx::*, pages::Body, sounds::Sound, ui::*, vault::last};
use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{Arc, LazyLock, Mutex, atomic::AtomicBool, atomic::Ordering},
};

#[derive(Clone, Copy, PartialEq, Debug, Default, Serialize, Deserialize)]
pub enum State {
    #[default]
    Waiting,
    Running,
    Done,
    Failed,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Item {
    pub file: String,
    /// The whole animation, or only the frame the file was saved on.
    pub film: bool,
    pub state: State,
    pub done: u32,
    pub of: u32,
    /// Where the pictures went.
    pub out: String,
    pub said: String,
    pub secs: u64,
}

#[derive(Default)]
struct Queue {
    items: Vec<Item>,
    running: bool,
    /// Finished since it was last looked at.
    news: bool,
    loaded: bool,
    /// Renders done that haven't been counted yet.
    fresh: u32,
}
static QUEUE: LazyLock<Arc<Mutex<Queue>>> = LazyLock::new(Default::default);
static STOP: AtomicBool = AtomicBool::new(false);
/// The Blender that's rendering now.
static CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);
fn child() -> std::sync::MutexGuard<'static, Option<std::process::Child>> {
    CHILD.lock().unwrap_or_else(|e| e.into_inner())
}
/// Stops the queue at once: from its page, and when the app closes, so no Blender is left running unseen.
pub fn halt() {
    STOP.store(true, Ordering::Relaxed);
    if let Some(c) = child().as_mut() {
        let _ = c.kill();
    }
}

fn lock() -> std::sync::MutexGuard<'static, Queue> {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner())
}
fn keep(data: &Path, items: &[Item]) {
    let _ = crate::base::keep_in(&data.join("renders.json"), items);
}
fn load(data: &Path) {
    let mut q = lock();
    if std::mem::replace(&mut q.loaded, true) {
        return;
    }
    q.items = crate::base::kept_in(&data.join("renders.json"));
    // One that was running when the app closed starts again.
    for i in &mut q.items {
        if i.state == State::Running {
            i.state = State::Waiting;
            i.done = 0;
        }
    }
}

/// A folder beside the file that isn't there yet: "Room render", then "Room render 2".
fn folder_for(file: &str) -> PathBuf {
    let p = Path::new(file);
    let dir = p.parent().unwrap_or(Path::new("."));
    let stem = p.file_stem().map_or_else(|| "render".into(), |s| s.to_string_lossy().into_owned());
    (1..)
        .map(|n| if n == 1 { dir.join(format!("{stem} render")) } else { dir.join(format!("{stem} render {n}")) })
        .find(|d| !d.exists())
        .unwrap_or_else(|| dir.join("render"))
}
const STILL: &str = "import bpy
s = bpy.context.scene
try: s.render.image_settings.media_type = 'IMAGE'
except Exception: pass
if s.render.image_settings.file_format in ('FFMPEG', 'AVI_JPEG', 'AVI_RAW'): s.render.image_settings.file_format = 'PNG'
s.render.filepath = s.render.filepath.replace('frame_####', 'picture')
bpy.ops.render.render(write_still=True)
";
/// What Blender is told. Scripts inside the file aren't run.
pub fn orders(file: &str, out: &Path, film: bool) -> Vec<String> {
    let count = if film {
        "import bpy; s = bpy.context.scene; print('BB total', (s.frame_end - s.frame_start) // max(s.frame_step, 1) + 1, flush=True)"
    } else {
        "print('BB total', 1, flush=True)"
    };
    let mut l: Vec<String> = vec![
        "-b".into(),
        "--disable-autoexec".into(),
        file.into(),
        "--python-expr".into(),
        count.into(),
        "-o".into(),
        out.join("frame_####").to_string_lossy().into_owned(),
    ];
    if film {
        l.push("-a".into());
    } else {
        // The frame the file was saved on, as a picture even if the file is set to make films.
        l.extend(["--python-expr".into(), STILL.into()]);
    }
    l
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

fn render(blender: &Path, data: &Path, at: usize, wake: &Arc<dyn Fn() + Send + Sync>) {
    let (file, film) = {
        let q = lock();
        (q.items[at].file.clone(), q.items[at].film)
    };
    let out = folder_for(&file);
    let set = |f: &dyn Fn(&mut Item)| {
        if let Some(i) = lock().items.get_mut(at).filter(|i| i.file == file) {
            f(i);
        }
        wake();
    };
    set(&|i| {
        i.state = State::Running;
        i.out = out.to_string_lossy().into_owned();
        i.done = 0;
        i.said.clear();
    });
    let began = std::time::Instant::now();
    let ran = std::fs::create_dir_all(&out).and_then(|_| {
        use std::os::windows::process::CommandExt;
        // No window, and behind whatever you're doing.
        std::process::Command::new(blender)
            .args(orders(&file, &out, film))
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .creation_flags(0x0800_0000 | 0x0000_4000)
            .spawn()
    });
    let (mut problem, mut whole) = (String::new(), false);
    match ran {
        Err(e) => problem = format!("Blender couldn't be started: {e}"),
        Ok(mut started) => {
            let stdout = started.stdout.take();
            *child() = Some(started);
            // (Stop may have been pressed while it started.)
            if STOP.load(Ordering::Relaxed) {
                halt();
            }
            if let Some(stdout) = stdout {
                for line in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
                    let line = String::from_utf8_lossy(&line);
                    let line = line.trim();
                    if let Some(n) = line.strip_prefix("BB total ").and_then(|n| n.parse().ok()) {
                        set(&|i| i.of = n);
                    } else if line.contains("Saved: ") || line.contains("append frame") {
                        // (A film adds frames to one video; pictures are saved one by one.)
                        set(&|i| i.done += 1);
                    } else if let Some(at) = line.find("Error:") {
                        problem = line[at..].to_string();
                    }
                }
            }
            let done = child().take().map(|mut c| c.wait());
            match done {
                Some(Ok(s)) if s.success() => whole = true,
                _ if problem.is_empty() => problem = "Blender stopped before it was done.".into(),
                _ => {}
            }
        }
    }
    let secs = began.elapsed().as_secs();
    let stopped = STOP.load(Ordering::Relaxed);
    set(&|i| {
        i.secs = secs;
        // One that broke off halfway isn't done, even if some frames were saved.
        let made = i.done > 0 && (whole || (i.of > 0 && i.done >= i.of));
        i.state = if stopped {
            State::Waiting
        } else if made {
            State::Done
        } else {
            State::Failed
        };
        i.said = if made || stopped {
            String::new()
        } else if i.done > 0 {
            format!("It stopped after {} of {} frames. {problem}", i.done, i.of)
        } else if problem.is_empty() {
            "It made no pictures. Has the scene got a camera?".into()
        } else {
            problem.clone()
        };
    });
    let mut q = lock();
    if q.items.get(at).is_some_and(|i| i.state == State::Done) {
        q.fresh += 1;
    }
    drop(q);
    // A folder nothing went into isn't left lying about.
    let _ = std::fs::remove_dir(&out);
    keep(data, &lock().items);
}

fn start(a: &mut App) {
    if !a.os.real {
        a.os.log.push("render queue".into());
        return;
    }
    let Some(blender) = crate::blender::find() else {
        return a.toasts.problem("Blender isn't installed.");
    };
    {
        let mut q = lock();
        if q.running || !q.items.iter().any(|i| i.state == State::Waiting) {
            return;
        }
        q.running = true;
    }
    STOP.store(false, Ordering::Relaxed);
    let (data, wake) = (a.data.clone(), a.wake.clone());
    std::thread::spawn(move || {
        // Stay awake until it's finished: the screen may still switch off.
        unsafe { SetThreadExecutionState(0x8000_0000 | 0x0000_0001) };
        while !STOP.load(Ordering::Relaxed) {
            let next = lock().items.iter().position(|i| i.state == State::Waiting);
            let Some(at) = next else { break };
            render(&blender, &data, at, &wake);
        }
        unsafe { SetThreadExecutionState(0x8000_0000) };
        let mut q = lock();
        q.running = false;
        q.news = true;
        drop(q);
        wake();
    });
    a.busy_with.push(Box::new(|a| {
        for _ in 0..std::mem::take(&mut lock().fresh) {
            a.s.add("queue done");
        }
        let done = {
            let mut q = lock();
            std::mem::take(&mut q.news).then(|| {
                (q.items.iter().filter(|i| i.state == State::Done).count(), q.items.iter().filter(|i| i.state == State::Failed).count())
            })
        };
        match done {
            None => true,
            Some((done, failed)) => {
                if !STOP.load(Ordering::Relaxed) {
                    a.sound(Sound::Saved);
                    let and = if failed > 0 { format!(", {failed} failed") } else { String::new() };
                    a.toasts.with("circle-check", format!("The render queue is finished: {done} done{and}."), act(|a| a.open_queue()));
                }
                false
            }
        }
    }));
}

pub struct QueuePage {
    body: Body,
}

const ADD: u32 = 1;
const START: u32 = 2;
const STOP_NOW: u32 = 3;
const CLEAR: u32 = 4;
const ITEM: u32 = 100;

impl App {
    pub fn open_queue(&mut self) {
        self.s.add("queue");
        load(&self.data);
        self.page(QueuePage { body: Default::default() });
    }
}

fn took(secs: u64) -> String {
    match secs {
        0..60 => format!("{secs} s"),
        60..3600 => format!("{} min", secs / 60),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

impl QueuePage {
    fn add(&mut self, a: &mut App, files: &[String]) {
        let new: Vec<Item> = files
            .iter()
            .filter(|f| f.to_lowercase().ends_with(".blend"))
            .map(|f| Item { file: f.replace('/', "\\"), ..Default::default() })
            .collect();
        if new.is_empty() {
            return a.toasts.problem("Only .blend files can be queued.");
        }
        let mut q = lock();
        q.items.extend(new);
        keep(&a.data, &q.items);
        a.sound(Sound::Tick);
    }
}

impl View for QueuePage {
    fn name(&self) -> &'static str {
        "queue"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        let q = lock();
        let l: Vec<String> = q
            .items
            .iter()
            .map(|i| format!("{} {} {:?}", last(&i.file.replace('\\', "/")), if i.film { "film" } else { "still" }, i.state))
            .collect();
        format!("{} queued: {}", q.items.len(), l.join(", "))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        crate::pages::page_key(a, &mut self.body, p)
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        self.add(a, paths);
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let (items, running) = {
            let q = lock();
            (q.items.clone(), q.running)
        };
        let mut buttons = vec![(Some("plus"), "Add files".to_string(), Act::Tell(ADD))];
        if running {
            buttons.push((Some("square"), "Stop".to_string(), Act::Tell(STOP_NOW)));
        } else if items.iter().any(|i| i.state == State::Waiting) {
            buttons.push((Some("play"), "Start rendering".to_string(), Act::Tell(START)));
        }
        if items.iter().any(|i| i.state == State::Done) {
            buttons.push((Some("list-checks"), "Clear the finished".to_string(), Act::Tell(CLEAR)));
        }
        let y = a.page_head("Render queue", "", buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = (w - edge * 2.0).min(a.m(1000.0, 1600.0));
        if items.is_empty() {
            a.g.text("Add .blend files, or drop them here. Press Start and they're rendered one after another; the pictures go into a new folder beside each file. Leave the app open.", edge, y + 8.0 * u, font(a.m(15.0, 20.0)).lines(4), wide, QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let start_ = y - at;
        let mut ly = start_;
        let high = a.m(72.0, 98.0);
        for (i, it) in items.iter().enumerate() {
            let b = r(edge, ly, wide, high);
            let key = id(("render", i));
            a.ui.row = 5 + i as u32;
            a.ui.put(&a.g, key, b, Act::Tell(ITEM + i as u32));
            self.body.at(key, ly - start_, ly - start_ + high);
            a.g.block(b, 14.0 * u, white(if a.ui.lit(key) { 0.14 } else { 0.07 }));
            let (icon, colour, said) = match it.state {
                State::Waiting => {
                    ("clock", white(0.6), format!("Waiting · {}", if it.film { "the whole animation" } else { "one picture" }))
                }
                State::Running => (
                    "play",
                    accent(1.0),
                    if it.of > 1 { format!("Rendering frame {} of {}", (it.done + 1).min(it.of), it.of) } else { "Rendering".into() },
                ),
                State::Done => ("circle-check", rgba(92, 214, 140, 1.0), format!("Done in {} · press to open the folder", took(it.secs))),
                State::Failed => ("triangle-alert", rgba(255, 140, 100, 1.0), it.said.clone()),
            };
            a.g.icon(icon, b.x + 18.0 * u, b.y + high / 2.0 - a.m(11.0, 14.0), a.m(22.0, 28.0), 2.0, colour);
            let x = b.x + a.m(56.0, 72.0);
            a.g.text(
                last(&it.file.replace('\\', "/")),
                x,
                b.y + high * 0.16,
                font(a.m(14.5, 19.0)).weight(600),
                b.right() - x - 20.0 * u,
                white(1.0),
            );
            a.g.text(&said, x, b.y + high * 0.52, font(a.m(12.0, 15.0)), b.right() - x - 20.0 * u, colour);
            if it.state == State::Running && it.of > 1 {
                let bar = r(x, b.bottom() - 10.0 * u, b.right() - x - 20.0 * u, 4.0 * u);
                a.g.block(bar, 2.0 * u, white(0.12));
                a.g.block(r(bar.x, bar.y, bar.w * (it.done as f32 / it.of as f32).min(1.0), bar.h), 2.0 * u, accent(1.0));
            }
            a.ring(key, b, 14.0 * u);
            ly += high + 10.0 * u;
        }
        self.body.scroll.step(&mut a.ui, ly - start_ + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            ADD => {
                let files = a.os.choose("Choose .blend files", false, &[("Blender files", "*.blend")], true, None);
                if !files.is_empty() {
                    self.add(a, &files);
                }
            }
            START => {
                a.sound(Sound::Start);
                start(a);
            }
            STOP_NOW => {
                halt();
                a.sound(Sound::Back);
            }
            CLEAR => {
                let mut q = lock();
                if !q.running {
                    q.items.retain(|i| i.state != State::Done);
                    keep(&a.data, &q.items);
                } else {
                    a.toasts.plain("Stop the queue first.");
                }
            }
            n if n >= ITEM => {
                let i = (n - ITEM) as usize;
                let Some(it) = lock().items.get(i).cloned() else { return };
                if it.state == State::Done {
                    return a.open_outside(&it.out);
                }
                let at = a.ui.spot(a.ui.focus).map_or(r(a.g.w / 2.0, a.g.h / 3.0, 1.0, 1.0), |s| s.r);
                let mut o = crate::boxes::Options::new(last(&it.file.replace('\\', "/")), at);
                if lock().running {
                    return a.toasts.plain("The queue is running. Stop it to change it.");
                }
                let change = move |a: &mut App, f: &dyn Fn(&mut Vec<Item>)| {
                    let mut q = lock();
                    if i < q.items.len() {
                        f(&mut q.items);
                        keep(&a.data, &q.items);
                    }
                };
                o.add(if it.film { "image" } else { "play" }, if it.film { "Only one picture" } else { "The whole animation" }, move |a| {
                    change(a, &|l| l[i].film = !l[i].film)
                });
                if it.state == State::Failed {
                    o.add("rotate-ccw", "Try again", move |a| change(a, &|l| l[i].state = State::Waiting));
                }
                if i > 0 {
                    o.add("arrow-up", "Sooner", move |a| change(a, &|l| l.swap(i, i - 1)));
                }
                o.add("x", "Take it off the list", move |a| {
                    change(a, &|l| {
                        l.remove(i);
                    })
                });
                a.open(o);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scripts_in_the_file_are_never_run() {
        for film in [true, false] {
            let o = orders("C:\\a\\Room.blend", Path::new("C:\\a\\Room render"), film);
            let off = o.iter().position(|x| x == "--disable-autoexec").unwrap();
            assert!(off < o.iter().position(|x| x.ends_with("Room.blend")).unwrap());
            assert_eq!(o.iter().any(|x| x == "-a"), film);
        }
        assert_eq!(took(30), "30 s");
        assert_eq!(took(3700), "1 h 1 min");
    }
    /// With a real Blender and scenes of your own: `BB_BLEND="a.blend;b.blend" cargo test renders_for_real -- --ignored`.
    #[test]
    #[ignore]
    fn renders_for_real() {
        let blender = crate::blender::find().expect("Blender");
        let files = std::env::var("BB_BLEND").expect("BB_BLEND");
        let data = std::env::temp_dir().join("bb-queue-test");
        let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(|| {});
        for (n, file) in files.split(';').enumerate() {
            for (k, film) in [false, true].into_iter().enumerate() {
                lock().items.push(Item { file: file.into(), film, ..Default::default() });
                render(&blender, &data, n * 2 + k, &wake);
                let i = lock().items[n * 2 + k].clone();
                println!("{i:?}");
                assert_eq!(i.state, State::Done);
                assert_eq!(i.done, i.of);
            }
        }
    }
}
