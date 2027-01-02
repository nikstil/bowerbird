//! Quick timers ("tea 4 min") and reminders ("call mum at 5"). They ring as long as the app runs, also while its window is out of sight.
use crate::{app::*, base::*, sounds::Sound, ui::*};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alarm {
    pub title: String,
    /// When it rings, in local seconds.
    pub at: i64,
    /// How long it runs. 0 for a reminder, which belongs to a time instead.
    pub secs: u32,
    /// Tells it from the others.
    pub n: u64,
    /// The note it's about.
    pub note: String,
}

/// "4 min", "1 h 30 min", "45 s"
pub fn long(secs: u32) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let mut l = vec![];
    if h > 0 {
        l.push(format!("{h} h"));
    }
    if m > 0 {
        l.push(format!("{m} min"));
    }
    if s > 0 && h == 0 || l.is_empty() {
        l.push(format!("{s} s"));
    }
    l.join(" ")
}
/// "25 min are over", "1 min is over"
fn over(secs: u32) -> String {
    format!("{} {} over", long(secs), if [1, 60, 3600].contains(&secs) { "is" } else { "are" })
}
/// What's left of it: "3:59", "1:02:10"
pub fn left(secs: i64) -> String {
    let s = secs.max(0);
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

/// Finds a length of time in a text, and gives back what's left without it: "tea 4 min" is "tea" and 240 seconds.
pub fn length_in(text: &str) -> Option<(u32, String)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let unit = |w: &str| -> Option<f64> {
        Some(match w.to_lowercase().trim_end_matches(['.', ',']) {
            "s" | "sec" | "secs" | "second" | "seconds" => 1.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 60.0,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3600.0,
            _ => return None,
        })
    };
    let count = |w: &str| -> Option<f64> {
        match w.to_lowercase().as_str() {
            "a" | "an" | "one" => Some(1.0),
            "two" => Some(2.0),
            "three" => Some(3.0),
            "five" => Some(5.0),
            "ten" => Some(10.0),
            "half" => Some(0.5),
            w => w.replace(',', ".").parse().ok().filter(|n| *n >= 0.0),
        }
    };
    let (mut secs, mut used) = (0.0, vec![false; words.len()]);
    let mut i = 0;
    while i < words.len() {
        let w = words[i];
        // "4min", "1h30", "90s"
        let split =
            w.find(|c: char| c.is_alphabetic()).filter(|n| *n > 0 && w[..*n].chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | ',')));
        if let Some(at) = split {
            let tail = &w[at..];
            let letters = tail.find(|c: char| c.is_ascii_digit()).unwrap_or(tail.len());
            if let (Some(n), Some(u)) = (count(&w[..at]), unit(&tail[..letters])) {
                let more = tail[letters..].trim_end_matches(|c: char| c.is_alphabetic());
                let more = if more.is_empty() { Some(0.0) } else { more.parse::<f64>().ok() };
                if let Some(m) = more {
                    secs += n * u + m * u / 60.0;
                    used[i] = true;
                    i += 1;
                    continue;
                }
            }
        }
        if let Some(n) = count(w)
            && let Some(next) = words.get(i + 1)
        {
            // "half an hour"
            let (skip, u) = if ["an", "a"].contains(&next.to_lowercase().as_str()) {
                (2, words.get(i + 2).and_then(|w| unit(w)))
            } else {
                (1, unit(next))
            };
            if let Some(u) = u {
                secs += n * u;
                for k in i..=i + skip {
                    used[k] = true;
                }
                i += skip + 1;
                continue;
            }
        }
        i += 1;
    }
    if !(1.0..=86_400.0 * 2.0).contains(&secs) {
        return None;
    }
    let mut rest: Vec<&str> = words.iter().zip(&used).filter(|(_, u)| !**u).map(|(w, _)| *w).collect();
    // "in 4 min" and "tea for 4 min" lose their little word, and "1 h and 20 min" its "and".
    for i in (0..words.len()).filter(|i| !used[*i]) {
        let w = words[i].to_lowercase();
        let beside = used.get(i + 1) == Some(&true);
        if beside
            && (["in", "for", "of"].contains(&w.as_str()) || w == "and" && i > 0 && used[i - 1])
            && let Some(k) = rest.iter().position(|r| *r == words[i])
        {
            rest.remove(k);
        }
    }
    Some((secs.round() as u32, rest.join(" ")))
}

impl App {
    pub fn alarm_add(&mut self, title: &str, at: i64, secs: u32, note: &str) -> u64 {
        let n = self.s.alarms.iter().map(|a| a.n).max().unwrap_or(0) + 1;
        self.s.alarms.push(Alarm { title: title.trim().into(), at, secs, n, note: note.into() });
        self.s.alarms.sort_by_key(|a| a.at);
        self.s.dirty = true;
        self.s.add("alarms");
        self.ui.moving = true;
        self.alarms_changed();
        n
    }
    /// A timer that starts now.
    pub fn timer_for(&mut self, title: &str, secs: u32) -> u64 {
        self.alarm_add(title, self.now + secs as i64, secs, "")
    }
    pub fn alarm_remove(&mut self, n: u64) {
        self.s.alarms.retain(|a| a.n != n);
        self.s.dirty = true;
        self.ui.moving = true;
        self.alarms_changed();
    }
    fn alarms_changed(&mut self) {
        self.panes_stale();
        if self.views.is_empty() {
            self.renew_info();
        }
    }
    /// Rings what's due. Runs with every picture, and every two seconds while the window is out of sight.
    pub fn tend_alarms(&mut self) {
        while let Some(a) = self.s.alarms.first().filter(|a| a.at <= self.now).cloned() {
            self.s.alarms.remove(0);
            self.s.dirty = true;
            self.ring_alarm(a);
            self.alarms_changed();
        }
        if let Some(a) = self.s.alarms.first() {
            let t = self.t + (a.at - self.now) as f64 + 0.05;
            self.ui.wake_at(t);
        }
    }
    fn ring_alarm(&mut self, a: Alarm) {
        let late = self.now - a.at > 90;
        let name = if a.title.is_empty() { if a.secs > 0 { over(a.secs) } else { "It's time".into() } } else { capital(&a.title) };
        let about = if late {
            format!(
                "That was {}, while the app wasn't running.",
                if days_between(a.at, self.now) == 0 {
                    format!("at {}", clock(a.at))
                } else {
                    format!("{} at {}", time_ago(a.at, self.now), clock(a.at))
                }
            )
        } else if a.secs > 0 && !a.title.is_empty() {
            format!("Your {}.", over(a.secs))
        } else if a.secs > 0 {
            "The timer you set.".into()
        } else {
            format!("It's {}.", clock(a.at))
        };
        self.audio.held = false;
        if !late {
            self.ring_out(Sound::Trophy);
        }
        let mut act_ = Act::None;
        if !a.note.is_empty() && self.v.has(&a.note) {
            let p = a.note.clone();
            act_ = act(move |a| {
                a.show_main();
                a.open_note(&p, None)
            });
        }
        if !self.in_front {
            self.os.flash();
        }
        let again = a.clone();
        let more = act(move |x: &mut App| {
            x.alarm_add(&again.title, x.now + 300, 300, &again.note);
        });
        self.say_out("bell-ring", &name, &about, vec![("5 more minutes".into(), more)], act_, 45.0);
    }
    /// What runs or comes next, for the bar at the top and the small windows: its name, what's left, and how much of it.
    pub fn next_alarm(&self) -> Option<(&Alarm, i64, f32)> {
        let a = self.s.alarms.iter().find(|a| a.secs > 0).or(self.s.alarms.first())?;
        let left = a.at - self.now;
        Some((a, left, if a.secs > 0 { (left as f32 / a.secs as f32).within(0.0, 1.0) } else { 1.0 }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn l(t: &str) -> Option<(u32, String)> {
        length_in(t)
    }
    #[test]
    fn lengths() {
        for (t, secs, rest) in [
            ("tea 4 min", 240, "tea"),
            ("4 min tea", 240, "tea"),
            ("10min", 600, ""),
            ("1h30", 5400, ""),
            ("1 h 30 min pasta", 5400, "pasta"),
            ("tea in 4 minutes", 240, "tea"),
            ("half an hour", 1800, ""),
            ("an hour nap", 3600, "nap"),
            ("90s", 90, ""),
            ("wash for 1.5 h", 5400, "wash"),
            ("2 hours and 5 minutes", 7500, ""),
            ("render check in 20 min", 1200, "render check"),
        ] {
            assert_eq!(l(t), Some((secs, rest.into())), "{t}");
        }
        for t in ["tea", "4", "a4", "3 cm", "min", "in 3 days", "", "0 min", "5 people"] {
            assert_eq!(l(t), None, "{t}");
        }
    }
    #[test]
    fn said() {
        assert_eq!(
            (long(240), long(5400), long(45), long(3661), long(95)),
            ("4 min".into(), "1 h 30 min".into(), "45 s".into(), "1 h 1 min".into(), "1 min 35 s".into())
        );
        assert_eq!((left(239), left(3600), left(-4)), ("3:59".into(), "1:00:00".into(), "0:00".into()));
    }
}
