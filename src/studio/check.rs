//! The sound check: finds what's wrong with the sounds, says it in plain words, and repairs it.

use super::knobs::{M, Recipe};
use super::listen::{Heard, alike};
use crate::base::Within;
use crate::sounds::{SOUNDS, Sound};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Trouble {
    Late,
    Loud,
    Soft,
    Sharp,
    Long,
    Silent,
    Alike(usize),
}
#[derive(Clone, PartialEq, Debug)]
pub struct Found {
    pub sound: usize,
    pub what: Trouble,
    pub say: String,
}

/// Two sounds that are more alike than this are easily taken for each other.
pub const TOO_ALIKE: f32 = 0.42;

/// These come by themselves, so they may take their time.
fn comes_alone(i: usize) -> bool {
    matches!(SOUNDS[i].0, Sound::Home | Sound::Start | Sound::Trophy | Sound::Open)
}
/// How long a sound may be in milliseconds before it gets in the way of the next one.
fn longest(i: usize) -> f32 {
    match SOUNDS[i].0 {
        Sound::Move | Sound::End => 420.0,
        Sound::Start | Sound::Home | Sound::Trophy | Sound::Open => 9000.0,
        _ => 1900.0,
    }
}
fn name(i: usize) -> String {
    let n = SOUNDS[i].1.name;
    format!("{}{}", n[..1].to_uppercase(), &n[1..])
}
/// The loudness most of them have. Each one is compared with it.
fn usual(all: &[Heard]) -> f32 {
    let mut l: Vec<f32> = all.iter().filter(|h| h.peak > 0.001).map(|h| h.loud).collect();
    l.sort_by(f32::total_cmp);
    l.get(l.len() / 2).copied().unwrap_or(-18.0)
}

/// What's wrong with one sound, the others don't matter here except for how loud they are.
pub fn alone(i: usize, h: &Heard, usual: f32) -> Vec<Found> {
    let mut l = vec![];
    let mut add = |what, say: String| l.push(Found { sound: i, what, say });
    if h.peak < 0.001 {
        add(Trouble::Silent, format!("{} can't be heard at all.", name(i)));
        return l;
    }
    if h.wait > 9.0 && !comes_alone(i) {
        add(Trouble::Late, format!("{} begins {:.0} milliseconds late, so the app feels slower than it is.", name(i), h.wait));
    }
    let off = h.loud - usual;
    if off > 8.0 {
        add(Trouble::Loud, format!("{} is much louder than the others.", name(i)));
    } else if off < -11.0 {
        add(Trouble::Soft, format!("{} is so soft that you'll miss it.", name(i)));
    }
    if h.sharp > 0.55 && h.bright > 2000.0 && h.loud > usual - 8.0 {
        add(Trouble::Sharp, format!("{} is sharp. You'd get tired of it.", name(i)));
    }
    if h.ms > longest(i) {
        add(Trouble::Long, format!("{} lasts {:.1} seconds. That's long for something you hear so often.", name(i), h.ms / 1000.0));
    }
    l
}
/// Everything that's wrong, the worst first.
pub fn check(all: &[Heard]) -> Vec<Found> {
    let usual = usual(all);
    let mut l: Vec<Found> = all.iter().enumerate().flat_map(|(i, h)| alone(i, h, usual)).collect();
    let mut pairs: Vec<(f32, usize, usize)> = (0..all.len())
        .flat_map(|b| (0..b).map(move |a| (a, b)))
        .filter(|(a, b)| all[*a].peak > 0.001 && all[*b].peak > 0.001)
        .map(|(a, b)| (alike(&all[a], &all[b]), a, b))
        .filter(|p| p.0 > TOO_ALIKE)
        .collect();
    pairs.sort_by(|a, b| b.0.total_cmp(&a.0));
    // The less important one of the two is the one to change.
    l.extend(pairs.into_iter().map(|(_, a, b)| Found {
        sound: a,
        what: Trouble::Alike(b),
        say: format!("{} and {} are hard to tell apart.", name(a), name(b)),
    }));
    l
}

/// Changes a recipe until the trouble is gone and says what it did. `hear` makes a recipe and measures it.
pub fn repair(r: &Recipe, f: &Found, all: &[Heard], hear: &dyn Fn(&Recipe) -> Heard) -> (Recipe, String) {
    let i = f.sound;
    let mut r = r.clone();
    let now = &all[i];
    match f.what {
        Trouble::Silent => {
            for l in &mut r.layers {
                l.on = true;
                l[super::knobs::L::Level] = l[super::knobs::L::Level].max(-6.0);
            }
            r[M::Gain] = r[M::Gain].max(0.0);
            r[M::Cut] = r[M::Cut].max(400.0);
            (r, format!("Switched the layers of {} back on.", name(i)))
        }
        Trouble::Late => {
            r[M::Skip] = M::Skip.knob().tidy(r[M::Skip] + now.wait - 1.0);
            r[M::FadeIn] = r[M::FadeIn].min(4.0);
            (r, format!("{} now starts {:.0} milliseconds sooner.", name(i), now.wait - 1.0))
        }
        Trouble::Loud | Trouble::Soft => {
            let by = usual(all) + if f.what == Trouble::Loud { 3.0 } else { -4.0 } - now.loud;
            r[M::Match] = 0.0;
            r[M::Gain] = M::Gain.knob().tidy(r[M::Gain] + by);
            (r, format!("{} is {:.0} decibels {}.", name(i), by.abs(), if by < 0.0 { "softer" } else { "louder" }))
        }
        Trouble::Sharp => {
            for _ in 0..5 {
                r[M::TopGain] = (r[M::TopGain] - 3.0).max(-18.0);
                r[M::HighGain] = (r[M::HighGain] - 1.0).max(-18.0);
                if hear(&r).sharp < 0.42 {
                    break;
                }
            }
            (r, format!("Took the edge off {}.", name(i)))
        }
        Trouble::Long => {
            let most = longest(i) * 0.7;
            r[M::Cut] = M::Cut.knob().tidy(r[M::Skip] + most);
            r[M::FadeOut] = M::FadeOut.knob().tidy(most * 0.6);
            (r, format!("{} now ends after {:.1} seconds.", name(i), most / 1000.0))
        }
        Trouble::Alike(other) => {
            // Tries what a musician would try, and keeps what helps most with the smallest change.
            type Try = (&'static str, f32, &'static [(M, f32)]);
            const TRIES: &[Try] = &[
                ("higher", 0.03, &[(M::Pitch, 3.0)]),
                ("lower", 0.03, &[(M::Pitch, -3.0)]),
                ("a little higher", 0.05, &[(M::Pitch, 5.0)]),
                ("a little lower", 0.05, &[(M::Pitch, -5.0)]),
                ("quite a bit higher", 0.09, &[(M::Pitch, 8.0)]),
                ("quite a bit lower", 0.09, &[(M::Pitch, -8.0)]),
                ("shorter and higher", 0.07, &[(M::Speed, 0.65), (M::Pitch, 4.0)]),
                ("longer and lower", 0.07, &[(M::Speed, 1.5), (M::Pitch, -4.0)]),
                ("brighter and higher", 0.08, &[(M::HighGain, 6.0), (M::TopGain, 3.0), (M::Pitch, 5.0)]),
                ("darker and lower", 0.08, &[(M::HighGain, -8.0), (M::LowGain, 5.0), (M::Pitch, -5.0)]),
            ];
            let most = |h: &Heard| all.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, o)| alike(h, o)).fold(0.0, f32::max);
            let mut best = (f32::MAX, r.clone(), "");
            for (say, cost, l) in TRIES {
                let mut t = r.clone();
                t[M::Match] = 1.0;
                for (k, by) in *l {
                    t[*k] = if *k == M::Speed { t[*k] * by } else { t[*k] + by }.within(k.knob().min, k.knob().max);
                }
                let score = most(&hear(&t)) + cost;
                if score < best.0 {
                    best = (score, t, say);
                }
            }
            (
                best.1,
                format!(
                    "{} is {} now, so you can tell it from {}.",
                    name(i),
                    best.2.trim_start_matches("quite a bit ").trim_start_matches("a little "),
                    name(other)
                ),
            )
        }
    }
}
