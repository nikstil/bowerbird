//! Couch mode: with it on, the controller runs the whole laptop while another program is in front. The stick moves the
//! pointer, a button clicks. It stays out of games, and of Bowerbird itself, which has its own controls.
use crate::{app::*, gfx::*, pad, sounds::Sound, ui::*};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, Ordering::Relaxed},
};

pub static ON: AtomicBool = AtomicBool::new(false);

pub fn load(data: &Path) {
    ON.store(data.join("couch-on").exists(), Relaxed);
}
fn keep(data: &Path, on: bool) {
    let _ = std::fs::create_dir_all(data);
    if on {
        let _ = std::fs::write(data.join("couch-on"), b"on");
    } else {
        let _ = std::fs::remove_file(data.join("couch-on"));
    }
}

const ESC: u16 = 0x1B;
const ENTER: u16 = 0x0D;
const TAB: u16 = 0x09;
const ALT: u16 = 0x12;
const WIN: u16 = 0x5B;
const ARROWS: [(u32, u16); 4] = [(pad::LEFT, 0x25), (pad::UP, 0x26), (pad::RIGHT, 0x27), (pad::DOWN, 0x28)];
const PLAY: u16 = 0xB3;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Do {
    Move(i32, i32),
    /// The right button, and whether it's going down.
    Click(bool, bool),
    /// Up and down, and sideways, in 120ths of a notch.
    Wheel(i32, i32),
    /// Pressed and let go, with another held around it (Alt) or none.
    Tap(u16, Option<u16>),
    Keyboard,
    Home,
}

pub struct Drive {
    on: u32,
    fresh: bool,
    carry: (f32, f32),
    roll: (f32, f32),
    again: f64,
}
impl Default for Drive {
    fn default() -> Drive {
        Drive { on: 0, fresh: true, carry: (0.0, 0.0), roll: (0.0, 0.0), again: 0.0 }
    }
}
fn curve(x: f32, y: f32, dead: f32) -> (f32, f32) {
    let m = (x * x + y * y).sqrt().min(1.0);
    if m <= dead {
        return (0.0, 0.0);
    }
    let k = ((m - dead) / (1.0 - dead)).powi(2) / m;
    (x * k, y * k)
}
impl Drive {
    /// Whether anything is held or pushed, so it needs watching closely.
    pub fn busy(&self) -> bool {
        self.on != 0 || self.carry != (0.0, 0.0) || self.roll != (0.0, 0.0)
    }
    /// What the controller as it is now means, `dt` seconds after the last look.
    pub fn step(&mut self, n: &pad::Now, t: f64, dt: f32) -> Vec<Do> {
        let mut out = vec![];
        if std::mem::take(&mut self.fresh) {
            // What's held on the way in isn't a press.
            self.on = n.on;
            return out;
        }
        let (down, up) = (n.on & !self.on, self.on & !n.on);
        let speed = 1500.0
            * if n.on & pad::R2 != 0 {
                2.0
            } else if n.on & pad::L2 != 0 {
                0.3
            } else {
                1.0
            };
        let (x, y) = curve(n.left.0, n.left.1, 0.16);
        if (x, y) == (0.0, 0.0) {
            self.carry = (0.0, 0.0);
        } else {
            self.carry.0 += x * speed * dt;
            self.carry.1 += y * speed * dt;
            let (dx, dy) = (self.carry.0.trunc(), self.carry.1.trunc());
            self.carry = (self.carry.0 - dx, self.carry.1 - dy);
            if dx != 0.0 || dy != 0.0 {
                out.push(Do::Move(dx as i32, dy as i32));
            }
        }
        let (x, y) = curve(n.right.0, n.right.1, 0.2);
        if (x, y) == (0.0, 0.0) {
            self.roll = (0.0, 0.0);
        } else {
            self.roll.0 += -y * 14.0 * 120.0 * dt;
            self.roll.1 += x * 14.0 * 120.0 * dt;
            if self.roll.0.abs() >= 15.0 || self.roll.1.abs() >= 15.0 {
                let (v, h) = (self.roll.0.trunc(), self.roll.1.trunc());
                self.roll = (self.roll.0 - v, self.roll.1 - h);
                out.push(Do::Wheel(v as i32, h as i32));
            }
        }
        for (bit, right) in [(pad::OK, false), (pad::TICK, true)] {
            if down & bit != 0 {
                out.push(Do::Click(right, true));
            }
            if up & bit != 0 {
                out.push(Do::Click(right, false));
            }
        }
        for (bit, what) in [
            (pad::BACK, Do::Tap(ESC, None)),
            (pad::SEARCH, Do::Keyboard),
            (pad::L1, Do::Tap(0x25, Some(ALT))),
            (pad::R1, Do::Tap(TAB, Some(ALT))),
            (pad::OPTIONS, Do::Tap(WIN, None)),
            (pad::RECENT, Do::Tap(ENTER, None)),
            (pad::FLOATS, Do::Tap(PLAY, None)),
            (pad::CENTRE, Do::Home),
        ] {
            if down & bit != 0 {
                out.push(what);
            }
        }
        // Arrows, again and again while held.
        for (bit, vk) in ARROWS {
            if down & bit != 0 {
                out.push(Do::Tap(vk, None));
                self.again = t + 0.4;
            } else if n.on & bit != 0 && t >= self.again {
                out.push(Do::Tap(vk, None));
                self.again = t + 0.09;
            }
        }
        self.on = n.on;
        out
    }
    /// Couch mode ends or something else takes over: let go of anything held.
    pub fn stop(&mut self) -> Vec<Do> {
        let out = [(pad::OK, false), (pad::TICK, true)]
            .into_iter()
            .filter(|b| self.on & b.0 != 0 && !self.fresh)
            .map(|b| Do::Click(b.1, false))
            .collect();
        *self = Drive::default();
        out
    }
}

/// A game is in front: the controller is the game's.
pub fn game_in_front() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        // (By the folder alone: this is asked twice a second.)
        crate::pc::path_of(pid).is_some_and(|p| crate::whereami::folder_game(&p).is_some() || crate::whereami::own_game(&p))
    }
}

/// Does it for real.
pub fn perform(d: Do) {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    let mouse = |flags, dx, dy, data: i32| INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 { mi: MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let key = |vk: u16, up: bool| {
        // The arrows and the Windows key are told apart from the number pad this way.
        let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
        if (0x21..=0x28).contains(&vk) || vk == WIN {
            flags |= KEYEVENTF_EXTENDEDKEY;
        }
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
        }
    };
    let list: Vec<INPUT> = match d {
        Do::Move(x, y) => vec![mouse(MOUSEEVENTF_MOVE, x, y, 0)],
        Do::Click(right, down) => {
            let f = match (right, down) {
                (false, true) => MOUSEEVENTF_LEFTDOWN,
                (false, false) => MOUSEEVENTF_LEFTUP,
                (true, true) => MOUSEEVENTF_RIGHTDOWN,
                (true, false) => MOUSEEVENTF_RIGHTUP,
            };
            vec![mouse(f, 0, 0, 0)]
        }
        Do::Wheel(v, h) => {
            [(MOUSEEVENTF_WHEEL, v), (MOUSEEVENTF_HWHEEL, h)].into_iter().filter(|x| x.1 != 0).map(|(f, n)| mouse(f, 0, 0, n)).collect()
        }
        Do::Tap(vk, held) => {
            let mut l = vec![];
            l.extend(held.map(|h| key(h, false)));
            l.push(key(vk, false));
            l.push(key(vk, true));
            l.extend(held.map(|h| key(h, true)));
            l
        }
        // A move of nothing: the next window to come forward may, then.
        Do::Home => vec![mouse(MOUSEEVENTF_MOVE, 0, 0, 0)],
        Do::Keyboard => vec![],
    };
    if !list.is_empty() {
        unsafe {
            SendInput(&list, size_of::<INPUT>() as i32);
        }
    }
}

const MAP: [(&str, &str); 12] = [
    ("Left stick", "Move the pointer (hold R2 to go fast, L2 to go slow)"),
    ("Right stick", "Scroll"),
    ("A  /  ✕", "Click; hold to drag"),
    ("X  /  □", "Right-click"),
    ("B  /  ○", "Esc"),
    ("Y  /  △", "On-screen keyboard"),
    ("Arrows", "Arrow keys"),
    ("L1", "Back"),
    ("R1", "Switch to the other window"),
    ("Start  /  Options", "The Start menu"),
    ("Left stick pressed", "Play or pause"),
    ("Back  /  PS button", "Come back to Bowerbird"),
];

pub struct CouchPage {
    body: crate::pages::Body,
}
const SWITCH: u32 = 1;

impl App {
    pub fn open_couch(&mut self) {
        self.s.add("couch");
        self.own_games();
        self.page(CouchPage { body: Default::default() });
    }
}

impl View for CouchPage {
    fn name(&self) -> &'static str {
        "couch"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!("couch mode {}", if ON.load(Relaxed) { "on" } else { "off" })
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        crate::pages::page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let on = ON.load(Relaxed);
        let y = a.page_head(
            "Couch mode",
            "",
            vec![(Some(if on { "square" } else { "play" }), if on { "Turn it off" } else { "Turn it on" }.to_string(), Act::Tell(SWITCH))],
        );
        a.ui.fallback = id(("page button", 0));
        let wide = (w - edge * 2.0).min(a.m(900.0, 1400.0));
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let start = y - at;
        let mut ly = start;
        let said = if on {
            "It's on. Switch to any other program and use your controller. It pauses in games."
        } else {
            "Use your controller as a mouse and keyboard in other programs, from the sofa. Leave Bowerbird running."
        };
        a.g.text(said, edge, ly, font(a.m(15.0, 20.0)).weight(600).lines(3), wide, if on { accent(1.0) } else { white(0.9) });
        ly += a.m(50.0, 66.0);
        for (button, does) in MAP {
            let row = a.m(34.0, 44.0);
            a.g.block(r(edge, ly, wide, row - 4.0 * u), 8.0 * u, white(0.06));
            a.g.text(button, edge + 16.0 * u, ly + row * 0.2, font(a.m(13.0, 17.0)).weight(700), a.m(180.0, 250.0), white(1.0));
            a.g.text(does, edge + a.m(210.0, 290.0), ly + row * 0.2, font(a.m(13.0, 17.0)), wide - a.m(220.0, 300.0), white(0.85));
            ly += row;
        }
        ly += 10.0 * u;
        a.g.text(
            "If Steam also moves the pointer, turn off its desktop controller layout in Steam's settings.",
            edge,
            ly,
            font(a.m(11.5, 14.5)).lines(3),
            wide,
            QUIET,
        );
        ly += a.m(30.0, 40.0);
        self.body.scroll.step(&mut a.ui, ly - start + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == SWITCH {
            let on = !ON.load(Relaxed);
            ON.store(on, Relaxed);
            keep(&a.data, on);
            a.sound(if on { Sound::Tick } else { Sound::Untick });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn now(on: u32, left: (f32, f32), right: (f32, f32)) -> pad::Now {
        pad::Now { on, left, right }
    }
    #[test]
    fn the_stick_moves_and_the_buttons_click() {
        let mut d = Drive::default();
        assert!(d.step(&now(pad::OK, (0.0, 0.0), (0.0, 0.0)), 0.0, 0.01).is_empty(), "held on the way in");
        d.step(&now(0, (0.0, 0.0), (0.0, 0.0)), 0.1, 0.01);
        assert_eq!(d.step(&now(pad::OK, (0.0, 0.0), (0.0, 0.0)), 0.2, 0.01), [Do::Click(false, true)]);
        let moved = d.step(&now(pad::OK, (1.0, 0.0), (0.0, 0.0)), 0.3, 0.01);
        assert_eq!(moved, [Do::Move(15, 0)]);
        assert_eq!(d.stop(), [Do::Click(false, false)]);
    }
    #[test]
    fn a_resting_stick_does_nothing() {
        let mut d = Drive::default();
        d.step(&now(0, (0.0, 0.0), (0.0, 0.0)), 0.0, 0.01);
        assert!(d.step(&now(0, (0.1, -0.1), (0.15, 0.0)), 0.1, 0.05).is_empty());
        assert!(!d.busy());
        assert!(matches!(d.step(&now(0, (0.0, 0.0), (0.0, 1.0)), 0.2, 0.05)[..], [Do::Wheel(v, 0)] if v < 0));
    }
    #[test]
    fn arrows_repeat() {
        let mut d = Drive::default();
        d.step(&now(0, (0.0, 0.0), (0.0, 0.0)), 0.0, 0.01);
        let held = now(pad::DOWN, (0.0, 0.0), (0.0, 0.0));
        assert_eq!(d.step(&held, 1.0, 0.01), [Do::Tap(0x28, None)]);
        assert!(d.step(&held, 1.2, 0.01).is_empty());
        assert_eq!(d.step(&held, 1.41, 0.01), [Do::Tap(0x28, None)]);
    }
}
