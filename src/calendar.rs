//! A month at a glance: exams, to-dos, lectures and the time you worked. One day is shown up close.
use crate::{app::*, base::*, focus::spent, gfx::*, pages::*, pics::Src, sounds::Sound, ui::*, vault::*};
use std::collections::BTreeMap;

pub const VIOLET: Colour = [0.46, 0.35, 0.86, 1.0];
/// The colours of the year, from January to December.
const COLOURS: [usize; 12] = [11, 6, 7, 8, 2, 9, 0, 5, 10, 3, 4, 1];
#[derive(Clone)]
enum Thing {
    Exam(Exam),
    Todo(Todo),
    /// Its note and its class.
    Lecture(String, String),
}
impl Thing {
    fn key(&self) -> u64 {
        match self {
            Thing::Exam(e) => id(("cal exam", &e.title, e.due.at)),
            Thing::Todo(t) => id(("cal todo", t.id())),
            Thing::Lecture(p, _) => id(("cal lecture", p)),
        }
    }
    fn title(&self) -> &str {
        match self {
            Thing::Exam(e) => &e.title,
            Thing::Todo(t) => &t.label,
            Thing::Lecture(_, c) => c,
        }
    }
}
struct Pull {
    todo: Todo,
    from: (f32, f32),
    on: bool,
}
/// The month a day is in: its first day, how many it has, the Monday the page begins with and the number of weeks.
fn month(day: i64) -> (i64, i64, i64, i64) {
    let (y, m, _) = civil(day * DAY);
    let first = days_from(y, m, 1);
    let len = days_from(y + (m == 12) as i64, m % 12 + 1, 1) - first;
    let lead = (weekday(first * DAY) as i64 + 6) % 7;
    (first, len, first - lead, (lead + len + 6) / 7)
}
fn day_id(d: i64) -> u64 {
    id(("cal day", d))
}
/// The day at the end of a note's name, and the name without it.
fn dated(name: &str) -> Option<(i64, &str)> {
    let at = name.len().checked_sub(10).filter(|n| name.is_char_boundary(*n))?;
    let mut p = name[at..].split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, d) = (p.next()??, p.next()??, p.next()??);
    if p.next().is_some() || !(1900..2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from(y, m, d);
    (civil(day * DAY).2 == d).then(|| (day, name[..at].trim_end_matches([' ', '-', ',', '–'])))
}
/// "Tomorrow", "In 12 days", "3 days ago"
fn away(n: i64) -> String {
    match n {
        0 => "Today".into(),
        1 => "Tomorrow".into(),
        -1 => "Yesterday".into(),
        n if n > 0 => format!("In {n} days"),
        n => format!("{} days ago", -n),
    }
}

impl App {
    pub fn open_calendar(&mut self, day: Option<i64>) {
        if self.top_view().is_some_and(|v| v.name() == "calendar") {
            return;
        }
        self.page(Calendar { day: day.unwrap_or(self.now.div_euclid(DAY)), ..Default::default() });
    }
    /// The calendar, to find another day for a to-do.
    pub fn pick_day(&mut self, t: &Todo) {
        let day = t.due.map_or(self.now, |d| d.at.max(self.now)).div_euclid(DAY);
        if self
            .with_view::<Calendar, _>(|v, a| {
                v.pick = Some(t.clone());
                v.was = true;
                v.day = day;
                a.ui.want = Some(day_id(day));
            })
            .is_some()
        {
            return;
        }
        self.page(Calendar { day, pick: Some(t.clone()), ..Default::default() });
    }
}

#[derive(Default)]
pub struct Calendar {
    day: i64,
    days: BTreeMap<i64, Vec<Thing>>,
    cells: Vec<(i64, R)>,
    right: Vec<(u64, f32, f32)>,
    next: Vec<i64>,
    scroll: Scroll,
    body: Body,
    begun: bool,
    /// The to-do you're finding a day for.
    pick: Option<Todo>,
    pull: Option<Pull>,
    side: f32,
    rolled: f32,
    last: u64,
    /// What was selected in the last picture.
    focus: u64,
    /// The day stands beside the month.
    two: bool,
    /// It was open before you went looking for a day.
    was: bool,
}
impl Calendar {
    fn fill(&mut self, a: &App) {
        let mut m: BTreeMap<i64, Vec<Thing>> = BTreeMap::new();
        let (exams, todos) = a.v.dated(a.now);
        for e in exams {
            m.entry(e.due.at.div_euclid(DAY)).or_default().push(Thing::Exam(e));
        }
        for p in a.v.notes.keys().filter(|p| !p.starts_with("Templates/")) {
            if let Some((d, name)) = dated(stem(p)) {
                m.entry(d).or_default().push(Thing::Lecture(p.clone(), if name.is_empty() { "Note".into() } else { name.into() }));
            }
        }
        for t in todos {
            let d = t.due.unwrap().at.div_euclid(DAY);
            let l = m.entry(d).or_default();
            if !l.iter().any(|x| matches!(x, Thing::Exam(e) if e.path == t.path && t.label.contains(&e.title))) {
                l.push(Thing::Todo(t));
            }
        }
        self.days = m;
    }
    fn go(&mut self, a: &mut App, day: i64) {
        let day = day.within(-25_000, 80_000);
        let turned = month(day).0 != month(self.day).0;
        self.side = if day > self.day { 1.0 } else { -1.0 };
        self.day = day;
        a.ui.want = Some(day_id(day));
        a.sound(if turned { Sound::Page } else { Sound::Move });
    }
    fn turn(&mut self, a: &mut App, n: i64) {
        let to = add_months(self.day * DAY, n).div_euclid(DAY);
        self.go(a, to);
    }
    fn on(&self, a: &App) -> bool {
        a.ui.focus == day_id(self.day)
    }
    fn here(&self, a: &App) -> Option<Thing> {
        self.days.get(&self.day)?.iter().find(|t| t.key() == a.ui.focus).cloned()
    }
    /// The day's to-do moves here.
    fn put(&mut self, a: &mut App, t: &Todo, day: i64) {
        if t.due.is_some_and(|d| d.at.div_euclid(DAY) == day) {
            return a.sound(Sound::End);
        }
        a.due_on(t, day);
    }
}
impl View for Calendar {
    fn pulls(&self, a: &App) -> (bool, bool) {
        let (x, y) = a.down_at;
        (false, self.pull.is_none() && !(self.two && self.cells.iter().any(|c| c.1.has(x, y))))
    }
    fn name(&self) -> &'static str {
        "calendar"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.fill(a);
        }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        if self.pick.is_some() {
            l.push((Cap::Open, "Choose this day"));
        } else if self.on(a) {
            l.push((Cap::Open, "This day"));
        } else {
            l.push((Cap::Open, "Open"));
            if let Some(Thing::Todo(t)) = self.here(a) {
                l.extend([(Cap::Tick, if t.done { "Undo" } else { "Tick off" }), (Cap::Options, "Options")]);
            }
        }
        if a.pad.is_none() {
            if self.pick.is_none() {
                l.push((Cap::Text("T"), "Add a to-do"));
            }
            l.extend([(Cap::Text("PgUp"), ""), (Cap::Text("PgDn"), "Month")]);
        } else {
            l.extend([(Cap::Text("L2"), ""), (Cap::Text("R2"), "Month")]);
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        let m = civil(self.day * DAY).1 as usize - 1;
        Some(Src::Paint("horizon", MONTHS[m].into(), Some(COLOURS[m])))
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.4, ..PAGE_LOOK }
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.fill(a);
            a.ui.want = Some(day_id(self.day));
        }
        let moved = std::mem::replace(&mut self.focus, a.ui.focus) != a.ui.focus;
        if moved
            && let Some((d, _)) = self.cells.iter().find(|c| day_id(c.0) == a.ui.focus)
            && *d != self.day
        {
            self.side = if *d > self.day { 1.0 } else { -1.0 };
            self.day = *d;
        }
        a.ui.fallback = day_id(self.day);
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let today = a.now.div_euclid(DAY);
        let (first, len, start, weeks) = month(self.day);
        let (year, m, _) = civil(first * DAY);
        let title = format!("{} {year}", MONTHS[m as usize - 1]);
        let l: Vec<(Option<&'static str>, String, Act)> = vec![
            (Some("chevron-left"), String::new(), Act::Tell(1)),
            (Some("chevron-right"), String::new(), Act::Tell(2)),
            (None, "Today".into(), Act::Tell(3)),
        ];
        let told = self.pick.as_ref().map_or(String::new(), |t| format!("A new day for \"{}\"", t.label));
        let y = a.page_head(&title, &told, l);
        let two = w / u > 1240.0;
        self.two = two;
        let gap = 40.0 * u;
        let pw = if two { (w * 0.27).max(a.m(300.0, 400.0)) } else { w - edge * 2.0 };
        let gw = if two { w - edge * 2.0 - pw - gap } else { w - edge * 2.0 };
        let head = a.m(18.0, 25.0) + 6.0 * u;
        let g = a.m(3.0, 7.0);
        let room = h - y - 74.0 * u;
        let cw = (gw - g * 6.0) / 7.0;
        let ch = if two { (room - head - g * (weeks - 1) as f32) / weeks as f32 } else { a.m(46.0, 62.0) };
        let gh = head + ch * weeks as f32 + g * (weeks - 1) as f32;
        let mut at = 0.0;
        if !two {
            self.body.follow(a, h - y);
            let all = gh + 30.0 * u + self.high(a, pw) + 110.0 * u;
            at = self.body.scroll.step(&mut a.ui, all - (h - y));
            self.body.begin(a, y);
        }
        // The month.
        let s = a.m(11.5, 15.0);
        let y0 = y - at;
        for i in 0..7usize {
            let name = WEEKDAYS[(i + 1) % 7];
            a.g.text(
                if cw > 100.0 * a.px() { name } else { &name[..3] },
                edge + i as f32 * (cw + g) + 12.0 * u,
                y0,
                font(s).weight(500),
                cw - 12.0 * u,
                white(if i > 4 { 0.5 } else { 0.7 }),
            );
        }
        let come = glide(a.ui.ease_from(id(("cal month", first)), 0.0, 1.0, 0.36));
        a.g.save();
        if come < 1.0 {
            a.g.shift((1.0 - come) * 46.0 * u * self.side, 0.0);
            a.g.fade(0.25 + 0.75 * come);
        }
        self.cells.clear();
        let over = self.pull.as_ref().is_some_and(|p| p.on);
        for i in 0..weeks * 7 {
            let d = start + i;
            let (row, col) = ((i / 7) as u32, (i % 7) as f32);
            let b = r(edge + col * (cw + g), y0 + head + row as f32 * (ch + g), cw, ch);
            self.cells.push((d, b));
            a.ui.row = 3 + row;
            let key = day_id(d);
            if !two {
                self.body.at(key, b.y + at - y - if row == 0 { 60.0 * u } else { 0.0 }, b.bottom() + at - y);
            }
            {
                let p = a.ui.put(&a.g, key, b, Act::Tell(1000 + i as u32));
                p.first = d == self.day;
            }
            self.cell(a, d, b, key, d >= first && d < first + len, today, over);
        }
        a.g.restore();
        // The day.
        let (px, py) = if two { (edge + gw + gap, y) } else { (edge, y0 + gh + 30.0 * u) };
        self.panel(a, r(px, py, pw, if two { room } else { 1e6 }), today, at - y);
        if !two {
            let l = self.hints(a);
            self.body.end(a, &l);
        } else if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
        // What you're dragging.
        if let Some(p) = &self.pull
            && p.on
        {
            let (mx, my) = a.ui.mouse();
            let t = font(a.m(12.5, 16.0)).weight(600);
            let k = a.g.words(&p.todo.label, t, 260.0 * u);
            let b = r(mx + 12.0 * u, my + 8.0 * u, k.w + 30.0 * u, k.h + 18.0 * u);
            a.g.shadow(b, 18.0 * u, 0.5);
            a.g.block(b, 12.0 * u, white(0.96));
            a.g.say(&k, b.x + 15.0 * u, b.y + 9.0 * u, INK);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => self.turn(a, -1),
            2 => self.turn(a, 1),
            3 => {
                let t = a.now.div_euclid(DAY);
                self.go(a, t);
            }
            4 => a.add_todo_on(self.day),
            1000..2000 => {
                let Some(d) = self.cells.get(n as usize - 1000).map(|c| c.0) else { return };
                self.day = d;
                if let Some(t) = self.pick.take() {
                    if !self.was {
                        a.close(false);
                        a.settle();
                    }
                    if t.due.is_none_or(|x| x.at.div_euclid(DAY) != d) {
                        a.due_on(&t, d);
                    }
                    return;
                }
                if a.ui.keys {
                    match self.right.first() {
                        Some(k) => {
                            let k = k.0;
                            a.ui.set(k);
                            a.sound(Sound::Select);
                        }
                        None => a.sound(Sound::End),
                    }
                } else {
                    a.sound(Sound::Move);
                }
            }
            2000.. => {
                if let Some(d) = self.next.get(n as usize - 2000).copied() {
                    self.go(a, d);
                }
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.plain() {
            return false;
        }
        let on = self.on(a);
        let at = self.right.iter().position(|k| k.0 == a.ui.focus);
        let head = (0..4usize).any(|i| a.ui.focus == id(("page button", i))) || a.ui.focus == id("page back");
        let col = (self.day - month(self.day).2) % 7;
        match p.key {
            Key::Left if on => self.go(a, self.day - 1),
            Key::Right if on => {
                if col == 6
                    && !p.again
                    && let Some(k) = self.right.first()
                {
                    let k = k.0;
                    a.ui.set(k);
                    a.sound(Sound::Move);
                } else {
                    self.go(a, self.day + 1)
                }
            }
            Key::Down if on => self.go(a, self.day + 7),
            Key::Up if on => {
                if self.day - month(self.day).2 < 7 {
                    a.ui.set(id(("page button", 2usize)));
                    a.sound(Sound::Move);
                } else {
                    self.go(a, self.day - 7);
                }
            }
            Key::Down if head => {
                a.ui.set(day_id(self.day));
                a.sound(Sound::Move);
            }
            Key::Left if at.is_some() => {
                a.ui.set(day_id(self.day));
                a.sound(Sound::Move);
            }
            Key::Right if at.is_some() => a.sound(Sound::End),
            Key::Up | Key::Down if at.is_some() => {
                let i = at.unwrap() as i32 + if p.key == Key::Up { -1 } else { 1 };
                if i < 0 {
                    a.ui.set(id(("page button", 2usize)));
                    a.sound(Sound::Move);
                } else if let Some(k) = self.right.get(i as usize) {
                    let k = k.0;
                    a.ui.set(k);
                    a.sound(Sound::Move);
                } else {
                    a.sound(Sound::End);
                }
            }
            Key::PageUp => self.turn(a, -1),
            Key::PageDown => self.turn(a, 1),
            Key::Home => {
                let t = a.now.div_euclid(DAY);
                self.go(a, t);
            }
            Key::End => {
                let (f, n, ..) = month(self.day);
                self.go(a, f + n - 1);
            }
            Key::Char('t') if !p.again && self.pick.is_none() => a.add_todo_on(self.day),
            Key::Char('x') | Key::Space if !p.again => match self.here(a) {
                Some(Thing::Todo(t)) => a.tick(&t),
                _ => a.sound(Sound::End),
            },
            _ => return false,
        }
        true
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.was && self.pick.take().is_some() {
            a.sound(Sound::Cancel);
            return true;
        }
        false
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        let (x, y) = a.ui.mouse();
        if self.two && self.cells.iter().any(|c| c.1.has(x, y)) {
            self.rolled += dy;
            if self.rolled.abs() >= 1.0 {
                let n = self.rolled.signum();
                self.rolled = 0.0;
                let to = add_months(self.day * DAY, n as i64).div_euclid(DAY);
                self.go(a, to);
            }
        } else if self.two {
            self.scroll.by(dy * 110.0 * a.u);
        } else {
            self.body.scroll.by(dy * 120.0 * a.u);
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                self.pull = None;
                let on = a.ui.under(x, y).map(|s| s.id);
                if let Some(Thing::Todo(t)) = self.days.get(&self.day).and_then(|l| l.iter().find(|t| Some(t.key()) == on)) {
                    self.pull = Some(Pull { todo: t.clone(), from: (x, y), on: false });
                } else if self.pick.is_none()
                    && let Some((d, b)) = self.cells.iter().find(|c| c.1.has(x, y))
                    && on == Some(day_id(*d))
                    && let Some(t) = self.line_at(a, *d, *b, y)
                {
                    self.pull = Some(Pull { todo: t, from: (x, y), on: false });
                }
                false
            }
            Mouse::Move(x, y) => {
                let Some(p) = &mut self.pull else { return false };
                if !p.on && (x - p.from.0).hypot(y - p.from.1) > 8.0 * a.dpi {
                    p.on = true;
                    a.ui.held = 0;
                    a.sound(Sound::Move);
                }
                p.on
            }
            Mouse::Up(x, y) => {
                let Some(p) = self.pull.take() else { return false };
                if !p.on {
                    return false;
                }
                match self.cells.iter().find(|c| c.1.has(x, y)).map(|c| c.0) {
                    Some(d) => self.put(a, &p.todo, d),
                    None => a.sound(Sound::Back),
                }
                true
            }
        }
    }
}
impl Calendar {
    /// How the lines in a day's box are laid out: where they start, how high they are and how many fit.
    fn lines(a: &App, b: R) -> (f32, f32, usize) {
        let u = a.u;
        let top = a.m(24.0, 38.0);
        let lh = a.m(15.5, 21.0);
        let n = if b.w < 84.0 * a.px() { 0 } else { ((b.h - top - 4.0 * u) / lh).floor().max(0.0) as usize };
        (top, lh, n)
    }
    fn line_at(&self, a: &App, day: i64, b: R, y: f32) -> Option<Todo> {
        let (top, lh, n) = Self::lines(a, b);
        let i = ((y - b.y - top) / lh).floor();
        if i < 0.0 || i as usize >= n {
            return None;
        }
        let l = self.days.get(&day)?;
        if l.len() > n && i as usize == n - 1 {
            return None;
        }
        match l.get(i as usize)? {
            Thing::Todo(t) => Some(t.clone()),
            _ => None,
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn cell(&self, a: &mut App, d: i64, b: R, key: u64, inside: bool, today: i64, over: bool) {
        let u = a.u;
        let on = d == self.day;
        let (hot, lit) = (a.ui.hot(key), a.ui.lit(key));
        let k = a.ui.ease(
            key ^ 3,
            if over && b.has(a.ui.mouse().0, a.ui.mouse().1) {
                1.6
            } else if hot || lit || on {
                1.0
            } else {
                0.0
            },
            0.14,
        );
        let rad = 12.0 * u;
        let dim = if inside { 1.0 } else { 0.34 };
        if inside || k > 0.0 {
            a.g.glass(
                b,
                rad,
                mix(if inside { GLASS } else { white(0.0) }, GLASS_HOT, k.min(1.0)),
                (0.07 + 0.2 * k) * if inside { 1.0 } else { 0.6 },
            );
        }
        let s = a.m(12.5, 16.5);
        let n = civil(d * DAY).2.to_string();
        let (nx, ny) = (b.x + 11.0 * u, b.y + 9.0 * u);
        if d == today {
            let e = s * 1.75;
            let nw = a.g.wide(&n, font(s).bold().digits());
            a.g.dot(nx + nw / 2.0, ny + s * 0.665, e / 2.0, white(0.96));
            a.g.text(&n, nx, ny, font(s).bold().digits(), b.w, INK);
        } else {
            a.g.text(&n, nx, ny, font(s).weight(if on { 700 } else { 500 }).digits(), b.w, white(if d < today { 0.6 } else { 0.92 } * dim));
        }
        let empty = vec![];
        let l = self.days.get(&d).unwrap_or(&empty);
        let (top, lh, room) = Self::lines(a, b);
        let work = a.studied_on(d);
        if work >= 60 && b.w > 96.0 * a.px() {
            let t = font(a.m(10.5, 13.0)).digits();
            let (h, m) = (work / 3600, work % 3600 / 60);
            let said = if h > 0 { format!("{h}:{m:02} h") } else { format!("{m} min") };
            let tw = a.g.wide(&said, t);
            a.g.text(&said, b.right() - 11.0 * u - tw, ny + s * 0.15, t, tw + 4.0, white(0.62 * dim));
            let i = t.size * 0.95;
            a.g.icon("timer", b.right() - 15.0 * u - tw - i, ny + s * 0.15 + t.size * 0.2, i, 2.2, white(0.62 * dim));
        }
        if room == 0 {
            let e = a.m(5.5, 7.0);
            let n = l.len().min(4);
            let gap = e * 0.6;
            let all = n as f32 * e + (n.max(1) - 1) as f32 * gap;
            let mut x = b.cx() - all / 2.0;
            for t in l.iter().take(n) {
                let (cx, cy) = (x + e / 2.0, b.bottom() - 9.0 * u - e / 2.0);
                match t {
                    Thing::Exam(_) => a.g.dot(cx, cy, e / 2.0, [0.68, 0.58, 1.0, dim]),
                    Thing::Todo(t) if t.done => a.g.dot(cx, cy, e / 2.0, white(0.35 * dim)),
                    Thing::Todo(t) if t.due.is_some_and(|q| q.at < a.now) => a.g.dot(cx, cy, e / 2.0, [LATE[0], LATE[1], LATE[2], dim]),
                    Thing::Todo(_) => a.g.dot(cx, cy, e / 2.0, white(0.95 * dim)),
                    Thing::Lecture(..) => a.g.ring(cx, cy, e / 2.0 - 0.7, 1.4, white(0.7 * dim)),
                }
                x += e + gap;
            }
        } else {
            let shown = if l.len() > room { room - 1 } else { l.len() };
            let s = a.m(10.5, 13.5);
            let (x, tw) = (b.x + 7.0 * u, b.w - 14.0 * u);
            for (i, t) in l.iter().take(shown).enumerate() {
                let y = b.y + top + i as f32 * lh;
                let mid = y + lh / 2.0;
                let ty = mid - s * 0.665;
                let e = s * 0.78;
                let tx = x + 5.0 * u + e + 5.0 * u;
                match t {
                    Thing::Exam(e) => {
                        let c = r(x, y + 1.0, tw, lh - 2.0 * u);
                        a.g.block(c, 6.0 * u, [VIOLET[0], VIOLET[1], VIOLET[2], if inside { 0.95 } else { 0.4 }]);
                        a.g.text(&e.title, x + 6.0 * u, ty, font(s).weight(600), tw - 12.0 * u, white(dim.max(0.6)));
                    }
                    Thing::Todo(t) => {
                        let late = !t.done && t.due.is_some_and(|q| q.at < a.now);
                        let c = if late { [LATE[0], LATE[1], LATE[2], dim] } else { white(if t.done { 0.5 } else { 0.95 } * dim) };
                        if t.done {
                            a.g.icon("check", x + 5.0 * u, mid - e / 2.0, e, 3.0, c);
                        } else {
                            a.g.ring(x + 5.0 * u + e / 2.0, mid, e / 2.0 - 0.7, a.px() * 1.2, c);
                        }
                        a.g.text(&t.label, tx, ty, font(s).strike(t.done), b.right() - 6.0 * u - tx, c);
                    }
                    Thing::Lecture(_, c) => {
                        a.g.icon("graduation-cap", x + 4.0 * u, mid - e * 0.62, e * 1.24, 2.0, white(0.75 * dim));
                        a.g.text(c, tx, ty, font(s), b.right() - 6.0 * u - tx, white(0.75 * dim));
                    }
                }
            }
            if l.len() > shown {
                a.g.text(
                    &format!("{} more", l.len() - shown),
                    x + 5.0 * u,
                    b.y + top + shown as f32 * lh + lh / 2.0 - s * 0.665,
                    font(s),
                    tw,
                    white(0.6 * dim),
                );
            }
        }
        a.ring(key, b, rad);
    }
    fn high(&self, a: &App, _w: f32) -> f32 {
        let u = a.u;
        let n = self.days.get(&self.day).map_or(1, |l| l.len().max(1)) as f32;
        a.m(16.0, 25.0) * 2.4
            + 24.0 * u
            + n * (a.m(52.0, 66.0) + 9.0 * u)
            + a.m(32.0, 40.0)
            + 60.0 * u
            + a.studied_for(&[(self.day, 0)]).len() as f32 * a.m(24.0, 30.0)
            + 4.0 * a.m(34.0, 42.0)
            + 60.0 * u
    }
    /// One day up close: what's on it, what you worked on and what comes next. off: as in Focus, from a place on the screen to one on the
    /// page.
    fn panel(&mut self, a: &mut App, b: R, today: i64, off: f32) {
        let u = a.u;
        let day = self.day;
        let two = b.h < 1e5;
        let come = a.ui.ease_from(id(("cal panel", day)), 0.0, 1.0, 0.22);
        let big = a.m(16.0, 25.0);
        let mut y = b.y - 5.0 * u;
        let year = civil(day * DAY).0;
        let title = if year == civil(a.now).0 { long_date(day * DAY) } else { format!("{} {year}", long_date(day * DAY)) };
        let t = a.g.words(&title, font(big).weight(600), b.w);
        a.g.say(&t, b.x, y, white(1.0));
        y += t.h;
        a.g.text(&away(day - today), b.x, y, font(a.m(12.5, 16.0)), b.w, QUIET);
        y += a.m(12.5, 16.0) * 1.33 + 16.0 * u;
        let view = r(b.x - 14.0 * u, y - 8.0 * u, b.w + 28.0 * u, b.bottom() - y + 8.0 * u);
        let mut off = off;
        let y0 = y;
        if two {
            if a.ui.focus != self.last {
                self.last = a.ui.focus;
                if a.ui.keys
                    && let Some(k) = self.right.iter().find(|k| k.0 == self.last)
                {
                    self.scroll.max = f32::MAX;
                    self.scroll.show(k.1, k.2, view.h, 20.0 * u, 26.0 * u);
                }
            }
            let at = self.scroll.at;
            y -= at;
            off = at - y0;
            a.ui.seen = Some(a.g.on_screen(view));
            a.g.soft_clip(view, [0.0, 10.0 * u, 0.0, 26.0 * u]);
        }
        a.g.save();
        if come < 1.0 {
            a.g.fade(come);
        }
        self.right.clear();
        let mut row = 20;
        let list: Vec<Thing> = self.days.get(&day).cloned().unwrap_or_default();
        let rh = a.m(52.0, 66.0);
        let size = a.m(13.5, 17.5);
        let small = font(a.m(11.5, 14.0));
        if list.is_empty() {
            a.g.text(if day < today { "Nothing was planned." } else { "Nothing planned." }, b.x, y + 6.0 * u, font(size), b.w, QUIET);
            y += size * 1.33 + 22.0 * u;
        }
        for t in &list {
            let c = r(b.x, y, b.w, rh);
            let key = t.key();
            a.ui.row = row;
            row += 1;
            self.right.push((key, y + off, y + off + rh));
            if !two {
                self.body.at(key, y + off, y + off + rh);
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let rad = 14.0 * u;
            let x = c.x + 18.0 * u;
            let d = a.m(18.0, 23.0);
            let tx = x + d + 15.0 * u;
            let tw = c.right() - 16.0 * u - tx;
            let time = |q: Due| if q.timed { format!("{}   ·   ", clock(q.at)) } else { String::new() };
            let (path, line, under, dim) = match t {
                Thing::Exam(e) => (e.path.clone(), None, format!("{}Exam", time(e.due)), 1.0),
                Thing::Todo(t) => {
                    (t.path.clone(), Some(t.line), format!("{}{}", time(t.due.unwrap()), stem(&t.path)), if t.done { 0.55 } else { 1.0 })
                }
                Thing::Lecture(p, _) => (p.clone(), None, a.note_item(p).label.clone(), 1.0),
            };
            {
                let s = a.ui.put(&a.g, key, c, act(move |a| a.open_note(&path, line)));
                if let Thing::Todo(t) = t {
                    let t = t.clone();
                    s.alt = act(move |a| a.todo_options(t.clone()));
                }
            }
            let exam = matches!(t, Thing::Exam(_));
            a.g.glass(
                c,
                rad,
                if exam { mix([VIOLET[0], VIOLET[1], VIOLET[2], 0.72], VIOLET, hot) } else { mix(GLASS, GLASS_HOT, hot) },
                0.1 + 0.2 * hot,
            );
            match t {
                Thing::Todo(t) => {
                    let tick = id((key, "tick"));
                    let td = t.clone();
                    a.tick_mark(x, c.cy() - d / 2.0, d, t.done, a.ui.hot(tick));
                    let s = a.ui.put(&a.g, tick, r(x, c.cy() - d / 2.0, d, d).grow(9.0 * u), act(move |a| a.tick(&td)));
                    s.mouse_only = true;
                }
                _ => a.g.icon("graduation-cap", x, c.cy() - d / 2.0, d, 1.8, white(0.95)),
            }
            let done = matches!(t, Thing::Todo(t) if t.done);
            let k = a.g.words(t.title(), font(size).weight(500).strike(done), tw);
            let all = k.h + small.size * 1.33 + 1.0 * u;
            let ty = c.cy() - all / 2.0;
            a.g.say(&k, tx, ty, white(dim));
            a.g.text(&under, tx, ty + k.h + 1.0 * u, small, tw, white(0.66 * dim));
            a.ring(key, c, rad);
            y += rh + 9.0 * u;
        }
        // The time you worked that day, and for what.
        let work = a.studied_for(&[(day, 0)]);
        let all: u32 = work.iter().map(|w| w.1).sum();
        let head = |a: &mut App, y: &mut f32, t: &str| {
            *y += 14.0 * u;
            let s = a.m(12.5, 16.0);
            a.g.text(t, b.x, *y, font(s).weight(600), b.w, white(0.92));
            *y += s * 1.33 + 9.0 * u;
        };
        if all >= 60 {
            head(a, &mut y, &format!("{} of focus", spent(all)));
            let s = a.m(12.0, 15.0);
            for (what, n) in work.iter().filter(|w| w.1 >= 60).take(4) {
                let nw = 92.0 * u.max(a.dpi * 0.62);
                a.g.text(&spent(*n), b.x, y, font(s).digits(), nw, white(0.95));
                let name = a.study_name(what);
                a.g.text(&name, b.x + nw, y, font(s), b.w - nw, QUIET);
                y += s * 1.33 + 6.0 * u;
            }
        }
        if self.pick.is_none() {
            y += 4.0 * u;
            a.ui.row = row;
            row += 1;
            let k = id(("cal add", 0usize));
            let ph = a.m(32.0, 40.0);
            self.right.push((k, y + off, y + off + ph));
            if !two {
                self.body.at(k, y + off, y + off + ph);
            }
            a.choices("cal add", b.x, y, b.w, &[(Some("plus"), "Add a to-do".into(), false, Act::Tell(4))]);
            y += ph + 6.0 * u;
        }
        // What comes after it.
        self.next.clear();
        let next: Vec<(i64, Thing)> = self
            .days
            .range(day + 1..)
            .filter(|(d, _)| **d >= today)
            .flat_map(|(d, l)| l.iter().filter(|t| !matches!(t, Thing::Todo(t) if t.done)).map(|t| (*d, t.clone())))
            .take(4)
            .collect();
        if !next.is_empty() {
            head(a, &mut y, "Coming up");
            let lh = a.m(32.0, 40.0);
            let s = a.m(12.0, 15.5);
            for (i, (d, t)) in next.iter().enumerate() {
                self.next.push(*d);
                let key = id(("cal next", i));
                let c = r(b.x, y, b.w, lh);
                a.ui.row = row;
                row += 1;
                self.right.push((key, y + off, y + off + lh));
                if !two {
                    self.body.at(key, y + off, y + off + lh);
                }
                a.ui.put(&a.g, key, c, Act::Tell(2000 + i as u32));
                let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
                if hot > 0.0 {
                    a.g.block(c, 10.0 * u, white(0.13 * hot));
                }
                let (_, m, dd) = civil(d * DAY);
                let nw = 74.0 * u.max(a.dpi * 0.68);
                let ty = c.cy() - s * 0.665;
                a.g.text(
                    &format!("{dd} {}", &MONTHS[m as usize - 1][..3]),
                    c.x + 10.0 * u,
                    ty,
                    font(s).weight(600).digits(),
                    nw,
                    white(0.95),
                );
                let mut tx = c.x + 10.0 * u + nw;
                if matches!(t, Thing::Exam(_)) {
                    let e = s * 0.55;
                    a.g.dot(tx + e / 2.0, c.cy(), e / 2.0, [0.68, 0.58, 1.0, 1.0]);
                    tx += e + 8.0 * u;
                }
                a.g.text(t.title(), tx, ty, font(s), c.right() - 10.0 * u - tx, white(0.82));
                a.ring(key, c, 10.0 * u);
                y += lh + 2.0 * u;
            }
        }
        a.g.restore();
        if two {
            let all = y + off + 30.0 * u;
            a.ui.seen = None;
            a.g.unsoft();
            self.scroll.step(&mut a.ui, all - view.h);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn months() {
        let d = |y, m, d| days_from(y, m, d);
        assert_eq!(month(d(2026, 12, 24)), (d(2026, 12, 1), 31, d(2026, 11, 30), 5));
        assert_eq!(month(d(2027, 2, 3)), (d(2027, 2, 1), 28, d(2027, 2, 1), 4));
        assert_eq!(month(d(2028, 2, 29)).1, 29);
        assert_eq!(month(d(2026, 8, 1)).3, 6);
    }
    #[test]
    fn names() {
        assert_eq!(dated("Playful Technology 2026-12-24"), Some((days_from(2026, 12, 24), "Playful Technology")));
        assert_eq!(dated("2026-12-24"), Some((days_from(2026, 12, 24), "")));
        assert_eq!(dated("Playful Technology"), None);
        assert_eq!(dated("x 2026-02-31"), None);
        assert_eq!(dated("é"), None);
        assert_eq!(dated("Größenänderung"), None);
    }
    #[test]
    fn far() {
        assert_eq!(away(0), "Today");
        assert_eq!(away(5), "In 5 days");
        assert_eq!(away(-3), "3 days ago");
    }
}
