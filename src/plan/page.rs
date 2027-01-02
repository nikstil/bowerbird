//! The page of the day plan: your to-dos on the left, the hours on the right.
use super::*;
use crate::base::Within;
use crate::{gfx::*, parts::*, pics::*};
use std::collections::HashMap;

const BACK: u32 = 1;
const ON: u32 = 2;
const FOR_ME: u32 = 3;
const WEEK: u32 = 4;
const ADD: u32 = 5;
const TODO: u32 = 1000;
const LONG: u32 = 2000;
const PIECE: u32 = 3000;
const TICK: u32 = 4000;
/// How long the mouse makes something at one press.
const LONGS: [i32; 6] = [15, 30, 45, 60, 90, 120];

fn todo_key(t: &Todo) -> u64 {
    id(("plan todo", &t.path, &t.text))
}
fn piece_key(day: i64, p: &Piece) -> u64 {
    id(("plan piece", day, p.kind as u8, p.n, &p.title, p.from * (p.n == 0) as i32))
}

/// Something on a day, and where it stands beside the others.
struct Shown {
    p: Piece,
    src: Src,
    col: (usize, usize),
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum What {
    New(usize),
    Slot(u32),
    /// Its lower edge.
    Edge(u32),
}
/// What the mouse holds.
struct Grab {
    what: What,
    key: u64,
    from: (f32, f32),
    /// How far below its upper edge it was taken, in minutes.
    inside: i32,
    long: i32,
    moved: bool,
    /// Where it would go: the day, from when, and how long.
    to: Option<(i64, i32, i32)>,
    /// It was taken off the hours.
    off: bool,
}
#[derive(Default)]
pub struct PlanPage {
    begun: bool,
    day: i64,
    edits: u64,
    minute: i64,
    todos: Vec<Todo>,
    days: Vec<(i64, Vec<Shown>)>,
    arts: HashMap<String, Src>,
    left: Column,
    hours: Scroll,
    last: u64,
    /// Where the hours are, how many pixels a minute takes, and where each day stands.
    area: R,
    pm: f32,
    top: f32,
    columns: Vec<(i64, R)>,
    list: R,
    grab: Option<Grab>,
    /// Being moved with the keys: which one, and how it was.
    carry: Option<(u32, Slot)>,
    /// What was moved with the keys last, and when: several presses in a row are one step to take back.
    moved: Option<(u32, f64)>,
    clicked: (f64, f32, f32),
    /// The page came from this side: another day slides in.
    came: (f64, f32),
}
impl App {
    pub fn open_plan(&mut self, day: Option<i64>) {
        let day = day.unwrap_or(self.today());
        self.page(PlanPage { day, ..Default::default() });
    }
    /// The picture of what something belongs to.
    fn plan_art(&self, note: Option<&str>, title: &str) -> Src {
        match note.filter(|n| self.v.has(n)) {
            Some(n) => self.note_item(n).picture().clone(),
            None => Src::Paint("ribbons", title.to_string(), None),
        }
    }
}
impl PlanPage {
    fn week(&self, a: &App) -> bool {
        a.s.plan.week && a.g.w > 900.0 * a.dpi
    }
    fn fill(&mut self, a: &mut App) {
        self.edits = a.edits;
        self.minute = a.now.div_euclid(60);
        self.todos = a.unplanned();
        let (first, n) = if self.week(a) { (self.day - (weekday(self.day * DAY) as i64 + 6) % 7, 7) } else { (self.day, 1) };
        self.days = (first..first + n)
            .map(|day| {
                let l = a.day_of(day);
                let cols = side_by_side(&l.iter().map(|p| (p.from, p.to())).collect::<Vec<_>>());
                let l = l
                    .into_iter()
                    .zip(cols)
                    .map(|(p, col)| {
                        let key = format!("{:?}{}", p.note, if p.note.is_none() { &p.title } else { "" });
                        let src = self.arts.entry(key).or_insert_with(|| a.plan_art(p.note.as_deref(), &p.title)).clone();
                        Shown { p, src, col }
                    })
                    .collect();
                (day, l)
            })
            .collect();
    }
    fn piece(&self, k: usize) -> Option<(i64, &Shown)> {
        self.days.iter().flat_map(|(d, l)| l.iter().map(|s| (*d, s))).nth(k)
    }
    fn focused(&self, a: &App) -> Option<(i64, &Shown)> {
        self.days.iter().flat_map(|(d, l)| l.iter().map(|s| (*d, s))).find(|(d, s)| piece_key(*d, &s.p) == a.ui.focus)
    }
    fn focused_todo(&self, a: &App) -> Option<usize> {
        self.todos.iter().position(|t| todo_key(t) == a.ui.focus)
    }
    /// Another day or week.
    fn turn(&mut self, a: &mut App, d: i64) {
        self.day += d * if self.week(a) { 7 } else { 1 };
        self.came = (a.t, d.signum() as f32);
        a.sound(Sound::Page);
        self.fill(a);
        if a.ui.keys && a.ui.focus != id(("page button", 0usize)) && a.ui.focus != id(("page button", 1usize)) {
            a.ui.want = Some(id("page back"));
        }
    }
    /// Where a time stands on the screen.
    fn y_of(&self, m: f32) -> f32 {
        self.top + m * self.pm
    }
    /// The time below the mouse, on the nearest step.
    fn time_at(&self, y: f32, fine: bool) -> i32 {
        let step = if fine { 5 } else { STEP };
        (((y - self.top) / self.pm / step as f32).round() as i32 * step).within(0, DAY_LONG)
    }
    fn day_at(&self, x: f32) -> Option<i64> {
        self.columns.iter().min_by(|p, q| (p.1.cx() - x).abs().total_cmp(&(q.1.cx() - x).abs())).map(|c| c.0)
    }
    /// Puts a to-do into the next free hour.
    fn put(&mut self, a: &mut App, i: usize) {
        let Some(t) = self.todos.get(i).cloned() else { return };
        let long = a.takes(&t);
        let Some(from) = a.free_at(self.day, long) else {
            a.sound(Sound::Problem);
            return a.toasts.problem("There's no free hour left on this day.");
        };
        a.plan_undo("It's off the plan again.");
        a.plan_todo(&t, self.day, from, long);
        a.sound(Sound::Choose);
        a.toasts.plain(&format!("“{}” at {}.", crate::change::natural_short(&t.label, 40), time(from)));
        self.fill(a);
        a.ui.want = Some(self.todos.get(i.min(self.todos.len().saturating_sub(1))).map_or(id("page back"), todo_key));
        self.show(from as f32, (from + long) as f32);
    }
    /// Brings a stretch of the day into view.
    fn show(&mut self, from: f32, to: f32) {
        self.hours.max = f32::MAX;
        self.hours.show(from * self.pm, to * self.pm, self.area.h, 50.0 * self.pm, 60.0 * self.pm);
    }
    /// Moves or stretches one of your own.
    fn shift(&mut self, a: &mut App, n: u32, days: i64, from: i32, long: i32) {
        let Some(s) = a.slot(n) else { return a.sound(Sound::End) };
        let mut now = s.clone();
        now.day += days;
        now.long = (now.long + long).within(5.max(STEP * (long != 0) as i32), DAY_LONG);
        now.from = (now.from + from).within(0, DAY_LONG - now.long);
        if now == *s {
            return a.sound(Sound::End);
        }
        if self.moved.is_none_or(|m| m.0 != n || self.carry.is_none() && a.t - m.1 > 3.0) {
            a.plan_undo("It's back where it was.");
        }
        self.moved = Some((n, a.t));
        if let Some(s) = a.slot(n) {
            *s = now.clone();
        }
        let title = now.title.clone();
        if long != 0 {
            a.remember_long(&title, now.long);
        }
        a.sound(Sound::Move);
        a.plan_changed();
        if days != 0 && !self.week(a) {
            self.day = now.day;
            self.came = (a.t, days.signum() as f32);
        } else if days != 0 {
            self.day = now.day;
        }
        self.fill(a);
        self.find(a, n);
        self.show(now.from as f32, (now.from + now.long) as f32);
    }
    fn remove(&mut self, a: &mut App, n: u32) {
        a.plan_undo("It's back on the plan.");
        a.s.plan.slots.retain(|s| s.n != n);
        a.sound(Sound::Untick);
        a.plan_changed();
        self.fill(a);
        a.ui.want = Some(id("page back"));
    }
    fn options(&mut self, a: &mut App, day: i64, p: &Piece) {
        let me = |f: fn(&mut PlanPage, &mut App, &Piece)| {
            let p = p.clone();
            move |a: &mut App| {
                a.with_view::<PlanPage, _>(|v, a| f(v, a, &p));
            }
        };
        let mut o = Options::new(&p.title, a.options_place(false));
        if p.kind != Kind::Exam && !p.done {
            o.add("play", &format!("Start the timer, {}", length(p.long)), {
                let p = p.clone();
                move |a| {
                    a.plan_timer(&p);
                    a.open_focus(None);
                }
            });
        }
        if matches!(p.kind, Kind::Slot | Kind::Due) {
            o.add(
                if p.done { "circle" } else { "check" },
                if p.done { "Not done after all" } else { "Tick it off" },
                me(|_, a, p| a.plan_tick(p)),
            );
        }
        if let Some(n) = p.note.clone().filter(|n| a.v.has(n)) {
            let line = p.todo.as_ref().and_then(|t| a.facts.todos.iter().find(|x| x.path == t.0 && x.text == t.1)).map(|t| t.line);
            o.add("book-open", &format!("Open {}", crate::vault::stem(&n)), move |a| a.open_note(&n, line));
        }
        match p.kind {
            Kind::Slot => {
                o.gap();
                o.add(
                    "move",
                    "Move it with the keys",
                    me(|v, a, p| {
                        if let Some(s) = a.slot(p.n) {
                            v.carry = Some((p.n, s.clone()));
                            v.moved = None;
                        }
                    }),
                );
                o.add("arrow-right", "To the next day", me(|v, a, p| v.shift(a, p.n, 1, 0, 0)));
                o.add("trash-2", "Take it off the plan", me(|v, a, p| v.remove(a, p.n)));
            }
            Kind::Lesson => {
                o.gap();
                let n = p.n;
                o.add("pencil", "Change it…", move |a| a.change_lesson(n));
                o.add("calendar-off", "Not on this day", move |a| {
                    a.plan_undo("It takes place after all.");
                    if let Some(l) = a.s.plan.lessons.iter_mut().find(|l| l.n == n) {
                        l.off.push(day);
                    }
                    a.sound(Sound::Untick);
                    a.plan_changed();
                });
                o.add("trash-2", "Take it off the timetable", move |a| {
                    a.plan_undo("It's back on the timetable.");
                    a.s.plan.lessons.retain(|l| l.n != n);
                    a.sound(Sound::Untick);
                    a.plan_changed();
                });
            }
            Kind::Due => {
                o.gap();
                o.add(
                    "calendar-plus",
                    "Plan time for it",
                    me(|v, a, p| {
                        if let Some(i) = p.todo.as_ref().and_then(|t| v.todos.iter().position(|x| x.path == t.0 && x.text == t.1)) {
                            v.put(a, i);
                        }
                    }),
                );
            }
            Kind::Exam => {}
        }
        a.open(o);
    }

    /* ---------- Drawing ---------- */

    fn draw_list(&mut self, a: &mut App, b: R) {
        let u = a.u;
        self.list = b;
        let foot = a.m(40.0, 50.0) + 14.0 * u;
        let size = a.m(13.5, 17.0);
        let inner = r(b.x, b.y, b.w, b.h - foot);
        let mut y = self.left.begin(a, inner);
        let mut group = "";
        let today = a.today();
        if self.todos.is_empty() {
            let t = a.g.words("Every to-do has its place.", font(size).lines(2), b.w);
            a.g.say(&t, b.x, y + 4.0 * u, QUIET);
            y += t.h + 10.0 * u;
        }
        for i in 0..self.todos.len() {
            let t = self.todos[i].clone();
            let name = match t.due.map(|d| d.at.div_euclid(DAY) - today) {
                Some(n) if n < 0 => "Late",
                Some(0) => "Today",
                Some(1..=7) => "In the next 7 days",
                Some(_) => "Later",
                None => "Whenever you like",
            };
            if name != group {
                y += if group.is_empty() { 0.0 } else { 12.0 * u };
                group = name;
                y += a.small_head(name, (b.x, y, b.w));
            }
            let key = todo_key(&t);
            let h = a.m(46.0, 60.0);
            let q = r(b.x, y, b.w, h);
            y += h + 7.0 * u;
            self.left.at(key, q.y - 30.0 * u, q.bottom());
            if q.bottom() < b.y - 40.0 * u || q.y > b.bottom() {
                continue;
            }
            a.ui.row = 10 + i as u32;
            let held = self.grab.as_ref().is_some_and(|g| g.moved && g.what == What::New(i));
            a.ui.put(&a.g, key, q, Act::Tell(TODO + i as u32)).alt = {
                let t = t.clone();
                act(move |a| {
                    let mut o = Options::new(&t.label, a.options_place(false));
                    let (t1, t2) = (t.clone(), t.clone());
                    o.add("book-open", "Open its note", move |a| a.open_note(&t1.path, Some(t1.line)));
                    o.add("check", "Tick it off", move |a| a.tick(&t2));
                    a.open(o);
                })
            };
            let k = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.13);
            if held {
                a.g.save();
                a.g.fade(0.3);
            }
            a.g.glass(q, 13.0 * u, mix(GLASS, GLASS_HOT, k), 0.1 + 0.18 * k);
            let long = a.takes(&t);
            let chip = a.g.words(&length(long), font(size * 0.86).weight(600).digits(), 200.0);
            let c = r(q.right() - chip.w - 34.0 * u, q.cy() - size * 0.95, chip.w + 22.0 * u, size * 1.9);
            let ck = id((key, "long"));
            a.ui.put(&a.g, ck, c, Act::Tell(LONG + i as u32)).mouse_only = true;
            a.g.block(c, c.h, white(if a.ui.hot(ck) { 0.26 } else { 0.12 }));
            a.g.say(&chip, c.cx() - chip.w / 2.0, c.cy() - chip.h / 2.0, white(0.85));
            let w = c.x - q.x - 28.0 * u;
            let title = a.g.words(&t.label, font(size).weight(500), w);
            let from = crate::vault::stem(&t.path).to_string();
            let about = t.due.map_or(from.clone(), |d| format!("{} · {from}", countdown(d, a.now).0));
            let line = a.g.words(&about, font(size * 0.82), w);
            let ty = q.cy() - (title.h + line.h + 1.0 * u) / 2.0;
            a.g.say(&title, q.x + 16.0 * u, ty, white(1.0));
            a.g.say(&line, q.x + 16.0 * u, ty + title.h + 1.0 * u, if t.due.is_some() { level_colour(t.level(a.now)) } else { QUIET });
            if held {
                a.g.restore();
            }
            a.ring(key, q, 13.0 * u);
        }
        self.left.end(a, y);
        a.ui.row = 400;
        let says = a.s.plan.says;
        a.switch_row(
            id("plan says"),
            (b.x, b.bottom() - foot + 14.0 * u, b.w),
            Some("bell"),
            "Say when something begins",
            says,
            act(|a| {
                a.s.plan.says = !a.s.plan.says;
                a.s.dirty = true;
                a.sound(if a.s.plan.says { Sound::Tick } else { Sound::Untick });
            }),
        );
    }
    fn box_of(&self, c: R, col: (usize, usize), from: f32, long: f32, u: f32) -> R {
        let w = c.w / col.1 as f32;
        r(c.x + w * col.0 as f32, self.y_of(from) + 1.0, w - 4.0 * u, (long * self.pm - 2.0).max(20.0 * u))
    }
    fn draw_piece(&self, a: &mut App, b: R, s: &Shown, k: f32, strong: bool) {
        let u = a.u;
        let p = &s.p;
        let rad = (12.0 * u).min(b.h / 2.6);
        if strong {
            a.g.shadow(b.moved(0.0, 8.0 * u), 26.0 * u, 0.6);
        }
        a.g.block(b, rad, rgba(20, 27, 40, 1.0));
        if p.kind == Kind::Due {
            a.g.block(b, rad, white(0.04 + 0.05 * k));
        } else {
            a.art(&s.src, Size::Card, b, rad, (0.5, 0.45));
            a.g.block(
                b,
                rad,
                night(if p.done {
                    0.8
                } else if p.kind == Kind::Lesson {
                    0.46 - 0.12 * k
                } else {
                    0.62 - 0.14 * k
                }),
            );
        }
        let edge = match p.kind {
            Kind::Exam => LATE,
            Kind::Due => SOON,
            _ => accent(1.0),
        };
        a.g.clip(r(b.x, b.y, 4.0 * u, b.h));
        a.g.block(b, rad, if p.done { white(0.25) } else { edge });
        a.g.unclip();
        a.g.frame(b.grow(-0.5), rad, 1.0, white(0.14 + 0.2 * k));
        let size = a.m(12.5, 16.0).min(b.h * 0.66);
        let pad = 13.0 * u;
        let tick = if matches!(p.kind, Kind::Slot | Kind::Due) { a.m(16.0, 21.0).min(b.h * 0.7) + 10.0 * u } else { 0.0 };
        let w = b.w - pad * 2.0 - tick;
        if w < 14.0 * u {
            return;
        }
        let ink = white(if p.done { 0.55 } else { 1.0 });
        let mut when = format!("{} – {}", time(p.from), time(p.to()));
        if !p.about.is_empty() {
            when += &format!(" · {}{}", if p.kind == Kind::Lesson { "in " } else { "" }, p.about);
        }
        let t = font(size).weight(600);
        let line = size * 1.36;
        a.g.clip(b.grow(-1.0));
        if b.h < line * 2.0 + 8.0 * u {
            // One line for both.
            let q = a.g.words(&p.title, t.strike(p.done), w);
            let y = b.cy() - q.h / 2.0;
            a.g.say(&q, b.x + pad, y, ink);
            let left = w - q.w - 12.0 * u;
            if left > 90.0 * u {
                let q2 = a.g.words(&when, font(size * 0.84).digits(), left);
                a.g.say(&q2, b.x + pad + q.w + 12.0 * u, b.cy() - q2.h / 2.0, QUIET);
            }
        } else {
            // In the narrow days of a week, a long word gets smaller letters before it's broken in two.
            let longest = p.title.split_whitespace().map(|x| a.g.wide(x, t)).fold(0.0, f32::max);
            let less = w / longest * 0.96;
            let (t, whole) = if longest > w { (font(size * less.max(0.76)).weight(600), less > 0.76) } else { (t, true) };
            let lines = if whole { (((b.h - 12.0 * u) / line).floor() as u32 - 1).within(1, 3) } else { 1 };
            let q = a.g.words(&p.title, t.strike(p.done).lines(lines), w);
            let q2 = a.g.words(&when, font(size * 0.86).digits(), w);
            let y = if b.h > line * 4.4 { b.y + 9.0 * u } else { b.cy() - (q.h + q2.h) / 2.0 };
            a.g.say(&q, b.x + pad, y, ink);
            a.g.say(&q2, b.x + pad, y + q.h, white(if p.done { 0.4 } else { 0.72 }));
        }
        a.g.unclip();
    }
    fn draw_hours(&mut self, a: &mut App, all: R) {
        let u = a.u;
        let week = self.days.len() > 1;
        let gutter = a.m(48.0, 66.0);
        let head = if week { a.m(42.0, 54.0) } else { 0.0 };
        let b = r(all.x, all.y + head, all.w, all.h - head);
        self.area = b;
        self.pm = a.m(60.0, 88.0) / 60.0;
        let high = DAY_LONG as f32 * self.pm;
        let focus = a.ui.focus;
        if focus != std::mem::replace(&mut self.last, focus)
            && a.ui.keys
            && let Some((from, to)) = self.focused(a).map(|(_, s)| (s.p.from as f32, s.p.to() as f32))
        {
            self.show(from, to);
        }
        // Close to the edge, the hours come along with what you hold.
        if self.grab.as_ref().is_some_and(|g| g.moved) && b.grow(4.0).has(a.ui.mouse().0, a.ui.mouse().1) {
            let y = a.ui.mouse().1;
            let near = 46.0 * u;
            let by = if y < b.y + near {
                -(b.y + near - y) / near
            } else if y > b.bottom() - near {
                (y - b.bottom() + near) / near
            } else {
                0.0
            };
            if by != 0.0 {
                self.hours.by(by * 640.0 * u * a.ui.dt);
                a.ui.moving = true;
                let (x, y) = a.ui.mouse();
                self.hold(a, x, y);
            }
        }
        let off = self.hours.step(&mut a.ui, high + 12.0 * u - b.h);
        self.top = b.y - off + 8.0 * u;
        let k = glide(a.ui.since(self.came.0, 0.0, 0.3));
        let slide = self.came.1 * 46.0 * u * (1.0 - k);

        let n = self.days.len() as f32;
        let cw = (b.w - gutter) / n;
        self.columns = self.days.iter().enumerate().map(|(i, d)| (d.0, r(b.x + gutter + cw * i as f32, b.y, cw, b.h))).collect();
        let today = a.today();
        a.g.block(r(b.x, all.y, all.w, all.h), 18.0 * u, white(0.035));
        let size = a.m(11.5, 14.0);
        if week {
            for (day, c) in &self.columns {
                let (_, m, d) = civil(day * DAY);
                let on = *day == today;
                let t = a.g.words(
                    &format!(
                        "{} {d}{}",
                        &WEEKDAYS[weekday(day * DAY)][..3],
                        if d == 1 { format!(" {}", &MONTHS[m as usize - 1][..3]) } else { String::new() }
                    ),
                    font(a.m(12.5, 16.0)).weight(if on { 700 } else { 500 }),
                    cw,
                );
                if on {
                    let q = r(c.cx() - t.w / 2.0 - 12.0 * u, all.y + (head - t.h) / 2.0 - 5.0 * u, t.w + 24.0 * u, t.h + 10.0 * u);
                    a.g.block(q, q.h, accent(1.0));
                }
                a.g.say(
                    &t,
                    c.cx() - t.w / 2.0,
                    all.y + (head - t.h) / 2.0,
                    if on {
                        on_accent()
                    } else if *day < today {
                        white(0.5)
                    } else {
                        white(0.9)
                    },
                );
            }
        }
        a.g.soft_clip(b, [0.0, 14.0 * u, 0.0, 26.0 * u]);
        a.ui.seen = Some(b);
        for h in 0..=24 {
            let y = self.y_of(h as f32 * 60.0).round();
            if y < b.y - 20.0 || y > b.bottom() + 20.0 {
                continue;
            }
            a.g.fill(r(b.x + gutter, y, b.w - gutter, 1.0), white(0.08));
            // The time it is now stands here instead.
            if self.columns.iter().any(|c| c.0 == today)
                && ((h * 60) as f32 - a.now.rem_euclid(DAY) as f32 / 60.0).abs() * self.pm < 17.0 * u
            {
                continue;
            }
            let t = a.g.words(&format!("{:02}:00", h % 24), font(size).digits(), gutter);
            a.g.say(&t, b.x + gutter - t.w - 12.0 * u, y - t.h / 2.0, white(0.42));
        }
        let now = a.now.rem_euclid(DAY) as f32 / 60.0;
        for (i, (day, c)) in self.columns.clone().into_iter().enumerate() {
            if i > 0 {
                a.g.fill(r(c.x - 2.0 * u, b.y, 1.0, b.h), white(0.06));
            }
            let past = if day < today {
                DAY_LONG as f32
            } else if day == today {
                now
            } else {
                0.0
            };
            if past > 0.0 {
                a.g.fill(r(c.x - 2.0 * u, self.y_of(0.0), c.w, past * self.pm), night(0.16));
            }
        }
        a.g.save();
        a.g.fade(k);
        a.g.shift(slide, 0.0);
        let mut at = 0u32;
        let days = std::mem::take(&mut self.days);
        for ((day, l), (_, c)) in days.iter().zip(self.columns.clone()) {
            for s in l {
                let key = piece_key(*day, &s.p);
                let held = self
                    .grab
                    .as_ref()
                    .is_some_and(|g| g.moved && matches!(g.what, What::Slot(n) | What::Edge(n) if s.p.kind == Kind::Slot && n == s.p.n));
                let y = a.ui.ease(id((key, "y")), s.p.from as f32, 0.16);
                let long = a.ui.ease(id((key, "h")), s.p.long as f32, 0.16);
                let q = self.box_of(c, s.col, y, long, u);
                let i = at;
                at += 1;
                if q.bottom() < b.y - 4.0 || q.y > b.bottom() + 4.0 {
                    // Keys still find it.
                    a.ui.row = 500 + i;
                    a.ui.put(&a.g, key, q, Act::Tell(PIECE + i));
                    continue;
                }
                a.ui.row = 500 + i;
                let spot = a.ui.put(&a.g, key, q, Act::Tell(PIECE + i));
                spot.alt = Act::Tell(PIECE + i);
                let carried = self.carry.as_ref().is_some_and(|x| s.p.kind == Kind::Slot && x.0 == s.p.n);
                let hot = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.13);
                if held {
                    a.g.save();
                    a.g.fade(0.28);
                }
                self.draw_piece(a, q, s, hot, carried);
                if matches!(s.p.kind, Kind::Slot | Kind::Due) && q.w > 90.0 * u {
                    let d = a.m(16.0, 21.0).min(q.h * 0.7);
                    let t = r(q.right() - d - 11.0 * u, if q.h > 60.0 * u { q.y + 11.0 * u } else { q.cy() - d / 2.0 }, d, d);
                    let tk = id((key, "tick"));
                    a.ui.put(&a.g, tk, t.grow(5.0 * u), Act::Tell(TICK + i)).mouse_only = true;
                    let over = a.ui.hot(tk);
                    a.tick_mark(t.x, t.y, d, s.p.done, over);
                }
                // The edge to pull at.
                if s.p.kind == Kind::Slot && hot > 0.02 && !held && q.h > 26.0 * u {
                    a.g.block(r(q.cx() - 13.0 * u, q.bottom() - 6.0 * u, 26.0 * u, 2.5 * u), 2.0 * u, white(0.55 * hot));
                }
                if held {
                    a.g.restore();
                }
                if carried {
                    a.g.frame(q.grow(3.0 * u), 14.0 * u, 2.0 * u, accent(1.0));
                } else {
                    a.ring(key, q, (12.0 * u).min(q.h / 2.6));
                }
            }
        }
        self.days = days;
        a.g.restore();
        // A line for now.
        if let Some((_, c)) = self.columns.iter().find(|c| c.0 == today) {
            let y = self.y_of(now).round();
            let c = *c;
            a.g.fill(r(c.x - 2.0 * u, y - 1.0, c.w, (2.0 * u).max(2.0)), accent(0.95));
            a.g.dot(c.x - 2.0 * u, y, 5.0 * u, accent(1.0));
            let t = a.g.words(&clock(a.now), font(size).weight(700).digits(), gutter);
            let q = r(b.x + gutter - t.w - 19.0 * u, y - t.h / 2.0 - 3.0 * u, t.w + 14.0 * u, t.h + 6.0 * u);
            a.g.block(q, q.h, accent(1.0));
            a.g.say(&t, q.x + 7.0 * u, q.cy() - t.h / 2.0, on_accent());
        }
        // Where what you hold would go.
        if let Some((what, (day, from, long))) = self.grab.as_ref().filter(|g| g.moved).and_then(|g| Some((g.what, g.to?)))
            && let Some((_, c)) = self.columns.iter().find(|c| c.0 == day).copied()
        {
            let q = self.box_of(
                c,
                (0, 1),
                a.ui.ease(id("plan ghost y"), from as f32, 0.06),
                a.ui.ease(id("plan ghost h"), long as f32, 0.06),
                u,
            );
            let s = match what {
                What::New(i) => self.todos.get(i).map(|t| Shown {
                    p: Piece {
                        kind: Kind::Slot,
                        n: 0,
                        from,
                        long,
                        title: t.label.clone(),
                        about: String::new(),
                        note: None,
                        todo: None,
                        done: false,
                    },
                    src: a.plan_art(Some(&t.path), &t.label),
                    col: (0, 1),
                }),
                What::Slot(n) | What::Edge(n) => self
                    .days
                    .iter()
                    .flat_map(|d| &d.1)
                    .find(|s| s.p.kind == Kind::Slot && s.p.n == n)
                    .map(|s| Shown { p: Piece { from, long, ..s.p.clone() }, src: s.src.clone(), col: (0, 1) }),
            };
            if let Some(s) = s {
                self.draw_piece(a, q, &s, 1.0, true);
                a.g.frame(q.grow(2.0 * u), 13.0 * u, 2.0 * u, accent(0.9));
            }
        }
        a.ui.seen = None;
        a.g.unsoft();
        if self.days.iter().all(|d| d.1.is_empty()) && self.grab.is_none() {
            let c = r(b.x + gutter, b.y, b.w - gutter, b.h);
            let t = a.g.words(
                if self.todos.is_empty() {
                    "Nothing planned. Double-click an hour to write something there."
                } else {
                    "Nothing planned. Pull a to-do onto an hour, or let the app plan it for you."
                },
                font(a.m(13.5, 17.0)).centre().lines(3),
                (c.w * 0.7).min(460.0 * u),
            );
            let q = r(c.cx() - t.w / 2.0 - 22.0 * u, c.cy() - t.h / 2.0 - 14.0 * u, t.w + 44.0 * u, t.h + 28.0 * u);
            a.g.block(q, 16.0 * u, night(0.5));
            a.g.say(&t, c.cx() - t.w / 2.0, c.cy() - t.h / 2.0, white(0.75));
        }
    }
    /// Takes along what the mouse holds.
    fn hold(&mut self, a: &App, x: f32, y: f32) {
        let fine = a.ui.mods.0 || a.ui.mods.1;
        let over = self.area.has(x, y);
        let day = self.day_at(x);
        let at = self.time_at(y, fine);
        let Some(mut g) = self.grab.take() else { return };
        if !g.moved && (x - g.from.0).hypot(y - g.from.1) > 6.0 * a.dpi {
            g.moved = true;
        }
        if g.moved {
            g.off = false;
            g.to = match (g.what, day) {
                (What::Edge(n), _) => {
                    a.s.plan
                        .slots
                        .iter()
                        .find(|s| s.n == n)
                        .map(|s| (s.day, s.from, (at - s.from).max(if fine { 5 } else { STEP }).min(DAY_LONG - s.from)))
                }
                (_, Some(day)) if over => {
                    let step = if fine { 5 } else { STEP };
                    let from = ((at - g.inside) as f32 / step as f32).round() as i32 * step;
                    Some((day, from.within(0, DAY_LONG - g.long), g.long))
                }
                _ => {
                    g.off = true;
                    None
                }
            };
        }
        self.grab = Some(g);
    }
    fn let_go(&mut self, a: &mut App) {
        let Some(g) = self.grab.take() else { return };
        if !g.moved {
            // Only a click.
            if let Some(s) = a.ui.spot(g.key).cloned() {
                match s.act {
                    Act::Tell(n) => self.press(a, n),
                    act => a.run(act, s.layer),
                }
            }
            return;
        }
        match (g.what, g.to) {
            (What::New(i), Some((day, from, long))) => {
                if let Some(t) = self.todos.get(i).cloned() {
                    a.plan_undo("It's off the plan again.");
                    a.plan_todo(&t, day, from, long);
                    a.sound(Sound::Choose);
                    self.fill(a);
                    self.find(a, a.s.plan.slots.last().map_or(0, |s| s.n));
                }
                return;
            }
            (What::Slot(n) | What::Edge(n), Some((day, from, long))) => {
                a.plan_undo("It's back where it was.");
                let mut title = None;
                if let Some(s) = a.slot(n) {
                    if s.long != long {
                        title = Some(s.title.clone());
                    }
                    (s.day, s.from, s.long) = (day, from, long);
                }
                if let Some(t) = title {
                    a.remember_long(&t, long);
                }
                a.sound(Sound::Choose);
                a.plan_changed();
            }
            (What::Slot(n), None) if g.off => return self.remove(a, n),
            _ => a.sound(Sound::Cancel),
        }
        self.fill(a);
        if let What::Slot(n) | What::Edge(n) = g.what {
            self.find(a, n);
        }
    }
    /// The focus goes to one of your own.
    fn find(&self, a: &mut App, n: u32) {
        let mut all = self.days.iter().flat_map(|(d, l)| l.iter().map(move |s| (*d, &s.p)));
        if let Some((d, p)) = all.find(|(_, p)| p.kind == Kind::Slot && p.n == n) {
            a.ui.want = Some(piece_key(d, p));
        }
    }
    /// The nearest thing beside the one you're on.
    fn beside(&self, a: &App, d: i32) -> Option<u64> {
        let y = a.ui.spot(a.ui.focus)?.r.cy();
        let near = |l: &mut dyn Iterator<Item = u64>| {
            l.filter_map(|k| Some((k, (a.ui.spot(k)?.r.cy() - y).abs()))).min_by(|p, q| p.1.total_cmp(&q.1)).map(|p| p.0)
        };
        let at = self.focused(a).and_then(|(d, _)| self.days.iter().position(|x| x.0 == d)).map_or(-1, |i| i as i32);
        if at < 0 && self.focused_todo(a).is_none() && a.ui.focus != id("plan says") {
            return None;
        }
        let mut i = at + d;
        while i >= 0 && (i as usize) < self.days.len() {
            let (day, l) = &self.days[i as usize];
            if let Some(k) = near(&mut l.iter().map(|s| piece_key(*day, &s.p))) {
                return Some(k);
            }
            i += d;
        }
        if d < 0 && at >= 0 { near(&mut self.todos.iter().map(todo_key)).or(Some(id("plan says"))) } else { None }
    }
}
impl View for PlanPage {
    fn name(&self) -> &'static str {
        "plan"
    }
    fn state(&self) -> String {
        self.days
            .iter()
            .flat_map(|d| {
                d.1.iter().map(|s| {
                    format!("{:?} {} {}-{}{}", s.p.kind, s.p.title, time(s.p.from), time(s.p.to()), if s.p.done { " done" } else { "" })
                })
            })
            .collect::<Vec<_>>()
            .join(" | ")
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.arts.clear();
            self.fill(a);
        }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if self.carry.is_some() {
            return vec![
                (Cap::Text("↑"), ""),
                (Cap::Text("↓"), "Earlier or later"),
                (Cap::Text("←"), ""),
                (Cap::Text("→"), "Another day"),
                (Cap::Open, "Put it down"),
                (Cap::Back, "Leave it"),
            ];
        }
        let mut l = vec![];
        if self.focused_todo(a).is_some() {
            l.push((Cap::Open, "Plan it"));
        }
        if self.focused(a).is_some_and(|(_, s)| s.p.kind == Kind::Slot) {
            l.extend([(Cap::Open, "Options"), (Cap::Tick, "Tick off")]);
        }
        if self.focused_todo(a).is_some() || self.focused(a).is_some_and(|(_, s)| s.p.kind == Kind::Slot) {
            l.extend([(Cap::Text("+"), ""), (Cap::Text("−"), "Longer or shorter")]);
        }
        l.extend([
            (Cap::Text("PgUp"), ""),
            (Cap::Text("PgDn"), if self.week(a) { "Another week" } else { "Another day" }),
            (Cap::Back, "Back"),
        ]);
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun || self.edits != a.edits || self.minute != a.now.div_euclid(60) || self.week(a) != (self.days.len() > 1) {
            self.fill(a);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let week = self.week(a);
        let today = a.today();
        let (title, about) = if week {
            let (from, to) = (self.days[0].0, self.days[6].0);
            let ((_, m1, d1), (_, m2, d2)) = (civil(from * DAY), civil(to * DAY));
            (
                if (from..=to).contains(&today) {
                    "This week".into()
                } else {
                    format!(
                        "{d1}{} to {d2} {}",
                        if m1 == m2 { String::new() } else { format!(" {}", MONTHS[m1 as usize - 1]) },
                        MONTHS[m2 as usize - 1]
                    )
                },
                String::new(),
            )
        } else {
            let name = capital(&day_name(self.day, today));
            let about = if (0..=6).contains(&(self.day - today)) || self.day == today - 1 {
                long_date(self.day * DAY).trim_start_matches(&name).trim().to_string()
            } else {
                String::new()
            };
            (name, about)
        };
        let mine: i32 = self.days.iter().flat_map(|d| &d.1).filter(|s| s.p.kind == Kind::Slot).map(|s| s.p.long).sum();
        let about =
            if mine > 0 { format!("{about}{}{} planned", if about.is_empty() { "" } else { "  ·  " }, length(mine)) } else { about };
        let buttons = vec![
            (Some("chevron-left"), String::new(), Act::Tell(BACK)),
            (Some("chevron-right"), String::new(), Act::Tell(ON)),
            (Some("wand-sparkles"), "Plan it for me".into(), Act::Tell(FOR_ME)),
            (Some(if week { "calendar-1" } else { "calendar-range" }), if week { "Day" } else { "Week" }.into(), Act::Tell(WEEK)),
            (Some("plus"), "Add…".into(), Act::Tell(ADD)),
        ];
        let y = a.page_head(&title, &about, buttons);
        let foot = 74.0 * u;
        let room = w - edge * 2.0;
        let gap = 34.0 * u;
        let lw =
            if room > 760.0 * a.dpi { (room * if week { 0.24 } else { 0.35 }).within(a.m(230.0, 300.0), a.m(360.0, 540.0)) } else { 0.0 };
        let area = r(edge + if lw > 0.0 { lw + gap } else { 0.0 }, y, room - if lw > 0.0 { lw + gap } else { 0.0 }, h - y - foot);
        if !std::mem::replace(&mut self.begun, true) {
            self.pm = a.m(60.0, 88.0) / 60.0;
            let first = self.days.iter().flat_map(|d| &d.1).map(|s| s.p.from).min().unwrap_or(1440);
            let now = if (self.days[0].0..=self.days[self.days.len() - 1].0).contains(&today) {
                a.minute_now() - 80
            } else {
                a.s.plan.begins - 30
            };
            let to = now.min(if self.day == today { now } else { first - 30 }).max(0) as f32 * self.pm;
            self.hours.max = f32::MAX;
            self.hours.to = to;
            self.hours.at = to;
            self.area = area;
            a.ui.want = Some(
                self.todos
                    .first()
                    .filter(|_| lw > 0.0)
                    .map(todo_key)
                    .or(self.days.iter().flat_map(|(d, l)| l.iter().map(|s| piece_key(*d, &s.p))).next())
                    .unwrap_or(id(("page button", 2usize))),
            );
        }
        a.ui.fallback = id("page back");
        if lw > 0.0 {
            self.draw_list(a, r(edge, y, lw, h - y - foot));
        }
        self.draw_hours(a, area);
        // What you hold comes along while it's not over the hours.
        if let Some(g) = self.grab.as_ref().filter(|g| g.moved && g.to.is_none()) {
            let title = match g.what {
                What::New(i) => self.todos.get(i).map(|t| t.label.clone()),
                What::Slot(n) | What::Edge(n) => a.s.plan.slots.iter().find(|s| s.n == n).map(|s| s.title.clone()),
            }
            .unwrap_or_default();
            let size = a.m(13.5, 17.0);
            let t = a.g.words(&title, font(size).weight(600), 300.0 * u);
            let (x, y) = a.ui.mouse();
            let q = r(x + 14.0 * u, y + 10.0 * u, t.w + 36.0 * u, size * 2.5);
            a.g.shadow(q.moved(0.0, 8.0 * u), 24.0 * u, 0.6);
            a.g.glass(q, 12.0 * u, PANEL, 0.3);
            a.g.say(&t, q.x + 18.0 * u, q.cy() - t.h / 2.0, white(1.0));
        }
        let next = (a.now.div_euclid(60) + 1) * 60 - a.now;
        let t = a.t + next as f64 + 0.05;
        a.ui.wake_at(t);
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            BACK => self.turn(a, -1),
            ON => self.turn(a, 1),
            FOR_ME => {
                let day = self.day.max(a.today());
                a.plan_for_me(day);
                self.fill(a);
                if let Some(from) = self.days.iter().flat_map(|d| &d.1).filter(|s| s.p.kind == Kind::Slot).map(|s| s.p.from).min() {
                    self.show(from as f32, from as f32 + 240.0);
                }
            }
            WEEK => {
                a.s.plan.week = !a.s.plan.week;
                a.s.dirty = true;
                a.sound(Sound::Section);
                self.came = (a.t, 0.0);
                self.fill(a);
            }
            ADD => a.plan_add(self.day, ""),
            n if (TODO..LONG).contains(&n) => self.put(a, (n - TODO) as usize),
            n if (LONG..PIECE).contains(&n) => {
                if let Some(t) = self.todos.get((n - LONG) as usize).cloned() {
                    let now = a.takes(&t);
                    let next = LONGS.iter().find(|l| **l > now).copied().unwrap_or(LONGS[0]);
                    a.remember_long(&t.label, next);
                    a.sound(Sound::Move);
                }
            }
            n if (PIECE..TICK).contains(&n) => {
                if let Some((day, s)) = self.piece((n - PIECE) as usize) {
                    let p = s.p.clone();
                    self.options(a, day, &p);
                }
            }
            n if n >= TICK => {
                if let Some(p) = self.piece((n - TICK) as usize).map(|s| s.1.p.clone()) {
                    a.plan_tick(&p);
                    self.fill(a);
                }
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if let Some((n, was)) = self.carry.clone() {
            match p.key {
                Key::Up => self.shift(a, n, 0, if p.shift { -5 } else { -STEP }, 0),
                Key::Down => self.shift(a, n, 0, if p.shift { 5 } else { STEP }, 0),
                Key::Left => self.shift(a, n, -1, 0, 0),
                Key::Right => self.shift(a, n, 1, 0, 0),
                Key::Enter | Key::Space => {
                    self.carry = None;
                    self.moved = None;
                    a.sound(Sound::Choose);
                }
                Key::Esc => {
                    self.carry = None;
                    if self.moved.take().is_some() {
                        a.undos.pop();
                    }
                    if let Some(s) = a.slot(n) {
                        *s = was;
                    }
                    self.day = a.s.plan.slots.iter().find(|s| s.n == n).map_or(self.day, |s| s.day);
                    a.sound(Sound::Cancel);
                    a.plan_changed();
                    self.fill(a);
                }
                _ => {}
            }
            return true;
        }
        let on = self.focused(a).map(|(_, s)| s.p.clone());
        let mine = on.as_ref().filter(|p| p.kind == Kind::Slot).map(|p| p.n);
        let todo = self.focused_todo(a);
        let longer = match p.key {
            Key::Char('+' | '=') => STEP,
            Key::Char('-' | '−') => -STEP,
            _ => 0,
        };
        match p.key {
            Key::PageUp => self.turn(a, -1),
            Key::PageDown => self.turn(a, 1),
            Key::Up | Key::Down if p.shift && mine.is_some() => {
                self.shift(a, mine.unwrap(), 0, if p.key == Key::Up { -STEP } else { STEP }, 0)
            }
            Key::Left | Key::Right if p.shift && mine.is_some() => {
                self.shift(a, mine.unwrap(), if p.key == Key::Left { -1 } else { 1 }, 0, 0)
            }
            Key::Left | Key::Right if p.plain() => match self.beside(a, if p.key == Key::Left { -1 } else { 1 }) {
                Some(k) => {
                    a.ui.set(k);
                    a.sound(Sound::Move);
                }
                None if on.is_some() || todo.is_some() => a.sound(Sound::End),
                None => return false,
            },
            // The list ends, it doesn't go on in the hours.
            Key::Down if p.plain() && a.ui.focus == id("plan says") => a.sound(Sound::End),
            Key::Up if p.plain() && on.is_some() && a.ui.spot(a.ui.focus).is_some_and(|s| s.row == 500) => {
                a.ui.set(id(("page button", 2usize)));
                a.sound(Sound::Move);
            }
            Key::Up | Key::Down if p.plain() && on.is_some() && self.days.len() > 1 => {
                // Up and down stays on its day.
                let (day, l) = self.days.iter().find(|(d, l)| l.iter().any(|s| piece_key(*d, &s.p) == a.ui.focus)).unwrap();
                let i = l.iter().position(|s| piece_key(*day, &s.p) == a.ui.focus).unwrap() as i32 + if p.key == Key::Up { -1 } else { 1 };
                let to = if i < 0 { Some(id(("page button", 2usize))) } else { l.get(i as usize).map(|s| piece_key(*day, &s.p)) };
                match to {
                    Some(k) => {
                        a.ui.set(k);
                        a.sound(Sound::Move);
                    }
                    None => a.sound(Sound::End),
                }
            }
            Key::Char('x') | Key::Space if on.as_ref().is_some_and(|p| matches!(p.kind, Kind::Slot | Kind::Due)) => {
                a.plan_tick(&on.unwrap());
                self.fill(a);
            }
            Key::Delete | Key::Back if mine.is_some() => self.remove(a, mine.unwrap()),
            _ if longer != 0 && mine.is_some() => self.shift(a, mine.unwrap(), 0, 0, longer),
            _ if longer != 0 && todo.is_some() => {
                let t = self.todos[todo.unwrap()].clone();
                let now = a.takes(&t);
                let to = (now + longer).within(STEP, 480);
                a.sound(if to == now { Sound::End } else { Sound::Move });
                a.remember_long(&t.label, to);
            }
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        if self.list.w > 0.0 && a.ui.mouse().0 < self.list.right() + 10.0 * a.u {
            self.left.wheel(a, dy);
        } else {
            self.hours.by(dy * 110.0 * a.u);
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                self.carry = None;
                let twice = a.t - self.clicked.0 < 0.4 && (x - self.clicked.1).hypot(y - self.clicked.2) < 7.0 * a.dpi;
                self.clicked = (if twice { -9.0 } else { a.t }, x, y);
                let Some(s) = a.ui.under(x, y).cloned() else {
                    if twice && self.area.has(x, y) {
                        let day = self.day_at(x).unwrap_or(self.day);
                        let at = ((y - self.top) / self.pm / 30.0).floor() as i32 * 30;
                        a.sound(Sound::Popup);
                        a.plan_add(day, &format!(" {}", time(at.within(0, 23 * 60 + 30))));
                        return true;
                    }
                    return false;
                };
                let what = match s.act {
                    Act::Tell(n) if (TODO..LONG).contains(&n) => {
                        let i = (n - TODO) as usize;
                        self.todos.get(i).map(|t| (What::New(i), a.takes(t), 0))
                    }
                    Act::Tell(n) if (PIECE..TICK).contains(&n) => {
                        self.piece((n - PIECE) as usize).filter(|p| p.1.p.kind == Kind::Slot).map(|(_, p)| {
                            let edge = y > s.r.bottom() - 9.0 * a.u && s.r.h > 20.0 * a.u;
                            (if edge { What::Edge(p.p.n) } else { What::Slot(p.p.n) }, p.p.long, ((y - s.r.y) / self.pm) as i32)
                        })
                    }
                    _ => None,
                };
                let Some((what, long, inside)) = what else { return false };
                a.ui.set(s.id);
                self.grab = Some(Grab { what, key: s.id, from: (x, y), inside, long, moved: false, to: None, off: false });
                true
            }
            Mouse::Move(x, y) => {
                if self.grab.is_none() {
                    return false;
                }
                self.hold(a, x, y);
                true
            }
            Mouse::Up(..) => {
                if self.grab.is_none() {
                    return false;
                }
                self.let_go(a);
                true
            }
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.grab.take().is_some() {
            a.sound(Sound::Cancel);
            return true;
        }
        false
    }
}
impl App {
    fn change_lesson(&mut self, n: u32) {
        let Some(l) = self.s.plan.lessons.iter().find(|l| l.n == n).cloned() else { return };
        let text = format!(
            "{} every {} {}-{}{}",
            l.title,
            WEEKDAYS[l.weekday],
            time(l.from),
            time(l.from + l.long),
            if l.place.is_empty() { String::new() } else { format!(" @ {}", l.place) }
        );
        self.open(
            Form::new("lesson", "Change it", "Save").icon("graduation-cap").fill("Art History every Monday 9-10:45 @ 2.14", &text, 1).save(
                move |a, f| {
                    let s = read(f.text(0));
                    let (Some(from), Some(day)) = (s.from, s.days.first().copied()) else {
                        return Err("Write the day and the time as well.".into());
                    };
                    if s.title.is_empty() {
                        return Err("It needs a name.".into());
                    }
                    a.plan_undo("The timetable is as it was.");
                    if let Some(l) = a.s.plan.lessons.iter_mut().find(|l| l.n == n) {
                        (l.title, l.weekday, l.from, l.long, l.place) =
                            (capital(&s.title), day, from, s.long.unwrap_or(l.long), s.place.clone());
                    }
                    a.sound(Sound::Saved);
                    a.plan_changed();
                    Ok(())
                },
            ),
        );
    }
}
