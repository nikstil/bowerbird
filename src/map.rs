//! The map of your world: a painted one or your own picture, with a pin for every place, character or event you put on it.
use crate::{app::*, base::*, boxes::Options, gfx::*, home::Item, paint, pics::*, sounds::Sound, ui::*, vault::*};
use std::sync::mpsc;

#[derive(Clone)]
struct Pin {
    path: String,
    at: (f32, f32),
    item: Item,
}
/// What's in the middle of the window, in percent of the map. At zoom 1 the map just fills the window.
#[derive(Clone, Copy, PartialEq, Debug)]
struct See {
    x: f32,
    y: f32,
    zoom: f32,
}
/// A pin that was picked up. Without a place from before, it's a new one.
struct Held {
    path: String,
    before: Option<(f32, f32)>,
}
#[derive(Default)]
struct Card {
    path: String,
    label: String,
    title: String,
    about: String,
    linked: String,
}
pub struct MapPage {
    card_size: std::cell::Cell<(f32, f32)>,
    picture: Option<String>,
    size: (f32, f32),
    now: See,
    to: See,
    /// While zooming, this point of the map stays where it is: from the middle of the window, and on the map.
    anchor: Option<(f32, f32, f32, f32)>,
    pins: Vec<Pin>,
    card: Card,
    held: Option<Held>,
    place: Option<String>,
    grab: Option<(String, (f32, f32), (f32, f32))>,
    pull: Option<See>,
    start: (f32, f32),
    dragged: bool,
    ready: bool,
    click: (f64, f32, f32),
    choosing: bool,
    saving: bool,
    seed: u32,
    begun: bool,
    came: f64,
    top: f32,
    gliders: (Glider, Glider, Glider),
    /// The zoom as it feels: each step is as big as the last. And what it was when it was last set here.
    near: (f32, f32),
}
fn pin_id(p: &str) -> u64 {
    id(("pin", p))
}
fn canvas() -> u64 {
    id("the map")
}

impl MapPage {
    fn new(place: Option<&str>) -> MapPage {
        let s = See { x: 50.0, y: 50.0, zoom: 1.0 };
        MapPage {
            card_size: Default::default(),
            picture: None,
            size: (1600.0, 900.0),
            now: s,
            to: s,
            anchor: None,
            pins: vec![],
            card: Card::default(),
            held: None,
            place: place.map(String::from),
            grab: None,
            pull: None,
            start: (0.0, 0.0),
            dragged: false,
            ready: false,
            click: (-1.0, 0.0, 0.0),
            choosing: false,
            saving: false,
            seed: 1,
            begun: false,
            came: 0.0,
            top: 0.0,
            gliders: Default::default(),
            near: (0.0, 1.0),
        }
    }
    fn fill(&mut self, a: &mut App) {
        self.picture = if self.choosing { None } else { a.v.map_picture() };
        let mut l: Vec<Pin> = if self.picture.is_none() {
            vec![]
        } else {
            a.v.notes_in("World")
                .into_iter()
                .filter_map(|p| {
                    let at = a.v.pin_of(&p)?;
                    let item = a.note_item(&p);
                    Some(Pin { path: p, at, item })
                })
                .collect()
        };
        if let Some(h) = &self.held
            && let Some(mine) = self.pins.iter().find(|p| p.path == h.path).cloned()
        {
            match l.iter_mut().find(|p| p.path == h.path) {
                Some(p) => p.at = mine.at,
                None => l.push(mine),
            }
        } // it stays in your hand
        self.pins = l;
        self.card.path.clear();
        if let Some(p) = &self.picture
            && let Some(d) = dims(&a.v.full(p))
        {
            self.size = d;
        }
    }

    /* ---------- Where things are ---------- */

    fn sheet(&self, a: &App, zoom: f32) -> (f32, f32) {
        let fill = (a.g.w / self.size.0).max(a.g.h / self.size.1);
        (self.size.0 * fill * zoom, self.size.1 * fill * zoom)
    }
    /// The zoom at which all of it fits.
    fn least(&self, a: &App) -> f32 {
        let (x, y) = (a.g.w / self.size.0, a.g.h / self.size.1);
        x.min(y) / x.max(y)
    }
    fn keep(&self, a: &App, s: See) -> See {
        let (mw, mh) = self.sheet(a, s.zoom);
        let k = |v: f32, map: f32, win: f32| if map <= win + 1.0 { 50.0 } else { v.within(win / map * 50.0, 100.0 - win / map * 50.0) };
        See { x: k(s.x, mw, a.g.w), y: k(s.y, mh, a.g.h), zoom: s.zoom }
    }
    fn on_screen(&self, a: &App, at: (f32, f32)) -> (f32, f32) {
        let (mw, mh) = self.sheet(a, self.now.zoom);
        (a.g.w / 2.0 + (at.0 - self.now.x) / 100.0 * mw, a.g.h / 2.0 + (at.1 - self.now.y) / 100.0 * mh)
    }
    fn on_map(&self, a: &App, x: f32, y: f32) -> (f32, f32) {
        let (mw, mh) = self.sheet(a, self.now.zoom);
        (self.now.x + (x - a.g.w / 2.0) / mw * 100.0, self.now.y + (y - a.g.h / 2.0) / mh * 100.0)
    }
    fn zoom_by(&mut self, a: &App, by: f32, at: (f32, f32)) -> bool {
        let was = self.to.zoom;
        let zoom = (was * by).within(self.least(a), 8.0);
        if (zoom - was).abs() < 0.001 {
            return false;
        }
        let m = self.on_map(a, at.0, at.1);
        self.anchor = Some((at.0 - a.g.w / 2.0, at.1 - a.g.h / 2.0, m.0, m.1));
        self.to.zoom = zoom;
        true
    }
    fn pan(&mut self, a: &App, dx: i32, dy: i32) -> bool {
        let was = self.to;
        let (mw, mh) = self.sheet(a, was.zoom);
        self.anchor = None;
        self.to = self.keep(
            a,
            See { x: was.x + dx as f32 * a.g.w * 0.22 / mw * 100.0, y: was.y + dy as f32 * a.g.h * 0.22 / mh * 100.0, zoom: was.zoom },
        );
        (self.to.x - was.x).abs() + (self.to.y - was.y).abs() > 0.01
    }
    /// Brings a point well into view.
    fn reveal(&mut self, a: &App, p: (f32, f32)) {
        let (mw, mh) = self.sheet(a, self.to.zoom);
        let (x, y) = ((p.0 - self.to.x) / 100.0 * mw / a.g.w, (p.1 - self.to.y) / 100.0 * mh / a.g.h);
        let (k, l) = (x.within(-0.36, 0.36), y.within(-0.2, 0.24));
        if (k, l) != (x, y) {
            self.anchor = None;
            self.to = self.keep(a, See { x: p.0 - k * a.g.w / mw * 100.0, y: p.1 - l * a.g.h / mh * 100.0, zoom: self.to.zoom });
        }
    }
    fn glide(&mut self, a: &mut App) {
        const SECS: f32 = 0.42;
        if self.now.zoom != self.near.1 {
            self.near.0 = self.now.zoom.ln();
        }
        let to = self.to.zoom.ln();
        self.gliders.0.step(&mut self.near.0, to, SECS, &mut a.ui);
        self.now.zoom = if self.near.0 == to { self.to.zoom } else { self.near.0.exp() };
        self.near.1 = self.now.zoom;
        if let Some((sx, sy, mx, my)) = self.anchor {
            let (mw, mh) = self.sheet(a, self.now.zoom);
            self.now = self.keep(a, See { x: mx - sx / mw * 100.0, y: my - sy / mh * 100.0, zoom: self.now.zoom });
            (self.to.x, self.to.y) = (self.now.x, self.now.y);
            if self.now.zoom == self.to.zoom {
                self.anchor = None;
            }
        } else {
            self.to = self.keep(a, self.to);
            let to = self.to;
            self.gliders.1.step(&mut self.now.x, to.x, SECS, &mut a.ui);
            self.gliders.2.step(&mut self.now.y, to.y, SECS, &mut a.ui);
            self.now = self.keep(a, self.now);
        }
    }

    /* ---------- Pins ---------- */

    fn chosen(&self, a: &App) -> Option<&Pin> {
        self.pins.iter().find(|p| pin_id(&p.path) == a.ui.focus)
    }
    fn go(&mut self, a: &mut App, path: &str) {
        a.ui.set(pin_id(path));
        if let Some(p) = self.pins.iter().find(|p| p.path == path).cloned() {
            self.reveal(a, p.at);
        }
    }
    /// Picks a pin up. It follows the arrow keys, a controller or the mouse until you put it down.
    fn pick_up(&mut self, a: &mut App, path: &str) {
        let before = self.pins.iter().find(|p| p.path == path).map(|p| p.at);
        if before.is_none() {
            self.pins.push(Pin { path: path.into(), at: (self.to.x, self.to.y), item: a.note_item(path) });
        }
        self.held = Some(Held { path: path.into(), before });
        a.ui.want = Some(pin_id(path));
        a.ui.set(pin_id(path));
        a.sound(Sound::Select);
    }
    fn put_down(&mut self, a: &mut App, keep: bool) {
        let Some(h) = self.held.take() else { return };
        let at = self.pins.iter().find(|p| p.path == h.path).map(|p| p.at);
        if keep {
            if let Some(at) = at {
                self.save(a, &h.path, at);
            }
            a.sound(Sound::Saved);
            return;
        }
        a.sound(Sound::Back);
        match h.before {
            Some(b) => {
                if let Some(p) = self.pins.iter_mut().find(|p| p.path == h.path) {
                    p.at = b;
                }
            }
            None => {
                self.pins.retain(|p| p.path != h.path);
                a.ui.set(canvas());
            }
        }
    }
    fn save(&mut self, a: &mut App, path: &str, at: (f32, f32)) {
        let v = format!("{:.1}, {:.1}", at.0.within(0.0, 100.0), at.1.within(0.0, 100.0));
        a.change(path, "The pin is back where it was.", |t| Some(with_prop(t, "pin", Some(&v))));
        self.fill(a);
    }
    fn take_off(&mut self, a: &mut App, path: &str) {
        a.ui.set(canvas());
        if a.change(path, "The pin is back.", |t| Some(with_prop(t, "pin", None))) {
            a.sound(Sound::Close);
            a.toasts.with("map-pin-off", format!("{} is off the map.", stem(path)), act(|a| a.undo()));
        }
        self.fill(a);
    }
    /// Something from your world, or something new, for a spot on the map.
    fn choose_pin(&mut self, a: &mut App, at: Option<(f32, f32)>) {
        let free: Vec<String> = a.v.notes_in("World").into_iter().filter(|p| a.v.kind_of(p).is_some() && a.v.pin_of(p).is_none()).collect();
        let spot = at.map_or((self.to.x, self.to.y), |p| (p.0.within(0.0, 100.0), p.1.within(0.0, 100.0)));
        if free.is_empty() {
            return a.choose_kind_at(None, Some(spot));
        }
        a.note_box(
            "What goes here?",
            free,
            Some(("plus", "Something new", act(move |a| a.choose_kind_at(None, Some(spot))))),
            move |a, p| {
                let p = p.to_string();
                a.with_view::<MapPage, _>(|m, a| {
                    if at.is_some() {
                        m.save(a, &p, spot);
                        a.ui.want = Some(pin_id(&p));
                        a.sound(Sound::Saved);
                    } else {
                        m.pick_up(a, &p);
                    }
                });
            },
        );
    }
    fn menu(&mut self, a: &mut App) {
        let k = a.px();
        let (x, y) = if a.ui.keys { (a.g.w / 2.0, a.g.h / 2.0) } else { a.ui.mouse() };
        let at = self.on_map(a, x, y);
        let mut o = Options::new("", r(x, y - 8.0 * k, 1.0, 1.0));
        o.add("map-pin", "Put something here…", move |a| {
            a.with_view::<MapPage, _>(|m, a| m.choose_pin(a, Some(at)));
        });
        o.add("maximize", "Show the whole map", |a| {
            a.with_view::<MapPage, _>(|m, a| {
                m.anchor = None;
                m.to = See { x: 50.0, y: 50.0, zoom: m.least(a) };
            });
        });
        a.open(o);
    }
    fn change_map(&mut self, a: &mut App) {
        let none = (!self.choosing && a.v.map_picture().is_some()).then_some("Paint a new one");
        a.picture_box("Choose your map", "World", none, |a, p| match p {
            Some(p) => {
                a.with_view::<MapPage, _>(|m, _| m.choosing = false);
                a.set_map(p);
            }
            None => {
                a.with_view::<MapPage, _>(|m, a| {
                    m.choosing = true;
                    m.came = a.t;
                    m.fill(a);
                });
            }
        });
    }

    /* ---------- Choosing a map ---------- */

    fn painting(&self) -> String {
        format!("World map {}", self.seed)
    }
    fn draw_start(&mut self, a: &mut App) {
        let first = a.v.map_picture().is_none();
        let (w, h, u, edge) = (a.g.w, a.g.h, a.u, a.edge());
        a.g.blend(r(0.0, h * 0.45, w, h * 0.55), 0.0, (0.0, h * 0.45), (0.0, h), &[(0.0, night(0.0)), (1.0, night(0.86))]);
        a.g.blend(r(0.0, 0.0, w, h * 0.3), 0.0, (0.0, 0.0), (0.0, h * 0.3), &[(0.0, night(0.8)), (1.0, night(0.0))]);
        a.page_head(if first { "Your world has no map yet" } else { "A new map" }, "", vec![]);
        let text = format!(
            "Start with this one, paint another, or use a picture of your own. {}",
            if first { "You can change it at any time." } else { "Everything on your map keeps its place, measured from the edges." }
        );
        let t = a.g.words(&text, font(a.m(14.0, 21.0)).height(1.45).lines(4), (690.0 * u).max(400.0 * a.dpi).min(w - edge * 2.0));
        let ph = a.m(38.0, 56.0);
        let y = h - 84.0 * u - ph;
        a.g.say(&t, edge, y - 24.0 * u - t.h, white(0.92));
        a.ui.row = 3;
        let use_ = id("use this map");
        a.ui.fallback = use_;
        let saving = self.saving;
        let b = a.pill(use_, (edge, y), if saving { "Painting it…" } else { "Use this map" }, None, 230.0 * u, true, Act::Tell(10));
        let b = a.pill(id("another map"), (b.right() + 14.0 * u, y), "Another one", Some("dices"), 0.0, false, Act::Tell(11));
        let b = a.pill(id("own map"), (b.right() + 14.0 * u, y), "My own picture", Some("image"), 0.0, false, Act::Tell(4));
        a.pill(id("draw map"), (b.right() + 14.0 * u, y), "Draw it myself", Some("pencil"), 0.0, false, act(|a| a.open_cartography()));
        let l = self.hints(a);
        if a.top_view_is_drawn() {
            a.draw_hints(&l);
        }
        let next = Src::Paint("map", format!("World map {}", self.seed % 9999 + 1), None);
        a.pics.get(&next, Size::Full); // so the next one is there at once
    }
    /// Paints the map as a large file and keeps it with your world.
    fn use_it(&mut self, a: &mut App) {
        if std::mem::replace(&mut self.saving, true) {
            return;
        }
        let (name, (send, get)) = (self.painting(), mpsc::channel());
        std::thread::spawn(move || {
            let (w, h) = (3200, 1800);
            let _ = send.send(jpeg(&Px { px: paint::paint("map", &name, None, w, h), w, h }, 0.92));
        });
        a.busy_with.push(Box::new(move |a| {
            let done = match get.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(b) => b.and_then(|b| a.put_in(&b, "World map.jpg", "World")),
                _ => None,
            };
            a.with_view::<MapPage, _>(|m, _| {
                m.saving = false;
                m.choosing = done.is_none() && m.choosing;
            });
            match done {
                Some(p) => {
                    a.v.refresh();
                    if a.set_map(&p) {
                        a.sound(Sound::Saved);
                        a.toasts.plain(format!("Saved as {}.", last(&p)));
                    }
                }
                None => a.toasts.problem("The map couldn't be saved. Is there room on the drive?"),
            }
            false
        }));
    }

    /* ---------- The map itself ---------- */

    fn draw_map(&mut self, a: &mut App, picture: &str) {
        self.glide(a);
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        let whole = r(0.0, 0.0, w, h);
        let live = a.top_view_is_drawn();
        a.ui.row = 3;
        a.ui.fallback = canvas();
        {
            let s = a.ui.put(&a.g, canvas(), whole, Act::Tell(1));
            s.first = true;
            s.alt = Act::Tell(2);
        }
        let src = a.file_src(picture);
        let pic = match a.pics.get(&src, Size::Large) {
            Some(p) if p.w >= w => Some(p),
            p => a.pics.get(&src, Size::Whole).or(p),
        };
        // A small one looks better when it was made larger.
        let (mw, mh) = self.sheet(a, self.now.zoom);
        let at = r(w / 2.0 - mw * self.now.x / 100.0, h / 2.0 - mh * self.now.y / 100.0, mw, mh);
        a.g.fill(whole, night(1.0));
        match pic {
            Some(p) => {
                a.g.whole(&p, at, 1.0, (0.5, 0.5));
            }
            None if a.pics.failed(&src, Size::Whole) => {
                a.g.text(
                    "This map can't be shown. Choose another picture with the button above.",
                    0.0,
                    h / 2.0,
                    font(a.m(15.0, 21.0)).centre(),
                    w,
                    QUIET,
                );
            }
            None => {}
        }
        a.g.blend(
            r(0.0, 0.0, w, 250.0 * u),
            0.0,
            (0.0, 0.0),
            (0.0, 250.0 * u),
            &[(0.0, night(0.82)), (0.5, night(0.4)), (1.0, night(0.0))],
        );
        let low = 330.0 * u;
        a.g.blend(r(0.0, h - low, w, low), 0.0, (0.0, h), (0.0, h - low), &[(0.0, night(0.84)), (0.55, night(0.36)), (1.0, night(0.0))]);
        let chosen = self.chosen(a).cloned();
        if live {
            let p = chosen.as_ref().map_or(String::new(), |p| p.path.clone());
            if self.card.path != p {
                self.card = match &chosen {
                    None => Card::default(),
                    Some(p) => {
                        let about = a.v.summary_of(&p.path);
                        let linked: Vec<String> = a.v.related_to(&p.path).iter().take(5).map(|q| stem(q).to_string()).collect();
                        Card {
                            path: p.path.clone(),
                            label: p.item.label.clone(),
                            title: p.item.title.clone(),
                            about,
                            linked: if linked.is_empty() { String::new() } else { format!("Linked with {}", linked.join(", ")) },
                        }
                    }
                };
            }
        }
        let mut order: Vec<usize> = (0..self.pins.len()).collect();
        let on = |p: &Pin| p.path == self.card.path;
        order.sort_by(|x, y| {
            let (p, q) = (&self.pins[*x], &self.pins[*y]);
            on(p).cmp(&on(q)).then(p.at.1.total_cmp(&q.at.1))
        });
        let d = a.m(34.0, 46.0);
        let mut taken = vec![r(0.0, 0.0, w, self.top)];
        let card = self.card_size.get();
        let card = r(a.edge() - 14.0 * u, h - 52.0 * u - card.1, card.0 + 28.0 * u, card.1 + 60.0 * u);
        let mut places = vec![(0.0, 0.0); self.pins.len()];
        for (i, p) in self.pins.iter().enumerate() {
            let (x, y) = self.on_screen(a, p.at);
            places[i] = (x, y);
            taken.push(r(x - d / 2.0, y - d * 1.2, d, d * 1.2));
        }
        let size = a.m(12.5, 16.0);
        for i in order.iter().rev() {
            let p = &self.pins[*i];
            let (x, y) = places[*i];
            if x < -200.0 || x > w + 200.0 || y < -60.0 || y > h + 160.0 {
                continue;
            }
            let t = a.g.words(&p.item.title, font(size).weight(600).centre(), 260.0 * u.max(a.dpi));
            let b = r(x - t.w / 2.0, y + 7.0 * u, t.w, t.h);
            let mine = on(p) || a.ui.hot(pin_id(&p.path));
            let free = mine || !card.meets(&b) && !taken.iter().enumerate().any(|(k, q)| k != i + 1 && q.meets(&b));
            let k = a.ui.ease_from(pin_id(&p.path) ^ 5, 0.0, free as u8 as f32, 0.2);
            if free {
                taken.push(b);
            }
            if k > 0.01 {
                a.g.save();
                a.g.fade(k);
                a.g.shadow(r(b.x + b.w * 0.08, b.y + b.h * 0.42, b.w * 0.84, b.h * 0.16), 26.0 * u, 0.5);
                a.g.say_on(&t, x - 130.0 * u.max(a.dpi), b.y, white(1.0));
                a.g.restore();
            }
        }
        for i in order {
            let p = self.pins[i].clone();
            let (x, y) = places[i];
            if x < -80.0 || x > w + 80.0 || y < -80.0 || y > h + 120.0 {
                continue;
            }
            let key = pin_id(&p.path);
            let held =
                self.held.as_ref().is_some_and(|q| q.path == p.path) || self.dragged && self.grab.as_ref().is_some_and(|q| q.0 == p.path);
            let k = a.ui.ease(
                key ^ 3,
                if on(&p) {
                    1.0
                } else if a.ui.hot(key) {
                    0.5
                } else {
                    0.0
                },
                0.18,
            );
            let lift = a.ui.ease(key ^ 7, held as u8 as f32, 0.16) * 14.0 * u;
            self.draw_pin(a, &p, x, y, d * (1.0 + 0.24 * k), lift, on(&p) && a.ui.keys && live);
        }
        if chosen.is_none() && a.ui.keys && live && a.ui.focus == canvas() {
            let (x, y) = (w / 2.0, h / 2.0);
            let k = a.m(9.0, 12.0);
            for (c, o) in [(night(0.6), 1.6), (white(0.95), 0.0)] {
                a.g.ring(x, y, k, 2.0 * u.max(0.8) + o * 2.0, c);
            }
            a.g.dot(x, y, 2.4 * u.max(0.8), white(0.95));
        } // where a new pin goes
        self.draw_card(a);
        let n = self.pins.len();
        self.top = a.page_head(
            "Map",
            &if n > 0 { amount(n, "pin") } else { String::new() },
            vec![(Some("map-pin"), "Add a pin".into(), Act::Tell(3)), (Some("image"), "Change map".into(), Act::Tell(4))],
        ) - 26.0 * u;
        let l = self.hints(a);
        if live {
            a.draw_hints(&l);
        }
    }
    fn draw_pin(&self, a: &mut App, p: &Pin, x: f32, y: f32, d: f32, lift: f32, ring: bool) {
        let u = a.u;
        let cy = y - d * 0.72 - lift;
        let key = pin_id(&p.path);
        let (q, q2) = (p.path.clone(), p.path.clone());
        {
            let s = a.ui.put(
                &a.g,
                key,
                r(x - d * 0.6, cy - d * 0.6, d * 1.2, d * 1.36),
                act(move |a| {
                    a.with_view::<MapPage, _>(|m, a| m.press_pin(a, &q));
                }),
            );
            s.mouse_only = true;
            s.alt = act(move |a| {
                a.with_view::<MapPage, _>(|m, a| m.pin_menu(a, &q2));
            });
        }
        a.g.shadow(r(x - d / 2.0, cy - d / 2.0 + 6.0 * u + lift, d, d), 16.0 * u, 0.62);
        let s = d * 0.36;
        a.g.save();
        a.g.spin(x, cy + d * 0.46, 45.0);
        a.g.block(r(x - s / 2.0, cy + d * 0.46 - s / 2.0, s, s), 3.0 * u, white(1.0));
        a.g.restore();
        a.g.dot(x, cy, d / 2.0 + 3.0 * u, white(1.0));
        let shown = p.item.cover.clone().filter(|c| !a.pics.failed(c, Size::Tile));
        let at = if shown.is_some() { a.focal(&p.path) } else { (0.5, 0.5) };
        a.art(&shown.unwrap_or(p.item.art.clone()), Size::Tile, r(x - d / 2.0, cy - d / 2.0, d, d), d / 2.0, at);
        if ring {
            let k = a.ui.since(a.ui.focused_at, 0.0, 0.14);
            a.g.ring(x, cy, d / 2.0 + (8.5 + 4.0 * (1.0 - glide(k))) * u, a.m(2.0, 3.0), white(0.4 + 0.6 * k));
        }
    }
    /// Who or what is there.
    fn draw_card(&mut self, a: &mut App) {
        let (w, h, u, edge) = (a.g.w, a.g.h, a.u, a.edge());
        let width = (560.0 * u).max(340.0 * a.dpi).min(w - edge * 2.0);
        let c = &self.card;
        let small = font(a.m(13.0, 18.0));
        if c.path.is_empty() {
            self.card_size.set((0.0, 0.0));
            if self.pins.is_empty() {
                let t = a.g.words(
                    "Nothing on it yet. Press P, or double-click a spot, to put something there.",
                    small.height(1.45).lines(3),
                    width,
                );
                a.g.say(&t, edge, h - 40.0 * u - t.h, white(0.92));
            }
            return;
        }
        let mut parts = vec![];
        if !c.label.is_empty() {
            parts.push((a.g.words(&c.label, small, width), QUIET, 0.0));
        }
        parts.push((a.g.words(&c.title, font(a.m(24.0, 38.0)).bold().height(1.15).lines(2), width), white(1.0), 2.0));
        if !c.about.is_empty() {
            parts.push((a.g.words(&c.about, font(a.m(14.0, 19.0)).height(1.42).lines(3), width), white(0.92), 6.0));
        }
        if !c.linked.is_empty() {
            parts.push((a.g.words(&c.linked, small.lines(2), width), QUIET, 8.0));
        }
        let high: f32 = parts.iter().map(|p| p.0.h + p.2 * u).sum();
        self.card_size.set((parts.iter().map(|p| p.0.w).fold(0.0, f32::max), high));
        let mut y = h - 38.0 * u - high;
        let k = a.ui.ease_from(id(("map card", &c.path)), 0.0, 1.0, 0.25);
        a.g.save();
        a.g.fade(k);
        for (t, ink, gap) in parts {
            y += gap * u;
            a.g.say(&t, edge, y, ink);
            y += t.h;
        }
        a.g.restore();
    }
    fn press_pin(&mut self, a: &mut App, path: &str) {
        if self.held.is_some() {
            return self.put_down(a, true);
        }
        if a.ui.keys || self.ready {
            a.open_note(path, None);
        } else {
            self.go(a, path);
        }
    }
    fn pin_menu(&mut self, a: &mut App, path: &str) {
        self.go(a, path);
        let item = a.note_item(path);
        let at = a.ui.spot(pin_id(path)).map_or(r(a.ui.mouse().0, a.ui.mouse().1, 1.0, 1.0), |s| s.r);
        let mut o = Options::new(&item.title, at);
        let q = || path.to_string();
        let p = q();
        o.add("file-text", "Open", move |a| a.open_note(&p, None));
        let p = q();
        o.add("pencil", "Open to edit", move |a| a.edit_note(&p));
        o.gap();
        let p = q();
        o.add("move", "Move on the map", move |a| {
            a.with_view::<MapPage, _>(|m, a| m.pick_up(a, &p));
        });
        let p = q();
        o.add("map-pin-off", "Take off the map", move |a| {
            a.with_view::<MapPage, _>(|m, a| m.take_off(a, &p));
        });
        o.gap();
        let p = q();
        o.add("image", "Choose picture…", move |a| a.choose_cover(&p));
        a.open(o);
    }
    /// The nearest pin that way: straight ahead counts more than sideways.
    fn nearest(&self, a: &App, from: (f32, f32), own: Option<&str>, dx: i32, dy: i32) -> Option<String> {
        self.pins
            .iter()
            .filter(|p| Some(p.path.as_str()) != own)
            .filter_map(|p| {
                let (x, y) = self.on_screen(a, p.at);
                let (x, y) = (x - from.0, y - from.1);
                let (ahead, side) = if dx != 0 { (x * dx as f32, y.abs()) } else { (y * dy as f32, x.abs()) };
                (ahead > 6.0 && side < ahead * 2.6).then_some((ahead + side * 2.0, &p.path))
            })
            .min_by(|p, q| p.0.total_cmp(&q.0))
            .map(|p| p.1.clone())
    }
}
impl View for MapPage {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        "map"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn changed(&mut self, a: &mut App) {
        self.fill(a);
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        self.picture.is_none().then(|| Src::Paint("map", self.painting(), None))
    }
    fn look(&self, _a: &App) -> Look {
        if self.picture.is_none() { Look { shade: 0.0, ..HOME_LOOK } } else { PAGE_LOOK }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if self.held.is_some() {
            return vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Move"), (Cap::Open, "Put down"), (Cap::Back, "Cancel")];
        }
        if self.picture.is_none() {
            return vec![(Cap::Open, "Choose"), (Cap::Back, "Back")];
        }
        let mut l = vec![];
        if self.chosen(a).is_some() {
            l.extend([(Cap::Open, "Open"), (Cap::Tick, "Move"), (Cap::Options, "Options")]);
        } else if a.ui.focus == canvas() {
            l.push((Cap::Open, "Put something here"));
        }
        match a.pad {
            None => l.extend([(Cap::Text("P"), "Add a pin"), (Cap::Text("+"), ""), (Cap::Text("−"), "Zoom")]),
            Some(crate::pad::Kind::PlayStation) => l.extend([(Cap::Text("L2"), ""), (Cap::Text("R2"), "Zoom")]),
            _ => l.extend([(Cap::Text("LT"), ""), (Cap::Text("RT"), "Zoom")]),
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.seed = (paint::seed_of(&a.v.root.to_string_lossy()) + (a.now / DAY) as u32) % 9999 + 1;
            self.fill(a);
            if let Some((x, y, zoom)) = a.map_at {
                self.now = self.keep(a, See { x, y, zoom: zoom.within(self.least(a), 8.0) });
                self.to = self.now;
            }
        }
        if self.picture.is_some()
            && let Some(p) = self.place.take()
        {
            if self.pins.iter().any(|x| x.path == p) {
                self.go(a, &p);
                a.ui.want = Some(pin_id(&p));
                self.now = self.to;
            } else {
                self.pick_up(a, &p);
            }
        }
        match self.picture.clone() {
            Some(p) => {
                self.draw_map(a, &p);
                a.map_at = Some((self.to.x, self.to.y, self.to.zoom));
            }
            None => self.draw_start(a),
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => {
                if self.held.is_some() {
                    self.put_down(a, true);
                } else {
                    self.choose_pin(a, Some((self.to.x, self.to.y)));
                }
            }
            2 => self.menu(a),
            3 => self.choose_pin(a, None),
            4 => self.change_map(a),
            10 => self.use_it(a),
            11 if !self.saving => self.seed = self.seed % 9999 + 1,
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let p = if p.pad {
            Press {
                key: match p.key {
                    Key::PageUp => Key::PageDown,
                    Key::PageDown => Key::PageUp,
                    k => k,
                },
                ..p
            }
        } else {
            p
        }; // R2 comes closer
        if self.picture.is_none() {
            return false;
        }
        let on = self.chosen(a).cloned();
        let (dx, dy) = match p.key {
            Key::Left => (-1, 0),
            Key::Right => (1, 0),
            Key::Up => (0, -1),
            Key::Down => (0, 1),
            _ => (0, 0),
        };
        let arrow = (dx, dy) != (0, 0) && p.plain();
        if let Some(h) = &self.held {
            if arrow {
                let (mw, mh) = self.sheet(a, self.to.zoom);
                let step = a.g.h * 0.018 * if p.again { 1.8 } else { 1.0 };
                let path = h.path.clone();
                if let Some(q) = self.pins.iter_mut().find(|q| q.path == path) {
                    q.at = (
                        (q.at.0 + dx as f32 * step / mw * 100.0).within(0.0, 100.0),
                        (q.at.1 + dy as f32 * step / mh * 100.0).within(0.0, 100.0),
                    );
                    let at = q.at;
                    self.reveal(a, at);
                }
            } else {
                match p.key {
                    Key::Enter | Key::Space if !p.again => self.put_down(a, true),
                    Key::Esc => self.put_down(a, false),
                    Key::Char('+' | '=') | Key::PageUp => {
                        self.zoom_by(a, 1.2, (a.g.w / 2.0, a.g.h / 2.0));
                    }
                    Key::Char('-') | Key::PageDown => {
                        self.zoom_by(a, 1.0 / 1.2, (a.g.w / 2.0, a.g.h / 2.0));
                    }
                    _ => {}
                }
            }
            return true;
        }
        if on.is_none() && a.ui.focus != canvas() {
            return false;
        }
        let mid = on.as_ref().map_or((a.g.w / 2.0, a.g.h / 2.0), |q| self.on_screen(a, q.at));
        if arrow {
            if let Some(next) = self.nearest(a, mid, on.as_ref().map(|q| q.path.as_str()), dx, dy) {
                self.go(a, &next);
                a.sound(Sound::Move);
            } else if self.pan(a, dx, dy) {
                if on.is_some() {
                    a.ui.set(canvas());
                }
                a.sound(Sound::Move);
            } else if dy < 0 {
                a.ui.set(id(("page button", Some("map-pin"))));
                a.sound(Sound::Move);
            } else {
                a.sound(Sound::End);
            }
            return true;
        }
        match p.key {
            Key::Char('+' | '=') | Key::PageUp => {
                let s = if self.zoom_by(a, 1.45, mid) { Sound::Move } else { Sound::End };
                a.sound(s);
            }
            Key::Char('-') | Key::PageDown => {
                let s = if self.zoom_by(a, 1.0 / 1.45, mid) { Sound::Move } else { Sound::End };
                a.sound(s);
            }
            Key::Char('p') if p.plain() && !p.again => self.choose_pin(a, None),
            Key::Char('x') | Key::Space if p.plain() && !p.again => match on {
                Some(q) => self.pick_up(a, &q.path),
                None => a.sound(Sound::End),
            },
            Key::Delete => match on {
                Some(q) => self.take_off(a, &q.path),
                None => a.sound(Sound::End),
            },
            Key::Char('o') if p.plain() && !p.again => match on {
                Some(q) => self.pin_menu(a, &q.path),
                None => self.menu(a),
            },
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        if self.picture.is_some() {
            let at = a.ui.mouse();
            self.zoom_by(a, (-dy.within(-1.6, 1.6) * 0.22).exp(), at);
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        if self.picture.is_none() {
            return false;
        }
        match m {
            Mouse::Down(x, y) => {
                if self.held.is_some() {
                    return true;
                }
                self.start = (x, y);
                self.dragged = false;
                let on = a.ui.under(x, y).map_or(0, |s| s.id);
                if let Some(p) = self.pins.iter().find(|p| pin_id(&p.path) == on).cloned() {
                    self.ready = a.ui.focus == on;
                    a.ui.set(on);
                    let s = self.on_screen(a, p.at);
                    self.grab = Some((p.path, p.at, (x - s.0, y - s.1)));
                } else if on == canvas() {
                    self.pull = Some(self.now);
                }
                true
            }
            Mouse::Move(x, y) => {
                if let Some(h) = &self.held {
                    let path = h.path.clone();
                    let to = self.on_map(a, x, y);
                    if let Some(p) = self.pins.iter_mut().find(|p| p.path == path) {
                        p.at = (to.0.within(0.0, 100.0), to.1.within(0.0, 100.0));
                    }
                    return true;
                }
                let far = (x - self.start.0).hypot(y - self.start.1);
                if let Some((path, _, off)) = self.grab.clone() {
                    if !self.dragged && far < 7.0 * a.dpi {
                        return true;
                    }
                    self.dragged = true;
                    let to = self.on_map(a, x - off.0, y - off.1);
                    if let Some(p) = self.pins.iter_mut().find(|p| p.path == path) {
                        p.at = (to.0.within(0.0, 100.0), to.1.within(0.0, 100.0));
                    }
                    return true;
                }
                if let Some(from) = self.pull {
                    if !self.dragged && far < 5.0 * a.dpi {
                        return true;
                    }
                    self.dragged = true;
                    let (mw, mh) = self.sheet(a, self.now.zoom);
                    self.anchor = None;
                    self.now = self.keep(
                        a,
                        See {
                            x: from.x - (x - self.start.0) / mw * 100.0,
                            y: from.y - (y - self.start.1) / mh * 100.0,
                            zoom: self.now.zoom,
                        },
                    );
                    self.to = self.now;
                    return true;
                }
                false
            }
            Mouse::Up(x, y) => {
                if self.held.is_some() {
                    self.put_down(a, true);
                    return true;
                }
                if let Some((path, ..)) = self.grab.take() {
                    if !std::mem::take(&mut self.dragged) {
                        return false;
                    }
                    if let Some(p) = self.pins.iter().find(|p| p.path == path).cloned() {
                        self.save(a, &path, p.at);
                        a.sound(Sound::Saved);
                    }
                    return true;
                }
                if self.pull.take().is_some() {
                    if !std::mem::take(&mut self.dragged) {
                        let twice = a.t - self.click.0 < 0.42 && (x - self.click.1).hypot(y - self.click.2) < 7.0 * a.dpi;
                        self.click = if twice { (-1.0, 0.0, 0.0) } else { (a.t, x, y) };
                        if twice {
                            let at = self.on_map(a, x, y);
                            self.choose_pin(a, Some(at));
                        }
                    }
                    return true;
                }
                false
            }
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.held.is_some() {
            self.put_down(a, false);
            return true;
        }
        if self.choosing && a.v.map_picture().is_some() {
            self.choosing = false;
            self.fill(a);
            a.ui.set(canvas());
            a.sound(Sound::Back);
            return true;
        }
        false
    }
    fn moved(&mut self, a: &mut App, _old: &str, _new: &str) {
        self.fill(a);
    }
}
impl App {
    /// Shows the map, with one pin selected or a new one in your hand.
    pub fn open_map(&mut self, path: Option<&str>) {
        self.open(MapPage::new(path));
    }
    pub fn set_map(&mut self, picture: &str) -> bool {
        let v = format!("[[{picture}]]");
        self.change(&index_path("World"), "The map is the one from before.", |t| Some(with_prop(t, "map", Some(&v))))
    }
}
