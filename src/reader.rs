//! A reader for PDFs that opens where you stopped. Pages are turned into pictures by a second process of the app, the same
//! way their words are read, so nothing in a file can stop the app itself.
use crate::{app::*, base::fold, gfx::*, pages::*, pics::*, sounds::Sound, ui::*, vault::stem};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::mpsc,
};

/// How wide a page's picture is.
const WIDE: u32 = 1500;
/// How many pages are made at a time.
const BATCH: u32 = 4;

/// Where you got to in a file.
#[derive(Default, Clone, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Mark {
    pub page: u32,
    pub pages: u32,
    pub when: i64,
}
pub type Marks = BTreeMap<String, Mark>;

pub fn load(data: &Path) -> Marks {
    crate::base::kept_in(&data.join("reading.json"))
}
fn keep(data: &Path, m: &Marks) {
    let _ = crate::base::keep_in(&data.join("reading.json"), m);
}
/// The files you were last in, the latest first.
pub fn latest(m: &Marks, most: usize) -> Vec<(String, Mark)> {
    let mut l: Vec<(String, Mark)> = m.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    l.sort_by(|a, b| b.1.when.cmp(&a.1.when).then(a.0.cmp(&b.0)));
    l.truncate(most);
    l
}

/// The folder for a file's page pictures. Another version of the file gets another one.
fn folder(data: &Path, file: &str) -> PathBuf {
    let meta = std::fs::metadata(file).ok();
    let changed = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in fold(file).bytes().chain(changed.map_or(0, |d| d.as_secs()).to_le_bytes()).chain(meta.map_or(0, |m| m.len()).to_le_bytes()) {
        h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    data.join("pages").join(format!("{h:016x}"))
}
/// Page pictures are only kept for the files you were in lately; they're made again if you go back to an older one.
fn tidy(pages: &Path, keep: &[PathBuf]) {
    for e in std::fs::read_dir(pages).into_iter().flatten().flatten() {
        if e.path().is_dir() && !keep.contains(&e.path()) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}
/// The page sizes the second process wrote down: width and height of each.
fn sizes(dir: &Path) -> Vec<(f32, f32)> {
    let Ok(t) = std::fs::read_to_string(dir.join("sizes")) else { return vec![] };
    t.lines()
        .filter_map(|l| {
            let (w, h) = l.split_once(' ')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .collect()
}

/// The second process: makes pictures of some pages. Arguments: the file, the folder, the first page and how many.
pub fn render(args: &[String]) {
    let (Some(file), Some(dir), Some(from), Some(count)) =
        (args.first(), args.get(1), args.get(2).and_then(|x| x.parse::<u32>().ok()), args.get(3).and_then(|x| x.parse::<u32>().ok()))
    else {
        return;
    };
    let dir = Path::new(dir);
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let _ = pages_of(Path::new(file), dir, from, count);
}
fn pages_of(file: &Path, dir: &Path, from: u32, count: u32) -> windows::core::Result<()> {
    use windows::{
        Data::Pdf::{PdfDocument, PdfPageRenderOptions},
        Storage::{
            StorageFile,
            Streams::{DataReader, InMemoryRandomAccessStream},
        },
        Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize},
        core::HSTRING,
    };
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
    let path = std::path::absolute(file).unwrap_or_else(|_| file.into());
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    let pdf = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let all = pdf.PageCount()?;
    if !dir.join("sizes").exists() {
        let mut t = String::new();
        for i in 0..all {
            let s = pdf.GetPage(i)?.Size()?;
            t.push_str(&format!("{} {}\n", s.Width, s.Height));
        }
        let _ = std::fs::write(dir.join("sizes"), t);
    }
    for i in from..all.min(from.saturating_add(count)) {
        let out = dir.join(format!("{i}.png"));
        if out.exists() {
            continue;
        }
        let page = pdf.GetPage(i)?;
        let stream = InMemoryRandomAccessStream::new()?;
        let how = PdfPageRenderOptions::new()?;
        how.SetDestinationWidth(WIDE)?;
        page.RenderWithOptionsToStreamAsync(&stream, &how)?.join()?;
        let size = stream.Size()? as u32;
        let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
        reader.LoadAsync(size)?.join()?;
        let mut bytes = vec![0u8; size as usize];
        reader.ReadBytes(&mut bytes)?;
        // Written whole before it's given its name, so half a picture is never shown.
        let part = dir.join(format!("{i}.part"));
        if std::fs::write(&part, bytes).is_ok() {
            let _ = std::fs::rename(part, out);
        }
    }
    Ok(())
}

pub struct ReaderPage {
    file: Option<String>,
    dir: PathBuf,
    sizes: Vec<(f32, f32)>,
    /// Batches that were asked for.
    asked: BTreeSet<u32>,
    /// Pages whose pictures were seen on the disk.
    there: BTreeSet<u32>,
    job: Option<mpsc::Receiver<()>>,
    broken: bool,
    /// The page to go to once the sizes are known.
    go: Option<u32>,
    at_page: u32,
    /// Where each page begins, and how far below the top of the view the page counts as the one you're on.
    starts: Vec<f32>,
    line: f32,
    wide: bool,
    marks: Marks,
    list: Vec<String>,
    body: Body,
}

const CHOOSE: u32 = 1;
const FULL: u32 = 2;
const FIT: u32 = 3;
const PREV: u32 = 4;
const NEXT: u32 = 5;
const LIST: u32 = 6;
const ITEM: u32 = 100;

impl App {
    /// The PDFs in your notes and in the folders that are read, those you were in first.
    fn pdf_list(&self, marks: &Marks) -> Vec<String> {
        let mut l: Vec<String> = latest(marks, 12).into_iter().map(|x| x.0).filter(|p| Path::new(p).exists()).collect();
        let mine =
            self.v.files.keys().filter(|p| p.to_lowercase().ends_with(".pdf")).map(|p| self.v.full(p).to_string_lossy().replace('/', "\\"));
        let found: Vec<String> = self.pdfs.lock().map(|i| i.keys().map(|p| p.to_string_lossy().into_owned()).collect()).unwrap_or_default();
        for p in mine.chain(found) {
            if !l.iter().any(|x| fold(x) == fold(&p)) {
                l.push(p);
            }
        }
        l.truncate(60);
        l
    }
    pub fn open_reader(&mut self, file: Option<String>) {
        self.s.add("reader");
        self.read_pdfs();
        let marks = load(&self.data);
        let list = self.pdf_list(&marks);
        let asked = file.as_ref().map(|f| folder(&self.data, &f.replace('/', "\\")));
        let kept: Vec<PathBuf> = latest(&marks, 8).iter().map(|x| folder(&self.data, &x.0)).chain(asked).collect();
        let pages = self.data.join("pages");
        std::thread::spawn(move || tidy(&pages, &kept));
        let mut page = ReaderPage {
            file: None,
            dir: PathBuf::new(),
            sizes: vec![],
            asked: BTreeSet::new(),
            there: Default::default(),
            job: None,
            broken: false,
            go: None,
            at_page: 0,
            starts: vec![],
            line: 0.0,
            wide: false,
            marks,
            list,
            body: Default::default(),
        };
        if let Some(f) = file {
            page.load(self, &f);
        }
        self.page(page);
    }
}

fn file_name(p: &str) -> String {
    stem(&p.replace('\\', "/")).to_string()
}

impl ReaderPage {
    fn load(&mut self, a: &mut App, file: &str) {
        let file = file.replace('/', "\\");
        if !Path::new(&file).is_file() {
            return a.toasts.problem(format!("{} isn't there any more.", file_name(&file)));
        }
        self.save(a);
        self.dir = folder(&a.data, &file);
        self.sizes = sizes(&self.dir);
        self.asked.clear();
        self.there.clear();
        self.job = None;
        self.broken = false;
        let at = self.marks.get(&file).map_or(0, |m| m.page);
        self.go = Some(at);
        self.at_page = at;
        self.file = Some(file);
        self.body = Default::default();
    }
    fn save(&mut self, a: &App) {
        let Some(f) = &self.file else { return };
        if self.sizes.is_empty() || self.go.is_some() {
            return;
        }
        let m = Mark { page: self.at_page, pages: self.sizes.len() as u32, when: a.now };
        if self.marks.get(f).is_none_or(|old| old.page != m.page || old.pages != m.pages) {
            self.marks.insert(f.clone(), m);
            keep(&a.data, &self.marks);
        }
    }
    /// Asks the second process for the batch a page is in, unless it's there or on its way.
    fn want(&mut self, a: &mut App, page: u32) {
        let batch = page / BATCH;
        if self.job.is_some() || self.broken || self.asked.contains(&batch) {
            return;
        }
        let first = batch * BATCH;
        let have = |i: u32| self.dir.join(format!("{i}.png")).exists();
        if !self.sizes.is_empty() && (first..(first + BATCH).min(self.sizes.len() as u32)).all(have) {
            self.asked.insert(batch);
            return;
        }
        let Some(file) = self.file.clone() else { return };
        self.asked.insert(batch);
        let (say, hear) = mpsc::channel();
        self.job = Some(hear);
        let (dir, wake) = (self.dir.clone(), a.wake.clone());
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            if let Ok(me) = std::env::current_exe() {
                let _ = std::process::Command::new(me)
                    .arg("--pdf-pages")
                    .arg(&file)
                    .arg(&dir)
                    .arg(first.to_string())
                    .arg(BATCH.to_string())
                    .creation_flags(0x0800_0000)
                    .status();
            }
            let _ = say.send(());
            wake();
        });
    }
    fn collect(&mut self) {
        if self.job.as_ref().is_some_and(|j| j.try_recv().is_ok()) {
            self.job = None;
            self.sizes = sizes(&self.dir);
            // Nothing came of it: not a PDF Windows can read, or it's locked.
            if self.sizes.is_empty() {
                self.broken = true;
            }
        }
    }
}

impl View for ReaderPage {
    fn name(&self) -> &'static str {
        "reader"
    }
    fn state(&self) -> String {
        match &self.file {
            Some(f) if self.broken => format!("{}: can't be read", file_name(f)),
            Some(f) => format!("{}: page {} of {}", file_name(f), self.at_page + 1, self.sizes.len()),
            None => format!("{} PDFs: {}", self.list.len(), self.list.iter().take(5).map(|p| file_name(p)).collect::<Vec<_>>().join(", ")),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        if self.file.is_some() { vec![(Cap::Back, "Back")] } else { vec![(Cap::Open, "Open"), (Cap::Back, "Back")] }
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 160.0);
    }
    fn leave(&mut self, a: &mut App) {
        self.save(a);
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        match paths.iter().find(|p| p.to_lowercase().ends_with(".pdf")) {
            Some(p) => {
                self.load(a, p);
                true
            }
            None => false,
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.file.is_some() && p.plain() {
            let step = a.g.h * 0.16;
            match p.key {
                Key::Down => self.body.scroll.by(step),
                Key::Up => self.body.scroll.by(-step),
                Key::Right => self.press(a, NEXT),
                Key::Left => self.press(a, PREV),
                Key::Space => self.body.scroll.by(a.g.h * 0.75),
                _ => return false,
            }
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        self.collect();
        let mut buttons = vec![(Some("folder"), "Choose a PDF".to_string(), Act::Tell(CHOOSE))];
        let mut count = String::new();
        if let Some(f) = &self.file {
            buttons = vec![
                (Some("list"), "All PDFs".to_string(), Act::Tell(LIST)),
                (Some("maximize"), if self.wide { "Whole page" } else { "Wider" }.to_string(), Act::Tell(FIT)),
                (Some("search"), "Search its text".to_string(), Act::Tell(FULL)),
            ];
            count = if self.sizes.is_empty() {
                file_name(f)
            } else {
                format!("{}   page {} of {}", file_name(f), self.at_page + 1, self.sizes.len())
            };
        }
        let y = a.page_head("Reader", &count, buttons);
        a.ui.fallback = id(("page button", 0));
        self.body.follow(a, h - y);
        if self.file.is_none() {
            let wide = (w - edge * 2.0).min(a.m(900.0, 1400.0));
            let at = self.body.scroll.at;
            self.body.begin(a, y);
            let mut ly = y - at;
            let top = ly;
            if self.list.is_empty() {
                a.g.text("No PDFs found. Choose one, or drop it here.", edge, ly + 8.0 * u, font(a.m(15.0, 20.0)), wide, QUIET);
                ly += 60.0 * u;
            }
            let high = a.m(58.0, 80.0);
            for (i, p) in self.list.iter().enumerate() {
                let b = r(edge, ly, wide, high);
                let key = id(("pdf", i));
                self.body.at(key, b.y - top, b.bottom() - top);
                a.ui.row = 5 + i as u32;
                a.ui.put(&a.g, key, b, Act::Tell(ITEM + i as u32));
                if b.bottom() > y - 40.0 * u && b.y < h {
                    a.g.glass(b, 14.0 * u, GLASS, 0.12);
                    a.g.icon("file-text", b.x + 18.0 * u, b.y + high / 2.0 - a.m(11.0, 14.0), a.m(22.0, 28.0), 2.0, white(0.9));
                    let x = b.x + a.m(54.0, 70.0);
                    a.g.text(&file_name(p), x, b.y + high * 0.16, font(a.m(14.0, 19.0)).weight(600), wide - a.m(200.0, 280.0), white(1.0));
                    let place =
                        Path::new(p).parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    a.g.text(&place, x, b.y + high * 0.6, font(a.m(11.5, 14.5)), wide - a.m(200.0, 280.0), QUIET);
                    if let Some(m) = self.marks.get(p) {
                        let t = format!("page {} of {}", m.page + 1, m.pages);
                        let tw = a.g.wide(&t, font(a.m(12.0, 15.0)));
                        a.g.text(
                            &t,
                            b.right() - tw - 18.0 * u,
                            b.y + high / 2.0 - a.m(8.0, 10.0),
                            font(a.m(12.0, 15.0)),
                            tw + 2.0,
                            accent(1.0),
                        );
                    }
                    a.ring(key, b, 14.0 * u);
                }
                ly += high + 10.0 * u;
            }
            self.body.scroll.step(&mut a.ui, ly - top + 60.0 * u - (h - y));
            self.body.end(a, &self.hints(a));
            return;
        }
        if self.broken {
            a.g.text(
                "Windows couldn't read this PDF. \"Search its text\" opens it in the other viewer.",
                edge,
                y + 12.0 * u,
                font(a.m(15.0, 20.0)).lines(3),
                w - edge * 2.0,
                white(0.9),
            );
            a.draw_hints(&self.hints(a));
            return;
        }
        if self.sizes.is_empty() {
            self.want(a, 0);
            a.g.text("Getting the pages ready", edge, y + 12.0 * u, font(a.m(15.0, 20.0)), w - edge * 2.0, QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        // Where every page starts.
        let room = h - y - a.m(80.0, 112.0);
        let widest = (w - edge * 2.0).min(a.m(860.0, 1500.0));
        let gap = 14.0 * u;
        let mut starts = Vec::with_capacity(self.sizes.len() + 1);
        let mut boxes = Vec::with_capacity(self.sizes.len());
        let mut down = 0.0;
        for s in &self.sizes {
            let shape = s.0 / s.1.max(1.0);
            let pw = if self.wide { widest } else { (room * shape).min(widest) };
            starts.push(down);
            boxes.push((pw, pw / shape));
            down += pw / shape + gap;
        }
        starts.push(down);
        if let Some(p) = self.go.take() {
            self.at_page = p.min(self.sizes.len() as u32 - 1);
            self.body.scroll.at = starts[self.at_page as usize];
            self.body.scroll.to = self.body.scroll.at;
        }
        let at = self.body.scroll.step(&mut a.ui, down - gap - (h - y) + 40.0 * u);
        self.body.begin(a, y);
        // The page at a third of the way down is the one you're on.
        self.line = (h - y) * 0.33;
        let on = |from: f32| starts.partition_point(|s| *s <= from).saturating_sub(1).min(self.sizes.len() - 1) as u32;
        self.at_page = on(at + self.line);
        self.starts.clone_from(&starts);
        let mut missing = None;
        for (i, (pw, ph)) in boxes.iter().enumerate() {
            let top = y + starts[i] - at;
            if top + ph < y - 20.0 * u || top > h {
                continue;
            }
            let b = r((w - pw) / 2.0, top, *pw, *ph);
            let png = self.dir.join(format!("{i}.png"));
            a.g.block(b, 4.0 * u, rgba(250, 249, 246, 1.0));
            if self.there.contains(&(i as u32)) || png.exists() {
                self.there.insert(i as u32);
                if let Some(pic) = a.pics.get(&Src::File(png, 0), Size::Whole) {
                    a.g.image(&pic, b, 4.0 * u, 1.0, (0.5, 0.5));
                }
            } else if missing.is_none() {
                missing = Some(i as u32);
            }
        }
        // What's in view comes first, then the pages on either side of it.
        let next = missing.or_else(|| {
            [self.at_page + BATCH, self.at_page.saturating_sub(BATCH)]
                .into_iter()
                .filter(|p| !self.there.contains(p) && !self.asked.contains(&(p / BATCH)))
                .find(|p| (*p as usize) < self.sizes.len() && !self.dir.join(format!("{p}.png")).exists())
        });
        if let Some(p) = next {
            self.want(a, p);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                let files = a.os.choose("Choose a PDF", false, &[("PDF", "*.pdf")], false, None);
                if let Some(f) = files.into_iter().next() {
                    self.load(a, &f);
                }
            }
            LIST => {
                self.save(a);
                self.file = None;
                self.list = a.pdf_list(&self.marks);
                self.body = Default::default();
                a.sound(Sound::Back);
            }
            FIT => {
                self.wide = !self.wide;
                self.go = Some(self.at_page);
            }
            FULL => {
                if let Some(f) = self.file.clone() {
                    self.save(a);
                    a.open_pdf_in_viewer(&f);
                }
            }
            PREV | NEXT => {
                // Counted from the page it's gliding to, so quick presses add up.
                let on = self.starts.partition_point(|s| *s <= self.body.scroll.to + self.line).saturating_sub(1);
                let to = if n == NEXT { on + 1 } else { on.saturating_sub(1) };
                if to < self.sizes.len() && to < self.starts.len() {
                    self.body.scroll.to = self.starts[to];
                    a.sound(Sound::Move);
                }
            }
            n if n >= ITEM => {
                if let Some(f) = self.list.get((n - ITEM) as usize).cloned() {
                    a.sound(Sound::Open);
                    self.load(a, &f);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn latest_first() {
        let mut m = Marks::new();
        m.insert("a.pdf".into(), Mark { page: 1, pages: 9, when: 10 });
        m.insert("b.pdf".into(), Mark { page: 2, pages: 9, when: 30 });
        m.insert("c.pdf".into(), Mark { page: 0, pages: 1, when: 20 });
        assert_eq!(latest(&m, 2).iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["b.pdf", "c.pdf"]);
    }
}
