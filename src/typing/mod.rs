//! Typing with a controller: a keyboard on the screen. It has the letters of your own Windows keyboards, and it knows the words and names in
//! your notes.
mod guess;
mod layout;
use crate::{app::*, base::*, field::Field, gfx::*, sounds::Sound, ui::*};
use guess::{Guess, Word};
use layout::*;
use std::{
    rc::Rc,
    sync::{Arc, mpsc},
};

/// A text that's being written, for the keyboard on the screen.
pub struct Writes<'f> {
    pub field: &'f mut Field,
    /// The keyboard comes up by itself. Otherwise you ask for it.
    pub at_once: bool,
    /// The button that opens things brings it up again.
    pub by_press: bool,
    /// Sentences, and not just a word to look for.
    pub prose: bool,
    /// Names of notes become links.
    pub links: bool,
    /// What makes a new line, where there can be one.
    pub line: Option<Press>,
    pub done: Done,
}
#[derive(Clone)]
pub enum Done {
    /// Puts the keyboard away.
    Away,
    /// Goes on to the next thing.
    Next,
    /// Presses this, which does what the words say.
    Press(Press, String),
}
impl<'f> Writes<'f> {
    /// A word to look for.
    pub fn find(field: &'f mut Field) -> Writes<'f> {
        Writes { field, at_once: true, by_press: false, prose: false, links: false, line: None, done: Done::Away }
    }
    /// Sentences.
    pub fn prose(field: &'f mut Field) -> Writes<'f> {
        Writes { prose: true, by_press: true, ..Writes::find(field) }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
enum Shift {
    #[default]
    Off,
    Once,
    Lock,
}
struct Cell {
    r: R,
    does: Does,
    row: usize,
}
const WORDS: usize = 5;
#[derive(Default)]
pub struct Typing {
    pub up: bool,
    /// Something is being written, but the keyboard isn't there.
    pub away: bool,
    /// The screens it was put away on, and asked for on, by their numbers.
    put_away: u64,
    asked: u64,
    page: Page,
    shift: Shift,
    /// The big letter comes from the beginning of a sentence. And you didn't want one there.
    by_itself: bool,
    unwanted: bool,
    cells: Vec<Cell>,
    row: usize,
    /// Which one of the row, and where it is: going up and down keeps to it.
    on: usize,
    goal: f32,
    words: Vec<Word>,
    /// What's before the cursor, and whether a link can be made there.
    read: Option<String>,
    line: Option<Press>,
    done: String,
    layouts: Vec<Layout>,
    layout: usize,
    guess: Arc<Guess>,
    learning: Option<mpsc::Receiver<Guess>>,
    learned: Option<(u64, f64)>,
    /// Where the cursor was drawn, on the screen, and the box around it.
    pub caret: R,
    pub around: R,
    /// How far everything else has moved up to keep the cursor in sight.
    pub lift: f32,
    /// Where the keyboard is.
    place: R,
    pressed: f64,
    /// The last space came with a word. And when you made the last one.
    glued: bool,
    spaced: f64,
    /// How far the stick has gone, in letters.
    roll: f32,
}

impl App {
    /// Where the keyboard on the screen begins, while it's open.
    pub fn typing_top(&self) -> Option<f32> {
        (self.typing.up && self.typing.place.h > 0.0).then_some(self.typing.place.y)
    }
    fn writes<T>(&mut self, f: impl FnOnce(Writes) -> T) -> Option<T> {
        let i = self.top_at()?;
        self.with(i, |v, a| v.writes(a).map(f))?
    }
    fn typing_on(&self) -> u64 {
        self.top_at().map_or(0, |i| self.views[i].n)
    }
    fn can_type(&self) -> bool {
        self.pad.is_some() && self.s.screen_keys && self.pane.is_none() && !self.making_room() && self.typing()
    }
    /// Whether the keyboard is needed, and what it has to know. Before every picture.
    pub fn tend_typing(&mut self) {
        let can = self.can_type();
        let n = self.typing_on();
        // On a page you begin to write and stop again: the next time it comes up by itself once more. In a box you only pass by.
        if self.top_view().is_some_and(|v| v.sort() != Sort::Box && !v.typing()) {
            let t = &mut self.typing;
            t.put_away = if t.put_away == n { 0 } else { t.put_away };
            t.asked = if t.asked == n { 0 } else { t.asked };
        }
        let now = if can {
            self.writes(|w| {
                let f = &w.field;
                let before = f.text[..f.range().0].to_string();
                let word = match &w.done {
                    Done::Away => "Done".to_string(),
                    Done::Next => "Next".to_string(),
                    Done::Press(_, t) => t.clone(),
                };
                (w.at_once, w.prose, before, w.line, word)
            })
        } else {
            None
        };
        let was = self.typing.up;
        self.typing.up = now.as_ref().is_some_and(|w| self.typing.put_away != n && (w.0 || self.typing.asked == n));
        self.typing.away = now.is_some() && !self.typing.up;
        if self.typing.up {
            let (_, prose, before, line, done) = now.unwrap();
            if !was {
                self.begin_typing();
            }
            self.learn_words();
            let t = &mut self.typing;
            (t.line, t.done) = (line, done);
            if t.read.as_ref() != Some(&before) {
                let begins = prose && guess::begins(&before);
                if begins && t.shift == Shift::Off && !t.unwanted {
                    (t.shift, t.by_itself) = (Shift::Once, true);
                } else if !begins {
                    t.unwanted = false;
                    if t.by_itself && t.shift == Shift::Once {
                        t.shift = Shift::Off;
                    }
                }
                t.words = t.guess.now(&before, prose, WORDS);
                t.read = Some(before);
            }
        }
        // Everything moves up as far as the cursor needs.
        let t = &self.typing;
        let bottom = t.caret.bottom() + t.lift;
        let to = if t.up && t.place.h > 0.0 {
            let least = (bottom + 34.0 * self.u - t.place.y).within(0.0, t.place.h);
            // A box goes up as a whole, if there's room.
            let gap = 14.0 * self.u;
            let whole = (t.around.bottom() + t.lift + gap - t.place.y).min(t.around.y + t.lift - gap);
            if t.around.h > 0.0 { least.max(whole) } else { least }
        } else {
            0.0
        };
        self.typing.around = R::default();
        self.typing.lift = self.ui.ease(id("typing lift"), to, 0.22).round();
    }
    fn begin_typing(&mut self) {
        self.s.add("typed");
        let mine = self.testing;
        let t = &mut self.typing;
        if t.layouts.is_empty() {
            t.layouts = if mine { vec![english()] } else { yours() };
        }
        // It begins in the middle of the letters.
        (t.page, t.shift, t.row, t.on, t.goal) = (Page::Letters, Shift::Off, 3, 4, 0.0);
        (t.read, t.by_itself, t.unwanted, t.glued, t.place, t.caret) = (None, false, false, false, R::default(), R::default());
    }
    /// Reads the words of all notes, on a thread of its own.
    fn learn_words(&mut self) {
        let t = &mut self.typing;
        if let Some(g) = t.learning.as_ref().and_then(|l| l.try_recv().ok()) {
            t.guess = Arc::new(g);
            (t.learning, t.read) = (None, None);
        }
        let old = t.learned.is_none_or(|(edits, at)| edits != self.edits && self.t - at > 120.0);
        if t.learning.is_none() && old {
            t.learned = Some((self.edits, self.t));
            let notes: Vec<_> = self.v.notes.values().cloned().collect();
            let (say, hear) = mpsc::channel();
            let wake = self.wake.clone();
            let learn = move || {
                let _ = say.send(Guess::learn(&notes));
                wake();
            };
            self.typing.learning = Some(hear);
            if self.testing {
                learn(); // so tests always see the same
            } else {
                std::thread::spawn(learn);
            }
        }
    }

    /* ---------- What you press ---------- */

    /// A button of the controller. True if it was meant for the keyboard.
    pub fn typing_key(&mut self, p: Press) -> bool {
        if !self.typing.up {
            // It may be the first press after you typed on the real keyboard.
            if p.again || !self.can_type() || self.writes(|_| ()).is_none() {
                return false;
            }
            let brings = match p.key {
                Key::Char('/') => true,
                Key::Enter => self.writes(|w| w.by_press) == Some(true),
                _ => false,
            };
            if brings {
                self.typing.asked = self.typing_on();
                self.typing.put_away = 0;
                self.sound(Sound::Options);
            }
            return brings;
        }
        let once = !p.again;
        match p.key {
            Key::Left => self.typing_go(-1, 0, p.again),
            Key::Right => self.typing_go(1, 0, p.again),
            Key::Up => self.typing_go(0, -1, p.again),
            Key::Down => self.typing_go(0, 1, p.again),
            Key::Enter if once => {
                if let Some(d) = self.typing_selected() {
                    self.typing_do(d);
                }
            }
            Key::Char('x') => self.typing_do(Does::Delete),
            Key::Char('/') if once => self.typing_do(Does::Space),
            Key::Char('q') => self.typing_undo(),
            Key::Char('e') if once => self.typing_do(Does::Word(0)),
            Key::PageUp if once => self.typing_do(Does::Shift),
            Key::PageDown if once => self.typing_do(Does::Done),
            Key::Char('o') if once => {
                let next = match self.typing.page {
                    Page::Letters => Page::Signs,
                    Page::Signs => Page::Accents,
                    Page::Accents => Page::Letters,
                };
                self.typing_do(Does::Page(next));
            }
            Key::Char('j') if once && self.typing.layouts.len() > 1 => self.typing_do(Does::Language),
            Key::Esc if once => self.typing_away(),
            _ => {}
        }
        true
    }
    fn typing_away(&mut self) {
        self.typing.put_away = self.typing_on();
        self.typing.asked = 0;
        self.typing.up = false;
        self.sound(Sound::Close);
    }
    fn typing_selected(&self) -> Option<Does> {
        let t = &self.typing;
        t.cells.iter().filter(|c| c.row == t.row).nth(t.on).map(|c| c.does)
    }
    fn typing_go(&mut self, dx: i32, dy: i32, again: bool) {
        let t = &mut self.typing;
        let of = |row: usize| t.cells.iter().filter(move |c| c.row == row);
        let Some(now) = of(t.row).nth(t.on).map(|c| c.r) else { return };
        let to = if dx != 0 {
            let n = of(t.row).count() as i32;
            let to = t.on as i32 + dx;
            // Round to the other end, but only if you press once more.
            if (0..n).contains(&to) {
                Some((t.row, to as usize))
            } else if !again && n > 1 {
                Some((t.row, to.rem_euclid(n) as usize))
            } else {
                None
            }
        } else {
            let goal = if t.goal > 0.0 { t.goal } else { now.cx() };
            t.goal = goal;
            let row = t.row as i32 + dy;
            let far = |c: &Cell| (c.r.x - goal).max(goal - c.r.right()).max(0.0) * 10.0 + (c.r.cx() - goal).abs();
            (row >= 0)
                .then(|| of(row as usize).enumerate().min_by(|a, b| far(a.1).total_cmp(&far(b.1))).map(|c| (row as usize, c.0)))
                .flatten()
        };
        match to {
            Some((row, on)) => {
                if dx != 0 {
                    t.goal = 0.0;
                }
                (t.row, t.on) = (row, on);
                self.sound(Sound::Move);
            }
            None if !again => self.sound(Sound::End),
            None => {}
        }
    }
    /// Sends what was written to the text.
    fn typing_put(&mut self, t: &str) {
        if let Some(i) = self.top_at() {
            self.with(i, |v, a| v.text(a, t));
        }
    }
    fn typing_send(&mut self, p: Press) {
        if let Some(i) = self.top_at() {
            self.with(i, |v, a| v.key(a, p));
        }
        self.settle();
    }
    fn typing_undo(&mut self) {
        self.sound(Sound::Untick);
        self.typing.glued = false;
        self.typing_send(Press { ctrl: true, ..Press::of(Key::Char('z')) });
    }
    fn typing_do(&mut self, d: Does) {
        let glued = std::mem::take(&mut self.typing.glued);
        self.typing.pressed = self.t;
        self.ui.moving = true;
        match d {
            Does::Write(c) => {
                self.sound(Sound::Choose);
                // After a word that was filled in, a sign takes the place of the space.
                if glued && matches!(c, '.' | ',' | '?' | '!' | ':' | ';' | ')') {
                    self.typing_send(Press::of(Key::Back));
                }
                self.typing_put(&c.to_string());
                let t = &mut self.typing;
                if t.shift == Shift::Once && c.is_alphabetic() {
                    (t.shift, t.by_itself) = (Shift::Off, false);
                }
                if t.page == Page::Accents {
                    t.page = Page::Letters;
                }
            }
            Does::Word(i) => self.typing_word(i),
            Does::Shift => {
                let t = &mut self.typing;
                (t.shift, t.unwanted) = match t.shift {
                    Shift::Off => (Shift::Once, false),
                    Shift::Once if t.by_itself => (Shift::Off, true),
                    Shift::Once => (Shift::Lock, false),
                    Shift::Lock => (Shift::Off, false),
                };
                t.by_itself = false;
                self.sound(Sound::Section);
            }
            Does::Page(p) => {
                self.typing.page = p;
                self.sound(Sound::Section);
            }
            Does::Language => {
                let t = &mut self.typing;
                t.layout = (t.layout + 1) % t.layouts.len().max(1);
                t.page = Page::Letters;
                self.sound(Sound::Section);
            }
            Does::Space => {
                self.sound(Sound::Choose);
                // Twice makes a full stop, as on a phone.
                let ends = self.typing.read.as_ref().is_some_and(|t| {
                    t.strip_suffix(' ').is_some_and(|t| t.ends_with(|c: char| c.is_alphanumeric() || matches!(c, ')' | ']' | '"' | '\'')))
                });
                if self.t - self.typing.spaced < 0.5 && ends && self.writes(|w| w.prose) == Some(true) {
                    self.typing_send(Press::of(Key::Back));
                    self.typing_put(". ");
                    self.typing.spaced = 0.0;
                } else {
                    // There's one already after a word that was filled in.
                    if !glued {
                        self.typing_put(" ");
                    }
                    self.typing.spaced = self.t;
                }
            }
            Does::Line => {
                self.sound(Sound::Choose);
                if let Some(p) = self.typing.line {
                    self.typing_send(p);
                }
            }
            Does::Left | Does::Right => {
                self.sound(Sound::Move);
                self.typing_send(Press::of(if d == Does::Left { Key::Left } else { Key::Right }));
            }
            Does::Delete => {
                self.sound(Sound::Cancel);
                self.typing_send(Press::of(Key::Back));
            }
            Does::Done => match self.writes(|w| w.done) {
                Some(Done::Press(p, _)) => {
                    self.typing_send(p);
                    // What it did may have closed the text, and not the screen.
                    if self.typing_on() != 0 && self.writes(|w| w.at_once) == Some(false) {
                        self.typing.asked = 0;
                    }
                }
                Some(Done::Next) => {
                    self.step(0, 1);
                    if self.writes(|_| ()).is_none() {
                        self.typing.put_away = self.typing_on();
                    }
                }
                _ => self.typing_away(),
            },
        }
    }
    /// Fills in a word instead of what you've typed of it.
    fn typing_word(&mut self, i: usize) {
        let Some(w) = self.typing.words.get(i).cloned() else { return self.sound(Sound::End) };
        // The words belong to what was there when they were drawn.
        let read = self.typing.read.clone();
        if self.writes(|x| read.as_deref() == Some(&x.field.text[..x.field.range().0])) != Some(true) {
            return;
        }
        self.sound(Sound::Select);
        let told = self.writes(|x| {
            let f = x.field;
            let at = f.range().0;
            let from = at.saturating_sub(w.cut);
            let within = f.text[..from].ends_with("[[");
            let next = f.text[f.range().1..].to_string();
            let to = f.range().1;
            f.set(from, false);
            f.set(to, true);
            (x.links, within, next)
        });
        let Some((links, within, next)) = told else { return };
        let mut t = w.text.clone();
        if w.name && within {
            if !next.starts_with("]]") {
                t += "]]";
            }
        } else if w.name && links {
            t = format!("[[{t}]]");
        }
        let space = !within && !next.starts_with(' ');
        if space {
            t.push(' ');
        }
        self.typing_put(&t);
        if w.name && within && next.starts_with("]]") {
            self.typing_send(Press::of(Key::Right));
            self.typing_send(Press::of(Key::Right));
        }
        let t = &mut self.typing;
        t.glued = space;
        if t.shift == Shift::Once {
            (t.shift, t.by_itself) = (Shift::Off, false);
        }
    }
    /// The stick on the right moves the cursor sideways. True if it did.
    pub fn typing_roll(&mut self, dx: f32, dy: f32) -> bool {
        if !self.typing.up || self.pad.is_none() || dx.abs() <= dy.abs() {
            return false;
        }
        self.typing.roll += dx * 1.6;
        while self.typing.roll.abs() >= 1.0 {
            let way = self.typing.roll.signum();
            self.typing.roll -= way;
            self.typing_send(Press::of(if way < 0.0 { Key::Left } else { Key::Right }));
        }
        true
    }
    /// The mouse can press the keys too. True if it was on the keyboard.
    pub fn typing_click(&mut self, x: f32, y: f32) -> bool {
        if !self.typing.up || !self.typing.place.has(x, y) {
            return false;
        }
        let hit = self.typing.cells.iter().position(|c| c.r.has(x, y));
        if let Some(i) = hit {
            let (row, does) = (self.typing.cells[i].row, self.typing.cells[i].does);
            self.typing.on = self.typing.cells[..i].iter().filter(|c| c.row == row).count();
            (self.typing.row, self.typing.goal) = (row, 0.0);
            self.typing_do(does);
        }
        true
    }

    /* ---------- What it looks like ---------- */

    pub fn draw_typing(&mut self) {
        let k = self.ui.ease(id("typing up"), self.typing.up as u8 as f32, 0.24);
        if k < 0.003 || self.typing.layouts.is_empty() {
            return;
        }
        let (w, h, u) = (self.g.w, self.g.h, self.u);
        let t = &self.typing;
        let layout = &t.layouts[t.layout];
        let rows = layout.keys(t.page, t.shift != Shift::Off, t.layouts.len() > 1, t.line.is_some());
        let cols: f32 = rows[0].iter().map(|k| k.1).sum();
        let gap = 7.0 * u;
        let high = 46.0 * u;
        let inner = (w - 72.0 * u).min(cols * 80.0 * u);
        let one = (inner + gap) / cols;
        let (pad, foot) = (20.0 * u, 34.0 * u);
        let tall = pad + 38.0 * u + gap * 1.4 + rows.len() as f32 * (high + gap) - gap + foot + 8.0 * u;
        let place = r(((w - inner) / 2.0 - pad).round(), (h - tall - 18.0 * u).round(), inner + pad * 2.0, tall);
        self.typing.place = place;
        self.g.save();
        self.g.fade(k);
        self.g.shift(0.0, (1.0 - k) * 70.0 * u);
        self.panel(place, 24.0 * u);
        let mut cells = vec![];
        let (x0, mut y) = (place.x + pad, place.y + pad);
        if self.typing.words.is_empty() {
            let t = font(14.0 * u).centre();
            self.g.text("Words and names from your notes show up here", x0, y + 19.0 * u - 9.5 * u, t, inner, white(0.4));
        }
        // The words, always in the same places.
        let ww = (inner - gap * (WORDS - 1) as f32) / WORDS as f32;
        for i in 0..self.typing.words.len() {
            cells.push(Cell { r: r(x0 + i as f32 * (ww + gap), y, ww, 38.0 * u), does: Does::Word(i), row: 0 });
        }
        y += 38.0 * u + gap * 1.4;
        for (n, row) in rows.iter().enumerate() {
            let mut x = x0;
            for (does, wide) in row {
                cells.push(Cell { r: r(x, y, wide * one - gap, high), does: *does, row: n + 1 });
                x += wide * one;
            }
            y += high + gap;
        }
        {
            let t = &mut self.typing;
            if t.row == 0 && t.words.is_empty() {
                t.row = 1;
            }
            let n = cells.iter().filter(|c| c.row == t.row).count();
            // When the rows change, the nearest one is chosen.
            if t.goal == 0.0
                && let Some(b) = t.cells.iter().filter(|c| c.row == t.row).nth(t.on).map(|c| c.r.cx())
                && let Some(i) = cells
                    .iter()
                    .filter(|c| c.row == t.row)
                    .enumerate()
                    .min_by(|a, c| (a.1.r.cx() - b).abs().total_cmp(&(c.1.r.cx() - b).abs()))
                    .map(|c| c.0)
                && t.cells.len() != cells.len()
            {
                t.on = i;
            }
            t.on = t.on.min(n.saturating_sub(1));
        }
        self.typing.cells = cells;
        let on = {
            let t = &self.typing;
            t.cells.iter().position(|c| c.row == t.row).map(|i| i + t.on)
        };
        for i in 0..self.typing.cells.len() {
            self.draw_key(i, false);
        }
        // What's selected glides from one key to the next.
        if let Some(i) = on {
            let b = self.typing.cells[i].r;
            let to = [b.x, b.y, b.w, b.h];
            let at: [f32; 4] = std::array::from_fn(|n| self.ui.ease(id(("typing on", n)), to[n], 0.075));
            let push = 1.0 - 0.07 * (1.0 - self.ui.since(self.typing.pressed, 0.0, 0.14));
            let b = r(at[0], at[1], at[2], at[3]).grow(2.5 * u).zoomed(push);
            self.g.shadow(b.moved(0.0, 3.0 * u), 16.0 * u, 0.45);
            self.g.block(b, 12.0 * u, white(0.97));
            self.draw_key(i, true);
        }
        self.draw_typing_hints(place, foot);
        self.g.restore();
    }
    fn draw_key(&mut self, i: usize, on: bool) {
        let u = self.u;
        let t = &self.typing;
        let (b, does) = (t.cells[i].r, t.cells[i].does);
        let lit = does == Does::Shift && t.shift != Shift::Off;
        let ink = if on { INK } else { white(0.96) };
        if !on {
            let c = match does {
                Does::Word(_) => white(0.05),
                Does::Shift if lit => white(0.32),
                Does::Write(_) | Does::Space => white(0.1),
                _ => white(0.055),
            };
            self.g.block(b, 10.0 * u, c);
        }
        let said = |s: &str, size: f32, weight: u32| (s.to_string(), font(size * u).label().weight(weight as _).centre());
        let (text, ty) = match does {
            Does::Write(c) => said(&c.to_string(), 21.0, 500),
            Does::Word(n) => {
                let Some(word) = t.words.get(n) else { return };
                said(&word.text, 17.0, 500)
            }
            Does::Page(Page::Signs) => said("#+=", 16.0, 500),
            Does::Page(Page::Accents) => said(if t.layouts[t.layout].rows[1].iter().any(|p| p.0 == 'α') { "ά" } else { "é" }, 20.0, 500),
            Does::Page(Page::Letters) => said("abc", 17.0, 500),
            Does::Language => said(&t.layouts[t.layout].name.clone(), 15.0, 600),
            Does::Space => said("space", 15.0, 400),
            Does::Done => said(&t.done.clone(), 17.0, 600),
            Does::Shift | Does::Line | Does::Left | Does::Right | Does::Delete => {
                let icon = match does {
                    Does::Shift => "arrow-big-up",
                    Does::Line => "corner-down-left",
                    Does::Left => "chevron-left",
                    Does::Right => "chevron-right",
                    _ => "delete",
                };
                let s = 22.0 * u;
                self.g.icon(icon, b.cx() - s / 2.0, b.cy() - s / 2.0, s, 2.0, ink);
                if does == Does::Shift && t.shift == Shift::Lock {
                    self.g.block(r(b.cx() - 7.0 * u, b.bottom() - 9.0 * u, 14.0 * u, 2.5 * u), 2.0 * u, ink);
                }
                return;
            }
        };
        let name = matches!(does, Does::Word(n) if t.words[n].name);
        let room = b.w - 14.0 * u;
        let wide = self.g.words(&text, ty.lines(1), room);
        self.g.say(&wide, b.x + 7.0 * u, b.cy() - wide.h / 2.0, if matches!(does, Does::Space) && !on { QUIET } else { ink });
        // The name of a note has a line under it, like a link.
        if name {
            let w = self.g.wide(&text, ty).min(room);
            self.g.block(r(b.cx() - w / 2.0, b.cy() + 11.0 * u, w, 1.5 * u), 1.0, if on { INK } else { accent(0.9) });
        }
    }
    fn draw_typing_hints(&mut self, place: R, foot: f32) {
        let u = self.u;
        let xbox = self.pad == Some(crate::pad::Kind::Xbox);
        let done = self.typing.done.clone();
        let l: Vec<(&str, &str)> = vec![
            (self.cap(Cap::Tick), "Delete"),
            (self.cap(Cap::Search), "Space"),
            (if xbox { "LT" } else { "L2" }, "Big letters"),
            (self.cap(Cap::Left), "Undo"),
            (self.cap(Cap::Right), "First word"),
            (if xbox { "RT" } else { "R2" }, &done),
            (self.cap(Cap::Back), "Close"),
        ];
        let size = 12.5 * u;
        let t = font(size);
        let high = size * 1.5;
        let wide = |a: &App, s: &str| if s.chars().count() == 1 { high * 1.14 } else { a.g.wide(s, t) + size * 1.1 };
        let all: f32 = l.iter().map(|(c, s)| wide(self, c) + 7.0 * u + self.g.wide(s, t)).sum::<f32>() + 20.0 * u * (l.len() - 1) as f32;
        let mut x = place.cx() - all / 2.0;
        let y = place.bottom() - 8.0 * u - foot / 2.0 - high / 2.0;
        for (c, s) in l {
            let w = wide(self, c);
            self.draw_cap(c, r(x, y, w, high), size);
            x += w + 7.0 * u;
            let words = self.g.words(s, t, 300.0 * u);
            self.g.say(&words, x, y + (high - words.h) / 2.0, QUIET);
            x += words.w + 20.0 * u;
        }
    }
    /// For tests: presses the keys for this text.
    pub fn typing_test(&mut self, t: &str) {
        for c in t.chars() {
            let all = &self.typing.cells;
            match all.iter().find(|x| matches!(x.does, Does::Write(k) if k == c || k.to_lowercase().eq(c.to_lowercase()))) {
                Some(x) => self.typing_do(x.does),
                None if c == ' ' => self.typing_do(Does::Space),
                None => println!("  there's no key for {c:?}"),
            }
        }
    }
    /// For tests: with the keyboards of this computer, and the next one of them.
    pub fn typing_yours(&mut self) -> String {
        self.typing.layouts = yours();
        self.typing.layout = self.typing.layouts.len() - 1;
        self.typing.layouts.iter().map(|l| l.name.clone()).collect::<Vec<_>>().join(", ")
    }
    /// For tests: what the keyboard shows.
    pub fn typing_said(&self) -> String {
        let t = &self.typing;
        if !t.up {
            return if t.away { "away".into() } else { String::new() };
        }
        let on = self.typing_selected().map_or(String::new(), |d| format!("{d:?}"));
        let words: Vec<Rc<str>> = t.words.iter().map(|w| w.text.as_str().into()).collect();
        format!("on {on}, {:?}, {:?}, {}, words {}", t.page, t.shift, t.done, words.join(", "))
    }
}
