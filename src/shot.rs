//! Runs the app without a window: presses keys, clicks and takes pictures, as a file of steps says. For tests.
use crate::{app::*, audio::Audio, base::*, gfx::*, panes::Which, pics::*, store::Store, things, ui::*, vault::Vault, win::Os};
use std::{fs, path::Path, time::Instant};

mod every;

pub fn save(px: &[u8], w: u32, h: u32, to: &str) {
    fs::write(to, png(&Px { px: px.to_vec(), w, h }).expect("the picture can't be written")).unwrap();
}
/// Files and folders as Windows names them, with everything before them.
fn whole(l: &str) -> Vec<String> {
    l.split('|')
        .map(|s| s.trim())
        .map(|s| {
            if Path::new(s).exists()
                && let Ok(p) = std::path::absolute(s)
            {
                p.to_string_lossy().into_owned()
            } else {
                s.to_string()
            }
        })
        .collect()
}
pub fn key_of(name: &str) -> Press {
    let mut p = Press::of(Key::Enter);
    let parts: Vec<&str> = if name == "+" { vec!["+"] } else { name.split('+').collect() };
    for m in &parts[..parts.len() - 1] {
        match m.to_lowercase().as_str() {
            "ctrl" => p.ctrl = true,
            "shift" => p.shift = true,
            "alt" => p.alt = true,
            "pad" => p.pad = true,
            "held" => p.again = true,
            _ => {}
        }
    }
    let l = parts[parts.len() - 1];
    p.key = match if l.chars().count() > 1 { l.to_lowercase() } else { l.to_string() }.as_str() {
        "left" => Key::Left,
        "right" => Key::Right,
        "up" => Key::Up,
        "down" => Key::Down,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "enter" => Key::Enter,
        "esc" => Key::Esc,
        "tab" => Key::Tab,
        "space" => Key::Space,
        "backspace" => Key::Back,
        "delete" => Key::Delete,
        f if f.len() > 1 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => Key::F(f[1..].parse().unwrap()),
        c => {
            let c = c.chars().next().unwrap();
            Key::Char(if p.ctrl { c.to_ascii_lowercase() } else { c })
        }
    };
    p
}
pub fn pad_of(k: &str) -> u32 {
    use crate::pad::*;
    match k {
        "left" => LEFT,
        "right" => RIGHT,
        "up" => UP,
        "down" => DOWN,
        "ok" => OK,
        "back" => BACK,
        "tick" => TICK,
        "search" => SEARCH,
        "l1" => L1,
        "r1" => R1,
        "l2" => L2,
        "r2" => R2,
        "recent" => RECENT,
        "options" => OPTIONS,
        "l3" => FLOATS,
        _ => CENTRE,
    }
}
struct Run<'x> {
    twice: std::collections::HashSet<u64>,
    a: &'x mut App,
    t: f64,
    w: u32,
    h: u32,
    bad: usize,
    line: usize,
    /// It runs in the real window, which draws by itself.
    live: bool,
    pause: f64,
    /// How much time goes by from one picture to the next.
    step: f64,
    /// The small window that's being used, instead of the big one.
    to: Option<Which>,
}
impl Run<'_> {
    /// Draws the next picture, and looks for two buttons with the same name inside, because keys would mix them up.
    fn frame(&mut self, dt: f64) -> f64 {
        if self.live {
            return 0.0;
        }
        self.t += dt;
        let next = self.a.frame(self.t);
        let next = next.min((self.a.panes_drawn(self.t) - self.t).max(0.0));
        self.a.asks.retain(|x| *x != "front");
        // Without a box, a click between two of its buttons would close it.
        if self.a.views.last().is_some_and(|l| !l.closing && self.a.t - l.opened > 0.3)
            && let Some(name) = self.a.top_view().filter(|v| matches!(v.sort(), Sort::Box | Sort::Menu)).map(|v| v.name())
            && !self.a.ui.has_box()
            && self.twice.insert(id(("no box", name)))
        {
            self.bad += 1;
            println!("FAIL line {}: the pop-up {name} doesn't say where it is", self.line);
        }
        let mut seen = std::collections::HashMap::new();
        for s in &self.a.ui.spots {
            if let Some((l, r)) = seen.insert(s.id, (s.layer, s.r))
                // (A link that goes on in the next line has two places.)
                && !(s.mouse_only && s.layer == l && s.r.y > r.y && s.r.y - r.y < r.h * 2.5)
                && self.twice.insert(s.id)
            {
                self.bad += 1;
                println!(
                    "FAIL line {}: two buttons with one name, layer {l} at {:.0} {:.0} and layer {} at {:.0} {:.0}",
                    self.line, r.x, r.y, s.layer, s.r.x, s.r.y
                );
            }
        }
        next
    }
    /// What you do goes to the big window, or to the small one that's being used.
    fn event(&mut self, e: Event) {
        match self.to {
            Some(w) => self.a.pane_event(w, e),
            None => self.a.event(e),
        }
    }
    fn seen(&self) -> Vec<(String, R)> {
        match self.to {
            Some(w) => self.a.pane_at(w).map_or(vec![], |i| self.a.panes[i].seen()),
            None => self.a.g.seen.borrow().clone(),
        }
    }
    fn wait(&mut self, secs: f64) {
        if self.live {
            self.pause += secs;
            return;
        }
        let end = self.t + secs;
        let mut n = 0;
        while self.t < end {
            self.frame(self.step);
            n += 1;
            if n % 30 == 0 {
                self.a.g.catch_up();
            }
        }
    }
    /// Until every picture is there and nothing glides any more.
    fn settle(&mut self) {
        if self.live {
            self.a.frame(self.t);
            return;
        }
        let start = Instant::now();
        let mut calm = 0;
        let mut n = 0;
        while calm < 3 && start.elapsed().as_secs() < 12 {
            let next = self.frame(self.step);
            if self.a.pics.waiting > 0 || self.a.bench.waiting() || self.a.media.busy() || self.a.film.as_ref().is_some_and(|f| f.busy()) {
                self.a.g.catch_up();
                std::thread::sleep(std::time::Duration::from_millis(3));
                calm = 0;
            } else if next < 0.02 {
                calm = 0;
            } else {
                calm += 1;
            }
            n += 1;
            if n % 30 == 0 {
                self.a.g.catch_up();
            }
            // Without a window no web page ever finishes loading, and a tile that's being moved sways until it's put down.
            if n > 40 && (self.a.home.moving.is_some() || self.a.top_view().is_some_and(|v| v.name() == "web")) {
                return;
            }
            if n > 1500 {
                self.bad += 1;
                println!(
                    "FAIL line {}: it never comes to rest in {} : {} moves (pictures {}, media {}, film {})",
                    self.line,
                    self.a.top_view().map_or("home", |v| v.name()),
                    if self.a.ui.moving && self.a.why.is_empty() { "something at the end" } else { self.a.why },
                    self.a.pics.waiting,
                    self.a.media.busy(),
                    self.a.film.as_ref().is_some_and(|f| f.busy())
                );
                // (Counted by the app in tests: which line of the code asked for another picture.)
                let mut l: Vec<_> = self.a.tally.iter().collect();
                l.sort_by_key(|x| std::cmp::Reverse(*x.1));
                println!("  {}", l.iter().take(3).map(|(w, n)| format!("{n} x {w}")).collect::<Vec<_>>().join(", "));
                break;
            }
        }
    }
    /// Where a text is on the screen. The last one drawn is on top.
    fn find(&self, text: &str) -> Option<(f32, f32)> {
        let seen = self.seen();
        seen.iter()
            .rev()
            .find(|s| s.0 == text)
            .or_else(|| seen.iter().rev().find(|s| s.0.to_lowercase().contains(&text.to_lowercase())))
            .map(|s| (s.1.cx(), s.1.cy()))
    }
    fn step(&mut self, l: &str) {
        let (cmd, rest) = l.split_once(' ').unwrap_or((l, ""));
        let rest = rest.trim();
        let nums: Vec<f32> = rest.split_whitespace().filter_map(|n| n.parse().ok()).collect();
        let place = |s: &Self| if nums.len() >= 2 { Some((nums[0], nums[1])) } else { s.find(rest) };
        match cmd {
            "size" => {
                (self.w, self.h) = (nums[0] as u32, nums[1] as u32);
                self.a.g.resize(self.w, self.h).unwrap();
                self.frame(0.016);
            }
            "time" => {
                pretend(moment(rest));
                self.a.now = now();
                self.a.renew();
                self.frame(0.016);
            }
            "key" => {
                for k in rest.split_whitespace() {
                    self.event(Event::Key(key_of(k)));
                    if self.live {
                        self.a.frame(self.t);
                    }
                    self.frame(0.016);
                    self.event(Event::Up);
                    self.wait(0.12);
                }
            }
            "text" => {
                for c in rest.replace("\\n", "\n").chars() {
                    if c == '\n' {
                        self.event(Event::Key(Press::of(Key::Enter)));
                    } else {
                        self.event(Event::Text(c.to_string()));
                    }
                    self.frame(0.016);
                }
            }
            // the pointer comes from a bit further away, so it takes over from the keys
            // the pointer leaves the small window
            "leave" => {
                self.event(Event::Leave);
                self.wait(0.05);
            }
            "hover" => match place(self) {
                Some((x, y)) => {
                    self.event(Event::Move(x + 30.0 * self.a.dpi, y + 3.0));
                    self.frame(0.016);
                    self.event(Event::Move(x, y));
                    self.wait(0.1);
                }
                None => {
                    self.bad += 1;
                    println!("FAIL line {}: there's no \"{rest}\" to go to", self.line);
                }
            },
            "click" | "menu" | "move" => match place(self) {
                Some((x, y)) if x < 0.0 || y < 0.0 || x >= self.a.g.w || y >= self.a.g.h => {
                    self.bad += 1;
                    println!("FAIL line {}: \"{rest}\" is outside the window, at {x:.0}, {y:.0}", self.line);
                }
                Some((x, y)) => {
                    self.event(Event::Move(x, y));
                    self.frame(0.016);
                    if cmd == "click" {
                        self.event(Event::Down(x, y));
                        self.frame(0.016);
                        self.event(Event::Release(x, y));
                    } else if cmd == "menu" {
                        self.event(Event::Menu(x, y));
                    }
                    self.wait(0.1);
                }
                None => {
                    self.bad += 1;
                    println!("FAIL line {}: there's no \"{rest}\" to click", self.line);
                }
            },
            "drag" => {
                self.event(Event::Move(nums[0], nums[1]));
                self.event(Event::Down(nums[0], nums[1]));
                self.frame(0.016);
                for i in 1..=12 {
                    let k = i as f32 / 12.0;
                    self.event(Event::Move(nums[0] + (nums[2] - nums[0]) * k, nums[1] + (nums[3] - nums[1]) * k));
                    self.frame(0.016);
                }
                self.event(Event::Release(nums[2], nums[3]));
                self.wait(0.1);
            }
            // the same in steps, to look at it in between: "grab x y", "pull x y" and "let go"
            "grab" => {
                self.a.event(Event::Move(nums[0], nums[1]));
                self.frame(0.016);
                self.a.event(Event::Down(nums[0], nums[1]));
                self.frame(0.016);
            }
            "pull" => {
                let (x, y) = self.a.ui.mouse();
                for i in 1..=12 {
                    let k = i as f32 / 12.0;
                    self.a.event(Event::Move(x + (nums[0] - x) * k, y + (nums[1] - y) * k));
                    self.frame(0.016);
                }
            }
            "let" => {
                self.wait(0.15);
                let (x, y) = self.a.ui.mouse();
                self.a.event(Event::Release(x, y));
                self.frame(0.016);
            }
            // presses, waits as long as you'd hold something to move it, and takes it along
            "hold" => {
                self.a.event(Event::Move(nums[0], nums[1]));
                self.frame(0.016);
                self.a.event(Event::Down(nums[0], nums[1]));
                self.wait(0.6);
                for i in 1..=20 {
                    let k = i as f32 / 20.0;
                    self.a.event(Event::Move(nums[0] + (nums[2] - nums[0]) * k, nums[1] + (nums[3] - nums[1]) * k));
                    self.wait(0.03);
                }
                self.wait(0.3);
                if !rest.ends_with("keep") {
                    self.a.event(Event::Release(nums[2], nums[3]));
                }
                self.wait(0.3);
            }
            // to the tile of a note, wherever it is
            // the sticks of a controller, until the next "push": left, right (to the side and down, both from -1 to 1) and which buttons are held
            "push" => {
                let n: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
                let at = |i: usize| n.get(i).copied().unwrap_or(0.0);
                let on = rest.split_whitespace().filter(|w| w.parse::<f32>().is_err()).map(pad_of).fold(0, |a, b| a | b);
                self.a.pad = self.a.pad.or(Some(crate::pad::Kind::PlayStation));
                self.a.ui.moving = true;
                crate::pad::keep_grip(crate::pad::Now { on, left: (at(0), at(1)), right: (at(2), at(3)) });
            }
            // the tile with this name in the list that's showing
            "on" => match self.a.home.items.iter().position(|i| i.id == rest) {
                Some(i) => {
                    self.a.select(i, true);
                    self.wait(0.1);
                }
                None => {
                    self.bad += 1;
                    println!("FAIL line {}: there's no {rest} here", self.line);
                }
            },
            "at" => {
                let i = rest.strip_prefix("tool:").and_then(|t| self.a.tool_item(t)).unwrap_or_else(|| self.a.note_item(rest));
                self.a.show_tab(&i.section);
                self.a.go_to(&i.section, rest);
                self.wait(0.1);
            }
            // So many seconds are left of the timer.
            "left" => {
                if let Some(r) = &mut self.a.timer {
                    r.left = rest.parse().unwrap_or(1.0);
                    r.worked = 1500.0;
                }
            }
            // The controller says how full its battery is.
            "battery" => {
                let mut w = rest.split_whitespace();
                let n = w.next().and_then(|x| x.parse().ok()).unwrap_or(50);
                self.a.pad_has(n, w.next().is_some());
            }
            // Something is copied in another program.
            // The games of the made-up Steam of the tests.
            "games" => {
                let games = things::steam_in(&self.a.data.join("media\\Steam"));
                self.a.found(things::Found { games, ..Default::default() });
            }
            "clip" => {
                self.a.os.clip = rest.into();
                self.a.just_copied();
            }
            // twice, quickly
            "double" => match place(self) {
                Some((x, y)) => {
                    self.a.event(Event::Move(x, y));
                    self.frame(0.016);
                    for _ in 0..2 {
                        self.a.event(Event::Down(x, y));
                        self.frame(0.016);
                        self.a.event(Event::Release(x, y));
                        self.frame(0.05);
                    }
                    self.wait(0.1);
                }
                None => {
                    self.bad += 1;
                    println!("FAIL line {}: there's no \"{rest}\" to click", self.line);
                }
            },
            // what's held down while the mouse works: "ctrl", "shift", "ctrl shift" or "none"
            "mods" => self.event(Event::Mods(rest.contains("ctrl"), rest.contains("shift"))),
            "wheel" => {
                self.event(Event::Wheel(0.0, nums[0]));
                self.wait(0.3);
            }
            "drop" => {
                let (x, y) = self.a.ui.mouse();
                self.a.event(Event::Drop(whole(rest), x, y));
                self.wait(0.1);
            }
            "answer" => self.a.os.answer = whole(rest),
            // from the press to the first picture of the page on the screen, and the slowest of the next ten
            "opening" => {
                self.a.g.catch_up();
                let s = Instant::now();
                self.a.open_tool(rest);
                self.frame(1.0 / 180.0);
                let first = s.elapsed().as_secs_f64() * 1000.0;
                let mut next: f64 = 0.0;
                for _ in 0..10 {
                    self.a.g.catch_up();
                    let s = Instant::now();
                    self.frame(1.0 / 180.0);
                    next = next.max(s.elapsed().as_secs_f64() * 1000.0);
                }
                println!("opening {rest}: {first:.1} ms, then {next:.1} ms");
            }
            // the way the real app opens it, with the painting done on the side; then time goes by until it's there
            "painted" => {
                self.a.testing = false;
                self.a.g.catch_up();
                #[cfg(feature = "measure")]
                let probe = std::env::var_os("BB_SAMPLE").map(|_| crate::sampler::Sampler::start());
                let at = Instant::now();
                self.a.open_tool(rest);
                let opened = at.elapsed().as_secs_f64() * 1000.0;
                self.frame(1.0 / 180.0);
                let first = at.elapsed().as_secs_f64() * 1000.0;
                let mut next = (0.0f64, 0);
                for i in 0..8 {
                    self.a.g.catch_up();
                    let at = Instant::now();
                    self.frame(1.0 / 180.0);
                    let t = at.elapsed().as_secs_f64() * 1000.0;
                    if t > next.0 {
                        next = (t, i + 2);
                    }
                }
                println!(
                    "painted {rest}: page after {first:.1} ms, then {:.1} ms (opening {opened:.1}, the slow one is number {})",
                    next.0, next.1
                );
                #[cfg(feature = "measure")]
                if let Some(p) = probe {
                    p.end();
                }
                for _ in 0..60 {
                    std::thread::sleep(std::time::Duration::from_millis(16));
                    self.frame(1.0 / 60.0);
                }
                self.a.testing = true;
            }
            "tool" => {
                self.a.open_tool(rest);
                self.wait(0.2);
            }
            // a game has just been closed, and you're back
            "play" => {
                self.a.open_film(rest);
                self.wait(0.5);
            }
            "game" => {
                let (what, title) = rest.split_once(' ').unwrap();
                self.a.game_rules(what == "starts", title);
                self.wait(0.2);
            }
            "rules" => {
                self.a.tend_rules();
                self.wait(0.2);
            }
            "closed" => {
                self.a.game_ended(rest);
                self.a.in_front = true;
                self.a.tend_whereami();
                self.wait(0.3);
            }
            // a file from this folder into the notes
            "copy" => {
                let (from, to) = rest.split_once(' ').unwrap();
                let p = self.a.v.full(to);
                fs::create_dir_all(p.parent().unwrap()).unwrap();
                fs::copy(from, p).unwrap();
                self.a.event(Event::Files);
            }
            "write" => {
                let i = rest.find(".md ").map_or_else(|| rest.find(' ').unwrap(), |i| i + 3);
                let (p, t) = (&rest[..i], &rest[i + 1..]);
                let p = self.a.v.full(p);
                if let Some(d) = Path::new(&p).parent() {
                    let _ = fs::create_dir_all(d);
                }
                fs::write(p, t.replace("\\n", "\n")).unwrap();
                self.a.event(Event::Files);
            }
            "photo" => {
                let (px, w, h) = photo(self.a.os.window);
                if w > 0 {
                    save(&px, w, h, rest);
                } else {
                    {
                        use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::*};
                        let h = self.a.os.window;
                        let (mut c, mut p) =
                            (RECT::default(), WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() });
                        unsafe {
                            let _ = GetClientRect(h, &mut c);
                            let _ = GetWindowPlacement(h, &mut p);
                            println!(
                                "no photo: {}x{}, visible {}, minimised {}, shown as {}, flags {}, normally {:?}",
                                c.right,
                                c.bottom,
                                IsWindowVisible(h).as_bool(),
                                IsIconic(h).as_bool(),
                                p.showCmd,
                                p.flags.0,
                                p.rcNormalPosition
                            );
                        }
                    }
                }
            }
            // Holds keys down, by their numbers, until "down" without any.
            "down" => self.a.os.held = nums.iter().map(|n| *n as i32).collect(),
            "turn" => self.event(Event::Turn(nums[0], nums[1])),
            "vk" => {
                for k in rest.split_whitespace() {
                    unsafe {
                        use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};
                        let n = WPARAM(k.parse().unwrap());
                        let _ = PostMessageW(Some(self.a.os.window), WM_KEYDOWN, n, LPARAM(1));
                        let _ = PostMessageW(Some(self.a.os.window), WM_KEYUP, n, LPARAM(1));
                    }
                    self.wait(0.12);
                }
            }
            "js" => {
                self.a.web.ask(rest);
                self.wait(0.3);
            }
            "mem" => {
                let own = crate::win::memory_now();
                let (asked, held, used) = crate::win::memory_asked();
                let rest = format!("{rest} (asked for {asked:.0} MB; heap {held:.0} MB, {used:.0} of it used)");
                if self.a.web_is_open() {
                    let (_, web, n) = memory();
                    println!("  memory: {own:.0} MB, and {web} MB for {n} parts of the web page  {rest}");
                } else {
                    println!("  memory: {own:.0} MB  {rest}, {}", self.a.pics.sums());
                }
            }
            #[cfg(debug_assertions)]
            "blocks" => blocks(rest),
            // a note that can't be changed, and a folder that's gone for a while
            "protect" | "unprotect" => {
                let p = self.a.v.full(rest);
                let mut m = fs::metadata(&p).unwrap().permissions();
                m.set_readonly(cmd == "protect");
                fs::set_permissions(&p, m).unwrap();
            }
            "unplug" => {
                let r = self.a.v.root.clone();
                fs::rename(&r, r.with_extension("away")).unwrap();
                self.a.event(Event::Files);
            }
            "plug" => {
                let r = self.a.v.root.clone();
                let _ = fs::remove_dir_all(&r);
                fs::rename(r.with_extension("away"), &r).unwrap();
                self.a.event(Event::Files);
            }
            // How much time goes by between two pictures: 0.1 is a computer that can hardly keep up.
            "step" => self.step = rest.parse().unwrap_or(1.0 / 60.0),
            "calm" => self.a.ui.calm = rest == "on",
            "fine" => self.a.ui.fine = rest == "on",
            // Only the first time, not when it has started itself again.
            "break" => {
                if !std::env::args().any(|a| a == "--after") {
                    panic!("This is only a test.")
                }
            }
            "lose" => {
                if !std::env::args().any(|a| a == "--after") {
                    self.a.asks.push("lose");
                }
            }
            "full" => self.a.asks.push("full"),
            "small" => self.a.asks.push("small"),
            "front" => self.a.front(rest == "on"),
            "layouts" => println!("  keyboards of this computer: {}", self.a.typing_yours()),
            // The keys of the keyboard on the screen.
            "keys" => {
                for c in rest.chars() {
                    self.a.typing_test(&c.to_string());
                    self.frame(0.05);
                }
            }
            // Puts a file of the test's own folder in the place of another one.
            "swap" => {
                if let Some((from, to)) = rest.split_once(" > ")
                    && let Err(e) = std::fs::rename(self.a.data.join(from), self.a.data.join(to))
                {
                    println!("{from}: {e}");
                    self.bad += 1;
                }
            }
            "rest" => {
                let _ = self.a.g.flush();
                self.a.g.rest();
            }
            // Whether a picture that's put together from two parts looks the same as one that's drawn in one go.
            "sheet" => {
                self.settle();
                let t = self.t;
                self.a.g.still = false;
                self.a.frame(t);
                let one = self.a.g.pixels().unwrap();
                self.a.g.still = true;
                self.a.frame(t);
                let two = self.a.g.pixels().unwrap();
                let good = self.a.g.sheet_good();
                self.a.drift(t);
                let three = self.a.g.pixels().unwrap();
                let far = |a: &[u8], b: &[u8]| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
                let (x, y) = (far(&one, &two), far(&one, &three));
                println!("  in two parts: {x} and {y} of 255 away{}", if good { "" } else { ", NOT kept" });
                if x > 3 || y > 3 || !good {
                    self.bad += 1;
                    println!("FAIL line {}: the sheet looks different", self.line);
                }
            }
            // How long the parts take that grow with the number of notes: the middle of several tries.
            "bench" => {
                let ms = |f: &mut dyn FnMut()| {
                    let mut l: Vec<f64> = (0..9)
                        .map(|_| {
                            let s = Instant::now();
                            f();
                            s.elapsed().as_secs_f64() * 1000.0
                        })
                        .collect();
                    l.sort_by(f64::total_cmp);
                    l[4]
                };
                let (root, sec, hist) = (self.a.v.root.clone(), self.a.v.sections.clone(), self.a.v.history.clone());
                let now_ = self.a.now;
                let some = self.a.v.notes.keys().find(|k| k.starts_with("Projects/")).cloned().unwrap_or_default();
                let file = self.a.v.full(&some);
                println!(
                    "bench: {} notes. read all {:.1} ms",
                    self.a.v.notes.len(),
                    ms(&mut || {
                        let _ = crate::vault::Vault::load(&root, sec.clone(), hist.clone());
                    })
                );
                println!(
                    "bench: look for changes {:.1} ms",
                    ms(&mut || {
                        self.a.v.refresh();
                    })
                );
                let mut n = 0;
                println!(
                    "bench: one note changed {:.1} ms",
                    ms(&mut || {
                        n += 1;
                        let t = fs::read_to_string(&file).unwrap_or_default();
                        let _ = fs::write(&file, format!("{} {}", t.trim_end(), n));
                        self.a.files_changed();
                    })
                );
                println!(
                    "bench: to-dos, exams and recent notes {:.1} ms, tiles {:.1} ms",
                    ms(&mut || self.a.think()),
                    ms(&mut || self.a.renew_home())
                );
                for q in ["f", "the", "harbour tower", "zzqqy", "bridgs"] {
                    println!(
                        "bench: search \"{q}\" {:.1} ms, {} found",
                        ms(&mut || {
                            let _ = self.a.v.search(q, now_);
                        }),
                        self.a.v.search(q, now_).len()
                    );
                }
                let mut l: Vec<f64> = (0..200)
                    .map(|_| {
                        self.t += 1.0 / 180.0;
                        let s = Instant::now();
                        self.a.frame(self.t);
                        s.elapsed().as_secs_f64() * 1e6
                    })
                    .collect();
                l.sort_by(f64::total_cmp);
                println!("bench: one picture takes the processor {:.0} microseconds", l[100]);
            }
            // how long it takes until every picture on the screen is there
            "loads" => {
                let t0 = Instant::now();
                let mut most = 0;
                let mut quiet = 0;
                let mut last = 0;
                while quiet < 40 && t0.elapsed().as_secs() < 30 {
                    self.frame(1.0 / 60.0);
                    self.a.g.catch_up();
                    most = most.max(self.a.pics.waiting);
                    if self.a.pics.waiting == 0 && !self.a.media.busy() {
                        quiet += 1;
                    } else {
                        quiet = 0;
                        last = t0.elapsed().as_millis();
                        std::thread::sleep(std::time::Duration::from_millis(1));
                    }
                }
                println!("  all pictures there after {last} ms ({most} at once)");
            }
            // What's new opens by itself, as after an update.
            "news" => self.a.tells_news = true,
            // Presses every button of the page these steps lead to.
            "every" => self.every(rest),
            // the same for each of the next pictures, such as while something opens
            "chip" => {
                self.a.g.catch_up();
                let l: Vec<String> = (0..nums.first().map_or(40, |n| *n as usize))
                    .map(|_| {
                        let t0 = Instant::now();
                        self.frame(1.0 / 60.0);
                        self.a.g.catch_up();
                        format!("{:.0}", t0.elapsed().as_secs_f64() * 1000.0)
                    })
                    .collect();
                println!("  ms for each picture: {}", l.join(" "));
            }
            // how long the chip itself needs for one picture
            "gpu" => {
                let _ = self.a.g.pixels();
                let n = nums.first().map_or(40, |n| *n as usize);
                let t0 = Instant::now();
                for _ in 0..n {
                    self.frame(1.0 / 60.0);
                }
                let drawn = t0.elapsed().as_secs_f64();
                let _ = self.a.g.pixels();
                println!(
                    "  chip: {:.1} ms a picture ({:.2} ms to ask for it)  {}",
                    t0.elapsed().as_secs_f64() * 1000.0 / n as f64,
                    drawn * 1000.0 / n as f64,
                    self.a.top_view().map_or("home", |v| v.name())
                );
            }
            // a website, here in the app
            "site" => {
                let t = std::rc::Rc::new(crate::things::own_thing(
                    &crate::store::Own { target: rest.to_string(), title: "Test".into(), kind: "site".into(), ..Default::default() },
                    now(),
                    &self.a.data,
                ));
                self.a.open_web(&t, None);
                self.wait(0.1);
            }
            "wait" => self.wait(nums[0] as f64),
            "settle" => self.settle(),
            // So many real seconds go by, for a film.
            "real" => {
                let t0 = std::time::Instant::now();
                let mut was = 0.0;
                while was < nums[0] as f64 {
                    std::thread::sleep(std::time::Duration::from_millis(8));
                    let n = t0.elapsed().as_secs_f64();
                    self.frame(n - was);
                    self.a.g.catch_up();
                    was = n;
                }
            }
            // pictures across the whole screen
            "picture" => {
                let l: Vec<String> = rest.split(" | ").map(|p| std::path::absolute(p).unwrap().to_string_lossy().into_owned()).collect();
                let p = l[0].clone();
                self.a.show_list(l, &p);
                self.wait(0.05);
            }
            // the mini window, and a picture on top
            "mini" => {
                self.a.switch_mini();
                self.to = self.a.pane_open(Which::Mini).then_some(Which::Mini);
                self.wait(0.05);
            }
            "keep" => {
                let l: Vec<String> = rest.split(" | ").map(|p| std::path::absolute(p).unwrap().to_string_lossy().into_owned()).collect();
                self.a.keep_on_top(l, 0);
                self.to = Some(Which::Keep);
                self.wait(0.05);
            }
            "pointer" => {
                self.a.os.pc.pointer = (nums[0] as i32, nums[1] as i32);
            }
            // takes a small window along, only in the real window: "hand down x y", "hand to x y" and "hand up", all from the corner of
            // the screen
            "hand" => {
                let w = self.to.unwrap_or(Which::Mini);
                let Some(i) = self.a.pane_at(w) else {
                    self.bad += 1;
                    return println!("FAIL line {}: that window isn't open", self.line);
                };
                if nums.len() >= 2 {
                    self.a.os.pc.pointer = (nums[0] as i32, nums[1] as i32);
                }
                let (at, p) = (self.a.panes[i].at, self.a.os.pc.pointer);
                let (x, y) = ((p.0 - at[0]) as f32, (p.1 - at[1]) as f32);
                let what = rest.split(' ').next().unwrap_or("");
                let e = match what {
                    "down" => Event::Down(x, y),
                    "up" => Event::Release(x, y),
                    _ => Event::Move(x, y),
                };
                crate::window::tell(crate::window::Got::Pane(w, e));
                self.wait(0.012);
            }
            // the quick bar, and which window is used from here on: quick, mini, keep, say or app
            "quick" => {
                self.a.quick_bar();
                self.to = self.a.pane_open(Which::Quick).then_some(Which::Quick);
                self.wait(0.05);
            }
            // the answer card: which page it asks instead of Google's, and what that says without a real window
            // A made-up folder of Firefox. Without it there's none.
            "firefox" => self.a.accounts.from = Some(rest.into()),
            "google-from" => {
                self.a.answers_from = Some(if rest.contains("://") {
                    rest.to_string()
                } else {
                    format!("{}?q=", crate::web::file_address(&std::path::absolute(rest).unwrap().to_string_lossy()))
                })
            }
            "google" => {
                let said = if rest.ends_with(".json") { std::fs::read_to_string(rest).unwrap() } else { rest.to_string() };
                match self.a.web.behind() {
                    Some(n) => self.a.answer_says(n, &said),
                    None => {
                        self.bad += 1;
                        println!("FAIL line {}: nothing was asked", self.line);
                    }
                }
                self.to = Some(Which::Answer);
                self.wait(0.05);
            }
            "in" => self.to = Which::called(rest),
            // what's on the pretend screen behind the small windows, and which program is in front
            "desk" => {
                let p = std::path::absolute(rest).unwrap();
                self.a.os.pc.desk = pixels(&Src::File(p, 0), 1920);
                if self.a.os.pc.desk.is_none() {
                    self.bad += 1;
                    println!("FAIL line {}: no picture {rest}", self.line);
                }
            }
            "shot" | "look" if self.to.is_some() => {
                match cmd {
                    "look" => {}
                    // Its time runs on, so it never quite rests.
                    _ if self.to == Some(Which::Answer) => self.wait(0.7),
                    _ => self.settle(),
                }
                let Some(i) = self.to.and_then(|w| self.a.pane_at(w)) else {
                    self.bad += 1;
                    return println!("FAIL line {}: that window isn't open", self.line);
                };
                let at = self.a.panes[i].at;
                let behind = self.a.os.see(at, at[2], at[3]);
                let p = self.a.panes[i].picture(behind).unwrap();
                save(&p.px, p.w, p.h, rest);
            }
            // a picture of this very moment, without waiting for things to come to rest
            "look" => {
                let px = self.a.g.pixels().unwrap();
                save(&px, self.w, self.h, rest);
            }
            "shot" => {
                self.settle();
                let px = self.a.g.pixels().unwrap();
                save(&px, self.w, self.h, rest);
            }
            "now" => {
                let px = self.a.g.pixels().unwrap();
                save(&px, self.w, self.h, rest);
            }
            // how long reading all fonts takes
            "fonts" => {
                let s = Instant::now();
                let n = crate::fonts::read().len();
                println!("  {n} fonts read in {:.0} ms", s.elapsed().as_secs_f64() * 1000.0);
            }
            "speed" => {
                let n = nums[0] as usize;
                // Whatever was drawn before is finished first, so it isn't counted.
                let _ = self.a.g.flush();
                let mut all: Vec<f64> = (0..n)
                    .map(|_| {
                        let s = Instant::now();
                        self.frame(1.0 / 180.0);
                        let _ = self.a.g.flush();
                        s.elapsed().as_secs_f64() * 1000.0
                    })
                    .collect();
                let first = all[0];
                let at = (1..n).max_by(|&i, &j| all[i].total_cmp(&all[j])).unwrap_or(0);
                println!("  first {first:.1} ms, then worst {:.1} ms at frame {at}", all[at]);
                all.sort_by(|a, b| a.total_cmp(b));
                println!("speed {rest}: middle {:.2} ms, worst {:.2} ms, {} frames", all[n / 2], all[n - 1], n);
            }
            #[cfg(feature = "measure")]
            "prims" => self.a.g.prims(),
            // What a picture costs in work, not in time: millions of cycles of this thread, and of the whole program.
            "cost" => {
                let n = nums[0] as usize;
                let _ = self.a.g.flush();
                let mut each: Vec<f64> = vec![];
                #[cfg(any(debug_assertions, feature = "measure"))]
                let probe = std::env::var_os("BB_SAMPLE").map(|_| crate::sampler::Sampler::start());
                let all = spent();
                for _ in 0..n {
                    // (The chip is done with the one before, so nobody waits for it in here.)
                    self.a.g.catch_up();
                    let was = my_cycles().1;
                    self.frame(1.0 / 180.0);
                    each.push((my_cycles().1 - was) as f64 / 1e6);
                }
                let all = (spent() - all) / 1e6 / n as f64;
                #[cfg(any(debug_assertions, feature = "measure"))]
                if let Some(p) = probe {
                    p.end();
                }
                let (first, most) = (each[0], each[1..].iter().copied().fold(0.0, f64::max));
                each.sort_by(f64::total_cmp);
                println!(
                    "cost {rest}: least {:.2}, middle {:.2}, first {first:.1}, most {most:.1}, whole program {all:.2}",
                    each[0],
                    each[n / 2]
                );
            }
            "press" => {
                let s = Instant::now();
                for k in rest.split_whitespace() {
                    self.a.event(Event::Key(key_of(k)));
                    self.frame(1.0 / 180.0);
                    let _ = self.a.g.flush();
                }
                println!("press {rest}: {:.2} ms", s.elapsed().as_secs_f64() * 1000.0);
            }
            "pad" => {
                for k in rest.split_whitespace() {
                    use crate::pad::*;
                    let b = pad_of(k);
                    self.a.pad = self.a.pad.or(Some(Kind::PlayStation));
                    self.a.event(Event::Key(press(b, false)));
                    self.frame(0.05);
                }
            }
            // another program plays something: title|artist|program|seconds|picture, or "off"
            "music" => {
                let p: Vec<&str> = rest.split('|').collect();
                if p[0] == "off" {
                    self.a.playing_fake(None);
                } else if let Some(t) = rest.strip_prefix("gone ") {
                    self.a.playing_said(crate::playing::Said::Gone(t.into(), "Firefox".into()));
                } else if let Some(t) = rest.strip_prefix("deaf ") {
                    self.a.playing_said(crate::playing::Said::Deaf(t.into()));
                } else {
                    let g = |i: usize| p.get(i).copied().unwrap_or("");
                    let art = fs::read(g(4)).ok().map(|b| crate::pics::Shot(crate::ui::id(&b), std::sync::Arc::new(b)));
                    let h = crate::playing::Heard {
                        app: g(2).into(),
                        id: format!("{}.exe", g(2)),
                        title: g(0).into(),
                        artist: g(1).into(),
                        album: String::new(),
                        art,
                        on: true,
                        back: true,
                        next: true,
                        secs: g(3).parse().unwrap_or(0.0),
                        at: 67.0,
                        since: Instant::now(),
                        whose: crate::playing::Whose::Other,
                        rate: 1.0,
                        seek: true,
                        level: None,
                        film: 0.0,
                    };
                    self.a.playing_fake(Some(h));
                }
            }
            // so many minutes go by, in steps of ten seconds
            "pass" => {
                let n = (nums[0] * 6.0) as usize;
                for i in 0..n {
                    pretend(now() + 10);
                    self.frame(10.0);
                    if i % 20 == 0 {
                        self.a.g.catch_up();
                    }
                }
            }
            "xbox" => self.a.pad = Some(crate::pad::Kind::Xbox),
            "fall" => {
                if let Err(e) = crate::window::drag(self.a.os.window, &rest.split('|').map(String::from).collect::<Vec<_>>()) {
                    self.bad += 1;
                    println!("FAIL line {}: drag: {e}", self.line);
                }
            }
            // "wild 3000 7": three thousand random things, always the same ones for the same second number.
            "wild" => {
                let data = self.a.data.clone();
                let mut size = (self.w, self.h);
                self.bad += crate::wild::go(self.a, &mut self.t, &mut size, &data, nums[0] as usize, *nums.get(1).unwrap_or(&1.0) as u32);
                (self.w, self.h) = size;
            }
            "over" => self.a.over = rest == "on",
            "dpi" => {
                self.a.dpi = nums[0];
                self.frame(0.016);
            }
            // How evenly things move: "track 1 Right 0.033" holds the right arrow for a second. The speed of a thing may only change a
            // little from one picture to the next.
            "track" => {
                let mut p = rest.split_whitespace();
                let secs: f64 = p.next().unwrap().parse().unwrap();
                let key = p.next().unwrap();
                let every: f64 = p.next().map_or(99.0, |n| n.parse().unwrap());
                let mut all: std::collections::HashMap<u64, Vec<[f32; 3]>> = Default::default();
                let step = 1.0 / 180.0;
                let n = ((secs + 0.7) / step) as usize;
                let mut due = 0.0;
                self.a.ui.every = step;
                for i in 0..n {
                    let t = i as f64 * step;
                    if t >= due && t < secs {
                        let mut k = key_of(key);
                        k.again = due > 0.0;
                        self.a.event(Event::Key(k));
                        due += every;
                    }
                    self.frame(step);
                    for s in &self.a.ui.spots {
                        let l = all.entry(s.id).or_default();
                        if l.len() == i {
                            l.push([s.r.cx(), s.r.cy(), s.r.w]);
                        }
                    }
                }
                let mut worst: Vec<(f32, f32, usize, u64)> = all
                    .iter()
                    .filter(|(_, l)| l.len() == n)
                    .map(|(id, l)| {
                        let v = |i: usize| -> [f32; 3] { std::array::from_fn(|k| l[i + 1][k] - l[i][k]) };
                        let top = (0..n - 1).map(|i| v(i).iter().fold(0.0f32, |a, b| a.max(b.abs()))).fold(0.0, f32::max);
                        let (jump, at) = (0..n - 2)
                            .map(|i| {
                                let (a, b) = (v(i), v(i + 1));
                                ((0..3).map(|k| (a[k] - b[k]).abs()).fold(0.0, f32::max), i)
                            })
                            .fold((0.0, 0), |a, b| if b.0 > a.0 { b } else { a });
                        (jump, top, at, *id)
                    })
                    .collect();
                worst.sort_by(|a, b| b.0.total_cmp(&a.0));
                println!("  track {rest}: {} things followed", worst.len());
                for w in worst.iter().take(3) {
                    println!(
                        "    speed changes by at most {:.2} px a picture (at {:.2} s), top speed {:.2} px a picture",
                        w.0,
                        w.2 as f64 * step,
                        w.1
                    );
                }
                if let Some(w) = worst.first() {
                    let l = &all[&w.3];
                    println!("    {}", l.iter().take(70).map(|p| format!("{:.1}", p[0])).collect::<Vec<_>>().join(" "));
                }
            }
            "roll" => {
                self.a.pad = Some(crate::pad::Kind::PlayStation);
                let y: f32 = rest.parse().unwrap();
                for _ in 0..20 {
                    self.a.event(Event::Wheel(0.0, y / 20.0));
                    self.frame(0.01);
                }
            }
            // a game or program was in front for so many minutes, so many days ago: used <what> <minutes> <days>
            "used" => {
                let l: Vec<&str> = rest.rsplitn(3, ' ').collect();
                if let [d, m, what] = l[..] {
                    let day = self.a.now.div_euclid(crate::base::DAY) - d.parse::<i64>().unwrap_or(0);
                    *self.a.s.used.days.entry(day).or_default().entry(what.into()).or_default() += m.parse::<u32>().unwrap_or(0) * 60;
                }
            }
            // Answers a card, right or wrong.
            "ask" => self.a.asks.push(Box::leak(rest.to_string().into_boxed_str())),
            // how closing it asks: "sure ask" or "sure plain", "sure yes" or "sure no"
            "sure" => match rest {
                "ask" | "plain" => self.a.s.close_ask = rest == "ask",
                _ => self.a.s.close_yes = rest == "yes",
            },
            "card" => {
                self.a.round_answer(rest == "right");
                self.wait(0.05);
            }
            // opens a page of the app by its name
            // the settings, on one of their pages
            "settings" => {
                self.a.open_settings_named(rest);
                self.wait(0.3);
            }
            "open" => {
                self.a.open_named(rest);
                self.wait(0.1);
            }
            // Begin on Home itself.
            "home" => {}
            // to a section, as if you clicked it at the top
            "tab" => {
                self.a.show_tab(rest);
                self.frame(0.016);
            }
            // begin to count how long pictures take, then: print pictures
            "count" => crate::pics::COUNT_TIME.store(true, std::sync::atomic::Ordering::Relaxed),
            "print" => match rest {
                "pictures" => {
                    let l = std::mem::take(&mut *crate::pics::TOOK.lock().unwrap());
                    let mut by: std::collections::BTreeMap<String, (u32, f32, f32)> = Default::default();
                    for (k, ms) in &l {
                        let e = by.entry(k.clone()).or_default();
                        *e = (e.0 + 1, e.1 + ms, e.2.max(*ms));
                    }
                    println!("  {} pictures, {:.0} ms of work in all; {}", l.len(), l.iter().map(|x| x.1).sum::<f32>(), self.a.pics.sums());
                    for (k, (n, all, most)) in by {
                        println!("    {k}: {n} x, {:.1} ms each, at most {most:.1}", all / n as f32);
                    }
                }
                "cross" => {
                    let c = &self.a.home.cross;
                    println!(
                        "  {}: {}",
                        self.a.cat(),
                        self.a
                            .home
                            .items
                            .iter()
                            .enumerate()
                            .map(|(i, x)| if i == self.a.home.at { format!("[{}]", x.title) } else { x.title.clone() })
                            .take(9)
                            .collect::<Vec<_>>()
                            .join(", ")
                    );
                    println!("  categories: {}", c.cats.join(", "));
                }
                "row" => println!("  {}", self.a.row_about()),
                "playing" => println!("  {}", self.a.playing.about()),
                "film" => println!("  {}", self.a.film.as_ref().map_or("no film".into(), |f| f.about())),
                "texts" => {
                    for (t, r) in self.seen().iter() {
                        println!("  {:>5.0} {:>5.0}  {t}", r.x, r.y);
                    }
                }
                "spots" => {
                    for s in &self.a.ui.spots {
                        println!(
                            "  row {} layer {} {:>6.0} {:>6.0} {:>5.0}x{:<5.0}{}{}{}",
                            s.row,
                            s.layer,
                            s.r.x,
                            s.r.y,
                            s.r.w,
                            s.r.h,
                            if s.id == self.a.ui.focus { " FOCUS" } else { "" },
                            if s.first { " first" } else { "" },
                            if s.mouse_only { " mouse" } else { "" }
                        );
                    }
                }
                "tiles" => {
                    for i in self.a.home.items.iter() {
                        println!(
                            "  {}{} [{}] {:?}",
                            if self.a.selected().is_some_and(|s| s.id == i.id) { "> " } else { "  " },
                            i.title,
                            i.label,
                            i.tasks
                        );
                    }
                }
                "sounds" => {
                    println!("  sounds: {}", self.a.audio.heard.join(", "));
                    self.a.audio.heard.clear();
                }
                "songs" => {
                    println!("  songs: {}", self.a.songs.log.join(", "));
                    self.a.songs.log.clear();
                }
                "own" => println!(
                    "  own sounds: {:?}",
                    crate::sounds::SOUNDS.iter().enumerate().filter(|x| !self.a.bench.plain(x.0)).map(|x| x.1.0).collect::<Vec<_>>()
                ),
                "clip" => println!("  copied: {}", self.a.os.clip),
                "notes" => {
                    for p in self.a.v.notes.keys() {
                        println!("  {p}");
                    }
                }
                "said" => {
                    println!("  said: {}", self.a.toasts.said.join(" | "));
                    self.a.toasts.said.clear();
                }
                "log" => {
                    println!("  log: {}  os: {}", self.a.log.join(", "), self.a.os.log.join(" | "));
                    self.a.log.clear();
                    self.a.os.log.clear();
                }
                "about" => {
                    let said = |a: &mut App| a.top_view().map(|v| v.state()).unwrap_or_default();
                    let t = match self.to {
                        Some(w) => self.a.in_pane(w, said).unwrap_or_default(),
                        None => said(&mut self.a),
                    };
                    println!("  {t}")
                }
                "web" => print!("{}", self.a.web.about()),
                "panes" => {
                    for p in &self.a.panes {
                        println!("  {}", p.about());
                    }
                }
                "views" => println!(
                    "  views: {}",
                    self.a.views.iter().map(|v| v.view.as_ref().map_or("?", |v| v.name())).collect::<Vec<_>>().join(" > ")
                ),
                "keys" => println!("  keys: {}", self.a.typing_said()),
                "floats" => println!("  floats: {}", self.a.floats_said()),
                p if p.starts_with("file ") => {
                    println!("--- {}\n{}\n---", &p[5..], fs::read_to_string(self.a.v.full(&p[5..])).unwrap_or("(isn't there)".into()))
                }
                _ => println!("  what is {rest}?"),
            },
            "expect" => {
                self.frame(0.016);
                let (not, what) = rest.strip_prefix("not ").map_or((false, rest), |r| (true, r));
                let (kind, v) = what.split_once(' ').unwrap_or((what, ""));
                let ok = match kind {
                    "pane" => Which::called(v).is_some_and(|w| self.a.pane_open(w)),
                    // what floats; "none": nothing does
                    "floats" => {
                        let said = self.a.floats_said();
                        let good = if v == "none" { said.is_empty() } else { said.contains(v) };
                        if !good {
                            println!("  floats: {said}");
                        }
                        good
                    }
                    // where the small window is that's being used: its left and its top, give or take a pixel
                    "at" => {
                        let at = self.to.and_then(|w| self.a.pane_at(w)).map(|i| self.a.panes[i].at).unwrap_or_default();
                        let good = v.split(' ').filter_map(|n| n.parse::<i32>().ok()).zip(at).all(|(n, x)| (n - x).abs() <= 1);
                        if !good {
                            println!("  at {at:?}");
                        }
                        good
                    }
                    // what the view on top says about itself
                    "about" => {
                        let said = |a: &mut App| a.top_view().map(|v| v.state()).unwrap_or_default();
                        let t = match self.to {
                            Some(w) => self.a.in_pane(w, said).unwrap_or_default(),
                            None => said(&mut self.a),
                        };
                        let good = t.contains(v);
                        if !good {
                            println!("  {t}");
                        }
                        good
                    }
                    "alarm" => self.a.s.alarms.iter().any(|a| format!("{} {} {}", a.title, a.secs, clock(a.at)).contains(v)),
                    "sound" => self.a.audio.heard.contains(&v),
                    // What the keyboard on the screen shows.
                    "keys" => {
                        let said = self.a.typing_said();
                        if v.is_empty() { said.is_empty() } else { said.contains(v) }
                    }
                    // What's on the board that's open.
                    "board" => {
                        let t = self.a.board_said();
                        let good = t.contains(v);
                        if !good {
                            println!("  {t}");
                        }
                        good
                    }
                    // how the decks stand, and how the round goes
                    "practise" => {
                        let t = self.a.practise_said();
                        let good = t.contains(v);
                        if !good {
                            println!("  {t}");
                        }
                        good
                    }
                    "round" => {
                        let t = self.a.round_said();
                        let good = t.contains(v);
                        if !good {
                            println!("  {t}");
                        }
                        good
                    }
                    // which scene is on
                    "scenes" => {
                        let t = self.a.scenes_said();
                        let good = t.contains(v);
                        if !good {
                            println!("  {t}");
                        }
                        good
                    }
                    // what the soundscape plays now
                    "scape" => {
                        let t = self.a.scape_said();
                        let good = t.contains(v);
                        if !good {
                            println!("  {t}");
                        }
                        good
                    }
                    // how a sound is made now: its name and a part of it, or "plain"
                    "recipe" => {
                        let (n, part) = v.split_once(' ').unwrap_or((v, "plain"));
                        crate::studio::bench::number(n).is_some_and(|i| {
                            let t = serde_json::to_string(&self.a.bench.recipe(i)).unwrap_or_default();
                            let good = if part == "plain" { self.a.bench.plain(i) } else { t.contains(part) };
                            if !good {
                                println!("  {n}: {t}");
                            }
                            good
                        })
                    }
                    "set" => self.a.bench.set == v,
                    // the fonts of titles, descriptions and buttons: "expect fonts Georgia,own,own"
                    "fonts" => {
                        let cuts = self.a.s.style.cuts;
                        let l: Vec<String> = (self.a.s.style.fonts().into_iter().zip(cuts))
                            .map(|(f, c)| {
                                let f = if f.is_empty() { "own".to_string() } else { f };
                                match c.said() {
                                    s if s.is_empty() => f,
                                    s => format!("{f} {s}"),
                                }
                            })
                            .collect();
                        let l = l.join(",");
                        if l != v {
                            println!("  fonts: {l}");
                        }
                        l == v
                    }
                    // what the window was asked for, like "quit"
                    "asked" => {
                        let had = self.a.asks.len();
                        self.a.asks.retain(|x| *x != v);
                        self.a.asks.len() < had
                    }
                    "clip" => self.a.os.clip.contains(v),
                    "icons" => {
                        let l: Vec<String> = self
                            .a
                            .things
                            .all()
                            .filter(|t| t.cover.is_none() && t.face.as_ref().is_some_and(|f| self.a.pics.failed(f, Size::Tile)))
                            .map(|t| t.title.clone())
                            .collect();
                        let n = self.a.things.all().filter(|t| t.face.as_ref().is_some_and(|f| self.a.pics.has(f, Size::Tile))).count();
                        println!("  icons: {n} there{}", if l.is_empty() { String::new() } else { format!(", none for {}", l.join(", ")) });
                        l.is_empty() && n > 0
                    }
                    "scene" => {
                        let s = self.a.stage_said();
                        if !s.contains(v) {
                            println!("  background: {}", s.chars().take(200).collect::<String>());
                        }
                        s.contains(v)
                    }
                    "said" => self.a.toasts.said.iter().any(|s| s.contains(v)),
                    "view" => self.a.top_view().map_or("home", |x| x.name()) == v,
                    "tile" => self.a.selected().is_some_and(|i| i.title == v),
                    "tab" => self.a.home.tab == v,
                    "cat" => self.a.home.tab == "Home" && self.a.cat() == v,
                    // where the category or the tile you're on is: "expect stands 640", give or take two pixels
                    "stands" => {
                        let x = self.a.stands();
                        let good = v.parse::<f32>().is_ok_and(|v| (v - x).abs() <= 2.0);
                        if !good {
                            println!("  stands at {x:.0}");
                        }
                        good
                    }
                    "film" => {
                        let l = self.a.film.as_ref().map_or("none".into(), |f| f.about());
                        if !l.contains(v) {
                            println!("  film: {l}");
                        }
                        l.contains(v)
                    }
                    "os" => self.a.os.log.iter().any(|s| s.contains(v)),
                    "playing" => {
                        let l = self.a.playing.about();
                        if l.contains(v) == not {
                            println!("  plays: {l}");
                        }
                        l.contains(v)
                    }
                    "focus" => {
                        let f = self.a.ui.spot(self.a.ui.focus).map(|s| s.r);
                        f.is_some_and(|f| self.a.g.seen.borrow().iter().any(|s| s.0.contains(v) && f.grow(2.0).has(s.1.cx(), s.1.cy())))
                    }
                    "file" => {
                        let (p, t) = v.split_once(" has ").unwrap_or((v, ""));
                        fs::read_to_string(self.a.v.full(p)).is_ok_and(|s| s.contains(&t.replace("\\n", "\n")))
                    }
                    _ => self.seen().iter().any(|s| s.0.contains(what)),
                };
                if ok == not {
                    self.bad += 1;
                    println!("FAIL line {}: expect {rest}", self.line);
                    if kind == "view" {
                        println!("     it's {}", self.a.top_view().map_or("home", |x| x.name()));
                    }
                    if kind == "sound" {
                        println!("     heard {}", self.a.audio.heard.join(", "));
                    }
                    if kind == "said" {
                        println!("     said {}", self.a.toasts.said.join(" | "));
                    }
                }
            }
            _ => {
                self.bad += 1;
                println!("FAIL line {}: what is \"{l}\"?", self.line);
            }
        }
        self.a.audio.flush(self.t);
    }
}
/// "2027-01-11 10:20", for tests.
fn moment(s: &str) -> i64 {
    let n: Vec<i64> = s.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    days_from(n[0], n[1], n[2]) * DAY + n.get(3).unwrap_or(&12) * 3600 + n.get(4).unwrap_or(&0) * 60
}
pub fn run(vault: &Path, data: &Path, w: u32, h: u32, steps: &str, look: bool) -> i32 {
    crate::later::at_once();
    // A test that begins with "time" also starts at that time.
    if let Some(l) = fs::read_to_string(steps).unwrap_or_default().lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#'))
        && let Some(t) = l.strip_prefix("time ")
    {
        pretend(moment(t));
    }
    unsafe {
        let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
    }
    crate::world::seed(7);
    // BB_CHIP=strong: on the faster chip, which leaves the one that shows the desktop alone. BB_CHIP=none: without any.
    let chip = std::env::var("BB_CHIP").unwrap_or_default();
    let strong = chip == "strong";
    // BB_CLOCK=12: as somebody with a 12-hour clock sees it.
    crate::base::TWELVE.store(std::env::var("BB_CLOCK").is_ok_and(|c| c == "12"), std::sync::atomic::Ordering::Relaxed);
    crate::gfx::NO_CHIP.store(chip == "none", std::sync::atomic::Ordering::Relaxed);
    let mut g = Gfx::new(Awake::wake(None, strong).unwrap()).unwrap();
    g.log = true;
    g.off_screen(w, h).unwrap();
    let mut s = Store::load(data);
    if vault.is_dir() {
        s.move_in(vault);
    }
    s.vault = vault.to_string_lossy().into();
    let v = Vault::load(vault, s.sections.clone(), data.join("history"));
    let mut audio = Audio::new(false);
    (audio.on, audio.volume) = (s.sound, s.volume);
    let mut a = App::new(g, v, s, audio, data, || {}, Os::default(), true);
    let mut r =
        Run { twice: Default::default(), a: &mut a, t: 0.0, w, h, bad: 0, line: 0, live: false, pause: 0.0, step: 1.0 / 60.0, to: None };
    if look {
        let s = Instant::now();
        let f = things::look();
        let ms = s.elapsed().as_millis();
        if ms > 1500 {
            println!("looking for games and programs took {ms} ms");
        }
        r.a.found(f);
    }
    r.a.renew_own();
    r.a.renew_home();
    // Most tests are about the rows of tiles, so they begin there.
    if !on_home(steps) {
        r.a.go_to(crate::cross::TODAY, "welcome");
    }
    r.frame(0.016);
    for (i, l) in fs::read_to_string(steps).unwrap().lines().enumerate() {
        let l = l.trim();
        r.line = i + 1;
        if !l.is_empty() && !l.starts_with('#') {
            let t0 = Instant::now();
            r.step(l);
            let s = t0.elapsed().as_secs_f32();
            if s > 2.5 && !l.starts_with("real") && !l.starts_with("wild") {
                println!("  line {}: \"{l}\" took {s:.1} s", i + 1);
            }
        }
    }
    r.a.s.save().unwrap();
    println!("{}", if r.bad == 0 { "all good".into() } else { format!("{} wrong", r.bad) });
    r.bad as i32
}
#[allow(unused_imports)]
use Size as _;

/// The same steps, but in the real window, while it runs. "until" waits for a text on the screen, "cpu" measures the seconds that follow.
#[derive(Default)]
pub struct Script {
    /// "sample 3": where the time goes.
    #[cfg(any(debug_assertions, feature = "measure"))]
    sampler: Option<crate::sampler::Sampler>,
    /// The same while keys are pressed.
    #[cfg(any(debug_assertions, feature = "measure"))]
    probe: Option<crate::sampler::Sampler>,
    /// "threads 5": what each thread does meanwhile.
    who: Option<std::collections::HashMap<u32, u64>>,
    lines: std::collections::VecDeque<(usize, String)>,
    next: f64,
    since: f64,
    bad: usize,
    on: bool,
    load: Option<(f64, f64, u64)>,
    ticks: f64,
    chip: Option<Chip>,
    /// What's measured goes on over several steps.
    holds: bool,
    to: Option<Which>,
}
impl Script {
    pub fn new(file: &str) -> Script {
        if file.is_empty() {
            return Script::default();
        }
        Script {
            lines: fs::read_to_string(file)
                .unwrap()
                .lines()
                .enumerate()
                .map(|(i, l)| (i + 1, l.trim().to_string()))
                .filter(|l| !l.1.is_empty() && !l.1.starts_with('#'))
                .collect(),
            on: true,
            ..Default::default()
        }
    }
    pub fn on(&self) -> bool {
        self.on
    }
    /// How long it has nothing to do, so the app sleeps as it does in real use. Only "until" has to look again and again.
    pub fn rests(&self, t: f64) -> f64 {
        if self.since > 0.0 { 0.004 } else { (self.next - t).within(0.001, 2.0) }
    }
    pub fn over(&self) -> bool {
        let o = self.lines.is_empty() && self.load.is_none();
        if o {
            println!("{}", if self.bad == 0 { "all good".into() } else { format!("{} wrong", self.bad) });
        }
        o
    }
    /// Does the next step when it's time. Returns whether it did something.
    pub fn step(&mut self, a: &mut App, t: f64) -> bool {
        if t < self.next {
            return false;
        }
        #[cfg(any(debug_assertions, feature = "measure"))]
        if let Some(s) = self.sampler.take() {
            s.end();
            self.next = a.t;
        }
        if self.holds && self.lines.front().is_some_and(|l| l.1 == "cpu-") {
            self.holds = false;
            self.lines.pop_front();
        }
        if !self.holds
            && let Some((start, used, frames)) = self.load.take()
        {
            println!(
                "  busy: {:.2} % of one core, {:.0} pictures a second",
                (spent() - used) / (unsafe { std::arch::x86_64::_rdtsc() } as f64 - self.ticks) * 100.0,
                (a.g.shown.get() - frames) as f64 / (t - start)
            );
            #[cfg(any(debug_assertions, feature = "measure"))]
            if let Some(s) = self.probe.take() {
                s.end();
            }
            #[cfg(feature = "measure")]
            ANSWERS.with_borrow_mut(|l| {
                l.sort_by(f32::total_cmp);
                if let Some(m) = l.get(l.len() / 2) {
                    println!("  from a press to its picture: {:.1} ms in the middle, {:.1} at worst, of {}", m, l[l.len() - 1], l.len());
                }
                l.clear();
            });
            #[cfg(feature = "measure")]
            READY.with_borrow_mut(|l| {
                l.sort_by(f32::total_cmp);
                if let Some(m) = l.get(l.len() / 2) {
                    println!("  ready on the chip: {:.1} ms in the middle, 99 % within {:.1}", m, l[l.len() * 99 / 100]);
                }
                l.clear();
            });
            if let Some(was) = self.who.take() {
                println!("    pictures: {}", a.tally.iter().map(|(k, n)| format!("{n} {k}")).collect::<Vec<_>>().join(", "));
                by_thread(&was, unsafe { std::arch::x86_64::_rdtsc() } as f64 - self.ticks);
            }
            if let Some(c) = &self.chip {
                println!("  chip: {:.2} % busy, {:.0} MB of its own memory", c.look(), a.g.chip_memory());
            }
        }
        while t >= self.next
            && let Some((n, l)) = self.lines.pop_front()
        {
            if let Some(what) = l.strip_prefix("until ") {
                let (not, what) = what.strip_prefix("not ").map_or((false, what), |r| (true, r));
                let there = match what {
                    "web" => a.web.shows(),
                    "found" => a.things.ready,
                    _ => match self.to {
                        Some(w) => a.pane_at(w).is_some_and(|i| a.panes[i].seen().iter().any(|s| s.0.contains(what))),
                        None => a.g.seen.borrow().iter().any(|s| s.0.contains(what)),
                    },
                };
                if self.since == 0.0 {
                    self.since = t;
                }
                if there == not {
                    if t - self.since < 20.0 {
                        self.lines.push_front((n, l));
                        return false;
                    }
                    self.bad += 1;
                    println!("FAIL line {n}: waited too long, {l}");
                } else {
                    println!("  {l}: after {:.0} ms", (t - self.since) * 1000.0);
                }
                self.since = 0.0;
                continue;
            }
            #[cfg(any(debug_assertions, feature = "measure"))]
            if let Some(s) = l.strip_prefix("sample ") {
                self.sampler = Some(crate::sampler::Sampler::start());
                self.next = t + s.parse::<f64>().unwrap();
                return false;
            }
            if let Some(s) = l.strip_prefix("threads ") {
                self.who = Some(thread_times().into_iter().map(|t| (t.0, t.1)).chain([my_cycles()]).collect());
                self.lines.push_front((n, format!("cpu {s}")));
                continue;
            }
            // "use Right Down": presses these keys like a person, three times over, and measures what it costs.
            if let Some(keys) = l.strip_prefix("use ") {
                #[cfg(any(debug_assertions, feature = "measure"))]
                if std::env::var_os("BB_SAMPLE").is_some() {
                    self.probe = Some(crate::sampler::Sampler::start());
                }
                self.lines.push_front((n, "cpu-".into()));
                for k in keys.split_whitespace().rev().cycle().take(keys.split_whitespace().count() * 3) {
                    self.lines.push_front((n, format!("tap {k}")));
                }
                self.lines.push_front((n, "cpu 0.02".into()));
                self.who = Some(thread_times().into_iter().map(|t| (t.0, t.1)).chain([my_cycles()]).collect());
                self.holds = true;
                continue;
            }
            // "point 400 300": the mouse goes there in small steps, the way Windows says it.
            #[cfg(feature = "measure")]
            if let Some(s) = l.strip_prefix("point ") {
                let to: Vec<f32> = s.split_whitespace().map(|n| n.parse().unwrap()).collect();
                let from = a.ui.mouse_once();
                for i in 1..=12 {
                    let k = i as f32 / 12.0;
                    let (x, y) = ((from.0 + (to[0] - from.0) * k) as i32, (from.1 + (to[1] - from.1) * k) as i32);
                    self.lines.push_front((n, format!("point_ {x} {y}")));
                }
                self.lines.make_contiguous()[..12].reverse();
                continue;
            }
            #[cfg(feature = "measure")]
            if let Some(s) = l.strip_prefix("point_ ") {
                let p: Vec<i32> = s.split_whitespace().map(|n| n.parse().unwrap()).collect();
                unsafe {
                    use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::PostMessageW};
                    let _ = PostMessageW(Some(a.os.window), crate::window::SWEEP, WPARAM(0), LPARAM((p[1] << 16 | p[0]) as isize));
                }
                self.next = t + 0.012;
                return false;
            }
            // "sweep 3": the mouse goes around in a small circle for three seconds, 250 times a second.
            if let Some(s) = l.strip_prefix("sweep ") {
                let many = (s.parse::<f64>().unwrap() * 250.0) as usize;
                let (x, y) = (a.g.w * 0.62, a.g.h * 0.5);
                let to = a.os.window.0 as isize;
                std::thread::spawn(move || {
                    for i in 0..many {
                        let w = i as f32 * 0.05;
                        let (x, y) = ((x + w.cos() * 30.0) as i32, (y + w.sin() * 30.0) as i32);
                        #[cfg(feature = "measure")]
                        unsafe {
                            use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::PostMessageW};
                            let _ = PostMessageW(Some(HWND(to as _)), crate::window::SWEEP, WPARAM(0), LPARAM((y << 16 | x) as isize));
                        }
                        let _ = (x, y, to);
                        std::thread::sleep(std::time::Duration::from_millis(4));
                    }
                });
                self.lines.push_front((n, format!("threads {s}")));
                continue;
            }
            if let Some(k) = l.strip_prefix("tap ") {
                #[cfg(feature = "measure")]
                TAPPED.with(|p| p.set(Some(Instant::now())));
                crate::window::tell(crate::window::Got::App(Event::Key(key_of(k))));
                crate::window::tell(crate::window::Got::App(Event::Up));
                self.next = t + 0.3;
                return false;
            }
            if let Some(what) = l.strip_prefix("now ") {
                println!("{what}:");
                continue;
            }
            if let Some(s) = l.strip_prefix("cpu ") {
                a.tally.clear();
                let chip = self.chip.get_or_insert_with(Chip::new);
                chip.look();
                self.load = Some((t, spent(), a.g.shown.get()));
                self.ticks = unsafe { std::arch::x86_64::_rdtsc() } as f64;
                self.next = t + s.parse::<f64>().unwrap();
                return false;
            }
            let (w, h) = (a.g.w as u32, a.g.h as u32);
            let mut r =
                Run { twice: Default::default(), a, t, w, h, bad: 0, line: n, live: true, pause: 0.0, step: 1.0 / 60.0, to: self.to };
            r.step(&l);
            self.to = r.to;
            self.bad += r.bad;
            self.next = t + r.pause.max(0.02);
            return true;
        }
        false
    }
}
#[cfg(feature = "measure")]
thread_local! {
    static TAPPED: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
    static ANSWERS: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(vec![]) };
}
/// A picture was handed to the screen: the first one after a press is the answer to it.
#[cfg(feature = "measure")]
pub fn shown() {
    if let Some(t) = TAPPED.with(|p| p.take()) {
        ANSWERS.with_borrow_mut(|l| l.push(t.elapsed().as_secs_f32() * 1000.0));
    }
}
#[cfg(feature = "measure")]
thread_local! { pub static READY: std::cell::RefCell<Vec<f32>> = const { std::cell::RefCell::new(vec![]) }; }
/// How busy this program kept the graphics chip since the last look, all its parts together, as the Task Manager counts it.
struct Chip {
    query: isize,
    count: isize,
}
#[repr(C)]
struct ChipItem {
    name: *const u16,
    status: u32,
    value: f64,
}
windows_core::link!("pdh.dll" "system" fn PdhOpenQueryW(source: *const u16, user: usize, query: *mut isize) -> u32);
windows_core::link!("pdh.dll" "system" fn PdhAddEnglishCounterW(query: isize, path: *const u16, user: usize, counter: *mut isize) -> u32);
windows_core::link!("pdh.dll" "system" fn PdhCollectQueryData(query: isize) -> u32);
windows_core::link!("pdh.dll" "system" fn PdhGetFormattedCounterArrayW(counter: isize, format: u32, size: *mut u32, n: *mut u32, to: *mut ChipItem) -> u32);
impl Chip {
    fn new() -> Chip {
        let path: Vec<u16> = format!("\\GPU Engine(pid_{}_*)\\Utilization Percentage\0", std::process::id()).encode_utf16().collect();
        let mut c = Chip { query: 0, count: 0 };
        unsafe {
            PdhOpenQueryW(std::ptr::null(), 0, &mut c.query);
            PdhAddEnglishCounterW(c.query, path.as_ptr(), 0, &mut c.count);
            PdhCollectQueryData(c.query);
        }
        c
    }
    fn look(&self) -> f64 {
        unsafe {
            PdhCollectQueryData(self.query);
            let (mut size, mut n) = (0u32, 0u32);
            PdhGetFormattedCounterArrayW(self.count, 0x200 | 0x8000, &mut size, &mut n, std::ptr::null_mut());
            let mut room = vec![0u64; size as usize / 8 + 1];
            if size == 0 || PdhGetFormattedCounterArrayW(self.count, 0x200 | 0x8000, &mut size, &mut n, room.as_mut_ptr() as _) != 0 {
                return 0.0;
            }
            std::slice::from_raw_parts(room.as_ptr() as *const ChipItem, n as usize).iter().filter(|i| i.status <= 1).map(|i| i.value).sum()
        }
    }
}
/// How long this program has kept a processor busy, in ticks of its clock. Windows' own count of seconds is too rough for short bits of work.
fn spent() -> f64 {
    use windows::Win32::System::Threading::GetCurrentProcess;
    windows_core::link!("kernel32.dll" "system" fn QueryProcessCycleTime(of: windows::Win32::Foundation::HANDLE, n: *mut u64) -> i32);
    let mut n = 0;
    unsafe {
        let _ = QueryProcessCycleTime(GetCurrentProcess(), &mut n);
    }
    n as f64
}
fn my_cycles() -> (u32, u64) {
    use windows::Win32::System::Threading::*;
    windows_core::link!("kernel32.dll" "system" fn QueryThreadCycleTime(of: windows::Win32::Foundation::HANDLE, n: *mut u64) -> i32);
    let mut n = 0;
    unsafe {
        let _ = QueryThreadCycleTime(GetCurrentThread(), &mut n);
        (GetCurrentThreadId(), n)
    }
}
/// Every thread of this program: its number, how long it was busy, and what it's called or which file it began in.
fn thread_times() -> Vec<(u32, u64, String)> {
    unsafe {
        use windows::Win32::{
            Foundation::*,
            System::{LibraryLoader::*, Threading::*},
        };
        windows_core::link!("kernel32.dll" "system" fn CreateToolhelp32Snapshot(what: u32, of: u32) -> HANDLE);
        windows_core::link!("kernel32.dll" "system" fn Thread32First(list: HANDLE, one: *mut [u32; 7]) -> i32);
        windows_core::link!("kernel32.dll" "system" fn Thread32Next(list: HANDLE, one: *mut [u32; 7]) -> i32);
        windows_core::link!("kernel32.dll" "system" fn QueryThreadCycleTime(of: HANDLE, n: *mut u64) -> i32);
        windows_core::link!("ntdll.dll" "system" fn NtQueryInformationThread(of: HANDLE, what: i32, to: *mut usize, size: u32, got: *mut u32) -> i32);
        let mut l = vec![];
        let list = CreateToolhelp32Snapshot(4, 0);
        let mut one = [28u32, 0, 0, 0, 0, 0, 0];
        let me = GetCurrentProcessId();
        let mut more = Thread32First(list, &mut one);
        while more != 0 {
            if one[3] == me
                && let Ok(h) = OpenThread(THREAD_QUERY_INFORMATION, false, one[2])
            {
                let mut n = 0;
                let _ = QueryThreadCycleTime(h, &mut n);
                let mut name = GetThreadDescription(h).ok().and_then(|p| p.to_string().ok()).unwrap_or_default();
                if name.is_empty() {
                    let mut at = 0usize;
                    let _ = NtQueryInformationThread(h, 9, &mut at, 8, std::ptr::null_mut());
                    let mut m = HMODULE::default();
                    let mut b = [0u16; 260];
                    if GetModuleHandleExW(
                        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                        windows::core::PCWSTR(at as _),
                        &mut m,
                    )
                    .is_ok()
                    {
                        let k = GetModuleFileNameW(Some(m), &mut b) as usize;
                        name = String::from_utf16_lossy(&b[..k]).rsplit('\\').next().unwrap_or("").to_lowercase();
                    }
                }
                l.push((one[2], n, name));
                let _ = CloseHandle(h);
            }
            more = Thread32Next(list, &mut one);
        }
        let _ = CloseHandle(list);
        l
    }
}
/// Who did the work since then, in percent of one core.
fn by_thread(was: &std::collections::HashMap<u32, u64>, ticks: f64) {
    let mut by: std::collections::BTreeMap<String, (usize, f64)> = Default::default();
    // (Making the list takes this thread a while itself.)
    let mine = my_cycles();
    for (id, n, name) in thread_times() {
        let n = if id == mine.0 { mine.1 } else { n };
        let e = by.entry(name).or_default();
        e.0 += 1;
        e.1 += (n - was.get(&id).copied().unwrap_or(0).min(n)) as f64 / ticks * 100.0;
    }
    let mut l: Vec<_> = by.into_iter().filter(|x| x.1.1 > 0.05).collect();
    l.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
    for (name, (n, share)) in l.iter().take(12) {
        println!("    {share:6.2} %  {name}{}", if *n > 1 { format!(" ({n} threads)") } else { String::new() });
    }
}
/// The largest pieces of memory, and how much of each is really in use.
#[cfg(debug_assertions)]
fn blocks(label: &str) {
    unsafe {
        use windows::Win32::System::{Memory::*, ProcessStatus::*, Threading::GetCurrentProcess};
        let mut l: std::collections::HashMap<usize, (usize, usize, usize, u32)> = Default::default();
        let mut at = 0usize;
        loop {
            let mut m = MEMORY_BASIC_INFORMATION::default();
            if VirtualQuery(Some(at as *const _), &mut m, size_of::<MEMORY_BASIC_INFORMATION>()) == 0 {
                break;
            }
            if m.State == MEM_COMMIT && m.Type == MEM_PRIVATE {
                let mut p: Vec<PSAPI_WORKING_SET_EX_INFORMATION> = (0..m.RegionSize / 4096)
                    .map(|i| PSAPI_WORKING_SET_EX_INFORMATION {
                        VirtualAddress: (m.BaseAddress as usize + i * 4096) as *mut _,
                        ..Default::default()
                    })
                    .collect();
                let _ = K32QueryWorkingSetEx(
                    GetCurrentProcess(),
                    p.as_mut_ptr() as *mut _,
                    (p.len() * size_of::<PSAPI_WORKING_SET_EX_INFORMATION>()) as u32,
                );
                let here = p.iter().filter(|p| p.VirtualAttributes.Flags & 1 == 1).count() * 4096;
                let e = l.entry(m.AllocationBase as usize).or_insert((0, 0, 0, m.AllocationProtect.0));
                e.0 += m.RegionSize;
                e.1 += here;
                e.2 += 1;
            }
            at = m.BaseAddress as usize + m.RegionSize;
        }
        let mb = |n: usize| n as f64 / 1048576.0;
        let mut v: Vec<_> = l.into_iter().collect();
        println!("  blocks {label}: {:.0} MB in use in {} blocks", mb(v.iter().map(|b| b.1.1).sum()), v.len());
        v.sort_by_key(|b| std::cmp::Reverse(b.1.1));
        for (a, (all, here, parts, kind)) in v.iter().take(14) {
            println!("    {a:x}: {:.1} of {:.1} MB in use, {parts} parts, kind {kind:x}", mb(*here), mb(*all));
        }
    }
}
/// Memory only this program uses, the same number as in the Task Manager, and that of the web page's own programs.
fn memory() -> (u64, u64, usize) {
    let me = std::process::id();
    let ask = "Get-CimInstance Win32_Process | ForEach-Object { \"$($_.ProcessId) $($_.ParentProcessId) $($_.Name)\" }; 'private'; \
               Get-CimInstance Win32_PerfRawData_PerfProc_Process | ForEach-Object { \"$($_.IDProcess) $($_.WorkingSetPrivate)\" }";
    let out = std::process::Command::new("powershell").args(["-NoProfile", "-Command", ask]).output();
    let out = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let (a, b) = out.split_once("private").unwrap_or(("", ""));
    let all: Vec<(u32, u32)> = a
        .lines()
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?)).filter(|_| p.next().is_some_and(|n| n.contains("msedgewebview2")))
        })
        .collect();
    let size: std::collections::HashMap<u32, u64> = b
        .lines()
        .filter_map(|l| {
            let (p, s) = l.trim().split_once(' ')?;
            Some((p.parse().ok()?, s.parse().ok()?))
        })
        .collect();
    let mut mine: Vec<u32> = all.iter().filter(|p| p.1 == me).map(|p| p.0).collect();
    let mut i = 0;
    while i < mine.len() {
        let p = mine[i];
        mine.extend(all.iter().filter(|x| x.1 == p).map(|x| x.0));
        i += 1;
    }
    let mb = |p: &u32| size.get(p).copied().unwrap_or(0) / 1048576;
    (mb(&me), mine.iter().map(mb).sum(), mine.len())
}
/// A picture of the whole window, also of a web page in it.
fn photo(h: windows::Win32::Foundation::HWND) -> (Vec<u8>, u32, u32) {
    unsafe {
        use windows::Win32::{Foundation::*, Graphics::Gdi::*, Storage::Xps::*, UI::WindowsAndMessaging::*};
        let mut c = RECT::default();
        let _ = GetClientRect(h, &mut c);
        let (w, k) = (c.right, c.bottom);
        let dc = GetDC(Some(h));
        let mem = CreateCompatibleDC(Some(dc));
        let b = CreateCompatibleBitmap(dc, w, k);
        let old = SelectObject(mem, b.into());
        let ok = PrintWindow(h, mem, PRINT_WINDOW_FLAGS(3)).as_bool();
        let mut i = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -k, biPlanes: 1, biBitCount: 32, ..Default::default() },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * k * 4) as usize];
        GetDIBits(mem, b, 0, k as u32, Some(px.as_mut_ptr() as _), &mut i, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(b.into());
        let _ = DeleteDC(mem);
        ReleaseDC(Some(h), dc);
        if ok { (px, w as u32, k as u32) } else { (vec![], 0, 0) }
    }
}

/// A test begins on Home itself if it says so.
pub fn on_home(steps: impl AsRef<std::path::Path>) -> bool {
    fs::read_to_string(steps).is_ok_and(|s| s.lines().any(|l| l.trim() == "home"))
}
