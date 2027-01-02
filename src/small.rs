//! The windows of the small panes: without a frame, always on top, and see-through wherever nothing is drawn. Also the little sign beside
//! the clock of Windows while the app rests.
use crate::{
    app::Event,
    panes::Which,
    ui::Press,
    window::{Got, down, inside, key_of, tell, words},
};
use std::cell::{Cell, RefCell};
use windows::Win32::{
    Foundation::*,
    Graphics::{Dwm::*, Gdi::*},
    System::LibraryLoader::GetModuleHandleW,
    UI::{Controls::WM_MOUSELEAVE, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};
use windows::core::*;

/// What the sign beside the clock sends.
pub const TRAY: u32 = WM_APP + 5;
const CLASS: PCWSTR = w!("BowerbirdSmall");
const KEY: WINDOW_LONG_PTR_INDEX = GWLP_USERDATA;

/// What the mouse pointer looks like over one.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pointer {
    Arrow,
    Hand,
    Text,
    /// Over an edge you can pull: left, top, right, bottom.
    Size([bool; 4]),
}
thread_local! {
    /// The pointer over each of them.
    static POINTER: RefCell<[PCWSTR; Which::ALL.len()]> = const { RefCell::new([IDC_ARROW; Which::ALL.len()]) };
    static INSIDE: Cell<u32> = const { Cell::new(0) };
    static HALF: Cell<u16> = const { Cell::new(0) };
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        let i = GetWindowLongPtrW(h, KEY);
        let Some(which) = usize::try_from(i - 1).ok().and_then(|i| Which::ALL.get(i).copied()) else { return DefWindowProcW(h, m, w, l) };
        let event = |e: Event| tell(Got::Pane(which, e));
        let at = |l: LPARAM| {
            let (x, y) = words(l);
            (x as f32, y as f32)
        };
        let bit = 1u32 << (i - 1);
        match m {
            WM_MOUSEACTIVATE if !which.takes_focus() => return LRESULT(MA_NOACTIVATE as isize),
            WM_NCHITTEST => return LRESULT(HTCLIENT as isize),
            WM_MOUSEMOVE => {
                if INSIDE.get() & bit == 0 {
                    INSIDE.set(INSIDE.get() | bit);
                    let mut t =
                        TRACKMOUSEEVENT { cbSize: size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut t);
                }
                let (x, y) = at(l);
                event(Event::Move(x, y));
            }
            WM_MOUSELEAVE => {
                INSIDE.set(INSIDE.get() & !bit);
                event(Event::Leave);
            }
            WM_LBUTTONDOWN => {
                SetCapture(h);
                let (x, y) = at(l);
                event(Event::Mods(down(VK_CONTROL), down(VK_SHIFT)));
                event(Event::Down(x, y));
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let (x, y) = at(l);
                event(Event::Release(x, y));
            }
            WM_RBUTTONUP => {
                let (x, y) = at(l);
                event(Event::Menu(x, y));
            }
            WM_MOUSEWHEEL => {
                let d = -((w.0 >> 16) as u16 as i16 as f32) / 120.0;
                let (x, y) = inside(h, l);
                event(Event::Move(x, y));
                event(Event::Mods(down(VK_CONTROL), down(VK_SHIFT)));
                event(Event::Wheel(0.0, d));
            }
            // Alt+F4 closes it, like any window.
            WM_SYSKEYDOWN if w.0 == VK_F4.0 as usize => tell(Got::PaneShut(which)),
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                let (ctrl, alt) = (down(VK_CONTROL), down(VK_MENU));
                if let Some(key) = key_of(w.0 as u32, (l.0 >> 16) as u32 & 0xff, ctrl, alt) {
                    let typed = ctrl && alt && matches!(key, crate::ui::Key::Char(c) if !c.is_ascii_alphabetic() || down(VK_RMENU));
                    if !typed {
                        event(Event::Key(Press { key, ctrl, shift: down(VK_SHIFT), alt, again: l.0 >> 30 & 1 == 1, pad: false }));
                    }
                }
            }
            WM_KEYUP | WM_SYSKEYUP => event(Event::Up),
            WM_CHAR => {
                let c = w.0 as u16;
                if (0xd800..0xdc00).contains(&c) {
                    HALF.set(c);
                } else {
                    let t = if (0xdc00..0xe000).contains(&c) {
                        String::from_utf16_lossy(&[HALF.get(), c])
                    } else {
                        String::from_utf16_lossy(&[c])
                    };
                    if t.chars().all(|c| !c.is_control()) {
                        event(Event::Text(t));
                    }
                }
            }
            WM_SYSCHAR => {}
            WM_SETCURSOR => {
                let p = POINTER.with(|p| p.borrow()[i as usize - 1]);
                SetCursor(LoadCursorW(None, p).ok());
                return LRESULT(1);
            }
            WM_ACTIVATE => tell(Got::PaneFront(which, w.0 & 0xffff != 0)),
            WM_ERASEBKGND => return LRESULT(1),
            WM_PAINT => {
                let _ = ValidateRect(Some(h), None);
            }
            WM_CLOSE => tell(Got::PaneFront(which, false)),
            // A screen was plugged in or out, or the taskbar went somewhere else.
            WM_DISPLAYCHANGE => tell(Got::Screens),
            WM_SETTINGCHANGE if w.0 == SPI_SETWORKAREA.0 as usize => tell(Got::Screens),
            _ => return DefWindowProcW(h, m, w, l),
        }
        LRESULT(0)
    }
}
/// Whether a window is one of the floating ones.
pub fn is_float(h: HWND) -> bool {
    unsafe {
        let mut name = [0u16; 32];
        let n = GetClassNameW(h, &mut name).max(0) as usize;
        if String::from_utf16_lossy(&name[..n]) != "BowerbirdSmall" {
            return false;
        }
        let i = GetWindowLongPtrW(h, KEY);
        usize::try_from(i - 1).ok().and_then(|i| Which::ALL.get(i)).is_some_and(|w| matches!(w, Which::Float(_)))
    }
}
/// Makes the window for a pane. quiet: a test, so nobody may see it. solid: a web page can lie on it. owner: it stays above that window;
/// none: above every program.
pub fn make(which: Which, at: [i32; 4], quiet: bool, solid: bool, owner: Option<HWND>) -> Result<HWND> {
    unsafe {
        static ONCE: std::sync::Once = std::sync::Once::new();
        let me: HINSTANCE = GetModuleHandleW(None)?.into();
        ONCE.call_once(|| {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(proc),
                hInstance: me,
                lpszClassName: CLASS,
                ..Default::default()
            });
        });
        let mut ex = WS_EX_TOOLWINDOW;
        if !solid {
            ex |= WS_EX_NOREDIRECTIONBITMAP;
        }
        if owner.is_none() {
            ex |= WS_EX_TOPMOST;
        }
        if !which.takes_focus() || quiet {
            ex |= WS_EX_NOACTIVATE;
        }
        let style = if solid { WS_POPUP | WS_CLIPCHILDREN } else { WS_POPUP };
        let (x, y) = if quiet { (-30000, -30000) } else { (at[0], at[1]) };
        let h = CreateWindowExW(ex, CLASS, w!("Bowerbird"), style, x, y, at[2], at[3], owner, None, Some(me), None)?;
        if quiet {
            let yes = BOOL(1);
            let _ = DwmSetWindowAttribute(h, DWMWA_CLOAK, &yes as *const _ as _, 4);
        }
        // Without rounded corners and a border of its own: the card in it has both. A solid one is the card itself.
        let round = if solid { 2u32 } else { 1u32 }; // DWMWCP_ROUND, DWMWCP_DONOTROUND
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, 4);
        if solid {
            let edge = COLORREF(0x00463b32);
            let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &edge as *const _ as _, 4);
        }
        SetWindowLongPtrW(h, KEY, Which::ALL.iter().position(|w| *w == which).unwrap() as isize + 1);
        Ok(h)
    }
}
/// Shows it. The quick bar also gets the keys.
pub fn show(h: HWND, which: Which, quiet: bool) {
    unsafe {
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        if which.has_keys() && !quiet {
            let _ = SetForegroundWindow(h);
        }
    }
}
/// Above every program, or only above its owner again.
pub fn keep_above(h: HWND, owner: HWND, on: bool) {
    unsafe {
        SetWindowLongPtrW(h, GWLP_HWNDPARENT, if on { 0 } else { owner.0 as isize });
        let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
        let _ = SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, flags);
    }
}
/// Above the other floating windows, with the keys.
pub fn raise(h: HWND, quiet: bool) {
    if quiet {
        return;
    }
    unsafe {
        let _ = SetWindowPos(h, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        let _ = SetForegroundWindow(h);
    }
}
pub fn hide(h: HWND) {
    unsafe {
        if IsWindowVisible(h).as_bool() {
            let _ = ShowWindow(h, SW_HIDE);
        }
    }
}
/// Lets clicks go through it, or not any more.
pub fn through(h: HWND, on: bool) {
    unsafe {
        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bits = (WS_EX_TRANSPARENT | WS_EX_LAYERED).0 as isize;
        let new = if on { ex | bits } else { ex & !(WS_EX_TRANSPARENT.0 as isize) };
        if new != ex {
            SetWindowLongPtrW(h, GWL_EXSTYLE, new);
            if on {
                let _ = SetLayeredWindowAttributes(h, COLORREF(0), 255, LWA_ALPHA);
            }
        }
    }
}
pub fn place(h: HWND, at: [i32; 4], quiet: bool) {
    unsafe {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | if quiet { SWP_NOMOVE } else { SET_WINDOW_POS_FLAGS(0) };
        let _ = SetWindowPos(h, None, at[0], at[1], at[2], at[3], flags);
    }
}
/// Only the top of the window is there, this high (0: all of it). The rest isn't seen and lets the mouse through.
pub fn trim(h: HWND, w: i32, high: i32) {
    unsafe {
        let region = (high > 0).then(|| CreateRectRgn(0, 0, w, high));
        let _ = SetWindowRgn(h, region, false);
    }
}
/// The pointer over a pane: a hand over a button, a line over text.
pub fn point(which: Which, over: Pointer) {
    let i = Which::ALL.iter().position(|w| *w == which).unwrap();
    let to = match over {
        Pointer::Hand => IDC_HAND,
        Pointer::Text => IDC_IBEAM,
        Pointer::Size([l, t, r, b]) => match (l || r, t || b) {
            (true, false) => IDC_SIZEWE,
            (false, true) => IDC_SIZENS,
            _ if l == t => IDC_SIZENWSE,
            _ => IDC_SIZENESW,
        },
        Pointer::Arrow => IDC_ARROW,
    };
    let new = POINTER.with(|p| std::mem::replace(&mut p.borrow_mut()[i], to).0 != to.0);
    if new && INSIDE.get() & (1 << i) != 0 {
        unsafe {
            SetCursor(LoadCursorW(None, to).ok());
        }
    }
}
/// Only somewhere else, as large as it was.
pub fn shift(h: HWND, x: i32, y: i32, quiet: bool) {
    if quiet {
        return;
    }
    unsafe {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_NOSIZE | SWP_NOREDRAW | SWP_NOCOPYBITS | SWP_NOSENDCHANGING;
        let _ = SetWindowPos(h, None, x, y, 0, 0, flags);
    }
}

/* ---------- The sign beside the clock ---------- */

fn sign(h: HWND) -> NOTIFYICONDATAW {
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(Some(me), PCWSTR(1 as _)).unwrap_or_default(),
            ..Default::default()
        };
        for (to, c) in d.szTip.iter_mut().zip("Bowerbird".encode_utf16()) {
            *to = c;
        }
        d
    }
}
pub fn sign_on(h: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &sign(h));
    }
}
pub fn sign_off(h: HWND) {
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &sign(h));
    }
}
/// The menu of the sign. Returns the number of what you chose, from 1 on.
pub fn sign_menu(h: HWND, l: &[&str]) -> usize {
    unsafe {
        let Ok(m) = CreatePopupMenu() else { return 0 };
        for (i, t) in l.iter().enumerate() {
            let _ = if t.is_empty() { AppendMenuW(m, MF_SEPARATOR, 0, None) } else { AppendMenuW(m, MF_STRING, i + 1, &HSTRING::from(*t)) };
        }
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        let _ = SetForegroundWindow(h); // or else it doesn't close when you click beside it
        let n = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, None, h, None);
        let _ = DestroyMenu(m);
        n.0 as usize
    }
}
