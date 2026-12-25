//! To-dos that come back: "every Monday", "every 2 weeks", "every 3 days after it's done".
use super::*;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Every {
    Days(i64),
    /// So many weeks, on these days of the week (one bit each, Sunday first), or on the same day as before.
    Weeks(i64, u8),
    Months(i64),
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rule {
    every: Every,
    /// It counts from the day you did it, not from the day it was due.
    after: bool,
}
/// What a text says about coming back, and where it says so.
pub fn rule(text: &str) -> Option<(Rule, Range<usize>)> {
    let low = text.to_lowercase();
    if low.len() != text.len() {
        return None;
    }
    // Words and where they are.
    let mut words: Vec<(usize, &str)> = vec![];
    let mut from = None;
    for (i, c) in low.char_indices().chain([(low.len(), ' ')]) {
        match (c.is_alphanumeric() || c == '\'' || c == '’', from) {
            (true, None) => from = Some(i),
            (false, Some(f)) => {
                words.push((f, &low[f..i]));
                from = None;
            }
            _ => {}
        }
    }
    let end = |w: (usize, &str)| w.0 + w.1.len();
    let day = |w: &str| {
        WEEKDAYS.iter().position(|d| {
            let d = d.to_lowercase();
            w == d || w.strip_suffix('s') == Some(&d) || w.len() >= 3 && w.len() < 5 && d.starts_with(w)
        })
    };
    for i in 0..words.len() {
        let w = words[i];
        let one = match w.1 {
            "daily" => Some(Every::Days(1)),
            "weekly" => Some(Every::Weeks(1, 0)),
            "monthly" => Some(Every::Months(1)),
            "yearly" => Some(Every::Months(12)),
            _ => None,
        };
        let (every, mut to, mut next) = if let Some(e) = one {
            (e, end(w), i + 1)
        } else if w.1 == "every" || w.1 == "each" {
            let Some(mut x) = words.get(i + 1).copied() else { continue };
            let mut n = 1;
            let mut k = i + 1;
            let number = x.1.parse::<i64>().ok().or(match x.1 {
                "other" | "second" | "two" => Some(2),
                "third" | "three" => Some(3),
                "four" => Some(4),
                _ => None,
            });
            if let Some(m) = number.filter(|m| (1..=400).contains(m)) {
                n = m;
                k += 1;
                let Some(y) = words.get(k).copied() else { continue };
                x = y;
            }
            let e = match x.1 {
                "day" | "days" | "morning" | "evening" | "night" => Every::Days(n),
                "week" | "weeks" => Every::Weeks(n, 0),
                "month" | "months" => Every::Months(n),
                "year" | "years" => Every::Months(12 * n),
                "weekday" | "weekdays" => Every::Weeks(1, 0b0111110),
                "weekend" | "weekends" => Every::Weeks(1, 0b1000001),
                d => {
                    let Some(d) = day(d) else { continue };
                    let mut bits = 1u8 << d;
                    // "and Thursday", ", Wed and Fri"
                    while let Some(y) = words.get(k + 1) {
                        let (j, y) = if y.1 == "and" { (k + 2, words.get(k + 2).copied()) } else { (k + 1, Some(*y)) };
                        let Some((y, d)) = y.and_then(|y| Some((y, day(y.1)?))) else { break };
                        bits |= 1 << d;
                        k = j;
                        x = y;
                    }
                    Every::Weeks(n, bits)
                }
            };
            (e, end(x), k + 1)
        } else {
            continue;
        };
        // "after it's done", "after done", "after doing it"
        let mut after = false;
        if words.get(next).is_some_and(|w| w.1 == "after") {
            let stop = (next + 1..(next + 4).min(words.len())).find(|k| matches!(words[*k].1, "done" | "doing" | "finished"));
            if let Some(k) = stop {
                after = true;
                next = if words[k].1 == "doing" && words.get(k + 1).is_some_and(|w| w.1 == "it") { k + 1 } else { k };
                to = end(words[next]);
            }
        }
        return Some((Rule { every, after }, w.0..to));
    }
    None
}
impl Rule {
    /// The next time after `today`, if it was due on `from`.
    pub fn next(&self, from: i64, today: i64) -> i64 {
        let base = if self.after { today } else { from };
        match self.every {
            Every::Days(n) => {
                let mut d = base + n;
                if d <= today {
                    d += (today - d) / n * n + n;
                }
                d
            }
            Every::Weeks(n, 0) => Rule { every: Every::Days(7 * n), after: self.after }.next(from, today),
            Every::Weeks(n, bits) => {
                let on = |d: i64| bits & (1 << weekday(d * DAY)) != 0;
                let begin = base.max(today);
                let next = (begin + 1..begin + 8).find(|d| on(*d)).unwrap_or(begin + 7);
                // Every second week on one day: the weeks count from when it was due.
                if n > 1 && bits.count_ones() == 1 {
                    let mut d = base + (0..7).find(|k| on(base + k)).unwrap_or(0);
                    while d <= today || d <= base {
                        d += 7 * n;
                    }
                    return d;
                }
                next
            }
            Every::Months(n) => {
                let mut k = 1;
                loop {
                    let d = add_months(base * DAY, n * k).div_euclid(DAY);
                    if d > today || k > 2000 {
                        return d;
                    }
                    k += 1;
                }
            }
        }
    }
    /// When it's due the first time, if nothing else is said.
    fn first(&self, today: i64) -> i64 {
        match self.every {
            Every::Weeks(_, bits) if bits != 0 => (today..today + 7).find(|d| bits & (1 << weekday(d * DAY)) != 0).unwrap_or(today),
            _ => today,
        }
    }
}
/// A new to-do that comes back, with the day it's due first. Nothing if it doesn't come back, or already says when.
pub fn written(text: &str, now: i64) -> Option<String> {
    let (rule, at) = rule(text)?;
    if due_in(text, now).is_some() {
        return None;
    }
    let today = now.div_euclid(DAY);
    // What's left without the rule may name a day or a time.
    let rest = format!("{} {}", text[..at.start].trim_end(), text[at.end..].trim_start());
    let said = due_said(rest.trim(), now);
    let day = said.as_ref().map_or(today, |s| s.due.at.div_euclid(DAY));
    let time = said.as_ref().filter(|s| s.due.timed).map_or(String::new(), |s| format!(" {}", clock(s.due.at)));
    let label = said.as_ref().map_or(rest.trim(), |s| s.label.trim()).trim_end_matches([',', ' ', '.']);
    let words = small_first(&text[at]);
    let label = if label.is_empty() { capital(&words) } else { format!("{label} {words}") };
    Some(format!("{label}, due {}{time}", day_words(rule.first(day))))
}
/// What a form says while you write one: "Every Monday, first on Monday 11 January".
pub fn said_again(text: &str, now: i64) -> Option<String> {
    let (_, at) = rule(text)?;
    let new = written(text, now);
    let due = due_in(new.as_deref().unwrap_or(text), now)?.0;
    let words = text[at].to_string();
    Some(format!(
        "Comes back {}. First on {}{}.",
        small_first(&words),
        long_date(due.at),
        if due.timed { format!(" at {}", clock(due.at)) } else { String::new() }
    ))
}
/// "Every Monday" as it stands inside a sentence.
fn small_first(words: &str) -> String {
    let mut c = words.chars();
    c.next().map_or(String::new(), |f| f.to_lowercase().collect::<String>() + c.as_str())
}
fn day_words(day: i64) -> String {
    let (y, m, d) = civil(day * DAY);
    format!("{d} {} {y}", &MONTHS[m as usize - 1][..3])
}
/// The to-do as it comes back after it was done, and the day.
pub fn next_text(text: &str, now: i64) -> Option<(String, i64)> {
    let (rule, _) = rule(text)?;
    let today = now.div_euclid(DAY);
    let said = due_said(text, now)?;
    let label = said.label.trim().trim_end_matches(',').to_string();
    let next = rule.next(said.due.at.div_euclid(DAY), today);
    let time = if said.due.timed { format!(" {}", clock(said.due.at)) } else { String::new() };
    Some((format!("{label}, due {}{time}", day_words(next)), next))
}

/// Takes the first open to-do with exactly this text out of a note.
fn without(note: &str, text: &str) -> Option<String> {
    let mut l: Vec<&str> = note.split('\n').collect();
    let at = l.iter().position(|x| {
        Note::read("x.md", 0, x.trim_end_matches('\r').into()).tasks.first().is_some_and(|k| k.mark == ' ' && k.text == text)
    })?;
    l.remove(at);
    Some(l.join("\n"))
}
/// Puts the next one below the to-do that was ticked.
fn with_next(note: &str, t: &Todo, new: &str) -> Option<String> {
    let mut l: Vec<String> = note.split('\n').map(String::from).collect();
    let is = |x: &String| {
        Note::read("x.md", 0, x.trim_end_matches('\r').into()).tasks.first().is_some_and(|k| k.mark != ' ' && k.text == t.text)
    };
    let at = if l.get(t.line).is_some_and(is) { t.line } else { l.iter().position(is)? };
    let from = l[at].find(&t.text)?;
    let mut line = l[at].clone();
    line.replace_range(from..from + t.text.len(), new);
    let mark = line.find("[x]").or_else(|| line.find("[X]"))?;
    line.replace_range(mark..mark + 3, "[ ]");
    l.insert(at + 1, line);
    Some(l.join("\n"))
}

impl App {
    /// A to-do that comes back was ticked: writes the next one below it.
    pub fn next_round(&mut self, t: &Todo) -> Option<String> {
        let (new, day) = next_text(&t.text, self.now)?;
        let done = self.v.edit(&t.path, |note| with_next(note, t, &new)).unwrap_or(false);
        if !done {
            return None;
        }
        self.again.insert(t.id(), new.clone());
        self.s.add("again");
        let today = self.now.div_euclid(DAY);
        self.toasts.with(
            "repeat",
            format!("It comes back {}.", if day == today + 1 { "tomorrow".into() } else { format!("on {}", long_date(day * DAY)) }),
            Act::None,
        );
        Some(new)
    }
    /// It wasn't done after all, so the next one goes away again.
    pub fn not_again(&mut self, t: &Todo) {
        if let Some(new) = self.again.remove(&t.id()) {
            let _ = self.v.edit(&t.path, |note| without(note, &new));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn day(y: i64, m: i64, d: i64) -> i64 {
        days_from(y, m, d)
    }
    #[test]
    fn reads_rules() {
        let every = |t: &str| rule(t).map(|r| (r.0.every, r.0.after));
        assert_eq!(every("Water the plants every 3 days"), Some((Every::Days(3), false)));
        assert_eq!(every("Water the plants every 3 days after it's done"), Some((Every::Days(3), true)));
        assert_eq!(every("Run every Monday and Thursday"), Some((Every::Weeks(1, 0b0010010), false)));
        assert_eq!(every("Run every Mon, Wed and Fri"), Some((Every::Weeks(1, 0b0101010), false)));
        assert_eq!(every("Clean every other week"), Some((Every::Weeks(2, 0), false)));
        assert_eq!(every("Rent, every month"), Some((Every::Months(1), false)));
        assert_eq!(every("Read every weekday"), Some((Every::Weeks(1, 0b0111110), false)));
        assert_eq!(every("Draw daily"), Some((Every::Days(1), false)));
        for t in ["Say hello to everyone", "Draw every building", "Mark every page", "Print the poster"] {
            assert_eq!(every(t), None, "{t}");
        }
    }
    #[test]
    fn the_next_time() {
        let next = |t: &str, due, today| rule(t).unwrap().0.next(due, today);
        // 11 January 2027 is a Monday.
        let mon = day(2027, 1, 11);
        assert_eq!(next("every Monday", mon, mon), mon + 7);
        assert_eq!(next("every Monday and Thursday", mon, mon), mon + 3);
        assert_eq!(next("every 3 days", mon - 10, mon), mon + 2);
        assert_eq!(next("every 3 days after done", mon - 10, mon), mon + 3);
        assert_eq!(next("every 2 weeks", mon, mon), mon + 14);
        assert_eq!(next("every second Monday", mon, mon + 2), mon + 14);
        assert_eq!(next("every month", day(2027, 1, 31), day(2027, 1, 31)), day(2027, 2, 28));
        assert_eq!(next("every weekday", mon + 4, mon + 4), mon + 7);
    }
    #[test]
    fn writes_the_next_one() {
        let now = day(2027, 1, 11) * DAY + 36000;
        assert_eq!(
            next_text("Water the plants every Monday, due 11 Jan 2027", now).unwrap().0,
            "Water the plants every Monday, due 18 Jan 2027"
        );
        assert_eq!(next_text("Call every 2 days, due 11 Jan 2027 18:00", now).unwrap().0, "Call every 2 days, due 13 Jan 2027 18:00");
        assert_eq!(next_text("Print the poster, due 11 Jan 2027", now), None);
    }
    #[test]
    fn a_new_one_gets_its_first_day() {
        let now = day(2027, 1, 12) * DAY + 36000;
        for (t, want) in [
            ("Water the plants every Monday", "Water the plants every monday, due 18 Jan 2027"),
            ("Take the bins out every Tuesday at 19:00", "Take the bins out every tuesday, due 12 Jan 2027 19:00"),
            ("Draw every day", "Draw every day, due 12 Jan 2027"),
            ("Pay the rent every month on 1 March", "Pay the rent every month, due 1 Mar 2027"),
        ] {
            assert_eq!(written(t, now).as_deref().map(str::to_lowercase), Some(want.to_lowercase()), "{t}");
        }
        assert_eq!(written("Draw every day, due 14 Jan 2027", now), None);
        assert_eq!(written("Draw every building", now), None);
    }
    #[test]
    fn the_next_one_stands_below() {
        let t = Todo {
            path: "a.md".into(),
            line: 1,
            text: "Run every day, due 11 Jan 2027".into(),
            label: "Run every day".into(),
            due: None,
            done: false,
        };
        let note = "# A\r\n- [x] Run every day, due 11 Jan 2027\r\nEnd";
        let new = with_next(note, &t, "Run every day, due 12 Jan 2027").unwrap();
        assert_eq!(new, "# A\r\n- [x] Run every day, due 11 Jan 2027\r\n- [ ] Run every day, due 12 Jan 2027\r\nEnd");
        assert_eq!(without(&new, "Run every day, due 12 Jan 2027").unwrap(), note);
    }
}
