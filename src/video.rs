//! Films, right here in the window. Windows' own player reads them and hands over one picture after another; the controls are ours.
mod extra;
use crate::base::Within;
use crate::{
    app::*,
    boxes::{Form, Options},
    gfx::*,
    media::*,
    pics::*,
    sounds::Sound,
    ui::*,
    vault::*,
};
use std::{
    path::Path,
    rc::Rc,
    sync::{Arc, Mutex, mpsc},
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct3D::*,
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        Media::{MediaFoundation::*, timeBeginPeriod, timeEndPeriod},
        System::{Com::*, Power::*},
    },
    core::*,
};

pub type Line = Arc<Mutex<Vec<(u32, usize)>>>;
/// What Windows reports while it plays, from a thread of its own.
#[implement(IMFMediaEngineNotify)]
struct Told {
    line: Line,
    wake: Arc<dyn Fn() + Send + Sync>,
}
impl IMFMediaEngineNotify_Impl for Told_Impl {
    fn EventNotify(&self, event: u32, p1: usize, _p2: u32) -> Result<()> {
        if event != MF_MEDIA_ENGINE_EVENT_TIMEUPDATE.0 as u32 {
            self.line.lock().unwrap().push((event, p1));
            (self.wake)();
        }
        Ok(())
    }
}

/// Where the film's pictures arrive. The player has the graphics chip's door for itself, so drawing never has to wait for it: it leaves
/// each picture on a texture both can use, and that's copied.
struct Canvas {
    theirs: ID3D11Texture2D,
    key: IDXGIKeyedMutex,
    ours: ID3D11Texture2D,
    lock: IDXGIKeyedMutex,
    shown: ID3D11Texture2D,
    pic: Rc<Pic>,
    w: u32,
    h: u32,
}
impl Canvas {
    unsafe fn new(d3d: &ID3D11Device, g: &Gfx, w: u32, h: u32) -> Result<Canvas> {
        unsafe {
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
                CPUAccessFlags: 0,
                MiscFlags: D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0 as u32,
            };
            let mut t = None;
            d3d.CreateTexture2D(&desc, None, Some(&mut t))?;
            let theirs: ID3D11Texture2D = t.ok_or(Error::from(E_FAIL))?;
            let door = theirs.cast::<IDXGIResource>()?.GetSharedHandle()?;
            let mut t: Option<ID3D11Texture2D> = None;
            g.d3d.OpenSharedResource(door, &mut t)?;
            let ours = t.ok_or(Error::from(E_FAIL))?;
            let mut t = None;
            g.d3d.CreateTexture2D(&D3D11_TEXTURE2D_DESC { MiscFlags: 0, ..desc }, None, Some(&mut t))?;
            let shown: ID3D11Texture2D = t.ok_or(Error::from(E_FAIL))?;
            let pic = Rc::new(g.picture(&shown, None, None, [0.0; 3], 0.0)?);
            Ok(Canvas { key: theirs.cast()?, lock: ours.cast()?, theirs, ours, shown, pic, w, h })
        }
    }
}

pub struct Player {
    pub e: IMFMediaEngineEx,
    pub line: Line,
    /// Not for sound alone.
    d3d: Option<ID3D11Device>,
    _doors: Option<IMFDXGIDeviceManager>,
    canvas: Option<Canvas>,
    /// There's a picture that wasn't fetched yet.
    fresh: bool,
    size: (u32, u32),
    shape: f32,
}
/// Its parts may be used by any thread. The canvas is made and given back where it's drawn.
unsafe impl Send for Player {}
pub struct Chip(IDXGIAdapter);
unsafe impl Send for Chip {}
impl Player {
    /// Takes a moment, so it happens on another thread. Without a chip there's only sound.
    pub unsafe fn open(chip: Option<Chip>, path: &str, silent: bool, line: Line, wake: Arc<dyn Fn() + Send + Sync>) -> Result<Player> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            crate::song::start_media(MFSTARTUP_LITE)?;
            let made = (|| {
                let told: IMFMediaEngineNotify = Told { line: line.clone(), wake }.into();
                let mut with = None;
                MFCreateAttributes(&mut with, 3)?;
                let with = with.ok_or(Error::from(E_FAIL))?;
                with.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &told)?;
                let (d3d, doors) = match chip {
                    None => (None, None),
                    Some(chip) => {
                        let (mut d3d, mut im) = (None, None);
                        D3D11CreateDevice(
                            &chip.0,
                            D3D_DRIVER_TYPE_UNKNOWN,
                            HMODULE::default(),
                            D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_VIDEO_SUPPORT,
                            None,
                            D3D11_SDK_VERSION,
                            Some(&mut d3d),
                            None,
                            Some(&mut im),
                        )?;
                        let (d3d, im): (ID3D11Device, ID3D11DeviceContext) =
                            (d3d.ok_or(Error::from(E_FAIL))?, im.ok_or(Error::from(E_FAIL))?);
                        let _ = im.cast::<ID3D11Multithread>()?.SetMultithreadProtected(true);
                        let (mut token, mut doors) = (0, None);
                        MFCreateDXGIDeviceManager(&mut token, &mut doors)?;
                        let doors = doors.ok_or(Error::from(E_FAIL))?;
                        doors.ResetDevice(&d3d, token)?;
                        with.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &doors)?;
                        with.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32)?;
                        (Some(d3d), Some(doors))
                    }
                };
                let maker: IMFMediaEngineClassFactory = CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER)?;
                let e: IMFMediaEngineEx = maker
                    .CreateInstance(
                        if silent { MF_MEDIA_ENGINE_FORCEMUTE.0 as u32 } else { 0 }
                            | if d3d.is_none() { MF_MEDIA_ENGINE_AUDIOONLY.0 as u32 } else { 0 },
                        &with,
                    )?
                    .cast()?;
                let file = MFCreateFile(MF_ACCESSMODE_READ, MF_OPENMODE_FAIL_IF_NOT_EXIST, MF_FILEFLAGS_NONE, &HSTRING::from(path))?;
                e.SetPreload(MF_MEDIA_ENGINE_PRELOAD_AUTOMATIC)?;
                e.SetSourceFromByteStream(&file, &BSTR::from(path))?;
                Ok(Player { e, line, d3d, _doors: doors, canvas: None, fresh: false, size: (0, 0), shape: 16.0 / 9.0 })
            })();
            if made.is_err() {
                let _ = MFShutdown();
            }
            made
        }
    }
    pub fn now(&self) -> f64 {
        unsafe { self.e.GetCurrentTime() }
    }
    pub fn length(&self) -> f64 {
        let d = unsafe { self.e.GetDuration() };
        if d.is_finite() { d.max(0.0) } else { 0.0 }
    }
    fn paused(&self) -> bool {
        unsafe { self.e.IsPaused().as_bool() }
    }
    fn ended(&self) -> bool {
        unsafe { self.e.IsEnded().as_bool() }
    }
    fn seeking(&self) -> bool {
        unsafe { self.e.IsSeeking().as_bool() }
    }
    /// Whether the film has moved on to another picture.
    fn moved(&mut self) -> bool {
        if !self.fresh {
            let mut at = 0i64;
            let said = unsafe { (Interface::vtable(&self.e).base__.OnVideoStreamTick)(Interface::as_raw(&self.e), &mut at) };
            self.fresh = said == S_OK;
        }
        self.fresh
    }
    fn measure(&mut self) {
        let (mut w, mut h, mut x, mut y) = (0, 0, 0, 0);
        unsafe {
            let _ = self.e.GetNativeVideoSize(Some(&mut w), Some(&mut h));
            let _ = self.e.GetVideoAspectRatio(Some(&mut x), Some(&mut y));
        }
        self.size = (w, h);
        self.shape = if x > 0 && y > 0 {
            x as f32 / y as f32
        } else if h > 0 {
            w as f32 / h as f32
        } else {
            16.0 / 9.0
        };
    }
    /// Fetches the picture the film is at.
    unsafe fn take(&mut self, g: &Gfx) -> Result<()> {
        unsafe {
            self.fresh = false;
            let (w, h) = self.size;
            if w == 0 || h == 0 {
                return Ok(());
            }
            let k = (g.w / w as f32).min(g.h / h as f32).within(0.05, 1.0);
            let (w, h) = (((w as f32 * k).round() as u32).max(2), ((h as f32 * k).round() as u32).max(2));
            if self.canvas.as_ref().is_none_or(|c| (c.w, c.h) != (w, h)) {
                self.canvas = None;
                let Some(d3d) = &self.d3d else { return Ok(()) };
                self.canvas = Some(Canvas::new(d3d, g, w, h)?);
            }
            let c = self.canvas.as_ref().unwrap();
            c.key.AcquireSync(0, 500)?;
            let done = self.e.cast::<IMFMediaEngine>()?.TransferVideoFrame(
                &c.theirs,
                None,
                &RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 },
                Some(&MFARGB { rgbAlpha: 255, ..Default::default() }),
            );
            c.key.ReleaseSync(0)?;
            done?;
            c.lock.AcquireSync(0, 500)?;
            g.im.CopyResource(&c.shown, &c.ours);
            c.lock.ReleaseSync(0)
        }
    }
    /// Letting go of a film can take a moment as well.
    pub fn close(mut self) {
        self.canvas = None;
        std::thread::spawn(move || unsafe {
            let me = self;
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let _ = me.e.Shutdown();
            drop(me);
            let _ = MFShutdown();
        });
    }
}

/// The film that's open.
pub struct Film {
    pub path: String,
    come: Option<mpsc::Receiver<Result<Player>>>,
    p: Option<Player>,
    /// Windows can't play it.
    pub bad: bool,
    /// Windows only knows how to play its sound.
    blind: bool,
    /// Its first picture is there.
    pub there: bool,
    /// It knows how long it is and has begun.
    begun: bool,
    /// Where you want to go, while it's still on its way.
    to: Option<f64>,
    asked: f64,
    saved: f64,
    awake: bool,
    again: bool,
    rate: f64,
    /// A bit that plays round and round: where it starts and ends.
    repeat: (Option<f64>, Option<f64>),
    tutorial: bool,
    /// Paused by tutorial mode, so it goes on by itself.
    held: bool,
}
impl Film {
    pub fn playing(&self) -> bool {
        self.begun && !self.bad && self.p.as_ref().is_some_and(|p| !p.paused() && !p.ended())
    }
    pub fn ended(&self) -> bool {
        self.begun && self.p.as_ref().is_some_and(|p| p.ended())
    }
    pub fn busy(&self) -> bool {
        !self.bad && (self.come.is_some() || !self.there || self.to.is_some() || self.p.as_ref().is_some_and(|p| p.seeking()))
    }
    pub fn at(&self) -> f64 {
        self.to.unwrap_or_else(|| self.p.as_ref().map_or(0.0, |p| p.now()))
    }
    pub fn length(&self) -> f64 {
        self.p.as_ref().map_or(0.0, |p| p.length())
    }
    /// For tests.
    pub fn about(&self) -> String {
        format!(
            "{} {} {}/{} {:?}{}",
            stem(&self.path),
            if self.bad {
                "failed"
            } else if self.come.is_some() {
                "opening"
            } else if self.ended() {
                "ended"
            } else if self.playing() {
                "playing"
            } else {
                "paused"
            },
            length(self.at() as f32),
            length(self.length() as f32),
            self.p.as_ref().map_or((0, 0), |p| p.size),
            if self.rate != 1.0 { format!(" {}x", self.rate) } else { String::new() }
        )
    }
}

impl App {
    pub fn open_film(&mut self, path: &str) {
        self.open_films(vec![path.to_string()], path);
    }
    /// Plays a film out of a list. PageUp and PageDown go to the others.
    pub fn open_films(&mut self, list: Vec<String>, path: &str) {
        let at = list.iter().position(|x| x == path).unwrap_or(0);
        self.sound(Sound::Open);
        self.start_film(path);
        let v = FilmPage { list, at, seen: self.t, pull: None, facts: None, mouse: (-1.0, -1.0), clicked: -9.0, notes_open: false };
        self.open_box(Box::new(v), true);
    }
    fn start_film(&mut self, path: &str) {
        self.end_film();
        let (say, come) = mpsc::channel();
        let (line, wake, silent, p) = (Line::default(), self.wake.clone(), self.testing || !self.os.real, path.to_string());
        let chip = unsafe { self.g.d3d.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()) }.map(Chip);
        let w2 = wake.clone();
        std::thread::spawn(move || {
            let made = chip.and_then(|c| unsafe { Player::open(Some(c), &p, silent, line, w2) });
            let _ = say.send(made);
            wake();
        });
        self.film = Some(Film {
            path: path.into(),
            come: Some(come),
            p: None,
            bad: false,
            blind: false,
            there: false,
            begun: false,
            to: None,
            asked: 0.0,
            saved: self.t,
            awake: false,
            again: false,
            rate: 1.0,
            repeat: (None, None),
            tutorial: false,
            held: false,
        });
        self.s.add("films");
    }
    fn end_film(&mut self) {
        self.keep_place();
        self.film_awake(false);
        if let Some(f) = self.film.take() {
            if let Some(p) = f.p {
                p.close();
            } else if let Some(c) = f.come {
                std::thread::spawn(move || {
                    if let Ok(Ok(p)) = c.recv() {
                        p.close();
                    }
                });
            }
        }
        self.film_at = f64::MAX;
    }
    /// Remembers where you are, so it goes on there next time.
    fn keep_place(&mut self) {
        let Some(f) = &self.film else { return };
        if !f.begun || f.bad {
            return;
        }
        let (at, all, path) = (f.at() as f32, f.length() as f32, f.path.clone());
        if all < 30.0 {
            return;
        }
        self.s.films.retain(|x| x.0 != path);
        if at > 8.0 && at < all - (all * 0.03).within(4.0, 90.0) {
            self.s.films.insert(0, (path, at));
            self.s.films.truncate(80);
        }
        self.s.dirty = true;
    }
    /// While a film plays, the screen stays on and the clock is exact enough for every picture.
    fn film_awake(&mut self, on: bool) {
        let real = self.os.real;
        let Some(f) = &mut self.film else { return };
        if f.awake == on {
            return;
        }
        f.awake = on;
        unsafe {
            if on {
                timeBeginPeriod(1);
            } else {
                timeEndPeriod(1);
            }
            if real {
                SetThreadExecutionState(if on { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
            }
        }
    }
    fn film_level(&mut self) {
        let (v, off) = ((self.s.film_level.min(100) as f64 / 100.0).powf(1.6), self.s.film_mute);
        if let Some(p) = self.film.as_ref().and_then(|f| f.p.as_ref()) {
            unsafe {
                let _ = p.e.SetVolume(v);
                let _ = p.e.SetMuted(off);
            }
        }
    }
    pub fn film_plays(&self) -> bool {
        self.film.as_ref().is_some_and(|f| f.playing())
    }
    /// Asked by the window every few milliseconds: is there anything new to draw?
    pub fn film_moved(&mut self) -> bool {
        self.film.as_mut().and_then(|f| f.p.as_mut()).is_some_and(|p| p.moved())
    }
    pub fn pause_film(&mut self) {
        if self.film_plays() {
            if let Some(p) = &mut self.film.as_mut().unwrap().p {
                unsafe {
                    let _ = p.e.Pause();
                }
                p.fresh = true;
            }
            self.keep_place();
            self.film_awake(false);
        }
    }
    fn play_film(&mut self) {
        let Some(f) = &mut self.film else { return };
        if f.ended() {
            f.to = None;
            if let Some(p) = &f.p {
                unsafe {
                    let _ = p.e.SetCurrentTime(0.0);
                }
            }
        }
        if let Some(p) = &f.p {
            unsafe {
                let _ = p.e.Play();
            }
        }
    }
    /// Goes to a moment. While it's still on its way to one, only the last wish counts.
    fn film_to(&mut self, at: f64) {
        let Some(f) = &mut self.film else { return };
        if !f.begun {
            return;
        }
        let all = f.length();
        f.to = Some(at.within(0.0, (all - 0.05).max(0.0)));
    }
    /// Looks after the film once per picture.
    pub fn tend_film(&mut self) {
        if self.film.is_none() {
            return;
        }
        self.tend_film_extras();
        let is = |v: &dyn View| v.name() == "film";
        let at = self.views.iter().position(|l| l.view.as_ref().is_some_and(|v| is(&**v)));
        let open = at.is_some();
        if at
            .is_some_and(|i| self.views[i + 1..].iter().any(|l| l.view.as_ref().is_some_and(|v| !matches!(v.name(), "options" | "centre"))))
        {
            self.pause_film();
        }
        if !open {
            self.pause_film();
            if !self.leaving.iter().any(|l| is(&*l.view)) {
                return self.end_film();
            }
        }
        let t = self.t;
        let f = self.film.as_mut().unwrap();
        if let Some(c) = &f.come {
            match c.try_recv() {
                Ok(Ok(p)) => {
                    f.come = None;
                    f.p = Some(p);
                    self.film_level();
                }
                Ok(Err(e)) => {
                    f.come = None;
                    f.bad = true;
                    self.log.push(format!("film: {e}"));
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    f.come = None;
                    f.bad = true;
                }
                Err(_) => {}
            }
        }
        let f = self.film.as_mut().unwrap();
        let Some(p) = &mut f.p else { return };
        let said = std::mem::take(&mut *p.line.lock().unwrap());
        let mut begin = false;
        for (e, p1) in said {
            match MF_MEDIA_ENGINE_EVENT(e as i32) {
                MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA => {
                    p.measure();
                    begin = !f.begun;
                    if !unsafe { p.e.HasVideo().as_bool() } {
                        f.blind = true;
                        f.there = true;
                    }
                }
                MF_MEDIA_ENGINE_EVENT_FORMATCHANGE => p.measure(),
                MF_MEDIA_ENGINE_EVENT_ERROR => {
                    f.bad = true;
                    self.log.push(format!("film: Windows says {p1}"));
                }
                _ => {}
            }
        }
        if begin {
            f.begun = true;
            let from = self.s.films.iter().find(|x| x.0 == f.path).map(|x| x.1 as f64).filter(|x| *x < p.length() - 2.0);
            unsafe {
                if let Some(x) = from {
                    let _ = p.e.SetCurrentTime(x);
                }
                if open {
                    let _ = p.e.Play();
                }
            }
            if from.is_some() {
                self.toasts.with("rewind", "Going on where you left off.", act(|a| a.film_to(0.0)));
            }
        }
        let f = self.film.as_mut().unwrap();
        let p = f.p.as_mut().unwrap();
        if let Some(x) = f.to {
            if (p.now() - x).abs() < 0.05 && !p.seeking() {
                f.to = None;
            } else if !p.seeking() {
                if f.asked == x {
                    f.to = None;
                } else {
                    f.asked = x;
                    unsafe {
                        let _ = p.e.SetCurrentTime(x);
                    }
                }
            }
        }
        if f.to.is_none() {
            f.asked = -1.0;
        }
        if !f.bad && p.moved() {
            match unsafe { p.take(&self.g) } {
                Ok(()) => {
                    if p.canvas.is_some() {
                        f.there = true;
                    }
                }
                Err(e) => self.log.push(format!("film: {e}")),
            }
        }
        let (on, busy) = (f.playing(), f.busy());
        if on && t - f.saved > 20.0 {
            f.saved = t;
            self.keep_place();
        }
        self.film_awake(on);
        if on {
            self.used = t;
        }
        self.film_at = if on || busy { t + 0.004 } else { f64::MAX };
    }
    /// The picture the film is at, as a file in memory.
    fn film_picture(&mut self) -> Option<Vec<u8>> {
        let c = self.film.as_ref()?.p.as_ref()?.canvas.as_ref()?;
        let px = self.g.read(&c.shown).ok()?;
        jpeg(&Px { px, w: c.w, h: c.h }, 0.94)
    }
    fn film_name(&self) -> String {
        let Some(f) = &self.film else { return String::new() };
        format!("{} at {}", stem(&f.path), length(f.at() as f32).replace(':', "."))
    }
    fn film_to_note(&mut self) {
        let Some(b) = self.film_picture() else { return self.toasts.problem("That didn't work. Try again in a moment.") };
        let name = format!("{}.jpg", self.film_name());
        let list = self.facts.recent.clone();
        self.note_box("Which note does this moment go into?", list, None, move |a: &mut App, n: &str| {
            let Some(p) = a.put_in(&b, &name, stem(n)) else { return };
            let line = format!("![[{}]]", last(&p));
            if a.change(n, "The picture is out of the note again.", |t| Some(crate::change::under_notes(t, &line))) {
                a.sound(Sound::Saved);
                let q = n.to_string();
                a.toasts.with("file-plus", format!("It's in {} now.", stem(n)), act(move |a| a.open_note(&q, None)));
            }
        });
    }
}

pub struct FilmPage {
    list: Vec<String>,
    at: usize,
    /// When you last did something: the controls go away after a moment.
    seen: f64,
    /// You're pulling the timeline, or the volume.
    pull: Option<Pull>,
    facts: Option<(usize, String, String)>,
    mouse: (f32, f32),
    clicked: f64,
    notes_open: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Pull {
    Time,
    Level,
}
const REST: f64 = 2.6;
impl FilmPage {
    fn shown(&self, a: &App) -> bool {
        let f = a.film.as_ref();
        a.t - self.seen < REST || self.pull.is_some() || f.is_none_or(|f| f.bad || f.blind || f.there && !f.playing() && !f.busy())
    }
    /// How far one press goes: less in a short film.
    fn step(a: &App) -> f64 {
        let all = a.film.as_ref().map_or(0.0, |f| f.length());
        if all < 40.0 {
            2.0
        } else if all < 300.0 {
            5.0
        } else {
            10.0
        }
    }
    fn bar(a: &App) -> R {
        let u = a.u.max(0.8 * a.dpi);
        r(a.edge(), a.g.h - 152.0 * u, a.g.w - a.edge() * 2.0, 6.0 * u)
    }
    fn level_bar(a: &App) -> R {
        let u = a.u.max(0.8 * a.dpi);
        r(a.edge() + 40.0 * u, a.g.h - 81.0 * u, 120.0 * u, 5.0 * u)
    }
    fn go(&mut self, a: &mut App, d: i32) {
        let to = self.at as i32 + d;
        if to < 0 || to >= self.list.len() as i32 {
            return a.sound(Sound::End);
        }
        self.at = to as usize;
        let p = self.list[self.at].clone();
        a.sound(Sound::Move);
        a.start_film(&p);
        if let Some(l) = a.views.last_mut() {
            l.back = id(("media", Path::new(&p).to_path_buf()));
        }
    }
    fn toggle(&mut self, a: &mut App) {
        a.sound(Sound::Select);
        if a.film_plays() {
            a.pause_film();
        } else {
            a.play_film();
        }
    }
    fn pulled(&mut self, a: &mut App, x: f32) {
        match self.pull {
            Some(Pull::Time) => {
                let b = Self::bar(a);
                let all = a.film.as_ref().map_or(0.0, |f| f.length());
                a.film_to(((x - b.x) / b.w).within(0.0, 1.0) as f64 * all);
            }
            Some(Pull::Level) => {
                let b = Self::level_bar(a);
                let v = (((x - b.x) / b.w).within(0.0, 1.0) * 100.0).round() as u32;
                self.level(a, v);
            }
            None => {}
        }
    }
    fn level(&mut self, a: &mut App, v: u32) {
        a.s.film_level = v.min(100);
        a.s.film_mute = false;
        a.s.dirty = true;
        a.film_level();
    }
    fn speed(&mut self, a: &mut App, d: i32) {
        const ALL: [f64; 7] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
        let Some(f) = &mut a.film else { return };
        let i = ALL.iter().position(|x| *x == f.rate).unwrap_or(3) as i32 + d;
        if i < 0 || i as usize >= ALL.len() {
            return a.sound(Sound::End);
        }
        f.rate = ALL[i as usize];
        if let Some(p) = &f.p {
            unsafe {
                let _ = p.e.SetPlaybackRate(f.rate);
                let _ = p.e.SetDefaultPlaybackRate(f.rate);
            }
        }
        a.sound(Sound::Move);
    }
    fn frame(&mut self, a: &mut App, on: bool) {
        a.pause_film();
        if let Some(p) = a.film.as_ref().and_then(|f| f.p.as_ref()) {
            unsafe {
                let _ = p.e.FrameStep(on);
            }
        }
        a.film_at = a.t;
    }
}
impl View for FilmPage {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        "film"
    }
    fn look(&self, _a: &App) -> Look {
        Look { blur: 1.0, dim: 0.9, shade: 0.0, banner: 0.0, scroll: 0.0, near: 0.05 }
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let f = a.film.as_ref();
        if f.is_some_and(|f| f.bad) {
            return vec![(Cap::Open, "Open in another app"), (Cap::Back, "Back")];
        }
        let step = match Self::step(a) as i32 {
            2 => "2 seconds",
            5 => "5 seconds",
            _ => "10 seconds",
        };
        vec![
            (Cap::Text("←"), ""),
            (Cap::Text("→"), step),
            (
                Cap::Open,
                if a.film_plays() {
                    "Pause"
                } else if f.is_some_and(|f| f.ended()) {
                    "Again"
                } else {
                    "Play"
                },
            ),
            (Cap::Options, "Options"),
            (Cap::Back, "Back"),
        ]
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, k) = (a.g.w, a.g.h, a.px());
        let u = a.u.max(0.8 * a.dpi);
        a.g.fill(r(0.0, 0.0, w, h), rgba(0, 0, 0, 1.0));
        a.ui.row = 1;
        a.ui.put(&a.g, id("the film"), r(0.0, 0.0, w, h), Act::Tell(1)).mouse_only = true;
        if a.ui.mouse() != self.mouse {
            if self.mouse.0 >= 0.0 && !a.ui.keys {
                self.seen = a.t;
            }
            self.mouse = a.ui.mouse();
        }
        let Some(f) = &a.film else { return };
        let (blind, there, bad, busy, playing, ended, rate, again) =
            (f.blind, f.there, f.bad, f.busy(), f.playing(), f.ended(), f.rate, f.again);
        let (at, all) = (f.at(), f.length());
        if there && let Some((pic, shape)) = f.p.as_ref().and_then(|p| Some((p.canvas.as_ref()?.pic.clone(), p.shape))) {
            let (bw, bh) = if w / h > shape { (h * shape, h) } else { (w, w / shape) };
            let b = r(((w - bw) / 2.0).round(), ((h - bh) / 2.0).round(), bw.round(), bh.round());
            let k = a.ui.ease(id(("film there", &self.list[self.at])), 1.0, 0.25);
            a.g.part(&pic, b, 0.0, k, b);
        }
        if bad || blind {
            a.g.text(
                if bad { "Windows can't play this video." } else { "Windows can only play the sound of this video." },
                0.0,
                h / 2.0 - 34.0 * k,
                font(24.0 * k).bold().centre(),
                w,
                white(1.0),
            );
            a.g.text(
                if bad { "Another app may be able to." } else { "Another app may be able to show it: press O for more." },
                0.0,
                h / 2.0 + 4.0 * k,
                font(17.0 * k).centre(),
                w,
                QUIET,
            );
        }
        let slow = a.ui.ease(id("film waits"), (busy && !bad) as u8 as f32, 0.7);
        if slow > 0.6 {
            let c = (w / 2.0, h / 2.0);
            a.g.save();
            a.g.fade((slow - 0.6) * 2.5);
            a.g.dot(c.0, c.1, 34.0 * k, night(0.6));
            a.g.spin(c.0, c.1, (a.t * 360.0 % 360.0) as f32);
            a.g.icon("loader-circle", c.0 - 16.0 * k, c.1 - 16.0 * k, 32.0 * k, 2.0, white(0.85));
            a.g.restore();
            a.ui.moving = true;
        }
        let show = self.shown(a);
        if show && playing {
            a.ui.wake_at(self.seen + REST);
        }
        let on = a.ui.ease(id("film bars"), show as u8 as f32, 0.26);
        if !show && !a.no_mouse && a.top_view_is_drawn() && playing {
            a.no_mouse = true;
        }
        if on < 0.01 {
            return;
        }
        if playing {
            a.ui.wake_at(a.t + 0.25);
        }
        a.g.save();
        a.g.fade(on);
        let deep = 330.0 * u;
        a.g.blend(
            r(0.0, h - deep, w, deep),
            0.0,
            (0.0, h - deep),
            (0.0, h),
            &[(0.0, rgba(0, 0, 0, 0.0)), (0.45, rgba(0, 0, 0, 0.5)), (1.0, rgba(0, 0, 0, 0.88))],
        );
        if self.facts.as_ref().is_none_or(|x| x.0 != self.at) {
            let p = &self.list[self.at];
            let (n, l) = a
                .media
                .one(Path::new(p))
                .map_or_else(|| (stem(&p.replace('\\', "/")).to_string(), String::new()), |o| (o.name(), o.facts()));
            self.facts = Some((self.at, n, l));
        }
        let (_, name, facts) = self.facts.clone().unwrap();
        let bar = Self::bar(a);
        let size = a.m(17.0, 27.0);
        let y = bar.y - size * 1.34 - 20.0 * u;
        let t = a.g.text(&name, bar.x, y, font(size).bold(), bar.w * 0.55, white(1.0));
        let mut more = vec![];
        if self.list.len() > 1 {
            more.push(format!("{} of {}", self.at + 1, self.list.len()));
        }
        if !facts.is_empty() {
            more.push(facts);
        }
        if rate != 1.0 {
            more.push(format!("{rate}× speed"));
        }
        if again {
            more.push("Again and again".into());
        }
        let small = a.m(13.5, 18.0);
        a.g.text(&more.join("   ·   "), bar.x + t.0 + 22.0 * u, y + size * 1.02 - small * 1.02, font(small), bar.w - t.0 - 22.0 * u, QUIET);
        if !bad {
            // the timeline
            let near = r(bar.x, bar.y - 14.0 * u, bar.w, bar.h + 28.0 * u);
            a.ui.put(&a.g, id("film bar"), near, Act::None).mouse_only = true;
            let part = if all > 0.0 { (at / all).within(0.0, 1.0) as f32 } else { 0.0 };
            let hot = a.ui.ease(id("film bar hot"), (a.ui.hot(id("film bar")) || self.pull == Some(Pull::Time)) as u8 as f32, 0.15);
            let b = bar.grow(1.5 * u * hot);
            let b = r(bar.x, b.y, bar.w, b.h);
            a.g.block(b, b.h / 2.0, white(0.26));
            a.g.block(r(b.x, b.y, (b.w * part).max(b.h), b.h), b.h / 2.0, white(1.0));
            a.g.dot(b.x + b.w * part, b.cy(), (8.0 + 3.0 * hot) * u, white(1.0));
            if hot > 0.3 && self.pull.is_none() && all > 0.0 {
                let x = a.ui.mouse().0.within(bar.x, bar.right());
                let l = length(((x - bar.x) / bar.w) * all as f32);
                let q = a.g.words(&l, font(14.0 * k).weight(600).digits(), 200.0 * k);
                let p = r(x - q.w / 2.0 - 11.0 * k, bar.y - 46.0 * k, q.w + 22.0 * k, 28.0 * k);
                a.g.block(p, 8.0 * k, rgba(24, 30, 40, 0.96));
                a.g.say(&q, p.x + 11.0 * k, p.y + (p.h - q.h) / 2.0, white(1.0));
            }
            let s = a.m(13.5, 17.0);
            a.g.text(&length(at as f32), bar.x, bar.bottom() + 13.0 * u, font(s).digits(), 200.0 * u, white(0.92));
            if all > 0.0 {
                a.g.text(
                    &format!("−{}", length((all - at) as f32)),
                    bar.right() - 200.0 * u,
                    bar.bottom() + 13.0 * u,
                    font(s).digits().right(),
                    200.0 * u,
                    white(0.92),
                );
            }
            // back, pause, on
            let cy = h - 78.0 * u;
            for (i, (dx, d, icon)) in [
                (-88.0, 25.0, "rewind"),
                (
                    0.0,
                    34.0,
                    if ended {
                        "repeat"
                    } else if playing {
                        "pause"
                    } else {
                        "play"
                    },
                ),
                (88.0, 25.0, "fast-forward"),
            ]
            .into_iter()
            .enumerate()
            {
                let c = r(w / 2.0 + (dx - d) * u, cy - d * u, d * 2.0 * u, d * 2.0 * u);
                let key = id(("film button", i));
                a.ui.put(&a.g, key, c, Act::Tell(if i == 1 { 1 } else { 10 + i as u32 })).mouse_only = true;
                let hot = a.ui.ease(key ^ 3, a.ui.hot(key) as u8 as f32, 0.15);
                let main = i == 1;
                a.g.dot(c.cx(), c.cy(), d * u * (1.0 + 0.05 * hot), if main { white(0.94 + 0.06 * hot) } else { white(0.14 + 0.16 * hot) });
                let s = d * u * if main { 0.82 } else { 0.84 };
                a.g.icon(
                    icon,
                    c.cx() - s / 2.0 + if icon == "play" { 1.5 * u } else { 0.0 },
                    c.cy() - s / 2.0,
                    s,
                    2.2,
                    if main { rgba(10, 14, 22, 1.0) } else { white(1.0) },
                );
            }
            // how loud
            let l = Self::level_bar(a);
            let off = a.s.film_mute || a.s.film_level == 0;
            let v = if off { 0.0 } else { a.s.film_level as f32 / 100.0 };
            let i = 22.0 * u;
            let key = id("film mute");
            a.ui.put(&a.g, key, r(bar.x - 8.0 * u, l.cy() - i / 2.0 - 8.0 * u, i + 16.0 * u, i + 16.0 * u), Act::Tell(20)).mouse_only =
                true;
            a.g.icon(
                if off {
                    "volume-x"
                } else if v < 0.5 {
                    "volume-1"
                } else {
                    "volume-2"
                },
                bar.x,
                l.cy() - i / 2.0,
                i,
                2.0,
                white(if a.ui.hot(key) { 1.0 } else { 0.86 }),
            );
            a.ui.put(&a.g, id("film level"), r(l.x - 6.0 * u, l.y - 13.0 * u, l.w + 12.0 * u, l.h + 26.0 * u), Act::None).mouse_only = true;
            a.g.block(l, l.h / 2.0, white(0.26));
            if v > 0.0 {
                a.g.block(r(l.x, l.y, (l.w * v).max(l.h), l.h), l.h / 2.0, white(1.0));
            }
            a.g.dot(l.x + l.w * v, l.cy(), 6.0 * u, white(1.0));
        }
        self.draw_extras(a, bar);
        let l = self.hints(a);
        a.draw_hints(&l);
        a.g.restore();
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.seen = a.t;
        if a.film.as_ref().is_some_and(|f| f.bad) {
            let p = self.list[self.at].clone();
            if n == 1 {
                a.open_outside(&p);
            }
            return;
        }
        match n {
            // a click pauses, a second one right after it takes that back and fills the screen
            1 => {
                let twice = a.t - self.clicked < 0.35;
                self.clicked = if twice { -9.0 } else { a.t };
                self.toggle(a);
                if twice {
                    a.asks.push("full");
                }
            }
            10 | 12 => {
                let d = Self::step(a) * if n == 10 { -1.0 } else { 1.0 };
                let at = a.film.as_ref().map_or(0.0, |f| f.at());
                a.film_to(at + d);
                a.sound(Sound::Move);
            }
            20 => {
                a.s.film_mute = !a.s.film_mute;
                if a.s.film_level == 0 {
                    a.s.film_level = 50;
                    a.s.film_mute = false;
                }
                a.s.dirty = true;
                a.film_level();
            }
            extra::LIST => {
                self.notes_open = !self.notes_open;
                a.sound(Sound::Tick);
            }
            n if n >= extra::LINE => a.jump_to_moment((n - extra::LINE) as usize),
            n if n >= extra::REPEAT => a.film_extra(n),
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        self.seen = a.t;
        let at = a.film.as_ref().map_or(0.0, |f| f.at());
        if a.film.as_ref().is_some_and(|f| f.bad) {
            return match p.key {
                Key::Enter | Key::Space => {
                    self.press(a, 1);
                    true
                }
                Key::PageUp => {
                    self.go(a, -1);
                    true
                }
                Key::PageDown => {
                    self.go(a, 1);
                    true
                }
                Key::Left | Key::Right | Key::Up | Key::Down => {
                    a.sound(Sound::End);
                    true
                }
                _ => false,
            };
        }
        match p.key {
            Key::Enter | Key::Space if !p.again => self.toggle(a),
            Key::Enter | Key::Space => {}
            Key::Left | Key::Right => {
                let d = Self::step(a) * if p.key == Key::Left { -1.0 } else { 1.0 };
                if !p.again {
                    a.sound(Sound::Move);
                }
                a.film_to(at + d);
            }
            Key::Up | Key::Down => {
                let v = a.s.film_level as i32 + if p.key == Key::Up { 5 } else { -5 };
                if !(0..=100).contains(&v) {
                    if !p.again {
                        a.sound(Sound::End);
                    }
                } else {
                    self.level(a, v as u32);
                }
            }
            Key::Home => {
                a.sound(Sound::Move);
                a.film_to(0.0);
            }
            Key::End => a.sound(Sound::End),
            Key::PageUp => self.go(a, -1),
            Key::PageDown => self.go(a, 1),
            Key::Char('m') if p.plain() => self.press(a, 20),
            Key::Char('f') if p.plain() && !p.again => a.asks.push("full"),
            Key::Char('.') => self.frame(a, true),
            Key::Char(',') => self.frame(a, false),
            Key::Char('+' | '=') => self.speed(a, 1),
            Key::Char('-') => self.speed(a, -1),
            Key::Char('o') if p.plain() && !p.again => self.menu(a),
            Key::Char('r') if p.plain() && !p.again => a.film_extra(extra::REPEAT),
            Key::Char('n') if p.plain() && !p.again => a.film_extra(extra::NOTE),
            Key::Char('t') if p.plain() && !p.again => a.film_extra(extra::TUTORIAL),
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.seen = a.t;
        let v = (a.s.film_level as f32 - dy.signum() * 4.0).within(0.0, 100.0);
        self.level(a, v as u32);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        if a.film.as_ref().is_none_or(|f| f.bad) {
            return false;
        }
        match m {
            Mouse::Down(x, y) => {
                self.seen = a.t;
                let on = a.ui.under(x, y).map(|s| s.id);
                self.pull = if on == Some(id("film bar")) {
                    Some(Pull::Time)
                } else if on == Some(id("film level")) {
                    Some(Pull::Level)
                } else {
                    None
                };
                self.pulled(a, x);
                self.pull.is_some()
            }
            Mouse::Move(x, _) => {
                self.seen = a.t;
                if self.pull.is_none() {
                    return false;
                }
                self.pulled(a, x);
                true
            }
            Mouse::Up(..) => self.pull.take().is_some(),
        }
    }
}
impl FilmPage {
    fn menu(&mut self, a: &mut App) {
        let k = a.px();
        let p = self.list[self.at].clone();
        let mut o = Options::new("", r(a.edge(), a.g.h - 90.0 * k, 1.0, 1.0));
        o.add("rewind", "Start over", |a| a.film_to(0.0));
        let again = a.film.as_ref().is_some_and(|f| f.again);
        o.add("repeat", if again { "Play it only once" } else { "Play it again and again" }, move |a| {
            if let Some(f) = &mut a.film {
                f.again = !again;
                if let Some(p) = &f.p {
                    unsafe {
                        let _ = p.e.SetLoop(!again);
                    }
                }
            }
        });
        for (icon, l, d) in [("fast-forward", "Faster", 1), ("clock", "Slower", -1)] {
            o.add(icon, l, move |a| {
                a.with_view::<FilmPage, _>(|v, a| {
                    v.seen = a.t;
                    v.speed(a, d);
                });
            });
        }
        o.gap();
        if a.film.as_ref().is_some_and(|f| f.there) {
            o.add("file-plus", "Put this moment in a note…", |a| {
                a.pause_film();
                a.film_to_note();
            });
            o.add("palette", "Colours of this moment", |a| {
                a.pause_film();
                a.film_colours();
            });
            o.gap();
        }
        let id_ = format!("media:{p}");
        let pinned = a.s.pinned.contains(&id_);
        o.add(if pinned { "pin-off" } else { "pin" }, if pinned { "Unpin from Today" } else { "Pin to Today" }, move |a| a.pin(&id_));
        let q = p.clone();
        o.add("folder-open", "Show in folder", move |a| a.os.reveal(Path::new(&q)));
        o.add("external-link", "Open in another app", move |a| {
            a.pause_film();
            a.open_outside(&p);
        });
        a.open(o);
    }
}
impl App {
    fn film_colours(&mut self) {
        let Some(b) = self.film_picture() else { return self.toasts.problem("There's no picture to take them from.") };
        let n = self.t.to_bits();
        let name = self.film_name();
        self.colours_of(crate::pics::Src::Shot(crate::pics::Shot(n, std::sync::Arc::new(b))), &name, String::new());
    }
}

/// Makes a short film for the tests: a landscape that glides by, and a white bar that shows how far it is.
pub fn make(path: &str, w: u32, h: u32, secs: u32) -> Result<()> {
    unsafe {
        const RATE: u32 = 30;
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        crate::song::start_media(MFSTARTUP_FULL)?;
        let made = (|| {
            let to = MFCreateSinkWriterFromURL(&HSTRING::from(path), None, None)?;
            let pair = |a: u32, b: u32| (a as u64) << 32 | b as u64;
            let kind = |sort: &GUID| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sort)?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, pair(w, h))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, pair(RATE, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))?;
                Ok(t)
            };
            let out = kind(&MFVideoFormat_H264)?;
            out.SetUINT32(&MF_MT_AVG_BITRATE, 4_000_000)?;
            let v = to.AddStream(&out)?;
            let from = kind(&MFVideoFormat_RGB32)?;
            from.SetUINT32(&MF_MT_DEFAULT_STRIDE, w * 4)?;
            to.SetInputMediaType(v, &from, None)?;
            let sound = |sort: &GUID| -> Result<IMFMediaType> {
                let t = MFCreateMediaType()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                t.SetGUID(&MF_MT_SUBTYPE, sort)?;
                t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, 48000)?;
                t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                Ok(t)
            };
            let out = sound(&MFAudioFormat_AAC)?;
            out.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, 16000)?;
            let s = to.AddStream(&out)?;
            to.SetInputMediaType(s, &sound(&MFAudioFormat_PCM)?, None)?;
            to.BeginWriting()?;
            let put = |stream: u32, bytes: &[u8], at: i64, long: i64| -> Result<()> {
                let b = MFCreateMemoryBuffer(bytes.len() as u32)?;
                let mut p = std::ptr::null_mut();
                b.Lock(&mut p, None, None)?;
                std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
                b.Unlock()?;
                b.SetCurrentLength(bytes.len() as u32)?;
                let x = MFCreateSample()?;
                x.AddBuffer(&b)?;
                x.SetSampleTime(at)?;
                x.SetSampleDuration(long)?;
                to.WriteSample(stream, &x)
            };
            let all = secs * RATE;
            let wide = w + 400;
            let land = crate::paint::paint("landscape", stem(path), Some(crate::paint::PALETTES[(w as usize / 7) % 12]), wide, h);
            let mut px = vec![0u8; (w * h * 4) as usize];
            for i in 0..all {
                let off = (i as usize * 400 / all as usize) * 4;
                for y in 0..h as usize {
                    let row = w as usize * 4;
                    let a = y * wide as usize * 4 + off;
                    px[y * row..][..row].copy_from_slice(&land[a..][..row]);
                }
                let (bar, top) = ((w * (i + 1) / all) as usize * 4, (h - h / 24) as usize);
                for y in top..h as usize {
                    let row = w as usize * 4;
                    px[y * row..][..row].fill(20);
                    px[y * row..][..bar.min(row)].fill(235);
                }
                let at = i as i64 * 10_000_000 / RATE as i64;
                put(v, &px, at, 10_000_000 / RATE as i64)?;
                let mut tone = Vec::with_capacity(6400);
                for n in 0..48000 / RATE {
                    let t = (i * 48000 / RATE + n) as f32 / 48000.0;
                    let x = ((t * 330.0 * std::f32::consts::TAU).sin() * 900.0) as i16;
                    for _ in 0..2 {
                        tone.extend(x.to_le_bytes());
                    }
                }
                put(s, &tone, at, 10_000_000 / RATE as i64)?;
            }
            to.Finalize()
        })();
        let _ = MFShutdown();
        made
    }
}
