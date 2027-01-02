//! Pages over the home screen: everything in a section as a grid, all to-dos, and the trophies.
use crate::{app::*, base::*, cups, cups::all::Won, gfx::*, home::*, pics::*, sounds::Sound, ui::*, vault::*, world};
use std::rc::Rc;

/// What scrolls on a page. It follows the focus.
#[derive(Default)]
pub struct Body {
    pub scroll: Scroll,
    last: u64,
    cells: Vec<(u64, f32, f32)>,
}
impl Body {
    /// Brings what's focused into view. Call it before the cells are drawn again.
    pub fn follow(&mut self, a: &mut App, view: f32) {
        let u = a.u;
        if a.ui.focus != self.last {
            self.last = a.ui.focus;
            if a.ui.keys
                && let Some(c) = self.cells.iter().find(|c| c.0 == self.last)
            {
                self.scroll.max = f32::MAX;
                self.scroll.show(c.1, c.2, view, 34.0 * u, 118.0 * u);
            }
        }
        self.cells.clear();
    }
    /// Remembers where something begins and ends, both counted from the top of all of it.
    pub fn at(&mut self, key: u64, from: f32, to: f32) {
        debug_assert!(to >= from, "a row that ends ({to}) before it begins ({from})");
        self.cells.push((key, from, to));
    }
    /// Whether something is near enough to be put down for the mouse and the keys: at most two screens from where the page is or is
    /// going, or what you're on. Thousands of rows nobody sees would cost time in every picture.
    pub fn near(&self, a: &App, key: u64, from: f32, to: f32) -> bool {
        let h = a.g.h;
        key == a.ui.focus
            || a.ui.want == Some(key)
            || [self.scroll.at, self.scroll.to].iter().any(|s| to > s - h * 2.0 && from < s + h * 3.0)
    }
    pub fn begin(&mut self, a: &mut App, y: f32) {
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        a.g.soft_clip(
            r(0.0, y - 16.0 * u, w, h - y + 16.0 * u - 44.0 * u),
            [0.0, 22.0 * u, 0.0, if self.scroll.max > 0.5 { 72.0 * u } else { 0.0 }],
        );
        a.ui.seen = Some(r(0.0, y - 12.0 * u, w, h - y - 40.0 * u));
    }
    pub fn end(&mut self, a: &mut App, hints: &[(Cap, &'static str)]) {
        a.ui.seen = None;
        a.g.unsoft();
        if a.top_view_is_drawn() {
            a.draw_hints(hints);
        }
    }
}
/// A choice in a row of them: an icon, its name, whether it's on and what it does.
pub type Choice = (Option<&'static str>, String, bool, Act);

impl App {
    pub fn top_view_is_drawn(&self) -> bool {
        !self.ui.off && self.ui.layer == self.ui.top
    }
    pub fn pill_width(&self, label: &str, icon: bool) -> f32 {
        let size = self.m(14.0, 21.0);
        let tw = if label.is_empty() { 0.0 } else { self.g.wide(label, font(size).weight(500)) };
        if label.is_empty() { self.m(38.0, 56.0) } else { tw + if icon { size * 1.52 } else { 0.0 } + 56.0 * self.u }
    }
    /// The top of a page: the sections, a way back, its name and its buttons. Returns where the page itself begins.
    pub fn page_head(&mut self, title: &str, count: &str, buttons: Vec<(Option<&'static str>, String, Act)>) -> f32 {
        // A floating window has no room for the app's own top, and it's only the page.
        let small = self.in_float();
        if !small {
            self.draw_top();
        }
        let u = self.u;
        let (y, h) = (if small { 16.0 * u } else { self.top_y() + self.m(34.0, 44.0) + 30.0 * u }, self.m(38.0, 56.0));
        self.ui.row = 2;
        // Nothing to go back to in a small window: its cross closes it.
        let back = if small && self.views.len() < 2 {
            r(self.edge() - 24.0 * u, y, 0.0, h)
        } else {
            self.pill(id("page back"), (self.edge(), y), "", Some("arrow-left"), 0.0, false, act(|a| a.back()))
        };
        // When there's too little room, buttons keep only their icon.
        let mut buttons = buttons;
        let tw = self.g.wide(title, font(self.m(26.0, 44.0)).bold().apart(-0.01));
        let room = self.g.w - self.edge() - back.right() - 24.0 * u - tw - 40.0 * u;
        loop {
            let all: f32 = buttons.iter().map(|b| self.pill_width(&b.1, b.0.is_some()) + 14.0 * u).sum();
            if all <= room {
                break;
            }
            let Some(b) = buttons.iter_mut().find(|b| b.0.is_some() && !b.1.is_empty()) else { break };
            b.1.clear();
        }
        let mut right = self.g.w - self.edge();
        for (i, (icon, label, act)) in buttons.into_iter().enumerate().rev() {
            let bw = self.pill_width(&label, icon.is_some());
            right -= bw;
            self.pill(id(("page button", i)), (right, y), &label, icon, 0.0, false, act);
            right -= 14.0 * u;
        }
        let x = back.right() + 24.0 * u;
        let t = self.g.words(title, font(self.m(26.0, 44.0)).bold().apart(-0.01), (right - x - 90.0 * u).max(80.0 * u));
        let ty = y + (h - t.h) / 2.0;
        self.g.say(&t, x, ty, white(1.0));
        if !count.is_empty() {
            let s = self.m(15.0, 24.0);
            self.g.text(
                count,
                x + t.w + 18.0 * u,
                ty + t.h - self.m(26.0, 44.0) * 0.27 - s * 1.06,
                font(s),
                (right - x - t.w - 18.0 * u).max(10.0),
                QUIET,
            );
        }
        y + h + 26.0 * u
    }
    /// How wide a row of these gets when it doesn't have to break.
    pub fn choices_width(&self, list: &[&str]) -> f32 {
        let (size, u) = (self.m(13.5, 17.0), self.px());
        let t = font(size).weight(500);
        list.iter().map(|l| self.g.wide(l, t) + 32.0 * u).sum::<f32>() + 9.0 * u * list.len().saturating_sub(1) as f32 + 2.0
    }
    /// A row of choices. They go on as many lines as they need. Returns how high it all is.
    pub fn choices(&mut self, key: &str, x: f32, y: f32, width: f32, list: &[Choice]) -> f32 {
        let (h, size, u) = (self.m(32.0, 40.0), self.m(13.5, 17.0), self.px());
        let t = font(size).weight(500);
        let (mut cx, mut cy) = (x, y);
        for (i, (icon, label, on, act)) in list.iter().enumerate() {
            let tw = self.g.wide(label, t);
            let is = if icon.is_some() { size * 1.1 } else { 0.0 };
            let gap = if is > 0.0 { 7.0 * u } else { 0.0 };
            let cw = tw + is + gap + 32.0 * u;
            if cx > x && cx + cw > x + width {
                cx = x;
                cy += h + 9.0 * u;
                self.ui.row += 1;
            }
            let b = r(cx, cy, cw, h);
            let k = id((key, i));
            let hot = self.ui.hot(k);
            let on_ = self.ui.ease(k ^ 5, *on as u8 as f32, 0.15);
            self.ui.put(&self.g, k, b, act.clone()).first = *on;
            self.g.block(b, h, mix(white(if hot { 0.26 } else { 0.14 }), accent(0.96), on_));
            let ink = mix(white(1.0), on_accent(), on_);
            if let Some(i) = icon {
                self.g.icon(i, b.x + 16.0 * u, b.cy() - is / 2.0, is, 2.0, ink);
            }
            let w = self.g.words(label, t, tw + 4.0);
            self.g.say(&w, b.x + 16.0 * u + is + gap, b.cy() - w.h / 2.0 - size * 0.02, ink);
            self.ring(k, b, h / 2.0);
            cx += cw + 9.0 * u;
        }
        cy + h - y
    }
}

/* ---------- Everything in a section ---------- */

/// Every note of one kind, a whole section, or all your games, as a grid.
pub struct Shelf {
    section: String,
    kind: Option<String>,
    only: Option<String>,
    new: bool,
    items: Vec<Rc<Item>>,
    /// Their ids, one for each.
    keys: Vec<u64>,
    all: usize,
    body: Body,
    begun: bool,
}
fn cell_id(i: &str) -> u64 {
    id(("shelf", i))
}
impl Shelf {
    fn things(&self) -> bool {
        self.section == "Games" || self.section == "Apps"
    }
    fn fill(&mut self, a: &mut App) {
        let s = &self.section;
        let mut l: Vec<Item> = if self.things() {
            a.things.all().filter(|t| t.sort.section() == s && !a.s.hidden.contains(&t.id)).map(|t| a.thing_item(t)).collect()
        } else {
            let paths: Vec<String> =
                if s.is_empty() { a.v.notes.keys().filter(|p| !p.starts_with("Templates/")).cloned().collect() } else { a.v.notes_in(s) };
            self.all = paths.len();
            paths
                .into_iter()
                .filter(|p| self.kind.as_ref().is_none_or(|k| a.v.kind_of(p).is_some_and(|x| x.id == k)))
                .filter(|p| self.only.as_ref().is_none_or(|o| a.v.section_of(p).unwrap_or_default() == *o))
                .map(|p| a.note_item(&p))
                .collect()
        };
        if self.new {
            let when: std::collections::HashMap<String, i64> = a.recents().into_iter().collect();
            l.sort_by_key(|i| std::cmp::Reverse(when.get(&i.id).copied().unwrap_or_else(|| a.v.note(&i.id).map_or(0, |n| n.time))));
        } else {
            l.sort_by(|a, b| natural(&a.title, &b.title));
        }
        if self.things() {
            self.all = l.len();
        }
        self.keys = l.iter().map(|i| cell_id(&i.id)).collect();
        self.items = l.into_iter().map(Rc::new).collect();
    }
    fn again(&mut self, a: &mut App) {
        self.fill(a);
        self.body.scroll.to = 0.0;
    }
}
impl View for Shelf {
    fn name(&self) -> &'static str {
        "shelf"
    }
    fn changed(&mut self, a: &mut App) {
        self.fill(a);
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Open")];
        if self.keys.contains(&a.ui.focus) {
            l.push((Cap::Options, "Options"));
        }
        l.extend([(Cap::Back, "Back"), (Cap::Search, "Search"), (Cap::Left, ""), (Cap::Right, "Switch section")]);
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.fill(a);
            a.ui.want = self.keys.first().copied();
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let kind = self.kind.as_deref().and_then(kind);
        a.ui.fallback = self.keys.first().copied().unwrap_or(id("page back"));
        let title = match kind {
            Some(k) => k.many.to_string(),
            None if self.section.is_empty() => "All notes".into(),
            None if self.section == "Games" => "All games".into(),
            None if self.section == "Apps" => "Apps and tiles".into(),
            None => last(&self.section).into(),
        };
        let mut buttons = vec![(
            Some(if self.new { "clock" } else { "list" }),
            if self.new { "Latest first".to_string() } else { "A to Z".into() },
            Act::Tell(1),
        )];
        if let Some(k) = kind {
            let n = k.id;
            buttons.push((Some("plus"), format!("New {}", k.one.to_lowercase()), act(move |a| a.new_note(n, None))));
        } else {
            match self.section.as_str() {
                "World" => buttons.push((Some("plus"), "New".into(), act(|a| a.choose_kind(None)))),
                "Projects" => buttons.push((Some("plus"), "New project".into(), act(|a| a.new_project()))),
                "School" => buttons.push((Some("plus"), "New class".into(), act(|a| a.new_class()))),
                "Games" => buttons.push((Some("plus"), "Add a game".into(), act(|a| a.choose_program(true)))),
                "Apps" => buttons.push((Some("plus"), "Add a tile".into(), act(|a| a.choose_program(false)))),
                _ => {}
            }
        }
        let mut y = a.page_head(&title, &self.items.len().to_string(), buttons);
        a.ui.row = 3;
        let chips: Vec<Choice> = if self.section.is_empty() {
            let mut l: Vec<Choice> = vec![(None, "Everything".into(), self.only.is_none(), Act::Tell(100))];
            for (i, s) in a.v.section_list().iter().enumerate() {
                l.push((Some(style(s).1), last(s).into(), self.only.as_ref() == Some(s), Act::Tell(101 + i as u32)));
            }
            l.push((Some("folder"), "Everything else".into(), self.only.as_deref() == Some(""), Act::Tell(199)));
            l
        } else if self.section == "World" && self.all > 0 {
            let mut l: Vec<Choice> = vec![(None, "Everything".into(), kind.is_none(), Act::Tell(200))];
            for (i, k) in KINDS.iter().enumerate() {
                l.push((Some(k.icon), k.many.into(), self.kind.as_deref() == Some(k.id), Act::Tell(201 + i as u32)));
            }
            l
        } else {
            vec![]
        };
        if !chips.is_empty() {
            y += a.choices("shelf choice", edge, y, w - edge * 2.0, &chips) + 28.0 * u;
        }
        a.ui.row += 1;
        let row0 = a.ui.row;
        let tall = self.section == "Games";
        let (gx, gy) = (22.0 * u, 28.0 * u);
        let least = a.m(120.0, if tall { 186.0 } else { 178.0 });
        let room = w - edge * 2.0;
        let cols = (((room + gx) / (least + gx)).floor() as usize).max(2);
        let cw = (room - gx * (cols - 1) as f32) / cols as f32;
        let ah = if tall { cw * 1.42 } else { cw };
        let size = a.m(13.0, 18.0);
        let ch = ah + 10.0 * u + size * 1.3 * 2.0 + size * 0.86 * 1.33;
        if self.items.is_empty() {
            let t = match kind {
                Some(k) => format!("{}. Make your first one with the button above.", k.about),
                None => "Nothing here yet.".into(),
            };
            a.g.text(&t, edge, y + 12.0 * u, font(a.m(15.0, 21.0)).height(1.4).lines(3), (700.0 * u).min(room), QUIET);
        }
        let rows = self.items.len().div_ceil(cols);
        let all = 12.0 * u + rows as f32 * (ch + gy) + 104.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        for n in 0..self.items.len() {
            let (c, l) = (n % cols, n / cols);
            let top = 12.0 * u + l as f32 * (ch + gy);
            let b = r(edge + c as f32 * (cw + gx), y + top - at, cw, ah);
            let key = self.keys[n];
            self.body.at(key, top, top + ch);
            // (The first one is always there: it's where you come in from above.)
            if n > 0 && !self.body.near(a, key, top, top + ch) {
                continue;
            }
            let i = self.items[n].clone();
            a.ui.row = row0 + l as u32;
            let (it, it2) = (i.clone(), i.clone());
            {
                let s = a.ui.put(&a.g, key, r(b.x, b.y, cw, ch), act(move |a| a.open_item(&it)));
                s.alt = act(move |a| a.options(Item::clone(&it2), false));
                s.first = c == 0 && l == 0;
            }
            if b.y > h || b.y + ch < y - 30.0 * u {
                continue;
            }
            let rad = 16.0 * u;
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let p = b.zoomed(1.0 + 0.02 * hot);
            if i.thing().is_some() {
                a.draw_face(&i, p, rad, 0.4);
            } else {
                let src = i.cover.clone().filter(|c| !a.pics.failed(c, Size::Card)).unwrap_or(i.art.clone());
                let at = if i.cover.is_some() { a.focal(&i.id) } else { (0.5, 0.5) };
                a.art(&src, Size::Card, p, rad, at);
            }
            let (open, done) = i.tasks;
            if open + done > 0 {
                let bh = a.m(3.0, 4.0);
                let t = r(p.x + 11.0 * u, p.bottom() - 10.0 * u - bh, p.w - 22.0 * u, bh);
                a.g.block(t, bh, night(0.35));
                a.g.block(t, bh, white(0.34));
                let k = done as f32 / (open + done) as f32;
                if k > 0.0 {
                    a.g.block(r(t.x, t.y, (t.w * k).max(bh), bh), bh, white(1.0));
                }
            }
            if i.pinned {
                let s = a.m(17.0, 22.0);
                let (x, y) = (p.right() - 8.0 * u - s, p.y + 8.0 * u);
                a.g.dot(x + s / 2.0, y + s / 2.0, s / 2.0, night(0.66));
                a.g.icon("pin", x + s * 0.21, y + s * 0.21, s * 0.58, 2.2, white(1.0));
            }
            if hot > 0.0 {
                a.g.block(p, rad, white(0.05 * hot));
            }
            a.ring(key, p, rad);
            let t = a.g.text(
                &i.title,
                b.x + 2.0 * u,
                b.bottom() + 10.0 * u,
                font(size).height(1.3).lines(2).weight(500),
                cw - 4.0 * u,
                white(0.85 + 0.15 * hot),
            );
            let about = match i.thing() {
                Some(t) if t.played > 0 => t.when(a.now),
                _ => i.label.clone(),
            };
            if !about.is_empty() {
                a.g.text(&about, b.x + 2.0 * u, b.bottom() + 11.0 * u + t.1, font(size * 0.86), cw - 4.0 * u, white(0.62));
            }
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => self.new = !self.new,
            100 => self.only = None,
            199 => self.only = Some(String::new()),
            101..199 => self.only = a.v.section_list().get(n as usize - 101).cloned(),
            200 => self.kind = None,
            201.. => self.kind = KINDS.get(n as usize - 201).map(|k| k.id.to_string()),
            _ => return,
        }
        self.again(a);
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 130.0 * a.u);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
}
/// Keys that scroll a page.
pub fn page_key(a: &mut App, b: &mut Body, p: Press) -> bool {
    let d = match p.key {
        Key::PageDown => a.g.h * 0.7,
        Key::PageUp => -a.g.h * 0.7,
        Key::Home => -1e7,
        Key::End => 1e7,
        _ => return false,
    };
    b.scroll.by(d);
    if a.ui.keys {
        let top = b.scroll.to;
        if let Some(c) = b.cells.iter().find(|c| c.1 >= top - 1.0).or(b.cells.last()) {
            a.ui.set(c.0);
            b.last = c.0;
        }
    }
    true
}

/* ---------- To-dos ---------- */

#[derive(Default)]
pub struct TodoPage {
    list: Vec<Todo>,
    body: Body,
    begun: bool,
}
const GROUPS: [(Level, &str); 5] = [
    (Level::Late, "Overdue"),
    (Level::Now, "Today and tomorrow"),
    (Level::Soon, "Next 7 days"),
    (Level::Later, "Later"),
    (Level::None, "No date"),
];
fn line_id(t: &Todo) -> u64 {
    id(("todo line", t.id()))
}
impl TodoPage {
    fn fill(&mut self, a: &mut App) {
        let open = a.facts.todos.clone();
        self.list = a.with_done(open, None);
    }
    fn on(&self, a: &App) -> Option<Todo> {
        self.list.iter().find(|t| line_id(t) == a.ui.focus).cloned()
    }
}
impl View for TodoPage {
    fn name(&self) -> &'static str {
        "todos"
    }
    fn changed(&mut self, a: &mut App) {
        self.fill(a);
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Open")];
        if let Some(t) = self.on(a) {
            l.extend([(Cap::Tick, if t.done { "Undo" } else { "Tick off" }), (Cap::Options, "Options")]);
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.fill(a);
            a.ui.want = self.first(a);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        a.ui.fallback = self.first(a).unwrap_or(id("page back"));
        let n = a.facts.todos.len();
        let y = a.page_head("To-dos", &n.to_string(), vec![(Some("plus"), "Add a to-do".into(), act(|a| a.add_todo(None)))]);
        if self.list.is_empty() {
            a.g.text(
                "Nothing open right now. Write a to-do in any note, such as \"- [ ] Essay, due 15 Jan\", and it shows up here.",
                edge,
                y + 12.0 * u,
                font(a.m(15.0, 21.0)).height(1.4).lines(3),
                (820.0 * u).min(w - edge * 2.0),
                QUIET,
            );
        }
        let (lh, gap, size) = (a.m(46.0, 60.0), 9.0 * u, a.m(14.0, 19.0));
        let head = a.m(14.0, 20.0);
        let wide = w - edge * 2.0;
        let groups: Vec<(&str, Level, Vec<Todo>)> = GROUPS
            .iter()
            .map(|g| (g.1, g.0, self.list.iter().filter(|t| t.level(a.now) == g.0).cloned().collect::<Vec<_>>()))
            .filter(|g| !g.2.is_empty())
            .collect();
        let all: f32 = groups.iter().map(|g| head * 1.4 + 38.0 * u + g.2.len() as f32 * (lh + gap)).sum::<f32>() + 80.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let mut top = 0.0;
        let mut row = 3;
        for (g, (name, level, list)) in groups.into_iter().enumerate() {
            top += if g == 0 { 4.0 } else { 24.0 } * u;
            let words = a.g.words(name, font(head).bold().height(1.4), wide);
            a.g.say(&words, edge, y + top - at, if level == Level::Late { LATE } else { white(0.92) });
            a.g.text(&list.len().to_string(), edge + words.w + 12.0 * u, y + top - at, font(head).height(1.4), 80.0 * u, white(0.55));
            top += head * 1.4 + 14.0 * u;
            for t in list {
                a.ui.row = row;
                row += 1;
                let key = line_id(&t);
                let b = r(edge, y + top - at, wide, lh);
                self.body.at(key, top - if row == 4 { 60.0 * u } else { 0.0 }, top + lh);
                top += lh + gap;
                let (p, line, t2) = (t.path.clone(), t.line, t.clone());
                {
                    let s = a.ui.put(&a.g, key, b, act(move |a| a.open_note(&p, Some(line))));
                    s.alt = act(move |a| a.todo_options(t2.clone()));
                    s.first = true;
                }
                if b.y > h || b.bottom() < y - 20.0 * u {
                    continue;
                }
                a.todo_line(&t, key, b, size, true);
            }
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0 * a.u);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if matches!(p.key, Key::Char('x') | Key::Space) && p.plain() && !p.again {
            match self.on(a) {
                Some(t) => a.tick(&t),
                None => a.sound(crate::sounds::Sound::End),
            }
            return true;
        }
        page_key(a, &mut self.body, p)
    }
}
impl TodoPage {
    fn first(&self, a: &App) -> Option<u64> {
        GROUPS.iter().find_map(|g| self.list.iter().find(|t| t.level(a.now) == g.0)).map(line_id)
    }
}
impl App {
    /// One to-do on a line: the circle, what to do, where it's from and when it's due.
    pub fn todo_line(&mut self, t: &Todo, key: u64, b: R, size: f32, from: bool) {
        let u = self.u;
        let hot = self.ui.ease(key ^ 3, (self.ui.hot(key) || self.ui.lit(key)) as u8 as f32, 0.15);
        let rad = 14.0 * u;
        self.g.glass(b, rad, mix(GLASS, GLASS_HOT, hot), 0.1 + 0.2 * hot);
        let d = self.m(19.0, 25.0);
        let x = b.x + 20.0 * u;
        let tick = id((key, "tick"));
        self.tick_mark(x, b.cy() - d / 2.0, d, t.done, self.ui.hot(tick));
        let td = t.clone();
        {
            let s = self.ui.put(&self.g, tick, r(x, b.cy() - d / 2.0, d, d).grow(10.0 * u), act(move |a| a.tick(&td)));
            s.mouse_only = true;
        }
        let dim = if t.done { 0.55 } else { 1.0 };
        let small = font(size * 0.87);
        let mut right = b.right() - 22.0 * u;
        let y = |s: f32| b.cy() - s * 0.665;
        let room = b.w > 560.0 * self.dpi;
        let wide = b.w > 1000.0 * u && b.w > 760.0 * self.dpi;
        if let Some(due) = t.due {
            if wide {
                let w = 190.0 * u;
                self.g.text(&due_date(due, self.now), right - w, y(size * 0.87), small.right(), w, white(0.8 * dim));
                right -= w + 16.0 * u;
            }
            let (text, level) = countdown(due, self.now);
            let mut c = level_colour(level);
            c[3] *= dim;
            let w = self.g.wide(&text, small.bold()) + 2.0;
            self.g.text(&text, right - w, y(size * 0.87), small.bold().right(), w, c);
            right -= w.max(120.0 * u) + 20.0 * u;
        }
        if from && room {
            let w = if wide { 250.0 } else { 150.0 } * u;
            self.g.text(stem(&t.path), right - w, y(size * 0.87), small.right(), w, white(0.62 * dim));
            right -= w + 20.0 * u;
        }
        let tx = x + d + 18.0 * u;
        self.g.text(&t.label, tx, y(size), font(size).strike(t.done), right - tx, white(dim));
        self.ring(key, b, rad);
    }
}

/* ---------- Trophies ---------- */

#[derive(Default)]
pub struct TrophyPage {
    want: Option<String>,
    body: Body,
    begun: bool,
    /// The one that was pressed last gleams once more.
    gleam: Option<(u64, f64)>,
    /// Your games instead of this app.
    games: Option<Vec<Won>>,
}
impl TrophyPage {
    pub fn games_changed(&mut self, a: &mut App) {
        if self.games.is_some() {
            self.games = Some(a.games_won());
        }
    }
    fn draw_games(&mut self, a: &mut App) {
        let l = self.games.clone().unwrap_or_default();
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = l.first().map(|x| cups::all::game_key(&x.0.id));
        }
        a.ui.fallback = l.first().map_or(id(("cup halves", 1)), |x| cups::all::game_key(&x.0.id));
        let y = a.page_head("Trophies", &cups::all::said(&l), vec![]);
        let y = a.cup_halves(y, true);
        a.draw_games_won(&mut self.body, y, &l);
        let h = self.hints(a);
        self.body.end(a, &h);
    }
}
fn trophies_shown(a: &App) -> Vec<world::Trophy> {
    a.trophy_list().into_iter().filter(|t| !t.hidden || t.date.is_some()).collect()
}
fn trophy_key(t: &str) -> u64 {
    id(("trophy", t))
}
impl View for TrophyPage {
    fn name(&self) -> &'static str {
        "trophies"
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        if let Some(g) = &self.games {
            if g.iter().any(|x| cups::all::game_key(&x.0.id) == a.ui.focus) {
                l.push((Cap::Open, "Its trophies"));
            }
        } else if let Some(t) = trophies_shown(a).into_iter().find(|t| trophy_key(t.id) == a.ui.focus) {
            if t.date.is_some() {
                l.push((Cap::Open, "Hear it again"));
            } else if let Some(w) = world::way_to(t.id) {
                l.push((Cap::Open, w.0));
            }
        }
        l.extend([(Cap::Back, "Back"), (Cap::Left, ""), (Cap::Right, "Switch section")]);
        l
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == 5000 || n == 5001 {
            let games = n == 5001;
            if games != self.games.is_some() {
                self.games = games.then(|| a.games_won());
                if games {
                    a.read_all_cups();
                }
                (self.body, self.begun) = (Body::default(), false);
                a.sound(Sound::Choose);
            }
            return;
        }
        if let Some(g) = &self.games {
            if let Some(x) = g.get((n as usize).wrapping_sub(6000)) {
                let t = x.0.clone();
                a.open_cups(&t);
            }
            return;
        }
        let Some(t) = trophies_shown(a).into_iter().nth(n as usize) else { return };
        if t.date.is_some() {
            self.gleam = Some((trophy_key(t.id), a.t));
            a.sound(Sound::Trophy);
        } else if let Some((_, Act::Run(f))) = world::way_to(t.id) {
            a.sound(Sound::Open);
            f(a);
        } else {
            a.sound(Sound::End);
            a.toasts.plain(match t.id {
                "study" => "It comes by itself: open the study site on 7 different days.",
                "days" | "months" => "It comes by itself: open the menu often enough.",
                _ => "It comes once you have all the others.",
            });
        }
    }
    fn draw(&mut self, a: &mut App) {
        if self.games.is_some() {
            return self.draw_games(a);
        }
        let all = trophies_shown(a);
        let key = trophy_key;
        if !self.begun {
            self.begun = true;
            a.ui.want = Some(key(self.want.as_deref().unwrap_or(all[0].id)));
        }
        a.ui.fallback = key(all[0].id);
        let earned = all.iter().filter(|t| t.date.is_some()).count();
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let y = a.page_head("Trophies", &format!("{earned} of {}", all.len()), vec![]);
        let y = a.cup_halves(y, false);
        let gap = 16.0 * u;
        let room = w - edge * 2.0;
        let cols = (((room + gap) / (a.m(280.0, 340.0) + gap)).floor() as usize).max(1);
        let cw = (room - gap * (cols - 1) as f32) / cols as f32;
        let ch = a.m(92.0, 124.0);
        let rows = all.len().div_ceil(cols);
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, 12.0 * u + rows as f32 * (ch + gap) + 104.0 * u - (h - y));
        self.body.begin(a, y);
        for (n, t) in all.iter().enumerate() {
            let top = 12.0 * u + (n / cols) as f32 * (ch + gap);
            let b = r(edge + (n % cols) as f32 * (cw + gap), y + top - at, cw, ch);
            let k = key(t.id);
            a.ui.row = 4 + (n / cols) as u32;
            self.body.at(k, top, top + ch);
            a.ui.put(&a.g, k, b, Act::Tell(n as u32)).first = n == 0;
            if b.y > h || b.bottom() < y - 20.0 * u {
                continue;
            }
            let on = t.date.is_some();
            let line = match &t.date {
                Some(d) => {
                    let n: Vec<i64> = d.split('-').filter_map(|x| x.parse().ok()).collect();
                    if n.len() == 3 {
                        format!("Earned {} {} {}", n[2], MONTHS[(n[1] as usize).within(1, 12) - 1], n[0])
                    } else {
                        "Earned".into()
                    }
                }
                None if t.need > 1 => format!("{} of {}", t.have, t.need),
                None => "Not yet".into(),
            };
            let face = crate::cups::CupFace {
                rank: t.rank,
                name: t.name,
                about: t.goal,
                line,
                part: (!on && t.need > 1).then(|| t.have as f32 / t.need as f32),
                on,
                gleam: self.gleam.filter(|g| g.0 == k).map(|g| g.1),
            };
            a.cup_card(k, b, &face);
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0 * a.u);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
}

impl App {
    /// Opens a page in place of the one that's there, so Back always leads to the tiles.
    pub fn page(&mut self, v: impl View + 'static) {
        let n = v.name();
        if self.top_view().is_some_and(|t| t.name() == n) {
            self.close(true);
        }
        self.open(v);
    }
    pub fn open_todos(&mut self) {
        self.page(TodoPage::default());
    }
    /// section: empty for all notes, or Games and Apps for those.
    pub fn open_shelf(&mut self, section: &str, kind: Option<&str>) {
        self.page(Shelf {
            section: section.into(),
            kind: kind.map(String::from),
            only: None,
            new: section == "Games" || section.is_empty(),
            items: vec![],
            keys: vec![],
            all: 0,
            body: Body::default(),
            begun: false,
        });
    }
    /// What you've earned in all your games.
    pub fn open_game_trophies(&mut self) {
        self.s.add("game trophies");
        self.read_all_cups();
        let games = Some(self.games_won());
        self.page(TrophyPage { games, ..Default::default() });
    }
    pub fn open_trophies(&mut self, id_: Option<&str>) {
        self.page(TrophyPage { want: id_.map(String::from), ..Default::default() });
    }
}
