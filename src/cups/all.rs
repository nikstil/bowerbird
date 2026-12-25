//! All your games with what you've earned in them, as the second part of the trophy page.
use super::*;
use crate::{app::*, gfx::*, pages::*, pics::*, things::Thing, ui::*};
use std::rc::Rc;

/// A game with its trophies.
pub type Won = (Rc<Thing>, Arc<Cups>);

impl App {
    /// The games you've earned something in, the latest first. What isn't known yet comes in by itself.
    pub fn games_won(&self) -> Vec<Won> {
        let mut l: Vec<Won> = self.things.of(true).filter_map(|t| Some((t.clone(), self.peeks.cups(&t.id)?))).collect();
        l.sort_by_key(|(t, c)| std::cmp::Reverse((c.latest().first().map_or(0, |x| x.when), t.played)));
        l
    }
    /// The two halves of the trophy page. Nothing is drawn if there's only one.
    pub fn cup_halves(&mut self, y: f32, games: bool) -> f32 {
        if !self.things.of(true).any(|t| t.id.starts_with("steam:")) {
            return y;
        }
        self.ui.row = 3;
        let l: Vec<Choice> = vec![
            (Some("app-window"), "This app".into(), !games, Act::Tell(5000)),
            (Some("gamepad-2"), "Your games".into(), games, Act::Tell(5001)),
        ];
        let (edge, w, u) = (self.edge(), self.g.w, self.u);
        y + self.choices("cup halves", edge, y, w - edge * 2.0, &l) + 14.0 * u
    }
    /// Draws the games. y is where the page begins, below its head.
    pub fn draw_games_won(&mut self, body: &mut Body, y: f32, l: &[Won]) {
        let (u, w, h, edge) = (self.u, self.g.w, self.g.h, self.edge());
        let gap = 16.0 * u;
        let room = w - edge * 2.0;
        let cols = (((room + gap) / (self.m(400.0, 520.0) + gap)).floor() as usize).max(1);
        let cw = (room - gap * (cols - 1) as f32) / cols as f32;
        let ch = self.m(120.0, 164.0);
        body.follow(self, h - y);
        let at = body.scroll.step(&mut self.ui, 12.0 * u + l.len().div_ceil(cols) as f32 * (ch + gap) + 104.0 * u - (h - y));
        body.begin(self, y);
        if l.is_empty() {
            let t = font(self.m(15.0, 20.0)).lines(3);
            self.g.text(
                "Steam hasn't kept anything on this computer yet. It does once you've played a game with achievements.",
                edge,
                y + 20.0 * u,
                t,
                room.min(700.0 * u),
                QUIET,
            );
        }
        for (i, (t, c)) in l.iter().enumerate() {
            let top = 12.0 * u + (i / cols) as f32 * (ch + gap);
            let b = r(edge + (i % cols) as f32 * (cw + gap), y + top - at, cw, ch);
            let k = game_key(&t.id);
            self.ui.row = 4 + (i / cols) as u32;
            body.at(k, top, top + ch);
            self.ui.put(&self.g, k, b, Act::Tell(6000 + i as u32)).first = i == 0;
            if b.y > h || b.bottom() < y - 20.0 * u {
                continue;
            }
            self.game_won(k, b, t, c);
        }
    }
    fn game_won(&mut self, k: u64, b: R, t: &Thing, c: &Cups) {
        let u = self.u;
        let hot = self.ui.ease(k ^ 3, (self.ui.hot(k) || self.ui.lit(k)) as u8 as f32, 0.15);
        let rad = 16.0 * u;
        self.card_glass(b, hot, rad);
        let done = c.whole();
        let line = if done { crate::world::rank_colour("platinum") } else { accent(1.0) };
        if done {
            let (mut from, mut to) = (line, line);
            (from[3], to[3]) = (0.2, 0.02);
            self.g.blend(b, rad, (b.x, b.y), (b.right(), b.bottom()), &[(0.0, from), (1.0, to)]);
        }
        let d = b.h - 24.0 * u;
        let cover = r(b.x + 12.0 * u, b.y + 12.0 * u, d * 0.72, d);
        let src = t.cover.clone().unwrap_or(t.art.clone());
        self.art(&src, Size::Tile, cover, 9.0 * u, (0.5, 0.2));
        let x = cover.right() + 18.0 * u;
        let wide = b.right() - x - 18.0 * u;
        let small = font(self.m(12.0, 16.0));
        let name = self.g.words(&t.title, font(self.m(15.0, 21.0)).weight(600), wide);
        let foot = small.size * 1.33;
        let bh = self.m(4.0, 6.0);
        let gap = 9.0 * u;
        let mut y = b.cy() - (name.h + foot * 2.0 + bh + gap * 3.0) / 2.0;
        self.g.say(&name, x, y, white(1.0));
        y += name.h + gap * 0.4;
        let latest = c
            .latest()
            .first()
            .map_or("Nothing earned yet".to_string(), |x| format!("{}, {}", x.name, crate::media::day_said(x.when, self.now)));
        self.g.text(&latest, x, y, small, wide, QUIET);
        y += foot + gap * 1.2;
        self.g.block(r(x, y, wide, bh), bh, white(0.14));
        let part = self.ui.ease_from(k ^ 9, 0.0, c.part(), 0.6);
        if part > 0.0 {
            self.g.block(r(x, y, (wide * part).max(bh), bh), bh, line);
        }
        y += bh + gap;
        let said = if done { format!("All {}", c.all.len()) } else { format!("{} of {}", c.earned(), c.all.len()) };
        self.g.text(&said, x, y, small.weight(600).digits(), wide, white(0.95));
        let mut right = b.right() - 18.0 * u;
        for (n, rank) in c.ranks().into_iter().zip(["gold", "silver", "bronze"]).rev().filter(|x| x.0 > 0) {
            let n = n.to_string();
            let w = self.g.wide(&n, small.digits());
            self.g.text(&n, right - w, y, small.digits(), w + 2.0, white(0.9));
            let s = small.size;
            right -= w + s + 5.0 * u;
            self.g.icon("trophy", right, y + (foot - s) / 2.0, s, 2.0, crate::world::rank_colour(rank));
            right -= 12.0 * u;
        }
        self.ring(k, b, rad);
    }
}
pub fn game_key(game: &str) -> u64 {
    id(("game won", game))
}
/// "113 trophies in 4 games, 2 of them finished"
pub fn said(l: &[Won]) -> String {
    let n: usize = l.iter().map(|x| x.1.earned()).sum();
    let done = l.iter().filter(|x| x.1.whole()).count();
    let mut t = format!(
        "{} in {}",
        amount(n, "trophy").replace("trophys", "trophies"),
        amount(l.iter().filter(|x| x.1.earned() > 0).count(), "game")
    );
    if done > 0 {
        t += &format!(", {done} finished");
    }
    t
}
