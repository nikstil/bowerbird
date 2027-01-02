//! The page with everything there is to earn in a game.
use super::*;
use crate::{app::*, base::Worked, gfx::*, pages::*, sounds::Sound, things::Thing, ui::*};
use std::{collections::HashSet, rc::Rc};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Only {
    All,
    Next,
    Earned,
}
pub struct CupsPage {
    game: Rc<Thing>,
    cups: Arc<Cups>,
    /// The ones that are shown, in order.
    list: Worked<(Only, usize, usize), Vec<Cup>>,
    only: Only,
    /// The secret ones you wanted to see anyway.
    seen: HashSet<String>,
    want: Option<String>,
    begun: bool,
    gleam: Option<(u64, f64)>,
    body: Body,
}
fn key(c: &Cup) -> u64 {
    id(("cup of a game", &c.id))
}
impl App {
    pub fn open_cups(&mut self, t: &Rc<Thing>) {
        self.cups_page(t, None);
    }
    /// Its trophies, and one of them comes into view.
    pub fn open_cups_at(&mut self, t: &Rc<Thing>, cup: &str) {
        self.cups_page(t, Some(cup.into()));
    }
    fn cups_page(&mut self, t: &Rc<Thing>, want: Option<String>) {
        let Some(cups) = self.peek(t).cups.clone() else {
            return self.toasts.plain(format!("Steam hasn't said yet what there is to earn in {}.", t.title));
        };
        self.s.add("game trophies");
        self.page(CupsPage {
            game: t.clone(),
            cups,
            list: Worked::new(),
            only: Only::All,
            seen: HashSet::new(),
            want,
            begun: false,
            gleam: None,
            body: Body::default(),
        });
    }
}
impl CupsPage {
    fn shown(&self) -> Rc<Vec<Cup>> {
        self.list.get((self.only, Arc::as_ptr(&self.cups) as usize, self.cups.all.len()), || self.pick())
    }
    fn pick(&self) -> Vec<Cup> {
        let mut l: Vec<&Cup> = vec![];
        if self.only != Only::Next {
            l.extend(self.cups.latest());
        }
        if self.only != Only::Earned {
            l.extend(self.cups.next());
        }
        l.into_iter().cloned().collect()
    }
    fn secret(&self, c: &Cup) -> bool {
        c.hidden && !c.on && !self.seen.contains(&c.id)
    }
    fn on(&self, a: &App) -> Option<Cup> {
        self.cups.all.iter().find(|c| key(c) == a.ui.focus).cloned()
    }
}
impl View for CupsPage {
    fn name(&self) -> &'static str {
        "cups"
    }
    fn state(&self) -> String {
        format!("{} of {}, {:?}", self.cups.earned(), self.cups.all.len(), self.only)
    }
    fn changed(&mut self, a: &mut App) {
        if let Some(c) = a.peek(&self.game).cups.clone() {
            self.cups = c;
        }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        if let Some(c) = self.on(a) {
            l.push((
                Cap::Open,
                if c.on {
                    "Hear it again"
                } else if self.secret(&c) {
                    "Show it anyway"
                } else {
                    "What to do"
                },
            ));
            l.push((Cap::Options, "Options"));
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn scene(&self, _a: &App) -> Option<crate::pics::Src> {
        self.game.hero.clone().or(self.game.cover.clone())
    }
    fn draw(&mut self, a: &mut App) {
        let all = self.shown();
        if !self.begun {
            self.begun = true;
            let at = self.want.as_ref().and_then(|w| all.iter().find(|c| c.id == *w)).or(all.first());
            a.ui.want = at.map(key);
        }
        a.ui.fallback = all.first().map_or(id("cups kinds"), key);
        let (n, whole) = (self.cups.earned(), self.cups.all.len());
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let said = if n == whole {
            format!("All {whole} of them")
        } else {
            format!("{n} of {whole} {}", if whole == 1 { "trophy" } else { "trophies" })
        };
        let mut y = a.page_head(&self.game.title.clone(), &said, vec![]);
        a.ui.row = 3;
        let kinds: Vec<Choice> = [(Only::All, "All", whole), (Only::Next, "Not yet", whole - n), (Only::Earned, "Earned", n)]
            .into_iter()
            .enumerate()
            .filter(|(i, k)| *i == 0 || k.2 > 0 && k.2 < whole)
            .map(|(i, k)| (None, format!("{} {}", k.1, k.2), self.only == k.0, Act::Tell(1 + i as u32)))
            .collect();
        if kinds.len() > 1 {
            y += a.choices("cups kinds", edge, y, w - edge * 2.0, &kinds) + 14.0 * u;
        }
        let gap = 16.0 * u;
        let room = w - edge * 2.0;
        let cols = (((room + gap) / (a.m(300.0, 380.0) + gap)).floor() as usize).max(1);
        let cw = (room - gap * (cols - 1) as f32) / cols as f32;
        let ch = a.m(96.0, 130.0);
        let rows = all.len().div_ceil(cols);
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, 12.0 * u + rows as f32 * (ch + gap) + 104.0 * u - (h - y));
        self.body.begin(a, y);
        for (i, c) in all.iter().enumerate() {
            let top = 12.0 * u + (i / cols) as f32 * (ch + gap);
            let b = r(edge + (i % cols) as f32 * (cw + gap), y + top - at, cw, ch);
            let k = key(c);
            a.ui.row = 4 + (i / cols) as u32;
            self.body.at(k, top, top + ch);
            let s = a.ui.put(&a.g, k, b, Act::Tell(100 + i as u32));
            (s.first, s.alt) = (i == 0, Act::Tell(10_000 + i as u32));
            if b.y > h || b.bottom() < y - 20.0 * u {
                continue;
            }
            let secret = self.secret(c);
            let mut line = c.state(a.now);
            if c.share >= 0.0 {
                line = format!("{line}   ·   {}", if c.share < 1.0 { "under 1 %".into() } else { format!("{:.0} %", c.share) });
            }
            let about = if !c.about.is_empty() { &c.about } else { &c.rarity() };
            a.cup_card(
                k,
                b,
                &CupFace {
                    rank: c.rank(),
                    name: if secret { "A secret" } else { &c.name },
                    about: if secret { "The game keeps this one hidden." } else { about },
                    line,
                    part: (!c.on && !secret && c.need > 1.0).then(|| c.part()),
                    on: c.on,
                    gleam: self.gleam.filter(|g| g.0 == k).map(|g| g.1),
                },
            );
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1..=3 => {
                self.only = [Only::All, Only::Next, Only::Earned][n as usize - 1];
                self.body = Body::default();
                a.sound(Sound::Choose);
            }
            100.. => {
                let menu = n >= 10_000;
                let i = if menu { n - 10_000 } else { n - 100 } as usize;
                let Some(c) = self.shown().get(i).cloned() else { return };
                if self.secret(&c) {
                    self.seen.insert(c.id.clone());
                    self.gleam = Some((key(&c), a.t));
                    return a.sound(Sound::Choose);
                }
                if c.on && !menu {
                    self.gleam = Some((key(&c), a.t));
                    return a.sound(Sound::Trophy);
                }
                let at = a.options_place(!menu);
                let game = self.game.title.clone();
                a.cup_options(&game, &c, at);
            }
            _ => {}
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0 * a.u);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
}
