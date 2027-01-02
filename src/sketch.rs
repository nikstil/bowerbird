//! A sketch pad: draw with the mouse or a pen, and put the drawing into a note.
use crate::base::{DAY, Within, civil};
use crate::{app::*, gfx::*, pics::*, sounds::Sound, ui::*, vault::stem};
use serde::{Deserialize, Serialize};
use std::{
    rc::Rc,
    sync::atomic::{AtomicU32, Ordering},
};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

/// How hard a pen presses, out of 1024. 0: it isn't a pen.
pub static PRESSURE: AtomicU32 = AtomicU32::new(0);

const SHEET: (f32, f32) = (1600.0, 1000.0);
const PAPER: (u8, u8, u8) = (246, 243, 236);
const INKS: [(&str, (u8, u8, u8)); 5] =
    [("Black", (28, 28, 34)), ("Red", (206, 58, 46)), ("Blue", (40, 92, 190)), ("Green", (46, 132, 84)), ("Erase", PAPER)];
const SIZES: [(&str, f32); 3] = [("Fine", 3.0), ("Medium", 7.0), ("Bold", 16.0)];

#[derive(Clone, Serialize, Deserialize)]
pub struct Mark {
    ink: usize,
    width: f32,
    /// Where on the sheet, and how hard (0 to 1; with a mouse always 0.5).
    points: Vec<(f32, f32, f32)>,
}

fn paint(marks: &[Mark]) -> Option<Pixmap> {
    let mut sheet = blank()?;
    paint_on(&mut sheet, marks);
    Some(sheet)
}
fn blank() -> Option<Pixmap> {
    let mut sheet = Pixmap::new(SHEET.0 as u32, SHEET.1 as u32)?;
    sheet.fill(tiny_skia::Color::from_rgba8(PAPER.0, PAPER.1, PAPER.2, 255));
    Some(sheet)
}
fn paint_on(sheet: &mut Pixmap, marks: &[Mark]) {
    for m in marks {
        let (_, c) = INKS[m.ink.min(INKS.len() - 1)];
        let mut ink = Paint { anti_alias: true, ..Default::default() };
        ink.set_color_rgba8(c.0, c.1, c.2, 255);
        let pen = |w: f32| Stroke { width: w, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
        let thick = |p: f32| m.width * (0.35 + 1.3 * p) * if m.ink == 4 { 3.0 } else { 1.0 };
        let p = &m.points;
        if p.len() == 1 {
            let mut b = PathBuilder::new();
            b.move_to(p[0].0, p[0].1);
            b.line_to(p[0].0 + 0.1, p[0].1);
            if let Some(path) = b.finish() {
                sheet.stroke_path(&path, &ink, &pen(thick(p[0].2)), Transform::identity(), None);
            }
            continue;
        }
        // From the middle of one step to the middle of the next, so it curves; each piece as thick as the pen pressed there.
        let mid = |a: (f32, f32, f32), b: (f32, f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
        for i in 0..p.len() {
            let from = if i == 0 { (p[0].0, p[0].1) } else { mid(p[i - 1], p[i]) };
            let to = if i + 1 == p.len() { (p[i].0, p[i].1) } else { mid(p[i], p[i + 1]) };
            let mut b = PathBuilder::new();
            b.move_to(from.0, from.1);
            b.quad_to(p[i].0, p[i].1, to.0, to.1);
            if let Some(path) = b.finish() {
                sheet.stroke_path(&path, &ink, &pen(thick(p[i].2)), Transform::identity(), None);
            }
        }
    }
}
fn px(sheet: &Pixmap, cut: (u32, u32, u32, u32)) -> Px {
    let (x, y, w, h) = cut;
    let (data, wide) = (sheet.data(), (w * 4) as usize);
    let mut out = vec![0u8; wide * h as usize];
    crate::base::by_rows(&mut out, wide, |row, to| {
        let from = ((y as usize + row) * sheet.width() as usize + x as usize) * 4;
        for (p, q) in data[from..from + wide].chunks_exact(4).zip(to.chunks_exact_mut(4)) {
            (q[0], q[1], q[2], q[3]) = (p[2], p[1], p[0], 255);
        }
    });
    Px { px: out, w, h }
}
/// The part of the sheet with something drawn on it, with a little room around it.
fn drawn(marks: &[Mark]) -> Option<(u32, u32, u32, u32)> {
    let mut b: Option<(f32, f32, f32, f32)> = None;
    for m in marks.iter().filter(|m| m.ink != 4) {
        for p in &m.points {
            let r = m.width * 1.7;
            let n = (p.0 - r, p.1 - r, p.0 + r, p.1 + r);
            b = Some(b.map_or(n, |o| (o.0.min(n.0), o.1.min(n.1), o.2.max(n.2), o.3.max(n.3))));
        }
    }
    let (l, t, r, b) = b?;
    let (l, t) = ((l - 30.0).max(0.0) as u32, (t - 30.0).max(0.0) as u32);
    let (r, b) = ((r + 30.0).min(SHEET.0) as u32, (b + 30.0).min(SHEET.1) as u32);
    Some((l, t, (r - l).max(1), (b - t).max(1)))
}

#[derive(Default)]
pub struct SketchPage {
    /// The note it goes into. None: your Inbox.
    note: Option<String>,
    marks: Vec<Mark>,
    begun: bool,
    drawing: Option<Vec<(f32, f32, f32)>>,
    shown: Option<Rc<Pic>>,
    stale: bool,
    /// The sheet with the first so many strokes on it, and how it was some strokes ago, for undoing. All of them anew for each stroke
    /// would take longer and longer.
    paper: Option<(Pixmap, usize)>,
    before: Vec<(Pixmap, usize)>,
    sheet: R,
    ink: usize,
    size: usize,
}

impl SketchPage {
    /// Kept while you work, so nothing is lost if you leave.
    fn keep(&self, a: &mut App) {
        let _ = crate::later::keep(&a.data.join("sketch.json"), self.marks.clone());
    }
    /// Paints what's new since the last time.
    fn paint_new(&mut self, a: &App) {
        let n = self.marks.len();
        if self.paper.as_ref().is_none_or(|p| p.1 > n) {
            self.before.retain(|p| p.1 <= n);
            self.paper = self.before.last().cloned().or_else(|| Some((blank()?, 0)));
        }
        let Some((sheet, done)) = &mut self.paper else { return };
        while *done < n {
            // Every twelve strokes one is put aside. Three of them are enough: whoever undoes more waits a moment.
            let to = (*done / 12 * 12 + 12).min(n);
            paint_on(sheet, &self.marks[*done..to]);
            *done = to;
            if to % 12 == 0 && self.before.last().is_none_or(|b| b.1 < to) {
                if self.before.len() == 3 {
                    self.before.remove(0);
                }
                self.before.push((sheet.clone(), to));
            }
        }
        self.shown = bare(&a.g, &px(sheet, (0, 0, SHEET.0 as u32, SHEET.1 as u32)));
    }
    fn undo(&mut self, a: &mut App) {
        if self.marks.pop().is_none() {
            return a.sound(Sound::End);
        }
        self.stale = true;
        self.keep(a);
        a.sound(Sound::Untick);
    }
    /// The drawing is done: its strokes, which part of the sheet they're on, and the note it belongs in.
    fn finish(&mut self, a: &mut App) -> Option<Finished> {
        let Some(cut) = drawn(&self.marks) else {
            a.sound(Sound::End);
            a.toasts.with("pencil", "Draw something first.", Act::None);
            return None;
        };
        self.keep(a);
        Some((self.marks.clone(), cut, self.note.clone().unwrap_or_else(|| "Inbox.md".into())))
    }
}
type Finished = (Vec<Mark>, (u32, u32, u32, u32), String);

impl App {
    /// Closes the page, makes a picture of the drawing on the side, and puts it in its note. Until it's there the strokes stay where the
    /// sketch pad keeps them.
    fn finish_sketch(&mut self) {
        let mut done = None;
        self.with_view::<SketchPage, _>(|s, a| done = s.finish(a));
        let Some((marks, cut, to)) = done else { return };
        self.close(false);
        self.in_background(move || {
            let png = paint(&marks).and_then(|s| png(&px(&s, cut)));
            Box::new(move |a: &mut App| a.put_sketch(png, to))
        });
    }
    fn put_sketch(&mut self, png: Option<Vec<u8>>, to: String) {
        let Some(png) = png else {
            return self.toasts.problem("The drawing couldn't be saved. It's still in the sketch pad.");
        };
        let a = self;
        let day = civil(a.now);
        let s = a.now.rem_euclid(DAY);
        let name = format!("Sketch {}-{:02}-{:02} {:02}.{:02}.{:02}.png", day.0, day.1, day.2, s / 3600, s / 60 % 60, s % 60);
        if let Err(e) = a.v.create(&format!("Files/Sketches/{name}"), &png) {
            return a.toasts.problem(format!("The drawing couldn't be saved: {e}. It's still in the sketch pad."));
        }
        a.s.add("sketched");
        let _ = crate::later::keep(&a.data.join("sketch.json"), Vec::<Mark>::new());
        a.sketch_line(to, format!("![[{name}]]"));
    }
}

impl App {
    /// Puts the line into the page you're writing, if it's open; otherwise onto the end of the note.
    fn sketch_line(&mut self, to: String, line: String) {
        let writing = self
            .views
            .iter()
            .any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.name() == "editor" && v.about().as_deref() == Some(to.as_str())));
        if writing {
            self.in_editor_at(move |e, a, p| {
                e.insert_line(a, &line);
                e.save(a, p);
            });
        } else if !self.add_line(&to, &line, "The drawing is out of the note again.") {
            return;
        }
        self.v.refresh();
        self.sound(Sound::Saved);
        self.toasts.plain(format!("Your drawing is in {}.", stem(&to)));
    }
}

impl App {
    pub fn open_sketch(&mut self, note: Option<String>) {
        self.s.add("sketch pad");
        self.open(SketchPage { note, ink: 0, size: 1, ..Default::default() });
    }
}

impl View for SketchPage {
    fn name(&self) -> &'static str {
        "sketch"
    }
    fn state(&self) -> String {
        format!("{} marks, {}, {}", self.marks.len(), INKS[self.ink].0, SIZES[self.size].0)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Back, "Done")]
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            self.marks = crate::base::kept_in(&a.data.join("sketch.json"));
            self.stale = true;
        }
        if std::mem::take(&mut self.stale) || self.shown.is_none() {
            self.paint_new(a);
        }
        let about = self.note.as_deref().map_or_else(|| "Goes into your Inbox".into(), |n| format!("Goes into {}", stem(n)));
        let y = a.page_head(
            "Sketch",
            &about,
            vec![
                (
                    Some("undo-2"),
                    "Undo".into(),
                    act(|a| {
                        a.with_view::<SketchPage, _>(|s, a| s.undo(a));
                    }),
                ),
                (Some("check"), "Put it in the note".into(), act(App::finish_sketch)),
            ],
        );
        a.ui.row = 3;
        let mut x = edge;
        for (i, (name, _)) in INKS.iter().enumerate() {
            let icon = if i == 4 { "eraser" } else { "pencil" };
            let b = a.pill(id(("ink", i)), (x, y), name, Some(icon), 0.0, self.ink == i, Act::Tell(i as u32));
            if self.ink == i {
                a.g.frame(b.grow(3.0 * u), b.h / 2.0 + 3.0 * u, 2.0 * u, accent(1.0));
            }
            x = b.right() + 10.0 * u;
        }
        x += 20.0 * u;
        for (i, (name, _)) in SIZES.iter().enumerate() {
            let b = a.pill(id(("pen size", i)), (x, y), name, None, 0.0, self.size == i, Act::Tell(10 + i as u32));
            if self.size == i {
                a.g.frame(b.grow(3.0 * u), b.h / 2.0 + 3.0 * u, 2.0 * u, accent(1.0));
            }
            x = b.right() + 10.0 * u;
        }
        let top = y + a.m(38.0, 56.0) + 14.0 * u;
        let room = r(edge, top, w - edge * 2.0, h - top - 48.0 * u);
        let s = (room.w / SHEET.0).min(room.h / SHEET.1);
        self.sheet = r(room.x + (room.w - SHEET.0 * s) / 2.0, room.y, SHEET.0 * s, SHEET.1 * s);
        a.g.shadow(self.sheet, 26.0 * u, 0.5);
        if let Some(p) = &self.shown {
            a.g.whole(p, self.sheet, 1.0, (0.5, 0.5));
        }
        if let Some(d) = &self.drawing {
            let c = INKS[self.ink].1;
            let colour = [c.0 as f32 / 255.0, c.1 as f32 / 255.0, c.2 as f32 / 255.0, 1.0];
            for p in d.windows(2) {
                let wide = SIZES[self.size].1 * (0.35 + 1.3 * p[1].2) * if self.ink == 4 { 3.0 } else { 1.0 };
                a.g.line(
                    self.sheet.x + p[0].0 * s,
                    self.sheet.y + p[0].1 * s,
                    self.sheet.x + p[1].0 * s,
                    self.sheet.y + p[1].1 * s,
                    wide * s,
                    colour,
                );
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= 10 {
            self.size = (n - 10) as usize % SIZES.len();
        } else {
            self.ink = n as usize % INKS.len();
        }
        a.sound(Sound::Tick);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let sh = self.sheet;
        let at = |x: f32, y: f32| {
            let s = (sh.w / SHEET.0).max(0.001);
            let pen = PRESSURE.load(Ordering::Relaxed);
            let hard = if pen == 0 { 0.5 } else { (pen as f32 / 1024.0).within(0.0, 1.0) };
            (((x - sh.x) / s).within(0.0, SHEET.0), ((y - sh.y) / s).within(0.0, SHEET.1), hard)
        };
        match m {
            Mouse::Down(x, y) if x >= sh.x && x <= sh.right() && y >= sh.y && y <= sh.bottom() => {
                self.drawing = Some(vec![at(x, y)]);
                true
            }
            Mouse::Move(x, y) => {
                let Some(d) = &mut self.drawing else { return false };
                let p = at(x, y);
                if d.last().is_none_or(|l| (l.0 - p.0).hypot(l.1 - p.1) >= 2.0) {
                    d.push(p);
                }
                true
            }
            Mouse::Up(..) => {
                let Some(points) = self.drawing.take() else { return false };
                self.marks.push(Mark { ink: self.ink, width: SIZES[self.size].1, points });
                self.stale = true;
                self.keep(a);
                true
            }
            _ => false,
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        match p.key {
            Key::Char('z') if p.ctrl => self.undo(a),
            Key::Char(c @ '1'..='5') if p.plain() => self.press(a, c as u32 - '1' as u32),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_drawn_part_is_saved() {
        assert_eq!(drawn(&[]), None);
        let m = Mark { ink: 1, width: 7.0, points: vec![(400.0, 300.0, 0.5), (600.0, 300.0, 0.5)] };
        let cut = drawn(std::slice::from_ref(&m)).unwrap();
        assert_eq!(cut, (358, 258, 283, 83));
        let p = px(&paint(&[m]).unwrap(), cut);
        assert_eq!((p.w, p.h, p.px.len()), (283, 83, 283 * 83 * 4));
        // Red in the middle of the line (blue, green, red), paper in the corner.
        assert_eq!(&p.px[((41 * 283 + 140) * 4) as usize..][..3], &[46, 58, 206]);
        assert_eq!(&p.px[..3], &[236, 243, 246]);
    }
}
