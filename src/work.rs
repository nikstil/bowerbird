//! The work shelf: your latest Blender and Photoshop files, with their pictures, one press away.
use crate::{app::*, base::*, boxes::Options, gfx::*, pages::Body, pics::*, sounds::Sound, ui::*};
use std::{
    fs,
    io::{Read, Seek},
    path::{Path, PathBuf},
    sync::mpsc,
};

/// The kinds of files that are work of yours, and what they're called.
const KINDS: [(&str, &str); 8] = [
    ("blend", "Blender"),
    ("psd", "Photoshop"),
    ("psb", "Photoshop"),
    ("ai", "Illustrator"),
    ("indd", "InDesign"),
    ("kra", "Krita"),
    ("clip", "Clip Studio"),
    ("procreate", "Procreate"),
];
/// How many the shelf holds.
const SHOWN: usize = 60;

pub fn kind_of(p: &Path) -> Option<&'static str> {
    let e = p.extension()?.to_str()?.to_lowercase();
    KINDS.iter().find(|k| k.0 == e).map(|k| k.1)
}

#[derive(Clone)]
pub struct Work {
    pub path: PathBuf,
    /// Seconds since 1970, in your own time.
    pub time: i64,
    /// Its picture: the one inside the file, or else what Windows shows for it.
    pub picture: Src,
}

/// Every piece of work under these folders, the newest first. It never goes more than six folders down.
pub fn look(folders: &[PathBuf], also: &[PathBuf]) -> Vec<(PathBuf, std::time::SystemTime)> {
    let mut found: Vec<(PathBuf, std::time::SystemTime)> = vec![];
    let mut seen = 0;
    let mut waiting: Vec<(PathBuf, u8)> = folders.iter().map(|f| (f.clone(), 0)).collect();
    while let Some((dir, deep)) = waiting.pop() {
        let Ok(list) = fs::read_dir(&dir) else { continue };
        for e in list.flatten() {
            seen += 1;
            let Ok(kind) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() {
                if deep < 6 && !name.starts_with('.') && !matches!(name.as_str(), "appdata" | "node_modules" | "target" | "$recycle.bin") {
                    waiting.push((e.path(), deep + 1));
                }
            } else if kind_of(&e.path()).is_some()
                && let Ok(t) = e.metadata().and_then(|m| m.modified())
            {
                found.push((e.path(), t));
            }
        }
        if seen > 60_000 {
            break;
        }
    }
    for p in also {
        if kind_of(p).is_some()
            && !found.iter().any(|f| f.0 == *p)
            && let Ok(t) = p.metadata().and_then(|m| m.modified())
        {
            found.push((p.clone(), t));
        }
    }
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    found.truncate(SHOWN);
    found
}

/// What Blender says you had open lately.
fn blender_recent() -> Vec<PathBuf> {
    let Some(base) = std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Blender Foundation").join("Blender")) else {
        return vec![];
    };
    let mut list = vec![];
    for v in fs::read_dir(base).into_iter().flatten().flatten() {
        if let Ok(t) = fs::read_to_string(v.path().join("config").join("recent-files.txt")) {
            list.extend(t.lines().map(|l| PathBuf::from(l.trim())).filter(|p| p.is_absolute()));
        }
    }
    list
}

/// The small picture Photoshop keeps inside its own files, as a JPEG.
pub fn psd_picture(path: &Path) -> Option<Vec<u8>> {
    let mut f = fs::File::open(path).ok()?;
    let mut head = [0u8; 30];
    f.read_exact(&mut head).ok()?;
    if &head[..4] != b"8BPS" {
        return None;
    }
    // After the head come the colours, and then what the file says about itself.
    let colours = u32::from_be_bytes(head[26..30].try_into().ok()?);
    f.seek(std::io::SeekFrom::Current(colours as i64)).ok()?;
    let mut n = [0u8; 4];
    f.read_exact(&mut n).ok()?;
    let long = u32::from_be_bytes(n).min(16 << 20) as usize;
    let mut all = vec![0; long];
    f.read_exact(&mut all).ok()?;
    let mut at = 0;
    while all.get(at..at + 4) == Some(b"8BIM") {
        let id = u16::from_be_bytes(all.get(at + 4..at + 6)?.try_into().ok()?);
        let name = 1 + *all.get(at + 6)? as usize;
        let from = at + 6 + name + name % 2;
        let size = u32::from_be_bytes(all.get(from..from + 4)?.try_into().ok()?) as usize;
        let data = all.get(from + 4..(from + 4).checked_add(size)?)?;
        if id == 1036 && data.len() > 28 {
            return Some(data[28..].to_vec());
        }
        at = from + 4 + size + size % 2;
    }
    None
}

/// Where your work is looked for.
pub fn folders(vault: &Path) -> Vec<PathBuf> {
    let mut all = vec![];
    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for f in ["Desktop", "Documents", "Pictures", "Downloads", "SynologyDrive"] {
            all.push(home.join(f));
            all.push(home.join("OneDrive").join(f));
        }
    }
    all.push(vault.to_path_buf());
    all
}

/// Looks for work, and gets each one's picture. The pictures out of Photoshop files are kept in `cache`.
fn gather(folders: Vec<PathBuf>, also: Vec<PathBuf>, cache: PathBuf, local: i64) -> Vec<Work> {
    look(&folders, &also)
        .into_iter()
        .map(|(path, t)| {
            let time = t.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            let mut picture = Src::Thumb(path.clone());
            if kind_of(&path) == Some("Photoshop") {
                let name = format!("{:x}-{time}.jpg", crate::ui::kept_id(("psd", &path)));
                let file = cache.join(name);
                if !file.exists()
                    && let Some(jpg) = psd_picture(&path)
                {
                    let _ = fs::create_dir_all(&cache).and_then(|_| fs::write(&file, jpg));
                }
                if file.exists() {
                    picture = Src::File(file, time);
                }
            }
            Work { path, time: time + local, picture }
        })
        .collect()
}

#[derive(Default)]
pub struct WorkPage {
    body: Body,
    list: Vec<Work>,
    coming: Option<mpsc::Receiver<Vec<Work>>>,
    begun: bool,
}

fn key_of(w: &Work) -> u64 {
    id(("work", &w.path))
}

impl WorkPage {
    fn read(&mut self, a: &App) {
        let extra = a.s.shelf_folders.iter().map(PathBuf::from);
        let (mut folders, also): (Vec<PathBuf>, Vec<PathBuf>) = (extra.collect(), vec![]);
        let cache = a.data.join("work");
        // What the file's clock says, turned into yours.
        let local = a.now - std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(a.now, |d| d.as_secs() as i64);
        let local = (local as f64 / 900.0).round() as i64 * 900;
        // A test looks only where it's told.
        if !a.os.real {
            self.list = gather(folders, also, cache, local);
            return;
        }
        folders.extend(crate::work::folders(&a.v.root));
        let (send, get) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = send.send(gather(folders, blender_recent(), cache, local));
        });
        self.coming = Some(get);
    }
    fn on(&self, a: &App) -> Option<usize> {
        self.list.iter().position(|w| key_of(w) == a.ui.focus)
    }
    fn open(&self, a: &mut App, i: usize) {
        let Some(w) = self.list.get(i) else { return };
        let p = w.path.to_string_lossy().into_owned();
        a.s.add("work opened");
        a.sound(Sound::Open);
        a.toasts.with("external-link", format!("Opening {}", crate::vault::last(&p)), Act::None);
        a.open_outside(&p);
    }
    fn options(&self, a: &mut App, i: usize) {
        let Some(w) = self.list.get(i) else { return };
        let path = w.path.clone();
        let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
        let mut o = Options::new(&name, a.options_place(true));
        let p = path.clone();
        o.add("external-link", "Open it", move |a| a.open_outside(&p.to_string_lossy()));
        let p = path.clone();
        o.add("folder-open", "Show it in its folder", move |a| a.os.reveal(&p));
        let p = path.clone();
        let kept = a.keeps_copies(&path);
        o.add("history", if kept { "Stop keeping copies" } else { "Keep safe copies" }, move |a| a.toggle_copies(&p));
        o.add("folder-plus", "Look in another folder too…", |a| a.add_shelf_folder());
        a.open(o);
    }
}

impl App {
    pub fn open_work(&mut self) {
        self.s.add("work");
        self.open(WorkPage::default());
    }
    fn add_shelf_folder(&mut self) {
        let f = crate::boxes::Form::new("work folder", "Look in another folder", "Add")
            .icon("folder-plus")
            .field("D:\\Art", 1)
            .says(|_, f| {
                let p = f.text(0).trim().trim_matches('"').to_string();
                if p.is_empty() || Path::new(&p).is_dir() {
                    "Its Blender and Photoshop files join the shelf.".into()
                } else {
                    "There's no folder there.".into()
                }
            })
            .save(|a, f| {
                let p = f.text(0).trim().trim_matches('"').to_string();
                if !Path::new(&p).is_dir() {
                    return Err("There's no folder there.".into());
                }
                if !a.s.shelf_folders.contains(&p) {
                    a.s.shelf_folders.push(p);
                    a.s.dirty = true;
                }
                a.sound(Sound::Saved);
                a.renew();
                Ok(())
            });
        self.open(f);
    }
}

impl View for WorkPage {
    fn name(&self) -> &'static str {
        "work"
    }
    fn state(&self) -> String {
        let names: Vec<String> = self.list.iter().map(|w| crate::vault::last(&w.path.to_string_lossy()).to_string()).collect();
        format!("{} {}", self.list.len(), names.join(" | "))
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.read(a);
        }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        if self.on(a).is_some() {
            l.extend([(Cap::Open, "Open"), (Cap::Options, "More")]);
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            self.read(a);
        }
        if let Some(c) = &self.coming {
            match c.try_recv() {
                Ok(list) => {
                    self.list = list;
                    self.coming = None;
                    if a.ui.focus == id("page back")
                        && let Some(first) = self.list.first()
                    {
                        a.ui.want = Some(key_of(first));
                    }
                }
                Err(mpsc::TryRecvError::Empty) => a.ui.wake_at(a.t + 0.1),
                Err(mpsc::TryRecvError::Disconnected) => self.coming = None,
            }
        }
        a.ui.fallback = self.list.first().map_or(id("page back"), key_of);
        let count = match (&self.coming, self.list.len()) {
            (Some(_), 0) => "Looking…".to_string(),
            (_, n) => amount(n, "file"),
        };
        let y = a.page_head("Work shelf", &count, vec![(Some("folder-plus"), "Add a folder".into(), act(|a| a.add_shelf_folder()))]);
        let gap = 18.0 * u;
        let wide = w - edge * 2.0;
        let across = ((wide + gap) / (a.m(230.0, 330.0) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (across - 1) as f32) / across as f32;
        let ch = cw * 0.66;
        let text = a.m(52.0, 74.0);
        let rows = self.list.len().div_ceil(across);
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, rows as f32 * (ch + text + gap) + 90.0 * u - (h - y));
        self.body.begin(a, y);
        if self.list.is_empty() && self.coming.is_none() {
            a.g.text(
                "No Blender or Photoshop files found. Press Add a folder to look somewhere else.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)),
                wide,
                QUIET,
            );
        }
        for i in 0..self.list.len() {
            let (col, row) = (i % across, i / across);
            let top = row as f32 * (ch + text + gap);
            let b = r(edge + col as f32 * (cw + gap), y + top - at, cw, ch);
            let key = key_of(&self.list[i]);
            self.body.at(key, top, top + ch + text);
            if b.bottom() + text < 0.0 || b.y > h {
                a.ui.put(&a.g, key, b, Act::Tell(i as u32));
                continue;
            }
            a.ui.put(&a.g, key, b, Act::Tell(i as u32));
            let hot = a.ui.ease(key ^ 3, a.ui.lit(key) as u8 as f32, 0.14);
            a.card_glass(b, hot, 14.0 * u);
            let pic = self.list[i].picture.clone();
            a.art(&pic, Size::Card, b.grow(-3.0 * u), 12.0 * u, (0.5, 0.4));
            a.ring(key, b, 14.0 * u);
            let it = &self.list[i];
            let name = crate::vault::last(&it.path.to_string_lossy()).to_string();
            let kind = kind_of(&it.path).unwrap_or("");
            a.g.text(&name, b.x + 2.0 * u, b.bottom() + 9.0 * u, font(a.m(13.5, 19.0)).weight(600).lines(1), cw, white(0.96));
            let safe = if a.keeps_copies(&it.path) { " · copies kept" } else { "" };
            let when = format!("{kind} · {}{safe}", time_ago(it.time, a.now));
            a.g.text(&when, b.x + 2.0 * u, b.bottom() + a.m(30.0, 44.0), font(a.m(11.5, 16.0)).lines(1), cw, QUIET);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.open(a, n as usize);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain()
            && p.key == Key::Char('o')
            && let Some(i) = self.on(a)
        {
            self.options(a, i);
            return true;
        }
        crate::pages::page_key(a, &mut self.body, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_work_and_the_picture_inside_a_photoshop_file() {
        let dir = std::env::temp_dir().join("bowerbird-work-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("a/.hidden")).unwrap();
        // A Photoshop file with one thing about itself: a picture of four bytes.
        let mut psd = b"8BPS".to_vec();
        psd.extend([0, 1, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 9, 0, 0, 0, 9, 0, 8, 0, 3]);
        psd.extend(0u32.to_be_bytes());
        let mut block = b"8BIM".to_vec();
        block.extend(1036u16.to_be_bytes());
        block.extend([0, 0]);
        block.extend(32u32.to_be_bytes());
        block.extend([0u8; 28]);
        block.extend(*b"JPEG");
        psd.extend((block.len() as u32).to_be_bytes());
        psd.extend(block);
        fs::write(dir.join("a/poster.psd"), &psd).unwrap();
        fs::write(dir.join("a/room.BLEND"), b"BLENDER").unwrap();
        fs::write(dir.join("a/notes.txt"), b"no").unwrap();
        fs::write(dir.join("a/.hidden/old.blend"), b"no").unwrap();
        let found = look(std::slice::from_ref(&dir), &[]);
        let mut names: Vec<_> = found.iter().map(|f| f.0.file_name().unwrap().to_string_lossy().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["poster.psd", "room.BLEND"]);
        assert_eq!(psd_picture(&dir.join("a/poster.psd")), Some(b"JPEG".to_vec()));
        assert_eq!(psd_picture(&dir.join("a/room.BLEND")), None);
        let _ = fs::remove_dir_all(dir);
    }
}
