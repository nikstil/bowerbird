//! Looking at a picture the way a designer does: mirrored, in greys, with squinted eyes, through other people's eyes or with a grid over it.
//! Also its colours one by one, and whether words on it can be read.
use crate::base::Within;
use crate::{app::*, colours::*, gfx::*, pics::*, ui::*};
use std::hash::{DefaultHasher, Hash, Hasher};
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows::core::*;
use windows_numerics::Matrix3x2;

/// Which colours the eye can tell apart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Sight {
    #[default]
    All,
    NoGreen,
    NoRed,
    NoBlue,
}
impl Sight {
    const EACH: [Sight; 4] = [Sight::All, Sight::NoGreen, Sight::NoRed, Sight::NoBlue];
    fn next(self) -> Sight {
        Sight::EACH[(self as usize + 1) % 4]
    }
    pub fn said(self) -> &'static str {
        match self {
            Sight::All => "With other eyes",
            Sight::NoGreen => "Without green",
            Sight::NoRed => "Without red",
            Sight::NoBlue => "Without blue",
        }
    }
    /// What becomes of red, green and blue light, after Machado, Oliveira and Fernandes (2009).
    fn matrix(self) -> Option<[[f32; 3]; 3]> {
        match self {
            Sight::All => None,
            Sight::NoRed => Some([[0.152286, 1.052583, -0.204868], [0.114503, 0.786281, 0.099216], [-0.003882, -0.048116, 1.051998]]),
            Sight::NoGreen => Some([[0.367322, 0.860646, -0.227968], [0.280085, 0.672501, 0.047413], [-0.011820, 0.042940, 0.968881]]),
            Sight::NoBlue => Some([[1.255528, -0.076749, -0.178779], [-0.078411, 0.930809, 0.147602], [0.004733, 0.691367, 0.303900]]),
        }
    }
}

/// Lines over a picture, to check how it's built or to copy it by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Grid {
    #[default]
    None,
    Thirds,
    Golden,
    Spiral,
    Centre,
    Columns,
    Squares,
}
impl Grid {
    const EACH: [Grid; 7] = [Grid::None, Grid::Thirds, Grid::Golden, Grid::Spiral, Grid::Centre, Grid::Columns, Grid::Squares];
    fn next(self) -> Grid {
        Grid::EACH[(self as usize + 1) % Grid::EACH.len()]
    }
    pub fn said(self) -> &'static str {
        match self {
            Grid::None => "Grid",
            Grid::Thirds => "Thirds",
            Grid::Golden => "Golden section",
            Grid::Spiral => "Golden spiral",
            Grid::Centre => "Centre",
            Grid::Columns => "12 columns",
            Grid::Squares => "Squares",
        }
    }
}

/// How a picture is looked at.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eye {
    pub flip: bool,
    pub grey: bool,
    pub squint: bool,
    pub sight: Sight,
    pub grid: Grid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Mirror,
    Grey,
    Squint,
    Sight,
    Grid,
    Pick,
    Read,
    Top,
    Back,
    Next,
    Trace,
}
impl Tool {
    pub fn icon(self) -> &'static str {
        match self {
            Tool::Mirror => "flip-horizontal-2",
            Tool::Grey => "contrast",
            Tool::Squint => "droplets",
            Tool::Sight => "glasses",
            Tool::Grid => "grid-3x3",
            Tool::Pick => "pipette",
            Tool::Read => "case-sensitive",
            Tool::Top => "picture-in-picture",
            Tool::Back => "chevron-left",
            Tool::Next => "chevron-right",
            Tool::Trace => "layers",
        }
    }
}
impl Eye {
    /// The picture's own colours and sharpness.
    pub fn plain(&self) -> bool {
        !self.grey && !self.squint && self.sight == Sight::All
    }
    pub fn on(&self, t: Tool) -> bool {
        match t {
            Tool::Mirror => self.flip,
            Tool::Grey => self.grey,
            Tool::Squint => self.squint,
            Tool::Sight => self.sight != Sight::All,
            Tool::Grid => self.grid != Grid::None,
            _ => false,
        }
    }
    pub fn label(&self, t: Tool) -> &'static str {
        match t {
            Tool::Mirror => "Mirror",
            Tool::Grey => "Grey",
            Tool::Squint => "Squint",
            Tool::Sight => self.sight.said(),
            Tool::Grid => self.grid.said(),
            Tool::Pick => "Pick a colour",
            Tool::Read => "Is it readable?",
            Tool::Top => "Keep it on top",
            Tool::Back => "The one before",
            Tool::Next => "The next one",
            Tool::Trace => "Trace over it",
        }
    }
    /// Turns one of its own tools on, off or further. Returns false for the others.
    pub fn press(&mut self, t: Tool) -> bool {
        match t {
            Tool::Mirror => self.flip = !self.flip,
            Tool::Grey => self.grey = !self.grey,
            Tool::Squint => self.squint = !self.squint,
            Tool::Sight => self.sight = self.sight.next(),
            Tool::Grid => self.grid = self.grid.next(),
            _ => return false,
        }
        true
    }
}

/// The effects for the picture that's looked at, kept until it's another one.
pub struct Through {
    key: u64,
    image: ID2D1Image,
    blur: Option<ID2D1Effect>,
}
fn set(e: &ID2D1Effect, n: i32, kind: D2D1_PROPERTY_TYPE, bytes: &[u8]) -> Result<()> {
    unsafe { e.SetValue(n as u32, kind, bytes) }
}
fn number(e: &ID2D1Effect, n: i32, v: f32) -> Result<()> {
    set(e, n, D2D1_PROPERTY_TYPE_FLOAT, &v.to_le_bytes())
}
impl Through {
    /// Everything is worked out with light, not with the numbers in the file, or dark colours would come out wrong.
    fn new(dc: &ID2D1DeviceContext, p: &Pic, eye: &Eye, blurred: bool, key: u64) -> Result<Through> {
        let mut last: ID2D1Image = p.bmp().ok_or(windows::Win32::Foundation::E_FAIL)?.cast()?;
        let mut add = |id: &GUID| -> Result<ID2D1Effect> {
            unsafe {
                let e = dc.CreateEffect(id)?;
                set(&e, D2D1_PROPERTY_PRECISION.0, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BUFFER_PRECISION_16BPC_FLOAT.0 as u32).to_le_bytes())?;
                e.SetInput(0, &last, true);
                last = e.GetOutput()?;
                Ok(e)
            }
        };
        let gamma = |e: &ID2D1Effect, by: f32| -> Result<()> {
            for n in [D2D1_GAMMATRANSFER_PROP_RED_EXPONENT, D2D1_GAMMATRANSFER_PROP_GREEN_EXPONENT, D2D1_GAMMATRANSFER_PROP_BLUE_EXPONENT] {
                number(e, n.0, by)?;
            }
            Ok(())
        };
        gamma(&add(&CLSID_D2D1GammaTransfer)?, 2.2)?;
        let grey = eye.grey.then_some([[0.2126f32, 0.7152, 0.0722]; 3]);
        for m in [eye.sight.matrix(), grey].into_iter().flatten() {
            let e = add(&CLSID_D2D1ColorMatrix)?;
            let mut l = vec![];
            for from in 0..5 {
                for to in 0..4 {
                    let v: f32 = if from < 3 && to < 3 {
                        m[to][from]
                    } else if from == 3 && to == 3 {
                        1.0
                    } else {
                        0.0
                    };
                    l.extend(v.to_le_bytes());
                }
            }
            set(&e, D2D1_COLORMATRIX_PROP_COLOR_MATRIX.0, D2D1_PROPERTY_TYPE_MATRIX_5X4, &l)?;
            set(&e, D2D1_COLORMATRIX_PROP_CLAMP_OUTPUT.0, D2D1_PROPERTY_TYPE_BOOL, &1u32.to_le_bytes())?;
        }
        let blur = if blurred {
            let e = add(&CLSID_D2D1GaussianBlur)?;
            set(&e, D2D1_GAUSSIANBLUR_PROP_BORDER_MODE.0, D2D1_PROPERTY_TYPE_ENUM, &(D2D1_BORDER_MODE_HARD.0 as u32).to_le_bytes())?;
            Some(e)
        } else {
            None
        };
        gamma(&add(&CLSID_D2D1GammaTransfer)?, 1.0 / 2.2)?;
        Ok(Through { key, image: last, blur })
    }
}

impl Gfx {
    /// Shows a picture through an eye. whole is where all of it would go, show the part of the screen it may be seen in. squint goes from 0
    /// to 1.
    pub fn look_at(&self, p: &Pic, whole: R, show: R, radius: f32, alpha: f32, eye: &Eye, squint: f32) {
        let a = show.both(whole);
        if a.w <= 0.0 || a.h <= 0.0 {
            return;
        }
        let mut h = DefaultHasher::new();
        (p.bmp().map_or(0, |b| b.as_raw() as usize), eye.grey, eye.sight, squint > 0.002).hash(&mut h);
        let key = h.finish();
        let mut kept = self.through.borrow_mut();
        let plain = eye.sight == Sight::All && !eye.grey && squint <= 0.002;
        if !plain && kept.as_ref().is_none_or(|k| k.key != key) {
            *kept = Through::new(&self.dc, p, eye, squint > 0.002, key).ok();
        }
        let image: Option<ID2D1Image> = if plain { p.bmp().and_then(|b| b.cast().ok()) } else { kept.as_ref().map(|k| k.image.clone()) };
        let Some(image) = image else { return };
        if !plain && let Some(b) = kept.as_ref().and_then(|k| k.blur.as_ref()) {
            let _ = number(b, D2D1_GAUSSIANBLUR_PROP_STANDARD_DEVIATION.0, (squint * p.w.max(p.h) * 0.011).within(0.1, 200.0));
        }
        let sx = whole.w / p.w;
        let m = Matrix3x2 {
            M11: if eye.flip { -sx } else { sx },
            M12: 0.0,
            M21: 0.0,
            M22: whole.h / p.h,
            M31: if eye.flip { whole.right() } else { whole.x },
            M32: whole.y,
        };
        self.painted(&image, p, m, Some((a, radius)), None, alpha, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC);
    }
    /// Fills a box or a circle with a picture.
    #[allow(clippy::too_many_arguments)]
    fn painted(
        &self,
        image: &ID2D1Image,
        p: &Pic,
        m: Matrix3x2,
        box_: Option<(R, f32)>,
        round: Option<(f32, f32, f32)>,
        alpha: f32,
        how: D2D1_INTERPOLATION_MODE,
    ) {
        let look = D2D1_IMAGE_BRUSH_PROPERTIES {
            sourceRectangle: D2D_RECT_F { left: 0.0, top: 0.0, right: p.w, bottom: p.h },
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: how,
        };
        let brush = D2D1_BRUSH_PROPERTIES { opacity: alpha * self.alpha, transform: m };
        unsafe {
            let Ok(b) = self.dc.CreateImageBrush(image, &look, Some(&brush)) else { return };
            if let Some((a, radius)) = box_ {
                self.dc.FillRoundedRectangle(&Gfx::rounded(a, radius), &b);
            }
            if let Some((x, y, radius)) = round {
                self.dc
                    .FillEllipse(&D2D1_ELLIPSE { point: windows_numerics::Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius }, &b);
            }
        }
    }
    /// A round magnifying glass: the pixel at px and those around it, each as large as one.
    fn magnify(&self, p: &Pic, px: (f32, f32), at: (f32, f32), radius: f32, one: f32, flip: bool) {
        let Some(image) = p.bmp().and_then(|b| b.cast::<ID2D1Image>().ok()) else { return };
        let k = if flip { -one } else { one };
        let m = Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: one, M31: at.0 - (px.0 + 0.5) * k, M32: at.1 - (px.1 + 0.5) * one };
        self.painted(&image, p, m, None, Some((at.0, at.1, radius)), 1.0, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR);
    }
    /// The lines of a grid. Dark under light, so they show on any picture.
    pub fn draw_grid(&mut self, grid: Grid, a: R, d: f32, strength: f32) {
        if grid == Grid::None || strength <= 0.0 {
            return;
        }
        let line = |x0: f32, y0: f32, x1: f32, y1: f32| {
            let at = |x: f32, y: f32| (a.x + a.w * x, a.y + a.h * y);
            let (p, q) = (at(x0, y0), at(x1, y1));
            self.line(p.0, p.1, q.0, q.1, 3.0 * d, [0.0, 0.0, 0.0, 0.34 * strength]);
            self.line(p.0, p.1, q.0, q.1, 1.2 * d, white(0.85 * strength));
        };
        match grid {
            Grid::None => {}
            Grid::Thirds | Grid::Golden => {
                let k = if grid == Grid::Thirds { 1.0 / 3.0 } else { 0.381_966 };
                for v in [k, 1.0 - k] {
                    line(v, 0.0, v, 1.0);
                    line(0.0, v, 1.0, v);
                }
            }
            Grid::Centre => {
                line(0.5, 0.0, 0.5, 1.0);
                line(0.0, 0.5, 1.0, 0.5);
                line(0.0, 0.0, 1.0, 1.0);
                line(0.0, 1.0, 1.0, 0.0);
            }
            Grid::Squares => {
                let side = a.w.min(a.h) / 6.0;
                let (nx, ny) = ((a.w / side).round().max(1.0), (a.h / side).round().max(1.0));
                for i in 1..nx as i32 {
                    line(i as f32 / nx, 0.0, i as f32 / nx, 1.0);
                }
                for i in 1..ny as i32 {
                    line(0.0, i as f32 / ny, 1.0, i as f32 / ny);
                }
            }
            Grid::Columns => {
                let (edge, gap) = (a.w * 0.04, a.w * 0.0165);
                let w = (a.w - edge * 2.0 - gap * 11.0) / 12.0;
                for i in 0..12 {
                    let c = r(a.x + edge + i as f32 * (w + gap), a.y, w, a.h);
                    self.fill(c, accent(0.2 * strength));
                    self.fill(r(c.x, c.y, d, c.h), white(0.35 * strength));
                    self.fill(r(c.right() - d, c.y, d, c.h), white(0.35 * strength));
                }
            }
            Grid::Spiral => {
                let at = |p: (f32, f32)| (a.x + a.w * p.0, a.y + a.h * p.1);
                for (width, c) in [(3.0 * d, [0.0, 0.0, 0.0, 0.34 * strength]), (1.2 * d, white(0.85 * strength))] {
                    for [from, p, q, to] in spiral() {
                        self.curve(at(from), at(p), at(q), at(to), width, c);
                    }
                }
            }
        }
    }
}
/// A golden spiral in a box from 0 to 1: a curve with two handles for each quarter turn.
fn spiral() -> Vec<[(f32, f32); 4]> {
    const PHI: f32 = 1.618_034;
    let (mut x, mut y, mut w, mut h) = (0.0, 0.0, PHI, 1.0f32);
    let mut l = vec![];
    for i in 0..9 {
        let side = if i % 2 == 0 { h } else { w };
        // The corner each quarter turns around, and what's left of the box after it.
        let (cx, cy) = match i % 4 {
            0 => (x + side, y + side),
            1 => (x, y + side),
            2 => (x + w - side, y),
            _ => (x + side, y + h - side),
        };
        // How far the handles of a quarter circle reach.
        const HANDLE: f32 = 0.552_285;
        let (s0, c0) = (180.0 + 90.0 * i as f32).to_radians().sin_cos();
        let (s1, c1) = (270.0 + 90.0 * i as f32).to_radians().sin_cos();
        let at = |x: f32, y: f32| ((cx + side * x) / PHI, cy + side * y);
        l.push([at(c0, s0), at(c0 - s0 * HANDLE, s0 + c0 * HANDLE), at(c1 + s1 * HANDLE, s1 - c1 * HANDLE), at(c1, s1)]);
        match i % 4 {
            0 => (x, w) = (x + side, w - side),
            1 => (y, h) = (y + side, h - side),
            2 => w -= side,
            _ => h -= side,
        }
    }
    l
}

/// The colour of one spot in a picture.
pub fn colour_at(p: &Px, x: i32, y: i32) -> Rgb {
    let (x, y) = (x.within(0, p.w as i32 - 1) as usize, y.within(0, p.h as i32 - 1) as usize);
    let i = (y * p.w as usize + x) * 4;
    p.px.get(i..i + 3).map_or([0; 3], |c| [c[2], c[1], c[0]])
}

/// How well words can be read on a part of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Readable {
    /// The contrast on the worst tenth of the spots behind them.
    pub white: f32,
    pub black: f32,
    /// How much of a dark shade behind them makes white words readable, from 0 to 1.
    pub shade: f32,
}
/// from, to: the part, in pixels of the picture.
pub fn readable(p: &Px, from: (f32, f32), to: (f32, f32)) -> Readable {
    let (w, h) = ((to.0 - from.0).max(1.0), (to.1 - from.1).max(1.0));
    let (nx, ny) = (w.min(90.0) as i32, h.min(40.0) as i32);
    let mut l: Vec<Rgb> = vec![];
    for j in 0..ny.max(1) {
        for i in 0..nx.max(1) {
            l.push(colour_at(
                p,
                (from.0 + (i as f32 + 0.5) * w / nx.max(1) as f32) as i32,
                (from.1 + (j as f32 + 0.5) * h / ny.max(1) as f32) as i32,
            ));
        }
    }
    let worst = |on: Rgb, shade: f32| {
        let mut c: Vec<f32> = l.iter().map(|x| contrast(on, x.map(|v| (v as f32 * (1.0 - shade)) as u8))).collect();
        let k = c.len() / 10;
        *c.select_nth_unstable_by(k, f32::total_cmp).1
    };
    let mut shade = 0.0;
    while shade < 0.95 && worst([255; 3], shade) < 4.5 {
        shade += 0.05;
    }
    Readable { white: worst([255; 3], 0.0), black: worst([0; 3], 0.0), shade }
}
pub fn verdict(contrast: f32) -> &'static str {
    match contrast {
        c if c >= 7.0 => "very easy to read",
        c if c >= 4.5 => "easy to read",
        c if c >= 3.0 => "only for large words",
        _ => "hard to read",
    }
}

impl App {
    /// A row of round buttons around x, each with its name above it while you're on it. number is what a button's press sends, on which one
    /// the keys are.
    pub fn draw_tools(
        &mut self,
        key: &str,
        (x, y): (f32, f32),
        d: f32,
        list: &[(Tool, bool, &str)],
        number: u32,
        on: Option<usize>,
        show: f32,
    ) -> R {
        let gap = d * 0.2;
        let w = list.len() as f32 * (d + gap) - gap;
        let all = r(x - w / 2.0, y, w, d);
        if show <= 0.01 {
            return all;
        }
        self.g.save();
        self.g.fade(show);
        self.g.pill_shape(all.grow(d * 0.16), night(0.62));
        let mut name = None;
        for (i, (tool, lit, label)) in list.iter().enumerate() {
            let b = r(all.x + i as f32 * (d + gap), y, d, d);
            let k = id((key, i));
            let s = self.ui.put(&self.g, k, b.grow(gap / 2.0), Act::Tell(number + i as u32));
            s.mouse_only = true;
            let hot = self.ui.hot(k) || on == Some(i);
            let v = self.ui.ease(k, hot as u8 as f32, 0.13);
            let o = self.ui.ease(k ^ 1, *lit as u8 as f32, 0.16);
            let ground = mix(white(0.03 + 0.17 * v), accent(1.0), o);
            self.g.dot(b.cx(), b.cy(), d / 2.0, ground);
            let s = d * 0.48;
            self.g.icon(tool.icon(), b.cx() - s / 2.0, b.cy() - s / 2.0, s, 2.1, mix(white(0.86 + 0.14 * v), on_accent(), o));
            if on == Some(i) {
                self.g.ring(b.cx(), b.cy(), d / 2.0 + d * 0.05, d * 0.06, white(1.0));
            }
            if hot {
                name = Some((b.cx(), label.to_string()));
            }
        }
        if let Some((x, name)) = name {
            let ty = font(d * 0.36).weight(600);
            let t = self.g.words(&name, ty, 400.0 * self.dpi);
            let (w, h) = (t.w + d * 0.6, d * 0.7);
            let left = (x - w / 2.0).within(d * 0.1, (self.g.w - w - d * 0.1).max(d * 0.1));
            let b = r(left, y - h - d * 0.32, w, h);
            self.g.pill_shape(b, night(0.88));
            self.g.say(&t, b.x + d * 0.3, b.cy() - t.h / 2.0, white(1.0));
        }
        self.g.restore();
        all
    }
    /// A magnifying glass on one spot of a picture, with its colour in words.
    pub fn draw_loupe(&mut self, px: &Px, pic: &Pic, spot: (f32, f32), at: (f32, f32), flip: bool) {
        let d = self.dpi;
        let c = colour_at(px, spot.0 as i32, spot.1 as i32);
        let radius = 62.0 * d;
        let one = 11.0 * d;
        // Beside the pointer, on the side where there's room.
        let side = |v: f32, all: f32| if v + 2.6 * radius < all { v + 1.35 * radius } else { v - 1.35 * radius };
        let (x, y) = (side(at.0, self.g.w), side(at.1, self.g.h - 40.0 * d));
        self.g.dot(x, y + 5.0 * d, radius + 7.0 * d, [0.0, 0.0, 0.0, 0.3]);
        self.g.dot(x, y, radius + 6.0 * d, paint_of(c));
        self.g.dot(x, y, radius + 1.5 * d, white(1.0));
        self.g.magnify(pic, spot, (x, y), radius, one, flip);
        let q = r(x - one / 2.0, y - one / 2.0, one, one);
        self.g.frame(q.grow(1.5 * d), 0.0, 3.0 * d, [0.0, 0.0, 0.0, 0.55]);
        self.g.frame(q.grow(1.0 * d), 0.0, 1.5 * d, white(1.0));
        let title = self.g.words(&hex(c), font(15.0 * d).weight(650).digits(), 200.0 * d);
        let about = self.g.words(&name(c), font(12.5 * d), 200.0 * d);
        let w = title.w.max(about.w) + 28.0 * d;
        let b = r(x - w / 2.0, y + radius + 14.0 * d, w, title.h + about.h + 12.0 * d);
        self.g.block(b, 11.0 * d, night(0.88));
        self.g.say(&title, b.cx() - title.w / 2.0, b.y + 6.0 * d, white(1.0));
        self.g.say(&about, b.cx() - about.w / 2.0, b.y + 6.0 * d + title.h, QUIET);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_spiral_stays_inside() {
        let l = spiral();
        assert!(l.iter().flatten().all(|p| p.0 >= -0.001 && p.0 <= 1.001 && p.1 >= -0.001 && p.1 <= 1.001));
        // Without jumps.
        assert!(l.windows(2).all(|w| (w[0][3].0 - w[1][0].0).hypot(w[0][3].1 - w[1][0].1) < 0.001), "{l:?}");
        // And it ends near the golden point.
        let end = l.last().unwrap()[3];
        assert!((end.0 - 0.724).abs() < 0.03 && (end.1 - 0.724).abs() < 0.03, "{end:?}");
    }
    #[test]
    fn words_on_a_picture() {
        let of = |c: [u8; 3]| Px { px: [c[2], c[1], c[0], 255].repeat(400), w: 20, h: 20 };
        let dark = readable(&of([10, 10, 20]), (0.0, 0.0), (20.0, 20.0));
        assert!(dark.white > 15.0 && dark.black < 1.3 && dark.shade == 0.0, "{dark:?}");
        let light = readable(&of([240, 230, 200]), (0.0, 0.0), (20.0, 20.0));
        assert!(light.black > 14.0 && light.white < 1.4 && light.shade > 0.4 && light.shade < 0.7, "{light:?}");
        assert_eq!(verdict(2.0), "hard to read");
        assert_eq!(colour_at(&of([1, 2, 3]), 99, -4), [1, 2, 3]);
    }
    #[test]
    fn tools_go_round() {
        let mut e = Eye::default();
        for _ in 0..Grid::EACH.len() {
            e.press(Tool::Grid);
        }
        assert_eq!(e, Eye::default());
        e.press(Tool::Sight);
        assert_eq!((e.sight, e.on(Tool::Sight), e.plain()), (Sight::NoGreen, true, false));
        assert!(!e.press(Tool::Pick));
        // A grey stays the same grey through any eyes.
        for s in Sight::EACH {
            for row in s.matrix().into_iter().flatten() {
                assert!((row.iter().sum::<f32>() - 1.0).abs() < 0.002, "{s:?}");
            }
        }
    }
}
