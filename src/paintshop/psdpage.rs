//! Look inside a PSD: its layers and folders, and each of them as a picture of its own.
use super::{
    psd::{Psd, Sort},
    *,
};
use crate::{app::*, gfx::*, mockup::Art, pages::*, ui::*};
use std::{rc::Rc, sync::mpsc};

const CHOOSE: u32 = 1;
const VERSIONS: u32 = 2;
const EVERY: u32 = 3;
const WHOLE: u32 = 4;
const ROW: u32 = 100;
const PSDS: (&str, &str) = ("Photoshop files", "*.psd;*.psb");

/// A copy that fits in this.
fn shrunk(a: &Art, room: u32) -> Art {
    let k = (a.w.max(a.h) as f32 / room as f32).max(1.0);
    let (w, h) = (((a.w as f32 / k) as u32).max(1), ((a.h as f32 / k) as u32).max(1));
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let sy = ((y as f32 * k) as u32).min(a.h - 1);
        for x in 0..w {
            let sx = ((x as f32 * k) as u32).min(a.w - 1);
            px.extend_from_slice(&a.px[((sy * a.w + sx) * 4) as usize..][..4]);
        }
    }
    Art { w, h, px }
}

/// What a side thread sends back.
enum Got {
    Read(Box<Psd>, Option<Art>, Vec<Option<Art>>),
    Shown(usize, Art),
    /// Every picture saved: where they are, ready to be written into the notes.
    Made(Vec<(String, Vec<u8>)>),
    Failed(String),
}

pub struct PsdPage {
    file: Option<String>,
    psd: Option<std::sync::Arc<Psd>>,
    flat: Option<Rc<Pic>>,
    thumbs: Vec<Option<Rc<Pic>>>,
    /// The layer shown on its own, and its picture.
    alone: Option<(usize, Option<Rc<Pic>>)>,
    working: Option<mpsc::Receiver<Got>>,
    saying: &'static str,
    body: Body,
}
impl Default for PsdPage {
    fn default() -> PsdPage {
        PsdPage { file: None, psd: None, flat: None, thumbs: vec![], alone: None, working: None, saying: "", body: Default::default() }
    }
}
fn read(path: &str) -> Got {
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(e) => return Got::Failed(format!("The file couldn't be read: {e}")),
    };
    match Psd::open(data) {
        Ok(p) => {
            let flat = p.flat().map(|a| shrunk(&a, 1400));
            let thumbs = p.layers.iter().map(|l| (l.sort == Sort::Layer).then(|| p.points(l).map(|a| shrunk(&a, 96))).flatten()).collect();
            Got::Read(Box::new(p), flat, thumbs)
        }
        Err(e) => Got::Failed(e.into()),
    }
}
/// The layers to make pictures of: the ones on the top level, or every layer that holds points.
fn wanted(p: &Psd, every: bool) -> Vec<usize> {
    (0..p.layers.len())
        .filter(|&i| {
            let l = &p.layers[i];
            if every { l.sort == Sort::Layer && l.rect.2 > l.rect.0 } else { l.sort != Sort::End && l.depth == 0 }
        })
        .take(200)
        .collect()
}
impl PsdPage {
    fn load(&mut self, a: &mut App, path: &str) {
        self.file = Some(path.to_string());
        (self.psd, self.flat, self.alone) = (None, None, None);
        self.thumbs.clear();
        self.saying = "Reading it…";
        let path = path.to_string();
        self.on_the_side(a, move || read(&path));
    }
    fn on_the_side(&mut self, a: &mut App, work: impl FnOnce() -> Got + Send + 'static) {
        let (send, got) = mpsc::channel();
        if a.testing {
            let _ = send.send(work());
        } else {
            let wake = a.wake.clone();
            std::thread::spawn(move || {
                let _ = send.send(work());
                wake();
            });
        }
        self.working = Some(got);
    }
    fn take(&mut self, a: &mut App) {
        let Some(got) = self.working.as_ref().and_then(|r| r.try_recv().ok()) else { return };
        self.working = None;
        self.saying = "";
        match got {
            Got::Read(p, flat, thumbs) => {
                self.flat = flat.and_then(|f| at_once(&a.g, &pixels_of(&f)));
                self.thumbs = thumbs.into_iter().map(|t| t.and_then(|t| at_once(&a.g, &pixels_of(&t)))).collect();
                self.psd = Some((*p).into());
                self.body = Default::default();
            }
            Got::Shown(i, art) => self.alone = Some((i, at_once(&a.g, &pixels_of(&art)))),
            Got::Made(files) => {
                let mut kept_ = 0;
                let mut last = String::new();
                for (name, bytes) in &files {
                    if let Some(p) = save_bytes(a, "From PSD", name, "png", bytes) {
                        kept_ += 1;
                        last = p;
                    }
                }
                if kept_ > 0 {
                    a.sound(crate::sounds::Sound::Saved);
                    a.s.add("paint kept");
                    let folder = last.rsplit_once('/').map_or("Files/From PSD", |x| x.0);
                    a.toasts.plain(format!("{kept_} pictures kept in your notes: {folder}"));
                }
            }
            Got::Failed(e) => a.toasts.problem(e),
        }
    }
    fn export(&mut self, a: &mut App, every: bool) {
        let (Some(p), Some(f)) = (self.psd.clone(), self.file.clone()) else { return };
        if self.working.is_some() {
            return;
        }
        self.saying = "Making the pictures…";
        let base = name_of(&f);
        self.on_the_side(a, move || {
            let files = wanted(&p, every)
                .into_iter()
                .filter_map(|i| png(&pixels_of(&p.alone(i))).map(|b| (format!("{base} - {}", p.layers[i].name), b)))
                .collect();
            Got::Made(files)
        });
    }
    fn show(&mut self, a: &mut App, i: usize) {
        let Some(p) = self.psd.clone() else { return };
        if self.alone.as_ref().is_some_and(|x| x.0 == i) {
            self.alone = None;
            return;
        }
        self.saying = "Putting it together…";
        self.on_the_side(a, move || Got::Shown(i, shrunk(&p.alone(i), 1400)));
    }
}
impl View for PsdPage {
    fn name(&self) -> &'static str {
        "psd"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match &self.psd {
            Some(p) => format!(
                "{} layers: {}",
                p.layers.iter().filter(|l| l.sort != Sort::End).count(),
                p.layers.iter().filter(|l| l.sort != Sort::End).map(|l| l.name.as_str()).collect::<Vec<_>>().join(", ")
            ),
            None => "no file".into(),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Show alone"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn back(&mut self, _a: &mut App) -> bool {
        self.alone.take().is_some()
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.load(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        self.take(a);
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("file-image"), "Choose a PSD".to_string(), Act::Tell(CHOOSE))];
        if self.psd.is_some() {
            buttons.push((Some("save"), "Export versions".to_string(), Act::Tell(VERSIONS)));
            buttons.push((Some("layers"), "Every layer".to_string(), Act::Tell(EVERY)));
        }
        let y = a.page_head("Look inside a PSD", &self.file.as_deref().map(name_of).unwrap_or_default(), buttons);
        a.ui.fallback = id(("page button", 0));
        let Some(p) = self.psd.clone() else {
            let text = if self.saying.is_empty() {
                "Choose a .psd file, or drop it here. You see its layers and folders without opening Photoshop, and can take each out as a PNG."
            } else {
                self.saying
            };
            a.g.text(text, edge, y, font(a.m(15.0, 20.0)).lines(3), (w - edge * 2.0).min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        };
        let wide = w - edge * 2.0;
        let list = (wide * 0.4).max(260.0 * u);
        let right = r(edge + list + 24.0 * u, y, wide - list - 24.0 * u, h - y - 80.0 * u);
        let pic = match &self.alone {
            Some((_, p)) => p.clone(),
            None => self.flat.clone(),
        };
        a.g.block(right, 14.0 * u, night(0.45));
        if let Some(pic) = &pic {
            a.g.whole(pic, right.grow(-12.0 * u), 1.0, (0.5, 0.5));
        }
        let what = match &self.alone {
            Some((i, _)) => format!("Alone: {}", p.layers[*i].name),
            None => format!("{} × {}, as you saved it", p.w, p.h),
        };
        let note = if self.saying.is_empty() { what } else { self.saying.to_string() };
        a.g.text(&note, right.x + 14.0 * u, right.bottom() - a.m(28.0, 36.0), font(a.m(12.0, 16.0)).weight(600), right.w, white(0.9));
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let high = a.m(46.0, 62.0);
        let shown: Vec<usize> = (0..p.layers.len()).filter(|&i| p.layers[i].sort != Sort::End).collect();
        for (n, &i) in shown.iter().enumerate() {
            let l = &p.layers[i];
            let b = r(edge, top + n as f32 * (high + 4.0 * u), list, high);
            if b.bottom() < y - high || b.y > h {
                continue;
            }
            let key = id(("layer", i));
            let on = self.alone.as_ref().is_some_and(|x| x.0 == i);
            a.ui.row = 5 + n as u32;
            a.ui.put(&a.g, key, b, Act::Tell(ROW + i as u32));
            self.body.at(key, b.y - top, b.bottom() - top);
            let lit = a.ui.lit(key);
            a.g.block(b, 10.0 * u, if on { accent(0.45) } else { white(if lit { 0.18 } else { 0.07 }) });
            let mut x = b.x + 10.0 * u + l.depth as f32 * 20.0 * u;
            let s = high - 10.0 * u;
            let seen = if l.visible { 1.0 } else { 0.35 };
            if let Some(Some(t)) = self.thumbs.get(i) {
                a.g.whole(t, r(x, b.y + 5.0 * u, s, s), seen, (0.5, 0.5));
            } else {
                let icon = if l.sort == Sort::Folder { "folder" } else { "layers" };
                a.g.icon(icon, x + s * 0.2, b.y + 5.0 * u + s * 0.2, s * 0.6, 2.0, white(0.8 * seen));
            }
            x += s + 10.0 * u;
            a.g.text(&l.name, x, b.y + 5.0 * u, font(a.m(13.0, 18.0)).weight(600), b.right() - x - 8.0 * u, white(seen.max(0.5)));
            let mode = match &l.blend {
                b"norm" | b"pass" => "",
                b"mul " => "Multiply · ",
                b"scrn" => "Screen · ",
                b"over" => "Overlay · ",
                _ => "Blended · ",
            };
            let info = format!("{mode}{}%{}", (l.opacity as f32 / 2.55).round(), if l.visible { "" } else { " · hidden" });
            a.g.text(&info, x, b.y + high * 0.54, font(a.m(10.5, 14.0)), b.right() - x - 8.0 * u, white(0.6));
            a.ring(key, b, 10.0 * u);
        }
        let all = shown.len() as f32 * (high + 4.0 * u);
        self.body.scroll.step(&mut a.ui, all + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose a Photoshop file", false, &[PSDS], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            VERSIONS => self.export(a, false),
            EVERY => self.export(a, true),
            WHOLE => self.alone = None,
            n if n >= ROW => self.show(a, (n - ROW) as usize),
            _ => {}
        }
    }
}
