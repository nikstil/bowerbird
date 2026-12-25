//! The small parts that every sound of a soundscape is made of: chance, hiss, filters, ringing tones, bursts and a room.
//!
//! Everything works on short blocks of [`N`] samples. What changes slowly (a gust, a swell) is worked out once per block.
use crate::base::Within;
use std::f32::consts::TAU;

pub const RATE: f32 = 48_000.0;
/// Samples in a block, and how long one lasts.
pub const N: usize = 64;
pub const TICK: f32 = N as f32 / RATE;
pub type Block = [[f32; 2]; N];

/// Chance. The same seed always gives the same weather, which makes it possible to test.
pub struct Dice(u32);
impl Dice {
    pub fn new(seed: u32) -> Dice {
        Dice(seed.wrapping_mul(0x9E37_79B9) ^ 0x5bd1_e995 | 1)
    }
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// White noise, from -1 to 1.
    pub fn hiss(&mut self) -> f32 {
        self.next() as i32 as f32 * (1.0 / 2_147_483_648.0)
    }
    /// From 0 to 1.
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 * (1.0 / 16_777_216.0)
    }
    pub fn between(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
    /// Evenly for the ear: as often between 200 and 400 Hz as between 2000 and 4000.
    pub fn pitch(&mut self, a: f32, b: f32) -> f32 {
        a * (b / a).powf(self.unit())
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }
    /// How long it takes until something that happens so many times a second happens again.
    pub fn wait(&mut self, a_second: f32) -> f32 {
        -(1.0 - self.unit()).max(1e-6).ln() / a_second.max(1e-3)
    }
    pub fn of<'a, T>(&mut self, l: &'a [T]) -> &'a T {
        &l[(self.unit() * l.len() as f32) as usize % l.len()]
    }
}

/// How strongly a [`Pole`] follows, for a corner at this pitch.
pub fn pole(hz: f32) -> f32 {
    1.0 - (-TAU * hz / RATE).exp()
}
/// The simplest filter: follows what comes in, slower or faster.
#[derive(Clone, Copy, Default)]
pub struct Pole(f32);
impl Pole {
    #[inline]
    pub fn low(&mut self, x: f32, k: f32) -> f32 {
        self.0 += (x - self.0) * k;
        self.0
    }
    #[inline]
    pub fn high(&mut self, x: f32, k: f32) -> f32 {
        x - self.low(x, k)
    }
}

/// Where a [`Band`] listens, and how narrowly.
#[derive(Clone, Copy)]
pub struct Tune {
    a: [f32; 3],
    k: f32,
}
impl Tune {
    pub fn new(hz: f32, narrow: f32) -> Tune {
        let g = (std::f32::consts::PI * hz.within(10.0, RATE * 0.45) / RATE).tan();
        let k = 1.0 / narrow.max(0.3);
        let a = 1.0 / (1.0 + g * (g + k));
        Tune { a: [a, g * a, g * g * a], k }
    }
}
/// A filter that gives the low part, the part around its pitch and the high part, and stays stable when its pitch moves.
#[derive(Clone, Copy, Default)]
pub struct Band {
    a: f32,
    b: f32,
}
impl Band {
    #[inline]
    pub fn pass(&mut self, x: f32, t: &Tune) -> [f32; 3] {
        let v3 = x - self.b;
        let v1 = t.a[0] * self.a + t.a[1] * v3;
        let v2 = self.b + t.a[1] * self.a + t.a[2] * v3;
        self.a = 2.0 * v1 - self.a;
        self.b = 2.0 * v2 - self.b;
        [v2, v1 * t.k, x - t.k * v1 - v2]
    }
    #[inline]
    pub fn low(&mut self, x: f32, t: &Tune) -> f32 {
        self.pass(x, t)[0]
    }
    #[inline]
    pub fn band(&mut self, x: f32, t: &Tune) -> f32 {
        self.pass(x, t)[1]
    }
}

/// Hiss with less and less towards the high end, like most things in nature.
#[derive(Clone, Copy, Default)]
pub struct Pink([f32; 3]);
impl Pink {
    #[inline]
    pub fn next(&mut self, w: f32) -> f32 {
        let p = &mut self.0;
        p[0] = 0.99765 * p[0] + w * 0.099046;
        p[1] = 0.963 * p[1] + w * 0.2965164;
        p[2] = 0.57 * p[2] + w * 1.0526913;
        (p[0] + p[1] + p[2] + w * 0.1848) * 0.25
    }
}
/// Deeper still: a rumble. What's too deep to hear is left out, it would only make the speakers struggle.
#[derive(Clone, Copy, Default)]
pub struct Brown(f32, Pole);
impl Brown {
    #[inline]
    pub fn next(&mut self, w: f32) -> f32 {
        self.0 = self.0 * 0.9965 + w * 0.058;
        self.1.high(self.0, 0.0072)
    }
}

/// Wanders between 0 and 1, never the same way twice: a gust, a swell, a mood.
#[derive(Clone, Copy, Default)]
pub struct Slow {
    from: f32,
    to: f32,
    at: f32,
    step: f32,
}
impl Slow {
    /// Goes on by one block. every: how many seconds one way takes, at least and at most.
    pub fn step(&mut self, d: &mut Dice, every: (f32, f32)) -> f32 {
        if self.step == 0.0 {
            self.to = d.unit();
        }
        self.at += self.step;
        if self.at >= 1.0 || self.step == 0.0 {
            self.from = self.to;
            self.to = d.unit();
            self.at = 0.0;
            self.step = TICK / d.between(every.0, every.1).max(0.01);
        }
        let k = self.at * self.at * (3.0 - 2.0 * self.at);
        self.from + (self.to - self.from) * k
    }
}

/// How loud something is left and right. side: from -1 to 1.
pub fn sides(side: f32) -> [f32; 2] {
    let a = (side.within(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    [a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2]
}

/// A tone that rings and dies away, such as a drop, a cup or a bell. It can slide up or down.
#[derive(Clone, Copy)]
struct Ping {
    wait: usize,
    re: f32,
    im: f32,
    turn: [f32; 2],
    hz: f32,
    slide: f32,
    fall: f32,
    sides: [f32; 2],
    left: i32,
}
/// What a ringing tone is like.
#[derive(Clone, Copy)]
pub struct Tone {
    pub hz: f32,
    /// After how many seconds it can't be heard any more.
    pub secs: f32,
    pub loud: f32,
    pub side: f32,
    /// How much higher it is at its end: 1 stays.
    pub slide: f32,
}
#[derive(Default)]
pub struct Pings(Vec<Ping>);
impl Pings {
    pub fn add(&mut self, t: Tone, d: &mut Dice) {
        if self.0.len() >= 260 || t.hz > RATE * 0.45 || t.loud <= 0.0 {
            return;
        }
        let fall = 10f32.powf(-3.0 / (t.secs * RATE).max(1.0));
        let blocks = (t.secs / TICK).max(1.0);
        let slide = t.slide.max(0.1).powf(1.0 / blocks);
        self.0.push(Ping {
            wait: (d.unit() * N as f32) as usize,
            re: t.loud,
            im: 0.0,
            turn: Self::turn(t.hz, fall),
            hz: t.hz,
            slide,
            fall,
            sides: sides(t.side),
            left: (t.secs * RATE) as i32,
        });
    }
    fn turn(hz: f32, fall: f32) -> [f32; 2] {
        let (s, c) = (TAU * hz / RATE).sin_cos();
        [c * fall, s * fall]
    }
    pub fn run(&mut self, out: &mut Block) {
        for p in &mut self.0 {
            let from = std::mem::take(&mut p.wait);
            for o in &mut out[from..] {
                (p.re, p.im) = (p.re * p.turn[0] - p.im * p.turn[1], p.re * p.turn[1] + p.im * p.turn[0]);
                o[0] += p.im * p.sides[0];
                o[1] += p.im * p.sides[1];
            }
            p.left -= (N - from) as i32;
            if p.slide != 1.0 {
                p.hz = (p.hz * p.slide).min(RATE * 0.45);
                p.turn = Self::turn(p.hz, p.fall);
            }
        }
        self.0.retain(|p| p.left > 0);
    }
}

/// A short burst of hiss, such as a crackle, a splash or a page that's turned.
#[derive(Clone, Copy)]
pub struct Puff {
    pub hz: f32,
    pub narrow: f32,
    pub rise: f32,
    pub secs: f32,
    pub loud: f32,
    pub side: f32,
    /// How much higher it is at its end.
    pub slide: f32,
}
struct Burst {
    wait: usize,
    p: Puff,
    band: Band,
    tune: Tune,
    level: f32,
    up: f32,
    fall: f32,
    sides: [f32; 2],
    left: i32,
    rising: bool,
    slide: f32,
}
#[derive(Default)]
pub struct Bursts(Vec<Burst>);
impl Bursts {
    pub fn add(&mut self, p: Puff, d: &mut Dice) {
        if self.0.len() >= 90 || p.loud <= 0.0 {
            return;
        }
        let all = p.rise + p.secs;
        self.0.push(Burst {
            wait: (d.unit() * N as f32) as usize,
            band: Band::default(),
            tune: Tune::new(p.hz, p.narrow),
            level: 0.0,
            up: p.loud / (p.rise * RATE).max(1.0),
            fall: 10f32.powf(-2.6 / (p.secs * RATE).max(1.0)),
            sides: sides(p.side),
            left: (all * RATE) as i32,
            rising: true,
            slide: p.slide.max(0.05).powf(TICK / all.max(TICK)),
            p,
        });
    }
    pub fn run(&mut self, out: &mut Block, d: &mut Dice) {
        for b in &mut self.0 {
            let from = std::mem::take(&mut b.wait);
            for o in &mut out[from..] {
                if b.rising {
                    b.level += b.up;
                    b.rising = b.level < b.p.loud;
                } else {
                    b.level *= b.fall;
                }
                let x = b.band.band(d.hiss(), &b.tune) * b.level;
                o[0] += x * b.sides[0];
                o[1] += x * b.sides[1];
            }
            b.left -= (N - from) as i32;
            if b.slide != 1.0 {
                b.p.hz = (b.p.hz * b.slide).within(40.0, 18_000.0);
                b.tune = Tune::new(b.p.hz, b.p.narrow);
            }
        }
        self.0.retain(|b| b.left > 0);
    }
}

/// Something that happens again and again, at random.
#[derive(Default)]
pub struct Now(f32);
impl Now {
    /// How often it happens in this block, when it happens so many times a second.
    pub fn times(&mut self, a_second: f32, d: &mut Dice) -> usize {
        self.0 -= TICK;
        let mut n = 0;
        while self.0 <= 0.0 && n < 24 {
            self.0 += d.wait(a_second);
            n += 1;
        }
        self.0 = self.0.max(0.0);
        n
    }
    pub fn soon(secs: f32) -> Now {
        Now(secs)
    }
}

/// A room: eight echoes that keep feeding each other until they blur into one long, soft tail.
pub struct Room {
    lines: Vec<Vec<f32>>,
    at: [usize; 8],
    damp: [Pole; 8],
    back: [f32; 8],
    soften: [(Vec<f32>, usize); 4],
    cut: Pole,
}
impl Room {
    pub fn new(secs: f32) -> Room {
        const LONG: [usize; 8] = [1433, 1601, 1867, 2053, 2251, 2399, 2617, 2797];
        const SOFT: [usize; 4] = [142, 107, 379, 277];
        Room {
            lines: LONG.iter().map(|n| vec![0.0; *n]).collect(),
            at: [0; 8],
            damp: [Pole::default(); 8],
            back: LONG.map(|n| 10f32.powf(-3.0 * n as f32 / (secs * RATE))),
            soften: SOFT.map(|n| (vec![0.0; n], 0)),
            cut: Pole::default(),
        }
    }
    /// Adds the room to `out`. What goes in comes from `send`.
    pub fn run(&mut self, send: &Block, out: &mut Block, loud: f32) {
        let (damp, cut) = (pole(5200.0), pole(140.0));
        for (s, o) in send.iter().zip(out) {
            let mut x = self.cut.high((s[0] + s[1]) * 0.5, cut);
            for (line, at) in &mut self.soften {
                let old = line[*at];
                let new = x + old * 0.62;
                line[*at] = new;
                x = old - new * 0.62;
                *at = (*at + 1) % line.len();
            }
            let mut v = [0.0f32; 8];
            for i in 0..8 {
                v[i] = self.damp[i].low(self.lines[i][self.at[i]], damp);
            }
            o[0] += (v[0] - v[2] + v[4] - v[6]) * loud;
            o[1] += (v[1] - v[3] + v[5] - v[7]) * loud;
            // Every echo feeds all the others, without anything getting louder.
            for half in [1, 2, 4] {
                for i in 0..8 {
                    if i & half == 0 {
                        (v[i], v[i | half]) = (v[i] + v[i | half], v[i] - v[i | half]);
                    }
                }
            }
            for i in 0..8 {
                let side = if i % 2 == 0 { s[0] } else { s[1] };
                self.lines[i][self.at[i]] = v[i] * 0.353_553_4 * self.back[i] + x * 0.7 + side * 0.3;
                self.at[i] = (self.at[i] + 1) % self.lines[i].len();
            }
        }
    }
}
