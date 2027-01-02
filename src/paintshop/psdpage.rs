//! Look inside a PSD: its layers and folders, and each of them as a picture of its own.
use super::{
    psd::{Psd, Sort},
    *,
};
use crate::{app::*, base::by_rows, gfx::*, mockup::Art, pages::*, ui::*};
use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
};

const CHOOSE: u32 = 1;
const VERSIONS: u32 = 2;
const EVERY: u32 = 3;
const WHOLE: u32 = 4;
const ROW: u32 = 100;
const PSDS: (&str, &str) = ("Photoshop files", "*.psd;*.psb");

/// The picture, small enough to fit in this. Each point is the average of those it stands for, so thin lines don't break up.
fn shrunk(a: Art, room: u32) -> Art {
    if a.w.max(a.h) <= room {
        return a;
    }
    let k = a.w.max(a.h) as f32 / room as f32;
    let (w, h) = (((a.w as f32 / k) as u32).max(1), ((a.h as f32 / k) as u32).max(1));
    let (full, high) = (a.w as usize, a.h as usize);
    // From where to where the small point n reaches.
    let span = |n: usize, small: u32, all: usize| {
        let from = (n * all / small as usize).min(all - 1);
        from..((n + 1) * all / small as usize).clamp(from + 1, all)
    };
    let mut px = vec![0; (w * h * 4) as usize];
    by_rows(&mut px, w as usize * 4, |y, row| {
        let down = span(y, h, high);
        for (x, to) in row.chunks_exact_mut(4).enumerate() {
            let across = span(x, w, full);
            let (mut sum, mut seen) = ([0u64; 3], 0u64);
            for sy in down.clone() {
                for p in a.px[(sy * full + across.start) * 4..(sy * full + across.end) * 4].chunks_exact(4) {
                    let s = p[3] as u64;
                    seen += s;
                    for c in 0..3 {
                        sum[c] += p[c] as u64 * s;
                    }
                }
            }
            if seen > 0 {
                for c in 0..3 {
                    to[c] = ((sum[c] + seen / 2) / seen) as u8;
                }
                to[3] = (seen / (down.len() * across.len()) as u64) as u8;
            }
        }
    });
    Art { w, h, px }
}
#[cfg(test)]
#[test]
fn a_smaller_picture_is_an_average() {
    let of = |two: [[u8; 4]; 2]| Art { w: 200, h: 200, px: (0..40_000).flat_map(|i| two[i % 2]).collect() };
    // Stripes one point wide become grey instead of all black or all white.
    let s = shrunk(of([[255, 255, 255, 255], [0, 0, 0, 255]]), 100);
    assert_eq!((s.w, s.h, s.px.len()), (100, 100, 40_000));
    assert!(s.px.chunks_exact(4).all(|p| p[0].abs_diff(127) <= 1 && p[3] == 255));
    // What can't be seen doesn't darken what can.
    assert_eq!(&shrunk(of([[200, 10, 10, 255], [0, 0, 0, 0]]), 100).px[..4], [200, 10, 10, 127]);
    // A picture that fits stays as it is.
    assert_eq!(shrunk(of([[1, 2, 3, 4], [5, 6, 7, 8]]), 300).w, 200);
}
/// Every layer small, made on the side, two at a time. It stops when nobody waits for them any more.
fn small_layers(a: &App, p: Arc<Psd>) -> mpsc::Receiver<(usize, Art)> {
    let (send, got) = mpsc::channel();
    let work = move |wake: &(dyn Fn() + Sync)| {
        let next = AtomicUsize::new(0);
        let some = |send: mpsc::Sender<(usize, Art)>| {
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(l) = p.layers.get(i) else { return };
                if l.sort == Sort::Layer
                    && let Some(art) = p.points(l)
                {
                    if send.send((i, shrunk(art, 96))).is_err() {
                        return;
                    }
                    wake();
                }
            }
        };
        std::thread::scope(|s| {
            for _ in 0..2 {
                let (send, some) = (send.clone(), &some);
                s.spawn(move || some(send));
            }
        });
    };
    if a.testing {
        work(&|| {});
    } else {
        let wake = a.wake.clone();
        std::thread::spawn(move || work(&*wake));
    }
    got
}

/// What a side thread sends back.
enum Got {
    Read(Arc<Psd>, Option<Art>),
    Shown(usize, Art),
    /// The pictures are in the notes' files: where, and what went wrong.
    Made(Vec<String>, Option<String>),
    Failed(String),
}

pub struct PsdPage {
    file: Option<String>,
    psd: Option<Arc<Psd>>,
    flat: Option<Rc<Pic>>,
    thumbs: Vec<Option<Rc<Pic>>>,
    /// Where the small pictures of the layers come from, one by one.
    coming: Option<mpsc::Receiver<(usize, Art)>>,
    /// The layer shown on its own, and its picture.
    alone: Option<(usize, Option<Rc<Pic>>)>,
    working: Option<mpsc::Receiver<Got>>,
    saying: &'static str,
    body: Body,
}
impl Default for PsdPage {
    fn default() -> PsdPage {
        PsdPage {
            file: None,
            psd: None,
            flat: None,
            thumbs: vec![],
            coming: None,
            alone: None,
            working: None,
            saying: "",
            body: Default::default(),
        }
    }
}
fn read(path: &str) -> Got {
    let data = match std::fs::read(path) {
        Ok(d) => d,
        Err(e) => return Got::Failed(format!("The file couldn't be read: {e}")),
    };
    match Psd::open(data) {
        Ok(p) => {
            let flat = p.flat().map(|a| shrunk(a, 1400));
            Got::Read(Arc::new(p), flat)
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
        (self.psd, self.flat, self.alone, self.coming) = (None, None, None, None);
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
        while let Some((i, art)) = self.coming.as_ref().and_then(|r| r.try_recv().ok()) {
            self.thumbs[i] = shown(a, &art);
        }
        let Some(got) = self.working.as_ref().and_then(|r| r.try_recv().ok()) else { return };
        self.working = None;
        self.saying = "";
        match got {
            Got::Read(p, flat) => {
                self.flat = flat.and_then(|f| shown(a, &f));
                self.thumbs = vec![None; p.layers.len()];
                self.coming = Some(small_layers(a, p.clone()));
                self.psd = Some(p);
                self.body = Default::default();
            }
            Got::Shown(i, art) => self.alone = Some((i, shown(a, &art))),
            Got::Made(paths, wrong) => {
                a.v.refresh();
                if let Some(e) = wrong {
                    a.toasts.problem(format!("Not all could be saved: {e}"));
                }
                if !paths.is_empty() {
                    a.sound(crate::sounds::Sound::Saved);
                    a.s.add("paint kept");
                    a.toasts.plain(format!("{} kept in your notes: Files/From PSD", crate::base::amount(paths.len(), "picture")));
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
        let (base, root) = (name_of(&f), a.v.root.clone());
        self.on_the_side(a, move || {
            // One after the other, as two hundred large layers don't fit into memory together.
            let (mut paths, mut wrong) = (vec![], None);
            for i in wanted(&p, every) {
                let (one, e) = put_all(&root, "From PSD", vec![art_file(format!("{base} - {}", p.layers[i].name), &p.alone(i))]);
                paths.extend(one);
                wrong = e.or(wrong);
            }
            Got::Made(paths, wrong)
        });
    }
    fn show(&mut self, a: &mut App, i: usize) {
        let Some(p) = self.psd.clone() else { return };
        if self.alone.as_ref().is_some_and(|x| x.0 == i) {
            self.alone = None;
            return;
        }
        self.saying = "Putting it together…";
        self.on_the_side(a, move || Got::Shown(i, shrunk(p.alone(i), 1400)));
    }
}
impl View for PsdPage {
    fn name(&self) -> &'static str {
        "psd"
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
