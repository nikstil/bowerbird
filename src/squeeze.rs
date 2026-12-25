//! Big pictures, squeezed the way graphics chips like them (BC7): a quarter of the memory, and ready to use as they come from the disk.
//!
//! A picture is cut into squares of 4 x 4 pixels. Each square gets two colours and, for every pixel, how far it lies between them.
//! Of the eight ways BC7 offers this uses number 6: one pair of colours, 8 bits fine, with 16 steps in between.
//! That's the best one for photos and soft gradients, and the simplest to make.
use crate::base::Within;
use crate::pics::Px;

/// How far each of the 16 steps lies between the two colours, in 64ths.
const STEPS: [i32; 16] = [0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64];
/// What a square takes.
pub const SQUARE: usize = 16;

/// How many bytes a picture of this size takes.
pub fn size_of(w: u32, h: u32) -> usize {
    (w.div_ceil(4) * h.div_ceil(4)) as usize * SQUARE
}

/// Squeezes a picture without see-through parts. Its width and height must be multiples of 4.
pub fn squeeze(p: &Px, threads: usize) -> Vec<u8> {
    let (w, h) = (p.w as usize, p.h as usize);
    debug_assert!(w % 4 == 0 && h % 4 == 0);
    let row = w / 4 * SQUARE;
    let mut out = vec![0u8; row * (h / 4)];
    let part = (h / 4).div_ceil(threads.max(1)) * row;
    std::thread::scope(|s| {
        for (i, piece) in out.chunks_mut(part.max(row)).enumerate() {
            s.spawn(move || {
                for (y, line) in piece.chunks_mut(row).enumerate() {
                    let top = (i * (part / row) + y) * 4;
                    for (x, to) in line.chunks_exact_mut(SQUARE).enumerate() {
                        to.copy_from_slice(&square(&p.px, w, x * 4, top));
                    }
                }
            });
        }
    });
    out
}

/// One pair of colours: 7 bits each and one more they share, as they're written down, and what they come out as.
#[derive(Clone, Copy)]
struct End {
    bits: [u32; 3],
    low: u32,
    full: [f32; 3],
}
/// The nearest colour that can be written down.
fn end(c: [f32; 3]) -> End {
    let try_ = |low: u32| {
        let bits = c.map(|v| (((v - low as f32) / 2.0).round().within(0.0, 127.0)) as u32);
        let full = bits.map(|b| (b * 2 + low) as f32);
        let off: f32 = (0..3).map(|i| (full[i] - c[i]) * (full[i] - c[i])).sum();
        (off, End { bits, low, full })
    };
    let (a, b) = (try_(0), try_(1));
    if a.0 <= b.0 { a.1 } else { b.1 }
}

/// The step for every pixel, and how far off all of them are together.
fn steps(px: &[[f32; 3]; 16], a: &End, b: &End) -> ([u8; 16], f32) {
    let d: [f32; 3] = std::array::from_fn(|i| b.full[i] - a.full[i]);
    let long = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
    let mut out = [0u8; 16];
    let mut off = 0.0;
    for (n, p) in px.iter().enumerate() {
        let mut best = 0usize;
        if long > 0.0 {
            let t = ((p[0] - a.full[0]) * d[0] + (p[1] - a.full[1]) * d[1] + (p[2] - a.full[2]) * d[2]) / long;
            // The steps are almost even: the right one is the nearest or the one beside it.
            best = ((t * 15.0).round().within(0.0, 15.0)) as usize;
            let w = t * 64.0;
            if best > 0 && (STEPS[best - 1] as f32 - w).abs() < (STEPS[best] as f32 - w).abs() {
                best -= 1;
            } else if best < 15 && (STEPS[best + 1] as f32 - w).abs() < (STEPS[best] as f32 - w).abs() {
                best += 1;
            }
        }
        out[n] = best as u8;
        let k = STEPS[best] as f32 / 64.0;
        for i in 0..3 {
            let e = a.full[i] + d[i] * k - p[i];
            off += e * e;
        }
    }
    (out, off)
}

/// The two colours that suit these steps best.
fn refit(px: &[[f32; 3]; 16], steps: &[u8; 16]) -> Option<([f32; 3], [f32; 3])> {
    let (mut aa, mut ab, mut bb) = (0.0f32, 0.0f32, 0.0f32);
    let (mut pa, mut pb) = ([0.0f32; 3], [0.0f32; 3]);
    for (p, s) in px.iter().zip(steps) {
        let k = STEPS[*s as usize] as f32 / 64.0;
        let j = 1.0 - k;
        aa += j * j;
        ab += j * k;
        bb += k * k;
        for i in 0..3 {
            pa[i] += p[i] * j;
            pb[i] += p[i] * k;
        }
    }
    let det = aa * bb - ab * ab;
    if det.abs() < 1e-4 {
        return None;
    }
    let of = |i: usize| ((pa[i] * bb - pb[i] * ab) / det, (pb[i] * aa - pa[i] * ab) / det);
    let l = [of(0), of(1), of(2)];
    let fit = |v: f32| v.within(0.0, 255.0);
    Some((l.map(|v| fit(v.0)), l.map(|v| fit(v.1))))
}

fn square(px: &[u8], w: usize, x: usize, y: usize) -> [u8; SQUARE] {
    // Red, green, blue.
    let mut l = [[0.0f32; 3]; 16];
    let mut mid = [0.0f32; 3];
    let (mut low, mut high) = ([255.0f32; 3], [0.0f32; 3]);
    for (n, p) in l.iter_mut().enumerate() {
        let at = ((y + n / 4) * w + x + n % 4) * 4;
        *p = [px[at + 2] as f32, px[at + 1] as f32, px[at] as f32];
        for i in 0..3 {
            mid[i] += p[i] / 16.0;
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    let (mut a, mut b, mut s);
    if (0..3).all(|i| high[i] - low[i] < 1.0) {
        (a, b) = (end(mid), end(mid));
        s = steps(&l, &a, &b).0;
    } else {
        // The direction in which the colours differ most, found by asking the spread a few times.
        let mut c = [0.0f32; 6];
        for p in &l {
            let d: [f32; 3] = std::array::from_fn(|i| p[i] - mid[i]);
            for (k, v) in [d[0] * d[0], d[0] * d[1], d[0] * d[2], d[1] * d[1], d[1] * d[2], d[2] * d[2]].into_iter().enumerate() {
                c[k] += v;
            }
        }
        let mut dir: [f32; 3] = std::array::from_fn(|i| high[i] - low[i]);
        if c[1] < 0.0 && c[3] >= c[5] {
            dir[1] = -dir[1];
        }
        if c[2] < 0.0 {
            dir[2] = -dir[2];
        }
        for _ in 0..4 {
            let n = [
                c[0] * dir[0] + c[1] * dir[1] + c[2] * dir[2],
                c[1] * dir[0] + c[3] * dir[1] + c[4] * dir[2],
                c[2] * dir[0] + c[4] * dir[1] + c[5] * dir[2],
            ];
            let most = n[0].abs().max(n[1].abs()).max(n[2].abs());
            if most < 1e-6 {
                break;
            }
            dir = n.map(|v| v / most);
        }
        let long = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-6);
        let dir = dir.map(|v| v / long);
        let (mut from, mut to) = (f32::MAX, f32::MIN);
        for p in &l {
            let t = (p[0] - mid[0]) * dir[0] + (p[1] - mid[1]) * dir[1] + (p[2] - mid[2]) * dir[2];
            from = from.min(t);
            to = to.max(t);
        }
        let at = |t: f32| -> [f32; 3] { std::array::from_fn(|i| (mid[i] + dir[i] * t).within(0.0, 255.0)) };
        (a, b) = (end(at(from)), end(at(to)));
        let mut off;
        (s, off) = steps(&l, &a, &b);
        for _ in 0..2 {
            if off < 1.0 {
                break;
            }
            let Some((p, q)) = refit(&l, &s) else { break };
            let (a2, b2) = (end(p), end(q));
            let (s2, off2) = steps(&l, &a2, &b2);
            if off2 >= off {
                break;
            }
            (a, b, s, off) = (a2, b2, s2, off2);
        }
    }
    // The first pixel's step must lie in the lower half: if not, the colours change places.
    if s[0] >= 8 {
        std::mem::swap(&mut a, &mut b);
        s = s.map(|v| 15 - v);
    }
    let mut out = 0u128;
    let mut at = 0;
    let mut put = |v: u32, n: u32| {
        out |= (v as u128) << at;
        at += n;
    };
    put(1 << 6, 7); // way 6
    for i in 0..3 {
        put(a.bits[i], 7);
        put(b.bits[i], 7);
    }
    put(127, 7); // solid
    put(127, 7);
    put(a.low, 1);
    put(b.low, 1);
    for (n, v) in s.iter().enumerate() {
        put(*v as u32, if n == 0 { 3 } else { 4 });
    }
    out.to_le_bytes()
}

/// Back to pixels, the way a graphics chip does it. For tests, and for the few places that need the pixels again.
pub fn unsqueeze(b: &[u8], w: u32, h: u32) -> Px {
    let (w, h) = (w as usize, h as usize);
    let mut px = vec![255u8; w * h * 4];
    for (n, q) in b.chunks_exact(SQUARE).enumerate() {
        let v = u128::from_le_bytes(q.try_into().unwrap());
        let get = |at: u32, n: u32| (v >> at) as u32 & ((1 << n) - 1);
        let (la, lb) = (get(63, 1), get(64, 1));
        let ends: [(i32, i32); 3] =
            std::array::from_fn(|i| ((get(7 + 14 * i as u32, 7) * 2 + la) as i32, (get(14 + 14 * i as u32, 7) * 2 + lb) as i32));
        let (x, y) = (n % (w / 4) * 4, n / (w / 4) * 4);
        for k in 0..16 {
            let s = if k == 0 { get(65, 3) } else { get(64 + 4 * k, 4) };
            let at = ((y + k as usize / 4) * w + x + k as usize % 4) * 4;
            for i in 0..3 {
                px[at + 2 - i] = ((ends[i].0 * (64 - STEPS[s as usize]) + ends[i].1 * STEPS[s as usize] + 32) >> 6) as u8;
            }
        }
    }
    Px { px, w: w as u32, h: h as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// How alike two pictures are, in decibels: above 40 nobody sees a difference.
    fn alike(a: &Px, b: &Px) -> f64 {
        let off: f64 =
            a.px.chunks_exact(4)
                .zip(b.px.chunks_exact(4))
                .map(|(p, q)| (0..3).map(|i| (p[i] as f64 - q[i] as f64).powi(2)).sum::<f64>())
                .sum();
        10.0 * (255.0f64 * 255.0 / (off / (a.w * a.h * 3) as f64).max(1e-9)).log10()
    }
    /// Every painting comes back looking the same.
    #[test]
    fn paintings() {
        for kind in [
            "landscape",
            "ribbons",
            "contours",
            "lights",
            "crest",
            "crests",
            "horizon",
            "forest",
            "facets",
            "trails",
            "halo",
            "weave",
            "aurora",
            "atlas",
        ] {
            let p = Px { px: crate::paint::paint(kind, "Test", None, 640, 360), w: 640, h: 360 };
            let t = std::time::Instant::now();
            let b = squeeze(&p, 1);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(b.len(), super::size_of(640, 360));
            let db = alike(&p, &unsqueeze(&b, 640, 360));
            println!("{kind}: {db:.1} dB, {ms:.1} ms");
            assert!(db > 39.0, "{kind}: {db}");
        }
    }
    /// A plain colour stays exactly that colour.
    #[test]
    fn plain() {
        for c in [[0u8, 0, 0], [255, 255, 255], [12, 200, 77], [1, 2, 3], [254, 128, 3]] {
            let p = Px { px: [c[0], c[1], c[2], 255].repeat(64), w: 8, h: 8 };
            let q = unsqueeze(&squeeze(&p, 2), 8, 8);
            assert!(q.px.iter().zip(&p.px).all(|(a, b)| a.abs_diff(*b) <= 1), "{c:?} {:?}", &q.px[..4]);
        }
    }
}
#[cfg(test)]
mod by_hand {
    use super::*;
    /// How well real pictures survive: PHOTOS=folder cargo test photos -- --ignored --nocapture
    #[test]
    #[ignore]
    fn photos() {
        let Ok(dir) = std::env::var("PHOTOS") else { return };
        let (mut n, mut low, mut sum) = (0, f64::MAX, 0.0);
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            let Some(p) = crate::pics::pixels(&crate::pics::Src::File(f.path(), 0), 1920) else { continue };
            let (w, h) = (p.w / 4 * 4, p.h / 4 * 4);
            let q = Px {
                px: p.px.chunks_exact(p.w as usize * 4).take(h as usize).flat_map(|r| r[..w as usize * 4].iter().copied()).collect(),
                w,
                h,
            };
            let t = std::time::Instant::now();
            let b = squeeze(&q, 5);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            let back = unsqueeze(&b, w, h);
            let (mut off, mut most) = (0.0f64, 0.0f64);
            for y in (0..h as usize).step_by(8) {
                for x in (0..w as usize).step_by(8) {
                    let mut s = 0.0;
                    for k in 0..64 {
                        let at = ((y + k / 8).min(h as usize - 1) * w as usize + (x + k % 8).min(w as usize - 1)) * 4;
                        s += (0..3).map(|i| (q.px[at + i] as f64 - back.px[at + i] as f64).powi(2)).sum::<f64>();
                    }
                    off += s;
                    most = most.max(s);
                }
            }
            let db = |s: f64, n: f64| 10.0 * (65025.0 / (s / n / 3.0).max(1e-9)).log10();
            let all = db(off, (w * h) as f64);
            println!("{w} x {h}: {all:.1} dB, the worst place {:.1} dB, {ms:.0} ms", db(most, 64.0));
            (n, low, sum) = (n + 1, low.min(all), sum + all);
        }
        println!("{n} pictures, {:.1} dB in the middle, {low:.1} at worst", sum / n.max(1) as f64);
    }
}
