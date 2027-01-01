//! Home the way other consoles did it: blades side by side, a grid, or one row of big tiles.
use crate::{app::*, gfx::*, sounds::Sound, ui::*};

pub const STYLES: [&str; 4] = ["Cross", "Blades", "Grid", "Row"];
const COLUMNS: usize = 5;

impl App {
    /// Enter on a category: Settings and Close have their own ways in.
    pub fn open_category(&mut self) {
        match self.cat().to_string().as_str() {
            crate::cross::SETTINGS => self.open_settings(),
            crate::cross::CLOSE => self.ask_to_close(),
            c => self.show_tab(c),
        }
    }
    fn to_place(&mut self, i: usize) {
        if i == self.home.cross.at {
            return self.open_category();
        }
        self.sound(Sound::Move);
        self.to_cat(i);
    }
    /// Keys on a Home that isn't the cross. None: not one of these keys.
    pub fn key_homes(&mut self, p: Press) -> Option<bool> {
        let (n, at) = (self.home.cross.cats.len(), self.home.cross.at);
        if n == 0 || !p.plain() && !p.pad {
            return None;
        }
        let grid = self.s.home_style == 2;
        let to = match p.key {
            Key::Left => at.checked_sub(1),
            Key::Right => (at + 1 < n).then_some(at + 1),
            Key::Up if grid => at.checked_sub(COLUMNS),
            Key::Down if grid => (at / COLUMNS < (n - 1) / COLUMNS).then(|| (at + COLUMNS).min(n - 1)),
            Key::Enter => {
                self.sound(Sound::Open);
                self.open_category();
                return Some(true);
            }
            Key::Up | Key::Down => return Some(true),
            _ => return None,
        };
        match to {
            Some(i) => {
                self.sound(Sound::Move);
                self.to_cat(i);
            }
            None => self.sound(Sound::End),
        }
        Some(true)
    }
    pub fn draw_homes(&mut self) {
        let (u, w, h, edge) = (self.u, self.g.w, self.g.h, self.edge());
        let cats = self.home.cross.cats.clone();
        let (n, at) = (cats.len(), self.home.cross.at.min(cats.len().saturating_sub(1)));
        if n == 0 {
            return;
        }
        self.draw_top();
        let top = self.top_y() + self.m(34.0, 44.0) + 34.0 * u;
        let low = h - 90.0 * u;
        self.ui.row = 3;
        // The keys move along the categories, so the ring belongs on the one you're on.
        if self.views.is_empty() {
            self.ui.want = Some(id(("homes", at)));
        }
        let slide = self.ui.ease(id("homes at"), at as f32, 0.16);
        match self.s.home_style {
            1 => self.draw_blades(&cats, at, edge, top, w - edge * 2.0, low - top),
            2 => {
                let rows = n.div_ceil(COLUMNS);
                let gap = 16.0 * u;
                let tw = (w - edge * 2.0 - gap * (COLUMNS as f32 - 1.0)) / COLUMNS as f32;
                let th = ((low - top - gap * (rows as f32 - 1.0)) / rows as f32).min(tw * 0.72);
                let y0 = top + (low - top - th * rows as f32 - gap * (rows as f32 - 1.0)) / 2.0;
                for (i, c) in cats.iter().enumerate() {
                    let b = r(edge + (i % COLUMNS) as f32 * (tw + gap), y0 + (i / COLUMNS) as f32 * (th + gap), tw, th);
                    self.home_tile(c, i, i == at, b);
                }
            }
            _ => {
                let (small, big, gap) = (150.0 * u, 250.0 * u, 20.0 * u);
                // The one you're on stays a third of the way in, and the row goes by under it.
                let x0 = w * 0.32 - slide * (small + gap);
                for (i, c) in cats.iter().enumerate() {
                    let near = (1.0 - (i as f32 - slide).abs()).max(0.0);
                    let size = small + (big - small) * near;
                    let x =
                        x0 + i as f32 * (small + gap) + if i as f32 > slide { (big - small) * (i as f32 - slide).min(1.0) } else { 0.0 };
                    let y = top + (low - top) * 0.45 - size / 2.0;
                    if x + size > 0.0 && x < w {
                        self.home_tile(c, i, i == at, r(x, y, size, size));
                    }
                }
            }
        }
        if self.views.is_empty() {
            let hints = self.home_hints();
            self.draw_hints(&hints);
        }
    }
    /// A category as a tile: its sign, its name and, when you're on it, what's in it.
    fn home_tile(&mut self, cat: &str, i: usize, on: bool, b: R) {
        let (k, key) = (self.u, id(("homes", i)));
        self.ui.put(&self.g, key, b, act(move |a| a.to_place(i))).first = on;
        let hot = self.ui.ease(key ^ 7, self.ui.hot(key) as u8 as f32, 0.12);
        let lit = self.ui.ease(key ^ 9, on as u8 as f32, 0.2);
        self.g.shadow(b.moved(0.0, 6.0 * k), 22.0 * k, 0.35);
        self.g.block(b, 18.0 * k, night(0.55));
        self.g.block(b, 18.0 * k, accent(0.72 * lit));
        self.g.block(b, 18.0 * k, white(0.08 + 0.08 * hot));
        let ink = if on { on_accent() } else { white(1.0) };
        let icon = (b.h * 0.3).min(72.0 * k);
        let sign = self.cat_icon(cat);
        self.g.icon(sign, b.x + 20.0 * k, b.y + 20.0 * k, icon, 1.6, ink);
        let name = self.g.words(cat, font(if b.h > 180.0 * k { 24.0 } else { 17.0 } * k).bold(), b.w - 40.0 * k);
        self.g.say(&name, b.x + 20.0 * k, b.bottom() - 22.0 * k - name.h, ink);
        if on {
            self.tile_ring(b, 18.0 * k, self.ui.is(key), 1.0);
        }
    }
    /// Upright panels side by side. The open one shows the first things in it.
    fn draw_blades(&mut self, cats: &[String], at: usize, x: f32, y: f32, wide: f32, high: f32) {
        let (k, n) = (self.u, cats.len());
        let gap = 6.0 * k;
        let open = (wide * 0.36).max(280.0 * k);
        let shut = (wide - open - gap * (n as f32 - 1.0)) / (n as f32 - 1.0).max(1.0);
        let mut left = x;
        for (i, c) in cats.iter().enumerate() {
            let grow = self.ui.ease(id(("blade", i)), (i == at) as u8 as f32, 0.18);
            let bw = shut + (open - shut) * grow;
            let b = r(left, y, bw, high);
            left += bw + gap;
            let key = id(("homes", i));
            self.ui.put(&self.g, key, b, act(move |a| a.to_place(i))).first = i == at;
            let hot = self.ui.hot(key);
            self.g.shadow(b.moved(0.0, 6.0 * k), 22.0 * k, 0.3);
            self.g.block(b, 16.0 * k, night(0.6));
            self.g.block(b, 16.0 * k, accent(0.16 * grow));
            self.g.block(b, 16.0 * k, white(if hot { 0.13 } else { 0.05 + (i % 2) as f32 * 0.04 }));
            let size = shut.min(46.0 * k) * 0.72;
            let sign = self.cat_icon(c);
            self.g.icon(sign, if i == at { b.x + 24.0 * k } else { b.cx() - size / 2.0 }, b.y + 24.0 * k, size, 1.6, white(1.0));
            if i == at && grow > 0.6 {
                let title = self.g.words(c, font(30.0 * k).bold(), bw - 48.0 * k);
                self.g.say(&title, b.x + 24.0 * k, b.y + 40.0 * k + size, white(grow));
                let list = self.blade_list(c);
                let mut ly = b.y + 100.0 * k + size;
                for line in &list {
                    if ly > b.bottom() - 70.0 * k {
                        break;
                    }
                    let t = self.g.words(line, font(16.0 * k), bw - 48.0 * k);
                    self.g.say(&t, b.x + 24.0 * k, ly, white(0.85 * grow));
                    ly += 34.0 * k;
                }
                self.tile_ring(b, 16.0 * k, self.ui.is(key), 1.0);
            }
        }
    }
    fn blade_list(&mut self, cat: &str) -> Vec<String> {
        if self.home.peek.0 != cat || self.home.peek.2 != self.edits {
            let list = self.options_for(cat, None).into_iter().filter(|i| i.title != "Overview").take(12).map(|i| i.title).collect();
            self.home.peek = (cat.to_string(), list, self.edits);
        }
        self.home.peek.1.clone()
    }
}
