//! Days you're waiting for, on a card each.
use super::*;
use crate::base::Within;

impl App {
    pub(super) fn until_cards(&mut self) -> Vec<Card> {
        let today = self.now.div_euclid(DAY);
        // Two days after it was, it goes by itself.
        if self.s.counts_to.iter().any(|c| c.day < today - 2) {
            self.s.counts_to.retain(|c| c.day >= today - 2);
            self.s.dirty = true;
        }
        self.s
            .counts_to
            .clone()
            .into_iter()
            .take(6)
            .map(|c| {
                let (title, day) = (c.title.clone(), c.day);
                let face = Face::Own(Rc::new(move |a: &mut App, b, hot, radius| draw(a, b, hot, radius, &title, day)));
                let (one, two) = (c.clone(), c.clone());
                let mut card = App::card(("until", &c.title, c.day), (236.0, 170.0), face, act(move |a| a.until_options(&one)));
                card.alt = act(move |a| a.until_options(&two));
                card
            })
            .collect()
    }
    fn until_options(&mut self, c: &crate::store::CountTo) {
        let mut o = Options::new(&c.title, self.options_place(true));
        let x = c.clone();
        o.add("pencil", "Change it…", move |a| a.edit_until(Some(&x)));
        o.add("plus", "Another day…", |a| a.edit_until(None));
        let x = c.clone();
        o.add("calendar", "Show it in the calendar", move |a| a.open_calendar(Some(x.day)));
        let x = c.clone();
        o.add("trash-2", "Take it away", move |a| {
            a.s.counts_to.retain(|c| *c != x);
            a.s.dirty = true;
            let y = x.clone();
            a.sound(Sound::Untick);
            a.toasts.with("trash-2", format!("{} is gone. Ctrl+Z brings it back.", x.title), act(|a| a.undo()));
            a.undo_with(format!("{} is back.", x.title), move |a| {
                a.s.counts_to.push(y.clone());
                a.s.counts_to.sort_by_key(|c| c.day);
                a.s.dirty = true;
                a.renew_info();
                true
            });
            a.renew_info();
        });
        self.open(o);
    }
    /// Asks what you're waiting for, and when it is.
    pub fn edit_until(&mut self, old: Option<&crate::store::CountTo>) {
        self.s.add("until");
        let (title, date) = old.map_or((String::new(), String::new()), |c| {
            (c.title.clone(), {
                let (y, m, d) = civil(c.day * DAY);
                format!("{d} {} {y}", MONTHS[m as usize - 1])
            })
        });
        let was = old.cloned();
        self.open(
            Form::new("until", if old.is_some() { "Change it" } else { "What are you waiting for?" }, "Save")
                .icon("hourglass")
                .fill("My birthday", &title, 1)
                .fill("12 March, next Friday, in 3 weeks", &date, 1)
                .says(|a, f| match day_said(f.text(1), a.now) {
                    Some(d) => format!("{}, {}", long_date(d * DAY), in_days(d - a.now.div_euclid(DAY))),
                    None => "It counts the days on Today.".into(),
                })
                .save(move |a, f| {
                    let title = f.text(0).trim().to_string();
                    let Some(day) = day_said(f.text(1), a.now) else {
                        return Err("I don't understand that date. Try 12 March, or in 3 weeks.".into());
                    };
                    if title.is_empty() {
                        return Err("It needs a name.".into());
                    }
                    if let Some(w) = &was {
                        a.s.counts_to.retain(|c| c != w);
                    }
                    if !a.s.widgets.iter().any(|w| w == "until") {
                        let n = a.s.widgets.len().min(1);
                        a.s.widgets.insert(n, "until".into());
                    }
                    a.count_to(&title, day);
                    Ok(())
                }),
        );
    }
}
/// A date as you'd say it.
fn day_said(t: &str, now: i64) -> Option<i64> {
    let t = t.trim();
    if t.is_empty() {
        return None;
    }
    due_said(&format!("x {t}"), now).or_else(|| due_said(&format!("x on {t}"), now)).map(|s| s.due.at.div_euclid(DAY))
}
fn in_days(n: i64) -> String {
    match n {
        0 => "today".into(),
        1 => "tomorrow".into(),
        n if n > 1 => format!("in {n} days"),
        n => time_ago(n * DAY, 0),
    }
}
fn draw(a: &mut App, b: R, hot: f32, radius: f32, title: &str, day: i64) {
    let u = a.u;
    let n = day - a.now.div_euclid(DAY);
    a.card_glass(b, hot, radius);
    // The closer it comes, the more it glows.
    let near = 1.0 - (n as f32 / 40.0).within(0.0, 1.0);
    let c = accent(1.0);
    a.g.blend(
        b,
        radius,
        (b.x, b.bottom()),
        (b.right(), b.y),
        &[(0.0, [c[0], c[1], c[2], 0.08 + 0.30 * near]), (1.0, [c[0], c[1], c[2], 0.0])],
    );
    let (px, py) = (20.0 * u, 17.0 * u);
    let small = font(a.m(12.0, 16.0));
    a.g.text(title, b.x + px, b.y + py, small.weight(600).lines(2), b.w - px * 2.0, white(0.96));
    let big = a.m(34.0, 58.0);
    let (word, unit) = match n {
        0 => ("Today".to_string(), ""),
        n if n < 0 => ((-n).to_string(), if n == -1 { "day ago" } else { "days ago" }),
        1 => ("1".into(), "day"),
        n => (n.to_string(), "days"),
    };
    let t = a.g.words(&word, font(if n == 0 { big * 0.62 } else { big }).weight(600).digits().height(1.0), b.w);
    let y = b.bottom() - py - small.size * 1.5 - t.h;
    a.g.say(&t, b.x + px - big * 0.03, y, white(1.0));
    if !unit.is_empty() {
        let s = a.m(13.0, 18.0);
        a.g.text(unit, b.x + px + t.w + 8.0 * u, y + t.h * 0.86 - s * 1.1, font(s), b.w - t.w - px * 2.0, white(0.9));
    }
    a.g.text(&long_date(day * DAY), b.x + px, b.bottom() - py - small.size * 1.2, small, b.w - px * 2.0, QUIET);
}
