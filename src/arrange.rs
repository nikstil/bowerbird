//! A list to put in order: with the keys (Enter picks a line up and puts it down), with a controller, or by dragging it with the mouse.
use crate::{app::*, base::*, gfx::*, sounds::Sound, ui::*};
use std::rc::Rc;

pub struct Line {
    pub key: String,
    pub name: String,
    pub icon: &'static str,
}
type Save = Rc<dyn Fn(&mut App, Vec<String>)>;
type Other = (&'static str, &'static str, Rc<dyn Fn(&mut App) -> Vec<String>>);
pub struct Arrange {
    name: &'static str,
    title: &'static str,
    about: &'static str,
    list: Vec<Line>,
    save: Save,
    /// Other orders to take at once: their sign, their name and the keys in that order.
    others: Vec<Other>,
    /// The line that's picked up.
    up: Option<usize>,
    /// The same with the mouse: how far below its top you hold it.
    held: Option<f32>,
    at: f32,
    rows: Vec<R>,
    /// Where the lines show. What's scrolled out of it doesn't feel the mouse.
    view: R,
    /// Where each line is drawn: they glide to their places.
    glide: std::collections::HashMap<String, f32>,
    scroll: Scroll,
    last: u64,
    changed: bool,
}
impl Arrange {
    pub fn new(
        name: &'static str,
        title: &'static str,
        about: &'static str,
        list: Vec<Line>,
        save: impl Fn(&mut App, Vec<String>) + 'static,
    ) -> Arrange {
        Arrange {
            name,
            title,
            about,
            list,
            save: Rc::new(save),
            others: vec![],
            up: None,
            held: None,
            at: 0.0,
            rows: vec![],
            view: R::default(),
            glide: Default::default(),
            scroll: Scroll::default(),
            last: 0,
            changed: false,
        }
    }
    pub fn or(mut self, icon: &'static str, label: &'static str, f: impl Fn(&mut App) -> Vec<String> + 'static) -> Self {
        self.others.push((icon, label, Rc::new(f)));
        self
    }
    fn key_of(&self, i: usize) -> u64 {
        id(("arrange", &self.list[i].key))
    }
    fn go(&mut self, a: &mut App, from: usize, to: usize) {
        let l = self.list.remove(from);
        self.list.insert(to, l);
        self.up = Some(to);
        self.changed = true;
        a.ui.set(self.key_of(to));
        a.sound(Sound::Move);
    }
    fn keep(&mut self, a: &mut App) {
        if std::mem::take(&mut self.changed) {
            (self.save.clone())(a, self.list.iter().map(|l| l.key.clone()).collect());
        }
    }
    fn put_down(&mut self, a: &mut App) {
        if self.up.take().is_some() {
            self.held = None;
            self.keep(a);
            a.sound(Sound::Saved);
        }
    }
}
impl View for Arrange {
    fn name(&self) -> &'static str {
        self.name
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn closing(&self) -> Sound {
        Sound::Close
    }
    fn draw(&mut self, a: &mut App) {
        let k = a.px();
        let w = (520.0 * k).min(a.g.w - 32.0 * k);
        let inner = w - 56.0 * k;
        let (ch, gap) = (48.0 * k, 6.0 * k);
        let title = a.g.words(self.title, font(24.0 * k).bold().height(1.25).lines(2), inner);
        let about = a.g.words(self.about, font(15.0 * k).height(1.4).lines(3), inner);
        let top = 26.0 * k + title.h + 6.0 * k + about.h + 16.0 * k;
        let foot = 18.0 * k + 40.0 * k + 24.0 * k;
        let all = self.list.len() as f32 * (ch + gap) - gap;
        let vh = all.min(a.g.h - 32.0 * k - top - foot).max(ch);
        let h = top + vh + foot;
        let (x0, y0) = (((a.g.w - w) / 2.0).round(), ((a.g.h - h) * 0.46).max(12.0 * k).round());
        a.panel(r(x0, y0, w, h), 20.0 * k);
        let x = x0 + 28.0 * k;
        a.g.say(&title, x, y0 + 26.0 * k, white(1.0));
        a.g.say(&about, x, y0 + 32.0 * k + title.h, QUIET);
        let y = y0 + top;
        if a.ui.focus != self.last {
            self.last = a.ui.focus;
            if a.ui.keys
                && let Some(i) = (0..self.list.len()).find(|i| self.key_of(*i) == a.ui.focus)
            {
                self.scroll.max = f32::MAX;
                self.scroll.show(i as f32 * (ch + gap), i as f32 * (ch + gap) + ch, vh, 20.0 * k, 20.0 * k);
            }
        }
        let at = self.scroll.step(&mut a.ui, all - vh);
        let view = r(x0 + 12.0 * k, y - 8.0 * k, w - 24.0 * k, vh + 16.0 * k);
        self.view = a.g.on_screen(view);
        a.g.clip(self.view);
        a.ui.seen = Some(a.g.on_screen(view));
        self.rows.clear();
        let dt = a.ui.dt;
        // The one you hold is drawn last, above the others.
        let mut l: Vec<usize> = (0..self.list.len()).filter(|i| self.up != Some(*i)).collect();
        l.extend(self.up);
        for i in 0..self.list.len() {
            self.rows.push(r(x, y + i as f32 * (ch + gap) - at, inner, ch));
        }
        for i in l {
            let (key, up) = (self.key_of(i), self.up == Some(i));
            let to = i as f32 * (ch + gap);
            let line = &self.list[i];
            let now = self.glide.entry(line.key.clone()).or_insert(to);
            if a.less {
                *now = to;
            } else if (*now - to).abs() > 0.3 {
                *now += (to - *now) * (1.0 - (-dt * 18.0).exp());
                a.ui.moving = true;
            } else {
                *now = to;
            }
            let mut b = r(x, y + *now - at, inner, ch);
            if let (true, Some(hold)) = (up, self.held) {
                b.y = (self.at - hold).within(y - 4.0 * k, y + vh - ch + 4.0 * k);
            }
            a.ui.row = 10 + i as u32;
            let s = a.ui.put(&a.g, key, b, Act::Tell(100 + i as u32));
            s.first = i == 0;
            let lit = a.ui.focus == key && !a.ui.off;
            if up {
                a.g.shadow(b, 22.0 * k, 0.5);
                a.g.block(b, 12.0 * k, rgba(43, 49, 66, 1.0));
            } else {
                a.g.block(b, 12.0 * k, white(if lit { 0.16 } else { 0.07 }));
            }
            if lit {
                a.g.frame(b.grow(-0.75 * k), 11.5 * k, 1.5 * k, white(0.9));
            }
            a.g.icon(line.icon, b.x + 16.0 * k, b.cy() - 10.0 * k, 20.0 * k, 1.8, white(0.9));
            let t = a.g.words(&line.name, font(16.5 * k).weight(550).lines(1), inner - 100.0 * k);
            a.g.say(&t, b.x + 50.0 * k, b.cy() - t.h / 2.0, white(1.0));
            a.g.icon(
                if up { "chevrons-up-down" } else { "grip-vertical" },
                b.right() - 34.0 * k,
                b.cy() - 9.0 * k,
                18.0 * k,
                2.0,
                white(if up { 1.0 } else { 0.4 }),
            );
        }
        a.ui.seen = None;
        a.g.unclip();
        let by = y + vh + 18.0 * k;
        a.ui.row = 900;
        let wide = |a: &mut App, t: &str| a.g.wide(t, font(15.5 * k).label().weight(600));
        let bw = wide(a, "Done") + 44.0 * k;
        a.small(id("arrange done"), r(x0 + w - 28.0 * k - bw, by, bw, 40.0 * k), "Done", None, true, Act::Tell(1));
        let mut ex = x;
        for i in 0..self.others.len() {
            let (icon, label) = (self.others[i].0, self.others[i].1);
            let bw = wide(a, label) + 58.0 * k;
            a.small(id(("arrange other", i)), r(ex, by, bw, 40.0 * k), label, Some(icon), false, Act::Tell(2 + i as u32));
            ex += bw + 8.0 * k;
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => {
                self.put_down(a);
                a.close(false);
            }
            100.. => match self.up {
                Some(_) => self.put_down(a),
                None => {
                    self.up = Some((n - 100) as usize);
                    a.sound(Sound::Tick);
                }
            },
            _ => {
                let Some(f) = self.others.get(n as usize - 2).map(|o| o.2.clone()) else { return };
                let order = f(a);
                self.up = None;
                self.list.sort_by_key(|l| order.iter().position(|o| *o == l.key).unwrap_or(usize::MAX));
                self.changed = true;
                self.keep(a);
                a.sound(Sound::Saved);
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let Some(i) = self.up else { return false };
        match p.key {
            Key::Up if i > 0 => self.go(a, i, i - 1),
            Key::Down if i + 1 < self.list.len() => self.go(a, i, i + 1),
            Key::Home if i > 0 => self.go(a, i, 0),
            Key::End if i + 1 < self.list.len() => self.go(a, i, self.list.len() - 1),
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End => a.sound(Sound::End),
            Key::Esc => self.put_down(a),
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.scroll.by(dy * 90.0 * a.px());
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                let Some(i) = self.rows.iter().position(|b| b.has(x, y)).filter(|_| self.view.has(x, y)) else { return false };
                (self.up, self.held, self.at) = (Some(i), Some(y - self.rows[i].y), y);
                a.ui.set(self.key_of(i));
                true
            }
            Mouse::Move(_, y) => {
                let (Some(i), Some(hold)) = (self.up, self.held) else { return false };
                self.at = y;
                let middle = y - hold + self.rows[i].h / 2.0;
                if let Some(to) = self.rows.iter().position(|b| b.y <= middle && middle < b.bottom() + 6.0 * a.px())
                    && to != i
                {
                    self.go(a, i, to);
                }
                true
            }
            Mouse::Up(..) => {
                if self.held.is_none() {
                    return false;
                }
                self.put_down(a);
                true
            }
        }
    }
    fn state(&self) -> String {
        format!(
            "order {}{}",
            self.list.iter().map(|l| l.key.as_str()).collect::<Vec<_>>().join(", "),
            if self.up.is_some() { ", one in your hand" } else { "" }
        )
    }
}

impl App {
    /// The categories of the menu, to put in the order you like.
    pub fn arrange_menu(&mut self) {
        self.s.add("menu order");
        let list: Vec<Line> = self
            .home
            .tabs
            .iter()
            .filter(|t| *t != crate::home::HOME && *t != crate::cross::TODAY)
            .map(|t| Line { key: t.clone(), name: crate::vault::last(t).into(), icon: self.cat_icon(t) })
            .collect();
        let view = Arrange::new(
            "menu order",
            "The order of the menu",
            "Press a line to pick it up, move it and press again. Or drag it.",
            list,
            |a, l| {
                a.s.menu_order = l;
                a.s.dirty = true;
                a.renew_sections();
            },
        )
        .or("star", "Most used first", |a| {
            let mut l = a.menu_usual();
            l.sort_by_key(|t| std::cmp::Reverse(a.s.visits.get(t).copied().unwrap_or(0)));
            l
        })
        .or("rotate-ccw", "The usual order", |a| a.menu_usual());
        self.open(view);
    }
}
