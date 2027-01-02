//! The small windows beside the big one: the quick bar and its answers, the mini window, a picture kept on top, and messages while you're in
//! another program.
//! Each has its own place to draw, its own buttons and its own views. While one of them is at work, those take the place of the app's own
//! (see [`App::in_pane`]),
//! so every view, field and card that works in the big window works in a small one too.
use crate::{app::*, base::*, gfx::*, pics::*, small::Pointer, sounds::Sound, ui::*};
use std::{mem::swap, rc::Rc};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    Quick,
    /// What Google's AI says to a question from the quick bar.
    Answer,
    Mini,
    /// A picture that stays on top of other programs.
    Keep,
    Say,
    /// The whole screen as it was, to take a colour from it.
    Pick,
    /// Something you took out of the app (see `float.rs`).
    Float(u8),
}
impl Which {
    pub const ALL: [Which; 16] = {
        use Which::*;
        [
            Quick,
            Answer,
            Mini,
            Keep,
            Say,
            Pick,
            Float(0),
            Float(1),
            Float(2),
            Float(3),
            Float(4),
            Float(5),
            Float(6),
            Float(7),
            Float(8),
            Float(9),
        ]
    };
    /// You can take it somewhere else.
    pub fn moves(self) -> bool {
        matches!(self, Which::Mini | Which::Keep | Which::Answer | Which::Float(_))
    }
    /// A click on it brings it to the front, so you can type in it.
    pub fn takes_focus(self) -> bool {
        self.has_keys() || matches!(self, Which::Float(_))
    }
    /// It gets the keys while it's open.
    pub fn has_keys(self) -> bool {
        matches!(self, Which::Quick | Which::Pick)
    }
    pub fn called(name: &str) -> Option<Which> {
        Which::ALL.into_iter().find(|w| format!("{w:?}").replace(['(', ')'], "").eq_ignore_ascii_case(name))
    }
}

pub struct Pane {
    pub which: Which,
    /// Its window, once it has one.
    pub window: isize,
    /// Where it is on the screen, in pixels: left, top, width, height.
    pub at: [i32; 4],
    /// `at` was changed, and the window hasn't followed yet.
    pub moved: bool,
    /// The point of it that stays where it is when it gets larger, from 0 to 1.
    pub anchor: (f32, f32),
    /// Not to be seen for now.
    pub hidden: bool,
    /// Clicks go through it to what lies below.
    pub through: bool,
    /// When its next picture is due.
    pub due: f64,
    since: f64,
    /// Since when it's fading away.
    pub going: Option<f64>,
    /// What lies behind it on the screen, for frosted glass. Only the quick bar looks, for one moment when it opens.
    behind: Option<Rc<Pic>>,
    g: Gfx,
    ui: Ui,
    pub views: Vec<Layer>,
    leaving: Vec<Leaving>,
    drawn: Vec<u64>,
    u: f32,
    pub dpi: f32,
    pull: Option<Pull>,
    key_at: Option<(f32, f32)>,
    down_at: (f32, f32),
    no_mouse: bool,
    text_under: bool,
    text_at: Vec<R>,
    thumb: Option<R>,
    /// What floats in it, for a floating window.
    pub float: Option<crate::float::Float>,
    /// It wants to be above the other floating windows.
    pub raise: bool,
    /// It's above every program right now.
    pub lifted: bool,
    /// The edges the mouse is over, where you can pull it.
    pub edge: [bool; 4],
    /// See [`Wish::high`].
    pub high: Option<i32>,
    /// How high its window is trimmed to right now (0: not at all).
    pub trimmed: i32,
}
impl Pane {
    /// A page of the app moves in, in place of what was there.
    pub fn put(&mut self, l: Layer) {
        self.views = vec![l];
        self.due = 0.0;
    }
    /// The place it takes: of one that's trimmed, only what you see counts.
    pub fn taken(&self) -> [i32; 4] {
        [self.at[0], self.at[1], self.at[2], self.high.map_or(self.at[3], |h| h.min(self.at[3]))]
    }
    /// Its pages move out again.
    pub fn take_views(&mut self) -> Vec<Layer> {
        std::mem::take(&mut self.views).into_iter().filter(|l| !l.closing).collect()
    }
    /// Its windows' ground is all there is: a web page can lie on it.
    pub fn solid(&self) -> bool {
        self.float.as_ref().is_some_and(|f| !matches!(f.what, crate::float::Holds::Music))
    }
    /// Draws into this window from now on.
    pub fn enter(&mut self, window: windows::Win32::Foundation::HWND) -> windows::core::Result<()> {
        self.window = window.0 as isize;
        if self.solid() {
            self.g.on_window(window, self.at[2] as u32, self.at[3] as u32)
        } else {
            self.g.on_air(window, self.at[2] as u32, self.at[3] as u32)
        }
    }
    /// The window has another size now.
    pub fn fit(&mut self) -> windows::core::Result<()> {
        self.g.resize(self.at[2] as u32, self.at[3] as u32)
    }
    /// Puts the picture on the screen.
    pub fn show(&self) -> windows::core::Result<()> {
        self.g.show()
    }
    pub fn ready(&self) -> windows::Win32::Foundation::HANDLE {
        self.g.ready
    }
    /// Whether you can take it at a place to put it somewhere else. Some parts of it are for pulling themselves.
    pub fn can_carry(&self, x: f32, y: f32) -> bool {
        // A floating window is carried by its header, its content is for using.
        if self.solid() {
            return y < crate::float::BAR * self.dpi;
        }
        self.ui.under(x, y).is_none_or(|s| s.id != id("keep grip"))
    }
    /// The room around what you see of it, for its shadow.
    pub fn margin(&self) -> f32 {
        match &self.float {
            Some(f) if matches!(f.what, crate::float::Holds::Music) => crate::float::ROOM * self.dpi,
            Some(_) => 0.0,
            None => crate::mini::EDGE * self.dpi,
        }
    }
    /// The edges at a place where you can pull it larger or smaller. None of them for one you can't.
    pub fn edges_at(&self, x: f32, y: f32) -> [bool; 4] {
        if !self.solid() || self.ui.under(x, y).is_some() {
            return [false; 4];
        }
        crate::float::edges(x, y, self.at[2] as f32, self.at[3] as f32, self.dpi)
    }
    /// You don't press what you took hold of after all: you're putting the window somewhere else.
    pub fn let_go(&mut self) {
        self.ui.held = 0;
    }
    /// Whether there's something to press at a place.
    pub fn on_button(&self, x: f32, y: f32) -> bool {
        self.ui.under(x, y).is_some()
    }
    /// What the pointer should look like: over a button, over text, or neither.
    pub fn pointer(&self) -> Pointer {
        let (x, y) = self.ui.mouse();
        if self.edge != [false; 4] {
            Pointer::Size(self.edge)
        } else if self.ui.under(x, y).is_some_and(|s| s.act.some()) {
            Pointer::Hand
        } else if self.text_under {
            Pointer::Text
        } else {
            Pointer::Arrow
        }
    }
    /// Its picture as it is now, over what's on the screen behind it. For tests.
    pub fn picture(&self, over: Option<Px>) -> Option<Px> {
        let mut px = self.g.pixels().ok()?;
        let (w, h) = (self.at[2] as u32, self.at[3] as u32);
        for (i, p) in px.chunks_exact_mut(4).enumerate() {
            let k = 255 - p[3] as u32;
            for c in 0..3 {
                let b = over.as_ref().and_then(|o| o.px.get(i * 4 + c)).map_or(60, |v| *v as u32);
                p[c] = (p[c] as u32 + b * k / 255).min(255) as u8;
            }
            p[3] = 255;
        }
        Some(Px { px, w, h })
    }
    /// For tests: how it's doing.
    pub fn about(&self) -> String {
        format!(
            "{:?} at {:?}, window {}, {} pictures shown, next in {:.2} s{}{}",
            self.which,
            self.at,
            if self.window == 0 { "none yet" } else { "there" },
            self.g.shown.get(),
            self.due,
            if self.going.is_some() { ", going" } else { "" },
            if self.hidden { ", hidden" } else { "" }
        )
    }
    /// How large everything is drawn on its screen.
    pub fn scale(&self) -> f32 {
        self.dpi
    }
    /// It's on a screen now that shows everything larger or smaller. Returns by how much.
    pub fn rescale(&mut self, dpi: f32) -> f32 {
        let k = dpi / self.dpi;
        if (k - 1.0).abs() < 0.01 {
            return 1.0;
        }
        (self.dpi, self.u) = (dpi, dpi * 0.8);
        for n in &mut self.at[2..] {
            *n = (*n as f32 * k).round() as i32;
        }
        (self.moved, self.due) = (true, 0.0);
        k
    }
    pub fn seen(&self) -> Vec<(String, R)> {
        self.g.seen.borrow().clone()
    }
}

/// What a small window wants while it's being drawn.
#[derive(Default)]
pub struct Wish {
    /// How large it has to be.
    pub size: Option<(f32, f32)>,
    /// How much of its height is really it: the rest of the window isn't there. For what grows while you look at it.
    pub high: Option<f32>,
    pub anchor: Option<(f32, f32)>,
    pub through: bool,
    /// Where it is, for those that have to know.
    pub place: [i32; 4],
}
/// Something you're told, wherever you are.
pub struct Message {
    pub icon: &'static str,
    pub title: String,
    pub about: String,
    pub buttons: Vec<(String, Act)>,
    pub act: Act,
    pub start: f64,
    pub secs: f64,
}

impl App {
    pub fn pane_at(&self, which: Which) -> Option<usize> {
        self.panes.iter().position(|p| p.which == which)
    }
    pub fn pane_open(&self, which: Which) -> bool {
        self.pane == Some(which) || self.panes.iter().any(|p| p.which == which && p.going.is_none())
    }
    /// Opens a small window at a place on the screen. see: it's made of frosted glass, so it needs what's behind it.
    pub fn open_pane(&mut self, which: Which, at: [i32; 4], dpi: f32, see: bool, view: Box<dyn View>) -> bool {
        if let Some(i) = self.pane_at(which) {
            self.panes.remove(i).g.off_air();
        }
        let mut g = match self.g.beside() {
            Ok(g) => g,
            Err(e) => {
                self.log.push(format!("a small window: {e}"));
                return false;
            }
        };
        g.log = self.g.log;
        if !self.framed
            && let Err(e) = g.off_screen(at[2] as u32, at[3] as u32)
        {
            self.log.push(format!("a small window: {e}"));
            return false;
        }
        let behind = if see { self.os.see(at, at[2] / 7, at[3] / 7).and_then(|p| at_once(&self.g, &p)) } else { None };
        let mut ui = Ui::default();
        (ui.keys, ui.calm, ui.pace, ui.every) = (which.has_keys(), self.ui.calm, self.ui.pace, 1.0 / 60.0);
        self.opened_views += 1;
        let views = vec![Layer { n: self.opened_views, view: Some(view), back: 0, opened: self.t, closing: false, quiet: true }];
        self.panes.push(Pane {
            which,
            window: 0,
            at,
            moved: false,
            anchor: (0.0, 0.0),
            hidden: false,
            through: false,
            due: 0.0,
            since: self.t,
            going: None,
            behind,
            g,
            ui,
            views,
            leaving: vec![],
            drawn: vec![],
            u: dpi * 0.8,
            dpi,
            pull: None,
            key_at: None,
            down_at: (0.0, 0.0),
            no_mouse: true,
            text_under: false,
            text_at: vec![],
            thumb: None,
            float: None,
            raise: false,
            lifted: false,
            edge: [false; 4],
            high: None,
            trimmed: 0,
        });
        true
    }
    /// Lets a small window fade away.
    pub fn close_pane(&mut self, which: Which) {
        let t = self.t;
        if self.pane == Some(which) {
            return self.close(true);
        }
        if let Some(i) = self.pane_at(which)
            && self.panes[i].going.is_none()
        {
            (self.panes[i].going, self.panes[i].due) = (Some(t), 0.0);
        }
    }
    /// Something changed that the small windows may show.
    pub fn panes_stale(&mut self) {
        for p in &mut self.panes {
            p.due = 0.0;
        }
    }
    /// The small windows take the same fonts.
    pub fn fonts_in_panes(&mut self, fonts: &[String; 3], cuts: [Cut; 3]) {
        for p in &mut self.panes {
            if p.g.set_fonts(fonts, cuts) {
                p.due = 0.0;
            }
        }
    }
    /// The app's own things and those of a small window change places.
    fn trade(&mut self, p: &mut Pane) {
        swap(&mut self.g, &mut p.g);
        swap(&mut self.ui, &mut p.ui);
        swap(&mut self.views, &mut p.views);
        swap(&mut self.leaving, &mut p.leaving);
        swap(&mut self.drawn, &mut p.drawn);
        swap(&mut self.u, &mut p.u);
        swap(&mut self.dpi, &mut p.dpi);
        swap(&mut self.pull, &mut p.pull);
        swap(&mut self.key_at, &mut p.key_at);
        swap(&mut self.down_at, &mut p.down_at);
        swap(&mut self.no_mouse, &mut p.no_mouse);
        swap(&mut self.text_under, &mut p.text_under);
        swap(&mut self.text_at, &mut p.text_at);
        swap(&mut self.thumb, &mut p.thumb);
    }
    /// Does something as if this small window were the whole app.
    pub fn in_pane<T>(&mut self, which: Which, f: impl FnOnce(&mut App) -> T) -> Option<T> {
        let i = self.pane_at(which).filter(|_| self.pane.is_none())?;
        let mut p = self.panes.remove(i);
        self.trade(&mut p);
        self.pane = Some(which);
        let out = f(self);
        self.pane = None;
        self.trade(&mut p);
        self.panes.insert(i.min(self.panes.len()), p);
        Some(out)
    }
    /// You did something in a small window. What was pressed there is done by the app itself, once the window has let go.
    pub fn pane_event(&mut self, which: Which, e: Event) {
        let Some(i) = self.pane_at(which) else { return };
        if self.panes[i].going.is_some() || self.panes[i].views.is_empty() {
            return;
        }
        self.panes[i].due = 0.0;
        let before = self.opened_views;
        self.in_pane(which, |a| a.event(e));
        self.do_later(which);
        if matches!(which, Which::Float(_)) {
            if let Some(n) = self.float_press.take() {
                self.float_button(which, n);
            }
            self.float_settled(which, before);
        }
    }
    fn do_later(&mut self, which: Which) {
        let mut l = std::mem::take(&mut self.later);
        if l.is_empty() {
            return;
        }
        if matches!(which, Which::Float(_)) {
            // What a floating page of the app does with itself it does in there. What opens something opens in the app.
            let own: Vec<(Act, bool)> = l.extract_if(.., |x| !x.1).collect();
            for (act, _) in own {
                self.run_in_float(which, act);
            }
            for (act, _) in l {
                self.run(act, 0);
            }
            self.audio.flush(self.t);
            self.panes_stale();
            self.ui.moving = true;
            return;
        }
        let quick = which == Which::Quick;
        let mut said = vec![];
        for (act, big) in l {
            let top = |a: &App| a.views.iter().map(|l| l.n).max();
            let (was, n) = (top(self), self.toasts.said.len());
            self.run(act, 0);
            if big || top(self) > was {
                self.show_main();
            } else if quick {
                while self.toasts.said.len() > n + said.len()
                    && let Some(x) = self.toasts.take_back()
                {
                    said.push(x);
                }
            }
        }
        self.audio.flush(self.t);
        self.panes_stale();
        self.ui.moving = true;
        if quick {
            let said = said.pop();
            self.in_pane(which, |a| match said {
                Some(x) => {
                    a.with_view::<crate::ask::bar::Bar, _>(|b, a| b.tell(a, x));
                }
                None => a.close(true),
            });
        }
    }
    /// A button in a floating page of the app. A page it opens belongs in the app itself, a pop-up stays where it is.
    fn run_in_float(&mut self, which: Which, act: Act) {
        let before = self.opened_views;
        let moved = self.in_pane(which, |a| {
            if let Act::Run(f) = act {
                f(a);
            }
            a.settle();
            let new = |l: &Layer| l.n > before && !l.closing && l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page);
            a.views.extract_if(.., |l| new(l)).collect::<Vec<_>>()
        });
        let moved = moved.unwrap_or_default();
        if !moved.is_empty() {
            self.views.extend(moved);
            self.show_main();
        }
    }
    /// Draws the next picture of a small window. Returns how long it can stay.
    pub fn pane_frame(&mut self, which: Which, t: f64) -> f64 {
        let Some(i) = self.pane_at(which) else { return f64::MAX };
        (self.t, self.now) = (self.t.max(t), now());
        let (t, calm, pace) = (self.t, self.ui.calm, self.ui.pace);
        let (since, going, behind) = (self.panes[i].since, self.panes[i].going, self.panes[i].behind.clone());
        let out = going.map_or(0.0, |g| if calm { 1.0 } else { ((t - g) / 0.11).within(0.0, 1.0) as f32 });
        if out >= 1.0 {
            self.panes.remove(i).g.off_air();
            if which == Which::Answer {
                self.web.stop_behind();
            }
            return f64::MAX;
        }
        self.wish = Wish { place: self.panes[i].at, ..Default::default() };
        // A floating window has a header, and what it holds lies below it.
        let float = self.panes[i].float.clone();
        let next = self.in_pane(which, |a| {
            (a.ui.calm, a.ui.pace) = (calm, pace);
            a.settle();
            a.leaving.clear();
            a.u = a.dpi * 0.8;
            a.g.normal = 15.0 * a.dpi;
            a.pics.collect_beside(&a.g);
            a.ui.top = a.views.len() as u32;
            a.ui.begin(t);
            a.text_under = false;
            a.text_at.clear();
            a.g.begin_clear(&Scene {
                b: behind,
                fade: 1.0,
                a_move: [0.0, 0.0, 1.0, 1.0],
                b_move: [0.0, 0.0, 1.0, 1.0],
                blur: 1.0,
                ..Default::default()
            });
            let k = glide(a.ui.since(since, 0.0, 0.16)) * (1.0 - smooth(out));
            a.ui.off = going.is_some();
            a.g.save();
            a.g.fade(k);
            a.drawn = a.views.iter().map(|l| l.n).collect();
            let framed = float.as_ref().filter(|f| !matches!(f.what, crate::float::Holds::Music));
            let whole = (a.g.w, a.g.h);
            if framed.is_some() {
                let c = crate::float::content(whole.0, whole.1, a.dpi);
                a.g.fill(r(0.0, 0.0, whole.0, whole.1), rgba(9, 12, 19, 1.0));
                a.g.save();
                a.g.clip(c);
                a.g.shift(c.x, c.y);
                (a.g.w, a.g.h) = (c.w, c.h);
            }
            for i in 0..a.views.len() {
                (a.ui.layer, a.ui.row) = (i as u32 + 1, 0);
                a.with(i, |v, a| v.draw(a));
            }
            if let Some(f) = framed {
                (a.g.w, a.g.h) = whole;
                a.g.unclip();
                a.g.restore();
                (a.ui.layer, a.ui.row) = (a.views.len() as u32, 0);
                crate::float::chrome(a, f);
            }
            a.g.restore();
            a.ui.off = false;
            if let Err(e) = a.g.end() {
                a.log.push(format!("drawing a small window: {e}"));
            }
            a.ui.end();
            if a.ui.moving || going.is_some() { 0.0 } else { (a.ui.wake - t).max(0.0) }
        });
        let Some(i) = self.pane_at(which) else { return f64::MAX };
        let p = &mut self.panes[i];
        if p.views.iter().all(|l| l.closing) && p.going.is_none() {
            p.going = Some(t);
            return 0.0;
        }
        // It's as large as what's in it.
        let wish = std::mem::take(&mut self.wish);
        p.through = wish.through;
        p.high = wish.high.map(|h| h.ceil() as i32);
        if let Some(a) = wish.anchor {
            p.anchor = a;
        }
        if let Some((w, h)) = wish.size.map(|s| (s.0.ceil() as i32, s.1.ceil() as i32))
            && (w, h) != (p.at[2], p.at[3])
        {
            p.at[0] += ((p.at[2] - w) as f32 * p.anchor.0).round() as i32;
            p.at[1] += ((p.at[3] - h) as f32 * p.anchor.1).round() as i32;
            (p.at[2], p.at[3]) = (w, h);
            p.moved = true;
            if !self.framed {
                let _ = p.fit();
            }
            return 0.0;
        }
        next.unwrap_or(f64::MAX)
    }
    /// Draws every small window whose turn it is, for tests without real ones. Returns when the next one is due.
    pub fn panes_drawn(&mut self, t: f64) -> f64 {
        for w in Which::ALL {
            if self.pane_at(w).is_some_and(|i| t >= self.panes[i].due && !self.panes[i].hidden) {
                let next = self.pane_frame(w, t);
                if let Some(i) = self.pane_at(w) {
                    self.panes[i].due = if next <= 0.0 { 0.0 } else { t + next };
                }
            }
        }
        self.panes.iter().filter(|p| !p.hidden).map(|p| p.due).fold(f64::MAX, f64::min)
    }
    /// Brings the big window to the front, wherever it is.
    pub fn show_main(&mut self) {
        if !self.asks.contains(&"front") {
            self.asks.push("front");
        }
    }

    /* ---------- Messages ---------- */

    /// Tells you something at the edge of the screen, also while you're in another program.
    pub fn say_out(&mut self, icon: &'static str, title: &str, about: &str, buttons: Vec<(String, Act)>, act: Act, secs: f64) {
        self.toasts.said.push(if about.is_empty() { title.into() } else { format!("{title}: {about}") });
        let m = Message { icon, title: title.into(), about: about.into(), buttons, act, start: self.t, secs };
        if self.pane_open(Which::Say) {
            let mut m = Some(m);
            self.in_pane(Which::Say, |a| a.with_view::<Says, _>(|s, _| s.list.extend(m.take())));
            self.panes_stale();
            if m.is_some() {
                self.toasts.with(icon, format!("{title} {about}"), Act::None);
            }
            return;
        }
        let s = self.os.screen();
        let d = s.dpi;
        let (w, h) = ((WIDE + 2.0 * EDGE) * d, 170.0 * d);
        let at = [s.free[0] + s.free[2] - w as i32 - (4.0 * d) as i32, s.free[1] + (4.0 * d) as i32, w as i32, h as i32];
        if !self.open_pane(Which::Say, at, d, false, Box::new(Says { list: vec![m] })) {
            self.toasts.with(icon, format!("{title} {about}"), Act::None);
        }
    }
}

const WIDE: f32 = 372.0;
/// Room around a card for its shadow.
const EDGE: f32 = 22.0;

/// The messages that are there now, one below the other.
pub struct Says {
    list: Vec<Message>,
}
impl View for Says {
    fn name(&self) -> &'static str {
        "says"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn draw(&mut self, a: &mut App) {
        let (t, d) = (a.t, a.dpi);
        let over = a.ui.mouse_in;
        self.list.retain(|m| t - m.start < m.secs + 0.3);
        if self.list.is_empty() {
            return a.close(true);
        }
        let mut y = EDGE * d;
        for (i, m) in self.list.iter_mut().enumerate() {
            if over && t - m.start > m.secs - 2.0 {
                // It doesn't go away under your mouse.
                m.start = t - m.secs + 2.0;
            }
            let come = glide(((t - m.start) / 0.4).within(0.0, 1.0) as f32);
            let go = ((t - m.start - m.secs) / 0.25).within(0.0, 1.0) as f32;
            if come < 1.0 || go > 0.0 {
                a.ui.moving = true;
            } else {
                a.ui.wake_at(m.start + m.secs);
            }
            let (x, w, pad) = (EDGE * d, WIDE * d, 16.0 * d);
            let round = 40.0 * d;
            let tw = w - pad * 2.0 - round - 14.0 * d - 22.0 * d;
            let title = a.g.words(&m.title, font(15.5 * d).weight(650).lines(2).height(1.3), tw);
            let about = (!m.about.is_empty()).then(|| a.g.words(&m.about, font(13.5 * d).lines(3).height(1.35), tw));
            let text = title.h + about.as_ref().map_or(0.0, |w| w.h + 2.0 * d);
            let rows = if m.buttons.is_empty() { 0.0 } else { 34.0 * d + 12.0 * d };
            let h = pad * 2.0 + text.max(round) + rows;
            let b = r(x, y, w, h).moved(30.0 * d * (1.0 - come), 0.0);
            a.g.save();
            a.g.fade(come * (1.0 - go));
            a.g.shadow(b.moved(0.0, 6.0 * d), 18.0 * d, 0.5);
            a.g.block(b, 20.0 * d, card_ground());
            a.g.frame(b.grow(-0.5 * d), 19.5 * d, d, white(0.14));
            let key = id(("message", i));
            a.ui.cover(&a.g, b);
            a.ui.row = i as u32 + 1;
            if m.act.some() {
                a.ui.put(&a.g, key, b, Act::Tell(i as u32 * 10 + 9)).mouse_only = true;
            }
            let cy = b.y + pad + text.max(round) / 2.0;
            a.g.dot(b.x + pad + round / 2.0, cy, round / 2.0, accent(1.0));
            let s = 21.0 * d;
            a.g.icon(m.icon, b.x + pad + (round - s) / 2.0, cy - s / 2.0, s, 2.2, on_accent());
            let tx = b.x + pad + round + 14.0 * d;
            let mut ty = cy - text / 2.0;
            a.g.say(&title, tx, ty, white(1.0));
            ty += title.h + 2.0 * d;
            if let Some(w) = &about {
                a.g.say(w, tx, ty, QUIET);
            }
            let x_key = id(("message away", i));
            let s = 14.0 * d;
            let at = r(b.right() - pad - s + 2.0 * d, b.y + 12.0 * d, s, s);
            a.ui.put(&a.g, x_key, at.grow(8.0 * d), Act::Tell(i as u32 * 10)).mouse_only = true;
            let k = a.ui.ease(x_key, if a.ui.hot(x_key) { 1.0 } else { 0.5 }, 0.12);
            a.g.icon("x", at.x, at.y, s, 2.2, white(k));
            let mut bx = tx;
            for (j, (label, _)) in m.buttons.iter().enumerate() {
                let key = id(("message button", i, j));
                let ty = font(13.5 * d).label().weight(600);
                let bw = a.g.wide(label, ty) + 28.0 * d;
                let at = r(bx, b.bottom() - pad - 32.0 * d, bw, 32.0 * d);
                a.ui.put(&a.g, key, at, Act::Tell(i as u32 * 10 + 1 + j as u32));
                let k = a.ui.ease(key, if a.ui.hot(key) { 0.26 } else { 0.14 }, 0.12);
                a.g.block(at, 16.0 * d, white(k));
                let l = a.g.words(label, ty.centre(), bw);
                a.g.say(&l, bx, at.cy() - l.h / 2.0, white(1.0));
                bx += bw + 8.0 * d;
            }
            a.g.restore();
            y += h + 10.0 * d;
        }
        a.wish.size = Some((a.g.w, y - 10.0 * d + EDGE * d));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let (i, j) = (n as usize / 10, n as usize % 10);
        if i >= self.list.len() {
            return;
        }
        let m = self.list.remove(i);
        let act = match j {
            0 => Act::None,
            9 => m.act,
            j => m.buttons.into_iter().nth(j - 1).map_or(Act::None, |b| b.1),
        };
        if act.some() {
            a.sound(Sound::Choose);
            a.later.push((act, false));
        }
        if self.list.is_empty() {
            a.close(true);
        }
    }
}
/// The dark ground of the small cards that stand on any picture.
pub fn card_ground() -> Colour {
    [0.066, 0.075, 0.096, 0.965]
}
