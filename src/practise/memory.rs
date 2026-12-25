//! What you still know, and when to ask again. It follows the open FSRS method: every card has how
//! long you'll remember it (`s`, in days) and how hard it is for you (`d`, 1 to 10).
use crate::base::DAY;
use crate::base::Within;
use serde::{Deserialize, Serialize};

/// The numbers that FSRS 4.5 starts with, before it knows anything about you.
const W: [f32; 17] =
    [0.4872, 1.4003, 3.7145, 13.8206, 5.1618, 1.2298, 0.8975, 0.031, 1.6474, 0.1367, 1.0461, 2.1072, 0.0793, 0.3246, 1.587, 0.2272, 2.8755];
const BEND: f32 = 19.0 / 81.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grade {
    Again,
    Hard,
    Good,
    Easy,
}
pub const GRADES: [Grade; 4] = [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy];

/// What the app remembers about one card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trace {
    pub s: f32,
    pub d: f32,
    /// The first and the last time you saw it, and when it comes back.
    pub first: i64,
    pub last: i64,
    pub due: i64,
    pub seen: u16,
    pub missed: u16,
    /// How often in a row you knew it.
    pub run: u16,
}
impl Trace {
    /// How likely it is that you still know it: 1 right after you saw it, 0.9 when it's due.
    pub fn knows(&self, now: i64) -> f32 {
        if self.seen == 0 {
            return 0.0;
        }
        let days = (now - self.last).max(0) as f32 / DAY as f32;
        // Something you've just missed isn't known, however short ago it was.
        let base = if self.run == 0 { 0.55 } else { 1.0 };
        base * (1.0 + BEND * days / self.s.max(0.01)).powf(-0.5)
    }
    /// You keep getting it wrong.
    pub fn weak(&self) -> bool {
        self.seen > 0 && (self.run == 0 || self.missed >= 2 && self.run < 3 || self.d >= 8.0 && self.run < 3)
    }
    /// How it is after you've answered. `until`: the last day it's of use to see it again.
    pub fn after(&self, g: Grade, now: i64, until: Option<i64>) -> Trace {
        let n = g as usize as f32 + 1.0;
        let mut t = *self;
        if self.seen == 0 {
            t.s = W[g as usize];
            t.d = W[4] - (n - 3.0) * W[5];
            t.first = now;
        } else {
            let r = (1.0 + BEND * (now - self.last).max(0) as f32 / DAY as f32 / self.s.max(0.01)).powf(-0.5);
            t.d = W[7] * W[4] + (1.0 - W[7]) * (self.d - W[6] * (n - 3.0));
            t.s = if g == Grade::Again {
                (W[11] * self.d.max(1.0).powf(-W[12]) * ((self.s + 1.0).powf(W[13]) - 1.0) * (W[14] * (1.0 - r)).exp()).min(self.s)
            } else {
                let more = W[8].exp() * (11.0 - self.d) * self.s.max(0.1).powf(-W[9]) * ((W[10] * (1.0 - r)).exp() - 1.0);
                self.s * (1.0 + more * if g == Grade::Hard { W[15] } else { 1.0 } * if g == Grade::Easy { W[16] } else { 1.0 })
            };
        }
        t.d = t.d.within(1.0, 10.0);
        t.s = t.s.within(0.1, 3650.0);
        t.last = now;
        t.seen = t.seen.saturating_add(1);
        if g == Grade::Again {
            t.missed = t.missed.saturating_add(1);
            t.run = 0;
            t.due = now;
        } else {
            t.run = t.run.saturating_add(1);
            let days = t.s.round().max(1.0) as i64;
            t.due = now + days * DAY;
            // Before an exam everything comes by once more.
            if let Some(u) = until
                && t.due > u
                && u > now + DAY
            {
                t.due = u;
            }
        }
        t
    }
}
/// How long it takes until something is asked again, in words.
pub fn wait_said(t: &Trace, now: i64) -> String {
    let days = crate::base::days_between(now, t.due);
    match days {
        ..=0 => "in this round".into(),
        1 => "tomorrow".into(),
        2..=13 => format!("in {days} days"),
        14..=59 => format!("in {} weeks", (days as f32 / 7.0).round()),
        _ => format!("in {} months", (days as f32 / 30.4).round()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_you_know_lasts_longer_each_time() {
        let now = 20_000 * DAY;
        let mut t = Trace::default();
        assert_eq!(t.knows(now), 0.0);
        let mut last = 0;
        let mut at = now;
        for _ in 0..6 {
            t = t.after(Grade::Good, at, None);
            let days = crate::base::days_between(at, t.due);
            assert!(days > last, "{days} after {last}");
            assert!((t.knows(t.last + (t.s * DAY as f32) as i64) - 0.9).abs() < 0.01);
            last = days;
            at = t.due;
        }
        assert!(last > 60, "{last}");
        let gone = t.after(Grade::Again, at, None);
        assert!(gone.s < t.s / 3.0 && gone.weak() && gone.due == at && gone.knows(at) < 0.6);
    }
    #[test]
    fn better_answers_come_back_later() {
        let now = 20_000 * DAY;
        for t in [Trace::default(), Trace::default().after(Grade::Good, now - 5 * DAY, None)] {
            let d = GRADES.map(|g| t.after(g, now, None).due);
            assert!(d[0] < d[1] && d[1] < d[2] && d[2] < d[3], "{d:?}");
        }
        // The exam is in ten days: nothing comes after it.
        let t = Trace::default().after(Grade::Easy, now, Some(now + 9 * DAY));
        assert_eq!(t.due, now + 9 * DAY);
        assert_eq!(wait_said(&t, now), "in 9 days");
    }
}
