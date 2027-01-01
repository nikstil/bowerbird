//! Four tools for your design work: put it on a real thing, stress a logo, pin comments on a picture, and present it against
//! the clock.
use crate::{app::*, base::*, gfx::*, mockup::*, pages::*, pics::*, sounds::Sound, ui::*, vault::stem};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path, rc::Rc, sync::mpsc};
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

const PICTURES: (&str, &str) = ("Pictures", "*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.webp;*.bmp");

/// A picture file, no larger than this.
pub fn read_art(path: &str, room: u32) -> Option<Art> {
    let px = pixels(&Src::File(path.into(), 0), room)?;
    let mut out = Vec::with_capacity(px.px.len());
    for p in px.px.chunks_exact(4) {
        let a = p[3];
        let un = |v: u8| if a == 0 { 0 } else { (u32::from(v) * 255 / u32::from(a)).min(255) as u8 };
        out.extend([un(p[2]), un(p[1]), un(p[0]), a]);
    }
    Some(Art { w: px.w, h: px.h, px: out })
}
/// Reads a picture away from the screen, then gives it to the page that asked for it.
pub fn read_for<V: 'static>(
    a: &mut App,
    me: &mut V,
    path: &str,
    room: u32,
    then: impl FnOnce(&mut V, &mut App, String, Option<Art>) + Send + 'static,
) {
    let path = path.to_string();
    if a.testing {
        let art = read_art(&path, room);
        return then(me, a, path, art);
    }
    a.in_background(move || {
        let art = read_art(&path, room);
        Box::new(move |a: &mut App| {
            a.with_view::<V, _>(|v, a| then(v, a, path, art));
        })
    });
}
/// Ready to be shown, or saved.
fn pixels_of(a: &Art) -> Px {
    let px =
        a.px.chunks_exact(4)
            .flat_map(|p| {
                let k = |v: u8| (u32::from(v) * u32::from(p[3]) / 255) as u8;
                [k(p[2]), k(p[1]), k(p[0]), p[3]]
            })
            .collect();
    Px { px, w: a.w, h: a.h }
}
fn file_name(p: &str) -> String {
    stem(&p.replace('\\', "/")).to_string()
}
/// Saves a picture into your notes' files, under a name that's still free.
fn save_art(a: &mut App, folder: &str, name: &str, art: &Art) -> Option<String> {
    let bytes = png(&pixels_of(art))?;
    let safe: String = name.chars().map(|c| if "\\/:*?\"<>|#[]^".contains(c) { ' ' } else { c }).collect();
    let safe = safe.trim();
    let path = (1..100)
        .map(|i| if i == 1 { format!("Files/{folder}/{safe}.png") } else { format!("Files/{folder}/{safe} {i}.png") })
        .find(|p| !a.v.has(p))?;
    match a.v.create(&path, &bytes) {
        Ok(()) => Some(path),
        Err(e) => {
            a.toasts.problem(format!("It couldn't be saved: {e}"));
            None
        }
    }
}

// ----- mockups -----

pub struct MockPage {
    file: Option<String>,
    art: Option<std::sync::Arc<Art>>,
    scene: usize,
    /// The finished scene, and what's shown of it.
    done: Option<(usize, Art, Option<Rc<Pic>>)>,
    job: Option<(usize, mpsc::Receiver<Art>)>,
}

const CHOOSE: u32 = 1;
const SAVE: u32 = 2;
const PICK: u32 = 10;

impl MockPage {
    fn load(&mut self, a: &mut App, path: &str) {
        read_for(a, self, path, 2200, Self::got);
    }
    fn got(&mut self, a: &mut App, path: String, art: Option<Art>) {
        let Some(art) = art else {
            return a.toasts.problem("That file can't be read as a picture. PNG, JPEG, TIFF, WebP and BMP work.");
        };
        self.file = Some(path.to_string());
        self.art = Some(std::sync::Arc::new(art));
        self.done = None;
        self.job = None;
    }
    fn work(&mut self, a: &mut App) {
        if let Some((scene, r)) = &self.job {
            if let Ok(out) = r.try_recv() {
                let pic = at_once(&a.g, &pixels_of(&out));
                self.done = Some((*scene, out, pic));
                self.job = None;
            }
        }
        let Some(art) = self.art.clone() else { return };
        if self.job.is_none() && self.done.as_ref().is_none_or(|d| d.0 != self.scene) {
            let (say, hear) = mpsc::channel();
            let (scene, wake) = (self.scene, a.wake.clone());
            std::thread::spawn(move || {
                let _ = say.send(render(scene, &art));
                wake();
            });
            self.job = Some((scene, hear));
        }
    }
}

impl View for MockPage {
    fn name(&self) -> &'static str {
        "mockup"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match (&self.file, &self.done) {
            (Some(f), Some(d)) => format!("{} on {}: ready", file_name(f), SCENES[d.0].0),
            (Some(f), None) => format!("{}: painting", file_name(f)),
            _ => "no design".into(),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.load(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        self.work(a);
        let mut buttons = vec![(Some("image-plus"), "Choose a design".to_string(), Act::Tell(CHOOSE))];
        if self.done.is_some() {
            buttons.push((Some("save"), "Keep this picture".to_string(), Act::Tell(SAVE)));
        }
        let y = a.page_head("Mockups", &self.file.as_deref().map(file_name).unwrap_or_default(), buttons);
        a.ui.fallback = id(("page button", 0));
        if self.art.is_none() {
            a.g.text(
                "Choose a design, or drop it here, to see it as a framed poster, on a tote bag, on a phone and on a book.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)).lines(3),
                (w - edge * 2.0).min(900.0 * u),
                QUIET,
            );
            a.draw_hints(&self.hints(a));
            return;
        }
        a.ui.row = 3;
        let chips: Vec<Choice> =
            SCENES.iter().enumerate().map(|(i, s)| (Some(s.1), s.0.to_string(), i == self.scene, Act::Tell(PICK + i as u32))).collect();
        let top = y + a.choices("mock scene", edge, y, w - edge * 2.0, &chips) + 18.0 * u;
        let frame = r(edge, top, w - edge * 2.0, (h - 70.0 * u - top).max(100.0 * u));
        match &self.done {
            Some((scene, _, Some(pic))) if *scene == self.scene => {
                a.g.whole(pic, frame, 1.0, (0.5, 0.0));
            }
            _ => {
                a.g.text("Painting it", edge, top + 12.0 * u, font(a.m(15.0, 20.0)), w - edge * 2.0, QUIET);
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose your design", false, &[PICTURES], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            SAVE => {
                let (Some(f), Some((scene, art, _))) = (&self.file, &self.done) else { return };
                let name = format!("{} on {}", file_name(f), SCENES[*scene].0.to_lowercase());
                let art = art.clone();
                if let Some(path) = save_art(a, "Mockups", &name, &art) {
                    a.sound(Sound::Saved);
                    a.s.add("mockup kept");
                    a.toasts.plain(format!("Kept in your notes: {path}"));
                }
            }
            n if (PICK..PICK + 4).contains(&n) => {
                self.scene = (n - PICK) as usize;
                a.sound(Sound::Section);
            }
            _ => {}
        }
    }
}

// ----- the logo stress test -----

pub const TRIALS: [(&str, &str); 8] = [
    ("As it is", "The logo alone on white."),
    ("Tiny", "At 96, 48, 32 and 16 points: what's still there?"),
    ("One colour", "Printed in black only."),
    ("Reversed", "White out of black."),
    ("Busy background", "On a photograph."),
    ("Squint", "Seen for a moment, from far off."),
    ("Grey", "Without its colours."),
    ("On its colour", "White on a block of its main colour."),
];
const TILE: (u32, u32) = (640, 480);

/// The logo without the paper around it: see-through where there's nothing.
pub fn cut_out(art: &Art) -> Art {
    let clear = art.px.chunks_exact(4).filter(|p| p[3] < 128).count();
    let mut out = art.clone();
    if clear * 50 > art.px.len() / 4 {
        return out;
    }
    // No see-through part: what's like the corner is the paper.
    let paper = [art.px[0], art.px[1], art.px[2]];
    for p in out.px.chunks_exact_mut(4) {
        let far = (0..3).map(|i| (i32::from(p[i]) - i32::from(paper[i])).pow(2)).sum::<i32>() as f32;
        p[3] = ((far.sqrt() - 12.0) / 48.0 * 255.0).clamp(0.0, 255.0) as u8;
    }
    out
}
/// The colour the logo mostly is, leaving out near-white and near-black.
pub fn main_colour(logo: &Art) -> [u8; 3] {
    let mut bins: BTreeMap<(u8, u8, u8), (u32, [u64; 3])> = BTreeMap::new();
    for p in logo.px.chunks_exact(4).filter(|p| p[3] > 200) {
        let (hi, lo) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        if hi - lo < 30 {
            continue;
        }
        let e = bins.entry((p[0] >> 5, p[1] >> 5, p[2] >> 5)).or_default();
        e.0 += 1;
        for i in 0..3 {
            e.1[i] += u64::from(p[i]);
        }
    }
    bins.values().max_by_key(|v| v.0).map_or([40, 40, 46], |v| [0, 1, 2].map(|i| (v.1[i] / u64::from(v.0)) as u8))
}

/// The logo made to fit a box, its own shape kept, on a background: centred at cx, cy.
fn put(sheet: &mut Art, logo: &Art, cx: f32, cy: f32, room: f32, tint: Option<[u8; 3]>) {
    let k = room / logo.w.max(logo.h) as f32;
    let (w, h) = ((logo.w as f32 * k).round().max(1.0) as u32, (logo.h as f32 * k).round().max(1.0) as u32);
    let small = shrunk(logo, w.max(h));
    let (x0, y0) = ((cx - w as f32 / 2.0).round() as i64, (cy - h as f32 / 2.0).round() as i64);
    for y in 0..h {
        for x in 0..w {
            let (tx, ty) = (x0 + i64::from(x), y0 + i64::from(y));
            if tx < 0 || ty < 0 || tx >= i64::from(sheet.w) || ty >= i64::from(sheet.h) {
                continue;
            }
            // Several looks into the picture for each point, so small sizes are true.
            let mut sum = [0.0f32; 4];
            for (dx, dy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let sx = (((x as f32 + dx) / w as f32) * small.w as f32) as u32;
                let sy = (((y as f32 + dy) / h as f32) * small.h as f32) as u32;
                let i = ((sy.min(small.h - 1) * small.w + sx.min(small.w - 1)) * 4) as usize;
                let al = small.px[i + 3] as f32 / 255.0;
                for c in 0..3 {
                    sum[c] += small.px[i + c] as f32 * al;
                }
                sum[3] += al;
            }
            if sum[3] <= 0.0 {
                continue;
            }
            let al = sum[3] / 4.0;
            let o = ((ty as u32 * sheet.w + tx as u32) * 4) as usize;
            for c in 0..3 {
                let own = tint.map_or(sum[c] / sum[3], |t| f32::from(t[c]));
                sheet.px[o + c] = (f32::from(sheet.px[o + c]) * (1.0 - al) + own * al).round() as u8;
            }
        }
    }
}
fn blurred(a: &Art, far: usize) -> Art {
    let mut out = a.clone();
    let (w, h) = (a.w as usize, a.h as usize);
    for _ in 0..3 {
        for (along, across, step, jump) in [(w, h, 4, w * 4), (h, w, w * 4, 4)] {
            let from = out.px.clone();
            for line in 0..across {
                for c in 0..3 {
                    let at = |i: usize| u32::from(from[line * jump + i.min(along - 1) * step + c]);
                    let mut sum: u32 = (0..=far).map(at).sum::<u32>() + at(0) * far as u32;
                    for i in 0..along {
                        out.px[line * jump + i * step + c] = (sum / (2 * far as u32 + 1)) as u8;
                        sum = sum + at(i + far + 1) - at(i.saturating_sub(far));
                    }
                }
            }
        }
    }
    out
}
fn flat(w: u32, h: u32, c: [u8; 3]) -> Art {
    Art { w, h, px: [c[0], c[1], c[2], 255].repeat((w * h) as usize) }
}

/// One of the trials.
pub fn trial(n: usize, logo: &Art) -> Art {
    let (w, h) = TILE;
    let (cx, cy, room) = (w as f32 / 2.0, h as f32 / 2.0, 320.0);
    let white = [255, 255, 255];
    match n {
        1 => {
            let mut s = flat(w, h, white);
            let mut x = (w as f32 - (384.0 + 3.0 * 52.0)) / 2.0;
            for size in [192.0, 96.0, 64.0, 32.0] {
                // Twice the points, as on a sharp screen.
                put(&mut s, logo, x + size / 2.0, cy, size, None);
                x += size + 52.0;
            }
            s
        }
        2 => {
            let mut s = flat(w, h, white);
            put(&mut s, logo, cx, cy, room, Some([17, 17, 17]));
            s
        }
        3 => {
            let mut s = flat(w, h, [17, 17, 17]);
            put(&mut s, logo, cx, cy, room, Some(white));
            s
        }
        4 => {
            // Leaves, sky and a warm wall, out of focus: what a logo meets on a photograph.
            let mut s = paint_with(w, h, |x, y| {
                let n = |k: f32, o: f32| noise(x / k + o, y / k + o * 1.7);
                let sky = (1.0 - y / 300.0 + (n(160.0, 3.0) - 0.5) * 1.1).clamp(0.0, 1.0);
                let warm = ((n(190.0, 11.0) - 0.45) * 3.0).clamp(0.0, 1.0);
                let leaf = (n(46.0, 23.0) - 0.5) * 0.55 + (n(19.0, 31.0) - 0.5) * 0.32 + (n(7.0, 41.0) - 0.5) * 0.12;
                let light = ((n(34.0, 57.0) - 0.68) * 3.2).clamp(0.0, 1.0);
                let base = [0.20 + warm * 0.55 + sky * 0.35, 0.33 + warm * 0.12 + sky * 0.45, 0.20 - warm * 0.05 + sky * 0.62];
                [base[0] + leaf + light * 0.45, base[1] + leaf * 1.15 + light * 0.45, base[2] + leaf * 0.7 + light * 0.3]
            });
            put(&mut s, logo, cx, cy, room, None);
            s
        }
        5 => {
            let mut s = flat(w, h, white);
            put(&mut s, logo, cx, cy, room, None);
            blurred(&s, 7)
        }
        6 => {
            let mut s = flat(w, h, white);
            put(&mut s, logo, cx, cy, room, None);
            for p in s.px.chunks_exact_mut(4) {
                let l = (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])).round() as u8;
                p[..3].fill(l);
            }
            s
        }
        7 => {
            let mut s = flat(w, h, main_colour(logo));
            put(&mut s, logo, cx, cy, room, Some(white));
            s
        }
        _ => {
            let mut s = flat(w, h, white);
            put(&mut s, logo, cx, cy, room, None);
            s
        }
    }
}
/// All the trials on one sheet, four across.
pub fn sheet(tiles: &[Art]) -> Art {
    let (w, h) = TILE;
    let gap = 24;
    let mut out = flat(w * 4 + gap * 5, h * 2 + gap * 3, [58, 60, 66]);
    for (i, t) in tiles.iter().enumerate().take(8) {
        let (x0, y0) = (gap + (i as u32 % 4) * (w + gap), gap + (i as u32 / 4) * (h + gap));
        for y in 0..h {
            let from = ((y * w) * 4) as usize;
            let to = (((y0 + y) * out.w + x0) * 4) as usize;
            out.px[to..to + (w * 4) as usize].copy_from_slice(&t.px[from..from + (w * 4) as usize]);
        }
    }
    out
}

pub struct StressPage {
    file: Option<String>,
    tiles: Vec<(Art, Option<Rc<Pic>>)>,
    big: Option<usize>,
    body: Body,
}
const TRIAL: u32 = 100;

impl StressPage {
    fn load(&mut self, a: &mut App, path: &str) {
        read_for(a, self, path, 1200, Self::got);
    }
    fn got(&mut self, a: &mut App, path: String, art: Option<Art>) {
        let Some(art) = art else {
            return a.toasts.problem("That file can't be read as a picture. A PNG with a see-through background works best.");
        };
        let logo = cut_out(&art);
        self.tiles = (0..TRIALS.len())
            .map(|n| {
                let t = trial(n, &logo);
                let pic = at_once(&a.g, &pixels_of(&t));
                (t, pic)
            })
            .collect();
        self.file = Some(path.to_string());
        self.big = None;
        self.body = Default::default();
    }
}

impl View for StressPage {
    fn name(&self) -> &'static str {
        "stress"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match &self.file {
            Some(f) => format!("{}: {} trials", file_name(f), self.tiles.len()),
            None => "no logo".into(),
        }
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
    fn back(&mut self, a: &mut App) -> bool {
        let was = self.big.take().is_some();
        if was {
            a.sound(Sound::Back);
        }
        was
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.load(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("image-plus"), "Choose a logo".to_string(), Act::Tell(CHOOSE))];
        if self.file.is_some() {
            buttons.push((Some("save"), "Keep the sheet".to_string(), Act::Tell(SAVE)));
        }
        let y = a.page_head("Logo stress test", &self.file.as_deref().map(file_name).unwrap_or_default(), buttons);
        a.ui.fallback = id(("page button", 0));
        if self.file.is_none() {
            a.g.text(
                "Choose your logo, or drop it here. It's shown tiny, in one colour, reversed, on a photograph, blurred and in grey.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)).lines(3),
                (w - edge * 2.0).min(900.0 * u),
                QUIET,
            );
            a.draw_hints(&self.hints(a));
            return;
        }
        if let Some((i, (_, Some(pic)))) = self.big.and_then(|i| self.tiles.get(i).map(|t| (i, t))) {
            let frame = r(edge, y, w - edge * 2.0, (h - 110.0 * u - y).max(100.0 * u));
            let shown = a.g.whole(pic, frame, 1.0, (0.5, 0.0));
            let key = id(("trial", i));
            a.ui.row = 5;
            a.ui.put(&a.g, key, shown, Act::Tell(TRIAL + i as u32));
            a.ui.fallback = key;
            a.ring(key, shown, 12.0 * u);
            a.g.text(
                &format!("{}: {}", TRIALS[i].0, TRIALS[i].1),
                edge,
                shown.bottom() + 10.0 * u,
                font(a.m(13.0, 18.0)).weight(600),
                w - edge * 2.0,
                white(1.0),
            );
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let gap = 16.0 * u;
        let wide = w - edge * 2.0;
        let cols = if wide > a.m(900.0, 1400.0) { 4 } else { 2 };
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let ph = cw * TILE.1 as f32 / TILE.0 as f32;
        let high = ph + a.m(52.0, 70.0);
        for (i, (_, pic)) in self.tiles.iter().enumerate() {
            let b = r(edge + (i % cols) as f32 * (cw + gap), top + (i / cols) as f32 * (high + gap), cw, high);
            let key = id(("trial", i));
            a.ui.row = 5 + (i / cols) as u32;
            a.ui.put(&a.g, key, b, Act::Tell(TRIAL + i as u32));
            self.body.at(key, b.y - top, b.bottom() - top);
            if let Some(p) = pic {
                a.g.image(p, r(b.x, b.y, cw, ph), 12.0 * u, 1.0, (0.5, 0.5));
            }
            a.g.text(TRIALS[i].0, b.x + 4.0 * u, b.y + ph + 8.0 * u, font(a.m(13.0, 18.0)).weight(700), cw, white(1.0));
            a.g.text(TRIALS[i].1, b.x + 4.0 * u, b.y + ph + a.m(28.0, 38.0), font(a.m(11.0, 14.0)), cw, QUIET);
            a.ring(key, r(b.x, b.y, cw, ph), 12.0 * u);
        }
        let all = self.tiles.len().div_ceil(cols) as f32 * (high + gap);
        self.body.scroll.step(&mut a.ui, all + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose your logo", false, &[PICTURES], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            SAVE => {
                let Some(f) = &self.file else { return };
                let name = format!("{} stress test", file_name(f));
                let tiles: Vec<Art> = self.tiles.iter().map(|t| t.0.clone()).collect();
                if let Some(path) = save_art(a, "Logo tests", &name, &sheet(&tiles)) {
                    a.sound(Sound::Saved);
                    a.s.add("stress kept");
                    a.toasts.plain(format!("Kept in your notes: {path}"));
                }
            }
            n if n >= TRIAL => {
                // One on its own, large; pressing it again goes back to all of them.
                let i = (n - TRIAL) as usize;
                self.big = if self.big == Some(i) { None } else { Some(i) };
                a.sound(if self.big.is_some() { Sound::Open } else { Sound::Back });
            }
            _ => {}
        }
    }
}

// ----- critique -----

pub const CHECKS: [&str; 8] = [
    "One thing is clearly first",
    "The order to read it in is obvious",
    "Small text still reads at arm's length",
    "The contrast holds in grey",
    "Things line up on a grid",
    "Spacing is the same where it means the same",
    "Few colours, each there for a reason",
    "Nothing more could be taken away",
];
#[derive(Clone, Default, Serialize, Deserialize, Debug, PartialEq)]
#[serde(default)]
pub struct Pin {
    /// Where on the picture, 0 to 1 each way.
    pub x: f32,
    pub y: f32,
    pub text: String,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Crit {
    pub pins: Vec<Pin>,
    pub checked: Vec<usize>,
}
fn load_crits(data: &Path) -> BTreeMap<String, Crit> {
    crate::base::kept_in(&data.join("critiques.json"))
}

/// How much two colours stand apart, 1 to 21, the way web rules measure it.
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let light = |c: [u8; 3]| {
        let part = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.040_45 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * part(c[0]) + 0.7152 * part(c[1]) + 0.0722 * part(c[2])
    };
    let (x, y) = (light(a), light(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// The picture with numbered pins painted on it.
pub fn pinned(art: &Art, pins: &[Pin]) -> Art {
    let Some(size) = tiny_skia::IntSize::from_wh(art.w, art.h) else { return art.clone() };
    let Some(mut pm) = Pixmap::from_vec(pixels_of(art).px, size) else { return art.clone() };
    // (The pixels are blue, green, red, so colours are given that way round.)
    let k = (art.w.max(art.h) as f32 / 900.0).max(0.6);
    let ink = |c: [u8; 3]| {
        let mut p = Paint { anti_alias: true, ..Default::default() };
        p.set_color_rgba8(c[2], c[1], c[0], 255);
        p
    };
    // The numbers, drawn as strokes on a grid four wide and six high.
    const DIGITS: [&str; 10] = [
        "0,1 1,0 3,0 4,1 4,5 3,6 1,6 0,5 0,1",
        "1,1 2,0 2,6;1,6 3,6",
        "0,1 1,0 3,0 4,1 4,2 0,6 4,6",
        "0,0 4,0 2,2.5 4,4 4,5 3,6 1,6 0,5",
        "3,6 3,0 0,4 4,4",
        "4,0 0,0 0,3 3,3 4,4 4,5 3,6 0,6",
        "3,0 1,1 0,3 0,5 1,6 3,6 4,5 4,4 3,3 0,3",
        "0,0 4,0 1.5,6",
        "1,0 3,0 4,1 3,3 1,3 0,1 1,0;1,3 0,4.5 1,6 3,6 4,4.5 3,3",
        "4,3 1,3 0,2 0,1 1,0 3,0 4,1 4,3 3,5 1,6",
    ];
    for (i, pin) in pins.iter().enumerate() {
        let (x, y, rad) = (pin.x * art.w as f32, pin.y * art.h as f32, 17.0 * k);
        for (r, c) in [(rad + 3.0 * k, [255, 255, 255]), (rad, [222, 52, 76])] {
            if let Some(path) = PathBuilder::from_circle(x, y, r) {
                pm.fill_path(&path, &ink(c), FillRule::Winding, Transform::identity(), None);
            }
        }
        let text = (i + 1).to_string();
        let cell = 2.3 * k;
        let width = text.len() as f32 * cell * 5.4 - cell * 1.4;
        for (n, d) in text.bytes().enumerate() {
            let (ox, oy) = (x - width / 2.0 + n as f32 * cell * 5.4, y - cell * 3.0);
            for part in DIGITS[usize::from(d - b'0')].split(';') {
                let mut b = PathBuilder::new();
                for (j, pt) in part.split(' ').enumerate() {
                    let Some((px, py)) = pt.split_once(',') else { continue };
                    let (px, py) = (ox + px.parse::<f32>().unwrap_or(0.0) * cell, oy + py.parse::<f32>().unwrap_or(0.0) * cell);
                    if j == 0 { b.move_to(px, py) } else { b.line_to(px, py) }
                }
                if let Some(path) = b.finish() {
                    let pen = Stroke { width: 3.0 * k, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
                    pm.stroke_path(&path, &ink([255, 255, 255]), &pen, Transform::identity(), None);
                }
            }
        }
    }
    let px = pm.take();
    let out = px
        .chunks_exact(4)
        .flat_map(|p| {
            let a = p[3];
            let un = |v: u8| if a == 0 { 0 } else { (u32::from(v) * 255 / u32::from(a)).min(255) as u8 };
            [un(p[2]), un(p[1]), un(p[0]), a]
        })
        .collect();
    Art { w: art.w, h: art.h, px: out }
}

#[derive(Clone, Copy, PartialEq)]
enum Looking {
    Colour,
    Grey,
    Squint,
}
pub struct CritPage {
    file: Option<String>,
    art: Option<Art>,
    pics: [Option<Rc<Pic>>; 3],
    looking: Looking,
    crit: Crit,
    /// Measuring contrast: the colours clicked so far.
    measure: Option<Vec<[u8; 3]>>,
    shown: R,
    body: Body,
}
const COLOUR: u32 = 20;
const MEASURE: u32 = 23;
const KEEP: u32 = 24;
const CHECK: u32 = 40;
const EDIT: u32 = 200;

impl CritPage {
    fn load(&mut self, a: &mut App, path: &str) {
        read_for(a, self, path, 1800, Self::got);
    }
    fn got(&mut self, a: &mut App, path: String, art: Option<Art>) {
        let Some(art) = art else {
            return a.toasts.problem("That file can't be read as a picture. PNG, JPEG, TIFF, WebP and BMP work.");
        };
        let grey = {
            let mut g = art.clone();
            for p in g.px.chunks_exact_mut(4) {
                let l = (0.2126 * f32::from(p[0]) + 0.7152 * f32::from(p[1]) + 0.0722 * f32::from(p[2])).round() as u8;
                p[..3].fill(l);
            }
            g
        };
        let soft = blurred(&shrunk(&art, 450), 4);
        self.pics = [at_once(&a.g, &pixels_of(&art)), at_once(&a.g, &pixels_of(&grey)), at_once(&a.g, &pixels_of(&soft))];
        self.crit = load_crits(&a.data).get(&path).cloned().unwrap_or_default();
        self.art = Some(art);
        self.file = Some(path.to_string());
        self.looking = Looking::Colour;
        self.measure = None;
    }
    fn save(&mut self, a: &mut App) {
        let Some(f) = &self.file else { return };
        let mut all = load_crits(&a.data);
        all.insert(f.clone(), self.crit.clone());
        if let Err(e) = crate::base::keep_in(&a.data.join("critiques.json"), &all) {
            a.toasts.problem(format!("Your comments couldn't be kept: {e}"));
        }
    }
    fn write_pin(&mut self, a: &mut App, i: usize, x: f32, y: f32) {
        let old = self.crit.pins.get(i).map(|p| p.text.clone()).unwrap_or_default();
        let title = format!("Comment {}", i + 1);
        a.sound(Sound::Page);
        a.open(
            crate::boxes::Form::new("pin", &title, "Pin it")
                .icon("pencil")
                .fill("What works here, or doesn't (empty removes it)", &old, 3)
                .save(move |a, f| {
                    let text = f.text(0).trim().replace('\n', " ");
                    a.drafts.remove("pin");
                    a.sound(Sound::Tick);
                    a.with_view::<CritPage, _>(|p, a| {
                        match (p.crit.pins.get_mut(i), text.is_empty()) {
                            (Some(_), true) => {
                                p.crit.pins.remove(i);
                            }
                            (Some(pin), false) => pin.text = text.clone(),
                            (None, false) => p.crit.pins.push(Pin { x, y, text: text.clone() }),
                            (None, true) => {}
                        }
                        p.save(a);
                    });
                    Ok(())
                }),
        );
    }
    /// The picture with its pins, and a note that lists them.
    fn keep(&mut self, a: &mut App) {
        let (Some(f), Some(art)) = (self.file.clone(), self.art.as_ref()) else { return };
        let name = format!("{} critique", file_name(&f));
        let marked = pinned(art, &self.crit.pins);
        let Some(picture) = save_art(a, "Critiques", &name, &marked) else { return };
        let (y, m, d) = civil(a.now);
        let mut note = format!(
            "# {name}\n\n{d} {} {y}\n\n![[{}]]\n\n## Comments\n\n",
            MONTHS[(m as usize).saturating_sub(1).min(11)],
            picture.rsplit('/').next().unwrap_or(&picture)
        );
        for (i, p) in self.crit.pins.iter().enumerate() {
            note.push_str(&format!("{}. {}\n", i + 1, p.text));
        }
        note.push_str("\n## Checklist\n\n");
        for (i, c) in CHECKS.iter().enumerate() {
            note.push_str(&format!("- {} {c}\n", if self.crit.checked.contains(&i) { "✅" } else { "⬜" }));
        }
        let path = picture.trim_end_matches(".png").to_string() + ".md";
        match a.v.create(&path, note.as_bytes()) {
            Ok(()) => {
                a.s.add("critique kept");
                a.sound(Sound::Saved);
                a.toasts.with("notebook-pen", "Kept as a note. Press to open it.", act(move |a| a.open_note(&path, None)));
            }
            Err(e) => a.toasts.problem(format!("The note couldn't be written: {e}")),
        }
    }
}

impl View for CritPage {
    fn name(&self) -> &'static str {
        "critique"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match &self.file {
            Some(f) => format!("{}: {} pins, {} checked", file_name(f), self.crit.pins.len(), self.crit.checked.len()),
            None => "no picture".into(),
        }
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
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let Mouse::Down(x, y) = m else { return false };
        let s = self.shown;
        if self.art.is_none() || x < s.x || x > s.right() || y < s.y || y > s.bottom() {
            return false;
        }
        let at = ((x - s.x) / s.w.max(1.0), (y - s.y) / s.h.max(1.0));
        if self.measure.is_some() {
            let Some(art) = &self.art else { return true };
            let px = ((at.0 * art.w as f32) as u32).min(art.w - 1);
            let py = ((at.1 * art.h as f32) as u32).min(art.h - 1);
            let i = ((py * art.w + px) * 4) as usize;
            if let Some(l) = &mut self.measure {
                if l.len() >= 2 {
                    l.clear();
                }
                l.push([art.px[i], art.px[i + 1], art.px[i + 2]]);
            }
            a.sound(Sound::Tick);
            return true;
        }
        // A click on a pin opens it; anywhere else makes a new one.
        let near = self.crit.pins.iter().position(|p| ((p.x - at.0) * s.w).hypot((p.y - at.1) * s.h) < 20.0 * a.u);
        match near {
            Some(i) => self.write_pin(a, i, at.0, at.1),
            None => self.write_pin(a, self.crit.pins.len(), at.0, at.1),
        }
        true
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.load(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("image-plus"), "Choose a picture".to_string(), Act::Tell(CHOOSE))];
        if self.file.is_some() {
            buttons.push((Some("save"), "Keep as a note".to_string(), Act::Tell(KEEP)));
        }
        let y = a.page_head("Critique", &self.file.as_deref().map(file_name).unwrap_or_default(), buttons);
        a.ui.fallback = id(("page button", 0));
        if self.art.is_none() {
            self.shown = R::default();
            a.g.text(
                "Choose your work, or drop it here. Click on it to pin a comment, tick the checklist, and look at it in grey or blurred.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)).lines(3),
                (w - edge * 2.0).min(900.0 * u),
                QUIET,
            );
            a.draw_hints(&self.hints(a));
            return;
        }
        a.ui.row = 3;
        let chips: Vec<Choice> =
            [("eye", "Colour", Looking::Colour), ("circle-half", "Grey", Looking::Grey), ("scan-eye", "Squint", Looking::Squint)]
                .iter()
                .enumerate()
                .map(|(i, c)| (None, c.1.to_string(), self.looking == c.2 && self.measure.is_none(), Act::Tell(COLOUR + i as u32)))
                .chain([(Some("droplet"), "Measure contrast".to_string(), self.measure.is_some(), Act::Tell(MEASURE))])
                .collect();
        let top = y + a.choices("crit look", edge, y, w - edge * 2.0, &chips) + 14.0 * u;
        let bottom = h - 70.0 * u;
        let frame = r(edge, top, (w - edge * 2.0) * 0.62, (bottom - top).max(100.0 * u));
        let which = match self.looking {
            Looking::Colour => 0,
            Looking::Grey => 1,
            Looking::Squint => 2,
        };
        if let Some(p) = &self.pics[which] {
            self.shown = a.g.whole(p, frame, 1.0, (0.0, 0.0));
        }
        let s = self.shown;
        if self.looking == Looking::Colour && self.measure.is_none() {
            for (i, p) in self.crit.pins.iter().enumerate() {
                let (px, py, rad) = (s.x + p.x * s.w, s.y + p.y * s.h, 13.0 * u);
                a.g.block(
                    r(px - rad - 2.0 * u, py - rad - 2.0 * u, (rad + 2.0 * u) * 2.0, (rad + 2.0 * u) * 2.0),
                    rad + 2.0 * u,
                    white(1.0),
                );
                a.g.block(r(px - rad, py - rad, rad * 2.0, rad * 2.0), rad, rgba(222, 52, 76, 1.0));
                let t = (i + 1).to_string();
                let f = font(13.0 * u).weight(700);
                let tw = a.g.wide(&t, f);
                a.g.text(&t, px - tw / 2.0, py - 9.0 * u, f, tw + 2.0, white(1.0));
            }
        }
        // The side: comments and the checklist.
        let x = frame.right() + 24.0 * u;
        let wide = w - edge - x;
        self.body.follow(a, bottom - top);
        let at = self.body.scroll.at;
        self.body.begin(a, top);
        let mut ly = top - at;
        let from = ly;
        let head = font(a.m(13.0, 17.0)).weight(700);
        if let Some(l) = &self.measure {
            a.g.text("CONTRAST", x, ly, head, wide, accent(1.0));
            ly += a.m(26.0, 34.0);
            let said = match l.len() {
                0 => "Click the text colour on your work.".to_string(),
                1 => "Now click what's behind it.".to_string(),
                _ => {
                    let c = contrast(l[0], l[1]);
                    let pass = if c >= 7.0 {
                        "Passes for any text."
                    } else if c >= 4.5 {
                        "Passes for normal text."
                    } else if c >= 3.0 {
                        "Only for large text."
                    } else {
                        "Too faint to read well."
                    };
                    format!("{c:.1} to 1. {pass}")
                }
            };
            for (i, c) in l.iter().enumerate() {
                let b = r(x + i as f32 * 52.0 * u, ly, 44.0 * u, 44.0 * u);
                a.g.block(b, 10.0 * u, rgba(c[0], c[1], c[2], 1.0));
                a.g.frame(b, 10.0 * u, 1.5 * a.px(), white(0.5));
            }
            if !l.is_empty() {
                ly += 56.0 * u;
            }
            let t = a.g.words(&said, font(a.m(13.0, 17.0)).lines(3), wide);
            a.g.say(&t, x, ly, white(0.95));
            ly += t.h + 20.0 * u;
        }
        a.g.text("COMMENTS", x, ly, head, wide, accent(1.0));
        ly += a.m(26.0, 34.0);
        let text = font(a.m(12.5, 16.0)).lines(5).height(1.35);
        if self.crit.pins.is_empty() {
            let t = a.g.words("Click on your work to pin one.", text, wide);
            a.g.say(&t, x, ly, QUIET);
            ly += t.h + 8.0 * u;
        }
        for (i, p) in self.crit.pins.iter().enumerate() {
            let t = a.g.words(&format!("{}. {}", i + 1, p.text), text, wide - 24.0 * u);
            let b = r(x, ly, wide, t.h + 16.0 * u);
            let key = id(("pin", i));
            a.ui.row = 5 + i as u32;
            a.ui.put(&a.g, key, b, Act::Tell(EDIT + i as u32));
            self.body.at(key, b.y - from, b.bottom() - from);
            a.g.block(b, 10.0 * u, white(0.07));
            a.g.say(&t, x + 12.0 * u, ly + 8.0 * u, white(0.95));
            a.ring(key, b, 10.0 * u);
            ly += b.h + 8.0 * u;
        }
        ly += 14.0 * u;
        a.g.text(&format!("CHECKLIST   {} of {}", self.crit.checked.len(), CHECKS.len()), x, ly, head, wide, accent(1.0));
        ly += a.m(26.0, 34.0);
        for (i, c) in CHECKS.iter().enumerate() {
            let t = a.g.words(c, text, wide - 46.0 * u);
            let b = r(x, ly, wide, t.h.max(18.0 * u) + 14.0 * u);
            let key = id(("check", i));
            a.ui.row = 100 + i as u32;
            a.ui.put(&a.g, key, b, Act::Tell(CHECK + i as u32));
            self.body.at(key, b.y - from, b.bottom() - from);
            let on = self.crit.checked.contains(&i);
            a.g.block(b, 10.0 * u, white(if on { 0.12 } else { 0.05 }));
            a.g.icon(
                if on { "square-check" } else { "square" },
                x + 10.0 * u,
                b.y + b.h / 2.0 - 9.0 * u,
                18.0 * u,
                2.0,
                if on { accent(1.0) } else { white(0.7) },
            );
            a.g.say(&t, x + 36.0 * u, b.y + 7.0 * u, white(if on { 1.0 } else { 0.85 }));
            a.ring(key, b, 10.0 * u);
            ly += b.h + 6.0 * u;
        }
        self.body.scroll.step(&mut a.ui, ly - from - (bottom - top) + 20.0 * u);
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose your work", false, &[PICTURES], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            KEEP => self.keep(a),
            MEASURE => {
                self.measure = if self.measure.is_some() { None } else { Some(vec![]) };
                self.looking = Looking::Colour;
                a.sound(Sound::Section);
            }
            n if (COLOUR..COLOUR + 3).contains(&n) => {
                self.looking = [Looking::Colour, Looking::Grey, Looking::Squint][(n - COLOUR) as usize];
                self.measure = None;
                a.sound(Sound::Section);
            }
            n if (CHECK..CHECK + CHECKS.len() as u32).contains(&n) => {
                let i = (n - CHECK) as usize;
                if let Some(at) = self.crit.checked.iter().position(|c| *c == i) {
                    self.crit.checked.remove(at);
                    a.sound(Sound::Untick);
                } else {
                    self.crit.checked.push(i);
                    a.sound(Sound::Tick);
                }
                self.save(a);
            }
            n if n >= EDIT => {
                let i = (n - EDIT) as usize;
                if let Some(p) = self.crit.pins.get(i).cloned() {
                    self.write_pin(a, i, p.x, p.y);
                }
            }
            _ => {}
        }
    }
}

// ----- presenting -----

/// How long each crit talk is meant to be.
pub const TALK: f64 = 180.0;

pub struct PresentPage {
    files: Vec<String>,
    at: usize,
    /// When the clock was started, and what had passed before it was last stopped.
    since: Option<f64>,
    passed: f64,
    rang: bool,
}
const PLAY: u32 = 2;

impl PresentPage {
    fn used(&self, now: f64) -> f64 {
        self.passed + self.since.map_or(0.0, |s| now - s)
    }
    fn go(&mut self, a: &mut App, by: i64) {
        let n = self.files.len() as i64;
        if n == 0 {
            return;
        }
        let to = (self.at as i64 + by).clamp(0, n - 1) as usize;
        if to != self.at {
            self.at = to;
            a.sound(Sound::Move);
            if self.since.is_none() && self.passed == 0.0 {
                self.since = Some(a.t);
            }
        }
    }
}

impl View for PresentPage {
    fn name(&self) -> &'static str {
        "present"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        if self.files.is_empty() {
            "no slides".into()
        } else {
            format!(
                "slide {} of {}: {}, clock {}",
                self.at + 1,
                self.files.len(),
                file_name(&self.files[self.at]),
                if self.since.is_some() { "running" } else { "stopped" }
            )
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Back, "Back")]
    }
    fn dropped(&mut self, _a: &mut App, paths: &[String]) -> bool {
        self.files.extend(paths.iter().cloned());
        true
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.files.is_empty() || !p.plain() {
            return false;
        }
        match p.key {
            Key::Right | Key::Down | Key::Enter => self.go(a, 1),
            Key::Left | Key::Up => self.go(a, -1),
            Key::Space => self.press(a, PLAY),
            Key::Char('r') => {
                self.since = None;
                self.passed = 0.0;
                self.rang = false;
                self.at = 0;
                a.sound(Sound::Back);
            }
            _ => return false,
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if self.files.is_empty() {
            let y = a.page_head("Crit presenter", "", vec![(Some("image-plus"), "Choose your slides".into(), Act::Tell(CHOOSE))]);
            a.ui.fallback = id(("page button", 0));
            a.g.text("Choose pictures of your work, in order. They fill the screen, with a three-minute speaking clock. Arrows move, Space stops the clock, R starts over.", edge, y + 8.0 * u, font(a.m(15.0, 20.0)).lines(4), (w - edge * 2.0).min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        a.g.block(r(0.0, 0.0, w, h), 0.0, rgba(8, 8, 10, 1.0));
        let src = Src::File(self.files[self.at].clone().into(), 0);
        if let Some(pic) = a.pics.get(&src, Size::Whole) {
            a.g.whole(&pic, r(w * 0.03, h * 0.04, w * 0.94, h * 0.86), 1.0, (0.5, 0.5));
        }
        // The next one is made ready.
        if let Some(n) = self.files.get(self.at + 1) {
            a.pics.get(&Src::File(n.clone().into(), 0), Size::Whole);
        }
        let used = self.used(a.t);
        let left = TALK - used;
        if self.since.is_some() {
            a.ui.wake_at(a.t + (1.0 - used.fract()).max(0.05));
        }
        if left <= 0.0 && !self.rang {
            self.rang = true;
            a.sound(Sound::Problem);
        }
        let shown = left.abs().ceil() as u64;
        let clock = format!("{}{}:{:02}", if left < 0.0 { "+" } else { "" }, shown / 60, shown % 60);
        let colour = if left < 0.0 {
            rgba(255, 96, 96, 1.0)
        } else if left < 30.0 {
            rgba(255, 190, 80, 1.0)
        } else {
            white(0.9)
        };
        let (cx, cy) = (w - 62.0 * u, h - 46.0 * u);
        a.g.arc(cx, cy, 24.0 * u, 1.0, 3.0 * u, white(0.14));
        a.g.arc(cx, cy, 24.0 * u, (left / TALK).clamp(0.0, 1.0) as f32, 3.0 * u, colour);
        let f = font(22.0 * u).weight(600);
        let tw = a.g.wide(&clock, f);
        a.g.text(&clock, cx - 40.0 * u - tw, cy - 15.0 * u, f, tw + 4.0, colour);
        let count = format!("{} / {}{}", self.at + 1, self.files.len(), if self.since.is_none() && used > 0.0 { "   paused" } else { "" });
        a.g.text(&count, 40.0 * u, cy - 10.0 * u, font(14.0 * u), 300.0 * u, white(0.6));
        let key = id("present stage");
        a.ui.row = 3;
        a.ui.put(&a.g, key, r(0.0, 0.0, w, h), Act::None);
        a.ui.fallback = key;
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                let mut files = a.os.choose("Choose your slides, in order", false, &[PICTURES], true, None);
                files.sort_by_key(|f| fold(&file_name(f)));
                self.files = files;
                self.at = 0;
                self.since = None;
                self.passed = 0.0;
                self.rang = false;
            }
            PLAY => {
                match self.since.take() {
                    Some(s) => self.passed += a.t - s,
                    None => self.since = Some(a.t),
                }
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

impl App {
    pub fn open_mockup(&mut self) {
        self.s.add("mockup");
        self.page(MockPage { file: None, art: None, scene: 0, done: None, job: None });
    }
    pub fn open_stress(&mut self) {
        self.s.add("stress");
        self.page(StressPage { file: None, tiles: vec![], big: None, body: Default::default() });
    }
    pub fn open_critique(&mut self) {
        self.s.add("critique");
        self.page(CritPage {
            file: None,
            art: None,
            pics: [None, None, None],
            looking: Looking::Colour,
            crit: Default::default(),
            measure: None,
            shown: R::default(),
            body: Default::default(),
        });
    }
    pub fn open_present(&mut self) {
        self.s.add("present");
        self.page(PresentPage { files: vec![], at: 0, since: None, passed: 0.0, rang: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn logo() -> Art {
        // A red square on white paper.
        let mut a = flat(200, 200, [255, 255, 255]);
        for y in 50..150 {
            for x in 50..150 {
                let i = (y * 200 + x) * 4;
                a.px[i..i + 3].copy_from_slice(&[210, 30, 40]);
            }
        }
        a
    }
    #[test]
    fn paper_is_cut_away_and_the_colour_found() {
        let c = cut_out(&logo());
        assert_eq!(c.px[3], 0);
        assert_eq!(c.px[(100 * 200 + 100) * 4 + 3], 255);
        let m = main_colour(&c);
        assert!(m[0] > 190 && m[1] < 60, "{m:?}");
    }
    #[test]
    fn trials_and_their_sheet() {
        let c = cut_out(&logo());
        let tiles: Vec<Art> = (0..TRIALS.len()).map(|n| trial(n, &c)).collect();
        assert!(tiles.iter().all(|t| (t.w, t.h) == TILE));
        // Reversed: white in the middle, dark around.
        let at = |t: &Art, x: u32, y: u32| t.px[((y * t.w + x) * 4) as usize];
        assert!(at(&tiles[3], 320, 240) > 240 && at(&tiles[3], 5, 5) < 30);
        let s = sheet(&tiles);
        assert_eq!((s.w, s.h), (640 * 4 + 120, 480 * 2 + 72));
    }
    #[test]
    fn contrast_as_the_web_measures_it() {
        assert!((contrast([0, 0, 0], [255, 255, 255]) - 21.0).abs() < 0.01);
        assert!((contrast([119, 119, 119], [255, 255, 255]) - 4.48).abs() < 0.05);
    }
    #[test]
    fn pins_are_painted() {
        let a = flat(400, 300, [10, 200, 10]);
        let p = pinned(&a, &[Pin { x: 0.5, y: 0.5, text: "x".into() }]);
        let i = ((150 * 400 + 192) * 4) as usize;
        assert!(p.px[i] > 180 && p.px[i + 1] < 90, "{:?}", &p.px[i..i + 3]);
        assert_eq!(&p.px[0..3], &[10, 200, 10]);
    }
}
