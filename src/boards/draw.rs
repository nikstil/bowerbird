//! How a board looks: on its page, small in the list, and as a picture to share.
use super::*;
use crate::base::Within;
use std::rc::Rc;

/// The size of normal text, in the board's units.
pub const TEXT: f32 = 16.0;
pub const PAD: (f32, f32) = (16.0, 14.0);
const DARK: Colour = [0.07, 0.075, 0.09, 1.0];

/// How a board is looked at: where its middle point (0, 0) is on the screen, and how large one unit is there.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lens {
    pub x: f32,
    pub y: f32,
    pub s: f32,
}
impl Lens {
    pub fn on(&self, b: R) -> R {
        r(self.x + b.x * self.s, self.y + b.y * self.s, b.w * self.s, b.h * self.s)
    }
    pub fn back(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.x) / self.s, (y - self.y) / self.s)
    }
    /// Everything of a board inside a box on the screen.
    pub fn fit(space: R, view: R, most: f32) -> Lens {
        let s = (view.w / space.w.max(1.0)).min(view.h / space.h.max(1.0)).min(most);
        Lens { x: view.cx() - space.cx() * s, y: view.cy() - space.cy() * s, s }
    }
}
/// What's special about this time that it's drawn.
#[derive(Default)]
pub struct Dress<'a> {
    /// The part of the screen in sight.
    pub view: R,
    /// Where everything is right now, if some of it is on its way.
    pub at: &'a [R],
    /// Only these are bright.
    pub bright: Option<&'a [String]>,
    /// Somebody is writing in this one, so its text isn't drawn.
    pub writing: Option<&'a str>,
    /// As sharp as it gets, for a file.
    pub fine: bool,
}

/// One paragraph of a card.
struct Block {
    text: String,
    marks: Vec<Mark>,
    t: Type,
    in_: f32,
    lead: Lead,
    above: f32,
}
enum Lead {
    None,
    Dot,
    Tick(bool),
    Number(String),
    Quote,
}
/// Takes the marks out of a line, and says which letters they were for.
fn plain_line(line: &str) -> (String, Vec<Mark>) {
    let (mut out, mut marks) = (String::new(), vec![]);
    let mut open: [Option<u32>; 4] = [None; 4];
    let mut at = 0u32;
    let mut rest = line;
    while !rest.is_empty() {
        // Links show their name.
        if let Some((inside, after)) = rest.strip_prefix("[[").and_then(|r| r.split_once("]]")) {
            let name = inside.rsplit('|').next().unwrap_or(inside);
            let name = if inside.contains('|') { name } else { last(name) };
            let from = at;
            out.push_str(name);
            at += name.encode_utf16().count() as u32;
            marks.push(Mark { from, to: at, line: true, ..Default::default() });
            rest = after;
            continue;
        }
        let kinds = [("**", 0), ("==", 1), ("~~", 2), ("*", 3)];
        if let Some((m, k)) = kinds.iter().find(|(m, _)| rest.starts_with(m)) {
            let after = &rest[m.len()..];
            let closes = open[*k].is_some();
            if closes || (after.contains(m) && !after.starts_with(' ')) {
                match open[*k].take() {
                    Some(from) => marks.push(Mark { from, to: at, bold: *k < 2, strike: *k == 2, italic: *k == 3, ..Default::default() }),
                    None => open[*k] = Some(at),
                }
                rest = after;
                continue;
            }
        }
        let c = rest.chars().next().unwrap();
        out.push(c);
        at += c.len_utf16() as u32;
        rest = &rest[c.len_utf8()..];
    }
    (out, marks)
}
/// The same, kept for the next picture: taking the text of every card apart in each one adds up on a full board.
fn blocks_of(text: &str) -> Rc<Vec<Block>> {
    thread_local!(static KEPT: std::cell::RefCell<std::collections::HashMap<String, Rc<Vec<Block>>>> = std::cell::RefCell::default());
    KEPT.with_borrow_mut(|k| {
        if let Some(l) = k.get(text) {
            return l.clone();
        }
        if k.len() > 1500 {
            k.clear();
        }
        let l = Rc::new(blocks(text));
        k.insert(text.into(), l.clone());
        l
    })
}
fn blocks(text: &str) -> Vec<Block> {
    let base = font(TEXT).height(1.45).lines(0);
    let mut l: Vec<Block> = vec![];
    let mut gap = 0.0;
    for line in text.lines() {
        let t = line.trim_start();
        if t.is_empty() {
            gap = 9.0;
            continue;
        }
        let deep = ((line.len() - t.len()) as f32 / 2.0).min(6.0) * 14.0;
        let head = t.chars().take_while(|c| *c == '#').count();
        let (body, ty, lead) = if (1..=6).contains(&head) && t[head..].starts_with(' ') {
            let size = [1.75, 1.45, 1.22, 1.08, 1.0, 1.0][head - 1];
            (&t[head + 1..], font(TEXT * size).height(1.28).lines(0).bold(), Lead::None)
        } else if let Some(b) = t.strip_prefix("- [ ] ") {
            (b, base, Lead::Tick(false))
        } else if let Some(b) = t.strip_prefix("- [x] ").or(t.strip_prefix("- [X] ")) {
            (b, base, Lead::Tick(true))
        } else if let Some(b) = t.strip_prefix("- ").or(t.strip_prefix("* ")) {
            (b, base, Lead::Dot)
        } else if let Some(b) = t.strip_prefix("> ") {
            (b, base.italic(), Lead::Quote)
        } else if let Some((n, b)) = t.split_once(". ").filter(|(n, _)| n.len() < 4 && n.chars().all(|c| c.is_ascii_digit())) {
            (b, base, Lead::Number(n.to_string()))
        } else {
            (t, base, Lead::None)
        };
        let (text, marks) = plain_line(body.trim_end());
        let above = if l.is_empty() {
            0.0
        } else if head > 0 {
            gap + 6.0
        } else {
            gap + 2.0
        };
        let in_ = deep + if matches!(lead, Lead::None) { 0.0 } else { 22.0 };
        l.push(Block { text, marks, t: ty, in_, lead, above });
        gap = 0.0;
    }
    l
}
impl App {
    /// How high a card has to be for all of its text.
    pub fn card_height(&self, text: &str, w: f32) -> f32 {
        let room = (w - PAD.0 * 2.0).max(20.0);
        let sum: f32 = blocks_of(text).iter().map(|b| b.above + self.g.rich(&b.text, &b.marks, b.t, (room - b.in_).max(10.0)).h).sum();
        (sum + PAD.1 * 2.0).max(TEXT * 1.45 + PAD.1 * 2.0)
    }
    fn card_text(&mut self, text: &str, b: R, ink: Colour, s: f32) {
        let l = blocks_of(text);
        let room = (b.w - PAD.0 * 2.0).max(20.0);
        let soft = |k: f32| [ink[0], ink[1], ink[2], ink[3] * k];
        let mut y = b.y + PAD.1;
        // Too small to read: lines instead of letters.
        if TEXT * s < 4.2 {
            for x in l.iter() {
                let h = x.t.size * 1.4;
                let long = x.text.chars().count() as f32 * x.t.size * 0.5;
                let lines = (long / (room - x.in_)).ceil().within(1.0, 40.0) as u32;
                y += x.above;
                for i in 0..lines {
                    if y + h > b.bottom() {
                        return;
                    }
                    let w = if i + 1 == lines { long - (room - x.in_) * i as f32 } else { room - x.in_ };
                    self.g.block(r(b.x + PAD.0 + x.in_, y + h * 0.3, w.max(8.0), h * 0.42), 3.0, soft(0.4));
                    y += h;
                }
            }
            return;
        }
        for x in l.iter() {
            y += x.above;
            if y > b.bottom() - 4.0 {
                break;
            }
            let w = self.g.rich(&x.text, &x.marks, x.t, (room - x.in_).max(10.0));
            let (lx, line) = (b.x + PAD.0 + x.in_ - 22.0, x.t.size * 1.45);
            let mid = y + line / 2.0;
            match &x.lead {
                Lead::None => {}
                Lead::Dot => self.g.dot(lx + 8.0, mid, 2.6, soft(0.85)),
                Lead::Tick(done) => {
                    self.g.ring(lx + 8.0, mid, 6.6, 1.5, soft(if *done { 0.4 } else { 0.8 }));
                    if *done {
                        self.g.icon("check", lx + 3.6, mid - 4.4, 8.8, 2.6, soft(0.7));
                    }
                }
                Lead::Number(n) => {
                    self.g.text(&format!("{n}."), lx, y, x.t.digits(), 22.0, soft(0.8));
                }
                Lead::Quote => self.g.block(r(lx + 6.0, y + 2.0, 3.0, w.h - 4.0), 1.5, soft(0.45)),
            }
            let done = matches!(x.lead, Lead::Tick(true));
            self.g.say(&w, b.x + PAD.0 + x.in_, y, soft(if done { 0.5 } else { 1.0 }));
            y += w.h;
        }
    }
    /// Draws a board. False if some of its pictures are still being loaded.
    pub fn draw_board(&mut self, b: &Board, lens: Lens, d: &Dress) -> bool {
        let mut there = true;
        let s = lens.s;
        let place = |i: usize| d.at.get(i).copied().unwrap_or(b.nodes[i].at);
        let bright = |i: usize| d.bright.is_none_or(|l| l.contains(&b.nodes[i].id));
        self.g.save();
        self.g.lens(lens.x, lens.y, s);
        // Frames lie under everything, large ones first.
        let mut frames: Vec<usize> = (0..b.nodes.len()).filter(|i| b.nodes[*i].is_frame()).collect();
        frames.sort_by(|x, y| (place(*y).w * place(*y).h).total_cmp(&(place(*x).w * place(*x).h)));
        for i in frames {
            let at = place(i);
            if !lens.on(at.grow(60.0)).meets(&d.view) {
                continue;
            }
            let What::Frame(label) = &b.nodes[i].what else { continue };
            let c = paper(&b.nodes[i].colour).map_or([0.72, 0.78, 0.9, 1.0], colours::paint_of);
            let k = if bright(i) { 1.0 } else { 0.12 };
            self.g.block(at, 18.0, [c[0], c[1], c[2], 0.075 * k]);
            self.g.frame(at, 18.0, (1.4 / s).max(1.2), [c[0], c[1], c[2], 0.42 * k]);
            if !label.is_empty() {
                let size = (13.0 * self.dpi / s).within(15.0, 90.0);
                self.g.text(label, at.x + 4.0, at.y - size * 1.6, font(size).bold(), at.w.max(120.0), [c[0], c[1], c[2], 0.95 * k]);
            }
        }
        // Where each card is in the list. (Looking both ends up by going through all cards adds up with many lines.)
        let index: std::collections::HashMap<&str, usize> = if b.edges.is_empty() {
            Default::default()
        } else {
            b.nodes.iter().enumerate().rev().map(|(i, n)| (n.id.as_str(), i)).collect()
        };
        for e in &b.edges {
            let (Some(&i), Some(&j)) = (index.get(e.from.0.as_str()), index.get(e.to.0.as_str())) else { continue };
            let k = if bright(i) && bright(j) { 1.0 } else { 0.1 };
            self.board_line(e, place(i), place(j), s, k, false);
        }
        for i in 0..b.nodes.len() {
            let n = &b.nodes[i];
            let at = place(i);
            if n.is_frame() || !lens.on(at.grow(30.0)).meets(&d.view) {
                continue;
            }
            self.g.save();
            if !bright(i) {
                self.g.fade(0.1);
            }
            there &= self.board_node(n, at, s, d);
            self.g.restore();
        }
        self.g.restore();
        there
    }
    /// A line between two boxes. Drawn in the board's units.
    pub fn board_line(&mut self, e: &Edge, a: R, b: R, s: f32, k: f32, lit: bool) {
        let c = paper(&e.colour).map_or([0.8, 0.85, 0.94, 1.0], colours::paint_of);
        let ([p0, p1, p2, p3], (_, to_side)) = path_of(e, a, b);
        let (w, c) = if lit { ((3.0 / s).max(3.0), accent(k)) } else { ((1.8 / s).max(2.2), [c[0], c[1], c[2], 0.72 * k]) };
        self.g.curve(p0, p1, p2, p3, w, c);
        let head = (w * 3.4).max(8.0);
        let arrow = |(x, y): (f32, f32), (dx, dy): (f32, f32)| {
            for side in [1.0, -1.0] {
                self.g.line(x, y, x + (dx - dy * side * 0.72) * head, y + (dy + dx * side * 0.72) * head, w, c);
            }
        };
        if e.arrows.1 {
            arrow(p3, to_side.way());
        }
        if e.arrows.0 {
            let from = e.from.1.unwrap_or_else(|| Side::between(a, b).0);
            arrow(p0, from.way());
        }
        if !e.label.is_empty() && 14.0 * s > 5.0 {
            let (x, y) = on_curve([p0, p1, p2, p3], 0.5);
            let t = self.g.words(&e.label, font(14.0).weight(600).centre(), 220.0);
            let wide = self.g.wide(&e.label, font(14.0).weight(600)).min(220.0) + 20.0;
            let r_ = r(x - wide / 2.0, y - t.h / 2.0 - 5.0, wide, t.h + 10.0);
            self.g.block(r_, 9.0, rgba(18, 23, 34, 0.96 * k));
            self.g.frame(r_, 9.0, 1.2, [c[0], c[1], c[2], 0.5 * k]);
            self.g.say(&t, x - 110.0, y - t.h / 2.0, white(0.95 * k));
        }
    }
    /// Which size of a picture is good enough for this place on the screen.
    pub(super) fn board_picture(&mut self, src: &Src, w: f32, h: f32, fine: bool) -> (Option<Rc<Pic>>, bool) {
        let tall = self.pics.full.1 as f32;
        let small = w <= tall * 0.6 && h <= tall * 0.25;
        let size = if fine {
            Size::Whole
        } else if small {
            Size::Small
        } else if w.max(h) <= 1400.0 {
            Size::Page
        } else {
            Size::Whole
        };
        match self.pics.get(src, size) {
            Some(p) => (Some(p), true),
            None => (self.pics.get(src, Size::Small), false),
        }
    }
    fn board_node(&mut self, n: &Node, b: R, s: f32, d: &Dress) -> bool {
        const ROUND: f32 = 12.0;
        let mut there = true;
        let colour = paper(&n.colour);
        if s > 0.35 && !d.fine {
            self.g.shadow(b, 16.0, 0.34);
        }
        let edge = (1.0 / s).max(1.0);
        let card = |g: &Gfx, b: R| {
            let c = colour.map_or(rgba(30, 37, 53, 1.0), |c| mix(rgba(26, 32, 46, 1.0), colours::paint_of(c), 0.26));
            g.block(b, ROUND, c);
            let rim = colour.map_or(white(0.13), |c| {
                let c = colours::paint_of(c);
                [c[0], c[1], c[2], 0.75]
            });
            g.frame(b.grow(-0.5 * edge), ROUND, edge, rim);
        };
        match &n.what {
            What::Text(t) => {
                if let Some((c, name)) = n.swatch() {
                    let ink = colours::ink_on(c);
                    self.g.block(b, ROUND, colours::paint_of(c));
                    let (size, code) = ((b.w * 0.085).within(9.0, 17.0), colours::hex(c));
                    let name = if name.is_empty() { colours::name(c) } else { name };
                    if size * s > 4.0 && b.h > size * 4.2 {
                        self.g.text(&name, b.x + size * 0.9, b.bottom() - size * 3.5, font(size).bold(), b.w - size * 1.6, ink);
                        self.g.text(
                            &code,
                            b.x + size * 0.9,
                            b.bottom() - size * 2.1,
                            font(size * 0.86).digits(),
                            b.w - size * 1.6,
                            [ink[0], ink[1], ink[2], 0.8],
                        );
                    }
                    return true;
                }
                let ink = match colour {
                    Some(c) => {
                        self.g.block(b, ROUND, colours::paint_of(c));
                        self.g.blend(b, ROUND, (0.0, b.y), (0.0, b.bottom()), &[(0.0, white(0.16)), (1.0, white(0.0))]);
                        if colours::contrast(c, [18, 19, 23]) > 4.0 { DARK } else { white(1.0) }
                    }
                    None => {
                        card(&self.g, b);
                        white(0.96)
                    }
                };
                if d.writing != Some(n.id.as_str()) {
                    self.card_text(t, b, ink, s);
                }
            }
            What::File(p, part) => {
                if !self.v.has(p) {
                    card(&self.g, b);
                    self.g.icon("file-x", b.x + 16.0, b.y + 16.0, 22.0, 1.8, white(0.55));
                    self.g.text(
                        &format!("{} isn't there any more", last(p)),
                        b.x + 16.0,
                        b.y + 46.0,
                        font(14.0).lines(3),
                        b.w - 32.0,
                        QUIET,
                    );
                    return true;
                }
                let src = self.file_src(p);
                if is_picture(p) {
                    let (pic, good) = self.board_picture(&src, b.w * s, b.h * s, d.fine);
                    there = good;
                    match pic {
                        Some(pic) => self.g.image(&pic, b, ROUND * 0.8, 1.0, (0.5, 0.5)),
                        None => self.g.block(b, ROUND * 0.8, white(0.07)),
                    }
                    if let Some(c) = colour {
                        self.g.frame(b, ROUND * 0.8, 3.0, colours::paint_of(c));
                    }
                } else if ext(p) == "md" {
                    card(&self.g, b);
                    there = self.board_note(p, part, b, s, d);
                } else {
                    card(&self.g, b);
                    let film = crate::media::is_film(p);
                    if film {
                        let (pic, good) = (self.pics.get(&Src::Thumb(self.v.full(p)), Size::Card), true);
                        there = good;
                        if let Some(pic) = pic {
                            self.g.image(&pic, b, ROUND * 0.8, 1.0, (0.5, 0.5));
                        }
                        self.g.dot(b.cx(), b.cy(), 24.0, rgba(8, 11, 18, 0.66));
                        self.g.icon("play", b.cx() - 9.0, b.cy() - 10.0, 20.0, 2.2, white(1.0));
                    } else {
                        let icon = if ext(p) == "canvas" { "layout-dashboard" } else { "file" };
                        self.g.icon(icon, b.x + 16.0, b.y + 16.0, 24.0, 1.8, accent(0.95));
                        self.g.text(stem(p), b.x + 16.0, b.y + 50.0, font(16.0).bold().lines(2), b.w - 32.0, white(1.0));
                        self.g.text(&type_name(&ext(p)), b.x + 16.0, b.bottom() - 32.0, font(13.0), b.w - 32.0, QUIET);
                    }
                }
            }
            What::Link(u) => {
                card(&self.g, b);
                self.g.icon("globe", b.x + 16.0, b.y + 16.0, 22.0, 1.8, accent(0.95));
                let site = site_of(u);
                self.g.text(if site.is_empty() { u } else { &site }, b.x + 48.0, b.y + 15.0, font(16.0).bold(), b.w - 60.0, white(1.0));
                let tail = u.splitn(4, '/').nth(3).unwrap_or("").trim_end_matches('/').to_string();
                self.g.text(
                    &decode(&tail),
                    b.x + 16.0,
                    b.y + 48.0,
                    font(13.5).lines(((b.h - 60.0) / 18.0).max(1.0) as u32),
                    b.w - 32.0,
                    QUIET,
                );
            }
            What::Other => {
                card(&self.g, b);
                self.g.icon("shapes", b.x + 16.0, b.y + 16.0, 22.0, 1.8, white(0.6));
                self.g.text("Made by another program", b.x + 16.0, b.y + 46.0, font(14.0).lines(2), b.w - 32.0, QUIET);
            }
            What::Frame(_) => {}
        }
        there
    }
    /// A note as a card: its picture, its name and how it begins.
    fn board_note(&mut self, p: &str, part: &str, b: R, s: f32, d: &Dress) -> bool {
        let mut there = true;
        let mut y = b.y + 14.0;
        if let Some(c) = self.v.cover_of(p).filter(|_| b.h > 150.0) {
            let h = (b.h * 0.56).min(b.w * 0.72);
            let src = self.file_src(&c);
            let at = r(b.x + 5.0, b.y + 5.0, b.w - 10.0, h - 5.0);
            let (pic, good) = self.board_picture(&src, at.w * s, at.h * s, d.fine);
            there = good;
            match pic {
                Some(pic) => self.g.image(&pic, at, 8.0, 1.0, (0.5, 0.3)),
                None => self.g.block(at, 8.0, white(0.06)),
            }
            y = b.y + h + 10.0;
        }
        if 15.0 * s < 3.6 {
            self.g.block(r(b.x + 16.0, y + 4.0, b.w * 0.6, 9.0), 3.0, white(0.6));
            return there;
        }
        let kind = self.v.kind_of(p);
        let icon = kind.map_or("file-text", |k| k.icon);
        self.g.icon(icon, b.right() - 32.0, y + 2.0, 17.0, 1.8, white(0.5));
        let name = if part.is_empty() { stem(p).to_string() } else { part.rsplit('#').next().unwrap_or(part).to_string() };
        let t = self.g.words(&name, font(17.0).bold().height(1.25).lines(2), b.w - 58.0);
        self.g.say(&t, b.x + 16.0, y, white(1.0));
        y += t.h + 5.0;
        let lines = ((b.bottom() - 10.0 - y) / 19.0).floor();
        if lines >= 1.0 {
            let text = if part.is_empty() { self.v.summary_of(p) } else { self.part_of(p, part) };
            self.g.text(&text, b.x + 16.0, y, font(14.0).height(1.36).lines(lines as u32), b.w - 32.0, QUIET);
        }
        there
    }
    /// The text under a heading of a note.
    fn part_of(&self, p: &str, part: &str) -> String {
        let want = fold(part.rsplit('#').next().unwrap_or(part));
        let Some(n) = self.v.note(p) else { return String::new() };
        let mut l = n
            .lines()
            .skip_while(|l| !(l.starts_with('#') && fold(l.trim_start_matches('#').trim()) == want))
            .skip(1)
            .take_while(|l| !l.starts_with('#'));
        let text: Vec<String> = l.by_ref().map(|l| plain(l.trim_start_matches(['-', ' ']))).filter(|l| !l.is_empty()).take(6).collect();
        text.join(" ")
    }
}

/// The curve of a line: where it begins, two points it bends towards, and where it ends. Also its sides.
pub fn path_of(e: &Edge, a: R, b: R) -> ([(f32, f32); 4], (Side, Side)) {
    let best = Side::between(a, b);
    let (f, t) = (e.from.1.unwrap_or(best.0), e.to.1.unwrap_or(best.1));
    let (p0, p3) = (f.of(a), t.of(b));
    let d = ((p3.0 - p0.0).hypot(p3.1 - p0.1) * 0.46).within(20.0, 260.0);
    let ((fx, fy), (tx, ty)) = (f.way(), t.way());
    ([p0, (p0.0 + fx * d, p0.1 + fy * d), (p3.0 + tx * d, p3.1 + ty * d), p3], (f, t))
}
pub fn on_curve(p: [(f32, f32); 4], t: f32) -> (f32, f32) {
    let k = 1.0 - t;
    let (a, b, c, d) = (k * k * k, 3.0 * k * k * t, 3.0 * k * t * t, t * t * t);
    (a * p[0].0 + b * p[1].0 + c * p[2].0 + d * p[3].0, a * p[0].1 + b * p[1].1 + c * p[2].1 + d * p[3].1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_in_a_card_become_looks() {
        let (t, m) = plain_line("A **bold** word, [[Places/Frostgate|the port]] and 2 * 3");
        assert_eq!(t, "A bold word, the port and 2 * 3");
        assert_eq!(m.iter().map(|m| (m.from, m.to, m.bold)).collect::<Vec<_>>(), [(2, 6, true), (13, 21, false)]);
        let l = blocks("# Title\n\n- one\n  - [x] two\n3. three");
        assert_eq!(l.iter().map(|b| b.text.as_str()).collect::<Vec<_>>(), ["Title", "one", "two", "three"]);
        assert!(matches!(l[2].lead, Lead::Tick(true)) && l[2].in_ > l[1].in_);
    }
    #[test]
    fn a_lens_goes_both_ways() {
        let l = Lens::fit(r(100.0, 100.0, 200.0, 100.0), r(0.0, 0.0, 800.0, 600.0), 3.0);
        assert_eq!(l.on(r(100.0, 100.0, 200.0, 100.0)), r(100.0, 150.0, 600.0, 300.0));
        assert_eq!(l.back(100.0, 150.0), (100.0, 100.0));
    }
}
