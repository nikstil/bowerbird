//! The world workshop: who knows what by a given year, trade routes on your map, festivals on your world's own calendar,
//! clothing and buildings, chance meetings, and the story so far. Everything it keeps is written into your world's notes,
//! and every change can be undone.
use crate::{
    app::*, base::*, boxes::Form, colours::paint_of, gfx::*, pages::Body, pages::Choice, pics::*, sounds::Sound, ui::*, vault::*, world,
};
use std::{rc::Rc, sync::mpsc};

pub const TABS: [(&str, &str); 9] = [
    ("Who knows what", "eye"),
    ("Trade routes", "route"),
    ("Festivals", "calendar"),
    ("Wardrobe", "palette"),
    ("Buildings", "house"),
    ("Chance meetings", "dices"),
    ("Story so far", "book-open"),
    ("Cause chains", "route"),
    ("Canon", "square-check"),
];
const CALENDAR: &str = "World/Lore/Calendar.md";
const ENCOUNTERS: &str = "World/Lore/Encounters.md";
const STORY: &str = "World/Story so far.md";

/* ---------- Reading and writing the notes' own words ---------- */

/// The lines under a "## " heading, up to the next one.
pub fn section<'a>(text: &'a str, head: &str) -> Vec<&'a str> {
    let mut on = false;
    let mut out = vec![];
    for line in text.lines() {
        if let Some(h) = line.strip_prefix("## ") {
            on = h.trim().eq_ignore_ascii_case(head);
        } else if on {
            out.push(line);
        }
    }
    out
}
/// The note with a line added at the end of that section, which is made if it isn't there.
pub fn add_line(text: &str, head: &str, line: &str) -> String {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| l.strip_prefix("## ").is_some_and(|h| h.trim().eq_ignore_ascii_case(head)));
    match at {
        Some(at) => {
            let mut end = lines[at + 1..].iter().position(|l| l.starts_with("## ")).map_or(lines.len(), |n| at + 1 + n);
            while end > at + 1 && lines[end - 1].trim().is_empty() {
                end -= 1;
            }
            lines.insert(end, line);
        }
        None => {
            while lines.last().is_some_and(|l| l.trim().is_empty()) {
                lines.pop();
            }
            let mut out = lines.join(nl);
            if !out.is_empty() {
                out.push_str(&format!("{nl}{nl}"));
            }
            out.push_str(&format!("## {head}{nl}{nl}{line}{nl}"));
            return out;
        }
    }
    lines.join(nl) + nl
}

/// The first whole number in "212", "212 AW" or "-300 to 0".
pub fn year_of(s: &str) -> Option<i32> {
    let start = s.find(|c: char| c.is_ascii_digit())?;
    let digits: String = s[start..].chars().take_while(char::is_ascii_digit).collect();
    let n: i32 = digits.parse().ok()?;
    Some(if s[..start].trim_end().ends_with(['-', '−']) { -n } else { n })
}

/// "- 612: the riots were staged" → (612, "the riots were staged")
fn dated(line: &str) -> Option<(i32, &str)> {
    let l = line.trim().strip_prefix("- ")?;
    let (when, what) = l.split_once(':')?;
    Some((year_of(when)?, what.trim()))
}

/// "[[Highmere]]: wool; [[Port Sorrel]]: salt" → (to, goods) pairs.
pub fn routes(value: &str) -> Vec<(String, String)> {
    value
        .split(';')
        .filter_map(|part| {
            let (to, goods) = match part.find("]]") {
                Some(end) => (&part[..end + 2], part[end + 2..].trim_start().trim_start_matches(':')),
                None => part.split_once(':').unwrap_or((part, "")),
            };
            let to = to.trim().trim_matches(['[', ']', '"', '\'']);
            let to = to.split(['|', '#']).next().unwrap_or("").trim();
            (!to.is_empty()).then(|| (to.to_string(), goods.trim().to_string()))
        })
        .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Feast {
    pub month: String,
    pub day: u32,
    pub name: String,
    pub what: String,
}
/// "- 3 Frost: Lantern Night — every lamp is lit at once"
pub fn feast(line: &str) -> Option<Feast> {
    let l = line.trim().strip_prefix("- ")?;
    let (date, rest) = l.split_once(':')?;
    let (day, month) = date.trim().split_once(' ')?;
    let (name, what) = rest.split_once('—').unwrap_or((rest, ""));
    Some(Feast {
        day: day.trim().parse().ok()?,
        month: month.trim().to_string(),
        name: name.trim().to_string(),
        what: what.trim().to_string(),
    })
}
/// "Frost 30, Thaw 31" → names and lengths.
pub fn months(value: &str) -> Vec<(String, u32)> {
    value
        .split(',')
        .filter_map(|m| {
            let m = m.trim().trim_matches(['"', '\'']);
            if m.is_empty() {
                return None;
            }
            match m.rsplit_once(' ') {
                Some((name, n)) if n.parse::<u32>().is_ok() => Some((name.trim().to_string(), n.parse().unwrap_or(30).clamp(1, 99))),
                _ => Some((m.to_string(), 30)),
            }
        })
        .collect()
}

fn prop_all(n: &Note, name: &str) -> String {
    n.props.iter().filter(|p| p.0.eq_ignore_ascii_case(name)).flat_map(|p| p.1.clone()).collect::<Vec<_>>().join(", ")
}
fn hex_colours(value: &str) -> Vec<crate::colours::Rgb> {
    value.split([',', ' ']).filter_map(|c| crate::colours::parse(c.trim().trim_matches(['"', '\'']))).collect()
}

/// The world's notes of one kind (their "type" property, or the folder they're in).
pub fn of_kind(v: &Vault, kind: &str, folder: &str) -> Vec<String> {
    type Lists = (u64, std::collections::HashMap<(String, String), Vec<String>>);
    thread_local!(static KEPT: std::cell::RefCell<Lists> = std::cell::RefCell::default());
    KEPT.with_borrow_mut(|k| {
        if k.0 != v.rev {
            *k = (v.rev, Default::default());
        }
        k.1.entry((kind.into(), folder.into())).or_insert_with(|| look_for_kind(v, kind, folder)).clone()
    })
}
fn look_for_kind(v: &Vault, kind: &str, folder: &str) -> Vec<String> {
    let mut all: Vec<String> = v
        .notes_in("World")
        .into_iter()
        .filter(|p| {
            v.note(p).is_some_and(|n| {
                n.prop("type").map_or_else(|| p.starts_with(&format!("World/{folder}/")), |t| t.eq_ignore_ascii_case(kind))
            })
        })
        .collect();
    all.sort_by_key(|p| stem(p).to_lowercase());
    all
}
fn find(v: &Vault, name: &str) -> Option<String> {
    let name = name.trim().trim_matches(['[', ']']);
    v.notes_in("World").into_iter().find(|p| stem(p).eq_ignore_ascii_case(name))
}

/// A chance meeting, from what's in your world. `roll` picks a number below what it's given.
pub fn meeting(
    places: &[String],
    peoples: &[String],
    factions: &[String],
    mut roll: impl FnMut(usize) -> usize,
) -> Vec<(&'static str, String)> {
    const HOURS: [&str; 6] = ["Just before dawn", "Mid-morning", "At noon", "In the late afternoon", "After dark", "Deep in the night"];
    const SKIES: [&str; 6] = ["under a clear sky", "in thin rain", "in heavy fog", "as a storm builds", "in dry heat", "in a hard wind"];
    const DOING: [&str; 12] = [
        "is bargaining over something that isn't theirs",
        "is hiding from someone",
        "asks for help and won't say why",
        "has found something that shouldn't exist",
        "is hurt and refuses to be seen to",
        "offers a trade that's too good",
        "is waiting for someone who is very late",
        "is following you, badly",
        "is arguing with an empty room",
        "is selling news nobody else has yet",
        "mistakes you for someone dangerous",
        "is about to do something that can't be undone",
    ];
    let mut pick = |list: &[String]| (!list.is_empty()).then(|| list[roll(list.len()).min(list.len() - 1)].clone());
    let place = pick(places);
    let who = pick(peoples);
    let faction = pick(factions);
    let mut out = vec![("When", format!("{}, {}", HOURS[roll(HOURS.len()).min(5)], SKIES[roll(SKIES.len()).min(5)]))];
    if let Some(p) = place {
        out.push(("Where", p));
    }
    if let Some(w) = who {
        out.push(("Who", w));
    }
    out.push(("What", format!("Someone {}.", DOING[roll(DOING.len()).min(11)])));
    if let Some(f) = faction
        && roll(3) == 0
    {
        out.push(("Watching", f));
    }
    out
}

/// A page for someone who's new to your world, made from your notes.
pub fn story(v: &Vault) -> String {
    let index = v.note(&index_path("World"));
    let mut out = String::from("---\ntype: story\n---\nMade from your world's notes. Make it again after changing them.\n\n");
    if let Some(n) = index {
        let intro = section(&n.text, "What this world is").join("\n");
        if !intro.trim().is_empty() {
            out.push_str(&format!("## The world\n\n{}\n\n", intro.trim()));
        }
        let always = section(&n.text, "Always true").join("\n");
        if !always.trim().is_empty() {
            out.push_str(&format!("## Always true\n\n{}\n\n", always.trim()));
        }
    }
    let line = |p: &str| {
        let s = v.summary_of(p);
        if s.is_empty() { format!("- [[{}]]\n", stem(p)) } else { format!("- [[{}]]: {s}\n", stem(p)) }
    };
    let mut events: Vec<(i32, String, String)> = of_kind(v, "event", "Events")
        .into_iter()
        .filter_map(|p| {
            let when = v.note(&p)?.prop("when")?.to_string();
            Some((year_of(&when)?, when, p))
        })
        .collect();
    events.sort();
    if !events.is_empty() {
        out.push_str("## What happened\n\n");
        for (_, when, p) in &events {
            out.push_str(&format!("- **{when}** {}", line(p).trim_start_matches("- ")));
        }
        out.push('\n');
    }
    for (head, kind, folder) in
        [("Where", "place", "Places"), ("Who holds power", "faction", "Factions"), ("Who to know", "character", "Characters")]
    {
        let list = of_kind(v, kind, folder);
        if !list.is_empty() {
            out.push_str(&format!("## {head}\n\n"));
            list.iter().take(12).for_each(|p| out.push_str(&line(p)));
            out.push('\n');
        }
    }
    out
}

/* ---------- The page ---------- */

#[derive(Default)]
pub struct WorldPage {
    pub tab: usize,
    body: Body,
    /// "Who knows what" is asked about this year.
    year: Option<i32>,
    /// The culture or place whose looks are shown.
    chosen: usize,
    /// Which notes the Canon tab lists.
    filter: usize,
    rolled: Vec<(&'static str, String)>,
    map: Option<(Src, Rc<Pic>)>,
    door: Option<(Src, mpsc::Receiver<Option<Px>>)>,
    /// Goods move for a while after you come or touch something, then rest.
    stirred: f64,
    /// Who knows what in the chosen year, and who trades with whom, until a note changes.
    known: crate::base::Worked<(u64, i32), Vec<(String, Vec<(i32, String)>)>>,
    /// Their lines as they're drawn, and how tall each box is.
    known_rows: crate::base::Worked<(u64, i32, u64, [u32; 2]), Vec<(Vec<std::rc::Rc<Words>>, f32)>>,
    trades: crate::base::Worked<u64, Vec<Trade>>,
}
/// From where, to where, which goods, and where both ends are on the map.
type Trade = (String, String, String, Option<(f32, f32)>, Option<(f32, f32)>);

impl App {
    pub fn open_world(&mut self, tab: usize) {
        self.s.add("workshop");
        let stirred = self.t;
        self.open(WorldPage { tab: tab.min(TABS.len() - 1), stirred, ..Default::default() });
    }
    /// Adds a line to a section of a note, making the note first if need be.
    fn note_line(&mut self, path: &str, head: &str, line: &str, start: &str, said: &str) -> Result<(), String> {
        if self.v.note(path).is_none() {
            self.v.create(path, start.as_bytes()).map_err(|e| format!("The note couldn't be made: {e}"))?;
            self.renew();
        }
        if !self.change(path, said, |t| Some(add_line(t, head, line))) {
            return Err("The note couldn't be changed.".into());
        }
        Ok(())
    }
    fn add_fact(&mut self, year: i32) {
        let f = Form::new("fact", "Someone learns something", "Save")
            .icon("eye")
            .field("Who", 1)
            .fill("The year", &year.to_string(), 1)
            .field("What they learn", 3)
            .save(|a, f| {
                let who = find(&a.v, f.text(0)).ok_or(format!("There's no {} in your world.", f.text(0).trim()))?;
                let year = year_of(f.text(1)).ok_or("Write the year as a number.")?;
                let what = f.text(2).trim().replace('\n', " ");
                if what.is_empty() {
                    return Err("Write what they learn.".into());
                }
                a.note_line(&who, "What they know", &format!("- {year}: {what}"), "", "The note is as it was.")?;
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(f);
    }
    fn add_route(&mut self) {
        let f = Form::new("route", "Add a trade route", "Save")
            .icon("route")
            .field("From which place", 1)
            .field("To which place", 1)
            .field("What travels, e.g. quartz", 1)
            .save(|a, f| {
                let place = |a: &App, n: &str| find(&a.v, n).ok_or(format!("There's no {} in your world.", n.trim()));
                let (from, to) = (place(a, f.text(0))?, place(a, f.text(1))?);
                let goods = f.text(2).trim().replace([';', '\n'], ",");
                let had = a.v.note(&from).map(|n| prop_all(n, "trades")).unwrap_or_default();
                let mut all: Vec<String> = had.split(';').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
                all.push(format!("[[{}]]: {goods}", stem(&to)));
                let value = all.join("; ");
                if !a.change(&from, "The route is gone again.", |t| Some(with_prop(t, "trades", Some(&value)))) {
                    return Err("The note couldn't be changed.".into());
                }
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(f);
    }
    fn add_feast(&mut self) {
        let f = Form::new("feast", "Add a festival", "Save")
            .icon("calendar")
            .field("Day of the month", 1)
            .field("Month", 1)
            .field("Its name", 1)
            .field("What people do", 3)
            .save(|a, f| {
                let all = a.v.note(CALENDAR).map(|n| months(&prop_all(n, "months"))).unwrap_or_default();
                let month = all
                    .iter()
                    .find(|m| m.0.eq_ignore_ascii_case(f.text(1).trim()))
                    .ok_or(format!("The months are: {}.", all.iter().map(|m| m.0.as_str()).collect::<Vec<_>>().join(", ")))?;
                let day: u32 = f.text(0).trim().parse().map_err(|_| "Write the day as a number.")?;
                if day == 0 || day > month.1 {
                    return Err(format!("{} has {} days.", month.0, month.1));
                }
                let name = f.text(2).trim().replace('—', "-");
                if name.is_empty() {
                    return Err("Give it a name.".into());
                }
                let what = f.text(3).trim().replace('\n', " ");
                let line = if what.is_empty() {
                    format!("- {day} {}: {name}", month.0)
                } else {
                    format!("- {day} {}: {name} — {what}", month.0)
                };
                a.note_line(CALENDAR, "Festivals", &line, "", "The festival is gone again.")?;
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(f);
    }
    fn name_months(&mut self) {
        let had = self.v.note(CALENDAR).map(|n| months(&prop_all(n, "months"))).unwrap_or_default();
        let now = if had.is_empty() {
            (1..=12).map(|i| format!("Month{i} 30")).collect::<Vec<_>>().join(", ")
        } else {
            had.iter().map(|m| format!("{} {}", m.0, m.1)).collect::<Vec<_>>().join(", ")
        };
        let f = Form::new("months", "The months of your world", "Save")
            .icon("calendar")
            .fill("Each month and its days, with commas between", &now, 4)
            .all_chosen()
            .save(|a, f| {
                let list = months(&f.text(0).replace('\n', ","));
                if list.is_empty() {
                    return Err("Write at least one month.".into());
                }
                let value = list.iter().map(|m| format!("{} {}", m.0, m.1)).collect::<Vec<_>>().join(", ");
                if a.v.note(CALENDAR).is_none() {
                    let start = "---\ntype: calendar\nmonths:\n---\nThe calendar of this world.\n\n## Festivals\n";
                    a.v.create(CALENDAR, start.as_bytes()).map_err(|e| format!("The note couldn't be made: {e}"))?;
                    a.renew();
                }
                if !a.change(CALENDAR, "The months are as they were.", |t| Some(with_prop(t, "months", Some(&value)))) {
                    return Err("The note couldn't be changed.".into());
                }
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(f);
    }
    /// Copies pictures into the note's own folder and shows them under its heading.
    fn add_looks(&mut self, path: &str, head: &str, files: &[String]) {
        let name = stem(path).to_string();
        let mut added = 0;
        for f in files {
            let Ok(bytes) = std::fs::read(f) else { continue };
            let p = std::path::Path::new(f);
            let (base, end) = (
                p.file_stem().unwrap_or_default().to_string_lossy().to_string(),
                p.extension().unwrap_or_default().to_string_lossy().to_lowercase(),
            );
            if !["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&end.as_str()) {
                continue;
            }
            let mut rel = format!("Files/{name}/{base}.{end}");
            let mut n = 2;
            while self.v.files.contains_key(&rel) {
                rel = format!("Files/{name}/{base} {n}.{end}");
                n += 1;
            }
            if self.v.create(&rel, &bytes).is_ok() {
                self.renew();
                if self.note_line(path, head, &format!("![[{rel}]]"), "", "The picture is out of the note again.").is_ok() {
                    added += 1;
                }
            }
        }
        if added > 0 {
            self.sound(Sound::Saved);
        } else {
            self.toasts.problem("Those files couldn't be added. PNG, JPEG, WebP, GIF and BMP work.");
        }
    }
}

/// The pictures embedded under a heading of a note.
fn pictures_under(v: &Vault, path: &str, head: &str) -> Vec<String> {
    let Some(n) = v.note(path) else { return vec![] };
    section(&n.text, head)
        .iter()
        .flat_map(|l| l.split("![[").skip(1).filter_map(|p| p.split("]]").next()))
        .filter_map(|p| v.linked(p.split('|').next().unwrap_or(p), path))
        .collect()
}

impl WorldPage {
    /// Which note the looks tabs are about, and the heading they use.
    fn looks_of(&self, v: &Vault) -> (Vec<String>, &'static str) {
        if self.tab == 3 { (of_kind(v, "culture", "Cultures"), "Clothing") } else { (of_kind(v, "place", "Places"), "Buildings") }
    }
    fn years(v: &Vault) -> (i32, i32) {
        thread_local!(static KEPT: crate::base::Worked<u64, (i32, i32)> = const { crate::base::Worked::new() });
        KEPT.with(|k| {
            *k.get(v.rev, || {
                let all: Vec<i32> = v.notes_in("World").iter().filter_map(|p| year_of(v.note(p)?.prop("when")?)).collect();
                (all.iter().min().copied().unwrap_or(0), all.iter().max().copied().unwrap_or(100))
            })
        })
    }
}

impl View for WorldPage {
    fn name(&self) -> &'static str {
        "workshop"
    }
    fn state(&self) -> String {
        let rolled = self.rolled.iter().map(|r| r.0).collect::<Vec<_>>().join(" ");
        format!("{} year {:?} {rolled}", TABS[self.tab].0, self.year)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.stirred = a.t;
        // On the looks tabs the wheel goes through the list of cultures or places.
        if self.tab == 3 || self.tab == 4 {
            self.chosen = (self.chosen as i32 + dy.signum() as i32).max(0) as usize;
        } else {
            self.body.scroll.by(dy * 140.0);
        }
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if self.tab == 3 || self.tab == 4 {
            let (list, head) = self.looks_of(&a.v);
            if let Some(p) = list.get(self.chosen) {
                a.add_looks(p, head, paths);
                return true;
            }
        }
        false
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let tab = self.tab;
        let (_, last_year) = Self::years(&a.v);
        let year = *self.year.get_or_insert(last_year);
        let main: (Option<&str>, String, Act) = match tab {
            0 => (Some("plus"), "Add what someone learns".into(), act(move |a| a.add_fact(year))),
            1 => (Some("plus"), "Add a route".into(), act(App::add_route)),
            2 => (Some("plus"), "Add a festival".into(), act(App::add_feast)),
            3 | 4 => (
                Some("image-plus"),
                "Add pictures".into(),
                act(|a| {
                    let files = a.os.choose("Choose pictures", false, &[("Pictures", "*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp")], true, None);
                    if !files.is_empty() {
                        a.with_view::<WorldPage, _>(|p, a| {
                            let (list, head) = p.looks_of(&a.v);
                            if let Some(n) = list.get(p.chosen) {
                                a.add_looks(n, head, &files);
                            }
                        });
                    }
                }),
            ),
            5 => (Some("dices"), "Roll".into(), Act::Tell(1)),
            _ => (Some("file-text"), "Make the page".into(), Act::Tell(2)),
        };
        let y = a.page_head("World workshop", "", if tab < 7 { vec![main] } else { vec![] });
        a.ui.fallback = id(("page button", 0));
        a.ui.row = 3;
        let chips: Vec<Choice> =
            TABS.iter().enumerate().map(|(i, t)| (Some(t.1), t.0.to_string(), i == tab, Act::Tell(100 + i as u32))).collect();
        let top = y + a.choices("world tabs", edge, y, w - edge * 2.0, &chips) + 18.0 * u;
        let wide = w - edge * 2.0;
        let bottom = h - 64.0 * u;
        let text = font(a.m(13.5, 17.0)).lines(4).height(1.35);
        let title = font(a.m(14.5, 19.0)).weight(700).lines(1);
        a.ui.row = 4;
        match tab {
            0 => {
                // The year: earlier and later.
                let mut x = edge;
                for (i, (label, by)) in [("−100", -100), ("−10", -10), ("−1", -1)].iter().enumerate() {
                    let p =
                        a.pill(id(("year back", i)), (x, top), label, None, a.m(62.0, 80.0), false, Act::Tell(200 + (*by + 1000) as u32));
                    x = p.right() + 8.0 * u;
                }
                let said = a.g.words(&format!("Year {year}"), font(a.m(22.0, 30.0)).bold().centre(), a.m(200.0, 260.0));
                a.g.say(&said, x, top + 2.0 * u, white(1.0));
                x += a.m(200.0, 260.0);
                for (i, (label, by)) in [("+1", 1), ("+10", 10), ("+100", 100)].iter().enumerate() {
                    let p = a.pill(id(("year on", i)), (x, top), label, None, a.m(62.0, 80.0), false, Act::Tell(200 + (*by + 1000) as u32));
                    x = p.right() + 8.0 * u;
                }
                let top = top + a.m(56.0, 72.0);
                let known = self.known.get((a.v.rev, year), || {
                    of_kind(&a.v, "character", "Characters")
                        .into_iter()
                        .map(|p| {
                            let mut facts: Vec<(i32, String)> =
                                a.v.note(&p)
                                    .map(|n| {
                                        section(&n.text, "What they know")
                                            .iter()
                                            .filter_map(|l| dated(l))
                                            .filter(|f| f.0 <= year)
                                            .map(|f| (f.0, f.1.to_string()))
                                            .collect()
                                    })
                                    .unwrap_or_default();
                            facts.sort();
                            (p, facts)
                        })
                        .collect()
                });
                if known.is_empty() {
                    a.g.text("Your world has no characters yet.", edge, top, text, wide, QUIET);
                }
                let col = ((wide - 16.0 * u) / 2.0).min(720.0 * u);
                self.body.follow(a, bottom - top);
                let rows = self.known_rows.get((a.v.rev, year, a.g.look(&text), [col.to_bits(), u.to_bits()]), || {
                    known
                        .iter()
                        .map(|k| {
                            let l: Vec<_> =
                                k.1.iter().map(|f| a.g.words(&format!("{}   {}", f.0, plain(&f.1)), text, col - 32.0 * u)).collect();
                            let tall = a.m(46.0, 60.0) + l.iter().map(|w| w.h + 6.0 * u).sum::<f32>().max(a.m(22.0, 28.0));
                            (l, tall)
                        })
                        .collect()
                });
                let mut ends = [0.0f32; 2];
                let places: Vec<(usize, f32)> = rows
                    .iter()
                    .map(|(_, h)| {
                        let c = if ends[0] <= ends[1] { 0 } else { 1 };
                        let y = ends[c];
                        ends[c] += h + 12.0 * u;
                        (c, y)
                    })
                    .collect();
                let at = self.body.scroll.step(&mut a.ui, ends[0].max(ends[1]) - (bottom - top));
                self.body.begin(a, top);
                for (i, (path, _)) in known.iter().enumerate() {
                    let (c, yy) = places[i];
                    let (lines, tall) = &rows[i];
                    let b = r(edge + c as f32 * (col + 16.0 * u), top + yy - at, col, *tall);
                    let key = id(("knower", i));
                    self.body.at(key, yy, yy + tall);
                    if i > 0 && !self.body.near(a, key, yy, yy + tall) {
                        continue;
                    }
                    let p = path.clone();
                    a.ui.put(&a.g, key, b, act(move |a| a.open_note(&p, None)));
                    if b.bottom() < top - 40.0 * u || b.y > bottom {
                        continue;
                    }
                    let hot = a.ui.ease(key ^ 3, a.ui.lit(key) as u8 as f32, 0.14);
                    a.card_glass(b, hot, 14.0 * u);
                    a.ring(key, b, 14.0 * u);
                    a.g.text(stem(path), b.x + 16.0 * u, b.y + 12.0 * u, title, b.w - 32.0 * u, white(1.0));
                    let mut ly = b.y + a.m(40.0, 52.0);
                    if lines.is_empty() {
                        a.g.text("Nothing written down by this year.", b.x + 16.0 * u, ly, text, b.w - 32.0 * u, white(0.45));
                    }
                    for words in lines {
                        a.g.say(words, b.x + 16.0 * u, ly, QUIET);
                        ly += words.h + 6.0 * u;
                    }
                }
                self.body.end(a, &self.hints(a));
                return;
            }
            1 => self.draw_trade(a, top, bottom),
            7 => {
                crate::causes::draw_causes(a, &mut self.body, top, bottom);
                self.body.end(a, &self.hints(a));
                return;
            }
            8 => {
                crate::causes::draw_canon(a, &mut self.body, self.filter, top, bottom);
                self.body.end(a, &self.hints(a));
                return;
            }
            2 => {
                let cal = a.v.note(CALENDAR).cloned();
                let list = cal.as_deref().map(|n| months(&prop_all(n, "months"))).unwrap_or_default();
                let feasts: Vec<Feast> =
                    cal.as_deref().map(|n| section(&n.text, "Festivals").iter().filter_map(|l| feast(l)).collect()).unwrap_or_default();
                let p = a.pill(
                    id("name months"),
                    (edge, top),
                    if list.is_empty() { "Name your months" } else { "Change the months" },
                    Some("pencil"),
                    0.0,
                    list.is_empty(),
                    act(App::name_months),
                );
                let top = p.bottom() + 16.0 * u;
                if list.is_empty() {
                    a.g.text(
                        "Name your world's months and their days first. Then add its holy days and feasts.",
                        edge,
                        top,
                        text,
                        wide.min(900.0 * u),
                        QUIET,
                    );
                } else {
                    let across = ((wide + 12.0 * u) / (a.m(250.0, 320.0) + 12.0 * u)).floor().max(1.0) as usize;
                    let cw = (wide - 12.0 * u * (across as f32 - 1.0)) / across as f32;
                    let of: Vec<Vec<&Feast>> = list
                        .iter()
                        .map(|m| {
                            let mut f: Vec<&Feast> = feasts.iter().filter(|f| f.month.eq_ignore_ascii_case(&m.0)).collect();
                            f.sort_by_key(|f| f.day);
                            f
                        })
                        .collect();
                    let line = a.m(21.0, 27.0);
                    let tall = a.m(54.0, 70.0) + of.iter().map(Vec::len).max().unwrap_or(0).max(1) as f32 * line * 2.0;
                    self.body.follow(a, bottom - top);
                    let at = self.body.scroll.step(&mut a.ui, list.len().div_ceil(across) as f32 * (tall + 12.0 * u) - (bottom - top));
                    self.body.begin(a, top);
                    for (i, m) in list.iter().enumerate() {
                        let row = (i / across) as f32 * (tall + 12.0 * u);
                        let b = r(edge + (i % across) as f32 * (cw + 12.0 * u), top + row - at, cw, tall);
                        let key = id(("month", i));
                        self.body.at(key, row, row + tall);
                        a.ui.put(&a.g, key, b, Act::None);
                        a.g.block(b, 14.0 * u, white(if of[i].is_empty() { 0.05 } else { 0.10 }));
                        a.ring(key, b, 14.0 * u);
                        a.g.text(&m.0, b.x + 14.0 * u, b.y + 10.0 * u, title, cw * 0.7, white(1.0));
                        a.g.text(&format!("{} days", m.1), b.x, b.y + 12.0 * u, font(a.m(11.5, 14.0)).right(), cw - 14.0 * u, white(0.45));
                        let mut ly = b.y + a.m(40.0, 52.0);
                        for f in &of[i] {
                            a.g.text(
                                &format!("{}  {}", f.day, f.name),
                                b.x + 14.0 * u,
                                ly,
                                font(a.m(13.0, 16.5)).weight(600).lines(1),
                                cw - 28.0 * u,
                                accent(1.0),
                            );
                            a.g.text(&f.what, b.x + 14.0 * u, ly + line * 0.95, font(a.m(11.5, 14.5)).lines(1), cw - 28.0 * u, QUIET);
                            ly += line * 2.0;
                        }
                    }
                    self.body.end(a, &self.hints(a));
                    return;
                }
            }
            3 | 4 => {
                self.draw_looks(a, top, bottom);
                return;
            }
            5 => {
                if self.rolled.is_empty() {
                    a.g.text(
                        "Press Roll for a chance meeting somewhere in your world: when, where, who and what's going on.",
                        edge,
                        top,
                        text,
                        wide.min(900.0 * u),
                        QUIET,
                    );
                } else {
                    let cw = wide.min(880.0 * u);
                    let mut cy = top;
                    for (i, (label, what)) in self.rolled.clone().iter().enumerate() {
                        let note = find(&a.v, what);
                        let more = note.as_deref().map(|p| a.v.summary_of(p)).unwrap_or_default();
                        let words = a.g.words(&more, text, cw - 40.0 * u);
                        let tall = a.m(56.0, 74.0) + if more.is_empty() { 0.0 } else { words.h + 6.0 * u };
                        let b = r(edge, cy, cw, tall);
                        let key = id(("rolled", i));
                        match note {
                            Some(p) => {
                                a.ui.put(&a.g, key, b, act(move |a| a.open_note(&p, None)));
                            }
                            None => {
                                a.ui.put(&a.g, key, b, Act::None);
                            }
                        }
                        a.g.block(b, 14.0 * u, white(if a.ui.lit(key) { 0.14 } else { 0.07 }));
                        a.ring(key, b, 14.0 * u);
                        a.g.text(label, b.x + 20.0 * u, b.y + 9.0 * u, font(a.m(11.0, 14.0)).weight(700), cw, white(0.45));
                        a.g.text(what, b.x + 20.0 * u, b.y + a.m(27.0, 36.0), title, cw - 40.0 * u, white(1.0));
                        if !more.is_empty() {
                            a.g.say(&words, b.x + 20.0 * u, b.y + a.m(50.0, 66.0), QUIET);
                        }
                        cy += tall + 10.0 * u;
                    }
                    a.ui.row = 5;
                    a.pill(id("keep meeting"), (edge, cy + 6.0 * u), "Keep it", Some("check"), a.m(130.0, 170.0), false, Act::Tell(3));
                }
            }
            _ => {
                a.g.text(
                    "One page for someone new to your world: what it is, what's always true, what happened in order, and who and where. It's made from your notes and saved as \"Story so far\".",
                    edge,
                    top,
                    text,
                    wide.min(900.0 * u),
                    QUIET,
                );
                if a.v.note(STORY).is_some() {
                    a.pill(
                        id("read story"),
                        (edge, top + a.m(80.0, 100.0)),
                        "Read it",
                        Some("book-open"),
                        a.m(140.0, 180.0),
                        true,
                        act(|a| a.open_note(STORY, None)),
                    );
                }
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.stirred = a.t;
        match n {
            1 => {
                world::seed(a.now.unsigned_abs().wrapping_mul(31) ^ (a.t * 1000.0) as u64);
                let names = |v: &Vault, k: &str, f: &str| of_kind(v, k, f).iter().map(|p| stem(p).to_string()).collect::<Vec<_>>();
                let mut peoples = names(&a.v, "culture", "Cultures");
                peoples.extend(names(&a.v, "creature", "Creatures"));
                self.rolled = meeting(&names(&a.v, "place", "Places"), &peoples, &names(&a.v, "faction", "Factions"), world::luck);
                a.sound(Sound::Choose);
            }
            2 => {
                let page = story(&a.v);
                let done = match a.v.note(STORY) {
                    None => a.v.create(STORY, page.as_bytes()).map_err(|e| e.to_string()),
                    Some(_) => {
                        if a.change(STORY, "The page is as it was.", |_| Some(page)) {
                            Ok(())
                        } else {
                            Err("it couldn't be written".into())
                        }
                    }
                };
                match done {
                    Ok(()) => {
                        a.renew();
                        a.sound(Sound::Saved);
                        a.open_note(STORY, None);
                    }
                    Err(e) => a.toasts.problem(format!("The page couldn't be saved: {e}")),
                }
            }
            3 => {
                let said: Vec<String> = self
                    .rolled
                    .iter()
                    .map(|(l, w)| format!("{l}: {}", if find(&a.v, w).is_some() { format!("[[{w}]]") } else { w.clone() }))
                    .collect();
                let start = "---\ntype: list\n---\nChance meetings worth keeping.\n\n## Kept\n";
                match a.note_line(ENCOUNTERS, "Kept", &format!("- {}", said.join(" · ")), start, "It's out of the list again.") {
                    Ok(()) => {
                        a.sound(Sound::Saved);
                        a.toasts.with("check", "Kept in Encounters, under Lore.", Act::None);
                    }
                    Err(e) => a.toasts.problem(e),
                }
            }
            n if (crate::causes::PICK..crate::causes::MARK).contains(&n) => crate::causes::choose(a, (n - crate::causes::PICK) as usize),
            n if (crate::causes::MARK..crate::causes::FILTER).contains(&n) => {
                crate::causes::mark(a, (n - crate::causes::MARK) as usize, self.filter)
            }
            n if n >= crate::causes::FILTER => {
                self.filter = (n - crate::causes::FILTER) as usize;
                self.body.scroll = Default::default();
                a.sound(Sound::Section);
            }
            100..=199 => {
                self.tab = ((n - 100) as usize).min(TABS.len() - 1);
                self.chosen = 0;
                self.body.scroll = Default::default();
            }
            n if n >= LOOK => {
                self.chosen = (n - LOOK) as usize;
                self.body.scroll = Default::default();
            }
            _ => {
                let by = n as i32 - 200 - 1000;
                let (first, last_year) = Self::years(&a.v);
                self.year = Some((self.year.unwrap_or(last_year) + by).clamp(first, last_year + 1000));
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        self.stirred = a.t;
        crate::pages::page_key(a, &mut self.body, p)
    }
}

/// The cultures and places to look at, in the list on the left.
const LOOK: u32 = 100_000;

impl WorldPage {
    fn draw_trade(&mut self, a: &mut App, top: f32, bottom: f32) {
        let (u, w, edge) = (a.u, a.g.w, a.edge());
        let text = font(a.m(13.0, 16.5)).lines(4).height(1.35);
        let Some(map) = a.v.map_picture() else {
            a.g.text("Choose or draw a map of your world first: World, then Map.", edge, top, text, w - edge * 2.0, QUIET);
            return;
        };
        let src = a.file_src(&map);
        if self.map.as_ref().is_none_or(|m| m.0 != src) && self.door.as_ref().is_none_or(|d| d.0 != src) {
            let (tx, rx) = mpsc::channel();
            let wake = a.wake.clone();
            let of = src.clone();
            std::thread::spawn(move || {
                let _ = tx.send(pixels(&of, 1600));
                wake();
            });
            self.door = Some((src, rx));
        }
        if let Some((name, rx)) = &self.door
            && let Ok(px) = rx.try_recv()
        {
            let name = name.clone();
            self.map = px.and_then(|px| at_once(&a.g, &px)).map(|p| (name, p));
            self.door = None;
        }
        let list = self.trades.get(a.v.rev, || {
            let v = &a.v;
            v.notes_in("World")
                .into_iter()
                .flat_map(|p| {
                    let value = v.note(&p).map(|n| prop_all(n, "trades")).unwrap_or_default();
                    let start = v.pin_of(&p);
                    routes(&value)
                        .into_iter()
                        .map(move |(to, goods)| {
                            let end = find(v, &to).and_then(|q| v.pin_of(&q));
                            (p.clone(), to, goods, start, end)
                        })
                        .collect::<Vec<_>>()
                })
                .collect()
        });
        let side = a.m(280.0, 360.0).min((w - edge * 2.0) * 0.4);
        let frame = r(edge, top, w - edge * 2.0 - side - 20.0 * u, bottom - top);
        let Some((_, pic)) = &self.map else {
            a.g.text("Reading the map…", edge, top, text, frame.w, QUIET);
            return;
        };
        let shown = a.g.whole(pic, frame, 1.0, (0.5, 0.0));
        let spot = |pin: (f32, f32)| (shown.x + shown.w * pin.0 / 100.0, shown.y + shown.h * pin.1 / 100.0);
        let moving = a.t - self.stirred < 20.0;
        let flow = a.t as f32 * 0.22;
        let mut unpinned: Vec<String> = vec![];
        for (i, (from, to, goods, start, end)) in list.iter().enumerate() {
            let (Some(s), Some(e)) = (*start, *end) else {
                let lost = if start.is_none() { stem(from).to_string() } else { to.clone() };
                if !unpinned.contains(&lost) {
                    unpinned.push(lost);
                }
                continue;
            };
            let (p0, p1) = (spot(s), spot(e));
            // A gentle bow, so routes there and back don't lie on each other.
            let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
            let c = ((p0.0 + p1.0) / 2.0 - dy * 0.16, (p0.1 + p1.1) / 2.0 + dx * 0.16);
            let on = |t: f32| {
                let q = 1.0 - t;
                (q * q * p0.0 + 2.0 * q * t * c.0 + t * t * p1.0, q * q * p0.1 + 2.0 * q * t * c.1 + t * t * p1.1)
            };
            let colour = paint_of(crate::wheel::from_hsv((i as f32 * 67.0 + 30.0) % 360.0, 0.55, 0.98));
            let mut before = on(0.0);
            for k in 1..=40 {
                let next = on(k as f32 / 40.0);
                a.g.line(before.0, before.1, next.0, next.1, 4.5 * u, rgba(0, 0, 0, 0.45));
                a.g.line(before.0, before.1, next.0, next.1, 2.2 * u, colour);
                before = next;
            }
            for k in 0..3 {
                let t = (flow + k as f32 / 3.0 + i as f32 * 0.13).fract();
                let p = on(t);
                a.g.block(r(p.0 - 4.0 * u, p.1 - 4.0 * u, 8.0 * u, 8.0 * u), 4.0 * u, white(0.95));
            }
            for p in [p0, p1] {
                a.g.block(r(p.0 - 5.0 * u, p.1 - 5.0 * u, 10.0 * u, 10.0 * u), 5.0 * u, colour);
            }
            if !goods.is_empty() {
                let mid = on(0.5);
                let t = font(a.m(11.5, 14.5)).weight(700).lines(1);
                let wd = a.g.wide(goods, t).min(shown.w * 0.4) + 14.0 * u;
                let tag = r(mid.0 - wd / 2.0, mid.1 - 11.0 * u, wd, 22.0 * u);
                a.g.block(tag, 11.0 * u, rgba(10, 12, 18, 0.85));
                a.g.text(goods, tag.x + 7.0 * u, tag.y + 3.0 * u, t, wd, colour);
            }
        }
        if moving && !list.is_empty() {
            a.ui.wake_at(a.t + 0.04);
        }
        let x = frame.right() + 20.0 * u;
        let mut y = top;
        if list.is_empty() {
            a.g.text("No routes yet. Add one between two places that have a pin on the map.", x, y, text, side, QUIET);
        }
        for (i, (from, to, goods, ..)) in list.iter().enumerate() {
            if y > bottom - 90.0 * u {
                a.g.text(&format!("and {} more", list.len() - i), x, y, text, side, QUIET);
                break;
            }
            let colour = paint_of(crate::wheel::from_hsv((i as f32 * 67.0 + 30.0) % 360.0, 0.55, 0.98));
            a.g.block(r(x, y + 7.0 * u, 10.0 * u, 10.0 * u), 5.0 * u, colour);
            a.g.text(
                &format!("{} → {to}", stem(from)),
                x + 18.0 * u,
                y,
                font(a.m(13.0, 17.0)).weight(600).lines(1),
                side - 18.0 * u,
                white(0.95),
            );
            a.g.text(goods, x + 18.0 * u, y + a.m(20.0, 26.0), font(a.m(12.0, 15.0)).lines(1), side - 18.0 * u, QUIET);
            y += a.m(46.0, 60.0);
        }
        if !unpinned.is_empty() {
            a.g.text(
                &format!("Not on the map yet, so not drawn: {}. Pin them under World, then Map.", unpinned.join(", ")),
                x,
                y + 8.0 * u,
                text,
                side,
                white(0.5),
            );
        }
    }

    fn draw_looks(&mut self, a: &mut App, top: f32, bottom: f32) {
        let (u, w, edge) = (a.u, a.g.w, a.edge());
        let (list, head) = self.looks_of(&a.v);
        let text = font(a.m(13.0, 16.5)).lines(8).height(1.4);
        if list.is_empty() {
            let what = if self.tab == 3 { "cultures" } else { "places" };
            a.g.text(&format!("Your world has no {what} yet."), edge, top, text, w, QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        self.chosen = self.chosen.min(list.len() - 1);
        let side = a.m(190.0, 250.0);
        let line = a.m(36.0, 46.0);
        let fit = (((bottom - top) / line).floor() as usize).max(3);
        let from = self.chosen.saturating_sub(fit / 2).min(list.len().saturating_sub(fit));
        for (row, i) in (from..list.len().min(from + fit)).enumerate() {
            let b = r(edge, top + row as f32 * line, side, line - 5.0 * u);
            let key = id(("look of", i));
            a.ui.put(&a.g, key, b, Act::Tell(LOOK + i as u32));
            a.g.block(
                b,
                10.0 * u,
                white(if i == self.chosen {
                    0.18
                } else if a.ui.lit(key) {
                    0.10
                } else {
                    0.03
                }),
            );
            a.ring(key, b, 10.0 * u);
            a.g.text(
                stem(&list[i]),
                b.x + 12.0 * u,
                b.y + (b.h - a.m(17.0, 22.0)) / 2.0,
                font(a.m(13.0, 16.5)).weight(600).lines(1),
                side - 20.0 * u,
                white(if i == self.chosen { 1.0 } else { 0.75 }),
            );
        }
        let path = list[self.chosen].clone();
        let x = edge + side + 24.0 * u;
        let wide = w - edge - x;
        let mut y = top;
        let said: String =
            a.v.note(&path)
                .map(|n| {
                    section(&n.text, head)
                        .iter()
                        .filter(|l| !l.contains("![["))
                        .map(|l| l.trim())
                        .filter(|l| !l.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
                .unwrap_or_default();
        a.g.text(stem(&path), x, y, font(a.m(20.0, 28.0)).bold().lines(1), wide * 0.6, white(1.0));
        a.ui.row = 5;
        let p = path.clone();
        let what = head.to_string();
        a.pill(
            id("write looks"),
            (x + a.g.wide(stem(&path), font(a.m(20.0, 28.0)).bold()).min(wide * 0.6) + 24.0 * u, y - 4.0 * u),
            "Write about it",
            Some("pencil"),
            a.m(150.0, 190.0),
            false,
            act(move |a| {
                let (p, what) = (p.clone(), what.clone());
                let f = Form::new("looks words", &format!("{what}: {}", stem(&p)), "Save").icon("pencil").field("A line or two", 4).save(
                    move |a, f| {
                        let said = f.text(0).trim().replace('\n', " ");
                        if said.is_empty() {
                            return Err("Write something first.".into());
                        }
                        a.note_line(&p, &what, &said, "", "The note is as it was.")?;
                        a.sound(Sound::Saved);
                        Ok(())
                    },
                );
                a.open(f);
            }),
        );
        y += a.m(42.0, 54.0);
        if self.tab == 3 {
            // The colours they wear.
            let colours = a.v.note(&path).map(|n| hex_colours(&prop_all(n, "colours"))).unwrap_or_default();
            let d = a.m(34.0, 44.0);
            for (i, c) in colours.iter().enumerate().take(12) {
                let b = r(x + i as f32 * (d + 8.0 * u), y, d, d);
                let key = id(("worn", i));
                let code = crate::colours::hex(*c);
                let copied = code.clone();
                a.ui.put(&a.g, key, b, act(move |a| a.copy_text(&copied, &copied)));
                a.g.block(b, d / 2.0, paint_of(*c));
                a.ring(key, b, d / 2.0);
            }
            let n = colours.len().min(12) as f32;
            let p = path.clone();
            a.pill(
                id("add colour"),
                (x + n * (d + 8.0 * u), y + (d - a.m(36.0, 46.0)) / 2.0),
                "Add a colour",
                Some("plus"),
                0.0,
                false,
                act(move |a| {
                    let p = p.clone();
                    a.open_picker("A colour they wear", [140, 60, 50], move |a, c| {
                        let code = crate::colours::hex(c);
                        let had = a.v.note(&p).map(|n| prop_all(n, "colours")).unwrap_or_default();
                        let value = if had.trim().is_empty() { code } else { format!("{had}, {code}") };
                        a.change(&p, "The colour is off again.", |t| Some(with_prop(t, "colours", Some(&value))));
                    });
                }),
            );
            y += d + 14.0 * u;
        }
        if said.is_empty() {
            a.g.text("Nothing written yet.", x, y, text, wide, white(0.45));
            y += a.m(26.0, 34.0);
        } else {
            y += a.g.text(&plain(&said), x, y, text, wide.min(820.0 * u), QUIET).1 + 12.0 * u;
        }
        let shots = pictures_under(&a.v, &path, head);
        let cell = a.m(150.0, 200.0);
        let gap = 10.0 * u;
        let across = ((wide + gap) / (cell + gap)).floor().max(1.0) as usize;
        for (i, s) in shots.iter().enumerate() {
            let b = r(x + (i % across) as f32 * (cell + gap), y + (i / across) as f32 * (cell + gap), cell, cell);
            if b.bottom() > bottom + 8.0 * u {
                break;
            }
            let key = id(("shot of", i));
            let p = s.clone();
            a.ui.put(&a.g, key, b, act(move |a| a.show_picture(&p)));
            a.art(&a.file_src(s), Size::Card, b, 12.0 * u, (0.5, 0.5));
            a.ring(key, b, 12.0 * u);
        }
        if shots.is_empty() {
            a.g.text("Add pictures with the button at the top, or drop them here.", x, y, text, wide, white(0.45));
        }
        a.draw_hints(&self.hints(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sections_and_lines() {
        let t = "---\ntype: character\n---\n## Who they are\n\nOld.\n\n## What they know\n\n- 612: The riots were staged\n\n## Other\n";
        assert_eq!(section(t, "What they know").iter().filter_map(|l| dated(l)).collect::<Vec<_>>(), [(612, "The riots were staged")]);
        let more = add_line(t, "What they know", "- 700: More");
        assert!(more.contains("staged\n- 700: More\n\n## Other"), "{more}");
        let new = add_line("Some words.\n", "What they know", "- 1: a");
        assert_eq!(new, "Some words.\n\n## What they know\n\n- 1: a\n");
    }
    #[test]
    fn years_routes_and_feasts() {
        assert_eq!((year_of("-300 to 0"), year_of("212 AW"), year_of("soon")), (Some(-300), Some(212), None));
        assert_eq!(
            routes("[[Highmere]]: wool; Port Sorrel: salt, iron"),
            [("Highmere".into(), "wool".into()), ("Port Sorrel".into(), "salt, iron".into())]
        );
        assert_eq!(months("Frost 30, Thaw"), [("Frost".into(), 30), ("Thaw".into(), 30)]);
        let f = feast("- 3 Frost: Lantern Night — every lamp is lit").unwrap();
        assert_eq!((f.day, f.month.as_str(), f.name.as_str(), f.what.as_str()), (3, "Frost", "Lantern Night", "every lamp is lit"));
    }
    #[test]
    fn a_meeting_uses_what_there_is() {
        let m = meeting(&["Highmere".into()], &[], &[], |_| 0);
        assert_eq!(m.iter().map(|x| x.0).collect::<Vec<_>>(), ["When", "Where", "What"]);
    }
}
