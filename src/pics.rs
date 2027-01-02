//! Pictures: photos, covers, icons and paintings. They're loaded or painted on other threads, so nothing ever waits for them.
use crate::base::{QuickMap, Within};
use crate::{
    enlarge::enlarge,
    gfx::{GLOW, Gfx, Pic, upload, upload_squares},
    kept::{self, Keep},
    paint,
    squeeze::{squeeze, unsqueeze},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::{Arc, Condvar, Mutex, mpsc},
    thread,
    time::Instant,
};
use windows::Win32::{
    Foundation::*,
    Graphics::{Direct3D11::*, Gdi::*, Imaging::*},
    System::Com::*,
    UI::Shell::*,
};
use windows::core::*;

/// Where a picture comes from.
#[derive(Clone, Debug)]
pub enum Src {
    /// A picture file, and when it was changed.
    File(PathBuf, i64),
    /// A painting: which painter, for what name, in which colours.
    Paint(&'static str, String, Option<usize>),
    /// What Windows shows for a file or program: an icon, or its first page.
    Shell(PathBuf),
    /// The first page or a preview of a file. Without one: its icon on a painting.
    Thumb(PathBuf),
    /// A painting in the colours of an icon.
    Aura(PathBuf, String),
    /// A picture that's only in memory, such as that of a web page.
    Shot(Shot),
}
/// Every picture on the screen is looked up several times while it's drawn. Paths are compared letter by letter here: the usual way takes
/// them apart each time.
impl PartialEq for Src {
    fn eq(&self, o: &Src) -> bool {
        match (self, o) {
            (Src::File(a, s), Src::File(b, t)) => s == t && a.as_os_str() == b.as_os_str(),
            (Src::Paint(a, n, c), Src::Paint(b, m, d)) => a == b && c == d && n == m,
            (Src::Shell(a), Src::Shell(b)) | (Src::Thumb(a), Src::Thumb(b)) => a.as_os_str() == b.as_os_str(),
            (Src::Aura(a, n), Src::Aura(b, m)) => a.as_os_str() == b.as_os_str() && n == m,
            (Src::Shot(a), Src::Shot(b)) => a == b,
            _ => false,
        }
    }
}
impl Eq for Src {}
impl std::hash::Hash for Src {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        std::mem::discriminant(self).hash(h);
        match self {
            Src::File(p, t) => (p.as_os_str(), t).hash(h),
            Src::Paint(k, n, c) => (k, n, c).hash(h),
            Src::Shell(p) | Src::Thumb(p) => p.as_os_str().hash(h),
            Src::Aura(p, n) => (p.as_os_str(), n).hash(h),
            Src::Shot(s) => s.hash(h),
        }
    }
}
#[derive(Clone, Debug)]
pub struct Shot(pub u64, pub Arc<Vec<u8>>);
impl PartialEq for Shot {
    fn eq(&self, o: &Shot) -> bool {
        self.0 == o.0
    }
}
impl Eq for Shot {}
impl std::hash::Hash for Shot {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.hash(h)
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Size {
    /// In a row of the gallery.
    Small,
    Tile,
    Card,
    /// Whole, for in a note.
    Page,
    /// Whole, as large as the window.
    Whole,
    Full,
    /// Whole, with every detail there is: to zoom in on.
    Large,
}
#[derive(Clone, PartialEq, Eq, Debug)]
struct Key(Src, Size);
/// A picture can be looked up without making a key of one's own first.
trait Named {
    fn parts(&self) -> (&Src, Size);
}
impl Named for Key {
    fn parts(&self) -> (&Src, Size) {
        (&self.0, self.1)
    }
}
impl Named for (&Src, Size) {
    fn parts(&self) -> (&Src, Size) {
        *self
    }
}
impl PartialEq for dyn Named + '_ {
    fn eq(&self, o: &Self) -> bool {
        self.parts() == o.parts()
    }
}
impl Eq for dyn Named + '_ {}
impl std::hash::Hash for dyn Named + '_ {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.parts().hash(h);
    }
}
impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.parts().hash(h);
    }
}
impl<'a> std::borrow::Borrow<dyn Named + 'a> for Key {
    fn borrow(&self) -> &(dyn Named + 'a) {
        self
    }
}

struct Made {
    key: Key,
    tex: Option<ID3D11Texture2D>,
    small: Option<ID3D11Texture2D>,
    glow: Option<ID3D11Texture2D>,
    tint: [f32; 3],
    bright: f32,
}
unsafe impl Send for Made {}
struct Jobs {
    list: Vec<Key>,
    stop: bool,
}
/// For tests: what was loaded or painted, how large it was needed, and how long that took.
pub static TOOK: Mutex<Vec<(String, f32)>> = Mutex::new(vec![]);
pub static COUNT_TIME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
struct Kept {
    pic: Option<Rc<Pic>>,
    used: u64,
    bytes: usize,
}

pub struct Pics {
    jobs: Arc<(Mutex<Jobs>, Condvar)>,
    done: mpsc::Receiver<Made>,
    kept: QuickMap<Key, Option<Kept>>,
    pub waiting: usize,
    pub full: (u32, u32),
    clock: u64,
    /// Where the clock stood when this picture of the screen began.
    mark: u64,
    threads: Vec<thread::JoinHandle<()>>,
    size: Arc<Mutex<(u32, u32)>>,
    /// When pictures outside your notes were changed, and when that was asked.
    times: RefCell<HashMap<PathBuf, (i64, Instant)>>,
}

/// Pixels: blue, green, red, how solid (already mixed in).
pub struct Px {
    pub px: Vec<u8>,
    pub w: u32,
    pub h: u32,
}

impl Pics {
    /// A picture that isn't among your notes, with when it was changed, so a new version of it shows. The disk is asked every few seconds at
    /// most.
    pub fn file(&self, path: impl AsRef<Path>) -> Src {
        let path = path.as_ref();
        let mut all = self.times.borrow_mut();
        if let Some((time, asked)) = all.get(path)
            && asked.elapsed().as_secs() < 4
        {
            return Src::File(path.into(), *time);
        }
        let time = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        if all.len() > 4000 {
            all.clear();
        }
        all.insert(path.into(), (time, Instant::now()));
        Src::File(path.into(), time)
    }
    /// wake is called on another thread when a picture is ready. dir is where those are kept that took a while.
    pub fn new(g: &Gfx, dir: PathBuf, wake: impl Fn() + Send + Sync + 'static) -> Pics {
        let jobs = Arc::new((Mutex::new(Jobs { list: vec![], stop: false }), Condvar::new()));
        let (send, done) = mpsc::channel();
        let wake = Arc::new(wake);
        let size = Arc::new(Mutex::new((1920, 1080)));
        let threads = (0..thread::available_parallelism().map_or(3, |n| (n.get() / 3).within(2, 5)))
            .map(|_| {
                let (jobs, send, wake, size, d3d, dir) =
                    (jobs.clone(), send.clone(), wake.clone(), size.clone(), Chip(g.d3d.clone()), dir.clone());
                thread::Builder::new()
                    .name("pictures".into())
                    .spawn(move || unsafe {
                        let d3d = d3d;
                        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
                        let wic: Option<IWICImagingFactory> = CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER).ok();
                        let Some(wic) = wic else { return };
                        loop {
                            let key = {
                                let mut j = jobs.0.lock().unwrap();
                                loop {
                                    if j.stop {
                                        return;
                                    }
                                    if let Some(k) = j.list.pop() {
                                        break k;
                                    }
                                    j = jobs.1.wait(j).unwrap();
                                }
                            }; // the latest wish first
                            let full = *size.lock().unwrap();
                            let from = std::time::Instant::now();
                            let what = COUNT_TIME.load(std::sync::atomic::Ordering::Relaxed).then(|| {
                                format!(
                                    "{} {:?}",
                                    match &key.0 {
                                        Src::File(p, _) =>
                                            format!("file {}", p.extension().map_or("?".into(), |e| e.to_string_lossy().to_lowercase())),
                                        Src::Paint(p, ..) => format!("painting {p}"),
                                        Src::Shell(_) => "icon".into(),
                                        Src::Thumb(_) => "thumb".into(),
                                        Src::Aura(..) => "aura".into(),
                                        Src::Shot(_) => "shot".into(),
                                    },
                                    key.1
                                )
                            });
                            let (made, keep) = make(&d3d.0, &wic, &key, full, &dir)
                                .unwrap_or((Made { key, tex: None, small: None, glow: None, tint: [0.3, 0.4, 0.55], bright: 0.3 }, None));
                            if let Some(w) = what {
                                TOOK.lock().unwrap().push((w, from.elapsed().as_secs_f32() * 1000.0));
                            }
                            if send.send(made).is_err() {
                                return;
                            }
                            wake();
                            if let Some(k) = keep {
                                kept::write(k);
                            }
                        }
                    })
                    .unwrap()
            })
            .collect();
        Pics {
            jobs,
            done,
            kept: QuickMap::default(),
            waiting: 0,
            full: (1920, 1080),
            clock: 0,
            mark: 0,
            threads,
            size,
            times: Default::default(),
        }
    }
    /// The size of the big pictures: that of the window.
    pub fn set_full(&mut self, w: f32, h: f32) {
        let w = (w.max(h * 16.0 / 9.0) / 320.0).ceil().within(4.0, 8.0) as u32 * 320;
        let full = (w, w * 9 / 16);
        if full != self.full {
            self.full = full;
            *self.size.lock().unwrap() = full;
            self.kept.retain(|k, _| k.1 < Size::Whole || k.1 == Size::Large);
        }
    }
    /// The picture, if it's ready. If not, it's on its way.
    pub fn get(&mut self, src: &Src, size: Size) -> Option<Rc<Pic>> {
        self.clock += 1;
        match self.kept.get_mut(&(src, size) as &dyn Named) {
            Some(Some(k)) => {
                k.used = self.clock;
                return k.pic.clone();
            }
            Some(None) => {
                if size != Size::Full {
                    return None;
                }
                let mut j = self.jobs.0.lock().unwrap();
                if let Some(i) = j.list.iter().position(|k| k.0 == *src && k.1 == size) {
                    let k = j.list.remove(i);
                    j.list.push(k);
                }
                return None;
            } // still wanted, so do it first
            None => {}
        }
        let key = Key(src.clone(), size);
        self.kept.insert(key.clone(), None);
        self.waiting += 1;
        self.jobs.0.lock().unwrap().list.push(key);
        self.jobs.1.notify_one();
        None
    }
    /// Whether loading was tried and didn't work.
    pub fn has(&self, src: &Src, size: Size) -> bool {
        matches!(self.kept.get(&(src, size) as &dyn Named), Some(Some(_)))
    }
    /// The picture as it is now, without asking for it.
    pub fn now(&self, src: &Src, size: Size) -> Option<Rc<Pic>> {
        self.kept.get(&(src, size) as &dyn Named)?.as_ref()?.pic.clone()
    }
    /// Nobody waits any more for pictures of this size, except for these.
    pub fn only_wait_for(&mut self, size: Size, these: &std::collections::HashSet<&Src>) {
        let mut gone = vec![];
        self.jobs.0.lock().unwrap().list.retain(|k| {
            let keep = k.1 != size || these.contains(&k.0);
            if !keep {
                gone.push(k.clone());
            }
            keep
        });
        for k in gone {
            self.kept.remove(&k);
            self.waiting = self.waiting.saturating_sub(1);
        }
    }
    pub fn failed(&self, src: &Src, size: Size) -> bool {
        matches!(self.kept.get(&(src, size) as &dyn Named), Some(Some(Kept { pic: None, .. })))
    }
    /// Takes in what's ready. Returns whether there was anything.
    pub fn collect(&mut self, g: &Gfx) -> bool {
        let mut any = false;
        let before = std::mem::replace(&mut self.mark, self.clock);
        while let Ok(m) = self.done.try_recv() {
            any = true;
            self.waiting = self.waiting.saturating_sub(1);
            self.clock += 1;
            let pic = m.tex.as_ref().and_then(|t| g.picture(t, m.small.as_ref(), m.glow.as_ref(), m.tint, m.bright).ok()).map(|mut p| {
                p.photo = matches!(m.key.0, Src::File(..));
                Rc::new(p)
            });
            let bytes = pic.as_ref().map_or(0, |p| (p.w * p.h) as usize * if p.squeezed { 1 } else { 4 });
            if self.kept.contains_key(&m.key) {
                self.kept.insert(m.key, Some(Kept { pic, used: self.clock, bytes }));
            }
        }
        if any {
            self.tidy(before);
        }
        any
    }
    /// Takes in what has been loaded, for a small window. What the big one shows stays as it is.
    pub fn collect_beside(&mut self, g: &Gfx) -> bool {
        let mark = self.mark;
        let any = self.collect(g);
        self.mark = mark;
        any
    }
    /// Forgets the pictures that weren't used for longest: at most 10 backgrounds, 4 other big ones and about 32 MB of small ones. Intel's
    /// driver uses more than twice that. What was on the screen a moment ago stays, or a screen full of pictures would never be done
    /// loading.
    fn tidy(&mut self, before: u64) {
        let one = self.full.0 as usize * self.full.1 as usize;
        for (sort, most) in [(2, 10 * one), (1, 4 * one * 4), (0, 32 << 20)] {
            let mut list: Vec<(Key, u64, usize)> = self
                .kept
                .iter()
                .filter(|(k, v)| {
                    v.as_ref()
                        .is_some_and(|v| sort == if v.pic.as_ref().is_some_and(|p| p.squeezed) { 2 } else { (k.1 >= Size::Whole) as i32 })
                })
                .map(|(k, v)| {
                    let v = v.as_ref().unwrap();
                    (k.clone(), v.used, v.bytes)
                })
                .collect();
            let mut sum: usize = list.iter().map(|l| l.2).sum();
            if sum <= most {
                continue;
            }
            list.sort_by_key(|l| l.1);
            for (k, used, b) in list {
                if sum <= most || used > before {
                    break;
                }
                sum -= b;
                self.kept.remove(&k);
            }
        }
    }
    /// For tests: how many big and small pictures are kept, and how many MB they are.
    pub fn sums(&self) -> String {
        let mut s = [(0, 0usize); 2];
        for (k, v) in &self.kept {
            if let Some(v) = v {
                let i = (k.1 < Size::Whole) as usize;
                s[i].0 += 1;
                s[i].1 += v.bytes;
            }
        }
        format!("{} big pictures {} MB, {} small {} MB", s[0].0, s[0].1 >> 20, s[1].0, s[1].1 >> 20)
    }
    /// Keeps only what's on the screen right now.
    pub fn only_now(&mut self) {
        let m = self.mark;
        self.kept.retain(|_, v| v.as_ref().is_none_or(|k| k.used >= m));
    }
    /// Tries the pictures again that couldn't be read.
    pub fn retry(&mut self) {
        self.kept.retain(|_, v| v.as_ref().is_none_or(|k| k.pic.is_some()));
    }
}
impl Drop for Pics {
    fn drop(&mut self) {
        self.jobs.0.lock().unwrap().stop = true;
        self.jobs.1.notify_all();
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}
struct Chip(ID3D11Device);
unsafe impl Send for Chip {}

unsafe fn make(
    d3d: &ID3D11Device,
    wic: &IWICImagingFactory,
    key: &Key,
    full: (u32, u32),
    dir: &std::path::Path,
) -> Option<(Made, Option<Keep>)> {
    unsafe {
        let Key(src, size) = key;
        // One that was made before is ready to use.
        let big = *size == Size::Full;
        let file = if big || *size <= Size::Card { kept::place(dir, src, *size, full) } else { None };
        if let Some(k) = file.as_ref().and_then(|f| kept::read(f))
            && let Ok(tex) = if !k.squeezed {
                upload(d3d, k.body(), k.w, k.h)
            } else if big {
                upload_squares(d3d, k.body(), k.w, k.h)
            } else {
                upload(d3d, &unsqueeze(k.body(), k.w, k.h).px, k.w, k.h)
            }
        {
            let little = if k.little.0 > 0 { upload(d3d, k.extra(), k.little.0, k.little.1).ok() } else { None };
            let (small, glow) = if big { (little, None) } else { (None, little) };
            return Some((Made { key: key.clone(), tex: Some(tex), small, glow, tint: k.tint, bright: k.bright }, None));
        }
        let from = std::time::Instant::now();
        let (mut p, keep) = match src {
            Src::File(path, _) => (
                load(
                    wic,
                    path,
                    match size {
                        Size::Small => (full.1 * 3 / 5, full.1 / 4),
                        Size::Tile => (384, 384),
                        Size::Card => (680, 420),
                        Size::Page => (1280, 1280),
                        Size::Large => (4096, 4096),
                        _ => full,
                    },
                    match size {
                        Size::Full => Fit::Behind,
                        Size::Whole => Fit::Within(true),
                        Size::Page | Size::Large | Size::Small => Fit::Within(false),
                        _ => Fit::Over,
                    },
                )?,
                false,
            ),
            Src::Paint(kind, name, palette) => {
                let (w, h) = match size {
                    Size::Tile | Size::Small => (384, 384),
                    Size::Card | Size::Page => (640, 400),
                    _ => full,
                };
                (Px { px: paint::paint(kind, name, palette.map(|p| paint::PALETTES[p]), w, h), w, h }, false)
            }
            Src::Shot(s) => (
                develop(
                    wic,
                    wic.CreateDecoderFromStream(&SHCreateMemStream(Some(&s.1))?, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?,
                    full,
                    Fit::Within(false),
                )?,
                false,
            ),
            Src::Shell(path) => (shell(path, if *size == Size::Full { 1024 } else { 256 })?, true),
            Src::Thumb(path) => match shell_as(path, if *size >= Size::Whole { 1920 } else { 512 }, SIIGBF_THUMBNAILONLY) {
                Some(p) => (p, false),
                None => {
                    let icon = shell(path, 128);
                    let mut p =
                        Px { px: paint::paint("aurora", &path.to_string_lossy(), icon.as_ref().map(palette_of), 640, 400), w: 640, h: 400 };
                    if let Some(i) = icon {
                        lay_over(&mut p, &i, 260, 130, 120);
                    }
                    (p, false)
                }
            },
            Src::Aura(path, name) => {
                let icon = shell(path, 64);
                let (w, h) = match size {
                    Size::Tile | Size::Small => (384, 384),
                    Size::Card | Size::Page => (640, 400),
                    _ => full,
                };
                (Px { px: paint::paint("aurora", name, icon.map(|i| palette_of(&i)), w, h), w, h }, false)
            }
        };
        if big
            && !keep
            && p.w >= 64
            && p.h >= 64
            && let Some(file) = &file
        {
            p = whole_squares(p);
            let (tint, bright) = tint_of(&p);
            let soft = soft_copy(&p);
            let squares = squeeze(&p, thread::available_parallelism().map_or(2, |n| (n.get() / 4).within(1, 5)));
            if let Ok(tex) = upload_squares(d3d, &squares, p.w, p.h) {
                let small = upload(d3d, &soft.px, soft.w, soft.h).ok();
                return Some((
                    Made { key: key.clone(), tex: Some(tex), small, glow: None, tint, bright },
                    Some(Keep { file: file.clone(), body: kept::Body::Squares(squares, p.w, p.h), little: Some(soft), tint, bright }),
                ));
            }
        }
        let (tint, bright) = tint_of(&p);
        let tex = upload(d3d, &p.px, p.w, p.h).ok()?;
        let small = if *size == Size::Full && !keep {
            let s = soft_copy(&p);
            upload(d3d, &s.px, s.w, s.h).ok()
        } else {
            None
        };
        let little = (*size <= Size::Card && !keep).then(|| glow_of(&p));
        let glow = little.as_ref().and_then(|s| upload(d3d, &s.px, s.w, s.h).ok());
        // Reading it again takes about a millisecond. What takes longer than that to make is worth keeping.
        let mut store = None;
        if !big
            && let Some(file) = file
            && from.elapsed().as_secs_f32() > 0.0025
            && p.w >= 16
            && p.h >= 16
        {
            let solid = p.px.chunks_exact(4).all(|q| q[3] == 255);
            if solid || p.w * p.h <= 384 * 384 {
                store = Some(Keep {
                    file,
                    body: if solid { kept::Body::Solid(whole_squares(p)) } else { kept::Body::Clear(p) },
                    little,
                    tint,
                    bright,
                });
            }
        }
        Some((Made { key: key.clone(), tex: Some(tex), small, glow, tint, bright }, store))
    }
}
/// Without the last few rows and columns, if they aren't enough for a square of 4 x 4.
fn whole_squares(p: Px) -> Px {
    let (w, h) = (p.w / 4 * 4, p.h / 4 * 4);
    if (w, h) == (p.w, p.h) {
        return p;
    }
    Px { px: p.px.chunks_exact(p.w as usize * 4).take(h as usize).flat_map(|row| row[..w as usize * 4].iter().copied()).collect(), w, h }
}

/// How large a picture is, without reading all of it. Turned the way it's shown.
pub fn measure(path: &std::path::Path) -> Option<(u32, u32)> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER).ok()?;
        let frame = wic
            .CreateDecoderFromFilename(&HSTRING::from(path.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand)
            .ok()?
            .GetFrame(0)
            .ok()?;
        let (mut w, mut h) = (0, 0);
        frame.GetSize(&mut w, &mut h).ok()?;
        let turn = frame
            .GetMetadataQueryReader()
            .ok()
            .and_then(|m| {
                let mut v = Default::default();
                m.GetMetadataByName(w!("System.Photo.Orientation"), &mut v).ok()?;
                u16::try_from(&v).ok()
            })
            .unwrap_or(1);
        Some(if turn >= 5 { (h, w) } else { (w, h) })
    }
}
/// The pixels of a picture that's in memory, as a PNG file for example.
pub fn unpack(b: &[u8]) -> Option<Px> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER).ok()?;
        develop(
            &wic,
            wic.CreateDecoderFromStream(&SHCreateMemStream(Some(b))?, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?,
            (16000, 16000),
            Fit::Within(false),
        )
    }
}
pub fn pixels(src: &Src, room: u32) -> Option<Px> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER).ok()?;
        match src {
            Src::File(p, _) => load(&wic, p, (room, room), Fit::Within(false)),
            Src::Shot(s) => develop(
                &wic,
                wic.CreateDecoderFromStream(&SHCreateMemStream(Some(&s.1))?, std::ptr::null(), WICDecodeMetadataCacheOnDemand).ok()?,
                (room, room),
                Fit::Within(false),
            ),
            Src::Paint(k, n, p) => Some(Px { px: paint::paint(k, n, p.map(|p| paint::PALETTES[p]), 960, 600), w: 960, h: 600 }),
            _ => None,
        }
    }
}

/// How large a picture has to be for a place.
#[derive(Clone, Copy, PartialEq)]
pub enum Fit {
    /// It covers the place.
    Over,
    /// All of it is inside. true: a small one is made larger.
    Within(bool),
    /// Behind everything: tall ones stand at the right and wide ones at the top, like in bg.hlsl.
    Behind,
}

/// Reads a picture file, no larger than needed for a place of this size.
pub unsafe fn load(wic: &IWICImagingFactory, path: &std::path::Path, room: (u32, u32), fit: Fit) -> Option<Px> {
    unsafe {
        let name = HSTRING::from(path.as_os_str());
        develop(wic, wic.CreateDecoderFromFilename(&name, None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?, room, fit)
    }
}
unsafe fn develop(wic: &IWICImagingFactory, read: IWICBitmapDecoder, room: (u32, u32), fit: Fit) -> Option<Px> {
    unsafe {
        let frame = read.GetFrame(0).ok()?;
        let mut now: IWICBitmapSource = frame.cast().ok()?;
        // Photos from a phone may lie on their side.
        let turn = frame
            .GetMetadataQueryReader()
            .ok()
            .and_then(|m| {
                let mut v = Default::default();
                m.GetMetadataByName(w!("System.Photo.Orientation"), &mut v).ok()?;
                u16::try_from(&v).ok()
            })
            .unwrap_or(1);
        let turned = turn >= 5;
        let (mut w, mut h) = (0, 0);
        now.GetSize(&mut w, &mut h).ok()?;
        if w == 0 || h == 0 {
            return None;
        }
        let (rw, rh) = if turned { (room.1, room.0) } else { room };
        let (sx, sy) = (rw as f32 / w as f32, rh as f32 / h as f32);
        let shape = if turned { h as f32 / w as f32 } else { w as f32 / h as f32 };
        let up = if turned { sx } else { sy };
        let s = match fit {
            Fit::Within(_) => sx.min(sy),
            Fit::Behind if shape < 1.12 => up,
            Fit::Behind if shape > 2.5 => up * (room.0 as f32 / room.1 as f32 / shape).max(0.66),
            _ => sx.max(sy),
        };
        let s = s.min(16384.0 / w.max(h) as f32);
        if s < 0.95 || w.max(h) > 16384 {
            let (nw, nh) = (((w as f32 * s).round() as u32).max(1), ((h as f32 * s).round() as u32).max(1));
            let k = wic.CreateBitmapScaler().ok()?;
            k.Initialize(&now, nw, nh, WICBitmapInterpolationModeFant).ok()?;
            now = k.cast().ok()?;
            (w, h) = (nw, nh);
        }
        let c = wic.CreateFormatConverter().ok()?;
        c.Initialize(&now, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut out: IWICBitmapSource = c.cast().ok()?;
        let how = match turn {
            2 => WICBitmapTransformFlipHorizontal,
            3 => WICBitmapTransformRotate180,
            4 => WICBitmapTransformFlipVertical,
            6 => WICBitmapTransformRotate90,
            8 => WICBitmapTransformRotate270,
            _ => WICBitmapTransformRotate0,
        };
        if how != WICBitmapTransformRotate0 {
            let b = wic.CreateBitmapFromSource(&out, WICBitmapCacheOnLoad).ok()?;
            let f = wic.CreateBitmapFlipRotator().ok()?;
            f.Initialize(&b, how).ok()?;
            out = f.cast().ok()?;
            if turned {
                std::mem::swap(&mut w, &mut h);
            }
        }
        let mut px = vec![0u8; w as usize * h as usize * 4];
        out.CopyPixels(std::ptr::null(), w * 4, &mut px).ok()?;
        let p = Px { px, w, h };
        if s > 1.2 && matches!(fit, Fit::Behind | Fit::Within(true)) && w > 8 && h > 8 {
            let s = s.min(8.0);
            return Some(enlarge(&p, (w as f32 * s).round() as u32, (h as f32 * s).round() as u32));
        }
        Some(p)
    }
}
/// Makes a picture file of it: a small one that looks the same, or one that's exact.
pub fn jpeg(p: &Px, quality: f32) -> Option<Vec<u8>> {
    pack(p, Some(quality))
}
pub fn png(p: &Px) -> Option<Vec<u8>> {
    pack(p, None)
}
fn pack(p: &Px, quality: Option<f32>) -> Option<Vec<u8>> {
    unsafe {
        use windows::Win32::System::{Com::StructuredStorage::*, Memory::*, Variant::VARIANT};
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let wic: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory2, None, CLSCTX_INPROC_SERVER).ok()?;
        let to = CreateStreamOnHGlobal(HGLOBAL::default(), true).ok()?;
        let file = wic
            .CreateEncoder(if quality.is_some() { &GUID_ContainerFormatJpeg } else { &GUID_ContainerFormatPng }, std::ptr::null())
            .ok()?;
        file.Initialize(&to, WICBitmapEncoderNoCache).ok()?;
        let (mut frame, mut bag) = (None, None);
        file.CreateNewFrame(&mut frame, &mut bag).ok()?;
        let frame = frame?;
        if let (Some(b), Some(quality)) = (&bag, quality) {
            let mut name: Vec<u16> = "ImageQuality\0".encode_utf16().collect();
            let what = PROPBAG2 { pstrName: PWSTR(name.as_mut_ptr()), ..Default::default() };
            let _ = b.Write(1, &what, &VARIANT::from(quality));
        }
        frame.Initialize(bag.as_ref()).ok()?;
        frame.SetSize(p.w, p.h).ok()?;
        let from = wic.CreateBitmapFromMemory(p.w, p.h, &GUID_WICPixelFormat32bppBGR, p.w * 4, &p.px).ok()?;
        frame.WriteSource(&from, std::ptr::null()).ok()?;
        frame.Commit().ok()?;
        file.Commit().ok()?;
        let mut st = STATSTG::default();
        to.Stat(&mut st, STATFLAG_NONAME).ok()?;
        let n = st.cbSize as usize;
        let mem = GetHGlobalFromStream(&to).ok()?;
        let at = GlobalLock(mem) as *const u8;
        if at.is_null() {
            return None;
        }
        let out = std::slice::from_raw_parts(at, n).to_vec();
        let _ = GlobalUnlock(mem);
        Some(out)
    }
}
/// The cover inside a sound file.
pub fn song_cover(path: &std::path::Path) -> Option<Shot> {
    let b = jpeg(
        &unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            shell_as(path, 720, SIIGBF_THUMBNAILONLY)
        }?,
        0.92,
    )?;
    Some(Shot(crate::ui::id(("cover", &b)), std::sync::Arc::new(b)))
}
/// What Windows shows for a file, a folder or a program.
pub unsafe fn shell(path: &std::path::Path, size: i32) -> Option<Px> {
    unsafe { shell_as(path, size, SIIGBF_BIGGERSIZEOK).or_else(|| shell_as(path, size, SIIGBF_ICONONLY)) }
}
unsafe fn shell_as(path: &std::path::Path, size: i32, how: SIIGBF) -> Option<Px> {
    unsafe {
        // Windows wants the whole name of a file, with backslashes. Programs from the Start menu have a name that isn't a file:
        // shell:AppsFolder\…
        let whole = if path.to_string_lossy().starts_with("shell:") { path.to_path_buf() } else { std::path::absolute(path).ok()? };
        let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(whole.as_os_str()), None).ok()?;
        let bmp = item.GetImage(SIZE { cx: size, cy: size }, how).ok()?;
        let mut b = BITMAP::default();
        GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as _));
        let (w, h) = (b.bmWidth, b.bmHeight.abs());
        let mut px = vec![0u8; (w * h * 4) as usize];
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = GetDC(None);
        let ok = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as _), &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bmp.into());
        if ok == 0 || w == 0 {
            return None;
        }
        if px.chunks_exact(4).all(|p| p[3] == 0) {
            for p in px.chunks_exact_mut(4) {
                p[3] = 255;
            }
        }
        // older icons don't say how solid they are
        else {
            for p in px.chunks_exact_mut(4) {
                let a = p[3] as u16;
                if p[0] as u16 > a || p[1] as u16 > a || p[2] as u16 > a {
                    for c in &mut p[..3] {
                        *c = (*c as u16 * a / 255) as u8;
                    }
                }
            }
        }
        Some(trim(Px { px, w: w as u32, h: h as u32 }))
    }
}
/// Puts one picture on another, this many points wide.
fn lay_over(to: &mut Px, p: &Px, x0: u32, y0: u32, size: u32) {
    for y in 0..size {
        for x in 0..size {
            let (u, v) = (x * p.w / size, y * p.h / size);
            let from = ((v * p.w + u) * 4) as usize;
            let at = (((y0 + y) * to.w + x0 + x) * 4) as usize;
            if y0 + y >= to.h || x0 + x >= to.w {
                continue;
            }
            let a = 255 - p.px[from + 3] as u32;
            for k in 0..3 {
                to.px[at + k] = (p.px[from + k] as u32 + to.px[at + k] as u32 * a / 255).min(255) as u8;
            }
        }
    }
}
/// Small icons sit in the corner of a large empty square. Keeps only the part that's used.
fn trim(p: Px) -> Px {
    let (mut x1, mut y1, mut x0, mut y0) = (0, 0, p.w, p.h);
    for y in 0..p.h {
        for x in 0..p.w {
            if p.px[((y * p.w + x) * 4 + 3) as usize] > 8 {
                x0 = x0.min(x);
                x1 = x1.max(x + 1);
                y0 = y0.min(y);
                y1 = y1.max(y + 1);
            }
        }
    }
    if x1 <= x0 || (x1 - x0).max(y1 - y0) * 2 > p.w.max(p.h) {
        return p;
    }
    let s = (x1 - x0).max(y1 - y0);
    if s > p.w || s > p.h {
        return p;
    }
    let (x0, y0) = (x0.min(p.w - s), y0.min(p.h - s));
    let mut px = Vec::with_capacity((s * s * 4) as usize);
    for y in y0..y0 + s {
        let at = ((y * p.w + x0) * 4) as usize;
        px.extend_from_slice(&p.px[at..at + s as usize * 4]);
    }
    Px { px, w: s, h: s }
}

/// Only the picture itself, without the soft copy and the colour that go behind pages. For what changes all the time.
pub fn bare(g: &Gfx, p: &Px) -> Option<Rc<Pic>> {
    unsafe {
        let tex = upload(&g.d3d, &p.px, p.w, p.h).ok()?;
        g.picture(&tex, None, None, [0.5; 3], 0.5).ok().map(Rc::new)
    }
}
/// A picture that's needed at once and only once, such as what's behind a small window.
pub fn at_once(g: &Gfx, p: &Px) -> Option<Rc<Pic>> {
    let (tint, bright) = tint_of(p);
    let soft = soft_copy(p);
    unsafe {
        let tex = upload(&g.d3d, &p.px, p.w, p.h).ok()?;
        let small = upload(&g.d3d, &soft.px, soft.w, soft.h).ok()?;
        g.picture(&tex, Some(&small), None, tint, bright).ok().map(Rc::new)
    }
}
/// A small, blurred copy, for behind pages and portraits.
fn soft_copy(p: &Px) -> Px {
    let w = 64u32.min(p.w);
    let h = ((w * p.h) as f32 / p.w as f32).round().max(1.0) as u32;
    let mut sum = vec![[0f32; 4]; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let (x0, x1, y0, y1) =
                (x * p.w / w, ((x + 1) * p.w / w).max(x * p.w / w + 1), y * p.h / h, ((y + 1) * p.h / h).max(y * p.h / h + 1));
            let (sx, sy) = (((x1 - x0) / 6).max(1), ((y1 - y0) / 6).max(1));
            let mut n = 0.0;
            let c = &mut sum[(y * w + x) as usize];
            let mut j = y0;
            while j < y1 {
                let mut i = x0;
                while i < x1 {
                    let q = &p.px[((j * p.w + i) * 4) as usize..];
                    for k in 0..4 {
                        c[k] += q[k] as f32;
                    }
                    n += 1.0;
                    i += sx;
                }
                j += sy;
            }
            for v in c.iter_mut() {
                *v /= n;
            }
        }
    }
    for _ in 0..3 {
        for across in [true, false] {
            let from = sum.clone();
            for y in 0..h as i32 {
                for x in 0..w as i32 {
                    let mut c = [0f32; 4];
                    for d in -2..=2 {
                        let (i, j) = if across { ((x + d).within(0, w as i32 - 1), y) } else { (x, (y + d).within(0, h as i32 - 1)) };
                        let q = from[(j * w as i32 + i) as usize];
                        for k in 0..4 {
                            c[k] += q[k] * 0.2;
                        }
                    }
                    sum[(y * w as i32 + x) as usize] = c;
                }
            }
        }
    }
    Px { px: sum.iter().flat_map(|c| [c[0] as u8, c[1] as u8, c[2] as u8, 255]).collect(), w, h }
}
/// The light a picture throws on what's around it: a tiny copy that runs out beyond its edges. Mostly light, so it makes the dark brighter
/// instead of covering it.
fn glow_of(p: &Px) -> Px {
    let e = GLOW as usize;
    let (w, h) = (32usize, 32usize);
    // Of the middle square, which is what a tile shows.
    let side = p.w.min(p.h).max(1);
    let (ox, oy) = ((p.w - side) / 2, (p.h - side) / 2);
    let (tw, th) = (w + 2 * e, h + 2 * e);
    let mut v = vec![[0f32; 4]; tw * th];
    for y in 0..h {
        for x in 0..w {
            let (x0, y0) = (ox + x as u32 * side / w as u32, oy + y as u32 * side / h as u32);
            let (sx, sy) = ((side / w as u32 / 4).max(1), (side / h as u32 / 4).max(1));
            let c = &mut v[(y + e) * tw + x + e];
            for j in 0..4 {
                for i in 0..4 {
                    let q = &p.px[(((y0 + j * sy).min(p.h - 1) * p.w + (x0 + i * sx).min(p.w - 1)) * 4) as usize..];
                    for k in 0..4 {
                        c[k] += q[k] as f32 / 16.0 / 255.0;
                    }
                }
            }
            let l = c[2] * 0.3 + c[1] * 0.59 + c[0] * 0.11;
            let lively = [0, 1, 2].map(|k| ((l + (c[k] - l) * 1.6) * 1.5).max(0.0));
            let most = lively.iter().fold(1.0f32, |a, b| a.max(*b));
            for k in 0..3 {
                c[k] = lively[k] / most;
            }
        }
    }
    for _ in 0..3 {
        for across in [true, false] {
            let from = v.clone();
            let far = 3i32;
            for y in 0..th as i32 {
                for x in 0..tw as i32 {
                    let mut c = [0f32; 4];
                    for d in -far..=far {
                        let (i, j) = if across { (x + d, y) } else { (x, y + d) };
                        if i < 0 || j < 0 || i >= tw as i32 || j >= th as i32 {
                            continue;
                        }
                        let q = from[j as usize * tw + i as usize];
                        for k in 0..4 {
                            c[k] += q[k];
                        }
                    }
                    v[y as usize * tw + x as usize] = c.map(|c| c / (2 * far + 1) as f32);
                }
            }
        }
    }
    Px { px: v.iter().flat_map(|c| [c[0], c[1], c[2], c[3] * 0.45].map(|v| (v * 255.0) as u8)).collect(), w: tw as u32, h: th as u32 }
}
/// The liveliest colour in a picture, and how bright it is on the whole.
fn tint_of(p: &Px) -> ([f32; 3], f32) {
    let mut bins = [[0f32; 4]; 24];
    let (mut light, mut n) = (0f32, 0f32);
    let step = ((p.w * p.h) as usize / 6000).max(1);
    for q in p.px.chunks_exact(4).step_by(step) {
        let a = q[3] as f32 / 255.0;
        if a < 0.5 {
            continue;
        }
        let (b, g, r) = (q[0] as f32 / 255.0, q[1] as f32 / 255.0, q[2] as f32 / 255.0);
        light += r * 0.3 + g * 0.59 + b * 0.11;
        n += 1.0;
        let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
        let c = hi - lo;
        if c < 0.08 {
            continue;
        }
        let hue = if hi == r {
            ((g - b) / c).rem_euclid(6.0)
        } else if hi == g {
            (b - r) / c + 2.0
        } else {
            (r - g) / c + 4.0
        };
        let k = c * c * (0.3 + hi);
        let bin = &mut bins[(hue * 4.0) as usize % 24];
        for (v, x) in bin.iter_mut().zip([r, g, b, 1.0]) {
            *v += x * k;
        }
    }
    let best = (0..24)
        .max_by(|&a, &b| {
            let s = |i: usize| bins[i][3] + 0.5 * (bins[(i + 1) % 24][3] + bins[(i + 23) % 24][3]);
            s(a).total_cmp(&s(b))
        })
        .unwrap();
    let c = bins[best];
    (if c[3] < 0.5 { [0.42, 0.5, 0.62] } else { [c[0] / c[3], c[1] / c[3], c[2] / c[3]] }, if n > 0.0 { light / n } else { 0.3 })
}
/// Four colours, from dark to light, that go with an icon.
fn palette_of(p: &Px) -> paint::Palette {
    let ([r, g, b], _) = tint_of(p);
    let hi = r.max(g).max(b).max(0.01);
    let full = [r / hi, g / hi, b / hi];
    let to = |k: f32, white: f32| full.map(|c| ((c * (1.0 - white) + white) * k * 255.0).within(0.0, 255.0) as u8);
    [to(0.08, 0.12), to(0.42, 0.03), to(0.86, 0.1), to(1.0, 0.55)]
}

/// How large a picture is, from the first part of its file. Quick enough to ask while a note is laid out.
pub fn dims(path: &std::path::Path) -> Option<(f32, f32)> {
    use std::io::Read;
    let mut b = vec![];
    let mut f = std::fs::File::open(path).ok()?;
    (&mut f).take(64).read_to_end(&mut b).ok()?;
    if b.starts_with(&[0xff, 0xd8]) {
        f.take(300_000).read_to_end(&mut b).ok()?;
    }
    // Only photos say it further on.
    let be = |i: usize| b.get(i..i + 2).map(|v| u16::from_be_bytes([v[0], v[1]]) as u32);
    let le = |i: usize| b.get(i..i + 2).map(|v| u16::from_le_bytes([v[0], v[1]]) as u32);
    let out = |w: u32, h: u32| (w > 0 && h > 0).then_some((w as f32, h as f32));
    if b.starts_with(b"\x89PNG") {
        return out(be(16)? << 16 | be(18)?, be(20)? << 16 | be(22)?);
    }
    if b.starts_with(b"GIF8") {
        return out(le(6)?, le(8)?);
    }
    if b.starts_with(b"BM") {
        return out(le(18)? | le(20)? << 16, le(22)? | le(24)? << 16);
    }
    if b.starts_with(b"RIFF") && b.get(8..12)? == b"WEBP" {
        return match b.get(12..16)? {
            b"VP8X" => out((le(24)? | (*b.get(26)? as u32) << 16) + 1, (le(27)? | (*b.get(29)? as u32) << 16) + 1),
            b"VP8 " => out(le(26)? & 0x3fff, le(28)? & 0x3fff),
            b"VP8L" => {
                let v = le(21)? | le(23)? << 16;
                out((v & 0x3fff) + 1, (v >> 14 & 0x3fff) + 1)
            }
            _ => None,
        };
    }
    if !b.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let (mut i, mut turned) = (2, false);
    while i + 4 < b.len() {
        if b[i] != 0xff {
            i += 1;
            continue;
        }
        let m = b[i + 1];
        if m == 0xff || (0xd0..=0xd9).contains(&m) || m == 1 {
            i += if m == 0xff { 1 } else { 2 };
            continue;
        }
        let n = be(i + 2)? as usize;
        if m == 0xe1 && b.get(i + 4..i + 8) == Some(b"Exif") {
            let t = i + 10;
            let big = b.get(t) == Some(&b'M');
            let rd = |k: usize| if big { be(k) } else { le(k) };
            let rd4 = |k: usize| Some(if big { be(k)? << 16 | be(k + 2)? } else { le(k)? | le(k + 2)? << 16 });
            let d = t + rd4(t + 4)? as usize;
            for e in 0..rd(d).unwrap_or(0) as usize {
                let at = d + 2 + e * 12;
                if rd(at) == Some(0x112) {
                    turned = rd(at + 8).unwrap_or(1) >= 5;
                }
            }
        }
        if (0xc0..=0xcf).contains(&m) && ![0xc4, 0xc8, 0xcc].contains(&m) {
            let (h, w) = (be(i + 5)?, be(i + 7)?);
            return if turned { out(h, w) } else { out(w, h) };
        }
        i += 2 + n;
    }
    None
}

#[cfg(test)]
mod tests {
    /// Files have an icon, whichever way their slashes go, and so do programs from the Start menu, whose names aren't files.
    #[test]
    fn icons() {
        unsafe {
            let _ = super::CoInitializeEx(None, super::COINIT_APARTMENTTHREADED | super::COINIT_DISABLE_OLE1DDE);
            for p in ["C:/Windows/explorer.exe", r"C:\Windows\explorer.exe", r"shell:AppsFolder\Microsoft.Windows.Explorer"] {
                assert!(super::shell(std::path::Path::new(p), 64).is_some_and(|x| x.w > 8), "{p} has no icon");
            }
        }
    }
}
