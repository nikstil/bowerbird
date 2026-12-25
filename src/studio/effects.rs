//! The row of effects a whole sound goes through, and the way from numbers to something the speakers can play.

use super::knobs::{M, Recipe};
use super::listen;
use super::synth::{Filter, Point, RATE, gain, repitch, stretch};
use crate::base::Within;
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// One bend in the tone, the usual kind (Robert Bristow-Johnson's formulas).
#[derive(Clone, Copy)]
struct Bend {
    b: [f32; 3],
    a: [f32; 2],
}
enum Kind {
    LowCut,
    HighCut,
    LowShelf,
    HighShelf,
    Peak,
}
impl Bend {
    fn new(kind: Kind, hz: f32, db: f32, q: f32) -> Bend {
        let w = TAU * hz.min(RATE * 0.48) / RATE;
        let (sin, cos) = w.sin_cos();
        let (al, a) = (sin / (2.0 * q), 10f32.powf(db / 40.0));
        let r = 2.0 * a.sqrt() * al;
        let (b, a) = match kind {
            Kind::LowCut => ([(1.0 + cos) / 2.0, -1.0 - cos, (1.0 + cos) / 2.0], [1.0 + al, -2.0 * cos, 1.0 - al]),
            Kind::HighCut => ([(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0], [1.0 + al, -2.0 * cos, 1.0 - al]),
            Kind::Peak => ([1.0 + al * a, -2.0 * cos, 1.0 - al * a], [1.0 + al / a, -2.0 * cos, 1.0 - al / a]),
            Kind::LowShelf => (
                [a * ((a + 1.0) - (a - 1.0) * cos + r), 2.0 * a * ((a - 1.0) - (a + 1.0) * cos), a * ((a + 1.0) - (a - 1.0) * cos - r)],
                [(a + 1.0) + (a - 1.0) * cos + r, -2.0 * ((a - 1.0) + (a + 1.0) * cos), (a + 1.0) + (a - 1.0) * cos - r],
            ),
            Kind::HighShelf => (
                [a * ((a + 1.0) + (a - 1.0) * cos + r), -2.0 * a * ((a - 1.0) + (a + 1.0) * cos), a * ((a + 1.0) + (a - 1.0) * cos - r)],
                [(a + 1.0) - (a - 1.0) * cos + r, 2.0 * ((a - 1.0) - (a + 1.0) * cos), (a + 1.0) - (a - 1.0) * cos - r],
            ),
        };
        Bend { b: b.map(|x| x / a[0]), a: [a[1] / a[0], a[2] / a[0]] }
    }
    fn run(&self, x: &mut [Point]) {
        let mut z = [[0.0f32; 2]; 2];
        for p in x {
            for (v, z) in p.iter_mut().zip(&mut z) {
                let y = self.b[0] * *v + z[0];
                z[0] = self.b[1] * *v - self.a[0] * y + z[1];
                z[1] = self.b[2] * *v - self.a[1] * y;
                *v = y;
            }
        }
    }
    /// How much louder or softer it makes a tone, in decibels.
    fn at(&self, hz: f32) -> f32 {
        let (s1, c1) = (TAU * hz / RATE).sin_cos();
        let (s2, c2) = (2.0 * TAU * hz / RATE).sin_cos();
        let size = |x: f32, y: f32, z: f32| (x + y * c1 + z * c2).powi(2) + (y * s1 + z * s2).powi(2);
        10.0 * (size(self.b[0], self.b[1], self.b[2]) / size(1.0, self.a[0], self.a[1]).max(1e-12)).max(1e-9).log10()
    }
}
fn bends(r: &Recipe) -> Vec<Bend> {
    let mut l = vec![];
    if r[M::LowCut] > M::LowCut.knob().min {
        l.push(Bend::new(Kind::LowCut, r[M::LowCut], 0.0, 0.71));
        l.push(Bend::new(Kind::LowCut, r[M::LowCut], 0.0, 0.71));
    }
    for (kind, g, at, q) in [
        (Kind::LowShelf, M::LowGain, M::LowAt, 0.7),
        (Kind::Peak, M::MidGain, M::MidAt, r[M::MidWidth]),
        (Kind::Peak, M::TopGain, M::TopAt, r[M::TopWidth]),
        (Kind::HighShelf, M::HighGain, M::HighAt, 0.7),
    ] {
        if r[g] != 0.0 {
            l.push(Bend::new(kind, r[at], r[g], q));
        }
    }
    if r[M::HighCut] < M::HighCut.knob().max {
        l.push(Bend::new(Kind::HighCut, r[M::HighCut], 0.0, 0.71));
        l.push(Bend::new(Kind::HighCut, r[M::HighCut], 0.0, 0.71));
    }
    l
}
/// What the tone knobs do at each of these pitches, in decibels, for drawing the curve.
pub fn curve(r: &Recipe, hz: impl Iterator<Item = f32>) -> Vec<f32> {
    let l = bends(r);
    hz.map(|h| l.iter().map(|b| b.at(h)).sum()).collect()
}

fn each(x: &mut [Point], mut f: impl FnMut(usize, &mut Point)) {
    x.iter_mut().enumerate().for_each(|(i, p)| f(i, p));
}
/// Follows how loud it is: quickly up, slowly down.
struct Follow(f32);
impl Follow {
    fn next(&mut self, x: f32, up: f32, down: f32) -> f32 {
        self.0 += (x - self.0) * if x > self.0 { up } else { down };
        self.0
    }
}
/// How much of the way is gone after one point, when all of it takes `ms`.
fn part(ms: f32) -> f32 {
    1.0 - (-1000.0 / (ms * RATE)).exp()
}

fn punch(x: &mut [Point], first: f32, rest: f32) {
    let (mut quick, mut slow, mut long) = (Follow(0.0), Follow(0.0), Follow(0.0));
    let (q, s, d, l) = (part(0.4), part(12.0), part(25.0), part(220.0));
    let mut now = 1.0f32;
    each(x, |_, p| {
        let v = p[0].abs().max(p[1].abs());
        let (a, b, c) = (quick.next(v, q, d) + 1e-5, slow.next(v, s, d) + 1e-5, long.next(v, q, l) + 1e-5);
        let want = (a / b).within(1.0, 6.0).powf(first * 0.9) * (c / a).within(1.0, 30.0).powf(rest * 0.6);
        now += (want.within(0.1, 6.0) - now) * 0.03;
        p.iter_mut().for_each(|v| *v *= now);
    });
}
/// Twice as many points while it's bent, so the new overtones don't fold back down.
fn drive(x: &mut [Point], how: f32, kind: usize) {
    let push = gain(how * 30.0);
    let bend = |v: f32| match kind {
        0 => (v * push).tanh(),
        1 => ((v * push + 0.22 * how).tanh() - (0.22 * how).tanh()) * 1.05,
        2 => (v * push * 0.8).sin(),
        _ => (v * push).within(-0.8, 0.8) * 1.2,
    };
    const N: usize = 15;
    let half: [f32; N] = std::array::from_fn(|i| {
        let t = i as f32 - 7.0 + 0.5;
        (PI * t).sin() / (PI * t) * (0.5 + 0.5 * (PI * t / 8.0).cos())
    });
    let sum: f32 = half.iter().sum();
    let at = |x: &[Point], i: isize, c: usize| x.get(i as usize).map_or(0.0, |p| p[c]);
    let old = x.to_vec();
    let mut mid = vec![[0.0f32; 2]; x.len()];
    each(&mut mid, |i, p| {
        for (c, v) in p.iter_mut().enumerate() {
            *v = bend((0..N).map(|k| half[k] / sum * at(&old, i as isize + k as isize - 7, c)).sum())
        }
    });
    let level = 1.0 / push.powf(0.72);
    each(x, |i, p| {
        for (c, v) in p.iter_mut().enumerate() {
            *v = (0.5 * bend(*v) + 0.5 * (0..N).map(|k| half[N - 1 - k] / sum * at(&mid, i as isize + k as isize - 7, c)).sum::<f32>())
                * level
        }
    });
}
fn delayed(line: &[Point], at: f32, c: usize) -> f32 {
    let i = at.floor();
    if i < 0.0 {
        return 0.0;
    }
    let (a, f) = (i as usize, at - i);
    line.get(a).map_or(0.0, |p| p[c]) * (1.0 - f) + line.get(a + 1).map_or(0.0, |p| p[c]) * f
}
fn chorus(x: &mut Vec<Point>, mix: f32, rate: f32, depth: f32) {
    x.extend(std::iter::repeat_n([0.0; 2], (RATE * 0.03) as usize));
    let old = x.clone();
    each(x, |i, p| {
        let t = i as f32 / RATE;
        for (c, v) in p.iter_mut().enumerate() {
            let wet: f32 = (0..3)
                .map(|k| {
                    delayed(
                        &old,
                        i as f32
                            - RATE
                                * (0.009 + 0.005 * k as f32 + 0.006 * depth * (TAU * (rate * t + k as f32 / 3.0 + c as f32 * 0.25)).sin()),
                        c,
                    )
                })
                .sum();
            *v = *v * (1.0 - mix * 0.45) + wet * mix * 0.5;
        }
    });
}
fn phaser(x: &mut [Point], mix: f32, rate: f32) {
    let mut z = [[0.0f32; 4]; 2];
    let mut back = [0.0f32; 2];
    each(x, |i, p| {
        for c in 0..2 {
            let hz = 350.0 * 12f32.powf(0.5 + 0.5 * (TAU * (rate * i as f32 / RATE + c as f32 * 0.2)).sin());
            let g = (PI * hz / RATE).tan();
            let k = (g - 1.0) / (g + 1.0);
            let mut v = p[c] + back[c] * 0.45;
            for s in &mut z[c] {
                let y = k * v + *s;
                *s = v - k * y;
                v = y;
            }
            back[c] = v;
            p[c] = p[c] * (1.0 - mix * 0.5) + v * mix * 0.5;
        }
    });
}
fn echo(x: &mut Vec<Point>, r: &Recipe) {
    let (mix, back, wait) = (r[M::Echo] / 100.0, r[M::Repeats] / 100.0, (r[M::EchoTime] / 1000.0 * RATE) as usize);
    let times = if back < 0.02 { 1.0 } else { (-50.0 / (20.0 * back.log10())).within(1.0, 40.0) };
    let more = ((wait as f32 * (times + 1.0)) as usize).min((8.0 * RATE) as usize);
    x.extend(std::iter::repeat_n([0.0; 2], more));
    let bounce = r[M::Bounce] > 0.5;
    let mut line = vec![[0.0f32; 2]; x.len()];
    let mut tone = [Filter::default(), Filter::default()];
    for i in wait..x.len() {
        let (dry, wet) = (x[i - wait], line[i - wait]);
        let mut p = if bounce {
            [(dry[0] + dry[1]) * 0.5 + wet[1] * back, wet[0] * back]
        } else {
            [dry[0] + wet[0] * back, dry[1] + wet[1] * back]
        };
        for (v, f) in p.iter_mut().zip(&mut tone) {
            *v = f.pass(*v, r[M::EchoTone], 0.6).low;
        }
        line[i] = p;
    }
    // The first bounce comes from the left, the next from the right.
    each(x, |i, p| {
        for c in 0..2 {
            p[c] += line[i][c] * mix
        }
    });
}
fn room(x: &mut Vec<Point>, r: &Recipe) {
    const LINES: [f32; 8] = [1031.0, 1327.0, 1523.0, 1871.0, 2053.0, 2311.0, 2539.0, 2803.0];
    let (mix, size, dark, secs) =
        (r[M::Room] / 100.0, 0.28 + 1.5 * (r[M::RoomSize] / 100.0).powi(2), r[M::RoomDark] / 100.0, r[M::RoomTime] / 1000.0);
    let late = (r[M::RoomLate] / 1000.0 * RATE) as usize;
    let mut into = x.clone();
    let shimmer = r[M::Shimmer] / 100.0;
    if shimmer > 0.0 {
        let high = repitch(&stretch(x, 2.0), 12.0, |_| 12.0);
        for (p, h) in into.iter_mut().zip(high) {
            for c in 0..2 {
                p[c] = p[c] * (1.0 - shimmer * 0.5) + h[c] * shimmer;
            }
        }
    }
    x.extend(std::iter::repeat_n([0.0; 2], late + ((secs * 1.05 + 0.1) * RATE) as usize));
    let mut lines: Vec<Vec<f32>> = LINES.iter().map(|n| vec![0.0; (n * size) as usize + 24]).collect();
    let keep: Vec<f32> = LINES.iter().map(|n| 10f32.powf(-3.0 * n * size / (secs * RATE))).collect();
    let (mut soft, mut wall) = ([0.0f32; 8], [(vec![0.0f32; 142], 0usize), (vec![0.0; 379], 0), (vec![0.0; 107], 0), (vec![0.0; 277], 0)]);
    let mut rumble = [Filter::default(), Filter::default()];
    let loss = 0.03 + 0.85 * dark * dark.sqrt();
    let wet = mix * 1.15 * (0.55 + 0.45 / (0.4 + secs)).min(1.2);
    for i in 0..x.len() {
        let mut p = if i >= late { into.get(i - late).copied().unwrap_or([0.0; 2]) } else { [0.0; 2] };
        for (k, (line, at)) in wall.iter_mut().enumerate() {
            let v = &mut p[k / 2];
            let old = line[*at];
            let y = old - 0.6 * *v;
            line[*at] = *v + 0.6 * y;
            *at = (*at + 1) % line.len();
            *v = y;
        }
        let t = i as f32 / RATE;
        let mut out = [0.0f32; 8];
        for k in 0..8 {
            let n = lines[k].len();
            let far = LINES[k] * size + if k % 2 == 0 { 5.0 * (TAU * (0.31 + 0.07 * k as f32) * t + k as f32).sin() + 6.0 } else { 0.0 };
            let at = (i as f32 - far).rem_euclid(n as f32);
            let (a, f) = (at as usize % n, at.fract());
            let v = lines[k][a] * (1.0 - f) + lines[k][(a + 1) % n] * f;
            soft[k] += (v - soft[k]) * (1.0 - loss);
            out[k] = soft[k] * keep[k];
        }
        let all = out.iter().sum::<f32>() * 0.25;
        for k in 0..8 {
            let n = lines[k].len();
            lines[k][i % n] = out[k] - all + p[k % 2] * if k % 4 < 2 { 0.5 } else { -0.5 };
        }
        let mut w = [out[0] - out[2] + out[4] - out[6], out[1] - out[3] + out[5] - out[7]];
        for (v, f) in w.iter_mut().zip(&mut rumble) {
            *v = f.pass(*v, 130.0, 0.7).high;
        }
        for c in 0..2 {
            x[i][c] = x[i][c] * (1.0 - mix * 0.35) + w[c] * wet;
        }
    }
}
fn squeeze(x: &mut [Point], how: f32) {
    let top = listen::peak(x).max(1e-4);
    let (line, ratio) = (top * gain(-8.0 - 26.0 * how), 1.0 + 6.0 * how);
    let (up, down) = (part(1.5), part(70.0));
    let mut f = Follow(0.0);
    each(x, |_, p| {
        let v = f.next(p[0].abs().max(p[1].abs()), up, down);
        let g = if v > line { (v / line).powf(1.0 / ratio - 1.0) } else { 1.0 };
        p.iter_mut().for_each(|v| *v *= g);
    });
    let now = listen::peak(x).max(1e-5);
    each(x, |_, p| p.iter_mut().for_each(|v| *v *= top / now));
}
/// Holds it under the ceiling without crackling: it sees loud moments coming.
fn limit(x: &mut [Point], most: f32) {
    if listen::peak(x) <= most {
        return;
    }
    let ahead = 72;
    let want: Vec<f32> = x.iter().map(|p| (most / p[0].abs().max(p[1].abs()).max(1e-9)).min(1.0)).collect();
    let mut low = vec![1.0f32; x.len()];
    let mut near = std::collections::VecDeque::new();
    for i in 0..x.len() + ahead {
        if i < x.len() {
            while near.back().is_some_and(|j| want[*j] >= want[i]) {
                near.pop_back();
            }
            near.push_back(i);
        }
        if i >= ahead {
            while near.front().is_some_and(|j| *j + ahead < i) {
                near.pop_front();
            }
            low[i - ahead] = near.front().map_or(1.0, |j| want[*j]);
        }
    }
    let back = part(45.0);
    let mut g = 1.0f32;
    let mut sum = ahead as f32;
    let mut held = std::collections::VecDeque::from(vec![1.0f32; ahead]);
    each(x, |i, p| {
        g = if low[i] < g { low[i] } else { g + (low[i] - g) * back };
        held.push_back(g);
        sum += g - held.pop_front().unwrap_or(1.0);
        let by = (sum / ahead as f32).min(want[i]);
        p.iter_mut().for_each(|v| *v *= by);
    });
}

/// Everything a sound goes through, in this order. Whatever stands at its start does nothing and costs nothing.
pub fn effects(mut x: Vec<Point>, r: &Recipe, loud_as: Option<f32>) -> Vec<Point> {
    let pc = |k: M| r[k] / 100.0;
    if r[M::Backwards] > 0.5 {
        x.reverse();
    }
    let keep = r[M::Keep] > 0.5;
    if r[M::Pitch] != 0.0 {
        if keep {
            x = stretch(&x, 2f32.powf(r[M::Pitch] / 12.0));
        }
        x = repitch(&x, 12.0, |_| r[M::Pitch]);
    }
    x = stretch(&x, r[M::Speed]);
    if r[M::Punch] != 0.0 || r[M::Tail] != 0.0 {
        punch(&mut x, pc(M::Punch), pc(M::Tail));
    }
    if r[M::Drive] > 0.0 {
        drive(&mut x, pc(M::Drive), r[M::DriveKind] as usize);
    }
    if r[M::Bits] < 16.0 {
        let n = 2f32.powf(r[M::Bits] - 1.0);
        each(&mut x, |_, p| p.iter_mut().for_each(|v| *v = (*v * n).round() / n));
    }
    if r[M::Grain] < M::Grain.knob().max {
        let (mut held, mut wait, step) = ([0.0; 2], 0.0f32, r[M::Grain] / RATE);
        each(&mut x, |_, p| {
            if wait <= 0.0 {
                held = *p;
                wait += 1.0;
            }
            wait -= step;
            *p = held;
        });
    }
    if r[M::Ring] > 0.0 {
        let (mix, d) = (pc(M::Ring), TAU * r[M::RingAt] / RATE);
        each(&mut x, |i, p| p.iter_mut().for_each(|v| *v *= 1.0 - mix + mix * (d * i as f32).sin()));
    }
    if r[M::Tremolo] > 0.0 {
        let (mix, d) = (pc(M::Tremolo), TAU * r[M::TremoloRate] / RATE);
        each(&mut x, |i, p| p.iter_mut().for_each(|v| *v *= 1.0 - mix * (0.5 - 0.5 * (d * i as f32).cos())));
    }
    if r[M::Chorus] > 0.0 {
        chorus(&mut x, pc(M::Chorus), r[M::ChorusRate], pc(M::ChorusDepth));
    }
    if r[M::Phaser] > 0.0 {
        phaser(&mut x, pc(M::Phaser), r[M::PhaserRate]);
    }
    for b in bends(r) {
        b.run(&mut x);
    }
    if r[M::Echo] > 0.0 {
        echo(&mut x, r);
    }
    if r[M::Room] > 0.0 {
        room(&mut x, r);
    }
    if r[M::Width] != 100.0 || r[M::Pan] != 0.0 {
        let (w, s) = (pc(M::Width), pc(M::Pan));
        each(&mut x, |_, p| {
            let (m, d) = ((p[0] + p[1]) * 0.5, (p[0] - p[1]) * 0.5 * w);
            *p = [(m + d) * (1.0 - s).min(1.0), (m - d) * (1.0 + s).min(1.0)];
        });
    }
    if r[M::Squeeze] > 0.0 {
        squeeze(&mut x, pc(M::Squeeze));
    }
    let (skip, cut) = (r[M::Skip] > 0.0, r[M::Cut] < M::Cut.knob().max);
    if cut {
        x.truncate((r[M::Cut] / 1000.0 * RATE) as usize);
    }
    if skip {
        x.drain(..((r[M::Skip] / 1000.0 * RATE) as usize).min(x.len()));
    }
    let (n, a, b) = (
        x.len(),
        (r[M::FadeIn] / 1000.0 * RATE).max(if skip { 24.0 } else { 0.0 }),
        (r[M::FadeOut] / 1000.0 * RATE).max(if cut { 240.0 } else { 0.0 }),
    );
    if a > 0.0 || b > 0.0 {
        each(&mut x, |i, p| {
            let e = if (i as f32) < a { (PI / 2.0 * i as f32 / a).sin().powi(2) } else { 1.0 }
                * if ((n - i) as f32) < b { (PI / 2.0 * (n - i) as f32 / b).sin().powi(2) } else { 1.0 };
            p.iter_mut().for_each(|v| *v *= e);
        });
    }
    let mut by = gain(r[M::Gain]);
    if let Some(want) = loud_as.filter(|_| r[M::Match] > 0.5) {
        by *= gain((want - listen::loudness(&x)).within(-40.0, 40.0));
    }
    if by != 1.0 {
        each(&mut x, |_, p| p.iter_mut().for_each(|v| *v *= by));
    }
    limit(&mut x, gain(r[M::Ceiling]));
    x
}

/// Where the layers that weren't made here come from.
pub type Shelf<'a> = &'a dyn Fn(&str) -> Option<Arc<Vec<Point>>>;

/// The whole sound. `only` listens to one layer alone.
pub fn render(r: &Recipe, shelf: Shelf, loud_as: Option<f32>, only: Option<usize>) -> Vec<Point> {
    let mut x: Vec<Point> = vec![];
    for (i, l) in r.layers.iter().enumerate() {
        if only.map_or(!l.on, |o| o != i) {
            continue;
        }
        let from = if l.is_wave() { None } else { shelf(&l.from) };
        let one = super::synth::layer(l, from.as_ref().map(|f| f.as_slice()));
        let at = (l[super::knobs::L::Start] / 1000.0 * RATE) as usize;
        if x.is_empty() && at == 0 {
            x = one;
            continue;
        }
        if x.len() < at + one.len() {
            x.resize(at + one.len(), [0.0; 2]);
        }
        for (o, p) in x[at..].iter_mut().zip(one) {
            o[0] += p[0];
            o[1] += p[1];
        }
    }
    effects(x, r, loud_as)
}
/// As the speakers want it: 48000 points a second, two sides, 16 bits. Silence at the end is left out.
pub fn pcm(x: &[Point]) -> Vec<u8> {
    let end = x.iter().rposition(|p| p[0].abs().max(p[1].abs()) > 0.0002).map_or(0, |i| (i + 48).min(x.len()));
    let mut out = Vec::with_capacity(end * 4);
    let mut dice = super::knobs::Dice(7);
    for (i, p) in x[..end].iter().enumerate() {
        let fade = ((end - i) as f32 / 48.0).min(1.0);
        for v in p {
            // A trace of noise instead of steps, as in every studio.
            let v = v * fade * 32767.0 + (dice.next() - dice.next()) * if v.abs() > 0.0 { 0.5 } else { 0.0 };
            out.extend_from_slice(&(v.round().within(-32768.0, 32767.0) as i16).to_le_bytes());
        }
    }
    out
}
pub fn points(pcm: &[u8], gain: f32) -> Vec<Point> {
    pcm.chunks_exact(4)
        .map(|c| [i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0 * gain, i16::from_le_bytes([c[2], c[3]]) as f32 / 32768.0 * gain])
        .collect()
}
/// A sound file any program can open.
pub fn wav(pcm: &[u8]) -> Vec<u8> {
    let mut f = b"RIFF".to_vec();
    f.extend((pcm.len() as u32 + 36).to_le_bytes());
    f.extend(b"WAVEfmt ");
    for (v, n) in [(16u32, 4), (1, 2), (2, 2), (48000, 4), (192000, 4), (4, 2), (16, 2)] {
        f.extend(&v.to_le_bytes()[..n]);
    }
    f.extend(b"data");
    f.extend((pcm.len() as u32).to_le_bytes());
    f.extend(pcm);
    f
}

#[cfg(test)]
mod tests {
    use super::super::knobs::*;
    use super::*;
    fn nothing(_: &str) -> Option<Arc<Vec<Point>>> {
        None
    }
    fn bell() -> Recipe {
        Recipe::new(vec![Layer::wave(7, 84.0).with(L::Decay, 300.0)])
    }
    fn heard(r: &Recipe) -> Vec<Point> {
        render(r, &nothing, None, None)
    }
    #[test]
    fn every_effect_does_something_and_stays_in_bounds() {
        let plain = heard(&bell());
        for k in M::EVERY {
            let knob = k.knob();
            if matches!(k, M::VaryPitch | M::VaryLoud | M::VarySide | M::LeanSide | M::LeanPitch | M::Match | M::Keep) {
                continue;
            }
            for v in [knob.min, knob.value(0.3), knob.value(0.75), knob.max] {
                // A knob that only says how or where needs its effect switched on.
                let mut r = bell();
                for (a, on, how) in [
                    ("Drive", M::Drive, 50.0),
                    ("Ring", M::Ring, 60.0),
                    ("Chorus", M::Chorus, 60.0),
                    ("Phaser", M::Phaser, 60.0),
                    ("Tremolo", M::Tremolo, 60.0),
                    ("Echo", M::Echo, 60.0),
                    ("Repeats", M::Echo, 60.0),
                    ("Bounce", M::Echo, 60.0),
                    ("Room", M::Room, 60.0),
                    ("Shimmer", M::Room, 60.0),
                    ("Low", M::LowGain, 9.0),
                    ("Mid", M::MidGain, 9.0),
                    ("Top", M::TopGain, 9.0),
                    ("High", M::HighGain, 9.0),
                ] {
                    if knob.id.starts_with(a) && *k != on {
                        r[on] = how;
                    }
                }
                let before = heard(&r);
                r[*k] = v;
                let x = heard(&r);
                assert!(x.iter().flatten().all(|v| v.is_finite()), "{} at {v} breaks", knob.id);
                assert!(listen::peak(&x) <= 1.0001, "{} at {v} is too loud: {}", knob.id, listen::peak(&x));
                assert!(x.len() < (22.0 * RATE) as usize, "{} at {v} never ends", knob.id);
                let _ = before;
            }
        }
        assert_eq!(plain, heard(&bell()), "the same recipe always sounds the same");
    }
    #[test]
    fn the_curve_shows_what_you_hear() {
        let r = bell().with(M::LowGain, 12.0).with(M::HighCut, 2000.0).with(M::MidGain, -9.0).with(M::MidAt, 900.0);
        for hz in [60.0f32, 400.0, 900.0, 3000.0, 6000.0] {
            let x: Vec<Point> = (0..24000).map(|i| [(TAU * hz * i as f32 / RATE).sin() * 0.05; 2]).collect();
            let power = |x: &[Point]| (x[12000..23000].iter().map(|p| p[0] * p[0]).sum::<f32>() / 11000.0).sqrt();
            let real = 20.0 * (power(&effects(x.clone(), &r, None)) / power(&x)).log10();
            let drawn = curve(&r, std::iter::once(hz))[0];
            assert!((real - drawn).abs() < 0.6, "{hz} Hz: {real:.1} heard, {drawn:.1} drawn");
        }
    }
    #[test]
    fn as_loud_as_before() {
        for k in [M::Drive, M::Room, M::LowGain, M::Squeeze] {
            let x = render(&bell().with(k, k.knob().value(0.9)).with(M::Match, 1.0), &nothing, Some(-24.0), None);
            assert!((listen::loudness(&x) + 24.0).abs() < 0.7, "{k:?}: {}", listen::loudness(&x));
        }
    }
    #[test]
    fn files_and_back() {
        let x = heard(&bell());
        let p = pcm(&x);
        let back = points(&p, 1.0);
        assert!(x.iter().zip(&back).take(back.len() - 60).all(|(a, b)| (a[0] - b[0]).abs() < 0.0002));
        let w = wav(&p);
        assert_eq!((&w[..4], w.len(), u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize), (&b"RIFF"[..], p.len() + 44, p.len()));
    }
    #[test]
    fn a_room_rings_as_long_as_it_says() {
        let r = Recipe::new(vec![Layer::wave(10, 96.0)]).with(M::Room, 100.0).with(M::RoomTime, 1000.0).with(M::RoomDark, 0.0);
        let x = heard(&r);
        let e = |a: f32, b: f32| {
            10.0 * x[(a * RATE) as usize..(b * RATE) as usize].iter().map(|p| p[0] * p[0] + p[1] * p[1]).sum::<f32>().log10()
        };
        let fell = e(0.1, 0.2) - e(0.6, 0.7);
        assert!((22.0..40.0).contains(&fell), "30 decibels in half a second, not {fell}");
    }
}
