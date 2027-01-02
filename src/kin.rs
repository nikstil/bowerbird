//! Family trees and faction charts, drawn from what your world's notes say about each other.
use crate::base::Within;
use crate::{app::*, boxes::Form, gfx::*, pics::*, sounds::Sound, ui::*, vault::stem};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    rc::Rc,
};

/// What one of your world's notes says about who it's tied to. Names, not paths.
#[derive(Clone, Default, Debug)]
pub struct Person {
    pub name: String,
    pub path: String,
    pub faction: bool,
    pub parents: Vec<String>,
    pub partners: Vec<String>,
    pub siblings: Vec<String>,
    pub member_of: Vec<String>,
    pub leader: Vec<String>,
    pub allies: Vec<String>,
    pub enemies: Vec<String>,
}

/// The names in a property: links, or words with commas between them.
pub fn names(values: &[String]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for v in values {
        let linked: Vec<&str> = v.split("[[").skip(1).filter_map(|p| p.split("]]").next()).collect();
        let list: Vec<&str> = if linked.is_empty() { v.split(',').collect() } else { linked };
        for n in list {
            let n = n.split(['|', '#']).next().unwrap_or("");
            let n = stem(n.trim().trim_matches(['"', '\'', '[', ']'])).trim().to_string();
            if !n.is_empty() && !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// The family tree: who's in which generation, the oldest first, and the lines between them.
pub struct Tree {
    pub rows: Vec<Vec<String>>,
    /// Parent and child.
    pub down: Vec<(String, String)>,
    pub pairs: Vec<(String, String)>,
}
pub fn family(people: &[Person]) -> Tree {
    let find = |n: &str| people.iter().find(|p| !p.faction && p.name.eq_ignore_ascii_case(n)).map(|p| p.name.clone());
    let (mut down, mut pairs, mut level): (BTreeSet<(String, String)>, BTreeSet<(String, String)>, BTreeSet<(String, String)>) =
        Default::default();
    for p in people.iter().filter(|p| !p.faction) {
        for q in p.parents.iter().filter_map(|n| find(n)).filter(|q| *q != p.name) {
            down.insert((q, p.name.clone()));
        }
        for (list, into) in [(&p.partners, &mut pairs), (&p.siblings, &mut level)] {
            for q in list.iter().filter_map(|n| find(n)).filter(|q| *q != p.name) {
                into.insert(if q < p.name { (q, p.name.clone()) } else { (p.name.clone(), q) });
            }
        }
    }
    let all: BTreeSet<String> = down.iter().chain(&pairs).chain(&level).flat_map(|x| [x.0.clone(), x.1.clone()]).collect();
    let mut deep: BTreeMap<String, usize> = all.iter().map(|n| (n.clone(), 0)).collect();
    // A child is one below its parents; partners and brothers and sisters are level. (Ties that go in a circle stop growing.)
    for _ in 0..all.len() {
        for (a, b) in &down {
            let want = deep[a] + 1;
            if deep[b] < want && want < all.len() {
                deep.insert(b.clone(), want);
            }
        }
        for (a, b) in pairs.iter().chain(&level) {
            let to = deep[a].max(deep[b]);
            deep.insert(a.clone(), to);
            deep.insert(b.clone(), to);
        }
    }
    let mut rows: Vec<Vec<String>> = vec![vec![]; deep.values().max().map_or(0, |m| m + 1)];
    for (n, d) in &deep {
        rows[*d].push(n.clone());
    }
    // In each row: under one's parents, and beside one's partner.
    for i in 0..rows.len() {
        let above: Vec<String> = if i > 0 { rows[i - 1].clone() } else { vec![] };
        let under = |n: &String| {
            let at: Vec<usize> = down.iter().filter(|d| d.1 == *n).filter_map(|d| above.iter().position(|x| *x == d.0)).collect();
            if at.is_empty() { usize::MAX } else { at.iter().sum::<usize>() * 100 / at.len() }
        };
        rows[i].sort_by_key(|n| (under(n), n.clone()));
        let mut placed: Vec<String> = vec![];
        for n in rows[i].clone() {
            if placed.contains(&n) {
                continue;
            }
            placed.push(n.clone());
            for (a, b) in &pairs {
                let other = if *a == n {
                    Some(b)
                } else if *b == n {
                    Some(a)
                } else {
                    None
                };
                if let Some(o) = other.filter(|o| rows[i].contains(o) && !placed.contains(o)) {
                    placed.push(o.clone());
                }
            }
        }
        rows[i] = placed;
    }
    Tree { rows, down: down.into_iter().collect(), pairs: pairs.into_iter().collect() }
}

/// The ties you can add, and the property each goes in: (words, property, and whether it's written in the second one's note).
const TIES: [(&str, &str, bool); 7] = [
    ("parent of", "parents", true),
    ("partner of", "partner", false),
    ("sibling of", "siblings", false),
    ("member of", "faction", false),
    ("leader of", "leader", true),
    ("ally of", "allies", false),
    ("enemy of", "enemies", false),
];

#[derive(Default)]
pub struct KinPage {
    factions: bool,
    people: Vec<Person>,
    begun: bool,
    off: (f32, f32),
    size: (f32, f32),
    held: Option<((f32, f32), (f32, f32))>,
    seen: u64,
    /// Where everyone stands, until a note changes.
    plan: Option<Rc<Plan>>,
}

impl KinPage {
    fn read(&mut self, a: &App) {
        self.plan = None;
        self.people =
            a.v.notes_in("World")
                .into_iter()
                .filter_map(|path| {
                    let n = a.v.note(&path)?;
                    let kind = n.prop("type").unwrap_or("").to_lowercase();
                    if kind != "character" && kind != "faction" {
                        return None;
                    }
                    let get = |keys: &[&str]| {
                        let values: Vec<String> =
                            n.props.iter().filter(|p| keys.iter().any(|k| p.0.eq_ignore_ascii_case(k))).flat_map(|p| p.1.clone()).collect();
                        names(&values)
                    };
                    Some(Person {
                        name: stem(&path).to_string(),
                        faction: kind == "faction",
                        parents: get(&["parents", "parent", "mother", "father"]),
                        partners: get(&["partner", "partners", "spouse"]),
                        siblings: get(&["siblings", "sibling"]),
                        member_of: get(&["faction", "factions", "member of"]),
                        leader: get(&["leader", "leaders"]),
                        allies: get(&["allies", "ally"]),
                        enemies: get(&["enemies", "enemy"]),
                        path: path.clone(),
                    })
                })
                .collect();
        // (Children written in a parent's note count the same.)
        let children: Vec<(String, Vec<String>)> = self
            .people
            .iter()
            .filter_map(|p| {
                let n = a.v.note(&p.path)?;
                let v: Vec<String> = n
                    .props
                    .iter()
                    .filter(|x| x.0.eq_ignore_ascii_case("children") || x.0.eq_ignore_ascii_case("child"))
                    .flat_map(|x| x.1.clone())
                    .collect();
                Some((p.name.clone(), names(&v)))
            })
            .collect();
        for (parent, kids) in children {
            for k in kids {
                if let Some(p) = self.people.iter_mut().find(|p| p.name.eq_ignore_ascii_case(&k))
                    && !p.parents.contains(&parent)
                {
                    p.parents.push(parent.clone());
                }
            }
        }
    }
    fn path_of(&self, name: &str) -> Option<String> {
        self.people.iter().find(|p| p.name.eq_ignore_ascii_case(name)).map(|p| p.path.clone())
    }
    /// Where everyone goes, and the lines between them.
    fn lay(&self, a: &App, of: (bool, [u32; 5])) -> Plan {
        let factions = of.0;
        let [bw, bh, gx, gy, u] = of.1.map(f32::from_bits);
        let mut cards: Vec<Card> = vec![];
        let mut lines: Vec<(f32, f32, f32, f32, Option<Colour>, f32)> = vec![];
        let mut notes: Vec<(f32, f32, &'static str, Colour)> = vec![];
        if factions {
            let list: Vec<&Person> = self.people.iter().filter(|p| p.faction).collect();
            // Ties between factions run above their names, each at its own height.
            let mut ties: Vec<(usize, usize, bool)> = vec![];
            for (i, f) in list.iter().enumerate() {
                for (names, friendly) in [(&f.allies, true), (&f.enemies, false)] {
                    for n in names {
                        if let Some(j) = list.iter().position(|g| g.name.eq_ignore_ascii_case(n))
                            && j != i
                            && !ties.iter().any(|t| (t.0 == i.min(j)) && t.1 == i.max(j))
                        {
                            ties.push((i.min(j), i.max(j), friendly));
                        }
                    }
                }
            }
            let top = ties.len() as f32 * 22.0 * u + 24.0 * u;
            for (k, (i, j, friendly)) in ties.iter().enumerate() {
                let c: Colour = if *friendly { [0.45, 0.85, 0.55, 0.95] } else { [0.95, 0.42, 0.40, 0.95] };
                let at = |n: usize| n as f32 * (bw + gx * 2.0) + bw * (0.3 + 0.05 * (k % 8) as f32);
                let ly = top - (k as f32 + 1.0) * 22.0 * u;
                let k = Some(c);
                lines.extend([(at(*i), top, at(*i), ly, k, 2.0), (at(*i), ly, at(*j), ly, k, 2.0), (at(*j), ly, at(*j), top, k, 2.0)]);
                notes.push(((at(*i) + at(*j)) / 2.0, ly - 16.0 * u, if *friendly { "allies" } else { "enemies" }, c));
            }
            for (i, f) in list.iter().enumerate() {
                let x = i as f32 * (bw + gx * 2.0);
                cards.push(Card { name: f.name.clone(), at: r(x, top, bw, bh), about: "Faction".into(), face: None });
                let mut members: Vec<&str> = f.leader.iter().map(String::as_str).collect();
                for p in self.people.iter().filter(|p| !p.faction && p.member_of.iter().any(|m| m.eq_ignore_ascii_case(&f.name))) {
                    if !members.iter().any(|m| m.eq_ignore_ascii_case(&p.name)) {
                        members.push(&p.name);
                    }
                }
                for (k, m) in members.iter().enumerate() {
                    let at = r(x + 24.0 * u, top + bh + 18.0 * u + k as f32 * (bh + 10.0 * u), bw - 24.0 * u, bh);
                    lines.push((x + 12.0 * u, at.y - 28.0 * u, x + 12.0 * u, at.cy(), Some(white(0.35)), 1.5));
                    lines.push((x + 12.0 * u, at.cy(), at.x, at.cy(), Some(white(0.35)), 1.5));
                    let leads = f.leader.iter().any(|l| l.eq_ignore_ascii_case(m));
                    cards.push(Card { name: m.to_string(), at, about: if leads { "Leader".into() } else { "Member".into() }, face: None });
                }
            }
        } else {
            let tree = family(&self.people);
            let wide = tree.rows.iter().map(|r| r.len()).max().unwrap_or(0) as f32 * (bw + gx) - gx;
            let mut place: BTreeMap<String, R> = BTreeMap::new();
            for (i, row) in tree.rows.iter().enumerate() {
                let rw = row.len() as f32 * (bw + gx) - gx;
                for (k, n) in row.iter().enumerate() {
                    let at = r((wide - rw) / 2.0 + k as f32 * (bw + gx), i as f32 * (bh + gy), bw, bh);
                    place.insert(n.clone(), at);
                    cards.push(Card { name: n.clone(), at, about: String::new(), face: None });
                }
            }
            for (p, c) in &tree.down {
                if let (Some(p), Some(c)) = (place.get(p), place.get(c)) {
                    let mid = c.y - gy / 2.0;
                    let k = Some(white(0.45));
                    lines.extend([
                        (p.cx(), p.bottom(), p.cx(), mid, k, 1.6),
                        (p.cx(), mid, c.cx(), mid, k, 1.6),
                        (c.cx(), mid, c.cx(), c.y, k, 1.6),
                    ]);
                }
            }
            for (x, y) in &tree.pairs {
                if let (Some(x), Some(y)) = (place.get(x), place.get(y)) {
                    let (l, rr) = if x.x < y.x { (x, y) } else { (y, x) };
                    lines.push((l.right(), l.cy() - 3.0 * u, rr.x, rr.cy() - 3.0 * u, None, 1.6));
                    lines.push((l.right(), l.cy() + 3.0 * u, rr.x, rr.cy() + 3.0 * u, None, 1.6));
                }
            }
        }
        for c in &mut cards {
            c.face = self.path_of(&c.name).and_then(|p| a.v.cover_of(&p)).map(|p| a.v.full(&p));
        }
        let size = cards.iter().fold((0.0, 0.0), |m: (f32, f32), c| (m.0.max(c.at.right()), m.1.max(c.at.bottom())));
        Plan { of, cards, lines, notes, size }
    }
}

impl App {
    pub fn open_kin(&mut self) {
        self.s.add("kin");
        self.open(KinPage::default());
    }
    /// Writes a tie into a note's properties, keeping what's there.
    fn tie(&mut self, from: &str, how: usize, to: &str) -> Result<(), String> {
        let find = |a: &App, n: &str| {
            a.v.notes_in("World")
                .into_iter()
                .find(|p| stem(p).eq_ignore_ascii_case(n.trim()))
                .ok_or(format!("There's no {n} in your world."))
        };
        let (first, second) = (find(self, from)?, find(self, to)?);
        let (_, key, in_second) = TIES[how];
        let (into, other) = if in_second { (second, first) } else { (first, second) };
        let had: Vec<String> = self
            .v
            .note(&into)
            .map_or_else(Vec::new, |n| n.props.iter().filter(|p| p.0.eq_ignore_ascii_case(key)).flat_map(|p| p.1.clone()).collect());
        let mut all = names(&had);
        let new = stem(&other).to_string();
        if all.iter().any(|x| x.eq_ignore_ascii_case(&new)) {
            return Err("That's written down already.".into());
        }
        all.push(new);
        let value = all.iter().map(|n| format!("[[{n}]]")).collect::<Vec<_>>().join(", ");
        let said = format!("{} is as it was.", stem(&into));
        if !self.change(&into, &said, |t| Some(crate::vault::with_prop(t, key, Some(&value)))) {
            return Err("The note couldn't be changed.".into());
        }
        Ok(())
    }
    fn add_tie(&mut self) {
        let f = Form::new("tie", "Add a tie", "Save")
            .icon("link")
            .field("Who, e.g. Aria", 1)
            .fill("parent of, partner of, member of, leader of, ally of…", "parent of", 1)
            .field("Whom, e.g. Bren", 1)
            .says(|_, f| {
                let how = f.text(1).trim().to_lowercase();
                match TIES.iter().find(|t| t.0 == how) {
                    Some(t) => format!("{} is the {} {}.", f.text(0).trim(), t.0, f.text(2).trim()),
                    None => format!("One of: {}.", TIES.map(|t| t.0).join(", ")),
                }
            })
            .save(|a, f| {
                let how = f.text(1).trim().to_lowercase();
                let n = TIES.iter().position(|t| t.0 == how).ok_or(format!("Write one of: {}.", TIES.map(|t| t.0).join(", ")))?;
                a.tie(f.text(0), n, f.text(2))?;
                a.s.add("tie");
                a.sound(Sound::Saved);
                a.renew();
                Ok(())
            });
        self.open(f);
    }
}

/// A box on the chart: its name, where it is on the sheet, and a word about it.
struct Card {
    name: String,
    at: R,
    about: String,
    face: Option<PathBuf>,
}
/// The boxes, the lines between them (those of a pair in the accent colour: none given) and what stands beside a line.
struct Plan {
    of: (bool, [u32; 5]),
    cards: Vec<Card>,
    lines: Vec<(f32, f32, f32, f32, Option<Colour>, f32)>,
    notes: Vec<(f32, f32, &'static str, Colour)>,
    size: (f32, f32),
}
impl Card {
    /// Someone can be a member of several factions, so the place counts too.
    fn key(&self) -> u64 {
        id(("kin", &self.name, self.at.x as i32, self.at.y as i32))
    }
}

impl View for KinPage {
    fn name(&self) -> &'static str {
        "kin"
    }
    fn state(&self) -> String {
        if self.factions {
            let f: Vec<String> = self
                .people
                .iter()
                .filter(|p| p.faction)
                .map(|f| {
                    let members = self.people.iter().filter(|p| p.member_of.iter().any(|m| m.eq_ignore_ascii_case(&f.name))).count();
                    format!("{} ({members})", f.name)
                })
                .collect();
            format!("factions: {}", f.join(", "))
        } else {
            let t = family(&self.people);
            format!("families: {}", t.rows.iter().map(|r| r.join(" + ")).collect::<Vec<_>>().join(" / "))
        }
    }
    fn changed(&mut self, a: &mut App) {
        self.read(a);
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Open"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, dx: f32, dy: f32) {
        self.off.0 += dx * 90.0;
        self.off.1 += dy * 90.0;
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            self.read(a);
        }
        let factions = self.factions;
        let y = a.page_head(
            if factions { "Factions" } else { "Families" },
            "",
            vec![
                (
                    Some(if factions { "users" } else { "flag" }),
                    if factions { "Families".into() } else { "Factions".into() },
                    act(|a| {
                        a.with_view::<KinPage, _>(|k, _| {
                            k.factions = !k.factions;
                            k.off = (0.0, 0.0);
                        });
                        a.sound(Sound::Section);
                    }),
                ),
                (Some("link"), "Add a tie".into(), act(|a| a.add_tie())),
            ],
        );
        let of = (factions, [a.m(214.0, 292.0), a.m(60.0, 84.0), a.m(22.0, 30.0), a.m(64.0, 90.0), u].map(f32::to_bits));
        if self.plan.as_ref().is_none_or(|p| p.of != of) {
            self.plan = Some(Rc::new(self.lay(a, of)));
        }
        let Some(plan) = self.plan.clone() else { return };
        let cards = &plan.cards;
        // How far it can be moved.
        self.size = plan.size;
        let room = r(edge, y + 8.0 * u, w - edge * 2.0, h - y - 60.0 * u);
        let least = ((room.w - self.size.0).min(0.0), (room.h - self.size.1).min(0.0));
        // The focused box is brought into view.
        if a.ui.focus != self.seen {
            self.seen = a.ui.focus;
            if a.ui.keys
                && let Some(c) = cards.iter().find(|c| c.key() == self.seen)
            {
                self.off.0 = self.off.0.within(-c.at.x, room.w - c.at.right());
                self.off.1 = self.off.1.within(-c.at.y, room.h - c.at.bottom());
            }
        }
        self.off = (self.off.0.within(least.0, 0.0), self.off.1.within(least.1, 0.0));
        let base = (room.x + ((room.w - self.size.0) / 2.0).max(0.0) + self.off.0, room.y + self.off.1);
        a.ui.fallback = cards.first().map_or(id("page back"), Card::key);
        if cards.is_empty() {
            let t = if factions {
                "No factions yet. Make a faction, then add a tie: someone who's a member of it."
            } else {
                "No family ties yet. Press Add a tie: who is the parent or partner of whom."
            };
            a.g.text(t, edge, y + 12.0 * u, font(a.m(15.0, 20.0)), w - edge * 2.0, QUIET);
        }
        a.g.clip(room.grow(6.0 * u));
        // (In a large family most of it is out of sight.)
        let sees = |b: R| {
            b.right() > room.x - 8.0 * u && b.x < room.right() + 8.0 * u && b.bottom() > room.y - 8.0 * u && b.y < room.bottom() + 8.0 * u
        };
        for l in &plan.lines {
            let b = r(base.0 + l.0.min(l.2), base.1 + l.1.min(l.3), (l.0 - l.2).abs(), (l.1 - l.3).abs());
            if sees(b) {
                a.g.line(base.0 + l.0, base.1 + l.1, base.0 + l.2, base.1 + l.3, l.5 * u, l.4.unwrap_or_else(|| accent(0.9)));
            }
        }
        for (x, ny, t, c) in &plan.notes {
            a.g.text(t, base.0 + x - 24.0 * u, base.1 + ny, font(a.m(11.0, 15.0)).weight(600), 80.0 * u, *c);
        }
        a.ui.row = 4;
        for (i, c) in cards.iter().enumerate() {
            let b = r(base.0 + c.at.x, base.1 + c.at.y, c.at.w, c.at.h);
            let key = c.key();
            let near =
                b.right() > room.x - room.w && b.x < room.right() + room.w && b.bottom() > room.y - room.h && b.y < room.bottom() + room.h;
            if i > 0 && !near && key != a.ui.focus && a.ui.want != Some(key) {
                continue;
            }
            a.ui.put(&a.g, key, b, Act::Tell(i as u32));
            if !sees(b) {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, a.ui.lit(key) as u8 as f32, 0.14);
            a.card_glass(b, hot, 12.0 * u);
            let s = b.h - 14.0 * u;
            let face = r(b.x + 7.0 * u, b.y + 7.0 * u, s, s);
            match &c.face {
                Some(p) => {
                    a.art(&a.pics.file(p), Size::Small, face, 9.0 * u, (0.5, 0.3));
                }
                None => {
                    a.g.block(face, 9.0 * u, white(0.1));
                    let first: String = c.name.chars().take(1).collect();
                    a.g.text(&first, face.cx() - s * 0.14, face.cy() - s * 0.29, font(s * 0.42).weight(600), s, white(0.9));
                }
            }
            let tx = face.right() + 10.0 * u;
            let ty = if c.about.is_empty() { b.cy() - a.m(9.0, 13.0) } else { b.y + 10.0 * u };
            a.g.text(&c.name, tx, ty, font(a.m(13.5, 19.0)).weight(600).lines(1), b.right() - tx - 8.0 * u, white(0.97));
            if !c.about.is_empty() {
                a.g.text(&c.about, tx, b.bottom() - a.m(24.0, 34.0), font(a.m(11.0, 15.0)), b.right() - tx - 8.0 * u, QUIET);
            }
            a.ring(key, b, 12.0 * u);
        }
        a.g.unclip();
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let name = self.plan.as_ref().and_then(|p| p.cards.get(n as usize)).map(|c| c.name.clone());
        if let Some(p) = name.and_then(|n| self.path_of(&n)) {
            a.open_note(&p, None);
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) if y > a.top_y() + a.m(110.0, 150.0) => {
                self.held = Some(((x, y), self.off));
                false
            }
            Mouse::Move(x, y) => {
                let Some((from, off)) = self.held else { return false };
                if (x - from.0).hypot(y - from.1) > 6.0 {
                    self.off = (off.0 + x - from.0, off.1 + y - from.1);
                }
                false
            }
            Mouse::Up(..) => {
                self.held = None;
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(name: &str, parents: &[&str], partners: &[&str]) -> Person {
        Person {
            name: name.into(),
            parents: parents.iter().map(|s| s.to_string()).collect(),
            partners: partners.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }
    #[test]
    fn generations_and_names() {
        assert_eq!(names(&["[[Aria]], [[World/Characters/Bren|B]]".into()]), ["Aria", "Bren"]);
        assert_eq!(names(&["Aria, Bren".into(), "Aria".into()]), ["Aria", "Bren"]);
        let t = family(&[
            p("Grandmother", &[], &[]),
            p("Mother", &["grandmother"], &["Father"]),
            p("Father", &[], &[]),
            p("Child", &["Mother", "Father"], &[]),
            p("Loner", &[], &[]),
        ]);
        assert_eq!(t.rows, [vec!["Grandmother".to_string()], vec!["Mother".into(), "Father".into()], vec!["Child".into()]]);
        assert_eq!(t.down.len(), 3);
        // Parents of each other: it ends all the same.
        let c = family(&[p("A", &["B"], &[]), p("B", &["A"], &[])]);
        assert!(c.rows.len() <= 2);
    }
}
