//! For your games and controller: test the pad, pick what to play, keep saves safe and time a run.
use crate::{app::*, base::*, gfx::*, pages::*, sounds::Sound, ui::*};
use std::path::{Path, PathBuf};
use windows::Win32::UI::Input::XboxController::{XINPUT_VIBRATION, XInputSetState};

const PICK: u32 = 100;
const ACT: u32 = 1;
const SECOND: u32 = 2;
const THIRD: u32 = 3;
const ROW: u32 = 1000;

pub const JOBS: [(&str, &str); 7] = [
    ("Button tester", "See every button and stick."),
    ("Stick drift check", "Whether a stick rests off centre."),
    ("Vibration test", "Buzz both motors."),
    ("What to play", "A game for the time you have."),
    ("Save backup", "Copy a game's saves before you patch."),
    ("Install sizes", "Which games take the space."),
    ("Speedrun timer", "Splits against your best. Space splits."),
];
const BUTTONS: [(u16, &str); 14] = [
    (0x1000, "A"),
    (0x2000, "B"),
    (0x4000, "X"),
    (0x8000, "Y"),
    (0x0100, "LB"),
    (0x0200, "RB"),
    (0x0040, "L3"),
    (0x0080, "R3"),
    (0x0010, "Start"),
    (0x0020, "Back"),
    (0x0001, "Up"),
    (0x0002, "Down"),
    (0x0004, "Left"),
    (0x0008, "Right"),
];
#[derive(Clone, Copy, Default, Debug)]
pub struct Pad {
    pub buttons: u16,
    pub sticks: [(f32, f32); 2],
    pub triggers: [f32; 2],
    pub there: bool,
}
fn read_pad() -> Pad {
    let Some(s) = crate::pad::first_xbox() else { return Pad::default() };
    let g = s.Gamepad;
    let k = |v: i16| (v as f32 / 32767.0).clamp(-1.0, 1.0);
    Pad {
        buttons: g.wButtons.0,
        sticks: [(k(g.sThumbLX), k(g.sThumbLY)), (k(g.sThumbRX), k(g.sThumbRY))],
        triggers: [g.bLeftTrigger as f32 / 255.0, g.bRightTrigger as f32 / 255.0],
        there: true,
    }
}
fn buzz(low: u16, high: u16) {
    for i in 0..4 {
        let v = XINPUT_VIBRATION { wLeftMotorSpeed: low, wRightMotorSpeed: high };
        unsafe {
            let _ = XInputSetState(i, &v);
        }
    }
}
/// How far a resting stick sits from the middle, and what to do about it.
pub fn drift(samples: &[(f32, f32)]) -> (f32, &'static str) {
    if samples.is_empty() {
        return (0.0, "Leave the stick alone for a moment.");
    }
    let far = samples.iter().map(|s| (s.0 * s.0 + s.1 * s.1).sqrt()).fold(0.0, f32::max);
    let said = if far < 0.05 {
        "Fine: no dead zone needed beyond the usual."
    } else if far < 0.12 {
        "A little drift: set the dead zone just above it."
    } else {
        "Drifting: a dead zone this large loses fine aim. The stick may need cleaning or repair."
    };
    (far, said)
}
/// Steam's list of one game: its name and size.
pub fn manifest(text: &str) -> Option<(String, u64)> {
    let field = |k: &str| {
        text.lines().find_map(|l| {
            let mut q = l.trim().split('"').filter(|s| !s.trim().is_empty());
            (q.next()? == k).then(|| q.next().unwrap_or("").to_string())
        })
    };
    Some((field("name")?, field("SizeOnDisk")?.parse().ok()?))
}
fn installs(steam: &Path) -> Vec<(String, u64, PathBuf)> {
    let mut libs =
        std::fs::read_to_string(steam.join("steamapps/libraryfolders.vdf")).map(|t| crate::gaming::mods::libraries(&t)).unwrap_or_default();
    if libs.is_empty() {
        libs.push(steam.to_path_buf());
    }
    let mut out = vec![];
    for lib in libs {
        for e in std::fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("appmanifest_")
                && let Some((name, size)) = std::fs::read_to_string(e.path()).ok().and_then(|t| manifest(&t))
            {
                out.push((name, size, e.path()));
            }
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}
/// Copies a folder, everything in it, to a new one.
pub fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)?.flatten() {
        let t = e.file_type()?;
        if t.is_symlink() {
            continue;
        }
        let target = to.join(e.file_name());
        if t.is_dir() {
            n += copy_tree(&e.path(), &target)?;
        } else {
            std::fs::copy(e.path(), target)?;
            n += 1;
        }
    }
    Ok(n)
}
/// A run's clock: when it began, the time at each split, and whether it has stopped.
#[derive(Default)]
pub struct Run {
    pub began: Option<f64>,
    pub splits: Vec<f64>,
    pub parts: usize,
    pub done: Option<f64>,
}
impl Run {
    pub fn time(&self, now: f64) -> f64 {
        self.done.or(self.began.map(|b| now - b)).unwrap_or(0.0)
    }
    /// Starts, notes the next split, or finishes on the last one.
    pub fn split(&mut self, now: f64) {
        match self.began {
            None => self.began = Some(now),
            Some(b) if self.done.is_none() => {
                self.splits.push(now - b);
                if self.splits.len() >= self.parts.max(1) {
                    self.done = Some(now - b);
                }
            }
            _ => {}
        }
    }
    pub fn reset(&mut self) {
        (self.began, self.done) = (None, None);
        self.splits.clear();
    }
}
pub fn watch(secs: f64) -> String {
    let t = (secs.max(0.0) * 100.0) as u64;
    let (h, m, s, c) = (t / 360_000, t / 6000 % 60, t / 100 % 60, t % 100);
    if h > 0 { format!("{h}:{m:02}:{s:02}.{c:02}") } else { format!("{m}:{s:02}.{c:02}") }
}
pub struct GamesPage {
    on: usize,
    pad: Pad,
    resting: Vec<(f32, f32)>,
    minutes: u32,
    picked: Option<String>,
    sizes: Option<Vec<(String, u64, PathBuf)>>,
    /// They were looked up, even if there are none.
    sized: bool,
    buzz_until: f64,
    /// When the button that goes back was last pressed.
    back_at: f64,
    /// The copies of your saves, and when they were last looked for.
    copies: (f64, Vec<PathBuf>),
    run: Run,
    best: Option<Vec<f64>>,
    body: Body,
}
impl GamesPage {
    pub fn new(which: Option<&str>) -> GamesPage {
        let on = which.and_then(|w| JOBS.iter().position(|j| j.0 == w)).unwrap_or(0);
        GamesPage {
            on,
            pad: Pad::default(),
            resting: vec![],
            minutes: 30,
            picked: None,
            sizes: None,
            sized: false,
            buzz_until: 0.0,
            back_at: -9.0,
            copies: (-9.0, vec![]),
            run: Run { parts: 5, ..Default::default() },
            best: None,
            body: Default::default(),
        }
    }
    fn job(&self) -> &'static str {
        JOBS[self.on].0
    }
    fn saves_folder(a: &App) -> PathBuf {
        a.data.join("saves")
    }
    fn saves(a: &App) -> Vec<PathBuf> {
        let all = std::fs::read_dir(Self::saves_folder(a)).into_iter().flatten().flatten();
        let mut list: Vec<PathBuf> = all.map(|e| e.path()).filter(|p| p.is_dir()).collect();
        list.sort();
        list.reverse();
        list
    }
    /// Each number of parts has a best of its own.
    fn best_file(a: &App, parts: usize) -> PathBuf {
        a.data.join(if parts == 5 { "speedrun.txt".into() } else { format!("speedrun {parts}.txt") })
    }
    /// A finished run is kept when it beats the best with as many splits.
    fn keep_best(&mut self, a: &mut App) {
        let Some(end) = self.run.done else { return };
        let old = self.best.as_ref().filter(|b| b.len() == self.run.splits.len()).and_then(|b| b.last().copied());
        if old.is_none_or(|o| end < o) {
            self.best = Some(self.run.splits.clone());
            let text = self.run.splits.iter().map(|s| format!("{s:.2}")).collect::<Vec<_>>().join("\n");
            let _ = crate::base::put_file(&Self::best_file(a, self.run.splits.len()), text.as_bytes());
            a.toasts.plain(if old.is_some() { "A new best." } else { "Saved as your best." });
            a.sound(Sound::Saved);
        }
    }
    fn pick_game(&mut self, a: &mut App) {
        let mut games: Vec<&std::rc::Rc<crate::things::Thing>> = a.things.games.iter().collect();
        if games.is_empty() {
            return a.toasts.plain("No games found yet.");
        }
        // A short while is for one you're in the middle of, a long evening for one that's been waiting.
        if self.minutes <= 20 {
            games.sort_by_key(|t| std::cmp::Reverse(t.played));
            games.truncate(5);
        } else if self.minutes > 60 {
            games.sort_by_key(|t| (t.time, t.played));
            games.truncate(games.len().div_ceil(2).max(3));
        }
        let games: Vec<String> = games.iter().map(|t| t.title.clone()).collect();
        let mut dice = super::reports::Dice(a.now as u64 ^ (a.t * 1000.0) as u64);
        self.picked = Some(games[dice.roll(games.len())].clone());
    }
}
impl Drop for GamesPage {
    fn drop(&mut self) {
        if self.buzz_until > 0.0 {
            buzz(0, 0);
        }
    }
}
impl View for GamesPage {
    fn name(&self) -> &'static str {
        "gametools"
    }
    fn state(&self) -> String {
        format!("{}: {}", self.job(), self.picked.clone().unwrap_or_default())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.job() == "Speedrun timer" {
            match p.key {
                Key::Char(' ') | Key::Space if !p.again => {
                    self.press(a, ACT);
                    return true;
                }
                Key::Back | Key::Delete => {
                    self.press(a, SECOND);
                    return true;
                }
                _ => {}
            }
        }
        // The pad is being tested, so its presses aren't the page's.
        if p.pad && matches!(self.job(), "Button tester" | "Stick drift check") {
            // The button that goes back is tested too: twice in a row leaves.
            let twice = p.key == Key::Esc && a.t - std::mem::replace(&mut self.back_at, a.t) < 1.0;
            if !twice {
                return true;
            }
        }
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let job = self.job();
        let mut buttons = vec![];
        match job {
            "Stick drift check" => buttons.push((Some("repeat"), "Measure again".to_string(), Act::Tell(ACT))),
            "Vibration test" => {
                buttons.push((Some("zap"), "Soft".to_string(), Act::Tell(ACT)));
                buttons.push((Some("zap"), "Strong".to_string(), Act::Tell(SECOND)));
                buttons.push((Some("zap"), "Right only".to_string(), Act::Tell(THIRD)));
            }
            "What to play" => {
                for (k, m) in [(ACT, 15), (SECOND, 45), (THIRD, 120)] {
                    buttons.push((Some("gamepad-2"), format!("{m} min"), Act::Tell(k)));
                }
            }
            "Save backup" => buttons.push((Some("folder"), "Back up a folder".to_string(), Act::Tell(ACT))),
            "Speedrun timer" => {
                let label = if self.run.began.is_none() {
                    "Start"
                } else if self.run.done.is_none() {
                    "Split"
                } else {
                    "Finished"
                };
                buttons.push((Some("timer"), label.to_string(), Act::Tell(ACT)));
                buttons.push((Some("repeat"), "Start over".to_string(), Act::Tell(SECOND)));
                buttons.push((Some("list-checks"), format!("{} splits", self.run.parts), Act::Tell(THIRD)));
            }
            _ => {}
        }
        let y = a.page_head("Games and controller", JOBS[self.on].1, buttons);
        let wide = w - edge * 2.0;
        let names: Vec<String> = JOBS.iter().map(|j| j.0.to_string()).collect();
        let y = crate::lore::pages::chips(a, "gametool", edge, y, wide, &names, self.on, PICK, 3);
        a.ui.fallback = id(("page button", 0));
        if matches!(job, "Button tester" | "Stick drift check" | "Vibration test") {
            if !a.testing && a.in_front {
                self.pad = read_pad();
                a.ui.wake_at(a.t + 0.016);
            }
            if self.buzz_until > 0.0 && a.t > self.buzz_until {
                buzz(0, 0);
                self.buzz_until = 0.0;
            } else if self.buzz_until > 0.0 {
                a.ui.wake_at(self.buzz_until);
            }
            if !self.pad.there {
                a.g.text(
                    "Connect a controller. It shows up here as soon as you press something.",
                    edge,
                    y + 10.0 * u,
                    font(a.m(15.0, 20.0)),
                    wide,
                    QUIET,
                );
            }
        }
        match job {
            "Button tester" => {
                let size = a.m(56.0, 74.0);
                let top = y + 40.0 * u;
                for (i, (bit, name)) in BUTTONS.iter().enumerate() {
                    let x = edge + (i % 7) as f32 * (size + 12.0 * u);
                    let by = top + (i / 7) as f32 * (size + 12.0 * u);
                    let on = self.pad.buttons & bit != 0;
                    a.g.block(r(x, by, size, size), size / 2.0, if on { accent(1.0) } else { white(0.08) });
                    a.g.text(name, x, by + size / 2.0 - 10.0 * u, font(a.m(13.0, 17.0)).bold().centre(), size, white(0.95));
                }
                let below = top + 2.0 * (size + 12.0 * u) + 20.0 * u;
                let r_ = a.m(70.0, 95.0);
                for (k, s) in self.pad.sticks.iter().enumerate() {
                    let (cx, cy) = (edge + r_ + k as f32 * (r_ * 2.0 + 30.0 * u), below + r_);
                    a.g.ring(cx, cy, r_, 2.0 * u, white(0.25));
                    a.g.line(cx - r_, cy, cx + r_, cy, 1.0, white(0.12));
                    a.g.line(cx, cy - r_, cx, cy + r_, 1.0, white(0.12));
                    a.g.dot(cx + s.0 * r_, cy - s.1 * r_, 10.0 * u, accent(1.0));
                }
                for (k, t) in self.pad.triggers.iter().enumerate() {
                    let x = edge + 4.0 * r_ + 80.0 * u + k as f32 * 50.0 * u;
                    a.g.block(r(x, below, 30.0 * u, r_ * 2.0), 8.0 * u, white(0.08));
                    a.g.block(r(x, below + r_ * 2.0 * (1.0 - t), 30.0 * u, r_ * 2.0 * t), 8.0 * u, accent(1.0));
                    a.g.text(["LT", "RT"][k], x, below + r_ * 2.0 + 6.0 * u, font(a.m(12.0, 15.0)).centre(), 30.0 * u, QUIET);
                }
            }
            "Stick drift check" => {
                if self.pad.there && self.resting.len() < 240 {
                    self.resting.push(self.pad.sticks[0]);
                    self.resting.push(self.pad.sticks[1]);
                }
                let left: Vec<(f32, f32)> = self.resting.iter().step_by(2).copied().collect();
                let right: Vec<(f32, f32)> = self.resting.iter().skip(1).step_by(2).copied().collect();
                let mut cy = y + 40.0 * u;
                for (name, s) in [("Left stick", left), ("Right stick", right)] {
                    let (far, said) = drift(&s);
                    a.g.text(&format!("{name}: {:.1}% off centre", far * 100.0), edge, cy, font(a.m(18.0, 24.0)).bold(), wide, white(0.97));
                    a.g.text(said, edge, cy + a.m(28.0, 36.0), font(a.m(14.0, 18.0)), wide, QUIET);
                    cy += a.m(70.0, 90.0);
                }
            }
            "Speedrun timer" => {
                if self.best.is_none() {
                    let read: Vec<f64> = std::fs::read_to_string(Self::best_file(a, self.run.parts))
                        .unwrap_or_default()
                        .lines()
                        .filter_map(|l| l.parse().ok())
                        .collect();
                    self.best = Some(read);
                }
                if self.run.began.is_some() && self.run.done.is_none() {
                    a.ui.wake_at(a.t + 0.016);
                }
                let now = self.run.time(a.t);
                a.g.text(&watch(now), edge, y + 14.0 * u, font(a.m(56.0, 80.0)).bold().digits(), wide, white(0.98));
                let best = self.best.clone().filter(|b| b.len() == self.run.parts).unwrap_or_default();
                let mut cy = y + a.m(96.0, 130.0);
                let each = a.m(30.0, 40.0);
                for i in 0..self.run.parts {
                    let mine = self.run.splits.get(i).copied();
                    a.g.block(
                        r(edge, cy, wide.min(620.0 * u), each),
                        8.0 * u,
                        white(if i == self.run.splits.len() && self.run.began.is_some() { 0.12 } else { 0.05 }),
                    );
                    let f = font(a.m(14.0, 18.0)).digits();
                    a.g.text(&format!("Split {}", i + 1), edge + 14.0 * u, cy + each / 2.0 - 10.0 * u, f, 160.0 * u, white(0.9));
                    if let Some(t) = mine {
                        a.g.text(&watch(t), edge + 180.0 * u, cy + each / 2.0 - 10.0 * u, f, 160.0 * u, white(0.98));
                    }
                    if let Some(b) = best.get(i) {
                        let (said, colour) = match mine {
                            Some(t) if t <= *b => (format!("−{}", watch(b - t)), rgba(110, 220, 140, 1.0)),
                            Some(t) => (format!("+{}", watch(t - b)), rgba(240, 120, 110, 1.0)),
                            None => (watch(*b), QUIET),
                        };
                        a.g.text(&said, edge + 400.0 * u, cy + each / 2.0 - 10.0 * u, f, 180.0 * u, colour);
                    }
                    cy += each + 4.0 * u;
                }
            }
            "What to play" => {
                let said = match &self.picked {
                    Some(p) => format!("Play {p}."),
                    None => "Choose how long you have.".to_string(),
                };
                a.g.text(&said, edge, y + 30.0 * u, font(a.m(26.0, 36.0)).bold(), wide, white(0.98));
                if self.picked.is_some() {
                    let note = if self.minutes <= 20 {
                        "A short one: set an alarm so it stays short."
                    } else if self.minutes <= 60 {
                        "Enough for a few matches or one area."
                    } else {
                        "A proper session. Stand up once halfway."
                    };
                    a.g.text(note, edge, y + a.m(74.0, 96.0), font(a.m(14.0, 18.0)), wide, QUIET);
                }
            }
            "Save backup" => {
                a.g.text(
                    "Choose a game's save folder. A dated copy is kept beside the app's data; nothing in the game is changed.",
                    edge,
                    y + 10.0 * u,
                    font(a.m(14.0, 18.0)).lines(2),
                    wide.min(900.0 * u),
                    QUIET,
                );
                if a.t - self.copies.0 > 1.0 {
                    self.copies = (a.t, Self::saves(a));
                }
                let list = self.copies.1.clone();
                let mut cy = y + a.m(56.0, 70.0);
                let each = a.m(44.0, 58.0);
                for (i, p) in list.iter().take(12).enumerate() {
                    let card = r(edge, cy, wide.min(900.0 * u), each);
                    let key = id(("save copy", i));
                    a.ui.row = 10 + i as u32;
                    a.ui.put(&a.g, key, card, Act::Tell(ROW + i as u32));
                    a.g.block(card, 10.0 * u, white(if a.ui.lit(key) { 0.12 } else { 0.05 }));
                    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    a.g.text(&name, card.x + 16.0 * u, cy + each / 2.0 - 10.0 * u, font(a.m(13.5, 18.0)), card.w, white(0.95));
                    a.ring(key, card, 10.0 * u);
                    cy += each + 6.0 * u;
                }
            }
            "Install sizes" => {
                if self.sizes.is_none() {
                    let steam = if a.testing { a.data.join("steam") } else { crate::things::steam_root().unwrap_or_default() };
                    if a.testing {
                        self.sizes = Some(installs(&steam));
                    } else {
                        self.sizes = Some(vec![]);
                        a.in_background(move || {
                            let l = installs(&steam);
                            Box::new(move |a: &mut App| {
                                a.with_view::<GamesPage, _>(|v, _| (v.sizes, v.sized) = (Some(l), true));
                            })
                        });
                    }
                    self.sized = a.testing;
                }
                let list = self.sizes.clone().unwrap_or_default();
                if list.is_empty() {
                    let said = if self.sized { "No Steam games found." } else { "Looking…" };
                    a.g.text(said, edge, y + 10.0 * u, font(a.m(15.0, 20.0)), wide, QUIET);
                }
                let most = list.first().map_or(1, |l| l.1).max(1);
                self.body.follow(a, h - y);
                let at = self.body.scroll.at;
                self.body.begin(a, y);
                let top = y - at;
                let each = a.m(40.0, 52.0);
                let width = wide.min(1100.0 * u);
                for (i, (name, size, _)) in list.iter().enumerate() {
                    let cy = top + i as f32 * (each + 6.0 * u);
                    let card = r(edge, cy, width, each);
                    let key = id(("install", i));
                    a.ui.row = 10 + i as u32;
                    a.ui.put(&a.g, key, card, Act::None);
                    self.body.at(key, cy - top, cy - top + each + 6.0 * u);
                    if cy > h || card.bottom() < y - each {
                        continue;
                    }
                    a.g.block(card, 8.0 * u, white(if a.ui.lit(key) { 0.1 } else { 0.04 }));
                    a.g.block(r(card.x, cy, width * (*size as f32 / most as f32), each), 8.0 * u, accent(0.28));
                    a.g.text(
                        name,
                        card.x + 14.0 * u,
                        cy + each / 2.0 - 10.0 * u,
                        font(a.m(13.5, 18.0)).weight(700),
                        width * 0.7,
                        white(0.97),
                    );
                    a.g.text(
                        &super::disk::size(*size),
                        card.right() - 120.0 * u,
                        cy + each / 2.0 - 10.0 * u,
                        font(a.m(13.0, 17.0)).digits(),
                        110.0 * u,
                        white(0.9),
                    );
                    a.ring(key, card, 8.0 * u);
                }
                let all = list.len() as f32 * (each + 6.0 * u);
                self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
                self.body.end(a, &self.hints(a));
                return;
            }
            _ => {}
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            ACT | SECOND | THIRD => {
                match self.job() {
                    "Stick drift check" => self.resting.clear(),
                    "Vibration test" => {
                        let (low, high) = match n {
                            ACT => (12000, 12000),
                            SECOND => (65000, 45000),
                            _ => (0, 50000),
                        };
                        if !a.testing {
                            buzz(low, high);
                        }
                        self.buzz_until = a.t + 0.6;
                    }
                    "Speedrun timer" => match n {
                        ACT => {
                            let was_done = self.run.done.is_some();
                            self.run.split(a.t);
                            if !was_done && self.run.done.is_some() {
                                self.keep_best(a);
                            }
                        }
                        SECOND => self.run.reset(),
                        _ => {
                            self.run.parts = self.run.parts % 10 + 1;
                            self.best = None;
                            self.run.reset();
                        }
                    },
                    "What to play" => {
                        self.minutes = [15, 45, 120][(n - ACT) as usize];
                        self.pick_game(a);
                    }
                    "Save backup" => {
                        let Some(from) = a.os.choose("Choose a game's save folder", true, &[], false, None).into_iter().next() else {
                            return;
                        };
                        let name = Path::new(&from).file_name().unwrap_or_default().to_string_lossy().into_owned();
                        if Self::saves_folder(a).starts_with(&from) {
                            return a.toasts.problem("That folder holds the copies themselves. Choose the game's own save folder.");
                        }
                        let to = Self::saves_folder(a).join(format!("{} {name}", stamp(a.now)));
                        a.toasts.plain("Copying…");
                        a.in_background(move || {
                            let copied = copy_tree(Path::new(&from), &to);
                            Box::new(move |a: &mut App| match copied {
                                Ok(n) => {
                                    a.toasts.plain(format!("Saved a copy: {}.", amount(n as usize, "file")));
                                    a.sound(Sound::Saved);
                                }
                                Err(e) => a.toasts.problem(format!("It couldn't be copied: {e}")),
                            })
                        });
                    }
                    _ => {}
                }
                a.sound(Sound::Tick);
            }
            n if n >= ROW => {
                if let Some(p) = Self::saves(a).get((n - ROW) as usize) {
                    a.os.reveal(p);
                }
            }
            n if n >= PICK => {
                self.on = (n - PICK) as usize % JOBS.len();
                self.resting.clear();
                self.body = Default::default();
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_run_is_split_and_finished() {
        let mut r = Run { parts: 2, ..Default::default() };
        r.split(10.0);
        r.split(15.0);
        r.split(22.5);
        r.split(30.0);
        assert_eq!(r.splits, vec![5.0, 12.5]);
        assert_eq!((r.done, r.time(100.0)), (Some(12.5), 12.5));
        assert_eq!(watch(75.5), "1:15.50");
    }
    #[test]
    fn drift_and_manifests() {
        assert!(drift(&[(0.01, 0.0)]).1.starts_with("Fine"));
        assert!(drift(&[(0.3, 0.0)]).1.starts_with("Drifting"));
        let m = "\"AppState\"\n{\n\t\"name\"\t\t\"A Game\"\n\t\"SizeOnDisk\"\t\t\"1048576\"\n}";
        assert_eq!(manifest(m), Some(("A Game".to_string(), 1048576)));
    }
}
