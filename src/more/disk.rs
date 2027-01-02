//! Looking after your files and laptop. Nothing is deleted: moves can be put back, and empty folders can be made again.
use crate::{app::*, base::amount, gfx::*, laptop::files::beside, pages::*, sounds::Sound, ui::*};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::mpsc,
};

const PICK: u32 = 100;
const FOLDER: u32 = 1;
const ACT: u32 = 2;
const BACK: u32 = 3;
const SECOND: u32 = 4;
const ROW: u32 = 1000;

pub const JOBS: [(&str, &str); 11] = [
    ("Big files", "What fills the drive."),
    ("Folder sizes", "Which folders take the space."),
    ("Old downloads", "Files untouched for months."),
    ("Downloads sorter", "Pictures, films, music and papers into folders, and back."),
    ("Empty folders", "Folders with nothing in them."),
    ("Long names finder", "Paths too long for some programs."),
    ("Startup programs", "What starts with Windows."),
    ("Checksum", "Check a file arrived whole."),
    ("Zip and unzip", "Pack or open without another program."),
    ("IP and computer name", "For the NAS and friends."),
    ("Folder compare", "What's in one folder and not the other."),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub title: String,
    pub under: String,
    pub path: Option<PathBuf>,
    pub copy: Option<String>,
}
fn line(title: impl Into<String>, under: impl Into<String>, path: Option<&Path>) -> Line {
    Line { title: title.into(), under: under.into(), path: path.map(Path::to_path_buf), copy: None }
}
fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}
pub fn size(b: u64) -> String {
    match b {
        b if b >= 1 << 30 => format!("{:.1} GB", b as f64 / (1u64 << 30) as f64),
        b if b >= 1 << 20 => format!("{:.0} MB", b as f64 / (1u64 << 20) as f64),
        b if b >= 1 << 10 => format!("{:.0} KB", b as f64 / 1024.0),
        b => format!("{b} B"),
    }
}
/// Every file under a folder, with its size and age in days. Stops at a sensible number, and skips links.
pub fn walk(root: &Path, most: usize, out: &mut Vec<(PathBuf, u64, u64)>) {
    let mut doors = vec![root.to_path_buf()];
    let now = std::time::SystemTime::now();
    while let Some(d) = doors.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(t) = e.file_type() else { continue };
            if t.is_symlink() {
                continue;
            }
            if t.is_dir() {
                doors.push(e.path());
            } else if let Ok(m) = e.metadata() {
                let age = m.modified().ok().and_then(|t| now.duration_since(t).ok()).map_or(0, |d| d.as_secs() / 86400);
                out.push((e.path(), m.len(), age));
                if out.len() >= most {
                    return;
                }
            }
        }
    }
}
/// The folder a file of this kind goes to.
pub fn shelf_for(file: &Path) -> Option<&'static str> {
    let e = file.extension()?.to_string_lossy().to_lowercase();
    Some(match e.as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "bmp" | "tif" | "tiff" | "svg" | "psd" => "Pictures",
        "mp4" | "mkv" | "mov" | "avi" | "webm" => "Videos",
        "mp3" | "wav" | "flac" | "m4a" | "ogg" | "wma" => "Music",
        "pdf" | "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" | "txt" | "md" | "csv" => "Documents",
        "zip" | "7z" | "rar" | "tar" | "gz" => "Archives",
        "exe" | "msi" | "msix" => "Installers",
        "blend" | "glb" | "gltf" | "obj" | "fbx" | "stl" => "3D",
        _ => return None,
    })
}
/// What the sorter would move: (from, to), never over anything.
pub fn plan(folder: &Path) -> Vec<(PathBuf, PathBuf)> {
    let mut out = vec![];
    for e in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let p = e.path();
        if !p.is_file() || name(&p).starts_with('.') || name(&p).ends_with(".crdownload") || name(&p).ends_with(".part") {
            continue;
        }
        if let Some(shelf) = shelf_for(&p) {
            let to = folder.join(shelf).join(name(&p));
            let to = if to.exists() { beside(&to, "", &p.extension().unwrap_or_default().to_string_lossy()) } else { to };
            out.push((p, to));
        }
    }
    out.sort();
    out
}
/// Folders left as they are: dot folders (git and editors need their empty ones) and hidden or system ones.
fn kept(p: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;
    name(p).starts_with('.') || std::fs::symlink_metadata(p).is_ok_and(|m| m.file_attributes() & (0x2 | 0x4) != 0)
}
/// Moving or removing things here could break the notes or the app itself.
pub fn guarded(folder: &Path, notes: &Path, own: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
    let f = plain(folder);
    let within = |a: &str, b: &str| a == b || a.starts_with(&format!("{b}\\"));
    [notes, own].iter().any(|k| within(&f, &plain(k)) || within(&plain(k), &f))
        || ["windows", "program files", "program files (x86)", "programdata", "appdata"].iter().any(|n| f.split('\\').any(|c| c == *n))
        || f.len() <= 3
}
pub fn empty_folders(root: &Path) -> Vec<PathBuf> {
    fn visit(d: &Path, depth: u32, out: &mut Vec<PathBuf>) -> bool {
        let mut empty = true;
        let Ok(list) = std::fs::read_dir(d) else { return false };
        for e in list.flatten() {
            let real_dir = e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()) && !kept(&e.path());
            if !real_dir || depth == 0 || !visit(&e.path(), depth - 1, out) {
                empty = false;
            }
        }
        if empty {
            out.push(d.to_path_buf());
        }
        empty
    }
    let mut out = vec![];
    for e in std::fs::read_dir(root).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir() && !t.is_symlink()) && !kept(&e.path()) {
            visit(&e.path(), 12, &mut out);
        }
    }
    out
}
fn command(program: &str, args: &[&std::ffi::OsStr]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let system = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32");
    let o = std::process::Command::new(system.join(program))
        .args(args)
        .stdin(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).into_owned())
}
fn startup() -> Vec<Line> {
    let mut out = vec![];
    for hive in ["HKCU", "HKLM"] {
        let key = format!("{hive}\\Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let Some(text) = command("reg.exe", &["query".as_ref(), key.as_ref()]) else { continue };
        for l in text.lines() {
            if let Some((n, rest)) = l.trim().split_once("    REG_") {
                let value = rest.split_once("    ").map_or("", |x| x.1);
                out.push(line(n.trim(), format!("{} · {value}", if hive == "HKCU" { "For you" } else { "For everyone" }), None));
            }
        }
    }
    if let Some(a) = std::env::var_os("APPDATA") {
        let folder = PathBuf::from(a).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
        for e in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            if !name(&e.path()).eq_ignore_ascii_case("desktop.ini") {
                out.push(line(name(&e.path()), "In your Startup folder", Some(&e.path())));
            }
        }
    }
    out
}
fn report(job: &str, folder: &Path, other: Option<&Path>) -> Vec<Line> {
    let mut files = vec![];
    match job {
        "Big files" => {
            walk(folder, 200_000, &mut files);
            files.sort_by(|a, b| b.1.cmp(&a.1));
            files
                .iter()
                .take(60)
                .map(|f| {
                    line(
                        name(&f.0),
                        format!("{} · {}", size(f.1), f.0.parent().map(|p| p.display().to_string()).unwrap_or_default()),
                        Some(&f.0),
                    )
                })
                .collect()
        }
        "Folder sizes" => {
            walk(folder, 300_000, &mut files);
            let mut by: BTreeMap<PathBuf, (u64, u64)> = BTreeMap::new();
            for f in &files {
                let top = f.0.strip_prefix(folder).ok().and_then(|r| {
                    let mut c = r.components();
                    let first = c.next()?;
                    c.next().map(|_| folder.join(first))
                });
                let e = by.entry(top.unwrap_or_else(|| folder.to_path_buf())).or_default();
                e.0 += f.1;
                e.1 += 1;
            }
            let all: u64 = by.values().map(|v| v.0).sum();
            let mut l: Vec<(PathBuf, (u64, u64))> = by.into_iter().collect();
            l.sort_by(|a, b| b.1.0.cmp(&a.1.0));
            l.iter()
                .map(|(p, (s, n))| {
                    let title = if p == folder { "Files right here".to_string() } else { name(p) };
                    line(title, format!("{} · {}% · {}", size(*s), s * 100 / all.max(1), amount(*n as usize, "file")), Some(p))
                })
                .collect()
        }
        "Old downloads" => {
            walk(folder, 100_000, &mut files);
            files.retain(|f| f.2 > 90);
            files.sort_by(|a, b| b.2.cmp(&a.2));
            files.iter().take(200).map(|f| line(name(&f.0), format!("{} months old · {}", f.2 / 30, size(f.1)), Some(&f.0))).collect()
        }
        "Downloads sorter" => plan(folder)
            .iter()
            .map(|(from, to)| line(name(from), format!("→ {}", to.parent().map(name).unwrap_or_default()), Some(from)))
            .collect(),
        "Empty folders" => empty_folders(folder).iter().map(|p| line(name(p), p.display().to_string(), Some(p))).collect(),
        "Long names finder" => {
            walk(folder, 300_000, &mut files);
            let mut long: Vec<(usize, &PathBuf)> = files.iter().map(|f| (f.0.as_os_str().len(), &f.0)).filter(|f| f.0 > 240).collect();
            long.sort_by(|a, b| b.cmp(a));
            long.iter().take(100).map(|(n, p)| line(name(p), format!("{n} characters · {}", p.display()), Some(p))).collect()
        }
        "Folder compare" => {
            let Some(other) = other else { return vec![] };
            let side = |root: &Path| -> BTreeMap<String, u64> {
                let mut f = vec![];
                walk(root, 100_000, &mut f);
                f.into_iter().filter_map(|(p, s, _)| Some((p.strip_prefix(root).ok()?.to_string_lossy().into_owned(), s))).collect()
            };
            let (a, b) = (side(folder), side(other));
            let mut out = vec![];
            for (f, s) in &a {
                match b.get(f) {
                    None => out.push(line(f.clone(), format!("Only in {} · {}", name(folder), size(*s)), Some(&folder.join(f)))),
                    Some(t) if t != s => {
                        out.push(line(f.clone(), format!("Different size: {} and {}", size(*s), size(*t)), Some(&folder.join(f))))
                    }
                    _ => {}
                }
            }
            for (f, s) in &b {
                if !a.contains_key(f) {
                    out.push(line(f.clone(), format!("Only in {} · {}", name(other), size(*s)), Some(&other.join(f))));
                }
            }
            out.truncate(500);
            out
        }
        _ => vec![],
    }
}
/// Puts files back where the sorter took them from, if nothing is there now.
pub fn move_back(moves: &[(PathBuf, PathBuf)]) -> usize {
    moves.iter().filter(|(from, to)| !from.exists() && std::fs::rename(to, from).is_ok()).count()
}
pub struct DiskPage {
    on: usize,
    folder: Option<PathBuf>,
    other: Option<PathBuf>,
    rows: Vec<Line>,
    working: Option<mpsc::Receiver<Vec<Line>>>,
    /// Files being checked or packed, and for which tool.
    jobs: Vec<(usize, mpsc::Receiver<Line>)>,
    stale: bool,
    moved: Vec<(PathBuf, PathBuf)>,
    removed: Vec<PathBuf>,
    /// Files are being moved right now.
    busy: bool,
    body: Body,
}
impl DiskPage {
    pub fn new(which: Option<&str>) -> DiskPage {
        let on = which.and_then(|w| JOBS.iter().position(|j| j.0 == w)).unwrap_or(0);
        DiskPage {
            on,
            folder: None,
            other: None,
            rows: vec![],
            working: None,
            jobs: vec![],
            stale: true,
            moved: vec![],
            removed: vec![],
            busy: false,
            body: Default::default(),
        }
    }
    fn job(&self) -> &'static str {
        JOBS[self.on].0
    }
    fn wants_folder(&self) -> bool {
        !matches!(self.job(), "Startup programs" | "Checksum" | "Zip and unzip" | "IP and computer name")
    }
    fn start(&mut self, a: &mut App) {
        self.stale = false;
        self.working = None;
        self.rows.clear();
        self.body = Default::default();
        if self.folder.is_none() {
            let d = if a.testing {
                Some(a.data.join("downloads"))
            } else {
                std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Downloads"))
            };
            self.folder = d.filter(|d| d.is_dir());
        }
        match self.job() {
            "Startup programs" if a.testing => self.rows = vec![line("A sample program", "For you", None)],
            "Startup programs" => {
                let (send, got) = mpsc::channel();
                let wake = a.wake.clone();
                std::thread::spawn(move || {
                    let _ = send.send(startup());
                    wake();
                });
                self.working = Some(got);
            }
            "IP and computer name" => {
                let ip = std::net::UdpSocket::bind("0.0.0.0:0")
                    .and_then(|s| {
                        s.connect("192.0.2.1:9")?;
                        s.local_addr()
                    })
                    .map_or_else(|_| "Not connected".to_string(), |a| a.ip().to_string());
                let computer = std::env::var("COMPUTERNAME").unwrap_or_default();
                for (t, v) in [("Your address on this network", ip), ("Computer name", computer)] {
                    self.rows.push(Line { title: v.clone(), under: t.into(), path: None, copy: Some(v) });
                }
            }
            "Checksum" | "Zip and unzip" => {}
            job => {
                let Some(folder) = self.folder.clone() else { return };
                let other = self.other.clone();
                if a.testing {
                    self.rows = report(job, &folder, other.as_deref());
                    return;
                }
                let (send, got) = mpsc::channel();
                let wake = a.wake.clone();
                std::thread::spawn(move || {
                    let _ = send.send(report(job, &folder, other.as_deref()));
                    wake();
                });
                self.working = Some(got);
            }
        }
    }
    fn act(&mut self, a: &mut App) {
        if matches!(self.job(), "Downloads sorter" | "Empty folders")
            && let Some(f) = &self.folder
            && guarded(f, &a.v.root, &a.data)
            && !a.testing
        {
            return a.toasts.problem("That folder holds notes, programs or Windows itself, so nothing there is moved or removed.");
        }
        match self.job() {
            "Downloads sorter" => {
                let Some(folder) = self.folder.clone() else { return };
                let work = move || -> Vec<(PathBuf, PathBuf)> {
                    let there = |p: &Path| std::fs::create_dir_all(p).is_ok();
                    plan(&folder)
                        .into_iter()
                        .filter(|(from, to)| to.parent().is_some_and(there) && !to.exists() && std::fs::rename(from, to).is_ok())
                        .collect()
                };
                self.aside(a, work, |v, a, moved| {
                    a.toasts.plain(format!("{} moved. “Put them back” undoes it.", amount(moved.len(), "file")));
                    v.moved.extend(moved);
                });
            }
            "Empty folders" => {
                let Some(folder) = self.folder.clone() else { return };
                let work =
                    move || -> Vec<PathBuf> { empty_folders(&folder).into_iter().filter(|p| std::fs::remove_dir(p).is_ok()).collect() };
                self.aside(a, work, |v, a, gone| {
                    a.toasts.plain(format!("{} removed. “Put them back” makes them again.", amount(gone.len(), "empty folder")));
                    v.removed.extend(gone);
                });
            }
            "Checksum" => {
                let Some(f) = a.os.choose("Choose a file", false, &[("Any file", "*.*")], false, None).into_iter().next() else { return };
                self.check(a, &f);
            }
            "Zip and unzip" => {
                let files = a.os.choose("Choose files to pack, or a .zip to open", false, &[("Any file", "*.*")], true, None);
                if !files.is_empty() {
                    self.pack(a, &files);
                }
            }
            _ => {}
        }
    }
    /// Does something with many files away from the screen, then tells what came of it. If the page was closed meanwhile, a new one opens,
    /// so it can still be put back.
    fn aside<T: Send + 'static>(
        &mut self,
        a: &mut App,
        work: impl FnOnce() -> T + Send + 'static,
        then: impl FnOnce(&mut DiskPage, &mut App, T) + Send + 'static,
    ) {
        let end = |v: &mut DiskPage, a: &mut App, got: T| {
            then(v, a, got);
            a.sound(Sound::Saved);
            v.stale = true;
        };
        if a.testing {
            return end(self, a, work());
        }
        if std::mem::replace(&mut self.busy, true) {
            return;
        }
        let on = self.job();
        a.in_background(move || {
            let got = work();
            Box::new(move |a: &mut App| {
                if a.with_view::<DiskPage, _>(|_, _| ()).is_none() {
                    a.page(DiskPage::new(Some(on)));
                }
                a.with_view::<DiskPage, _>(|v, a| {
                    v.busy = false;
                    end(v, a, got);
                });
            })
        });
    }
    /// Runs a slow job away from the screen. What it returns goes on top of what's listed.
    fn away(&mut self, a: &mut App, work: impl FnOnce() -> Line + Send + 'static) {
        if a.testing {
            self.rows.insert(0, work());
            return;
        }
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send(work());
            wake();
        });
        self.jobs.push((self.on, got));
        a.toasts.plain("Working on it…");
    }
    fn check(&mut self, a: &mut App, f: &str) {
        let path = PathBuf::from(f);
        let clip = a.os.paste().trim().to_lowercase();
        self.away(a, move || {
            let said = command("certutil.exe", &["-hashfile".as_ref(), path.as_os_str(), "SHA256".as_ref()]);
            let Some(hash) = said.and_then(|t| t.lines().nth(1).map(|l| l.replace(' ', ""))).filter(|h| h.len() == 64) else {
                return line(name(&path), "That file couldn't be read.", None);
            };
            let verdict = if clip.len() == 64 {
                if clip == hash { " · matches what you copied" } else { " · does NOT match what you copied" }
            } else {
                ""
            };
            Line { title: hash.clone(), under: format!("SHA-256 of {}{verdict}", name(&path)), path: None, copy: Some(hash) }
        });
    }
    fn pack(&mut self, a: &mut App, files: &[String]) {
        let files = files.to_vec();
        self.away(a, move || {
            let first = PathBuf::from(&files[0]);
            let folder = first.parent().map(Path::to_path_buf).unwrap_or_default();
            let made = if files.len() == 1 && first.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")) {
                let stem = first.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let into = (1..100).map(|i| folder.join(if i == 1 { stem.clone() } else { format!("{stem} {i}") })).find(|p| !p.exists());
                into.filter(|into| {
                    let good = std::fs::create_dir(into).is_ok()
                        && command("tar.exe", &["-xf".as_ref(), first.as_os_str(), "-C".as_ref(), into.as_os_str()]).is_some();
                    if !good {
                        // (Only if nothing came out of it.)
                        let _ = std::fs::remove_dir(into);
                    }
                    good
                })
            } else {
                let out = beside(&first, "", "zip");
                let mut args: Vec<std::ffi::OsString> = vec!["-a".into(), "-cf".into(), out.clone().into_os_string()];
                for f in files.iter().map(Path::new) {
                    // Each from its own folder. A name that begins with - or @ would mean something else to tar.
                    args.extend(["-C".into(), f.parent().unwrap_or(&folder).as_os_str().to_os_string()]);
                    let own = f.file_name().unwrap_or_default();
                    let odd = own.to_string_lossy().starts_with(['-', '@']);
                    args.push(if odd { Path::new(".").join(own).into_os_string() } else { own.to_os_string() });
                }
                let args: Vec<&std::ffi::OsStr> = args.iter().map(|s| s.as_os_str()).collect();
                command("tar.exe", &args).map(|_| out)
            };
            match made {
                Some(p) => line(name(&p), format!("Made in {}", folder.display()), Some(&p)),
                None => line("That couldn't be done.", "The files may be in use, or the zip damaged.", None),
            }
        });
    }
}
impl View for DiskPage {
    fn name(&self) -> &'static str {
        "disk"
    }
    fn state(&self) -> String {
        format!(
            "{}: {} rows; {}",
            self.job(),
            self.rows.len(),
            self.rows.iter().take(4).map(|r| format!("{} {}", r.title, r.under)).collect::<Vec<_>>().join(", ")
        )
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Show"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        match self.job() {
            "Checksum" => paths.iter().for_each(|p| self.check(a, p)),
            "Zip and unzip" => self.pack(a, paths),
            _ => {
                let Some(p) = paths.first().map(PathBuf::from) else { return true };
                self.folder = Some(if p.is_dir() { p } else { p.parent().map(Path::to_path_buf).unwrap_or_default() });
                self.stale = true;
            }
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        if self.stale {
            self.start(a);
        }
        if let Some(r) = self.working.as_ref().and_then(|r| r.try_recv().ok()) {
            self.rows = r;
            self.working = None;
        }
        let (mut done, on) = (vec![], self.on);
        self.jobs.retain(|(of, r)| match r.try_recv() {
            Ok(l) => {
                done.push((*of, l));
                false
            }
            Err(e) => e == mpsc::TryRecvError::Empty,
        });
        for (of, l) in done {
            if of == on {
                self.rows.insert(0, l);
            } else {
                a.toasts.plain(format!("{}: {}", JOBS[of].0, l.title));
            }
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let job = self.job();
        let mut buttons = vec![];
        if self.wants_folder() {
            buttons.push((Some("folder"), "Choose a folder".to_string(), Act::Tell(FOLDER)));
        }
        match job {
            "Folder compare" => buttons.push((Some("folder"), "The other one".to_string(), Act::Tell(SECOND))),
            "Downloads sorter" if !self.moved.is_empty() => buttons.push((Some("repeat"), "Put them back".to_string(), Act::Tell(BACK))),
            "Downloads sorter" if !self.rows.is_empty() => buttons.push((Some("arrow-down"), "Move them".to_string(), Act::Tell(ACT))),
            "Empty folders" if !self.removed.is_empty() => buttons.push((Some("repeat"), "Put them back".to_string(), Act::Tell(BACK))),
            "Empty folders" if !self.rows.is_empty() => buttons.push((Some("trash-2"), "Remove them".to_string(), Act::Tell(ACT))),
            "Checksum" => buttons.push((Some("file-text"), "Choose a file".to_string(), Act::Tell(ACT))),
            "Zip and unzip" => buttons.push((Some("archive"), "Choose files".to_string(), Act::Tell(ACT))),
            _ => {}
        }
        let about = match (&self.folder, self.wants_folder()) {
            (Some(f), true) => format!("{} In {}.", JOBS[self.on].1, f.display()),
            _ => JOBS[self.on].1.to_string(),
        };
        let y = a.page_head("Files and laptop", &about, buttons);
        let wide = w - edge * 2.0;
        let names: Vec<String> = JOBS.iter().map(|j| j.0.to_string()).collect();
        let y = crate::lore::pages::chips(a, "disk", edge, y, wide, &names, self.on, PICK, 3);
        a.ui.fallback = id(("page button", 0));
        let wide = wide.min(1200.0 * u);
        if self.rows.is_empty() {
            let t = if self.working.is_some() || !self.jobs.is_empty() {
                "Looking…"
            } else if self.wants_folder() && self.folder.is_none() {
                "Choose a folder to look in."
            } else if matches!(job, "Checksum" | "Zip and unzip") {
                "Choose files, or drop them here."
            } else {
                "Nothing found."
            };
            a.g.text(t, edge, y + 10.0 * u, font(a.m(15.0, 20.0)), wide, QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let each = a.m(52.0, 68.0);
        for (i, r_) in self.rows.iter().enumerate() {
            let cy = top + i as f32 * (each + 6.0 * u);
            let card = r(edge, cy, wide, each);
            let key = id(("disk row", i));
            self.body.at(key, cy - top, cy - top + each + 6.0 * u);
            if i > 0 && !self.body.near(a, key, cy - top, cy - top + each) {
                continue;
            }
            a.ui.row = 20 + i as u32;
            a.ui.put(&a.g, key, card, Act::Tell(ROW + i as u32));
            if cy > h || card.bottom() < y - each {
                continue;
            }
            a.g.block(card, 10.0 * u, white(if a.ui.lit(key) { 0.12 } else { 0.05 }));
            a.g.text(&r_.title, card.x + 16.0 * u, cy + 7.0 * u, font(a.m(13.5, 18.0)).weight(700), wide - 32.0 * u, white(0.97));
            a.g.text(&r_.under, card.x + 16.0 * u, cy + each / 2.0 + 2.0 * u, font(a.m(12.0, 15.0)), wide - 32.0 * u, QUIET);
            a.ring(key, card, 10.0 * u);
        }
        let all = self.rows.len() as f32 * (each + 6.0 * u);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            FOLDER | SECOND => {
                if let Some(f) = a.os.choose("Choose a folder", true, &[], false, None).into_iter().next() {
                    if n == SECOND {
                        self.other = Some(f.into());
                    } else {
                        self.folder = Some(f.into());
                        self.moved.clear();
                        self.removed.clear();
                    }
                    self.stale = true;
                }
            }
            ACT => self.act(a),
            BACK => {
                // What can't go back now stays on the list, so you can try again.
                let (had, left) = if self.job() == "Empty folders" {
                    let had = self.removed.len();
                    self.removed.retain(|p| std::fs::create_dir_all(p).is_err());
                    (had, self.removed.len())
                } else {
                    let had = self.moved.len();
                    move_back(&self.moved);
                    self.moved.retain(|m| m.1.exists());
                    (had, self.moved.len())
                };
                if left > 0 {
                    a.toasts
                        .problem(format!("{} put back. {left} couldn't be: something has the old name now, or it's in use.", had - left));
                } else {
                    a.toasts.plain(format!("{had} put back."));
                }
                self.stale = true;
            }
            n if n >= ROW => {
                let Some(r) = self.rows.get((n - ROW) as usize).cloned() else { return };
                if let Some(c) = r.copy {
                    a.copy_text(&c, "it");
                } else if let Some(p) = r.path {
                    a.os.reveal(&p);
                }
                a.sound(Sound::Select);
            }
            n if n >= PICK => {
                self.on = (n - PICK) as usize % JOBS.len();
                self.moved.clear();
                self.removed.clear();
                self.stale = true;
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
    fn sorting_and_empties_can_be_undone() {
        let d = std::env::temp_dir().join(format!("bb-disk-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("empty/inner")).unwrap();
        std::fs::write(d.join("a.jpg"), b"x").unwrap();
        std::fs::write(d.join("b.xyz"), b"x").unwrap();
        let p = plan(&d);
        assert_eq!(p.len(), 1);
        assert!(p[0].1.ends_with("Pictures/a.jpg"));
        std::fs::create_dir_all(p[0].1.parent().unwrap()).unwrap();
        std::fs::rename(&p[0].0, &p[0].1).unwrap();
        assert_eq!(move_back(&p), 1);
        assert!(d.join("a.jpg").exists());
        let e = empty_folders(&d);
        assert!(e.iter().any(|p| p.ends_with("inner")) && e.iter().any(|p| p.ends_with("empty")));
        assert_eq!(size(3 * 1024 * 1024), "3 MB");
        let (v, o) = (Path::new("C:/Users/x/Vault"), Path::new("C:/Apps/Bird/data"));
        assert!(guarded(v, v, o) && guarded(Path::new("C:/Users/x"), v, o) && guarded(Path::new("C:/"), v, o));
        assert!(guarded(Path::new("C:/Windows/Temp"), v, o) && !guarded(Path::new("C:/Users/x/Downloads"), v, o));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
