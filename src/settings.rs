//! Settings, one group at a time, and the list of every key and button.
use crate::{
    app::*,
    base::*,
    boxes::Form,
    explain::{CASE, Panel, why},
    gfx::*,
    pages::*,
    sounds::{SOUNDS, Sound},
    ui::*,
    vault::*,
};
use std::rc::Rc;

type Set = Rc<dyn Fn(&mut App, i32)>;
enum Has {
    Switch(bool),
    Pick(Vec<String>, usize),
    Level(i32, i32, i32, i32),
    Button(&'static str, String),
    Text(String),
    Sounds,
}
struct Line {
    key: &'static str,
    title: String,
    about: String,
    has: Has,
    set: Set,
    /// Something's wrong with it.
    bad: bool,
}
fn line(key: &'static str, title: &str, about: &str, has: Has, f: impl Fn(&mut App, i32) + 'static) -> Line {
    Line { key, title: title.into(), about: about.into(), has, set: Rc::new(f), bad: false }
}
fn switch(key: &'static str, title: &str, about: &str, on: bool, f: impl Fn(&mut App, bool) + 'static) -> Line {
    line(key, title, about, Has::Switch(on), move |a, v| {
        f(a, v > 0);
        a.sound(if v > 0 { Sound::Tick } else { Sound::Untick });
    })
}
fn pick(key: &'static str, title: &str, about: &str, list: &[&str], at: usize, f: impl Fn(&mut App, usize) + 'static) -> Line {
    line(key, title, about, Has::Pick(list.iter().map(|s| s.to_string()).collect(), at.min(list.len() - 1)), move |a, v| {
        f(a, v as usize);
        a.sound(Sound::Move);
    })
}
fn button(key: &'static str, title: &str, about: &str, icon: &'static str, label: &str, f: impl Fn(&mut App) + 'static) -> Line {
    line(key, title, about, Has::Button(icon, label.into()), move |a, _| f(a))
}

/// Keys for the quick bar.
pub const QUICK_KEYS: [&str; 5] = ["", "Ctrl+Alt+Space", "Alt+Space", "Ctrl+Alt+K", "Ctrl+Shift+Space"];
/// How long the answer card stays, in seconds. 0: until you close it.
const ANSWER_SECS: [u32; 7] = [5, 10, 15, 20, 30, 60, 0];
pub const SNIP_KEYS: [&str; 4] = ["", "Ctrl+Alt+S", "Ctrl+Alt+X", "Ctrl+Alt+4"];
pub const HOTKEYS: [&str; 5] = ["", "Ctrl+Alt+H", "Ctrl+Alt+M", "Ctrl+Alt+P", "Ctrl+Shift+F11"];
const REST: [u32; 5] = [2, 5, 10, 30, 0];
pub const GROUPS: [(&str, &str); 8] = [
    ("Look", "palette"),
    ("Sounds", "volume-2"),
    ("Menu", "layout-grid"),
    ("Keys", "gamepad-2"),
    ("Notes", "file-text"),
    ("Websites", "globe"),
    ("Start", "power"),
    ("About", "info"),
];
/// What's on each of those pages, what you change most first. The number says which list below makes the row.
const ORDER: [&[(u8, &str)]; 8] = [
    &[(1, "look studio"), (1, "fonts"), (4, "text"), (1, "home style"), (1, "effects"), (1, "showcase"), (1, "idle"), (1, "saver")],
    &[
        (3, "sound"),
        (3, "volume"),
        (3, "mixer"),
        (3, "studio"),
        (3, "start sound"),
        (3, "under music"),
        (3, "night"),
        (3, "playing"),
        (3, "small player"),
        (3, "film volume"),
        (3, "songs"),
        (3, "own sounds"),
        (3, "listen"),
    ],
    &[
        (2, "order"),
        (2, "sections"),
        (2, "tools"),
        (2, "games"),
        (2, "music"),
        (2, "media"),
        (2, "apps"),
        (0, "by hour"),
        (1, "widgets"),
        (1, "welcome"),
        (1, "name"),
        (1, "cups"),
        (2, "hidden"),
        (2, "look"),
    ],
    &[(5, "keys"), (0, "hotkey"), (5, "quick key"), (5, "snip key"), (5, "screen keys"), (5, "rumble")],
    &[
        (4, "vault"),
        (4, "backup"),
        (4, "weekly backup"),
        (4, "daily backup"),
        (4, "backup copy"),
        (4, "backup work"),
        (4, "backups"),
        (4, "history"),
        (4, "copied"),
        (4, "words"),
    ],
    &[(6, "accounts"), (6, "block ads"), (6, "engine"), (6, "answers"), (6, "answer secs"), (6, "web here"), (6, "sign out")],
    &[(0, "autostart"), (0, "full"), (0, "start on"), (0, "intro"), (0, "close ask"), (0, "close yes")],
    &[
        (7, "version"),
        (7, "check"),
        (7, "updates"),
        (7, "report"),
        (7, "crash"),
        (7, "privacy"),
        (7, "data"),
        (7, "pictures"),
        (7, "memory"),
        (7, "speed"),
        (7, "pack"),
        (7, "stick"),
        (7, "install"),
        (7, "thanks"),
    ],
];
/// What each sound is for.
pub fn when(s: Sound) -> &'static str {
    use Sound::*;
    match s {
        Move => "Moving",
        End => "The end of a row",
        Select => "Pressing something",
        Back => "One step back",
        Section => "Another section",
        Untick => "Not done after all",
        Tick => "Ticking off a to-do",
        Choose => "Choosing something in a pop-up",
        Cancel => "Cancelling a pop-up",
        Close => "Closing a small menu",
        Options => "Opening a small menu",
        Page => "Opening a page",
        Popup => "A pop-up or the Control Centre",
        Saved => "Something is saved",
        Problem => "Something is wrong",
        Home => "Arriving at the menu",
        Open => "Opening a note, a game or a program",
        Trophy => "A trophy",
        Start => "The app starts",
    }
}

/// "Titles are in Georgia, everything else is in the app's own font."
fn fonts_said(l: &[String; 3], cuts: [crate::gfx::Cut; 3]) -> String {
    let name = |i: usize| {
        let f = if l[i].is_empty() { "the app's own font" } else { &l[i] };
        match cuts[i].said() {
            s if s.is_empty() => f.to_string(),
            s => format!("{f} {s}"),
        }
    };
    let [titles, texts, labels] = [name(0), name(1), name(2)];
    match () {
        _ if titles == texts && texts == labels => {
            format!("One for titles, one for descriptions and one for buttons. Everything is in {texts} now.")
        }
        _ if texts == labels => format!("Titles are in {titles}, everything else is in {texts}."),
        _ if titles == labels => format!("Descriptions are in {texts}, everything else is in {titles}."),
        _ if titles == texts => format!("Buttons are in {labels}, everything else is in {texts}."),
        _ => format!("Titles are in {titles}, descriptions in {texts} and buttons in {labels}."),
    }
}

pub struct Settings {
    /// How many older versions of notes there are, and how large.
    kept: std::cell::Cell<Option<(usize, u64)>>,
    /// The same for pictures.
    pictures: std::cell::Cell<Option<(usize, u64)>>,
    group: usize,
    body: Body,
    tracks: Vec<(usize, R)>,
    pull: Option<usize>,
    begun: bool,
    /// What the setting you're at does.
    panel: Panel,
}
impl Settings {
    fn lines(&self, a: &App) -> Vec<Line> {
        let order = ORDER[self.group.min(ORDER.len() - 1)];
        let mut from: Vec<(u8, Vec<Line>)> = vec![];
        let mut l = vec![];
        for (n, key) in order {
            if !from.iter().any(|f| f.0 == *n) {
                from.push((*n, self.made(a, *n)));
            }
            let Some((_, rows)) = from.iter_mut().find(|f| f.0 == *n) else { continue };
            // (Some rows are only there sometimes, such as the one that brings hidden tiles back.)
            if let Some(i) = rows.iter().position(|r| r.key == *key) {
                l.push(rows.swap_remove(i));
            }
        }
        l
    }
    /// The rows by what they're about.
    fn made(&self, a: &App, which: u8) -> Vec<Line> {
        let s = &a.s;
        match which {
            0 => vec![
                pick(
                    "start on",
                    "Start on",
                    "The tile that's selected when the app starts.",
                    &["Overview", "What I opened last"],
                    s.start_last as usize,
                    |a, v| a.s.start_last = v == 1,
                ),
                switch("full", "Full screen", "Fill the whole screen when the app starts. F11 switches it at any time.", s.full, |a, v| {
                    a.s.full = v
                }),
                switch("autostart", "Start with Windows", "Opens Bowerbird when you sign in to Windows.", s.autostart, |a, v| {
                    a.set_autostart(v)
                }),
                switch(
                    "by hour",
                    "Home follows the hour",
                    "School in the morning, Projects in the afternoon, Games in the evening, Music late at night.",
                    s.by_hour,
                    |a, v| {
                        a.s.by_hour = v;
                        a.home_by_hour();
                    },
                ),
                switch("intro", "Opening animation", "Points of light, before the menu comes up. Any key skips it.", s.intro, |a, v| {
                    a.s.intro = v
                }),
                switch("close ask", "Ask before closing", "“Are you sure?” when you close the app from Home.", s.close_ask, |a, v| {
                    a.s.close_ask = v
                }),
                pick(
                    "close yes",
                    "The answer that's selected",
                    "In that question, and before your computer restarts or shuts down.",
                    &["No", "Yes"],
                    s.close_yes as usize,
                    |a, v| a.s.close_yes = v == 1,
                ),
                pick(
                    "hotkey",
                    "A key from anywhere",
                    "Brings the app to the front, whatever you're doing.",
                    &["None", "Ctrl + Alt + H", "Ctrl + Alt + M", "Ctrl + Alt + P", "Ctrl + Shift + F11"],
                    HOTKEYS.iter().position(|h| *h == s.hotkey).unwrap_or(0),
                    |a, v| {
                        a.s.hotkey = HOTKEYS[v].into();
                        a.asks.push("hotkey");
                    },
                ),
            ],
            1 => vec![
                button(
                    "name",
                    "Your name",
                    if s.name.is_empty() { "For the greeting on the overview." } else { &s.name },
                    "pencil",
                    "Change",
                    |a| {
                        let n = a.s.name.clone();
                        let mut f = Form::new("your name", "Your name", "Save").fill("You can leave this empty", &n, 1).all_chosen().save(
                            |a, f| {
                                a.s.name = f.text(0).trim().into();
                                a.s.dirty = true;
                                a.sound(Sound::Saved);
                                a.renew_info();
                                Ok(())
                            },
                        );
                        f.key.clear();
                        a.open(f);
                    },
                ),
                button("widgets", "Cards on the overview", "Choose what you see first.", "layout-dashboard", "Choose", |a| {
                    a.edit_widgets()
                }),
                button("welcome", "Picture on the overview", "One of your own, behind the greeting.", "image", "Change", |a| {
                    a.choose_welcome()
                }),
                button(
                    "look studio",
                    "Look studio",
                    "Colours, glass, corners, the background and its weather.",
                    "swatch-book",
                    "Open",
                    |a| a.open_looks(),
                ),
                button("fonts", "Fonts", &fonts_said(&s.style.fonts(), s.style.cuts), "case-sensitive", "Choose", |a| a.open_letters()),
                pick(
                    "home style",
                    "How Home is laid out",
                    "The cross of the PlayStation 3, blades side by side, a grid, or one row of big tiles.",
                    &crate::homes::STYLES,
                    s.home_style as usize,
                    |a, v| a.s.home_style = v as u8,
                ),
                pick(
                    "effects",
                    "Moving backgrounds and lights",
                    "Drifting pictures, points of light and the weather.",
                    &["Automatic", "Always on", "Off"],
                    match s.effects.as_str() {
                        "on" => 1,
                        "off" => 2,
                        _ => 0,
                    },
                    |a, v| {
                        a.s.effects = ["auto", "on", "off"][v].into();
                        a.effects_changed();
                    },
                ),
                pick(
                    "showcase",
                    "Showcase",
                    "Your pictures across the whole screen when you haven't touched anything for a while.",
                    &["After 2 minutes", "After 5 minutes", "After 10 minutes", "After 30 minutes", "Never"],
                    REST.iter().position(|m| *m == s.showcase).unwrap_or(1),
                    |a, v| a.s.showcase = REST[v],
                ),
                pick("idle", "It shows", "What you see then.", &["Your pictures", "A large clock"], s.idle_clock as usize, |a, v| {
                    a.s.idle_clock = v == 1
                }),
                switch("saver", "Longer on battery", "Saves power while your computer isn't plugged in.", s.saver, |a, v| a.s.saver = v),
                switch("cups", "Trophy messages", "Say so when you earn one.", s.trophy_messages, |a, v| a.s.trophy_messages = v),
            ],
            2 => {
                let lost: Vec<&String> = s.sections.iter().filter(|x| !a.v.has_folder(x)).collect();
                let about = if lost.is_empty() {
                    s.sections.join(", ")
                } else {
                    format!("There's no folder called {} in your vault.", lost.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" or "))
                };
                let hidden = s.hidden.len();
                let mut l = vec![
                    button(
                        "order",
                        "The order of the menu",
                        &a.home.tabs[2.min(a.home.tabs.len())..].iter().map(|t| last(t)).collect::<Vec<_>>().join(", "),
                        "arrow-up-down",
                        "Change",
                        |a| a.arrange_menu(),
                    ),
                    Line {
                        bad: !lost.is_empty(),
                        ..button("sections", "Folders across the top", &about, "pencil", "Change", |a| {
                            let t = a.s.sections.join(", ");
                            let hint = "Folders in your vault, with commas between them. \
                                        A note with the same name as its folder comes first in it.";
                            let mut f = Form::new("sections", "Folders across the top", "Save")
                                .fill("World, Projects, School", &t, 1)
                                .says(move |_, _| hint.into())
                                .save(|a, f| {
                                    let named = f.text(0);
                                    let l = named.split(',').map(|s| s.trim().trim_matches(['/', '\\']).replace('\\', "/"));
                                    let l: Vec<String> = l.filter(|s| !s.is_empty()).collect();
                                    if let Some(x) = l.iter().find(|x| !a.v.has_folder(x)) {
                                        return Err(format!("There's no folder called {x}. Capital letters matter."));
                                    }
                                    let taken = ["Home", "Today", "Games", "Apps", "Music", "Media", "Tools", "Settings", "Close"];
                                    if let Some(x) = l.iter().find(|x| taken.contains(&x.as_str())) {
                                        let why = "is the name of another section. Give that folder a different name first.";
                                        return Err(format!("{x} {why}"));
                                    }
                                    let mut one = vec![];
                                    for x in l {
                                        if !one.contains(&x) {
                                            one.push(x);
                                        }
                                    }
                                    a.set_sections(one);
                                    a.sound(Sound::Saved);
                                    Ok(())
                                });
                            f.key.clear();
                            a.open(f);
                        })
                    },
                    switch("games", "Games", "Every game that's installed, with its cover.", s.games, |a, v| {
                        a.s.games = v;
                        a.renew_sections();
                    }),
                    switch("apps", "Apps", "Your programs, websites, folders and files.", s.apps, |a, v| {
                        a.s.apps = v;
                        a.renew_sections();
                    }),
                    switch("music", "Music", "YouTube, Spotify and your own songs, played here in the app.", s.music, |a, v| {
                        a.s.music = v;
                        a.renew_sections();
                    }),
                    switch("media", "Media", "Your pictures, renders, screenshots and videos.", s.media, |a, v| {
                        a.s.media = v;
                        a.renew_sections();
                    }),
                    switch("tools", "Tools", "The sky of notes, the map, boards, the calendar and a hundred more.", s.tools, |a, v| {
                        a.s.tools = v;
                        a.renew_sections();
                    }),
                    button(
                        "look",
                        "New games and programs",
                        "They're looked for each time the app starts.",
                        "refresh-cw",
                        "Look again",
                        |a| {
                            a.asks.push("look");
                            a.toasts.with("refresh-cw", "Looking for games and programs…", Act::None);
                        },
                    ),
                ];
                if hidden > 0 {
                    l.push(button(
                        "hidden",
                        "Hidden tiles",
                        &format!("You've hidden {}.", amount(hidden, "tile")),
                        "eye",
                        "Bring back",
                        |a| {
                            let was = std::mem::take(&mut a.s.hidden);
                            let n = was.len();
                            a.undo_with("They're hidden again.".into(), move |a| {
                                a.s.hidden = was.clone();
                                a.s.dirty = true;
                                a.renew_home();
                                true
                            });
                            a.s.dirty = true;
                            a.renew_home();
                            a.sound(Sound::Saved);
                            a.toasts.with("eye", format!("{} back in place.", amount(n, "tile")), act(|a| a.undo()));
                        },
                    ));
                }
                l
            }
            3 => vec![
                switch("sound", "Sounds", "For everything you do here. M switches them at any time.", s.sound, |a, v| {
                    a.s.sound = v;
                    a.audio.on = v;
                }),
                line("volume", "Volume", "", Has::Level(s.volume as i32, 5, 100, 5), |a, v| {
                    a.set_volume(v);
                    a.sound(Sound::Select);
                }),
                line(
                    "film volume",
                    "Volume of videos",
                    "Only for videos that play in the app. In a video, use the up and down arrows.",
                    Has::Level(s.film_level as i32, 0, 100, 5),
                    |a, v| {
                        a.s.film_level = v as u32;
                        a.s.film_mute = false;
                        a.s.dirty = true;
                        a.sound(Sound::Select);
                    },
                ),
                switch(
                    "under music",
                    "Softer while music plays",
                    "So the menu doesn't get in the way of a song.",
                    s.under_music,
                    |a, v| a.s.under_music = v,
                ),
                pick(
                    "night",
                    "Quiet hours",
                    "For when nobody should wake up.",
                    &["Never", "22:00 to 7:00, soft", "22:00 to 7:00, silent", "20:00 to 8:00, soft", "20:00 to 8:00, silent"],
                    match (s.night.on, s.night.from, s.night.silent) {
                        (false, ..) => 0,
                        (_, 1320, false) => 1,
                        (_, 1320, true) => 2,
                        (_, _, false) => 3,
                        _ => 4,
                    },
                    |a, v| {
                        let (from, to) = if v < 3 { (1320, 420) } else { (1200, 480) };
                        a.s.night = crate::store::Night { on: v > 0, from, to, silent: v == 2 || v == 4 };
                    },
                ),
                button(
                    "mixer",
                    "Volume of each program",
                    "Music, games and browser, each with its own slider.",
                    "sliders-horizontal",
                    "Open",
                    |a| a.open_mixer(),
                ),
                switch("start sound", "Sound when the app starts", "Turn this off to start in silence.", s.start_sound, |a, v| {
                    a.s.start_sound = v
                }),
                switch(
                    "playing",
                    "What other apps play",
                    "Songs and videos from Spotify, your browser and other programs.",
                    s.playing,
                    |a, v| {
                        a.s.playing = v;
                        if v {
                            a.playing_start();
                        } else {
                            a.playing_stop();
                        }
                    },
                ),
                switch(
                    "small player",
                    "Small player in the corner",
                    "Keeps what's playing in sight while you do something else in the app.",
                    s.small_player,
                    |a, v| {
                        a.s.small_player = v;
                    },
                ),
                switch("songs", "Songs", "A note or a place in your world can have its own song.", s.songs, |a, v| {
                    a.s.songs = v;
                }),
                button(
                    "studio",
                    "Sound studio",
                    "Change every sound in every way, say in words what you want, or take a whole other set.",
                    "audio-waveform",
                    "Open",
                    |a| a.open_studio(None),
                ),
                button(
                    "own sounds",
                    "Use your own",
                    "Put a sound file in this folder and name it after the one it replaces, such as Move.wav.",
                    "folder-open",
                    "Open folder",
                    |a| a.open_sound_folder(),
                ),
                line("listen", "Listen", "", Has::Sounds, |a, v| a.audio.play(SOUNDS[v as usize].0)),
            ],
            4 => {
                let kept = self.kept.get().unwrap_or_else(|| a.v.history_size());
                self.kept.set(Some(kept));
                vec![
                    line(
                        "text",
                        "Text size",
                        "The text already grows with the window. This makes it smaller or larger still.",
                        Has::Level(s.text as i32, 70, 160, 10),
                        |a, v| {
                            a.s.text = v as u32;
                            a.sound(Sound::Move);
                        },
                    ),
                    button("vault", "Where your notes are", &s.vault.replace('/', "\\"), "folder-open", "Change", |a| a.choose_vault()),
                    switch(
                        "weekly backup",
                        "Back up by itself",
                        "All your notes and boards in one small file.",
                        s.backup.weekly,
                        |a, v| a.s.backup.weekly = v,
                    ),
                    switch("daily backup", "Every day", "Off: once a week.", s.backup.daily, |a, v| a.s.backup.daily = v),
                    button(
                        "backup copy",
                        "Copy to your NAS or a drive",
                        &if s.backup.copy_to.is_empty() {
                            "Each backup is also put in a folder you choose.".to_string()
                        } else {
                            format!("Copies go to {}.", s.backup.copy_to)
                        },
                        "folder",
                        if s.backup.copy_to.is_empty() { "Choose folder" } else { "Change" },
                        |a| a.choose_backup_copy(),
                    ),
                    switch(
                        "backup work",
                        "Copy your work files there too",
                        "Blender, Photoshop and other project files you changed, in a folder for each day.",
                        s.backup.work,
                        |a, v| a.s.backup.work = v,
                    ),
                    button("backup", "Back up everything", &a.backups_said(), "archive", "Do it now", |a| a.back_up(false)),
                    button(
                        "backups",
                        "Your backups",
                        "Open one in Windows and take out what you need.",
                        "folder-open",
                        "Open folder",
                        |a| a.show_backups(),
                    ),
                    switch("copied", "Remember what you copy", "The last twelve texts and pictures.", s.remember_copied, |a, v| {
                        a.s.remember_copied = v;
                        if !v {
                            a.copied.clear();
                        }
                    }),
                    button(
                        "history",
                        "Older versions",
                        &if kept.0 == 0 {
                            "A copy is kept before every change you make here. There are none yet.".to_string()
                        } else {
                            format!(
                                "A copy is kept before every change you make here: {}, {} so far.",
                                amount(kept.0, "copy").replace("copys", "copies"),
                                megabytes(kept.1)
                            )
                        },
                        "folder-open",
                        "Open folder",
                        |a| {
                            let p = a.v.history.clone();
                            let _ = std::fs::create_dir_all(&p);
                            a.open_outside(&p.to_string_lossy());
                        },
                    ),
                    button(
                        "words",
                        "Words you taught the spelling check",
                        &if s.words.is_empty() {
                            "None yet. Right-click a word with a line under it to add it.".to_string()
                        } else {
                            s.words.join(", ")
                        },
                        "trash-2",
                        "Forget them",
                        |a| {
                            if a.s.words.is_empty() {
                                return a.sound(Sound::End);
                            }
                            let was = std::mem::take(&mut a.s.words);
                            a.spell.relearn(&[]);
                            a.s.dirty = true;
                            a.undo_with("The words are back.".into(), move |a| {
                                a.s.words = was.clone();
                                a.spell.relearn(&was);
                                a.s.dirty = true;
                                true
                            });
                            a.sound(Sound::Saved);
                            a.toasts.with("undo-2", "Forgotten. Ctrl+Z brings them back.", act(|a| a.undo()));
                        },
                    ),
                ]
            }
            5 => vec![
                pick(
                    "quick key",
                    "Key for the quick bar",
                    "Opens it over any program, even while this window is closed.",
                    &["None", "Ctrl + Alt + Space", "Alt + Space", "Ctrl + Alt + K", "Ctrl + Shift + Space"],
                    QUICK_KEYS.iter().position(|k| *k == s.quick_key).unwrap_or(0),
                    |a, v| {
                        a.s.quick_key = QUICK_KEYS[v].into();
                        a.asks.push("hotkey");
                    },
                ),
                pick(
                    "snip key",
                    "Key for a screen snip",
                    "Takes part of the screen from any program.",
                    &["None", "Ctrl + Alt + S", "Ctrl + Alt + X", "Ctrl + Alt + 4"],
                    SNIP_KEYS.iter().position(|k| *k == s.snip_key).unwrap_or(0),
                    |a, v| {
                        a.s.snip_key = SNIP_KEYS[v].into();
                        a.asks.push("hotkey");
                    },
                ),
                button("keys", "Every key and button", "For the keyboard and for a controller.", "keyboard", "Show", |a| a.open_keys()),
                switch(
                    "screen keys",
                    "Keyboard for the controller",
                    "On the screen, with suggestions from your own notes.",
                    s.screen_keys,
                    |a, v| a.s.screen_keys = v,
                ),
                switch(
                    "rumble",
                    "Vibration",
                    "A light tap in the controller when something opens. A PlayStation controller needs its cable for this.",
                    s.rumble,
                    |a, v| {
                        a.s.rumble = v;
                        if v {
                            a.asks.push("tap");
                        }
                    },
                ),
            ],
            6 => vec![
                button(
                    "accounts",
                    "Your accounts",
                    "Firefox can hand over the websites you're signed in to, so the app knows you there too.",
                    "key-round",
                    "Choose",
                    |a| a.open_accounts(None),
                ),
                pick(
                    "engine",
                    "Search the web with",
                    "For the quick bar and the search.",
                    &crate::ask::ENGINES,
                    crate::ask::ENGINES.iter().position(|e| *e == s.engine).unwrap_or(0),
                    |a, v| a.s.engine = crate::ask::ENGINES[v].into(),
                ),
                switch(
                    "block ads",
                    "Block ads and trackers",
                    "Like Brave, in every page inside the app. Spotify is left alone, as it suspends accounts for it.",
                    s.block_ads,
                    |a, v| a.s.block_ads = v,
                ),
                switch("web here", "Open web searches in the app", "From the quick bar and the search.", s.web_here, |a, v| {
                    a.s.web_here = v
                }),
                switch(
                    "answers",
                    "Answers in a card",
                    "Ctrl + Enter in the search or the quick bar asks Google's AI.",
                    s.answers,
                    |a, v| a.s.answers = v,
                ),
                pick(
                    "answer secs",
                    "The card stays for",
                    "Counted from when the whole answer is there.",
                    &["5 seconds", "10 seconds", "15 seconds", "20 seconds", "30 seconds", "1 minute", "Until you close it"],
                    ANSWER_SECS.iter().position(|k| *k == s.answer_secs).unwrap_or(2),
                    |a, v| a.s.answer_secs = ANSWER_SECS[v],
                ),
                button(
                    "sign out",
                    "Sign out everywhere",
                    "Every website forgets you in the app. Your browser stays signed in.",
                    "log-out",
                    "Sign out",
                    |a| a.ask_sign_out(),
                ),
            ],
            _ => {
                let pictures = self.pictures.get().unwrap_or_else(|| crate::kept::sum(&a.data.join("pictures")));
                self.pictures.set(Some(pictures));
                vec![
                    line(
                        "version",
                        "Version",
                        "Everything stays on this computer. Only the websites you open in the app go online.",
                        Has::Text(env!("CARGO_PKG_VERSION").into()),
                        |_, _| {},
                    ),
                    button(
                        "data",
                        "What the app remembers",
                        "Your settings, tiles, trophies and older versions of notes. Your notes themselves are in your vault.",
                        "folder-open",
                        "Open folder",
                        |a| {
                            let p = std::path::absolute(&a.data).unwrap_or(a.data.clone());
                            a.open_outside(&p.to_string_lossy());
                        },
                    ),
                    button("privacy", "Privacy", "What's kept on this computer, and what goes online.", "lock", "Read", |a| {
                        a.open_privacy()
                    }),
                    switch(
                        "updates",
                        "Tell me about new versions",
                        "Asks the project's page at the start. Nothing about you goes with the question.",
                        a.s.updates,
                        |a, v| a.s.updates = v,
                    ),
                    button("check", "New version", "Look now.", "download", "Check", |a| a.look_for_update(true)),
                    button(
                        "report",
                        "Report a problem",
                        "A report with nothing personal in it, for you to send.",
                        "message-circle-more",
                        "Prepare",
                        |a| a.open_report(),
                    ),
                    button("crash", "What went wrong last", "If the app has stopped unexpectedly, this says why.", "info", "Show", |a| {
                        a.open_crash()
                    }),
                    button(
                        "stick",
                        "Put it on a USB drive",
                        "The app and its settings, ready to run from the drive.",
                        "move",
                        "Choose",
                        |a| a.choose_stick(),
                    ),
                    button(
                        "install",
                        "Install on this computer",
                        "A copy with a Start menu shortcut, removable like any program.",
                        "plus",
                        "Install",
                        |a| a.install_here(),
                    ),
                    button(
                        "pack",
                        "Share your look and sounds",
                        "One file. Dropped on Bowerbird, it puts them on.",
                        "external-link",
                        "Save",
                        |a| a.share_pack(),
                    ),
                    button(
                        "memory",
                        "Memory in use",
                        &format!("{:.0} MB right now, the number Task Manager shows.", crate::win::memory_now()),
                        "gauge",
                        "Measure",
                        |a| a.open_speed(),
                    ),
                    button(
                        "speed",
                        "How it runs",
                        "How fast it opens, what it needs, how even its movement is and how much room it takes, measured on your computer.",
                        "gauge",
                        "Show",
                        |a| a.open_speed(),
                    ),
                    button(
                        "pictures",
                        "Pictures kept ready",
                        &if pictures.0 == 0 {
                            "Paintings and photos are kept in a form that opens at once. There are none right now.".to_string()
                        } else {
                            format!(
                                "{} in {}, so paintings and photos open at once. The app looks after them by itself. \
                                 If you empty it, they're made again when you need them.",
                                amount(pictures.0, "picture"),
                                megabytes(pictures.1)
                            )
                        },
                        "images",
                        "Empty",
                        |a| {
                            crate::kept::clear(&a.data.join("pictures"));
                            a.with_view::<Settings, _>(|s, _| s.pictures.set(None));
                            a.sound(Sound::Saved);
                            a.toasts.plain("Empty. They come back by themselves.");
                        },
                    ),
                    button("thanks", "Icons", "From Lucide, free to use under the ISC licence.", "external-link", "lucide.dev", |a| {
                        a.open_outside("https://lucide.dev")
                    }),
                ]
            }
        }
    }
    /// What a row can be turned to with left and right.
    fn turn(&self, a: &mut App, l: &Line, d: i32) {
        let to = match &l.has {
            Has::Pick(v, at) => (*at as i32 + d).rem_euclid(v.len() as i32),
            Has::Level(at, least, most, step) => {
                let to = (((at + d * step) as f32 / *step as f32).round() as i32 * step).within(*least, *most);
                if to == *at {
                    return a.sound(Sound::End);
                }
                to
            }
            _ => return,
        };
        (l.set)(a, to);
        a.s.dirty = true;
    }
    fn group(&mut self, a: &mut App, to: usize) {
        if to != self.group {
            a.sound(Sound::Select);
            self.group = to;
            self.panel.away();
            self.kept.set(None);
            self.body.scroll = Scroll::default();
            a.ui.want = Some(id(("settings group", to)));
        }
    }
    fn set_level(&self, a: &mut App, i: usize, x: f32) {
        let lines = self.lines(a);
        let Some(l) = lines.get(i) else { return };
        let Some(t) = self.tracks.iter().find(|t| t.0 == i).map(|t| t.1) else { return };
        if let Has::Level(at, least, most, step) = l.has {
            let v = least + (((x - t.x) / t.w).within(0.0, 1.0) * (most - least) as f32 / step as f32).round() as i32 * step;
            if v != at {
                (l.set)(a, v);
                a.s.dirty = true;
            }
        }
    }
}
impl View for Settings {
    fn name(&self) -> &'static str {
        "settings"
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let l = self.lines(a);
        let on = l.iter().find(|l| id(("setting", l.key)) == a.ui.focus);
        let mut h = match on.map(|l| &l.has) {
            Some(Has::Pick(..) | Has::Level(..)) => vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Change")],
            Some(Has::Switch(_)) => vec![(Cap::Open, "Switch")],
            _ => vec![(Cap::Open, "Choose")],
        };
        h.extend([(Cap::Left, ""), (Cap::Right, "Other settings"), (Cap::Back, "Back")]);
        h
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut y = a.page_head("Settings", "", vec![]);
        a.ui.row = 3;
        let groups: Vec<Choice> =
            GROUPS.iter().enumerate().map(|(i, g)| (Some(g.1), g.0.to_string(), i == self.group, Act::Tell(1000 + i as u32))).collect();
        y += a.choices("settings group", edge, y, w - edge * 2.0, &groups) + 26.0 * u;
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(id(("settings group", self.group)));
        }
        a.ui.fallback = id(("settings group", self.group));
        // What a setting does stands beside them. Without room for that, it comes up below them.
        let room = w - edge * 2.0;
        let (beside, between) = (a.m(264.0, 470.0), 26.0 * u);
        let side = room - beside - between >= a.m(520.0, 860.0);
        let wide = (if side { room - beside - between } else { room }).min(a.m(760.0, 1240.0));
        // In a really small window it would hide the settings themselves.
        let explains = side || h - y > 260.0 * a.dpi;
        let under = if side { 0.0 } else { self.panel.high };
        let mut here = None;
        let lines = self.lines(a);
        self.body.follow(a, h - y - under);
        let at = self.body.scroll.at;
        self.tracks.clear();
        self.body.begin(a, y);
        let (big, small) = (font(a.m(15.0, 21.0)).weight(600), font(a.m(12.5, 16.5)).height(1.38));
        let pad = a.m(16.0, 26.0);
        let gap = 10.0 * u;
        let mut ly = 8.0 * u;
        for (i, l) in lines.iter().enumerate() {
            let has_w = match &l.has {
                Has::Switch(_) => a.m(50.0, 62.0),
                Has::Pick(v, _) => v.iter().map(|t| a.g.wide(t, big.weight(500))).fold(0.0, f32::max) + a.m(64.0, 88.0),
                Has::Level(..) => a.m(240.0, 380.0),
                Has::Button(_, t) => a.g.wide(t, font(a.m(13.5, 17.0)).weight(500)) + a.m(60.0, 78.0),
                Has::Text(t) => a.g.wide(t, big.weight(400)),
                Has::Sounds => 0.0,
            }
            .min(wide * 0.5);
            let key = id(("setting", l.key));
            let tw = wide - pad * 2.0 - has_w - 30.0 * u;
            let title = a.g.words(&l.title, big.lines(2), tw);
            let about = (!l.about.is_empty()).then(|| a.g.words(&l.about, small.lines(3), tw));
            let th = title.h + about.as_ref().map_or(0.0, |t| t.h + 2.0 * u);
            if matches!(l.has, Has::Sounds) {
                // every sound, to hear it
                let y1 = y + ly + pad * 0.7 - at;
                a.g.say(&title, edge, y1, white(1.0));
                let y2 = y1 + title.h + 12.0 * u;
                let list: Vec<Choice> = SOUNDS
                    .iter()
                    .enumerate()
                    .rev()
                    .map(|(n, s)| {
                        (Some(if a.bench.plain(n) { "play" } else { "music" }), capital(s.1.name), false, Act::Tell(2000 + n as u32))
                    })
                    .collect();
                a.ui.row = 10 + i as u32 * 2;
                let ch = a.choices("listen", edge, y2, wide, &list);
                let on = (0..SOUNDS.len())
                    .find(|n| {
                        let k = id(("listen", *n));
                        a.ui.focus == k && a.ui.keys || a.ui.hot(k)
                    })
                    .map(|n| when(SOUNDS[SOUNDS.len() - 1 - n].0));
                a.g.text(on.unwrap_or("Press one to hear it."), edge, y2 + ch + 12.0 * u, small, wide, QUIET);
                let end = ly + pad * 0.7 + title.h + 12.0 * u + ch + 12.0 * u + small.size * 1.4;
                for n in 0..SOUNDS.len() {
                    self.body.at(id(("listen", n)), ly, end);
                }
                ly = end + gap;
                continue;
            }
            let rh = (th + pad * 1.25).max(a.m(58.0, 82.0));
            let b = r(edge, y + ly - at, wide, rh);
            a.ui.row = 10 + i as u32 * 2;
            let text = matches!(l.has, Has::Text(_));
            if !text {
                let s = a.ui.put(&a.g, key, b, Act::Tell(i as u32 * 10));
                s.first = true;
                self.body.at(key, ly, ly + rh);
            }
            let hot = a.ui.hot(key) && !text;
            if hot || a.ui.lit(key) && here.is_none() {
                here = Some(i);
            }
            let k = a.ui.ease(
                key ^ 3,
                if a.ui.lit(key) {
                    0.17
                } else if hot {
                    0.12
                } else {
                    0.07
                },
                0.14,
            );
            let rad = 16.0 * u;
            a.g.block(b, rad, white(k));
            let ty = b.cy() - th / 2.0;
            a.g.say(&title, b.x + pad, ty, white(1.0));
            if let Some(t) = &about {
                a.g.say(t, b.x + pad, ty + title.h + 2.0 * u, if l.bad { LATE } else { QUIET });
            }
            if explains && why(l.key).is_some() {
                let s = a.m(13.0, 17.0);
                let c = white(if hot || a.ui.lit(key) { 0.9 } else { 0.4 });
                a.g.icon("info", b.x + pad + title.w + 9.0 * u, ty + title.h / 2.0 - s * 0.46, s, 2.0, c);
            }
            let (right, cy) = (b.right() - pad, b.cy());
            match &l.has {
                Has::Switch(on) => {
                    let (sw, sh) = (a.m(46.0, 58.0), a.m(26.0, 33.0));
                    let s = r(right - sw, cy - sh / 2.0, sw, sh);
                    let k = a.ui.ease(key ^ 5, *on as u8 as f32, 0.18);
                    a.g.block(s, sh, mix(white(0.2), white(1.0), k));
                    let d = sh - a.m(6.0, 8.0);
                    let o = (sh - d) / 2.0;
                    a.g.dot(s.x + o + d / 2.0 + (sw - sh) * k, cy, d / 2.0, mix(white(1.0), INK, k));
                }
                Has::Pick(v, n) => {
                    let s = a.m(17.0, 22.0);
                    let t = a.g.words(&v[*n], big.weight(500).centre(), has_w - s * 2.0);
                    let x = right - has_w;
                    for (d, icon, ix) in [(1u32, "chevron-left", x), (2, "chevron-right", right - s)] {
                        let k = id(("turn", l.key, d));
                        let z = r(ix - 8.0 * u, cy - s, s + 16.0 * u, s * 2.0);
                        a.ui.put(&a.g, k, z, Act::Tell(i as u32 * 10 + d)).mouse_only = true;
                        let hot = a.ui.hot(k);
                        a.g.icon(icon, ix, cy - s / 2.0, s, 2.2, white(if hot { 1.0 } else { 0.62 }));
                    }
                    a.g.say(&t, x + s, cy - t.h / 2.0, white(1.0));
                }
                Has::Level(v, least, most, _) => {
                    let nw = a.g.wide("100%", big.weight(500).digits());
                    let t = r(right - has_w, cy - 3.0 * u, has_w - nw - 22.0 * u, 6.0 * u);
                    self.tracks.push((i, t));
                    let k = a.ui.ease(key ^ 5, (v - least) as f32 / (most - least) as f32, 0.12);
                    a.g.block(t, t.h, white(0.22));
                    a.g.block(r(t.x, t.y, (t.w * k).max(t.h), t.h), t.h, white(1.0));
                    a.g.dot(t.x + t.w * k, cy, a.m(8.0, 11.0), white(1.0));
                    let n = a.g.words(&format!("{v}%"), big.weight(500).digits(), nw * 2.0);
                    a.g.say(&n, right - n.w, cy - n.h / 2.0, white(1.0));
                }
                Has::Button(icon, t) => {
                    let bh = a.m(32.0, 42.0);
                    let c = r(right - has_w, cy - bh / 2.0, has_w, bh);
                    let on = a.ui.lit(key);
                    a.g.block(c, bh, if on { white(1.0) } else { white(if hot { 0.28 } else { 0.18 }) });
                    let ink = if on { INK } else { white(1.0) };
                    let s = a.m(15.0, 19.0);
                    let ty = font(a.m(13.5, 17.0)).weight(500);
                    let tw = a.g.wide(t, ty);
                    let x = c.cx() - (tw + s + 8.0 * u) / 2.0;
                    a.g.icon(icon, x, cy - s / 2.0, s, 2.0, ink);
                    let q = a.g.words(t, ty, tw + 4.0);
                    a.g.say(&q, x + s + 8.0 * u, cy - q.h / 2.0, ink);
                }
                Has::Text(t) => {
                    let q = a.g.words(t, big.weight(400), has_w + 4.0);
                    a.g.say(&q, right - q.w, cy - q.h / 2.0, QUIET);
                }
                Has::Sounds => {}
            }
            if !text {
                a.ring(key, b, rad);
            }
            ly += rh + gap;
        }
        self.body.scroll.step(&mut a.ui, ly + 110.0 * u + under - (h - y));
        let l = self.hints(a);
        self.body.end(a, &l);
        // Without a setting under the pointer it stays at the last one, which may have changed.
        let last = self.panel.key;
        if let Some(l) = here.map(|i| &lines[i]).or_else(|| lines.iter().find(|l| l.key == last)) {
            let now = match l.has {
                Has::Switch(on) => on as usize,
                Has::Pick(_, at) => at,
                _ => 0,
            };
            self.panel.at(a, l.key, &l.title, now);
        }
        if side {
            self.panel.draw(a, r(edge + wide + between, y + 8.0 * u, beside, h), false);
        } else if explains {
            let hints = if w < 760.0 * a.dpi { 14.0 * u } else { 26.0 * u + a.m(12.0, 15.0) * 1.5 + 14.0 * u };
            self.panel.draw(a, r(edge, y, wide, h - hints - y), true);
        }
    }
    fn state(&self) -> String {
        format!("{}, {}", GROUPS[self.group].0, self.panel.state())
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            CASE.. => {
                if let Some((key, to)) = self.panel.pressed(n)
                    && let Some(l) = self.lines(a).iter().find(|l| l.key == key)
                {
                    (l.set)(a, to);
                    a.s.dirty = true;
                }
                return;
            }
            1000..1100 => {
                self.group(a, n as usize - 1000);
                return;
            }
            2000.. => {
                if let Some(s) = SOUNDS.get(n as usize - 2000) {
                    a.audio.play(s.0);
                }
                return;
            }
            _ => {}
        }
        let lines = self.lines(a);
        let Some(l) = lines.get(n as usize / 10) else { return };
        match (&l.has, n % 10) {
            (Has::Switch(on), _) => (l.set)(a, !on as i32),
            (Has::Button(..), _) => (l.set)(a, 0),
            (Has::Pick(..), 1) => self.turn(a, l, -1),
            (Has::Pick(..), _) => self.turn(a, l, 1),
            _ => return,
        }
        a.s.dirty = true;
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain() && !p.again && matches!(p.key, Key::Char('q' | 'e')) {
            let n = GROUPS.len();
            let to = (self.group + if p.key == Key::Char('q') { n - 1 } else { 1 }) % n;
            self.group(a, to);
            return true;
        }
        if p.plain() && matches!(p.key, Key::Left | Key::Right) {
            let lines = self.lines(a);
            if let Some(l) = lines.iter().find(|l| id(("setting", l.key)) == a.ui.focus) {
                if matches!(l.has, Has::Pick(..) | Has::Level(..)) {
                    self.turn(a, l, if p.key == Key::Left { -1 } else { 1 });
                } else {
                    a.sound(Sound::End);
                }
                return true;
            }
        }
        false
    }
    fn mouse_passes(&self) -> bool {
        self.pull.is_none()
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                self.pull = self.tracks.iter().find(|t| t.1.grow(16.0 * a.px()).has(x, y)).map(|t| t.0);
                if let Some(i) = self.pull {
                    self.set_level(a, i, x);
                    return true;
                }
                false
            }
            Mouse::Move(x, _) => {
                if let Some(i) = self.pull {
                    self.set_level(a, i, x);
                    return true;
                }
                false
            }
            Mouse::Up(..) => self.pull.take().is_some(),
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 110.0 * a.u);
    }
}
pub fn megabytes(n: u64) -> String {
    if n < 1 << 20 { "less than 1 MB".into() } else { format!("{} MB", n >> 20) }
}

impl App {
    pub fn open_settings(&mut self) {
        self.open_settings_at(0);
    }
    pub fn open_settings_at(&mut self, group: usize) {
        self.open(Settings {
            kept: Default::default(),
            pictures: Default::default(),
            group,
            body: Body::default(),
            tracks: vec![],
            pull: None,
            begun: false,
            panel: Panel::default(),
        });
    }
    /// The settings, at one of their groups.
    pub fn open_settings_named(&mut self, group: &str) {
        self.open_settings_at(GROUPS.iter().position(|g| g.0 == group).unwrap_or(0));
    }
    /// Other folders across the top.
    pub fn set_sections(&mut self, l: Vec<String>) {
        // A new order of the folders counts, so it goes before the one made by hand.
        self.s.menu_order.retain(|m| !l.contains(m));
        if !self.s.menu_order.is_empty() {
            let own = std::mem::take(&mut self.s.menu_order);
            self.s.menu_order = l.iter().cloned().chain(own).collect();
        }
        self.s.sections = l.clone();
        self.s.dirty = true;
        self.v.sections = l;
        self.renew();
        self.renew_sections();
    }
    pub fn renew_sections(&mut self) {
        self.s.dirty = true;
        let was = self.home.tab.clone();
        self.home.tabs = self.tabs();
        if !self.home.tabs.contains(&was) {
            self.start_home();
        } else {
            self.renew_home();
        }
    }
    /// Lights and movement were switched on or off.
    pub fn effects_changed(&mut self) {
        self.less = self.s.effects == "off";
    }
    pub fn open_sound_folder(&mut self) {
        let p = self.v.full("Files/Bowerbird/Sounds");
        if let Err(e) = std::fs::create_dir_all(&p) {
            return self.toasts.problem(format!("Couldn't make that folder: {}.", crate::change::why(&e)));
        }
        self.open_outside(&p.to_string_lossy());
    }
    /// Notes from another folder. The app starts again with them.
    pub fn choose_vault(&mut self) {
        let now = std::path::PathBuf::from(&self.s.vault);
        let Some(p) = self.os.choose("Where are your notes?", true, &[], false, Some(&now)).into_iter().next() else { return };
        if p.replace('\\', "/").trim_end_matches('/').eq_ignore_ascii_case(self.s.vault.replace('\\', "/").trim_end_matches('/')) {
            return;
        }
        self.s.vault = p.clone();
        self.s.dirty = true;
        self.toasts.with("folder-open", format!("Opening {}…", last(&p.replace('\\', "/"))), Act::None);
        self.asks.push("restart");
    }
}

/// Every switch and choice there is, for the search: (group, key, title, about). Nothing on disk is counted for it.
pub fn every_setting(a: &App) -> Vec<(usize, &'static str, String, String)> {
    (0..GROUPS.len())
        .flat_map(|group| {
            let page = Settings {
                kept: std::cell::Cell::new(Some((0, 0))),
                pictures: std::cell::Cell::new(Some((0, 0))),
                group,
                body: Body::default(),
                tracks: vec![],
                pull: None,
                begun: false,
                panel: Panel::default(),
            };
            page.lines(a).into_iter().map(move |l| (group, l.key, l.title, l.about))
        })
        .collect()
}
impl App {
    /// The settings at one switch.
    pub fn open_setting(&mut self, group: usize, key: &'static str) {
        self.open_settings_at(group);
        self.ui.want = Some(id(("setting", key)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_setting_has_its_place() {
        let text = include_str!("settings.rs");
        let made = &text[text.find("fn made(").unwrap()..text.find("/// What a row can be turned to").unwrap()];
        let keys: Vec<&str> = ORDER.iter().flat_map(|g| g.iter().map(|k| k.1)).collect();
        for (i, k) in keys.iter().enumerate() {
            assert!(!keys[..i].contains(k), "{k} is there twice");
            assert!(made.contains(&format!("\"{k}\"")), "nothing makes {k}");
        }
        // Every row that's made is on a page.
        for make in ["pick(", "switch(", "button(", "line("] {
            for (at, _) in made.match_indices(make) {
                let rest = made[at + make.len()..].trim_start();
                if let Some(k) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
                    assert!(keys.contains(&k), "{k} is on no page");
                }
            }
        }
    }
}
