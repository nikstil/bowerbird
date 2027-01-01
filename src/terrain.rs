//! Map studio's natural look: the drawing becomes a planet seen from above. The top and bottom of the sheet are the poles and the
//! middle is the equator, so ice, forests and deserts land where the winds and the mountains would put them. A walled region is
//! instead one temperate stretch of a far larger world, shut in by ice to the north and south and by storms to the east and west.
use crate::cartography::{Kind, Line, SHEET, path, roughen};
use crate::pics::Px;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use tiny_skia::{LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, StrokeDash, Transform};

type Rgb = [f32; 3];

/// Works through a picture row by row, on all the processor's cores.
fn rows<T: Send>(out: &mut [T], row: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    let per = (out.len() / row).div_ceil(n).max(1);
    std::thread::scope(|s| {
        for (k, band) in out.chunks_mut(per * row).enumerate() {
            let f = &f;
            s.spawn(move || band.chunks_mut(row).enumerate().for_each(|(j, line)| f(k * per + j, line)));
        }
    });
}
fn hash(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8da6_b343) ^ (y as u32).wrapping_mul(0xd816_3841) ^ seed.wrapping_mul(0xcb1a_b31f);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1_e995);
    h ^= h >> 15;
    (h & 0xffff) as f32 / 65535.0
}
fn noise(x: f32, y: f32, seed: u32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (ix, iy) = (ix as i32, iy as i32);
    let top = hash(ix, iy, seed) + (hash(ix + 1, iy, seed) - hash(ix, iy, seed)) * ux;
    let low = hash(ix, iy + 1, seed) + (hash(ix + 1, iy + 1, seed) - hash(ix, iy + 1, seed)) * ux;
    top + (low - top) * uy
}
/// Noise in layers, about -1 to 1.
fn fbm(x: f32, y: f32, layers: u32, seed: u32) -> f32 {
    let (mut sum, mut total, mut size, mut fine) = (0.0, 0.0, 1.0, 1.0);
    for k in 0..layers {
        sum += (noise(x * fine, y * fine, seed + k * 101) * 2.0 - 1.0) * size;
        total += size;
        size *= 0.55;
        fine *= 2.03;
    }
    sum / total
}
fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}
/// Reads between the stops of a list.
fn along<T: Copy>(stops: &[(f32, T)], x: f32, blend: impl Fn(T, T, f32) -> T) -> T {
    let i = stops.iter().position(|s| s.0 > x).unwrap_or(stops.len());
    if i == 0 {
        return stops[0].1;
    }
    if i == stops.len() {
        return stops[i - 1].1;
    }
    let (a, b) = (stops[i - 1], stops[i]);
    blend(a.1, b.1, (x - a.0) / (b.0 - a.0))
}
/// How far each point is from the nearest marked one, in points.
fn distances(marked: &[bool], w: usize, h: usize) -> Vec<f32> {
    let mut d: Vec<f32> = marked.iter().map(|&m| if m { 0.0 } else { 1e6 }).collect();
    const D: f32 = std::f32::consts::SQRT_2;
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + 1.0);
            }
            if y > 0 {
                v = v.min(d[i - w] + 1.0);
                if x > 0 {
                    v = v.min(d[i - w - 1] + D);
                }
                if x + 1 < w {
                    v = v.min(d[i - w + 1] + D);
                }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w {
                v = v.min(d[i + 1] + 1.0);
            }
            if y + 1 < h {
                v = v.min(d[i + w] + 1.0);
                if x + 1 < w {
                    v = v.min(d[i + w + 1] + D);
                }
                if x > 0 {
                    v = v.min(d[i + w - 1] + D);
                }
            }
            d[i] = v;
        }
    }
    d
}
/// The colour of the ground: how cold it is (latitude, and height) against how wet.
fn ground(cold: f32, wet: f32) -> Rgb {
    const ROWS: [(f32, [Rgb; 3]); 7] = [
        (0.0, [[190.0, 160.0, 106.0], [126.0, 132.0, 70.0], [30.0, 74.0, 38.0]]),
        (22.0, [[212.0, 176.0, 122.0], [144.0, 134.0, 80.0], [44.0, 86.0, 44.0]]),
        (33.0, [[204.0, 176.0, 126.0], [132.0, 130.0, 80.0], [52.0, 90.0, 50.0]]),
        (46.0, [[166.0, 148.0, 106.0], [106.0, 120.0, 72.0], [46.0, 82.0, 46.0]]),
        (60.0, [[132.0, 124.0, 94.0], [72.0, 94.0, 64.0], [34.0, 64.0, 50.0]]),
        (70.0, [[136.0, 130.0, 110.0], [114.0, 112.0, 90.0], [88.0, 100.0, 82.0]]),
        (80.0, [[214.0, 218.0, 214.0], [222.0, 228.0, 228.0], [232.0, 238.0, 242.0]]),
    ];
    let across = |c: [Rgb; 3]| {
        if wet < 0.45 { mix(c[0], c[1], smooth(0.2, 0.45, wet)) } else { mix(c[1], c[2], smooth(0.45, 0.72, wet)) }
    };
    along(&ROWS.map(|(at, c)| (at, across(c))), cold, mix)
}

/// The storms that wall a region in, at a point of the sheet: how thick the cloud is, and how near the edge the point lies.
fn storm(sx: f32, sy: f32) -> (f32, f32) {
    let west = sx < SHEET.0 / 2.0;
    let from_side = if west { sx } else { SHEET.0 - sx };
    let near = smooth(215.0, 25.0, from_side + fbm(sx / 130.0, sy / 130.0, 4, 61) * 60.0);
    if near <= 0.0 {
        return (0.0, 0.0);
    }
    let (bx, by) = (sx + fbm(sx / 40.0, sy / 40.0, 4, 64) * 11.0, sy + fbm(sx / 40.0, sy / 40.0, 4, 65) * 11.0);
    let puffs = fbm(bx / 8.0, by / 8.0, 4, 66);
    // The bank of cloud along the edge, heavier and lighter by turns.
    let bank = near * (0.30 + 0.75 * fbm(bx / 52.0, by / 88.0, 5, 62) + 0.28 * puffs);
    let mut clear = 1.0 - bank.clamp(0.0, 0.92);
    // Great cyclones down each side: a dense heart round a small eye, and long bands that fray as they wind out.
    let eyes: [(f32, f32, f32, f32); 2] = if west {
        [(58.0, 236.0, 134.0, 1.0), (36.0, 668.0, 168.0, 1.0)]
    } else {
        [(50.0, 156.0, 116.0, -1.0), (66.0, 566.0, 180.0, -1.0)]
    };
    let mut eye = 1.0;
    for (k, &(ex, ey, size, way)) in eyes.iter().enumerate() {
        let (dx, dy) = (bx - if west { ex } else { SHEET.0 - ex }, by - ey);
        let r = dx.hypot(dy);
        if r < size * 1.7 {
            let out = ((r + 9.0) / size).ln();
            let turn = dy.atan2(dx) * way - out * 3.4;
            // Read round a circle, and slowly outward, so that the streaks follow the spiral and never break.
            let wisp = fbm(turn.cos() * 5.0 + out * 0.8, turn.sin() * 5.0 - out * 0.8, 5, 67 + k as u32);
            let band = (0.5 + 0.5 * (turn * 2.0 + fbm(dx / 34.0, dy / 34.0, 4, 68) * 2.2).sin()).powi(2);
            let body = (-(r / (size * 0.82)).powi(2)).exp();
            let heart = (-(r / (size * 0.28)).powi(2)).exp();
            let here = heart * (1.05 + 0.2 * wisp + 0.15 * puffs) + body * (band * 0.72 + wisp * 0.62 + puffs * 0.2) * (1.0 - heart);
            clear *= 1.0 - here.clamp(0.0, 1.0);
            eye *= 0.16 + 0.84 * smooth(2.5, 10.0, r + puffs * 3.0);
        }
    }
    ((1.0 - clear) * eye, near)
}
/// What a great war left of the ground, at a point: `from` is the way to the point from where the great blast was.
fn glass(sx: f32, sy: f32, from: (f32, f32)) -> Rgb {
    let south = smooth(400.0, 500.0, sy);
    let mut g = mix([112.0, 108.0, 102.0], [138.0, 94.0, 68.0], south);
    let patch = fbm(sx / 24.0, sy / 24.0, 5, 71);
    let grain = fbm(sx / 3.6, sy / 3.6, 3, 72);
    let k = 1.0 + patch * 0.55 + grain * 0.18;
    g = [g[0] * k, g[1] * k, g[2] * k];
    let (r, a) = (from.0.hypot(from.1), from.1.atan2(from.0));
    // Scorch thrown outward, faint and uneven.
    let ray = fbm(a.cos() * 5.0 + r / 31.0, a.sin() * 5.0 - r / 27.0, 5, 73);
    g = mix(g, if ray > 0.0 { [176.0, 160.0, 146.0] } else { [52.0, 42.0, 38.0] }, (ray.abs() * 1.1).min(0.34) * smooth(8.0, 26.0, r));
    // Cracked like a kiln floor.
    let (bx, by) = (sx + fbm(sx / 12.0, sy / 12.0, 3, 80) * 9.0, sy + fbm(sx / 12.0, sy / 12.0, 3, 81) * 9.0);
    let crack = (1.0 - fbm(bx / 15.0, by / 15.0, 4, 82).abs() * 8.0).clamp(0.0, 1.0);
    g = mix(g, [38.0, 32.0, 32.0], crack * 0.45);
    // Pools of dark glass, catching the sky.
    let sheet = smooth(0.1, 0.36, fbm(bx / 19.0, by / 15.0, 5, 74));
    g = mix(g, mix([46.0, 58.0, 64.0], [110.0, 150.0, 154.0], smooth(0.0, 0.5, fbm(sx / 6.0, sy / 9.0, 3, 75))), sheet * 0.62);
    // Craters of every size, one over another, soft with age; the great one where the blast was.
    let lit = |dx: f32, dy: f32| ((dx + dy) / (dx.hypot(dy).max(1.0) * 1.42)).clamp(-1.0, 1.0);
    let crater = |g: Rgb, dx: f32, dy: f32, wide: f32, how: f32| {
        let bent = dx.hypot(dy) / wide * (1.0 + 0.3 * fbm(sx / 7.0, sy / 7.0, 3, 76));
        if bent >= 1.6 {
            return g;
        }
        let l = lit(dx, dy);
        let g = mix(g, [34.0, 34.0, 38.0], smooth(1.0, 0.45, bent) * (0.55 - 0.3 * l) * how);
        let rim = (-((bent - 1.05) / 0.2).powi(2)).exp();
        mix(g, if l < 0.0 { [212.0, 196.0, 178.0] } else { [44.0, 32.0, 28.0] }, rim * 0.55 * how)
    };
    const CELL: f32 = 33.0;
    let (cx, cy) = ((sx / CELL).floor() as i32, (sy / CELL).floor() as i32);
    for j in -1..=1 {
        for i in -1..=1 {
            let (ix, iy) = (cx + i, cy + j);
            if hash(ix, iy, 83) > 0.55 {
                continue;
            }
            let at = ((ix as f32 + hash(ix, iy, 84)) * CELL, (iy as f32 + hash(ix, iy, 85)) * CELL);
            g = crater(g, sx - at.0, sy - at.1, 4.0 + 14.0 * hash(ix, iy, 86).powi(2), 0.8);
        }
    }
    crater(g, from.0, from.1, 25.0, 1.0)
}

/// The drawing as a picture, `scale` times the sheet's size.
pub fn paint(lines: &[Line], scale: f32, walled: bool) -> Option<Px> {
    Some(make(lines, scale, walled, false)?.0)
}
/// The same land to move through: its colours as they are without any light or clouds, and for every point four numbers of 16 bits: how high
/// it is, how much water, how much cloud stands over it, and how much wood.
pub fn raise(lines: &[Line], scale: f32, walled: bool) -> Option<(Px, Vec<u64>)> {
    make(lines, scale, walled, true)
}
pub fn four(v: [f32; 4]) -> u64 {
    v.iter().enumerate().fold(0, |all, (i, v)| all | ((v.clamp(0.0, 1.0) * 65535.0) as u64) << (i * 16))
}
fn make(lines: &[Line], scale: f32, walled: bool, flat: bool) -> Option<(Px, Vec<u64>)> {
    let (w, h) = ((SHEET.0 * scale) as usize, (SHEET.1 * scale) as usize);
    let at = Transform::from_scale(scale, scale);
    let mut white = Paint { anti_alias: true, ..Default::default() };
    white.set_color_rgba8(255, 255, 255, 255);
    let mut land = Pixmap::new(w as u32, h as u32)?;
    for l in lines.iter().filter(|l| l.kind == Kind::Land && l.points.len() > 2) {
        if let Some(p) = path(&roughen(&l.points, 9.0, 3, true), true) {
            land.fill_path(&p, &white, tiny_skia::FillRule::Winding, at, None);
        }
    }
    let mut ridges = Pixmap::new(w as u32, h as u32)?;
    let thin = Stroke { width: 2.0, ..Default::default() };
    for l in lines.iter().filter(|l| l.kind == Kind::Mountains) {
        if let Some(p) = path(&roughen(&l.points, 16.0, 3, false), false) {
            ridges.stroke_path(&p, &white, &thin, at, None);
        }
    }
    let mut wastes = Pixmap::new(w as u32, h as u32)?;
    for l in lines.iter().filter(|l| l.kind == Kind::Waste && l.points.len() > 2) {
        if let Some(p) = path(&roughen(&l.points, 14.0, 3, true), true) {
            wastes.fill_path(&p, &white, tiny_skia::FillRule::Winding, at, None);
        }
    }
    let blasts: Vec<(f32, f32)> = lines
        .iter()
        .filter(|l| l.kind == Kind::Waste && l.points.len() > 2)
        .map(|l| {
            let sum = l.points.iter().fold((0.0, 0.0), |a, p| (a.0 + p.0, a.1 + p.1));
            (sum.0 / l.points.len() as f32, sum.1 / l.points.len() as f32)
        })
        .collect();
    let ridge: Vec<bool> = ridges.data().chunks_exact(4).map(|p| p[3] > 60).collect();
    let to_ridge = distances(&ridge, w, h);
    // A value between the points of a picture.
    let sample = |v: &dyn Fn(usize) -> f32, x: f32, y: f32| {
        let (x, y) = (x.clamp(0.0, w as f32 - 1.001), y.clamp(0.0, h as f32 - 1.001));
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let i = iy * w + ix;
        (v(i) * (1.0 - fx) + v(i + 1) * fx) * (1.0 - fy) + (v(i + w) * (1.0 - fx) + v(i + w + 1) * fx) * fy
    };

    // How much of each point is land, its coasts pushed about so they're never smooth.
    let alpha = land.data();
    let mut cover = vec![0.0f32; w * h];
    rows(&mut cover, w, |y, line| {
        for (x, c) in line.iter_mut().enumerate() {
            let (sx, sy) = (x as f32 / scale, y as f32 / scale);
            let wx = fbm(sx / 34.0, sy / 34.0, 5, 1) * 17.0 + fbm(sx / 9.0, sy / 9.0, 3, 41) * 4.0;
            let wy = fbm(sx / 34.0, sy / 34.0, 5, 2) * 17.0 + fbm(sx / 9.0, sy / 9.0, 3, 42) * 4.0;
            *c = sample(&|i| alpha[i * 4 + 3] as f32 / 255.0, (sx + wx) * scale, (sy + wy) * scale);
        }
    });
    let is_land: Vec<bool> = cover.iter().map(|&c| c > 0.5).collect();
    let inland = distances(&is_land.iter().map(|l| !l).collect::<Vec<_>>(), w, h);
    let offshore = distances(&is_land, w, h);

    // The height of the ground.
    let mut height = vec![0.0f32; w * h];
    rows(&mut height, w, |y, line| {
        for (x, e) in line.iter_mut().enumerate() {
            let i = y * w + x;
            if cover[i] <= 0.0 {
                continue;
            }
            let (sx, sy) = (x as f32 / scale, y as f32 / scale);
            let d_in = inland[i] / scale;
            let bent = (sx + fbm(sx / 26.0, sy / 26.0, 4, 5) * 13.0, sy + fbm(sx / 26.0, sy / 26.0, 4, 6) * 13.0);
            let md = sample(&|i| to_ridge[i], bent.0 * scale, bent.1 * scale) / scale;
            let wide = (19.0 + 13.0 * fbm(sx / 55.0, sy / 55.0, 3, 7)).max(9.0);
            let fold = |size: f32, seed: u32| (1.0 - fbm(sx / size, sy / size, 4, seed).abs() * 2.4).clamp(0.0, 1.0).powi(2);
            let crag = fold(34.0, 9) * 0.6 + fold(13.0, 8) * 0.4;
            let core = (-(md / wide).powi(2)).exp();
            let foot = (-(md / 62.0).powi(2)).exp();
            let hills = (1.0 - fbm(sx / 33.0, sy / 33.0, 5, 10).abs() * 2.4).clamp(0.0, 1.0);
            let high = 0.05
                + 0.07 * smooth(0.0, 110.0, d_in)
                + 0.05 * fbm(sx / 55.0, sy / 55.0, 4, 11)
                + 0.045 * hills * hills
                + core * (0.24 + 0.56 * crag)
                + foot * (0.07 + 0.13 * crag);
            *e = high * smooth(0.0, 11.0, d_in);
        }
    });

    let lee = |px: f32, py: f32| {
        let d = sample(&|i| to_ridge[i], px * scale, py * scale) / scale;
        (-(d / 24.0).powi(2)).exp()
    };
    let mut px = vec![0u8; w * h * 4];
    let fours: Vec<AtomicU64> = if flat { (0..w * h).map(|_| AtomicU64::new(0)).collect() } else { vec![] };
    rows(&mut px, w * 4, |y, line| {
        for x in 0..w {
            let i = y * w + x;
            let (sx, sy) = (x as f32 / scale, y as f32 / scale);
            // A walled region is a continent's worth of latitude, taiga in the north and dry in the south.
            let lat = if walled { 62.0 - 30.0 * sy / SHEET.1 } else { 90.0 * (1.0 - sy / (SHEET.1 / 2.0)) };
            let ragged = 11.0 * fbm(sx / 95.0, sy / 70.0, 4, 31) + 5.0 * fbm(sx / 19.0, sy / 19.0, 4, 32);
            let icy = lat.abs() + ragged;
            // How far in from the northern or southern ice wall, and whether the point is frozen: at sea, and on land.
            let from_wall = sy.min(SHEET.1 - sy) + ragged * 1.7;
            let frozen = if walled { smooth(56.0, 50.0, from_wall) } else { smooth(77.0, 79.0, icy) };
            let white_land = if walled { smooth(64.0, 52.0, from_wall) } else { smooth(66.0, 70.0, icy) };
            let (cloud, near) = if walled { storm(sx, sy) } else { (0.0, 0.0) };
            let c = cover[i];
            let mut wood = 0.0;
            // The sea: shallow round the coasts, deep and faintly ridged further out.
            let sea = (c < 1.0).then(|| {
                let shelf = (1.0 - 1.9 * fbm(sx / 105.0, sy / 105.0, 4, 25)).clamp(0.4, 2.2);
                let d = (offshore[i] / scale * shelf + 7.0 * fbm(sx / 26.0, sy / 26.0, 4, 23)).max(0.0);
                const DEPTHS: [(f32, Rgb); 6] = [
                    (0.0, [72.0, 142.0, 156.0]),
                    (6.0, [42.0, 108.0, 136.0]),
                    (13.0, [24.0, 76.0, 112.0]),
                    (28.0, [15.0, 53.0, 90.0]),
                    (80.0, [11.0, 41.0, 74.0]),
                    (200.0, [9.0, 32.0, 61.0]),
                ];
                let mut s = along(&DEPTHS, d, mix);
                let floor = fbm(sx / 130.0, sy / 90.0, 5, 29);
                let rise = (1.0 - fbm(sx / 95.0, sy / 60.0, 5, 27).abs() * 3.0).clamp(0.0, 1.0);
                let lift = (floor * 7.0 + rise * rise * 7.0) * smooth(10.0, 50.0, d);
                s = [s[0] + lift * 0.5, s[1] + lift, s[2] + lift * 1.3];
                let pack = [214.0, 226.0, 236.0];
                let mut ice = mix(pack, [240.0, 245.0, 249.0], 0.5 + fbm(sx / 15.0, sy / 15.0, 4, 33));
                if walled {
                    // The wall: a plateau split into great plates, then its blue face, then its shadow on the water.
                    let (bx, by) = (sx + fbm(sx / 19.0, sy / 19.0, 4, 36) * 16.0, sy + fbm(sx / 19.0, sy / 19.0, 4, 37) * 16.0);
                    let crack = (1.0 - fbm(bx / 31.0, by / 23.0, 4, 34).abs() * 9.0).clamp(0.0, 1.0);
                    let heave = fbm(bx / 44.0, by / 30.0, 5, 38);
                    ice = mix(
                        [236.0, 242.0, 247.0],
                        if heave > 0.0 { [255.0, 255.0, 255.0] } else { [184.0, 207.0, 226.0] },
                        (heave.abs() * 2.2).min(1.0),
                    );
                    ice = mix(ice, [112.0, 160.0, 196.0], crack * 0.6);
                    let face = smooth(40.0, 49.0, from_wall);
                    let rib = fbm(sx / 5.0, sy / 34.0, 4, 39);
                    ice = mix(ice, mix([86.0, 146.0, 188.0], [176.0, 216.0, 236.0], smooth(-0.3, 0.45, rib)), face * 0.85);
                    let shadow = smooth(76.0, 53.0, from_wall);
                    s = mix(s, [3.0, 14.0, 30.0], shadow * 0.65);
                }
                mix(s, ice, frozen)
            });
            let ground_here = (c > 0.0).then(|| {
                let e = height[i];
                let d_in = inland[i] / scale;
                let bent_lat = (lat + 17.0 * fbm(sx / 210.0, sy / 170.0, 4, 13) + 8.0 * fbm(sx / 52.0, sy / 52.0, 5, 14)).abs();
                const RAIN: [(f32, f32); 9] = [
                    (0.0, 0.96),
                    (10.0, 0.80),
                    (17.0, 0.40),
                    (24.0, 0.18),
                    (32.0, 0.34),
                    (42.0, 0.58),
                    (55.0, 0.70),
                    (68.0, 0.54),
                    (90.0, 0.40),
                ];
                let mut wet = along(&RAIN, bent_lat, |a, b, t| a + (b - a) * t);
                wet += 0.20 * (-d_in / 50.0).exp() - 0.24 * smooth(60.0, 210.0, d_in);
                // The winds blow from the east near the equator and the poles, from the west between: behind mountains it's dry. The
                // two are blended where they meet, so no line shows.
                let west = smooth(24.0, 36.0, bent_lat) - smooth(60.0, 70.0, bent_lat);
                let north = smooth(-9.0, 9.0, lat);
                let across = |a: f32, b: f32, t: f32| a + (b - a) * t;
                let (mut shadow, mut lift, mut monsoon) = (0.0f32, 0.0f32, 0.0f32);
                for k in 1..=10 {
                    let (step, fade) = (k as f32 * 15.0, 1.0 - k as f32 / 12.0);
                    let (from_east, from_west) = (lee(sx + step, sy), lee(sx - step, sy));
                    let (above, below) = (lee(sx, sy - step), lee(sx, sy + step));
                    shadow = shadow.max(across(from_east, from_west, west) * fade).max(across(above, below, north) * fade * 1.15);
                    monsoon = monsoon.max(across(below, above, north) * fade);
                    if k <= 3 {
                        lift = lift.max(across(from_west, from_east, west) * fade);
                    }
                }
                wet += 0.14 * lift + 0.34 * monsoon - 0.62 * shadow;
                wet = (wet + 0.36 * fbm(sx / 140.0, sy / 140.0, 5, 16) + 0.30 * fbm(sx / 38.0, sy / 38.0, 6, 17)).clamp(0.0, 1.0);
                let cold = bent_lat + e * 36.0 - 2.0 + 3.0 * fbm(sx / 22.0, sy / 22.0, 4, 19);
                let mut g = ground(cold, wet);
                let grain = fbm(sx / 3.4, sy / 3.4, 3, 21);
                let blot = fbm(sx / 17.0, sy / 17.0, 4, 22);
                let rough = 0.09 + 0.13 * smooth(0.5, 0.75, wet) * smooth(70.0, 60.0, cold);
                let k = 1.0 + grain * rough + blot * 0.11;
                g = [g[0] * k, g[1] * k, g[2] * k];
                let dry = smooth(0.42, 0.2, wet) * smooth(62.0, 45.0, cold);
                let tint = fbm(sx / 34.0, sy / 26.0, 5, 24) * 2.2;
                g = mix(g, if tint > 0.0 { [224.0, 198.0, 152.0] } else { [160.0, 108.0, 74.0] }, dry * tint.abs().min(1.0) * 0.6);
                let rock = if wet < 0.35 { [142.0, 112.0, 84.0] } else { [112.0, 102.0, 88.0] };
                g = mix(g, rock, smooth(0.32, 0.62, e) * 0.85);
                let line_of_snow = 0.97 - cold * 0.0060;
                g = mix(g, [236.0, 240.0, 245.0], smooth(line_of_snow, line_of_snow + 0.09, e + 0.07 * grain + 0.06 * blot));
                // Lit from the north west.
                let step = (2.0 * scale).max(1.0) as usize;
                let (l, r) = (x.saturating_sub(step), (x + step).min(w - 1));
                let (u, d) = (y.saturating_sub(step), (y + step).min(h - 1));
                let gx = (height[y * w + r] - height[y * w + l]) / ((r - l).max(1) as f32 / scale);
                let gy = (height[d * w + x] - height[u * w + x]) / ((d - u).max(1) as f32 / scale);
                let n = [-gx * 30.0, -gy * 30.0, 1.0f32];
                let long = (n[0] * n[0] + n[1] * n[1] + 1.0).sqrt();
                const SUN: Rgb = [-0.55, -0.62, 0.56];
                let lit = (n[0] * SUN[0] + n[1] * SUN[1] + n[2] * SUN[2]) / long;
                let shade = if flat { 1.0 } else { (1.0 + (lit - SUN[2]) * 0.85).clamp(0.55, 1.4) };
                let snowed = smooth(line_of_snow - 0.05, line_of_snow + 0.05, e);
                wood = smooth(0.44, 0.70, wet + blot * 0.3) * smooth(71.0, 60.0, cold) * (1.0 - smooth(0.34, 0.5, e)) * (1.0 - snowed);
                g = [g[0] * shade, g[1] * shade, g[2] * shade];
                let ice = mix([222.0, 232.0, 241.0], [246.0, 249.0, 251.0], 0.5 + fbm(sx / 24.0, sy / 24.0, 5, 35) * 1.4);
                let scar = wastes.data()[i * 4 + 3] as f32 / 255.0;
                if scar > 0.0 || walled {
                    let (wx, wy) = (fbm(sx / 30.0, sy / 30.0, 5, 77) * 20.0, fbm(sx / 30.0, sy / 30.0, 5, 78) * 20.0);
                    let broken = sample(&|i| wastes.data()[i * 4 + 3] as f32 / 255.0, (sx + wx) * scale, (sy + wy) * scale);
                    if broken > 0.0 {
                        let from = blasts.iter().map(|b| (sx - b.0, sy - b.1)).min_by(|a, b| a.0.hypot(a.1).total_cmp(&b.0.hypot(b.1)));
                        let burnt = glass(sx, sy, from.unwrap_or((999.0, 999.0)));
                        let lit = [burnt[0] * shade, burnt[1] * shade, burnt[2] * shade];
                        // Scorched at the edge, glass within.
                        let ragged = broken + 0.55 * fbm(sx / 15.0, sy / 15.0, 5, 79);
                        g = mix(g, [74.0, 62.0, 50.0], smooth(0.0, 0.6, ragged) * 0.7);
                        g = mix(g, lit, smooth(0.25, 1.1, ragged) * 0.93);
                    }
                }
                mix(g, ice, white_land)
            });
            let mut col = match (ground_here, sea) {
                (Some(g), Some(s)) => mix(s, g, c),
                (Some(g), None) => g,
                (None, Some(s)) => s,
                (None, None) => [0.0; 3],
            };
            if flat {
                // The ice walls stand up from the sea, with a steep face.
                let plates = 0.025 * fbm(sx / 21.0, sy / 21.0, 4, 38);
                let wall = if walled { (0.34 + plates) * smooth(52.0, 45.0, from_wall) } else { 0.004 * frozen };
                let e = if c > 0.0 { height[i] * c } else { 0.0 };
                let scar = if wastes.data()[i * 4 + 3] > 0 { 0.0 } else { 1.0 };
                let water = (1.0 - c) * (1.0 - frozen);
                fours[i].store(four([e.max(wall), water, cloud, wood * c * (1.0 - white_land) * scar]), Relaxed);
            } else if near > 0.0 {
                // Heavy water under the storm, then the cloud over everything, ice and all.
                col = mix(col, [22.0, 32.0, 48.0], near * 0.55);
                col = mix(col, [8.0, 14.0, 26.0], smooth(0.2, 0.9, storm(sx - 11.0, sy - 13.0).0) * 0.45);
                let relief = (cloud - storm(sx - 3.0, sy - 4.0).0).clamp(-0.3, 0.3);
                let thick = mix([112.0, 128.0, 152.0], [229.0, 234.0, 241.0], smooth(0.25, 1.0, cloud));
                let thick = [thick[0] + relief * 62.0, thick[1] + relief * 62.0, thick[2] + relief * 58.0];
                col = mix(col, thick, smooth(0.02, 1.0, cloud) * 0.95);
            }
            let speck = (hash(x as i32, y as i32, 7) - 0.5) * 3.0;
            let out = &mut line[x * 4..x * 4 + 4];
            for k in 0..3 {
                // Blue comes first.
                out[2 - k] = (col[k] + speck).clamp(0.0, 255.0) as u8;
            }
            out[3] = 255;
        }
    });

    // Rivers run only over land, and get wider on their way down.
    let mut over = Pixmap::new(w as u32, h as u32)?;
    let round = |width: f32| Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Default::default() };
    let mut water = Paint { anti_alias: true, ..Default::default() };
    water.set_color_rgba8(62, 128, 166, 255);
    for l in lines.iter().filter(|l| l.kind == Kind::River && l.points.len() > 1) {
        let p = roughen(&l.points, 9.0, 4, false);
        for i in 0..p.len() - 1 {
            let k = i as f32 / p.len() as f32;
            let mut b = PathBuilder::new();
            b.move_to(p[i].0, p[i].1);
            b.line_to(p[i + 1].0, p[i + 1].1);
            if let Some(q) = b.finish() {
                over.stroke_path(&q, &water, &round(0.9 + 3.0 * k), at, None);
            }
        }
    }
    let put = |px: &mut [u8], over: &Pixmap, on_land: bool| {
        for (i, o) in over.data().chunks_exact(4).enumerate() {
            let a = o[3] as f32 / 255.0 * if on_land { smooth(0.3, 0.8, cover[i]) } else { 1.0 };
            if a > 0.0 {
                for k in 0..3 {
                    let ink = o[k] as f32 * 255.0 / o[3] as f32;
                    px[i * 4 + 2 - k] = (px[i * 4 + 2 - k] as f32 * (1.0 - a) + ink * a) as u8;
                }
            }
        }
    };
    put(&mut px, &over, true);
    let mut fours: Vec<u64> = fours.into_iter().map(|f| f.into_inner()).collect();
    if flat {
        // Rivers run in a valley of their own. How far each point is from one says how deep.
        let mut bed = Pixmap::new(w as u32, h as u32)?;
        for l in lines.iter().filter(|l| l.kind == Kind::River && l.points.len() > 1) {
            if let Some(q) = path(&roughen(&l.points, 9.0, 4, false), false) {
                bed.stroke_path(&q, &white, &round(1.0), at, None);
            }
        }
        let near = distances(&bed.data().chunks_exact(4).map(|p| p[3] > 90).collect::<Vec<_>>(), w, h);
        rows(&mut fours, w, |y, line| {
            for (x, f) in line.iter_mut().enumerate() {
                let i = y * w + x;
                let n = |k: u32| (*f >> (k * 16) & 0xffff) as f32 / 65535.0;
                let far = near[i] / scale;
                if far > 16.0 || cover[i] < 0.3 {
                    continue;
                }
                let valley = 1.0 - smooth(0.0, 15.0, far);
                let water = over.data()[i * 4 + 3] as f32 / 255.0;
                *f = four([n(0) * (1.0 - 0.62 * valley * valley), n(1).max(smooth(0.3, 0.9, water) * 0.34), n(2), n(3) * (1.0 - water)]);
            }
        });
    }
    over.fill(tiny_skia::Color::TRANSPARENT);
    let mut red = Paint { anti_alias: true, ..Default::default() };
    red.set_color_rgba8(150, 58, 44, 235);
    for l in lines.iter().filter(|l| l.kind == Kind::Border && !flat) {
        if let Some(q) = path(&l.points, false) {
            let dashed = Stroke { dash: StrokeDash::new(vec![14.0, 9.0], 0.0), ..round(2.6) };
            over.stroke_path(&q, &red, &dashed, at, None);
        }
    }
    put(&mut px, &over, false);
    Some((Px { px, w: w as u32, h: h as u32 }, fours))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puts_ice_at_the_poles_green_at_the_equator_and_sand_in_the_dry_belt() {
        let land = Line { kind: Kind::Land, points: vec![(200.0, 30.0), (1400.0, 30.0), (1400.0, 600.0), (200.0, 600.0)] };
        let p = paint(&[land], 0.5, false).unwrap();
        // The average colour of a patch of the sheet: red, green, blue.
        let patch = |x: u32, y: u32| {
            let mut sum = [0u32; 3];
            for dy in 0..12 {
                for dx in 0..40 {
                    let i = (((y + dy) * p.w + x + dx) * 4) as usize;
                    for k in 0..3 {
                        sum[k] += p.px[i + 2 - k] as u32;
                    }
                }
            }
            sum.map(|s| s / 480)
        };
        let (ice, green, sand, sea) = (patch(380, 18), patch(380, 225), patch(380, 160), patch(20, 225));
        assert!(ice.iter().all(|c| *c > 190), "{ice:?}");
        assert!(green[1] > green[0] && green[1] > green[2], "{green:?}");
        assert!(sand[0] > green[0] + 30, "{sand:?} {green:?}");
        assert!(sea[2] > sea[0] + 25, "{sea:?}");
    }
    #[test]
    fn walls_a_region_in_with_ice_and_storms_and_burns_its_scars() {
        let land = Line { kind: Kind::Land, points: vec![(300.0, 150.0), (1300.0, 150.0), (1300.0, 750.0), (300.0, 750.0)] };
        let burnt = Line { kind: Kind::Waste, points: vec![(600.0, 540.0), (900.0, 540.0), (900.0, 700.0), (600.0, 700.0)] };
        let p = paint(&[land, burnt], 0.5, true).unwrap();
        let patch = |x: u32, y: u32| {
            let mut sum = [0u32; 3];
            for dy in 0..10 {
                for dx in 0..30 {
                    let i = (((y + dy) * p.w + x + dx) * 4) as usize;
                    for k in 0..3 {
                        sum[k] += p.px[i + 2 - k] as u32;
                    }
                }
            }
            sum.map(|s| s / 300)
        };
        let (ice, scar, middle, edge) = (patch(385, 4), patch(320, 280), patch(360, 200), patch(0, 215));
        assert!(ice.iter().all(|c| *c > 150), "{ice:?}");
        // Burnt ground is more red than green, and the land outside the scar is the other way round.
        assert!(scar[0] > scar[1] + 6, "{scar:?}");
        assert!(middle[1] > middle[0], "{middle:?}");
        // Storm cloud is grey: nothing like the deep blue of the open sea.
        assert!(edge[2] < edge[0] + 45, "{edge:?}");
    }
}
