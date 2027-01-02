//! The page with all scenes: large cards, and below them what the one you're on does.
use super::Scene;
use super::*;
use crate::{boxes::*, gfx::*, home::*, looks::ready_names, pages::*, parts::*, scapes::page::place_art};

const START: u32 = 1;
const END: u32 = 2;
const NEW: u32 = 3;
const SET: u32 = 10;
const CARD: u32 = 100;

/// What a scene can change: its icon and its name.
const SETTINGS: [(&str, &str); 7] = [
    ("sparkles", "Look"),
    ("cloud-rain", "Soundscape"),
    ("timer", "Study timer"),
    ("moon", "Sleep timer"),
    ("app-window", "Opens"),
    ("volume-2", "Sounds of the menu"),
    ("image", "Picture"),
];

#[derive(Default)]
pub struct ScenePage {
    begun: bool,
    at: usize,
    rail: Rail,
    body: Body,
}
fn card(i: usize) -> u64 {
    id(("scene", i))
}
impl ScenePage {
    fn said(a: &App, s: &Scene, i: usize) -> String {
        let minutes = |n: u32| if n == 0 { "None".to_string() } else { format!("{n} minutes") };
        match i {
            0 => s.look.as_ref().map_or("Stays as it is".into(), |l| if l.name.is_empty() { "Your own".into() } else { l.name.clone() }),
            1 => match &s.hear {
                None => "Stays as it is".into(),
                Some(Hear::Quiet) => "Quiet".into(),
                Some(Hear::Mix { name, .. }) => name.clone(),
            },
            2 => minutes(s.timer),
            3 => minutes(s.sleep),
            4 => match s.open.as_slice() {
                [] => "Nothing".into(),
                l => {
                    let names: Vec<String> = l.iter().rev().take(2).map(|x| a.name_of(x)).collect();
                    let more = l.len().saturating_sub(2);
                    if more > 0 { format!("{} and {more} more", names.join(", ")) } else { names.join(", ") }
                }
            },
            5 => match s.menu {
                None => "Stay as they are",
                Some(true) => "On",
                Some(false) => "Off",
            }
            .into(),
            _ => if s.art.starts_with("paint ") { "A painting" } else { "Your own" }.into(),
        }
    }
}
impl App {
    pub fn open_scenes(&mut self) {
        self.page(ScenePage::default());
    }
    /// What something is called that a scene can open.
    fn name_of(&self, id: &str) -> String {
        id.strip_prefix("page:")
            .or(id.strip_prefix("tab:"))
            .map(String::from)
            .or_else(|| self.item_of(id).map(|i| i.title))
            .unwrap_or_else(|| "Something that's gone".into())
    }
    fn change_scene(&mut self, i: usize, f: impl FnOnce(&mut Scene)) {
        if let Some(s) = self.s.scenes.list.get_mut(i) {
            f(s);
            self.s.dirty = true;
        }
    }
    fn new_scene(&mut self) {
        self.open(
            Form::new("new scene", "A new scene", "Make it")
                .icon("clapperboard")
                .kicker("It begins with how everything looks and sounds now.")
                .field("Its name, such as Sunday morning", 1)
                .save(|a, f| {
                    let name = f.text(0).trim().to_string();
                    if name.is_empty() {
                        return Err("Give it a name first.".into());
                    }
                    if a.scene_called(&name).is_some() {
                        return Err("There's already one with this name.".into());
                    }
                    let s = a.scene_of_now(&name);
                    a.s.scenes.list.insert(0, s);
                    a.s.dirty = true;
                    a.sound(Sound::Saved);
                    a.with_view::<ScenePage, _>(|v, _| v.at = 0);
                    a.ui.want = Some(card(0));
                    Ok(())
                }),
        );
    }
    /// Chooses what one of its settings is.
    fn set_scene(&mut self, n: usize, what: usize) {
        let Some(s) = self.s.scenes.list.get(n).cloned() else { return };
        let done = |a: &mut App| {
            a.close(true);
            a.settle();
            a.sound(Sound::Choose);
        };
        match what {
            0 => {
                let size = (200.0, 124.0);
                self.open(Chooser::new("scene look", "What should it look like?", 900.0, size, move |a, _| {
                    let now = a.s.scenes.list.get(n).and_then(|s| s.look.clone());
                    let plain = |key: &str, title: &str, icon, on, f: Act| Cell {
                        key: id(("scene look", key)),
                        title: title.into(),
                        icon,
                        on: Some(on),
                        act: f,
                        ..Default::default()
                    };
                    let mut l = vec![
                        plain(
                            "-",
                            "Stays as it is",
                            "minus",
                            now.is_none(),
                            act(move |a| {
                                a.change_scene(n, |s| s.look = None);
                                done(a);
                            }),
                        ),
                        plain(
                            "+",
                            "How it looks now",
                            "scan",
                            false,
                            act(move |a| {
                                let l = a.s.style.clone();
                                a.change_scene(n, |s| s.look = Some(l));
                                done(a);
                            }),
                        ),
                    ];
                    let all: Vec<(Style, Src)> =
                        a.s.styles
                            .iter()
                            .map(|s| (s.clone(), s.back_src().unwrap_or(Src::Paint("facets", s.name.clone(), None))))
                            .chain(ready_names())
                            .collect();
                    for (s, src) in all {
                        let on = now.as_ref() == Some(&s);
                        let t = s.name.clone();
                        l.push(Cell {
                            key: id(("scene look", &t)),
                            title: t,
                            src: Some(src),
                            at: (0.5, 0.5),
                            on: on.then_some(true),
                            act: act(move |a| {
                                let s = s.clone();
                                a.change_scene(n, |x| x.look = Some(s));
                                done(a);
                            }),
                            ..Default::default()
                        });
                    }
                    l
                }));
            }
            1 => self.open(Chooser::new("scene sound", "What should you hear?", 900.0, (200.0, 124.0), move |a, _| {
                let plain = |key: &str, title: &str, icon, f: Act| Cell {
                    key: id(("scene sound", key)),
                    title: title.into(),
                    icon,
                    act: f,
                    ..Default::default()
                };
                let mut l = vec![
                    plain(
                        "-",
                        "Stays as it is",
                        "minus",
                        act(move |a| {
                            a.change_scene(n, |s| s.hear = None);
                            done(a);
                        }),
                    ),
                    plain(
                        "0",
                        "Quiet",
                        "volume-x",
                        act(move |a| {
                            a.change_scene(n, |s| s.hear = Some(Hear::Quiet));
                            done(a);
                        }),
                    ),
                ];
                let all: Vec<(String, Parts, usize)> =
                    a.s.scape
                        .own
                        .iter()
                        .map(|m| (m.name.clone(), m.parts.clone(), m.mood))
                        .chain(PLACES.iter().map(|p| (p.name.to_string(), parts_of(p), p.mood)))
                        .collect();
                for (name, parts, mood) in all {
                    let src = place_art(&name);
                    l.push(Cell {
                        key: id(("scene sound", &name)),
                        title: name.clone(),
                        src: Some(src),
                        at: (0.5, 0.5),
                        act: act(move |a| {
                            let h = Hear::Mix { name: name.clone(), parts: parts.clone(), mood };
                            a.change_scene(n, |s| s.hear = Some(h));
                            done(a);
                        }),
                        ..Default::default()
                    });
                }
                l
            })),
            2 | 3 => {
                let mut o = Options::new(SETTINGS[what].1, self.options_place(true));
                let list: &[u32] = if what == 2 { &[0, 10, 15, 25, 40, 50, 60, 90] } else { &[0, 10, 20, 30, 45, 60, 90] };
                let now = if what == 2 { s.timer } else { s.sleep };
                for m in list {
                    let m = *m;
                    o.add(
                        if m == now { "check" } else { "timer" },
                        &if m == 0 { "None".to_string() } else { format!("{m} minutes") },
                        move |a| {
                            a.change_scene(n, |s| if what == 2 { s.timer = m } else { s.sleep = m });
                            a.sound(Sound::Choose);
                        },
                    );
                }
                self.open(o);
            }
            4 => self.choose_opens(n),
            5 => {
                let mut o = Options::new(SETTINGS[5].1, self.options_place(true));
                for (v, t) in [(None, "Stay as they are"), (Some(true), "On"), (Some(false), "Off")] {
                    o.add(if v == s.menu { "check" } else { "volume-2" }, t, move |a| {
                        a.change_scene(n, |s| s.menu = v);
                        a.sound(Sound::Choose);
                    });
                }
                self.open(o);
            }
            _ => self.open(Chooser::new("scene picture", "Its picture", 900.0, (200.0, 124.0), move |a, _| {
                let now = a.s.scenes.list.get(n).map(|s| s.art.clone()).unwrap_or_default();
                let mut l = vec![Cell {
                    key: id("scene own picture"),
                    title: "A picture of yours".into(),
                    icon: "folder-open",
                    act: act(move |a| {
                        if let Some(f) = a.choose_pictures("Its picture", false).into_iter().next() {
                            a.change_scene(n, |s| s.art = f.replace('\\', "/"));
                            done(a);
                        }
                    }),
                    ..Default::default()
                }];
                for i in 0..35usize {
                    let art = format!("paint {} {}", crate::looks::PAINTINGS[i % 14], (i * 5 + i / 14 + 1) % 12);
                    let on = art == now;
                    l.push(Cell {
                        key: id(("scene art", i)),
                        src: back_of(&art),
                        at: (0.5, 0.5),
                        on: on.then_some(true),
                        act: act(move |a| {
                            let t = art.clone();
                            a.change_scene(n, |s| s.art = t);
                            done(a);
                        }),
                        ..Default::default()
                    });
                }
                l
            })),
        }
    }
    /// Notes, games, programs and pages: each with a switch.
    fn choose_opens(&mut self, n: usize) {
        self.open(
            Chooser::new("scene opens", "What should it open?", 960.0, (296.0, 64.0), move |a, find| {
                let on: Vec<String> = a.s.scenes.list.get(n).map(|s| s.open.clone()).unwrap_or_default();
                let words = fold(find);
                let mut all: Vec<(String, String, String, &'static str)> =
                    on.iter().map(|i| (i.clone(), a.name_of(i), "On now".to_string(), "check")).collect();
                let mut add = |id: String, t: String, about: &str, icon| {
                    if !all.iter().any(|x| x.0 == id) {
                        all.push((id, t, about.to_string(), icon));
                    }
                };
                for t in a.home.tabs.iter().filter(|t| *t != HOME) {
                    add(format!("tab:{t}"), t.clone(), "A section", "layout-grid");
                }
                for (p, icon) in [
                    ("To-dos", "list-checks"),
                    ("Calendar", "calendar"),
                    ("Focus", "timer"),
                    ("Map", "map"),
                    ("Practise", "square-stack"),
                    ("Boards", "layout-dashboard"),
                    ("Showcase", "gallery-horizontal-end"),
                    ("Colours", "palette"),
                ] {
                    add(format!("page:{p}"), p.to_string(), "In the app", icon);
                }
                for t in a.things.all() {
                    add(t.id.clone(), t.title.clone(), t.sort.section(), t.sort.icon());
                }
                for p in a.facts.recent.iter().take(if words.is_empty() { 24 } else { 4000 }) {
                    let i = a.note_item(p);
                    add(p.clone(), i.title, &i.section, "file-text");
                }
                all.into_iter()
                    .filter(|x| words.is_empty() || fold(&x.1).contains(&words))
                    .take(90)
                    .map(|(i, title, about, icon)| {
                        let is = on.contains(&i);
                        Cell {
                            key: id(("scene opens", &i)),
                            title,
                            about,
                            icon,
                            on: Some(is),
                            act: act(move |a| {
                                let i = i.clone();
                                a.change_scene(n, |s| if s.open.contains(&i) { s.open.retain(|x| *x != i) } else { s.open.push(i) });
                                a.sound(if is { Sound::Untick } else { Sound::Tick });
                            }),
                            ..Default::default()
                        }
                    })
                    .collect()
            })
            .about("They open in the order you switch them on. The last one is in front.")
            .filter("Search your notes, games and programs"),
        );
    }
    fn scene_options(&mut self, n: usize) {
        let Some(s) = self.s.scenes.list.get(n).cloned() else { return };
        let mut o = Options::new(&s.name, self.options_place(true));
        o.add("pencil", "Another name", move |a| {
            let now = a.s.scenes.list.get(n).map(|s| s.name.clone()).unwrap_or_default();
            a.open(Form::new("scene name", "Its name", "Save").icon("clapperboard").fill("Its name", &now, 1).all_chosen().save(
                move |a, f| {
                    let t = f.text(0).trim().to_string();
                    if t.is_empty() {
                        return Err("Give it a name first.".into());
                    }
                    a.change_scene(n, |s| s.name = t);
                    a.sound(Sound::Saved);
                    Ok(())
                },
            ));
        });
        o.add("scan", "Take over how it looks and sounds now", move |a| {
            let now = a.scene_of_now("");
            a.change_scene(n, |s| (s.look, s.hear) = (now.look, now.hear));
            a.sound(Sound::Saved);
        });
        o.add("copy", "Make a copy", move |a| {
            if let Some(mut s) = a.s.scenes.list.get(n).cloned() {
                s.name = format!("{} 2", s.name);
                s.starts.clear();
                a.s.scenes.list.insert(n + 1, s);
                a.s.dirty = true;
                a.sound(Sound::Saved);
            }
        });
        if n > 0 {
            o.add("arrow-left", "Move it to the front", move |a| {
                if n < a.s.scenes.list.len() {
                    let s = a.s.scenes.list.remove(n);
                    a.s.scenes.list.insert(0, s);
                    a.s.dirty = true;
                    a.ui.want = Some(card(0));
                    a.sound(Sound::Choose);
                }
            });
        }
        o.gap();
        o.add("trash-2", "Throw it away", move |a| {
            if n >= a.s.scenes.list.len() {
                return;
            }
            let was = a.s.scenes.list.clone();
            let gone = a.s.scenes.list.remove(n);
            a.s.dirty = true;
            a.toasts.with("trash-2", format!("“{}” is gone. Ctrl+Z brings it back.", gone.name), act(|a| a.undo()));
            a.undo_with(format!("“{}” is back.", gone.name), move |a| {
                a.s.scenes.list = was.clone();
                a.s.dirty = true;
                true
            });
        });
        self.open(o);
    }
}
impl View for ScenePage {
    fn name(&self) -> &'static str {
        "scenes"
    }
    fn scene(&self, a: &App) -> Option<Src> {
        Some(a.s.scenes.list.get(self.at).map_or(Src::Paint("ribbons", "Scenes".into(), None), |s| s.src()))
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.12, ..HOME_LOOK }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if (0..a.s.scenes.list.len()).any(|i| card(i) == a.ui.focus) {
            vec![(Cap::Open, "Start it"), (Cap::Options, "Options"), (Cap::Back, "Back")]
        } else {
            vec![(Cap::Open, "Change"), (Cap::Options, "Options"), (Cap::Back, "Back")]
        }
    }
    fn draw(&mut self, a: &mut App) {
        let n = a.s.scenes.list.len();
        let on = a.s.scenes.on.as_ref().and_then(|b| a.scene_called(&b.name));
        if !std::mem::replace(&mut self.begun, true) {
            let usual = a.usual_scene().map(|s| s.name.clone()).and_then(|s| a.scene_called(&s));
            self.at = on.or(usual).unwrap_or(0);
            a.ui.want = Some(card(self.at));
        }
        self.at = (0..n).find(|i| card(*i) == a.ui.focus).unwrap_or(self.at).min(n.saturating_sub(1));
        a.ui.fallback = card(self.at);
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("plus"), "New scene".to_string(), Act::Tell(NEW))];
        if on.is_some() {
            buttons.insert(0, (Some("square"), "End it".into(), Act::Tell(END)));
        }
        let y = a.page_head("Scenes", "", buttons);
        self.body.follow(a, h - y);
        let cols = if w < 900.0 * a.dpi { 3 } else { 4 };
        let (cw, ch) = (a.m(236.0, 330.0), a.m(148.0, 206.0));
        let gap = 18.0 * u;
        let sh = a.m(78.0, 104.0);
        let rows = SETTINGS.len().div_ceil(cols);
        let info = a.m(94.0, 136.0);
        let all = 14.0 * u + ch + 26.0 * u + info + rows as f32 * (sh + gap) + 90.0 * u;
        let off = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let mut cy = y + 10.0 * u - off;
        let top = cy;
        // All scenes.
        a.ui.row = 3;
        let shift = self.rail.begin(a, r(edge, cy, w - edge * 2.0, ch), n as f32 * (cw + gap) - gap);
        for i in 0..n {
            let s = a.s.scenes.list[i].clone();
            let x = i as f32 * (cw + gap);
            let b = r(edge + x - shift, cy, cw, ch);
            let key = card(i);
            let usual = a.usual_scene().is_some_and(|u| u.name == s.name);
            let line = if on == Some(i) {
                "On now".to_string()
            } else if usual {
                "You often start this around now".into()
            } else {
                String::new()
            };
            a.picture_card(key, b, &s.src(), (&s.name, &line), on == Some(i), Act::Tell(CARD + i as u32));
            if let Some(sp) = a.ui.spot_mut(key) {
                sp.alt = act(move |a| a.scene_options(i));
                sp.first = i == self.at;
            }
            // What it does, as small icons.
            let size = a.m(14.0, 18.0);
            let mut ix = b.x + 15.0 * u;
            for (j, (icon, _)) in SETTINGS.iter().enumerate().take(6) {
                let does = match j {
                    0 => s.look.is_some(),
                    1 => s.hear.is_some(),
                    2 => s.timer > 0,
                    3 => s.sleep > 0,
                    4 => !s.open.is_empty(),
                    _ => s.menu.is_some(),
                };
                if does {
                    a.g.dot(ix + size / 2.0, b.y + 14.0 * u + size / 2.0, size * 0.92, rgba(6, 9, 15, 0.42));
                    a.g.icon(icon, ix, b.y + 14.0 * u, size, 2.0, white(0.92));
                    ix += size * 2.1;
                }
            }
            self.rail.at(key, x, x + cw);
            self.body.at(key, cy - top, cy - top + ch);
        }
        self.rail.end(a);
        cy += ch + 26.0 * u;
        let Some(s) = a.s.scenes.list.get(self.at).cloned() else {
            a.g.text(
                "Make your first scene: it begins with how everything looks and sounds now.",
                edge,
                cy,
                font(a.m(15.0, 19.0)),
                w - edge * 2.0,
                QUIET,
            );
            self.body.end(a, &self.hints(a));
            return;
        };
        // The one you're on: its name, and what it does.
        let t = a.g.words(&s.name, font(a.m(30.0, 46.0)).bold().apart(-0.015), w - edge * 2.0 - a.m(200.0, 300.0));
        a.g.say(&t, edge, cy, white(1.0));
        let is = on == Some(self.at);
        let label = if is { "End it" } else { "Start" };
        a.ui.row = 4;
        let pw = a.pill_width(label, true).max(a.m(150.0, 220.0));
        a.pill(
            id("scene start"),
            (w - edge - pw, cy + 4.0 * u),
            label,
            Some(if is { "square" } else { "play" }),
            pw,
            false,
            Act::Tell(if is { END } else { START }),
        );
        let line = s.said();
        a.g.text(
            if line.is_empty() { "It doesn't do anything yet. Choose something below." } else { &line },
            edge,
            cy + t.h + 6.0 * u,
            font(a.m(14.0, 18.5)),
            w - edge * 2.0 - pw,
            QUIET,
        );
        cy += info;
        let sw = (w - edge * 2.0 - gap * (cols - 1) as f32) / cols as f32;
        for (i, (icon, name)) in SETTINGS.iter().enumerate() {
            if i % cols == 0 {
                a.ui.row = 5 + (i / cols) as u32;
            }
            let b = r(edge + (i % cols) as f32 * (sw + gap), cy + (i / cols) as f32 * (sh + gap), sw, sh);
            let key = id(("scene set", i));
            a.ui.put(&a.g, key, b, Act::Tell(SET + i as u32));
            let k = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.g.glass(b, 16.0 * u, mix(GLASS, GLASS_HOT, k), 0.2 + 0.2 * k);
            let size = a.m(17.0, 22.0);
            a.g.icon(icon, b.x + 18.0 * u, b.y + 16.0 * u, size, 1.9, accent(0.95));
            a.g.text(name, b.x + 18.0 * u + size + 10.0 * u, b.y + 15.0 * u, font(a.m(12.5, 15.5)), sw - 60.0 * u, QUIET);
            let v = a.g.words(&Self::said(a, &s, i), font(a.m(15.0, 19.5)).weight(600).lines(2).height(1.2), sw - 36.0 * u);
            a.g.say(&v, b.x + 18.0 * u, b.bottom() - 14.0 * u - v.h, white(1.0));
            a.ring(key, b, 16.0 * u);
            self.body.at(key, b.y - top, b.bottom() - top);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            START => a.start_scene(self.at),
            END => a.end_scene(),
            NEW => a.new_scene(),
            _ if n >= CARD => {
                let i = (n - CARD) as usize;
                // With the mouse, the first click shows what it does.
                if !a.ui.keys && self.at != i {
                    self.at = i;
                    a.ui.set(card(i));
                    a.sound(Sound::Select);
                } else {
                    a.start_scene(i);
                }
            }
            _ => {
                a.set_scene(self.at, (n - SET) as usize);
                a.sound(Sound::Popup);
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        // The options of the scene that's shown, also from what it's made of.
        let n = a.s.scenes.list.len();
        if p.plain() && p.key == Key::Char('o') && !p.again && self.at < n && !(0..n).any(|i| card(i) == a.ui.focus) {
            a.scene_options(self.at);
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if !(self.rail.wheel(a, dx + dy)) {
            self.body.scroll.by(dy * 130.0 * a.u);
        }
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (true, true)
    }
}
