//! "Softer, a bit longer, and more like glass": changes a sound the way you'd say it to somebody.

use super::knobs::{L, Layer, M, Recipe, Unit};
use super::listen;
use super::synth::Point;

/// One thing a word does. Knobs move by a part of their whole way, so "more" feels the same everywhere.
enum Do {
    Turn(M, f32),
    /// The same for the layers, where they have it.
    Each(L, f32),
    /// A layer more: what it's made of, how high next to the sound itself, how loud, how long, and its character.
    Add(usize, f32, f32, f32, f32),
}
use Do::*;

/// The words, the first one is the one to show, and what they do.
const WORDS: &[(&[&str], &[Do])] = &[
    (&["warm"], &[Turn(M::LowGain, 0.1), Turn(M::HighGain, -0.12), Turn(M::Drive, 0.12)]),
    (&["bright", "clear", "open"], &[Turn(M::TopGain, 0.12), Turn(M::HighGain, 0.14), Turn(M::LowGain, -0.08), Turn(M::Drive, 0.14)]),
    (&["dark", "dull"], &[Turn(M::HighGain, -0.2), Turn(M::TopGain, -0.1)]),
    (
        &["soft", "gentle", "mellow", "calm", "relaxing", "quieter attack"],
        &[Turn(M::Punch, -0.18), Turn(M::TopGain, -0.12), Turn(M::HighGain, -0.08), Turn(M::FadeIn, 0.14)],
    ),
    (
        &["hard", "aggressive", "angry", "intense", "strong"],
        &[Turn(M::Punch, 0.2), Turn(M::TopGain, 0.08), Turn(M::Squeeze, 0.25), Turn(M::Drive, 0.15)],
    ),
    (&["sharp", "crisp", "precise"], &[Turn(M::Punch, 0.16), Turn(M::TopGain, 0.12), Turn(M::Tail, -0.1)]),
    (
        &["round", "smooth", "silky", "creamy"],
        &[Turn(M::TopGain, -0.14), Turn(M::LowGain, 0.06), Turn(M::Punch, -0.08), Each(L::Shape, -0.15)],
    ),
    (&["short", "quick", "fast", "snappy", "tight"], &[Turn(M::Speed, -0.14), Turn(M::Tail, -0.12), Turn(M::RoomTime, -0.12)]),
    (&["long", "slow", "lasting"], &[Turn(M::Speed, 0.15), Turn(M::Tail, 0.12)]),
    (&["high", "tiny", "small"], &[Turn(M::Pitch, 0.085)]),
    (&["low", "deep", "big", "huge"], &[Turn(M::Pitch, -0.105), Turn(M::LowGain, 0.1)]),
    (
        &["full", "fat", "thick", "rich", "heavy", "weighty"],
        &[Turn(M::LowGain, 0.14), Turn(M::MidGain, 0.05), Turn(M::Drive, 0.14), Each(L::Sub, 0.25)],
    ),
    (&["thin", "light", "delicate"], &[Turn(M::LowGain, -0.18), Turn(M::MidGain, -0.05)]),
    (&["airy", "breathy", "air", "breath"], &[Turn(M::HighGain, 0.14), Each(L::Breath, 0.25), Add(9, 24.0, -20.0, 160.0, 25.0)]),
    (&["clean", "pure"], &[Turn(M::Drive, -1.0), Turn(M::Bits, 1.0), Turn(M::Grain, 1.0), Turn(M::Ring, -1.0), Turn(M::LowCut, 0.25)]),
    (&["rough", "dirty", "gritty", "distorted", "fuzzy", "drive"], &[Turn(M::Drive, 0.35)]),
    (&["retro", "8-bit", "8bit", "pixel", "old game", "arcade", "crunchy"], &[Turn(M::Bits, -0.7), Turn(M::Grain, -0.4)]),
    (&["wide", "stereo", "surrounding"], &[Turn(M::Width, 0.22), Turn(M::Chorus, 0.2)]),
    (&["narrow", "mono", "centred"], &[Turn(M::Width, -0.4)]),
    (&["echo", "echoes", "delay"], &[Turn(M::Echo, 0.35), Turn(M::Bounce, 1.0)]),
    (&["spacious", "room", "reverb", "space", "wet", "far", "distant"], &[Turn(M::Room, 0.3), Turn(M::RoomSize, 0.1)]),
    (&["hall", "cathedral", "church", "cave", "epic"], &[Turn(M::Room, 0.42), Turn(M::RoomSize, 0.4), Turn(M::RoomTime, 0.18)]),
    (&["dry", "close", "near", "dead"], &[Turn(M::Room, -1.0), Turn(M::Echo, -1.0), Turn(M::Tail, -0.15)]),
    (
        &["dreamy", "magical", "magic", "shimmer", "shimmering", "heavenly", "ethereal"],
        &[Turn(M::Room, 0.35), Turn(M::Shimmer, 0.45), Turn(M::Chorus, 0.3), Turn(M::RoomTime, 0.14)],
    ),
    (&["muffled", "underwater", "behind a door", "blanket"], &[Turn(M::HighCut, -0.52)]),
    (&["telephone", "radio", "tinny", "small speaker"], &[Turn(M::LowCut, 0.7), Turn(M::HighCut, -0.4), Turn(M::MidGain, 0.2)]),
    (&["hollow", "empty"], &[Turn(M::MidGain, -0.2)]),
    (&["punchy", "punch", "click", "clicky", "tap", "tactile"], &[Turn(M::Punch, 0.22), Add(10, 12.0, -9.0, 20.0, 40.0)]),
    (&["wooden", "wood", "marimba", "knock"], &[Add(6, 0.0, -3.0, 160.0, 35.0)]),
    (&["glass", "glassy", "crystal", "icy", "ice", "cold"], &[Add(7, 12.0, -7.0, 420.0, 30.0), Turn(M::HighGain, 0.06)]),
    (&["metallic", "metal", "steel", "robotic metal"], &[Add(8, 0.0, -9.0, 380.0, 40.0)]),
    (&["bell", "chime", "bells", "music box", "toy"], &[Add(4, 12.0, -6.0, 520.0, 22.0)]),
    (&["plucked", "pluck", "string", "harp", "guitar", "kalimba"], &[Add(5, 0.0, -3.0, 420.0, 45.0)]),
    (&["whoosh", "wind", "sweep", "swoosh", "noise"], &[Add(9, 0.0, -13.0, 260.0, 45.0)]),
    (&["happy", "cheerful", "friendly", "cute", "playful"], &[Add(0, 16.0, -8.0, 220.0, 20.0), Turn(M::Pitch, 0.045)]),
    (&["sad", "serious", "melancholic"], &[Add(0, 15.0, -9.0, 320.0, 15.0), Turn(M::Pitch, -0.045), Turn(M::HighGain, -0.08)]),
    (
        &["scary", "creepy", "eerie", "dangerous", "evil"],
        &[Add(0, 6.0, -8.0, 500.0, 30.0), Turn(M::Pitch, -0.15), Turn(M::Room, 0.4), Turn(M::Phaser, 0.35)],
    ),
    (
        &["expensive", "luxurious", "premium", "elegant", "polished"],
        &[
            Turn(M::LowGain, 0.07),
            Turn(M::TopGain, -0.05),
            Turn(M::HighGain, 0.07),
            Turn(M::Room, 0.14),
            Turn(M::Width, 0.08),
            Turn(M::Punch, 0.05),
        ],
    ),
    (&["futuristic", "sci-fi", "scifi", "laser", "zap", "spaceship"], &[Each(L::Glide, 0.16), Turn(M::Phaser, 0.35), Turn(M::Echo, 0.15)]),
    (&["bubbly", "bubble", "water", "drop", "droplet", "liquid"], &[Add(0, 7.0, -4.0, 90.0, 5.0), Each(L::Glide, -0.1)]),
    (&["robot", "robotic", "alien"], &[Turn(M::Ring, 0.45)]),
    (&["wobbly", "wobble", "vibrato", "drunk"], &[Each(L::Vibrato, 0.25), Turn(M::Tremolo, 0.2)]),
    (&["choir", "chorus", "many", "lush"], &[Turn(M::Chorus, 0.45), Each(L::Voices, 0.34)]),
    (&["swirling", "swirl", "phaser", "psychedelic"], &[Turn(M::Phaser, 0.5)]),
    (&["fluttering", "flutter", "tremolo", "nervous"], &[Turn(M::Tremolo, 0.5)]),
    (
        &["vintage", "old", "tape", "worn", "nostalgic"],
        &[Turn(M::Drive, 0.25), Turn(M::HighCut, -0.2), Turn(M::LowCut, 0.25), Turn(M::Chorus, 0.15)],
    ),
    (&["sparkling", "sparkle", "sparkly", "glittering"], &[Turn(M::HighGain, 0.2), Add(7, 24.0, -14.0, 260.0, 45.0)]),
    (&["boomy", "bass", "bassy", "powerful"], &[Turn(M::LowGain, 0.25), Each(L::Sub, 0.35)]),
    (&["backwards", "reversed", "reverse"], &[Turn(M::Backwards, 1.0)]),
    (&["louder", "loud"], &[Turn(M::Gain, 0.09)]),
    (&["quiet", "quieter", "subtle", "softly"], &[Turn(M::Gain, -0.09)]),
    (
        &["different every time", "varied", "variation", "random", "alive", "natural", "organic"],
        &[Turn(M::VaryPitch, 0.09), Turn(M::VaryLoud, 0.12), Turn(M::VarySide, 0.12)],
    ),
    (
        &["mechanical", "lock", "clockwork", "switch"],
        &[Add(10, 7.0, -4.0, 20.0, 60.0), Add(8, 19.0, -16.0, 90.0, 60.0), Turn(M::Tail, -0.15)],
    ),
    (&["swelling", "swell", "rising"], &[Turn(M::FadeIn, 0.5), Turn(M::Speed, 0.12)]),
];
/// Words to try, for when somebody doesn't know where to begin.
pub const TRY: &[&str] = &[
    "warmer",
    "softer",
    "shorter",
    "brighter",
    "deeper",
    "wooden",
    "glassy",
    "more punchy",
    "dreamy",
    "wider",
    "a bit of echo",
    "more expensive",
    "less sharp",
    "retro",
    "thinner",
    "airy",
    "bubbly",
    "clean",
];

fn stem(w: &str) -> Vec<String> {
    let mut l = vec![w.to_string()];
    for end in ["er", "r", "y", "ish", "est"] {
        if let Some(s) = w.strip_suffix(end).filter(|s| s.len() > 2) {
            l.push(s.to_string());
            // bigger, thinner
            let b = s.as_bytes();
            if b.len() > 2 && b[b.len() - 1] == b[b.len() - 2] {
                l.push(s[..s.len() - 1].to_string());
            }
            // airier, crunchier
            if let Some(i) = s.strip_suffix('i') {
                l.push(format!("{i}y"));
            }
        }
    }
    l
}
/// Finds the word that starts here. Returns which one and how many words it took.
fn find(l: &[&str]) -> Option<(usize, usize)> {
    for n in (1..=l.len().min(3)).rev() {
        let said = l[..n].join(" ");
        let forms = if n == 1 { stem(&said) } else { vec![said] };
        if let Some(i) = forms.iter().find_map(|f| WORDS.iter().position(|w| w.0.contains(&f.as_str()))) {
            return Some((i, n));
        }
    }
    None
}

/// What came of a sentence.
pub struct Told {
    pub recipe: Recipe,
    /// What was understood, to say back.
    pub done: Vec<String>,
    pub unknown: Vec<String>,
}
fn turn(r: &mut Recipe, k: M, by: f32) {
    let knob = k.knob();
    r[k] = match knob.unit {
        Unit::Switch => (by > 0.0) as u32 as f32,
        _ if by <= -1.0 => knob.min.max(if knob.min < 0.0 { 0.0 } else { knob.min }),
        _ => knob.value(knob.place(r[k]) + by),
    };
}
/// Does what somebody says. `sound` is how it is now, to know how high an added layer has to be.
pub fn tell(r: &Recipe, text: &str, sound: &[Point]) -> Told {
    let low = text.to_lowercase().replace(['’', '\''], "");
    let clean: String = low.chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { ' ' }).collect();
    let l: Vec<&str> = clean.split_whitespace().collect();
    let mut t = Told { recipe: r.clone(), done: vec![], unknown: vec![] };
    let note = listen::note(sound).map(|hz| 69.0 + 12.0 * (hz / 440.0).log2());
    let (mut i, mut much, mut way) = (0, 1.0f32, 1.0f32);
    while i < l.len() {
        let two = l.get(i + 1).map_or(String::new(), |b| format!("{} {b}", l[i]));
        let (eat, m, w) = match (l[i], two.as_str()) {
            (_, "a bit" | "a little" | "a tad" | "a touch" | "a hint") => (2, 0.5, way),
            (_, "a lot" | "way more" | "much more") => (2, 1.8, way),
            (_, "not so" | "not as" | "not too" | "much less") => (2, much, -1.0),
            ("slightly" | "somewhat" | "bit" | "little", _) => (1, 0.5, way),
            ("very" | "much" | "really" | "extremely" | "super" | "way", _) => (1, 1.8, way),
            ("less" | "fewer" | "not", _) => (1, much, -1.0),
            ("no" | "without" | "remove", _) => (1, 8.0, -1.0),
            ("more" | "add" | "with", _) => (1, much, 1.0),
            _ => (0, much, way),
        };
        if eat > 0 {
            (much, way) = (m, w);
            i += eat;
            continue;
        }
        if let Some((k, n)) = find(&l[i..]) {
            let by = much * way;
            for d in WORDS[k].1 {
                match d {
                    Turn(m, v) => turn(&mut t.recipe, *m, v * by),
                    Each(p, v) => {
                        for l in t.recipe.layers.iter_mut().filter(|l| l.on && (l.is_wave() || matches!(p, L::Glide | L::Vibrato))) {
                            let knob = p.knob();
                            l[*p] = knob.value(knob.place(l[*p]) + v * by);
                        }
                    }
                    Add(wave, up, level, ms, shape) if by > 0.0 => {
                        let base = note.unwrap_or(76.0);
                        // Not too low and not too high for what it's made of.
                        let mut n = base + up;
                        while n < 48.0 {
                            n += 12.0
                        }
                        while n > 108.0 {
                            n -= 12.0
                        }
                        if t.recipe.layers.len() < super::knobs::LAYERS {
                            let mut one = Layer::wave(*wave, n.round())
                                .with(L::Fine, ((n - n.round()) * 100.0).round())
                                .with(L::Decay, *ms)
                                .with(L::Shape, *shape)
                                .with(L::Level, level - 14.0 + 20.0 * by.min(2.0).log10());
                            if WORDS[k].0[0] == "bubbly" {
                                one = one.with(L::Glide, -14.0).with(L::GlideTime, 60.0);
                            } else if WORDS[k].0[0] == "whoosh" {
                                one = one.with(L::Attack, 60.0).with(L::Glide, -20.0).with(L::GlideTime, 260.0);
                            }
                            t.recipe.layers.push(one);
                        }
                    }
                    Add(wave, ..) => t.recipe.layers.retain(|l| !(l.is_wave() && l[L::Wave] as usize == *wave)),
                }
            }
            let word = l[i..i + n].join(" ");
            t.done.push(match (way < 0.0, much) {
                (true, m) if m > 2.0 => format!("no {word}"),
                (true, _) => format!("less {word}"),
                (_, m) if m < 1.0 => format!("a little {word}"),
                (_, m) if m > 1.0 => format!("very {word}"),
                _ => word,
            });
            t.recipe[M::Match] = if matches!(WORDS[k].0[0], "louder" | "quiet") { 0.0 } else { 1.0 };
            i += n;
            (much, way) = (1.0, 1.0);
            continue;
        }
        if !matches!(
            l[i],
            "and"
                | "but"
                | "make"
                | "it"
                | "its"
                | "the"
                | "a"
                | "an"
                | "of"
                | "like"
                | "sound"
                | "sounds"
                | "sounding"
                | "to"
                | "be"
                | "please"
                | "in"
                | "then"
                | "also"
                | "as"
                | "is"
                | "too"
                | "should"
                | "have"
                | "some"
                | "from"
                | "so"
                | "just"
                | "i"
                | "want"
                | "feel"
                | "feels"
                | "kind"
                | "sort"
                | "made"
                | "on"
                | "at"
                | "this"
                | "that"
                | "for"
                | "or"
                | "me"
                | "give"
        ) && l[i].len() > 1
        {
            t.unknown.push(l[i].to_string());
        }
        i += 1;
    }
    t
}

#[cfg(test)]
mod tests {
    use super::super::effects::{points, render};
    use super::super::listen::hear;
    use super::*;
    use crate::sounds::SOUNDS;
    use std::sync::Arc;
    fn shelf(n: &str) -> Option<Arc<Vec<Point>>> {
        let n = n.strip_prefix("made:")?;
        SOUNDS.iter().find(|s| s.1.name == n).map(|s| Arc::new(points(s.1.pcm, s.1.gain)))
    }
    #[test]
    fn it_does_what_you_say() {
        let r = Recipe::made("choose");
        let x = render(&r, &shelf, None, None);
        let was = hear(&x);
        let say = |t: &str| {
            let told = tell(&r, t, &x);
            assert!(told.unknown.is_empty(), "{t}: {:?}", told.unknown);
            assert!(!told.done.is_empty(), "{t}");
            hear(&render(&told.recipe, &shelf, Some(was.loud), None))
        };
        let b =
            [say("make it much brighter").bright, say("darker").bright, say("higher").bright, say("deeper").bright].map(|b| b / was.bright);
        assert!(b[0] > 1.1 && b[1] < 0.999 && b[2] > 1.1 && b[3] < 0.92, "{b:?}");
        let m = [say("very short").ms, say("a bit longer, please").ms, say("a lot of reverb, like a cathedral").ms].map(|m| m / was.ms);
        assert!(m[0] < 0.8 && m[1] > 1.05 && m[2] > 2.0, "{m:?}");
        assert!(say("wider").wide > was.wide + 0.02);
        for w in ["wooden", "glassy", "like a bell", "more expensive", "less sharp", "dreamy", "not so dull", "with a bit of echo"] {
            assert!((say(w).loud - was.loud).abs() < 1.0, "{w} stays as loud");
        }
        let odd = tell(&r, "more flurbish", &x);
        assert_eq!((odd.recipe == r, odd.unknown), (true, vec!["flurbish".to_string()]));
    }
    #[test]
    fn every_word_to_try_is_known() {
        for t in TRY {
            let told = tell(&Recipe::made("move"), t, &[]);
            assert!(told.unknown.is_empty() && told.done.len() == 1, "{t}: {:?} {:?}", told.done, told.unknown);
        }
        let mut seen = std::collections::HashSet::new();
        for w in WORDS.iter().flat_map(|w| w.0) {
            assert!(seen.insert(*w), "{w} is there twice");
        }
    }
}
