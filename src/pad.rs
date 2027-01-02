//! Controllers: PlayStation ones through Windows' raw input, Xbox ones through XInput. A thread of its own listens to them, and only while
//! the app is in front.
use crate::base::Within;
use crate::ui::{Key, Press};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicI32, AtomicIsize, AtomicU32, Ordering::Relaxed},
    },
    thread,
    time::Instant,
};
use windows::{
    Win32::{
        Devices::HumanInterfaceDevice::*,
        Foundation::*,
        Storage::FileSystem::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::{XboxController::*, *},
            WindowsAndMessaging::*,
        },
    },
    core::*,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    PlayStation,
    Xbox,
}
pub enum Says {
    Key(Kind, Press),
    /// Nothing is held any more.
    Up,
    /// A stick that scrolls, in steps of a mouse wheel.
    Roll(Kind, f32, f32),
    /// A stick is being held while you fly: where it points is in `grip`.
    Fly(Kind),
    /// How full its battery is, in percent, and whether it's charging.
    Power(u8, bool),
    /// Couch mode asks for Bowerbird, or for the on-screen keyboard.
    Home,
    Keyboard,
}

pub const LEFT: u32 = 1;
pub const RIGHT: u32 = 2;
pub const UP: u32 = 4;
pub const DOWN: u32 = 8;
pub const OK: u32 = 16;
pub const BACK: u32 = 32;
pub const TICK: u32 = 64;
pub const SEARCH: u32 = 128;
pub const L1: u32 = 256;
pub const R1: u32 = 512;
pub const L2: u32 = 1024;
pub const R2: u32 = 2048;
pub const RECENT: u32 = 4096;
pub const OPTIONS: u32 = 8192;
pub const CENTRE: u32 = 16384;
/// The left stick pressed in: the floating windows.
pub const FLOATS: u32 = 32768;
pub const L3: u32 = FLOATS;
const COUNT: usize = 16;
/// These go on while you hold them, and these do while you type.
const AGAIN: u32 = LEFT | RIGHT | UP | DOWN | L2 | R2;
const AGAIN_TYPING: u32 = LEFT | RIGHT | UP | DOWN | TICK;
/// The key that does the same as a button.
pub fn press(b: u32, again: bool) -> Press {
    let key = match b {
        LEFT => Key::Left,
        RIGHT => Key::Right,
        UP => Key::Up,
        DOWN => Key::Down,
        OK => Key::Enter,
        BACK => Key::Esc,
        TICK => Key::Char('x'),
        SEARCH => Key::Char('/'),
        L1 => Key::Char('q'),
        R1 => Key::Char('e'),
        L2 => Key::PageUp,
        R2 => Key::PageDown,
        RECENT => Key::Char('j'),
        OPTIONS => Key::Char('o'),
        FLOATS => Key::Char('`'),
        _ => Key::Char('c'),
    };
    Press { ctrl: b == RECENT || b == FLOATS, again, pad: true, ..Press::of(key) }
}

/// How the buttons and sticks are. Sticks go from -1 to 1, to the right and down.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Now {
    pub on: u32,
    pub left: (f32, f32),
    pub right: (f32, f32),
}

fn is_old(product: u16) -> bool {
    matches!(product, 0x05c4 | 0x09cc | 0x0ba0)
}
/// Reads what a PlayStation controller sends. With a cable, without one and the older one all put things in a different order.
pub fn read(product: u16, b: &[u8]) -> Option<Now> {
    let (sticks, buttons, triggers) = match (*b.first()?, is_old(product), b.len()) {
        (0x01, false, 64) => (1, 8, 5),
        (0x01, ..) => (1, 5, 8),
        (0x31, false, _) => (2, 9, 6),
        (0x11, true, _) => (3, 7, 10),
        _ => return None,
    };
    if b.len() < (buttons + 3).max(triggers + 2) {
        return None;
    }
    let axis = |i: usize| ((b[i] as f32 - 127.5) / 127.5).within(-1.0, 1.0);
    let (one, two, three) = (b[buttons], b[buttons + 1], b[buttons + 2]);
    let mut on = match one & 15 {
        0 => UP,
        1 => UP | RIGHT,
        2 => RIGHT,
        3 => RIGHT | DOWN,
        4 => DOWN,
        5 => DOWN | LEFT,
        6 => LEFT,
        7 => LEFT | UP,
        _ => 0,
    };
    for (byte, bit, what) in [
        (one, 0x10, TICK),
        (one, 0x20, OK),
        (one, 0x40, BACK),
        (one, 0x80, SEARCH),
        (two, 1, L1),
        (two, 2, R1),
        (two, 0x10, RECENT),
        (two, 0x20, OPTIONS),
        (two, 0x40, FLOATS),
        (two, 0x80, CENTRE),
        (three, 1, CENTRE),
        (three, 2, CENTRE),
    ] {
        if byte & bit != 0 {
            on |= what;
        }
    }
    if b[triggers] > 90 {
        on |= L2;
    }
    if b[triggers + 1] > 90 {
        on |= R2;
    }
    Some(Now { on, left: (axis(sticks), axis(sticks + 1)), right: (axis(sticks + 2), axis(sticks + 3)) })
}
/// How full a PlayStation controller's battery is, and whether it's charging.
pub fn power(product: u16, b: &[u8]) -> Option<(u8, bool)> {
    let old = is_old(product);
    let at = match (*b.first()?, old, b.len()) {
        (0x01, false, 64) => 53,
        (0x01, true, 64) => 30,
        (0x31, false, _) => 54,
        (0x11, true, _) => 32,
        _ => return None,
    };
    let s = *b.get(at)?;
    if old {
        let cable = s & 16 != 0;
        let n = (s & 15) as u32;
        let of = if cable { 11 } else { 8 };
        return Some(((n * 100 / of).min(100) as u8, cable));
    }
    // Tenths, and what it's doing: 0 running down, 1 charging, 2 full.
    match s >> 4 {
        0 | 1 => Some((((s & 15) as u32 * 10 + 5).min(100) as u8, s >> 4 == 1)),
        2 => Some((100, true)),
        _ => None,
    }
}
/// What the first controller says, for pages that ask it themselves. Asking where there is none takes long, so that's done once a second.
pub fn first_xbox() -> Option<XINPUT_STATE> {
    static ASKED: std::sync::Mutex<[Option<std::time::Instant>; 4]> = std::sync::Mutex::new([None; 4]);
    let mut asked = ASKED.lock().unwrap();
    for (i, none) in asked.iter_mut().enumerate() {
        if none.is_some_and(|t| t.elapsed().as_millis() < 1000) {
            continue;
        }
        let mut s = XINPUT_STATE::default();
        if unsafe { XInputGetState(i as u32, &mut s) } == 0 {
            *none = None;
            return Some(s);
        }
        *none = Some(std::time::Instant::now());
    }
    None
}
fn read_xbox(g: &XINPUT_GAMEPAD) -> Now {
    let mut on = 0;
    for (bit, what) in [
        (1, UP),
        (2, DOWN),
        (4, LEFT),
        (8, RIGHT),
        (0x10, OPTIONS),
        (0x20, CENTRE),
        (0x40, FLOATS),
        (0x80, RECENT),
        (0x100, L1),
        (0x200, R1),
        (0x1000, OK),
        (0x2000, BACK),
        (0x4000, TICK),
        (0x8000, SEARCH),
    ] {
        if g.wButtons.0 & bit != 0 {
            on |= what;
        }
    }
    if g.bLeftTrigger > 90 {
        on |= L2;
    }
    if g.bRightTrigger > 90 {
        on |= R2;
    }
    let v = |x: i16| (x as f32 / 32767.0).max(-1.0);
    Now { on, left: (v(g.sThumbLX), -v(g.sThumbLY)), right: (v(g.sThumbRX), -v(g.sThumbRY)) }
}

/// Turns what you hold into presses: once at first, and directions again and again while you hold them.
pub struct Hands {
    on: u32,
    next: [f64; COUNT],
    stick: u32,
    /// Just back from something else: what's held now isn't a press.
    pub fresh: bool,
    /// The keyboard is on the screen.
    pub typing: bool,
}
impl Default for Hands {
    fn default() -> Hands {
        Hands { on: 0, next: [0.0; COUNT], stick: 0, fresh: true, typing: false }
    }
}
impl Hands {
    /// Reading: the left stick scrolls the note instead of going from one thing to the next.
    pub fn step(&mut self, n: &Now, t: f64, reading: bool) -> (Vec<Press>, bool) {
        let (x, y) = n.left;
        let out = x.abs().max(y.abs()) > if self.stick != 0 { 0.4 } else { 0.55 };
        self.stick = if !out {
            0
        } else if x.abs() > y.abs() {
            if x < 0.0 { LEFT } else { RIGHT }
        } else if reading {
            0
        } else if y < 0.0 {
            UP
        } else {
            DOWN
        };
        let on = n.on | self.stick;
        if std::mem::take(&mut self.fresh) {
            self.on = on;
            self.next = [f64::MAX; COUNT];
            return (vec![], false);
        }
        let mut out = vec![];
        for i in 0..COUNT {
            let b = 1 << i;
            if on & b == 0 {
                self.next[i] = 0.0;
                continue;
            }
            let again = self.on & b != 0;
            if again && (self.again() & b == 0 || t < self.next[i]) {
                continue;
            }
            self.next[i] = t + if again { 0.105 } else { 0.38 };
            out.push(press(b, again));
        }
        let up = self.on != 0 && on == 0;
        self.on = on;
        (out, up)
    }
    fn again(&self) -> u32 {
        if self.typing { AGAIN_TYPING } else { AGAIN }
    }
    fn busy(&self) -> bool {
        self.on & self.again() != 0
    }
}
/// How fast a stick scrolls: slow near the middle, 13 steps a second at the edge.
fn speed(v: f32) -> f32 {
    let a = v.abs();
    if a < 0.18 { 0.0 } else { ((a - 0.18) / 0.82).powf(1.7) * 13.0 * v.signum() }
}
/// How the sticks and buttons are while you fly over something, for pages that ask for each picture where you're going.
static GRIP: ([AtomicI32; 4], AtomicU32) = ([const { AtomicI32::new(0) }; 4], AtomicU32::new(0));
/// With the middle taken out, so a stick that isn't held stands still, and finer near the middle than at the edge.
fn steady((x, y): (f32, f32)) -> (f32, f32) {
    let d = x.hypot(y);
    if d < 0.16 {
        return (0.0, 0.0);
    }
    let k = ((d.min(1.0) - 0.16) / 0.84).powf(1.5) / d;
    (x * k, y * k)
}
pub fn keep_grip(n: Now) {
    let (l, r) = (steady(n.left), steady(n.right));
    for (to, v) in GRIP.0.iter().zip([l.0, l.1, r.0, r.1]) {
        to.store((v * 10000.0) as i32, Relaxed);
    }
    GRIP.1.store(n.on, Relaxed);
}
/// The two sticks, and which buttons are held. All of it stays at rest unless a page that flies is open.
pub fn grip() -> Now {
    let v = |i: usize| GRIP.0[i].load(Relaxed) as f32 / 10000.0;
    Now { on: GRIP.1.load(Relaxed), left: (v(0), v(1)), right: (v(2), v(3)) }
}
fn rolls(n: &Now, reading: bool) -> (f32, f32) {
    let y = speed(n.right.1);
    (speed(n.right.0), if reading && y == 0.0 && n.left.1.abs() > n.left.0.abs() { speed(n.left.1) } else { y })
}

struct Door {
    window: AtomicIsize,
    front: AtomicBool,
    reading: AtomicBool,
    typing: AtomicBool,
    flying: AtomicBool,
}
const LOOK: u32 = WM_APP + 1;
const TAP: u32 = WM_APP + 2;
const AWAY: u32 = WM_APP + 3;
pub struct Pad {
    door: Arc<Door>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Pad {
    pub fn new(say: impl FnMut(Says) + Send + 'static) -> Pad {
        let door = Arc::new(Door {
            window: AtomicIsize::new(0),
            front: AtomicBool::new(false),
            reading: AtomicBool::new(false),
            typing: AtomicBool::new(false),
            flying: AtomicBool::new(false),
        });
        let d = door.clone();
        Pad {
            door,
            thread: thread::Builder::new()
                .name("controllers".into())
                .spawn(move || unsafe {
                    run(&d, say);
                })
                .ok(),
        }
    }
    fn knock(&self, m: u32) {
        let h = self.door.window.load(Relaxed);
        if h != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(h as _)), m, WPARAM(0), LPARAM(0));
            }
        }
    }
    pub fn front(&self, on: bool) {
        if self.door.front.swap(on, Relaxed) != on {
            self.knock(LOOK);
        }
    }
    pub fn reading(&self, on: bool) {
        self.door.reading.store(on, Relaxed);
    }
    /// The sticks fly over something instead of pressing and scrolling.
    pub fn flying(&self, on: bool) {
        if self.door.flying.swap(on, Relaxed) != on {
            keep_grip(Now::default());
        }
    }
    /// The keyboard is on the screen.
    pub fn typing(&self, on: bool) {
        self.door.typing.store(on, Relaxed);
    }
    /// A light tap in your hands.
    pub fn tap(&self) {
        self.knock(TAP);
    }
}
impl Drop for Pad {
    fn drop(&mut self) {
        self.knock(WM_CLOSE);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Sony {
    product: u16,
    path: Vec<u16>,
    now: Now,
    hands: Hands,
    /// Without a cable: another program already switched it to send everything.
    full: bool,
    heard: f64,
}
#[derive(Default)]
struct Box360 {
    there: bool,
    now: Now,
    hands: Hands,
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if m == WM_INPUT_DEVICE_CHANGE {
            let _ = PostMessageW(Some(h), AWAY, w, l);
            return LRESULT(0);
        }
        DefWindowProcW(h, m, w, l)
    }
}
unsafe fn listen(h: HWND, on: bool) {
    unsafe {
        let l = [4u16, 5].map(|usage| RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: usage,
            dwFlags: if on { RIDEV_INPUTSINK | RIDEV_DEVNOTIFY } else { RIDEV_REMOVE },
            hwndTarget: if on { h } else { HWND::default() },
        });
        let _ = RegisterRawInputDevices(&l, size_of::<RAWINPUTDEVICE>() as u32);
    }
}
/// Which controller it is. None: not one from Sony.
unsafe fn meet(d: HANDLE) -> Option<Sony> {
    unsafe {
        let mut i = RID_DEVICE_INFO { cbSize: size_of::<RID_DEVICE_INFO>() as u32, ..Default::default() };
        let mut n = i.cbSize;
        if GetRawInputDeviceInfoW(Some(d), RIDI_DEVICEINFO, Some(&mut i as *mut _ as _), &mut n) as i32 <= 0 {
            return None;
        }
        let hid = i.Anonymous.hid;
        if i.dwType != RIM_TYPEHID || hid.dwVendorId != 0x054c {
            return None;
        }
        let mut n = 0;
        GetRawInputDeviceInfoW(Some(d), RIDI_DEVICENAME, None, &mut n);
        let mut path = vec![0u16; n as usize + 1];
        GetRawInputDeviceInfoW(Some(d), RIDI_DEVICENAME, Some(path.as_mut_ptr() as _), &mut n);
        Some(Sony { product: hid.dwProductId as u16, path, now: Now::default(), hands: Hands::default(), full: false, heard: 0.0 })
    }
}
fn check(b: &[u8]) -> u32 {
    let mut c = !0u32;
    for x in std::iter::once(&0xa2u8).chain(b) {
        c ^= *x as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c
}
/// Lets a PlayStation controller vibrate. Without a cable that would switch it to another way of talking, which older games can't follow.
/// So then it only happens when another program already did.
unsafe fn shake(s: &Sony, strength: u8) {
    unsafe {
        let Ok(f) = CreateFileW(
            PCWSTR(s.path.as_ptr()),
            (GENERIC_READ | GENERIC_WRITE).0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        ) else {
            return;
        };
        let mut pre = PHIDP_PREPARSED_DATA::default();
        let mut caps = HIDP_CAPS::default();
        if HidD_GetPreparsedData(f, &mut pre) {
            let _ = HidP_GetCaps(pre, &mut caps);
            HidD_FreePreparsedData(pre);
        }
        let mut b = vec![0u8; caps.OutputReportByteLength as usize];
        let ready = match (is_old(s.product), caps.InputReportByteLength == 64, b.len()) {
            (false, true, 5..) => {
                b[0] = 2;
                b[1] = 3;
                b[3] = strength;
                true
            }
            (true, true, 6..) => {
                b[0] = 5;
                b[1] = 1;
                b[4] = strength;
                true
            }
            (false, false, 78..) if s.full => {
                b[0] = 0x31;
                b[1] = 2;
                b[2] = 3;
                b[4] = strength;
                let c = check(&b[..74]).to_le_bytes();
                b[74..78].copy_from_slice(&c);
                true
            }
            _ => false,
        };
        if ready {
            let _ = WriteFile(f, Some(&b), None, None);
        }
        let _ = CloseHandle(f);
    }
}
unsafe fn shake_xbox(slot: u32, strength: u16) {
    unsafe {
        XInputSetState(slot, &XINPUT_VIBRATION { wLeftMotorSpeed: 0, wRightMotorSpeed: strength });
    }
}

unsafe fn run(door: &Door, mut say: impl FnMut(Says)) {
    unsafe {
        let me: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let class = w!("BowerbirdControllers");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: me, lpszClassName: class, ..Default::default() });
        let Ok(h) =
            CreateWindowExW(WINDOW_EX_STYLE(0), class, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(me), None)
        else {
            return;
        };
        door.window.store(h.0 as isize, Relaxed);
        let clock = Instant::now();
        let (mut sony, mut xbox): (HashMap<isize, Option<Sony>>, [Box360; 4]) = Default::default();
        let mut front = false;
        let mut listening = false;
        let mut drive = crate::couch::Drive::default();
        let mut game = (-9.0, false);
        let mut looked = -9.0;
        let mut last: Option<(Kind, isize, f64)> = None;
        let mut stop: Option<f64> = None;
        let mut buffer = vec![0u64; 160];
        let mut before = 0.0;
        // When a controller last did something.
        let mut stirred = 0.0;
        let mut wait = 0;
        let mut said: Option<(u8, bool)> = None;
        let mut asked = -99.0;
        loop {
            MsgWaitForMultipleObjectsEx(None, wait, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            let t = clock.elapsed().as_secs_f64();
            let mut m = MSG::default();
            while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                match m.message {
                    WM_CLOSE => {
                        if let Some((Kind::Xbox, i, _)) = last {
                            shake_xbox(i as u32, 0);
                        }
                        let _ = DestroyWindow(h);
                        return;
                    }
                    WM_INPUT => {
                        let mut n = (buffer.len() * 8) as u32;
                        let got = GetRawInputData(
                            HRAWINPUT(m.lParam.0 as _),
                            RID_INPUT,
                            Some(buffer.as_mut_ptr() as _),
                            &mut n,
                            size_of::<RAWINPUTHEADER>() as u32,
                        );
                        if got as i32 > 0 {
                            let r = &*(buffer.as_ptr() as *const RAWINPUT);
                            let id = r.header.hDevice.0 as isize;
                            if r.header.dwType == RIM_TYPEHID.0
                                && let Some(s) = sony.entry(id).or_insert_with(|| meet(r.header.hDevice))
                            {
                                let hid = &r.data.hid;
                                let (size, count) = (hid.dwSizeHid as usize, hid.dwCount as usize);
                                let p = std::ptr::addr_of!(r.data.hid.bRawData) as *const u8;
                                for i in 0..count {
                                    let b = std::slice::from_raw_parts(p.add(i * size), size);
                                    s.full = b.first() == Some(&0x31);
                                    s.heard = t;
                                    if let Some(now) = read(s.product, b) {
                                        s.now = now;
                                    }
                                    if let Some(p) = power(s.product, b)
                                        && said != Some(p)
                                    {
                                        said = Some(p);
                                        say(Says::Power(p.0, p.1));
                                    }
                                }
                            }
                        }
                        let _ = DefWindowProcW(m.hwnd, m.message, m.wParam, m.lParam);
                    }
                    AWAY => {
                        if m.wParam.0 as u32 == GIDC_REMOVAL {
                            sony.remove(&m.lParam.0);
                            say(Says::Up);
                        } else {
                            looked = -9.0;
                        }
                    }
                    TAP => match last {
                        Some((Kind::PlayStation, id, _)) => {
                            if let Some(Some(s)) = sony.get(&id) {
                                shake(s, 92);
                                stop = Some(t + 0.05);
                            }
                        }
                        Some((Kind::Xbox, i, _)) => {
                            shake_xbox(i as u32, 15000);
                            stop = Some(t + 0.05);
                        }
                        None => {}
                    },
                    _ => {
                        DispatchMessageW(&m);
                    }
                }
            }
            if stop.is_some_and(|s| t >= s) {
                stop = None;
                match last {
                    Some((Kind::PlayStation, id, _)) => {
                        if let Some(Some(s)) = sony.get(&id) {
                            shake(s, 0);
                        }
                    }
                    Some((Kind::Xbox, i, _)) => shake_xbox(i as u32, 0),
                    None => {}
                }
            }
            let on = door.front.load(Relaxed);
            // Couch mode: the controller runs the laptop while something else is in front.
            let couch = !on && crate::couch::ON.load(Relaxed);
            if (on || couch) != listening {
                listening = on || couch;
                listen(h, listening);
                looked = -9.0;
            }
            if !couch {
                for d in drive.stop() {
                    crate::couch::perform(d);
                }
            }
            if on != front {
                front = on;
                looked = -9.0;
                for s in sony.values_mut().flatten() {
                    s.hands.fresh = true;
                    s.now = Now::default();
                }
                for x in &mut xbox {
                    x.hands.fresh = true;
                }
            }
            let step = (t - before).min(0.05) as f32;
            before = t;
            let mut busy = stop.is_some();
            let mut stirs = busy;
            if couch {
                let look = t - looked > 3.0;
                if look {
                    looked = t;
                }
                for (i, x) in xbox.iter_mut().enumerate() {
                    if !x.there && !look {
                        continue;
                    }
                    let mut s = XINPUT_STATE::default();
                    x.there = XInputGetState(i as u32, &mut s) == 0;
                    x.now = if x.there { read_xbox(&s.Gamepad) } else { Now::default() };
                }
                // The first controller that's doing something.
                let now = sony
                    .values()
                    .flatten()
                    .filter(|s| s.heard > 0.0 && t - s.heard < 20.0)
                    .map(|s| s.now)
                    .chain(xbox.iter().filter(|x| x.there).map(|x| x.now))
                    .find(|n| n.on != 0 || n.left.0.abs().max(n.left.1.abs()) > 0.16 || n.right.0.abs().max(n.right.1.abs()) > 0.2)
                    .unwrap_or_default();
                if t - game.0 > 0.5 {
                    game = (t, crate::couch::game_in_front());
                }
                if game.1 {
                    for d in drive.stop() {
                        crate::couch::perform(d);
                    }
                } else {
                    for d in drive.step(&now, t, step) {
                        crate::couch::perform(d);
                        match d {
                            crate::couch::Do::Home => say(Says::Home),
                            crate::couch::Do::Keyboard => say(Says::Keyboard),
                            _ => {}
                        }
                    }
                }
                busy |= drive.busy();
                stirs |= busy;
            }
            if front {
                let reading = door.reading.load(Relaxed);
                let look = t - looked > 3.0;
                if look {
                    looked = t;
                }
                for (i, x) in xbox.iter_mut().enumerate() {
                    if !x.there && !look {
                        continue;
                    }
                    let mut s = XINPUT_STATE::default();
                    let there = XInputGetState(i as u32, &mut s) == 0;
                    if there != x.there {
                        x.there = there;
                        x.hands = Hands::default();
                    }
                    x.now = if there { read_xbox(&s.Gamepad) } else { Now::default() };
                }
                if t - asked > 20.0
                    && let Some((Kind::Xbox, i, _)) = last
                {
                    asked = t;
                    let mut p = XINPUT_BATTERY_INFORMATION::default();
                    if XInputGetBatteryInformation(i as u32, BATTERY_DEVTYPE_GAMEPAD, &mut p) == 0
                        && matches!(p.BatteryType, BATTERY_TYPE_ALKALINE | BATTERY_TYPE_NIMH)
                    {
                        let n = ([5u8, 30, 65, 100][(p.BatteryLevel.0 as usize).min(3)], false);
                        if said != Some(n) {
                            said = Some(n);
                            say(Says::Power(n.0, n.1));
                        }
                    }
                }
                // One pair of hands: when a controller shows up twice, only the first of the two counts.
                let list = sony
                    .iter_mut()
                    .filter_map(|(id, s)| {
                        s.as_mut().filter(|s| s.heard > 0.0).map(|s| {
                            if t - s.heard > 20.0 {
                                s.now = Now::default();
                            }
                            (Kind::PlayStation, *id, s.now, &mut s.hands)
                        })
                    })
                    .chain(xbox.iter_mut().enumerate().filter(|x| x.1.there).map(|(i, x)| (Kind::Xbox, i as isize, x.now, &mut x.hands)));
                for (kind, id, now, hands) in list {
                    hands.typing = door.typing.load(Relaxed);
                    let flying = door.flying.load(Relaxed);
                    let all = now;
                    let now = if flying { Now { on: now.on, ..Default::default() } } else { now };
                    let (presses, up) = hands.step(&now, t, reading);
                    let (x, y) = rolls(&now, reading);
                    let away = flying && (steady(all.left) != (0.0, 0.0) || steady(all.right) != (0.0, 0.0));
                    busy |= hands.busy() || x != 0.0 || y != 0.0 || away;
                    let mine = last.is_none_or(|l| (l.0, l.1) == (kind, id) || t - l.2 > 0.4);
                    if !mine {
                        continue;
                    }
                    if !presses.is_empty() || x != 0.0 || y != 0.0 || away {
                        last = Some((kind, id, t));
                    }
                    if flying {
                        let before = grip();
                        keep_grip(all);
                        // The page goes on by itself as long as it's held. It only has to hear when that begins.
                        if away && before.left == (0.0, 0.0) && before.right == (0.0, 0.0) || all.on != before.on && all.on & (L2 | R2) != 0
                        {
                            say(Says::Fly(kind));
                        }
                    }
                    for p in presses {
                        say(Says::Key(kind, p));
                    }
                    if up {
                        say(Says::Up);
                    }
                    if x != 0.0 || y != 0.0 {
                        say(Says::Roll(kind, x * step, y * step));
                    }
                }
                stirs |= busy;
                busy |= xbox.iter().any(|x| x.there);
            }
            if stirs || stop.is_some() {
                stirred = t;
            }
            wait = if busy {
                // One that lies on the table is asked less often: the first press of it counts a moment later.
                if t - stirred > 20.0 { 24 } else { 8 }
            } else if front {
                3100
            } else if couch {
                // (A PlayStation controller wakes this itself.)
                if xbox.iter().any(|x| x.there) { 30 } else { 600 }
            } else {
                u32::MAX
            };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn report(size: usize, set: &[(usize, u8)]) -> Vec<u8> {
        let mut b = vec![0u8; size];
        for (i, v) in set {
            b[*i] = *v;
        }
        b
    }
    #[test]
    fn dualsense_with_a_cable() {
        let b = report(64, &[(0, 1), (1, 128), (2, 128), (3, 128), (4, 255), (8, 0x28), (9, 0x02), (10, 1)]);
        let n = read(0x0ce6, &b).unwrap();
        assert_eq!(n.on, OK | R1 | CENTRE);
        assert!(n.right.1 > 0.99 && n.left.0.abs() < 0.01);
        let b = report(64, &[(0, 1), (1, 0), (2, 128), (5, 255), (8, 0x13)]);
        let n = read(0x0ce6, &b).unwrap();
        assert_eq!(n.on, RIGHT | DOWN | TICK | L2);
        assert!(n.left.0 < -0.99);
    }
    #[test]
    fn dualsense_without_a_cable() {
        for size in [10, 78] {
            let b = report(size, &[(0, 1), (1, 128), (2, 128), (3, 128), (4, 128), (5, 0x48), (6, 0x20), (7, 2), (9, 200)]);
            assert_eq!(read(0x0ce6, &b).unwrap().on, BACK | OPTIONS | CENTRE | R2);
        }
        let b = report(78, &[(0, 0x31), (2, 128), (3, 0), (4, 128), (5, 128), (9, 0x88), (10, 0x11)]);
        let n = read(0x0ce6, &b).unwrap();
        assert_eq!(n.on, SEARCH | L1 | RECENT);
        assert!(n.left.1 < -0.99);
    }
    #[test]
    fn dualshock_4() {
        let b = report(64, &[(0, 1), (1, 128), (2, 128), (3, 128), (4, 128), (5, 0x20), (6, 0x01), (7, 0x05), (8, 255)]);
        assert_eq!(read(0x09cc, &b).unwrap().on, UP | OK | L1 | L2 | CENTRE);
        let b = report(547, &[(0, 0x11), (3, 128), (4, 128), (5, 128), (6, 128), (7, 0x18)]);
        assert_eq!(read(0x05c4, &b).unwrap().on, TICK);
    }
    #[test]
    fn xbox() {
        let g = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_BUTTON_FLAGS(0x1000 | 0x20 | 1),
            sThumbLY: 32767,
            bRightTrigger: 200,
            ..Default::default()
        };
        let n = read_xbox(&g);
        assert_eq!(n.on, OK | CENTRE | UP | R2);
        assert!(n.left.1 < -0.99);
    }
    #[test]
    fn holding_goes_on_and_letting_go_stops() {
        let mut h = Hands { fresh: false, ..Default::default() };
        let n = Now { on: RIGHT | OK, ..Default::default() };
        let (p, _) = h.step(&n, 0.0, false);
        assert_eq!(p.len(), 2);
        assert!(h.step(&n, 0.3, false).0.is_empty());
        let (p, _) = h.step(&n, 0.39, false);
        assert_eq!((p.len(), p[0].key, p[0].again), (1, Key::Right, true));
        assert!(h.step(&n, 0.45, false).0.is_empty());
        assert_eq!(h.step(&n, 0.5, false).0.len(), 1);
        let (p, up) = h.step(&Now::default(), 0.6, false);
        assert!(p.is_empty() && up);
    }
    #[test]
    fn what_was_held_on_the_way_in_is_no_press() {
        let mut h = Hands::default();
        let n = Now { on: OK, ..Default::default() };
        for t in 0..9 {
            assert!(h.step(&n, t as f64, false).0.is_empty());
        }
        h.step(&Now::default(), 9.0, false);
        assert_eq!(h.step(&n, 9.1, false).0.len(), 1);
    }
    #[test]
    fn the_stick_steps_or_reads() {
        let mut h = Hands { fresh: false, ..Default::default() };
        let n = Now { left: (0.1, 0.9), ..Default::default() };
        assert_eq!(h.step(&n, 0.0, false).0[0].key, Key::Down);
        let mut h = Hands { fresh: false, ..Default::default() };
        assert!(h.step(&n, 0.0, true).0.is_empty());
        assert!(rolls(&n, true).1 > 5.0 && rolls(&n, false).1 == 0.0);
    }
}
