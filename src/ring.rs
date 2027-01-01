//! The ring menu: hold L2 and push the right stick, or press Ctrl+Q, and pick one of eight things you use.
use crate::{app::*, gfx::*, home::Item, sounds::Sound, ui::*};

pub struct Ring {
    items: Vec<Item>,
    at: usize,
    /// Opened with the controller: letting go picks.
    held: bool,
}

impl App {
    /// Up to eight things: what you pinned, then the tools you open most, so they stay where your thumb knows them, then what you used last.
    pub fn ring_items(&self) -> Vec<Item> {
        let mut ids: Vec<&str> = self.s.pinned.iter().map(String::as_str).collect();
        ids.truncate(5);
        let often: Vec<String> = self
            .most_used()
            .into_iter()
            .filter(|k| self.s.tool_uses.get(*k).is_some_and(|n| *n > 1))
            .take(4)
            .map(|k| format!("tool:{k}"))
            .collect();
        ids.extend(often.iter().map(String::as_str));
        ids.extend(self.s.opened.iter().map(|o| o.0.as_str()));
        ids.extend(["tool:sketch", "tool:focus", "tool:calendar", "tool:browser", "tool:boards", "tool:today", "tool:snip", "tool:plan"]);
        let mut out: Vec<Item> = vec![];
        for id_ in ids {
            if out.len() == 8 {
                break;
            }
            if out.iter().any(|i| i.id == id_) {
                continue;
            }
            if let Some(i) = self.item_of(id_).or_else(|| id_.strip_prefix("tool:").and_then(|k| self.tool_item(k))) {
                out.push(i);
            }
        }
        out
    }
    pub fn open_ring(&mut self, held: bool) {
        if self.top_view().is_some_and(|v| v.name() == "ring") {
            return self.close(false);
        }
        let items = self.ring_items();
        if items.is_empty() || !self.sheet_fits() {
            return;
        }
        self.s.add("ring");
        self.open(Ring { items, at: 0, held });
    }
    pub fn ring_open(&self) -> bool {
        self.top_view().is_some_and(|v| v.name() == "ring")
    }
    /// The right stick, while the ring is open (or L2 is held, which opens it).
    pub fn ring_aim(&mut self, x: f32, y: f32) {
        if x.abs().max(y.abs()) < 0.5 {
            return;
        }
        if !self.ring_open() {
            self.open_ring(true);
        }
        let moved = self.with_view(|r: &mut Ring, _| {
            let turn = x.atan2(-y) / std::f32::consts::TAU;
            let i = ((turn.rem_euclid(1.0) * 8.0).round() as usize % 8).min(r.items.len() - 1);
            std::mem::replace(&mut r.at, i) != i
        });
        if moved == Some(true) {
            self.sound(Sound::Move);
        }
    }
    /// L2 was let go.
    pub fn ring_release(&mut self) {
        if self.ring_open()
            && let Some(Some(item)) = self.with_view(|r: &mut Ring, _| r.held.then(|| r.items[r.at].clone()))
        {
            self.ring_go(item);
        }
    }
    fn ring_go(&mut self, item: Item) {
        self.close(true);
        self.settle();
        self.open_item(&item);
    }
}

impl View for Ring {
    fn name(&self) -> &'static str {
        "ring"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let n = self.items.len();
        let was = self.at;
        match p.key {
            Key::Right => self.at = (self.at + 1) % n,
            Key::Left => self.at = (self.at + n - 1) % n,
            Key::Up => self.at = 0,
            Key::Down => self.at = (n / 2).min(n - 1),
            Key::Enter | Key::Space => {
                a.ring_go(self.items[self.at].clone());
            }
            Key::Char(c @ '1'..='8') => {
                let i = c as usize - '1' as usize;
                if i < n {
                    a.ring_go(self.items[i].clone());
                }
            }
            _ => return false,
        }
        if was != self.at {
            a.sound(Sound::Move);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (k, w, h) = (a.px(), a.g.w, a.g.h);
        let n = self.items.len();
        let (cx, cy) = (w / 2.0, h / 2.0);
        let radius = (230.0 * k).min(h / 2.0 - 90.0 * k);
        let tile = 104.0 * k;
        a.g.dot(cx, cy, radius + tile * 0.72, night(0.55));
        let all = radius + tile * 0.72;
        a.ui.cover(&a.g, r(cx - all, cy - all, all * 2.0, all * 2.0));
        for (i, item) in self.items.iter().enumerate() {
            let turn = i as f32 / 8.0 * std::f32::consts::TAU;
            let (x, y) = (cx + turn.sin() * radius, cy - turn.cos() * radius);
            let on = i == self.at;
            let s = if on { tile * 1.18 } else { tile };
            let b = r(x - s / 2.0, y - s / 2.0, s, s);
            let key = id(("ring", i));
            a.ui.row = 1 + i as u32;
            let go = item.clone();
            a.ui.put(&a.g, key, b, act(move |a| a.ring_go(go.clone()))).mouse_only = true;
            if a.ui.hot(key) {
                self.at = i;
            }
            a.g.shadow(b.moved(0.0, 5.0 * k), 18.0 * k, 0.4);
            let face = Item { named: false, ..item.clone() };
            a.draw_face(&face, b, 18.0 * k, if on { 1.0 } else { 0.0 });
            if on {
                a.tile_ring(b, 18.0 * k, true, 1.0);
            }
            let num = a.g.words(&(i + 1).to_string(), font(12.0 * k).digits(), 40.0 * k);
            a.g.say(&num, b.x + 6.0 * k, b.y + 4.0 * k, white(0.6));
        }
        let item = &self.items[self.at.min(n - 1)];
        let name = a.g.words(&item.title, font(22.0 * k).bold().centre(), radius * 1.4);
        a.g.say(&name, cx - radius * 0.7, cy - name.h, white(1.0));
        let what = a.g.words(&item.label, font(14.0 * k).centre(), radius * 1.4);
        a.g.say(&what, cx - radius * 0.7, cy + 6.0 * k, white(0.6));
    }
    fn state(&self) -> String {
        format!("ring on {} of {}: {}", self.at + 1, self.items.len(), self.items.get(self.at).map_or("", |i| i.title.as_str()))
    }
}
