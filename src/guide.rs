//! Showing you around: the main things, one card at a time. It opens by itself the very first time, and from Tools after that.
use crate::{app::*, gfx::*, pics::Src, sounds::Sound, ui::*};

struct Step {
    icon: &'static str,
    art: (&'static str, usize),
    title: &'static str,
    text: &'static str,
    /// The keys worth remembering, and what each does.
    keys: &'static [(&'static str, &'static str)],
    try_it: Option<fn(&mut App)>,
}

const STEPS: [Step; 12] = [
    Step {
        icon: "sparkles",
        art: ("horizon", 2),
        title: "Welcome to Bowerbird",
        text: "Your notes, studies, world, games and music in one place. A minute to show you around: skip it whenever you like.",
        keys: &[("Arrows", "Move"), ("Enter", "Open"), ("Esc", "Go back")],
        try_it: None,
    },
    Step {
        icon: "house",
        art: ("ribbons", 1),
        title: "Home",
        text: "The categories stand in one line. What's in the one you're on hangs below it: left and right change category, up and down choose.",
        keys: &[("← →", "Category"), ("↑ ↓", "Choose"), ("Q E", "Switch section")],
        try_it: None,
    },
    Step {
        icon: "search",
        art: ("aurora", 3),
        title: "Find anything, ask anything",
        text: "One line finds notes, apps, games, pages and words inside your PDFs. It asks Google's AI too.",
        keys: &[("/", "Search"), ("Ctrl Enter", "Ask Google")],
        try_it: Some(|a| a.open_search()),
    },
    Step {
        icon: "notebook-pen",
        art: ("lights", 4),
        title: "Your notes",
        text: "The same notes as in Obsidian, as they are. Read them, tick their to-dos, or write; writing mode leaves only your words.",
        keys: &[("N", "Quick note"), ("Ctrl E", "Write"), ("Ctrl Shift W", "Writing mode")],
        try_it: None,
    },
    Step {
        icon: "graduation-cap",
        art: ("halo", 2),
        title: "Studying",
        text: "A revision plan up to each exam, study cards that come back before you forget, and picture cards for design work.",
        keys: &[("L", "Practise"), ("J", "Study session")],
        try_it: Some(|a| a.open_tool("revise")),
    },
    Step {
        icon: "globe",
        art: ("horizon", 5),
        title: "Your world",
        text: "Places, characters and factions; a map you can draw yourself, family trees, a timeline and a sky of your notes.",
        keys: &[("H", "Timeline"), ("G", "Sky of notes")],
        try_it: Some(|a| a.open_cartography()),
    },
    Step {
        icon: "picture-in-picture-2",
        art: ("ribbons", 3),
        title: "Floating windows",
        text: "Float a page, a film, music, a note or another program's window, and keep working. Up to ten, any size.",
        keys: &[("Ctrl P", "Float it"), ("Ctrl Shift P", "Close them all"), ("Ctrl Shift L", "Layouts")],
        try_it: None,
    },
    Step {
        icon: "globe",
        art: ("aurora", 1),
        title: "The web and music",
        text: "A browser without ads, Gemini, and Spotify and YouTube playing inside the app while you do other things.",
        keys: &[("Ctrl G", "Gemini"), ("V", "Player")],
        try_it: Some(|a| a.open_tool("browser")),
    },
    Step {
        icon: "crop",
        art: ("lights", 2),
        title: "Catch things as they come",
        text: "Cut out a part of the screen, say a voice note, or draw with the mouse or a pen. Each lands in a note.",
        keys: &[("Ctrl Shift S", "Snip"), ("F9", "Voice note"), ("Ctrl Shift D", "Sketch")],
        try_it: Some(|a| a.open_sketch(None)),
    },
    Step {
        icon: "wand-sparkles",
        art: ("halo", 6),
        title: "Make it yours",
        text: "Colours, glass, fonts and weather in the Look studio, every sound in the Sound studio, and soundscapes to study with.",
        keys: &[("R", "Soundscapes"), ("C", "Control Centre")],
        try_it: Some(|a| a.open_tool("looks")),
    },
    Step {
        icon: "gamepad-2",
        art: ("ribbons", 5),
        title: "With a controller",
        text: "Cross opens, circle goes back, triangle searches, and pressing the left stick reaches floating windows. A keyboard comes up when you type.",
        keys: &[("✕", "Open"), ("○", "Back"), ("△", "Search"), ("L3", "Floats")],
        try_it: None,
    },
    Step {
        icon: "check",
        art: ("horizon", 4),
        title: "That's the main of it",
        text: "Tools holds everything else. Every key is one press away, and this tour is in Tools as “Show me around”.",
        keys: &[("?", "All keys")],
        try_it: None,
    },
];

#[derive(Default)]
pub struct Guide {
    at: usize,
    came: f64,
}

impl App {
    pub fn open_guide(&mut self) {
        self.s.tour_due = false;
        self.s.news = false;
        self.s.dirty = true;
        self.s.add("tour");
        let came = self.t;
        self.page(Guide { at: 0, came });
    }
    /// The first time it opens by itself, when nothing else is going on.
    pub fn tend_guide(&mut self) {
        if self.s.tour_due
            && self.tells_news
            && self.in_front
            && self.t > 2.5
            && self.views.is_empty()
            && self.intro.is_none()
            && self.starting.is_none()
        {
            self.open_guide();
        }
    }
}

impl Guide {
    fn turn(&mut self, a: &mut App, by: i32) {
        let to = self.at as i32 + by;
        if to < 0 {
            return a.sound(Sound::End);
        }
        if to >= STEPS.len() as i32 {
            a.sound(Sound::Saved);
            return a.close(false);
        }
        (self.at, self.came) = (to as usize, a.t);
        a.sound(Sound::Page);
    }
}

impl View for Guide {
    fn name(&self) -> &'static str {
        "guide"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!("step {} of {}: {}", self.at + 1, STEPS.len(), STEPS[self.at].title)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Next"), (Cap::Back, "Skip")]
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        let (kind, palette) = STEPS[self.at].art;
        Some(Src::Paint(kind, STEPS[self.at].title.into(), Some(palette)))
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, u, edge) = (a.g.w, a.g.h, a.u, a.edge());
        let s = &STEPS[self.at];
        a.g.block(r(0.0, 0.0, w, h), 0.0, [0.02, 0.03, 0.05, 0.55]);
        // Each card comes up softly from a little below.
        let k = if a.ui.calm { 1.0 } else { glide(((a.t - self.came) / 0.45).clamp(0.0, 1.0) as f32) };
        if k < 1.0 {
            a.ui.moving = true;
        }
        let drop = (1.0 - k) * 24.0 * u;
        let wide = (a.m(820.0, 1100.0)).min(w - edge * 2.0);
        let x = (w - wide) / 2.0;
        let title = a.g.words(s.title, font(a.m(34.0, 54.0)).weight(600).title().lines(2), wide);
        let text = a.g.words(s.text, font(a.m(17.0, 25.0)).height(1.5).lines(5), wide);
        let is = a.m(64.0, 96.0);
        let keys_h = a.m(30.0, 44.0);
        let ph = a.m(38.0, 56.0);
        let total = is + 26.0 * u + title.h + 14.0 * u + text.h + 30.0 * u + keys_h + 46.0 * u + ph;
        let mut y = ((h - total) / 2.0).max(20.0 * u) + drop;
        a.g.block(r((w - is) / 2.0, y, is, is), is / 2.0, white(0.12 * k));
        a.g.icon(s.icon, (w - is * 0.52) / 2.0, y + is * 0.24, is * 0.52, 1.8, white(k));
        y += is + 26.0 * u;
        a.g.say(&title, x + (wide - title.w) / 2.0, y, white(k));
        y += title.h + 14.0 * u;
        a.g.say(&text, x + (wide - text.w) / 2.0, y, white(0.86 * k));
        y += text.h + 30.0 * u;
        // The keys, in a row.
        let kt = font(a.m(13.0, 19.0)).weight(600);
        let wt = font(a.m(13.0, 19.0));
        let widths: Vec<(f32, f32)> = s.keys.iter().map(|(cap, what)| (a.g.wide(cap, kt) + 20.0 * u, a.g.wide(what, wt))).collect();
        let row: f32 = widths.iter().map(|w| w.0 + 8.0 * u + w.1).sum::<f32>() + 26.0 * u * (s.keys.len() as f32 - 1.0);
        let mut kx = (w - row) / 2.0;
        for ((cap, what), (cw, ww)) in s.keys.iter().zip(&widths) {
            a.g.block(r(kx, y, *cw, keys_h), 7.0 * u, white(0.16 * k));
            a.g.text(cap, kx + 10.0 * u, y + keys_h * 0.5 - a.m(9.0, 13.0), kt, *cw, white(0.96 * k));
            a.g.text(what, kx + cw + 8.0 * u, y + keys_h * 0.5 - a.m(9.0, 13.0), wt, ww + 4.0, white(0.68 * k));
            kx += cw + 8.0 * u + ww + 26.0 * u;
        }
        y += keys_h + 46.0 * u;
        // The buttons.
        a.ui.row = 3;
        let next = id("guide next");
        a.ui.fallback = next;
        let last = self.at + 1 == STEPS.len();
        let bw = a.m(150.0, 210.0);
        let count = 2 + s.try_it.is_some() as usize + (self.at > 0) as usize - if last { 1 } else { 0 };
        let mut bx = (w - count as f32 * bw - (count - 1) as f32 * 12.0 * u) / 2.0;
        if self.at > 0 {
            a.pill(id("guide back"), (bx, y), "Back", None, bw, false, Act::Tell(2));
            bx += bw + 12.0 * u;
        }
        a.pill(next, (bx, y), if last { "Start" } else { "Next" }, None, bw, true, Act::Tell(1));
        bx += bw + 12.0 * u;
        if let Some(go) = s.try_it {
            a.pill(id("guide try"), (bx, y), "Try it", None, bw, false, act(go));
            bx += bw + 12.0 * u;
        }
        if !last {
            a.pill(id("guide skip"), (bx, y), "Skip", None, bw, false, Act::Tell(3));
        }
        // Where you are.
        let dot = 8.0 * u;
        let across = STEPS.len() as f32 * dot * 2.2;
        for i in 0..STEPS.len() {
            let on = i == self.at;
            let b = r((w - across) / 2.0 + i as f32 * dot * 2.2, h - 40.0 * u, if on { dot * 1.8 } else { dot }, dot);
            a.g.block(b, dot / 2.0, if on { accent(1.0) } else { white(0.3) });
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => self.turn(a, 1),
            2 => self.turn(a, -1),
            _ => a.close(true),
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        match p.key {
            Key::PageDown => self.turn(a, 1),
            Key::PageUp => self.turn(a, -1),
            _ => return false,
        }
        true
    }
}
