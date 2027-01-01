//! The tools in groups, and tidying away the ones you never open.
use crate::{app::*, gfx::*, home::Item, sounds::Sound, ui::*};

pub const NAMES: [(&str, &str); 8] = [
    ("All", "layout-grid"),
    ("Study", "graduation-cap"),
    ("Make", "brush"),
    ("World", "globe"),
    ("Play", "gamepad-2"),
    ("Laptop", "monitor"),
    ("Days", "calendar"),
    ("App", "sliders-horizontal"),
];

/// Which group a tool is in (1 to 7).
pub fn of(key: &str) -> usize {
    match key {
        "explain" | "sprint" | "mixups" | "duel" | "practise" | "session" | "revise" | "recall" | "slide" | "focus" | "reader" => 1,
        "model" | "turntable" | "materials" | "guess" | "printcheck" | "kerning" | "mockup" | "stress" | "critique" | "present"
        | "queue" | "coach" | "boards" | "snip" | "portfolio" | "writing" | "sketch" | "work" | "mirror" | "colours" | "wheel"
        | "fonts" | "psd" | "values" | "lightball" | "skin" | "brushes" | "separations" | "riso" | "trace" | "pose" | "measure"
        | "camera" | "realsize" | "samples" | "slow" | "skies" | "sums" | "sheets" | "picturelab" => 2,
        "knows" | "trade" | "feasts" | "wardrobe" | "buildings" | "meetings" | "story" | "causes" | "canon" | "kin" | "cartography"
        | "ladder" | "spell" | "lineages" | "factions" | "forms" | "posters" | "citycut" | "flyover" | "thread" => 3,
        "couch" | "whereami" | "bower" | "scapes" | "scenes" | "ambient" | "combos" | "trainer" | "mods" | "tutorial" | "gametools"
        | "joys" => 4,
        "commands" | "phone" | "mini" | "quick" | "browser" | "layouts" | "desk" | "gemini" | "rules" | "fit" | "convert" | "rename"
        | "ontop" | "companions" | "disk" => 5,
        "today" | "plan" | "habits" | "year" | "time" | "changed" | "checkup" | "calendar" | "sky" | "times" | "voice" | "board"
        | "interns" | "reports" => 6,
        _ => 7,
    }
}

impl App {
    /// The tools of the group you're looking at, in group order. Tidied, only the ones you've opened.
    pub fn grouped(&self, mut l: Vec<Item>) -> Vec<Item> {
        let key = |i: &Item| i.id.strip_prefix("tool:").unwrap_or("").to_string();
        l.sort_by_key(|i| of(&key(i)));
        let g = self.s.tool_group as usize;
        if g > 0 {
            l.retain(|i| of(&key(i)) == g);
        }
        if self.s.tidy_tools && !self.s.tools_used.is_empty() {
            let used: Vec<Item> = l.iter().filter(|i| self.s.tools_used.contains(&key(i))).cloned().collect();
            // (A group you've used nothing of stays whole, or there'd be nothing to press.)
            if !used.is_empty() {
                l = used;
            }
        }
        l
    }
    pub fn set_tool_group(&mut self, g: u8) {
        self.s.tool_group = g;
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
    /// The row of group names above the tools.
    pub fn draw_groups(&mut self, y: f32) {
        let (u, edge) = (self.u, self.edge());
        self.ui.row = 2;
        let h = self.m(30.0, 42.0);
        let mut x = edge;
        let mut chip = |a: &mut App, key: u64, label: &str, icon, on: bool, act_: Act| {
            let w = a.pill_width(label, true);
            let b = r(x, y, w, h);
            if b.right() < a.g.w - edge {
                a.small(key, b, label, Some(icon), on, act_);
            }
            x += w + 8.0 * u;
        };
        for (i, (name, icon)) in NAMES.iter().enumerate() {
            let on = self.s.tool_group as usize == i;
            chip(self, id(("group", i)), name, *icon, on, act(move |a| a.set_tool_group(i as u8)));
        }
        let tidy = self.s.tidy_tools;
        chip(
            self,
            id("group tidy"),
            if tidy { "Tidied" } else { "Tidy up" },
            if tidy { "eye-off" } else { "eye" },
            false,
            act(|a| a.tidy_tools()),
        );
    }
}
