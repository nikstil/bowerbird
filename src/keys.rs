//! Every key and button, one device at a time. A controller gets a picture of itself.
use crate::{app::*, gfx::*, pad::Kind, pages::*, sounds::Sound, ui::*};

type Row = (&'static [&'static str], &'static str, &'static str);
/// Keys or what the mouse does, what it's called on a PlayStation controller, and what happens.
const KEYS: &[(&str, &[Row])] = &[
    (
        "Everywhere",
        &[
            (&["←", "→", "↑", "↓"], "D-pad", "Move"),
            (&["Enter"], "✕", "Open"),
            (&["Esc"], "○", "One step back"),
            (&["Q", "E"], "L1 R1", "Switch section"),
            (&["/"], "△", "Search"),
            (&["C"], "PS", "Control Centre"),
            (&["X"], "□", "Tick off"),
            (&["O"], "≡", "Options"),
            (&["Ctrl", "J"], "Create", "What you used last"),
            (&["Ctrl", "Q"], "L2", "Ring menu, on a controller with the right stick"),
            (&["Ctrl", "Shift", "H"], "", "To the menu and back"),
            (&["Ctrl", "Shift", "T"], "", "Reopen a closed page"),
            (&["Ctrl", "Z"], "", "Undo"),
            (&["F11"], "", "Full screen"),
            (&["?"], "", "These keys"),
        ],
    ),
    (
        "With the mouse",
        &[
            (&["Click"], "", "Open"),
            (&["Right-click"], "", "Options"),
            (&["Wheel"], "", "Through a list, or closer on a map"),
            (&["Pull"], "", "Scroll, or look around on a map"),
            (&["Hold", "Pull"], "", "Move a tile"),
            (&["Double-click"], "", "Add to a board or the day plan"),
            (&["Side button"], "", "One step back"),
        ],
    ),
    (
        "Straight to",
        &[
            (&["J"], "", "Study session"),
            (&["Ctrl", "G"], "", "Gemini, and back again"),
            (&["Ctrl", "D"], "", "Today's note"),
            (&["Ctrl", "P"], "", "Float what's open, and back"),
            (&["Ctrl", "Shift", "P"], "", "Close floating windows"),
            (&["Ctrl", "`"], "L3", "Into the floating windows, and back"),
            (&["Ctrl", "Shift", "L"], "", "Window layouts"),
            (&["L"], "", "Practise"),
            (&["F"], "", "Focus, the study timer"),
            (&["D"], "", "Day plan"),
            (&["K"], "", "Calendar"),
            (&["H"], "", "Timeline"),
            (&["G"], "", "Sky of notes"),
            (&["B"], "", "Boards"),
            (&["S"], "", "Scenes"),
            (&["W"], "", "Mini window"),
            (&["A"], "", "Open windows"),
            (&["Y"], "", "What you copied"),
            (&["I"], "", "Ambient, the large clock"),
        ],
    ),
    (
        "Do it now",
        &[
            (&["N"], "", "Quick note"),
            (&["T"], "", "Add a to-do"),
            (&["Ctrl", "Shift", "S"], "", "Snip a part of the screen"),
            (&["Ctrl", "T"], "", "Translate, while a snip is up. New page, in the Browser"),
            (&["Ctrl", "W"], "", "Close the Browser's page"),
            (&["Ctrl", "Tab"], "", "The Browser's next page"),
            (&["Ctrl", "Shift", "K"], "", "Keep selected words from a web page"),
            (&["F8"], "", "Say what to open"),
            (&["F9"], "", "Voice note: hold and talk"),
            (&["Ctrl", "Shift", "D"], "", "Sketch into a note"),
            (&["P"], "", "Pause what plays"),
            (&["V"], "", "Player"),
            (&["R"], "", "Soundscape on or off"),
            (&["M"], "", "Sounds on or off"),
            (&["U"], "", "Volume of each program"),
        ],
    ),
    (
        "On Home",
        &[
            (&["←", "→"], "D-pad", "Another category"),
            (&["↑", "↓"], "D-pad", "Through its list"),
            (&["1", "9"], "", "The first to the ninth in its list"),
            (&["Esc"], "○", "Back to the top"),
        ],
    ),
    ("In the browser", &[(&["Ctrl", "L"], "△", "Type an address")]),
    ("In the player", &[(&["Space"], "", "Pause and go on"), (&["←", "→"], "D-pad", "On the bar: 10 seconds back or on")]),
    (
        "In a note",
        &[
            (&["↑", "↓"], "Stick", "Read on"),
            (&["Space"], "R2", "A screen further"),
            (&["←", "→"], "D-pad", "From link to link"),
            (&["Q", "E"], "L1 R1", "From heading to heading"),
            (&["Ctrl", "E"], "", "Edit, and back to reading"),
            (&["Ctrl", "Shift", "W"], "", "Writing mode"),
            (&["Ctrl", "+"], "", "Larger text"),
            (&["Ctrl", "−"], "", "Smaller text"),
        ],
    ),
    (
        "On the map",
        &[
            (&["←", "→", "↑", "↓"], "D-pad", "From place to place"),
            (&["+", "−"], "L2 R2", "Zoom"),
            (&["P"], "", "Put something here"),
            (&["X"], "□", "Move a place"),
            (&["Delete"], "", "Take it off the map"),
        ],
    ),
    (
        "While you write",
        &[
            (&["[", "["], "", "Link to a note"),
            (&["Ctrl", "K"], "", "The same, for chosen words"),
            (&["Ctrl", "Enter"], "", "Make or tick a to-do"),
            (&["Tab"], "", "Further in"),
            (&["Alt", "↑", "↓"], "", "Move a line"),
            (&["Ctrl", "B"], "", "Bold"),
            (&["Ctrl", "I"], "", "Italic"),
            (&["Ctrl", "V"], "", "Paste, also a picture"),
            (&["Ctrl", "Shift", "V"], "", "Paste without odd spaces and signs"),
            (&["Ctrl", "Z"], "", "Undo"),
            (&["Ctrl", "Shift", "Z"], "", "Redo"),
        ],
    ),
    (
        "Pictures and videos",
        &[
            (&["←", "→"], "D-pad", "Next one, or further on"),
            (&["Space"], "✕", "Pause and go on"),
            (&["PgUp", "PgDn"], "L2 R2", "Another video"),
            (&["F"], "", "Full screen"),
            (&[",", "."], "", "One frame back or on"),
            (&["+", "−"], "", "Faster or slower"),
            (&["M"], "", "Sound of videos on or off"),
            (&["1", "8"], "", "Mirror, grey, squint and other tools"),
        ],
    ),
    (
        "Tools",
        &[
            (&["Space"], "", "Pause the timer"),
            (&["+", "−"], "", "5 minutes more or less"),
            (&["PgUp", "PgDn"], "L2 R2", "Another month or font"),
            (&["X"], "□", "Keep colours or a font"),
            (&["Ctrl", "C"], "", "Copy colours or a name"),
            (&["Ctrl", "V"], "", "Colours of a copied picture"),
            (&["Ctrl", "F"], "", "Find a font"),
        ],
    ),
    (
        "On a board",
        &[
            (&["Space"], "", "Hold it and pull to look around"),
            (&["+", "−"], "L2 R2", "Closer or further away"),
            (&["0"], "", "Everything at once"),
            (&["Tab"], "", "The next card beside this one"),
            (&["Ctrl", "D"], "", "Double it"),
            (&["Ctrl", "V"], "", "Paste pictures and words"),
            (&["Delete"], "", "Take it away"),
        ],
    ),
    (
        "In the day plan",
        &[
            (&["Shift", "↑", "↓"], "", "Earlier or later"),
            (&["Shift", "←", "→"], "", "Another day"),
            (&["+", "−"], "", "Longer or shorter"),
            (&["PgUp", "PgDn"], "L2 R2", "Another week"),
            (&["Delete"], "", "Take it out"),
        ],
    ),
    (
        "On the timeline",
        &[
            (&["←", "→"], "D-pad", "Through time"),
            (&["PgUp", "PgDn"], "L2 R2", "Zoom"),
            (&["Space"], "", "Let it run"),
            (&["Home", "End"], "", "The first or the last"),
        ],
    ),
    (
        "In the sky of notes",
        &[
            (&["←", "→", "↑", "↓"], "D-pad", "From note to note"),
            (&["+", "−"], "L2 R2", "Zoom"),
            (&["Q", "E"], "L1 R1", "World, Study, Projects or Days"),
            (&["Space"], "", "Read it here"),
            (&["X"], "□", "Only what's around it"),
            (&["/"], "△", "Find a note"),
            (&["T"], "", "Another look"),
            (&["L"], "", "Light some of them up"),
            (&["H"], "", "How it grew"),
            (&["W"], "", "The way to another note"),
            (&["P"], "", "Pick it, and more of them"),
            (&["Shift", "drag"], "", "Pick everything in a box"),
            (&["Ctrl", "1"], "", "Keep this view under a number"),
            (&["O"], "≡", "Everything else"),
            (&["Home"], "", "All of it"),
        ],
    ),
    (
        "Flying over your map",
        &[
            (&["W", "A", "S", "D"], "Left stick", "Move"),
            (&["Mouse"], "Right stick", "Look around, after a click"),
            (&["Q", "E"], "L2 R2", "Down and up"),
            (&["Shift"], "R1", "Faster"),
            (&["F"], "□", "Walk or fly"),
            (&["T"], "", "Another time of day"),
            (&["/"], "△", "Fly to a place"),
            (&["Enter"], "✕", "Open the place you look at"),
            (&["Home"], "", "Back to the start"),
        ],
    ),
    (
        "On the keyboard for the controller",
        &[
            (&[], "✕", "Write a letter"),
            (&[], "□", "Delete, also while you hold it"),
            (&[], "△", "Space, and twice for a full stop"),
            (&[], "R1", "Take the first word"),
            (&[], "L1", "One step back"),
            (&[], "L2", "Big letters, and twice to keep them"),
            (&[], "≡", "Signs and accents"),
            (&[], "R2", "Done"),
            (&[], "○", "Put it away"),
        ],
    ),
    (
        "In the quick bar",
        &[(&["Enter"], "", "Do it"), (&["Tab"], "", "Take it over into the line"), (&["Ctrl", "Enter"], "", "Search the web for it")],
    ),
    (
        "In the Sound studio",
        &[
            (&["Space"], "", "Play it"),
            (&["X"], "□", "As it was before"),
            (&["Q", "E"], "L1 R1", "Another page"),
            (&["+", "−"], "L2 R2", "Turn a dial"),
            (&["7"], "", "Type a number for a dial"),
            (&["Delete"], "", "Turn a dial back"),
            (&["Ctrl", "C"], "", "Copy a sound to another one"),
            (&["Ctrl", "Z"], "", "One step back"),
        ],
    ),
];

/// What you can press on a controller, in the words for a PlayStation one, and what it does nearly everywhere.
const PAD: [(&str, &str); 11] = [
    ("✚ Ⓛ", "Move"),
    ("✕", "Open"),
    ("○", "One step back"),
    ("□", "Tick off a to-do"),
    ("△", "Search"),
    ("≡", "Options"),
    ("L1 R1", "Another section"),
    ("L2 R2", "Further up or down, or closer on a map"),
    ("Ⓡ", "Scroll"),
    ("Create", "What you used last"),
    ("PS", "Control Centre"),
];
const DEVICES: [(&str, &str); 3] = [("Keyboard and mouse", "keyboard"), ("PlayStation", "gamepad-2"), ("Xbox", "gamepad")];

/// One part of the picture of a controller, on a sheet of 480 by 320.
#[derive(Clone, Copy)]
enum Part {
    /// The four ways of a D-pad.
    Cross(f32, f32),
    Stick(f32, f32),
    Button(f32, f32),
    /// Its middle, how wide and how high it is.
    Bar(f32, f32, f32, f32),
    /// A shoulder button: its shape on the left side, where its name stands there, and whether it's the one on the right.
    Shoulder(&'static str, (f32, f32), bool),
}
const PS_L2: &str = "M97 42C97 15 108 4 126 4C146 4 157 13 159 36L159 48L97 48Z";
const PS_L1: &str = "M83 58C85 37 98 27 122 26C148 25 167 31 173 46L173 64L83 64Z";
const XB_L2: &str = "M102 38C102 13 113 3 131 3C150 3 160 12 162 34L162 46L102 46Z";
const XB_L1: &str = "M86 62C90 37 106 26 134 25C164 24 186 32 193 44L193 62L86 62Z";
/// The same shape on the other side.
fn mirrored(d: &str) -> String {
    let mut out = String::new();
    let (mut n, mut across) = (String::new(), true);
    for c in d.chars().chain(['Z']) {
        if c.is_ascii_digit() || c == '.' {
            n.push(c);
            continue;
        }
        if !n.is_empty() {
            let v: f32 = n.parse().unwrap_or(0.0);
            out += &(if across { 480.0 - v } else { v }).to_string();
            across = !across;
            n.clear();
        }
        out.push(c);
    }
    out.pop();
    out
}
/// What it's called on the list, and where it is.
type Placed = (&'static str, Part);
const PLAYSTATION: [Placed; 16] = [
    ("L2", Part::Shoulder(PS_L2, (128.0, 15.5), false)),
    ("R2", Part::Shoulder(PS_L2, (128.0, 15.5), true)),
    ("L1", Part::Shoulder(PS_L1, (128.0, 35.0), false)),
    ("R1", Part::Shoulder(PS_L1, (128.0, 35.0), true)),
    ("PS", Part::Bar(240.0, 90.0, 112.0, 62.0)),
    ("Create", Part::Bar(168.0, 72.0, 10.0, 21.0)),
    ("≡", Part::Bar(312.0, 72.0, 10.0, 21.0)),
    ("✚", Part::Cross(122.0, 118.0)),
    ("△", Part::Button(358.0, 90.0)),
    ("○", Part::Button(386.0, 118.0)),
    ("✕", Part::Button(358.0, 146.0)),
    ("□", Part::Button(330.0, 118.0)),
    ("Ⓛ", Part::Stick(180.0, 174.0)),
    ("Ⓡ", Part::Stick(300.0, 174.0)),
    ("PS", Part::Button(240.0, 154.0)),
    ("", Part::Bar(240.0, 190.0, 18.0, 5.0)),
];
const XBOX: [Placed; 15] = [
    ("L2", Part::Shoulder(XB_L2, (132.0, 14.5), false)),
    ("R2", Part::Shoulder(XB_L2, (132.0, 14.5), true)),
    ("L1", Part::Shoulder(XB_L1, (138.0, 32.5), false)),
    ("R1", Part::Shoulder(XB_L1, (138.0, 32.5), true)),
    ("Ⓛ", Part::Stick(126.0, 110.0)),
    ("✚", Part::Cross(184.0, 172.0)),
    ("Ⓡ", Part::Stick(296.0, 172.0)),
    ("△", Part::Button(354.0, 82.0)),
    ("○", Part::Button(382.0, 110.0)),
    ("✕", Part::Button(354.0, 138.0)),
    ("□", Part::Button(326.0, 110.0)),
    ("PS", Part::Button(214.0, 110.0)),
    ("≡", Part::Button(266.0, 110.0)),
    ("", Part::Button(240.0, 78.0)),
    ("", Part::Bar(240.0, 136.0, 16.0, 7.0)),
];
/// Right halves of their outlines, from the middle of the top to the middle of the bottom. The left ones are the same.
const PLAYSTATION_HALF: &[[f32; 6]] = &[
    [260.0, 54.0, 280.0, 54.0, 300.0, 53.0],
    [314.0, 52.0, 320.0, 45.0, 336.0, 43.0],
    [366.0, 40.0, 392.0, 44.0, 406.0, 62.0],
    [428.0, 92.0, 446.0, 158.0, 454.0, 214.0],
    [461.0, 262.0, 454.0, 300.0, 428.0, 304.0],
    [402.0, 307.0, 390.0, 284.0, 374.0, 252.0],
    [364.0, 232.0, 350.0, 221.0, 328.0, 220.0],
    [300.0, 219.0, 270.0, 219.0, 240.0, 219.0],
];
const XBOX_HALF: &[[f32; 6]] = &[
    [262.0, 50.0, 284.0, 49.0, 300.0, 45.0],
    [332.0, 36.0, 368.0, 40.0, 390.0, 60.0],
    [416.0, 86.0, 438.0, 160.0, 448.0, 212.0],
    [456.0, 258.0, 444.0, 297.0, 420.0, 301.0],
    [396.0, 304.0, 382.0, 284.0, 364.0, 258.0],
    [350.0, 238.0, 338.0, 229.0, 316.0, 227.0],
    [290.0, 226.0, 264.0, 226.0, 240.0, 226.0],
];
/// Both halves as one line that closes.
fn outline(half: &[[f32; 6]], top: f32) -> String {
    let mut d = format!("M240 {top}");
    for c in half {
        d += &format!("C{} {} {} {} {} {}", c[0], c[1], c[2], c[3], c[4], c[5]);
    }
    // Back along the left side, mirrored.
    let begins: Vec<(f32, f32)> = std::iter::once((240.0, top)).chain(half.iter().map(|c| (c[4], c[5]))).collect();
    for (i, c) in half.iter().enumerate().rev() {
        let (x, y) = begins[i];
        d += &format!("C{} {} {} {} {} {}", 480.0 - c[2], c[3], 480.0 - c[0], c[1], 480.0 - x, y);
    }
    d + "Z"
}

fn pad_name(n: &'static str, kind: usize) -> &'static str {
    if kind != 2 {
        return n;
    }
    match n {
        "✕" => "A",
        "○" => "B",
        "□" => "X",
        "△" => "Y",
        "L1" => "LB",
        "R1" => "RB",
        "L2" => "LT",
        "R2" => "RT",
        "PS" => "⧉",
        "Create" => "RS",
        n => n,
    }
}
/// What the table calls a button, as the signs to draw for it. Of a D-pad, only the two ways that count light up.
fn signs(q: &Row) -> impl Iterator<Item = &'static str> {
    let ways = match q.0 {
        ["←", "→"] => "↔",
        ["↑", "↓"] => "↕",
        _ => "✚",
    };
    q.1.split(' ').map(move |n| match n {
        "D-pad" => ways,
        "Stick" => "Ⓛ",
        n => n,
    })
}

#[derive(Default)]
pub struct Keys {
    body: Body,
    /// The one you chose. Until then it's the one in your hands.
    picked: Option<usize>,
    /// What was pressed on the controller last, and when.
    pressed: (&'static str, f64),
    /// The device that was shown last.
    was: Option<usize>,
}
const DEVICE: u32 = 100;
impl Keys {
    fn device(&self, a: &App) -> usize {
        self.picked.unwrap_or(match a.pad {
            None => 0,
            Some(Kind::PlayStation) => 1,
            Some(Kind::Xbox) => 2,
        })
    }
    fn turn(&mut self, a: &mut App, to: usize) {
        if to != self.device(a) {
            a.sound(Sound::Select);
            self.body.scroll = Scroll::default();
        }
        self.picked = Some(to);
        a.ui.want = Some(id(("device", to)));
    }
    /// How wide a key or a button is.
    fn wide(a: &App, c: &str, size: f32) -> f32 {
        let high = size * 1.56;
        match c {
            "✚" | "↔" | "↕" | "Ⓛ" | "Ⓡ" => high,
            _ if c.chars().count() == 1 => high * 1.14,
            _ => a.g.wide(c, font(size).label()) + size * 1.1,
        }
    }
    /// The groups of a table, each in the column that's shortest so far. Returns how high it all is.
    fn groups(a: &mut App, y: f32, cols: usize, dev: usize) -> f32 {
        let (u, w, edge) = (a.u, a.g.w, a.edge());
        let size = a.m(13.0, 17.0);
        let (row, head, high) = (size * 2.15, size * 3.0, size * 1.56);
        let gap = 44.0 * u;
        let cw = (w - edge * 2.0 - gap * (cols - 1) as f32) / cols as f32;
        let mut ys = vec![0.0f32; cols];
        let t = font(size);
        let plus = |caps: &[&str], i: usize| {
            i > 0
                && !matches!(caps[0], "←" | "↑" | "Q" | "+" | "[" | "PgUp" | "Home" | "," | "1")
                && !(matches!(caps[0], "Alt" | "Shift") && i == 2)
        };
        let plus_w = a.g.wide("+", t) + 5.0 * u;
        let mut n = 0;
        for (title, rows) in KEYS {
            // On a controller, what's the same everywhere stands beside its picture.
            let rows: Vec<&Row> = rows.iter().filter(|q| if dev == 0 { !q.0.is_empty() } else { !q.1.is_empty() }).collect();
            if rows.is_empty() || dev > 0 && *title == "Everywhere" {
                continue;
            }
            let c = if n < cols { n } else { (0..cols).min_by(|x, y| ys[*x].total_cmp(&ys[*y])).unwrap() };
            n += 1;
            let x = edge + c as f32 * (cw + gap);
            let mut ky = y + ys[c];
            a.g.text(title, x, ky, font(size * 1.32).weight(600), cw, white(1.0));
            ky += head;
            // The keys take only the room they need, so the words after them fit.
            let caps =
                |q: &Row| -> Vec<&'static str> { if dev == 0 { q.0.to_vec() } else { signs(q).map(|n| pad_name(n, dev)).collect() } };
            let left = rows
                .iter()
                .map(|q| {
                    let l = caps(q);
                    l.iter()
                        .enumerate()
                        .map(|(i, c)| Self::wide(a, c, size) + 6.0 * u + if dev == 0 && plus(&l, i) { plus_w } else { 0.0 })
                        .sum::<f32>()
                })
                .fold(0.0, f32::max)
                + 8.0 * u;
            for q in rows.iter() {
                let l = caps(q);
                let cap_y = ky + (row - high) / 2.0;
                let mut kx = x;
                for (i, c) in l.iter().enumerate() {
                    let kw = Self::wide(a, c, size);
                    if dev == 0 && plus(&l, i) {
                        let p = a.g.words("+", t, 40.0);
                        a.g.say(&p, kx - 3.0 * u + 1.0, ky + (row - p.h) / 2.0, white(0.6));
                        kx += p.w + 5.0 * u;
                    }
                    a.draw_cap(c, r(kx, cap_y, kw, high), size);
                    kx += kw + 6.0 * u;
                }
                let words = a.g.words(q.2, t, cw - left - 8.0 * u);
                a.g.say(&words, x + left + 6.0 * u, ky + (row - words.h) / 2.0, QUIET);
                ky += row;
            }
            ys[c] += head + rows.len() as f32 * row + 30.0 * u;
        }
        ys.iter().cloned().fold(0.0, f32::max)
    }
    /// The controller, and beside it what its buttons do nearly everywhere. Returns how high it is.
    fn controller(&mut self, a: &mut App, y: f32, dev: usize) -> f32 {
        let (u, w, edge) = (a.u, a.g.w, a.edge());
        let room = w - edge * 2.0;
        let size = a.m(13.5, 18.0);
        let (row, high) = (size * 2.12, size * 1.56);
        let beside = room > 900.0 * a.dpi.max(u);
        let list_h = row * PAD.len() as f32;
        let (pic, lx, ly, lw) = if beside {
            let pw = room * 0.5;
            (r(edge, y, pw, list_h), edge + pw + 40.0 * u, y, room - pw - 40.0 * u)
        } else {
            let ph = (room * 0.62).min(330.0 * a.px());
            (r(edge, y, room, ph), edge, y + ph + 24.0 * u, room)
        };
        // What's under the pointer lights up on both sides, and so does what you press.
        let row_of = |n: &str| PAD.iter().position(|p| p.0.split(' ').any(|s| s == n));
        let mut lit: Option<usize> = (0..PAD.len()).find(|i| a.ui.hot(id(("pad row", *i))));
        let parts: &[Placed] = if dev == 1 { &PLAYSTATION } else { &XBOX };
        for (i, (n, _)) in parts.iter().enumerate() {
            if a.ui.hot(id(("pad part", i))) {
                lit = row_of(n);
            }
        }
        let fresh = !self.pressed.0.is_empty() && a.t - self.pressed.1 < 0.45;
        if fresh {
            a.ui.wake_at(self.pressed.1 + 0.46);
        }
        let pressed = self.pressed.0;
        let on = |n: &str| !n.is_empty() && (fresh && pressed == n || lit.is_some_and(|l| PAD[l].0.split(' ').any(|s| s == n)));
        // The picture
        let s = (pic.w / 480.0).min(pic.h / 320.0);
        let (ox, oy) = (pic.cx() - 240.0 * s, pic.cy() - 160.0 * s);
        let mut shoulders = true;
        for pass in 0..2 {
            for (i, (n, p)) in parts.iter().enumerate() {
                // The shoulder buttons are behind the body.
                if (i < 4) != shoulders {
                    continue;
                }
                let k = a.ui.ease(id(("pad part lit", i)), on(n) as u8 as f32, 0.14);
                let (fill, line) = (mix(white(0.1), accent(0.96), k), mix(white(0.5), white(0.0), k));
                let ink = mix(white(0.92), on_accent(), k);
                let name = pad_name(n, dev);
                let lw = (1.5 * s).max(1.0);
                let spot = match *p {
                    Part::Bar(x, y, bw, bh) => {
                        let b = r(ox + (x - bw / 2.0) * s, oy + (y - bh / 2.0) * s, bw * s, bh * s);
                        let rad = (bh.min(bw) * 0.36).min(9.0) * s;
                        a.g.block(b, rad, fill);
                        a.g.frame(b, rad, lw, line);
                        b
                    }
                    Part::Shoulder(d, (x, y), other) => {
                        // Each shape is kept under a name of its own.
                        const NAMES: [[&str; 4]; 2] = [["ps l2", "ps r2", "ps l1", "ps r1"], ["xb l2", "xb r2", "xb l1", "xb r1"]];
                        let key = NAMES[dev - 1][i];
                        let d = if other { mirrored(d) } else { d.to_string() };
                        a.g.figure(key, &d, ox, oy, s, Some(BODY), None);
                        a.g.figure(key, &d, ox, oy, s, Some(fill), Some((1.5, line)));
                        let x = ox + if other { 480.0 - x } else { x } * s;
                        let half = 40.0 * s;
                        let q = a.g.words(name, font((11.0 * s).max(9.0)).label().weight(600).centre(), half * 2.0);
                        a.g.say(&q, x - half, oy + y * s - q.h / 2.0, ink);
                        let high = if i < 2 { 22.0 } else { 16.0 } * s;
                        r(x - half * 0.8, oy + y * s - high / 2.0, half * 1.6, high)
                    }
                    Part::Cross(x, y) => {
                        let (x, y, l, t) = (ox + x * s, oy + y * s, 27.0 * s, 9.4 * s);
                        a.g.figure("cross", CROSS, x - l, y - l, l / 27.0, Some(fill), Some((lw / (l / 27.0), line)));
                        for (dx, dy) in [(0.0, -1.0), (1.0, 0.0), (0.0, 1.0), (-1.0, 0.0)] {
                            let (px, py) = (x + dx * l * 0.68, y + dy * l * 0.68);
                            let z = t * 0.36;
                            a.g.line(px - dx * z * 0.5 - dy * z, py - dy * z * 0.5 - dx * z, px + dx * z * 0.5, py + dy * z * 0.5, lw, ink);
                            a.g.line(px - dx * z * 0.5 + dy * z, py - dy * z * 0.5 + dx * z, px + dx * z * 0.5, py + dy * z * 0.5, lw, ink);
                        }
                        r(x - l, y - l, l * 2.0, l * 2.0)
                    }
                    Part::Stick(x, y) => {
                        let (x, y, d) = (ox + x * s, oy + y * s, 25.0 * s);
                        a.g.dot(x, y, d, night(0.5));
                        a.g.ring(x, y, d, lw, white(0.34));
                        a.g.dot(x, y, d * 0.72, fill);
                        a.g.ring(x, y, d * 0.72, lw, line);
                        a.g.ring(x, y, d * 0.5, lw * 0.8, mix(white(0.22), white(0.0), k));
                        let letter = if name == "Ⓛ" { "L" } else { "R" };
                        let q = a.g.words(letter, font((11.0 * s).max(9.0)).label().weight(600).centre(), d * 2.0);
                        a.g.say(&q, x - d, y - q.h / 2.0, ink);
                        r(x - d, y - d, d * 2.0, d * 2.0)
                    }
                    Part::Button(x, y) => {
                        let small = matches!(*n, "PS" | "≡" | "");
                        let (x, y, d) = (ox + x * s, oy + y * s, if small { 8.5 } else { 12.5 } * s);
                        a.g.dot(x, y, d, fill);
                        a.g.ring(x, y, d, lw, line);
                        match name {
                            "✕" | "○" | "□" | "△" => a.draw_shape(name, x, y, d * 0.46, lw * 1.1, ink),
                            "" => {}
                            "PS" => {}
                            _ => {
                                let f = if small { 8.5 } else { 11.5 } * s;
                                let q = a.g.words(name, font(f.max(8.0)).label().weight(600).centre(), d * 2.0);
                                a.g.say(&q, x - d, y - q.h / 2.0, ink);
                            }
                        }
                        r(x - d, y - d, d * 2.0, d * 2.0)
                    }
                };
                if !n.is_empty() {
                    a.ui.put(&a.g, id(("pad part", i)), spot, Act::None).mouse_only = true;
                }
            }
            if pass == 0 {
                shoulders = false;
                let (name, d) =
                    if dev == 1 { ("pad playstation", outline(PLAYSTATION_HALF, 54.0)) } else { ("pad xbox", outline(XBOX_HALF, 50.0)) };
                a.g.figure(name, &d, ox, oy, s, Some(BODY), None);
                a.g.figure(name, &d, ox, oy, s, Some(white(0.07)), Some((1.7, white(0.62))));
            }
        }
        // What they do
        let t = font(size);
        let caps: Vec<Vec<&'static str>> = PAD.iter().map(|p| p.0.split(' ').map(|n| pad_name(n, dev)).collect()).collect();
        let left = caps.iter().map(|l| l.iter().map(|c| Self::wide(a, c, size) + 6.0 * u).sum::<f32>()).fold(0.0, f32::max) + 14.0 * u;
        for (i, (names, does)) in PAD.iter().enumerate() {
            let b = r(lx - 14.0 * u, ly + row * i as f32, lw + 14.0 * u, row);
            let key = id(("pad row", i));
            a.ui.put(&a.g, key, b, Act::None).mouse_only = true;
            let here = lit == Some(i) || fresh && names.split(' ').any(|s| s == self.pressed.0);
            let k = a.ui.ease(key ^ 3, here as u8 as f32, 0.14);
            a.g.block(b, 10.0 * u, white(0.1 * k));
            let mut kx = lx;
            for c in &caps[i] {
                let kw = Self::wide(a, c, size);
                a.draw_cap(c, r(kx, b.cy() - high / 2.0, kw, high), size);
                kx += kw + 6.0 * u;
            }
            let q = a.g.words(does, t, lw - left);
            a.g.say(&q, lx + left, b.cy() - q.h / 2.0, white(0.78 + 0.22 * k));
        }
        ly + list_h - y
    }
}
/// What a controller is made of, before the light on it.
const BODY: Colour = rgba(28, 30, 38, 1.0);
/// A plus with round corners, 54 wide.
const CROSS: &str = "M21 0h12a3 3 0 0 1 3 3v15h15a3 3 0 0 1 3 3v12a3 3 0 0 1-3 3h-15v15a3 3 0 0 1-3 3h-12a3 3 0 0 1-3-3v-15h-15a3 3 0 0 1-3-3v-12a3 3 0 0 1 3-3h15v-15a3 3 0 0 1 3-3z";

impl View for Keys {
    fn name(&self) -> &'static str {
        "keys"
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Left, ""), (Cap::Right, "Another device"), (Cap::Back, "Back")]
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let dev = self.device(a);
        // You took another device: what's selected goes along.
        if let Some(was) = self.was.replace(dev)
            && was != dev
            && a.ui.focus == id(("device", was))
        {
            a.ui.want = Some(id(("device", dev)));
        }
        let title = "Every key and button";
        let mut y = a.page_head(title, "", vec![]);
        // Which device, at the top right, or below the title when there's no room beside it.
        let names: Vec<&str> = DEVICES.iter().map(|d| d.0).collect();
        let size = a.m(13.5, 17.0);
        let cw = a.choices_width(&names) + (size * 1.1 + 7.0 * a.px()) * names.len() as f32;
        let tw = a.g.wide(title, font(a.m(26.0, 44.0)).bold().apart(-0.01));
        let list: Vec<Choice> =
            DEVICES.iter().enumerate().map(|(i, d)| (Some(d.1), d.0.to_string(), i == dev, Act::Tell(DEVICE + i as u32))).collect();
        let (top, high) = (a.top_y() + a.m(34.0, 44.0) + 30.0 * u, a.m(38.0, 56.0));
        if edge + a.m(38.0, 56.0) + 24.0 * u + tw + 40.0 * u + cw < w - edge {
            a.choices("device", w - edge - cw, top + (high - a.m(32.0, 40.0)) / 2.0, cw + 2.0, &list);
        } else {
            a.ui.row = 3;
            y += a.choices("device", edge, y, w - edge * 2.0, &list) + 18.0 * u;
        }
        a.ui.fallback = id(("device", dev));
        a.ui.row = 5;
        let cols = if w > 1150.0 * a.dpi {
            3
        } else if w > 760.0 * a.dpi {
            2
        } else {
            1
        };
        self.body.follow(a, h - y);
        self.body.begin(a, y);
        let mut cy = y + 10.0 * u - self.body.scroll.at;
        let from = cy;
        if dev > 0 {
            cy += self.controller(a, cy, dev) + 40.0 * u;
        }
        cy += Self::groups(a, cy, cols, dev);
        if dev == 2 {
            let t = font(a.m(12.5, 16.0)).lines(3).height(1.4);
            cy += a.g.text("Most other controllers work like this one.", edge, cy, t, w - edge * 2.0, QUIET).1;
        }
        self.body.scroll.step(&mut a.ui, cy - from + 100.0 * u - (h - y));
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn state(&self) -> String {
        format!("picked {:?}, pressed {:?}", self.picked, self.pressed.0)
    }
    fn press(&mut self, a: &mut App, n: u32) {
        self.turn(a, (n - DEVICE) as usize);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.pad {
            let on = match p.key {
                Key::Left | Key::Right | Key::Up | Key::Down => "✚",
                Key::Enter => "✕",
                Key::Esc => "○",
                Key::PageUp => "L2",
                Key::PageDown => "R2",
                Key::Char('x') => "□",
                Key::Char('/') => "△",
                Key::Char('q') => "L1",
                Key::Char('e') => "R1",
                Key::Char('j') => "Create",
                Key::Char('o') => "≡",
                Key::Char('c') => "PS",
                _ => "",
            };
            self.pressed = (on, a.t);
        }
        match p.key {
            Key::Char('q' | 'e') if p.plain() && !p.again => {
                let n = DEVICES.len();
                let to = (self.device(a) + if p.key == Key::Char('q') { n - 1 } else { 1 }) % n;
                self.turn(a, to);
                true
            }
            Key::Down | Key::PageDown => {
                self.body.scroll.by(if p.key == Key::Down { 110.0 } else { 500.0 } * a.u);
                true
            }
            Key::Up | Key::PageUp if self.body.scroll.to > 0.0 => {
                self.body.scroll.by(if p.key == Key::Up { -110.0 } else { -500.0 } * a.u);
                true
            }
            Key::Char('?') | Key::F(1) => {
                a.back();
                true
            }
            _ => false,
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 110.0 * a.u);
    }
}

impl App {
    pub fn open_keys(&mut self) {
        if self.top_view().is_some_and(|v| v.name() == "keys") {
            return;
        }
        self.open(Keys::default());
    }
}
