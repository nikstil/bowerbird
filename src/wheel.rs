//! The colour wheel: what goes with a colour, by the rules you learn in design school.
use crate::base::Within;
use crate::{
    app::*,
    colours::{Rgb, contrast, hex, ink_on, name, paint_of},
    gfx::*,
    pages::Choice,
    parts::*,
    pics::*,
    sounds::Sound,
    store::Saved,
    ui::*,
};
use std::rc::Rc;

/// Rules for what goes together: a name, what it's called in books, and the five colours as turns of the wheel, with how strong and how
/// bright they are.
type Rule = (&'static str, &'static str, &'static str, [(f32, f32, f32); 5]);
const RULES: [Rule; 6] = [
    (
        "Opposite",
        "Complementary",
        "The strongest contrast there is. Let one of them lead.",
        [(0.0, 1.0, 1.0), (0.0, 0.42, 1.0), (0.0, 1.0, 0.58), (180.0, 1.0, 1.0), (180.0, 0.42, 1.0)],
    ),
    (
        "Neighbours",
        "Analogous",
        "Calm and close together, as in nature.",
        [(-50.0, 1.0, 1.0), (-25.0, 1.0, 1.0), (0.0, 1.0, 1.0), (25.0, 1.0, 1.0), (50.0, 1.0, 1.0)],
    ),
    (
        "Three",
        "Triadic",
        "Lively, but still in balance.",
        [(0.0, 1.0, 1.0), (120.0, 1.0, 1.0), (240.0, 1.0, 1.0), (0.0, 0.42, 1.0), (120.0, 1.0, 0.58)],
    ),
    (
        "Beside the opposite",
        "Split complementary",
        "Almost as strong as opposites, and easier to use.",
        [(0.0, 1.0, 1.0), (150.0, 1.0, 1.0), (210.0, 1.0, 1.0), (0.0, 0.42, 1.0), (150.0, 1.0, 0.58)],
    ),
    (
        "Four",
        "Tetradic",
        "Rich. Use one of them most.",
        [(0.0, 1.0, 1.0), (90.0, 1.0, 1.0), (180.0, 1.0, 1.0), (270.0, 1.0, 1.0), (0.0, 0.42, 1.0)],
    ),
    (
        "One colour",
        "Monochromatic",
        "One colour, lighter and darker. The safest choice.",
        [(0.0, 0.25, 1.0), (0.0, 0.55, 1.0), (0.0, 1.0, 1.0), (0.0, 1.0, 0.68), (0.0, 1.0, 0.38)],
    ),
];
/// The painter's wheel has red, yellow and blue a third apart, a screen has red, green and blue there. This is where a painter's hue is on
/// a screen.
const PAINTER: [(f32, f32); 10] = [
    (0.0, 0.0),
    (60.0, 32.0),
    (120.0, 60.0),
    (150.0, 86.0),
    (180.0, 126.0),
    (210.0, 178.0),
    (240.0, 222.0),
    (270.0, 256.0),
    (300.0, 280.0),
    (360.0, 360.0),
];

fn bend(h: f32, back: bool) -> f32 {
    let h = h.rem_euclid(360.0);
    let at = |i: usize| if back { (PAINTER[i].1, PAINTER[i].0) } else { PAINTER[i] };
    let i = (0..PAINTER.len()).rposition(|i| at(i).0 <= h).unwrap_or(0).min(PAINTER.len() - 2);
    let (a, b) = (at(i), at(i + 1));
    a.1 + (h - a.0) / (b.0 - a.0) * (b.1 - a.1)
}
pub fn from_hsv(h: f32, s: f32, v: f32) -> Rgb {
    let f = |n: f32| {
        let k = (n + h.rem_euclid(360.0) / 60.0) % 6.0;
        ((v - v * s * k.min(4.0 - k).within(0.0, 1.0)) * 255.0).round() as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}
pub fn hsv(c: Rgb) -> (f32, f32, f32) {
    let [r, g, b] = c.map(|x| x as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = hi - lo;
    let h = if d == 0.0 {
        0.0
    } else if hi == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if hi == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if hi == 0.0 { 0.0 } else { d / hi }, hi)
}

pub struct Wheel {
    /// Where it is on the wheel you see, how strong and how bright.
    h: f32,
    s: f32,
    v: f32,
    painter: bool,
    rule: usize,
    begun: bool,
    held: bool,
    place: R,
    pic: Option<(Rc<Pic>, bool, u8)>,
    sliders: Sliders,
}
impl App {
    /// What goes with this colour, or with the one you picked last.
    pub fn open_wheel(&mut self, c: Option<Rgb>) {
        let c = c.or_else(|| self.s.picked.first().and_then(|p| crate::colours::parse(p))).unwrap_or([224, 90, 71]);
        let (h, s, v) = hsv(c);
        self.s.add("wheel");
        self.page(Wheel {
            h: bend(h, true),
            s,
            v: v.max(0.05),
            painter: true,
            rule: 0,
            begun: false,
            held: false,
            place: R::default(),
            pic: None,
            sliders: Sliders::default(),
        });
    }
}
fn swatch(i: usize) -> u64 {
    id(("wheel swatch", i))
}
impl Wheel {
    fn hue(&self, h: f32) -> f32 {
        if self.painter { bend(h, false) } else { h.rem_euclid(360.0) }
    }
    fn colours(&self) -> Vec<Rgb> {
        RULES[self.rule]
            .3
            .iter()
            .map(|(d, s, v)| {
                from_hsv(
                    self.hue(self.h + d),
                    (self.s * s).within(0.0, 1.0),
                    if *v == 1.0 && *s < 1.0 { self.v + (1.0 - self.v) * 0.7 } else { self.v * v },
                )
            })
            .collect()
    }
    fn wheel_picture(&mut self, a: &App) -> Option<Rc<Pic>> {
        let v = (self.v * 60.0).round() as u8;
        if let Some((p, painter, was)) = &self.pic
            && *painter == self.painter
            && *was == v
        {
            return Some(p.clone());
        }
        let n = 420i32;
        let (half, bright) = (n as f32 / 2.0, (v as f32 / 60.0).max(0.05));
        let hues: Vec<f32> = (0..720).map(|i| self.hue(i as f32 / 2.0)).collect();
        let mut px = vec![0; (n * n * 4) as usize];
        crate::base::by_rows(&mut px, n as usize * 4, |y, row| {
            for (x, to) in row.chunks_exact_mut(4).enumerate() {
                let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
                let d = dx.hypot(dy);
                let cover = (half - d).within(0.0, 1.0);
                if cover <= 0.0 {
                    continue;
                }
                let turn = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
                let c = from_hsv(hues[(turn * 2.0) as usize % 720], (d / half).min(1.0), bright);
                to.copy_from_slice(&[
                    (c[2] as f32 * cover) as u8,
                    (c[1] as f32 * cover) as u8,
                    (c[0] as f32 * cover) as u8,
                    (255.0 * cover) as u8,
                ]);
            }
        });
        let p = bare(&a.g, &Px { px, w: n as u32, h: n as u32 })?;
        self.pic = Some((p.clone(), self.painter, v));
        Some(p)
    }
    fn pull(&mut self, x: f32, y: f32) {
        let (dx, dy) = (x - self.place.cx(), y - self.place.cy());
        self.h = dx.atan2(-dy).to_degrees().rem_euclid(360.0);
        self.s = (dx.hypot(dy) / (self.place.w / 2.0)).min(1.0);
    }
    fn keep(&self, a: &mut App) {
        let l: Vec<String> = self.colours().into_iter().map(hex).collect();
        let title = format!("{}, {}", name(self.colours()[0]), RULES[self.rule].1.to_lowercase());
        a.s.palettes.insert(0, Saved { name: title, colours: l, at: a.now, ..Default::default() });
        a.s.palettes.truncate(60);
        a.s.add("palettes");
        a.s.dirty = true;
        a.sound(Sound::Tick);
        a.toasts.with("palette", "Kept with your palettes.", act(|a| a.open_palette(0)));
        a.check_trophies();
    }
}
impl View for Wheel {
    fn name(&self) -> &'static str {
        "wheel"
    }
    /// Grey and quiet, so nothing around the colours changes how they look.
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("contours", "Colour wheel".into(), Some(4)))
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.62, ..PAGE_LOOK }
    }
    fn state(&self) -> String {
        format!(
            "{} {}: {}",
            RULES[self.rule].0,
            if self.painter { "painter" } else { "screen" },
            self.colours().into_iter().map(hex).collect::<Vec<_>>().join(" ")
        )
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Copy"), (Cap::Tick, "Keep these five"), (Cap::Back, "Back")]
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(id("wheel"));
        }
        a.ui.fallback = id("wheel");
        let y = a.page_head(
            "What goes together",
            "",
            vec![
                (Some("pipette"), "From the screen".into(), Act::Tell(3)),
                (Some("star"), "Keep".into(), Act::Tell(1)),
                (Some("swatch-book"), "For Photoshop…".into(), Act::Tell(2)),
            ],
        );
        a.ui.row = 3;
        let rules: Vec<Choice> =
            RULES.iter().enumerate().map(|(i, x)| (None, x.0.to_string(), i == self.rule, Act::Tell(10 + i as u32))).collect();
        let mut top = y + a.choices("wheel rules", edge, y, w - edge * 2.0, &rules) + 12.0 * u;
        let rule = &RULES[self.rule];
        let t = a.m(13.0, 17.0);
        // What you took from the screen, to go on with.
        let picked: Vec<Rgb> = a.s.picked.iter().filter_map(|p| crate::colours::parse(p)).take(10).collect();
        for (i, c) in picked.iter().enumerate() {
            let d = a.m(20.0, 28.0);
            let q = r(w - edge - (i + 1) as f32 * d - i as f32 * 9.0 * u, top - 5.0 * u, d, d);
            let key = id(("wheel picked", i));
            a.ui.put(&a.g, key, q, Act::Tell(30 + i as u32));
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.g.dot(q.cx(), q.cy(), d / 2.0 + 2.0 * u * hot, paint_of(*c));
            a.g.ring(q.cx(), q.cy(), d / 2.0 + 2.0 * u * hot, 1.2 * a.px(), white(0.35 + 0.5 * hot));
            a.ring(key, q, d / 2.0);
        }
        top += a.g.text(&format!("{}. {}", rule.1, rule.2), edge + 4.0 * u, top, font(t), w - edge * 2.0, QUIET).1 + 20.0 * u;
        let bottom = h - 84.0 * u;
        let slide = slider_height(a, false);
        let d = (bottom - top - slide - 64.0 * u).min((w - edge * 2.0) * 0.42).max(120.0 * u);
        let b = r(edge + 6.0 * u, top + 4.0 * u, d, d);
        self.place = b;
        if let Some(p) = self.wheel_picture(a) {
            a.g.shadow(b.moved(0.0, 8.0 * u).zoomed(0.94), 40.0 * u, 0.35);
            a.g.whole(&p, b, 1.0, (0.5, 0.5));
        }
        a.ui.row = 4;
        a.ui.put(&a.g, id("wheel"), b, Act::Tell(0)).first = true;
        // The colours on the wheel, with a line to each.
        let l = self.colours();
        let spot = |s: &Wheel, turn: f32| {
            let (sin, cos) = (s.h + turn).to_radians().sin_cos();
            (b.cx() + sin * s.s * d / 2.0, b.cy() - cos * s.s * d / 2.0)
        };
        for (i, x) in rule.3.iter().enumerate().rev() {
            if x.1 < 1.0 || x.2 < 1.0 {
                continue;
            }
            let (px, py) = spot(self, x.0);
            a.g.line(b.cx(), b.cy(), px, py, 2.0 * u, white(0.8));
            let size = if i == 0 || x.0 == 0.0 { 15.0 } else { 11.0 } * u;
            a.g.dot(px, py + 1.5 * u, size + 3.0 * u, night(0.4));
            a.g.dot(px, py, size + 2.5 * u, white(1.0));
            a.g.dot(px, py, size, paint_of(l[i]));
        }
        if a.ui.is(id("wheel")) && a.ui.keys {
            a.g.ring(b.cx(), b.cy(), d / 2.0 + 7.0 * u, 2.5 * a.px(), white(1.0));
        }
        // How bright, and which wheel.
        let sy = b.bottom() + 22.0 * u;
        self.sliders.begin();
        a.ui.row = 5;
        let half = d * 0.52;
        self.sliders.draw(
            a,
            id("wheel bright"),
            (b.x, sy, half),
            Slide { label: "Brightness", said: &format!("{:.0} %", self.v * 100.0), value: self.v, step: 0.02, ..Default::default() },
        );
        let kinds: Vec<Choice> =
            vec![(None, "Paint".into(), self.painter, Act::Tell(4)), (None, "Screen".into(), !self.painter, Act::Tell(5))];
        a.choices("wheel kind", b.x + half + 26.0 * u, sy + 8.0 * u, d - half + 40.0 * u, &kinds);
        // The five colours, large.
        let x = b.right() + 54.0 * u;
        let rw = w - edge - x;
        let gap = 12.0 * u;
        let ch = ((bottom - top - gap * 4.0) / 5.0).min(130.0 * u);
        for (i, c) in l.iter().enumerate() {
            let key = swatch(i);
            let q = r(x, top + i as f32 * (ch + gap), rw, ch);
            a.ui.row = 4 + i as u32;
            a.ui.put(&a.g, key, q, Act::Tell(20 + i as u32));
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let q2 = r(q.x + 8.0 * u * hot, q.y, q.w - 8.0 * u * hot, q.h);
            a.g.block(q2, 16.0 * u, paint_of(*c));
            let ink = ink_on(*c);
            let size = a.m(15.0, 21.0);
            a.g.text(&name(*c), q2.x + 24.0 * u, q2.cy() - size * 1.36, font(size).weight(650), rw * 0.6, ink);
            let soft = [ink[0], ink[1], ink[2], 0.78];
            a.g.text(&hex(*c), q2.x + 24.0 * u, q2.cy() + size * 0.1, font(size * 0.82).mono(), rw * 0.5, soft);
            // Whether white or black words can be read on it.
            let best = contrast(*c, [255, 255, 255]).max(contrast(*c, [0, 0, 0]));
            let say = format!(
                "{} words, {best:.1} : 1",
                if contrast(*c, [255, 255, 255]) >= contrast(*c, [0, 0, 0]) { "White" } else { "Black" }
            );
            a.g.text(&say, q2.x, q2.cy() - size * 0.56, font(size * 0.78).right(), q2.w - 24.0 * u, soft);
            a.ring(key, q2, 16.0 * u);
        }
        if a.top_view_is_drawn() {
            a.draw_hints(&self.hints(a));
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            0 => {
                let c = hex(self.colours()[if self.rule == 1 { 2 } else { 0 }]);
                a.copy_text(&c, &c);
            }
            1 => self.keep(a),
            2 => {
                self.keep(a);
                a.toasts.take_back();
                a.open_palette(0);
            }
            3 => a.pick_colour(),
            4 | 5 if self.painter != (n == 4) => {
                // The colour stays, and only its place changes.
                let h = self.hue(self.h);
                self.painter = n == 4;
                self.h = if self.painter { bend(h, true) } else { h };
                a.sound(Sound::Choose);
            }
            10..=15 => {
                self.rule = n as usize - 10;
                a.sound(Sound::Choose);
            }
            30..=39 => {
                if let Some(c) = a.s.picked.get(n as usize - 30).and_then(|p| crate::colours::parse(p)) {
                    let (h, s, v) = hsv(c);
                    (self.h, self.s, self.v) = (if self.painter { bend(h, true) } else { h }, s, v.max(0.05));
                    a.sound(Sound::Choose);
                }
            }
            20..=24 => {
                let c = hex(self.colours()[n as usize - 20]);
                a.copy_text(&c, &c);
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain() && p.key == Key::Char('x') {
            self.keep(a);
            return true;
        }
        if let Some((_, v)) = self.sliders.key(a, p) {
            self.v = v.max(0.05);
            return true;
        }
        if p.plain() && a.ui.is(id("wheel")) {
            match p.key {
                Key::Left => self.h = (self.h - 5.0).rem_euclid(360.0),
                Key::Right => self.h = (self.h + 5.0).rem_euclid(360.0),
                Key::Up if self.s < 1.0 => self.s = (self.s + 0.05).min(1.0),
                Key::Down if self.s > 0.05 => self.s = (self.s - 0.05).max(0.0),
                _ => return false,
            }
            a.sound(Sound::Move);
            return true;
        }
        false
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.v = (self.v - dy * 0.03).within(0.05, 1.0);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) if (x - self.place.cx()).hypot(y - self.place.cy()) <= self.place.w / 2.0 => {
                self.held = true;
                self.pull(x, y);
                a.ui.set(id("wheel"));
                return true;
            }
            Mouse::Move(x, y) if self.held => {
                self.pull(x, y);
                return true;
            }
            Mouse::Up(..) if self.held => {
                self.held = false;
                return true;
            }
            _ => {}
        }
        if let Some((_, v)) = self.sliders.mouse(a, m) {
            self.v = v.max(0.05);
            return true;
        }
        self.sliders.holds()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colours_there_and_back() {
        for c in [[224u8, 90, 71], [10, 200, 90], [0, 0, 255], [128, 128, 128], [255, 255, 0]] {
            let (h, s, v) = hsv(c);
            assert_eq!(from_hsv(h, s, v), c);
        }
        for h in [0.0, 30.0, 77.0, 180.0, 245.0, 359.0] {
            assert!((bend(bend(h, true), false) - h).abs() < 0.01);
        }
    }
    #[test]
    fn a_painter_puts_green_opposite_red() {
        // Red and green, blue and orange, yellow and violet.
        let of = |h: f32| hsv(from_hsv(bend(h, false), 1.0, 1.0)).0;
        assert!((of(180.0) - 126.0).abs() < 1.0);
        assert!((of(240.0 + 180.0) - 32.0).abs() < 1.0);
        assert!((of(120.0 + 180.0) - 280.0).abs() < 1.0);
    }
}
