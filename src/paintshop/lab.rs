//! One page for the tools that take a picture and make flat ones from it: values, screen-print inks, dots and tracing.
use super::{flat, *};
use crate::{app::*, design::read_for, gfx::*, pages::*, ui::*};
use std::{
    rc::Rc,
    sync::{Arc, mpsc},
};

const CHOOSE: u32 = 1;
const KEEP: u32 = 2;
const STEP: u32 = 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Values,
    Inks,
    Dots,
    Trace,
}
impl Kind {
    fn name(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Kind::Values => ("values", "Flat values", "A picture in a few flat greys, to block in a painting from."),
            Kind::Inks => {
                ("separations", "Shirt separations", "A design split into ink colours, one black sheet for each, for screen printing.")
            }
            Kind::Dots => ("riso", "Riso and halftone", "Print effects with real dots."),
            Kind::Trace => ("trace", "Trace to vector", "A drawing becomes shapes in an SVG file that stays sharp at any size."),
        }
    }
    /// What you can pick between, and what's picked at first.
    fn choices(self) -> (Vec<String>, usize) {
        let n = |l: std::ops::RangeInclusive<usize>, what: &str| l.map(|i| format!("{i} {what}")).collect();
        match self {
            Kind::Values => (n(2..=5, "greys"), 1),
            Kind::Inks => (n(2..=6, "inks"), 2),
            Kind::Dots => (flat::PRINTS.iter().map(|s| s.to_string()).collect(), 0),
            Kind::Trace => (n(2..=6, "colours"), 0),
        }
    }
}
/// What was made: the tiles with their names, and for tracing the SVG.
type Made = (Vec<(String, Art)>, Option<String>);
fn make(kind: Kind, art: &Art, step: usize) -> Made {
    match kind {
        Kind::Values => (flat::values(art, step + 2), None),
        Kind::Inks => (flat::separations(art, step + 2), None),
        Kind::Dots => (flat::riso(art, step), None),
        Kind::Trace => {
            let (svg, layers) = flat::trace(art, step + 2);
            let Some(mut px) = tiny_skia::Pixmap::new(art.w, art.h) else { return (vec![], None) };
            px.fill(tiny_skia::Color::WHITE);
            for (c, loops) in &layers {
                let mut p = tiny_skia::PathBuilder::new();
                for l in loops {
                    p.move_to(l[0].0, l[0].1);
                    for at in &l[1..] {
                        p.line_to(at.0, at.1);
                    }
                    p.close();
                }
                if let Some(path) = p.finish() {
                    let mut paint = tiny_skia::Paint::default();
                    paint.set_color_rgba8(c[0], c[1], c[2], 255);
                    paint.anti_alias = true;
                    px.fill_path(&path, &paint, tiny_skia::FillRule::EvenOdd, tiny_skia::Transform::identity(), None);
                }
            }
            let shown = Art { w: art.w, h: art.h, px: px.take() };
            let shapes: usize = layers.iter().map(|l| l.1.len()).sum();
            (vec![(format!("{shapes} shapes"), shown)], Some(svg))
        }
    }
}

pub struct LabPage {
    kind: Kind,
    file: Option<String>,
    art: Option<Rc<Art>>,
    step: usize,
    tiles: Vec<(String, Arc<Art>, Option<Rc<Pic>>)>,
    svg: Option<String>,
    working: Option<mpsc::Receiver<Made>>,
    body: Body,
}
impl LabPage {
    pub fn new(kind: Kind) -> LabPage {
        LabPage { kind, file: None, art: None, step: kind.choices().1, tiles: vec![], svg: None, working: None, body: Default::default() }
    }
    fn load(&mut self, a: &mut App, path: &str) {
        let room = if self.kind == Kind::Trace { 900 } else { 1400 };
        read_for(a, self, path, room, Self::got);
    }
    fn got(&mut self, a: &mut App, path: String, art: Option<Art>) {
        let Some(art) = art else {
            return a.toasts.problem("That file can't be read as a picture.");
        };
        self.art = Some(Rc::new(art));
        self.file = Some(path.to_string());
        self.tiles.clear();
        self.run(a);
    }
    fn run(&mut self, a: &mut App) {
        let Some(art) = self.art.clone() else { return };
        let (kind, step, copy) = (self.kind, self.step, (*art).clone());
        if a.testing {
            return self.show(a, make(kind, &copy, step));
        }
        let (send, got) = mpsc::channel();
        let wake = a.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send(make(kind, &copy, step));
            wake();
        });
        self.working = Some(got);
    }
    fn show(&mut self, a: &mut App, made: Made) {
        self.tiles = made.0.into_iter().map(|(n, art)| (n, shown(a, &art), Arc::new(art))).map(|(n, pic, art)| (n, art, pic)).collect();
        self.svg = made.1;
        self.body = Default::default();
    }
    fn keep(&mut self, a: &mut App) {
        let Some(file) = &self.file else { return };
        let base = name_of(file);
        let tiles: Vec<Arc<Art>> = self.tiles.iter().map(|t| t.1.clone()).collect();
        let one = |folder: &'static str, name: String, a: &mut App| {
            let art = tiles.first().cloned();
            keep_aside(a, folder, move || art.map(|t| art_file(name, &t)).into_iter().collect(), kept_all);
        };
        match self.kind {
            Kind::Values => one("Values", format!("{base} values"), a),
            Kind::Inks => {
                let name = move |n: usize| if n == 0 { format!("{base} in inks") } else { format!("{base} ink {n}") };
                let work = move || tiles.iter().enumerate().map(|(n, art)| art_file(name(n), art)).collect();
                keep_aside(a, "Separations", work, kept_all);
            }
            Kind::Dots => one("Prints", format!("{base} print"), a),
            Kind::Trace => {
                let svg = self.svg.clone().map(String::into_bytes);
                keep_aside(a, "Traced", move || vec![(base, "svg", svg)], kept_all);
            }
        }
    }
}
impl View for LabPage {
    fn name(&self) -> &'static str {
        self.kind.name().0
    }
    fn state(&self) -> String {
        let said: Vec<&str> = self.tiles.iter().map(|t| t.0.as_str()).collect();
        format!("{}: {}", self.file.as_deref().map(name_of).unwrap_or_else(|| "no picture".into()), said.join("; "))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.load(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        if let Some(made) = self.working.as_ref().and_then(|r| r.try_recv().ok()) {
            self.working = None;
            self.show(a, made);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("image-plus"), "Choose a picture".to_string(), Act::Tell(CHOOSE))];
        if !self.tiles.is_empty() {
            buttons.push((Some("save"), "Keep".to_string(), Act::Tell(KEEP)));
        }
        let (_, title, about) = self.kind.name();
        let under = match &self.file {
            // What's on the page is still the step before.
            Some(_) if self.working.is_some() && !self.tiles.is_empty() => "Working on it…".to_string(),
            f => f.as_deref().map(name_of).unwrap_or_default(),
        };
        let mut y = a.page_head(title, &under, buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        let mut x = edge;
        a.ui.row = 3;
        let high = a.m(34.0, 48.0);
        for (i, label) in self.kind.choices().0.iter().enumerate() {
            let bw = a.pill_width(label, false);
            a.small(id(("lab step", i)), r(x, y, bw, high), label, None, i == self.step, Act::Tell(STEP + i as u32));
            x += bw + 8.0 * u;
        }
        y += high + 16.0 * u;
        if self.tiles.is_empty() {
            let text = if self.working.is_some() { "Working on it…" } else { about };
            a.g.text(text, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let gap = 18.0 * u;
        let cols = if self.tiles.len() == 1 {
            1
        } else if wide > a.m(900.0, 1400.0) {
            3
        } else {
            2
        };
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        // One picture alone fills the room there is.
        let ph = if self.tiles.len() == 1 { (h - y - 90.0 * u).max(160.0 * u) } else { cw * 0.72 };
        let each = ph + a.m(34.0, 44.0);
        for (i, (label, art, pic)) in self.tiles.iter().enumerate() {
            let cell = r(edge + (i % cols) as f32 * (cw + gap), top + (i / cols) as f32 * (each + gap), cw, ph);
            let k = (cell.w / art.w as f32).min(cell.h / art.h as f32);
            let shown = r(cell.x + (cell.w - art.w as f32 * k) / 2.0, cell.y, art.w as f32 * k, art.h as f32 * k);
            let key = id(("lab tile", i));
            a.ui.row = 5 + (i / cols) as u32;
            a.ui.put(&a.g, key, shown, Act::None);
            self.body.at(key, cell.y - top, cell.bottom() - top + each - ph);
            if let Some(p) = pic {
                a.g.image(p, shown, 8.0 * u, 1.0, (0.5, 0.5));
            }
            a.g.text(label, shown.x + 2.0 * u, shown.bottom() + 8.0 * u, font(a.m(12.5, 16.0)).weight(600), cell.w, white(0.95));
            a.ring(key, shown, 8.0 * u);
        }
        let all = self.tiles.len().div_ceil(cols) as f32 * (each + gap);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose a picture", false, &[PICTURES], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            KEEP if !self.tiles.is_empty() => self.keep(a),
            n if n >= STEP => {
                self.step = (n - STEP) as usize;
                a.sound(Sound::Tick);
                self.run(a);
            }
            _ => {}
        }
    }
}
