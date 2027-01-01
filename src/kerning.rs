//! The kerning game: space a word by hand, then see how close you came to the spacing its type designer made.
use crate::{app::*, gfx::*, sounds::Sound, ui::*};

/// Words with pairs that are hard to space, and the fonts of Windows they're set in.
const WORDS: [&str; 20] = [
    "AVATAR",
    "Wolf",
    "Typography",
    "LATVIA",
    "Yesterday",
    "WAVY",
    "Toyota",
    "Valley",
    "Fjord",
    "AWAY",
    "Lyrical",
    "Tokyo",
    "PAYTON",
    "Kerning",
    "Voyage",
    "Atelier",
    "Tally",
    "Wyvern",
    "Bauhaus",
    "Vienna",
];
const FACES: [&str; 5] = ["Georgia", "Times New Roman", "Segoe UI", "Arial", "Palatino Linotype"];

#[derive(serde::Serialize, serde::Deserialize, Default)]
#[serde(default)]
struct Record {
    best: u32,
    played: u32,
    total: u32,
}

pub struct KerningPage {
    round: u32,
    seed: u64,
    /// Where each letter's left edge is, as parts of the letter size, from the first one's.
    yours: Vec<f32>,
    truth: Vec<f32>,
    widths: Vec<f32>,
    on: usize,
    held: Option<f32>,
    /// The score of this word, once it's checked.
    score: Option<u32>,
    begun: bool,
    record: Record,
}

/// How far off you were, as a score out of 100: a mistake of a tenth of the letter size on every letter gives 0.
pub fn score(yours: &[f32], truth: &[f32]) -> u32 {
    let inner = yours.len().saturating_sub(2);
    if inner == 0 {
        return 100;
    }
    let off: f32 = (1..=inner).map(|i| (yours[i] - truth[i]).abs()).sum::<f32>() / inner as f32;
    (100.0 - off * 1000.0).clamp(0.0, 100.0).round() as u32
}

fn word(round: u32, seed: u64) -> (&'static str, &'static str) {
    let n = seed.wrapping_add(u64::from(round).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    (WORDS[(n % WORDS.len() as u64) as usize], FACES[((n >> 8) % FACES.len() as u64) as usize])
}

impl App {
    pub fn open_kerning(&mut self) {
        self.s.add("kerning");
        let record = crate::base::kept_in(&self.data.join("kerning.json"));
        let seed = self.now.unsigned_abs();
        self.open(KerningPage {
            round: 0,
            seed,
            yours: vec![],
            truth: vec![],
            widths: vec![],
            on: 1,
            held: None,
            score: None,
            begun: false,
            record,
        });
    }
}

impl KerningPage {
    /// Takes a new word: where the font puts its letters, then each but the first and last moved somewhere near.
    fn set(&mut self, a: &mut App) {
        let (text, face) = word(self.round, self.seed);
        let family = a.g.family(face);
        let size = 200.0;
        let t = font(size).family(family);
        let letters: Vec<String> = text.chars().map(String::from).collect();
        self.widths = letters.iter().map(|l| a.g.wide(l, t) / size).collect();
        self.truth = a.g.letter_places(text, t).iter().map(|x| x / size).collect();
        let mut x = self.seed ^ u64::from(self.round + 1).wrapping_mul(0x2545_F491_4F6C_DD1D);
        self.yours = self.truth.clone();
        let n = self.yours.len();
        for i in 1..n.saturating_sub(1) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            // Up to about a tenth of the letter size either way, and never right on.
            let off = ((x % 160) as f32 - 80.0) / 1000.0;
            self.yours[i] += off + 0.025f32.copysign(off);
        }
        self.on = 1;
        self.score = None;
        self.held = None;
    }
    fn check(&mut self, a: &mut App) {
        if self.score.is_some() {
            self.round += 1;
            self.set(a);
            return;
        }
        let s = score(&self.yours, &self.truth);
        self.score = Some(s);
        let r = &mut self.record;
        r.played += 1;
        r.total += s;
        let best = s > r.best;
        r.best = r.best.max(s);
        let _ = crate::base::keep_in(&a.data.join("kerning.json"), r);
        a.sound(if best && r.played > 1 { Sound::Saved } else { Sound::Tick });
    }
    fn nudge(&mut self, by: f32) {
        if self.score.is_none()
            && let Some(x) = self.yours.get_mut(self.on)
        {
            *x += by;
        }
    }
}

/// Where the word starts on screen and how large its letters are.
fn place(a: &App, widths: &[f32], truth: &[f32]) -> (f32, f32, f32) {
    let long = truth.last().copied().unwrap_or(0.0) + widths.last().copied().unwrap_or(0.0);
    let size = (a.g.w * 0.72 / long.max(0.5)).min(a.g.h * 0.24);
    ((a.g.w - long * size) / 2.0, a.g.h * 0.46 - size * 0.66, size)
}

impl View for KerningPage {
    fn name(&self) -> &'static str {
        "kerning"
    }
    fn state(&self) -> String {
        let (w, f) = word(self.round, self.seed);
        format!("{w} in {f}, letter {}, score {:?}, best {}", self.on, self.score, self.record.best)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.set(a);
            a.ui.want = Some(id("kern word"));
        }
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let (text, face) = word(self.round, self.seed);
        let r_ = &self.record;
        let count = if r_.played == 0 { String::new() } else { format!("Best {}   Average {}", r_.best, r_.total / r_.played) };
        let y = a.page_head("Kerning game", &count, vec![]);
        a.g.text(
            &format!("Space “{text}” so it looks even. It's set in {face}. Drag a letter, or pick one with Up and Down and move it with Left and Right."),
            a.edge(),
            y + 4.0 * u,
            font(a.m(13.0, 17.0)).lines(2),
            w - a.edge() * 2.0,
            QUIET,
        );
        let family = a.g.family(face);
        let (x0, top, size) = place(a, &self.widths, &self.truth);
        let t = font(size).family(family);
        let letters: Vec<String> = text.chars().map(String::from).collect();
        a.ui.row = 3;
        let whole = r(x0 - 20.0 * u, top, self.truth.last().copied().unwrap_or(0.0) * size + 200.0 * u, size * 1.33);
        a.ui.put(&a.g, id("kern word"), whole, Act::None).mouse_only = false;
        for (i, l) in letters.iter().enumerate() {
            let x = x0 + self.yours.get(i).copied().unwrap_or(0.0) * size;
            let fixed = i == 0 || i + 1 == letters.len();
            if self.score.is_some() {
                let truth = x0 + self.truth[i] * size;
                let v = a.g.words(l, t, size * 3.0);
                a.g.say(&v, truth, top, rgba(120, 220, 150, 0.75));
            }
            let v = a.g.words(l, t, size * 3.0);
            a.g.say(&v, x, top, if fixed { white(0.55) } else { white(0.95) });
            if i == self.on && self.score.is_none() && !fixed {
                let bar = r(x, top + size * 1.3, self.widths[i] * size, 5.0 * u);
                a.g.block(bar, 2.5 * u, accent(1.0));
            }
        }
        let mid = top + size * 1.4;
        if let Some(s) = self.score {
            let said = match s {
                95.. => "A type designer's eye.",
                85..=94 => "Very close.",
                70..=84 => "Good. Look at the green letters to see the difference.",
                _ => "Look at the gaps: they should feel equal in area, not in width.",
            };
            let big = a.g.words(&format!("{s}"), font(a.m(40.0, 72.0)).bold().centre(), w);
            a.g.say(&big, 0.0, mid, white(1.0));
            let small = a.g.words(said, font(a.m(13.0, 18.0)).centre(), w);
            a.g.say(&small, 0.0, mid + big.h, QUIET);
        }
        a.ui.row = 4;
        let label = if self.score.is_some() { "Next word" } else { "Check" };
        let bw = a.m(160.0, 200.0);
        a.pill(id("kern check"), ((w - bw) / 2.0, h - a.m(120.0, 150.0)), label, Some("check"), bw, true, Act::Tell(1));
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, _n: u32) {
        self.check(a);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !a.ui.is(id("kern word")) {
            return false;
        }
        let step = if p.shift { 0.02 } else { 0.004 };
        let last = self.yours.len().saturating_sub(2);
        match p.key {
            Key::Left => self.nudge(-step),
            Key::Right => self.nudge(step),
            Key::Up if self.on > 1 => self.on -= 1,
            Key::Down if self.on < last => self.on += 1,
            Key::Enter => self.check(a),
            _ => return false,
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let (x0, top, size) = place(a, &self.widths, &self.truth);
        match m {
            Mouse::Down(x, y) if self.score.is_none() && y > top && y < top + size * 1.4 => {
                let n = self.yours.len();
                let hit = (1..n.saturating_sub(1)).find(|i| {
                    let left = x0 + self.yours[*i] * size;
                    x >= left && x < left + self.widths[*i] * size
                });
                if let Some(i) = hit {
                    self.on = i;
                    self.held = Some(x - (x0 + self.yours[i] * size));
                    a.ui.set(id("kern word"));
                }
                self.held.is_some()
            }
            Mouse::Move(x, _) if self.held.is_some() => {
                let grab = self.held.unwrap_or(0.0);
                if let Some(v) = self.yours.get_mut(self.on) {
                    *v = (x - grab - x0) / size;
                }
                true
            }
            Mouse::Up(..) if self.held.is_some() => {
                self.held = None;
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scoring() {
        let truth = [0.0, 0.5, 1.0, 1.5];
        assert_eq!(score(&truth, &truth), 100);
        assert_eq!(score(&[0.0, 0.52, 0.98, 1.5], &truth), 80);
        assert_eq!(score(&[0.0, 0.9, 0.2, 1.5], &truth), 0);
    }
}
