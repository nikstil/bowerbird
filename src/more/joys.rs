//! Short drills for your eye and hand, and a few small things for fun.
use super::reports::Dice;
use crate::{app::*, boxes::Form, gfx::*, pages::*, sounds::Sound, ui::*};

const PICK: u32 = 100;
const ACT: u32 = 1;
const SECOND: u32 = 2;
const EDIT: u32 = 3;
const ANSWER: u32 = 200;

pub const JOBS: [(&str, &str); 9] = [
    ("Value guess drill", "How light is it, from 1 (black) to 9 (white)?"),
    ("Colour match drill", "Mix the colour you see."),
    ("Angle guess drill", "Estimate the angle."),
    ("Reaction time", "Press as soon as it turns green."),
    ("Gesture timer", "Reference pictures on a timer."),
    ("Dice roller", "Any dice, with history."),
    ("Coin flip", "For hard choices."),
    ("Wheel of choice", "Spin between your options."),
    ("Drawing prompt", "A subject, a mood and a constraint."),
];
const SUBJECTS: [&str; 16] = [
    "a street vendor",
    "an old lift",
    "a hand holding keys",
    "a city from below",
    "a sleeping dog",
    "a market stall",
    "a robot arm",
    "a staircase",
    "someone waiting for a train",
    "a kitchen at night",
    "a broken umbrella",
    "a lighthouse keeper",
    "a bird's nest",
    "a pair of boots",
    "a radio tower",
    "a fish tank",
];
const MOODS: [&str; 10] = ["quiet", "tense", "warm", "lonely", "playful", "heavy", "bright", "eerie", "calm", "rushed"];
const LIMITS: [&str; 10] = [
    "in three values only",
    "with one light source",
    "using only straight lines",
    "in ten minutes",
    "with two colours",
    "seen from above",
    "without outlines",
    "as a poster",
    "in silhouette",
    "filling the whole frame",
];
const GESTURE: [u32; 4] = [30, 60, 120, 300];
const DICE: [usize; 7] = [6, 20, 4, 8, 10, 12, 100];

/// The grey for a step from 1 to 9.
pub fn grey(step: u32) -> u8 {
    ((step.clamp(1, 9) - 1) as f32 / 8.0 * 240.0 + 8.0) as u8
}
/// How close a guess was, out of 100.
pub fn closeness(a: [f32; 3], b: [f32; 3]) -> u32 {
    let hue = {
        let d = (a[0] - b[0]).abs() % 360.0;
        d.min(360.0 - d) / 180.0
    };
    let off = hue * b[1] * 0.6 + (a[1] - b[1]).abs() * 0.5 + (a[2] - b[2]).abs() * 0.8;
    (100.0 - off * 100.0).clamp(0.0, 100.0) as u32
}
fn hsv(h: f32, s: f32, v: f32) -> Colour {
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let (r_, g_, b_) = match (h / 60.0) as u32 % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    [r_ + m, g_ + m, b_ + m, 1.0]
}
pub struct JoysPage {
    on: usize,
    seed: Dice,
    /// The question, what was said about the last answer, and the score.
    target: u32,
    said: String,
    right: u32,
    asked: u32,
    colour: [f32; 3],
    mine: [f32; 3],
    ready_at: f64,
    green: Option<f64>,
    best: Option<f64>,
    rolls: Vec<String>,
    options: Vec<String>,
    spin: (f64, f32, f32),
    pictures: Vec<String>,
    shown: usize,
    gesture: usize,
    /// Which dice are rolled.
    dice: usize,
    until: f64,
    body: Body,
}
impl JoysPage {
    pub fn new(which: Option<&str>, seed: u64) -> JoysPage {
        let on = which.and_then(|w| JOBS.iter().position(|j| j.0 == w)).unwrap_or(0);
        let mut p = JoysPage {
            on,
            seed: Dice(seed),
            target: 5,
            said: String::new(),
            right: 0,
            asked: 0,
            colour: [200.0, 0.5, 0.7],
            mine: [0.0, 0.5, 0.5],
            ready_at: 0.0,
            green: None,
            best: None,
            rolls: vec![],
            options: ["Sketch", "Blender", "Game", "Walk"].iter().map(|s| s.to_string()).collect(),
            spin: (0.0, 0.0, 0.0),
            pictures: vec![],
            shown: 0,
            gesture: 1,
            dice: 0,
            until: 0.0,
            body: Default::default(),
        };
        p.next_question();
        p
    }
    fn job(&self) -> &'static str {
        JOBS[self.on].0
    }
    fn next_question(&mut self) {
        match self.job() {
            "Value guess drill" => self.target = 1 + self.seed.roll(9) as u32,
            "Colour match drill" => {
                self.colour =
                    [self.seed.roll(360) as f32, 0.15 + self.seed.roll(80) as f32 / 100.0, 0.25 + self.seed.roll(70) as f32 / 100.0];
                self.mine = [0.0, 0.5, 0.5];
            }
            "Angle guess drill" => self.target = 5 + self.seed.roll(171) as u32,
            "Drawing prompt" => {
                self.said = format!(
                    "Draw {}, feeling {}, {}.",
                    SUBJECTS[self.seed.roll(16)],
                    MOODS[self.seed.roll(10)],
                    LIMITS[self.seed.roll(10)]
                );
            }
            _ => {}
        }
    }
    fn answer(&mut self, a: &mut App, guess: u32) {
        let off = guess.abs_diff(self.target);
        let good = if self.job() == "Angle guess drill" { off <= 5 } else { off == 0 };
        self.asked += 1;
        if good {
            self.right += 1;
        }
        let unit = if self.job() == "Angle guess drill" { "°" } else { "" };
        self.said = if off == 0 {
            format!("Exactly {}{unit}.", self.target)
        } else {
            format!("It was {}{unit}; you were {off}{unit} off.", self.target)
        };
        a.sound(if good { Sound::Tick } else { Sound::Untick });
        self.next_question();
    }
}
impl View for JoysPage {
    fn name(&self) -> &'static str {
        "joys"
    }
    fn state(&self) -> String {
        format!("{}: {} ({} of {}) {}", self.job(), self.said, self.right, self.asked, self.rolls.first().cloned().unwrap_or_default())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if let Key::Char(c @ '1'..='9') = p.key
            && self.job() == "Value guess drill"
        {
            self.answer(a, c as u32 - '0' as u32);
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let job = self.job();
        let score = if self.asked > 0 { format!("{} of {}", self.right, self.asked) } else { String::new() };
        let mut buttons = vec![];
        match job {
            "Colour match drill" => buttons.push((Some("check"), "That's it".to_string(), Act::Tell(ACT))),
            "Reaction time" => buttons.push((Some("zap"), "Start".to_string(), Act::Tell(ACT))),
            "Gesture timer" => {
                buttons.push((Some("folder"), "Pictures".to_string(), Act::Tell(ACT)));
                buttons.push((Some("timer"), format!("{} s each", GESTURE[self.gesture]), Act::Tell(SECOND)));
            }
            "Dice roller" => {
                buttons.push((Some("zap"), "Roll".to_string(), Act::Tell(ACT)));
                buttons.push((Some("settings"), format!("d{}", DICE[self.dice]), Act::Tell(SECOND)));
            }
            "Coin flip" => buttons.push((Some("zap"), "Flip".to_string(), Act::Tell(ACT))),
            "Wheel of choice" => {
                buttons.push((Some("zap"), "Spin".to_string(), Act::Tell(ACT)));
                buttons.push((Some("pencil"), "Options".to_string(), Act::Tell(EDIT)));
            }
            "Drawing prompt" => buttons.push((Some("repeat"), "Another".to_string(), Act::Tell(ACT))),
            _ => {}
        }
        let y = a.page_head("Drills and small joys", JOBS[self.on].1, buttons);
        let wide = w - edge * 2.0;
        let names: Vec<String> = JOBS.iter().map(|j| j.0.to_string()).collect();
        let y = crate::lore::pages::chips(a, "joy", edge, y, wide, &names, self.on, PICK, 3);
        a.ui.fallback = id(("page button", 0));
        if !score.is_empty() {
            a.g.text(&score, w - edge - 120.0 * u, y, font(a.m(18.0, 24.0)).bold().digits(), 120.0 * u, white(0.9));
        }
        let big = font(a.m(26.0, 36.0)).bold();
        let mid = font(a.m(15.0, 20.0));
        let room_h = h - y - 80.0 * u;
        match job {
            "Value guess drill" => {
                let s = (room_h * 0.6).min(340.0 * u);
                // On a middle grey, so the guess isn't helped by the background.
                a.g.block(r(edge, y, s * 1.6, s), 14.0 * u, rgba(128, 128, 128, 1.0));
                let g = grey(self.target);
                a.g.block(r(edge + s * 0.45, y + s * 0.18, s * 0.7, s * 0.64), 8.0 * u, rgba(g, g, g, 1.0));
                let bw = a.m(44.0, 58.0);
                let by = y + s + 18.0 * u;
                a.ui.row = 20;
                for k in 1..=9u32 {
                    let r_ = r(edge + (k - 1) as f32 * (bw + 8.0 * u), by, bw, bw);
                    a.small(id(("value", k)), r_, &k.to_string(), None, false, Act::Tell(ANSWER + k));
                }
                a.g.text(&self.said, edge, by + bw + 14.0 * u, mid, wide, white(0.9));
            }
            "Colour match drill" => {
                let s = (room_h * 0.42).min(220.0 * u);
                a.g.block(r(edge, y, s, s), 14.0 * u, hsv(self.colour[0], self.colour[1], self.colour[2]));
                a.g.block(r(edge + s + 20.0 * u, y, s, s), 14.0 * u, hsv(self.mine[0], self.mine[1], self.mine[2]));
                let mut by = y + s + 18.0 * u;
                let bh = a.m(36.0, 46.0);
                for (row, (name, step)) in [("Hue", 10.0), ("Strength", 0.05), ("Value", 0.05)].iter().enumerate() {
                    a.ui.row = 20 + row as u32;
                    a.g.text(name, edge, by + bh / 2.0 - 9.0 * u, mid, 120.0 * u, white(0.9));
                    for (k, (label, sign)) in [("− −", -3.0), ("−", -1.0), ("+", 1.0), ("+ +", 3.0)].iter().enumerate() {
                        let r_ = r(edge + 120.0 * u + k as f32 * (bh * 1.6 + 8.0 * u), by, bh * 1.6, bh);
                        let code = ANSWER + 100 + (row * 4 + k) as u32;
                        a.small(id(("mix", row, k)), r_, label, None, false, Act::Tell(code));
                        let _ = (step, sign);
                    }
                    by += bh + 8.0 * u;
                }
                a.g.text(&self.said, edge, by + 6.0 * u, mid, wide, white(0.9));
            }
            "Angle guess drill" => {
                let s = (room_h * 0.55).min(320.0 * u);
                let (cx, cy) = (edge + s, y + s * 0.85);
                let base = 180.0 - self.target as f32;
                let turn = (self.target % 7) as f32 * 11.0;
                let at = |deg: f32| (cx + deg.to_radians().cos() * s * 0.8, cy - deg.to_radians().sin() * s * 0.8);
                let (p, q) = (at(base - (180.0 - self.target as f32) + turn), at(turn + self.target as f32));
                a.g.line(cx, cy, p.0, p.1, 4.0 * u, white(0.95));
                a.g.line(cx, cy, q.0, q.1, 4.0 * u, white(0.95));
                let bw = a.m(58.0, 76.0);
                let by = cy + s * 0.22;
                a.ui.row = 20;
                for (k, off) in [-30i32, -14, -7, 0, 7, 14, 30].iter().enumerate() {
                    // The choices are spread around the answer, shifted so the middle one isn't a giveaway.
                    let shift = ((self.target * 7) % 5) as i32 * 7 - 14;
                    let v = (self.target as i32 + off + shift).clamp(1, 179);
                    let r_ = r(edge + k as f32 * (bw + 8.0 * u), by, bw, a.m(38.0, 50.0));
                    a.small(id(("angle", k)), r_, &format!("{v}°"), None, false, Act::Tell(ANSWER + v as u32));
                }
                a.g.text(&self.said, edge, by + a.m(52.0, 66.0), mid, wide, white(0.9));
            }
            "Reaction time" => {
                let area = r(edge, y, wide.min(900.0 * u), room_h * 0.6);
                if self.ready_at > 0.0 && self.green.is_none() {
                    if a.t >= self.ready_at {
                        self.green = Some(a.t);
                    } else {
                        a.ui.wake_at(self.ready_at);
                    }
                }
                let colour = if self.green.is_some() {
                    rgba(60, 200, 100, 1.0)
                } else if self.ready_at > 0.0 {
                    rgba(200, 70, 70, 1.0)
                } else {
                    white(0.08)
                };
                a.ui.row = 20;
                let key = id("reaction pad");
                a.ui.put(&a.g, key, area, Act::Tell(ACT));
                a.g.block(area, 18.0 * u, colour);
                let t = if self.green.is_some() {
                    "Now!"
                } else if self.ready_at > 0.0 {
                    "Wait…"
                } else {
                    "Press to start"
                };
                a.g.text(t, area.x, area.cy() - 20.0 * u, big.centre(), area.w, white(0.97));
                a.g.text(&self.said, edge, area.bottom() + 14.0 * u, mid, wide, white(0.9));
            }
            "Gesture timer" => {
                if self.pictures.is_empty() {
                    a.g.text(
                        "Choose a folder or some reference pictures. Each shows for a set time, then the next.",
                        edge,
                        y + 10.0 * u,
                        mid.lines(3),
                        wide.min(800.0 * u),
                        QUIET,
                    );
                } else {
                    if a.t >= self.until {
                        self.shown = (self.shown + 1) % self.pictures.len();
                        self.until = a.t + GESTURE[self.gesture] as f64;
                        a.sound(Sound::Tick);
                    }
                    a.ui.wake_at((a.t + 0.25).min(self.until));
                    let src = a.pics.file(&self.pictures[self.shown]);
                    let area = r(edge, y, wide, room_h);
                    if let Some(p) = a.pics.get(&src, crate::pics::Size::Page) {
                        a.g.whole(&p, area, 1.0, (0.5, 0.0));
                    }
                    let left = (self.until - a.t).max(0.0);
                    a.g.text(&format!("{:.0}", left.ceil()), w - edge - 100.0 * u, y + 36.0 * u, big.digits(), 100.0 * u, white(0.95));
                }
            }
            "Dice roller" | "Coin flip" => {
                if let Some(first) = self.rolls.first() {
                    a.g.text(first, edge, y + 30.0 * u, font(a.m(64.0, 90.0)).bold(), wide, white(0.98));
                    let rest = self.rolls.iter().skip(1).take(20).cloned().collect::<Vec<_>>().join("   ");
                    a.g.text(&rest, edge, y + a.m(140.0, 180.0), mid.digits(), wide, QUIET);
                }
            }
            "Wheel of choice" => {
                let n = self.options.len().max(1);
                let radius = (room_h * 0.48).min(280.0 * u);
                let (cx, cy) = (edge + radius + 10.0 * u, y + radius + 10.0 * u);
                let (start, from, to) = self.spin;
                let k = ((a.t - start) / 2.4).clamp(0.0, 1.0) as f32;
                let turned = from + (to - from) * (1.0 - (1.0 - k).powi(3));
                if k < 1.0 && start > 0.0 {
                    a.ui.wake_at(a.t + 0.008);
                }
                for (i, name) in self.options.iter().enumerate() {
                    let a0 = turned + i as f32 / n as f32 * 360.0;
                    let mid_a = (a0 + 180.0 / n as f32).to_radians();
                    let tint = hsv((i as f32 * 360.0 / n as f32 + 200.0) % 360.0, 0.55, 0.75);
                    // Many thin spokes, so the edge stays round.
                    let span = 360.0 / n as f32;
                    let steps = (span / 1.6).ceil() as u32;
                    let wide_ = radius * 0.05;
                    for s in 0..=steps {
                        let d = (a0 + (s as f32 / steps as f32 * (span - 1.6)) + 0.8).to_radians();
                        let end = radius - wide_ / 2.0;
                        a.g.line(cx, cy, cx + d.cos() * end, cy + d.sin() * end, wide_, tint);
                    }
                    let tx = cx + mid_a.cos() * radius * 0.62;
                    let ty = cy + mid_a.sin() * radius * 0.62;
                    a.g.text(name, tx - 70.0 * u, ty - 10.0 * u, font(a.m(14.0, 18.0)).bold().centre(), 140.0 * u, white(0.98));
                }
                a.g.ring(cx, cy, radius, 3.0 * u, white(0.5));
                a.g.dot(cx, cy, 16.0 * u, white(0.97));
                a.g.line(cx + radius + 26.0 * u, cy, cx + radius - 6.0 * u, cy, 8.0 * u, white(0.97));
                if k >= 1.0 && start > 0.0 {
                    let at = (360.0 - turned % 360.0) % 360.0;
                    let i = (at / (360.0 / n as f32)) as usize % n;
                    self.said = self.options[i].clone();
                    a.g.text(&self.said, cx + radius + 60.0 * u, cy - 20.0 * u, big, wide - radius * 2.0 - 80.0 * u, white(0.98));
                }
            }
            "Drawing prompt" => {
                a.g.text(&self.said, edge, y + 30.0 * u, big.lines(4), wide.min(900.0 * u), white(0.98));
            }
            _ => {}
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            ACT => match self.job() {
                "Colour match drill" => {
                    let score = closeness(self.mine, self.colour);
                    self.asked += 1;
                    if score >= 85 {
                        self.right += 1;
                    }
                    self.said = format!("{score} out of 100.");
                    a.sound(if score >= 85 { Sound::Tick } else { Sound::Untick });
                    self.next_question();
                }
                "Reaction time" => match self.green.take() {
                    Some(g) => {
                        let ms = (a.t - g) * 1000.0;
                        if self.best.is_none_or(|b| ms < b) {
                            self.best = Some(ms);
                        }
                        self.said = format!("{ms:.0} ms. Best: {:.0} ms.", self.best.unwrap_or(ms));
                        self.ready_at = 0.0;
                        a.sound(Sound::Select);
                    }
                    None if self.ready_at > 0.0 => {
                        self.said = "Too soon. Press to try again.".into();
                        self.ready_at = 0.0;
                        a.sound(Sound::Untick);
                    }
                    None => {
                        self.ready_at = a.t + 1.2 + self.seed.roll(2500) as f64 / 1000.0;
                        self.said.clear();
                    }
                },
                "Gesture timer" => {
                    let found = a.os.choose("Choose reference pictures", false, &[crate::paintshop::PICTURES], true, None);
                    if !found.is_empty() {
                        self.pictures = found;
                        let mut i = self.pictures.len();
                        while i > 1 {
                            i -= 1;
                            self.pictures.swap(i, self.seed.roll(i + 1));
                        }
                        self.shown = 0;
                        self.until = a.t + GESTURE[self.gesture] as f64;
                    }
                }
                "Dice roller" => {
                    let sides = DICE[self.dice];
                    let v = 1 + self.seed.roll(sides);
                    self.rolls.insert(0, v.to_string());
                    self.rolls.truncate(30);
                    a.sound(Sound::Select);
                }
                "Coin flip" => {
                    self.rolls.insert(0, if self.seed.roll(2) == 0 { "Heads".into() } else { "Tails".into() });
                    self.rolls.truncate(30);
                    a.sound(Sound::Select);
                }
                "Wheel of choice" => {
                    let from = self.spin.2 % 360.0;
                    self.spin = (a.t.max(0.001), from, from + 1440.0 + self.seed.roll(360) as f32);
                    self.said.clear();
                    a.sound(Sound::Select);
                }
                _ => {
                    self.next_question();
                    a.sound(Sound::Tick);
                }
            },
            SECOND => {
                if self.job() == "Dice roller" {
                    self.dice = (self.dice + 1) % DICE.len();
                } else {
                    self.gesture = (self.gesture + 1) % GESTURE.len();
                }
                a.sound(Sound::Tick);
            }
            EDIT => {
                let now = self.options.join("\n");
                a.open(Form::new("wheel options", "What's on the wheel", "Use them").icon("pencil").fill("One per line", &now, 8).save(
                    |a, f| {
                        let o: Vec<String> = f.text(0).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).take(16).collect();
                        if o.len() < 2 {
                            return Err("Write at least two, one per line.".into());
                        }
                        a.with_view::<JoysPage, _>(|p, _| p.options = o);
                        Ok(())
                    },
                ));
            }
            n if n >= ANSWER + 100 => {
                let code = (n - ANSWER - 100) as usize;
                let (row, k) = (code / 4, code % 4);
                let sign = [-3.0, -1.0, 1.0, 3.0][k];
                match row {
                    0 => self.mine[0] = (self.mine[0] + sign * 10.0).rem_euclid(360.0),
                    1 => self.mine[1] = (self.mine[1] + sign * 0.05).clamp(0.0, 1.0),
                    _ => self.mine[2] = (self.mine[2] + sign * 0.05).clamp(0.0, 1.0),
                }
                a.sound(Sound::Tick);
            }
            n if n >= ANSWER => self.answer(a, n - ANSWER),
            n if n >= PICK => {
                self.on = (n - PICK) as usize % JOBS.len();
                self.said.clear();
                self.rolls.clear();
                (self.right, self.asked) = (0, 0);
                self.ready_at = 0.0;
                self.green = None;
                self.next_question();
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
    fn greys_and_scores() {
        assert_eq!((grey(1), grey(9)), (8, 248));
        assert_eq!(closeness([10.0, 0.5, 0.5], [10.0, 0.5, 0.5]), 100);
        assert!(closeness([190.0, 0.5, 0.5], [10.0, 0.8, 0.5]) < 50);
        let mut p = JoysPage::new(Some("Angle guess drill"), 3);
        assert!((5..=175).contains(&p.target));
        p.next_question();
    }
}
