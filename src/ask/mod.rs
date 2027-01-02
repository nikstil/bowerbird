//! Understands what you type, in the search and in the quick bar: sums, sizes, dates, timers, to-dos, the web, and everything else that can
//! be done at once.
//! Each answer is an [`Offer`]: a line that says what will happen, and does it when you press Enter.
pub mod answer;
pub mod bar;
pub mod sizes;
pub mod sums;

use crate::{alarms, app::*, base::*, colours::Rgb, pics::Src, playing::Ask, scapes::mix::PLACES, sounds::Sound, ui::*};

/// One thing the app can do with what you typed.
pub struct Offer {
    pub title: String,
    pub about: String,
    /// "Sum", "Timer"
    pub kind: &'static str,
    pub icon: &'static str,
    pub src: Option<Src>,
    pub colour: Option<Rgb>,
    pub score: f32,
    pub act: Act,
    /// What Enter does, if its kind doesn't say so.
    pub verb: &'static str,
    /// It needs the big window. Everything else happens while you stay where you are.
    pub big: bool,
    /// Asks once more before it does it.
    pub sure: bool,
    /// Writes this into the line instead of doing something.
    pub fill: Option<String>,
}
impl Offer {
    pub fn new(
        kind: &'static str,
        icon: &'static str,
        title: impl Into<String>,
        about: impl Into<String>,
        score: f32,
        f: impl Fn(&mut App) + 'static,
    ) -> Offer {
        Offer {
            title: title.into(),
            about: about.into(),
            kind,
            icon,
            src: None,
            colour: None,
            score,
            act: act(f),
            big: false,
            sure: false,
            fill: None,
            verb: "",
        }
    }
}

/// Places on the web that can be searched from here: what you type before it, its name, and its address.
pub const WEB: [(&str, &str, &str); 17] = [
    ("g", "Google", "https://www.google.com/search?q="),
    ("ddg", "DuckDuckGo", "https://duckduckgo.com/?q="),
    ("bing", "Bing", "https://www.bing.com/search?q="),
    ("sp", "Startpage", "https://www.startpage.com/do/search?q="),
    ("yt", "YouTube", "https://www.youtube.com/results?search_query="),
    ("wiki", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
    ("img", "Google Images", "https://www.google.com/search?udm=2&q="),
    ("map", "Google Maps", "https://www.google.com/maps/search/"),
    ("pin", "Pinterest", "https://www.pinterest.com/search/pins/?q="),
    ("be", "Behance", "https://www.behance.net/search/projects/"),
    ("un", "Unsplash", "https://unsplash.com/s/photos/"),
    ("font", "Google Fonts", "https://fonts.google.com/?query="),
    ("tr", "Google Translate", "https://translate.google.com/?sl=auto&tl=en&text="),
    ("define", "Wiktionary", "https://en.wiktionary.org/w/index.php?search="),
    ("steam", "Steam", "https://store.steampowered.com/search/?term="),
    ("reddit", "Reddit", "https://www.reddit.com/search/?q="),
    ("so", "Stack Overflow", "https://stackoverflow.com/search?q="),
];
/// Other ways to say the same.
const ALSO: [(&str, &str); 12] = [
    ("google", "g"),
    ("web", ""),
    ("search", ""),
    ("?", ""),
    ("youtube", "yt"),
    ("wikipedia", "wiki"),
    ("images", "img"),
    ("maps", "map"),
    ("pinterest", "pin"),
    ("behance", "be"),
    ("translate", "tr"),
    ("fonts", "font"),
];
/// The ones that can stand for all of the web.
pub const ENGINES: [&str; 4] = ["Google", "DuckDuckGo", "Bing", "Startpage"];

/// Whether something sounds like a question.
pub fn question(t: &str) -> bool {
    const FIRST: [&str; 28] = [
        "what", "whats", "what's", "why", "how", "who", "whos", "who's", "whose", "when", "where", "which", "is", "are", "was", "were",
        "can", "could", "do", "does", "did", "should", "will", "would", "has", "have", "explain", "define",
    ];
    let low = t.to_lowercase();
    let mut w = low.split_whitespace();
    let first = w.next().unwrap_or("");
    w.next().is_some() && (low.ends_with('?') || FIRST.contains(&first))
}
/// A text for an address: everything but letters and digits is written as a number.
pub fn coded(s: &str) -> String {
    s.bytes()
        .map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") })
        .collect()
}
/// What comes after one of these beginnings.
fn after<'t>(t: &'t str, starts: &[&str]) -> Option<&'t str> {
    let low = t.to_lowercase();
    starts.iter().find(|s| low.starts_with(*s) && t.is_char_boundary(s.len())).map(|s| t[s.len()..].trim()).filter(|r| !r.is_empty())
}
/// Whether every word you typed begins a word of the name.
pub fn near(name: &str, typed: &str) -> bool {
    let n = fold(name);
    let mut words = fold(typed).split_whitespace().map(String::from).collect::<Vec<_>>();
    words.retain(|w| !w.is_empty());
    !words.is_empty() && words.iter().all(|w| n.split(|c: char| !c.is_alphanumeric()).any(|x| x.starts_with(w.as_str())))
}
/// Days that everybody knows by name: month and day.
const FEASTS: [(&str, i64, i64); 6] = [
    ("christmas eve", 12, 24),
    ("christmas", 12, 25),
    ("new year's eve", 12, 31),
    ("new year", 1, 1),
    ("valentine's day", 2, 14),
    ("halloween", 10, 31),
];

impl App {
    /// Everything that can be done with a text, the best first.
    pub fn offers(&mut self, text: &str) -> Vec<Offer> {
        let t = text.trim();
        let mut l: Vec<Offer> = vec![];
        if t.is_empty() {
            return l;
        }
        let low = t.to_lowercase();
        let comma = self.os.comma();
        self.offer_sums(t, comma, &mut l);
        self.offer_dates(t, &low, &mut l);
        self.offer_timers(t, &low, &mut l);
        self.offer_tasks(t, &mut l);
        self.offer_sound(&low, &mut l);
        self.offer_scenes(t, &mut l);
        self.offer_power(&low, &mut l);
        self.offer_windows(t, &mut l);
        self.offer_web(t, &low, &mut l);
        l.sort_by(|a, b| b.score.total_cmp(&a.score));
        l
    }
    /// What makes sense right now, before you type anything: what runs, what plays, and what's next today.
    pub fn offers_now(&mut self) -> Vec<Offer> {
        let mut l = vec![];
        if let Some((left, _, rest)) = self.timer_said() {
            let paused = self.timer.as_ref().is_some_and(|r| r.paused);
            let title = format!("{}: {left}", if rest { "Break" } else { "Focus" });
            let mut o = Offer::new(
                "Focus",
                if paused { "play" } else { "pause" },
                title,
                if paused { "It's paused" } else { "It's running" },
                0.0,
                |a| {
                    a.timer_pause();
                    let on = a.timer.as_ref().is_some_and(|r| !r.paused);
                    a.toasts.with(
                        if on { "play" } else { "pause" },
                        if on { "The timer goes on." } else { "The timer is paused." },
                        Act::None,
                    );
                },
            );
            o.verb = if paused { "Go on" } else { "Pause" };
            l.push(o);
        }
        for a in self.s.alarms.iter().filter(|a| a.at - self.now < DAY).take(2) {
            let n = a.n;
            let name = if a.title.is_empty() { if a.secs > 0 { "Timer".into() } else { "Reminder".into() } } else { capital(&a.title) };
            let mut o = Offer::new(
                if a.secs > 0 { "Timer" } else { "Reminder" },
                "alarm-clock",
                if a.secs > 0 { format!("{name}: {}", alarms::left(a.at - self.now)) } else { name },
                format!("Rings at {}", clock(a.at)),
                0.0,
                move |x| {
                    x.alarm_remove(n);
                    x.toasts.with("alarm-clock-off", "It won't ring any more.", Act::None);
                },
            );
            o.sure = true;
            o.verb = "Take it away";
            l.push(o);
        }
        if let Some(h) = self.playing.now.clone().filter(|h| !h.title.is_empty()) {
            let mut o = Offer::new(
                "Music",
                if h.on { "pause" } else { "play" },
                h.title.clone(),
                if h.on { "Playing now" } else { "Paused" },
                0.0,
                |a| a.player(Ask::Toggle),
            );
            o.src = Some(h.src());
            o.verb = if h.on { "Pause" } else { "Go on" };
            l.push(o);
        }
        let facts = self.facts.clone();
        for t in facts.todos.iter().filter(|t| t.due.is_some_and(|d| days_between(self.now, d.at) <= 0)).take(2) {
            let (path, line) = (t.path.clone(), t.line);
            let when = t.due.map_or(String::new(), |d| countdown(d, self.now).0);
            let mut o = Offer::new("To-do", "circle", t.text.clone(), when, 0.0, move |a| a.open_note(&path, Some(line)));
            o.big = true;
            o.verb = "Open";
            l.push(o);
        }
        l
    }
    /// What you could type, a few others each day. They fill themselves in.
    pub fn offers_to_try(&mut self, most: usize) -> Vec<Offer> {
        const TRY: [(&str, &str, &str); 15] = [
            ("12 * 28", "Any sum", "calculator"),
            ("a4 in px", "Paper, screens and sizes", "ruler"),
            ("tea 4 min", "A timer that rings, whatever you're doing", "alarm-clock"),
            ("g golden ratio", "Search the web", "globe"),
            ("#E8590C", "A colour: its codes and its name", "palette"),
            ("remind me at 18:30 call home", "A reminder", "bell"),
            ("16:9 at 1200", "The other side of a picture", "ruler"),
            ("days until 21 jan", "How long until a day", "calendar"),
            ("focus 25", "The study timer", "timer"),
            ("study history 45 with rain", "Timer, cards and a sound at once", "graduation-cap"),
            ("rain", "A soundscape", "cloud-rain"),
            ("lock", "Lock the computer", "lock"),
            ("+ buy paper tomorrow", "A to-do", "list-plus"),
            ("volume 30", "How loud the computer is", "volume-2"),
            ("35% of 260", "Percentages", "calculator"),
        ];
        let from = self.now.div_euclid(DAY) as usize * 4;
        (0..most.min(TRY.len()))
            .map(|i| {
                let (text, about, icon) = TRY[(from + i) % TRY.len()];
                let mut o = Offer::new("Try", icon, text, about, 0.0, |_| {});
                o.fill = Some(text.into());
                o
            })
            .collect()
    }
    /// Counts the days until something, on a card on Today.
    pub fn count_to(&mut self, title: &str, day: i64) {
        self.s.counts_to.retain(|c| c.day != day || c.title != title);
        self.s.counts_to.push(crate::store::CountTo { title: title.into(), day });
        self.s.counts_to.sort_by_key(|c| c.day);
        self.s.dirty = true;
        self.sound(Sound::Choose);
        self.toasts.with("hourglass", format!("{title} is on Today now."), act(|a| a.show_tab("Today")));
        self.renew_info();
    }
    /// What you can always do with a text that nothing else fits: look for it on the web, or write it down.
    pub fn last_offers(&mut self, text: &str) -> Vec<Offer> {
        let t = text.trim().to_string();
        if t.chars().count() < 2 {
            return vec![];
        }
        let engine = self.s.engine.clone();
        let (a, b, c) = (t.clone(), t.clone(), t.clone());
        let mut l = vec![
            Offer::new(
                "Web",
                "globe",
                format!("Search {engine} for “{t}”"),
                if self.s.web_here { "Opens here in the app" } else { "Opens in your browser" },
                -1.0,
                move |x| x.web_search(None, &a),
            ),
            Offer::new("To-do", "list-plus", format!("Add “{t}” to your to-dos"), "Goes to your Inbox", -2.0, move |x| {
                x.put_todo("Inbox.md", &b)
            }),
            Offer::new("Note", "notebook-pen", format!("Write “{t}” down"), "Goes to your Inbox", -3.0, move |x| x.jot(&c)),
        ];
        if self.s.answers {
            let q = t.clone();
            let mut o = Offer::new(
                "Answer",
                "message-circle-more",
                if question(&t) { t } else { format!("Ask Google about “{t}”") },
                "Google's AI answers right here",
                if question(&q) { 26.0 } else { -4.0 },
                move |x| x.ask_google(&q),
            );
            o.verb = "Ask";
            l.push(o);
        }
        l
    }
    /// A line for the Inbox.
    pub fn jot(&mut self, text: &str) {
        let line = format!("- {}", text.trim().replace('\n', "\n  "));
        if self.add_line("Inbox.md", &line, "The quick note is gone again.") {
            self.s.add("quick");
            self.sound(Sound::Saved);
            self.toasts.with("inbox", "Saved to your Inbox.", act(|a| a.open_note("Inbox.md", None)));
            self.check_trophies();
        }
    }
    /// Looks for something on the web: on one of the pages in [`WEB`], or with your own search engine.
    pub fn web_search(&mut self, site: Option<&str>, what: &str) {
        let name = site.map_or(self.s.engine.clone(), String::from);
        let Some(w) = WEB.iter().find(|w| w.1 == name || w.0 == name).or(WEB.first()) else { return };
        let u = format!("{}{}", w.2, coded(what.trim()));
        self.s.add("searches");
        if self.s.web_here {
            self.open_here(&u, what.trim());
        } else if self.os.open(&u, "") {
            self.sound(Sound::Open);
            self.toasts.with("globe", format!("{} opens in your browser.", w.1), Act::None);
        }
    }

    /// Opens an address on a page in the app, wherever you are.
    pub fn open_here(&mut self, url: &str, name: &str) {
        self.show_main();
        let t = self.page_of(url, name);
        self.open_web(&t, None);
    }
    /// A tile for an address that has none.
    fn page_of(&self, url: &str, name: &str) -> std::rc::Rc<crate::things::Thing> {
        let own = crate::store::Own { target: url.into(), title: name.into(), kind: "site".into(), ..Default::default() };
        std::rc::Rc::new(crate::things::own_thing(&own, self.now, &self.data))
    }

    fn offer_sums(&mut self, t: &str, comma: bool, l: &mut Vec<Offer>) {
        if let Some(v) = sums::sum(t, self.last_sum, comma) {
            let (shown, copy) = (sums::shown(v, comma), sums::copied(v, comma));
            let c = copy.clone();
            let mut o = Offer::new("Sum", "calculator", format!("= {shown}"), "Enter copies it. Go on with + − × ÷", 60.0, move |a| {
                a.last_sum = Some(v);
                a.copy_text(&c, &c);
            });
            if t.to_lowercase().contains("sin") || t.to_lowercase().contains("cos") || t.to_lowercase().contains("tan") {
                o.about = "In degrees. Enter copies it".into();
            }
            l.push(o);
        }
        for (i, x) in sizes::answers(t, comma).into_iter().enumerate() {
            let c = x.copy.clone();
            let mut o =
                Offer::new(if x.colour.is_some() { "Colour" } else { "Size" }, x.icon, x.value, x.about, 55.0 - i as f32, move |a| {
                    a.copy_text(&c, &c)
                });
            if x.colour.is_some() && i == 0 && o.title.starts_with('#') {
                let hex = o.title.clone();
                o.act = act(move |a| {
                    a.copy_text(&hex, &hex);
                });
            }
            o.colour = x.colour;
            l.push(o);
        }
    }

    fn offer_dates(&mut self, t: &str, low: &str, l: &mut Vec<Offer>) {
        let now = self.now;
        let until = after(
            t,
            &["days until ", "days till ", "days to ", "how long until ", "how many days until ", "weeks until ", "until ", "till "],
        );
        if let Some(what) = until {
            let said = what.to_lowercase();
            let feast = FEASTS.iter().find(|f| near(f.0, &said)).map(|f| {
                let y = civil(now).0;
                let at = days_from(y, f.1, f.2) * DAY;
                (capital(f.0), if at.div_euclid(DAY) < now.div_euclid(DAY) { days_from(y + 1, f.1, f.2) * DAY } else { at })
            });
            let exam = || self.facts.exams.iter().find(|e| near(&e.title, &said)).map(|e| (e.title.clone(), e.due.at));
            let counted = || self.s.counts_to.iter().find(|c| near(&c.title, &said)).map(|c| (c.title.clone(), c.day * DAY));
            let dated = || {
                due_said(&format!("x on {said}"), now).or_else(|| due_said(&format!("x {said}"), now)).map(|d| (String::new(), d.due.at))
            };
            if let Some((name, at)) = feast.or_else(exam).or_else(counted).or_else(dated) {
                let n = days_between(now, at);
                let title = match n {
                    0 => "Today".to_string(),
                    1 => "Tomorrow".into(),
                    n if n < 0 => format!("{} days ago", -n),
                    n if low.starts_with("weeks") => format!("{} and {}", amount(n as usize / 7, "week"), amount(n as usize % 7, "day")),
                    n => amount(n as usize, "day"),
                };
                let about = if name.is_empty() { long_date(at) } else { format!("{name}, {}", long_date(at)) };
                let c = title.clone();
                l.push(Offer::new("Date", "calendar-days", title, about, 52.0, move |a| a.copy_text(&c, &c)));
                let name = if name.is_empty() { capital(what) } else { name };
                if n > 0 && !self.s.counts_to.iter().any(|c| c.day == at.div_euclid(DAY)) {
                    l.push(Offer::new(
                        "Countdown",
                        "hourglass",
                        "Count the days on Today",
                        format!("A card that says how long it is until {name}"),
                        51.0,
                        move |a| a.count_to(&name, at.div_euclid(DAY)),
                    ));
                }
            }
            return;
        }
        // "in 45 days", "21 jan", "next friday"
        let dated = low.starts_with("in ") || low.chars().any(|c| c.is_ascii_digit()) || low.starts_with("next ") || low.ends_with("day");
        if dated
            && !low.contains(':')
            && alarms::length_in(t).is_none()
            && let Some(d) = due_said(&format!("x on {t}"), now).or_else(|| due_said(&format!("x {t}"), now))
            && d.label == "x"
            && !d.due.timed
        {
            let (n, y) = (days_between(now, d.due.at), civil(d.due.at).0);
            let title = format!("{}{}", long_date(d.due.at), if y == civil(now).0 { String::new() } else { format!(" {y}") });
            let c = title.clone();
            l.push(Offer::new(
                "Date",
                "calendar-days",
                title,
                match n {
                    0 => "Today".into(),
                    1 => "Tomorrow".into(),
                    n => format!("In {n} days"),
                },
                12.0,
                move |a| a.copy_text(&c, &c),
            ));
        }
    }

    fn offer_timers(&mut self, t: &str, low: &str, l: &mut Vec<Offer>) {
        let word = after(t, &["set a timer for ", "set timer ", "start a timer for ", "timer for ", "timer ", "alarm in ", "alarm "]);
        let bare = word.unwrap_or(t);
        // "timer 5" means minutes.
        let found = alarms::length_in(bare)
            .or_else(|| word.and_then(|w| w.parse::<u32>().ok()).filter(|n| (1..=600).contains(n)).map(|n| (n * 60, String::new())));
        let asked = ["remind me", "reminder ", "remember "].iter().any(|s| low.starts_with(s));
        if let Some((secs, name)) = found.filter(|_| !asked) {
            let ends = clock(self.now + secs as i64);
            let title = if name.is_empty() {
                format!("Timer: {}", alarms::long(secs))
            } else {
                format!("{}: {}", capital(&name), alarms::long(secs))
            };
            // "3 m" is more likely a size.
            let score = if word.is_some() {
                58.0
            } else if low.ends_with(" m") || low.ends_with(" s") {
                40.0
            } else {
                57.0
            };
            l.push(Offer::new("Timer", "alarm-clock", title, format!("Rings at {ends}"), score, move |a| {
                a.timer_for(&name, secs);
                a.sound(Sound::Choose);
                let said = format!(
                    "{} until {}.",
                    if name.is_empty() { "The timer runs".into() } else { capital(&name) },
                    clock(a.now + secs as i64)
                );
                a.toasts.with("alarm-clock", said, Act::None);
            }));
        }
        if near("stop timer", low) || low == "stop" {
            for a in self.s.alarms.clone() {
                let n = a.n;
                l.push(Offer::new(
                    "Timer",
                    "alarm-clock-off",
                    format!("Stop {}", if a.title.is_empty() { "the timer".into() } else { format!("“{}”", a.title) }),
                    format!("{} left", alarms::left(a.at - self.now)),
                    56.0,
                    move |x| {
                        x.alarm_remove(n);
                        x.sound(Sound::Untick);
                        x.toasts.with("alarm-clock-off", "The timer is off.", Act::None);
                    },
                ));
            }
        }
        // "focus 45 history"
        if let Some(rest) =
            after(&format!("{t} "), &["focus ", "study ", "pomodoro "]).or(["focus", "pomodoro"].contains(&low).then_some(""))
        {
            let mut minutes = self.s.timer.minutes;
            let mut words: Vec<&str> = rest.split_whitespace().collect();
            if let Some(i) = words
                .iter()
                .position(|w| w.trim_end_matches(|c: char| c.is_alphabetic()).parse::<u32>().is_ok_and(|n| (1..=240).contains(&n)))
            {
                minutes = words.remove(i).trim_end_matches(|c: char| c.is_alphabetic()).parse().unwrap_or(25);
                words.retain(|w| !["min", "minutes", "on", "for"].contains(&w.to_lowercase().as_str()));
            }
            // "study history 45 with rain": everything at once.
            let mut place = String::new();
            if let Some(i) = words.iter().position(|w| ["with", "and", "+"].contains(&w.to_lowercase().as_str())) {
                let said = words[i + 1..].join(" ");
                if let Some(p) = PLACES.iter().find(|p| near(p.name, &said) || p.name.to_lowercase().contains(&said.to_lowercase())) {
                    place = p.name.into();
                    words.truncate(i);
                }
            }
            let what = words.join(" ");
            if !place.is_empty()
                && let Some(s) = self.subjects().into_iter().find(|s| what.is_empty() || near(&s.title, &what))
            {
                let p = place.clone();
                let mut o = Offer::new(
                    "Session",
                    "graduation-cap",
                    format!("Study {} for {}", s.title, amount(minutes as usize, "minute")),
                    format!("With {place}, and what's due for it"),
                    58.5,
                    move |a| a.study(&s, minutes, &p),
                );
                o.big = true;
                l.push(o);
            }
            let on = if what.is_empty() { None } else { self.subjects().into_iter().find(|s| near(&s.title, &what)) };
            if what.is_empty() || on.is_some() {
                let (id_, name) = on.map_or((None, String::new()), |s| (Some(s.id), s.title));
                l.push(Offer::new(
                    "Focus",
                    "timer",
                    format!("Focus for {}", amount(minutes as usize, "minute")),
                    if name.is_empty() { "With the study timer".into() } else { format!("For {name}") },
                    57.5,
                    move |a| {
                        if let Some(i) = &id_ {
                            a.s.timer.what = i.clone();
                        }
                        a.s.timer.minutes = minutes;
                        a.timer_start();
                        a.toasts.with("timer", format!("{}. Go!", amount(minutes as usize, "minute")), act(|a| a.open_focus(None)));
                    },
                ));
            }
        }
    }

    fn offer_tasks(&mut self, t: &str, l: &mut Vec<Offer>) {
        let now = self.now;
        if let Some(what) = after(t, &["todo ", "to-do ", "to do ", "task "]) {
            let what = what.to_string();
            let d = due_said(&what, now);
            let (name, when) = d.map_or((what.clone(), String::new()), |d| (d.label, format!(". {}", countdown(d.due, now).0)));
            l.push(Offer::new(
                "To-do",
                "list-plus",
                format!("Add “{name}”"),
                format!("To the to-dos in your Inbox{when}"),
                58.0,
                move |a| a.put_todo("Inbox.md", &what),
            ));
        }
        if let Some(what) = after(t, &["note ", "jot ", "inbox "]) {
            let what = what.to_string();
            l.push(Offer::new("Note", "notebook-pen", format!("Write “{what}” down"), "Goes to your Inbox", 58.0, move |a| {
                a.jot(&what)
            }));
        }
        let asked = after(
            t,
            &[
                "remind me to ",
                "remind me about ",
                "remind me of ",
                "remind me in ",
                "remind me ",
                "reminder ",
                "remember to ",
                "remember ",
            ],
        );
        let bare = asked
            .map(|w| if t.to_lowercase().starts_with("remind me in ") { format!("in {w}") } else { w.to_string() })
            .unwrap_or(t.to_string());
        let soon = alarms::length_in(&bare).filter(|_| asked.is_some());
        let d = due_said(&bare, now).or_else(|| due_said(&format!("x {bare}"), now).filter(|_| asked.is_some()));
        let (at, name) = match (&soon, &d) {
            (Some((secs, name)), _) => (now + *secs as i64, name.trim_start_matches("to ").to_string()),
            // A day without a time: at nine in the morning.
            (_, Some(d)) => (
                if d.due.timed { d.due.at } else { d.due.at.div_euclid(DAY) * DAY + 9 * 3600 },
                if d.label == "x" { String::new() } else { d.label.clone() },
            ),
            _ => return,
        };
        let timed = soon.is_some() || d.as_ref().is_some_and(|d| d.due.timed);
        if at > now && (timed || asked.is_some()) {
            let day = match days_between(now, at) {
                0 => "Today".into(),
                1 => "Tomorrow".into(),
                _ => long_date(at),
            };
            let title = if name.is_empty() { "Remind me".into() } else { format!("Remind me: {name}") };
            l.push(Offer::new(
                "Reminder",
                "bell-ring",
                title,
                format!("{day} at {}, as long as the app runs", clock(at)),
                if asked.is_some() { 57.0 } else { 45.0 },
                move |a| {
                    a.alarm_add(&name, at, 0, "");
                    a.sound(Sound::Choose);
                    a.toasts.with("bell-ring", format!("{day} at {}.", clock(at)), Act::None);
                },
            ));
        }
        if let Some(d) = d.filter(|d| d.label != "x") {
            let what = bare.clone();
            l.push(Offer::new(
                "To-do",
                "list-plus",
                format!("Add “{}” to your to-dos", d.label),
                countdown(d.due, now).0,
                44.0,
                move |a| a.put_todo("Inbox.md", &what),
            ));
        }
    }

    fn offer_sound(&mut self, low: &str, l: &mut Vec<Offer>) {
        let words: Vec<&str> = low.split_whitespace().collect();
        if let Some(h) = self.playing.now.clone() {
            let song = if h.title.is_empty() { h.app.clone() } else { h.title.clone() };
            let mut say = |names: &[&str], title: &str, icon: &'static str, ask: Ask| {
                if names.iter().any(|n| *n == low || low.len() > 1 && n.starts_with(low)) {
                    let mut o = Offer::new("Music", icon, title, song.clone(), if names.contains(&low) { 50.0 } else { 20.0 }, move |a| {
                        a.player(ask)
                    });
                    o.src = Some(h.src());
                    l.push(o);
                }
            };
            say(
                &["pause", "play", "stop music", "music"],
                if h.on { "Pause the music" } else { "Go on with the music" },
                if h.on { "pause" } else { "play" },
                Ask::Toggle,
            );
            say(&["next song", "skip song", "next"], "Next song", "skip-forward", Ask::Next);
            say(&["previous song", "last song", "back"], "The song before", "skip-back", Ask::Back);
        }
        let number = words.last().and_then(|w| w.trim_end_matches('%').parse::<u32>().ok()).filter(|n| *n <= 100);
        let named = words.first().is_some_and(|w| ["volume", "vol", "loudness"].contains(w));
        let step = match low {
            "louder" => Some(0.1),
            "quieter" | "softer" => Some(-0.1),
            _ => None,
        };
        let now = if named || step.is_some() || low == "mute" || low == "unmute" { self.os.level() } else { None };
        let Some((level, muted)) = now else { return };
        let to = if named && words.len() == 2 { number.map(|n| n as f32 / 100.0) } else { step.map(|s| (level + s).within(0.0, 1.0)) };
        if let Some(to) = to {
            let n = (to * 100.0).round();
            l.push(Offer::new(
                "Volume",
                if to == 0.0 { "volume-x" } else { "volume-2" },
                format!("Volume to {n:.0} %"),
                format!("The whole computer. Now {:.0} %", level * 100.0),
                55.0,
                move |a| {
                    a.os.set_level(to);
                    a.toasts.with("volume-2", format!("The volume is at {n:.0} %."), Act::None);
                },
            ));
        } else if named && words.len() == 1 {
            let mut o = Offer::new(
                "Volume",
                "volume-2",
                format!("The volume is at {:.0} %", level * 100.0),
                "Type a number after it, such as “volume 40”",
                50.0,
                |_| {},
            );
            o.fill = Some("volume ".into());
            l.push(o);
        }
        if low == "mute" || low == "unmute" {
            l.push(Offer::new(
                "Volume",
                if muted { "volume-2" } else { "volume-x" },
                if muted { "Sound on" } else { "Mute the computer" },
                "Everything, also other programs",
                55.0,
                move |a| {
                    a.os.set_mute(!muted);
                    a.toasts.with(
                        if muted { "volume-2" } else { "volume-x" },
                        if muted { "The sound is on again." } else { "The computer is muted." },
                        Act::None,
                    );
                },
            ));
        }
    }

    fn offer_scenes(&mut self, t: &str, l: &mut Vec<Offer>) {
        let bare = after(t, &["scene ", "start ", "look ", "play "]).unwrap_or(t).to_string();
        let exact = |n: &str| if fold(n) == fold(&bare) { 8.0 } else { 0.0 };
        if let Some(on) = &self.s.scenes.on
            && (near("end scene", t) || near(&on.name, t))
        {
            l.push(Offer::new(
                "Scene",
                "clapperboard",
                format!("End “{}”", on.name),
                "Everything goes back to how it was",
                30.0,
                |a| a.end_scene(),
            ));
        }
        for s in self.s.scenes.list.iter().filter(|s| near(&s.name, &bare)) {
            let n = s.name.clone();
            let mut o = Offer::new("Scene", "clapperboard", format!("Start “{n}”"), s.said(), 17.0 + exact(&n), move |a| {
                if let Some(i) = a.scene_called(&n) {
                    a.start_scene(i);
                }
            });
            o.src = Some(s.src());
            o.big = !s.open.is_empty();
            l.push(o);
        }
        let plays = self.scape_plays();
        if plays && (near("soundscape off", t) || near(&self.scape_name(), t) || near("stop", t)) {
            l.push(Offer::new("Soundscape", "cloud-rain", "Soundscape off", self.scape_name(), 26.0, |a| a.switch_scape()));
        }
        let own: Vec<String> = self.s.scape.own.iter().map(|m| m.name.clone()).collect();
        for (n, art) in own
            .into_iter()
            .map(|n| (n, None))
            .chain(PLACES.iter().map(|p| (p.name.to_string(), Some(p.art))))
            .filter(|(n, _)| near(n, &bare) && !(plays && *n == self.s.scape.place))
        {
            let name = n.clone();
            let mut o = Offer::new("Soundscape", "cloud-rain", format!("Play “{n}”"), "A soundscape", 15.0 + exact(&n), move |a| {
                a.play_place(&name);
                a.sound(Sound::Tick);
                a.toasts.with("cloud-rain", format!("Soundscape: {name}"), Act::None);
            });
            o.src = art.map(|a| Src::Paint(a.0, n.clone(), Some(a.1)));
            l.push(o);
        }
        for (s, src) in self
            .s
            .styles
            .iter()
            .map(|s| (s.clone(), None))
            .chain(crate::looks::ready_names().map(|(s, a)| (s, Some(a))))
            .filter(|(s, _)| near(&s.name, &bare))
        {
            let mut o = Offer::new(
                "Look",
                "wand-sparkles",
                format!("Use the look “{}”", s.name),
                "Changes how the app looks",
                13.0 + exact(&s.name),
                move |a| {
                    let was = a.s.style.clone();
                    a.take_look(s.clone());
                    a.sound(Sound::Choose);
                    let n = s.name.clone();
                    a.undo_with("The look is as it was.".into(), move |a| {
                        a.take_look(was.clone());
                        true
                    });
                    a.toasts.with("wand-sparkles", format!("The look is “{n}” now."), Act::None);
                },
            );
            o.src = src;
            l.push(o);
        }
    }

    fn offer_power(&mut self, low: &str, l: &mut Vec<Offer>) {
        for (names, title, about, icon, what, said) in [
            (
                ["lock", "lock the computer", "lock screen"],
                "Lock the computer",
                "You need your PIN or password to come back",
                "lock",
                "lock",
                "",
            ),
            (["sleep", "standby", "go to sleep"], "Put the computer to sleep", "Everything stays open", "moon", "sleep", ""),
            (
                ["restart", "reboot", "restart the computer"],
                "Restart the computer",
                "Save your work in other programs first",
                "rotate-cw",
                "restart",
                "restart",
            ),
            (
                ["shut down", "shutdown", "turn off"],
                "Shut down the computer",
                "Save your work in other programs first",
                "power",
                "off",
                "shut down",
            ),
        ] {
            if !names.iter().any(|n| n.starts_with(low) && low.len() > 2) {
                continue;
            }
            let mut o = Offer::new("Power", icon, title, about, if names.contains(&low) { 24.0 } else { 9.0 }, move |a| a.power(what));
            o.sure = !said.is_empty();
            l.push(o);
        }
    }
    /// The small windows that stay above other programs.
    fn offer_windows(&mut self, t: &str, l: &mut Vec<Offer>) {
        if near("mini window", t) {
            let open = self.pane_open(crate::panes::Which::Mini);
            l.push(Offer::new(
                "Window",
                "picture-in-picture",
                if open { "Close the mini window" } else { "Mini window" },
                "The time, your timer and music, above everything",
                if "mini window".starts_with(&t.to_lowercase()) { 22.0 } else { 9.0 },
                |a| a.switch_mini(),
            ));
        }
        if near("keep the copied picture on top", t) && self.os.has_picture() {
            l.push(Offer::new("Window", "pin", "Keep the copied picture on top", "Above other programs, to draw from it", 10.0, |a| {
                a.keep_copied()
            }));
        }
    }
    /// Sleep, restart and so on. What isn't saved yet in the app is saved first.
    pub fn power(&mut self, what: &'static str) {
        self.save_sounds();
        let _ = self.s.save();
        let _ = self.practise.learned.save();
        crate::later::settle(None);
        self.os.power(what);
    }

    fn offer_web(&mut self, t: &str, low: &str, l: &mut Vec<Offer>) {
        let Some((first, rest)) = t.split_once(' ').map(|(a, b)| (a.to_lowercase(), b.trim())) else {
            // Only the beginning: it tells what it's for, and fills itself in.
            if let Some(w) = WEB.iter().find(|w| w.0 == low) {
                let mut o = Offer::new("Web", "globe", format!("Search {}", w.1), "Type what you're looking for after it", 8.0, |_| {});
                o.fill = Some(format!("{} ", w.0));
                l.push(o);
            }
            return;
        };
        let key = ALSO.iter().find(|a| a.0 == first).map_or(first.as_str(), |a| a.1);
        let all = key.is_empty();
        let Some(w) = WEB.iter().find(|w| if all { w.1 == self.s.engine } else { w.0 == key }) else { return };
        if rest.is_empty() {
            return;
        }
        let (name, what) = (w.1, rest.to_string());
        l.push(Offer::new(
            "Web",
            "globe",
            format!("Search {name} for “{what}”"),
            if self.s.web_here { "Opens here in the app" } else { "Opens in your browser" },
            50.0,
            move |a| a.web_search(Some(name), &what),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn words() {
        assert!(near("World building", "wor"));
        assert!(near("Café in the rain", "rain"));
        assert!(near("Café in the rain", "cafe ra"));
        assert!(!near("Campfire", "fire"));
        assert!(!near("Campfire", " "));
        assert_eq!(coded("rain & fog é"), "rain%20%26%20fog%20%C3%A9");
        assert_eq!(after("Remind me to call", &["remind me to "]), Some("call"));
        assert_eq!(after("todo", &["todo "]), None);
    }
    #[test]
    fn knows_a_question() {
        for q in ["what is the golden ratio", "How tall is it", "golden ratio?", "is it raining"] {
            assert!(question(q), "{q}");
        }
        for q in ["what", "golden ratio", "todo buy milk", "isabel", "howl at moon"] {
            assert!(!question(q), "{q}");
        }
    }
    #[test]
    fn engines_are_there() {
        assert!(ENGINES.iter().all(|e| WEB.iter().any(|w| w.1 == *e)));
        assert!(ALSO.iter().all(|a| a.1.is_empty() || WEB.iter().any(|w| w.0 == a.1)));
    }
}
