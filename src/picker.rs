//! A colour of your own, from a square: how strong from left to right, how bright from bottom to top, and every hue on a strip beside it.
use crate::{
    app::*,
    base::Within,
    colours::{Rgb, hex, ink_on, paint_of, parse},
    gfx::*,
    pics::{Px, at_once},
    ui::*,
    wheel::{from_hsv, hsv},
};
use std::rc::Rc;

const TAKE: u32 = 1;
const TYPE: u32 = 2;
const SCREEN: u32 = 3;

type Done = Rc<dyn Fn(&mut App, Rgb)>;

pub struct Picker {
    title: String,
    h: f32,
    s: f32,
    v: f32,
    begun: bool,
    /// What the mouse holds: 1 the square, 2 the strip.
    held: u8,
    square: R,
    strip: R,
    field: Option<(u16, Rc<Pic>)>,
    hues: Option<Rc<Pic>>,
    /// The newest colour taken from the screen when this opened, to know when a new one comes back.
    seen: Option<String>,
    done: Done,
}

/// The square for one hue, BGRA. In the shape of the box it fills (w by h), or it would be cut to fit.
fn square_of(hue: f32, w: usize, h: usize) -> Px {
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let c = from_hsv(hue, x as f32 / (w - 1) as f32, 1.0 - y as f32 / (h - 1) as f32);
            px.extend_from_slice(&[c[2], c[1], c[0], 255]);
        }
    }
    Px { px, w: w as u32, h: h as u32 }
}
fn strip_of(w: usize, h: usize) -> Px {
    let mut px = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let c = from_hsv(y as f32 * 359.0 / (h - 1) as f32, 1.0, 1.0);
        for _ in 0..w {
            px.extend_from_slice(&[c[2], c[1], c[0], 255]);
        }
    }
    Px { px, w: w as u32, h: h as u32 }
}

impl App {
    pub fn open_picker(&mut self, title: &str, start: Rgb, done: impl Fn(&mut App, Rgb) + 'static) {
        let (h, s, v) = hsv(start);
        let seen = self.s.picked.first().cloned();
        self.open(Picker {
            title: title.into(),
            h,
            s,
            v,
            begun: false,
            held: 0,
            square: R::default(),
            strip: R::default(),
            field: None,
            hues: None,
            seen,
            done: Rc::new(done),
        });
    }
}

impl Picker {
    fn colour(&self) -> Rgb {
        from_hsv(self.h, self.s, self.v)
    }
    fn set(&mut self, c: Rgb) {
        (self.h, self.s, self.v) = hsv(c);
    }
    fn pull(&mut self, x: f32, y: f32) {
        match self.held {
            1 => {
                self.s = ((x - self.square.x) / self.square.w.max(1.0)).within(0.0, 1.0);
                self.v = 1.0 - ((y - self.square.y) / self.square.h.max(1.0)).within(0.0, 1.0);
            }
            2 => self.h = ((y - self.strip.y) / self.strip.h.max(1.0)).within(0.0, 1.0) * 359.0,
            _ => {}
        }
    }
    fn type_it(&self, a: &mut App) {
        let now = hex(self.colour());
        a.open(Form::new("picker code", "Type a colour", "Use it").icon("pipette").fill("Such as #FFB866", &now, 1).all_chosen().save(
            |a, f| {
                let c = parse(f.text(0)).ok_or("That isn't a colour yet: six letters and digits after a #.")?;
                a.with_view::<Picker, _>(|p, _| p.set(c));
                Ok(())
            },
        ));
    }
}
use crate::boxes::Form;

impl View for Picker {
    fn name(&self) -> &'static str {
        "picker"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!("{} {}", self.title, hex(self.colour()))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
    fn draw(&mut self, a: &mut App) {
        // A colour taken from the screen meanwhile.
        let newest = a.s.picked.first().cloned();
        if newest != self.seen {
            if let Some(c) = newest.as_deref().and_then(parse) {
                self.set(c);
            }
            self.seen = newest;
        }
        let k = a.px();
        let pad = 26.0 * k;
        let w = (460.0 * k).min(a.g.w - 32.0 * k);
        let side = (300.0 * k).min(a.g.h - 260.0 * k).max(120.0 * k).min(w - pad * 2.0 - 48.0 * k);
        let h = side + 190.0 * k;
        let b = r((a.g.w - w) / 2.0, (a.g.h - h) / 2.0, w, h);
        a.panel(b, 24.0 * k);
        let x = b.x + pad;
        a.g.text(&self.title, x, b.y + pad - 4.0 * k, font(21.0 * k).bold(), w - pad * 2.0, white(1.0));
        let top = b.y + pad + 40.0 * k;
        let strip_w = 26.0 * k;
        self.square = r(x, top, w - pad * 2.0 - strip_w - 18.0 * k, side);
        self.strip = r(self.square.right() + 18.0 * k, top, strip_w, side);
        let hue = self.h.round() as u16;
        if self.field.as_ref().is_none_or(|f| f.0 != hue) {
            self.field = at_once(&a.g, &square_of(hue as f32, 200, (200.0 * side / self.square.w) as usize)).map(|p| (hue, p));
        }
        if self.hues.is_none() {
            self.hues = at_once(&a.g, &strip_of(strip_w as usize, side as usize));
        }
        if let Some((_, p)) = &self.field {
            a.g.image(p, self.square, 12.0 * k, 1.0, (0.5, 0.5));
        }
        if let Some(p) = &self.hues {
            a.g.image(p, self.strip, strip_w / 2.0, 1.0, (0.5, 0.5));
        }
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(id("picker square"));
        }
        a.ui.row = 1;
        for (key, q) in [(id("picker square"), self.square), (id("picker strip"), self.strip)] {
            a.ui.put(&a.g, key, q, Act::None);
            if a.ui.is(key) && a.ui.keys {
                a.g.frame(q.grow(5.0 * k), 14.0 * k, 2.0 * k, white(0.9));
            }
        }
        let c = self.colour();
        let at = (self.square.x + self.s * self.square.w, self.square.y + (1.0 - self.v) * self.square.h);
        a.g.ring(at.0, at.1, 11.0 * k, 4.0 * k, night(0.55));
        a.g.dot(at.0, at.1, 9.0 * k, paint_of(c));
        a.g.ring(at.0, at.1, 10.0 * k, 2.0 * k, white(1.0));
        let hy = self.strip.y + self.h / 359.0 * self.strip.h;
        let knob = r(self.strip.x - 4.0 * k, hy - 5.0 * k, strip_w + 8.0 * k, 10.0 * k);
        a.g.frame(knob, 5.0 * k, 3.0 * k, white(1.0));
        // What it is now, and what to do with it.
        let y = self.square.bottom() + 18.0 * k;
        let chip = r(x, y, 118.0 * k, 44.0 * k);
        a.g.block(chip, 12.0 * k, paint_of(c));
        let t = a.g.words(&hex(c), font(16.0 * k).weight(700).centre(), chip.w);
        a.g.say(&t, chip.x, chip.cy() - t.h / 2.0, ink_on(c));
        let y = chip.bottom() + 16.0 * k;
        let gap = 10.0 * k;
        let bw = (w - pad * 2.0 - gap * 2.0) / 3.0;
        a.ui.row = 2;
        for (i, (label, icon, main, n)) in
            [("Take it", "check", true, TAKE), ("Type it", "keyboard", false, TYPE), ("From screen", "pipette", false, SCREEN)]
                .into_iter()
                .enumerate()
        {
            a.small(id(("picker", i)), r(x + i as f32 * (bw + gap), y, bw, 42.0 * k), label, Some(icon), main, Act::Tell(n));
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            TAKE => {
                a.close(false);
                let (done, c) = (self.done.clone(), self.colour());
                done(a, c);
            }
            TYPE => self.type_it(a),
            SCREEN => a.pick_colour(),
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let step = if p.shift { 0.1 } else { 0.02 };
        let turn = if p.shift { 24.0 } else { 6.0 };
        let square = a.ui.is(id("picker square"));
        let strip = a.ui.is(id("picker strip"));
        match p.key {
            Key::Left if square && self.s > 0.0 => self.s = (self.s - step).max(0.0),
            Key::Right if square && self.s < 1.0 => self.s = (self.s + step).min(1.0),
            Key::Up if square => self.v = (self.v + step).min(1.0),
            Key::Down if square && self.v > 0.0 => self.v = (self.v - step).max(0.0),
            Key::Up if strip && self.h > 0.0 => self.h = (self.h - turn).max(0.0),
            Key::Down if strip && self.h < 359.0 => self.h = (self.h + turn).min(359.0),
            Key::PageUp => self.h = (self.h - turn).rem_euclid(360.0),
            Key::PageDown => self.h = (self.h + turn).rem_euclid(360.0),
            _ => return false,
        }
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                self.held = if self.square.grow(6.0).has(x, y) {
                    1
                } else if self.strip.grow(6.0).has(x, y) {
                    2
                } else {
                    0
                };
                if self.held == 0 {
                    return false;
                }
                a.ui.set(id(if self.held == 1 { "picker square" } else { "picker strip" }));
                self.pull(x, y);
                true
            }
            Mouse::Move(x, y) if self.held != 0 => {
                self.pull(x, y);
                true
            }
            Mouse::Up(..) if self.held != 0 => {
                self.held = 0;
                true
            }
            _ => false,
        }
    }
}
