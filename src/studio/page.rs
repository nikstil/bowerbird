//! The Sound studio: every sound of the menu, to take apart and put together again.

use super::bench::{COUNT, For, Look, Made};
use super::check::{self, Found};
use super::draw::*;
use super::ideas::{FIX, Family, KIN_EAR, Mix, SAY, Say};
use super::knobs::{Knob, L, LAYERS, Layer, M, Recipe, Unit, WAVES};
use super::packs::PACKS;
use crate::audio::vary;
use crate::base::Within;
use crate::boxes::{Cell, Chooser, Form, Options};
use crate::typing::{Done, Writes};
use crate::{app::*, base::capital, gfx::*, pages::*, pics::Src, settings::when, sounds::*, ui::*};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// What a dial turns: the whole sound, or the layer that's chosen.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Dial {
    All(M),
    Of(L),
}
use Dial::{All, Of};
impl Dial {
    fn knob(self) -> &'static Knob {
        match self {
            All(k) => k.knob(),
            Of(k) => k.knob(),
        }
    }
}
type Group = (&'static str, &'static [Dial]);
struct Tab {
    name: &'static str,
    icon: &'static str,
    about: &'static str,
    groups: &'static [Group],
}
const SIMPLE: usize = 0;
const IDEAS: usize = 1;
const LAYER: usize = 2;
const TONE: usize = 3;
const TABS: [Tab; 8] = [
    Tab {
        name: "Simple",
        icon: "sliders-horizontal",
        about: "The dials that change the most. Everything else is on the other pages.",
        groups: &[(
            "",
            &[
                All(M::Pitch),
                All(M::Speed),
                All(M::LowGain),
                All(M::HighGain),
                All(M::Punch),
                All(M::Tail),
                All(M::FadeIn),
                All(M::Drive),
                All(M::Chorus),
                All(M::Echo),
                All(M::Room),
                All(M::Width),
                All(M::VaryPitch),
                All(M::Gain),
            ],
        )],
    },
    Tab { name: "Ideas", icon: "sparkles", about: "For when you know what you want, but not which dial does it.", groups: &[] },
    Tab { name: "Layers", icon: "layers", about: "A sound can be made of up to 8 layers that play together.", groups: &[] },
    Tab {
        name: "Tone",
        icon: "audio-lines",
        about: "Pull the points: sideways is where, up and down is how much. The wheel makes one narrower.",
        groups: &[
            ("Low", &[All(M::LowGain), All(M::LowAt), All(M::LowCut)]),
            ("Middle", &[All(M::MidGain), All(M::MidAt), All(M::MidWidth)]),
            ("Presence", &[All(M::TopGain), All(M::TopAt), All(M::TopWidth)]),
            ("High", &[All(M::HighGain), All(M::HighAt), All(M::HighCut)]),
        ],
    },
    Tab {
        name: "Shape",
        icon: "scissors",
        about: "How high, how long, and how it begins and ends.",
        groups: &[
            ("Pitch and length", &[All(M::Pitch), All(M::Keep), All(M::Speed), All(M::Backwards)]),
            ("Beginning and end", &[All(M::Punch), All(M::Tail), All(M::FadeIn), All(M::FadeOut), All(M::Skip), All(M::Cut)]),
        ],
    },
    Tab {
        name: "Character",
        icon: "wand-sparkles",
        about: "Rough, strange or dreamy.",
        groups: &[
            ("Rough", &[All(M::Drive), All(M::DriveKind), All(M::Bits), All(M::Grain)]),
            ("Strange", &[All(M::Ring), All(M::RingAt)]),
            (
                "Moving",
                &[
                    All(M::Chorus),
                    All(M::ChorusRate),
                    All(M::ChorusDepth),
                    All(M::Phaser),
                    All(M::PhaserRate),
                    All(M::Tremolo),
                    All(M::TremoloRate),
                ],
            ),
        ],
    },
    Tab {
        name: "Space",
        icon: "box",
        about: "Where it seems to be: right here, in a room or in a hall.",
        groups: &[
            ("Room", &[All(M::Room), All(M::RoomSize), All(M::RoomTime), All(M::RoomDark), All(M::RoomLate), All(M::Shimmer)]),
            ("Echo", &[All(M::Echo), All(M::EchoTime), All(M::Repeats), All(M::EchoTone), All(M::Bounce)]),
            ("Left and right", &[All(M::Width), All(M::Pan)]),
        ],
    },
    Tab {
        name: "In the menu",
        icon: "shuffle",
        about: "How loud it is, and how it differs every time you hear it.",
        groups: &[
            ("Loudness", &[All(M::Gain), All(M::Match), All(M::Squeeze), All(M::Ceiling)]),
            ("Every time", &[All(M::VaryPitch), All(M::VaryLoud), All(M::VarySide)]),
            ("Follows you", &[All(M::LeanSide), All(M::LeanPitch)]),
        ],
    },
];
const SETS: usize = 0;
const AT_ONCE: usize = 1;
const ALL_TABS: [Tab; 3] = [
    Tab {
        name: "Sets",
        icon: "library",
        about: "A whole set changes every sound at once. Press one to hear it. You can always undo it.",
        groups: &[],
    },
    Tab {
        name: "All at once",
        icon: "sliders-horizontal",
        about: "Turns the same dial on all sounds. What sets them apart stays.",
        groups: &[(
            "",
            &[
                All(M::Gain),
                All(M::Pitch),
                All(M::Speed),
                All(M::LowGain),
                All(M::HighGain),
                All(M::Punch),
                All(M::Tail),
                All(M::FadeIn),
                All(M::Drive),
                All(M::Chorus),
                All(M::Echo),
                All(M::Room),
                All(M::Width),
                All(M::VaryPitch),
            ],
        )],
    },
    Tab {
        name: "Sound check",
        icon: "ear",
        about: "Listens to every sound and to how they go together. Press one on the map to hear it, and again to change it.",
        groups: &[],
    },
];
const MADE_HERE: &[Group] = &[
    ("What it is", &[Of(L::Wave), Of(L::Note), Of(L::Fine), Of(L::Shape), Of(L::Ratio), Of(L::Sub), Of(L::Breath)]),
    ("Voices", &[Of(L::Voices), Of(L::Detune), Of(L::Spread)]),
    ("How it moves", &[Of(L::Glide), Of(L::GlideTime), Of(L::Vibrato), Of(L::VibratoRate), Of(L::Bend)]),
    ("Filter", &[Of(L::Filter), Of(L::Cutoff), Of(L::Edge), Of(L::Sweep), Of(L::SweepTime)]),
    ("Loudness over time", &[Of(L::Attack), Of(L::Hold), Of(L::Decay), Of(L::Sustain), Of(L::Length), Of(L::Release)]),
    ("Where and when", &[Of(L::Level), Of(L::Pan), Of(L::Start)]),
];
const A_FILE: &[Group] = &[
    ("What it is", &[Of(L::Pitch), Of(L::Fine), Of(L::Stretch), Of(L::From), Of(L::To), Of(L::Backwards)]),
    ("Where and when", &[Of(L::Level), Of(L::Pan), Of(L::Start)]),
    ("How it moves", &[Of(L::Glide), Of(L::GlideTime), Of(L::Vibrato), Of(L::VibratoRate)]),
    ("Filter", &[Of(L::Filter), Of(L::Cutoff), Of(L::Edge), Of(L::Sweep), Of(L::SweepTime)]),
];
/// What a material looks like.
const WAVE_ICONS: [&str; 11] =
    ["waves", "triangle", "activity", "square", "bell", "guitar", "tree-pine", "gem", "anvil", "wind", "mouse-pointer-click"];
/// A walk through the menu: which sound, after how many seconds, and which way you go.
const TOUR: [(Sound, f64, (f32, f32)); 13] = [
    (Sound::Move, 0.0, (1.0, 0.0)),
    (Sound::Move, 0.16, (1.0, 0.0)),
    (Sound::Move, 0.32, (0.0, -1.0)),
    (Sound::End, 0.56, (0.0, 0.0)),
    (Sound::Section, 0.92, (1.0, 0.0)),
    (Sound::Select, 1.36, (0.0, 0.0)),
    (Sound::Page, 1.82, (0.0, 0.0)),
    (Sound::Tick, 2.34, (0.0, 0.0)),
    (Sound::Options, 2.84, (0.0, 0.0)),
    (Sound::Choose, 3.22, (0.0, 0.0)),
    (Sound::Back, 3.72, (0.0, 0.0)),
    (Sound::Open, 4.3, (0.0, 0.0)),
    (Sound::Trophy, 5.4, (0.0, 0.0)),
];

/// What the mouse or the arrow keys have hold of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Held {
    /// By the mouse: where it was, and how far the dial was turned.
    Dial(Dial, (f32, f32), f32),
    Keys(Dial),
    Grip(usize),
    Corner(usize),
    /// The start, the end of the fade in, the start of the fade out, and the end.
    Trim(usize),
    /// How much of a set.
    Mix,
}
/// What's playing: since when, how long, and which sound. The original has its own wave.
#[derive(Clone, Copy)]
pub(super) struct Heads {
    at: f64,
    secs: f32,
    sound: usize,
    original: bool,
}
#[derive(Clone)]
pub(super) struct Drawn {
    dial: Dial,
    at: R,
    key: u64,
}

pub struct Studio {
    /// Which sound. None: all of them.
    pub(super) at: Option<usize>,
    pub(super) tab: usize,
    pub(super) all_tab: usize,
    pub(super) layer: usize,
    pub(super) begun: bool,
    pub(super) made: Vec<Option<Made>>,
    pub(super) first: HashMap<usize, Made>,
    pub(super) waves: Vec<Wave>,
    pub(super) wave: Wave,
    pub(super) found: Vec<Found>,
    pub(super) body: Body,
    pub(super) held: Option<Held>,
    /// All sounds as they were when something was taken hold of.
    pub(super) before: Vec<Recipe>,
    pub(super) typed: Option<(Dial, String)>,
    pub(super) dials: Vec<Drawn>,
    pub(super) wave_at: R,
    pub(super) tone_at: R,
    pub(super) envelope_at: R,
    pub(super) clicked: (f64, u64),
    /// Play the chosen sound as soon as it's made. And when that may be the next time.
    pub(super) play: bool,
    pub(super) play_at: f64,
    pub(super) heads: Option<Heads>,
    /// What's still to be played: when, which sound, and which way.
    pub(super) run: Vec<(f64, usize, Option<(f32, f32)>)>,
    pub(super) tour: bool,
    pub(super) count: u32,
    pub(super) copied: Option<Recipe>,
    pub(super) beside: bool,
    /// Where you were on the right side.
    pub(super) was: u64,
    pub(super) solo: Option<Made>,
    /// Where the part that scrolls begins, and how high all of it is.
    pub(super) top: f32,
    pub(super) tall: f32,
    pub(super) pulled: bool,
    pub(super) say: Say,
    pub(super) family: Family,
    pub(super) mix: Option<Mix>,
    /// Which relative is playing: since when, how long, which one.
    pub(super) kin_plays: Option<(f64, f32, usize)>,
    pub(super) fixing: bool,
    /// Where each sound lies on the map of the sound check, for which size of it, and the one you pressed.
    pub(super) stars: Vec<(f32, f32)>,
    pub(super) stars_for: (f32, f32, u64),
    pub(super) star: Option<usize>,
    pub(super) findings_high: f32,
}
fn row_id(n: usize) -> u64 {
    id(("studio sound", n))
}
fn dial_id(d: Dial) -> u64 {
    id(("studio dial", d))
}
pub(super) fn sound_name(i: usize) -> String {
    capital(SOUNDS[i].1.name)
}
const PLAY: u32 = 1;
const ORIGINAL: u32 = 2;
const UNDO: u32 = 3;
const REDO: u32 = 4;
const MORE: u32 = 5;
const AGAIN: u32 = 6;
const RESET: u32 = 7;
const TABS_FROM: u32 = 100;
pub(super) const SOUNDS_FROM: u32 = 200;
const DIALS_FROM: u32 = 300;
const LAYERS_FROM: u32 = 400;
const LAYER_ON: u32 = 410;
const LAYER_SOLO: u32 = 420;
const LAYER_MORE: u32 = 430;
const LAYER_ADD: u32 = 440;
const SETS_FROM: u32 = 500;

impl App {
    pub fn open_studio(&mut self, sound: Option<usize>) {
        self.s.add("studio");
        self.page(Studio {
            at: sound,
            tab: SIMPLE,
            all_tab: 0,
            layer: 0,
            begun: false,
            made: (0..COUNT).map(|_| None).collect(),
            first: HashMap::new(),
            waves: (0..COUNT).map(|_| Wave::default()).collect(),
            wave: Wave::default(),
            found: vec![],
            body: Body::default(),
            held: None,
            before: vec![],
            typed: None,
            dials: vec![],
            wave_at: R::default(),
            tone_at: R::default(),
            envelope_at: R::default(),
            clicked: (-9.0, 0),
            play: false,
            play_at: 0.0,
            heads: None,
            run: vec![],
            tour: false,
            count: 0,
            copied: None,
            beside: true,
            was: 0,
            solo: None,
            top: 0.0,
            tall: 0.0,
            pulled: false,
            say: Say::default(),
            family: Family::default(),
            mix: None,
            kin_plays: None,
            fixing: false,
            stars: vec![],
            stars_for: (0.0, 0.0, 0),
            star: None,
            findings_high: 0.0,
        });
    }
    /// Does something with the studio if it's open.
    fn in_studio(&mut self, f: impl FnOnce(&mut Studio, &mut App)) {
        let Some(i) = self.views.iter().position(|v| v.view.as_ref().is_some_and(|v| v.name() == "studio")) else { return };
        let Some(mut v) = self.views[i].view.take() else { return };
        if let Some(s) = kind_of::<Studio>(&mut *v) {
            f(s, self);
        }
        if let Some(l) = self.views.get_mut(i) {
            l.view = Some(v);
        }
    }
    /// Writes changed sounds to disk.
    pub fn save_sounds(&mut self) {
        if self.bench.unsaved
            && let Err(e) = self.bench.save()
        {
            self.toasts.problem(format!("Your sounds couldn't be saved: {}.", crate::change::why(&e)));
        }
    }
}

impl Studio {
    /* ---------- Changing ---------- */

    fn recipe(&self, a: &App) -> Recipe {
        a.bench.recipe(self.at.unwrap_or(0))
    }
    fn layer_now<'a>(&self, r: &'a Recipe) -> Option<&'a Layer> {
        r.layers.get(self.layer)
    }
    fn value(&self, a: &App, d: Dial) -> f32 {
        match (self.at, d) {
            // For all of them it shows what lies in the middle.
            (None, All(k)) => k.knob().value((0..COUNT).map(|i| k.knob().place(a.bench.recipe(i)[k])).sum::<f32>() / COUNT as f32),
            (Some(i), All(k)) => a.bench.recipe(i)[k],
            (_, Of(k)) => self.layer_now(&self.recipe(a)).map_or(k.knob().start, |l| l[k]),
        }
    }
    /// Where a dial stands when nobody has turned it.
    fn start(&self, a: &App, d: Dial) -> f32 {
        match (self.at, d) {
            (Some(i), All(k)) => a.bench.base(i)[k],
            (None, All(k)) => k.knob().value((0..COUNT).map(|i| k.knob().place(a.bench.base(i)[k])).sum::<f32>() / COUNT as f32),
            (_, Of(k)) => k.knob().start,
        }
    }
    /// Makes sounds again after they were changed.
    pub(super) fn remake(&mut self, a: &mut App, l: &[usize]) {
        for &i in l {
            a.audio.feel[i] = a.bench.feel(i);
            if a.bench.plain(i) {
                a.audio.put(i, None);
            }
            a.bench.make(i, true);
        }
        a.s.dirty = true;
        a.ui.moving = true;
    }
    pub(super) fn change(&mut self, a: &mut App, say: &str, merge: Option<u64>, f: impl Fn(&mut Recipe)) {
        let Some(i) = self.at else { return };
        let mut r = a.bench.recipe(i);
        f(&mut r);
        a.bench.change(vec![(i, Some(r))], say, merge);
        self.play = true;
        self.remake(a, &[i]);
    }
    /// Turns a dial to a value. For all sounds, each one moves as far as the one in the middle does.
    fn turn(&mut self, a: &mut App, d: Dial, v: f32, one_step: bool) {
        let k = d.knob();
        let v = k.tidy(v.within(k.min, k.max));
        let merge = one_step.then(|| dial_id(d) ^ self.at.map_or(0, |i| i as u64 + 1));
        match (self.at, d) {
            (Some(_), All(m)) => self.change(a, k.name, merge, |r| r[m] = v),
            (Some(_), Of(m)) => {
                let n = self.layer;
                self.change(a, k.name, merge, |r| {
                    if let Some(l) = r.layers.get_mut(n) {
                        l[m] = v;
                    }
                });
            }
            (None, All(m)) => {
                if self.before.len() != COUNT {
                    self.before = (0..COUNT).map(|i| a.bench.recipe(i)).collect();
                }
                let middle = self.before.iter().map(|r| k.place(r[m])).sum::<f32>() / COUNT as f32;
                let by = k.place(v) - middle;
                let whole = matches!(k.unit, Unit::Switch | Unit::Choice(_));
                let l = self
                    .before
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        (i, Some(r.clone().with(m, if whole { v } else { k.tidy(k.value((k.place(r[m]) + by).within(0.0, 1.0))) })))
                    })
                    .collect();
                a.bench.change(l, &format!("{} of all sounds", k.name), merge);
                self.play = true;
                self.remake(a, &(0..COUNT).collect::<Vec<_>>());
            }
            _ => {}
        }
    }
    fn nudge(&mut self, a: &mut App, d: Dial, up: bool, big: bool) {
        let k = d.knob();
        let v = self.value(a, d);
        let mut to = k.step(v, up, big);
        if self.at.is_none() {
            self.before.clear();
            to = k.value((k.place(v) + if up { 0.02 } else { -0.02 } * if big { 4.0 } else { 1.0 }).within(0.0, 1.0));
        }
        if to == v {
            return a.sound(Sound::End);
        }
        self.turn(a, d, to, true);
    }
    /// Lets go of whatever is held, and plays how it ended up.
    fn let_go(&mut self, a: &mut App) {
        self.held = None;
        self.before.clear();
        a.bench.done();
        a.ui.moving = true;
    }
    fn undo(&mut self, a: &mut App, back: bool) {
        self.let_go(a);
        self.typed = None;
        match a.bench.undo(back) {
            Some((l, say)) => {
                if let [one] = l[..] {
                    self.at = Some(one);
                }
                self.play = true;
                self.remake(a, &l);
                a.toasts.hurry(a.t);
                a.toasts.with(
                    if back { "undo-2" } else { "redo-2" },
                    format!("{} {}", if back { "Undone:" } else { "Done again:" }, say),
                    Act::None,
                );
            }
            None => a.sound(Sound::End),
        }
    }
    fn take(&mut self, a: &mut App) {
        self.layer = 0;
        self.tour = true;
        self.play = false;
        self.remake(a, &(0..COUNT).collect::<Vec<_>>());
    }

    /* ---------- Listening ---------- */

    /// `way`: as it sounds in the menu when you go that way, a little different every time. None: exactly as it was made.
    pub(super) fn play_made(&mut self, a: &mut App, i: usize, original: bool, way: Option<(f32, f32)>, alone: bool) {
        let Some(m) = (if original { self.first.get(&i) } else { self.made[i].as_ref() }) else { return };
        self.count += 1;
        let how = way.map_or((1.0, 0.0, 1.0), |w| vary(&a.bench.feel(i), self.count, w));
        a.audio.hear(m.pcm.clone(), m.gain, how, alone);
        self.heads = Some(Heads { at: a.t, secs: m.secs().max(0.02), sound: i, original });
        self.kin_plays = None;
        a.ui.moving = true;
    }
    pub(super) fn play_now(&mut self, a: &mut App) {
        self.run.clear();
        match self.at {
            Some(i) => {
                self.show(a, false);
                self.play_made(a, i, false, None, true);
            }
            None => self.start_tour(a),
        }
    }
    fn play_first(&mut self, a: &mut App) {
        let Some(i) = self.at else { return a.sound(Sound::End) };
        self.run.clear();
        if self.first.contains_key(&i) {
            self.show(a, true);
            self.play_made(a, i, true, None, true);
        } else {
            a.sound(Sound::End);
        }
    }
    fn start_tour(&mut self, a: &mut App) {
        self.run = TOUR.iter().map(|(s, t, way)| (a.t + 0.06 + t, index(*s), Some(*way))).collect();
        a.ui.moving = true;
    }
    /// Shows the wave of the sound as it is now, or as it was at first.
    pub(super) fn show(&mut self, a: &App, original: bool) {
        let Some(i) = self.at else { return };
        if let Some(l) = (if original { self.first.get(&i) } else { self.made[i].as_ref() }).and_then(|m| m.look.as_ref()) {
            self.wave.set(a.t, &l.lines, l.secs);
        }
    }
    fn choose(&mut self, a: &mut App, n: usize) {
        self.let_go(a);
        self.typed = None;
        self.solo = None;
        self.run.clear();
        self.at = n.checked_sub(1);
        self.layer = 0;
        self.star = None;
        self.kin_plays = None;
        self.say = Say::default();
        self.body.scroll.to = 0.0;
        if self.at.is_some() {
            self.ask_first(a);
            self.play_now(a);
        }
    }
    fn ask_first(&mut self, a: &mut App) {
        if let Some(i) = self.at
            && !self.first.contains_key(&i)
        {
            let r = a.bench.base(i);
            a.bench.try_out(1000 + i as u64, i, r, None);
        }
    }
    /// Takes in what has been made meanwhile, and plays what's due.
    fn listen(&mut self, a: &mut App) {
        let mut news = false;
        for m in std::mem::take(&mut a.ear) {
            match m.what {
                For::Menu(i) => {
                    if let Some(l) = &m.look {
                        self.waves[i].set(a.t, &l.lines, l.secs);
                        if self.at == Some(i) {
                            self.wave.set(a.t, &l.lines, l.secs);
                        }
                    }
                    self.made[i] = Some(m);
                    news = true;
                }
                For::Ear(k) if (1000..1000 + COUNT as u64).contains(&k) => {
                    self.first.insert(k as usize - 1000, m);
                }
                For::Ear(k) if (KIN_EAR..KIN_EAR + 100).contains(&k) => self.kin_come(a, (k - KIN_EAR) as usize, m),
                For::Ear(2000) => {
                    a.audio.hear(m.pcm.clone(), m.gain, (1.0, 0.0, 1.0), true);
                    if let Some(l) = &m.look {
                        self.wave.set(a.t, &l.lines, l.secs);
                    }
                    self.heads = Some(Heads { at: a.t, secs: m.secs(), sound: m.sound, original: false });
                    self.solo = Some(m);
                }
                _ => {}
            }
        }
        if news && let Some(all) = self.made.iter().map(|m| m.as_ref()?.look.as_ref().map(|l| l.heard.clone())).collect::<Option<Vec<_>>>()
        {
            self.found = check::check(&all);
        }
        if a.bench.mended.is_some() {
            self.fixed(a);
        }
        if self.kin_plays.is_some() {
            a.ui.moving = true;
            if self.kin_plays.is_some_and(|p| a.t - p.0 > p.1 as f64 + 0.25) {
                self.kin_plays = None;
                self.show(a, false);
            }
        }
        if self.tour && !a.bench.waiting() && news {
            self.tour = false;
            self.start_tour(a);
        }
        // While a dial is being turned it plays now and then, not for every little bit.
        if self.play
            && let Some(i) = self.at
            && news
        {
            if a.t >= self.play_at {
                self.play = false;
                self.play_made(a, i, false, None, true);
                self.play_at = a.t + if self.held.is_some() { self.heads.map_or(0.25, |h| h.secs as f64).within(0.2, 0.55) } else { 0.09 };
            } else {
                a.ui.wake_at(self.play_at);
            }
        } else if self.play && self.at.is_some() && a.t >= self.play_at && !a.bench.waiting() && self.play_at > 0.0 {
            self.play = false;
            self.play_made(a, self.at.unwrap(), false, None, true);
            self.play_at = a.t + 0.2;
        }
        if self.play && self.at.is_none() && news && !a.bench.waiting() && a.t >= self.play_at {
            self.play = false;
            self.play_at = a.t + 0.5;
            self.play_made(a, index(Sound::Select), false, None, true);
        }
        while let Some(x) = self.run.first().copied().filter(|x| x.0 <= a.t) {
            self.run.remove(0);
            self.play_made(a, x.1, false, x.2, false);
        }
        if let Some(x) = self.run.first() {
            a.ui.wake_at(x.0);
        }
        if self.heads.is_some_and(|h| a.t - h.at > h.secs as f64 + 0.08) {
            let original = self.heads.take().is_some_and(|h| h.original);
            if original || self.solo.take().is_some() {
                self.show(a, false);
            }
            a.ui.moving = true;
        }
        if self.heads.is_some() {
            a.ui.moving = true;
        }
    }

    /* ---------- Drawing ---------- */

    pub(super) fn head_of(&self, a: &App, i: usize) -> Option<f32> {
        self.heads.filter(|h| h.sound == i).map(|h| ((a.t - h.at) as f32 / h.secs).within(0.0, 1.0))
    }
    fn draw_list(&mut self, a: &mut App, x: f32, y: f32, wide: f32) {
        let (u, h) = (a.u, a.g.h);
        let n = COUNT + 1;
        let row = ((h - y - 64.0 * u) / n as f32).within(a.m(24.0, 30.0), a.m(34.0, 44.0));
        let size = font(a.m(13.0, 17.0).min(row * 0.5)).weight(500);
        a.g.glass(r(x, y, wide, row * n as f32 + 12.0 * u), 20.0 * u, GLASS, 0.12);
        for n in 0..n {
            let key = row_id(n);
            let b = r(x + 6.0 * u, y + 6.0 * u + n as f32 * row, wide - 12.0 * u, row);
            a.ui.row = 1000 + n as u32;
            a.ui.put(&a.g, key, b, Act::Tell(SOUNDS_FROM + n as u32)).first = true;
            let on = self.at.map_or(0, |i| i + 1) == n;
            let k = a.ui.ease(
                key ^ 3,
                if on {
                    1.0
                } else if a.ui.hot(key) {
                    0.45
                } else {
                    0.0
                },
                0.14,
            );
            if k > 0.004 {
                a.g.block(b.grow(-1.0 * u), 13.0 * u, white(0.17 * k));
            }
            let ty = b.cy() - size.size * 0.69;
            if n == 0 {
                let s = size.size * 1.1;
                a.g.icon("library", b.x + 14.0 * u, b.cy() - s / 2.0, s, 2.0, white(0.92));
                a.g.text("All sounds", b.x + 14.0 * u + s + 9.0 * u, ty, size.weight(600), b.w, white(1.0));
                a.ring(key, b.grow(-1.0 * u), 13.0 * u);
                continue;
            }
            let i = n - 1;
            let dot = b.x + 9.0 * u;
            if self.found.iter().any(|f| f.sound == i) {
                a.g.dot(dot, b.cy(), 3.2 * u, LATE);
            } else if a.bench.changed(i) {
                a.g.dot(dot, b.cy(), 3.2 * u, tint(0.75, 1.0));
            }
            let ww = (b.w * 0.36).min(120.0 * u);
            a.g.text(&sound_name(i), b.x + 20.0 * u, ty, size, b.w - ww - 40.0 * u, white(if on { 1.0 } else { 0.86 }));
            let (lines, moves) = self.waves[i].now(a.t);
            if moves {
                a.ui.moving = true;
            }
            let head = self.head_of(a, i);
            draw_bars(
                a,
                &lines,
                r(b.right() - ww - 12.0 * u, b.cy() - row * 0.3, ww, row * 0.6),
                &Bars {
                    wide: (2.4 * u).max(1.5),
                    gap: (1.8 * u).max(1.2),
                    alpha: if on || head.is_some() { 0.95 } else { 0.5 },
                    part: (0.0, 1.0),
                    head,
                },
            );
            a.ring(key, b.grow(-1.0 * u), 13.0 * u);
        }
    }
    /// The large picture of the sound, with its name and what can be done with it.
    fn draw_card(&mut self, a: &mut App, b: R) {
        let u = a.u;
        a.g.glass(b, 26.0 * u, GLASS, 0.16);
        let pad = 26.0 * u;
        let (title, small) = (font(a.m(19.0, 30.0)).weight(700), font(a.m(12.5, 16.5)));
        let (name, about) = match self.at {
            Some(i) => (sound_name(i), when(SOUNDS[i].0).to_string()),
            None => (
                match (a.bench.set.as_str(), a.bench.any_changed()) {
                    ("", true) => "Your own mix".to_string(),
                    ("", false) => "As they came".to_string(),
                    (n, _) => n.to_string(),
                },
                "All 19 sounds. Press play to walk through the menu with your ears.".to_string(),
            ),
        };
        // What it can do, from the right.
        a.ui.row = 3;
        let mut x = b.right() - pad + 6.0 * u;
        let top = b.y + 18.0 * u;
        let mut buttons: Vec<(&str, &str, u32)> = vec![("ellipsis", "", MORE)];
        if let Some(i) = self.at {
            if a.bench.changed(i) {
                buttons.push(("rotate-ccw", "Undo all", RESET));
                buttons.push(("history", "Before", ORIGINAL));
            }
            if self.found.iter().any(|f| f.sound == i) {
                buttons.push(("wrench", if self.fixing { "Repairing…" } else { "Repair it" }, FIX));
            } else {
                buttons.push(("repeat", "Repeat", AGAIN));
            }
        }
        buttons.push(("play", "Play", PLAY));
        for (icon, label, n) in buttons {
            let wide = a.pill_width(label, true);
            x -= wide;
            a.pill(id(("studio card", n)), (x, top), label, Some(icon), 0.0, n == PLAY, Act::Tell(n));
            x -= 10.0 * u;
        }
        let room = (x - b.x - pad - 14.0 * u).max(60.0 * u);
        let t = a.g.words(&name, title, room);
        a.g.say(&t, b.x + pad, b.y + 16.0 * u, white(1.0));
        a.g.text(&about, b.x + pad, b.y + 16.0 * u + t.h, small, room, QUIET);
        let area = r(b.x + pad, b.y + 24.0 * u + a.m(38.0, 56.0) + 6.0 * u, b.w - pad * 2.0, 0.0);
        let foot = small.size * 1.4 + 12.0 * u;
        let area = r(area.x, area.y, area.w, b.bottom() - foot - 10.0 * u - area.y);
        self.wave_at = area;
        match self.at {
            Some(i) => self.draw_wave(a, i, area),
            None => self.draw_ribbon(a, area),
        }
        self.draw_foot(a, r(area.x, area.bottom() + 8.0 * u, area.w, foot), small);
    }
    fn draw_wave(&mut self, a: &mut App, i: usize, b: R) {
        let u = a.u;
        let (lines, moves) = self.wave.now(a.t);
        if moves {
            a.ui.moving = true;
        }
        if lines.is_empty() {
            return;
        }
        let recipe = self.recipe(a);
        let ms = self.wave.secs * 1000.0;
        let original = self.heads.is_some_and(|h| h.original);
        let (from, to) = if original { (0.0, 1.0) } else { ((recipe[M::Skip] / ms).min(1.0), (recipe[M::Cut] / ms).min(1.0)) };
        a.g.fill(r(b.x, b.cy() - 0.5, b.w, 1.0), white(0.1));
        // The playing place runs from where it begins, because what's cut off isn't heard.
        let head = self.head_of(a, i).map(|k| from + (to - from) * k);
        if let Some(h) = head {
            a.g.lamp(b.x + b.w * h, b.cy(), b.h * 0.8, white(0.16));
        }
        draw_bars(a, &lines, b, &Bars { wide: (4.2 * u).max(2.0), gap: (2.6 * u).max(1.4), alpha: 0.96, part: (from, to), head });
        if original {
            return;
        }
        // The four things that can be pulled: where it begins and ends, and its fades.
        for n in 0..4 {
            let (x, top) = self.trim_place(b, &recipe, n);
            let near = a.ui.ease(
                id(("studio trim", n)),
                matches!(self.held, Some(Held::Trim(k)) if k == n) as u8 as f32
                    + (self.held.is_none()
                        && a.ui.mouse_in
                        && !a.ui.keys
                        && self.trim_under(a, &recipe, a.ui.mouse().0, a.ui.mouse().1) == Some(n)) as u8 as f32
                        * 0.6,
                0.12,
            );
            if n == 0 || n == 3 {
                a.g.fill(r(x - 1.0 * u, b.y, 2.0 * u, b.h), white(0.32 + 0.6 * near));
                let g = r(x - 4.0 * u, b.cy() - 17.0 * u, 8.0 * u, 34.0 * u);
                a.g.block(g, 4.0 * u, white(0.6 + 0.4 * near));
            } else {
                let (edge, _) = self.trim_place(b, &recipe, if n == 1 { 0 } else { 3 });
                if (edge - x).abs() > 2.0 * u {
                    a.g.line(edge, b.bottom(), x, b.y, (1.6 * u).max(1.0), white(0.4 + 0.5 * near));
                }
                a.g.dot(x, top, (5.5 + 2.5 * near) * u, white(0.72 + 0.28 * near));
            }
        }
    }
    fn trim_place(&self, b: R, rec: &Recipe, n: usize) -> (f32, f32) {
        let ms = (self.wave.secs * 1000.0).max(1.0);
        let end = rec[M::Cut].min(ms);
        let x = match n {
            0 => rec[M::Skip],
            1 => (rec[M::Skip] + rec[M::FadeIn]).min(end),
            2 => (end - rec[M::FadeOut]).max(rec[M::Skip]),
            _ => end,
        };
        (b.x + b.w * (x / ms).within(0.0, 1.0), b.y)
    }
    fn trim_under(&self, a: &App, rec: &Recipe, x: f32, y: f32) -> Option<usize> {
        let b = self.wave_at;
        self.at?;
        if !b.grow(16.0 * a.u).has(x, y) || self.wave.is_empty() {
            return None;
        }
        let far = 15.0 * a.px();
        // The dots of the fades lie on top.
        [1, 2]
            .into_iter()
            .filter(|n| (self.trim_place(b, rec, *n).0 - x).hypot(b.y - y) < far * 1.2)
            .min_by(|m, n| (self.trim_place(b, rec, *m).0 - x).abs().total_cmp(&(self.trim_place(b, rec, *n).0 - x).abs()))
            .or_else(|| [0, 3].into_iter().find(|n| (self.trim_place(b, rec, *n).0 - x).abs() < far))
    }
    /// All sounds in a row, the ones that belong together next to each other.
    fn draw_ribbon(&mut self, a: &mut App, b: R) {
        let u = a.u;
        a.g.fill(r(b.x, b.cy() - 0.5, b.w, 1.0), white(0.08));
        // Long ones get more room, but not as much more as they are longer.
        let size: Vec<f32> = self.waves.iter().map(|w| 0.35 + w.secs.max(0.05).powf(0.45)).collect();
        let gap = 14.0 * u;
        let one = (b.w - gap * (COUNT - 1) as f32) / size.iter().sum::<f32>();
        let mut x = b.x;
        for i in 0..COUNT {
            let q = r(x, b.y, size[i] * one, b.h);
            x += q.w + gap;
            let (lines, moves) = self.waves[i].now(a.t);
            if moves {
                a.ui.moving = true;
            }
            let head = self.head_of(a, i);
            let on = a.ui.ease(id(("ribbon", i)), head.is_some() as u8 as f32, if head.is_some() { 0.06 } else { 0.4 });
            if on > 0.01 {
                a.g.lamp(q.cx(), q.cy(), q.h * 0.75, white(0.2 * on));
            }
            let z = r(q.x, q.cy() - q.h * (0.32 + 0.16 * on), q.w, q.h * (0.64 + 0.32 * on));
            draw_bars(
                a,
                &lines,
                z,
                &Bars { wide: (3.4 * u).max(1.8), gap: (2.4 * u).max(1.3), alpha: 0.55 + 0.45 * on, part: (0.0, 1.0), head: None },
            );
        }
    }
    /// What there is to know about it in one line, and what the sound check says.
    fn draw_foot(&mut self, a: &mut App, b: R, t: Type) {
        let u = a.u;
        let bad: Vec<&Found> = self.found.iter().filter(|f| self.at.is_none_or(|i| f.sound == i)).collect();
        let (icon, say, c) = match (bad.len(), self.made.iter().all(|m| m.is_some())) {
            (_, false) => ("ear", "Listening…".to_string(), QUIET),
            (0, _) => (
                "circle-check",
                if self.at.is_some() { "Passes the sound check".into() } else { "All of them pass the sound check".into() },
                QUIET,
            ),
            (1, _) => ("circle-alert", bad[0].say.clone(), LATE),
            (n, _) if self.at.is_none() => ("circle-alert", format!("{n} things in the sound check"), LATE),
            _ => ("circle-alert", bad[0].say.clone(), LATE),
        };
        let mut facts = vec![];
        if let Some(h) = self.at.and_then(|i| self.made[i].as_ref()).and_then(|m| m.look.as_ref()).map(|l: &Look| &l.heard) {
            facts.push(if h.ms < 1000.0 { format!("{:.0} ms long", h.ms) } else { format!("{:.1} s long", h.ms / 1000.0) });
            facts.push(if h.wait < 1.5 { "answers at once".into() } else { format!("answers after {:.0} ms", h.wait) });
            facts.push(match shade_word(h.bright) {
                w => w.to_string(),
            });
        }
        let s = t.size * 1.15;
        let left = facts.join("   ·   ");
        let lw = if left.is_empty() { 0.0 } else { a.g.text(&left, b.x, b.y, t, b.w * 0.6, QUIET).0 + 30.0 * u };
        let words = a.g.words(&say, t, (b.w - lw - s - 10.0 * u).max(40.0));
        let x = b.right() - words.w;
        a.g.say(&words, x, b.y, c);
        a.g.icon(icon, x - s - 8.0 * u, b.y + (words.h - s) / 2.0, s, 2.0, c);
    }
    /// Groups of dials, as many next to each other as fit, and every line as wide as the page.
    fn draw_dials(&mut self, a: &mut App, x: f32, top: f32, wide: f32, groups: &[Group], large: bool) -> f32 {
        let u = a.u;
        let (least, dh) = dial_size(a, large);
        let head = font(a.m(12.0, 15.0)).weight(600);
        let (pad, gap) = (12.0 * u, 14.0 * u);
        let titled = groups.iter().any(|g| !g.0.is_empty());
        let hh = if titled { head.size * 1.9 } else { 0.0 };
        let most = (((wide - pad * 2.0) / least).floor() as usize).max(1);
        // How many dials each group has in a row, and which groups share a line.
        let mut lines: Vec<Vec<(usize, usize)>> = vec![];
        let mut room = 0.0;
        for (g, (_, dials)) in groups.iter().enumerate() {
            let per = dials.len().div_ceil(dials.len().div_ceil(most));
            let need = per as f32 * least + pad * 2.0;
            if lines.is_empty() || need > room {
                lines.push(vec![]);
                room = wide;
            }
            room -= need + gap;
            lines.last_mut().unwrap().push((g, per));
        }
        a.ui.row += 1;
        let mut row = a.ui.row;
        let live = self.at.is_some() || groups.iter().all(|g| g.1.iter().all(|d| matches!(d, All(_))));
        let recipe = self.recipe(a);
        let at = self.body.scroll.at;
        let mut y = top;
        for line in lines {
            let dials: usize = line.iter().map(|l| l.1).sum();
            let free = wide - gap * (line.len() - 1) as f32 - pad * 2.0 * line.len() as f32;
            let dw = (free / dials as f32).min(least * 1.75);
            let high = line.iter().map(|(g, per)| hh + groups[*g].1.len().div_ceil(*per) as f32 * dh + pad * 1.6).fold(0.0, f32::max);
            let mut bx = x;
            for (g, per) in line {
                let (title, dials) = groups[g];
                let b = r(bx, y - at, per as f32 * dw + pad * 2.0, high);
                bx += b.w + gap;
                a.g.block(b, 22.0 * u, white(0.05));
                if titled {
                    a.g.text(title, b.x + pad + 8.0 * u, b.y + pad * 0.9, head, b.w, white(0.7));
                }
                for (i, d) in dials.iter().enumerate() {
                    let q = r(b.x + pad + (i % per) as f32 * dw, b.y + pad * 0.8 + hh + (i / per) as f32 * dh, dw, dh);
                    let key = dial_id(*d);
                    a.ui.row = row + (i / per) as u32;
                    let n = self.dials.len() as u32;
                    a.ui.put(&a.g, key, q.grow(-2.0 * u), Act::Tell(DIALS_FROM + n)).alt = Act::Tell(DIALS_FROM + 1000 + n);
                    self.body.at(key, q.y + at - self.top, q.bottom() + at - self.top);
                    self.dials.push(Drawn { dial: *d, at: q, key });
                    if !live {
                        continue;
                    }
                    let held = matches!(self.held, Some(Held::Dial(x, ..) | Held::Keys(x)) if x == *d);
                    let idle = !held
                        && match d {
                            All(k) => self.at.is_some() && !counts(&recipe, *k),
                            Of(k) => self.layer_now(&recipe).is_some_and(|l| !layer_counts(l, *k)),
                        };
                    let look = DialLook {
                        knob: d.knob(),
                        value: self.value(a, *d),
                        start: self.start(a, *d),
                        held,
                        typed: self.typed.as_ref().filter(|t| t.0 == *d).map(|t| t.1.clone()),
                        name: d.knob().name,
                        idle,
                    };
                    draw_dial(a, key, q.grow(-2.0 * u), &look);
                }
            }
            y += high + gap;
            row += 8;
        }
        a.ui.row = row;
        y - top
    }
}
/// Whether turning a dial can be heard right now. The size of a room says nothing while there's no room.
fn counts(r: &Recipe, k: M) -> bool {
    use M::*;
    let on = |k: M| r[k] != k.knob().start;
    match k {
        Keep => on(Pitch),
        LowAt => on(LowGain),
        MidAt | MidWidth => on(MidGain),
        TopAt | TopWidth => on(TopGain),
        HighAt => on(HighGain),
        DriveKind => on(Drive),
        RingAt => on(Ring),
        ChorusRate | ChorusDepth => on(Chorus),
        PhaserRate => on(Phaser),
        TremoloRate => on(Tremolo),
        EchoTime | Repeats | EchoTone | Bounce => on(Echo),
        RoomSize | RoomTime | RoomDark | RoomLate => on(Room) || on(Shimmer),
        _ => true,
    }
}
fn layer_counts(l: &Layer, k: L) -> bool {
    use L::*;
    let on = |k: L| l[k] != k.knob().start;
    match k {
        Detune | Spread => l[Voices] > 1.0,
        GlideTime => on(Glide),
        VibratoRate => on(Vibrato),
        Cutoff | Edge | Sweep => on(Filter),
        SweepTime => on(Filter) && on(Sweep),
        Length | Release => l[Sustain] > 0.0,
        // Only these materials ring in several notes.
        Ratio => matches!(l[Wave] as usize, 4 | 7 | 8),
        _ => true,
    }
}
/// How bright a sound is, in a word.
fn shade_word(hz: f32) -> &'static str {
    match hz {
        h if h < 350.0 => "dark",
        h if h < 900.0 => "warm",
        h if h < 2200.0 => "clear",
        h if h < 4500.0 => "bright",
        _ => "very bright",
    }
}
pub fn index(s: Sound) -> usize {
    SOUNDS.iter().position(|x| x.0 == s).unwrap_or(0)
}

impl Studio {
    fn draw_layers(&mut self, a: &mut App, x: f32, top: f32, wide: f32) -> f32 {
        let u = a.u;
        let recipe = self.recipe(a);
        self.layer = self.layer.min(recipe.layers.len().saturating_sub(1));
        let (gap, ch) = (12.0 * u, a.m(62.0, 86.0));
        let per = ((wide + gap) / (a.m(168.0, 250.0) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (per - 1) as f32) / per as f32;
        let (big, small) = (font(a.m(13.0, 17.5)).weight(600), font(a.m(11.5, 14.5)));
        let at = self.body.scroll.at;
        let count = recipe.layers.len() + (recipe.layers.len() < LAYERS) as usize;
        for i in 0..count {
            let b = r(x + (i % per) as f32 * (cw + gap), top - at + (i / per) as f32 * (ch + gap), cw, ch);
            let key = id(("studio layer", i));
            a.ui.row = 10 + (i / per) as u32;
            self.body.at(key, b.y + at - self.top, b.bottom() + at - self.top);
            let Some(l) = recipe.layers.get(i) else {
                a.ui.put(&a.g, key, b, Act::Tell(LAYER_ADD));
                let k = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.14);
                a.g.frame(b.grow(-0.75), 18.0 * u, 1.5 * u.max(0.8), white(0.18 + 0.3 * k));
                let s = big.size * 1.2;
                let w = a.g.wide("Add a layer", big) + s + 9.0 * u;
                a.g.icon("plus", b.cx() - w / 2.0, b.cy() - s / 2.0, s, 2.2, white(0.85));
                a.g.text("Add a layer", b.cx() - w / 2.0 + s + 9.0 * u, b.cy() - big.size * 0.69, big, cw, white(0.9));
                a.ring(key, b, 18.0 * u);
                continue;
            };
            {
                let s = a.ui.put(&a.g, key, b, Act::Tell(LAYERS_FROM + i as u32));
                s.alt = Act::Tell(LAYER_MORE + i as u32);
                s.first = i == self.layer;
            }
            let on = a.ui.ease(key ^ 5, (i == self.layer) as u8 as f32, 0.16);
            let k = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.14);
            a.g.glass(b, 18.0 * u, mix(GLASS, GLASS_HOT, k), 0.1 + 0.25 * on);
            if on > 0.01 {
                a.g.frame(b.grow(-0.75), 18.0 * u, 1.6 * u.max(0.8), white(0.55 * on));
            }
            let dim = if l.on { 1.0 } else { 0.38 };
            let c = if l.is_wave() { tint(super::listen::shade(super::knobs::note_hz(l[L::Note])), dim) } else { white(0.9 * dim) };
            let rad = ch * 0.27;
            let ix = b.x + 14.0 * u + rad;
            a.g.dot(ix, b.cy(), rad, [c[0], c[1], c[2], 0.24 * dim]);
            let s = rad * 1.05;
            a.g.icon(layer_icon(l), ix - s / 2.0, b.cy() - s / 2.0, s, 2.0, c);
            let tx = ix + rad + 12.0 * u;
            let is = a.m(15.0, 19.0);
            let room = b.right() - tx - is * 2.0 - 40.0 * u;
            let t = a.g.words(&l.name(), big, room);
            let about = if l.is_wave() {
                format!("{}   {}", L::Note.knob().say(l[L::Note]), L::Level.knob().say(l[L::Level]))
            } else {
                L::Level.knob().say(l[L::Level])
            };
            let ty = b.cy() - (t.h + small.size * 1.33) / 2.0;
            a.g.say(&t, tx, ty, white(dim));
            a.g.text(&about, tx, ty + t.h, small, room, white(0.7 * dim));
            for (n, icon, tell) in [(0, "headphones", LAYER_SOLO), (1, if l.on { "eye" } else { "eye-off" }, LAYER_ON)] {
                let q = r(b.right() - 12.0 * u - (2 - n) as f32 * (is + 12.0 * u), b.cy() - is / 2.0, is, is);
                let k = id(("studio layer button", i, n));
                a.ui.put(&a.g, k, q.grow(6.0 * u), Act::Tell(tell + i as u32)).mouse_only = true;
                a.g.icon(icon, q.x, q.y, is, 2.0, white(if a.ui.hot(k) { 1.0 } else { 0.55 }));
            }
            a.ring(key, b, 18.0 * u);
        }
        let mut y = top + count.div_ceil(per) as f32 * (ch + gap) + 4.0 * u;
        a.ui.row = 10 + count.div_ceil(per) as u32;
        let Some(l) = recipe.layers.get(self.layer) else { return y - top };
        if l.is_wave() {
            // The envelope: how loud this layer is from moment to moment.
            let eh = a.m(104.0, 142.0);
            let b = r(x, y - at, wide, eh + 46.0 * u);
            a.g.block(b, 22.0 * u, white(0.05));
            let area = r(b.x + 26.0 * u, b.y + 20.0 * u, b.w - 52.0 * u, eh - 16.0 * u);
            self.envelope_at = area;
            let on = match self.held {
                Some(Held::Corner(i)) => Some(i),
                None if !a.ui.keys => self.corner_under(a, l, a.ui.mouse().0, a.ui.mouse().1),
                _ => None,
            };
            draw_envelope(a, id("studio envelope"), area, l, on);
            let t = font(a.m(11.5, 14.5));
            let say = on.map_or("How loud it is over time. Pull the corners.".to_string(), |i| {
                let (k, up, name) = CORNERS[i];
                format!("{name}  {}{}", k.knob().say(l[k]), up.map_or(String::new(), |k| format!("   Rests at  {}", k.knob().say(l[k]))))
            });
            a.g.text(&say, area.x, area.bottom() + 10.0 * u, t, area.w, white(if on.is_some() { 0.95 } else { 0.6 }));
            y += b.h + 14.0 * u;
        }
        y - top + self.draw_dials(a, x, y, wide, if l.is_wave() { MADE_HERE } else { A_FILE }, false)
    }
    fn corner_under(&self, a: &App, l: &Layer, x: f32, y: f32) -> Option<usize> {
        let held = l[L::Sustain] > 0.0;
        let far = 20.0 * a.px();
        corners(self.envelope_at, l)
            .iter()
            .enumerate()
            .filter(|(i, _)| *i < 3 || held)
            .map(|(i, c)| (i, (c.0 - x).hypot(c.1 - y)))
            .filter(|c| c.1 < far)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|c| c.0)
    }
    fn grip_under(&self, a: &App, rec: &Recipe, x: f32, y: f32) -> Option<usize> {
        let far = 30.0 * a.px();
        (0..GRIPS.len())
            .map(|i| (i, grip_place(self.tone_at, rec, i)))
            .map(|(i, p)| (i, (p.0 - x).hypot(p.1 - y)))
            .filter(|c| c.1 < far)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|c| c.0)
    }
    fn draw_graph(&mut self, a: &mut App, x: f32, top: f32, wide: f32) -> f32 {
        let u = a.u;
        let b = r(x, top - self.body.scroll.at, wide, a.m(170.0, 236.0));
        a.g.block(b, 22.0 * u, white(0.05));
        self.tone_at = b.grow(-1.0);
        let recipe = self.recipe(a);
        let held = match self.held {
            Some(Held::Grip(i)) => Some(i),
            None if !a.ui.keys && b.has(a.ui.mouse().0, a.ui.mouse().1) => self.grip_under(a, &recipe, a.ui.mouse().0, a.ui.mouse().1),
            _ => None,
        }
        // With the keys, the point that belongs to the dial you're on.
        .or_else(|| {
            self.dials.iter().find(|d| a.ui.lit(d.key)).and_then(|d| {
                GRIPS.iter().position(|g| {
                    d.dial == All(g.at) || g.gain.is_some_and(|k| d.dial == All(k)) || g.width.is_some_and(|k| d.dial == All(k))
                })
            })
        });
        let empty = vec![];
        let spectrum = self.at.and_then(|i| self.made[i].as_ref()).and_then(|m| m.look.as_ref()).map_or(&empty, |l| &l.curve);
        draw_tone(a, id("studio tone"), self.tone_at, &recipe, spectrum, held);
        b.h + 14.0 * u
    }
    fn draw_sets(&mut self, a: &mut App, x: f32, top: f32, wide: f32) -> f32 {
        let u = a.u;
        let saved = a.bench.sets();
        let mut l: Vec<(String, String, &'static str, bool)> =
            vec![("As they came".into(), "Like the menu of a console.".into(), "house", !a.bench.any_changed())];
        const ICONS: [&str; 10] =
            ["cloud", "gem", "tree-pine", "music", "guitar", "rocket", "droplet", "settings", "file-text", "gamepad-2"];
        l.extend(PACKS.iter().zip(ICONS).map(|(p, i)| (p.name.to_string(), p.about.to_string(), i, a.bench.set == p.name)));
        l.extend(saved.iter().map(|s| (s.0.clone(), "One of yours.".into(), "star", a.bench.set == s.0)));
        l.push(("Open a set…".into(), "From a file somebody gave you.".into(), "folder-open", false));
        let (gap, ch) = (12.0 * u, a.m(82.0, 112.0));
        let per = ((wide + gap) / (a.m(210.0, 316.0) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (per - 1) as f32) / per as f32;
        let (big, small) = (font(a.m(14.0, 19.0)).weight(600), font(a.m(11.5, 14.5)).lines(2).height(1.3));
        let at = self.body.scroll.at;
        for (i, (name, about, icon, on)) in l.iter().enumerate() {
            let key = id(("studio set", i));
            let b = r(x + (i % per) as f32 * (cw + gap), top - at + (i / per) as f32 * (ch + gap), cw, ch);
            a.ui.row = 10 + (i / per) as u32;
            {
                let s = a.ui.put(&a.g, key, b, Act::Tell(SETS_FROM + i as u32));
                s.first = *on;
                if i > PACKS.len() && i <= PACKS.len() + saved.len() {
                    s.alt = Act::Tell(SETS_FROM + 1000 + i as u32);
                }
            }
            self.body.at(key, b.y + at - self.top, b.bottom() + at - self.top);
            let k = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.14);
            let sel = a.ui.ease(key ^ 5, *on as u8 as f32, 0.2);
            a.g.glass(b, 18.0 * u, mix(GLASS, GLASS_HOT, k), 0.1 + 0.3 * sel);
            let c = tint((i as f32 / (l.len() - 1).max(1) as f32 * 1.0).min(1.0), 1.0);
            let rad = a.m(17.0, 25.0);
            let ix = b.x + 16.0 * u + rad;
            a.g.lamp(ix, b.cy(), rad * 2.4, [c[0], c[1], c[2], 0.14 + 0.2 * k.max(sel)]);
            a.g.dot(ix, b.cy(), rad, [c[0], c[1], c[2], 0.22 + 0.6 * sel]);
            let s = rad * 0.98;
            a.g.icon(icon, ix - s / 2.0, b.cy() - s / 2.0, s, 2.0, mix(c, INK, sel));
            let tx = ix + rad + 15.0 * u;
            let room = b.right() - tx - 16.0 * u;
            let (t, d) = (a.g.words(name, big, room), a.g.words(about, small, room));
            let ty = b.cy() - (t.h + d.h) / 2.0;
            a.g.say(&t, tx, ty, white(1.0));
            a.g.say(&d, tx, ty + t.h, QUIET);
            a.ring(key, b, 18.0 * u);
        }
        l.len().div_ceil(per) as f32 * (ch + gap)
    }

    /* ---------- Doing ---------- */

    fn tabs(&self) -> &'static [Tab] {
        if self.at.is_some() { &TABS } else { &ALL_TABS }
    }
    fn tab_now(&self) -> usize {
        if self.at.is_some() { self.tab } else { self.all_tab }
    }
    fn go_tab(&mut self, a: &mut App, n: usize) {
        self.let_go(a);
        self.typed = None;
        if n != self.tab_now() {
            a.sound(Sound::Section);
        }
        if self.at.is_some() {
            self.tab = n
        } else {
            self.all_tab = n
        }
        self.body.scroll.to = 0.0;
        a.ui.want = Some(id(("studio tabs", n)));
    }
    fn here(&self, a: &App) -> Option<Dial> {
        self.dials.iter().find(|d| d.key == a.ui.focus).map(|d| d.dial)
    }
    fn pressed(&mut self, a: &mut App, d: Dial, keys: bool) {
        let k = d.knob();
        match k.unit {
            Unit::Switch => {
                let v = self.value(a, d);
                self.before.clear();
                self.turn(a, d, 1.0 - v.round(), false);
                self.let_go(a);
            }
            Unit::Choice(l) => {
                let now = self.value(a, d).round() as usize;
                let mut o = Options::new(k.name, a.options_place(false));
                for (i, n) in l.iter().enumerate() {
                    let icon = if i == now {
                        "check"
                    } else if d == Of(L::Wave) {
                        WAVE_ICONS[i]
                    } else {
                        "circle"
                    };
                    o.add(icon, n, move |a| {
                        a.in_studio(|s, a| {
                            s.before.clear();
                            s.turn(a, d, i as f32, false);
                            s.let_go(a);
                        })
                    });
                }
                a.open(o);
            }
            _ if keys => {
                self.before.clear();
                self.held = Some(Held::Keys(d));
                a.ui.moving = true;
            }
            _ => {}
        }
    }
    fn reset_dial(&mut self, a: &mut App, d: Dial) {
        let v = self.start(a, d);
        self.before.clear();
        if self.at.is_none()
            && let All(m) = d
        {
            let l = (0..COUNT).map(|i| (i, Some(a.bench.recipe(i).with(m, a.bench.base(i)[m])))).collect();
            a.bench.change(l, &format!("{} of all sounds", d.knob().name), None);
            self.play = true;
            self.remake(a, &(0..COUNT).collect::<Vec<_>>());
        } else {
            self.turn(a, d, v, false);
        }
        self.let_go(a);
    }
    fn dial_menu(&mut self, a: &mut App, d: Dial) {
        let (k, v, start) = (d.knob(), self.value(a, d), self.start(a, d));
        let mut o = Options::new(k.name, a.options_place(false));
        if (v - start).abs() > 1e-6 {
            o.add("rotate-ccw", &format!("Back to {}", k.say(start)), move |a| a.in_studio(|s, a| s.reset_dial(a, d)));
        }
        if !matches!(k.unit, Unit::Switch | Unit::Choice(_)) {
            o.add("hash", "Type a number", move |a| {
                a.in_studio(|s, a| {
                    s.typed = Some((d, String::new()));
                    a.ui.want = Some(dial_id(d));
                })
            });
        }
        if let (Some(_), All(m)) = (self.at, d) {
            o.add("copy", "The same on all sounds", move |a| {
                let l = (0..COUNT).map(|i| (i, Some(a.bench.recipe(i).with(m, v)))).collect();
                a.bench.change(l, &format!("{} the same on all sounds", m.knob().name), None);
                a.in_studio(|s, a| s.remake(a, &(0..COUNT).collect::<Vec<_>>()));
                a.toasts.plain(format!("{} is {} on all sounds now.", m.knob().name, m.knob().say(v)));
            });
        }
        if !o.is_empty() {
            a.open(o);
        }
    }
    /// The note the sound seems to have, so a new layer is in tune with it.
    fn note_now(&self) -> Option<f32> {
        let m = self.made[self.at?].as_ref()?;
        let hz = super::listen::note(&super::effects::points(&m.pcm, m.gain))?;
        Some((69.0 + 12.0 * (hz / 440.0).log2()).round().within(L::Note.knob().min, L::Note.knob().max))
    }
    pub fn add_layer(&mut self, a: &mut App, l: Layer) {
        let Some(i) = self.at else { return };
        if a.bench.recipe(i).layers.len() >= LAYERS {
            a.toasts.problem(format!("A sound can have up to {LAYERS} layers. Take one away first."));
            return;
        }
        self.tab = LAYER;
        self.layer = a.bench.recipe(i).layers.len();
        let say = format!("A layer more: {}", l.name());
        self.change(a, &say, None, |r| r.layers.push(l.clone()));
        a.ui.want = Some(id(("studio layer", self.layer)));
    }
    /// Asks what a layer is made of, and does something with the answer.
    fn ask_material(&self, a: &mut App, title: &str, then: impl Fn(&mut Studio, &mut App, String, usize) + Copy + 'static) {
        let box_ = Chooser::new("studio material", title, 860.0, (152.0, 116.0), move |_, _| {
            let mut l: Vec<Cell> = WAVES
                .iter()
                .enumerate()
                .map(|(i, n)| Cell {
                    key: id(("material", i)),
                    title: n.to_string(),
                    icon: WAVE_ICONS[i],
                    act: act(move |a| {
                        a.close(true);
                        a.in_studio(|s, a| then(s, a, "wave".into(), i));
                    }),
                    ..Default::default()
                })
                .collect();
            l.push(Cell {
                key: id("material menu"),
                title: "A sound of the menu".into(),
                icon: "volume-2",
                act: act(move |a| {
                    a.close(true);
                    let c = Chooser::new("studio sound", "Which sound?", 860.0, (152.0, 96.0), move |_, _| {
                        (0..COUNT)
                            .map(|i| Cell {
                                key: id(("material sound", i)),
                                title: sound_name(i),
                                icon: "play",
                                act: act(move |a| {
                                    a.close(true);
                                    a.in_studio(|s, a| then(s, a, format!("made:{}", SOUNDS[i].1.name), 0));
                                }),
                                ..Default::default()
                            })
                            .collect()
                    });
                    a.open(c);
                }),
                ..Default::default()
            });
            l.push(Cell {
                key: id("material file"),
                title: "A file of yours…".into(),
                icon: "folder-open",
                act: act(move |a| {
                    a.close(true);
                    if let Some(from) = a.choose_layer_file() {
                        a.in_studio(|s, a| then(s, a, from.clone(), 0));
                    }
                }),
                ..Default::default()
            });
            l
        });
        a.open(box_);
    }
    fn new_layer(&mut self, a: &mut App, from: String, wave: usize) {
        let l = if from == "wave" {
            let ms = self.at.and_then(|i| self.made[i].as_ref()).and_then(|m| m.look.as_ref()).map_or(180.0, |l| l.heard.ms);
            Layer::wave(wave, self.note_now().unwrap_or(81.0)).with(L::Decay, L::Decay.knob().tidy((ms * 0.9).within(20.0, 4000.0)))
        } else {
            Layer::sample(from)
        };
        self.add_layer(a, l.with(L::Level, -6.0));
    }
    fn layer_menu(&mut self, a: &mut App, n: usize) {
        let Some(l) = self.recipe(a).layers.get(n).cloned() else { return };
        self.layer = n;
        let mut o = Options::new(&l.name(), a.options_place(false));
        o.add("headphones", "Hear only this one", move |a| a.in_studio(|s, a| s.solo(a, n)));
        o.add(if l.on { "eye-off" } else { "eye" }, if l.on { "Switch it off" } else { "Switch it on" }, move |a| {
            a.in_studio(|s, a| s.switch_layer(a, n))
        });
        o.add("shuffle", "Make it of something else…", move |a| {
            a.in_studio(|s, a| {
                s.layer = n;
                s.ask_material(a, "What should it be made of?", |s, a, from, wave| {
                    let n = s.layer;
                    s.change(a, "Made of something else", None, |r| {
                        if let Some(l) = r.layers.get_mut(n) {
                            l.from = from.clone();
                            l[L::Wave] = wave as f32;
                        }
                    });
                });
            });
        });
        o.add("copy", "Another one like it", move |a| {
            a.in_studio(|s, a| {
                if let Some(l) = s.recipe(a).layers.get(n).cloned() {
                    s.add_layer(a, l);
                }
            })
        });
        o.gap();
        o.add("trash-2", "Take it away", move |a| {
            a.in_studio(|s, a| {
                s.layer = n.saturating_sub(1);
                s.change(a, "A layer less", None, |r| {
                    if n < r.layers.len() {
                        r.layers.remove(n);
                    }
                });
            })
        });
        a.open(o);
    }
    fn solo(&mut self, a: &mut App, n: usize) {
        if let Some(i) = self.at {
            let mut r = a.bench.recipe(i);
            if let Some(l) = r.layers.get_mut(n) {
                l.on = true;
            }
            a.bench.try_out(2000, i, r, Some(n));
        }
    }
    fn switch_layer(&mut self, a: &mut App, n: usize) {
        self.change(a, "A layer on or off", None, |r| {
            if let Some(l) = r.layers.get_mut(n) {
                l.on = !l.on;
            }
        });
    }
    fn menu(&mut self, a: &mut App) {
        let mut o = Options::new(&self.at.map_or("All sounds".to_string(), sound_name), a.options_place(true));
        if let Some(i) = self.at {
            o.add("copy", "Copy this sound", move |a| a.in_studio(|s, a| s.copy(a)));
            if self.copied.is_some() {
                o.add("clipboard-paste", "Paste the copied sound here", move |a| a.in_studio(|s, a| s.paste(a)));
            }
            o.add("folder-open", "Use a file of yours instead…", move |a| {
                if let Some(from) = a.choose_layer_file() {
                    a.in_studio(|s, a| s.change(a, "A file of yours", None, |r| r.layers = vec![Layer::sample(from.clone())]))
                }
            });
            o.gap();
            o.add("download", "Save it as a WAV file", move |a| a.in_studio(|s, a| s.export(a, &[i])));
        } else {
            o.add("download", "Save all as WAV files", |a| a.in_studio(|s, a| s.export(a, &(0..COUNT).collect::<Vec<_>>())));
        }
        o.add("save", "Save all sounds as a set…", |a| a.name_sound_set());
        a.open(o);
    }
    fn copy(&mut self, a: &mut App) {
        if let Some(i) = self.at {
            self.copied = Some(a.bench.recipe(i));
            a.toasts.with("copy", format!("Copied {}. Go to another sound and press Ctrl+V.", sound_name(i)), Act::None);
        }
    }
    fn paste(&mut self, a: &mut App) {
        match (self.copied.clone(), self.at) {
            (Some(c), Some(_)) => self.change(a, "Pasted a sound", None, |r| *r = c.clone()),
            _ => a.sound(Sound::End),
        }
    }
    fn export(&mut self, a: &mut App, l: &[usize]) {
        let l: Vec<(usize, Arc<Vec<u8>>, f32)> =
            l.iter().filter_map(|i| self.made[*i].as_ref().map(|m| (*i, m.pcm.clone(), m.gain))).collect();
        match a.bench.export(&l) {
            Ok(d) => {
                a.sound(Sound::Saved);
                a.toasts.with(
                    "download",
                    if l.len() == 1 {
                        format!("Saved {}.wav. Press here to see it.", SOUNDS[l[0].0].1.name)
                    } else {
                        format!("Saved {} WAV files. Press here to see them.", l.len())
                    },
                    act(move |a| {
                        a.os.open(&d.to_string_lossy(), "");
                    }),
                );
            }
            Err(e) => a.toasts.problem(format!("It couldn't be saved: {}.", crate::change::why(&e))),
        }
    }
    /// What all sounds are now, to mix with what comes next.
    fn what_was(&self, a: &App) -> (String, Vec<Recipe>) {
        let name = match (a.bench.set.as_str(), a.bench.any_changed()) {
            ("", true) => "Your mix",
            ("", false) => "As they came",
            (n, _) => n,
        };
        (name.to_string(), (0..COUNT).map(|i| a.bench.recipe(i)).collect())
    }
    fn press_set(&mut self, a: &mut App, n: usize) {
        let saved = a.bench.sets();
        self.let_go(a);
        let was = self.what_was(a);
        match n {
            0 => a.bench.take(Default::default(), ""),
            _ if n <= PACKS.len() => a.bench.take_pack(n - 1),
            _ => match saved.get(n - PACKS.len() - 1) {
                Some(s) => {
                    if a.bench.take_file(&s.1).is_none() {
                        a.toasts.problem(format!("{} can't be read.", s.0));
                        return;
                    }
                }
                None => {
                    let Some(f) =
                        a.os.choose("Open a set of sounds", false, &[("Sets of sounds", "*.json")], false, None).into_iter().next()
                    else {
                        return;
                    };
                    self.open_set(a, &f);
                    return;
                }
            },
        }
        self.take(a);
        self.mix_from(a, was);
    }
    fn open_set(&mut self, a: &mut App, f: &str) {
        let was = self.what_was(a);
        match a.bench.take_file(Path::new(f)) {
            Some(n) => {
                self.at = None;
                a.toasts.plain(format!("These are the sounds of {n}."));
                self.take(a);
                self.mix_from(a, was);
            }
            None => a.toasts.problem("That file isn't a set of sounds."),
        }
    }
    fn set_menu(&mut self, a: &mut App, n: usize) {
        let Some((name, p)) = a.bench.sets().get(n - PACKS.len() - 1).cloned() else { return };
        let mut o = Options::new(&name, a.options_place(false));
        let q = p.clone();
        o.add("folder-open", "Show its file, to share it", move |a| a.os.reveal(&q));
        o.add("trash-2", "Delete this set", move |a| {
            // It's kept beside the others until the app is closed, so it can come back.
            let gone = p.with_extension("gone");
            if std::fs::rename(&p, &gone).is_ok() {
                a.bench.sets_changed();
                a.ui.moving = true;
                let p = p.clone();
                a.undo_with(format!("The set {name} is back."), move |a| {
                    a.bench.sets_changed();
                    std::fs::rename(&gone, &p).is_ok()
                });
                a.toasts.plain("Deleted. Ctrl+Z brings it back.");
            }
        });
        a.open(o);
    }
    fn arrow(&mut self, a: &mut App, dx: i32, dy: i32) -> bool {
        if !self.beside {
            return false;
        }
        let list = (0..=COUNT).find(|n| row_id(*n) == a.ui.focus);
        if let Some(n) = list {
            match (dx, dy) {
                (0, _) => {
                    let to = n as i32 + dy;
                    if to < 0 {
                        a.ui.set(id("page back"));
                        a.sound(Sound::Move);
                    } else if to as usize > COUNT {
                        a.sound(Sound::End);
                    } else {
                        a.ui.set(row_id(to as usize));
                        self.choose(a, to as usize);
                    }
                }
                (1, _) => {
                    let to = if self.was != 0 && a.ui.spot(self.was).is_some() { self.was } else { id(("studio card", PLAY)) };
                    a.ui.set(to);
                    a.sound(Sound::Move);
                }
                _ => a.sound(Sound::End),
            }
            return true;
        }
        // On the right side, down never leads into the list, and left does when there's nothing else.
        let to = a.ui.step(dx, dy).filter(|t| (0..=COUNT).all(|n| row_id(n) != *t));
        match to {
            Some(t) => {
                a.ui.set(t);
                a.sound(Sound::Move);
            }
            None if dx < 0 && a.ui.focus != id("page back") => {
                self.was = a.ui.focus;
                a.ui.set(row_id(self.at.map_or(0, |i| i + 1)));
                a.sound(Sound::Move);
            }
            None => a.sound(Sound::End),
        }
        true
    }
    /// The keys while a number is being typed. False: it has nothing to do with it.
    fn type_key(&mut self, a: &mut App, p: Press) -> bool {
        let Some((d, mut t)) = self.typed.take() else { return false };
        match p.key {
            Key::Char(c) if c.is_ascii_digit() || matches!(c, '.' | ',' | 'k') => t.push(if c == ',' { '.' } else { c }),
            Key::Char('-' | '−') => t = t.strip_prefix('-').map_or(format!("-{t}"), str::to_string),
            Key::Back => {
                if t.pop().is_none() {
                    return true;
                }
            }
            Key::Enter => {
                let (n, by) = t.strip_suffix('k').map_or((t.as_str(), 1.0), |n| (n, 1000.0));
                match n.parse::<f32>() {
                    Ok(v) => {
                        self.before.clear();
                        self.turn(a, d, v * by, false);
                        self.let_go(a);
                    }
                    Err(_) => a.sound(Sound::Cancel),
                }
                return true;
            }
            Key::Esc => {
                a.sound(Sound::Cancel);
                return true;
            }
            _ => return false,
        }
        if t.len() < 9 {
            self.typed = Some((d, t));
        }
        a.ui.moving = true;
        true
    }
}
fn layer_icon(l: &Layer) -> &'static str {
    match l.from.split_once(':') {
        None => WAVE_ICONS[(l[L::Wave].round() as usize).min(WAVE_ICONS.len() - 1)],
        Some(("made", _)) => "volume-2",
        _ => "file-audio",
    }
}
impl App {
    fn choose_layer_file(&mut self) -> Option<String> {
        let f = self
            .os
            .choose("Choose a sound", false, &[("Sounds", "*.wav;*.mp3;*.m4a;*.flac;*.wma;*.aac;*.aiff")], false, None)
            .into_iter()
            .next()?;
        let from = self.bench.bring(Path::new(&f));
        if from.is_none() {
            self.toasts.problem("That sound can't be read here.");
        }
        from
    }
    pub fn name_sound_set(&mut self) {
        let f = Form::new("sound set", "Save these sounds as a set", "Save").field("What's it called?", 1).says(|a, f| {
            let t = f.text(0).trim().to_lowercase();
            if a.bench.sets().iter().any(|s| s.0.to_lowercase() == t) {
                "There's one with this name already. It will be replaced.".into()
            } else {
                "One file with everything in it, also to give to somebody else.".into()
            }
        });
        self.open(f.save(|a, f| match a.bench.save_set(f.text(0)) {
            Ok(p) => {
                a.s.dirty = true;
                a.sound(Sound::Saved);
                a.toasts.with("save", format!("Saved the set {}. Press here to see its file.", a.bench.set), act(move |a| a.os.reveal(&p)));
                Ok(())
            }
            Err(e) => Err(format!("It couldn't be saved: {}.", crate::change::why(&e))),
        }));
    }
}
impl View for Studio {
    fn name(&self) -> &'static str {
        "studio"
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("ribbons", "Sound studio".into(), Some(7)))
    }
    fn typing(&self) -> bool {
        self.typed.is_some() || self.say.on
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        let done = Done::Press(Press::of(Key::Enter), "Do it".into());
        self.say.on.then(|| Writes { at_once: false, by_press: true, done, ..Writes::find(&mut self.say.field) })
    }
    fn text(&mut self, a: &mut App, t: &str) {
        self.say_text(a, t);
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if self.typed.is_some() {
            return vec![(Cap::Open, "Done"), (Cap::Back, "Cancel")];
        }
        if matches!(self.held, Some(Held::Keys(_))) {
            return vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Turn"), (Cap::Open, "Let go")];
        }
        if self.say.on {
            return vec![(Cap::Open, "Do it"), (Cap::Back, "Back")];
        }
        if a.ui.focus == id("studio mix") {
            return vec![(Cap::Text("←"), ""), (Cap::Text("→"), "How much"), (Cap::Back, "Back")];
        }
        let mut l = match self.here(a) {
            Some(d) if d.knob().unit == Unit::Switch => vec![(Cap::Open, "Switch")],
            Some(_) => vec![(Cap::Open, "Turn"), (Cap::Options, "Options")],
            None => vec![(Cap::Open, "Choose")],
        };
        if a.pad.is_none() {
            l.push((Cap::Text("Space"), "Play"));
        }
        if self.at.is_some_and(|i| a.bench.changed(i)) {
            l.push((Cap::Tick, "Before"));
        }
        l.extend([(Cap::Left, ""), (Cap::Right, "Other page"), (Cap::Back, "Back")]);
        l
    }
    fn changed(&mut self, a: &mut App) {
        a.ui.moving = true;
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(row_id(self.at.map_or(0, |i| i + 1)));
            for i in 0..COUNT {
                a.bench.make(i, true);
            }
            self.ask_first(a);
        }
        self.listen(a);
        self.say.on = false;
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons: Vec<(Option<&'static str>, String, Act)> =
            vec![(Some("undo-2"), String::new(), Act::Tell(UNDO)), (Some("redo-2"), String::new(), Act::Tell(REDO))];
        if a.bench.any_changed() {
            buttons.push((Some("save"), "Save as a set".into(), act(|a| a.name_sound_set())));
        }
        let mut y = a.page_head("Sound studio", "", buttons);
        a.ui.fallback = row_id(self.at.map_or(0, |i| i + 1));
        self.beside = w > 940.0 * a.dpi;
        let mut x = edge;
        if self.beside {
            let wide = a.m(188.0, 292.0);
            self.draw_list(a, edge, y, wide);
            x += wide + 24.0 * u;
        } else {
            let l: Vec<Choice> = (0..=COUNT)
                .map(|n| {
                    (
                        None,
                        if n == 0 { "All".into() } else { sound_name(n - 1) },
                        self.at.map_or(0, |i| i + 1) == n,
                        Act::Tell(SOUNDS_FROM + n as u32),
                    )
                })
                .collect();
            a.ui.row = 3;
            y += a.choices("studio sounds", edge, y, w - edge * 2.0, &l) + 14.0 * u;
        }
        let wide = w - edge - x;
        let high = ((h - y) * 0.29).within(a.m(160.0, 218.0), a.m(230.0, 320.0));
        self.draw_card(a, r(x, y, wide, high));
        y += high + 16.0 * u;
        a.ui.row = 5;
        let (tabs, now) = (self.tabs(), self.tab_now());
        let l: Vec<Choice> =
            tabs.iter().enumerate().map(|(i, t)| (Some(t.icon), t.name.to_string(), i == now, Act::Tell(TABS_FROM + i as u32))).collect();
        y += a.choices("studio tabs", x, y, wide, &l) + 11.0 * u;
        let t = font(a.m(12.5, 16.0));
        let about = self
            .dials
            .iter()
            .find(|d| a.ui.hot(d.key))
            .or_else(|| self.dials.iter().find(|d| a.ui.lit(d.key)))
            .map_or(tabs[now].about, |d| d.dial.knob().hint);
        a.g.text(about, x, y, t, wide, QUIET);
        y += t.size * 1.35 + 14.0 * u;
        self.top = y;
        self.body.follow(a, h - y);
        self.body.scroll.step(&mut a.ui, self.tall - (h - y));
        self.body.begin(a, y);
        self.tone_at = R::default();
        self.envelope_at = R::default();
        a.ui.row = 10;
        let mut all = 2.0 * u;
        if self.at.is_some() {
            match self.tab {
                IDEAS => {
                    self.dials.clear();
                    all += self.draw_ideas(a, x, y + all, wide);
                }
                LAYER => {
                    self.dials.clear();
                    all += self.draw_layers(a, x, y + all, wide);
                }
                n => {
                    if n == TONE {
                        all += self.draw_graph(a, x, y + all, wide);
                    }
                    self.dials.clear();
                    all += self.draw_dials(a, x, y + all, wide, TABS[n].groups, n == SIMPLE);
                }
            }
        } else {
            self.dials.clear();
            match self.all_tab {
                SETS => {
                    all += self.draw_mix(a, x, y + all, wide);
                    all += self.draw_sets(a, x, y + all, wide);
                }
                AT_ONCE => {
                    all += self.draw_words(a, x, y + all, wide) + 14.0 * u;
                    all += self.draw_dials(a, x, y + all, wide, ALL_TABS[AT_ONCE].groups, true);
                }
                _ => all += self.draw_check(a, x, y + all, wide),
            }
        }
        self.tall = all + 96.0 * u;
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let i = |from: u32| (n - from) as usize;
        match n {
            PLAY => self.play_now(a),
            ORIGINAL => self.play_first(a),
            UNDO | REDO => self.undo(a, n == UNDO),
            MORE => self.menu(a),
            AGAIN => {
                if let Some(s) = self.at {
                    let gap = self.made[s].as_ref().map_or(0.3, |m| m.secs() as f64).within(0.18, 0.9) * 0.85;
                    self.run = (0..7).map(|k| (a.t + 0.05 + k as f64 * gap, s, Some((0.0, 0.0)))).collect();
                    a.ui.moving = true;
                }
            }
            RESET => {
                if let Some(s) = self.at {
                    a.bench.change(vec![(s, None)], &format!("{} as it came", sound_name(s)), None);
                    self.play = true;
                    self.remake(a, &[s]);
                }
            }
            100..200 => self.go_tab(a, i(TABS_FROM)),
            200..300 => self.choose(a, i(SOUNDS_FROM)),
            300..400 => {
                if let Some(d) = self.dials.get(i(DIALS_FROM)).cloned() {
                    self.pressed(a, d.dial, true);
                }
            }
            400..410 => {
                self.layer = i(LAYERS_FROM);
                a.sound(Sound::Choose);
            }
            410..420 => self.switch_layer(a, i(LAYER_ON)),
            420..430 => self.solo(a, i(LAYER_SOLO)),
            430..440 => self.layer_menu(a, i(LAYER_MORE)),
            LAYER_ADD => self.ask_material(a, "What should the new layer be made of?", |s, a, from, wave| s.new_layer(a, from, wave)),
            500..1000 => self.press_set(a, i(SETS_FROM)),
            1300..1400 => {
                if let Some(d) = self.dials.get(i(DIALS_FROM + 1000)).cloned() {
                    self.dial_menu(a, d.dial);
                }
            }
            1500..2000 => self.set_menu(a, i(SETS_FROM + 1000)),
            SAY.. => self.idea(a, n),
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.typed.is_some() && self.type_key(a, p) {
            return true;
        }
        if let Some(did) = self.say_key(a, p) {
            return did;
        }
        if a.ui.focus == id("studio mix") && p.plain() && matches!(p.key, Key::Left | Key::Right) {
            self.mix_step(a, p.key == Key::Right);
            return true;
        }
        if let Some(Held::Keys(d)) = self.held {
            let big = p.shift || p.again;
            match p.key {
                Key::Left | Key::Down => self.nudge(a, d, false, big),
                Key::Right | Key::Up => self.nudge(a, d, true, big),
                Key::Home | Key::End => self.turn(a, d, if p.key == Key::Home { d.knob().min } else { d.knob().max }, true),
                Key::Enter | Key::Esc => {
                    if !p.again {
                        self.let_go(a);
                        a.sound(Sound::Choose);
                    }
                }
                _ => self.let_go(a),
            }
            if matches!(p.key, Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End | Key::Enter | Key::Esc) {
                return true;
            }
        }
        if p.ctrl && !p.alt {
            match p.key {
                Key::Char('z') => self.undo(a, !p.shift),
                Key::Char('y') => self.undo(a, false),
                Key::Char('c') => self.copy(a),
                Key::Char('v') => self.paste(a),
                Key::Char('s') => a.name_sound_set(),
                _ => return false,
            }
            return true;
        }
        if !p.plain() {
            return false;
        }
        if let Some(d) = self.here(a) {
            let turns = !matches!(d.knob().unit, Unit::Switch);
            match p.key {
                Key::Char('+' | '=') | Key::PageDown if turns => {
                    self.nudge(a, d, true, p.shift || p.again);
                    return true;
                }
                Key::Char('-' | '−') | Key::PageUp if turns => {
                    self.nudge(a, d, false, p.shift || p.again);
                    return true;
                }
                Key::Back | Key::Delete => {
                    self.reset_dial(a, d);
                    return true;
                }
                Key::Char(c) if c.is_ascii_digit() && turns => {
                    self.typed = Some((d, c.to_string()));
                    a.ui.moving = true;
                    return true;
                }
                _ => {}
            }
        }
        match p.key {
            Key::Left => return self.arrow(a, -1, 0),
            Key::Right => return self.arrow(a, 1, 0),
            Key::Up => return self.arrow(a, 0, -1),
            Key::Down => return self.arrow(a, 0, 1),
            _ => {}
        }
        match p.key {
            Key::Space if !p.again => self.play_now(a),
            Key::Char('x' | 'b') if !p.again => self.play_first(a),
            Key::Char('q' | 'e') if !p.again => {
                let n = self.tabs().len();
                self.go_tab(a, (self.tab_now() + if p.key == Key::Char('q') { n - 1 } else { 1 }) % n);
            }
            Key::Delete if a.ui.focus == id(("studio layer", self.layer)) && self.recipe(a).layers.len() > self.layer => {
                let n = self.layer;
                self.layer = n.saturating_sub(1);
                self.change(a, "A layer less", None, |r| {
                    r.layers.remove(n);
                });
            }
            _ => return page_key(a, &mut self.body, p),
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        if self.say_mouse(a, &m) {
            return true;
        }
        match m {
            Mouse::Down(x, y) => {
                self.typed = None;
                self.pulled = false;
                let recipe = self.recipe(a);
                if let Some(n) = self.trim_under(a, &recipe, x, y) {
                    self.held = Some(Held::Trim(n));
                    return true;
                }
                if self.wave_at.has(x, y) {
                    match self.at {
                        Some(_) => self.play_now(a),
                        // In the row of all sounds you go to the one you press.
                        None => return false,
                    }
                    return true;
                }
                if y < self.top || y > a.g.h - 40.0 * a.u {
                    return false;
                }
                if self.at.is_none()
                    && self.all_tab == SETS
                    && let Some(b) = self.mix.as_ref().map(|m| m.at).filter(|b| b.grow(18.0 * a.u).has(x, y))
                {
                    a.ui.set(id("studio mix"));
                    self.held = Some(Held::Mix);
                    self.mix_to(a, (x - b.x) / b.w);
                    return true;
                }
                if self.tone_at.has(x, y)
                    && let Some(n) = self.grip_under(a, &recipe, x, y)
                {
                    self.held = Some(Held::Grip(n));
                    return true;
                }
                if self.envelope_at.w > 0.0
                    && let Some(n) = self.layer_now(&recipe).and_then(|l| self.corner_under(a, l, x, y))
                {
                    self.held = Some(Held::Corner(n));
                    return true;
                }
                if let Some(d) = self.dials.iter().find(|d| d.at.has(x, y)).cloned() {
                    a.ui.set(d.key);
                    let twice = self.clicked.1 == d.key && a.t - self.clicked.0 < 0.4;
                    self.clicked = (a.t, d.key);
                    if twice && !matches!(d.dial.knob().unit, Unit::Switch | Unit::Choice(_)) {
                        self.clicked.1 = 0;
                        self.reset_dial(a, d.dial);
                        return true;
                    }
                    self.before.clear();
                    self.held = Some(Held::Dial(d.dial, (x, y), d.dial.knob().place(self.value(a, d.dial))));
                    a.ui.moving = true;
                    return true;
                }
                false
            }
            Mouse::Move(x, y) => {
                let recipe = self.recipe(a);
                match self.held {
                    Some(Held::Dial(d, from, place)) => {
                        let by = (from.1 - y) + (x - from.0);
                        if !self.pulled && by.abs() < 3.0 * a.px() {
                            return true;
                        }
                        self.pulled = true;
                        let k = d.knob();
                        if !matches!(k.unit, Unit::Switch | Unit::Choice(_)) {
                            let v = k.tidy(k.value((place + by / (240.0 * a.px())).within(0.0, 1.0)));
                            if v != self.value(a, d) {
                                self.turn(a, d, v, true);
                            }
                        }
                    }
                    Some(Held::Mix) => {
                        if let Some(b) = self.mix.as_ref().map(|m| m.at) {
                            self.mix_to(a, (x - b.x) / b.w);
                        }
                    }
                    Some(Held::Grip(n)) => {
                        let (g, b) = (&GRIPS[n], self.tone_at);
                        let at = g.at.knob().tidy(hz_at(b, x).within(g.at.knob().min, g.at.knob().max));
                        let at = match (n, x) {
                            (0, x) if x <= b.x + 2.0 => g.at.knob().start,
                            (5, x) if x >= b.right() - 2.0 => g.at.knob().start,
                            _ => at,
                        };
                        let up = g.gain.map(|k| (k, k.knob().tidy(gain_at(b, y).within(k.knob().min, k.knob().max))));
                        self.change(a, g.name, Some(id(("grip", n))), |r| {
                            r[g.at] = at;
                            if let Some((k, v)) = up {
                                r[k] = v;
                            }
                        });
                    }
                    Some(Held::Corner(n)) => {
                        if let Some(l) = self.layer_now(&recipe) {
                            let b = self.envelope_at;
                            let (k, up, name) = CORNERS[n];
                            let v = k.knob().tidy(corner_at(b, l, n, x).within(k.knob().min, k.knob().max));
                            let rest = up.map(|k| (k, k.knob().tidy(((b.bottom() - y) / b.h * 100.0).within(0.0, 100.0))));
                            let at = self.layer;
                            self.change(a, name, Some(id(("corner", n))), |r| {
                                if let Some(l) = r.layers.get_mut(at) {
                                    l[k] = v;
                                    if let Some((k, v)) = rest {
                                        l[k] = v;
                                    }
                                }
                            });
                        }
                    }
                    Some(Held::Trim(n)) => {
                        let ms = self.wave.secs * 1000.0;
                        let t = ((x - self.wave_at.x) / self.wave_at.w).within(0.0, 1.0) * ms;
                        let end = recipe[M::Cut].min(ms);
                        let (k, v) = match n {
                            0 => (M::Skip, t.min(end - 5.0)),
                            1 => (M::FadeIn, t - recipe[M::Skip]),
                            2 => (M::FadeOut, end - t),
                            // At the very end nothing is cut off.
                            _ => (M::Cut, if t >= ms * 0.995 { M::Cut.knob().start } else { t.max(recipe[M::Skip] + 5.0) }),
                        };
                        let v = k.knob().tidy(v.within(k.knob().min, k.knob().max));
                        if v != recipe[k] {
                            self.change(a, k.knob().name, Some(id(("trim", n))), |r| r[k] = v);
                        }
                    }
                    _ => return false,
                }
                true
            }
            Mouse::Up(..) => {
                let held = self.held.filter(|h| !matches!(h, Held::Keys(_)));
                if held.is_none() {
                    return false;
                }
                self.let_go(a);
                if let Some(Held::Dial(d, ..)) = held
                    && !self.pulled
                {
                    self.pressed(a, d, false);
                }
                true
            }
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        // Over a point of the tone curve the wheel makes it wider or narrower.
        let (x, y) = a.ui.mouse();
        if self.tone_at.has(x, y) && !a.ui.keys {
            let recipe = self.recipe(a);
            if let Some(k) = self.grip_under(a, &recipe, x, y).and_then(|n| GRIPS[n].width) {
                let v = k.knob().value((k.knob().place(recipe[k]) - dy * 0.06).within(0.0, 1.0));
                self.change(a, k.knob().name, Some(id("width")), |r| r[k] = k.knob().tidy(v));
                return;
            }
        }
        self.body.scroll.by(dy * 110.0 * a.u);
    }
    fn back(&mut self, a: &mut App) -> bool {
        self.let_go(a);
        a.save_sounds();
        // From one sound to all of them, and only then away.
        false
    }
    fn dropped(&mut self, a: &mut App, l: &[String]) -> bool {
        if let Some(f) = l.iter().find(|f| f.to_lowercase().ends_with(".json")) {
            self.open_set(a, f);
            return true;
        }
        let mut any = false;
        for f in l {
            if let Some(from) = a.bench.bring(Path::new(f)) {
                if self.at.is_none() {
                    // A file that's called like a sound goes to that sound.
                    let name = Path::new(f).file_stem().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
                    let Some(i) = SOUNDS.iter().position(|s| s.1.name == name) else { continue };
                    self.at = Some(i);
                    self.change(a, "A file of yours", None, |r| r.layers = vec![Layer::sample(from.clone())]);
                } else {
                    self.add_layer(a, Layer::sample(from));
                }
                any = true;
            }
        }
        if !any {
            a.toasts.problem("Drop a sound file here to use it as a layer.");
        }
        true
    }
}
