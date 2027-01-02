//! How long you play and use things. It's only counted on this computer, and programs only if you want that.
use crate::{
    app::*,
    base::*,
    gfx::*,
    pages::{Body, Choice, page_key},
    pics::*,
    sounds::Sound,
    things::Thing,
    ui::*,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf, rc::Rc};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Used {
    /// Programs are counted too, not only games.
    pub programs: bool,
    /// Seconds for each day (counted from 1970) and each thing: a game's name in the app, or where a program is.
    pub days: BTreeMap<i64, BTreeMap<String, u32>>,
    #[serde(skip)]
    at: f64,
}
/// It looks this often, in seconds.
pub const EVERY: f64 = 30.0;
/// After so many seconds without a key, a click or a controller, a program isn't being used.
const AWAY: f32 = 300.0;

/// A path the way two of them can be compared.
fn same_way(p: &str) -> String {
    p.replace('/', "\\").to_lowercase()
}
impl App {
    /// Whether there's anything to count.
    pub fn counts_time(&self) -> bool {
        self.s.used.programs || self.s.games && self.things.of(true).next().is_some()
    }
    /// The game a running program belongs to.
    fn game_at(&self, path: &str) -> Option<&Rc<Thing>> {
        let p = same_way(path);
        self.things.of(true).find(|t| {
            let folder = same_way(&t.folder.to_string_lossy());
            let target = same_way(&t.target);
            target == p || folder.len() > 4 && p.starts_with(&(folder.trim_end_matches('\\').to_string() + "\\"))
        })
    }
    /// Looks now and then which game or program is in front.
    pub fn tend_used(&mut self) {
        let since = self.t - self.s.used.at;
        if since < EVERY {
            return;
        }
        self.s.used.at = self.t;
        // After a longer break, like sleep, nobody knows what happened.
        if since > EVERY * 3.0 || !self.counts_time() || self.in_front {
            return;
        }
        let Some(front) = self.os.front_program() else { return };
        let game = self.game_at(&front).map(|t| t.id.clone());
        let what = match game {
            Some(id) => id,
            None if self.s.used.programs && self.os.untouched() < AWAY && !same_way(&front).ends_with("\\bowerbird.exe") => {
                front.replace('\\', "/")
            }
            None => return,
        };
        let today = self.now.div_euclid(DAY);
        *self.s.used.days.entry(today).or_default().entry(what).or_default() += since.round() as u32;
        // Three months are enough to look back on.
        while self.s.used.days.len() > 100 {
            self.s.used.days.pop_first();
        }
        self.s.dirty = true;
    }
    /// Seconds for one thing since a day.
    pub fn used_since(&self, what: &str, day: i64) -> u32 {
        self.s.used.days.range(day..).filter_map(|(_, d)| d.get(what)).sum()
    }
    /// The game you played last, if that isn't too long ago.
    pub fn last_game(&self) -> Option<Rc<Thing>> {
        let day = |id: &str| self.s.used.days.iter().rev().find(|(_, d)| d.contains_key(id)).map_or(0, |(d, _)| d * DAY);
        let when = |t: &Rc<Thing>| t.played.max(day(&t.id)).max(self.s.opened.iter().find(|o| o.0 == t.id).map_or(0, |o| o.1));
        self.things.of(true).filter(|t| when(t) > self.now - 90 * DAY).max_by_key(|t| when(t)).cloned()
    }
    /// "Played yesterday, 43 hours in all"
    pub fn played_said(&self, t: &Thing) -> String {
        let today = self.used_since(&t.id, self.now.div_euclid(DAY));
        let all = if t.time > 0 { t.time as u32 * 60 } else { self.used_since(&t.id, 0) };
        let first = if today >= 60 {
            format!("{} today", crate::focus::spent(today))
        } else if t.played > 0 {
            t.when(self.now)
        } else {
            String::new()
        };
        let second = if all >= 60 && all > today { format!("{} in all", crate::focus::spent(all)) } else { String::new() };
        [first, second].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
    }
    pub fn open_time(&mut self) {
        self.s.add("time");
        self.page(TimePage::default());
    }
}

/// Where your time goes.
#[derive(Default)]
pub struct TimePage {
    body: Body,
    begun: bool,
    /// How many days it shows, less one.
    back: i64,
    rows: crate::base::Worked<(i64, i64, usize), Vec<Line>>,
}
struct Line {
    key: u64,
    name: String,
    secs: u32,
    src: Src,
    game: Option<Rc<Thing>>,
}
impl TimePage {
    fn lines(&self, a: &App) -> Vec<Line> {
        let from = a.now.div_euclid(DAY) - self.back;
        let mut all: BTreeMap<&String, u32> = BTreeMap::new();
        for d in a.s.used.days.range(from..).map(|x| x.1) {
            for (k, n) in d {
                *all.entry(k).or_default() += n;
            }
        }
        let mut l: Vec<Line> = all
            .into_iter()
            .filter(|(_, n)| *n >= 60)
            .map(|(k, secs)| {
                let game = a.things.find(k).cloned();
                let (name, src) = match &game {
                    Some(t) => (t.title.clone(), t.cover.clone().unwrap_or(t.art.clone())),
                    None => (crate::pc::named(k), Src::Shell(PathBuf::from(k.replace('/', "\\")))),
                };
                Line { key: id(("time", k)), name, secs, src, game }
            })
            .collect();
        l.sort_by_key(|x| std::cmp::Reverse(x.secs));
        l
    }
}
impl View for TimePage {
    fn name(&self) -> &'static str {
        "time"
    }
    fn state(&self) -> String {
        format!("{} days", self.back + 1)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Open"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1..=3 => {
                self.back = [0, 6, 29][n as usize - 1];
                a.sound(Sound::Choose);
            }
            4 => {
                a.s.used.programs = !a.s.used.programs;
                a.s.dirty = true;
                a.sound(if a.s.used.programs { Sound::Tick } else { Sound::Untick });
            }
            5 => {
                let was = std::mem::take(&mut a.s.used.days);
                a.s.dirty = true;
                a.sound(Sound::Untick);
                a.undo_with("Your times are back.".into(), move |a| {
                    a.s.used.days = was.clone();
                    a.s.dirty = true;
                    true
                });
                a.toasts.with("trash-2", "All times are gone. Ctrl+Z brings them back.", act(|a| a.undo()));
            }
            _ => {}
        }
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let begin = !std::mem::replace(&mut self.begun, true);
        let l = self.rows.get((a.t as i64, self.back, a.s.used.days.len()), || self.lines(a));
        let all: u32 = l.iter().map(|x| x.secs).sum();
        let mut top = vec![];
        if !a.s.used.days.is_empty() {
            top.push((Some("trash-2"), "Clear".into(), Act::Tell(5)));
        }
        let mut y = a.page_head("Where your time goes", &if all >= 60 { crate::focus::spent(all) } else { String::new() }, top);
        a.ui.row = 3;
        let on = |d: i64| self.back == d;
        let c: Vec<Choice> = vec![
            (None, "Today".into(), on(0), Act::Tell(1)),
            (None, "7 days".into(), on(6), Act::Tell(2)),
            (None, "30 days".into(), on(29), Act::Tell(3)),
        ];
        y += a.choices("time days", edge, y, w - edge * 2.0, &c) + 22.0 * u;
        let wide = (w - edge * 2.0).min(1240.0 * u);
        let switch = id("time programs");
        a.ui.fallback = l.first().map_or(switch, |x| x.key);
        if begin {
            a.ui.want = Some(a.ui.fallback);
        }
        // The days as columns, if it's more than one.
        let today = a.now.div_euclid(DAY);
        let columns = if self.back > 0 && !l.is_empty() { a.m(90.0, 130.0) } else { 0.0 };
        let rh = a.m(46.0, 62.0);
        let total = columns + l.len() as f32 * (rh + 6.0 * u) + a.m(150.0, 200.0);
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, total - (h - y));
        self.body.begin(a, y);
        let mut cy = y - at;
        if columns > 0.0 {
            let n = self.back + 1;
            let day = |d: i64| a.s.used.days.get(&d).map_or(0, |x| x.values().sum::<u32>());
            let most = (0..n).map(|i| day(today - i)).max().unwrap_or(1).max(3600);
            let gap = if n > 7 { 5.0 } else { 14.0 } * u;
            let cw = (wide - gap * (n - 1) as f32) / n as f32;
            let foot = a.m(17.0, 24.0);
            let small = font(a.m(11.0, 14.0));
            for i in 0..n {
                let d = today - (n - 1 - i);
                let x = edge + i as f32 * (cw + gap);
                let full = columns - foot - 26.0 * u;
                let k = a.ui.ease_from(id(("time column", self.back, i)), 0.0, day(d) as f32 / most as f32, 0.4);
                a.g.block(r(x, cy, cw, full), 7.0 * u, white(0.05));
                let bh = full * k;
                if bh > 1.0 {
                    a.g.block(r(x, cy + full - bh, cw, bh), 7.0 * u, if d == today { accent(0.95) } else { white(0.5) });
                }
                if n <= 7 || (n - 1 - i) % 7 == 0 {
                    a.g.text(&WEEKDAYS[weekday(d * DAY)][..3], x, cy + full + 5.0 * u, small.centre(), cw.max(40.0 * u), QUIET);
                }
            }
            cy += columns;
        }
        let most = l.first().map_or(1, |x| x.secs).max(1);
        for (i, x) in l.iter().enumerate() {
            let b = r(edge, cy, wide, rh);
            cy += rh + 6.0 * u;
            self.body.at(x.key, b.y - y + at, b.bottom() - y + at);
            a.ui.row = 10 + i as u32;
            let go = x.game.clone().map_or(Act::None, |t| act(move |a: &mut App| a.go_to("Games", &t.id)));
            let go = if x.game.is_some() {
                act(move |a| {
                    a.close_all();
                    a.settle();
                    let g = go.clone();
                    a.run(g, 0);
                })
            } else {
                go
            };
            a.ui.put(&a.g, x.key, b, go).first = true;
            if b.bottom() < y - 20.0 * u || b.y > h {
                continue;
            }
            let hot = a.ui.ease(x.key ^ 3, (a.ui.hot(x.key) || a.ui.lit(x.key)) as u8 as f32, 0.15);
            a.g.glass(b, 12.0 * u, mix(GLASS, GLASS_HOT, hot), 0.08);
            let k = a.ui.ease_from(x.key ^ 4, 0.0, x.secs as f32 / most as f32, 0.45);
            let bar = r(b.x, b.y, (b.w * k).max(b.h), b.h);
            a.g.block(bar, 12.0 * u, accent(0.20));
            let s = rh - 18.0 * u;
            a.art(&x.src, Size::Small, r(b.x + 12.0 * u, b.cy() - s / 2.0, s, s), if x.game.is_some() { 7.0 * u } else { 0.0 }, (0.5, 0.3));
            let ts = a.m(14.0, 18.5);
            let said = crate::focus::spent(x.secs);
            let sw = a.g.wide(&said, font(ts).weight(600).digits());
            a.g.text(&x.name, b.x + s + 28.0 * u, b.cy() - ts * 0.68, font(ts).weight(500), b.w - s - sw - 70.0 * u, white(1.0));
            a.g.text(&said, b.right() - sw - 20.0 * u, b.cy() - ts * 0.68, font(ts).weight(600).digits(), sw + 4.0, white(0.95));
            a.ring(x.key, b, 12.0 * u);
        }
        let ts = a.m(14.0, 18.0);
        if l.is_empty() {
            cy +=
                a.g.text(
                    "Nothing counted yet. Games are counted while you play them, as long as this app runs, also out of sight.",
                    edge,
                    cy + 4.0 * u,
                    font(ts).lines(3).height(1.35),
                    wide.min(760.0 * u),
                    QUIET,
                )
                .1 + 18.0 * u;
        }
        cy += 14.0 * u;
        a.ui.row = 500;
        let sw = a.m(300.0, 420.0).min(wide);
        let sh = a.switch_row(switch, (edge, cy, sw), Some("app-window"), "Count programs too", a.s.used.programs, Act::Tell(4));
        self.body.at(switch, cy - y + at, cy + sh - y + at);
        a.g.text(
            "Which program is in front, every half a minute, while you're there. It never leaves this computer.",
            edge + 4.0 * u,
            cy + sh + 8.0 * u,
            font(a.m(12.0, 15.0)).lines(2),
            wide,
            QUIET,
        );
        self.body.end(a, &self.hints(a));
    }
}
