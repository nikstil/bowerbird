//! Looking over your notes and your world: what's loose, missing, forgotten or worth another look.
use crate::{
    app::*,
    base::*,
    gfx::*,
    pages::*,
    sounds::Sound,
    ui::*,
    vault::{Vault, in_parts, stem},
    worldly,
};
use std::collections::{BTreeMap, BTreeSet};

const PICK: u32 = 100;
const MOST_ROWS: usize = 200;
const AGAIN: u32 = 1;
const OTHER: u32 = 9;
const BACK: u32 = 2;
const ROW: u32 = 1000;

pub const REPORTS: [(&str, &str, bool); 19] = [
    ("Random note", "Something you wrote and may have forgotten.", false),
    ("Year ago today", "What you touched on this day before.", false),
    ("Orphan notes", "Notes nothing links to.", false),
    ("Unused attachments", "Pictures and files no note shows.", false),
    ("Largest notes", "The longest ones.", false),
    ("Recently changed", "What you touched lately.", false),
    ("Tag cloud", "Your tags, by how much you use them.", false),
    ("Conflict finder", "Copies left by syncing.", false),
    ("Grade tracker", "Marks and weights from your school notes.", false),
    ("Loose ends", "World notes nothing else in your world links to.", true),
    ("Missing pages", "Links in your world with no note yet.", true),
    ("Name maker", "New names that sound like yours.", true),
    ("Random passer-by", "A person made from your places and factions.", true),
    ("Glossary", "Your invented names, with what they are.", true),
    ("Gaps in time", "Long quiet stretches in your timeline.", true),
    ("Mentions", "Every sentence that names something.", true),
    ("Rumour of the day", "A half-heard line, made from your facts.", true),
    ("Quest hooks", "Trouble in your notes that could start a story.", true),
    ("Two of a kind", "Names a reader might mix up.", true),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub title: String,
    pub under: String,
    /// The note it opens, or a name to look up.
    pub open: Option<String>,
    pub name: Option<String>,
    /// It's a file, so it's shown in its folder instead of opened.
    pub file: bool,
}
fn row(title: impl Into<String>, under: impl Into<String>, open: Option<&str>) -> Row {
    // Sentences picked from notes keep their marks; they aren't wanted here.
    let title = title.into().replace("**", "").replace("__", "").replace("[[", "").replace("]]", "").replace('`', "");
    Row { title, under: under.into(), open: open.map(String::from), name: None, file: false }
}
/// Numbers that look random and repeat for the same seed.
pub struct Dice(pub u64);
impl Dice {
    pub fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n.max(1)
    }
}
fn world(v: &Vault) -> Vec<String> {
    v.notes_in("World")
}
fn sentences(text: &str) -> Vec<String> {
    let body = text.strip_prefix("---").and_then(|t| t.split_once("\n---")).map_or(text, |t| t.1);
    body.lines()
        .filter(|l| !l.trim_start().starts_with(['#', '|', '!', '`', '>']))
        .flat_map(|l| {
            plain(l.trim_start_matches(['-', '*', ' '])).split_inclusive(['.', '!', '?']).map(|s| s.trim().to_string()).collect::<Vec<_>>()
        })
        .filter(|s| s.split_whitespace().count() >= 5)
        .collect()
}
fn tags_of(text: &str) -> Vec<String> {
    let mut out = vec![];
    for w in text.split_whitespace() {
        if let Some(t) = w.strip_prefix('#')
            && t.chars().next().is_some_and(char::is_alphabetic)
        {
            let t: String = t.chars().take_while(|c| c.is_alphanumeric() || "-_/".contains(*c)).collect();
            if !(t.len() == 6 && t.chars().all(|c| c.is_ascii_hexdigit())) {
                out.push(t.to_lowercase());
            }
        }
    }
    out
}
/// Names made from the pairs of letters in the ones you have.
pub fn names(from: &[String], seed: u64, count: usize) -> Vec<String> {
    let mut next: BTreeMap<(char, char), Vec<char>> = BTreeMap::new();
    let mut starts = vec![];
    let known: BTreeSet<String> = from.iter().map(|n| n.to_lowercase()).collect();
    for word in from.iter().flat_map(|n| n.split(|c: char| !c.is_alphabetic())).filter(|w| w.chars().count() >= 3) {
        let c: Vec<char> = word.to_lowercase().chars().collect();
        starts.push((c[0], c[1]));
        for w in c.windows(3) {
            next.entry((w[0], w[1])).or_default().push(w[2]);
        }
        next.entry((c[c.len() - 2], c[c.len() - 1])).or_default().push('.');
    }
    let mut dice = Dice(seed.wrapping_add(17));
    let mut out: Vec<String> = vec![];
    for _ in 0..count * 60 {
        if out.len() >= count || starts.is_empty() {
            break;
        }
        let s = starts[dice.roll(starts.len())];
        let mut name = String::from_iter([s.0, s.1]);
        let mut at = s;
        while name.chars().count() < 11 {
            let Some(l) = next.get(&at) else { break };
            let c = l[dice.roll(l.len())];
            if c == '.' {
                break;
            }
            name.push(c);
            at = (at.1, c);
        }
        if name.chars().count() >= 4 && name.chars().any(|c| "aeiouy".contains(c)) && !known.contains(&name) {
            let mut c = name.chars();
            let name = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}
/// How many single changes turn one into the other.
#[cfg(test)]
fn apart(a: &str, b: &str) -> usize {
    steps(&a.to_lowercase().chars().collect::<Vec<_>>(), &b.to_lowercase().chars().collect::<Vec<_>>())
}
/// The same for words that are letters already, all in small ones.
fn steps(a: &[char], b: &[char]) -> usize {
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut last = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let keep = row[j + 1];
            row[j + 1] = (last + usize::from(x != y)).min(row[j] + 1).min(keep + 1);
            last = keep;
        }
    }
    row[b.len()]
}
/// (percent with its weight) from tables with "Mark" and "Weight" columns.
pub fn grades(text: &str) -> Vec<(String, f32, f32)> {
    let mut out = vec![];
    for t in crate::lore::data::tables(text, "") {
        let col = |name: &str| t.head.iter().position(|h| h.to_lowercase().contains(name));
        let (Some(m), Some(w)) = (col("mark").or_else(|| col("grade")).or_else(|| col("score")), col("weight")) else { continue };
        for r in &t.rows {
            let num = |s: &str| s.trim().trim_end_matches('%').replace(',', ".").parse::<f32>().ok();
            let weight = r.get(w).and_then(|s| num(s)).unwrap_or(0.0);
            let mark = r.get(m).and_then(|s| match s.split_once('/') {
                Some((a, b)) => Some(num(a)? / num(b)?.max(0.01) * 100.0),
                None => num(s),
            });
            out.push((r.first().cloned().unwrap_or_default(), mark.unwrap_or(-1.0), weight));
        }
    }
    out
}
const TROUBLE: [&str; 18] = [
    "war",
    "hate",
    "secret",
    "betray",
    "missing",
    "stole",
    "steal",
    "kill",
    "fear",
    "hunt",
    "revolt",
    "debt",
    "forbidden",
    "banned",
    "rival",
    "threat",
    "vanish",
    "exile",
];
pub fn report(v: &Vault, which: &str, now: i64, seed: u64, focus: &str) -> Vec<Row> {
    let mut dice = Dice(seed.wrapping_add(id(("report", which))));
    let notes: Vec<&String> = v.notes.keys().filter(|p| !p.starts_with("Templates/")).collect();
    let linked_to = |p: &str| v.links_to(p).iter().any(|from| from != p && !v.is_index(from));
    match which {
        "Random note" => {
            let long: Vec<&&String> = notes.iter().filter(|p| v.note(p).is_some_and(|n| n.text.len() > 120)).collect();
            (0..6.min(long.len())).map(|_| long[dice.roll(long.len())]).map(|p| row(stem(p), v.summary_of(p), Some(p))).collect()
        }
        "Year ago today" => {
            let (_, m, d) = civil(now);
            notes
                .iter()
                .filter(|p| {
                    v.note(p).is_some_and(|n| {
                        let (y2, m2, d2) = civil(n.time);
                        (m2, d2) == (m, d) && y2 < civil(now).0
                    }) || (p.starts_with("Daily/") && p.contains(&format!("-{m:02}-{d:02}")) && !p.contains(&iso(now)))
                })
                .map(|p| row(stem(p), v.summary_of(p), Some(p)))
                .collect()
        }
        "Orphan notes" => notes
            .iter()
            .filter(|p| !v.is_index(p) && !linked_to(p) && !p.starts_with("Daily/"))
            .map(|p| row(stem(p), (*p).clone(), Some(p)))
            .collect(),
        "Unused attachments" => {
            let mut used = BTreeSet::new();
            for (p, n) in &v.notes {
                for l in n.embeds.iter().chain(n.links.iter()) {
                    if let Some(f) = v.linked(l, p) {
                        used.insert(f);
                    }
                }
                for (_, values) in &n.props {
                    for val in values {
                        if let Some(f) = v.linked(val.trim_start_matches("[[").trim_end_matches("]]"), p) {
                            used.insert(f);
                        }
                    }
                }
            }
            v.files
                .keys()
                .filter(|f| {
                    !f.ends_with(".md") && !f.starts_with('.') && !f.ends_with(".base") && !f.ends_with(".canvas") && !used.contains(*f)
                })
                .map(|f| Row { file: true, ..row(f.rsplit('/').next().unwrap_or(f), f.clone(), Some(f)) })
                .collect()
        }
        "Largest notes" => {
            let mut l: Vec<(usize, &String)> =
                notes.iter().map(|p| (v.note(p).map_or(0, |n| n.text.split_whitespace().count()), *p)).collect();
            l.sort_by(|a, b| b.cmp(a));
            l.into_iter().take(30).map(|(w, p)| row(stem(p), format!("{w} words"), Some(p))).collect()
        }
        "Recently changed" => {
            let mut l: Vec<(i64, &String)> = notes.iter().map(|p| (v.note(p).map_or(0, |n| n.time), *p)).collect();
            l.sort_by(|a, b| b.cmp(a));
            l.into_iter().take(30).map(|(t, p)| row(stem(p), time_ago(t, now), Some(p))).collect()
        }
        "Tag cloud" => {
            let mut tags: BTreeMap<String, Vec<&String>> = BTreeMap::new();
            for p in &notes {
                let Some(n) = v.note(p) else { continue };
                let mut t = tags_of(&n.text);
                for (k, vals) in &n.props {
                    if k.eq_ignore_ascii_case("tags") {
                        t.extend(
                            vals.iter()
                                .flat_map(|x| x.split(','))
                                .map(|x| x.trim().trim_start_matches('#').to_lowercase())
                                .filter(|x| !x.is_empty()),
                        );
                    }
                }
                t.sort();
                t.dedup();
                for t in t {
                    tags.entry(t).or_default().push(p);
                }
            }
            let mut l: Vec<(usize, String, Vec<&String>)> = tags.into_iter().map(|(t, p)| (p.len(), t, p)).collect();
            l.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            l.into_iter()
                .map(|(n, t, p)| {
                    row(
                        format!("#{t}"),
                        format!("{}: {}", amount(n, "note"), p.iter().take(6).map(|p| stem(p)).collect::<Vec<_>>().join(", ")),
                        p.first().map(|s| s.as_str()),
                    )
                })
                .collect()
        }
        "Conflict finder" => v
            .files
            .keys()
            .filter(|f| {
                let l = f.to_lowercase();
                l.contains("conflict") || l.contains("sync-conflict") || l.contains("_case conflict")
            })
            .map(|f| row(f.rsplit('/').next().unwrap_or(f), f.clone(), f.ends_with(".md").then_some(f)))
            .collect(),
        "Grade tracker" => {
            let mut out = vec![];
            for p in notes.iter().filter(|p| p.starts_with("School/")) {
                let g = grades(&v.note(p).map_or_else(String::new, |n| n.text.clone()));
                if g.is_empty() {
                    continue;
                }
                let done: f32 = g.iter().filter(|g| g.1 >= 0.0).map(|g| g.2).sum();
                let got: f32 = g.iter().filter(|g| g.1 >= 0.0).map(|g| g.1 * g.2).sum();
                let all: f32 = g.iter().map(|g| g.2).sum();
                let average = if done > 0.0 { got / done } else { 0.0 };
                let mut under = format!("{average:.0}% so far, on {done:.0} of {all:.0} weight");
                for pass in [50.0, 70.0] {
                    let left = all - done;
                    if left > 0.0 {
                        let need = (pass * all - got) / left;
                        under += &format!(" · {pass:.0}% needs {:.0}% on the rest", need.max(0.0));
                    }
                }
                out.push(row(stem(p), under, Some(p)));
            }
            out
        }
        "Loose ends" => {
            let w = world(v);
            w.iter()
                .filter(|p| !v.is_index(p) && !v.links_to(p).iter().any(|f| f != *p && f.starts_with("World/") && !v.is_index(f)))
                .map(|p| row(stem(p), v.summary_of(p), Some(p)))
                .collect()
        }
        "Missing pages" => {
            let mut missing: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for p in world(v) {
                let Some(n) = v.note(&p) else { continue };
                for l in &n.links {
                    if v.linked(l, &p).is_none() && !l.is_empty() {
                        missing.entry(l.split(['|', '#']).next().unwrap_or(l).to_string()).or_default().push(p.clone());
                    }
                }
            }
            missing
                .into_iter()
                .map(|(name, from)| {
                    row(
                        name,
                        format!("Linked from {}", from.iter().map(|p| stem(p)).collect::<Vec<_>>().join(", ")),
                        from.first().map(String::as_str),
                    )
                })
                .collect()
        }
        "Name maker" => {
            let from: Vec<String> = world(v).iter().filter(|p| !v.is_index(p)).map(|p| stem(p).to_string()).collect();
            names(&from, seed, 24).into_iter().map(|n| row(n, "Press to copy", None)).collect()
        }
        "Random passer-by" => {
            let from: Vec<String> = world(v).iter().filter(|p| !v.is_index(p)).map(|p| stem(p).to_string()).collect();
            let places = worldly::of_kind(v, "place", "Places");
            let factions = worldly::of_kind(v, "faction", "Factions");
            let peoples = worldly::of_kind(v, "culture", "Cultures");
            let work = [
                "courier",
                "street cook",
                "mechanic",
                "clerk",
                "smuggler",
                "teacher",
                "guard",
                "salvager",
                "broker",
                "student",
                "healer",
                "singer",
            ];
            let manner = [
                "tired but kind",
                "always counting",
                "quick to laugh",
                "watching the exits",
                "proud of their work",
                "owes someone money",
                "hums while thinking",
                "never sits with their back to a door",
            ];
            let made = names(&from, seed, 6);
            made.into_iter()
                .map(|n| {
                    let mut said = vec![format!("A {}", work[dice.roll(work.len())])];
                    if !peoples.is_empty() {
                        said.push(format!("of the {}", stem(&peoples[dice.roll(peoples.len())])));
                    }
                    if !places.is_empty() {
                        said.push(format!("from {}", stem(&places[dice.roll(places.len())])));
                    }
                    let mut under = said.join(" ") + &format!(", {}.", manner[dice.roll(manner.len())]);
                    if !factions.is_empty() && dice.roll(2) == 0 {
                        under += &format!(" Keeps quiet about {}.", stem(&factions[dice.roll(factions.len())]));
                    }
                    row(n, under, None)
                })
                .collect()
        }
        "Glossary" => {
            let mut l: Vec<Row> = world(v).iter().filter(|p| !v.is_index(p)).map(|p| row(stem(p), v.summary_of(p), Some(p))).collect();
            l.sort_by_key(|r| r.title.to_lowercase());
            l
        }
        "Gaps in time" => {
            let mut years: Vec<(i64, String)> =
                crate::causes::events(v).iter().filter_map(|e| Some((e.year? as i64, e.name.clone()))).collect();
            years.sort();
            let mut gaps: Vec<(i64, String, String)> = years
                .windows(2)
                .map(|w| (w[1].0 - w[0].0, format!("{} to {}", w[0].0, w[1].0), format!("Between {} and {}", w[0].1, w[1].1)))
                .collect();
            gaps.sort_by(|a, b| b.0.cmp(&a.0));
            gaps.into_iter().filter(|g| g.0 > 0).take(20).map(|g| row(format!("{} years · {}", g.0, g.1), g.2, None)).collect()
        }
        "Mentions" if focus.is_empty() => {
            let mut l: Vec<String> = world(v).iter().filter(|p| !v.is_index(p)).map(|p| stem(p).to_string()).collect();
            l.sort();
            l.into_iter().map(|n| Row { name: Some(n.clone()), ..row(n, "Press to see where it's named", None) }).collect()
        }
        "Mentions" => {
            let want = focus.to_lowercase();
            let mut l = in_parts(&notes, 50, |notes| {
                (notes.iter().filter(|p| stem(p).to_lowercase() != want))
                    .filter_map(|p| Some((p, v.note(p)?)))
                    .flat_map(|(p, n)| {
                        let l = sentences(&n.text).into_iter().filter(|s| s.to_lowercase().contains(&want));
                        l.map(|s| row(s, stem(p), Some(p))).collect::<Vec<_>>()
                    })
                    .take(80)
                    .collect()
            });
            l.truncate(80);
            l
        }
        "Rumour of the day" | "Quest hooks" => {
            let found: Vec<(String, String)> = in_parts(&world(v), 50, |l| {
                let mut found = vec![];
                for (p, n) in l.iter().filter_map(|p| Some((p, v.note(p)?))) {
                    for s in sentences(&n.text) {
                        let low = s.to_lowercase();
                        let troubled = low.split(|c: char| !c.is_alphabetic()).any(|w| TROUBLE.iter().any(|t| w.starts_with(t)));
                        if which == "Rumour of the day" || troubled {
                            found.push((s, p.clone()));
                        }
                    }
                }
                found
            });
            if found.is_empty() {
                return vec![];
            }
            let starts =
                ["They say", "Word in the tunnels:", "A courier swears", "Nobody will say it upstairs, but", "Heard at the market:"];
            let n = if which == "Quest hooks" { 12 } else { 5 };
            (0..n.min(found.len()))
                .map(|_| {
                    let (s, p) = &found[dice.roll(found.len())];
                    let title = if which == "Quest hooks" { s.clone() } else { format!("{} “{s}”", starts[dice.roll(starts.len())]) };
                    row(title, stem(p), Some(p))
                })
                .collect()
        }
        "Two of a kind" => {
            let all: Vec<String> = world(v).into_iter().filter(|p| !v.is_index(p)).collect();
            let first = |s: &str| s.trim_start_matches("The ").chars().take(4).collect::<String>().to_lowercase();
            let names: Vec<(&str, Vec<char>, String)> =
                all.iter().map(|p| stem(p)).map(|n| (n, n.to_lowercase().chars().collect(), first(n))).collect();
            // Every name is held against every other one: a thousand of them make half a million pairs.
            let order: Vec<usize> = (0..all.len()).collect();
            in_parts(&order, 80, |l| {
                let mut out = vec![];
                for &i in l {
                    let (x, xs, xf) = &names[i];
                    for (y, ys, yf) in names[i + 1..].iter().filter(|_| x.len() > 3) {
                        if xf != yf && xs.len().abs_diff(ys.len()) > 2 {
                            continue;
                        }
                        let d = steps(xs, ys);
                        if d <= 2 || (xf == yf && d < x.len().max(y.len()) / 2) {
                            let said = if d == 0 { "The same letters".into() } else { format!("{} apart", amount(d, "letter")) };
                            out.push(row(format!("{x} and {y}"), said, Some(&all[i])));
                        }
                    }
                }
                out
            })
        }
        _ => vec![],
    }
}
pub struct ReportsPage {
    on: usize,
    seed: u64,
    focus: String,
    rows: Vec<Row>,
    built: Option<(usize, u64, String, u64)>,
    body: Body,
}
impl ReportsPage {
    pub fn new(which: Option<&str>, seed: u64) -> ReportsPage {
        let on = which.and_then(|w| REPORTS.iter().position(|r| r.0 == w)).unwrap_or(0);
        ReportsPage { on, seed, focus: String::new(), rows: vec![], built: None, body: Default::default() }
    }
}
impl View for ReportsPage {
    fn name(&self) -> &'static str {
        "reports"
    }
    fn state(&self) -> String {
        format!(
            "{}: {} rows; {}",
            REPORTS[self.on].0,
            self.rows.len(),
            self.rows.iter().take(3).map(|r| r.title.clone()).collect::<Vec<_>>().join(", ")
        )
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Open"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let want = (self.on, self.seed, self.focus.clone(), a.v.rev);
        if self.built.as_ref() != Some(&want) {
            self.rows = report(&a.v, REPORTS[self.on].0, a.now, self.seed, &self.focus);
            // A list thousands long is no use to anyone, and slow to lay out.
            let more = self.rows.len().saturating_sub(MOST_ROWS);
            if more > 0 {
                self.rows.truncate(MOST_ROWS);
                self.rows.push(row(format!("And {more} more."), "", None));
            }
            self.built = Some(want);
        }
        let mut buttons = vec![(Some("repeat"), "Again".to_string(), Act::Tell(AGAIN))];
        if !self.focus.is_empty() {
            buttons.push((Some("arrow-left"), "All names".to_string(), Act::Tell(BACK)));
        }
        let (icon, label) = if REPORTS[self.on].2 { ("file-text", "Your notes") } else { ("globe", "Your world") };
        buttons.push((Some(icon), label.to_string(), Act::Tell(OTHER)));
        let title = if REPORTS[self.on].2 { "Your world, looked over" } else { "Your notes, looked over" };
        let about = if self.focus.is_empty() { REPORTS[self.on].1.to_string() } else { format!("Where {} is named.", self.focus) };
        let y = a.page_head(title, &about, buttons);
        let wide = w - edge * 2.0;
        let world_side = REPORTS[self.on].2;
        let mine: Vec<(usize, String)> =
            REPORTS.iter().enumerate().filter(|r| r.1.2 == world_side).map(|(i, r)| (i, r.0.to_string())).collect();
        let on = mine.iter().position(|m| m.0 == self.on).unwrap_or(0);
        let labels: Vec<String> = mine.iter().map(|m| m.1.clone()).collect();
        let y = crate::lore::pages::chips(a, "report", edge, y, wide, &labels, on, PICK + if world_side { 50 } else { 0 }, 3);
        a.ui.fallback = id(("page button", 0));
        let wide = wide.min(1200.0 * u);
        if self.rows.is_empty() {
            a.g.text("Nothing here. That's often a good thing.", edge, y + 10.0 * u, font(a.m(15.0, 20.0)), wide, QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let mut cy = y - at;
        let title_font = font(a.m(14.0, 18.0)).weight(700).lines(2);
        let small = font(a.m(12.5, 16.0)).lines(2);
        for (i, r_) in self.rows.iter().enumerate() {
            let th = a.g.words(&r_.title, title_font, wide - 32.0 * u).h;
            let uh = if r_.under.is_empty() { 0.0 } else { a.g.words(&r_.under, small, wide - 32.0 * u).h + 4.0 * u };
            let each = th + uh + 18.0 * u;
            let card = r(edge, cy, wide, each);
            let key = id(("report row", i));
            a.ui.row = 20 + i as u32;
            a.ui.put(&a.g, key, card, Act::Tell(ROW + i as u32));
            self.body.at(key, cy - (y - at), cy - (y - at) + each + 6.0 * u);
            if cy < h && card.bottom() > y - each {
                a.g.block(card, 10.0 * u, white(if a.ui.lit(key) { 0.12 } else { 0.05 }));
                a.g.text(&r_.title, card.x + 16.0 * u, cy + 9.0 * u, title_font, wide - 32.0 * u, white(0.97));
                if !r_.under.is_empty() {
                    a.g.text(&r_.under, card.x + 16.0 * u, cy + 13.0 * u + th, small, wide - 32.0 * u, QUIET);
                }
                a.ring(key, card, 10.0 * u);
            }
            cy += each + 6.0 * u;
        }
        let all = cy + at - y;
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            AGAIN => {
                self.seed = self.seed.wrapping_add(1);
                a.sound(Sound::Tick);
            }
            OTHER => {
                let side = !REPORTS[self.on].2;
                self.on = REPORTS.iter().position(|r| r.2 == side).unwrap_or(0);
                self.focus.clear();
                self.body = Default::default();
                a.sound(Sound::Tick);
            }
            BACK => {
                self.focus.clear();
                self.body = Default::default();
            }
            n if n >= ROW => {
                let Some(r) = self.rows.get((n - ROW) as usize).cloned() else { return };
                if let Some(name) = r.name {
                    self.focus = name;
                    self.body = Default::default();
                    a.sound(Sound::Select);
                } else if let Some(p) = r.open.as_ref().filter(|_| r.file) {
                    a.sound(Sound::Select);
                    let f = a.v.full(p);
                    a.os.reveal(&f);
                } else if let Some(p) = r.open {
                    a.sound(Sound::Select);
                    a.open_note(&p, None);
                } else {
                    a.copy_text(&r.title, "it");
                }
            }
            n if n >= PICK => {
                let k = (n - PICK) as usize;
                let (world_side, k) = (k >= 50, k % 50);
                if let Some((i, _)) = REPORTS.iter().enumerate().filter(|r| r.1.2 == world_side).nth(k) {
                    self.on = i;
                    self.focus.clear();
                    self.body = Default::default();
                    a.sound(Sound::Tick);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_likeness_and_grades() {
        let from: Vec<String> = ["Highmere", "Sorrel", "Frostgate", "Tamori", "Ysolde", "Merrow"].iter().map(|s| s.to_string()).collect();
        let n = names(&from, 5, 8);
        assert!(!n.is_empty() && n.iter().all(|x| !from.contains(x) && x.chars().next().unwrap().is_uppercase()));
        assert_eq!(names(&from, 5, 8), n);
        assert_eq!(apart("Merrow", "Marrow"), 1);
        assert_eq!(apart("abc", ""), 3);
        let g = grades("| Piece | Mark | Weight |\n| --- | --- | --- |\n| Essay | 62% | 40 |\n| Exam | 15/20 | 60 |\n| Crit |  | 0 |\n");
        assert_eq!((g[0].1, g[1].1, g[1].2), (62.0, 75.0, 60.0));
        assert_eq!(tags_of("a #Design-1 b #24345e #1 ## h"), ["design-1"]);
    }
}
