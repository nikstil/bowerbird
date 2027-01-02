//! The sky of notes: a map of everything you've written. A note has a place of its own on it, and lines show what it's linked with. What it
//! looks like is up to you: star trails, a city at night, a library and seven more.
//!
//! `lay` finds a place for everything in each of the ten themes, `page` is where you fly around, `show` draws it, `extras` has what you can
//! do with it, and `loose` finds links that are still missing.
use crate::{app::*, base::*, boxes::*, field::*, gfx::*, pics::*, sounds::Sound, ui::*, vault::*};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    rc::Rc,
};

mod extras;
pub mod lay;
mod loose;
mod page;
mod show;

/// The parts of your notes. Each can be looked at alone.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Part {
    World,
    School,
    Projects,
    Days,
}
impl Part {
    pub const ALL: [Part; 4] = [Part::World, Part::School, Part::Projects, Part::Days];
    pub fn name(self) -> &'static str {
        match self {
            Part::World => "World",
            Part::School => "School",
            Part::Projects => "Projects",
            Part::Days => "Days",
        }
    }
    fn of(section: &str) -> Part {
        match section {
            "World" => Part::World,
            "School" => Part::School,
            "Projects" => Part::Projects,
            _ => Part::Days,
        }
    }
}
/// A note, or a name that's linked but has no note yet.
#[derive(Clone)]
pub struct Star {
    /// Empty for a name without a note.
    pub path: String,
    pub name: String,
    pub group: usize,
    /// The ones it's linked with.
    pub near: Vec<usize>,
    /// The note about a whole section.
    pub hub: bool,
    pub words: usize,
    /// When it was last changed.
    pub time: i64,
    /// How many to-dos are open in it.
    pub todos: usize,
    pub picture: bool,
}
impl Star {
    pub fn ghost(&self) -> bool {
        self.path.is_empty()
    }
    /// What it's remembered by.
    fn key(&self) -> String {
        if self.ghost() { format!("?{}", fold(&self.name)) } else { self.path.clone() }
    }
}
#[derive(Clone)]
pub struct Group {
    pub name: String,
    pub colour: Colour,
    pub part: Part,
    /// The kind of world note it's for.
    pub kind: Option<&'static Kind>,
    /// How many it has.
    pub stars: usize,
}
#[derive(Default, Clone)]
pub struct Heaven {
    pub stars: Vec<Star>,
    pub groups: Vec<Group>,
    pub lines: Vec<(usize, usize)>,
}
/// What stays while the app is open.
#[derive(Default)]
pub struct Kept {
    /// How many notes and links there are, and for which state of the notes.
    count: Option<(u64, usize, usize)>,
    /// When each file was made.
    made: Rc<HashMap<String, i64>>,
}
/// A place on the map you want to come back to.
#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Saved {
    pub name: String,
    /// The note it's at, and how close.
    pub note: String,
    pub zoom: f32,
    pub part: String,
}
/// What it remembers.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SkySet {
    /// Pairs that shouldn't be linked. The second is empty for a note that may stay alone.
    pub left: Vec<(String, String)>,
    /// Which of the ten themes.
    pub theme: String,
    /// In which order notes get their place: as they came, by name, by length or by links.
    pub order: u8,
    /// Every link shows, not only those of the note you're on.
    pub lines: bool,
    /// The small map in the corner.
    pub mini: bool,
    pub places: BTreeMap<u8, Saved>,
    /// When you last looked, and the time before that.
    pub looked: (i64, i64),
}
impl Default for SkySet {
    fn default() -> SkySet {
        SkySet { left: vec![], theme: "trails".into(), order: 0, lines: false, mini: true, places: BTreeMap::new(), looked: (0, 0) }
    }
}

/// The colour of a kind of thing in a world, the same one everywhere.
pub fn colour_of(kind: Option<&Kind>) -> Colour {
    KIND_COLOURS[kind.and_then(|k| KINDS.iter().position(|x| x.id == k.id)).unwrap_or(8)]
}
/// A number that always belongs to the same name.
pub fn seed(name: &str) -> u32 {
    name.bytes().fold(2_166_136_261u32, |h, b| (h ^ u32::from(b)).wrapping_mul(16_777_619))
}
const fn hex(c: u32) -> Colour {
    [(c >> 16 & 255) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0, 1.0]
}
/// The colour of each kind of thing in a world, in the order of KINDS, and of what has no kind.
const KIND_COLOURS: [Colour; 9] =
    [hex(0xF2A93B), hex(0x4FA3FF), hex(0xF0483E), hex(0x2FC98A), hex(0xE6DB62), hex(0x9A78F5), hex(0xFF7A3D), hex(0xF26AA8), hex(0x9DB4CC)];
/// For sections of your own.
const SPARE: [Colour; 4] = [hex(0x35C9C2), hex(0xD987FF), hex(0xB7D94C), hex(0xFF9C8A)];
/// Notes for programs and layouts, not for you.
fn hidden(path: &str) -> bool {
    path.starts_with("Templates/") || matches!(path, "AGENTS.md" | "CLAUDE.md")
}
impl Heaven {
    pub fn of(v: &Vault) -> Heaven {
        let mut h = Heaven::default();
        // Which group a note belongs to. They come in this order: your world with its kinds, then your other sections.
        let mut known_groups: HashMap<(String, usize), usize> = HashMap::new();
        let mut stars: Vec<(usize, usize, Star, (String, usize))> = vec![];
        for (path, n) in v.notes.iter().filter(|n| !hidden(n.0)) {
            // Files of a note belong to where that note is.
            let section = v.section_of(&owner(v, path)).unwrap_or_default();
            let hub = v.is_index(path) || path == "Home.md";
            let (place, which) = if section == "World" {
                (0, v.kind_of(path).and_then(|k| KINDS.iter().position(|x| x.id == k.id)).filter(|_| !hub).unwrap_or(KINDS.len()))
            } else if section.is_empty() {
                (900, path.starts_with("Daily/") as usize)
            } else {
                (1 + v.sections.iter().position(|s| *s == section).unwrap_or(800), 0)
            };
            let star = Star {
                path: path.clone(),
                name: n.name.clone(),
                group: 0,
                near: vec![],
                hub,
                words: n.text.len().saturating_sub(n.body) / 6,
                time: n.time,
                todos: n.open(),
                picture: v.cover_of(path).is_some(),
            };
            stars.push((place, which, star, (section, which)));
        }
        let mut order: Vec<(usize, usize, (String, usize))> = stars.iter().map(|s| (s.0, s.1, s.3.clone())).collect();
        order.sort();
        order.dedup();
        for (n, (_, which, key)) in order.into_iter().enumerate() {
            let (name, colour, kind) = match key.0.as_str() {
                "World" => (KINDS.get(which).map_or("World", |k| k.many).to_string(), KIND_COLOURS[which.min(8)], KINDS.get(which)),
                "Projects" => ("Projects".into(), hex(0x5B7CFF), None),
                "School" => ("School".into(), hex(0x35C2D6), None),
                "" if which == 1 => ("Daily notes".into(), hex(0xC8D2DE), None),
                "" => ("Other notes".into(), hex(0xB59CF0), None),
                s => (last(s).to_string(), SPARE[seed(s) as usize % SPARE.len()], None),
            };
            h.groups.push(Group { name, colour, part: Part::of(&key.0), kind, stars: 0 });
            known_groups.insert(key, n);
        }
        let mut known: HashMap<String, usize> = HashMap::new();
        for (_, _, mut star, key) in stars {
            star.group = known_groups[&key];
            known.insert(star.path.clone(), h.stars.len());
            h.stars.push(star);
        }
        let mut seen: HashSet<(usize, usize)> = HashSet::new();
        let mut line = |h: &mut Heaven, a: usize, b: usize| {
            let pair = (a.min(b), a.max(b));
            if a != b && seen.insert(pair) {
                h.stars[a].near.push(b);
                h.stars[b].near.push(a);
                h.lines.push(pair);
            }
        };
        let mut ghosts: HashMap<String, usize> = HashMap::new();
        for (path, n) in &v.notes {
            let Some(&i) = known.get(path.as_str()) else { continue };
            for to in v.links_in(path) {
                if let Some(&j) = known.get(to.as_str()) {
                    line(&mut h, i, j);
                }
            }
            if let Some(&o) = v.owner_of(path).and_then(|o| known.get(o.as_str())) {
                line(&mut h, i, o);
            }
            for l in &n.links {
                let name = l.split(['#', '|']).next().unwrap_or("").trim();
                if name.is_empty() || !ext(name).is_empty() || name.contains("://") || name.contains("{{") || v.linked(l, path).is_some() {
                    continue;
                }
                let name = last(name).to_string();
                let j = *ghosts.entry(fold(&name)).or_insert_with(|| {
                    let group = h.stars[i].group;
                    h.stars.push(Star {
                        path: String::new(),
                        name,
                        group,
                        near: vec![],
                        hub: false,
                        words: 0,
                        time: 0,
                        todos: 0,
                        picture: false,
                    });
                    h.stars.len() - 1
                });
                line(&mut h, i, j);
            }
        }
        h.count();
        h
    }
    fn count(&mut self) {
        self.groups.iter_mut().for_each(|g| g.stars = 0);
        for s in &self.stars {
            self.groups[s.group].stars += 1;
        }
    }
    /// Only some of it.
    pub fn only(&self, keep: impl Fn(usize) -> bool) -> Heaven {
        let mut new = vec![usize::MAX; self.stars.len()];
        let mut h = Heaven { groups: self.groups.clone(), ..Default::default() };
        for (i, s) in self.stars.iter().enumerate().filter(|s| keep(s.0)) {
            new[i] = h.stars.len();
            h.stars.push(s.clone());
        }
        for s in &mut h.stars {
            s.near = s.near.iter().map(|j| new[*j]).filter(|j| *j != usize::MAX).collect();
        }
        h.lines = self.lines.iter().map(|l| (new[l.0], new[l.1])).filter(|l| l.0 != usize::MAX && l.1 != usize::MAX).collect();
        h.count();
        h
    }
    /// What's linked with a note, and with that, as many steps as you say. The note about a whole section is linked with everything, so
    /// the way never goes on from there.
    pub fn around(&self, from: usize, steps: u8) -> HashSet<usize> {
        let mut all: HashSet<usize> = [from].into();
        let mut edge = vec![from];
        for _ in 0..steps {
            let mut next = vec![];
            for i in edge.iter().filter(|i| **i == from || !self.stars[**i].hub) {
                next.extend(self.stars[*i].near.iter().copied().filter(|j| all.insert(*j)));
            }
            edge = next;
        }
        all
    }
    /// The shortest way from one note to another along links. If there's one that doesn't pass the note about a whole section, that one.
    pub fn way(&self, from: usize, to: usize) -> Option<Vec<usize>> {
        for through_hubs in [false, true] {
            let mut came = vec![usize::MAX; self.stars.len()];
            came[from] = from;
            let mut line = std::collections::VecDeque::from([from]);
            while let Some(i) = line.pop_front() {
                if i == to {
                    let mut out = vec![to];
                    while *out.last().unwrap() != from {
                        out.push(came[*out.last().unwrap()]);
                    }
                    out.reverse();
                    return Some(out);
                }
                if i != from && self.stars[i].hub && !through_hubs {
                    continue;
                }
                for j in &self.stars[i].near {
                    if came[*j] == usize::MAX {
                        came[*j] = i;
                        line.push_back(*j);
                    }
                }
            }
        }
        None
    }
    pub fn notes(&self) -> usize {
        self.stars.iter().filter(|s| !s.ghost()).count()
    }
    /// Notes that aren't linked with any other.
    pub fn alone(&self) -> impl Iterator<Item = usize> + '_ {
        (0..self.stars.len()).filter(|i| self.stars[*i].near.is_empty() && !self.stars[*i].hub)
    }
}
/// The note a file belongs to, or the file itself.
fn owner(v: &Vault, path: &str) -> String {
    match v.section_of(path) {
        Some(_) => path.to_string(),
        None => v.owner_of(path).unwrap_or_else(|| path.to_string()),
    }
}
/// A note with another one in its line of related notes.
fn with_related(text: &str, name: &str) -> String {
    let link = format!("[[{name}]]");
    let (lines, end) = (text.lines().collect::<Vec<_>>(), if text.contains("\r\n") { "\r\n" } else { "\n" });
    if let Some(i) = lines.iter().rposition(|l| l.trim_start().to_lowercase().starts_with("related:")) {
        let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
        let l = out[i].trim_end().trim_end_matches(',').to_string();
        out[i] = if l.ends_with(':') { format!("{l} {link}") } else { format!("{l}, {link}") };
        return out.join(end) + if text.ends_with('\n') { end } else { "" };
    }
    format!("{}{end}{end}Related: {link}{end}", text.trim_end())
}

impl App {
    /// Opens the sky, or only what's around one note.
    pub fn open_sky(&mut self, around: Option<&str>) {
        self.open_sky_on(None, around)
    }
    /// Opens it on one part of your notes.
    pub fn open_sky_on(&mut self, part: Option<Part>, around: Option<&str>) {
        if self.v.gone {
            return;
        }
        self.s.add("sky");
        self.check_trophies();
        let before = self.s.sky.looked.1;
        self.s.sky.looked = (before, self.now);
        self.s.dirty = true;
        self.page(page::SkyPage::new(part, around));
    }
    /// How many notes and links there are.
    pub fn sky_count(&mut self) -> (usize, usize) {
        match self.stars.count {
            Some((e, n, l)) if e == self.edits => (n, l),
            _ => {
                let h = Heaven::of(&self.v);
                self.stars.count = Some((self.edits, h.notes(), h.lines.len()));
                (h.notes(), h.lines.len())
            }
        }
    }
    /// Writes a link to one note into another.
    pub fn link_to(&mut self, from: &str, to: &str) -> bool {
        let (a, b) = (stem(from).to_string(), stem(to).to_string());
        if self.v.links_in(from).iter().any(|l| l == to) {
            self.toasts.plain(format!("{a} is linked with {b} already."));
            return false;
        }
        let done = self.change(from, &format!("{a} isn't linked with {b} any more."), |t| Some(with_related(t, &b)));
        if done {
            self.s.add("linked");
            self.check_trophies();
        }
        done
    }
    /// Lets you choose what a note should be linked with.
    pub fn choose_link(&mut self, from: &str) {
        let have = self.v.related_to(from);
        let section = self.v.section_of(from);
        let mut list: Vec<String> = self
            .v
            .notes
            .keys()
            .filter(|p| *p != from && !hidden(p) && !self.v.is_index(p) && !have.contains(p) && self.v.section_of(p).is_some())
            .cloned()
            .collect();
        // Those of the same section first, and those that were changed last.
        list.sort_by_key(|p| (self.v.section_of(p) != section, std::cmp::Reverse(self.v.note(p).map_or(0, |n| n.time))));
        let q = from.to_string();
        self.note_box(&format!("What belongs to {}?", stem(from)), list, None, move |a, to| {
            if a.link_to(&q, to) {
                a.sound(Sound::Saved);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_note_has_its_section() {
        let root = std::env::temp_dir().join(format!("cm-sky-{}", std::process::id()));
        for (name, text) in [
            ("Home.md", "[[World]] [[Mira]]"),
            ("World/World.md", "# World"),
            ("World/Characters/Mira.md", "---\ntype: character\n---\nLives in [[Frostgate]] with [[Nobody yet]]."),
            ("World/Places/Frostgate.md", "---\ntype: place\n---\n"),
            ("World/Loose thought.md", "no type"),
            ("School/Design.md", "x"),
            ("Books/Dune.md", "x"),
            ("AI Brief.md", "x"),
            ("Daily/2027-01-01.md", "x"),
            ("Templates/Place.md", "---\ntype: place\n---\n"),
        ] {
            let p = root.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let v = Vault::load(&root, ["World", "Projects", "School", "Books"].map(String::from).to_vec(), root.join(".history"));
        let h = Heaven::of(&v);
        let at = |name: &str| h.stars.iter().position(|s| s.name == name).unwrap();
        let of = |name: &str| {
            let g = &h.groups[h.stars[at(name)].group];
            (g.part, g.name.as_str())
        };
        assert_eq!(of("Mira"), (Part::World, "Characters"));
        assert_eq!(of("Frostgate"), (Part::World, "Places"));
        assert_eq!(of("Nobody yet"), (Part::World, "Characters"));
        assert_eq!(of("World"), (Part::World, "World"));
        assert_eq!(of("Loose thought"), (Part::World, "World"));
        assert_eq!(of("Home"), (Part::Days, "Other notes"));
        assert_eq!(of("Design"), (Part::School, "School"));
        assert_eq!(of("Dune"), (Part::Days, "Books"));
        assert_eq!(of("2027-01-01"), (Part::Days, "Daily notes"));
        // A section without a note has no group, and layouts aren't notes.
        assert!(!h.groups.iter().any(|g| g.name == "Projects" || g.stars == 0));
        assert!(!h.stars.iter().any(|s| s.path.starts_with("Templates")));
        // One step around Mira: where she lives, who isn't there yet, and Home. From Home it goes no further.
        assert_eq!(h.around(at("Mira"), 1).len(), 4);
        assert_eq!(h.around(at("Mira"), 3).len(), 4);
        assert_eq!(h.way(at("Frostgate"), at("World")), Some(vec![at("Frostgate"), at("Mira"), at("Home"), at("World")]));
        assert_eq!(h.way(at("Frostgate"), at("Design")), None);
        let world = h.only(|i| h.groups[h.stars[i].group].part == Part::World);
        assert_eq!((world.stars.len(), world.lines.len()), (5, 2));
        std::fs::remove_dir_all(root).ok();
    }
    #[test]
    fn puts_a_related_line_at_the_end() {
        assert_eq!(with_related("# A\n\nText\n", "Frostgate"), "# A\n\nText\n\nRelated: [[Frostgate]]\n");
        assert_eq!(with_related("Text\n\nRelated: [[Mira]]\n", "Frostgate"), "Text\n\nRelated: [[Mira]], [[Frostgate]]\n");
        assert_eq!(with_related("Text\r\n\r\nRelated:\r\n", "Frostgate"), "Text\r\n\r\nRelated: [[Frostgate]]\r\n");
    }
}
