//! Sheets to draw on: grids, guides, frames and textures, made to size and kept as pictures in your notes.
use crate::{
    app::*,
    boxes::Form,
    design::read_for,
    gfx::*,
    pages::*,
    paintshop,
    pics::{Px, bare, png},
    sounds::Sound,
    ui::*,
};
use std::rc::Rc;

const PICK: u32 = 100;
const KEEP: u32 = 1;
const LESS: u32 = 2;
const MORE: u32 = 3;
const PAPER: u32 = 4;
const TURN: u32 = 5;
const VARIANT: u32 = 6;
const MOTIF: u32 = 7;
const COLOURS: u32 = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Perspective,
    Isometric,
    Guides,
    Thumbnails,
    Storyboard,
    Hex,
    Lettering,
    Frames,
    Dots,
    Gradient,
    Noise,
    Pattern,
    Swatches,
}
pub const SHEETS: [(Kind, &str, &str); 13] = [
    (Kind::Perspective, "Perspective grids", "One, two or three points to paint over."),
    (Kind::Isometric, "Isometric grid", "A clean isometric sheet."),
    (Kind::Guides, "Composition guides", "Thirds, golden spiral and diagonals, on clear."),
    (Kind::Thumbnails, "Thumbnail sheet", "Small numbered frames for quick sketches."),
    (Kind::Storyboard, "Storyboard sheet", "Frames with lines for notes."),
    (Kind::Hex, "Hex map paper", "A hex grid for maps."),
    (Kind::Lettering, "Lettering guides", "Ascender, x-height and slant lines."),
    (Kind::Frames, "App screen frames", "Phone and laptop outlines for interfaces."),
    (Kind::Dots, "Dot grid", "Dotted paper."),
    (Kind::Gradient, "Gradient maker", "A smooth blend between colours."),
    (Kind::Noise, "Noise textures", "Paper grain, film grain and speckle."),
    (Kind::Pattern, "Pattern maker", "A motif repeated: grid, brick or half-drop."),
    (Kind::Swatches, "Swatch card", "Your colours on a card with their codes."),
];
fn variants(k: Kind) -> &'static [&'static str] {
    match k {
        Kind::Perspective => &["Two point", "One point", "Three point"],
        Kind::Guides => &["Thirds", "Golden spiral", "Diagonals"],
        Kind::Thumbnails => &["16 : 9", "Square", "4 : 5"],
        Kind::Gradient => &["Downwards", "Across", "Diagonal", "Round"],
        Kind::Noise => &["Paper grain", "Film grain", "Speckle"],
        Kind::Pattern => &["Grid", "Brick", "Half-drop"],
        _ => &[],
    }
}
/// What's chosen for a sheet.
#[derive(Clone, Debug)]
pub struct Made {
    pub kind: Kind,
    pub variant: usize,
    /// Spacing in millimetres.
    pub gap: f32,
    pub a3: bool,
    pub upright: bool,
    pub colours: Vec<[u8; 3]>,
}
impl Made {
    pub fn new(kind: Kind) -> Made {
        let gap = match kind {
            Kind::Dots => 5.0,
            Kind::Hex => 10.0,
            Kind::Lettering => 8.0,
            Kind::Pattern => 30.0,
            _ => 10.0,
        };
        Made {
            kind,
            variant: 0,
            gap,
            a3: false,
            upright: kind == Kind::Lettering || kind == Kind::Dots,
            colours: vec![[36, 52, 94], [232, 119, 90], [245, 214, 150]],
        }
    }
    /// The size in pixels, at 150 dots per inch.
    pub fn size(&self) -> (u32, u32) {
        let (s, l) = if self.a3 { (1754, 2480) } else { (1240, 1754) };
        if self.upright { (s, l) } else { (l, s) }
    }
}
/// Colours from text such as "#24345e, e8775a".
pub fn hexes(t: &str) -> Vec<[u8; 3]> {
    t.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| w.len() == 6)
        .filter_map(|w| u32::from_str_radix(w, 16).ok())
        .map(|v| [(v >> 16) as u8, (v >> 8) as u8, v as u8])
        .take(12)
        .collect()
}
fn col(c: [u8; 3]) -> Colour {
    rgba(c[0], c[1], c[2], 1.0)
}
/// A cheap, even scatter: the same numbers every time.
fn scatter(i: u64) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    (x % 100_000) as f32 / 100_000.0
}
/// The part of a line that lies on the sheet. The rest would take just as long to draw, and nobody sees it.
fn on_sheet(a: (f32, f32), b: (f32, f32), (w, h): (f32, f32)) -> Option<((f32, f32), (f32, f32))> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let (mut from, mut to) = (0.0f32, 1.0f32);
    for (step, room) in [(-dx, a.0 + 4.0), (dx, w + 4.0 - a.0), (-dy, a.1 + 4.0), (dy, h + 4.0 - a.1)] {
        if step == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if step < 0.0 {
            from = from.max(room / step);
        } else {
            to = to.min(room / step);
        }
    }
    (from < to).then(|| ((a.0 + dx * from, a.1 + dy * from), (a.0 + dx * to, a.1 + dy * to)))
}
fn draw(g: &mut Gfx, m: &Made, motif: Option<&Rc<Pic>>) {
    let (w, h) = m.size();
    let (w, h) = (w as f32, h as f32);
    let mm = 150.0 / 25.4;
    let gap = (m.gap * mm).max(6.0);
    let pale = rgba(150, 170, 200, 1.0);
    let ink = rgba(60, 70, 96, 1.0);
    let margin = 10.0 * mm;
    let across = |g: &Gfx, a: (f32, f32), b: (f32, f32), thick: f32, c: Colour| {
        if let Some((a, b)) = on_sheet(a, b, (w, h)) {
            g.line(a.0, a.1, b.0, b.1, thick, c);
        }
    };
    match m.kind {
        Kind::Perspective => {
            let hy = h * 0.45;
            let points: Vec<(f32, f32)> = match m.variant {
                1 => vec![(w / 2.0, hy)],
                2 => vec![(-w * 0.35, hy), (w * 1.35, hy), (w / 2.0, h * 2.4)],
                _ => vec![(-w * 0.25, hy), (w * 1.25, hy)],
            };
            for (k, &(px, py)) in points.iter().enumerate() {
                let tint = [rgba(190, 110, 110, 0.8), rgba(90, 140, 190, 0.8), rgba(110, 160, 110, 0.8)][k % 3];
                for i in 0..72 {
                    let a = i as f32 / 72.0 * std::f32::consts::TAU;
                    across(g, (px, py), (px + a.cos() * w * 4.0, py + a.sin() * w * 4.0), 1.2, tint);
                }
            }
            if m.variant != 2 {
                let mut x = margin;
                while x < w - margin {
                    g.line(x, 0.0, x, h, 0.8, rgba(150, 170, 200, 0.4));
                    x += gap * 4.0;
                }
            }
            g.line(0.0, hy, w, hy, 3.0, ink);
        }
        Kind::Isometric => {
            let slope = (30f32).to_radians().tan();
            let mut x = 0.0;
            while x <= w {
                g.line(x, 0.0, x, h, 1.0, pale);
                x += gap * (30f32).to_radians().cos();
            }
            let mut y = -w * slope;
            while y <= h + w * slope {
                across(g, (0.0, y), (w, y + w * slope), 1.0, pale);
                across(g, (0.0, y), (w, y - w * slope), 1.0, pale);
                y += gap;
            }
        }
        Kind::Guides => {
            let line = rgba(255, 255, 255, 1.0);
            match m.variant {
                1 => {
                    // Golden rectangles, one inside the next, with a quarter circle in each.
                    let (mut x, mut y, mut cw, mut ch) = (0.0, 0.0, w, h);
                    for i in 0..9 {
                        let s = cw.min(ch);
                        let (sx, sy) = match i % 4 {
                            0 => (x, y),
                            1 => (x, y),
                            2 => (x + cw - s, y),
                            _ => (x, y + ch - s),
                        };
                        g.frame(r(sx, sy, s, s), 0.0, 2.0, line);
                        let (cx, cy) = match i % 4 {
                            0 => (sx + s, sy + s),
                            1 => (sx, sy + s),
                            2 => (sx, sy),
                            _ => (sx + s, sy),
                        };
                        let from = std::f32::consts::PI * [1.0, 1.5, 0.0, 0.5][i % 4];
                        let mut last = (cx + from.cos() * s, cy + from.sin() * s);
                        for k in 1..=30 {
                            let a = from + k as f32 / 30.0 * std::f32::consts::FRAC_PI_2;
                            let p = (cx + a.cos() * s, cy + a.sin() * s);
                            g.line(last.0, last.1, p.0, p.1, 4.0, line);
                            last = p;
                        }
                        match i % 4 {
                            0 => (x, cw) = (x + s, cw - s),
                            1 => (y, ch) = (y + s, ch - s),
                            2 => cw -= s,
                            _ => ch -= s,
                        }
                        if cw < 4.0 || ch < 4.0 {
                            break;
                        }
                    }
                }
                2 => {
                    g.line(0.0, 0.0, w, h, 3.0, line);
                    g.line(w, 0.0, 0.0, h, 3.0, line);
                    let s = w.min(h);
                    for (a, b, c, d) in [(0.0, 0.0, s, s), (w, 0.0, w - s, s), (0.0, h, s, h - s), (w, h, w - s, h - s)] {
                        g.line(a, b, c, d, 2.0, line);
                    }
                }
                _ => {
                    for i in 1..3 {
                        let (x, y) = (w * i as f32 / 3.0, h * i as f32 / 3.0);
                        g.line(x, 0.0, x, h, 3.0, line);
                        g.line(0.0, y, w, y, 3.0, line);
                    }
                }
            }
        }
        Kind::Thumbnails | Kind::Storyboard => {
            let story = m.kind == Kind::Storyboard;
            let ratio = if story { 16.0 / 9.0 } else { [16.0 / 9.0, 1.0, 0.8][m.variant % 3] };
            let cols = if w > h { 4 } else { 3 };
            let cw = (w - margin * (cols + 1) as f32) / cols as f32;
            let ch = cw / ratio;
            let under = if story { 24.0 * mm } else { 5.0 * mm };
            let rows = ((h - margin) / (ch + under + margin * 0.5)).floor().max(1.0) as usize;
            for row in 0..rows {
                for c in 0..cols {
                    let x = margin + c as f32 * (cw + margin);
                    let y = margin + row as f32 * (ch + under + margin * 0.5);
                    g.frame(r(x, y, cw, ch), 4.0, 2.0, ink);
                    g.text(&format!("{}", row * cols + c + 1), x, y + ch + 4.0, font(20.0).digits(), 60.0, pale);
                    if story {
                        for k in 1..4 {
                            let ly = y + ch + k as f32 * 6.0 * mm + 8.0;
                            g.line(x + 36.0, ly, x + cw, ly, 1.0, pale);
                        }
                    }
                }
            }
        }
        Kind::Hex => {
            let s = gap / 3f32.sqrt();
            let mut col_n = 0;
            let mut x = margin + s;
            while x + s < w - margin {
                let mut y = margin + gap / 2.0 + if col_n % 2 == 1 { gap / 2.0 } else { 0.0 };
                while y + gap / 2.0 < h - margin {
                    let pts: Vec<(f32, f32)> = (0..6)
                        .map(|k| {
                            let a = k as f32 * std::f32::consts::FRAC_PI_3;
                            (x + s * a.cos(), y + s * a.sin())
                        })
                        .collect();
                    for k in 0..6 {
                        g.line(pts[k].0, pts[k].1, pts[(k + 1) % 6].0, pts[(k + 1) % 6].1, 1.2, pale);
                    }
                    y += gap;
                }
                x += 1.5 * s;
                col_n += 1;
            }
        }
        Kind::Lettering => {
            let x_height = gap;
            let unit = x_height * 3.0;
            let mut y = margin;
            while y + unit < h - margin {
                g.line(margin, y, w - margin, y, 1.0, pale);
                g.line(margin, y + x_height, w - margin, y + x_height, 1.6, pale);
                g.line(margin, y + 2.0 * x_height, w - margin, y + 2.0 * x_height, 2.6, ink);
                g.line(margin, y + unit, w - margin, y + unit, 1.0, pale);
                y += unit + x_height * 0.8;
            }
            // Slant at 55 degrees from the line, as italic hands use.
            let lean = (h - 2.0 * margin) / (55f32).to_radians().tan();
            let mut x = margin - lean;
            while x < w - margin {
                let (x0, x1) = (x, x + lean);
                let clip = |px: f32| px.clamp(margin, w - margin);
                if x1 > margin && x0 < w - margin {
                    let y_at = |px: f32| h - margin - (px - x0) * (55f32).to_radians().tan();
                    g.line(clip(x0), y_at(clip(x0)), clip(x1), y_at(clip(x1)), 0.7, rgba(150, 170, 200, 0.6));
                }
                x += gap * 3.0;
            }
        }
        Kind::Frames => {
            let phone = (w * 0.14, w * 0.14 * 19.5 / 9.0);
            for i in 0..4 {
                let x = margin * 2.0 + i as f32 * (phone.0 + margin * 2.0);
                g.frame(r(x, margin * 2.0, phone.0, phone.1), 30.0, 3.0, ink);
                g.block(r(x + phone.0 / 2.0 - 34.0, margin * 2.0 + 14.0, 68.0, 14.0), 7.0, pale);
            }
            let top = margin * 3.0 + phone.1;
            let lw = (w - margin * 6.0) / 2.0;
            let lh = (lw * 10.0 / 16.0).min(h - top - margin * 2.0);
            for i in 0..2 {
                let x = margin * 2.0 + i as f32 * (lw + margin * 2.0);
                g.frame(r(x, top, lw, lh), 14.0, 3.0, ink);
                g.line(x - 10.0, top + lh + 12.0, x + lw + 10.0, top + lh + 12.0, 6.0, ink);
            }
        }
        Kind::Dots => {
            let mut y = margin;
            while y <= h - margin {
                let mut x = margin;
                while x <= w - margin {
                    g.dot(x, y, 1.8, pale);
                    x += gap;
                }
                y += gap;
            }
        }
        Kind::Gradient => {
            let steps = 240;
            let cs = &m.colours;
            let at = |t: f32| {
                let n = cs.len().max(2) - 1;
                let k = (t.clamp(0.0, 1.0) * n as f32).min(n as f32 - 0.0001);
                let (i, f) = (k.floor() as usize, k.fract());
                let (a, b) = (cs[i.min(cs.len() - 1)], cs[(i + 1).min(cs.len() - 1)]);
                let mix = |k: usize| (a[k] as f32 * (1.0 - f) + b[k] as f32 * f) as u8;
                col([mix(0), mix(1), mix(2)])
            };
            match m.variant {
                1 => (0..steps).for_each(|i| {
                    g.block(r(w * i as f32 / steps as f32, 0.0, w / steps as f32 + 1.5, h), 0.0, at(i as f32 / steps as f32))
                }),
                2 => {
                    let d = w + h;
                    for i in 0..steps * 2 {
                        let t = i as f32 / (steps * 2) as f32;
                        g.line(d * t, -10.0, d * t - h - 20.0, h + 10.0, d / (steps * 2) as f32 * 1.6, at(t));
                    }
                }
                3 => {
                    g.block(r(0.0, 0.0, w, h), 0.0, at(1.0));
                    let far = (w * w + h * h).sqrt() / 2.0;
                    for i in (0..steps).rev() {
                        g.dot(w / 2.0, h / 2.0, far * (i + 1) as f32 / steps as f32, at(i as f32 / steps as f32));
                    }
                }
                _ => (0..steps).for_each(|i| {
                    g.block(r(0.0, h * i as f32 / steps as f32, w, h / steps as f32 + 1.5), 0.0, at(i as f32 / steps as f32))
                }),
            }
        }
        // Noise is made point by point afterwards.
        Kind::Noise => {}
        Kind::Pattern => {
            let cell = gap;
            let cols = (w / cell).ceil() as i32 + 2;
            let rows = (h / cell).ceil() as i32 + 2;
            for row in -1..rows {
                for c in -1..cols {
                    let (mut x, mut y) = (c as f32 * cell, row as f32 * cell);
                    match m.variant {
                        1 if row % 2 != 0 => x += cell / 2.0,
                        2 if c % 2 != 0 => y += cell / 2.0,
                        _ => {}
                    }
                    let box_ = r(x + cell * 0.06, y + cell * 0.06, cell * 0.88, cell * 0.88);
                    match motif {
                        Some(p) => {
                            g.whole(p, box_, 1.0, (0.5, 0.5));
                        }
                        None => {
                            let c1 = m.colours.first().copied().unwrap_or([40, 40, 60]);
                            let c2 = m.colours.get(1).copied().unwrap_or([200, 100, 80]);
                            g.dot(box_.cx(), box_.cy(), box_.w * 0.3, col(c1));
                            g.ring(box_.cx(), box_.cy(), box_.w * 0.42, box_.w * 0.05, col(c2));
                        }
                    }
                }
            }
        }
        Kind::Swatches => {
            let n = m.colours.len().max(1);
            let cols = if w > h { n.min(6) } else { n.min(3) };
            let rows = n.div_ceil(cols);
            let cw = (w - margin * (cols + 1) as f32) / cols as f32;
            let ch = (h - margin * (rows + 1) as f32) / rows as f32;
            for (i, &c) in m.colours.iter().enumerate() {
                let x = margin + (i % cols) as f32 * (cw + margin);
                let y = margin + (i / cols) as f32 * (ch + margin);
                g.block(r(x, y, cw, ch - 80.0), 18.0, col(c));
                let code = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
                g.text(&code, x, y + ch - 70.0, font(30.0).bold().digits(), cw, ink);
                g.text(&format!("RGB {} {} {}", c[0], c[1], c[2]), x, y + ch - 32.0, font(20.0).digits(), cw, pale);
            }
        }
    }
}
/// What's done to the pixels afterwards: grain, or guides on a clear ground.
pub fn finish(px: &mut [u8], m: &Made) {
    match m.kind {
        Kind::Noise => {
            let wide = m.size().0 as usize;
            crate::base::by_rows(px, wide * 4, |y, row| {
                for (x, p) in row.chunks_exact_mut(4).enumerate() {
                    let i = y * wide + x;
                    let n = scatter(i as u64);
                    let v = match m.variant {
                        1 => 128.0 + (n - 0.5) * 90.0,
                        2 => {
                            if n > 0.992 {
                                40.0
                            } else {
                                246.0
                            }
                        }
                        _ => 240.0 + (scatter((i / 2) as u64 + 7) - 0.5) * 18.0 + (n - 0.5) * 10.0,
                    };
                    let v = v.clamp(0.0, 255.0) as u8;
                    p.copy_from_slice(&[v, v, v, 255]);
                }
            });
        }
        Kind::Guides => {
            // White on black becomes white on nothing.
            for p in px.chunks_exact_mut(4) {
                let a = p[1];
                p.copy_from_slice(&[a, a, a, a]);
            }
        }
        _ => {}
    }
}
pub struct SheetsPage {
    m: Made,
    motif: Option<Rc<Pic>>,
    made: Option<Rc<Pic>>,
    body: Body,
}
/// What's behind guides while you look at them. They're kept on nothing.
const DARK: Colour = rgba(40, 46, 64, 1.0);
impl SheetsPage {
    pub fn new(a: &mut App, which: Option<&str>) -> SheetsPage {
        let kind = which.and_then(|w| SHEETS.iter().find(|s| s.1 == w)).map_or(Kind::Perspective, |s| s.0);
        let mut p = SheetsPage { m: Made::new(kind), motif: None, made: None, body: Default::default() };
        p.make(a);
        p
    }
    fn make(&mut self, a: &mut App) {
        let (w, h) = self.m.size();
        if self.m.kind == Kind::Noise {
            let mut px = vec![0; (w * h * 4) as usize];
            finish(&mut px, &self.m);
            self.made = bare(&a.g, &Px { px, w, h });
            return;
        }
        let ground = if self.m.kind == Kind::Guides { DARK } else { [1.0, 1.0, 1.0, 1.0] };
        let Ok(s) = a.g.paint_begin(w, h, ground) else { return a.toasts.problem("The sheet couldn't be made.") };
        draw(&mut a.g, &self.m, self.motif.as_ref());
        match a.g.paint_shown(s) {
            Ok(p) => self.made = Some(Rc::new(p)),
            Err(e) => a.toasts.problem(format!("The sheet couldn't be made: {e}")),
        }
    }
    /// The finished sheet, to be kept.
    fn pixels(&self, a: &mut App) -> Option<Px> {
        let (w, h) = self.m.size();
        let px = if self.m.kind == Kind::Guides {
            let s = a.g.paint_begin(w, h, [0.0, 0.0, 0.0, 1.0]).ok()?;
            draw(&mut a.g, &self.m, self.motif.as_ref());
            a.g.paint_end(s).ok()?
        } else {
            a.g.pixels_of(self.made.as_ref()?).ok()?
        };
        Some(Px { px, w, h })
    }
}
impl View for SheetsPage {
    fn name(&self) -> &'static str {
        "sheets"
    }
    fn state(&self) -> String {
        format!("{:?} {} {} {}x{}", self.m.kind, self.m.variant, self.m.gap, self.m.size().0, self.m.size().1)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if self.m.kind != Kind::Pattern {
            return false;
        }
        if let Some(p) = paths.first() {
            read_for(a, self, p, 600, |v, a, _, art| match art {
                Some(art) => {
                    v.motif = paintshop::shown(a, &art);
                    v.make(a);
                }
                None => a.toasts.problem("That file can't be read as a picture."),
            });
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut buttons = vec![(Some("download"), "Keep".to_string(), Act::Tell(KEEP))];
        match self.m.kind {
            Kind::Pattern => buttons.push((Some("image-plus"), "Motif".to_string(), Act::Tell(MOTIF))),
            Kind::Gradient | Kind::Swatches => buttons.push((Some("palette"), "Colours".to_string(), Act::Tell(COLOURS))),
            _ => {}
        }
        let about = SHEETS.iter().find(|s| s.0 == self.m.kind).map_or("", |s| s.2);
        let y = a.page_head("Sheets to draw on", about, buttons);
        let wide = w - edge * 2.0;
        let names: Vec<String> = SHEETS.iter().map(|s| s.1.to_string()).collect();
        let on = SHEETS.iter().position(|s| s.0 == self.m.kind).unwrap_or(0);
        let mut y = crate::lore::pages::chips(a, "sheet", edge, y, wide, &names, on, PICK, 3);
        a.ui.fallback = id(("page button", 0));
        // The choices for this sheet, in one row.
        let mut x = edge;
        let bh = a.m(36.0, 48.0);
        let mut choices: Vec<(u32, String)> = vec![];
        if !variants(self.m.kind).is_empty() {
            choices.push((VARIANT, variants(self.m.kind)[self.m.variant % variants(self.m.kind).len()].to_string()));
        }
        if !matches!(self.m.kind, Kind::Guides | Kind::Gradient | Kind::Noise | Kind::Swatches | Kind::Frames) {
            choices.push((LESS, "−".into()));
            choices.push((MORE, format!("+  {} mm", self.m.gap)));
        }
        choices.push((PAPER, if self.m.a3 { "A3".into() } else { "A4".into() }));
        choices.push((TURN, if self.m.upright { "Upright".into() } else { "Sideways".into() }));
        a.ui.row = 10;
        for (what, label) in choices {
            let bw = a.pill_width(&label, false);
            a.small(id(("sheet choice", what)), r(x, y, bw, bh), &label, None, false, Act::Tell(what));
            x += bw + 10.0 * u;
        }
        y += bh + 16.0 * u;
        if let Some(pic) = &self.made {
            let room = r(edge, y, wide, (h - y - 70.0 * u).max(120.0));
            if self.m.kind == Kind::Guides {
                a.g.block(room, 10.0 * u, DARK);
            }
            let shown = a.g.whole(pic, room.grow(-10.0 * u), 1.0, (0.5, 0.0));
            a.g.frame(shown, 4.0 * u, 1.0, white(0.25));
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, k: u32) {
        match k {
            KEEP => {
                let Some(mut px) = self.pixels(a) else { return a.toasts.problem("The sheet couldn't be made.") };
                let name = SHEETS.iter().find(|s| s.0 == self.m.kind).map_or("Sheet", |s| s.1);
                let guides = (self.m.kind == Kind::Guides).then(|| self.m.clone());
                paintshop::keep_aside(
                    a,
                    "Sheets",
                    move || {
                        if let Some(m) = guides {
                            finish(&mut px.px, &m);
                        }
                        vec![(name.into(), "png", png(&px))]
                    },
                    paintshop::kept_all,
                );
            }
            LESS | MORE => {
                let step = if self.m.gap < 10.0 || (self.m.gap == 10.0 && k == LESS) { 1.0 } else { 5.0 };
                self.m.gap = (self.m.gap + if k == MORE { step } else { -step }).clamp(3.0, 120.0);
                self.make(a);
                a.sound(Sound::Tick);
            }
            PAPER => {
                self.m.a3 = !self.m.a3;
                self.make(a);
                a.sound(Sound::Tick);
            }
            TURN => {
                self.m.upright = !self.m.upright;
                self.make(a);
                a.sound(Sound::Tick);
            }
            VARIANT => {
                self.m.variant = (self.m.variant + 1) % variants(self.m.kind).len().max(1);
                self.make(a);
                a.sound(Sound::Tick);
            }
            MOTIF => {
                if let Some(f) = a.os.choose("Choose a motif", false, &[paintshop::PICTURES], false, None).into_iter().next() {
                    self.dropped(a, &[f]);
                }
            }
            COLOURS => {
                let now = self.m.colours.iter().map(|c| format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])).collect::<Vec<_>>().join(" ");
                a.open(
                    Form::new("sheet colours", "Colours", "Use them")
                        .icon("palette")
                        .fill("Hex codes, such as #24345e #e8775a", &now, 2)
                        .save(|a, f| {
                            let c = hexes(f.text(0));
                            if c.is_empty() {
                                return Err("Write at least one code like #24345e.".into());
                            }
                            a.with_view::<SheetsPage, _>(|p, a| {
                                p.m.colours = c.clone();
                                p.make(a);
                            });
                            Ok(())
                        }),
                );
            }
            k if k >= PICK => {
                let kind = SHEETS[(k - PICK) as usize % SHEETS.len()].0;
                let colours = self.m.colours.clone();
                self.m = Made::new(kind);
                self.m.colours = colours;
                self.make(a);
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sheets_have_their_sizes_and_codes() {
        let mut m = Made::new(Kind::Dots);
        assert_eq!(m.size(), (1240, 1754));
        m.a3 = true;
        m.upright = false;
        assert_eq!(m.size(), (2480, 1754));
        assert_eq!(hexes("#24345e, e8775a zz"), vec![[36, 52, 94], [232, 119, 90]]);
        let all = (100.0, 50.0);
        assert_eq!(on_sheet((-50.0, 20.0), (150.0, 20.0), all), Some(((-4.0, 20.0), (104.0, 20.0))));
        assert_eq!(on_sheet((10.0, 10.0), (20.0, 30.0), all), Some(((10.0, 10.0), (20.0, 30.0))));
        assert_eq!(on_sheet((-50.0, 20.0), (-10.0, 40.0), all), None);
        assert_eq!(on_sheet((-9.0, 0.0), (-9.0, 50.0), all), None);
        let mut px = vec![255u8, 255, 255, 255, 0, 0, 0, 255];
        finish(&mut px, &Made::new(Kind::Guides));
        assert_eq!(px, [255, 255, 255, 255, 0, 0, 0, 0]);
    }
}
