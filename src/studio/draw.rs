//! What the studio draws: waves, dials, the tone curve and the envelope. Colours say how high a sound is: low is
//! warm, high is cool.

use super::effects::curve;
use super::knobs::{Knob, L, Layer, M, Recipe, Unit};
use super::listen::{Line, shade};
use crate::base::Within;
use crate::{app::*, gfx::*, ui::*};

pub fn tint(shade: f32, alpha: f32) -> Colour {
    const STOPS: [(f32, Colour); 6] = [
        (0.0, rgba(255, 112, 88, 1.0)),
        (0.28, rgba(255, 170, 96, 1.0)),
        (0.5, rgba(255, 142, 196, 1.0)),
        (0.68, rgba(176, 152, 255, 1.0)),
        (0.84, rgba(112, 190, 255, 1.0)),
        (1.0, rgba(140, 246, 232, 1.0)),
    ];
    let k = STOPS.iter().rposition(|s| s.0 <= shade).unwrap_or(0).min(STOPS.len() - 2);
    let (a, b) = (STOPS[k], STOPS[k + 1]);
    let mut c = mix(a.1, b.1, ((shade - a.0) / (b.0 - a.0)).within(0.0, 1.0));
    c[3] = alpha;
    c
}
/// The tone of one line of a picture as a colour. Most sounds are neither all low nor all high, so the middle gets more room.
fn line_tint(tone: f32, alpha: f32) -> Colour {
    tint(tone.within(0.0, 1.0).powf(0.6), alpha)
}

/* ---------- Waves ---------- */

/// A wave that glides into another one when its sound changes.
#[derive(Default)]
pub struct Wave {
    from: Vec<Line>,
    to: Vec<Line>,
    since: f64,
    pub secs: f32,
}
fn between(a: &Line, b: &Line, k: f32) -> Line {
    let m = |a: f32, b: f32| a + (b - a) * k;
    Line { up: m(a.up, b.up), down: m(a.down, b.down), tone: m(a.tone, b.tone) }
}
/// Makes `n` lines out of many: each one reaches as far as the furthest it stands for.
pub fn fewer(l: &[Line], n: usize) -> Vec<Line> {
    (0..n)
        .map(|i| {
            let part =
                &l[(i * l.len() / n).min(l.len() - 1)..((i + 1) * l.len() / n).within(1, l.len()).max(i * l.len() / n + 1).min(l.len())];
            let mut o = Line::default();
            let mut all = 1e-9;
            for p in part {
                o.up = o.up.max(p.up);
                o.down = o.down.min(p.down);
                let e = p.up - p.down;
                o.tone += p.tone * e;
                all += e;
            }
            o.tone /= all;
            o
        })
        .collect()
}
impl Wave {
    pub fn is_empty(&self) -> bool {
        self.to.is_empty()
    }
    /// Shows another sound from now on. The highest line fills the picture, so quiet sounds can be seen as well.
    pub fn set(&mut self, t: f64, l: &[Line], secs: f32) {
        let top = l.iter().fold(1e-4f32, |m, l| m.max(l.up).max(-l.down));
        let new: Vec<Line> = l.iter().map(|l| Line { up: l.up / top, down: l.down / top, tone: l.tone }).collect();
        self.from = if self.to.len() == new.len() {
            self.now(t).0
        } else {
            new.iter().map(|l| Line { up: 0.0, down: 0.0, tone: l.tone }).collect()
        };
        self.to = new;
        self.since = t;
        self.secs = secs;
    }
    /// How it looks at this moment, and whether it's still changing.
    pub fn now(&self, t: f64) -> (Vec<Line>, bool) {
        let k = ((t - self.since) / 0.28).within(0.0, 1.0) as f32;
        if k >= 1.0 {
            return (self.to.clone(), false);
        }
        let k = glide(k);
        (self.from.iter().zip(&self.to).map(|(a, b)| between(a, b, k)).collect(), true)
    }
}
/// How to draw a wave: how thick its bars are, how strong, which part of it counts and where it's playing.
pub struct Bars {
    pub wide: f32,
    pub gap: f32,
    pub alpha: f32,
    pub part: (f32, f32),
    pub head: Option<f32>,
}
pub fn draw_bars(a: &mut App, l: &[Line], b: R, s: &Bars) {
    if l.is_empty() {
        return;
    }
    // (A wave has a hundred bars. While it rests they're one picture.)
    if s.head.is_none() {
        use std::hash::{Hash, Hasher};
        let mut h = crate::base::Quick::default();
        for l in l {
            (l.up.to_bits(), l.down.to_bits(), l.tone.to_bits()).hash(&mut h);
        }
        let all = r((b.x - 2.0).floor(), (b.y - 2.0).floor(), (b.w + 5.0).ceil(), (b.h + 5.0).ceil());
        // (Where it begins within a pixel counts, and where it stands doesn't.)
        let place = [b.x - all.x, b.y - all.y, b.w, b.h, s.wide, s.gap, s.alpha, s.part.0, s.part.1];
        place.map(f32::to_bits).hash(&mut h);
        return a.g.resting(h.finish(), all, |g| bars(g, l, b, s));
    }
    bars(&a.g, l, b, s);
}
fn bars(g: &Gfx, l: &[Line], b: R, s: &Bars) {
    let n = ((b.w + s.gap) / (s.wide + s.gap)).floor().max(1.0) as usize;
    let half = b.h / 2.0;
    for (i, l) in fewer(l, n).iter().enumerate() {
        let x = (i as f32 + 0.5) / n as f32;
        let mut alpha = if x < s.part.0 || x > s.part.1 { s.alpha * 0.18 } else { s.alpha };
        let mut grow = 1.0;
        if let Some(h) = s.head {
            alpha *= if x <= h { 1.0 } else { 0.42 };
            let near = (1.0 - (x - h).abs() * 14.0).max(0.0);
            grow += 0.22 * near * near;
            alpha += (1.0 - alpha) * near * near;
        }
        let (up, down) = (((l.up * grow).min(1.0) * half).max(s.wide * 0.5), ((-l.down * grow).min(1.0) * half).max(s.wide * 0.5));
        let bar = r(b.x + x * b.w - s.wide / 2.0, b.cy() - up, s.wide, up + down);
        g.block(bar, s.wide / 2.0, line_tint(l.tone, alpha));
    }
}

/* ---------- Dials ---------- */

pub struct DialLook {
    pub knob: &'static Knob,
    pub value: f32,
    pub start: f32,
    /// It's being turned right now.
    pub held: bool,
    /// What's being typed into it.
    pub typed: Option<String>,
    pub name: &'static str,
    /// Turning it can't be heard as things are.
    pub idle: bool,
}
/// How much room a dial takes at least.
pub fn dial_size(a: &App, large: bool) -> (f32, f32) {
    if large { (a.m(100.0, 146.0), a.m(112.0, 166.0)) } else { (a.m(92.0, 128.0), a.m(106.0, 146.0)) }
}
/// A dial, a switch or a choice, with its value and its name underneath.
pub fn draw_dial(a: &mut App, key: u64, b: R, d: &DialLook) {
    let (u, k) = (a.u, d.knob);
    let clear = a.ui.ease(key ^ 11, if d.idle { 0.38 } else { 1.0 }, 0.2);
    a.g.save();
    a.g.fade(clear);
    let large = b.h > a.m(109.0, 156.0);
    let (hot, lit) = (a.ui.hot(key), a.ui.lit(key));
    let near = a.ui.ease(
        key ^ 3,
        if d.held {
            1.0
        } else if lit || hot {
            0.6
        } else {
            0.0
        },
        0.14,
    );
    if near > 0.003 {
        a.g.block(b, 18.0 * u, white(0.1 * near));
    }
    let (value, name) = (
        font(a.m(13.0, if large { 20.0 } else { 17.0 })).weight(600).digits().centre(),
        font(a.m(11.5, if large { 16.0 } else { 14.0 })).weight(500).centre(),
    );
    let rad = b.h * 0.255;
    let (cx, cy) = (b.cx(), b.y + 12.0 * u + rad);
    let changed = (d.value - d.start).abs() > 1e-6;
    let moved = a.ui.ease(key ^ 5, k.place(d.value), if d.held { 0.05 } else { 0.16 });
    match k.unit {
        Unit::Switch => {
            let (w, h) = (rad * 1.7, rad * 0.96);
            let s = r(cx - w / 2.0, cy - h / 2.0, w, h);
            a.g.block(s, h, mix(white(0.18 + 0.06 * near), white(0.98), moved));
            let gap = h * 0.13;
            a.g.dot(s.x + h / 2.0 + (w - h) * moved, cy, h / 2.0 - gap, mix(white(1.0), INK, moved));
        }
        _ => {
            // From the middle for what goes both ways, or else from the lowest.
            let zero = if k.unit == Unit::Times {
                k.place(1.0)
            } else if k.min < 0.0 && k.max > 0.0 {
                k.place(0.0)
            } else {
                0.0
            };
            let width = (rad * 0.17).max(2.5);
            a.g.dot(cx, cy, rad * 0.76, white(0.07 + 0.05 * near));
            a.g.blend(
                r(cx - rad * 0.76, cy - rad * 0.76, rad * 1.52, rad * 1.52),
                rad,
                (0.0, cy - rad),
                (0.0, cy + rad),
                &[(0.0, white(0.13)), (1.0, white(0.0))],
            );
            sweep(a, (cx, cy), rad, (0.0, 1.0), width, white(0.15 + 0.05 * near));
            let on = tint(0.18 + 0.72 * moved, 1.0);
            let ink = if changed { on } else { white(0.72) };
            if (moved - zero).abs() > 0.004 {
                sweep(a, (cx, cy), rad, (moved.min(zero), moved.max(zero)), width, ink);
            }
            let turn = (moved * 270.0 - 135.0).to_radians();
            let (sin, cos) = turn.sin_cos();
            if d.held {
                a.g.lamp(cx + sin * rad, cy - cos * rad, rad * 0.8, [on[0], on[1], on[2], 0.5]);
            }
            a.g.line(cx + sin * rad * 0.34, cy - cos * rad * 0.34, cx + sin * rad * 0.62, cy - cos * rad * 0.62, width * 0.72, white(0.95));
            a.g.dot(cx + sin * rad, cy - cos * rad, width * 0.92, white(1.0));
        }
    }
    let room = b.w - 8.0 * u;
    let vy = cy + rad + if large { 12.0 } else { 8.0 } * u;
    let say = match &d.typed {
        Some(t) => format!("{t}|"),
        None if k.unit == Unit::Switch => if d.value > 0.5 { "On" } else { "Off" }.to_string(),
        None => k.say(d.value),
    };
    let v = a.g.words(&say, value, room);
    a.g.say(&v, b.x + 4.0 * u, vy, if changed || d.typed.is_some() { white(1.0) } else { white(0.86) });
    a.g.text(d.name, b.x + 4.0 * u, vy + v.h + 1.0 * u, name.lines(1), room, white(0.62 + 0.3 * near));
    a.g.restore();
    a.ring(key, b, 18.0 * u);
}
/// A part of the ring around a dial, from 0 (bottom left) to 1 (bottom right).
fn sweep(a: &mut App, (x, y): (f32, f32), rad: f32, (from, to): (f32, f32), width: f32, c: Colour) {
    a.g.save();
    a.g.spin(x, y, from * 270.0 - 135.0);
    a.g.arc(x, y, rad, (to - from) * 0.75, width, c);
    a.g.restore();
}

/* ---------- The tone curve ---------- */

/// A point of the tone curve that can be moved: across is where it is, and up is how much. `width` is changed with the wheel.
pub struct Grip {
    pub at: M,
    pub gain: Option<M>,
    pub width: Option<M>,
    pub name: &'static str,
}
pub const GRIPS: [Grip; 6] = [
    Grip { at: M::LowCut, gain: None, width: None, name: "Cut below" },
    Grip { at: M::LowAt, gain: Some(M::LowGain), width: None, name: "Low" },
    Grip { at: M::MidAt, gain: Some(M::MidGain), width: Some(M::MidWidth), name: "Middle" },
    Grip { at: M::TopAt, gain: Some(M::TopGain), width: Some(M::TopWidth), name: "Presence" },
    Grip { at: M::HighAt, gain: Some(M::HighGain), width: None, name: "High" },
    Grip { at: M::HighCut, gain: None, width: None, name: "Cut above" },
];
const RANGE: f32 = 21.0;
pub fn hz_at(b: R, x: f32) -> f32 {
    40.0 * 450f32.powf(((x - b.x) / b.w).within(0.0, 1.0))
}
fn x_of(b: R, hz: f32) -> f32 {
    b.x + b.w * ((hz / 40.0).max(1e-3).ln() / 450f32.ln()).within(0.0, 1.0)
}
pub fn gain_at(b: R, y: f32) -> f32 {
    (b.cy() - y) / (b.h / 2.0) * RANGE
}
fn y_of(b: R, db: f32) -> f32 {
    b.cy() - (db / RANGE).within(-1.0, 1.0) * b.h / 2.0
}
pub fn grip_place(b: R, r: &Recipe, i: usize) -> (f32, f32) {
    let g = &GRIPS[i];
    (x_of(b, r[g.at]), g.gain.map_or(b.cy(), |k| y_of(b, r[k])))
}
/// The curve over what's in the sound. `held` is the grip that's being moved or pointed at.
pub fn draw_tone(a: &mut App, key: u64, b: R, recipe: &Recipe, spectrum: &[f32], held: Option<usize>) {
    let u = a.u;
    a.g.clip(b);
    // Every octave from 100 Hz, and what lies between.
    let small = font(a.m(10.5, 12.5)).weight(500);
    for (hz, name) in [(100.0, "100"), (200.0, ""), (500.0, "500"), (1000.0, "1 kHz"), (2000.0, "2"), (5000.0, "5"), (10000.0, "10 kHz")] {
        let x = x_of(b, hz);
        a.g.fill(r(x, b.y, 1.0, b.h), white(0.06));
        if !name.is_empty() {
            a.g.text(name, x + 6.0 * u, b.bottom() - small.size * 1.6, small, 90.0 * u, white(0.42));
        }
    }
    a.g.fill(r(b.x, b.cy() - 0.5, b.w, 1.0), white(0.14));
    if spectrum.len() > 1 {
        let n = (b.w / (5.0 * u).max(3.0)) as usize;
        let step = b.w / n as f32;
        for i in 0..n {
            let at = i as f32 / (n - 1) as f32;
            let p = at * (spectrum.len() - 1) as f32;
            let (k, f) = (p as usize, p.fract());
            let db = spectrum[k] * (1.0 - f) + spectrum[(k + 1).min(spectrum.len() - 1)] * f;
            let high = a.ui.ease(id((key, "band", i)), ((db + 66.0) / 66.0).within(0.0, 1.0), 0.22) * b.h * 0.86;
            if high > 0.5 {
                let c = tint(shade(40.0 * 450f32.powf(at)), 0.5);
                a.g.blend(
                    r(b.x + i as f32 * step, b.bottom() - high, step - 1.0, high + 4.0),
                    2.0 * u,
                    (0.0, b.bottom() - high),
                    (0.0, b.bottom()),
                    &[(0.0, c), (1.0, [c[0], c[1], c[2], 0.06])],
                );
            }
        }
    }
    let n = 120;
    let places: Vec<(f32, f32)> = curve(recipe, (0..=n).map(|i| 40.0 * 450f32.powf(i as f32 / n as f32)))
        .into_iter()
        .enumerate()
        .map(|(i, db)| {
            (b.x + b.w * i as f32 / n as f32, a.ui.ease(id((key, "curve", i)), y_of(b, db.max(-RANGE * 1.4)).max(b.y - 20.0), 0.08))
        })
        .collect();
    for w in places.windows(2) {
        a.g.line(w[0].0, w[0].1, w[1].0, w[1].1, 9.0 * u, white(0.08));
    }
    for w in places.windows(2) {
        a.g.line(w[0].0, w[0].1, w[1].0, w[1].1, (2.6 * u).max(1.6), white(0.95));
    }
    for i in 0..GRIPS.len() {
        let (x, y) = grip_place(b, recipe, i);
        let on = a.ui.ease(id((key, "grip", i)), (held == Some(i)) as u8 as f32, 0.12);
        let c = tint(shade(recipe[GRIPS[i].at]), 1.0);
        let size = a.m(6.5, 9.5) * (1.0 + 0.35 * on);
        a.g.lamp(x, y, size * 4.0, [c[0], c[1], c[2], 0.2 + 0.35 * on]);
        a.g.dot(x, y, size, c);
        a.g.ring(x, y, size, (2.4 * u).max(1.5), white(1.0));
        if on > 0.02 {
            let g = &GRIPS[i];
            let mut t = format!("{}  {}", g.name, g.at.knob().say(recipe[g.at]));
            if let Some(k) = g.gain {
                t += &format!("  {}", k.knob().say(recipe[k]));
            }
            let f = font(a.m(12.0, 15.0)).weight(600);
            let w = a.g.wide(&t, f) + 24.0 * u;
            let q = r(
                (x - w / 2.0).within(b.x + 6.0 * u, (b.right() - w - 6.0 * u).max(b.x)),
                if y > b.y + 54.0 * u { y - 48.0 * u } else { y + 20.0 * u },
                w,
                f.size * 1.9,
            );
            a.g.block(q, q.h / 2.0, [0.05, 0.08, 0.13, 0.92 * on]);
            a.g.text(&t, q.x + 12.0 * u, q.y + f.size * 0.27, f, w, white(on));
        }
    }
    a.g.unclip();
}

/* ---------- The envelope ---------- */

/// The corners of the envelope: what each one changes across, and up and down.
pub const CORNERS: [(L, Option<L>, &str); 5] = [
    (L::Attack, None, "Fades in"),
    (L::Hold, None, "Stays"),
    (L::Decay, Some(L::Sustain), "Dies away"),
    (L::Length, None, "Held for"),
    (L::Release, None, "Lets go"),
];
/// Every part gets the same room and uses as much of it as its dial is turned, so short and long ones can both be grabbed.
pub fn corners(b: R, l: &Layer) -> [(f32, f32); 5] {
    let part = b.w / 5.0;
    let held = l[L::Sustain] > 0.0;
    let mut x = b.x;
    let rest = b.bottom() - b.h * l[L::Sustain] / 100.0;
    CORNERS.map(|(k, _, _)| {
        if held || !matches!(k, L::Length | L::Release) {
            x += part * (0.04 + 0.96 * k.knob().place(l[k]));
        }
        (
            x,
            match k {
                L::Attack | L::Hold => b.y,
                L::Decay | L::Length => rest,
                _ => b.bottom(),
            },
        )
    })
}
pub fn corner_at(b: R, l: &Layer, i: usize, x: f32) -> f32 {
    let before = if i == 0 { b.x } else { corners(b, l)[i - 1].0 };
    CORNERS[i].0.knob().value((((x - before) / (b.w / 5.0)) - 0.04) / 0.96)
}
pub fn draw_envelope(a: &mut App, key: u64, b: R, l: &Layer, held: Option<usize>) {
    let u = a.u;
    let c = corners(b, l);
    let n = 96;
    // The line itself, bent like the sound will be.
    let falls = |k: f32| super::synth::fall(k, l[L::Bend]);
    let mut line = vec![(b.x, b.bottom())];
    for i in 1..=n / 4 {
        let k = i as f32 / (n / 4) as f32;
        line.push((b.x + (c[0].0 - b.x) * k, b.bottom() - b.h * (k * std::f32::consts::FRAC_PI_2).sin().powi(2)));
    }
    line.push(c[1]);
    for i in 1..=n / 2 {
        let k = i as f32 / (n / 2) as f32;
        line.push((c[1].0 + (c[2].0 - c[1].0) * k, c[2].1 + (b.y - c[2].1) * falls(k)));
    }
    if l[L::Sustain] > 0.0 {
        line.push(c[3]);
        for i in 1..=n / 4 {
            let k = i as f32 / (n / 4) as f32;
            line.push((c[3].0 + (c[4].0 - c[3].0) * k, b.bottom() + (c[3].1 - b.bottom()) * falls(k)));
        }
    }
    let line: Vec<(f32, f32)> = line
        .into_iter()
        .enumerate()
        .map(|(i, p)| (a.ui.ease(id((key, "ex", i)), p.0, 0.08), a.ui.ease(id((key, "ey", i)), p.1, 0.08)))
        .collect();
    for w in line.windows(2) {
        let wide = w[1].0 - w[0].0;
        if wide > 0.2 {
            let top = w[0].1.min(w[1].1);
            a.g.blend(
                r(w[0].0, top, wide + 0.6, b.bottom() - top),
                0.0,
                (0.0, b.y),
                (0.0, b.bottom()),
                &[(0.0, white(0.26)), (1.0, white(0.03))],
            );
        }
    }
    a.g.fill(r(b.x, b.bottom(), b.w, 1.0), white(0.14));
    for w in line.windows(2) {
        a.g.line(w[0].0, w[0].1, w[1].0, w[1].1, (2.4 * u).max(1.5), white(0.95));
    }
    for i in 0..CORNERS.len() {
        if i > 2 && l[L::Sustain] <= 0.0 {
            continue;
        }
        let on = a.ui.ease(id((key, "corner", i)), (held == Some(i)) as u8 as f32, 0.12);
        let size = a.m(5.0, 7.5) * (1.0 + 0.4 * on);
        a.g.lamp(c[i].0, c[i].1, size * 4.0, white(0.12 + 0.3 * on));
        a.g.dot(c[i].0, c[i].1, size, white(1.0));
    }
}
