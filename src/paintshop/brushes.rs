//! The brush shelf: every brush in your .abr files, each with a real stroke.
use super::{abr, *};
use crate::{app::*, gfx::*, pages::*, ui::*};
use std::{path::PathBuf, rc::Rc, sync::mpsc};

const CHOOSE: u32 = 1;
const FILE: u32 = 100;

/// Brush files Photoshop keeps for you.
pub fn found() -> Vec<String> {
    let Some(data) = std::env::var_os("APPDATA").map(PathBuf::from) else { return vec![] };
    let mut out = vec![];
    for version in std::fs::read_dir(data.join("Adobe")).into_iter().flatten().flatten() {
        if version.file_name().to_string_lossy().starts_with("Adobe Photoshop") {
            let folder = version.path().join("Presets").join("Brushes");
            for f in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                if f.path().extension().is_some_and(|e| e.eq_ignore_ascii_case("abr")) {
                    out.push(f.path().to_string_lossy().into_owned());
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out.truncate(30);
    out
}
type Read = Result<Vec<(u32, u32, crate::mockup::Art)>, String>;
fn read(path: &str) -> Read {
    let data = std::fs::read(path).map_err(|e| format!("The file couldn't be read: {e}"))?;
    let tips = abr::tips(&data).map_err(String::from)?;
    Ok(tips.iter().map(|t| (t.w, t.h, abr::stroke(t, 520, 110, [236, 240, 250]))).collect())
}

pub struct BrushPage {
    files: Vec<String>,
    file: Option<String>,
    brushes: Vec<(u32, u32, Option<Rc<Pic>>)>,
    working: Option<mpsc::Receiver<Read>>,
    body: Body,
}
impl BrushPage {
    pub fn new(files: Vec<String>) -> BrushPage {
        BrushPage { files, file: None, brushes: vec![], working: None, body: Default::default() }
    }
    fn load(&mut self, a: &mut App, path: &str) {
        if !self.files.iter().any(|f| f == path) {
            self.files.push(path.to_string());
        }
        self.file = Some(path.to_string());
        self.brushes.clear();
        let (send, got) = mpsc::channel();
        let path = path.to_string();
        if a.testing {
            let _ = send.send(read(&path));
        } else {
            let wake = a.wake.clone();
            std::thread::spawn(move || {
                let _ = send.send(read(&path));
                wake();
            });
        }
        self.working = Some(got);
    }
}
impl View for BrushPage {
    fn name(&self) -> &'static str {
        "brushes"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!("{} files, {} brushes", self.files.len(), self.brushes.len())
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
        if let Some(got) = self.working.as_ref().and_then(|r| r.try_recv().ok()) {
            self.working = None;
            match got {
                Ok(list) => {
                    self.brushes = list.into_iter().map(|(w, h, art)| (w, h, at_once(&a.g, &pixels_of(&art)))).collect();
                    self.body = Default::default();
                }
                Err(e) => a.toasts.problem(e),
            }
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let y = a.page_head(
            "Brush shelf",
            &self.file.as_deref().map(name_of).unwrap_or_default(),
            vec![(Some("brush"), "Add a brush file".to_string(), Act::Tell(CHOOSE))],
        );
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        let high = a.m(34.0, 48.0);
        let (mut x, mut y) = (edge, y);
        a.ui.row = 3;
        for (i, f) in self.files.iter().enumerate().take(24) {
            let label = name_of(f);
            let bw = a.pill_width(&label, false);
            if x + bw > w - edge {
                (x, y) = (edge, y + high + 8.0 * u);
            }
            a.small(id(("brush file", i)), r(x, y, bw, high), &label, None, self.file.as_deref() == Some(f), Act::Tell(FILE + i as u32));
            x += bw + 8.0 * u;
        }
        if !self.files.is_empty() {
            y += high + 16.0 * u;
        }
        if self.brushes.is_empty() {
            let text = if self.working.is_some() {
                "Reading the brushes…"
            } else if self.files.is_empty() {
                "Add a .abr file, or drop one here, to see every brush in it as a stroke."
            } else {
                "Press a file to see its brushes."
            };
            a.g.text(text, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let gap = 14.0 * u;
        let cols = if wide > a.m(900.0, 1400.0) { 3 } else { 2 };
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let ph = cw * 110.0 / 520.0;
        let each = ph + a.m(30.0, 40.0);
        for (i, (bw, bh, pic)) in self.brushes.iter().enumerate() {
            let b = r(edge + (i % cols) as f32 * (cw + gap), top + (i / cols) as f32 * (each + gap), cw, each);
            if b.bottom() < y - each || b.y > h + each {
                continue;
            }
            let key = id(("brush", i));
            a.ui.row = 5 + (i / cols) as u32;
            a.ui.put(&a.g, key, b, Act::None);
            self.body.at(key, b.y - top, b.bottom() - top);
            a.g.block(b, 12.0 * u, white(if a.ui.lit(key) { 0.13 } else { 0.06 }));
            if let Some(p) = pic {
                a.g.image(p, r(b.x, b.y, cw, ph), 0.0, 1.0, (0.5, 0.5));
            }
            a.g.text(&format!("Brush {}  ·  {bw} × {bh}", i + 1), b.x + 12.0 * u, b.y + ph + 4.0 * u, font(a.m(11.5, 15.0)), cw, QUIET);
            a.ring(key, b, 12.0 * u);
        }
        let all = self.brushes.len().div_ceil(cols) as f32 * (each + gap);
        self.body.scroll.step(&mut a.ui, all + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose a brush file", false, &[("Brushes", "*.abr")], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            n if n >= FILE => {
                if let Some(f) = self.files.get((n - FILE) as usize).cloned() {
                    self.load(a, &f);
                }
            }
            _ => {}
        }
    }
}
