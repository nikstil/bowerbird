//! The bird lives on Home: it sits above the category you're on, hops along when you move, and sleeps at night.
//! It only moves for half a second at a time, so it costs nothing while you sit still.
use crate::{
    app::*,
    base::*,
    gfx::{Pic, *},
    ui::*,
};
use std::rc::Rc;

#[derive(Default)]
pub struct Perch {
    /// The bird facing left and facing right.
    looks: [Option<Rc<Pic>>; 2],
    from: usize,
    to: usize,
    since: f64,
    right: bool,
    placed: bool,
}

impl App {
    /// `x_of` says where the middle of a category is drawn, `ground` is where the bird's feet go.
    pub fn draw_perch(&mut self, at: usize, x_of: impl Fn(usize) -> f32, ground: f32) {
        if !self.s.bird_home {
            return;
        }
        let u = self.u;
        let size = self.m(40.0, 58.0);
        if !self.home.perch.placed {
            (self.home.perch.from, self.home.perch.to, self.home.perch.placed) = (at, at, true);
        }
        if self.home.perch.to != at {
            self.home.perch.from = self.home.perch.to;
            self.home.perch.right = at > self.home.perch.to;
            self.home.perch.to = at;
            self.home.perch.since = self.t;
        }
        let hour = self.now.rem_euclid(DAY) / 3600;
        let asleep = !(7..23).contains(&hour);
        let (from, to, since, right) = (self.home.perch.from, self.home.perch.to, self.home.perch.since, self.home.perch.right);
        let k = if from == to { 1.0 } else { self.ui.since(since, 0.0, 0.42) };
        let e = glide(k);
        let x = x_of(from) * (1.0 - e) + x_of(to) * e;
        let up = (k * std::f32::consts::PI).sin() * 34.0 * u;
        let i = right as usize;
        if self.home.perch.looks[i].is_none() {
            let g = &self.g;
            self.home.perch.looks[i] = crate::bower::sprite(192, right).and_then(|p| crate::pics::at_once(g, &p));
        }
        let Some(pic) = self.home.perch.looks[i].clone() else { return };
        // Asleep, it settles down on its feet.
        let high = if asleep && k >= 1.0 { size * 0.8 } else { size };
        let b = r(x - size / 2.0, ground - high - up, size, high);
        self.g.image(&pic, b, 0.0, if asleep { 0.75 } else { 1.0 }, (0.5, 0.5));
        if asleep && k >= 1.0 {
            let z = self.g.words("z  z", font(14.0 * u.max(1.0)).bold(), 80.0 * u);
            self.g.say(&z, b.right() - 2.0 * u, b.y - z.h * 0.6, white(0.6));
        }
    }
}
