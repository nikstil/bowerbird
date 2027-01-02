//! The window. Windows can tell it something at any moment, even in the middle of something else, so it only writes that down. The app then
//! works through it, one thing at a time.
use crate::app::Event;
use crate::{
    app::*,
    audio::Audio,
    base::*,
    carry::{self, Carry, Slide},
    gfx::*,
    pad::{self, Pad},
    panes::Which,
    small,
    store::Store,
    things,
    ui::*,
    vault::Vault,
    web::Says,
    win::{self, Os},
};
use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        Storage::FileSystem::*,
        System::{Com::*, DataExchange::*, LibraryLoader::GetModuleHandleW, Memory::*, Ole::*, SystemServices::*, Threading::*},
        UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::*,
};

pub enum Got {
    App(Event),
    /// A web page has something to say.
    Web(Says),
    Moved,
    Typed(String),
    Size(u32, u32),
    Dpi,
    Front(bool),
    Shown(bool),
    Close,
    Again(Vec<String>),
    /// A key from anywhere: 1 brings the app, 2 the quick bar.
    Hot(usize),
    Wake,
    /// Something happened in a small window, or it got or lost the keys.
    Pane(Which, Event),
    PaneFront(Which, bool),
    /// Alt+F4 in one of them.
    PaneShut(Which),
    /// There's another screen, or one less.
    Screens,
    /// The sign beside the clock was pressed; with the right button?
    Sign(bool),
    Files,
    Found,
    /// Something was copied, here or elsewhere.
    Copied,
    /// Something is being dragged over the window.
    Over(bool),
    /// A controller.
    Pad,
}

const WAKE: u32 = WM_APP + 1;
const FILES: u32 = WM_APP + 2;
const FOUND: u32 = WM_APP + 3;
const PAD: u32 = WM_APP + 4;
#[cfg(feature = "measure")]
pub const SWEEP: u32 = WM_APP + 9;
/// What the window remembers between two messages.
struct Seen {
    line: RefCell<VecDeque<Got>>,
    /// The strip at the top you can drag the window by, and the buttons in it.
    bar: RefCell<(f32, Vec<R>)>,
    max: Cell<Option<R>>,
    pointer: Cell<Option<PCWSTR>>,
    /// The page has the mouse: it's brought back to the middle after every move, and only how far it went counts.
    grab: Cell<bool>,
    full: Cell<bool>,
    half: Cell<u16>,
    inside: Cell<bool>,
    outside: Cell<bool>,
    /// Its edge is being dragged, and Windows runs its own loop meanwhile.
    sizing: Cell<bool>,
    busy: Cell<bool>,
    run: Cell<*mut Run>,
}
thread_local! {
    static SEEN: Seen = const {
        Seen {
            line: RefCell::new(VecDeque::new()),
            bar: RefCell::new((0.0, vec![])),
            max: Cell::new(None),
            pointer: Cell::new(Some(IDC_ARROW)),
            grab: Cell::new(false),
            full: Cell::new(false),
            half: Cell::new(0),
            inside: Cell::new(false),
            outside: Cell::new(false),
            sizing: Cell::new(false),
            busy: Cell::new(false),
            run: Cell::new(std::ptr::null_mut()),
        }
    };
}
pub fn tell(g: Got) {
    SEEN.with(|s| {
        let mut l = s.line.borrow_mut();
        match (&g, l.back()) {
            (Got::App(Event::Move(..)), Some(Got::App(Event::Move(..))))
            | (Got::Pane(_, Event::Move(..)), Some(Got::Pane(_, Event::Move(..))))
            | (Got::Size(..), Some(Got::Size(..)))
            | (Got::Wake, Some(Got::Wake))
            | (Got::Files, Some(Got::Files))
            | (Got::Moved, Some(Got::Moved))
            | (Got::Pad, Some(Got::Pad)) => {
                l.pop_back();
            }
            _ => {}
        }
        l.push_back(g);
    })
}
fn event(e: Event) {
    tell(Got::App(e));
}

/* ---------- What Windows says ---------- */

pub fn words(l: LPARAM) -> (i32, i32) {
    ((l.0 & 0xffff) as i16 as i32, (l.0 >> 16 & 0xffff) as i16 as i32)
}
pub unsafe fn inside(h: HWND, l: LPARAM) -> (f32, f32) {
    unsafe {
        let (x, y) = words(l);
        let mut p = POINT { x, y };
        let _ = ScreenToClient(h, &mut p);
        (p.x as f32, p.y as f32)
    }
}
pub fn down(k: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(k.0 as i32) < 0 }
}
/// The key by what it does. Letters go by their place in the alphabet, so shortcuts also work with a Greek keyboard.
pub fn key_of(vk: u32, scan: u32, ctrl: bool, alt: bool) -> Option<Key> {
    Some(match VIRTUAL_KEY(vk as u16) {
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_HOME => Key::Home,
        VK_END => Key::End,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        VK_RETURN => Key::Enter,
        VK_ESCAPE | VK_BROWSER_BACK => Key::Esc,
        VK_TAB => Key::Tab,
        VK_SPACE => Key::Space,
        VK_BACK => Key::Back,
        VK_DELETE => Key::Delete,
        VK_APPS => Key::Char('o'),
        VK_ADD => Key::Char('+'),
        VK_SUBTRACT => Key::Char('-'),
        VK_DIVIDE => Key::Char('/'),
        VK_MULTIPLY => Key::Char('*'),
        VK_DECIMAL => Key::Char('.'),
        _ => match vk {
            0x70..=0x87 => Key::F((vk - 0x6f) as u8),
            0x41..=0x5a => Key::Char((vk as u8 + 32) as char),
            0x30..=0x39 if ctrl => Key::Char(vk as u8 as char),
            0x60..=0x69 => Key::Char((vk as u8 - 0x60 + b'0') as char),
            _ => {
                let mut b = [0u16; 4];
                let mut state = [0u8; 256];
                unsafe {
                    let _ = GetKeyboardState(&mut state);
                    if !(ctrl && alt) {
                        state[VK_CONTROL.0 as usize] = 0;
                        state[VK_LCONTROL.0 as usize] = 0;
                        state[VK_RCONTROL.0 as usize] = 0;
                        state[VK_MENU.0 as usize] = 0;
                    }
                    let n = ToUnicodeEx(vk, scan, &state, &mut b, 4, Some(GetKeyboardLayout(0)));
                    if n < 1 {
                        return None;
                    }
                }
                Key::Char(char::from_u32(b[0] as u32).filter(|c| !c.is_control())?)
            }
        },
    })
}
unsafe fn frame_of(h: HWND) -> i32 {
    unsafe {
        let d = GetDpiForWindow(h);
        GetSystemMetricsForDpi(SM_CYSIZEFRAME, d) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, d)
    }
}
unsafe fn watch_mouse(h: HWND, s: &Seen, outside: bool) {
    unsafe {
        let flag = if outside { &s.outside } else { &s.inside };
        if !flag.replace(true) {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE | if outside { TME_NONCLIENT } else { TRACKMOUSEEVENT_FLAGS(0) },
                hwndTrack: h,
                dwHoverTime: 0,
            };
            let _ = TrackMouseEvent(&mut t);
        }
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        SEEN.with(|s| {
            let done = LRESULT(0);
            let default = || DefWindowProcW(h, m, w, l);
            match m {
                // No title bar: the picture goes up to the top edge. The other edges stay as they are, with their shadow.
                WM_NCCALCSIZE if w.0 != 0 && !s.full.get() => {
                    let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                    let top = p.rgrc[0].top;
                    let r = default();
                    p.rgrc[0].top = top + if IsZoomed(h).as_bool() { frame_of(h) } else { 0 };
                    r
                }
                WM_NCHITTEST => {
                    let d = default();
                    if d.0 != HTCLIENT as isize || s.full.get() {
                        return d;
                    }
                    let (x, y) = inside(h, l);
                    if s.max.get().is_some_and(|r| r.has(x, y)) {
                        return LRESULT(HTMAXBUTTON as isize);
                    }
                    let bar = s.bar.borrow();
                    let on = bar.1.iter().any(|r| r.has(x, y));
                    if y < frame_of(h) as f32 * 0.7 && !on && !IsZoomed(h).as_bool() {
                        return LRESULT(HTTOP as isize);
                    }
                    if y < bar.0 && !on {
                        return LRESULT(HTCAPTION as isize);
                    }
                    d
                }
                WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_NCLBUTTONDBLCLK if w.0 == HTMAXBUTTON as usize => {
                    let (x, y) = inside(h, l);
                    event(if m == WM_NCLBUTTONUP { Event::Release(x, y) } else { Event::Down(x, y) });
                    done
                }
                WM_NCMOUSEMOVE => {
                    watch_mouse(h, s, true);
                    let (x, y) = inside(h, l);
                    event(Event::Move(x, y));
                    if w.0 == HTMAXBUTTON as usize { done } else { default() }
                }
                WM_NCMOUSELEAVE => {
                    s.outside.set(false);
                    if !s.inside.get() {
                        event(Event::Leave);
                    }
                    default()
                }
                // A pen says how hard it presses; Windows then sends the usual mouse messages too.
                WM_POINTERDOWN | WM_POINTERUPDATE => {
                    let mut pen = windows::Win32::UI::Input::Pointer::POINTER_PEN_INFO::default();
                    if windows::Win32::UI::Input::Pointer::GetPointerPenInfo((w.0 & 0xffff) as u32, &mut pen).is_ok() {
                        crate::sketch::PRESSURE.store(pen.pressure, std::sync::atomic::Ordering::Relaxed);
                    }
                    default()
                }
                WM_POINTERUP | WM_POINTERLEAVE => {
                    crate::sketch::PRESSURE.store(0, std::sync::atomic::Ordering::Relaxed);
                    default()
                }
                WM_MOUSEMOVE => {
                    watch_mouse(h, s, false);
                    let (x, y) = words(l);
                    if s.grab.get() && GetForegroundWindow() == h {
                        let (mx, my) = middle(h);
                        if (x as i32, y as i32) != (mx, my) {
                            event(Event::Turn((x as i32 - mx) as f32, (y as i32 - my) as f32));
                            to_middle(h);
                        }
                        return done;
                    }
                    event(Event::Move(x as f32, y as f32));
                    done
                }
                // The mouse of a test, which Windows knows nothing about.
                #[cfg(feature = "measure")]
                SWEEP => {
                    let (x, y) = words(l);
                    event(Event::Move(x as f32, y as f32));
                    done
                }
                WM_MOUSELEAVE => {
                    s.inside.set(false);
                    if !s.outside.get() {
                        event(Event::Leave);
                    }
                    done
                }
                WM_LBUTTONDOWN => {
                    SetCapture(h);
                    let (x, y) = words(l);
                    event(Event::Mods(down(VK_CONTROL), down(VK_SHIFT)));
                    event(Event::Down(x as f32, y as f32));
                    done
                }
                WM_MBUTTONDOWN => {
                    SetCapture(h);
                    let (x, y) = words(l);
                    event(Event::Middle(true, x as f32, y as f32));
                    done
                }
                WM_MBUTTONUP => {
                    let _ = ReleaseCapture();
                    let (x, y) = words(l);
                    event(Event::Middle(false, x as f32, y as f32));
                    done
                }
                WM_LBUTTONUP => {
                    let _ = ReleaseCapture();
                    let (x, y) = words(l);
                    event(Event::Release(x as f32, y as f32));
                    done
                }
                WM_RBUTTONUP => {
                    let (x, y) = words(l);
                    event(Event::Menu(x as f32, y as f32));
                    done
                }
                WM_XBUTTONDOWN => {
                    event(Event::Key(Press::of(if (w.0 >> 16) & 1 != 0 { Key::Esc } else { Key::Enter })));
                    LRESULT(1)
                }
                WM_MOUSEWHEEL => {
                    let d = -((w.0 >> 16) as u16 as i16 as f32) / 120.0;
                    event(Event::Mods(down(VK_CONTROL), down(VK_SHIFT)));
                    event(if w.0 as u32 & MK_SHIFT.0 != 0 { Event::Wheel(d, 0.0) } else { Event::Wheel(0.0, d) });
                    done
                }
                WM_MOUSEHWHEEL => {
                    event(Event::Wheel((w.0 >> 16) as u16 as i16 as f32 / 120.0, 0.0));
                    done
                }
                WM_KEYDOWN | WM_SYSKEYDOWN => {
                    let (ctrl, alt) = (down(VK_CONTROL), down(VK_MENU));
                    let k = key_of(w.0 as u32, (l.0 >> 16) as u32 & 0xff, ctrl, alt);
                    if m == WM_SYSKEYDOWN && matches!(k, Some(Key::F(4) | Key::Space | Key::Tab)) {
                        return default();
                    }
                    // A letter made with AltGr is typed text, not a shortcut.
                    if let Some(key) = k
                        && !(ctrl && alt && matches!(key, Key::Char(c) if !c.is_ascii_alphabetic() || down(VK_RMENU)))
                    {
                        event(Event::Key(Press { key, ctrl, shift: down(VK_SHIFT), alt, again: l.0 >> 30 & 1 == 1, pad: false }));
                    }
                    done
                }
                WM_KEYUP | WM_SYSKEYUP => {
                    event(Event::Up);
                    if m == WM_SYSKEYUP { done } else { default() }
                }
                WM_CHAR => {
                    let c = w.0 as u16;
                    if (0xd800..0xdc00).contains(&c) {
                        s.half.set(c);
                        return done;
                    }
                    let t = if (0xdc00..0xe000).contains(&c) {
                        String::from_utf16_lossy(&[s.half.get(), c])
                    } else {
                        String::from_utf16_lossy(&[c])
                    };
                    if t.chars().all(|c| !c.is_control()) {
                        tell(Got::Typed(t));
                    }
                    done
                }
                WM_SYSCHAR => done,
                WM_SYSCOMMAND if w.0 & 0xfff0 == SC_KEYMENU as usize && l.0 == 0 => done,
                WM_SETCURSOR
                    if (l.0 & 0xffff) as u32 == HTCLIENT || (l.0 & 0xffff) as u32 == HTCAPTION || (l.0 & 0xffff) as u32 == HTMAXBUTTON =>
                {
                    point(s);
                    LRESULT(1)
                }
                WM_SIZE => {
                    if w.0 as u32 == SIZE_MINIMIZED {
                        tell(Got::Shown(false));
                    } else {
                        let (x, y) = ((l.0 & 0xffff) as u32, (l.0 >> 16 & 0xffff) as u32);
                        tell(Got::Shown(true));
                        tell(Got::Size(x, y));
                        if s.sizing.get() {
                            live(s);
                        }
                    }
                    done
                }
                WM_ENTERSIZEMOVE => {
                    s.sizing.set(true);
                    SetTimer(Some(h), 1, 10, None);
                    done
                }
                WM_EXITSIZEMOVE => {
                    s.sizing.set(false);
                    let _ = KillTimer(Some(h), 1);
                    done
                }
                WM_TIMER => {
                    live(s);
                    done
                }
                WM_GETMINMAXINFO => {
                    let i = &mut *(l.0 as *mut MINMAXINFO);
                    let d = GetDpiForWindow(h) as f32 / 96.0;
                    i.ptMinTrackSize = POINT { x: (560.0 * d) as i32, y: (420.0 * d) as i32 };
                    done
                }
                WM_DPICHANGED => {
                    let r = &*(l.0 as *const RECT);
                    let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
                    tell(Got::Dpi);
                    done
                }
                WM_ACTIVATE => {
                    let on = w.0 & 0xffff != 0;
                    // Going to one of your floating windows isn't leaving the app.
                    if on || !small::is_float(HWND(l.0 as *mut _)) {
                        tell(Got::Front(on));
                    }
                    default()
                }
                WM_MOVE => {
                    tell(Got::Moved);
                    done
                }
                WM_DISPLAYCHANGE => {
                    tell(Got::Moved);
                    DefWindowProcW(h, m, w, l)
                }
                WM_KILLFOCUS => {
                    event(Event::Up);
                    done
                }
                WM_ERASEBKGND | WM_PAINT if s.run.get().is_null() => default(), // nothing's there to draw it yet, so Windows makes it dark
                WM_ERASEBKGND => LRESULT(1),
                WM_PAINT => {
                    let _ = ValidateRect(Some(h), None);
                    tell(Got::Wake);
                    done
                }
                WM_HOTKEY => {
                    tell(Got::Hot(w.0));
                    done
                }
                small::TRAY => {
                    match l.0 as u32 & 0xffff {
                        WM_LBUTTONUP => tell(Got::Sign(false)),
                        WM_RBUTTONUP => tell(Got::Sign(true)),
                        _ => {}
                    }
                    done
                }
                WM_COPYDATA => {
                    let d = &*(l.0 as *const COPYDATASTRUCT);
                    let t = if d.cbData == 0 {
                        ""
                    } else {
                        std::str::from_utf8(std::slice::from_raw_parts(d.lpData as *const u8, d.cbData as usize)).unwrap_or("")
                    };
                    tell(Got::Again(t.split('\n').filter(|x| !x.is_empty()).map(String::from).collect()));
                    LRESULT(1)
                }
                // Windows shuts down: what you typed has to be saved before this returns.
                WM_ENDSESSION if w.0 != 0 => {
                    let run = s.run.get();
                    if !run.is_null() && !s.busy.replace(true) {
                        (*run).finish();
                    }
                    done
                }
                WM_CLOSE => {
                    tell(Got::Close);
                    done
                }
                WM_DESTROY => {
                    PostQuitMessage(0);
                    done
                }
                WAKE => {
                    WAITING.store(false, Ordering::Relaxed);
                    tell(Got::Wake);
                    done
                }
                FILES => {
                    tell(Got::Files);
                    done
                }
                WM_CLIPBOARDUPDATE => {
                    tell(Got::Copied);
                    done
                }
                FOUND => {
                    tell(Got::Found);
                    done
                }
                PAD => {
                    tell(Got::Pad);
                    done
                }
                _ => default(),
            }
        })
    }
}
/// The middle of the window, where the pointer waits while a page has the mouse.
fn middle(h: HWND) -> (i32, i32) {
    let mut c = RECT::default();
    unsafe {
        let _ = GetClientRect(h, &mut c);
    }
    (c.right / 2, c.bottom / 2)
}
fn to_middle(h: HWND) {
    let (x, y) = middle(h);
    let mut p = POINT { x, y };
    unsafe {
        let _ = ClientToScreen(h, &mut p);
        let _ = SetCursorPos(p.x, p.y);
    }
}
/// Shows the pointer the app wants. None: it's hidden while you use keys.
fn point(s: &Seen) {
    unsafe {
        match s.pointer.get() {
            Some(p) => {
                SetCursor(LoadCursorW(None, p).ok());
            }
            None => {
                SetCursor(None);
            }
        }
    }
}
/// Draws while the window's edge is being dragged.
fn live(s: &Seen) {
    let run = s.run.get();
    if !run.is_null() && s.sizing.get() && !s.busy.replace(true) {
        unsafe {
            let r = &mut *run;
            r.work();
            r.can = true;
            r.frame();
        }
        s.busy.set(false);
    }
}

/* ---------- Dropping something on it ---------- */

#[implement(IDropTarget)]
struct Target {
    h: HWND,
    good: Cell<bool>,
    help: Option<IDropTargetHelper>,
}
fn format(cf: u16) -> FORMATETC {
    FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}
fn address() -> u16 {
    unsafe { RegisterClipboardFormatW(w!("UniformResourceLocatorW")) as u16 }
}
/// The files, the address or the text that's dropped.
fn dropped(d: &IDataObject) -> Vec<String> {
    unsafe {
        if let Ok(mut m) = d.GetData(&format(CF_HDROP.0)) {
            let list = HDROP(m.u.hGlobal.0);
            let n = DragQueryFileW(list, u32::MAX, None);
            let out: Vec<String> = (0..n)
                .map(|i| {
                    let mut b = vec![0u16; DragQueryFileW(list, i, None) as usize + 1];
                    let k = DragQueryFileW(list, i, Some(&mut b)) as usize;
                    String::from_utf16_lossy(&b[..k])
                })
                .collect();
            ReleaseStgMedium(&mut m);
            if !out.is_empty() {
                return out;
            }
        }
        let text = |cf: u16| {
            d.GetData(&format(cf))
                .ok()
                .map(|mut m| {
                    let g = m.u.hGlobal;
                    let p = GlobalLock(g) as *const u16;
                    let mut n = 0;
                    if !p.is_null() {
                        while n < GlobalSize(g) / 2 && *p.add(n) != 0 {
                            n += 1;
                        }
                    }
                    let t = if n == 0 { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) };
                    let _ = GlobalUnlock(g);
                    ReleaseStgMedium(&mut m);
                    t
                })
                .filter(|t| !t.trim().is_empty())
        };
        if let Some(t) = text(address()) {
            return vec![t.trim().to_string()];
        }
        text(CF_UNICODETEXT.0)
            .map(|t| {
                let u = t.trim();
                if u.contains("://") && !u.contains(char::is_whitespace) { u.to_string() } else { format!("text:{t}") }
            })
            .into_iter()
            .collect()
    }
}
fn effect(good: bool, may: DROPEFFECT) -> DROPEFFECT {
    if !good {
        DROPEFFECT_NONE
    } else if may.0 & DROPEFFECT_COPY.0 != 0 {
        DROPEFFECT_COPY
    } else if may.0 & DROPEFFECT_LINK.0 != 0 {
        DROPEFFECT_LINK
    } else {
        DROPEFFECT_NONE
    }
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _k: MODIFIERKEYS_FLAGS, p: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let d = d.ok()?;
            let good = [CF_HDROP.0, address(), CF_UNICODETEXT.0].iter().any(|f| d.QueryGetData(&format(*f)).is_ok());
            self.good.set(good);
            *fx = effect(good, *fx);
            if let Some(x) = &self.help {
                let _ = x.DragEnter(self.h, d, &POINT { x: p.x, y: p.y }, *fx);
            }
            tell(Got::Over(good));
            Ok(())
        }
    }
    fn DragOver(&self, _k: MODIFIERKEYS_FLAGS, p: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *fx = effect(self.good.get(), *fx);
            if let Some(x) = &self.help {
                let _ = x.DragOver(&POINT { x: p.x, y: p.y }, *fx);
            }
            Ok(())
        }
    }
    fn DragLeave(&self) -> Result<()> {
        unsafe {
            if let Some(x) = &self.help {
                let _ = x.DragLeave();
            }
        }
        tell(Got::Over(false));
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, _k: MODIFIERKEYS_FLAGS, p: &POINTL, fx: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let d = d.ok()?;
            *fx = effect(self.good.get(), *fx);
            let mut q = POINT { x: p.x, y: p.y };
            if let Some(x) = &self.help {
                let _ = x.Drop(d, &q, *fx);
            }
            let _ = ScreenToClient(self.h, &mut q);
            tell(Got::Over(false));
            let l = dropped(d);
            if !l.is_empty() {
                if GetWindowLongPtrW(self.h, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE.0 == 0 {
                    let _ = SetForegroundWindow(self.h);
                }
                event(Event::Drop(l, q.x as f32, q.y as f32));
            }
            Ok(())
        }
    }
}

/// For tests: drops files or an address on the window, the way Windows does it.
pub fn drag(h: HWND, what: &[String]) -> Result<()> {
    unsafe {
        let d: IDataObject = if what[0].contains("://") {
            let d: IDataObject = SHCreateDataObject(None, None, None::<&IDataObject>)?;
            let t: Vec<u16> = what[0].encode_utf16().chain([0]).collect();
            let g = GlobalAlloc(GMEM_MOVEABLE, t.len() * 2)?;
            std::ptr::copy_nonoverlapping(t.as_ptr(), GlobalLock(g) as *mut u16, t.len());
            let _ = GlobalUnlock(g);
            let mut m = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
            m.u.hGlobal = g;
            d.SetData(&format(address()), &m, true)?;
            d
        } else {
            let mut ids = vec![];
            for f in what {
                let mut p = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(f.as_str()), None, &mut p, 0, None)?;
                ids.push(p as *const _);
            }
            SHCreateShellItemArrayFromIDLists(&ids)?.BindToHandler(None, &BHID_DataObject)?
        };
        let t: IDropTarget = Target { h, good: Cell::new(false), help: None }.into();
        let mut fx = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0);
        let p = POINTL { x: -29500, y: -29500 };
        t.DragEnter(&d, MODIFIERKEYS_FLAGS(0), p, &mut fx)?;
        let mut fx = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0);
        t.DragOver(MODIFIERKEYS_FLAGS(0), p, &mut fx)?;
        t.Drop(&d, MODIFIERKEYS_FLAGS(0), p, &mut fx)?;
        println!("  dropped, effect {}", fx.0);
        Ok(())
    }
}

/* ---------- Running ---------- */

static WAITING: AtomicBool = AtomicBool::new(false);
#[derive(Clone, Copy)]
struct Door(isize);
impl Door {
    fn hwnd(self) -> HWND {
        HWND(self.0 as _)
    }
    fn knock(self, m: u32) {
        unsafe {
            let _ = PostMessageW(Some(self.hwnd()), m, WPARAM(0), LPARAM(0));
        }
    }
}

/// How busy the whole computer is, so the moving lights can step aside.
#[derive(Default)]
struct Load {
    idle: u64,
    all: u64,
    at: f64,
    busy: i32,
}
impl Load {
    fn look(&mut self, t: f64) -> bool {
        if t - self.at < 2.0 {
            return self.busy >= 2;
        }
        self.at = t;
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe {
            let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
        }
        let n = |f: FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let (idle, all) = (n(i), n(k) + n(u));
        let (di, da) = (idle.wrapping_sub(self.idle), all.wrapping_sub(self.all));
        let first = self.all == 0;
        (self.idle, self.all) = (idle, all);
        if first || da == 0 {
            return false;
        }
        let used = 1.0 - di as f64 / da as f64;
        self.busy = if used > 0.9 {
            (self.busy + 1).min(4)
        } else if used < 0.78 {
            (self.busy - 1).max(0)
        } else {
            self.busy
        };
        self.busy >= 2
    }
}

struct Run {
    /// When it last looked whether the computer is plugged in.
    power_at: f64,
    a: App,
    h: HWND,
    clock: Instant,
    due: f64,
    /// The screen is ready for the next picture.
    can: bool,
    shown: bool,
    swallow: bool,
    files_at: f64,
    save_at: f64,
    /// When something last couldn't be saved.
    unsaved: f64,
    load: Load,
    before: WINDOWPLACEMENT,
    games: (mpsc::Sender<things::Found>, mpsc::Receiver<things::Found>),
    pad: Pad,
    pads: mpsc::Receiver<pad::Says>,
    /// The last press of a key and of a controller.
    keyed: (Key, f64),
    padded: (Key, f64),
    quiet: bool,
    end: bool,
    /// When something last moved, whether spare memory was given back since, and whether only the pictures on the screen are kept.
    still: (f64, bool, bool),
    /// Since when another program is in front.
    behind: f64,
    /// In tests: how long after each other the pictures came, while something moved.
    beat: (f64, Vec<f32>),
    steps: Vec<f32>,
    /// In tests, for each picture that came late: the whole gap, the wait for the screen, then drawing it and handing it over.
    late: Vec<[f32; 4]>,
    /// When the last picture was handed over.
    gave: f64,
    /// How long the screen shows one picture: what it says, and what it turns out to be.
    every: (f64, f64),
    /// The moment the last picture was drawn for, and whether something was moving in it.
    last: (f64, bool),
    /// Which screen the window is on, and when that was looked up.
    screen: (isize, f64),
    /// Until the next picture, but at most until then, the next key has to wait.
    pressed: f64,
    /// It was started again by itself.
    after: bool,
    /// The windows of the small panes, and whether the screen is ready for the next picture in each.
    small: Vec<(Which, HWND, bool)>,
    /// The small window you have hold of, and one that's still on its way to an edge.
    carry: Option<Carry>,
    slide: Option<Slide>,
    /// The floating window whose edge you're pulling: where the mouse and the window were, and which edges.
    sizing_float: Option<(Which, (f32, f32), [i32; 4], [bool; 4])>,
    /// The program you came from when you opened the quick bar.
    before_bar: HWND,
    /// Closed, but still running out of sight.
    resting: bool,
}
impl Run {
    fn t(&self) -> f64 {
        self.clock.elapsed().as_secs_f64()
    }
    /// The moment a picture is drawn for. The screen shows pictures at perfectly even times, but the program gets to draw them a little
    /// sooner or later. While something moves, this follows the screen, so movements don't tremble.
    fn moment(&mut self) -> f64 {
        let now = self.t();
        let p = self.every.1;
        let n = ((now - self.last.0) / p).round().max(1.0);
        let next = self.last.0 + n * p;
        let off = now - next;
        let t = if self.last.1 && n <= 4.0 && off.abs() < p {
            self.every.1 = (p + off / n * 0.002).within(self.every.0 * 0.96, self.every.0 * 1.04);
            next + off * 0.08
        } else {
            now.max(self.last.0)
        };
        if self.quiet && self.last.1 {
            self.steps.push(((t - self.last.0) * 1000.0) as f32);
        }
        self.last.0 = t;
        t
    }
    /// Looks up how fast the screen is that the window is on.
    fn measure(&mut self) {
        let m = unsafe { MonitorFromWindow(self.h, MONITOR_DEFAULTTONEAREST) }.0 as isize;
        let t = self.t();
        if m == self.screen.0 && t - self.screen.1 < 2.0 {
            return;
        }
        self.screen = (m, t);
        let e = win::every(self.h);
        if e != self.every.0 {
            self.every = (e, e);
            self.a.ui.every = e;
        }
    }
    /// Works through everything Windows said.
    fn work(&mut self) {
        loop {
            // Every press sees the screen as it is after the one before it, also when the computer was busy for a moment.
            if self.t() < self.pressed && SEEN.with(|s| matches!(s.line.borrow().front(), Some(Got::App(Event::Key(_)) | Got::Pad))) {
                self.due = 0.0;
                break;
            }
            let Some(g) = SEEN.with(|s| s.line.borrow_mut().pop_front()) else { break };
            // The mouse over a small window is no reason to draw the big one again.
            let t = self.t();
            let passes = match &g {
                Got::Pane(_, Event::Move(..) | Event::Leave) => true,
                Got::App(e) => self.a.only_passes(e),
                _ => false,
            };
            if !passes {
                self.due = 0.0;
            }
            self.a.t = self.a.t.max(t);
            match g {
                Got::Web(s) => self.a.web_says(s),
                Got::Moved => {
                    self.a.web.moved();
                    self.measure();
                }
                // Steam can turn a controller into a keyboard. The same press would then come in twice.
                Got::App(e) => {
                    if let Event::Key(p) = &e {
                        if self.padded.0 == p.key && t - self.padded.1 < 0.09 {
                            continue;
                        }
                        self.keyed = (p.key, t);
                        if !p.again {
                            self.swallow = !self.a.typing();
                        }
                        if !self.a.typing() {
                            self.pressed = t + 0.1;
                        }
                    }
                    self.a.event(e);
                }
                Got::Pad => {
                    while let Ok(s) = self.pads.try_recv() {
                        match s {
                            pad::Says::Key(k, p) => {
                                if self.keyed.0 == p.key && t - self.keyed.1 < 0.09 {
                                    continue;
                                }
                                self.padded = (p.key, t);
                                self.a.pad = Some(k);
                                self.a.l2 |= p.key == Key::PageUp;
                                self.a.event(Event::Key(p));
                                self.pressed = t + 0.1;
                                tell(Got::Pad);
                                break;
                            }
                            pad::Says::Up => self.a.event(Event::Up),
                            pad::Says::Power(n, charging) => self.a.pad_has(n, charging),
                            pad::Says::Home => self.front(),
                            pad::Says::Keyboard => {
                                self.a.os.open("osk.exe", "");
                            }
                            pad::Says::Fly(k) => {
                                self.a.pad = Some(k);
                                self.a.no_mouse = true;
                                self.a.ui.keys = true;
                                self.a.event(Event::Wheel(0.0, 0.0));
                            }
                            pad::Says::Roll(k, x, y) => {
                                self.a.pad = Some(k);
                                self.a.no_mouse = true;
                                if self.a.l2 || self.a.ring_open() {
                                    self.a.ring_aim(x, y);
                                } else if self.a.holding.is_some_and(|h| !h.1) {
                                    self.a.float_stretch(x, y);
                                } else {
                                    self.a.event(Event::Wheel(x, y));
                                }
                            }
                        }
                    }
                }
                // The letter that opened something isn't typed into it.
                Got::Typed(x) => {
                    if !self.swallow {
                        self.a.event(Event::Text(x));
                    }
                }
                Got::Size(w, h) => {
                    if w > 0
                        && h > 0
                        && let Err(e) = self.a.g.resize(w, h)
                    {
                        self.lost(e);
                    }
                }
                Got::Dpi => self.a.dpi = unsafe { GetDpiForWindow(self.h) } as f32 / 96.0,
                Got::Front(on) => self.in_front(on, t),
                Got::Shown(on) => {
                    self.shown = on;
                    if !on {
                        self.a.pause_film();
                        self.a.web.hide();
                        self.let_go();
                    }
                }
                Got::Wake => {}
                Got::Files => self.files_at = t + 0.3,
                Got::Copied => self.a.just_copied(),
                Got::Over(on) => self.a.over = on,
                Got::Found => {
                    while let Ok(f) = self.games.1.try_recv() {
                        self.a.found(f);
                    }
                }
                Got::Hot(2) => self.quick(),
                Got::Hot(3) => self.a.snip(),
                Got::Hot(4) => unsafe {
                    let w = GetForegroundWindow();
                    let on = !self.a.os.is_on_top(w.0 as isize);
                    if w != self.h && self.a.os.keep_on_top(w.0 as isize, on) {
                        self.a.sound(if on { crate::sounds::Sound::Select } else { crate::sounds::Sound::Untick });
                    }
                },
                Got::Hot(_) => {
                    if self.a.in_front && self.shown {
                        unsafe {
                            let _ = ShowWindow(self.h, SW_MINIMIZE);
                        }
                    } else {
                        self.front();
                    }
                }
                Got::Again(l) => {
                    self.front();
                    if !l.is_empty() {
                        self.a.event(Event::Drop(l, self.a.g.w / 2.0, self.a.g.h / 2.0));
                    }
                }
                Got::Pane(w, e) => {
                    if !self.carried(w, &e) {
                        self.a.pane_event(w, e);
                    }
                }
                Got::PaneFront(w, on) => {
                    if w.has_keys() && !on {
                        self.before_bar = HWND::default();
                        self.a.close_pane(w);
                    }
                    // From a floating window to another program: now you've left.
                    if matches!(w, Which::Float(_)) && !on && !ours_in_front() {
                        self.in_front(false, t);
                    }
                }
                Got::PaneShut(w) => self.a.close_pane(w),
                Got::Screens => self.screens(),
                Got::Sign(menu) => self.sign(menu),
                Got::Close => {
                    if self.quiet || !self.stays() {
                        self.finish();
                        self.end = true;
                    } else {
                        self.rest();
                    }
                }
            }
        }
        let t = self.t();
        if t - self.power_at > 12.0 {
            self.power_at = t;
            let on = self.a.os.battery().is_some_and(|b| !b.1);
            if on != self.a.on_battery {
                self.a.on_battery = on;
            }
            self.a.tend_backup();
        }
        self.a.tend_pick();
        self.a.tend_blender();
        self.a.tend_whereami();
        self.a.tend_rules();
        self.a.tend_share();
        self.a.tend_snip();
        self.a.tend_copies();
        self.a.tend_voice();
        self.a.tend_mirrors();
        if !self.a.in_front && !self.quiet {
            self.a.t = self.a.t.max(t);
            self.a.now = crate::base::now();
            self.a.tend_used();
        }
        if !self.shown {
            self.a.t = self.a.t.max(t);
            self.a.now = crate::base::now();
            self.a.tend_alarms();
            self.a.tend_plan();
            self.a.tend_timer();
            self.a.tend_mini();
            self.a.tend_tune();
            self.a.playing_come();
        }
        if self.files_at > 0.0 && t >= self.files_at {
            self.files_at = 0.0;
            self.a.event(Event::Files);
            // A note couldn't be read just now: soon again, then less and less often.
            if self.a.v.missed > 0 {
                self.files_at = t + (1.5 * self.a.v.missed as f64).min(60.0);
            }
            self.due = 0.0;
        }
        for l in [&mut self.a.log, &mut self.a.os.log, &mut self.a.songs.log] {
            // They're for tests and for finding mistakes: only the last of it is worth keeping.
            if l.len() > 600 {
                l.drain(..300);
            }
        }
        if self.a.s.dirty && t >= self.save_at {
            self.save_at = t + 3.0;
            self.a.save_sounds();
            if t - self.unsaved > 90.0 {
                self.unsaved = f64::MIN;
            }
            if let Err(e) = self.a.s.save().and_then(|_| self.a.practise.learned.save()) {
                self.a.log.push(format!("settings: {e}"));
            }
        }
        // They're written on the side, so this is where it turns out that one couldn't be.
        for (p, e) in crate::later::wrong() {
            let name = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let ours = matches!(name.as_str(), "settings" | "practise");
            if std::mem::replace(&mut self.unsaved, t) == f64::MIN {
                let what = if ours { "Your settings" } else { &format!("“{name}”") };
                let more = if ours { " I'll keep trying." } else { "" };
                self.a.toasts.problem(format!("{what} can't be saved: {}.{more}", crate::change::why(&e)));
            }
            if ours {
                (self.a.s.dirty, self.a.practise.learned.dirty, self.save_at) = (true, true, t + 30.0);
            }
            self.a.log.push(format!("{name}: {e}"));
        }
        if !self.still.1 && t - self.still.0 > 3.0 && self.a.pics.waiting == 0 {
            self.still.1 = true;
            self.a.g.rest();
            self.a.v.tend_shelf();
        }
        // Left alone for a while, or another program is in front: only what's on the screen stays in memory.
        if !self.still.2
            && self.a.pics.waiting == 0
            && !self.a.film_plays()
            && (t - self.a.used.max(self.still.0) > 45.0 || t - self.behind.max(self.still.0) > 8.0)
        {
            self.let_go();
        }
        for ask in std::mem::take(&mut self.a.asks) {
            self.due = 0.0;
            match ask {
                "full" => self.full(!self.a.filled),
                "back" => self.a.back(),
                "small" => unsafe {
                    let _ = ShowWindow(self.h, SW_MINIMIZE);
                },
                "max" => unsafe {
                    let _ = ShowWindow(self.h, if IsZoomed(self.h).as_bool() { SW_RESTORE } else { SW_MAXIMIZE });
                },
                "close" => tell(Got::Close),
                "quit" => {
                    self.finish();
                    self.end = true;
                }
                "restart" => {
                    self.finish();
                    win::start_again(false);
                    self.end = true;
                }
                "lose" => self.lost(Error::from_hresult(windows::Win32::Graphics::Dxgi::DXGI_ERROR_DEVICE_REMOVED)),
                "hotkey" => self.hotkey(),
                "front" => self.front(),
                // What closing it does if something still has to happen.
                "rest" => self.rest(),
                "look" => self.look(),
                "tap" => self.pad.tap(),
                other => self.a.log.push(format!("nobody does \"{other}\"")),
            }
        }
    }
    /// Nobody sees it right now, so it only keeps the pictures it needs to come back at once.
    fn let_go(&mut self) {
        self.a.v.forget();
        self.a.pics.only_now();
        self.a.g.rest();
        win::give_back();
        self.still.1 = true;
        self.still.2 = true;
    }
    /// Out of sight but still running, so the key from anywhere works. It lets go of everything it can.
    fn rest(&mut self) {
        self.a.pause_film();
        self.a.pause_here();
        self.finish_but(true);
        self.a.audio.hush();
        // (Music you floated goes on.)
        if self.a.pill_open().is_none() {
            self.a.songs.want(None);
        }
        self.a.in_front = false;
        self.pad.front(false);
        unsafe {
            let _ = ShowWindow(self.h, SW_HIDE);
        }
        self.shown = false;
        self.let_go();
        if !std::mem::replace(&mut self.resting, true) {
            if !self.quiet {
                small::sign_on(self.h);
            }
            self.a.say_resting();
        }
    }
    /// The app comes to the front, or something else does.
    fn in_front(&mut self, on: bool, t: f64) {
        self.a.front(on);
        self.a.mini_hides(on);
        self.behind = if on { 1e9 } else { t };
        self.pad.front(on && !self.quiet);
        if on {
            self.a.used = t;
            self.a.ui.calm = self.a.os.calm();
            self.files_at = t;
            self.a.web.refocus();
            self.a.come_back();
        } else {
            self.a.save_sounds();
            let _ = self.a.s.save();
        }
    }
    /// Pulling a floating window larger or smaller. True: the mouse was busy with that.
    fn sized(&mut self, w: Which, i: usize, e: &Event, p: (f32, f32)) -> bool {
        match e {
            Event::Down(x, y) => {
                let on = self.a.panes[i].edges_at(*x, *y);
                if on == [false; 4] {
                    return false;
                }
                self.sizing_float = Some((w, p, self.a.panes[i].at, on));
                true
            }
            Event::Move(x, y) => {
                let Some((_, from, start, on)) = self.sizing_float.filter(|s| s.0 == w) else {
                    // Only over an edge: the pointer shows that you can pull there.
                    let q = &mut self.a.panes[i];
                    q.edge = q.edges_at(*x, *y);
                    return false;
                };
                let s = self.a.os.screen_at(p.0 as i32, p.1 as i32);
                let q = &mut self.a.panes[i];
                let d = q.scale();
                let c = crate::float::content(start[2] as f32, start[3] as f32, d);
                let film = q.float.as_ref().and_then(|f| f.shape);
                let shape = film.map(|k| (k, start[2] - c.w.round() as i32, start[3] - c.h.round() as i32));
                let least =
                    if film.is_some() { ((240.0 * d) as i32, (150.0 * d) as i32) } else { ((300.0 * d) as i32, (200.0 * d) as i32) };
                let by = ((p.0 - from.0).round() as i32, (p.1 - from.1).round() as i32);
                let mut at = crate::float::pulled(start, on, by, least, shape);
                if at[2] > s.free[2] || at[3] > s.free[3] {
                    at = q.at;
                }
                if at != q.at {
                    (q.at, q.moved, q.due) = (at, true, 0.0);
                }
                true
            }
            Event::Release(..) => {
                let Some(_) = self.sizing_float.take().filter(|s| s.0 == w) else { return false };
                let at = self.a.panes[i].at;
                self.a.float_put(w, at);
                true
            }
            Event::Leave => {
                self.a.panes[i].edge = [false; 4];
                false
            }
            _ => false,
        }
    }
    /// Whether it goes on out of sight when you close the window: for a key from anywhere, a timer that still has to ring, or a small
    /// window you left open.
    fn stays(&self) -> bool {
        let a = &self.a;
        !a.s.hotkey.is_empty()
            || !a.s.quick_key.is_empty()
            || !a.s.snip_key.is_empty()
            || !a.s.ontop_key.is_empty()
            || a.s.alarms.iter().any(|x| x.at - a.now < DAY / 2)
            || a.pane_open(Which::Mini)
            || a.pane_open(Which::Keep)
            || a.pane_open(Which::Answer)
            || a.pane_open(Which::Say)
            || a.floating() > 0
    }
    /// The quick bar, over whatever you're doing.
    fn quick(&mut self) {
        if !self.a.pane_open(Which::Quick) {
            self.before_bar = unsafe { GetForegroundWindow() };
        }
        self.a.quick_bar();
    }
    /// The sign beside the clock was pressed.
    fn sign(&mut self, menu: bool) {
        if !menu {
            return self.front();
        }
        match small::sign_menu(self.h, &["Open Bowerbird", "Quick bar", "Mini window", "", "Quit"]) {
            1 => self.front(),
            2 => self.quick(),
            3 => self.a.switch_mini(),
            5 => {
                self.finish();
                self.end = true;
            }
            _ => {}
        }
    }
    /// Takes a small window along with the mouse, if there was no button where you took it.
    fn carried(&mut self, w: Which, e: &Event) -> bool {
        if !w.moves() {
            return false;
        }
        let Some(i) = self.a.pane_at(w) else { return false };
        let t = self.t();
        let (px, py) = self.a.os.pointer();
        let p = (px as f32, py as f32);
        let off = self.off(w, t);
        if self.sized(w, i, e, p) {
            return true;
        }
        match e {
            Event::Down(x, y) if self.a.panes[i].can_carry(*x, *y) => {
                // Caught on its way somewhere, it stays where you caught it.
                let on = !self.a.panes[i].on_button(*x, *y);
                let at = &mut self.a.panes[i].at;
                (at[0], at[1]) = (at[0] + off.0.round() as i32, at[1] + off.1.round() as i32);
                self.carry = Some(Carry::new(w, p, (at[0] as f32, at[1] as f32), on, t));
                self.slide = None;
                false
            }
            Event::Move(..) => {
                let Some(mut c) = self.carry.filter(|c| c.which == w) else { return false };
                if !c.on {
                    if !c.far(p, self.a.panes[i].scale()) {
                        return false;
                    }
                    self.a.panes[i].let_go();
                    c.on = true;
                }
                let s = self.a.os.screen_at(px, py);
                let q = &mut self.a.panes[i];
                let k = q.rescale(s.dpi);
                if k != 1.0 {
                    c.rescale(k);
                    q.anchor = c.anchor(q.at[2], q.at[3]);
                }
                let was = (q.at[0] as f32 + off.0, q.at[1] as f32 + off.1);
                let edge = q.margin();
                let (to, jumps) = c.pull(p, t, (q.at[2], q.taken()[3]), s.free, edge, s.dpi);
                (q.at[0], q.at[1]) = (to.0.round() as i32, to.1.round() as i32);
                if jumps && !self.a.ui.calm {
                    self.slide = Some(Slide::new(w, (was.0 - to.0, was.1 - to.1), t, 0.12));
                }
                self.carry = Some(c);
                self.put(w, t);
                true
            }
            Event::Release(..) => {
                let Some(mut c) = self.carry.take().filter(|c| c.which == w && c.on) else { return false };
                let s = self.a.os.screen_at(px, py);
                let q = &mut self.a.panes[i];
                if q.solid() {
                    c.still();
                }
                let from = (q.at[0] as f32, q.at[1] as f32);
                let edge = q.margin();
                let to = c.end(from, t, (q.at[2], q.taken()[3]), s.free, edge, s.dpi);
                (q.at[0], q.at[1]) = (to.0.round() as i32, to.1.round() as i32);
                let far = (from.0 - to.0).hypot(from.1 - to.1) / s.dpi;
                if far > 1.0 && !self.a.ui.calm {
                    let off = (from.0 + off.0 - to.0, from.1 + off.1 - to.1);
                    self.slide = Some(Slide::new(w, off, t, (0.16 + far / 2600.0).min(0.36)));
                }
                let at = q.at;
                if matches!(w, Which::Float(_)) {
                    self.a.float_put(w, at);
                    // Menus of a web page open where the window is now.
                    self.a.web.moved();
                } else {
                    self.a.pane_put(w, at);
                }
                false
            }
            _ => false,
        }
    }
    /// How far a small window still is from where it belongs.
    fn off(&self, w: Which, t: f64) -> (f32, f32) {
        self.slide.filter(|s| s.which == w).and_then(|s| s.now(t)).unwrap_or_default()
    }
    /// Puts a small window where it is at this moment.
    fn put(&self, w: Which, t: f64) {
        if let Some(s) = self.small.iter().find(|s| s.0 == w)
            && let Some(i) = self.a.pane_at(w)
        {
            let (at, off) = (self.a.panes[i].at, self.off(w, t));
            small::shift(s.1, at[0] + off.0.round() as i32, at[1] + off.1.round() as i32, self.quiet);
        }
    }
    /// Takes one that's still on its way a bit further. False: they're all where they belong.
    fn slides(&mut self) -> bool {
        let Some(s) = self.slide else { return false };
        let t = self.t();
        if s.now(t).is_none() {
            self.slide = None;
        }
        self.put(s.which, t);
        self.slide.is_some()
    }
    /// The screens changed: no small window stays behind where there's none any more.
    fn screens(&mut self) {
        for i in 0..self.a.panes.len() {
            if self.a.panes[i].which.moves() {
                let at = self.a.panes[i].at;
                let s = self.a.os.screen_at(at[0] + at[2] / 2, at[1] + at[3] / 2);
                let p = &mut self.a.panes[i];
                p.rescale(s.dpi);
                let kept = carry::inside(p.taken(), s.free, p.margin(), s.dpi);
                (p.at[0], p.at[1]) = (kept[0], kept[1]);
                (p.moved, p.due) = (true, 0.0);
            }
        }
    }
    /// The small windows: makes and moves them, takes away what's gone, and draws those whose turn it is.
    fn panes(&mut self) {
        // A page leaves a window before that window goes.
        self.a.web.tend_floats(self.h);
        let (a, quiet) = (&mut self.a, self.quiet);
        self.small.retain(|s| {
            let there = a.panes.iter().any(|p| p.which == s.0 && p.window == s.1.0 as isize);
            if !there {
                unsafe {
                    let _ = DestroyWindow(s.1);
                }
            }
            there
        });
        for i in 0..self.a.panes.len() {
            let (which, at) = (self.a.panes[i].which, self.a.panes[i].at);
            if self.a.panes[i].window == 0 {
                let p = &self.a.panes[i];
                let (solid, pinned) = (p.solid(), p.float.as_ref().is_some_and(|f| f.pinned));
                let owner = (matches!(which, Which::Float(_)) && !pinned).then_some(self.h);
                match small::make(which, at, quiet, solid, owner) {
                    Ok(h) => {
                        self.a.panes[i].lifted = owner.is_none();
                        if let Err(e) = self.a.panes[i].enter(h) {
                            self.a.log.push(format!("a small window: {e}"));
                        }
                        self.small.push((which, h, true));
                    }
                    Err(e) => {
                        self.a.log.push(format!("a small window: {e}"));
                        self.a.panes[i].window = -1;
                    }
                }
            } else if std::mem::take(&mut self.a.panes[i].moved)
                && let Some(s) = self.small.iter().find(|s| s.0 == which)
            {
                let _ = self.a.panes[i].fit();
                let mut at = at;
                if which.moves() {
                    // It grew: still nothing of it leaves the screen.
                    if self.carry.is_none_or(|c| c.which != which || !c.on) && self.sizing_float.is_none_or(|x| x.0 != which) {
                        let s = self.a.os.screen_at(at[0] + at[2] / 2, at[1] + at[3] / 2);
                        let kept = carry::inside(self.a.panes[i].taken(), s.free, self.a.panes[i].margin(), s.dpi);
                        (at[0], at[1]) = (kept[0], kept[1]);
                        self.a.panes[i].at = at;
                    }
                    let off = self.off(which, self.t());
                    (at[0], at[1]) = (at[0] + off.0.round() as i32, at[1] + off.1.round() as i32);
                }
                small::place(s.1, at, quiet);
            }
        }
        // Floating ones: above every program or not, brought to the front, and their pages moved in.
        for k in 0..self.small.len() {
            let (which, h, _) = self.small[k];
            let Some(i) = self.a.pane_at(which) else { continue };
            let p = &mut self.a.panes[i];
            let Some(pinned) = p.float.as_ref().map(|f| f.pinned) else { continue };
            if p.lifted != pinned {
                p.lifted = pinned;
                small::keep_above(h, self.h, pinned);
            }
            if std::mem::take(&mut p.raise) {
                small::raise(h, quiet);
            }
        }
        self.a.float_pages();
        self.a.web.tend_floats(self.h);
        // Back to where you were, if you didn't go somewhere else yourself.
        if let Some(s) = self.small.iter().find(|s| s.0 == Which::Quick)
            && self.a.pane_at(Which::Quick).is_some_and(|i| self.a.panes[i].going.is_some())
            && !self.before_bar.is_invalid()
        {
            unsafe {
                if GetForegroundWindow() == s.1 {
                    let _ = SetForegroundWindow(self.before_bar);
                }
            }
            self.before_bar = HWND::default();
        }
        for k in 0..self.small.len() {
            let (which, h, can) = self.small[k];
            let t = self.t();
            let Some(i) = self.a.pane_at(which) else { continue };
            if self.a.panes[i].hidden {
                small::hide(h);
                continue;
            }
            if !can || t < self.a.panes[i].due {
                continue;
            }
            let first = self.a.panes[i].due == 0.0 && !unsafe { IsWindowVisible(h).as_bool() };
            let next = self.a.pane_frame(which, t);
            let Some(i) = self.a.pane_at(which) else { continue };
            let p = &mut self.a.panes[i];
            if p.moved {
                continue;
            }
            p.due = if next <= 0.0 { 0.0 } else { t + next.min(2.0) };
            if let Err(e) = p.show() {
                self.a.log.push(format!("a small window: {e}"));
            }
            small::point(which, p.pointer());
            small::through(h, p.through);
            let high = p.high.map_or(0, |x| x.min(p.at[3]));
            if high != p.trimmed {
                p.trimmed = high;
                small::trim(h, p.at[2], high);
            }
            self.small[k].2 = false;
            if first {
                small::show(h, which, quiet);
            }
        }
        // It only stayed for a timer, and that has rung.
        if self.resting && self.a.panes.is_empty() && !self.stays() {
            self.finish();
            self.end = true;
        }
    }
    fn front(&mut self) {
        unsafe {
            if !IsWindowVisible(self.h).as_bool() {
                let _ = ShowWindow(self.h, if self.a.s.large && !self.a.filled { SW_SHOWMAXIMIZED } else { SW_SHOW });
                self.shown = true;
                self.a.sound(crate::sounds::Sound::Home);
                if self.a.views.is_empty() && self.a.home.tab == crate::home::HOME {
                    self.a.home_by_hour();
                }
            }
            if IsIconic(self.h).as_bool() {
                let _ = ShowWindow(self.h, SW_RESTORE);
            }
            if !self.quiet {
                let _ = SetForegroundWindow(self.h);
            }
        }
        if std::mem::take(&mut self.resting) && !self.quiet {
            small::sign_off(self.h);
        }
    }
    fn frame(&mut self) {
        let t = self.t();
        if self.a.s.effects == "auto" {
            let less = self.load.look(t) || self.a.on_battery && self.a.s.saver;
            if less != self.a.less {
                self.a.less = less;
                self.due = 0.0;
            }
        }
        // A film plays: only its next picture is worth drawing for.
        if self.a.film_at <= t && t < self.due {
            if !self.a.film_moved() {
                self.a.film_at = t + 0.004;
                return;
            }
            self.due = 0.0;
        }
        // Only the background moved: the rest is still there from last time.
        if t < self.due && self.a.g.sheet_good() {
            let moves = self.a.stage_moves(t);
            let t = if moves { self.moment() } else { t };
            let t0 = self.t();
            self.a.drift(t);
            // It may leave out every second picture of a fast screen.
            let moves = moves && self.a.drift_at <= t;
            self.last.1 = moves;
            if self.quiet {
                if self.beat.0 > 0.0 {
                    self.beat.1.push(((t0 - self.beat.0) * 1000.0) as f32);
                }
                self.beat.0 = if moves { t0 } else { 0.0 };
            }
            self.can = false;
            let t1 = self.t();
            if let Err(e) = self.a.g.show() {
                self.lost(e);
            }
            let n = self.t();
            self.note_late(t0, t1, n, moves);
            self.a.pace.shown(n, moves);
            return;
        }
        self.a.g.still = self.due > 0.0;
        self.a.large = unsafe { IsZoomed(self.h).as_bool() };
        let t = self.moment();
        let t0 = self.t();
        let next = self.a.frame(t);
        self.last.1 = next <= 0.0;
        if self.quiet {
            let n = self.t();
            if self.beat.0 > 0.0 {
                let gap = ((n - self.beat.0) * 1000.0) as f32;
                if gap > 40.0 {
                    println!(
                        "  slow: {gap:.0} ms at {n:.2} s, {:.0} of them for the picture itself, in {} {}",
                        (n - t0) * 1000.0,
                        self.a.top_view().map_or("home", |v| v.name()),
                        self.a.showing()
                    );
                }
                self.beat.1.push(gap);
            }
            self.beat.0 = if next <= 0.0 { n } else { 0.0 };
        }
        self.can = false;
        self.pad.reading(!self.a.typing.up && self.a.top_view().is_some_and(|v| matches!(v.name(), "note" | "paper")));
        self.pad.typing(self.a.typing.up);
        self.pad.flying(!self.a.typing.up && !self.a.ring_open() && self.a.top_view().is_some_and(|v| v.flies()));
        let t1 = self.t();
        if let Err(e) = self.a.g.show() {
            return self.lost(e);
        }
        #[cfg(feature = "measure")]
        crate::shot::shown();
        #[cfg(feature = "measure")]
        if std::env::var("BB_FLUSH").is_ok() {
            let from = Instant::now();
            let _ = self.a.g.flush();
            crate::shot::READY.with_borrow_mut(|l| l.push(from.elapsed().as_secs_f32() * 1000.0));
        }
        let n = self.t();
        self.note_late(t0, t1, n, next <= 0.0);
        self.a.pace.shown(n, next <= 0.0);
        self.due = if next <= 0.0 {
            self.still = (t, false, false);
            0.0
        } else {
            t + next.min(2.0)
        };
        self.pressed = 0.0;
        if SEEN.with(|s| !s.line.borrow().is_empty()) {
            self.due = 0.0;
        }
        let strip = self.a.strip();
        let spots: Vec<R> = self.a.ui.spots.iter().filter(|s| s.r.y < strip && s.r.x > -50.0).map(|s| s.r).collect();
        let grab = self.a.in_front && self.a.top_view().is_some_and(|v| v.grabs());
        let at = self.a.ui.mouse_once();
        let want = if self.a.no_mouse || grab {
            None
        } else if self.a.text_under && !spots.iter().any(|s| s.has(at.0, at.1)) {
            Some(IDC_IBEAM)
        } else if self.a.ui.under(at.0, at.1).is_some_and(|s| s.act.some()) {
            Some(IDC_HAND)
        } else {
            Some(IDC_ARROW)
        };
        SEEN.with(|s| {
            *s.bar.borrow_mut() = (strip, spots);
            if s.grab.replace(grab) != grab && grab && unsafe { GetForegroundWindow() } == self.a.os.window {
                to_middle(self.a.os.window);
            }
            s.max.set(self.a.ui.spot(id("window max")).map(|s| s.r));
            if s.pointer.get().map(|p| p.0) != want.map(|p| p.0) {
                s.pointer.set(want);
                if s.inside.get() {
                    point(s);
                }
            }
        });
    }
    /// Only in tests: writes down what a late picture waited for.
    fn note_late(&mut self, t0: f64, t1: f64, now: f64, goes_on: bool) {
        if self.quiet && self.gave > 0.0 && now - self.gave > self.every.1 * 1.6 {
            self.late.push([now - self.gave, t0 - self.gave, t1 - t0, now - t1].map(|s| (s * 1000.0) as f32));
        }
        self.gave = if goes_on { now } else { 0.0 };
    }
    /// The graphics chip was taken away, for example by a new driver. Starting again is the safest way back.
    fn lost(&mut self, e: Error) {
        self.a.log.push(format!("the graphics chip is gone: {e}"));
        if self.end {
            return;
        }
        self.finish();
        self.end = true;
        if self.after && win::since_start() < 10_000.0 {
            win::note_problem(&self.a.data, &format!("The graphics chip is gone: {e}"));
            if !self.quiet {
                win::say_box("The graphics chip doesn't answer, so Bowerbird can't show anything right now. Try again in a moment.");
            }
        } else {
            win::start_again(false);
        }
    }
    fn full(&mut self, on: bool) {
        unsafe {
            if on == self.a.filled {
                return;
            }
            self.a.filled = on;
            SEEN.with(|s| s.full.set(on));
            if on {
                self.before = fill_screen(self.h);
            } else {
                SetWindowLongPtrW(self.h, GWL_STYLE, (WS_OVERLAPPEDWINDOW | WS_VISIBLE | WS_CLIPCHILDREN).0 as isize);
                let _ = SetWindowPlacement(self.h, &self.before);
                let _ =
                    SetWindowPos(self.h, None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
            }
        }
    }
    /// Saves everything, also where the window is.
    fn finish(&mut self) {
        crate::queue::halt();
        self.finish_but(false);
    }
    /// The same, and floating pages may go on.
    fn finish_but(&mut self, floats_stay: bool) {
        self.a.close_all();
        self.a.settle();
        self.a.save_sounds();
        let _ = self.a.practise.learned.save();
        if floats_stay {
            self.a.web.stop_docked();
        } else {
            self.a.web.stop_all();
        }
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        if self.a.filled {
            p = self.before;
        } else {
            unsafe {
                let _ = GetWindowPlacement(self.h, &mut p);
            }
        }
        let r = p.rcNormalPosition;
        if !self.quiet {
            self.a.s.place = Some([r.left, r.top, r.right - r.left, r.bottom - r.top]);
            self.a.s.large = p.showCmd == SW_SHOWMAXIMIZED.0 as u32 || p.flags.0 & WPF_RESTORETOMAXIMIZED.0 != 0;
            self.a.s.dirty = true;
        }
        if let Err(e) = self.a.s.save() {
            self.a.log.push(format!("settings: {e}"));
        }
        crate::later::settle(None);
    }
    fn hotkey(&mut self) {
        for n in [1, 2, 3, 4] {
            self.key_from_anywhere(n);
        }
    }
    fn key_from_anywhere(&mut self, n: i32) {
        unsafe {
            let _ = UnregisterHotKey(Some(self.h), n);
            let k = match n {
                1 => &self.a.s.hotkey,
                2 => &self.a.s.quick_key,
                3 => &self.a.s.snip_key,
                _ => &self.a.s.ontop_key,
            }
            .clone();
            if k.is_empty() {
                return;
            }
            let mut m = MOD_NOREPEAT;
            let mut vk = 0;
            for x in k.split('+') {
                match x {
                    "Ctrl" => m |= MOD_CONTROL,
                    "Alt" => m |= MOD_ALT,
                    "Shift" => m |= MOD_SHIFT,
                    "Space" => vk = VK_SPACE.0 as u32,
                    "Up" => vk = VK_UP.0 as u32,
                    x if x.len() == 1 => vk = x.as_bytes()[0] as u32,
                    x => vk = x.trim_start_matches('F').parse::<u32>().map_or(0, |n| 0x6f + n),
                }
            }
            if RegisterHotKey(Some(self.h), n, m, vk).is_err() {
                match n {
                    1 => self.a.s.hotkey.clear(),
                    2 => self.a.s.quick_key.clear(),
                    3 => self.a.s.snip_key.clear(),
                    _ => self.a.s.ontop_key.clear(),
                }
                self.a.s.dirty = true;
                self.a.toasts.problem(format!("{} is used by another program. Choose a different one.", k.replace('+', " + ")));
            }
        }
    }
    /// Finds games and programs without holding anything up.
    fn look(&self) {
        let (send, door) = (self.games.0.clone(), Door(self.h.0 as isize));
        std::thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            }
            let _ = send.send(things::look());
            door.knock(FOUND);
        });
    }
}

/// Lets the window fill its whole screen, without a frame. Returns where it was.
unsafe fn fill_screen(h: HWND) -> WINDOWPLACEMENT {
    unsafe {
        let mut before = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let _ = GetWindowPlacement(h, &mut before);
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i);
        let r = i.rcMonitor;
        SetWindowLongPtrW(h, GWL_STYLE, (WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN).0 as isize);
        let _ = SetWindowPos(h, Some(HWND_TOP), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOOWNERZORDER | SWP_FRAMECHANGED);
        before
    }
}

/// Tells the window when something in the folder changes. What programs keep in hidden folders doesn't count.
fn watch(root: PathBuf, door: Door) {
    std::thread::spawn(move || unsafe {
        let mut away = !root.is_dir();
        loop {
            if let Ok(dir) = CreateFileW(
                &HSTRING::from(root.as_os_str()),
                FILE_LIST_DIRECTORY.0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                None,
            ) {
                if std::mem::replace(&mut away, false) {
                    door.knock(FILES);
                }
                let mut b = vec![0u32; 16384];
                let mut n = 0u32;
                while ReadDirectoryChangesW(
                    dir,
                    b.as_mut_ptr() as _,
                    65536,
                    true,
                    FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE,
                    Some(&mut n),
                    None,
                    None,
                )
                .is_ok()
                {
                    let mut at = b.as_ptr() as *const u8;
                    let mut real = n == 0;
                    while n > 0 {
                        let i = &*(at as *const FILE_NOTIFY_INFORMATION);
                        let name = std::slice::from_raw_parts(i.FileName.as_ptr(), i.FileNameLength as usize / 2);
                        if name.first() != Some(&(b'.' as u16)) {
                            real = true;
                        }
                        if i.NextEntryOffset == 0 {
                            break;
                        }
                        at = at.add(i.NextEntryOffset as usize);
                    }
                    if real {
                        door.knock(FILES);
                    }
                }
                let _ = CloseHandle(dir);
            }
            if !root.is_dir() && !std::mem::replace(&mut away, true) {
                door.knock(FILES);
            }
            std::thread::sleep(std::time::Duration::from_secs(3)); // the folder may come back, for example a drive
        }
    });
}

/// The light of the opening, drawn by the processor in half the detail, for the moment before the graphics chip is awake.
struct Light {
    w: i32,
    h: i32,
    full: (i32, i32),
    far: Vec<u16>,
}
impl Light {
    fn new(w: i32, h: i32) -> Light {
        let full = (w, h);
        let (w, h) = ((w / 2).max(1), (h / 2).max(1));
        let mut far = Vec::with_capacity((w * h) as usize);
        let mut q = 0x2545f491u32;
        for y in 0..h {
            let b = ((y as f32 + 0.5) / h as f32 - 0.58) / 0.7;
            let b = b * b;
            for x in 0..w {
                let a = ((x as f32 + 0.5) / w as f32 - 0.5) / 0.9;
                q ^= q << 13;
                q ^= q >> 17;
                q ^= q << 5;
                far.push(((a * a + b).sqrt() * 1000.0 + (q >> 24) as f32 / 24.0).min(1023.0) as u16);
            }
        } // a little uneven, so no steps show
        Light { w, h, full, far }
    }
    unsafe fn show(&self, to: HWND, k: f32) {
        unsafe {
            let look: Vec<u32> = (0..1024)
                .map(|i| {
                    let c = crate::show::glow_at(i as f32 / 1000.0);
                    let v = |i: usize| ((NIGHT[i] + (c[i] - NIGHT[i]) * k) * 255.0 + 0.5) as u32;
                    v(0) << 16 | v(1) << 8 | v(2)
                })
                .collect();
            let px: Vec<u32> = self.far.iter().map(|f| look[*f as usize]).collect();
            let i = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: 40,
                    biWidth: self.w,
                    biHeight: -self.h,
                    biPlanes: 1,
                    biBitCount: 32,
                    ..Default::default()
                },
                ..Default::default()
            };
            let dc = GetDC(Some(to));
            SetStretchBltMode(dc, COLORONCOLOR);
            StretchDIBits(dc, 0, 0, self.full.0, self.full.1, 0, 0, self.w, self.h, Some(px.as_ptr() as _), &i, DIB_RGB_COLORS, SRCCOPY);
            ReleaseDC(Some(to), dc);
        }
    }
}

/// The vault you used last in Obsidian.
fn obsidian_vault() -> Option<PathBuf> {
    let b = std::fs::read(win::env_path("APPDATA", "obsidian/obsidian.json")).ok()?;
    let j: serde_json::Value = serde_json::from_slice(&b).ok()?;
    j["vaults"]
        .as_object()?
        .values()
        .filter(|v| v["path"].as_str().is_some_and(|p| Path::new(p).is_dir()))
        .max_by_key(|v| (v["open"].as_bool().unwrap_or(false), v["ts"].as_i64().unwrap_or(0)))
        .and_then(|v| v["path"].as_str())
        .map(PathBuf::from)
}

pub struct Start {
    pub vault: String,
    pub data: PathBuf,
    /// For tests: never on the screen, never in front, and silent.
    pub quiet: bool,
    pub size: Option<(i32, i32)>,
    /// For tests: on the main screen, but Windows keeps it invisible.
    pub hidden: bool,
    /// For tests: which graphics chip.
    pub strong: Option<bool>,
    pub after: Option<u32>,
    /// It broke before and started again by itself.
    pub broke: bool,
    pub files: Vec<String>,
    /// For tests: what to do, and when to stop.
    pub script: String,
}
pub fn run(o: Start) -> Result<()> {
    unsafe {
        if std::env::var_os("LET_IN").is_none() {
            win::keep_out();
        }
        let mut marks: Vec<(&str, f64)> = vec![];
        let mut mark = |n: &'static str| marks.push((n, win::since_start()));
        mark("main");
        #[cfg(any(debug_assertions, feature = "measure"))]
        let mut early = std::env::var_os("SAMPLE_START").map(|_| crate::sampler::Sampler::start());
        if let Some(p) = o.after
            && let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, p)
        {
            WaitForSingleObject(p, 6000);
            let _ = CloseHandle(p);
        }
        // Only one at a time. A second start brings the first one to the front.
        let class = if o.quiet { w!("BowerbirdTest") } else { w!("BowerbirdApp") };
        if !o.quiet {
            let one = CreateMutexW(None, true, w!("Local\\BowerbirdApp"))?;
            let there = GetLastError() == ERROR_ALREADY_EXISTS;
            for _ in 0..if there { 60 } else { 0 } {
                if let Ok(h) = FindWindowW(class, None) {
                    let mut p = 0;
                    GetWindowThreadProcessId(h, Some(&mut p));
                    let _ = AllowSetForegroundWindow(p);
                    let t = o.files.join("\n");
                    let d = COPYDATASTRUCT { dwData: 1, cbData: t.len() as u32, lpData: t.as_ptr() as _ };
                    SendMessageTimeoutW(h, WM_COPYDATA, WPARAM(0), LPARAM(&d as *const _ as isize), SMTO_ABORTIFHUNG, 3000, None);
                    return Ok(());
                }
                let w = WaitForSingleObject(one, 50);
                if w == WAIT_OBJECT_0 || w == WAIT_ABANDONED {
                    break;
                } // it's still starting, or it was just closing
            }
            win::guard(o.data.clone());
        } else if std::fs::read_to_string(&o.script).is_ok_and(|s| s.contains("break")) {
            win::guard(o.data.clone());
        }
        let clock = Instant::now();
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // What dragging files in and choosing folders needs takes Windows 40 ms to get ready, more than all the rest before the window.
        // Another thread wakes it, and this one joins in once the window is there.
        let (ole_mine, ole_first) = std::sync::mpsc::channel::<()>();
        std::thread::spawn(move || {
            let _ = OleInitialize(None);
            let _ = ole_first.recv();
            OleUninitialize();
        });
        let me: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(Some(me), PCWSTR(1 as _)).unwrap_or_default();
        let night_brush = CreateSolidBrush(COLORREF(0x00120a06));
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: me,
            hIcon: icon,
            hIconSm: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: night_brush,
            lpszClassName: class,
            ..Default::default()
        });
        mark("class");
        let mut store = Store::load(&o.data);
        mark("settings");
        let mut os = Os { real: !o.quiet, ..Default::default() };
        let mut vault = if !o.vault.is_empty() { PathBuf::from(&o.vault) } else { PathBuf::from(&store.vault) };
        if vault.as_os_str().is_empty() {
            vault = match obsidian_vault() {
                Some(v) => v,
                None => match {
                    OleInitialize(None)?;
                    os.choose("Where are your notes?", true, &[], false, None).pop()
                } {
                    Some(v) => v.into(),
                    None => return Ok(()),
                },
            };
        }
        // Your notes are read meanwhile, and the speakers get ready.
        if vault.is_dir() {
            store.move_in(&vault);
        }
        // On a stick the notes lie beside the program, wherever the stick is plugged in.
        if o.vault.is_empty() && vault.is_relative() {
            vault = o.data.parent().map(|p| p.join(&vault)).unwrap_or(vault);
        } else {
            store.vault = vault.to_string_lossy().into();
        }
        let notes = {
            let (v, s, h) = (vault.clone(), store.sections.clone(), o.data.join("history"));
            std::thread::spawn(move || Vault::load(&v, s, h))
        };
        mark("notes begun");
        let mut audio = Audio::new(!o.quiet);
        mark("speakers");
        (audio.on, audio.volume) = (store.sound, store.volume);
        audio.ready();
        if store.sound
            && store.start_sound
            && let Some(x) = crate::studio::opening(&o.data, &vault)
        {
            audio.put(crate::studio::bench::COUNT - 1, Some(x));
        }
        std::thread::spawn(warm_fonts);

        let (ex, style) = if o.quiet {
            (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, WS_POPUP | WS_CLIPCHILDREN)
        } else {
            (WINDOW_EX_STYLE(0), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN)
        };
        let h = CreateWindowExW(
            ex,
            class,
            w!("Bowerbird"),
            style,
            if o.quiet { -30000 } else { CW_USEDEFAULT },
            if o.quiet { -30000 } else { CW_USEDEFAULT },
            o.size.map_or(CW_USEDEFAULT, |s| s.0),
            o.size.map_or(CW_USEDEFAULT, |s| s.1),
            None,
            None,
            Some(me),
            None,
        )?;
        let yes = BOOL(1);
        let _ = DwmSetWindowAttribute(h, DWMWA_USE_IMMERSIVE_DARK_MODE, &yes as *const _ as _, 4);
        let edge = COLORREF(0x00302620);
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &edge as *const _ as _, 4);
        if !o.quiet {
            // Where it was last time, if that's still on a screen. Otherwise three quarters of the screen the pointer is on.
            let place = store
                .place
                .map(|p| RECT { left: p[0], top: p[1], right: p[0] + p[2].max(560), bottom: p[1] + p[3].max(420) })
                .filter(|r| !MonitorFromRect(r, MONITOR_DEFAULTTONULL).is_invalid());
            let r = place.unwrap_or_else(|| {
                let mut p = POINT::default();
                let _ = GetCursorPos(&mut p);
                let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut i);
                let k = i.rcWork;
                let (w, t) = ((k.right - k.left) * 3 / 4, (k.bottom - k.top) * 4 / 5);
                let (x, y) = (k.left + (k.right - k.left - w) / 2, k.top + (k.bottom - k.top - t) / 2);
                RECT { left: x, top: y, right: x + w, bottom: y + t }
            });
            let _ = SetWindowPlacement(
                h,
                &WINDOWPLACEMENT {
                    length: size_of::<WINDOWPLACEMENT>() as u32,
                    showCmd: SW_HIDE.0 as u32,
                    rcNormalPosition: r,
                    ..Default::default()
                },
            );
            let _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &yes as *const _ as _, 4);
            let _ = ShowWindow(h, if store.large { SW_SHOWMAXIMIZED } else { SW_SHOW });
        } else {
            if o.hidden {
                let _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &yes as *const _ as _, 4);
                let (w, t) = o.size.unwrap_or((1600, 900));
                for _ in 0..2 {
                    let _ = SetWindowPos(h, None, 0, 0, w, t, SWP_NOZORDER | SWP_NOACTIVATE);
                }
            }
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
        let door = Door(h.0 as isize);
        os.window = h;
        // The window is there at once, with its sound. The graphics chip takes longer to wake than everything else together, so another
        // thread does that, and until then the light rises without it.
        let full = store.full && !o.quiet;
        let mut before = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let _ = GetWindowPlacement(h, &mut before);
        if full {
            SEEN.with(|s| s.full.set(true));
            before = fill_screen(h);
        }
        if !o.quiet {
            let _ = UpdateWindow(h);
            let no = BOOL(0);
            let _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &no as *const _ as _, 4);
            let _ = SetForegroundWindow(h);
        }
        let screen = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize;
        let strong = o.strong.unwrap_or_else(win::plugged_in);
        let begun = clock.elapsed().as_secs_f64();
        let again = o.after.is_some();
        // It started itself, so without the opening.
        if store.start_sound && !again {
            audio.ask(crate::sounds::Sound::Start);
            audio.flush(begun);
        }
        mark("window shown");
        #[cfg(any(debug_assertions, feature = "measure"))]
        if std::env::var("SAMPLE_START").is_ok_and(|v| v == "window")
            && let Some(e) = early.take()
        {
            e.end();
        }
        let chip = std::thread::spawn(move || {
            #[cfg(any(debug_assertions, feature = "measure"))]
            let e = (std::env::var("SAMPLE_START").is_ok_and(|v| v == "chip")).then(crate::sampler::Sampler::start);
            let a = Awake::wake(Some(screen), strong);
            #[cfg(any(debug_assertions, feature = "measure"))]
            if let Some(e) = e {
                e.end();
            }
            a
        });
        let mut c = RECT::default();
        GetClientRect(h, &mut c)?;
        let lit = (store.intro && !os.calm() && !again).then(|| {
            let l = Light::new(c.right, c.bottom);
            let start = clock.elapsed().as_secs_f64();
            mark("light");
            while !chip.is_finished() {
                l.show(h, crate::show::lit(clock.elapsed().as_secs_f64() - start));
                let _ = DwmFlush();
            }
            start
        });
        let gone = |_| Error::new(E_FAIL, "a part of the start failed");
        let mut g = Gfx::new(chip.join().map_err(gone)??)?;
        mark("chip");
        OleInitialize(None)?;
        drop(ole_mine);
        mark("dragging");
        #[cfg(any(debug_assertions, feature = "measure"))]
        if std::env::var("SAMPLE_START").is_ok_and(|v| v == "draw") {
            early = Some(crate::sampler::Sampler::start());
        }
        let notes = notes.join().map_err(gone)?;
        GetClientRect(h, &mut c)?;
        g.on_window(h, c.right as u32, c.bottom as u32)?;
        mark("swap chain");
        let wake = Arc::new(move || {
            if !WAITING.swap(true, Ordering::Relaxed) {
                door.knock(WAKE);
            }
        });
        let w2 = wake.clone();
        let mut a = App::new(g, notes, store, audio, &o.data, move || w2(), os, o.quiet);
        mark("app");
        a.dpi = GetDpiForWindow(h) as f32 / 96.0;
        a.framed = true;
        a.g.log = o.quiet;
        a.ui.calm = a.os.calm();
        a.filled = full;
        let today = iso(a.now);
        if a.s.last_day != today {
            a.s.last_day = today;
            a.s.add("days");
        }
        crate::couch::load(&a.data);
        a.own_games();
        if a.os.real {
            crate::whereami::watch(a.wake.clone());
        }
        let (say, pads) = mpsc::channel();
        let pad = Pad::new(move |s| {
            let _ = say.send(s);
            door.knock(PAD);
        });
        let mut run = Box::new(Run {
            pad,
            pads,
            keyed: (Key::Up, -9.0),
            padded: (Key::Up, -9.0),
            a,
            h,
            clock,
            due: 0.0,
            can: false,
            shown: true,
            swallow: true,
            files_at: 0.0,
            save_at: 0.0,
            unsaved: f64::MIN,
            load: Load::default(),
            before,
            games: mpsc::channel(),
            quiet: o.quiet,
            end: false,
            still: (0.0, false, false),
            behind: 1e9,
            beat: (0.0, vec![]),
            steps: vec![],
            late: vec![],
            gave: 0.0,
            every: (1.0 / 60.0, 1.0 / 60.0),
            last: (0.0, false),
            screen: (0, -9.0),
            pressed: 0.0,
            after: o.after.is_some(),
            small: vec![],
            carry: None,
            sizing_float: None,
            slide: None,
            before_bar: HWND::default(),
            resting: false,
            power_at: -99.0,
        });
        run.measure();
        let raw: *mut Run = &mut *run;
        run.a.renew_own();
        run.a.read_progress();
        mark("tiles");
        if o.quiet && !crate::shot::on_home(&o.script) {
            run.a.go_to(crate::cross::TODAY, "welcome");
        }
        run.work();
        let t = run.t();
        run.a.start_up(t, (!again).then_some(begun));
        run.a.intro_seen = lit;
        WaitForSingleObject(run.a.g.ready, 100);
        mark("waited");
        run.frame();
        mark("first picture");
        run.a.began(win::since_start());
        #[cfg(any(debug_assertions, feature = "measure"))]
        if let Some(s) = early {
            s.end();
        }
        // What nobody misses in the first moment.
        run.look();
        watch(vault, door);
        if !o.quiet {
            run.hotkey();
        }
        let target: IDropTarget =
            Target { h, good: Cell::new(false), help: CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).ok() }.into();
        let _ = RegisterDragDrop(h, &target);
        if !o.quiet {
            let _ = windows::Win32::System::DataExchange::AddClipboardFormatListener(h);
        }
        mark("the rest");
        if o.quiet {
            println!("first picture after {:.0} ms", run.t() * 1000.0);
            println!("  {}", run.a.v.read_said());
            let mut b = 0.0;
            println!(
                "  start: {}",
                marks
                    .iter()
                    .map(|m| {
                        let d = m.1 - b;
                        b = m.1;
                        format!("{} {d:.0}", m.0)
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        if !o.files.is_empty() {
            tell(Got::Again(o.files.clone()));
        }
        if (*raw).a.v.gone {
            (*raw).a.notes_gone();
        }
        if o.broke {
            (*raw).a.toasts.with(
                "triangle-alert",
                "Something went wrong, so the app started again. Press here for the details.",
                act(|a| {
                    let f = a.data.join("problem.txt");
                    a.os.reveal(&f);
                }),
            );
        }
        let mut script = crate::shot::Script::new(&o.script);

        SEEN.with(|s| s.run.set(raw));
        let _ = run_away(run);
        let tick =
            CreateWaitableTimerExW(None, PCWSTR::null(), CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, TIMER_ALL_ACCESS.0).unwrap_or_default();
        let r = raw;
        loop {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            SEEN.with(|s| s.busy.set(true));
            let r = &mut *r;
            r.work();
            if script.on() {
                if script.step(&mut r.a, r.clock.elapsed().as_secs_f64()) {
                    r.due = 0.0;
                }
                if script.over() {
                    let mut l = std::mem::take(&mut r.beat.1);
                    if l.len() > 20 {
                        l.sort_by(f32::total_cmp);
                        let of = |p: f32| l[((l.len() - 1) as f32 * p) as usize];
                        println!(
                            "  a picture every {:.1} ms while something moves ({} of them), 95% within {:.1}, 99% within {:.1}, worst {:.1}",
                            of(0.5),
                            l.len(),
                            of(0.95),
                            of(0.99),
                            of(1.0)
                        );
                        let mut s = std::mem::take(&mut r.steps);
                        s.sort_by(f32::total_cmp);
                        let of = |p: f32| s[((s.len() - 1) as f32 * p) as usize];
                        println!(
                            "  drawn for moments {:.2} ms apart: the middle 90% between {:.2} and {:.2}; the screen shows one every {:.2} ms",
                            of(0.5),
                            of(0.05),
                            of(0.95),
                            r.every.1 * 1000.0
                        );
                        let late = std::mem::take(&mut r.late);
                        let by = |f: &dyn Fn(&[f32; 4]) -> bool| late.iter().filter(|l| f(l)).count();
                        println!(
                            "  {} came late: {} because drawing took long, {} because handing them over did, {} only waited for the screen",
                            late.len(),
                            by(&|l| l[2] > 4.0),
                            by(&|l| l[2] <= 4.0 && l[3] > 4.0),
                            by(&|l| l[2] <= 4.0 && l[3] <= 4.0)
                        );
                        for l in late.iter().filter(|l| l[0] < 60.0).take(14) {
                            println!("    {:.1} ms: waited {:.1}, drew {:.1}, handed over {:.1}", l[0], l[1], l[2], l[3]);
                        }
                    }
                    r.finish();
                    r.end = true;
                }
            }
            let t = r.t();
            let due = t >= r.due.min(r.a.drift_at).min(r.a.film_at) && r.shown;
            if due && r.can && !r.end {
                r.frame();
            }
            let slides = if r.end {
                false
            } else {
                r.panes();
                r.slides()
            };
            let (due, can, shown, end) = (r.due.min(r.a.drift_at).min(r.a.film_at), r.can, r.shown, r.end);
            let ready = r.a.g.ready;
            SEEN.with(|s| s.busy.set(false));
            if end {
                let _ = RevokeDragDrop(h);
                SEEN.with(|s| s.run.set(std::ptr::null_mut()));
                let _ = DestroyWindow(h);
                drop(Box::from_raw(raw));
                return Ok(());
            }
            let t = clock.elapsed().as_secs_f64();
            // Waits for whatever comes first: something you do, a screen that's ready for the next picture, or the time for it.
            let far = if script.on() { script.rests(t) } else { 2.0 };
            let r = &mut *raw;
            let mut waits = vec![];
            let mut whose = vec![];
            let mut until: f64 = far;
            let mut now = false;
            if shown {
                if t < due {
                    until = until.min(due - t);
                } else if can {
                    now = true;
                } else {
                    waits.push(ready);
                    whose.push(None);
                }
            } else if let Some(x) = r.a.s.alarms.first() {
                until = until.min((x.at - r.a.now) as f64).max(0.05);
            }
            for (i, s) in r.small.iter().enumerate() {
                let Some(p) = r.a.pane_at(s.0).map(|i| &r.a.panes[i]) else {
                    now = true;
                    continue;
                };
                if p.window != s.1.0 as isize {
                    now = true;
                } else if p.hidden {
                } else if t < p.due {
                    until = until.min(p.due - t);
                } else if s.2 {
                    now = true;
                } else {
                    waits.push(p.ready());
                    whose.push(Some(i));
                }
            }
            if r.a.panes.iter().any(|p| p.window == 0) {
                now = true;
            }
            if slides || waits.is_empty() && until < 0.016 {
                // Without this clock Windows only wakes up every 16 ms.
                let soon = if slides { -30_000i64 } else { -((until * 1e7) as i64).max(1) };
                let _ = SetWaitableTimer(tick, &soon, 0, None, None, false);
                waits.push(tick);
                whose.push(Some(usize::MAX));
            }
            if now {
                continue;
            }
            if !waits.is_empty() {
                until = until.min(0.25);
            }
            let n = waits.len() as u32;
            let w = MsgWaitForMultipleObjectsEx(
                if waits.is_empty() { None } else { Some(&waits) },
                (until * 1000.0).ceil() as u32,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
            // Nothing for a quarter of a second: then it tries without the screen having said so.
            for (i, x) in whose.into_iter().enumerate() {
                if w.0 == i as u32 || w == WAIT_TIMEOUT && n > 0 && until >= 0.25 {
                    match x {
                        None => r.can = true,
                        Some(k) => {
                            if let Some(s) = r.small.get_mut(k) {
                                s.2 = true;
                            }
                        }
                    }
                }
            }
        }
    }
}
/// From here on the window owns it.
fn run_away(b: Box<Run>) -> usize {
    Box::into_raw(b) as usize
}

/* ---------- What the app shows of the window ---------- */

impl App {
    /// How far down from the top you can drag the window, where there's no button.
    pub fn strip(&self) -> f32 {
        if self.text_under {
            return 0.0;
        }
        match self.top_view().map(|v| v.name()) {
            Some("note" | "paper") => 46.0 * self.dpi,
            Some("web") => self.web_bar(),
            Some("editor" | "picture" | "crop") => 14.0 * self.dpi,
            _ => self.top_y() + self.m(34.0, 44.0),
        }
    }
    /// Back from a game: the picture that filled the screen goes back to its tile.
    pub fn come_back(&mut self) {
        if self.top_view().is_none_or(|v| v.name() != "web") {
            self.menu_back();
        }
    }
    /// Minimise, maximise and close. They're only there while you use the mouse.
    pub fn draw_window_buttons(&mut self) {
        let show = self.ui.ease(id("window buttons"), if !self.framed || self.filled || self.no_mouse { 0.0 } else { 1.0 }, 0.2);
        if show < 0.01 {
            return;
        }
        let d = self.dpi;
        let (bw, bh) = (46.0 * d, 32.0 * d);
        self.ui.layer = self.ui.top;
        self.ui.row = 0;
        self.ui.seen = None;
        self.g.save();
        self.g.fade(show);
        let x = self.g.w - bw * 3.0;
        let ids = WINDOW_BUTTONS;
        let hot = ids.iter().position(|n| self.ui.hot(id(*n)));
        for (i, (icon, ask)) in
            [("minus", "small"), (if self.large { "copy" } else { "square" }, "max"), ("x", "close")].into_iter().enumerate()
        {
            let key = id(ids[i]);
            let b = r(x + bw * i as f32, 0.0, bw, bh);
            let k = self.ui.ease(key ^ 3, (hot == Some(i)) as u8 as f32, 0.12);
            self.g.fill(b, if i == 2 { rgba(196, 43, 28, k) } else { white(0.14 * k) });
            let s = if i == 2 { 16.0 } else { 13.0 } * d;
            self.g.icon(icon, b.cx() - s / 2.0, b.cy() - s / 2.0, s, 1.7, white(0.92));
            self.ui.put(&self.g, key, b, act(move |a| a.asks.push(ask))).mouse_only = true;
        }
        self.g.restore();
    }
    /// Something is being dragged over the window.
    pub fn draw_over(&mut self) {
        let k = self.ui.ease(id("over"), self.over as u8 as f32, 0.18);
        if k < 0.01 {
            return;
        }
        let (w, h, u) = (self.g.w, self.g.h, self.px());
        self.g.save();
        self.g.fade(k);
        self.g.fill(r(0.0, 0.0, w, h), night(0.66));
        let b = r(22.0 * u, 22.0 * u, w - 44.0 * u, h - 44.0 * u).zoomed(1.01 - 0.01 * k);
        self.g.frame(b, 22.0 * u, 2.0 * u, white(0.5));
        let note = self.here().filter(|_| !self.views.is_empty());
        let (title, line) = match &note {
            Some(p) => ("Drop it here".to_string(), format!("Pictures go into {}. Anything else becomes a tile.", crate::vault::stem(p))),
            None => {
                ("Drop it to make a tile".to_string(), "A website, folder, program, game or file. Text becomes a quick note.".to_string())
            }
        };
        let s = 46.0 * u;
        self.g.icon("download", w / 2.0 - s / 2.0, h / 2.0 - 84.0 * u, s, 1.8, white(1.0));
        let t = self.g.text(&title, 0.0, h / 2.0 - 18.0 * u, font(26.0 * u).weight(600).centre(), w, white(1.0));
        self.g.text(&line, w * 0.12, h / 2.0 - 12.0 * u + t.1, font(15.0 * u).centre().lines(2), w * 0.76, QUIET);
        self.g.restore();
    }
}
/// Whether the window you're using is one of the app's.
fn ours_in_front() -> bool {
    unsafe {
        let mut who = 0u32;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut who));
        who == std::process::id()
    }
}
