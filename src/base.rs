//! Dates and text: "due 15 Jan", "tomorrow at 5pm", "In 3 days", and notes without their marks.
//! Times are seconds of local time, counted as if there were no time zones, because a due date means your own clock.
use regex_lite::{Captures, Regex};
use std::sync::{
    LazyLock,
    atomic::{AtomicI64, Ordering},
};
use windows::Win32::{
    Foundation::SYSTEMTIME,
    Globalization::*,
    System::SystemInformation::{GetLocalTime, GetSystemTime},
};
use windows::core::PCWSTR;

pub const DAY: i64 = 86400;
pub const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
pub const WEEKDAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];

/// Writes a file and waits until the disk really has it.
pub fn write_through(p: &std::path::Path, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(p)?;
    f.write_all(b)?;
    f.sync_data()
}
/// Writes beside it first and all the way to the disk, so a file is never half there, not even after a power cut.
pub fn put_file(p: &std::path::Path, b: &[u8]) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut new = p.as_os_str().to_os_string();
    new.push(".new");
    write_through(new.as_ref(), b)?;
    std::fs::rename(&new, p)
}
/// The same for what matters most, with a spare beside it: the file as it was before, if that one was whole.
pub fn put_with_spare(p: &std::path::Path, b: &[u8], whole: bool) -> std::io::Result<()> {
    if let Some(d) = p.parent() {
        std::fs::create_dir_all(d)?;
    }
    let new = p.with_extension("new");
    write_through(&new, b)?;
    if whole {
        let _ = std::fs::rename(p, p.with_extension("bak"));
    }
    std::fs::rename(&new, p)
}
/// Whether what's in a file can be read at all.
pub fn is_whole(p: &std::path::Path) -> bool {
    std::fs::read(p).is_ok_and(|b| serde_json::from_slice::<serde::de::IgnoredAny>(&b).is_ok())
}
/// Keeps something in a small file of its own. It's written on the side (see later.rs).
pub fn keep_in<T: serde::Serialize + ?Sized>(p: &std::path::Path, what: &T) -> std::io::Result<()> {
    let (to, b) = (p.to_path_buf(), serde_json::to_vec(what)?);
    crate::later::write(p, move || put_file(&to, &b))
}
/// What was kept in a small file. One that can't be understood is set aside, so it isn't written over.
pub fn kept_in<T: serde::de::DeserializeOwned + Default>(p: &std::path::Path) -> T {
    crate::later::settle(Some(p));
    let Ok(b) = std::fs::read(p) else { return T::default() };
    serde_json::from_slice(&b).unwrap_or_else(|_| {
        let _ = std::fs::rename(p, p.with_extension("damaged"));
        T::default()
    })
}

pub fn re(s: &str) -> Regex {
    Regex::new(s).unwrap()
}
#[macro_export]
macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: std::sync::LazyLock<regex_lite::Regex> = std::sync::LazyLock::new(|| regex_lite::Regex::new($text).unwrap());
    };
}

/// Like `clamp`, but it never panics. When the limits cross, as they do in a window that's too small for something, the lower one wins.
pub trait Within: PartialOrd + Copy {
    #[inline]
    fn within(self, low: Self, high: Self) -> Self {
        let v = if self > high { high } else { self };
        if v < low { low } else { v }
    }
}
impl<T: PartialOrd + Copy> Within for T {}

/* ---------- Dates ---------- */

pub fn days_from(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}
/// Year, month (from 1) and day.
pub fn civil(t: i64) -> (i64, i64, i64) {
    let z = t.div_euclid(DAY) + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + (m <= 2) as i64, m, doy - (153 * mp + 2) / 5 + 1)
}
pub fn weekday(t: i64) -> usize {
    (t.div_euclid(DAY) + 4).rem_euclid(7) as usize
}
pub fn hour(t: i64) -> i64 {
    t.rem_euclid(DAY) / 3600
}
/// A moment as the clock on the wall showed it then. In summer that's an hour more than in winter.
pub fn local(t: i64) -> i64 {
    use windows::Win32::{
        Foundation::{FILETIME, SYSTEMTIME},
        System::Time::*,
    };
    unsafe {
        let n = (t + 11_644_473_600).max(0) as u64 * 10_000_000;
        let f = FILETIME { dwLowDateTime: n as u32, dwHighDateTime: (n >> 32) as u32 };
        let (mut a, mut b) = (SYSTEMTIME::default(), SYSTEMTIME::default());
        if FileTimeToSystemTime(&f, &mut a).is_err() || SystemTimeToTzSpecificLocalTime(None, &a, &mut b).is_err() {
            return t + offset();
        }
        days_from(b.wYear as i64, b.wMonth as i64, b.wDay as i64) * DAY + b.wHour as i64 * 3600 + b.wMinute as i64 * 60 + b.wSecond as i64
    }
}
pub fn days_between(from: i64, to: i64) -> i64 {
    to.div_euclid(DAY) - from.div_euclid(DAY)
}
fn secs(s: SYSTEMTIME) -> i64 {
    days_from(s.wYear as i64, s.wMonth as i64, s.wDay as i64) * DAY + s.wHour as i64 * 3600 + s.wMinute as i64 * 60 + s.wSecond as i64
}
static MOVED: AtomicI64 = AtomicI64::new(0);
/// For tests: pretend it's another time.
pub fn pretend(t: i64) {
    MOVED.store(0, Ordering::Relaxed);
    MOVED.store(t - now(), Ordering::Relaxed);
}
pub fn now() -> i64 {
    secs(unsafe { GetLocalTime() }) + MOVED.load(Ordering::Relaxed)
}
/// What to add to the time of a file to get local time.
pub fn offset() -> i64 {
    let (a, b) = unsafe { (GetLocalTime(), GetSystemTime()) };
    ((secs(a) - secs(b)) as f64 / 900.0).round() as i64 * 900
}
/// The tests can look at the app as somebody with a 12-hour clock sees it.
pub static TWELVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// A time as it's written into notes: "19:00". It's the same whichever way Windows shows the time, so that every computer reads it.
pub fn hours(t: i64) -> String {
    let s = t.rem_euclid(DAY);
    format!("{:02}:{:02}", s / 3600, s / 60 % 60)
}
/// A time on the clock, the way Windows is set to show it. Only to look at: notes get `hours`.
pub fn clock(t: i64) -> String {
    let (y, m, d) = civil(t);
    let s = SYSTEMTIME {
        wYear: y as u16,
        wMonth: m as u16,
        wDay: d as u16,
        wHour: hour(t) as u16,
        wMinute: (t.rem_euclid(3600) / 60) as u16,
        ..Default::default()
    };
    let mut out = [0u16; 40];
    let way = if TWELVE.load(Ordering::Relaxed) { windows::core::w!("en-US") } else { PCWSTR::null() };
    let n = unsafe { GetTimeFormatEx(way, TIME_NOSECONDS, Some(&s), PCWSTR::null(), Some(&mut out)) };
    String::from_utf16_lossy(&out[..(n.max(1) - 1) as usize])
}
/// "Thursday 24 December"
pub fn long_date(t: i64) -> String {
    let (_, m, d) = civil(t);
    format!("{} {d} {}", WEEKDAYS[weekday(t)], MONTHS[m as usize - 1])
}
/// "2026-12-24"
pub fn iso(t: i64) -> String {
    let (y, m, d) = civil(t);
    format!("{y}-{m:02}-{d:02}")
}
/// "2026-12-24 09.05", for the name of a file. It's the same whichever way Windows shows the time, so the names stay in order.
pub fn stamp(t: i64) -> String {
    let s = t.rem_euclid(DAY);
    format!("{} {:02}.{:02}", iso(t), s / 3600, s / 60 % 60)
}
/// Whether that's what this is, and nothing else.
pub fn is_stamp(t: &str) -> bool {
    t.len() == 16 && t.chars().zip("0000-00-00 00.00".chars()).all(|(a, b)| if b == '0' { a.is_ascii_digit() } else { a == b })
}
pub fn time_ago(t: i64, now: i64) -> String {
    let days = days_between(t, now).max(0);
    let say = |n: i64, unit: &str| if n == 1 { format!("last {unit}") } else { format!("{n} {unit}s ago") };
    match days {
        0 => "today".into(),
        1 => "yesterday".into(),
        2..14 => format!("{days} days ago"),
        14..60 => say((days as f64 / 7.0).round() as i64, "week"),
        60..365 => say((days as f64 / 30.0).round() as i64, "month"),
        _ => say((days as f64 / 365.0).round() as i64, "year"),
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Due {
    pub at: i64,
    pub timed: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Late,
    Now,
    Soon,
    Later,
    None,
}

const MONTH: &str = r"(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sep(?:t(?:ember)?)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)";
/// Due dates as you'd write them: "due 15 Jan", "due 3 Jan 2027 22:00", "due 3 Jan 10:00 PM", "due Jan 15", "due 15/1", "due 2027-01-15".
static DUE: LazyLock<[Regex; 4]> = LazyLock::new(|| {
    let start = r"\bdue:?\s+(?:on\s+)?(?:(?:mon|tue|wed|thu|fri|sat|sun)[a-z]*\.?,?\s+)?";
    let (day, month, year, time) = (
        r"(?<d>\d{1,2})(?:st|nd|rd|th)?",
        format!(r"(?<m>{MONTH})\b\.?"),
        r"(?:,?\s+(?<y>\d{4}))?",
        r"(?:,?\s+(?:at\s+)?(?<h>\d{1,2})[:.](?<min>\d{2})(?:\s*(?<half>am|pm)\b)?)?",
    );
    [
        format!(r"(?i){start}{day}\s+(?:of\s+)?{month}{year}{time}"),
        format!(r"(?i){start}{month}\s+{day}\b{year}{time}"),
        format!(r"(?i)(?:{start}|📅\s*)(?<y>\d{{4}})-(?<m>\d{{1,2}})-(?<d>\d{{1,2}})(?:[T\s]+(?<h>\d{{1,2}}):(?<min>\d{{2}}))?"),
        format!(r"(?i){start}(?<d>\d{{1,2}})/(?<m>\d{{1,2}})(?:/(?<y>\d{{4}}))?{time}"),
    ]
    .map(|s| re(&s))
});
fn num(g: &Captures, name: &str) -> Option<i64> {
    g.name(name).and_then(|v| v.as_str().parse().ok())
}
fn month_of(s: &str) -> i64 {
    s.parse()
        .unwrap_or_else(|_| MONTHS.iter().position(|m| s.len() >= 3 && m[..3].eq_ignore_ascii_case(&s[..3])).map_or(0, |i| i as i64 + 1))
}
fn at_time(y: i64, m: i64, d: i64, time: Option<(i64, i64)>) -> i64 {
    days_from(y, m, d) * DAY + time.map_or(DAY - 1, |(h, min)| h * 3600 + min * 60)
}

/// The due date in a line and the line without its date, if the date comes last.
pub fn due_in(text: &str, now: i64) -> Option<(Due, String)> {
    let g = DUE.iter().find_map(|r| r.captures(text))?;
    let all = g.get(0)?;
    let label = if text[all.end()..].chars().count() <= 1 { trim_end(&text[..all.start()]) } else { "" };
    let (d, m) = (num(&g, "d")?, month_of(g.name("m")?.as_str()));
    let half = g.name("half").map(|p| p.as_str().to_lowercase());
    let time = num(&g, "h").map(|h| {
        let h = match &half {
            Some(p) if (1..=12).contains(&h) => h % 12 + if p == "pm" { 12 } else { 0 },
            _ => h,
        };
        (h, num(&g, "min").unwrap_or(0))
    });
    let year = civil(now).0;
    let said = num(&g, "y");
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || time.is_some_and(|(h, m)| h > 23 || m > 59) {
        return None;
    }
    let on = |y: i64| at_time(y, m, d, time);
    let mut at = on(said.unwrap_or(year));
    // Without a year: "15 Jan" written in December is next January, "15 Dec" read in January was last December.
    if said.is_none() {
        if now - at > 183 * DAY {
            at = on(year + 1);
        } else if at - now > 300 * DAY {
            at = on(year - 1);
        }
    }
    (civil(at).2 == d).then(|| (Due { at, timed: time.is_some() }, if label.is_empty() { text.to_string() } else { label.to_string() })) // not 31 February
}
/// The date of a to-do if there's no such day, such as "due 31 February" or "by 25:80".
pub fn wrong_due(text: &str, now: i64) -> Option<String> {
    let g = DUE.iter().find_map(|r| r.captures(text))?;
    if due_in(text, now).is_some() {
        return None;
    }
    let said = g.get(0)?.as_str().trim_matches(|c: char| !c.is_alphanumeric());
    Some(said.to_string())
}
fn trim_end(s: &str) -> &str {
    s.trim_end_matches(|c: char| c.is_whitespace() || ",;:(–—-".contains(c))
}

/// "Tomorrow", "In 5 days" or "2 days late", and how urgent that is.
pub fn countdown(due: Due, now: i64) -> (String, Level) {
    let days = days_between(now, due.at);
    let time = if due.timed { format!(" {}", clock(due.at)) } else { String::new() };
    if due.at < now {
        return (
            match days {
                0 => "Overdue".into(),
                -1 => "1 day late".into(),
                n => format!("{} days late", -n),
            },
            Level::Late,
        );
    }
    match days {
        0 => (format!("Today{time}"), Level::Now),
        1 => (format!("Tomorrow{time}"), Level::Now),
        2..21 => (format!("In {days} days"), if days <= 7 { Level::Soon } else { Level::Later }),
        21..60 => (format!("In {} weeks", (days as f64 / 7.0).round()), Level::Later),
        _ => (format!("In {} months", (days as f64 / 30.0).round()), Level::Later),
    }
}
/// "Due tomorrow, Friday 25 December at 17:00."
pub fn due_line(due: Due, now: i64) -> String {
    let date = format!("{}{}", long_date(due.at), if due.timed { format!(" at {}", clock(due.at)) } else { String::new() });
    match days_between(now, due.at) {
        _ if due.at < now => format!("Due {date}. {}.", countdown(due, now).0),
        0 => format!("Due today, {date}."),
        1 => format!("Due tomorrow, {date}."),
        _ => format!("Due {date}. {}.", countdown(due, now).0),
    }
}
/// "Thu 21 Jan 22:00"
pub fn due_date(due: Due, now: i64) -> String {
    let (y, m, d) = civil(due.at);
    format!(
        "{} {d} {}{}{}",
        &WEEKDAYS[weekday(due.at)][..3],
        &MONTHS[m as usize - 1][..3],
        if days_between(now, due.at) > 300 { format!(" {y}") } else { String::new() },
        if due.timed { format!(", {}", clock(due.at)) } else { String::new() }
    )
}

/// Dates as you'd say them at the end of a to-do: "tomorrow", "by Friday", "next week", "in 3 days", "15 Jan at 22:00", "tonight 8pm".
static SAID: LazyLock<Regex> = LazyLock::new(|| {
    let (day, short, nth, year) = (
        r"(?:sun|mon|tues|wednes|thurs|fri|satur)day",
        r"(?:sun|mon|tues?|wed|thu(?:rs?)?|fri|sat)",
        r"\d{1,2}(?:st|nd|rd|th)?",
        r"(?:,?\s+\d{4})?",
    );
    let month = format!(r"{MONTH}\.?");
    let clear = format!(
        r"today|tonight|tomorrow|(?:this|next)\s+(?:week|month|{day}|{short})|{day}|in\s+(?:an?|one|two|three|\d{{1,3}})\s+(?:day|week|month)s?|{nth}\s+(?:of\s+)?{month}{year}|{month}\s+{nth}{year}|\d{{4}}-\d{{1,2}}-\d{{1,2}}"
    );
    // "sat" and "3/4" only count as a date after a word such as "by", because they can mean something else.
    re(&format!(
        r"(?i)(?:^|[\s,;:(–—-]+)(?:(?:due|by|on|before|for|until)\s+(?<a>{clear}|{short}|\d{{1,2}}/\d{{1,2}}(?:/\d{{4}})?)|(?<b>{clear}))$"
    ))
});
pattern!(
    CLOCK,
    r"(?i)(?:^|[\s,]+)(?:at\s+(?<h>\d{1,2})(?:[:.](?<m>\d{2}))?\s*(?<half>am|pm)?|(?<h2>\d{1,2}):(?<m2>\d{2})\s*(?<half2>am|pm)?|(?<h3>\d{1,2})\s*(?<half3>am|pm))$"
);
pattern!(COUNT, r"^in\s+(\w+)\s+(day|week|month)");
pattern!(NAMED, r"^(?:(this|next)\s+)?([a-z]{3})[a-z]*$");

pub struct Said {
    pub due: Due,
    pub label: String,
    pub text: String,
}
/// A to-do's text with this date at its end, unless it says another one itself. "Call mum at 5pm" keeps its time.
pub fn said_on(text: &str, date: &str, now: i64) -> String {
    if let Some(c) = CLOCK.find(text)
        && due_said(&text[..c.start()], now).is_none()
        && let Some(s) =
            due_said(&format!("{} on {date} {}", text[..c.start()].trim_end(), text[c.start()..].trim_start_matches([' ', ','])), now)
    {
        return s.text;
    }
    if let Some(s) = due_said(text, now) {
        return s.text;
    }
    format!("{}, due {date}", trim_end(text))
}
pub fn add_months(t: i64, n: i64) -> i64 {
    let (y, m, d) = civil(t);
    let all = y * 12 + m - 1 + n;
    let (y, m) = (all.div_euclid(12), all.rem_euclid(12) + 1);
    let last = days_from(y + (m == 12) as i64, m % 12 + 1, 1) - days_from(y, m, 1);
    days_from(y, m, d.min(last)) * DAY + t.rem_euclid(DAY)
}
/// What a new to-do says about its date. text is how it's written in a note: "Print the poster, due 1 Jan 2027". Nothing if there's no date
/// in it.
pub fn due_said(text: &str, now: i64) -> Option<Said> {
    let text = text.trim();
    if let Some((due, label)) = due_in(text, now) {
        return Some(Said { due, label, text: text.into() });
    }
    let bare = text.trim_end_matches(|c: char| c.is_whitespace() || ".!)".contains(c));
    let time = CLOCK.captures(bare);
    let head = time.as_ref().map_or(bare, |c| &bare[..c.get(0).unwrap().start()]);
    let found = SAID.captures(head);
    let said = found
        .as_ref()
        .and_then(|f| f.name("a").or(f.name("b")))
        .map_or(String::new(), |v| v.as_str().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" "));
    let get = |names: &[&str]| time.as_ref().and_then(|c| names.iter().find_map(|n| c.name(n))).map(|v| v.as_str().to_lowercase());
    let (half, minute) = (get(&["half", "half2", "half3"]), get(&["m", "m2"]));
    let h = get(&["h", "h2", "h3"]).and_then(|h| h.parse::<i64>().ok());
    if found.is_none() && (h.is_none() || (half.is_none() && minute.is_none())) {
        return None;
    } // "at 5" alone could be a place
    let clock = h.map(|h| {
        let m = minute.as_ref().map_or(0, |m| m.parse().unwrap_or(0));
        (
            match half.as_deref() {
                Some(p) => h % 12 + if p == "pm" { 12 } else { 0 },
                None => h + if get(&["h"]).is_some() && minute.is_none() && (1..=7).contains(&h) { 12 } else { 0 },
            },
            m,
            half.is_some() && !(1..=12).contains(&h),
        )
    }); // "at 5" is in the afternoon
    if clock.is_some_and(|(h, m, bad)| h > 23 || m > 59 || bad) {
        return None;
    }
    let today = weekday(now) as i64;
    let mut at = now;
    let is = |s: &str| said == s;
    if said.is_empty() {
        let (h, m, _) = clock?;
        if now.rem_euclid(DAY) / 60 >= h * 60 + m {
            at += DAY;
        }
    }
    // only a time: today, or tomorrow if that has passed
    else if is("tomorrow") {
        at += DAY
    } else if is("today") || is("tonight") {
    } else if is("next week") {
        at += 7 * DAY
    } else if is("next month") {
        at = add_months(at, 1)
    } else if is("this week") {
        at += (7 - today) % 7 * DAY
    }
    // up to and including Sunday
    else if is("this month") {
        let (y, m, _) = civil(now);
        at = add_months(days_from(y, m, 1) * DAY, 1) - DAY
    } else if let Some(c) = COUNT.captures(&said) {
        let n = match &c[1] {
            "a" | "an" | "one" => 1,
            "two" => 2,
            "three" => 3,
            n => n.parse().unwrap_or(1),
        };
        at = match &c[2] {
            "day" => at + n * DAY,
            "week" => at + n * 7 * DAY,
            _ => add_months(at, n),
        }
    } else if let Some((which, day)) = NAMED.captures(&said).and_then(|c| {
        WEEKDAYS.iter().position(|d| d[..3].eq_ignore_ascii_case(&c[2])).map(|i| (c.get(1).map(|w| w.as_str().to_string()), i as i64))
    }) {
        let ahead = (day - today + 7) % 7;
        at += DAY
            * match which.as_deref() {
                Some("next") => ahead + if ahead <= (7 - today) % 7 { 7 } else { 0 },
                Some(_) => ahead,
                None => {
                    if ahead == 0 {
                        7
                    } else {
                        ahead
                    }
                }
            }; // "next Friday" is in next week
    } else {
        at = due_in(&format!("due {said}"), now)?.0.at;
    }
    let day = at.div_euclid(DAY) * DAY;
    let at = day + clock.map_or(DAY - 1, |(h, m, _)| h * 3600 + m * 60);
    let cut = found.map_or(head.len(), |f| f.get(0).unwrap().start());
    let label = trim_end(&text[..cut]).to_string();
    if label.is_empty() {
        return None;
    }
    let (y, m, d) = civil(at);
    let mut out = format!("{label}, due {d} {}", &MONTHS[m as usize - 1][..3]);
    if y != civil(now).0 {
        out += &format!(" {y}");
    }
    if let Some((h, m, _)) = clock {
        out += &format!(" {h:02}:{m:02}");
    }
    Some(Said { due: Due { at, timed: clock.is_some() }, label, text: out })
}

/* ---------- Text ---------- */

pattern!(EMBED, r"!\[\[[^\]]*\]\]|!\[[^\]]*\]\([^)]*\)");
pattern!(WIKI, r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]");
pattern!(LINK, r"\[([^\]]*)\]\([^)]*\)");
static MARKS: LazyLock<[Regex; 5]> = LazyLock::new(|| [r"\*\*(.+?)\*\*", r"__(.+?)__", r"~~(.+?)~~", r"==(.+?)==", r"`(.+?)`"].map(re));
/// Text without the marks that make it bold, a link and so on.
pub fn plain(s: &str) -> String {
    if !s.contains(['[', '*', '_', '~', '=', '`']) {
        return s.trim().to_string();
    }
    let mut s = if s.contains('[') {
        LINK.replace_all(&WIKI.replace_all(&EMBED.replace_all(s, ""), "$1"), "$1").into_owned()
    } else {
        s.to_string()
    };
    for (m, sign) in MARKS.iter().zip(["**", "__", "~~", "==", "`"]) {
        if s.contains(sign)
            && let std::borrow::Cow::Owned(o) = m.replace_all(&s, "$1")
        {
            s = o;
        }
    }
    for mark in ['*', '_'] {
        s = without(&s, mark);
    }
    s.trim().to_string()
}
/// Takes away single marks around words: *this* and _this_, but not 3 * 4 or snake_case.
fn without(s: &str, mark: char) -> String {
    let c: Vec<char> = s.chars().collect();
    let word = |c: Option<&char>| c.is_some_and(|c| c.is_alphanumeric() || *c == '_');
    let (mut out, mut i) = (String::with_capacity(s.len()), 0);
    while i < c.len() {
        if c[i] == mark
            && !word(i.checked_sub(1).and_then(|j| c.get(j)))
            && c.get(i + 1).is_some_and(|n| !n.is_whitespace() && *n != mark)
            && let Some(end) = (i + 2..c.len()).find(|&j| c[j] == mark && !c[j - 1].is_whitespace() && !word(c.get(j + 1)))
        {
            out.extend(&c[i + 1..end]);
            i = end + 1;
            continue;
        }
        out.push(c[i]);
        i += 1;
    }
    out
}
pattern!(LEAD, r"^[\s>]*(?:#{1,6}\s+|(?:[-*+]|\d+[.)])\s+(?:\[.\]\s+)?)?");
/// A line of a note without the marks that make it a heading, a list or a to-do.
pub fn line_text(raw: &str) -> String {
    let t = raw.trim();
    if t.len() > 2 && t.starts_with('|') && t.ends_with('|') {
        return t
            .replace("\\|", "\u{1}")
            .split('|')
            .map(|c| plain(&c.trim().replace('\u{1}', "|")))
            .filter(|c| c.contains(char::is_alphanumeric))
            .collect::<Vec<_>>()
            .join("  ·  ");
    }
    // A row of a table.
    plain(&raw[LEAD.find(raw).map_or(0, |m| m.end())..])
}
/// For comparing: without capitals and accents.
pub fn fold(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let wide: Vec<u16> = s.encode_utf16().collect();
    let mut out = vec![0u16; wide.len() * 4 + 16];
    let n = unsafe { NormalizeString(NormalizationD, &wide, Some(&mut out)) };
    if n <= 0 {
        return s.to_lowercase();
    }
    String::from_utf16_lossy(&out[..n as usize])
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(char::to_lowercase)
        .collect()
}
pub fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
pub fn amount(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}
/// A large number that's easy to read: 12,500.
pub fn spaced(n: i64) -> String {
    let t = n.abs().to_string();
    let mut s = String::from(if n < 0 { "-" } else { "" });
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            s.push(',');
        }
        s.push(c);
    }
    s
}
/// Names in the order people expect: "Lecture 2" before "Lecture 10".
pub fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    let (a, b) = (fold(a), fold(b));
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    let digits = |it: &mut std::iter::Peekable<std::str::Chars>| {
        let mut n = 0u64;
        while let Some(d) = it.peek().and_then(|c| c.to_digit(10)) {
            n = n.saturating_mul(10).saturating_add(d as u64);
            it.next();
        }
        n
    };
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return std::cmp::Ordering::Equal,
            (None, _) => return std::cmp::Ordering::Less,
            (_, None) => return std::cmp::Ordering::Greater,
            (Some(p), Some(q)) if p.is_ascii_digit() && q.is_ascii_digit() => {
                let o = digits(&mut x).cmp(&digits(&mut y));
                if o.is_ne() {
                    return o;
                }
            }
            (Some(p), Some(q)) => {
                if p != q {
                    return p.cmp(&q);
                }
                x.next();
                y.next();
            }
        }
    }
}

/// Fills a picture row by row, several rows at a time.
pub fn by_rows(px: &mut [u8], wide: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    let high = px.len() / wide.max(1);
    let parts = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 12).min(high / 24 + 1);
    let rows = high.div_ceil(parts).max(1);
    std::thread::scope(|s| {
        for (n, part) in px.chunks_mut(rows * wide).enumerate() {
            let f = &f;
            let mut work = move || part.chunks_exact_mut(wide).enumerate().for_each(|(y, row)| f(n * rows + y, row));
            if parts == 1 {
                work();
            } else {
                s.spawn(work);
            }
        }
    });
}
/// Makes a number from something, several times as fast as the usual way. Hundreds of them are needed for every picture. Each step takes in
/// eight bytes, multiplies them to twice the width and folds both halves together, so every bit counts.
#[derive(Default, Clone)]
pub struct Quick(u64);
impl Quick {
    fn take(&mut self, x: u64) {
        let all = u128::from(self.0 ^ x ^ 0x9e37_79b9_7f4a_7c15) * 0xa076_1d64_78bd_642f_u128;
        self.0 = (all as u64) ^ ((all >> 64) as u64);
    }
}
impl std::hash::Hasher for Quick {
    fn write(&mut self, bytes: &[u8]) {
        let (all, rest) = bytes.as_chunks::<8>();
        all.iter().for_each(|b| self.take(u64::from_le_bytes(*b)));
        if !rest.is_empty() {
            let mut last = [0u8; 8];
            last[..rest.len()].copy_from_slice(rest);
            // (How many there were counts too.)
            self.take(u64::from_le_bytes(last) ^ (rest.len() as u64) << 56);
        }
    }
    fn write_u8(&mut self, x: u8) {
        self.take(u64::from(x));
    }
    fn write_u16(&mut self, x: u16) {
        self.take(u64::from(x));
    }
    fn write_u32(&mut self, x: u32) {
        self.take(u64::from(x));
    }
    fn write_u64(&mut self, x: u64) {
        self.take(x);
    }
    fn write_usize(&mut self, x: usize) {
        self.take(x as u64);
    }
    fn finish(&self) -> u64 {
        // Once more, so the first and the last bits are as good as the others.
        let all = u128::from(self.0 ^ 0xe703_7ed1_a0b4_28db) * 0x8ebc_6af0_9c88_c6e3_u128;
        (all as u64) ^ ((all >> 64) as u64)
    }
}
/// A map that's asked many times for every picture.
pub type QuickMap<K, V> = std::collections::HashMap<K, V, std::hash::BuildHasherDefault<Quick>>;

/// Something that takes a while to work out: kept until what it depends on, its key, is something else.
pub struct Worked<K, V>(std::cell::RefCell<Option<(K, std::rc::Rc<V>)>>);
impl<K: PartialEq, V> Worked<K, V> {
    pub const fn new() -> Worked<K, V> {
        Worked(std::cell::RefCell::new(None))
    }
    pub fn get(&self, key: K, make: impl FnOnce() -> V) -> std::rc::Rc<V> {
        if let Some((k, v)) = &*self.0.borrow()
            && *k == key
        {
            return v.clone();
        }
        let v = std::rc::Rc::new(make());
        *self.0.borrow_mut() = Some((key, v.clone()));
        v
    }
}
impl<K: PartialEq, V> Default for Worked<K, V> {
    fn default() -> Self {
        Worked::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_files_are_kept_whole_and_damaged_ones_set_aside() {
        let d = std::env::temp_dir().join(format!("bowerbird-keep-{}", std::process::id()));
        let p = d.join("deep").join("list.json");
        assert!(kept_in::<Vec<u32>>(&p).is_empty());
        keep_in(&p, &vec![1u32, 2, 3]).unwrap();
        assert_eq!(kept_in::<Vec<u32>>(&p), [1, 2, 3]);
        assert!(!d.join("deep").join("list.json.new").exists());
        std::fs::write(&p, "[1, 2").unwrap();
        assert!(kept_in::<Vec<u32>>(&p).is_empty());
        assert_eq!(std::fs::read_to_string(p.with_extension("damaged")).unwrap(), "[1, 2");
        std::fs::remove_dir_all(&d).unwrap();
    }
    fn t(s: &str) -> i64 {
        let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).map(|v| v.parse().unwrap()).collect();
        days_from(n[0], n[1], n[2]) * DAY + n[3] * 3600 + n[4] * 60
    }
    fn due(s: &str) -> Option<String> {
        let now = t("2026-12-24 10:00");
        due_said(s, now).map(|d| format!("{}|{}", d.text, d.label))
    } // a Thursday
    #[test]
    fn a_twelve_hour_clock_is_understood() {
        let now = t("2026-12-24 10:00");
        let at = |s: &str| due_in(s, now).map(|(d, label)| (stamp(d.at), d.timed, label));
        let want = |s: &str| Some((s.to_string(), true, "Call mum".to_string()));
        assert_eq!(at("Call mum, due 28 Dec 2026 6:00 PM"), want("2026-12-28 18.00"));
        assert_eq!(at("Call mum, due 28 Dec 12:05 am"), want("2026-12-28 00.05"));
        assert_eq!(at("Call mum, due Dec 28, 12:30pm"), want("2026-12-28 12.30"));
        assert_eq!(at("Call mum, due 28 Dec 18:00"), want("2026-12-28 18.00"));
        assert_eq!(hours(t("2026-12-28 18:00")), "18:00");
        assert_eq!(hours(t("2026-12-28 07:05")), "07:05");
    }
    #[test]
    fn on_a_day() {
        let now = days_from(2026, 12, 24) * DAY + 13 * 3600;
        let on = |t: &str| said_on(t, "28 Dec", now);
        assert_eq!(on("Bake a cake"), "Bake a cake, due 28 Dec");
        assert_eq!(on("Bake a cake at 5pm"), "Bake a cake, due 28 Dec 17:00");
        assert_eq!(on("Bake a cake tomorrow"), "Bake a cake, due 25 Dec");
        assert_eq!(on("Bake a cake tomorrow at 9:30"), "Bake a cake, due 25 Dec 09:30");
        assert_eq!(on("Read pages 4-9"), "Read pages 4-9, due 28 Dec");
    }
    #[test]
    fn days() {
        for d in -100000..100000 {
            let (y, m, day) = civil(d * DAY);
            assert_eq!(days_from(y, m, day), d);
        }
        assert_eq!(weekday(t("2026-12-24 10:00")), 4);
        assert_eq!(iso(0), "1970-01-01");
    }
    #[test]
    fn written() {
        let now = t("2026-12-24 10:00");
        let at = |s: &str| due_in(s, now).map(|(d, l)| (iso(d.at), d.timed, l));
        assert_eq!(at("Essay, due 15 Jan"), Some(("2027-01-15".into(), false, "Essay".into())));
        assert_eq!(at("Essay due Thu 21 Jan 2027 at 22:00"), Some(("2027-01-21".into(), true, "Essay".into())));
        assert_eq!(at("due Jan 15: hand in"), Some(("2027-01-15".into(), false, "due Jan 15: hand in".into())));
        assert_eq!(at("Poster 📅 2027-02-01").unwrap().0, "2027-02-01");
        assert_eq!(at("Poster due 20/12").unwrap().0, "2026-12-20");
        assert_eq!(at("Poster due 31 Feb"), None);
        assert_eq!(at("The residue 5 May"), None);
        assert_eq!(due_in("x due 15 Dec", t("2027-01-03 09:00")).unwrap().0.at, t("2026-12-15 23:59") + 59);
    }
    #[test]
    fn said() {
        for (a, b) in [
            ("Print the poster tomorrow at 5pm", "Print the poster, due 25 Dec 17:00|Print the poster"),
            ("Call mum tonight 8pm", "Call mum, due 24 Dec 20:00|Call mum"),
            ("Read by Friday", "Read, due 25 Dec|Read"),
            ("Read next friday", "Read, due 1 Jan 2027|Read"),
            ("Gym thursday", "Gym, due 31 Dec|Gym"),
            ("Sketch in 3 days", "Sketch, due 27 Dec|Sketch"),
            ("Sketch in two weeks.", "Sketch, due 7 Jan 2027|Sketch"),
            ("Essay 15 Jan at 22:00", "Essay, due 15 Jan 2027 22:00|Essay"),
            ("Shop at 5pm", "Shop, due 24 Dec 17:00|Shop"),
            ("Shop 9:30", "Shop, due 25 Dec 09:30|Shop"),
            ("Pay rent next month", "Pay rent, due 24 Jan 2027|Pay rent"),
            ("Tidy this week", "Tidy, due 27 Dec|Tidy"),
            ("Meet tomorrow at 5", "Meet, due 25 Dec 17:00|Meet"),
            ("Bus by 3/1", "Bus, due 3 Jan 2027|Bus"),
        ] {
            assert_eq!(due(a).as_deref(), Some(b), "{a}");
        }
        for a in ["Meet Sam at 5", "Buy a sat nav", "The 3/4 view", "tomorrow", "Watch the sun", "Lunch at 25:00"] {
            assert_eq!(due(a), None, "{a}");
        }
    }
    #[test]
    fn left() {
        let now = t("2026-12-24 10:00");
        let say = |s: &str| countdown(due_in(&format!("due {s}"), now).unwrap().0, now);
        assert_eq!(say("24 Dec"), ("Today".into(), Level::Now));
        assert_eq!(say("22 Dec").0, "2 days late");
        assert_eq!(say("31 Dec"), ("In 7 days".into(), Level::Soon));
        assert_eq!(say("21 Jan").0, "In 4 weeks");
        assert_eq!(say("1 Apr").0, "In 3 months");
        assert_eq!(time_ago(now - 20 * DAY, now), "3 weeks ago");
        assert_eq!(time_ago(now - 400 * DAY, now), "last year");
    }
    #[test]
    fn marks() {
        assert_eq!(
            plain("See [[World/Frostgate|the port]] and **bold** *and* `code`, 3 * 4, snake_case_name"),
            "See the port and bold and code, 3 * 4, snake_case_name"
        );
        assert_eq!(plain("![[a.png]] text [site](https://a.b)"), "text site");
        assert_eq!(line_text("| [[a\\|Ana]] | **12** | - | |"), "Ana  ·  12");
        assert_eq!(line_text("- [ ] One"), "One");
        assert_eq!(line_text("  - [ ] **Buy** milk"), "Buy milk");
        assert_eq!(line_text("## Next steps"), "Next steps");
        assert_eq!(fold("Élan Çà"), "elan ca");
        assert!(natural("Lecture 2", "Lecture 10").is_lt());
        assert!(natural("b", "A").is_gt());
    }
}
