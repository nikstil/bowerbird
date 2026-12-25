//! A round of cards: one large card at a time that turns over, four answers to choose from, or a
//! mock exam of twenty questions.
use super::*;
use crate::base::Within;
use crate::{gfx::*, paint::Rand, parts::*, pics::Size, sounds::Sound};
use std::collections::VecDeque;

const FLIP: u32 = 1;
const NEXT: u32 = 2;
const ONCE_MORE: u32 = 3;
const CLOSE: u32 = 4;
const GUESSED: u32 = 5;
const UNDO: u32 = 6;
const GRADE: u32 = 10;
const PICK: u32 = 20;
/// Questions in a mock exam.
const MOCK: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Cards,
    Choose,
    Exam,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// It turns over, and you say yourself how it went.
    Flip,
    /// Four answers.
    Words,
    /// The meaning is shown, and four words to choose from.
    Swapped,
    /// Four pictures.
    Pictures,
}
#[derive(Clone, Debug)]
struct Question {
    card: usize,
    way: Way,
    /// The cards whose answers you can choose from. For true or false there are none.
    options: Vec<usize>,
    right: usize,
}
pub struct Round {
    deck: Rc<Deck>,
    mode: Mode,
    /// What it's called when it isn't about the whole deck.
    part: String,
    queue: VecDeque<usize>,
    now: Option<Question>,
    flipped: bool,
    picked: Option<usize>,
    /// The card has just come: that's where you are now.
    aim: bool,
    /// When this card came, and when it was turned over or answered.
    came: f64,
    turned: f64,
    /// The card before this one, on its way out, and to which side.
    left: Option<(Question, f32, bool)>,
    before: Option<(Question, Option<Trace>, bool)>,
    /// How each question went: 0 wrong, 1 hard, 2 right.
    marks: Vec<u8>,
    all: usize,
    wrong: Vec<usize>,
    began: f64,
    ended: Option<f64>,
    seconds: f64,
    rand: Rand,
    row: Column,
}
impl Round {
    pub fn new(a: &mut App, deck: Rc<Deck>, mode: Mode, chapter: Option<usize>) -> Round {
        let mut rand = Rand::new((a.now as u32).wrapping_mul(2654435761) ^ deck.cards.len() as u32);
        let mut shuffled = |mut l: Vec<usize>| {
            for i in (1..l.len()).rev() {
                l.swap(i, (rand.next() * (i + 1) as f64) as usize);
            }
            l
        };
        let mem = &a.practise.learned.cards;
        let t = |i: usize| mem.get(&deck.cards[i].key).copied().unwrap_or_default();
        let list = match mode {
            Mode::Cards => {
                let mut l = a.for_today(&deck, chapter);
                if l.is_empty() {
                    // Nothing waits: the ones you know least, new ones too.
                    l = shuffled((0..deck.cards.len()).filter(|i| chapter.is_none_or(|c| deck.cards[*i].chapter == c)).collect());
                    let mem = &a.practise.learned.cards;
                    l.sort_by(|x, y| {
                        let k = |i: usize| mem.get(&deck.cards[i].key).map_or(0.85, |t| t.knows(a.now));
                        k(*x).total_cmp(&k(*y))
                    });
                    l.truncate(12);
                }
                l.truncate(30);
                l
            }
            // Mostly what you've seen, the least known first, then what's new.
            Mode::Choose => {
                let mut l = shuffled((0..deck.cards.len()).filter(|i| deck.cards[*i].kind != Kind::Points).collect());
                l.sort_by_key(|i| {
                    let t = t(*i);
                    if t.seen == 0 { 700 } else { (t.knows(a.now) * 1000.0) as i32 }
                });
                l.truncate(15);
                shuffled(l)
            }
            Mode::Exam => {
                let l = shuffled((0..deck.cards.len()).filter(|i| deck.cards[*i].kind != Kind::Points).collect());
                // As many from every chapter as it has a share in.
                let mut out: Vec<usize> = vec![];
                let mut by: Vec<Vec<usize>> = vec![vec![]; deck.chapters.len()];
                for i in l {
                    by[deck.cards[i].chapter].push(i);
                }
                by.retain(|c| !c.is_empty());
                while out.len() < MOCK && by.iter().any(|c| !c.is_empty()) {
                    for c in &mut by {
                        if let Some(i) = c.pop() {
                            out.push(i);
                        }
                    }
                }
                out.truncate(MOCK);
                shuffled(out)
            }
        };
        let part = chapter.map(|c| deck.chapters[c].clone()).unwrap_or_default();
        Round::of(a, deck, mode, part, list)
    }
    /// What keeps going wrong.
    pub fn weak(a: &mut App, deck: Rc<Deck>) -> Round {
        let mem = &a.practise.learned.cards;
        let mut l: Vec<(usize, f32)> =
            (0..deck.cards.len()).filter_map(|i| mem.get(&deck.cards[i].key).filter(|t| t.weak()).map(|t| (i, t.knows(a.now)))).collect();
        l.sort_by(|a, b| a.1.total_cmp(&b.1));
        let l = l.into_iter().take(20).map(|x| x.0).collect();
        Round::of(a, deck, Mode::Cards, "Weak spots".into(), l)
    }
    fn of(a: &App, deck: Rc<Deck>, mode: Mode, part: String, list: Vec<usize>) -> Round {
        let mut r = Round {
            deck,
            mode,
            part,
            all: list.len(),
            queue: list.into(),
            now: None,
            flipped: false,
            picked: None,
            aim: true,
            came: a.t,
            turned: 0.0,
            left: None,
            before: None,
            marks: vec![],
            wrong: vec![],
            began: a.t,
            ended: None,
            seconds: 0.0,
            rand: Rand::new(a.now as u32 ^ 77),
            row: Default::default(),
        };
        r.next(a);
        r
    }
    /// Three others that could be the answer: of the same kind, from nearby, about as long.
    fn others(&mut self, n: usize, way: Way) -> Vec<usize> {
        let d = self.deck.clone();
        let c = &d.cards[n];
        let said = |i: usize| if way == Way::Swapped { &d.cards[i].front } else { &d.cards[i].back };
        let first = |t: &str| t.split_whitespace().next().unwrap_or("").to_lowercase();
        let mut l: Vec<(usize, f64)> = (0..d.cards.len())
            .filter(|i| {
                *i != n
                    && d.cards[*i].kind == c.kind
                    && d.cards[*i].picture.is_some() == c.picture.is_some()
                    && fold(said(*i)) != fold(said(n))
                    && !said(*i).is_empty()
            })
            .map(|i| {
                let o = &d.cards[i];
                let (x, y) = (said(i).chars().count() as f64, said(n).chars().count() as f64);
                let like = (o.chapter == c.chapter) as u8 as f64 * 1.2 + (first(&o.front) == first(&c.front)) as u8 as f64 * 1.5
                    - (x - y).abs() / (x + y) * 2.0;
                (i, -like + self.rand.next() * 1.8)
            })
            .collect();
        l.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut out: Vec<usize> = vec![];
        for (i, _) in l {
            if out.len() < 3 && !out.iter().any(|o| fold(said(*o)) == fold(said(i))) {
                out.push(i);
            }
        }
        out
    }
    fn ask(&mut self, n: usize) -> Question {
        let c = self.deck.cards[n].clone();
        if self.mode == Mode::Cards || c.kind == Kind::Points {
            return Question { card: n, way: Way::Flip, options: vec![], right: 0 };
        }
        if c.kind == Kind::Truth {
            return Question { card: n, way: Way::Words, options: vec![], right: (c.back != "True") as usize };
        }
        let way = match (c.kind, c.picture.is_some(), self.rand.next()) {
            (_, true, x) if x < 0.4 => Way::Pictures,
            (Kind::Term, _, x) if x < 0.5 => Way::Swapped,
            _ => Way::Words,
        };
        let mut l = self.others(n, way);
        if l.len() < 2 {
            return Question { card: n, way: Way::Flip, options: vec![], right: 0 };
        }
        let right = (self.rand.next() * (l.len() + 1) as f64) as usize;
        l.insert(right, n);
        Question { card: n, way, options: l, right }
    }
    fn next(&mut self, a: &App) {
        self.flipped = false;
        self.picked = None;
        self.came = a.t;
        self.aim = true;
        self.now = self.queue.pop_front().map(|n| self.ask(n));
        if self.now.is_none() {
            self.ended = Some(a.t);
            self.seconds = a.t - self.began;
        }
    }
    fn over(&self) -> bool {
        self.now.is_none()
    }
    /// Writes down how it went, and brings the next one.
    fn grade(&mut self, a: &mut App, g: Grade) {
        let Some(q) = self.now.take() else { return };
        let c = &self.deck.cards[q.card];
        let was = a.practise.learned.cards.get(&c.key).copied();
        let until = a.until(&self.deck, c.key);
        let retry = self.wrong.contains(&q.card);
        a.practise.learned.answer(c.key, g, a.now, until);
        a.s.add("cards");
        let bad = g == Grade::Again;
        if bad {
            if !retry {
                self.wrong.push(q.card);
            }
            // It comes back a few cards later.
            if self.mode == Mode::Cards {
                let at = self.queue.len().min(4);
                self.queue.insert(at, q.card);
            }
        }
        if !(bad && self.mode == Mode::Cards) {
            self.marks.push(if retry || bad {
                0
            } else if g == Grade::Hard {
                1
            } else {
                2
            });
        }
        self.before = Some((q.clone(), was, bad));
        self.left = Some((q, if bad { -1.0 } else { 1.0 }, self.flipped));
        a.sound(if self.mode == Mode::Exam {
            Sound::Select
        } else if bad {
            Sound::End
        } else {
            Sound::Tick
        });
        self.next(a);
        if self.over() {
            self.finish(a);
        }
    }
    fn finish(&mut self, a: &mut App) {
        if self.mode == Mode::Exam {
            let good = self.marks.iter().filter(|m| **m > 0).count();
            let points = (good as f32 / self.marks.len().max(1) as f32 * 20.0 * 2.0).round() / 2.0;
            let l = a.practise.learned.mocks.entry(self.deck.id.clone()).or_default();
            l.push((a.now, points));
            if l.len() > 40 {
                l.remove(0);
            }
            a.practise.learned.changed();
        }
        a.s.add("rounds");
        a.sound(Sound::Trophy);
        a.check_trophies();
        a.ui.want = Some(id(("round", if self.wrong.is_empty() { CLOSE } else { ONCE_MORE })));
    }
    /// The answer before this one didn't count.
    fn take_back(&mut self, a: &mut App) {
        let Some((q, was, bad)) = self.before.take() else { return };
        let key = self.deck.cards[q.card].key;
        match was {
            Some(t) => {
                a.practise.learned.cards.insert(key, t);
            }
            None => {
                a.practise.learned.cards.remove(&key);
            }
        }
        if let Some(d) = a.practise.learned.days.get_mut(&a.now.div_euclid(DAY)) {
            d.0 = d.0.saturating_sub(1);
            d.1 = d.1.saturating_sub(!bad as u32);
        }
        a.practise.learned.changed();
        if bad && self.mode == Mode::Cards {
            if let Some(i) = self.queue.iter().position(|c| *c == q.card) {
                self.queue.remove(i);
            }
        } else {
            self.marks.pop();
        }
        if bad {
            self.wrong.retain(|w| *w != q.card);
        }
        if let Some(n) = self.now.take() {
            self.queue.push_front(n.card);
        }
        self.ended = None;
        self.left = None;
        self.now = Some(q);
        self.flipped = false;
        self.picked = None;
        self.aim = true;
        self.came = a.t;
        a.sound(Sound::Back);
    }
    fn flip(&mut self, a: &mut App) {
        self.flipped = !self.flipped;
        self.turned = a.t;
        a.sound(Sound::Page);
        if self.flipped {
            a.ui.want = Some(id(("round", GRADE + 2)));
        }
    }
    fn pick(&mut self, a: &mut App, n: usize) {
        let Some(q) = &self.now else { return };
        if q.way == Way::Flip || n >= q.options.len().max(2) {
            return;
        }
        if self.mode == Mode::Exam {
            let good = n == q.right;
            return self.grade(a, if good { Grade::Good } else { Grade::Again });
        }
        if self.picked.is_some() {
            return;
        }
        self.picked = Some(n);
        self.turned = a.t;
        a.sound(if n == q.right { Sound::Tick } else { Sound::Problem });
        a.ui.want = Some(id(("round", NEXT)));
    }
    /// What an option says.
    fn option(&self, q: &Question, i: usize) -> String {
        match q.options.get(i) {
            None => if i == 0 { "True" } else { "False" }.into(),
            Some(c) if q.way == Way::Swapped => self.deck.cards[*c].front.clone(),
            Some(c) => self.deck.cards[*c].back.clone(),
        }
    }
    /// Text as large as fits.
    fn fitted(a: &mut App, t: &str, bold: bool, w: f32, h: f32, sizes: (f32, f32)) -> Rc<Words> {
        let mut size = sizes.0;
        loop {
            let f = font(size).weight(if bold { 700 } else { 500 }).lines(14).height(1.24).apart(-0.01);
            let l = a.g.words(t, f, w);
            if l.h <= h || size <= sizes.1 {
                return l;
            }
            size *= 0.88;
        }
    }
    /// A picture as large as fits, whole.
    fn picture(&self, a: &mut App, p: &std::path::Path, b: R, radius: f32) -> R {
        let src = Src::File(p.to_path_buf(), 0);
        let Some(pic) = a.pics.get(&src, Size::Page) else {
            a.g.block(b.zoomed(0.6), radius, white(0.05));
            return b;
        };
        let k = (b.w / pic.w).min(b.h / pic.h);
        let (w, h) = (pic.w * k, pic.h * k);
        let at = r(b.cx() - w / 2.0, b.cy() - h / 2.0, w, h);
        a.art(&src, Size::Page, at, radius, (0.5, 0.5));
        at
    }
    /// One side of a card.
    fn side(&self, a: &mut App, b: R, q: &Question, back: bool, since: f32) {
        let u = a.u;
        let c = self.deck.cards[q.card].clone();
        a.g.shadow(b, 34.0 * u, 0.42);
        a.g.block(b, 26.0 * u, if back { mix(rgba(24, 31, 46, 0.985), accent(1.0), 0.05) } else { rgba(20, 26, 38, 0.985) });
        a.g.blend(b, 26.0 * u, (0.0, b.y), (0.0, b.bottom()), &[(0.0, white(0.07)), (0.5, white(0.0))]);
        a.g.frame(b, 26.0 * u, a.px(), white(0.12));
        let pad = a.m(26.0, 40.0);
        let i = r(b.x + pad, b.y + pad, b.w - pad * 2.0, b.h - pad * 2.0);
        let small = font(a.m(12.5, 16.0)).weight(600).apart(0.02);
        let chapter = &self.deck.chapters[c.chapter];
        a.g.text(if chapter.is_empty() { &self.deck.name } else { chapter }, i.x, i.y - 4.0 * u, small, i.w * 0.7, accent(0.95));
        let new = !a.practise.learned.cards.contains_key(&c.key);
        if new && !back {
            a.g.text("New", i.x, i.y - 4.0 * u, small.right(), i.w, QUIET);
        }
        let mut area = r(i.x, i.y + small.size * 2.0, i.w, i.h - small.size * 2.0);
        let front = if q.way == Way::Swapped {
            if c.more.is_empty() { c.back.clone() } else { format!("{} ({})", c.back, c.more) }
        } else {
            c.front.clone()
        };
        if let Some(p) = c.picture.as_ref().filter(|_| q.way != Way::Pictures) {
            // The picture on the left and the words beside it, or above them when it's narrow.
            let share = if back {
                0.44
            } else if front.is_empty() {
                1.0
            } else {
                0.72
            };
            if b.w > b.h * 1.15 && back {
                let pw = area.w * share;
                self.picture(a, p, r(area.x, area.y, pw, area.h), 12.0 * u);
                area = r(area.x + pw + pad, area.y, area.w - pw - pad, area.h);
            } else {
                let ph = area.h * share;
                self.picture(a, p, r(area.x, area.y, area.w, ph), 12.0 * u);
                area = r(area.x, area.y + ph + 14.0 * u, area.w, area.h - ph - 14.0 * u);
            }
        }
        let big = (a.m(34.0, 54.0), a.m(15.0, 19.0));
        if !back {
            let front = match c.kind {
                Kind::Truth => format!("True or false?\n{front}"),
                _ => front,
            };
            let t =
                Self::fitted(a, &front, true, area.w, area.h, if c.picture.is_some() { (a.m(22.0, 32.0), a.m(14.0, 18.0)) } else { big });
            a.g.say(&t, area.x, area.cy() - t.h / 2.0, white(1.0));
            return;
        }
        // The question in short, the answer large, and what else there's to know.
        let mut l: Vec<(Rc<Words>, Colour, f32)> = vec![];
        if !c.front.is_empty() {
            let f = font(a.m(14.0, 18.5)).lines(3).height(1.35);
            // A sentence with a gap is whole again.
            let said = if c.kind == Kind::Blank { c.front.replace("_____", &c.back) } else { c.front.clone() };
            l.push((a.g.words(&said, f, area.w), QUIET, 12.0 * u));
        }
        if !c.back.is_empty() {
            let room = area.h * if c.more.is_empty() && c.points.is_empty() { 0.7 } else { 0.5 };
            l.push((Self::fitted(a, &c.back, true, area.w, room, (a.m(30.0, 46.0), a.m(15.0, 19.0))), white(1.0), 12.0 * u));
        }
        for p in c.points.iter().take(9) {
            l.push((a.g.words(&format!("•  {p}"), font(a.m(15.5, 20.0)).lines(3).height(1.35), area.w), white(0.92), 7.0 * u));
        }
        if !c.more.is_empty() {
            l.push((a.g.words(&c.more, font(a.m(14.5, 18.5)).lines(5).height(1.4), area.w), white(0.78), 0.0));
        }
        let h: f32 = l.iter().map(|x| x.0.h + x.2).sum();
        let mut y = area.y + ((area.h - h) / 2.0).max(0.0);
        for (n, (t, col, gap)) in l.iter().enumerate() {
            let k = smooth(((since - 0.16 - n as f32 * 0.05) / 0.25).within(0.0, 1.0));
            let k = if a.ui.calm { 1.0 } else { k };
            a.g.save();
            a.g.fade(k);
            a.g.shift(0.0, (1.0 - k) * 10.0 * u);
            a.g.say(t, area.x, y, *col);
            a.g.restore();
            y += t.h + gap;
        }
    }
    /// The end: how it went, and what to look at again.
    fn draw_end(&mut self, a: &mut App, y: f32) {
        let u = a.u;
        let at = self.ended.unwrap_or(a.t);
        let (w, h) = (a.g.w, a.g.h);
        let good = self.marks.iter().filter(|m| **m > 0).count();
        let share = good as f32 / self.marks.len().max(1) as f32;
        let k = smooth(a.ui.since(at, 0.1, 0.9));
        let split = !self.wrong.is_empty() && w > 900.0 * a.dpi;
        let cx = if split { w * 0.3 } else { w / 2.0 };
        let ring = a.m(84.0, 128.0).min((h - y) * 0.2);
        let cy = y + (h - y) * 0.3;
        a.g.ring(cx, cy, ring, 12.0 * u, white(0.12));
        if share * k > 0.002 {
            a.g.arc(cx, cy, ring, share * k, 12.0 * u, accent(1.0));
        }
        let (big, small) = if self.mode == Mode::Exam {
            // Half points count, as they do at school.
            let p = (share * 40.0).round() / 2.0;
            (if k < 1.0 { format!("{}", (p * k).floor()) } else { p.to_string() }, "out of 20")
        } else {
            (format!("{}", (good as f32 * k).round()), if good == self.marks.len() { "all right" } else { "right" })
        };
        let t = a.g.words(&big, font(ring * 0.78).bold().digits(), ring * 2.0);
        a.g.say(&t, cx - t.w / 2.0, cy - t.h * 0.62, white(1.0));
        let s = a.g.words(small, font(ring * 0.2), ring * 2.0);
        a.g.say(&s, cx - s.w / 2.0, cy + t.h * 0.32, QUIET);
        let title = if self.mode == Mode::Exam {
            if share >= 0.8 {
                "That's a strong exam"
            } else if share >= 0.5 {
                "You'd pass"
            } else {
                "Not there yet"
            }
        } else if share >= 0.999 {
            "All of them"
        } else if share >= 0.7 {
            "Well done"
        } else {
            "Good practice"
        };
        let t = a.g.words(title, font(a.m(28.0, 44.0)).bold().apart(-0.015), w * 0.8);
        let ty = cy + ring + 30.0 * u;
        a.g.say(&t, cx - t.w / 2.0, ty, white(1.0));
        let min = (self.seconds / 60.0).round() as usize;
        let line = format!(
            "{} in {}{}",
            amount(self.marks.len(), "card"),
            if min == 0 { "less than a minute".to_string() } else { amount(min, "minute") },
            match a.practise.learned.streak(a.now) {
                0 | 1 => String::new(),
                n => format!("  ·  {n} days in a row"),
            }
        );
        let s = a.g.words(&line, font(a.m(14.0, 18.0)), w * 0.8);
        a.g.say(&s, cx - s.w / 2.0, ty + t.h + 4.0 * u, QUIET);
        let mut l = vec![(CLOSE, "Done", "check")];
        if !self.wrong.is_empty() {
            l.insert(0, (ONCE_MORE, "Those once more", "rotate-ccw"));
        }
        a.ui.row = 5;
        let all: f32 = l.iter().map(|b| a.pill_width(b.1, true)).sum::<f32>() + 12.0 * u * (l.len() - 1) as f32;
        let mut x = cx - all / 2.0;
        for (i, (n, t, icon)) in l.iter().enumerate() {
            let b = a.pill(id(("round", *n)), (x, ty + s.h + a.m(64.0, 88.0)), t, Some(icon), 0.0, i == 0, Act::Tell(*n));
            x = b.right() + 12.0 * u;
        }
        if split {
            // What went wrong, with the answers.
            let b = r(w * 0.54, y + 6.0 * u, w - a.edge() - w * 0.54, h - y - 90.0 * u);
            a.panel(b, 20.0 * u);
            let top = self.row.begin(a, r(b.x + 24.0 * u, b.y + 16.0 * u, b.w - 48.0 * u, b.h - 32.0 * u));
            let mut cy = top;
            a.g.text("Look at these again", b.x + 24.0 * u, cy, font(a.m(15.0, 20.0)).weight(600), b.w - 48.0 * u, white(1.0));
            cy += a.m(34.0, 46.0);
            for n in &self.wrong {
                let c = &self.deck.cards[*n];
                let mut x = b.x + 24.0 * u;
                let mut cw = b.w - 48.0 * u;
                let from = cy;
                if let Some(p) = &c.picture {
                    let s = a.m(56.0, 78.0);
                    a.art(&Src::File(p.clone(), 0), Size::Tile, r(x, cy, s, s), 10.0 * u, (0.5, 0.5));
                    x += s + 14.0 * u;
                    cw -= s + 14.0 * u;
                }
                let (_, h1) = a.g.text(&c.front, x, cy, font(a.m(13.0, 16.5)).lines(3).height(1.35), cw, QUIET);
                let said = if c.back.is_empty() {
                    c.points.join("  ·  ")
                } else if c.more.is_empty() {
                    c.back.clone()
                } else {
                    format!("{}  ·  {}", c.back, c.more)
                };
                let (_, h2) =
                    a.g.text(&said, x, cy + h1 + 2.0 * u, font(a.m(14.5, 18.5)).weight(600).lines(4).height(1.35), cw, white(1.0));
                cy += (h1 + h2 + 2.0 * u).max(if c.picture.is_some() { a.m(56.0, 78.0) } else { 0.0 }) + 16.0 * u;
                self.row.at(id(("round wrong", *n)), from - top, cy - top);
            }
            self.row.end(a, cy);
        }
        if share >= 0.8 {
            confetti(a, at, cx, cy);
        }
    }
    /// The answers you can choose from.
    fn draw_options(&mut self, a: &mut App, b: R, q: &Question) {
        let u = a.u;
        let n = q.options.len().max(2);
        let gap = 14.0 * u;
        let cols = if q.way == Way::Pictures && b.w > b.h * 1.6 { n } else { 2 };
        let rows = n.div_ceil(cols);
        let (cw, ch) = ((b.w - gap * (cols - 1) as f32) / cols as f32, (b.h - gap * (rows - 1) as f32) / rows as f32);
        let done = self.picked;
        for i in 0..n {
            a.ui.row = 5 + (i / cols) as u32;
            let mut o = r(b.x + (i % cols) as f32 * (cw + gap), b.y + (i / cols) as f32 * (ch + gap), cw, ch);
            let key = id(("round", PICK + i as u32));
            a.ui.put(&a.g, key, o, Act::Tell(PICK + i as u32)).first = i == 0 && done.is_none();
            let (right, mine) = (done.is_some() && i == q.right, done == Some(i));
            let bad = mine && !right;
            if bad {
                let t = (a.t - self.turned) as f32;
                if t < 0.45 && !a.ui.calm {
                    o = r(o.x + (t * 42.0).sin() * 9.0 * u * (1.0 - t / 0.45), o.y, o.w, o.h);
                    a.ui.moving = true;
                }
            }
            let k = a.ui.ease(key, ((a.ui.hot(key) || a.ui.lit(key)) && done.is_none()) as u8 as f32, 0.15);
            let on = a.ui.ease(key ^ 9, right as u8 as f32, 0.2);
            let dim = if done.is_some() && !right && !mine { 0.45 } else { 1.0 };
            let come = smooth(a.ui.since(self.came, 0.1 + i as f32 * 0.04, 0.28));
            a.g.save();
            a.g.fade(come * dim);
            a.g.shift(0.0, (1.0 - come) * 18.0 * u);
            let base = mix(rgba(24, 31, 46, 0.94), rgba(44, 54, 76, 0.97), k);
            let c = if bad { mix(base, [0.75, 0.2, 0.22, 1.0], 0.55) } else { mix(base, accent(1.0), on * 0.85) };
            a.g.block(o, 18.0 * u, c);
            a.g.frame(o, 18.0 * u, a.px(), white(0.12 + 0.1 * k));
            let ink = if on > 0.5 { on_accent() } else { white(1.0) };
            let nr = font(a.m(12.5, 16.0)).weight(700).digits();
            let pad = 20.0 * u;
            if q.way == Way::Pictures {
                let c = self.deck.cards[q.options[i]].picture.clone();
                if let Some(p) = c {
                    self.picture(a, &p, o.grow(-10.0 * u), 12.0 * u);
                }
                a.g.dot(o.x + 24.0 * u, o.y + 24.0 * u, a.m(13.0, 17.0), rgba(6, 9, 15, 0.72));
                let t = a.g.words(&(i + 1).to_string(), nr, 40.0 * u);
                a.g.say(&t, o.x + 24.0 * u - t.w / 2.0, o.y + 24.0 * u - t.h / 2.0, white(1.0));
            } else {
                let t = a.g.words(&(i + 1).to_string(), nr, 40.0 * u);
                a.g.say(&t, o.x + pad, o.cy() - t.h / 2.0, if on > 0.5 { ink } else { QUIET });
                let x = o.x + pad + 26.0 * u;
                let icon = a.m(20.0, 26.0);
                let text = self.option(q, i);
                let l =
                    Self::fitted(a, &text, false, o.right() - x - pad - icon - 8.0 * u, o.h - 16.0 * u, (a.m(17.5, 23.0), a.m(12.5, 16.0)));
                a.g.say(&l, x, o.cy() - l.h / 2.0, ink);
                if right || bad {
                    a.g.icon(if right { "check" } else { "x" }, o.right() - pad - icon, o.cy() - icon / 2.0, icon, 2.4, ink);
                }
            }
            if done.is_none() {
                a.ring(key, o, 18.0 * u);
            }
            a.g.restore();
        }
    }
}
/// Paper that flies up and floats down, for something that went really well.
pub fn confetti(a: &mut App, at: f64, x: f32, y: f32) {
    let t = (a.t - at) as f32;
    if a.less || a.ui.calm || !(0.0..4.2).contains(&t) {
        return;
    }
    a.ui.moving = true;
    let u = a.u;
    let mut rand = Rand::new(99);
    let mut n = || rand.next() as f32;
    for i in 0..110 {
        let (dir, speed) = ((n() - 0.5) * 2.4, 420.0 + 560.0 * n());
        let (vx, vy) = (dir.sin() * speed, -dir.cos() * speed);
        let (drag, turn, size, tone) = (1.5 + n(), n() * 720.0 - 360.0, 5.0 + 6.0 * n(), n());
        let s = (1.0 - (-drag * t).exp()) / drag;
        let (px, py) = (x + (vx * s + (t * 2.6 + i as f32).sin() * 16.0 * t.min(1.0)) * u, y + (vy * s + 95.0 * t * t.min(2.0)) * u);
        let k = (1.0 - (t - 2.8) / 1.4).within(0.0, 1.0);
        let c = if tone < 0.5 {
            accent(k)
        } else if tone < 0.8 {
            white(0.9 * k)
        } else {
            mix(accent(k), [1.0, 0.75, 0.3, k], 0.8)
        };
        a.g.save();
        a.g.spin(px, py, turn * t);
        let flat = (t * 5.0 + i as f32).cos().abs().max(0.15);
        a.g.fill(r(px - size * u / 2.0, py - size * u * flat / 2.0, size * u, size * u * flat), c);
        a.g.restore();
    }
}
impl App {
    /// For the tests: how the round goes.
    pub fn round_said(&mut self) -> String {
        self.with_view::<Round, _>(|r, _| match &r.now {
            Some(q) => format!(
                "{:?} {:?} {}/{} {}{}",
                r.mode,
                q.way,
                r.marks.len() + 1,
                r.all,
                if r.flipped { "back" } else { "front" },
                r.picked.map_or(String::new(), |p| if p == q.right { ", right".into() } else { ", wrong".into() })
            ),
            None => format!("over {}/{}, wrong {}", r.marks.iter().filter(|m| **m > 0).count(), r.marks.len(), r.wrong.len()),
        })
        .unwrap_or_else(|| "no round".into())
    }
    /// For the tests: answers right or wrong.
    pub fn round_answer(&mut self, right: bool) {
        self.with_view::<Round, _>(|r, a| {
            let Some(q) = r.now.clone() else { return };
            if q.way == Way::Flip {
                r.grade(a, if right { Grade::Good } else { Grade::Again })
            } else {
                r.pick(a, if right { q.right } else { (q.right + 1) % q.options.len().max(2) })
            }
        });
    }
}
impl View for Round {
    fn name(&self) -> &'static str {
        "round"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.52, ..PAGE_LOOK }
    }
    fn scene(&self, a: &App) -> Option<Src> {
        Some(a.deck_art(&self.deck))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = match &self.now {
            None => vec![(Cap::Open, "Choose")],
            Some(q) if q.way != Way::Flip && self.picked.is_none() => vec![(Cap::Text("1–4"), "Answer")],
            Some(q) if q.way != Way::Flip => {
                let mut l = vec![(Cap::Open, "Next")];
                if self.picked == Some(q.right) {
                    l.push((Cap::Text("G"), "I guessed"));
                }
                l
            }
            Some(_) if self.flipped => vec![(Cap::Text("1–4"), "How it went"), (Cap::Open, "Good")],
            Some(_) => vec![(Cap::Open, "Turn it over")],
        };
        if self.before.is_some() && self.mode != Mode::Exam {
            l.push((Cap::Text("U"), "Take back"));
        }
        l.push((Cap::Back, "Stop"));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let name = match self.mode {
            Mode::Exam => format!("Mock exam: {}", self.deck.name),
            _ if self.part.is_empty() => self.deck.name.clone(),
            _ => format!("{}: {}", self.deck.name, self.part),
        };
        let count = if self.over() { String::new() } else { format!("{} of {}", (self.marks.len() + 1).min(self.all), self.all) };
        let y = a.page_head(&name, &count, vec![]);
        if self.mode == Mode::Exam && !self.over() {
            let s = (a.t - self.began) as i64;
            let f = font(a.m(17.0, 24.0)).digits().right();
            let line = a.top_y() + a.m(34.0, 44.0) + 30.0 * u + a.m(38.0, 56.0) / 2.0;
            a.g.text(&format!("{:02}:{:02}", s / 60, s % 60), w - edge - 200.0 * u, line - f.size * 0.665, f, 200.0 * u, white(0.85));
            a.ui.wake_at(self.began + s as f64 + 1.0);
        }
        // How far you are: one piece for each card.
        let (bw, bh) = (w - edge * 2.0, 4.0 * u);
        let gap = (3.0 * u).min(bw / self.all.max(1) as f32 * 0.3);
        let pw = (bw - gap * (self.all.max(1) - 1) as f32) / self.all.max(1) as f32;
        for i in 0..self.all {
            let c = match self.marks.get(i) {
                _ if self.mode == Mode::Exam && !self.over() => {
                    if i < self.marks.len() {
                        white(0.8)
                    } else {
                        white(0.16)
                    }
                }
                Some(0) => [0.95, 0.42, 0.4, 1.0],
                Some(1) => [0.98, 0.76, 0.35, 1.0],
                Some(_) => accent(1.0),
                None if i == self.marks.len() && !self.over() => white(0.42),
                None => white(0.16),
            };
            a.g.block(r(edge + i as f32 * (pw + gap), y - 2.0 * u, pw, bh), bh / 2.0, c);
        }
        let y = y + 18.0 * u;
        if self.over() {
            self.draw_end(a, y);
            if a.top_view_is_drawn() {
                a.draw_hints(&self.hints(a));
            }
            return;
        }
        let Some(q) = self.now.clone() else { return };
        let here = id((
            "round",
            if q.way == Way::Flip {
                if self.flipped { GRADE + 2 } else { FLIP }
            } else if self.picked.is_some() {
                NEXT
            } else {
                PICK
            },
        ));
        a.ui.fallback = here;
        if std::mem::take(&mut self.aim) {
            a.ui.want = Some(here);
        }
        let foot = 58.0 * u;
        let room = h - y - foot;
        let come = smooth(a.ui.since(self.came, 0.0, 0.34));
        if q.way == Way::Flip {
            let bottom = a.m(76.0, 100.0);
            let ch = room - bottom;
            let cw = (w - edge * 2.0).min(ch * 1.62);
            let b = r((w - cw) / 2.0, y, cw, ch);
            // Those still to come lie below it.
            for n in (1..=self.queue.len().min(2)).rev() {
                let n = n as f32 + 1.0 - come;
                let d = b.zoomed(1.0 - n * 0.035);
                let d = r(d.x, d.y + n * 20.0 * u, d.w, d.h);
                a.g.block(d, 26.0 * u, rgba(38, 47, 67, 0.95 - n * 0.24));
                a.g.frame(d, 26.0 * u, a.px(), white(0.13 - 0.03 * n));
            }
            if let Some((l, side, back)) = self.left.clone() {
                let k = a.ui.since(self.came, 0.0, 0.3);
                if k < 1.0 {
                    a.g.save();
                    a.g.fade(1.0 - k);
                    a.g.shift(side * smooth(k) * w * 0.3, 0.0);
                    a.g.spin(b.cx(), b.bottom(), side * k * 5.0);
                    self.side(a, b, &l, back, 9.0);
                    a.g.restore();
                } else {
                    self.left = None;
                }
            }
            a.ui.row = 4;
            let key = id(("round", FLIP));
            {
                let s = a.ui.put(&a.g, key, b, Act::Tell(FLIP));
                s.first = !self.flipped;
            }
            let turn = if self.turned > self.came { a.ui.since(self.turned, 0.0, 0.42) } else { 1.0 };
            let turn = smooth(turn);
            let back = if turn < 0.5 { !self.flipped } else { self.flipped };
            let squeeze = (turn * std::f32::consts::PI).cos().abs().max(0.004);
            a.g.save();
            a.g.fade((come * 1.6).min(1.0));
            a.g.zoom(b.cx(), b.cy(), 0.965 + 0.035 * come + 0.02 * (turn * std::f32::consts::PI).sin());
            if turn < 1.0 {
                a.g.squeeze(b.cx(), squeeze);
            }
            let since = if self.turned > self.came { (a.t - self.turned) as f32 } else { 9.0 };
            if since < 1.2 {
                a.ui.moving = true;
            }
            self.side(a, b, &q, back, since);
            if turn < 1.0 {
                a.g.block(b, 26.0 * u, night(0.4 * (1.0 - squeeze)));
            }
            a.g.restore();
            if !self.flipped {
                a.ring(key, b, 26.0 * u);
            }
            // How it went.
            let c = self.deck.cards[q.card].clone();
            let t = a.practise.learned.cards.get(&c.key).copied().unwrap_or_default();
            let until = a.until(&self.deck, c.key);
            let py = b.bottom() + a.m(24.0, 32.0);
            let ph = a.m(46.0, 60.0);
            a.ui.row = 5;
            if !self.flipped {
                let l = "Turn it over";
                let pw = a.pill_width(l, true);
                a.pill(id(("round", FLIP + 90)), ((w - pw) / 2.0, py), l, Some("rotate-ccw"), 0.0, false, Act::Tell(FLIP));
            } else {
                let gap = 12.0 * u;
                let gw = ((cw - gap * 3.0) / 4.0).min(a.m(190.0, 270.0));
                let x0 = (w - gw * 4.0 - gap * 3.0) / 2.0;
                let k = smooth(a.ui.since(self.turned, 0.12, 0.25));
                a.g.save();
                a.g.fade(k);
                a.g.shift(0.0, (1.0 - k) * 14.0 * u);
                for (i, g) in GRADES.iter().enumerate() {
                    let o = r(x0 + i as f32 * (gw + gap), py, gw, ph);
                    let key = id(("round", GRADE + i as u32));
                    a.ui.put(&a.g, key, o, Act::Tell(GRADE + i as u32)).first = i == 2;
                    let hot = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
                    let (name, tint) = [
                        ("Again", [0.95, 0.42, 0.4, 1.0]),
                        ("Hard", [0.98, 0.76, 0.35, 1.0]),
                        ("Good", accent(1.0)),
                        ("Easy", [0.45, 0.85, 0.6, 1.0]),
                    ][i];
                    a.g.block(o, 16.0 * u, mix(rgba(24, 31, 46, 0.94), rgba(48, 58, 82, 0.97), hot));
                    a.g.frame(o, 16.0 * u, a.px(), white(0.12));
                    a.g.block(r(o.x + 14.0 * u, o.y + ph * 0.28, 4.0 * u, ph * 0.44), 2.0 * u, tint);
                    let f = font(a.m(14.5, 18.5)).weight(600);
                    let s = font(a.m(11.5, 14.5));
                    let ty = o.cy() - (f.size + s.size) * 1.33 / 2.0;
                    a.g.text(name, o.x + 28.0 * u, ty, f, gw - 44.0 * u, white(1.0));
                    a.g.text(&wait_said(&t.after(*g, a.now, until), a.now), o.x + 28.0 * u, ty + f.size * 1.33, s, gw - 36.0 * u, QUIET);
                    a.g.text(&(i + 1).to_string(), o.x, ty + 1.0 * u, s.right(), gw - 14.0 * u, white(0.4));
                    a.ring(key, o, 16.0 * u);
                }
                a.g.restore();
            }
        } else {
            // The question above, and what you can choose below it.
            let cw = (w - edge * 2.0).min(1500.0 * u);
            let x = (w - cw) / 2.0;
            let c = self.deck.cards[q.card].clone();
            let pics = q.way == Way::Pictures;
            let more = self.picked.is_some();
            let bottom = a.m(84.0, 112.0);
            let qh = if pics {
                room * 0.2
            } else if c.picture.is_some() {
                room * 0.52
            } else {
                room * 0.36
            };
            let b = r(x, y, cw, qh);
            a.g.save();
            a.g.fade(come);
            a.g.shift((1.0 - come) * 40.0 * u, 0.0);
            if pics {
                let mut t = c.back.clone();
                if !c.more.is_empty() {
                    t = format!("{t}: {}", c.more);
                }
                let k = a.g.words("Which one is it?", font(a.m(14.0, 18.0)).weight(600), cw);
                a.g.say(&k, x, b.y, accent(0.95));
                let l = Self::fitted(a, &t, true, cw, qh - k.h - 10.0 * u, (a.m(30.0, 46.0), a.m(15.0, 19.0)));
                a.g.say(&l, x, b.y + k.h + 6.0 * u, white(1.0));
            } else {
                self.side(a, b, &q, false, 9.0);
            }
            a.g.restore();
            let o = r(x, b.bottom() + 18.0 * u, cw, room - qh - 18.0 * u - if more || pics { bottom } else { bottom * 0.35 });
            let o = if pics { o } else { r(o.x, o.y, o.w, o.h.min(a.m(190.0, 270.0))) };
            self.draw_options(a, o, &q);
            if more {
                let k = smooth(a.ui.since(self.turned, 0.1, 0.25));
                a.g.save();
                a.g.fade(k);
                a.ui.row = 9;
                let py = o.bottom() + a.m(18.0, 24.0);
                let right = self.picked == Some(q.right);
                let next = a.pill_width("Next", true).max(a.m(130.0, 180.0));
                a.pill(id(("round", NEXT)), (x + cw - next, py), "Next", Some("arrow-right"), next, true, Act::Tell(NEXT));
                let mut tw = cw - next - 30.0 * u;
                if right {
                    let g = a.pill_width("I guessed", false);
                    a.pill(id(("round", GUESSED)), (x + cw - next - g - 12.0 * u, py), "I guessed", None, 0.0, false, Act::Tell(GUESSED));
                    tw -= g + 12.0 * u;
                }
                let answer = if q.way == Way::Swapped { c.front.clone() } else { c.back.clone() };
                let t = match (right, c.more.is_empty() || pics) {
                    (true, true) => "That's it.".to_string(),
                    (true, false) => format!("That's it. {}", c.more),
                    (false, true) => format!("It's “{answer}”."),
                    (false, false) => format!("It's “{answer}”. {}", c.more),
                };
                a.g.text(&t, x, py + 2.0 * u, font(a.m(14.5, 19.0)).lines(3).height(1.35), tw, white(0.95));
                a.g.restore();
            }
        }
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            FLIP => self.flip(a),
            NEXT => {
                let good = self.now.as_ref().is_some_and(|q| self.picked == Some(q.right));
                self.grade(a, if good { Grade::Good } else { Grade::Again });
            }
            GUESSED => self.grade(a, Grade::Hard),
            UNDO => self.take_back(a),
            CLOSE => a.back(),
            ONCE_MORE => {
                let l = std::mem::take(&mut self.wrong);
                let mode = if self.mode == Mode::Exam { Mode::Cards } else { self.mode };
                *self = Round::of(a, self.deck.clone(), mode, self.part.clone(), l);
                a.sound(Sound::Open);
            }
            _ if (GRADE..GRADE + 4).contains(&n) => self.grade(a, GRADES[(n - GRADE) as usize]),
            _ if (PICK..PICK + 4).contains(&n) => self.pick(a, (n - PICK) as usize),
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.plain() || p.again {
            return false;
        }
        let flip = self.now.as_ref().is_some_and(|q| q.way == Way::Flip);
        match p.key {
            Key::Char(c @ '1'..='4') => {
                let n = c as usize - '1' as usize;
                if flip && self.flipped {
                    self.grade(a, GRADES[n]);
                } else if !flip && self.picked.is_none() {
                    self.pick(a, n);
                }
                true
            }
            Key::Space if flip => {
                if self.flipped {
                    self.grade(a, Grade::Good)
                } else {
                    self.flip(a)
                }
                true
            }
            Key::Space if self.picked.is_some() => {
                self.press(a, NEXT);
                true
            }
            Key::Char('g') if self.picked.is_some_and(|x| self.now.as_ref().is_some_and(|q| q.right == x)) => {
                self.grade(a, Grade::Hard);
                true
            }
            Key::Char('u') if self.before.is_some() && self.mode != Mode::Exam => {
                self.take_back(a);
                true
            }
            _ => false,
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        if self.over() {
            self.row.wheel(a, dy);
        }
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, self.over())
    }
}
