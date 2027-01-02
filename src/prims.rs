//! What each kind of shape costs, one by one: for measuring only. Run with the step "prims".
use super::*;
use std::time::Instant;
use windows::core::implement;

impl Gfx {
    pub fn prims(&mut self) {
        let n = 400usize;
        let at = |i: usize| (40.0 + (i % 20) as f32 * 120.3, 60.0 + (i / 20) as f32 * 64.7);
        let words: Vec<_> = (0..40).map(|i| self.words(&format!("Colour studies {i}"), font(18.0), 400.0)).collect();
        let ring = unsafe {
            let e = D2D1_ELLIPSE { point: Vector2::default(), radiusX: 6.0, radiusY: 6.0 };
            self.factory.CreateEllipseGeometry(&e).ok().and_then(|g| {
                let m = self.more.as_ref()?;
                Some((m.CreateStrokedGeometryRealization(&g, 0.1, 1.4, None).ok()?, m.CreateFilledGeometryRealization(&g, 0.1).ok()?))
            })
        };
        // A small picture of a ring, used as a mask for any colour.
        let mask = unsafe {
            let mut px = vec![0u8; 16 * 16 * 4];
            for (i, p) in px.chunks_exact_mut(4).enumerate() {
                let d = ((i % 16) as f32 - 7.5).hypot((i / 16) as f32 - 7.5);
                p.fill(((1.2 - (d - 6.0).abs()).clamp(0.0, 1.0) * 255.0) as u8);
            }
            self.dc
                .CreateBitmap(
                    D2D_SIZE_U { width: 16, height: 16 },
                    Some(px.as_ptr() as _),
                    64,
                    &D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() },
                )
                .ok()
        };
        let sprites = self.dc.cast::<ID2D1DeviceContext3>().ok();
        let batch = sprites.as_ref().and_then(|s| unsafe { s.CreateSpriteBatch().ok() });
        let (mask2, mask3) = (mask.clone(), mask.clone());
        let runs: Vec<_> = (0..40).map(|i| runs_of(&self.words(&format!("Colour studies {i}"), font(18.0), 400.0).layout)).collect();
        println!("prims: runs in a text: {:?}", runs.iter().map(Vec::len).collect::<Vec<_>>().first());
        let list: Vec<(&str, Box<dyn Fn(&Gfx, usize, f32, f32)>)> = vec![
            ("nothing", Box::new(|_, _, _, _| {})),
            ("rectangle", Box::new(|g, _, x, y| g.fill(r(x, y, 110.0, 46.0), white(0.1)))),
            ("rounded 12", Box::new(|g, _, x, y| g.block(r(x, y, 110.0, 46.0), 12.0, white(0.1)))),
            ("rounded 23 (pill)", Box::new(|g, _, x, y| g.block(r(x, y, 110.0, 46.0), 23.0, white(0.1)))),
            ("rounded, small bar", Box::new(|g, _, x, y| g.block(r(x, y, 6.0, 46.0), 3.0, white(0.1)))),
            ("rounded 12, whole pixels", Box::new(|g, _, x, y| g.block(r(x.floor(), y.floor(), 110.0, 46.0), 12.0, white(0.1)))),
            ("rounded 12, each another colour", Box::new(|g, i, x, y| g.block(r(x, y, 110.0, 46.0), 12.0, white(0.1 + i as f32 * 0.0005)))),
            ("frame", Box::new(|g, _, x, y| g.frame(r(x, y, 110.0, 46.0), 12.0, 1.5, white(0.4)))),
            ("dot", Box::new(|g, _, x, y| g.dot(x, y, 6.0, white(0.4)))),
            ("ring", Box::new(|g, _, x, y| g.ring(x, y, 6.0, 1.4, white(0.4)))),
            (
                "ring, made once",
                Box::new(move |g, _, x, y| {
                    if let (Some((o, _)), Some(m)) = (&ring, &g.more) {
                        unsafe {
                            g.dc.SetTransform(&Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: x, M32: y });
                            m.DrawGeometryRealization(o, g.ink(white(0.4)));
                            g.dc.SetTransform(&g.mat);
                        }
                    }
                }),
            ),
            (
                "ring, a small picture",
                Box::new(move |g, _, x, y| unsafe {
                    if let Some(b) = &mask {
                        g.dc.DrawBitmap(b, Some(&r(x - 8.0, y - 8.0, 16.0, 16.0).d2d()), 0.4, D2D1_INTERPOLATION_MODE_LINEAR, None, None);
                    }
                }),
            ),
            (
                "small picture as a mask",
                Box::new(move |g, _, x, y| unsafe {
                    if let Some(b) = &mask2 {
                        g.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                        let to = r(x - 8.0, y - 8.0, 16.0, 16.0).d2d();
                        g.dc.FillOpacityMask(b, g.ink(white(0.4)), Some(&to), None);
                        g.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    }
                }),
            ),
            (
                "small picture as a sprite",
                Box::new(move |g, _, x, y| unsafe {
                    if let (Some(m), Some(b), Some(s)) = (&mask3, &batch, &sprites) {
                        b.Clear();
                        let to = r(x - 8.0, y - 8.0, 16.0, 16.0).d2d();
                        let ink = D2D1_COLOR_F { r: 1.0, g: 0.5, b: 0.2, a: 0.4 };
                        let _ = b.AddSprites(1, &to, None, Some(&ink), None, 16, 0, 16, 0);
                        g.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_ALIASED);
                        s.DrawSpriteBatch(b, 0, 1, m, D2D1_BITMAP_INTERPOLATION_MODE_LINEAR, D2D1_SPRITE_OPTIONS_NONE);
                        g.dc.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
                    }
                }),
            ),
            (
                "a block and a text",
                Box::new(|g, _, x, y| {
                    g.block(r(x, y, 110.0, 46.0), 12.0, white(0.1));
                    g.text("Design", x, y, font(18.0), 400.0, white(0.9));
                }),
            ),
            (
                "a block and an icon",
                Box::new(|g, _, x, y| {
                    g.block(r(x, y, 110.0, 46.0), 12.0, white(0.1));
                    g.icon("settings", x, y, 24.0, 2.0, white(0.9));
                }),
            ),
            (
                "a block, a text and an icon",
                Box::new(|g, _, x, y| {
                    g.block(r(x, y, 110.0, 46.0), 12.0, white(0.1));
                    g.text("Design", x, y, font(18.0), 400.0, white(0.9));
                    g.icon("settings", x, y, 24.0, 2.0, white(0.9));
                }),
            ),
            (
                "glass, a text and an icon",
                Box::new(|g, _, x, y| {
                    g.glass(r(x, y, 110.0, 46.0), 12.0, white(0.1), 0.1);
                    g.text("Design", x, y, font(18.0), 400.0, white(0.9));
                    g.icon("settings", x, y, 24.0, 2.0, white(0.9));
                }),
            ),
            (
                "glass and a text",
                Box::new(|g, _, x, y| {
                    g.glass(r(x, y, 110.0, 46.0), 12.0, white(0.1), 0.1);
                    g.text("Design", x, y, font(18.0), 400.0, white(0.9));
                }),
            ),
            ("line", Box::new(|g, _, x, y| g.line(x, y, x + 100.0, y + 30.0, 1.5, white(0.4)))),
            ("glass", Box::new(|g, _, x, y| g.glass(r(x, y, 110.0, 46.0), 12.0, white(0.1), 0.1))),
            ("glass without a rim", Box::new(|g, _, x, y| g.glass(r(x, y, 110.0, 46.0), 12.0, white(0.1), 0.0))),
            ("icon", Box::new(|g, _, x, y| g.icon("settings", x, y, 24.0, 2.0, white(0.9)))),
            (
                "text, its letters straight away",
                Box::new(move |g, i, x, y| unsafe {
                    let ink = g.ink(white(0.9));
                    for q in &runs[i % 40] {
                        let run = DWRITE_GLYPH_RUN {
                            fontFace: std::mem::ManuallyDrop::new(Some(q.face.clone())),
                            fontEmSize: q.size,
                            glyphCount: q.glyphs.len() as u32,
                            glyphIndices: q.glyphs.as_ptr(),
                            glyphAdvances: q.wide.as_ptr(),
                            glyphOffsets: q.off.as_ptr(),
                            isSideways: false.into(),
                            bidiLevel: 0,
                        };
                        g.dc.DrawGlyphRun(Vector2 { X: x + q.at.0, Y: y + q.at.1 }, &run, None, ink, q.how);
                        drop(std::mem::ManuallyDrop::into_inner(run.fontFace));
                    }
                }),
            ),
            (
                "glass, only the blurred part",
                Box::new(|g, _, x, y| unsafe {
                    if let (Some(s), Some(b)) = (&g.glass, &*g.frost.borrow()) {
                        b.SetOpacity(1.0);
                        let _ = s;
                        g.dc.FillRoundedRectangle(&Gfx::rounded(r(x, y, 110.0, 46.0), 12.0), b);
                    }
                }),
            ),
            (
                "glass, the blurred part with a new bitmap",
                Box::new(|g, _, x, y| unsafe {
                    if let (Some(s), Some(b)) = (&g.glass, &*g.frost.borrow()) {
                        b.SetBitmap(&s.bmp);
                        b.SetOpacity(1.0);
                        g.dc.FillRoundedRectangle(&Gfx::rounded(r(x, y, 110.0, 46.0), 12.0), b);
                    }
                }),
            ),
            (
                "glass, the blurred part moved",
                Box::new(|g, _, x, y| unsafe {
                    if let (Some(s), Some(b)) = (&g.glass, &*g.frost.borrow()) {
                        let _ = s;
                        b.SetTransform(&Matrix3x2 { M11: 4.0, M12: 0.0, M21: 0.0, M22: 4.0, M31: 0.0, M32: 0.0 });
                        g.dc.FillRoundedRectangle(&Gfx::rounded(r(x, y, 110.0, 46.0), 12.0), b);
                    }
                }),
            ),
            ("text", Box::new(move |g, i, x, y| g.say(&words[i % 40], x, y, white(0.9)))),
        ];
        for (name, f) in &list {
            let mut all: Vec<(f64, f64)> = (0..25)
                .map(|_| unsafe {
                    self.catch_up();
                    self.frame += 1;
                    let t = Instant::now();
                    self.dc.BeginDraw();
                    self.dc.SetTransform(&self.mat);
                    for i in 0..n {
                        let (x, y) = at(i);
                        f(self, i, x, y);
                    }
                    let a = t.elapsed().as_secs_f64();
                    let _ = self.dc.EndDraw(None, None);
                    let all = t.elapsed().as_secs_f64();
                    self.stamps_made();
                    (a, all)
                })
                .collect();
            all.sort_by(|a, b| a.1.total_cmp(&b.1));
            let m = all[all.len() / 4];
            println!("prims {name:34} {:6.2} us each ({:5.2} asking)", m.1 * 1e6 / n as f64, m.0 * 1e6 / n as f64);
        }
    }
}

struct Run {
    face: IDWriteFontFace,
    size: f32,
    at: (f32, f32),
    glyphs: Vec<u16>,
    wide: Vec<f32>,
    off: Vec<DWRITE_GLYPH_OFFSET>,
    how: DWRITE_MEASURING_MODE,
}
#[implement(IDWriteTextRenderer)]
struct Catch(std::cell::RefCell<Vec<Run>>);
impl IDWritePixelSnapping_Impl for Catch_Impl {
    fn IsPixelSnappingDisabled(&self, _: *const core::ffi::c_void) -> Result<BOOL> {
        Ok(false.into())
    }
    fn GetCurrentTransform(&self, _: *const core::ffi::c_void, m: *mut DWRITE_MATRIX) -> Result<()> {
        unsafe { *m = DWRITE_MATRIX { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, dx: 0.0, dy: 0.0 } };
        Ok(())
    }
    fn GetPixelsPerDip(&self, _: *const core::ffi::c_void) -> Result<f32> {
        Ok(1.0)
    }
}
impl IDWriteTextRenderer_Impl for Catch_Impl {
    fn DrawGlyphRun(
        &self,
        _: *const core::ffi::c_void,
        x: f32,
        y: f32,
        how: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _: windows::core::Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        unsafe {
            let q = &*run;
            let n = q.glyphCount as usize;
            let Some(face) = (*q.fontFace).clone() else { return Ok(()) };
            self.0.borrow_mut().push(Run {
                face,
                size: q.fontEmSize,
                at: (x, y),
                glyphs: std::slice::from_raw_parts(q.glyphIndices, n).to_vec(),
                wide: std::slice::from_raw_parts(q.glyphAdvances, n).to_vec(),
                off: if q.glyphOffsets.is_null() {
                    vec![DWRITE_GLYPH_OFFSET::default(); n]
                } else {
                    std::slice::from_raw_parts(q.glyphOffsets, n).to_vec()
                },
                how,
            });
        }
        Ok(())
    }
    fn DrawUnderline(
        &self,
        _: *const core::ffi::c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_UNDERLINE,
        _: windows::core::Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn DrawStrikethrough(
        &self,
        _: *const core::ffi::c_void,
        _: f32,
        _: f32,
        _: *const DWRITE_STRIKETHROUGH,
        _: windows::core::Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
    fn DrawInlineObject(
        &self,
        _: *const core::ffi::c_void,
        _: f32,
        _: f32,
        _: windows::core::Ref<IDWriteInlineObject>,
        _: BOOL,
        _: BOOL,
        _: windows::core::Ref<windows::core::IUnknown>,
    ) -> Result<()> {
        Ok(())
    }
}
fn runs_of(l: &IDWriteTextLayout) -> Vec<Run> {
    unsafe {
        let c: IDWriteTextRenderer = Catch(Default::default()).into();
        let _ = l.Draw(None, &c, 0.0, 0.0);
        let own: &Catch = windows::core::AsImpl::<Catch>::as_impl(&c);
        own.0.take()
    }
}
