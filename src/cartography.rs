//! Map studio: draw coasts, rivers and borders, and the drawing becomes your world's map, for its pins.
use crate::base::Within;
use crate::{app::*, gfx::*, pics::*, sounds::Sound, ui::*};
use serde::{Deserialize, Serialize};
use std::sync::mpsc;
use std::{fs, rc::Rc};
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Paint, Path, PathBuilder, Pixmap, Point, SpreadMode, Stroke,
    StrokeDash, Transform,
};

/// The drawing is made on a sheet this large, whatever the size it's painted at.
pub const SHEET: (f32, f32) = (1600.0, 900.0);
const KEPT: &str = "Files/World/Drawn map.json";
const MADE: &str = "Files/World/Drawn map.jpg";

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize, Default)]
pub enum Kind {
    #[default]
    Land,
    River,
    Border,
    /// A ridge: only the natural look raises it.
    Mountains,
    /// A blasted waste, closed like land: glassed ground, ash in the north and red in the south.
    Waste,
    /// Woods, closed like land.
    Forest,
    Road,
    /// One point is a town; a second, where the mouse was let go, makes it a city.
    Town,
}
impl Kind {
    /// The kinds that are drawn over either look, and kept in a list of their own.
    fn added(self) -> bool {
        matches!(self, Kind::Forest | Kind::Road | Kind::Town)
    }
}
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Line {
    pub kind: Kind,
    /// In the sheet's own units.
    pub points: Vec<(f32, f32)>,
}

/// Leaves out points that are too close together to matter.
fn thin(p: &[(f32, f32)], apart: f32) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = vec![];
    for &q in p {
        if out.last().is_none_or(|l| (l.0 - q.0).hypot(l.1 - q.1) >= apart) {
            out.push(q);
        }
    }
    out
}
/// What's kept of a drawing. A plain list is a drawing in the chart look.
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Kept {
    Plain(Vec<Line>),
    Styled {
        natural: bool,
        /// The land sits inside ice walls and storms, and is one region of a larger world.
        #[serde(default)]
        walled: bool,
        lines: Vec<Line>,
        /// The wastes are listed apart, so that a version from before them still reads the rest.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        scars: Vec<Line>,
        /// Woods, roads and towns, apart for the same reason.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        extras: Vec<Line>,
    },
}
/// A coast is never straight: each piece is broken up, the same way every time. closed: the last point joins the first.
pub fn roughen(p: &[(f32, f32)], by: f32, rounds: u32, closed: bool) -> Vec<(f32, f32)> {
    let mut l = p.to_vec();
    for round in 0..rounds {
        let amount = by / (1 << round) as f32;
        let mut next = Vec::with_capacity(l.len() * 2);
        for i in 0..l.len() {
            let (a, b) = (l[i], l[(i + 1) % l.len()]);
            next.push(a);
            if !closed && i + 1 == l.len() {
                break;
            }
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx.hypot(dy);
            if long > 4.0 {
                let h = crate::ui::id(("coast", (a.0 as i32, a.1 as i32), (b.0 as i32, b.1 as i32), round));
                let k = ((h % 2001) as f32 / 1000.0 - 1.0) * amount.min(long * 0.3);
                next.push(((a.0 + b.0) / 2.0 - dy / long * k, (a.1 + b.1) / 2.0 + dx / long * k));
            }
        }
        l = next;
    }
    l
}
/// A smooth line through the points.
pub fn path(p: &[(f32, f32)], closed: bool) -> Option<Path> {
    let n = p.len();
    if n < 2 {
        return None;
    }
    let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
    let mut b = PathBuilder::new();
    if closed {
        let s = mid(p[n - 1], p[0]);
        b.move_to(s.0, s.1);
        for i in 0..n {
            let m = mid(p[i], p[(i + 1) % n]);
            b.quad_to(p[i].0, p[i].1, m.0, m.1);
        }
        b.close();
    } else {
        b.move_to(p[0].0, p[0].1);
        for i in 1..n - 1 {
            let m = mid(p[i], p[i + 1]);
            b.quad_to(p[i].0, p[i].1, m.0, m.1);
        }
        b.line_to(p[n - 1].0, p[n - 1].1);
    }
    b.finish()
}
fn ink<'a>(c: (u8, u8, u8, u8)) -> Paint<'a> {
    let mut p = Paint { anti_alias: true, ..Default::default() };
    p.set_color_rgba8(c.0, c.1, c.2, c.3);
    p
}

fn inside(p: &[(f32, f32)], at: (f32, f32)) -> bool {
    let mut yes = false;
    for i in 0..p.len() {
        let (a, b) = (p[i], p[(i + 1) % p.len()]);
        if (a.1 > at.1) != (b.1 > at.1) && at.0 < (b.0 - a.0) * (at.1 - a.1) / (b.1 - a.1) + a.0 {
            yes = !yes;
        }
    }
    yes
}

/// Woods, roads and towns, over whichever look the land has.
fn extras(map: &mut Pixmap, lines: &[Line], at: Transform) {
    let round = |width: f32| Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    for l in lines.iter().filter(|l| l.kind == Kind::Forest && l.points.len() > 2) {
        let edge = roughen(&l.points, 12.0, 3, true);
        if let Some(c) = path(&edge, true) {
            map.fill_path(&c, &ink((34, 74, 44, 80)), FillRule::Winding, at, None);
        }
        let (mut low, mut high) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for p in &edge {
            (low, high) = ((low.0.min(p.0), low.1.min(p.1)), (high.0.max(p.0), high.1.max(p.1)));
        }
        // Trees on a loose grid, each moved a little, the same way every time.
        let mut y = low.1;
        let mut row = 0;
        while y < high.1 {
            let mut x = low.0 + if row % 2 == 0 { 0.0 } else { 8.0 };
            while x < high.0 {
                let h = crate::ui::id(("tree", (x as i32, y as i32)));
                let q = (x + (h % 7) as f32 - 3.0, y + (h / 7 % 7) as f32 - 3.0);
                if inside(&edge, q) {
                    let tall = 8.0 + (h / 49 % 4) as f32;
                    let mut b = PathBuilder::new();
                    b.move_to(q.0 - tall * 0.55, q.1 + tall * 0.45);
                    b.line_to(q.0, q.1 - tall * 0.65);
                    b.line_to(q.0 + tall * 0.55, q.1 + tall * 0.45);
                    b.close();
                    if let Some(t) = b.finish() {
                        map.fill_path(
                            &t,
                            &ink(if h % 3 == 0 { (52, 98, 58, 255) } else { (40, 82, 50, 255) }),
                            FillRule::Winding,
                            at,
                            None,
                        );
                        map.stroke_path(&t, &ink((22, 48, 32, 200)), &round(1.0), at, None);
                    }
                }
                x += 16.0;
            }
            y += 14.0;
            row += 1;
        }
    }
    for l in lines.iter().filter(|l| l.kind == Kind::Road) {
        if let Some(q) = path(&l.points, false) {
            map.stroke_path(&q, &ink((48, 34, 22, 170)), &round(5.0), at, None);
            let dashed = Stroke { dash: StrokeDash::new(vec![9.0, 7.0], 0.0), ..round(2.4) };
            map.stroke_path(&q, &ink((244, 224, 176, 255)), &dashed, at, None);
        }
    }
    for l in lines.iter().filter(|l| l.kind == Kind::Town && !l.points.is_empty()) {
        let (x, y) = l.points[0];
        let city = l.points.len() > 1;
        let ring = |r: f32| PathBuilder::from_circle(x, y, r);
        if let Some(c) = ring(if city { 15.0 } else { 9.0 }) {
            map.fill_path(&c, &ink((28, 20, 18, 235)), FillRule::Winding, at, None);
            map.stroke_path(&c, &ink((250, 238, 210, 255)), &round(if city { 3.2 } else { 2.4 }), at, None);
        }
        if let Some(c) = ring(if city { 6.0 } else { 3.0 }) {
            map.fill_path(&c, &ink((232, 92, 70, 255)), FillRule::Winding, at, None);
        }
        if city && let Some(c) = ring(22.0) {
            map.stroke_path(&c, &ink((250, 238, 210, 150)), &round(1.6), at, None);
        }
    }
}

/// The land of the map in the notes, if it's the one that was drawn here in the natural look: its colours, its heights, and whether it's walled.
/// (Any other map is only a picture.)
pub fn drawn_land(json: &std::path::Path, scale: f32) -> Option<(Px, Vec<u64>, bool)> {
    let Kept::Styled { natural: true, walled, lines, scars, .. } = serde_json::from_slice(&fs::read(json).ok()?).ok()? else { return None };
    let all: Vec<Line> = lines.into_iter().chain(scars).collect();
    let (px, fours) = crate::terrain::raise(&all, scale, walled)?;
    Some((px, fours, walled))
}
/// Where the drawing is kept, and the picture that's made of it.
pub const DRAWN: (&str, &str) = (KEPT, MADE);

/// The natural look, with what's drawn over it.
pub fn natural(lines: &[Line], scale: f32, walled: bool) -> Option<Px> {
    let mut px = crate::terrain::paint(lines, scale, walled)?;
    if lines.iter().any(|l| l.kind.added()) {
        let size = tiny_skia::IntSize::from_wh(px.w, px.h)?;
        px.px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        let mut map = Pixmap::from_vec(px.px, size)?;
        extras(&mut map, lines, Transform::from_scale(scale, scale));
        px.px = map.take();
        px.px.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
    }
    Some(px)
}

/// The map as a picture, `scale` times the sheet's size.
pub fn paint(lines: &[Line], scale: f32) -> Option<Px> {
    let (w, h) = ((SHEET.0 * scale) as u32, (SHEET.1 * scale) as u32);
    let mut map = Pixmap::new(w, h)?;
    let at = Transform::from_scale(scale, scale);
    let mut sea = Paint::default();
    sea.shader = LinearGradient::new(
        Point::from_xy(0.0, 0.0),
        Point::from_xy(w as f32, h as f32),
        vec![GradientStop::new(0.0, Color::from_rgba8(21, 58, 84, 255)), GradientStop::new(1.0, Color::from_rgba8(10, 33, 54, 255))],
        SpreadMode::Pad,
        Transform::identity(),
    )?;
    map.fill_rect(tiny_skia::Rect::from_xywh(0.0, 0.0, w as f32, h as f32)?, &sea, Transform::identity(), None);
    // Lines across the sea, as on a chart.
    let mut grid = PathBuilder::new();
    for i in 1..16 {
        grid.move_to(i as f32 * 100.0, 0.0);
        grid.line_to(i as f32 * 100.0, SHEET.1);
    }
    for i in 1..9 {
        grid.move_to(0.0, i as f32 * 100.0);
        grid.line_to(SHEET.0, i as f32 * 100.0);
    }
    map.stroke_path(&grid.finish()?, &ink((190, 225, 240, 18)), &Stroke { width: 1.0, ..Default::default() }, at, None);
    let round = |width: f32| Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    let coasts: Vec<Path> = lines
        .iter()
        .filter(|l| l.kind == Kind::Land && l.points.len() > 2)
        .filter_map(|l| path(&roughen(&l.points, 14.0, 3, true), true))
        .collect();
    // Shallow water round every coast, then the coast's edge, then the land itself, so that land that overlaps is one.
    for (width, shade) in [(46.0, 16), (26.0, 24), (12.0, 36)] {
        for c in &coasts {
            map.stroke_path(c, &ink((122, 205, 215, shade)), &round(width), at, None);
        }
    }
    for c in &coasts {
        map.stroke_path(c, &ink((232, 214, 160, 255)), &round(5.0), at, None);
    }
    for c in &coasts {
        map.fill_path(c, &ink((126, 146, 92, 255)), FillRule::Winding, at, None);
    }
    for l in lines.iter().filter(|l| l.kind == Kind::Waste && l.points.len() > 2) {
        if let Some(c) = path(&roughen(&l.points, 14.0, 3, true), true) {
            map.fill_path(&c, &ink((134, 100, 78, 235)), FillRule::Winding, at, None);
            map.stroke_path(&c, &ink((86, 58, 46, 255)), &round(2.4), at, None);
        }
    }
    for l in lines.iter().filter(|l| l.kind == Kind::River) {
        // A river gets wider on its way down.
        let p = &l.points;
        for i in 0..p.len().saturating_sub(1) {
            let k = i as f32 / p.len() as f32;
            let part = [p[i.saturating_sub(1)], p[i], p[i + 1]];
            if let Some(q) = path(&part, false) {
                map.stroke_path(&q, &ink((86, 160, 196, 255)), &round(1.6 + 4.4 * k), at, None);
            }
        }
    }
    // Mountains, as little peaks along their ridge.
    for l in lines.iter().filter(|l| l.kind == Kind::Mountains) {
        for p in thin(&roughen(&l.points, 10.0, 3, false), 22.0) {
            let mut b = PathBuilder::new();
            b.move_to(p.0 - 12.0, p.1 + 7.0);
            b.line_to(p.0, p.1 - 11.0);
            b.line_to(p.0 + 12.0, p.1 + 7.0);
            if let Some(q) = b.finish() {
                map.stroke_path(&q, &ink((86, 78, 58, 255)), &round(3.2), at, None);
            }
        }
    }
    for l in lines.iter().filter(|l| l.kind == Kind::Border) {
        if let Some(q) = path(&l.points, false) {
            let dashed = Stroke { dash: StrokeDash::new(vec![14.0, 9.0], 0.0), ..round(3.2) };
            map.stroke_path(&q, &ink((120, 44, 36, 230)), &dashed, at, None);
        }
    }
    extras(&mut map, lines, at);
    let mut px = map.take();
    for p in px.chunks_exact_mut(4) {
        p.swap(0, 2);
    }
    Some(Px { px, w, h })
}
/// Which line is under this point of the sheet: the last drawn one first.
fn under(lines: &[Line], at: (f32, f32)) -> Option<usize> {
    let near = |l: &Line| {
        let p = &l.points;
        let n = p.len();
        if l.kind == Kind::Town {
            return p.first().is_some_and(|q| (at.0 - q.0).hypot(at.1 - q.1) < 26.0);
        }
        (0..n.saturating_sub(if matches!(l.kind, Kind::Land | Kind::Waste | Kind::Forest) { 0 } else { 1 })).any(|i| {
            let (a, b) = (p[i], p[(i + 1) % n]);
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let t = (((at.0 - a.0) * dx + (at.1 - a.1) * dy) / (dx * dx + dy * dy).max(1.0)).clamp(0.0, 1.0);
            (at.0 - a.0 - t * dx).hypot(at.1 - a.1 - t * dy) < 18.0
        })
    };
    // Woods and wastes lie on top of the land, so they're taken before the land under them.
    let within = |kind: Kind| lines.iter().rposition(|l| l.kind == kind && inside(&l.points, at));
    lines.iter().rposition(near).or_else(|| within(Kind::Forest)).or_else(|| within(Kind::Waste)).or_else(|| within(Kind::Land))
}

const TOOLS: [(&str, &str); 9] = [
    ("map", "Land"),
    ("waves", "River"),
    ("map-pinned", "Border"),
    ("mountain", "Mountains"),
    ("target", "Scar"),
    ("trees", "Forest"),
    ("route", "Road"),
    ("castle", "Town"),
    ("eraser", "Erase"),
];
const KINDS: [Kind; 8] = [Kind::Land, Kind::River, Kind::Border, Kind::Mountains, Kind::Waste, Kind::Forest, Kind::Road, Kind::Town];

#[derive(Default)]
pub struct Studio {
    lines: Vec<Line>,
    begun: bool,
    tool: usize,
    drawing: Option<Vec<(f32, f32)>>,
    shown: Option<Rc<Pic>>,
    stale: bool,
    /// The map being painted on the side, so drawing never waits for it.
    painting: Option<mpsc::Receiver<Option<Px>>>,
    /// Strokes not in the picture yet, with their tool, and how many of them the painting under way has.
    pending: Vec<(usize, Vec<(f32, f32)>)>,
    in_painting: usize,
    sheet: R,
    /// What was taken away, to bring back.
    undone: Vec<Vec<Line>>,
    /// What was undone, to do again.
    redone: Vec<Vec<Line>>,
    changed_since: bool,
    /// Painted as a planet, with climates, and not as a chart.
    natural: bool,
    /// Natural look only: a region walled in by ice and storms, and not a whole planet.
    walled: bool,
    /// It's being painted to become the world's map.
    saving: bool,
}
fn picture_of(lines: &[Line], natural_look: bool, walled: bool, scale: f32) -> Option<Px> {
    if natural_look { natural(lines, scale, walled) } else { paint(lines, scale) }
}

impl Studio {
    fn keep(&self, a: &mut App) {
        let full = a.v.full(KEPT);
        let (scars, lines): (Vec<Line>, Vec<Line>) = self.lines.iter().cloned().partition(|l| l.kind == Kind::Waste);
        let (extras, lines): (Vec<Line>, Vec<Line>) = lines.into_iter().partition(|l| l.kind.added());
        let kept = if self.natural || self.walled || !scars.is_empty() || !extras.is_empty() {
            Kept::Styled { natural: self.natural, walled: self.walled, lines, scars, extras }
        } else {
            Kept::Plain(lines)
        };
        let done = serde_json::to_vec(&kept).map_err(std::io::Error::other).and_then(|b| {
            fs::create_dir_all(full.parent().unwrap_or(&full))?;
            let part = full.with_extension("part");
            fs::write(&part, b)?;
            fs::rename(part, &full)
        });
        if let Err(e) = done {
            a.toasts.problem(format!("The drawing couldn't be saved: {e}"));
        }
    }
    fn change(&mut self, a: &mut App, work: impl FnOnce(&mut Vec<Line>)) {
        self.undone.push(self.lines.clone());
        if self.undone.len() > 60 {
            self.undone.remove(0);
        }
        work(&mut self.lines);
        self.redone.clear();
        (self.stale, self.changed_since) = (true, true);
        self.keep(a);
    }
    fn undo(&mut self, a: &mut App) {
        self.pending.clear();
        self.in_painting = 0;
        match self.undone.pop() {
            Some(l) => {
                self.redone.push(std::mem::replace(&mut self.lines, l));
                (self.stale, self.changed_since) = (true, true);
                self.keep(a);
                a.sound(Sound::Untick);
            }
            None => a.sound(Sound::End),
        }
    }
    fn redo(&mut self, a: &mut App) {
        self.pending.clear();
        self.in_painting = 0;
        match self.redone.pop() {
            Some(l) => {
                self.undone.push(std::mem::replace(&mut self.lines, l));
                (self.stale, self.changed_since) = (true, true);
                self.keep(a);
                a.sound(Sound::Tick);
            }
            None => a.sound(Sound::End),
        }
    }
    fn tool(&mut self, a: &mut App, n: usize) {
        self.tool = n.min(TOOLS.len() - 1);
        a.sound(Sound::Tick);
    }
    fn picture(&self, scale: f32) -> Option<Px> {
        picture_of(&self.lines, self.natural, self.walled, scale)
    }
    /// Takes in a finished painting and starts the next, if the drawing has changed since. The last picture stays meanwhile.
    fn repaint(&mut self, a: &mut App) {
        if let Some(job) = &self.painting {
            match job.try_recv() {
                Ok(p) => {
                    self.shown = p.and_then(|p| at_once(&a.g, &p));
                    self.painting = None;
                    self.pending.drain(..self.in_painting.min(self.pending.len()));
                }
                Err(mpsc::TryRecvError::Disconnected) => self.painting = None,
                Err(mpsc::TryRecvError::Empty) => return,
            }
        }
        if !std::mem::take(&mut self.stale) {
            return;
        }
        // The natural look takes more work, so it's shown a little smaller while you draw.
        let scale = if self.natural { 0.75 } else { 1.0 };
        if a.testing {
            self.pending.clear();
            // (A test's pictures show the drawing as it is.)
            self.shown = self.picture(scale).and_then(|p| at_once(&a.g, &p));
            return;
        }
        let (lines, natural_, walled, wake) = (self.lines.clone(), self.natural, self.walled, a.wake.clone());
        let (send, job) = mpsc::channel();
        self.painting = Some(job);
        self.in_painting = self.pending.len();
        std::thread::spawn(move || {
            let p = if natural_ { natural(&lines, scale, walled) } else { paint(&lines, scale) };
            let _ = send.send(p);
            wake();
        });
    }
    fn walls(&mut self, a: &mut App) {
        (self.walled, self.stale, self.changed_since) = (!self.walled, true, true);
        self.keep(a);
        a.sound(Sound::Tick);
    }
    fn look(&mut self, a: &mut App) {
        (self.natural, self.stale, self.changed_since) = (!self.natural, true, true);
        self.keep(a);
        a.sound(Sound::Tick);
    }
    fn use_it(&mut self, a: &mut App) {
        if self.lines.is_empty() {
            a.sound(Sound::End);
            return a.toasts.with("map", "Draw some land first: hold the button down and draw its coast.", Act::None);
        }
        if std::mem::replace(&mut self.saving, !a.testing) {
            return;
        }
        // (At this size it takes a second or two.)
        let (lines, natural, walled) = (self.lines.clone(), self.natural, self.walled);
        a.in_background(move || {
            let bytes = picture_of(&lines, natural, walled, 2.0).and_then(|p| jpeg(&p, 0.93));
            Box::new(move |a: &mut App| {
                a.with_view::<Studio, _>(|v, _| v.saving = false);
                let Some(bytes) = bytes else {
                    return a.toasts.problem("The map couldn't be painted.");
                };
                let Some(file) = a.put_in(&bytes, "Drawn map.jpg", "World") else {
                    return a.toasts.problem("The map couldn't be saved. Is there room on the drive?");
                };
                a.v.refresh();
                if a.set_map(&file) {
                    a.s.add("drew map");
                    a.sound(Sound::Saved);
                    a.toasts.with("map", "That's your world's map now.", act(|a| a.open_map(None)));
                }
            })
        });
    }
}

impl App {
    pub fn open_cartography(&mut self) {
        self.s.add("map studio");
        self.open(Studio::default());
    }
}

impl View for Studio {
    fn name(&self) -> &'static str {
        "cartography"
    }
    fn state(&self) -> String {
        let n = |k: Kind| self.lines.iter().filter(|l| l.kind == k).count();
        let mut said = format!("{} land, {} rivers, {} borders, {}", n(Kind::Land), n(Kind::River), n(Kind::Border), TOOLS[self.tool].1);
        if n(Kind::Waste) > 0 {
            said += &format!(", {} scars", n(Kind::Waste));
        }
        if self.walled {
            said += ", walled";
        }
        said
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Back, "Done")]
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            (self.natural, self.walled, self.lines) = match fs::read(a.v.full(KEPT)).ok().and_then(|b| serde_json::from_slice(&b).ok()) {
                Some(Kept::Styled { natural, walled, mut lines, scars, extras }) => {
                    lines.extend(scars);
                    lines.extend(extras);
                    (natural, walled, lines)
                }
                Some(Kept::Plain(lines)) => (false, false, lines),
                None => (false, false, vec![]),
            };
            self.stale = true;
        }
        self.repaint(a);
        let mut head = vec![
            (
                Some("undo-2"),
                "Undo".into(),
                act(|a| {
                    a.with_view::<Studio, _>(|s, a| s.undo(a));
                }),
            ),
            (
                Some("redo-2"),
                "Redo".into(),
                act(|a| {
                    a.with_view::<Studio, _>(|s, a| s.redo(a));
                }),
            ),
            (
                Some("globe"),
                if self.natural { "Look: Natural" } else { "Look: Chart" }.into(),
                act(|a| {
                    a.with_view::<Studio, _>(|s, a| s.look(a));
                }),
            ),
            (
                Some("check"),
                "Use as my map".into(),
                act(|a| {
                    a.with_view::<Studio, _>(|s, a| s.use_it(a));
                }),
            ),
        ];
        if self.natural {
            head.insert(
                3,
                (
                    Some("wind"),
                    if self.walled { "Edge: Storms" } else { "Edge: Open" }.into(),
                    act(|a| {
                        a.with_view::<Studio, _>(|s, a| s.walls(a));
                    }),
                ),
            );
        }
        let y = a.page_head("Map studio", "", head);
        a.ui.row = 3;
        let mut x = edge;
        for (i, (icon, name)) in TOOLS.iter().enumerate() {
            let on = self.tool == i;
            let b = a.pill(id(("map tool", i)), (x, y), name, Some(icon), 0.0, on, Act::Tell(i as u32));
            if on {
                a.g.frame(b.grow(3.0 * u), b.h / 2.0 + 3.0 * u, 2.0 * u, accent(1.0));
            }
            x = b.right() + 10.0 * u;
        }
        let top = y + a.m(38.0, 56.0) + 16.0 * u;
        let room = r(edge, top, w - edge * 2.0, h - top - 56.0 * u);
        let s = (room.w / SHEET.0).min(room.h / SHEET.1);
        self.sheet = r(room.x + (room.w - SHEET.0 * s) / 2.0, room.y, SHEET.0 * s, SHEET.1 * s);
        a.g.shadow(self.sheet, 26.0 * u, 0.5);
        if let Some(p) = &self.shown {
            a.g.whole(p, self.sheet, 1.0, (0.5, 0.5));
        }
        if self.shown.is_none() {
            a.g.text("Painting…", self.sheet.x, self.sheet.cy() - 10.0 * u, font(a.m(14.0, 18.0)).centre(), self.sheet.w, QUIET);
        }
        let strokes = self.pending.iter().map(|p| (p.0, &p.1)).chain(self.drawing.iter().map(|d| (self.tool, d)));
        for (tool, d) in strokes {
            let c = [
                white(0.95),
                [0.45, 0.75, 0.95, 1.0],
                [0.85, 0.35, 0.3, 1.0],
                [0.78, 0.62, 0.45, 1.0],
                [0.9, 0.5, 0.32, 1.0],
                [0.45, 0.8, 0.45, 1.0],
                [0.95, 0.87, 0.68, 1.0],
                [0.91, 0.36, 0.27, 1.0],
            ][tool.min(7)];
            for p in d.windows(2) {
                a.g.line(
                    self.sheet.x + p[0].0 * s,
                    self.sheet.y + p[0].1 * s,
                    self.sheet.x + p[1].0 * s,
                    self.sheet.y + p[1].1 * s,
                    2.5 * u,
                    c,
                );
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.tool(a, n as usize);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let sh = self.sheet;
        let at = |x: f32, y: f32| {
            let s = (sh.w / SHEET.0).max(0.001);
            (((x - sh.x) / s).within(0.0, SHEET.0), ((y - sh.y) / s).within(0.0, SHEET.1))
        };
        match m {
            Mouse::Down(x, y) if x >= sh.x && x <= sh.right() && y >= sh.y && y <= sh.bottom() => {
                if self.tool == TOOLS.len() - 1 {
                    match under(&self.lines, at(x, y)) {
                        Some(i) => {
                            self.change(a, |l| {
                                l.remove(i);
                            });
                            a.sound(Sound::Untick);
                        }
                        None => a.sound(Sound::End),
                    }
                } else {
                    self.drawing = Some(vec![at(x, y)]);
                }
                true
            }
            Mouse::Move(x, y) => {
                let Some(d) = &mut self.drawing else { return false };
                d.push(at(x, y));
                true
            }
            Mouse::Up(..) => {
                let Some(d) = self.drawing.take() else { return false };
                let kind = KINDS[self.tool.min(KINDS.len() - 1)];
                let points = thin(&d, if kind == Kind::Land { 22.0 } else { 14.0 });
                if kind == Kind::Town {
                    let (from, to) = (d[0], d[d.len() - 1]);
                    let points = if (to.0 - from.0).hypot(to.1 - from.1) > 40.0 { vec![from, to] } else { vec![from] };
                    self.change(a, |l| l.push(Line { kind, points }));
                    self.pending.push((self.tool, d));
                    a.sound(Sound::Tick);
                } else if points.len() >= if matches!(kind, Kind::Land | Kind::Waste | Kind::Forest) { 3 } else { 2 } {
                    self.change(a, |l| l.push(Line { kind, points }));
                    self.pending.push((self.tool, d));
                    a.sound(Sound::Tick);
                }
                true
            }
            _ => false,
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        match p.key {
            Key::Char('z') if p.ctrl => self.undo(a),
            Key::Char('y') if p.ctrl => self.redo(a),
            // The line you're drawing keeps its tool.
            Key::Char('1'..='9') if p.plain() && self.drawing.is_some() => {}
            Key::Char(c @ '1'..='9') if p.plain() => self.tool(a, c as usize - '1' as usize),
            _ => return false,
        }
        true
    }
    fn back(&mut self, a: &mut App) -> bool {
        // What you drew is kept either way. The map only changes when you say so.
        if std::mem::take(&mut self.changed_since) {
            a.toasts.with("map", "Your drawing is kept. “Use as my map” puts it on the map.", Act::None);
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paints_land_on_the_sea_and_finds_what_you_point_at() {
        let land = Line { kind: Kind::Land, points: vec![(400.0, 200.0), (900.0, 220.0), (860.0, 600.0), (420.0, 580.0)] };
        let river = Line { kind: Kind::River, points: vec![(600.0, 250.0), (650.0, 400.0), (640.0, 570.0)] };
        let p = paint(&[land.clone(), river.clone()], 0.5).unwrap();
        assert_eq!((p.w, p.h), (800, 450));
        let at = |x: u32, y: u32| p.px[((y * p.w + x) * 4) as usize..][..3].to_vec();
        // Blue, green, red: the middle of the land is green, the corner of the sheet is sea.
        assert_eq!(at(250, 200), vec![92, 146, 126]);
        assert!(at(5, 5)[0] > at(5, 5)[2]);
        let lines = [land, river];
        assert_eq!(under(&lines, (650.0, 400.0)), Some(1));
        assert_eq!(under(&lines, (500.0, 400.0)), Some(0));
        assert_eq!(under(&lines, (100.0, 100.0)), None);
        assert_eq!(thin(&[(0.0, 0.0), (1.0, 0.0), (30.0, 0.0)], 10.0).len(), 2);
    }
}
