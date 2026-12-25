//! Habits: small things you want to do every day, or a few times a week.
use super::*;
use crate::base::Within;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Habit {
    pub name: String,
    pub icon: String,
    /// How often a week: 7 is every day.
    pub times: u32,
    /// The days you did it, counted from 1970.
    pub days: BTreeSet<i64>,
    pub colour: usize,
    pub since: i64,
}
const ICONS: [&str; 12] =
    ["check", "book-open", "pencil", "dumbbell", "glass-water", "bed", "music", "brush", "footprints", "leaf", "heart", "languages"];
const COLOURS: [Colour; 6] = [
    rgba(120, 220, 170, 1.0),
    rgba(130, 190, 255, 1.0),
    rgba(255, 186, 110, 1.0),
    rgba(255, 150, 170, 1.0),
    rgba(196, 164, 255, 1.0),
    rgba(120, 222, 226, 1.0),
];

impl Habit {
    fn icon(&self) -> &'static str {
        ICONS.iter().find(|i| **i == self.icon).copied().unwrap_or("check")
    }
    fn colour(&self) -> Colour {
        COLOURS[self.colour % COLOURS.len()]
    }
    /// How many times in the week that begins on this Monday.
    fn in_week(&self, monday: i64) -> u32 {
        self.days.range(monday..monday + 7).count() as u32
    }
    /// How long you've kept it up: days in a row, or weeks in a row if it isn't for every day. A day or week that isn't over yet doesn't
    /// break it.
    pub fn kept_up(&self, today: i64) -> u32 {
        if self.times >= 7 {
            let mut d = if self.days.contains(&today) { today } else { today - 1 };
            let mut n = 0;
            while self.days.contains(&d) {
                n += 1;
                d -= 1;
            }
            return n;
        }
        let this = monday(today);
        let mut n = (self.in_week(this) >= self.times) as u32;
        let mut w = this - 7;
        while self.in_week(w) >= self.times.max(1) {
            n += 1;
            w -= 7;
        }
        n
    }
    /// The longest time it was ever kept up.
    fn best(&self, today: i64) -> u32 {
        let mut best = self.kept_up(today);
        for d in &self.days {
            if self.times < 7 || !self.days.contains(&(d + 1)) {
                best = best.max(self.kept_up(*d));
            }
        }
        best
    }
    fn said(&self, today: i64) -> String {
        let n = self.kept_up(today);
        let unit = if self.times >= 7 { "day" } else { "week" };
        if n == 0 {
            if self.days.is_empty() { "Not begun yet".into() } else { "Begin again".into() }
        } else {
            format!("{} in a row", amount(n as usize, unit))
        }
    }
    fn goal(&self) -> String {
        match self.times {
            7.. => "Every day".into(),
            1 => "Once a week".into(),
            n => format!("{n} times a week"),
        }
    }
}

impl App {
    /// Ticks a habit for a day, or takes the tick away.
    pub fn tick_habit(&mut self, i: usize, day: i64) {
        let today = self.now.div_euclid(DAY);
        let Some(h) = self.s.daily.habits.get_mut(i) else { return };
        let on = !h.days.remove(&day);
        if on {
            h.days.insert(day);
        }
        let (n, name, unit) = (h.kept_up(today), h.name.clone(), if h.times >= 7 { "days" } else { "weeks" });
        self.s.dirty = true;
        self.sound(if on { Sound::Tick } else { Sound::Untick });
        if on {
            self.s.add("habits");
            // Round numbers are worth a word.
            if matches!(n, 7 | 14 | 21 | 30 | 50 | 75 | 100 | 150 | 200 | 250 | 300 | 365) && day == today {
                self.toasts.with("flame", format!("{name}: {n} {unit} in a row!"), Act::None);
            }
            self.check_trophies();
        }
        self.renew_info();
    }
    pub(super) fn habit_card(&mut self) -> Option<Card> {
        let n = self.s.daily.habits.len();
        if n == 0 {
            return None;
        }
        let shown = n.min(6) as f32;
        let mut c = App::card(
            ("widget", "habits"),
            (44.0 + shown * 86.0, 40.0 + shown * 62.0),
            Face::Own(Rc::new(draw_card)),
            act(|a| a.open_habits()),
        );
        c.alt = act(|a| a.open_habits());
        Some(c)
    }
    pub fn open_habits(&mut self) {
        self.page(HabitPage::default());
    }
    /// A new one, or changes one.
    pub fn edit_habit(&mut self, at: Option<usize>) {
        let old = at.and_then(|i| self.s.daily.habits.get(i)).cloned();
        let often = [(7, "Every day"), (5, "5 times a week"), (3, "3 times a week"), (2, "Twice a week"), (1, "Once a week")];
        let chips = |l: Vec<(String, String, &'static str)>| {
            l.into_iter().map(|(label, value, icon)| Chip { icon, label, value }).collect::<Vec<_>>()
        };
        let times = old.as_ref().map_or(7, |o| o.times);
        let icon = old.as_ref().map_or(0, |o| ICONS.iter().position(|i| *i == o.icon).unwrap_or(0));
        self.open(
            Form::new("habit", if old.is_some() { "Change the habit" } else { "What do you want to do regularly?" }, "Save")
                .icon("repeat")
                .fill("Draw for ten minutes", old.as_ref().map_or("", |o| &o.name), 1)
                .chips(
                    "How often",
                    "times",
                    chips(often.iter().map(|o| (o.1.to_string(), o.0.to_string(), "")).collect()),
                    often.iter().position(|o| o.0 == times).or(Some(0)),
                )
                .chips("Sign", "icon", chips(ICONS.iter().map(|i| (String::new(), i.to_string(), *i)).collect()), Some(icon))
                .save(move |a, f| {
                    let name = f.text(0).trim().to_string();
                    if name.is_empty() {
                        return Err("It needs a name.".into());
                    }
                    let times = f.chosen(0).and_then(|t| t.parse().ok()).unwrap_or(7);
                    let icon = f.chosen(1).unwrap_or("check").to_string();
                    match at.and_then(|i| a.s.daily.habits.get_mut(i)) {
                        Some(h) => (h.name, h.times, h.icon) = (name, times, icon),
                        None => {
                            let (n, since) = (a.s.daily.habits.len(), a.now.div_euclid(DAY));
                            a.s.daily.habits.push(Habit { name, times, icon, days: BTreeSet::new(), colour: n, since });
                            if !a.s.widgets.iter().any(|w| w == "habits") {
                                a.s.widgets.insert(a.s.widgets.len().min(1), "habits".into());
                            }
                        }
                    }
                    a.s.dirty = true;
                    a.sound(Sound::Saved);
                    a.renew_info();
                    Ok(())
                }),
        );
    }
    fn habit_options(&mut self, i: usize) {
        let Some(h) = self.s.daily.habits.get(i).cloned() else { return };
        let today = self.now.div_euclid(DAY);
        let mut o = Options::new(&h.name, self.options_place(true));
        o.add("check", if h.days.contains(&today) { "Not done today after all" } else { "Done today" }, move |a| a.tick_habit(i, today));
        o.add("history", if h.days.contains(&(today - 1)) { "Not done yesterday after all" } else { "I did it yesterday too" }, move |a| {
            a.tick_habit(i, today - 1)
        });
        o.add("pencil", "Change it…", move |a| a.edit_habit(Some(i)));
        o.add("palette", "Another colour", move |a| {
            a.s.daily.habits[i].colour += 1;
            a.s.dirty = true;
            a.sound(Sound::Choose);
        });
        o.add("trash-2", "Take it away", move |a| {
            let h = a.s.daily.habits.remove(i);
            a.s.dirty = true;
            a.sound(Sound::Untick);
            a.toasts.with("repeat", format!("{} is gone. Ctrl+Z brings it back.", h.name), act(|a| a.undo()));
            a.undo_with(format!("{} is back.", h.name), move |a| {
                let n = a.s.daily.habits.len().min(i);
                a.s.daily.habits.insert(n, h.clone());
                a.s.dirty = true;
                a.renew_info();
                true
            });
            a.renew_info();
        });
        self.open(o);
    }
    /// A round button that fills when it's done. The ring around it is the week.
    fn habit_button(&mut self, i: usize, at: (f32, f32), d: f32, key: u64) {
        let h = self.s.daily.habits[i].clone();
        let today = self.now.div_euclid(DAY);
        let done = h.days.contains(&today);
        let k = self.ui.ease(key ^ 9, done as u8 as f32, 0.28);
        let hot = self.ui.ease(key ^ 10, (self.ui.hot(key) || self.ui.lit(key)) as u8 as f32, 0.15);
        let c = h.colour();
        let part = (h.in_week(monday(today)) as f32 / h.times.max(1) as f32).min(1.0);
        let part = self.ui.ease(key ^ 11, part, 0.4);
        let (x, y) = (at.0, at.1);
        let w = d * 0.065;
        self.g.ring(x, y, d / 2.0 - w / 2.0, w, white(0.14));
        if part > 0.001 {
            self.g.arc(x, y, d / 2.0 - w / 2.0, part, w, c);
        }
        self.g.dot(x, y, d * 0.39 * (1.0 + 0.05 * hot), mix(white(0.10 + 0.08 * hot), c, k));
        let s = d * 0.36;
        self.g.icon(
            if done { "check" } else { h.icon() },
            x - s / 2.0,
            y - s / 2.0,
            s,
            if done { 2.8 } else { 2.0 },
            mix(white(0.92), INK, k),
        );
    }
}
fn draw_card(a: &mut App, b: R, hot: f32, radius: f32) {
    let u = a.u;
    a.card_glass(b, hot, radius);
    let (px, py) = (22.0 * u, 17.0 * u);
    let today = a.now.div_euclid(DAY);
    let n = a.s.daily.habits.len();
    let done = a.s.daily.habits.iter().filter(|h| h.days.contains(&today)).count();
    let small = font(a.m(12.0, 16.0));
    a.g.text(
        &if done == n { "All done today".to_string() } else { format!("Habits, {done} of {n} today") },
        b.x + px,
        b.y + py,
        small,
        b.w - px * 2.0,
        QUIET,
    );
    let shown = n.min(6);
    let cw = (b.w - px * 2.0) / shown as f32;
    let top = b.y + py + small.size * 1.6;
    let d = (cw * 0.86).min(b.bottom() - top - py - small.size * 2.6);
    for i in 0..shown {
        let h = &a.s.daily.habits[i];
        let (name, kept) = (h.name.clone(), h.kept_up(today));
        let x = b.x + px + cw * (i as f32 + 0.5);
        let key = id(("habit tick", i));
        let y = top + d / 2.0 + 2.0 * u;
        a.habit_button(i, (x, y), d, key);
        let s = a.ui.put(
            &a.g,
            key,
            r(x - d / 2.0, y - d / 2.0, d, d),
            act(move |a| {
                let today = a.now.div_euclid(DAY);
                a.tick_habit(i, today)
            }),
        );
        s.mouse_only = true;
        let t = small.size * 0.82;
        let words = a.g.words(&name, font(t).weight(500).centre(), cw - 4.0 * u);
        a.g.say(&words, x - cw / 2.0 + 2.0 * u, y + d / 2.0 + 6.0 * u, white(0.92));
        let kept = if kept > 1 { kept.to_string() } else { String::new() };
        if !kept.is_empty() {
            let kw = a.g.wide(&kept, font(t).weight(600).digits());
            let ix = x - (kw + t * 1.2) / 2.0;
            let ky = y + d / 2.0 + 6.0 * u + t * 1.4;
            a.g.icon("flame", ix, ky + t * 0.12, t * 1.05, 2.2, SOON);
            a.g.text(&kept, ix + t * 1.25, ky, font(t).weight(600).digits(), kw + 4.0, SOON);
        }
    }
}

/// All habits, with every day of the last half year.
#[derive(Default)]
pub struct HabitPage {
    body: Body,
    begun: bool,
}
fn row_key(i: usize) -> u64 {
    id(("habit", i))
}
impl View for HabitPage {
    fn name(&self) -> &'static str {
        "habits"
    }
    fn state(&self) -> String {
        String::new()
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if a.s.daily.habits.is_empty() {
            return vec![(Cap::Open, "Choose"), (Cap::Back, "Back")];
        }
        vec![(Cap::Open, "Done today"), (Cap::Options, "Options"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let n = a.s.daily.habits.len();
        let today = a.now.div_euclid(DAY);
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(if n == 0 { id(("page button", 0usize)) } else { row_key(0) });
        }
        a.ui.fallback = if n == 0 { id(("page button", 0usize)) } else { row_key(0) };
        let done = a.s.daily.habits.iter().filter(|h| h.days.contains(&today)).count();
        let y = a.page_head(
            "Habits",
            &if n == 0 { String::new() } else { format!("{done} of {n} done today") },
            vec![(Some("plus"), "New habit…".into(), act(|a| a.edit_habit(None)))],
        );
        if n == 0 {
            let what = "Small things you want to do again and again: draw for ten minutes, drink enough, go to bed in time. \
                        One press a day, and you see how long you've kept it up.";
            let f = font(a.m(15.0, 20.0)).lines(4);
            a.g.text(what, edge, y + 10.0 * u, f, (w - edge * 2.0).min(720.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        let gap = 16.0 * u;
        let two = w > 1150.0 * a.dpi;
        let cols = if two { 2 } else { 1 };
        let cw = (w - edge * 2.0 - gap * (cols - 1) as f32) / cols as f32;
        let ch = a.m(150.0, 214.0);
        let all = n.div_ceil(cols) as f32 * (ch + gap) + 90.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        for i in 0..n {
            let b = r(edge + (i % cols) as f32 * (cw + gap), y + 4.0 * u + (i / cols) as f32 * (ch + gap) - at, cw, ch);
            let key = row_key(i);
            self.body.at(key, b.y - y + at, b.bottom() - y + at);
            a.ui.row = 10 + (i / cols) as u32;
            {
                let s = a.ui.put(
                    &a.g,
                    key,
                    b,
                    act(move |a| {
                        let today = a.now.div_euclid(DAY);
                        a.tick_habit(i, today)
                    }),
                );
                s.alt = act(move |a| a.habit_options(i));
                s.first = i % cols == 0;
            }
            if b.bottom() < y - 20.0 * u || b.y > h {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.card_glass(b, hot, 20.0 * u);
            let habit = a.s.daily.habits[i].clone();
            let pad = 22.0 * u;
            let d = a.m(56.0, 84.0);
            a.habit_button(i, (b.x + pad + d / 2.0, b.y + pad + d / 2.0), d, key);
            let x = b.x + pad + d + 20.0 * u;
            // As many weeks as there's room for.
            let sq = ((ch - pad * 2.0) / 7.0 * 0.80).min(20.0 * u);
            let sg = sq * 0.25;
            let tw = a.m(130.0, 210.0);
            let room = b.right() - pad - (x + tw + 16.0 * u);
            let weeks = ((room + sg) / (sq + sg)).floor().within(0.0, 53.0) as i64;
            let words = if weeks < 4 { b.right() - pad - x } else { tw };
            let name = a.g.words(&habit.name, font(a.m(16.0, 22.0)).weight(700).lines(2), words);
            a.g.say(&name, x, b.y + pad, white(1.0));
            let small = font(a.m(12.0, 15.5));
            let mut ty = b.y + pad + name.h + 6.0 * u;
            a.g.icon("flame", x, ty + small.size * 0.14, small.size * 1.1, 2.0, if habit.kept_up(today) > 0 { SOON } else { white(0.4) });
            a.g.text(&habit.said(today), x + small.size * 1.6, ty, small.weight(600), words - small.size * 1.6, white(0.95));
            ty += small.size * 1.75;
            let week = habit.in_week(monday(today));
            let line = if habit.times >= 7 {
                format!("Best: {}", amount(habit.best(today) as usize, "day"))
            } else {
                format!("{} of {} this week", week.min(99), habit.times)
            };
            a.g.text(&line, x, ty, small, words, QUIET);
            a.g.text(&habit.goal(), x, ty + small.size * 1.5, small, words, QUIET);
            if weeks >= 4 {
                let first = monday(today) - (weeks - 1) * 7;
                let sx = b.right() - pad - weeks as f32 * (sq + sg) + sg;
                let c = habit.colour();
                a.day_squares(
                    (sx, b.cy() - (sq * 7.0 + sg * 6.0) / 2.0),
                    sq,
                    sg,
                    first,
                    today - first + 1,
                    |d| habit.days.contains(&d) as u8 as f32,
                    c,
                );
            }
            a.ring(key, b, 20.0 * u);
        }
        self.body.end(a, &self.hints(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_long_it_was_kept_up() {
        // 11 January 2027 is a Monday.
        let mon = days_from(2027, 1, 11);
        let h = |times, days: &[i64]| Habit { times, days: days.iter().map(|d| mon + d).collect(), ..Default::default() };
        assert_eq!(h(7, &[-3, -2, -1]).kept_up(mon), 3);
        assert_eq!(h(7, &[-3, -2, -1, 0]).kept_up(mon), 4);
        assert_eq!(h(7, &[-3, -2]).kept_up(mon), 0);
        assert_eq!(h(7, &[-9, -8, -7, -6, -1, 0]).best(mon), 4);
        // Twice a week: this week isn't over, the two before were kept.
        assert_eq!(h(2, &[-14, -13, -7, -4]).kept_up(mon), 2);
        assert_eq!(h(2, &[-14, -13, -7, -4, 0, 1]).kept_up(mon + 1), 3);
    }
}
