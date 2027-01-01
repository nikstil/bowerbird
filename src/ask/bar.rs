//! The quick bar: one key anywhere, a few letters, Enter. It's the app's own search in a small window of its own, over whatever you're doing.
use crate::base::Within;
use crate::{app::*, field::*, gfx::*, panes::Which, pics::*, search::Search, sounds::Sound, ui::*};

const WIDE: f32 = 700.0;
/// Room around the card for its shadow.
const EDGE: f32 = 46.0;
const LINE: f32 = 66.0;
const ROW: f32 = 54.0;
const FOOT: f32 = 40.0;
const MOST: usize = 8;

pub struct Bar {
    s: Search,
    line: R,
    pull: bool,
    scroll: Scroll,
    /// What just happened, shown for a moment before it goes away.
    said: Option<(&'static str, String, f64)>,
    /// This one asks once more before it does it.
    sure: Option<usize>,
    list: R,
}
impl Bar {
    pub fn tell(&mut self, a: &mut App, said: (&'static str, String)) {
        self.said = Some((said.0, said.1, a.t));
    }
    fn again(&mut self, a: &mut App) {
        self.s.on = 0;
        self.sure = None;
        self.scroll.to = 0.0;
        self.s.find(a);
    }
    fn go(&mut self, a: &mut App, d: i32) {
        let n = self.s.hits.len() as i32;
        if n == 0 {
            return a.sound(Sound::End);
        }
        // From the last one it goes on with the first.
        let to = if d.abs() == 1 { (self.s.on as i32 + d).rem_euclid(n) } else { (self.s.on as i32 + d).within(0, n - 1) } as usize;
        a.sound(if to == self.s.on { Sound::End } else { Sound::Move });
        self.s.on = to;
        self.sure = None;
        let k = ROW * a.dpi;
        self.scroll.max = f32::MAX;
        self.scroll.show(to as f32 * k, (to + 1) as f32 * k, self.list.h, 0.0, 0.0);
    }
    fn choose(&mut self, a: &mut App, i: usize) {
        let Some(h) = self.s.hits.get(i) else { return a.sound(Sound::End) };
        if let Some(t) = &h.fill {
            let t = t.clone();
            self.s.f.set_all(&t);
            a.sound(Sound::Choose);
            return self.again(a);
        }
        if h.sure && self.sure != Some(i) {
            a.sound(Sound::Popup);
            self.sure = Some(i);
            self.s.on = i;
            return;
        }
        a.sound(Sound::Select);
        let (act, big) = if h.out.some() { (h.out.clone(), false) } else { (h.act.clone(), h.big) };
        a.later.push((act, big));
    }
}
impl View for Bar {
    fn name(&self) -> &'static str {
        "quick"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn typing(&self) -> bool {
        true
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn draw(&mut self, a: &mut App) {
        let d = a.dpi;
        if !self.s.begun {
            self.s.begun = true;
            self.again(a);
        }
        if let Some((_, text, t)) = &self.said {
            let until = t + 0.95 + text.chars().count() as f64 * 0.012;
            if a.t >= until {
                a.close(true);
            } else {
                a.ui.wake_at(until);
            }
        }
        let n = self.s.hits.len();
        let room = ((a.g.h - (2.0 * EDGE + LINE + FOOT + 12.0) * d) / (ROW * d)).floor().max(2.0) as usize;
        // Before you type it stays small.
        let few = if self.s.f.text.trim().is_empty() { 4 } else { MOST };
        let rows = if self.said.is_some() { 0 } else { n.min(few).min(room) };
        let nothing = n == 0 && self.said.is_none();
        let want = LINE
            + if self.said.is_some() {
                0.0
            } else if nothing {
                ROW + FOOT
            } else {
                rows as f32 * ROW + 12.0 + FOOT
            };
        let high = a.ui.ease(id("bar high"), want * d, 0.16);
        let k = glide(a.ui.since(a.views.last().map_or(0.0, |l| l.opened), 0.0, 0.2));
        let b = r(EDGE * d, EDGE * d, a.g.w - 2.0 * EDGE * d, high).moved(0.0, -8.0 * d * (1.0 - k));
        a.ui.cover(&a.g, b);
        a.g.shadow(b.moved(0.0, 12.0 * d), 34.0 * d, 0.62);
        a.g.glass(b, (LINE * d / 2.0).min(28.0 * d), [0.05, 0.058, 0.078, 0.8], 0.34);

        // The line you type in, or what just happened.
        let size = 21.0 * d;
        let cy = b.y + LINE * d / 2.0;
        let s = 23.0 * d;
        if let Some((icon, text, t)) = &self.said {
            let k = glide(((a.t - t) / 0.22).within(0.0, 1.0) as f32);
            if k < 1.0 {
                a.ui.moving = true;
            }
            let c = 32.0 * d;
            a.g.dot(b.x + 34.0 * d, cy, c / 2.0 * (0.6 + 0.4 * k), accent(1.0));
            let s = 17.0 * d;
            a.g.icon(icon, b.x + 34.0 * d - s / 2.0, cy - s / 2.0, s, 2.4, on_accent());
            let w = a.g.words(text, font(17.0 * d).weight(600).lines(2), b.w - 90.0 * d);
            a.g.say(&w, b.x + 62.0 * d, cy - w.h / 2.0, white(k));
            return;
        }
        a.g.icon("search", b.x + 23.0 * d, cy - s / 2.0, s, 2.2, white(0.75));
        self.line = r(b.x + 62.0 * d, cy - size * 1.45 / 2.0, b.w - 62.0 * d - 24.0 * d, size * 1.45);
        a.ui.row = 1;
        a.ui.put(&a.g, id("quick line"), self.line, Act::None).first = true;
        let mut f = std::mem::take(&mut self.s.f);
        a.draw_field(&mut f, self.line, size, true);
        self.s.f = f;

        a.g.clip(b);
        let top = b.y + LINE * d;
        a.g.fill(r(b.x, top - d, b.w, d.max(1.0)), white(0.12));
        if nothing {
            let w = a.g.words("Nothing fits that. Try fewer letters.", font(14.5 * d), b.w - 48.0 * d);
            a.g.say(&w, b.x + 24.0 * d, top + (ROW * d - w.h) / 2.0, QUIET);
        }
        let row = ROW * d;
        self.list = r(b.x, top + 6.0 * d, b.w, rows as f32 * row);
        let at = self.scroll.step(&mut a.ui, n as f32 * row - self.list.h);
        a.g.clip(self.list);
        a.ui.seen = Some(self.list);
        if n > 0 {
            let y = a.ui.ease(id("bar on"), self.s.on as f32 * row, 0.11);
            a.g.block(r(b.x + 8.0 * d, self.list.y + y - at, b.w - 16.0 * d, row), 13.0 * d, white(0.15));
        }
        for i in 0..n {
            let q = r(b.x + 8.0 * d, self.list.y + i as f32 * row - at, b.w - 16.0 * d, row);
            if q.bottom() < self.list.y || q.y > self.list.bottom() {
                continue;
            }
            a.ui.row = 2;
            let key = id(("quick", i));
            a.ui.put(&a.g, key, q, Act::Tell(i as u32)).mouse_only = true;
            let hot = a.ui.ease(key, if a.ui.hot(key) && self.s.on != i { 0.07 } else { 0.0 }, 0.1);
            if hot > 0.002 {
                a.g.block(q, 13.0 * d, white(hot));
            }
            self.draw_row(a, i, q);
        }
        a.ui.seen = None;
        a.g.unclip();
        // A thin mark at the side says that there's more.
        if n > rows && rows > 0 {
            let all = n as f32 * row;
            let (h, k) = (self.list.h * self.list.h / all, at / (all - self.list.h));
            a.g.block(r(b.right() - 5.0 * d, self.list.y + (self.list.h - h) * k, 2.5 * d, h), 2.0 * d, white(0.28));
        }
        self.draw_foot(a, b);
        a.g.unclip();
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.choose(a, n as usize);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.said.is_some() {
            a.close(true);
            return true;
        }
        match p.key {
            Key::Up if !p.ctrl => self.go(a, -1),
            Key::Down if !p.ctrl => self.go(a, 1),
            Key::PageUp => self.go(a, -6),
            Key::PageDown => self.go(a, 6),
            Key::Tab => {
                // Takes over what's selected, so you can go on typing.
                let t = self.s.hits.get(self.s.on).map(|h| h.fill.clone().unwrap_or(h.title.trim_start_matches("= ").to_string()));
                match t {
                    Some(t) => {
                        self.s.f.set_all(&t);
                        self.again(a);
                    }
                    None => a.sound(Sound::End),
                }
            }
            Key::Enter if p.again => {}
            Key::Enter if p.ctrl => {
                let t = self.s.f.text.trim().to_string();
                if t.is_empty() {
                    a.sound(Sound::End);
                } else {
                    a.later.push((act(move |a| if a.s.answers { a.ask_google(&t) } else { a.web_search(None, &t) }), false));
                }
            }
            Key::Enter => self.choose(a, self.s.on),
            Key::Esc if !self.s.f.text.is_empty() && self.sure.is_none() => {
                // First the text goes, then the bar.
                self.s.f.set_all("");
                self.again(a);
            }
            Key::Esc => a.close(true),
            _ => {
                return match self.s.f.key(p, &mut a.os, a.t) {
                    Did::Changed => {
                        self.again(a);
                        true
                    }
                    _ => true,
                };
            }
        }
        true
    }
    fn text(&mut self, a: &mut App, t: &str) {
        if self.said.is_some() {
            return;
        }
        self.s.f.put(t);
        self.s.f.blink = a.t;
        self.again(a);
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.scroll.by(dy * ROW * a.dpi);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let size = 21.0 * a.dpi;
        match m {
            Mouse::Down(x, y) if self.line.grow(8.0 * a.dpi).has(x, y) => {
                let mut f = std::mem::take(&mut self.s.f);
                a.click_field(&mut f, self.line, size, x, y, false);
                self.s.f = f;
                self.pull = true;
                true
            }
            Mouse::Move(x, y) if self.pull => {
                let mut f = std::mem::take(&mut self.s.f);
                a.click_field(&mut f, self.line, size, x, y, true);
                self.s.f = f;
                true
            }
            Mouse::Up(..) => std::mem::take(&mut self.pull),
            _ => false,
        }
    }
}
impl Bar {
    fn draw_row(&mut self, a: &mut App, i: usize, q: R) {
        let d = a.dpi;
        let h = &self.s.hits[i];
        let sure = self.sure == Some(i);
        let s = 34.0 * d;
        let p = r(q.x + 12.0 * d, q.cy() - s / 2.0, s, s);
        let round = 9.0 * d;
        let icon = |a: &mut App, c: Colour, ink: Colour| {
            a.g.block(p, round, c);
            let s = 18.0 * d;
            a.g.icon(h.icon, p.cx() - s / 2.0, p.cy() - s / 2.0, s, 2.1, ink);
        };
        match (&h.src, h.colour) {
            (_, Some(c)) => {
                a.g.block(p, round, crate::colours::paint_of(c));
                a.g.frame(p.grow(-0.5 * d), round, d, white(0.25));
            }
            (Some(Src::Shell(x)), _) => {
                let x = Src::Shell(x.clone());
                match a.pics.get(&x, Size::Tile) {
                    Some(pic) => {
                        a.g.whole(&pic, p.grow(-1.0 * d), 1.0, (0.5, 0.5));
                    }
                    None => icon(a, white(0.12), white(0.95)),
                }
            }
            (Some(src), _) => {
                let src = if a.pics.failed(src, Size::Tile) { Src::Paint("ribbons", h.title.clone(), None) } else { src.clone() };
                a.art(&src, Size::Tile, p, round, h.at);
            }
            _ if sure => icon(a, LATE, white(1.0)),
            _ => icon(a, white(0.13), white(0.95)),
        }
        let kind = a.g.words(&h.kind, font(12.0 * d), 160.0 * d);
        a.g.say(&kind, q.right() - 14.0 * d - kind.w, q.cy() - kind.h / 2.0, QUIET);
        let x = p.right() + 13.0 * d;
        let w = (q.right() - 14.0 * d - kind.w - 14.0 * d - x).max(40.0 * d);
        let big = font(if h.kind == "Sum" { 19.0 } else { 15.5 } * d).weight(600);
        let title = if sure {
            a.g.words("Press Enter once more", big, w)
        } else {
            a.g.rich(&h.title, &if h.marked.0 { crate::search::marks(&h.title, &self.s.words) } else { vec![] }, big, w)
        };
        let about = if sure { h.title.clone() } else { h.about.clone() };
        if about.is_empty() {
            return a.g.say(&title, x, q.cy() - title.h / 2.0, white(1.0));
        }
        let ty = font(12.5 * d);
        let about = a.g.rich(&about, &if h.marked.1 && !sure { crate::search::marks(&h.about, &self.s.words) } else { vec![] }, ty, w);
        let top = q.cy() - (title.h + about.h) / 2.0;
        a.g.say(&title, x, top, white(1.0));
        a.g.say(&about, x, top + title.h, QUIET);
    }
    fn draw_foot(&mut self, a: &mut App, b: R) {
        let d = a.dpi;
        let y = b.bottom() - FOOT * d;
        a.g.fill(r(b.x, y, b.w, d.max(1.0)), white(0.08));
        let (size, high) = (11.5 * d, 19.0 * d);
        let ty = font(size);
        let cy = y + FOOT * d / 2.0;
        let mut x = b.right() - 16.0 * d;
        let verb = match self.s.hits.get(self.s.on) {
            Some(h) if h.fill.is_some() => "Go on typing",
            Some(h) if !h.verb.is_empty() => h.verb,
            Some(h) => match h.kind.as_str() {
                "Power" => "Do it",
                "Window" => "Show",
                "Sum" | "Size" | "Colour" | "Date" => "Copy",
                "Timer" | "Focus" | "Reminder" => "Start",
                "To-do" | "Note" => "Save",
                _ => "Open",
            },
            None => "",
        };
        let web = !self.s.f.text.trim().is_empty();
        // Enter does the same then.
        let asks = self.s.hits.get(self.s.on).is_some_and(|h| h.kind == "Answer");
        for (cap, text) in [
            ("Esc", if web { "Clear" } else { "Close" }),
            (if web && !asks { "Ctrl + Enter" } else { "" }, if a.s.answers { "Ask Google" } else { "Web" }),
            ("Tab", "Take over"),
            ("Enter", verb),
        ] {
            if cap.is_empty() || text.is_empty() {
                continue;
            }
            let w = a.g.words(text, ty, 200.0 * d);
            x -= w.w;
            a.g.say(&w, x, cy - w.h / 2.0, QUIET);
            let cw = a.g.wide(cap, ty) + 13.0 * d;
            x -= cw + 7.0 * d;
            a.draw_cap(cap, r(x, cy - high / 2.0, cw, high), size);
            x -= 16.0 * d;
        }
        // What runs right now is always there to see.
        let runs = a.timer_said().map(|t| ("timer", t.0)).or_else(|| {
            a.next_alarm().filter(|n| n.0.secs > 0).map(|n| {
                (
                    "alarm-clock",
                    format!(
                        "{}{}",
                        if n.0.title.is_empty() { String::new() } else { format!("{} ", crate::base::capital(&n.0.title)) },
                        crate::alarms::left(n.1)
                    ),
                )
            })
        });
        let (icon, text) = runs.unwrap_or(("clock", crate::base::clock(a.now)));
        let next = a.t + 1.0;
        a.ui.wake_at(next);
        let s = 14.0 * d;
        a.g.icon(icon, b.x + 20.0 * d, cy - s / 2.0, s, 2.2, QUIET);
        let w = a.g.words(&text, ty.digits(), 200.0 * d);
        a.g.say(&w, b.x + 41.0 * d, cy - w.h / 2.0, QUIET);
    }
}

impl App {
    /// The key for the quick bar was pressed, wherever you are.
    pub fn quick_bar(&mut self) {
        if self.pane_open(Which::Quick) {
            return self.close_pane(Which::Quick);
        }
        self.answer_away();
        let s = self.os.screen();
        let d = s.dpi;
        let w = ((WIDE + 2.0 * EDGE) * d).min(s.free[2] as f32);
        let h = ((2.0 * EDGE + LINE + MOST as f32 * ROW + 12.0 + FOOT) * d).min(s.free[3] as f32);
        let x = s.free[0] + (s.free[2] - w as i32) / 2;
        // Its line sits a little above the middle of the screen.
        let y = s.free[1] + ((s.free[3] as f32 * 0.31 - (EDGE + LINE / 2.0) * d).max(0.0) as i32).min(s.free[3] - h as i32);
        let bar = Bar {
            s: Search::small(),
            line: R::default(),
            pull: false,
            scroll: Scroll::default(),
            said: None,
            sure: None,
            list: R::default(),
        };
        if self.open_pane(Which::Quick, [x, y, w as i32, h as i32], d, true, Box::new(bar)) {
            self.s.add("quickbar");
            self.sound(Sound::Popup);
            self.audio.flush(self.t);
        }
    }
}
