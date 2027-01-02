//! The page of one board: looking around, choosing, moving, writing, connecting and showing.
use super::{draw::*, *};
use crate::base::Within;
use crate::field::*;
use crate::typing::{Done, Writes};

pub(super) fn canvas() -> u64 {
    id("the board")
}
const ENTER: u32 = 1;
const MORE: u32 = 2;
const SHOW: u32 = 3;
const TOOL: u32 = 20;
const PAPER: u32 = 40;

/// The bar at the side: its icon, what it does, and its key.
const TOOLS: [(&str, &str, &str); 10] = [
    ("type", "Write a card", "N"),
    ("image-plus", "Add pictures", ""),
    ("file-text", "Add notes", ""),
    ("globe", "Add a link", ""),
    ("frame", "Frame", "G"),
    ("palette", "Colours of the pictures", ""),
    ("layout-grid", "Tidy up", "T"),
    ("maximize", "See everything", "F"),
    ("undo-2", "Undo", "Ctrl Z"),
    ("redo-2", "Redo", "Ctrl Y"),
];

/// What the mouse is busy with.
#[derive(Default)]
pub(super) enum Doing {
    #[default]
    Nothing,
    Look {
        from: (f32, f32),
        cam: [f32; 3],
    },
    Move {
        from: (f32, f32),
        was: Vec<(usize, R)>,
    },
    /// A corner, counted clockwise from the top left one.
    Size {
        i: usize,
        corner: usize,
        was: R,
    },
    Around {
        from: (f32, f32),
    },
    Line {
        from: usize,
        side: Side,
    },
    Write,
}
/// One stop when a board is shown to somebody.
pub(super) struct Stop {
    pub space: R,
    pub ids: Vec<String>,
}

pub struct BoardPage {
    pub path: String,
    pub board: Board,
    /// What's in the file, and when it has to be written again.
    pub(super) saved: String,
    pub(super) save_at: Option<f64>,
    pub(super) kept: bool,
    /// Where you look: the middle, and how close, as the logarithm of the zoom.
    pub(super) cam: [f32; 3],
    pub(super) to: [f32; 3],
    glide: [Glider; 3],
    /// A point of the board that stays under a point of the screen while it zooms.
    anchor: Option<((f32, f32), (f32, f32))>,
    begun: bool,
    pub(super) on: Vec<String>,
    pub(super) line: Option<String>,
    doing: Doing,
    moved: bool,
    /// The card you're writing in, and whether it's a new one.
    pub(super) typing: Option<(String, Field, bool)>,
    pub(super) undo: Vec<Board>,
    pub(super) redo: Vec<Board>,
    /// Where everything was, to let it glide to where it is now.
    pub(super) from: HashMap<String, R>,
    pub(super) from_t: f64,
    pub(super) show: Option<(Vec<Stop>, usize)>,
    /// It's moved with the keys.
    lifted: bool,
    /// It's being connected with the keys.
    pub(super) linking: Option<String>,
    clicked: (f64, f32, f32),
    guides: Vec<[f32; 4]>,
    speed: (f32, f32),
    last: (f64, f32, f32),
}

impl BoardPage {
    pub fn new(path: &str, saved: String, board: Board) -> BoardPage {
        BoardPage {
            path: path.into(),
            board,
            saved,
            save_at: None,
            kept: false,
            cam: [0.0; 3],
            to: [0.0; 3],
            glide: Default::default(),
            anchor: None,
            begun: false,
            on: vec![],
            line: None,
            doing: Doing::Nothing,
            moved: false,
            typing: None,
            undo: vec![],
            redo: vec![],
            from: HashMap::new(),
            from_t: -9.0,
            show: None,
            lifted: false,
            linking: None,
            clicked: (-9.0, 0.0, 0.0),
            guides: vec![],
            speed: (0.0, 0.0),
            last: (0.0, 0.0, 0.0),
        }
    }

    /* ---------- Looking around ---------- */

    /// The point of the screen where you look.
    fn eye(&self, a: &App) -> (f32, f32) {
        let top = if self.show.is_some() { 0.0 } else { a.top_y() + a.m(38.0, 56.0) };
        (a.g.w / 2.0, (a.g.h + top) / 2.0)
    }
    fn lens_at(&self, a: &App, cam: [f32; 3]) -> Lens {
        let s = cam[2].exp() * a.dpi;
        let (x, y) = self.eye(a);
        Lens { x: x - cam[0] * s, y: y - cam[1] * s, s }
    }
    pub(super) fn lens(&self, a: &App) -> Lens {
        self.lens_at(a, self.cam)
    }
    /// The part of the screen that nothing else covers.
    fn room(&self, a: &App) -> R {
        let u = a.u;
        if self.show.is_some() {
            return r(0.0, 0.0, a.g.w, a.g.h).grow(-a.m(46.0, 70.0));
        }
        let top = a.top_y() + a.m(34.0, 44.0) + a.m(38.0, 56.0) + 70.0 * u;
        let side = a.m(84.0, 110.0);
        r(side, top, a.g.w - side * 2.0, a.g.h - top - 76.0 * u)
    }
    /// Looks at a part of the board.
    pub(super) fn look_at(&mut self, a: &App, space: R, most: f32) {
        let room = self.room(a);
        let s = (room.w / space.w.max(1.0)).min(room.h / space.h.max(1.0)).min(most * a.dpi).max(0.02 * a.dpi);
        let (ex, ey) = self.eye(a);
        self.to = [space.cx() + (ex - room.cx()) / s, space.cy() + (ey - room.cy()) / s, (s / a.dpi).ln()];
        self.anchor = None;
    }
    pub(super) fn fit(&mut self, a: &App) {
        let space = self.board.space(None).unwrap_or(r(-300.0, -200.0, 600.0, 400.0));
        self.look_at(a, space.grow(20.0), 1.2);
    }
    /// Makes sure that all of something can be seen, from further away if it has to be.
    pub(super) fn show_all(&mut self, a: &mut App, space: R) {
        let (b, room) = (self.lens_at(a, self.to).on(space), self.room(a));
        if b.w > room.w || b.h > room.h {
            self.look_at(a, space, self.to[2].exp());
        } else {
            self.bring(a, space);
        }
    }
    /// Moves just far enough that something is in sight.
    pub(super) fn bring(&mut self, a: &App, space: R) {
        let lens = self.lens_at(a, self.to);
        let (b, room) = (lens.on(space), self.room(a));
        if b.w > room.w || b.h > room.h {
            if b.meets(&room) && b.w.min(b.h) > room.w.min(room.h) {
                return;
            }
            return self.look_at(a, space, self.to[2].exp());
        }
        let dx = (room.x - b.x).max(0.0) + (room.right() - b.right()).min(0.0);
        let dy = (room.y - b.y).max(0.0) + (room.bottom() - b.bottom()).min(0.0);
        if dx != 0.0 || dy != 0.0 {
            self.to[0] -= dx / lens.s;
            self.to[1] -= dy / lens.s;
            self.anchor = None;
        }
    }
    pub(super) fn zoom_by(&mut self, a: &mut App, by: f32, at: Option<(f32, f32)>) -> bool {
        let z = (self.to[2] + by).within(-3.0, 1.6);
        if z == self.to[2] {
            return false;
        }
        let at = at.unwrap_or(self.eye(a));
        self.anchor = Some((self.lens(a).back(at.0, at.1), at));
        self.to[2] = z;
        a.ui.moving = true;
        true
    }
    fn step_camera(&mut self, a: &mut App) {
        let held = matches!(self.doing, Doing::Look { .. });
        let secs = if held {
            0.05
        } else if self.show.is_some() {
            0.75
        } else if self.anchor.is_some() {
            0.2
        } else {
            0.42
        };
        self.glide[2].step(&mut self.cam[2], self.to[2], secs, &mut a.ui);
        if let Some(((bx, by), (mx, my))) = self.anchor {
            let s = self.cam[2].exp() * a.dpi;
            let (ex, ey) = self.eye(a);
            (self.cam[0], self.cam[1]) = (bx - (mx - ex) / s, by - (my - ey) / s);
            (self.to[0], self.to[1]) = (self.cam[0], self.cam[1]);
            self.glide[0].stand(self.cam[0]);
            self.glide[1].stand(self.cam[1]);
            if self.cam[2] == self.to[2] {
                self.anchor = None;
            }
        } else {
            self.glide[0].step(&mut self.cam[0], self.to[0], secs, &mut a.ui);
            self.glide[1].step(&mut self.cam[1], self.to[1], secs, &mut a.ui);
        }
    }

    /* ---------- What's where ---------- */

    /// Where everything is right now.
    fn places(&mut self, a: &mut App) -> Vec<R> {
        let t = a.ui.since(self.from_t, 0.0, 0.34);
        if t >= 1.0 {
            self.from.clear();
        }
        let k = glide(t);
        self.board.nodes.iter().map(|n| self.from.get(&n.id).map_or(n.at, |f| between(*f, n.at, k))).collect()
    }
    fn node_under(&self, x: f32, y: f32, s: f32) -> Option<usize> {
        let near = 7.0 / s;
        if let Some(i) = (0..self.board.nodes.len()).rev().find(|i| !self.board.nodes[*i].is_frame() && self.board.nodes[*i].at.has(x, y)) {
            return Some(i);
        }
        // Frames are taken by their edge or their name, the smallest one first.
        let mut l: Vec<usize> = (0..self.board.nodes.len()).filter(|i| self.board.nodes[*i].is_frame()).collect();
        l.sort_by(|a, b| {
            (self.board.nodes[*a].at.w * self.board.nodes[*a].at.h).total_cmp(&(self.board.nodes[*b].at.w * self.board.nodes[*b].at.h))
        });
        l.into_iter().find(|i| {
            let b = self.board.nodes[*i].at;
            let name = (13.0 / s).within(15.0, 90.0) * 1.8;
            (b.grow(near).has(x, y) && !b.grow(-near).has(x, y)) || r(b.x, b.y - name, b.w.min(400.0 / s), name).has(x, y)
        })
    }
    fn line_under(&self, x: f32, y: f32, s: f32) -> Option<usize> {
        let near = 9.0 / s;
        (0..self.board.edges.len()).rev().find(|e| {
            let e = &self.board.edges[*e];
            let (Some(i), Some(j)) = (self.board.find(&e.from.0), self.board.find(&e.to.0)) else { return false };
            let (p, _) = path_of(e, self.board.nodes[i].at, self.board.nodes[j].at);
            (0..=24).any(|k| {
                let (px, py) = on_curve(p, k as f32 / 24.0);
                (px - x).hypot(py - y) < near.max((p[0].0 - p[3].0).hypot(p[0].1 - p[3].1) / 50.0)
            })
        })
    }
    /// The one card that's chosen.
    pub(super) fn one(&self) -> Option<usize> {
        match self.on.as_slice() {
            [id] => self.board.find(id),
            _ => None,
        }
    }
    /// The dots at its sides, to pull lines from.
    fn dots_of(b: R, a: &App) -> [(Side, f32, f32); 4] {
        let d = 17.0 * a.u;
        SIDES.map(|s| {
            let ((x, y), (dx, dy)) = (s.of(b), s.way());
            (s, x + dx * d, y + dy * d)
        })
    }
    fn corners_of(b: R) -> [(f32, f32); 4] {
        [(b.x, b.y), (b.right(), b.y), (b.right(), b.bottom()), (b.x, b.bottom())]
    }
    /// The card that shows its dots: the one under the mouse, or the chosen one.
    fn dotted(&self, a: &App, lens: Lens) -> Option<usize> {
        if a.ui.keys || !a.ui.mouse_in || self.typing.is_some() || !matches!(self.doing, Doing::Nothing | Doing::Line { .. }) {
            return None;
        }
        let (x, y) = a.ui.mouse();
        let close = |i: usize| lens.on(self.board.nodes[i].at).grow(30.0 * a.u).has(x, y);
        if let Some(i) = self.one().filter(|i| close(*i)) {
            return Some(i);
        }
        let (bx, by) = lens.back(x, y);
        self.node_under(bx, by, lens.s).filter(|i| !self.board.nodes[*i].is_frame())
    }

    /* ---------- Changing ---------- */

    /// Remembers how it is, so it can be put back.
    pub(super) fn mark(&mut self) {
        self.undo.push(self.board.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    /// It has changed, so it's saved in a moment.
    pub(super) fn touch(&mut self, a: &mut App) {
        self.save_at = Some(a.t + 0.9);
        a.ui.moving = true;
    }
    /// From here everything glides to where it's put next.
    pub(super) fn glide_from(&mut self, a: &App) {
        self.from = self.board.nodes.iter().map(|n| (n.id.clone(), n.at)).collect();
        self.from_t = a.t;
    }
    /// What the mouse held may be gone now, so it lets go.
    fn let_go(&mut self) {
        self.doing = Doing::Nothing;
        self.guides.clear();
        self.linking = None;
        self.lifted = false;
    }
    pub(super) fn step_back(&mut self, a: &mut App, back: bool) {
        self.stop_typing(a);
        let from = if back { self.undo.pop() } else { self.redo.pop() };
        let Some(b) = from else { return a.sound(Sound::End) };
        self.glide_from(a);
        let was = std::mem::replace(&mut self.board, b);
        if back {
            self.redo.push(was)
        } else {
            self.undo.push(was)
        }
        self.on.retain(|i| self.board.find(i).is_some());
        self.line = None;
        self.let_go();
        a.sound(if back { Sound::Back } else { Sound::Choose });
        self.touch(a);
    }
    pub(super) fn save(&mut self, a: &mut App) {
        self.save_at = None;
        let text = self.board.write();
        if text == self.saved {
            return;
        }
        let keep = !std::mem::replace(&mut self.kept, true);
        let done = match a.v.write(&self.path, &self.saved, &text, keep) {
            Ok(true) => Ok(()),
            // Somebody else wrote in it meanwhile: this one counts, the other one is put aside.
            Ok(false) => {
                a.v.edit(&self.path, |_| Some(text.clone()))
                    .map(|_| a.toasts.plain("This board was changed in another program too. That version was put aside."))
            }
            Err(e) => Err(e),
        };
        match done {
            Ok(()) => self.saved = text,
            Err(e) => {
                a.toasts.problem(format!("The board couldn't be saved: {e}. It's tried again."));
                self.save_at = Some(a.t + 6.0);
            }
        }
    }
    /// Begins to write in a card.
    pub(super) fn write_in(&mut self, a: &mut App, i: usize, new: bool) {
        let What::Text(t) = self.board.nodes[i].what.clone() else { return };
        if !new {
            self.mark();
        }
        let mut f = Field::new(&t, "Write something", true);
        f.blink = a.t;
        let dark = paper(&self.board.nodes[i].colour).is_some_and(|c| colours::contrast(c, [18, 19, 23]) > 4.0)
            && self.board.nodes[i].swatch().is_none();
        f.ink = dark.then_some([0.07, 0.075, 0.09, 1.0]);
        let id = self.board.nodes[i].id.clone();
        self.on = vec![id.clone()];
        self.line = None;
        self.lifted = false;
        self.typing = Some((id, f, new));
        let at = self.board.nodes[i].at;
        if self.to[2] < -0.5 {
            // Too far away to read what you write.
            self.look_at(a, at.grow(220.0), 1.0);
        } else {
            self.bring(a, at.grow(12.0));
        }
    }
    pub(super) fn stop_typing(&mut self, a: &mut App) {
        let Some((id, f, new)) = self.typing.take() else { return };
        let Some(i) = self.board.find(&id) else { return };
        if f.text.trim().is_empty() {
            self.board.remove(&[id]);
            self.on.clear();
            if new {
                // As if nothing had happened.
                if let Some(b) = self.undo.pop() {
                    self.board = b;
                }
            }
        } else if self.undo.last().is_some_and(|b| b.find(&id).is_some_and(|j| b.nodes[j] == self.board.nodes[i])) {
            self.undo.pop();
        }
        self.touch(a);
    }
    fn typed(&mut self, a: &mut App) {
        let Some((id, f, _)) = &self.typing else { return };
        let Some(i) = self.board.find(id) else { return };
        let text = f.text.clone();
        let n = &mut self.board.nodes[i];
        // A card is as high as its text, unless somebody made it higher.
        let was = match &n.what {
            What::Text(t) => a.card_height(t, n.at.w).max(writing_height(a, t, n.at.w)),
            _ => 0.0,
        };
        let need = a.card_height(&text, n.at.w).max(writing_height(a, &text, n.at.w));
        if n.at.h <= was + 1.0 || need > n.at.h {
            n.at.h = need;
        }
        n.what = What::Text(text);
        let at = n.at;
        self.bring(a, at.grow(12.0));
        self.touch(a);
    }
    /// A new card with its left edge or its middle here. You write in it at once.
    pub(super) fn new_card(&mut self, a: &mut App, (x, y): (f32, f32), colour: &str) -> usize {
        self.stop_typing(a);
        self.mark();
        let mut n = Node::new(What::Text(String::new()), r(x - 125.0, y - 26.0, 250.0, a.card_height("", 250.0)));
        n.colour = colour.into();
        self.board.nodes.push(n);
        let i = self.board.nodes.len() - 1;
        a.sound(Sound::Popup);
        self.write_in(a, i, true);
        i
    }
    /// A new card behind this one, with a line to it: the next thought.
    pub(super) fn next_card(&mut self, a: &mut App, i: usize, side: Side) {
        let n = &self.board.nodes[i];
        let (id, at, colour) = (n.id.clone(), n.at, n.colour.clone());
        let h = a.card_height("", 250.0);
        let (dx, dy) = side.way();
        let mut b = r(at.cx() + dx * (at.w / 2.0 + 215.0) - 125.0, at.cy() + dy * (at.h / 2.0 + 90.0 + h / 2.0) - h / 2.0, 250.0, h);
        // Below the ones that are there already.
        let (sx, sy) = if dx != 0.0 { (0.0, 1.0) } else { (1.0, 0.0) };
        while let Some(o) = self.board.nodes.iter().filter(|n| !n.is_frame()).map(|n| n.at).find(|o| o.grow(14.0).meets(&b)) {
            b = b.moved(sx * (o.right() + 20.0 - b.x).max(1.0), sy * (o.bottom() + 20.0 - b.y).max(1.0));
        }
        let new = self.new_card(a, (b.cx(), b.y + 26.0), &colour);
        let to = self.board.nodes[new].id.clone();
        let other = match side {
            Side::Top => Side::Bottom,
            Side::Right => Side::Left,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
        };
        self.board.edges.push(Edge::new((id, Some(side)), (to, Some(other))));
    }
    pub(super) fn connect(&mut self, a: &mut App, from: usize, side: Option<Side>, to: usize) {
        let (f, t) = (self.board.nodes[from].id.clone(), self.board.nodes[to].id.clone());
        if f == t || self.board.edges.iter().any(|e| e.from.0 == f && e.to.0 == t) {
            return a.sound(Sound::End);
        }
        self.mark();
        let e = Edge::new((f, side), (t, None));
        self.line = Some(e.id.clone());
        self.on.clear();
        self.board.edges.push(e);
        a.sound(Sound::Choose);
        self.touch(a);
    }
    pub(super) fn remove_chosen(&mut self, a: &mut App) {
        if let Some(l) = self.line.take() {
            self.mark();
            self.board.edges.retain(|e| e.id != l);
        } else if !self.on.is_empty() {
            self.mark();
            let on = std::mem::take(&mut self.on);
            self.board.remove(&on);
        } else {
            return a.sound(Sound::End);
        }
        a.sound(Sound::Close);
        self.let_go();
        self.touch(a);
    }
    /// What you do with the one you're on: write in it, look at it or open it.
    fn enter(&mut self, a: &mut App, i: usize) {
        match self.board.nodes[i].what.clone() {
            What::Text(_) => {
                a.sound(Sound::Select);
                self.write_in(a, i, false);
            }
            What::File(p, part) => {
                self.save(a);
                a.open_on_board(&p, &part, &self.board);
            }
            What::Link(u) => {
                self.save(a);
                a.open_address(&u);
            }
            What::Frame(_) => self.name_frame(a, i),
            What::Other => a.sound(Sound::End),
        }
    }

    /* ---------- With the keys ---------- */

    /// The nearest thing in one direction.
    fn near(&self, a: &App, dx: f32, dy: f32) -> Option<usize> {
        let from = match self.on.last().and_then(|i| self.board.find(i)) {
            Some(i) => self.board.nodes[i].at,
            None => r(self.lens(a).back(self.eye(a).0, self.eye(a).1).0, self.lens(a).back(self.eye(a).0, self.eye(a).1).1, 1.0, 1.0),
        };
        let mut best = (f32::MAX, None);
        for (i, n) in self.board.nodes.iter().enumerate() {
            if n.is_frame() || self.on.last() == Some(&n.id) {
                continue;
            }
            let (x, y) = (n.at.cx() - from.cx(), n.at.cy() - from.cy());
            let along = x * dx + y * dy;
            // How far it is to the side of where you go, without what they share.
            let (side, share) = if dx != 0.0 { (y.abs(), (n.at.h + from.h) / 2.0) } else { (x.abs(), (n.at.w + from.w) / 2.0) };
            let side = (side - share * 0.8).max(0.0) + side * 0.12;
            if along > 4.0 && side < along * 2.2 + 40.0 {
                let d = along + side * 2.4;
                if d < best.0 {
                    best = (d, Some(i));
                }
            }
        }
        best.1
    }
    pub(super) fn choose(&mut self, a: &mut App, i: usize) {
        self.on = vec![self.board.nodes[i].id.clone()];
        self.line = None;
        let at = self.board.nodes[i].at;
        self.bring(a, at.grow(16.0));
        a.sound(Sound::Move);
    }
    /// Everything that moves along with what's chosen: also what's inside chosen frames.
    fn movers(&self) -> Vec<usize> {
        let mut l: Vec<usize> = self.on.iter().filter_map(|i| self.board.find(i)).collect();
        for i in l.clone() {
            if self.board.nodes[i].is_frame() {
                l.extend(self.board.inside(i));
            }
        }
        l.sort();
        l.dedup();
        l
    }
    fn nudge(&mut self, a: &mut App, dx: f32, dy: f32, again: bool) {
        if !again {
            self.mark();
        }
        self.glide_from(a);
        for i in self.movers() {
            let at = &mut self.board.nodes[i].at;
            (at.x, at.y) = (at.x + dx, at.y + dy);
        }
        if let Some(space) = self.board.space(Some(&self.on)) {
            self.bring(a, space.grow(16.0));
        }
        a.sound(Sound::Move);
        self.touch(a);
    }

    /* ---------- With the mouse ---------- */

    /// Moves what's held, and lets it click into line with others.
    fn drag(&mut self, a: &App, from: (f32, f32), to: (f32, f32), was: &[(usize, R)]) {
        let lens = self.lens(a);
        let (mut dx, mut dy) = (to.0 - from.0, to.1 - from.1);
        self.guides.clear();
        let Some(now) = was.iter().map(|w| w.1).reduce(around).map(|b| b.moved(dx, dy)) else { return };
        if !a.ui.mods.0 {
            let near = 7.0 * a.dpi / lens.s;
            let view = r(0.0, 0.0, a.g.w, a.g.h);
            let (mut bx, mut by): (Option<(f32, f32, R)>, Option<(f32, f32, R)>) = (None, None);
            for (i, n) in self.board.nodes.iter().enumerate() {
                if was.iter().any(|w| w.0 == i) || !lens.on(n.at).meets(&view) {
                    continue;
                }
                let o = n.at;
                for m in [now.x, now.cx(), now.right()] {
                    for t in [o.x, o.cx(), o.right()] {
                        if (t - m).abs() < near && bx.is_none_or(|b| (t - m).abs() < b.0.abs()) {
                            bx = Some((t - m, t, o));
                        }
                    }
                }
                for m in [now.y, now.cy(), now.bottom()] {
                    for t in [o.y, o.cy(), o.bottom()] {
                        if (t - m).abs() < near && by.is_none_or(|b| (t - m).abs() < b.0.abs()) {
                            by = Some((t - m, t, o));
                        }
                    }
                }
            }
            dx += bx.map_or(0.0, |b| b.0);
            dy += by.map_or(0.0, |b| b.0);
            let now = now.moved(bx.map_or(0.0, |b| b.0), by.map_or(0.0, |b| b.0));
            if let Some((_, x, o)) = bx {
                self.guides.push([x, now.y.min(o.y), x, now.bottom().max(o.bottom())]);
            }
            if let Some((_, y, o)) = by {
                self.guides.push([now.x.min(o.x), y, now.right().max(o.right()), y]);
            }
        }
        for (i, b) in was {
            if let Some(n) = self.board.nodes.get_mut(*i) {
                n.at = b.moved(dx, dy);
            }
        }
    }
    fn resize(&mut self, a: &App, i: usize, corner: usize, was: R, to: (f32, f32)) {
        let picture = self.board.nodes[i].picture().is_some();
        // The corner on the other side stays where it is.
        let (fx, fy) = (if corner == 0 || corner == 3 { was.right() } else { was.x }, if corner < 2 { was.bottom() } else { was.y });
        let least = if picture { 40.0 } else { 90.0 };
        let (mut w, mut h) = ((to.0 - fx).abs().max(least), (to.1 - fy).abs().max(40.0));
        if picture != a.ui.mods.1 {
            let shape = was.w / was.h;
            if w / shape > h { h = w / shape } else { w = h * shape }
        }
        if let What::Text(t) = &self.board.nodes[i].what
            && self.board.nodes[i].swatch().is_none()
        {
            h = h.max(a.card_height(t, w));
        }
        self.board.nodes[i].at = r(if corner == 0 || corner == 3 { fx - w } else { fx }, if corner < 2 { fy - h } else { fy }, w, h);
    }

    /// The right button: what there is to do with what's under the mouse.
    fn menu(&mut self, a: &mut App) {
        if self.show.is_some() {
            return;
        }
        self.stop_typing(a);
        let lens = self.lens(a);
        let (x, y) = lens.back(a.ui.mouse().0, a.ui.mouse().1);
        if let Some(i) = self.node_under(x, y, lens.s) {
            let id_ = self.board.nodes[i].id.clone();
            if !self.on.contains(&id_) {
                self.on = vec![id_];
            }
            self.line = None;
            self.node_options(a);
        } else if let Some(e) = self.line_under(x, y, lens.s) {
            self.line = Some(self.board.edges[e].id.clone());
            self.on.clear();
            self.line_options(a);
        } else {
            self.board_options(a);
        }
    }

    /* ---------- Showing it to somebody ---------- */

    pub(super) fn begin_show(&mut self, a: &mut App) {
        self.stop_typing(a);
        let b = &self.board;
        // Frame by frame, or one after the other if there are none. In the order you'd read them in.
        let frames: Vec<usize> = (0..b.nodes.len()).filter(|i| b.nodes[*i].is_frame()).collect();
        let l = if frames.is_empty() { (0..b.nodes.len()).collect() } else { frames };
        let mut stops: Vec<(usize, Stop)> = tidy::in_order(b, &l)
            .into_iter()
            .map(|i| {
                let mut ids = vec![b.nodes[i].id.clone()];
                if b.nodes[i].is_frame() {
                    ids.extend(b.inside(i).into_iter().map(|j| b.nodes[j].id.clone()));
                }
                (i, Stop { space: b.nodes[i].at, ids })
            })
            .collect();
        if stops.is_empty() {
            return a.sound(Sound::End);
        }
        if stops.len() > 1 {
            // It begins and ends with everything.
            let all = b.space(None).unwrap();
            let ids: Vec<String> = b.nodes.iter().map(|n| n.id.clone()).collect();
            stops.insert(0, (0, Stop { space: all, ids: ids.clone() }));
            stops.push((0, Stop { space: all, ids }));
        }
        self.on.clear();
        self.line = None;
        self.show = Some((stops.into_iter().map(|s| s.1).collect(), 0));
        a.sound(Sound::Open);
        self.stop_at(a, 0);
    }
    fn stop_at(&mut self, a: &mut App, at: usize) {
        if let Some((l, now)) = &mut self.show {
            *now = at;
            let space = l[at].space;
            self.look_at(a, space, 3.0);
        }
    }
    fn next_stop(&mut self, a: &mut App, d: i32) {
        let Some((l, now)) = &self.show else { return };
        let to = *now as i32 + d;
        if to < 0 {
            return a.sound(Sound::End);
        }
        if to as usize >= l.len() {
            return self.end_show(a);
        }
        a.sound(Sound::Page);
        self.stop_at(a, to as usize);
    }
    fn end_show(&mut self, a: &mut App) {
        self.show = None;
        a.sound(Sound::Close);
        self.fit(a);
    }

    /// For tests.
    pub fn said(&self, a: &App) -> String {
        let b = &self.board;
        let kinds = |f: &dyn Fn(&Node) -> bool| b.nodes.iter().filter(|n| f(n)).count();
        let frames = kinds(&|n| n.is_frame());
        let pics = kinds(&|n| n.picture().is_some());
        let texts = kinds(&|n| matches!(n.what, What::Text(_)));
        let on: Vec<String> = self
            .on
            .iter()
            .filter_map(|i| b.find(i))
            .map(|i| match &b.nodes[i].what {
                What::Text(t) | What::Frame(t) | What::Link(t) => t.lines().next().unwrap_or("").to_string(),
                What::File(p, _) => stem(p).to_string(),
                What::Other => "?".into(),
            })
            .collect();
        format!(
            "{} things: {texts} texts, {pics} pictures, {frames} frames; {} lines; on [{}]; zoom {:.2}{}{}{}{}",
            b.nodes.len(),
            b.edges.len(),
            on.join(", "),
            self.to[2].exp(),
            if self.typing.is_some() { "; writing" } else { "" },
            self.show.as_ref().map_or(String::new(), |s| format!("; stop {} of {}", s.1 + 1, s.0.len())),
            if self.board.write() == self.saved { "; saved" } else { "" },
            if a.ui.focus == canvas() { "" } else { "; elsewhere" }
        )
    }

    /* ---------- What's drawn over it ---------- */

    fn draw_marks(&mut self, a: &mut App, lens: Lens, at: &[R]) {
        let (u, p) = (a.u, a.px());
        if let Some(l) = self.line.clone()
            && let Some(e) = self.board.edges.iter().find(|e| e.id == l).cloned()
            && let (Some(i), Some(j)) = (self.board.find(&e.from.0), self.board.find(&e.to.0))
        {
            a.g.save();
            a.g.lens(lens.x, lens.y, lens.s);
            a.board_line(&e, at[i], at[j], lens.s, 1.0, true);
            a.g.restore();
        }
        for i in self.on.iter().filter_map(|i| self.board.find(i)) {
            let b = lens.on(at[i]).grow(3.5 * u);
            let round = if self.board.nodes[i].is_frame() { 18.0 } else { 12.0 };
            let up = if self.lifted { 0.7 + 0.3 * (a.t as f32 * 5.0).sin() } else { 1.0 };
            if self.lifted {
                a.ui.moving = true;
            }
            a.g.frame(b, round * lens.s + 3.5 * u, 2.6 * p.max(u * 0.9), accent(up));
        }
        for g in &self.guides {
            let ((x0, y0), (x1, y1)) = ((lens.x + g[0] * lens.s, lens.y + g[1] * lens.s), (lens.x + g[2] * lens.s, lens.y + g[3] * lens.s));
            a.g.line(x0, y0, x1, y1, 1.5 * p, accent(0.9));
        }
        // The line you're pulling.
        if let Doing::Line { from, side } = self.doing {
            let (mx, my) = a.ui.mouse();
            let (bx, by) = lens.back(mx, my);
            let over = self.node_under(bx, by, lens.s).filter(|i| *i != from);
            let start = side.of(lens.on(at[from]));
            let (ex, ey, back) = match over {
                Some(i) => {
                    let b = lens.on(at[i]);
                    a.g.frame(b.grow(3.0 * u), 12.0 * lens.s, 2.4 * p, accent(0.8));
                    let s = Side::between(lens.on(at[from]), b).1;
                    let e = s.of(b);
                    (e.0, e.1, s.way())
                }
                None => (mx, my, (-side.way().0, -side.way().1)),
            };
            let d = ((ex - start.0).hypot(ey - start.1) * 0.46).within(10.0, 260.0);
            let w = side.way();
            a.g.curve(start, (start.0 + w.0 * d, start.1 + w.1 * d), (ex + back.0 * d, ey + back.1 * d), (ex, ey), 2.6 * p, accent(1.0));
            if over.is_none() {
                a.g.dot(ex, ey, 5.0 * u, accent(1.0));
            }
        }
        if let Doing::Around { from } = self.doing {
            let (x, y) = (lens.x + from.0 * lens.s, lens.y + from.1 * lens.s);
            let (mx, my) = a.ui.mouse();
            let b = r(x.min(mx), y.min(my), (x - mx).abs(), (y - my).abs());
            a.g.block(b, 6.0 * u, accent(0.12));
            a.g.frame(b, 6.0 * u, 1.5 * p, accent(0.8));
        }
        if a.ui.keys || self.typing.is_some() {
            return;
        }
        let mouse = a.ui.mouse();
        if let Some(i) = self.one().filter(|_| matches!(self.doing, Doing::Nothing | Doing::Size { .. })) {
            for (x, y) in Self::corners_of(lens.on(at[i]).grow(3.5 * u)) {
                let near = (x - mouse.0).hypot(y - mouse.1) < 13.0 * u;
                a.g.dot(x, y, if near { 7.5 } else { 5.5 } * u, white(1.0));
                a.g.ring(x, y, if near { 7.5 } else { 5.5 } * u, 1.5 * p, rgba(12, 16, 25, 0.8));
            }
        }
        if let Some(i) = self.dotted(a, lens).filter(|_| matches!(self.doing, Doing::Nothing)) {
            for (_, x, y) in Self::dots_of(lens.on(at[i]), a) {
                let near = (x - mouse.0).hypot(y - mouse.1) < 14.0 * u;
                a.g.dot(x, y, if near { 10.0 } else { 5.0 } * u, accent(if near { 1.0 } else { 0.75 }));
                if near {
                    a.g.icon("plus", x - 6.0 * u, y - 6.0 * u, 12.0 * u, 2.6, on_accent());
                }
            }
        }
    }
    /// The bar at the side, how close you are, and the colours above what's chosen. All for the mouse: the keys have the options.
    fn draw_bars(&mut self, a: &mut App, lens: Lens, at: &[R]) {
        let (u, h) = (a.u, a.g.h);
        let cell = a.m(38.0, 50.0).min((h - 200.0 * u) / TOOLS.len() as f32);
        let bar = r(a.m(16.0, 22.0), 0.0, cell + 10.0 * u, cell * TOOLS.len() as f32 + 10.0 * u);
        let bar = r(bar.x, ((h - bar.h) / 2.0 + 30.0 * u).max(110.0 * u), bar.w, bar.h);
        a.ui.row = 4;
        a.ui.put(&a.g, id("board bar"), bar, Act::None).mouse_only = true;
        a.g.shadow(bar, 20.0 * u, 0.4);
        a.g.glass(bar, 16.0 * u, PANEL, 0.22);
        let size = cell * 0.46;
        for (i, (icon, label, key)) in TOOLS.iter().enumerate() {
            let b = r(bar.x + 5.0 * u, bar.y + 5.0 * u + i as f32 * cell, cell, cell);
            let k = id(("board tool", i));
            a.ui.put(&a.g, k, b, Act::Tell(TOOL + i as u32)).mouse_only = true;
            let on = match i {
                8 => !self.undo.is_empty(),
                9 => !self.redo.is_empty(),
                _ => true,
            };
            let hot = a.ui.hot(k);
            if hot && on {
                a.g.block(b.grow(-2.0 * u), 10.0 * u, GLASS_HOT);
            }
            a.g.icon(
                icon,
                b.cx() - size / 2.0,
                b.cy() - size / 2.0,
                size,
                1.9,
                white(if !on {
                    0.28
                } else if hot {
                    1.0
                } else {
                    0.85
                }),
            );
            if hot {
                let t = font(a.m(12.5, 16.0)).bold();
                let (w, kw) = (a.g.wide(label, t), if key.is_empty() { 0.0 } else { a.g.wide(key, t) + 12.0 * u });
                let tip = r(bar.right() + 8.0 * u, b.cy() - 15.0 * u, w + kw + 24.0 * u, 30.0 * u);
                a.g.block(tip, 9.0 * u, rgba(14, 18, 28, 0.96));
                a.g.text(label, tip.x + 12.0 * u, tip.cy() - t.size * 0.66, t, w + 4.0, white(1.0));
                a.g.text(key, tip.x + w + 24.0 * u, tip.cy() - t.size * 0.66, t, kw + 4.0, white(0.55));
            }
        }
        // How close you are. A click goes back to the real size.
        let t = font(a.m(12.5, 16.0)).digits().bold();
        let said = format!("{} %", (self.cam[2].exp() * 100.0).round());
        let z = r(bar.x, h - 44.0 * u, a.g.wide(&said, t) + 26.0 * u, 28.0 * u);
        a.ui.put(&a.g, id("board zoom"), z, Act::Tell(TOOL + 50)).mouse_only = true;
        a.g.glass(z, 14.0 * u, if a.ui.hot(id("board zoom")) { GLASS_HOT } else { GLASS }, 0.15);
        a.g.text(&said, z.x + 13.0 * u, z.cy() - t.size * 0.66, t, z.w, white(0.9));
        // The colours.
        if a.ui.keys || self.on.is_empty() || !matches!(self.doing, Doing::Nothing) || self.typing.is_some() {
            return;
        }
        let Some(space) = self.on.iter().filter_map(|i| self.board.find(i)).map(|i| lens.on(at[i])).reduce(around) else { return };
        let (d, n) = (a.m(25.0, 32.0), 8);
        let b = r(0.0, 0.0, d * n as f32 + 14.0 * u, d + 14.0 * u);
        let top = a.top_y() + a.m(34.0, 44.0) + a.m(38.0, 56.0) + 40.0 * u;
        let y = if space.y - b.h - 34.0 * u > top { space.y - b.h - 34.0 * u } else { (space.bottom() + 34.0 * u).min(h - b.h - 60.0 * u) };
        let b =
            r((space.cx() - b.w / 2.0).within(bar.right() + 12.0 * u, (a.g.w - b.w - 12.0 * u).max(bar.right() + 12.0 * u)), y, b.w, b.h);
        a.ui.put(&a.g, id("board papers"), b, Act::None).mouse_only = true;
        a.g.shadow(b, 18.0 * u, 0.4);
        a.g.block(b, b.h / 2.0, rgba(20, 25, 38, 0.97));
        for i in 0..n {
            let c = r(b.x + 7.0 * u + i as f32 * d, b.y + 7.0 * u, d, d);
            let k = id(("board paper", i));
            a.ui.put(&a.g, k, c, Act::Tell(PAPER + i as u32)).mouse_only = true;
            let big = if a.ui.hot(k) { 0.42 } else { 0.35 };
            match i {
                0 => {
                    a.g.ring(c.cx(), c.cy(), d * big, 1.6 * a.px(), white(0.7));
                    a.g.line(c.cx() - d * 0.2, c.cy() + d * 0.2, c.cx() + d * 0.2, c.cy() - d * 0.2, 1.6 * a.px(), white(0.7));
                }
                7 => a.g.icon("ellipsis", c.cx() - d * 0.3, c.cy() - d * 0.3, d * 0.6, 2.2, white(if a.ui.hot(k) { 1.0 } else { 0.8 })),
                _ => a.g.dot(c.cx(), c.cy(), d * big, colours::paint_of(PAPERS[i - 1].1)),
            }
        }
    }
    fn draw_empty(&mut self, a: &mut App) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let t = font(a.m(24.0, 36.0)).bold().centre();
        let y = h * 0.42;
        a.g.text("An empty board", 0.0, y, t, w, white(1.0));
        a.g.text(
            "Double-click anywhere to write, or drop pictures, notes and links here. Tab in a card adds the next one.",
            w * 0.2,
            y + t.size * 1.5,
            font(a.m(15.0, 20.0)).centre().lines(3),
            w * 0.6,
            QUIET,
        );
        let l = [("Write a card", "type", TOOL), ("Add pictures", "image-plus", TOOL + 1), ("Add notes", "file-text", TOOL + 2)];
        let all: f32 = l.iter().map(|x| a.pill_width(x.0, true) + 14.0 * u).sum::<f32>() - 14.0 * u;
        let mut x = (w - all) / 2.0;
        a.ui.row = 5;
        for (i, (label, icon, n)) in l.into_iter().enumerate() {
            let b = a.pill(id(("empty board", i)), (x, y + t.size * 1.5 + a.m(54.0, 74.0)), label, Some(icon), 0.0, i == 0, Act::Tell(n));
            x = b.right() + 14.0 * u;
        }
    }
}
/// How high a card is while you write in it: then its marks are shown too.
fn writing_height(a: &App, text: &str, w: f32) -> f32 {
    a.g.words(if text.is_empty() { " " } else { text }, font(TEXT).height(1.45).lines(0), (w - PAD.0 * 2.0).max(20.0)).h + PAD.1 * 2.0
}

impl View for BoardPage {
    fn name(&self) -> &'static str {
        "board"
    }
    fn typing(&self) -> bool {
        self.typing.is_some()
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        let done = Done::Press(Press { ctrl: true, ..Press::of(Key::Enter) }, "Done".into());
        Some(Writes { links: true, line: Some(Press::of(Key::Enter)), done, ..Writes::prose(&mut self.typing.as_mut()?.1) })
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn look(&self, _a: &App) -> Look {
        Look { blur: 1.0, dim: if self.show.is_some() { 0.93 } else { 0.8 }, ..HOME_LOOK }
    }
    fn about(&self) -> Option<String> {
        None
    }
    fn leave(&mut self, a: &mut App) {
        self.stop_typing(a);
        self.save(a);
    }
    fn moved(&mut self, a: &mut App, old: &str, new: &str) {
        if self.path == old {
            self.path = new.into();
        }
        let mut hit = false;
        for n in &mut self.board.nodes {
            if let What::File(p, _) = &mut n.what
                && p == old
            {
                *p = new.into();
                hit = true;
            }
        }
        // The file already knows, so only what else is new here has to be saved.
        if hit && let Ok(t) = std::fs::read_to_string(a.v.full(&self.path)) {
            self.saved = t;
        }
    }
    fn changed(&mut self, a: &mut App) {
        // Somebody else changed it, and nothing here is waiting to be saved.
        if self.save_at.is_some() || self.typing.is_some() {
            return;
        }
        if let Ok(t) = std::fs::read_to_string(a.v.full(&self.path))
            && t != self.saved
            && let Some(b) = Board::read(&t)
        {
            self.glide_from(a);
            self.saved = t;
            self.board = b;
            self.on.retain(|i| self.board.find(i).is_some());
            self.let_go();
        }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if self.show.is_some() {
            return vec![];
        }
        if self.typing.is_some() {
            return vec![(Cap::Text("Tab"), "Next card"), (Cap::Back, "Done")];
        }
        if a.ui.focus != canvas() {
            return vec![(Cap::Open, "Choose"), (Cap::Back, "Back")];
        }
        if self.linking.is_some() {
            return vec![(Cap::Open, "Connect"), (Cap::Back, "Cancel")];
        }
        if self.lifted {
            return vec![(Cap::Open, "Put it down"), (Cap::Back, "Put it down")];
        }
        let mut l = match self.one().map(|i| &self.board.nodes[i].what) {
            Some(What::Text(_)) => vec![(Cap::Open, "Write"), (Cap::Tick, "Move"), (Cap::Options, "Options")],
            Some(What::Frame(_)) => vec![(Cap::Open, "Name"), (Cap::Tick, "Move"), (Cap::Options, "Options")],
            Some(_) => vec![(Cap::Open, "Open"), (Cap::Tick, "Move"), (Cap::Options, "Options")],
            None => vec![(Cap::Text("N"), "Write"), (Cap::Options, "Options")],
        };
        l.push((Cap::Back, if self.on.is_empty() && self.line.is_none() { "Back" } else { "Let go" }));
        l
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h) = (a.u, a.g.w, a.g.h);
        let whole = r(0.0, 0.0, w, h);
        if !std::mem::replace(&mut self.begun, true) {
            self.fit(a);
            self.cam = self.to;
            for i in 0..3 {
                self.glide[i].stand(self.cam[i]);
            }
            a.ui.want = Some(canvas());
        }
        match self.save_at {
            Some(t) if a.t >= t => self.save(a),
            Some(t) => a.ui.wake_at(t),
            None => {}
        }
        self.step_camera(a);
        let lens = self.lens(a);
        a.ui.row = 3;
        a.ui.fallback = canvas();
        a.ui.put(&a.g, canvas(), whole, Act::Tell(ENTER)).alt = act(|a| {
            a.with_view::<BoardPage, _>(|v, a| v.menu(a));
        });
        if self.show.is_none() {
            let mut step = 40.0 * lens.s;
            while step < 30.0 * a.dpi {
                step *= 2.0;
            }
            while step > 90.0 * a.dpi {
                step /= 2.0;
            }
            a.g.dots(whole, (lens.x, lens.y), step, 0.17);
        }
        let at = self.places(a);
        let bright = self.show.as_ref().map(|(l, i)| l[*i].ids.clone());
        let writing = self.typing.as_ref().map(|t| t.0.clone());
        let there = a.draw_board(
            &self.board,
            lens,
            &Dress { view: whole, at: &at, bright: bright.as_deref(), writing: writing.as_deref(), fine: false },
        );
        if !there {
            a.ui.wake_at(a.t + 0.1);
        }
        if let Some((l, i)) = &self.show {
            let (n, i) = (l.len(), *i);
            for k in 0..n {
                let on = a.ui.ease(id(("stop", k)), (k == i) as u8 as f32, 0.3);
                a.g.dot(w / 2.0 + (k as f32 - (n - 1) as f32 / 2.0) * 18.0 * u, h - 26.0 * u, (3.0 + 1.6 * on) * u, white(0.3 + 0.65 * on));
            }
            a.ui.off = false;
            return;
        }
        self.draw_marks(a, lens, &at);
        if let Some((id_, f, _)) = &mut self.typing
            && let Some(i) = self.board.find(id_)
        {
            let b = at[i];
            a.g.save();
            a.g.lens(lens.x, lens.y, lens.s);
            a.draw_field(f, r(b.x + PAD.0, b.y + PAD.1, b.w - PAD.0 * 2.0, b.h - PAD.1 * 2.0 + 4.0), TEXT, true);
            a.g.restore();
        }
        if self.board.nodes.is_empty() {
            self.draw_empty(a);
        }
        let shade = a.top_y() + a.m(34.0, 44.0) + a.m(38.0, 56.0) + 92.0 * u;
        a.g.blend(
            r(0.0, 0.0, w, shade),
            0.0,
            (0.0, 0.0),
            (0.0, shade),
            &[(0.0, night(0.95)), (0.62, night(0.86)), (0.82, night(0.5)), (1.0, night(0.0))],
        );
        let n = self.board.nodes.iter().filter(|n| !n.is_frame()).count();
        let count = if n == 0 { String::new() } else { amount(n, "thing") };
        a.page_head(
            &stem(&self.path).to_string(),
            &count,
            vec![(Some("presentation"), "Show it".into(), Act::Tell(SHOW)), (Some("ellipsis"), "Options".into(), Act::Tell(MORE))],
        );
        self.draw_bars(a, lens, &at);
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            ENTER => {
                if self.show.is_some() {
                    return self.next_stop(a, 1);
                }
                if self.lifted {
                    self.lifted = false;
                    return a.sound(Sound::Choose);
                }
                if let Some(from) = self.linking.take() {
                    match (self.board.find(&from), self.one()) {
                        (Some(f), Some(t)) if f != t => self.connect(a, f, None, t),
                        _ => a.sound(Sound::Back),
                    }
                    return;
                }
                if self.line.is_some() {
                    return self.name_line(a);
                }
                match self.one() {
                    Some(i) => self.enter(a, i),
                    None if self.board.nodes.is_empty() => {
                        self.new_card(a, (0.0, 0.0), "");
                    }
                    None => match self.nearest_middle(a) {
                        Some(i) => self.choose(a, i),
                        None => a.sound(Sound::End),
                    },
                }
            }
            MORE => self.board_options(a),
            SHOW => self.begin_show(a),
            _ if (PAPER..PAPER + 7).contains(&n) => {
                let c = n - PAPER;
                self.colour(a, &if c == 0 { String::new() } else { c.to_string() });
            }
            _ if n == PAPER + 7 => self.node_options(a),
            _ if n == TOOL + 50 => {
                let z = self.to[2];
                self.zoom_by(a, -z, None);
                a.sound(Sound::Choose);
            }
            _ if n >= TOOL => self.tool(a, n - TOOL),
            _ => {}
        }
        if n >= TOOL {
            a.ui.set(canvas());
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.show.is_some() {
            match p.key {
                Key::Right | Key::Down | Key::Enter | Key::Space | Key::PageDown => self.next_stop(a, 1),
                Key::Left | Key::Up | Key::Back | Key::PageUp => self.next_stop(a, -1),
                Key::Esc => return false,
                _ => {}
            }
            return true;
        }
        if let Some((id_, f, _)) = &mut self.typing {
            let id_ = id_.clone();
            if p.key == Key::Tab {
                let Some(i) = self.board.find(&id_) else { return true };
                if self.typing.as_ref().is_some_and(|t| t.1.text.trim().is_empty()) {
                    return true;
                }
                self.stop_typing(a);
                self.next_card(a, i, if p.shift { Side::Bottom } else { Side::Right });
                return true;
            }
            if p.key == Key::Enter && p.ctrl {
                self.stop_typing(a);
                a.sound(Sound::Choose);
                return true;
            }
            let did = f.key(p, &mut a.os, a.t);
            match did {
                Did::Changed => self.typed(a),
                Did::Line(d, select) => {
                    let w = self.board.find(&id_).map_or(200.0, |i| self.board.nodes[i].at.w) - PAD.0 * 2.0;
                    a.line_field(f, TEXT, w, d, select);
                }
                Did::Enter => {
                    f.put("\n");
                    self.typed(a);
                }
                Did::Nothing if p.key == Key::Esc => return false,
                _ => {}
            }
            return true;
        }
        if p.ctrl {
            match p.key {
                Key::Char('z') if p.shift => self.step_back(a, false),
                Key::Char('z') => self.step_back(a, true),
                Key::Char('y') => self.step_back(a, false),
                Key::Char('a') => {
                    self.on = self.board.nodes.iter().map(|n| n.id.clone()).collect();
                    self.line = None;
                    a.sound(Sound::Choose);
                }
                Key::Char('c') => self.copy(a),
                Key::Char('x') => {
                    self.copy(a);
                    self.remove_chosen(a);
                }
                Key::Char('v') => self.paste(a),
                Key::Char('d') => self.double(a),
                Key::Char('s') => {
                    self.save(a);
                    a.sound(Sound::Saved);
                }
                _ => return false,
            }
            return true;
        }
        if a.ui.focus != canvas() {
            return false;
        }
        let (dx, dy) = match p.key {
            Key::Left => (-1.0, 0.0),
            Key::Right => (1.0, 0.0),
            Key::Up => (0.0, -1.0),
            Key::Down => (0.0, 1.0),
            _ => (0.0, 0.0),
        };
        if dx != 0.0 || dy != 0.0 {
            if self.lifted || p.alt {
                let far = if p.shift { 100.0 } else { 20.0 };
                self.nudge(a, dx * far, dy * far, p.again || self.lifted);
                return true;
            }
            match self.near(a, dx, dy) {
                Some(i) => self.choose(a, i),
                None if dy < 0.0 => return false,
                None => a.sound(Sound::End),
            }
            return true;
        }
        match p.key {
            Key::Delete | Key::Back => self.remove_chosen(a),
            Key::Tab => match self.one() {
                Some(i) if !self.board.nodes[i].is_frame() => self.next_card(a, i, if p.shift { Side::Bottom } else { Side::Right }),
                _ => a.sound(Sound::End),
            },
            Key::Char('x') if !self.on.is_empty() => {
                self.lifted = !self.lifted;
                if self.lifted {
                    self.mark();
                }
                a.sound(if self.lifted { Sound::Tick } else { Sound::Untick });
            }
            Key::Char('o') if self.line.is_some() => self.line_options(a),
            Key::Char('o') if !self.on.is_empty() => self.node_options(a),
            Key::Char('o') => self.board_options(a),
            Key::Char('n') => self.tool(a, 0),
            Key::Char('g') => self.tool(a, 4),
            Key::Char('t') => self.tool(a, 6),
            Key::Char('f') | Key::Home => self.tool(a, 7),
            Key::Char('p') => self.begin_show(a),
            Key::Char('+' | '=') | Key::PageDown => {
                let at = self.one().map(|i| {
                    let b = self.lens(a).on(self.board.nodes[i].at);
                    (b.cx(), b.cy())
                });
                let s = if self.zoom_by(a, 0.35, at) { Sound::Move } else { Sound::End };
                a.sound(s);
            }
            Key::Char('-') | Key::PageUp => {
                let s = if self.zoom_by(a, -0.35, None) { Sound::Move } else { Sound::End };
                a.sound(s);
            }
            _ => return false,
        }
        true
    }
    fn text(&mut self, a: &mut App, t: &str) {
        if let Some((_, f, _)) = &mut self.typing {
            f.put(t);
            f.blink = a.t;
            self.typed(a);
        }
    }
    fn back(&mut self, a: &mut App) -> bool {
        if self.show.is_some() {
            self.end_show(a);
        } else if self.typing.is_some() {
            self.stop_typing(a);
            a.sound(Sound::Back);
        } else if self.linking.take().is_some() || std::mem::take(&mut self.lifted) {
            a.sound(Sound::Back);
        } else if !self.on.is_empty() || self.line.is_some() {
            self.on.clear();
            self.line = None;
            a.ui.set(canvas());
            a.sound(Sound::Back);
        } else {
            return false;
        }
        true
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if self.show.is_some() {
            return;
        }
        // Two fingers on a touchpad move the board, a wheel and pinching zoom.
        let fine = dy.fract() != 0.0 && dy.abs() < 1.0;
        if (fine && !a.ui.mods.0) || dx != 0.0 {
            let s = self.lens(a).s;
            self.to[0] += dx * 110.0 * a.dpi / s;
            self.to[1] += if dx == 0.0 { dy * 110.0 * a.dpi / s } else { 0.0 };
            self.anchor = None;
            a.ui.moving = true;
            return;
        }
        let at = a.ui.mouse();
        self.zoom_by(a, -dy.within(-3.0, 3.0) * 0.2, Some(at));
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let lens = self.lens(a);
        match m {
            Mouse::Down(x, y) => {
                if self.show.is_some() {
                    self.next_stop(a, 1);
                    return true;
                }
                if a.ui.under(x, y).is_none_or(|s| s.id != canvas()) {
                    return false;
                }
                a.ui.set(canvas());
                let (bx, by) = lens.back(x, y);
                let twice = a.t - self.clicked.0 < 0.4 && (x - self.clicked.1).hypot(y - self.clicked.2) < 7.0 * a.dpi;
                self.clicked = (if twice { -9.0 } else { a.t }, x, y);
                self.moved = false;
                self.speed = (0.0, 0.0);
                self.last = (a.t, x, y);
                self.lifted = false;
                self.linking = None;
                if a.ui.middle {
                    self.doing = Doing::Look { from: (x, y), cam: self.cam };
                    return true;
                }
                if let Some((id_, f, _)) = &mut self.typing {
                    if let Some(i) = self.board.find(id_)
                        && self.board.nodes[i].at.has(bx, by)
                    {
                        let b = self.board.nodes[i].at;
                        a.click_field(f, r(b.x + PAD.0, b.y + PAD.1, b.w - PAD.0 * 2.0, b.h - PAD.1 * 2.0), TEXT, bx, by, a.ui.mods.1);
                        if twice {
                            f.word(f.at);
                        }
                        self.doing = Doing::Write;
                        return true;
                    }
                    self.stop_typing(a);
                }
                if let Some(i) = self.dotted(a, lens)
                    && let Some((side, ..)) = Self::dots_of(lens.on(self.board.nodes[i].at), a)
                        .into_iter()
                        .find(|(_, px, py)| (px - x).hypot(py - y) < 14.0 * a.u)
                {
                    self.doing = Doing::Line { from: i, side };
                    return true;
                }
                if let Some(i) = self.one()
                    && let Some(corner) = Self::corners_of(lens.on(self.board.nodes[i].at).grow(3.5 * a.u))
                        .iter()
                        .position(|(px, py)| (px - x).hypot(py - y) < 13.0 * a.u)
                {
                    self.doing = Doing::Size { i, corner, was: self.board.nodes[i].at };
                    return true;
                }
                if let Some(i) = self.node_under(bx, by, lens.s) {
                    let id_ = self.board.nodes[i].id.clone();
                    if twice {
                        self.doing = Doing::Nothing;
                        self.on = vec![id_];
                        self.enter(a, i);
                        return true;
                    }
                    if a.ui.mods.0 || a.ui.mods.1 {
                        if self.on.contains(&id_) { self.on.retain(|o| *o != id_) } else { self.on.push(id_) }
                    } else if !self.on.contains(&id_) {
                        self.on = vec![id_];
                    }
                    self.line = None;
                    a.sound(Sound::Select);
                    let was = self.movers().into_iter().map(|i| (i, self.board.nodes[i].at)).collect();
                    self.doing = Doing::Move { from: (bx, by), was };
                    return true;
                }
                if let Some(e) = self.line_under(bx, by, lens.s) {
                    self.line = Some(self.board.edges[e].id.clone());
                    self.on.clear();
                    a.sound(Sound::Select);
                    if twice {
                        self.name_line(a);
                    }
                    return true;
                }
                if twice {
                    self.new_card(a, (bx, by), "");
                    return true;
                }
                self.doing = if a.ui.mods.1 { Doing::Around { from: (bx, by) } } else { Doing::Look { from: (x, y), cam: self.cam } };
                true
            }
            Mouse::Move(x, y) => {
                if matches!(self.doing, Doing::Nothing) {
                    return false;
                }
                let far = (x - self.clicked.1).hypot(y - self.clicked.2) > 5.0 * a.dpi;
                let first = !self.moved && far;
                if !self.moved && !far {
                    return true;
                }
                self.moved = true;
                let to = lens.back(x, y);
                match std::mem::take(&mut self.doing) {
                    Doing::Look { from, cam } => {
                        self.cam = [cam[0] - (x - from.0) / lens.s, cam[1] - (y - from.1) / lens.s, self.cam[2]];
                        (self.to[0], self.to[1]) = (self.cam[0], self.cam[1]);
                        self.anchor = None;
                        let dt = (a.t - self.last.0).max(0.001) as f32;
                        if dt > 0.008 {
                            let v = ((x - self.last.1) / dt, (y - self.last.2) / dt);
                            self.speed = (self.speed.0 * 0.6 + v.0 * 0.4, self.speed.1 * 0.6 + v.1 * 0.4);
                            self.last = (a.t, x, y);
                        }
                        self.doing = Doing::Look { from, cam };
                    }
                    Doing::Move { from, was } => {
                        if first {
                            // The board as it was before, not as it is after the first bit.
                            self.mark();
                        }
                        self.drag(a, from, to, &was);
                        self.doing = Doing::Move { from, was };
                    }
                    Doing::Size { i, corner, was } => {
                        if first {
                            self.mark();
                        }
                        self.resize(a, i, corner, was, to);
                        self.doing = Doing::Size { i, corner, was };
                    }
                    Doing::Write => {
                        if let Some((id_, f, _)) = &mut self.typing
                            && let Some(i) = self.board.find(id_)
                        {
                            let b = self.board.nodes[i].at;
                            a.click_field(f, r(b.x + PAD.0, b.y + PAD.1, b.w - PAD.0 * 2.0, b.h - PAD.1 * 2.0), TEXT, to.0, to.1, true);
                        }
                        self.doing = Doing::Write;
                    }
                    d => self.doing = d,
                }
                a.ui.moving = true;
                true
            }
            Mouse::Up(x, y) => {
                let doing = std::mem::take(&mut self.doing);
                self.guides.clear();
                let to = lens.back(x, y);
                match doing {
                    Doing::Nothing => return false,
                    Doing::Look { .. } if !self.moved => {
                        if !self.on.is_empty() || self.line.is_some() {
                            self.on.clear();
                            self.line = None;
                            a.sound(Sound::Back);
                        }
                    }
                    Doing::Look { .. } => {
                        // It rolls on a little.
                        if a.t - self.last.0 < 0.08 && !a.ui.calm {
                            self.to[0] -= self.speed.0 * 0.22 / lens.s;
                            self.to[1] -= self.speed.1 * 0.22 / lens.s;
                        }
                    }
                    Doing::Move { .. } | Doing::Size { .. } if self.moved => {
                        a.sound(Sound::Untick);
                        self.touch(a);
                    }
                    Doing::Around { from } if self.moved => {
                        let b = r(from.0.min(to.0), from.1.min(to.1), (from.0 - to.0).abs(), (from.1 - to.1).abs());
                        self.on = self
                            .board
                            .nodes
                            .iter()
                            .filter(
                                |n| if n.is_frame() { b.has(n.at.x, n.at.y) && b.has(n.at.right(), n.at.bottom()) } else { b.meets(&n.at) },
                            )
                            .map(|n| n.id.clone())
                            .collect();
                        a.sound(if self.on.is_empty() { Sound::End } else { Sound::Choose });
                    }
                    Doing::Line { from, side } => match self.node_under(to.0, to.1, lens.s) {
                        Some(i) if i != from => self.connect(a, from, Some(side), i),
                        Some(_) if !self.moved => self.next_card(a, from, side),
                        Some(_) => {}
                        None => {
                            // Let go over nothing: the next card is made there.
                            let id_ = self.board.nodes[from].id.clone();
                            let colour = self.board.nodes[from].colour.clone();
                            let i = self.new_card(a, to, &colour);
                            let new = self.board.nodes[i].id.clone();
                            self.board.edges.push(Edge::new((id_, Some(side)), (new, None)));
                        }
                    },
                    _ => {}
                }
                a.ui.moving = true;
                true
            }
        }
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        let at = self.lens(a).back(a.ui.mouse().0, a.ui.mouse().1);
        self.add_files(a, paths, Some(at));
        true
    }
}
