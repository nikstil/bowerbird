//! Pop-ups: a box to write in, a box to choose from, and the options menu.
use crate::base::Within;
use crate::typing::{Done, Writes};
use crate::{app::*, field::*, gfx::*, pics::*, sounds::Sound, ui::*};
use std::rc::Rc;

#[derive(Clone)]
pub struct Chip {
    pub icon: &'static str,
    pub label: String,
    pub value: String,
}
pub struct Chips {
    pub title: String,
    pub key: String,
    pub list: Vec<Chip>,
    pub on: Option<usize>,
    /// Something is always chosen.
    pub must: bool,
}
pub struct Input {
    pub f: Field,
    pub rows: usize,
    at: R,
}
type Says = Rc<dyn Fn(&App, &Form) -> String>;
type Save = Rc<dyn Fn(&mut App, &Form) -> Result<(), String>>;
type Extra = Rc<dyn Fn(&mut App, &mut Form)>;
/// A pop-up with one or more things to fill in. What you typed is kept if you close it by accident.
pub struct Form {
    /// What typed text is kept under. Empty: it isn't kept.
    pub key: String,
    name: &'static str,
    title: String,
    kicker: String,
    icon: Option<&'static str>,
    main: String,
    pub fields: Vec<Input>,
    pub chips: Vec<Chips>,
    extras: Vec<(&'static str, String, Extra)>,
    says: Option<Says>,
    save: Option<Save>,
    wrong: String,
    shake: f64,
    first: Vec<String>,
    on: Option<usize>,
    begun: bool,
    pull: Option<usize>,
    clicked: (f64, f32, f32),
}
const SIZE: f32 = 17.0;
impl Form {
    pub fn new(name: &'static str, title: &str, main: &str) -> Form {
        Form {
            key: name.into(),
            name,
            title: title.into(),
            kicker: String::new(),
            icon: None,
            main: main.into(),
            fields: vec![],
            chips: vec![],
            extras: vec![],
            says: None,
            save: None,
            wrong: String::new(),
            shake: -9.0,
            first: vec![],
            on: None,
            begun: false,
            pull: None,
            clicked: (-9.0, 0.0, 0.0),
        }
    }
    pub fn kicker(mut self, t: &str) -> Self {
        self.kicker = t.into();
        self
    }
    pub fn icon(mut self, i: &'static str) -> Self {
        self.icon = Some(i);
        self
    }
    pub fn field(self, hint: &str, rows: usize) -> Self {
        self.fill(hint, "", rows)
    }
    pub fn fill(mut self, hint: &str, text: &str, rows: usize) -> Self {
        self.fields.push(Input { f: Field::new(text, hint, rows > 1), rows, at: R::default() });
        self
    }
    pub fn chips(mut self, title: &str, key: &str, list: Vec<Chip>, on: Option<usize>) -> Self {
        self.chips.push(Chips { title: title.into(), key: key.into(), must: on.is_some(), on, list });
        self
    }
    pub fn extra(mut self, icon: &'static str, label: &str, f: impl Fn(&mut App, &mut Form) + 'static) -> Self {
        self.extras.push((icon, label.into(), Rc::new(f)));
        self
    }
    pub fn says(mut self, f: impl Fn(&App, &Form) -> String + 'static) -> Self {
        self.says = Some(Rc::new(f));
        self
    }
    pub fn save(mut self, f: impl Fn(&mut App, &Form) -> Result<(), String> + 'static) -> Self {
        self.save = Some(Rc::new(f));
        self
    }
    pub fn text(&self, i: usize) -> &str {
        self.fields.get(i).map_or("", |f| &f.f.text)
    }
    /// The first text is chosen, so typing replaces it.
    pub fn all_chosen(mut self) -> Self {
        self.fields[0].f.from = 0;
        self
    }
    /// Writing goes on before the text that's already there.
    pub fn at_start(mut self, yes: bool) -> Self {
        if yes && let Some(i) = self.fields.last_mut() {
            i.f.set(0, false);
        }
        self
    }
    pub fn set(&mut self, i: usize, t: &str) {
        let f = &mut self.fields[i].f;
        f.from = 0;
        f.at = f.text.len();
        f.put(t);
    }
    pub fn chosen(&self, i: usize) -> Option<&str> {
        let c = self.chips.get(i)?;
        Some(&c.list.get(c.on?)?.value)
    }
    /// Everything chosen that has a name: the name and the value.
    pub fn picks(&self) -> Vec<(String, String)> {
        self.chips.iter().filter(|c| !c.key.is_empty()).filter_map(|c| Some((c.key.clone(), c.list.get(c.on?)?.value.clone()))).collect()
    }
    fn field_id(&self, i: usize) -> u64 {
        id(("field", self.name, i))
    }
    fn find(&mut self, a: &App) {
        if a.ui.focus != 0 {
            self.on = (0..self.fields.len()).find(|i| self.field_id(*i) == a.ui.focus);
        }
    }
    fn go(&mut self, a: &mut App) {
        let Some(save) = self.save.clone() else { return };
        let me = |a: &App| a.views.iter().rposition(|l| l.view.is_none());
        if let Some(i) = me(a) {
            a.views[i].closing = true;
            a.views[i].quiet = true;
        }
        a.unsaved = false;
        let done = save(a, self);
        let done = if a.unsaved && done.is_ok() { Err(String::new()) } else { done };
        // Nothing written may be lost, so the box stays.
        match done {
            Ok(()) => {
                a.drafts.remove(&self.key);
            }
            Err(w) => {
                if let Some(i) = me(a) {
                    a.views[i].closing = false;
                }
                self.wrong = w;
                self.shake = a.t;
                a.sound(Sound::Problem);
            }
        }
    }
}
impl View for Form {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        self.name
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn typing(&self) -> bool {
        self.on.is_some()
    }
    fn writes(&mut self, a: &App) -> Option<Writes<'_>> {
        self.find(a);
        let i = self.on?;
        let done = if i + 1 < self.fields.len() || !self.chips.is_empty() {
            Done::Next
        } else {
            Done::Press(Press::of(Key::Enter), self.main.clone())
        };
        let f = &mut self.fields[i];
        let line = (f.rows > 1).then_some(Press { shift: true, ..Press::of(Key::Enter) });
        Some(Writes { line, done, ..Writes::prose(&mut f.f) })
    }
    fn closing(&self) -> Sound {
        Sound::Cancel
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.first = self.fields.iter().map(|f| f.f.text.clone()).collect();
            if !self.fields.is_empty() {
                self.on = Some(0);
            }
            if !self.key.is_empty()
                && let Some(d) = a.drafts.get(&self.key).cloned()
            {
                for (i, t) in d.iter().enumerate().take(self.fields.len()) {
                    if !t.is_empty() {
                        let f = &mut self.fields[i].f;
                        *f = Field { text: t.clone(), at: t.len(), from: 0, ..f.clone() };
                    }
                }
            }
        }
        self.find(a);
        let k = a.px();
        let w = (560.0 * k).min(a.g.w - 32.0 * k);
        let inner = w - 56.0 * k;
        let size = SIZE * k;
        let line = size * 1.45;
        let says = self.says.clone().map_or(String::new(), |s| s(a, self));
        let hint = if self.wrong.is_empty() { says } else { self.wrong.clone() };
        let icon = if self.icon.is_some() { 34.0 * k } else { 0.0 };
        let title = a.g.words(&self.title, font(24.0 * k).bold().height(1.25).lines(4), inner - icon);
        let kicker = (!self.kicker.is_empty()).then(|| a.g.words(&self.kicker, font(13.5 * k), inner));
        let small = a.g.words(&hint, font(13.5 * k).height(1.4).lines(3), inner);
        let room = font(size).height(1.45).lines(0);
        let mut heights = vec![];
        for f in &self.fields {
            let mut high = line;
            if f.rows > 1 {
                let most = ((a.g.h * 0.4) / line).floor().max(2.0) * line;
                high = a.g.words(&f.f.text, room, inner - 28.0 * k).h.max(f.rows as f32 * line).min(most);
            }
            heights.push(high + 20.0 * k);
        }
        // Chips go on as many lines as they need.
        let ct = font(15.0 * k);
        let mut lay: Vec<Vec<(f32, f32, f32)>> = vec![];
        let mut chips_h = vec![];
        for c in &self.chips {
            let (mut x, mut y) = (0.0, 0.0);
            let mut l = vec![];
            for chip in &c.list {
                let cw = (a.g.wide(&chip.label, ct)
                    + if chip.icon.is_empty() {
                        32.0
                    } else if chip.label.is_empty() {
                        46.0
                    } else {
                        52.0
                    } * k)
                    .min(inner);
                if x > 0.0 && x + cw > inner {
                    x = 0.0;
                    y += 46.0 * k;
                }
                l.push((x, y, cw));
                x += cw + 8.0 * k;
            }
            lay.push(l);
            chips_h.push(y + 38.0 * k + if c.title.is_empty() { 0.0 } else { 26.0 * k });
        }
        let h = 26.0 * k
            + kicker.as_ref().map_or(0.0, |w| w.h + 2.0 * k)
            + title.h
            + 16.0 * k
            + heights.iter().map(|h| h + 10.0 * k).sum::<f32>()
            + chips_h.iter().map(|h| h + 14.0 * k).sum::<f32>()
            + if hint.is_empty() { 0.0 } else { small.h + 2.0 * k }
            + 18.0 * k
            + 40.0 * k
            + 24.0 * k;
        let shake = {
            let t = a.ui.since(self.shake, 0.0, 0.32);
            if t < 1.0 { (t * 18.0).sin() * (1.0 - t) * 7.0 * k } else { 0.0 }
        };
        let (x0, mut y) = (((a.g.w - w) / 2.0 + shake).round(), ((a.g.h - h) * 0.44).max(12.0 * k).round());
        a.panel_typing(r(x0, y, w, h), 20.0 * k);
        let x = x0 + 28.0 * k;
        y += 26.0 * k;
        if let Some(t) = &kicker {
            a.g.say(t, x, y, QUIET);
            y += t.h + 2.0 * k;
        }
        if let Some(i) = self.icon {
            a.g.icon(i, x, y + 3.0 * k, 24.0 * k, 2.0, white(0.9));
        }
        a.g.say(&title, x + icon, y, white(1.0));
        y += title.h + 16.0 * k;
        for i in 0..self.fields.len() {
            let b = r(x, y, inner, heights[i]);
            let key = self.field_id(i);
            a.ui.row = 1 + i as u32;
            let on = self.on == Some(i) && !a.ui.off;
            a.ui.put(&a.g, key, b, Act::None).first = i == 0;
            let hot = a.ui.hot(key);
            a.g.block(
                b,
                12.0 * k,
                white(if on {
                    0.13
                } else if hot {
                    0.12
                } else {
                    0.09
                }),
            );
            if on {
                a.g.frame(b.grow(-0.75 * k), 11.5 * k, 1.5 * k, white(0.85));
            }
            let t = r(b.x + 14.0 * k, b.y + 10.0 * k, b.w - 28.0 * k, b.h - 20.0 * k);
            self.fields[i].at = t;
            let mut f = std::mem::take(&mut self.fields[i].f);
            a.draw_field(&mut f, t, size, on);
            self.fields[i].f = f;
            y += b.h + 10.0 * k;
        }
        let mut row = 1 + self.fields.len() as u32;
        for (n, c) in self.chips.iter().enumerate() {
            if !c.title.is_empty() {
                a.g.text(&c.title, x, y, font(13.5 * k), inner, QUIET);
                y += 26.0 * k;
            }
            let mut was = 0.0;
            for (i, (cx, cy, cw)) in lay[n].iter().enumerate() {
                if *cy != was {
                    row += 1;
                    was = *cy;
                }
                let chip = &c.list[i];
                let key = id(("chip", n, i));
                let b = r(x + cx, y + cy, *cw, 38.0 * k);
                a.ui.row = row;
                let on = c.on == Some(i);
                a.ui.put(&a.g, key, b, Act::Tell(1000 + (n * 100 + i) as u32)).first = on;
                let hot = a.ui.hot(key);
                a.g.block(b, b.h, if on { white(0.95) } else { white(if hot { 0.2 } else { 0.11 }) });
                let ink = if on { INK } else { white(1.0) };
                if chip.icon.is_empty() {
                    a.g.text(&chip.label, b.x, b.cy() - 10.0 * k, ct.centre(), b.w, ink);
                } else if chip.label.is_empty() {
                    a.g.icon(chip.icon, b.cx() - 9.0 * k, b.cy() - 9.0 * k, 18.0 * k, 2.0, ink);
                } else {
                    a.g.icon(chip.icon, b.x + 14.0 * k, b.cy() - 8.5 * k, 17.0 * k, 2.0, ink);
                    a.g.text(&chip.label, b.x + 38.0 * k, b.cy() - 10.0 * k, ct, b.w - 50.0 * k, ink);
                }
                a.ring(key, b, b.h / 2.0);
            }
            row += 1;
            y += was + 38.0 * k + 14.0 * k;
        }
        if !hint.is_empty() {
            a.g.say(&small, x, y + 2.0 * k, if self.wrong.is_empty() { QUIET } else { LATE });
            y += small.h + 2.0 * k;
        }
        y += 18.0 * k;
        a.ui.row = row + 1;
        let mut bx = x0 + w - 28.0 * k;
        for (n, label, main) in [(1u32, self.main.clone(), true), (2, "Cancel".to_string(), false)] {
            let bw = a.g.wide(&label, font(15.5 * k).label().weight(600)) + 44.0 * k;
            bx -= bw;
            a.small(id(("form", n)), r(bx, y, bw, 40.0 * k), &label, None, main, Act::Tell(n));
            bx -= 10.0 * k;
        }
        let mut ex = x;
        for i in 0..self.extras.len() {
            let (icon, label) = (self.extras[i].0, self.extras[i].1.clone());
            let bw = a.g.wide(&label, font(15.5 * k).label().weight(600)) + 62.0 * k;
            let bw = if ex + bw > bx { 44.0 * k } else { bw };
            a.small(
                id(("form extra", i)),
                r(ex, y, bw, 40.0 * k),
                if bw < 50.0 * k { "" } else { &label },
                Some(icon),
                false,
                Act::Tell(10 + i as u32),
            );
            ex += bw + 10.0 * k;
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => self.go(a),
            2 => {
                self.back(a);
                a.close(false);
            }
            n if n >= 1000 => {
                let (c, i) = ((n as usize - 1000) / 100, (n as usize - 1000) % 100);
                let c = &mut self.chips[c];
                c.on = if c.on == Some(i) && !c.must { None } else { Some(i) };
            }
            n => {
                let f = self.extras[n as usize - 10].2.clone();
                f(a, self);
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        self.find(a);
        if p.key == Key::Enter && p.ctrl {
            self.go(a);
            return true;
        }
        let Some(i) = self.on else { return false };
        let k = a.px();
        let many = self.fields[i].rows > 1;
        if p.key == Key::Enter {
            if many && p.shift {
                self.fields[i].f.put("\n");
            } else if !p.again {
                self.go(a);
            }
            return true;
        }
        if p.pad {
            return false;
        }
        let did = self.fields[i].f.key(p, &mut a.os, a.t);
        if did == Did::Changed {
            self.wrong.clear();
        }
        match did {
            Did::Line(d, s) => {
                let w = self.fields[i].at.w;
                let mut f = std::mem::take(&mut self.fields[i].f);
                let ok = a.line_field(&mut f, SIZE * k, w, d, s);
                self.fields[i].f = f;
                ok
            }
            Did::Nothing => matches!(p.key, Key::Left | Key::Right | Key::Back | Key::Delete | Key::Char(_) | Key::Space) && !p.ctrl,
            _ => true,
        }
    }
    fn text(&mut self, a: &mut App, t: &str) {
        self.find(a);
        if let Some(i) = self.on {
            self.fields[i].f.put(t);
            self.fields[i].f.blink = a.t;
            self.wrong.clear();
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let k = a.px();
        match m {
            Mouse::Down(x, y) => {
                let Some(i) = self.fields.iter().position(|f| f.at.grow(12.0 * k).has(x, y)) else { return false };
                self.on = Some(i);
                let at = self.fields[i].at;
                let again = a.t - self.clicked.0 < 0.4 && (self.clicked.1 - x).abs() + (self.clicked.2 - y).abs() < 6.0 * k;
                self.clicked = (a.t, x, y);
                let mut f = std::mem::take(&mut self.fields[i].f);
                a.click_field(&mut f, at, SIZE * k, x, y, false);
                if again {
                    let p = f.at;
                    f.word(p);
                }
                self.fields[i].f = f;
                self.pull = if again { None } else { Some(i) };
                true
            }
            Mouse::Move(x, y) => {
                let Some(i) = self.pull else { return false };
                let at = self.fields[i].at;
                let mut f = std::mem::take(&mut self.fields[i].f);
                a.click_field(&mut f, at, SIZE * k, x, y, true);
                self.fields[i].f = f;
                true
            }
            Mouse::Up(..) => self.pull.take().is_some(),
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        let k = a.px();
        if let Some(i) = self.on {
            self.fields[i].f.scroll += dy * 60.0 * k;
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if !self.key.is_empty() {
            let now: Vec<String> = self.fields.iter().map(|f| f.f.text.clone()).collect();
            if now != self.first && now.iter().any(|t| !t.trim().is_empty()) {
                a.drafts.insert(self.key.clone(), now);
            } else {
                a.drafts.remove(&self.key);
            }
        }
        false
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
}

/* ---------- A box to choose from ---------- */

#[derive(Clone, Default)]
pub struct Cell {
    pub key: u64,
    pub title: String,
    pub about: String,
    pub icon: &'static str,
    pub src: Option<Src>,
    pub at: (f32, f32),
    /// It has a switch: on or off.
    pub on: Option<bool>,
    /// A small picture in place of the icon.
    pub badge: Option<Badge>,
    pub act: Act,
    pub alt: Act,
}
/// The picture of a website. Without one it's the first letter of its name.
#[derive(Clone, Default)]
pub struct Badge {
    pub src: Option<Src>,
    /// It needs a light ground.
    pub dark: bool,
}
type Make = Rc<dyn Fn(&mut App, &str) -> Vec<Cell>>;
pub struct Chooser {
    name: &'static str,
    title: String,
    about: String,
    wide: f32,
    size: (f32, f32),
    make: Make,
    cells: Vec<Cell>,
    filter: Option<Field>,
    at: R,
    buttons: Vec<(&'static str, String, Act)>,
    main: Option<Main>,
    note: String,
    scroll: Scroll,
    last: u64,
    begun: bool,
    empty: String,
    on: bool,
    view: R,
    take: Option<Take>,
    paste: Option<Act>,
}
type Take = Rc<dyn Fn(&mut App, &[String])>;
type Main = Rc<dyn Fn(&App) -> Option<(String, Act)>>;
impl Chooser {
    /// wide: the box. size: the smallest width of one thing, and its height.
    pub fn new(
        name: &'static str,
        title: &str,
        wide: f32,
        size: (f32, f32),
        make: impl Fn(&mut App, &str) -> Vec<Cell> + 'static,
    ) -> Chooser {
        Chooser {
            name,
            title: title.into(),
            about: String::new(),
            wide,
            size,
            make: Rc::new(make),
            cells: vec![],
            filter: None,
            at: R::default(),
            buttons: vec![],
            main: None,
            note: String::new(),
            scroll: Scroll::default(),
            last: 0,
            begun: false,
            empty: "Nothing here yet.".into(),
            on: false,
            view: R::default(),
            take: None,
            paste: None,
        }
    }
    /// What to do with files that are dropped on it, and with Ctrl+V.
    pub fn takes(mut self, f: impl Fn(&mut App, &[String]) + 'static) -> Self {
        self.take = Some(Rc::new(f));
        self
    }
    pub fn pastes(mut self, a: Act) -> Self {
        self.paste = Some(a);
        self
    }
    pub fn about(mut self, t: &str) -> Self {
        self.about = t.into();
        self
    }
    pub fn empty(mut self, t: &str) -> Self {
        self.empty = t.into();
        self
    }
    /// A few words under the list.
    pub fn note(mut self, t: &str) -> Self {
        self.note = t.into();
        self
    }
    /// The button for everything you picked. It can change its words, and be gone while there's nothing to do.
    pub fn main(mut self, f: impl Fn(&App) -> Option<(String, Act)> + 'static) -> Self {
        self.main = Some(Rc::new(f));
        self
    }
    pub fn filter(mut self, hint: &str) -> Self {
        self.filter = Some(Field::new("", hint, false));
        self.on = true;
        self
    }
    pub fn button(mut self, icon: &'static str, label: &str, a: Act) -> Self {
        self.buttons.push((icon, label.into(), a));
        self
    }
    fn fill(&mut self, a: &mut App) {
        let t = self.filter.as_ref().map_or(String::new(), |f| f.text.clone());
        self.cells = self.make.clone()(a, &t);
    }
}
impl View for Chooser {
    fn name(&self) -> &'static str {
        self.name
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn typing(&self) -> bool {
        self.on
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        Some(Writes { at_once: false, ..Writes::find(self.filter.as_mut()?) })
    }
    fn closing(&self) -> Sound {
        Sound::Close
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.fill(a);
        }
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.fill(a);
        }
        let k = a.px();
        let fid = id(("filter", self.name));
        if a.ui.focus != 0 {
            self.on = self.filter.is_some() && a.ui.focus == fid;
        }
        let w = (self.wide * k).min(a.g.w - 32.0 * k);
        let inner = w - 56.0 * k;
        let gap = 14.0 * k;
        let cols = (((inner + gap) / (self.size.0 * k + gap)).floor() as usize).max(1);
        let cw = (inner - gap * (cols - 1) as f32) / cols as f32;
        let ch = self.size.1 * k;
        let rows = self.cells.len().div_ceil(cols);
        let title = a.g.words(&self.title, font(24.0 * k).bold().height(1.25).lines(2), inner);
        let about = (!self.about.is_empty()).then(|| a.g.words(&self.about, font(15.0 * k).height(1.4).lines(3), inner));
        let top = 26.0 * k
            + title.h
            + about.as_ref().map_or(0.0, |t| t.h + 6.0 * k)
            + 16.0 * k
            + if self.filter.is_some() { 58.0 * k } else { 0.0 };
        let note = (!self.note.is_empty()).then(|| a.g.words(&self.note, font(13.5 * k).height(1.4).lines(3), inner));
        let foot = 18.0 * k + 40.0 * k + 24.0 * k + note.as_ref().map_or(0.0, |t| t.h + 14.0 * k);
        let empty = (rows == 0).then(|| a.g.words(&self.empty, font(16.0 * k).height(1.45).lines(0), inner));
        let all = empty.as_ref().map_or(rows as f32 * (ch + gap) - gap, |t| (t.h + 14.0 * k).max(60.0 * k));
        let room = (a.g.h - 32.0 * k - top - foot).max(ch * 0.8);
        let vh = all.min(room);
        let h = top + vh + foot;
        let (x0, y0) = (((a.g.w - w) / 2.0).round(), ((a.g.h - h) * 0.46).max(12.0 * k).round());
        a.panel(r(x0, y0, w, h), 20.0 * k);
        let x = x0 + 28.0 * k;
        let mut y = y0 + 26.0 * k;
        a.g.say(&title, x, y, white(1.0));
        y += title.h;
        if let Some(t) = &about {
            a.g.say(t, x, y + 6.0 * k, QUIET);
            y += t.h + 6.0 * k;
        }
        y += 16.0 * k;
        if let Some(mut f) = self.filter.take() {
            let b = r(x, y, inner, 44.0 * k);
            a.ui.row = 1;
            a.ui.put(&a.g, fid, b, Act::None).first = true;
            a.g.block(b, 12.0 * k, white(if self.on { 0.13 } else { 0.09 }));
            if self.on && !a.ui.off {
                a.g.frame(b.grow(-0.75 * k), 11.5 * k, 1.5 * k, white(0.85));
            }
            a.g.icon("search", b.x + 14.0 * k, b.cy() - 9.0 * k, 18.0 * k, 2.0, QUIET);
            let t = r(b.x + 42.0 * k, b.y + 10.0 * k, b.w - 56.0 * k, b.h - 20.0 * k);
            self.at = t;
            let on = self.on && !a.ui.off;
            a.draw_field(&mut f, t, SIZE * k, on);
            self.filter = Some(f);
            y += 58.0 * k;
        }
        if a.ui.focus != self.last {
            self.last = a.ui.focus;
            if a.ui.keys
                && let Some(i) = self.cells.iter().position(|c| c.key == a.ui.focus)
            {
                let cy = (i / cols) as f32 * (ch + gap);
                self.scroll.max = f32::MAX;
                self.scroll.show(cy, cy + ch, vh, 20.0 * k, 20.0 * k);
            }
        }
        let at = self.scroll.step(&mut a.ui, all - vh);
        let view = r(x0 + 12.0 * k, y - 8.0 * k, w - 24.0 * k, vh + 16.0 * k);
        self.view = r(x, y, inner, vh);
        if let Some(t) = &empty {
            a.g.say(t, x, y + 4.0 * k, QUIET);
        }
        a.g.clip(a.g.on_screen(view));
        a.ui.seen = Some(a.g.on_screen(view));
        let mut row = 10;
        for (i, c) in self.cells.iter().enumerate() {
            let b = r(x + (i % cols) as f32 * (cw + gap), y + (i / cols) as f32 * (ch + gap) - at, cw, ch);
            if i % cols == 0 {
                row += 1;
            }
            a.ui.row = row;
            let s = a.ui.put(&a.g, c.key, b, c.act.clone());
            s.alt = c.alt.clone();
            s.first = i == 0 && self.filter.is_none();
            if b.bottom() < view.y || b.y > view.bottom() {
                continue;
            }
            a.draw_cell(c, b);
        }
        a.ui.seen = None;
        a.g.unclip();
        y += vh + 18.0 * k;
        if let Some(t) = &note {
            a.g.say(t, x, y - 2.0 * k, QUIET);
            y += t.h + 14.0 * k;
        }
        a.ui.row = row + 1;
        let mut bx = x0 + w - 28.0 * k;
        let main = self.main.as_ref().and_then(|f| f(a));
        if let Some((label, act)) = &main {
            let bw = a.g.wide(label, font(15.5 * k).label().weight(600)) + 44.0 * k;
            bx -= bw;
            a.small(id("chooser main"), r(bx, y, bw, 40.0 * k), label, None, true, act.clone());
            bx -= 10.0 * k;
        }
        let bw = a.g.wide("Close", font(15.5 * k).label().weight(600)) + 44.0 * k;
        bx -= bw;
        a.small(id("chooser close"), r(bx, y, bw, 40.0 * k), "Close", None, self.buttons.is_empty() && main.is_none(), Act::Tell(2));
        let mut ex = x;
        for (i, (icon, label, act)) in self.buttons.iter().enumerate() {
            let bw = a.g.wide(label, font(15.5 * k).label().weight(600)) + 62.0 * k;
            a.small(id(("chooser", i)), r(ex, y, bw, 40.0 * k), label, Some(icon), false, act.clone());
            ex += bw + 10.0 * k;
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == 2 {
            a.close(false);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if a.ui.focus != 0 {
            self.on = self.filter.is_some() && a.ui.focus == id(("filter", self.name));
        }
        if p.key == Key::Char('v')
            && p.ctrl
            && let Some(f) = self.paste.clone()
            && a.os.has_picture()
        {
            a.run(f, 0);
            return true;
        }
        if !self.on || p.pad {
            return false;
        }
        if p.key == Key::Right
            && p.plain()
            && self.filter.as_ref().is_some_and(|f| f.text.is_empty())
            && let Some(c) = self.cells.first()
        {
            self.on = false;
            a.ui.set(c.key);
            a.sound(Sound::Move);
            return true;
        }
        if p.key == Key::Enter {
            if let Some(c) = self.cells.first().cloned() {
                a.sound(Sound::Choose);
                a.run(c.act, 0);
            }
            return true;
        }
        let Some(f) = &mut self.filter else { return false };
        match f.key(p, &mut a.os, a.t) {
            Did::Changed => {
                self.scroll.to = 0.0;
                self.fill(a);
                true
            }
            Did::Nothing => matches!(p.key, Key::Left | Key::Right | Key::Back | Key::Delete | Key::Char(_) | Key::Space) && !p.ctrl,
            Did::Line(..) => false,
            _ => true,
        }
    }
    fn text(&mut self, a: &mut App, t: &str) {
        if let Some(f) = &mut self.filter {
            f.put(t);
            f.blink = a.t;
            self.scroll.to = 0.0;
            self.fill(a);
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.scroll.by(dy * 90.0 * a.px());
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        let Some(f) = self.take.clone() else { return false };
        f(a, paths);
        true
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        if let Mouse::Down(x, y) = m
            && self.at.grow(12.0 * a.px()).has(x, y)
            && let Some(mut f) = self.filter.take()
        {
            self.on = true;
            a.click_field(&mut f, self.at, SIZE * a.px(), x, y, false);
            self.filter = Some(f);
            return true;
        }
        false
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
}

/* ---------- The options menu ---------- */

pub struct Entry {
    pub icon: &'static str,
    pub label: String,
    pub act: Act,
    /// Some space above it.
    pub gap: bool,
}
pub struct Options {
    list: Vec<Entry>,
    at: R,
    title: String,
}
impl Options {
    /// at: what it belongs to. It opens beside or below that.
    pub fn new(title: &str, at: R) -> Options {
        Options { list: vec![], at, title: title.into() }
    }
    pub fn add(&mut self, icon: &'static str, label: &str, f: impl Fn(&mut App) + 'static) {
        self.list.push(Entry {
            icon,
            label: label.into(),
            gap: false,
            act: act(move |a| {
                a.menu_at = a.with_view::<Options, _>(|v, _| v.at);
                a.close(true);
                a.settle();
                f(a);
                a.menu_at = None;
            }),
        });
    }
    pub fn gap(&mut self) {
        if let Some(l) = self.list.last_mut() {
            l.gap = true;
        }
    }
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}
impl View for Options {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        "options"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn sort(&self) -> Sort {
        Sort::Menu
    }
    fn closing(&self) -> Sound {
        Sound::Close
    }
    fn draw(&mut self, a: &mut App) {
        if let Some(l) = self.list.last_mut() {
            l.gap = false;
        }
        let k = a.px();
        let t = font(16.0 * k).label();
        let (ih, pad) = (41.0 * k, 8.0 * k);
        let head = if self.title.is_empty() { 0.0 } else { 34.0 * k };
        let w = (self.list.iter().map(|e| a.g.wide(&e.label, t)).fold(0.0, f32::max) + 82.0 * k).within(230.0 * k, 460.0 * k);
        let h = pad * 2.0 + head + self.list.iter().map(|e| ih + if e.gap { 9.0 * k } else { 0.0 }).sum::<f32>();
        let below = self.at.bottom() + 10.0 * k;
        let y = if below + h <= a.g.h - 12.0 * k {
            below
        } else if self.at.y - 10.0 * k - h >= 12.0 * k {
            self.at.y - 10.0 * k - h
        } else {
            (a.g.h - h - 12.0 * k).max(12.0 * k)
        };
        let x = self.at.x.min(a.g.w - w - 16.0 * k).max(16.0 * k);
        let b = r(x.round(), y.round(), w, h);
        a.keep_clear = Some(b);
        a.panel(b, 16.0 * k);
        let mut y = b.y + pad;
        if head > 0.0 {
            a.g.text(&self.title, b.x + 20.0 * k, y + 8.0 * k, font(13.5 * k), w - 40.0 * k, QUIET);
            y += head;
        }
        for (i, e) in self.list.iter().enumerate() {
            let key = id(("option", i));
            let c = r(b.x + pad, y, w - pad * 2.0, ih);
            a.ui.row = i as u32 + 1;
            a.ui.put(&a.g, key, c, e.act.clone()).first = true;
            let on = a.ui.is(key) && a.ui.keys || a.ui.hot(key);
            if on {
                a.g.block(c, 10.0 * k, white(0.17));
            }
            let ink = if e.label.starts_with("Delete") { LATE } else { white(1.0) };
            a.g.icon(e.icon, c.x + 13.0 * k, c.cy() - 9.5 * k, 19.0 * k, 2.0, ink);
            a.g.text(&e.label, c.x + 46.0 * k, c.cy() - 11.0 * k, t, c.w - 56.0 * k, ink);
            y += ih;
            if e.gap {
                a.g.fill(r(c.x + 12.0 * k, y + 4.0 * k, c.w - 24.0 * k, k), white(0.12));
                y += 9.0 * k;
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if matches!(p.key, Key::Left | Key::Right) {
            return true;
        }
        if p.key == Key::Char('o') && !p.again {
            a.close(false);
            return true;
        }
        false
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
}

impl App {
    /// The dark box behind a pop-up.
    pub fn panel(&mut self, b: R, radius: f32) {
        let k = self.px();
        self.ui.cover(&self.g, b);
        self.g.shadow(b.moved(0.0, 18.0 * k), 60.0 * k, 0.55);
        self.g.glass(b, radius, PANEL, 0.3);
    }
    /// A pop-up with something to type in.
    fn panel_typing(&mut self, b: R, radius: f32) {
        self.panel(b, radius);
        if self.ui.layer == self.ui.top {
            self.typing.around = self.g.on_screen(b);
        }
    }
    /// A button in a pop-up.
    pub fn small(&mut self, key: u64, b: R, label: &str, icon: Option<&'static str>, main: bool, act: Act) {
        let k = self.px();
        self.ui.put(&self.g, key, b, act).first = main;
        let hot = self.ui.hot(key);
        let lit = self.ui.lit(key);
        let full = main || lit;
        self.g.block(b, b.h, if full { accent(if hot { 0.9 } else { 1.0 }) } else { white(if hot { 0.26 } else { 0.16 }) });
        let ink = if full { on_accent() } else { white(1.0) };
        let t = font(15.5 * k).label().weight(if main { 600 } else { 500 });
        let tw = if label.is_empty() { 0.0 } else { self.g.wide(label, t) };
        let is = if icon.is_some() { 18.0 * k } else { 0.0 };
        let gap = if is > 0.0 && tw > 0.0 { 8.0 * k } else { 0.0 };
        let mut x = b.cx() - (tw + is + gap) / 2.0;
        if let Some(i) = icon {
            self.g.icon(i, x, b.cy() - is / 2.0, is, 2.0, ink);
            x += is + gap;
        }
        if tw > 0.0 {
            let w = self.g.words(label, t, tw + 4.0 * k);
            self.g.say(&w, x, b.cy() - w.h / 2.0, ink);
        }
        self.ring(key, b, b.h / 2.0);
    }
    /// The picture of a website on a small tile, light or dark so that it can be seen.
    fn draw_badge(&mut self, p: &Badge, name: &str, b: R) {
        let k = self.px();
        let rad = 11.0 * k;
        match &p.src {
            Some(s) => {
                self.g.block(b, rad, if p.dark { white(0.94) } else { white(0.12) });
                let d = 7.0 * k;
                self.art(s, Size::Small, r(b.x + d, b.y + d, b.w - 2.0 * d, b.h - 2.0 * d), 4.0 * k, (0.5, 0.5));
            }
            None => {
                self.g.block(b, rad, white(0.12));
                let c: String = name.chars().next().map_or(String::new(), |c| c.to_uppercase().collect());
                let t = self.g.words(&c, font(18.0 * k).weight(600).centre(), b.w);
                self.g.say(&t, b.x, b.cy() - t.h / 2.0, white(0.9));
            }
        }
    }
    /// One thing in a box to choose from: a picture with its name, or an icon with a few words.
    pub fn draw_cell(&mut self, c: &Cell, b: R) {
        let k = self.px();
        let hot = self.ui.hot(c.key);
        let rad = 14.0 * k;
        match (&c.src, c.on) {
            (Some(s), None) if !c.icon.is_empty() => {
                self.art(s, Size::Card, b, rad, c.at);
                self.g.blend(
                    b,
                    rad,
                    (0.0, b.bottom()),
                    (0.0, b.y),
                    &[
                        (0.0, night(if hot { 0.8 } else { 0.9 })),
                        (0.6, night(if hot { 0.35 } else { 0.5 })),
                        (1.0, night(if hot { 0.12 } else { 0.26 })),
                    ],
                );
                self.g.icon(c.icon, b.x + 16.0 * k, b.y + 16.0 * k, 28.0 * k, 1.8, white(1.0));
                let d = self.g.words(&c.about, font(13.0 * k).height(1.35).lines(2), b.w - 32.0 * k);
                let t = self.g.words(&c.title, font(18.0 * k).weight(600), b.w - 32.0 * k);
                let y = b.bottom() - 14.0 * k - d.h;
                self.g.say(&d, b.x + 16.0 * k, y, white(0.88));
                self.g.say(&t, b.x + 16.0 * k, y - t.h - 1.0 * k, white(1.0));
                self.ring(c.key, b, rad);
            }
            (Some(s), _) => {
                let name = !c.title.is_empty();
                let p = r(b.x, b.y, b.w, b.h - if name { 28.0 * k } else { 0.0 });
                self.art(s, Size::Card, p, rad, c.at);
                if c.on == Some(true) {
                    self.g.frame(p.grow(-1.0 * k), rad, 2.0 * k, white(0.9));
                    let d = 26.0 * k;
                    self.g.dot(p.right() - d * 0.8, p.y + d * 0.8, d / 2.0, white(1.0));
                    self.g.icon("check", p.right() - d * 0.8 - 8.0 * k, p.y + d * 0.8 - 8.0 * k, 16.0 * k, 3.0, INK);
                }
                if hot {
                    self.g.block(p, rad, white(0.08));
                }
                if name {
                    self.g.text(&c.title, b.x + 2.0 * k, p.bottom() + 6.0 * k, font(13.5 * k), b.w - 4.0 * k, QUIET);
                }
                self.ring(c.key, p, rad);
            }
            (None, Some(on)) => {
                self.g.block(b, rad, white(if hot { 0.16 } else { 0.08 }));
                let mut x = 52.0 * k;
                if let Some(p) = &c.badge {
                    x = 64.0 * k;
                    self.draw_badge(p, &c.title, r(b.x + 12.0 * k, b.cy() - 20.0 * k, 40.0 * k, 40.0 * k));
                } else {
                    self.g.icon(c.icon, b.x + 16.0 * k, b.cy() - 11.0 * k, 22.0 * k, 2.0, white(if on { 1.0 } else { 0.6 }));
                }
                let t = self.g.words(&c.title, font(16.0 * k).weight(500), b.w - x - 52.0 * k);
                let d = (!c.about.is_empty()).then(|| self.g.words(&c.about, font(13.0 * k), b.w - x - 52.0 * k));
                let h = t.h + d.as_ref().map_or(0.0, |d| d.h);
                let y = b.cy() - h / 2.0;
                self.g.say(&t, b.x + x, y, white(1.0));
                if let Some(d) = d {
                    self.g.say(&d, b.x + x, y + t.h, QUIET);
                }
                self.tick_mark(b.right() - 38.0 * k, b.cy() - 11.0 * k, 22.0 * k, on, hot);
                self.ring(c.key, b, rad);
            }
            _ if b.h < 100.0 * k => {
                self.g.block(b, rad, white(if hot { 0.16 } else { 0.08 }));
                self.g.icon(c.icon, b.x + 18.0 * k, b.cy() - 12.0 * k, 24.0 * k, 1.8, white(1.0));
                let w = b.w - 76.0 * k;
                let t = self.g.words(&c.title, font(16.0 * k).weight(600), w);
                let d = self.g.words(&c.about, font(13.0 * k), w);
                let y = b.cy() - (t.h + d.h) / 2.0;
                self.g.say(&t, b.x + 58.0 * k, y, white(1.0));
                self.g.say(&d, b.x + 58.0 * k, y + t.h, QUIET);
                self.ring(c.key, b, rad);
            }
            _ => {
                self.g.block(b, rad, white(if hot { 0.16 } else { 0.08 }));
                self.g.icon(c.icon, b.x + 18.0 * k, b.y + 18.0 * k, 28.0 * k, 1.8, white(1.0));
                let d = self.g.words(&c.about, font(13.0 * k).height(1.35).lines(2), b.w - 36.0 * k);
                let t = self.g.words(&c.title, font(17.0 * k).weight(600), b.w - 36.0 * k);
                let y = b.bottom() - 16.0 * k - d.h;
                self.g.say(&d, b.x + 18.0 * k, y, QUIET);
                self.g.say(&t, b.x + 18.0 * k, y - t.h - 2.0 * k, white(1.0));
                self.ring(c.key, b, rad);
            }
        }
    }
}
