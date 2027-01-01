//! The tools in groups: the ones you use most, then what belongs together, each with its most useful tool first.
use crate::{
    app::*,
    base::Within,
    gfx::*,
    home::Item,
    sounds::Sound,
    tools::{ALL, TOOLS},
    ui::*,
};

pub struct Group {
    pub name: &'static str,
    pub icon: &'static str,
    pub keys: &'static [&'static str],
}
/// The first place at the top, and the last.
pub const MOST: usize = 0;
pub const EVERY: usize = GROUPS.len() + 1;
/// Between those two. A tool can be in several: the sky is where the notes are that it shows.
pub const GROUPS: [Group; 8] = [
    Group {
        name: "World",
        icon: "globe",
        keys: &[
            "cartography",
            "flyover",
            "sky:World",
            "times",
            "kin",
            "factions",
            "story",
            "causes",
            "thread",
            "knows",
            "canon",
            "citycut",
            "spell",
            "ladder",
            "lineages",
            "trade",
            "feasts",
            "wardrobe",
            "buildings",
            "meetings",
            "posters",
            "forms",
        ],
    },
    Group {
        name: "Study",
        icon: "graduation-cap",
        keys: &["session", "practise", "revise", "recall", "focus", "sky:School", "reader", "explain", "mixups", "sprint", "duel", "slide"],
    },
    Group {
        name: "Design",
        icon: "brush",
        keys: &[
            "boards",
            "colours",
            "wheel",
            "fonts",
            "work",
            "portfolio",
            "mockup",
            "picturelab",
            "critique",
            "present",
            "printcheck",
            "stress",
            "sums",
            "sheets",
            "psd",
            "trace",
            "realsize",
            "riso",
            "separations",
            "kerning",
            "projboard",
            "internships",
        ],
    },
    Group {
        name: "Draw and 3D",
        icon: "box",
        keys: &[
            "sketch",
            "model",
            "turntable",
            "queue",
            "guess",
            "materials",
            "skies",
            "coach",
            "slow",
            "samples",
            "realsize",
            "camera",
            "measure",
            "pose",
            "values",
            "lightball",
            "skin",
            "brushes",
        ],
    },
    Group {
        name: "Days",
        icon: "calendar",
        keys: &["calendar", "today", "plan", "sky:Days", "habits", "voice", "writing", "year", "time", "changed", "checkup", "reports"],
    },
    Group {
        name: "Laptop",
        icon: "monitor",
        keys: &[
            "browser", "gemini", "snip", "quick", "mini", "mirror", "layouts", "ontop", "commands", "phone", "disk", "convert", "fit",
            "rename", "desk", "rules",
        ],
    },
    Group { name: "Play", icon: "gamepad-2", keys: &["whereami", "couch", "combos", "trainer", "gametools", "mods", "joys", "bower"] },
    Group { name: "App", icon: "sliders-horizontal", keys: &["looks", "sounds", "scenes", "scapes", "ambient", "news", "guide"] },
];
/// Handy from the first day, before the app knows what you use.
const HANDY: [&str; 14] = [
    "sky",
    "calendar",
    "focus",
    "cartography",
    "boards",
    "session",
    "browser",
    "gemini",
    "snip",
    "looks",
    "today",
    "colours",
    "quick",
    "guide",
];

/// Every tool once, group after group.
pub fn in_order() -> Vec<&'static str> {
    let mut l: Vec<&'static str> = vec![];
    for k in GROUPS.iter().flat_map(|g| g.keys.iter()) {
        let k = k.split(':').next().unwrap_or(k);
        if !l.contains(&k) {
            l.push(k);
        }
    }
    l
}

impl App {
    /// The tools you open most, then handy ones, up to fourteen.
    pub fn most_used(&self) -> Vec<&'static str> {
        let times = |k: &str| self.s.tool_uses.get(k).copied().unwrap_or(0);
        let mut l: Vec<&'static str> = ALL.iter().map(|t| t.0).filter(|k| times(k) > 0).collect();
        let place = |k: &str| HANDY.iter().position(|h| *h == k).unwrap_or(HANDY.len());
        l.sort_by_key(|k| (std::cmp::Reverse(times(k)), place(k)));
        l.extend(HANDY.iter().filter(|k| times(k) == 0));
        l.truncate(HANDY.len());
        l
    }
    /// The tools of the group you're looking at. Tidied, only the ones you've opened.
    pub fn grouped(&self) -> Vec<Item> {
        let g = (self.s.tool_row as usize).min(EVERY);
        let mut keys: Vec<&'static str> = match g {
            MOST => self.most_used(),
            EVERY => in_order(),
            g => GROUPS[g - 1].keys.to_vec(),
        };
        if self.s.tidy_tools && g != MOST {
            let used: Vec<&'static str> =
                keys.iter().copied().filter(|k| self.s.tools_used.contains(k.split(':').next().unwrap_or(k))).collect();
            // (A group you've used nothing of stays whole, or there'd be nothing to press.)
            if !used.is_empty() {
                keys = used;
            }
        }
        let mut l: Vec<Item> = keys.into_iter().filter_map(|k| self.tool_item(k)).map(|i| Item { fixed: true, ..i }).collect();
        if g != EVERY {
            let n = ALL.len();
            l.push(Item {
                section: TOOLS.into(),
                fixed: true,
                text: "Every tool there is, group after group.".into(),
                ..self.plain_item("all:Tools", &format!("All {n} tools"), crate::home::What::More, "layout-grid", "facets", None)
            });
        }
        l
    }
    pub fn set_tool_group(&mut self, g: usize) {
        self.s.tool_row = g.min(EVERY) as u8;
        self.s.dirty = true;
        self.sound(Sound::Tick);
        self.renew_home();
        self.select(0, true);
    }
    pub fn tidy_tools(&mut self) {
        self.s.tidy_tools = !self.s.tidy_tools;
        self.s.dirty = true;
        self.sound(Sound::Tick);
        if self.s.tidy_tools && self.s.tools_used.is_empty() {
            self.toasts.plain("Nothing opened yet: tools you never open are hidden from now on.");
        }
        self.renew_home();
        self.select(0, true);
    }
    /// The row of group names above the tools. In a narrow window they lose their signs, then the row moves along with the one you're on.
    pub fn draw_groups(&mut self, y: f32) {
        let (u, edge) = (self.u, self.edge());
        self.ui.row = 2;
        let (h, gap) = (self.m(30.0, 42.0), 8.0 * u);
        let on = (self.s.tool_row as usize).min(EVERY);
        let tidy = self.s.tidy_tools;
        let mut l: Vec<(u64, &'static str, &'static str, Act)> = vec![(0, "Most used", "star", Act::None)];
        l.extend(GROUPS.iter().map(|g| (0, g.name, g.icon, Act::None)));
        l.push((0, "All", "layout-grid", Act::None));
        for (i, c) in l.iter_mut().enumerate() {
            (c.0, c.3) = (id(("group", i)), act(move |a| a.set_tool_group(i)));
        }
        let (said, icon) = if tidy { ("Tidied", "eye-off") } else { ("Tidy up", "eye") };
        l.push((id("group tidy"), said, icon, act(|a| a.tidy_tools())));
        let room = self.g.w - edge * 2.0;
        let long = |a: &App, signs: bool| l.iter().map(|c| a.pill_width(c.1, signs) + gap).sum::<f32>() - gap;
        let signs = long(self, true) <= room;
        let over = (long(self, signs) - room).max(0.0);
        let mut at = 0.0;
        if over > 0.0 {
            // What's under the keys counts, or else the group you're in.
            let i = l.iter().position(|c| c.0 == self.ui.focus).unwrap_or(on);
            let (from, w) = (l[..i].iter().map(|c| self.pill_width(c.1, signs) + gap).sum::<f32>(), self.pill_width(l[i].1, signs));
            at = (from + w / 2.0 - room / 2.0).within(0.0, over);
            self.g.soft_clip(r(edge - 6.0 * u, y - 6.0 * u, room + 12.0 * u, h + 12.0 * u), [24.0 * u, 0.0, 24.0 * u, 0.0]);
        }
        let mut x = edge - at;
        for (i, (key, name, icon, what)) in l.into_iter().enumerate() {
            let w = self.pill_width(name, signs);
            self.small(key, r(x, y, w, h), name, signs.then_some(icon), i == on, what);
            x += w + gap;
        }
        if over > 0.0 {
            self.g.unsoft();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_in_a_group() {
        let l = in_order();
        for t in ALL.iter() {
            assert!(l.contains(&t.0), "{} is in no group", t.0);
        }
        for k in &l {
            assert!(ALL.iter().any(|t| t.0 == *k), "{k} isn't a tool");
        }
        assert_eq!(l.len(), ALL.len());
        for k in HANDY {
            assert!(l.contains(&k), "{k}");
        }
    }
}
