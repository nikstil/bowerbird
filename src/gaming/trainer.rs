//! Shows what you press as you press it, and follows a combo along with its timing.
use super::combos::{Combo, Move, draw_dir, draw_move};
use crate::{app::*, gfx::*, pages::*, sounds::Sound, ui::*};
use std::collections::VecDeque;

const LEFT: u32 = 1;
const AGAIN: u32 = 2;

/// Controller buttons and the names they stand for in combos.
const PAD: [(u16, &str); 8] =
    [(0x4000, "P"), (0x1000, "K"), (0x8000, "S"), (0x2000, "H"), (0x0200, "D"), (0x0100, "LB"), (0x0040, "L3"), (0x0080, "R3")];
const KEYS: [(i32, &str); 5] = [(0x55, "P"), (0x49, "K"), (0x4F, "S"), (0x4A, "H"), (0x4B, "D")];
const BACK: u16 = 0x0020;

/// One change: the direction held, and what was newly pressed.
#[derive(Clone, Debug, PartialEq)]
pub struct Input {
    pub at: f64,
    pub dir: u8,
    pub pressed: Vec<&'static str>,
}
/// The numpad direction for left/right/up/down.
pub fn numpad(left: bool, right: bool, up: bool, down: bool) -> u8 {
    let x = right as i8 - left as i8;
    let y = up as i8 - down as i8;
    (5 + x + y * 3) as u8
}
fn names(button: &str) -> Vec<String> {
    let b = button.to_uppercase().replace("HS", "H");
    // "PK" presses both together.
    if b.len() > 1 && b.chars().all(|c| "PKSHD".contains(c)) { b.chars().map(|c| c.to_string()).collect() } else { vec![b] }
}
/// Whether the moves `m` asks for ends with the press at the end of `history`.
pub fn done(m: &Move, history: &VecDeque<Input>) -> bool {
    let Some(last) = history.back() else { return false };
    let want = names(&m.button);
    if last.pressed.is_empty()
        || !want.iter().all(|w| history.iter().rev().take_while(|i| last.at - i.at < 0.06).any(|i| i.pressed.iter().any(|p| p == w)))
    {
        return false;
    }
    match m.dirs.as_slice() {
        [] | [5] => m.dirs.is_empty() || last.dir == 5,
        [d] => last.dir == *d,
        motion => {
            // The directions in order, all within a moment before the button.
            let mut k = motion.len();
            for i in history.iter().rev().take_while(|i| last.at - i.at < 0.6) {
                if k > 0 && i.dir == motion[k - 1] {
                    k -= 1;
                }
            }
            k == 0
        }
    }
}
pub struct TrainerPage {
    combo: Option<Combo>,
    history: VecDeque<Input>,
    /// How far into the combo you are, and when each move landed.
    times: Vec<f64>,
    best: Option<f64>,
    held_dir: u8,
    held: Vec<&'static str>,
    left: bool,
    back_since: Option<f64>,
    body: Body,
}
impl TrainerPage {
    pub fn new(combo: Option<Combo>) -> TrainerPage {
        TrainerPage {
            combo,
            history: Default::default(),
            times: vec![],
            best: None,
            held_dir: 5,
            held: vec![],
            left: false,
            back_since: None,
            body: Default::default(),
        }
    }
    /// One look at the controller and keyboard.
    fn poll() -> (u8, Vec<&'static str>, bool) {
        use windows::Win32::UI::Input::{
            KeyboardAndMouse::GetAsyncKeyState,
            XboxController::{XINPUT_STATE, XInputGetState},
        };
        let down = |k: i32| unsafe { GetAsyncKeyState(k) as u16 & 0x8000 != 0 };
        let (mut l, mut r, mut u, mut d) = (down(0x41), down(0x44), down(0x57), down(0x53));
        let mut held: Vec<&'static str> = KEYS.iter().filter(|k| down(k.0)).map(|k| k.1).collect();
        let mut back = false;
        for i in 0..4 {
            let mut s = XINPUT_STATE::default();
            if unsafe { XInputGetState(i, &mut s) } != 0 {
                continue;
            }
            let b = s.Gamepad.wButtons.0;
            let (x, y) = (s.Gamepad.sThumbLX, s.Gamepad.sThumbLY);
            l |= b & 0x0004 != 0 || x < -16000;
            r |= b & 0x0008 != 0 || x > 16000;
            u |= b & 0x0001 != 0 || y > 16000;
            d |= b & 0x0002 != 0 || y < -16000;
            back |= b & BACK != 0;
            held.extend(PAD.iter().filter(|p| b & p.0 != 0).map(|p| p.1));
            if s.Gamepad.bRightTrigger > 80 {
                held.push("D");
            }
            break;
        }
        held.dedup();
        (numpad(l, r, u, d), held, back)
    }
    /// A direction or a button changed.
    pub fn feed(&mut self, at: f64, dir: u8, held: Vec<&'static str>) -> bool {
        let pressed: Vec<&'static str> = held.iter().filter(|h| !self.held.contains(h)).copied().collect();
        let dir = if self.left {
            match dir {
                1 => 3,
                3 => 1,
                4 => 6,
                6 => 4,
                7 => 9,
                9 => 7,
                d => d,
            }
        } else {
            dir
        };
        let changed = dir != self.held_dir || !pressed.is_empty();
        self.held = held;
        self.held_dir = dir;
        if !changed {
            return false;
        }
        self.history.push_back(Input { at, dir, pressed });
        while self.history.len() > 60 {
            self.history.pop_front();
        }
        let Some(combo) = &self.combo else { return true };
        if self.times.last().is_some_and(|t| at - t > 1.5) || self.times.len() >= combo.moves.len() {
            self.times.clear();
        }
        if self.history.back().is_some_and(|i| !i.pressed.is_empty()) {
            let i = self.times.len();
            if done(&combo.moves[i], &self.history) {
                self.times.push(at);
            } else if i > 0 && done(&combo.moves[0], &self.history) {
                self.times = vec![at];
            }
            if self.times.len() == combo.moves.len() {
                let took = at - self.times[0];
                if self.best.is_none_or(|b| took < b) {
                    self.best = Some(took);
                }
            }
        }
        true
    }
}
impl View for TrainerPage {
    fn name(&self) -> &'static str {
        "trainer"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        let of = self.combo.as_ref().map_or(0, |c| c.moves.len());
        format!("{} of {of} moves, {} inputs", self.times.len(), self.history.len())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Text("Hold Back"), "Leave"), (Cap::Back, "Back")]
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        // While you practise, the controller belongs to the practice.
        if p.pad {
            return true;
        }
        if matches!(p.key, Key::Char('w' | 'a' | 's' | 'd' | 'u' | 'i' | 'o' | 'j' | 'k')) {
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        if !a.testing && a.in_front {
            let (dir, held, back) = Self::poll();
            if self.feed(a.t, dir, held)
                && self.combo.as_ref().is_some_and(|c| self.times.len() == c.moves.len() && self.times.last() == Some(&a.t))
            {
                a.sound(Sound::Saved);
            }
            self.back_since = match (back, self.back_since) {
                (true, None) => Some(a.t),
                (true, Some(t)) if a.t - t > 0.8 => {
                    a.asks.push("back");
                    None
                }
                (true, s) => s,
                (false, _) => None,
            };
            a.ui.wake_at(a.t + 0.007);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let label = if self.left { "Facing left" } else { "Facing right" };
        let mut y = a.page_head(
            "Input trainer",
            "",
            vec![(Some("repeat"), label.to_string(), Act::Tell(LEFT)), (Some("trash-2"), "Clear".to_string(), Act::Tell(AGAIN))],
        );
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        a.g.text(
            "Controller: X is P, A is K, Y is S, B is H, RB is D. Keyboard: WASD to move, U I O J K for P K S H D.",
            edge,
            y,
            font(a.m(13.0, 17.0)),
            wide,
            QUIET,
        );
        y += a.m(34.0, 44.0);
        if let Some(c) = self.combo.clone() {
            let size = a.m(44.0, 56.0);
            let (mut x, mut cy) = (edge, y);
            for (i, m) in c.moves.iter().enumerate() {
                let est = size * (1.4 + m.dirs.len() as f32 * 0.74);
                if x + est > edge + wide && x > edge {
                    x = edge;
                    cy += size * 2.1;
                }
                let mw = draw_move(a, x, cy, size, m, i < self.times.len());
                if i > 0 && i < self.times.len() {
                    let ms = (self.times[i] - self.times[i - 1]) * 1000.0;
                    a.g.text(&format!("{:.0} f", ms / 16.667), x, cy + size * 1.25, font(size * 0.3).digits(), mw + 40.0, accent(1.0));
                }
                x += mw + size * 0.5;
            }
            y = cy + size * 1.9;
            if !c.about.is_empty() {
                a.g.text(&c.about, edge, y, font(a.m(14.0, 18.0)).weight(700), wide, white(0.9));
            }
            if let Some(b) = self.best {
                a.g.text(&format!("Quickest clean run: {:.2} s", b), edge, y + a.m(24.0, 30.0), font(a.m(13.0, 17.0)), wide, QUIET);
            }
            y += a.m(58.0, 74.0);
        }
        // What you pressed, newest first, like a training mode.
        let each = a.m(34.0, 44.0);
        let mut cx = edge;
        let mut col_y = y;
        for i in self.history.iter().rev() {
            if col_y + each > h - 70.0 * u {
                col_y = y;
                cx += a.m(200.0, 260.0);
                if cx > w - edge - a.m(180.0, 240.0) {
                    break;
                }
            }
            draw_dir(&mut a.g, cx, col_y, each * 0.9, i.dir, white(0.95));
            let mut bx = cx + each;
            for p in &i.pressed {
                let m = Move { button: p.to_string(), ..Default::default() };
                bx += draw_move(a, bx, col_y + each * 0.08, each * 0.72, &m, false) + 4.0 * u;
            }
            col_y += each;
        }
        if self.history.is_empty() {
            a.g.text("Press something on the controller or keyboard.", edge, y, font(a.m(15.0, 20.0)), wide, white(0.85));
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            LEFT => self.left = !self.left,
            AGAIN => {
                self.history.clear();
                self.times.clear();
                self.best = None;
            }
            _ => {}
        }
        a.sound(Sound::Tick);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gaming::combos::moves_of;
    #[test]
    fn a_quarter_circle_and_a_combo_are_followed() {
        assert_eq!(numpad(false, true, false, true), 3);
        assert_eq!(numpad(true, false, true, false), 7);
        let combo = Combo { group: String::new(), moves: moves_of("5K > 236S"), about: String::new() };
        let mut t = TrainerPage::new(Some(combo));
        t.feed(0.0, 5, vec!["K"]);
        assert_eq!(t.times.len(), 1);
        t.feed(0.1, 2, vec![]);
        t.feed(0.15, 3, vec![]);
        t.feed(0.2, 6, vec![]);
        t.feed(0.22, 6, vec!["S"]);
        assert_eq!(t.times.len(), 2);
        assert!(t.best.is_some());
        // Too slow a motion doesn't count.
        let mut s = TrainerPage::new(Some(Combo { group: String::new(), moves: moves_of("236S"), about: String::new() }));
        s.feed(0.0, 2, vec![]);
        s.feed(1.0, 3, vec![]);
        s.feed(1.1, 6, vec!["S"]);
        assert_eq!(s.times.len(), 0);
    }
}
