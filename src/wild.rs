//! Presses thousands of random keys, buttons and words, like a cat on the keyboard, and looks whether anything breaks. For tests, on a copy
//! of the notes.
use crate::{app::*, base::*, paint::Rand, shot::key_of, store::Store, ui::*, vault::Vault};
use std::{collections::VecDeque, fs, sync::Mutex, time::Instant};

static LAST: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());
fn say(what: String) {
    let mut l = LAST.lock().unwrap_or_else(|e| e.into_inner());
    l.push_back(what);
    if l.len() > 24 {
        l.pop_front();
    }
}
fn told() -> String {
    LAST.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect::<Vec<_>>().join(" | ")
}

const MOVES: [&str; 15] =
    ["Left", "Right", "Up", "Down", "Right", "Down", "Enter", "Enter", "Esc", "Tab", "shift+Tab", "Home", "End", "PageUp", "PageDown"];
const KEYS: [&str; 57] = [
    "f",
    "k",
    "f",
    "[",
    "]",
    "Space",
    "Backspace",
    "Delete",
    "/",
    "n",
    "t",
    "c",
    "m",
    "x",
    "o",
    "q",
    "e",
    "?",
    "s",
    "g",
    "p",
    "+",
    "-",
    "0",
    "1",
    "ctrl+z",
    "ctrl+z",
    "ctrl+y",
    "ctrl+j",
    "ctrl+shift+h",
    "ctrl+Space",
    "ctrl+a",
    "ctrl+c",
    "ctrl+x",
    "ctrl+v",
    "ctrl+b",
    "ctrl+i",
    "ctrl+f",
    "ctrl+s",
    "ctrl+e",
    "ctrl+k",
    "ctrl+Left",
    "ctrl+Right",
    "ctrl+Backspace",
    "ctrl+Delete",
    "ctrl+Enter",
    "ctrl+Home",
    "ctrl+End",
    "shift+Left",
    "shift+Right",
    "shift+Down",
    "shift+End",
    "shift+Enter",
    "alt+Left",
    "F1",
    "F2",
    "F11",
];
const WORDS: [&str; 34] = [
    "a",
    "frost",
    "due tomorrow",
    "[[",
    "]]",
    "- [ ] ",
    "- ",
    "# ",
    "é",
    "👩‍👩‍👧",
    "\u{301}",
    "العربية",
    "汉字",
    "wwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwwww",
    " ",
    "\t",
    "::",
    "```",
    "> [!note] x",
    "| a | b |",
    "![[",
    "%%",
    "**",
    "https://example.com",
    " due 15 Jan 2027 at 17:00",
    "\"",
    "'",
    "\\",
    "---",
    "/",
    "exam",
    "\u{200d}",
    "1. ",
    ".",
];
const PADS: [&str; 15] =
    ["left", "right", "up", "down", "ok", "back", "tick", "search", "l1", "r1", "l2", "r2", "recent", "options", "centre"];
const SIZES: [(u32, u32); 9] =
    [(1600, 900), (2560, 1440), (1000, 640), (640, 400), (700, 1200), (1280, 720), (1920, 1080), (900, 500), (3440, 1440)];

pub struct Wild {
    q: Rand,
    pub bad: usize,
    slow: Vec<(f64, String)>,
}
impl Wild {
    fn n(&mut self, k: usize) -> usize {
        ((self.q.next() * k as f64) as usize).min(k.max(1) - 1)
    }
    fn pick<'x>(&mut self, l: &[&'x str]) -> &'x str {
        let i = self.n(l.len());
        l[i]
    }
    fn fail(&mut self, a: &App, what: &str) {
        self.bad += 1;
        println!(
            "FAIL wild: {what}\n     views: {}\n     before: {}",
            a.views.iter().map(|v| v.view.as_ref().map_or("?", |v| v.name())).collect::<Vec<_>>().join(" > "),
            told()
        );
    }
    fn note(&mut self, a: &App) -> String {
        let l: Vec<&String> = a.v.notes.keys().collect();
        if l.is_empty() {
            return "Inbox.md".into();
        }
        let i = self.n(l.len());
        l[i].clone()
    }

    fn one(&mut self, a: &mut App, w: &mut (u32, u32)) {
        let (gw, gh) = (a.g.w, a.g.h);
        let any = |s: &mut Self| (s.q.next() as f32 * gw, s.q.next() as f32 * gh);
        if self.n(12) == 0 {
            let pics: Vec<String> = a.v.pictures().map(|f| a.v.full(&f.path).to_string_lossy().into_owned()).collect();
            let i = self.n(pics.len().max(1));
            a.os.answer = match self.n(4) {
                0 => vec![],
                1 => vec!["C:\\Windows\\notepad.exe".into()],
                2 => vec!["C:\\nothing here.png".into()],
                _ => pics.get(i).cloned().into_iter().collect(),
            };
        }
        let p = |a: &mut App, k: &str, again: bool| {
            let mut k = key_of(k);
            k.again = again;
            a.event(Event::Key(k));
            if !again {
                a.event(Event::Up);
            }
        };
        match self.n(200) {
            0..=79 => {
                let k = self.pick(&MOVES);
                let again = self.n(4) == 0;
                say(k.into());
                p(a, k, again);
            }
            80..=101 => {
                let k = self.pick(&KEYS);
                say(k.into());
                p(a, k, false);
                if let Key::Char(c) = key_of(k).key
                    && !k.contains('+')
                {
                    a.event(Event::Text(c.to_string()));
                }
            }
            102..=119 => {
                let t = self.pick(&WORDS);
                say(format!("text {t}"));
                a.event(Event::Text(t.into()));
            }
            120..=152 => {
                let l = a.ui.spots.len();
                if l > 0 {
                    let i = self.n(l);
                    let s = a.ui.spots[i].r;
                    let (x, y) = (s.cx(), s.cy());
                    let right = self.n(6) == 0;
                    say(format!("{} {x:.0} {y:.0}", if right { "menu" } else { "click" }));
                    a.event(Event::Move(x, y));
                    if right {
                        a.event(Event::Menu(x, y));
                    } else {
                        a.event(Event::Down(x, y));
                        a.event(Event::Release(x, y));
                    }
                }
            }
            153..=158 => {
                let (x, y) = any(self);
                say(format!("click {x:.0} {y:.0}"));
                a.event(Event::Down(x, y));
                a.event(Event::Release(x, y));
            }
            159..=166 => {
                let l = a.ui.spots.len();
                let from = if l > 0 && self.n(2) == 0 {
                    let i = self.n(l);
                    (a.ui.spots[i].r.cx(), a.ui.spots[i].r.cy())
                } else {
                    any(self)
                };
                let to = any(self);
                say(format!("drag {:.0} {:.0} to {:.0} {:.0}", from.0, from.1, to.0, to.1));
                a.event(Event::Down(from.0, from.1));
                for i in 1..=4 {
                    let k = i as f32 / 4.0;
                    a.event(Event::Move(from.0 + (to.0 - from.0) * k, from.1 + (to.1 - from.1) * k));
                    if self.n(20) == 0 {
                        return;
                    }
                }
                if self.n(8) != 0 {
                    a.event(Event::Release(to.0, to.1));
                }
            }
            167..=174 => {
                let d = (self.q.next() as f32 - 0.5) * 8.0;
                say(format!("wheel {d:.1}"));
                a.event(Event::Wheel(if self.n(5) == 0 { d } else { 0.0 }, d));
            }
            175..=184 => {
                let k = self.pick(&PADS);
                say(format!("pad {k}"));
                a.pad = Some(crate::pad::Kind::PlayStation);
                a.event(Event::Key(crate::pad::press(crate::shot::pad_of(k), self.n(5) == 0)));
            }
            185 => {
                let i = self.n(SIZES.len());
                *w = SIZES[i];
                say(format!("size {}x{}", w.0, w.1));
                a.g.resize(w.0, w.1).unwrap();
            }
            186 => {
                a.dpi = [1.0, 1.25, 1.5, 2.0][self.n(4)];
                say(format!("dpi {}", a.dpi));
            }
            187 => {
                a.in_front = self.n(2) == 0;
                say(format!("front {}", a.in_front));
            }
            188 => {
                pretend(now() + (self.q.next() * 40.0 * 86400.0) as i64);
                a.now = now();
                say(format!("time {}", iso(a.now)));
                a.renew();
            }
            189..=190 => {
                let mut l: Vec<String> = vec![
                    "https://www.behance.net/".into(),
                    "C:\\Windows\\notepad.exe".into(),
                    "C:\\Windows".into(),
                    "C:\\nothing.png".into(),
                ];
                let s: Vec<String> = a.v.pictures().map(|f| a.v.full(&f.path).to_string_lossy().into_owned()).collect();
                if !s.is_empty() {
                    let i = self.n(s.len());
                    l.push(s[i].clone());
                }
                let i = self.n(l.len());
                let (x, y) = any(self);
                say(format!("drop {}", l[i]));
                a.event(Event::Drop(vec![l[i].clone()], x, y));
            }
            191..=193 => {
                let n = self.note(a);
                let t: String = (0..self.n(9))
                    .map(|_| {
                        let w = self.pick(&WORDS);
                        format!("{w}{}", self.pick(&["", " ", "\n", "\n\n", "\r\n"]))
                    })
                    .collect();
                say(format!("someone else writes {n}: {t:?}"));
                let _ = fs::write(a.v.full(&n), t);
                a.event(Event::Files);
            }
            194 => {
                let n = self.note(a);
                if !n.starts_with("Templates/") {
                    say(format!("someone else deletes {n}"));
                    let _ = fs::remove_file(a.v.full(&n));
                    a.event(Event::Files);
                }
            }
            195 => {
                let n = self.note(a);
                let to = format!("{} 2.md", n.trim_end_matches(".md"));
                say(format!("someone else renames {n}"));
                let _ = fs::rename(a.v.full(&n), a.v.full(&to));
                a.event(Event::Files);
            }
            196 => {
                let f = a.v.root.join(format!("Files/odd {}.{}", self.n(5), self.pick(&["png", "jpg", "svg", "gif"])));
                let junk: Vec<u8> = (0..self.n(3000)).map(|_| self.n(256) as u8).collect();
                say(format!("junk in {}", f.display()));
                let _ = fs::write(f, junk);
                a.event(Event::Files);
            }
            197 if self.n(3) > 0 => {
                let h = (self.n(4) > 0).then(|| crate::playing::Heard {
                    whose: crate::playing::Whose::Other,
                    rate: 1.0,
                    seek: self.n(2) > 0,
                    level: None,
                    film: 0.0,
                    app: self.pick(&["Spotify", "", "MSEdge", "汉字"]).into(),
                    id: "x".into(),
                    title: self.pick(&WORDS).into(),
                    artist: self.pick(&WORDS).into(),
                    on: self.n(2) == 0,
                    back: self.n(2) == 0,
                    next: self.n(2) == 0,
                    secs: [0.0, 225.0, 1e6][self.n(3)],
                    at: [0.0, 100.0, 1e7][self.n(3)],
                    since: Instant::now(),
                    album: String::new(),
                    art: None,
                });
                say(format!("another app plays {:?}", h.as_ref().map(|h| h.title.clone())));
                a.playing_fake(h);
            }
            197 => {
                let s = Instant::now();
                let _ = a.g.flush();
                let done = s.elapsed().as_millis();
                a.g.rest();
                say(format!("rest ({done} ms until the chip was done, {} ms to let go)", s.elapsed().as_millis() - done));
            }
            198 => {
                a.ui.calm = self.n(2) == 0;
                say(format!("calm {}", a.ui.calm));
            }
            _ => {
                say("leave".into());
                a.event(Event::Leave);
            }
        }
    }
    /// A few pictures later.
    fn on(&mut self, a: &mut App, t: &mut f64) {
        for _ in 0..self.n(4) + 1 {
            *t += [0.001, 0.0056, 0.016, 0.05, 0.3, 1.0][self.n(6)];
            a.frame(*t);
            a.asks.clear();
        }
        a.audio.flush(*t);
        a.audio.heard.clear();
        a.toasts.said.clear();
        a.os.log.clear();
        a.log.clear();
        a.songs.log.clear();
    }
    /// Esc always leads back to the menu.
    fn home(&mut self, a: &mut App, t: &mut f64) {
        for _ in 0..40 {
            if a.views.is_empty() {
                return;
            }
            a.event(Event::Key(Press::of(Key::Esc)));
            a.event(Event::Up);
            *t += 0.4;
            a.frame(*t);
            *t += 0.4;
            a.frame(*t);
        }
        self.fail(a, "Esc doesn't lead back to the menu");
        a.close_all();
        a.settle();
    }
    /// What the app knows is what the files say, and what it remembers can be read again.
    fn same(&mut self, a: &mut App, data: &std::path::Path) {
        a.event(Event::Files);
        let w = Vault::load(&a.v.root, a.v.sections.clone(), a.v.history.clone());
        if !a.v.files.keys().eq(w.files.keys()) {
            self.fail(a, "the list of files isn't right");
        }
        let wrong: Vec<&String> = w.notes.iter().filter(|(p, n)| a.v.note(p).is_none_or(|m| m.text != n.text)).map(|n| n.0).collect();
        if !wrong.is_empty() {
            let s = format!("notes aren't what the files say: {wrong:?}");
            self.fail(a, &s);
        }
        let odd: Vec<&String> = w.notes.keys().filter(|p| a.v.links_in(p) != w.links_in(p) || a.v.links_to(p) != w.links_to(p)).collect();
        if !odd.is_empty() {
            let s = format!("links aren't right: {odd:?}");
            self.fail(a, &s);
        }
        a.s.dirty = true;
        a.s.save().unwrap();
        let read = Store::load(data);
        let (x, y) = (serde_json::to_value(&a.s).unwrap(), serde_json::to_value(&read).unwrap());
        if x != y {
            self.fail(a, "the settings can't be read again");
        }
    }
}
pub fn go(a: &mut App, t: &mut f64, size: &mut (u32, u32), data: &std::path::Path, count: usize, seed: u32) -> usize {
    let old = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        println!("FAIL wild: it broke. Before that: {}", told());
        old(i);
    }));
    let mut w = Wild { q: Rand::new(seed.wrapping_mul(2654435761)), bad: 0, slow: vec![] };
    for i in 1..=count {
        // A screen would never ask for the next picture before the chip is done with the last few. Here nothing waits for it, and then
        // pictures pile up by the thousand.
        if i % 8 == 0 {
            a.g.catch_up();
        }
        let was = a.top_view().map_or("home", |v| v.name());
        let s = Instant::now();
        w.one(a, size);
        if w.n(6) == 0 {
            say("at once:".into());
            for _ in 0..w.n(5) + 1 {
                w.one(a, size);
            }
        }
        let half = s.elapsed().as_secs_f64() * 1000.0;
        w.on(a, t);
        let ms = s.elapsed().as_secs_f64() * 1000.0;
        w.slow.push((
            ms,
            format!(
                "{} in {was}, then {} ({half:.0} before it's drawn)",
                LAST.lock().unwrap().back().cloned().unwrap_or_default().chars().take(40).collect::<String>(),
                a.top_view().map_or("home", |v| v.name())
            ),
        ));
        if i % 60 == 0 {
            w.home(a, t);
        }
        if i % 250 == 0 {
            w.same(a, data);
        }
    }
    w.home(a, t);
    w.same(a, data);
    w.slow.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!(
        "wild: {count} things done, {} notes left. Slowest: {}",
        a.v.notes.len(),
        w.slow.iter().take(6).map(|s| format!("{:.0} ms {}", s.0, s.1)).collect::<Vec<_>>().join(", ")
    );
    w.bad
}
