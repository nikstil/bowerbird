//! The answer card: what Google's AI says to a question from the quick bar, right where you asked it. The page itself is open behind it
//! (see [`crate::web`]), so one click shows all of it in the app. Left alone, the card fades away.
use crate::{app::*, base::Within, gfx::*, mini::EDGE, panes::Which, sounds::Sound, things::Thing, ui::*};
use std::rc::Rc;

/// Where the answers are.
pub const GOOGLE: &str = "https://www.google.com/search?udm=50&q=";
const WIDE: f32 = 620.0;
const PAD: f32 = 24.0;
const HEAD: f32 = 60.0;
const FOOT: f32 = 42.0;
/// How long it may take until the first word, in seconds.
const PATIENCE: f64 = 25.0;
/// How long it takes to fade away by itself.
const FADE: f64 = 0.7;
/// Buttons on the card.
const OPEN: u32 = 0;
const AWAY: u32 = 1;
const COPY: u32 = 2;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Is {
    Text,
    Title,
    /// How deep it is in a list, and its number if it has one.
    Item(u8, u16),
    /// A row of a table, and whether it's the one at the top.
    Row(bool),
    Code,
}
#[derive(Clone, PartialEq, Debug)]
struct Part {
    is: Is,
    /// One text, or one for each column of a table.
    texts: Vec<(String, Vec<Mark>)>,
}
/// A text without its signs, and where it's bold or code.
fn marked(t: &str) -> (String, Vec<Mark>) {
    let (mut out, mut marks, mut n) = (String::new(), vec![], 0u32);
    let (mut bold, mut mono) = (None, None);
    for c in t.chars() {
        let mut end = |from: &mut Option<u32>, bold: bool| {
            if let Some(from) = from.take().filter(|f| *f < n) {
                marks.push(Mark { from, to: n, bold, mono: !bold, ..Default::default() });
            }
        };
        match c {
            '\u{e000}' => bold = bold.or(Some(n)),
            '\u{e001}' => end(&mut bold, true),
            '\u{e002}' => mono = mono.or(Some(n)),
            '\u{e003}' => end(&mut mono, false),
            c => {
                out.push(c);
                n += c.len_utf16() as u32;
            }
        }
    }
    (out, marks)
}
/// What the page said: the parts, who it's from, and whether that's all.
fn read(json: &str) -> Option<(Vec<Part>, Vec<String>, bool)> {
    let j = serde_json::from_str::<serde_json::Value>(json).ok()?;
    let parts = j["b"]
        .as_array()?
        .iter()
        .filter_map(|p| {
            let (t, n) = (p[1].as_str()?, p[2].as_u64().unwrap_or(0));
            let is = match p[0].as_str()? {
                "h" => Is::Title,
                "i" if n >= 100 => Is::Item(0, (n - 100).min(999) as u16),
                "i" => Is::Item(n.min(3) as u8, 0),
                "r" => Is::Row(n == 1),
                "c" => Is::Code,
                _ => Is::Text,
            };
            let texts = if matches!(is, Is::Row(_)) { t.split('\t').take(5).map(marked).collect() } else { vec![marked(t)] };
            Some(Part { is, texts })
        })
        .collect();
    let from = j["from"].as_array().map_or(vec![], |l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect());
    Some((parts, from, j["end"].as_bool().unwrap_or(false)))
}

/// A part with its place on the card.
struct Laid {
    y: f32,
    h: f32,
    /// How high each of its lines is, and how many there are. They come one after the other.
    line: f32,
    lines: usize,
    words: Vec<(Rc<Words>, f32, Colour)>,
    sign: Sign,
}
enum Sign {
    None,
    /// Where it is from the left.
    Dot(f32),
    Number(Rc<Words>, f32),
    /// A line above it.
    Rule,
    /// It stands on a ground of its own.
    Ground,
}

pub struct Answer {
    n: u32,
    /// The page behind it.
    page: Rc<Thing>,
    asked: String,
    parts: Vec<Part>,
    from: Vec<String>,
    /// Everything has arrived.
    all: bool,
    /// Why there's no answer.
    stuck: Option<&'static str>,
    since: f64,
    /// When each line begins to show.
    lines: Vec<f64>,
    /// Since when it's been left alone.
    alone: f64,
    copied: Option<f64>,
    scroll: Scroll,
    view: R,
}
impl Answer {
    /// How high the window is: as high as the card may ever get.
    fn room(&self, d: f32, free: [i32; 4]) -> f32 {
        (free[3] as f32 * 0.6).max((HEAD + FOOT + 120.0) * d).min(free[3] as f32 - 2.0 * EDGE * d) + 2.0 * EDGE * d
    }
    /// All of it as plain text.
    fn whole(&self) -> String {
        let mut out = String::new();
        for p in &self.parts {
            if !out.is_empty() {
                out += if matches!(p.is, Is::Item(..) | Is::Row(_)) { "\n" } else { "\n\n" };
            }
            match p.is {
                Is::Item(deep, 0) => out += &format!("{}- ", "  ".repeat(deep as usize)),
                Is::Item(_, n) => out += &format!("{n}. "),
                _ => {}
            }
            out += &p.texts.iter().map(|t| t.0.as_str()).collect::<Vec<_>>().join("\t");
        }
        out
    }
    /// Puts every part below the one before.
    fn lay(&self, a: &App, w: f32) -> (Vec<Laid>, f32) {
        let d = a.dpi;
        let (mut out, mut y) = (vec![], 0.0);
        let columns = self.columns();
        for (i, p) in self.parts.iter().enumerate() {
            let before = i.checked_sub(1).map(|i| self.parts[i].is);
            let gap = match (before, p.is) {
                (None, _) => 0.0,
                (Some(Is::Row(_)), Is::Row(_)) => 0.0,
                (_, Is::Title) => 18.0,
                (Some(Is::Title), _) => 5.0,
                (Some(Is::Item(..)), Is::Item(..)) => 7.0,
                _ => 12.0,
            };
            y += gap * d;
            // The first text is what you asked for, so it's the largest.
            let first = i == 0 && p.is == Is::Text;
            let ty = match p.is {
                Is::Title => font(16.0 * d).title().weight(650).height(1.35),
                Is::Row(true) => font(12.5 * d).weight(600).height(1.4),
                Is::Row(false) => font(14.0 * d).height(1.42),
                Is::Code => font(13.0 * d).height(1.45),
                _ if first => font(17.5 * d).prose().height(1.5),
                _ => font(15.0 * d).prose().height(1.52),
            };
            let ty = ty.lines(0);
            let ink = match p.is {
                Is::Title | Is::Row(false) => white(1.0),
                Is::Row(true) => QUIET,
                _ if first => white(1.0),
                _ => white(0.9),
            };
            let line = ty.size * ty.height;
            let laid = match p.is {
                Is::Row(_) => {
                    let pad = 8.0 * d;
                    let mut x = 0.0;
                    let mut words = vec![];
                    for (t, k) in p.texts.iter().zip(&columns) {
                        let cw = w * k;
                        let ty = if x == 0.0 && p.is == Is::Row(false) { ty.weight(600) } else { ty };
                        words.push((a.g.rich(&t.0, &t.1, ty, cw - 14.0 * d), x, ink));
                        x += cw;
                    }
                    let h = words.iter().map(|q| q.0.h).fold(line, f32::max) + 2.0 * pad;
                    Laid { y, h, line: h, lines: 1, words, sign: if matches!(before, Some(Is::Row(_))) { Sign::Rule } else { Sign::None } }
                }
                Is::Item(deep, n) => {
                    let x = (deep as f32 * 18.0 + if n > 0 { 27.0 } else { 19.0 }) * d;
                    let q = a.g.rich(&p.texts[0].0, &p.texts[0].1, ty, w - x);
                    let sign = if n > 0 {
                        Sign::Number(a.g.words(&format!("{n}"), ty.weight(650).digits(), x), x - 27.0 * d)
                    } else {
                        Sign::Dot(x - 12.0 * d)
                    };
                    Laid { y, h: q.h, line, lines: q.lines as usize, words: vec![(q, x, ink)], sign }
                }
                _ => {
                    let code = p.is == Is::Code;
                    let marks = if code {
                        vec![Mark { to: p.texts[0].0.encode_utf16().count() as u32, mono: true, ..Default::default() }]
                    } else {
                        p.texts[0].1.clone()
                    };
                    let pad = if code { 14.0 * d } else { 0.0 };
                    let q = a.g.rich(&p.texts[0].0, &marks, ty, w - 2.0 * pad);
                    y += pad * 0.75;
                    let l = Laid {
                        y,
                        h: q.h + pad * 0.75,
                        line,
                        lines: q.lines as usize,
                        words: vec![(q, pad, ink)],
                        sign: if code { Sign::Ground } else { Sign::None },
                    };
                    l
                }
            };
            y += laid.h;
            out.push(laid);
        }
        (out, y)
    }
    /// How wide the columns of a table are: the ones with more in them get more room. They add up to 1.
    fn columns(&self) -> Vec<f32> {
        let rows: Vec<&Part> = self.parts.iter().filter(|p| matches!(p.is, Is::Row(_))).collect();
        let n = rows.iter().map(|p| p.texts.len()).max().unwrap_or(0);
        let size = |i: usize| rows.iter().filter_map(|p| p.texts.get(i)).map(|t| t.0.chars().count()).max().unwrap_or(0) as f32;
        let k: Vec<f32> = (0..n).map(|i| size(i).within(6.0, 90.0).sqrt()).collect();
        let all: f32 = k.iter().sum();
        k.iter().map(|k| k / all).collect()
    }
}
impl View for Answer {
    fn name(&self) -> &'static str {
        "answer"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match (self.stuck, self.parts.len()) {
            (Some(why), _) => format!("stuck: {why}"),
            (_, 0) => format!("asks {}", self.asked),
            (_, n) => format!("{n} parts from {}{}", self.from.join(", "), if self.all { "" } else { ", more to come" }),
        }
    }
    fn draw(&mut self, a: &mut App) {
        let (t, d, calm) = (a.t, a.dpi, a.ui.calm);
        let over = a.ui.mouse_in;
        let waits = self.parts.is_empty() && self.stuck.is_none();
        if waits {
            if t - self.since > PATIENCE {
                self.stuck = Some("Google takes too long to answer.");
            } else {
                a.ui.wake_at(self.since + PATIENCE);
            }
        }
        // Everything has its place already. The lines only show one after the other.
        let (x, w) = ((EDGE + PAD) * d, a.g.w - 2.0 * (EDGE + PAD) * d);
        let (laid, tall) = self.lay(a, w);
        let count: usize = laid.iter().map(|l| l.lines).sum();
        while self.lines.len() < count {
            let n = self.lines.len();
            let step = if calm { 0.0 } else { 0.03 + 0.09 / (1.0 + n as f64 * 0.16) };
            let next = self.lines.last().map_or(t + 0.1, |l| l + step).max(t);
            self.lines.push(next);
        }
        let spoken = self.lines.get(count.wrapping_sub(1)).map_or(t, |l| l + 0.35);
        // Left alone for a while, it goes.
        if over || waits || t < spoken || !self.all && self.stuck.is_none() {
            self.alone = t;
        }
        let stay = a.s.answer_secs as f64;
        let left = if stay > 0.0 { (stay - (t - self.alone)) as f32 } else { f32::MAX };
        if stay > 0.0 && t - self.alone >= stay + FADE {
            a.close(true);
        }
        let gone = if left < 0.0 { smooth((-left / FADE as f32).within(0.0, 1.0)) } else { 0.0 };
        if left < 0.0 {
            a.ui.moving = true;
        } else if stay > 0.0 && !waits {
            // The ring around the cross gets shorter.
            a.ui.wake_at((t + 1.0 / 20.0).min(self.alone + stay));
        }

        let screen = a.os.screen_at(a.wish.place[0] + a.wish.place[2] / 2, a.wish.place[1] + 40);
        let most = self.room(d, screen.free) - (2.0 * EDGE + HEAD + FOOT) * d;
        let line = 24.0 * d;
        let body = match (self.stuck, waits) {
            (Some(why), _) => a.g.words(why, font(15.5 * d).height(1.45).lines(3), w).h + 12.0 * d,
            (_, true) => line + 12.0 * d,
            _ => (tall + 14.0 * d).min(most),
        };
        let want = (HEAD + FOOT) * d + body;
        // The window keeps the size the card can reach: making it larger while the words arrive would make it flicker.
        a.wish.size = Some((a.g.w, self.room(d, screen.free)));
        let high = a.ui.ease(id("answer high"), want, 0.3).min(a.g.h - 2.0 * EDGE * d);
        a.wish.high = Some(high + 2.0 * EDGE * d);
        let b = r(EDGE * d, EDGE * d, a.g.w - 2.0 * EDGE * d, high);
        a.ui.cover(&a.g, b);
        a.g.save();
        a.g.fade(1.0 - gone);
        a.g.shadow(b.moved(0.0, 5.0 * d), 15.0 * d, 0.55);
        let round = 22.0 * d;
        a.g.block(b, round, crate::panes::card_ground());
        a.ui.row = 1;
        let whole = id("answer card");
        a.ui.put(&a.g, whole, b, Act::Tell(OPEN)).mouse_only = true;
        let hot = a.ui.ease(whole, over as u8 as f32, 0.16);
        a.g.frame(b.grow(-0.5 * d), round - 0.5 * d, d, white(0.13 + 0.12 * hot));

        self.draw_head(a, b, (left / stay.max(1.0) as f32).within(0.0, 1.0), waits);
        a.g.clip(b);
        let top = b.y + HEAD * d;
        self.view = r(b.x, top, b.w, (b.bottom() - FOOT * d - top).max(0.0));
        if let Some(why) = self.stuck {
            let q = a.g.words(why, font(15.5 * d).height(1.45).lines(3), w);
            a.g.say(&q, x, top, white(0.95));
        } else if waits {
            let text = if t - self.since > 6.0 { "Still thinking…" } else { "Asking Google's AI…" };
            let q = a.g.words(text, font(15.5 * d), w);
            let k = if calm { 0.8 } else { 0.62 + 0.24 * ((t - self.since) * 2.6).sin() as f32 };
            a.g.say(&q, x, top + (line - q.h) / 2.0, white(k));
            a.ui.wake_at(t + 1.0 / 60.0);
        } else {
            let at = self.scroll.step(&mut a.ui, tall - self.view.h + 8.0 * d);
            let (up, down) = ((at / (24.0 * d)).min(1.0), ((self.scroll.max - at) / (24.0 * d)).within(0.0, 1.0));
            a.g.soft_clip(self.view, [0.0, 22.0 * d * up, 0.0, 34.0 * d * down]);
            let mut n = 0;
            for l in &laid {
                let y = (top - at + l.y).round();
                if y + l.h > self.view.y - line && y < self.view.bottom() + line {
                    self.draw_part(a, l, n, (x, y, w));
                }
                n += l.lines;
            }
            a.g.unsoft();
            if self.scroll.max > 1.0 {
                let h = (self.view.h * self.view.h / (self.view.h + self.scroll.max)).max(18.0 * d);
                let k = at / self.scroll.max;
                let on = a.ui.ease(id("answer bar"), over as u8 as f32, 0.2);
                a.g.block(r(b.right() - 7.0 * d, top + (self.view.h - h) * k, 3.0 * d, h), 1.5 * d, white(0.3 * on));
            }
        }
        self.draw_foot(a, b, x, w, over);
        a.g.unclip();
        a.g.restore();
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            AWAY => {
                a.sound(Sound::Close);
                a.close(true);
            }
            COPY => {
                let t = self.whole();
                a.os.copy(&t);
                a.sound(Sound::Saved);
                self.copied = Some(a.t);
            }
            _ => {
                a.sound(Sound::Select);
                let (n, page) = (self.n, self.page.clone());
                a.later.push((act(move |a| a.open_answer(n, &page)), true));
                a.close(true);
            }
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.scroll.by(dy * 72.0 * a.dpi);
    }
}
impl Answer {
    fn draw_part(&self, a: &mut App, l: &Laid, first: usize, (x, y, w): (f32, f32, f32)) {
        let (d, t) = (a.dpi, a.t);
        let come = |i: usize| ((t - self.lines[first + i]) / 0.34).within(0.0, 1.0) as f32;
        let sign = |a: &App, k: f32| match &l.sign {
            Sign::None => {}
            Sign::Dot(sx) => a.g.dot(x + sx, y + l.line * 0.54, 2.6 * d * k, accent(k)),
            Sign::Number(q, sx) => a.g.say(q, x + sx, y, accent(k)),
            Sign::Rule => a.g.fill(r(x, y, w * k, d.max(1.0)), white(0.11)),
            Sign::Ground => a.g.block(r(x, y - 10.5 * d, w, l.h + 10.5 * d), 10.0 * d, white(0.07 * k)),
        };
        if come(l.lines.saturating_sub(1)) >= 1.0 {
            sign(a, 1.0);
            let pad = if matches!(l.sign, Sign::Rule) || l.lines == 1 && l.words.len() > 1 { 8.0 * d } else { 0.0 };
            for (q, wx, c) in &l.words {
                a.g.say(q, x + wx, y + pad, *c);
            }
            return;
        }
        a.ui.moving = true;
        // A light goes along the line, and behind it the words are there.
        let soft = 150.0 * d;
        for i in 0..l.lines {
            let k = come(i);
            if k <= 0.0 {
                break;
            }
            let k = glide(k);
            if i == 0 {
                sign(a, k);
            }
            let q = r(x - 4.0 * d, y + i as f32 * l.line, (w + soft) * k, l.line);
            a.g.soft_clip(q, [0.0, 0.0, soft.min(q.w * 0.95), 0.0]);
            let pad = if l.words.len() > 1 { 8.0 * d } else { 0.0 };
            for (q, wx, c) in &l.words {
                a.g.say(q, x + wx, y + pad + (1.0 - k) * 4.0 * d, *c);
            }
            a.g.unsoft();
        }
    }
    /// What you asked, where you asked it, and the cross with how long the card still stays.
    fn draw_head(&self, a: &mut App, b: R, left: f32, waits: bool) {
        let d = a.dpi;
        let cy = b.y + 31.0 * d;
        let s = 19.0 * d;
        a.g.icon("search", b.x + PAD * d, cy - s / 2.0, s, 2.2, white(0.7));
        let c = 15.0 * d;
        let mid = b.right() - PAD * d - 3.0 * d;
        let x = b.x + PAD * d + s + 12.0 * d;
        let q = a.g.words(&self.asked, font(16.5 * d).title().weight(650), mid - c - 14.0 * d - x);
        a.g.say(&q, x, cy - q.h / 2.0, white(1.0));
        let key = id("answer away");
        a.ui.put(&a.g, key, r(mid - c, cy - c, 2.0 * c, 2.0 * c).grow(4.0 * d), Act::Tell(AWAY)).mouse_only = true;
        let hot = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.12);
        a.g.dot(mid, cy, c, white(0.08 + 0.16 * hot));
        if !waits && a.s.answer_secs > 0 && left > 0.0 {
            a.g.arc(mid, cy, c - d, left, 2.0 * d, accent(0.9));
        }
        let s = 13.0 * d;
        a.g.icon("x", mid - s / 2.0, cy - s / 2.0, s, 2.3, white(0.75 + 0.25 * hot));
        if waits {
            // The line of light that also runs while a page loads.
            let t = ((a.t - self.since) * 0.8) as f32 % 1.0;
            let q = b.w * 0.34;
            let (x, y) = (b.x - q + (b.w + q) * glide(t), b.y + (HEAD - 8.0) * d);
            a.g.clip(r(b.x + PAD * d, y, b.w - 2.0 * PAD * d, 2.0 * d));
            a.g.fill(r(b.x, y, b.w, 2.0 * d), white(0.08));
            a.g.blend(r(x, y, q, 2.0 * d), 0.0, (x, 0.0), (x + q, 0.0), &[(0.0, accent(0.0)), (0.5, accent(1.0)), (1.0, accent(0.0))]);
            a.g.unclip();
        }
    }
    fn draw_foot(&self, a: &mut App, b: R, x: f32, w: f32, over: bool) {
        let d = a.dpi;
        let y = b.bottom() - FOOT * d;
        let cy = y + FOOT * d / 2.0 - 2.0 * d;
        let small = font(12.5 * d);
        let on = a.ui.ease(id("answer foot"), over as u8 as f32, 0.16);
        let ink = mix(QUIET, white(1.0), on);
        let s = 14.0 * d;
        let mut right = x + w;
        a.g.icon("arrow-up-right", right - s, cy - s / 2.0, s, 2.2, ink);
        let q = a.g.words("Open the search", small.label().weight(600), 200.0 * d);
        right -= s + 5.0 * d + q.w;
        a.g.say(&q, right, cy - q.h / 2.0, ink);
        if !self.parts.is_empty() {
            let key = id("answer copy");
            let done = self.copied.is_some_and(|c| a.t - c < 1.6);
            if done {
                a.ui.wake_at(self.copied.unwrap() + 1.6);
            }
            let q = a.g.words(if done { "Copied" } else { "Copy" }, small.label().weight(600), 100.0 * d);
            let bw = s + 5.0 * d + q.w;
            right -= bw + 20.0 * d;
            a.ui.put(&a.g, key, r(right - 6.0 * d, cy - 14.0 * d, bw + 12.0 * d, 28.0 * d), Act::Tell(COPY)).mouse_only = true;
            let k = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.12);
            let ink = mix(QUIET, white(1.0), k);
            a.g.icon(if done { "check" } else { "copy" }, right, cy - s / 2.0, s, 2.2, ink);
            a.g.say(&q, right + s + 5.0 * d, cy - q.h / 2.0, ink);
        }
        let room = right - 20.0 * d - x;
        let from = match self.from.as_slice() {
            _ if self.parts.is_empty() => String::new(),
            [] => "AI can be wrong".into(),
            l => format!("AI can be wrong  ·  {}", l.join(", ")),
        };
        if !from.is_empty() && room > 60.0 * d {
            let q = a.g.words(&from, small, room);
            a.g.say(&q, x, cy - q.h / 2.0, QUIET);
        }
    }
}

impl App {
    /// Asks Google's AI. The answer comes up in a card over whatever you're doing.
    pub fn ask_google(&mut self, what: &str) {
        let asked = what.trim().to_string();
        if asked.is_empty() {
            return self.sound(Sound::End);
        }
        self.answer_away();
        self.s.add("searches");
        self.s.add("answered");
        let url = format!("{}{}", self.answers_from.as_deref().unwrap_or(GOOGLE), super::coded(&asked));
        let page = self.page_of(&url, &asked);
        let n = self.open_behind(&page);
        let s = self.s.answer_at.map_or_else(|| self.os.screen(), |p| self.os.screen_at(p[0] + 60, p[1] + 40));
        let d = s.dpi;
        let (w, h) = (((WIDE + 2.0 * EDGE) * d).min(s.free[2] as f32) as i32, ((2.0 * EDGE + HEAD + FOOT + 36.0) * d) as i32);
        // Where the bar was, unless you put it somewhere else.
        let [x, y] =
            self.s.answer_at.unwrap_or([s.free[0] + (s.free[2] - w) / 2, s.free[1] + (s.free[3] as f32 * 0.27 - EDGE * d).max(0.0) as i32]);
        let at = crate::carry::inside([x, y, w, h], s.free, EDGE * d, d);
        let card = Answer {
            n,
            page,
            asked,
            parts: vec![],
            from: vec![],
            all: false,
            stuck: None,
            since: self.t,
            lines: vec![],
            alone: self.t,
            copied: None,
            scroll: Scroll::default(),
            view: R::default(),
        };
        self.sound(Sound::Select);
        if self.open_pane(Which::Answer, at, d, false, Box::new(card)) {
            if let Some(i) = self.pane_at(Which::Answer) {
                let anchor = self.anchor_of(at);
                self.panes[i].anchor = if self.s.answer_at.is_some() { anchor } else { (0.5, 0.0) };
            }
        } else {
            self.web.stop(n);
            self.open_here(&url, what);
        }
    }
    /// Puts the card away, and stops the page behind it if you haven't opened it.
    pub fn answer_away(&mut self) {
        if self.pane_at(Which::Answer).is_some() {
            self.close_pane(Which::Answer);
        }
        self.web.stop_behind();
    }
    /// You want to see all of it.
    fn open_answer(&mut self, n: u32, page: &Rc<Thing>) {
        let quiet = self.testing;
        self.web.keep_behind(n, quiet);
        self.open_web(page, None);
    }
    /// The page behind the card says something.
    pub fn answer_says(&mut self, n: u32, what: &str) {
        let said = what.to_string();
        let new = self.in_pane(Which::Answer, |a| {
            a.with_view::<Answer, _>(|c, a| {
                if c.n != n {
                    return false;
                }
                let before = c.parts.is_empty() && c.stuck.is_none();
                match said.as_str() {
                    "none" => c.stuck = Some("Google's AI has no answer to this. Click to see the results."),
                    "robot" => c.stuck = Some("Google wants to check that you're a person. Click here and do it once, then ask again."),
                    "cookies" => c.stuck = Some("Google asks about cookies first. Click here and choose once, then ask again."),
                    "offline" => c.stuck = Some("Google can't be reached. Are you connected to the internet?"),
                    "broken" => c.stuck = Some("The page stopped working. Click to open it again."),
                    json => {
                        if let Some((parts, from, all)) = read(json) {
                            (c.parts, c.from, c.all) = (parts, from, all);
                            c.stuck = None;
                        }
                    }
                }
                c.alone = a.t;
                if c.all {
                    a.web.calm_behind();
                }
                before && (!c.parts.is_empty() || c.stuck.is_some())
            })
            .unwrap_or(false)
        });
        if new == Some(true) {
            self.sound(Sound::Popup);
            self.audio.flush(self.t);
        }
        if let Some(i) = self.pane_at(Which::Answer) {
            self.panes[i].due = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_what_the_page_says() {
        let j = r#"{"b":[["p","The sky is \ue000blue\ue001 because é \ue002x\ue003.",0],["h","Why",0],["i","One",0],["i","Two",101],["r","A\tB",1],["r","1\t2",0]],"from":["Nasa","Esa"],"end":true}"#;
        let (p, from, end) = read(j).unwrap();
        assert!(end && from == ["Nasa", "Esa"] && p.len() == 6);
        assert_eq!(p[0].texts[0].0, "The sky is blue because é x.");
        assert_eq!(
            p[0].texts[0].1,
            [Mark { from: 11, to: 15, bold: true, ..Default::default() }, Mark { from: 26, to: 27, mono: true, ..Default::default() }]
        );
        assert_eq!((p[1].is, p[2].is, p[3].is), (Is::Title, Is::Item(0, 0), Is::Item(0, 1)));
        assert_eq!((p[4].is, p[4].texts.len()), (Is::Row(true), 2));
        assert!(read("none").is_none() && read("{}").is_none());
    }
}
