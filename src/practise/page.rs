//! The page with all decks: how much you know now, what today brings and how it'll be on the day of
//! the exam.
use super::*;
use crate::base::Within;
use crate::{boxes::*, gfx::*, pages::*, parts::*, sounds::Sound};
use round::{Mode, Round};

const START: u32 = 1;
const CHOOSE: u32 = 2;
const MOCK: u32 = 3;
const WEAK: u32 = 4;
const ADD: u32 = 5;
const DECK: u32 = 100;
const CHAPTER: u32 = 1000;

#[derive(Default)]
pub struct PractisePage {
    begun: bool,
    at: usize,
    rail: Rail,
    body: Body,
    chart: R,
    /// When the chart last changed.
    turned: f64,
}
fn card(d: &Deck) -> u64 {
    id(("deck", &d.id))
}
pub fn percent(k: f32) -> String {
    format!("{}%", (k * 100.0).round() as i32)
}
/// A date without the year: "21 Jan".
fn day_said(day: i64) -> String {
    let (_, m, d) = civil(day * DAY);
    format!("{d} {}", &MONTHS[m as usize - 1][..3])
}
impl PractisePage {
    fn deck(&self, a: &mut App) -> Option<Rc<Deck>> {
        let l = a.decks();
        l.get(self.at.min(l.len().saturating_sub(1))).cloned()
    }
    /// What the plan comes down to, in a sentence or two.
    fn said(a: &App, p: &Plan) -> String {
        let today = a.now.div_euclid(DAY);
        if p.seen == 0 && p.exam.is_none() {
            return format!(
                "{} to learn. Start with {}, and it'll ask again just before you'd forget them.",
                amount(p.all, "card"),
                p.fresh
            );
        }
        match &p.exam {
            Some((_, at)) => {
                let left = at.div_euclid(DAY) - today;
                let when = match left {
                    ..=0 => "The exam is today.".to_string(),
                    1 => "The exam is tomorrow.".to_string(),
                    n => format!("The exam is in {n} days."),
                };
                if p.seen == p.all {
                    return format!("{when} You've seen every card. Now it's about keeping them.");
                }
                let early = at.div_euclid(DAY) - p.ready;
                if early > 0 {
                    format!(
                        "{when} With {} new cards a day you've seen them all by {}, {} before it.",
                        p.daily,
                        day_said(p.ready),
                        amount(early as usize, "day")
                    )
                } else {
                    format!("{when} There are {} you haven't seen yet: begin with the weak spots.", amount(p.all - p.seen, "card"))
                }
            }
            None if p.seen == p.all => "You've seen every card. It asks again just before you'd forget them.".into(),
            None => format!("{} left to see. At {} a day that's done by {}.", amount(p.all - p.seen, "card"), p.daily, day_said(p.ready)),
        }
    }
    /// What you'll know on each of the days to come: with your cards, and without.
    fn draw_chart(&mut self, a: &mut App, b: R, p: &Plan) {
        self.chart = b;
        let u = a.u;
        a.panel(b, 18.0 * u);
        let pad = 20.0 * u;
        let small = font(a.m(12.0, 15.0));
        let today = a.now.div_euclid(DAY);
        let n = p.on.len();
        let plot = r(b.x + pad, b.y + pad + small.size * 2.5, b.w - pad * 2.0, b.h - pad * 2.0 - small.size * 4.4);
        let step = plot.w / n as f32;
        let over = (!a.ui.keys && a.ui.mouse_in && b.has(a.ui.mouse().0, a.ui.mouse().1))
            .then_some(a.ui.mouse())
            .map(|m| (((m.0 - plot.x) / step).floor().max(0.0) as usize).min(n - 1));
        let end = p.on.last().copied().unwrap_or(0.0);
        let head = match over {
            Some(i) => format!(
                "{}: {} with your cards every day, {} without",
                if i == 0 { "Tonight".to_string() } else { day_said(today + i as i64) },
                percent(p.on[i]),
                percent(p.off[i])
            ),
            None if p.exam.is_some() => format!("{} on the day of the exam, if you do your cards every day", percent(end)),
            None => format!("{} in {}, if you do your cards every day", percent(end), crate::base::amount((n - 1) as usize, "day")),
        };
        a.g.text(&head, b.x + pad, b.y + pad - 2.0 * u, font(a.m(13.0, 16.5)).weight(600), b.w - pad * 2.0, white(0.96));
        for k in [0.5, 1.0] {
            let y = plot.bottom() - plot.h * k;
            a.g.fill(r(plot.x, y, plot.w, a.px()), white(0.08));
        }
        let grow = a.ui.since(self.turned, 0.05, 0.6);
        let w = (step - 2.0 * a.px()).max(1.0 * a.px()).min(22.0 * u);
        for i in 0..n {
            let e = smooth((grow * 1.6 - i as f32 / n as f32 * 0.6).within(0.0, 1.0));
            let x = plot.x + step * (i as f32 + 0.5) - w / 2.0;
            let last = i + 1 == n && p.exam.is_some();
            let h = (plot.h * p.on[i] * e).max(2.0 * a.px());
            let on = over == Some(i);
            let c = if last { white(0.95) } else { accent(if on { 1.0 } else { 0.72 }) };
            a.g.block(r(x, plot.bottom() - h, w, h), (w / 2.0).min(4.0 * u), c);
            // What's left of it without any practice.
            let h = plot.h * p.off[i] * e;
            if h > 2.0 * a.px() {
                a.g.block(r(x, plot.bottom() - h, w, h), (w / 2.0).min(4.0 * u), night(0.42));
            }
        }
        let y = b.bottom() - pad - small.size * 1.1;
        a.g.text("Tonight", plot.x, y, small, plot.w / 2.0, QUIET);
        a.g.text(
            &match &p.exam {
                Some((t, at)) => format!("{t}, {}", day_said(at.div_euclid(DAY))),
                None => day_said(today + n as i64 - 1),
            },
            plot.x + plot.w * 0.4,
            y,
            small.right(),
            plot.w * 0.6,
            QUIET,
        );
    }
}
impl App {
    pub fn open_practise(&mut self, deck: Option<&str>) {
        let mut v = PractisePage::default();
        if let Some(i) = deck.and_then(|d| self.decks().iter().position(|x| x.id == d)) {
            v.at = i;
        }
        self.page(v);
    }
    /// Starts with today's cards of a deck.
    pub fn start_cards(&mut self, deck: &str) {
        if let Some(d) = self.deck_called(deck) {
            self.open_practise(Some(deck));
            let r = Round::new(self, d, Mode::Cards, None);
            self.page(r);
        }
    }
    /// Notes can be decks: this chooses which.
    fn choose_decks(&mut self) {
        self.open(
            Chooser::new("decks", "Which notes should be decks?", 960.0, (296.0, 72.0), |a, find| {
                let on: Vec<String> = a.decks().iter().map(|d| d.id.clone()).collect();
                let words = fold(find);
                let mut l: Vec<(String, usize)> = vec![(WORLD.to_string(), 0)];
                for p in a.facts.recent.clone().iter().chain(&on).filter(|p| *p != WORLD) {
                    if l.iter().any(|x| x.0 == *p) || !words.is_empty() && !fold(stem(p)).contains(&words) {
                        continue;
                    }
                    let Some(n) = a.v.note(p) else { continue };
                    let count = cards::read(&n.text, &|_| Some(PathBuf::new())).1.len();
                    if count > 0 || on.contains(p) {
                        l.push((p.clone(), count));
                    }
                }
                l.into_iter()
                    .take(80)
                    .map(|(p, n)| {
                        let is = on.contains(&p);
                        let world = p == WORLD;
                        Cell {
                            key: id(("deck note", &p)),
                            title: if world { "Your world".into() } else { stem(&p).to_string() },
                            about: if world { "Who is who, and what is what".into() } else { amount(n, "card") },
                            icon: if world { "globe" } else { "file-text" },
                            on: Some(is),
                            act: act(move |a| {
                                let l = &mut a.practise.learned;
                                if is {
                                    l.own.retain(|x| *x != p);
                                    l.hidden.push(p.clone());
                                } else {
                                    l.hidden.retain(|x| *x != p);
                                    if p != WORLD && !l.own.contains(&p) {
                                        l.own.push(p.clone());
                                    }
                                }
                                l.changed();
                                a.practise.looked = None;
                                a.sound(if is { Sound::Untick } else { Sound::Tick });
                            }),
                            ..Default::default()
                        }
                    })
                    .collect()
            })
            .about("Cards are plain lines in a note: “question :: answer”, or “**word**: what it means”.")
            .filter("Search your notes")
            .empty("None of your notes has cards yet. Write “question :: answer” on a line, and it's one."),
        );
    }
    fn deck_options(&mut self, d: &Rc<Deck>) {
        let mut o = Options::new(&d.name, self.options_place(true));
        if d.id != WORLD {
            let p = d.id.clone();
            o.add("file-text", "Open the note", move |a| a.open_note(&p, None));
            let p = d.id.clone();
            o.add("plus", "Add a card…", move |a| a.add_card(&p));
        }
        let (e, plan) = (d.id.clone(), self.practise.learned.pace.get(&d.id).copied());
        o.add("gauge", "New cards a day…", move |a| {
            let mut o = Options::new("New cards a day", a.options_place(true));
            for n in [None, Some(5), Some(10), Some(15), Some(20), Some(30), Some(50)] {
                let e = e.clone();
                o.add(
                    if n == plan { "check" } else { "square-stack" },
                    &n.map_or("As many as the plan needs".to_string(), |n: u32| n.to_string()),
                    move |a| {
                        match n {
                            Some(n) => a.practise.learned.pace.insert(e.clone(), n),
                            None => a.practise.learned.pace.remove(&e),
                        };
                        a.practise.learned.changed();
                        a.sound(Sound::Choose);
                    },
                );
            }
            a.open(o);
        });
        let e = d.clone();
        o.add("rotate-ccw", "Begin again with this deck", move |a| {
            let was = a.practise.learned.cards.clone();
            for c in &e.cards {
                a.practise.learned.cards.remove(&c.key);
            }
            a.practise.learned.changed();
            a.toasts.with("rotate-ccw", format!("“{}” begins from nothing. Ctrl+Z undoes it.", e.name), act(|a| a.undo()));
            a.undo_with(format!("“{}” is as far as it was before.", e.name), move |a| {
                a.practise.learned.cards = was.clone();
                a.practise.learned.changed();
                true
            });
        });
        o.gap();
        let e = d.clone();
        o.add("x", "Take it away from here", move |a| {
            a.practise.learned.own.retain(|x| *x != e.id);
            a.practise.learned.hidden.push(e.id.clone());
            a.practise.learned.changed();
            a.practise.looked = None;
            let id = e.id.clone();
            a.toasts.with(
                "x",
                format!("“{}” isn't a deck any more. The note is still there. Ctrl+Z undoes it.", e.name),
                act(|a| a.undo()),
            );
            a.undo_with(format!("“{}” is a deck again.", e.name), move |a| {
                a.practise.learned.hidden.retain(|x| *x != id);
                a.practise.learned.changed();
                a.practise.looked = None;
                true
            });
        });
        self.open(o);
    }
}
impl View for PractisePage {
    fn name(&self) -> &'static str {
        "practise"
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if a.practise.decks.iter().any(|d| card(d) == a.ui.focus) {
            vec![(Cap::Open, "Start"), (Cap::Options, "Options"), (Cap::Back, "Back")]
        } else {
            vec![(Cap::Open, "Choose"), (Cap::Options, "Options"), (Cap::Back, "Back")]
        }
    }
    fn scene(&self, a: &App) -> Option<Src> {
        a.practise.decks.get(self.at).map(|d| a.deck_art(d))
    }
    fn draw(&mut self, a: &mut App) {
        let decks = a.decks();
        let n = decks.len();
        if !std::mem::replace(&mut self.begun, true) {
            self.turned = a.t;
            if let Some(d) = decks.get(self.at) {
                a.ui.want = Some(card(d));
            }
        }
        let was = self.at;
        self.at = decks.iter().position(|d| card(d) == a.ui.focus).unwrap_or(self.at).min(n.saturating_sub(1));
        if was != self.at {
            self.turned = a.t;
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let (today, _) = a.cards_today();
        let y = a.page_head(
            "Practise",
            &if today > 0 { format!("{today} for today") } else { String::new() },
            vec![(Some("plus"), "Decks".into(), Act::Tell(ADD))],
        );
        self.body.follow(a, h - y);
        let Some(d) = decks.get(self.at).cloned() else {
            let t = a.g.words("Cards come from your notes. Write “question :: answer” on a line of its own, or “**word**: what it means”, and they're here. It asks each one again just before you'd forget it.", font(a.m(16.0, 21.0)).lines(6).height(1.45), (620.0 * u).min(w - edge * 2.0));
            a.g.say(&t, edge, y + 24.0 * u, QUIET);
            self.body.begin(a, y);
            self.body.end(a, &self.hints(a));
            return;
        };
        a.ui.fallback = card(&d);
        let p = a.plan_of(&d);
        let (cw, ch) = (a.m(226.0, 316.0), a.m(136.0, 188.0));
        let gap = 18.0 * u;
        let wide = w > 900.0 * a.dpi;
        let ring = a.m(56.0, 82.0);
        let chart_h = a.m(196.0, 280.0);
        let row_h = a.m(46.0, 60.0);
        let chapters: Vec<usize> = (0..d.chapters.len()).filter(|c| p.chapters[*c].2 > 0).collect();
        let cols = if wide { 2 } else { 1 };
        let rows = chapters.len().div_ceil(cols);
        let info_h = if wide { chart_h } else { chart_h * 2.0 + gap };
        let all = 14.0 * u + ch + 24.0 * u + info_h + 30.0 * u + a.m(24.0, 30.0) + rows as f32 * (row_h + 10.0 * u) + 110.0 * u;
        let off = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let mut cy = y + 10.0 * u - off;
        let top = cy;
        a.ui.row = 3;
        let shift = self.rail.begin(a, r(edge, cy, w - edge * 2.0, ch), n as f32 * (cw + gap) - gap);
        for (i, e) in decks.iter().enumerate() {
            let q = a.plan_of(e);
            let x = i as f32 * (cw + gap);
            let b = r(edge + x - shift, cy, cw, ch);
            let key = card(e);
            let line = if q.today() > 0 { format!("{} for today", q.today()) } else { "Done for today".into() };
            let src = a.deck_art(e);
            a.picture_card(key, b, &src, (&e.name, &line), false, Act::Tell(DECK + i as u32));
            let e2 = e.clone();
            if let Some(s) = a.ui.spot_mut(key) {
                s.alt = act(move |a| a.deck_options(&e2));
                s.first = i == self.at;
            }
            let rr = a.m(13.0, 18.0);
            let (x0, y0) = (b.right() - 14.0 * u - rr, b.y + 14.0 * u + rr);
            a.g.dot(x0, y0, rr * 1.36, rgba(6, 9, 15, 0.5));
            a.g.ring(x0, y0, rr, 3.0 * u, white(0.2));
            a.g.arc(x0, y0, rr, q.known, 3.0 * u, white(1.0));
            self.rail.at(key, x, x + cw);
            self.body.at(key, cy - top, cy - top + ch);
        }
        self.rail.end(a);
        cy += ch + 24.0 * u;
        // How it stands.
        let lw = if wide { (w - edge * 2.0 - gap) * 0.5 } else { w - edge * 2.0 };
        let (rx, ry) = (edge + ring, cy + ring + 4.0 * u);
        let known = a.ui.ease(id("practise ring"), p.known, 0.5);
        a.g.ring(rx, ry, ring - 5.0 * u, 9.0 * u, white(0.12));
        if known > 0.002 {
            a.g.arc(rx, ry, ring - 5.0 * u, known, 9.0 * u, accent(1.0));
        }
        let t = a.g.words(&percent(known), font(ring * 0.52).bold().digits(), ring * 2.0);
        a.g.say(&t, rx - t.w / 2.0, ry - t.h * 0.62, white(1.0));
        let t2 = a.g.words("known now", font(ring * 0.19), ring * 2.0);
        a.g.say(&t2, rx - t2.w / 2.0, ry + t.h * 0.3, QUIET);
        let tx = edge + ring * 2.0 + 26.0 * u;
        let tw = lw - ring * 2.0 - 26.0 * u;
        let name = a.g.words(&d.name, font(a.m(26.0, 40.0)).bold().apart(-0.015), tw);
        a.g.say(&name, tx, cy, white(1.0));
        let line = a.g.words(&Self::said(a, &p), font(a.m(13.5, 17.5)).lines(4).height(1.4), tw);
        a.g.say(&line, tx, cy + name.h + 4.0 * u, QUIET);
        // What you can do.
        let by = cy + (ring * 2.0 + 20.0 * u).max(name.h + line.h + 22.0 * u);
        a.ui.row = 4;
        let mut x = edge;
        let mut py = by;
        let mocks = a.practise.learned.mocks.get(&d.id).and_then(|m| m.last()).map(|m| m.1);
        let mut buttons =
            vec![(if p.today() > 0 { format!("Start  ·  {}", p.today()) } else { "A few more".to_string() }, "play", true, START)];
        if d.cards.len() >= 8 {
            buttons.push(("Which one is it?".into(), "list-checks", false, CHOOSE));
            buttons.push((
                match mocks {
                    Some(m) => format!("Mock exam  ·  {m}/20"),
                    None => "Mock exam".into(),
                },
                "graduation-cap",
                false,
                MOCK,
            ));
        }
        if p.weak > 0 {
            buttons.push((format!("Weak spots  ·  {}", p.weak), "target", false, WEAK));
        }
        let ph = a.m(40.0, 52.0);
        for (t, icon, main, n) in &buttons {
            let pw = a.pill_width(t, true);
            if x > edge && x + pw > edge + lw {
                x = edge;
                py += ph + 12.0 * u;
                a.ui.row += 1;
            }
            let key = id(("practise do", *n));
            let b = a.pill(key, (x, py), t, Some(icon), 0.0, *main, Act::Tell(*n));
            self.body.at(key, b.y - top, b.bottom() - top);
            x = b.right() + 12.0 * u;
        }
        let chart = if wide { r(edge + lw + gap, cy, lw, chart_h) } else { r(edge, cy + chart_h + gap, lw, chart_h) };
        self.draw_chart(a, chart, &p);
        cy += info_h.max(py + ph - cy) + 30.0 * u;
        // Its chapters.
        if chapters.len() > 1 {
            a.g.text("Chapters", edge, cy, font(a.m(15.0, 20.0)).weight(600), w * 0.5, white(1.0));
            cy += a.m(24.0, 30.0) + 6.0 * u;
            let rw = (w - edge * 2.0 - gap * (cols - 1) as f32) / cols as f32;
            for (i, c) in chapters.iter().enumerate() {
                if i % cols == 0 {
                    a.ui.row = 8 + (i / cols) as u32;
                }
                let b = r(edge + (i % cols) as f32 * (rw + gap), cy + (i / cols) as f32 * (row_h + 10.0 * u), rw, row_h);
                let (k, seen, n) = p.chapters[*c];
                let key = id(("practise chapter", *c));
                a.ui.put(&a.g, key, b, Act::Tell(CHAPTER + *c as u32));
                let hot = a.ui.ease(key, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
                a.g.glass(b, 14.0 * u, mix(GLASS, GLASS_HOT, hot), 0.15 + 0.2 * hot);
                let f = font(a.m(13.5, 17.5)).weight(600);
                let small = font(a.m(12.0, 15.0)).digits();
                let name = if d.chapters[*c].is_empty() { "The rest" } else { &d.chapters[*c] };
                let ty = b.y + (row_h - f.size * 1.33) / 2.0 - 3.0 * u;
                a.g.text(name, b.x + 18.0 * u, ty, f, rw * 0.62, white(1.0));
                let said = if seen == 0 { format!("{} new", n) } else { format!("{} of {n}", percent(k)) };
                a.g.text(&said, b.x + rw * 0.6, ty + 1.0 * u, small.right(), rw * 0.4 - 18.0 * u, QUIET);
                let line = r(b.x + 18.0 * u, b.bottom() - 9.0 * u, rw - 36.0 * u, 3.0 * u);
                a.g.block(line, 1.5 * u, white(0.12));
                if k > 0.0 {
                    a.g.block(r(line.x, line.y, (line.w * k).max(3.0 * u), line.h), 1.5 * u, accent(1.0));
                }
                a.ring(key, b, 14.0 * u);
                self.body.at(key, b.y - top, b.bottom() - top);
            }
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == ADD {
            return a.choose_decks();
        }
        if (DECK..CHAPTER).contains(&n) {
            let i = (n - DECK) as usize;
            if !a.ui.keys && self.at != i {
                self.at = i;
                if let Some(d) = a.practise.decks.get(i) {
                    a.ui.set(card(d));
                }
                self.turned = a.t;
                return a.sound(Sound::Select);
            }
            self.at = i;
        }
        let Some(d) = self.deck(a) else { return };
        let r = match n {
            CHOOSE => Round::new(a, d, Mode::Choose, None),
            MOCK => Round::new(a, d, Mode::Exam, None),
            WEAK => Round::weak(a, d),
            _ if n >= CHAPTER => Round::new(a, d, Mode::Cards, Some((n - CHAPTER) as usize)),
            _ => Round::new(a, d, Mode::Cards, None),
        };
        a.page(r);
        a.sound(Sound::Open);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        // The options of the deck that's shown, also from its buttons.
        if p.plain()
            && p.key == Key::Char('o')
            && !p.again
            && !a.practise.decks.iter().any(|d| card(d) == a.ui.focus)
            && let Some(d) = a.practise.decks.get(self.at).cloned()
        {
            a.deck_options(&d);
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if !self.rail.wheel(a, dx) {
            self.body.scroll.by(dy * 130.0 * a.u);
        }
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (true, true)
    }
}
