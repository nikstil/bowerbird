//! Keep any program's window above the others, such as a reference picture over Photoshop.
use crate::{app::*, gfx::*, pages::*, sounds::Sound, ui::*};
use std::collections::HashSet;

const PICK: u32 = 100;
const KEY: u32 = 50;
const KEYS: [&str; 4] = ["", "Ctrl+Alt+T", "Ctrl+Alt+O", "Ctrl+Alt+Up"];
const ALL_OFF: u32 = 1;
const AGAIN: u32 = 2;

#[derive(Default)]
pub struct TopPage {
    list: Vec<crate::pc::Open>,
    held: HashSet<isize>,
    begun: bool,
    body: Body,
}
impl TopPage {
    fn read(&mut self, a: &mut App) {
        self.list = a.os.windows_open();
        for o in &self.list {
            if a.os.is_on_top(o.window) {
                self.held.insert(o.window);
            }
        }
        self.held.retain(|w| self.list.iter().any(|o| o.window == *w));
    }
}
impl View for TopPage {
    fn name(&self) -> &'static str {
        "ontop"
    }
    fn state(&self) -> String {
        let l: Vec<String> =
            self.list.iter().map(|o| format!("{}{}", o.title, if self.held.contains(&o.window) { " (on top)" } else { "" })).collect();
        l.join("; ")
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Keep on top"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.read(a);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("repeat"), "Look again".to_string(), Act::Tell(AGAIN))];
        if !self.held.is_empty() {
            buttons.push((Some("minimize-2"), "Let them all go".to_string(), Act::Tell(ALL_OFF)));
        }
        let mut y = a.page_head("Keep on top", "", buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = (w - edge * 2.0).min(1100.0 * u);
        a.g.text(
            "Press a window to keep it above everything else. Press it again to let it go.",
            edge,
            y,
            font(a.m(14.0, 18.0)),
            wide,
            QUIET,
        );
        y += a.m(32.0, 42.0);
        a.g.text("Or choose one key that does it to whatever window is in front:", edge, y, font(a.m(13.0, 17.0)), wide, white(0.8));
        y += a.m(24.0, 32.0);
        let keys: Vec<String> = KEYS.iter().map(|k| if k.is_empty() { "None".into() } else { k.replace('+', " + ") }).collect();
        let on = KEYS.iter().position(|k| *k == a.s.ontop_key).unwrap_or(0);
        y = crate::lore::pages::chips(a, "ontop key", edge, y, wide, &keys, on, KEY, 4);
        if self.list.is_empty() {
            a.g.text("No other windows are open.", edge, y, font(a.m(15.0, 20.0)), wide, white(0.9));
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let each = a.m(54.0, 70.0);
        let gap = 8.0 * u;
        for (i, o) in self.list.iter().enumerate() {
            let cy = top + i as f32 * (each + gap);
            let row = r(edge, cy, wide, each);
            let key = id(("ontop", o.window));
            a.ui.row = 20 + i as u32;
            a.ui.put(&a.g, key, row, Act::Tell(PICK + i as u32));
            self.body.at(key, cy - top, cy - top + each + gap);
            if cy > h || row.bottom() < y - each {
                continue;
            }
            let on = self.held.contains(&o.window);
            let back = if on { accent(if a.ui.lit(key) { 0.36 } else { 0.24 }) } else { white(if a.ui.lit(key) { 0.13 } else { 0.06 }) };
            a.g.block(row, 10.0 * u, back);
            let s = a.m(20.0, 26.0);
            a.g.icon(if on { "pin" } else { "app-window" }, edge + 16.0 * u, cy + (each - s) / 2.0, s, 1.8, white(0.9));
            let tx = edge + 28.0 * u + s;
            a.g.text(&o.title, tx, cy + a.m(9.0, 12.0), font(a.m(14.0, 18.0)).weight(600), row.right() - tx - 14.0 * u, white(0.97));
            a.g.text(&o.name, tx, cy + a.m(29.0, 39.0), font(a.m(12.0, 15.0)), row.right() - tx - 14.0 * u, QUIET);
            a.ring(key, row, 10.0 * u);
        }
        let all = self.list.len() as f32 * (each + gap);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            AGAIN => self.read(a),
            ALL_OFF => {
                for w in std::mem::take(&mut self.held) {
                    a.os.keep_on_top(w, false);
                }
                a.sound(Sound::Tick);
            }
            n if n >= PICK => {
                let Some(o) = self.list.get((n - PICK) as usize).cloned() else { return };
                let on = !self.held.contains(&o.window);
                if a.os.keep_on_top(o.window, on) {
                    if on {
                        self.held.insert(o.window);
                    } else {
                        self.held.remove(&o.window);
                    }
                    a.sound(Sound::Tick);
                } else {
                    a.toasts.problem("That window can't be changed. It may be running as administrator.");
                }
            }
            n if n >= KEY => {
                a.s.ontop_key = KEYS.get((n - KEY) as usize).copied().unwrap_or("").into();
                a.s.dirty = true;
                a.asks.push("hotkey");
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}
