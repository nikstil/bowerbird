//! Parts of the screen that stay as they are for a while, such as the row of keys at the bottom. They're drawn once, into a picture of
//! their own, and from then on only that picture is shown, until they say something else.
use super::*;

struct Part {
    bmp: ID2D1Bitmap1,
    used: u64,
    /// In tests: the texts in it, and where.
    said: Vec<(String, R)>,
}
/// How things were before a part was begun.
struct Before {
    key: u64,
    bmp: ID2D1Bitmap1,
    dc: ID2D1DeviceContext,
    more: Option<ID2D1DeviceContext1>,
    mat: Matrix3x2,
    alpha: f32,
    said: Vec<(String, R)>,
}
#[derive(Default)]
pub struct Still {
    side: Option<ID2D1DeviceContext>,
    parts: HashMap<u64, Part>,
    before: Option<Before>,
    /// Parts that aren't kept yet, and in which picture each was last asked for.
    asked: QuickMap<u64, u64>,
}
impl Gfx {
    /// Whether this part is worth keeping: it was needed in a picture before this one too. What moves or changes is another part in every
    /// picture, and is better drawn straight away.
    pub fn keep_soon(&mut self, key: u64) -> bool {
        let now = self.frame;
        let still = self.stays.get_mut();
        if still.parts.contains_key(&key) {
            return true;
        }
        if still.asked.len() > 300 {
            still.asked.retain(|_, f| now.saturating_sub(*f) < 4);
        }
        still.asked.insert(key, now).is_some_and(|f| f != now)
    }
    /// Draws a part that often stays as it is: from the second picture on it's only shown. The key says everything it depends on.
    pub fn resting(&mut self, key: u64, all: R, draw: impl Fn(&Gfx)) {
        if !self.keep_soon(key) {
            return draw(self);
        }
        if self.keep_begin(key, all) {
            draw(self);
            self.keep_end();
        }
        self.keep_show(key, all);
    }
    /// Begins a part that's kept under this key. False: it's there already, so only show it. Otherwise draw it as usual, all of it
    /// inside `a`, which stands on whole pixels, and call `keep_end`. Nothing in it may depend on what's behind it, such as glass.
    pub fn keep_begin(&mut self, key: u64, a: R) -> bool {
        let now = self.frame;
        let still = self.stays.get_mut();
        if let Some(p) = still.parts.get_mut(&key) {
            p.used = now;
            return false;
        }
        // (If there's no room for a picture, it's drawn straight onto the screen.)
        let made = unsafe {
            (|| -> Result<(ID2D1DeviceContext, ID2D1Bitmap1)> {
                let side = match &still.side {
                    Some(s) => s.clone(),
                    None => {
                        let s = self.dc.GetDevice()?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
                        s.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
                        still.side = Some(s.clone());
                        s
                    }
                };
                let bmp = side.CreateBitmap(
                    D2D_SIZE_U { width: a.w.ceil().max(1.0) as u32, height: a.h.ceil().max(1.0) as u32 },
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
                Ok((side, bmp))
            })()
        };
        let Ok((side, bmp)) = made else { return true };
        let more = side.cast::<ID2D1DeviceContext1>().ok();
        still.before = Some(Before {
            key,
            bmp: bmp.clone(),
            dc: std::mem::replace(&mut self.dc, side),
            more: std::mem::replace(&mut self.more, more),
            mat: self.mat,
            alpha: self.alpha,
            said: std::mem::take(self.seen.get_mut()),
        });
        self.alpha = 1.0;
        self.mat = Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: -a.x, M32: -a.y };
        unsafe {
            self.dc.SetTarget(&bmp);
            self.dc.BeginDraw();
            self.dc.SetTransform(&self.mat);
            self.dc.Clear(None);
        }
        true
    }
    pub fn keep_end(&mut self) {
        let Some(b) = self.stays.get_mut().before.take() else { return };
        let done = unsafe {
            let done = self.dc.EndDraw(None, None);
            self.dc.SetTarget(None);
            done
        };
        (self.dc, self.more, self.mat, self.alpha) = (b.dc, b.more, b.mat, b.alpha);
        let said = std::mem::replace(self.seen.get_mut(), b.said);
        if done.is_ok() {
            let now = self.frame;
            let parts = &mut self.stays.get_mut().parts;
            if parts.len() > 24 {
                parts.retain(|_, p| now.saturating_sub(p.used) < 200);
            }
            parts.insert(b.key, Part { bmp: b.bmp, used: now, said });
        }
    }
    /// Nothing moves: only the parts on the screen stay.
    pub(super) fn keep_rest(&self) {
        let now = self.frame;
        self.stays.borrow_mut().parts.retain(|_, p| now.saturating_sub(p.used) < 4);
    }
    /// Shows what was kept, at the same place or somewhere else.
    pub fn keep_show(&self, key: u64, a: R) {
        let still = self.stays.borrow();
        let Some(p) = still.parts.get(&key) else { return };
        if self.log && self.alpha > 0.4 {
            let all = p.said.iter().map(|(t, b)| (t.clone(), self.on_screen(r(b.x + a.x, b.y + a.y, b.w, b.h))));
            self.seen.borrow_mut().extend(all);
        }
        unsafe {
            let size = p.bmp.GetSize();
            let to = r(a.x, a.y, size.width, size.height).d2d();
            self.dc.DrawBitmap(&p.bmp, Some(&to), self.alpha, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
        }
    }
}
