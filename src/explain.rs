//! What a setting does, for everything it can be set to. Only for settings that don't speak for themselves: the others have none.
use crate::{app::*, gfx::*, ui::*};

/// One thing a setting can be: its name, the choices it stands for, and what happens then. A switch that's on is choice 1.
pub struct Case {
    pub name: &'static str,
    pub of: &'static [usize],
    pub says: &'static str,
}
const fn on(says: &'static str) -> Case {
    Case { name: "On", of: &[1], says }
}
const fn off(says: &'static str) -> Case {
    Case { name: "Off", of: &[0], says }
}
const fn case(name: &'static str, of: &'static [usize], says: &'static str) -> Case {
    Case { name, of, says }
}

static WHY: &[(&str, &[Case])] = &[
    // Start
    (
        "close ask",
        &[
            on("Close on Home asks first, so one wrong press doesn't stop your timer or your music."),
            off("Close on Home closes the app at once. Restart and Shut down still ask."),
        ],
    ),
    (
        "close yes",
        &[
            case("No", &[0], "Pressing Enter twice by accident changes nothing."),
            case("Yes", &[1], "Pressing Enter twice closes the app. The same goes for Restart and Shut down."),
        ],
    ),
    (
        "hotkey",
        &[
            case("None", &[0], "Closing the window closes the app, unless a timer still has to ring or the mini window is open."),
            case(
                "With a key",
                &[1, 2, 3, 4],
                "Closing the window only hides it. The key brings it back at once. Until then it needs about 10 MB of memory. \
                 Close on Home ends it for good.",
            ),
        ],
    ),
    // Look
    (
        "effects",
        &[
            case("Automatic", &[0], "They move, but take a break while a game or a render keeps your processor busy."),
            case("Always on", &[1], "They never stop, not even on battery or when the menu stutters because of it."),
            case("Off", &[2], "Backgrounds stand still and there's no weather. The menu asks the least of your computer this way."),
        ],
    ),
    (
        "saver",
        &[
            on("On battery there's no weather and backgrounds stand still. They're back as soon as you plug in."),
            off("Everything keeps moving on battery too, which empties it sooner."),
        ],
    ),
    // Sounds
    (
        "under music",
        &[
            on("While a song, a video or a soundscape plays, the menu's sounds are about half as loud."),
            off("The menu is always as loud as you set it."),
        ],
    ),
    (
        "night",
        &[
            case("Never", &[0], "The menu is as loud at night as it is during the day."),
            case("Soft", &[1, 3], "Between those hours, the menu's sounds are at a third of their volume."),
            case("Silent", &[2, 4], "Between those hours, the menu makes no sound. A timer you set still rings, but softly."),
        ],
    ),
    (
        "playing",
        &[
            on(
                "Songs and videos from Spotify, your browser and other programs show up in the Control Centre, on Today and in Music. P pauses them.",
            ),
            off("The app doesn't look at other programs. What you play inside the app still shows up."),
        ],
    ),
    (
        "small player",
        &[
            on(
                "While something plays, a small bar in the corner shows what it is, with buttons to pause and skip. Click it for the large player.",
            ),
            off("The corner stays empty. V opens the large player."),
        ],
    ),
    (
        "songs",
        &[
            on(
                "Stay on a tile for a moment and its song fades in. It stops when you go on or play something else. You give a note its song in its options.",
            ),
            off("Nothing starts to play by itself. Notes keep their songs."),
        ],
    ),
    // Notes
    (
        "weekly backup",
        &[
            on("Once a week, all your notes and boards go into one zip file beside the app. The last ten are kept."),
            off("Only when you press Do it now. Either way, a copy is kept of every note before you change it here."),
        ],
    ),
    (
        "copied",
        &[
            on(
                "Y shows the last twelve texts and pictures you copied, so you can use them again. They're gone when the app closes, and passwords from a password manager are never kept.",
            ),
            off("The app doesn't look at what you copy, and forgets what it had."),
        ],
    ),
    // Keys
    (
        "quick key",
        &[
            case("None", &[0], "You open the bar from Tools."),
            case(
                "With a key",
                &[1, 2, 3, 4],
                "The key opens the bar over any program. For that, the app stays ready when you close its window, which needs about 10 MB of memory.",
            ),
        ],
    ),
    (
        "answers",
        &[
            on("The answer comes up in a small card, and you stay where you are. A click on it opens the whole search in the app."),
            off("Ctrl + Enter opens the results of your search engine as a page."),
        ],
    ),
    (
        "answer secs",
        &[
            case(
                "A time",
                &[0, 1, 2, 3, 4, 5],
                "Then the card fades away. With your mouse over it, it stays, and the time starts again when you leave.",
            ),
            case("Until you close it", &[6], "The card stays on top of everything until you click its cross or ask something else."),
        ],
    ),
    (
        "web here",
        &[
            on("Results open on a page in the app, and Esc brings you back to where you were."),
            off("Results open in your own browser, with your add-ons and bookmarks."),
        ],
    ),
    (
        "screen keys",
        &[
            on("With a controller in your hands, a keyboard comes up wherever you can type. It goes away when you use the real one."),
            off("You always type on the real keyboard."),
        ],
    ),
];
pub fn why(key: &str) -> Option<&'static [Case]> {
    WHY.iter().find(|w| w.0 == key).map(|w| w.1)
}

/// Beside the settings, or below them in a narrow window: what the setting you're at does.
#[derive(Default)]
pub struct Panel {
    /// The setting it's about.
    pub key: &'static str,
    title: String,
    /// The choice it's at.
    now: usize,
    since: f64,
    /// How high it was last.
    pub high: f32,
}
/// A press on one of the cases.
pub const CASE: u32 = 3000;
impl Panel {
    /// The setting you're at now. It stays until you go to another one.
    pub fn at(&mut self, a: &mut App, key: &'static str, title: &str, now: usize) {
        if key != self.key {
            // A panel that wasn't there comes in as a whole, not its words after it.
            if why(self.key).is_some() {
                self.since = a.t;
            }
            self.key = key;
            self.title = title.into();
        }
        self.now = now;
    }
    pub fn away(&mut self) {
        self.key = "";
    }
    pub fn state(&self) -> String {
        match why(self.key).and_then(|l| l.iter().find(|c| c.of.contains(&self.now))) {
            Some(c) => format!("explains {}: {}", self.title, c.name),
            None => "explains nothing".into(),
        }
    }
    /// What was pressed: the setting and the choice it goes to.
    pub fn pressed(&self, n: u32) -> Option<(&'static str, i32)> {
        let c = why(self.key)?.get((n - CASE) as usize)?;
        Some((self.key, *c.of.first()? as i32))
    }
    /// `low`: it floats at the bottom of this place instead of standing at its top.
    pub fn draw(&mut self, a: &mut App, b: R, low: bool) {
        let u = a.u;
        let list = why(self.key);
        let k = a.ui.ease_from(id("explains"), 0.0, list.is_some() as u8 as f32, 0.2);
        let Some(list) = list.filter(|_| k > 0.0) else {
            self.high = 0.0;
            return;
        };
        let words = a.ui.since(self.since, 0.0, 0.2);
        let pad = a.m(14.0, 22.0);
        let (big, name, text) =
            (font(a.m(15.5, 22.0)).bold().lines(2), font(a.m(13.0, 17.0)).weight(600), font(a.m(12.5, 16.0)).height(1.42).lines(0).prose());
        let mark = a.m(14.0, 18.0);
        let gap = 8.0 * u;
        // Below a narrow list they stand beside each other, so they hide less of it.
        let cols = if low && b.w / list.len() as f32 > 215.0 * a.px() { list.len() } else { 1 };
        let cw = (b.w - gap * (cols + 1) as f32) / cols as f32;
        let inner = cw - pad * 1.5 - mark - 10.0 * u;
        let said: Vec<_> = list.iter().map(|c| (a.g.words(c.name, name, inner), a.g.words(c.says, text, inner))).collect();
        let highs: Vec<f32> = said.iter().map(|(n, s)| n.h + 3.0 * u + s.h + pad * 1.15).collect();
        let title = a.g.words(&self.title, big, b.w - pad * 2.0);
        let top = pad * 0.85 + title.h + 10.0 * u;
        let cases = if cols > 1 {
            highs.iter().cloned().fold(0.0, f32::max)
        } else {
            highs.iter().sum::<f32>() + gap * 0.5 * (highs.len() - 1) as f32
        };
        let high = top + cases + gap;
        let shown = a.ui.ease(id("explains high"), high, 0.2);
        self.high = shown;
        let c = r(b.x, if low { b.bottom() - shown } else { b.y } + (1.0 - k) * 10.0 * u, b.w, shown);
        a.g.save();
        a.g.fade(k);
        if low {
            a.panel(c, 16.0 * u);
        } else {
            a.g.block(c, 16.0 * u, white(0.07));
        }
        a.g.say(&title, c.x + pad, c.y + pad * 0.85, white(words));
        a.ui.row = 9000;
        let mut y = c.y + top;
        for (i, ((n, s), h)) in said.iter().zip(&highs).enumerate() {
            let on = list[i].of.contains(&self.now);
            let q = if cols > 1 { r(c.x + gap + (cw + gap) * i as f32, y, cw, cases) } else { r(c.x + gap, y, cw, *h) };
            let key = id(("case", i));
            a.ui.put(&a.g, key, q, if list[i].of.len() == 1 { Act::Tell(CASE + i as u32) } else { Act::None }).mouse_only = true;
            let hot = a.ui.hot(key) && list[i].of.len() == 1 && !on;
            let lit = a.ui.ease(
                key ^ 7,
                if on {
                    0.12
                } else if hot {
                    0.06
                } else {
                    0.0
                },
                0.18,
            );
            a.g.block(q, 11.0 * u, white(lit));
            let (x, ty) = (q.x + pad * 0.7, q.y + pad * 0.55);
            let (mx, my) = (x + mark / 2.0, ty + n.h / 2.0);
            let full = a.ui.ease(key ^ 9, on as u8 as f32, 0.18);
            a.g.ring(mx, my, mark / 2.0 - 1.0, a.m(1.4, 1.8), white(if on { 1.0 } else { 0.45 } * words));
            if full > 0.0 {
                a.g.dot(mx, my, mark * 0.26 * full, white(words));
            }
            let tx = x + mark + 10.0 * u;
            a.g.say(n, tx, ty, white(if on { 1.0 } else { 0.8 } * words));
            a.g.say(s, tx, ty + n.h + 3.0 * u, white(if on { 0.86 } else { 0.62 } * words));
            if cols == 1 {
                y += h + gap * 0.5;
            }
        }
        a.g.restore();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every choice has exactly one explanation, and nothing is explained that isn't there.
    #[test]
    fn covers_every_choice() {
        for (key, l) in WHY {
            let mut all: Vec<usize> = l.iter().flat_map(|c| c.of).copied().collect();
            all.sort();
            assert_eq!(all, (0..all.len()).collect::<Vec<_>>(), "{key}");
            for c in *l {
                assert!(c.says.ends_with('.') && c.says.len() < 190, "{key}: {}", c.says);
            }
        }
    }
}
