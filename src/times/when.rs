//! Reads years and dates the way people write them: "1919", "c. 1890", "1919-33", "the 1920s", "19th century", "300 BC", "12 March 1919",
//! "1960 to now".
use crate::base::MONTHS;

/// A moment or a stretch of time, counted in years: the first of July 1919 is 1919.5. Years before the count are negative.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct When {
    pub from: f64,
    /// Where it ends, if it lasted.
    pub to: Option<f64>,
    /// It's known to the month or the day.
    pub fine: bool,
}
impl When {
    pub fn middle(&self) -> f64 {
        self.to.map_or(self.from, |to| (self.from + to) / 2.0)
    }
}
/// One time: where it begins, where it ends if it's longer than a year, whether it's known to the day, and how much of the text it took.
struct One {
    from: f64,
    to: Option<f64>,
    fine: bool,
    took: usize,
    /// Its digits, for "1919-33".
    digits: usize,
}
const BEFORE: [&str; 21] = [
    "c.", "ca.", "circa ", "around ", "about ", "approx. ", "from ", "since ", "in ", "on ", "the ", "year ", "early ", "mid-", "mid ",
    "late ", "after ", "before ", "between ", "~", "founded ",
];

fn number(s: &str) -> Option<(i64, usize)> {
    let n = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if n == 0 || n > 7 {
        return None;
    }
    Some((s[..n].parse().ok()?, n))
}
/// A month by its name or its first three letters.
fn month(s: &str) -> Option<(u32, usize)> {
    let n = s.chars().take_while(|c| c.is_alphabetic()).map(char::len_utf8).sum::<usize>();
    let w = &s[..n];
    if n < 3 {
        return None;
    }
    let i = MONTHS
        .iter()
        .position(|m| m.eq_ignore_ascii_case(w) || (n <= 4 && m.to_lowercase().starts_with(&w.trim_end_matches('t').to_lowercase())))?;
    Some((i as u32 + 1, n + s[n..].starts_with('.') as usize))
}
fn day(y: i64, m: u32, d: i64) -> f64 {
    y as f64 + (m as f64 - 1.0) / 12.0 + (d as f64 - 1.0) / 372.0
}
/// Whether the text goes on with an era before our count.
fn before_count(s: &str) -> Option<usize> {
    let t = s.trim_start();
    let gap = s.len() - t.len();
    ["b.c.e.", "bce", "b.c.", "bc"]
        .iter()
        .find(|x| {
            t.len() >= x.len()
                && t.is_char_boundary(x.len())
                && t[..x.len()].eq_ignore_ascii_case(x)
                && !t[x.len()..].starts_with(|c: char| c.is_alphanumeric())
        })
        .map(|x| gap + x.len())
}
fn one(s: &str, any: bool) -> Option<One> {
    let mut at = 0;
    loop {
        let rest = &s[at..];
        let gap = rest.len() - rest.trim_start().len();
        let rest = rest.trim_start();
        let Some(w) =
            BEFORE.iter().find(|w| rest.len() >= w.len() && rest.is_char_boundary(w.len()) && rest[..w.len()].eq_ignore_ascii_case(w))
        else {
            at += gap;
            break;
        };
        at += gap + w.len();
    }
    let rest = &s[at..];
    // March 1919
    if let Some((m, n)) = month(rest) {
        let t = &rest[n..];
        let gap = t.len() - t.trim_start().len();
        let (a, k) = number(t.trim_start())?;
        // March 12, 1919
        let tail = &t[gap + k..];
        if a <= 31 && tail.starts_with(',') {
            let g = 1 + tail[1..].len() - tail[1..].trim_start().len();
            let (y, k2) = number(&tail[g..])?;
            return Some(One { from: day(y, m, a), to: None, fine: true, took: at + n + gap + k + g + k2, digits: 0 });
        }
        return (k >= 3).then(|| One { from: day(a, m, 1), to: None, fine: true, took: at + n + gap + k, digits: 0 });
    }
    let minus = any && rest.starts_with(['-', '−']);
    let skip = if minus { rest.chars().next()?.len_utf8() } else { 0 };
    let (n, k) = number(&rest[skip..])?;
    let k = k + skip;
    let tail = &rest[k..];
    // 1919-03-12
    if k == 4
        && let Some((m, d)) = tail
            .strip_prefix('-')
            .and_then(|t| Some((t.get(..2)?.parse::<u32>().ok()?, t.get(2..5)?.strip_prefix('-')?.parse::<i64>().ok()?)))
        && (1..=12).contains(&m)
    {
        return Some(One { from: day(n, m, d), to: None, fine: true, took: at + k + 6, digits: 0 });
    }
    // 12.3.1919
    if n <= 31
        && k <= 2
        && let Some(sep) = tail.chars().next().filter(|c| "./".contains(*c))
        && let Some((m, k2)) = number(&tail[1..])
        && (1..=12).contains(&m)
        && let Some((y, k3)) = tail[1 + k2..].strip_prefix(sep).and_then(number)
        && k3 == 4
    {
        return Some(One { from: day(y, m as u32, n), to: None, fine: true, took: at + k + 1 + k2 + 1 + k3, digits: 0 });
    }
    // 12 March 1919, 12th of March 1919
    if n <= 31 && k <= 2 {
        let t = tail.trim_start_matches(|c: char| "stndrh.".contains(c)).trim_start();
        let t = t.strip_prefix("of ").unwrap_or(t);
        if let Some((m, k2)) = month(t) {
            let t2 = t[k2..].trim_start();
            if let Some((y, k3)) = number(t2).filter(|y| y.1 >= 3) {
                return Some(One { from: day(y, m, n), to: None, fine: true, took: s.len() - t2.len() + k3, digits: 0 });
            }
        }
        // 19th century
        let t = tail.trim_start_matches(|c: char| "stndrh".contains(c)).trim_start();
        if t.get(..7).is_some_and(|x| x.eq_ignore_ascii_case("century")) || t.get(..9).is_some_and(|x| x.eq_ignore_ascii_case("centuries"))
        {
            let long = if t[..7].eq_ignore_ascii_case("century") { 7 } else { 9 };
            let took = s.len() - t.len() + long;
            return Some(match before_count(&s[took..]) {
                Some(b) => One { from: -(n as f64) * 100.0, to: Some(-(n as f64 - 1.0) * 100.0), fine: false, took: took + b, digits: 0 },
                None => One { from: (n as f64 - 1.0) * 100.0, to: Some(n as f64 * 100.0 - 0.01), fine: false, took, digits: 0 },
            });
        }
    }
    if tail.starts_with(|c: char| c.is_alphabetic()) {
        // 1920s
        let s_ = tail.starts_with('s') && !tail[1..].starts_with(|c: char| c.is_alphanumeric());
        if s_ && n % 10 == 0 && (any || k == 4) {
            return Some(One {
                from: n as f64,
                to: Some(n as f64 + if n % 100 == 0 && k == 4 && n != 2000 { 99.98 } else { 9.99 }),
                fine: false,
                took: at + k + 1,
                digits: 0,
            });
        }
        if before_count(tail).is_none() {
            return None;
        }
    }
    if let Some(b) = before_count(tail) {
        return Some(One { from: -(n as f64), to: None, fine: false, took: at + k + b, digits: k });
    }
    // Loose numbers in a text are only years when they look like some.
    if !any && !(100..=2199).contains(&n) {
        return None;
    }
    Some(One { from: if minus { -(n as f64) } else { n as f64 }, to: None, fine: false, took: at + k, digits: k - skip })
}
/// Reads a time at the beginning of a text, and says how many letters of it that took. any: every number is a year, for a field that asks
/// for one. now: this year.
pub fn when_at(s: &str, any: bool, now: f64) -> Option<(When, usize)> {
    let a = one(s, any)?;
    let rest = &s[a.took..];
    let t = rest.trim_start();
    let gap = rest.len() - t.len();
    let joined = ["to ", "until ", "till ", "and ", "–", "—", "-", "−"]
        .iter()
        .find(|x| t.starts_with(**x))
        .filter(|x| **x != "and " || s.to_lowercase().trim_start().starts_with("between"));
    if let Some(j) = joined {
        let u = &t[j.len()..];
        let g2 = u.len() - u.trim_start().len();
        let u = u.trim_start();
        let took = a.took + gap + j.len() + g2;
        if let Some(w) = ["now", "today", "present", "the present"]
            .iter()
            .find(|w| u.len() >= w.len() && u.is_char_boundary(w.len()) && u[..w.len()].eq_ignore_ascii_case(w))
        {
            return Some((When { from: a.from, to: Some(now), fine: a.fine }, took + w.len()));
        }
        // 1919-33. After a dash with spaces it could be anything, so there it has to be a whole year.
        if a.digits == 4
            && let Some((n, k)) = number(u).filter(|n| n.1 == 2 && g2 == 0 && gap == 0)
            && !u[k..].starts_with(|c: char| c.is_alphanumeric() || c == '-')
        {
            let to = (a.from / 100.0).floor() * 100.0 + n as f64;
            if to > a.from {
                return Some((When { from: a.from, to: Some(to), fine: false }, took + k));
            }
        }
        // 1970s-80s
        if let (Some(_), Some((n, 2))) = (a.to, number(u))
            && u[2..].starts_with('s')
        {
            let to = (a.from / 100.0).floor() * 100.0 + n as f64 + 9.99;
            if to > a.from {
                return Some((When { from: a.from, to: Some(to), fine: false }, took + 3));
            }
        }
        if let Some(b) = one(u, any).filter(|b| b.to.unwrap_or(b.from) > a.from || (b.from < 0.0 && a.from > 0.0)) {
            // 500-300 BC: the first one is meant like that as well.
            let from = if b.from < 0.0 && a.from > 0.0 { -a.from } else { a.from };
            if b.to.unwrap_or(b.from) > from {
                return Some((When { from, to: Some(b.to.unwrap_or(b.from)), fine: a.fine || b.fine }, took + b.took));
            }
        }
    }
    let since = s.trim_start().get(..6).is_some_and(|x| x.eq_ignore_ascii_case("since "));
    Some((When { from: a.from, to: if since { Some(now) } else { a.to }, fine: a.fine }, a.took))
}
/// The time a field gives, wherever in it the number stands: "Third Age 412".
pub fn when_in(s: &str, now: f64) -> Option<When> {
    let mut at = 0;
    loop {
        if let Some((w, _)) = when_at(&s[at..], true, now) {
            return Some(w);
        }
        // On to the next word or number.
        let skip = s[at..].char_indices().find(|(i, c)| *i > 0 && (c.is_ascii_digit() || *c == '-' || *c == '−')).map(|x| x.0)?;
        at += skip;
    }
}
/// The last year in a text, such as the one after a name and a title.
pub fn last_year(s: &str, now: f64) -> Option<(When, usize)> {
    let mut found = None;
    let mut at = 0;
    while at < s.len() {
        let start = (at == 0 || s[..at].ends_with(|c: char| !c.is_alphanumeric())) && !s[at..].starts_with(char::is_whitespace);
        if start && let Some((w, took)) = when_at(&s[at..], false, now) {
            found = Some((w, at));
            at += took.max(1);
            while !s.is_char_boundary(at) {
                at += 1;
            }
            continue;
        }
        at += s[at..].chars().next().map_or(1, char::len_utf8);
    }
    found
}
/// A year in words. bc: years before the count are written "300 BC", else "−300".
pub fn year(y: f64, bc: bool) -> String {
    let n = y.floor() as i64;
    if n >= 0 {
        n.to_string()
    } else if bc {
        format!("{} BC", -n)
    } else {
        format!("−{}", -n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn said(s: &str) -> String {
        match when_at(s, false, 2027.0) {
            None => "-".into(),
            Some((w, n)) => format!("{:.2}{} |{}", w.from, w.to.map_or(String::new(), |t| format!("..{t:.2}")), &s[n..]),
        }
    }
    #[test]
    fn years_as_people_write_them() {
        for (t, want) in [
            ("1919: The Bauhaus opens", "1919.00 |: The Bauhaus opens"),
            ("c. 1890 poster", "1890.00 | poster"),
            ("1919-33 Bauhaus", "1919.00..1933.00 | Bauhaus"),
            ("1919–1933 Bauhaus", "1919.00..1933.00 | Bauhaus"),
            ("1860-1920 — UK", "1860.00..1920.00 | — UK"),
            ("from 1917 to 1931", "1917.00..1931.00 |"),
            ("the 1920s", "1920.00..1929.99 |"),
            ("1800s", "1800.00..1899.98 |"),
            ("19th century", "1800.00..1899.99 |"),
            ("1970s-80s, punk", "1970.00..1989.99 |, punk"),
            ("80s", "-"),
            ("5th century BC", "-500.00..-400.00 |"),
            ("300 BC", "-300.00 |"),
            ("500-300 BC", "-500.00..-300.00 |"),
            ("1960 to now", "1960.00..2027.00 |"),
            ("since 1984", "1984.00..2027.00 |"),
            ("12 March 1919: x", "1919.20 |: x"),
            ("March 1919", "1919.17 |"),
            ("1919-07-01 x", "1919.50 | x"),
            ("1.7.1919 x", "1919.50 | x"),
            ("1984 - Macintosh", "1984.00 | - Macintosh"),
            ("between 1890 and 1910", "1890.00..1910.00 |"),
            ("30 minutes", "-"),
            ("3 cards", "-"),
            ("1000 words", "1000.00 | words"),
            ("Bauhaus 1919", "-"),
            ("1984th", "-"),
        ] {
            assert_eq!(said(t), want, "{t}");
        }
    }
    #[test]
    fn a_field_with_any_calendar() {
        for (t, want) in [
            ("212", 212.0),
            ("Year 7", 7.0),
            ("Third Age 412", 412.0),
            ("-300", -300.0),
            ("12", 12.0),
            ("in the year 90 of the harbour", 90.0),
        ] {
            assert_eq!(when_in(t, 2027.0).map(|w| w.from), Some(want), "{t}");
        }
        assert_eq!(when_in("212-215", 0.0).unwrap().to, Some(215.0));
        assert_eq!(when_in("long ago", 0.0), None);
    }
    #[test]
    fn the_year_after_a_title() {
        let l = "Walter Crane, Season ticket for the Arts and Crafts Exhibition, New Gallery, 1890";
        let (w, at) = last_year(l, 2027.0).unwrap();
        assert_eq!((w.from, &l[at..]), (1890.0, "1890"));
        assert_eq!(last_year("Furniture by Morris & Co, company founded 1861", 0.0).unwrap().0.from, 1861.0);
        assert_eq!(last_year("Chair No. 14", 0.0), None);
    }
}
