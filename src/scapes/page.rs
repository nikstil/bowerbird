//! The page of the soundscapes: places to pick from, and every sound with its two dials.
use super::{SLEEP, mix::*, music::MOODS, parts_of};
use crate::base::Within;
use crate::boxes::{Form, Options};
use crate::parts::*;
use crate::{app::*, base::amount, gfx::*, pages::*, pics::Src, sounds::Sound, ui::*};

const PLAY: u32 = 1;
const SLEEPS: u32 = 2;
const SURPRISE: u32 = 3;
const KEEP: u32 = 4;
const CHANGES: u32 = 5;
const TIMER: u32 = 6;
const SEEN: u32 = 7;
const MOOD: u32 = 20;
const PLACE: u32 = 100;
const TILE: u32 = 1000;
const TILE_MENU: u32 = 2000;
const PLACE_MENU: u32 = 3000;

fn tile_id(i: usize) -> u64 {
    id(("scape sound", i))
}
fn place_id(name: &str) -> u64 {
    id(("scape place", name))
}
fn loud_id() -> u64 {
    id("scape loud")
}
fn tone_id() -> u64 {
    id("scape tone")
}
fn all_id() -> u64 {
    id("scape all")
}
/// The place's picture. A mix of your own gets one that's painted from its name.
pub fn place_art(name: &str) -> Src {
    match PLACES.iter().find(|p| p.name == name) {
        Some(p) => Src::Paint(p.art.0, p.name.into(), Some(p.art.1)),
        None => {
            let kinds = ["halo", "lights", "ribbons", "aurora", "horizon", "contours"];
            let n: usize = name.bytes().map(|b| b as usize).sum();
            Src::Paint(kinds[n % kinds.len()], name.into(), Some(n % 12))
        }
    }
}
/// "24 min left"
fn left_said(secs: f64) -> String {
    let m = (secs / 60.0).ceil() as u32;
    if m > 1 { format!("{m} min left") } else { "Fading out".into() }
}

#[derive(Default)]
pub struct Scapes {
    body: Body,
    rail: Rail,
    sliders: Sliders,
    /// The sound whose dials you see.
    at: usize,
    places: Vec<String>,
    begun: bool,
}
impl App {
    pub fn open_scapes(&mut self) {
        self.page(Scapes::default());
    }
    fn name_mix(&mut self) {
        let taken = |a: &App, n: &str| {
            PLACES.iter().any(|p| p.name.eq_ignore_ascii_case(n)) || a.s.scape.own.iter().any(|m| m.name.eq_ignore_ascii_case(n))
        };
        let f = Form::new("mix name", "Keep this mix", "Keep it")
            .icon("save")
            .field("What's it called?", 1)
            .says(move |a, f| {
                let n = f.text(0).trim();
                if PLACES.iter().any(|p| p.name.eq_ignore_ascii_case(n)) {
                    "One of the places already has this name.".into()
                } else if taken(a, n) {
                    format!("This takes the place of your mix “{n}”.")
                } else {
                    format!("It keeps {} the way they are now.", amount(a.s.scape.parts.len(), "sound"))
                }
            })
            .save(|a, f| {
                let name = f.text(0).trim().to_string();
                if name.is_empty() {
                    return Err("Give it a name first.".into());
                }
                if PLACES.iter().any(|p| p.name.eq_ignore_ascii_case(&name)) {
                    return Err("One of the places already has this name.".into());
                }
                let s = &mut a.s.scape;
                let mine = super::Mine { name: name.clone(), parts: s.parts.clone(), mood: s.mood };
                match s.own.iter_mut().find(|m| m.name.eq_ignore_ascii_case(&name)) {
                    Some(m) => *m = mine,
                    None => s.own.insert(0, mine),
                }
                s.place = name.clone();
                a.s.dirty = true;
                a.s.add("mixes");
                a.toasts.plain(format!("“{name}” is with your places now."));
                a.with_view::<Scapes, _>(|v, a| v.changed(a));
                Ok(())
            });
        self.open(f);
    }
    /// How long until it goes quiet.
    pub fn choose_sleep(&mut self) {
        let mut o = Options::new("Go quiet by itself", self.options_place(true));
        for m in SLEEP {
            o.add("moon", &format!("In {m} minutes"), move |a| {
                a.sleep_in(Some(m));
                a.toasts.with("moon", format!("Everything fades out in {m} minutes."), Act::None);
            });
        }
        if self.scape.until.is_some() {
            o.gap();
            o.add("x", "Don't stop by itself", |a| a.sleep_in(None));
        }
        self.open(o);
    }
}
impl Scapes {
    fn fill(&mut self, a: &App) {
        self.places = a.s.scape.own.iter().map(|m| m.name.clone()).chain(PLACES.iter().map(|p| p.name.to_string())).collect();
    }
    fn parts_of(a: &App, name: &str) -> super::Parts {
        a.s.scape
            .own
            .iter()
            .find(|m| m.name == name)
            .map(|m| m.parts.clone())
            .or_else(|| PLACES.iter().find(|p| p.name == name).map(parts_of))
            .unwrap_or_default()
    }
    /// Changes one sound. It isn't the place any more that it came from.
    fn set(&mut self, a: &mut App, i: usize, loud: u32, tone: u32) {
        let k = KINDS[i].key;
        let was = a.s.scape.parts.get(k).copied();
        if loud == 0 {
            a.s.scape.parts.remove(k);
        } else {
            a.s.scape.parts.insert(k.into(), (loud.min(100), tone.min(100)));
        }
        if was != a.s.scape.parts.get(k).copied() {
            a.s.scape.place.clear();
            a.s.dirty = true;
            if loud > 0 && !a.scape_plays() {
                let until = a.scape.until;
                a.turn_scape(true);
                a.scape.until = until;
            }
            if a.s.scape.parts.is_empty() {
                a.scape.on = false;
            }
        }
        self.at = i;
        a.ui.moving = true;
    }
    fn now(a: &App, i: usize) -> (u32, u32) {
        a.s.scape.parts.get(KINDS[i].key).copied().unwrap_or((0, 50))
    }
    fn toggle(&mut self, a: &mut App, i: usize) {
        let (loud, tone) = Self::now(a, i);
        self.set(a, i, if loud > 0 { 0 } else { 60 }, tone);
        a.sound(if loud > 0 { Sound::Untick } else { Sound::Tick });
    }
    fn louder(&mut self, a: &mut App, i: usize, by: i32) {
        let (loud, tone) = Self::now(a, i);
        let to = (loud as i32 + by).within(0, 100) as u32;
        a.sound(if to == loud { Sound::End } else { Sound::Move });
        self.set(a, i, to, tone);
    }
    /// A new mix by chance: a few sounds that go together.
    fn surprise(&mut self, a: &mut App) {
        const BEDS: [&str; 8] = ["rain", "wind", "waves", "stream", "train", "space", "window", "hush"];
        const LIFE: [&str; 7] = ["fire", "birds", "crickets", "cafe", "library", "cat", "thunder"];
        const SMALL: [&str; 4] = ["clock", "chimes", "music", "wind"];
        let mut d = super::dsp::Dice::new((a.t * 1000.0) as u32 ^ a.now as u32);
        let mut parts = super::Parts::new();
        parts.insert(d.of(&BEDS).to_string(), (d.between(55.0, 80.0) as u32, d.between(10.0, 80.0) as u32));
        parts.insert(d.of(&LIFE).to_string(), (d.between(40.0, 70.0) as u32, d.between(10.0, 80.0) as u32));
        if d.chance(0.7) {
            parts.insert(d.of(&SMALL).to_string(), (d.between(18.0, 45.0) as u32, d.between(5.0, 90.0) as u32));
        }
        let s = &mut a.s.scape;
        (s.parts, s.mood) = (parts, (d.unit() * MOODS.len() as f32) as usize % MOODS.len());
        s.place.clear();
        let until = a.scape.until;
        a.turn_scape(true);
        a.scape.until = until;
        a.sound(Sound::Choose);
        self.at = a.s.scape.parts.keys().next().and_then(|k| which(k)).unwrap_or(0);
    }
    fn here(&self, a: &App) -> Option<usize> {
        (0..COUNT).find(|i| tile_id(*i) == a.ui.focus)
    }
    fn slide(&mut self, a: &mut App, key: u64, v: f32) {
        let v = (v * 100.0).round() as u32;
        let (loud, tone) = Self::now(a, self.at);
        if key == all_id() {
            a.s.scape.volume = v;
            a.s.dirty = true;
            a.ui.moving = true;
        } else if key == loud_id() {
            self.set(a, self.at, v, tone);
        } else if key == tone_id() {
            // A sound that's off comes on, so you hear what you change.
            self.set(a, self.at, if loud == 0 { 60 } else { loud }, v);
        }
    }
    fn draw_places(&mut self, a: &mut App, x: f32, y: f32, w: f32) -> f32 {
        let (u, cw, ch) = (a.u, a.m(148.0, 206.0), a.m(84.0, 112.0));
        let gap = 14.0 * u;
        let all = self.places.len() as f32 * (cw + gap) - gap;
        let at = self.rail.begin(a, r(x, y, w, ch), all);
        for (i, name) in self.places.iter().enumerate() {
            let left = i as f32 * (cw + gap);
            let b = r(x + left - at, y, cw, ch);
            let key = place_id(name);
            self.rail.at(key, left, left + cw);
            if b.right() < x - 60.0 * u || b.x > x + w + 60.0 * u {
                a.ui.put(&a.g, key, b, Act::Tell(PLACE + i as u32));
                continue;
            }
            let mine = i < a.s.scape.own.len();
            let on = a.s.scape.place == *name && a.scape_plays();
            a.picture_card(
                key,
                b,
                &place_art(name),
                (name, if mine { "Your mix" } else { "" }),
                a.s.scape.place == *name,
                Act::Tell(PLACE + i as u32),
            );
            if let Some(s) = a.ui.spot_mut(key) {
                s.alt = Act::Tell(PLACE_MENU + i as u32);
            }
            if on {
                a.dancing(b.right() - 14.0 * u, b.bottom() - 13.0 * u, a.m(13.0, 17.0), white(0.95));
            }
        }
        self.rail.end(a);
        ch
    }
    fn draw_tile(&mut self, a: &mut App, i: usize, b: R) {
        let (u, key, k) = (a.u, tile_id(i), &KINDS[i]);
        let (loud, _) = Self::now(a, i);
        a.ui.put(&a.g, key, b, Act::Tell(TILE + i as u32)).alt = Act::Tell(TILE_MENU + i as u32);
        let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
        let on = a.ui.ease(key ^ 5, (loud > 0) as u8 as f32, 0.2);
        let level = a.ui.ease(key ^ 7, loud as f32 / 100.0, 0.12);
        let rad = 16.0 * u;
        a.g.glass(b, rad, mix(GLASS, GLASS_HOT, hot), 0.08 + 0.2 * hot + 0.12 * on);
        if level > 0.004 {
            // It fills up from below.
            let top = b.bottom() - b.h * level;
            a.g.clip(r(b.x, top, b.w, b.bottom() - top));
            a.g.block(b, rad, white(0.10 + 0.05 * hot));
            a.g.unclip();
            a.g.fill(r(b.x + 1.0 * a.px(), top, b.w - 2.0 * a.px(), a.px().max(1.0)), white(0.30 * on));
        }
        let size = a.m(24.0, 32.0);
        let (cx, cy) = (b.cx(), b.y + b.h * 0.41);
        // It lights up with what you hear.
        let heard = if loud > 0 && a.scape_plays() {
            ((20.0 * a.scape.live.heard(i).max(1e-5).log10() + 62.0) / 44.0).within(0.0, 1.0)
        } else {
            0.0
        };
        if heard > 0.02 {
            a.g.lamp(cx, cy, size * (1.5 + 0.9 * heard), white(0.34 * heard));
        }
        a.g.icon(k.icon, cx - size / 2.0, cy - size / 2.0, size, 1.8, white(0.62 + 0.38 * on.max(hot)));
        let t = font(a.m(12.5, 15.5)).label().weight(550).centre();
        a.g.text(k.name, b.x + 6.0 * u, b.bottom() - a.m(12.0, 16.0) - t.size * 1.35, t, b.w - 12.0 * u, white(0.72 + 0.28 * on.max(hot)));
        if hot > 0.05 && loud > 0 {
            a.g.text(&format!("{loud}"), b.x, b.y + 9.0 * u, font(a.m(11.5, 13.5)).digits().right(), b.w - 12.0 * u, white(0.7 * hot));
        }
        a.ring(key, b, rad);
    }
    /// The dials of the sound you're on, and how loud everything is.
    fn draw_dials(&mut self, a: &mut App, x: f32, y: f32, w: f32) -> f32 {
        let (u, k, i) = (a.u, &KINDS[self.at], self.at);
        let (loud, tone) = Self::now(a, i);
        let pad = 24.0 * u;
        let two = w > 760.0 * a.dpi;
        let sh = slider_height(a, true);
        let moods = i == MUSIC;
        let head = a.m(17.0, 23.0) * 1.3;
        let chips = if moods { a.m(32.0, 40.0) + 16.0 * u } else { 0.0 };
        let high =
            pad * 2.0 + if two { sh.max(head) } else { head + 14.0 * u + sh } + if Self::three(a, w) { 0.0 } else { sh + 16.0 * u } + chips;
        let b = r(x, y, w, high);
        a.g.glass(b, 20.0 * u, GLASS, 0.1);
        let size = a.m(24.0, 32.0);
        let ty = if two { y + pad + (sh - size) / 2.0 } else { y + pad };
        a.g.icon(k.icon, x + pad, ty, size, 1.8, white(1.0));
        let name = font(a.m(17.0, 23.0)).weight(650);
        let nw = if two { a.m(130.0, 190.0) } else { w - pad * 2.0 - size };
        a.g.text(k.name, x + pad + size + 16.0 * u, ty + size / 2.0 - name.size * 0.665, name, nw, white(1.0));
        let from = if two { x + pad + size + 16.0 * u + nw + 20.0 * u } else { x + pad };
        let room = x + w - pad - from;
        let gap = 40.0 * u;
        let sy = if two { y + pad } else { y + pad + head + 14.0 * u };
        let three = Self::three(a, w);
        let sw = if three { (room - gap * 3.0) / 3.0 } else { (room - gap) / 2.0 };
        a.ui.row += 1;
        let said = if loud == 0 { "Off".to_string() } else { format!("{loud}%") };
        self.sliders.draw(
            a,
            loud_id(),
            (from, sy, sw),
            Slide {
                label: "How loud",
                said: &said,
                value: loud as f32 / 100.0,
                ends: Some(("Off", "Loud")),
                act: Act::Tell(0),
                ..Default::default()
            },
        );
        self.sliders.draw(
            a,
            tone_id(),
            (from + sw + gap, sy, sw),
            Slide {
                label: "What it's like",
                value: tone as f32 / 100.0,
                ends: Some((k.from, k.to)),
                act: Act::Tell(0),
                ..Default::default()
            },
        );
        let end = sy + sh;
        let vol = a.s.scape.volume;
        let all = Slide {
            label: "Everything together",
            said: &format!("{vol}%"),
            value: vol as f32 / 100.0,
            ends: Some(("Off", "Loud")),
            act: Act::Tell(0),
            ..Default::default()
        };
        if three {
            let vx = from + (sw + gap) * 2.0 + gap;
            a.g.fill(r(vx - gap, sy, a.px(), sh), white(0.16));
            self.sliders.draw(a, all_id(), (vx, sy, sw), all);
        } else {
            a.ui.row += 1;
            self.sliders.draw(a, all_id(), (from, sy + sh + 16.0 * u, room), all);
        }
        if moods {
            a.ui.row += 1;
            let l: Vec<Choice> = MOODS
                .iter()
                .enumerate()
                .map(|(n, m)| (None, m.name.to_string(), a.s.scape.mood == n, Act::Tell(MOOD + n as u32)))
                .collect();
            a.choices("scape moods", from, if three { end } else { end + sh + 16.0 * u } + 16.0 * u, room, &l);
        }
        b.bottom() - y
    }
    /// Whether all three dials fit next to each other.
    fn three(a: &App, w: f32) -> bool {
        w > 1020.0 * a.dpi
    }
}
impl View for Scapes {
    fn name(&self) -> &'static str {
        "scapes"
    }
    fn scene(&self, a: &App) -> Option<Src> {
        Some(if a.s.scape.place.is_empty() { Src::Paint("halo", "Soundscapes".into(), Some(3)) } else { place_art(&a.s.scape.place) })
    }
    fn look(&self, a: &App) -> Look {
        // You came to see the weather, so it isn't blurred.
        Look { blur: 0.0, dim: 0.34, shade: 0.55, ..if a.scape_plays() { HOME_LOOK } else { PAGE_LOOK } }
    }
    fn changed(&mut self, a: &mut App) {
        self.fill(a);
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if self.here(a).is_some() {
            return if a.pad.is_some() {
                vec![(Cap::Open, "On or off"), (Cap::Text("L2  R2"), "Softer, louder"), (Cap::Options, "Options"), (Cap::Back, "Back")]
            } else {
                vec![
                    (Cap::Open, "On or off"),
                    (Cap::Text("−"), ""),
                    (Cap::Text("+"), "Softer, louder"),
                    (Cap::Options, "Options"),
                    (Cap::Back, "Back"),
                ]
            };
        }
        let mut l = vec![(Cap::Open, "Choose")];
        if a.pad.is_none() {
            l.push((Cap::Text("R"), "On or off, anywhere"));
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.fill(a);
            let first = a.s.scape.parts.iter().max_by_key(|p| p.1.0).and_then(|p| which(p.0));
            self.at = first.unwrap_or(0);
            let place = &a.s.scape.place;
            a.ui.want = Some(place_id(if place.is_empty() { &self.places[0] } else { place }));
        }
        if let Some(i) = self.here(a) {
            self.at = i;
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let wide = w - edge * 2.0;
        a.ui.fallback = place_id(&self.places[0]);
        self.sliders.begin();
        let plays = a.scape_plays();
        let left = a.scape.until.map(|t| t - a.t);
        let mut buttons: Vec<(Option<&'static str>, String, Act)> = vec![
            (Some(if plays { "square" } else { "play" }), if plays { "Stop" } else { "Play" }.into(), Act::Tell(PLAY)),
            (Some("moon"), left.map_or("Sleep timer".into(), left_said), Act::Tell(SLEEPS)),
            (Some("shuffle"), "Surprise me".into(), Act::Tell(SURPRISE)),
        ];
        if a.s.scape.place.is_empty() && !a.s.scape.parts.is_empty() {
            buttons.push((Some("save"), "Keep this mix".into(), Act::Tell(KEEP)));
        }
        let count = if plays { a.scape_name() } else { String::new() };
        let y = a.page_head("Soundscapes", &count, buttons);
        self.body.follow(a, h - y);
        let off = {
            let high = self.body_high(a, wide);
            self.body.scroll.step(&mut a.ui, high - (h - y))
        };
        self.body.begin(a, y);
        let mut cy = y + 4.0 * u - off;
        let top = cy;
        // Places.
        a.ui.row = 3;
        let ph = self.draw_places(a, edge, cy, wide);
        for n in &self.places {
            self.body.at(place_id(n), 0.0, ph);
        }
        cy += ph + 24.0 * u;
        // How it behaves.
        a.ui.row = 4;
        let s = &a.s.scape;
        let l: Vec<Choice> = vec![
            (Some("wind"), "Comes and goes by itself".into(), s.change, Act::Tell(CHANGES)),
            (Some("cloud-rain"), "Show it behind the menu".into(), s.seen, Act::Tell(SEEN)),
            (Some("timer"), "With the study timer, quiet in the breaks".into(), s.timer, Act::Tell(TIMER)),
        ];
        let ch = a.choices("scape ways", edge, cy, wide, &l);
        for i in 0..3 {
            self.body.at(id(("scape ways", i as usize)), cy - top, cy - top + ch);
        }
        cy += ch + 22.0 * u;
        // Every sound.
        let (cols, tw, th, gap) = Self::grid(a, wide);
        a.ui.row = 10;
        for i in 0..COUNT {
            let b = r(edge + (i % cols) as f32 * (tw + gap), cy + (i / cols) as f32 * (th + gap), tw, th);
            a.ui.row = 10 + (i / cols) as u32;
            self.body.at(tile_id(i), b.y - top, b.bottom() - top);
            self.draw_tile(a, i, b);
        }
        cy += COUNT.div_ceil(cols) as f32 * (th + gap) + 10.0 * u;
        a.ui.row = 20;
        let dh = self.draw_dials(a, edge, cy, wide);
        for k in [loud_id(), tone_id(), all_id()] {
            self.body.at(k, cy - top, cy - top + dh);
        }
        if plays && a.in_front && !a.less {
            // The lights follow what you hear.
            a.ui.wake_at(a.t + 1.0 / 30.0);
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            PLAY => a.switch_scape(),
            SLEEPS => a.choose_sleep(),
            SURPRISE => self.surprise(a),
            KEEP => a.name_mix(),
            CHANGES | TIMER | SEEN => {
                let s = &mut a.s.scape;
                let v = match n {
                    CHANGES => &mut s.change,
                    TIMER => &mut s.timer,
                    _ => &mut s.seen,
                };
                *v = !*v;
                let on = *v;
                a.s.dirty = true;
                a.sound(if on { Sound::Tick } else { Sound::Untick });
            }
            20..30 => {
                a.s.scape.mood = (n - MOOD) as usize;
                a.s.scape.place.clear();
                a.s.dirty = true;
                a.sound(Sound::Choose);
                if Self::now(a, MUSIC).0 == 0 {
                    self.set(a, MUSIC, 60, 50);
                }
            }
            100..1000 => {
                if let Some(name) = self.places.get((n - PLACE) as usize).cloned() {
                    if a.s.scape.place == name && a.scape_plays() {
                        a.turn_scape(false);
                        a.sound(Sound::Untick);
                    } else {
                        a.play_place(&name);
                        a.sound(Sound::Choose);
                        self.at = Self::parts_of(a, &name).iter().max_by_key(|p| p.1.0).and_then(|p| which(p.0)).unwrap_or(0);
                    }
                }
            }
            1000..2000 => self.toggle(a, (n - TILE) as usize),
            2000..3000 => {
                let i = (n - TILE_MENU) as usize;
                let mut o = Options::new(KINDS[i].name, a.options_place(false));
                let (loud, tone) = Self::now(a, i);
                o.add("audio-lines", "Only this one", move |a| {
                    a.s.scape.parts.clear();
                    a.with_view::<Scapes, _>(|v, a| v.set(a, i, loud.max(60), tone));
                });
                if loud > 0 {
                    o.add("volume-x", "Take it out", move |a| {
                        a.with_view::<Scapes, _>(|v, a| v.set(a, i, 0, tone));
                    });
                }
                a.open(o);
            }
            3000..4000 => {
                let i = (n - PLACE_MENU) as usize;
                let Some(name) = self.places.get(i).cloned() else { return };
                if i >= a.s.scape.own.len() {
                    return self.press(a, PLACE + i as u32);
                }
                let mut o = Options::new(&name, a.options_place(false));
                let n1 = name.clone();
                o.add("play", "Play it", move |a| a.play_place(&n1));
                o.add("trash-2", "Forget this mix", move |a| {
                    let was = a.s.scape.own.clone();
                    a.s.scape.own.retain(|m| m.name != name);
                    if a.s.scape.place == name {
                        a.s.scape.place.clear();
                    }
                    a.s.dirty = true;
                    a.with_view::<Scapes, _>(|v, a| v.changed(a));
                    a.toasts.with("trash-2", format!("“{name}” is gone. Ctrl+Z brings it back."), act(|a| a.undo()));
                    a.undo_with(format!("“{name}” is back."), move |a| {
                        a.s.scape.own = was.clone();
                        a.s.dirty = true;
                        a.with_view::<Scapes, _>(|v, a| v.changed(a));
                        true
                    });
                });
                a.open(o);
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.ctrl
            && !p.alt
            && let Some((k, v)) = self.sliders.key(a, p)
        {
            a.sound(Sound::Move);
            self.slide(a, k, v);
            return true;
        }
        if let Some(i) = self.here(a)
            && p.plain()
        {
            let by = match p.key {
                Key::PageUp | Key::Char('-' | '−') => -10,
                Key::PageDown | Key::Char('+' | '=') => 10,
                _ => 0,
            };
            if by != 0 {
                self.louder(a, i, by);
                return true;
            }
        }
        if p.plain() && p.key == Key::Char('r') && !p.again {
            a.switch_scape();
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let held = self.sliders.holds();
        if let Some((k, v)) = self.sliders.mouse(a, m) {
            self.slide(a, k, v);
            return true;
        }
        held
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if let Some((k, v)) = self.sliders.wheel(a, dy) {
            return self.slide(a, k, v);
        }
        if self.rail.wheel(a, if dx != 0.0 { dx } else { dy }) {
            return;
        }
        let (x, y) = a.ui.mouse();
        let on = a.ui.under(x, y).and_then(|s| (0..COUNT).find(|i| tile_id(*i) == s.id)).filter(|i| Self::now(a, *i).0 > 0);
        match on {
            Some(i) if self.body.scroll.max < 1.0 => self.louder(a, i, if dy < 0.0 { 5 } else { -5 }),
            _ => self.body.scroll.by(dy * 130.0 * a.u),
        }
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (true, true)
    }
}
impl Scapes {
    fn grid(a: &App, wide: f32) -> (usize, f32, f32, f32) {
        let gap = 12.0 * a.u;
        let cols = ((wide + gap) / (a.m(92.0, 140.0) + gap)).floor().within(3.0, 9.0) as usize;
        (cols, (wide - gap * (cols - 1) as f32) / cols as f32, a.m(84.0, 112.0), gap)
    }
    /// How high everything is, to know how far it scrolls.
    fn body_high(&self, a: &App, wide: f32) -> f32 {
        let u = a.u;
        let (cols, _, th, gap) = Self::grid(a, wide);
        let two = wide > 760.0 * a.dpi;
        let sh = slider_height(a, true);
        let dials = 48.0 * u
            + if two { sh } else { a.m(17.0, 23.0) * 1.3 + 14.0 * u + sh }
            + if Self::three(a, wide) { 0.0 } else { sh + 16.0 * u }
            + if self.at == MUSIC { a.m(32.0, 40.0) + 16.0 * u } else { 0.0 };
        4.0 * u
            + a.m(84.0, 112.0)
            + 24.0 * u
            + a.m(32.0, 40.0) * if two { 1.0 } else { 3.2 }
            + 22.0 * u
            + COUNT.div_ceil(cols) as f32 * (th + gap)
            + 10.0 * u
            + dials
            + 78.0 * u
    }
}
