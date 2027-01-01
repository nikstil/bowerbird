//! Your map as land. The chip draws it from where you are (ground.hlsl), this brings the numbers there and knows how high the ground is.
use super::*;

/// How many steps a map is wide, and how high its highest peak could be.
pub const WIDE: f32 = 1600.0;
pub const PEAK: f32 = 27.0;
const GRAIN: usize = 256;

/// A map with its heights.
pub struct Ground {
    /// What it's known by on the chip.
    pub name: u64,
    pub w: usize,
    pub h: usize,
    /// Its colours, blue first.
    pub skin: Vec<u8>,
    /// For every point: how high, how much water, cloud and wood, 16 bits each.
    pub fours: Vec<u64>,
    pub walled: bool,
    grain: Vec<[u8; 4]>,
    /// For every square of a few points: nothing in it or next to it stands higher. Lines go past such squares in one step.
    roof: (usize, usize, Vec<f32>),
}
const SQUARE: usize = 12;
fn roofs(w: usize, h: usize, fours: &[u64]) -> (usize, usize, Vec<f32>) {
    let (cw, ch) = (w.div_ceil(SQUARE), h.div_ceil(SQUARE));
    let mut top = vec![0.0f32; cw * ch];
    for (i, f) in fours.iter().enumerate().take(w * h) {
        let n = |k: u32| (f >> (k * 16) & 0xffff) as f32 / 65535.0;
        let high = n(0) * PEAK + (0.35 + n(0) * 5.5) * 0.55 * (1.0 - n(1)) + n(3) * 0.52;
        let t = &mut top[(i / w / SQUARE) * cw + i % w / SQUARE];
        *t = t.max(high);
    }
    let wide = (0..cw * ch)
        .map(|i| {
            let (x, y) = (i % cw, i / cw);
            let (ys, xs) = (y.saturating_sub(1)..(y + 2).min(ch), x.saturating_sub(1)..(x + 2).min(cw));
            ys.flat_map(|y| xs.clone().map(move |x| (x, y))).map(|(x, y)| top[y * cw + x]).fold(0.0, f32::max) + 0.004
        })
        .collect();
    (cw, ch, wide)
}
fn loose(x: u32, y: u32, n: u32) -> u32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ n.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}
/// A tile of loose numbers, and of treetops seen from above. It goes on without a seam.
fn grain() -> Vec<[u8; 4]> {
    const TREES: i32 = 26;
    let size = GRAIN as f32 / TREES as f32;
    (0..GRAIN * GRAIN)
        .map(|i| {
            let (x, y) = ((i % GRAIN) as u32, (i / GRAIN) as u32);
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let (cx, cy) = ((px / size) as i32, (py / size) as i32);
            let mut top = 0.0f32;
            for (dx, dy) in (-1..=1).flat_map(|a| (-1..=1).map(move |b| (a, b))) {
                let (tx, ty) = (cx + dx, cy + dy);
                let (kx, ky) = (tx.rem_euclid(TREES) as u32, ty.rem_euclid(TREES) as u32);
                let l = |n| (loose(kx, ky, n) % 1000) as f32 / 1000.0;
                let at = ((tx as f32 + 0.15 + 0.7 * l(1)) * size, (ty as f32 + 0.15 + 0.7 * l(2)) * size);
                let wide = size * (0.50 + 0.26 * l(3));
                let far = (px - at.0).hypot(py - at.1) / wide;
                if far < 1.0 {
                    top = top.max((1.0 - far * far).sqrt() * (0.62 + 0.38 * l(4)));
                }
            }
            [(loose(x, y, 7) & 255) as u8, (top * 255.0) as u8, (loose(x, y, 9) & 255) as u8, 255]
        })
        .collect()
}
impl Ground {
    pub fn new(name: u64, w: usize, h: usize, skin: Vec<u8>, fours: Vec<u64>, walled: bool) -> Ground {
        let roof = roofs(w, h, &fours);
        Ground { name, w, h, skin, fours, walled, grain: grain(), roof }
    }
    /// How high the map is, in the steps it's 1600 wide.
    pub fn tall(&self) -> f32 {
        WIDE * self.h as f32 / self.w as f32
    }
    /// Height, water, cloud and wood at a place.
    pub fn four(&self, x: f32, y: f32) -> [f32; 4] {
        let k = self.w as f32 / WIDE;
        let (x, y) = ((x * k - 0.5).clamp(0.0, self.w as f32 - 1.001), (y * k - 0.5).clamp(0.0, self.h as f32 - 1.001));
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let at = |x: usize, y: usize| self.fours.get(y * self.w + x).copied().unwrap_or(0);
        let (a, b, c, d) = (at(ix, iy), at(ix + 1, iy), at(ix, iy + 1), at(ix + 1, iy + 1));
        std::array::from_fn(|i| {
            let n = |v: u64| ((v >> (i * 16)) & 0xffff) as f32 / 65535.0;
            (n(a) * (1.0 - fx) + n(b) * fx) * (1.0 - fy) + (n(c) * (1.0 - fx) + n(d) * fx) * fy
        })
    }
    fn soft(&self, x: f32, y: f32) -> f32 {
        let (ix, iy) = (x.floor(), y.floor());
        let (fx, fy) = (x - ix, y - iy);
        let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let n = |dx: i32, dy: i32| {
            let (x, y) = ((ix as i32 + dx).rem_euclid(GRAIN as i32) as usize, (iy as i32 + dy).rem_euclid(GRAIN as i32) as usize);
            self.grain[y * GRAIN + x][0] as f32 / 255.0
        };
        (n(0, 0) * (1.0 - fx) + n(1, 0) * fx) * (1.0 - fy) + (n(0, 1) * (1.0 - fx) + n(1, 1) * fx) * fy
    }
    /// How high the ground is here, as it looks from close by.
    pub fn high(&self, x: f32, y: f32) -> f32 {
        let l = self.four(x, y);
        let n = self.soft(x * 0.5, y * 0.5) * 0.58
            + self.soft(x * 1.7 + 9.0, y * 1.7 + 9.0) * 0.28
            + self.soft(x * 5.1 + 31.0, y * 5.1 + 31.0) * 0.14
            - 0.47;
        l[0] * PEAK + n * (0.35 + l[0] * 5.5) * (1.0 - l[1])
    }
}
/// The light of an hour.
#[derive(Clone, Copy, Debug)]
pub struct Sky {
    /// Where the light comes from: east, south and up.
    pub sun: [f32; 3],
    pub dark: f32,
    pub light: [f32; 3],
    pub top: [f32; 3],
    pub low: [f32; 3],
    pub haze: f32,
}
impl Sky {
    pub fn at(hour: f32) -> Sky {
        type Row = (f32, [f32; 3], [f32; 3], [f32; 3], f32, f32);
        // The hour, the light, the sky above, the sky at the horizon, how dark, and how hazy.
        const DAY: [Row; 10] = [
            (0.0, [0.50, 0.66, 1.02], [0.009, 0.016, 0.046], [0.050, 0.074, 0.145], 1.0, 0.0016),
            (4.6, [0.50, 0.66, 1.02], [0.012, 0.020, 0.054], [0.046, 0.060, 0.116], 0.9, 0.0018),
            (5.9, [1.00, 0.44, 0.20], [0.050, 0.090, 0.210], [0.480, 0.280, 0.210], 0.15, 0.0024),
            (7.4, [2.50, 1.62, 0.92], [0.075, 0.165, 0.400], [0.560, 0.480, 0.430], 0.0, 0.0021),
            (10.0, [3.10, 2.80, 2.35], [0.070, 0.190, 0.480], [0.380, 0.520, 0.680], 0.0, 0.0015),
            (15.0, [3.10, 2.76, 2.25], [0.070, 0.190, 0.480], [0.380, 0.520, 0.680], 0.0, 0.0015),
            (17.4, [2.80, 1.84, 1.02], [0.075, 0.160, 0.390], [0.560, 0.460, 0.390], 0.0, 0.0018),
            (19.0, [1.50, 0.56, 0.22], [0.060, 0.085, 0.220], [0.620, 0.280, 0.170], 0.08, 0.0022),
            (20.6, [0.50, 0.66, 1.02], [0.012, 0.021, 0.058], [0.066, 0.070, 0.132], 0.85, 0.0018),
            (24.0, [0.50, 0.66, 1.02], [0.009, 0.016, 0.046], [0.050, 0.074, 0.145], 1.0, 0.0016),
        ];
        let hour = hour.rem_euclid(24.0);
        let n = DAY.iter().rposition(|d| d.0 <= hour).unwrap_or(0).min(DAY.len() - 2);
        let (a, b) = (DAY[n], DAY[n + 1]);
        let t = (hour - a.0) / (b.0 - a.0);
        let t = t * t * (3.0 - 2.0 * t);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let three = |a: [f32; 3], b: [f32; 3]| [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])];
        let dark = mix(a.4, b.4);
        // The sun goes from the east over the south to the west. At night it's the moon, which stays where it is.
        let way = ((hour - 5.4) / 14.2).clamp(0.0, 1.0) * std::f32::consts::PI;
        let day = [way.cos() * 0.92, 0.42 + 0.1 * way.sin(), way.sin() * 0.86 + 0.06];
        let moon = [-0.46, 0.52, 0.56];
        let k = ((dark - 0.35) / 0.4).clamp(0.0, 1.0);
        let s: [f32; 3] = std::array::from_fn(|i| day[i] + (moon[i] - day[i]) * k);
        let long = (s[0] * s[0] + s[1] * s[1] + s[2] * s[2]).sqrt();
        Sky { sun: s.map(|v| v / long), dark, light: three(a.1, b.1), top: three(a.2, b.2), low: three(a.3, b.3), haze: mix(a.5, b.5) }
    }
}
/// Where you are and where you look.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    /// East, south and up, in steps of the map.
    pub at: [f32; 3],
    /// Where to, 0 is north and it goes round to the east; and how far up.
    pub turn: f32,
    pub lift: f32,
    /// How much it sees from the middle to the top, as a slope.
    pub open: f32,
    pub time: f32,
    pub sky: Sky,
}
impl Eye {
    /// Ahead, to the right and up.
    pub fn ways(&self) -> [[f32; 3]; 3] {
        let ((s, c), (sl, cl)) = (self.turn.sin_cos(), self.lift.sin_cos());
        [[s * cl, -c * cl, sl], [c, s, 0.0], [-s * sl, c * sl, cl]]
    }
    /// Where a place shows in a picture of this size, and how far ahead it is.
    pub fn shows(&self, p: [f32; 3], w: f32, h: f32) -> Option<(f32, f32, f32)> {
        let d: [f32; 3] = std::array::from_fn(|i| p[i] - self.at[i]);
        let [f, r, u] = self.ways().map(|w| w[0] * d[0] + w[1] * d[1] + w[2] * d[2]);
        (f > 0.5).then(|| (w / 2.0 + r / (f * self.open) * h / 2.0, h / 2.0 - u / (f * self.open) * h / 2.0, f))
    }
}
struct On {
    name: u64,
    land: ID3D11ShaderResourceView,
    skin: ID3D11ShaderResourceView,
    grain: ID3D11ShaderResourceView,
    roof: ID3D11ShaderResourceView,
}
pub struct Camera {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    data: ID3D11Buffer,
    held: ID3D11SamplerState,
    round: ID3D11SamplerState,
    on: Option<On>,
    film: Option<(ID3D11RenderTargetView, ID2D1Bitmap1, (u32, u32))>,
}
impl Camera {
    unsafe fn new(d3d: &ID3D11Device) -> Result<Camera> {
        let none = || Error::from(E_FAIL);
        let (mut vs, mut ps, mut data) = (None, None, None);
        d3d.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/ground.vs")), None, Some(&mut vs))?;
        d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/ground.ps")), None, Some(&mut ps))?;
        let desc = D3D11_BUFFER_DESC {
            ByteWidth: 160,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            ..Default::default()
        };
        d3d.CreateBuffer(&desc, None, Some(&mut data))?;
        let sampler = |mode: D3D11_TEXTURE_ADDRESS_MODE| -> Result<ID3D11SamplerState> {
            let mut s = None;
            let desc = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: mode,
                AddressV: mode,
                AddressW: mode,
                MaxLOD: f32::MAX,
                ..Default::default()
            };
            d3d.CreateSamplerState(&desc, Some(&mut s))?;
            s.ok_or(Error::from(E_FAIL))
        };
        Ok(Camera {
            vs: vs.ok_or_else(none)?,
            ps: ps.ok_or_else(none)?,
            data: data.ok_or_else(none)?,
            held: sampler(D3D11_TEXTURE_ADDRESS_CLAMP)?,
            round: sampler(D3D11_TEXTURE_ADDRESS_WRAP)?,
            on: None,
            film: None,
        })
    }
}
/// A picture for the chip, with smaller versions of itself.
unsafe fn sheet<T>(g: &Gfx, format: DXGI_FORMAT, w: usize, h: usize, l: &[T]) -> Result<ID3D11ShaderResourceView> {
    if l.len() * size_of::<T>() < w * h * if format == DXGI_FORMAT_R16G16B16A16_UNORM { 8 } else { 4 } {
        return Err(Error::from(E_FAIL));
    }
    let desc = D3D11_TEXTURE2D_DESC {
        Width: w as u32,
        Height: h as u32,
        MipLevels: 0,
        ArraySize: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
        MiscFlags: D3D11_RESOURCE_MISC_GENERATE_MIPS.0 as u32,
        ..Default::default()
    };
    let (mut tex, mut view) = (None, None);
    g.d3d.CreateTexture2D(&desc, None, Some(&mut tex))?;
    let tex = tex.ok_or(Error::from(E_FAIL))?;
    g.im.UpdateSubresource(&tex, 0, None, l.as_ptr() as _, (size_of_val(l) / h) as u32, 0);
    g.d3d.CreateShaderResourceView(&tex, None, Some(&mut view))?;
    let view = view.ok_or(Error::from(E_FAIL))?;
    g.im.GenerateMips(&view);
    Ok(view)
}
impl Gfx {
    /// Draws the land into a box of the screen. `sharp`: how many points it works out for each one of the screen, along a side.
    pub fn ground(&mut self, land: &Ground, eye: &Eye, b: R, sharp: f32) -> bool {
        if self.alpha < 0.003 {
            return true;
        }
        unsafe {
            let size = ((b.w * sharp).round().within(16.0, 7680.0) as u32, (b.h * sharp).round().within(16.0, 4320.0) as u32);
            let film = (|| -> Result<ID2D1Bitmap1> {
                let had = self.camera.borrow().as_ref().and_then(|c| c.film.as_ref()).filter(|f| f.2 == size).cloned();
                let (view, bmp, _) = match had {
                    Some(f) => f,
                    None => {
                        let tex = self.canvas(size.0, size.1)?;
                        let mut view = None;
                        self.d3d.CreateRenderTargetView(&tex, None, Some(&mut view))?;
                        let bmp = self.dc.CreateBitmapFromDxgiSurface(
                            &tex.cast::<IDXGISurface>()?,
                            Some(&D2D1_BITMAP_PROPERTIES1 {
                                pixelFormat: D2D1_PIXEL_FORMAT { format: FORMAT, alphaMode: D2D1_ALPHA_MODE_IGNORE },
                                dpiX: 96.0,
                                dpiY: 96.0,
                                ..Default::default()
                            }),
                        )?;
                        (view.ok_or(Error::from(E_FAIL))?, bmp, size)
                    }
                };
                self.expose(land, eye, &view, size)?;
                if let Some(c) = self.camera.borrow_mut().as_mut() {
                    c.film = Some((view, bmp.clone(), size));
                }
                Ok(bmp)
            })();
            let Ok(bmp) = film else { return false };
            let all = D2D_RECT_F { left: b.x, top: b.y, right: b.right(), bottom: b.bottom() };
            let how = if sharp == 1.0 { D2D1_INTERPOLATION_MODE_LINEAR } else { D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC };
            self.dc.DrawBitmap(&bmp, Some(&all), self.alpha, how, None, None);
        }
        true
    }
    /// The same as a picture to keep. (Only between two pictures of the screen.)
    pub fn ground_picture(&mut self, land: &Ground, eye: &Eye, w: u32, h: u32) -> Option<Vec<u8>> {
        unsafe {
            let tex = self.canvas(w, h).ok()?;
            let mut view = None;
            self.d3d.CreateRenderTargetView(&tex, None, Some(&mut view)).ok()?;
            self.expose(land, eye, &view?, (w, h)).ok()?;
            self.read(&tex).ok()
        }
    }
    /// The land isn't looked at any more, so the chip can forget it.
    pub fn ground_gone(&self) {
        *self.camera.borrow_mut() = None;
    }
    unsafe fn expose(&self, land: &Ground, eye: &Eye, on: &ID3D11RenderTargetView, size: (u32, u32)) -> Result<()> {
        let none = || Error::from(E_FAIL);
        let mut cam = self.camera.borrow_mut();
        if cam.is_none() {
            *cam = Some(Camera::new(&self.d3d)?);
        }
        let cam = cam.as_mut().ok_or_else(none)?;
        if cam.on.as_ref().is_none_or(|o| o.name != land.name) {
            cam.on = Some(On {
                name: land.name,
                land: sheet(self, DXGI_FORMAT_R16G16B16A16_UNORM, land.w, land.h, &land.fours)?,
                skin: sheet(self, DXGI_FORMAT_B8G8R8A8_UNORM, land.w, land.h, &land.skin)?,
                grain: sheet(self, DXGI_FORMAT_R8G8B8A8_UNORM, GRAIN, GRAIN, &land.grain)?,
                roof: sheet(self, DXGI_FORMAT_R32_FLOAT, land.roof.0, land.roof.1, &land.roof.2)?,
            });
        }
        let here = cam.on.as_ref().ok_or_else(none)?;
        let [f, r, u] = eye.ways();
        let s = eye.sky;
        let with = |v: [f32; 3], n: f32| [v[0], v[1], v[2], n];
        let data = [
            with(eye.at, eye.time),
            with(f, eye.open * size.0 as f32 / size.1 as f32),
            with(r, eye.open),
            with(u, PEAK),
            with(s.sun, s.dark),
            with(s.light, s.haze),
            with(s.top, if land.walled { 1.0 } else { 0.0 }),
            with(s.low, land.tall()),
            [size.0 as f32, size.1 as f32, WIDE, land.h as f32],
            [SQUARE as f32 * WIDE / land.w as f32, land.roof.0 as f32 - 1.0, land.roof.1 as f32 - 1.0, 0.0],
        ];
        let im = &self.im;
        self.dc.Flush(None, None)?;
        im.UpdateSubresource(&cam.data, 0, None, data.as_ptr() as _, 0, 0);
        im.OMSetRenderTargets(Some(&[Some(on.clone())]), None);
        im.OMSetBlendState(None, None, u32::MAX);
        im.RSSetState(&self.pass.raster);
        im.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: size.0 as f32, Height: size.1 as f32, MaxDepth: 1.0, ..Default::default() }]));
        im.IASetInputLayout(None);
        im.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        im.VSSetShader(&cam.vs, None);
        im.PSSetShader(&cam.ps, None);
        im.PSSetConstantBuffers(0, Some(&[Some(cam.data.clone())]));
        im.PSSetShaderResources(
            0,
            Some(&[Some(here.land.clone()), Some(here.skin.clone()), Some(here.grain.clone()), Some(here.roof.clone())]),
        );
        im.PSSetSamplers(0, Some(&[Some(cam.held.clone()), Some(cam.round.clone())]));
        im.Draw(3, 0);
        im.PSSetShaderResources(0, Some(&[None, None, None, None]));
        im.OMSetRenderTargets(None, None);
        Ok(())
    }
}
