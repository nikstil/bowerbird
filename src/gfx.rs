//! Drawing. Direct3D blends the big background in one go, Direct2D and DirectWrite draw everything on top of it.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::base::Within;
use crate::icons::ICONS;
use std::{
    cell::RefCell,
    collections::HashMap,
    hash::{Hash, Hasher},
    rc::Rc,
    sync::{Arc, OnceLock, atomic::AtomicBool},
};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::{Common::*, *};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::DirectComposition::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::{Common::*, *};
use windows::core::*;
use windows_numerics::{Matrix3x2, Vector2};

pub type Colour = [f32; 4];
pub const NIGHT: [f32; 3] = [6.0 / 255.0, 10.0 / 255.0, 18.0 / 255.0];
pub const fn white(a: f32) -> Colour {
    [1.0, 1.0, 1.0, a]
}
/// What the Look studio sets for everything that's drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Theme {
    pub accent: [f32; 3],
    /// How round corners are: 0 is square, 1 is how each was drawn.
    pub round: f32,
    /// How much colour frosted glass has.
    pub glass: f32,
}
thread_local! { static THEME: std::cell::Cell<Theme> = const { std::cell::Cell::new(Theme { accent: [1.0; 3], round: 1.0, glass: 1.0 }) }; }
pub fn theme() -> Theme {
    THEME.get()
}
pub fn set_theme(t: Theme) {
    THEME.set(t);
}
/// The colour of what you're on, of switches and of what's filled.
pub fn accent(a: f32) -> Colour {
    let [r, g, b] = THEME.get().accent;
    [r, g, b, a]
}
/// Text on the accent colour.
pub fn on_accent() -> Colour {
    let [r, g, b] = THEME.get().accent;
    if r * 0.3 + g * 0.59 + b * 0.11 > 0.42 { rgba(10, 15, 26, 1.0) } else { white(1.0) }
}
/// How far the light of a picture reaches, in the points of its little glowing copy.
pub const GLOW: f32 = 12.0;
pub const fn night(a: f32) -> Colour {
    [NIGHT[0], NIGHT[1], NIGHT[2], a]
}
pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Colour {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a]
}
pub fn mix(a: Colour, b: Colour, t: f32) -> Colour {
    [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// A rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub const fn r(x: f32, y: f32, w: f32, h: f32) -> R {
    R { x, y, w, h }
}
impl R {
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn grow(&self, d: f32) -> R {
        r(self.x - d, self.y - d, self.w + d * 2.0, self.h + d * 2.0)
    }
    pub fn moved(&self, dx: f32, dy: f32) -> R {
        r(self.x + dx, self.y + dy, self.w, self.h)
    }
    pub fn has(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    /// What two boxes share.
    pub fn both(&self, o: R) -> R {
        let (x, y) = (self.x.max(o.x), self.y.max(o.y));
        r(x, y, (self.right().min(o.right()) - x).max(0.0), (self.bottom().min(o.bottom()) - y).max(0.0))
    }
    pub fn meets(&self, o: &R) -> bool {
        self.x < o.right() && o.x < self.right() && self.y < o.bottom() && o.y < self.bottom()
    }
    pub fn zoomed(&self, s: f32) -> R {
        r(self.cx() - self.w * s / 2.0, self.cy() - self.h * s / 2.0, self.w * s, self.h * s)
    }
    fn d2d(&self) -> D2D_RECT_F {
        D2D_RECT_F { left: self.x, top: self.y, right: self.right(), bottom: self.bottom() }
    }
}
pub fn between(a: R, b: R, t: f32) -> R {
    let m = |a: f32, b: f32| a + (b - a) * t;
    r(m(a.x, b.x), m(a.y, b.y), m(a.w, b.w), m(a.h, b.h))
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Align {
    #[default]
    Left,
    Centre,
    Right,
}

/// The three kinds of text in the app. Each can have a font of its own.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Voice {
    /// It shows in how large and how heavy a text is.
    #[default]
    Auto,
    Title,
    Text,
    /// Buttons, tabs, figures and small names.
    Label,
}
/// The style of a font that was picked for one of the three kinds of text.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Cut {
    /// How heavy, from 100 to 900. 0: as each text comes.
    pub weight: u16,
    pub italic: bool,
    /// Larger or smaller than usual, in percent.
    pub size: i8,
    /// More or less room between letters, in hundredths of the letter size.
    pub apart: i8,
}
impl Cut {
    pub fn grow(self) -> f32 {
        1.0 + f32::from(self.size.clamp(-25, 30)) / 100.0
    }
    /// What a weight is called.
    pub fn name(weight: u16) -> &'static str {
        match weight {
            0..=149 => "Thin",
            150..=249 => "Extra light",
            250..=324 => "Light",
            325..=374 => "Semi light",
            375..=449 => "Regular",
            450..=549 => "Medium",
            550..=649 => "Semi bold",
            650..=749 => "Bold",
            750..=849 => "Extra bold",
            _ => "Black",
        }
    }
    /// "Bold", "Bold italic", or nothing when it's as each text comes.
    pub fn said(self) -> String {
        match (self.weight, self.italic) {
            (0, false) => String::new(),
            (0, true) => "Italic".into(),
            (w, false) => Cut::name(w).into(),
            (w, true) => format!("{} italic", Cut::name(w)),
        }
    }
}

/// How a piece of text looks.
#[derive(Clone, Copy, Debug)]
pub struct Type {
    pub size: f32,
    pub weight: u16,
    pub height: f32,
    pub lines: u32,
    pub align: Align,
    pub mono: bool,
    pub italic: bool,
    pub apart: f32,
    pub digits: bool,
    pub strike: bool,
    /// Another font than the app's own: a number from Gfx::family().
    pub family: u16,
    /// How wide its letters are, from 1 to 9. 5 is normal.
    pub wide: u8,
    pub voice: Voice,
}
pub const fn font(size: f32) -> Type {
    Type {
        family: 0,
        wide: 5,
        voice: Voice::Auto,
        size,
        weight: 400,
        height: 1.33,
        lines: 1,
        align: Align::Left,
        mono: false,
        italic: false,
        apart: 0.0,
        digits: false,
        strike: false,
    }
}
impl Type {
    pub const fn weight(mut self, w: u16) -> Self {
        self.weight = w;
        self
    }
    pub const fn bold(self) -> Self {
        self.weight(600)
    }
    pub const fn height(mut self, h: f32) -> Self {
        self.height = h;
        self
    }
    /// How many lines it may take. The last one ends in dots if there's more. 0 is as many as needed.
    pub const fn lines(mut self, n: u32) -> Self {
        self.lines = n;
        self
    }
    pub const fn centre(mut self) -> Self {
        self.align = Align::Centre;
        self
    }
    pub const fn right(mut self) -> Self {
        self.align = Align::Right;
        self
    }
    pub const fn apart(mut self, em: f32) -> Self {
        self.apart = em;
        self
    }
    pub const fn digits(mut self) -> Self {
        self.digits = true;
        self
    }
    pub const fn mono(mut self) -> Self {
        self.mono = true;
        self
    }
    pub const fn family(mut self, n: u16) -> Self {
        self.family = n;
        self
    }
    /// It's on a button, a tab or something like that, however heavy it is.
    pub const fn label(mut self) -> Self {
        self.voice = Voice::Label;
        self
    }
    pub const fn title(mut self) -> Self {
        self.voice = Voice::Title;
        self
    }
    /// It belongs to something to read, however large it is.
    pub const fn prose(mut self) -> Self {
        self.voice = Voice::Text;
        self
    }
    /// Which of the three fonts it takes: 0 for titles, 1 for texts, 2 for labels. `normal` is how large text usually is here.
    fn which(&self, normal: f32) -> usize {
        let big = self.size / normal.max(1.0);
        match self.voice {
            Voice::Title => 0,
            Voice::Text => 1,
            Voice::Label => 2,
            // Small heavy text is a button or a small name, not a title.
            Voice::Auto if self.weight >= 550 && big >= if self.digits { 1.3 } else { 1.2 } => 0,
            Voice::Auto if big > 2.2 || big > 1.4 && self.weight >= 450 => 0,
            Voice::Auto if self.weight >= 450 || self.digits => 2,
            Voice::Auto => 1,
        }
    }
    pub const fn stretch(mut self, n: u8) -> Self {
        self.wide = n;
        self
    }
    pub const fn italic(mut self) -> Self {
        self.italic = true;
        self
    }
    pub const fn strike(mut self, on: bool) -> Self {
        self.strike = on;
        self
    }
    fn key(&self, h: &mut impl Hasher) {
        (
            self.size.to_bits(),
            self.weight,
            self.height.to_bits(),
            self.lines,
            self.align,
            self.mono,
            self.italic,
            self.apart.to_bits(),
            self.digits,
            self.strike,
        )
            .hash(h);
        if self.family > 0 || self.wide != 5 {
            (self.family, self.wide).hash(h);
        }
    }
}

/// How a part of a text looks. Counted in UTF-16, like DirectWrite does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Mark {
    pub from: u32,
    pub to: u32,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub mono: bool,
    pub line: bool,
    /// Percent, 0 for as it is.
    pub size: u16,
    /// One of INKS, or 0.
    pub ink: u8,
}
/// Colours for parts of a text: nothing, link, faint, quiet, code, soon, late, now.
pub const INKS: [Colour; 8] = [
    white(1.0),
    rgba(156, 203, 255, 1.0),
    white(0.42),
    white(0.72),
    rgba(220, 233, 251, 1.0),
    rgba(255, 227, 154, 1.0),
    rgba(255, 170, 162, 1.0),
    rgba(255, 192, 122, 1.0),
];
/// A picture that's being drawn instead of the screen, and what has to be put back afterwards.
pub struct Sitting {
    tex: ID3D11Texture2D,
    size: (f32, f32),
    glass: Option<Glass>,
}
/// Text that has been laid out: its size is known and it can be drawn anywhere.
pub struct Words {
    pub rich: bool,
    /// May hold little pictures with colours of their own.
    pub emoji: bool,
    pub text: String,
    pub layout: IDWriteTextLayout,
    pub w: f32,
    pub h: f32,
    pub lines: u32,
    /// Where its letters begin, if they don't stand at the left.
    left: f32,
    /// A number of its own.
    n: u64,
}
/// The next number for some words.
fn number() -> u64 {
    thread_local! { static N: std::cell::Cell<u64> = const { std::cell::Cell::new(0) }; }
    N.with(|n| {
        n.set(n.get() + 1);
        n.get()
    })
}

fn has_emoji(t: &[u16]) -> bool {
    t.iter().any(|c| *c >= 0x2194)
}
/// A row of colours as if the strongest of them were solid, and how strong that one is. A glow that fades then needs nothing new in every
/// picture: only its brush gets weaker.
struct Row {
    l: [(f32, Colour); 12],
    n: usize,
    strong: f32,
}
impl Row {
    fn of(stops: &[(f32, Colour)]) -> Row {
        let strong = stops.iter().fold(0.0f32, |m, s| m.max(s.1[3])).max(1e-4);
        let mut l = [(0.0, [0.0; 4]); 12];
        let n = stops.len().min(12);
        for (to, (at, c)) in l.iter_mut().zip(stops) {
            *to = (*at, [c[0], c[1], c[2], (c[3] / strong * 1000.0).round() / 1000.0]);
        }
        Row { l, n, strong }
    }
    fn list(&self) -> &[(f32, Colour)] {
        &self.l[..self.n]
    }
}
/// A number that stands for a row of colours, to find it again.
fn look_of(stops: &[(f32, Colour)]) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    for (at, c) in stops {
        at.to_bits().hash(&mut h);
        for v in c {
            v.to_bits().hash(&mut h);
        }
    }
    h.finish()
}

/// A picture on the graphics chip.
pub struct Pic {
    pub view: ID3D11ShaderResourceView,
    /// To draw with. A squeezed one is only for the background, until somebody asks for more with `Gfx::unfold`.
    flat: RefCell<Option<ID2D1Bitmap1>>,
    pub squeezed: bool,
    pub w: f32,
    pub h: f32,
    pub small: Option<(ID3D11ShaderResourceView, f32)>,
    /// The light it gives off.
    pub glow: Option<ID2D1Bitmap1>,
    pub tint: [f32; 3],
    pub bright: f32,
    /// A picture of yours, not a painting.
    pub photo: bool,
}
impl Pic {
    pub fn bmp(&self) -> Option<ID2D1Bitmap1> {
        self.flat.borrow().clone()
    }
    pub fn shape(&self) -> f32 {
        self.w / self.h.max(1.0)
    }
    /// Where all of it is when it covers a box, and at is the part that has to stay in sight.
    pub fn over(&self, a: R, at: (f32, f32)) -> R {
        let s = (a.w / self.w).max(a.h / self.h);
        r(a.x + (a.w - self.w * s) * at.0, a.y + (a.h - self.h * s) * at.1, self.w * s, self.h * s)
    }
}

/// What the background shows.
#[derive(Clone, Default)]
pub struct Scene {
    pub a: Option<Rc<Pic>>,
    pub b: Option<Rc<Pic>>,
    pub fade: f32,
    pub a_move: [f32; 4],
    pub b_move: [f32; 4],
    pub blur: f32,
    pub dim: f32,
    pub shade: f32,
    pub banner: f32,
    pub scroll: f32,
    pub time: f32,
    /// The dark colour behind text.
    pub night: [f32; 3],
    pub sky: crate::sky::Sky,
}

struct Target {
    tex: ID3D11Texture2D,
    view: ID3D11RenderTargetView,
    bmp: ID2D1Bitmap1,
}
#[derive(Clone)]
struct Pass {
    vs: ID3D11VertexShader,
    /// For a background where nothing moves but the picture.
    ps: ID3D11PixelShader,
    sheet: ID3D11PixelShader,
    copy: ID3D11PixelShader,
    /// The same two with weather. They're large, so another thread gets them ready when they're needed.
    live: Arc<OnceLock<Live>>,
    /// Whether that has begun.
    asked: Arc<AtomicBool>,
    glass: ID3D11PixelShader,
    data: ID3D11Buffer,
    sampler: ID3D11SamplerState,
    raster: ID3D11RasterizerState,
    blank: ID3D11ShaderResourceView,
}
/// A thin curve, a dot, a star, a glow or a ring: one of many that are drawn together.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Thread {
    from: [f32; 2],
    bends: [f32; 2],
    to: [f32; 2],
    half: f32,
    dot: f32,
    colour: [f32; 4],
}
impl Thread {
    pub fn curve(from: (f32, f32), bends: (f32, f32), to: (f32, f32), width: f32, c: Colour) -> Thread {
        Thread { from: from.into(), bends: bends.into(), to: to.into(), half: width / 2.0, dot: 0.0, colour: c }
    }
    pub fn line(from: (f32, f32), to: (f32, f32), width: f32, c: Colour) -> Thread {
        Thread::curve(from, ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0), to, width, c)
    }
    pub fn dot(x: f32, y: f32, radius: f32, c: Colour) -> Thread {
        Thread { from: [x, y], bends: [x, y], to: [x, y], half: radius, dot: 1.0, colour: c }
    }
    /// A star with n points. inner: how far from the middle it is between two of them, compared with a tip. turn: in radians. This one, `glow`
    /// and `round` only exist for the chip: `draw` leaves them out.
    pub fn star(x: f32, y: f32, size: f32, n: usize, inner: f32, turn: f32, c: Colour) -> Thread {
        Thread { from: [x, y], bends: [turn, 0.0], to: [n as f32, inner], half: size, dot: 2.0, colour: c }
    }
    /// The light of `Gfx::spark`.
    pub fn glow(x: f32, y: f32, radius: f32, c: Colour) -> Thread {
        Thread { from: [x, y], bends: [0.0; 2], to: [0.0; 2], half: radius, dot: 3.0, colour: c }
    }
    pub fn round(x: f32, y: f32, radius: f32, width: f32, c: Colour) -> Thread {
        Thread { from: [x, y], bends: [0.0; 2], to: [width, 0.0], half: radius, dot: 4.0, colour: c }
    }
    /// One by one. A curve is a few short straight pieces, as many as its bend needs, and only those on the screen. As one shape, the
    /// processor would cut it up again for every picture, which took a twentieth of a second for the long ones seen from close up.
    pub fn draw(&self, g: &Gfx) {
        let (f, m, t) = (self.from, self.bends, self.to);
        if self.dot > 1.5 {
            return;
        }
        if self.dot > 0.5 {
            return g.dot(f[0], f[1], self.half, self.colour);
        }
        let out = |a: [f32; 2], b: [f32; 2]| {
            let w = self.half * 2.0;
            a[0].max(b[0]) < -w || a[0].min(b[0]) > g.w + w || a[1].max(b[1]) < -w || a[1].min(b[1]) > g.h + w
        };
        // The furthest a piece gets from the curve is a quarter of this bend, divided by the number of pieces squared.
        let bend = (f[0] - 2.0 * m[0] + t[0]).hypot(f[1] - 2.0 * m[1] + t[1]);
        let n = (bend / 1.4).sqrt().ceil().within(1.0, 40.0) as usize;
        let mut a = f;
        for i in 1..=n {
            let s = i as f32 / n as f32;
            let (near, mid, far) = ((1.0 - s) * (1.0 - s), 2.0 * (1.0 - s) * s, s * s);
            let b = [near * f[0] + mid * m[0] + far * t[0], near * f[1] + mid * m[1] + far * t[1]];
            if !out(a, b) {
                g.thread(a[0], a[1], b[0], b[1], self.half * 2.0, self.colour);
            }
            a = b;
        }
    }
}
/// What it takes to draw them. Only the sky needs it, so it's made when it's first used.
struct Loom {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    data: ID3D11Buffer,
    blend: ID3D11BlendState,
    /// The list on the chip: how many fit.
    list: Option<(ID3D11Buffer, ID3D11ShaderResourceView, usize)>,
}
impl Loom {
    unsafe fn new(d3d: &ID3D11Device) -> Result<Loom> {
        unsafe {
            let (mut vs, mut ps, mut data, mut blend) = (None, None, None, None);
            d3d.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/threads.vs")), None, Some(&mut vs))?;
            d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/threads.ps")), None, Some(&mut ps))?;
            d3d.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: 32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut data),
            )?;
            let mut look = D3D11_BLEND_DESC::default();
            look.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_ONE,
                DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            d3d.CreateBlendState(&look, Some(&mut blend))?;
            let none = || Error::from(E_FAIL);
            Ok(Loom {
                vs: vs.ok_or_else(none)?,
                ps: ps.ok_or_else(none)?,
                data: data.ok_or_else(none)?,
                blend: blend.ok_or_else(none)?,
                list: None,
            })
        }
    }
}
struct Chip(ID3D11Device);
unsafe impl Send for Chip {}
struct Live {
    ps: ID3D11PixelShader,
    sheet: ID3D11PixelShader,
    at: std::time::Instant,
}
unsafe impl Send for Live {}
unsafe impl Sync for Live {}
impl Live {
    unsafe fn new(d3d: &ID3D11Device) -> Option<Live> {
        unsafe {
            let (mut ps, mut sheet) = (None, None);
            d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/bg.ps")), None, Some(&mut ps)).ok()?;
            d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/bg.ps_sheet")), None, Some(&mut sheet)).ok()?;
            Some(Live { ps: ps?, sheet: sheet?, at: std::time::Instant::now() })
        }
    }
}
struct Kept {
    words: Rc<Words>,
    frame: u64,
}

/// A large drawing: its lines, and those lines ready to draw. For each width: for which size, and the finished shape.
struct Etched {
    path: ID2D1PathGeometry1,
    made: Vec<(u32, i32, ID2D1GeometryRealization)>,
}
pub struct Gfx {
    pub d3d: ID3D11Device,
    pub im: ID3D11DeviceContext,
    pub factory: ID2D1Factory1,
    pub dc: ID2D1DeviceContext,
    pub dw: IDWriteFactory,
    solid: ID2D1SolidColorBrush,
    inks: Vec<ID2D1SolidColorBrush>,
    round: ID2D1StrokeStyle,
    target: Option<Target>,
    pub swap: Option<IDXGISwapChain2>,
    pub ready: HANDLE,
    pub w: f32,
    pub h: f32,
    /// What the Look studio chose instead of the app's own font.
    /// The fonts of titles, texts and labels. None is the app's own.
    fonts: [Option<HSTRING>; 3],
    cuts: [Cut; 3],
    /// How large text usually is in this window.
    pub normal: f32,
    formats: RefCell<HashMap<u64, IDWriteTextFormat>>,
    families: RefCell<Vec<HSTRING>>,
    texts: RefCell<HashMap<u64, Kept>>,
    /// For many thin lines at once. None inside: this chip can't.
    loom: RefCell<Option<Option<Loom>>>,
    /// How many layers are open, and whether something else than the screen is drawn on.
    layers: u32,
    aside: bool,
    /// Parts of rings, ready to draw, and in which picture each was last needed.
    arcs: RefCell<HashMap<(u32, u32, u32, i32), (Option<ID2D1GeometryRealization>, u64)>>,
    /// The soft shadows of words on pictures, and in which picture each was last needed.
    softs: RefCell<HashMap<u64, (ID2D1Bitmap, u64)>>,
    icons: RefCell<HashMap<&'static str, ID2D1PathGeometry1>>,
    /// Their lines, ready to draw: which icon, how wide, and for which size.
    strokes: RefCell<HashMap<(usize, u32, i32), std::result::Result<ID2D1GeometryRealization, u32>>>,
    /// The picture in which the last one was made.
    shaped: std::cell::Cell<u64>,
    /// Large drawings with many lines, and how long making them took in which picture.
    etched: RefCell<HashMap<u64, Etched>>,
    etching: std::cell::Cell<(u64, f32)>,
    /// What newer versions of Direct2D can do.
    more: Option<ID2D1DeviceContext1>,
    blends: RefCell<HashMap<u64, ID2D1GradientStopCollection>>,
    linear: RefCell<HashMap<u64, ID2D1LinearGradientBrush>>,
    picture: RefCell<Option<ID2D1BitmapBrush1>>,
    frost: RefCell<Option<ID2D1BitmapBrush1>>,
    dotted: RefCell<Option<ID2D1BitmapBrush1>>,
    sparks: RefCell<HashMap<[u8; 3], ID2D1Bitmap1>>,
    glass: Option<Glass>,
    shadow: ID2D1Bitmap1,
    light: ID2D1Bitmap1,
    /// Squeezed pictures somebody draws with, and when that was last.
    folds: RefCell<Vec<(Rc<Pic>, u64)>>,
    pass: Pass,
    stack: Vec<(f32, Matrix3x2)>,
    pub alpha: f32,
    mat: Matrix3x2,
    pub frame: u64,
    sheet: Option<Sheet>,
    /// This picture goes on the sheet.
    apart: bool,
    /// The last picture was at rest, so the next one is worth keeping.
    pub still: bool,
    scene: Scene,
    /// How many pictures were shown.
    pub shown: std::cell::Cell<u64>,
    /// Something of the background shows in the interface itself: through frosted glass, or as its colour.
    pub leans: std::cell::Cell<bool>,
    /// In tests: every text that was drawn, and where.
    pub log: bool,
    pub seen: RefCell<Vec<(String, R)>>,
    /// The effects for the picture that's looked at with other eyes.
    pub(crate) through: RefCell<Option<crate::eyes::Through>>,
    /// A small window you can see through where nothing is drawn.
    air: bool,
    comp: Option<(IDCompositionDevice, IDCompositionTarget, IDCompositionVisual)>,
}

#[cfg(feature = "measure")]
fn off(kind: &str) -> bool {
    static OFF: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    OFF.get_or_init(|| std::env::var("BB_OFF").unwrap_or_default()).split(',').any(|k| k == kind || k == "all")
}
const FORMAT: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const BGRA: D2D1_PIXEL_FORMAT = D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED };

/// Puts a squeezed picture on the graphics chip. May be used by any thread.
pub unsafe fn upload_squares(d3d: &ID3D11Device, squares: &[u8], w: u32, h: u32) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: DXGI_FORMAT_BC7_UNORM,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let data = D3D11_SUBRESOURCE_DATA { pSysMem: squares.as_ptr() as _, SysMemPitch: w / 4 * 16, SysMemSlicePitch: 0 };
    let mut tex = None;
    unsafe { d3d.CreateTexture2D(&desc, Some(&data), Some(&mut tex))? };
    Ok(tex.unwrap())
}
/// Puts pixels (blue, green, red, how solid) on the graphics chip. May be used by any thread.
pub unsafe fn upload(d3d: &ID3D11Device, pixels: &[u8], w: u32, h: u32) -> Result<ID3D11Texture2D> {
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w,
        Height: h,
        MipLevels: 1,
        ArraySize: 1,
        Format: FORMAT,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
    };
    let data = D3D11_SUBRESOURCE_DATA { pSysMem: pixels.as_ptr() as _, SysMemPitch: w * 4, SysMemSlicePitch: 0 };
    let mut tex = None;
    d3d.CreateTexture2D(&desc, Some(&data), Some(&mut tex))?;
    Ok(tex.unwrap())
}
pub unsafe fn view_of(d3d: &ID3D11Device, tex: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
    let mut view = None;
    d3d.CreateShaderResourceView(tex, None, Some(&mut view))?;
    Ok(view.unwrap())
}

/// The graphics chip to draw with. A laptop often has two. Only one that a screen hangs on is awake, so waking the other would take long.
/// Plugged in, it's the strongest of those: it has its own memory for pictures, where a chip in the processor takes the computer's.
/// On battery it's the one this screen hangs on.
unsafe fn chip_for(screen: windows::Win32::Graphics::Gdi::HMONITOR, strong: bool) -> Option<IDXGIAdapter> {
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let mut i = 0;
        let mut best: Option<(usize, IDXGIAdapter)> = None;
        while let Ok(a) = f.EnumAdapters(i) {
            i += 1;
            let mut j = 0;
            let mut mine = false;
            while let Ok(o) = a.EnumOutputs(j) {
                j += 1;
                mine |= o.GetDesc().is_ok_and(|d| d.Monitor == screen);
            }
            let own = a.GetDesc().map_or(0, |d| d.DedicatedVideoMemory);
            let worth = if strong { own } else { mine as usize };
            if j > 0 && worth > best.as_ref().map_or(0, |b| b.0) {
                best = Some((worth, a));
            }
        }
        best.map(|b| b.1)
    }
}

/// The graphics chip, awake. Its driver takes longer than everything else at the start together, so another thread wakes it.
pub struct Awake {
    d3d: ID3D11Device,
    im: ID3D11DeviceContext,
}
unsafe impl Send for Awake {}
impl Awake {
    /// screen: the one the window is on, as a number. Only needed for the chip that isn't the strongest.
    pub fn wake(screen: Option<isize>, strong: bool) -> Result<Awake> {
        unsafe {
            let (mut d3d, mut im) = (None, None);
            // (To compare the two ways, and the two chips.)
            #[cfg(feature = "measure")]
            let strong = strong && std::env::var("BB_WEAK").is_err();
            let chip = if screen.is_some() || strong {
                chip_for(windows::Win32::Graphics::Gdi::HMONITOR(screen.unwrap_or(0) as _), strong)
            } else {
                None
            };
            for kind in [D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP] {
                let chip = chip.as_ref().filter(|_| kind == D3D_DRIVER_TYPE_UNKNOWN);
                if kind == D3D_DRIVER_TYPE_UNKNOWN && chip.is_none() {
                    continue;
                }
                // Without threads of its own NVIDIA's driver does the same work with a third less, and a picture is ready just as soon:
                // measured on 1 January 2027 on every page (test step `gpu`). Long ago it was slower, so measure again after large changes.
                if D3D11CreateDevice(
                    chip,
                    kind,
                    HMODULE::default(),
                    if cfg!(feature = "measure") && std::env::var("BB_THREADS").is_ok() {
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT
                    } else {
                        D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS
                    },
                    Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
                    D3D11_SDK_VERSION,
                    Some(&mut d3d),
                    None,
                    Some(&mut im),
                )
                .is_ok()
                {
                    break;
                }
            }
            let (d3d, im): (ID3D11Device, ID3D11DeviceContext) = (d3d.ok_or(Error::from(E_FAIL))?, im.ok_or(Error::from(E_FAIL))?);
            // Other threads only make new pictures on the chip, and that's always allowed. Drawing is this thread's alone, so it needs no
            // lock around every step: that took a tenth of the time.
            #[cfg(feature = "measure")]
            if std::env::var("BB_LOCK").is_ok()
                && let Ok(many) = im.cast::<ID3D11Multithread>()
            {
                let _ = many.SetMultithreadProtected(true);
            }
            Ok(Awake { d3d, im })
        }
    }
}
/// Reads the fonts from another thread, so the first picture doesn't wait for them.
pub fn warm_fonts() {
    unsafe {
        let Ok(dw) = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) else { return };
        let text: Vec<u16> = "Welcome back, Projects 0123456789".encode_utf16().collect();
        for (family, size) in
            [(w!("Segoe UI Variable Display"), 40.0), (w!("Segoe UI Variable Text"), 18.0), (w!("Segoe UI Variable Small"), 13.0)]
        {
            for weight in [400, 600] {
                if let Ok(f) = dw.CreateTextFormat(
                    family,
                    None,
                    DWRITE_FONT_WEIGHT(weight),
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size,
                    w!("en-gb"),
                ) && let Ok(l) = dw.CreateTextLayout(&text, &f, 1e4, 1e4)
                {
                    let mut m = DWRITE_TEXT_METRICS::default();
                    let _ = l.GetMetrics(&mut m);
                }
            }
        }
    }
}

/// The interface on a sheet of its own. While only the background moves, the chip puts the two together, and nothing has to be drawn again.
struct Sheet {
    view: ID3D11ShaderResourceView,
    /// To draw on it without Direct2D.
    under: ID3D11RenderTargetView,
    bmp: ID2D1Bitmap1,
    good: bool,
}
/// The background as you see it through frosted glass. It's so blurred that an eighth of the size is enough.
struct Glass {
    view: ID3D11RenderTargetView,
    bmp: ID2D1Bitmap1,
    w: f32,
    h: f32,
}
#[derive(Clone, Copy, PartialEq)]
enum Behind {
    Plain,
    Sheet,
    Glass,
}

impl Gfx {
    pub fn new(chip: Awake) -> Result<Gfx> {
        unsafe {
            let Awake { d3d, im } = chip;
            let factory: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let dc = factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let more = dc.cast::<ID2D1DeviceContext1>().ok();
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let solid = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
            let round = (*factory).CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    dashCap: D2D1_CAP_STYLE_ROUND,
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    miterLimit: 4.0,
                    dashStyle: D2D1_DASH_STYLE_SOLID,
                    dashOffset: 0.0,
                },
                None,
            )?;

            // A soft shadow, drawn once and stretched to any size.
            const N: usize = 128;
            let mut soft = vec![0u8; N * N * 4];
            for j in 0..N {
                for i in 0..N {
                    let (x, y) = ((i as f32 + 0.5 - 64.0).abs() - 22.0, (j as f32 + 0.5 - 64.0).abs() - 22.0);
                    let d = (x.max(0.0).powi(2) + y.max(0.0).powi(2)).sqrt() - 14.0; // distance to a rounded square
                    let t = ((26.0 - d) / 48.0).within(0.0, 1.0);
                    soft[(j * N + i) * 4 + 3] = (t * t * (3.0 - 2.0 * t) * 255.0) as u8;
                }
            }
            let shadow = dc.CreateBitmap(
                D2D_SIZE_U { width: N as u32, height: N as u32 },
                Some(soft.as_ptr() as _),
                N as u32 * 4,
                &D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() },
            )?;

            // A point of light: white in the middle, blue at the edge.
            const M: usize = 96;
            let mut glow = vec![0u8; M * M * 4];
            for j in 0..M {
                for i in 0..M {
                    let d = (((i as f32 + 0.5) / 48.0 - 1.0).powi(2) + ((j as f32 + 0.5) / 48.0 - 1.0).powi(2)).sqrt().min(1.0);
                    let c = if d < 0.18 {
                        let k = d / 0.18;
                        [255.0 - 50.0 * k, 255.0 - 29.0 * k, 255.0, 1.0 - 0.45 * k]
                    } else {
                        let k = (d - 0.18) / 0.82;
                        [205.0 - 95.0 * k, 226.0 - 61.0 * k, 255.0, 0.55 * (1.0 - k)]
                    };
                    let p = (j * M + i) * 4;
                    for (at, v) in [c[2], c[1], c[0]].into_iter().enumerate() {
                        glow[p + at] = (v * c[3]) as u8;
                    }
                    glow[p + 3] = 0;
                }
            }
            let light = dc.CreateBitmap(
                D2D_SIZE_U { width: M as u32, height: M as u32 },
                Some(glow.as_ptr() as _),
                M as u32 * 4,
                &D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() },
            )?;

            let (mut sheet, mut glass, mut vs, mut ps, mut data, mut sampler, mut raster) = (None, None, None, None, None, None, None);
            d3d.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/bg.vs")), None, Some(&mut vs))?;
            d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/bg.ps_calm")), None, Some(&mut ps))?;
            d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/bg.ps_sheet_calm")), None, Some(&mut sheet))?;
            let mut copy = None;
            d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/bg.ps_copy")), None, Some(&mut copy))?;
            d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/bg.ps_glass")), None, Some(&mut glass))?;
            d3d.CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: 208,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    ..Default::default()
                },
                None,
                Some(&mut data),
            )?;
            d3d.CreateSamplerState(
                &D3D11_SAMPLER_DESC {
                    Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                },
                Some(&mut sampler),
            )?;
            d3d.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;
            let blank =
                view_of(&d3d, &upload(&d3d, &[(NIGHT[2] * 255.0) as u8, (NIGHT[1] * 255.0) as u8, (NIGHT[0] * 255.0) as u8, 255], 1, 1)?)?;
            let pass = Pass {
                vs: vs.unwrap(),
                ps: ps.unwrap(),
                sheet: sheet.unwrap(),
                copy: copy.unwrap(),
                live: Default::default(),
                asked: Default::default(),
                glass: glass.unwrap(),
                data: data.unwrap(),
                sampler: sampler.unwrap(),
                raster: raster.unwrap(),
                blank,
            };
            let inks = (0..INKS.len()).map(|_| dc.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)).collect::<Result<Vec<_>>>()?;
            Ok(Gfx {
                d3d,
                im,
                factory,
                dc,
                dw,
                solid,
                inks,
                round,
                folds: Default::default(),
                log: false,
                seen: Default::default(),
                through: Default::default(),
                target: None,
                swap: None,
                ready: HANDLE::default(),
                w: 0.0,
                h: 0.0,
                fonts: [const { None }; 3],
                cuts: Default::default(),
                normal: 16.0,
                formats: Default::default(),
                families: Default::default(),
                texts: Default::default(),
                softs: Default::default(),
                arcs: Default::default(),
                loom: Default::default(),
                layers: 0,
                aside: false,
                icons: Default::default(),
                strokes: Default::default(),
                shaped: Default::default(),
                etched: Default::default(),
                etching: Default::default(),
                more,
                blends: Default::default(),
                linear: Default::default(),
                picture: Default::default(),
                frost: Default::default(),
                dotted: Default::default(),
                sparks: Default::default(),
                glass: None,
                shadow,
                light,
                pass,
                stack: vec![],
                alpha: 1.0,
                mat: Matrix3x2::identity(),
                frame: 0,
                sheet: None,
                apart: false,
                still: false,
                scene: Scene::default(),
                shown: std::cell::Cell::new(0),
                leans: Default::default(),
                air: false,
                comp: None,
            })
        }
    }
    /// A second place to draw, for a small window beside the big one. Both use the same chip, so every picture is there only once.
    pub fn beside(&self) -> Result<Gfx> {
        unsafe {
            let dc = self.dc.GetDevice()?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            dc.SetUnitMode(D2D1_UNIT_MODE_PIXELS);
            dc.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let more = dc.cast::<ID2D1DeviceContext1>().ok();
            let inks = (0..INKS.len()).map(|_| dc.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None)).collect::<Result<Vec<_>>>()?;
            let solid = dc.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
            Ok(Gfx {
                d3d: self.d3d.clone(),
                im: self.im.clone(),
                factory: self.factory.clone(),
                dc,
                dw: self.dw.clone(),
                solid,
                inks,
                round: self.round.clone(),
                shadow: self.shadow.clone(),
                light: self.light.clone(),
                pass: self.pass.clone(),
                folds: Default::default(),
                log: self.log,
                seen: Default::default(),
                through: Default::default(),
                target: None,
                swap: None,
                ready: HANDLE::default(),
                w: 0.0,
                h: 0.0,
                fonts: self.fonts.clone(),
                cuts: self.cuts,
                normal: self.normal,
                formats: Default::default(),
                families: Default::default(),
                texts: Default::default(),
                softs: Default::default(),
                arcs: Default::default(),
                loom: Default::default(),
                layers: 0,
                aside: false,
                icons: Default::default(),
                strokes: Default::default(),
                shaped: Default::default(),
                etched: Default::default(),
                etching: Default::default(),
                more,
                blends: Default::default(),
                linear: Default::default(),
                picture: Default::default(),
                frost: Default::default(),
                dotted: Default::default(),
                sparks: Default::default(),
                glass: None,
                stack: vec![],
                alpha: 1.0,
                mat: Matrix3x2::identity(),
                frame: 0,
                sheet: None,
                apart: false,
                still: false,
                scene: Scene::default(),
                shown: std::cell::Cell::new(0),
                leans: Default::default(),
                air: true,
                comp: None,
            })
        }
    }
    /// Draws into a small window that has no frame and no ground: what isn't drawn on lets everything behind it through.
    pub fn on_air(&mut self, window: HWND, w: u32, h: u32) -> Result<()> {
        unsafe {
            let chip = self.d3d.cast::<IDXGIDevice>()?;
            let factory: IDXGIFactory2 = chip.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w.max(1),
                Height: h.max(1),
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
                ..Default::default()
            };
            let swap: IDXGISwapChain2 = factory.CreateSwapChainForComposition(&self.d3d, &desc, None)?.cast()?;
            swap.SetMaximumFrameLatency(1)?;
            let comp: IDCompositionDevice = DCompositionCreateDevice(&chip)?;
            let target = comp.CreateTargetForHwnd(window, true)?;
            let visual = comp.CreateVisual()?;
            visual.SetContent(&swap)?;
            target.SetRoot(&visual)?;
            comp.Commit()?;
            self.comp = Some((comp, target, visual));
            self.air = true;
            self.ready = swap.GetFrameLatencyWaitableObject();
            self.swap = Some(swap);
            (self.w, self.h) = (w.max(1) as f32, h.max(1) as f32);
            let tex = self.swap.as_ref().unwrap().GetBuffer(0)?;
            self.aim(tex)
        }
    }
    /// Lets go of the window it drew into.
    pub fn off_air(&mut self) {
        unsafe {
            self.dc.SetTarget(None);
            (self.target, self.sheet, self.glass, self.comp, self.swap) = (None, None, None, None, None);
            if !self.ready.is_invalid() {
                let _ = CloseHandle(std::mem::take(&mut self.ready));
            }
            self.im.Flush();
        }
    }
    /// Begins a picture without a ground. behind: what the frosted glass is made of.
    pub fn begin_clear(&mut self, behind: &Scene) {
        unsafe {
            self.frame += 1;
            self.layers = 0;
            if self.log {
                self.seen.borrow_mut().clear();
            }
            self.apart = false;
            self.stack.clear();
            self.alpha = 1.0;
            self.mat = Matrix3x2::identity();
            if self.need_glass() {
                self.behind(behind, Behind::Glass);
            }
            self.dc.BeginDraw();
            self.dc.SetTransform(&self.mat);
            self.dc.Clear(None);
        }
    }

    /* ---------- Where it draws ---------- */

    unsafe fn aim(&mut self, tex: ID3D11Texture2D) -> Result<()> {
        let mut view = None;
        self.d3d.CreateRenderTargetView(&tex, None, Some(&mut view))?;
        let bmp = self.dc.CreateBitmapFromDxgiSurface(
            &tex.cast::<IDXGISurface>()?,
            Some(&D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: FORMAT,
                    alphaMode: if self.air { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE },
                },
                dpiX: 96.0,
                dpiY: 96.0,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            }),
        )?;
        self.dc.SetTarget(&bmp);
        self.target = Some(Target { tex, view: view.unwrap(), bmp });
        Ok(())
    }
    /// Draws into memory instead of a window, for tests.
    pub fn off_screen(&mut self, w: u32, h: u32) -> Result<()> {
        unsafe {
            self.dc.SetTarget(None);
            self.target = None;
            self.sheet = None;
            self.glass = None;
            let tex = self.canvas(w, h)?;
            (self.w, self.h) = (w as f32, h as f32);
            self.aim(tex)
        }
    }
    /// From here until paint_end(), everything is drawn into a picture of its own instead of on the screen. Not while the screen is being
    /// drawn.
    pub fn paint_begin(&mut self, w: u32, h: u32, ground: Colour) -> Result<Sitting> {
        unsafe {
            let tex = self.canvas(w, h)?;
            let bmp = self.dc.CreateBitmapFromDxgiSurface(
                &tex.cast::<IDXGISurface>()?,
                Some(&D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                    ..Default::default()
                }),
            )?;
            let (size, glass) = ((self.w, self.h), self.glass.take());
            self.aside = true;
            (self.w, self.h) = (w as f32, h as f32);
            self.stack.clear();
            self.alpha = 1.0;
            self.mat = Matrix3x2::identity();
            self.dc.SetTarget(&bmp);
            self.dc.BeginDraw();
            self.dc.SetTransform(&self.mat);
            self.dc.Clear(Some(&D2D1_COLOR_F { r: ground[0], g: ground[1], b: ground[2], a: 1.0 }));
            Ok(Sitting { tex, size, glass })
        }
    }
    /// The picture is done: gives back its pixels.
    pub fn paint_end(&mut self, s: Sitting) -> Result<Vec<u8>> {
        unsafe {
            let done = self.dc.EndDraw(None, None);
            match &self.target {
                Some(t) => self.dc.SetTarget(&t.bmp),
                None => self.dc.SetTarget(None),
            }
            (self.w, self.h) = s.size;
            self.aside = false;
            self.glass = s.glass;
            self.stack.clear();
            self.alpha = 1.0;
            self.mat = Matrix3x2::identity();
            done?;
            self.read(&s.tex)
        }
    }
    /// Something to draw on that can be used as a picture afterwards.
    unsafe fn canvas(&self, w: u32, h: u32) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut tex = None;
        self.d3d.CreateTexture2D(&desc, None, Some(&mut tex))?;
        tex.ok_or(Error::from(E_FAIL))
    }
    unsafe fn need_sheet(&mut self) -> bool {
        if self.sheet.is_none() {
            self.sheet = (|| -> Result<Sheet> {
                let tex = self.canvas(self.w as u32, self.h as u32)?;
                let bmp = self.dc.CreateBitmapFromDxgiSurface(
                    &tex.cast::<IDXGISurface>()?,
                    Some(&D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: BGRA,
                        dpiX: 96.0,
                        dpiY: 96.0,
                        bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                        ..Default::default()
                    }),
                )?;
                let mut under = None;
                self.d3d.CreateRenderTargetView(&tex, None, Some(&mut under))?;
                Ok(Sheet { view: view_of(&self.d3d, &tex)?, under: under.ok_or(Error::from(E_FAIL))?, bmp, good: false })
            })()
            .ok();
        }
        self.sheet.is_some()
    }
    unsafe fn need_glass(&mut self) -> bool {
        if self.glass.is_none() {
            self.glass = (|| -> Result<Glass> {
                let (w, h) = ((self.w / 8.0).ceil().max(1.0) as u32, (self.h / 8.0).ceil().max(1.0) as u32);
                let tex = self.canvas(w, h)?;
                let mut view = None;
                self.d3d.CreateRenderTargetView(&tex, None, Some(&mut view))?;
                Ok(Glass {
                    view: view.ok_or(Error::from(E_FAIL))?,
                    bmp: self.dc.CreateBitmapFromDxgiSurface(
                        &tex.cast::<IDXGISurface>()?,
                        Some(&D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() }),
                    )?,
                    w: w as f32,
                    h: h as f32,
                })
            })()
            .ok();
        }
        self.glass.is_some()
    }
    /// Draws into a window.
    pub fn on_window(&mut self, window: HWND, w: u32, h: u32) -> Result<()> {
        unsafe {
            let factory: IDXGIFactory2 = self.d3d.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: w.max(1),
                Height: h.max(1),
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_NONE,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                Flags: DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT.0 as u32,
                ..Default::default()
            };
            let swap: IDXGISwapChain2 = factory.CreateSwapChainForHwnd(&self.d3d, window, &desc, None, None)?.cast()?;
            factory.MakeWindowAssociation(window, DXGI_MWA_NO_ALT_ENTER | DXGI_MWA_NO_WINDOW_CHANGES)?;
            swap.SetMaximumFrameLatency(1)?;
            self.ready = swap.GetFrameLatencyWaitableObject();
            self.swap = Some(swap);
            (self.w, self.h) = (w.max(1) as f32, h.max(1) as f32);
            let tex = self.swap.as_ref().unwrap().GetBuffer(0)?;
            self.aim(tex)
        }
    }
    pub fn resize(&mut self, w: u32, h: u32) -> Result<()> {
        unsafe {
            let (w, h) = (w.max(1), h.max(1));
            if (w as f32, h as f32) == (self.w, self.h) {
                return Ok(());
            }
            self.dc.SetTarget(None);
            self.target = None;
            self.sheet = None;
            self.glass = None;
            self.im.ClearState();
            self.im.Flush();
            let Some(swap) = self.swap.clone() else { return self.off_screen(w, h) };
            swap.ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG_FRAME_LATENCY_WAITABLE_OBJECT)?;
            (self.w, self.h) = (w as f32, h as f32);
            self.aim(swap.GetBuffer(0)?)
        }
    }
    /// Shows what was drawn. Returns an error if the graphics chip was taken away, for example by a driver update.
    pub fn show(&self) -> Result<()> {
        self.shown.set(self.shown.get() + 1);
        unsafe {
            match &self.swap {
                Some(s) => s.Present(1, DXGI_PRESENT(0)).ok(),
                None => Ok(()),
            }
        }
    }
    /// Waits until the chip has drawn everything it was asked for. Only tests need that: they draw much faster than any screen shows.
    pub fn catch_up(&self) {
        unsafe {
            let mut q = None;
            if self.d3d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut q)).is_err() {
                return;
            }
            let Some(q) = q else { return };
            self.im.End(&q);
            let t = std::time::Instant::now();
            loop {
                let mut done = 0i32;
                let _ = self.im.GetData(&q, Some(&mut done as *mut _ as _), 4, 0);
                if done != 0 || t.elapsed().as_secs() > 10 {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_micros(200));
            }
        }
    }
    /// Reads the picture back, for tests: blue, green, red, how solid.
    pub fn pixels(&self) -> Result<Vec<u8>> {
        self.read(&self.target.as_ref().unwrap().tex)
    }
    /// Reads a texture back.
    pub fn read(&self, tex: &ID3D11Texture2D) -> Result<Vec<u8>> {
        unsafe {
            let mut d = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut d);
            let (w, h) = (d.Width, d.Height);
            let desc = D3D11_TEXTURE2D_DESC {
                Width: w,
                Height: h,
                MipLevels: 1,
                ArraySize: 1,
                Format: FORMAT,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Usage: D3D11_USAGE_STAGING,
                BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
                MiscFlags: 0,
            };
            let mut copy = None;
            self.d3d.CreateTexture2D(&desc, None, Some(&mut copy))?;
            let copy: ID3D11Texture2D = copy.unwrap();
            self.im.CopyResource(&copy, tex);
            let mut map = D3D11_MAPPED_SUBRESOURCE::default();
            self.im.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut map))?;
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                out.extend_from_slice(std::slice::from_raw_parts(
                    (map.pData as *const u8).add((y * map.RowPitch) as usize),
                    w as usize * 4,
                ));
            }
            self.im.Unmap(&copy, 0);
            if !self.air {
                for p in out.chunks_exact_mut(4) {
                    p[3] = 255;
                }
            }
            Ok(out)
        }
    }
    /// Makes a picture from a texture that another thread filled.
    pub fn picture(
        &self,
        tex: &ID3D11Texture2D,
        small: Option<&ID3D11Texture2D>,
        glow: Option<&ID3D11Texture2D>,
        tint: [f32; 3],
        bright: f32,
    ) -> Result<Pic> {
        unsafe {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            tex.GetDesc(&mut desc);
            let shown = |t: &ID3D11Texture2D| -> Result<ID2D1Bitmap1> {
                self.dc.CreateBitmapFromDxgiSurface(
                    &t.cast::<IDXGISurface>()?,
                    Some(&D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() }),
                )
            };
            let squeezed = desc.Format == DXGI_FORMAT_BC7_UNORM;
            let flat = RefCell::new(if squeezed { None } else { Some(shown(tex)?) });
            let glow = glow.and_then(|t| shown(t).ok());
            let small = match small {
                Some(t) => {
                    let mut d = D3D11_TEXTURE2D_DESC::default();
                    t.GetDesc(&mut d);
                    Some((view_of(&self.d3d, t)?, d.Width as f32))
                }
                None => None,
            };
            Ok(Pic {
                view: view_of(&self.d3d, tex)?,
                flat,
                squeezed,
                w: desc.Width as f32,
                h: desc.Height as f32,
                small,
                glow,
                tint,
                bright,
                photo: false,
            })
        }
    }

    /* ---------- One picture on the screen ---------- */

    pub fn begin(&mut self, scene: &Scene) {
        unsafe {
            self.frame += 1;
            self.layers = 0;
            if self.log {
                self.seen.borrow_mut().clear();
            }
            self.unfold_now();
            self.leans.set(false);
            self.apart = std::mem::take(&mut self.still) && self.need_sheet();
            self.stack.clear();
            self.alpha = 1.0;
            self.mat = Matrix3x2::identity();
            if self.need_glass() {
                self.behind(scene, Behind::Glass);
            }
            if self.apart {
                self.scene = scene.clone();
                self.dc.SetTarget(&self.sheet.as_ref().unwrap().bmp);
                self.dc.BeginDraw();
                self.dc.SetTransform(&self.mat);
                self.dc.Clear(None);
                return;
            }
            if let Some(s) = &mut self.sheet {
                s.good = false;
            }
            self.behind(scene, Behind::Plain);
            self.dc.BeginDraw();
            self.dc.SetTransform(&self.mat);
        }
    }
    /// Only the background moved: puts it under the interface that's still on the sheet.
    pub fn again(&self, scene: &Scene) {
        unsafe {
            self.behind(scene, Behind::Sheet);
        }
    }
    /// The programs with the weather in them, once they're ready. The chip's driver goes on working on them after they're made, so they get
    /// a moment more.
    fn live(&self) -> Option<&Live> {
        if let Some(l) = self.pass.live.get() {
            return Some(l).filter(|l| self.swap.is_none() || l.at.elapsed().as_secs_f32() > 0.3);
        }
        if self.pass.asked.swap(true, std::sync::atomic::Ordering::Relaxed) {
            return None;
        }
        let (d3d, to) = (Chip(self.d3d.clone()), self.pass.live.clone());
        let work = move || {
            let d3d = d3d;
            if let Some(l) = unsafe { Live::new(&d3d.0) } {
                let _ = to.set(l);
            }
        };
        if self.swap.is_none() {
            work();
            return self.pass.live.get();
        } // a test wants the same picture every time
        std::thread::spawn(work);
        None
    }
    /// Asks for a squeezed picture as one to draw with. It's there from the next picture of the screen on, and as long as somebody asks.
    pub fn unfold(&self, p: &Rc<Pic>) -> bool {
        if !p.squeezed {
            return true;
        }
        let mut l = self.folds.borrow_mut();
        match l.iter_mut().find(|f| Rc::ptr_eq(&f.0, p)) {
            Some(f) => f.1 = self.frame,
            None => l.push((p.clone(), self.frame)),
        }
        p.flat.borrow().is_some()
    }
    unsafe fn unfold_now(&self) {
        unsafe {
            let mut l = self.folds.borrow_mut();
            if l.is_empty() {
                return;
            }
            l.retain(|(p, last)| {
                let keep = self.frame - last < 40;
                if !keep {
                    p.flat.replace(None);
                }
                keep
            });
            for (p, _) in l.iter().filter(|f| f.0.flat.borrow().is_none()) {
                if let Ok(b) = self.plain_of(p) {
                    p.flat.replace(Some(b));
                }
            }
        }
    }
    /// The chip itself makes a plain picture from a squeezed one.
    unsafe fn plain_of(&self, p: &Pic) -> Result<ID2D1Bitmap1> {
        unsafe {
            let (w, h) = (p.w as u32, p.h as u32);
            let tex = self.canvas(w, h)?;
            let mut view = None;
            self.d3d.CreateRenderTargetView(&tex, None, Some(&mut view))?;
            let im = &self.im;
            im.OMSetRenderTargets(Some(&[view]), None);
            im.OMSetBlendState(None, None, u32::MAX);
            im.RSSetState(&self.pass.raster);
            im.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: p.w,
                Height: p.h,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            im.IASetInputLayout(None);
            im.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            im.VSSetShader(&self.pass.vs, None);
            im.PSSetShader(&self.pass.copy, None);
            im.PSSetSamplers(0, Some(&[Some(self.pass.sampler.clone())]));
            im.PSSetShaderResources(0, Some(&[Some(p.view.clone())]));
            im.Draw(3, 0);
            im.PSSetShaderResources(0, Some(&[None]));
            im.OMSetRenderTargets(None, None);
            self.dc.CreateBitmapFromDxgiSurface(
                &tex.cast::<IDXGISurface>()?,
                Some(&D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                }),
            )
        }
    }
    pub fn sheet_good(&self) -> bool {
        self.sheet.as_ref().is_some_and(|s| s.good)
    }
    unsafe fn behind(&self, scene: &Scene, how: Behind) {
        let (view, w, h) = match (how, &self.glass) {
            (Behind::Glass, Some(g)) => (g.view.clone(), g.w, g.h),
            _ => (self.target.as_ref().unwrap().view.clone(), self.w, self.h),
        };
        let sheet = how == Behind::Sheet;
        let of = |p: &Option<Rc<Pic>>| match p {
            Some(p) => (
                Some(p.view.clone()),
                Some(p.small.as_ref().map_or(p.view.clone(), |s| s.0.clone())),
                [
                    p.shape(),
                    if p.shape() < 1.12 {
                        1.0
                    } else if p.shape() > 2.5 {
                        2.0
                    } else {
                        0.0
                    },
                    p.small.as_ref().map_or(p.w, |s| s.1),
                    0.0,
                ],
            ),
            None => (Some(self.pass.blank.clone()), Some(self.pass.blank.clone()), [1.78, 0.0, 1.0, 0.0]),
        };
        let ((av, asmall, a1), (bv, bsmall, b1)) = (of(&scene.a), of(&scene.b));
        let s = scene.sky.data();
        let data: [[f32; 4]; 13] = [
            scene.a_move,
            a1,
            scene.b_move,
            b1,
            [scene.fade, scene.blur, scene.dim, scene.shade],
            [self.w, self.h, scene.time, scene.banner],
            [scene.night[0], scene.night[1], scene.night[2], scene.scroll],
            s[0],
            s[1],
            s[2],
            s[3],
            s[4],
            s[5],
        ];
        let live = if s[4][3] > 0.0 && how != Behind::Glass { self.live() } else { None };
        let im = &self.im;
        im.UpdateSubresource(&self.pass.data, 0, None, data.as_ptr() as _, 0, 0);
        im.OMSetRenderTargets(Some(&[Some(view)]), None);
        im.OMSetBlendState(None, None, u32::MAX);
        im.RSSetState(&self.pass.raster);
        im.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w, Height: h, MinDepth: 0.0, MaxDepth: 1.0 }]));
        im.IASetInputLayout(None);
        im.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        im.VSSetShader(&self.pass.vs, None);
        im.PSSetShader(
            match how {
                Behind::Sheet => live.map_or(&self.pass.sheet, |l| &l.sheet),
                Behind::Glass => &self.pass.glass,
                _ => live.map_or(&self.pass.ps, |l| &l.ps),
            },
            None,
        );
        im.PSSetConstantBuffers(0, Some(&[Some(self.pass.data.clone())]));
        im.PSSetSamplers(0, Some(&[Some(self.pass.sampler.clone())]));
        im.PSSetShaderResources(0, Some(&[av, bv, asmall, bsmall, self.sheet.as_ref().filter(|_| sheet).map(|s| s.view.clone())]));
        im.Draw(3, 0);
        im.PSSetShaderResources(0, Some(&[None, None, None, None, None]));
        im.OMSetRenderTargets(None, None);
    }
    /// Whether this picture goes on the sheet first.
    pub fn apart(&self) -> bool {
        self.apart
    }
    /// Draws on top of a picture that's done, until end().
    pub fn over(&mut self) {
        unsafe {
            self.stack.clear();
            self.alpha = 1.0;
            self.mat = Matrix3x2::identity();
            self.dc.BeginDraw();
            self.dc.SetTransform(&self.mat);
        }
    }
    /// From here on without what was shifted, turned or faded before.
    pub fn plainly(&mut self, alpha: f32) {
        self.alpha = alpha;
        self.mat = Matrix3x2::identity();
        unsafe {
            self.dc.SetTransform(&self.mat);
        }
    }
    /// Nothing is turned or made larger right now.
    pub fn upright(&self) -> bool {
        let m = &self.mat;
        m.M12.abs() + m.M21.abs() < 1e-4 && (m.M11 - 1.0).abs() + (m.M22 - 1.0).abs() < 1e-3
    }
    pub fn end(&mut self) -> Result<()> {
        unsafe {
            let done = self.dc.EndDraw(None, None);
            if self.apart {
                self.apart = false;
                self.dc.SetTarget(&self.target.as_ref().unwrap().bmp);
                if let Some(s) = &mut self.sheet {
                    s.good = done.is_ok();
                }
                let scene = std::mem::take(&mut self.scene);
                self.behind(&scene, Behind::Sheet);
            }
            if self.frame % 240 == 0 {
                // forget text that hasn't been on screen for a while
                let now = self.frame;
                let mut texts = self.texts.borrow_mut();
                if texts.len() > 500 {
                    texts.retain(|_, k| now - k.frame < 240);
                }
            }
            done
        }
    }

    /* ---------- Moving, fading and cutting ---------- */

    /// Gives back the memory that the chip's driver only keeps in reserve. For when nothing moves.
    pub fn rest(&self) {
        self.softs.borrow_mut().clear();
        self.arcs.borrow_mut().clear();
        *self.loom.borrow_mut() = None;
        unsafe {
            if let Ok(d) = self.dc.GetDevice() {
                d.ClearResources(0);
            }
            self.im.ClearState();
            if let Ok(d) = self.d3d.cast::<IDXGIDevice3>() {
                d.Trim();
            }
        }
    }
    /// How much of the chip's own memory this program uses, in MB.
    pub fn chip_memory(&self) -> f64 {
        unsafe {
            let mut i = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
            let a = self.d3d.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.cast::<IDXGIAdapter3>());
            let _ = a.and_then(|a| a.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut i));
            i.CurrentUsage as f64 / 1048576.0
        }
    }
    /// Waits until the graphics chip is done, to measure it.
    pub fn flush(&self) -> Result<()> {
        unsafe {
            let mut q = None;
            self.d3d.CreateQuery(&D3D11_QUERY_DESC { Query: D3D11_QUERY_EVENT, MiscFlags: 0 }, Some(&mut q))?;
            let q = q.unwrap();
            self.im.End(&q);
            let mut done = BOOL(0);
            while !done.as_bool() {
                self.im.GetData(&q, Some(&mut done as *mut _ as _), 4, 0)?;
                std::hint::spin_loop();
            }
            Ok(())
        }
    }

    pub fn save(&mut self) {
        self.stack.push((self.alpha, self.mat));
    }
    pub fn restore(&mut self) {
        if let Some((a, m)) = self.stack.pop() {
            self.alpha = a;
            self.mat = m;
            unsafe {
                self.dc.SetTransform(&m);
            }
        }
    }
    pub fn fade(&mut self, a: f32) {
        self.alpha *= a.within(0.0, 1.0);
    }
    fn turn(&mut self, m: Matrix3x2) {
        self.mat = m * self.mat;
        unsafe {
            self.dc.SetTransform(&self.mat);
        }
    }
    pub fn shift(&mut self, x: f32, y: f32) {
        self.turn(Matrix3x2::translation(x, y));
    }
    /// Makes it narrower, towards x: something that turns around.
    pub fn squeeze(&mut self, x: f32, s: f32) {
        self.turn(Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: 1.0, M31: x - x * s, M32: 0.0 });
    }
    pub fn zoom(&mut self, x: f32, y: f32, s: f32) {
        self.turn(Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: x - x * s, M32: y - y * s });
    }
    /// Turns something a little towards a point, as if it were a card in your hand: lx and ly go from -1 to 1.
    pub fn lean(&mut self, x: f32, y: f32, lx: f32, ly: f32) {
        let ((sx, cx), (sy, cy)) = ((ly * 0.27).sin_cos(), (lx * 0.27).sin_cos());
        let (a, b, d) = (cy, sx * sy * 0.7, cx);
        self.turn(Matrix3x2 { M11: a, M12: b, M21: b, M22: d, M31: x - x * a - y * b, M32: y - x * b - y * d });
    }
    /// From here on, everything is drawn in units of s, counted from x and y.
    pub fn lens(&mut self, x: f32, y: f32, s: f32) {
        self.turn(Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: x, M32: y });
    }
    pub fn spin(&mut self, x: f32, y: f32, degrees: f32) {
        let (s, c) = degrees.to_radians().sin_cos();
        self.turn(Matrix3x2 { M11: c, M12: s, M21: -s, M22: c, M31: x - x * c + y * s, M32: y - x * s - y * c });
    }
    /// Where something ends up on the screen, for clicks.
    pub fn on_screen(&self, a: R) -> R {
        r(a.x * self.mat.M11 + self.mat.M31, a.y * self.mat.M22 + self.mat.M32, a.w * self.mat.M11, a.h * self.mat.M22)
    }
    pub fn clip(&mut self, a: R) {
        unsafe {
            self.dc.PushAxisAlignedClip(&a.d2d(), D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
    }
    pub fn unclip(&mut self) {
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }
    /// Cuts to a rectangle whose edges fade out: left, top, right, bottom.
    pub fn soft_clip(&mut self, a: R, edges: [f32; 4]) {
        self.group(a, edges, 1.0);
    }
    /// Everything until unsoft() fades as one thing.
    pub fn group(&mut self, a: R, [left, top, right, bottom]: [f32; 4], strength: f32) {
        #[cfg(feature = "measure")]
        if off("layer") {
            return;
        }
        unsafe {
            let across = left > 0.0 || right > 0.0;
            let (p0, p1, len, e0, e1) = if across {
                (Vector2 { X: a.x, Y: 0.0 }, Vector2 { X: a.right(), Y: 0.0 }, a.w, left, right)
            } else {
                (Vector2 { X: 0.0, Y: a.y }, Vector2 { X: 0.0, Y: a.bottom() }, a.h, top, bottom)
            };
            let stops = [
                (0.0, white(if e0 > 0.0 { 0.0 } else { 1.0 })),
                ((e0 / len).min(0.5), white(1.0)),
                (1.0 - (e1 / len).min(0.5), white(1.0)),
                (1.0, white(if e1 > 0.0 { 0.0 } else { 1.0 })),
            ];
            let brush = if left + top + right + bottom > 0.0 { self.blend_brush(p0, p1, &stops, 1.0) } else { None };
            let layer = D2D1_LAYER_PARAMETERS1 {
                contentBounds: a.d2d(),
                geometricMask: Default::default(),
                maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                maskTransform: Matrix3x2::identity(),
                opacity: strength.within(0.0, 1.0),
                opacityBrush: std::mem::ManuallyDrop::new(brush.map(|b| b.into())),
                layerOptions: D2D1_LAYER_OPTIONS1_NONE,
            };
            self.dc.PushLayer(&layer, None);
            self.layers += 1;
            drop(std::mem::ManuallyDrop::into_inner(layer.opacityBrush));
        }
    }
    pub fn unsoft(&mut self) {
        #[cfg(feature = "measure")]
        if off("layer") {
            return;
        }
        unsafe {
            self.dc.PopLayer();
            self.layers = self.layers.saturating_sub(1);
        }
    }
    /// Draws many thin curves and dots at once: for the chip thousands are no more work than one. They fade at the top and the bottom like
    /// in soft_clip: edges has where that begins and how high it is, from the top and from the bottom. False: they have to be drawn one by
    /// one, because a layer is open or something else than the screen is drawn on.
    pub fn threads(&mut self, list: &[Thread], edges: [f32; 4]) -> bool {
        if self.layers > 0 || self.aside {
            return false;
        }
        if list.is_empty() || self.alpha < 0.003 {
            return true;
        }
        unsafe {
            let Some(on) = (if self.apart { self.sheet.as_ref().map(|s| &s.under) } else { self.target.as_ref().map(|t| &t.view) }) else {
                return false;
            };
            let mut loom = self.loom.borrow_mut();
            let Some(loom) = loom.get_or_insert_with(|| Loom::new(&self.d3d).ok()) else { return false };
            if loom.list.as_ref().is_none_or(|l| l.2 < list.len()) {
                let room = list.len().next_power_of_two().max(512);
                let made = (|| -> Result<_> {
                    let (mut buffer, mut view) = (None, None);
                    self.d3d.CreateBuffer(
                        &D3D11_BUFFER_DESC {
                            ByteWidth: (room * size_of::<Thread>()) as u32,
                            Usage: D3D11_USAGE_DYNAMIC,
                            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                            ..Default::default()
                        },
                        None,
                        Some(&mut buffer),
                    )?;
                    let buffer: ID3D11Buffer = buffer.ok_or(Error::from(E_FAIL))?;
                    let mut look = D3D11_SHADER_RESOURCE_VIEW_DESC {
                        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                        ViewDimension: D3D11_SRV_DIMENSION_BUFFER,
                        ..Default::default()
                    };
                    look.Anonymous.Buffer.Anonymous1.FirstElement = 0;
                    look.Anonymous.Buffer.Anonymous2.NumElements = (room * 3) as u32;
                    self.d3d.CreateShaderResourceView(&buffer, Some(&look), Some(&mut view))?;
                    Ok((buffer, view.ok_or(Error::from(E_FAIL))?, room))
                })();
                match made {
                    Ok(l) => loom.list = Some(l),
                    Err(_) => return false,
                }
            }
            let Some((buffer, rows, _)) = &loom.list else { return false };
            // What came before has to be on the picture first.
            if self.dc.Flush(None, None).is_err() {
                return false;
            }
            let im = &self.im;
            let mut door = D3D11_MAPPED_SUBRESOURCE::default();
            if im.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut door)).is_err() {
                return false;
            }
            let (m, alpha) = (self.mat, self.alpha);
            let large = m.M11.hypot(m.M12);
            let to = std::slice::from_raw_parts_mut(door.pData as *mut Thread, list.len());
            for (to, t) in to.iter_mut().zip(list) {
                let at = |p: [f32; 2]| [p[0] * m.M11 + p[1] * m.M21 + m.M31, p[0] * m.M12 + p[1] * m.M22 + m.M32];
                let c = t.colour;
                let k = c[3] * alpha;
                let place = t.dot < 1.5;
                *to = Thread {
                    from: at(t.from),
                    bends: if place { at(t.bends) } else { t.bends },
                    to: if place {
                        at(t.to)
                    } else if t.dot > 3.5 {
                        [t.to[0] * large, 0.0]
                    } else {
                        t.to
                    },
                    half: t.half * large,
                    dot: t.dot,
                    colour: [c[0] * k, c[1] * k, c[2] * k, k],
                };
            }
            im.Unmap(buffer, 0);
            let data = [[self.w, self.h, edges[0], edges[2]], [edges[1], edges[3], 0.0, 0.0]];
            im.UpdateSubresource(&loom.data, 0, None, data.as_ptr() as _, 0, 0);
            im.OMSetRenderTargets(Some(&[Some(on.clone())]), None);
            im.OMSetBlendState(&loom.blend, None, u32::MAX);
            im.RSSetState(&self.pass.raster);
            im.RSSetViewports(Some(&[D3D11_VIEWPORT {
                TopLeftX: 0.0,
                TopLeftY: 0.0,
                Width: self.w,
                Height: self.h,
                MinDepth: 0.0,
                MaxDepth: 1.0,
            }]));
            im.IASetInputLayout(None);
            im.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            im.VSSetShader(&loom.vs, None);
            im.PSSetShader(&loom.ps, None);
            im.VSSetConstantBuffers(0, Some(&[Some(loom.data.clone())]));
            im.PSSetConstantBuffers(0, Some(&[Some(loom.data.clone())]));
            im.VSSetShaderResources(0, Some(&[Some(rows.clone())]));
            im.DrawInstanced(42, list.len() as u32, 0, 0);
            im.VSSetShaderResources(0, Some(&[None]));
            im.OMSetBlendState(None, None, u32::MAX);
            im.OMSetRenderTargets(None, None);
            true
        }
    }

    /* ---------- Shapes ---------- */

    fn ink(&self, c: Colour) -> &ID2D1SolidColorBrush {
        unsafe {
            self.solid.SetColor(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] * self.alpha });
        }
        &self.solid
    }
    pub(crate) fn rounded(a: R, radius: f32) -> D2D1_ROUNDED_RECT {
        let most = (a.w / 2.0).min(a.h / 2.0);
        let k = (radius.min(most) * THEME.get().round).min(most).max(0.0);
        D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: k, radiusY: k }
    }
    pub fn fill(&self, a: R, c: Colour) {
        unsafe {
            self.dc.FillRectangle(&a.d2d(), self.ink(c));
        }
    }
    pub fn block(&self, a: R, radius: f32, c: Colour) {
        #[cfg(feature = "measure")]
        if off("block") {
            return;
        }
        unsafe {
            self.dc.FillRoundedRectangle(&Self::rounded(a, radius), self.ink(c));
        }
    }
    pub fn frame(&self, a: R, radius: f32, width: f32, c: Colour) {
        #[cfg(feature = "measure")]
        if off("frame") {
            return;
        }
        unsafe {
            self.dc.DrawRoundedRectangle(&Self::rounded(a, radius), self.ink(c), width, None);
        }
    }
    /// A shape with round ends, whatever the corners of everything else are.
    pub fn pill_shape(&self, a: R, c: Colour) {
        let k = (a.w / 2.0).min(a.h / 2.0);
        unsafe {
            self.dc.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: a.d2d(), radiusX: k, radiusY: k }, self.ink(c));
        }
    }
    pub fn dot(&self, x: f32, y: f32, radius: f32, c: Colour) {
        #[cfg(feature = "measure")]
        if off("dot") {
            return;
        }
        unsafe {
            self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius }, self.ink(c));
        }
    }
    pub fn ring(&self, x: f32, y: f32, radius: f32, width: f32, c: Colour) {
        #[cfg(feature = "measure")]
        if off("ring") {
            return;
        }
        unsafe {
            self.dc.DrawEllipse(
                &D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius },
                self.ink(c),
                width,
                None,
            );
        }
    }
    pub fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Colour) {
        #[cfg(feature = "measure")]
        if off("line") {
            return;
        }
        unsafe {
            self.dc.DrawLine(Vector2 { X: x0, Y: y0 }, Vector2 { X: x1, Y: y1 }, self.ink(c), width, &self.round);
        }
    }
    /// Part of a circle, for progress. From the top, clockwise, 0 to 1.
    pub fn arc(&self, x: f32, y: f32, radius: f32, part: f32, width: f32, c: Colour) {
        unsafe {
            if c[3] * self.alpha < 0.003 || radius <= 0.0 {
                return;
            }
            // While it stays the same it's made once. One that grows is another one in every picture.
            let m = Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: x, M32: y } * self.mat;
            let large = m.M11.hypot(m.M12).max(m.M21.hypot(m.M22)).max(0.02);
            let step = (large.log2() * 2.0).ceil() as i32;
            let key = (radius.to_bits(), part.to_bits(), width.to_bits(), step);
            let mut arcs = self.arcs.borrow_mut();
            if let Some((Some(g), used)) = arcs.get_mut(&key)
                && let Some(more) = &self.more
            {
                *used = self.frame;
                self.dc.SetTransform(&m);
                more.DrawGeometryRealization(&*g, self.ink(c));
                self.dc.SetTransform(&self.mat);
                return;
            }
            let end = part.within(0.0, 0.9999) * std::f32::consts::TAU;
            let Ok(path) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = path.Open() else { return };
            sink.BeginFigure(Vector2 { X: 0.0, Y: -radius }, D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddArc(&D2D1_ARC_SEGMENT {
                point: Vector2 { X: radius * end.sin(), Y: -radius * end.cos() },
                size: D2D_SIZE_F { width: radius, height: radius },
                rotationAngle: 0.0,
                sweepDirection: D2D1_SWEEP_DIRECTION_CLOCKWISE,
                arcSize: if end > std::f32::consts::PI { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
            });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_err() {
                return;
            }
            self.dc.SetTransform(&m);
            self.dc.DrawGeometry(&path, self.ink(c), width, &self.round);
            self.dc.SetTransform(&self.mat);
            // The second time in a row it's worth keeping.
            if arcs.len() > 120 {
                let now = self.frame;
                arcs.retain(|_, k| now - k.1 < 60);
            }
            let before = arcs.get(&key).is_some_and(|k| k.1 != self.frame);
            let made = match &self.more {
                Some(more) if before => {
                    more.CreateStrokedGeometryRealization(&path, 0.12 / 2f32.powf(step as f32 / 2.0), width, &self.round).ok()
                }
                _ => None,
            };
            arcs.insert(key, (made, self.frame));
        }
    }

    /// A line that bends towards two points on its way.
    pub fn curve(&self, from: (f32, f32), a: (f32, f32), b: (f32, f32), to: (f32, f32), width: f32, c: Colour) {
        unsafe {
            let v = |p: (f32, f32)| Vector2 { X: p.0, Y: p.1 };
            let Ok(path) = self.factory.CreatePathGeometry() else { return };
            let Ok(sink) = path.Open() else { return };
            sink.BeginFigure(v(from), D2D1_FIGURE_BEGIN_HOLLOW);
            sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(a), point2: v(b), point3: v(to) });
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            if sink.Close().is_ok() {
                self.dc.DrawGeometry(&path, self.ink(c), width, &self.round);
            }
        }
    }
    /// Fills a box with small dots, step apart. at is where one of them is.
    pub fn dots(&self, a: R, at: (f32, f32), step: f32, strength: f32) {
        unsafe {
            const N: usize = 64;
            let mut kept = self.dotted.borrow_mut();
            if kept.is_none() {
                let mut px = vec![0u8; N * N * 4];
                for y in 0..N {
                    for x in 0..N {
                        let d = (x as f32 - 31.5).hypot(y as f32 - 31.5);
                        let v = ((1.9 - d).within(0.0, 1.0) * 255.0) as u8;
                        px[(y * N + x) * 4..][..4].fill(v);
                    }
                }
                *kept = (|| {
                    let bmp = self
                        .dc
                        .CreateBitmap(
                            D2D_SIZE_U { width: N as u32, height: N as u32 },
                            Some(px.as_ptr() as _),
                            N as u32 * 4,
                            &D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() },
                        )
                        .ok()?;
                    self.dc
                        .CreateBitmapBrush(
                            &bmp,
                            Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 {
                                extendModeX: D2D1_EXTEND_MODE_WRAP,
                                extendModeY: D2D1_EXTEND_MODE_WRAP,
                                interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                            }),
                            None,
                        )
                        .ok()
                })();
            }
            let Some(b) = &*kept else { return };
            let k = step / N as f32;
            b.SetOpacity(strength * self.alpha);
            b.SetTransform(&Matrix3x2 { M11: k, M12: 0.0, M21: 0.0, M22: k, M31: at.0 - step / 2.0, M32: at.1 - step / 2.0 });
            self.dc.FillRectangle(&a.d2d(), b);
        }
    }

    fn stops(&self, stops: &[(f32, Colour)]) -> Option<ID2D1GradientStopCollection> {
        unsafe {
            let mut kept = self.blends.borrow_mut();
            if kept.len() > 200 {
                kept.clear();
            }
            Some(match kept.entry(look_of(stops)) {
                std::collections::hash_map::Entry::Occupied(e) => e.get().clone(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let list: Vec<_> = stops
                        .iter()
                        .map(|(at, c)| D2D1_GRADIENT_STOP { position: *at, color: D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] } })
                        .collect();
                    let base: &ID2D1RenderTarget = &self.dc;
                    e.insert(base.CreateGradientStopCollection(&list, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?).clone()
                }
            })
        }
    }
    /// Colour that spreads from a point, as an oval.
    pub fn glow(&self, a: R, at: (f32, f32), size: (f32, f32), stops: &[(f32, Colour)]) {
        unsafe {
            let row = Row::of(stops);
            let Some(set) = self.stops(row.list()) else { return };
            let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: Vector2 { X: at.0, Y: at.1 },
                gradientOriginOffset: Vector2::default(),
                radiusX: size.0,
                radiusY: size.1,
            };
            if let Ok(b) = self.dc.CreateRadialGradientBrush(
                &p,
                Some(&D2D1_BRUSH_PROPERTIES { opacity: self.alpha * row.strong, transform: Matrix3x2::identity() }),
                &set,
            ) {
                self.dc.FillRectangle(&a.d2d(), &b);
            }
        }
    }
    /// Light that falls on a tile with round corners, from one point.
    pub fn sheen(&self, a: R, radius: f32, at: (f32, f32), size: f32, k: f32) {
        #[cfg(feature = "measure")]
        if off("sheen") {
            return;
        }
        unsafe {
            let Some(set) = self.stops(&[(0.0, white(1.0)), (0.45, white(0.42)), (1.0, white(0.0))]) else { return };
            let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: Vector2 { X: at.0, Y: at.1 },
                gradientOriginOffset: Vector2::default(),
                radiusX: size,
                radiusY: size,
            };
            if let Ok(b) = self.dc.CreateRadialGradientBrush(
                &p,
                Some(&D2D1_BRUSH_PROPERTIES { opacity: self.alpha * k, transform: Matrix3x2::identity() }),
                &set,
            ) {
                self.dc.FillRoundedRectangle(&Self::rounded(a, radius), &b);
            }
        }
    }
    /// Points of light that make what's behind them brighter: where, how large and how bright.
    pub fn lights(&self, l: &[(f32, f32, f32, f32)]) {
        unsafe {
            for (x, y, size, a) in l {
                if *a > 0.003 {
                    let b = r(x - size / 2.0, y - size / 2.0, *size, *size);
                    self.dc.DrawBitmap(&self.light, Some(&b.d2d()), a * self.alpha, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                }
            }
        }
    }
    fn blend_brush(&self, p0: Vector2, p1: Vector2, stops: &[(f32, Colour)], alpha: f32) -> Option<ID2D1LinearGradientBrush> {
        unsafe {
            let row = Row::of(stops);
            let stops = row.list();
            let mut kept = self.linear.borrow_mut();
            if kept.len() > 200 {
                kept.clear();
            }
            let b = match kept.entry(look_of(stops)) {
                std::collections::hash_map::Entry::Occupied(e) => e.get().clone(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    let set = self.stops(stops)?;
                    e.insert(
                        self.dc
                            .CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: p0, endPoint: p1 }, None, &set)
                            .ok()?,
                    )
                    .clone()
                }
            };
            b.SetStartPoint(p0);
            b.SetEndPoint(p1);
            b.SetOpacity(alpha * row.strong);
            Some(b)
        }
    }
    /// A block whose colour changes along a line.
    pub fn blend(&self, a: R, radius: f32, from: (f32, f32), to: (f32, f32), stops: &[(f32, Colour)]) {
        #[cfg(feature = "measure")]
        if off("blend") {
            return;
        }
        unsafe {
            if let Some(b) = self.blend_brush(Vector2 { X: from.0, Y: from.1 }, Vector2 { X: to.0, Y: to.1 }, stops, self.alpha) {
                self.dc.FillRoundedRectangle(&Self::rounded(a, radius), &b);
            }
        }
    }
    pub fn blend_frame(&self, a: R, radius: f32, width: f32, from: (f32, f32), to: (f32, f32), stops: &[(f32, Colour)]) {
        #[cfg(feature = "measure")]
        if off("bframe") {
            return;
        }
        unsafe {
            if let Some(b) = self.blend_brush(Vector2 { X: from.0, Y: from.1 }, Vector2 { X: to.0, Y: to.1 }, stops, self.alpha) {
                self.dc.DrawRoundedRectangle(&Self::rounded(a, radius), &b, width, None);
            }
        }
    }
    /// A soft shadow under something of this size. soft is how far it reaches.
    pub fn shadow(&self, a: R, soft: f32, strength: f32) {
        #[cfg(feature = "measure")]
        if off("shadow") {
            return;
        }
        unsafe {
            let o = a.grow(soft);
            let e = (soft * 2.2).min(o.w / 2.0).min(o.h / 2.0);
            let (xs, ys, s) =
                ([o.x, o.x + e, o.right() - e, o.right()], [o.y, o.y + e, o.bottom() - e, o.bottom()], [0.0, 60.0, 68.0, 128.0]);
            for j in 0..3 {
                for i in 0..3 {
                    let (d, from) =
                        (r(xs[i], ys[j], xs[i + 1] - xs[i], ys[j + 1] - ys[j]), r(s[i], s[j], s[i + 1] - s[i], s[j + 1] - s[j]));
                    if d.w > 0.0 && d.h > 0.0 {
                        self.dc.DrawBitmap(
                            &self.shadow,
                            Some(&d.d2d()),
                            strength * self.alpha,
                            D2D1_INTERPOLATION_MODE_LINEAR,
                            Some(&from.d2d()),
                            None,
                        );
                    }
                }
            }
        }
    }

    /* ---------- Pictures and icons ---------- */

    /// Fills a rounded box with a picture. at is which part stays in view if the shape differs (0.5, 0.5 is the middle).
    pub fn image(&self, p: &Pic, a: R, radius: f32, alpha: f32, at: (f32, f32)) {
        self.part(p, a, radius, alpha, p.over(a, at));
    }
    /// Shows the part of a picture that's inside a box. whole is where all of it would be.
    pub fn part(&self, p: &Pic, a: R, radius: f32, alpha: f32, whole: R) {
        #[cfg(feature = "measure")]
        if off("pic") {
            return;
        }
        unsafe {
            let flat = p.flat.borrow();
            let Some(bmp) = &*flat else { return };
            let mut kept = self.picture.borrow_mut();
            if kept.is_none() {
                *kept = self
                    .dc
                    .CreateBitmapBrush(
                        bmp,
                        Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 {
                            extendModeX: D2D1_EXTEND_MODE_CLAMP,
                            extendModeY: D2D1_EXTEND_MODE_CLAMP,
                            interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                        }),
                        None,
                    )
                    .ok();
            }
            let Some(b) = &*kept else { return };
            b.SetBitmap(bmp);
            b.SetOpacity(alpha * self.alpha);
            b.SetTransform(&Matrix3x2 { M11: whole.w / p.w, M12: 0.0, M21: 0.0, M22: whole.h / p.h, M31: whole.x, M32: whole.y });
            self.dc.FillRoundedRectangle(&Self::rounded(a, radius), b);
        }
    }
    /// Text on a picture: a soft shadow follows its letters, so it stands out without a dark band behind it.
    pub fn say_on(&self, w: &Words, x: f32, y: f32, c: Colour) {
        let d = (w.h * 0.045).max(1.0);
        // Seven times the same letters: that's done once, and then it's one small picture.
        let room = (d * 2.0).ceil() + 2.0;
        let mut kept = self.softs.borrow_mut();
        if let Some(s) = kept.get_mut(&w.n) {
            s.1 = self.frame;
        } else if let Some(b) = self.soft(w, d, room) {
            if kept.len() > 160 {
                let now = self.frame;
                kept.retain(|_, k| now - k.1 < 120);
            }
            kept.insert(w.n, (b, self.frame));
        }
        if let Some((b, _)) = kept.get(&w.n) {
            let size = unsafe { b.GetSize() };
            let to = r((x + w.left).round() - room, y.round() - room, size.width, size.height);
            unsafe {
                self.dc.DrawBitmap(b, Some(&to.d2d()), self.alpha, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
            }
            return self.say(w, x, y, c);
        }
        for (dx, dy, a) in Self::soft_steps(d) {
            self.letters(w, x + dx, y + dy, night(a));
        }
        self.say(w, x, y, c);
    }
    fn soft_steps(d: f32) -> [(f32, f32, f32); 7] {
        [
            (0.0, d * 0.4, 0.3),
            (-d, 0.0, 0.13),
            (d, 0.0, 0.13),
            (0.0, -d, 0.1),
            (0.0, d * 1.6, 0.16),
            (-d * 1.5, d * 1.5, 0.08),
            (d * 1.5, d * 1.5, 0.08),
        ]
    }
    /// The soft shadow of some words as a picture, with so much room around it.
    fn soft(&self, w: &Words, d: f32, room: f32) -> Option<ID2D1Bitmap> {
        unsafe {
            let size = D2D_SIZE_F { width: (w.w + room * 2.0).ceil(), height: (w.h + room * 2.0).ceil() };
            if size.width > 2400.0 || size.height > 600.0 {
                return None;
            }
            let on = self.dc.CreateCompatibleRenderTarget(Some(&size), None, None, D2D1_COMPATIBLE_RENDER_TARGET_OPTIONS_NONE).ok()?;
            let ink = on.CreateSolidColorBrush(&D2D1_COLOR_F::default(), None).ok()?;
            on.BeginDraw();
            on.Clear(None);
            for (dx, dy, a) in Self::soft_steps(d) {
                let c = night(a);
                ink.SetColor(&D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] });
                on.DrawTextLayout(Vector2 { X: room - w.left + dx, Y: room + dy }, &w.layout, &ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
            on.EndDraw(None, None).ok()?;
            on.GetBitmap().ok()
        }
    }
    /// A soft light, strongest in its middle.
    pub fn lamp(&self, x: f32, y: f32, radius: f32, c: Colour) {
        let mut out = c;
        out[3] = 0.0;
        let mut half = c;
        half[3] *= 0.36;
        self.glow(r(x - radius, y - radius, radius * 2.0, radius * 2.0), (x, y), (radius, radius), &[(0.0, c), (0.45, half), (1.0, out)]);
    }
    /// Many small lights at once: like `lamp`, but from a picture that's kept, so a thousand of them cost little.
    pub fn spark(&self, x: f32, y: f32, radius: f32, c: Colour) {
        unsafe {
            let key = [(c[0] * 31.0) as u8, (c[1] * 31.0) as u8, (c[2] * 31.0) as u8];
            let mut kept = self.sparks.borrow_mut();
            if !kept.contains_key(&key) {
                const N: usize = 64;
                let mut px = vec![0u8; N * N * 4];
                for (i, p) in px.chunks_exact_mut(4).enumerate() {
                    let (dx, dy) = ((i % N) as f32 + 0.5 - N as f32 / 2.0, (i / N) as f32 + 0.5 - N as f32 / 2.0);
                    let d = (dx.hypot(dy) / (N as f32 / 2.0)).min(1.0);
                    let k = if d < 0.45 { 1.0 - 0.64 * d / 0.45 } else { 0.36 * (1.0 - (d - 0.45) / 0.55) };
                    for n in 0..3 {
                        p[n] = (c[2 - n] * k * 255.0 + 0.5) as u8;
                    }
                    p[3] = (k * 255.0 + 0.5) as u8;
                }
                let look = D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                };
                let Ok(b) =
                    self.dc.CreateBitmap(D2D_SIZE_U { width: N as u32, height: N as u32 }, Some(px.as_ptr() as _), N as u32 * 4, &look)
                else {
                    return;
                };
                kept.insert(key, b);
            }
            self.dc.DrawBitmap(
                &kept[&key],
                Some(&r(x - radius, y - radius, radius * 2.0, radius * 2.0).d2d()),
                (c[3] * self.alpha).within(0.0, 1.0),
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
    }
    /// A plain thin line without round ends: much quicker where there are thousands of them.
    pub fn thread(&self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Colour) {
        unsafe {
            self.dc.DrawLine(Vector2 { X: x0, Y: y0 }, Vector2 { X: x1, Y: y1 }, self.ink(c), width, None);
        }
    }
    /// The light that a picture throws on what's around it.
    pub fn halo(&self, p: &Pic, a: R, strength: f32) {
        #[cfg(feature = "measure")]
        if off("halo") {
            return;
        }
        let Some(g) = &p.glow else { return };
        if strength < 0.01 {
            return;
        }
        unsafe {
            let s = g.GetSize();
            let (iw, ih) = (s.width - 2.0 * GLOW, s.height - 2.0 * GLOW);
            let (kx, ky) = (a.w / iw, a.h / ih);
            let d = r(a.x - GLOW * kx, a.y - GLOW * ky, s.width * kx, s.height * ky);
            self.dc.DrawBitmap(g, Some(&d.d2d()), strength * self.alpha, D2D1_INTERPOLATION_MODE_CUBIC, None, None);
        }
    }
    /// Frosted glass: what's behind it, very blurred, with a colour over it and light along its edge.
    pub fn glass(&self, a: R, radius: f32, c: Colour, rim: f32) {
        #[cfg(feature = "measure")]
        if off("glass") {
            return;
        }
        unsafe {
            self.leans.set(true);
            if let Some(g) = &self.glass {
                let mut kept = self.frost.borrow_mut();
                if kept.is_none() {
                    *kept = self
                        .dc
                        .CreateBitmapBrush(
                            &g.bmp,
                            Some(&D2D1_BITMAP_BRUSH_PROPERTIES1 {
                                extendModeX: D2D1_EXTEND_MODE_CLAMP,
                                extendModeY: D2D1_EXTEND_MODE_CLAMP,
                                interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
                            }),
                            None,
                        )
                        .ok();
                }
                // The blurred picture stays where it is on the screen, also when the glass moves over it.
                let (m, kx, ky) = (&self.mat, self.w / g.w, self.h / g.h);
                let det = m.M11 * m.M22 - m.M12 * m.M21;
                if let Some(b) = &*kept
                    && det.abs() > 1e-6
                {
                    let (a11, a12, a21, a22) = (m.M22 / det, -m.M12 / det, -m.M21 / det, m.M11 / det);
                    let (dx, dy) = (-(m.M31 * a11 + m.M32 * a21), -(m.M31 * a12 + m.M32 * a22));
                    b.SetBitmap(&g.bmp);
                    b.SetOpacity(self.alpha);
                    b.SetTransform(&Matrix3x2 { M11: kx * a11, M12: kx * a12, M21: ky * a21, M22: ky * a22, M31: dx, M32: dy });
                    self.dc.FillRoundedRectangle(&Self::rounded(a, radius), b);
                }
            }
            let c = [c[0], c[1], c[2], (c[3] * THEME.get().glass).min(0.96)];
            self.block(a, radius, c);
            if rim > 0.0 {
                let k = (self.h / 1080.0).max(1.0);
                self.blend_frame(
                    a.grow(-0.5 * k),
                    radius - 0.5 * k,
                    k,
                    (0.0, a.y),
                    (0.0, a.bottom()),
                    &[(0.0, white(rim)), (0.4, white(rim * 0.4)), (1.0, white(rim * 0.25))],
                );
            }
        }
    }
    /// Shows a whole picture inside a box, as large as fits. Returns where it went.
    pub fn whole(&self, p: &Pic, a: R, alpha: f32, at: (f32, f32)) -> R {
        unsafe {
            let s = (a.w / p.w).min(a.h / p.h);
            let d = r(a.x + (a.w - p.w * s) * at.0, a.y + (a.h - p.h * s) * at.1, p.w * s, p.h * s);
            if let Some(bmp) = &*p.flat.borrow() {
                self.dc.DrawBitmap(bmp, Some(&d.d2d()), alpha * self.alpha, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC, None, None);
            }
            d
        }
    }
    pub fn icon(&self, name: &str, x: f32, y: f32, size: f32, width: f32, c: Colour) {
        #[cfg(feature = "measure")]
        if off("icon") {
            return;
        }
        unsafe {
            let mut kept = self.icons.borrow_mut();
            if !kept.contains_key(name) {
                let Some(&(name, d)) = ICONS.iter().find(|i| i.0 == name) else {
                    debug_assert!(false, "no icon {name}");
                    return;
                };
                if let Ok(path) = self.path(d, false, false) {
                    kept.insert(name, path);
                }
            }
            let Some(path) = kept.get(name) else { return };
            let s = size / 24.0;
            let m = Matrix3x2 { M11: s, M12: 0.0, M21: 0.0, M22: s, M31: x, M32: y } * self.mat;
            self.dc.SetTransform(&m);
            // Working out the shape of its lines anew takes most of the time, so a finished shape is kept for every size it's needed in.
            // Making one takes longer than drawing it once, though: only icons that stay get one, and never more than one in a picture.
            let large = m.M11.hypot(m.M12).max(m.M21.hypot(m.M22)).max(0.02);
            let step = (large.log2() * 2.0).ceil() as i32;
            let mut made = self.strokes.borrow_mut();
            if made.len() > 800 {
                made.clear();
            }
            let shape = made.entry((path.as_raw() as usize, width.to_bits(), step)).or_insert(Err(0));
            if let Err(times) = shape
                && self.frame != 0
            {
                *times += 1;
                if *times > 6
                    && self.shaped.get() != self.frame
                    && let Some(d) = &self.more
                {
                    self.shaped.set(self.frame);
                    if let Ok(g) = d.CreateStrokedGeometryRealization(path, 0.12 / 2f32.powf(step as f32 / 2.0), width, &self.round) {
                        *shape = Ok(g);
                    }
                }
            }
            match (shape, &self.more) {
                (Ok(g), Some(d)) => d.DrawGeometryRealization(&*g, self.ink(c)),
                _ => self.dc.DrawGeometry(path, self.ink(c), width, &self.round),
            }
            self.dc.SetTransform(&self.mat);
        }
    }
    /// A larger drawing of its own, filled and with a line around it. It's kept under its name.
    #[allow(clippy::too_many_arguments)]
    pub fn figure(&self, name: &'static str, d: &str, x: f32, y: f32, scale: f32, fill: Option<Colour>, line: Option<(f32, Colour)>) {
        unsafe {
            let mut kept = self.icons.borrow_mut();
            if !kept.contains_key(name)
                && let Ok(path) = self.path(d, true, false)
            {
                kept.insert(name, path);
            }
            let Some(path) = kept.get(name) else { return };
            let m = Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: x, M32: y } * self.mat;
            self.dc.SetTransform(&m);
            if let Some(c) = fill {
                self.dc.FillGeometry(path, self.ink(c), None);
            }
            if let Some((width, c)) = line {
                self.dc.DrawGeometry(path, self.ink(c), width, &self.round);
            }
            self.dc.SetTransform(&self.mat);
        }
    }
    /// A drawing with many lines, like an engraving. It's kept under a key and worked out once for about the size it's needed in. After that
    /// it costs almost nothing. `width` is in points on the screen; without one it's filled. False if it isn't ready yet: only a few are
    /// made for each picture, so nothing stutters.
    pub fn etch(
        &self,
        key: u64,
        d: impl FnOnce() -> std::borrow::Cow<'static, str>,
        at: (f32, f32),
        scale: f32,
        width: Option<f32>,
        c: Colour,
    ) -> bool {
        self.drawing(key, d, at, scale, width, c, false)
    }
    /// A small filled shape of straight lines that's drawn many times at all sizes, like a star. It's made once.
    pub fn stamp(&self, key: u64, d: impl FnOnce() -> std::borrow::Cow<'static, str>, at: (f32, f32), scale: f32, c: Colour) -> bool {
        self.drawing(key, d, at, scale, None, c, true)
    }
    #[allow(clippy::too_many_arguments)]
    fn drawing(
        &self,
        key: u64,
        d: impl FnOnce() -> std::borrow::Cow<'static, str>,
        (x, y): (f32, f32),
        scale: f32,
        width: Option<f32>,
        c: Colour,
        exact: bool,
    ) -> bool {
        #[cfg(feature = "measure")]
        if off("etch") {
            return true;
        }
        const MOST: f32 = 4.0;
        if c[3] * self.alpha < 0.003 {
            return true;
        }
        unsafe {
            let spent = || if self.etching.get().0 == self.frame { self.etching.get().1 } else { 0.0 };
            let took = |ms: f32| self.etching.set((self.frame, spent() + ms));
            let mut kept = self.etched.borrow_mut();
            let e = match kept.entry(key) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    if spent() > MOST && !exact {
                        return false;
                    }
                    let from = std::time::Instant::now();
                    let Ok(path) = self.path(&d(), width.is_none(), true) else { return true };
                    took(from.elapsed().as_secs_f32() * 1000.0);
                    e.insert(Etched { path, made: vec![] })
                }
            };
            let m = Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: x, M32: y } * self.mat;
            let large = m.M11.hypot(m.M12).max(m.M21.hypot(m.M22)).max(0.001);
            // A shape of straight lines looks the same at every size. Curves are made for about the size they have.
            let step = if exact { 0 } else { (large.log2() * 2.0).round() as i32 };
            let slot = width.map_or(0, f32::to_bits);
            let size = 2f32.powf(step as f32 / 2.0);
            let right = |k: &(u32, i32, ID2D1GeometryRealization)| k.0 == slot && k.1 == step;
            // While another size can stand in, making this one may take less of a picture, so zooming stays smooth.
            let most = if e.made.iter().any(|k| k.0 == slot) { MOST / 3.0 } else { MOST };
            if let Some(more) = &self.more
                && !e.made.iter().any(right)
                && (spent() <= most || exact)
            {
                let from = std::time::Instant::now();
                let shape = match width {
                    Some(w) => more.CreateStrokedGeometryRealization(&e.path, 0.14 / size, w / size, &self.round),
                    None => more.CreateFilledGeometryRealization(&e.path, 0.14 / size),
                };
                took(from.elapsed().as_secs_f32() * 1000.0);
                if let Ok(g) = shape {
                    // Of one line there are never more than a few sizes.
                    if e.made.iter().filter(|k| k.0 == slot).count() >= 4
                        && let Some(oldest) = e.made.iter().position(|k| k.0 == slot)
                    {
                        e.made.remove(oldest);
                    }
                    e.made.push((slot, step, g));
                }
            }
            let ready = e.made.iter().find(|k| right(k)).or_else(|| e.made.iter().rev().find(|k| k.0 == slot));
            self.dc.SetTransform(&m);
            match (&self.more, ready) {
                (Some(more), Some(k)) => more.DrawGeometryRealization(&k.2, self.ink(c)),
                (Some(_), None) => {}
                (None, _) => match width {
                    Some(w) => self.dc.DrawGeometry(&e.path, self.ink(c), w / large, &self.round),
                    None => self.dc.FillGeometry(&e.path, self.ink(c), None),
                },
            }
            self.dc.SetTransform(&self.mat);
            self.more.is_none() || ready.is_some_and(|k| k.1 == step)
        }
    }
    /// Words around a circle. mid: where their middle is, 0 at the right and clockwise. low: they stand below the middle of the circle, so
    /// they're read from the other side. gap: extra room between two letters.
    #[allow(clippy::too_many_arguments)]
    pub fn say_round(&mut self, text: &str, t: Type, (x, y): (f32, f32), radius: f32, mid: f32, low: bool, gap: f32, c: Colour) {
        let mut b = [0u8; 4];
        let letters: Vec<(char, f32)> =
            text.chars().map(|l| (l, if l == ' ' { t.size * 0.28 } else { self.wide(l.encode_utf8(&mut b), t) })).collect();
        let long: f32 = letters.iter().map(|l| l.1 + gap).sum::<f32>() - gap;
        let way = if low { -1.0 } else { 1.0 };
        let base = (t.size * t.height - 1.33 * t.size) / 2.0 + 1.079 * t.size;
        let mut at = mid - way * long / 2.0 / radius;
        for (l, w) in letters {
            let a = at + way * w / 2.0 / radius;
            if l != ' ' {
                let (px, py) = (x + radius * a.cos(), y + radius * a.sin());
                self.save();
                // In steps of half a degree, which nobody sees: each other angle is another letter for Direct2D, made from scratch. While
                // you zoom that would be all of them in every picture.
                self.spin(px, py, ((a.to_degrees() + way * 90.0) * 2.0).round() / 2.0);
                let v = self.words(l.encode_utf8(&mut b), t, 200.0);
                self.say(&v, px - w / 2.0, py - base, c);
                self.restore();
            }
            at += way * (w + gap) / radius;
        }
    }
    /// A round area, with its colours from a point outwards.
    pub fn disc(&self, x: f32, y: f32, radius: f32, from: (f32, f32), size: f32, stops: &[(f32, Colour)]) {
        unsafe {
            let row = Row::of(stops);
            let Some(set) = self.stops(row.list()) else { return };
            let p = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
                center: Vector2 { X: from.0, Y: from.1 },
                gradientOriginOffset: Vector2::default(),
                radiusX: size,
                radiusY: size,
            };
            if let Ok(b) = self.dc.CreateRadialGradientBrush(
                &p,
                Some(&D2D1_BRUSH_PROPERTIES { opacity: self.alpha * row.strong, transform: Matrix3x2::identity() }),
                &set,
            ) {
                self.dc.FillEllipse(&D2D1_ELLIPSE { point: Vector2 { X: x, Y: y }, radiusX: radius, radiusY: radius }, &b);
            }
        }
    }
    /// Reads a path written the way SVG files do. on_top: where its shapes lie on top of each other, it's still filled.
    unsafe fn path(&self, d: &str, filled: bool, on_top: bool) -> Result<ID2D1PathGeometry1> {
        let begin = if filled { D2D1_FIGURE_BEGIN_FILLED } else { D2D1_FIGURE_BEGIN_HOLLOW };
        let path = self.factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        if on_top {
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        }
        let b = d.as_bytes();
        let (mut i, mut op, mut open) = (0, b'M', false);
        let (mut x, mut y, mut sx, mut sy, mut lx, mut ly) = (0f32, 0f32, 0f32, 0f32, 0f32, 0f32); // now, where the shape started, last handle
        let number = |i: &mut usize, flag: bool| -> f32 {
            while *i < b.len() && (b[*i] == b' ' || b[*i] == b',') {
                *i += 1;
            }
            let from = *i;
            if flag {
                *i += 1;
                return if b[from] == b'1' { 1.0 } else { 0.0 };
            }
            if *i < b.len() && (b[*i] == b'-' || b[*i] == b'+') {
                *i += 1;
            }
            let mut dot = false;
            while *i < b.len() && (b[*i].is_ascii_digit() || (b[*i] == b'.' && !dot)) {
                dot |= b[*i] == b'.';
                *i += 1;
            }
            if *i < b.len() && b[*i] == b'e' {
                *i += 2;
                while *i < b.len() && b[*i].is_ascii_digit() {
                    *i += 1;
                }
            }
            d[from..*i].parse().unwrap_or(0.0)
        };
        let v = |x: f32, y: f32| Vector2 { X: x, Y: y };
        loop {
            while i < b.len() && (b[i] == b' ' || b[i] == b',') {
                i += 1;
            }
            if i >= b.len() {
                break;
            }
            if b[i].is_ascii_alphabetic() {
                op = b[i];
                i += 1;
            }
            let near = op.is_ascii_lowercase();
            let (ox, oy) = if near { (x, y) } else { (0.0, 0.0) };
            let mut n = || number(&mut i, false);
            match op.to_ascii_uppercase() {
                b'M' => {
                    (x, y) = (ox + n(), oy + n());
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_OPEN);
                    }
                    sink.BeginFigure(v(x, y), begin);
                    open = true;
                    (sx, sy) = (x, y);
                    op = if near { b'l' } else { b'L' };
                    (lx, ly) = (x, y);
                }
                b'L' => {
                    (x, y) = (ox + n(), oy + n());
                    sink.AddLine(v(x, y));
                    (lx, ly) = (x, y);
                }
                b'H' => {
                    x = ox + n();
                    sink.AddLine(v(x, y));
                    (lx, ly) = (x, y);
                }
                b'V' => {
                    y = oy + n();
                    sink.AddLine(v(x, y));
                    (lx, ly) = (x, y);
                }
                k @ (b'C' | b'S') => {
                    let (ax, ay) = if k == b'C' { (ox + n(), oy + n()) } else { (2.0 * x - lx, 2.0 * y - ly) };
                    let (bx, by) = (ox + n(), oy + n());
                    (x, y) = (ox + n(), oy + n());
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1: v(ax, ay), point2: v(bx, by), point3: v(x, y) });
                    (lx, ly) = (bx, by);
                }
                b'Q' => {
                    let (ax, ay) = (ox + n(), oy + n());
                    (x, y) = (ox + n(), oy + n());
                    sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT { point1: v(ax, ay), point2: v(x, y) });
                    (lx, ly) = (ax, ay);
                }
                b'A' => {
                    let (rx, ry, turn) = (n(), n(), n());
                    let (large, sweep) = (number(&mut i, true) > 0.5, number(&mut i, true) > 0.5);
                    (x, y) = (ox + number(&mut i, false), oy + number(&mut i, false));
                    (lx, ly) = (x, y);
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: v(x, y),
                        size: D2D_SIZE_F { width: rx, height: ry },
                        rotationAngle: turn,
                        sweepDirection: if sweep { D2D1_SWEEP_DIRECTION_CLOCKWISE } else { D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    });
                }
                b'Z' => {
                    if open {
                        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                        open = false;
                    }
                    (x, y) = (sx, sy);
                    if i < b.len() && !matches!(b[i], b'M' | b'm') {
                        sink.BeginFigure(v(x, y), begin);
                        open = true;
                    }
                }
                _ => break,
            }
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        sink.Close()?;
        Ok(path)
    }

    /* ---------- Text ---------- */

    /// What makes a text look the way it does, to find it again.
    fn known(&self, t: &Type, h: &mut impl Hasher) {
        t.key(h);
        if self.fonts[0] != self.fonts[1] || self.fonts[1] != self.fonts[2] || self.cuts[0] != self.cuts[1] || self.cuts[1] != self.cuts[2]
        {
            t.which(self.normal).hash(h);
        }
    }
    /// The style you chose for this kind of text. Text in a font of its own keeps its own.
    fn cut(&self, t: &Type) -> Cut {
        if t.family == 0 && !t.mono { self.cuts[t.which(self.normal)] } else { Cut::default() }
    }
    fn format(&self, t: &Type) -> IDWriteTextFormat {
        unsafe {
            let mut h = std::hash::DefaultHasher::new();
            self.known(t, &mut h);
            self.formats
                .borrow_mut()
                .entry(h.finish())
                .or_insert_with(|| {
                    let other = self.families.borrow().get((t.family as usize).wrapping_sub(1)).cloned();
                    let cut = self.cut(t);
                    let family = if let Some(f) = &other {
                        PCWSTR(f.as_ptr())
                    } else if t.mono {
                        w!("Cascadia Mono")
                    } else if let Some(f) = &self.fonts[t.which(self.normal)] {
                        PCWSTR(f.as_ptr())
                    } else if t.size < 15.0 {
                        w!("Segoe UI Variable Small")
                    } else if t.size < 22.0 {
                        w!("Segoe UI Variable Text")
                    } else {
                        w!("Segoe UI Variable Display")
                    };
                    let f = self
                        .dw
                        .CreateTextFormat(
                            family,
                            None,
                            DWRITE_FONT_WEIGHT(if cut.weight > 0 { cut.weight } else { t.weight } as i32),
                            if t.italic || cut.italic { DWRITE_FONT_STYLE_ITALIC } else { DWRITE_FONT_STYLE_NORMAL },
                            DWRITE_FONT_STRETCH(t.wide as i32),
                            t.size,
                            w!("en-gb"),
                        )
                        .expect("the font");
                    let high = t.size * t.height;
                    let _ = f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, high, (high - 1.33 * t.size) / 2.0 + 1.079 * t.size);
                    let _ = f.SetTextAlignment(match t.align {
                        Align::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                        Align::Centre => DWRITE_TEXT_ALIGNMENT_CENTER,
                        Align::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
                    });
                    if t.lines == 1 {
                        let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                        if let Ok(dots) = self.dw.CreateEllipsisTrimmingSign(&f) {
                            let _ = f.SetTrimming(
                                &DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, delimiter: 0, delimiterCount: 0 },
                                &dots,
                            );
                        }
                    } else {
                        let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP);
                    }
                    f
                })
                .clone()
        }
    }
    /// Whether Windows has a font with this name.
    pub fn has_family(&self, name: &str) -> bool {
        let mut l = None;
        let (mut i, mut there) = (0, Default::default());
        unsafe {
            if self.dw.GetSystemFontCollection(&mut l, false).is_err() {
                return false;
            }
            l.is_some_and(|l| l.FindFamilyName(&HSTRING::from(name), &mut i, &mut there).is_ok() && there.as_bool())
        }
    }
    /// The weights a font comes in, lightest first. The ones Windows would only fake are left out.
    pub fn weights(&self, name: &str) -> Vec<u16> {
        let mut out = vec![];
        unsafe {
            let mut l = None;
            let (mut i, mut there) = (0, Default::default());
            if self.dw.GetSystemFontCollection(&mut l, false).is_err() {
                return out;
            }
            let Some(l) = l else { return out };
            if l.FindFamilyName(&HSTRING::from(name), &mut i, &mut there).is_err() || !there.as_bool() {
                return out;
            }
            let Ok(family) = l.GetFontFamily(i) else { return out };
            for j in 0..family.GetFontCount() {
                if let Ok(f) = family.GetFont(j)
                    && f.GetSimulations() == DWRITE_FONT_SIMULATIONS_NONE
                    && f.GetStyle() == DWRITE_FONT_STYLE_NORMAL
                {
                    out.push(f.GetWeight().0 as u16);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }
    /// The fonts of titles, texts and labels, for everything that doesn't ask for one of its own, and how heavy each is. An empty name
    /// is the app's own font. Returns whether something is different now.
    pub fn set_fonts(&mut self, names: &[String; 3], cuts: [Cut; 3]) -> bool {
        let new = names.each_ref().map(|n| (!n.is_empty()).then(|| HSTRING::from(n.as_str())));
        if new == self.fonts && cuts == self.cuts {
            return false;
        }
        self.fonts = new;
        self.cuts = cuts;
        self.formats.borrow_mut().clear();
        self.texts.borrow_mut().clear();
        true
    }
    /// The number of a font, to use in a Type.
    pub fn family(&self, name: &str) -> u16 {
        let mut l = self.families.borrow_mut();
        let n = HSTRING::from(name);
        let i = l.iter().position(|f| *f == n).unwrap_or_else(|| {
            l.push(n);
            l.len() - 1
        });
        i as u16 + 1
    }
    /// Lays out text without remembering it, for the editor and notes, which keep their own.
    pub fn lay(&self, text: &[u16], t: &Type, width: f32) -> Result<IDWriteTextLayout> {
        unsafe {
            let l = self.dw.CreateTextLayout(text, &self.format(t), width.within(1.0, 1e6), 1e6)?;
            let all = DWRITE_TEXT_RANGE { startPosition: 0, length: text.len() as u32 };
            let cut = self.cut(t);
            let apart = t.apart + f32::from(cut.apart) / 100.0;
            if apart != 0.0 {
                let _ = l.cast::<IDWriteTextLayout1>()?.SetCharacterSpacing(0.0, apart * t.size * cut.grow(), 0.0, all);
            }
            if t.digits
                && let Ok(set) = self.dw.CreateTypography()
            {
                let _ = set.AddFontFeature(DWRITE_FONT_FEATURE { nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES, parameter: 1 });
                let _ = l.SetTypography(&set, all);
            }
            if t.strike {
                let _ = l.SetStrikethrough(true, all);
            }
            Ok(l)
        }
    }
    /// Lays out text in a width, or finds it if it was there before.
    pub fn words(&self, text: &str, t: Type, width: f32) -> Rc<Words> {
        let width = width.round().max(1.0);
        let mut h = std::hash::DefaultHasher::new();
        text.hash(&mut h);
        self.known(&t, &mut h);
        width.to_bits().hash(&mut h);
        let mut texts = self.texts.borrow_mut();
        if let Some(k) = texts.get_mut(&h.finish()) {
            k.frame = self.frame;
            return k.words.clone();
        }
        let mut words = self.lay_out(text, &t, width).expect("text");
        if self.log {
            words.text = text.into();
        }
        let words = Rc::new(words);
        texts.insert(h.finish(), Kept { words: words.clone(), frame: self.frame });
        words
    }
    /// Lays out text with parts that look different.
    pub fn rich(&self, text: &str, marks: &[Mark], t: Type, width: f32) -> Rc<Words> {
        if marks.is_empty() {
            return self.words(text, t, width);
        }
        let width = width.round().max(1.0);
        let mut h = std::hash::DefaultHasher::new();
        text.hash(&mut h);
        self.known(&t, &mut h);
        width.to_bits().hash(&mut h);
        marks.hash(&mut h);
        let mut texts = self.texts.borrow_mut();
        if let Some(k) = texts.get_mut(&h.finish()) {
            k.frame = self.frame;
            return k.words.clone();
        }
        let mut w = unsafe {
            (|| -> Result<Words> {
                let all: Vec<u16> = text.encode_utf16().collect();
                let l = self.lay(&all, &t, width)?;
                for m in marks {
                    let r = DWRITE_TEXT_RANGE { startPosition: m.from, length: m.to.saturating_sub(m.from) };
                    if r.length == 0 {
                        continue;
                    }
                    if m.bold {
                        l.SetFontWeight(DWRITE_FONT_WEIGHT(t.weight.max(400) as i32 + 200), r)?;
                    }
                    if m.italic {
                        l.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, r)?;
                    }
                    if m.strike {
                        l.SetStrikethrough(true, r)?;
                    }
                    if m.line {
                        l.SetUnderline(true, r)?;
                    }
                    if m.mono {
                        l.SetFontFamilyName(w!("Cascadia Mono"), r)?;
                        l.SetFontSize(t.size * 0.88, r)?;
                    }
                    if m.size > 0 {
                        l.SetFontSize(t.size * m.size as f32 / 100.0, r)?;
                    }
                    if m.ink > 0 {
                        l.SetDrawingEffect(&self.inks[m.ink as usize], r)?;
                    }
                }
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m)?;
                Ok(Words {
                    rich: true,
                    left: m.left,
                    n: number(),
                    emoji: has_emoji(&all),
                    text: String::new(),
                    w: m.width.min(width),
                    h: m.lineCount as f32 * t.size * self.cut(&t).grow() * t.height,
                    lines: m.lineCount,
                    layout: l,
                })
            })()
        }
        .expect("text");
        if self.log {
            w.text = text.into();
        }
        let words = Rc::new(w);
        texts.insert(h.finish(), Kept { words: words.clone(), frame: self.frame });
        words
    }
    /// Where a part of a text is: a box for each line it's on.
    pub fn places(&self, w: &Words, from: u32, to: u32) -> Vec<R> {
        unsafe {
            if to <= from {
                return vec![];
            }
            let mut n = 0;
            let mut b = vec![DWRITE_HIT_TEST_METRICS::default(); 64];
            if w.layout.HitTestTextRange(from, to - from, 0.0, 0.0, Some(&mut b), &mut n).is_err() {
                return vec![];
            }
            b.truncate(n as usize);
            let mut out: Vec<R> = vec![];
            for m in b {
                let a = r(m.left, m.top, m.width, m.height);
                if let Some(l) = out.last_mut()
                    && (l.y - a.y).abs() < 1.0
                    && a.x - l.right() < 2.0
                {
                    l.w = a.right() - l.x;
                } else {
                    out.push(a);
                }
            }
            out
        }
    }
    /// Where the text cursor goes: from the left, from the top, how high.
    pub fn caret(&self, w: &Words, at: u32) -> (f32, f32, f32) {
        unsafe {
            let (mut x, mut y) = (0.0, 0.0);
            let mut m = DWRITE_HIT_TEST_METRICS::default();
            let _ = w.layout.HitTestTextPosition(at, false, &mut x, &mut y, &mut m);
            (x, y, m.height)
        }
    }
    /// Which letter is at a point.
    pub fn letter_at(&self, w: &Words, x: f32, y: f32) -> u32 {
        unsafe {
            let (mut after, mut inside) = (BOOL(0), BOOL(0));
            let mut m = DWRITE_HIT_TEST_METRICS::default();
            let _ = w.layout.HitTestPoint(x, y, &mut after, &mut inside, &mut m);
            m.textPosition + if after.as_bool() { m.length } else { 0 }
        }
    }
    fn lay_out(&self, text: &str, t: &Type, width: f32) -> Result<Words> {
        unsafe {
            // "To-do" stays on one line.
            let text: Vec<u16> = if text.contains("o-do") {
                text.replace("o-do", "o-\u{2060}do").encode_utf16().collect()
            } else {
                text.encode_utf16().collect()
            };
            let measure = |l: IDWriteTextLayout| -> Result<Words> {
                let mut m = DWRITE_TEXT_METRICS::default();
                l.GetMetrics(&mut m)?;
                Ok(Words {
                    rich: false,
                    left: m.left,
                    n: number(),
                    emoji: has_emoji(&text),
                    text: String::new(),
                    w: m.width.min(width),
                    h: m.lineCount as f32 * t.size * self.cut(t).grow() * t.height,
                    lines: m.lineCount,
                    layout: l,
                })
            };
            let whole = measure(self.lay(&text, t, width)?)?;
            if t.lines == 0 || whole.lines <= t.lines {
                return Ok(whole);
            }
            // Too long: keep what fits on the allowed lines and end in dots.
            let mut lines = vec![DWRITE_LINE_METRICS::default(); whole.lines as usize];
            let mut n = 0;
            whole.layout.GetLineMetrics(Some(&mut lines), &mut n)?;
            let mut end = lines[..t.lines as usize].iter().map(|l| l.length as usize).sum::<usize>().min(text.len());
            loop {
                while end > 0 && (char::from_u32(text[end - 1] as u32).is_none_or(|c| c.is_whitespace() || ",;:.(–—-".contains(c))) {
                    end -= 1;
                }
                let mut short = text[..end].to_vec();
                short.push('…' as u16);
                let made = measure(self.lay(&short, t, width)?)?;
                if made.lines <= t.lines || end == 0 {
                    return Ok(made);
                }
                // A word less, or only a letter if it's one very long word.
                let word = text[..end - 1].iter().rposition(|c| *c == ' ' as u16).unwrap_or(0);
                end = if word * 2 > end { word } else { end - 1 };
            }
        }
    }
    pub fn say(&self, w: &Words, x: f32, y: f32, c: Colour) {
        if self.log && self.alpha > 0.4 && c[3] > 0.1 {
            self.seen.borrow_mut().push((w.text.clone(), self.on_screen(r(x, y, w.w, w.h))));
        }
        self.letters(w, x, y, c);
    }
    fn letters(&self, w: &Words, x: f32, y: f32, c: Colour) {
        #[cfg(feature = "measure")]
        if off("text") {
            return;
        }
        unsafe {
            if w.rich {
                for (b, i) in self.inks.iter().zip(INKS) {
                    b.SetColor(&D2D1_COLOR_F { r: i[0], g: i[1], b: i[2], a: i[3] * self.alpha * c[3] });
                }
            }
            self.dc.DrawTextLayout(
                Vector2 { X: x, Y: y },
                &w.layout,
                self.ink(c),
                if w.emoji { D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT } else { D2D1_DRAW_TEXT_OPTIONS_NONE },
            );
        }
    }
    /// Lays out and draws in one go. Returns the size.
    pub fn text(&self, text: &str, x: f32, y: f32, t: Type, width: f32, c: Colour) -> (f32, f32) {
        let w = self.words(text, t, width);
        self.say(&w, x, y, c);
        (w.w, w.h)
    }
    /// Where each letter of a word begins, as the font spaces it, from the first one's.
    pub fn letter_places(&self, text: &str, t: Type) -> Vec<f32> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let Ok(l) = self.lay(&wide, &t, 1e5) else { return vec![] };
        let mut at = 0u32;
        text.chars()
            .map(|c| {
                let (mut x, mut y, mut hit) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
                unsafe {
                    let _ = l.HitTestTextPosition(at, false, &mut x, &mut y, &mut hit);
                }
                at += c.len_utf16() as u32;
                x
            })
            .collect()
    }
    /// How wide a text is on one line.
    pub fn wide(&self, text: &str, t: Type) -> f32 {
        self.words(text, t.lines(1), 20000.0).w.ceil() + 1.0
    }
}
