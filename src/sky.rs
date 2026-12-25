//! What moves behind the menu: the weather of the soundscape, dust in the light, waves, stars.
//!
//! The graphics chip works it all out in `bg.hlsl`, so the interface on top stays as it was drawn.
use crate::{app::*, ui::*};

/// How strong each kind of weather is, from 0 to 1. All zeros: nothing extra is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    pub rain: f32,
    /// Drops on the glass.
    pub pane: f32,
    pub snow: f32,
    pub sparks: f32,
    pub stars: f32,
    pub flies: f32,
    pub dust: f32,
    /// Ribbons of light.
    pub waves: f32,
    pub mist: f32,
    /// Which way it blows, from -1 to 1.
    pub wind: f32,
    /// Lightning: how bright, and where from left to right.
    pub flash: f32,
    pub flash_at: f32,
    /// The light of the hour: its colour, and how much of it.
    pub light: [f32; 4],
    pub accent: [f32; 3],
    /// How strong the colours of the picture are, how light it is, and whether it's colder or warmer.
    pub grade: [f32; 3],
    /// How strong all of it is on this page.
    pub all: f32,
}
impl Default for Sky {
    fn default() -> Sky {
        Sky {
            rain: 0.0,
            pane: 0.0,
            snow: 0.0,
            sparks: 0.0,
            stars: 0.0,
            flies: 0.0,
            dust: 0.0,
            waves: 0.0,
            mist: 0.0,
            wind: 0.0,
            flash: 0.0,
            flash_at: 0.0,
            light: [1.0, 1.0, 1.0, 0.0],
            accent: [1.0; 3],
            grade: [1.0, 1.0, 0.0],
            all: 0.0,
        }
    }
}
impl Sky {
    fn list(&self) -> [f32; 11] {
        [self.rain, self.pane, self.snow, self.sparks, self.stars, self.flies, self.dust, self.waves, self.mist, self.flash, 0.0]
    }
    /// Whether anything moves.
    pub fn moves(&self) -> bool {
        self.all > 0.0 && self.list().iter().any(|k| *k > 0.002)
    }
    /// It falls fast, so it needs more pictures a second to look smooth.
    fn quick(&self) -> bool {
        self.rain > 0.01 || self.snow > 0.01 || self.sparks > 0.01 || self.pane > 0.01 || self.flash > 0.002
    }
    /// For the shader.
    pub fn data(&self) -> [[f32; 4]; 6] {
        [
            [self.rain, self.pane, self.snow, self.sparks],
            [self.stars, self.flies, self.dust, self.waves],
            [self.mist, self.wind, self.flash, self.flash_at],
            self.light,
            [self.accent[0], self.accent[1], self.accent[2], if self.moves() { self.all } else { 0.0 }],
            [self.grade[0], self.grade[1], self.grade[2], 0.0],
        ]
    }
}
/// How bright lightning is, so many seconds after it struck: twice, then it's gone.
fn lightning(secs: f32) -> f32 {
    let one = |at: f32, long: f32| if secs < at { 0.0 } else { (-(secs - at) / long).exp() };
    (one(0.0, 0.05) * 0.8 + one(0.13, 0.17)).min(1.0)
}

impl App {
    /// The weather that belongs to the soundscape.
    fn sky_of_scape(&self) -> Sky {
        let s = &self.s.scape;
        if !s.seen || !self.scape_plays() {
            return Sky::default();
        }
        let tone = |k: &str| s.parts.get(k).map_or(0.0, |p| p.1 as f32 / 100.0);
        let (rain, wind, thunder) = (s.part("rain"), s.part("wind"), s.part("thunder"));
        Sky {
            rain: if rain > 0.0 { 0.25 + 0.75 * rain * (0.4 + 0.6 * tone("rain")) } else { 0.0 },
            pane: if s.part("window") > 0.0 { 0.35 + 0.65 * s.part("window") * (0.5 + 0.5 * tone("window")) } else { 0.0 },
            sparks: s.part("fire") * (0.5 + 0.5 * tone("fire")),
            stars: (s.part("space") + 0.7 * s.part("crickets") + 0.4 * s.part("train")).min(1.0),
            flies: s.part("crickets"),
            dust: (s.part("birds") * 0.9 + s.part("library") + s.part("cat") * 0.6 + s.part("cafe") * 0.5 + s.part("clock") * 0.3).min(1.0),
            waves: (s.part("music") + s.part("waves") * 0.7).min(1.0),
            mist: (wind * 0.5 * (1.0 - tone("wind") * 0.4) + s.part("stream") * 0.3 + thunder * 0.35).min(1.0),
            wind: (wind * (0.25 + 0.75 * tone("wind")) + 0.12).min(1.0),
            ..Default::default()
        }
    }
    /// Everything together, on its way to where it should be.
    pub fn tend_sky(&mut self, look: &Look) -> Sky {
        let t = self.t;
        if self.less {
            // Still, but the light of the hour doesn't move anyway.
            let Sky { light, grade, accent, .. } = self.look_sky();
            return Sky { light, grade, accent, ..Default::default() };
        }
        let (a, b) = (self.sky_of_scape(), self.look_sky());
        let to = Sky {
            rain: a.rain.max(b.rain),
            pane: a.pane.max(b.pane),
            snow: a.snow.max(b.snow),
            sparks: a.sparks.max(b.sparks),
            stars: a.stars.max(b.stars),
            flies: a.flies.max(b.flies),
            dust: a.dust.max(b.dust),
            waves: a.waves.max(b.waves),
            mist: a.mist.max(b.mist),
            wind: if a.wind != 0.0 { a.wind } else { 0.12 },
            light: b.light,
            accent: b.accent,
            grade: b.grade,
            // Less of it behind a page that's there to be read.
            all: 1.0 - 0.55 * look.blur.min(1.0) - 0.35 * look.banner,
            ..Default::default()
        };
        // Weather makes the picture darker or colder too, or else you'd hardly see it.
        let to = Sky {
            grade: [
                to.grade[0] * (1.0 - 0.28 * to.rain.max(to.pane) - 0.18 * to.snow),
                to.grade[1]
                    * (1.0 - 0.16 * to.rain)
                    * (1.0 - 0.10 * to.pane)
                    * (1.0 - 0.34 * to.sparks)
                    * (1.0 - 0.34 * to.stars)
                    * (1.0 - 0.26 * to.flies)
                    * (1.0 - 0.14 * to.waves)
                    * (1.0 - 0.10 * to.dust),
                to.grade[2] - 0.32 * to.rain.max(to.pane) - 0.26 * to.snow + 0.34 * to.sparks - 0.16 * to.stars + 0.12 * to.dust,
            ],
            ..to
        };
        let mut slow = |k: &'static str, to: f32| self.ui.ease(id(("sky", k)), to, if k.starts_with("grade") { 0.8 } else { 1.6 });
        let grade = [slow("grade colour", to.grade[0]), slow("grade light", to.grade[1]), slow("grade warm", to.grade[2])];
        let mut ease = |k: &'static str, to: f32| {
            let v = slow(k, to);
            if v < 0.0015 { 0.0 } else { v }
        };
        let mut s = Sky {
            rain: ease("rain", to.rain),
            pane: ease("pane", to.pane),
            snow: ease("snow", to.snow),
            sparks: ease("sparks", to.sparks),
            stars: ease("stars", to.stars),
            flies: ease("flies", to.flies),
            dust: ease("dust", to.dust),
            waves: ease("waves", to.waves),
            mist: ease("mist", to.mist),
            wind: ease("wind", to.wind),
            light: [ease("light r", to.light[0]), ease("light g", to.light[1]), ease("light b", to.light[2]), ease("light", to.light[3])],
            all: ease("all", to.all),
            grade,
            ..to
        };
        if let Some((at, near, side)) = self.scape.struck {
            let gone = (t - at) as f32;
            if gone > 1.4 {
                self.scape.struck = None;
            } else if self.s.scape.seen {
                s.flash = lightning(gone) * (0.25 + 0.75 * near);
                s.flash_at = 0.5 + side * 0.6;
            }
        }
        s
    }
    /// How long one picture of the background stays while something moves in it.
    pub fn sky_step(&self, s: &Sky) -> f64 {
        1.0 / if self.s.scape.parts.is_empty() && !s.quick() {
            30.0
        } else if s.quick() && !self.on_battery {
            60.0
        } else {
            30.0
        }
    }
}
