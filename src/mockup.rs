//! Your design on a real thing: a framed poster, a tote bag, a phone or a book. Each is painted here, point by point, with the
//! design bent to the surface and lit with it. No pictures of other people's things.

/// A picture: red, green, blue, alpha, not premultiplied.
#[derive(Clone)]
pub struct Art {
    pub w: u32,
    pub h: u32,
    pub px: Vec<u8>,
}

pub const SCENES: [(&str, &str); 4] =
    [("Framed poster", "image"), ("Tote bag", "shopping-bag"), ("Phone", "smartphone"), ("Book", "book-open")];
/// The size every scene is painted at.
pub const SIZE: (u32, u32) = (1600, 1200);

type Rgb = [f32; 3];
type P = (f32, f32);

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
fn scale(a: Rgb, k: f32) -> Rgb {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xffff) as f32 / 65535.0
}
/// Soft noise, 0 to 1.
pub fn noise(x: f32, y: f32) -> f32 {
    let (ix, iy) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (sx, sy) = (s(fx), s(fy));
    let top = hash(ix, iy) + (hash(ix + 1, iy) - hash(ix, iy)) * sx;
    let bottom = hash(ix, iy + 1) + (hash(ix + 1, iy + 1) - hash(ix, iy + 1)) * sx;
    top + (bottom - top) * sy
}
fn grain(x: f32, y: f32) -> f32 {
    noise(x / 3.0, y / 3.0) * 0.4 + noise(x / 17.0, y / 17.0) * 0.35 + noise(x / 90.0, y / 90.0) * 0.25 - 0.5
}
/// How far a point is from the edge of a shape with straight sides, clockwise on screen: less than nothing inside.
fn outside(q: &[P], p: P) -> f32 {
    let mut inside = true;
    let mut near = f32::MAX;
    for i in 0..q.len() {
        let (a, b) = (q[i], q[(i + 1) % q.len()]);
        let (ex, ey, px, py) = (b.0 - a.0, b.1 - a.1, p.0 - a.0, p.1 - a.1);
        if ex * py - ey * px < 0.0 {
            inside = false;
        }
        let t = ((px * ex + py * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0);
        near = near.min((px - ex * t).hypot(py - ey * t));
    }
    if inside { -near } else { near }
}
/// 0 outside, 1 inside, with a soft edge this wide.
fn cover(d: f32, soft: f32) -> f32 {
    (0.5 - d / soft.max(0.001)).clamp(0.0, 1.0)
}
/// A box with round corners: how far outside it a point is.
fn round_box(p: P, c: P, half: P, radius: f32) -> f32 {
    let (dx, dy) = ((p.0 - c.0).abs() - (half.0 - radius), (p.1 - c.1).abs() - (half.1 - radius));
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

/// The turn that takes a point of the screen to its place on a flat surface seen at an angle: corners go to 0,0 1,0 1,1 0,1.
pub struct Plane([f32; 9]);
impl Plane {
    pub fn new(q: [P; 4]) -> Plane {
        // From the unit square to the four corners, then turned round.
        let [p0, p1, p2, p3] = q;
        let (dx1, dx2, sx) = (p1.0 - p2.0, p3.0 - p2.0, p0.0 - p1.0 + p2.0 - p3.0);
        let (dy1, dy2, sy) = (p1.1 - p2.1, p3.1 - p2.1, p0.1 - p1.1 + p2.1 - p3.1);
        let den = dx1 * dy2 - dx2 * dy1;
        let (g, h) = if den.abs() < 1e-6 { (0.0, 0.0) } else { ((sx * dy2 - dx2 * sy) / den, (dx1 * sy - sx * dy1) / den) };
        let m = [p1.0 - p0.0 + g * p1.0, p3.0 - p0.0 + h * p3.0, p0.0, p1.1 - p0.1 + g * p1.1, p3.1 - p0.1 + h * p3.1, p0.1, g, h, 1.0];
        let [a, b, c, d, e, f, g, h, i] = m;
        Plane([
            e * i - f * h,
            c * h - b * i,
            b * f - c * e,
            f * g - d * i,
            a * i - c * g,
            c * d - a * f,
            d * h - e * g,
            b * g - a * h,
            a * e - b * d,
        ])
    }
    pub fn at(&self, p: P) -> P {
        let m = &self.0;
        let w = m[6] * p.0 + m[7] * p.1 + m[8];
        ((m[0] * p.0 + m[1] * p.1 + m[2]) / w, (m[3] * p.0 + m[4] * p.1 + m[5]) / w)
    }
}

/// The design at a place on it, 0 to 1 each way, filling a surface of this shape (width over height) without being squashed.
fn sample(art: &Art, u: f32, v: f32, shape: f32, fill: bool) -> (Rgb, f32) {
    let own = art.w as f32 / art.h.max(1) as f32;
    // Filling crops the longer side; fitting leaves room round it.
    let wider = (own > shape) == fill;
    let (u, v) = if wider { ((u - 0.5) * shape / own + 0.5, v) } else { (u, (v - 0.5) * own / shape + 0.5) };
    if !(0.0..=1.0).contains(&u) || !(0.0..=1.0).contains(&v) {
        return ([0.0; 3], 0.0);
    }
    let (x, y) = ((u * art.w as f32 - 0.5).max(0.0), (v * art.h as f32 - 0.5).max(0.0));
    let (ix, iy) = ((x as u32).min(art.w - 1), (y as u32).min(art.h - 1));
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let mut sum = [0.0f32; 4];
    for (dx, dy, k) in [(0, 0, (1.0 - fx) * (1.0 - fy)), (1, 0, fx * (1.0 - fy)), (0, 1, (1.0 - fx) * fy), (1, 1, fx * fy)] {
        let i = (((iy + dy).min(art.h - 1) * art.w + (ix + dx).min(art.w - 1)) * 4) as usize;
        let a = art.px[i + 3] as f32 / 255.0 * k;
        for c in 0..3 {
            sum[c] += art.px[i + c] as f32 / 255.0 * a;
        }
        sum[3] += a;
    }
    let a = sum[3];
    if a <= 0.0 { ([0.0; 3], 0.0) } else { ([sum[0] / a, sum[1] / a, sum[2] / a], a) }
}
/// A design shrunk until it's near the size it's shown at, so thin lines don't break up.
pub fn shrunk(art: &Art, room: u32) -> Art {
    let mut a = art.clone();
    while a.w.max(a.h) >= room * 2 && a.w > 1 && a.h > 1 {
        let (w, h) = (a.w / 2, a.h / 2);
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let mut sum = [0u32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let i = (((y * 2 + dy) * a.w + x * 2 + dx) * 4) as usize;
                    let al = a.px[i + 3] as u32;
                    for c in 0..3 {
                        sum[c] += a.px[i + c] as u32 * al;
                    }
                    sum[3] += al;
                }
                let o = ((y * w + x) * 4) as usize;
                for c in 0..3 {
                    px[o + c] = (sum[c] / sum[3].max(1)) as u8;
                }
                px[o + 3] = (sum[3] / 4) as u8;
            }
        }
        a = Art { w, h, px };
    }
    a
}

/// Paints every point, several rows at a time.
pub fn paint_with(w: u32, h: u32, f: impl Fn(f32, f32) -> Rgb + Sync) -> Art {
    let mut px = vec![255u8; (w * h * 4) as usize];
    let parts = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    let rows = (h as usize).div_ceil(parts);
    std::thread::scope(|s| {
        for (n, chunk) in px.chunks_mut(rows * w as usize * 4).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (y, row) in chunk.chunks_mut(w as usize * 4).enumerate() {
                    let y = (n * rows + y) as f32 + 0.5;
                    for (x, p) in row.chunks_exact_mut(4).enumerate() {
                        let c = f(x as f32 + 0.5, y);
                        for i in 0..3 {
                            p[i] = (c[i].clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                        }
                    }
                }
            });
        }
    });
    Art { w, h, px }
}

/// The design on the surface at this point of the screen, four samples to a point so edges stay smooth.
fn on_plane(plane: &Plane, art: &Art, x: f32, y: f32, shape: f32, fill: bool, bend: impl Fn(P) -> P) -> (Rgb, f32, P) {
    let mut sum = [0.0f32; 3];
    let mut alpha = 0.0;
    let mut mid = (0.0, 0.0);
    for (dx, dy) in [(-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25), (0.25, 0.25)] {
        let uv = plane.at((x + dx, y + dy));
        mid = (mid.0 + uv.0 / 4.0, mid.1 + uv.1 / 4.0);
        let b = bend(uv);
        let (c, a) = sample(art, b.0, b.1, shape, fill);
        for i in 0..3 {
            sum[i] += c[i] * a;
        }
        alpha += a;
    }
    let c = if alpha > 0.0 { [sum[0] / alpha, sum[1] / alpha, sum[2] / alpha] } else { [0.0; 3] };
    (c, alpha / 4.0, mid)
}

/// A wall or a table top: its own colour, light falling from the upper left, and a little roughness.
fn surface(x: f32, y: f32, base: Rgb, rough: f32) -> Rgb {
    let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
    let d = ((x - w * 0.24) / w).hypot((y - h * 0.08) / h);
    scale(base, 1.16 - 0.34 * d + grain(x, y) * rough)
}

fn poster(art: &Art, x: f32, y: f32) -> Rgb {
    let q: [P; 4] = [(525.0, 150.0), (1085.0, 172.0), (1078.0, 962.0), (522.0, 990.0)];
    let grow = |k: f32| [(q[0].0 - k, q[0].1 - k), (q[1].0 + k, q[1].1 - k), (q[2].0 + k, q[2].1 + k), (q[3].0 - k, q[3].1 + k)];
    let mut c = surface(x, y, [0.74, 0.70, 0.65], 0.09);
    // A skirting board and the floor.
    if y > 1070.0 {
        c = surface(x, y, [0.30, 0.22, 0.17], 0.12);
        let board = ((x + (y - 1070.0) * 1.6) / 120.0).fract();
        c = scale(c, if board < 0.012 { 0.6 } else { 1.0 });
    } else if y > 1040.0 {
        c = surface(x, y, [0.86, 0.84, 0.80], 0.03);
    }
    let frame = grow(30.0);
    let shade: Vec<P> = frame.iter().map(|p| (p.0 + 30.0, p.1 + 42.0)).collect();
    c = scale(c, 1.0 - 0.40 * cover(outside(&shade, (x, y)), 80.0));
    c = scale(c, 1.0 - 0.22 * cover(outside(&frame, (x, y)) - 4.0, 16.0));
    let f = cover(outside(&frame, (x, y)), 1.5);
    if f > 0.0 {
        // A thin black wooden frame, lit on the top and left.
        let d = outside(&frame, (x, y));
        let bevel = if d > -7.0 { if x + y < 1300.0 { 0.22 } else { -0.03 } } else { 0.0 };
        c = mix(c, scale([0.09, 0.08, 0.08], 1.0 + bevel * 3.0 + grain(x * 2.0, y * 0.3) * 0.5), f);
    }
    let mount = cover(outside(&q, (x, y)) - 2.0, 1.5);
    if mount > 0.0 {
        let plane = Plane::new(q);
        let (art_c, a, uv) = on_plane(&plane, art, x, y, 560.0 / 830.0, true, |p| p);
        let paper = mix([0.95, 0.94, 0.92], art_c, a);
        // The paper curves a touch, and the glass catches the window.
        let light = 1.04 - 0.10 * uv.1 + 0.025 * (uv.0 * 3.1).sin() + grain(x, y) * 0.035;
        let glare = (1.0 - ((uv.0 * 0.9 + uv.1 * 0.55 - 0.42) / 0.16).abs()).max(0.0).powi(2) * 0.085;
        let mut p = scale(paper, light);
        p = [p[0] + glare, p[1] + glare, p[2] + glare * 1.08];
        let inner = 1.0 - 0.28 * cover(-outside(&q, (x, y)) - 6.0, 14.0);
        c = mix(c, scale(p, inner), mount);
    }
    c
}

fn tote(art: &Art, x: f32, y: f32) -> Rgb {
    let p = (x, y);
    let wall = surface(x, y, [0.46, 0.52, 0.55], 0.08);
    let mut c = wall;
    // The bag hangs from a peg: handles first, then the body in front.
    let body: [P; 4] = [(450.0, 470.0), (1150.0, 470.0), (1188.0, 1100.0), (412.0, 1100.0)];
    // A handle: the top half of an oval, and a short straight end on each side down to where it's sewn on.
    let strap = |p: P, cx: f32, top: f32| {
        let (dx, dy, rx, ry) = (p.0 - cx, p.1 - 482.0, 150.0, 482.0 - top);
        let d = if dy <= 0.0 {
            let k = (dx / rx).hypot(dy / ry);
            ((k - 1.0) * k / (dx / (rx * rx)).hypot(dy / (ry * ry)).max(1e-6)).abs()
        } else {
            (dx.abs() - rx).abs().max(p.1 - 538.0)
        };
        d - 21.0
    };
    let shade: Vec<P> = body.iter().map(|q| (q.0 + 34.0, q.1 + 30.0)).collect();
    c = scale(c, 1.0 - 0.33 * cover(outside(&shade, p), 90.0));
    c = scale(c, 1.0 - 0.25 * cover(strap((x - 30.0, y - 26.0), 800.0, 190.0), 28.0));
    let weave = |x: f32, y: f32| {
        let t = (noise(x / 2.2, y / 9.0) - 0.5) * 0.10 + (noise(x / 9.0, y / 2.2) - 0.5) * 0.10 + grain(x, y) * 0.07;
        scale([0.87, 0.82, 0.71], 1.0 + t)
    };
    let back = cover(strap((x, y), 800.0, 190.0), 1.5);
    if back > 0.0 {
        let edge = 1.0 - 0.20 * cover(-strap((x, y), 800.0, 190.0) - 9.0, 6.0).mul_add(-1.0, 1.0);
        c = mix(c, scale(weave(x * 1.4, y), 0.88 * edge), back);
    }
    let inside = cover(outside(&body, p), 1.5);
    if inside > 0.0 {
        // Folds: soft upright waves, stronger towards the bottom.
        let low = ((y - 470.0) / 630.0).clamp(0.0, 1.0);
        let fold = |u: f32| (u * 11.0 + (u * 3.7).sin() * 2.0).sin() * 0.030 + (u * 27.0).sin() * 0.008;
        let u = (x - 412.0) / 776.0;
        let light = 1.04 + fold(u) * (0.4 + low) - 0.20 * (u - 0.35).abs() - 0.06 * low;
        let plane = Plane::new([(548.0, 590.0), (1052.0, 590.0), (1062.0, 1010.0), (538.0, 1010.0)]);
        // The print follows the folds a little.
        let (art_c, a, _) = on_plane(&plane, art, x, y, 504.0 / 420.0, false, |uv| (uv.0 + fold(u) * 0.12, uv.1 + fold(u + 0.2) * 0.05));
        let cloth = weave(x, y);
        // Printed ink sits in the weave: the cloth shows through it.
        let ink = [art_c[0] * cloth[0] / 0.87, art_c[1] * cloth[1] / 0.82, art_c[2] * cloth[2] / 0.71];
        let mut bag = mix(cloth, scale(ink, 0.95), a * 0.95);
        bag = scale(bag, light);
        // The hem at the top, and the seams.
        if (498.0..501.0).contains(&y) {
            bag = scale(bag, 0.86);
        }
        if (474.0..476.0).contains(&y) && (x as i32 / 11) % 2 == 0 {
            bag = scale(bag, 0.82);
        }
        bag = scale(bag, 1.0 - 0.16 * cover(-outside(&body, p) - 2.0, 30.0).mul_add(-1.0, 1.0));
        c = mix(c, bag, inside);
    }
    // The front handle, over the body.
    let front = cover(strap((x, y), 800.0, 250.0), 1.5);
    if front > 0.0 {
        let edge = cover(strap((x, y), 800.0, 250.0) + 8.0, 6.0);
        c = mix(c, scale(weave(x, y * 1.3), 0.90 + 0.08 * edge), front);
    }
    if y > 485.0 && y < 540.0 {
        for at in [650.0, 950.0] {
            let patch = cover(round_box(p, (at, 505.0), (22.0, 30.0), 4.0), 1.5);
            c = mix(c, scale(weave(x * 1.3, y), 0.93), patch);
            let stitch = round_box(p, (at, 505.0), (15.0, 23.0), 2.0).abs();
            c = scale(c, 1.0 - 0.18 * cover(stitch - 1.0, 1.0));
        }
    }
    c
}

fn phone(art: &Art, x: f32, y: f32) -> Rgb {
    // Lying on a desk, turned a little.
    let turn: f32 = -0.16;
    let (s, co) = turn.sin_cos();
    let at = |px: f32, py: f32| (800.0 + px * co - py * s, 600.0 + px * s + py * co);
    let local = ((x - 800.0) * co + (y - 600.0) * s, -(x - 800.0) * s + (y - 600.0) * co);
    let mut c = surface(x, y, [0.55, 0.40, 0.28], 0.06);
    let wood = noise((x * 0.2 + y * 0.05) / 14.0, (y - x * 0.25) / 2.4) - 0.5 + (noise(x / 260.0, y / 30.0) - 0.5) * 1.6;
    c = scale(c, 1.0 + wood * 0.13);
    let body = round_box((local.0 - 26.0, local.1 - 34.0), (0.0, 0.0), (250.0, 512.0), 74.0);
    c = scale(c, 1.0 - 0.46 * cover(body, 70.0));
    let body = round_box(local, (0.0, 0.0), (250.0, 512.0), 74.0);
    let b = cover(body, 1.5);
    if b > 0.0 {
        let rim = cover(-body - 7.0, 3.0);
        let metal = scale([0.62, 0.63, 0.66], 1.0 + (local.0 * 0.01 + local.1 * 0.004).sin() * 0.25);
        c = mix(c, mix([0.02, 0.02, 0.025], metal, rim), b);
    }
    let screen = round_box(local, (0.0, 0.0), (232.0, 494.0), 58.0);
    let sc = cover(screen, 1.5);
    if sc > 0.0 {
        let q = [at(-232.0, -494.0), at(232.0, -494.0), at(232.0, 494.0), at(-232.0, 494.0)];
        let plane = Plane::new(q);
        // The whole design, on its own paper colour where the screen is longer than it is.
        let (art_c, a, uv) = on_plane(&plane, art, x, y, 464.0 / 988.0, false, |p| p);
        let paper = if art.px[3] > 200 {
            [art.px[0] as f32 / 255.0, art.px[1] as f32 / 255.0, art.px[2] as f32 / 255.0]
        } else {
            [0.06, 0.06, 0.07]
        };
        let mut p = mix(paper, art_c, a);
        let glare = (1.0 - ((uv.0 * 0.7 + uv.1 * 0.9 - 0.55) / 0.22).abs()).max(0.0) * 0.07;
        p = [p[0] + glare, p[1] + glare, p[2] + glare * 1.1];
        // The camera's little window at the top.
        let island = cover(round_box(local, (0.0, -458.0), (62.0, 17.0), 17.0), 1.5);
        p = mix(p, [0.0, 0.0, 0.0], island);
        c = mix(c, p, sc);
    }
    c
}

fn book(art: &Art, x: f32, y: f32) -> Rgb {
    let p = (x, y);
    let cover_q: [P; 4] = [(640.0, 190.0), (1130.0, 250.0), (1130.0, 960.0), (640.0, 1035.0)];
    let spine_q: [P; 4] = [(540.0, 225.0), (640.0, 190.0), (640.0, 1035.0), (540.0, 985.0)];
    let mut c = surface(x, y, [0.20, 0.23, 0.30], 0.08);
    if y > 900.0 {
        // The table it stands on.
        let k = ((y - 900.0) / 14.0).clamp(0.0, 1.0);
        c = mix(c, surface(x, y, [0.72, 0.68, 0.62], 0.05), k);
    }
    // Its shadow falls to the right across the table.
    let shade: [P; 4] = [(600.0, 990.0), (1140.0, 940.0), (1420.0, 1010.0), (700.0, 1070.0)];
    if y > 905.0 {
        c = scale(c, 1.0 - 0.42 * cover(outside(&shade, p), 90.0));
    }
    c = scale(c, 1.0 - 0.35 * cover(outside(&[spine_q[0], cover_q[1], cover_q[2], spine_q[3]], (x - 24.0, y - 14.0)), 60.0));
    // Pages show along the top.
    let pages: [P; 4] = [(552.0, 216.0), (1036.0, 232.0), (1122.0, 250.0), (640.0, 198.0)];
    let pg = cover(outside(&pages, p), 1.5);
    if pg > 0.0 {
        let lines = if ((y * 0.9 - x * 0.12) as i32).rem_euclid(5) == 0 { 0.82 } else { 0.95 };
        c = mix(c, scale([0.97, 0.94, 0.86], lines), pg);
    }
    let sp = cover(outside(&spine_q, p), 1.5);
    if sp > 0.0 {
        // The spine takes the colour from the left edge of the cover.
        let plane = Plane::new(spine_q);
        let uv = plane.at(p);
        let shape = 490.0 / 800.0;
        let (col, a) = sample(art, 0.015, uv.1.clamp(0.0, 1.0), shape, true);
        let base = mix([0.9, 0.89, 0.86], col, a);
        let round = 0.45 + 0.35 * (uv.0 * 3.14).sin();
        c = mix(c, scale(base, round + grain(x, y) * 0.04), sp);
    }
    let cv = cover(outside(&cover_q, p), 1.5);
    if cv > 0.0 {
        let plane = Plane::new(cover_q);
        let (art_c, a, uv) = on_plane(&plane, art, x, y, 530.0 / 780.0, true, |p| p);
        let base = mix([0.93, 0.92, 0.89], art_c, a);
        // The hinge groove, the light, and the soft sheen of the jacket.
        let groove = 1.0 - 0.22 * (1.0 - ((uv.0 - 0.055) / 0.012).abs()).max(0.0) + 0.10 * (1.0 - ((uv.0 - 0.075) / 0.012).abs()).max(0.0);
        let light = 1.08 - 0.20 * uv.0 - 0.05 * uv.1 + grain(x, y) * 0.035;
        let sheen = (1.0 - ((uv.0 - uv.1 * 0.35 - 0.34) / 0.14).abs()).max(0.0).powi(2) * 0.07;
        let mut col = scale(base, groove * light);
        col = [col[0] + sheen, col[1] + sheen, col[2] + sheen];
        c = mix(c, col, cv);
    }
    c
}

/// One of the scenes with the design on it.
pub fn render(scene: usize, art: &Art) -> Art {
    let art = shrunk(art, 1100);
    let art = &art;
    paint_with(SIZE.0, SIZE.1, move |x, y| {
        let c = match scene {
            0 => poster(art, x, y),
            1 => tote(art, x, y),
            2 => phone(art, x, y),
            _ => book(art, x, y),
        };
        // Darker towards the corners, as a camera sees it.
        let d = ((x / SIZE.0 as f32 - 0.5).powi(2) + (y / SIZE.1 as f32 - 0.5).powi(2)).sqrt();
        scale(c, 1.0 - 0.28 * (d - 0.25).max(0.0))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn checks() -> Art {
        paint_with(400, 560, |x, y| {
            let on = ((x / 80.0) as i32 + (y / 80.0) as i32) % 2 == 0;
            if on { [0.9, 0.2, 0.1] } else { [0.1, 0.2, 0.8] }
        })
    }
    #[test]
    fn corners_land_on_corners() {
        let q = [(10.0, 20.0), (210.0, 40.0), (190.0, 300.0), (0.0, 260.0)];
        let p = Plane::new(q);
        for (at, want) in q.iter().zip([(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]) {
            let got = p.at(*at);
            assert!((got.0 - want.0).abs() < 1e-3 && (got.1 - want.1).abs() < 1e-3, "{got:?} {want:?}");
        }
    }
    #[test]
    fn every_scene_shows_the_design() {
        let (art, white) = (checks(), paint_with(400, 560, |_, _| [1.0; 3]));
        for s in 0..SCENES.len() {
            let (a, b) = (render(s, &art), render(s, &white));
            assert_eq!((a.w, a.h), SIZE);
            let differ = a.px.chunks_exact(4).zip(b.px.chunks_exact(4)).filter(|(x, y)| x != y).count();
            assert!(differ > 40_000, "scene {s}: {differ}");
        }
        if let Some(dir) = std::env::var_os("MOCK_OUT") {
            for s in 0..SCENES.len() {
                let a = render(s, &art);
                let bgra = a.px.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], 255]).collect();
                let png = crate::pics::png(&crate::pics::Px { px: bgra, w: a.w, h: a.h }).unwrap();
                std::fs::write(std::path::Path::new(&dir).join(format!("mock{s}.png")), png).unwrap();
            }
        }
    }
}
