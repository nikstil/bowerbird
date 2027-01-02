//! For tests: presses every button of a page, one after the other, also in the menus and boxes they open, and names the ones that do nothing.
use super::*;
use std::collections::HashSet;

/// One way to a button: click it, or ask for its options.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Way {
    id: u64,
    menu: bool,
}
/// How long one page may take.
const MOST: u64 = 100;

impl Run<'_> {
    /// How much of the screen is different from the picture before, in pixels.
    fn differs(&self, before: &[u8]) -> usize {
        let now = self.a.g.pixels().unwrap_or_default();
        now.chunks_exact(4).zip(before.chunks_exact(4)).filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 10)).count()
    }
    /// Everything there is to see: which page, what it says, and where.
    fn looks(&self) -> String {
        let mut t = String::new();
        for l in self.a.views.iter().filter(|l| !l.closing) {
            if let Some(v) = &l.view {
                t += &format!("[{} {}]", v.name(), v.state());
            }
        }
        let clock = |s: &str| s.contains(':') && s.chars().all(|c| c.is_ascii_digit() || c == ':');
        for (s, r) in self.seen().iter().filter(|x| !clock(&x.0)) {
            t += &format!("{s}@{:.0},{:.0};", r.x / 4.0, r.y / 4.0);
        }
        t + &format!("|{} {} {}", self.a.home.tab, self.a.panes.len(), self.a.views.len())
    }
    /// What was done that can't be seen: something opened, changed or remembered.
    fn deeds(&self) -> String {
        let a = &self.a;
        format!("{} {} {} {}", a.os.log.len(), a.toasts.said.len(), a.undos.len(), a.asks.join(" "))
            + &serde_json::to_string(&a.s).unwrap_or_default()
    }
    /// What stands on a button, or where it is.
    fn label(&self, s: &Spot) -> String {
        let l: Vec<String> = self.seen().iter().filter(|(_, r)| s.r.has(r.cx(), r.cy())).map(|x| x.0.clone()).rev().take(2).collect();
        let at = format!("at {:.0} {:.0}", s.r.cx(), s.r.cy());
        if l.is_empty() { format!("(no words) {at}") } else { format!("“{}” {at}", l.join(" / ")) }
    }
    /// A point where a click really reaches it, and not another one on top.
    fn point(&self, s: &Spot) -> Option<(f32, f32)> {
        let (w, h) = (self.a.g.w, self.a.g.h);
        [(0.5, 0.5), (0.12, 0.5), (0.5, 0.2), (0.5, 0.85), (0.9, 0.5), (0.05, 0.15)].into_iter().find_map(|(x, y)| {
            let (x, y) = (s.r.x + s.r.w * x, s.r.y + s.r.h * y);
            let there = x >= 0.0 && y >= 0.0 && x < w && y < h && self.a.ui.under(x, y).is_some_and(|u| u.id == s.id);
            there.then_some((x, y))
        })
    }
    fn press_it(&mut self, w: &Way, x: f32, y: f32) {
        if w.menu {
            self.event(Event::Menu(x, y));
        } else {
            self.event(Event::Down(x, y));
            self.frame(0.016);
            self.event(Event::Release(x, y));
        }
        self.wait(0.12);
        self.settle();
    }
    /// Goes to a button and waits until all is quiet, so that only the press itself can change something.
    fn reach(&mut self, w: &Way) -> Option<(f32, f32, String)> {
        let s = self.a.ui.spot(w.id)?;
        let (r, layer, act, alt) = (s.r, s.layer, s.act.clone(), s.alt.clone());
        let s = Spot { id: w.id, r, row: 0, layer, act, alt, first: false, mouse_only: false, seen: None };
        let (x, y) = self.point(&s)?;
        let label = self.label(&s);
        self.event(Event::Move(x, y));
        self.a.ui.set(w.id);
        self.wait(0.3);
        self.settle();
        Some((x, y, label))
    }
    /// The page as it was at the beginning.
    fn afresh(&mut self, open: &str) {
        self.a.os.answer.clear();
        // The background has to stand still, because the pictures are compared.
        self.a.s.effects = "off".into();
        for _ in 0..12 {
            if self.a.views.is_empty() {
                break;
            }
            self.a.close_all();
            self.a.settle();
            self.wait(0.4);
        }
        while let Some(p) = self.a.panes.first().map(|p| p.which) {
            self.a.close_pane(p);
            self.wait(0.2);
        }
        for s in open.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            self.step(s);
        }
        self.settle();
    }
    /// `open` are the steps that lead to the page, with ";" between them.
    pub(super) fn every(&mut self, open: &str) {
        let start = Instant::now();
        let most = std::env::var("EVERY_SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(MOST);
        // Large steps of time, because only what stands still in the end is looked at.
        self.step = 0.08;
        self.afresh(open);
        let home = self.a.top_view().map_or("home", |v| v.name()).to_string();
        let mut seen: HashSet<(String, String, bool)> = HashSet::new();
        // Each entry is a way there; the last step of it is what's tried.
        let mut todo: Vec<Vec<Way>> = vec![];
        let mut n = 0;
        let mut dead = 0;
        let look = |me: &Self, way: &[Way], seen: &mut HashSet<(String, String, bool)>, todo: &mut Vec<Vec<Way>>| {
            let top = me.a.ui.spots.iter().map(|s| s.layer).max().unwrap_or(0);
            let view = me.a.top_view().map_or("home", |v| v.name()).to_string();
            for s in me.a.ui.spots.iter().filter(|s| s.layer == top) {
                // The bar at the top is the same on every page: it's only tried on Home.
                if me.point(s).is_none() || way.is_empty() && view != "home" && s.r.bottom() < 100.0 {
                    continue;
                }
                // The same words in the same kind of box are the same button.
                let name = if way.is_empty() { s.id.to_string() } else { me.label(s).split(" at ").next().unwrap_or("").to_string() };
                for menu in [false, true] {
                    if menu && !s.alt.some() {
                        continue;
                    }
                    if seen.insert((view.clone(), name.clone(), menu)) {
                        let mut w = way.to_vec();
                        w.push(Way { id: s.id, menu });
                        todo.push(w);
                    }
                }
            }
        };
        look(self, &[], &mut seen, &mut todo);
        todo.reverse();
        while let Some(way) = todo.pop() {
            if start.elapsed().as_secs() > most {
                println!("  not all of it: {} left", todo.len() + 1);
                break;
            }
            self.afresh(open);
            let mut there = true;
            let mut path = vec![];
            for w in &way[..way.len() - 1] {
                let Some((x, y, l)) = self.reach(w) else {
                    there = false;
                    break;
                };
                path.push(l);
                self.press_it(w, x, y);
            }
            let w = way.last().unwrap().clone();
            let Some((x, y, l)) = there.then(|| self.reach(&w)).flatten() else { continue };
            let from = path.iter().map(|p| format!("{p} > ")).collect::<String>();
            let (a, b, c) = (self.looks(), self.deeds(), self.a.g.pixels().unwrap_or_default());
            let bad = self.bad;
            self.press_it(&w, x, y);
            if self.bad > bad {
                println!("  that was {home}: {}{l}", path.iter().map(|p| format!("{p} > ")).collect::<String>());
            }
            n += 1;
            let what = if w.menu { "options of " } else { "" };
            if self.looks() == a && self.differs(&c) < 90 {
                if self.deeds() == b {
                    dead += 1;
                    println!("  DEAD {home}: {from}{what}{l}");
                } else {
                    println!("  quiet {home}: {from}{what}{l}");
                }
                continue;
            }
            // What opened on top is tried as well, but another page has a test of its own.
            let small = self
                .a
                .views
                .iter()
                .rev()
                .find(|v| !v.closing)
                .and_then(|v| v.view.as_ref())
                .is_some_and(|v| !matches!(v.sort(), Sort::Page));
            if small && way.len() < 3 {
                let mut more = vec![];
                look(self, &way, &mut seen, &mut more);
                more.reverse();
                todo.extend(more);
            }
        }
        self.step = 1.0 / 60.0;
        println!("  {home}: {n} pressed, {dead} dead, {:.0} s", start.elapsed().as_secs_f32());
    }
}
