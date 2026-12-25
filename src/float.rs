//! Floating windows: something you had open, taken out of the app into a small window of its own. A web page stays the same page (your
//! chat, your place in a film), a note stays a note, and music becomes a small pill. They stay above the app; pinned ones stay above other
//! programs too.
use crate::{
    app::*,
    gfx::*,
    home::{Item, What},
    panes::*,
    pics::*,
    playing::{Ask, Heard},
    sounds::Sound,
    things::{Sort as Of, Thing},
    ui::*,
};
use std::rc::Rc;

/// As many as can float at once.
pub const MOST: u8 = 10;
/// The pages of the app that work in a small window.
const VIEWS: [&str; 12] = ["note", "editor", "todos", "calendar", "plan", "focus", "wheel", "board", "year", "habits", "time", "trophies"];

/// What floats.
#[derive(Clone)]
pub enum Holds {
    /// A web page, or only the film that plays on it.
    Page { n: u32, thing: Rc<Thing>, film: bool },
    /// A page of the app.
    View,
    /// What plays, as a small pill.
    Music,
}

#[derive(Clone)]
pub struct Float {
    pub what: Holds,
    pub title: String,
    /// It stays above other programs, not only above the app.
    pub pinned: bool,
    /// Whether its page plays and can go back, to draw its buttons anew when that changes.
    pub state: (bool, bool),
    /// The name its place and size are kept under.
    pub key: String,
    /// How wide its picture is for each step down, for one that keeps its shape.
    pub shape: Option<f32>,
}

/// The room for the header, and around the content where you pull it larger.
pub const BAR: f32 = 34.0;
pub const RIM: f32 = 5.0;
/// The buttons in the header.
const CLOSE: u32 = 1;
const PIN: u32 = 2;
const HOME: u32 = 3;
const BACK: u32 = 4;
const AGAIN: u32 = 5;
const PLAY: u32 = 6;

/// Where in a floating window of this size its content goes.
pub fn content(w: f32, h: f32, dpi: f32) -> R {
    let (bar, rim) = ((BAR * dpi).round(), (RIM * dpi).round());
    r(rim, bar, (w - 2.0 * rim).max(1.0), (h - bar - rim).max(1.0))
}
/// Which edges are at a place: left, top, right, bottom. All false: none, you're not pulling it larger there.
pub fn edges(x: f32, y: f32, w: f32, h: f32, dpi: f32) -> [bool; 4] {
    let (rim, corner) = ((RIM + 2.0) * dpi, 16.0 * dpi);
    let (left, right) = (x < rim, x > w - rim);
    let (top, bottom) = (y < rim * 0.6, y > h - rim);
    // At the corners both.
    let l = left || (top || bottom) && x < corner;
    let r_ = right || (top || bottom) && x > w - corner;
    let t = top || (left || right) && y < corner;
    let b = bottom || (left || right) && y > h - corner;
    [l, t, r_, b]
}
/// The new place of a window whose edges you pull by (dx, dy). It never gets smaller than `least`, and one with a shape keeps it.
pub fn pulled(at: [i32; 4], on: [bool; 4], (dx, dy): (i32, i32), least: (i32, i32), shape: Option<(f32, i32, i32)>) -> [i32; 4] {
    let [mut x, mut y, mut w, mut h] = at;
    if on[2] {
        w = (at[2] + dx).max(least.0);
    }
    if on[0] {
        w = (at[2] - dx).max(least.0);
    }
    if on[3] {
        h = (at[3] + dy).max(least.1);
    }
    if on[1] {
        h = (at[3] - dy).max(least.1);
    }
    // extra: what isn't picture, across and down
    if let Some((shape, across, down)) = shape {
        if on[0] || on[2] {
            h = ((w - across) as f32 / shape).round() as i32 + down;
        } else {
            w = ((h - down) as f32 * shape).round() as i32 + across;
        }
    }
    if on[0] {
        x = at[0] + at[2] - w;
    }
    if on[1] {
        y = at[1] + at[3] - h;
    }
    [x, y, w, h]
}

/* ---------- The header ---------- */

/// Draws what's around the content. Its buttons are pressed like any other.
pub fn chrome(a: &mut App, f: &Float) {
    let (w, h, d) = (a.g.w, a.g.h, a.dpi);
    let bar = (BAR * d).round();
    let ground = rgba(13, 18, 28, 1.0);
    a.g.fill(r(0.0, 0.0, w, bar), ground);
    a.g.fill(r(0.0, bar, (RIM * d).round(), h - bar), ground);
    a.g.fill(r(w - (RIM * d).round(), bar, (RIM * d).round(), h - bar), ground);
    a.g.fill(r(0.0, h - (RIM * d).round(), w, (RIM * d).round()), ground);
    a.g.fill(r(0.0, bar - d.max(1.0), w, d.max(1.0)), white(0.09));
    let s = (24.0 * d).round();
    let y = ((bar - s) / 2.0).round();
    let mut right = w - 6.0 * d - s;
    a.ui.row = 0;
    let button = |a: &mut App, x: &mut f32, n: u32, icon: &str, lit: bool| {
        let key = id(("float button", n));
        let b = r(*x, y, s, s);
        // (Noted down, and done once the window has let go.)
        a.ui.put(&a.g, key, b.grow(2.0 * d), act(move |a| a.float_press = Some(n))).mouse_only = true;
        let v = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.1);
        a.g.block(b, 7.0 * d, white(if lit { 0.16 } else { 0.04 } + 0.14 * v));
        let z = 14.0 * d;
        a.g.icon(icon, b.cx() - z / 2.0, b.cy() - z / 2.0, z, 2.2, white(0.92));
        *x -= s + 4.0 * d;
    };
    button(a, &mut right, CLOSE, "x", false);
    button(a, &mut right, HOME, "maximize-2", false);
    button(a, &mut right, PIN, if f.pinned { "pin" } else { "pin-off" }, f.pinned);
    let mut left = 8.0 * d;
    if let Holds::Page { n, film, .. } = f.what {
        if film {
            let on = a.web.sounding(n);
            button(a, &mut right, PLAY, if on { "pause" } else { "play" }, false);
        } else {
            let mut x = 6.0 * d;
            let go = |a: &mut App, x: &mut f32, n_: u32, icon: &str| {
                let mut at = *x;
                button(a, &mut at, n_, icon, false);
                *x += s + 4.0 * d;
            };
            if a.web.can_go_back(n) {
                go(a, &mut x, BACK, "arrow-left");
            }
            go(a, &mut x, AGAIN, "refresh-cw");
            left = x + 4.0 * d;
        }
    }
    let room = right + s - left - 8.0 * d;
    let held = a.holding.filter(|h| Some(h.0) == a.pane);
    if held.is_some() {
        // The controller has it: a bright frame, and what its buttons do.
        a.g.frame(r(0.0, 0.0, w, h).grow(-d), 9.0 * d, 2.0 * d, accent(1.0));
    }
    if room > 30.0 * d {
        let says = held.map(|(_, inside)| {
            use crate::pad::Kind::Xbox;
            let [ok, back, pin, app, menu] =
                if a.pad == Some(Xbox) { ["A", "B", "X", "Y", "Menu"] } else { ["✕", "○", "□", "△", "Options"] };
            match (inside, &f.what) {
                (true, _) => format!("{back} done"),
                (_, Holds::View) => format!("{ok} use   {pin} pin   {app} app   {menu} close"),
                _ => format!("{ok} play   {pin} pin   {app} app   {menu} close"),
            }
        });
        let t = a.g.words(says.as_deref().unwrap_or(&f.title), font(13.0 * d).weight(600).lines(1), room);
        a.g.say(&t, left, (bar - t.h) / 2.0, white(0.92));
    }
    // The corner to pull.
    for k in [4.0, 8.0] {
        a.g.line(w - (k + 3.0) * d, h - 2.0 * d, w - 2.0 * d, h - (k + 3.0) * d, 1.4 * d, white(0.45));
    }
}

/* ---------- The music pill ---------- */

/// What plays, as a small pill that opens up under the mouse.
#[derive(Default)]
pub struct Pill {
    shown: Option<Heard>,
}
const PILL_PLAY: u32 = 1;
const PILL_NEXT: u32 = 2;
const PILL_PREV: u32 = 3;
const PILL_OPEN: u32 = 4;
const PILL_AWAY: u32 = 5;
/// Room around the pill for its shadow.
pub const ROOM: f32 = 18.0;

impl Pill {
    fn round(a: &mut App, key: &str, (x, y): (f32, f32), radius: f32, icon: &str, strong: bool, n: u32) {
        let key = id(("pill", key));
        let b = r(x - radius, y - radius, radius * 2.0, radius * 2.0);
        a.ui.put(&a.g, key, b.grow(2.0 * a.dpi), Act::Tell(n)).mouse_only = true;
        let v = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.1);
        a.g.dot(x, y, radius, if strong { mix(white(0.92), accent(1.0), v) } else { white(0.1 + 0.16 * v) });
        let s = radius * 1.02;
        a.g.icon(icon, x - s / 2.0, y - s / 2.0, s, 2.4, if strong { INK } else { white(0.95) });
    }
}
impl View for Pill {
    fn name(&self) -> &'static str {
        "pill"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn draw(&mut self, a: &mut App) {
        let d = a.dpi;
        if let Some(h) = a.playing.now.clone().filter(|h| !h.title.is_empty()) {
            self.shown = Some(h);
        }
        let over = a.ui.mouse_in;
        let k = glide(a.ui.ease(id("pill open"), over as u8 as f32, 0.22));
        let (w, h) = ((264.0 + 84.0 * k) * d, (46.0 + 46.0 * k) * d);
        let b = r(ROOM * d, ROOM * d, w, h);
        let radius = (23.0 - 3.0 * k) * d;
        a.wish.size = Some(((w + 2.0 * ROOM * d).round(), (h + 2.0 * ROOM * d).round()));
        a.wish.anchor = Some((0.5, 0.0));
        a.g.shadow(b.moved(0.0, 4.0 * d), 13.0 * d, 0.55);
        a.g.block(b, radius, rgba(8, 10, 16, 0.97));
        a.g.frame(b.grow(-0.5 * d), radius - 0.5 * d, d, white(0.13));
        a.ui.cover(&a.g, b);
        a.ui.row = 1;
        let Some(heard) = self.shown.clone() else {
            let t = a.g.words("Nothing is playing", font(13.0 * d).weight(600), b.w - 70.0 * d);
            a.g.say(&t, b.x + 18.0 * d, b.y + 23.0 * d - t.h / 2.0, QUIET);
            Self::round(a, "away", (b.right() - 23.0 * d, b.y + 23.0 * d), 13.0 * d, "x", false, PILL_AWAY);
            return;
        };
        let art = r(b.x + 7.0 * d, b.y + 7.0 * d, (32.0 + 8.0 * k) * d, (32.0 + 8.0 * k) * d);
        a.art(&heard.src(), Size::Tile, art, art.h / 2.0 - 8.0 * d * k, (0.5, 0.5));
        let x = art.right() + 10.0 * d;
        let room = b.right() - x - 46.0 * d;
        let name = a.g.words(&heard.title, font(13.5 * d).weight(650).lines(1), room);
        let who = if heard.artist.is_empty() { heard.app.clone() } else { heard.artist.clone() };
        let who = a.g.words(&who, font(12.0 * d).lines(1), room);
        a.g.say(&name, x, art.cy() - (name.h + who.h * k) / 2.0, white(1.0));
        if k > 0.01 {
            a.g.save();
            a.g.fade(k);
            a.g.say(&who, x, art.cy() - (name.h + who.h * k) / 2.0 + name.h, QUIET);
            a.g.restore();
        }
        // Closed: only pause. Open: the others and how far it is.
        let cy = art.cy();
        Self::round(a, "play", (b.right() - 23.0 * d, cy), 13.0 * d, if heard.on { "pause" } else { "play" }, true, PILL_PLAY);
        if k > 0.5 {
            a.g.save();
            a.g.fade(((k - 0.5) * 2.0).min(1.0));
            let y = b.bottom() - 19.0 * d;
            Self::round(a, "prev", (b.cx() - 36.0 * d, y), 12.0 * d, "skip-back", false, PILL_PREV);
            Self::round(a, "next", (b.cx() + 36.0 * d, y), 12.0 * d, "skip-forward", false, PILL_NEXT);
            Self::round(a, "open", (b.x + 21.0 * d, y), 12.0 * d, "maximize-2", false, PILL_OPEN);
            Self::round(a, "away", (b.right() - 21.0 * d, y), 12.0 * d, "x", false, PILL_AWAY);
            let (said, part) = a.music_time(&heard);
            if heard.secs > 0.0 {
                let t = a.g.words(&said, font(11.0 * d).digits(), 90.0 * d);
                let l = r(b.x + 14.0 * d, b.bottom() - 41.0 * d, b.w - 28.0 * d - t.w - 8.0 * d, 3.0 * d);
                a.g.block(l, l.h / 2.0, white(0.16));
                a.g.block(r(l.x, l.y, (l.w * part).max(l.h), l.h), l.h / 2.0, accent(1.0));
                a.g.say(&t, l.right() + 8.0 * d, l.cy() - t.h / 2.0, QUIET);
            }
            a.g.restore();
        }
        if heard.on && over {
            a.ui.wake_at(a.t + 0.5);
        } else if heard.on {
            a.ui.wake_at(a.t + 2.0);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let which = a.pane;
        match n {
            PILL_PLAY => a.later.push((act(|a| a.player(Ask::Toggle)), false)),
            PILL_NEXT => a.later.push((act(|a| a.player(Ask::Next)), false)),
            PILL_PREV => a.later.push((act(|a| a.player(Ask::Back)), false)),
            PILL_OPEN => a.later.push((
                act(move |a| {
                    if let Some(w) = which {
                        a.close_pane(w);
                    }
                    a.open_playing();
                }),
                true,
            )),
            PILL_AWAY => {
                a.sound(Sound::Close);
                a.close(true);
            }
            _ => {}
        }
        a.ui.moving = true;
    }
}

/* ---------- Taking things out and bringing them back ---------- */

impl App {
    /// The floating windows there are, with the pictures on top.
    pub fn floating(&self) -> usize {
        self.panes.iter().filter(|p| p.going.is_none() && matches!(p.which, Which::Float(_) | Which::Keep)).count()
    }
    pub fn room_to_float(&mut self) -> Option<Which> {
        if self.floating() >= MOST as usize {
            self.sound(Sound::Problem);
            self.toasts.problem(format!("{MOST} windows float already. Close one first."));
            return None;
        }
        (0..MOST).map(Which::Float).find(|w| self.pane_at(*w).is_none())
    }
    /// The floating window that has a web page, by the page's number.
    pub fn float_of(&self, n: u32) -> Option<Which> {
        self.panes
            .iter()
            .find(|p| p.going.is_none() && p.float.as_ref().is_some_and(|f| matches!(f.what, Holds::Page { n: m, .. } if m == n)))
            .map(|p| p.which)
    }
    pub fn pill_open(&self) -> Option<Which> {
        self.panes.iter().find(|p| p.going.is_none() && p.float.as_ref().is_some_and(|f| matches!(f.what, Holds::Music))).map(|p| p.which)
    }
    /// Where a new one goes: where it was the last time, or further down the right side each time. Sizes in units of the screen.
    fn float_place(&self, key: &str, (w, h): (f32, f32)) -> ([i32; 4], f32) {
        let was = self.s.float_places.get(key).copied();
        let s = was.map_or_else(|| self.os.screen(), |p| self.os.screen_at(p[0] + 40, p[1] + 20));
        let d = s.dpi;
        let [sx, sy, sw, sh] = s.free;
        let at = was.map_or_else(
            || {
                let (w, h) = ((w * d) as i32, (h * d) as i32);
                let k = (self.floating() % 6) as i32 * (30.0 * d) as i32;
                let x = if key == "music" { sx + (sw - w) / 2 } else { sx + sw - w - (36.0 * d) as i32 - k };
                let y = if key == "music" { sy + (6.0 * d) as i32 } else { sy + (90.0 * d) as i32 + k };
                [x, y, w, h]
            },
            |p| p,
        );
        let at = [at[0], at[1], at[2].min(sw), at[3].min(sh)];
        (crate::carry::inside(at, s.free, 0.0, d), d)
    }
    fn open_float(&mut self, which: Which, f: Float, size: (f32, f32), view: Box<dyn View>) -> bool {
        let (at, d) = self.float_place(&f.key, size);
        let at = match (f.shape, &f.what) {
            (Some(shape), Holds::Page { .. }) => {
                let inner = content(at[2] as f32, at[3] as f32, d);
                [at[0], at[1], at[2], (inner.w / shape).round() as i32 + at[3] - inner.h as i32]
            }
            _ => at,
        };
        if !self.open_pane(which, at, d, false, view) {
            return false;
        }
        if let Some(i) = self.pane_at(which) {
            self.panes[i].float = Some(f);
        }
        self.sound(Sound::Popup);
        true
    }
    /// Whether a tile can be opened straight into a floating window.
    pub fn can_float(&self, i: &Item) -> bool {
        match &i.what {
            What::Note(_) | What::Todos | What::Music => true,
            What::Thing(t) => matches!(t.sort, Of::Page | Of::Site),
            What::Tool(t) => *t == "gemini" || VIEWS.contains(t),
            _ => false,
        }
    }
    /// Opens a tile and floats it at once.
    pub fn open_floating(&mut self, i: &Item) {
        if matches!(i.what, What::Music) {
            return self.float_music();
        }
        self.open_item(i);
        self.settle();
        self.pop_out();
    }
    /// Takes what's in front out of the app. In a floating window it goes back in.
    pub fn pop_out(&mut self) {
        if let Some(which) = self.pane {
            // (A floating window can't be taken apart while it's the one at work.)
            self.later.push((act(move |a| a.dock_float(which)), true));
            return;
        }
        let Some(name) = self.top_view().map(|v| v.name()) else {
            // On Home with music on: that's what you mean.
            if self.playing.now.is_some() {
                return self.float_music();
            }
            self.sound(Sound::End);
            return self.toasts.with("picture-in-picture-2", "Open something first: a page, a note, a film or the player.", Act::None);
        };
        match name {
            "web" => {
                if let Some((n, thing)) = self.with_view::<crate::web::WebPage, _>(|p, _| p.what()) {
                    self.float_page(n, thing);
                }
            }
            "player" => self.float_music(),
            "viewer" => {
                if let Some(p) = self.top_view().and_then(|v| v.about()) {
                    self.close(true);
                    self.keep_on_top(vec![p], 0);
                }
            }
            n if VIEWS.contains(&n) => self.float_view(),
            _ => {
                self.sound(Sound::End);
                self.toasts.with("picture-in-picture-2", "This one can't float. Pages, notes, films, music and pictures can.", Act::None);
            }
        }
    }
    /// A web page goes into a window of its own, as it is. One that only plays music becomes the pill, and one with a film only the film.
    fn float_page(&mut self, n: u32, thing: Rc<Thing>) {
        let (address, film) = self.web.playing_on(n);
        let service = crate::player::service(&address).or_else(|| crate::player::service(&thing.target));
        // (With nothing on yet you'd have nothing to choose from: then the page itself floats.)
        if matches!(service, Some("Spotify" | "SoundCloud" | "YouTube Music")) && self.web.sounding(n) {
            // It goes on playing out of sight, and the pill says what.
            self.close(true);
            return self.float_music();
        }
        let Some(which) = self.room_to_float() else { return };
        let shape = film.filter(|_| service == Some("YouTube") || thing.sort != Of::Page);
        let title = self.web.title(n).unwrap_or_else(|| thing.title.clone());
        let f = Float {
            what: Holds::Page { n, thing: thing.clone(), film: shape.is_some() },
            title,
            pinned: shape.is_some(),
            state: (false, false),
            key: if shape.is_some() { "film".into() } else { format!("page:{}", thing.id) },
            shape,
        };
        let size = if shape.is_some() { (460.0, 300.0) } else { (500.0, 680.0) };
        self.web.take_out(n);
        self.close(true);
        if self.open_float(which, f, size, Box::new(Page)) {
            self.s.add("floated");
        } else {
            self.web.bring_in(n);
        }
    }
    /// What plays becomes a pill. There's only one.
    pub fn float_music(&mut self) {
        if let Some(w) = self.pill_open() {
            return self.front_float(w);
        }
        let Some(which) = self.room_to_float() else { return };
        if self.top_view().is_some_and(|v| v.name() == "player") {
            self.close(true);
        }
        let f = Float { what: Holds::Music, title: "Music".into(), pinned: true, state: (false, false), key: "music".into(), shape: None };
        if self.open_float(which, f, (300.0, 82.0), Box::new(Pill::default())) {
            if let Some(i) = self.pane_at(which) {
                self.panes[i].anchor = (0.5, 0.0);
            }
            self.s.add("floated");
        }
    }
    /// A page of the app goes into a window of its own.
    pub fn float_view(&mut self) {
        let Some(which) = self.room_to_float() else { return };
        let Some(i) = self.views.iter().rposition(|l| !l.closing) else { return };
        let Some(v) = self.views[i].view.as_ref() else { return };
        let name = v.name();
        let mirror = self.with_view::<crate::live::MirrorPage, _>(|m, _| (m.title.clone(), m.shape)).filter(|_| name == "mirror");
        let Some(v) = self.views[i].view.as_ref() else { return };
        let title = v.about().map_or_else(
            || {
                let mut n = name.to_string();
                if let Some(c) = n.get_mut(..1) {
                    c.make_ascii_uppercase();
                }
                if name == "todos" { "To-dos".into() } else { n }
            },
            |p| crate::vault::stem(&p).to_string(),
        );
        let key = format!("view:{name}");
        let size = match name {
            "calendar" | "board" | "plan" => (760.0, 580.0),
            "note" | "editor" => (520.0, 640.0),
            _ => (560.0, 600.0),
        };
        // A live view of another program takes its shape, and stays above the programs.
        let (title, size, pinned) = match mirror {
            Some((t, shape)) => (t.chars().take(40).collect(), (480.0, 480.0 / shape + BAR), true),
            None => (title, size, false),
        };
        let mut layer = self.views.remove(i);
        let f = Float { what: Holds::View, title, pinned, state: (false, false), key, shape: None };
        // The window starts empty, and the page moves in.
        if !self.open_float(which, f, size, Box::new(Page)) {
            self.views.insert(i, layer);
            return;
        }
        if let Some(p) = self.pane_at(which) {
            layer.opened = self.t;
            layer.quiet = true;
            self.panes[p].put(layer);
        }
        self.s.add("floated");
    }
    /// Brings a floating window above the others.
    pub fn front_float(&mut self, which: Which) {
        if let Some(i) = self.pane_at(which) {
            self.panes[i].raise = true;
            self.panes[i].due = 0.0;
        }
        self.sound(Sound::Popup);
    }
    /// A floating window goes away. A page stays where it is, paused, like one you left.
    pub fn drop_float(&mut self, which: Which) {
        let Some(i) = self.pane_at(which) else { return };
        if self.panes[i].going.is_some() {
            return;
        }
        match self.panes[i].float.as_ref().map(|f| f.what.clone()) {
            Some(Holds::Page { n, .. }) => {
                self.web.play(n, "pause");
                self.web.bring_in(n);
            }
            Some(Holds::View) => {
                // Its pages get to say goodbye, so nothing you typed is lost.
                self.in_pane(which, |a| {
                    while a.top_view().is_some() {
                        a.close(true);
                        a.settle();
                    }
                });
            }
            _ => {}
        }
        self.close_pane(which);
    }
    /// Back into the app, in full.
    pub fn dock_float(&mut self, which: Which) {
        let Some(i) = self.pane_at(which) else { return };
        match self.panes[i].float.as_ref().map(|f| f.what.clone()) {
            Some(Holds::Page { n, thing, .. }) => {
                self.web.bring_in(n);
                self.close_pane(which);
                self.open_web(&thing, None);
            }
            Some(Holds::View) => {
                let layers = self.panes[i].take_views();
                self.close_pane(which);
                for mut l in layers {
                    l.opened = self.t;
                    l.quiet = true;
                    self.views.push(l);
                }
                self.sound(Sound::Open);
            }
            Some(Holds::Music) => {
                self.close_pane(which);
                self.open_playing();
            }
            None => self.close_pane(which),
        }
        self.show_main();
    }
    /// The floating windows there are, in the order of their numbers.
    fn held_floats(&self) -> Vec<Which> {
        (0..MOST).map(Which::Float).filter(|w| self.pane_at(*w).is_some_and(|i| self.panes[i].going.is_none())).collect()
    }
    /// A controller press while the floating windows are about. True: it was for them.
    pub fn float_pad(&mut self, p: Press) -> bool {
        let floats = p.ctrl && p.key == Key::Char('`');
        if self.holding.is_some_and(|(w, _)| self.pane_at(w).is_none_or(|i| self.panes[i].going.is_some())) {
            self.holding = None;
        }
        let Some((which, inside)) = self.holding else {
            if !floats {
                return false;
            }
            // Take hold of one. If nothing floats yet, what's open floats first.
            if self.held_floats().is_empty() {
                self.pop_out();
            }
            if let Some(w) = self.held_floats().last().copied() {
                self.holding = Some((w, false));
                self.front_float(w);
            }
            return true;
        };
        let Some(i) = self.pane_at(which) else { return false };
        self.panes[i].due = 0.0;
        if floats {
            self.holding = None;
            self.sound(Sound::Close);
            return true;
        }
        let what = self.panes[i].float.as_ref().map(|f| f.what.clone());
        if inside {
            // Back from the last page inside means: out of the window again.
            if p.key == Key::Esc && self.panes[i].views.len() <= 1 {
                self.holding = Some((which, false));
                self.sound(Sound::Close);
            } else {
                self.pane_event(which, Event::Key(p));
            }
            return true;
        }
        let step = 40.0 * self.panes[i].dpi;
        let all = self.held_floats();
        let next = |d: usize| all.iter().position(|w| *w == which).map(|k| all[(k + d) % all.len()]);
        match p.key {
            Key::Left => self.float_move(which, -step, 0.0),
            Key::Right => self.float_move(which, step, 0.0),
            Key::Up => self.float_move(which, 0.0, -step),
            Key::Down => self.float_move(which, 0.0, step),
            Key::Char('q' | 'e') if !p.again => {
                if let Some(w) = next(if p.key == Key::Char('e') { 1 } else { all.len() - 1 }) {
                    self.holding = Some((w, false));
                    self.front_float(w);
                }
            }
            Key::Enter if !p.again => match what {
                Some(Holds::View) => {
                    self.holding = Some((which, true));
                    self.sound(Sound::Open);
                }
                Some(Holds::Page { n, film: true, .. }) => self.web.play(n, "toggle"),
                Some(Holds::Music) => self.player(Ask::Toggle),
                _ => {
                    self.holding = None;
                    self.dock_float(which);
                }
            },
            Key::Char('x') if !p.again => self.float_button(which, PIN),
            Key::Char('/') if !p.again => {
                self.holding = None;
                self.dock_float(which);
            }
            Key::Char('o') if !p.again => {
                self.float_button(which, CLOSE);
                let left = self.held_floats();
                self.holding = left.last().map(|w| (*w, false));
            }
            Key::Esc if !p.again => {
                self.holding = None;
                self.sound(Sound::Close);
            }
            _ => {}
        }
        self.panes_stale();
        true
    }
    /// The held window goes somewhere else, never off its screen.
    fn float_move(&mut self, which: Which, dx: f32, dy: f32) {
        let Some(i) = self.pane_at(which) else { return };
        let at = self.panes[i].at;
        let to = [at[0] + dx.round() as i32, at[1] + dy.round() as i32, at[2], at[3]];
        let s = self.os.screen_at(to[0] + to[2] / 2, to[1] + to[3] / 2);
        let p = &mut self.panes[i];
        let to = crate::carry::inside(to, s.free, p.margin(), s.dpi);
        if to == at {
            return self.sound(Sound::End);
        }
        (p.at, p.moved, p.due) = (to, true, 0.0);
        self.float_put(which, to);
        self.sound(Sound::Move);
    }
    /// The right stick makes the held window larger or smaller.
    pub fn float_stretch(&mut self, x: f32, y: f32) {
        let Some((which, false)) = self.holding else { return };
        let Some(i) = self.pane_at(which) else { return };
        let p = &self.panes[i];
        if !p.solid() {
            return;
        }
        let (at, d) = (p.at, p.dpi);
        let film = matches!(p.float.as_ref().map(|f| &f.what), Some(Holds::Page { film: true, .. }));
        let s = self.os.screen_at(at[0] + at[2] / 2, at[1] + at[3] / 2);
        // Down and to the right is larger.
        let by = |n: f32| (n * 28.0 * d).round() as i32;
        let low = if film { [240.0, 150.0] } else { [300.0, 200.0] }.map(|v| (v * d) as i32);
        let mut w = (at[2] + by(x)).clamp(low[0], s.free[2].max(low[0]));
        let mut h = (at[3] - by(y)).clamp(low[1], s.free[3].max(low[1]));
        if film {
            // A film keeps its shape: the stronger push counts.
            let k = at[3] as f32 / at[2].max(1) as f32;
            if y.abs() > x.abs() {
                w = ((h as f32 / k) as i32).max(low[0]).min(s.free[2]);
            }
            h = (w as f32 * k).round() as i32;
        }
        let p = &mut self.panes[i];
        let to = crate::carry::inside([at[0], at[1], w, h], s.free, p.margin(), s.dpi);
        if to != at {
            let _ = (p.at = to, p.moved = true, p.due = 0.0);
            let _ = p.fit();
            self.float_put(which, to);
        }
    }
    /// Every floating window goes away.
    pub fn drop_floats(&mut self) {
        let all: Vec<Which> = self.panes.iter().filter(|p| matches!(p.which, Which::Float(_) | Which::Keep)).map(|p| p.which).collect();
        if all.is_empty() {
            return self.sound(Sound::End);
        }
        for w in all {
            if w == Which::Keep {
                self.close_pane(w);
            } else {
                self.drop_float(w);
            }
        }
        self.sound(Sound::Close);
    }
    /// A button in a floating window's header.
    pub fn float_button(&mut self, which: Which, n: u32) {
        let Some(i) = self.pane_at(which) else { return };
        let Some(f) = self.panes[i].float.clone() else { return };
        let page = match f.what {
            Holds::Page { n, .. } => Some(n),
            _ => None,
        };
        match n {
            CLOSE => {
                self.sound(Sound::Close);
                self.drop_float(which);
            }
            PIN => {
                if let Some(f) = &mut self.panes[i].float {
                    f.pinned = !f.pinned;
                    let on = f.pinned;
                    self.sound(if on { Sound::Tick } else { Sound::Untick });
                    let said = if on { "It stays above other programs now." } else { "It stays above Bowerbird only." };
                    self.toasts.with("pin", said, Act::None);
                }
            }
            HOME => self.dock_float(which),
            BACK => {
                if let Some(n) = page {
                    self.web.go_back(n);
                }
            }
            AGAIN => {
                if let Some(n) = page {
                    self.web.reload(n);
                }
            }
            PLAY => {
                if let Some(n) = page {
                    self.web.play(n, "toggle");
                }
            }
            _ => {}
        }
        self.panes_stale();
    }
    /// Gives floating pages their windows, keeps the headers up to date, and takes away windows whose page is gone.
    pub fn float_pages(&mut self) {
        let mut gone = vec![];
        for p in &mut self.panes {
            let Some(f) = &mut p.float else { continue };
            let Holds::Page { n, film, .. } = f.what else { continue };
            if !self.web.there(n) {
                gone.push(p.which);
                continue;
            }
            let title = self.web.title(n).unwrap_or_else(|| f.title.clone());
            let state = (self.web.sounding(n), self.web.can_go_back(n));
            if title != f.title || state != f.state {
                (f.title, f.state, p.due) = (title, state, 0.0);
            }
            if p.window > 0 && p.going.is_none() {
                let c = content(p.at[2] as f32, p.at[3] as f32, p.scale());
                let at = (c.x as i32, c.y as i32, c.right() as i32, c.bottom() as i32);
                self.web.lend(n, crate::web::Out { window: p.window, at, film, dpi: p.scale() });
            }
        }
        for w in gone {
            self.close_pane(w);
        }
    }
    /// After something happened in a floating window: a page that was opened from it belongs in the app, and an empty window goes.
    pub fn float_settled(&mut self, which: Which, before: u64) {
        let Some(i) = self.pane_at(which) else { return };
        if !self.panes[i].float.as_ref().is_some_and(|f| matches!(f.what, Holds::View | Holds::Music)) {
            return;
        }
        let (moved, empty) = self
            .in_pane(which, |a| {
                a.settle();
                let new = |l: &Layer| l.n > before && !l.closing && l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page);
                let moved: Vec<Layer> = a.views.extract_if(.., |l| new(l)).collect();
                (moved, a.views.iter().all(|l| l.closing))
            })
            .unwrap_or_default();
        if !moved.is_empty() {
            self.views.extend(moved);
            self.show_main();
        }
        if empty {
            self.close_pane(which);
        }
    }
    /// You changed a floating window's size: it's kept for the next time.
    pub fn float_put(&mut self, which: Which, at: [i32; 4]) {
        if let Some(f) = self.pane_at(which).and_then(|i| self.panes[i].float.as_ref()) {
            self.s.float_places.insert(f.key.clone(), at);
            self.s.dirty = true;
        }
    }
    /// For the tests: what floats.
    pub fn floats_said(&self) -> String {
        self.panes
            .iter()
            .filter_map(|p| {
                let f = p.float.as_ref()?;
                let what = match &f.what {
                    Holds::Page { film: true, .. } => "film",
                    Holds::Page { .. } => "page",
                    Holds::View => "view",
                    Holds::Music => "music",
                };
                let held = match self.holding {
                    Some((w, false)) if w == p.which => " held",
                    Some((w, true)) if w == p.which => " inside",
                    _ => "",
                };
                Some(format!("{:?} {what} “{}”{}{held}", p.which, f.title, if f.pinned { " pinned" } else { "" }))
            })
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// What a floating window holds when the content isn't a page of the app: nothing to draw, a web page lies over it.
pub struct Page;
impl View for Page {
    fn name(&self) -> &'static str {
        "floating page"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn draw(&mut self, a: &mut App) {
        a.g.fill(r(0.0, 0.0, a.g.w, a.g.h), rgba(9, 12, 19, 1.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pulled_edges() {
        let at = [100, 100, 500, 400];
        // The right edge, the bottom, and a corner.
        assert_eq!(pulled(at, [false, false, true, false], (40, 9), (200, 150), None), [100, 100, 540, 400]);
        assert_eq!(pulled(at, [false, false, false, true], (9, -40), (200, 150), None), [100, 100, 500, 360]);
        assert_eq!(pulled(at, [false, false, true, true], (-900, -900), (200, 150), None), [100, 100, 200, 150]);
        // From the left and the top the other side stays where it is.
        assert_eq!(pulled(at, [true, true, false, false], (50, 30), (200, 150), None), [150, 130, 450, 370]);
        assert_eq!(pulled(at, [true, false, false, false], (900, 0), (200, 150), None), [400, 100, 200, 400]);
        // A film keeps its shape: 16 by 9, with 10 across and 40 down that aren't film.
        let film = Some((16.0 / 9.0, 10, 40));
        assert_eq!(pulled([0, 0, 330, 220], [false, false, true, false], (160, 0), (200, 150), film), [0, 0, 490, 310]);
        assert_eq!(pulled([0, 0, 330, 220], [false, false, false, true], (0, 90), (200, 150), film), [0, 0, 490, 310]);
    }
    #[test]
    fn where_the_edges_are() {
        let e = |x, y| edges(x, y, 500.0, 400.0, 1.0);
        assert_eq!(e(250.0, 200.0), [false; 4]);
        assert_eq!(e(2.0, 200.0), [true, false, false, false]);
        assert_eq!(e(498.0, 200.0), [false, false, true, false]);
        assert_eq!(e(250.0, 398.0), [false, false, false, true]);
        assert_eq!(e(496.0, 397.0), [false, false, true, true]);
        assert_eq!(e(488.0, 397.0), [false, false, true, true]);
        // The header is for carrying it, not for pulling.
        assert_eq!(e(250.0, 16.0), [false; 4]);
    }
}
