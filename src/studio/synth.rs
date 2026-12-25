//! Layers: waves, bells, wood, glass, metal and noise, and sounds that exist already, read at any speed.

use super::knobs::{L, Layer, note_hz};
use crate::base::Within;
use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

pub const RATE: f32 = 48_000.0;
/// One moment of sound: left and right.
pub type Point = [f32; 2];

pub fn gain(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

struct Hiss(u32);
impl Hiss {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

/// From 1 to 0 while `x` goes from 0 to 1. Things in the real world fall quickly at first.
/// How something dies away: from 1 to 0 while x goes from 0 to 1.
pub fn fall(x: f32, bend: f32) -> f32 {
    let k = 5.0 * 2f32.powf(bend / 50.0);
    let end = (-k).exp();
    (((-k * x.within(0.0, 1.0)).exp() - end) / (1.0 - end)).max(0.0)
}

/// How loud a layer is from moment to moment.
pub struct Envelope {
    attack: f32,
    hold: f32,
    decay: f32,
    sustain: f32,
    on: f32,
    release: f32,
    bend: f32,
}
impl Envelope {
    pub fn new(l: &Layer) -> Envelope {
        let s = |k: L| l[k] / 1000.0;
        let (attack, hold, decay) = (s(L::Attack), s(L::Hold), s(L::Decay));
        Envelope {
            attack,
            hold,
            decay,
            sustain: l[L::Sustain] / 100.0,
            on: s(L::Length).max(attack + hold + decay),
            release: s(L::Release),
            bend: l[L::Bend],
        }
    }
    pub fn secs(&self) -> f32 {
        if self.sustain > 0.0 { self.on + self.release } else { self.attack + self.hold + self.decay }
    }
    pub fn at(&self, t: f32) -> f32 {
        let (a, h, d) = (self.attack, self.attack + self.hold, self.attack + self.hold + self.decay);
        if t < a {
            (t / a * PI / 2.0).sin().powi(2)
        } else if t < h {
            1.0
        } else if t < d {
            self.sustain + (1.0 - self.sustain) * fall((t - h) / self.decay, self.bend)
        } else if t < self.on {
            self.sustain
        } else {
            self.sustain * fall((t - self.on) / self.release, self.bend)
        }
    }
}

/// A filter that stays calm while its point moves.
#[derive(Default)]
pub struct Filter {
    a: f32,
    b: f32,
}
pub struct Bands {
    pub low: f32,
    pub band: f32,
    pub high: f32,
}
impl Filter {
    pub fn pass(&mut self, x: f32, hz: f32, q: f32) -> Bands {
        let g = (PI * hz.within(10.0, RATE * 0.46) / RATE).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let v3 = x - self.b;
        let v1 = a1 * self.a + g * a1 * v3;
        let v2 = self.b + g * a1 * self.a + g * g * a1 * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        Bands { low: v2, band: v1 * k, high: x - k * v1 - v2 }
    }
}

/// Rounds the corners of a saw or square, so high notes don't whistle.
fn corner(t: f32, d: f32) -> f32 {
    if t < d {
        let t = t / d;
        2.0 * t - t * t - 1.0
    } else if t > 1.0 - d {
        let t = (t - 1.0) / d;
        t * t + 2.0 * t + 1.0
    } else {
        0.0
    }
}

/// What rings inside a material: how high, how loud and how long each part of it is, next to the lowest.
const WOOD: &[[f32; 3]] = &[[1.0, 1.0, 1.0], [3.93, 0.42, 0.34], [9.24, 0.2, 0.15], [16.3, 0.1, 0.08]];
const GLASS: &[[f32; 3]] =
    &[[1.0, 1.0, 1.0], [2.32, 0.62, 0.82], [4.25, 0.46, 0.62], [6.63, 0.32, 0.46], [9.38, 0.2, 0.34], [12.2, 0.12, 0.25]];
const METAL: &[[f32; 3]] = &[
    [1.0, 0.8, 1.0],
    [1.51, 0.6, 0.92],
    [2.0, 1.0, 0.95],
    [2.76, 0.7, 0.8],
    [3.4, 0.5, 0.7],
    [4.2, 0.5, 0.6],
    [5.4, 0.4, 0.5],
    [6.8, 0.3, 0.4],
    [8.1, 0.2, 0.3],
];

/// How far the note is from where it belongs, in steps of a piano, at a moment.
fn drift(l: &Layer, t: f32) -> f32 {
    let glide = if l[L::Glide] == 0.0 { 0.0 } else { l[L::Glide] * fall(t * 1000.0 / l[L::GlideTime], 0.0) };
    let wobble = if l[L::Vibrato] == 0.0 { 0.0 } else { l[L::Vibrato] / 100.0 * (TAU * l[L::VibratoRate] * t).sin() * (t * 8.0).min(1.0) };
    glide + wobble
}

/// One voice of a layer that's made here.
fn voice(l: &Layer, env: &Envelope, n: usize, tune: f32, seed: u32) -> Vec<f32> {
    let base = note_hz(l[L::Note] + l[L::Pitch] + (l[L::Fine] + tune) / 100.0);
    let (shape, ratio, decay) = (l[L::Shape] / 100.0, l[L::Ratio], l[L::Decay] / 1000.0);
    let mut hiss = Hiss(seed.wrapping_mul(2_654_435_769) | 1);
    let moving = l[L::Glide] != 0.0 || l[L::Vibrato] != 0.0;
    let hz = |t: f32| if moving { base * 2f32.powf(drift(l, t) / 12.0) } else { base }.min(RATE * 0.45);
    // Voices that begin at the same point of their wave would be one loud voice.
    let mut phase = if l[L::Voices] > 1.5 { hiss.next() * 0.5 + 0.5 } else { 0.0 };
    let wave = l[L::Wave] as usize;
    let mut out = vec![0.0; n];
    match wave {
        0..=4 => {
            let mut inner = 0.0f32;
            for (i, o) in out.iter_mut().enumerate() {
                let t = i as f32 / RATE;
                let d = hz(t) / RATE;
                let p = phase;
                *o = match wave {
                    0 => (TAU * p + shape * 1.4 * (TAU * p).sin()).sin(),
                    1 => {
                        let s = 0.5 + shape * 0.47;
                        if p < s { 2.0 * p / s - 1.0 } else { 1.0 - 2.0 * (p - s) / (1.0 - s) }
                    }
                    2 => {
                        let up = (p * 2.0).fract();
                        ((2.0 * p - 1.0 - corner(p, d)) * (1.0 - shape * 0.5) + (2.0 * up - 1.0 - corner(up, d * 2.0)) * shape * 0.5) * 0.8
                    }
                    3 => {
                        let w = 0.5 - shape * 0.44;
                        (if p < w { 1.0 } else { -1.0 } + corner(p, d) - corner((p + 1.0 - w).fract(), d) - (2.0 * w - 1.0)) * 0.7
                    }
                    _ => {
                        let how = shape * 7.0 * (-t * 3.5 / decay).exp();
                        inner = (inner + d * ratio).fract();
                        (TAU * p + how * (TAU * inner).sin()).sin()
                    }
                };
                phase = (phase + d).fract();
            }
        }
        5 => {
            // A string: a burst of noise that goes round and loses its edges.
            let len = (RATE / base).max(2.0);
            let size = len.ceil() as usize + 2;
            let mut ring = vec![0.0f32; size];
            let mut soft = 0.0;
            for r in ring.iter_mut().take(len as usize) {
                soft += (hiss.next() - soft) * (0.12 + 0.88 * shape);
                *r = soft;
            }
            let mean = ring.iter().sum::<f32>() / size as f32;
            let top = ring.iter().fold(1e-6f32, |m, r| m.max((r - mean).abs()));
            ring.iter_mut().for_each(|r| *r = (*r - mean) * 0.6 / top);
            let keep = 10f32.powf(-3.0 * len / (decay.max(0.01) * RATE));
            let blend = 0.5 * (1.0 - shape * 0.85);
            let (mut last, back) = (0.0, len - blend);
            for (i, o) in out.iter_mut().enumerate() {
                let at = (i as f32 - back).rem_euclid(size as f32);
                let (a, f) = (at as usize, at.fract());
                let x = if (i as f32) < back { ring[i % size] } else { ring[a % size] * (1.0 - f) + ring[(a + 1) % size] * f };
                let y = (x * (1.0 - blend) + last * blend) * keep;
                last = x;
                ring[i % size] = if (i as f32) < back { x } else { y };
                *o = x * 1.6;
            }
        }
        6..=8 => {
            let parts = [WOOD, GLASS, METAL][wave - 6];
            let hard = 0.3 + 1.25 * shape;
            let loud = parts.iter().enumerate().map(|(k, m)| m[1] * hard.powi(k as i32)).sum::<f32>().max(1.0);
            for (k, m) in parts.iter().enumerate() {
                let r = 1.0 + (m[0] - 1.0) * ratio / 2.0;
                if base * r > RATE * 0.45 {
                    continue;
                }
                let (each, amp) = ((-6.9 / (decay * m[2] * RATE)).exp(), m[1] * hard.powi(k as i32) / loud.sqrt());
                let (mut p, mut a) = (0.0f32, amp);
                for (i, o) in out.iter_mut().enumerate() {
                    *o += (TAU * p).sin() * a;
                    a *= each;
                    p = (p + hz(i as f32 / RATE) * r / RATE).fract();
                }
            }
            // The knock itself.
            let knock = (RATE * 0.004) as usize;
            for (i, o) in out.iter_mut().take(knock).enumerate() {
                *o += hiss.next() * 0.22 * shape * (1.0 - i as f32 / knock as f32).powi(2);
            }
        }
        9 => {
            let (mut f, q) = (Filter::default(), 0.5 * 50f32.powf(shape));
            for (i, o) in out.iter_mut().enumerate() {
                let x = hiss.next();
                *o = if shape < 0.01 {
                    x * 0.7
                } else {
                    x * (1.0 - shape).powi(3) * 0.7 + f.pass(x, hz(i as f32 / RATE), q).band * q.sqrt() * shape.sqrt() * 1.3
                };
            }
        }
        _ => {
            let len = (RATE / base).max(3.0);
            for (i, o) in out.iter_mut().take(len as usize + 1).enumerate() {
                let x = i as f32 / len;
                *o = (PI * x).sin().max(0.0).powf(1.0 + shape * 5.0) * (1.0 - 1.7 * x);
            }
        }
    }
    let (sub, breath) = (l[L::Sub] / 100.0, l[L::Breath] / 100.0);
    if sub > 0.0 || breath > 0.0 {
        let (mut p, mut soft) = (0.0f32, 0.0);
        for (i, o) in out.iter_mut().enumerate() {
            soft += (hiss.next() - soft) * 0.6;
            *o += (TAU * p).sin() * sub + soft * breath * 0.6;
            p = (p + hz(i as f32 / RATE) * 0.5 / RATE).fract();
        }
    }
    if wave == 10 {
        return out;
    }
    let own_fall = matches!(wave, 5..=8);
    for (i, o) in out.iter_mut().enumerate() {
        let t = i as f32 / RATE;
        // Strings and bells fade by themselves, they only need a soft end.
        *o *= if own_fall && env.sustain == 0.0 {
            if t < env.attack { env.at(t) } else { ((env.secs() - t) / (env.secs() * 0.15)).within(0.0, 1.0) }
        } else {
            env.at(t)
        };
    }
    out
}

const TAPS: usize = 14;
const FINE: usize = 256;
fn kernel(x: f32) -> f32 {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    let t = TABLE.get_or_init(|| {
        (0..=TAPS * FINE + 1)
            .map(|i| {
                let x = i as f32 / FINE as f32;
                let w = (x / TAPS as f32).min(1.0);
                let window = 0.42 + 0.5 * (PI * w).cos() + 0.08 * (TAU * w).cos();
                if i == 0 { 1.0 } else { (PI * x).sin() / (PI * x) * window }
            })
            .collect()
    });
    let at = x.abs() * FINE as f32;
    let i = at as usize;
    if i >= TAPS * FINE { 0.0 } else { t[i] + (t[i + 1] - t[i]) * at.fract() }
}
/// The sound between two points, cleanly, also when it's read faster than it was recorded.
fn between(x: &[Point], at: f64, speed: f32) -> Point {
    let cut = (1.0 / speed).min(1.0);
    let reach = TAPS as f32 / cut;
    let (from, to) =
        ((at - reach as f64).ceil().max(0.0) as usize, ((at + reach as f64).floor() as isize).within(-1, x.len() as isize - 1));
    let mut out = [0.0; 2];
    for (i, p) in x.iter().enumerate().take((to + 1) as usize).skip(from) {
        let w = kernel((i as f64 - at) as f32 * cut) * cut;
        out[0] += p[0] * w;
        out[1] += p[1] * w;
    }
    out
}
/// Higher or lower by reading it faster or slower. `steps` says how many steps of a piano at a moment.
pub fn repitch(x: &[Point], most: f32, steps: impl Fn(f32) -> f32) -> Vec<Point> {
    let mut out = Vec::with_capacity(x.len());
    let mut at = 0.0f64;
    while at < x.len() as f64 && (out.len() as f32) < most * RATE {
        let speed = 2f32.powf(steps(out.len() as f32 / RATE) / 12.0);
        out.push(between(x, at, speed));
        at += speed as f64;
    }
    out
}
/// Longer or shorter without changing how high it is: short pieces are laid over each other where they fit best.
pub fn stretch(x: &[Point], by: f32) -> Vec<Point> {
    if (by - 1.0).abs() < 0.005 || x.len() < 64 {
        return x.to_vec();
    }
    let size = 1024.min(x.len() / 2).max(32);
    let (hop, seek) = (size / 2, (size / 4) as isize);
    let want = (x.len() as f32 * by) as usize;
    let mut out = vec![[0.0; 2]; want + size];
    let mono: Vec<f32> = x.iter().map(|p| p[0] + p[1]).collect();
    let get = |i: isize| if i >= 0 && (i as usize) < x.len() { x[i as usize] } else { [0.0; 2] };
    let (mut to, mut last) = (0usize, 0isize);
    while to < want {
        let goal = (to as f32 / by) as isize;
        let mut from = goal;
        if to > 0 {
            // Go on where the last piece would have gone on, or as close to that as possible.
            let next = last + hop as isize;
            let mut best = f32::MIN;
            for d in (-seek..=seek).step_by(2) {
                let c = goal + d;
                if c < 0 {
                    continue;
                }
                let (mut same, mut a2, mut b2) = (0.0, 1e-9, 1e-9);
                for i in (0..hop as isize).step_by(4) {
                    let (a, b) =
                        (mono.get((next + i) as usize).copied().unwrap_or(0.0), mono.get((c + i) as usize).copied().unwrap_or(0.0));
                    same += a * b;
                    a2 += a * a;
                    b2 += b * b;
                }
                let fit = same / (a2 * b2 as f32).sqrt() - d.abs() as f32 / seek as f32 * 0.02;
                if fit > best {
                    (best, from) = (fit, c);
                }
            }
        }
        for i in 0..size {
            // The very first piece begins at once, so the tap at the start stays sharp.
            let w = if to == 0 && i < hop { 1.0 } else { 0.5 - 0.5 * (TAU * i as f32 / size as f32).cos() };
            let p = get(from + i as isize);
            if let Some(o) = out.get_mut(to + i) {
                o[0] += p[0] * w;
                o[1] += p[1] * w;
            }
        }
        last = from;
        to += hop;
    }
    out.truncate(want);
    out
}

fn sample(l: &Layer, x: &[Point]) -> Vec<Point> {
    let cut = |k: L| (x.len() as f32 * l[k] / 100.0) as usize;
    let (from, to) = (cut(L::From).min(x.len()), cut(L::To).min(x.len()));
    let mut out = x[from.min(to)..to].to_vec();
    if l[L::Backwards] > 0.5 {
        out.reverse();
    }
    out = stretch(&out, l[L::Stretch]);
    if [L::Pitch, L::Fine, L::Glide, L::Vibrato].iter().any(|k| l[*k] != 0.0) {
        let still = l[L::Pitch] + l[L::Fine] / 100.0;
        out = repitch(&out, 12.0, |t| still + drift(l, t));
    }
    let env = Envelope::new(l);
    let n = out.len().min((env.secs() * RATE) as usize);
    let shortened = n < out.len();
    out.truncate(n);
    for (i, p) in out.iter_mut().enumerate() {
        let e = env.at(i as f32 / RATE);
        p[0] *= e;
        p[1] *= e;
    }
    // Where something was cut off, a tiny fade keeps it from clicking.
    let soft = 96.min(out.len());
    if to < x.len() || shortened {
        let n = out.len();
        for i in 0..soft {
            let w = i as f32 / soft as f32;
            out[n - 1 - i].iter_mut().for_each(|v| *v *= w);
        }
    }
    if from > 0 && l[L::Backwards] < 0.5 {
        for (i, p) in out.iter_mut().take(24).enumerate() {
            p.iter_mut().for_each(|v| *v *= i as f32 / 24.0);
        }
    }
    out
}

/// A layer as it sounds, without waiting for its turn.
pub fn layer(l: &Layer, x: Option<&[Point]>) -> Vec<Point> {
    let mut out = if l.is_wave() {
        let env = Envelope::new(l);
        let n = ((env.secs() * RATE) as usize).within(16, (12.0 * RATE) as usize);
        let voices = l[L::Voices].round().max(1.0) as usize;
        let mut out = vec![[0.0; 2]; n];
        for v in 0..voices {
            let place = if voices == 1 { 0.0 } else { v as f32 / (voices - 1) as f32 * 2.0 - 1.0 };
            let one = voice(l, &env, n, place * l[L::Detune], v as u32 * 7919 + 17);
            let side = place * l[L::Spread] / 100.0;
            let (left, right) = ((1.0 - side).min(1.0), (1.0 + side).min(1.0));
            let share = 1.0 / (voices as f32).sqrt();
            for (o, x) in out.iter_mut().zip(one) {
                o[0] += x * left * share;
                o[1] += x * right * share;
            }
        }
        out
    } else {
        sample(l, x.unwrap_or(&[]))
    };
    if l[L::Filter] > 0.5 {
        let (mut a, mut b) = (Filter::default(), Filter::default());
        let (kind, q) = (l[L::Filter] as usize, 0.55 * 36f32.powf(l[L::Edge] / 100.0));
        for (i, p) in out.iter_mut().enumerate() {
            let hz = if l[L::Sweep] == 0.0 {
                l[L::Cutoff]
            } else {
                l[L::Cutoff] * 2f32.powf(l[L::Sweep] / 12.0 * fall(i as f32 / RATE * 1000.0 / l[L::SweepTime], 0.0))
            };
            for (v, f) in p.iter_mut().zip([&mut a, &mut b]) {
                let x = f.pass(*v, hz, q);
                *v = match kind {
                    1 => x.low,
                    2 => x.high,
                    3 => x.band * q.sqrt(),
                    _ => x.low + x.high,
                };
            }
        }
    }
    let (loud, side) = (if l[L::Level] <= L::Level.knob().min { 0.0 } else { gain(l[L::Level]) }, l[L::Pan] / 100.0);
    if loud != 1.0 || side != 0.0 {
        let (left, right) = (loud * (1.0 - side).min(1.0), loud * (1.0 + side).min(1.0));
        for p in &mut out {
            p[0] *= left;
            p[1] *= right;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How often it goes from below to above zero in a second.
    fn hz_of(x: &[Point]) -> f32 {
        x.windows(2).filter(|w| w[0][0] <= 0.0 && w[1][0] > 0.0).count() as f32 * RATE / x.len() as f32
    }
    fn tone(hz: f32, secs: f32) -> Vec<Point> {
        (0..(secs * RATE) as usize).map(|i| [(TAU * hz * i as f32 / RATE).sin(); 2]).collect()
    }
    fn power(x: &[Point]) -> f32 {
        (x.iter().map(|p| p[0] * p[0]).sum::<f32>() / x.len().max(1) as f32).sqrt()
    }
    #[test]
    fn every_material_makes_a_sound_at_its_note() {
        for wave in 0..11 {
            for note in [36.0, 69.0, 108.0] {
                let x = layer(&Layer::wave(wave, note).with(L::Decay, 400.0).with(L::Shape, 10.0), None);
                let top = x.iter().fold(0.0f32, |m, p| m.max(p[0].abs()).max(p[1].abs()));
                assert!(
                    x.iter().flatten().all(|v| v.is_finite()) && top > 0.1 && top < 4.0,
                    "{} at {note}: {top}",
                    super::super::knobs::WAVES[wave]
                );
                assert!(x.last().unwrap()[0].abs() < 0.02, "{wave} at {note} ends softly");
            }
        }
        for wave in [0, 1, 2, 3, 5] {
            let x = layer(&Layer::wave(wave, 69.0).with(L::Decay, 900.0).with(L::Shape, 0.0), None);
            let hz = super::super::listen::note(&x).unwrap();
            assert!((hz - 440.0).abs() < 4.0, "{wave}: {hz}");
        }
    }
    #[test]
    fn higher_and_longer_are_two_things() {
        let x = tone(440.0, 0.5);
        let up = repitch(&x, 12.0, |_| 12.0);
        assert!((hz_of(&up[200..up.len() - 200]) - 880.0).abs() < 12.0 && (up.len() as f32 / x.len() as f32 - 0.5).abs() < 0.01);
        let long = stretch(&x, 2.0);
        assert!(
            (hz_of(&long[3000..40000]) - 440.0).abs() < 8.0 && (long.len() as f32 / x.len() as f32 - 2.0).abs() < 0.01,
            "{}",
            hz_of(&long[3000..40000])
        );
        assert!((power(&long[3000..40000]) - 0.707).abs() < 0.05, "as loud as before: {}", power(&long[3000..40000]));
        let same = layer(&Layer::sample("made:x".into()), Some(&x));
        assert_eq!(same, x, "untouched stays exactly as it was");
    }
    #[test]
    fn reading_faster_adds_no_whistle() {
        let x = tone(15_000.0, 0.2);
        let up = repitch(&x, 12.0, |_| 12.0);
        assert!(
            power(&up[400..up.len() - 400]) < 0.02,
            "15 kHz an octave up can't be heard, so nothing may be left: {}",
            power(&up[400..up.len() - 400])
        );
    }
    #[test]
    fn filters_keep_what_they_say() {
        let try_at = |hz: f32, kind: f32| {
            power(
                &layer(
                    &Layer::sample("made:x".into()).with(L::Filter, kind).with(L::Cutoff, 1000.0).with(L::Edge, 0.0),
                    Some(&tone(hz, 0.3)),
                )[4000..],
            )
        };
        assert!(try_at(100.0, 1.0) > 0.6 && try_at(8000.0, 1.0) < 0.05);
        assert!(try_at(100.0, 2.0) < 0.05 && try_at(8000.0, 2.0) > 0.6);
        assert!(try_at(1000.0, 3.0) > 0.4 && try_at(60.0, 3.0) < 0.1 && try_at(1000.0, 4.0) < 0.1);
    }
}
