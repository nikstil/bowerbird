//! A note: reading it, with everything in it you can press. Writing in it is in editor.rs.
use crate::typing::Writes;
use crate::{
    app::*,
    base::*,
    editor::Editor,
    gfx::*,
    md::{self, Block, Bullet},
    pics::*,
    sounds::Sound,
    ui::*,
    vault::*,
};
use std::{rc::Rc, sync::Arc};

pub enum Look2 {
    Words(Rc<Words>, Colour),
    Fill(f32, Colour),
    Glass(f32),
    Edge(f32, f32, Colour),
    Picture(Src),
    Icon(&'static str, Colour),
    /// Done or not, and the button it belongs to.
    Tick(bool, usize),
    Dot(Colour),
}
pub struct Part {
    pub r: R,
    pub what: Look2,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    Link(String),
    Tick(usize),
    Todo(Todo),
    TickOther(Todo),
    Picture(String),
    File(String),
    Copy(String),
    Write(usize),
    Note(String),
    Shelf(String),
}
pub struct Target {
    pub boxes: Vec<R>,
    pub to: To,
    /// It shows a plate under the pointer.
    pub plate: bool,
    pub radius: f32,
}
/// A note laid out for the window it's in.
#[derive(Default)]
pub struct Laid {
    pub parts: Vec<Part>,
    pub targets: Vec<Target>,
    /// Each part's line in the file, and where it starts.
    pub lines: Vec<(usize, f32)>,
    pub heads: Vec<(usize, f32, String)>,
    pub h: f32,
    title_end: f32,
}
pub struct NotePage {
    pub path: String,
    note: Option<Arc<Note>>,
    laid: Laid,
    key: u64,
    pub scroll: Scroll,
    /// Where to go when it's laid out: a line, and whether it's a jump you asked for.
    go: Option<(f32, bool)>,
    pub ed: Option<Editor>,
    begun: bool,
    bar: f64,
    flash: Option<(usize, f64)>,
    renewed: u64,
}

/// The size of text in notes.
pub fn em(a: &App) -> f32 {
    let d = a.dpi;
    (10.0 * d + 0.0055 * a.g.w).within(16.0 * d, 27.0 * d) * a.s.text as f32 / 100.0
}
/// Where the text column is: from the left, and how wide.
pub fn column(a: &App) -> (f32, f32) {
    let w = (em(a) * 45.0).min(a.g.w - 2.0 * (a.g.w * 0.05).max(20.0 * a.dpi));
    (((a.g.w - w) / 2.0).round(), w.round())
}
/// The words above a note's name.
pub fn meta(a: &App, path: &str) -> String {
    let i = a.note_item(path);
    let mut m = vec![];
    if !i.label.is_empty() {
        m.push(i.label.clone());
    } else if !i.section.is_empty() && !i.index {
        m.push(i.section.clone());
    }
    if let Some(n) = a.v.note(path) {
        m.push(format!("Edited {}", time_ago(n.time, a.now)));
        if n.open() > 0 {
            m.push(amount(n.open(), "open to-do"));
        }
    }
    m.join("   ·   ")
}

/// Puts a note together, one block under the other.
struct Pen<'a> {
    a: &'a mut App,
    path: &'a str,
    em: f32,
    x: f32,
    w: f32,
    y: f32,
    o: Laid,
}
impl Pen<'_> {
    fn part(&mut self, r: R, what: Look2) {
        self.o.parts.push(Part { r, what });
    }
    fn target(&mut self, boxes: Vec<R>, to: To, plate: bool, radius: f32) -> usize {
        self.o.targets.push(Target { boxes, to, plate, radius });
        self.o.targets.len() - 1
    }
    fn known(&self, to: &str) -> bool {
        to.contains("://") || to.starts_with("mailto:") || to.starts_with('#') || self.a.v.linked(to, self.path).is_some()
    }
    /// Text with its links. Returns how high it is.
    fn text(&mut self, t: &md::Text, ty: Type, x: f32, y: f32, w: f32, c: Colour) -> f32 {
        let mut marks = t.marks.clone();
        for l in &t.links {
            if !self.known(&l.2) {
                for m in &mut marks {
                    if m.from >= l.0 && m.to <= l.1 {
                        m.ink = 3;
                        m.line = true;
                    }
                }
            }
        }
        let words = self.a.g.rich(&t.text, &marks, ty, w);
        let e = ty.size;
        for (f, to, kind) in &t.backs {
            let high = ty.size * ty.height;
            for b in self.a.g.places(&words, *f, *to) {
                let h = e * 1.36;
                let out = e * if *kind == 0 { 0.13 } else { 0.24 };
                let b = r(x + b.x - out, y + (b.y / high).round() * high + (high - h) / 2.0, b.w + out * 2.0, h);
                self.part(
                    b,
                    Look2::Fill(
                        e * 0.26,
                        match kind {
                            0 => white(0.09),
                            1 => rgba(255, 214, 92, 0.26),
                            _ => rgba(156, 203, 255, 0.14),
                        },
                    ),
                );
            }
        }
        for (f, to, link) in &t.links {
            let boxes = self.a.g.places(&words, *f, *to).into_iter().map(|b| b.moved(x, y)).collect();
            self.target(boxes, To::Link(link.clone()), false, e * 0.25);
        }
        let h = words.h;
        self.part(r(x, y, words.w, h), Look2::Words(words, c));
        h
    }
    fn plain(&mut self, t: &str, ty: Type, x: f32, y: f32, w: f32, c: Colour) -> f32 {
        let words = self.a.g.words(t, ty, w);
        let h = words.h;
        self.part(r(x, y, words.w, h), Look2::Words(words, c));
        h
    }
    /// One line that leads somewhere: an icon, a name and something about it.
    fn row(&mut self, icon: &'static str, title: &str, about: &str, x: f32, w: f32, to: To) {
        let e = self.em;
        let b = r(x, self.y, w, e * 3.0);
        self.target(vec![b], to, true, e * 0.6);
        let at = self.o.parts.len();
        self.part(b, Look2::Fill(e * 0.6, white(0.07)));
        let _ = at;
        self.part(r(x + e * 0.9, self.y + e * 0.9, e * 1.2, e * 1.2), Look2::Icon(icon, white(0.95)));
        let ty = font(e).lines(1).height(1.35);
        let aw = if about.is_empty() { 0.0 } else { self.a.g.wide(about, font(e * 0.86)) + e };
        let ty_h = e * 1.35;
        self.plain(title, ty, x + e * 2.7, self.y + (b.h - ty_h) / 2.0, w - e * 3.6 - aw, white(0.95));
        if aw > 0.0 {
            self.plain(about, font(e * 0.86).lines(1), x + w - aw, self.y + (b.h - e * 0.86 * 1.33) / 2.0, aw, QUIET);
        }
        self.y += b.h;
    }
    /// To-dos from other notes.
    fn todos(&mut self, list: Vec<Todo>) {
        let e = self.em;
        if list.is_empty() {
            self.y += self.plain("Nothing open.", font(e).height(1.65).lines(0), self.x, self.y, self.w, QUIET);
            return;
        }
        let now = self.a.now;
        for t in list {
            let (x, y, w) = (self.x, self.y, self.w);
            let b = r(x, y, w, e * 2.5);
            self.target(vec![b], To::Todo(t.clone()), true, e * 0.55);
            let d = e * 1.1;
            let n = self.target(vec![r(x, y, e * 2.3, b.h)], To::TickOther(t.clone()), false, e);
            self.part(r(x + e * 0.6, y + (b.h - d) / 2.0, d, d), Look2::Tick(t.done, n));
            let small = font(e * 0.86).lines(1);
            let from = stem(&t.path).to_string();
            let fw = self.a.g.wide(&from, small).min(e * 13.0);
            let mut right = x + w - e * 0.8 - fw;
            let sy = y + (b.h - e * 0.86 * 1.33) / 2.0;
            self.plain(&from, small, right, sy, fw, QUIET);
            if let Some(due) = t.due {
                let (l, level) = countdown(due, now);
                let lw = self.a.g.wide(&l, small);
                right -= lw + e * 1.4;
                self.plain(&l, small, right, sy, lw, level_colour(level));
            }
            self.plain(&t.label, font(e).lines(1), x + e * 2.4, y + (b.h - e * 1.33) / 2.0, right - x - e * 3.4, white(0.92));
            self.y += b.h + e * 0.15;
        }
    }
    /// Notes as small tiles.
    fn tiles(&mut self, paths: Vec<String>, all: Option<String>) {
        let e = self.em;
        let gap = e * 0.7;
        let n = ((self.w + gap) / (e * 10.0 + gap)).floor().max(1.0);
        let cw = (self.w - gap * (n - 1.0)) / n;
        let ch = cw * 0.6;
        let mut i = 0usize;
        let more = paths.len() > 12 && all.is_some();
        let count = paths.len();
        let list: Vec<String> = paths.into_iter().take(if more { 11 } else { 60 }).collect();
        let y0 = self.y;
        let place = |i: usize| r(self.x + (i % n as usize) as f32 * (cw + gap), y0 + (i / n as usize) as f32 * (ch + gap), cw, ch);
        let spots: Vec<R> = (0..list.len() + 1).map(place).collect();
        for p in &list {
            let it = self.a.note_item(p);
            let b = spots[i];
            self.target(vec![b], To::Note(p.clone()), false, e * 0.6);
            self.part(b, Look2::Picture(it.picture().clone()));
            self.part(b, Look2::Edge(e * 0.6, 0.0, night(0.5)));
            let t = self.a.g.words(&it.title, font(e * 0.95).weight(600).height(1.25).lines(2), cw - e * 1.4);
            let th = t.h;
            self.part(r(b.x + e * 0.7, b.bottom() - th - e * 0.55, t.w, th), Look2::Words(t, white(1.0)));
            i += 1;
        }
        if more {
            let b = spots[i];
            self.target(vec![b], To::Shelf(all.unwrap()), true, e * 0.6);
            self.part(b, Look2::Fill(e * 0.6, white(0.08)));
            let ty = font(e).weight(500);
            let l = format!("All {count}");
            let lw = self.a.g.wide(&l, ty);
            self.plain(&l, ty, b.cx() - lw / 2.0, b.cy() - e * 0.66, lw, white(1.0));
            i += 1;
        }
        if i > 0 {
            self.y = y0 + ((i - 1) / n as usize + 1) as f32 * (ch + gap) - gap;
        }
    }
    fn picture(&mut self, to: &str, width: Option<f32>, about: &str, x: f32, w: f32) {
        let e = self.em;
        if to.starts_with("http") {
            return self.row(
                "image",
                if about.is_empty() { "A picture on the internet" } else { about },
                &site_of(to),
                x,
                w,
                To::Link(to.into()),
            );
        }
        let Some(p) = self.a.v.linked(to, self.path) else {
            return self.row("image-off", last(to), "This picture isn't here any more", x, w, To::Link(to.into()));
        };
        if ext(&p) == "svg" {
            let name = last(&p).to_string();
            return self.row("image", &name, "SVG", x, w, To::File(p));
        }
        let (pw, ph) = dims(&self.a.v.full(&p)).unwrap_or((1600.0, 1000.0));
        let most = (self.a.g.h * 0.78).max(200.0);
        let k = self.a.dpi * self.a.s.text as f32 / 100.0;
        let mut s = (w / pw).min(most / ph).min(1.6 * k);
        if let Some(v) = width {
            s = s.min(v * k.max(e / 16.0) / pw);
        }
        let b = r(x, self.y, (pw * s).round(), (ph * s).round());
        self.target(vec![b], To::Picture(p.clone()), false, e * 0.5);
        let src = self.a.file_src(&p);
        self.part(b, Look2::Picture(src));
        self.y += b.h;
        if !about.is_empty() {
            self.y += e * 0.4;
            self.y += self.plain(about, font(e * 0.86).height(1.4).lines(0), x, self.y, w, QUIET);
        }
    }
    fn table(&mut self, head: &[md::Text], rows: &[Vec<md::Text>], align: &[Align], x: f32, w: f32) {
        let e = self.em;
        let size = e * 0.94;
        let n = head.len().max(rows.iter().map(|r| r.len()).max().unwrap_or(0)).max(1);
        let pad = e * 0.75;
        let ty = font(size).height(1.45).lines(0);
        let empty = md::Text::default();
        let mut want = vec![e * 3.0; n];
        let mut least = vec![e * 3.0f32; n];
        for (k, line) in std::iter::once(head).chain(rows.iter().map(|r| &r[..])).enumerate() {
            for (i, c) in line.iter().enumerate() {
                let bold = if k == 0 { ty.bold() } else { ty };
                want[i] = want[i].max(self.a.g.words(&c.text, bold, 4000.0).w + pad * 2.0 + 4.0);
                let long = c.text.split_whitespace().max_by_key(|s| s.chars().count()).unwrap_or("");
                least[i] = least[i].max((self.a.g.wide(long, bold) + pad * 2.0 + 4.0).min(w * 0.5));
            }
        }
        let sum: f32 = want.iter().sum();
        let widths: Vec<f32> = if sum <= w {
            want
        } else {
            let low: f32 = least.iter().sum();
            if low >= w {
                least.iter().map(|v| v * w / low).collect()
            } else {
                let spare = w - low;
                let extra: f32 = want.iter().zip(&least).map(|(a, b)| (a - b).max(0.0)).sum();
                want.iter().zip(&least).map(|(a, b)| b + (a - b).max(0.0) / extra.max(1.0) * spare).collect()
            }
        };
        let full: f32 = widths.iter().sum();
        let y0 = self.y;
        let bg = self.o.parts.len();
        self.part(R::default(), Look2::Fill(e * 0.55, white(0.045)));
        for (k, line) in std::iter::once(head).chain(rows.iter().map(|r| &r[..])).enumerate() {
            if k == 0 && head.iter().all(|h| h.text.is_empty()) {
                continue;
            }
            let y = self.y;
            let mut high = 0.0f32;
            let mut cx = x;
            for i in 0..n {
                let c = line.get(i).unwrap_or(&empty);
                let mut t = if k == 0 { ty.weight(600) } else { ty };
                t.align = align.get(i).copied().unwrap_or(Align::Left);
                if !c.text.is_empty() {
                    let inner = widths[i] - pad * 2.0;
                    let at = self.o.parts.len();
                    high = high.max(self.text(c, t, cx + pad, y + e * 0.5, inner, white(if k == 0 { 1.0 } else { 0.9 })));
                    if let Some(Part { r: b, .. }) = self.o.parts.get_mut(at) {
                        b.w = b.w.max(inner.min(b.w));
                    }
                }
                cx += widths[i];
            }
            let h = high.max(size * 1.45) + e;
            if k + 1 < rows.len() + 1 {
                self.part(r(x + pad * 0.6, y + h - 0.5, full - pad * 1.2, 1.0), Look2::Fill(0.0, white(if k == 0 { 0.2 } else { 0.08 })));
            }
            self.y += h;
        }
        self.o.parts[bg].r = r(x, y0, full, self.y - y0);
    }
}

/// Lays out a whole note for reading.
pub fn lay(a: &mut App, path: &str) -> Laid {
    let Some(n) = a.v.note(path).cloned() else { return Laid::default() };
    let e = em(a);
    let (x, w) = column(a);
    // (In a floating window the words come first.)
    let banner = if a.in_float() { 0.0 } else { (0.56 * a.g.h).within(240.0 * a.dpi, 900.0 * a.dpi) };
    let least = if a.in_float() { 18.0 } else { 84.0 };
    let mut p = Pen { a, path, em: e, x, w, y: 0.0, o: Laid::default() };
    let body = font(e).height(1.65).lines(0);
    let ink = white(0.9);
    // The top: what it is, its name, one line about it, and its facts. They stand on the lower edge of the picture.
    let line = meta(p.a, path);
    let title_t = title_type(p.a);
    let title = p.a.g.words(&n.name, title_t, w);
    let about = n.prop("summary").map(plain).unwrap_or_default();
    let about_w = (!about.is_empty()).then(|| p.a.g.words(&about, font(e * 1.12).height(1.5).lines(0), w.min(e * 38.0)));
    let facts: Vec<Fact> = p.a.v.facts_of(path).into_iter().take(8).collect();
    let small = font((13.0 * p.a.dpi).max(e * 0.86));
    let mh = small.size * 1.4;
    let kick = font((12.0 * p.a.dpi).max(e * 0.76)).lines(1);
    let fact_t = font(e * 0.92).height(1.35).lines(2);
    let mut chips = vec![];
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    for f in &facts {
        let cw = (p.a.g.wide(&f.name, kick).max(p.a.g.words(&f.text, fact_t, e * 19.0).w) + e * 1.75).max(e * 6.4);
        if cx > 0.0 && cx + cw > w {
            cx = 0.0;
            cy += e * 3.75;
        }
        chips.push((cx, cy, cw));
        cx += cw + e * 0.6;
    }
    let fh = if chips.is_empty() { 0.0 } else { cy + e * 3.15 };
    let high = mh + title.h + about_w.as_ref().map_or(0.0, |w| w.h + e * 0.3) + if fh > 0.0 { fh + e * 1.1 } else { 0.0 };
    let mut y = (banner + e * 1.2 - high).max(least * p.a.dpi);
    p.plain(&line, small, x, y, w, white(0.78));
    y += mh;
    p.part(r(x - title_t.size * 0.03, y, title.w, title.h), Look2::Words(title.clone(), white(1.0)));
    y += title.h;
    p.o.title_end = y;
    if let Some(t) = about_w {
        y += e * 0.3;
        let h = t.h;
        p.part(r(x, y, t.w, h), Look2::Words(t, white(0.95)));
        y += h;
    }
    if fh > 0.0 {
        y += e * 1.1;
        for (f, (cx, cy, cw)) in facts.iter().zip(chips) {
            let b = r(x + cx, y + cy, cw, e * 3.15);
            if let Some(k) = &f.note {
                p.target(vec![b], To::Note(k.clone()), true, e * 0.75);
            }
            p.part(b, Look2::Glass(e * 0.75));
            p.plain(&f.name, kick, b.x + e * 0.87, b.y + e * 0.48, cw - e * 1.7, QUIET);
            p.plain(&f.text, font(e * 0.92).lines(1), b.x + e * 0.87, b.y + e * 1.5, cw - e * 1.7, white(1.0));
        }
        y += fh;
    }
    p.y = y + e * 1.5;
    let text: String = n.text.split('\n').skip(n.body).collect::<Vec<_>>().join("\n");
    let (pieces, callouts) = md::read(&text, n.body);
    let mut first = true;
    let mut before: Option<&md::Piece> = None;
    let mut empty: Vec<(usize, String)> = vec![];
    let mut called: Option<(usize, usize, f32)> = None; // the callout that's open: which, its background, where it starts
    let is_empty: Vec<bool> = pieces
        .iter()
        .enumerate()
        .map(|(i, q)| {
            if let Block::Head(l, _) = &q.block {
                match pieces.get(i + 1).map(|x| &x.block) {
                    None => true,
                    Some(Block::Head(m, _)) => m <= l,
                    _ => false,
                }
            } else {
                false
            }
        })
        .collect();
    macro_rules! close_call {
        () => {
            if let Some((_, bg, y0)) = called.take() {
                p.y += e * 0.8;
                p.o.parts[bg].r = r(x, y0, w, p.y - y0);
            }
        };
    }
    for (i, q) in pieces.iter().enumerate() {
        if let Block::Head(1, t) = &q.block
            && first
            && t.text == n.name
        {
            first = false;
            continue;
        }
        if is_empty[i]
            && let Block::Head(_, t) = &q.block
        {
            empty.push((q.line, t.text.clone()));
            continue;
        }
        if let Block::Item(Bullet::Box(false), t) = &q.block
            && t.text.is_empty()
        {
            continue;
        } // an empty box from the template
        if q.callout.map(|c| c) != called.map(|c| c.0) {
            close_call!();
        }
        let gap = match (&q.block, before.map(|b| &b.block)) {
            _ if first => 0.0,
            (Block::Head(l, _), Some(Block::Head(..))) => e * if *l < 3 { 1.1 } else { 0.9 },
            (Block::Head(l, _), _) => e * if *l < 3 { 2.1 } else { 1.5 },
            (_, Some(Block::Head(..))) => e * 0.55,
            (Block::Item(..), Some(Block::Item(..))) if q.tight => e * 0.12,
            (Block::Rule, _) | (_, Some(Block::Rule)) => e * 1.3,
            _ => e * 0.85,
        };
        first = false;
        p.y += gap;
        if let Some(c) = q.callout
            && called.is_none()
        {
            let (icon, col) = call_look(&callouts[c].kind);
            let bg = p.o.parts.len();
            let y0 = p.y;
            p.part(R::default(), Look2::Fill(e * 0.6, [col[0], col[1], col[2], 0.12]));
            p.y += e * 0.8;
            p.part(r(x + e, p.y + e * 0.2, e * 1.2, e * 1.2), Look2::Icon(icon, col));
            let h = p.text(&callouts[c].title, font(e).weight(600).height(1.6).lines(0), x + e * 2.7, p.y, w - e * 3.7, col);
            p.y += h;
            called = Some((c, bg, y0));
            before = None;
            if matches!(&q.block, Block::Para(t) if t.text.is_empty()) {
                continue;
            }
            p.y += e * 0.3;
        }
        let quote = q.quote.saturating_sub(q.callout.is_some() as usize) as f32;
        let step = e * 1.65;
        let deep = q.deep as f32;
        let left = x + quote * e * 1.2 + if q.callout.is_some() { e } else { 0.0 };
        let right = x + w - if q.callout.is_some() { e } else { 0.0 };
        let tx = left + deep * step;
        let tw = right - tx;
        let y0 = p.y;
        p.o.lines.push((q.line, y0));
        let shade = if quote > 0.0 { white(0.76) } else { ink };
        match &q.block {
            Block::Head(l, t) => {
                let s = match l {
                    1 => 1.9,
                    2 => 1.5,
                    3 => 1.22,
                    _ => 1.05,
                };
                p.o.heads.push((q.line, y0, t.text.clone()));
                p.y += p.text(t, font(e * s).weight(600).height(1.28).lines(0).apart(-0.006).title(), tx, y0, tw, white(1.0));
            }
            Block::Para(t) => {
                if !t.text.is_empty() {
                    p.y += p.text(t, body, tx, y0, tw, shade);
                }
            }
            Block::Item(b, t) => {
                let lh = e * 1.65;
                match b {
                    Bullet::Dot => {
                        let d = e * 0.3;
                        p.part(r(tx - step + e * 0.42, y0 + (lh - d) / 2.0, d, d), Look2::Dot(white(0.62)));
                    }
                    Bullet::Number(v) => {
                        let s = format!("{v}.");
                        let nw = p.a.g.wide(&s, font(e).digits());
                        p.plain(&s, font(e).height(1.65).digits(), (tx - e * 0.45 - nw).max(left - e), y0, nw, white(0.66));
                    }
                    Bullet::Box(on) => {
                        let d = e * 1.075;
                        let b = r(tx - step, y0 + (lh - d) / 2.0, d, d);
                        let n = p.target(vec![b.grow(e * 0.28)], To::Tick(q.line), false, e);
                        p.part(b, Look2::Tick(*on, n));
                    }
                    Bullet::None => {}
                }
                let c = if matches!(b, Bullet::Box(true)) { white(0.55) } else { shade };
                p.y += p.text(t, body, tx, y0, tw, c).max(lh);
            }
            Block::Code(lang, t) => {
                let ty = font(e * 0.86).mono().height(1.5).lines(0);
                let words = p.a.g.words(t, ty, tw - e * 2.0);
                let h = words.h + e * 1.7;
                let b = r(tx, y0, tw, h);
                p.part(b, Look2::Fill(e * 0.6, white(0.06)));
                p.part(r(tx + e, y0 + e * 0.85, words.w, words.h), Look2::Words(words, rgba(220, 233, 251, 1.0)));
                let c = r(b.right() - e * 2.6, y0 + e * 0.5, e * 2.1, e * 2.1);
                p.target(vec![c], To::Copy(t.clone()), true, e * 0.5);
                p.part(c.grow(-e * 0.5), Look2::Icon("copy", white(0.6)));
                if !lang.is_empty() {
                    let ty = font(e * 0.72);
                    let lw = p.a.g.wide(lang, ty);
                    p.plain(lang, ty, c.x - lw - e * 0.2, y0 + e * 1.05, lw, white(0.5));
                }
                p.y += h;
            }
            Block::Table { head, rows, align } => p.table(head, rows, align, tx, tw),
            Block::Picture { to, width, about } => p.picture(to, *width, about, tx, tw),
            Block::Rule => {
                p.part(r(tx, y0, tw, 1.0f32.max(p.a.dpi)), Look2::Fill(0.0, white(0.16)));
                p.y += 1.0;
            }
            Block::File(to) if p.a.v.linked(to, path).is_some_and(|f| crate::media::is_film(&f)) => {
                let f = p.a.v.linked(to, path).unwrap();
                let full = p.a.v.full(&f);
                let wide = tw.min(560.0 * p.a.dpi * p.a.s.text as f32 / 100.0).round();
                let b = r(tx, y0, wide, (wide * 9.0 / 16.0).round());
                p.target(vec![b], To::File(f.clone()), false, e * 0.5);
                p.part(b, Look2::Picture(Src::Thumb(full)));
                p.part(b, Look2::Edge(e * 0.6, 0.0, night(0.5)));
                let d = (e * 3.6).round();
                let c = r(b.cx() - d / 2.0, b.cy() - d / 2.0, d, d);
                p.part(c, Look2::Dot(night(0.62)));
                let s = (d * 0.46).round();
                p.part(r(c.cx() - s / 2.0 + s * 0.08, c.cy() - s / 2.0, s, s), Look2::Icon("play", white(1.0)));
                let t = p.a.g.words(stem(&f), font(e * 0.95).weight(600), wide - e * 1.4);
                let h = t.h;
                p.part(r(b.x + e * 0.7, b.bottom() - h - e * 0.55, t.w, h), Look2::Words(t, white(1.0)));
                p.y += b.h;
            }
            Block::File(to) => {
                let f = p.a.v.linked(to, path);
                let e2 = f.as_deref().map(ext).unwrap_or_default();
                let note = e2 == "md";
                let icon = if note {
                    "file-text"
                } else if ["mp3", "wav", "flac", "ogg", "m4a"].contains(&e2.as_str()) {
                    "music"
                } else if ["mp4", "mov", "webm", "mkv"].contains(&e2.as_str()) {
                    "film"
                } else {
                    "file"
                };
                let kind = if f.is_none() {
                    "Isn't here any more".into()
                } else if note {
                    "Note".into()
                } else {
                    type_name(&e2)
                };
                p.row(icon, stem(to.split('#').next().unwrap_or(to)), &kind, tx, tw, To::Link(to.clone()));
            }
            Block::List(what) => {
                if let Some(b) = what.strip_prefix("base:") {
                    let section = folder_of(&p.a.v.linked(b, path).unwrap_or_default()).to_string();
                    let section = if section.is_empty() { stem(b).to_string() } else { section };
                    let l: Vec<String> =
                        p.a.facts.recent.iter().filter(|x| x.starts_with(&format!("{section}/")) && !p.a.v.is_index(x)).cloned().collect();
                    if l.is_empty() {
                        p.y += p.plain("Nothing here yet.", body, tx, y0, tw, QUIET);
                    } else {
                        p.tiles(l, Some(section));
                    }
                } else if what.contains("task") {
                    crate::pattern!(PATH, r#"path:\s*(?:"([^"]*)"|(\S+))"#);
                    let within = PATH.captures(what).map(|c| c.get(1).or(c.get(2)).unwrap().as_str().to_string()).unwrap_or_default();
                    let mut l: Vec<Todo> = p.a.facts.todos.iter().filter(|t| t.path.starts_with(&within)).cloned().collect();
                    l.extend(p.a.home.done.values().filter(|t| t.path.starts_with(&within)).cloned());
                    l.sort_by(|a, b| {
                        a.due
                            .map_or(i64::MAX, |d| d.at)
                            .cmp(&b.due.map_or(i64::MAX, |d| d.at))
                            .then(a.path.cmp(&b.path))
                            .then(a.line.cmp(&b.line))
                    });
                    p.todos(l);
                } else {
                    p.y += p.plain(what, font(e * 0.86).mono().height(1.5).lines(0), tx, y0, tw, QUIET);
                }
            }
        }
        for k in 0..quote as usize {
            p.part(
                r(
                    x + k as f32 * e * 1.2 + if q.callout.is_some() { e } else { 0.0 },
                    y0 - if before.is_some_and(|b| b.quote > 0) { gap } else { 0.0 },
                    e * 0.17,
                    p.y - y0 + if before.is_some_and(|b| b.quote > 0) { gap } else { 0.0 },
                ),
                Look2::Fill(e * 0.09, white(0.22)),
            );
        }
        before = Some(q);
    }
    close_call!();
    if pieces.is_empty() && empty.is_empty() {
        p.y += p.plain("This note is still empty. Press Ctrl+E to write in it.", body, x, p.y, w, QUIET);
    }
    // At the end: headings nothing was written under yet, and the notes that mention this one.
    let end = |p: &mut Pen, title: &str, list: Vec<(&'static str, String, To)>| {
        if list.is_empty() {
            return;
        }
        p.y += e * 2.6;
        p.y += p.plain(title, small, x, p.y, w, QUIET) + e * 0.7;
        let ty = font(e * 0.94).lines(1);
        let mut cx = 0.0;
        for (icon, label, to) in list {
            let cw = (p.a.g.wide(&label, ty) + e * 3.1).min(w);
            if cx > 0.0 && cx + cw > w {
                cx = 0.0;
                p.y += e * 2.75;
            }
            let b = r(x + cx, p.y, cw, e * 2.3);
            p.target(vec![b], to, true, b.h / 2.0);
            p.part(b, Look2::Fill(b.h / 2.0, white(0.08)));
            p.part(r(b.x + e * 0.9, b.cy() - e * 0.5, e, e), Look2::Icon(icon, white(0.8)));
            p.plain(&label, ty, b.x + e * 2.2, b.cy() - e * 0.63, cw - e * 3.0, white(0.92));
            cx += cw + e * 0.55;
        }
        p.y += e * 2.3;
    };
    end(&mut p, "Nothing written yet about", empty.into_iter().map(|(l, t)| ("pen-line", t, To::Write(l + 1))).collect());
    let out: Vec<String> = p.a.v.links_in(path).to_vec();
    // To read on: the notes that mention this one, then the ones it leads to, with their pictures.
    let known: Vec<String> = facts.iter().filter_map(|f| f.note.clone()).collect();
    let back = p.a.v.links_to(path).to_vec().into_iter().filter(|q| q != path && !out.contains(q));
    let ahead = out.iter().filter(|q| *q != path && ext(q) == "md" && p.a.v.section_of(q).is_some()).cloned();
    let mut on: Vec<String> = vec![];
    for q in back.chain(ahead) {
        if !known.contains(&q) && !p.a.v.is_index(&q) && !on.contains(&q) {
            on.push(q);
        }
    }
    let row = ((p.w + e * 0.7) / (e * 10.7)).floor().max(1.0) as usize;
    on.truncate(if on.len() >= row * 2 {
        row * 2
    } else if on.len() > row {
        on.len().min(row * 2)
    } else {
        row
    });
    if !on.is_empty() {
        p.y += e * 2.6;
        p.y += p.plain("Read on", small, x, p.y, w, QUIET) + e * 0.7;
        p.tiles(on, None);
    }
    p.y += (e * 7.0).max(p.a.g.h * 0.22);
    p.o.h = p.y;
    p.o
}
pub fn title_type(a: &App) -> Type {
    let e = em(a);
    font((1.6 * e + 0.015 * a.g.w).within(32.0 * a.dpi, 78.0 * a.dpi)).weight(600).apart(-0.015).height(1.12).lines(4)
}
/// The icon and colour of a callout.
fn call_look(kind: &str) -> (&'static str, Colour) {
    match kind {
        "tip" | "hint" | "important" => ("sparkles", rgba(120, 220, 210, 1.0)),
        "success" | "check" | "done" => ("circle-check", rgba(130, 220, 150, 1.0)),
        "question" | "help" | "faq" => ("circle-help", rgba(255, 210, 120, 1.0)),
        "warning" | "caution" | "attention" => ("triangle-alert", rgba(255, 192, 122, 1.0)),
        "failure" | "fail" | "missing" | "danger" | "error" | "bug" => ("circle-alert", rgba(255, 160, 152, 1.0)),
        "example" => ("list", rgba(196, 170, 255, 1.0)),
        "quote" | "cite" => ("message-circle-question", rgba(200, 208, 220, 1.0)),
        "todo" => ("circle-check", rgba(156, 203, 255, 1.0)),
        _ => ("info", rgba(156, 203, 255, 1.0)),
    }
}

impl NotePage {
    pub fn new(path: &str) -> NotePage {
        NotePage {
            path: path.into(),
            note: None,
            laid: Laid::default(),
            key: 0,
            scroll: Scroll::default(),
            go: None,
            ed: None,
            begun: false,
            bar: -9.0,
            flash: None,
            renewed: 0,
        }
    }
    pub fn go_to(&mut self, line: usize) {
        self.go = Some((line as f32, true));
    }
    /// The same while writing: the cursor goes there.
    pub fn show_line(&mut self, a: &mut App, line: usize) {
        match &mut self.ed {
            Some(e) => {
                e.to_line(line);
                a.ui.focus = 0;
            }
            None => self.go_to(line),
        }
    }
    /// The line you're reading or writing at.
    pub fn line_now(&self, a: &App) -> f32 {
        match &self.ed {
            Some(e) => e.line() as f32,
            None if self.scroll.to < a.g.h * 0.1 => 0.0,
            None => self.line_at(self.scroll.to + self.near(a) + a.g.h * 0.06),
        }
    }
    fn target_id(&self, n: usize) -> u64 {
        id(("note", &self.path, n))
    }
    fn page_id(&self) -> u64 {
        id(("note page", &self.path))
    }
    /// The line that's at the top of the screen, with how far into it you are.
    pub fn line_at(&self, y: f32) -> f32 {
        let l = &self.laid.lines;
        let i = l.partition_point(|x| x.1 <= y);
        if i == 0 {
            return 0.0;
        }
        let (a, ya) = l[i - 1];
        let (b, yb) = l.get(i).copied().unwrap_or((a + 1, self.laid.h));
        a as f32 + ((y - ya) / (yb - ya).max(1.0)).within(0.0, 0.99) * (b as f32 - a as f32).max(0.0)
    }
    fn y_of(&self, line: f32) -> f32 {
        let l = &self.laid.lines;
        let i = l.partition_point(|x| x.0 as f32 <= line);
        if i == 0 {
            return 0.0;
        }
        let (a, ya) = l[i - 1];
        let (b, yb) = l.get(i).copied().unwrap_or((a + 1, ya));
        ya + (yb - ya) * ((line - a as f32) / (b as f32 - a as f32).max(1.0)).within(0.0, 1.0)
    }
    /// Remembers where you are in the note.
    pub fn keep_place(&self, a: &mut App) {
        if self.ed.is_some() {
            return;
        }
        let line = if self.scroll.to < a.g.h * 0.25 { 0.0 } else { self.line_at(self.scroll.to + a.g.h * 0.16) };
        let name = stem(&self.path);
        let heading = if line <= 0.0 {
            String::new()
        } else {
            self.laid.heads.iter().rev().find(|h| h.0 as f32 <= line + 0.5).map(|h| h.2.clone()).filter(|h| h != name).unwrap_or_default()
        };
        let s = crate::store::Spot { line: line as usize, heading };
        if line < 1.0 {
            if a.s.spots.remove(&self.path).is_some() {
                a.s.dirty = true;
            }
        } else if a.s.spots.get(&self.path) != Some(&s) {
            a.s.spots.insert(self.path.clone(), s);
            a.s.dirty = true;
        }
    }
    fn near(&self, a: &App) -> f32 {
        a.g.h * 0.16
    }
    /// The next thing you can press, from the one you're on or from the top of the screen.
    fn next(&mut self, a: &mut App, d: i32) {
        let n = self.laid.targets.len();
        let now = (0..n).find(|i| self.target_id(*i) == a.ui.focus);
        let y = self.scroll.to;
        let mut order: Vec<usize> = (0..n).filter(|i| !self.laid.targets[*i].boxes.is_empty()).collect();
        order.sort_by(|p, q| {
            let (p, q) = (self.laid.targets[*p].boxes[0], self.laid.targets[*q].boxes[0]);
            if (p.cy() - q.cy()).abs() < 8.0 { p.x.total_cmp(&q.x) } else { p.cy().total_cmp(&q.cy()) }
        });
        let at = now.and_then(|n| order.iter().position(|o| *o == n));
        let to = match at {
            Some(i) => {
                let j = i as i32 + d;
                if j < 0 {
                    a.ui.set(self.page_id());
                    a.sound(Sound::Move);
                    return;
                }
                order.get(j as usize)
            }
            None if d > 0 => order.iter().find(|i| self.laid.targets[**i].boxes[0].y > y + 40.0 * a.px()),
            None => order.iter().rev().find(|i| self.laid.targets[**i].boxes[0].bottom() < y + a.g.h * 0.9),
        };
        match to {
            Some(&i) => {
                a.ui.set(self.target_id(i));
                let b = self.laid.targets[i].boxes[0];
                self.scroll.show(b.y, b.bottom(), a.g.h, self.near(a), a.g.h * 0.2);
                a.sound(Sound::Move);
                self.bar = a.t;
            }
            None => a.sound(Sound::End),
        }
    }
    fn heading(&mut self, a: &mut App, d: i32) {
        let y = self.scroll.to + self.near(a);
        let to = if d > 0 {
            self.laid.heads.iter().map(|h| h.1).find(|h| *h > y + 4.0)
        } else {
            self.laid.heads.iter().rev().map(|h| h.1).find(|h| *h < y - 4.0).or(Some(0.0)).filter(|_| self.scroll.to > 1.0)
        };
        match to {
            Some(h) => {
                self.scroll.to = (h - self.near(a)).within(0.0, self.scroll.max);
                a.ui.set(self.page_id());
                a.sound(Sound::Move);
                self.bar = a.t;
            }
            None => a.sound(Sound::End),
        }
    }
    fn scroll_by(&mut self, a: &mut App, d: f32) {
        let was = self.scroll.to;
        self.scroll.by(d);
        self.bar = a.t;
        if self.scroll.to == was {
            a.sound(Sound::End);
        } else if a.ui.focus != self.page_id() && a.ui.keys {
            let y = self.scroll.to;
            let on = (0..self.laid.targets.len()).find(|i| self.target_id(*i) == a.ui.focus);
            if on.is_some_and(|i| self.laid.targets[i].boxes.first().is_none_or(|b| b.y < y || b.bottom() > y + a.g.h)) {
                a.ui.set(self.page_id());
            }
        }
    }
    pub fn edit(&mut self, a: &mut App, line: Option<usize>) {
        if self.ed.is_some() {
            return;
        }
        let Some(n) = a.v.note(&self.path).cloned() else { return };
        self.keep_place(a);
        let line = line.unwrap_or_else(|| {
            if self.scroll.to < a.g.h * 0.25 { n.body } else { self.line_at(self.scroll.to + self.near(a)).round() as usize }
        });
        self.ed = Some(Editor::new(&n.text, n.body, line));
        a.ui.focus = 0;
        a.sound(Sound::Choose);
    }
    /// Back to reading, with everything saved.
    pub fn read(&mut self, a: &mut App) {
        if let Some(mut e) = self.ed.take() {
            let line = e.line();
            e.finish(a, &self.path);
            self.key = 0;
            self.go = Some((line as f32, false));
            a.ui.focus = 0;
        }
    }
    fn follow(&mut self, a: &mut App, link: &str) {
        if let Some(h) = link.strip_prefix('#') {
            return self.to_heading(h);
        }
        if link.contains("://") || link.starts_with("mailto:") {
            return a.open_target(link);
        }
        let (file, head) = link.split_once('#').map_or((link, None), |(f, h)| (f, Some(h)));
        let Some(p) = a.v.linked(file, &self.path) else {
            let name = stem(&decode(file)).to_string();
            return a.missing_note(&name, &self.path);
        };
        if ext(&p) != "md" {
            return if is_picture(&p) { a.show_picture(&p) } else { a.show_file(&p) };
        }
        if p == self.path {
            if let Some(h) = head {
                self.to_heading(h);
            }
            return;
        }
        let line = head.and_then(|h| {
            let h = plain(&decode(h));
            a.v.note(&p).and_then(|n| n.heads.iter().find(|x| x.text.eq_ignore_ascii_case(&h)).map(|x| x.line))
        });
        a.open_note(&p, line);
    }
    fn to_heading(&mut self, h: &str) {
        let h = plain(&decode(h));
        if let Some(x) = self.laid.heads.iter().find(|x| x.2.eq_ignore_ascii_case(&h)) {
            self.go = Some((x.0 as f32, true));
        }
    }
}

impl App {
    /// Today's page for writing, in writing mode. It's made the first time.
    pub fn open_writing(&mut self) {
        let path = format!("Writing/{}.md", crate::base::iso(self.now));
        if !self.v.has(&path)
            && let Err(e) = self.v.create(&path, b"")
        {
            return self.toasts.problem(format!("The page couldn't be made: {e}"));
        }
        self.open_note(&path, None);
        self.with_view::<NotePage, _>(|p, a| {
            p.edit(a, Some(usize::MAX - 1));
            if let Some(e) = &mut p.ed
                && e.calm.is_none()
            {
                e.calm_toggle(a);
            }
        });
    }
}

impl View for NotePage {
    fn name(&self) -> &'static str {
        if self.ed.is_some() { "editor" } else { "note" }
    }
    fn about(&self) -> Option<String> {
        Some(self.path.clone())
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn typing(&self) -> bool {
        self.ed.is_some()
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        Some(Writes { links: true, line: Some(Press::of(Key::Enter)), ..Writes::prose(&mut self.ed.as_mut()?.f) })
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn moved(&mut self, _a: &mut App, old: &str, new: &str) {
        if self.path == old {
            self.path = new.into();
            self.key = 0;
        }
    }
    fn changed(&mut self, a: &mut App) {
        self.renewed += 1;
        let p = self.path.clone();
        if let Some(e) = &mut self.ed {
            e.changed(a, &p);
        }
    }
    fn look(&self, a: &App) -> Look {
        let at = if let Some(e) = &self.ed { 0.2 + e.scroll.at / a.g.h } else { self.scroll.at / a.g.h };
        Look { blur: 0.0, dim: 0.0, shade: 0.0, banner: 1.0, scroll: at, near: 0.0 }
    }
    fn scene(&self, a: &App) -> Option<Src> {
        a.v.has(&self.path).then(|| a.note_item(&self.path).scene())
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if self.ed.is_some() && a.pad.is_some() {
            return vec![(Cap::Back, "Done")];
        }
        if self.ed.is_some() {
            return vec![(Cap::Text("Ctrl+Enter"), "To-do"), (Cap::Text("Ctrl+B"), "Bold"), (Cap::Text("[["), "Link"), (Cap::Back, "Done")];
        }
        let on = (0..self.laid.targets.len()).find(|i| self.target_id(*i) == a.ui.focus).map(|i| &self.laid.targets[i].to);
        let mut l = vec![];
        match on {
            Some(To::Tick(_) | To::TickOther(_)) => l.push((Cap::Open, "Tick off")),
            Some(To::Write(_)) => l.push((Cap::Open, "Write")),
            Some(To::Copy(_)) => l.push((Cap::Open, "Copy")),
            Some(_) => l.push((Cap::Open, "Open")),
            None => {}
        }
        if !self.laid.targets.is_empty() {
            l.extend([(Cap::Text("←"), ""), (Cap::Text("→"), "Links")]);
        }
        if a.pad.is_none() {
            l.push((Cap::Text("Ctrl+E"), "Edit"));
        }
        l.extend([(Cap::Options, "Options"), (Cap::Back, "Back")]);
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !a.v.has(&self.path) {
            if !a.ui.off {
                a.close(true);
            }
            return;
        }
        let path = self.path.clone();
        let k = a.px();
        let pid = self.page_id();
        a.ui.row = 1;
        a.ui.put(&a.g, pid, r(-9.0, -9.0, 1.0, 1.0), Act::None).first = true;
        if let Some(mut e) = self.ed.take() {
            let calm = e.calm.is_some();
            if calm {
                let all = r(0.0, 0.0, a.g.w, a.g.h);
                a.g.block(all, 0.0, [0.035, 0.04, 0.055, 1.0]);
            }
            e.draw(a, &path);
            if calm {
                e.draw_goal(a);
            }
            self.ed = Some(e);
            if !calm {
                self.draw_bar(a, 0.0);
            }
            let (x, y) = a.ui.mouse();
            if a.ui.under(x, y).is_some_and(|s| s.id == id("page text")) {
                let all = r(0.0, 0.0, a.g.w, a.g.h);
                a.text_here(all);
            }
            return;
        }
        let key = id((&path, a.g.w as u32, a.g.h as u32, a.s.text, self.renewed, a.now.div_euclid(3600)));
        if key != self.key {
            self.key = key;
            self.laid = lay(a, &path);
            self.note = a.v.note(&path).cloned();
        }
        if !self.begun {
            self.begun = true;
            self.scroll.max = self.laid.h;
            if self.go.is_none()
                && let Some(s) = a.s.spots.get(&path)
            {
                self.go = Some((s.line as f32, false));
            }
        }
        let max = (self.laid.h - a.g.h).max(0.0);
        if let Some((line, asked)) = self.go.take() {
            let y = if line < 1.0 { 0.0 } else { (self.y_of(line) - self.near(a)).within(0.0, max) };
            self.scroll.to = y;
            if !asked || a.t - a.views.iter().find(|l| l.view.is_none()).map_or(0.0, |l| l.opened) < 0.4 {
                self.scroll.at = y;
            }
            if asked {
                self.flash = Some((line as usize, a.t));
            }
        }
        let at = self.scroll.step(&mut a.ui, max).round();
        let (w, h) = (a.g.w, a.g.h);
        self.keep_place(a);
        if let Some((line, t0)) = self.flash {
            let f = a.ui.since(t0, 0.5, 1.4);
            if f >= 1.0 {
                self.flash = None;
            } else if let Some(i) = self.laid.lines.iter().position(|l| l.0 >= line) {
                let (y0, y1) = (self.laid.lines[i].1, self.laid.lines.get(i + 1).map_or(self.laid.lines[i].1 + 40.0, |l| l.1));
                let (x, cw) = column(a);
                let e = em(a);
                a.g.block(r(x - e * 0.8, y0 - at - e * 0.15, cw + e * 1.6, (y1 - y0).min(h * 0.5)), e * 0.5, white(0.12 * (1.0 - f)));
            }
        }
        a.g.save();
        a.g.shift(0.0, -at);
        a.ui.row = 2;
        for (i, t) in self.laid.targets.iter().enumerate() {
            let key = self.target_id(i);
            for b in &t.boxes {
                let s = a.ui.put(&a.g, key, *b, Act::Tell(i as u32));
                s.mouse_only = true;
            }
            if t.boxes.iter().all(|b| b.bottom() < at || b.y > at + h) {
                continue;
            }
        }
        for p in &self.laid.parts {
            if p.r.bottom() < at - 40.0 || p.r.y > at + h + 40.0 {
                continue;
            }
            match &p.what {
                Look2::Words(t, c) => a.g.say(t, p.r.x, p.r.y, *c),
                Look2::Fill(f, c) => {
                    if *f > 0.0 {
                        a.g.block(p.r, *f, *c);
                    } else {
                        a.g.fill(p.r, *c);
                    }
                }
                Look2::Glass(f) => a.g.glass(p.r, *f, GLASS, 0.16),
                Look2::Edge(f, wd, c) => {
                    if *wd > 0.0 {
                        a.g.frame(p.r, *f, *wd, *c);
                    } else {
                        a.g.blend(
                            p.r,
                            *f,
                            (p.r.x, p.r.y),
                            (p.r.x, p.r.bottom()),
                            &[(0.0, night(0.0)), (0.35, night(0.1)), (1.0, night(0.8))],
                        );
                    }
                }
                Look2::Picture(s) => {
                    let big = p.r.w > 420.0 * a.dpi;
                    let f = em(a) * 0.6;
                    a.art(&s.clone(), if big { Size::Page } else { Size::Card }, p.r, f, (0.5, 0.3));
                }
                Look2::Icon(n, c) => a.g.icon(n, p.r.x, p.r.y, p.r.w, 2.0, *c),
                Look2::Tick(on, n) => {
                    let hot = a.ui.hot(self.target_id(*n));
                    a.tick_mark(p.r.x, p.r.y, p.r.w, *on, hot);
                }
                Look2::Dot(c) => a.g.dot(p.r.cx(), p.r.cy(), p.r.w / 2.0, *c),
            }
        }
        let e = em(a);
        for (i, t) in self.laid.targets.iter().enumerate() {
            let key = self.target_id(i);
            if a.ui.hot(key) {
                if t.plate {
                    a.g.block(t.boxes[0], t.radius, white(0.09));
                } else if matches!(t.to, To::Link(_)) {
                    for b in &t.boxes {
                        a.g.fill(r(b.x, b.y + b.h * 0.5 + e * 0.52, b.w, (e * 0.06).max(1.0)), rgba(156, 203, 255, 0.9));
                    }
                }
            }
            if a.ui.lit(key)
                && let Some(b) = t.boxes.first()
            {
                let b = if matches!(t.to, To::Link(_)) {
                    r(b.x, b.cy() - e * 0.62, b.w, e * 1.24)
                } else if matches!(t.to, To::Tick(_)) {
                    b.grow(-e * 0.22)
                } else {
                    *b
                };
                a.ring(key, b, t.radius);
            }
        }
        a.g.restore();
        if max > 0.0 {
            let f = 1.0 - a.ui.since(self.bar, 0.9, 0.5);
            if f > 0.0 {
                let bh = (h * h / self.laid.h).max(40.0 * k);
                a.g.block(r(w - 9.0 * k, 6.0 * k + (h - bh - 12.0 * k) * at / max, 4.0 * k, bh), 2.0 * k, white(0.32 * f));
            }
        }
        let past = ((at - self.laid.title_end + 70.0 * k) / (50.0 * k)).within(0.0, 1.0);
        self.draw_bar(a, past);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            9100..9200 => {
                if let Some(e) = &mut self.ed {
                    e.accept(a, n as usize - 9100);
                }
                return;
            }
            9200 => {
                if let Some(e) = &mut self.ed {
                    e.menu(a);
                }
                return;
            }
            100_000.. => {
                if let Some(e) = &mut self.ed {
                    e.tick(a, n as usize - 100_000);
                }
                return;
            }
            9001 => return a.back(),
            9002 => return if self.ed.is_some() { self.read(a) } else { self.edit(a, None) },
            9003 => {
                let i = a.note_item(&self.path);
                return a.options_here(i, self.ed.is_some());
            }
            _ => {}
        }
        let Some(t) = self.laid.targets.get(n as usize) else { return };
        match t.to.clone() {
            To::Link(l) => self.follow(a, &l),
            To::Note(p) => a.open_note(&p, None),
            To::Tick(line) => {
                if let Some(k) = a.v.note(&self.path).and_then(|x| x.tasks.iter().find(|k| k.line == line).cloned()) {
                    let t = Todo {
                        path: self.path.clone(),
                        line,
                        label: due_in(&k.text, a.now).map_or(k.text.clone(), |d| d.1),
                        text: k.text,
                        due: None,
                        done: !crate::vault::open_mark(k.mark),
                    };
                    a.tick(&t);
                    self.renewed += 1;
                }
            }
            To::TickOther(t) => {
                a.tick(&t);
                self.renewed += 1;
            }
            To::Todo(t) => a.open_note(&t.path, Some(t.line)),
            To::Picture(p) => a.show_picture(&p),
            To::File(p) => a.show_file(&p),
            To::Shelf(s) => a.open_shelf(&s, None),
            To::Write(l) => self.write(a, l),
            To::Copy(t) => {
                if a.os.copy(&t) {
                    a.sound(Sound::Choose);
                    a.toasts.with("copy", "Copied.", Act::None);
                }
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let path = self.path.clone();
        if let Some(e) = &mut self.ed {
            if p.key == Key::Char('e') && p.ctrl && !p.again {
                a.sound(Sound::Back);
                self.read(a);
                return true;
            }
            return e.key(a, &path, p);
        }
        if p.ctrl && p.shift && p.key == Key::Char('d') {
            a.open_sketch(Some(path));
            return true;
        }
        if p.ctrl && p.shift && p.key == Key::Char('w') {
            self.edit(a, None);
            if let Some(e) = &mut self.ed {
                e.calm_toggle(a);
            }
            return true;
        }
        let k = a.px();
        let line = if p.again { 64.0 } else { 120.0 } * k;
        if p.alt {
            return false;
        }
        match p.key {
            Key::Up => self.scroll_by(a, -line),
            Key::Down => self.scroll_by(a, line),
            Key::PageDown => self.scroll_by(a, a.g.h * 0.82),
            Key::PageUp => self.scroll_by(a, -a.g.h * 0.82),
            Key::Space if !p.ctrl => {
                let n = (0..self.laid.targets.len()).find(|i| self.target_id(*i) == a.ui.focus);
                if n.is_some_and(|n| matches!(self.laid.targets[n].to, To::Tick(_) | To::TickOther(_))) {
                    self.press(a, n.unwrap() as u32);
                } else {
                    self.scroll_by(a, a.g.h * if p.shift { -0.82 } else { 0.82 });
                }
            }
            Key::Home => {
                self.scroll.to = 0.0;
                self.bar = a.t;
            }
            Key::End => {
                self.scroll.to = self.scroll.max;
                self.bar = a.t;
            }
            Key::Right => self.next(a, 1),
            Key::Left => self.next(a, -1),
            Key::Tab => self.next(a, if p.shift { -1 } else { 1 }),
            Key::Char('q') if p.plain() => self.heading(a, -1),
            Key::Char('e') if p.plain() => self.heading(a, 1),
            Key::Char('e') if p.ctrl && !p.again => self.edit(a, None),
            Key::Enter if !p.again => match (0..self.laid.targets.len()).find(|i| self.target_id(*i) == a.ui.focus) {
                Some(n) => {
                    if !matches!(self.laid.targets[n].to, To::Tick(_) | To::TickOther(_)) {
                        a.sound(Sound::Select);
                    }
                    self.press(a, n as u32);
                }
                None if p.pad => self.next(a, 1),
                None => self.edit(a, None),
            },
            Key::Char('x') if p.plain() => {
                let n = (0..self.laid.targets.len())
                    .find(|i| self.target_id(*i) == a.ui.focus && matches!(self.laid.targets[*i].to, To::Tick(_) | To::TickOther(_)));
                match n {
                    Some(n) => self.press(a, n as u32),
                    None => a.sound(Sound::End),
                }
            }
            Key::Char('o') if p.plain() && !p.again => {
                let i = a.note_item(&path);
                a.options_here(i, false);
            }
            Key::Char('+' | '=') if p.ctrl => a.text_size(10),
            Key::Char('-') if p.ctrl => a.text_size(-10),
            Key::Char('0') if p.ctrl => a.text_size(100 - a.s.text as i32),
            Key::Char('t') if p.plain() && !p.again => a.add_todo(Some(&path)),
            _ => return false,
        }
        true
    }
    fn text(&mut self, a: &mut App, t: &str) {
        let p = self.path.clone();
        if let Some(e) = &mut self.ed {
            e.text(a, &p, t);
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        let k = a.px();
        match &mut self.ed {
            Some(e) => e.scroll.by(dy * 100.0 * k),
            None => {
                self.scroll.by(dy * 100.0 * k);
                self.bar = a.t;
            }
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let p = self.path.clone();
        match &mut self.ed {
            Some(e) => e.mouse(a, &p, m),
            None => {
                if let Mouse::Move(..) = m {
                    self.bar = self.bar.max(a.t - 0.85);
                }
                false
            }
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if let Some(e) = &mut self.ed {
            if e.back() {
                return true;
            }
            a.sound(Sound::Back);
            self.read(a);
            return true;
        }
        self.keep_place(a);
        a.shrink(&self.path);
        false
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        let pics: Vec<String> = paths.iter().filter(|p| is_picture(&p.replace('\\', "/"))).cloned().collect();
        if pics.is_empty() {
            return false;
        }
        let p = self.path.clone();
        if let Some(e) = &mut self.ed {
            e.put_pictures(a, &p, &pics);
            return true;
        }
        let n = a.put_pictures(&p, &pics);
        if n > 0 {
            self.renewed += 1;
            a.sound(Sound::Saved);
            a.toasts.plain(format!("{} added to {}.", capital(&amount(n, "picture")), stem(&p)));
        }
        true
    }
}
impl NotePage {
    /// Writes at a line: under a heading that's still empty, or at the end.
    pub fn write(&mut self, a: &mut App, line: usize) {
        self.edit(a, Some(line));
        if let Some(e) = &mut self.ed {
            e.make_room(line);
        }
    }
    /// The buttons at the top, and the name once you've read past it.
    fn draw_bar(&mut self, a: &mut App, past: f32) {
        let k = a.px();
        let (w, y) = (a.g.w, 14.0 * k);
        if past > 0.0 {
            a.g.blend(
                r(0.0, 0.0, w, 84.0 * k),
                0.0,
                (0.0, 0.0),
                (0.0, 84.0 * k),
                &[(0.0, a.dusk(0.96 * past)), (0.55, a.dusk(0.9 * past)), (1.0, a.dusk(0.0))],
            );
            a.g.text(stem(&self.path), w / 2.0 - w * 0.25, y + 9.0 * k, font(15.5 * k).weight(600).centre(), w * 0.5, white(0.95 * past));
        }
        let show = a.ui.ease(id("note buttons"), if a.no_mouse { 0.0 } else { 1.0 }, 0.2);
        a.ui.row = 9;
        let mut x = 18.0 * k;
        let mut list = vec![("arrow-left", 9001u32, x)];
        x = a.left_of_window() - 44.0 * k;
        list.push(("ellipsis", 9003, x));
        x -= 44.0 * k;
        list.push((if self.ed.is_some() { "check" } else { "pencil" }, 9002, x));
        if show > 0.01 {
            a.g.save();
            a.g.fade(show);
            for (icon, n, x) in list {
                let key = id(("note bar", n));
                let b = r(x, y, 38.0 * k, 38.0 * k);
                a.ui.put(&a.g, key, b, Act::Tell(n)).mouse_only = true;
                let hot = a.ui.hot(key);
                a.g.dot(b.cx(), b.cy(), b.w / 2.0, if hot { white(0.24) } else { night(0.4) });
                a.g.icon(icon, b.cx() - 9.5 * k, b.cy() - 9.5 * k, 19.0 * k, 2.0, white(1.0));
            }
            a.g.restore();
        }
        let bottom = 118.0 * a.u;
        let hints = self.hints(a);
        let (gw, gh) = (a.g.w, a.g.h);
        a.g.blend(
            r(0.0, gh - bottom, gw, bottom),
            0.0,
            (0.0, gh - bottom),
            (0.0, gh),
            &[(0.0, a.dusk(0.0)), (0.34, a.dusk(0.62)), (0.58, a.dusk(0.94)), (1.0, a.dusk(0.99))],
        );
        a.draw_hints(&hints);
        if let Some(e) = &self.ed {
            let t = e.state();
            a.g.text(&t, a.edge(), gh - 26.0 * a.u - a.m(12.0, 15.0) * 1.42, font(a.m(12.0, 15.0)), 400.0 * a.u, QUIET);
        }
    }
}

impl App {
    /// Opens a note for reading, at a line or where you left it.
    pub fn open_note(&mut self, path: &str, line: Option<usize>) {
        if !self.v.has(path) {
            return self.toasts.problem(format!("{} isn't there any more.", stem(path)));
        }
        if ext(path) != "md" {
            return if is_picture(path) { self.show_picture(path) } else { self.show_file(path) };
        }
        if self.top_view().is_some_and(|v| v.about().as_deref() == Some(path) && matches!(v.name(), "note" | "editor")) {
            return;
        }
        self.s.note_opened(path, self.now);
        self.grow_from(path);
        let mut p = NotePage::new(path);
        if let Some(l) = line {
            p.go_to(l);
        }
        self.sound(Sound::Open);
        self.open_box(Box::new(p), true);
    }
    /// Opens a note for writing at a line. usize::MAX is the end.
    pub fn write_at(&mut self, path: &str, line: usize) {
        if !self.v.has(path) {
            return;
        }
        self.s.note_opened(path, self.now);
        let mut p = NotePage::new(path);
        p.begun = true;
        p.write(self, line);
        self.open_box(Box::new(p), true);
    }
    /// Someone deleted it: the page goes as well.
    pub fn close_note(&mut self, path: &str) {
        for l in &mut self.views {
            if l.view.as_ref().is_some_and(|v| v.about().as_deref() == Some(path)) {
                l.closing = true;
                l.quiet = true;
            }
        }
        self.settle();
    }
    pub fn text_size(&mut self, d: i32) {
        self.s.text = (self.s.text as i32 + d).within(70, 200) as u32;
        self.s.dirty = true;
        self.toasts.hurry(self.t);
        self.toasts.with("a-large-small", format!("Text size {}%.", self.s.text), Act::None);
    }
    /// A link to a note that doesn't exist yet.
    pub fn missing_note(&mut self, name: &str, from: &str) {
        if from.starts_with("World/") || self.v.section_of(from).as_deref() == Some("World") {
            return self.choose_kind(Some(name));
        }
        let folder = match self.v.section_of(from) {
            Some(s) => s,
            None => folder_of(from).to_string(),
        };
        let name = name.to_string();
        let f = crate::boxes::Form::new("make", &format!("{name} doesn't exist yet"), "Make it")
            .fill("Name", &name, 1)
            .says({
                let f = folder.clone();
                move |_, _| format!("It becomes a new note in {}.", if f.is_empty() { "your vault" } else { &f })
            })
            .save(move |a, f| {
                let (t, fb) = if folder == "Projects" {
                    ("Project", "")
                } else if folder == "School" {
                    ("Class", "")
                } else {
                    ("", "")
                };
                let p = a.make_note(&folder, f.text(0), t, fb, "note", |t| t)?;
                a.renew();
                a.sound(Sound::Open);
                a.write_at(&p, usize::MAX);
                Ok(())
            });
        self.open(f);
    }
}
impl App {
    /// Does something in the note you're writing in.
    pub fn in_editor(&mut self, f: impl Fn(&mut Editor, &mut App) + 'static) {
        self.in_editor_at(move |e, a, _| f(e, a));
    }
    pub fn in_editor_at(&mut self, f: impl Fn(&mut Editor, &mut App, &str) + 'static) {
        let Some(i) = self.views.iter().rposition(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.name() == "editor")) else { return };
        self.with(i, |v, a| {
            if let Some(p) = v.any().and_then(|p| p.downcast_mut::<NotePage>()) {
                let path = p.path.clone();
                if let Some(e) = &mut p.ed {
                    f(e, a, &path);
                }
            }
        });
    }
}
