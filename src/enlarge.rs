//! Makes a small picture large without its pixels showing: what was a line stays a line instead of becoming stairs.
use crate::base::Within;
use crate::pics::Px;

/// Works on the lines of a picture on several cores at once. It gets the number of its first line, and its lines.
fn spread<T: Send>(out: &mut [T], line: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let lines = out.len() / line.max(1);
    let n = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).within(1, 8).min(lines / 32 + 1);
    if n < 2 {
        return work(0, out);
    }
    let each = lines.div_ceil(n);
    std::thread::scope(|s| {
        for (i, part) in out.chunks_mut(each * line).enumerate() {
            let work = &work;
            s.spawn(move || work(i * each, part));
        }
    });
}
/// Cubic, along the rows and then down the columns. soft: a little blurred, without that it stays as sharp as it was.
fn cubic(from: &[f32], w: usize, h: usize, nw: usize, nh: usize, soft: bool) -> Vec<f32> {
    let taps = |n: usize, m: usize| -> Vec<([usize; 4], [f32; 4])> {
        (0..m)
            .map(|i| {
                let p = (i as f32 + 0.5) * n as f32 / m as f32 - 0.5;
                let b = p.floor();
                let f = p - b;
                let (f2, f3) = (f * f, f * f * f);
                let w = if soft {
                    [(1.0 - f).powi(3) / 6.0, (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0, (1.0 + 3.0 * f + 3.0 * f2 - 3.0 * f3) / 6.0, f3 / 6.0]
                } else {
                    [(-f + 2.0 * f2 - f3) / 2.0, (2.0 - 5.0 * f2 + 3.0 * f3) / 2.0, (f + 4.0 * f2 - 3.0 * f3) / 2.0, (f3 - f2) / 2.0]
                };
                ([-1, 0, 1, 2].map(|d| (b as i32 + d).within(0, n as i32 - 1) as usize), w)
            })
            .collect()
    };
    let (across, down) = (taps(w, nw), taps(h, nh));
    let mut mid = vec![0f32; nw * h * 4];
    spread(&mut mid, nw * 4, |y, part| {
        for (row, out) in from[y * w * 4..].chunks_exact(w * 4).zip(part.chunks_exact_mut(nw * 4)) {
            for (o, (at, k)) in out.chunks_exact_mut(4).zip(&across) {
                for (i, k) in at.iter().zip(k) {
                    let q = &row[i * 4..i * 4 + 4];
                    for c in 0..4 {
                        o[c] += q[c] * k;
                    }
                }
            }
        }
    });
    let mut out = vec![0f32; nw * nh * 4];
    spread(&mut out, nw * 4, |y, part| {
        for (o, (at, k)) in part.chunks_exact_mut(nw * 4).zip(&down[y..]) {
            for (i, k) in at.iter().zip(k) {
                for (o, q) in o.iter_mut().zip(&mid[i * nw * 4..(i + 1) * nw * 4]) {
                    *o += q * k;
                }
            }
            for o in o.iter_mut() {
                *o = (*o).within(0.0, 255.0);
            }
        }
    });
    out
}
fn blur(v: &mut Vec<[f32; 3]>, w: usize, h: usize, far: i32) {
    let n = 1.0 / (2 * far + 1) as f32;
    let near = |i: usize, d: i32, len: usize| (i as i32 + d).within(0, len as i32 - 1) as usize;
    let from = v.clone();
    spread(v, w, |y0, part| {
        for (y, line) in part.chunks_exact_mut(w).enumerate() {
            let row = &from[(y0 + y) * w..][..w];
            for (x, o) in line.iter_mut().enumerate() {
                let mut sum = [0f32; 3];
                for d in -far..=far {
                    let q = row[near(x, d, w)];
                    for c in 0..3 {
                        sum[c] += q[c];
                    }
                }
                *o = sum.map(|s| s * n);
            }
        }
    });
    let from = v.clone();
    spread(v, w, |y0, part| {
        for (y, line) in part.chunks_exact_mut(w).enumerate() {
            line.fill([0.0; 3]);
            for d in -far..=far {
                let row = &from[near(y0 + y, d, h) * w..][..w];
                for (o, q) in line.iter_mut().zip(row) {
                    for c in 0..3 {
                        o[c] += q[c] * n;
                    }
                }
            }
        }
    });
}
/// Averages every point with its neighbours along the line it's on, never across it.
fn along(px: &[f32], w: usize, h: usize, far: f32) -> Vec<f32> {
    // Which way things run around every point.
    let light: Vec<f32> = px.chunks_exact(4).map(|q| q[2] * 0.3 + q[1] * 0.59 + q[0] * 0.11).collect();
    let l = |x: i32, y: i32| light[y.within(0, h as i32 - 1) as usize * w + x.within(0, w as i32 - 1) as usize];
    let mut way = vec![[0f32; 3]; w * h];
    spread(&mut way, w, |y0, part| {
        for (n, o) in part.iter_mut().enumerate() {
            let (x, y) = ((n % w) as i32, (y0 + n / w) as i32);
            {
                let gx = 3.0 * (l(x + 1, y - 1) - l(x - 1, y - 1))
                    + 10.0 * (l(x + 1, y) - l(x - 1, y))
                    + 3.0 * (l(x + 1, y + 1) - l(x - 1, y + 1));
                let gy = 3.0 * (l(x - 1, y + 1) - l(x - 1, y - 1))
                    + 10.0 * (l(x, y + 1) - l(x, y - 1))
                    + 3.0 * (l(x + 1, y + 1) - l(x + 1, y - 1));
                let (gx, gy) = (gx / 16.0, gy / 16.0);
                *o = [gx * gx, gx * gy, gy * gy];
            }
        }
    });
    blur(&mut way, w, h, 2);
    blur(&mut way, w, h, 2);
    let lines: Vec<(f32, f32, f32)> = way
        .iter()
        .map(|&[e, f, g]| {
            let s = ((e - g) * (e - g) + 4.0 * f * f).sqrt();
            if e + g < 6.0 {
                return (0.0, 0.0, 0.0);
            }
            let (x, y) = if e > g { (-f, (e - g + s) * 0.5) } else { ((g - e + s) * 0.5, -f) };
            let n = (x * x + y * y).sqrt();
            if n < 1e-3 {
                return (0.0, 0.0, 0.0);
            }
            (x / n, y / n, s / (e + g))
        })
        .collect();
    let read = |x: f32, y: f32| -> [f32; 4] {
        let (x, y) = (x.within(0.0, (w as f32 - 1.001).max(0.0)), y.within(0.0, (h as f32 - 1.001).max(0.0)));
        let (i, j) = (x as usize, y as usize);
        let (fx, fy) = (x - i as f32, y - j as f32);
        let (a, b) = ((j * w + i) * 4, (((j + 1).min(h - 1)) * w + i) * 4);
        let r = if i + 1 < w { 4 } else { 0 };
        std::array::from_fn(|c| {
            (px[a + c] * (1.0 - fx) + px[a + r + c] * fx) * (1.0 - fy) + (px[b + c] * (1.0 - fx) + px[b + r + c] * fx) * fy
        })
    };
    let mut out = px.to_vec();
    let steps = (far * 2.0).ceil() as i32;
    spread(&mut out, w * 4, |y0, out| {
        for y in y0..y0 + out.len() / (w * 4) {
            for x in 0..w {
                let (tx, ty, sure) = lines[y * w + x];
                if sure < 0.15 {
                    continue;
                }
                let wide = far * sure;
                let at = (y * w + x) * 4;
                let mut sum: [f32; 4] = std::array::from_fn(|c| px[at + c]);
                let mut n = 1.0;
                for side in [1.0f32, -1.0] {
                    let (mut px_, mut py, mut dx, mut dy) = (x as f32, y as f32, tx * side, ty * side);
                    for i in 1..=steps {
                        px_ += dx;
                        py += dy;
                        if px_ < 0.0 || py < 0.0 || px_ >= w as f32 || py >= h as f32 {
                            break;
                        }
                        let k = (-(i * i) as f32 / (2.0 * wide * wide)).exp();
                        if k < 0.02 {
                            break;
                        }
                        let q = read(px_, py);
                        for c in 0..4 {
                            sum[c] += q[c] * k;
                        }
                        n += k;
                        let (nx, ny, s) = lines[py as usize * w + px_ as usize];
                        if s < 0.05 {
                            break;
                        }
                        let same = if nx * dx + ny * dy < 0.0 { -1.0 } else { 1.0 };
                        (dx, dy) = (nx * same, ny * same);
                    }
                }
                for c in 0..4 {
                    out[at - y0 * w * 4 + c] = sum[c] / n;
                }
            }
        }
    });
    out
}
/// Makes edges as sharp again as they were, without light or dark rims.
fn crisp(px: &[f32], w: usize, h: usize, much: f32) -> Vec<f32> {
    let mut out = px.to_vec();
    let row = w * 4;
    spread(&mut out, row, |y0, out| {
        for y in y0.max(1)..(y0 + out.len() / row).min(h.saturating_sub(1)) {
            for i in 4..row - 4 {
                let at = y * row + i;
                let v = px[at];
                let near = [
                    px[at - row - 4],
                    px[at - row],
                    px[at - row + 4],
                    px[at - 4],
                    px[at + 4],
                    px[at + row - 4],
                    px[at + row],
                    px[at + row + 4],
                ];
                let (mut lo, mut hi, mut sum) = (v, v, v);
                for n in near {
                    lo = lo.min(n);
                    hi = hi.max(n);
                    sum += n;
                }
                if hi - lo < 1.0 {
                    continue;
                }
                out[at - y0 * row] = (v + (v - sum / 9.0) * much).within(lo, hi);
            }
        }
    });
    out
}
pub fn enlarge(p: &Px, nw: u32, nh: u32) -> Px {
    let from: Vec<f32> = p.px.iter().map(|&v| v as f32).collect();
    let (w, h, nw, nh) = (p.w as usize, p.h as usize, nw as usize, nh as usize);
    // Work at twice the size. That's enough to draw smooth lines, and the rest is only stretching.
    let s = (nw as f32 / w as f32).min(2.0);
    let (mw, mh) = if s < 2.0 { (nw, nh) } else { (w * 2, h * 2) };
    let mid = cubic(&from, w, h, mw, mh, true);
    let mid = along(&mid, mw, mh, 1.6 * s);
    let mid = crisp(&crisp(&mid, mw, mh, 1.6), mw, mh, 1.6);
    let last = if (mw, mh) == (nw, nh) {
        mid
    } else {
        let v = cubic(&mid, mw, mh, nw, nh, false);
        crisp(&v, nw, nh, 1.2)
    };
    Px { px: last.iter().map(|v| (v + 0.5) as u8).collect(), w: nw as u32, h: nh as u32 }
}
