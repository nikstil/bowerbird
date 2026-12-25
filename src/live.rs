//! A live view of another program's window, a desk for your second screen, and starting with Windows.
use crate::base::{DAY, clock, countdown, long_date};
use crate::{app::*, boxes::Options, float::Float, float::Holds, gfx::*, panes::Which, sounds::Sound, ui::*};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DWM_THUMBNAIL_PROPERTIES, DWM_TNP_OPACITY, DWM_TNP_RECTDESTINATION, DWM_TNP_VISIBLE, DWMWA_CLOAKED, DwmGetWindowAttribute,
    DwmRegisterThumbnail, DwmUnregisterThumbnail, DwmUpdateThumbnailProperties,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindow, IsWindowVisible,
    WS_EX_TOOLWINDOW,
};
use windows::core::{BOOL, HSTRING, w};

/* ---------- Other programs' windows ---------- */

unsafe extern "system" fn gather(h: HWND, out: LPARAM) -> BOOL {
    unsafe {
        let list = &mut *(out.0 as *mut Vec<(isize, String)>);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloaked as *mut u32).cast(), 4);
        let tool = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
        if IsWindowVisible(h).as_bool() && pid != std::process::id() && cloaked == 0 && !tool {
            let mut name = [0u16; 200];
            let n = GetWindowTextW(h, &mut name).max(0) as usize;
            let name = String::from_utf16_lossy(&name[..n]);
            if !name.is_empty() && name != "Program Manager" {
                list.push((h.0 as isize, name));
            }
        }
        true.into()
    }
}
fn other_windows(real: bool) -> Vec<(isize, String)> {
    if !real {
        // (A test doesn't look at what's open on the computer.)
        return vec![(0, "A pretend render".into()), (0, "A pretend browser".into())];
    }
    let mut list: Vec<(isize, String)> = vec![];
    unsafe {
        let _ = EnumWindows(Some(gather), LPARAM(&mut list as *mut _ as isize));
    }
    list
}

/// A thumbnail Windows keeps up to date for us, in one of our floating windows.
pub struct Mirror {
    which: Which,
    into: isize,
    of: isize,
    thumb: isize,
    at: RECT,
}

pub struct MirrorPage {
    source: isize,
    pub title: String,
    /// The source's width over its height.
    pub shape: f32,
    gone: bool,
}

impl View for MirrorPage {
    fn name(&self) -> &'static str {
        "mirror"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!("showing {}", self.title)
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        a.g.block(r(0.0, 0.0, w, h), 0.0, [0.02, 0.02, 0.03, 1.0]);
        // (Windows draws the other program over this.)
        let text = if self.gone { "That window was closed." } else { "Waiting for the other window…" };
        let t = a.g.words(text, font(13.0 * u.max(1.0)).lines(2), w - 24.0 * u);
        a.g.say(&t, (w - t.w) / 2.0, (h - t.h) / 2.0, white(0.7));
        let at = a.t + 1.0;
        a.ui.wake_at(at);
    }
}

/* ---------- The desk ---------- */

#[derive(Default)]
pub struct DeskPage;

impl View for DeskPage {
    fn name(&self) -> &'static str {
        "desk"
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h) = (a.g.w, a.g.h);
        a.g.block(r(0.0, 0.0, w, h), 0.0, [0.035, 0.042, 0.062, 1.0]);
        let big = (w * 0.16).min(h * 0.22).max(28.0);
        let edge = (w * 0.06).max(14.0);
        let wide = w - edge * 2.0;
        let mut y = h * 0.08;
        a.g.text(&clock(a.now), edge, y, font(big).weight(600).lines(1), wide, white(0.98));
        y += big * 1.25;
        let line = (big * 0.2).max(13.0);
        a.g.text(&long_date(a.now), edge, y, font(line * 1.15).lines(1), wide, white(0.6));
        y += line * 3.0;
        let head = |a: &mut App, y: &mut f32, text: &str| {
            a.g.text(text, edge, *y, font(line * 0.85).weight(600).lines(1), wide, accent(1.0));
            *y += line * 1.7;
        };
        let row = |a: &mut App, y: &mut f32, left: &str, right: &str| {
            let part = if right.is_empty() { wide } else { wide * 0.68 };
            a.g.text(left, edge, *y, font(line).lines(1), part, white(0.92));
            if !right.is_empty() {
                a.g.text(right, edge + wide * 0.72, *y, font(line * 0.9).lines(1), wide * 0.28, white(0.55));
            }
            *y += line * 1.75;
        };
        let today = a.now.div_euclid(DAY);
        let exams: Vec<(String, String)> = a
            .facts
            .exams
            .iter()
            .filter(|e| e.due.at.div_euclid(DAY) >= today)
            .take(3)
            .map(|e| (e.title.clone(), countdown(e.due, a.now).0))
            .collect();
        if !exams.is_empty() {
            head(a, &mut y, "COMING UP");
            for (t, when) in &exams {
                row(a, &mut y, t, when);
            }
            y += line;
        }
        let todos: Vec<(String, String)> = a
            .facts
            .todos
            .iter()
            .filter(|t| !t.done)
            .take(6)
            .map(|t| (t.label.clone(), t.due.map_or(String::new(), |d| countdown(d, a.now).0)))
            .collect();
        head(a, &mut y, "TO DO");
        if todos.is_empty() {
            row(a, &mut y, "Nothing left to do.", "");
        }
        for (t, when) in &todos {
            if y > h - line * 4.0 {
                break;
            }
            row(a, &mut y, t, when);
        }
        if let Some(now) = a.playing.now.as_ref().filter(|n| n.on) {
            let text = format!("♪  {}", now.title);
            a.g.text(&text, edge, h - line * 2.4, font(line).lines(1), wide, white(0.6));
        }
        let at = a.t + (60 - a.now.rem_euclid(60)) as f64;
        a.ui.wake_at(at);
    }
}

/* ---------- The app's side ---------- */

impl App {
    /// Asks which window to show, and floats a live view of it.
    pub fn pick_mirror(&mut self) {
        let list = other_windows(self.os.real);
        if list.is_empty() {
            self.sound(Sound::End);
            return self.toasts.with("picture-in-picture-2", "No other program has a window open.", Act::None);
        }
        let mut o = Options::new("Show which window?", self.options_place(true));
        for (h, title) in list.into_iter().take(14) {
            let short: String = title.chars().take(44).collect();
            o.add("picture-in-picture-2", &short, move |a| a.mirror(h, title.clone()));
        }
        self.open(o);
    }
    fn mirror(&mut self, source: isize, title: String) {
        let mut shape = 16.0 / 9.0;
        if self.os.real {
            let mut at = RECT::default();
            if unsafe { GetWindowRect(HWND(source as _), &mut at) }.is_ok() && at.bottom > at.top {
                shape = ((at.right - at.left) as f32 / (at.bottom - at.top) as f32).clamp(0.4, 3.0);
            }
        }
        self.s.add("mirrored");
        self.open(MirrorPage { source, title, shape, gone: false });
        self.float_view();
    }
    /// The desk: the time, what's coming and what's left, filling your second screen (or a part of this one).
    pub fn open_desk(&mut self) {
        if let Some(which) =
            self.panes.iter().find(|p| p.going.is_none() && p.float.as_ref().is_some_and(|f| f.key == "view:desk")).map(|p| p.which)
        {
            return self.front_float(which);
        }
        let Some(which) = self.room_to_float() else { return };
        let here = self.os.screen();
        let other = self.os.screens().into_iter().find(|s| s.all != here.all);
        let (at, dpi) = other.map_or_else(
            || {
                let [x, y, w, h] = here.free;
                ([x + w * 2 / 3, y, w / 3, h], here.dpi)
            },
            |s| (s.free, s.dpi),
        );
        let f =
            Float { what: Holds::View, title: "Desk".into(), pinned: true, state: (false, false), key: "view:desk".into(), shape: None };
        if self.open_pane(which, at, dpi, false, Box::new(DeskPage)) {
            if let Some(i) = self.pane_at(which) {
                self.panes[i].float = Some(f);
            }
            self.s.add("desk");
            self.sound(Sound::Popup);
        }
    }
    /// Keeps the live views in step with the floating windows that hold them.
    pub fn tend_mirrors(&mut self) {
        if !self.os.real || (self.mirrors.is_empty() && !self.panes.iter().any(|p| p.float.is_some())) {
            return;
        }
        let mut wanted: Vec<(Which, isize, isize, RECT, f32)> = vec![];
        for p in &mut self.panes {
            if p.going.is_some() || p.hidden || p.window == 0 {
                continue;
            }
            let c = crate::float::content(p.at[2] as f32, p.at[3] as f32, p.scale());
            for l in &mut p.views {
                if l.closing {
                    continue;
                }
                let Some(m) = l.view.as_mut().and_then(|v| v.any()).and_then(|v| v.downcast_mut::<MirrorPage>()) else { continue };
                if !unsafe { IsWindow(Some(HWND(m.source as _))) }.as_bool() {
                    m.gone = true;
                    continue;
                }
                // As large as fits, keeping its shape.
                let (w, h) = if c.w / c.h > m.shape { (c.h * m.shape, c.h) } else { (c.w, c.w / m.shape) };
                let (x, y) = (c.x + (c.w - w) / 2.0, c.y + (c.h - h) / 2.0);
                let at = RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 };
                wanted.push((p.which, p.window, m.source, at, m.shape));
            }
        }
        self.mirrors.retain(|m| {
            let keep = wanted.iter().any(|x| x.0 == m.which && x.1 == m.into && x.2 == m.of);
            if !keep {
                let _ = unsafe { DwmUnregisterThumbnail(m.thumb) };
            }
            keep
        });
        for (which, into, of, at, _) in wanted {
            let i = match self.mirrors.iter().position(|m| m.which == which && m.into == into && m.of == of) {
                Some(i) => i,
                None => match unsafe { DwmRegisterThumbnail(HWND(into as _), HWND(of as _)) } {
                    Ok(thumb) => {
                        self.mirrors.push(Mirror { which, into, of, thumb, at: RECT::default() });
                        self.mirrors.len() - 1
                    }
                    Err(e) => {
                        self.log.push(format!("a live view: {e}"));
                        continue;
                    }
                },
            };
            let m = &mut self.mirrors[i];
            if m.at != at {
                m.at = at;
                let p = DWM_THUMBNAIL_PROPERTIES {
                    dwFlags: DWM_TNP_RECTDESTINATION | DWM_TNP_VISIBLE | DWM_TNP_OPACITY,
                    rcDestination: at,
                    opacity: 255,
                    fVisible: true.into(),
                    ..Default::default()
                };
                let _ = unsafe { DwmUpdateThumbnailProperties(m.thumb, &p) };
            }
        }
    }
    /// Puts Bowerbird on the list of things Windows starts when you sign in, or takes it off.
    pub fn set_autostart(&mut self, on: bool) {
        self.s.autostart = on;
        if on {
            self.s.add("autostart");
        }
        self.s.dirty = true;
        self.os.log.push(format!("start with Windows: {on}"));
        // (A test never changes the computer.)
        if !self.os.real {
            return;
        }
        const RUN: windows::core::PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let done = if on {
            std::env::current_exe().map_err(|e| e.to_string()).and_then(|me| {
                let value: Vec<u16> = HSTRING::from(format!("\"{}\"", me.display())).iter().copied().chain([0]).collect();
                unsafe {
                    RegSetKeyValueW(HKEY_CURRENT_USER, RUN, w!("Bowerbird"), REG_SZ.0, Some(value.as_ptr().cast()), value.len() as u32 * 2)
                }
                .ok()
                .map_err(|e| e.to_string())
            })
        } else {
            let gone = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("Bowerbird")) };
            // (It not being there is as good as taking it away.)
            if gone.0 == 2 { Ok(()) } else { gone.ok().map_err(|e| e.to_string()) }
        };
        if let Err(e) = done {
            self.s.autostart = !on;
            self.toasts.problem(format!("Windows didn't take the change: {e}"));
        }
    }
}
