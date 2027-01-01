//! Along the bottom of the window: the Control Centre, and what you used last to switch between.
use crate::{app::*, base::*, gfx::*, home::Item, note::NotePage, pics::*, playing::Ask, sounds::Sound, ui::*, vault::*};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    Sound,
    Text,
    More,
    Power,
}
/// What has no button of its own: its icon, its name and the tool it opens.
const MORE: [(&str, &str, &str); 22] = [
    ("picture-in-picture-2", "Float this", "float"),
    ("orbit", "Sky of notes", "sky"),
    ("calendar", "Calendar", "calendar"),
    ("calendar-clock", "Day plan", "plan"),
    ("layout-dashboard", "Boards", "boards"),
    ("graduation-cap", "Study session", "session"),
    ("square-stack", "Practise", "practise"),
    ("hourglass", "Timeline", "times"),
    ("message-circle-more", "Gemini", "gemini"),
    ("zap", "Quick bar", "quick"),
    ("palette", "Colours", "colours"),
    ("blend", "Colour wheel", "wheel"),
    ("case-sensitive", "Fonts", "fonts"),
    ("wand-sparkles", "Look studio", "looks"),
    ("audio-waveform", "Sound studio", "sounds"),
    ("repeat", "Habits", "habits"),
    ("moon-star", "Ambient", "ambient"),
    ("history", "What changed", "changed"),
    ("clock", "Time", "time"),
    ("gallery-horizontal-end", "Showcase", ""),
    ("trophy", "Trophies", "trophies"),
    ("sparkles", "What's new", "news"),
];
enum Up {
    Item(Item),
    Chapter(Chapter, bool),
    /// What another program plays.
    Music,
}
struct Upper {
    key: u64,
    what: Up,
    act: Act,
}
struct Button {
    icon: &'static str,
    label: &'static str,
    act: Act,
    panel: Option<Panel>,
}
/// Everything you need now and then. In a note, its chapters are above the buttons.
pub struct Centre {
    note: Option<String>,
    cards: Vec<Upper>,
    list: Vec<Button>,
    /// Buttons there's no room for: under More.
    rest: Vec<Button>,
    panel: Option<Panel>,
    scroll: Scroll,
    last: u64,
    /// Where the card of what's playing ends.
    music: f32,
    begun: bool,
}

/// Closes this and does something else.
fn go(f: impl Fn(&mut App) + 'static) -> Act {
    act(move |a| {
        a.close(true);
        a.settle();
        f(a);
    })
}
/// What a sheet stands on: everything behind it gets darker towards the bottom.
fn ground(a: &mut App, from: f32) {
    let (w, h) = (a.g.w, a.g.h);
    let below = h + 80.0 * a.u;
    a.g.fill(r(0.0, 0.0, w, below), night(0.34));
    a.g.blend(
        r(0.0, h * from, w, below - h * from),
        0.0,
        (0.0, h * from),
        (0.0, h * (from + 0.34)),
        &[(0.0, night(0.0)), (0.55, night(0.74)), (1.0, night(0.95))],
    );
}
/// The things you used last, notes and games alike. If there are only a few, notes you changed come after them.
fn recent(a: &App, most: usize) -> Vec<Item> {
    let mut l: Vec<Item> = vec![];
    for (p, _) in &a.s.opened {
        if l.len() >= most {
            break;
        }
        if let Some(i) = a.item_of(p)
            && !l.iter().any(|x| x.id == i.id)
        {
            l.push(i);
        }
    }
    for p in &a.facts.recent {
        if l.len() >= most.min(6) {
            break;
        }
        if !l.iter().any(|x| x.id == *p) {
            l.push(a.note_item(p));
        }
    }
    l
}

impl Centre {
    fn fill(&mut self, a: &mut App) {
        let editing = a.views.iter().any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.name() == "editor"));
        let mut l: Vec<Button> = vec![];
        let mut add = |icon, label, act| l.push(Button { icon, label, act, panel: None });
        if a.views.iter().any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page)) {
            add(
                "house",
                "Main menu",
                go(|a| {
                    a.close_all();
                    a.settle();
                    a.sound(Sound::Home);
                }),
            );
        }
        // In a note, what you do with it comes first.
        if self.note.is_some() {
            add(
                if editing { "book-open" } else { "pencil" },
                if editing { "Read" } else { "Edit" },
                go(move |a| {
                    a.with_view::<NotePage, _>(|p, a| if editing { p.read(a) } else { p.edit(a, None) });
                    a.sound(if editing { Sound::Back } else { Sound::Open });
                }),
            );
            add("a-large-small", "Text size", Act::Tell(2));
        }
        add("search", "Search", go(|a| a.open_search()));
        add("notebook-pen", "Quick note", go(|a| a.quick_note()));
        add("list-plus", "Add a to-do", go(|a| a.add_todo(None)));
        add("layers", "Recent", go(|a| a.open_switcher()));
        add("timer", "Focus", go(|a| a.open_focus(None)));
        if let Some((n, _)) = a.web.playing() {
            add("volume-x", "Stop the page", go(move |a| a.web.stop(n)));
        }
        add(if a.s.sound { "volume-2" } else { "volume-x" }, "Sound", Act::Tell(1));
        add("app-window", "Windows", go(|a| a.open_windows()));
        add("picture-in-picture", "Mini window", go(|a| a.switch_mini()));
        add("cloud-rain", "Soundscape", go(|a| a.open_scapes()));
        if a.s.scenes.on.is_some() {
            add("square", "End scene", go(|a| a.end_scene()));
        } else {
            add("clapperboard", "Scenes", go(|a| a.open_scenes()));
        }
        add("library", "All notes", go(|a| a.open_shelf("", None)));
        add(if a.filled { "minimize" } else { "maximize" }, "Full screen", go(|a| a.full_screen()));
        add("layout-grid", "More", Act::Tell(4));
        add("settings", "Settings", go(|a| a.open_settings()));
        add("power", "Power", Act::Tell(3));
        for b in &mut l {
            b.panel = match b.act {
                Act::Tell(1) => Some(Panel::Sound),
                Act::Tell(2) => Some(Panel::Text),
                Act::Tell(3) => Some(Panel::Power),
                Act::Tell(4) => Some(Panel::More),
                _ => None,
            };
        }
        // Every button says what it is. What there's no room for then goes to More, the least important first.
        let label = font(a.m(11.5, 14.5)).weight(500);
        self.rest.clear();
        for out in [
            "Full screen",
            "All notes",
            "Scenes",
            "Soundscape",
            "Mini window",
            "Windows",
            "Focus",
            "Recent",
            "Text size",
            "Add a to-do",
            "Quick note",
        ] {
            let wide: Vec<f32> = l.iter().map(|b| a.g.wide(b.label, label)).collect();
            let col = a.m(64.0, 104.0).min((a.g.w - 24.0 * a.u) / l.len() as f32);
            if l.len() <= 14 && !wide.windows(2).any(|p| (p[0] + p[1]) / 2.0 > col - 10.0 * a.px()) {
                break;
            }
            if let Some(i) = l.iter().position(|b| b.label == out) {
                self.rest.insert(0, l.remove(i));
            }
        }
        self.list = l;
        let chapters = self.note.as_ref().map_or(vec![], |p| a.v.chapters_in(p));
        self.cards = if !chapters.is_empty() {
            let now = a.with_view::<NotePage, _>(|p, a| p.line_now(a)).unwrap_or(0.0);
            let here = chapters.iter().rposition(|c| c.line as f32 <= now + 1.0);
            chapters
                .into_iter()
                .enumerate()
                .map(|(i, c)| {
                    let line = c.line;
                    Upper {
                        key: id(("centre chapter", i)),
                        what: Up::Chapter(c, here == Some(i)),
                        act: go(move |a| {
                            a.with_view::<NotePage, _>(|p, a| p.show_line(a, line));
                            a.sound(Sound::Page);
                        }),
                    }
                })
                .collect()
        } else {
            let own = self.note.clone().or(a.web.open_id());
            recent(a, 7)
                .into_iter()
                .filter(|i| Some(&i.id) != own.as_ref())
                .take(if a.playing.now.is_some() { 4 } else { 6 })
                .map(|i| {
                    let j = i.clone();
                    Upper { key: id(("centre card", &i.id)), what: Up::Item(i), act: go(move |a| a.open_item(&j)) }
                })
                .collect()
        };
        if a.playing.now.is_some() {
            self.cards.insert(0, Upper { key: id(("centre music", 51u32)), what: Up::Music, act: Act::None });
        }
    }
    fn parts(&self, a: &App) -> (&'static str, Vec<(Option<&'static str>, String, u32)>) {
        let s = |t: &str| t.to_string();
        match self.panel {
            Some(Panel::Sound) => (
                "Sound",
                if a.s.sound {
                    vec![
                        (Some("volume-x"), s("Turn off"), 20),
                        (Some("minus"), s("Quieter"), 21),
                        (None, format!("{}%", a.s.volume), 0),
                        (Some("plus"), s("Louder"), 22),
                        (Some("sliders-horizontal"), s("Every program"), 24),
                        (Some("audio-waveform"), s("Sound studio"), 23),
                    ]
                } else {
                    vec![(Some("volume-2"), s("Turn on"), 20), (Some("sliders-horizontal"), s("Every program"), 24)]
                },
            ),
            Some(Panel::Text) => (
                "Text size",
                vec![
                    (Some("minus"), s("Smaller"), 30),
                    (None, format!("{}%", a.s.text), 0),
                    (Some("plus"), s("Larger"), 31),
                    (Some("rotate-ccw"), s("Normal"), 32),
                ],
            ),
            Some(Panel::More) => (
                "Everything else",
                self.rest
                    .iter()
                    .enumerate()
                    .map(|(i, b)| (Some(b.icon), s(b.label), 100 + i as u32))
                    .chain(MORE.iter().enumerate().map(|(i, m)| (Some(m.0), s(m.1), 60 + i as u32)))
                    .collect(),
            ),
            Some(Panel::Power) => (
                "Power",
                vec![
                    (Some("minus"), s("Minimise"), 41),
                    (Some("x"), s("Close the app"), 42),
                    (Some("rotate-ccw"), s("Restart the app"), 40),
                    (Some("moon"), s("Sleep"), 44),
                    (Some("lock"), s("Lock"), 43),
                    (Some("refresh-cw"), s("Restart Windows"), 45),
                    (Some("power"), s("Shut down"), 46),
                ],
            ),
            None => ("", vec![]),
        }
    }
}
impl View for Centre {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (true, false)
    }
    fn name(&self) -> &'static str {
        "centre"
    }
    fn sort(&self) -> Sort {
        Sort::Sheet
    }
    fn closing(&self) -> Sound {
        Sound::Close
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.fill(a);
        }
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.fill(a);
        }
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        ground(a, 0.32);
        // The buttons, in the middle at the bottom.
        let label = font(a.m(11.5, 14.5)).weight(500).centre();
        let n = self.list.len() as f32;
        let d = a.m(42.0, 60.0);
        let col = a.m(64.0, 104.0).min((w - 24.0 * u) / n);
        let ly = h - 40.0 * u - label.size * 1.5;
        let cy = ly - 14.0 * u - d / 2.0;
        let mut x = (w - col * n) / 2.0;
        let tight = {
            let l: Vec<f32> = self.list.iter().map(|b| a.g.wide(b.label, label)).collect();
            l.windows(2).any(|p| (p[0] + p[1]) / 2.0 > col - 6.0 * a.px())
        };
        // Between two buttons a click does nothing. Only above and beside them it closes.
        a.ui.cover(&a.g, r(x, cy - d / 2.0 - 6.0 * u, col * n, h - cy + d / 2.0 + 6.0 * u));
        a.ui.row = 2;
        for (i, b) in self.list.iter().enumerate() {
            let key = id(("centre", b.label));
            let c = x + col / 2.0;
            let open = b.panel.is_some() && b.panel == self.panel;
            {
                let s =
                    a.ui.put(&a.g, key, r(x, cy - d / 2.0 - 6.0 * u, col, ly + label.size * 1.5 - cy + d / 2.0 + 6.0 * u), b.act.clone());
                s.first = i == 0;
            }
            let on = a.ui.is(key) && a.ui.keys && !a.ui.off || a.ui.hot(key);
            let k = a.ui.ease(key ^ 3, on as u8 as f32, 0.15);
            let k2 = a.ui.ease(key ^ 5, open as u8 as f32, 0.15);
            let e = d / 2.0 * (1.0 + 0.1 * k) * if a.ui.pressed(key) { 0.95 } else { 1.0 };
            a.g.dot(c, cy, e, mix(white(0.16 + 0.22 * k2), accent(1.0), k));
            let s = d * 0.42 * (1.0 + 0.1 * k);
            a.g.icon(b.icon, c - s / 2.0, cy - s / 2.0, s, 2.0, mix(white(1.0), INK, k));
            let shown = k.max(k2);
            let (lw, ink) = (a.g.wide(b.label, label) + 4.0, if tight { shown } else { 0.76 + 0.24 * shown });
            if ink > 0.01 {
                // too narrow for all of them: only the one you're on says what it is
                a.g.text(b.label, (c - lw / 2.0).within(8.0 * u, (w - lw - 8.0 * u).max(8.0 * u)), ly, label, lw, white(ink));
            }
            x += col;
        }
        // Above them: chapters or cards, or the options of one button.
        let (cw, ch) = (a.m(150.0, 222.0), a.m(92.0, 134.0));
        let base = cy - d / 2.0 - 44.0 * u;
        let top = base - ch;
        a.ui.row = 1;
        let live = a.ui.focus;
        if self.panel.is_some() {
            let (title, parts) = self.parts(a);
            let size = a.m(14.0, 19.0);
            let t = font(size).weight(500);
            let high = a.m(40.0, 54.0);
            let widths: Vec<f32> = parts
                .iter()
                .map(|p| {
                    if p.0.is_some() {
                        a.g.wide(&p.1, t) + size * 1.2 + 62.0 * u
                    } else {
                        a.g.wide("100%", t.weight(600).digits()) + 26.0 * u
                    }
                })
                .collect();
            let gap = 12.0 * u;
            // As many lines as it takes, each of them in the middle.
            let mut lines: Vec<Vec<usize>> = vec![vec![]];
            let mut long = 0.0;
            for (i, pw) in widths.iter().enumerate() {
                if long + pw > w - a.edge() * 2.0 && long > 0.0 {
                    lines.push(vec![]);
                    long = 0.0;
                }
                lines.last_mut().unwrap().push(i);
                long += pw + gap;
            }
            let place = |i: usize| {
                let n = lines.iter().position(|l| l.contains(&i)).unwrap();
                let l = &lines[n];
                let all = l.iter().map(|j| widths[*j] + gap).sum::<f32>() - gap;
                (
                    (w - all) / 2.0 + l.iter().take_while(|j| **j < i).map(|j| widths[*j] + gap).sum::<f32>(),
                    base - high - (lines.len() - 1 - n) as f32 * (high + gap),
                )
            };
            a.g.text(title, 0.0, place(0).1 - 24.0 * u - size * 1.3, font(a.m(16.0, 23.0)).weight(600).centre(), w, white(1.0));
            for (i, (p, pw)) in parts.iter().zip(&widths).enumerate() {
                let (x, y) = place(i);
                let b = r(x, y, *pw, high);
                a.ui.cover(&a.g, b.grow(gap));
                a.ui.row = 1 + lines.iter().rev().position(|l| l.contains(&i)).unwrap() as u32;
                let Some(icon) = p.0 else {
                    let q = a.g.words(&p.1, t.weight(600).digits().centre(), *pw);
                    a.g.say(&q, b.x, b.cy() - q.h / 2.0, white(1.0));
                    continue;
                };
                let key = id(("centre part", i));
                a.ui.put(&a.g, key, b, Act::Tell(p.2));
                let (hot, lit) = (a.ui.hot(key), a.ui.lit(key) && !a.ui.off);
                let k = a.ui.ease(key, lit as u8 as f32, 0.12);
                a.g.block(b, high, mix(white(if hot { 0.28 } else { 0.17 }), white(1.0), k));
                let ink = mix(white(1.0), INK, k);
                let s = size * 1.2;
                a.g.icon(icon, b.x + 24.0 * u, b.cy() - s / 2.0, s, 2.0, ink);
                let q = a.g.words(&p.1, t, *pw);
                a.g.say(&q, b.x + 24.0 * u + s + 12.0 * u, b.cy() - q.h / 2.0, ink);
                a.ring(key, b, high / 2.0);
            }
        } else if !self.cards.is_empty() {
            let gap = 16.0 * u;
            let mw = a.m(262.0, 420.0);
            let wide = |c: &Upper| if matches!(c.what, Up::Music) { mw } else { cw };
            let all = self.cards.iter().map(|c| wide(c) + gap).sum::<f32>() - gap;
            let place = |i: usize| self.cards[..i].iter().map(|c| wide(c) + gap).sum::<f32>();
            let room = w - a.edge() * 2.0;
            let x0 = a.edge() + ((room - all) / 2.0).max(0.0);
            if live != self.last {
                self.last = live;
                if let Some(i) = self.cards.iter().position(|c| {
                    c.key == live || matches!(c.what, Up::Music) && [50u32, 52].iter().any(|n| id(("centre music", *n)) == live)
                }) {
                    let at = place(i);
                    self.scroll.max = f32::MAX;
                    self.scroll.show(at, at + wide(&self.cards[i]), room, 60.0 * u, 60.0 * u);
                }
            }
            let at = self.scroll.step(&mut a.ui, all - room);
            let long = all > room;
            if long {
                a.g.soft_clip(r(0.0, top - 30.0 * u, w, ch + 60.0 * u), [a.edge() * 0.8, 0.0, a.edge() * 0.8, 0.0]);
            }
            let mut x = x0 - at;
            a.ui.cover(&a.g, r(x - gap, top - gap, all + gap * 2.0, ch + gap * 2.0));
            for c in &self.cards {
                let b = r(x, top, wide(c), ch);
                x += b.w + gap;
                if b.right() < 0.0 || b.x > w {
                    continue;
                }
                if matches!(c.what, Up::Music) {
                    self.music = b.right();
                    a.draw_music(b);
                } else {
                    draw_upper(a, c, b);
                }
            }
            if long {
                a.g.unsoft();
            }
        }
        // The day, and how full the battery is.
        let size = a.m(12.5, 17.0);
        let y = (if self.panel == Some(Panel::More) {
            top - a.m(46.0, 62.0)
        } else if self.panel.is_some() || self.cards.is_empty() {
            top + ch * 0.3
        } else {
            top
        }) - 34.0 * u
            - size * 1.4;
        if self.panel.is_none() {
            let day = long_date(a.now);
            let mut line = vec![day];
            let power = a.os.battery();
            if let Some((n, plugged)) = power {
                line.push(format!("{n}% battery{}", if plugged { ", charging" } else { "" }));
            }
            let late = power.is_some_and(|(n, p)| n <= 20 && !p);
            a.g.text(&line.join("   ·   "), 0.0, y, font(size).centre(), w, if late { NOW } else { QUIET });
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let open = |s: &mut Self, a: &mut App, p: Panel| {
            s.panel = if s.panel == Some(p) { None } else { Some(p) };
            if s.panel.is_some() && a.ui.keys {
                a.ui.want = Some(id(("centre part", 0usize)));
            }
        };
        match n {
            1 => open(self, a, Panel::Sound),
            2 => open(self, a, Panel::Text),
            3 => open(self, a, Panel::Power),
            4 => open(self, a, Panel::More),
            100..=119 => {
                let Some(b) = self.rest.get(n as usize - 100) else { return };
                if b.panel == Some(Panel::Text) {
                    return open(self, a, Panel::Text);
                }
                let act = b.act.clone();
                return a.run(act, 0);
            }
            60..=99 => {
                a.close(true);
                a.settle();
                return match MORE[(n - 60) as usize].2 {
                    "" => a.open_showcase(),
                    "trophies" => a.open_trophies(None),
                    "float" => a.pop_out(),
                    t => a.open_tool(t),
                };
            }
            20 => {
                a.s.sound = !a.s.sound;
                a.audio.on = a.s.sound;
                a.sound(Sound::Choose);
                self.fill(a);
            }
            21 | 22 => a.set_volume(a.s.volume as i32 + if n == 21 { -10 } else { 10 }),
            23 => {
                a.close(true);
                return a.open_studio(None);
            }
            30 | 31 => {
                a.s.text = (a.s.text as i32 + if n == 30 { -10 } else { 10 }).within(70, 200) as u32;
            }
            32 => a.s.text = 100,
            50 => return a.player(Ask::Back),
            51 => return a.player(Ask::Toggle),
            52 => return a.player(Ask::Next),
            43..=46 => {
                a.close(true);
                a.settle();
                return match n {
                    43 => a.power("lock"),
                    44 => a.power("sleep"),
                    45 => a.ask_power("restart"),
                    _ => a.ask_power("off"),
                };
            }
            24 => {
                a.close(true);
                a.settle();
                return a.open_mixer();
            }
            _ => {
                a.close(true);
                match n {
                    40 => a.asks.push("restart"),
                    41 => a.asks.push("small"),
                    _ => {
                        a.settle();
                        a.ask_to_close();
                    }
                }
                return;
            }
        }
        a.s.dirty = true;
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.again && (p.key == Key::Char('c') && p.plain() || p.key == Key::Space && p.ctrl) {
            a.close(false);
            return true;
        }
        // from the buttons up to what's playing: straight to pause
        if p.key == Key::Up
            && p.plain()
            && self.panel.is_none()
            && self.cards.first().is_some_and(|c| matches!(c.what, Up::Music))
            && self.list.iter().any(|b| id(("centre", b.label)) == a.ui.focus)
            && a.ui.spot(a.ui.focus).is_some_and(|s| s.r.cx() < self.music)
        {
            a.ui.keys = true;
            a.ui.set(id(("centre music", 51u32)));
            a.sound(Sound::Move);
            return true;
        }
        false
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        self.scroll.by((dx + dy) * 120.0 * a.u);
    }
    fn back(&mut self, a: &mut App) -> bool {
        let Some(p) = self.panel.take() else { return false };
        if let Some(b) = self.list.iter().find(|b| b.panel == Some(p)) {
            let k = id(("centre", b.label));
            a.ui.set(k);
        }
        a.sound(Sound::Back);
        true
    }
}
fn draw_upper(a: &mut App, c: &Upper, b: R) {
    let u = a.u;
    a.ui.put(&a.g, c.key, b, c.act.clone());
    let on = a.ui.lit(c.key) && !a.ui.off;
    let hot = a.ui.hot(c.key);
    let k = a.ui.ease(
        c.key ^ 3,
        if on {
            1.0
        } else if hot {
            0.6
        } else {
            0.0
        },
        0.16,
    );
    let b = b.zoomed(1.0 + 0.045 * k);
    let (rad, pad) = (14.0 * u, a.m(10.0, 16.0));
    let small = font(a.m(11.0, 14.5));
    let big = font(a.m(13.0, 18.0)).weight(600).height(1.2).lines(2);
    let iw = b.w - pad * 2.0;
    a.g.shadow(b.moved(0.0, 6.0 * u), 20.0 * u, 0.4);
    match &c.what {
        Up::Music => {}
        Up::Item(i) => {
            let src = i.picture().clone();
            let src = if a.pics.failed(&src, Size::Card) { i.art.clone() } else { src };
            let at = a.focal(&i.id);
            a.art(&src, Size::Card, b, rad, at);
            a.g.block(b, rad, night(0.2 - 0.12 * k));
            a.g.blend(b, rad, (0.0, b.bottom()), (0.0, b.y), &[(0.0, night(0.86)), (0.5, night(0.36)), (1.0, night(0.3))]);
            let l = if i.label.is_empty() { last(&i.section) } else { &i.label };
            let face = i.thing().filter(|t| t.cover.is_none()).and_then(|t| t.face.clone());
            if let Some(p) = face.and_then(|f| a.pics.get(&f, Size::Tile)) {
                let s = a.m(30.0, 44.0);
                a.g.whole(&p, r(b.right() - pad - s, b.y + pad * 0.8, s, s), 1.0, (0.5, 0.5));
            }
            if !l.is_empty() {
                a.g.text(l, b.x + pad, b.y + pad * 0.8, small, iw, QUIET);
            }
            let t = a.g.words(&i.title, big, iw);
            a.g.say(&t, b.x + pad, b.bottom() - pad * 0.9 - t.h, white(1.0));
        }
        Up::Chapter(c, here) => {
            a.g.glass(
                b,
                rad,
                mix(if c.empty { rgba(38, 49, 66, 0.12) } else { GLASS }, GLASS_HOT, k),
                if c.empty { 0.0 } else { 0.13 + 0.2 * k },
            );
            if c.empty || *here {
                a.g.frame(b.grow(-0.75 * u), rad, 1.5 * u, white(if *here { 0.7 } else { 0.2 }));
            }
            let mut line = vec![];
            if *here {
                line.push("You're here".to_string());
            }
            if c.minutes > 1 {
                line.push(format!("{} min", c.minutes));
            }
            let mut y = b.y + pad * 0.85;
            if !line.is_empty() {
                y += a.g.text(&line.join("  ·  "), b.x + pad, y, small, iw, QUIET).1 + 3.0 * u;
            }
            let t = a.g.words(&c.title, big, iw);
            a.g.say(&t, b.x + pad, y, white(1.0));
            y += t.h + 4.0 * u;
            let about = if c.empty {
                "Nothing here yet"
            } else if !c.about.is_empty() {
                &c.about
            } else if c.minutes > 1 {
                ""
            } else {
                "Less than a minute"
            };
            let ty = small.height(1.35);
            let lines = ((b.bottom() - pad * 0.7 - y) / (ty.size * 1.35)).floor();
            if lines >= 1.0 && !about.is_empty() {
                a.g.text(about, b.x + pad, y, ty.lines(lines as u32), iw, QUIET);
            }
        }
    }
    a.ring(c.key, b, rad);
}

/// What you used last, to go straight back to it.
pub struct Switcher {
    list: Vec<Item>,
    here: Option<String>,
    scroll: Scroll,
    last: u64,
    begun: bool,
}
impl View for Switcher {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (true, false)
    }
    fn name(&self) -> &'static str {
        "switcher"
    }
    fn sort(&self) -> Sort {
        Sort::Sheet
    }
    fn closing(&self) -> Sound {
        Sound::Close
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        ground(a, 0.3);
        let begun = std::mem::replace(&mut self.begun, true);
        let start = if self.here.is_some() && self.list.len() > 1 { 1 } else { 0 };
        let d = a.m(112.0, 168.0);
        let gap = 20.0 * u;
        let x0 = a.edge() + 20.0 * u;
        let room = w - x0 * 2.0;
        let small = font(a.m(11.5, 15.0));
        let big = font(a.m(13.0, 18.0)).weight(600).height(1.22).lines(2);
        let text = small.size * 1.4 + big.size * 1.22 * 2.0;
        let y = h - 58.0 * u - text - 14.0 * u - d;
        let key = |i: &Item| id(("switch", &i.id));
        a.g.text("Recent", x0, y - 28.0 * u - a.m(18.0, 27.0) * 1.3, font(a.m(18.0, 27.0)).weight(600), room, white(1.0));
        if self.list.is_empty() {
            a.g.text("Nothing opened yet.", x0, y, font(a.m(14.0, 19.0)), room, QUIET);
            a.ui.row = 1;
            a.ui.put(&a.g, id("switch none"), r(x0, y, 1.0, 1.0), Act::None);
            return;
        }
        let all = self.list.len() as f32 * (d + gap) - gap;
        if a.ui.focus != self.last || !begun {
            self.last = a.ui.focus;
            let i = if begun { self.list.iter().position(|i| key(i) == a.ui.focus) } else { Some(start) };
            if let Some(i) = i {
                let at = i as f32 * (d + gap);
                self.scroll.max = f32::MAX;
                self.scroll.show(at, at + d, room, 60.0 * u, 60.0 * u);
            }
        }
        let at = self.scroll.step(&mut a.ui, all - room);
        a.ui.cover(&a.g, r(x0 - at - gap, y - gap, all + gap * 2.0, h - y + gap));
        a.ui.row = 1;
        for (i, item) in self.list.clone().iter().enumerate() {
            let b = r(x0 + i as f32 * (d + gap) - at, y, d, d);
            if b.right() < -20.0 || b.x > w + 20.0 {
                continue;
            }
            let k = key(item);
            let here = self.here.as_ref() == Some(&item.id);
            let j = item.clone();
            {
                let s = a.ui.put(
                    &a.g,
                    k,
                    r(b.x, b.y, b.w, d + 14.0 * u + text),
                    if here { act(|a| a.close(true)) } else { go(move |a| a.open_item(&j)) },
                );
                s.first = i == start;
            }
            let on = a.ui.is(k) && a.ui.keys && !a.ui.off;
            let e = a.ui.ease(
                k ^ 3,
                if on {
                    1.0
                } else if a.ui.hot(k) {
                    0.6
                } else {
                    0.0
                },
                0.16,
            );
            let c = b.zoomed(1.0 + 0.05 * e);
            a.g.shadow(c.moved(0.0, 6.0 * u), 20.0 * u, 0.4);
            let bare = Item { named: false, ..item.clone() };
            a.draw_face(&bare, c, 16.0 * u, 0.6);
            if on {
                a.g.frame(c.grow(6.0 * u), 22.0 * u, a.m(2.0, 3.0), white(1.0));
            }
            let ty = b.bottom() + 16.0 * u;
            let l = if here {
                "You're here"
            } else if item.label.is_empty() {
                last(&item.section)
            } else {
                &item.label
            };
            a.g.text(l, b.x, ty, small, d, QUIET);
            a.g.text(&item.title, b.x, ty + small.size * 1.4, big, d, white(0.86 + 0.14 * e));
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.key == Key::Char('j') && p.ctrl {
            let n = self.list.len();
            if n == 0 {
                return true;
            }
            let i = self.list.iter().position(|i| id(("switch", &i.id)) == a.ui.focus).unwrap_or(n - 1);
            let next = id(("switch", &self.list[(i + 1) % n].id));
            a.ui.set(next);
            a.sound(Sound::Move);
            return true;
        }
        false
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        self.scroll.by((dx + dy) * 120.0 * a.u);
    }
}
impl App {
    /// Not over a pop-up: that waits for an answer first.
    pub fn sheet_fits(&mut self) -> bool {
        let ok = self.top_view().is_none_or(|v| v.sort() == Sort::Page || v.name() == "search");
        if !ok {
            self.sound(Sound::End);
        }
        ok
    }
    fn note_in_front(&self) -> Option<String> {
        self.top_view().filter(|v| matches!(v.name(), "note" | "editor")).and_then(|v| v.about())
    }
    pub fn open_centre(&mut self) {
        if self.top_view().is_some_and(|v| v.name() == "centre") {
            return self.close(false);
        }
        if self.top_view().is_some_and(|v| v.name() == "switcher") {
            self.close(true);
            self.settle();
        }
        if !self.sheet_fits() {
            return;
        }
        let note = self.note_in_front();
        self.open(Centre {
            note,
            cards: vec![],
            list: vec![],
            rest: vec![],
            panel: None,
            scroll: Scroll::default(),
            last: 0,
            music: 0.0,
            begun: false,
        });
    }
    pub fn open_switcher(&mut self) {
        if !self.sheet_fits() {
            return;
        }
        let here = self.note_in_front().or(self.web.open_id());
        let mut list = recent(self, 14);
        if let Some(p) = &here {
            list.retain(|i| i.id != *p);
            if let Some(i) = self.item_of(p) {
                list.insert(0, i);
            }
        }
        self.open(Switcher { list, here, scroll: Scroll::default(), last: 0, begun: false });
    }
    pub fn set_volume(&mut self, v: i32) {
        self.s.volume = v.within(5, 100) as u32;
        self.audio.volume = self.s.volume;
        self.s.dirty = true;
    }
}
