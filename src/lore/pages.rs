//! The tier ladder, spell lab, lineage table, faction web and "pull one thread".
use super::data::{self, Entry, Table};
use crate::{
    app::*,
    base::{Worked, fold},
    causes,
    gfx::*,
    pages::*,
    sounds::Sound,
    ui::*,
    vault::*,
    worldly,
};
use std::collections::BTreeSet;

const OPEN: u32 = 1000;
/// (Far above the others: lists in a large world are long.)
const PICK: u32 = 1_000_000;

fn hint_back() -> Vec<(Cap, &'static str)> {
    vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
}
fn nothing(a: &mut App, y: f32, text: &str) {
    let (u, w, edge) = (a.u, a.g.w, a.edge());
    a.g.text(text, edge, y, font(a.m(15.0, 20.0)).lines(4), (w - edge * 2.0).min(900.0 * u), QUIET);
}
/// A row of choices; gives back where the next thing goes.
#[allow(clippy::too_many_arguments)]
pub fn chips(a: &mut App, key: &str, x: f32, mut y: f32, wide: f32, list: &[String], on: usize, msg: u32, row: u32) -> f32 {
    let (u, high) = (a.u, a.m(32.0, 46.0));
    let mut at = x;
    a.ui.row = row;
    for (i, label) in list.iter().enumerate() {
        let bw = a.pill_width(label, false);
        if at + bw > x + wide && at > x {
            at = x;
            y += high + 7.0 * u;
            a.ui.row += 1;
        }
        a.small(id((key, i)), r(at, y, bw, high), label, None, i == on, Act::Tell(msg + i as u32));
        at += bw + 7.0 * u;
    }
    y + high + 14.0 * u
}
/// The same for a list that can get long. Only as many as fit in three rows stand there, the chosen one among them, and the last one
/// shows them all, with a search.
#[allow(clippy::too_many_arguments)]
pub fn many_chips(
    a: &mut App,
    key: &'static str,
    x: f32,
    y: f32,
    wide: f32,
    list: &[String],
    on: usize,
    msg: u32,
    row: u32,
    title: &'static str,
) -> f32 {
    if list.len() <= 12 {
        return chips(a, key, x, y, wide, list, on, msg, row);
    }
    let (u, high) = (a.u, a.m(32.0, 46.0));
    let all = format!("All {}…", list.len());
    // How many fit, with room for the button at the end.
    let last = a.pill_width(&all, false) + 7.0 * u;
    let widths = |a: &App, n: usize| a.pill_width(&list[n], false) + 7.0 * u;
    let fit = |a: &App, from: usize| {
        let (mut at, mut line, mut n) = (0.0, 0, from);
        while n < list.len() {
            let w = widths(a, n);
            if at + w > wide && at > 0.0 {
                (at, line) = (0.0, line + 1);
            }
            if line > 2 || line == 2 && at + w + last > wide {
                break;
            }
            at += w;
            n += 1;
        }
        n
    };
    let mut from = 0;
    let mut to = fit(a, 0);
    if to == list.len() {
        return chips(a, key, x, y, wide, list, on, msg, row);
    }
    if on >= to {
        from = on.saturating_sub(2);
        to = fit(a, from);
    }
    let (mut at, mut y) = (x, y);
    a.ui.row = row;
    for (i, label) in list.iter().enumerate().take(to).skip(from) {
        let bw = a.pill_width(label, false);
        if at + bw > x + wide && at > x {
            at = x;
            y += high + 7.0 * u;
            a.ui.row += 1;
        }
        a.small(id((key, i)), r(at, y, bw, high), label, None, i == on, Act::Tell(msg + i as u32));
        at += bw + 7.0 * u;
    }
    let bw = a.pill_width(&all, false);
    if at + bw > x + wide && at > x {
        at = x;
        y += high + 7.0 * u;
        a.ui.row += 1;
    }
    let names = list.to_vec();
    a.small(id((key, "all")), r(at, y, bw, high), &all, None, false, act(move |a| a.choose_chip(title, &names, msg)));
    y + high + 14.0 * u
}
impl App {
    /// All of a long row of choices, with a search. The page that's open hears which one it is.
    fn choose_chip(&mut self, title: &'static str, names: &[String], msg: u32) {
        let names = names.to_vec();
        self.open(
            crate::boxes::Chooser::new("chips", title, 960.0, (296.0, 52.0), move |_, find| {
                let words = fold(find);
                let hit = |n: &&(usize, &String)| words.is_empty() || fold(n.1).contains(&words);
                let of = |(i, n): (usize, &String)| crate::boxes::Cell {
                    key: id(("chip", i)),
                    title: n.clone(),
                    icon: "circle-dot",
                    act: act(move |a| {
                        a.close(false);
                        a.later.push((Act::Tell(msg + i as u32), false));
                    }),
                    ..Default::default()
                };
                names.iter().enumerate().collect::<Vec<_>>().iter().filter(hit).take(200).map(|x| of(*x)).collect()
            })
            .filter("Search"),
        );
    }
}

/* ---------- The tier ladder ---------- */

/// The table of tiers in the world's notes.
fn tiers(v: &crate::vault::Vault) -> Option<Table> {
    data::find_table(v, |t| t.head.first().is_some_and(|h| h.to_lowercase().starts_with("tier")) && t.rows.len() > 2)
}
#[derive(Default)]
pub struct LadderPage {
    read: bool,
    table: Option<Table>,
    people: Vec<Entry>,
    open: Option<usize>,
    body: Body,
    shown: Vec<String>,
}
impl LadderPage {
    fn load(&mut self, a: &App) {
        self.read = true;
        self.table = tiers(&a.v);
        self.people = data::entries(&a.v, "character", "Characters").into_iter().filter(|e| e.tier.is_some()).collect();
    }
}
impl View for LadderPage {
    fn name(&self) -> &'static str {
        "ladder"
    }
    fn state(&self) -> String {
        let rungs = self.table.as_ref().map_or(0, |t| t.rows.len());
        format!(
            "{rungs} rungs; {}",
            self.people.iter().map(|p| format!("{} {}", p.name, p.tier.unwrap_or(0))).collect::<Vec<_>>().join(", ")
        )
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        hint_back()
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn changed(&mut self, _a: &mut App) {
        self.read = false;
    }
    fn draw(&mut self, a: &mut App) {
        if !self.read {
            self.load(a);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut y = a.page_head("Tier ladder", "", vec![]);
        a.ui.fallback = id(("page button", 0));
        let Some(table) = self.table.clone() else {
            nothing(
                a,
                y,
                "No tier table yet. A note in your World with a table whose first column is “Tier” becomes the ladder, and characters with a tier stand on it.",
            );
            a.draw_hints(&self.hints(a));
            return;
        };
        let wide = w - edge * 2.0;
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let mut top = y - at + 4.0 * u;
        self.shown.clear();
        let bracket = table.head.get(1).is_some();
        // The highest rung is on top.
        let mut order: Vec<usize> = (0..table.rows.len()).collect();
        order.sort_by_key(|&i| std::cmp::Reverse(data::range(&table.rows[i][0]).map_or(0, |r| r.0)));
        let count = order.len();
        for (place, &i) in order.iter().enumerate() {
            let row = &table.rows[i];
            let range = data::range(&row[0]);
            let here: Vec<&Entry> =
                self.people.iter().filter(|p| range.is_some_and(|r| p.tier.is_some_and(|t| t >= r.0 && t <= r.1))).collect();
            let open = self.open == Some(i);
            let detail = if open { table.head.len().saturating_sub(2) as f32 * a.m(40.0, 52.0) + 8.0 * u } else { 0.0 };
            let each = a.m(64.0, 84.0) + detail;
            // Rungs narrow towards the top, like a ladder seen from below.
            let inset = (count - 1 - place) as f32 / count.max(2) as f32 * 0.0;
            let card = r(edge + inset, top, wide - inset * 2.0, each);
            let key = id(("rung", i));
            a.ui.row = 5 + place as u32 * 3;
            a.ui.put(&a.g, key, r(card.x, card.y, card.w, a.m(64.0, 84.0)), Act::Tell(PICK + i as u32));
            self.body.at(key, card.y - (y - at), card.y - (y - at) + each);
            let heat = (count - 1 - place) as f32 / (count.max(2) - 1) as f32;
            a.g.block(card, 12.0 * u, white(if a.ui.lit(key) { 0.11 } else { 0.05 }));
            a.g.block(r(card.x, card.y, 6.0 * u, each), 3.0 * u, accent(0.25 + 0.75 * heat));
            a.g.text(
                &data::plain(&row[0]),
                card.x + 22.0 * u,
                card.y + a.m(11.0, 15.0),
                font(a.m(24.0, 32.0)).bold(),
                190.0 * u,
                white(0.98),
            );
            if bracket {
                a.g.text(&data::plain(&row[1]), card.x + 22.0 * u, card.y + a.m(41.0, 55.0), font(a.m(12.5, 16.0)), 190.0 * u, accent(1.0));
            }
            // Who stands here.
            let mut px = card.right() - 12.0 * u;
            let chip_h = a.m(30.0, 44.0);
            for p in here.iter().take(6) {
                let bw = a.pill_width(&p.name, false);
                px -= bw;
                if px < card.x + card.w * 0.52 {
                    break;
                }
                a.ui.row = 6 + place as u32 * 3;
                let n = self.shown.len() as u32;
                self.shown.push(p.path.clone());
                a.small(
                    id(("on rung", n)),
                    r(px, card.y + (a.m(64.0, 84.0) - chip_h) / 2.0, bw, chip_h),
                    &p.name,
                    None,
                    false,
                    Act::Tell(OPEN + n),
                );
                px -= 8.0 * u;
            }
            if let Some(what) = row.get(2) {
                let tx = card.x + 230.0 * u;
                let room = (px - tx - 10.0 * u).max(100.0 * u);
                a.g.text(&data::plain(what), tx, card.y + a.m(13.0, 17.0), font(a.m(13.5, 17.0)).lines(2), room, white(0.82));
            }
            if open {
                let mut dy = card.y + a.m(64.0, 84.0);
                for (k, head) in table.head.iter().enumerate().skip(2) {
                    a.g.text(head, card.x + 22.0 * u, dy + 3.0 * u, font(a.m(11.5, 15.0)).weight(700), 200.0 * u, QUIET);
                    a.g.text(
                        &data::plain(&row[k]),
                        card.x + 230.0 * u,
                        dy,
                        font(a.m(13.0, 17.0)).lines(2),
                        card.w - 250.0 * u,
                        white(0.92),
                    );
                    dy += a.m(40.0, 52.0);
                }
            }
            a.ring(key, card, 12.0 * u);
            top += each + 8.0 * u;
        }
        let all = top + at - y;
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
        y += 0.0;
        let _ = y;
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= PICK {
            let i = (n - PICK) as usize;
            self.open = (self.open != Some(i)).then_some(i);
            a.sound(Sound::Tick);
        } else if n >= OPEN
            && let Some(p) = self.shown.get((n - OPEN) as usize).cloned()
        {
            a.open_note(&p, None);
        }
    }
}

/* ---------- The spell lab ---------- */

/// How bad a burn is, from the share of the energy that went wrong.
pub const STAGES: [(f32, &str); 5] = [
    (0.0, "Clean. Nothing is felt."),
    (0.03, "A metallic taste and a headache."),
    (0.12, "Burst vessels in the eyes. Stop now."),
    (0.3, "Lasting nerve damage."),
    (0.6, "Fatal."),
];
const DENSITY: [(&str, f32); 4] = [("Thin air", 0.35), ("Ordinary", 1.0), ("Rich", 2.2), ("On a rift", 5.0)];
const REACH: [(&str, f32); 4] = [("A spark", 0.05), ("A person", 1.5), ("A room", 40.0), ("A street", 900.0)];
const RULES: &str = "World/Lore/Spell rules.md";

/// Energy out and the share of it that burns the caster.
pub fn cast(vars: u32, fidelity: f32, density: f32, volume: f32) -> (f32, f32) {
    let load = (vars.max(1) as f32 / 4.0).powf(1.5);
    let energy = fidelity * density * volume * vars.max(1) as f32;
    let burn = ((1.0 - fidelity) * load).min(1.0);
    (energy, burn)
}
/// "- 12: Burst vessels" lines under "## Burn": the percentage where each stage begins.
pub fn stages_in(text: &str) -> Vec<(f32, String)> {
    let mut out: Vec<(f32, String)> = worldly::section(text, "Burn")
        .iter()
        .filter_map(|l| {
            let l = l.trim().strip_prefix('-')?.trim();
            let (n, what) = l.split_once(':')?;
            Some((n.trim().trim_end_matches('%').parse::<f32>().ok()? / 100.0, what.trim().to_string()))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
pub struct SpellPage {
    vars: u32,
    fidelity: usize,
    density: usize,
    reach: usize,
    body: Body,
    /// The world's own ladder and stages of burn, until a note changes.
    ladder: Worked<u64, Option<Table>>,
    mine: Worked<u64, Vec<(f32, String)>>,
}
impl Default for SpellPage {
    fn default() -> Self {
        SpellPage {
            vars: 3,
            fidelity: 5,
            density: 1,
            reach: 1,
            body: Default::default(),
            ladder: Default::default(),
            mine: Default::default(),
        }
    }
}
const FIDELITY: [f32; 7] = [0.5, 0.7, 0.8, 0.88, 0.93, 0.97, 0.995];
impl SpellPage {
    fn values(&self) -> (f32, f32) {
        cast(self.vars, FIDELITY[self.fidelity], DENSITY[self.density].1, REACH[self.reach].1)
    }
}
impl View for SpellPage {
    fn name(&self) -> &'static str {
        "spell"
    }
    fn state(&self) -> String {
        let (e, burn) = self.values();
        format!("{} variables; energy {e:.1}; burn {:.0}%", self.vars, burn * 100.0)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        hint_back()
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let stages = self.mine.get(a.v.rev, || {
            let own = a.v.note(RULES).map(|n| stages_in(&n.text)).filter(|s| !s.is_empty());
            own.unwrap_or_else(|| STAGES.iter().map(|s| (s.0, s.1.to_string())).collect())
        });
        let label = if a.v.note(RULES).is_some() { "Open my rules" } else { "Write my own rules" };
        let y = a.page_head("Spell lab", "", vec![(Some("file-text"), label.to_string(), Act::Tell(OPEN))]);
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        let two = wide > a.m(900.0, 1300.0);
        let left = if two { wide * 0.55 } else { wide };
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let mut cy = y - at;
        let names = |l: &[(&str, f32)]| l.iter().map(|x| x.0.to_string()).collect::<Vec<_>>();
        let blocks: [(&str, Vec<String>, usize, u32); 4] = [
            (
                "Live variables",
                (1..=16)
                    .map(|n| match n {
                        15 => "Super".to_string(),
                        16 => "Arcane".to_string(),
                        n => n.to_string(),
                    })
                    .collect(),
                self.vars as usize - 1,
                PICK,
            ),
            (
                "How exact the caster is",
                FIDELITY.iter().map(|f| format!("{}%", (f * 1000.0).round() / 10.0)).collect(),
                self.fidelity,
                PICK + 100,
            ),
            ("What's in the air", names(&DENSITY), self.density, PICK + 200),
            ("What it reaches", names(&REACH), self.reach, PICK + 300),
        ];
        for (n, (title, list, on, msg)) in blocks.iter().enumerate() {
            a.g.text(title, edge, cy, font(a.m(13.0, 17.0)).weight(700), left, QUIET);
            cy += a.m(24.0, 32.0);
            cy = chips(a, title, edge, cy, left, list, *on, *msg, 5 + n as u32 * 4);
        }
        let (energy, burn) = self.values();
        let x = if two { edge + left + 30.0 * u } else { edge };
        let rw = if two { wide - left - 30.0 * u } else { wide };
        let top = if two { y - at } else { cy };
        let ladder = self.ladder.get(a.v.rev, || tiers(&a.v));
        let tier = (*ladder)
            .as_ref()
            .and_then(|t| t.rows.iter().find(|r| data::range(&r[0]).is_some_and(|g| self.vars >= g.0 && self.vars <= g.1)));
        let card = r(x, top, rw, a.m(330.0, 420.0));
        a.g.block(card, 16.0 * u, night(0.45));
        let tx = card.x + 22.0 * u;
        let room = card.w - 44.0 * u;
        let rung = tier.map_or_else(
            || format!("Tier {}", self.vars),
            |t| format!("Tier {} · {}", self.vars, t.get(1).map(|s| data::plain(s)).unwrap_or_default()),
        );
        a.g.text(&rung, tx, card.y + 18.0 * u, font(a.m(16.0, 21.0)).weight(700), room, accent(1.0));
        if let Some(what) = tier.and_then(|t| t.get(3).or_else(|| t.get(2))) {
            a.g.text(&data::plain(what), tx, card.y + a.m(44.0, 56.0), font(a.m(13.0, 17.0)).lines(3), room, white(0.85));
        }
        let by = card.y + a.m(120.0, 152.0);
        a.g.text(
            &if energy < 10.0 { format!("{energy:.1}") } else { format!("{energy:.0}") },
            tx,
            by,
            font(a.m(46.0, 58.0)).bold().digits(),
            room,
            white(0.99),
        );
        a.g.text("energy released", tx, by + a.m(56.0, 70.0), font(a.m(12.0, 16.0)), room, QUIET);
        let bar = r(tx, by + a.m(90.0, 112.0), room, 10.0 * u);
        a.g.block(bar, 5.0 * u, white(0.12));
        let hot = rgba(255, (190.0 - burn * 150.0) as u8, 90, 1.0);
        a.g.block(r(bar.x, bar.y, (bar.w * burn).max(6.0 * u), bar.h), 5.0 * u, hot);
        let stage = stages.iter().rev().find(|s| burn >= s.0).map_or("", |s| s.1.as_str());
        a.g.text(&format!("Burn {:.0}%", burn * 100.0), tx, bar.bottom() + 12.0 * u, font(a.m(15.0, 20.0)).weight(700), room, hot);
        a.g.text(stage, tx, bar.bottom() + a.m(36.0, 48.0), font(a.m(13.5, 18.0)).lines(2), room, white(0.92));
        let all = (cy - (y - at)).max(card.bottom() - (y - at));
        self.body.scroll.step(&mut a.ui, all + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == OPEN {
            if a.v.note(RULES).is_none() {
                let mut text = String::from(
                    "---\ntype: lore\nsummary: \"How spells burn the caster.\"\n---\nPart of [[World]]\n\n## Burn\n\nThe percentage of burn where each stage begins. Change the words to your own.\n\n",
                );
                for s in STAGES {
                    text.push_str(&format!("- {}: {}\n", (s.0 * 100.0).round(), s.1));
                }
                if let Err(e) = a.v.create(RULES, text.as_bytes()) {
                    return a.toasts.problem(format!("The note couldn't be made: {e}"));
                }
                a.renew();
            }
            return a.open_note(RULES, None);
        }
        let n = n - PICK;
        let (which, i) = (n / 100, (n % 100) as usize);
        match which {
            0 => self.vars = i as u32 + 1,
            1 => self.fidelity = i.min(FIDELITY.len() - 1),
            2 => self.density = i.min(DENSITY.len() - 1),
            _ => self.reach = i.min(REACH.len() - 1),
        }
        a.sound(Sound::Tick);
    }
}

/* ---------- The lineage table ---------- */

#[derive(Default)]
pub struct LineagePage {
    read: bool,
    all: Vec<Entry>,
    which: usize,
    sort: usize,
    body: Body,
    shown: Vec<String>,
}
impl LineagePage {
    fn load(&mut self, a: &App) {
        self.read = true;
        self.all = data::entries(&a.v, "culture", "Cultures");
        self.all.extend(data::entries(&a.v, "creature", "Creatures"));
    }
    fn rows(&self) -> Vec<Entry> {
        let mut l: Vec<Entry> =
            self.all.iter().filter(|e| self.which == 0 || (self.which == 1) == (e.kind == "culture")).cloned().collect();
        match self.sort {
            1 => l.sort_by_key(|e| (e.kind, e.name.to_lowercase())),
            2 => l.sort_by_key(|e| (std::cmp::Reverse(e.tier.unwrap_or(0)), e.name.to_lowercase())),
            3 => l.sort_by_key(|e| (e.home.is_empty(), e.home.to_lowercase(), e.name.to_lowercase())),
            _ => l.sort_by_key(|e| e.name.to_lowercase()),
        }
        l
    }
}
impl View for LineagePage {
    fn name(&self) -> &'static str {
        "lineages"
    }
    fn state(&self) -> String {
        self.rows().iter().map(|e| e.name.clone()).collect::<Vec<_>>().join(", ")
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Open the note"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn changed(&mut self, _a: &mut App) {
        self.read = false;
    }
    fn draw(&mut self, a: &mut App) {
        if !self.read {
            self.load(a);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let rows = self.rows();
        let mut y = a.page_head("Lineage table", &format!("{}", rows.len()), vec![]);
        a.ui.fallback = id(("page button", 0));
        if self.all.is_empty() {
            nothing(a, y, "Notes of type culture or creature show here as one table.");
            a.draw_hints(&self.hints(a));
            return;
        }
        let wide = w - edge * 2.0;
        let which = ["Everyone", "Peoples", "Creatures"].map(str::to_string);
        y = chips(a, "line which", edge, y, wide, &which, self.which, PICK, 3);
        // The heads sort the table.
        // A column nobody has anything in is left out, and the summary takes its room.
        let (tiers, homes) = (self.all.iter().any(|e| e.tier.is_some()), self.all.iter().any(|e| !e.home.is_empty()));
        let (ts, hs) = (if tiers { 0.07 } else { 0.0 }, if homes { 0.18 } else { 0.0 });
        let cols = [("Name", 0.18), ("Kind", 0.09), ("Tier", ts), ("Home", hs), ("What they are", 0.73 - ts - hs)];
        let mut x = edge;
        a.ui.row = 10;
        for (i, (name, share)) in cols.iter().enumerate() {
            let cw = wide * share;
            if cw <= 0.0 {
                continue;
            }
            let key = id(("line head", i));
            if i < 4 {
                a.ui.put(&a.g, key, r(x, y - 4.0 * u, cw - 6.0 * u, a.m(26.0, 36.0)), Act::Tell(PICK + 10 + i as u32));
            }
            let on = self.sort == i;
            a.g.text(
                &format!("{name}{}", if on { "  ↓" } else { "" }),
                x + 10.0 * u,
                y,
                font(a.m(12.0, 16.0)).weight(700),
                cw,
                if on { accent(1.0) } else { QUIET },
            );
            a.ring(key, r(x, y - 4.0 * u, cw - 6.0 * u, a.m(26.0, 36.0)), 6.0 * u);
            x += cw;
        }
        y += a.m(28.0, 38.0);
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let each = a.m(40.0, 54.0);
        self.shown = rows.iter().map(|e| e.path.clone()).collect();
        for (i, e) in rows.iter().enumerate() {
            let cy = top + i as f32 * (each + 3.0 * u);
            let row = r(edge, cy, wide, each);
            let key = id(("line row", &e.path));
            a.ui.row = 20 + i as u32;
            a.ui.put(&a.g, key, row, Act::Tell(OPEN + i as u32));
            self.body.at(key, cy - top, cy - top + each + 3.0 * u);
            if cy > h || row.bottom() < y - each {
                continue;
            }
            a.g.block(
                row,
                8.0 * u,
                white(if a.ui.lit(key) {
                    0.13
                } else if i % 2 == 0 {
                    0.055
                } else {
                    0.03
                }),
            );
            let ty = cy + each / 2.0 - a.m(9.0, 12.0);
            let tier = e.tier.map_or(String::new(), |t| t.to_string());
            let kind = if e.kind == "culture" { "People" } else { "Creature" };
            let cells = [&e.name, kind, &tier, &e.home, &e.summary];
            let mut x = edge;
            for (k, (_, share)) in cols.iter().enumerate() {
                let cw = wide * share;
                if cw <= 0.0 {
                    continue;
                }
                let f = if k == 0 { font(a.m(14.0, 18.0)).weight(700) } else { font(a.m(13.0, 17.0)) };
                a.g.text(cells[k], x + 10.0 * u, ty, f, cw - 16.0 * u, white(if k == 0 { 0.98 } else { 0.8 }));
                x += cw;
            }
            a.ring(key, row, 8.0 * u);
        }
        let all = rows.len() as f32 * (each + 3.0 * u);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= PICK + 10 {
            self.sort = (n - PICK - 10) as usize;
            a.sound(Sound::Tick);
        } else if n >= PICK {
            self.which = (n - PICK) as usize;
            self.body = Default::default();
            a.sound(Sound::Tick);
        } else if n >= OPEN
            && let Some(p) = self.shown.get((n - OPEN) as usize).cloned()
        {
            a.open_note(&p, None);
        }
    }
}

/* ---------- The faction web ---------- */

#[derive(Default)]
pub struct WebPage {
    /// How many there are, shown or not.
    all: usize,
    read: bool,
    nodes: Vec<Entry>,
    at: Vec<(f32, f32)>,
    links: Vec<(usize, usize)>,
    people: bool,
    on: Option<usize>,
    drag: Option<usize>,
    area: R,
    body: Body,
}
const MOST_NODES: usize = 120;
/// Nodes push each other apart and links pull them together, until they rest. Positions are 0..1.
pub fn settle(n: usize, links: &[(usize, usize)]) -> Vec<(f32, f32)> {
    let mut at: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            let t = i as f32 / n.max(1) as f32 * std::f32::consts::TAU;
            (0.5 + 0.35 * t.cos(), 0.5 + 0.35 * t.sin())
        })
        .collect();
    let k = (1.0 / n.max(1) as f32).sqrt() * 0.55;
    for step in 0..400 {
        let mut push = vec![(0.0f32, 0.0f32); n];
        for i in 0..n {
            for j in 0..n {
                if i != j {
                    let (dx, dy) = (at[i].0 - at[j].0, at[i].1 - at[j].1);
                    let d = (dx * dx + dy * dy).sqrt().max(0.01);
                    let f = k * k / d;
                    push[i].0 += dx / d * f;
                    push[i].1 += dy / d * f;
                }
            }
            // A little pull to the middle, so nothing drifts away.
            push[i].0 += (0.5 - at[i].0) * 0.9;
            push[i].1 += (0.5 - at[i].1) * 0.9;
        }
        for &(a, b) in links {
            let (dx, dy) = (at[a].0 - at[b].0, at[a].1 - at[b].1);
            let d = (dx * dx + dy * dy).sqrt().max(0.01);
            let f = d * d / k * 0.35;
            push[a].0 -= dx / d * f;
            push[a].1 -= dy / d * f;
            push[b].0 += dx / d * f;
            push[b].1 += dy / d * f;
        }
        let heat = 0.05 * (1.0 - step as f32 / 400.0) + 0.001;
        for i in 0..n {
            let d = (push[i].0 * push[i].0 + push[i].1 * push[i].1).sqrt().max(1e-6);
            let m = d.min(heat);
            at[i].0 = (at[i].0 + push[i].0 / d * m).clamp(0.04, 0.96);
            at[i].1 = (at[i].1 + push[i].1 / d * m).clamp(0.05, 0.95);
        }
    }
    at
}
impl WebPage {
    fn load(&mut self, a: &App) {
        self.read = true;
        let on = self.on.take().and_then(|i| self.nodes.get(i)).map(|n| n.path.clone());
        let old: Vec<(String, (f32, f32))> = self.nodes.iter().map(|n| n.path.clone()).zip(self.at.iter().copied()).collect();
        self.nodes = data::entries(&a.v, "faction", "Factions");
        if self.people {
            let factions: BTreeSet<String> = self.nodes.iter().map(|n| n.path.clone()).collect();
            let who = data::entries(&a.v, "character", "Characters")
                .into_iter()
                .filter(|c| a.v.links_in(&c.path).iter().any(|l| factions.contains(l)));
            self.nodes.extend(who);
        }
        let mut paths: Vec<String> = self.nodes.iter().map(|n| n.path.clone()).collect();
        self.links = data::links_among(&a.v, &paths);
        self.all = self.nodes.len();
        // Past this many, a web is a tangle nobody can read and slow to untangle: the best connected stay.
        if self.nodes.len() > MOST_NODES {
            let mut degree = vec![0usize; self.nodes.len()];
            for &(i, j) in &self.links {
                degree[i] += 1;
                degree[j] += 1;
            }
            let mut order: Vec<usize> = (0..self.nodes.len()).collect();
            order.sort_by(|&i, &j| degree[j].cmp(&degree[i]).then_with(|| self.nodes[i].name.cmp(&self.nodes[j].name)));
            order.truncate(MOST_NODES);
            order.sort_unstable();
            let all = std::mem::take(&mut self.nodes);
            self.nodes = order.iter().map(|&i| all[i].clone()).collect();
            paths = self.nodes.iter().map(|n| n.path.clone()).collect();
            self.links = data::links_among(&a.v, &paths);
        }
        // If it's the same ones as before, they stay where they are, also where you put them.
        self.at = if old.len() == self.nodes.len() && old.iter().zip(&self.nodes).all(|(o, n)| o.0 == n.path) {
            old.into_iter().map(|o| o.1).collect()
        } else {
            settle(self.nodes.len(), &self.links)
        };
        self.drag = None;
        self.on = on.and_then(|p| self.nodes.iter().position(|n| n.path == p));
    }
    fn near(&self, x: f32, y: f32, d: f32) -> Option<usize> {
        (0..self.at.len())
            .map(|i| {
                let (px, py) = self.place(i);
                (i, (px - x).hypot(py - y))
            })
            .filter(|n| n.1 < d)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|n| n.0)
    }
    fn place(&self, i: usize) -> (f32, f32) {
        (self.area.x + self.at[i].0 * self.area.w, self.area.y + self.at[i].1 * self.area.h)
    }
}
impl View for WebPage {
    fn name(&self) -> &'static str {
        "factions"
    }
    fn state(&self) -> String {
        format!("{} nodes, {} links; {}", self.nodes.len(), self.links.len(), self.on.map_or("", |i| self.nodes[i].name.as_str()))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Text("Drag"), "Move"), (Cap::Back, "Back")]
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                self.drag = self.near(x, y, 34.0 * a.u);
                if let Some(i) = self.drag {
                    self.on = Some(i);
                    a.sound(Sound::Tick);
                }
                self.drag.is_some()
            }
            Mouse::Move(x, y) => {
                let Some(i) = self.drag else { return false };
                self.at[i] = (((x - self.area.x) / self.area.w).clamp(0.02, 0.98), ((y - self.area.y) / self.area.h).clamp(0.03, 0.97));
                true
            }
            Mouse::Up(..) => self.drag.take().is_some(),
        }
    }
    fn changed(&mut self, _a: &mut App) {
        self.read = false;
    }
    fn draw(&mut self, a: &mut App) {
        if !self.read {
            self.load(a);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let label = if self.people { "Hide people" } else { "Add people" };
        let mut buttons = vec![(Some("users"), label.to_string(), Act::Tell(OPEN))];
        if self.on.is_some() {
            buttons.push((Some("file-text"), "Open note".to_string(), Act::Tell(OPEN + 1)));
        }
        let about =
            if self.all > self.nodes.len() { format!("The {} best connected of {}.", self.nodes.len(), self.all) } else { String::new() };
        let y = a.page_head("Faction web", &about, buttons);
        a.ui.fallback = id(("page button", 0));
        if self.nodes.is_empty() {
            nothing(a, y, "Notes of type faction show here, joined where one links to another.");
            a.draw_hints(&self.hints(a));
            return;
        }
        let wide = w - edge * 2.0;
        let panel = if self.on.is_some() { (360.0 * u).min(wide * 0.36) } else { 0.0 };
        self.area = r(edge, y, wide - panel - if panel > 0.0 { 16.0 * u } else { 0.0 }, h - y - 70.0 * u);
        a.g.block(self.area, 18.0 * u, night(0.35));
        for &(i, j) in &self.links {
            let (p, q) = (self.place(i), self.place(j));
            let lit = self.on.is_some_and(|o| o == i || o == j);
            a.g.line(p.0, p.1, q.0, q.1, if lit { 2.6 * u } else { 1.4 * u }, if lit { accent(0.85) } else { white(0.16) });
        }
        a.ui.row = 5;
        for i in 0..self.nodes.len() {
            let (x, y) = self.place(i);
            let faction = self.nodes[i].kind == "faction";
            let degree = self.links.iter().filter(|l| l.0 == i || l.1 == i).count();
            let rad = if faction { (9.0 + degree.min(8) as f32 * 1.4) * u } else { 6.0 * u };
            let key = id(("node", &self.nodes[i].path));
            a.ui.put(&a.g, key, r(x - rad, y - rad, rad * 2.0, rad * 2.0), Act::Tell(PICK + i as u32));
            let on = self.on == Some(i);
            a.g.dot(
                x,
                y,
                rad,
                if on {
                    accent(1.0)
                } else if faction {
                    white(0.92)
                } else {
                    accent(0.55)
                },
            );
            if a.ui.lit(key) || on {
                a.g.ring(x, y, rad + 4.0 * u, 2.0 * u, white(0.9));
            }
            let name = self.nodes[i].name.clone();
            a.g.text(
                &name,
                x - 100.0 * u,
                y + rad + 4.0 * u,
                font(a.m(12.5, 16.0)).weight(if faction { 700 } else { 500 }).centre(),
                200.0 * u,
                white(0.95),
            );
        }
        if let Some(i) = self.on {
            let card = r(edge + wide - panel, y, panel, h - y - 70.0 * u);
            a.g.block(card, 18.0 * u, white(0.06));
            let n = self.nodes[i].clone();
            let tx = card.x + 20.0 * u;
            let room = card.w - 40.0 * u;
            a.g.text(&n.name, tx, card.y + 18.0 * u, font(a.m(20.0, 26.0)).bold().lines(2), room, white(0.99));
            a.g.text(&n.summary, tx, card.y + a.m(70.0, 88.0), font(a.m(13.5, 17.0)).lines(3), room, white(0.82));
            let others: Vec<&str> = self
                .links
                .iter()
                .filter_map(|&(x, y)| {
                    if x == i {
                        Some(y)
                    } else if y == i {
                        Some(x)
                    } else {
                        None
                    }
                })
                .map(|j| self.nodes[j].name.as_str())
                .collect();
            let text = a.v.note(&n.path).map(|n| n.text.clone()).unwrap_or_default();
            let mut ty = card.y + a.m(150.0, 190.0);
            for s in data::sentences(&text, &others, 6) {
                if ty + a.m(60.0, 78.0) > card.bottom() {
                    break;
                }
                a.g.block(r(tx, ty + 3.0 * u, 3.0 * u, a.m(40.0, 52.0)), 1.5 * u, accent(0.7));
                a.g.text(&s, tx + 12.0 * u, ty, font(a.m(12.5, 16.0)).lines(3), room - 12.0 * u, white(0.86));
                ty += a.m(62.0, 80.0);
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            OPEN => {
                self.people = !self.people;
                self.load(a);
                a.sound(Sound::Tick);
            }
            n if n == OPEN + 1 => {
                if let Some(i) = self.on {
                    a.open_note(&self.nodes[i].path.clone(), None);
                }
            }
            n if n >= PICK => {
                self.on = Some((n - PICK) as usize);
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

/* ---------- Pull one thread ---------- */

/// One thing that would come loose, how far it is from the start, and why.
#[derive(Debug, PartialEq)]
pub struct Loose {
    pub path: String,
    pub depth: usize,
    pub why: String,
}
/// What comes loose if this event never happened: what it caused, then what those caused, then what else names any of them.
pub fn unravel(events: &[causes::Happening], start: &str, named_by: impl Fn(&str) -> Vec<String>) -> Vec<Loose> {
    let mut out: Vec<Loose> = vec![];
    let mut seen = BTreeSet::from([start.to_lowercase()]);
    let mut wave = vec![start.to_string()];
    let mut depth = 1;
    while !wave.is_empty() && depth < 8 {
        let mut next = vec![];
        for name in &wave {
            for e in causes::effects(events, name) {
                if seen.insert(e.name.to_lowercase()) {
                    out.push(Loose { path: e.path.clone(), depth, why: format!("happened because of {name}") });
                    next.push(e.name.clone());
                }
            }
        }
        wave = next;
        depth += 1;
    }
    let events_loose: Vec<String> = std::iter::once(start.to_string()).chain(out.iter().map(|l| stem(&l.path).to_string())).collect();
    for name in events_loose {
        for p in named_by(&name) {
            if seen.insert(stem(&p).to_lowercase()) {
                out.push(Loose { path: p, depth: 9, why: format!("speaks of {name}") });
            }
        }
    }
    out
}
#[derive(Default)]
pub struct ThreadPage {
    read: bool,
    events: Vec<causes::Happening>,
    on: usize,
    loose: Vec<Loose>,
    body: Body,
}
impl ThreadPage {
    fn load(&mut self, a: &App) {
        self.read = true;
        self.events = causes::events(&a.v);
        self.pull(a);
    }
    fn pull(&mut self, a: &App) {
        let Some(e) = self.events.get(self.on) else { return };
        let all: Vec<String> = a.v.notes_in("World");
        self.loose = unravel(&self.events, &e.name, |name| {
            all.iter()
                .filter(|p| a.v.links_in(p).iter().any(|l| stem(l).eq_ignore_ascii_case(name)) && !stem(p).eq_ignore_ascii_case("World"))
                .cloned()
                .collect()
        });
    }
}
impl View for ThreadPage {
    fn name(&self) -> &'static str {
        "thread"
    }
    fn state(&self) -> String {
        format!(
            "{}: {}",
            self.events.get(self.on).map_or("", |e| e.name.as_str()),
            self.loose.iter().map(|l| stem(&l.path).to_string()).collect::<Vec<_>>().join(", ")
        )
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        hint_back()
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn changed(&mut self, _a: &mut App) {
        self.read = false;
    }
    fn draw(&mut self, a: &mut App) {
        if !self.read {
            self.load(a);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut y = a.page_head("Pull one thread", "", vec![]);
        a.ui.fallback = id(("page button", 0));
        if self.events.is_empty() {
            nothing(
                a,
                y,
                "Notes of type event show here. Pick one to see what would come loose if it never happened. Link causes in Cause chains for the clearest picture.",
            );
            a.draw_hints(&self.hints(a));
            return;
        }
        let wide = w - edge * 2.0;
        let names: Vec<String> = self.events.iter().map(|e| e.name.clone()).collect();
        y = many_chips(a, "thread", edge, y, wide, &names, self.on, PICK, 3, "Which event never happened?");
        a.g.text(
            &format!("If {} never happened:", names[self.on.min(names.len() - 1)]),
            edge,
            y,
            font(a.m(16.0, 21.0)).bold(),
            wide,
            white(0.97),
        );
        y += a.m(32.0, 42.0);
        if self.loose.is_empty() {
            nothing(a, y, "Nothing hangs on it yet: no event says it happened because of this, and no note links to it.");
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let each = a.m(44.0, 58.0);
        for (i, l) in self.loose.iter().enumerate() {
            let cy = top + i as f32 * (each + 5.0 * u);
            let inset = if l.depth == 9 { 0.0 } else { (l.depth - 1) as f32 * 30.0 * u };
            let row = r(edge + inset, cy, (wide - inset).min(900.0 * u), each);
            let key = id(("loose", &l.path));
            self.body.at(key, cy - top, cy - top + each + 5.0 * u);
            if i > 0 && !self.body.near(a, key, cy - top, cy - top + each) {
                continue;
            }
            a.ui.row = 20 + i as u32;
            a.ui.put(&a.g, key, row, Act::Tell(OPEN + i as u32));
            if cy > h || row.bottom() < y - each {
                continue;
            }
            a.g.block(row, 8.0 * u, white(if a.ui.lit(key) { 0.13 } else { 0.055 }));
            a.g.block(
                r(row.x, row.y, 4.0 * u, each),
                2.0 * u,
                if l.depth == 9 { white(0.35) } else { accent(1.0 - (l.depth - 1) as f32 * 0.14) },
            );
            a.g.text(stem(&l.path), row.x + 16.0 * u, cy + a.m(6.0, 8.0), font(a.m(14.0, 18.0)).weight(700), row.w - 30.0 * u, white(0.97));
            a.g.text(&l.why, row.x + 16.0 * u, cy + a.m(25.0, 33.0), font(a.m(11.5, 15.0)), row.w - 30.0 * u, QUIET);
            a.ring(key, row, 8.0 * u);
        }
        let all = self.loose.len() as f32 * (each + 5.0 * u);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= PICK {
            self.on = (n - PICK) as usize;
            self.body = Default::default();
            self.pull(a);
            a.sound(Sound::Tick);
        } else if n >= OPEN
            && let Some(l) = self.loose.get((n - OPEN) as usize)
        {
            a.open_note(&l.path.clone(), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_thread_unravels_down_the_chain() {
        let e = |n: &str, b: &[&str]| causes::Happening {
            path: format!("World/Events/{n}.md"),
            name: n.into(),
            year: None,
            because: b.iter().map(|s| s.to_string()).collect(),
        };
        let all = [e("War", &[]), e("Flood", &["War"]), e("Move", &["Flood"]), e("Other", &[])];
        let l = unravel(&all, "War", |n| if n == "Move" { vec!["World/Places/Town.md".into()] } else { vec![] });
        assert_eq!(l.iter().map(|l| (stem(&l.path), l.depth)).collect::<Vec<_>>(), [("Flood", 1), ("Move", 2), ("Town", 9)]);
    }
    #[test]
    fn a_careless_big_spell_burns_and_a_careful_small_one_does_not() {
        assert!(cast(1, 0.995, 1.0, 1.5).1 < 0.01);
        assert!(cast(12, 0.7, 1.0, 40.0).1 > 0.6);
        assert!(cast(4, 0.9, 5.0, 40.0).0 > cast(4, 0.9, 1.0, 40.0).0);
        assert_eq!(stages_in("## Burn\n- 10: Sore\n- 2: Dizzy\n"), vec![(0.02, "Dizzy".to_string()), (0.10, "Sore".to_string())]);
    }
    #[test]
    fn a_web_settles_inside_its_room() {
        let at = settle(12, &[(0, 1), (1, 2), (3, 4)]);
        assert_eq!(at.len(), 12);
        assert!(at.iter().all(|p| p.0 >= 0.0 && p.0 <= 1.0 && p.1 >= 0.0 && p.1 <= 1.0));
    }
}
