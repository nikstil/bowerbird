//! Put them in order: things from a timeline without their year, one after the other, each into its place.
use super::*;
use crate::base::Within;
use crate::paint::Rand;

const AGAIN: u32 = 1;
const LOOK: u32 = 2;
const NEXT: u32 = 3;
const GAP: u32 = 100;
/// How many there are to place in one round.
const ROUND: usize = 10;
const LIVES: u32 = 3;

fn gap_key(i: usize) -> u64 {
    id(("order gap", i))
}
/// Which ones a round takes: spread over the whole time, with pictures first, and never two of the same year.
fn choose(l: &Line, luck: u32) -> Vec<usize> {
    let mut rand = Rand::new(luck);
    let mut all: Vec<(f64, usize)> = l
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| e.at.to.is_none_or(|to| to - e.at.from < 12.0))
        .map(|(i, e)| (rand.next() + if matches!(e.src, Some(Src::File(..))) { 0.0 } else { 0.35 }, i))
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out: Vec<usize> = vec![];
    // At first they're far apart, then closer and closer.
    let (from, to) = l.span();
    let mut apart = (to - from) / 8.0;
    while out.len() <= ROUND && apart > 0.01 {
        for (_, i) in &all {
            if out.len() > ROUND {
                break;
            }
            let y = l.entries[*i].pos;
            if out.iter().all(|o| (l.entries[*o].pos - y).abs() >= apart.max(1.0)) && !out.contains(i) {
                out.push(*i);
            }
        }
        if apart <= 1.0 {
            break;
        }
        apart *= 0.6;
    }
    out
}
struct Placed {
    at: f64,
    good: bool,
    entry: usize,
}
pub struct OrderPage {
    line: Rc<Line>,
    begun: bool,
    /// In the right order.
    table: Vec<usize>,
    /// Still to come, the next one last.
    left: Vec<usize>,
    gap: usize,
    lives: u32,
    right: u32,
    total: u32,
    placed: Option<Placed>,
    over: Option<f64>,
    best: bool,
    x: f32,
    go: Glider,
    from: R,
}
impl OrderPage {
    fn start(&mut self, a: &mut App) {
        let mut l = choose(&self.line, (a.now as u32).wrapping_mul(31) ^ (a.t * 1000.0) as u32);
        let first = l.remove(0);
        self.total = l.len() as u32;
        l.reverse();
        self.table = vec![first];
        self.left = l;
        (self.gap, self.lives, self.right) = (1, LIVES, 0);
        (self.placed, self.over, self.best) = (None, None, false);
        a.ui.want = Some(gap_key(1));
    }
    fn now(&self) -> Option<usize> {
        self.left.last().copied()
    }
    fn place(&mut self, a: &mut App, gap: usize) {
        if self.placed.is_some() || self.over.is_some() {
            return;
        }
        let Some(i) = self.left.pop() else { return };
        let year = |i: usize| self.line.entries[i].pos;
        let y = year(i);
        let good = (gap == 0 || year(self.table[gap - 1]) <= y) && (gap == self.table.len() || y <= year(self.table[gap]));
        let to = if good { gap } else { self.table.iter().take_while(|t| year(**t) <= y).count() };
        self.table.insert(to, i);
        if good {
            self.right += 1;
            a.sound(Sound::Tick);
        } else {
            self.lives -= 1;
            a.sound(Sound::Problem);
        }
        self.gap = to;
        self.placed = Some(Placed { at: a.t, good, entry: i });
    }
    /// The next one, or the end.
    fn on(&mut self, a: &mut App) {
        self.placed = None;
        if self.lives == 0 || self.left.is_empty() {
            self.over = Some(a.t);
            let best = a.s.times.best.entry(self.line.id.clone()).or_default();
            self.best = self.right > *best;
            *best = (*best).max(self.right);
            a.s.dirty = true;
            a.s.add("orders");
            let all = self.right == self.total && self.total >= 5;
            if all {
                a.s.add("orders perfect");
            }
            a.sound(if all { Sound::Trophy } else { Sound::Home });
            a.ui.want = Some(id("order again"));
            a.check_trophies();
        } else {
            self.gap = (self.gap + 1).min(self.table.len());
            a.ui.want = Some(gap_key(self.gap));
        }
    }
    fn card(&self, a: &mut App, i: usize, b: R, shown: bool, tone: Option<bool>) {
        let u = a.u;
        let e = &self.line.entries[i];
        let rad = 14.0 * u;
        a.g.block(b, rad, rgba(20, 25, 36, 1.0));
        let pad = b.w * 0.065;
        let big = b.w > 230.0 * u;
        let (ts, os, ys) =
            if big { (a.m(15.0, 21.0), a.m(12.0, 15.0), a.m(18.0, 28.0)) } else { (a.m(11.0, 13.5), a.m(9.5, 11.5), a.m(13.0, 18.0)) };
        let title = a.g.words(&e.title, font(ts).weight(600).lines(2).height(1.2), b.w - pad * 2.0);
        let about = (!e.about.is_empty()).then(|| a.g.words(&e.about, font(os), b.w - pad * 2.0));
        let year = shown.then(|| a.g.words(&self.line.said(e.at), font(ys).bold().digits(), b.w - pad * 2.0));
        let th = title.h + about.as_ref().map_or(0.0, |t| t.h) + year.as_ref().map_or(0.0, |t| t.h) + pad * 1.6;
        if let Some(src) = &e.src
            && b.h - th > 20.0 * u
        {
            let p = r(b.x, b.y, b.w, b.h - th);
            a.g.clip(p);
            a.art(src, if big { Size::Card } else { Size::Tile }, r(p.x, p.y, p.w, p.h + rad), rad, (0.5, 0.42));
            a.g.unclip();
        }
        let mut y = b.bottom() - th + pad * 0.7;
        if let Some(t) = year {
            a.g.say(
                &t,
                b.x + pad,
                y,
                match tone {
                    Some(true) => rgba(126, 226, 160, 1.0),
                    Some(false) => LATE,
                    None => white(1.0),
                },
            );
            y += t.h;
        }
        a.g.say(&title, b.x + pad, y, white(1.0));
        y += title.h;
        if let Some(t) = about {
            a.g.say(&t, b.x + pad, y, QUIET);
        }
        let c = match tone {
            Some(true) => rgba(126, 226, 160, 0.9),
            Some(false) => [LATE[0], LATE[1], LATE[2], 0.9],
            None => white(0.14),
        };
        a.g.frame(b.grow(-0.5), rad, if tone.is_some() { 2.5 * u } else { 1.0 }, c);
    }
}
impl View for OrderPage {
    fn name(&self) -> &'static str {
        "order"
    }
    fn state(&self) -> String {
        let year = |i: usize| self.line.said(self.line.entries[i].at);
        let now = self.now().map_or("-".into(), year);
        let right =
            self.now().map_or(0, |i| self.table.iter().take_while(|t| self.line.entries[**t].pos <= self.line.entries[i].pos).count());
        format!(
            "table {} | now {now} at {right} | gap {} | right {} lives {} | over {}",
            self.table.iter().map(|i| year(*i)).collect::<Vec<_>>().join(" "),
            self.gap,
            self.right,
            self.lives,
            self.over.is_some()
        )
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        let i = self.placed.as_ref().map(|p| p.entry).or(self.now()).or(self.table.first().copied())?;
        self.line.entries[i].src.clone()
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.42, ..PAGE_LOOK }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        if self.over.is_some() {
            return vec![(Cap::Open, "Choose"), (Cap::Back, "Back")];
        }
        if self.placed.is_some() {
            return vec![(Cap::Open, "Next"), (Cap::Back, "Back")];
        }
        vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Earlier or later"), (Cap::Open, "Put it there"), (Cap::Back, "Back")]
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.start(a);
        }
        if let Some(p) = &self.placed {
            // A wrong one stays longer, so you can see where it belongs.
            let wait = if p.good { 1.25 } else { 2.6 };
            if a.t - p.at > wait {
                self.on(a);
            } else {
                a.ui.wake_at(p.at + wait + 0.01);
            }
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let y = a.page_head("Put them in order", &self.line.name, vec![]);
        a.ui.fallback = if self.over.is_some() { id("order again") } else { gap_key(self.gap) };
        // Lives, and how far you are.
        let hs = a.m(17.0, 24.0);
        let hy = y - 26.0 * u - a.m(38.0, 56.0) / 2.0;
        for i in 0..LIVES {
            let x = w - edge - hs - (LIVES - 1 - i) as f32 * (hs + 7.0 * u);
            let on = i < self.lives;
            let k = a.ui.ease(id(("order life", i)), on as u8 as f32, 0.3);
            let s = hs * (1.0 + 0.35 * (k * (1.0 - k)) * 4.0);
            a.g.icon("heart", x + (hs - s) / 2.0, hy - s / 2.0, s, 2.0, mix(white(0.25), LATE, k));
        }
        let done = self.total as usize - self.left.len();
        let t = a.g.words(&format!("{} of {}", self.right, done), font(a.m(14.0, 19.0)).weight(600).digits(), 200.0 * u);
        a.g.say(&t, w - edge - (hs + 7.0 * u) * LIVES as f32 - 16.0 * u - t.w, hy - t.h / 2.0, white(0.85));

        let foot = 74.0 * u;
        let room = h - foot - y;
        // The table.
        let ch = (room * 0.40).min(270.0 * u);
        let cw = (ch * 0.80).min(200.0 * u);
        let ty = h - foot - ch - 8.0 * u;
        let slot = if self.placed.is_some() || self.over.is_some() { 0.0 } else { 74.0 * u };
        let pitch = cw + 14.0 * u;
        let n = self.table.len();
        let total = n as f32 * pitch + slot;
        let middle = self.gap as f32 * pitch + slot / 2.0 - if self.placed.is_some() { -pitch / 2.0 } else { 0.0 };
        let free = w - edge * 2.0;
        let to = if total <= free { (w - total) / 2.0 } else { (w / 2.0 - middle).within(w - edge - total, edge) };
        if self.x == 0.0 {
            self.x = to;
            self.go.stand(to);
        }
        self.go.step(&mut self.x, to, 0.4, &mut a.ui);
        a.g.block(r(0.0, ty - 14.0 * u, w, ch + 28.0 * u), 0.0, night(0.24));
        let small = a.m(11.0, 13.0);
        a.g.text("Earlier", edge * 0.5, ty - 14.0 * u - small * 1.7, font(small).weight(600), 200.0, white(0.5));
        let t = a.g.words("Later", font(small).weight(600), 200.0);
        a.g.say(&t, w - edge * 0.5 - t.w, ty - 14.0 * u - small * 1.7, white(0.5));
        let table = self.table.clone();
        for (k, i) in table.iter().enumerate() {
            let want = k as f32 * pitch + if k >= self.gap && slot > 0.0 { slot } else { 0.0 };
            let x = self.x + a.ui.ease(id(("order x", *i)), want, 0.26);
            let mut b = r(x, ty, cw, ch);
            let new = self.placed.as_ref().filter(|p| p.entry == *i);
            if let Some(p) = new {
                // It comes down from where it was.
                let k = glide(a.ui.since(p.at, 0.0, 0.42));
                b = between(self.from, b, k);
                if !p.good {
                    let t = (a.t - p.at) as f32 - 0.42;
                    if (0.0..0.4).contains(&t) && !a.ui.calm {
                        b = b.moved((t * 46.0).sin() * 7.0 * u * (1.0 - t / 0.4), 0.0);
                        a.ui.moving = true;
                    }
                }
                a.g.shadow(b.moved(0.0, 12.0 * u), 34.0 * u, 0.5);
            }
            if new.is_some() {
                a.ui.row = 10;
                a.ui.put(&a.g, gap_key(self.gap), b, Act::Tell(NEXT)).first = true;
            }
            if b.right() > -20.0 && b.x < w + 20.0 {
                self.card(a, *i, b, true, new.map(|p| p.good));
            }
        }
        // The places between them.
        if self.placed.is_none() && self.over.is_none() {
            a.ui.row = 10;
            for k in 0..=n {
                let x = self.x + k as f32 * pitch + if k > self.gap { slot } else { 0.0 };
                let on = k == self.gap;
                let b = if on { r(x, ty, slot - 14.0 * u, ch) } else { r(x - 14.0 * u - cw * 0.3, ty, 14.0 * u + cw * 0.6, ch) };
                let key = gap_key(k);
                a.ui.put(&a.g, key, b, Act::Tell(GAP + k as u32)).first = on;
                if on {
                    let q = r(self.x + a.ui.ease(id("order gap x"), k as f32 * pitch, 0.2), ty, slot - 14.0 * u, ch);
                    a.g.block(q, 12.0 * u, accent(0.2));
                    a.g.frame(q, 12.0 * u, 2.0 * u, accent(0.95));
                    let s = 24.0 * u;
                    a.g.icon("plus", q.cx() - s / 2.0, q.cy() - s / 2.0, s, 2.2, white(1.0));
                }
            }
            // With the mouse the place opens where you are.
            if !a.ui.keys
                && let Some(k) = (0..=n).find(|k| *k != self.gap && a.ui.hot(gap_key(*k)))
            {
                self.gap = k;
                a.ui.moving = true;
            }
        }
        // The one to place.
        let top = r(0.0, y, w, ty - 26.0 * u - small * 1.7 - y);
        if let Some(i) = self.now().filter(|_| self.placed.is_none() && self.over.is_none()) {
            let bh = top.h.min(470.0 * u);
            let bw = (bh * 1.05).min(w * 0.5);
            let k = a.ui.ease_from(id(("order now", i)), 0.0, 1.0, 0.36);
            let b = r(w / 2.0 - bw / 2.0, top.cy() - bh / 2.0 + 24.0 * u * (1.0 - k), bw, bh);
            self.from = b;
            a.g.save();
            a.g.fade(k);
            a.g.shadow(b.moved(0.0, 16.0 * u), 50.0 * u, 0.55);
            self.card(a, i, b, false, None);
            a.g.restore();
            if self.table.len() == 1 && self.right == 0 {
                let t = a.g.words("Was it before or after the one below?", font(a.m(13.0, 17.0)), b.x - edge - 30.0 * u);
                a.g.say(&t, (b.x - 30.0 * u - t.w).max(edge), b.cy() - t.h / 2.0, QUIET);
            }
        }
        if let Some(since) = self.over {
            let k = a.ui.since(since, 0.1, 0.5);
            let all = self.right == self.total;
            a.g.save();
            a.g.fade(k);
            a.g.shift(0.0, 18.0 * u * (1.0 - glide(k)));
            let t = a.g.words(&format!("{} of {}", self.right, self.total), font(a.m(44.0, 84.0)).bold().digits().apart(-0.02), w);
            let said = if all {
                "All in the right order."
            } else if self.best {
                "Your best so far."
            } else if self.right * 10 >= self.total * 7 {
                "Most of them are in the right place."
            } else {
                "The ones with a red edge were wrong. This is where they go."
            };
            let t2 = a.g.words(said, font(a.m(15.0, 21.0)).lines(2).centre(), (w * 0.5).min(640.0 * u));
            let bh = a.m(38.0, 52.0);
            let all_h = t.h + t2.h + bh + 34.0 * u;
            let mut cy = top.cy() - all_h / 2.0;
            a.g.say(&t, w / 2.0 - t.w / 2.0, cy, white(1.0));
            cy += t.h + 4.0 * u;
            a.g.say(&t2, w / 2.0 - t2.w / 2.0, cy, QUIET);
            cy += t2.h + 28.0 * u;
            a.ui.row = 5;
            let (w1, w2) = (a.pill_width("Again", true), a.pill_width("Look at the timeline", false));
            let x = w / 2.0 - (w1 + w2 + 14.0 * u) / 2.0;
            a.pill(id("order again"), (x, cy), "Again", Some("rotate-ccw"), 0.0, true, Act::Tell(AGAIN));
            a.pill(id("order look"), (x + w1 + 14.0 * u, cy), "Look at the timeline", None, 0.0, false, Act::Tell(LOOK));
            a.g.restore();
            if all && self.total >= 5 {
                crate::practise::confetti(a, since, w / 2.0, top.cy() - 40.0 * u);
            }
        }
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            AGAIN => {
                a.sound(Sound::Select);
                self.start(a);
            }
            LOOK => {
                let id_ = self.line.id.clone();
                a.close(false);
                a.settle();
                if a.with_view::<super::page::TimesPage, _>(|_, _| ()).is_none() {
                    a.open_times(Some(&id_));
                }
            }
            NEXT => self.on(a),
            n if n >= GAP => {
                self.gap = (n - GAP) as usize;
                let gap = self.gap;
                self.place(a, gap);
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.plain() || self.over.is_some() {
            return false;
        }
        if self.placed.is_some() {
            if matches!(p.key, Key::Enter | Key::Space | Key::Right | Key::Down) && !p.again {
                self.on(a);
                return true;
            }
            return p.key != Key::Esc;
        }
        match p.key {
            Key::Left | Key::Right => {
                let to = self.gap as i32 + if p.key == Key::Left { -1 } else { 1 };
                if to < 0 || to as usize > self.table.len() {
                    a.sound(Sound::End);
                } else {
                    self.gap = to as usize;
                    a.sound(Sound::Move);
                }
                a.ui.want = Some(gap_key(self.gap));
            }
            Key::Enter | Key::Space | Key::Down => {
                let gap = self.gap;
                self.place(a, gap);
            }
            _ => return false,
        }
        true
    }
}
impl App {
    /// The game with a line that has enough years in it.
    pub fn play_order(&mut self) {
        match self.time_lines().into_iter().filter(|l| l.entries.len() >= 5).max_by_key(|l| (l.real, l.entries.len())) {
            Some(l) => self.open_order(&l),
            None => self.open_times(None),
        }
    }
    pub fn open_order(&mut self, l: &Rc<Line>) {
        if choose(l, 1).len() < 4 {
            self.sound(Sound::Problem);
            return self.toasts.problem("That needs at least four things from different years.");
        }
        self.page(OrderPage {
            line: l.clone(),
            begun: false,
            table: vec![],
            left: vec![],
            gap: 0,
            lives: LIVES,
            right: 0,
            total: 0,
            placed: None,
            over: None,
            best: false,
            x: 0.0,
            go: Glider::default(),
            from: R::default(),
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_round_never_has_two_of_the_same_year() {
        let entry = |y: f64| Entry {
            at: When { from: y, to: None, fine: false },
            title: format!("{y}"),
            about: String::new(),
            pos: y,
            src: None,
            era: None,
            path: String::new(),
            line: None,
        };
        let l = Line { entries: (0..200).map(|i| entry(1860.0 + (i / 2) as f64)).collect(), ..Default::default() };
        for luck in 1..40 {
            let c = choose(&l, luck);
            assert_eq!(c.len(), ROUND + 1);
            let mut y: Vec<i64> = c.iter().map(|i| l.entries[*i].pos as i64).collect();
            y.sort();
            y.dedup();
            assert_eq!(y.len(), ROUND + 1);
        }
        let few = Line { entries: vec![entry(1.0), entry(2.0), entry(2.0), entry(9.0), entry(30.0)], ..Default::default() };
        assert_eq!(choose(&few, 3).len(), 4);
    }
}
