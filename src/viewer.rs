//! Pictures across the whole screen, choosing which part of one shows, and a sheet of text to read.
use crate::base::Within;
use crate::{app::*, boxes::Options, colours, eyes::*, gfx::*, pics::*, sounds::Sound, ui::*, vault::*};
use std::{path::Path, rc::Rc, sync::mpsc};

const DARK: Look = Look { blur: 1.0, dim: 0.74, shade: 0.0, banner: 0.0, scroll: 0.0, near: 0.05 };
/// The tools below a picture, with the number keys 1 to 8.
const TOOLS: [Tool; 8] = [Tool::Mirror, Tool::Grey, Tool::Squint, Tool::Sight, Tool::Grid, Tool::Pick, Tool::Read, Tool::Top];
const TOOL: u32 = 100;
/// What the words you try on a picture say.
const SAMPLE: [&str; 2] = ["Can you read this?", "And these smaller words as well?"];

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Look,
    /// Picking a colour, at a spot on the screen.
    Pick(f32, f32),
    /// Trying words on it. The middle of them, as a part of the picture.
    Read(f32, f32),
}
/// A picture's own pixels, to read colours from.
struct Pixels {
    at: usize,
    px: Px,
    pic: Rc<Pic>,
}
pub struct Viewer {
    list: Vec<String>,
    at: usize,
    zoom: f32,
    z: f32,
    pan: (f32, f32),
    p: (f32, f32),
    pull: Option<(f32, f32, f32, f32)>,
    came: f64,
    from: i32,
    old: Option<(Src, i32, f64)>,
    size: (f32, f32),
    moved: bool,
    gliders: (Glider, Glider, Glider),
    /// What's said about the picture that was last shown: its name, and facts about it.
    said: Option<(usize, String, String)>,
    eye: Eye,
    mode: Mode,
    /// The tool the keys are on.
    tool: Option<usize>,
    /// When the mouse moved last.
    stirred: f64,
    mouse: (f32, f32),
    pixels: Option<Pixels>,
    door: Option<(usize, mpsc::Receiver<Option<Px>>)>,
    /// Where all of the picture is on the screen.
    whole: R,
    /// The box of the words you try, to drag it.
    words: R,
    /// The last answer about them, for the place it's about.
    read: Option<((i32, i32, i32), Readable)>,
}
impl Viewer {
    pub fn new(list: Vec<String>, at: usize, t: f64) -> Viewer {
        Viewer {
            list,
            at,
            zoom: 1.0,
            z: 1.0,
            pan: (0.0, 0.0),
            p: (0.0, 0.0),
            pull: None,
            came: t,
            from: 0,
            old: None,
            size: (1.0, 1.0),
            moved: false,
            gliders: Default::default(),
            said: None,
            eye: Eye::default(),
            mode: Mode::Look,
            tool: None,
            stirred: t,
            mouse: (0.0, 0.0),
            pixels: None,
            door: None,
            whole: R::default(),
            words: R::default(),
            read: None,
        }
    }
    fn src_of(&self, a: &App, i: usize) -> Src {
        let p = &self.list[i];
        a.any_src(p)
    }
    fn src(&self, a: &App) -> Src {
        self.src_of(a, self.at)
    }
    fn go(&mut self, a: &mut App, d: i32) {
        let to = self.at as i32 + d;
        if to < 0 || to >= self.list.len() as i32 {
            return a.sound(Sound::End);
        }
        self.old = Some((self.src(a), d.signum(), a.t));
        self.at = to as usize;
        (self.zoom, self.z) = (1.0, 1.0);
        (self.pan, self.p) = ((0.0, 0.0), (0.0, 0.0));
        self.came = a.t;
        self.from = d.signum();
        a.sound(Sound::Move);
        let p = &self.list[self.at];
        if a.media.ready
            && Path::new(p).is_absolute()
            && let Some(l) = a.views.last_mut()
        {
            l.back = id(("media", Path::new(p).to_path_buf()));
        }
    }
    /// Its name and what's known about it.
    fn say(&mut self, a: &App) {
        if self.said.as_ref().is_some_and(|s| s.0 == self.at) {
            return;
        }
        let p = &self.list[self.at];
        let about = a.captions.get(p).cloned().or_else(|| a.media.one(Path::new(p)).map(|o| (o.name(), o.facts())));
        let (name, facts) = about.unwrap_or_else(|| (stem(&p.replace('\\', "/")).to_string(), String::new()));
        self.said = Some((self.at, name, facts));
    }
    /// Zooms around a point, so what's under the pointer stays there.
    fn zoom_by(&mut self, a: &mut App, by: f32, at: Option<(f32, f32)>) -> bool {
        let was = self.zoom;
        self.zoom = (was * by).within(1.0, 8.0);
        if (self.zoom - 1.0).abs() < 0.03 {
            self.zoom = 1.0;
        }
        if self.zoom == was {
            return false;
        }
        let (x, y) = at.map_or((0.0, 0.0), |(x, y)| (x - a.g.w / 2.0, y - a.g.h / 2.0));
        let k = self.zoom / was;
        self.pan = (x - (x - self.pan.0) * k, y - (y - self.pan.1) * k);
        self.keep(a);
        true
    }
    fn keep(&mut self, a: &App) {
        let (mx, my) = (((self.size.0 * self.zoom - a.g.w) / 2.0).max(0.0), ((self.size.1 * self.zoom - a.g.h) / 2.0).max(0.0));
        self.pan = (self.pan.0.within(-mx, mx), self.pan.1.within(-my, my));
    }
    /// Has the picture's own pixels ready, or gets them.
    fn have_pixels(&mut self, a: &mut App) -> bool {
        if self.pixels.as_ref().is_some_and(|p| p.at == self.at) {
            return true;
        }
        if let Some((at, door)) = &self.door
            && *at == self.at
        {
            match door.try_recv() {
                Ok(Some(px)) => {
                    let pic = at_once(&a.g, &px);
                    self.door = None;
                    if let Some(pic) = pic {
                        self.read = None;
                        self.pixels = Some(Pixels { at: self.at, px, pic });
                        return true;
                    }
                    self.mode = Mode::Look;
                }
                Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                    self.door = None;
                    self.mode = Mode::Look;
                    a.toasts.problem("The colours of this picture can't be read.");
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let (src, wake) = (self.src(a), a.wake.clone());
        let work = move || {
            let _ = tx.send(pixels(&src, 2560));
            wake();
        };
        if a.testing {
            work();
            a.ui.moving = true;
        } else {
            std::thread::spawn(work);
        }
        self.door = Some((self.at, rx));
        false
    }
    /// The spot of the picture's own pixels below a place on the screen.
    fn spot(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let p = self.pixels.as_ref().filter(|p| p.at == self.at)?;
        let (mut u, v) = ((x - self.whole.x) / self.whole.w.max(1.0), (y - self.whole.y) / self.whole.h.max(1.0));
        if self.eye.flip {
            u = 1.0 - u;
        }
        ((0.0..1.0).contains(&u) && (0.0..1.0).contains(&v)).then_some(((u * p.px.w as f32).floor(), (v * p.px.h as f32).floor()))
    }
    fn use_tool(&mut self, a: &mut App, i: usize) {
        let Some(t) = TOOLS.get(i).copied() else { return };
        self.stirred = a.t;
        if self.eye.press(t) {
            a.s.add("eyes");
            return a.sound(if self.eye.on(t) { Sound::Tick } else { Sound::Untick });
        }
        let look = std::mem::replace(&mut self.mode, Mode::Look);
        match t {
            Tool::Pick if !matches!(look, Mode::Pick(..)) => {
                let (x, y) = if a.ui.keys { (self.whole.cx(), self.whole.cy()) } else { a.ui.mouse() };
                self.mode = Mode::Pick(x, y);
                self.tool = None;
                a.sound(Sound::Tick);
            }
            Tool::Read if !matches!(look, Mode::Read(..)) => {
                self.mode = Mode::Read(0.5, 0.5);
                self.tool = None;
                a.sound(Sound::Tick);
            }
            Tool::Top => {
                self.mode = look;
                a.keep_on_top(self.list.clone(), self.at);
            }
            _ => a.sound(Sound::Untick),
        }
    }
    /// Takes the colour below the magnifying glass.
    fn pick(&mut self, a: &mut App, x: f32, y: f32) {
        let (Some((px, py)), Some(p)) = (self.spot(x, y), &self.pixels) else { return a.sound(Sound::End) };
        let c = colour_at(&p.px, px as i32, py as i32);
        a.take_colour(c);
    }
    fn draw_words(&mut self, a: &mut App, (cx, cy): (f32, f32)) {
        let k = a.px();
        let w = self.whole;
        let big = a.g.words(SAMPLE[0], font(34.0 * k).weight(700), 700.0 * k);
        let small = a.g.words(SAMPLE[1], font(17.0 * k), 700.0 * k);
        let (bw, bh) = (big.w.max(small.w) + 36.0 * k, big.h + small.h + 24.0 * k);
        let (x, y) = (
            (w.x + w.w * cx).within(bw / 2.0, (a.g.w - bw / 2.0).max(bw / 2.0)),
            (w.y + w.h * cy).within(bh / 2.0, (a.g.h - bh / 2.0).max(bh / 2.0)),
        );
        let b = r(x - bw / 2.0, y - bh / 2.0, bw, bh);
        self.words = b;
        a.g.frame(b, 8.0 * k, 1.5 * k, white(0.7));
        a.g.frame(b.grow(1.5 * k), 9.0 * k, 1.5 * k, [0.0, 0.0, 0.0, 0.35]);
        let have = self.have_pixels(a);
        let Some(p) = self.pixels.as_ref().filter(|_| have) else { return };
        let key = ((b.x - w.x) as i32, (b.y - w.y) as i32, (w.w * 4.0) as i32 + self.eye.flip as i32);
        let read = match self.read {
            Some((k, r)) if k == key => r,
            _ => {
                let at = |x: f32, y: f32| ((x - w.x) / w.w * p.px.w as f32, (y - w.y) / w.h * p.px.h as f32);
                let (mut from, mut to) = (at(b.x, b.y), at(b.right(), b.bottom()));
                if self.eye.flip {
                    (from.0, to.0) = (p.px.w as f32 - to.0, p.px.w as f32 - from.0);
                }
                readable(&p.px, from, to)
            }
        };
        self.read = Some((key, read));
        let light = read.white >= read.black;
        let ink = if light { white(1.0) } else { INK };
        a.g.say(&big, b.x + 18.0 * k, b.y + 11.0 * k, ink);
        a.g.say(&small, b.x + 18.0 * k, b.y + 13.0 * k + big.h, ink);
        // The answer, on a card below or above them.
        let line = |on: &str, c: f32| format!("{on} words: {c:.1} to 1, {}", verdict(c));
        let mut l = vec![(line("White", read.white), read.white >= 4.5), (line("Black", read.black), read.black >= 4.5)];
        if read.white < 4.5 && read.shade < 0.95 {
            l.push((format!("White works with a dark shade of {:.0} % behind it", read.shade * 100.0), true));
        }
        let ty = font(14.5 * k);
        let l: Vec<_> = l.into_iter().map(|(t, ok)| (a.g.words(&t, ty, 460.0 * k), ok)).collect();
        let row = 25.0 * k;
        let cw = l.iter().map(|x| x.0.w).fold(0.0, f32::max) + 58.0 * k;
        let ch = l.len() as f32 * row + 20.0 * k;
        let below = b.bottom() + 14.0 * k + ch < a.g.h - 100.0 * k;
        let c = r(
            (b.cx() - cw / 2.0).within(8.0 * k, (a.g.w - cw - 8.0 * k).max(8.0 * k)),
            if below { b.bottom() + 14.0 * k } else { (b.y - 14.0 * k - ch).max(8.0 * k) },
            cw,
            ch,
        );
        a.g.shadow(c.moved(0.0, 5.0 * k), 16.0 * k, 0.4);
        a.g.block(c, 13.0 * k, crate::panes::card_ground());
        for (i, (w, ok)) in l.iter().enumerate() {
            let y = c.y + 10.0 * k + row * (i as f32 + 0.5);
            let s = 16.0 * k;
            a.g.icon(if *ok { "check" } else { "x" }, c.x + 16.0 * k, y - s / 2.0, s, 2.6, if *ok { crate::focus::REST } else { LATE });
            a.g.say(w, c.x + 42.0 * k, y - w.h / 2.0, white(0.95));
        }
    }
    fn draw_foot(&mut self, a: &mut App, show: f32) {
        let (w, h, k) = (a.g.w, a.g.h, a.px());
        let size = a.m(14.0, 19.0);
        let y = h - 26.0 * a.u - size * 1.5;
        let hints = self.hints(a);
        let end = a.draw_hints(&hints) - 30.0 * a.u;
        self.say(a);
        let (_, name, facts) = self.said.clone().unwrap();
        // The tools are on the lowest line between the name and the keys, or above it where there's no room for all three.
        let d = a.m(30.0, 40.0);
        let tw = TOOLS.len() as f32 * d * 1.2;
        // A work has a name, and a line about who made it and when.
        let work = a.captions.contains_key(&self.list[self.at]);
        let line = if work { a.g.wide(&facts, font(size * 0.88)) } else { 0.0 };
        let from = a.edge() + a.g.wide(&name, font(size).weight(600)).max(line).min(w * 0.3) + 30.0 * a.u;
        let wide = end - from > tw;
        let tx = if wide { (w / 2.0).within(from + tw / 2.0, end - tw / 2.0) } else { w / 2.0 };
        let ty = if wide { y + size * 0.72 - d / 2.0 } else { y - d - 16.0 * a.u };
        let quiet = a.ui.keys || a.t - self.stirred > 2.6;
        let strong = if self.tool.is_some() || !quiet {
            1.0
        } else if self.zoom > 1.0 {
            0.0
        } else {
            0.8
        };
        if !quiet {
            let t = self.stirred + 2.61;
            a.ui.wake_at(t);
        }
        let strong = a.ui.ease(id("viewer tools"), strong, 0.25);
        let labels: Vec<String> = TOOLS.iter().enumerate().map(|(i, t)| format!("{}   {}", self.eye.label(*t), i + 1)).collect();
        let mode = self.mode;
        let on = |t: Tool| {
            self.eye.on(t) || t == Tool::Pick && matches!(mode, Mode::Pick(..)) || t == Tool::Read && matches!(mode, Mode::Read(..))
        };
        let l: Vec<(Tool, bool, &str)> = TOOLS.iter().zip(&labels).map(|(t, s)| (*t, on(*t), s.as_str())).collect();
        a.ui.row = 2;
        let tools = a.draw_tools("viewer tool", (tx, ty), d, &l, TOOL, self.tool, strong);
        if show > 0.01 {
            a.g.save();
            a.g.fade(show);
            let room = if wide { tools.x - a.edge() - 30.0 * a.u } else { w * 0.6 };
            let t = a.g.text(&name, a.edge(), if work { y - size * 0.78 } else { y }, font(size).weight(600), room, white(1.0));
            let mut more = vec![];
            if work {
                a.g.text(&facts, a.edge(), y + size * 0.62, font(size * 0.88), room, white(0.72));
            }
            if self.list.len() > 1 {
                more.push(format!("{} of {}", self.at + 1, self.list.len()));
            }
            if !work && !facts.is_empty() && w > 1000.0 * a.dpi {
                more.push(facts);
            }
            let left = room - t.0 - 18.0 * k;
            if !more.is_empty() && left > 60.0 * k {
                a.g.text(&more.join("   ·   "), a.edge() + t.0 + 18.0 * k, if work { y - size * 0.78 } else { y }, font(size), left, QUIET);
            }
            a.g.restore();
        }
    }
}
impl View for Viewer {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        "picture"
    }
    fn look(&self, _a: &App) -> Look {
        DARK
    }
    fn scene(&self, a: &App) -> Option<Src> {
        Some(self.src(a))
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        let arrows = |t| vec![(Cap::Text("←"), ""), (Cap::Text("→"), t)];
        match self.mode {
            Mode::Pick(..) => {
                let mut l = arrows("Move");
                l.extend([(Cap::Open, "Copy this colour"), (Cap::Back, "Done")]);
                return l;
            }
            Mode::Read(..) => {
                let mut l = arrows("Move the words");
                l.push((Cap::Back, "Done"));
                return l;
            }
            Mode::Look => {}
        }
        if self.tool.is_some() {
            let mut l = arrows("Tools");
            l.extend([(Cap::Open, "Use it"), (Cap::Text("↑"), "Picture"), (Cap::Back, "Back")]);
            return l;
        }
        let mut l = if self.zoom > 1.0 {
            arrows("Move")
        } else if self.list.len() > 1 {
            arrows("Browse")
        } else {
            vec![]
        };
        if self.zoom == 1.0 {
            l.push((Cap::Text("↓"), "Tools"));
        }
        l.extend([(Cap::Open, if self.zoom > 1.0 { "Whole picture" } else { "Zoom in" }), (Cap::Options, "Options"), (Cap::Back, "Back")]);
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, k) = (a.g.w, a.g.h, a.px());
        let src = self.src(a);
        a.ui.row = 1;
        a.ui.put(&a.g, id("the picture"), r(0.0, 0.0, w, h), Act::Tell(1)).mouse_only = true;
        if !a.ui.keys && a.ui.mouse_in && a.ui.mouse() != self.mouse {
            self.mouse = a.ui.mouse();
            self.stirred = a.t;
        }
        let room = r(60.0 * k, 46.0 * k, w - 120.0 * k, h - 46.0 * k - 92.0 * a.u.max(0.8 * a.dpi));
        let s = 0.34;
        self.gliders.0.step(&mut self.z, self.zoom, s, &mut a.ui);
        self.gliders.1.step(&mut self.p.0, self.pan.0, s, &mut a.ui);
        self.gliders.2.step(&mut self.p.1, self.pan.1, s, &mut a.ui);
        let squint = a.ui.ease(id("viewer squint"), self.eye.squint as u8 as f32, 0.35);
        if let Some((s, d, t0)) = self.old.clone() {
            let f = a.ui.since(t0, 0.0, 0.26);
            if f < 1.0 {
                if let Some(p) = a.pics.get(&s, Size::Whole) {
                    a.g.whole(&p, room.moved(-(d as f32) * 90.0 * k * glide(f), 0.0), 1.0 - f, (0.5, 0.5));
                }
            } else {
                self.old = None;
            }
        }
        let pic = a
            .pics
            .get(&src, Size::Whole)
            .map(|p| if self.zoom > 1.15 { a.pics.get(&src, Size::Large).filter(|l| l.w > p.w).unwrap_or(p) } else { p });
        match pic {
            Some(p) => {
                let f = glide(a.ui.since(self.came, 0.0, 0.34));
                let at = r(room.x + (1.0 - f) * 90.0 * k * self.from as f32 + self.p.0, room.y + self.p.1, room.w, room.h);
                let at = if self.z != 1.0 { at.zoomed(self.z) } else { at };
                let fit = (at.w / p.w).min(at.h / p.h);
                let whole = r(at.cx() - p.w * fit / 2.0, at.cy() - p.h * fit / 2.0, p.w * fit, p.h * fit);
                if self.eye.plain() && !self.eye.flip && squint <= 0.002 {
                    a.g.whole(&p, at, f, (0.5, 0.5));
                } else {
                    a.g.look_at(&p, whole, r(0.0, 0.0, w, h), 0.0, f, &self.eye, squint);
                }
                a.g.draw_grid(self.eye.grid, whole, a.dpi, f);
                self.whole = whole;
                self.size = (whole.w / self.z, whole.h / self.z);
            }
            None if a.pics.failed(&src, Size::Whole) => {
                a.g.text("This picture can't be shown here.", 0.0, h / 2.0 - 14.0 * k, font(18.0 * k).centre(), w, QUIET);
            }
            None => {
                let turn = (a.t * 360.0 % 360.0) as f32;
                a.g.save();
                a.g.spin(w / 2.0, h / 2.0, turn);
                a.g.icon("loader-circle", w / 2.0 - 16.0 * k, h / 2.0 - 16.0 * k, 32.0 * k, 2.0, white(0.7));
                a.g.restore();
                a.ui.moving = true;
            }
        }
        // The ones beside it, so they're there when you go on.
        for d in [-1i32, 1] {
            if let Some(i) = self.at.checked_add_signed(d as isize).filter(|i| *i < self.list.len()) {
                let s = self.src_of(a, i);
                a.pics.get(&s, Size::Whole);
            }
        }
        match self.mode {
            Mode::Look => {}
            Mode::Read(x, y) => self.draw_words(a, (x, y)),
            Mode::Pick(x, y) => {
                if !a.ui.keys && a.ui.mouse_in {
                    self.mode = Mode::Pick(a.ui.mouse().0, a.ui.mouse().1);
                }
                let over = !a.ui.keys && a.ui.under(x, y).is_some_and(|s| s.id != id("the picture"));
                if self.have_pixels(a)
                    && !over
                    && let Some(spot) = self.spot(x, y)
                    && let Some(p) = &self.pixels
                {
                    if a.ui.keys {
                        a.g.ring(x, y, 7.0 * k, 3.5 * k, [0.0, 0.0, 0.0, 0.6]);
                        a.g.ring(x, y, 7.0 * k, 2.0 * k, white(1.0));
                    }
                    a.draw_loupe(&p.px, &p.pic, spot, (x, y), self.eye.flip);
                }
            }
        }
        let show = a.ui.ease(id("viewer words"), if self.zoom > 1.0 { 0.0 } else { 1.0 }, 0.2);
        self.draw_foot(a, show);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= TOOL {
            return self.use_tool(a, (n - TOOL) as usize);
        }
        if self.moved {
            return;
        }
        let at = (!a.ui.keys).then_some(a.ui.mouse());
        if let Mode::Pick(x, y) = self.mode {
            let (x, y) = at.unwrap_or((x, y));
            return self.pick(a, x, y);
        }
        if matches!(self.mode, Mode::Read(..)) {
            return;
        }
        if self.zoom > 1.0 {
            self.zoom = 1.0;
            self.pan = (0.0, 0.0);
        } else {
            self.zoom_by(a, 2.4, at);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if let Key::Char(c @ '1'..='8') = p.key
            && p.plain()
            && !p.again
        {
            self.use_tool(a, c as usize - '1' as usize);
            return true;
        }
        let (dx, dy) = match p.key {
            Key::Left => (-1.0, 0.0),
            Key::Right => (1.0, 0.0),
            Key::Up => (0.0, -1.0),
            Key::Down => (0.0, 1.0),
            _ => (0.0, 0.0f32),
        };
        let arrow = dx != 0.0 || dy != 0.0;
        match &mut self.mode {
            Mode::Pick(x, y) if arrow => {
                let one = self.whole.w / self.pixels.as_ref().map_or(1000.0, |p| p.px.w as f32);
                let by = if p.shift {
                    one.max(1.0)
                } else if p.again {
                    12.0 * a.dpi
                } else {
                    5.0 * a.dpi
                };
                (*x, *y) = (
                    (*x + dx * by).within(self.whole.x.max(0.0), self.whole.right().min(a.g.w) - 1.0),
                    (*y + dy * by).within(self.whole.y.max(0.0), self.whole.bottom().min(a.g.h) - 1.0),
                );
                return true;
            }
            Mode::Read(x, y) if arrow => {
                let by = if p.again { 0.03 } else { 0.015 };
                (*x, *y) = ((*x + dx * by).within(0.0, 1.0), (*y + dy * by).within(0.0, 1.0));
                return true;
            }
            _ => {}
        }
        if let Some(i) = self.tool {
            match p.key {
                Key::Left | Key::Right => {
                    let to = (i as i32 + dx as i32).within(0, TOOLS.len() as i32 - 1) as usize;
                    a.sound(if to == i { Sound::End } else { Sound::Move });
                    self.tool = Some(to);
                }
                Key::Up => {
                    self.tool = None;
                    a.sound(Sound::Move);
                }
                Key::Down => a.sound(Sound::End),
                Key::Enter | Key::Space if !p.again => self.use_tool(a, i),
                _ => return self.other_key(a, p),
            }
            return true;
        }
        let near = self.zoom > 1.0;
        let step = a.g.w * 0.12;
        match p.key {
            Key::Left | Key::Right | Key::Up | Key::Down if near => {
                let was = self.pan;
                self.pan = (self.pan.0 - dx * step, self.pan.1 - dy * step);
                self.keep(a);
                if self.pan == was {
                    a.sound(Sound::End);
                }
            }
            Key::Up => a.sound(Sound::End),
            Key::Down => {
                self.tool = Some(0);
                a.sound(Sound::Move);
            }
            Key::Left => self.go(a, -1),
            Key::Right => self.go(a, 1),
            Key::Enter | Key::Space if !p.again => {
                if self.mode == Mode::Look {
                    a.sound(Sound::Select);
                }
                a.ui.keys = true;
                self.moved = false;
                self.press(a, 1);
            }
            _ => return self.other_key(a, p),
        }
        true
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if self.zoom == 1.0 && dx.abs() > dy.abs() {
            return self.go(a, dx.signum() as i32);
        }
        let at = a.ui.mouse();
        self.zoom_by(a, (-dy * 0.22).exp(), Some(at));
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                self.moved = false;
                self.tool = None;
                if let Mode::Read(cx, cy) = self.mode
                    && self.words.has(x, y)
                {
                    self.pull = Some((x, y, cx, cy));
                    return true;
                }
                self.pull = Some((x, y, self.pan.0, self.pan.1));
                false
            }
            Mouse::Move(x, y) => {
                let Some((x0, y0, px, py)) = self.pull else { return false };
                if !self.moved && (x - x0).abs() + (y - y0).abs() < 6.0 * a.dpi {
                    return true;
                }
                self.moved = true;
                if let Mode::Read(cx, cy) = &mut self.mode {
                    (*cx, *cy) = (
                        (px + (x - x0) / self.whole.w.max(1.0)).within(0.0, 1.0),
                        (py + (y - y0) / self.whole.h.max(1.0)).within(0.0, 1.0),
                    );
                    return true;
                }
                self.pan = (px + x - x0, py + y - y0);
                self.keep(a);
                self.p = self.pan;
                true
            }
            Mouse::Up(..) => {
                self.pull = None;
                false
            }
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.mode != Mode::Look {
            self.mode = Mode::Look;
        } else if self.tool.is_some() {
            self.tool = None;
        } else if self.zoom > 1.0 {
            self.zoom = 1.0;
            self.pan = (0.0, 0.0);
        } else {
            return false;
        }
        a.sound(Sound::Back);
        true
    }
}
impl Viewer {
    fn other_key(&mut self, a: &mut App, p: Press) -> bool {
        match p.key {
            Key::Char('+' | '=') | Key::Char('-') => {
                let by = if p.key == Key::Char('-') { 1.0 / 1.45 } else { 1.45 };
                let s = if self.zoom_by(a, by, None) { Sound::Move } else { Sound::End };
                a.sound(s);
            }
            Key::Home if self.at > 0 => self.go(a, -(self.at as i32)),
            Key::End if self.at + 1 < self.list.len() => self.go(a, (self.list.len() - 1 - self.at) as i32),
            Key::Home | Key::End => {}
            Key::Char('o') if p.plain() && !p.again => self.menu(a),
            _ => return false,
        }
        true
    }
    fn menu(&mut self, a: &mut App) {
        let p = self.list[self.at].clone();
        let mine = !Path::new(&p).is_absolute();
        let k = a.px();
        let mut o = Options::new("", r(a.edge(), a.g.h - 90.0 * k, 1.0, 1.0));
        let note = a
            .views
            .iter()
            .rev()
            .filter_map(|l| l.view.as_ref())
            .find_map(|v| v.about())
            .or_else(|| if mine { a.v.owner_of(&p) } else { None })
            .or_else(|| a.selected().and_then(|i| i.path()).map(String::from));
        let put = |a: &mut App, p: &str, folder: &str| a.copy_in(p, folder);
        if let Some(n) = note.filter(|n| a.v.section_of(n).is_some()) {
            let (p, n2) = (p.clone(), n.clone());
            o.add("image", &format!("Use it as the picture of {}", stem(&n)), move |a| {
                if let Some(c) = put(a, &p, stem(&n2)) {
                    a.v.refresh();
                    a.set_cover(&n2, Some(&c));
                }
            });
        }
        let q = p.clone();
        o.add("sunrise", "Use it as the background of the overview", move |a| {
            if let Some(c) = put(a, &q, "Welcome") {
                a.v.refresh();
                a.s.welcome = c;
                a.s.dirty = true;
                a.renew_home();
                a.sound(Sound::Choose);
                a.toasts.with("sunrise", "It's the background of the overview now.", Act::None);
            }
        });
        let (l, at) = (self.list.clone(), self.at);
        o.add("picture-in-picture", "Keep it above other programs", move |a| a.keep_on_top(l.clone(), at));
        let q = p.clone();
        o.add("palette", "Colours of this picture", move |a| {
            let f = a.picture_path(&q);
            a.open_colours(Some(&f.to_string_lossy()));
        });
        if !mine {
            let q = p.clone();
            o.add("file-plus", "Put it in a note…", move |a| a.picture_to_note(&q));
        }
        o.gap();
        let q = p.clone();
        o.add("folder-open", "Show in folder", move |a| {
            let f = a.picture_path(&q);
            a.os.reveal(&f);
        });
        o.add("external-link", "Open in another app", move |a| {
            let f = a.picture_path(&p);
            a.open_outside(&f.to_string_lossy());
        });
        a.open(o);
    }
}

impl App {
    /// A colour you picked somewhere: it's copied, and stays with the last ones on the Colours page.
    pub fn take_colour(&mut self, c: colours::Rgb) {
        let hex = colours::hex(c);
        self.s.picked.retain(|x| *x != hex);
        self.s.picked.insert(0, hex.clone());
        self.s.picked.truncate(24);
        self.s.dirty = true;
        self.s.add("picked");
        self.copy_text(&hex, &hex);
    }
}

/// Choosing which part of a picture shows on a square tile.
pub struct Crop {
    id: String,
    src: Src,
    at: (f32, f32),
    pull: Option<(f32, f32, f32, f32)>,
    free: (f32, f32),
}
impl View for Crop {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        "crop"
    }
    fn look(&self, _a: &App) -> Look {
        DARK
    }
    fn closing(&self) -> Sound {
        Sound::Cancel
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Move"), (Cap::Open, "Keep it"), (Cap::Back, "Cancel")]
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, k) = (a.g.w, a.g.h, a.px());
        a.ui.row = 1;
        a.ui.put(&a.g, id("crop"), r(0.0, 0.0, w, h), Act::None).mouse_only = true;
        let y = 54.0 * k;
        a.g.text("Which part should show?", 0.0, y, font(26.0 * k).bold().centre(), w, white(1.0));
        a.g.text("Move the square with the arrow keys or the mouse.", 0.0, y + 38.0 * k, font(16.0 * k).centre(), w, QUIET);
        let room = r(80.0 * k, y + 84.0 * k, w - 160.0 * k, h - y - 84.0 * k - 96.0 * k);
        if let Some(p) = a.pics.get(&self.src, Size::Whole) {
            let b = a.g.whole(&p, room, 1.0, (0.5, 0.5));
            let side = b.w.min(b.h);
            self.free = (b.w - side, b.h - side);
            let f = r(b.x + self.free.0 * self.at.0, b.y + self.free.1 * self.at.1, side, side);
            let dark = night(0.72);
            a.g.fill(r(b.x, b.y, b.w, f.y - b.y), dark);
            a.g.fill(r(b.x, f.bottom(), b.w, b.bottom() - f.bottom()), dark);
            a.g.fill(r(b.x, f.y, f.x - b.x, f.h), dark);
            a.g.fill(r(f.right(), f.y, b.right() - f.right(), f.h), dark);
            a.g.frame(f.grow(1.5 * k), 8.0 * k, 3.0 * k, white(1.0));
            let t = r(w - 80.0 * k - 150.0 * k, room.bottom() - 150.0 * k, 150.0 * k, 150.0 * k);
            if b.right() < t.x - 10.0 * k {
                a.g.image(&p, t, 18.0 * k, 1.0, self.at);
                a.g.text("The tile", t.x, t.y - 26.0 * k, font(14.0 * k).centre(), t.w, QUIET);
            }
        } else {
            a.ui.moving = true;
        }
        let l = self.hints(a);
        a.draw_hints(&l);
        let bw = 130.0 * k;
        a.small(id("keep crop"), r(w / 2.0 - bw / 2.0, h - 84.0 * k, bw, 42.0 * k), "Keep it", None, true, Act::Tell(1));
    }
    fn press(&mut self, a: &mut App, _n: u32) {
        let (k, at) = (self.id.clone(), self.at);
        let was = a.s.focal.insert(k.clone(), at);
        a.s.dirty = true;
        a.close(true);
        a.renew_home();
        a.sound(Sound::Saved);
        a.undo_with("The picture shows what it did before.".into(), move |a| {
            match was {
                Some(w) => a.s.focal.insert(k.clone(), w),
                None => a.s.focal.remove(&k),
            };
            a.s.dirty = true;
            a.renew_home();
            true
        });
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let d = if p.again { 0.05 } else { 0.025 };
        let (dx, dy) = match p.key {
            Key::Left => (-d, 0.0),
            Key::Right => (d, 0.0),
            Key::Up => (0.0, -d),
            Key::Down => (0.0, d),
            _ => return false,
        };
        let was = self.at;
        if self.free.0 > 1.0 {
            self.at.0 = (self.at.0 + dx).within(0.0, 1.0);
        }
        if self.free.1 > 1.0 {
            self.at.1 = (self.at.1 + dy).within(0.0, 1.0);
        }
        if was == self.at {
            a.sound(Sound::End);
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                if a.ui.under(x, y).is_some_and(|s| s.id != id("crop")) {
                    return false;
                }
                self.pull = Some((x, y, self.at.0, self.at.1));
                true
            }
            Mouse::Move(x, y) => {
                let Some((x0, y0, ax, ay)) = self.pull else { return false };
                if self.free.0 > 1.0 {
                    self.at.0 = (ax + (x - x0) / self.free.0).within(0.0, 1.0);
                }
                if self.free.1 > 1.0 {
                    self.at.1 = (ay + (y - y0) / self.free.1).within(0.0, 1.0);
                }
                true
            }
            Mouse::Up(..) => self.pull.take().is_some(),
        }
    }
}

/// A sheet of plain text to read, with a few buttons.
pub struct Paper {
    title: String,
    kicker: String,
    text: String,
    buttons: Vec<(String, bool, Act)>,
    scroll: Scroll,
}
impl Paper {
    pub fn new(title: &str, kicker: &str, text: &str) -> Paper {
        Paper { title: title.into(), kicker: kicker.into(), text: text.into(), buttons: vec![], scroll: Scroll::default() }
    }
    pub fn button(mut self, label: &str, main: bool, act: Act) -> Self {
        self.buttons.push((label.into(), main, act));
        self
    }
}
impl View for Paper {
    fn name(&self) -> &'static str {
        "paper"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
    fn draw(&mut self, a: &mut App) {
        let k = a.px();
        let w = (820.0 * k).min(a.g.w - 32.0 * k);
        let inner = w - 56.0 * k;
        let t = a.g.words(&self.text, font(16.0 * k).height(1.55).lines(0), inner - 40.0 * k);
        let head = 26.0 * k + 20.0 * k + 34.0 * k + 14.0 * k;
        let foot = 82.0 * k;
        let vh = (t.h + 32.0 * k).min(a.g.h - 40.0 * k - head - foot);
        let h = head + vh + foot;
        let (x0, y0) = (((a.g.w - w) / 2.0).round(), ((a.g.h - h) / 2.0).round());
        a.panel(r(x0, y0, w, h), 20.0 * k);
        let x = x0 + 28.0 * k;
        let mut y = y0 + 26.0 * k;
        a.g.text(&self.kicker, x, y, font(13.5 * k), inner, QUIET);
        y += 20.0 * k;
        a.g.text(&self.title, x, y, font(24.0 * k).bold(), inner, white(1.0));
        y += 48.0 * k;
        let v = r(x, y, inner, vh);
        a.g.block(v, 12.0 * k, night(0.5));
        let at = self.scroll.step(&mut a.ui, t.h + 32.0 * k - vh);
        a.g.clip(a.g.on_screen(v));
        a.g.say(&t, x + 20.0 * k, y + 16.0 * k - at, white(0.9));
        a.g.unclip();
        y += vh + 18.0 * k;
        a.ui.row = 1;
        let mut bx = x0 + w - 28.0 * k;
        for (i, (l, main, act)) in
            self.buttons.iter().cloned().chain([("Close".to_string(), self.buttons.is_empty(), Act::Tell(2))]).enumerate()
        {
            let bw = a.g.wide(&l, font(15.5 * k).label().weight(600)) + 44.0 * k;
            bx -= bw;
            a.small(id(("paper", i)), r(bx, y, bw, 40.0 * k), &l, None, main, act);
            bx -= 10.0 * k;
        }
    }
    fn press(&mut self, a: &mut App, _n: u32) {
        a.close(false);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let k = a.px();
        let d = match p.key {
            Key::Up => -90.0 * k,
            Key::Down => 90.0 * k,
            Key::PageUp => -400.0 * k,
            Key::PageDown | Key::Space => 400.0 * k,
            Key::Home => -1e6,
            Key::End => 1e6,
            _ => return false,
        };
        let was = self.scroll.to;
        self.scroll.by(d);
        if was == self.scroll.to {
            a.sound(Sound::End);
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.scroll.by(dy * 90.0 * a.px());
    }
}

impl App {
    /// Shows a picture across the whole screen, and the ones that belong with it.
    pub fn show_picture(&mut self, p: &str) {
        let q = p.replace('\\', "/");
        let mine = self.v.files.contains_key(&q);
        let list = if mine {
            let owner = self.here().filter(|n| self.v.pictures_for(n).contains(&q)).or_else(|| self.v.owner_of(&q));
            let l: Vec<String> =
                owner.map(|o| self.v.pictures_for(&o)).unwrap_or_default().into_iter().filter(|p| ext(p) != "svg").collect();
            if l.contains(&q) { l } else { vec![q.clone()] }
        } else {
            if !Path::new(p).exists() {
                return self.toasts.problem(format!("{} isn't there any more.", last(&q)));
            }
            let mut l: Vec<String> = std::fs::read_dir(Path::new(p).parent().unwrap_or(Path::new(".")))
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path().to_string_lossy().into_owned())
                .filter(|x| is_picture(&x.replace('\\', "/")) && !x.to_lowercase().ends_with(".svg"))
                .collect();
            l.sort_by(|a, b| crate::base::natural(a, b));
            if l.len() > 400 || !l.iter().any(|x| x == p) {
                l = vec![p.to_string()];
            }
            l
        };
        let q = if list.contains(&q) { q } else { p.to_string() };
        self.show_list(list, &q);
    }
    /// Shows one picture out of a list, which you can browse.
    pub fn show_list(&mut self, list: Vec<String>, p: &str) {
        // One that isn't in the list is shown by itself.
        let (list, at) = match list.iter().position(|x| x == p) {
            Some(i) => (list, i),
            None => (vec![p.to_string()], 0),
        };
        let t = self.t;
        self.sound(Sound::Open);
        self.open_box(Box::new(Viewer::new(list, at, t)), true);
    }
    /// Lets you choose which part of a picture shows on its tile.
    pub fn choose_part(&mut self, id_: &str, picture: &str) {
        let src = self.any_src(picture);
        let at = self.focal(id_);
        self.open(Crop { id: id_.into(), src, at, pull: None, free: (0.0, 0.0) });
    }
}
