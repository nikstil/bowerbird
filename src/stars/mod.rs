//! The sky of notes: a star atlas drawn from your notes. Every note is a star on a figure, and notes that are linked have a line
//! between them. Your world has one hemisphere and everything else the other.
//!
//! `figures` holds the drawings, `place` finds a place for each star, `chart` draws what's behind them, `loose` finds links that are
//! still missing, and `page` is where you fly around.
use crate::{app::*, base::*, boxes::*, field::*, gfx::*, pics::*, sounds::Sound, ui::*, vault::*};
use chart::GOLD;
use figures::FIGURES;
use std::{collections::HashMap, rc::Rc};

mod chart;
mod figures;
mod loose;
mod page;
mod place;

/// A note, or a name that's linked but has no note yet.
pub struct Star {
    /// Empty for a name without a note.
    pub path: String,
    pub name: String,
    pub group: usize,
    pub colour: Colour,
    /// The stars it has a line to.
    pub near: Vec<usize>,
    /// The note about a whole section, in the middle of it.
    pub hub: bool,
}
impl Star {
    pub fn ghost(&self) -> bool {
        self.path.is_empty()
    }
}
pub struct Group {
    pub name: String,
    pub colour: Colour,
    pub hub: Option<usize>,
    /// Which hemisphere it's in, and which figure it is. None stands around the middle.
    pub half: usize,
    pub figure: Option<usize>,
    /// The kind of world note it's for.
    pub kind: Option<&'static Kind>,
    /// How many stars it has.
    pub stars: usize,
}
#[derive(Default)]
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
}

/// What it remembers.
#[derive(Clone, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct SkySet {
    /// Pairs that shouldn't be linked. The second is empty for a note that may stay alone.
    pub left: Vec<(String, String)>,
    /// The place of each note on its figure, so it's still there tomorrow.
    pub at: std::collections::BTreeMap<String, u16>,
}

/// The figure of each kind of thing in a world, in the order of KINDS.
const KIND_FIGURES: [&str; 8] = ["tower", "wanderer", "banner", "dragon", "key", "comet", "sun", "vase"];
/// The figures for sections of your own.
const SPARE: [&str; 3] = ["ship", "whale", "glass"];
fn tint(figure: usize) -> Colour {
    let t = FIGURES[figure].tint;
    rgba((t >> 16) as u8, (t >> 8) as u8, t as u8, 1.0)
}
/// Notes for programs and layouts, not for you.
fn hidden(path: &str) -> bool {
    path.starts_with("Templates/") || matches!(path, "AGENTS.md" | "CLAUDE.md")
}
impl Heaven {
    pub fn of(v: &Vault) -> Heaven {
        let mut h = Heaven::default();
        let shown = || v.notes.iter().filter(|n| !hidden(n.0));
        let world = shown().any(|n| v.section_of(n.0).as_deref() == Some("World"));
        let group = |h: &mut Heaven, name: &str, half: usize, figure: Option<&str>, kind: Option<&'static Kind>| {
            let figure = figure.map(figures::figure);
            let colour = figure.map_or(GOLD, tint);
            h.groups.push(Group { name: name.into(), colour, hub: None, half, figure, kind, stars: 0 });
            h.groups.len() - 1
        };
        // Your world: its rose in the middle, and a figure for each kind of thing around it.
        let kinds: Vec<usize> = if world {
            let mid = group(&mut h, "World", 0, None, None);
            KINDS.iter().zip(KIND_FIGURES).map(|(k, f)| group(&mut h, k.many, 0, Some(f), Some(k))).chain([mid]).collect()
        } else {
            vec![]
        };
        // Everything else, with a figure for each section.
        let half = world as usize;
        let home = group(&mut h, "Home", half, None, None);
        let mut spare: Vec<&str> = SPARE.to_vec();
        let mut sections: HashMap<String, usize> = HashMap::new();
        for name in v.sections.iter().filter(|s| !(world && s.as_str() == "World")).cloned().chain([String::new()]) {
            let section = (!name.is_empty()).then_some(name.as_str());
            // Only one that has notes gets a figure.
            if !shown().any(|n| n.0 != "Home.md" && v.section_of(&owner(v, n.0)).as_deref() == section) {
                continue;
            }
            let figure = match name.as_str() {
                "Projects" => "dividers",
                "School" => "owl",
                "" => "moth",
                // A section of your own keeps the same one, as long as no other took it.
                _ => {
                    if spare.is_empty() {
                        spare = SPARE.to_vec();
                    }
                    spare.remove(crate::paint::seed_of(&name) as usize % spare.len())
                }
            };
            let label = if name.is_empty() { "Your other notes" } else { last(&name) };
            sections.insert(name.clone(), group(&mut h, label, half, Some(figure), None));
        }
        let mut known: HashMap<&str, usize> = HashMap::new();
        for (path, n) in shown() {
            // Files of a note belong to where that note is.
            let section = v.section_of(&owner(v, path)).unwrap_or_default();
            let hub = v.is_index(path) || path == "Home.md";
            let group = if path == "Home.md" {
                home
            } else if world && section == "World" {
                let kind = v.kind_of(path).and_then(|k| KINDS.iter().position(|x| x.id == k.id)).filter(|_| !hub);
                kind.map_or(kinds[KINDS.len()], |k| kinds[k])
            } else {
                sections.get(&section).copied().unwrap_or(home)
            };
            known.insert(path, h.stars.len());
            if hub {
                h.groups[group].hub.get_or_insert(h.stars.len());
            }
            let colour = h.groups[group].colour;
            h.stars.push(Star { path: path.clone(), name: n.name.clone(), group, colour, near: vec![], hub });
        }
        let line = |h: &mut Heaven, a: usize, b: usize| {
            if a != b && !h.stars[a].near.contains(&b) {
                h.stars[a].near.push(b);
                h.stars[b].near.push(a);
                h.lines.push((a.min(b), a.max(b)));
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
                    let (group, colour) = (h.stars[i].group, white(1.0));
                    h.stars.push(Star { path: String::new(), name, group, colour, near: vec![], hub: false });
                    h.stars.len() - 1
                });
                line(&mut h, i, j);
            }
        }
        for s in &h.stars {
            h.groups[s.group].stars += 1;
        }
        h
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
        if self.v.gone {
            return;
        }
        self.s.add("sky");
        self.check_trophies();
        self.page(page::SkyPage::new(around));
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
        let done = self.change(from, &format!("{a} is linked with {b}"), |t| Some(with_related(t, &b)));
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
    fn every_note_has_a_figure() {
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
            ("Templates/Place.md", "---\ntype: place\n---\n"),
        ] {
            let p = root.join(name);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
        let v = Vault::load(&root, ["World", "Projects", "School", "Books"].map(String::from).to_vec(), root.join(".history"));
        let h = Heaven::of(&v);
        let of = |name: &str| {
            let g = &h.groups[h.stars.iter().find(|s| s.name == name).unwrap().group];
            (g.half, g.figure.map_or("-", |f| FIGURES[f].name))
        };
        assert_eq!(of("Mira"), (0, "wanderer"));
        assert_eq!(of("Frostgate"), (0, "tower"));
        assert_eq!(of("Nobody yet"), (0, "wanderer"));
        assert_eq!(of("World"), (0, "-"));
        assert_eq!(of("Loose thought"), (0, "-"));
        assert_eq!(of("Home"), (1, "-"));
        assert_eq!(of("Design"), (1, "owl"));
        assert_eq!(of("AI Brief"), (1, "moth"));
        assert!(SPARE.contains(&of("Dune").1));
        // Every kind of a world has its figure, even without a note. A section without one has none.
        assert_eq!(h.groups.iter().filter(|g| g.half == 0 && g.figure.is_some()).count(), 8);
        assert!(!h.groups.iter().any(|g| g.name == "Projects" || g.name == "Templates"));
        assert!(!h.stars.iter().any(|s| s.path.starts_with("Templates")));
        std::fs::remove_dir_all(root).ok();
    }
    #[test]
    fn puts_a_related_line_at_the_end() {
        assert_eq!(with_related("# A\n\nText\n", "Frostgate"), "# A\n\nText\n\nRelated: [[Frostgate]]\n");
        assert_eq!(with_related("Text\n\nRelated: [[Mira]]\n", "Frostgate"), "Text\n\nRelated: [[Mira]], [[Frostgate]]\n");
        assert_eq!(with_related("Text\r\n\r\nRelated:\r\n", "Frostgate"), "Text\r\n\r\nRelated: [[Frostgate]]\r\n");
    }
}
