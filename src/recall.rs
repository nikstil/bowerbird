//! Picture cards: design work with part of it covered, to name the work, who made it, when, and the movement it belongs to.
use crate::{
    app::*,
    base::*,
    boxes::{Form, Options},
    gfx::*,
    pages::Body,
    pics::*,
    practise::{cards::key_of, memory::Grade},
    sounds::Sound,
    ui::*,
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Card {
    /// The picture's name in the cards' own folder.
    pub file: String,
    pub work: String,
    pub by: String,
    pub when: String,
    pub movement: String,
    /// Parts to hide while you're asked: left, top, width and height, from 0 to 1.
    pub cover: Vec<[f32; 4]>,
}
impl Card {
    fn key(&self) -> u64 {
        key_of(&format!("picture\n{}", self.file))
    }
    /// What you're asked to say about it.
    fn asks(&self) -> Vec<(&'static str, &str)> {
        [("The work", &self.work), ("Who made it", &self.by), ("When", &self.when), ("Movement", &self.movement)]
            .into_iter()
            .filter(|x| !x.1.is_empty())
            .map(|x| (x.0, x.1.as_str()))
            .collect()
    }
    /// What's hidden: what you covered, or else half of it, a different half from time to time.
    fn hidden(&self, turn: u64) -> Vec<[f32; 4]> {
        if !self.cover.is_empty() {
            return self.cover.clone();
        }
        vec![match (self.key().wrapping_add(turn)) % 4 {
            0 => [0.0, 0.0, 0.5, 1.0],
            1 => [0.5, 0.0, 0.5, 1.0],
            2 => [0.0, 0.0, 1.0, 0.5],
            _ => [0.0, 0.5, 1.0, 0.5],
        }]
    }
}

fn folder(data: &Path) -> PathBuf {
    data.join("picture-cards")
}
pub fn load(data: &Path) -> Vec<Card> {
    fs::read(folder(data).join("cards.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn save(data: &Path, list: &[Card]) -> std::io::Result<()> {
    crate::base::put_file(&folder(data).join("cards.json"), &serde_json::to_vec_pretty(list)?)
}
pub fn is_picture(p: &str) -> bool {
    let e = p.rsplit('.').next().unwrap_or("").to_lowercase();
    ["png", "jpg", "jpeg", "webp", "bmp", "gif", "tif", "tiff", "avif"].contains(&e.as_str())
}
/// Copies pictures in as new cards. Returns how many.
/// Copies pictures in. Returns a card for each that isn't there yet.
fn take_in(data: &Path, have: &[String], paths: &[String]) -> Vec<Card> {
    let dir = folder(data);
    let mut new: Vec<Card> = vec![];
    for p in paths.iter().filter(|p| is_picture(p)) {
        let Ok(bytes) = fs::read(p) else { continue };
        let e = p.rsplit('.').next().unwrap_or("png").to_lowercase();
        let file = format!("{:016x}.{e}", key_of(&format!("{}\n{}", bytes.len(), crate::ui::kept_id(("card", &bytes)))));
        if have.contains(&file) || new.iter().any(|c| c.file == file) {
            continue;
        }
        if fs::create_dir_all(&dir).and_then(|_| fs::write(dir.join(&file), &bytes)).is_err() {
            continue;
        }
        let name = Path::new(p).file_stem().map_or_else(String::new, |s| s.to_string_lossy().replace(['_', '-'], " "));
        new.push(Card { file, work: name, ..Default::default() });
    }
    new
}

#[derive(Default)]
pub struct RecallPage {
    body: Body,
    list: Option<Vec<Card>>,
}
fn card_key(c: &Card) -> u64 {
    id(("picture card", &c.file))
}
impl RecallPage {
    fn add(&mut self, a: &mut App, paths: &[String]) {
        let have: Vec<String> = self.list.get_or_insert_with(|| load(&a.data)).iter().map(|c| c.file.clone()).collect();
        let (data, paths) = (a.data.clone(), paths.to_vec());
        if a.testing {
            return self.added(a, take_in(&data, &have, &paths));
        }
        // (A folder full of photos is a lot to read.)
        a.in_background(move || {
            let new = take_in(&data, &have, &paths);
            Box::new(move |a: &mut App| {
                if a.with_view::<RecallPage, _>(|v, a| v.added(a, new.clone())).is_none() {
                    RecallPage::default().added(a, new);
                }
            })
        });
    }
    fn added(&mut self, a: &mut App, new: Vec<Card>) {
        let n = new.len();
        let list = self.list.get_or_insert_with(|| load(&a.data));
        list.extend(new);
        if n == 0 {
            a.sound(Sound::End);
            return a.toasts.with("images", "No new pictures in that.", Act::None);
        }
        if let Err(e) = save(&a.data, list) {
            return a.toasts.problem(format!("The cards couldn't be saved: {e}"));
        }
        a.ui.want = list.last().map(card_key);
        a.sound(Sound::Saved);
        a.s.add("picture card");
        a.toasts.with("images", format!("{} added. Open one to say what it is.", amount(n, "card")), Act::None);
    }
    fn on(&self, a: &App) -> Option<usize> {
        self.list.iter().flatten().position(|c| card_key(c) == a.ui.focus)
    }
    fn options(&self, a: &mut App, i: usize) {
        let Some(c) = self.list.as_ref().and_then(|l| l.get(i)).cloned() else { return };
        let mut o = Options::new(if c.work.is_empty() { "Picture card" } else { &c.work }, a.options_place(true));
        let x = c.clone();
        o.add("pencil", "What it is…", move |a| a.edit_card(x.file.clone()));
        let x = c.clone();
        o.add("square-dashed", "Choose what's covered", move |a| a.open_cover(x.file.clone()));
        let x = c.clone();
        o.add("trash-2", "Take it away", move |a| a.remove_card(x.file.clone()));
        a.open(o);
    }
}

impl App {
    pub fn open_recall(&mut self) {
        self.s.add("recall");
        self.open(RecallPage::default());
    }
    fn change_card(&mut self, file: &str, work: impl FnOnce(&mut Card)) {
        let mut list = load(&self.data);
        if let Some(c) = list.iter_mut().find(|c| c.file == file) {
            work(c);
        }
        if let Err(e) = save(&self.data, &list) {
            self.toasts.problem(format!("The cards couldn't be saved: {e}"));
        }
        self.renew();
    }
    fn edit_card(&mut self, file: String) {
        let Some(c) = load(&self.data).into_iter().find(|c| c.file == file) else { return };
        let f = Form::new("picture card", "What is it?", "Save")
            .icon("images")
            .fill("The work, e.g. London Underground map", &c.work, 1)
            .fill("Who made it", &c.by, 1)
            .fill("When, e.g. 1933", &c.when, 1)
            .fill("Movement, e.g. Modernism", &c.movement, 1)
            .save(move |a, f| {
                let v: Vec<String> = (0..4).map(|i| f.text(i).trim().to_string()).collect();
                if v.iter().all(|x| x.is_empty()) {
                    return Err("Fill in at least one of them.".into());
                }
                a.change_card(&file, |c| {
                    (c.work, c.by, c.when, c.movement) = (v[0].clone(), v[1].clone(), v[2].clone(), v[3].clone());
                });
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(f);
    }
    fn remove_card(&mut self, file: String) {
        let list = load(&self.data);
        let Some(gone) = list.iter().find(|c| c.file == file).cloned() else { return };
        let rest: Vec<Card> = list.into_iter().filter(|c| c.file != file).collect();
        if let Err(e) = save(&self.data, &rest) {
            return self.toasts.problem(format!("The cards couldn't be saved: {e}"));
        }
        // The picture itself stays in the folder, so this can be taken back.
        self.sound(Sound::Untick);
        self.undo_with("The card is back.".to_string(), move |a| {
            let mut l = load(&a.data);
            l.push(gone.clone());
            let ok = save(&a.data, &l).is_ok();
            a.renew();
            ok
        });
        self.toasts.with("undo-2", "Card taken away. Ctrl+Z brings it back.", act(|a| a.undo()));
        self.renew();
    }
    fn open_cover(&mut self, file: String) {
        let Some(card) = load(&self.data).into_iter().find(|c| c.file == file) else { return };
        self.open(CoverPage { card, from: None, to: (0.0, 0.0), shown: R::default() });
    }
    /// Asks you the cards that are due, then new ones.
    pub fn open_drill(&mut self) {
        let mut cards: Vec<Card> = load(&self.data).into_iter().filter(|c| !c.asks().is_empty()).collect();
        if cards.is_empty() {
            self.sound(Sound::End);
            return self.toasts.with("images", "Say what at least one picture is first (open it).", Act::None);
        }
        let today = self.now.div_euclid(DAY);
        let mem = &self.practise.learned.cards;
        // Due ones first, then new ones, then those you know least.
        cards.sort_by_key(|c| match mem.get(&c.key()) {
            Some(t) if t.seen > 0 && t.due.div_euclid(DAY) <= today => (0, (t.knows(self.now) * 1000.0) as i64),
            Some(t) if t.seen > 0 => (2, (t.knows(self.now) * 1000.0) as i64),
            _ => (1, 0),
        });
        cards.truncate(20);
        self.s.add("drill");
        self.open(DrillPage { cards, at: 0, shown: false, right: 0, since: self.t });
    }
    /// The day before your next exam: nothing is put off past it.
    fn drill_until(&self) -> Option<i64> {
        let today = self.now.div_euclid(DAY);
        let next = self.facts.exams.iter().map(|e| e.due.at.div_euclid(DAY)).filter(|d| *d > today).min()?;
        Some((next - 1) * DAY + DAY / 2)
    }
}

impl View for RecallPage {
    fn name(&self) -> &'static str {
        "recall"
    }
    fn state(&self) -> String {
        let l = self.list.clone().unwrap_or_default();
        format!("{} cards: {}", l.len(), l.iter().map(|c| format!("{}/{}/{}", c.work, c.by, c.cover.len())).collect::<Vec<_>>().join(" | "))
    }
    fn changed(&mut self, a: &mut App) {
        self.list = Some(load(&a.data));
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        self.add(a, paths);
        true
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        if self.on(a).is_some() {
            l.extend([(Cap::Open, "What it is"), (Cap::Options, "More")]);
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if self.list.is_none() {
            self.list = Some(load(&a.data));
            a.ui.want = self.list.as_ref().and_then(|l| l.first()).map(card_key);
        }
        let list = self.list.clone().unwrap_or_default();
        a.ui.fallback = list.first().map_or(id(("page button", 0)), card_key);
        let y = a.page_head(
            "Picture cards",
            &if list.is_empty() { String::new() } else { amount(list.len(), "card") },
            vec![
                (
                    Some("image-plus"),
                    "Add pictures".into(),
                    act(|a| {
                        let files = a.os.choose(
                            "Choose pictures of design work",
                            false,
                            &[("Pictures", "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.tif;*.tiff;*.avif")],
                            true,
                            None,
                        );
                        if !files.is_empty() {
                            a.with_view::<RecallPage, _>(|p, a| p.add(a, &files));
                        }
                    }),
                ),
                (Some("play"), "Practise".into(), act(|a| a.open_drill())),
            ],
        );
        let gap = 18.0 * u;
        let wide = w - edge * 2.0;
        let across = ((wide + gap) / (a.m(200.0, 290.0) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (across - 1) as f32) / across as f32;
        let ch = cw * 0.75;
        let text = a.m(46.0, 64.0);
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, list.len().div_ceil(across) as f32 * (ch + text + gap) + 90.0 * u - (h - y));
        self.body.begin(a, y);
        if list.is_empty() {
            a.g.text(
                "Press Add pictures, or drop them here: posters, chairs, typefaces, anything on your exam.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)),
                wide,
                QUIET,
            );
        }
        for (i, c) in list.iter().enumerate() {
            let top = (i / across) as f32 * (ch + text + gap);
            let b = r(edge + (i % across) as f32 * (cw + gap), y + top - at, cw, ch);
            let key = card_key(c);
            self.body.at(key, top, top + ch + text);
            if i > 0 && !self.body.near(a, key, top, top + ch + text) {
                continue;
            }
            a.ui.put(&a.g, key, b, Act::Tell(i as u32));
            if b.bottom() + text < 0.0 || b.y > h {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, a.ui.lit(key) as u8 as f32, 0.14);
            a.card_glass(b, hot, 14.0 * u);
            a.art(&a.pics.file(folder(&a.data).join(&c.file)), Size::Card, b.grow(-3.0 * u), 12.0 * u, (0.5, 0.5));
            a.ring(key, b, 14.0 * u);
            let name = if c.work.is_empty() { "Not named yet" } else { &c.work };
            a.g.text(name, b.x + 2.0 * u, b.bottom() + 8.0 * u, font(a.m(13.0, 18.0)).weight(600).lines(1), cw, white(0.96));
            let by = [c.by.as_str(), c.when.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", ");
            a.g.text(&by, b.x + 2.0 * u, b.bottom() + a.m(27.0, 40.0), font(a.m(11.5, 16.0)).lines(1), cw, QUIET);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if let Some(file) = self.list.as_ref().and_then(|l| l.get(n as usize)).map(|c| c.file.clone()) {
            a.edit_card(file);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain()
            && p.key == Key::Char('o')
            && let Some(i) = self.on(a)
        {
            self.options(a, i);
            return true;
        }
        crate::pages::page_key(a, &mut self.body, p)
    }
}

/// Where the picture of a card goes, and it's drawn there. None while it's still on its way.
fn picture(a: &mut App, file: &str, room: R) -> Option<R> {
    let src = a.pics.file(folder(&a.data).join(file));
    let pic = a.pics.get(&src, Size::Full)?;
    // (A large one is kept packed: it's there to draw with from the next frame on.)
    if !a.g.unfold(&pic) {
        a.ui.moving = true;
        return None;
    }
    Some(a.g.whole(&pic, room, 1.0, (0.5, 0.5)))
}
fn part_of(of: R, c: [f32; 4]) -> R {
    r(of.x + of.w * c[0], of.y + of.h * c[1], of.w * c[2], of.h * c[3])
}

/// Dragging over the parts of a picture that are to be hidden.
struct CoverPage {
    card: Card,
    from: Option<(f32, f32)>,
    to: (f32, f32),
    shown: R,
}
impl CoverPage {
    fn undo(&mut self, a: &mut App) {
        if self.card.cover.pop().is_some() {
            self.keep(a);
            a.sound(Sound::Untick);
        } else {
            a.sound(Sound::End);
        }
    }
    fn keep(&self, a: &mut App) {
        let c = self.card.clone();
        a.change_card(&c.file, |x| x.cover = c.cover.clone());
    }
}
impl View for CoverPage {
    fn name(&self) -> &'static str {
        "cover"
    }
    fn state(&self) -> String {
        format!("{} parts covered", self.card.cover.len())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Back, "Done")]
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let y = a.page_head(
            "What's covered",
            "Drag over what would give it away",
            vec![(
                Some("undo-2"),
                "Undo".into(),
                act(|a| {
                    a.with_view::<CoverPage, _>(|p, a| p.undo(a));
                }),
            )],
        );
        let room = r(edge, y, w - edge * 2.0, h - y - 70.0 * u);
        if let Some(shown) = picture(a, &self.card.file, room) {
            self.shown = shown;
            for c in &self.card.cover {
                let b = part_of(shown, *c);
                a.g.block(b, 6.0 * u, night(0.82));
                a.g.frame(b, 6.0 * u, 2.0 * u, accent(0.95));
            }
            if let Some(f) = self.from {
                let b = r(f.0.min(self.to.0), f.1.min(self.to.1), (self.to.0 - f.0).abs(), (self.to.1 - f.1).abs());
                a.g.block(b, 6.0 * u, night(0.5));
                a.g.frame(b, 6.0 * u, 2.0 * u, white(1.0));
            }
        }
        a.draw_hints(&self.hints(a));
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let s = self.shown;
        let inside = |x: f32, y: f32| (x.within(s.x, s.right()), y.within(s.y, s.bottom()));
        match m {
            Mouse::Down(x, y) if s.w > 0.0 && x >= s.x && x <= s.right() && y >= s.y && y <= s.bottom() => {
                (self.from, self.to) = (Some((x, y)), (x, y));
                true
            }
            Mouse::Move(x, y) if self.from.is_some() => {
                self.to = inside(x, y);
                true
            }
            Mouse::Up(x, y) => {
                let Some(f) = self.from.take() else { return false };
                let t = inside(x, y);
                let (bw, bh) = ((t.0 - f.0).abs(), (t.1 - f.1).abs());
                if bw > 8.0 && bh > 8.0 {
                    self.card.cover.push([(f.0.min(t.0) - s.x) / s.w, (f.1.min(t.1) - s.y) / s.h, bw / s.w, bh / s.h]);
                    self.keep(a);
                    a.sound(Sound::Tick);
                }
                true
            }
            _ => false,
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.key == Key::Back || p.ctrl && p.key == Key::Char('z') {
            self.undo(a);
            return true;
        }
        false
    }
}

struct DrillPage {
    cards: Vec<Card>,
    at: usize,
    shown: bool,
    right: usize,
    since: f64,
}
impl DrillPage {
    fn reveal(&mut self, a: &mut App) {
        self.shown = true;
        self.since = a.t;
        a.ui.want = Some(id("knew it"));
        a.sound(Sound::Select);
    }
    fn answer(&mut self, a: &mut App, knew: bool) {
        let Some(c) = self.cards.get(self.at) else { return };
        let until = a.drill_until();
        a.practise.learned.answer(c.key(), if knew { Grade::Good } else { Grade::Again }, a.now, until);
        self.right += knew as usize;
        self.at += 1;
        self.shown = false;
        self.since = a.t;
        a.sound(if knew { Sound::Tick } else { Sound::Untick });
        a.ui.want = Some(id("show it"));
    }
}
impl View for DrillPage {
    fn name(&self) -> &'static str {
        "drill"
    }
    fn state(&self) -> String {
        format!("card {} of {}, {}, {} right", self.at + 1, self.cards.len(), if self.shown { "shown" } else { "asked" }, self.right)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Stop")]
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let count = if self.at < self.cards.len() { format!("{} of {}", self.at + 1, self.cards.len()) } else { String::new() };
        let y = a.page_head("Picture cards", &count, vec![]);
        let Some(c) = self.cards.get(self.at).cloned() else {
            let words = format!("You knew {} of {}. The others come back sooner.", self.right, self.cards.len());
            let t = a.g.words(&words, font(a.m(22.0, 30.0)).weight(600), w - edge * 2.0);
            a.g.say(&t, (w - t.w) / 2.0, h * 0.42, white(1.0));
            let label = "Done";
            let bw = a.pill_width(label, false);
            a.ui.fallback = id("drill done");
            a.pill(id("drill done"), ((w - bw) / 2.0, h * 0.42 + t.h + 30.0 * u), label, None, 0.0, false, act(|a| a.back()));
            a.draw_hints(&self.hints(a));
            return;
        };
        let side = (w * 0.3).clamp(240.0 * u, 460.0 * u);
        let room = r(edge, y, w - edge * 2.0 - side - 30.0 * u, h - y - 70.0 * u);
        if let Some(shown) = picture(a, &c.file, room)
            && !self.shown
        {
            for part in c.hidden(a.practise.learned.turn) {
                let b = part_of(shown, part);
                a.g.block(b, 4.0 * u, night(1.0));
                a.g.frame(b.grow(-1.0), 4.0 * u, 1.5 * u, white(0.25));
                a.g.icon("circle-help", b.cx() - 18.0 * u, b.cy() - 18.0 * u, 36.0 * u, 1.6, white(0.6));
            }
        }
        let x = w - edge - side;
        let mut cy = y + 4.0 * u;
        for (what, answer) in c.asks() {
            a.g.text(what, x, cy, font(a.m(12.0, 16.0)).weight(600), side, QUIET);
            cy += a.m(20.0, 28.0);
            if self.shown {
                let t = a.g.words(answer, font(a.m(21.0, 30.0)).weight(600).lines(2), side);
                a.g.say(&t, x, cy, white(1.0));
                cy += t.h + 18.0 * u;
            } else {
                a.g.block(r(x, cy + 6.0 * u, side * 0.7, a.m(14.0, 20.0)), 7.0 * u, white(0.1));
                cy += a.m(48.0, 64.0);
            }
        }
        cy += 10.0 * u;
        if self.shown {
            a.ui.fallback = id("knew it");
            let bw = a.pill_width("Knew it", true);
            a.pill(id("knew it"), (x, cy), "Knew it", Some("check"), 0.0, false, Act::Tell(1));
            a.pill(id("not yet"), (x + bw + 12.0 * u, cy), "Not yet", Some("x"), 0.0, false, Act::Tell(2));
        } else {
            a.ui.fallback = id("show it");
            a.pill(id("show it"), (x, cy), "Show it", Some("eye"), 0.0, false, Act::Tell(0));
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            0 => self.reveal(a),
            1 => self.answer(a, true),
            _ => self.answer(a, false),
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if !p.plain() || self.at >= self.cards.len() {
            return false;
        }
        match p.key {
            Key::Char('1') if self.shown => self.answer(a, false),
            Key::Char('2') if self.shown => self.answer(a, true),
            Key::Space if !self.shown => self.reveal(a),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_come_in_once_and_hide_something() {
        let dir = std::env::temp_dir().join("bowerbird-cards-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("Red_chair-1.PNG");
        fs::write(&p, b"not really a picture").unwrap();
        fs::write(dir.join("words.txt"), b"no").unwrap();
        let paths = [p.to_string_lossy().into_owned(), dir.join("words.txt").to_string_lossy().into_owned()];
        let mut list = take_in(&dir, &[], &paths);
        assert_eq!(list.len(), 1);
        assert!(take_in(&dir, &[list[0].file.clone()], &paths).is_empty());
        assert_eq!(list[0].work, "Red chair 1");
        save(&dir, &list).unwrap();
        assert_eq!(load(&dir), list);
        let h = list[0].hidden(0);
        assert!(h.len() == 1 && h[0][2] * h[0][3] == 0.5);
        list[0].cover.push([0.1, 0.1, 0.2, 0.2]);
        assert_eq!(list[0].hidden(5), [[0.1, 0.1, 0.2, 0.2]]);
        let _ = fs::remove_dir_all(dir);
    }
}
