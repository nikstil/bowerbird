//! Where the studio has ideas of its own: you say in words how a sound should be, pick one of its relatives, mix two sets, or let the sound
//! check put things right.

use super::bench::{COUNT, Made};
use super::check::{TOO_ALIKE, Trouble};
use super::draw::{Bars, Wave, draw_bars, tint};
use super::effects::points;
use super::knobs::{Dice, Recipe};
use super::listen::{Heard, alike, shade};
use super::packs::{self, PACKS};
use super::page::{SOUNDS_FROM, Studio, sound_name};
use super::words::{self, TRY};
use crate::base::Within;
use crate::field::{Did, Field};
use crate::{app::*, base::capital, gfx::*, pages::*, sounds::*, ui::*};

pub const SAY: u32 = 2000;
const SAY_DO: u32 = 2001;
pub const FIX: u32 = 2002;
pub const MIX: u32 = 2003;
const KIN_NEW: u32 = 2004;
const FAR_FROM: u32 = 2010;
const KIN_FROM: u32 = 2020;
const WORDS_FROM: u32 = 2040;
const STARS_FROM: u32 = 2100;
const FIX_FROM: u32 = 2200;
/// Under which number the workbench makes the relatives.
pub const KIN_EAR: u64 = 3000;
const KIN: usize = 9;
/// How far from the sound they are, and how many of them are made of something else altogether.
const FAR: [(&str, f32, usize); 3] = [("Close", 0.28, 0), ("Further", 0.55, 2), ("Wild", 0.95, 4)];

/// The line where you say what you want, and what came of it.
#[derive(Default)]
pub struct Say {
    pub(super) field: Field,
    at: R,
    pub on: bool,
    pull: bool,
    /// It was done, and nothing new was typed since. Ctrl+Z then means the sound, not the words.
    sent: bool,
    reply: Option<(bool, String)>,
}
/// A sound that's like the chosen one, but not the same.
pub struct Kin {
    recipe: Recipe,
    made: Option<Made>,
    wave: Wave,
}
#[derive(Default)]
pub struct Family {
    list: Vec<Kin>,
    of: Option<usize>,
    /// The one you listened to last.
    on: Option<usize>,
    far: usize,
}
/// Between the sounds as they were and the set that took their place.
pub struct Mix {
    pub names: (String, String),
    pub from: Vec<Recipe>,
    pub to: Vec<Recipe>,
    pub part: f32,
    /// At which change of the workbench this was true.
    pub turn: u64,
    pub at: R,
}

fn kin_id(k: usize) -> u64 {
    id(("studio kin", k))
}
fn star_id(i: usize) -> u64 {
    id(("studio star", i))
}
/// What sets a sound apart from another one, in two words at most.
fn differs(a: &Heard, b: &Heard) -> String {
    let mut l: Vec<(f32, &str)> = vec![];
    let mut add = |by: f32, least: f32, more: &'static str, less: &'static str| {
        if by.abs() > least {
            l.push((by.abs() / least, if by > 0.0 { more } else { less }));
        }
    };
    add((b.ms / a.ms.max(1.0)).ln(), 0.2, "longer", "shorter");
    add((b.bright / a.bright.max(1.0)).ln(), 0.14, "brighter", "darker");
    add(b.wide - a.wide, 0.12, "wider", "narrower");
    add(b.sharp - a.sharp, 0.16, "sharper", "softer");
    l.sort_by(|a, b| b.0.total_cmp(&a.0));
    l.truncate(2);
    match l[..] {
        [] => "Almost the same".into(),
        [x] => capital(x.1),
        _ => capital(&format!("{}, {}", l[0].1, l[1].1)),
    }
}

/* ---------- Saying it in words ---------- */

impl Studio {
    pub(super) fn draw_words(&mut self, a: &mut App, x: f32, top: f32, wide: f32) -> f32 {
        let (u, at) = (a.u, self.body.scroll.at);
        let (high, size) = (a.m(46.0, 66.0), a.m(14.0, 20.0));
        if self.say.field.hint.is_empty() {
            self.say.field = Field::new(
                "",
                if self.at.is_some() {
                    "Say how it should sound, like: warmer, shorter and a little wooden"
                } else {
                    "Say how all of them should sound, like: softer and more glassy"
                },
                false,
            );
        }
        a.ui.row += 1;
        let key = id("studio say");
        let b = r(x, top - at, wide, high);
        a.ui.put(&a.g, key, b, Act::Tell(SAY));
        self.body.at(key, b.y + at - self.top, b.bottom() + at - self.top);
        self.say.on = a.ui.focus == key;
        let on = self.say.on && !a.ui.off;
        let k = a.ui.ease(
            key ^ 3,
            if on {
                1.0
            } else if a.ui.hot(key) {
                0.6
            } else {
                0.0
            },
            0.14,
        );
        a.g.glass(b, 16.0 * u, white(0.09 + 0.07 * k), 0.14);
        if on {
            a.g.frame(b.grow(-0.75 * a.dpi), 15.0 * u, 1.5 * a.dpi, white(0.85));
        }
        let s = size * 1.1;
        a.g.icon("wand-sparkles", b.x + 18.0 * u, b.cy() - s / 2.0, s, 2.0, mix(QUIET, tint(0.5, 1.0), k));
        let full = !self.say.field.text.trim().is_empty();
        let go = if full { a.pill_width("Do it", true) + 8.0 * u } else { 0.0 };
        let t = r(b.x + 18.0 * u + s + 14.0 * u, b.cy() - size * 0.725, b.w - s - 50.0 * u - go, size * 1.45);
        self.say.at = t;
        let mut f = std::mem::take(&mut self.say.field);
        a.draw_field(&mut f, t, size, on);
        self.say.field = f;
        if full {
            let ph = a.m(38.0, 56.0);
            a.pill(
                id("studio do it"),
                (b.right() - go + 6.0 * u, b.cy() - ph / 2.0),
                "Do it",
                Some("corner-down-left"),
                0.0,
                true,
                Act::Tell(SAY_DO),
            );
        }
        let mut y = b.bottom() + at + 10.0 * u;
        let small = font(a.m(12.5, 16.0));
        if let Some((good, t)) = &self.say.reply {
            let s = small.size * 1.1;
            a.g.icon(
                if *good { "check" } else { "circle-help" },
                x + 4.0 * u,
                y - at + small.size * 0.12,
                s,
                2.4,
                if *good { tint(0.95, 1.0) } else { SOON },
            );
            y += a.g.text(t, x + 4.0 * u + s + 9.0 * u, y - at, small, wide - s - 13.0 * u, white(0.86)).1 + 10.0 * u;
        }
        a.ui.row += 1;
        let l: Vec<Choice> = TRY.iter().enumerate().map(|(i, t)| (None, capital(t), false, Act::Tell(WORDS_FROM + i as u32))).collect();
        y += a.choices("studio words", x, y - at, wide, &l);
        for i in 0..TRY.len() {
            let key = id(("studio words", i));
            if let Some(q) = a.ui.spot(key).map(|s| s.r) {
                self.body.at(key, q.y + at - self.top, q.bottom() + at - self.top);
            }
        }
        y - top
    }
    /// Does what was said, to the chosen sound or to all of them.
    pub(super) fn tell(&mut self, a: &mut App, text: &str) {
        let text = text.trim().trim_end_matches('.').to_string();
        if text.is_empty() {
            return a.sound(Sound::End);
        }
        let l: Vec<usize> = self.at.map_or((0..COUNT).collect(), |i| vec![i]);
        let mut all = vec![];
        let mut said = None;
        for i in l {
            let was = a.bench.recipe(i);
            // Its own note is only needed for one, to bring it to another.
            let sound = self.at.and(self.made[i].as_ref()).map(|m| points(&m.pcm, m.gain)).unwrap_or_default();
            let t = words::tell(&was, &text, &sound);
            if t.recipe != was {
                all.push((i, Some(t.recipe.clone())));
            }
            said.get_or_insert(t);
        }
        let Some(t) = said else { return };
        let strange = (!t.unknown.is_empty())
            .then(|| format!("I don't know {} yet.", t.unknown.iter().map(|w| format!("“{w}”")).collect::<Vec<_>>().join(" or ")));
        let done = (!t.done.is_empty()).then(|| format!("{}.", capital(&t.done.join(", "))));
        self.say.reply = Some(match (done, strange) {
            (Some(d), None) => (true, d),
            (Some(d), Some(s)) => (true, format!("{d} {s}")),
            (None, s) => (
                false,
                format!(
                    "{} Try words like warmer, shorter, wooden or a bit of echo.",
                    s.unwrap_or("That says nothing about a sound.".into())
                ),
            ),
        });
        a.ui.moving = true;
        if all.is_empty() {
            return a.sound(if t.done.is_empty() { Sound::Problem } else { Sound::End });
        }
        let which: Vec<usize> = all.iter().map(|x| x.0).collect();
        a.bench.change(all, &format!("“{text}”"), None);
        self.play = true;
        self.remake(a, &which);
    }
    /// The keys while the line has the focus. None: they mean what they always do.
    pub(super) fn say_key(&mut self, a: &mut App, p: Press) -> Option<bool> {
        if !self.say.on {
            return None;
        }
        match p.key {
            Key::Enter => {
                if !p.again {
                    let t = self.say.field.text.clone();
                    self.tell(a, &t);
                    self.say.sent = true;
                    let n = self.say.field.text.len();
                    self.say.field.set(0, false);
                    self.say.field.set(n, true);
                }
                Some(true)
            }
            Key::Esc if !self.say.field.text.is_empty() => {
                self.say.field = Field::default();
                self.say.reply = None;
                a.sound(Sound::Cancel);
                Some(true)
            }
            Key::Esc | Key::Up | Key::Down | Key::Tab => None,
            Key::Char('z' | 'y') if p.ctrl && self.say.sent => None,
            _ if p.pad => None,
            _ => {
                let mut f = std::mem::take(&mut self.say.field);
                let did = f.key(p, &mut a.os, a.t);
                self.say.field = f;
                self.say.sent &= did != Did::Changed;
                Some(match did {
                    Did::Nothing => {
                        matches!(p.key, Key::Back | Key::Delete | Key::Char(_) | Key::Space | Key::Left | Key::Right) && !p.ctrl && !p.alt
                    }
                    Did::Line(..) => false,
                    _ => true,
                })
            }
        }
    }
    pub(super) fn say_text(&mut self, a: &App, t: &str) {
        if self.say.on {
            self.say.sent = false;
            self.say.field.put(t);
            self.say.field.blink = a.t;
        }
    }
    pub(super) fn say_mouse(&mut self, a: &mut App, m: &Mouse) -> bool {
        let size = a.m(14.0, 20.0);
        let (x, y, more) = match *m {
            Mouse::Down(x, y) => {
                self.say.pull = false;
                let key = id("studio say");
                if y < self.top || !self.say.at.grow(14.0 * a.u).has(x, y) || a.ui.under(x, y).is_none_or(|s| s.id != key) {
                    return false;
                }
                a.ui.set(key);
                self.say.on = true;
                self.say.pull = true;
                (x, y, false)
            }
            Mouse::Move(x, y) if self.say.pull => (x, y, true),
            Mouse::Move(..) => return false,
            Mouse::Up(..) => return std::mem::take(&mut self.say.pull),
        };
        let mut f = std::mem::take(&mut self.say.field);
        a.click_field(&mut f, self.say.at, size, x, y, more);
        self.say.field = f;
        true
    }

    /* ---------- Relatives ---------- */

    /// Nine sounds that are like the chosen one as it is now.
    fn breed(&mut self, a: &mut App) {
        let Some(i) = self.at else { return };
        let was = a.bench.recipe(i);
        let (_, far, others) = FAR[self.family.far];
        let mut dice = Dice(a.now as u64 ^ (a.t * 1000.0) as u64 ^ i as u64);
        self.family.on = None;
        self.family.of = Some(i);
        self.family.list = (0..KIN)
            .map(|k| {
                // The last ones keep the gesture and change the instrument.
                let recipe = if k + others >= KIN {
                    let p = &PACKS[(dice.next() * PACKS.len() as f32) as usize % PACKS.len()];
                    packs::sound(p, SOUNDS[i].0).relative(far * 0.5, &mut dice)
                } else {
                    was.relative(far, &mut dice)
                };
                a.bench.try_out(KIN_EAR + k as u64, i, recipe.clone(), None);
                Kin { recipe, made: None, wave: Wave::default() }
            })
            .collect();
    }
    pub(super) fn kin_come(&mut self, a: &App, k: usize, m: Made) {
        if let Some(x) = self.family.list.get_mut(k) {
            if let Some(l) = &m.look {
                x.wave.set(a.t, &l.lines, l.secs);
            }
            x.made = Some(m);
        }
    }
    fn play_kin(&mut self, a: &mut App, k: usize) {
        self.family.on = Some(k);
        let Some(m) = self.family.list.get(k).and_then(|x| x.made.as_ref()) else { return };
        a.audio.hear(m.pcm.clone(), m.gain, (1.0, 0.0, 1.0), true);
        if let Some(l) = &m.look {
            self.wave.set(a.t, &l.lines, l.secs);
        }
        self.kin_plays = Some((a.t, m.secs(), k));
        a.ui.moving = true;
    }
    pub(super) fn draw_ideas(&mut self, a: &mut App, x: f32, top: f32, wide: f32) -> f32 {
        if self.family.of != self.at {
            self.breed(a);
        }
        let (u, at) = (a.u, self.body.scroll.at);
        let mut y = top + self.draw_words(a, x, top, wide) + 24.0 * u;
        // The heading, how far, and nine others.
        let head = font(a.m(14.0, 19.0)).weight(600);
        let names: Vec<&str> = FAR.iter().map(|f| f.0).collect();
        let others = a.pill_width("Nine others", true);
        let cw = a.choices_width(&names) + 4.0 * u;
        let one = wide > a.g.wide("Or pick one of its relatives", head) + cw + others + 60.0 * u;
        let t = a.g.text("Or pick one of its relatives", x, y - at + a.m(5.0, 9.0), head, wide, white(0.95));
        a.ui.row += 1;
        if !one {
            y += t.1 + 12.0 * u;
        }
        let from = if one { x + wide - others - 12.0 * u - cw } else { x };
        let l: Vec<Choice> =
            FAR.iter().enumerate().map(|(i, f)| (None, f.0.to_string(), i == self.family.far, Act::Tell(FAR_FROM + i as u32))).collect();
        let row = a.ui.row;
        let high = a.choices("studio far", from, y - at, cw + 40.0 * u, &l);
        a.ui.row = row;
        let ph = a.m(38.0, 56.0);
        let key = id("studio nine");
        a.pill(key, (from + cw + 12.0 * u, y - at + (high - ph) / 2.0), "Nine others", Some("dices"), 0.0, false, Act::Tell(KIN_NEW));
        self.body.at(key, y - self.top, y + ph - self.top);
        y += high.max(ph) + 14.0 * u;
        // The cards.
        let (per, gap) = (if wide > 620.0 * a.dpi { 3 } else { 2 }, 12.0 * u);
        let bw = (wide - gap * (per - 1) as f32) / per as f32;
        let bh = ((a.g.h - self.top) / 3.6).within(a.m(74.0, 96.0), a.m(112.0, 150.0));
        let small = font(a.m(11.5, 14.5));
        let now = self.at.map(|i| a.bench.recipe(i));
        let heard = self.at.and_then(|i| self.made[i].as_ref()?.look.as_ref().map(|l| l.heard.clone()));
        if a.ui.keys
            && let Some(k) = (0..KIN).find(|k| a.ui.focus == kin_id(*k))
            && self.family.on != Some(k)
        {
            self.play_kin(a, k);
        }
        for k in 0..self.family.list.len() {
            let b = r(x + (k % per) as f32 * (bw + gap), y - at + (k / per) as f32 * (bh + gap), bw, bh);
            let key = kin_id(k);
            if k % per == 0 {
                a.ui.row += 1;
            }
            a.ui.put(&a.g, key, b, Act::Tell(KIN_FROM + k as u32));
            self.body.at(key, b.y + at - self.top, b.bottom() + at - self.top);
            let on = self.family.on == Some(k);
            let used = now.as_ref() == Some(&self.family.list[k].recipe);
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.14);
            let sel = a.ui.ease(key ^ 5, (on || used) as u8 as f32, 0.2);
            a.g.glass(b, 18.0 * u, mix(GLASS, GLASS_HOT, hot.max(sel * 0.7)), 0.1 + 0.3 * sel);
            let q = r(b.x + 18.0 * u, b.y + 12.0 * u, b.w - 36.0 * u, b.h - 26.0 * u - small.size * 1.4);
            let kin = &self.family.list[k];
            let (lines, moves) = kin.wave.now(a.t);
            let head = self.kin_plays.filter(|p| p.2 == k).map(|p| ((a.t - p.0) as f32 / p.1.max(0.02)).min(1.0));
            draw_bars(
                a,
                &lines,
                q,
                &Bars { wide: (3.0 * u).max(1.6), gap: (2.2 * u).max(1.2), alpha: 0.6 + 0.4 * hot.max(sel), part: (0.0, 1.0), head },
            );
            if moves {
                a.ui.moving = true;
            }
            let ty = b.bottom() - 10.0 * u - small.size * 1.33;
            let right = if used {
                "In use"
            } else if on {
                "Press again to use it"
            } else {
                ""
            };
            let rw = if right.is_empty() {
                0.0
            } else {
                a.g.text(right, b.x, ty, small.weight(600).right(), b.w - 18.0 * u, white(0.95)).0 + 12.0 * u
            };
            let say = match (&heard, kin.made.as_ref().and_then(|m| m.look.as_ref())) {
                (Some(h), Some(l)) => differs(h, &l.heard),
                _ => "Making it…".into(),
            };
            a.g.text(&say, b.x + 18.0 * u, ty, small.lines(1), (b.w - 36.0 * u - rw).max(20.0), QUIET);
            a.ring(key, b, 18.0 * u);
        }
        y + self.family.list.len().div_ceil(per) as f32 * (bh + gap) - top
    }

    /* ---------- Mixing two sets ---------- */

    /// Remembers what was there before a set, so the two can be mixed.
    pub(super) fn mix_from(&mut self, a: &App, was: (String, Vec<Recipe>)) {
        let to = if a.bench.set.is_empty() { "As they came".to_string() } else { a.bench.set.clone() };
        self.mix = (was.0 != to).then(|| Mix {
            names: (was.0, to),
            from: was.1,
            to: (0..COUNT).map(|i| a.bench.recipe(i)).collect(),
            part: 1.0,
            turn: a.bench.turns,
            at: R::default(),
        });
    }
    pub(super) fn draw_mix(&mut self, a: &mut App, x: f32, top: f32, wide: f32) -> f32 {
        if self.mix.as_ref().is_none_or(|m| m.turn != a.bench.turns) {
            self.mix = None;
            return 0.0;
        }
        let (u, at) = (a.u, self.body.scroll.at);
        let Some(m) = &mut self.mix else { return 0.0 };
        let key = id("studio mix");
        a.ui.row += 1;
        let b = r(x, top - at, wide, a.m(48.0, 66.0));
        a.ui.put(&a.g, key, b, Act::Tell(MIX));
        self.body.at(key, b.y + at - self.top, b.bottom() + at - self.top);
        let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.14);
        a.g.glass(b, 18.0 * u, mix(GLASS, GLASS_HOT, hot * 0.6), 0.12);
        let t = font(a.m(12.5, 16.5)).weight(600);
        let pad = 20.0 * u;
        let (lw, rw) = (a.g.wide(&m.names.0, t).min(wide * 0.26), a.g.wide(&m.names.1, t).min(wide * 0.26));
        let ty = b.cy() - t.size * 0.68;
        a.g.text(&m.names.0, b.x + pad, ty, t.lines(1), lw + 2.0, white(0.5 + 0.5 * (1.0 - m.part)));
        a.g.text(&m.names.1, b.right() - pad - rw, ty, t.lines(1), rw + 2.0, white(0.5 + 0.5 * m.part));
        let line = r(b.x + pad + lw + 22.0 * u, b.cy() - 3.0 * u, b.w - pad * 2.0 - lw - rw - 44.0 * u, 6.0 * u);
        m.at = line;
        a.g.block(line, 3.0 * u, white(0.16));
        let k = a.ui.ease(key ^ 7, m.part, 0.08);
        let px = line.x + line.w * k;
        a.g.blend(
            r(line.x, line.y, line.w * k, line.h),
            3.0 * u,
            (line.x, line.y),
            (line.right(), line.y),
            &[(0.0, tint(0.0, 1.0)), (1.0, tint(0.7, 1.0))],
        );
        a.g.lamp(px, line.cy(), 26.0 * u, white(0.1 + 0.16 * hot));
        a.g.dot(px, line.cy(), (8.0 + 2.0 * hot) * u, white(1.0));
        a.ring(key, b, 18.0 * u);
        b.h + 14.0 * u
    }
    pub(super) fn mix_to(&mut self, a: &mut App, part: f32) {
        let Some(m) = &mut self.mix else { return };
        let part = (part.within(0.0, 1.0) * 20.0).round() / 20.0;
        if part == m.part {
            return;
        }
        m.part = part;
        let l = (0..COUNT).map(|i| (i, Some(m.from[i].toward(&m.to[i], part)))).collect();
        let name = match (part * 100.0).round() as i32 {
            0 => m.names.0.clone(),
            100 => m.names.1.clone(),
            n => format!("{}% {}", n, m.names.1),
        };
        a.bench.change(l, "Mixing two sets", Some(id("studio mix")));
        // The sounds as they came have no name of their own.
        a.bench.set = if a.bench.any_changed() && name != "As they came" { name } else { String::new() };
        m.turn = a.bench.turns;
        self.play = true;
        self.remake(a, &(0..COUNT).collect::<Vec<_>>());
    }
    pub(super) fn mix_step(&mut self, a: &mut App, up: bool) {
        let Some(p) = self.mix.as_ref().map(|m| m.part) else { return };
        if (up && p >= 1.0) || (!up && p <= 0.0) {
            return a.sound(Sound::End);
        }
        self.mix_to(a, p + if up { 0.1 } else { -0.1 });
    }

    /* ---------- The sound check ---------- */

    fn all_heard(&self) -> Option<Vec<Heard>> {
        self.made.iter().map(|m| m.as_ref()?.look.as_ref().map(|l| l.heard.clone())).collect()
    }
    /// Has the workbench repair one sound, or everything it finds.
    fn fix(&mut self, a: &mut App, only: Option<usize>) {
        let Some(l) = self.all_heard().filter(|_| !self.fixing) else { return a.sound(Sound::End) };
        self.fixing = true;
        a.bench.mend(l, only);
        a.ui.moving = true;
    }
    /// The workbench is done with repairing.
    pub(super) fn fixed(&mut self, a: &mut App) {
        let Some(m) = a.bench.mended.take() else { return };
        self.fixing = false;
        if m.recipes.is_empty() {
            a.toasts.problem("That needs your ears. Try another set, or its relatives under Ideas.");
            return;
        }
        let which: Vec<usize> = m.recipes.iter().map(|x| x.0).collect();
        let say = match m.say.len() {
            1 => m.say[0].clone(),
            n => format!("{n} things repaired. Ctrl+Z takes it back."),
        };
        a.bench.change(m.recipes.into_iter().map(|(i, r)| (i, Some(r))).collect(), "What the sound check repaired", None);
        self.play = self.at.is_some();
        self.remake(a, &which);
        a.toasts.with("wrench", say, Act::None);
    }
    /// Where each sound lies on the map: low sounds left, high ones right, short ones above. They push each other away, so every name can
    /// be read.
    fn place_stars(&mut self, l: &[Heard], w: f32, h: f32, name: f32) {
        let range = |v: &dyn Fn(&Heard) -> f32| l.iter().map(v).fold((f32::MAX, f32::MIN), |m, x| (m.0.min(x), m.1.max(x)));
        let (x, y) = (|s: &Heard| s.bright.max(20.0).ln(), |s: &Heard| (s.ms + 30.0).ln());
        let (rx, ry) = (range(&x), range(&y));
        let part = |v: f32, r: (f32, f32)| if r.1 - r.0 < 1e-3 { 0.5 } else { (v - r.0) / (r.1 - r.0) };
        let mut p: Vec<(f32, f32)> = l.iter().map(|s| (part(x(s), rx) * (w - name), part(y(s), ry) * h)).collect();
        let (near_x, near_y) = (name * 1.02, h * 0.088);
        for _ in 0..140 {
            for i in 0..p.len() {
                for j in 0..i {
                    let (dx, dy) = (p[i].0 - p[j].0, p[i].1 - p[j].1);
                    let (ox, oy) = (near_x - dx.abs(), near_y - dy.abs());
                    if ox > 0.0 && oy > 0.0 {
                        // Out of each other's way where it's shortest.
                        if oy < ox {
                            let s = if dy == 0.0 { 1.0 } else { dy.signum() } * oy * 0.25;
                            p[i].1 = (p[i].1 + s).within(0.0, h);
                            p[j].1 = (p[j].1 - s).within(0.0, h);
                        } else {
                            let s = if dx == 0.0 { 1.0 } else { dx.signum() } * ox * 0.25;
                            p[i].0 = (p[i].0 + s).within(0.0, w - name);
                            p[j].0 = (p[j].0 - s).within(0.0, w - name);
                        }
                    }
                }
            }
        }
        self.stars = p.into_iter().map(|q| (q.0 / w, q.1 / h)).collect();
    }
    pub(super) fn draw_check(&mut self, a: &mut App, x: f32, top: f32, wide: f32) -> f32 {
        let (u, at) = (a.u, self.body.scroll.at);
        let beside = wide > 760.0 * a.dpi;
        let gap = 16.0 * u;
        let lw = if beside { (wide * 0.36).within(a.m(250.0, 330.0), a.m(330.0, 520.0)) } else { wide };
        let mw = if beside { wide - lw - gap } else { wide };
        let mh = (a.g.h - self.top - 84.0 * u).within(a.m(230.0, 320.0), a.m(420.0, 760.0));
        let row = a.ui.row;
        let (map, list) =
            (r(x, top - at, mw, mh), if beside { r(x + mw + gap, top - at, lw, mh) } else { r(x, top - at + mh + gap, lw, 0.0) });
        self.draw_map(a, map);
        a.ui.row = if beside { row } else { a.ui.row };
        let used = self.draw_findings(a, list);
        a.ui.row += 8;
        if beside { mh.max(used) } else { mh + gap + used }
    }
    fn draw_map(&mut self, a: &mut App, b: R) {
        let (u, at) = (a.u, self.body.scroll.at);
        a.g.glass(b, 22.0 * u, GLASS, 0.12);
        let small = font(a.m(11.5, 14.5));
        let pad = 22.0 * u;
        a.g.text(
            "The further apart two sounds are, the easier you can tell them apart.",
            b.x + pad,
            b.y + 14.0 * u,
            small.lines(2),
            b.w - pad * 2.0,
            QUIET,
        );
        let q = r(b.x + pad, b.y + 58.0 * u, b.w - pad * 2.0, b.h - 108.0 * u);
        let dim = white(0.42);
        a.g.text("Low", b.x + pad, b.bottom() - 14.0 * u - small.size * 1.3, small, 200.0, dim);
        a.g.text("High", b.x + pad, b.bottom() - 14.0 * u - small.size * 1.3, small.right(), b.w - pad * 2.0, dim);
        let Some(l) = self.all_heard() else { return };
        let name = font(a.m(11.5, 15.0)).weight(600);
        let widest = (0..COUNT).map(|i| a.g.wide(&sound_name(i), name)).fold(0.0, f32::max) + 24.0 * u;
        let size = (q.w.round(), q.h.round(), a.bench.turns);
        if self.stars_for != size || self.stars.len() != COUNT {
            self.place_stars(&l, q.w, q.h, widest);
            self.stars_for = size;
        }
        // It stays where it is while the window grows, and glides when a sound changes.
        let p: Vec<(f32, f32)> = (0..COUNT)
            .map(|i| {
                (q.x + a.ui.ease(star_id(i) ^ 1, self.stars[i].0, 0.5) * q.w, q.y + a.ui.ease(star_id(i) ^ 2, self.stars[i].1, 0.5) * q.h)
            })
            .collect();
        for i in 0..COUNT {
            for j in 0..i {
                let s = alike(&l[i], &l[j]);
                if s > 0.2 {
                    let k = ((s - 0.2) / (TOO_ALIKE - 0.2)).within(0.0, 1.0);
                    let c = if s > TOO_ALIKE { LATE } else { white(0.04 + 0.26 * k * k) };
                    a.g.line(p[i].0, p[i].1, p[j].0, p[j].1, (1.0 + 1.6 * k) * u.max(0.7), c);
                }
            }
        }
        if a.ui.keys
            && let Some(i) = (0..COUNT).find(|i| a.ui.focus == star_id(*i))
            && self.star != Some(i)
        {
            self.star = Some(i);
            self.play_made(a, i, false, None, true);
        }
        let row = a.ui.row;
        for i in 0..COUNT {
            let (key, (sx, sy)) = (star_id(i), p[i]);
            let label = sound_name(i);
            let t = a.g.words(&label, name, 400.0 * u);
            let at_all = r(sx - 13.0 * u, sy - 15.0 * u, t.w + 34.0 * u, 30.0 * u);
            // From left to right within a band, and down to the next one.
            a.ui.row = row + 1 + (self.stars[i].1 * 6.99) as u32;
            a.ui.put(&a.g, key, at_all, Act::Tell(STARS_FROM + i as u32));
            self.body.at(key, at_all.y + at - self.top, at_all.bottom() + at - self.top);
            let bad = self.found.iter().any(|f| f.sound == i);
            let plays = self.head_of(a, i).map_or(0.0, |k| 1.0 - k);
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key) || self.star == Some(i)) as u8 as f32, 0.14);
            let c = if bad { LATE } else { tint(shade(l[i].bright), 1.0) };
            let rad = (4.5 + ((l[i].loud + 26.0) / 14.0).within(0.0, 1.0) * 4.5) * u;
            a.g.lamp(sx, sy, rad * (3.6 + 5.0 * plays + hot), [c[0], c[1], c[2], 0.24 + 0.34 * plays + 0.1 * hot]);
            if plays > 0.0 {
                a.g.ring(sx, sy, rad * (1.4 + 2.6 * (1.0 - plays)), 1.5 * u, [c[0], c[1], c[2], plays]);
            }
            a.g.dot(sx, sy, rad, c);
            a.g.say(&t, sx + 16.0 * u, sy - t.h / 2.0, white(0.7 + 0.3 * hot));
            a.ring(key, at_all, 15.0 * u);
        }
        a.ui.row = row + 8;
    }
    /// What was looked at and what was found, with a button for each trouble.
    fn draw_findings(&mut self, a: &mut App, b: R) -> f32 {
        let (u, at) = (a.u, self.body.scroll.at);
        let (big, small) = (font(a.m(15.0, 21.0)).weight(700), font(a.m(12.5, 16.0)));
        let pad = 22.0 * u;
        let ready = self.all_heard().is_some();
        let n = self.found.len();
        let least = 0.0f32.max(b.h);
        // How high it gets is known from the last time.
        let high = self.findings_high.max(least);
        a.g.glass(r(b.x, b.y, b.w, high), 22.0 * u, GLASS, 0.12);
        let mut y = b.y + 18.0 * u;
        let (icon, c, say) = if !ready {
            ("ear", QUIET, "Listening…".to_string())
        } else if n == 0 {
            ("circle-check", tint(0.95, 1.0), "Everything's in order".to_string())
        } else {
            ("circle-alert", LATE, if n == 1 { "One thing to repair".to_string() } else { format!("{n} things to repair") })
        };
        let s = big.size * 1.25;
        a.g.icon(icon, b.x + pad, y + big.size * 0.05, s, 2.0, c);
        y += a.g.text(&say, b.x + pad + s + 12.0 * u, y, big, b.w - pad * 2.0 - s, white(1.0)).1 + 12.0 * u;
        if n > 0 {
            a.ui.row += 1;
            let key = id("studio fix all");
            let p = a.pill(
                key,
                (b.x + pad, y),
                if self.fixing {
                    "Repairing…"
                } else if n == 1 {
                    "Repair it"
                } else {
                    "Repair everything"
                },
                Some("wrench"),
                0.0,
                true,
                Act::Tell(FIX),
            );
            self.body.at(key, p.y + at - self.top, p.bottom() + at - self.top);
            y += p.h + 16.0 * u;
        }
        type Kind = (&'static str, fn(&Trouble) -> bool);
        const KINDS: [Kind; 5] = [
            ("They start at once", |t| matches!(t, Trouble::Late | Trouble::Silent)),
            ("They're about as loud as each other", |t| matches!(t, Trouble::Loud | Trouble::Soft)),
            ("None of them is sharp", |t| matches!(t, Trouble::Sharp)),
            ("None gets in the way of the next one", |t| matches!(t, Trouble::Long)),
            ("You can tell them all apart", |t| matches!(t, Trouble::Alike(_))),
        ];
        for (title, fits) in KINDS {
            let l: Vec<(usize, String)> =
                self.found.iter().enumerate().filter(|(_, f)| fits(&f.what)).map(|(i, f)| (i, f.say.clone())).collect();
            let s = small.size * 1.15;
            if l.is_empty() {
                a.g.icon("check", b.x + pad + 2.0 * u, y + small.size * 0.1, s, 2.4, if ready { tint(0.95, 0.9) } else { white(0.3) });
                y +=
                    a.g.text(
                        title,
                        b.x + pad + s + 14.0 * u,
                        y,
                        small.lines(2),
                        b.w - pad * 2.0 - s - 14.0 * u,
                        white(if ready { 0.86 } else { 0.5 }),
                    )
                    .1 + 11.0 * u;
                continue;
            }
            for (i, say) in l {
                a.ui.row += 1;
                let wide = a.pill_width("Repair", false);
                let room = b.w - pad * 2.0 - s - 14.0 * u - wide - 12.0 * u;
                let t = a.g.words(&say, small.lines(3), room);
                let ph = a.m(38.0, 56.0);
                let line = t.h.max(ph);
                a.g.icon("circle-alert", b.x + pad + 2.0 * u, y + (line - s) / 2.0, s, 2.2, LATE);
                a.g.say(&t, b.x + pad + s + 14.0 * u, y + (line - t.h) / 2.0, white(0.92));
                let key = id(("studio fix", i));
                a.pill(key, (b.right() - pad - wide, y + (line - ph) / 2.0), "Repair", None, 0.0, false, Act::Tell(FIX_FROM + i as u32));
                self.body.at(key, y + at - self.top, y + line + at - self.top);
                y += line + 11.0 * u;
            }
        }
        self.findings_high = y + 8.0 * u - b.y;
        high
    }

    /// Presses that belong to all this.
    pub(super) fn idea(&mut self, a: &mut App, n: u32) {
        match n {
            SAY => a.ui.want = Some(id("studio say")),
            SAY_DO => {
                let t = self.say.field.text.clone();
                self.tell(a, &t);
            }
            FIX => self.fix(a, self.at),
            KIN_NEW => {
                a.sound(Sound::Options);
                self.breed(a);
            }
            2010..2013 => {
                self.family.far = (n - FAR_FROM) as usize;
                a.sound(Sound::Choose);
                self.breed(a);
            }
            2020..2030 => {
                let k = (n - KIN_FROM) as usize;
                let Some(r) = self.family.list.get(k).map(|x| x.recipe.clone()) else { return };
                if self.family.on == Some(k) && Some(&r) != self.at.map(|i| a.bench.recipe(i)).as_ref() {
                    self.change(a, "One of its relatives", None, |x| *x = r.clone());
                } else {
                    self.play_kin(a, k);
                }
            }
            2040..2100 => {
                if let Some(t) = TRY.get((n - WORDS_FROM) as usize) {
                    self.tell(a, t);
                }
            }
            2100..2200 => {
                let i = (n - STARS_FROM) as usize;
                if self.star == Some(i) {
                    self.star = None;
                    self.press(a, SOUNDS_FROM + i as u32 + 1);
                } else {
                    self.star = Some(i);
                    self.play_made(a, i, false, None, true);
                }
            }
            // Hear what the slider made.
            MIX => self.play_now(a),
            FIX_FROM.. => {
                if let Some(f) = self.found.get((n - FIX_FROM) as usize) {
                    let i = f.sound;
                    self.fix(a, Some(i));
                }
            }
            _ => {}
        }
    }
}
