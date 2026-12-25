//! All sounds of a soundscape together: which ones there are, ready-made places, and the mixing.
use super::{dsp::*, music::*, nature::*, rooms::*};
use crate::base::Within;

/// One sound you can add: how it's called, its icon, and what its second dial goes from and to.
pub struct Kind {
    pub key: &'static str,
    pub name: &'static str,
    pub icon: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    /// So that all of them are as loud at the same setting.
    even: f32,
    /// How much of it goes into the small room and into the hall.
    room: [f32; 2],
}
const fn kind(
    key: &'static str,
    name: &'static str,
    icon: &'static str,
    from: &'static str,
    to: &'static str,
    even: f32,
    room: [f32; 2],
) -> Kind {
    Kind { key, name, icon, from, to, even, room }
}
pub const COUNT: usize = 18;
pub const KINDS: [Kind; COUNT] = [
    kind("rain", "Rain", "cloud-rain", "Drizzle", "Downpour", 0.37, [0.0, 0.0]),
    kind("window", "On the window", "app-window", "Tapping", "Pouring", 0.95, [0.08, 0.0]),
    kind("thunder", "Thunder", "cloud-lightning", "Far away", "Right above", 0.75, [0.0, 0.3]),
    kind("wind", "Wind", "wind", "Breeze", "Storm", 0.36, [0.0, 0.05]),
    kind("waves", "Waves", "waves", "Calm bay", "Open sea", 0.34, [0.0, 0.04]),
    kind("stream", "Stream", "droplets", "Trickle", "River", 0.68, [0.05, 0.0]),
    kind("fire", "Fire", "flame", "Embers", "Roaring", 0.62, [0.06, 0.0]),
    kind("birds", "Birds", "bird", "One or two", "Early morning", 0.66, [0.0, 0.34]),
    kind("crickets", "Crickets", "bug", "A few", "The whole field", 0.8, [0.0, 0.08]),
    kind("cafe", "Café", "coffee", "Far away", "All around you", 0.72, [0.45, 0.0]),
    kind("train", "Train", "train-front", "Slow", "Fast", 0.62, [0.12, 0.0]),
    kind("library", "Library", "library-big", "Almost empty", "Busy", 1.15, [0.35, 0.0]),
    kind("clock", "Clock", "clock", "Wristwatch", "In the hall", 0.72, [0.22, 0.0]),
    kind("chimes", "Wind chimes", "bell", "Bamboo", "Metal", 0.72, [0.0, 0.25]),
    kind("cat", "Cat", "cat", "Dozing", "Very happy", 1.05, [0.0, 0.0]),
    kind("space", "Space", "orbit", "Dark", "Bright", 0.5, [0.0, 0.4]),
    kind("hush", "Soft hiss", "audio-lines", "Deep", "White", 0.36, [0.0, 0.0]),
    kind("music", "Quiet music", "music", "Dark", "Bright", 0.5, [0.0, 0.6]),
];
pub const MUSIC: usize = COUNT - 1;
pub fn which(key: &str) -> Option<usize> {
    KINDS.iter().position(|k| k.key == key)
}

/// A place that's ready to use: its name, its painting with its colours, and what can be heard there (how loud, second dial).
pub struct Place {
    pub name: &'static str,
    pub art: (&'static str, usize),
    pub parts: &'static [(&'static str, f32, f32)],
    pub mood: usize,
}
const fn place(name: &'static str, art: (&'static str, usize), mood: usize, parts: &'static [(&'static str, f32, f32)]) -> Place {
    Place { name, art, parts, mood }
}
pub const PLACES: [Place; 16] = [
    place("Rainy window", ("lights", 1), 0, &[("window", 0.72, 0.45), ("rain", 0.5, 0.35), ("thunder", 0.3, 0.15)]),
    place("Night train", ("trails", 3), 1, &[("train", 0.72, 0.5), ("rain", 0.3, 0.3), ("clock", 0.14, 0.2)]),
    place("Campfire", ("halo", 5), 1, &[("fire", 0.78, 0.45), ("crickets", 0.42, 0.4), ("wind", 0.25, 0.15)]),
    place("By the sea", ("horizon", 2), 0, &[("waves", 0.78, 0.45), ("wind", 0.3, 0.25), ("chimes", 0.16, 0.2)]),
    place("Forest morning", ("forest", 4), 2, &[("birds", 0.62, 0.7), ("stream", 0.5, 0.3), ("wind", 0.3, 0.1)]),
    place("Library", ("facets", 6), 0, &[("library", 0.75, 0.45), ("clock", 0.3, 0.6), ("window", 0.3, 0.15)]),
    place("Café in the rain", ("weave", 8), 0, &[("cafe", 0.66, 0.35), ("window", 0.42, 0.35), ("music", 0.35, 0.5)]),
    place("Deep space", ("lights", 9), 3, &[("space", 0.82, 0.4), ("hush", 0.22, 0.12)]),
    place("Thunderstorm", ("contours", 7), 3, &[("thunder", 0.85, 0.75), ("rain", 0.75, 0.85), ("wind", 0.5, 0.65)]),
    place("Mountain hut", ("facets", 3), 1, &[("wind", 0.62, 0.6), ("fire", 0.55, 0.35), ("clock", 0.24, 0.85)]),
    place("Summer night", ("halo", 9), 1, &[("crickets", 0.66, 0.65), ("stream", 0.32, 0.2), ("music", 0.26, 0.3)]),
    place("Cat on your lap", ("ribbons", 5), 0, &[("cat", 0.72, 0.6), ("fire", 0.45, 0.25), ("rain", 0.35, 0.3)]),
    place("Quiet music", ("ribbons", 1), 0, &[("music", 0.8, 0.5)]),
    place("Dreamland", ("aurora", 10), 4, &[("music", 0.62, 0.6), ("chimes", 0.32, 0.85), ("wind", 0.25, 0.2), ("space", 0.25, 0.5)]),
    place("Underneath", ("map", 7), 3, &[("space", 0.45, 0.15), ("stream", 0.4, 0.05), ("chimes", 0.2, 0.05)]),
    place("Only hiss", ("trails", 0), 0, &[("hush", 0.7, 0.4)]),
];

/// What should be heard.
#[derive(Clone, PartialEq, Debug)]
pub struct Wish {
    /// How loud each sound is, from 0 to 1.
    pub loud: [f32; COUNT],
    pub tone: [f32; COUNT],
    pub mood: usize,
    /// Everything together.
    pub all: f32,
    /// The weather comes and goes by itself.
    pub change: bool,
    /// Someone is moving the dials: answer quickly.
    pub near: bool,
}
impl Default for Wish {
    fn default() -> Self {
        Wish { loud: [0.0; COUNT], tone: [0.5; COUNT], mood: 0, all: 0.7, change: false, near: false }
    }
}

impl Wish {
    /// Whether there's anything to hear.
    pub fn sounds(&self) -> bool {
        self.all > 0.0 && self.loud.iter().any(|l| *l > 0.0)
    }
}

fn source(i: usize) -> Box<dyn Source> {
    match KINDS[i].key {
        "rain" => Box::new(Rain::default()),
        "window" => Box::new(Pane::default()),
        "thunder" => Box::new(Thunder::default()),
        "wind" => Box::new(Wind::default()),
        "waves" => Box::new(Waves::default()),
        "stream" => Box::new(Stream::default()),
        "fire" => Box::new(Fire::default()),
        "birds" => Box::new(Birds::default()),
        "crickets" => Box::new(Crickets::default()),
        "cafe" => Box::new(Cafe::default()),
        "train" => Box::new(Train::default()),
        "library" => Box::new(Library::default()),
        "clock" => Box::new(Clock::default()),
        "chimes" => Box::new(Chimes::default()),
        "cat" => Box::new(Cat::default()),
        "space" => Box::new(Space::default()),
        _ => Box::new(Hush::default()),
    }
}

/// Makes the sound, block after block.
pub struct Mixer {
    list: [Option<Box<dyn Source>>; COUNT],
    music: Music,
    now: [f32; COUNT],
    all: f32,
    drift: [Slow; COUNT],
    dice: Dice,
    rooms: [Room; 2],
    /// How many more blocks a room still rings.
    rings: [usize; 2],
    hold: f32,
    sub: [Band; 2],
    /// Lightning struck: how near, and on which side.
    pub struck: Option<[f32; 2]>,
    /// How loud each sound is right now, to show it.
    pub heard: [f32; COUNT],
}
impl Mixer {
    pub fn new(seed: u32) -> Mixer {
        Mixer {
            list: std::array::from_fn(|_| None),
            music: Music::default(),
            now: [0.0; COUNT],
            all: 0.0,
            drift: [Slow::default(); COUNT],
            dice: Dice::new(seed),
            rooms: [Room::new(0.9), Room::new(4.6)],
            rings: [0; 2],
            hold: 1.0,
            sub: Default::default(),
            struck: None,
            heard: [0.0; COUNT],
        }
    }
    /// Whether anything can still be heard.
    pub fn quiet(&self) -> bool {
        self.all < 0.0004 || self.now.iter().all(|l| *l < 0.0004) && self.rings == [0; 2]
    }
    /// Makes the next block of all sounds.
    pub fn run(&mut self, w: &Wish, out: &mut Block) {
        *out = [[0.0; 2]; N];
        let mut send = [[[0.0f32; 2]; N]; 2];
        for i in 0..COUNT {
            let drift = if w.change { 0.35 + 0.75 * self.drift[i].step(&mut self.dice, (18.0, 55.0)) } else { 1.0 };
            let to = w.loud[i].within(0.0, 1.0);
            let to = to * to * drift;
            let was = self.now[i];
            // Up and down softly, in about half a second.
            self.now[i] += (to - was) * 0.0065;
            if to == 0.0 && self.now[i] < 0.0004 {
                self.now[i] = 0.0;
                self.heard[i] = 0.0;
                self.list[i] = None;
                continue;
            }
            let mut one = [[0.0f32; 2]; N];
            if i == MUSIC {
                self.music.turn(w.mood);
                self.music.run(&mut one, w.tone[i].within(0.0, 1.0), &mut self.dice);
            } else {
                let s = self.list[i].get_or_insert_with(|| source(i));
                s.run(&mut one, w.tone[i].within(0.0, 1.0), &mut self.dice);
                if let Some(struck) = s.struck() {
                    self.struck = Some(struck);
                }
            }
            let k = &KINDS[i];
            let mut sum = 0.0;
            for (n, x) in one.iter().enumerate() {
                let l = (was + (self.now[i] - was) * n as f32 / N as f32) * k.even;
                for c in 0..2 {
                    let y = x[c] * l;
                    out[n][c] += y;
                    sum += y * y;
                    send[0][n][c] += y * k.room[0];
                    send[1][n][c] += y * k.room[1];
                }
            }
            for (r, rings) in self.rings.iter_mut().enumerate() {
                if k.room[r] > 0.0 {
                    *rings = [(1.2 / TICK) as usize, (5.0 / TICK) as usize][r];
                }
            }
            let level = (sum / (2 * N) as f32).sqrt();
            self.heard[i] += (level - self.heard[i]) * if level > self.heard[i] { 0.3 } else { 0.04 };
        }
        for r in 0..2 {
            if self.rings[r] > 0 {
                self.rings[r] -= 1;
                self.rooms[r].run(&send[r], out, 0.32);
            }
        }
        // Everything together, without what's too deep for speakers, and never louder than they can take.
        let deep = Tune::new(42.0, 0.71);
        for x in out.iter_mut() {
            for c in 0..2 {
                x[c] = self.sub[c].pass(x[c], &deep)[2];
            }
        }
        let was = self.all;
        self.all += (w.all.within(0.0, 1.0).powi(2) - was) * 0.0065;
        let peak = out.iter().flatten().fold(0.0f32, |a, x| a.max(x.abs())) * self.all.max(was);
        let need = if peak > 0.86 { 0.86 / peak } else { 1.0 };
        let hold = self.hold;
        self.hold = if need < hold { need } else { hold + (need - hold) * 0.004 };
        for (n, x) in out.iter_mut().enumerate() {
            let k = n as f32 / N as f32;
            let g = (was + (self.all - was) * k) * (hold + (self.hold - hold) * (k * 4.0).min(1.0));
            for x in x {
                *x = (*x * g).within(-0.98, 0.98);
            }
        }
    }
}
