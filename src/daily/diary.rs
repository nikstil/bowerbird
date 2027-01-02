//! What you did, one square a day: the more, the brighter.
use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Did {
    /// To-dos you ticked off.
    pub todos: u32,
    /// Notes you made or changed.
    pub notes: u32,
}
/// What can be looked at on its own.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    All,
    Todos,
    Study,
    Cards,
    Notes,
    Habits,
}
const KINDS_OF: [(Kind, &str, &str); 6] = [
    (Kind::All, "Everything", "sparkles"),
    (Kind::Todos, "To-dos", "list-checks"),
    (Kind::Study, "Study time", "timer"),
    (Kind::Cards, "Cards", "square-stack"),
    (Kind::Notes, "Notes", "file-text"),
    (Kind::Habits, "Habits", "repeat"),
];

impl App {
    /// Counts something for today.
    pub fn did_todo(&mut self, done: bool) {
        let d = self.s.daily.diary.entry(self.now.div_euclid(DAY)).or_default();
        d.todos = if done { d.todos + 1 } else { d.todos.saturating_sub(1) };
        self.s.dirty = true;
    }
    /// How many notes were changed today. A note counts once a day.
    pub fn count_notes(&mut self) {
        let today = self.now.div_euclid(DAY);
        let n = self.v.notes.values().filter(|n| n.time.div_euclid(DAY) == today).count() as u32;
        let old = self.s.daily.diary.get(&today).map_or(0, |d| d.notes);
        if n > old {
            self.s.daily.diary.entry(today).or_default().notes = n;
            self.s.dirty = true;
        }
    }
    fn did_on(&self, day: i64, kind: Kind) -> u32 {
        let d = self.s.daily.diary.get(&day).copied().unwrap_or_default();
        match kind {
            Kind::All => 0,
            Kind::Todos => d.todos,
            Kind::Study => self.studied_on(day) / 60,
            Kind::Cards => self.practise.learned.days.get(&day).map_or(0, |c| c.0),
            // From before it was counted: notes that were last changed that day.
            Kind::Notes => d.notes,
            Kind::Habits => self.s.daily.habits.iter().filter(|h| h.days.contains(&day)).count() as u32,
        }
    }
    /// How full a day was, from 0 to 1.
    fn fullness(&self, day: i64, kind: Kind, old: &BTreeMap<i64, u32>) -> f32 {
        let part = |k: Kind| {
            let n =
                if k == Kind::Notes { self.did_on(day, k).max(old.get(&day).copied().unwrap_or(0)) } else { self.did_on(day, k) } as f32;
            n / match k {
                Kind::All => 1.0,
                Kind::Todos => 6.0,
                Kind::Study => 120.0,
                Kind::Cards => 60.0,
                Kind::Notes => 8.0,
                Kind::Habits => self.s.daily.habits.len().max(1) as f32,
            }
        };
        let k = if kind == Kind::All { KINDS_OF.iter().skip(1).map(|x| part(x.0).min(1.0)).sum::<f32>() / 1.6 } else { part(kind) };
        // Even a little shows.
        if k > 0.0 { (0.16 + k * 0.84).min(1.0) } else { 0.0 }
    }
    /// Notes by the day they were last changed, for days from before it was counted.
    fn notes_by_day(&self) -> BTreeMap<i64, u32> {
        let mut m = BTreeMap::new();
        for n in self.v.notes.values() {
            *m.entry(n.time.div_euclid(DAY)).or_insert(0) += 1;
        }
        m
    }
    pub(super) fn year_card(&mut self) -> Option<Card> {
        Some(App::card(("widget", "year"), (360.0, 230.0), Face::Own(Rc::new(draw_card)), act(|a| a.open_year())))
    }
    pub fn open_year(&mut self) {
        self.s.add("year");
        self.page(YearPage::default());
    }
    /// The year, with one day already chosen, and only what you studied.
    pub fn open_studied(&mut self, day: i64) {
        self.s.add("year");
        self.page(YearPage { held: Some(day), kind: Kind::Study, ..Default::default() });
    }
}
fn draw_card(a: &mut App, b: R, hot: f32, radius: f32) {
    let u = a.u;
    a.card_glass(b, hot, radius);
    let (px, py) = (22.0 * u, 17.0 * u);
    let small = font(a.m(12.0, 16.0));
    a.g.text("Your year in squares", b.x + px, b.y + py, small, b.w - px * 2.0, QUIET);
    let today = a.now.div_euclid(DAY);
    let top = b.y + py + small.size * 1.9;
    let sq = (b.bottom() - py - top) / (7.0 + 6.0 * 0.24);
    let gap = sq * 0.24;
    let weeks = ((b.w - px * 2.0 + gap) / (sq + gap)).floor() as i64;
    let first = monday(today) - (weeks - 1) * 7;
    // (Once a second and at each change, not in every picture: it goes through all notes.)
    thread_local!(static FULL: Worked<(u64, i64, i64), Vec<f32>> = const { Worked::new() });
    let full = FULL.with(|f| {
        f.get((a.v.rev, a.now, first), || {
            let old = a.notes_by_day();
            (first..=today).map(|d| a.fullness(d, Kind::All, &old)).collect()
        })
    });
    let c = accent(1.0);
    let c = if c == white(1.0) { rgba(130, 200, 255, 1.0) } else { c };
    a.day_squares((b.x + px, top), sq, gap, first, today - first + 1, |d| full[(d - first) as usize], c);
}

pub struct YearPage {
    kind: Kind,
    /// The day you're on.
    day: i64,
    /// Kept by a click, until you click somewhere else.
    held: Option<i64>,
    begun: bool,
    old: BTreeMap<i64, u32>,
    /// How full each day was, and what's said about them all.
    full: Worked<(u64, i64, i64, usize), (Vec<f32>, String)>,
    /// The notes of the day you're on.
    notes: Worked<(u64, i64), Vec<String>>,
}
impl Default for YearPage {
    fn default() -> Self {
        YearPage { kind: Kind::All, day: 0, held: None, begun: false, old: BTreeMap::new(), full: Worked::new(), notes: Worked::new() }
    }
}
fn day_key(day: i64) -> u64 {
    id(("year day", day))
}
impl YearPage {
    fn said(&self, a: &App, kind: Kind, n: u32) -> String {
        let n_ = n as usize;
        match kind {
            Kind::Todos => format!("{} done", amount(n_, "to-do")),
            Kind::Study => format!("{} studied", crate::focus::spent(n * 60)),
            Kind::Cards => format!("{} learned", amount(n_, "card")),
            Kind::Notes => format!("{} changed", amount(n_, "note")),
            Kind::Habits => format!("{} of {} kept", n, amount(a.s.daily.habits.len(), "habit")),
            Kind::All => String::new(),
        }
    }
    fn count(&self, a: &App, day: i64, kind: Kind) -> u32 {
        let n = a.did_on(day, kind);
        if kind == Kind::Notes { n.max(self.old.get(&day).copied().unwrap_or(0)) } else { n }
    }
    fn step(&mut self, a: &mut App, d: i64, first: i64, today: i64) {
        let to = self.day + d;
        if to < first || to > today {
            return a.sound(Sound::End);
        }
        self.day = to;
        self.held = None;
        a.sound(Sound::Move);
        a.ui.want = Some(day_key(to));
    }
    fn first(&self, today: i64) -> i64 {
        monday(today) - 52 * 7
    }
}
impl View for YearPage {
    fn name(&self) -> &'static str {
        "year"
    }
    fn state(&self) -> String {
        format!("{:?} on {}", self.kind, iso(self.day * DAY))
    }
    fn changed(&mut self, a: &mut App) {
        self.old = a.notes_by_day();
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Week"), (Cap::Text("↑"), ""), (Cap::Text("↓"), "Day")];
        if a.ui.focus == day_key(self.day) {
            l.push((Cap::Open, "More about it"));
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let today = a.now.div_euclid(DAY);
        if !std::mem::replace(&mut self.begun, true) {
            self.day = self.held.unwrap_or(today).within(self.first(today), today);
            self.old = a.notes_by_day();
            a.ui.want = Some(day_key(self.day));
        }
        a.ui.fallback = day_key(self.day);
        let first = self.first(today);
        let full = self.full.get((a.v.rev, a.now, first, self.kind as usize), || {
            let full: Vec<f32> = (first..=today).map(|d| a.fullness(d, self.kind, &self.old)).collect();
            let about = match self.kind {
                Kind::All => format!("Something happened on {}", amount(full.iter().filter(|k| **k > 0.0).count(), "day")),
                k => self.said(a, k, (first..=today).map(|d| self.count(a, d, k) as u64).sum::<u64>() as u32),
            };
            (full, about)
        });
        let (full, about) = &*full;
        let mut y = a.page_head("Your year", about, vec![]);
        a.ui.row = 3;
        let l: Vec<crate::pages::Choice> =
            KINDS_OF.iter().enumerate().map(|(i, k)| (Some(k.2), k.1.to_string(), k.0 == self.kind, Act::Tell(1 + i as u32))).collect();
        y += a.choices("year kinds", edge, y, w - edge * 2.0, &l) + 30.0 * u;
        // The squares, as wide as the page.
        let small = font(a.m(11.0, 14.0));
        let left = a.g.wide("Wed", small) + 14.0 * u;
        let wide = w - edge * 2.0 - left;
        let sq = (wide / (53.0 + 52.0 * 0.22)).min((h - y - 300.0 * u) / 8.4).max(4.0);
        let gap = sq * 0.22;
        let x0 = edge + left;
        let top = y + small.size * 1.8;
        for (i, d) in ["Mon", "Wed", "Fri", "Sun"].into_iter().enumerate() {
            a.g.text(d, edge, top + (i * 2) as f32 * (sq + gap) + sq / 2.0 - small.size * 0.68, small, left, QUIET);
        }
        let c = accent(1.0);
        let c = if c == white(1.0) { rgba(130, 200, 255, 1.0) } else { c };
        let mut month = 0;
        let mut last_x = -1000.0;
        for i in 0..=(today - first) {
            let day = first + i;
            let (col, row) = (i / 7, i % 7);
            let b = r(x0 + col as f32 * (sq + gap), top + row as f32 * (sq + gap), sq, sq);
            let (_, m, d) = civil(day * DAY);
            if row == 0 && m != month && d <= 7 {
                month = m;
                if b.x - last_x > 40.0 * u {
                    a.g.text(&MONTHS[m as usize - 1][..3], b.x, y, small, 80.0 * u, QUIET);
                    last_x = b.x;
                }
            }
            let key = day_key(day);
            a.ui.row = 10 + row as u32;
            let s = a.ui.put(&a.g, key, b.grow(gap / 2.0), Act::Tell(1000 + i as u32));
            s.first = day == self.day;
            let k = full[i as usize];
            // They light up one week after the other.
            let come = a.ui.ease_from(key ^ 5, 0.0, 1.0, 0.25 + col as f32 * 0.012);
            let fill = if k <= 0.0 { white(0.08) } else { [c[0], c[1], c[2], (0.22 + 0.78 * k) * come] };
            a.g.block(b, sq * 0.26, fill);
            // Pointing at a day shows it. A click keeps it, so the way down to its notes doesn't change it.
            if a.ui.hot(key) && !a.ui.keys && self.held.is_none() {
                self.day = day;
            }
            if a.ui.focus == key && a.ui.keys {
                self.day = day;
                a.g.frame(b.grow(2.5 * u), sq * 0.34, 2.2 * a.px(), white(1.0));
            } else if self.day == day {
                a.g.frame(
                    b.grow(2.0 * u),
                    sq * 0.34,
                    if self.held.is_some() { 2.2 } else { 1.4 } * a.px(),
                    white(if self.held.is_some() { 1.0 } else { 0.7 }),
                );
            }
        }
        // What that day was like.
        let y = top + 7.0 * (sq + gap) + 34.0 * u;
        let day = self.day;
        let title = if day == today { "Today".to_string() } else { long_date(day * DAY) };
        let t = a.g.words(&title, font(a.m(18.0, 26.0)).weight(700), wide);
        a.g.say(&t, edge, y, white(1.0));
        let line = font(a.m(14.0, 18.5));
        let mut x = edge;
        let ty = y + t.h + 12.0 * u;
        let mut any = false;
        for k in KINDS_OF.iter().skip(1) {
            let n = self.count(a, day, k.0);
            if n == 0 {
                continue;
            }
            any = true;
            let said = self.said(a, k.0, n);
            let s = line.size * 1.15;
            a.g.icon(k.2, x, ty + line.size * 0.1, s, 2.0, white(0.8));
            x += s + 9.0 * u + a.g.text(&said, x + s + 9.0 * u, ty, line, wide, white(0.95)).0 + 30.0 * u;
        }
        if !any {
            a.g.text(if day == today { "Nothing yet." } else { "Nothing that was counted." }, edge, ty, line, wide, QUIET);
        }
        // Notes from that day lead back to them.
        let notes = self.notes.get((a.v.rev, day), || {
            let mut l: Vec<String> =
                a.v.notes
                    .values()
                    .filter(|n| n.time.div_euclid(DAY) == day && a.v.section_of(&n.path).is_some())
                    .map(|n| n.path.clone())
                    .collect();
            l.sort();
            l
        });
        let mut x = edge;
        let ny = ty + line.size * 2.4;
        a.ui.row = 30;
        let bh = a.m(32.0, 42.0);
        if ny < h - 120.0 * u {
            let bw = a.g.wide("In the calendar", font(a.m(13.0, 17.0)).weight(500)) + 58.0 * u;
            let to = act(move |a| a.open_calendar(Some(day)));
            a.small(id("year day calendar"), r(x, ny, bw, bh), "In the calendar", Some("calendar"), false, to);
            x += bw + 10.0 * u;
        }
        for (i, p) in notes.iter().take(6).enumerate() {
            let label = stem(p).to_string();
            let bw = (a.g.wide(&label, font(a.m(13.0, 17.0)).weight(500)) + 58.0 * u).min(300.0 * u);
            if x + bw > w - edge || ny > h - 120.0 * u {
                break;
            }
            let q = p.clone();
            a.small(id(("year note", i)), r(x, ny, bw, bh), &label, Some("file-text"), false, act(move |a| a.open_note(&q, None)));
            x += bw + 10.0 * u;
        }
        if a.top_view_is_drawn() {
            a.draw_hints(&self.hints(a));
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1..=6 => {
                self.kind = KINDS_OF[n as usize - 1].0;
                a.sound(Sound::Choose);
            }
            n if n >= 1000 => {
                let today = a.now.div_euclid(DAY);
                let day = self.first(today) + (n - 1000) as i64;
                // Once more lets it go again. With keys, it's the way down to what's below.
                self.held = if self.held == Some(day) && !a.ui.keys { None } else { Some(day) };
                self.day = day;
                a.sound(Sound::Select);
                if a.ui.keys {
                    a.ui.want = Some(id("year day calendar"));
                }
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let today = a.now.div_euclid(DAY);
        if !p.plain() || a.ui.focus != day_key(self.day) {
            return false;
        }
        let first = self.first(today);
        let row = (self.day - first) % 7;
        match p.key {
            Key::Left => self.step(a, -7, first, today),
            Key::Right => self.step(a, 7, first, today),
            Key::Up if row > 0 => self.step(a, -1, first, today),
            Key::Down if row < 6 && self.day < today => self.step(a, 1, first, today),
            Key::Home => self.step(a, first - self.day, first, today),
            Key::End => self.step(a, today - self.day, first, today),
            _ => return false,
        }
        true
    }
}
