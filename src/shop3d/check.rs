//! Looks inside a .blend without changing it: sizes, what makes it slow, and how few samples are enough.
use crate::{
    app::*,
    blender,
    gfx::*,
    pages::*,
    paintshop,
    pics::{Size, Src},
    sounds::Sound,
    ui::*,
};
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

const CHOOSE: u32 = 1;
const STOP: u32 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Size,
    Slow,
    Samples,
}
#[derive(Default)]
pub struct Told {
    lines: Vec<String>,
    pub end: Option<Result<(), String>>,
    child: Option<u32>,
}
/// Starts Blender out of sight on a file and gathers the "BB " lines it says.
pub fn run(
    exe: PathBuf,
    file: Option<&Path>,
    script: PathBuf,
    rest: Vec<String>,
    told: Arc<Mutex<Told>>,
    wake: Arc<dyn Fn() + Send + Sync>,
) {
    use std::os::windows::process::CommandExt;
    const QUIETLY: u32 = 0x0800_0000 | 0x0000_4000;
    let mut c = std::process::Command::new(exe);
    c.arg("-b").arg("--disable-autoexec");
    if let Some(f) = file {
        c.arg(f);
    }
    c.arg("--python-exit-code").arg("1").arg("-P").arg(script).arg("--").args(rest);
    c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).creation_flags(QUIETLY);
    let lock = |t: &Arc<Mutex<Told>>| t.lock().unwrap_or_else(|e| e.into_inner()).end.is_some();
    let end = match c.spawn() {
        Err(e) => Err(format!("Blender couldn't be started: {e}")),
        Ok(mut child) => {
            told.lock().unwrap_or_else(|e| e.into_inner()).child = Some(child.id());
            if let Some(out) = child.stdout.take() {
                for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
                    let line = String::from_utf8_lossy(&line);
                    let Some(said) = line.trim_end().strip_prefix("BB ") else { continue };
                    told.lock().unwrap_or_else(|e| e.into_inner()).lines.push(said.to_string());
                    wake();
                }
            }
            match child.wait() {
                Ok(s) if s.success() => Ok(()),
                _ => Err("Blender stopped before it was done.".to_string()),
            }
        }
    };
    if !lock(&told) {
        told.lock().unwrap_or_else(|e| e.into_inner()).end = Some(end);
    }
    wake();
}
/// Sizes things usually have, in metres of height: (a word in the name, at least, at most).
const USUAL: [(&str, f32, f32); 14] = [
    ("chair", 0.5, 1.4),
    ("table", 0.35, 1.2),
    ("desk", 0.6, 1.3),
    ("door", 1.8, 2.5),
    ("window", 0.4, 2.6),
    ("bed", 0.3, 1.4),
    ("sofa", 0.6, 1.2),
    ("cup", 0.05, 0.2),
    ("mug", 0.06, 0.18),
    ("bottle", 0.15, 0.45),
    ("person", 1.4, 2.1),
    ("human", 1.4, 2.1),
    ("car", 1.0, 2.2),
    ("wall", 2.0, 5.0),
];
/// What seems off about one object, if anything.
pub fn odd(name: &str, dx: f32, dy: f32, dz: f32, unapplied: bool) -> Option<String> {
    let low = name.to_lowercase();
    let big = dx.max(dy).max(dz);
    let words: Vec<&str> = low.split(|c: char| !c.is_alphabetic()).collect();
    if let Some((w, lo, hi)) = USUAL.iter().find(|u| words.iter().any(|x| *x == u.0 || x.strip_suffix('s') == Some(u.0)))
        && (dz < *lo * 0.8 || dz > *hi * 1.25)
    {
        return Some(format!("{dz:.2} m tall; a {w} is usually {lo}–{hi} m"));
    }
    if big > 200.0 {
        return Some(format!("{big:.0} m across. Is that meant?"));
    }
    if big > 0.0 && big < 0.004 {
        return Some(format!("only {:.1} mm across", big * 1000.0));
    }
    unapplied.then(|| "its scale isn't applied (Ctrl+A in Blender)".to_string())
}
/// A row of the result: a name, what's said, and how much it matters (0 to 2).
pub fn rows(job: Job, lines: &[String]) -> Vec<(String, String, u8)> {
    let mut out = vec![];
    let num = |s: &str| s.parse::<f32>().unwrap_or(0.0);
    for l in lines {
        let (word, rest) = l.split_once(' ').unwrap_or((l, ""));
        match (job, word) {
            (Job::Size, "obj") => {
                let p: Vec<&str> = rest.splitn(5, ' ').collect();
                let [x, y, z, s, name] = p.as_slice() else { continue };
                let (x, y, z) = (num(x), num(y), num(z));
                let what = format!("{x:.2} × {y:.2} × {z:.2} m");
                match odd(name, x, y, z, *s == "1") {
                    Some(why) => out.push((name.to_string(), format!("{what}: {why}"), if why.starts_with("its scale") { 1 } else { 2 })),
                    None => out.push((name.to_string(), what, 0)),
                }
            }
            (Job::Slow, "total") => {
                let n = num(rest);
                let heavy = if n > 5e6 {
                    2
                } else if n > 1e6 {
                    1
                } else {
                    0
                };
                out.insert(0, ("Triangles in all".into(), thousands(n as u64), heavy));
            }
            (Job::Slow, "mesh") => {
                let (n, rest) = rest.split_once(' ').unwrap_or((rest, ""));
                let (name, notes) = rest.split_once('|').unwrap_or((rest, ""));
                let n = num(n);
                let heavy = if n > 1e6 {
                    2
                } else if n > 200_000.0 || !notes.is_empty() {
                    1
                } else {
                    0
                };
                let notes = if notes.is_empty() { String::new() } else { format!(" · {notes}") };
                out.push((name.to_string(), format!("{} triangles{notes}", thousands(n as u64)), heavy));
            }
            (Job::Slow, "image") => {
                let p: Vec<&str> = rest.splitn(3, ' ').collect();
                let [w, h, name] = p.as_slice() else { continue };
                let (w, h) = (num(w) as u32, num(h) as u32);
                let mb = (w as u64 * h as u64 * 4) / 1_048_576;
                let heavy = if w.max(h) > 4096 {
                    2
                } else if w.max(h) > 2048 {
                    1
                } else {
                    0
                };
                out.push((name.to_string(), format!("texture {w} × {h}, about {mb} MB"), heavy));
            }
            (Job::Slow, "lights") => out.push(("Lights".into(), rest.to_string(), if num(rest) > 20.0 { 1 } else { 0 })),
            (Job::Slow, "engine") => {
                let name = match rest {
                    "CYCLES" => "Cycles",
                    "BLENDER_WORKBENCH" => "Workbench",
                    e if e.contains("EEVEE") => "EEVEE",
                    e => e,
                };
                out.push(("Render engine".into(), name.to_string(), 0))
            }
            (Job::Slow, "res") => out.push(("Picture size".into(), rest.replace(' ', " × "), 0)),
            (Job::Slow, "samples") => out.push(("Samples".into(), rest.to_string(), if num(rest) > 512.0 { 1 } else { 0 })),
            (_, "error") => out.push(("Blender said".into(), rest.to_string(), 2)),
            _ => {}
        }
    }
    if job == Job::Size {
        out.sort_by(|a, b| b.2.cmp(&a.2));
    }
    out
}
fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}
/// The crops a sample test has made: samples, seconds, picture.
pub fn crops(lines: &[String]) -> Vec<(u32, f32, String)> {
    lines
        .iter()
        .filter_map(|l| {
            let p: Vec<&str> = l.strip_prefix("crop ")?.splitn(3, ' ').collect();
            let [n, t, path] = p.as_slice() else { return None };
            Some((n.parse().ok()?, t.parse().ok()?, path.to_string()))
        })
        .collect()
}
pub struct CheckPage {
    job: Job,
    file: Option<String>,
    told: Arc<Mutex<Told>>,
    body: Body,
}
impl CheckPage {
    pub fn new(job: Job) -> CheckPage {
        CheckPage { job, file: None, told: Default::default(), body: Default::default() }
    }
    fn words(&self) -> (&'static str, &'static str, &'static str) {
        match self.job {
            Job::Size => (
                "realsize",
                "Real-size check",
                "Choose a .blend: every object's size in metres, with the odd ones first, such as a chair four metres tall.",
            ),
            Job::Slow => ("slow", "What makes it slow", "Choose a .blend: its heaviest objects, largest textures and render settings."),
            Job::Samples => (
                "samples",
                "Fewest samples",
                "Choose a .blend: the middle of the picture is rendered at 16 to 256 samples, so you can pick the lowest that looks clean. Your file isn't changed.",
            ),
        }
    }
    fn busy(&self) -> bool {
        let t = self.told.lock().unwrap_or_else(|e| e.into_inner());
        self.file.is_some() && t.end.is_none()
    }
    fn start(&mut self, a: &mut App, file: &str) {
        if !file.to_lowercase().ends_with(".blend") || !Path::new(file).is_file() {
            return a.toasts.problem("Choose a .blend file.");
        }
        let Some(exe) = blender::find() else { return a.toasts.problem("Blender isn't installed here.") };
        self.stop();
        let dir = a.data.join("blendcheck");
        let (name, text) = match self.job {
            Job::Size => ("size.py", include_str!("size.py")),
            Job::Slow => ("slow.py", include_str!("slow.py")),
            Job::Samples => ("samples.py", include_str!("samples.py")),
        };
        let script = dir.join(name);
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&script, text)) {
            return a.toasts.problem(format!("A folder for it couldn't be made: {e}"));
        }
        self.file = Some(file.to_string());
        self.told = Default::default();
        self.body = Default::default();
        let (told, wake, file, out) = (self.told.clone(), a.wake.clone(), PathBuf::from(file), dir.to_string_lossy().into_owned());
        let job = move || run(exe, Some(&file), script, vec![out], told, wake);
        if a.testing {
            job();
        } else {
            std::thread::spawn(job);
        }
    }
    fn stop(&mut self) {
        let mut t = self.told.lock().unwrap_or_else(|e| e.into_inner());
        if t.end.is_none()
            && let Some(pid) = t.child
        {
            crate::pc::end_process(pid);
            t.end = Some(Err("Stopped.".into()));
        }
    }
}
impl Drop for CheckPage {
    /// Blender doesn't go on for a page that's gone.
    fn drop(&mut self) {
        self.stop();
    }
}
impl View for CheckPage {
    fn name(&self) -> &'static str {
        self.words().0
    }
    fn state(&self) -> String {
        let t = self.told.lock().unwrap_or_else(|e| e.into_inner());
        let l: Vec<String> = rows(self.job, &t.lines).iter().map(|r| format!("{}: {}", r.0, r.1)).collect();
        format!("{}; {}; {} crops", if t.end.is_some() { "done" } else { "" }, l.join("; "), crops(&t.lines).len())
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
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.start(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("box"), "Choose a .blend".to_string(), Act::Tell(CHOOSE))];
        let busy = self.busy();
        if busy {
            buttons.push((Some("square"), "Stop".to_string(), Act::Tell(STOP)));
        }
        let (_, title, about) = self.words();
        let name = self.file.as_deref().map(paintshop::name_of).unwrap_or_default();
        let mut y = a.page_head(title, &name, buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = (w - edge * 2.0).min(1200.0 * u);
        if self.file.is_none() {
            a.g.text(about, edge, y, font(a.m(15.0, 20.0)).lines(4), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        let (lines, end) = {
            let t = self.told.lock().unwrap_or_else(|e| e.into_inner());
            (t.lines.clone(), t.end.clone())
        };
        if busy {
            let said = match self.job {
                Job::Samples => format!("Rendering… {} of 5 done.", crops(&lines).len()),
                _ => "Blender is looking through it…".to_string(),
            };
            a.g.text(&said, edge, y, font(a.m(15.0, 20.0)), wide, white(0.9));
            y += a.m(30.0, 40.0);
        }
        if let Some(Err(why)) = &end {
            a.g.text(why, edge, y, font(a.m(15.0, 20.0)).lines(2), wide, rgba(255, 140, 120, 1.0));
            y += a.m(30.0, 40.0);
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let all = if self.job == Job::Samples {
            let l = crops(&lines);
            let gap = 16.0 * u;
            let cols = if wide > a.m(900.0, 1300.0) { 3 } else { 2 };
            let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
            let ph = cw * 0.62;
            let each = ph + a.m(36.0, 46.0);
            for (i, (n, secs, path)) in l.iter().enumerate() {
                let cell = r(edge + (i % cols) as f32 * (cw + gap), top + (i / cols) as f32 * (each + gap), cw, ph);
                let key = id(("crop", i));
                a.ui.row = 5 + (i / cols) as u32;
                a.ui.put(&a.g, key, cell, Act::None);
                self.body.at(key, cell.y - top, each);
                a.g.block(cell, 10.0 * u, night(0.4));
                let src = Src::File(path.clone().into(), 0);
                if let Some(p) = a.pics.get(&src, Size::Page) {
                    a.g.image(&p, cell, 10.0 * u, 1.0, (0.5, 0.5));
                }
                a.g.text(
                    &format!("{n} samples · {secs:.1} s for this part"),
                    cell.x + 4.0 * u,
                    cell.bottom() + 8.0 * u,
                    font(a.m(13.0, 17.0)).weight(700),
                    cw,
                    white(0.95),
                );
                a.ring(key, cell, 10.0 * u);
            }
            l.len().div_ceil(cols) as f32 * (each + gap)
        } else {
            let list = rows(self.job, &lines);
            let each = a.m(40.0, 54.0);
            for (i, (name, what, heavy)) in list.iter().enumerate() {
                let cy = top + i as f32 * (each + 4.0 * u);
                let row = r(edge, cy, wide, each);
                let key = id(("check row", i));
                a.ui.row = 5 + i as u32;
                a.ui.put(&a.g, key, row, Act::None);
                self.body.at(key, cy - top, each + 4.0 * u);
                if cy > h || row.bottom() < y - each {
                    continue;
                }
                a.g.block(row, 8.0 * u, white(if a.ui.lit(key) { 0.12 } else { 0.05 }));
                let colour = [white(0.35), rgba(250, 190, 80, 1.0), rgba(255, 115, 100, 1.0)][*heavy as usize];
                a.g.block(r(row.x, row.y, 4.0 * u, each), 2.0 * u, colour);
                let ty = cy + each / 2.0 - a.m(9.0, 12.0);
                a.g.text(name, row.x + 16.0 * u, ty, font(a.m(14.0, 18.0)).weight(700), wide * 0.3, white(0.97));
                a.g.text(what, row.x + wide * 0.33, ty, font(a.m(13.0, 17.0)), wide * 0.65, white(0.85));
                a.ring(key, row, 8.0 * u);
            }
            list.len() as f32 * (each + 4.0 * u)
        };
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose a .blend", false, &[("Blender files", "*.blend")], false, None).into_iter().next() {
                    self.start(a, &f);
                }
            }
            STOP => {
                self.stop();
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
    fn odd_sizes_are_found() {
        assert!(odd("Chair.001", 1.0, 1.0, 4.0, false).unwrap().contains("4.00 m tall"));
        assert!(odd("Armchair", 1.0, 1.0, 1.0, false).is_none());
        assert!(odd("Cube", 1.0, 1.0, 1.0, true).unwrap().contains("scale"));
        assert!(odd("Cube", 500.0, 1.0, 1.0, false).is_some());
        let l = vec!["obj 1.0 1.0 1.0 0 Cube".to_string(), "obj 0.5 0.5 9.0 0 door".to_string()];
        assert_eq!(rows(Job::Size, &l)[0].0, "door");
        assert_eq!(thousands(1234567), "1,234,567");
        assert_eq!(crops(&["crop 64 3.5 C:/x y/s.png".to_string()]), vec![(64, 3.5, "C:/x y/s.png".to_string())]);
    }
}
