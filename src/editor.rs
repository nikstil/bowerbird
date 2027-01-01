//! Writing in a note. It's the real text of the file, formatted while you type. It saves by itself.
use crate::base::iso;
use crate::more::text::Job;
use crate::{
    app::*,
    base::*,
    boxes::Options,
    change::{Undo, why},
    field::*,
    gfx::*,
    note::{column, em, meta, title_type},
    sounds::Sound,
    ui::*,
    vault::*,
};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    Text,
    Front,
    Code,
}
#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Plain,
    Blank,
    Head(u8),
    Dot,
    Number,
    Task(bool),
    Quote,
    Front,
    Code,
    Fence,
}
/// One line of the file, laid out.
struct Ln {
    text: String,
    state: State,
    start: usize,
    y: f32,
    h: f32,
    /// Space above the words.
    top: f32,
    kind: Kind,
    /// The part before the words, such as "- [ ] ": how many bytes, and how much room it gets.
    pre: usize,
    pre_w: f32,
    words: Rc<Words>,
    wrong: Option<Rc<Vec<(u32, u32)>>>,
}
struct Suggest {
    from: usize,
    list: Vec<(String, String)>,
    at: usize,
}
pub struct Editor {
    pub f: Field,
    /// Writing mode, and how many words there were when it began.
    pub calm: Option<usize>,
    lines: Vec<Ln>,
    key: (u32, u32),
    pub scroll: Scroll,
    disk: String,
    crlf: bool,
    kept: bool,
    begun: String,
    primed: Option<String>,
    dirty: Option<f64>,
    typed: f64,
    follow: bool,
    jump: bool,
    pull: bool,
    clicked: (f64, f32, f32, u8),
    sug: Option<Suggest>,
    col: (f32, f32),
    bottom: f32,
    naming: Vec<(String, std::sync::mpsc::Receiver<Option<String>>)>,
    trouble: bool,
    count: usize,
    view: f32,
}

/// What stands before the words of a list item, a to-do or a quote: its kind and how many bytes.
fn prefix(l: &str) -> (Kind, usize, usize) {
    let ws = l.len() - l.trim_start_matches([' ', '\t']).len();
    let deep = l[..ws].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum::<usize>();
    let deep = if l[..ws].contains('\t') { deep / 4 } else { deep.div_ceil(2).min(8) / if deep >= 4 { 2 } else { 1 } };
    let t = &l[ws..];
    let (n, kind) = if t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") {
        (2, Kind::Dot)
    } else {
        let d = t.chars().take_while(|c| c.is_ascii_digit()).count();
        if (1..=9).contains(&d) && (t[d..].starts_with(". ") || t[d..].starts_with(") ")) {
            (d + 2, Kind::Number)
        } else if t.starts_with("> ") {
            (2, Kind::Quote)
        } else if t == ">" {
            (1, Kind::Quote)
        } else {
            return (Kind::Plain, 0, 0);
        }
    };
    if kind == Kind::Dot {
        let r = &t[2..];
        let b = r.as_bytes();
        if b.len() >= 3 && b[0] == b'[' && b[2] == b']' && (b.len() == 3 || b[3] == b' ') {
            return (Kind::Task(b[1] != b' '), ws + 2 + if b.len() == 3 { 3 } else { 4 }, deep);
        }
    }
    (kind, ws + n, deep)
}
/// Where bold, links and so on are in a line.
fn inline(s: &str) -> Vec<Mark> {
    let c: Vec<char> = s.chars().collect();
    let mut at = vec![0u32];
    for x in &c {
        at.push(at.last().unwrap() + x.len_utf16() as u32);
    }
    let mut out = vec![];
    let m = |a: usize, b: usize| Mark { from: at[a], to: at[b], ..Default::default() };
    let faint = |a: usize, b: usize| Mark { ink: 2, ..m(a, b) };
    let n = c.len();
    let mut used = vec![false; n + 1];
    let is = |i: usize, p: &str| p.chars().enumerate().all(|(k, x)| c.get(i + k) == Some(&x));
    let find = |from: usize, p: &str| (from..n).find(|&j| is(j, p));
    let mut i = 0;
    while i < n {
        if used[i] {
            i += 1;
            continue;
        }
        if c[i] == '\\' {
            i += 2;
            continue;
        }
        if c[i] == '`'
            && let Some(j) = find(i + 1, "`")
        {
            out.push(faint(i, i + 1));
            out.push(Mark { mono: true, ink: 4, ..m(i + 1, j) });
            out.push(faint(j, j + 1));
            i = j + 1;
            continue;
        }
        if is(i, "[[")
            && let Some(j) = find(i + 2, "]]")
        {
            let bar = (i + 2..j).find(|&k| c[k] == '|');
            out.push(faint(i, i + 2));
            if let Some(b) = bar {
                out.push(faint(i + 2, b + 1));
                out.push(Mark { ink: 1, ..m(b + 1, j) });
            } else {
                out.push(Mark { ink: 1, ..m(i + 2, j) });
            }
            out.push(faint(j, j + 2));
            i = j + 2;
            continue;
        }
        if c[i] == '['
            && let Some(j) = find(i + 1, "](")
            && let Some(k) = find(j + 2, ")")
            && !(i + 1..j).any(|x| c[x] == '[')
        {
            out.push(faint(i, i + 1));
            out.push(Mark { ink: 1, ..m(i + 1, j) });
            out.push(faint(j, k + 1));
            i = k + 1;
            continue;
        }
        if is(i, "http") && (is(i, "http://") || is(i, "https://")) {
            let j = (i..n).find(|&j| c[j].is_whitespace() || c[j] == ')' || c[j] == '>').unwrap_or(n);
            out.push(Mark { ink: 1, ..m(i, j) });
            i = j;
            continue;
        }
        if c[i] == '#' && (i == 0 || c[i - 1].is_whitespace() || c[i - 1] == '(') && c.get(i + 1).is_some_and(|x| x.is_alphabetic()) {
            let j = (i + 1..n).find(|&j| !(c[j].is_alphanumeric() || "-_/".contains(c[j]))).unwrap_or(n);
            out.push(Mark { ink: 1, ..m(i, j) });
            i = j;
            continue;
        }
        let mut hit = false;
        for (p, mark) in [("**", 0), ("__", 0), ("~~", 1), ("==", 2), ("*", 3), ("_", 3)] {
            let l = p.len();
            if !is(i, p) || c.get(i + l).is_none_or(|x| x.is_whitespace()) {
                continue;
            }
            if p.starts_with('_') && i > 0 && c[i - 1].is_alphanumeric() {
                continue;
            }
            let Some(j) = (i + l + 1..=n.saturating_sub(l)).find(|&j| {
                is(j, p)
                    && !used[j]
                    && !c[j - 1].is_whitespace()
                    && !(l == 1 && (c.get(j + 1) == Some(&c[j]) || c[j - 1] == c[j]))
                    && !(p.starts_with('_') && c.get(j + l).is_some_and(|x| x.is_alphanumeric()))
            }) else {
                continue;
            };
            out.push(faint(i, i + l));
            out.push(match mark {
                0 => Mark { bold: true, ..m(i + l, j) },
                1 => Mark { strike: true, ..m(i + l, j) },
                2 => Mark { ink: 5, ..m(i + l, j) },
                _ => Mark { italic: true, ..m(i + l, j) },
            });
            out.push(faint(j, j + l));
            for u in &mut used[j..j + l] {
                *u = true;
            }
            i += l;
            hit = true;
            break;
        }
        if !hit {
            i += 1;
        }
    }
    out
}

impl Editor {
    pub fn new(raw: &str, body: usize, line: usize) -> Editor {
        let crlf = raw.contains("\r\n");
        let text = raw.replace("\r\n", "\n");
        let mut f = Field::new(&text, "", true);
        let mut at = 0;
        for (i, l) in text.split('\n').enumerate() {
            if i == line {
                at += l.len();
                break;
            }
            at += l.len() + 1;
        }
        f.set(at, false);
        let _ = body;
        Editor {
            f,
            calm: None,
            lines: vec![],
            key: (0, 0),
            scroll: Scroll::default(),
            disk: raw.into(),
            crlf,
            kept: false,
            begun: text,
            primed: None,
            dirty: None,
            typed: -9.0,
            follow: true,
            jump: true,
            pull: false,
            clicked: (-9.0, 0.0, 0.0, 0),
            sug: None,
            col: (0.0, 0.0),
            bottom: 0.0,
            naming: vec![],
            trouble: false,
            count: 0,
            view: 1.0,
        }
    }
    pub fn to_line(&mut self, line: usize) {
        let mut at = 0;
        for (i, l) in self.f.text.split('\n').enumerate() {
            if i == line {
                at += l.len();
                break;
            }
            at += l.len() + 1;
        }
        let end = self.f.text.len();
        self.f.set(at.min(end), false);
        self.jump = true;
        self.sug = None;
    }
    /// The line the cursor is on.
    pub fn line(&self) -> usize {
        self.f.text[..self.f.at].matches('\n').count()
    }
    /// Makes an empty line to write on under a heading. Nothing is saved until you write something.
    pub fn make_room(&mut self, line: usize) {
        let l: Vec<&str> = self.f.text.split('\n').collect();
        let empty_item = |s: &str| {
            let (k, n, _) = prefix(s);
            k != Kind::Plain && s[n.min(s.len())..].trim().is_empty()
        };
        let start = |i: usize| l[..i].iter().map(|x| x.len() + 1).sum::<usize>();
        let (text, at) = if line >= l.len() {
            if l.iter().rev().find(|x| !x.trim().is_empty()).is_some_and(|x| empty_item(x)) {
                let i = l.iter().rposition(|x| !x.trim().is_empty()).unwrap();
                (self.f.text.clone(), start(i) + l[i].len())
            } else {
                let t = self.f.text.trim_end().to_string();
                let t = if t.is_empty() { t } else { t + "\n\n" };
                let n = t.len();
                (t, n)
            }
        } else {
            let mut j = line;
            while j < l.len() && l[j].trim().is_empty() {
                j += 1;
            }
            if j < l.len() && !l[j].starts_with('#') {
                let at = start(j) + if empty_item(l[j]) { l[j].len() } else { 0 };
                (self.f.text.clone(), at)
            } else {
                let mut n: Vec<&str> = l[..line].to_vec();
                n.extend(["", ""]);
                let at = n.iter().take(line + 1).map(|x| x.len() + 1).sum::<usize>();
                n.extend([""]);
                n.extend(&l[j..]);
                if j == l.len() {
                    n.pop();
                    n.push("");
                }
                (n.join("\n"), at)
            }
        };
        self.f.text = text.clone();
        self.f.set(at, false);
        self.primed = Some(text);
        self.jump = true;
    }
    pub fn state(&self) -> String {
        format!(
            "{}   ·   {}",
            if self.trouble {
                "Not saved yet"
            } else if self.dirty.is_some() {
                "Saving…"
            } else {
                "Saved"
            },
            amount(self.count, "word")
        )
    }
    fn raw(&self) -> String {
        if self.crlf { self.f.text.replace('\n', "\r\n") } else { self.f.text.clone() }
    }

    /* ---------- Saving ---------- */

    fn touch(&mut self, a: &App) {
        self.dirty = Some(a.t);
        self.typed = a.t;
        self.follow = true;
    }
    pub fn save(&mut self, a: &mut App, path: &str) {
        self.dirty = None;
        let Some(new) = self.unsaved() else { return self.trouble = false };
        let keep = !self.kept;
        let mut done = a.v.write(path, &self.disk, &new, keep);
        // Someone else changed the file meanwhile. Their version goes to the older versions, so nothing is lost.
        if let Ok(false) = done {
            let n = new.clone();
            done = a.v.edit(path, |_| Some(n));
            if done.is_ok() {
                a.toasts.problem(format!("{} was also changed somewhere else. That version is under Older versions.", stem(path)));
            }
        }
        match done {
            Ok(_) => {
                self.kept = true;
                self.disk = new;
                self.trouble = false;
                a.renew();
            }
            Err(e) => {
                if !self.trouble {
                    a.sound(Sound::Problem);
                    a.toasts.problem(format!("Couldn't save {}: {}. Trying again.", stem(path), why(&e)));
                }
                self.trouble = true;
                self.dirty = Some(a.t + 2.0);
            }
        }
    }
    fn unsaved(&self) -> Option<String> {
        let new = self.raw();
        (new != self.disk && self.primed.as_ref() != Some(&self.f.text)).then_some(new)
    }
    pub fn finish(&mut self, a: &mut App, path: &str) {
        self.trouble = true;
        self.save(a, path);
        if let Some(new) = self.unsaved()
            && a.v.keep(path, &new).is_ok()
        {
            let p = path.to_string();
            a.sound(Sound::Problem);
            a.toasts.with(
                "triangle-alert",
                format!("{} can't be saved right now. What you wrote is kept under Older versions.", stem(path)),
                act(move |a| a.older(&p)),
            );
        }
        let now = self.disk.clone();
        let was = if self.crlf { self.begun.replace('\n', "\r\n") } else { self.begun.clone() };
        if now != was {
            a.done(format!("{} is as it was before you wrote in it.", stem(path)), Undo::Edit(path.into(), was, now));
        }
    }
    /// The file changed while it's open here.
    pub fn changed(&mut self, a: &mut App, path: &str) {
        let Some(n) = a.v.note(path) else { return };
        if n.text == self.disk || self.dirty.is_some() {
            return;
        }
        if self.raw() != self.disk && self.primed.is_none() {
            return;
        }
        let line = self.line();
        let e = Editor::new(&n.text, 0, line);
        self.disk = e.disk;
        self.f.text = e.f.text;
        self.f.set(e.f.at, false);
        self.begun = self.f.text.clone();
        self.sug = None;
    }

    /* ---------- Laying out ---------- */

    fn make(a: &App, l: &str, state: State, e: f32, w: f32) -> Ln {
        let ln = |kind, pre: usize, pre_w: f32, words: Rc<Words>, top: f32, least: f32| Ln {
            text: l.into(),
            state,
            start: 0,
            y: 0.0,
            h: top + words.h.max(least),
            top,
            kind,
            pre,
            pre_w,
            words,
            wrong: None,
        };
        let all = |ink: u8, bold: bool| vec![Mark { from: 0, to: units(l), ink, bold, ..Default::default() }];
        match state {
            State::Front => {
                let key = if l == "---" { units(l) } else { l.find(':').map_or(0, |i| units(&l[..=i])) };
                let ty = font(e * 0.88).height(1.6).lines(0);
                let m = [Mark { from: 0, to: key, ink: 2, ..Default::default() }];
                return ln(Kind::Front, 0, 0.0, a.g.rich(l, if key > 0 { &m } else { &[] }, ty, w), 0.0, 0.0);
            }
            State::Code => {
                let fence = l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~");
                let ty = font(e * 0.86).mono().height(1.55).lines(0);
                return ln(
                    if fence { Kind::Fence } else { Kind::Code },
                    0,
                    e * 0.9,
                    a.g.rich(l, &all(if fence { 2 } else { 4 }, false), ty, w - e * 1.8),
                    0.0,
                    0.0,
                );
            }
            _ => {}
        }
        let body = font(e).height(1.65).lines(0);
        if l.trim().is_empty() {
            return ln(Kind::Blank, 0, 0.0, a.g.words(l, body, w), 0.0, 0.0);
        }
        let hashes = l.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && l[hashes..].starts_with(' ') {
            let s = [1.9, 1.5, 1.22, 1.05, 1.0, 1.0][hashes - 1];
            let mut m = vec![Mark { from: 0, to: hashes as u32, ink: 2, ..Default::default() }];
            m.extend(inline(l));
            return ln(
                Kind::Head(hashes as u8),
                0,
                0.0,
                a.g.rich(l, &m, font(e * s).weight(600).height(1.3).lines(0).title(), w),
                e * if hashes < 3 { 0.9 } else { 0.5 },
                0.0,
            );
        }
        let (kind, pre, deep) = prefix(l);
        let step = e * 1.65;
        let pre_w = if kind == Kind::Plain {
            0.0
        } else if kind == Kind::Quote {
            e * 1.2
        } else {
            step * (deep + 1) as f32
        };
        let rest = &l[pre..];
        let mut m = inline(rest);
        if kind == Kind::Task(true) {
            m.insert(0, Mark { from: 0, to: units(rest), ink: 2, ..Default::default() });
        }
        if kind == Kind::Quote {
            m.insert(0, Mark { from: 0, to: units(rest), ink: 3, ..Default::default() });
        }
        ln(kind, pre, pre_w, a.g.rich(rest, &m, body, w - pre_w), 0.0, e * 1.65)
    }
    fn lay(&mut self, a: &App) {
        let e = em(a);
        let (x, w) = column(a);
        self.col = (x, w);
        let key = (e.to_bits(), w.to_bits());
        if key != self.key {
            self.key = key;
            self.lines.clear();
        }
        let texts: Vec<&str> = self.f.text.split('\n').collect();
        let n = texts.len();
        let mut front = 0;
        while front < n && front < self.lines.len() && self.lines[front].text == texts[front] {
            front += 1;
        }
        let old_n = self.lines.len();
        let mut back = 0;
        while back < n - front && back < old_n - front && self.lines[old_n - 1 - back].text == texts[n - 1 - back] {
            back += 1;
        }
        if front < n || old_n != n {
            let tail: Vec<Ln> = self.lines.drain(old_n - back..).collect();
            self.lines.truncate(front);
            for t in &texts[front..n - back] {
                self.lines.push(Ln {
                    text: (*t).into(),
                    state: State::Text,
                    start: usize::MAX,
                    y: 0.0,
                    h: 0.0,
                    top: 0.0,
                    kind: Kind::Plain,
                    pre: 0,
                    pre_w: 0.0,
                    words: a.g.words("", font(e), 1.0),
                    wrong: None,
                });
            }
            self.lines.extend(tail);
            self.count = self.f.text.split_whitespace().filter(|w| w.chars().any(|c| c.is_alphanumeric())).count();
        }
        // Code and the facts at the top depend on the lines above, so their state is carried along.
        let (mut front_matter, mut code) =
            (texts.first().is_some_and(|l| l.trim_end() == "---") && texts[1..].iter().any(|l| l.trim_end() == "---"), false);
        let banner = (0.34 * a.g.h).within(110.0 * a.dpi, 460.0 * a.dpi);
        let mut y = banner + e * 2.7;
        let mut start = 0;
        for i in 0..n {
            let l = texts[i];
            let fence = !front_matter && (l.trim_start().starts_with("```") || l.trim_start().starts_with("~~~"));
            let state = if front_matter {
                State::Front
            } else if code || fence {
                State::Code
            } else {
                State::Text
            };
            if fence {
                code = !code;
            }
            if front_matter && i > 0 && l.trim_end() == "---" {
                front_matter = false;
            }
            let k = &mut self.lines[i];
            if k.start == usize::MAX || k.state != state {
                *k = Self::make(a, l, state, e, w);
            }
            k.start = start;
            k.y = y;
            y += k.h;
            start += l.len() + 1;
        }
        self.bottom = y;
    }
    fn at_line(&self, at: usize) -> usize {
        self.lines.partition_point(|l| l.start <= at).saturating_sub(1)
    }
    /// Where the cursor is: from the left, from the top, how high, and its line.
    fn place(&self, a: &App, at: usize) -> (f32, f32, f32, usize) {
        let i = self.at_line(at);
        let l = &self.lines[i];
        let off = at - l.start;
        let x0 = self.col.0;
        if off < l.pre {
            return (x0 + l.pre_w - a.g.wide(" ", font(em(a))), l.y + l.top, em(a) * 1.65, i);
        }
        let (x, y, h) = a.g.caret(&l.words, units(&l.text[l.pre..off]));
        (x0 + l.pre_w + x, l.y + l.top + y, h, i)
    }
    fn hit(&self, a: &App, x: f32, y: f32) -> usize {
        let i = self.lines.partition_point(|l| l.y <= y).saturating_sub(1);
        let l = &self.lines[i];
        let u = a.g.letter_at(&l.words, x - self.col.0 - l.pre_w, (y - l.y - l.top).within(1.0, (l.words.h - 1.0).max(1.0)));
        l.start + l.pre + byte_at(&l.text[l.pre..], u)
    }

    pub fn draw(&mut self, a: &mut App, path: &str) {
        self.tend_names(a);
        self.lay(a);
        let e = em(a);
        let (x, w) = self.col;
        let h = a.g.h;
        self.view = h;
        let off = a.ui.off;
        if let Some(t) = self.dirty {
            if a.t - t > 0.8 && !off {
                self.save(a, path);
            } else {
                a.ui.wake_at(t + 0.82);
            }
        }
        let max = self.bottom + h * 0.45 - h;
        let (cx, cy, ch, _) = self.place(a, self.f.at);
        if self.jump {
            self.jump = false;
            self.follow = false;
            self.scroll.max = max.max(0.0);
            let y = if self.line() < 4 && cy < h * 0.7 { 0.0 } else { (cy - h * 0.4).max(0.0) };
            (self.scroll.to, self.scroll.at) = (y, y);
        }
        if self.follow {
            self.follow = false;
            self.scroll.max = f32::MAX;
            self.scroll.show(cy, cy + ch, h, h * 0.16, h * 0.22);
        }
        let at = self.scroll.step(&mut a.ui, max).round();
        let page = id("page text");
        a.ui.row = 0;
        {
            let s = a.ui.put(&a.g, page, r(x - e * 3.0, 0.0, w + e * 6.0, h), Act::None);
            s.alt = Act::Tell(9200);
            s.mouse_only = true;
        }
        a.g.save();
        a.g.shift(0.0, -at);
        let banner = (0.34 * h).within(110.0 * a.dpi, 460.0 * a.dpi);
        let tt = title_type(a).lines(1);
        let title = a.g.words(stem(path), tt, w);
        let ty = banner + e * 1.2 - title.h;
        a.g.text(&meta(a, path), x, ty - e * 1.2, font((13.0 * a.dpi).max(e * 0.86)), w, white(0.78));
        a.g.say(&title, x - tt.size * 0.03, ty, white(1.0));
        let (sa, sb) = self.f.range();
        let (y0, y1) = (at, at + h);
        let names = a.t - self.typed > 0.7;
        let mut soon = false;
        let now_line = self.at_line(self.f.at);
        let first = self.lines.partition_point(|l| l.y + l.h < y0);
        let mut i = first;
        while i < self.lines.len() && self.lines[i].y < y1 {
            if self.lines[i].wrong.is_none()
                && matches!(self.lines[i].kind, Kind::Plain | Kind::Head(_) | Kind::Dot | Kind::Number | Kind::Task(_) | Kind::Quote)
            {
                if i != now_line || names {
                    let l = &self.lines[i];
                    let t = l.text[l.pre..].to_string();
                    let wrong = a.spell.check(&t, &a.v);
                    self.lines[i].wrong = Some(wrong);
                } else {
                    soon = true;
                }
            }
            let l = &self.lines[i];
            let (lx, ly) = (x + l.pre_w, l.y + l.top);
            let (s, t) = (l.start, l.start + l.text.len());
            match l.kind {
                Kind::Code | Kind::Fence => {
                    let up = i == 0 || !matches!(self.lines[i - 1].kind, Kind::Code | Kind::Fence);
                    let down = self.lines.get(i + 1).is_none_or(|n| !matches!(n.kind, Kind::Code | Kind::Fence));
                    let rad = e * 0.5;
                    a.g.clip(a.g.on_screen(r(x, l.y, w, l.h)));
                    a.g.block(
                        r(x, l.y - if up { 0.0 } else { rad }, w, l.h + if up { 0.0 } else { rad } + if down { 0.0 } else { rad }),
                        rad,
                        white(0.06),
                    );
                    a.g.unclip();
                }
                Kind::Quote => a.g.fill(r(x, l.y, e * 0.17, l.h), white(0.22)),
                _ => {}
            }
            if sa < sb && sb > s && sa <= t {
                let sel = rgba(92, 150, 235, 0.5);
                let c0 = s + l.pre;
                let (f, g) = (sa.within(c0, t), sb.within(c0, t));
                let body = &l.text[l.pre..];
                for b in a.g.places(&l.words, units(&body[..f - c0]), units(&body[..g - c0])) {
                    a.g.block(b.moved(lx, ly), e * 0.12, sel);
                }
                if sb > t {
                    let (cx, cy, ch) = a.g.caret(&l.words, units(body));
                    a.g.block(r(lx + cx, ly + cy, e * 0.35, ch), e * 0.12, sel);
                }
                if sa < c0 && l.pre > 0 {
                    a.g.block(r(x, ly, l.pre_w, e * 1.65), e * 0.12, sel);
                }
            }
            let lh = e * 1.65;
            let bx = lx - lh;
            match l.kind {
                Kind::Dot => {
                    let d = e * 0.3;
                    a.g.dot(bx + e * 0.57, ly + lh / 2.0, d / 2.0, white(0.62));
                }
                Kind::Number => {
                    let n = l.text[..l.pre].trim();
                    let ty = font(e).height(1.65).digits();
                    let nw = a.g.wide(n, ty);
                    a.g.text(n, lx - e * 0.45 - nw, ly, ty, nw + 2.0, white(0.66));
                }
                Kind::Task(on) => {
                    let d = e * 1.075;
                    let b = r(bx, ly + (lh - d) / 2.0, d, d);
                    let key = id(("edit tick", i));
                    let row = a.ui.row;
                    {
                        let s = a.ui.put(&a.g, key, b.grow(e * 0.28), Act::Tell(100_000 + i as u32));
                        s.mouse_only = true;
                    }
                    a.ui.row = row;
                    let hot = a.ui.hot(key);
                    a.tick_mark(b.x, b.y, d, on, hot);
                }
                _ => {}
            }
            a.g.say(&l.words, lx, ly, white(if l.kind == Kind::Front { 0.72 } else { 0.92 }));
            if let Some(list) = &l.wrong
                && !(i == now_line && a.t - self.typed < 0.7)
            {
                for (f, g) in list.iter() {
                    for b in a.g.places(&l.words, *f, *g) {
                        let (y, d) = (
                            ly + (b.y / lh).round() * lh + if matches!(l.kind, Kind::Head(_)) { b.h * 0.86 } else { lh * 0.5 + e * 0.56 },
                            e * 0.13,
                        );
                        let mut dx = lx + b.x + d;
                        while dx < lx + b.right() - d {
                            a.g.dot(dx, y, d * 0.42, rgba(255, 138, 128, 0.85));
                            dx += d * 1.55;
                        }
                    }
                }
            }
            i += 1;
        }
        if soon {
            a.ui.wake_at(self.typed + 0.72);
        }
        if !off {
            let high = (e * 1.32).min(ch.max(e * 1.1));
            a.caret(self.f.blink.max(self.typed), r(cx, cy + (ch - high) / 2.0, 0.0, high));
        }
        a.g.restore();
        if let Some(s) = &self.sug {
            let k = a.px();
            let ih = 38.0 * k;
            let pw = 340.0 * k;
            let ph = s.list.len() as f32 * ih + 12.0 * k;
            let py = cy - at + ch + 6.0 * k;
            let py = if py + ph > h - 12.0 * k { cy - at - ph - 6.0 * k } else { py };
            let b = r(cx.min(a.g.w - pw - 16.0 * k), py, pw, ph);
            a.panel(b, 13.0 * k);
            a.ui.row = 0;
            for (i, (name, about)) in s.list.iter().enumerate() {
                let c = r(b.x + 6.0 * k, b.y + 6.0 * k + i as f32 * ih, pw - 12.0 * k, ih);
                let key = id(("suggest", i));
                a.ui.put(&a.g, key, c, Act::Tell(9100 + i as u32)).mouse_only = true;
                if i == s.at || a.ui.hot(key) {
                    a.g.block(c, 8.0 * k, white(0.17));
                }
                let aw = a.g.wide(about, font(13.0 * k));
                a.g.text(name, c.x + 12.0 * k, c.cy() - 10.5 * k, font(15.5 * k), c.w - aw - 36.0 * k, white(1.0));
                a.g.text(about, c.right() - aw - 12.0 * k, c.cy() - 9.0 * k, font(13.0 * k), aw + 2.0, QUIET);
            }
        }
    }

    /* ---------- Typing ---------- */

    /// The start and end of the lines that are selected.
    fn block(&self) -> (usize, usize) {
        let (a, b) = self.f.range();
        let b = if b > a && self.f.text[..b].ends_with('\n') { b - 1 } else { b };
        (self.f.line_start(a), self.f.line_end(b))
    }
    /// Changes every selected line.
    fn each(&mut self, a: &App, f: impl Fn(&str) -> String) {
        let (s, t) = self.block();
        let old = self.f.text[s..t].to_string();
        let new = old.split('\n').map(f).collect::<Vec<_>>().join("\n");
        if new == old {
            return;
        }
        let (one, off) = (!old.contains('\n'), self.f.at - s);
        let end = s + new.len();
        let at = if one { (off as i64 + new.len() as i64 - old.len() as i64).within(0, new.len() as i64) as usize + s } else { end };
        self.f.swap(s, t, &new, at);
        if !one {
            self.f.from = s;
        }
        self.touch(a);
    }
    fn wrap(&mut self, a: &App, m: &str) {
        let (mut s, mut t) = self.f.range();
        if s == t {
            let on = |c: char| c.is_alphanumeric() || c == '\'' || c == '-';
            s = self.f.text[..s].trim_end_matches(on).len();
            t = self.f.text.len() - self.f.text[t..].trim_start_matches(on).len();
        }
        let l = m.len();
        let text = &self.f.text;
        let sel = text[s..t].to_string();
        if text[..s].ends_with(m) && text[t..].starts_with(m) && !sel.is_empty() {
            self.f.swap(s - l, t + l, &sel, t - l);
            self.f.from = s - l;
        } else if sel.len() > 2 * l && sel.starts_with(m) && sel.ends_with(m) {
            let i = sel[l..sel.len() - l].to_string();
            self.f.swap(s, t, &i, s + i.len());
            self.f.from = s;
        } else {
            self.f.swap(s, t, &format!("{m}{sel}{m}"), t + l);
            self.f.from = if sel.is_empty() { t + l } else { s + l };
        }
        self.touch(a);
    }
    fn todo(&mut self, a: &mut App) {
        let done = std::cell::Cell::new(0);
        self.each(a, |l| {
            let (k, n, _) = prefix(l);
            let ws = l.len() - l.trim_start_matches([' ', '\t']).len();
            match k {
                Kind::Task(false) => {
                    done.set(1);
                    let i = l.find("[ ]").unwrap();
                    format!("{}[x]{}", &l[..i], &l[i + 3..])
                }
                Kind::Task(true) => {
                    done.set(2);
                    let i = l.find('[').unwrap();
                    format!("{}[ ]{}", &l[..i], &l[i + 3..])
                }
                Kind::Dot | Kind::Number => format!("{}- [ ] {}", &l[..ws], &l[n..]),
                _ => format!("{}- [ ] {}", &l[..ws], &l[ws..]),
            }
        });
        if done.get() > 0 {
            a.sound(if done.get() == 1 { Sound::Tick } else { Sound::Untick });
        }
    }
    /// A new line goes on with the list you're in. In an empty item it ends the list.
    fn enter(&mut self, a: &App) {
        let s = self.f.line_start(self.f.at);
        let l = self.f.text[s..self.f.line_end(self.f.at)].to_string();
        let (k, n, _) = prefix(&l);
        let front = self.lines.get(self.at_line(self.f.at)).is_some_and(|x| matches!(x.state, State::Front | State::Code));
        if k == Kind::Plain || front || self.f.at < s + n {
            self.f.put("\n");
            return self.touch(a);
        }
        if l[n..].trim().is_empty() && self.f.at == self.f.from {
            let ws = l.len() - l.trim_start_matches([' ', '\t']).len();
            let new = if ws > 0 {
                let cut = if l.starts_with('\t') { 1 } else { ws.min(4) };
                l[cut..].to_string()
            } else {
                String::new()
            };
            let end = s + l.len();
            self.f.swap(s, end, &new, s + new.len());
            return self.touch(a);
        }
        let ws = &l[..l.len() - l.trim_start_matches([' ', '\t']).len()];
        let next = match k {
            Kind::Number => {
                let d: String = l[ws.len()..].chars().take_while(|c| c.is_ascii_digit()).collect();
                let sign = &l[ws.len() + d.len()..ws.len() + d.len() + 1];
                format!("{ws}{}{sign} ", d.parse::<u64>().unwrap_or(0) + 1)
            }
            Kind::Task(_) => format!("{ws}{} [ ] ", &l[ws.len()..ws.len() + 1]),
            _ => l[..n].to_string(),
        };
        self.f.put(&format!("\n{next}"));
        self.touch(a);
    }
    fn indent(&mut self, a: &App, more: bool) -> bool {
        let (s, t) = self.block();
        if !self.f.text[s..t].split('\n').any(|l| !matches!(prefix(l).0, Kind::Plain | Kind::Quote)) {
            return false;
        }
        self.each(a, |l| {
            if more {
                format!("\t{l}")
            } else if let Some(r) = l.strip_prefix('\t') {
                r.into()
            } else {
                l[l.len() - l.trim_start_matches(' ').len().max(l.len().saturating_sub(4))..].to_string()
            }
        });
        true
    }
    fn move_lines(&mut self, a: &App, d: i32) {
        let (s, t) = self.block();
        let text = self.f.text.clone();
        let (off, from) = (self.f.at - s, self.f.from.max(s) - s);
        if d < 0 {
            if s == 0 {
                return;
            }
            let p = self.f.line_start(s - 1);
            let new = format!("{}\n{}", &text[s..t], &text[p..s - 1]);
            self.f.swap(p, t, &new, p + off);
            self.f.from = p + from;
        } else {
            if t >= text.len() {
                return;
            }
            let q = self.f.line_end(t + 1);
            let new = format!("{}\n{}", &text[t + 1..q], &text[s..t]);
            let at = s + (q - t);
            self.f.swap(s, q, &new, at + off);
            self.f.from = at + from;
        }
        self.touch(a);
    }
    /// The cursor never stands inside "- [ ] ", it jumps over it.
    fn snap(&mut self, was: usize) {
        let s = self.f.line_start(self.f.at);
        let l = &self.f.text[s..self.f.line_end(self.f.at)];
        let (k, n, _) = prefix(l);
        let off = self.f.at - s;
        if k == Kind::Plain || off >= n || self.lines.get(self.at_line(self.f.at)).is_some_and(|x| x.state != State::Text) {
            return;
        }
        let to = if self.f.at < was && was == s + n && s > 0 { s - 1 } else { s + n };
        let same = self.f.from == self.f.at;
        self.f.at = to;
        if same {
            self.f.from = to;
        }
    }
    fn suggest(&mut self, a: &App, path: &str) {
        let s = self.f.line_start(self.f.at);
        let l = &self.f.text[s..self.f.at];
        self.sug = None;
        let Some(i) = l.rfind("[[") else { return };
        let q = &l[i + 2..];
        if q.contains("]]") || q.contains('|') || q.contains('#') || q.len() > 60 {
            return;
        }
        let low = fold(q);
        let mut l2: Vec<(f32, String, String)> =
            a.v.notes
                .keys()
                .filter(|p| *p != path && !p.starts_with("Templates/"))
                .filter_map(|p| {
                    let n = stem(p);
                    let score = if low.is_empty() {
                        a.facts.recent.iter().position(|r| r == p).map_or(0.0, |i| 1.0 / (i + 1) as f32)
                    } else {
                        rate(&fold(n), &low)
                    };
                    (score > 0.0).then(|| (score, n.to_string(), a.note_item(p).label))
                })
                .collect();
        l2.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.len().cmp(&b.1.len())));
        l2.truncate(7);
        if l2.iter().any(|x| x.1 == q) && l2.len() == 1 {
            return;
        }
        if !l2.is_empty() {
            self.sug = Some(Suggest { from: s + i + 2, list: l2.into_iter().map(|x| (x.1, x.2)).collect(), at: 0 });
        }
    }
    pub fn accept(&mut self, a: &mut App, i: usize) {
        let Some(s) = self.sug.take() else { return };
        let Some((name, _)) = s.list.get(i) else { return };
        if s.from > self.f.at || !self.f.text.is_char_boundary(s.from) {
            return;
        }
        let end = if self.f.text[self.f.at..].starts_with("]]") { self.f.at + 2 } else { self.f.at };
        let t = format!("{name}]]");
        self.f.swap(s.from, end, &t, s.from + t.len());
        a.sound(Sound::Choose);
        self.touch(a);
    }
    pub fn back(&mut self) -> bool {
        self.sug.take().is_some() || self.calm.take().is_some()
    }
    fn how_many(&self) -> usize {
        self.f.text.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count()
    }
    /// Only your words, with soft keys and a goal; and back again.
    pub fn calm_toggle(&mut self, a: &mut App) {
        self.calm = match self.calm {
            Some(_) => None,
            None => {
                a.s.add("writing mode");
                Some(self.how_many())
            }
        };
        self.follow = true;
        a.sound(Sound::Section);
    }
    /// How far you are with the words you set out to write.
    pub fn draw_goal(&self, a: &mut App) {
        let Some(from) = self.calm else { return };
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        let goal = if a.s.word_goal == 0 { 300 } else { a.s.word_goal } as usize;
        let written = self.how_many().saturating_sub(from);
        let done = (written as f32 / goal as f32).min(1.0);
        let wide = (220.0 * u).max(160.0 * a.dpi);
        let b = r((w - wide) / 2.0, h - a.m(46.0, 64.0), wide, a.m(34.0, 48.0));
        let key = id("word goal");
        a.ui.row = 9;
        let s = a.ui.put(
            &a.g,
            key,
            b,
            act(|a| {
                a.s.word_goal = match a.s.word_goal {
                    0 => 500,
                    500 => 1000,
                    1000 => 100,
                    100 => 0,
                    _ => 0,
                };
                a.s.dirty = true;
                a.sound(Sound::Tick);
            }),
        );
        s.mouse_only = true;
        let text = if done >= 1.0 { format!("{written} words. Goal reached") } else { format!("{written} of {goal} words") };
        let t = a.g.words(&text, font(a.m(12.0, 17.0)).lines(1), w);
        a.g.say(&t, (w - t.w) / 2.0, b.y, white(if done >= 1.0 { 0.95 } else { 0.55 }));
        let bar = r(b.x, b.bottom() - 6.0 * u, b.w, 3.0 * u);
        a.g.block(bar, 1.5 * u, white(0.12));
        if done > 0.0 {
            a.g.block(r(bar.x, bar.y, bar.w * done, bar.h), 1.5 * u, accent(1.0));
        }
    }
    pub fn text(&mut self, a: &mut App, path: &str, t: &str) {
        if self.calm.is_some() {
            a.audio.softer = 1.0;
            a.audio.tap();
        }
        self.f.put(t);
        self.f.blink = a.t;
        self.touch(a);
        self.suggest(a, path);
    }
    fn paste(&mut self, a: &mut App, path: &str, cleaned: bool) {
        if let Some(b) = a.os.paste_picture() {
            let name = format!("Pasted {} {}.png", iso(a.now), clock(a.now).replace(':', "."));
            if let Some(p) = a.put_in(&b, &name, stem(path)) {
                self.insert_line(a, &format!("![[{}]]", last(&p)));
            }
            return;
        }
        let mut t = a.os.paste();
        if cleaned {
            t = crate::tidy::clean(&t);
        }
        if t.is_empty() {
            return;
        }
        let sel = self.f.chosen().to_string();
        let one = t.trim();
        if !sel.is_empty()
            && !sel.contains('\n')
            && (one.starts_with("http://") || one.starts_with("https://"))
            && !one.contains(char::is_whitespace)
        {
            self.f.put(&format!("[{sel}]({one})"));
        } else if sel.is_empty()
            && let Some(url) = crate::tidy::lone_url(one)
        {
            // The address goes in at once, and gets the page's name when it's known.
            self.f.put(url);
            self.naming.push((url.to_string(), crate::tidy::name_later(url, a.wake.clone(), a.testing)));
        } else {
            self.f.put(&t);
        }
        self.touch(a);
    }
    fn tend_names(&mut self, a: &mut App) {
        let mut done = vec![];
        self.naming.retain(|(url, got)| match got.try_recv() {
            Ok(Some(title)) => {
                done.push((url.clone(), title));
                false
            }
            Ok(None) | Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
            Err(_) => true,
        });
        for (url, title) in done {
            // Only if the address is still there by itself.
            let Some(i) = self.f.text.find(&url) else { continue };
            let after = self.f.text[i + url.len()..].chars().next();
            if self.f.text[..i].ends_with(['(', '<']) || after.is_some_and(|c| !c.is_whitespace()) {
                continue;
            }
            let (at, link) = (self.f.at, format!("[{title}]({url})"));
            (self.f.from, self.f.at) = (i, i + url.len());
            self.f.put(&link);
            if at <= i {
                (self.f.at, self.f.from) = (at, at);
            } else if at > i + url.len() {
                let moved = at + link.len() - url.len();
                (self.f.at, self.f.from) = (moved, moved);
            }
            self.touch(a);
        }
    }
    pub fn insert_line(&mut self, a: &mut App, l: &str) {
        let s = self.f.line_start(self.f.at);
        let e = self.f.line_end(self.f.at);
        if self.f.text[s..e].trim().is_empty() {
            self.f.swap(s, e, &format!("{l}\n"), s + l.len() + 1);
        } else {
            self.f.swap(e, e, &format!("\n\n{l}\n"), e + l.len() + 3);
        }
        self.touch(a);
    }
    pub fn put_pictures(&mut self, a: &mut App, path: &str, files: &[String]) {
        for f in files {
            if let Some(p) = a.copy_in(f, stem(path)) {
                self.insert_line(a, &format!("![[{}]]", last(&p)));
            }
        }
    }
    pub fn key(&mut self, a: &mut App, path: &str, p: Press) -> bool {
        self.lay(a);
        let was = self.f.at;
        self.f.blink = a.t;
        if let Some(s) = &mut self.sug {
            match p.key {
                Key::Up | Key::Down => {
                    let n = s.list.len() as i32;
                    s.at = (s.at as i32 + if p.key == Key::Up { -1 } else { 1 }).rem_euclid(n) as usize;
                    a.sound(Sound::Move);
                    return true;
                }
                Key::Enter | Key::Tab => {
                    let i = s.at;
                    self.accept(a, i);
                    return true;
                }
                _ => {}
            }
        }
        if self.calm.is_some() && matches!(p.key, Key::Enter | Key::Back | Key::Delete) {
            a.audio.tap();
        }
        match p.key {
            Key::Char('w') if p.ctrl && p.shift => self.calm_toggle(a),
            Key::Char('d') if p.ctrl && p.shift => {
                self.save(a, path);
                a.open_sketch(Some(path.into()));
            }
            Key::Enter if p.ctrl => self.todo(a),
            Key::Char('l') if p.ctrl => self.todo(a),
            Key::Enter if p.shift => {
                self.f.put("\n");
                self.touch(a);
            }
            Key::Enter => self.enter(a),
            Key::Tab => {
                if !self.indent(a, !p.shift) {
                    a.sound(Sound::End);
                }
            }
            Key::Up | Key::Down if p.alt => self.move_lines(a, if p.key == Key::Up { -1 } else { 1 }),
            Key::Char('b') if p.ctrl => self.wrap(a, "**"),
            Key::Char('i') if p.ctrl => self.wrap(a, "*"),
            Key::Char('s') if p.ctrl => {
                self.save(a, path);
                a.sound(Sound::Saved);
            }
            Key::Char('v') if p.ctrl => self.paste(a, path, p.shift),
            Key::Char('k') if p.ctrl => {
                let s = self.f.chosen().to_string();
                self.f.put(&format!("[[{s}"));
                self.touch(a);
                self.suggest(a, path);
            }
            Key::Char('+' | '=') if p.ctrl => a.text_size(10),
            Key::Char('-') if p.ctrl => a.text_size(-10),
            Key::Char('0') if p.ctrl => a.text_size(100 - a.s.text as i32),
            Key::Home | Key::End if !p.ctrl => {
                let (_, cy, ch, i) = self.place(a, self.f.at);
                let l = &self.lines[i];
                let to = if p.key == Key::Home {
                    let u = a.g.letter_at(&l.words, 0.0, cy + ch / 2.0 - l.y - l.top);
                    l.start + l.pre + byte_at(&l.text[l.pre..], u)
                } else {
                    let mut t = l.start + l.pre + byte_at(&l.text[l.pre..], a.g.letter_at(&l.words, 1e5, cy + ch / 2.0 - l.y - l.top));
                    let last = l.start + l.text.len();
                    if t < last && self.f.text[..t].ends_with(' ') {
                        t -= 1;
                    }
                    t
                };
                self.f.set(to, p.shift);
                self.sug = None;
                self.follow = true;
            }
            Key::Back
                if !p.ctrl && self.f.at == self.f.from && {
                    let s = self.f.line_start(self.f.at);
                    let (k, n, _) = prefix(&self.f.text[s..self.f.line_end(self.f.at)]);
                    k != Kind::Plain && self.f.at == s + n && self.lines[self.at_line(s)].state == State::Text
                } =>
            {
                let s = self.f.line_start(self.f.at);
                if !(self.f.text[s..].starts_with(['\t', ' ']) && self.indent(a, false)) {
                    let e = self.f.at;
                    self.f.swap(s, e, "", s);
                    self.touch(a);
                }
            }
            _ => match self.f.key(p, &mut a.os, a.t) {
                Did::Changed => {
                    self.touch(a);
                    self.suggest(a, path);
                }
                Did::Moved => {
                    self.snap(was);
                    self.follow = true;
                    self.sug = None;
                }
                Did::Line(d, sel) => {
                    self.sug = None;
                    let (cx, _, _, _) = self.place(a, self.f.at);
                    let goal = self.f.goal.unwrap_or(cx);
                    for _ in 0..d.abs() {
                        let (_, cy, ch, i) = self.place(a, self.f.at);
                        let l = &self.lines[i];
                        let rows_end = l.y + l.top + l.words.h;
                        let y = if d > 0 {
                            if cy + ch >= rows_end - 2.0 { l.y + l.h + 1.0 } else { cy + ch + 2.0 }
                        } else if cy <= l.y + l.top + 2.0 {
                            l.y - 1.0
                        } else {
                            cy - 2.0
                        };
                        if y < self.lines[0].y {
                            self.f.set(0, sel);
                            break;
                        }
                        if y > self.bottom {
                            let n = self.f.text.len();
                            self.f.set(n, sel);
                            break;
                        }
                        let to = self.hit(a, goal, y);
                        self.f.set(to, sel);
                    }
                    self.f.goal = Some(goal);
                    self.follow = true;
                }
                Did::Nothing => {
                    return matches!(p.key, Key::Left | Key::Right | Key::Back | Key::Delete)
                        || (matches!(p.key, Key::Char(_) | Key::Space) && !p.ctrl && !p.alt);
                }
                Did::Enter => return true,
            },
        }
        true
    }
    pub fn mouse(&mut self, a: &mut App, path: &str, m: Mouse) -> bool {
        let at = self.scroll.at;
        if self.lines.is_empty() {
            return false;
        }
        if self.pull || !matches!(m, Mouse::Move(..)) {
            self.lay(a);
        }
        match m {
            Mouse::Down(x, y) => {
                let Some(s) = a.ui.under(x, y) else { return false };
                if s.id != id("page text") {
                    return false;
                }
                self.sug = None;
                let k = a.px();
                let near = a.t - self.clicked.0 < 0.4 && (self.clicked.1 - x).abs() + (self.clicked.2 - y).abs() < 6.0 * k;
                let n = if near { self.clicked.3 % 3 + 1 } else { 1 };
                self.clicked = (a.t, x, y, n);
                let to = self.hit(a, x, y + at);
                self.f.blink = a.t;
                match n {
                    1 => {
                        self.f.set(to, false);
                        self.pull = true;
                    }
                    2 => self.f.word(to),
                    _ => {
                        let (s, e) = (self.f.line_start(to), self.f.line_end(to));
                        self.f.from = s;
                        self.f.at = e;
                    }
                }
                let _ = path;
                true
            }
            Mouse::Move(x, y) => {
                if !self.pull {
                    return false;
                }
                let to = self.hit(a, x, y + at);
                self.f.set(to, true);
                self.f.blink = a.t;
                if y < 40.0 {
                    self.scroll.by(-20.0);
                } else if y > a.g.h - 40.0 {
                    self.scroll.by(20.0);
                }
                true
            }
            Mouse::Up(..) => {
                let p = std::mem::take(&mut self.pull);
                if p {
                    a.ui.held = 0;
                }
                p
            }
        }
    }
    /// A to-do's circle was clicked.
    pub fn tick(&mut self, a: &mut App, line: usize) {
        self.lay(a);
        let Some(l) = self.lines.get(line) else { return };
        let Some(i) = l.text.find('[') else { return };
        let (s, on) = (l.start + i + 1, matches!(l.kind, Kind::Task(true)));
        let at = self.f.at;
        self.f.swap(s, s + 1, if on { " " } else { "x" }, at);
        a.sound(if on { Sound::Untick } else { Sound::Tick });
        self.touch(a);
    }
    /// The menu under the right mouse button: better spellings, cutting and pasting.
    pub fn menu(&mut self, a: &mut App) {
        self.lay(a);
        let (x, y) = a.ui.mouse();
        let at = self.hit(a, x, y + self.scroll.at);
        let (s, t) = self.f.range();
        if at < s || at > t || s == t {
            self.f.set(at, false);
        }
        let mut o = Options::new("", r(x, y, 1.0, 1.0));
        let i = self.at_line(at);
        let l = &self.lines[i];
        let u = units(&l.text[l.pre..(at - l.start).max(l.pre)]);
        if let Some((f, g)) = l.wrong.as_ref().and_then(|w| w.iter().find(|w| w.0 <= u && u <= w.1).copied()) {
            let body = &l.text[l.pre..];
            let (bf, bg) = (byte_at(body, f), byte_at(body, g));
            let word = body[bf..bg].to_string();
            let (from, to) = (l.start + l.pre + bf, l.start + l.pre + bg);
            for b in a.spell.better(&word) {
                let (w, old) = (b.clone(), word.clone());
                o.add("check", &b, move |a| {
                    a.in_editor({
                        let (w, old) = (w.clone(), old.clone());
                        move |e, a| {
                            if e.f.text.get(from..to) == Some(old.as_str()) {
                                e.f.swap(from, to, &w, from + w.len());
                                e.touch(a);
                            }
                        }
                    })
                });
            }
            let w = word.clone();
            o.add("book-open", "Learn this word", move |a| {
                a.spell.learn(&w);
                a.s.words = a.spell.learned.clone();
                a.s.dirty = true;
                a.in_editor(|e, _| {
                    for l in &mut e.lines {
                        l.wrong = None;
                    }
                });
            });
            o.gap();
        }
        if s != t {
            o.add("scissors", "Cut", |a| {
                a.in_editor(|e, a| {
                    let k = Press { ctrl: true, ..Press::of(Key::Char('x')) };
                    e.f.key(k, &mut a.os, a.t);
                    e.touch(a);
                })
            });
            o.add("copy", "Copy", |a| {
                a.in_editor(|e, a| {
                    a.os.copy(e.f.chosen());
                })
            });
        }
        o.add("eye", if self.calm.is_some() { "Leave writing mode" } else { "Writing mode" }, |a| a.in_editor(|e, a| e.calm_toggle(a)));
        o.add("pencil", "Sketch here…", |a| {
            a.in_editor_at(|e, a, p| {
                e.save(a, p);
                a.open_sketch(Some(p.into()));
            })
        });
        o.add("clipboard-paste", "Paste", |a| a.in_editor_at(|e, a, p| e.paste(a, p, false)));
        o.add("wand-sparkles", "Paste cleaned up", |a| a.in_editor_at(|e, a, p| e.paste(a, p, true)));
        o.gap();
        o.add("bold", "Bold", |a| a.in_editor(|e, a| e.wrap(a, "**")));
        o.add("circle-check", "To-do", |a| a.in_editor(|e, a| e.todo(a)));
        o.add("link", "Link to a note", |a| {
            a.in_editor_at(|e, a, p| {
                let s = e.f.chosen().to_string();
                e.f.put(&format!("[[{s}"));
                e.touch(a);
                e.suggest(a, p);
            })
        });
        o.add("type", "Change the text…", |a| a.text_menu());
        a.open(o);
    }

    /// One of the text jobs, on what's chosen or, with nothing chosen, on the note below its properties.
    fn text_job(&mut self, a: &mut App, job: Job) {
        let (mut s, mut t) = self.f.range();
        if s == t {
            let all = &self.f.text;
            s = all.strip_prefix("---\n").and_then(|rest| rest.find("\n---\n").map(|i| i + 9)).unwrap_or(0);
            t = all.len();
        } else if !matches!(job, Job::Upper | Job::Lower | Job::Title | Job::Quotes) {
            // Jobs that work line by line take whole lines.
            s = self.f.line_start(s);
            t = self.f.line_end(t);
        }
        let old = self.f.text[s..t].to_string();
        let new = crate::more::text::run(job, &old);
        if new == old {
            a.toasts.plain("Nothing to change there.");
            return a.sound(Sound::End);
        }
        self.f.swap(s, t, &new, s + new.len());
        self.touch(a);
        a.sound(Sound::Saved);
    }
    fn count_words(&self, a: &mut App) {
        let (s, t) = self.f.range();
        let part = if s == t { self.f.text.as_str() } else { self.f.chosen() };
        a.toasts.plain(crate::more::text::counted(part));
    }
    fn insert_date(&mut self, a: &mut App) {
        let today = iso(a.now);
        self.f.put(&today);
        self.touch(a);
    }
}
impl App {
    /// Changes to the text being written.
    pub fn text_menu(&mut self) {
        let k = self.px();
        let mut o = Options::new("Change the text", r(self.g.w / 2.0, 110.0 * k, 1.0, 1.0));
        for (job, label, icon) in crate::more::text::JOBS {
            o.add(icon, label, move |a| a.in_editor(move |e, a| e.text_job(a, job)));
        }
        o.gap();
        o.add("hash", "Count the words", |a| a.in_editor(|e, a| e.count_words(a)));
        o.add("calendar", "Insert today's date", |a| a.in_editor(|e, a| e.insert_date(a)));
        self.open(o);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn parts(s: &str) -> Vec<(String, Mark)> {
        let u: Vec<u16> = s.encode_utf16().collect();
        inline(s).into_iter().map(|m| (String::from_utf16_lossy(&u[m.from as usize..m.to as usize]), m)).collect()
    }
    #[test]
    fn marks() {
        let p = parts("a **bold** and *thin* `x` [[Old Town|there]] é ~~no~~");
        let has = |t: &str, f: &dyn Fn(&Mark) -> bool| p.iter().any(|x| x.0 == t && f(&x.1));
        assert!(has("bold", &|m| m.bold));
        assert!(has("thin", &|m| m.italic));
        assert!(has("x", &|m| m.mono));
        assert!(has("there", &|m| m.ink == 1));
        assert!(has("no", &|m| m.strike));
        assert!(parts("2 * 3 * 4 and snake_case_name").is_empty());
    }
    #[test]
    fn prefixes() {
        assert_eq!(prefix("- [ ] do"), (Kind::Task(false), 6, 0));
        assert_eq!(prefix("\t- [x] do"), (Kind::Task(true), 7, 1));
        assert_eq!(prefix("12. do"), (Kind::Number, 4, 0));
        assert_eq!(prefix("- "), (Kind::Dot, 2, 0));
        assert_eq!(prefix("a - b").0, Kind::Plain);
    }
    #[test]
    fn room() {
        let mut e = Editor::new("A\n\n## One\n\n## Two\n\n", 0, 0);
        e.make_room(3);
        assert_eq!(e.f.text, "A\n\n## One\n\n\n\n## Two\n\n".replace("\n\n\n\n", "\n\n\n\n"));
        assert_eq!(&e.f.text[..e.f.at], "A\n\n## One\n\n");
        let mut e = Editor::new("Hi\n", 0, 0);
        e.make_room(usize::MAX);
        assert_eq!((e.f.text.as_str(), e.f.at), ("Hi\n\n", 4));
        let mut e = Editor::new("## Next\n\n- [ ] \n\n## Notes\n", 0, 0);
        e.make_room(1);
        assert_eq!(&e.f.text[..e.f.at], "## Next\n\n- [ ] ");
    }
}
