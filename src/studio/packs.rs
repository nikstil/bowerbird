//! Ready-made sets: one instrument plays all 19 sounds, always in the same key, so they belong together.

use super::knobs::{L, Layer, M, Recipe};
use crate::sounds::Sound;

/// When a note begins (ms), how far it is above D5 (steps of a piano), how loud (dB) and how long next to the others.
type Note = (f32, f32, f32, f32);

/// How something moves, apart from its notes. This is what makes the sounds easy to tell apart: one instrument, nineteen gestures.
#[derive(Clone, Copy)]
struct Gesture {
    notes: &'static [Note],
    /// Slides into its note from this far away, in this many milliseconds.
    slide: (f32, f32),
    /// Nothing is heard above this, for sounds from far below.
    dark: f32,
    /// A breath of air: how loud, how long, and whether it rises.
    air: Option<(f32, f32, bool)>,
    /// It has to be over after this many milliseconds.
    over: f32,
}
const PLAIN: Gesture = Gesture { notes: &[], slide: (0.0, 1.0), dark: 20000.0, air: None, over: 10000.0 };
/// What each sound plays. Going forward rises, going back falls, and only good news gets a whole chord.
fn gesture(s: Sound) -> Gesture {
    match s {
        // The one you hear most: a short, light touch.
        Sound::Move => Gesture { notes: &[(0.0, 7.0, 0.0, 0.2)], over: 190.0, ..PLAIN },
        // A dull knock against the end.
        Sound::End => Gesture { notes: &[(0.0, -19.0, 0.0, 0.42)], dark: 620.0, over: 240.0, ..PLAIN },
        Sound::Select => Gesture { notes: &[(0.0, -5.0, -3.0, 0.5), (64.0, 2.0, 0.0, 1.5)], ..PLAIN },
        Sound::Back => Gesture { notes: &[(0.0, -12.0, 0.0, 1.0)], slide: (5.0, 90.0), dark: 1300.0, ..PLAIN },
        Sound::Section => Gesture { notes: &[(0.0, 19.0, -14.0, 0.1), (60.0, 14.0, -11.0, 0.8)], air: Some((0.0, 190.0, true)), ..PLAIN },
        // Two small dry taps, the second one lower.
        Sound::Untick => Gesture { notes: &[(0.0, 14.0, -3.0, 0.1), (52.0, 5.0, 0.0, 0.1)], over: 170.0, ..PLAIN },
        Sound::Tick => Gesture { notes: &[(0.0, 12.0, -5.0, 0.25), (84.0, 19.0, 0.0, 1.7)], ..PLAIN },
        // Two notes in one touch.
        Sound::Choose => Gesture { notes: &[(0.0, -3.0, 0.0, 0.9), (0.0, 4.0, -2.0, 0.8), (2.0, 9.0, -6.0, 0.6)], ..PLAIN },
        // Two short steps down, muffled.
        Sound::Cancel => Gesture { notes: &[(0.0, 2.0, -1.0, 0.12), (62.0, -10.0, 0.0, 0.3)], dark: 2600.0, over: 330.0, ..PLAIN },
        // A breath out and a soft landing, like a drawer.
        Sound::Close => {
            Gesture { notes: &[(0.0, 21.0, -15.0, 0.06), (74.0, -17.0, -1.0, 0.3)], air: Some((-3.0, 120.0, false)), over: 380.0, ..PLAIN }
        }
        // Three quick steps up.
        Sound::Options => {
            Gesture { notes: &[(0.0, 9.0, -4.0, 0.08), (36.0, 14.0, -3.0, 0.08), (72.0, 21.0, 0.0, 0.2)], over: 420.0, ..PLAIN }
        }
        Sound::Page => Gesture { notes: &[(0.0, 21.0, -15.0, 0.2), (150.0, 26.0, -19.0, 1.0)], air: Some((0.0, 520.0, true)), ..PLAIN },
        // Knocks twice at the same height.
        Sound::Popup => Gesture { notes: &[(0.0, 5.0, -5.0, 0.14), (78.0, 5.0, 0.0, 0.75)], ..PLAIN },
        // Two steps on the spot, then it rings.
        Sound::Saved => Gesture { notes: &[(0.0, -5.0, -4.0, 0.24), (105.0, -5.0, -3.0, 0.24), (210.0, 7.0, 0.0, 2.6)], ..PLAIN },
        // Two low notes that don't fit together, twice.
        Sound::Problem => Gesture {
            notes: &[(0.0, -5.0, 0.0, 0.3), (0.0, -4.0, -2.0, 0.3), (128.0, -5.0, 0.0, 1.0), (128.0, -4.0, -2.0, 1.0)],
            dark: 2300.0,
            ..PLAIN
        },
        // Comes down and settles.
        Sound::Home => Gesture {
            notes: &[(0.0, 14.0, -7.0, 2.0), (85.0, 7.0, -5.0, 2.2), (180.0, 2.0, -3.0, 2.4), (300.0, -10.0, 0.0, 3.0)],
            air: Some((-16.0, 700.0, false)),
            ..PLAIN
        },
        Sound::Open => Gesture {
            notes: &[(0.0, -12.0, -1.0, 1.2), (70.0, -5.0, -3.0, 1.2), (140.0, 4.0, -3.0, 1.4), (215.0, 11.0, -4.0, 2.4)],
            air: Some((-9.0, 420.0, true)),
            ..PLAIN
        },
        Sound::Trophy => Gesture {
            notes: &[
                (0.0, 5.0, -4.0, 0.5),
                (80.0, 9.0, -3.5, 0.5),
                (160.0, 12.0, -3.0, 0.6),
                (240.0, 16.0, -2.5, 0.8),
                (340.0, 21.0, 0.0, 3.0),
            ],
            ..PLAIN
        },
        Sound::Start => Gesture {
            notes: &[
                (0.0, -24.0, -2.0, 5.5),
                (180.0, -12.0, -3.0, 5.5),
                (400.0, -5.0, -4.0, 5.2),
                (640.0, 2.0, -6.0, 5.0),
                (920.0, 9.0, -8.0, 4.6),
                (1240.0, 16.0, -12.0, 4.4),
            ],
            ..PLAIN
        },
    }
}
/// The sounds that came with the app are louder in places than a set needs. This evens it out.
fn trim(s: Sound) -> f32 {
    match s {
        Sound::Back => -6.0,
        Sound::Problem => -4.0,
        Sound::Select => -2.5,
        Sound::Home | Sound::Open => -1.5,
        Sound::Untick => 2.0,
        Sound::Close => 2.5,
        _ => 0.0,
    }
}

pub struct Pack {
    pub name: &'static str,
    pub about: &'static str,
    /// How one note of it is made: how high, how long, whether it swells instead of being struck.
    voice: fn(note: f32, long: f32, swells: bool) -> Vec<Layer>,
    all: &'static [(M, f32)],
    /// Where one of its sounds needs something else, so it can be told from the others.
    but: &'static [(Sound, M, f32)],
}
fn wave(w: usize, note: f32, ms: f32, shape: f32, level: f32) -> Layer {
    Layer::wave(w, note).with(L::Decay, ms).with(L::Shape, shape).with(L::Level, level)
}
fn soft(l: Layer, swells: bool, ms: f32) -> Layer {
    if swells { l.with(L::Attack, ms).with(L::Bend, -40.0) } else { l }
}

pub const PACKS: [Pack; 10] = [
    Pack {
        name: "Velvet",
        about: "Warm and calm, with a little air. Made to be heard all day.",
        voice: |n, long, s| {
            vec![
                soft(
                    wave(4, n - 12.0, 260.0 * long, 9.0, 0.0)
                        .with(L::Ratio, 3.0)
                        .with(L::Voices, 2.0)
                        .with(L::Detune, 4.0)
                        .with(L::Spread, 45.0)
                        .with(L::Sub, 14.0),
                    s,
                    70.0,
                ),
                soft(wave(4, n, 120.0 * long, 5.0, -13.0).with(L::Ratio, 2.0).with(L::Breath, 7.0), s, 50.0),
            ]
        },
        all: &[
            (M::HighCut, 9500.0),
            (M::LowGain, 1.5),
            (M::Room, 17.0),
            (M::RoomSize, 38.0),
            (M::RoomTime, 850.0),
            (M::RoomDark, 65.0),
            (M::Width, 112.0),
            (M::Drive, 8.0),
            (M::DriveKind, 1.0),
            (M::VaryPitch, 26.0),
        ],
        but: &[(Sound::Cancel, M::Pitch, 5.0), (Sound::Cancel, M::Speed, 1.6)],
    },
    Pack {
        name: "Glass",
        about: "Clear and light, like tapping a wine glass.",
        voice: |n, long, s| {
            vec![soft(wave(7, n, 330.0 * long, 9.0, 0.0), s, 60.0), soft(wave(0, n - 12.0, 150.0 * long, 6.0, -9.0), s, 60.0)]
        },
        all: &[
            (M::Room, 22.0),
            (M::RoomSize, 42.0),
            (M::RoomTime, 1300.0),
            (M::RoomDark, 35.0),
            (M::Width, 125.0),
            (M::Chorus, 12.0),
            (M::TopGain, -3.0),
            (M::VaryPitch, 30.0),
        ],
        but: &[],
    },
    Pack {
        name: "Wood",
        about: "Short, round knocks on real wood, like a marimba.",
        voice: |n, long, s| {
            vec![
                soft(wave(6, n - 17.0, 190.0 * long.powf(0.7), 24.0, 0.0), s, 26.0),
                soft(wave(6, n - 5.0, 55.0 * long.powf(0.6), 45.0, -13.0), s, 20.0),
            ]
        },
        all: &[
            (M::Room, 13.0),
            (M::RoomSize, 24.0),
            (M::RoomTime, 420.0),
            (M::RoomDark, 60.0),
            (M::LowGain, 2.0),
            (M::Punch, 12.0),
            (M::VaryPitch, 45.0),
            (M::VaryLoud, 1.5),
        ],
        but: &[],
    },
    Pack {
        name: "Felt",
        about: "The soft hammers of an old piano, very close.",
        voice: |n, long, s| {
            vec![
                soft(
                    wave(1, n - 12.0, 330.0 * long, 6.0, 0.0)
                        .with(L::Voices, 3.0)
                        .with(L::Detune, 5.0)
                        .with(L::Spread, 35.0)
                        .with(L::Attack, 3.0)
                        .with(L::Filter, 1.0)
                        .with(L::Cutoff, 1500.0)
                        .with(L::Edge, 0.0)
                        .with(L::Sweep, 16.0)
                        .with(L::SweepTime, 60.0),
                    s,
                    90.0,
                ),
                wave(9, 62.0, 16.0, 10.0, -21.0).with(L::Filter, 1.0).with(L::Cutoff, 900.0),
            ]
        },
        all: &[
            (M::Drive, 10.0),
            (M::DriveKind, 1.0),
            (M::LowGain, 2.5),
            (M::Room, 16.0),
            (M::RoomSize, 34.0),
            (M::RoomTime, 900.0),
            (M::RoomDark, 75.0),
            (M::Chorus, 9.0),
            (M::ChorusRate, 0.4),
            (M::VaryPitch, 14.0),
            (M::VaryLoud, 2.0),
        ],
        but: &[],
    },
    Pack {
        name: "Strings",
        about: "Plucked like a small harp, and left to ring.",
        voice: |n, long, s| {
            vec![
                soft(wave(0, n - 5.0, 380.0 * long, 16.0, 0.0), s, 40.0),
                soft(wave(5, n - 5.0, 420.0 * long, 24.0, -8.0).with(L::Fine, 4.0).with(L::Pan, 30.0), s, 60.0),
            ]
        },
        all: &[
            (M::Room, 20.0),
            (M::RoomSize, 46.0),
            (M::RoomTime, 1200.0),
            (M::RoomDark, 45.0),
            (M::LowGain, 1.5),
            (M::VaryPitch, 12.0),
            (M::VaryLoud, 2.0),
        ],
        but: &[],
    },
    Pack {
        name: "Deep space",
        about: "Wide, slow and far away. Every key leaves a trail.",
        voice: |n, long, s| {
            vec![
                soft(
                    wave(4, n - 12.0, 420.0 * long, 16.0, 0.0)
                        .with(L::Ratio, 1.5)
                        .with(L::Voices, 3.0)
                        .with(L::Detune, 9.0)
                        .with(L::Spread, 90.0),
                    s,
                    160.0,
                ),
                soft(wave(0, n, 200.0 * long, 0.0, -12.0), s, 160.0),
            ]
        },
        all: &[
            (M::Room, 38.0),
            (M::RoomSize, 82.0),
            (M::RoomTime, 2300.0),
            (M::RoomDark, 55.0),
            (M::Shimmer, 30.0),
            (M::Chorus, 28.0),
            (M::ChorusRate, 0.3),
            (M::LowCut, 80.0),
            (M::Width, 145.0),
            (M::TopGain, -2.0),
            (M::VaryPitch, 20.0),
        ],
        but: &[],
    },
    Pack {
        name: "Water",
        about: "Drops falling into a quiet pool.",
        voice: |n, long, s| {
            vec![
                soft(wave(0, n - 5.0, 105.0 * long.powf(0.8), 5.0, 0.0).with(L::Glide, -13.0).with(L::GlideTime, 44.0), s, 40.0),
                soft(
                    wave(0, n + 7.0, 40.0 * long.powf(0.8), 0.0, -13.0).with(L::Glide, -9.0).with(L::GlideTime, 30.0).with(L::Start, 14.0),
                    s,
                    30.0,
                ),
            ]
        },
        all: &[
            (M::Echo, 13.0),
            (M::EchoTime, 130.0),
            (M::Repeats, 32.0),
            (M::Bounce, 1.0),
            (M::EchoTone, 2600.0),
            (M::Room, 22.0),
            (M::RoomSize, 52.0),
            (M::RoomTime, 1100.0),
            (M::VaryPitch, 110.0),
            (M::VarySide, 18.0),
        ],
        but: &[(Sound::Choose, M::Speed, 1.7), (Sound::Choose, M::Pitch, -2.0)],
    },
    Pack {
        name: "Clockwork",
        about: "Small gears and good locks. Exact, dry and mechanical.",
        voice: |n, long, s| {
            vec![
                soft(wave(8, n - 7.0, 62.0 * long.powf(0.8), 26.0, -2.0), s, 12.0),
                wave(10, 88.0, 20.0, 55.0, -3.0),
                wave(9, 96.0, 9.0, 35.0, -13.0),
            ]
        },
        all: &[
            (M::Punch, 22.0),
            (M::Drive, 14.0),
            (M::DriveKind, 1.0),
            (M::MidGain, 2.0),
            (M::MidAt, 1100.0),
            (M::TopGain, -4.0),
            (M::Room, 7.0),
            (M::RoomSize, 12.0),
            (M::RoomTime, 260.0),
            (M::VaryPitch, 40.0),
            (M::VaryLoud, 1.5),
        ],
        but: &[
            (Sound::Choose, M::Speed, 1.8),
            (Sound::Choose, M::Pitch, -3.0),
            (Sound::Back, M::Pitch, -3.0),
            (Sound::End, M::Pitch, -5.0),
        ],
    },
    Pack {
        name: "Paper",
        about: "Hardly any notes: strokes, folds and taps, like working at a desk.",
        voice: |n, long, s| {
            vec![
                soft(wave(9, n + 5.0, 62.0 * long.powf(0.8), 60.0, 0.0).with(L::Glide, 9.0).with(L::GlideTime, 26.0), s, 60.0),
                wave(9, n + 17.0, 24.0 * long.powf(0.6), 14.0, -15.0).with(L::Pan, 25.0),
                soft(wave(6, n - 17.0, 74.0 * long.powf(0.6), 14.0, -3.0), s, 20.0),
            ]
        },
        all: &[
            (M::HighCut, 9000.0),
            (M::TopGain, -6.0),
            (M::TopAt, 4200.0),
            (M::Room, 9.0),
            (M::RoomSize, 18.0),
            (M::RoomTime, 300.0),
            (M::RoomDark, 70.0),
            (M::VaryPitch, 90.0),
            (M::VaryLoud, 2.5),
            (M::VarySide, 14.0),
        ],
        but: &[
            (Sound::Options, M::Pitch, -7.0),
            (Sound::Options, M::Speed, 1.25),
            (Sound::Select, M::Pitch, -5.0),
            (Sound::Select, M::Speed, 1.25),
            (Sound::Problem, M::Speed, 1.4),
            (Sound::Trophy, M::Pitch, -5.0),
        ],
    },
    Pack {
        name: "Arcade",
        about: "Straight out of 1986.",
        voice: |n, long, s| {
            vec![
                soft(wave(3, n, 95.0 * long, 0.0, 0.0).with(L::Sustain, 0.0).with(L::Bend, -60.0), s, 30.0),
                soft(wave(3, n + 12.0, 34.0 * long, 60.0, -9.0), s, 30.0),
            ]
        },
        all: &[(M::Bits, 5.0), (M::Grain, 15000.0), (M::HighCut, 7000.0), (M::Width, 60.0), (M::VaryPitch, 0.0)],
        but: &[(Sound::Options, M::Speed, 1.6)],
    },
];

/// One sound of a set.
pub fn sound(p: &Pack, s: Sound) -> Recipe {
    let swells = matches!(s, Sound::Home | Sound::Start);
    let g = gesture(s);
    // Two layers a note only fit when there are few notes.
    let each = match g.notes.len() {
        1 => 3,
        2 | 3 => 2,
        _ => 1,
    };
    let mut l: Vec<Layer> = vec![];
    for (at, up, loud, len) in g.notes {
        for mut v in (p.voice)(74.0 + up, *len, swells).into_iter().take(each) {
            v[L::Start] += at;
            v[L::Level] = (v[L::Level] + loud).max(-40.0);
            // Strikes and clicks stay what they are, only notes slide.
            if g.slide.0 != 0.0 && v[L::Decay] > 25.0 {
                v = v.with(L::Glide, g.slide.0).with(L::GlideTime, g.slide.1);
            }
            l.push(v);
        }
    }
    if let Some((loud, ms, up)) = g.air {
        l.truncate(super::knobs::LAYERS - 1);
        l.push(
            wave(9, if up { 95.0 } else { 71.0 }, ms, 44.0, loud)
                .with(L::Attack, ms * 0.3)
                .with(L::Glide, if up { -22.0 } else { 17.0 })
                .with(L::GlideTime, ms * 1.3)
                .with(L::Voices, 2.0)
                .with(L::Spread, 90.0),
        );
    }
    l.truncate(super::knobs::LAYERS);
    let mut r = Recipe::new(l).with(M::Match, 1.0).with(M::Gain, trim(s));
    for (k, v) in p.all {
        r[*k] = *v;
    }
    r[M::HighCut] = r[M::HighCut].min(g.dark);
    if g.over < 9000.0 {
        // What you hear all the time mustn't run into the next one.
        r = r.with(M::Cut, g.over).with(M::FadeOut, g.over * 0.55);
        r[M::Room] *= 0.6;
        r[M::Shimmer] = 0.0;
    }
    match s {
        Sound::Move => r = r.with(M::LeanSide, 30.0).with(M::LeanPitch, 70.0),
        Sound::Section => r = r.with(M::LeanSide, 45.0).with(M::LeanPitch, 90.0),
        Sound::Home | Sound::Start | Sound::Trophy | Sound::Open => {
            for k in [M::VaryPitch, M::VaryLoud, M::VarySide] {
                r[k] = 0.0;
            }
            r[M::Room] = (r[M::Room] * 1.35).min(60.0);
            r[M::RoomTime] = (r[M::RoomTime] * 1.4).min(4500.0);
        }
        _ => {}
    }
    for (_, k, v) in p.but.iter().filter(|b| b.0 == s) {
        r[*k] = *v;
    }
    r
}

#[cfg(test)]
mod tests {
    use super::super::check::check;
    use super::super::effects::{points, render};
    use super::super::listen::{Heard, hear, loudness};
    use super::*;
    use crate::sounds::SOUNDS;
    fn all(p: &Pack) -> Vec<Heard> {
        SOUNDS.iter().map(|(s, m)| hear(&render(&sound(p, *s), &|_| None, Some(loudness(&points(m.pcm, m.gain))), None))).collect()
    }
    /// Every set has to pass the same check the sounds of its owner go through.
    #[test]
    fn every_set_passes_the_sound_check() {
        let mut bad = vec![];
        for p in &PACKS {
            for f in check(&all(p)) {
                bad.push(format!("{}: {}", p.name, f.say));
            }
        }
        assert!(bad.is_empty(), "{} troubles\n{}", bad.len(), bad.join("\n"));
    }
    /// Says which small change of pitch or length would set a sound apart best, for whoever makes a new set.
    #[test]
    #[ignore]
    fn find_what_sets_them_apart() {
        for p in &PACKS {
            let l = all(p);
            for f in check(&l) {
                let super::super::check::Trouble::Alike(b) = f.what else {
                    println!("{}: {}", p.name, f.say);
                    continue;
                };
                for i in [f.sound, b] {
                    let (s, m) = &SOUNDS[i];
                    let mut tries: Vec<(f32, f32, f32)> = vec![];
                    for up in [-5.0, -4.0, -3.0, -2.0, 0.0, 2.0, 3.0, 4.0, 5.0] {
                        for long in [0.7, 0.85, 1.0, 1.25, 1.6] {
                            let mut r = sound(p, *s);
                            r[M::Pitch] = up;
                            r[M::Speed] = long;
                            let h = hear(&render(&r, &|_| None, Some(loudness(&points(m.pcm, m.gain))), None));
                            let worst = l
                                .iter()
                                .enumerate()
                                .filter(|(j, _)| *j != i)
                                .map(|(_, o)| super::super::listen::alike(&h, o))
                                .fold(0.0, f32::max);
                            tries.push((worst, up, long));
                        }
                    }
                    tries.sort_by(|a, b| a.0.total_cmp(&b.0));
                    println!("{}: {} pitch {} speed {} brings {:.2}", p.name, m.name, tries[0].1, tries[0].2, tries[0].0);
                }
            }
        }
    }
    #[test]
    #[ignore]
    fn list_the_sets() {
        for p in &PACKS {
            println!("== {}", p.name);
            for (s, h) in SOUNDS.iter().zip(all(p)) {
                println!(
                    "  {:8} loud {:6.1} peak {:.2} wait {:4.1} lasts {:6.0} bright {:5.0} sharp {:.2} wide {:.2}",
                    s.1.name, h.loud, h.peak, h.wait, h.ms, h.bright, h.sharp, h.wide
                );
            }
        }
    }
}
