//! The Look studio: a panel beside the menu. The menu itself shows what you change.
use super::*;
use crate::{boxes::*, parts::*};

const PARTS: [(&str, &str); 6] =
    [("Looks", "sparkles"), ("Colour", "palette"), ("Picture", "image"), ("Air", "wind"), ("Shape", "shapes"), ("Fonts", "case-sensitive")];
/// Fonts that come with Windows and are good to read, or have a character of their own.
const FONTS: [&str; 14] = [
    "",
    "Bahnschrift",
    "Georgia",
    "Candara",
    "Constantia",
    "Trebuchet MS",
    "Verdana",
    "Palatino Linotype",
    "Sitka Text",
    "Cascadia Mono",
    "Segoe Print",
    "Ink Free",
    "Impact",
    "Gabriola",
];
const BACK: u32 = 1;
const KEEP: u32 = 2;
const PICTURE: u32 = 4;
const SURPRISE: u32 = 5;
const FILE: u32 = 6;
const HOURS: u32 = 7;
const TILT: u32 = 8;
const EVERYWHERE: u32 = 9;
const SCAPE: u32 = 10;
const OWN_COLOUR: u32 = 11;
const FOLLOW: u32 = 12;
const OWN_PICTURE: u32 = 13;
const NO_PICTURE: u32 = 14;
const ALL_FONTS: u32 = 15;
const PART: u32 = 20;
/// The last of the six parts: a font for each kind of text.
const LAST: usize = 5;
/// Which text the fonts are for: all of it, or one of the three kinds.
const KIND: u32 = 30;
const LOOK: u32 = 100;
const OWN: u32 = 200;
const COLOUR: u32 = 400;
const PAINT: u32 = 500;
const TINT: u32 = 600;
const LETTERS: u32 = 700;
/// Plus the weight, so 0 (as it comes) to 900.
const WEIGHT: u32 = 2000;

/// What the sliders change.
const DIALS: [(&str, &str, &str, &str); 6] = [
    ("colour", "Colours", "Grey", "Strong"),
    ("light", "Light", "Dark", "Bright"),
    ("warm", "Warmth", "Cold", "Warm"),
    ("glass", "Glass", "Clear", "Dense"),
    ("round", "Corners", "Square", "Round"),
    ("pace", "Movement", "Calm", "Quick"),
];

pub struct LookStudio {
    begun: bool,
    part: usize,
    /// How it all looked when you came.
    was: Style,
    sliders: Sliders,
    column: Column,
    last_surprise: u32,
    /// Which text gets the font you choose. None is all of it.
    text: Option<usize>,
}
/// How far text can be made smaller and larger, and its letters closer and further apart.
const SIZES: (i8, i8) = (-20, 30);
const APARTS: (i8, i8) = (-4, 16);
fn size_dial() -> u64 {
    id("look text size")
}
fn apart_dial() -> u64 {
    id("look text apart")
}
fn dial(k: &str) -> u64 {
    id(("look dial", k))
}
fn of<'a>(s: &'a mut Style, k: &str) -> &'a mut u32 {
    match k {
        "colour" => &mut s.colour,
        "light" => &mut s.light,
        "warm" => &mut s.warm,
        "glass" => &mut s.glass,
        "round" => &mut s.round,
        "pace" => &mut s.pace,
        air => s.air.entry(air.to_string()).or_insert(0),
    }
}
impl LookStudio {
    fn turn(&mut self, a: &mut App, part: usize) {
        if part == self.part {
            return;
        }
        self.part = part;
        self.column.to_top();
        a.sound(Sound::Section);
        a.ui.want = Some(id(("look part", part)));
    }
    fn slid(&mut self, a: &mut App, (key, v): (u64, f32)) {
        if key == size_dial() || key == apart_dial() {
            let size = key == size_dial();
            let (low, high) = if size { SIZES } else { APARTS };
            let mut n = (f32::from(low) + v * f32::from(high - low)).round() as i8;
            if n.unsigned_abs() < 2 {
                n = 0;
            }
            let mut s = a.s.style.clone();
            for (i, cut) in s.cuts.iter_mut().enumerate() {
                if self.text.is_none_or(|t| t == i) {
                    *(if size { &mut cut.size } else { &mut cut.apart }) = n;
                }
            }
            if s != a.s.style {
                a.s.style = s;
                a.style_changed();
            }
            return;
        }
        let all = DIALS.iter().map(|d| d.0).chain(AIR.iter().map(|p| p.0));
        let Some(k) = all.into_iter().find(|k| dial(k) == key) else { return };
        let n = (v * 100.0).round() as u32;
        // The middle is easy to find again.
        let n = if DIALS.iter().any(|d| d.0 == k) && n.abs_diff(50) < 3 { 50 } else { n };
        let s = &mut a.s.style;
        if *of(s, k) == n {
            return;
        }
        *of(s, k) = n;
        s.air.retain(|_, n| *n > 0);
        a.style_changed();
    }
    /// Cards next to each other, as many as fit.
    #[allow(clippy::too_many_arguments)]
    fn looks(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let u = a.u;
        let gap = 12.0 * u;
        let cw = (w - gap) / 2.0;
        let ch = cw * 0.56;
        let mut cy = y;
        let now = a.s.style.clone();
        let own: Vec<Style> = a.s.styles.clone();
        a.ui.row += 1;
        cy += a.choices(
            "look make",
            x,
            cy,
            w,
            &[
                (Some("image"), "From a picture".into(), false, Act::Tell(PICTURE)),
                (Some("shuffle"), "Surprise me".into(), false, Act::Tell(SURPRISE)),
                (Some("folder-open"), "From a file".into(), false, Act::Tell(FILE)),
            ],
        ) + 16.0 * u;
        let all: Vec<(Style, Src, Act)> = own
            .iter()
            .enumerate()
            .map(|(i, s)| {
                (
                    s.clone(),
                    s.back_src().unwrap_or_else(|| {
                        Src::Paint(PAINTINGS[crate::paint::seed_of(&s.name) as usize % PAINTINGS.len()], s.name.clone(), None)
                    }),
                    Act::Tell(OWN + i as u32),
                )
            })
            .chain(
                READY
                    .iter()
                    .enumerate()
                    .map(|(i, r)| (r.style(), Src::Paint(r.art.0, r.name.into(), Some(r.art.1)), Act::Tell(LOOK + i as u32))),
            )
            .collect();
        for (i, (s, src, act)) in all.into_iter().enumerate() {
            let (col, row) = (i % 2, i / 2);
            if col == 0 {
                a.ui.row += 1;
            }
            let b = r(x + (cw + gap) * col as f32, cy + (ch + gap) * row as f32, cw, ch);
            let key = id(("look", i >= own.len(), &s.name));
            let on = s.like(&now);
            a.picture_card(key, b, &src, (&s.name, ""), on, act);
            if i < own.len()
                && let Some(sp) = a.ui.spot_mut(key)
            {
                sp.alt = act_options(i);
            }
            // Its colour, and what's in the air.
            let c = rgb(&s.accent).unwrap_or([1.0; 3]);
            let (mut px, py, d) = (b.right() - 15.0 * u, b.y + 15.0 * u, 5.5 * u);
            a.g.dot(px, py, d, [c[0], c[1], c[2], 1.0]);
            let size = 13.0 * u;
            for (k, _, icon) in AIR.iter().rev() {
                if s.much(k) > 0.2 {
                    px -= size + 5.0 * u;
                    a.g.icon(icon, px - size * 0.1, py - size / 2.0, size, 2.0, white(0.85));
                }
            }
            self.column.at(key, b.y, b.bottom());
        }
        let n = own.len() + READY.len();
        cy + (ch + gap) * n.div_ceil(2) as f32
    }
    fn slide(&mut self, a: &mut App, (x, y, w): (f32, f32, f32), k: &str, label: &str, ends: Option<(&str, &str)>, zero: f32) -> f32 {
        let key = dial(k);
        let n = *of(&mut a.s.style.clone(), k);
        a.ui.row += 1;
        let said = if zero > 0.0 {
            if n == 50 { "Normal".into() } else { format!("{:+}", n as i32 * 2 - 100) }
        } else if n == 0 {
            "Off".into()
        } else {
            format!("{n}%")
        };
        self.sliders.draw(
            a,
            key,
            (x + 10.0 * a.u, y, w - 20.0 * a.u),
            Slide { label, said: &said, value: n as f32 / 100.0, ends, zero, ..Default::default() },
        );
        let h = slider_height(a, ends.is_some());
        self.column.at(key, y, y + h);
        h + 14.0 * a.u
    }
    fn colour(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let u = a.u;
        let mut cy = y;
        cy += a.small_head("The colour of what you're on", (x, cy, w));
        let now = a.s.style.accent.clone();
        let (d, gap) = (a.m(30.0, 40.0), a.m(9.0, 12.0));
        let fits = (((w + gap) / (d + gap)) as usize).max(4);
        let own = !now.is_empty() && now != "picture" && !ACCENTS.contains(&now.as_str());
        // The one you mixed last stays on its button, chosen or not.
        let mine = if own { now.clone() } else { a.s.own_accent.clone() };
        let mine = rgb(&mine);
        let n = ACCENTS.len() + 2;
        a.ui.row += 1;
        for i in 0..n {
            if i > 0 && i % fits == 0 {
                a.ui.row += 1;
            }
            let b = r(x + (i % fits) as f32 * (d + gap), cy + (i / fits) as f32 * (d + gap), d, d);
            let key = id(("look colour", i));
            let (on, act) = match i {
                _ if i < ACCENTS.len() => (now == ACCENTS[i], Act::Tell(COLOUR + i as u32)),
                _ if i == ACCENTS.len() => (now == "picture", Act::Tell(FOLLOW)),
                _ => (own, Act::Tell(OWN_COLOUR)),
            };
            a.ui.put(&a.g, key, b, act);
            let hot = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let on = a.ui.ease(key ^ 5, on as u8 as f32, 0.2);
            let k = d / 2.0 * (0.82 + 0.1 * hot);
            match i {
                _ if i < ACCENTS.len() => {
                    let c = rgb(ACCENTS[i]).unwrap_or([1.0; 3]);
                    a.g.dot(b.cx(), b.cy(), k * (1.0 - 0.24 * on), [c[0], c[1], c[2], 1.0]);
                }
                _ => {
                    let custom = i == ACCENTS.len() + 1;
                    let c = mine.filter(|_| custom);
                    let k = k * (1.0 - 0.24 * on);
                    match c {
                        Some(c) => a.g.dot(b.cx(), b.cy(), k, [c[0], c[1], c[2], 1.0]),
                        None => a.g.dot(b.cx(), b.cy(), k, white(0.16 + 0.1 * hot)),
                    }
                    // A ring of every colour says that any one can be mixed here.
                    if custom {
                        for turn in 0..16 {
                            let (sin, cos) = (turn as f32 * std::f32::consts::TAU / 16.0).sin_cos();
                            let hue = crate::wheel::from_hsv(turn as f32 * 22.5, 0.85, 1.0);
                            a.g.dot(b.cx() + sin * (k - d * 0.07), b.cy() - cos * (k - d * 0.07), d * 0.07, crate::colours::paint_of(hue));
                        }
                    }
                    let s = d * 0.38;
                    let light = c.is_some_and(|c| c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11 > 0.6);
                    a.g.icon(
                        if custom { "pipette" } else { "image" },
                        b.cx() - s / 2.0,
                        b.cy() - s / 2.0,
                        s,
                        2.0,
                        if light { INK } else { white(1.0) },
                    );
                }
            }
            if on > 0.01 {
                a.g.ring(b.cx(), b.cy(), d / 2.0 - 1.5 * u, 2.0 * a.px(), white(on));
            }
            a.ring(key, b, d / 2.0);
            self.column.at(key, b.y, b.bottom());
        }
        cy += n.div_ceil(fits) as f32 * (d + gap) + 10.0 * u;
        for (k, label, low, high) in &DIALS[..4] {
            cy += self.slide(a, (x, cy, w), k, label, Some((low, high)), 0.5);
        }
        a.ui.row += 1;
        let on = a.s.style.hours;
        let key = id("look hours");
        let h = a.switch_row(key, (x, cy, w), Some("sun-medium"), "The light of the day", on, Act::Tell(HOURS));
        self.column.at(key, cy, cy + h);
        cy + h
    }
    fn picture(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let u = a.u;
        let gap = 12.0 * u;
        let mut cy = y;
        let back = a.s.style.back.clone();
        let half = (w - gap) / 2.0;
        let ch = half * 0.56;
        let file = !back.is_empty() && !back.starts_with("paint ");
        a.ui.row += 1;
        let here = a.scene_home().unwrap_or_else(|| a.painted_home());
        let own = if file {
            a.s.style.back_src().unwrap_or(Src::Paint("trails", "Own".into(), Some(6)))
        } else {
            Src::Paint("trails", "Own".into(), Some(6))
        };
        for (i, (name, line, src, on, act)) in [
            ("What you're on", "Changes as you go", here, back.is_empty(), Act::Tell(NO_PICTURE)),
            ("Your own picture", if file { "Press to change it" } else { "Any picture you have" }, own, file, Act::Tell(OWN_PICTURE)),
        ]
        .into_iter()
        .enumerate()
        {
            let key = id(("look back", i));
            let b = r(x + (half + gap) * i as f32, cy, half, ch);
            a.picture_card(key, b, &src, (name, line), on, act);
            self.column.at(key, b.y, b.bottom());
        }
        cy += ch + 14.0 * u;
        a.ui.row += 1;
        let key = id("look everywhere");
        let on = a.s.style.everywhere;
        let h = a.switch_row(key, (x, cy, w), Some("layers"), "Behind pages too", on, Act::Tell(EVERYWHERE));
        self.column.at(key, cy, cy + h);
        cy += h + 18.0 * u;
        cy += a.small_head("Paintings", (x, cy, w));
        let (kind, tint) =
            back.strip_prefix("paint ").and_then(|p| p.split_once(' ')).map_or(("", 1), |(k, n)| (k, n.parse().unwrap_or(1)));
        // Their colours.
        let d = ((w + 6.0 * u) / 12.0 - 6.0 * u).min(a.m(24.0, 32.0));
        a.ui.row += 1;
        for (i, p) in crate::paint::PALETTES.iter().enumerate() {
            let key = id(("look tint", i));
            let b = r(x + (d + 6.0 * u) * i as f32, cy, d, d);
            a.ui.put(&a.g, key, b, Act::Tell(TINT + i as u32));
            let c = lively(p[2].map(|v| v as f32 / 255.0));
            let on = a.ui.ease(key ^ 5, (i == tint) as u8 as f32, 0.2);
            a.g.dot(b.cx(), b.cy(), d / 2.0 * (0.84 - 0.24 * on), [c[0], c[1], c[2], 1.0]);
            if on > 0.01 {
                a.g.ring(b.cx(), b.cy(), d / 2.0 - 1.5 * u, 2.0 * a.px(), white(on));
            }
            a.ring(key, b, d / 2.0);
            self.column.at(key, b.y, b.bottom());
        }
        cy += d + 14.0 * u;
        let cw = (w - gap * 2.0) / 3.0;
        let ch = cw * 0.6;
        for (i, p) in PAINTINGS.iter().enumerate() {
            if i % 3 == 0 {
                a.ui.row += 1;
            }
            let key = id(("look paint", i));
            let b = r(x + (cw + gap) * (i % 3) as f32, cy + (ch + gap) * (i / 3) as f32, cw, ch);
            a.picture_card(key, b, &Src::Paint(p, "Look".into(), Some(tint)), ("", ""), *p == kind, Act::Tell(PAINT + i as u32));
            self.column.at(key, b.y, b.bottom());
        }
        cy + PAINTINGS.len().div_ceil(3) as f32 * (ch + gap)
    }
    fn air(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let u = a.u;
        let mut cy = y;
        if a.less {
            let t = a.g.words(
                "Moving backgrounds are off now, in Settings or because your computer is busy.",
                font(a.m(12.5, 15.5)).lines(2),
                w,
            );
            a.g.say(&t, x, cy, SOON);
            cy += t.h + 14.0 * u;
        }
        for (k, label, _) in &AIR {
            cy += self.slide(a, (x, cy, w), k, label, None, 0.0);
        }
        a.ui.row += 1;
        let key = id("look scape");
        let on = a.s.scape.seen;
        let h = a.switch_row(key, (x, cy, w), Some("cloud-rain"), "The weather of the soundscape", on, Act::Tell(SCAPE));
        self.column.at(key, cy, cy + h);
        cy + h
    }
    fn shape(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let mut cy = y;
        for (k, label, low, high) in &DIALS[4..] {
            cy += self.slide(a, (x, cy, w), k, label, Some((low, high)), 0.5);
        }
        a.ui.row += 1;
        let key = id("look tilt");
        let on = a.s.style.tilt;
        let h = a.switch_row(key, (x, cy, w), Some("move"), "Tiles lean towards the mouse", on, Act::Tell(TILT));
        self.column.at(key, cy, cy + h);
        cy + h
    }
    /// A font for titles, one for descriptions and one for buttons. At the top is a piece of all three, and you can press each one.
    fn letters(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let u = a.u;
        let mut cy = y;
        a.ui.row += 1;
        let mut all = vec![(Some("a-large-small"), "All".to_string(), self.text.is_none(), Act::Tell(KIND))];
        all.extend(
            TEXTS.iter().enumerate().map(|(i, t)| (Some(t.1), t.0.to_string(), self.text == Some(i), Act::Tell(KIND + 1 + i as u32))),
        );
        cy += a.choices("look text", x, cy, w, &all) + 12.0 * u;
        cy += self.sample(a, (x, cy, w)) + 16.0 * u;
        cy += self.heaviness(a, (x, cy, w));
        let fonts = a.s.style.fonts();
        let now = match self.text {
            Some(i) => Some(fonts[i].clone()),
            None => fonts.iter().all(|f| *f == fonts[0]).then(|| fonts[0].clone()),
        };
        let list = self.fonts(a);
        let h = a.m(38.0, 48.0);
        for (i, name) in list.iter().enumerate() {
            a.ui.row += 1;
            let key = id(("look font", name));
            let b = r(x, cy, w, h);
            a.ui.put(&a.g, key, b, Act::Tell(LETTERS + i as u32));
            let k = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.g.block(b, 12.0 * u, white(0.05 + 0.07 * k));
            let family = if name.is_empty() { a.g.family("Segoe UI Variable Text") } else { a.g.family(name) };
            let t = a.g.words(if name.is_empty() { "The app's own" } else { name }, font(a.m(15.0, 19.0)).family(family), w - 60.0 * u);
            a.g.say(&t, b.x + 14.0 * u, b.cy() - t.h / 2.0, white(1.0));
            if now.as_ref() == Some(name) {
                let s = a.m(16.0, 20.0);
                a.g.icon("check", b.right() - s - 14.0 * u, b.cy() - s / 2.0, s, 2.2, accent(1.0));
            }
            a.ring(key, b, 12.0 * u);
            self.column.at(key, b.y, b.bottom());
            cy += h + 7.0 * u;
        }
        a.ui.row += 1;
        cy + a.choices("look fonts", x, cy + 5.0 * u, w, &[(Some("case-sensitive"), "All fonts".into(), false, Act::Tell(ALL_FONTS))])
            + 5.0 * u
    }
    /// How heavy the chosen kind of text is written: the weights its font comes in.
    fn heaviness(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let u = a.u;
        let fonts = a.s.style.fonts();
        let name = fonts[self.text.unwrap_or(1)].clone();
        let list = if name.is_empty() { vec![300, 400, 500, 600, 700] } else { a.g.weights(&name) };
        let cuts = a.s.style.cuts;
        let now = match self.text {
            Some(i) => Some(cuts[i].weight),
            None => cuts.iter().all(|c| *c == cuts[0]).then_some(cuts[0].weight),
        };
        let mut chips = vec![(None, "As it comes".to_string(), now == Some(0), Act::Tell(WEIGHT))];
        chips.extend(list.iter().map(|g| (None, Cut::name(*g).to_string(), now == Some(*g), Act::Tell(WEIGHT + u32::from(*g)))));
        let mut cy = y + a.small_head("How heavy", (x, y, w));
        a.ui.row += 1;
        cy += a.choices("look weight", x, cy, w, &chips) + 16.0 * u;
        cy += a.small_head("Size and spacing", (x, cy, w));
        let cut = cuts[self.text.unwrap_or(1)];
        for (key, label, n, low, high, ends) in [
            (size_dial(), "Size", cut.size, SIZES.0, SIZES.1, ("Smaller", "Larger")),
            (apart_dial(), "Space between letters", cut.apart, APARTS.0, APARTS.1, ("Tight", "Airy")),
        ] {
            a.ui.row += 1;
            let said = if n == 0 { "Normal".into() } else { format!("{n:+}%") };
            let of = |n: i8| f32::from(n - low) / f32::from(high - low);
            self.sliders.draw(
                a,
                key,
                (x + 10.0 * u, cy, w - 20.0 * u),
                Slide { label, said: &said, value: of(n), ends: Some(ends), zero: of(0), ..Default::default() },
            );
            let h = slider_height(a, true);
            self.column.at(key, cy, cy + h);
            cy += h + 14.0 * u;
        }
        a.ui.row += 1;
        cy - y
    }
    /// A title, a description and a button, each in its own font.
    fn sample(&mut self, a: &mut App, (x, y, w): (f32, f32, f32)) -> f32 {
        let u = a.u;
        let pad = 16.0 * u;
        let inner = w - pad * 2.0;
        let title = a.g.words("The lighthouse keeper", font(a.m(20.0, 29.0)).bold().apart(-0.01).title(), inner);
        let about = "Nobody knows how old the light is. Descriptions look like this, and so do your notes.";
        let about = a.g.words(about, font(a.m(13.0, 17.5)).height(1.42).lines(3).prose(), inner);
        let small = font(a.m(13.5, 17.0)).weight(500).label();
        let bw = a.g.wide("Open", small) + 40.0 * u;
        let bh = a.m(32.0, 40.0);
        let mut cy = y + pad * 0.7;
        let parts = [title.h + 6.0 * u, about.h + 12.0 * u, bh + 8.0 * u];
        let h = pad * 1.4 + parts.iter().sum::<f32>();
        a.g.block(r(x, y, w, h), 14.0 * u, white(0.05));
        a.ui.row += 1;
        let key = id("look sample");
        self.column.at(key, y, y + h);
        for (i, ph) in parts.into_iter().enumerate() {
            let k = id(("look sample", i));
            let b = r(x + 6.0 * u, cy, w - 12.0 * u, ph);
            a.ui.put(&a.g, k, b, Act::Tell(KIND + 1 + i as u32)).mouse_only = true;
            let on = a.ui.ease(k, if self.text == Some(i) { 0.11 } else { a.ui.hot(k) as u8 as f32 * 0.06 }, 0.16);
            a.g.block(b, 10.0 * u, white(on));
            match i {
                0 => a.g.say(&title, x + pad, cy + (ph - title.h) / 2.0, white(1.0)),
                1 => a.g.say(&about, x + pad, cy + (ph - about.h) / 2.0, QUIET),
                _ => {
                    let q = r(x + pad, cy + (ph - bh) / 2.0, bw, bh);
                    a.g.block(q, bh, accent(1.0));
                    let t = a.g.words("Open", small.centre(), bw);
                    a.g.say(&t, q.x, q.cy() - t.h / 2.0, on_accent());
                }
            }
            cy += ph;
        }
        h
    }
    /// The fonts to choose from: good ones that are there, your favourites, and the ones you have now.
    fn fonts(&self, a: &App) -> Vec<String> {
        let mut l: Vec<String> = FONTS.iter().filter(|f| f.is_empty() || a.g.has_family(f)).map(|f| f.to_string()).collect();
        for f in a.s.loved_fonts.iter().take(12).chain(&a.s.style.fonts()) {
            if !l.contains(f) {
                l.push(f.clone());
            }
        }
        l
    }
    fn panel(&self, a: &App) -> R {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let pw = a.m(340.0, 540.0).min(w - 24.0 * u);
        let y = a.top_y() + a.m(34.0, 44.0) + 12.0 * u;
        r(w - pw - 22.0 * u, y, pw, h - y - 22.0 * u)
    }
}
/// The menu of a look of your own.
fn act_options(i: usize) -> Act {
    act(move |a| {
        let Some(s) = a.s.styles.get(i).cloned() else { return };
        let mut o = Options::new(&s.name, a.options_place(true));
        o.add("copy", "Take it over with how it looks now", move |a| {
            let mut now = a.s.style.clone();
            if let Some(l) = a.s.styles.get_mut(i) {
                now.name = l.name.clone();
                *l = now;
                a.s.dirty = true;
                a.sound(Sound::Saved);
            }
        });
        o.add("share-2", "Make a file, to share it", move |a| a.share_look(i));
        o.add("trash-2", "Throw it away", move |a| {
            if i >= a.s.styles.len() {
                return;
            }
            let was = a.s.styles.clone();
            let gone = a.s.styles.remove(i);
            a.s.dirty = true;
            a.toasts.with("trash-2", format!("“{}” is gone. Ctrl+Z brings it back.", gone.name), act(|a| a.undo()));
            a.undo_with(format!("“{}” is back.", gone.name), move |a| {
                a.s.styles = was.clone();
                a.s.dirty = true;
                true
            });
        });
        a.open(o);
    })
}
impl App {
    pub fn open_looks(&mut self) {
        let was = self.s.style.clone();
        self.comes_back = None;
        self.close_all();
        self.settle();
        self.open(LookStudio {
            begun: false,
            part: 0,
            was,
            sliders: Sliders::default(),
            column: Column::default(),
            last_surprise: 0,
            text: None,
        });
    }
    /// The Look studio, with the fonts in front.
    pub fn open_letters(&mut self) {
        self.open_looks();
        self.with_view::<LookStudio, _>(|v, a| v.turn(a, LAST));
    }
    /// A look as a file that someone else can open.
    fn share_look(&mut self, i: usize) {
        let Some(s) = self.s.styles.get(i).cloned() else { return };
        let dir = self.data.join("looks");
        let name: String = s.name.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '-' }).collect();
        let to = dir.join(format!("{}.look.json", name.trim()));
        // A picture of your own stays with you: only its place on this computer would be in there.
        let s = if s.back.starts_with("paint ") { s } else { Style { back: String::new(), ..s } };
        let good = std::fs::create_dir_all(&dir).is_ok()
            && serde_json::to_string_pretty(&s).is_ok_and(|t| crate::base::put_file(&to, t.as_bytes()).is_ok());
        if good {
            self.sound(Sound::Saved);
            self.os.reveal(&to);
        } else {
            self.sound(Sound::Problem);
            self.toasts.problem("The file can't be written.");
        }
    }
    fn keep_look(&mut self) {
        let name = if self.look_name() == "Your own" { String::new() } else { self.look_name() };
        self.open(Form::new("keep look", "Keep this look", "Keep").icon("sparkles").fill("Its name", &name, 1).all_chosen().save(
            |a, f| {
                let name = f.text(0).trim().to_string();
                if name.is_empty() {
                    return Err("Give it a name first.".into());
                }
                let s = Style { name: name.clone(), ..a.s.style.clone() };
                a.s.styles.retain(|l| l.name != name);
                a.s.styles.insert(0, s);
                a.s.dirty = true;
                a.s.add("looks");
                a.sound(Sound::Saved);
                Ok(())
            },
        ));
    }
    fn own_accent(&mut self) {
        let start = [&self.s.style.accent, &self.s.own_accent].into_iter().find_map(|c| parse(c)).unwrap_or([255, 184, 102]);
        self.open_picker("Your own colour", start, |a, c| {
            a.s.style.accent = hex(c);
            a.s.own_accent = hex(c);
            a.s.dirty = true;
            a.style_changed();
            a.sound(Sound::Choose);
        });
    }
}
impl View for LookStudio {
    fn name(&self) -> &'static str {
        "looks"
    }
    fn sort(&self) -> Sort {
        Sort::Sheet
    }
    fn closing(&self) -> Sound {
        Sound::Close
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(id(("look part", self.part)));
        }
        let u = a.u;
        let b = self.panel(a);
        a.panel(b, 22.0 * u);
        let pad = a.m(18.0, 26.0);
        let (x, w) = (b.x + pad, b.w - pad * 2.0);
        // Its name, and what you can do with all of it.
        let changed = !a.s.style.like(&self.was) || a.s.style.name != self.was.name;
        let kept = a.look_name() != "Your own";
        let t = font(a.m(20.0, 28.0)).bold().apart(-0.01);
        let y = b.y + pad;
        let d = a.m(34.0, 44.0);
        let mut right = b.right() - pad;
        a.ui.row = 1;
        let mut tops: Vec<(&'static str, &'static str, Act)> = vec![];
        if changed {
            tops.push(("back", "undo-2", Act::Tell(BACK)));
        }
        if !kept {
            tops.push(("keep", "save", Act::Tell(KEEP)));
        }
        tops.push(("close", "x", act(|a| a.back())));
        for (k, icon, act) in tops.into_iter().rev() {
            let c = r(right - d, y + (t.size * 1.3 - d) / 2.0, d, d);
            a.small(id(("look top", k)), c, "", Some(icon), false, act);
            right -= d + 8.0 * u;
        }
        let q = a.g.words("Look", t, right - x);
        a.g.say(&q, x, y, white(1.0));
        let name = a.look_name();
        a.g.text(&name, x + q.w + 12.0 * u, y + q.h - a.m(13.0, 17.0) * 1.62, font(a.m(13.0, 17.0)), right - x - q.w - 20.0 * u, QUIET);
        let mut cy = y + t.size * 1.3 + 14.0 * u;
        a.ui.row = 2;
        // The parts share the width.
        let gap = 6.0 * u;
        let cw = (w - gap * (PARTS.len() - 1) as f32) / PARTS.len() as f32;
        let ch = a.m(46.0, 60.0);
        for (i, (label, icon)) in PARTS.iter().enumerate() {
            let key = id(("look part", i));
            let c = r(x + (cw + gap) * i as f32, cy, cw, ch);
            a.ui.put(&a.g, key, c, Act::Tell(PART + i as u32)).first = i == self.part;
            let hot = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let on = a.ui.ease(key ^ 5, (i == self.part) as u8 as f32, 0.2);
            a.g.block(c, 12.0 * u, mix(white(0.06 + 0.08 * hot), accent(0.95), on));
            let ink = mix(white(0.85 + 0.15 * hot), on_accent(), on);
            let s = a.m(16.0, 21.0);
            a.g.icon(icon, c.cx() - s / 2.0, c.y + c.h * 0.19, s, 2.0, ink);
            a.g.text(label, c.x, c.bottom() - a.m(11.0, 13.5) * 1.85, font(a.m(11.0, 13.5)).label().weight(550).centre(), c.w, ink);
            a.ring(key, c, 12.0 * u);
        }
        cy += ch + 16.0 * u;
        self.sliders.begin();
        let area = r(x, cy, w, b.bottom() - cy - 4.0 * u);
        a.ui.row = 3;
        let top = self.column.begin(a, area);
        let at = (x, top, w);
        let bottom = match self.part {
            0 => self.looks(a, at),
            1 => self.colour(a, at),
            2 => self.picture(a, at),
            3 => self.air(a, at),
            4 => self.shape(a, at),
            _ => self.letters(a, at),
        };
        self.column.end(a, bottom);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            BACK => {
                let was = self.was.clone();
                a.take_look(was);
                a.sound(Sound::Back);
            }
            KEEP => a.keep_look(),
            PICTURE => {
                if let Some(f) = a.choose_pictures("A look from this picture", false).into_iter().next() {
                    a.look_from(f);
                }
            }
            SURPRISE => {
                self.last_surprise =
                    self.last_surprise.wrapping_mul(1_103_515_245).wrapping_add(if a.testing { 12_345 } else { (a.t * 1000.0) as u32 | 1 });
                a.take_look(surprise(self.last_surprise));
                a.sound(Sound::Choose);
            }
            FILE => {
                let Some(f) = a.os.choose("Open a look", false, &[("Looks", "*.json")], false, None).into_iter().next() else { return };
                match std::fs::read_to_string(&f)
                    .ok()
                    .filter(|t| t.contains("\"accent\""))
                    .and_then(|t| serde_json::from_str::<Style>(&t).ok())
                {
                    Some(s) => {
                        a.s.styles.retain(|l| l.name != s.name);
                        a.s.styles.insert(0, s.clone());
                        a.take_look(s);
                        a.sound(Sound::Choose);
                    }
                    None => {
                        a.sound(Sound::Problem);
                        a.toasts.problem("That file isn't a look.");
                    }
                }
            }
            HOURS => flip(a, |a| &mut a.s.style.hours),
            TILT => flip(a, |a| &mut a.s.style.tilt),
            EVERYWHERE => flip(a, |a| &mut a.s.style.everywhere),
            SCAPE => flip(a, |a| &mut a.s.scape.seen),
            OWN_COLOUR => a.own_accent(),
            FOLLOW => set(a, |s| s.accent = "picture".into()),
            OWN_PICTURE => {
                if let Some(f) = a.choose_pictures("Behind the menu", false).into_iter().next() {
                    set(a, |s| s.back = f.replace('\\', "/"));
                }
            }
            NO_PICTURE => set(a, |s| s.back.clear()),
            ALL_FONTS => {
                a.close(true);
                a.settle();
                a.open_fonts();
                a.comes_back("fonts", |a| a.open_letters());
            }
            _ if n >= WEIGHT => {
                let which = self.text;
                let weight = (n - WEIGHT) as u16;
                set(a, |s| {
                    for (i, cut) in s.cuts.iter_mut().enumerate() {
                        if which.is_none_or(|w| w == i) {
                            (cut.weight, cut.italic) = (weight, false);
                        }
                    }
                });
                a.sound(Sound::Choose);
            }
            _ if n >= LETTERS => {
                if let Some(f) = self.fonts(a).get((n - LETTERS) as usize).cloned() {
                    let which = self.text;
                    set(a, |s| s.set_font(which, &f));
                }
            }
            _ if n >= TINT => {
                let kind = a.s.style.back.strip_prefix("paint ").and_then(|p| p.split(' ').next()).unwrap_or(PAINTINGS[0]).to_string();
                set(a, |s| s.back = format!("paint {kind} {}", n - TINT));
            }
            _ if n >= PAINT => {
                let tint = a.s.style.back.strip_prefix("paint ").and_then(|p| p.split(' ').nth(1)).unwrap_or("1").to_string();
                set(a, |s| s.back = format!("paint {} {tint}", PAINTINGS[(n - PAINT) as usize]));
            }
            _ if n >= COLOUR => set(a, |s| s.accent = ACCENTS[(n - COLOUR) as usize].into()),
            _ if n >= OWN => {
                if let Some(s) = a.s.styles.get((n - OWN) as usize).cloned() {
                    a.take_look(s);
                    a.sound(Sound::Choose);
                }
            }
            _ if n >= LOOK => {
                a.take_look(READY[(n - LOOK) as usize].style());
                a.s.add("looks");
                a.sound(Sound::Choose);
            }
            _ if n >= KIND => {
                self.text = (n > KIND).then(|| (n - KIND - 1) as usize);
                a.sound(Sound::Select);
            }
            _ => self.turn(a, (n - PART) as usize),
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.ctrl || p.alt {
            return false;
        }
        if let Some(v) = self.sliders.key(a, p) {
            self.slid(a, v);
            a.sound(Sound::Move);
            return true;
        }
        match p.key {
            Key::Char('q') => self.turn(a, (self.part + PARTS.len() - 1) % PARTS.len()),
            Key::Char('e') => self.turn(a, (self.part + 1) % PARTS.len()),
            Key::Char('x') | Key::Space => return true,
            _ => return false,
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        if let Some(v) = self.sliders.mouse(a, m) {
            self.slid(a, v);
            return true;
        }
        self.sliders.holds()
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.column.wheel(a, dy);
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, true)
    }
    fn dropped(&mut self, a: &mut App, l: &[String]) -> bool {
        let Some(f) = l.iter().find(|p| crate::vault::is_picture(&p.replace('\\', "/"))) else { return false };
        a.look_from(f.clone());
        true
    }
}
fn set(a: &mut App, f: impl FnOnce(&mut Style)) {
    f(&mut a.s.style);
    a.style_changed();
    a.sound(Sound::Choose);
}
fn flip(a: &mut App, f: impl FnOnce(&mut App) -> &mut bool) {
    let v = f(a);
    *v = !*v;
    let on = *v;
    a.style_changed();
    a.sound(if on { Sound::Tick } else { Sound::Untick });
}
