//! What the computer itself can do: how loud it and each program is, sleep and shut down, the windows that are open, and what's on the
//! screen.
//! In tests nothing of this reaches the real computer. Then it plays with a pretend one.
use crate::base::Within;
use crate::{pics::Px, win::Os};
use std::path::Path;
use windows::Win32::{
    Foundation::*,
    Globalization::*,
    Graphics::{Dwm::*, Gdi::*},
    Media::Audio::{Endpoints::IAudioEndpointVolume, *},
    Storage::FileSystem::*,
    System::{Com::*, Threading::*},
    UI::{HiDpi::*, WindowsAndMessaging::*},
};
use windows::core::*;

/// Puts a window exactly into an area of the screen, as far as its own smallest size allows. False if it can't be moved,
/// which is so for programs running as administrator.
pub fn place_window(window: isize, area: [i32; 4]) -> bool {
    unsafe {
        let h = HWND(window as *mut _);
        if !IsWindow(Some(h)).as_bool() || IsHungAppWindow(h).as_bool() {
            return false;
        }
        if IsIconic(h).as_bool() || IsZoomed(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        // A window has an invisible edge to pull it by, which shouldn't count.
        let (mut whole, mut seen) = (RECT::default(), RECT::default());
        if GetWindowRect(h, &mut whole).is_err() {
            return false;
        }
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut seen as *mut _ as _, 16).is_err() || seen.right <= seen.left {
            seen = whole;
        }
        // (A window that isn't shown reports no sensible edge.)
        let edge = |a: i32| a.clamp(0, 24);
        let (l, t, r, b) =
            (edge(seen.left - whole.left), edge(seen.top - whole.top), edge(whole.right - seen.right), edge(whole.bottom - seen.bottom));
        let [x, y, w, hh] = area;
        let go = || SetWindowPos(h, Some(HWND_TOP), x - l, y - t, w + l + r, hh + t + b, SWP_NOACTIVATE).is_ok();
        // Twice, because moving to a screen with another scale resizes it once by itself.
        go() && go()
    }
}
/// The two halves of an area.
pub fn halves(area: [i32; 4]) -> [[i32; 4]; 2] {
    let [x, y, w, h] = area;
    [[x, y, w / 2, h], [x + w / 2, y, w - w / 2, h]]
}

/// What a window shows, also when others are in front of it. At most so many pixels wide.
pub fn picture_of(window: isize, most: i32) -> Option<Px> {
    unsafe {
        let h = HWND(window as *mut _);
        let mut b = RECT::default();
        // Without the invisible edge around it.
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut b as *mut _ as _, 16).is_err() {
            GetWindowRect(h, &mut b).ok()?;
        }
        let mut whole = RECT::default();
        GetWindowRect(h, &mut whole).ok()?;
        let (w, hh) = (whole.right - whole.left, whole.bottom - whole.top);
        if w < 40 || hh < 40 || w > 12000 || hh > 12000 {
            return None;
        }
        let (cw, ch) = (b.right - b.left, b.bottom - b.top);
        let to = (most.min(cw), (most.min(cw) as i64 * ch as i64 / cw.max(1) as i64).max(1) as i32);
        let screen = GetDC(None);
        let (dc, small) = (CreateCompatibleDC(Some(screen)), CreateCompatibleDC(Some(screen)));
        let big = CreateCompatibleBitmap(screen, w, hh);
        let old = SelectObject(dc, big.into());
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: to.0, biHeight: -to.1, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        let out = CreateDIBSection(Some(small), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok().and_then(|d| {
            let was = SelectObject(small, d.into());
            // 2: also what the graphics chip draws.
            let ok = windows::Win32::Storage::Xps::PrintWindow(h, dc, windows::Win32::Storage::Xps::PRINT_WINDOW_FLAGS(2)).as_bool();
            SetStretchBltMode(small, HALFTONE);
            let _ = StretchBlt(small, 0, 0, to.0, to.1, Some(dc), b.left - whole.left, b.top - whole.top, cw, ch, SRCCOPY);
            let _ = GdiFlush();
            let mut px = std::slice::from_raw_parts(bits as *const u8, (to.0 * to.1 * 4) as usize).to_vec();
            // A window that shows nothing isn't a picture.
            let some = px.chunks_exact(4).step_by(97).any(|p| p[0] > 6 || p[1] > 6 || p[2] > 6);
            for p in px.chunks_exact_mut(4) {
                p[3] = 255;
            }
            SelectObject(small, was);
            let _ = DeleteObject(d.into());
            (ok && some).then_some(Px { px, w: to.0 as u32, h: to.1 as u32 })
        });
        SelectObject(dc, old);
        let _ = DeleteObject(big.into());
        let _ = DeleteDC(dc);
        let _ = DeleteDC(small);
        ReleaseDC(None, screen);
        out
    }
}

/// A program that makes sound, or could.
#[derive(Clone, Debug, PartialEq)]
pub struct Loud {
    pub pid: u32,
    pub name: String,
    pub path: String,
    pub level: f32,
    pub mute: bool,
    /// How loud it is right now, from 0 to 1.
    pub now: f32,
}
/// An open window of another program.
#[derive(Clone, Debug, PartialEq)]
pub struct Open {
    pub window: isize,
    pub title: String,
    pub name: String,
    pub path: String,
    /// It's only on the taskbar.
    pub small: bool,
}
/// A screen, in its own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub all: [i32; 4],
    /// Without the taskbar.
    pub free: [i32; 4],
    pub dpi: f32,
}
/// The computer that tests play with.
pub struct Pretend {
    pub level: f32,
    pub mute: bool,
    pub programs: Vec<Loud>,
    pub windows: Vec<Open>,
    pub screen: Screen,
    /// What's on its screen.
    pub desk: Option<Px>,
    pub pointer: (i32, i32),
    pub front: String,
    pub comma: bool,
}
impl Default for Pretend {
    fn default() -> Pretend {
        let loud =
            |pid, name: &str, level, now| Loud { pid, name: name.into(), path: format!("C:/Programs/{name}.exe"), level, mute: false, now };
        let open = |window, title: &str, name: &str| Open {
            window,
            title: title.into(),
            name: name.into(),
            path: format!("C:/Programs/{name}.exe"),
            small: false,
        };
        Pretend {
            level: 0.5,
            mute: false,
            programs: vec![loud(11, "Firefox", 1.0, 0.4), loud(12, "Spotify", 0.8, 0.0), loud(13, "Lantern Run", 0.6, 0.0)],
            windows: vec![
                open(21, "Room.blend - Blender 4.5", "Blender"),
                open(22, "Poster.psd @ 66.7% (RGB/8)", "Photoshop"),
                open(23, "Mood pictures - Firefox", "Firefox"),
            ],
            screen: Screen { all: [0, 0, 1920, 1080], free: [0, 0, 1920, 1032], dpi: 1.0 },
            desk: None,
            pointer: (960, 540),
            front: String::new(),
            comma: false,
        }
    }
}

/* ---------- Asking Windows ---------- */

/// What a program calls itself: "Blender", not "blender.exe".
pub fn named(path: &str) -> String {
    // (The volume page asks many times a second.)
    static KNOWN: std::sync::Mutex<std::collections::BTreeMap<String, String>> = std::sync::Mutex::new(std::collections::BTreeMap::new());
    if let Some(n) = KNOWN.lock().unwrap().get(path) {
        return n.clone();
    }
    let n = read_name(path);
    KNOWN.lock().unwrap().insert(path.into(), n.clone());
    n
}
fn read_name(path: &str) -> String {
    let plain = || {
        let s = Path::new(path).file_stem().map_or(String::new(), |s| s.to_string_lossy().into_owned());
        crate::base::capital(&s)
    };
    unsafe {
        let p = HSTRING::from(path);
        let n = GetFileVersionInfoSizeW(&p, None);
        if n == 0 {
            return plain();
        }
        let mut b = vec![0u8; n as usize];
        if GetFileVersionInfoW(&p, None, n, b.as_mut_ptr() as _).is_err() {
            return plain();
        }
        let ask = |key: &str| -> Option<(*const u16, u32)> {
            let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
            VerQueryValueW(b.as_ptr() as _, &HSTRING::from(key), &mut at, &mut len)
                .as_bool()
                .then_some((at as *const u16, len))
                .filter(|x| x.1 > 0 && !x.0.is_null())
        };
        let Some((t, _)) = ask("\\VarFileInfo\\Translation") else { return plain() };
        let (lang, page) = (*t, *t.add(1));
        let Some((s, len)) = ask(&format!("\\StringFileInfo\\{lang:04x}{page:04x}\\FileDescription")) else { return plain() };
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(s, len as usize));
        let s = s.trim_end_matches('\0').trim().to_string();
        if s.is_empty() || s.chars().count() > 40 { plain() } else { s }
    }
}
/// The file of a program that runs.
pub fn path_of(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut b = [0u16; 1024];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(b.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| String::from_utf16_lossy(&b[..n as usize]))
    }
}
unsafe fn speakers() -> Option<IMMDevice> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let l: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        l.GetDefaultAudioEndpoint(eRender, eMultimedia).ok()
    }
}
unsafe fn endpoint() -> Option<IAudioEndpointVolume> {
    unsafe { speakers()?.Activate(CLSCTX_ALL, None).ok() }
}
unsafe fn sessions(mut each: impl FnMut(u32, &IAudioSessionControl2)) -> Option<()> {
    unsafe {
        let m: IAudioSessionManager2 = speakers()?.Activate(CLSCTX_ALL, None).ok()?;
        let l = m.GetSessionEnumerator().ok()?;
        for i in 0..l.GetCount().ok()? {
            if let Ok(s) = l.GetSession(i).and_then(|s| s.cast::<IAudioSessionControl2>())
                && s.IsSystemSoundsSession() != S_OK
                && s.GetState().is_ok_and(|s| s != AudioSessionStateExpired)
                && let Ok(pid) = s.GetProcessId()
            {
                each(pid, &s);
            }
        }
        Some(())
    }
}
unsafe extern "system" fn one_window(h: HWND, to: LPARAM) -> BOOL {
    unsafe {
        let out = &mut *(to.0 as *mut Vec<Open>);
        let go = BOOL(1);
        if !IsWindowVisible(h).as_bool()
            || GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid())
            || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0
        {
            return go;
        }
        let mut hidden = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hidden as *mut _ as _, 4);
        let mut b = [0u16; 300];
        let n = GetWindowTextW(h, &mut b);
        if hidden != 0 || n == 0 {
            return go;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return go;
        }
        let path = path_of(pid).unwrap_or_default();
        out.push(Open {
            window: h.0 as isize,
            title: String::from_utf16_lossy(&b[..n as usize]),
            name: String::new(),
            path,
            small: IsIconic(h).as_bool(),
        });
        go
    }
}
fn screen_of(m: HMONITOR) -> Screen {
    unsafe {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(m, &mut i);
        let (mut x, mut y) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
        let of = |r: RECT| [r.left, r.top, r.right - r.left, r.bottom - r.top];
        Screen { all: of(i.rcMonitor), free: of(i.rcWork), dpi: x as f32 / 96.0 }
    }
}

impl Os {
    /* ---------- Loudness ---------- */

    /// How loud the computer is, from 0 to 1, and whether it's muted.
    pub fn level(&self) -> Option<(f32, bool)> {
        if !self.real {
            return Some((self.pc.level, self.pc.mute));
        }
        unsafe {
            let e = endpoint()?;
            Some((e.GetMasterVolumeLevelScalar().ok()?, e.GetMute().ok()?.as_bool()))
        }
    }
    pub fn set_level(&mut self, to: f32) {
        let to = to.within(0.0, 1.0);
        self.log.push(format!("level {:.0}", to * 100.0));
        if !self.real {
            (self.pc.level, self.pc.mute) = (to, self.pc.mute && to == 0.0);
            return;
        }
        unsafe {
            if let Some(e) = endpoint() {
                let _ = e.SetMasterVolumeLevelScalar(to, std::ptr::null());
                if to > 0.0 {
                    let _ = e.SetMute(false, std::ptr::null());
                }
            }
        }
    }
    pub fn set_mute(&mut self, on: bool) {
        self.log.push(format!("mute {on}"));
        if !self.real {
            self.pc.mute = on;
            return;
        }
        unsafe {
            if let Some(e) = endpoint() {
                let _ = e.SetMute(on, std::ptr::null());
            }
        }
    }
    /// Every program that has something to play, and how loud it is. One line for each program, however many parts it has.
    pub fn programs_heard(&self) -> Vec<Loud> {
        if !self.real {
            return self.pc.programs.clone();
        }
        let mut l: Vec<Loud> = vec![];
        unsafe {
            sessions(|pid, s| {
                let Some(path) = path_of(pid) else { return };
                let Ok(v) = s.cast::<ISimpleAudioVolume>() else { return };
                let (level, mute) = (v.GetMasterVolume().unwrap_or(1.0), v.GetMute().is_ok_and(|m| m.as_bool()));
                let now = s
                    .cast::<windows::Win32::Media::Audio::Endpoints::IAudioMeterInformation>()
                    .and_then(|m| m.GetPeakValue())
                    .unwrap_or(0.0);
                match l.iter_mut().find(|x| x.path == path) {
                    Some(x) => x.now = x.now.max(now),
                    None => l.push(Loud { pid, name: named(&path), path, level, mute, now }),
                }
            });
        }
        l.sort_by(|a, b| b.now.total_cmp(&a.now).then(a.name.cmp(&b.name)));
        l
    }
    pub fn set_program(&mut self, path: &str, level: Option<f32>, mute: Option<bool>) {
        if !self.real {
            for p in self.pc.programs.iter_mut().filter(|p| p.path == path) {
                p.level = level.unwrap_or(p.level).within(0.0, 1.0);
                p.mute = mute.unwrap_or(p.mute);
            }
            self.log.push(format!("program {path} {level:?} {mute:?}"));
            return;
        }
        unsafe {
            sessions(|pid, s| {
                if path_of(pid).as_deref() != Some(path) {
                    return;
                }
                if let Ok(v) = s.cast::<ISimpleAudioVolume>() {
                    if let Some(x) = level {
                        let _ = v.SetMasterVolume(x.within(0.0, 1.0), std::ptr::null());
                    }
                    if let Some(x) = mute {
                        let _ = v.SetMute(x, std::ptr::null());
                    }
                }
            });
        }
    }

    /* ---------- Power ---------- */

    /// "lock", "sleep", "restart" or "off".
    pub fn power(&mut self, what: &str) {
        self.log.push(format!("power {what}"));
        if !self.real {
            return;
        }
        use std::os::windows::process::CommandExt;
        let run = |program: &str, args: &[&str]| {
            const NO_BLACK_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new(program).args(args).creation_flags(NO_BLACK_WINDOW).spawn();
        };
        match what {
            "lock" => run("rundll32.exe", &["user32.dll,LockWorkStation"]),
            "sleep" => {
                std::thread::spawn(|| unsafe {
                    let _ = windows::Win32::System::Power::SetSuspendState(false, false, false);
                });
            }
            "restart" => run("shutdown.exe", &["/r", "/t", "0"]),
            "off" => run("shutdown.exe", &["/s", "/t", "0"]),
            _ => {}
        }
    }

    /* ---------- Windows of other programs ---------- */

    /// The windows that are open now, the one you used last first.
    pub fn windows_open(&self) -> Vec<Open> {
        if !self.real {
            return self.pc.windows.clone();
        }
        let mut l: Vec<Open> = vec![];
        unsafe {
            let _ = EnumWindows(Some(one_window), LPARAM(&mut l as *mut _ as isize));
        }
        l.retain(|w| !["Program Manager", "Windows Input Experience"].contains(&w.title.as_str()));
        let mut names: std::collections::HashMap<String, String> = Default::default();
        for w in &mut l {
            w.name = names.entry(w.path.clone()).or_insert_with(|| named(&w.path)).clone();
        }
        l
    }
    /// Two programs next to each other, on the screen the pointer is on.
    pub fn side_by_side(&mut self, left: isize, right: isize) -> bool {
        self.log.push(format!("side by side {left} {right}"));
        if !self.real {
            return true;
        }
        let [a, b] = halves(self.screen().free);
        let ok = place_window(right, b) & place_window(left, a);
        unsafe {
            let _ = SetForegroundWindow(HWND(right as _));
            let _ = SetForegroundWindow(HWND(left as _));
        }
        ok
    }
    pub fn switch_to(&mut self, window: isize) {
        self.log.push(format!("switch to {window}"));
        if !self.real {
            return;
        }
        unsafe {
            let h = HWND(window as _);
            if IsIconic(h).as_bool() {
                let _ = ShowWindowAsync(h, SW_RESTORE);
            }
            let _ = SetForegroundWindow(h);
        }
    }
    /// Keeps a window above the others, or lets it go again.
    pub fn keep_on_top(&mut self, window: isize, on: bool) -> bool {
        self.log.push(format!("on top {window} {on}"));
        if !self.real {
            return true;
        }
        unsafe {
            let to = if on { HWND_TOPMOST } else { HWND_NOTOPMOST };
            SetWindowPos(HWND(window as _), Some(to), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS).is_ok()
        }
    }
    pub fn is_on_top(&self, window: isize) -> bool {
        self.real && unsafe { GetWindowLongPtrW(HWND(window as _), GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
    }
    pub fn close_window(&mut self, window: isize) {
        self.log.push(format!("close {window}"));
        if self.real {
            unsafe {
                let _ = PostMessageW(Some(HWND(window as _)), WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// The file of the program you're working in now.
    pub fn front_program(&self) -> Option<String> {
        if !self.real {
            return Some(self.pc.front.clone()).filter(|f| !f.is_empty());
        }
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
            path_of(pid)
        }
    }

    /* ---------- The screen ---------- */

    /// The screen the pointer is on.
    pub fn screen(&self) -> Screen {
        if !self.real {
            return self.pc.screen;
        }
        unsafe {
            let mut p = POINT::default();
            let _ = GetCursorPos(&mut p);
            screen_of(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST))
        }
    }
    /// All the screens.
    pub fn screens(&self) -> Vec<Screen> {
        if !self.real {
            return vec![self.pc.screen];
        }
        unsafe extern "system" fn add(
            m: HMONITOR,
            _: windows::Win32::Graphics::Gdi::HDC,
            _: *mut windows::Win32::Foundation::RECT,
            out: LPARAM,
        ) -> windows::core::BOOL {
            unsafe {
                (*(out.0 as *mut Vec<Screen>)).push(screen_of(m));
            }
            true.into()
        }
        let mut list: Vec<Screen> = vec![];
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::EnumDisplayMonitors(None, None, Some(add), LPARAM(&mut list as *mut _ as isize));
        }
        list
    }
    /// The screen a place is on, or the nearest one.
    pub fn screen_at(&self, x: i32, y: i32) -> Screen {
        if !self.real {
            return self.pc.screen;
        }
        unsafe { screen_of(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST)) }
    }
    pub fn pointer(&self) -> (i32, i32) {
        if !self.real {
            return self.pc.pointer;
        }
        let mut p = POINT::default();
        unsafe {
            let _ = GetCursorPos(&mut p);
        }
        (p.x, p.y)
    }
    /// What's on a part of the screen now, in this many pixels. It's never kept: it's only for the frosted glass of the small windows, and
    /// for the colour picker.
    pub fn see(&self, at: [i32; 4], w: i32, h: i32) -> Option<Px> {
        let (w, h) = (w.max(1), h.max(1));
        if !self.real {
            let d = self.pc.desk.as_ref()?;
            let s = self.pc.screen.all;
            let mut px = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let sx = (at[0] as f32 + (x as f32 + 0.5) * at[2] as f32 / w as f32 - s[0] as f32) / s[2] as f32;
                    let sy = (at[1] as f32 + (y as f32 + 0.5) * at[3] as f32 / h as f32 - s[1] as f32) / s[3] as f32;
                    let (dx, dy) =
                        ((sx * d.w as f32).within(0.0, d.w as f32 - 1.0) as u32, (sy * d.h as f32).within(0.0, d.h as f32 - 1.0) as u32);
                    let i = ((dy * d.w + dx) * 4) as usize;
                    px.extend_from_slice(&[d.px[i], d.px[i + 1], d.px[i + 2], 255]);
                }
            }
            return Some(Px { px, w: w as u32, h: h as u32 });
        }
        unsafe {
            let from = GetDC(None);
            let dc = CreateCompatibleDC(Some(from));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let out = (|| {
                let b = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
                let old = SelectObject(dc, b.into());
                SetStretchBltMode(dc, if at[2] > w { HALFTONE } else { COLORONCOLOR });
                let ok = StretchBlt(dc, 0, 0, w, h, Some(from), at[0], at[1], at[2], at[3], SRCCOPY).as_bool();
                let _ = GdiFlush();
                let mut px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec();
                for p in px.chunks_exact_mut(4) {
                    p[3] = 255;
                }
                SelectObject(dc, old);
                let _ = DeleteObject(b.into());
                ok.then_some(Px { px, w: w as u32, h: h as u32 })
            })();
            let _ = DeleteDC(dc);
            ReleaseDC(None, from);
            out
        }
    }
    /// Seconds since the last key, click or move anywhere on this computer.
    pub fn untouched(&self) -> f32 {
        if !self.real {
            return 0.0;
        }
        let mut l = windows::Win32::UI::Input::KeyboardAndMouse::LASTINPUTINFO { cbSize: 8, dwTime: 0 };
        unsafe {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::GetLastInputInfo(&mut l);
            windows::Win32::System::SystemInformation::GetTickCount().wrapping_sub(l.dwTime) as f32 / 1000.0
        }
    }
    /// Whether numbers are written with a comma here: 3,5.
    pub fn comma(&self) -> bool {
        if !self.real {
            return self.pc.comma;
        }
        static HERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        *HERE.get_or_init(|| unsafe {
            let mut b = [0u16; 8];
            GetLocaleInfoEx(PCWSTR::null(), LOCALE_SDECIMAL, Some(&mut b)) > 0 && b[0] == b',' as u16
        })
    }
}

#[cfg(test)]
mod split_tests {
    use super::*;
    #[test]
    fn a_hidden_window_is_put_in_half_an_area() {
        assert_eq!(halves([0, 0, 2561, 1392]), [[0, 0, 1280, 1392], [1280, 0, 1281, 1392]]);
        unsafe {
            let h =
                CreateWindowExW(Default::default(), w!("STATIC"), w!("test"), WS_OVERLAPPEDWINDOW, 0, 0, 300, 200, None, None, None, None)
                    .unwrap();
            assert!(place_window(h.0 as isize, [100, 50, 800, 600]));
            let mut r = RECT::default();
            GetWindowRect(h, &mut r).unwrap();
            // Within the invisible edge it may or may not have, and still never shown.
            assert!((r.left - 100).abs() <= 24 && (r.top - 50).abs() <= 24, "{r:?}");
            assert!((r.right - r.left - 800).abs() <= 48 && (r.bottom - r.top - 600).abs() <= 48, "{r:?}");
            assert!(!IsWindowVisible(h).as_bool());
            let _ = DestroyWindow(h);
        }
    }
}

/// Stops a program this app itself started, such as a render.
pub fn end_process(pid: u32) {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess},
    };
    unsafe {
        if let Ok(p) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(p, 1);
            let _ = CloseHandle(p);
        }
    }
}
