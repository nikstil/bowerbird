//! Three spinning cards with an idea for your world, and the Inbox sorted one thought at a time.
use crate::{app::*, base::*, boxes::*, change::*, gfx::*, pages::*, pics::*, sounds::Sound, ui::*, vault::*, world};
use std::rc::Rc;

/* ---------- Three cards ---------- */

const CARDS: [(&str, &str, &str); 3] = [
    ("A place", "map-pin", "landscape"),
    ("Something strange about it", "sparkles", "halo"),
    ("A person with a problem", "user-round", "crest"),
];
/// A card that spins past a few ideas and stops at the last one.
struct Reel {
    list: Vec<String>,
    start: f64,
    secs: f32,
    rang: bool,
}
pub struct Sparks {
    reels: Vec<Reel>,
    missing: Vec<(String, usize)>,
    begun: bool,
}
impl Sparks {
    fn spin(&mut self, a: &mut App, which: usize, secs: f32) {
        let mut list: Vec<String> = self.reels.get(which).and_then(|r| r.list.last().cloned()).into_iter().collect();
        for _ in 0..9 {
            let mut t = world::spark(&a.v, which);
            for _ in 0..6 {
                if list.last() != Some(&t) {
                    break;
                }
                t = world::spark(&a.v, which);
            }
            list.push(t);
        }
        let r = Reel { list, start: a.t, secs, rang: false };
        if which < self.reels.len() {
            self.reels[which] = r;
        } else {
            self.reels.push(r);
        }
    }
    fn spin_all(&mut self, a: &mut App) {
        for i in 0..3 {
            self.spin(a, i, 0.85 + 0.38 * i as f32);
        }
    }
    fn names(&mut self, a: &App) {
        self.missing = a.missing_names();
        self.missing.truncate(24);
    }
}
impl View for Sparks {
    fn name(&self) -> &'static str {
        "sparks"
    }
    fn changed(&mut self, a: &mut App) {
        self.names(a);
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let on = (0..3).any(|i| id(("spark", i as usize)) == a.ui.focus);
        vec![(Cap::Open, if on { "Spin only this one" } else { "Open" }), (Cap::Back, "Back")]
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.spin_all(a);
            self.names(a);
            a.ui.want = Some(id("spark spin"));
        }
        let (w, h, u, edge) = (a.g.w, a.g.h, a.u, a.edge());
        let mut y = a.page_head("An idea for your world", "", vec![]) + 14.0 * u;
        a.ui.fallback = id("spark spin");
        let gap = 28.0 * u;
        let cw = ((w - edge * 2.0 - gap * 2.0) / 3.0).min(480.0 * u);
        let ch = (h * 0.38).within(200.0 * u, 360.0 * u);
        let x0 = (w - cw * 3.0 - gap * 2.0) / 2.0;
        let calm = a.ui.calm;
        a.ui.row = 3;
        for (i, (kicker, icon, art)) in CARDS.iter().enumerate() {
            let b = r(x0 + i as f32 * (cw + gap), y, cw, ch);
            let key = id(("spark", i));
            a.ui.put(&a.g, key, b, Act::Tell(i as u32));
            let hot = a.ui.hot(key) || a.ui.lit(key);
            let z = a.ui.ease(
                key ^ 3,
                if a.ui.pressed(key) {
                    0.985
                } else if hot {
                    1.015
                } else {
                    1.0
                },
                0.16,
            );
            let b = b.zoomed(z);
            let rad = 22.0 * u;
            a.g.shadow(b.moved(0.0, 10.0 * u), 34.0 * u, 0.5);
            let reel = &self.reels[i];
            let last = reel.list.last().cloned().unwrap_or_default();
            let (k, n) = (if calm { 1.0 } else { ((a.t - reel.start) as f32 / reel.secs).within(0.0, 1.0) }, reel.list.len());
            a.art(&Src::Paint(art, last.clone(), None), Size::Card, b, rad, (0.5, 0.5));
            a.g.blend(b, rad, (0.0, b.bottom()), (0.0, b.y), &[(0.0, night(0.8)), (0.55, night(0.36)), (1.0, night(0.3))]);
            a.g.blend(b, rad, (b.x, 0.0), (b.right(), 0.0), &[(0.0, night(0.58)), (0.55, night(0.34)), (1.0, night(0.0))]);
            let pad = a.m(16.0, 28.0);
            let s = a.m(17.0, 24.0);
            a.g.icon(icon, b.x + pad, b.y + pad, s, 2.0, white(0.95));
            a.g.text(
                kicker,
                b.x + pad + s + 11.0 * u,
                b.y + pad + s / 2.0 - a.m(13.0, 17.0) * 0.68,
                font(a.m(13.0, 17.0)),
                cw - pad * 2.0 - s,
                QUIET,
            );
            // The ideas run past like the drum of a slot machine.
            let top = b.y + pad + s + 16.0 * u;
            let area = r(b.x + pad, top, b.w - pad * 2.0, b.bottom() - pad * 0.8 - top);
            let size = if i == 0 { a.m(24.0, 40.0) } else { a.m(17.0, 26.0) };
            let t = font(size).weight(600).height(1.26).lines(6);
            let at = glide(k) * (n - 1) as f32;
            if k < 1.0 {
                a.ui.moving = true;
            }
            if k < 1.0 {
                a.g.soft_clip(area, [0.0, area.h * 0.25, 0.0, area.h * 0.25]);
            }
            let first = at.floor() as usize;
            for j in first..=(first + 1).min(n - 1) {
                let off = j as f32 - at;
                if off.abs() >= 1.0 {
                    continue;
                }
                let words = a.g.words(&self.reels[i].list[j], t, area.w);
                a.g.say(&words, area.x, area.y + (area.h - words.h) / 2.0 + off * area.h, white(1.0));
            }
            if k < 1.0 {
                a.g.unsoft();
            }
            if k >= 0.72 && !self.reels[i].rang {
                self.reels[i].rang = true;
                a.sound(Sound::Tick);
                a.audio.flush(a.t);
            }
            a.ring(key, b, rad);
        }
        y += ch + 34.0 * u;
        a.ui.row = 4;
        let bw = |a: &App, t: &str| a.g.wide(t, font(a.m(14.0, 21.0)).label().weight(600)) + a.m(14.0, 21.0) * 1.52 + 56.0 * u;
        let (one, two) = (bw(a, "Spin again"), bw(a, "Keep these"));
        let x = (w - one - two - 16.0 * u) / 2.0;
        let p = a.pill(id("spark spin"), (x, y), "Spin again", Some("dices"), one, true, Act::Tell(10));
        a.pill(id("spark keep"), (p.right() + 16.0 * u, y), "Keep these", Some("plus"), two, false, Act::Tell(11));
        y = p.bottom() + 40.0 * u;
        if !self.missing.is_empty() && y < h - 110.0 * u {
            a.ui.row = 5;
            let wide = (cw * 3.0 + gap * 2.0).min(w - edge * 2.0);
            let x = (w - wide) / 2.0;
            y += a.g.text("Mentioned, but not written yet", x, y, font(a.m(15.0, 21.0)).weight(600), wide, white(1.0)).1 + 12.0 * u;
            let list: Vec<Choice> = self
                .missing
                .iter()
                .map(|(n, _)| {
                    let t = n.clone();
                    (Some("plus"), n.clone(), false, act(move |a: &mut App| a.choose_kind(Some(&t))))
                })
                .collect();
            let fits = a.how_many(&list, wide, if h - y > 190.0 * u { 2 } else { 1 });
            a.choices("missing name", x, y, wide, &list[..fits]);
        }
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            0..3 => self.spin(a, n as usize, 0.9),
            10 => self.spin_all(a),
            _ => {
                let t: Vec<String> = self.reels.iter().map(|r| r.list.last().cloned().unwrap_or_default()).collect();
                a.keep_spark(&t[0], &t[1], &t[2]);
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.key == Key::Space && !p.ctrl && !p.again {
            a.sound(Sound::Select);
            self.spin_all(a);
            return true;
        }
        false
    }
}

/* ---------- The Inbox, one thought at a time ---------- */

/// One thing in the Inbox: a line of its list, with the lines that belong to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Thought {
    pub line: usize,
    pub raw: String,
    pub text: String,
}
pub fn thoughts(text: &str, body: usize) -> Vec<Thought> {
    let l: Vec<&str> = text.split('\n').map(|x| x.trim_end_matches('\r')).collect();
    let mut out = vec![];
    let mut i = body;
    while i < l.len() {
        let bullet = |s: &str| s.starts_with("- ") || s.starts_with("* ") || s.starts_with("+ ");
        if !bullet(l[i]) {
            i += 1;
            continue;
        }
        let from = i;
        i += 1;
        while i < l.len() && !l[i].trim().is_empty() && l[i].starts_with([' ', '\t']) {
            i += 1;
        }
        let mut first = l[from][2..].trim_start();
        if let Some(t) = first.strip_prefix("[ ] ") {
            first = t;
        } else if first.starts_with('[') && first.chars().nth(2) == Some(']') {
            continue;
        } // ticked off already
        let mut t = first.trim().to_string();
        for x in &l[from + 1..i] {
            t.push('\n');
            t.push_str(x.trim());
        }
        if !t.is_empty() {
            out.push(Thought { line: from, raw: l[from..i].join("\n"), text: t });
        }
    }
    out
}
const INBOX: &str = "Inbox.md";
pub struct Sorter {
    list: Vec<Thought>,
    at: usize,
    begun: bool,
    came: f64,
    gone: Option<(String, f64, (f32, f32))>,
    done: usize,
}
const WAYS: [(&str, &str); 5] =
    [("list-plus", "To-do"), ("file-text", "Into a note"), ("file-plus", "New note"), ("arrow-right", "Keep"), ("trash-2", "Delete")];
impl Sorter {
    fn fill(&mut self, a: &App) {
        self.list = a.v.note(INBOX).map_or(vec![], |n| thoughts(&n.text, n.body));
    }
    fn left(&self) -> usize {
        self.list.len().saturating_sub(self.at)
    }
    fn fly(&mut self, a: &App, to: (f32, f32)) {
        if let Some(t) = self.list.get(self.at) {
            self.gone = Some((t.text.clone(), a.t, to));
            self.came = a.t;
        }
    }
    fn draw_thought(a: &mut App, text: &str, b: R, note: &str) {
        let u = a.u;
        a.g.shadow(b.moved(0.0, 12.0 * u), 40.0 * u, 0.5);
        a.g.blend(
            b,
            24.0 * u,
            (b.x, b.y),
            (b.x + b.w * 0.6, b.bottom()),
            &[(0.0, rgba(56, 72, 99, 1.0)), (0.5, rgba(36, 47, 67, 1.0)), (1.0, rgba(23, 31, 46, 1.0))],
        );
        a.g.frame(b.grow(-0.5 * u), 24.0 * u, u.max(1.0), white(0.1));
        let pad = a.m(20.0, 40.0);
        let size = a.m(18.0, if text.chars().count() > 260 { 24.0 } else { 30.0 });
        if !note.is_empty() {
            a.g.text(note, b.x + pad, b.y + pad * 0.7, font(a.m(12.5, 16.0)), b.w - pad * 2.0, QUIET);
        }
        let t =
            a.g.words(text, font(size).height(1.36).lines(((b.h - pad * 2.2) / (size * 1.36)).floor().max(1.0) as u32), b.w - pad * 2.0);
        a.g.say(&t, b.x + pad, (b.cy() - t.h / 2.0).max(b.y + pad * 1.2), white(1.0));
    }
}
impl View for Sorter {
    fn name(&self) -> &'static str {
        "sorter"
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn changed(&mut self, a: &mut App) {
        let was = self.list.len();
        self.fill(a);
        if self.list.len() < was {
            self.done += was - self.list.len();
        } else {
            self.done = self.done.saturating_sub(self.list.len() - was);
            self.came = a.t;
        }
        self.at = self.at.min(self.list.len());
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        if self.left() == 0 {
            return vec![(Cap::Back, "Back")];
        }
        vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Choose"), (Cap::Open, "Do it"), (Cap::Back, "Back")]
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.fill(a);
            self.came = a.t - 9.0;
        }
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        if a.top_view_is_drawn() {
            a.after_new = None;
        }
        let left = self.left();
        let count = if left == 0 { String::new() } else { format!("{left} left") };
        let top = a.page_head("Sort your Inbox", &count, vec![]);
        let wide = (960.0 * u).max(560.0 * a.dpi).min(w - 48.0 * a.dpi);
        let bh = a.m(38.0, 56.0);
        let high = (h - top - bh - 170.0 * u).within(150.0 * u, 420.0 * u);
        let b = r((w - wide) / 2.0, top + 24.0 * u, wide, high);
        a.ui.row = 3;
        if left == 0 && self.gone.as_ref().is_none_or(|g| a.t - g.1 > 0.3) {
            let (title, line) = if self.at > 0 {
                (format!("{} kept for later.", amount(self.at, "thought")), "They're still in your Inbox.")
            } else if self.done > 0 {
                ("Your Inbox is empty.".to_string(), "All sorted.")
            } else {
                ("Nothing to sort.".to_string(), "Quick notes and to-dos without a place end up here. Press N to save one.")
            };
            let d = a.m(64.0, 96.0);
            let y = b.cy() - d;
            a.g.dot(w / 2.0, y, d / 2.0, white(0.12));
            let s = d * 0.44;
            a.g.icon(if self.at > 0 { "inbox" } else { "check" }, w / 2.0 - s / 2.0, y - s / 2.0, s, 2.4, white(1.0));
            let y = y + d / 2.0 + 26.0 * u;
            let t = a.g.text(&title, 0.0, y, font(a.m(22.0, 34.0)).bold().centre(), w, white(1.0));
            let t2 = a.g.text(line, w * 0.15, y + t.1 + 6.0 * u, font(a.m(14.0, 20.0)).lines(2).centre(), w * 0.7, QUIET);
            let bw = a.g.wide("Back", font(a.m(14.0, 21.0)).label().weight(600)) + 90.0 * u;
            a.pill(id("sorted back"), ((w - bw) / 2.0, y + t.1 + t2.1 + 34.0 * u), "Back", None, bw, true, act(|a| a.back()));
            a.ui.fallback = id("sorted back");
            if a.ui.focus == 0 || a.ui.spot(a.ui.focus).is_none_or(|s| s.r.y < top) {
                a.ui.want = Some(id("sorted back"));
            }
        } else {
            // The next one waits behind this one.
            let come = glide(a.ui.since(self.came, 0.0, 0.34));
            if left > 1 {
                let c = b.zoomed(0.94).moved(0.0, -26.0 * u);
                a.g.save();
                a.g.fade(0.5 * come);
                a.g.glass(c, 24.0 * u, GLASS, 0.14);
                a.g.restore();
            }
            if let Some(t) = self.list.get(self.at) {
                let n = self.at + 1;
                let note = format!("{n} of {}", self.list.len());
                a.g.save();
                let z = 0.94 + 0.06 * come;
                a.g.shift(0.0, -26.0 * u * (1.0 - come));
                a.g.zoom(b.cx(), b.cy(), z);
                a.g.fade(0.5 + 0.5 * come);
                Self::draw_thought(a, &t.text, b, &note);
                a.g.restore();
            }
            let t = font(a.m(14.0, 21.0)).label().weight(600);
            let gap = 12.0 * u;
            let sizes: Vec<f32> = WAYS.iter().map(|w| a.g.wide(w.1, t) + t.size * 1.52 + 50.0 * u).collect();
            let mut x = (w - sizes.iter().sum::<f32>() - gap * 4.0) / 2.0;
            let y = b.bottom() + 34.0 * u;
            a.ui.row = 4;
            if left > 0 {
                for (i, (icon, label)) in WAYS.iter().enumerate() {
                    let p = a.pill(id(("sort", i)), (x, y), label, Some(icon), sizes[i], i == 0, Act::Tell(i as u32));
                    x = p.right() + gap;
                }
                a.ui.fallback = id(("sort", 0usize));
            }
        }
        if let Some((text, start, (dx, dy))) = self.gone.clone() {
            let k = a.ui.since(start, 0.0, 0.3);
            if k >= 1.0 {
                self.gone = None;
            } else {
                a.g.save();
                a.g.fade(1.0 - k);
                a.g.shift(dx * 220.0 * u * ease_in(k), dy * 160.0 * u * ease_in(k));
                a.g.zoom(b.cx(), b.cy(), 1.0 - 0.08 * k);
                Self::draw_thought(a, &text, b, "");
                a.g.restore();
            }
        }
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let Some(t) = self.list.get(self.at).cloned() else { return };
        match n {
            0 => a.sort_todo(&t),
            1 => {
                let list: Vec<String> = a.facts.recent.iter().filter(|p| *p != INBOX).cloned().collect();
                a.note_box("Where does it go?", list, None, move |a, p| a.sort_into(&t, p));
            }
            2 => a.sort_new(&t),
            3 => {
                self.fly(a, (-1.0, 0.0));
                self.at += 1;
                if self.left() == 0 {
                    a.sound(Sound::Saved);
                }
            }
            _ => {
                self.fly(a, (0.0, 1.0));
                self.gone_now(a, &t);
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.key == Key::Delete && !p.again && self.left() > 0 {
            self.press(a, 4);
            return true;
        }
        false
    }
}
impl Sorter {
    fn gone_now(&mut self, a: &mut App, t: &Thought) {
        if a.take_out(t, "The thought is back in your Inbox.") {
            a.sound(Sound::Untick);
            a.toasts.with("undo-2", "Deleted. Ctrl+Z brings it back.", act(|a| a.undo()));
            self.changed(a);
        }
    }
}

impl App {
    pub fn open_sparks(&mut self) {
        self.open(Sparks { reels: vec![], missing: vec![], begun: false });
    }
    /// Names in your world's notes that have no note yet. Worked out once after something changed.
    pub fn missing_names(&self) -> Vec<(String, usize)> {
        self.facts.missing.get_or_init(|| world::missing_names(&self.v)).clone()
    }
    /// How many choices fit on so many lines.
    fn how_many(&self, list: &[Choice], width: f32, lines: usize) -> usize {
        let (size, u) = (self.m(13.5, 17.0), self.px());
        let t = font(size).weight(500);
        let (mut x, mut line) = (0.0, 1);
        for (i, c) in list.iter().enumerate() {
            let w = self.g.wide(&c.1, t) + if c.0.is_some() { size * 1.1 + 7.0 * u } else { 0.0 } + 32.0 * u;
            if x > 0.0 && x + w > width {
                line += 1;
                x = 0.0;
                if line > lines {
                    return i;
                }
            }
            x += w + 9.0 * u;
        }
        list.len()
    }
    /// The three cards become a new place, with what's strange and who lives there already filled in.
    pub fn keep_spark(&mut self, place: &str, strange: &str, person: &str) {
        const FALLBACK: &str = "---\ntype: place\ncover:\nsummary:\nregion:\n---\nPart of [[World]]\n\n\
                                ## What you notice first\n\n## What's strange about it\n\n## Who lives here and what they want\n\n## Notes\n\n";
        let mut f = Form::new("keep spark", "Keep these", "Create")
            .icon("sparkles")
            .fill("The place", place, 1)
            .fill("What's strange about it", strange, 2)
            .fill("A person with a problem", person, 2)
            .says(|_, _| "Makes a new place in your world. Change anything you like first.".into())
            .save(|a, f| {
                let (strange, person) = (f.text(1).trim().to_string(), f.text(2).trim().to_string());
                let path = a.make_note("World/Places", f.text(0), "Place", FALLBACK, "place", |t| {
                    let mut t = t;
                    if !strange.is_empty() {
                        t = put_under(&with_prop(&t, "summary", Some(&strange.replace('\n', " "))), &["strange"], &strange);
                    }
                    if !person.is_empty() {
                        t = put_under(&t, &["who lives", "people", "lives here"], &person);
                    }
                    t
                })?;
                a.open_new(&path);
                Ok(())
            });
        f.key.clear();
        self.open(f);
    }

    /* ---------- Sorting ---------- */

    pub fn sort_inbox(&mut self) {
        self.open(Sorter { list: vec![], at: 0, begun: false, came: 0.0, gone: None, done: 0 });
    }
    /// Takes a thought out of the Inbox.
    fn take_out(&mut self, t: &Thought, said: &str) -> bool {
        let t = t.clone();
        let ok = self.change(INBOX, said, move |all| {
            let nl = if all.contains("\r\n") { "\r\n" } else { "\n" };
            let mut l: Vec<String> = all.split('\n').map(|x| x.trim_end_matches('\r').to_string()).collect();
            let raw: Vec<&str> = t.raw.split('\n').collect();
            let is = |i: usize| i + raw.len() <= l.len() && raw.iter().enumerate().all(|(k, x)| l[i + k] == *x);
            let at = if is(t.line) { t.line } else { (0..l.len()).find(|i| is(*i))? };
            l.drain(at..at + raw.len());
            Some(l.join(nl))
        });
        if !ok {
            self.toasts.problem("That thought isn't in your Inbox any more.");
        }
        ok
    }
    fn fly_away(&mut self) {
        self.with_view::<Sorter, _>(|s, a| s.fly(a, (1.0, 0.0)));
    }
    fn sort_todo(&mut self, t: &Thought) {
        let places = self.todo_places(None).into_iter().filter(|p| p != INBOX).collect::<Vec<_>>();
        let chips =
            places.into_iter().map(|p| Chip { icon: self.note_item(&p).icon, label: stem(&p).into(), value: p }).collect::<Vec<_>>();
        let on = (!chips.is_empty()).then_some(0);
        let t = t.clone();
        let mut f = Form::new("sort todo", "Make it a to-do", "Add")
            .fill("What you want to do", &t.text.replace('\n', " "), 1)
            .chips("Where it goes", "", chips, on)
            .says(|a, f| due_says(a, f.text(0)))
            .save(move |a, f| {
                let x = f.text(0).trim().to_string();
                if x.is_empty() {
                    return Err("Write what you want to do first.".into());
                }
                let Some(p) = f.chosen(0).map(String::from) else { return Err("Choose a note first.".into()) };
                let since = a.undos.len();
                a.fly_away();
                a.put_todo(&p, &x);
                a.take_out(&t, "");
                a.as_one(since, "It's back in your Inbox.");
                a.renew();
                Ok(())
            });
        f.key.clear();
        self.open(f);
    }
    fn sort_into(&mut self, t: &Thought, path: &str) {
        let line = format!("- {}", t.text.replace('\n', "\n  "));
        let since = self.undos.len();
        self.fly_away();
        if !self.change(path, "", |x| {
            Some(add_to_list(x, &line, heading(&["notes", "ideas", "lecture notes"])).unwrap_or_else(|| add_to_end(x, &line, true)))
        }) {
            return;
        }
        self.take_out(t, "");
        self.as_one(since, "It's back in your Inbox.");
        self.sound(Sound::Saved);
        let p = path.to_string();
        self.toasts.with("file-text", format!("Moved to {}.", stem(path)), act(move |a| a.open_note(&p, None)));
        self.renew();
    }
    fn sort_new(&mut self, t: &Thought) {
        let t = t.clone();
        let world = self.v.has_folder("World");
        let b = Chooser::new("sort new", "What does it become?", 860.0, (176.0, 158.0), move |_, _| {
            let mut l: Vec<(&'static str, &str, &str, &'static str, &'static str)> =
                vec![("", "Project", "Something you want to make", "hammer", "ribbons")];
            if world {
                l.extend(KINDS.iter().map(|k| (k.id, k.one, k.about, k.icon, k.art)));
            }
            l.into_iter()
                .map(|(kind, one, about, icon, art)| {
                    let t = t.clone();
                    Cell {
                        key: id(("sort cell", one)),
                        title: one.into(),
                        about: about.into(),
                        icon,
                        src: Some(Src::Paint(art, one.into(), None)),
                        at: (0.5, 0.5),
                        act: act(move |a| {
                            a.close(true);
                            a.settle();
                            let x = t.clone();
                            let line = x.text.replace('\n', " ");
                            if kind.is_empty() {
                                a.new_project_with(&line);
                            } else {
                                a.new_note_with(kind, None, &line, None);
                            }
                            a.after_new = Some(Rc::new(move |a: &mut App, path: &str| {
                                let since = a.undos.len().saturating_sub(1);
                                a.fly_away();
                                a.take_out(&x, "");
                                a.as_one(since, format!("It's back in your Inbox, and {} is in the Recycle Bin.", stem(path)));
                                a.sound(Sound::Saved);
                                let p = path.to_string();
                                a.toasts.with("file-plus", format!("{} is a note now.", stem(path)), act(move |a| a.open_note(&p, None)));
                                a.renew();
                            }));
                        }),
                        ..Default::default()
                    }
                })
                .collect()
        });
        self.open(b);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_by_one() {
        let t = "# Inbox\n\nDump anything here.\n\n- A lamp like a jellyfish\n- [ ] Ask about the poster\n  before Friday\n- [x] Done already\n* Starred\n\nSomething else.\n";
        let l = thoughts(t, 0);
        assert_eq!(
            l.iter().map(|x| x.text.as_str()).collect::<Vec<_>>(),
            ["A lamp like a jellyfish", "Ask about the poster\nbefore Friday", "Starred"]
        );
        assert_eq!((l[1].line, l[1].raw.as_str()), (5, "- [ ] Ask about the poster\n  before Friday"));
    }
}
