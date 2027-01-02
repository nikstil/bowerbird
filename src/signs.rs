//! Icons, small rings and dots as ready-made masks. Drawing an icon from its lines costs as much as a dozen of anything else, so each one is
//! drawn once for its size, on a sheet, and then stamped from there in any colour. One whose size changes in every picture is still drawn
//! from its lines.
use super::*;

/// How wide and high the sheet is, in pixels. It takes a megabyte.
const SHEET: u32 = 1024;
/// How many places there are for one between two pixels. Nobody sees a sixteenth of a pixel.
const STEPS: f32 = 8.0;
/// The largest ones on the sheet, in pixels. Larger ones are few, and would fill it.
const LARGEST: f32 = 132.0;
/// How many are made after one picture at most, so a page full of new ones doesn't wait for them.
const AT_ONCE: usize = 48;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    what: u64,
    /// In which eighth of a pixel it begins.
    x: u8,
    y: u8,
}
#[derive(Clone)]
enum Shape {
    /// The lines of an icon, how wide they are, and how many pixels one unit of it is.
    Lines(ID2D1PathGeometry1, f32, f32),
    /// Half its size and how wide its line is, in pixels.
    Ring(f32, f32),
    Dot(f32),
}
enum Sign {
    /// In how many pictures it was needed, and the last one of them.
    Seen(u8, u64),
    Waits,
    /// Where it is on the sheet, and where that begins, from the whole pixel it stands on.
    Kept(D2D_RECT_F, (f32, f32)),
}
pub struct Signs {
    pen: ID2D1DeviceContext,
    ink: ID2D1SolidColorBrush,
    sheet: ID2D1Bitmap1,
    at: QuickMap<Key, Sign>,
    waiting: Vec<(Key, Shape)>,
    next: (f32, f32),
    high: f32,
}
impl Signs {
    fn new(g: &Gfx) -> Result<Signs> {
        unsafe {
            let pen = g.dc.GetDevice()?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let ink = pen.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
            let sheet = pen.CreateBitmap(
                D2D_SIZE_U { width: SHEET, height: SHEET },
                None,
                0,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                    ..Default::default()
                },
            )?;
            pen.SetTarget(&sheet);
            pen.BeginDraw();
            pen.Clear(None);
            pen.EndDraw(None, None)?;
            Ok(Signs { pen, ink, sheet, at: QuickMap::default(), waiting: vec![], next: (1.0, 1.0), high: 0.0 })
        }
    }
    /// Room for one of this size. None: the sheet is full.
    fn room(&mut self, w: f32, h: f32) -> Option<(f32, f32)> {
        let s = SHEET as f32;
        if self.next.0 + w + 1.0 > s {
            self.next = (1.0, self.next.1 + self.high + 1.0);
            self.high = 0.0;
        }
        if self.next.1 + h + 1.0 > s {
            return None;
        }
        let at = self.next;
        self.next.0 += w + 1.0;
        self.high = self.high.max(h);
        Some(at)
    }
    /// Draws the ones that are needed again and again.
    fn make(&mut self, g: &Gfx) -> Result<()> {
        let rest = if self.waiting.len() > AT_ONCE { self.waiting.split_off(AT_ONCE) } else { vec![] };
        let now = std::mem::replace(&mut self.waiting, rest);
        unsafe {
            self.pen.SetTarget(&self.sheet);
            self.pen.BeginDraw();
            for (key, shape) in now {
                let b = match &shape {
                    Shape::Lines(p, width, s) => {
                        let b = p.GetWidenedBounds(*width, &g.round, None, 0.1)?;
                        r(b.left * s, b.top * s, (b.right - b.left) * s, (b.bottom - b.top) * s)
                    }
                    Shape::Ring(k, width) => r(0.0, 0.0, 0.0, 0.0).grow(k + width / 2.0),
                    Shape::Dot(k) => r(0.0, 0.0, 0.0, 0.0).grow(*k),
                };
                let (fx, fy) = (f32::from(key.x) / STEPS, f32::from(key.y) / STEPS);
                let (left, top) = ((b.x + fx).floor() - 1.0, (b.y + fy).floor() - 1.0);
                let (w, h) = ((b.right() + fx).ceil() + 1.0 - left, (b.bottom() + fy).ceil() + 1.0 - top);
                let Some((x, y)) = self.room(w, h) else {
                    // Full: it begins again, with the ones that are needed now.
                    self.at.clear();
                    self.waiting.clear();
                    (self.next, self.high) = ((1.0, 1.0), 0.0);
                    self.pen.SetTransform(&Matrix3x2::identity());
                    self.pen.Clear(None);
                    break;
                };
                let (ox, oy) = (x - left + fx, y - top + fy);
                let scale = if let Shape::Lines(_, _, s) = &shape { *s } else { 1.0 };
                self.pen.SetTransform(&Matrix3x2 { M11: scale, M12: 0.0, M21: 0.0, M22: scale, M31: ox, M32: oy });
                let round = |k: f32| D2D1_ELLIPSE { point: Vector2::default(), radiusX: k, radiusY: k };
                match &shape {
                    Shape::Lines(p, width, _) => self.pen.DrawGeometry(p, &self.ink, *width, &g.round),
                    Shape::Ring(k, width) => self.pen.DrawEllipse(&round(*k), &self.ink, *width, None),
                    Shape::Dot(k) => self.pen.FillEllipse(&round(*k), &self.ink),
                }
                self.at.insert(key, Sign::Kept(r(x, y, w, h).d2d(), (left, top)));
            }
            self.pen.EndDraw(None, None)
        }
    }
}
impl Gfx {
    /// Stamps something from the sheet, if it's there. If not, it's made once it was needed in a few pictures. `x` and `y`: where it stands
    /// on the screen, in pixels.
    fn stamp(&self, what: u64, shape: impl FnOnce() -> Shape, x: f32, y: f32, c: Colour) -> bool {
        let mut own = self.signs.borrow_mut();
        let Some(own) = own.get_or_insert_with(|| Signs::new(self).ok()) else { return false };
        // The whole pixel, and the eighth of a pixel after it.
        let split = |v: f32| {
            let n = (v * STEPS).round();
            let whole = (n / STEPS).floor();
            (whole, (n - whole * STEPS) as u8)
        };
        let ((px, sx), (py, sy)) = (split(x), split(y));
        let key = Key { what, x: sx, y: sy };
        match own.at.get_mut(&key) {
            Some(Sign::Kept(from, off)) => {
                // (The place, seen through whatever moves or enlarges what's drawn now.)
                let (kx, ky) = (1.0 / self.mat.M11, 1.0 / self.mat.M22);
                let to = r(
                    (px + off.0 - self.mat.M31) * kx,
                    (py + off.1 - self.mat.M32) * ky,
                    (from.right - from.left) * kx,
                    (from.bottom - from.top) * ky,
                );
                unsafe {
                    self.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                    self.dc.FillOpacityMask(&own.sheet, self.ink(c), Some(&to.d2d()), Some(from));
                    self.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                }
                true
            }
            Some(Sign::Waits) => false,
            Some(Sign::Seen(n, last)) => {
                if *last != self.frame {
                    (*n, *last) = (*n + 1, self.frame);
                    if *n >= 3 {
                        own.at.insert(key, Sign::Waits);
                        own.waiting.push((key, shape()));
                    }
                }
                false
            }
            None => {
                // (Something that grows leaves one behind in every picture.)
                if own.at.len() > 6000 {
                    let now = self.frame;
                    own.at.retain(|_, s| !matches!(s, Sign::Seen(_, last) if now.saturating_sub(*last) > 30));
                }
                own.at.insert(key, Sign::Seen(1, self.frame));
                false
            }
        }
    }
    /// Whether what's drawn now is neither turned nor squeezed, and how much it's enlarged.
    fn enlarged(&self) -> Option<f32> {
        let m = &self.mat;
        (m.M12 == 0.0 && m.M21 == 0.0 && m.M11 > 0.0 && (m.M11 - m.M22).abs() <= m.M11 * 1e-4).then_some(m.M11)
    }
    fn on_sheet(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.mat.M11 + self.mat.M31, y * self.mat.M22 + self.mat.M32)
    }
    /// An icon from the sheet. False: it has to be drawn from its lines. `size` is that of its box, `width` that of its lines in units of it.
    pub(super) fn stamp_icon(&self, path: &ID2D1PathGeometry1, x: f32, y: f32, size: f32, width: f32, c: Colour) -> bool {
        let Some(k) = self.enlarged() else { return false };
        let s = size * k / 24.0;
        if !(6.0..=LARGEST).contains(&(size * k)) {
            return false;
        }
        let (x, y) = self.on_sheet(x, y);
        let what = crate::ui::id((path.as_raw() as usize, (s * 1536.0).round() as u32, (width * 64.0).round() as u32));
        self.stamp(what, || Shape::Lines(path.clone(), width, s), x, y, c)
    }
    pub(super) fn stamp_ring(&self, x: f32, y: f32, radius: f32, width: f32, c: Colour) -> bool {
        let Some(k) = self.enlarged() else { return false };
        let (radius, width) = (radius * k, width * k);
        if radius < 1.0 || (radius * 2.0 + width) > LARGEST / 2.0 {
            return false;
        }
        let (x, y) = self.on_sheet(x, y);
        let what = crate::ui::id(("ring", (radius * 64.0).round() as u32, (width * 64.0).round() as u32));
        self.stamp(what, || Shape::Ring(radius, width), x, y, c)
    }
    pub(super) fn stamp_dot(&self, x: f32, y: f32, radius: f32, c: Colour) -> bool {
        let Some(k) = self.enlarged() else { return false };
        let radius = radius * k;
        if !(1.0..=LARGEST / 4.0).contains(&radius) {
            return false;
        }
        let (x, y) = self.on_sheet(x, y);
        self.stamp(crate::ui::id(("dot", (radius * 64.0).round() as u32)), || Shape::Dot(radius), x, y, c)
    }
    /// Makes the ones that were needed in the last few pictures. Between two pictures: nothing that's being drawn uses the sheet then.
    pub(super) fn stamps_made(&mut self) {
        let Some(Some(mut own)) = self.signs.take() else { return };
        // (If it fails, they're drawn from their lines from now on.)
        let good = own.waiting.is_empty() || own.make(self).is_ok();
        *self.signs.get_mut() = Some(good.then_some(own));
    }
}
