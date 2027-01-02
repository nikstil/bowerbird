//! A picture lab: look at a picture in other ways, and small jobs on many pictures at once. Originals are never changed.
use crate::{
    app::*,
    base::amount,
    boxes::Form,
    design::{read_art, read_for},
    gfx::*,
    laptop::files::beside,
    mockup::Art,
    pages::*,
    paintshop,
    pics::{jpeg, png},
    sounds::Sound,
    ui::*,
};
use std::{
    path::Path,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::Relaxed},
    },
};

const PICK: u32 = 100;
const CHOOSE: u32 = 1;
const KEEP: u32 = 2;
const RUN: u32 = 3;
const SECOND: u32 = 4;

pub const LABS: [(&str, &str); 10] = [
    ("Notan view", "Pure black and white shapes, to judge a composition."),
    ("Saturation map", "Bright where the picture is loud, dark where it's quiet."),
    ("Temperature map", "Warm areas in orange, cool ones in blue."),
    ("Edge view", "Only the lines, to study how it's built."),
    ("Crop suggestions", "A few strong crops to choose from."),
    ("Batch resize", "Many pictures to one longest side, as new files."),
    ("Watermark", "Your words across a batch of pictures."),
    ("Strip photo data", "Copies without the place, camera and date inside."),
    ("Before and after slider", "Two versions with a handle between."),
    ("Contact sheet", "Many pictures on one page."),
];
fn luma(p: &[u8]) -> f32 {
    0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32
}
/// Black and white, split at the middle value of this picture.
pub fn notan(a: &Art) -> Art {
    let mut counts = [0u32; 256];
    for p in a.px.chunks_exact(4) {
        counts[luma(p) as usize] += 1;
    }
    let half = (a.w * a.h) / 2;
    let mut seen = 0;
    let cut = (0..256).find(|&v| {
        seen += counts[v];
        seen >= half
    });
    let cut = cut.unwrap_or(128) as f32;
    map(a, |p| {
        let v = if luma(p) > cut { 245 } else { 14 };
        [v, v, v]
    })
}
fn map(a: &Art, f: impl Fn(&[u8]) -> [u8; 3]) -> Art {
    let mut px = a.px.clone();
    for p in px.chunks_exact_mut(4) {
        let c = f(p);
        p[..3].copy_from_slice(&c);
    }
    Art { w: a.w, h: a.h, px }
}
pub fn saturation(a: &Art) -> Art {
    map(a, |p| {
        let (hi, lo) = (p[0].max(p[1]).max(p[2]) as f32, p[0].min(p[1]).min(p[2]) as f32);
        let s = if hi < 1.0 { 0.0 } else { (hi - lo) / 255.0 };
        let v = (s * 280.0).min(255.0) as u8;
        [v, (v as f32 * 0.72) as u8, (40.0 + v as f32 * 0.2) as u8]
    })
}
pub fn temperature(a: &Art) -> Art {
    map(a, |p| {
        let warm = (p[0] as f32 - p[2] as f32) / 255.0;
        let light = 0.35 + luma(p) / 255.0 * 0.65;
        let base = if warm >= 0.0 { [255.0, 140.0, 50.0] } else { [60.0, 130.0, 255.0] };
        let k = (warm.abs() * 2.2).min(1.0);
        std::array::from_fn(|i| ((150.0 * (1.0 - k) + base[i] * k) * light) as u8)
    })
}
pub fn edges(a: &Art) -> Art {
    let (w, h) = (a.w as usize, a.h as usize);
    let l: Vec<f32> = a.px.chunks_exact(4).map(luma).collect();
    let mut px = vec![255u8; w * h * 4];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let at = |dx: isize, dy: isize| l[(y as isize + dy) as usize * w + (x as isize + dx) as usize];
            let gx = at(1, -1) + 2.0 * at(1, 0) + at(1, 1) - at(-1, -1) - 2.0 * at(-1, 0) - at(-1, 1);
            let gy = at(-1, 1) + 2.0 * at(0, 1) + at(1, 1) - at(-1, -1) - 2.0 * at(0, -1) - at(1, -1);
            let v = (250.0 - (gx * gx + gy * gy).sqrt() * 0.9).clamp(10.0, 250.0) as u8;
            let i = (y * w + x) * 4;
            px[i..i + 3].copy_from_slice(&[v, v, v]);
        }
    }
    Art { w: a.w, h: a.h, px }
}
/// Crops worth trying: (name, left, top, width, height), aimed at where the picture is busiest.
pub fn crops(a: &Art) -> Vec<(&'static str, u32, u32, u32, u32)> {
    let (w, h) = (a.w as usize, a.h as usize);
    // Where the detail is: the centre of all the differences between neighbours.
    let (mut sx, mut sy, mut sum) = (0f64, 0f64, 0f64);
    for y in (1..h).step_by(3) {
        for x in (1..w).step_by(3) {
            let i = (y * w + x) * 4;
            let d = (luma(&a.px[i..]) - luma(&a.px[i - 4..])).abs() + (luma(&a.px[i..]) - luma(&a.px[i - w * 4..])).abs();
            let d = (d as f64).powi(2);
            sx += x as f64 * d;
            sy += y as f64 * d;
            sum += d;
        }
    }
    let (cx, cy) = if sum > 0.0 { (sx / sum, sy / sum) } else { (w as f64 / 2.0, h as f64 / 2.0) };
    let place = |name: &'static str, ratio: f64, zoom: f64, px: f64, py: f64| {
        let (mut cw, mut ch) = (w as f64 * zoom, w as f64 * zoom / ratio);
        if ch > h as f64 * zoom {
            (cw, ch) = (h as f64 * zoom * ratio, h as f64 * zoom);
        }
        // The busy spot sits at (px, py) of the crop.
        let x = (cx - cw * px).clamp(0.0, w as f64 - cw);
        let y = (cy - ch * py).clamp(0.0, h as f64 - ch);
        (name, x as u32, y as u32, (cw as u32).max(1), (ch as u32).max(1))
    };
    let own = w as f64 / h.max(1) as f64;
    vec![
        place("On the left third", own, 0.72, 1.0 / 3.0, 1.0 / 3.0),
        place("On the right third", own, 0.72, 2.0 / 3.0, 1.0 / 3.0),
        place("Square", 1.0, 0.9, 0.5, 0.5),
        place("Tall 4 : 5", 0.8, 1.0, 0.5, 0.4),
        place("Wide 16 : 9", 16.0 / 9.0, 1.0, 0.5, 0.45),
        place("Close up", own, 0.45, 0.5, 0.5),
    ]
}
fn cut(a: &Art, x: u32, y: u32, w: u32, h: u32) -> Art {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for row in y..y + h {
        let i = ((row * a.w + x) * 4) as usize;
        px.extend_from_slice(&a.px[i..i + (w * 4) as usize]);
    }
    Art { w, h, px }
}
fn encode(a: &Art, as_png: bool) -> Option<Vec<u8>> {
    let px = paintshop::pixels_of(a);
    if as_png { png(&px) } else { jpeg(&px, 0.92) }
}
/// Writes the picture beside its original, never over it.
fn write_beside(a: &Art, file: &Path, tag: &str) -> bool {
    let as_png = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"));
    let to = beside(file, tag, if as_png { "png" } else { "jpg" });
    encode(a, as_png).is_some_and(|b| std::fs::write(to, b).is_ok())
}
pub struct LabPage {
    on: usize,
    file: Option<String>,
    /// The second of two dropped together, read after the first.
    next: Option<String>,
    art: Option<Arc<Art>>,
    shown: Vec<(Rc<Pic>, String)>,
    second: Option<Rc<Pic>>,
    first: Option<Rc<Pic>>,
    split: f32,
    dragging: bool,
    area: R,
    body: Body,
}
impl LabPage {
    pub fn new(which: Option<&str>) -> LabPage {
        let on = which.and_then(|w| LABS.iter().position(|l| l.0 == w)).unwrap_or(0);
        LabPage {
            on,
            file: None,
            next: None,
            art: None,
            shown: vec![],
            second: None,
            first: None,
            split: 0.5,
            dragging: false,
            area: R::default(),
            body: Default::default(),
        }
    }
    fn name_on(&self) -> &'static str {
        LABS[self.on].0
    }
    fn is_batch(&self) -> bool {
        matches!(self.name_on(), "Batch resize" | "Watermark" | "Strip photo data" | "Contact sheet")
    }
    fn make(&mut self, a: &mut App) {
        self.shown.clear();
        let Some(art) = self.art.clone() else { return };
        let on = self.name_on();
        if on == "Before and after slider" {
            self.first = paintshop::shown(a, &art);
            return;
        }
        if a.testing {
            return self.take(a, made_of(on, &art));
        }
        // (Only for the picture and the view that are still open when it's done.)
        let had = art.clone();
        a.in_background(move || {
            let l = made_of(on, &art);
            Box::new(move |a: &mut App| {
                a.with_view::<LabPage, _>(|v, a| {
                    if v.name_on() == on && v.art.as_ref().is_some_and(|x| Arc::ptr_eq(x, &had)) {
                        v.take(a, l);
                    }
                });
            })
        });
    }
    fn take(&mut self, a: &mut App, l: Vec<(Art, &'static str)>) {
        self.shown = l.into_iter().filter_map(|(art, said)| Some((paintshop::shown(a, &art)?, said.to_string()))).collect();
    }
    fn load(&mut self, a: &mut App, path: &str) {
        read_for(a, self, path, 1600, Self::got);
    }
    fn got(&mut self, a: &mut App, path: String, art: Option<Art>) {
        let Some(art) = art else { return a.toasts.problem("That file can't be read as a picture.") };
        self.art = Some(Arc::new(art));
        self.file = Some(path);
        self.make(a);
        if let Some(q) = self.next.take() {
            self.dropped(a, &[q]);
        }
    }
    fn batch(&mut self, a: &mut App) {
        let files = a.os.choose("Choose pictures", false, &[paintshop::PICTURES], true, None);
        if files.is_empty() {
            return;
        }
        self.run_batch(a, files);
    }
    fn run_batch(&mut self, a: &mut App, files: Vec<String>) {
        match self.name_on() {
            "Batch resize" => a.open(
                Form::new("lab size", "Longest side in pixels", "Resize").icon("maximize-2").fill("Pixels", "2000", 1).save(move |a, f| {
                    let side: u32 = f
                        .text(0)
                        .trim()
                        .parse()
                        .ok()
                        .filter(|s| (16..=12000).contains(s))
                        .ok_or("Write a number of pixels, such as 2000.")?;
                    let files = files.clone();
                    each_away(a, files, side, move |art, p| write_beside(art, p, &format!("{side}px")));
                    Ok(())
                }),
            ),
            "Watermark" => {
                a.open(Form::new("lab mark", "Your mark", "Mark them").icon("pencil").field("Words, such as your name and year", 1).save(
                    move |a, f| {
                        let words = f.text(0).trim().to_string();
                        if words.is_empty() {
                            return Err("Write the words to put on them.".into());
                        }
                        let Some(mark) = mark_of(a, &words) else { return Err("The words couldn't be drawn.".into()) };
                        each_away(a, files.clone(), 6000, move |art, p| {
                            let mut art = Art { w: art.w, h: art.h, px: art.px.clone() };
                            stamp(&mark, &mut art);
                            write_beside(&art, p, "marked")
                        });
                        Ok(())
                    },
                ))
            }
            "Strip photo data" => {
                // Written again from the pixels alone, so nothing else comes along.
                each_away(a, files, 12000, |art, p| write_beside(art, p, "no data"));
            }
            _ => {
                a.toasts.plain("Making the sheet…");
                a.in_background(move || {
                    let read: Vec<(String, Art)> =
                        files.iter().take(48).filter_map(|p| Some((paintshop::name_of(p), read_art(p, 500)?))).collect();
                    Box::new(move |a: &mut App| {
                        let pics: Vec<(String, Rc<Pic>)> =
                            read.into_iter().filter_map(|(n, art)| Some((n, paintshop::shown(a, &art)?))).collect();
                        contact(a, &pics);
                    })
                });
            }
        }
    }
}
/// What a view makes of a picture.
fn made_of(on: &str, art: &Art) -> Vec<(Art, &'static str)> {
    match on {
        "Notan view" => vec![(notan(art), "")],
        "Saturation map" => vec![(saturation(art), "")],
        "Temperature map" => vec![(temperature(art), "")],
        "Edge view" => vec![(edges(art), "")],
        "Crop suggestions" => crops(art).into_iter().map(|(name, x, y, w, h)| (cut(art, x, y, w, h), name)).collect(),
        _ => vec![],
    }
}
fn done(a: &mut App, n: usize) {
    if n > 0 {
        a.sound(Sound::Saved);
        a.toasts.plain(format!("{} written beside the originals.", amount(n, "new file")));
    } else {
        a.toasts.problem("None of those could be done.");
    }
}
/// Reads each picture, does the work and counts what was written, all away from the screen.
fn each_away(a: &mut App, files: Vec<String>, side: u32, work: impl Fn(&Art, &Path) -> bool + Send + Sync + 'static) {
    a.toasts.plain(format!("Working on {}…", amount(files.len(), "picture")));
    a.in_background(move || {
        // Four at a time: each can take a few hundred megabytes while it's open.
        let (next, n) = (AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for _ in 0..files.len().min(4) {
                s.spawn(|| {
                    while let Some(p) = files.get(next.fetch_add(1, Relaxed)) {
                        if read_art(p, side).is_some_and(|art| work(&art, Path::new(p))) {
                            n.fetch_add(1, Relaxed);
                        }
                    }
                });
            }
        });
        let n = n.into_inner();
        Box::new(move |a: &mut App| done(a, n))
    });
}
/// The words drawn once, large, as how lit each point is: (width, height, coverage).
fn mark_of(a: &mut App, words: &str) -> Option<(u32, u32, Vec<u8>)> {
    let size = 64.0;
    let w = (a.g.words(words, font(size).bold(), 4000.0).w + 8.0).ceil() as u32;
    let h = (size * 1.8) as u32;
    let s = a.g.paint_begin(w.max(8), h, [0.0, 0.0, 0.0, 1.0]).ok()?;
    let word = a.g.words(words, font(size).bold(), 4000.0);
    a.g.say(&word, 4.0, 2.0, white(1.0));
    let px = a.g.paint_end(s).ok()?;
    Some((w.max(8), h, px.chunks_exact(4).map(|p| p[1]).collect()))
}
/// Writes the words into the lower right of the picture, light with a soft edge, sized to the picture.
fn stamp(mark: &(u32, u32, Vec<u8>), art: &mut Art) {
    let (mw, mh, lit) = (mark.0 as f32, mark.1 as f32, &mark.2);
    let (w, h) = (art.w, art.h);
    let size = (w.min(h) as f32 / 28.0).max(12.0);
    // Never wider than most of the picture.
    let k = (size / 64.0).min(w as f32 * 0.8 / mw);
    let (tw, th) = ((mw * k) as u32, (mh * k) as u32);
    let (ox, oy) = (w.saturating_sub(tw + size as u32), h.saturating_sub(th + size as u32 / 2));
    for y in 0..th.min(h - oy) {
        for x in 0..tw.min(w - ox) {
            // The average of the points it covers, so small words stay smooth.
            let (x0, y0) = ((x as f32 / k) as u32, (y as f32 / k) as u32);
            let (x1, y1) = ((((x + 1) as f32 / k) as u32).max(x0 + 1), (((y + 1) as f32 / k) as u32).max(y0 + 1));
            let (mut sum, mut n) = (0u32, 0u32);
            for sy in y0..y1.min(mark.1) {
                for sx in x0..x1.min(mark.0) {
                    sum += lit[(sy * mark.0 + sx) as usize] as u32;
                    n += 1;
                }
            }
            let l = if n == 0 { 0 } else { sum / n };
            if l == 0 {
                continue;
            }
            let i = (((oy + y) * w + ox + x) * 4) as usize;
            for c in 0..3 {
                let v = art.px[i + c] as u32;
                art.px[i + c] = (v + (255 - v) * l * 6 / 10 / 255) as u8;
            }
        }
    }
}
fn contact(a: &mut App, pics: &[(String, Rc<Pic>)]) {
    if pics.is_empty() {
        return a.toasts.problem("None of those could be read.");
    }
    let (w, h) = (1754u32, 2480u32);
    let cols = if pics.len() <= 12 { 3 } else { 4 };
    let Ok(s) = a.g.paint_begin(w, h, [1.0, 1.0, 1.0, 1.0]) else { return };
    let m = 60.0;
    let cw = (w as f32 - m * (cols + 1) as f32) / cols as f32;
    let rows = pics.len().div_ceil(cols);
    let ch = ((h as f32 - m) / rows as f32 - 60.0).min(cw);
    for (i, (name, p)) in pics.iter().enumerate() {
        let x = m + (i % cols) as f32 * (cw + m);
        let y = m + (i / cols) as f32 * (ch + 60.0);
        g_whole(a, p, r(x, y, cw, ch));
        a.g.text(name, x, y + ch + 8.0, font(22.0).centre(), cw, rgba(40, 44, 60, 1.0));
    }
    let Ok(px) = a.g.paint_end(s) else { return };
    let px = crate::pics::Px { px, w, h };
    paintshop::keep_aside(a, "Lab", move || vec![("Contact sheet".into(), "png", png(&px))], paintshop::kept_all);
}
fn g_whole(a: &mut App, p: &Rc<Pic>, into: R) {
    a.g.whole(p, into, 1.0, (0.5, 0.5));
}
impl View for LabPage {
    fn name(&self) -> &'static str {
        "lab"
    }
    fn state(&self) -> String {
        format!("{}; {} shown", self.name_on(), self.shown.len())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if self.is_batch() {
            self.run_batch(a, paths.to_vec());
        } else if self.name_on() == "Before and after slider" && self.first.is_some() {
            if let Some(p) = paths.first() {
                read_for(a, self, p, 1600, |v, a, _, art| match art {
                    Some(art) => v.second = paintshop::shown(a, &art),
                    None => a.toasts.problem("That file can't be read as a picture."),
                });
            }
        } else if let Some(p) = paths.first() {
            self.next = paths.get(1).filter(|_| self.name_on() == "Before and after slider").cloned();
            self.load(a, p);
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        if self.name_on() != "Before and after slider" || self.second.is_none() {
            return false;
        }
        let r = self.area;
        let set = |x: f32| ((x - r.x) / r.w.max(1.0)).clamp(0.0, 1.0);
        match m {
            Mouse::Down(x, y) if x >= r.x && x <= r.right() && y >= r.y && y <= r.bottom() && a.ui.under(x, y).is_none() => {
                self.dragging = true;
                self.split = set(x);
                true
            }
            Mouse::Move(x, _) if self.dragging => {
                self.split = set(x);
                true
            }
            Mouse::Up(..) if self.dragging => {
                self.dragging = false;
                true
            }
            _ => false,
        }
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let batch = self.is_batch();
        let mut buttons = vec![];
        if batch {
            buttons.push((Some("image-plus"), "Choose pictures".to_string(), Act::Tell(RUN)));
        } else {
            buttons.push((Some("image-plus"), "Choose a picture".to_string(), Act::Tell(CHOOSE)));
            if self.name_on() == "Before and after slider" && self.first.is_some() {
                buttons.push((Some("image-plus"), "The other one".to_string(), Act::Tell(SECOND)));
            } else if !self.shown.is_empty() && self.name_on() != "Crop suggestions" {
                buttons.push((Some("download"), "Keep".to_string(), Act::Tell(KEEP)));
            }
        }
        let y = a.page_head("Picture lab", LABS[self.on].1, buttons);
        let wide = w - edge * 2.0;
        let names: Vec<String> = LABS.iter().map(|l| l.0.to_string()).collect();
        let y = crate::lore::pages::chips(a, "lab", edge, y, wide, &names, self.on, PICK, 3);
        a.ui.fallback = id(("page button", 0));
        let room = r(edge, y, wide, (h - y - 70.0 * u).max(120.0));
        self.area = room;
        if self.name_on() == "Before and after slider" {
            if let Some(first) = &self.first {
                let shown = a.g.whole(first, room, 1.0, (0.5, 0.0));
                if let Some(second) = &self.second {
                    let x = shown.x + shown.w * self.split;
                    a.g.clip(r(x, shown.y, shown.right() - x, shown.h));
                    a.g.image(second, shown, 0.0, 1.0, (0.5, 0.5));
                    a.g.unclip();
                    a.g.line(x, shown.y, x, shown.bottom(), 3.0 * u, white(0.95));
                    a.g.dot(x, shown.cy(), 12.0 * u, white(0.98));
                }
                if self.second.is_none() {
                    a.g.text("Now choose or drop the other version.", room.x, room.bottom(), font(a.m(13.0, 17.0)), wide, QUIET);
                }
                a.draw_hints(&self.hints(a));
                return;
            }
        }
        if batch || self.shown.is_empty() {
            let t = if batch {
                "Choose pictures, or drop them here. The originals stay as they are."
            } else {
                "Choose a picture, or drop one here."
            };
            a.g.text(t, edge, y + 10.0 * u, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
        } else if self.shown.len() == 1 {
            a.g.whole(&self.shown[0].0, room, 1.0, (0.5, 0.0));
        } else {
            let gap = 18.0 * u;
            let cw = (wide - 2.0 * gap) / 3.0;
            let ch = (room.h - gap - 60.0 * u) / 2.0;
            for (i, (p, name)) in self.shown.iter().enumerate() {
                let cell = r(edge + (i % 3) as f32 * (cw + gap), y + (i / 3) as f32 * (ch + 40.0 * u + gap), cw, ch);
                let key = id(("crop pick", i));
                a.ui.row = 20 + (i / 3) as u32;
                a.ui.put(&a.g, key, cell, Act::Tell(KEEP * 1000 + i as u32));
                let shown = a.g.whole(p, cell, 1.0, (0.5, 0.5));
                a.ring(key, shown, 6.0 * u);
                a.g.text(name, cell.x, cell.bottom() + 6.0 * u, font(a.m(13.0, 17.0)).centre(), cw, white(0.9));
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, k: u32) {
        match k {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose a picture", false, &[paintshop::PICTURES], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            SECOND => {
                if let Some(f) = a.os.choose("Choose the other version", false, &[paintshop::PICTURES], false, None).into_iter().next() {
                    self.dropped(a, &[f]);
                }
            }
            RUN => self.batch(a),
            KEEP => {
                let Some(art) = &self.art else { return };
                let (art, on) = (art.clone(), self.name_on());
                let name =
                    format!("{} ({})", self.file.as_deref().map(paintshop::name_of).unwrap_or_default(), self.name_on().to_lowercase());
                let work = move || made_of(on, &art).into_iter().map(|(m, _)| paintshop::art_file(name.clone(), &m)).collect();
                paintshop::keep_aside(a, "Lab", work, paintshop::kept_all);
            }
            k if k >= KEEP * 1000 => {
                let (Some(art), i) = (&self.art, (k - KEEP * 1000) as usize) else { return };
                let (art, base) = (art.clone(), self.file.as_deref().map(paintshop::name_of).unwrap_or_default());
                let work = move || {
                    let one = crops(&art).get(i).copied();
                    one.map(|(name, x, y, w, h)| (format!("{base} ({name})"), "jpg", encode(&cut(&art, x, y, w, h), false)))
                        .into_iter()
                        .collect()
                };
                paintshop::keep_aside(a, "Lab", work, paintshop::kept_all);
            }
            k if k >= PICK => {
                self.on = (k - PICK) as usize % LABS.len();
                self.second = None;
                self.first = None;
                self.make(a);
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn two_tone() -> Art {
        let mut px = vec![];
        for y in 0..20u32 {
            for x in 0..30u32 {
                let v = if x < 20 {
                    40
                } else if y % 2 == 0 {
                    220
                } else {
                    180
                };
                px.extend_from_slice(&[v, v, v, 255]);
            }
        }
        Art { w: 30, h: 20, px }
    }
    #[test]
    fn views_and_crops() {
        let a = two_tone();
        let n = notan(&a);
        assert_eq!(n.px[0], 14);
        assert_eq!(n.px[25 * 4], 245);
        assert!(edges(&a).px[(5 * 30 + 20) * 4] < 100);
        for (_, x, y, w, h) in crops(&a) {
            assert!(x + w <= 30 && y + h <= 20 && w > 0 && h > 0);
        }
        assert_eq!(cut(&a, 20, 0, 10, 2).px.len(), 80);
        assert_eq!(saturation(&a).px[1], 0);
    }
}
