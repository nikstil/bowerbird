//! Letters as small pictures, for names whose size and angle change in every picture, such as those of the note map while you zoom. Text made
//! the usual way is made from scratch for each size and each angle. These are made once per size step, and the chip turns and shrinks them.
use super::*;

/// How much larger each step is than the one before. A letter is never shrunk further than that, so it stays sharp.
const STEP: f32 = 1.22;
/// How wide and high a sheet is, in pixels.
const SHEET: u32 = 1024;
/// Free room around each letter, so none of its neighbours shows at its edges.
const PAD: f32 = 2.0;

#[derive(Clone, Copy)]
struct Place {
    /// Where it is on the sheet. Nothing to see: a space.
    from: D2D_RECT_U,
    /// The same part, in points of the text, from the corner of its box.
    to: D2D_RECT_F,
}
struct Sheet {
    bmp: ID2D1Bitmap1,
    /// The places of the letters. None: there was no more room for it.
    at: HashMap<char, Option<Place>>,
    /// Where the next one goes, and how high this row is.
    next: (f32, f32),
    high: f32,
    used: u64,
    waiting: Waiting,
}
#[derive(Default)]
struct Waiting {
    to: Vec<D2D_RECT_F>,
    from: Vec<D2D_RECT_U>,
    ink: Vec<D2D1_COLOR_F>,
    turn: Vec<Matrix3x2>,
}
pub struct Letters {
    pen: ID2D1DeviceContext,
    ink: ID2D1SolidColorBrush,
    sheets: HashMap<(i32, u64), Sheet>,
    main: ID2D1DeviceContext3,
    batch: ID2D1SpriteBatch,
}
impl Letters {
    fn new(g: &Gfx) -> Result<Letters> {
        unsafe {
            let main = g.dc.cast::<ID2D1DeviceContext3>()?;
            let pen = g.dc.GetDevice()?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            pen.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            let ink = pen.CreateSolidColorBrush(&D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 1.0 }, None)?;
            let batch = main.CreateSpriteBatch()?;
            Ok(Letters { pen, ink, sheets: HashMap::new(), main, batch })
        }
    }
    fn sheet(&self, now: u64) -> Result<Sheet> {
        unsafe {
            let bmp = self.pen.CreateBitmap(
                D2D_SIZE_U { width: SHEET, height: SHEET },
                None,
                0,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: BGRA,
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET,
                    ..Default::default()
                },
            )?;
            self.pen.SetTarget(&bmp);
            self.pen.BeginDraw();
            self.pen.Clear(None);
            self.pen.EndDraw(None, None)?;
            Ok(Sheet { bmp, at: HashMap::new(), next: (PAD, PAD), high: 0.0, used: now, waiting: Default::default() })
        }
    }
}
/// The step whose letters are at least this large, and how large they are, in pixels per point of the text.
fn step_of(size: f32) -> (i32, f32) {
    let n = (size.max(0.05).ln() / STEP.ln()).ceil() as i32;
    (n, STEP.powi(n))
}
impl Gfx {
    /// Puts letters at these places, each turned by itself. What's drawn shows with `letters_done`. False if this computer can't do it.
    /// Each of them: the letter, the middle of its foot, its angle in degrees and its width.
    pub(super) fn letters_round(&self, l: &[(char, f32, f32, f32, f32)], base: f32, t: Type, c: Colour) -> bool {
        let mut own = self.stamps.borrow_mut();
        let Some(own) = own.get_or_insert_with(|| Letters::new(self).ok()) else { return false };
        let size = (self.mat.M11 * self.mat.M11 + self.mat.M12 * self.mat.M12).sqrt();
        // Very large letters are few, and would fill a sheet by themselves.
        if size * t.size > 150.0 {
            return false;
        }
        let (n, grown) = step_of(size);
        let mut h = crate::base::Quick::default();
        self.known(&t, &mut h);
        let key = (n, h.finish());
        if !own.sheets.contains_key(&key) {
            let Ok(s) = own.sheet(self.frame) else { return false };
            own.sheets.insert(key, s);
        }
        let (pen, ink) = (own.pen.clone(), own.ink.clone());
        let Some(sheet) = own.sheets.get_mut(&key) else { return false };
        sheet.used = self.frame;
        // New ones are drawn first, all in one go.
        let mut drawing = false;
        let mut b = [0u8; 4];
        for (letter, ..) in l {
            if sheet.at.contains_key(letter) {
                continue;
            }
            let w = self.words(letter.encode_utf8(&mut b), t, 200.0);
            // (Some letters reach out of their box, to the left and right.)
            let out = t.size * 0.35;
            let (pw, ph) = (((w.w + out * 2.0) * grown).ceil(), (w.h * grown).ceil());
            if sheet.next.0 + pw + PAD > SHEET as f32 {
                sheet.next = (PAD, sheet.next.1 + sheet.high + PAD);
                sheet.high = 0.0;
            }
            if sheet.next.1 + ph + PAD > SHEET as f32 || pw + PAD * 2.0 > SHEET as f32 {
                sheet.at.insert(*letter, None);
                continue;
            }
            let (x, y) = sheet.next;
            unsafe {
                if !drawing {
                    drawing = true;
                    pen.SetTarget(&sheet.bmp);
                    pen.BeginDraw();
                }
                pen.SetTransform(&Matrix3x2 { M11: grown, M12: 0.0, M21: 0.0, M22: grown, M31: x + out * grown, M32: y });
                pen.DrawTextLayout(Vector2::default(), &w.layout, &ink, D2D1_DRAW_TEXT_OPTIONS_NONE);
            }
            sheet.at.insert(
                *letter,
                Some(Place {
                    from: D2D_RECT_U { left: x as u32 - 1, top: y as u32 - 1, right: (x + pw) as u32 + 1, bottom: (y + ph) as u32 + 1 },
                    to: D2D_RECT_F {
                        left: -out - 1.0 / grown,
                        top: -1.0 / grown,
                        right: -out + (pw + 1.0) / grown,
                        bottom: (ph + 1.0) / grown,
                    },
                }),
            );
            sheet.next.0 += pw + PAD;
            sheet.high = sheet.high.max(ph);
        }
        if drawing {
            unsafe {
                let _ = pen.EndDraw(None, None);
            }
        }
        if l.iter().any(|x| sheet.at.get(&x.0).is_none_or(Option::is_none)) {
            return false;
        }
        // (A sheet's colours have their see-through part mixed in already, and the batch multiplies.)
        let a = c[3] * self.alpha;
        let ink = D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a };
        for &(letter, px, py, angle, w) in l {
            let Some(Some(p)) = sheet.at.get(&letter) else { continue };
            let (x, y) = (px - w / 2.0, py - base);
            let (s, co) = angle.to_radians().sin_cos();
            let spin = Matrix3x2 { M11: co, M12: s, M21: -s, M22: co, M31: px - px * co + py * s, M32: py - px * s - py * co };
            sheet.waiting.to.push(D2D_RECT_F { left: x + p.to.left, top: y + p.to.top, right: x + p.to.right, bottom: y + p.to.bottom });
            sheet.waiting.from.push(p.from);
            sheet.waiting.ink.push(ink);
            sheet.waiting.turn.push(times(&spin, &self.mat));
        }
        true
    }
    /// Draws the letters that were put down since the last time.
    pub fn letters_done(&self) {
        let mut own = self.stamps.borrow_mut();
        let Some(Some(own)) = own.as_mut() else { return };
        let now = self.frame;
        for s in own.sheets.values_mut().filter(|s| !s.waiting.to.is_empty()) {
            let w = std::mem::take(&mut s.waiting);
            let n = w.to.len() as u32;
            unsafe {
                own.batch.Clear();
                let size = size_of::<D2D_RECT_F>() as u32;
                let done = own.batch.AddSprites(
                    n,
                    w.to.as_ptr(),
                    Some(w.from.as_ptr()),
                    Some(w.ink.as_ptr()),
                    Some(w.turn.as_ptr()),
                    size,
                    size_of::<D2D_RECT_U>() as u32,
                    size_of::<D2D1_COLOR_F>() as u32,
                    size_of::<Matrix3x2>() as u32,
                );
                if done.is_err() {
                    continue;
                }
                own.main.SetTransform(&Matrix3x2::identity());
                own.main.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                own.main.DrawSpriteBatch(&own.batch, 0, n, &s.bmp, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_SPRITE_OPTIONS_NONE);
                own.main.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                own.main.SetTransform(&self.mat);
            }
        }
        // Each takes 4 MB. Those of sizes you've left go again.
        if own.sheets.len() > 6 {
            own.sheets.retain(|_, s| now.saturating_sub(s.used) < 240);
        }
    }
    /// Only the letters that were needed in the last so many pictures stay.
    pub(super) fn letters_go(&self, pictures: u64) {
        if let Some(Some(own)) = self.stamps.borrow_mut().as_mut() {
            own.sheets.retain(|_, s| self.frame.saturating_sub(s.used) < pictures);
        }
    }
}
/// First the one, then the other.
fn times(a: &Matrix3x2, b: &Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        M11: a.M11 * b.M11 + a.M12 * b.M21,
        M12: a.M11 * b.M12 + a.M12 * b.M22,
        M21: a.M21 * b.M11 + a.M22 * b.M21,
        M22: a.M21 * b.M12 + a.M22 * b.M22,
        M31: a.M31 * b.M11 + a.M32 * b.M21 + b.M31,
        M32: a.M31 * b.M12 + a.M32 * b.M22 + b.M32,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// A letter is never enlarged, and hardly shrunk.
    #[test]
    fn steps_fit_every_size() {
        for i in 1..400 {
            let size = i as f32 * 0.05;
            let (_, grown) = step_of(size);
            assert!(grown >= size * 0.999 && grown <= size * STEP * 1.001, "{size} {grown}");
        }
    }
    #[test]
    fn one_turn_after_the_other() {
        let a = Matrix3x2 { M11: 2.0, M12: 0.0, M21: 0.0, M22: 2.0, M31: 1.0, M32: 0.0 };
        let b = Matrix3x2 { M11: 0.0, M12: 1.0, M21: -1.0, M22: 0.0, M31: 0.0, M32: 5.0 };
        // (1, 1) is doubled and moved to (3, 2), then turned a quarter and moved: (-2, 3 + 5).
        let t = times(&a, &b);
        assert_eq!((t.M11 + t.M21 + t.M31, t.M12 + t.M22 + t.M32), (-2.0, 8.0));
    }
}
