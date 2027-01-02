//! Screen snip: drag over a part of the screen, draw on it, then keep it in a note, float it or copy it.
use crate::base::{DAY, Within, civil};
use crate::{app::*, gfx::*, panes::Which, pics::*, sounds::Sound, ui::*, vault::stem};
use std::rc::Rc;

/// A snip that waits for the app to get out of the way.
pub struct Snipping {
    at: f64,
    /// The note that was open, if one was: that's where it goes.
    note: Option<String>,
    /// The app comes back when you're done.
    back: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tool {
    Pen,
    Line,
    Arrow,
    Box,
    Marker,
}
const TOOLS: [(Tool, &str, &str); 5] = [
    (Tool::Pen, "pencil", "Pen"),
    (Tool::Line, "minus", "Line"),
    (Tool::Arrow, "arrow-up-right", "Arrow"),
    (Tool::Box, "square", "Box"),
    (Tool::Marker, "highlighter", "Marker"),
];
const COLOURS: [[u8; 3]; 5] = [[255, 66, 66], [255, 205, 40], [50, 160, 255], [255, 255, 255], [20, 20, 24]];

#[derive(Clone)]
struct Stroke {
    tool: Tool,
    colour: [u8; 3],
    width: f32,
    /// In the snip's own pixels.
    points: Vec<(f32, f32)>,
}

impl Stroke {
    /// The straight pieces it's made of.
    fn pieces(&self) -> Vec<((f32, f32), (f32, f32))> {
        let (Some(&a), Some(&b)) = (self.points.first(), self.points.last()) else { return vec![] };
        match self.tool {
            Tool::Pen | Tool::Marker if self.points.len() > 1 => self.points.windows(2).map(|w| (w[0], w[1])).collect(),
            Tool::Pen | Tool::Marker | Tool::Line => vec![(a, b)],
            Tool::Arrow => {
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let long = (dx * dx + dy * dy).sqrt().max(1.0);
                let head = (self.width * 4.5).min(long * 0.5);
                let (ux, uy) = (dx / long, dy / long);
                let wing = |side: f32| (b.0 - head * (ux * 0.87 - side * uy * 0.5), b.1 - head * (uy * 0.87 + side * ux * 0.5));
                vec![(a, b), (b, wing(1.0)), (b, wing(-1.0))]
            }
            Tool::Box => vec![(a, (b.0, a.1)), ((b.0, a.1), b), (b, (a.0, b.1)), ((a.0, b.1), a)],
        }
    }
    /// Draws it into the picture itself.
    fn bake(&self, p: &mut Px) {
        let pieces = self.pieces();
        let half = self.width / 2.0;
        let edge = half + 1.0;
        let all = || pieces.iter().flat_map(|s| [s.0, s.1]);
        let low = all().fold((f32::MAX, f32::MAX), |m, q| (m.0.min(q.0), m.1.min(q.1)));
        let high = all().fold((f32::MIN, f32::MIN), |m, q| (m.0.max(q.0), m.1.max(q.1)));
        if low.0 > high.0 {
            return;
        }
        let (x0, y0) = ((low.0 - edge).max(0.0) as u32, (low.1 - edge).max(0.0) as u32);
        let (x1, y1) = (((high.0 + edge).max(0.0) as u32).min(p.w), ((high.1 + edge).max(0.0) as u32).min(p.h));
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let wide = (x1 - x0) as usize;
        // How much of each point it covers. Where pieces meet, it isn't painted twice.
        let mut cover = vec![0.0_f32; wide * (y1 - y0) as usize];
        for (a, b) in pieces {
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let long = dx * dx + dy * dy;
            let from = ((a.0.min(b.0) - edge).max(x0 as f32) as u32, (a.1.min(b.1) - edge).max(y0 as f32) as u32);
            let to = (((a.0.max(b.0) + edge).max(0.0) as u32).min(x1), ((a.1.max(b.1) + edge).max(0.0) as u32).min(y1));
            for y in from.1..to.1 {
                for x in from.0..to.0 {
                    let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                    let t = if long > 0.0 { ((px * dx + py * dy) / long).clamp(0.0, 1.0) } else { 0.0 };
                    let (ex, ey) = (px - t * dx, py - t * dy);
                    let c = (half + 0.5 - (ex * ex + ey * ey).sqrt()).clamp(0.0, 1.0);
                    let i = (y - y0) as usize * wide + (x - x0) as usize;
                    cover[i] = cover[i].max(c);
                }
            }
        }
        let marker = self.tool == Tool::Marker;
        for y in y0..y1 {
            for x in x0..x1 {
                let c = cover[(y - y0) as usize * wide + (x - x0) as usize];
                if c <= 0.0 {
                    continue;
                }
                let i = ((y * p.w + x) * 4) as usize;
                for k in 0..3 {
                    let under = p.px[i + k] as f32;
                    let ink = self.colour[2 - k] as f32;
                    // A marker darkens what's under it, like a real one.
                    let (ink, c) = if marker { (under * ink / 255.0, c * 0.85) } else { (ink, c) };
                    p.px[i + k] = (under + (ink - under) * c).round() as u8;
                }
            }
        }
    }
}

/// The part of a picture between two corners.
fn part(p: &Px, a: (f32, f32), b: (f32, f32)) -> Px {
    let x0 = (a.0.min(b.0).max(0.0) as u32).min(p.w.saturating_sub(1));
    let y0 = (a.1.min(b.1).max(0.0) as u32).min(p.h.saturating_sub(1));
    let x1 = (a.0.max(b.0).ceil() as u32).clamp(x0 + 1, p.w);
    let y1 = (a.1.max(b.1).ceil() as u32).clamp(y0 + 1, p.h);
    let mut px = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        px.extend_from_slice(&p.px[((y * p.w + x0) * 4) as usize..((y * p.w + x1) * 4) as usize]);
    }
    Px { px, w: x1 - x0, h: y1 - y0 }
}

pub struct Snip {
    screen: Px,
    seen: Option<Rc<Pic>>,
    note: Option<String>,
    back: bool,
    /// Where the drag began, while you choose the part.
    from: Option<(f32, f32)>,
    to: (f32, f32),
    /// The part you chose, and it with what you drew.
    cut: Option<Px>,
    shown: Option<Rc<Pic>>,
    /// The pixels of that, and how many of the strokes are on them.
    drawn: Option<(Px, usize)>,
    strokes: Vec<Stroke>,
    drawing: Option<Stroke>,
    tool: usize,
    colour: usize,
    since: f64,
}

/// What a button does.
const SAVE: u32 = 100;
const FLOAT: u32 = 101;
const COPY: u32 = 102;
const UNDO: u32 = 103;
const AGAIN: u32 = 104;
const END: u32 = 105;
const TRANSLATE: u32 = 106;

/// Where Google puts words into English. An address only holds so much.
fn translation(words: &str) -> String {
    let some: String = words.trim().chars().take(4000).collect();
    format!("https://translate.google.com/?sl=auto&tl=en&op=translate&text={}", crate::open::encode(&some))
}

impl App {
    /// Freezes the screen, to take a part of it.
    pub fn snip(&mut self) {
        if self.pane_open(Which::Pick) || self.snipping.is_some() {
            return;
        }
        let note = self.top_view().filter(|v| v.name() == "note" || v.name() == "editor").and_then(|v| v.about()).filter(|p| self.v.has(p));
        let back = self.in_front && self.os.real;
        if back {
            self.asks.push("small");
        }
        // From another program it starts at once. From here, the window makes room first.
        self.snipping = Some(Snipping { at: self.t + if back { 0.5 } else { 0.0 }, note, back });
        self.tend_snip();
    }
    pub fn tend_snip(&mut self) {
        let Some(at) = self.snipping.as_ref().map(|s| s.at) else { return };
        if self.t < at {
            self.ui.wake_at(at);
            return;
        }
        let Some(s) = self.snipping.take() else { return };
        let p = self.os.pointer();
        let screen = self.os.screen_at(p.0, p.1);
        let Some(seen) = self.os.see(screen.all, screen.all[2], screen.all[3]) else {
            return self.toasts.problem("The screen can't be read right now.");
        };
        let pic = at_once(&self.g, &seen);
        let view = Snip {
            screen: seen,
            seen: pic,
            note: s.note,
            back: s.back,
            from: None,
            to: (0.0, 0.0),
            cut: None,
            shown: None,
            drawn: None,
            strokes: vec![],
            drawing: None,
            tool: 2,
            colour: 0,
            since: self.t,
        };
        if self.open_pane(Which::Pick, screen.all, screen.dpi, false, Box::new(view)) {
            self.s.add("snipped");
            self.sound(Sound::Popup);
        }
    }
    /// Reads the words in the snip here on the computer, then has Google Translate put them into English.
    fn translate_snip(&mut self, png: Vec<u8>) {
        let (say, door) = std::sync::mpsc::channel();
        let wake = self.wake.clone();
        if self.os.real {
            std::thread::spawn(move || {
                let _ = say.send(crate::inside::read_picture(&png));
                wake();
            });
        } else {
            let _ = say.send(std::mem::take(&mut self.os.answer).into_iter().next());
        }
        self.toasts.plain("Reading the words…");
        self.busy_with.push(Box::new(move |a| {
            let words = match door.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return true,
                Ok(w) => w.unwrap_or_default(),
                Err(_) => String::new(),
            };
            a.toasts.hurry(a.t);
            if words.trim().is_empty() {
                a.toasts.problem("No words could be read in that. Windows reads the alphabets of the languages you've added to it.");
            } else {
                a.s.add("translated");
                a.log.push(format!("translate {}", words.trim()));
                a.browser_show(&translation(&words));
            }
            false
        }));
    }
    fn snip_keep(&mut self, what: u32, png: Vec<u8>, note: Option<String>) {
        let day = civil(self.now);
        let s = self.now.rem_euclid(DAY);
        let name = format!("Snip {}-{:02}-{:02} {:02}.{:02}.{:02}.png", day.0, day.1, day.2, s / 3600, s / 60 % 60, s % 60);
        match what {
            TRANSLATE => self.translate_snip(png),
            SAVE => {
                let file = format!("Files/Snips/{name}");
                if let Err(e) = self.v.create(&file, &png) {
                    return self.toasts.problem(format!("Couldn't save the snip: {e}"));
                }
                let to = note.unwrap_or_else(|| "Inbox.md".into());
                if self.add_line(&to, &format!("![[{name}]]"), "The snip is out of the note again.") {
                    self.sound(Sound::Saved);
                    let about = format!("Added to {}", stem(&to));
                    let open = to.clone();
                    self.say_out(
                        "scissors",
                        "Snip saved",
                        &about,
                        vec![(
                            "Open the note".into(),
                            act(move |a| {
                                a.show_main();
                                a.open_note(&open, None);
                            }),
                        )],
                        Act::None,
                        6.0,
                    );
                }
            }
            FLOAT => {
                let dir = self.data.join("snips");
                let file = dir.join(&name);
                if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&file, &png)) {
                    return self.toasts.problem(format!("Couldn't float the snip: {e}"));
                }
                self.keep_on_top(vec![file.to_string_lossy().into_owned()], 0);
            }
            _ => self.copy_png(png, |a, ok| {
                if ok {
                    a.sound(Sound::Saved);
                    a.say_out("copy", "Snip copied", "Paste it anywhere with Ctrl + V", vec![], Act::None, 4.0);
                } else {
                    a.toasts.problem("The snip couldn't be copied.");
                }
            }),
        }
    }
}

impl Snip {
    /// Where the chosen part is shown, and how large one of its pixels is there.
    fn frame(&self, w: f32, h: f32, k: f32) -> (R, f32) {
        let Some(c) = &self.cut else { return (r(0.0, 0.0, w, h), 1.0) };
        let (cw, ch) = (c.w as f32, c.h as f32);
        let room = (w - 80.0 * k, h - 190.0 * k);
        let s = (room.0 / cw).min(room.1 / ch).min(1.0);
        (r((w - cw * s) / 2.0, (h - 110.0 * k - ch * s) / 2.0 + 20.0 * k, cw * s, ch * s), s)
    }
    fn redraw(&mut self, a: &mut App) {
        let Some(p) = self.baked() else { return };
        self.shown = crate::pics::bare(&a.g, p);
    }
    /// The cut with everything drawn on it. What was on it already stays, only new strokes are added.
    fn baked(&mut self) -> Option<&Px> {
        let n = self.strokes.len();
        if self.drawn.as_ref().is_none_or(|d| d.1 > n) {
            let c = self.cut.as_ref()?;
            self.drawn = Some((Px { px: c.px.clone(), w: c.w, h: c.h }, 0));
        }
        let (p, done) = self.drawn.as_mut()?;
        for s in &self.strokes[*done..] {
            s.bake(p);
        }
        *done = n;
        Some(p)
    }
    fn choose(&mut self, a: &mut App, from: (f32, f32), to: (f32, f32)) {
        // A click without a drag means all of it.
        let small = (to.0 - from.0).abs() < 8.0 || (to.1 - from.1).abs() < 8.0;
        let (w, h) = (self.screen.w as f32, self.screen.h as f32);
        let (from, to) = if small { ((0.0, 0.0), (w, h)) } else { (from, to) };
        self.cut = Some(part(&self.screen, from, to));
        self.drawn = None;
        self.from = None;
        self.redraw(a);
        a.sound(Sound::Select);
    }
    fn done(&mut self, a: &mut App, what: u32) {
        let back = self.back;
        let note = self.note.clone();
        self.baked();
        let picture = self.drawn.take().map(|d| std::sync::Arc::new(d.0));
        a.close(true);
        a.later.push((
            act(move |a| {
                if (back || what == TRANSLATE) && what != FLOAT {
                    a.show_main();
                }
                let (Some(p), note) = (picture.clone().filter(|_| what != END), note.clone()) else { return };
                // (Packing a whole screen takes a moment.)
                a.in_background(move || {
                    let png = crate::pics::png(&p);
                    Box::new(move |a: &mut App| {
                        if let Some(png) = png {
                            a.snip_keep(what, png, note);
                        }
                    })
                });
            }),
            false,
        ));
    }
    fn button(&mut self, a: &mut App, n: u32) {
        match n {
            SAVE | FLOAT | COPY | END | TRANSLATE => self.done(a, n),
            UNDO => {
                if self.strokes.pop().is_some() {
                    self.redraw(a);
                    a.sound(Sound::Untick);
                } else {
                    a.sound(Sound::End);
                }
            }
            AGAIN => {
                self.cut = None;
                self.shown = None;
                self.strokes.clear();
                self.drawn = None;
                a.sound(Sound::Close);
            }
            n if (n as usize) < TOOLS.len() => {
                self.tool = n as usize;
                a.sound(Sound::Tick);
            }
            n if (10..10 + COLOURS.len() as u32).contains(&n) => {
                self.colour = n as usize - 10;
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
    fn toolbar(&mut self, a: &mut App, w: f32, h: f32, k: f32) {
        let (size, gap) = (40.0 * k, 6.0 * k);
        let words = [
            (SAVE, "save", "Save to note"),
            (FLOAT, "picture-in-picture-2", "Float"),
            (COPY, "copy", "Copy"),
            (TRANSLATE, "languages", "Translate"),
        ];
        let ty = font(13.5 * k).weight(600);
        let wide: f32 = words.iter().map(|x| a.g.wide(x.2, ty) + 46.0 * k + gap).sum();
        let all = (TOOLS.len() + 3) as f32 * (size + gap) + COLOURS.len() as f32 * 28.0 * k + wide + 36.0 * k;
        let bar = r((w - all) / 2.0, h - 76.0 * k, all + 12.0 * k, 56.0 * k);
        a.g.shadow(bar, 22.0 * k, 0.5);
        a.g.block(bar, 16.0 * k, night(0.95));
        let mut x = bar.x + 8.0 * k;
        let y = bar.y + 8.0 * k;
        let icon = |a: &mut App, x: f32, n: u32, name: &str, on: bool| {
            let b = r(x, y, size, size);
            let key = id(("snip button", n));
            a.ui.put(&a.g, key, b, Act::Tell(n));
            let lit = a.ui.lit(key) || a.ui.hot(key);
            a.g.block(b, 11.0 * k, if on { accent(0.95) } else { white(if lit { 0.2 } else { 0.07 }) });
            a.g.icon(name, b.cx() - 10.0 * k, b.cy() - 10.0 * k, 20.0 * k, 2.0, if on { on_accent() } else { white(0.95) });
        };
        for (i, t) in TOOLS.iter().enumerate() {
            icon(a, x, i as u32, t.1, self.tool == i);
            x += size + gap;
        }
        x += 6.0 * k;
        for (i, c) in COLOURS.iter().enumerate() {
            let b = r(x, bar.cy() - 12.0 * k, 24.0 * k, 24.0 * k);
            let key = id(("snip colour", i));
            a.ui.put(&a.g, key, b.grow(2.0 * k), Act::Tell(10 + i as u32));
            a.g.block(b, 12.0 * k, [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]);
            let lit = a.ui.lit(key) || a.ui.hot(key);
            if self.colour == i || lit {
                a.g.frame(b.grow(3.0 * k), 15.0 * k, 2.0 * k, white(if self.colour == i { 1.0 } else { 0.5 }));
            }
            x += 28.0 * k;
        }
        x += 6.0 * k;
        icon(a, x, UNDO, "undo-2", false);
        x += size + gap;
        icon(a, x, AGAIN, "crop", false);
        x += size + gap + 6.0 * k;
        for (n, name, label) in words {
            let bw = a.g.wide(label, ty) + 46.0 * k;
            let b = r(x, y, bw, size);
            let key = id(("snip button", n));
            a.ui.put(&a.g, key, b, Act::Tell(n)).first = n == SAVE;
            let lit = a.ui.lit(key) || a.ui.hot(key);
            a.g.block(b, 11.0 * k, if lit { accent(0.95) } else { white(0.1) });
            let ink = if lit { on_accent() } else { white(0.96) };
            a.g.icon(name, b.x + 12.0 * k, b.cy() - 9.0 * k, 18.0 * k, 2.0, ink);
            a.g.text(label, b.x + 36.0 * k, b.cy() - 9.5 * k, ty, bw - 36.0 * k, ink);
            x += bw + gap;
        }
        icon(a, x, END, "x", false);
    }
    fn hint(a: &mut App, w: f32, y: f32, k: f32, words: &str) {
        let ty = font(14.0 * k).weight(500);
        let tw = a.g.wide(words, ty);
        let b = r((w - tw) / 2.0 - 20.0 * k, y, tw + 40.0 * k, 40.0 * k);
        a.g.shadow(b, 18.0 * k, 0.4);
        a.g.block(b, 13.0 * k, night(0.92));
        a.g.text(words, b.x + 20.0 * k, b.cy() - 9.5 * k, ty, tw + 8.0 * k, white(0.96));
    }
}

impl View for Snip {
    fn name(&self) -> &'static str {
        "snip"
    }
    fn state(&self) -> String {
        match &self.cut {
            None => format!("choosing, screen {}x{}", self.screen.w, self.screen.h),
            Some(c) => format!("drawing on {}x{}, {} strokes, {:?}", c.w, c.h, self.strokes.len(), TOOLS[self.tool].0),
        }
    }
    fn closing(&self) -> Sound {
        Sound::Cancel
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, k) = (a.g.w, a.g.h, a.dpi);
        let come = glide(a.ui.since(self.since, 0.0, 0.15));
        if let Some(p) = &self.seen {
            a.g.whole(p, r(0.0, 0.0, w, h), 1.0, (0.5, 0.5));
        }
        if self.cut.is_none() {
            a.g.fill(r(0.0, 0.0, w, h), night(0.45 * come));
            if let (Some(f), Some(p)) = (self.from, &self.seen) {
                let b = r(f.0.min(self.to.0), f.1.min(self.to.1), (self.to.0 - f.0).abs(), (self.to.1 - f.1).abs());
                a.g.clip(b);
                a.g.whole(p, r(0.0, 0.0, w, h), 1.0, (0.5, 0.5));
                a.g.unclip();
                a.g.frame(b.grow(1.0), 2.0 * k, 2.0 * k, white(1.0));
                let size = format!("{:.0} × {:.0}", b.w, b.h);
                a.g.text(&size, b.x, (b.y - 24.0 * k).max(4.0), font(13.0 * k).weight(600).digits(), 200.0 * k, white(1.0));
            } else {
                Snip::hint(a, w, 26.0 * k, k, "Drag over what you want.  Click for the whole screen.  Esc ends.");
            }
            return;
        }
        a.g.fill(r(0.0, 0.0, w, h), night(0.82 * come));
        let (b, s) = self.frame(w, h, k);
        a.g.shadow(b, 30.0 * k, 0.6);
        if let Some(p) = &self.shown {
            a.g.whole(p, b, 1.0, (0.5, 0.5));
        }
        if let Some(d) = &self.drawing {
            let alpha = if d.tool == Tool::Marker { 0.45 } else { 1.0 };
            let c = [d.colour[0] as f32 / 255.0, d.colour[1] as f32 / 255.0, d.colour[2] as f32 / 255.0, alpha];
            a.g.clip(b);
            for (p, q) in d.pieces() {
                a.g.line(b.x + p.0 * s, b.y + p.1 * s, b.x + q.0 * s, b.y + q.1 * s, d.width * s, c);
            }
            a.g.unclip();
        }
        self.toolbar(a, w, h, k);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.button(a, n);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let (w, h, k) = (a.g.w, a.g.h, a.dpi);
        if self.cut.is_none() {
            let (sx, sy) = (self.screen.w as f32 / w, self.screen.h as f32 / h);
            match m {
                Mouse::Down(x, y) => (self.from, self.to) = (Some((x, y)), (x, y)),
                Mouse::Move(x, y) => self.to = (x, y),
                Mouse::Up(x, y) => {
                    if let Some(f) = self.from {
                        self.choose(a, (f.0 * sx, f.1 * sy), (x * sx, y * sy));
                    }
                }
            }
            return true;
        }
        let (b, s) = self.frame(w, h, k);
        let at = |x: f32, y: f32| (((x - b.x) / s).within(0.0, b.w / s), ((y - b.y) / s).within(0.0, b.h / s));
        match m {
            Mouse::Down(x, y) if y < h - 84.0 * k => {
                let tool = TOOLS[self.tool].0;
                let width = if tool == Tool::Marker { 22.0 } else { 4.5 } * k / s;
                self.drawing = Some(Stroke { tool, colour: COLOURS[self.colour], width, points: vec![at(x, y)] });
                true
            }
            Mouse::Move(x, y) => {
                let Some(d) = &mut self.drawing else { return false };
                let p = at(x, y);
                if matches!(d.tool, Tool::Pen | Tool::Marker) {
                    d.points.push(p);
                } else {
                    d.points.truncate(1);
                    d.points.push(p);
                }
                true
            }
            Mouse::Up(..) => {
                let Some(d) = self.drawing.take() else { return false };
                // A click alone draws nothing, except a dot with the pen.
                if d.points.len() > 1 || d.tool == Tool::Pen {
                    self.strokes.push(d);
                    self.redraw(a);
                }
                true
            }
            _ => false,
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.cut.is_none() {
            match p.key {
                Key::Esc => self.done(a, END),
                Key::Enter => self.choose(a, (0.0, 0.0), (0.0, 0.0)),
                _ => {}
            }
            return true;
        }
        match p.key {
            Key::Esc => self.done(a, END),
            Key::Char('z') if p.ctrl => self.button(a, UNDO),
            Key::Char('c') if p.ctrl => self.done(a, COPY),
            Key::Char('s') if p.ctrl => self.done(a, SAVE),
            Key::Char('p') if p.ctrl => self.done(a, FLOAT),
            Key::Char('t') if p.ctrl => self.done(a, TRANSLATE),
            Key::Char(c @ '1'..='5') if p.plain() => self.button(a, c as u32 - '1' as u32),
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Enter | Key::Space => return false,
            _ => {}
        }
        true
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, _dy: f32) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    fn grey(w: u32, h: u32) -> Px {
        Px { px: [200, 200, 200, 255].repeat((w * h) as usize), w, h }
    }
    #[test]
    fn words_go_into_the_address() {
        let at = translation("  Guten Tag & tschüss\n");
        assert!(at.ends_with("&text=Guten%20Tag%20%26%20tsch%C3%BCss"), "{at}");
        assert!(translation(&"a".repeat(9000)).len() < 4200);
    }
    #[test]
    fn what_you_draw_lands_in_the_picture() {
        let mut p = grey(100, 60);
        let red = Stroke { tool: Tool::Line, colour: [255, 0, 0], width: 6.0, points: vec![(10.0, 30.0), (90.0, 30.0)] };
        red.bake(&mut p);
        let at = |p: &Px, x: u32, y: u32| p.px[((y * p.w + x) * 4) as usize..][..3].to_vec();
        assert_eq!(at(&p, 50, 30), vec![0, 0, 255], "red, written as blue green red");
        assert_eq!(at(&p, 50, 45), vec![200, 200, 200]);
        let cut = part(&p, (60.0, 40.0), (20.0, 20.0));
        assert_eq!((cut.w, cut.h, cut.px.len()), (40, 20, 40 * 20 * 4));
        assert_eq!(at(&cut, 5, 10), vec![0, 0, 255]);
        // Off the edge, and no size at all: nothing breaks.
        Stroke { tool: Tool::Arrow, colour: [0; 3], width: 4.0, points: vec![(-50.0, -50.0), (500.0, 500.0)] }.bake(&mut p);
        Stroke { tool: Tool::Box, colour: [0; 3], width: 4.0, points: vec![(5.0, 5.0)] }.bake(&mut p);
        assert_eq!(part(&p, (500.0, 500.0), (600.0, 600.0)).w, 1);
    }
}
