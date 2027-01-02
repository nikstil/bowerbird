//! Soundscapes: rain on the window, a night train, a campfire. Every sound is worked out while you hear it, so it never repeats and nothing
//! has to be downloaded.
use crate::base::Within;
pub mod dsp;
pub mod live;
pub mod mix;
pub mod music;
pub mod nature;
pub mod page;
pub mod rooms;

use crate::{app::*, base::amount, focus::Phase, playing::Ask, sounds::Sound, ui::*};
use mix::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How loud each sound is and where its second dial is, both from 0 to 100. Only the ones that are on.
pub type Parts = BTreeMap<String, (u32, u32)>;
/// A mix you kept.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub name: String,
    pub parts: Parts,
    pub mood: usize,
}
/// What's remembered.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub parts: Parts,
    pub mood: usize,
    pub volume: u32,
    /// The weather comes and goes by itself.
    pub change: bool,
    /// The place it is, as long as you didn't change anything.
    pub place: String,
    pub own: Vec<Mine>,
    /// Plays while you work with the study timer, and is quiet in the breaks.
    pub timer: bool,
    /// You also see it: rain, sparks and stars behind the menu.
    pub seen: bool,
    /// Minutes until it stops by itself, the last time you asked for that.
    pub sleep: u32,
}
impl Default for Kept {
    fn default() -> Self {
        Kept {
            parts: Parts::new(),
            mood: 0,
            volume: 80,
            change: false,
            place: String::new(),
            own: vec![],
            timer: false,
            seen: true,
            sleep: 30,
        }
    }
}
impl Kept {
    /// What the mixer should do for it.
    pub fn wish(&self) -> Wish {
        let mut w = Wish { mood: self.mood, all: self.volume as f32 / 100.0, change: self.change, ..Default::default() };
        for (k, (loud, tone)) in &self.parts {
            if let Some(i) = which(k) {
                (w.loud[i], w.tone[i]) = (*loud as f32 / 100.0, *tone as f32 / 100.0);
            }
        }
        w
    }
    /// How strong one of the sounds is, from 0 to 1.
    pub fn part(&self, key: &str) -> f32 {
        self.parts.get(key).map_or(0.0, |p| p.0 as f32 / 100.0)
    }
}
pub fn parts_of(p: &Place) -> Parts {
    p.parts.iter().map(|(k, loud, tone)| (k.to_string(), ((loud * 100.0).round() as u32, (tone * 100.0).round() as u32))).collect()
}

/// What happens with it right now.
#[derive(Default)]
pub struct Scape {
    pub on: bool,
    pub live: live::Live,
    /// When it goes quiet by itself.
    pub until: Option<f64>,
    /// A scene set that, not you.
    pub by_scene: bool,
    /// Lightning: when, how near and on which side.
    pub struck: Option<(f64, f32, f32)>,
}
/// The sleep timer lets the sound fade for this long.
const FADES: f64 = 40.0;
pub const SLEEP: [u32; 6] = [10, 20, 30, 45, 60, 90];

impl App {
    /// Whether the soundscape can be heard, also when it only plays along with the study timer.
    pub fn scape_plays(&self) -> bool {
        !self.s.scape.parts.is_empty() && (self.scape.on || self.scape_by_timer())
    }
    fn scape_by_timer(&self) -> bool {
        self.s.scape.timer && self.timer.as_ref().is_some_and(|r| r.phase == Phase::Work && !r.paused)
    }
    /// What it's called: the place, or how many sounds there are.
    pub fn scape_name(&self) -> String {
        let s = &self.s.scape;
        if s.parts.is_empty() {
            "Nothing yet".into()
        } else if s.place.is_empty() {
            format!("Your mix of {}", amount(s.parts.len(), "sound"))
        } else {
            s.place.clone()
        }
    }
    /// On or off. The first time, it's rain on the window.
    pub fn switch_scape(&mut self) {
        let on = !self.scape_plays();
        self.turn_scape(on);
        self.sound(if on { Sound::Tick } else { Sound::Untick });
        let name = self.scape_name();
        if self.top_view().is_none_or(|v| v.name() != "scapes") {
            self.toasts.hurry(self.t);
            self.toasts.with("cloud-rain", if on { format!("Soundscape: {name}") } else { "Soundscape off".into() }, Act::None);
        }
    }
    pub fn turn_scape(&mut self, on: bool) {
        if on && self.s.scape.parts.is_empty() {
            self.set_place(PLACES[0].name);
        }
        if !on && self.scape_by_timer() {
            // You don't want it in this round, so also not in the next one.
            self.s.scape.timer = false;
        }
        self.scape.on = on;
        self.scape.until = None;
        self.s.dirty = true;
        if on {
            self.s.add("scapes");
            self.check_trophies();
        }
        self.ui.moving = true;
        self.panes_stale();
    }
    /// Takes over one of the places, or a mix you kept.
    pub fn set_place(&mut self, name: &str) -> bool {
        let found = self
            .s
            .scape
            .own
            .iter()
            .find(|m| m.name == name)
            .map(|m| (m.parts.clone(), m.mood))
            .or_else(|| PLACES.iter().find(|p| p.name == name).map(|p| (parts_of(p), p.mood)));
        let Some((parts, mood)) = found else { return false };
        let s = &mut self.s.scape;
        (s.parts, s.mood, s.place) = (parts, mood, name.to_string());
        self.s.dirty = true;
        true
    }
    pub fn play_place(&mut self, name: &str) {
        if self.set_place(name) {
            let until = self.scape.until;
            self.turn_scape(true);
            self.scape.until = until;
        }
    }
    /// Fades out after so many minutes, together with whatever else plays here. None: not any more.
    pub fn sleep_in(&mut self, minutes: Option<u32>) {
        self.scape.until = minutes.map(|m| self.t + m as f64 * 60.0);
        self.scape.by_scene = false;
        if let Some(m) = minutes {
            self.s.scape.sleep = m;
            self.s.dirty = true;
            if !self.scape_plays() && !self.anything_plays() {
                let until = self.scape.until;
                self.turn_scape(true);
                self.scape.until = until;
            }
        }
        self.ui.moving = true;
    }
    /// A song, a page or a film plays.
    fn anything_plays(&self) -> bool {
        self.tune.is_some() || self.film.is_some() || self.playing.now.as_ref().is_some_and(|n| n.on)
    }
    /// The sleep timer also stops what plays besides the soundscape.
    fn stop_for_sleep(&mut self) {
        self.pause_film();
        if self.playing.now.as_ref().is_some_and(|n| n.on) {
            self.player(Ask::Toggle);
        }
    }
    /// Tells the thread what should be heard, and lets the sleep timer do its work. Runs with every picture.
    pub fn tend_scape(&mut self) {
        let left = self.scape.until.map(|u| u - self.t);
        if let Some(l) = left {
            if l <= 0.0 {
                self.scape.until = None;
                self.scape.on = false;
                self.s.scape.timer &= !self.scape_by_timer();
                self.stop_for_sleep();
                self.toasts.with("moon", "Good night. Everything is quiet now.", Act::None);
            } else {
                self.ui.wake_at(self.t + if l < FADES { 0.25 } else { (l - FADES).min(30.0) });
            }
        }
        let plays = self.scape_plays();
        let mut w = self.s.scape.wish();
        if !plays {
            w.all = 0.0;
        } else {
            if self.film.is_some() {
                w.all *= 0.35;
            }
            if let Some(l) = left {
                w.all *= (l / FADES).within(0.0, 1.0) as f32;
            }
        }
        w.near = self.top_view().is_some_and(|v| v.name() == "scapes");
        self.scape.live.want(w);
        if let Some((near, side)) = self.scape.live.lightning() {
            self.scape.struck = Some((self.t, near, side));
            self.ui.moving = true;
        }
    }
    /// For tests: what can be heard.
    pub fn scape_said(&self) -> String {
        let w = &self.scape.live.wish;
        let l: Vec<String> = (0..COUNT)
            .filter(|i| w.loud[*i] > 0.0)
            .map(|i| format!("{} {:.0}/{:.0}", KINDS[i].key, w.loud[i] * 100.0, w.tone[i] * 100.0))
            .collect();
        format!("{} at {:.0}%: {}", if w.sounds() { "plays" } else { "quiet" }, w.all * 100.0, l.join(", "))
    }
}
