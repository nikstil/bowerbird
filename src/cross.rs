//! Home: only categories, side by side, the way the PlayStation 3 did it. The one you're on opens a list that begins right below it and
//! goes round, so its end shows above. Another category always starts at the top of its list.
use crate::{
    app::*,
    base::*,
    gfx::*,
    home::*,
    leave::LEAVES,
    media::MEDIA,
    pics::*,
    player::MUSIC,
    settings::GROUPS,
    sounds::Sound,
    tools::TOOLS,
    ui::*,
    vault::{last, style},
};
use std::rc::Rc;

/// What Home used to be: your day, what's pinned and what you used last.
pub const TODAY: &str = "Today";
pub const SETTINGS: &str = "Settings";
/// All the way at the right.
pub const CLOSE: &str = "Close";
/// The places in Close are numbered from here.
const FROM: usize = 100;
/// What's in the category Settings: its name, its icon and what it's for.
const PLACES: [(&str, &str, &str); 11] = [
    ("Look", "palette", "Effects, backgrounds and the size of text."),
    ("Sounds", "volume-2", "How loud, and every sound to listen to."),
    ("Sections", "layout-grid", "Which categories there are."),
    ("Start", "rocket", "What happens when the app opens and closes."),
    ("Notes", "file-text", "How notes open, and older versions of them."),
    ("Keys", "gamepad-2", "Every key, and the buttons of a controller."),
    ("Websites", "globe", "Your accounts, and how the app searches the web."),
    ("Control Centre", "panel-bottom-open", "Music, what you used last and quick buttons."),
    ("Trophies", "trophy", "What you've earned so far."),
    ("Full screen", "maximize", "The whole screen, or a window."),
    ("About", "info", "The version, and where everything is."),
];

#[derive(Default)]
pub struct Cross {
    pub cats: Vec<String>,
    pub at: usize,
    /// The middle of the first category.
    x: f32,
    glide: Glider,
    /// Which option is right below the category. It counts on when the list goes round.
    line: i32,
    /// The same while it moves.
    pos: f32,
    roll: Glider,
    /// Where the mouse was when a category opened. It has to move before it opens another.
    seen: (f32, f32),
    over: Option<(usize, f64)>,
    /// The list that was there before.
    old: Option<(Rc<Vec<Item>>, f32, usize, f64)>,
    opened: f64,
    placed: bool,
    /// Where the category you're on stays while you turn the row around it with the mouse, and until the row has come to rest.
    held: Option<f32>,
    /// Where the row rests after that, and the size of the window it was in.
    rest: Option<(f32, f32)>,
    /// You turned the row. The pointer is over some other category then, which shouldn't open just because you pass it on your way out.
    turned: bool,
    /// Where the selected option is.
    pub place: R,
}
impl Cross {
    /// Goes to an option the short way.
    pub fn follow(&mut self, i: usize, n: usize) {
        let n = n.max(1) as i32;
        let d = (i as i32 - self.line).rem_euclid(n);
        self.line += if d > n / 2 { d - n } else { d };
    }
    /// The list changed while you were in it.
    fn sync(&mut self, i: usize, n: usize) {
        if self.line.rem_euclid(n.max(1) as i32) != i as i32 {
            self.line = i as i32;
            self.pos = i as f32;
            self.roll.stand(self.pos);
        }
    }
}
/// Where everything goes in a window of this size.
struct Sizes {
    left: f32,
    half: f32,
    gap: f32,
    anchor: f32,
    lo: f32,
    hi: f32,
    cy: f32,
    small: f32,
    big: f32,
    step: f32,
    first: f32,
    last: f32,
    above: usize,
    low: f32,
}
impl Sizes {
    /// The middle of the option that comes this many after the selected one, how large it is, and how much of it you see. On its way past
    /// the category it's gone for a moment.
    fn at(&self, d: f32, from: f32, n: f32) -> (f32, f32, f32) {
        let near = (1.0 - d.abs()).max(0.0);
        let size = self.small + (self.big - self.small) * near;
        let next = self.big / 2.0 + self.step - self.small / 2.0;
        let y = if d >= 0.0 {
            self.first + d.min(1.0) * next + (d - 1.0).max(0.0) * self.step
        } else if d > -1.0 {
            self.first + (self.last - self.first) * smooth(-d)
        } else {
            self.last + (d + 1.0) * self.step
        };
        let seen = ((d - from) / 0.5).within(0.0, 1.0)
            * ((from + n - d) / 0.5).within(0.0, 1.0)
            * if d < 0.0 && d > -1.0 { (-2.0 * d - 1.0).abs().powf(1.6) } else { 1.0 }
            * ((self.low - y) / (self.small * 0.8)).within(0.0, 1.0);
        (y, size, seen)
    }
}

impl App {
    fn cats(&self) -> Vec<String> {
        let mut l: Vec<String> = self.home.tabs.iter().skip(1).cloned().collect();
        l.push(SETTINGS.into());
        l.push(CLOSE.into());
        l
    }
    /// The category you're on.
    pub fn cat(&self) -> &str {
        self.home.cross.cats.get(self.home.cross.at).map_or(TODAY, |s| s.as_str())
    }
    /// The section whose tiles you see: on Home it's the category you're on.
    pub fn showing(&self) -> &str {
        if self.home.tab == HOME { self.cat() } else { &self.home.tab }
    }
    pub fn cat_icon(&self, c: &str) -> &'static str {
        match c {
            TODAY => sky(hour(self.now)).0,
            "Games" => "gamepad-2",
            "Apps" => "app-window",
            MUSIC => "music",
            MEDIA => "image",
            TOOLS => "wand-sparkles",
            SETTINGS => "settings",
            CLOSE => "power",
            c => style(c).1,
        }
    }
    /// Everything in a category.
    pub fn options_for(&self, cat: &str, keep: Option<&str>) -> Vec<Item> {
        if cat == SETTINGS || cat == CLOSE {
            let (list, from) = if cat == CLOSE { (&LEAVES[..], FROM) } else { (&PLACES[..], 0) };
            return list
                .iter()
                .enumerate()
                .map(|(i, p)| Item {
                    section: cat.into(),
                    fixed: true,
                    text: p.2.into(),
                    ..self.plain_item(&format!("place:{}", p.0), p.0, What::Place(from + i), p.1, "halo", Some(i % 8))
                })
                .collect();
        }
        let mut l = self.items_for(cat, keep);
        if let Some(i) = l.first_mut()
            && i.what == What::Welcome
        {
            i.title = "Overview".into();
        }
        l
    }
    pub fn go_place(&mut self, n: usize) {
        if n >= FROM {
            return self.go_leave(n - FROM);
        }
        match PLACES[n].0 {
            "Control Centre" => self.open_centre(),
            "Trophies" => self.open_trophies(None),
            "Full screen" => self.full_screen(),
            p => self.open_settings_at(GROUPS.iter().position(|g| g.0 == p).unwrap_or(0)),
        }
    }
    /// Before the tiles are built again: which categories there are now.
    pub fn renew_cats(&mut self) {
        let was = self.cat().to_string();
        self.home.cross.cats = self.cats();
        self.home.cross.at = self.home.cross.cats.iter().position(|c| *c == was).unwrap_or(0);
    }
    pub fn sync_cross(&mut self) {
        let (i, n) = (self.home.at, self.home.items.len());
        self.home.cross.sync(i, n);
    }
    /// Home on the category that suits the time of day, if that's switched on.
    pub fn home_by_hour(&mut self) {
        if !self.s.by_hour {
            return;
        }
        let cat = match self.now.rem_euclid(crate::base::DAY) / 3600 {
            5..=11 => "School",
            12..=17 => "Projects",
            18..=22 => "Games",
            _ => crate::player::MUSIC,
        };
        if let Some(i) = self.home.cross.cats.iter().position(|c| c == cat) {
            self.to_cat(i);
        }
    }
    /// Home shows the section you came from.
    pub fn enter_cross(&mut self, from: &str) {
        let c = &mut self.home.cross;
        if let Some(i) = c.cats.iter().position(|c| c == from) {
            c.at = i;
            c.placed = false;
        }
        c.line = 0;
        c.pos = 0.0;
        c.held = None;
        c.rest = None;
        c.roll.stand(0.0);
        c.old = None;
        c.opened = self.t;
        c.seen = self.ui.mouse();
    }
    /// Opens a category, at the top of its list.
    pub fn to_cat(&mut self, i: usize) {
        self.home.cross.held = None;
        self.open_cat(i);
    }
    /// Where the row goes when the place `hold` on the screen is to point at the `p`th category, and where that place then is. The row
    /// goes under it, but never further than it does with a controller. Past that, the place moves along the row instead.
    fn row_under(&self, hold: f32, p: f32) -> (f32, f32) {
        let z = self.cross_sizes();
        let c = &self.home.cross;
        let all = c.cats.len().saturating_sub(1) as f32 * z.gap;
        let x = (hold - p * z.gap).within((z.anchor - all).min(c.x), z.anchor.max(z.hi).max(c.x));
        (x, x + p * z.gap)
    }
    /// Turns the row this far. The category you're on stays where it is and the others go past it. Pulling stops at the first and at
    /// the last one.
    fn turn_cats(&mut self, d: f32) {
        let z = self.cross_sizes();
        let c = &self.home.cross;
        let last = c.cats.len().saturating_sub(1) as f32;
        let was = c.held.unwrap_or(c.x + c.at as f32 * z.gap);
        // Which category is at that place, between two of them while you pull.
        let from = ((was - c.x) / z.gap).within(0.0, last);
        let to = (from + d / z.gap).within(0.0, last);
        let (x, hold) = self.row_under(was, to);
        let c = &mut self.home.cross;
        if (x - c.x).abs() > 0.01 || (hold - was).abs() > 0.01 {
            went();
        }
        (c.x, c.held, c.turned) = (x, Some(hold), true);
        let at = to.round() as usize;
        if at != c.at {
            self.open_cat(at);
        }
    }
    fn open_cat(&mut self, i: usize) {
        let (t, mouse) = (self.t, self.ui.mouse());
        let was = self.home.items.clone();
        let c = &mut self.home.cross;
        if i == c.at || i >= c.cats.len() {
            return;
        }
        let side = (i as f32 - c.at as f32).signum();
        c.old = Some((was, c.pos, c.at, t));
        c.at = i;
        c.line = 0;
        c.pos = 0.0;
        c.roll.stand(0.0);
        c.opened = t;
        c.seen = mouse;
        c.over = None;
        let name = c.cats[i].clone();
        if name == MEDIA {
            self.look_at_media();
        }
        if name == MUSIC {
            self.look_for_songs();
        }
        self.home.trail.clear();
        self.home.items = Rc::new(self.options_for(&name, None));
        self.home.at = 0;
        self.select(0, true);
        self.home.side = side;
        self.sound(Sound::Section);
    }
    /// Goes on in the list, and round at its end.
    fn roll(&mut self, by: i32) {
        let n = self.home.items.len() as i32;
        self.home.trail.clear();
        self.home.cross.line += by;
        let i = self.home.cross.line.rem_euclid(n);
        self.select(i as usize, false);
        self.home.side = 0.0;
    }
    fn press_cat(&mut self, i: usize) {
        if i != self.home.cross.at {
            return self.to_cat(i);
        }
        self.open_category();
    }
    fn press_option(&mut self, i: usize) {
        let Some(it) = self.home.items.get(i).cloned() else { return };
        if i != self.home.at {
            self.select(i, true);
        }
        self.open_item(&it);
    }

    /// None: it's no key for this.
    pub fn key_cross(&mut self, p: Press) -> Option<bool> {
        if self.s.home_style > 0 {
            return self.key_homes(p);
        }
        let tile = self.selected().map(|i| tile_id(&i.id))?;
        if self.ui.focus != tile {
            if p.key == Key::Down && p.plain() {
                self.ui.set(tile);
                self.sound(Sound::Move);
                return Some(true);
            }
            return Some(false);
        }
        if !p.plain() {
            return None;
        }
        let (at, n) = (self.home.at as i32, self.home.items.len() as i32);
        let (cat, cats) = (self.home.cross.at as i32, self.home.cross.cats.len() as i32);
        let by = match p.key {
            Key::Up => -1,
            Key::Down => 1,
            Key::PageUp => -5,
            Key::PageDown => 5,
            Key::Home => -at,
            Key::End => n - 1 - at,
            Key::Left | Key::Right => {
                let to = cat + if p.key == Key::Left { -1 } else { 1 };
                if to < 0 || to >= cats {
                    self.sound(Sound::End);
                } else {
                    self.to_cat(to as usize);
                }
                return Some(true);
            }
            _ => return None,
        };
        if by == 0 && p.key == Key::Home && cat > 0 {
            self.to_cat(0);
        } else if by == 0 || n < 2 {
            self.sound(Sound::End);
        } else {
            self.roll(by);
        }
        Some(true)
    }
    /// One step back: to the top of the list, and then to the first category.
    pub fn back_cross(&mut self) {
        if self.home.at != 0 {
            self.sound(Sound::Back);
            let n = self.home.at as i32;
            let all = self.home.items.len() as i32;
            self.home.cross.line += if n > all / 2 { all - n } else { -n };
            self.select(0, true);
        } else if self.home.cross.at != 0 {
            self.to_cat(0);
        }
    }
    pub fn wheel_cross(&mut self, dx: f32, dy: f32) {
        if self.s.home_style > 0 {
            let d = if dx.abs() > dy.abs() { dx } else { dy };
            if d.abs() >= 0.5 {
                let _ = self.key_homes(Press::of(if d > 0.0 { Key::Right } else { Key::Left }));
            }
            return;
        }
        if self.t - self.home.wheel_at < 0.07 {
            return;
        }
        self.home.wheel_at = self.t;
        let z = self.cross_sizes();
        let row = (self.ui.mouse().1 - z.cy).abs() < z.half + 6.0 * self.u && !self.ui.keys;
        let side = dx.abs() > dy.abs();
        if side || row {
            let to = self.home.cross.at as i32 + if side { dx } else { dy }.signum() as i32;
            if to >= 0 && to < self.home.cross.cats.len() as i32 {
                let c = &self.home.cross;
                let hold = self.row_under(c.held.unwrap_or(c.x + c.at as f32 * z.gap), to as f32).1;
                self.open_cat(to as usize);
                if !self.ui.keys {
                    (self.home.cross.held, self.home.cross.turned) = (Some(hold), true);
                }
            }
        } else if self.home.items.len() > 1 {
            self.roll(dy.signum() as i32);
        }
    }
    /// The list and the row go along with the mouse. The list stops at the nearest option once you let go.
    /// Where the category you're on is, from the left.
    pub fn cat_stands(&self) -> f32 {
        let c = &self.home.cross;
        c.held.unwrap_or(c.x + c.at as f32 * self.cross_sizes().gap)
    }
    pub fn pull_cross(&mut self, d: f32, side: bool) {
        if self.s.home_style > 0 {
            return;
        }
        let n = self.home.items.len() as i32;
        if side {
            return self.turn_cats(d);
        }
        if n < 2 {
            return;
        }
        let step = self.cross_sizes().step;
        went();
        let c = &mut self.home.cross;
        c.pos += d / step;
        let line = c.pos.round() as i32;
        if line != c.line {
            c.line = line;
            self.select(line.rem_euclid(n) as usize, false);
            self.home.side = 0.0;
        }
    }

    fn cross_sizes(&self) -> Sizes {
        let (u, w, h, edge) = (self.u, self.g.w, self.g.h, self.edge());
        let half = self.m(28.0, 42.0);
        let left = edge + half * 0.7;
        let n = self.home.cross.cats.len().max(2) as f32 - 1.0;
        let anchor = (w * 0.235).max(left);
        let gap = ((w - left - anchor) / n).within(self.m(62.0, 97.0), self.m(110.0, 150.0));
        let far = w - left - gap * n;
        let (small, big) = (self.m(46.0, 72.0), self.m(76.0, 118.0));
        let step = small + self.m(8.0, 14.0);
        let top = self.top_y() + self.m(34.0, 44.0) + 20.0 * u;
        let mut above = 2;
        let cy = loop {
            let y = top + above as f32 * step + half;
            if y <= h * 0.42 || above == 0 {
                break y.max(h * 0.28);
            }
            above -= 1;
        };
        Sizes {
            left,
            half,
            gap,
            anchor,
            lo: far.min(left),
            hi: far.max(left),
            cy,
            small,
            big,
            step,
            first: cy + half + self.m(14.0, 21.0) * 1.33 + 24.0 * u + big / 2.0,
            last: cy - half - 10.0 * u - small / 2.0,
            above,
            low: h - 58.0 * u,
        }
    }
    /// Where the selected option is, or will be.
    pub fn cross_place(&self) -> R {
        let z = self.cross_sizes();
        let c = &self.home.cross;
        let x = if self.ui.keys || !c.placed { z.anchor } else { c.held.unwrap_or(c.x + c.at as f32 * z.gap) };
        r(x - z.big / 2.0, z.first - z.big / 2.0, z.big, z.big)
    }

    pub fn draw_cross(&mut self, sheet: bool) {
        if self.s.home_style > 0 {
            return self.draw_homes();
        }
        self.draw_top();
        let z = self.cross_sizes();
        let (u, w, h) = (self.u, self.g.w, self.g.h);
        let items = self.home.items.clone();
        let cats = self.home.cross.cats.clone();
        if cats.is_empty() || items.is_empty() {
            return;
        }
        let at = self.home.cross.at;
        let keys = self.ui.keys;
        let t = self.t;
        let (pull_side, pull_list) = self.pulled_now();
        // The row: with keys everything moves past one place, like it did on the PlayStation 3. With the mouse it stays where it is, so
        // nothing runs away from under it, unless you pull it.
        let mut c = std::mem::take(&mut self.home.cross);
        if keys {
            (c.held, c.rest) = (None, None);
        }
        let to = if keys {
            z.anchor - at as f32 * z.gap
        } else if let Some(hold) = c.held {
            c.rest = Some((hold - at as f32 * z.gap, w));
            hold - at as f32 * z.gap
        } else if let Some((x, _)) = c.rest.filter(|r| r.1 == w) {
            // All of the one you're on has to be there.
            let place = x + at as f32 * z.gap;
            let there = place.within(z.left.min(w - z.left), w - z.left);
            let x = if (there - place).abs() > 0.5 { x + there - place } else { x };
            c.rest = Some((x, w));
            x
        } else {
            c.x.within(z.lo, z.hi)
        };
        if !c.placed {
            c.placed = true;
            c.x = z.anchor - at as f32 * z.gap;
            if !keys {
                c.x = c.x.within(z.lo, z.hi);
            }
            c.glide.stand(c.x);
        }
        if pull_side {
            c.glide.stand(c.x);
        } else {
            c.glide.step(&mut c.x, to, 0.34, &mut self.ui);
        }
        if pull_list {
            c.roll.stand(c.pos);
        } else {
            let line = c.line as f32;
            c.roll.step(&mut c.pos, line, 0.26, &mut self.ui);
        }
        let slides = (c.x - to).abs() > 1.0;
        let held = c.held;
        if !pull_side && (c.x - to).abs() < 0.5 {
            c.held = None;
        }
        self.home.cross = c;
        let (x0, pos) = (self.home.cross.x, self.home.cross.pos);
        let col = held.unwrap_or(x0 + at as f32 * z.gap);
        let entered = self.home.entered();
        let less = self.ui.ease(id("sheet"), if sheet { 0.0 } else { 1.0 }, 0.16);
        // It has to be readable on any picture.
        let dark = 0.5 * less;
        let (from, to) = (col - 260.0 * u, col + 860.0 * u);
        let (from, to) = if col > w * 0.62 { (col + 260.0 * u, col - 860.0 * u) } else { (from, to) };
        self.g.blend(
            r(0.0, 0.0, w, h),
            0.0,
            (from, 0.0),
            (to, 0.0),
            &[(0.0, night(0.0)), (0.24, night(dark)), (0.56, night(dark * 0.84)), (1.0, night(0.0))],
        );
        self.g.blend(
            r(0.0, z.cy - 190.0 * u, w, 380.0 * u),
            0.0,
            (0.0, z.cy - 190.0 * u),
            (0.0, z.cy + 190.0 * u),
            &[
                (0.0, night(0.0)),
                (0.14, night(0.05 * less)),
                (0.3, night(0.24 * less)),
                (0.42, night(0.43 * less)),
                (0.5, night(0.48 * less)),
                (0.58, night(0.43 * less)),
                (0.7, night(0.24 * less)),
                (0.86, night(0.05 * less)),
                (1.0, night(0.0)),
            ],
        );
        // The list that was open before goes quickly, the new one opens out of its category.
        if let Some((list, pos, cat, since)) = self.home.cross.old.clone() {
            let k = self.ui.since(since, 0.0, 0.13);
            if k < 1.0 {
                let off = self.ui.off;
                self.ui.off = true;
                self.draw_list(&list, pos, held.unwrap_or(x0 + cat as f32 * z.gap), &z, less * (1.0 - k), 1.0, false);
                self.ui.off = off;
            } else {
                self.home.cross.old = None;
            }
        }
        let opened = self.home.cross.opened.max(entered + 0.12);
        let k = self.ui.since(opened, 0.03, 0.34);
        if k > 0.0 {
            self.draw_list(&items, pos, col, &z, less * k.min(0.5) * 2.0, glide(k), true);
        } else {
            self.ui.put(&self.g, tile_id(&items[self.home.at.min(items.len() - 1)].id), self.cross_place(), Act::None).first = true;
        }
        // The categories.
        let (gap, half, cy) = (z.gap, z.half, z.cy);
        let old = self.ui.row;
        self.ui.row = 2;
        let mut over = None;
        let mut on_row = false;
        let (m, seen) = (self.ui.mouse_once(), self.home.cross.seen);
        let far = (m.0 - seen.0).abs().max((m.1 - seen.1).abs()) > 5.0 * self.dpi;
        if !far {
            self.ui.mouse(); // it may get that far with the next move
        }
        // What only comes past under the pointer doesn't light up.
        let passing = pull_side || self.home.cross.turned && !far;
        for (i, name) in cats.iter().enumerate() {
            let k = self.ui.since(entered, 0.03 * (i as f32 - at as f32).abs().min(10.0), 0.5);
            let e = glide(k);
            let x = x0 + i as f32 * z.gap + 80.0 * u * (1.0 - e) * if i < at { -1.0 } else { 1.0 };
            let key = id(("cat", name));
            let on = i == at;
            let hot = self.ui.hot(key);
            on_row |= hot;
            let hot = hot && !passing;
            if hot && !on {
                over = Some(i);
            }
            let sel = self.ui.ease(key ^ 3, on as u8 as f32, 0.24);
            let lit = self.ui.ease(key ^ 5, (hot && !on) as u8 as f32, 0.12);
            let b = r(x - z.gap / 2.0, z.cy - z.half - 8.0 * u, z.gap, z.half * 2.0 + 16.0 * u + self.m(14.0, 21.0) * 1.33);
            self.ui.put(&self.g, key, b, act(move |a| a.press_cat(i))).mouse_only = true;
            let seen =
                ((x + z.half * 0.4) / (z.half * 1.4)).within(0.0, 1.0) * ((w - x + z.half * 0.4) / (z.half * 1.4)).within(0.0, 1.0) * e;
            if seen <= 0.0 {
                continue;
            }
            self.g.save();
            self.g.fade(seen);
            let s = z.half * (1.32 + 0.68 * sel + 0.1 * lit);
            if sel > 0.01 {
                self.g.lamp(x, z.cy, z.half * 2.1, white(0.2 * sel));
            }
            self.g.shadow(r(x - s * 0.3, z.cy - s * 0.3, s * 0.6, s * 0.6), s * 0.5, 0.5);
            self.g.icon(self.cat_icon(name), x - s / 2.0, z.cy - s / 2.0, s, 1.5, white(0.78 + 0.22 * sel.max(lit)));
            let name_on = sel.max(lit);
            if name_on > 0.01 {
                let t = self.g.words(last(name), font(self.m(14.0, 21.0)).label().weight(600), z.gap * 1.6);
                self.g.fade(name_on);
                self.g.say_on(&t, x - t.w / 2.0, z.cy + z.half + 5.0 * u, white(1.0));
            }
            self.g.restore();
        }
        self.draw_perch(at, |i| x0 + (i as f32 + 0.5) * gap, cy + half);
        self.ui.row = old;
        if !keys && self.views.is_empty() && !self.pulled_now().0 && !self.pulled_now().1 {
            let c = &mut self.home.cross;
            c.turned &= on_row;
            let rests = if c.turned { 0.35 } else { 0.09 };
            if slides {
                c.seen = m;
                c.over = None;
            } else if let Some(i) = over
                && far
            {
                let since = match c.over {
                    Some((j, s)) if j == i => s,
                    _ => {
                        c.over = Some((i, t));
                        t
                    }
                };
                if t - since >= rests {
                    self.to_cat(i);
                    self.ui.moving = true;
                } else {
                    self.ui.wake_at(since + rests + 0.001);
                }
            } else {
                c.over = None;
            }
        } else {
            self.home.cross.over = None;
            self.home.cross.seen = self.ui.mouse_once();
        }
        if self.views.is_empty() {
            let hints = self.home_hints();
            self.g.save();
            self.g.fade(less);
            self.draw_hints(&hints);
            self.g.restore();
        }
    }
    fn draw_list(&mut self, items: &Rc<Vec<Item>>, pos: f32, col: f32, z: &Sizes, seen: f32, open: f32, live: bool) {
        let (u, w, edge) = (self.u, self.g.w, self.edge());
        let n = items.len();
        let from = -(z.above.min((n - 1) / 2) as f32) - 0.5;
        let flip = col > w * 0.62;
        let out = z.big / 2.0 + 26.0 * u;
        let room = if flip { col - out - edge } else { w - edge - col - out }.min(660.0 * u);
        let tx = if flip { col - out - room } else { col + out };
        let way = |t: Type| if flip { t.right() } else { t };
        // While something plays in the corner, the list ends above it.
        let low = if self.playing.small && !flip && tx + room > self.playing.place.x
            || self.playing.small && flip && col + z.big / 2.0 > self.playing.place.x
        {
            z.low.min(self.playing.place.y - 6.0 * u)
        } else {
            z.low
        };
        let z = &Sizes { low, ..*z };
        let mut order: Vec<(usize, f32)> = (0..n).map(|i| (i, (i as f32 - pos - from).rem_euclid(n as f32) + from)).collect();
        order.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
        let info = self.home.info.clone();
        self.ui.row = 3;
        let (one, two) = (font(self.m(13.5, 20.0)).weight(500), font(self.m(19.0, 34.0)).bold().apart(-0.01).height(1.14));
        for (i, d) in order {
            let item = &items[i];
            let on = live && i == self.home.at;
            let (y, size, k) = z.at(d, from, n as f32);
            let y = z.cy + (y - z.cy) * (0.8 + 0.2 * open);
            let k = k * seen;
            let key = tile_id(&item.id);
            let near = (1.0 - d.abs()).max(0.0);
            let a = r(col - size / 2.0, y - size / 2.0, size, size);
            let act_ = act(move |a| a.press_option(i));
            if k <= 0.004 {
                if on {
                    self.ui.put(&self.g, key, a, act_).first = true;
                } else if d.abs() < 8.0 {
                    self.pics.get(item.picture(), Size::Tile);
                }
                continue;
            }
            self.g.save();
            self.g.fade(k);
            let hot = self.ui.ease(key ^ 21, (live && !on && self.ui.hot(key)) as u8 as f32, 0.12);
            let small = 1.0 - near;
            let title = self.g.words(&item.title, way(one), room);
            let used = title.w.min(room);
            if live {
                let b = if flip {
                    r(tx + room - used - 16.0 * u, a.y, a.right() - (tx + room - used) + 24.0 * u, size)
                } else {
                    r(a.x - 8.0 * u, a.y, tx + used + 16.0 * u - a.x + 8.0 * u, size)
                };
                if hot > 0.01 {
                    self.g.block(b.grow(1.0 * u), 16.0 * u, white(0.13 * hot));
                }
                let it = item.clone();
                let s = self.ui.put(&self.g, key, if on { a } else { b }, act_);
                s.first = on;
                s.mouse_only = !on;
                if item.can_pin() || item.what == What::Welcome {
                    s.alt = act(move |a| {
                        a.select(i, true);
                        a.options(it.clone(), false)
                    });
                }
                if on {
                    self.home.cross.place = a;
                }
            }
            let radius = (13.0 + 6.0 * near) * u;
            let press = self.ui.ease(key ^ 13, if self.ui.pressed(key) { 0.96 } else { 1.0 }, 0.12);
            self.g.zoom(a.cx(), a.cy(), press);
            if on && near > 0.02 && self.s.effects != "off" {
                let src = item.cover.clone().filter(|c| !self.pics.failed(c, Size::Tile)).unwrap_or(item.art.clone());
                if let Some(p) = self.pics.get(&src, Size::Tile) {
                    self.g.halo(&p, a.grow(9.0 * u), near * 0.55);
                }
            }
            self.g.shadow(a.moved(0.0, 5.0 * u), 18.0 * u, 0.36);
            // Its name is next to it, so without a picture it shows its icon.
            let mut face = Item { named: false, ..item.clone() };
            if item.cover.is_none()
                && let Some(t) = item.thing()
                && t.face.as_ref().is_none_or(|f| self.pics.failed(f, Size::Tile))
            {
                face.what = What::Library;
            }
            if matches!(item.what, What::Album(_)) {
                face.what = What::Library;
            }
            self.draw_face(&face, a, radius, near);
            let (open, done) = item.tasks;
            let all = open + done;
            if all > 0 {
                let bar = r(a.x + 9.0 * u, a.bottom() - 8.0 * u - 4.0 * u, a.w - 18.0 * u, 4.0 * u);
                self.g.block(bar, bar.h, white(0.34));
                if done > 0 {
                    self.g.block(r(bar.x, bar.y, (bar.w * done as f32 / all as f32).max(bar.h), bar.h), bar.h, white(1.0));
                }
            }
            if item.pinned && !item.fixed {
                let s = self.m(14.0, 19.0);
                let (x, y) = (a.right() - 5.0 * u - s, a.y + 5.0 * u);
                self.g.dot(x + s / 2.0, y + s / 2.0, s / 2.0, night(0.66));
                let k = s * 0.58;
                self.g.icon("pin", x + (s - k) / 2.0, y + (s - k) / 2.0, k, 2.2, white(1.0));
            }
            if on {
                let focused = self.ui.is(key);
                self.tile_ring(a, radius, focused, near);
            }
            // Its name, and more about the one you're on.
            let little = (1.0 - near * 1.8).max(0.0);
            if little > 0.01 {
                self.g.save();
                self.g.fade(little);
                self.g.say(&title, tx, y - title.h / 2.0, white(0.84 + 0.16 * hot.max(1.0 - small)));
                self.g.restore();
            }
            let large = ((near - 0.45) / 0.55).within(0.0, 1.0);
            if large > 0.01 {
                self.g.save();
                self.g.fade(large);
                let t = self.g.words(&item.title, way(two).lines(2), room);
                let mine = on && info.id == item.id;
                let shown = self.home.shown();
                let more = if mine { self.ui.since(shown, 0.05, 0.22) } else { 0.0 };
                let meta = if info.meta.is_empty() { &item.label } else { &info.meta };
                let line = font(self.m(12.5, 17.5));
                let m = (mine && !meta.is_empty()).then(|| self.g.words(meta, way(line).weight(500), room));
                let x = (mine && !info.text.is_empty())
                    .then(|| self.g.words(&info.text, way(line).lines(2), room.min(600.0 * u).max(room * flip as u8 as f32)));
                let all = t.h + m.as_ref().map_or(0.0, |m| m.h + 3.0 * u) + x.as_ref().map_or(0.0, |x| x.h + 3.0 * u);
                let mut ty = y - (t.h + (all - t.h) * glide(more)) / 2.0;
                self.g.say_on(&t, tx, ty, white(1.0));
                ty += t.h + 3.0 * u;
                self.g.fade(more);
                if let Some(m) = m {
                    self.g.say_on(&m, tx, ty, white(0.92));
                    ty += m.h + 3.0 * u;
                }
                if let Some(x) = x {
                    self.g.say_on(&x, tx, ty, QUIET);
                }
                self.g.restore();
            }
            self.g.restore();
        }
    }
}
