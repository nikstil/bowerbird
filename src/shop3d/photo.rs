//! Measuring from a photo, and matching a camera to it for Blender.
use super::check::{Told, run};
use crate::{
    app::*, blender, boxes::Form, design::read_for, gfx::*, mockup::Art, pages::*, paintshop, pics::at_once, sounds::Sound, ui::*,
};
use std::{
    rc::Rc,
    sync::{Arc, Mutex},
};

const CHOOSE: u32 = 1;
const BACK: u32 = 2;
const CLEAR: u32 = 3;
const SIZE: u32 = 4;
const BLEND: u32 = 5;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Measure,
    Camera,
}
/// Solves `a · x = b` for 8 unknowns.
fn solve(mut m: [[f64; 9]; 8]) -> Option<[f64; 8]> {
    for c in 0..8 {
        let p = (c..8).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if m[p][c].abs() < 1e-10 {
            return None;
        }
        m.swap(c, p);
        for r in 0..8 {
            if r != c {
                let k = m[r][c] / m[c][c];
                for j in c..9 {
                    m[r][j] -= k * m[c][j];
                }
            }
        }
    }
    Some(std::array::from_fn(|i| m[i][8] / m[i][i]))
}
/// The way from points in the photo to metres on the flat thing whose corners these are (top left, then clockwise).
pub fn to_plane(corners: &[(f32, f32); 4], w: f32, h: f32) -> Option<[f64; 8]> {
    let goal = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
    let mut m = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let (x, y) = (corners[i].0 as f64, corners[i].1 as f64);
        let (u, v) = (goal[i].0 as f64, goal[i].1 as f64);
        m[i * 2] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        m[i * 2 + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }
    solve(m)
}
pub fn on_plane(h: &[f64; 8], p: (f32, f32)) -> (f64, f64) {
    let (x, y) = (p.0 as f64, p.1 as f64);
    let d = h[6] * x + h[7] * y + 1.0;
    ((h[0] * x + h[1] * y + h[2]) / d, (h[3] * x + h[4] * y + h[5]) / d)
}
fn meet(a: [(f32, f32); 2], b: [(f32, f32); 2]) -> Option<(f64, f64)> {
    let line = |p: [(f32, f32); 2]| {
        let (x1, y1, x2, y2) = (p[0].0 as f64, p[0].1 as f64, p[1].0 as f64, p[1].1 as f64);
        (y1 - y2, x2 - x1, x1 * y2 - x2 * y1)
    };
    let (l, m) = (line(a), line(b));
    let w = l.0 * m.1 - l.1 * m.0;
    let (x, y) = (l.1 * m.2 - l.2 * m.1, l.2 * m.0 - l.0 * m.2);
    (w.abs() > 1e-6 * (x.abs() + y.abs()).max(1.0)).then(|| (x / w, y / w))
}
/// A camera that sees the photo: its lens in mm on a 36 mm wide sensor, and how it's turned (Blender's axes, row by row).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub lens: f64,
    pub turn: [f64; 9],
}
/// From eight points: two lines along one wall direction, then two along the other.
pub fn camera(points: &[(f32, f32)], w: f32, h: f32) -> Result<Camera, &'static str> {
    let l = |i: usize| [points[i], points[i + 1]];
    let a = meet(l(0), l(2)).ok_or("The first two lines never meet. Draw them along walls that go away from you.")?;
    let b = meet(l(4), l(6)).ok_or("The last two lines never meet. Draw them along walls that go away from you.")?;
    let (cx, cy) = (w as f64 / 2.0, h as f64 / 2.0);
    let (a, b) = ((a.0 - cx, a.1 - cy), (b.0 - cx, b.1 - cy));
    let f2 = -(a.0 * b.0 + a.1 * b.1);
    if f2 <= 1.0 {
        return Err("Those lines don't make a room. The two pairs should go in two directions at right angles.");
    }
    let f = f2.sqrt();
    let unit = |v: [f64; 3]| {
        let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / n, v[1] / n, v[2] / n]
    };
    let mut x = unit([a.0, a.1, f]);
    if x[0] < 0.0 {
        x = [-x[0], -x[1], -x[2]];
    }
    let y = unit([b.0, b.1, f]);
    let d = x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
    let mut y = unit([y[0] - d * x[0], y[1] - d * x[1], y[2] - d * x[2]]);
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    // Up in the world is up in the photo.
    if cross(x, y)[1] > 0.0 {
        y = [-y[0], -y[1], -y[2]];
    }
    let z = cross(x, y);
    Ok(Camera { lens: f * 36.0 / w as f64, turn: [x[0], -x[1], -x[2], y[0], -y[1], -y[2], z[0], -z[1], -z[2]] })
}
pub struct PhotoPage {
    job: Job,
    file: Option<String>,
    art: Option<Rc<Art>>,
    pic: Option<Rc<Pic>>,
    /// In the photo's own points.
    points: Vec<(f32, f32)>,
    size: (f32, f32),
    shown: R,
    told: Arc<Mutex<Told>>,
    making: Option<std::path::PathBuf>,
    body: Body,
}
impl PhotoPage {
    pub fn new(job: Job) -> PhotoPage {
        PhotoPage {
            job,
            file: None,
            art: None,
            pic: None,
            points: vec![],
            size: (0.9, 2.1),
            shown: R::default(),
            told: Default::default(),
            making: None,
            body: Default::default(),
        }
    }
    fn load(&mut self, a: &mut App, path: &str) {
        read_for(a, self, path, 2400, Self::got);
    }
    fn got(&mut self, a: &mut App, path: String, art: Option<Art>) {
        let Some(art) = art else { return a.toasts.problem("That file can't be read as a picture.") };
        self.pic = at_once(&a.g, &paintshop::pixels_of(&art));
        self.art = Some(Rc::new(art));
        self.file = Some(path.to_string());
        self.points.clear();
    }
    fn next(&self) -> String {
        let n = self.points.len();
        match self.job {
            Job::Measure if n < 4 => format!(
                "Press the {} corner of something you know the size of.",
                ["top left", "top right", "bottom right", "bottom left"][n]
            ),
            Job::Measure => "Now press two points on the same flat surface to measure between them.".into(),
            Job::Camera if n < 8 => {
                let which = if n < 4 { "along one wall" } else { "along the other wall direction" };
                let line = if n % 4 < 2 { "first" } else { "second" };
                format!("Line {which}: press the {} end of the {line} one.", if n % 2 == 0 { "near" } else { "far" })
            }
            Job::Camera => match self.camera() {
                Ok(c) => format!("A {:.0} mm lens. Press “Make a .blend” for a camera that matches.", c.lens),
                Err(e) => e.to_string(),
            },
        }
    }
    fn camera(&self) -> Result<Camera, &'static str> {
        let art = self.art.as_ref().ok_or("Choose a photo first.")?;
        if self.points.len() < 8 {
            return Err("Draw four lines first.");
        }
        camera(&self.points, art.w as f32, art.h as f32)
    }
    /// What you've measured, in metres.
    fn lengths(&self) -> Vec<f64> {
        if self.job != Job::Measure || self.points.len() < 4 {
            return vec![];
        }
        let c: [(f32, f32); 4] = std::array::from_fn(|i| self.points[i]);
        let Some(h) = to_plane(&c, self.size.0, self.size.1) else { return vec![] };
        self.points[4..]
            .chunks_exact(2)
            .map(|p| {
                let (a, b) = (on_plane(&h, p[0]), on_plane(&h, p[1]));
                ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt()
            })
            .collect()
    }
    fn make(&mut self, a: &mut App) {
        let cam = match self.camera() {
            Ok(c) => c,
            Err(e) => return a.toasts.problem(e),
        };
        let (Some(file), Some(art)) = (self.file.clone(), self.art.clone()) else { return };
        let Some(exe) = blender::find() else { return a.toasts.problem("Blender isn't installed here.") };
        let dir = a.data.join("blendcheck");
        let script = dir.join("camera.py");
        let photo = dir.join("photo.png");
        let Some(png) = crate::pics::png(&paintshop::pixels_of(&art)) else { return a.toasts.problem("The photo couldn't be written.") };
        if let Err(e) = std::fs::create_dir_all(&dir)
            .and_then(|_| std::fs::write(&script, include_str!("camera.py")))
            .and_then(|_| std::fs::write(&photo, png))
        {
            return a.toasts.problem(format!("A folder for it couldn't be made: {e}"));
        }
        let folder = a.v.full("Files/Cameras");
        if let Err(e) = std::fs::create_dir_all(&folder) {
            return a.toasts.problem(format!("A folder for it couldn't be made: {e}"));
        }
        let out = blender::free_name(&folder, &format!("{} camera", paintshop::name_of(&file)), "blend");
        let mut args = vec![out.to_string_lossy().into_owned(), photo.to_string_lossy().into_owned(), format!("{}", cam.lens)];
        args.extend(cam.turn.iter().map(|v| v.to_string()));
        args.extend([art.w.to_string(), art.h.to_string()]);
        self.told = Default::default();
        self.making = Some(out);
        let (told, wake) = (self.told.clone(), a.wake.clone());
        let job = move || run(exe, None, script, args, told, wake);
        if a.testing {
            job();
        } else {
            std::thread::spawn(job);
        }
        a.toasts.plain("Blender is making your camera.");
    }
    fn ask_size(&self, a: &mut App) {
        let (w, h) = self.size;
        a.open(
            Form::new("known size", "How big is it?", "Use it")
                .icon("ruler")
                .fill("Width in metres", &w.to_string(), 1)
                .fill("Height in metres", &h.to_string(), 1)
                .save(|a, f| {
                    let read = |t: &str| t.trim().replace(',', ".").parse::<f32>().ok().filter(|v| *v > 0.0);
                    let (Some(w), Some(h)) = (read(f.text(0)), read(f.text(1))) else {
                        return Err("Write both as numbers, such as 0.9.".into());
                    };
                    a.with_view::<PhotoPage, _>(|v, _| v.size = (w, h));
                    Ok(())
                }),
        );
    }
}
impl View for PhotoPage {
    fn name(&self) -> &'static str {
        match self.job {
            Job::Measure => "measure",
            Job::Camera => "camera",
        }
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        let l: Vec<String> = self.lengths().iter().map(|v| format!("{v:.2}")).collect();
        format!("{} points; {}; {}", self.points.len(), l.join(" "), self.next())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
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
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let s = self.shown;
        let Mouse::Down(x, y) = m else { return false };
        let Some(art) = &self.art else { return false };
        if x < s.x || x > s.right() || y < s.y || y > s.bottom() || a.ui.under(x, y).is_some() {
            return false;
        }
        if self.job == Job::Camera && self.points.len() >= 8 {
            return true;
        }
        let k = art.w as f32 / s.w;
        self.points.push(((x - s.x) * k, (y - s.y) * k));
        a.sound(Sound::Tick);
        true
    }
    fn draw(&mut self, a: &mut App) {
        let told_end = self.told.lock().unwrap_or_else(|e| e.into_inner()).end.take();
        if let (Some(end), Some(out)) = (told_end, self.making.take()) {
            if end.is_ok() && out.is_file() {
                a.sound(Sound::Saved);
                a.toasts.with("box", "Your matched camera is ready. Press to show it.", act(move |a| a.os.reveal(&out)));
            } else {
                a.toasts.problem("Blender couldn't make the camera.");
            }
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("image-plus"), "Choose a photo".to_string(), Act::Tell(CHOOSE))];
        if !self.points.is_empty() {
            buttons.push((Some("arrow-left"), "Undo".to_string(), Act::Tell(BACK)));
            buttons.push((Some("trash-2"), "Start over".to_string(), Act::Tell(CLEAR)));
        }
        if self.job == Job::Measure && self.art.is_some() {
            buttons.push((Some("ruler"), format!("{} × {} m", self.size.0, self.size.1), Act::Tell(SIZE)));
        }
        if self.job == Job::Camera && self.points.len() >= 8 {
            buttons.push((Some("box"), "Make a .blend".to_string(), Act::Tell(BLEND)));
        }
        let (title, about) = match self.job {
            Job::Measure => {
                ("Measure from a photo", "Mark one thing you know, such as a door, and measure anything else on the same flat surface.")
            }
            Job::Camera => ("Photo to camera", "Draw along the walls of a photo and get a Blender camera that matches it."),
        };
        let name = self.file.as_deref().map(paintshop::name_of).unwrap_or_default();
        let mut y = a.page_head(title, &name, buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        let (Some(art), Some(pic)) = (&self.art, &self.pic) else {
            a.g.text(about, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        };
        a.g.text(&self.next(), edge, y, font(a.m(14.0, 18.0)).weight(700), wide, accent(1.0));
        y += a.m(30.0, 40.0);
        let room = (h - y - 70.0 * u).max(100.0);
        let k = (wide / art.w as f32).min(room / art.h as f32);
        self.shown = r(edge + (wide - art.w as f32 * k) / 2.0, y, art.w as f32 * k, art.h as f32 * k);
        a.g.image(pic, self.shown, 6.0 * u, 1.0, (0.5, 0.5));
        let s = self.shown;
        let at = |p: (f32, f32)| (s.x + p.0 * k, s.y + p.1 * k);
        let line = |a: &mut App, p: (f32, f32), q: (f32, f32), c: Colour| {
            let (p, q) = (at(p), at(q));
            a.g.line(p.0, p.1, q.0, q.1, 5.0 * u, night(0.6));
            a.g.line(p.0, p.1, q.0, q.1, 2.4 * u, c);
        };
        match self.job {
            Job::Measure => {
                let n = self.points.len().min(4);
                for i in 0..n {
                    if i + 1 < n || n == 4 {
                        line(a, self.points[i], self.points[(i + 1) % 4], rgba(255, 196, 60, 1.0));
                    }
                }
                let lengths = self.lengths();
                for (i, p) in self.points.get(4..).unwrap_or_default().chunks(2).enumerate() {
                    if let [p, q] = p {
                        line(a, *p, *q, accent(1.0));
                        let mid = at(((p.0 + q.0) / 2.0, (p.1 + q.1) / 2.0));
                        let said = lengths.get(i).map_or_else(String::new, |v| format!("{v:.2} m"));
                        let word = a.g.words(&said, font(a.m(15.0, 20.0)).bold(), 300.0);
                        a.g.block(
                            r(mid.0 - word.w / 2.0 - 8.0 * u, mid.1 - word.h / 2.0 - 4.0 * u, word.w + 16.0 * u, word.h + 8.0 * u),
                            8.0 * u,
                            night(0.8),
                        );
                        a.g.say(&word, mid.0 - word.w / 2.0, mid.1 - word.h / 2.0, white(0.98));
                    }
                }
            }
            Job::Camera => {
                for (i, p) in self.points.chunks(2).enumerate() {
                    if let [p, q] = p {
                        line(a, *p, *q, if i < 2 { rgba(255, 96, 90, 1.0) } else { rgba(80, 210, 120, 1.0) });
                    }
                }
            }
        }
        for &p in &self.points {
            let p = at(p);
            a.g.dot(p.0, p.1, 5.0 * u, white(0.98));
            a.g.ring(p.0, p.1, 6.0 * u, 1.5 * u, night(0.8));
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CHOOSE => {
                if let Some(f) = a.os.choose("Choose a photo", false, &[paintshop::PICTURES], false, None).into_iter().next() {
                    self.load(a, &f);
                }
            }
            BACK => {
                self.points.pop();
                a.sound(Sound::Tick);
            }
            CLEAR => {
                self.points.clear();
                a.sound(Sound::Tick);
            }
            SIZE => self.ask_size(a),
            BLEND => self.make(a),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_slanted_door_measures_right() {
        // A 2 × 1 rectangle seen at a slant: its corners, then its middle line.
        let c = [(100.0, 100.0), (300.0, 130.0), (300.0, 230.0), (100.0, 260.0)];
        let h = to_plane(&c, 2.0, 1.0).unwrap();
        let (x, y) = on_plane(&h, (300.0, 130.0));
        assert!((x - 2.0).abs() < 1e-6 && y.abs() < 1e-6);
        assert!(to_plane(&[(0.0, 0.0); 4], 1.0, 1.0).is_none());
    }
    #[test]
    fn a_camera_looking_into_a_corner_is_found() {
        // Points of a box corner seen by a camera of focal length 800 on an 1000 × 800 photo, turned 30° and tipped a little.
        let (s, c) = (30f64.to_radians().sin(), 30f64.to_radians().cos());
        let project = |p: [f64; 3]| {
            // world: x right, y away, z up; camera turned about z by 30°, at height 1.6
            let (x, y, z) = (p[0], p[1], p[2] - 1.6);
            let (x, y) = (c * x - s * y, s * x + c * y);
            let depth = y + 6.0;
            ((500.0 + 800.0 * x / depth) as f32, (400.0 - 800.0 * z / depth) as f32)
        };
        let points = [
            project([0.0, 0.0, 0.0]),
            project([3.0, 0.0, 0.0]),
            project([0.0, 0.0, 2.0]),
            project([3.0, 0.0, 2.0]),
            project([0.0, 0.0, 0.0]),
            project([0.0, 3.0, 0.0]),
            project([0.0, 0.0, 2.0]),
            project([0.0, 3.0, 2.0]),
        ];
        let cam = camera(&points, 1000.0, 800.0).unwrap();
        assert!((cam.lens - 800.0 * 36.0 / 1000.0).abs() < 0.3, "{}", cam.lens);
        // The camera's up stays up.
        assert!(cam.turn[7] > 0.9, "{:?}", cam.turn);
        assert!(
            camera(&[(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0)], 10.0, 10.0).is_err()
        );
    }
}
