//! What's new: every new thing as a card that leads to it, with a mark on the ones you've tried.
use crate::base::Within;
use crate::{
    app::*,
    gfx::*,
    pages::{Body, page_key},
    pics::Src,
    ui::*,
};

struct New {
    /// The counter that says whether you've tried it.
    count: &'static str,
    title: &'static str,
    text: &'static str,
    icon: &'static str,
    art: (&'static str, usize),
    /// The key that opens it from the menu.
    key: &'static str,
    go: fn(&mut App),
}
/// "2.1"
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"));
const fn new(
    count: &'static str,
    title: &'static str,
    text: &'static str,
    icon: &'static str,
    art: (&'static str, usize),
    key: &'static str,
    go: fn(&mut App),
) -> New {
    New { count, title, text, icon, art, key, go }
}
const BIG: [New; 12] = [
    new(
        "revise",
        "Revision plan",
        "What is on each exam, spread over the days up to it. It replans when you miss one.",
        "graduation-cap",
        ("trails", 1),
        "",
        |a| a.open_revise(),
    ),
    new("recall", "Picture cards", "Cover part of a design work, then name it, who made it and when.", "images", ("facets", 6), "", |a| {
        a.open_recall()
    }),
    new("work", "Work shelf", "Your latest Blender and Photoshop files, with their pictures.", "layers", ("weave", 8), "", |a| {
        a.open_work()
    }),
    new(
        "snipped",
        "Screen snip",
        "Cut out part of the screen, draw on it, and keep it or float it.",
        "crop",
        ("ribbons", 3),
        "Ctrl+Shift+S",
        |a| a.snip(),
    ),
    new(
        "layout",
        "Window layouts",
        "Save where your floating windows are, such as for study, and bring them back.",
        "layout-dashboard",
        ("crests", 5),
        "Ctrl+Shift+L",
        |a| a.open_layouts(),
    ),
    new("browser", "Browser without ads", "Any website inside the app, with ads and trackers kept out.", "globe", ("aurora", 2), "", |a| {
        a.open_browser()
    }),
    new("map studio", "Map studio", "Draw coasts, rivers and borders: that is your world map.", "mountain", ("horizon", 10), "", |a| {
        a.open_cartography()
    }),
    new("kin", "Family trees", "Families and factions, drawn from what your notes say.", "users", ("halo", 6), "", |a| a.open_kin()),
    new("portfolio", "Portfolio", "Pick your best work and get a clean page and a PDF.", "file-text", ("trails", 9), "", |a| {
        a.open_portfolio()
    }),
    new("writing mode", "Writing mode", "Only your words, soft keys and a word goal.", "pencil", ("halo", 2), "Ctrl+Shift+W", |a| {
        a.open_writing()
    }),
    new("sketch pad", "Sketch pad", "Draw with the mouse or a pen, straight into a note.", "pencil", ("weave", 4), "Ctrl+Shift+D", |a| {
        a.open_sketch(None)
    }),
    new("voice note", "Voice notes", "Hold F9 and talk. It lands in your Inbox.", "mic", ("ribbons", 5), "F9", |a| a.voice()),
];
const MORE: [New; 48] = [
    new("slide", "Slide catcher", "Copy a lecture slide: its picture and words are kept and searchable.", "clipboard", ("", 0), "", |a| {
        a.catch_slide()
    }),
    new("safe copies", "Safe copies", "A dated copy of a Blender or Photoshop file each time you save it.", "archive", ("", 0), "", |a| {
        a.open_work()
    }),
    new("mirrored", "Float a window", "A live view of another program on top, like a render.", "picture-in-picture-2", ("", 0), "", |a| {
        a.pick_mirror()
    }),
    new("desk", "Desk", "The time, exams and to-dos on your second screen.", "clock", ("", 0), "", |a| a.open_desk()),
    new("autostart", "Start with Windows", "Off unless you switch it on.", "zap", ("", 0), "", |a| a.open_settings_named("Start")),
    new("tour", "Show me around", "The main things, one card at a time.", "sparkles", ("", 0), "", |a| a.open_guide()),
    new(
        "floated",
        "Floating windows",
        "Pages, films, music and notes in small windows of their own. Up to ten.",
        "picture-in-picture-2",
        ("", 0),
        "Ctrl P",
        |a| {
            a.open_tool("calendar");
            a.settle();
            a.pop_out();
        },
    ),
    new(
        "gemini",
        "Gemini",
        "Google's assistant, inside the app. Your chat stays while you do other things.",
        "message-circle-more",
        ("", 0),
        "Ctrl G",
        |a| a.open_gemini(),
    ),
    new(
        "sessions",
        "Study session",
        "The timer, today's cards, a sound and your to-dos, all with one press.",
        "graduation-cap",
        ("", 0),
        "J",
        |a| a.open_session(None),
    ),
    new(
        "rounds",
        "Practise",
        "Cards that come back just before you'd forget them, up to the day of the exam.",
        "square-stack",
        ("", 0),
        "L",
        |a| a.open_practise(None),
    ),
    new(
        "studio",
        "Sound studio",
        "Shape every sound of the menu, or say what you want in your own words.",
        "sliders-horizontal",
        ("", 0),
        "",
        |a| a.open_studio(None),
    ),
    new(
        "looks",
        "Look studio",
        "Colours, glass, corners, font and weather. Take a look from any picture.",
        "swatch-book",
        ("", 0),
        "",
        |a| {
            a.open_looks();
            a.comes_back("looks", |a| a.open_news());
        },
    ),
    new("scapes", "Soundscapes", "Rain on a window, a café, a night train. Mix your own.", "cloud-rain", ("", 0), "R", |a| {
        a.open_scapes()
    }),
    new("scenes", "Scenes", "A look, a sound and your programs together, for each mood.", "clapperboard", ("", 0), "S", |a| {
        a.open_scenes()
    }),
    new("boards", "Boards", "Pictures, notes and thoughts on one endless board.", "layout-dashboard", ("", 0), "B", |a| a.open_boards()),
    new("planned", "Day plan", "Your day as blocks. Let it fill the gaps for you.", "calendar-clock", ("", 0), "D", |a| a.open_plan(None)),
    new("timeline", "Timeline", "Everything with a year on one line: history, or your own world's.", "hourglass", ("", 0), "H", |a| {
        a.open_times(None)
    }),
    new("sky", "Sky of notes", "Your notes as a star chart, with its own drawing for each kind.", "orbit", ("", 0), "G", |a| {
        a.open_sky(None)
    }),
    new(
        "answered",
        "Answers in a card",
        "Ctrl + Enter in the search or the quick bar asks Google's AI, and you stay where you are.",
        "sparkles",
        ("", 0),
        "",
        |a| a.quick_bar(),
    ),
    new("accounts", "Your sign-ins, in the app", "Bring the websites you're signed in to over from Firefox.", "globe", ("", 0), "", |a| {
        a.open_accounts(None)
    }),
    new("fonted", "Your own fonts", "One for titles, one for descriptions and one for buttons.", "a-large-small", ("", 0), "", |a| {
        a.open_looks();
        a.comes_back("looks", |a| a.open_news());
    }),
    new("typed", "Type with a controller", "A keyboard that knows the words and names in your notes.", "keyboard", ("", 0), "", |a| {
        a.open_search();
        if a.pad.is_none() {
            a.toasts.with("gamepad-2", "Take your controller and press a direction: the keyboard comes up.", Act::None);
        }
    }),
    new("game trophies", "Trophies of your games", "What you've earned in Steam's games, and what's next.", "trophy", ("", 0), "", |a| {
        a.open_game_trophies()
    }),
    new("habits", "Habits", "Small things every day, with how long you've kept them up.", "repeat", ("", 0), "", |a| a.open_habits()),
    new("stickies", "Sticky notes", "Coloured notes on Today.", "sticky-note", ("", 0), "", |a| a.edit_sticky(None)),
    new("until", "Days until", "Counts the days to anything.", "hourglass", ("", 0), "", |a| a.edit_until(None)),
    new("year", "Your year", "What you did each day, in squares.", "grid-3x3", ("", 0), "", |a| a.open_year()),
    new("changed", "What changed", "The last two weeks of your notes, and a way back.", "history", ("", 0), "", |a| a.open_changed()),
    new(
        "checkup",
        "Check-up",
        "Finds broken links and missing pictures in your notes, and puts them right.",
        "list-checks",
        ("", 0),
        "",
        |a| a.open_checkup(),
    ),
    new("time", "Where your time goes", "Games, and programs if you like.", "clock", ("", 0), "", |a| a.open_time()),
    new("windows", "Open windows", "Go to any window, or close it.", "app-window", ("", 0), "A", |a| a.open_windows()),
    new("mixer", "Volume mixer", "How loud each program is.", "volume-2", ("", 0), "U", |a| a.open_mixer()),
    new("wheel", "Colour wheel", "What goes with a colour, the way painters see it.", "blend", ("", 0), "", |a| a.open_wheel(None)),
    new("picked", "Colour from the screen", "Take one from anywhere, with a magnifying glass.", "pipette", ("", 0), "", |a| {
        a.pick_colour()
    }),
    new("ambient", "Ambient", "A large clock over a slow picture, for a second screen.", "moon-star", ("", 0), "I", |a| {
        a.open_ambient(false)
    }),
    new("copied", "What you copied", "The last twelve things, to use them again.", "clipboard-list", ("", 0), "Y", |a| a.open_copied()),
    new("orders", "Put in order", "A small game with the dates you have to know.", "arrow-up-down", ("", 0), "", |a| a.play_order()),
    new("lessons", "Timetable", "Your lectures of the week, in the day plan.", "calendar-days", ("", 0), "", |a| a.open_plan(None)),
    new("alarms", "Timers and reminders", "Type “tea 4 min” in the search.", "alarm-clock", ("", 0), "/", |a| a.open_search()),
    new("again", "To-dos that come back", "Write “every Monday” in a to-do.", "refresh-cw", ("", 0), "T", |a| a.add_todo(None)),
    new("eyes", "With other eyes", "A picture in grey, blurred, or as colour-blind people see it.", "eye", ("", 0), "", |a| {
        a.show_tab("Media")
    }),
    new("kept", "Reference on top", "Keep a picture above your other programs.", "pin", ("", 0), "", |a| a.show_tab("Media")),
    new("backups", "Backups", "All your notes in one file, every week by itself.", "archive", ("", 0), "", |a| {
        a.open_settings_named("Notes")
    }),
    new("reopened", "Reopen what you closed", "Like a tab in a browser.", "undo-2", ("", 0), "Ctrl+Shift+T", |a| a.reopen()),
    new("speed", "How it runs", "How fast it opens, what it needs and how smooth it is.", "gauge", ("", 0), "", |a| a.open_speed()),
    new("quickbar", "Quick bar", "One line over any program: sums, sizes, timers, notes, everything.", "zap", ("", 0), "", |a| {
        a.quick_bar()
    }),
    new("night", "Quiet hours", "Softer sounds in the evening, or none.", "moon", ("", 0), "", |a| a.open_settings_named("Sounds")),
    new("mini", "Mini window", "The timer, music and what's next, small beside your work.", "picture-in-picture-2", ("", 0), "W", |a| {
        a.switch_mini();
        a.renew_info();
    }),
];

/// Everything in the list: its name, what it does, its icon, and how to get there.
pub fn everything() -> impl Iterator<Item = (&'static str, &'static str, &'static str, fn(&mut App))> {
    BIG.iter().chain(&MORE).map(|n| (n.title, n.text, n.icon, n.go))
}

impl App {
    fn tried(&self, n: &New) -> bool {
        self.s.count(n.count) > 0
    }
    /// How many of the new things you've tried, and how many there are.
    pub fn news_tried(&self) -> (usize, usize) {
        (BIG.iter().chain(&MORE).filter(|n| self.tried(n)).count(), BIG.len() + MORE.len())
    }
    pub fn open_news(&mut self) {
        self.s.news = false;
        self.s.dirty = true;
        self.page(News::default());
    }
    /// After an update it opens once by itself, when nothing else is going on.
    pub fn tend_news(&mut self) {
        if self.s.news
            && self.tells_news
            && self.in_front
            && self.t > 3.0
            && self.views.is_empty()
            && self.intro.is_none()
            && self.starting.is_none()
        {
            self.open_news();
        }
    }
}

#[derive(Default)]
pub struct News {
    body: Body,
    begun: bool,
}
impl View for News {
    fn name(&self) -> &'static str {
        "news"
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Try it"), (Cap::Back, "Back")]
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("aurora", "What's new".into(), Some(6)))
    }
    fn reopens(&self, _a: &App) -> Option<(String, Act)> {
        Some(("What's new".into(), act(|a| a.open_news())))
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let key = |i: usize| id(("news", i));
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(key(0));
        }
        a.ui.fallback = key(0);
        let (tried, all) = a.news_tried();
        let y = a.page_head("What's new", "", vec![]);
        let wide = w - edge * 2.0;
        let gap = 16.0 * u;
        let cols = ((wide + gap) / (a.m(260.0, 330.0) + gap)).floor().within(1.0, 4.0) as usize;
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let ch = cw * 0.60;
        let cols2 = ((wide + gap) / (a.m(280.0, 400.0) + gap)).floor().within(1.0, 3.0) as usize;
        let cw2 = (wide - gap * (cols2 - 1) as f32) / cols2 as f32;
        let ch2 = a.m(62.0, 82.0);
        let head = a.m(58.0, 78.0);
        let t = a.m(15.0, 20.0);
        let mid = t * 1.4 + 34.0 * u;
        let big = BIG.len().div_ceil(cols) as f32 * (ch + gap);
        let total = head + big + mid + MORE.len().div_ceil(cols2) as f32 * (ch2 + 10.0 * u) + 110.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, total - (h - y));
        self.body.begin(a, y);
        let mut cy = y - at;
        // How much of it you've seen.
        let words = if tried == all {
            "You've tried everything. There's a trophy for that.".to_string()
        } else {
            format!("Everything in version {VERSION}. Press a card to try it: Esc brings you back here.")
        };
        a.g.text(&words, edge, cy, font(t).weight(450), wide * 0.75, white(0.86));
        let bar = r(edge, cy + t * 1.4 + 12.0 * u, a.m(180.0, 260.0), 5.0 * u);
        a.g.block(bar, 2.5 * u, white(0.16));
        let k = a.ui.ease_from(id("news part"), 0.0, tried as f32 / all as f32, 0.8);
        if k > 0.0 {
            a.g.block(r(bar.x, bar.y, (bar.w * k).max(bar.h), bar.h), 2.5 * u, accent(1.0));
        }
        a.g.text(
            &format!("{tried} of {all} tried"),
            bar.right() + 14.0 * u,
            bar.cy() - a.m(12.0, 14.5) * 0.68,
            font(a.m(12.0, 14.5)).digits(),
            300.0 * u,
            QUIET,
        );
        cy += head;
        for (i, n) in BIG.iter().enumerate() {
            let b = r(edge + (i % cols) as f32 * (cw + gap), cy + (i / cols) as f32 * (ch + gap), cw, ch);
            let key = key(i);
            a.ui.row = 3 + (i / cols) as u32;
            self.body.at(key, b.y - y + at - if i < cols { head } else { 20.0 * u }, b.bottom() - y + at + 20.0 * u);
            let go = n.go;
            a.ui.put(&a.g, key, b, act(go));
            if !b.meets(&r(0.0, y - 40.0 * u, w, h)) {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.18);
            let rad = 18.0 * u;
            let q = b.grow(4.0 * u * hot);
            let src = Src::Paint(n.art.0, format!("new {}", n.title), Some(n.art.1));
            a.art_near(&src, crate::pics::Size::Card, q, rad, (0.5, 0.5), hot);
            a.g.blend(q, rad, (0.0, q.y), (0.0, q.bottom()), &[(0.0, night(0.12)), (0.45, night(0.35)), (1.0, night(0.9))]);
            let s = a.m(26.0, 36.0);
            a.g.icon(n.icon, q.x + 20.0 * u, q.y + 20.0 * u, s, 1.9, white(1.0));
            let title = font(a.m(16.0, 21.0)).weight(650);
            let line = font(a.m(12.0, 14.5)).lines(3).height(1.36);
            let said = a.g.words(n.text, line, q.w - 40.0 * u);
            let ty = q.bottom() - 18.0 * u - said.h;
            a.g.say(&said, q.x + 20.0 * u, ty, white(0.82));
            a.g.text(n.title, q.x + 20.0 * u, ty - title.size * 1.42, title, q.w - 40.0 * u, white(1.0));
            self.corner(a, n, r(q.x, q.y + 20.0 * u, q.w - 18.0 * u, s));
            a.ring(key, q, rad);
        }
        cy += big + 20.0 * u;
        a.g.text("And also", edge, cy, font(t).weight(600), wide, white(1.0));
        cy += t * 1.4 + 14.0 * u;
        for (i, n) in MORE.iter().enumerate() {
            let b = r(edge + (i % cols2) as f32 * (cw2 + gap), cy + (i / cols2) as f32 * (ch2 + 10.0 * u), cw2, ch2);
            let key = key(BIG.len() + i);
            a.ui.row = 40 + (i / cols2) as u32;
            self.body.at(key, b.y - y + at - 20.0 * u, b.bottom() - y + at + 20.0 * u);
            let go = n.go;
            a.ui.put(&a.g, key, b, act(go));
            if !b.meets(&r(0.0, y - 40.0 * u, w, h)) {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.g.glass(b, 14.0 * u, mix(GLASS, GLASS_HOT, hot), 0.12 + 0.2 * hot);
            let s = a.m(20.0, 26.0);
            a.g.icon(n.icon, b.x + 18.0 * u, b.cy() - s / 2.0, s, 2.0, white(0.95));
            let title = font(a.m(13.5, 17.0)).weight(600);
            let x = b.x + 34.0 * u + s;
            let room = self.corner(a, n, r(b.x, b.cy() - s / 2.0, b.w - 16.0 * u, s));
            a.g.text(n.title, x, b.cy() - title.size * 1.4, title, b.w - (x - b.x) - room - 24.0 * u, white(1.0));
            a.g.text(n.text, x, b.cy() + title.size * 0.1, font(a.m(11.5, 13.5)), b.w - (x - b.x) - room - 24.0 * u, QUIET);
            a.ring(key, b, 14.0 * u);
        }
        let hints = self.hints(a);
        self.body.end(a, &hints);
    }
    fn press(&mut self, _a: &mut App, _n: u32) {}
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 130.0 * a.u);
    }
}
impl News {
    /// A tick on what you've tried, or its key. Returns how wide that is.
    fn corner(&self, a: &mut App, n: &New, b: R) -> f32 {
        let u = a.u;
        if a.tried(n) {
            let d = a.m(20.0, 26.0);
            a.g.dot(b.right() - d / 2.0, b.cy(), d / 2.0, accent(1.0));
            let s = d * 0.62;
            a.g.icon("check", b.right() - d / 2.0 - s / 2.0, b.cy() - s / 2.0, s, 3.0, on_accent());
            return d;
        }
        if n.key.is_empty() || a.pad.is_some() {
            return 0.0;
        }
        let size = a.m(11.5, 14.0);
        let high = size * 1.6;
        let wide = if n.key.chars().count() == 1 { high * 1.1 } else { a.g.wide(n.key, font(size)) + 14.0 * u };
        a.draw_cap(n.key, r(b.right() - wide, b.cy() - high / 2.0, wide, high), size);
        wide
    }
}
