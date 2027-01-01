//! Typing: a text with a cursor and a selection. Used by every input box and by the note editor.
use crate::base::Within;
use crate::{app::*, gfx::*, ui::*, win::Os};

#[derive(Clone, Default, Debug)]
pub struct Field {
    pub text: String,
    /// The cursor, counted in bytes.
    pub at: usize,
    /// Where the selection starts. The same as at if nothing is selected.
    pub from: usize,
    pub many: bool,
    pub hint: String,
    pub past: Vec<(String, usize)>,
    pub future: Vec<(String, usize)>,
    pub last: u8,
    pub blink: f64,
    pub goal: Option<f32>,
    pub scroll: f32,
    /// Another colour than white, on something bright.
    pub ink: Option<crate::gfx::Colour>,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Did {
    Nothing,
    Moved,
    Changed,
    /// Up or down, and whether to select.
    Line(i32, bool),
    Enter,
}
pub fn units(s: &str) -> u32 {
    s.chars().map(|c| c.len_utf16() as u32).sum()
}
/// The byte that belongs to a UTF-16 position.
pub fn byte_at(s: &str, unit: u32) -> usize {
    let mut n = 0;
    for (i, c) in s.char_indices() {
        if n >= unit {
            return i;
        }
        n += c.len_utf16() as u32;
    }
    s.len()
}
/// Letters that belong to the one before: accents, and the parts emoji are made of.
fn joins(c: char) -> bool {
    matches!(c as u32, 0x300..=0x36f | 0x200d | 0xfe00..=0xfe0f | 0x1f3fb..=0x1f3ff | 0x20d0..=0x20ff)
}

impl Field {
    pub fn new(text: &str, hint: &str, many: bool) -> Field {
        Field { text: text.into(), at: text.len(), from: text.len(), many, hint: hint.into(), ..Default::default() }
    }
    pub fn range(&self) -> (usize, usize) {
        (self.at.min(self.from), self.at.max(self.from))
    }
    pub fn chosen(&self) -> &str {
        let (a, b) = self.range();
        &self.text[a..b]
    }
    pub fn before(&self, at: usize) -> usize {
        let mut i = at;
        loop {
            let Some((j, c)) = self.text[..i].char_indices().next_back() else { return 0 };
            i = j;
            if !joins(c) && !self.text[..i].ends_with('\u{200d}') {
                return i;
            }
        }
    }
    pub fn after(&self, at: usize) -> usize {
        let mut c = self.text[at..].char_indices();
        if c.next().is_none() {
            return at;
        }
        let mut glue = false;
        for (i, c) in c {
            if !joins(c) && !glue {
                return at + i;
            }
            glue = c == '\u{200d}';
        }
        self.text.len()
    }
    fn word_back(&self, at: usize) -> usize {
        let s = self.text[..at].trim_end_matches(|c: char| !c.is_alphanumeric() && c != '\n');
        if s.ends_with('\n') && s.len() == at {
            return at - 1;
        }
        s.trim_end_matches(|c: char| c.is_alphanumeric()).len()
    }
    fn word_on(&self, at: usize) -> usize {
        let s = &self.text[at..];
        let t = s.trim_start_matches(|c: char| c.is_alphanumeric());
        let t = if t.len() == s.len() && t.starts_with('\n') {
            &t[1..]
        } else {
            t.trim_start_matches(|c: char| !c.is_alphanumeric() && c != '\n')
        };
        self.text.len() - t.len()
    }
    pub fn line_start(&self, at: usize) -> usize {
        self.text[..at].rfind('\n').map_or(0, |i| i + 1)
    }
    pub fn line_end(&self, at: usize) -> usize {
        self.text[at..].find('\n').map_or(self.text.len(), |i| at + i)
    }
    /// The nearest place before it where no letter is cut in half.
    fn whole(&self, at: usize) -> usize {
        let mut i = at.min(self.text.len());
        while !self.text.is_char_boundary(i) {
            i -= 1;
        }
        i
    }
    pub fn set(&mut self, at: usize, select: bool) {
        self.at = self.whole(at);
        if !select {
            self.from = self.at;
        }
        self.last = 0;
        self.goal = None;
    }
    /// Remember this state, to come back to. Letters of one word go together.
    fn keep(&mut self, kind: u8) {
        if kind == 0 || kind != self.last {
            self.past.push((self.text.clone(), self.at));
            if self.past.len() > 120 {
                self.past.remove(0);
            }
        }
        self.future.clear();
        self.last = kind;
    }
    /// Puts text at the cursor, instead of what's selected.
    /// Another text instead, with the cursor at its end.
    pub fn set_all(&mut self, t: &str) {
        self.from = 0;
        self.at = self.text.len();
        self.put(t);
    }
    pub fn put(&mut self, s: &str) {
        let s = if self.many { s.replace('\r', "") } else { s.replace(['\r', '\n'], " ") };
        let one = s.chars().count() == 1;
        let gap = s.ends_with(char::is_whitespace);
        self.keep(if one && self.at == self.from { if gap { 2 } else { 1 } } else { 0 });
        let (a, b) = self.range();
        self.text.replace_range(a..b, &s);
        self.at = a + s.len();
        self.from = self.at;
        self.goal = None;
        if !one {
            self.last = 0;
        }
    }
    /// Replaces a part, and leaves the cursor somewhere in it.
    pub fn swap(&mut self, a: usize, b: usize, s: &str, at: usize) {
        let a = self.whole(a);
        let b = self.whole(b).max(a);
        self.keep(0);
        self.text.replace_range(a..b, s);
        self.at = self.whole(at);
        self.from = self.at;
        self.goal = None;
    }
    fn cut(&mut self, to: usize) {
        let (a, b) = if self.at == self.from { (self.at.min(to), self.at.max(to)) } else { self.range() };
        if a == b {
            return;
        }
        self.keep(if self.at == self.from && b - a <= 4 { 3 } else { 0 });
        self.text.replace_range(a..b, "");
        self.at = a;
        self.from = a;
        self.goal = None;
    }
    pub fn undo(&mut self, back: bool) -> bool {
        let (from, to) = if back { (&mut self.past, &mut self.future) } else { (&mut self.future, &mut self.past) };
        let Some((t, at)) = from.pop() else { return false };
        to.push((std::mem::replace(&mut self.text, t), self.at));
        self.at = self.whole(at);
        self.from = self.at;
        self.last = 0;
        true
    }
    pub fn key(&mut self, p: Press, os: &mut Os, t: f64) -> Did {
        self.blink = t;
        let was = (self.at, self.from);
        let (a, b) = self.range();
        let some = a != b;
        let s = p.shift;
        let moved = |f: &mut Field, to: usize| {
            let g = f.goal;
            f.set(to, s);
            if to == was.0 {
                f.goal = g;
            }
            Did::Moved
        };
        match p.key {
            Key::Left if p.alt => Did::Nothing,
            Key::Right if p.alt => Did::Nothing,
            Key::Left => {
                let to = if p.ctrl {
                    self.word_back(self.at)
                } else if some && !s {
                    a
                } else {
                    self.before(self.at)
                };
                if to == was.0 && !some {
                    return Did::Nothing;
                }
                moved(self, to)
            }
            Key::Right => {
                let to = if p.ctrl {
                    self.word_on(self.at)
                } else if some && !s {
                    b
                } else {
                    self.after(self.at)
                };
                if to == was.0 && !some {
                    return Did::Nothing;
                }
                moved(self, to)
            }
            Key::Home => {
                let to = if p.ctrl { 0 } else { self.line_start(self.at) };
                moved(self, to)
            }
            Key::End => {
                let to = if p.ctrl { self.text.len() } else { self.line_end(self.at) };
                moved(self, to)
            }
            Key::Up if self.many => Did::Line(-1, s),
            Key::Down if self.many => Did::Line(1, s),
            Key::PageUp if self.many => Did::Line(-12, s),
            Key::PageDown if self.many => Did::Line(12, s),
            Key::Back => {
                let to = if p.ctrl { self.word_back(self.at) } else { self.before(self.at) };
                if to == self.at && !some {
                    return Did::Nothing;
                }
                self.cut(to);
                Did::Changed
            }
            Key::Delete => {
                let to = if p.ctrl { self.word_on(self.at) } else { self.after(self.at) };
                if to == self.at && !some {
                    return Did::Nothing;
                }
                self.cut(to);
                Did::Changed
            }
            Key::Enter if self.many && !p.ctrl => {
                self.put("\n");
                Did::Changed
            }
            Key::Enter => Did::Enter,
            Key::Char('a') if p.ctrl => {
                self.from = 0;
                self.at = self.text.len();
                Did::Moved
            }
            Key::Char('c') if p.ctrl => {
                if some {
                    os.copy(self.chosen());
                }
                Did::Moved
            }
            Key::Char('x') if p.ctrl => {
                if !some {
                    return Did::Moved;
                }
                os.copy(self.chosen());
                self.cut(a);
                Did::Changed
            }
            Key::Char('v') if p.ctrl => {
                // Ctrl+Shift+V leaves the mess behind.
                let t = if s { crate::tidy::clean(&os.paste()) } else { os.paste() };
                if t.is_empty() {
                    return Did::Moved;
                }
                self.put(&t);
                Did::Changed
            }
            Key::Char('z') if p.ctrl => {
                if self.undo(!s) {
                    Did::Changed
                } else {
                    Did::Moved
                }
            }
            Key::Char('y') if p.ctrl => {
                if self.undo(false) {
                    Did::Changed
                } else {
                    Did::Moved
                }
            }
            _ => Did::Nothing,
        }
    }
    /// Selects the word at a place, for a double click.
    pub fn word(&mut self, at: usize) {
        let on = |c: char| c.is_alphanumeric() || c == '\'';
        let a = self.text[..at].trim_end_matches(on).len();
        let b = self.text.len() - self.text[at..].trim_start_matches(on).len();
        self.from = a;
        self.at = if b > a { b } else { self.after(at) };
        self.last = 0;
    }
}

impl App {
    fn field_words(&self, f: &Field, size: f32, w: f32) -> std::rc::Rc<Words> {
        self.g.words(
            &f.text,
            if f.many { font(size).height(1.45).lines(0) } else { font(size).height(1.45) },
            if f.many { w } else { 20000.0 },
        )
    }
    /// Draws an input box's text inside this space, with its cursor. Returns how high the text is.
    pub fn draw_field(&mut self, f: &mut Field, a: R, size: f32, on: bool) -> f32 {
        let line = size * 1.45;
        self.text_here(a.grow(size * 0.5));
        if f.text.is_empty() {
            let c = f.ink.map_or(white(0.5), |c| [c[0], c[1], c[2], 0.5]);
            self.g.text(&f.hint, a.x, a.y, font(size).height(1.45).lines(if f.many { 0 } else { 1 }), a.w, c);
        }
        let w = self.field_words(f, size, a.w);
        let (cx, cy, _) = self.g.caret(&w, units(&f.text[..f.at]));
        let (cx, cy) = (cx, (cy / line).round() * line);
        if f.many {
            if cy < f.scroll {
                f.scroll = cy;
            }
            if cy + line > f.scroll + a.h {
                f.scroll = cy + line - a.h;
            }
            f.scroll = f.scroll.within(0.0, (w.h - a.h).max(0.0));
        } else {
            if cx < f.scroll {
                f.scroll = cx;
            }
            if cx + 2.0 > f.scroll + a.w {
                f.scroll = cx + 2.0 - a.w;
            }
            f.scroll = f.scroll.within(0.0, (w.w + 2.0 - a.w).max(0.0));
        }
        let (dx, dy) = if f.many { (0.0, -f.scroll) } else { (-f.scroll, 0.0) };
        self.g.clip(r(a.x - 2.0, a.y - 1.0, a.w + 4.0, a.h + 2.0));
        if f.at != f.from && on {
            let (x, y) = f.range();
            for b in self.g.places(&w, units(&f.text[..x]), units(&f.text[..y])) {
                self.g.block(b.moved(a.x + dx, a.y + dy), 3.0, rgba(92, 150, 235, 0.55));
            }
        }
        if !f.text.is_empty() {
            self.g.say(&w, a.x + dx, a.y + dy, f.ink.unwrap_or(white(1.0)));
        }
        if on {
            self.caret_in(f.blink, r(a.x + cx + dx, a.y + cy + dy + line * 0.13, 0.0, line * 0.74), f.ink.unwrap_or(white(0.95)));
        }
        self.g.unclip();
        w.h.max(line)
    }
    /// The blinking line where you type.
    pub fn caret(&mut self, since: f64, a: R) {
        self.caret_in(since, a, white(0.95));
    }
    fn caret_in(&mut self, since: f64, a: R, c: Colour) {
        if self.ui.layer == self.ui.top {
            self.typing.caret = self.g.on_screen(a);
        }
        let t = (self.t - since).rem_euclid(1.06);
        if t < 0.6 {
            self.g.fill(r(a.x, a.y, (1.6 * self.px()).round().max(1.0), a.h), c);
        }
        let next = self.t + if t < 0.6 { 0.6 - t } else { 1.06 - t } + 0.005;
        self.ui.wake_at(next);
    }
    /// Puts the cursor where you clicked.
    pub fn click_field(&mut self, f: &mut Field, a: R, size: f32, x: f32, y: f32, select: bool) {
        let w = self.field_words(f, size, a.w);
        let u = self.g.letter_at(&w, x - a.x + if f.many { 0.0 } else { f.scroll }, if f.many { y - a.y + f.scroll } else { 2.0 });
        let at = byte_at(&f.text, u);
        f.set(at, select);
        f.blink = self.t;
    }
    /// The cursor goes a line up or down.
    pub fn line_field(&mut self, f: &mut Field, size: f32, width: f32, d: i32, select: bool) -> bool {
        let w = self.field_words(f, size, width);
        let line = size * 1.45;
        let (x, y, _) = self.g.caret(&w, units(&f.text[..f.at]));
        let x = f.goal.unwrap_or(x);
        let to = y + line * (d as f32 + 0.5);
        if to < 0.0 || to > w.h {
            return false;
        }
        let at = byte_at(&f.text, self.g.letter_at(&w, x, to));
        f.set(at, select);
        f.goal = Some(x);
        true
    }
}
