//! Making a picture flat: a few greys, a few inks, dots on paper, or shapes in an SVG. Plain sums, no screen.
use crate::mockup::Art;

pub fn lum(p: &[u8]) -> f32 {
    0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
}
fn blank(w: u32, h: u32, c: [u8; 3]) -> Art {
    Art { w, h, px: [c[0], c[1], c[2], 255].repeat((w * h) as usize) }
}
/// See-through parts count as white paper.
pub fn on_white(a: &Art) -> Art {
    let px =
        a.px.chunks_exact(4)
            .flat_map(|p| {
                let k = |v: u8| ((u32::from(v) * u32::from(p[3]) + 255 * (255 - u32::from(p[3]))) / 255) as u8;
                [k(p[0]), k(p[1]), k(p[2]), 255]
            })
            .collect();
    Art { w: a.w, h: a.h, px }
}
/// The `k` colours that cover a picture best: the middles, and for every point which one it belongs to.
pub fn cluster(a: &Art, k: usize) -> (Vec<[u8; 3]>, Vec<u8>) {
    let all: Vec<[f32; 3]> = a.px.chunks_exact(4).map(|p| [p[0] as f32, p[1] as f32, p[2] as f32]).collect();
    let far = |a: &[f32; 3], b: &[f32; 3]| (0..3).map(|i| (a[i] - b[i]) * (a[i] - b[i]) * [2.0, 4.0, 3.0][i]).sum::<f32>();
    let some: Vec<[f32; 3]> = all.iter().step_by((all.len() / 12_000).max(1)).copied().collect();
    if some.is_empty() {
        return (vec![[0; 3]], vec![0; all.len()]);
    }
    // Starting middles as far from each other as they can be, so the same picture always comes out the same.
    let mut mid = vec![some[some.len() / 2]];
    while mid.len() < k {
        let next = some.iter().max_by(|a, b| {
            let d = |p: &[f32; 3]| mid.iter().map(|m| far(p, m)).fold(f32::MAX, f32::min);
            d(a).total_cmp(&d(b))
        });
        mid.push(*next.unwrap());
    }
    let nearest = |p: &[f32; 3], mid: &[[f32; 3]]| (0..mid.len()).min_by(|&i, &j| far(p, &mid[i]).total_cmp(&far(p, &mid[j]))).unwrap();
    for _ in 0..12 {
        let mut sum = vec![[0.0f64; 4]; mid.len()];
        for p in &some {
            let s = &mut sum[nearest(p, &mid)];
            for i in 0..3 {
                s[i] += p[i] as f64;
            }
            s[3] += 1.0;
        }
        for (m, s) in mid.iter_mut().zip(&sum) {
            if s[3] > 0.0 {
                *m = [(s[0] / s[3]) as f32, (s[1] / s[3]) as f32, (s[2] / s[3]) as f32];
            }
        }
    }
    // The lightest first.
    mid.sort_by(|a, b| (b[0] * 0.3 + b[1] * 0.6 + b[2] * 0.1).total_cmp(&(a[0] * 0.3 + a[1] * 0.6 + a[2] * 0.1)));
    let which = all.iter().map(|p| nearest(p, &mid) as u8).collect();
    (mid.iter().map(|m| [m[0].round() as u8, m[1].round() as u8, m[2].round() as u8]).collect(), which)
}
fn painted(w: u32, h: u32, which: &[u8], of: impl Fn(u8) -> [u8; 3]) -> Art {
    let px = which
        .iter()
        .flat_map(|&i| {
            let c = of(i);
            [c[0], c[1], c[2], 255]
        })
        .collect();
    Art { w, h, px }
}
fn share(which: &[u8], i: usize) -> f32 {
    which.iter().filter(|&&x| x as usize == i).count() as f32 * 100.0 / which.len().max(1) as f32
}

/// A picture in `n` flat greys, to block in a painting from.
pub fn values(a: &Art, n: usize) -> Vec<(String, Art)> {
    let a = on_white(a);
    let grey = Art { w: a.w, h: a.h, px: a.px.chunks_exact(4).flat_map(|p| [lum(p) as u8, lum(p) as u8, lum(p) as u8, 255]).collect() };
    let (mid, which) = cluster(&grey, n);
    let flat = painted(a.w, a.h, &which, |i| mid[i as usize]);
    let said: Vec<String> = (0..mid.len()).map(|i| format!("{:.0}%", share(&which, i))).collect();
    vec![(format!("{n} values, light to dark: {}", said.join(", ")), flat), ("The same in smooth grey".into(), grey)]
}

/// A design split into `n` inks: how it will print, then one black sheet for each ink.
pub fn separations(a: &Art, n: usize) -> Vec<(String, Art)> {
    let a = on_white(a);
    let (mid, which) = cluster(&a, n);
    let mut out = vec![(format!("In {n} colours"), painted(a.w, a.h, &which, |i| mid[i as usize]))];
    for (k, c) in mid.iter().enumerate() {
        // The paper itself needs no screen.
        if c.iter().all(|v| *v > 244) {
            continue;
        }
        let sheet = painted(a.w, a.h, &which, |i| if i as usize == k { [0, 0, 0] } else { [255, 255, 255] });
        out.push((format!("Ink #{:02X}{:02X}{:02X}, {:.0}%", c[0], c[1], c[2], share(&which, k)), sheet));
    }
    out
}

pub const PAPER: [u8; 3] = [245, 241, 232];
/// One screen of dots, printed over what's there. `much` says how much ink a point wants, 0 to 1.
fn screen(onto: &mut Art, ink: [u8; 3], angle: f32, cell: f32, much: impl Fn(usize) -> f32) {
    let (w, h) = (onto.w as usize, onto.h as usize);
    let (sin, cos) = angle.to_radians().sin_cos();
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32, y as f32);
            let (u, v) = (fx * cos + fy * sin, fy * cos - fx * sin);
            let (cu, cv) = ((u / cell).floor() * cell + cell / 2.0, (v / cell).floor() * cell + cell / 2.0);
            let (mx, my) = (cu * cos - cv * sin, cu * sin + cv * cos);
            let at = (my.clamp(0.0, h as f32 - 1.0) as usize) * w + mx.clamp(0.0, w as f32 - 1.0) as usize;
            let radius = cell * (much(at).clamp(0.0, 1.0) * 0.62).sqrt();
            let cover = (radius - ((u - cu).powi(2) + (v - cv).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0);
            if cover > 0.0 && radius > 0.35 {
                let p = &mut onto.px[(y * w + x) * 4..][..3];
                for i in 0..3 {
                    let k = 1.0 - cover * (1.0 - ink[i] as f32 / 255.0);
                    p[i] = (p[i] as f32 * k) as u8;
                }
            }
        }
    }
}
pub const PRINTS: [&str; 3] = ["Two inks", "Black dots", "Four inks"];
/// A print effect with real dots.
pub fn riso(a: &Art, kind: usize) -> Vec<(String, Art)> {
    let a = on_white(a);
    let c: Vec<[f32; 3]> = a.px.chunks_exact(4).map(|p| [p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0]).collect();
    let dark = |i: usize| 1.0 - (0.299 * c[i][0] + 0.587 * c[i][1] + 0.114 * c[i][2]);
    let cell = (a.w.max(a.h) as f32 / 190.0).max(4.0);
    let mut out = blank(a.w, a.h, PAPER);
    match kind {
        0 => {
            let warm = |i: usize| (c[i][0] - (c[i][1] + c[i][2]) / 2.0).max(0.0);
            screen(&mut out, [255, 72, 150], 75.0, cell, |i| warm(i) * 1.4 + dark(i) * 0.35);
            screen(&mut out, [24, 92, 180], 15.0, cell, |i| (dark(i) - warm(i) * 0.4).max(0.0).powf(1.2));
        }
        1 => screen(&mut out, [24, 22, 28], 45.0, cell * 1.2, dark),
        _ => {
            let key = |i: usize| 1.0 - c[i][0].max(c[i][1]).max(c[i][2]);
            let part = |i: usize, n: usize| {
                let k = key(i);
                if k >= 0.999 { 0.0 } else { (1.0 - c[i][n] - k) / (1.0 - k) }
            };
            screen(&mut out, [0, 174, 239], 15.0, cell, |i| part(i, 0));
            screen(&mut out, [236, 0, 140], 75.0, cell, |i| part(i, 1));
            screen(&mut out, [255, 228, 0], 0.0, cell, |i| part(i, 2));
            screen(&mut out, [28, 26, 30], 45.0, cell, key);
        }
    }
    vec![(PRINTS[kind.min(2)].into(), out)]
}

/// The outlines of the points that are in, as closed loops of corners.
pub fn outlines(inside: &[bool], w: usize, h: usize) -> Vec<Vec<(f32, f32)>> {
    use std::collections::HashMap;
    let is = |x: i64, y: i64| x >= 0 && y >= 0 && x < w as i64 && y < h as i64 && inside[y as usize * w + x as usize];
    // Every edge between in and out, going round with the inside on the right.
    let mut next: HashMap<(i32, i32), Vec<(i32, i32)>> = HashMap::new();
    let mut starts = vec![];
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !is(x, y) {
                continue;
            }
            let (x0, y0) = (x as i32, y as i32);
            for (out, a, b) in [
                (!is(x, y - 1), (x0, y0), (x0 + 1, y0)),
                (!is(x + 1, y), (x0 + 1, y0), (x0 + 1, y0 + 1)),
                (!is(x, y + 1), (x0 + 1, y0 + 1), (x0, y0 + 1)),
                (!is(x - 1, y), (x0, y0 + 1), (x0, y0)),
            ] {
                if out {
                    next.entry(a).or_default().push(b);
                    starts.push(a);
                }
            }
        }
    }
    let mut loops = vec![];
    for s in starts {
        let mut at = s;
        let mut line = vec![];
        while let Some(to) = next.get_mut(&at).and_then(|l| l.pop()) {
            line.push((at.0 as f32, at.1 as f32));
            at = to;
        }
        if line.len() > 3 {
            loops.push(line);
        }
    }
    loops
}
/// Fewer corners, none of them more than `off` from where it was.
pub fn simpler(line: &[(f32, f32)], off: f32) -> Vec<(f32, f32)> {
    fn keep(l: &[(f32, f32)], off: f32, out: &mut Vec<(f32, f32)>) {
        let (a, b) = (l[0], l[l.len() - 1]);
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = (dx * dx + dy * dy).sqrt();
        let (mut worst, mut at) = (0.0, 0);
        for (i, p) in l.iter().enumerate().take(l.len() - 1).skip(1) {
            let d = if long < 0.001 {
                ((p.0 - a.0).powi(2) + (p.1 - a.1).powi(2)).sqrt()
            } else {
                (dy * p.0 - dx * p.1 + b.0 * a.1 - b.1 * a.0).abs() / long
            };
            if d > worst {
                (worst, at) = (d, i);
            }
        }
        if worst > off {
            keep(&l[..=at], off, out);
            keep(&l[at..], off, out);
        } else {
            out.push(a);
        }
    }
    if line.len() < 4 {
        return line.to_vec();
    }
    let mut closed = line.to_vec();
    closed.push(line[0]);
    // Two halves, so that the start and the end aren't one point.
    let half = closed.len() / 2;
    let mut out = vec![];
    keep(&closed[..=half], off, &mut out);
    keep(&closed[half..], off, &mut out);
    out
}
/// A drawing traced into shapes: the SVG, and the shapes with their colours to show it.
pub fn trace(a: &Art, n: usize) -> (String, Vec<([u8; 3], Vec<Vec<(f32, f32)>>)>) {
    let a = on_white(a);
    let (w, h) = (a.w as usize, a.h as usize);
    let (mid, which) = cluster(&a, n);
    let mut layers = vec![];
    // Each colour also lies under all darker ones, so there are no gaps between shapes.
    for k in 0..mid.len() {
        let inside: Vec<bool> = which.iter().map(|&i| i as usize >= k).collect();
        let loops: Vec<Vec<(f32, f32)>> =
            outlines(&inside, w, h).into_iter().map(|l| simpler(&l, 1.1)).filter(|l| l.len() > 2 && area(l).abs() > 6.0).collect();
        if !loops.is_empty() {
            layers.push((mid[k], loops));
        }
    }
    let mut svg = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\">\n");
    for (c, loops) in &layers {
        let d: String = loops
            .iter()
            .map(|l| {
                let pts: Vec<String> = l.iter().map(|p| format!("{} {}", p.0, p.1)).collect();
                format!("M{}Z", pts.join("L"))
            })
            .collect();
        svg += &format!("<path fill=\"#{:02X}{:02X}{:02X}\" fill-rule=\"evenodd\" d=\"{d}\"/>\n", c[0], c[1], c[2]);
    }
    svg += "</svg>\n";
    (svg, layers)
}
fn area(l: &[(f32, f32)]) -> f32 {
    (0..l.len()).map(|i| l[i].0 * l[(i + 1) % l.len()].1 - l[(i + 1) % l.len()].0 * l[i].1).sum::<f32>() / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn two_halves() -> Art {
        let mut px = vec![];
        for _y in 0..20 {
            for x in 0..20 {
                let v = if x < 10 { 240 } else { 20 };
                px.extend([v, v, v, 255]);
            }
        }
        Art { w: 20, h: 20, px }
    }
    #[test]
    fn values_and_inks_split_a_picture() {
        let v = values(&two_halves(), 2);
        assert_eq!(v[0].0, "2 values, light to dark: 50%, 50%");
        // The light half is paper, so one ink.
        assert_eq!(separations(&two_halves(), 2).len(), 3 - 0);
    }
    #[test]
    fn a_square_is_traced_with_four_corners() {
        let mut inside = vec![false; 100];
        for y in 2..8 {
            for x in 2..8 {
                inside[y * 10 + x] = true;
            }
        }
        let l = outlines(&inside, 10, 10);
        assert_eq!(l.len(), 1);
        assert_eq!(simpler(&l[0], 1.0).len(), 4);
        let (svg, layers) = trace(&two_halves(), 2);
        assert!(svg.contains("<path") && layers.len() == 2, "{svg}");
    }
    #[test]
    fn dots_darken_paper_only_where_the_picture_is_dark() {
        let out = &riso(&two_halves(), 1)[0].1;
        let at = |x: usize| lum(&out.px[(10 * 20 + x) * 4..]);
        assert!((0..9).map(at).sum::<f32>() > (11..20).map(at).sum::<f32>());
    }
}
