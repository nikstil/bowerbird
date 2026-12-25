//! Reads one line such as "Art History every Monday 9-10:45 @ 2.14" or "gym 18:00 1h".
use regex_lite::Regex;
use std::sync::LazyLock;

/// What a line says. Times are minutes since midnight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Said {
    pub title: String,
    pub from: Option<i32>,
    pub long: Option<i32>,
    /// Sunday is 0.
    pub days: Vec<usize>,
    /// It comes back every week.
    pub every: bool,
    pub place: String,
}

const DAYS: &str = r"sundays?|mondays?|tuesdays?|wednesdays?|thursdays?|fridays?|saturdays?|tues?|thurs?|mon|wed|thu|fri|sat|sun";
static PLACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:@\s*|\bin room\s+|\broom\s+)(\S+)").unwrap());
static RANGE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\bfrom\s+|\bat\s+)?\b(\d{1,2})(?:[:.](\d{2}))?\s*(am|pm)?\s*(?:-|–|—|\bto\b|\buntil\b|\btill\b)\s*(\d{1,2})(?:[:.](\d{2}))?\s*(am|pm)?\b").unwrap()
});
static CLOCK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:(?:\bfrom\s+|\bat\s+)?\b(\d{1,2})[:.](\d{2})\s*(am|pm)?\b|(?:\bfrom\s+|\bat\s+)?\b(\d{1,2})\s*(am|pm)\b|\b(?:from|at)\s+(\d{1,2})\b)").unwrap()
});
static HOURS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(?:\bfor\s+)?\b(\d+(?:[.,]\d+)?)\s*(?:hours?|hrs?|h)(?:\s*(?:and\s+)?(\d{1,2})\s*(?:minutes?|mins?|m)?)?\b").unwrap()
});
static MINUTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:\bfor\s+)?\b(\d{1,3})\s*(?:minutes?|mins?|m)\b").unwrap());
static HALF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:\bfor\s+)?\bhalf an hour\b").unwrap());
static WEEK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"(?i)\b(?:(every|each|on)\s+)?({DAYS})\b((?:\s*(?:,|/|\+|&|\band\b)\s*(?:{DAYS})\b)*)")).unwrap()
});
static DAILY: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(?:every|each) (day|weekday|weekend)\b|\b(weekdays|weekends|daily)\b").unwrap());
/// Numbers after these aren't times.
const PARTS: [&str; 16] = [
    "chapter",
    "chapters",
    "ch",
    "page",
    "pages",
    "p",
    "pp",
    "slide",
    "slides",
    "part",
    "parts",
    "exercise",
    "exercises",
    "week",
    "weeks",
    "level",
];

fn minutes(h: &str, m: Option<&str>, half: Option<&str>) -> Option<i32> {
    let (mut h, m) = (h.parse::<i32>().ok()?, m.map_or(0, |m| m.parse().unwrap_or(99)));
    match half.map(str::to_lowercase).as_deref() {
        Some(p) => {
            if h > 12 {
                return None;
            }
            h = h % 12 + if p == "pm" { 12 } else { 0 };
        }
        None => {}
    }
    (h <= 24 && m < 60 && h * 60 + m <= 1440).then_some(h * 60 + m)
}
fn day_of(name: &str) -> Option<usize> {
    crate::base::WEEKDAYS.iter().position(|d| name.len() >= 3 && d[..3].eq_ignore_ascii_case(&name[..3]))
}

pub fn read(text: &str) -> Said {
    let mut s = Said::default();
    let mut t = format!(" {} ", text.trim());
    // Takes a piece out of the text, so the rest becomes the title.
    fn cut(t: &mut String, from: usize, to: usize) {
        t.replace_range(from..to, " ");
    }
    if let Some(c) = PLACE.captures(&t) {
        let (all, what) = (c.get(0).unwrap().range(), c[1].trim_end_matches([',', ';']).to_string());
        s.place = what;
        cut(&mut t, all.start, all.end);
    }
    // From one time to another.
    let range = RANGE.captures_iter(&t).find_map(|c| {
        let all = c.get(0).unwrap().range();
        let before = t[..all.start].split_whitespace().last().unwrap_or("").trim_end_matches('.').to_lowercase();
        let bare = c.get(2).is_none() && c.get(5).is_none() && c.get(3).is_none() && c.get(6).is_none();
        if bare && PARTS.contains(&before.as_str()) {
            return None;
        }
        let late = c.get(6).map(|x| x.as_str());
        let mut from = minutes(&c[1], c.get(2).map(|x| x.as_str()), c.get(3).map(|x| x.as_str()))?;
        let mut to = minutes(&c[4], c.get(5).map(|x| x.as_str()), late)?;
        // "2-4pm" begins in the afternoon as well.
        if c.get(3).is_none() && late.is_some_and(|l| l.eq_ignore_ascii_case("pm")) && from < 720 && from + 720 < to {
            from += 720;
        }
        // "11-1" ends after noon.
        if to <= from && to < 720 {
            to += 720;
        }
        (to > from).then_some((all.start, all.end, from, to))
    });
    if let Some((a, b, from, to)) = range {
        s.from = Some(from);
        s.long = Some(to - from);
        cut(&mut t, a, b);
    }
    if s.long.is_none() {
        let long = HOURS.captures(&t).map(|c| {
            (
                c.get(0).unwrap().range(),
                (c[1].replace(',', ".").parse::<f32>().unwrap_or(0.0) * 60.0).round() as i32
                    + c.get(2).map_or(0, |m| m.as_str().parse().unwrap_or(0)),
            )
        });
        let long = long
            .or_else(|| MINUTES.captures(&t).map(|c| (c.get(0).unwrap().range(), c[1].parse().unwrap_or(0))))
            .or_else(|| HALF.find(&t).map(|m| (m.range(), 30)));
        if let Some((all, n)) = long.filter(|l| (5..=960).contains(&l.1)) {
            s.long = Some(n);
            cut(&mut t, all.start, all.end);
        }
    }
    if s.from.is_none()
        && let Some(c) = CLOCK.captures(&t)
    {
        let g = |i: usize| c.get(i).map(|x| x.as_str());
        let from = match (g(1), g(4), g(6)) {
            (Some(h), ..) => minutes(h, g(2), g(3)),
            (_, Some(h), _) => minutes(h, None, g(5)),
            (.., Some(h)) => minutes(h, None, None),
            _ => None,
        };
        if let Some(from) = from {
            s.from = Some(from);
            let all = c.get(0).unwrap().range();
            cut(&mut t, all.start, all.end);
        }
    }
    if let Some(c) = DAILY.captures(&t) {
        let which = c.get(1).or(c.get(2)).unwrap().as_str().to_lowercase();
        s.days = match which.trim_end_matches('s') {
            "weekday" => (1..6).collect(),
            "weekend" => vec![0, 6],
            _ => (0..7).collect(),
        };
        s.every = true;
        let all = c.get(0).unwrap().range();
        cut(&mut t, all.start, all.end);
    } else {
        let found = WEEK.captures_iter(&t).find_map(|c| {
            let name = &c[2];
            let lead = c.get(1).map(|x| x.as_str().to_lowercase());
            // "sun" and "wed" are words too: they only count with a time or something before them.
            if name.len() < 6 && lead.is_none() && s.from.is_none() {
                return None;
            }
            let mut days = vec![day_of(name)?];
            for w in c[3].split(|x: char| !x.is_ascii_alphabetic()) {
                if let Some(d) = day_of(w).filter(|d| !days.contains(d)) {
                    days.push(d);
                }
            }
            let many = days.len() > 1 || name.to_lowercase().ends_with("days");
            let all = c.get(0).unwrap().range();
            Some((all.start, all.end, days, many || lead.is_some_and(|l| l != "on")))
        });
        if let Some((a, b, days, every)) = found {
            s.days = days;
            s.every = every;
            cut(&mut t, a, b);
        }
    }
    s.title =
        t.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(|c: char| ",;-–—:@".contains(c) || c.is_whitespace()).to_string();
    s
}

/// "45 min", "1 h", "1 h 30"
pub fn length(m: i32) -> String {
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m:02}"),
    }
}
/// Minutes since midnight as a time.
pub fn time(m: i32) -> String {
    format!("{:02}:{:02}", (m / 60) % 24, m % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_lecture() {
        let s = read("Art History every Monday 9-10:45 @ 2.14");
        assert_eq!(
            (s.title.as_str(), s.from, s.long, s.days.as_slice(), s.every, s.place.as_str()),
            ("Art History", Some(540), Some(105), &[1][..], true, "2.14")
        );
        let s = read("mon and wed 14:00-15:30 Typography in room B12");
        assert_eq!(
            (s.title.as_str(), s.from, s.long, s.days.as_slice(), s.every, s.place.as_str()),
            ("Typography", Some(840), Some(90), &[1, 3][..], true, "B12")
        );
        let s = read("Life drawing Tuesdays 2-4pm");
        assert_eq!((s.title.as_str(), s.from, s.long, s.days.as_slice(), s.every), ("Life drawing", Some(840), Some(120), &[2][..], true));
    }
    #[test]
    fn reads_something_of_your_own() {
        let s = read("gym 18:00 1h");
        assert_eq!((s.title.as_str(), s.from, s.long, s.every), ("gym", Some(1080), Some(60), false));
        let s = read("Lunch with Sam at 12.30 for 45 min");
        assert_eq!((s.title.as_str(), s.from, s.long), ("Lunch with Sam", Some(750), Some(45)));
        let s = read("Call home at 7pm");
        assert_eq!((s.title.as_str(), s.from, s.long), ("Call home", Some(1140), None));
        let s = read("Paint 1.5h");
        assert_eq!((s.title.as_str(), s.from, s.long), ("Paint", None, Some(90)));
        let s = read("Print the poster on friday 10:15");
        assert_eq!((s.title.as_str(), s.from, s.days.as_slice(), s.every), ("Print the poster", Some(615), &[5][..], false));
        assert_eq!(read("work 11-1").long, Some(120));
        assert_eq!(read("stretch every day 7:30 10 min").days.len(), 7);
    }
    #[test]
    fn leaves_other_words_alone() {
        assert_eq!(read("Read chapter 3-5").title, "Read chapter 3-5");
        assert_eq!(read("Draw the sun").title, "Draw the sun");
        assert_eq!(read("Poster in A3").title, "Poster in A3");
        let s = read("Read pages 12-30 45 min");
        assert_eq!((s.title.as_str(), s.from, s.long), ("Read pages 12-30", None, Some(45)));
    }
    #[test]
    fn says_lengths() {
        assert_eq!([length(45), length(60), length(95)], ["45 min", "1 h", "1 h 35"]);
        assert_eq!(time(545), "09:05");
    }
}
