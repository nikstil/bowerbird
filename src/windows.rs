//! Every open window of other programs as a card with its picture: to switch to it, or to close it.
use crate::{
    app::*,
    gfx::*,
    pages::{Body, page_key},
    pc::Open,
    pics::*,
    sounds::Sound,
    ui::*,
};
use std::{collections::HashMap, rc::Rc, sync::mpsc};

#[derive(Default)]
pub struct Windows {
    body: Body,
    begun: bool,
    list: Vec<Open>,
    pictures: HashMap<isize, Rc<Pic>>,
    door: Option<mpsc::Receiver<(isize, Px)>>,
    /// When the list is read again, because a window was asked to close.
    again: f64,
    /// Choosing two to put side by side: none yet, or the left one.
    pairing: Option<Option<isize>>,
}
const PAIR: u32 = u32::MAX;
fn key_of(o: &Open) -> u64 {
    id(("window", o.window))
}
impl App {
    pub fn open_windows(&mut self) {
        self.s.add("windows");
        self.page(Windows::default());
    }
}
impl Windows {
    fn read(&mut self, a: &mut App) {
        self.list = a.os.windows_open();
        // Taking pictures of windows can take a while, so it happens beside everything else.
        let todo: Vec<isize> = self.list.iter().filter(|o| !o.small && !self.pictures.contains_key(&o.window)).map(|o| o.window).collect();
        if todo.is_empty() || !a.os.real {
            return;
        }
        let (say, door) = mpsc::channel();
        let wake = a.wake.clone();
        self.door = Some(door);
        std::thread::spawn(move || {
            for w in todo {
                if let Some(p) = crate::pc::picture_of(w, 760) {
                    if say.send((w, p)).is_err() {
                        return;
                    }
                    wake();
                }
            }
        });
    }
    fn pair(&mut self, a: &mut App) {
        if self.list.len() < 2 {
            return a.toasts.problem("It takes two open windows to put side by side.");
        }
        self.pairing = if self.pairing.is_some() { None } else { Some(None) };
        a.sound(Sound::Select);
        if self.pairing.is_some() {
            a.ui.want = self.list.first().map(key_of);
        }
    }
    fn close_one(&mut self, a: &mut App) {
        let Some(o) = self.list.iter().find(|o| key_of(o) == a.ui.focus) else { return a.sound(Sound::End) };
        a.os.close_window(o.window);
        a.sound(Sound::Close);
        self.again = a.t + 0.5;
    }
}
impl View for Windows {
    fn name(&self) -> &'static str {
        "windows"
    }
    fn state(&self) -> String {
        self.list.iter().map(|o| format!("{}: {}", o.name, o.title)).collect::<Vec<_>>().join(" | ")
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        if self.list.is_empty() {
            vec![(Cap::Back, "Back")]
        } else if let Some(left) = self.pairing {
            vec![(Cap::Open, if left.is_none() { "This one on the left" } else { "This one on the right" }), (Cap::Back, "Back")]
        } else {
            vec![(Cap::Open, "Switch to it"), (Cap::Tick, "Close it"), (Cap::Back, "Back")]
        }
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain() && p.key == Key::Char('s') {
            self.pair(a);
            return true;
        }
        if p.key == Key::Esc && self.pairing.take().is_some() {
            a.sound(Sound::Close);
            return true;
        }
        if p.plain() && (p.key == Key::Char('x') || p.key == Key::Delete) {
            self.close_one(a);
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == PAIR {
            return self.pair(a);
        }
        let Some(o) = self.list.get(n as usize) else { return };
        match self.pairing {
            Some(None) => {
                self.pairing = Some(Some(o.window));
                return a.sound(Sound::Select);
            }
            Some(Some(left)) => {
                if left == o.window {
                    self.pairing = Some(None);
                    return a.sound(Sound::Close);
                }
                a.sound(Sound::Open);
                let ok = a.os.side_by_side(left, o.window);
                a.s.add("split");
                a.close(true);
                if !ok {
                    a.toasts.problem("One of them wouldn't move. Programs running as administrator can't be moved.");
                }
                return;
            }
            None => {}
        }
        a.sound(Sound::Open);
        a.os.switch_to(o.window);
        a.close(true);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            self.read(a);
            a.ui.want = Some(self.list.first().map_or(id("page back"), key_of));
        }
        if self.again > 0.0 {
            if a.t >= self.again {
                self.again = 0.0;
                self.read(a);
            } else {
                a.ui.wake_at(self.again);
            }
        }
        while let Some(Ok((k, p))) = self.door.as_ref().map(|d| d.try_recv()) {
            if let Some(p) = at_once(&a.g, &p) {
                self.pictures.insert(k, p);
            }
        }
        a.ui.fallback = self.list.first().map_or(id("page back"), key_of);
        let n = self.list.len();
        let buttons = if n < 2 {
            vec![]
        } else {
            let label = if self.pairing.is_some() { "Cancel" } else { "Side by side" };
            vec![(Some("columns-2"), label.to_string(), Act::Tell(PAIR))]
        };
        let y = a.page_head("Open windows", &if n == 0 { String::new() } else { n.to_string() }, buttons);
        if n == 0 {
            a.g.text("No other program has a window open.", edge, y + 8.0 * u, font(a.m(15.0, 20.0)), w - edge * 2.0, QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        let gap = 20.0 * u;
        let wide = w - edge * 2.0;
        let cols = ((wide + gap) / (a.m(230.0, 330.0) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let foot = a.m(44.0, 58.0);
        let ch = cw * 0.6 + foot;
        let all = n.div_ceil(cols) as f32 * (ch + gap) + 80.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        for (i, o) in self.list.iter().enumerate() {
            let key = key_of(o);
            let b = r(edge + (i % cols) as f32 * (cw + gap), y + 6.0 * u + (i / cols) as f32 * (ch + gap) - at, cw, ch);
            self.body.at(key, b.y - y + at, b.bottom() - y + at);
            a.ui.row = 10 + (i / cols) as u32;
            a.ui.put(&a.g, key, b, Act::Tell(i as u32));
            if b.bottom() < y - 20.0 * u || b.y > h {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let (lx, ly) = a.leans(key, b);
            a.g.save();
            if lx != 0.0 || ly != 0.0 {
                a.g.lean(b.cx(), b.cy(), lx * 0.6, ly * 0.6);
            }
            a.g.zoom(b.cx(), b.cy(), 1.0 + 0.015 * hot);
            a.g.shadow(b.moved(0.0, 6.0 * u), 22.0 * u, 0.36);
            a.g.glass(b, 16.0 * u, mix(GLASS, GLASS_HOT, hot), 0.14 + 0.2 * hot);
            let pic = r(b.x + 8.0 * u, b.y + 8.0 * u, b.w - 16.0 * u, b.h - foot - 8.0 * u);
            let icon = Src::Shell(std::path::PathBuf::from(o.path.replace('/', "\\")));
            match self.pictures.get(&o.window).cloned() {
                Some(p) => {
                    let come = a.ui.ease_from(key ^ 5, 0.0, 1.0, 0.3);
                    a.g.image(&p, pic, 10.0 * u, come, (0.5, 0.0));
                }
                None => {
                    // It's on the taskbar, or its picture isn't there yet.
                    a.g.block(pic, 10.0 * u, night(0.35));
                    let s = pic.h * 0.34;
                    a.art(&icon, Size::Small, r(pic.cx() - s / 2.0, pic.cy() - s / 2.0, s, s), 0.0, (0.5, 0.5));
                }
            }
            let s = foot - 26.0 * u;
            let fy = b.bottom() - foot;
            a.art(&icon, Size::Small, r(b.x + 14.0 * u, fy + (foot - s) / 2.0, s, s), 0.0, (0.5, 0.5));
            let (x, room) = (b.x + s + 26.0 * u, b.w - s - 40.0 * u);
            let ts = a.m(13.0, 16.5);
            a.g.text(&o.title, x, fy + foot / 2.0 - ts * 1.34, font(ts).weight(600), room, white(1.0));
            let about = if o.small { format!("{}, on the taskbar", o.name) } else { o.name.clone() };
            a.g.text(&about, x, fy + foot / 2.0 + ts * 0.06, font(ts * 0.84), room, QUIET);
            if self.pairing == Some(Some(o.window)) {
                a.g.frame(b, 16.0 * u, 3.0 * u, accent(0.95));
                let s = a.m(30.0, 44.0);
                let mark = r(b.x + 18.0 * u, b.y + 18.0 * u, s * 2.2, s);
                a.g.block(mark, s / 2.0, accent(0.95));
                let t = font(s * 0.42).weight(700).centre();
                a.g.text("Left", mark.x, mark.y + s * 0.2, t, mark.w, night(1.0));
            }
            a.ring(key, b, 16.0 * u);
            a.g.restore();
        }
        self.body.end(a, &self.hints(a));
    }
}
