//! Quiet music that never repeats: chords that melt into each other, and now and then a few notes above them.
use super::{dsp::*, nature::Source};
use crate::base::Within;

/// A key with its chords, in half tones above the lowest note.
pub struct Mood {
    pub name: &'static str,
    low: f32,
    chords: &'static [[i32; 5]],
    scale: &'static [i32],
    /// How bright the chords are, and how many seconds one lasts.
    bright: f32,
    secs: (f32, f32),
}
pub const MOODS: [Mood; 5] = [
    Mood {
        name: "Calm",
        low: 138.59,
        chords: &[[0, 7, 12, 14, 16], [-3, 4, 7, 12, 14], [-7, 5, 9, 12, 16], [-5, 2, 7, 12, 14], [-3, 4, 9, 12, 19], [-7, 5, 12, 16, 19]],
        scale: &[0, 2, 4, 7, 9],
        bright: 0.45,
        secs: (11.0, 17.0),
    },
    Mood {
        name: "Night",
        low: 110.0,
        chords: &[[0, 7, 12, 15, 22], [-4, 3, 8, 12, 15], [-7, 5, 8, 12, 15], [-2, 5, 10, 14, 17], [-4, 3, 12, 15, 19], [0, 7, 10, 15, 19]],
        scale: &[0, 3, 5, 7, 10],
        bright: 0.3,
        secs: (13.0, 20.0),
    },
    Mood {
        name: "Bright",
        low: 155.56,
        chords: &[[0, 7, 11, 14, 18], [2, 9, 14, 18, 21], [-3, 4, 9, 14, 16], [-5, 2, 7, 11, 18], [0, 7, 14, 16, 23], [-1, 6, 11, 14, 18]],
        scale: &[0, 2, 4, 6, 7, 9, 11],
        bright: 0.72,
        secs: (9.0, 14.0),
    },
    Mood {
        name: "Deep",
        low: 98.0,
        chords: &[[0, 7, 12, 14, 19], [-2, 5, 10, 12, 17], [-5, 2, 7, 12, 15], [-4, 3, 8, 14, 15], [0, 3, 7, 14, 22]],
        scale: &[0, 2, 3, 7, 10],
        bright: 0.2,
        secs: (15.0, 24.0),
    },
    Mood {
        name: "Dream",
        low: 123.47,
        chords: &[[0, 7, 11, 16, 18], [-3, 4, 11, 12, 16], [-7, 5, 11, 12, 16], [2, 9, 12, 16, 18], [-5, 7, 11, 14, 16]],
        scale: &[0, 2, 4, 7, 11],
        bright: 0.55,
        secs: (12.0, 18.0),
    },
];

const PARTS: usize = 6;
/// One note of a chord: soft partials on both sides, a hair apart, so it shimmers.
struct Voice {
    osc: [[[f32; 4]; 2]; PARTS],
    hz: f32,
    t: f32,
    rise: f32,
    stay: f32,
    fall: f32,
    loud: f32,
    bright: f32,
    sides: [f32; 2],
    was: [f32; PARTS],
    shimmer: Slow,
}
impl Voice {
    fn new(hz: f32, loud: f32, bright: f32, stay: f32, side: f32, d: &mut Dice) -> Voice {
        let apart = d.between(2.0, 4.5);
        let osc = std::array::from_fn(|n| {
            std::array::from_fn(|c| {
                let f = hz * (n + 1) as f32 * 2f32.powf(if c == 0 { apart } else { -apart } / 1200.0);
                let (s, co) = (std::f32::consts::TAU * f / RATE).sin_cos();
                let (re, im) = (std::f32::consts::TAU * d.unit()).sin_cos();
                [re, im, co, s]
            })
        });
        Voice {
            osc,
            hz,
            t: 0.0,
            rise: d.between(3.2, 5.0),
            stay,
            fall: d.between(5.0, 7.5),
            loud,
            bright,
            sides: sides(side),
            was: [0.0; PARTS],
            shimmer: Slow::default(),
        }
    }
    fn level(&self) -> f32 {
        let up = (self.t / self.rise).min(1.0);
        let down = ((self.t - self.stay) / self.fall).within(0.0, 1.0);
        let k = up * up * (3.0 - 2.0 * up) * (1.0 - down) * (1.0 - down);
        k.max(0.0)
    }
    fn run(&mut self, out: &mut Block, d: &mut Dice) {
        self.t += TICK;
        let (level, shimmer) = (self.level(), self.shimmer.step(d, (1.5, 5.0)));
        for n in 0..PARTS {
            let f = (n + 1) as f32;
            // Higher partials come later and are softer. High notes have fewer of them.
            let part = f.powf(-(2.6 - 1.25 * self.bright))
                * level.powf(1.0 + 0.45 * n as f32)
                * (1.0 - 0.35 * shimmer * (n % 2) as f32)
                * (1.0 / (1.0 + (self.hz * f / 2400.0).powi(2)));
            let now = part * self.loud * level.max(0.001);
            let step = (now - self.was[n]) / N as f32;
            let [l, r] = &mut self.osc[n];
            let mut k = self.was[n];
            for o in out.iter_mut() {
                k += step;
                (l[0], l[1]) = (l[0] * l[2] - l[1] * l[3], l[0] * l[3] + l[1] * l[2]);
                (r[0], r[1]) = (r[0] * r[2] - r[1] * r[3], r[0] * r[3] + r[1] * r[2]);
                o[0] += (l[1] * 0.8 + r[1] * 0.2) * k * self.sides[0];
                o[1] += (r[1] * 0.8 + l[1] * 0.2) * k * self.sides[1];
            }
            self.was[n] = now;
            // The turning numbers would slowly grow or shrink.
            for o in [l, r] {
                let m = 1.5 - 0.5 * (o[0] * o[0] + o[1] * o[1]);
                o[0] *= m;
                o[1] *= m;
            }
        }
    }
}

pub struct Music {
    pub mood: usize,
    voices: Vec<Voice>,
    chord: usize,
    left: f32,
    notes: Pings,
    felt: Bursts,
    phrase: (usize, f32),
    at: i32,
    air: [Pink; 2],
    band: [Band; 2],
    breath: Slow,
}
impl Default for Music {
    fn default() -> Self {
        Music {
            mood: 0,
            voices: vec![],
            chord: 0,
            left: 0.0,
            notes: Pings::default(),
            felt: Bursts::default(),
            phrase: (0, 5.0),
            at: 5,
            air: Default::default(),
            band: Default::default(),
            breath: Slow::default(),
        }
    }
}
impl Music {
    /// Another mood: what sounds now fades, and the new one begins.
    pub fn turn(&mut self, mood: usize) {
        if mood != self.mood && mood < MOODS.len() {
            self.mood = mood;
            self.left = 0.3;
            self.chord = 0;
            for v in &mut self.voices {
                v.stay = v.stay.min(v.t);
                v.fall = v.fall.min(3.0);
            }
        }
    }
    fn play(&mut self, m: &Mood, degree: i32, loud: f32, d: &mut Dice) {
        let n = m.scale.len() as i32;
        let half = m.scale[degree.rem_euclid(n) as usize] + 12 * degree.div_euclid(n);
        let hz = m.low * 2.0 * 2f32.powf(half as f32 / 12.0);
        let side = d.between(-0.5, 0.5);
        // A felt-covered hammer on a string: soft, round, and the high part is gone first.
        for (part, l, secs) in [(1.0, 0.15, 3.6), (2.001, 0.045, 1.9), (3.004, 0.016, 1.0), (4.01, 0.006, 0.55)] {
            self.notes.add(Tone { hz: hz * part, secs: secs * (320.0 / hz).powf(0.35), loud: l * loud, side, slide: 1.0 }, d);
        }
        self.felt.add(Puff { hz: 520.0, narrow: 0.7, rise: 0.004, secs: 0.03, loud: 0.05 * loud, side, slide: 0.6 }, d);
    }
}
impl Source for Music {
    fn run(&mut self, out: &mut Block, tone: f32, d: &mut Dice) {
        let m = &MOODS[self.mood];
        self.left -= TICK;
        if self.left <= 0.0 {
            self.left = d.between(m.secs.0, m.secs.1);
            // To a chord nearby, seldom far away.
            let n = m.chords.len();
            self.chord = (self.chord + *d.of(&[1usize, 1, 2, 2, 3, n - 1])) % n;
            let bright = (m.bright + (tone - 0.5) * 0.7).within(0.02, 1.0);
            for (i, half) in m.chords[self.chord].into_iter().enumerate() {
                let hz = m.low * 2f32.powf(half as f32 / 12.0);
                let loud = [0.115, 0.085, 0.075, 0.062, 0.05][i];
                let v = Voice::new(hz, loud, bright, self.left * d.between(0.75, 0.95), [0.0, -0.45, 0.45, -0.75, 0.75][i], d);
                self.voices.push(v);
            }
        }
        for v in &mut self.voices {
            v.run(out, d);
        }
        self.voices.retain(|v| v.t < v.stay + v.fall);
        // A few notes, then silence again.
        self.phrase.1 -= TICK;
        if self.phrase.1 <= 0.0 {
            if self.phrase.0 == 0 {
                self.phrase.0 = 2 + (d.unit() * 4.0) as usize;
            }
            let step = *d.of(&[-2, -1, -1, 1, 1, 2, 3, -3]);
            self.at = (self.at + step).within(m.scale.len() as i32 / 2, m.scale.len() as i32 * 5 / 2);
            let loud = d.between(0.35, 1.0) * (0.55 + 0.6 * tone);
            self.play(m, self.at, loud, d);
            if d.chance(0.16) {
                self.play(m, self.at + 2, loud * 0.55, d);
            }
            self.phrase.0 -= 1;
            self.phrase.1 = if self.phrase.0 == 0 {
                d.between(4.5, 13.0) * (1.4 - 0.7 * tone)
            } else {
                *d.of(&[0.42, 0.63, 0.63, 0.84, 1.26]) * d.between(0.96, 1.05)
            };
        }
        self.notes.run(out);
        self.felt.run(out, d);
        let breath = self.breath.step(d, (4.0, 11.0));
        let t = Tune::new(1500.0 + 2200.0 * breath, 1.1);
        for p in out.iter_mut() {
            for c in 0..2 {
                p[c] += self.band[c].band(self.air[c].next(d.hiss()), &t) * 0.016 * (0.3 + breath) * (0.5 + tone);
            }
        }
    }
}
