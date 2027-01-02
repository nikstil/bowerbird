//! How the app looks: its colours, what's behind the menu and what moves there, its corners and its font.
//!
//! A look is one small piece of text, so it can be kept, sent to a friend, or made from a picture.
pub mod page;

use crate::{
    app::*,
    base::*,
    colours::{Rgb, Seen, hex, parse},
    gfx::*,
    pics::*,
    sky::Sky,
    sounds::Sound,
    ui::*,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::mpsc};

/// All numbers go from 0 to 100, and 50 is how the app comes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Style {
    pub name: String,
    /// Empty is white, "picture" goes along with what you're on, anything else is a colour such as #FFB866.
    pub accent: String,
    /// Empty shows what you're on, "paint horizon 3" is one of the paintings, anything else is a file.
    pub back: String,
    /// The background is behind pages too.
    pub everywhere: bool,
    /// What moves behind the menu: how much of each.
    pub air: BTreeMap<String, u32>,
    pub colour: u32,
    pub light: u32,
    pub warm: u32,
    pub glass: u32,
    pub round: u32,
    pub pace: u32,
    /// The light goes along with the time of the day.
    pub hours: bool,
    /// Tiles lean towards the mouse.
    pub tilt: bool,
    /// The font of descriptions and notes, and of everything else that has none of its own. Empty is the app's own.
    pub font: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub titles: Option<String>,
    /// Buttons, tabs and small names.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<String>,
    /// How heavy titles, descriptions and buttons are written.
    #[serde(skip_serializing_if = "plain_cuts")]
    pub cuts: [Cut; 3],
}
fn plain_cuts(c: &[Cut; 3]) -> bool {
    *c == [Cut::default(); 3]
}
/// Where one of the three kinds of text is in a list, and what they're called.
pub const TEXTS: [(&str, &str); 3] = [("Titles", "heading"), ("Descriptions", "text"), ("Buttons", "square-mouse-pointer")];
impl Default for Style {
    fn default() -> Style {
        Style {
            name: "Clear".into(),
            accent: String::new(),
            back: String::new(),
            everywhere: false,
            air: BTreeMap::new(),
            colour: 50,
            light: 50,
            warm: 50,
            glass: 50,
            round: 50,
            pace: 50,
            hours: false,
            tilt: true,
            font: String::new(),
            titles: None,
            labels: None,
            cuts: Default::default(),
        }
    }
}
/// What can move behind the menu.
pub const AIR: [(&str, &str, &str); 9] = [
    ("rain", "Rain", "cloud-rain"),
    ("pane", "Drops on the glass", "droplets"),
    ("snow", "Snow", "snowflake"),
    ("sparks", "Sparks", "flame"),
    ("stars", "Stars", "star"),
    ("flies", "Fireflies", "bug"),
    ("dust", "Dust in the light", "sun-medium"),
    ("waves", "Waves of light", "waves"),
    ("mist", "Mist", "cloud-fog"),
];
/// The colours you can choose for what you're on.
pub const ACCENTS: [&str; 14] = [
    "", "#A9D1FF", "#7FB2FF", "#8FA2FF", "#BFA2FF", "#F29BE0", "#FF7FA8", "#FF7C6E", "#FFB06A", "#FFD67F", "#D3EE7C", "#8FE3A0", "#6FE3D6",
    "#8ADDF5",
];

/// A look that comes with the app.
struct Ready {
    name: &'static str,
    accent: &'static str,
    air: &'static [(&'static str, u32)],
    /// Colour, light, warmth, glass, corners.
    tone: [u32; 5],
    hours: bool,
    font: &'static str,
    back: &'static str,
    art: (&'static str, usize),
}
const fn ready(
    name: &'static str,
    accent: &'static str,
    air: &'static [(&'static str, u32)],
    tone: [u32; 5],
    art: (&'static str, usize),
) -> Ready {
    Ready { name, accent, air, tone, hours: false, font: "", back: "", art }
}
const READY: [Ready; 15] = [
    ready("Clear", "", &[], [50; 5], ("landscape", 1)),
    ready("Midnight", "#A9D1FF", &[("stars", 75), ("mist", 18)], [54, 36, 40, 50, 50], ("aurora", 6)),
    ready("Campfire", "#FFB06A", &[("sparks", 75), ("dust", 15)], [54, 38, 74, 45, 50], ("halo", 5)),
    ready("First snow", "#CFE6FF", &[("snow", 72)], [34, 50, 34, 55, 60], ("forest", 11)),
    ready("Deep sea", "#6FE3D6", &[("waves", 80), ("mist", 25)], [60, 40, 38, 50, 65], ("ribbons", 7)),
    ready("Fireflies", "#D3EE7C", &[("flies", 90), ("mist", 35), ("stars", 25)], [50, 36, 52, 45, 50], ("forest", 2)),
    ready("Rainy window", "#A9C4DE", &[("rain", 60), ("pane", 80)], [34, 44, 38, 60, 50], ("lights", 1)),
    Ready { hours: true, ..ready("Golden hour", "#FFD28A", &[("dust", 85)], [62, 56, 74, 45, 55], ("horizon", 5)) },
    ready("Neon", "#FF5FD2", &[("waves", 75)], [92, 44, 46, 70, 30], ("facets", 8)),
    ready("Cinema", "#FF7C6E", &[("dust", 30)], [0, 40, 50, 40, 18], ("horizon", 3)),
    Ready { font: "Bahnschrift", ..ready("Blueprint", "#7FB2FF", &[], [36, 44, 34, 30, 0], ("contours", 1)) },
    Ready { font: "Georgia", ..ready("Storybook", "#F2D6A2", &[("dust", 40), ("mist", 12)], [44, 46, 66, 50, 40], ("map", 10)) },
    Ready { font: "Cascadia Mono", ..ready("Arcade", "#8CFF9E", &[("stars", 45)], [84, 42, 46, 35, 0], ("weave", 2)) },
    ready("Silver", "#E3E9F2", &[("mist", 45)], [6, 48, 46, 30, 100], ("crests", 4)),
    Ready {
        back: "paint city 6",
        ..ready("City in the rain", "#8FE3FF", &[("rain", 55), ("pane", 35)], [50, 46, 60, 50, 55], ("city", 6))
    },
];
impl Ready {
    fn style(&self) -> Style {
        let [colour, light, warm, glass, round] = self.tone;
        Style {
            name: self.name.into(),
            accent: self.accent.into(),
            back: self.back.into(),
            air: self.air.iter().map(|(k, n)| (k.to_string(), *n)).collect(),
            colour,
            light,
            warm,
            glass,
            round,
            hours: self.hours,
            font: self.font.into(),
            ..Default::default()
        }
    }
}
impl Style {
    /// The fonts of titles, descriptions and buttons.
    pub fn fonts(&self) -> [String; 3] {
        [self.titles.as_ref().unwrap_or(&self.font).clone(), self.font.clone(), self.labels.as_ref().unwrap_or(&self.font).clone()]
    }
    /// Another font for one of the three, or for all of them.
    pub fn set_font(&mut self, which: Option<usize>, name: &str) {
        let mut l = self.fonts();
        match which {
            Some(i) => l[i] = name.into(),
            None => l = [const { String::new() }; 3].map(|_: String| name.to_string()),
        }
        let [titles, font, labels] = l;
        self.titles = (titles != font).then_some(titles);
        self.labels = (labels != font).then_some(labels);
        self.font = font;
    }
    /// Another style for one of the three, or for all of them.
    pub fn set_cut(&mut self, which: Option<usize>, cut: Cut) {
        // Size and spacing are chosen apart from the face, so they stay.
        for (i, c) in self.cuts.iter_mut().enumerate() {
            if which.is_none_or(|w| w == i) {
                (c.weight, c.italic) = (cut.weight, cut.italic);
            }
        }
    }
    pub fn much(&self, k: &str) -> f32 {
        self.air.get(k).map_or(0.0, |n| (*n).min(100) as f32 / 100.0)
    }
    /// Whether it does the same as another one, whatever they're called.
    fn like(&self, o: &Style) -> bool {
        Style { name: String::new(), ..self.clone() } == Style { name: String::new(), ..o.clone() }
    }
    /// The painting or file behind everything.
    pub fn back_src(&self) -> Option<Src> {
        back_of(&self.back)
    }
}
/// "paint horizon 3", or a file.
pub fn back_of(s: &str) -> Option<Src> {
    if s.is_empty() {
        return None;
    }
    if let Some(p) = s.strip_prefix("paint ") {
        let (kind, n) = p.split_once(' ').unwrap_or((p, "0"));
        let kind = PAINTINGS.iter().find(|k| **k == kind)?;
        return Some(Src::Paint(kind, "Look".into(), n.parse().ok()));
    }
    let look = || Some(std::fs::metadata(s).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64);
    // (It's asked for with every picture, and a file somewhere else can take its time.)
    type Seen = std::collections::BTreeMap<String, (std::time::Instant, Option<i64>)>;
    thread_local!(static SEEN: std::cell::RefCell<Seen> = const { std::cell::RefCell::new(Seen::new()) });
    let time = SEEN.with_borrow_mut(|l| match l.get(s) {
        Some((at, t)) if at.elapsed().as_secs() < 2 && t.is_some() => *t,
        _ => {
            let t = look();
            l.insert(s.into(), (std::time::Instant::now(), t));
            t
        }
    })?;
    Some(Src::File(s.into(), time))
}
pub const PAINTINGS: [&str; 15] = [
    "landscape",
    "ribbons",
    "contours",
    "lights",
    "crest",
    "crests",
    "horizon",
    "forest",
    "facets",
    "trails",
    "halo",
    "weave",
    "map",
    "aurora",
    "city",
];

/// A colour that's light and lively enough to stand out on dark pictures.
pub fn lively(c: [f32; 3]) -> [f32; 3] {
    let (most, least) = (c.iter().fold(0.0f32, |a, b| a.max(*b)), c.iter().fold(1.0f32, |a, b| a.min(*b)));
    if most < 0.02 || most - least < 0.03 {
        return [0.92, 0.95, 1.0];
    }
    // As pure as it gets, then a good part of white.
    std::array::from_fn(|i| 0.42 + 0.58 * ((c[i] - least) / (most - least)) * 0.92 + 0.04)
}
fn rgb(s: &str) -> Option<[f32; 3]> {
    parse(s).map(|c| c.map(|v| v as f32 / 255.0))
}
/// The light of an hour: its colour and how much of it there is. It knows roughly when the sun rises and sets in Europe.
fn light_of(now: i64) -> ([f32; 3], f32) {
    let hour = now.rem_euclid(DAY) as f32 / 3600.0;
    let winter = (((now / DAY) as f32 - 354.0) / 365.25 * std::f32::consts::TAU).cos();
    let (up, down) = (7.0 + 1.6 * winter, 19.25 - 2.75 * winter);
    const NIGHT: ([f32; 3], f32) = ([0.62, 0.70, 1.0], 0.6);
    let l = [
        (0.0, NIGHT),
        (up - 1.2, NIGHT),
        (up - 0.2, ([1.0, 0.76, 0.76], 0.5)),
        (up + 1.0, ([1.0, 0.86, 0.70], 0.42)),
        (up + 2.6, ([1.0, 0.97, 0.90], 0.15)),
        ((up + down) / 2.0, ([1.0, 1.0, 1.0], 0.0)),
        (down - 1.8, ([1.0, 0.93, 0.78], 0.25)),
        (down - 0.4, ([1.0, 0.74, 0.48], 0.55)),
        (down + 0.6, ([0.84, 0.62, 0.86], 0.55)),
        (down + 1.6, NIGHT),
        (24.0, NIGHT),
    ];
    let i = l.iter().rposition(|p| p.0 <= hour).unwrap_or(0).min(l.len() - 2);
    let k = ((hour - l[i].0) / (l[i + 1].0 - l[i].0).max(0.01)).within(0.0, 1.0);
    let mix = |a: f32, b: f32| a + (b - a) * k;
    (std::array::from_fn(|c| mix(l[i].1.0[c], l[i + 1].1.0[c])), mix(l[i].1.1, l[i + 1].1.1))
}

/// A look made of a picture: its own colours, and the weather that goes with them.
fn look_of(file: &str) -> Option<Style> {
    let px = pixels(&Src::File(file.into(), 0), 360)?;
    let all = px.px.chunks_exact(4).step_by(7);
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    for p in all {
        for i in 0..3 {
            sum[i] += p[2 - i] as f32 / 255.0;
        }
        n += 1.0;
    }
    let mean = sum.map(|v| v / n.max(1.0));
    let bright = mean[0] * 0.3 + mean[1] * 0.59 + mean[2] * 0.11;
    let list = Seen::of(px).palette(7);
    let pure = |c: &Rgb| {
        let (a, b) = (*c.iter().max().unwrap() as f32, *c.iter().min().unwrap() as f32);
        (a - b) / 255.0 * (0.35 + a / 255.0)
    };
    let best = list.iter().map(|s| s.c).max_by(|a, b| pure(a).total_cmp(&pure(b)))?;
    let accent = lively(best.map(|v| v as f32 / 255.0));
    let warm = mean[0] - mean[2];
    let green = mean[1] - (mean[0] + mean[2]) / 2.0;
    let mut air = BTreeMap::new();
    let mut add = |k: &str, n: u32| {
        air.insert(k.to_string(), n);
    };
    match () {
        _ if green > 0.03 && bright < 0.42 => {
            add("flies", 70);
            add("mist", 30);
        }
        _ if warm > 0.07 && bright < 0.35 => add("sparks", 55),
        _ if warm > 0.05 => add("dust", 75),
        _ if bright < 0.24 => add("stars", 70),
        _ if warm < -0.05 && bright > 0.55 => add("snow", 55),
        _ if warm < -0.05 => add("waves", 60),
        _ => add("dust", 35),
    }
    let name = crate::vault::stem(&file.replace('\\', "/")).to_string();
    Some(Style { name, accent: hex(accent.map(|v| (v * 255.0) as u8)), back: file.into(), air, ..Default::default() })
}
/// Something nobody thought of: colours that go together, and one or two things in the air.
fn surprise(seed: u32) -> Style {
    let mut dice = crate::paint::Rand::new(seed);
    let mut of = |n: usize| (dice.next() * n as f64) as usize % n.max(1);
    let accent = ACCENTS[1 + of(ACCENTS.len() - 1)];
    let mut air = BTreeMap::new();
    for _ in 0..1 + of(2) {
        air.insert(AIR[of(AIR.len())].0.to_string(), 35 + of(55) as u32);
    }
    let back = if of(3) == 0 { format!("paint {} {}", PAINTINGS[of(PAINTINGS.len())], of(12)) } else { String::new() };
    // Mostly only titles get another font, so everything stays easy to read.
    let font = ["", "", "", "Bahnschrift", "Georgia", "Constantia", "Candara", "Trebuchet MS"][of(8)];
    Style {
        name: "Surprise".into(),
        accent: accent.into(),
        back,
        air,
        colour: 30 + of(60) as u32,
        light: 38 + of(18) as u32,
        warm: 30 + of(45) as u32,
        glass: 30 + of(40) as u32,
        round: [0, 25, 50, 50, 75, 100][of(6)],
        titles: (!font.is_empty()).then(|| font.into()),
        ..Default::default()
    }
}

/// A look that comes with the app, by its name.
pub fn ready_look(name: &str) -> Option<Style> {
    READY.iter().find(|r| r.name == name).map(|r| r.style())
}
/// All looks that come with the app, with a painting that goes with each.
pub fn ready_names() -> impl Iterator<Item = (Style, Src)> {
    READY.iter().map(|r| (r.style(), Src::Paint(r.art.0, r.name.into(), Some(r.art.1))))
}

impl App {
    /// Something about the look changed: everything that's drawn from now on goes by it.
    pub fn style_changed(&mut self) {
        let s = &self.s.style;
        let k = s.round.min(100) as f32 / 50.0;
        set_theme(Theme {
            round: if k > 1.0 { 1.0 + (k - 1.0) * 1.1 } else { k },
            glass: 0.35 + 1.3 * s.glass.min(100) as f32 / 100.0,
            ..theme()
        });
        self.ui.pace = 2.0f32.powf((50.0 - s.pace.min(100) as f32) / 50.0);
        let fonts = s.fonts().map(|f| if !f.is_empty() && self.g.has_family(&f) { f } else { String::new() });
        let cuts = s.cuts;
        self.fonts_in_panes(&fonts, cuts);
        if self.g.set_fonts(&fonts, cuts) {
            // Pages that keep words they have already laid out make them again.
            self.renew();
        }
        self.s.dirty = true;
        self.ui.moving = true;
    }
    pub fn take_look(&mut self, s: Style) {
        self.s.style = s;
        self.style_changed();
    }
    /// The accent colour goes to where it should be. Called once for every picture.
    pub fn tend_style(&mut self) {
        let to = match self.s.style.accent.as_str() {
            "" => [1.0; 3],
            "picture" => self.picture_tint().map_or([1.0; 3], lively),
            c => rgb(c).unwrap_or([1.0; 3]),
        };
        let accent = std::array::from_fn(|i| self.ui.ease(id(("accent", i)), to[i], 0.5));
        let t = theme();
        if t.accent != accent {
            set_theme(Theme { accent, ..t });
        }
    }
    /// What you chose to have behind the menu.
    pub fn look_sky(&self) -> Sky {
        let s = &self.s.style;
        let (light, much) = if s.hours { light_of(self.now) } else { ([1.0; 3], 0.0) };
        let of = |n: u32| n.min(100) as f32 / 50.0;
        Sky {
            rain: s.much("rain"),
            pane: s.much("pane"),
            snow: s.much("snow"),
            sparks: s.much("sparks"),
            stars: s.much("stars"),
            flies: s.much("flies"),
            dust: s.much("dust"),
            waves: s.much("waves"),
            mist: s.much("mist"),
            light: [light[0], light[1], light[2], much],
            accent: theme().accent,
            grade: [if s.colour > 50 { 1.0 + (of(s.colour) - 1.0) * 0.8 } else { of(s.colour) }, 0.4 + 0.6 * of(s.light), of(s.warm) - 1.0],
            ..Default::default()
        }
    }
    /// The look of a picture. It's read beside everything else, because large ones take a moment.
    pub fn look_from(&mut self, file: String) {
        let (send, get) = mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send(look_of(&file));
            wake();
        });
        self.busy_with.push(Box::new(move |a| {
            match get.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(Some(s)) => {
                    a.take_look(s);
                    a.s.add("looks");
                    a.sound(Sound::Choose);
                }
                _ => {
                    a.sound(Sound::Problem);
                    a.toasts.problem("That picture can't be read.");
                }
            }
            false
        }));
    }
    /// The name of the look, or that it's your own.
    pub fn look_name(&self) -> String {
        let s = &self.s.style;
        let known = READY.iter().map(|r| r.style()).chain(self.s.styles.iter().cloned()).find(|r| r.like(s));
        known.map_or("Your own".into(), |r| r.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_light_goes_round_the_day() {
        let day = 20_812 * DAY; // 25 December 2026
        for h in 0..48 {
            let (c, k) = light_of(day + h * 1800);
            assert!((0.0..=0.7).contains(&k) && c.iter().all(|v| (0.5..=1.0).contains(v)), "{h}: {c:?} {k}");
        }
        assert!(light_of(day + 12 * 3600).1 < 0.1);
        assert!(light_of(day + 2 * 3600).1 > 0.5);
        // The sun sets earlier in winter.
        assert!(light_of(day + 17 * 3600).1 > light_of(day + 180 * DAY + 17 * 3600).1);
    }
    #[test]
    fn looks_keep_their_text() {
        for r in &READY {
            let s = r.style();
            let t = serde_json::to_string(&s).unwrap();
            assert_eq!(serde_json::from_str::<Style>(&t).unwrap(), s);
            assert!(s.air.keys().all(|k| AIR.iter().any(|a| a.0 == k)) && (s.accent.is_empty() || rgb(&s.accent).is_some()), "{}", r.name);
        }
        for i in 0..200 {
            let s = surprise(i * 977 + 3);
            assert!(s.back.is_empty() || s.back_src().is_some(), "{}", s.back);
        }
    }
    #[test]
    fn colours_get_light_enough() {
        for c in [[0.1, 0.05, 0.02], [0.5, 0.5, 0.52], [0.0, 0.0, 0.4]] {
            let l = lively(c);
            assert!(l[0] * 0.3 + l[1] * 0.59 + l[2] * 0.11 > 0.45, "{l:?}");
        }
    }
}
