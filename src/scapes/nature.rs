//! Outdoors: rain, thunder, wind, waves, a stream, a fire, birds and crickets.
//!
//! None of it is a recording. Each sound is worked out from what makes it: drops, bubbles, gusts, sparks.
use super::dsp::*;
use crate::base::Within;
use std::f32::consts::{PI, TAU};

/// Something that can be heard. `tone` is its second dial, from 0 to 1.
pub trait Source: Send {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice);
    /// Lightning just struck: how near, and on which side. You see it before you hear it.
    fn struck(&mut self) -> Option<[f32; 2]> {
        None
    }
}

/// Rain: a bed of countless far drops, and single ones close by.
#[derive(Default)]
pub struct Rain {
    bed: [[Pole; 3]; 2],
    low: [Pole; 2],
    swell: Slow,
    near: Now,
    drops: Pings,
    splash: Bursts,
}
impl Source for Rain {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let swell = 0.82 + 0.36 * self.swell.step(d, (3.0, 9.0));
        let (bright, thin, dull) = (pole(3600.0 + 4600.0 * tone), pole(760.0 - 460.0 * tone), pole(380.0));
        let (fine, spikes) = (0.10 + 0.20 * tone, 0.62 - 0.2 * tone);
        for p in out.iter_mut() {
            for c in 0..2 {
                let w = d.hiss();
                // Mostly quiet with a spike now and then: that's what many small drops are.
                let x = w * fine + w * w * w * w * w * spikes;
                let b = &mut self.bed[c];
                let x = b[0].low(x, bright);
                let x = b[1].high(x, thin);
                let x = b[2].low(x, bright);
                p[c] += (x + self.low[c].low(w, dull) * 0.55 * tone * tone) * swell;
            }
        }
        for _ in 0..self.near.times(16.0 + 74.0 * tone, d) {
            let close = d.unit().powi(3);
            let side = d.between(-0.95, 0.95);
            if d.chance(0.2) {
                let hz = d.pitch(420.0, 1500.0);
                self.drops.add(Tone { hz, secs: d.between(0.03, 0.075), loud: 0.02 + 0.13 * close, side, slide: d.between(1.1, 1.5) }, d);
            } else {
                let hz = d.pitch(1700.0, 7600.0);
                self.splash.add(
                    Puff { hz, narrow: 1.3, rise: 0.0004, secs: d.between(0.004, 0.016), loud: 0.05 + 0.5 * close, side, slide: 0.8 },
                    d,
                );
            }
        }
        self.drops.run(out);
        self.splash.run(out, d);
    }
}

/// Thunder: comes now and then, near or far, and rolls away.
pub struct Thunder {
    wait: f32,
    t: f32,
    near: f32,
    side: f32,
    rolls: Vec<[f32; 3]>,
    brown: [Brown; 2],
    low: [Band; 2],
    crack: [Band; 2],
    rough: Slow,
    was: f32,
    struck: bool,
}
impl Default for Thunder {
    fn default() -> Self {
        Thunder {
            wait: 5.0,
            t: 1e3,
            near: 0.0,
            side: 0.0,
            rolls: vec![],
            brown: Default::default(),
            low: Default::default(),
            crack: Default::default(),
            rough: Slow::default(),
            was: 0.0,
            struck: false,
        }
    }
}
impl Source for Thunder {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        self.wait -= TICK;
        if self.wait <= 0.0 {
            self.wait = d.between(17.0, 58.0) / (0.7 + 0.9 * tone);
            self.near = (tone * 0.75 + d.between(-0.25, 0.4)).within(0.05, 1.0);
            self.side = d.between(-0.6, 0.6);
            // Light is there at once, the sound takes about three seconds for each kilometre.
            self.t = -(0.2 + 3.2 * (1.0 - self.near));
            self.struck = true;
            let n = 5 + (d.unit() * 5.0) as usize;
            let mut at = 0.0;
            self.rolls = (0..n)
                .map(|i| {
                    at += d.between(0.15, 1.15);
                    [at, d.between(0.5, 1.9), d.between(0.35, 1.0) * 0.86f32.powi(i as i32)]
                })
                .collect();
        }
        if self.t > 16.0 {
            return;
        }
        self.t += TICK;
        let t = self.t;
        if t < 0.0 {
            self.was = 0.0;
            return;
        }
        let roll: f32 = self
            .rolls
            .iter()
            .map(|[at, long, loud]| {
                let x = (t - at) / long;
                if x <= 0.0 { 0.0 } else { loud * (x * 9.0).min(1.0) * (-x * 1.7).exp() }
            })
            .sum();
        let rough = 0.55 + 0.9 * self.rough.step(d, (0.05, 0.16));
        let now = roll * rough * (0.35 + 0.65 * self.near);
        let deep = Tune::new(62.0 + 210.0 * self.near * (-t * 0.45).exp() + 55.0 * roll, 0.75);
        // A near one tears the air first.
        let tear = if self.near > 0.5 {
            (self.near - 0.5)
                * 2.0
                * ((t * 60.0).min(1.0) * (-t * 5.5).exp() + 0.5 * if t > 0.13 { ((t - 0.13) * -8.0).exp() } else { 0.0 })
        } else {
            0.0
        };
        let torn = Tune::new(260.0 + 4600.0 * (-t * 7.0).exp(), 0.6);
        let s = sides(self.side);
        for (i, p) in out.iter_mut().enumerate() {
            let k = self.was + (now - self.was) * i as f32 / N as f32;
            for c in 0..2 {
                let w = d.hiss();
                p[c] += (self.low[c].low(self.brown[c].next(w), &deep) * k * 3.4
                    + if tear > 0.001 { self.crack[c].low(w, &torn) * tear * 1.5 } else { 0.0 })
                    * s[c];
            }
        }
        self.was = now;
    }
    fn struck(&mut self) -> Option<[f32; 2]> {
        std::mem::take(&mut self.struck).then_some([self.near, self.side])
    }
}

/// Wind: gusts that open and close, and a faint whistle when they're strong.
#[derive(Default)]
pub struct Wind {
    gust: Slow,
    mood: Slow,
    own: [Slow; 2],
    pink: [Pink; 2],
    body: [Band; 2],
    hole: [Band; 2],
    air: [Pole; 2],
    reed: Slow,
}
impl Source for Wind {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let gust = self.gust.step(d, (1.6, 5.5));
        let mood = self.mood.step(d, (9.0, 24.0));
        let reed = self.reed.step(d, (1.2, 4.0));
        for c in 0..2 {
            let own = self.own[c].step(d, (0.5, 1.8));
            let g = ((0.62 * gust + 0.38 * own) * (0.45 + 0.75 * mood)).within(0.0, 1.0);
            let body = Tune::new(150.0 + (260.0 + 760.0 * tone) * g, 0.7);
            let hole = Tune::new(430.0 + 520.0 * reed * (0.4 + tone) + 180.0 * g, 15.0);
            let loud = 0.22 + (0.55 + 0.65 * tone) * g * g + 0.22 * g;
            let whistle = 0.5 * tone * g * g * g;
            let leaves = 0.05 * (1.0 - tone * 0.4) * g;
            for p in out.iter_mut() {
                let w = d.hiss();
                let x = self.pink[c].next(w);
                p[c] +=
                    self.body[c].low(x, &body) * loud * 1.9 + self.hole[c].band(x, &hole) * whistle + self.air[c].high(w, 0.22) * leaves;
            }
        }
    }
}

struct Wave {
    t: f32,
    secs: f32,
    loud: f32,
    lead: f32,
    pink: [Pink; 2],
    low: [Band; 2],
}
/// Waves: three at a time, each swells, breaks and draws back over the sand.
pub struct Waves {
    list: [Wave; 3],
    deep: [Brown; 2],
    hum: [Pole; 2],
}
impl Default for Waves {
    fn default() -> Self {
        let wave = |i: usize| Wave {
            t: 0.1 + 0.33 * i as f32,
            secs: 10.0 + i as f32,
            loud: 0.8,
            lead: 0.02,
            pink: Default::default(),
            low: Default::default(),
        };
        Waves { list: [wave(0), wave(1), wave(2)], deep: Default::default(), hum: Default::default() }
    }
}
impl Source for Waves {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        for w in &mut self.list {
            w.t += TICK / w.secs;
            if w.t >= 1.0 {
                w.t -= 1.0;
                w.secs = d.between(8.5, 13.5) * (1.12 - 0.3 * tone);
                w.loud = d.between(0.5, 1.0);
                w.lead = d.between(-0.045, 0.045);
            }
            for c in 0..2 {
                // It reaches one ear a little before the other.
                let x = (w.t + if c == 0 { w.lead } else { -w.lead }).within(0.0, 1.0);
                const BREAKS: f32 = 0.4;
                let (loud, hz) = if x < BREAKS {
                    let k = x / BREAKS;
                    (0.62 * k.powf(2.4), 220.0 + 760.0 * k * k)
                } else {
                    let k = (x - BREAKS) / (1.0 - BREAKS);
                    let hit = (k * 14.0).min(1.0);
                    let back = (1.0 - k).powf(2.1);
                    (
                        0.62 + 0.38 * hit - 0.62 * (1.0 - back) - 0.38 * hit * (1.0 - back),
                        980.0 + (2100.0 + 2600.0 * tone) * hit * (-k * 2.6).exp() + 900.0 * k,
                    )
                };
                let t = Tune::new(hz, 0.62);
                let loud = loud.max(0.0) * w.loud * (0.65 + 0.5 * tone);
                for p in out.iter_mut() {
                    p[c] += w.low[c].low(w.pink[c].next(d.hiss()), &t) * loud * 1.7;
                }
            }
        }
        let k = pole(95.0 + 60.0 * tone);
        for p in out.iter_mut() {
            for c in 0..2 {
                p[c] += self.hum[c].low(self.deep[c].next(d.hiss()), k) * (0.16 + 0.5 * tone);
            }
        }
    }
}

/// A stream: bubbles of every size, each a small tone that rises as it bursts.
#[derive(Default)]
pub struct Stream {
    rush: Slow,
    pour: Slow,
    bubbles: Pings,
    next: Now,
    pink: [Pink; 2],
    bed: [Band; 2],
}
impl Source for Stream {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let rush = self.rush.step(d, (0.12, 0.7));
        let pour = self.pour.step(d, (1.5, 5.0));
        for _ in 0..self.next.times((34.0 + 210.0 * tone) * (0.35 + 1.3 * rush), d) {
            let size = d.unit();
            let hz = 2300.0 * (0.17f32).powf(size * (0.72 + 0.28 * tone)) * (0.85 + 0.3 * pour);
            let secs = 0.016 + 0.05 * size + 0.02 * d.unit();
            let loud = 0.05 + 0.17 * d.unit().powi(3) * (0.6 + 0.4 * size);
            self.bubbles.add(Tone { hz, secs, loud, side: d.between(-0.8, 0.8), slide: d.between(1.04, 1.4) }, d);
        }
        self.bubbles.run(out);
        let t = Tune::new(620.0 + 500.0 * pour + 500.0 * tone, 0.5);
        for p in out.iter_mut() {
            for c in 0..2 {
                p[c] += self.bed[c].band(self.pink[c].next(d.hiss()), &t) * (0.05 + 0.42 * tone * tone);
            }
        }
    }
}

/// A fire: a flickering rumble, soft hiss, and sparks from tiny to a real pop.
#[derive(Default)]
pub struct Fire {
    flicker: Slow,
    breath: Slow,
    brown: [Brown; 2],
    low: [Pole; 2],
    hiss: [Pole; 2],
    sparks: Bursts,
    pops: Pings,
    next: Now,
    flurry: f32,
}
impl Source for Fire {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let flicker = self.flicker.step(d, (0.07, 0.28));
        let breath = self.breath.step(d, (1.5, 5.0));
        let (roar, k) = ((0.10 + 0.62 * tone) * (0.45 + 0.8 * flicker) * (0.7 + 0.5 * breath), pole(95.0 + 130.0 * tone));
        let sizzle = (0.006 + 0.022 * tone) * (0.3 + breath * breath);
        for p in out.iter_mut() {
            for c in 0..2 {
                let w = d.hiss();
                p[c] += self.low[c].low(self.brown[c].next(w), k) * roar * 1.7 + self.hiss[c].high(w, 0.4) * sizzle;
            }
        }
        // Sparks come in flurries.
        self.flurry *= 0.9985;
        if d.chance(TICK * 0.35) {
            self.flurry = 1.0;
        }
        for _ in 0..self.next.times((2.2 + 6.0 * tone) * (0.6 + 5.0 * self.flurry), d) {
            let size = d.unit().powi(5);
            let side = d.between(-0.55, 0.55);
            self.sparks.add(
                Puff {
                    hz: d.pitch(1300.0, 6800.0) * (1.0 - 0.6 * size),
                    narrow: 1.0 + d.unit(),
                    rise: 0.0002,
                    secs: 0.003 + 0.012 * d.unit() + 0.03 * size,
                    loud: 0.16 + 1.5 * size + 0.25 * d.unit(),
                    side,
                    slide: 0.5,
                },
                d,
            );
            if size > 0.35 {
                self.pops.add(Tone { hz: d.pitch(150.0, 330.0), secs: 0.05, loud: 0.35 * size, side, slide: 0.7 }, d);
            }
        }
        self.sparks.run(out, d);
        self.pops.run(out);
    }
}

/// One sound of a bird: a whistle that bends from one pitch over another to a third.
#[derive(Clone, Copy, Default)]
struct Call {
    secs: f32,
    gap: f32,
    bend: [f32; 3],
    wobble: [f32; 2],
    loud: f32,
}
struct Bird {
    kind: usize,
    hz: f32,
    sides: [f32; 2],
    far: f32,
    wait: f32,
    song: Vec<Call>,
    t: f32,
    phase: f32,
}
impl Bird {
    fn new(i: usize, d: &mut Dice) -> Bird {
        let kind = [0, 3, 1, 2, 0, 4, 1, 3][i % 8];
        let hz = match kind {
            0 => d.pitch(3300.0, 5200.0),
            1 => d.pitch(3900.0, 6100.0),
            2 => d.pitch(1700.0, 2500.0),
            3 => d.pitch(2600.0, 3900.0),
            _ => d.pitch(610.0, 690.0),
        };
        Bird {
            kind,
            hz,
            sides: sides(d.between(-0.9, 0.9)),
            far: d.between(0.25, 1.0) * if kind == 4 { 0.55 } else { 1.0 },
            wait: 0.4 + 2.2 * i as f32 * d.unit(),
            song: vec![],
            t: 0.0,
            phase: 0.0,
        }
    }
    fn sing(&mut self, d: &mut Dice) {
        let c = |secs: f32, gap: f32, bend: [f32; 3], wobble: [f32; 2], loud: f32| Call { secs, gap, bend, wobble, loud };
        self.song = match self.kind {
            // Tweets that jump up.
            0 => {
                let n = 2 + (d.unit() * 4.0) as usize;
                let up = d.between(1.12, 1.4);
                (0..n).map(|_| c(d.between(0.05, 0.1), d.between(0.05, 0.13), [0.9, up, 1.0], [0.0, 0.0], d.between(0.7, 1.0))).collect()
            }
            // A trill.
            1 => {
                let n = 9 + (d.unit() * 14.0) as usize;
                let secs = d.between(0.022, 0.036);
                let gap = secs * 0.55;
                (0..n).map(|i| c(secs, gap, [1.12, 1.0, 0.88], [0.0, 0.0], (0.4 + 0.6 * i as f32 / n as f32) * 0.8)).collect()
            }
            // A blackbird: slow, melodic, with a twist at the end.
            2 => {
                let n = 3 + (d.unit() * 3.0) as usize;
                let steps = [1.0, 1.125, 1.25, 1.335, 1.5, 0.89];
                let mut l: Vec<Call> = (0..n)
                    .map(|_| {
                        let s = *d.of(&steps);
                        c(
                            d.between(0.13, 0.32),
                            d.between(0.03, 0.09),
                            [s * d.between(0.94, 1.0), s, s * d.between(0.92, 1.08)],
                            [d.between(0.0, 30.0), 0.012],
                            d.between(0.7, 1.0),
                        )
                    })
                    .collect();
                l.push(c(0.12, 0.0, [2.0, 2.6, 1.9], [60.0, 0.08], 0.35));
                l
            }
            // A warbler that runs up and down.
            3 => {
                let n = 6 + (d.unit() * 8.0) as usize;
                (0..n)
                    .map(|_| {
                        let s = d.between(0.82, 1.3);
                        c(
                            d.between(0.035, 0.12),
                            d.between(0.012, 0.05),
                            [s, s * d.between(0.8, 1.35), s * d.between(0.85, 1.2)],
                            [d.between(18.0, 55.0), d.between(0.0, 0.05)],
                            d.between(0.45, 1.0),
                        )
                    })
                    .collect()
            }
            // Far away, a cuckoo.
            _ => {
                let n = 2 + (d.unit() * 4.0) as usize;
                (0..n)
                    .flat_map(|_| [c(0.17, 0.12, [1.0, 1.01, 0.99], [0.0, 0.0], 0.9), c(0.27, 0.72, [0.84, 0.835, 0.82], [0.0, 0.0], 1.0)])
                    .collect()
            }
        };
        self.song.reverse();
    }
}
#[derive(Default)]
pub struct Birds(Vec<Bird>);
impl Source for Birds {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        while self.0.len() < 8 {
            let i = self.0.len();
            self.0.push(Bird::new(i, d));
        }
        let many = 2 + (tone * 6.0).round() as usize;
        for b in &mut self.0[..many.min(8)] {
            if b.wait > 0.0 {
                b.wait -= TICK;
                if b.wait <= 0.0 {
                    b.sing(d);
                    b.t = 0.0;
                }
                continue;
            }
            let Some(call) = b.song.last().copied() else {
                b.wait = d.between(2.5, 11.0) * (1.35 - 0.6 * tone) * if b.kind == 4 { 2.2 } else { 1.0 };
                continue;
            };
            for p in out.iter_mut() {
                let x = b.t / call.secs;
                if x < 1.0 {
                    let [a, m, z] = call.bend;
                    let bend = if x < 0.5 { a + (m - a) * (PI * x).sin() } else { m + (z - m) * (1.0 - (PI * x).sin()) };
                    let wobble = 1.0 + call.wobble[1] * (TAU * call.wobble[0] * b.t).sin();
                    b.phase = (b.phase + b.hz * bend * wobble / RATE).fract();
                    let s = (TAU * b.phase).sin();
                    let env = (PI * x).sin().powf(0.7);
                    let y = (s + 0.12 * (2.0 * TAU * b.phase).sin()) * env * call.loud * b.far * 0.2;
                    p[0] += y * b.sides[0];
                    p[1] += y * b.sides[1];
                }
                b.t += 1.0 / RATE;
            }
            if b.t >= call.secs + call.gap {
                b.song.pop();
                b.t = 0.0;
            }
        }
    }
}

struct Cricket {
    hz: f32,
    phase: f32,
    t: f32,
    every: f32,
    beat: f32,
    pulses: f32,
    sides: [f32; 2],
    loud: f32,
    rest: f32,
}
/// A summer night: crickets close by, and the whole meadow behind them.
#[derive(Default)]
pub struct Crickets {
    list: Vec<Cricket>,
    field: [Band; 2],
    hum: Slow,
    t: f32,
}
impl Source for Crickets {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        while self.list.len() < 6 {
            self.list.push(Cricket {
                hz: d.pitch(3900.0, 4900.0),
                phase: 0.0,
                t: d.unit(),
                every: d.between(0.38, 0.62),
                beat: d.between(27.0, 34.0),
                pulses: 3.0 + (d.unit() * 2.0).floor(),
                sides: sides(d.between(-0.95, 0.95)),
                loud: d.between(0.3, 1.0),
                rest: 0.0,
            });
        }
        let many = 2 + (tone * 4.0).round() as usize;
        for c in &mut self.list[..many.min(6)] {
            if c.rest > 0.0 {
                c.rest -= TICK;
                continue;
            }
            for p in out.iter_mut() {
                let x = c.t * c.beat;
                if x < c.pulses {
                    let e = (PI * x.fract()).sin();
                    let swell = (0.45 + 0.55 * x / c.pulses).min(1.0);
                    c.phase = (c.phase + c.hz / RATE).fract();
                    let y = (TAU * c.phase).sin() * e * e * swell * c.loud * 0.11;
                    p[0] += y * c.sides[0];
                    p[1] += y * c.sides[1];
                }
                c.t += 1.0 / RATE;
                if c.t >= c.every {
                    c.t -= c.every;
                }
            }
            if d.chance(TICK * 0.05) {
                c.rest = d.between(1.0, 5.0);
            }
        }
        self.t = (self.t + TICK * 21.0).fract();
        let beat = 0.6 + 0.4 * (TAU * self.t).sin();
        let hum = 0.6 + 0.6 * self.hum.step(d, (3.0, 8.0));
        let t = [Tune::new(4350.0, 9.0), Tune::new(4620.0, 9.0)];
        for p in out.iter_mut() {
            for c in 0..2 {
                p[c] += self.field[c].band(d.hiss(), &t[c]) * beat * hum * (0.05 + 0.28 * tone);
            }
        }
    }
}
