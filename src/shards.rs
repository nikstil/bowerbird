//! The shapes of the note maps. They're worked out once in the measure of the map, and stay on the graphics chip. From picture to picture only
//! the camera changes, and how each note shows, so thousands of notes take no more work than ten. What they look like is in shards.hlsl.
use super::*;

/// What a shape is made of.
#[derive(Clone, Copy, PartialEq, Debug)]
#[repr(u8)]
pub enum Stuff {
    Plain = 0,
    Paint = 1,
    Die = 2,
    Spine = 3,
    Gem = 4,
    Plane = 5,
    Head = 6,
    Lamps = 7,
    Velvet = 8,
    Metal = 9,
    Shine = 10,
    Squares = 11,
    Land = 12,
}
/// One shape: four rows of numbers, as shards.hlsl reads them.
#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Shard([f32; 16]);
impl Shard {
    fn new(points: [f32; 8], c: Colour, kind: f32, stuff: f32) -> Shard {
        let p = points;
        Shard([p[0], p[1], p[2], p[3], p[4], p[5], p[6], p[7], c[0], c[1], c[2], c[3], kind, stuff, -1.0, 0.0])
    }
    /// A box around a middle.
    pub fn cube(x: f32, y: f32, half_w: f32, half_h: f32, c: Colour) -> Shard {
        Shard::new([x, y, half_w, half_h, 0.0, 0.0, 0.0, 0.0], c, 0.0, 0.0)
    }
    pub fn rect(a: R, c: Colour) -> Shard {
        Shard::cube(a.cx(), a.cy(), a.w / 2.0, a.h / 2.0, c)
    }
    pub fn four(p: [(f32, f32); 4], c: Colour) -> Shard {
        Shard::new([p[0].0, p[0].1, p[1].0, p[1].1, p[2].0, p[2].1, p[3].0, p[3].1], c, 1.0, 0.0)
    }
    pub fn disc(x: f32, y: f32, radius: f32, c: Colour) -> Shard {
        Shard::new([x, y, radius, 0.0, 0.0, 0.0, 0.0, 0.0], c, 2.0, 0.0)
    }
    pub fn ring(x: f32, y: f32, radius: f32, width: f32, c: Colour) -> Shard {
        Shard::new([x, y, radius, width, 0.0, 0.0, 0.0, 0.0], c, 2.0, 0.0)
    }
    pub fn light(x: f32, y: f32, radius: f32, c: Colour) -> Shard {
        Shard::new([x, y, radius, 0.0, 0.0, 0.0, 0.0, 0.0], c, 3.0, 0.0)
    }
    /// A part of a ring, from an angle on and how far.
    pub fn arc(x: f32, y: f32, radius: f32, width: f32, from: f32, far: f32, c: Colour) -> Shard {
        Shard::new([x, y, radius, width / 2.0, from, far, 0.0, 0.0], c, 4.0, 0.0)
    }
    pub fn curve(from: (f32, f32), bend: (f32, f32), to: (f32, f32), width: f32, c: Colour) -> Shard {
        Shard::new([from.0, from.1, bend.0, bend.1, to.0, to.1, width / 2.0, 0.0], c, 5.0, 0.0)
    }
    pub fn line(from: (f32, f32), to: (f32, f32), width: f32, c: Colour) -> Shard {
        Shard::curve(from, ((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0), to, width, c)
    }
    /// Which note it belongs to: it shows, shines and grows with it.
    pub fn of(mut self, note: usize) -> Shard {
        self.0[14] = note as f32;
        self
    }
    /// What it's made of, and the number that needs.
    pub fn made(mut self, stuff: Stuff, own: f32) -> Shard {
        (self.0[13], self.0[15]) = (f32::from(stuff as u8), own);
        self
    }
    /// The number of a material that only some kinds have: for four corners 1 glass, 2 a wall, 3 a roof, 4 only the edge, 5 land; for a disc 1 a wafer,
    /// 2 frosted ground; for a part of a ring 1 a trail; for a curve 1 light.
    pub fn as_(mut self, stuff: u8, own: f32) -> Shard {
        (self.0[13], self.0[15]) = (f32::from(stuff), own);
        self
    }
    /// How round the corners of a box are.
    pub fn round(mut self, r: f32) -> Shard {
        self.0[4] = r;
        self
    }
    pub fn turned(mut self, angle: f32) -> Shard {
        self.0[5] = angle;
        self
    }
    /// Only the frame of a box.
    pub fn frame(mut self, width: f32) -> Shard {
        self.0[6] = width;
        self
    }
    /// One more number for some boxes: the cut of a gem, how wide lines on the ground are. For a dashed curve, how fast it runs.
    pub fn more(mut self, n: f32) -> Shard {
        self.0[7] = n;
        self
    }
    /// A line of dashes, each as long as this.
    pub fn dashed(mut self, long: f32) -> Shard {
        self.0[15] = long;
        self
    }
    fn bent(&self) -> bool {
        self.0[12] > 3.5
    }
}
/// How each note shows: how much of it, how lit, how grown, how fresh.
pub type Shown = [f32; 4];
/// Where the camera is.
#[derive(Clone, Copy, Debug)]
pub struct Cam {
    /// The point of the map in the middle, and where that is on the screen.
    pub mid: (f32, f32),
    pub at: (f32, f32),
    /// How many points of the screen one of the map takes.
    pub scale: f32,
    pub time: f32,
    /// From the top and the bottom: where it fades, and how high that is.
    pub edges: [f32; 4],
    /// Only inside this box of the screen. `at` still counts from the corner of the screen.
    pub within: Option<R>,
}

struct Cloth {
    _buffer: ID3D11Buffer,
    view: ID3D11ShaderResourceView,
    /// Straight shapes and bent ones are drawn in turns: where each run begins, how long it is, and which of the two it is.
    runs: Vec<(u32, u32, bool)>,
    used: u64,
}
/// A list of numbers that's filled anew now and then.
struct Slate {
    buffer: ID3D11Buffer,
    view: ID3D11ShaderResourceView,
    room: usize,
}
pub struct Bench {
    flat: ID3D11VertexShader,
    bent: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    data: ID3D11Buffer,
    from: ID3D11Buffer,
    blend: ID3D11BlendState,
    cloths: HashMap<u64, Cloth>,
    states: Option<Slate>,
    /// What's drawn over the map: lines to other notes, and so on.
    loose: Option<Slate>,
    /// For when it can't be drawn on the screen itself.
    beside: Option<(ID3D11RenderTargetView, ID2D1Bitmap1, (u32, u32))>,
}
unsafe fn constant(d3d: &ID3D11Device, size: u32) -> Result<ID3D11Buffer> {
    let mut b = None;
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: size,
        Usage: D3D11_USAGE_DEFAULT,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        ..Default::default()
    };
    d3d.CreateBuffer(&desc, None, Some(&mut b))?;
    b.ok_or(Error::from(E_FAIL))
}
/// Rows of four numbers that a program on the chip can read.
unsafe fn rows(d3d: &ID3D11Device, room: usize, with: Option<&[f32]>) -> Result<(ID3D11Buffer, ID3D11ShaderResourceView)> {
    let (mut b, mut v) = (None, None);
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: (room * 16) as u32,
        Usage: if with.is_some() { D3D11_USAGE_IMMUTABLE } else { D3D11_USAGE_DYNAMIC },
        BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
        CPUAccessFlags: if with.is_some() { 0 } else { D3D11_CPU_ACCESS_WRITE.0 as u32 },
        ..Default::default()
    };
    let first = with.map(|w| D3D11_SUBRESOURCE_DATA { pSysMem: w.as_ptr() as _, ..Default::default() });
    d3d.CreateBuffer(&desc, first.as_ref().map(|f| f as *const _), Some(&mut b))?;
    let b: ID3D11Buffer = b.ok_or(Error::from(E_FAIL))?;
    let mut look = D3D11_SHADER_RESOURCE_VIEW_DESC {
        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
        ViewDimension: D3D11_SRV_DIMENSION_BUFFER,
        ..Default::default()
    };
    look.Anonymous.Buffer.Anonymous1.FirstElement = 0;
    look.Anonymous.Buffer.Anonymous2.NumElements = room as u32;
    d3d.CreateShaderResourceView(&b, Some(&look), Some(&mut v))?;
    Ok((b, v.ok_or(Error::from(E_FAIL))?))
}
fn numbers<T: Copy>(l: &[T]) -> &[f32] {
    unsafe { std::slice::from_raw_parts(l.as_ptr() as *const f32, size_of_val(l) / 4) }
}
impl Slate {
    unsafe fn fill(d3d: &ID3D11Device, im: &ID3D11DeviceContext, slot: &mut Option<Slate>, with: &[f32]) -> Result<()> {
        let need = with.len() / 4;
        if slot.as_ref().is_none_or(|s| s.room < need) {
            let room = need.next_power_of_two().max(64);
            let (buffer, view) = rows(d3d, room, None)?;
            *slot = Some(Slate { buffer, view, room });
        }
        let s = slot.as_ref().unwrap();
        let mut door = D3D11_MAPPED_SUBRESOURCE::default();
        im.Map(&s.buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut door))?;
        std::ptr::copy_nonoverlapping(with.as_ptr(), door.pData as *mut f32, with.len());
        im.Unmap(&s.buffer, 0);
        Ok(())
    }
}
fn runs(list: &[Shard]) -> Vec<(u32, u32, bool)> {
    let mut out: Vec<(u32, u32, bool)> = vec![];
    for (i, s) in list.iter().enumerate() {
        match out.last_mut() {
            Some(l) if l.2 == s.bent() => l.1 += 1,
            _ => out.push((i as u32, 1, s.bent())),
        }
    }
    out
}
impl Bench {
    unsafe fn new(d3d: &ID3D11Device) -> Result<Bench> {
        let (mut flat, mut bent, mut ps, mut blend) = (None, None, None, None);
        d3d.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/shards.vs_flat")), None, Some(&mut flat))?;
        d3d.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/shards.vs_bent")), None, Some(&mut bent))?;
        d3d.CreatePixelShader(include_bytes!(concat!(env!("OUT_DIR"), "/shards.ps")), None, Some(&mut ps))?;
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
        Ok(Bench {
            flat: flat.ok_or_else(none)?,
            bent: bent.ok_or_else(none)?,
            ps: ps.ok_or_else(none)?,
            data: constant(d3d, 64)?,
            from: constant(d3d, 16)?,
            blend: blend.ok_or_else(none)?,
            cloths: HashMap::new(),
            states: None,
            loose: None,
            beside: None,
        })
    }
}
impl Gfx {
    /// Draws a map. `key` stands for its shapes: they go to the chip once, and stay there as long as they're used. `shown` says how each note
    /// shows. `over` is drawn on top of it, and may be different each time.
    pub fn map(&mut self, key: u64, list: &[Shard], shown: &[Shown], over: &[Shard], cam: Cam) -> bool {
        if self.alpha < 0.003 {
            return true;
        }
        unsafe { self.map_on(key, list, shown, over, cam).is_ok() }
    }
    unsafe fn map_on(&mut self, key: u64, list: &[Shard], shown: &[Shown], over: &[Shard], cam: Cam) -> Result<()> {
        let none = || Error::from(E_FAIL);
        let mut bench = self.bench.borrow_mut();
        let bench = bench.get_or_insert_with(|| Bench::new(&self.d3d).ok()).as_mut().ok_or_else(none)?;
        if !list.is_empty() && !bench.cloths.contains_key(&key) {
            // Maps that nobody looked at for a while make room.
            if bench.cloths.len() > 13
                && let Some(old) = bench.cloths.iter().min_by_key(|c| c.1.used).map(|c| *c.0)
            {
                bench.cloths.remove(&old);
            }
            let (buffer, view) = rows(&self.d3d, list.len() * 4, Some(numbers(list)))?;
            bench.cloths.insert(key, Cloth { _buffer: buffer, view, runs: runs(list), used: 0 });
        }
        let im = &self.im;
        let all: &[Shown] = if shown.is_empty() { &[[1.0, 0.0, 1.0, 1.0]] } else { shown };
        Slate::fill(&self.d3d, im, &mut bench.states, numbers(all))?;
        if !over.is_empty() {
            Slate::fill(&self.d3d, im, &mut bench.loose, numbers(over))?;
        }
        // On the screen itself if that's possible. Otherwise on a sheet of its own, which is then laid on it.
        let straight = self.layers == 0 && !self.aside && (self.apart && self.sheet.is_some() || !self.apart && self.target.is_some());
        let size = (self.w.ceil().max(1.0) as u32, self.h.ceil().max(1.0) as u32);
        self.dc.Flush(None, None)?;
        let on = if straight {
            if self.apart { self.sheet.as_ref().map(|s| s.under.clone()) } else { self.target.as_ref().map(|t| t.view.clone()) }
                .ok_or_else(none)?
        } else {
            if bench.beside.as_ref().is_none_or(|b| b.2 != size) {
                let tex = self.canvas(size.0, size.1)?;
                let mut view = None;
                self.d3d.CreateRenderTargetView(&tex, None, Some(&mut view))?;
                let bmp = self.dc.CreateBitmapFromDxgiSurface(
                    &tex.cast::<IDXGISurface>()?,
                    Some(&D2D1_BITMAP_PROPERTIES1 { pixelFormat: BGRA, dpiX: 96.0, dpiY: 96.0, ..Default::default() }),
                )?;
                bench.beside = Some((view.ok_or_else(none)?, bmp, size));
            }
            let view = bench.beside.as_ref().unwrap().0.clone();
            im.ClearRenderTargetView(&view, &[0.0; 4]);
            view
        };
        let m = self.mat;
        let large = m.M11.hypot(m.M12);
        let at = (cam.at.0 * m.M11 + cam.at.1 * m.M21 + m.M31, cam.at.0 * m.M12 + cam.at.1 * m.M22 + m.M32);
        let scale = cam.scale * large;
        let light = ((at.0 - cam.mid.0 * scale), (at.1 - cam.mid.1 * scale));
        // In a box of its own, everything counts from its corner.
        let port = cam.within.map(|b| r(b.x * m.M11 + m.M31, b.y * m.M22 + m.M32, b.w * m.M11, b.h * m.M22));
        let (at, room) = match port {
            Some(b) => ((at.0 - b.x, at.1 - b.y), (b.w, b.h)),
            None => (at, (self.w, self.h)),
        };
        let data = [
            [room.0, room.1, cam.edges[0], cam.edges[2]],
            [cam.edges[1], cam.edges[3], cam.time, if straight { self.alpha } else { 1.0 }],
            [cam.mid.0, cam.mid.1, scale, 1.0],
            [at.0, at.1, light.0, light.1],
        ];
        im.UpdateSubresource(&bench.data, 0, None, data.as_ptr() as _, 0, 0);
        im.OMSetRenderTargets(Some(&[Some(on)]), None);
        im.OMSetBlendState(&bench.blend, None, u32::MAX);
        im.RSSetState(&self.pass.raster);
        im.RSSetViewports(Some(&[D3D11_VIEWPORT {
            TopLeftX: port.map_or(0.0, |b| b.x),
            TopLeftY: port.map_or(0.0, |b| b.y),
            Width: room.0,
            Height: room.1,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        }]));
        im.IASetInputLayout(None);
        im.IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
        im.PSSetShader(&bench.ps, None);
        im.VSSetConstantBuffers(0, Some(&[Some(bench.data.clone()), Some(bench.from.clone())]));
        im.PSSetConstantBuffers(0, Some(&[Some(bench.data.clone())]));
        let states = bench.states.as_ref().map(|s| s.view.clone());
        let draw = |rows: &ID3D11ShaderResourceView, runs: &[(u32, u32, bool)]| {
            im.VSSetShaderResources(0, Some(&[Some(rows.clone()), states.clone()]));
            for (from, many, bent) in runs {
                im.UpdateSubresource(&bench.from, 0, None, [*from, 0, 0, 0].as_ptr() as _, 0, 0);
                im.VSSetShader(if *bent { &bench.bent } else { &bench.flat }, None);
                im.DrawInstanced(if *bent { 42 } else { 4 }, *many, 0, 0);
            }
        };
        if let Some(c) = bench.cloths.get(&key) {
            draw(&c.view, &c.runs);
        }
        if let Some(l) = bench.loose.as_ref().filter(|_| !over.is_empty()) {
            draw(&l.view, &runs(over));
        }
        if let Some(c) = bench.cloths.get_mut(&key) {
            c.used = self.frame;
        }
        im.VSSetShaderResources(0, Some(&[None, None]));
        im.OMSetBlendState(None, None, u32::MAX);
        im.OMSetRenderTargets(None, None);
        if !straight && let Some(b) = &bench.beside {
            self.dc.SetTransform(&Matrix3x2::identity());
            let all = D2D_RECT_F { left: 0.0, top: 0.0, right: size.0 as f32, bottom: size.1 as f32 };
            self.dc.DrawBitmap(&b.1, Some(&all), self.alpha, D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR, None, None);
            self.dc.SetTransform(&self.mat);
        } else if straight {
            bench.beside = None;
        }
        Ok(())
    }
}
