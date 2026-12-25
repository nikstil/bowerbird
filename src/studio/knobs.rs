//! Everything that can be turned in the Sound studio. A sound is a recipe: a few layers and one row of effects.
//! Each of those is only a list of numbers between two limits, so a recipe is easy to undo, mix, vary and save.

use crate::base::Within;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::{Index, IndexMut};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    Db,
    Percent,
    Ms,
    Hz,
    Semitones,
    Cents,
    /// Two is twice as much, a half is half as much.
    Times,
    Count,
    Bits,
    Note,
    Switch,
    Choice(&'static [&'static str]),
}

pub struct Knob {
    /// Its name in a file.
    pub id: &'static str,
    pub name: &'static str,
    pub hint: &'static str,
    pub unit: Unit,
    pub min: f32,
    pub max: f32,
    /// Where it stands when nobody touched it.
    pub start: f32,
}

const NOTES: [&str; 12] = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
pub fn note_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}
pub fn note_name(note: f32) -> String {
    let n = note.round() as i32;
    format!("{}{}", NOTES[n.rem_euclid(12) as usize], n.div_euclid(12) - 1)
}

impl Knob {
    /// Where a value sits on a slider, from 0 to 1. Pitches and times feel even when they double, not when they add up.
    pub fn place(&self, v: f32) -> f32 {
        let v = v.within(self.min, self.max);
        match self.unit {
            Unit::Hz | Unit::Times => (v / self.min).ln() / (self.max / self.min).ln(),
            Unit::Ms => ((v - self.min) / (self.max - self.min)).cbrt(),
            _ => (v - self.min) / (self.max - self.min),
        }
    }
    pub fn value(&self, place: f32) -> f32 {
        let x = place.within(0.0, 1.0);
        let v = match self.unit {
            Unit::Hz | Unit::Times => self.min * (self.max / self.min).powf(x),
            Unit::Ms => self.min + (self.max - self.min) * x * x * x,
            _ => self.min + (self.max - self.min) * x,
        };
        self.tidy(v)
    }
    /// Steps nobody would hear or read are left out.
    pub fn tidy(&self, v: f32) -> f32 {
        let step = match self.unit {
            Unit::Db => 0.1,
            Unit::Ms if v < 10.0 => 0.1,
            Unit::Hz if v < 20.0 => 0.01,
            Unit::Times => 0.01,
            _ => 1.0,
        };
        ((v / step).round() * step).within(self.min, self.max)
    }
    /// One press of an arrow key. `big` goes ten times as far.
    pub fn step(&self, v: f32, up: bool, big: bool) -> f32 {
        let d = if up { 1.0f32 } else { -1.0 } * if big { 5.0 } else { 1.0 };
        match self.unit {
            Unit::Switch => up as u32 as f32,
            Unit::Choice(c) => (v + d.signum()).rem_euclid(c.len() as f32),
            Unit::Note | Unit::Semitones | Unit::Count | Unit::Bits => self.tidy(v + if big { 12.0 * d.signum() } else { d }),
            Unit::Db => self.tidy(v + d * 0.5),
            Unit::Percent | Unit::Cents => self.tidy(((v / 2.0).round() + d) * 2.0),
            _ => {
                let mut x = self.place(v) + d * 0.01;
                let mut n = self.value(x);
                while n == v && (0.0..=1.0).contains(&x) {
                    x += d.signum() * 0.005;
                    n = self.value(x);
                }
                n
            }
        }
    }
    pub fn say(&self, v: f32) -> String {
        let sign = |s: String| if v > 0.0 { format!("+{s}") } else { s.replace('-', "−") };
        match self.unit {
            Unit::Db if v <= self.min && self.min < -40.0 => "Silent".into(),
            Unit::Db => sign(format!("{v:.1} dB")),
            Unit::Percent if self.min < 0.0 => sign(format!("{v:.0}%")),
            Unit::Percent => format!("{v:.0}%"),
            Unit::Ms if v >= self.max && self.start >= self.max => "To the end".into(),
            Unit::Ms if v >= 1000.0 => format!("{:.2} s", v / 1000.0),
            Unit::Ms if v < 10.0 && v.fract() != 0.0 => format!("{v:.1} ms"),
            Unit::Ms => format!("{v:.0} ms"),
            Unit::Hz if v <= self.min && self.start <= self.min || v >= self.max && self.start >= self.max => "Off".into(),
            Unit::Hz if v >= 1000.0 => format!("{:.1} kHz", v / 1000.0),
            Unit::Hz if v < 20.0 => format!("{v:.1} a second"),
            Unit::Hz => format!("{v:.0} Hz"),
            Unit::Semitones => sign(format!("{v:.0}")),
            Unit::Cents if self.min < 0.0 => sign(format!("{v:.0} cents")),
            Unit::Cents => format!("{v:.0} cents"),
            Unit::Times => format!("{v:.2}×"),
            Unit::Count => format!("{v:.0}"),
            Unit::Bits if v >= 16.0 => "Off".into(),
            Unit::Bits => format!("{v:.0} bits"),
            Unit::Note => note_name(v),
            Unit::Switch => if v > 0.5 { "On" } else { "Off" }.into(),
            Unit::Choice(c) => c[(v as usize).min(c.len() - 1)].into(),
        }
    }
    pub fn whole(&self) -> bool {
        matches!(self.unit, Unit::Switch | Unit::Choice(_))
    }
}

macro_rules! knobs {
    ($all:ident $t:ident { $($id:ident $name:literal $unit:expr, $min:literal to $max:literal from $start:literal, $hint:literal;)* }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
        #[repr(usize)]
        pub enum $t { $($id),* }
        impl $t { #[allow(dead_code)] pub const EVERY: &'static [$t] = &[$($t::$id),*]; pub fn knob(self) -> &'static Knob { &$all[self as usize] } }
        pub static $all: &[Knob] = &[$(Knob { id: stringify!($id), name: $name, unit: $unit, min: $min as f32, max: $max as f32, start: $start as f32, hint: $hint }),*];
    };
}

pub const WAVES: &[&str] = &["Sine", "Triangle", "Saw", "Square", "Bell", "Pluck", "Wood", "Glass", "Metal", "Noise", "Click"];
pub const FILTERS: &[&str] = &["Off", "Keep the low", "Keep the high", "Keep the middle", "Cut a gap"];
pub const DRIVES: &[&str] = &["Warm", "Tape", "Fold", "Hard"];

knobs! { LAYER L {
    Level "Loudness" Unit::Db, -48 to 12 from 0, "How loud this layer is.";
    Pan "Side" Unit::Percent, -100 to 100 from 0, "Left or right.";
    Start "Starts after" Unit::Ms, 0 to 3000 from 0, "Wait this long before this layer begins.";
    Wave "Made of" Unit::Choice(WAVES), 0 to 10 from 0, "What it's made of. Bell, wood, glass and metal ring like the real thing.";
    Note "Note" Unit::Note, 24 to 120 from 81, "How high it is.";
    Pitch "Higher or lower" Unit::Semitones, -36 to 36 from 0, "In steps of a piano. Twelve is an octave.";
    Fine "Fine tuning" Unit::Cents, -100 to 100 from 0, "Hundredths of a step.";
    Shape "Character" Unit::Percent, 0 to 100 from 25, "Rounder or sharper. Every material does something else with it.";
    Ratio "Overtones" Unit::Times, 0.25 to 12 from 2, "How far apart the notes inside a bell, glass or metal are.";
    Voices "Voices" Unit::Count, 1 to 7 from 1, "How many of it play at once, like a choir.";
    Detune "Out of tune" Unit::Cents, 0 to 60 from 12, "How far apart those voices are.";
    Spread "Spread" Unit::Percent, 0 to 100 from 50, "How wide those voices stand.";
    Sub "Octave below" Unit::Percent, 0 to 100 from 0, "Adds weight underneath.";
    Breath "Air" Unit::Percent, 0 to 100 from 0, "Adds a breath of noise.";
    Glide "Slides from" Unit::Semitones, -48 to 48 from 0, "Begins this much higher or lower and slides into its note.";
    GlideTime "Slide takes" Unit::Ms, 1 to 2000 from 60, "How long that slide takes.";
    Vibrato "Wobble" Unit::Cents, 0 to 200 from 0, "How far the note wobbles.";
    VibratoRate "Wobble speed" Unit::Hz, 0.1 to 30 from 6, "How often it wobbles.";
    Attack "Fades in" Unit::Ms, 0 to 3000 from 1, "Short is a tap, long is a swell.";
    Hold "Stays" Unit::Ms, 0 to 10000 from 0, "How long it stays at its loudest.";
    Decay "Dies away" Unit::Ms, 2 to 8000 from 180, "How long it takes to fade.";
    Sustain "Rests at" Unit::Percent, 0 to 100 from 0, "How loud it stays while it's held.";
    Length "Held for" Unit::Ms, 0 to 6000 from 0, "How long it's held at that loudness.";
    Release "Lets go" Unit::Ms, 1 to 6000 from 60, "How it ends after being held.";
    Bend "Curve" Unit::Percent, -100 to 100 from 0, "Falls evenly, or quickly at first.";
    From "Cut the start" Unit::Percent, 0 to 100 from 0, "Leaves out the beginning.";
    To "Cut the end" Unit::Percent, 0 to 100 from 100, "Leaves out the end.";
    Stretch "Stretch" Unit::Times, 0.25 to 4 from 1, "Longer or shorter without changing how high it is.";
    Backwards "Backwards" Unit::Switch, 0 to 1 from 0, "Plays it from the end to the start.";
    Filter "Filter" Unit::Choice(FILTERS), 0 to 4 from 0, "Keeps only a part of the sound.";
    Cutoff "Filter at" Unit::Hz, 20 to 20000 from 4000, "Where the filter cuts.";
    Edge "Filter edge" Unit::Percent, 0 to 100 from 10, "A ringing edge at that point.";
    Sweep "Filter sweeps from" Unit::Semitones, -72 to 72 from 0, "The filter begins this much higher or lower.";
    SweepTime "Sweep takes" Unit::Ms, 1 to 3000 from 120, "How long the sweep takes.";
} }

knobs! { MASTER M {
    Gain "Loudness" Unit::Db, -24 to 24 from 0, "Louder or softer than it is.";
    Match "As loud as before" Unit::Switch, 0 to 1 from 0, "Keeps the loudness this sound has in the menu, whatever you change.";
    Pitch "Higher or lower" Unit::Semitones, -24 to 24 from 0, "In steps of a piano. Twelve is an octave.";
    Keep "Keep its length" Unit::Switch, 0 to 1 from 1, "Higher doesn't make it shorter.";
    Speed "Length" Unit::Times, 0.25 to 4 from 1, "Longer or shorter without changing how high it is.";
    Backwards "Backwards" Unit::Switch, 0 to 1 from 0, "Plays it from the end to the start.";
    FadeIn "Fades in" Unit::Ms, 0 to 2000 from 0, "Takes the edge off the start.";
    FadeOut "Fades out" Unit::Ms, 0 to 4000 from 0, "A softer end.";
    Skip "Leaves out the first" Unit::Ms, 0 to 3000 from 0, "Begins later in the sound, so it answers sooner.";
    Cut "Ends after" Unit::Ms, 20 to 10000 from 10000, "Nothing is heard after this.";
    LowCut "Cut below" Unit::Hz, 10 to 2000 from 10, "Takes out rumble.";
    LowGain "Low" Unit::Db, -18 to 18 from 0, "Weight and warmth.";
    LowAt "Low is below" Unit::Hz, 40 to 800 from 160, "Where low begins.";
    MidGain "Middle" Unit::Db, -18 to 18 from 0, "Body. Less of it sounds hollow, more sounds like a telephone.";
    MidAt "Middle is at" Unit::Hz, 150 to 8000 from 900, "Where the middle is.";
    MidWidth "Middle, how narrow" Unit::Times, 0.2 to 8 from 1, "Narrow only touches a few notes.";
    TopGain "Presence" Unit::Db, -18 to 18 from 0, "Clear and close, or soft and far. Too much gets sharp.";
    TopAt "Presence is at" Unit::Hz, 800 to 16000 from 3500, "Where the presence is.";
    TopWidth "Presence, how narrow" Unit::Times, 0.2 to 8 from 1, "Narrow only touches a few notes.";
    HighGain "High" Unit::Db, -18 to 18 from 0, "Air and sparkle.";
    HighAt "High is above" Unit::Hz, 2000 to 18000 from 8000, "Where high begins.";
    HighCut "Cut above" Unit::Hz, 200 to 20000 from 20000, "Muffles it, like behind a door.";
    Punch "Punch" Unit::Percent, -100 to 100 from 0, "A harder or softer first moment.";
    Tail "Tail" Unit::Percent, -100 to 100 from 0, "More or less of what comes after.";
    Drive "Drive" Unit::Percent, 0 to 100 from 0, "Rough and full, like an old amplifier.";
    DriveKind "Kind of drive" Unit::Choice(DRIVES), 0 to 3 from 0, "Warm is soft, hard is hard.";
    Bits "Old computer" Unit::Bits, 2 to 16 from 16, "Fewer bits sound like an old game.";
    Grain "Old game" Unit::Hz, 1000 to 48000 from 48000, "Lower gets coarse and crunchy.";
    Ring "Robot" Unit::Percent, 0 to 100 from 0, "Metallic and strange.";
    RingAt "Robot's note" Unit::Hz, 20 to 8000 from 440, "Which note makes it strange.";
    Chorus "Choir" Unit::Percent, 0 to 100 from 0, "Several of it at once, wide and dreamy.";
    ChorusRate "Choir speed" Unit::Hz, 0.05 to 8 from 0.8, "How quickly they drift.";
    ChorusDepth "Choir depth" Unit::Percent, 0 to 100 from 40, "How far they drift.";
    Phaser "Swirl" Unit::Percent, 0 to 100 from 0, "A slow swirl through the sound.";
    PhaserRate "Swirl speed" Unit::Hz, 0.05 to 8 from 0.5, "How quickly it swirls.";
    Tremolo "Flutter" Unit::Percent, 0 to 100 from 0, "Louder and softer in turns.";
    TremoloRate "Flutter speed" Unit::Hz, 0.5 to 40 from 8, "How quickly it flutters.";
    Echo "Echo" Unit::Percent, 0 to 100 from 0, "How loud the echo is.";
    EchoTime "Echo after" Unit::Ms, 10 to 1200 from 180, "How long until it comes back.";
    Repeats "Echo repeats" Unit::Percent, 0 to 95 from 35, "How often it comes back.";
    EchoTone "Echo tone" Unit::Hz, 300 to 16000 from 5000, "Lower echoes sound further away.";
    Bounce "Left and right" Unit::Switch, 0 to 1 from 0, "The echo goes from one side to the other.";
    Room "Room" Unit::Percent, 0 to 100 from 0, "How much of the room you hear.";
    RoomSize "Room size" Unit::Percent, 0 to 100 from 45, "A box, a room, a hall.";
    RoomTime "Room rings for" Unit::Ms, 100 to 12000 from 900, "How long the room keeps ringing.";
    RoomDark "Soft walls" Unit::Percent, 0 to 100 from 50, "Curtains and carpet, or bare stone.";
    RoomLate "Room comes after" Unit::Ms, 0 to 250 from 8, "Later keeps the sound itself clear.";
    Shimmer "Shimmer" Unit::Percent, 0 to 100 from 0, "The room rings an octave higher.";
    Width "Width" Unit::Percent, 0 to 200 from 100, "From one point to all around you.";
    Pan "Side" Unit::Percent, -100 to 100 from 0, "Left or right.";
    Squeeze "Squeeze" Unit::Percent, 0 to 100 from 0, "Loud parts softer, soft parts louder.";
    Ceiling "Never louder than" Unit::Db, -24 to 0 from -1, "Keeps it from crackling.";
    VaryPitch "Different every time" Unit::Cents, 0 to 600 from 38, "How much higher or lower it may be each time.";
    VaryLoud "Uneven loudness" Unit::Db, 0 to 12 from 0, "How much softer it may be each time.";
    VarySide "Uneven side" Unit::Percent, 0 to 100 from 0, "How far left or right it may be each time.";
    LeanSide "Follows left and right" Unit::Percent, 0 to 100 from 0, "Going right sounds from the right.";
    LeanPitch "Higher going up" Unit::Cents, 0 to 600 from 0, "Going up sounds higher, going down lower.";
} }

fn starts(all: &[Knob]) -> Vec<f32> {
    all.iter().map(|k| k.start).collect()
}
/// Only what somebody changed goes into a file, by name, so files stay readable and survive new versions.
fn changed(all: &[Knob], v: &[f32]) -> BTreeMap<String, f32> {
    all.iter().zip(v).filter(|(k, v)| k.start != **v).map(|(k, v)| (k.id.to_string(), *v)).collect()
}
fn read(all: &[Knob], m: &BTreeMap<String, f32>) -> Vec<f32> {
    all.iter().map(|k| m.get(k.id).filter(|v| v.is_finite()).map_or(k.start, |v| (*v).within(k.min, k.max))).collect()
}

/// `from` says what a layer is: "wave" (made here), "made:move" (a sound that came with the app) or "file:tap.wav" (one of your own).
#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(from = "LayerFile", into = "LayerFile")]
pub struct Layer {
    pub from: String,
    pub on: bool,
    pub v: Vec<f32>,
}
#[derive(Serialize, Deserialize)]
struct LayerFile {
    from: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    off: bool,
    #[serde(flatten)]
    v: BTreeMap<String, f32>,
}
impl From<LayerFile> for Layer {
    fn from(f: LayerFile) -> Layer {
        Layer { on: !f.off, v: read(LAYER, &f.v), from: f.from }
    }
}
impl From<Layer> for LayerFile {
    fn from(l: Layer) -> LayerFile {
        LayerFile { off: !l.on, v: changed(LAYER, &l.v), from: l.from }
    }
}
impl Layer {
    pub fn wave(wave: usize, note: f32) -> Layer {
        Layer { from: "wave".into(), on: true, v: starts(LAYER) }.with(L::Wave, wave as f32).with(L::Note, note)
    }
    /// A sound that's there already. It plays to its end unless you shorten it.
    pub fn sample(from: String) -> Layer {
        Layer { from, on: true, v: starts(LAYER) }.with(L::Hold, L::Hold.knob().max).with(L::Attack, 0.0)
    }
    pub fn with(mut self, k: L, v: f32) -> Layer {
        self[k] = v.within(k.knob().min, k.knob().max);
        self
    }
    pub fn is_wave(&self) -> bool {
        self.from == "wave"
    }
    pub fn name(&self) -> String {
        match self.from.split_once(':') {
            Some(("made", n)) => format!("{}{}", n[..1].to_uppercase(), &n[1..]),
            Some((_, n)) => n.rsplit_once('.').map_or(n, |x| x.0).to_string(),
            None => format!("{} {}", WAVES[self[L::Wave] as usize], note_name(self[L::Note] + self[L::Pitch])),
        }
    }
}
impl Index<L> for Layer {
    type Output = f32;
    fn index(&self, k: L) -> &f32 {
        &self.v[k as usize]
    }
}
impl IndexMut<L> for Layer {
    fn index_mut(&mut self, k: L) -> &mut f32 {
        &mut self.v[k as usize]
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
#[serde(from = "RecipeFile", into = "RecipeFile")]
pub struct Recipe {
    pub layers: Vec<Layer>,
    pub v: Vec<f32>,
}
#[derive(Serialize, Deserialize)]
struct RecipeFile {
    layers: Vec<Layer>,
    #[serde(flatten)]
    v: BTreeMap<String, f32>,
}
impl From<RecipeFile> for Recipe {
    fn from(f: RecipeFile) -> Recipe {
        Recipe { layers: f.layers.into_iter().take(LAYERS).collect(), v: read(MASTER, &f.v) }
    }
}
impl From<Recipe> for RecipeFile {
    fn from(r: Recipe) -> RecipeFile {
        RecipeFile { layers: r.layers, v: changed(MASTER, &r.v) }
    }
}
pub const LAYERS: usize = 8;
impl Recipe {
    pub fn new(layers: Vec<Layer>) -> Recipe {
        Recipe { layers, v: starts(MASTER) }
    }
    pub fn with(mut self, k: M, v: f32) -> Recipe {
        self[k] = v.within(k.knob().min, k.knob().max);
        self
    }
    /// How a sound that came with the app is made: just itself, with the small differences it has always had.
    pub fn made(name: &str) -> Recipe {
        let r = Recipe::new(vec![Layer::sample(format!("made:{name}"))]);
        match name {
            "move" => r.with(M::VaryPitch, 68.0).with(M::LeanSide, 30.0).with(M::LeanPitch, 101.0),
            "section" => r.with(M::VaryPitch, 34.0).with(M::LeanSide, 45.0).with(M::LeanPitch, 146.0),
            "end" => r.with(M::VaryPitch, 51.0).with(M::LeanSide, 30.0),
            "home" | "open" | "trophy" | "start" => r.with(M::VaryPitch, 0.0),
            _ => r,
        }
    }
    /// Halfway to another recipe, or any part of the way. Layers that are made alike move, others fade.
    pub fn toward(&self, to: &Recipe, part: f32) -> Recipe {
        let p = part.within(0.0, 1.0);
        let slide = |all: &[Knob], a: &[f32], b: &[f32]| -> Vec<f32> {
            all.iter()
                .zip(a.iter().zip(b))
                .map(|(k, (a, b))| {
                    if a == b || p == 0.0 {
                        *a
                    } else if p == 1.0 {
                        *b
                    } else if k.whole() {
                        if p < 0.5 { *a } else { *b }
                    } else {
                        k.value(k.place(*a) + (k.place(*b) - k.place(*a)) * p)
                    }
                })
                .collect()
        };
        let v = slide(MASTER, &self.v, &to.v);
        if self.layers.len() == to.layers.len() && self.layers.iter().zip(&to.layers).all(|(a, b)| a.from == b.from) {
            return Recipe {
                layers: self
                    .layers
                    .iter()
                    .zip(&to.layers)
                    .map(|(a, b)| Layer { from: a.from.clone(), on: if p < 0.5 { a.on } else { b.on }, v: slide(LAYER, &a.v, &b.v) })
                    .collect(),
                v,
            };
        }
        let fade = |l: &Layer, by: f32| (by > 0.02 && l.on).then(|| l.clone().with(L::Level, l[L::Level] + 20.0 * by.log10()));
        Recipe {
            layers: self
                .layers
                .iter()
                .filter_map(|l| fade(l, 1.0 - p))
                .chain(to.layers.iter().filter_map(|l| fade(l, p)))
                .take(LAYERS)
                .collect(),
            v,
        }
    }
    /// A relative: every knob a little different. `far` is 0 (the same) to 1 (hardly related).
    pub fn relative(&self, far: f32, dice: &mut Dice) -> Recipe {
        use M::*;
        let mut r = self.clone();
        let nudge = |k: &Knob, v: f32, by: f32, d: &mut Dice| if k.whole() { v } else { k.value(k.place(v) + d.bell() * by) };
        for l in r.layers.iter_mut().filter(|l| l.on) {
            let wave = l.is_wave();
            for k in L::EVERY {
                let by = match k {
                    L::Shape | L::Decay | L::Detune | L::Cutoff | L::Ratio | L::Spread => 0.22,
                    L::Attack | L::GlideTime | L::SweepTime | L::Breath | L::Sub | L::Bend => 0.12,
                    L::Level | L::Pan => 0.05,
                    _ => continue,
                };
                if (wave || matches!(k, L::Level | L::Pan | L::Cutoff)) && dice.next() < 0.3 + far * 0.6 {
                    l[*k] = nudge(k.knob(), l[*k], by * far, dice);
                }
            }
            if dice.next() < far * 0.5 {
                l[L::Pitch] = (l[L::Pitch] + dice.pick(&[-12.0, -7.0, -5.0, -3.0, -2.0, 2.0, 3.0, 5.0, 7.0, 12.0])).within(-24.0, 24.0);
            }
            if wave && dice.next() < far * 0.35 {
                l[L::Glide] = (dice.bell() * 14.0 * far).round();
            }
            if wave && dice.next() < far * far * 0.4 {
                l[L::Wave] = (dice.next() * WAVES.len() as f32).floor();
            }
        }
        for (k, often, by) in [
            (LowGain, 0.4, 0.15),
            (MidGain, 0.4, 0.12),
            (TopGain, 0.4, 0.12),
            (HighGain, 0.4, 0.15),
            (Punch, 0.4, 0.2),
            (Tail, 0.4, 0.2),
            (Width, 0.3, 0.15),
            (Speed, 0.3, 0.12),
            (RoomSize, 0.3, 0.2),
            (RoomTime, 0.3, 0.15),
        ] {
            if dice.next() < often * (0.4 + far) {
                r[k] = nudge(k.knob(), r[k], by * far, dice);
            }
        }
        for (k, often, most) in
            [(Drive, 0.2, 35.0), (Chorus, 0.2, 45.0), (Echo, 0.18, 35.0), (Room, 0.35, 45.0), (Shimmer, 0.12, 40.0), (Phaser, 0.08, 40.0)]
        {
            if dice.next() < often * far {
                r[k] = if r[k] > 0.0 && dice.next() < 0.4 { 0.0 } else { (dice.next() * most * far).round() };
            }
        }
        if dice.next() < far * 0.4 {
            r[Pitch] = (r[Pitch] + dice.pick(&[-5.0, -3.0, -2.0, 2.0, 3.0, 5.0])).within(-12.0, 12.0);
        }
        r[Match] = 1.0;
        r
    }
}
impl Index<M> for Recipe {
    type Output = f32;
    fn index(&self, k: M) -> &f32 {
        &self.v[k as usize]
    }
}
impl IndexMut<M> for Recipe {
    fn index_mut(&mut self, k: M) -> &mut f32 {
        &mut self.v[k as usize]
    }
}

/// Chance, the same for the same seed.
#[derive(Clone)]
pub struct Dice(pub u64);
impl Dice {
    /// From 0 up to 1.
    pub fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }
    /// Mostly near 0, seldom beyond 1 or -1.
    pub fn bell(&mut self) -> f32 {
        (self.next() + self.next() + self.next() + self.next() - 2.0) * 1.2
    }
    pub fn pick(&mut self, from: &[f32]) -> f32 {
        from[(self.next() * from.len() as f32) as usize % from.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knobs_stay_between_their_limits_and_come_back() {
        for k in LAYER.iter().chain(MASTER) {
            assert!(k.min < k.max && (k.min..=k.max).contains(&k.start), "{}", k.id);
            for i in 0..=20 {
                let v = k.value(i as f32 / 20.0);
                assert!((k.min..=k.max).contains(&v), "{} {v}", k.id);
                assert!(
                    (k.value(k.place(v)) - v).abs() <= (k.max - k.min) * 0.002 + 0.011,
                    "{}: {v} becomes {}",
                    k.id,
                    k.value(k.place(v))
                );
                assert!(!k.say(v).is_empty());
            }
            if !matches!(k.unit, Unit::Choice(_)) {
                let mut v = k.min;
                for _ in 0..4000 {
                    v = k.step(v, true, false);
                }
                assert_eq!(v, k.max, "{} gets to its end with the arrow keys", k.id);
                assert!(k.step(k.max, false, false) < k.max, "{} comes back down", k.id);
            }
        }
    }
    #[test]
    fn files_only_hold_what_changed() {
        let r = Recipe::made("move").with(M::Room, 30.0);
        let s = serde_json::to_string(&r).unwrap();
        assert!(s.contains("\"Room\":30.0") && !s.contains("Echo") && s.len() < 220, "{s}");
        assert_eq!(serde_json::from_str::<Recipe>(&s).unwrap(), r);
        let odd: Recipe = serde_json::from_str(r#"{"layers":[{"from":"wave","Level":999,"New":3}],"Room":-5,"Later":1}"#).unwrap();
        assert_eq!((odd.layers[0][L::Level], odd[M::Room]), (12.0, 0.0));
    }
    #[test]
    fn halfway_is_between() {
        let (a, b) = (Recipe::new(vec![Layer::wave(0, 60.0)]), Recipe::new(vec![Layer::wave(0, 72.0)]).with(M::Room, 50.0));
        let h = a.toward(&b, 0.5);
        assert_eq!((h.layers[0][L::Note], h[M::Room]), (66.0, 25.0));
        assert_eq!((a.toward(&b, 0.0), a.toward(&b, 1.0)), (a.clone(), b));
        let far = a.toward(&Recipe::made("move"), 0.5);
        assert_eq!(far.layers.len(), 2);
    }
}
