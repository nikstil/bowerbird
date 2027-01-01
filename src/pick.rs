//! Taking a colour from anywhere on the screen, with a magnifying glass.
use crate::base::Within;
use crate::{
    app::*,
    colours::{Rgb, hex, name, paint_of},
    gfx::*,
    panes::Which,
    pics::*,
    sounds::Sound,
    ui::*,
};
use std::rc::Rc;

pub struct Pick {
    seen: Px,
    pic: Option<Rc<Pic>>,
    got: Vec<Rgb>,
    at: (f32, f32),
    since: f64,
}
impl App {
    /// Shows the screen as it is now, to take a colour from it. The app itself makes room first.
    pub fn pick_colour(&mut self) {
        if self.in_front && self.os.real {
            self.asks.push("small");
            self.pick_at = self.t + 0.5;
        } else {
            self.pick_now();
        }
    }
    /// The window has made room, so it can begin.
    pub fn tend_pick(&mut self) {
        if self.pick_at > 0.0 && self.t >= self.pick_at {
            self.pick_at = 0.0;
            self.pick_now();
        }
    }
    fn pick_now(&mut self) {
        let p = self.os.pointer();
        let s = self.os.screen_at(p.0, p.1);
        let Some(seen) = self.os.see(s.all, s.all[2], s.all[3]) else {
            return self.toasts.problem("The screen can't be read right now.");
        };
        let pic = at_once(&self.g, &seen);
        let at = ((p.0 - s.all[0]) as f32, (p.1 - s.all[1]) as f32);
        let since = self.t;
        if self.open_pane(Which::Pick, s.all, s.dpi, false, Box::new(Pick { seen, pic, got: vec![], at, since })) {
            self.s.add("picked");
            self.sound(Sound::Popup);
        }
    }
    /// Keeps what was taken, and says so.
    fn picked(&mut self, l: &[Rgb]) {
        let Some(first) = l.first().copied() else { return };
        for c in l.iter().rev() {
            let h = hex(*c);
            self.s.picked.retain(|p| *p != h);
            self.s.picked.insert(0, h);
        }
        self.s.picked.truncate(24);
        self.s.dirty = true;
        let all = l.iter().map(|c| hex(*c)).collect::<Vec<_>>().join(", ");
        self.os.copy(&all);
        self.sound(Sound::Saved);
        let about = if l.len() == 1 { format!("{}, copied", name(first)) } else { format!("{} colours copied", l.len()) };
        self.say_out(
            "pipette",
            &hex(first),
            &about,
            vec![(
                "What goes with it".into(),
                act(move |a| {
                    a.show_main();
                    a.open_wheel(Some(first));
                }),
            )],
            Act::None,
            6.0,
        );
        self.renew_info();
    }
}
impl Pick {
    fn colour(&self, x: f32, y: f32) -> Rgb {
        let (cx, cy) = ((x as i32).within(0, self.seen.w as i32 - 1), (y as i32).within(0, self.seen.h as i32 - 1));
        let i = ((cy * self.seen.w as i32 + cx) * 4) as usize;
        self.seen.px.get(i..i + 3).map_or([0; 3], |p| [p[2], p[1], p[0]])
    }
    fn take(&mut self, a: &mut App) {
        let c = self.colour(self.at.0, self.at.1);
        self.got.push(c);
        // With Shift it goes on, for a whole palette.
        if a.ui.mods.1 && self.got.len() < 8 {
            a.sound(Sound::Tick);
            return;
        }
        self.end(a);
    }
    fn end(&mut self, a: &mut App) {
        let l = std::mem::take(&mut self.got);
        a.close(true);
        if !l.is_empty() {
            a.later.push((act(move |a| a.picked(&l)), false));
        }
    }
}
impl View for Pick {
    fn name(&self) -> &'static str {
        "pick"
    }
    fn state(&self) -> String {
        format!("{} at {:.0} {:.0}, {} taken", hex(self.colour(self.at.0, self.at.1)), self.at.0, self.at.1, self.got.len())
    }
    fn closing(&self) -> Sound {
        Sound::Cancel
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, k) = (a.g.w, a.g.h, a.dpi);
        if a.ui.mouse_in {
            self.at = a.ui.mouse();
        }
        a.ui.put(&a.g, id("pick"), r(0.0, 0.0, w, h), Act::Tell(0)).first = true;
        a.ui.fallback = id("pick");
        if let Some(p) = &self.pic {
            a.g.whole(p, r(0.0, 0.0, w, h), 1.0, (0.5, 0.5));
        }
        let (x, y) = self.at;
        let c = self.colour(x, y);
        // The glass: every point of the screen as a square.
        let n = 13;
        let cell = 11.0 * k;
        let d = n as f32 * cell;
        let gap = 26.0 * k;
        let gx = if x + gap + d + 20.0 * k > w { x - gap - d } else { x + gap };
        let gy = if y + gap + d + 66.0 * k > h { y - gap - d - 46.0 * k } else { y + gap };
        let come = glide(a.ui.since(self.since, 0.0, 0.18));
        a.g.save();
        a.g.fade(come);
        let b = r(gx, gy, d, d);
        a.g.shadow(b.grow(3.0 * k), 24.0 * k, 0.5);
        a.g.block(b.grow(4.0 * k), 16.0 * k, night(0.96));
        for j in 0..n {
            for i in 0..n {
                let q = self.colour(x + (i - n / 2) as f32, y + (j - n / 2) as f32);
                a.g.fill(r(b.x + i as f32 * cell, b.y + j as f32 * cell, cell + 0.6, cell + 0.6), paint_of(q));
            }
        }
        let m = r(b.cx() - cell / 2.0, b.cy() - cell / 2.0, cell, cell);
        a.g.frame(m.grow(1.5 * k), 3.0 * k, 2.0 * k, night(0.9));
        a.g.frame(m.grow(3.0 * k), 4.0 * k, 1.6 * k, white(1.0));
        // What it's called.
        let t = r(b.x - 4.0 * k, b.bottom() + 10.0 * k, d + 8.0 * k, 36.0 * k);
        a.g.block(t, 11.0 * k, night(0.94));
        a.g.block(r(t.x + 7.0 * k, t.y + 7.0 * k, 22.0 * k, 22.0 * k), 6.0 * k, paint_of(c));
        a.g.text(&hex(c), t.x + 37.0 * k, t.cy() - 9.5 * k, font(14.0 * k).weight(600).mono(), t.w - 40.0 * k, white(1.0));
        a.g.restore();
        // What was taken already, and what to do.
        let words = if self.got.is_empty() {
            "Click takes the colour.  Shift + click takes several.  Esc ends."
        } else {
            "Shift + click takes another one.  Click takes the last."
        };
        let ty = font(14.0 * k).weight(500);
        let tw = a.g.wide(words, ty);
        let gw = self.got.len() as f32 * 30.0 * k;
        let bar = r((w - tw - gw) / 2.0 - 22.0 * k, 26.0 * k, tw + gw + 44.0 * k, 44.0 * k);
        let bar = if y < 110.0 * k && (x - w / 2.0).abs() < bar.w * 0.7 { bar.moved(0.0, h - 96.0 * k) } else { bar };
        a.g.shadow(bar, 20.0 * k, 0.45);
        a.g.block(bar, 14.0 * k, night(0.92));
        for (i, c) in self.got.iter().enumerate() {
            a.g.block(r(bar.x + 16.0 * k + i as f32 * 30.0 * k, bar.cy() - 11.0 * k, 22.0 * k, 22.0 * k), 6.0 * k, paint_of(*c));
        }
        a.g.text(words, bar.x + 22.0 * k + gw, bar.cy() - 9.5 * k, ty, tw + 10.0 * k, white(0.96));
    }
    fn press(&mut self, a: &mut App, _n: u32) {
        self.take(a);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let step = if p.shift { 10.0 } else { 1.0 };
        let (dx, dy) = match p.key {
            Key::Left => (-step, 0.0),
            Key::Right => (step, 0.0),
            Key::Up => (0.0, -step),
            Key::Down => (0.0, step),
            Key::Enter | Key::Space => {
                self.take(a);
                return true;
            }
            Key::Esc => {
                self.end(a);
                return true;
            }
            _ => return true,
        };
        a.ui.mouse_in = false;
        self.at = ((self.at.0 + dx).within(0.0, a.g.w - 1.0), (self.at.1 + dy).within(0.0, a.g.h - 1.0));
        true
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, _dy: f32) {}
}
