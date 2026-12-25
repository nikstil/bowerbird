//! Indoors, and places that don't exist: a window in the rain, a café, a night train, a clock, wind chimes, a cat, a library, space, and
//! plain soft hiss.
use super::{dsp::*, nature::Source};
use crate::base::Within;
use std::f32::consts::{PI, TAU};

/// Rain against a window: drops tap on the glass, and now and then one falls from the gutter.
#[derive(Default)]
pub struct Pane {
    taps: Pings,
    thud: Bursts,
    next: Now,
    drip: f32,
    gust: Slow,
    far: [[Pole; 2]; 2],
}
impl Source for Pane {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let gust = self.gust.step(d, (1.2, 4.5));
        for _ in 0..self.next.times((7.0 + 46.0 * tone) * (0.35 + 1.3 * gust), d) {
            let close = d.unit().powi(2);
            let side = d.between(-0.85, 0.85);
            let hz = d.pitch(850.0, 2900.0);
            self.taps.add(Tone { hz, secs: d.between(0.010, 0.026), loud: 0.05 + 0.2 * close, side, slide: 0.9 }, d);
            self.thud.add(
                Puff { hz: d.pitch(1500.0, 5200.0), narrow: 0.8, rise: 0.0002, secs: 0.004, loud: 0.09 + 0.26 * close, side, slide: 0.6 },
                d,
            );
            if close > 0.5 {
                self.taps.add(Tone { hz: d.pitch(190.0, 330.0), secs: 0.045, loud: 0.12 * close, side, slide: 1.0 }, d);
            }
        }
        self.drip -= TICK;
        if self.drip <= 0.0 {
            self.drip = d.between(0.7, 2.1);
            let hz = d.pitch(520.0, 980.0);
            self.taps.add(Tone { hz, secs: 0.085, loud: 0.16, side: 0.45, slide: 1.9 }, d);
            self.thud.add(Puff { hz: 2600.0, narrow: 1.0, rise: 0.0002, secs: 0.006, loud: 0.2, side: 0.45, slide: 0.5 }, d);
        }
        let (bright, thin) = (pole(1500.0), pole(180.0));
        for p in out.iter_mut() {
            for c in 0..2 {
                let w = d.hiss();
                let x = self.far[c][0].low(w * 0.5 + w * w * w, bright);
                p[c] += self.far[c][1].high(x, thin) * (0.05 + 0.22 * tone);
            }
        }
        self.taps.run(out);
        self.thud.run(out, d);
    }
}

struct Talker {
    hz: f32,
    phase: f32,
    sides: [f32; 2],
    far: f32,
    rest: f32,
    left: f32,
    vowel: [f32; 2],
    to: [f32; 2],
    loud: f32,
    to_loud: f32,
    tune: Slow,
    mouth: [Band; 2],
}
/// A café: a dozen people talk, too far away to follow, and cups touch their saucers.
#[derive(Default)]
pub struct Cafe {
    people: Vec<Talker>,
    dull: [[Pole; 2]; 2],
    cups: Pings,
    tray: Bursts,
    next: Now,
    room: [Pink; 2],
    floor: [Pole; 2],
}
impl Source for Cafe {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        const VOWELS: [[f32; 2]; 8] = [
            [710.0, 1150.0],
            [560.0, 1720.0],
            [400.0, 2050.0],
            [300.0, 2250.0],
            [450.0, 860.0],
            [330.0, 760.0],
            [620.0, 1250.0],
            [500.0, 1450.0],
        ];
        while self.people.len() < 13 {
            let i = self.people.len();
            let hz = if i % 2 == 0 { d.pitch(95.0, 145.0) } else { d.pitch(165.0, 235.0) };
            self.people.push(Talker {
                hz,
                phase: d.unit(),
                sides: sides(d.between(-0.95, 0.95)),
                far: d.between(0.35, 1.0),
                rest: d.between(0.0, 3.0),
                left: 0.0,
                vowel: VOWELS[i % 8],
                to: VOWELS[i % 8],
                loud: 0.0,
                to_loud: 0.0,
                tune: Slow::default(),
                mouth: Default::default(),
            });
        }
        let mut talk = [[0.0f32; 2]; N];
        for p in &mut self.people {
            p.left -= TICK;
            if p.left <= 0.0 {
                // The next syllable, or a pause to listen.
                if p.rest <= 0.0 && d.chance(0.055) {
                    p.rest = d.between(0.6, 5.0);
                }
                if p.rest > 0.0 {
                    p.rest -= 0.12;
                    p.left = 0.12;
                    p.to_loud = 0.0;
                } else {
                    p.left = d.between(0.09, 0.24);
                    p.to = *d.of(&VOWELS);
                    p.to_loud = if p.to_loud > 0.3 && d.chance(0.45) { d.between(0.05, 0.3) } else { d.between(0.5, 1.0) };
                }
            }
            p.loud += (p.to_loud - p.loud) * 0.045;
            for (v, to) in p.vowel.iter_mut().zip(p.to) {
                *v += (to - *v) * 0.035;
            }
            if p.loud < 0.01 {
                continue;
            }
            let hz = p.hz * (0.86 + 0.34 * p.tune.step(d, (0.25, 0.9)));
            let (step, t) = (hz / RATE, p.vowel.map(|f| Tune::new(f, 6.0)));
            let loud = p.loud * p.far * 0.62;
            for o in talk.iter_mut() {
                p.phase += step;
                if p.phase >= 1.0 {
                    p.phase -= 1.0;
                }
                let x = p.phase * 1.8;
                let puff = if x < 1.0 { 4.0 * x * (1.0 - x) - 0.37 } else { -0.37 };
                let y = (p.mouth[0].band(puff, &t[0]) + p.mouth[1].band(puff, &t[1]) * 0.55) * loud;
                o[0] += y * p.sides[0];
                o[1] += y * p.sides[1];
            }
        }
        let (k, floor) = (pole(780.0 + 2100.0 * tone * tone), pole(320.0));
        for (o, t) in out.iter_mut().zip(&talk) {
            for c in 0..2 {
                let x = self.dull[c][0].low(t[c], k);
                o[c] += self.dull[c][1].low(x, k) + self.floor[c].low(self.room[c].next(d.hiss()), floor) * 0.16;
            }
        }
        for _ in 0..self.next.times(0.12 + 0.5 * tone, d) {
            let (hz, side, loud) = (d.pitch(2300.0, 4700.0), d.between(-0.9, 0.9), d.between(0.02, 0.09) * (0.5 + tone));
            for (part, l, secs) in [(1.0, 1.0, 0.16), (1.52, 0.7, 0.10), (2.31, 0.4, 0.06)] {
                self.cups.add(Tone { hz: hz * part, secs: secs * d.between(0.7, 1.4), loud: loud * l, side, slide: 1.0 }, d);
            }
            if d.chance(0.3) {
                self.tray.add(Puff { hz: 900.0, narrow: 0.7, rise: 0.002, secs: 0.03, loud: 0.12, side, slide: 0.6 }, d);
            }
        }
        self.cups.run(out);
        self.tray.run(out, d);
    }
}

/// A train at night: the wheels cross the joints of the rails, two and two.
#[derive(Default)]
pub struct Train {
    at: f32,
    brown: [Brown; 2],
    low: [Pole; 2],
    pink: [Pink; 2],
    roll: [Band; 2],
    air: [Pole; 2],
    sway: Slow,
    thump: Pings,
    clack: Bursts,
}
impl Source for Train {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let speed = 13.0 + 21.0 * tone;
        let was = self.at;
        self.at += speed * TICK;
        for (i, joint) in [0.0, 2.6, 17.4, 20.0].into_iter().enumerate() {
            if was <= joint && self.at > joint {
                let loud = d.between(0.75, 1.0) * if i % 2 == 0 { 1.0 } else { 0.78 };
                let side = if i < 2 { -0.25 } else { 0.25 };
                self.thump.add(Tone { hz: d.between(78.0, 88.0), secs: 0.13, loud: 0.62 * loud, side, slide: 0.72 }, d);
                self.thump.add(Tone { hz: d.between(196.0, 214.0), secs: 0.06, loud: 0.2 * loud, side, slide: 0.85 }, d);
                self.thump.add(Tone { hz: 1130.0, secs: 0.045, loud: 0.022 * loud, side, slide: 1.0 }, d);
                self.clack.add(Puff { hz: 620.0, narrow: 0.7, rise: 0.0012, secs: 0.05, loud: 0.62 * loud, side, slide: 0.45 }, d);
            }
        }
        if self.at >= 25.0 {
            self.at -= 25.0;
        }
        let sway = 0.8 + 0.4 * self.sway.step(d, (0.8, 2.6));
        let (k, roll) = (pole(120.0 + 70.0 * tone), Tune::new(360.0 + 240.0 * tone, 0.6));
        for p in out.iter_mut() {
            for c in 0..2 {
                let w = d.hiss();
                p[c] += (self.low[c].low(self.brown[c].next(w), k) * (0.62 + 0.4 * tone)
                    + self.roll[c].band(self.pink[c].next(w), &roll) * (0.12 + 0.26 * tone)
                    + self.air[c].high(w, 0.3) * 0.006 * (1.0 + 2.0 * tone))
                    * sway;
            }
        }
        self.thump.run(out);
        self.clack.run(out, d);
    }
}

/// A clock: from a wristwatch on the desk to a tall one in the hall.
#[derive(Default)]
pub struct Clock {
    left: f32,
    tock: bool,
    ring: Pings,
    tap: Bursts,
}
impl Source for Clock {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        self.left -= TICK;
        if self.left <= 0.0 {
            self.left += if tone < 0.28 {
                0.2
            } else if tone < 0.7 {
                0.5
            } else {
                1.0
            };
            self.left = self.left.max(0.0);
            self.tock = !self.tock;
            let low = if self.tock { 0.84 } else { 1.0 };
            let hz = 3900.0 * (0.36f32).powf(tone) * low;
            let loud = 0.3 + 0.2 * tone;
            self.ring.add(Tone { hz, secs: 0.012 + 0.03 * tone, loud: 0.5 * loud, side: 0.15, slide: 1.0 }, d);
            self.ring.add(Tone { hz: hz * 1.73, secs: 0.009, loud: 0.3 * loud, side: 0.1, slide: 1.0 }, d);
            self.ring.add(
                Tone {
                    hz: 760.0 * (0.27f32).powf(tone) * low,
                    secs: 0.03 + 0.12 * tone,
                    loud: (0.12 + 0.55 * tone) * loud,
                    side: 0.15,
                    slide: 0.97,
                },
                d,
            );
            self.tap.add(
                Puff { hz: 5200.0 * (0.5f32).powf(tone), narrow: 0.8, rise: 0.0002, secs: 0.004, loud: 0.9 * loud, side: 0.15, slide: 0.7 },
                d,
            );
        }
        self.ring.run(out);
        self.tap.run(out, d);
    }
}

/// Wind chimes, from bamboo to metal. They only sound when the wind comes by.
#[derive(Default)]
pub struct Chimes {
    gust: Slow,
    bar: usize,
    next: Now,
    ring: Pings,
    knock: Bursts,
}
impl Source for Chimes {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        const BARS: [f32; 7] = [1.0, 1.125, 1.25, 1.5, 1.6875, 2.0, 2.25];
        let gust = self.gust.step(d, (1.6, 6.0));
        for _ in 0..self.next.times(0.05 + 4.2 * gust * gust * gust, d) {
            // The clapper swings to a bar nearby.
            let step = [1usize, 1, 2, 5, 6][(d.unit() * 5.0) as usize % 5];
            self.bar = (self.bar + step) % 7;
            let hz = (310.0 + 280.0 * tone) * BARS[self.bar];
            let (side, loud) = (self.bar as f32 / 3.0 - 1.0, d.between(0.25, 1.0) * (0.4 + 0.6 * gust));
            if tone < 0.45 {
                let secs = 0.10 + 0.35 * tone;
                self.ring.add(Tone { hz, secs, loud: 0.34 * loud, side: side * 0.7, slide: 0.995 }, d);
                self.ring.add(Tone { hz: hz * 2.7, secs: secs * 0.4, loud: 0.14 * loud, side: side * 0.7, slide: 1.0 }, d);
                self.knock
                    .add(Puff { hz: 1500.0, narrow: 0.9, rise: 0.0004, secs: 0.012, loud: 0.45 * loud, side: side * 0.7, slide: 0.6 }, d);
            } else {
                for (part, l, secs) in [(1.0, 0.13, 5.5), (2.756, 0.075, 3.0), (5.404, 0.032, 1.4), (8.93, 0.012, 0.6)] {
                    self.ring.add(
                        Tone {
                            hz: hz * part * d.between(0.9995, 1.0005),
                            secs: secs * (0.5 + 0.7 * tone),
                            loud: l * loud,
                            side: side * 0.7,
                            slide: 1.0,
                        },
                        d,
                    );
                }
                self.knock
                    .add(Puff { hz: 4200.0, narrow: 0.8, rise: 0.0002, secs: 0.004, loud: 0.1 * loud, side: side * 0.7, slide: 0.7 }, d);
            }
        }
        self.ring.run(out);
        self.knock.run(out, d);
    }
}

/// A cat on your lap: about 25 small beats a second, breathing in and out.
#[derive(Default)]
pub struct Cat {
    breath: f32,
    beat: f32,
    long: f32,
    chest: Pings,
    throat: Bursts,
    air: [Band; 2],
}
impl Source for Cat {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        if self.long == 0.0 {
            self.long = 2.5;
        }
        self.breath += TICK / self.long;
        if self.breath >= 1.0 {
            self.breath -= 1.0;
            self.long = d.between(2.1, 2.9) * (1.15 - 0.3 * tone);
        }
        let (inward, x) = if self.breath < 0.46 { (true, self.breath / 0.46) } else { (false, (self.breath - 0.46) / 0.54) };
        let env = (PI * x).sin().max(0.0).powf(0.45) * if inward { 0.86 } else { 1.0 };
        self.beat += TICK * if inward { 27.5 } else { 24.0 };
        if self.beat >= 1.0 {
            self.beat -= 1.0;
            let loud = env * d.between(0.82, 1.0) * (0.55 + 0.45 * tone);
            if loud > 0.03 {
                let side = d.between(-0.12, 0.12);
                self.chest.add(
                    Tone { hz: if inward { 118.0 } else { 92.0 } * d.between(0.97, 1.03), secs: 0.05, loud: 0.55 * loud, side, slide: 0.8 },
                    d,
                );
                self.throat.add(
                    Puff {
                        hz: if inward { 430.0 } else { 300.0 },
                        narrow: 0.9,
                        rise: 0.003,
                        secs: 0.026,
                        loud: 0.62 * loud,
                        side,
                        slide: 0.7,
                    },
                    d,
                );
                self.throat.add(
                    Puff {
                        hz: if inward { 1500.0 } else { 1150.0 },
                        narrow: 0.8,
                        rise: 0.002,
                        secs: 0.012,
                        loud: 0.09 * loud * (0.4 + tone),
                        side,
                        slide: 0.8,
                    },
                    d,
                );
            }
        }
        let t = Tune::new(if inward { 1250.0 } else { 820.0 }, 0.9);
        for p in out.iter_mut() {
            for c in 0..2 {
                p[c] += self.air[c].band(d.hiss(), &t) * env * 0.012;
            }
        }
        self.chest.run(out);
        self.throat.run(out, d);
    }
}

/// A library: pages, a pencil, and now and then somebody walks by.
#[derive(Default)]
pub struct Library {
    pages: Now,
    pencil: Now,
    walk: Now,
    strokes: (usize, f32, f32),
    steps: (usize, f32, f32),
    paper: Bursts,
    floor: Pings,
    room: [Pink; 2],
    air: [Pole; 2],
    begun: bool,
}
impl Source for Library {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        if !self.begun {
            self.begun = true;
            (self.pages, self.pencil, self.walk) = (Now::soon(1.5), Now::soon(0.4), Now::soon(7.0));
        }
        for _ in 0..self.pages.times(0.07 + 0.2 * tone, d) {
            let (side, loud) = (d.between(-0.9, 0.9), d.between(0.12, 0.34));
            self.paper.add(
                Puff {
                    hz: d.pitch(1500.0, 2600.0),
                    narrow: 0.55,
                    rise: d.between(0.06, 0.14),
                    secs: d.between(0.14, 0.26),
                    loud,
                    side,
                    slide: d.between(1.3, 2.2),
                },
                d,
            );
            self.paper.add(Puff { hz: 700.0, narrow: 0.8, rise: 0.16, secs: 0.05, loud: loud * 0.8, side, slide: 0.6 }, d);
        }
        if self.strokes.0 == 0 {
            if self.pencil.times(0.10 + 0.22 * tone, d) > 0 {
                self.strokes = (6 + (d.unit() * 24.0) as usize, 0.0, d.between(-0.8, 0.8));
            }
        } else {
            self.strokes.1 -= TICK;
            if self.strokes.1 <= 0.0 {
                let long = d.between(0.05, 0.15);
                self.paper.add(
                    Puff {
                        hz: d.pitch(2400.0, 4300.0),
                        narrow: 0.9,
                        rise: long * 0.4,
                        secs: long * 0.7,
                        loud: d.between(0.03, 0.085),
                        side: self.strokes.2,
                        slide: d.between(0.8, 1.3),
                    },
                    d,
                );
                self.strokes.0 -= 1;
                self.strokes.1 = long + d.between(0.02, 0.10) + if d.chance(0.12) { 0.3 } else { 0.0 };
            }
        }
        if self.steps.0 == 0 {
            if self.walk.times(0.03 + 0.05 * tone, d) > 0 {
                self.steps = (6 + (d.unit() * 8.0) as usize, 0.0, if d.chance(0.5) { -1.0 } else { 1.0 });
            }
        } else {
            self.steps.1 -= TICK;
            if self.steps.1 <= 0.0 {
                self.steps.0 -= 1;
                self.steps.1 = d.between(0.5, 0.58);
                let side = self.steps.2 * (self.steps.0 as f32 / 7.0 - 1.0).within(-0.9, 0.9);
                let loud = d.between(0.7, 1.0) * (1.0 - (self.steps.0 as f32 / 7.0 - 1.0).abs() * 0.6).max(0.2);
                self.floor.add(Tone { hz: d.between(88.0, 104.0), secs: 0.085, loud: 0.2 * loud, side, slide: 0.75 }, d);
                self.paper.add(Puff { hz: 520.0, narrow: 0.8, rise: 0.002, secs: 0.03, loud: 0.16 * loud, side, slide: 0.6 }, d);
            }
        }
        let k = pole(300.0);
        for p in out.iter_mut() {
            for c in 0..2 {
                p[c] += self.air[c].low(self.room[c].next(d.hiss()), k) * 0.11;
            }
        }
        self.paper.run(out, d);
        self.floor.run(out);
    }
}

/// Deep space: a hum that moves without going anywhere.
pub struct Space {
    hums: [(f32, f32, Slow, [f32; 2]); 8],
    wind: [Pink; 2],
    band: [Band; 2],
    sweep: Slow,
    stars: Pings,
    next: Now,
}
impl Default for Space {
    fn default() -> Self {
        let h = |hz: f32, side: f32| (hz, 0.0, Slow::default(), sides(side));
        Space {
            hums: [
                h(55.0, 0.0),
                h(55.11, 0.3),
                h(82.41, -0.5),
                h(82.58, 0.5),
                h(110.1, -0.3),
                h(164.9, 0.6),
                h(165.2, -0.6),
                h(220.2, 0.2),
            ],
            wind: Default::default(),
            band: Default::default(),
            sweep: Slow::default(),
            stars: Pings::default(),
            next: Now::default(),
        }
    }
}
impl Source for Space {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        for (i, (hz, phase, slow, s)) in self.hums.iter_mut().enumerate() {
            let k = slow.step(d, (5.0, 16.0));
            let loud = k * k * [0.34, 0.3, 0.24, 0.22, 0.17, 0.10, 0.09, 0.06][i] * if i > 3 { 0.35 + 1.1 * tone } else { 1.0 };
            for p in out.iter_mut() {
                *phase = (*phase + *hz / RATE).fract();
                let x = (TAU * *phase).sin();
                let y = (x + 0.22 * x * x * x) * loud;
                p[0] += y * s[0];
                p[1] += y * s[1];
            }
        }
        let sweep = self.sweep.step(d, (9.0, 26.0));
        let t =
            [Tune::new(150.0 + (260.0 + 900.0 * tone) * sweep, 2.6), Tune::new(170.0 + (260.0 + 900.0 * tone) * (1.0 - sweep * 0.7), 2.6)];
        for p in out.iter_mut() {
            for c in 0..2 {
                p[c] += self.band[c].band(self.wind[c].next(d.hiss()), &t[c]) * (0.12 + 0.12 * tone);
            }
        }
        for _ in 0..self.next.times(0.08 + 0.3 * tone, d) {
            let hz = 880.0 * *d.of(&[1.0, 1.5, 1.7818, 2.0, 2.25, 2.6697, 3.0]);
            self.stars.add(Tone { hz, secs: d.between(2.0, 4.5), loud: d.between(0.008, 0.03), side: d.between(-1.0, 1.0), slide: 1.0 }, d);
        }
        self.stars.run(out);
    }
}

/// Plain hiss, from a deep rumble over a soft wash to white noise. For when everything around you is loud.
#[derive(Default)]
pub struct Hush {
    pink: [Pink; 2],
    brown: [Brown; 2],
}
impl Source for Hush {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let (deep, soft, bright) = ((1.0 - tone * 2.0).max(0.0), 1.0 - (tone * 2.0 - 1.0).abs(), (tone * 2.0 - 1.0).max(0.0));
        for p in out.iter_mut() {
            for c in 0..2 {
                let w = d.hiss();
                p[c] += self.brown[c].next(w) * deep * 0.62 + self.pink[c].next(w) * soft * 0.55 + w * bright * 0.17;
            }
        }
    }
}
