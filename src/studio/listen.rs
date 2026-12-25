//! Listening with numbers: how loud a sound is, when it begins, how bright it is, and which sounds are hard to tell apart.

use super::synth::{Point, RATE};
use crate::base::Within;
use std::f32::consts::TAU;

pub fn peak(x: &[Point]) -> f32 {
    x.iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
}

/// What ears make of it: the low counts less, the high a little more (the curve broadcasters measure with).
fn as_ears(x: &[Point]) -> Vec<f32> {
    let mut z = [[0.0f64; 4]; 2];
    x.iter()
        .map(|p| {
            let mut sum = 0.0;
            for (v, z) in p.iter().zip(&mut z) {
                let v = *v as f64;
                let a = 1.53512485958697 * v + z[0];
                z[0] = -2.69169618940638 * v + 1.69065929318241 * a + z[1];
                z[1] = 1.19839281085285 * v - 0.73248077421585 * a;
                let b = a + z[2];
                z[2] = -2.0 * a + 1.99004745483398 * b + z[3];
                z[3] = a - 0.99007225036621 * b;
                sum += b * b;
            }
            sum as f32
        })
        .collect()
}
/// How loud its loudest tenth of a second is. Twice as loud is about ten more.
pub fn loudness(x: &[Point]) -> f32 {
    let e = as_ears(x);
    let size = 4800;
    let (mut sum, mut best) = (0.0f64, 0.0f64);
    for i in 0..e.len() {
        sum += e[i] as f64;
        if i >= size {
            sum -= e[i - size] as f64;
        }
        best = best.max(sum);
    }
    -0.7 + 10.0 * (best / size as f64).max(1e-9).log10() as f32
}

/// Splits a piece of sound into its pitches (a plain fast Fourier transform). The length has to be a power of two.
fn pitches(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let (s, c) = (-TAU / len as f32).sin_cos();
        for from in (0..n).step_by(len) {
            let (mut wr, mut wi) = (1.0f32, 0.0f32);
            for k in from..from + len / 2 {
                let (ar, ai) = (re[k + len / 2] * wr - im[k + len / 2] * wi, re[k + len / 2] * wi + im[k + len / 2] * wr);
                (re[k + len / 2], im[k + len / 2]) = (re[k] - ar, im[k] - ai);
                re[k] += ar;
                im[k] += ai;
                (wr, wi) = (wr * c - wi * s, wr * s + wi * c);
            }
        }
        len *= 2;
    }
}
const PIECE: usize = 2048;
/// How much of each pitch is in it, on the whole.
fn power(x: &[Point]) -> Vec<f32> {
    let mut sum = vec![0.0f32; PIECE / 2];
    // The first moment matters as much as the rest, so the first piece begins half a piece early.
    let mut from = -(PIECE as isize) / 2;
    while from < x.len() as isize {
        let mut re: Vec<f32> = (0..PIECE as isize)
            .map(|i| {
                usize::try_from(from + i).ok().and_then(|k| x.get(k)).map_or(0.0, |p| (p[0] + p[1]) * 0.5)
                    * (0.5 - 0.5 * (TAU * i as f32 / PIECE as f32).cos())
            })
            .collect();
        let mut im = vec![0.0; PIECE];
        if re.iter().any(|v| v.abs() > 1e-6) {
            pitches(&mut re, &mut im);
            sum.iter_mut().enumerate().for_each(|(k, s)| *s += re[k] * re[k] + im[k] * im[k]);
        }
        from += PIECE as isize / 2;
    }
    sum
}
/// The same as a curve for drawing: `n` places from 40 Hz to 18 kHz, in decibels below the strongest.
pub fn spectrum(x: &[Point], n: usize) -> Vec<f32> {
    let p = power(x);
    let step = RATE / PIECE as f32;
    let mut out: Vec<f32> = (0..n)
        .map(|i| {
            let at = |i: f32| 40.0 * 450f32.powf(i / (n - 1) as f32) / step;
            let (a, b) = (at(i as f32 - 0.5), at(i as f32 + 0.5));
            let v = if b - a < 1.5 {
                let (k, f) = (((a + b) / 2.0) as usize, ((a + b) / 2.0).fract());
                p[k.min(p.len() - 1)] * (1.0 - f) + p[(k + 1).min(p.len() - 1)] * f
            } else {
                p[(a as usize).min(p.len() - 1)..(b as usize + 1).min(p.len())].iter().fold(0.0f32, |m, v| m.max(*v))
            };
            10.0 * v.max(1e-9).log10()
        })
        .collect();
    let top = out.iter().fold(f32::MIN, |m, v| m.max(*v));
    out.iter_mut().for_each(|v| *v -= top);
    out
}

/// One upright line of the picture of a sound: how far it reaches, and how high it is there (0 low, 1 high).
#[derive(Clone, Copy, Default, Debug)]
pub struct Line {
    pub up: f32,
    pub down: f32,
    pub tone: f32,
}
pub fn picture(x: &[Point], n: usize) -> Vec<Line> {
    let mut out = vec![Line::default(); n];
    if x.is_empty() {
        return out;
    }
    let (mut low, mut high) = (0.0f32, 0.0f32);
    let (a, b) = (1.0 - (-TAU * 500.0 / RATE).exp(), 1.0 - (-TAU * 3000.0 / RATE).exp());
    let mut e = vec![[1e-9f32; 3]; n];
    for (i, p) in x.iter().enumerate() {
        let v = (p[0] + p[1]) * 0.5;
        low += (v - low) * a;
        high += (v - high) * b;
        let k = (i * n / x.len()).min(n - 1);
        let l = &mut out[k];
        l.up = l.up.max(p[0].max(p[1]));
        l.down = l.down.min(p[0].min(p[1]));
        e[k][0] += low * low;
        e[k][1] += (high - low) * (high - low);
        e[k][2] += (v - high) * (v - high);
    }
    for (l, e) in out.iter_mut().zip(e) {
        l.tone = (e[1] * 0.5 + e[2]) / (e[0] + e[1] + e[2]);
    }
    out
}

const BANDS: usize = 24;
/// Where a sound is cut to compare it with another one, in milliseconds. What it does over time matters as much as its tone.
const PARTS: [f32; 6] = [0.0, 28.0, 70.0, 140.0, 280.0, 700.0];
type Print = [[f32; BANDS]; PARTS.len() - 1];
/// Everything there is to know about a sound without hearing it.
#[derive(Clone, Debug)]
pub struct Heard {
    pub loud: f32,
    pub peak: f32,
    /// Milliseconds of nothing before it begins.
    pub wait: f32,
    /// Milliseconds until it has almost gone.
    pub ms: f32,
    /// Where its middle is, in Hz.
    pub bright: f32,
    /// How much of it is where ears are most easily hurt (2.5 to 6 kHz), from 0 to 1.
    pub sharp: f32,
    /// How different left and right are, from 0 to 1.
    pub wide: f32,
    /// How loud it still is where it stops, next to its loudest moment. More than a trace is heard as a click.
    #[allow(dead_code)] // only the tests ask for it
    pub stops_at: f32,
    print: Print,
}
/// How much of each pitch there is from moment to moment, from 0 (nothing) to 1 (its strongest).
fn print(x: &[Point], first: usize) -> Print {
    const SIZE: usize = 1024;
    let mut out = [[1e-12f32; BANDS]; PARTS.len() - 1];
    for (part, o) in out.iter_mut().enumerate() {
        let at = |ms: f32| first as isize + (ms / 1000.0 * RATE) as isize;
        let (from, to) = (at(PARTS[part]), at(PARTS[part + 1]));
        let step = ((to - from) / 5).max(240);
        let mut count = 0.0;
        let mut c = from + step / 2;
        while c < to {
            let mut re: Vec<f32> = (0..SIZE as isize)
                .map(|i| {
                    usize::try_from(c + i - SIZE as isize / 2).ok().and_then(|k| x.get(k)).map_or(0.0, |p| (p[0] + p[1]) * 0.5)
                        * (0.5 - 0.5 * (TAU * i as f32 / SIZE as f32).cos())
                })
                .collect();
            let mut im = vec![0.0; SIZE];
            if re.iter().any(|v| v.abs() > 1e-6) {
                pitches(&mut re, &mut im);
                for k in 1..SIZE / 2 {
                    let hz = k as f32 * RATE / SIZE as f32;
                    let b = ((hz / 60.0).log2() * BANDS as f32 / 8.0).floor();
                    if (0.0..BANDS as f32).contains(&b) {
                        o[b as usize] += (re[k] * re[k] + im[k] * im[k]) * (hz * hz / (hz * hz + 200.0 * 200.0));
                    }
                }
            }
            count += 1.0;
            c += step;
        }
        o.iter_mut().for_each(|v| *v /= count);
    }
    let top = out.iter().flatten().fold(1e-12f32, |m, v| m.max(*v));
    out.iter_mut().flatten().for_each(|v| *v = (1.0 + 10.0 * (*v / top).max(1e-9).log10() / 32.0).max(0.0));
    out
}
pub fn hear(x: &[Point]) -> Heard {
    let top = peak(x).max(1e-6);
    let e = as_ears(x);
    // Loudness from moment to moment, in pieces of two milliseconds.
    let small: Vec<f32> = e.chunks(96).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect();
    let most = small.iter().fold(1e-12f32, |m, v| m.max(*v));
    let first = x.iter().position(|p| p[0].abs().max(p[1].abs()) > top * 0.03).unwrap_or(0);
    let last = small.iter().rposition(|v| *v > most * 0.0002).unwrap_or(0) * 96 + 96;
    let p = power(x);
    let step = RATE / PIECE as f32;
    let (mut sum, mut mid, mut sharp) = (1e-12f32, 0.0f32, 0.0f32);
    for (k, v) in p.iter().enumerate().skip(1) {
        let hz = k as f32 * step;
        // Roughly what ears do again, because this one is about what you notice.
        let v = v * (hz * hz / (hz * hz + 200.0 * 200.0)) * if hz > 14000.0 { 0.2 } else { 1.0 };
        sum += v;
        mid += v * hz.log2();
        if (2500.0..6000.0).contains(&hz) {
            sharp += v;
        }
    }
    let (mut both, mut apart) = (1e-9f32, 0.0f32);
    for p in x {
        both += (p[0] + p[1]).powi(2);
        apart += (p[0] - p[1]).powi(2);
    }
    let end = x.len().saturating_sub(24);
    Heard {
        loud: loudness(x),
        peak: peak(x),
        wait: first as f32 / RATE * 1000.0,
        ms: (last.saturating_sub(first)) as f32 / RATE * 1000.0,
        bright: 2f32.powf(mid / sum),
        sharp: sharp / sum,
        wide: (apart / (apart + both)).sqrt(),
        stops_at: peak(&x[end..]) / top,
        print: print(x, first),
    }
}
/// How easily two sounds are taken for each other: 0 (never) to 1 (the same).
pub fn alike(a: &Heard, b: &Heard) -> f32 {
    let (mut far, mut weight) = (0.0f32, 1e-6f32);
    // The beginning counts most: by the time the rest is heard, you've made up your mind.
    for ((p, q), part) in a.print.iter().zip(&b.print).zip([1.5, 1.3, 1.1, 0.9, 0.6]) {
        for (x, y) in p.iter().zip(q) {
            let w = x.max(*y).powi(2) * part;
            far += (x - y).abs() * w;
            weight += w;
        }
    }
    let long = ((a.ms + 40.0) / (b.ms + 40.0)).ln().abs().min(2.0);
    let high = (a.bright / b.bright).log2().abs().min(2.0);
    (-(far / weight * 2.8 + long * 0.15 + high * 0.3)).exp()
}
/// How high it sounds, in Hz, if it has a note at all: where it repeats itself best.
pub fn note(x: &[Point]) -> Option<f32> {
    let top = peak(x);
    let from = x.iter().position(|p| p[0].abs() > top * 0.3)? + 200;
    let mono: Vec<f32> = x.iter().skip(from).take(4096).map(|p| p[0] + p[1]).collect();
    if mono.len() < 1200 {
        return None;
    }
    let size = mono.len() / 2;
    let same = |d: usize| {
        let (mut ab, mut aa, mut bb) = (0.0f32, 1e-9f32, 1e-9f32);
        for i in 0..size {
            let (a, b) = (mono[i], mono[i + d]);
            ab += a * b;
            aa += a * a;
            bb += b * b;
        }
        ab / (aa * bb).sqrt()
    };
    let all: Vec<f32> = (12..size.min(800)).map(same).collect();
    let best = all.iter().fold(0.0f32, |m, v| m.max(*v));
    if best < 0.8 {
        return None;
    }
    // The first place that's almost as good is the note itself, later ones are octaves below it.
    let i = (1..all.len() - 1).find(|i| all[*i] > best * 0.94 && all[*i] >= all[*i - 1] && all[*i] >= all[*i + 1])?;
    let (a, b, c) = (all[i - 1], all[i], all[i + 1]);
    let fine = if (a - 2.0 * b + c).abs() > 1e-9 { 0.5 * (a - c) / (a - 2.0 * b + c) } else { 0.0 };
    Some(RATE / (i as f32 + 12.0 + fine))
}
/// Where the tone of a sound can be felt best on a scale from 0 (dark) to 1 (bright), for colours.
pub fn shade(hz: f32) -> f32 {
    ((hz / 200.0).ln() / 40f32.ln()).within(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::super::effects::points;
    use super::super::knobs::{L, Layer, note_hz};
    use super::super::synth::layer;
    use super::*;
    use crate::sounds::SOUNDS;
    fn tone(hz: f32, secs: f32, loud: f32) -> Vec<Point> {
        (0..(secs * RATE) as usize).map(|i| [(TAU * hz * i as f32 / RATE).sin() * loud; 2]).collect()
    }
    #[test]
    fn numbers_are_what_they_should_be() {
        // Broadcasters: a full 997 Hz tone on both sides reads 0.
        assert!((loudness(&tone(997.0, 1.0, 1.0)) - 0.0).abs() < 0.2, "{}", loudness(&tone(997.0, 1.0, 1.0)));
        assert!((loudness(&tone(997.0, 1.0, 0.1)) + 20.0).abs() < 0.2);
        let mut x = vec![[0.0; 2]; 960];
        x.extend(tone(3000.0, 0.1, 0.5));
        let h = hear(&x);
        assert!((h.wait - 20.0).abs() < 1.0 && (h.ms - 100.0).abs() < 5.0, "{h:?}");
        assert!((h.bright - 3000.0).abs() < 200.0 && h.sharp > 0.9 && h.wide < 0.01, "{h:?}");
        assert!(h.stops_at > 0.5, "it stops in the middle of a wave");
        for n in [60.0, 69.0, 88.0] {
            let hz = note(&layer(&Layer::wave(0, n).with(L::Decay, 900.0), None)).unwrap();
            assert!((hz / note_hz(n) - 1.0).abs() < 0.01, "{n}: {hz}");
        }
        assert!(note(&layer(&Layer::wave(9, 60.0).with(L::Shape, 0.0), None)).is_none(), "noise has no note");
    }
    #[test]
    #[ignore]
    fn list_the_sounds_that_came_with_it() {
        let all: Vec<Heard> = SOUNDS.iter().map(|s| hear(&points(s.1.pcm, s.1.gain))).collect();
        for (s, h) in SOUNDS.iter().zip(&all) {
            println!(
                "{:8} loud {:6.1} peak {:.2} wait {:4.1} lasts {:6.0} bright {:5.0} sharp {:.2} wide {:.2} stops at {:.3}",
                s.1.name, h.loud, h.peak, h.wait, h.ms, h.bright, h.sharp, h.wide, h.stops_at
            );
        }
        let mut pairs: Vec<(f32, &str, &str)> = (0..19)
            .flat_map(|i| (0..i).map(move |j| (i, j)))
            .map(|(i, j)| (alike(&all[i], &all[j]), SOUNDS[i].1.name, SOUNDS[j].1.name))
            .collect();
        pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
        for p in pairs.iter().take(22) {
            println!("{:.2} {} and {}", p.0, p.1, p.2);
        }
        println!("least alike {:.2}", pairs.last().unwrap().0);
    }
}
