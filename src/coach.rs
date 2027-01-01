//! A shortcut a day for Blender and Photoshop, and a quiz on the ones you've met. The keys are each program's own, as they
//! come when it's installed on Windows.
use crate::{app::*, base::*, gfx::*, pages::*, sounds::Sound, ui::*};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, path::Path};

pub const APPS: [(&str, &str); 2] = [("Blender", "layers"), ("Photoshop", "image")];

#[rustfmt::skip]
pub const BLENDER: [(&str, &str); 56] = [
    ("G", "Move"), ("R", "Rotate"), ("S", "Scale"), ("G then Z", "Move only up and down"), ("Shift+A", "Add a new object"), ("X", "Delete"),
    ("Shift+D", "Duplicate"), ("Alt+D", "Duplicate that shares its data"), ("Tab", "Go in and out of Edit Mode"), ("Ctrl+J", "Join objects into one"),
    ("Ctrl+P", "Make one object the parent of another"), ("Alt+P", "Take the parent away"), ("Ctrl+A", "Apply location, rotation and scale"),
    ("Alt+G", "Put it back at the centre"), ("H", "Hide what's selected"), ("Alt+H", "Show what you hid"), ("Numpad .", "Frame what's selected"),
    ("Home", "Frame everything"), ("Numpad 1", "Look from the front"), ("Numpad 3", "Look from the right"), ("Numpad 7", "Look from above"),
    ("Numpad 0", "Look through the camera"), ("Ctrl+Alt+Numpad 0", "Put the camera where you're looking"), ("Z", "Choose how things are shaded"),
    ("F12", "Render a picture"), ("Ctrl+F12", "Render the animation"), ("I in Object Mode", "Add a keyframe"), ("Space", "Play the animation"),
    ("A", "Select everything"), ("Alt+A", "Select nothing"), ("Ctrl+I", "Select the opposite"), ("N", "Show the side panel"),
    ("F3", "Search for any command"), ("Shift+Right-click", "Place the 3D cursor"), ("Shift+S", "Snap to the cursor or the grid"),
    ("Shift+Tab", "Switch snapping on and off"), ("O", "Proportional editing"), ("M in Object Mode", "Move to a collection"), ("F2", "Rename"),
    ("E", "Extrude"), ("I in Edit Mode", "Inset faces"), ("Ctrl+B", "Bevel"), ("Ctrl+R", "Add a loop cut"), ("K", "Knife"),
    ("F", "Make a face or an edge"), ("M in Edit Mode", "Merge points"), ("Alt+Click", "Select a whole loop"), ("1, 2, 3", "Points, edges or faces"),
    ("L", "Select the piece under the mouse"), ("Ctrl+L", "Select everything connected"), ("G twice", "Slide along the edge"), ("U", "Unwrap for textures"),
    ("P", "Separate into its own object"), ("Shift+N", "Turn the faces to point outwards"), ("Shift+E", "Crease an edge"), ("Alt+E", "More kinds of extrude"),
];
#[rustfmt::skip]
pub const PHOTOSHOP: [(&str, &str); 52] = [
    ("V", "Move tool"), ("M", "Marquee selection"), ("L", "Lasso"), ("W", "Quick selection and magic wand"), ("C", "Crop"), ("I", "Eyedropper"),
    ("J", "Healing brush"), ("B", "Brush"), ("S", "Clone stamp"), ("E", "Eraser"), ("G", "Gradient and paint bucket"), ("P", "Pen"), ("T", "Type"),
    ("U", "Shapes"), ("H", "Hand, to pan"), ("Z", "Zoom"), ("D", "Black and white as your colours"), ("X", "Swap the two colours"), ("Q", "Quick mask"),
    ("Ctrl+J", "Copy to a new layer"), ("Ctrl+Shift+N", "New layer"), ("Ctrl+G", "Group layers"), ("Ctrl+E", "Merge down"),
    ("Ctrl+Alt+Shift+E", "Stamp everything onto a new layer"), ("Ctrl+T", "Free transform"), ("Ctrl+D", "Deselect"), ("Ctrl+Shift+I", "Select the opposite"),
    ("Ctrl+I", "Invert the colours"), ("Ctrl+L", "Levels"), ("Ctrl+M", "Curves"), ("Ctrl+U", "Hue and saturation"), ("Ctrl+B", "Colour balance"),
    ("Ctrl+Shift+U", "Desaturate"), ("Ctrl+Alt+G", "Clip to the layer below"), ("Ctrl+0", "Fit on screen"), ("Ctrl+1", "Show at 100%"),
    ("[ and ]", "Smaller and bigger brush"), ("Shift+[ and ]", "Softer and harder brush"), ("Alt+Backspace", "Fill with the front colour"),
    ("Ctrl+Backspace", "Fill with the back colour"), ("Shift+F5", "The fill box"), ("Ctrl+Alt+I", "Image size"), ("Ctrl+Alt+C", "Canvas size"),
    ("Ctrl+R", "Rulers"), ("Ctrl+;", "Show or hide guides"), ("Tab", "Hide all the panels"), ("F", "Change the screen mode"), ("F5", "Brush settings"),
    ("Ctrl+Alt+Z", "Undo another step"), ("Ctrl+Shift+Z", "Redo"), ("Alt+Click the eye", "Show only this layer"), ("Ctrl+Shift+Alt+S", "Save for web"),
];

pub fn list(app: usize) -> &'static [(&'static str, &'static str)] {
    if app == 0 { &BLENDER } else { &PHOTOSHOP }
}

/// The ones you say you know, as "app keys".
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub known: BTreeSet<String>,
    pub right: u32,
    pub asked: u32,
}
pub fn load(data: &Path) -> Known {
    crate::base::kept_in(&data.join("shortcuts.json"))
}
fn keep(data: &Path, k: &Known) {
    let _ = crate::base::keep_in(&data.join("shortcuts.json"), k);
}
fn key_of(app: usize, i: usize) -> String {
    format!("{} {}", APPS[app].0, list(app)[i].0)
}
/// The one for a day: they go round in a mixed order, leaving out what you know.
pub fn of_day(app: usize, day: i64, k: &Known) -> usize {
    let n = list(app).len();
    let left: Vec<usize> = (0..n).map(|i| i * 17 % n).filter(|i| !k.known.contains(&key_of(app, *i))).collect();
    if left.is_empty() { (day.rem_euclid(n as i64)) as usize } else { left[day.rem_euclid(left.len() as i64) as usize] }
}
/// What's asked: the action, and four sets of keys to choose from.
pub fn question(app: usize, seed: u64) -> (usize, [usize; 4]) {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut pick = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let n = list(app).len();
    let answer = pick(n);
    let mut l = vec![answer];
    while l.len() < 4 {
        let c = pick(n);
        if !l.iter().any(|o| list(app)[*o].0 == list(app)[c].0) {
            l.push(c);
        }
    }
    for i in (1..4).rev() {
        l.swap(i, pick(i + 1));
    }
    (answer, [l[0], l[1], l[2], l[3]])
}

pub struct CoachPage {
    app: usize,
    quiz: bool,
    seed: u64,
    chose: Option<usize>,
    known: Known,
    body: Body,
}

const APP: u32 = 1;
const QUIZ: u32 = 4;
const KNOW: u32 = 5;
const NEXT: u32 = 6;
const CHOICE: u32 = 10;

impl App {
    pub fn open_coach(&mut self) {
        self.s.add("coach");
        let known = load(&self.data);
        self.page(CoachPage { app: 0, quiz: false, seed: self.now as u64, chose: None, known, body: Default::default() });
    }
}

/// Keys drawn as keys. Returns how wide they came out.
fn caps(a: &mut App, keys: &str, x: f32, y: f32, size: f32) -> f32 {
    let u = a.u;
    let mut at = x;
    let (main, rest) = keys.split_once(" in ").or_else(|| keys.split_once(" then ")).map_or((keys, None), |(m, r)| (m, Some(r)));
    for (i, part) in main.split('+').enumerate() {
        if i > 0 {
            a.g.text("+", at + 2.0 * u, y + size * 0.42, font(size * 0.9).weight(600), size, white(0.6));
            at += size;
        }
        let f = font(size).weight(700);
        let w = (a.g.wide(part, f) + size).max(size * 2.1);
        let b = r(at, y, w, size * 2.1);
        a.g.block(r(b.x, b.y + 4.0 * u, b.w, b.h), 10.0 * u, rgba(0, 0, 0, 0.45));
        a.g.block(b, 10.0 * u, rgba(236, 238, 244, 0.97));
        let tw = a.g.wide(part, f);
        a.g.text(part, b.x + (w - tw) / 2.0, b.y + size * 0.36, f, tw + 2.0, rgba(24, 26, 34, 1.0));
        at = b.right() + 8.0 * u;
    }
    if let Some(r_) = rest {
        let said = if keys.contains(" then ") { format!("then {r_}") } else { format!("in {r_}") };
        let f = font(size * 0.8);
        let w = a.g.wide(&said, f);
        a.g.text(&said, at + 6.0 * u, y + size * 0.55, f, w + 2.0, white(0.75));
        at += w + 14.0 * u;
    }
    at - x
}

impl View for CoachPage {
    fn name(&self) -> &'static str {
        "coach"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        if self.quiz {
            let (answer, _) = question(self.app, self.seed);
            format!("{}: {}? answer {}", APPS[self.app].0, list(self.app)[answer].1, list(self.app)[answer].0)
        } else {
            format!("{} known; {} of {} right", self.known.known.len(), self.known.right, self.known.asked)
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.quiz && p.plain() && !p.again {
            if let Key::Char(c @ '1'..='4') = p.key {
                self.press(a, CHOICE + (c as u32 - '1' as u32));
                return true;
            }
        }
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let label = if self.quiz { "Back to today" } else { "Quiz me" };
        let y = a.page_head(
            "Shortcut coach",
            "",
            vec![(Some(if self.quiz { "arrow-left" } else { "circle-help" }), label.to_string(), Act::Tell(QUIZ))],
        );
        a.ui.fallback = id(("page button", 0));
        a.ui.row = 3;
        let chips: Vec<Choice> =
            APPS.iter().enumerate().map(|(i, p)| (Some(p.1), p.0.to_string(), i == self.app, Act::Tell(APP + i as u32))).collect();
        let top = y + a.choices("coach app", edge, y, w - edge * 2.0, &chips) + 22.0 * u;
        self.body.follow(a, h - top);
        let at = self.body.scroll.at;
        self.body.begin(a, top);
        let start = top - at;
        let wide = (w - edge * 2.0).min(a.m(820.0, 1300.0));
        let mut ly = start;
        if self.quiz {
            let (answer, choices) = question(self.app, self.seed);
            a.g.text("Which keys do this?", edge, ly, font(a.m(13.0, 17.0)).weight(600), wide, accent(1.0));
            ly += a.m(26.0, 34.0);
            a.g.text(list(self.app)[answer].1, edge, ly, font(a.m(24.0, 36.0)).bold(), wide, white(1.0));
            ly += a.m(50.0, 70.0);
            let high = a.m(58.0, 80.0);
            for (i, &c) in choices.iter().enumerate() {
                let b = r(edge, ly, wide, high);
                let key = id(("coach choice", i));
                a.ui.row = 5 + i as u32;
                a.ui.put(&a.g, key, b, Act::Tell(CHOICE + i as u32));
                self.body.at(key, ly - start, ly - start + high);
                let fill = match self.chose {
                    Some(_) if c == answer => [0.16, 0.55, 0.32, 0.75],
                    Some(x) if x == c => [0.66, 0.2, 0.22, 0.75],
                    _ => GLASS,
                };
                a.g.glass(b, 14.0 * u, fill, 0.14);
                caps(a, list(self.app)[c].0, b.x + 18.0 * u, b.y + high * 0.16, a.m(14.0, 19.0));
                if self.chose.is_some() {
                    let t = list(self.app)[c].1;
                    let f = font(a.m(12.5, 16.0));
                    let tw = a.g.wide(t, f);
                    a.g.text(t, b.right() - tw - 18.0 * u, b.y + high / 2.0 - a.m(8.0, 11.0), f, tw + 2.0, white(0.9));
                }
                a.ring(key, b, 14.0 * u);
                ly += high + 10.0 * u;
            }
            if self.chose.is_some() {
                let key = id("coach next");
                a.ui.row = 20;
                let b = a.pill(key, (edge, ly + 6.0 * u), "Next", Some("arrow-right"), 0.0, true, Act::Tell(NEXT));
                self.body.at(key, ly - start, b.bottom() - start);
                ly = b.bottom();
            }
            a.g.text(
                &format!("{} right of {}", self.known.right, self.known.asked),
                edge,
                ly + 16.0 * u,
                font(a.m(12.0, 15.0)),
                wide,
                QUIET,
            );
            ly += 40.0 * u;
        } else {
            let i = of_day(self.app, a.now.div_euclid(DAY), &self.known);
            let (keys, what) = list(self.app)[i];
            let high = a.m(190.0, 270.0);
            let b = r(edge, ly, wide, high);
            let key = id("coach today");
            a.ui.row = 5;
            a.ui.put(&a.g, key, b, Act::Tell(KNOW));
            self.body.at(key, 0.0, high);
            a.g.glass(b, 20.0 * u, accent(0.16), 0.2);
            a.g.text(
                &format!("TODAY IN {}", APPS[self.app].0.to_uppercase()),
                b.x + 28.0 * u,
                b.y + 22.0 * u,
                font(a.m(12.0, 16.0)).weight(700),
                wide,
                accent(1.0),
            );
            a.g.text(what, b.x + 28.0 * u, b.y + a.m(48.0, 68.0), font(a.m(22.0, 34.0)).bold(), wide - 56.0 * u, white(1.0));
            caps(a, keys, b.x + 28.0 * u, b.y + a.m(100.0, 146.0), a.m(22.0, 30.0));
            let said = if self.known.known.contains(&key_of(self.app, i)) {
                "You know this one."
            } else {
                "Press the card once you know it, and it won't come round again."
            };
            a.g.text(said, b.x + 28.0 * u, b.bottom() - a.m(30.0, 40.0), font(a.m(11.5, 14.5)), wide - 56.0 * u, white(0.65));
            a.ring(key, b, 20.0 * u);
            ly += high + 26.0 * u;
            let met: Vec<&(&str, &str)> =
                list(self.app).iter().enumerate().filter(|(i, _)| self.known.known.contains(&key_of(self.app, *i))).map(|x| x.1).collect();
            a.g.text(
                &format!("You know {} of {}", met.len(), list(self.app).len()),
                edge,
                ly,
                font(a.m(13.0, 17.0)).weight(700),
                wide,
                white(0.9),
            );
            ly += a.m(28.0, 36.0);
            for (keys, what) in met {
                a.g.text(keys, edge, ly, font(a.m(12.5, 16.0)).weight(700), 200.0 * u, accent(1.0));
                a.g.text(what, edge + 210.0 * u, ly, font(a.m(12.5, 16.0)), wide - 210.0 * u, white(0.85));
                ly += a.m(22.0, 28.0);
            }
        }
        self.body.scroll.step(&mut a.ui, ly - start + 60.0 * u - (h - top));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            QUIZ => {
                self.quiz = !self.quiz;
                self.chose = None;
                self.body = Default::default();
                if self.quiz {
                    a.ui.want = Some(id(("coach choice", 0usize)));
                }
                a.sound(Sound::Section);
            }
            KNOW => {
                let i = of_day(self.app, a.now.div_euclid(DAY), &self.known);
                if self.known.known.insert(key_of(self.app, i)) {
                    keep(&a.data, &self.known);
                    a.sound(Sound::Tick);
                }
            }
            NEXT => {
                self.seed = self.seed.wrapping_add(1);
                self.chose = None;
                a.ui.want = Some(id(("coach choice", 0usize)));
                a.sound(Sound::Select);
            }
            n if (APP..APP + 2).contains(&n) => {
                self.app = (n - APP) as usize;
                self.chose = None;
                self.body = Default::default();
                a.sound(Sound::Section);
            }
            n if (CHOICE..CHOICE + 4).contains(&n) && self.chose.is_none() => {
                let (answer, choices) = question(self.app, self.seed);
                let chosen = choices[(n - CHOICE) as usize];
                self.chose = Some(chosen);
                self.known.asked += 1;
                if chosen == answer {
                    self.known.right += 1;
                    a.sound(Sound::Tick);
                } else {
                    // Not known after all.
                    self.known.known.remove(&key_of(self.app, answer));
                    a.sound(Sound::Problem);
                }
                keep(&a.data, &self.known);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_different_one_each_day_and_none_you_know() {
        let mut k = Known::default();
        let days: BTreeSet<usize> = (0..BLENDER.len() as i64).map(|d| of_day(0, d, &k)).collect();
        assert_eq!(days.len(), BLENDER.len());
        for i in 0..PHOTOSHOP.len() {
            if i != 3 {
                k.known.insert(key_of(1, i));
            }
        }
        assert_eq!(of_day(1, 12345, &k), 3);
    }
    #[test]
    fn four_different_answers() {
        for s in 0..500 {
            for app in 0..2 {
                let (a, c) = question(app, s);
                assert!(c.contains(&a));
                let keys: BTreeSet<&str> = c.iter().map(|i| list(app)[*i].0).collect();
                assert_eq!(keys.len(), 4);
            }
        }
    }
}
