//! The colours of a picture: a palette you can change by moving its markers, with codes, tints and contrast.
use crate::{app::*, base::*, boxes::Options, gfx::*, pages::*, pics::*, sounds::Sound, store::Saved, ui::*, vault::*};
use std::{collections::HashMap, path::Path, rc::Rc, sync::mpsc};

pub type Rgb = [u8; 3];

/* ---------- What a colour is ---------- */

fn linear(c: u8) -> f32 {
    let c = c as f32 / 255.0;
    if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}
/// In OKLab, where the distance between two colours is about how different they look.
fn lab(c: Rgb) -> [f32; 3] {
    let (r, g, b) = (linear(c[0]), linear(c[1]), linear(c[2]));
    let l = (0.41222147 * r + 0.53633254 * g + 0.051445995 * b).cbrt();
    let m = (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt();
    let s = (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt();
    [
        0.21045426 * l + 0.7936178 * m - 0.004072047 * s,
        1.9779985 * l - 2.4285922 * m + 0.4505937 * s,
        0.025904037 * l + 0.78277177 * m - 0.80867577 * s,
    ]
}
fn from_lab(c: [f32; 3]) -> ([f32; 3], bool) {
    let l = (c[0] + 0.39633778 * c[1] + 0.21580376 * c[2]).powi(3);
    let m = (c[0] - 0.105561346 * c[1] - 0.06385417 * c[2]).powi(3);
    let s = (c[0] - 0.08948418 * c[1] - 1.2914856 * c[2]).powi(3);
    let v = [
        4.0767417 * l - 3.3077116 * m + 0.23096994 * s,
        -1.268438 * l + 2.6097574 * m - 0.34131938 * s,
        -0.0041960863 * l - 0.7034186 * m + 1.7076147 * s,
    ];
    let ok = v.iter().all(|x| (-0.0005..=1.0005).contains(x));
    (
        v.map(|x| {
            let x = x.within(0.0, 1.0);
            if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
        }),
        ok,
    )
}
/// Back to red, green and blue. A colour that no screen can show loses some of its strength first.
fn rgb(c: [f32; 3]) -> Rgb {
    let mut k = 1.0;
    loop {
        let (v, ok) = from_lab([c[0], c[1] * k, c[2] * k]);
        if ok || k < 0.02 {
            return v.map(|x| (x * 255.0).round() as u8);
        }
        k -= 0.02;
    }
}
/// How different they look. Another hue is more noticeable than another lightness.
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + 4.0 * ((a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2))).sqrt()
}
/// "#FF8800"
pub fn hex(c: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2])
}
pub fn parse(s: &str) -> Option<Rgb> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let n = u32::from_str_radix(s, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}
pub fn hsl(c: Rgb) -> (u32, u32, u32) {
    let [r, g, b] = c.map(|x| x as f32 / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    if d < 1e-5 {
        return (0, 0, (l * 100.0).round() as u32);
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = 60.0
        * if hi == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if hi == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
    (h.round() as u32 % 360, (s * 100.0).round() as u32, (l * 100.0).round() as u32)
}
fn cmyk(c: Rgb) -> [u32; 4] {
    let [r, g, b] = c.map(|x| x as f32 / 255.0);
    let k = 1.0 - r.max(g).max(b);
    if k > 0.999 {
        return [0, 0, 0, 100];
    }
    [(1.0 - r - k) / (1.0 - k), (1.0 - g - k) / (1.0 - k), (1.0 - b - k) / (1.0 - k), k].map(|x| (x * 100.0).round() as u32)
}
fn light(c: Rgb) -> f32 {
    0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
}
/// How well one can be read on the other, from 1 to 21. Small text needs 4.5, large text 3.
pub fn contrast(a: Rgb, b: Rgb) -> f32 {
    let (a, b) = (light(a), light(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
pub fn paint_of(c: Rgb) -> Colour {
    [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0]
}
/// Black or white, whichever can be read on it.
pub fn ink_on(c: Rgb) -> Colour {
    if contrast(c, [255, 255, 255]) >= contrast(c, [16, 18, 24]) { white(1.0) } else { [0.06, 0.07, 0.09, 1.0] }
}
/// What you'd call it.
pub fn name(c: Rgb) -> String {
    let [l, a, b] = lab(c);
    let ch = a.hypot(b);
    let h = b.atan2(a).to_degrees().rem_euclid(360.0);
    let step = |s: [&str; 5]| {
        s[if l < 0.32 {
            0
        } else if l < 0.5 {
            1
        } else if l < 0.7 {
            2
        } else if l < 0.88 {
            3
        } else {
            4
        }]
        .to_string()
    };
    if ch < 0.018 {
        return (if l < 0.18 {
            "Near black"
        } else if l < 0.34 {
            "Charcoal"
        } else if l < 0.52 {
            "Dark grey"
        } else if l < 0.7 {
            "Grey"
        } else if l < 0.86 {
            "Silver"
        } else if l < 0.96 {
            "Light grey"
        } else {
            "White"
        })
        .into();
    }
    if ch < 0.05 {
        let warm = if l < 0.7 { 100.0 } else { 118.0 };
        return match h {
            x if (20.0..warm).contains(&x) => step(["Espresso", "Umber", "Taupe", "Sand", "Ivory"]),
            x if (warm..172.0).contains(&x) => step(["Dark moss", "Moss", "Sage", "Pale sage", "Mint cream"]),
            172.0..272.0 => step(["Ink", "Slate", "Steel", "Mist", "Ice"]),
            272.0..330.0 => step(["Aubergine", "Plum grey", "Mauve", "Pale mauve", "Lavender"]),
            _ => step(["Aubergine", "Plum grey", "Mauve", "Dusty pink", "Blush"]),
        };
    }
    if (28.0..88.0).contains(&h) && l < 0.56 && ch < 0.13 {
        return (if l < 0.32 {
            "Dark brown"
        } else if h < 48.0 {
            "Rust"
        } else {
            "Brown"
        })
        .into();
    }
    // A muted colour is far from the strongest one a screen can show at this lightness. The two numbers say between which lightnesses a
    // name needs no "dark" or "light".
    let (sin, cos) = h.to_radians().sin_cos();
    let most = (1..40).map(|i| i as f32 * 0.01).take_while(|k| from_lab([l, cos * k, sin * k]).1).last().unwrap_or(0.01);
    let (n, lo, hi) = if ch < most * 0.5 || (60.0..134.0).contains(&h) && ch < 0.085 {
        match h {
            0.0..28.0 => ("dusty rose", 0.46, 0.76),
            28.0..62.0 => ("clay", 0.46, 0.72),
            62.0..101.0 => {
                if l > 0.8 {
                    ("sand", 0.0, 0.9)
                } else {
                    ("tan", 0.62, 0.8)
                }
            }
            101.0..134.0 => ("olive", 0.46, 0.7),
            134.0..172.0 => ("fern", 0.46, 0.7),
            172.0..212.0 => ("dusty teal", 0.46, 0.74),
            212.0..272.0 => ("dusty blue", 0.46, 0.74),
            272.0..322.0 => ("dusty violet", 0.46, 0.72),
            _ => ("dusty pink", 0.5, 0.78),
        }
    } else {
        match h {
            0.0..16.0 => ("rose", 0.45, 0.76),
            16.0..40.0 if l < 0.4 => ("maroon", 0.3, 1.0),
            16.0..40.0 if l < 0.5 => ("brick red", 0.0, 1.0),
            16.0..46.0 if l > 0.68 => ("coral", 0.0, 0.8),
            16.0..40.0 => ("red", 0.0, 1.0),
            40.0..73.0 if l < 0.66 => ("burnt orange", 0.0, 1.0),
            40.0..73.0 => ("orange", 0.0, 0.84),
            73.0..85.0 => ("amber", 0.62, 0.86),
            85.0..101.0 => ("gold", 0.64, 0.9),
            101.0..115.0 if l < 0.7 => ("olive", 0.42, 1.0),
            101.0..115.0 => ("yellow", 0.0, 0.975),
            115.0..134.0 if l < 0.6 => ("olive green", 0.4, 1.0),
            115.0..134.0 => ("lime", 0.0, 0.92),
            134.0..154.0 => ("green", 0.5, 0.87),
            154.0..172.0 => ("emerald", 0.46, 0.84),
            172.0..212.0 if l > 0.74 => ("turquoise", 0.0, 0.87),
            172.0..212.0 => ("teal", 0.42, 1.0),
            212.0..240.0 if l < 0.42 => ("petrol", 0.28, 1.0),
            212.0..255.0 if l > 0.7 => ("sky blue", 0.0, 0.84),
            240.0..285.0 if l < 0.36 => ("navy", 0.0, 1.0),
            212.0..275.0 => ("blue", 0.38, 0.66),
            275.0..292.0 => ("indigo", 0.38, 0.64),
            292.0..312.0 => ("violet", 0.42, 0.68),
            312.0..342.0 if l < 0.55 => ("purple", 0.38, 1.0),
            312.0..342.0 => ("magenta", 0.0, 0.74),
            _ if l < 0.52 => ("raspberry", 0.38, 1.0),
            _ => ("pink", 0.0, 0.8),
        }
    };
    capital(&if l < lo - 0.14 {
        format!("deep {n}")
    } else if l < lo {
        format!("dark {n}")
    } else if l <= hi {
        n.into()
    } else if l <= hi + 0.09 {
        format!("light {n}")
    } else {
        format!("pale {n}")
    })
}
/// Nine steps from dark to light with the colour's own tone. The fifth is about its middle.
fn ramp(c: Rgb) -> Vec<Rgb> {
    let [_, a, b] = lab(c);
    [0.2f32, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.89, 0.96]
        .iter()
        .map(|l| {
            let k = (1.0 - ((l - 0.55) / 0.55).abs().powi(2)).max(0.16);
            rgb([*l, a * k, b * k])
        })
        .collect()
}

/* ---------- Finding them ---------- */

struct Bin {
    c: [f32; 3],
    n: f32,
}
/// What's known about a picture: its pixels, how much of each colour there is, and its main groups of colours with the part of the picture
/// they take up.
pub struct Seen {
    px: Px,
    bins: Vec<Bin>,
    some: Vec<([f32; 3], u16, u16)>,
    groups: Vec<([f32; 3], f32)>,
}
impl Seen {
    pub fn of(px: Px) -> Seen {
        let step = (((px.w * px.h) as f32 / 16_000.0).sqrt().ceil() as u32).max(1);
        let mut m: HashMap<(i32, i32, i32), ([f32; 3], f32)> = HashMap::new();
        let mut some = vec![];
        let mut s = Seen { px, bins: vec![], some: vec![], groups: vec![] };
        for y in (step / 2..s.px.h).step_by(step as usize) {
            for x in (step / 2..s.px.w).step_by(step as usize) {
                let Some(c) = s.one(x, y) else { continue };
                let c = lab(c);
                some.push((c, x as u16, y as u16));
                let e = m.entry(((c[0] * 26.0) as i32, (c[1] * 52.0 + 40.0) as i32, (c[2] * 52.0 + 40.0) as i32)).or_default();
                for i in 0..3 {
                    e.0[i] += c[i];
                }
                e.1 += 1.0;
            }
        }
        let mut l: Vec<_> = m.into_iter().collect();
        l.sort_by_key(|x| x.0);
        s.bins = l.into_iter().map(|(_, (c, n))| Bin { c: c.map(|v| v / n), n }).collect();
        s.some = some;
        s.groups = s.gather(32);
        s
    }
    fn one(&self, x: u32, y: u32) -> Option<Rgb> {
        let i = ((y * self.px.w + x) * 4) as usize;
        let p = self.px.px.get(i..i + 4)?;
        if p[3] < 128 {
            return None;
        }
        let k = 255.0 / p[3] as f32;
        Some([2, 1, 0].map(|j| (p[j] as f32 * k).round().min(255.0) as u8))
    }
    /// The colour at a place, from 0 to 1: the average of a small patch, so one odd pixel doesn't matter.
    pub fn at(&self, x: f32, y: f32) -> Rgb {
        let (cx, cy) = ((x * self.px.w as f32) as i32, (y * self.px.h as f32) as i32);
        let (mut s, mut n) = ([0.0f32; 3], 0.0f32);
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (px, py) = (cx + dx, cy + dy);
                if px < 0 || py < 0 || px >= self.px.w as i32 || py >= self.px.h as i32 {
                    continue;
                }
                if let Some(c) = self.one(px as u32, py as u32) {
                    for i in 0..3 {
                        s[i] += linear(c[i]);
                    }
                    n += 1.0;
                }
            }
        }
        if n == 0.0 {
            return [255, 255, 255];
        }
        s.map(|v| {
            let x = v / n;
            ((if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }) * 255.0).round() as u8
        })
    }
    /// Where in the picture a colour shows best: a calm patch of it, not a thin line or the very edge.
    fn place(&self, c: [f32; 3]) -> (f32, f32) {
        let (w, h) = (self.px.w as i32, self.px.h as i32);
        let near = |x: i32, y: i32| {
            if x < 0 || y < 0 || x >= w || y >= h { 0.25 } else { self.one(x as u32, y as u32).map_or(0.3, |p| apart(lab(p), c)) }
        };
        let least = self.some.iter().map(|s| apart(s.0, c)).fold(f32::MAX, f32::min);
        let l: Vec<_> = self.some.iter().filter(|s| apart(s.0, c) < least + 0.02).collect();
        let step = l.len().div_ceil(900).max(1);
        let d = (w.max(h) / 60).max(3);
        let best = l
            .iter()
            .step_by(step)
            .map(|(q, x, y)| {
                let (px, py) = (*x as i32, *y as i32);
                let mut sum = 0.0;
                for k in [d, d / 3, 1] {
                    for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                        sum += near(px + dx * k, py + dy * k);
                    }
                }
                let edge = if px.min(w - 1 - px) * 20 < w || py.min(h - 1 - py) * 20 < h { 0.03 } else { 0.0 };
                (apart(*q, c) * 2.0 + sum / 24.0 + edge, *x, *y)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0));
        best.map_or((0.5, 0.5), |(_, x, y)| ((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32))
    }
    /// Puts the colours into groups that look alike.
    fn gather(&self, most: usize) -> Vec<([f32; 3], f32)> {
        let Some(first) = self.bins.iter().max_by(|a, b| a.n.total_cmp(&b.n)) else { return vec![] };
        let mut mid = vec![first.c];
        let mut near: Vec<f32> = self.bins.iter().map(|b| apart(b.c, first.c)).collect();
        let mut size = vec![0.0; 1];
        while mid.len() < most {
            let Some((i, far)) =
                self.bins.iter().zip(&near).map(|(b, d)| d * d * b.n.sqrt()).enumerate().max_by(|a, b| a.1.total_cmp(&b.1))
            else {
                break;
            };
            if far < 1e-4 {
                break;
            }
            let c = self.bins[i].c;
            mid.push(c);
            for (b, d) in self.bins.iter().zip(&mut near) {
                *d = d.min(apart(b.c, c));
            }
        }
        for _ in 0..8 {
            let mut sum = vec![([0.0f32; 3], 0.0f32); mid.len()];
            for b in &self.bins {
                let i = (0..mid.len()).min_by(|x, y| apart(mid[*x], b.c).total_cmp(&apart(mid[*y], b.c))).unwrap();
                for k in 0..3 {
                    sum[i].0[k] += b.c[k] * b.n;
                }
                sum[i].1 += b.n;
            }
            size = sum.iter().map(|s| s.1).collect();
            for (m, s) in mid.iter_mut().zip(&sum) {
                if s.1 > 0.0 {
                    *m = s.0.map(|v| v / s.1);
                }
            }
        }
        let all: f32 = size.iter().sum::<f32>().max(1.0);
        mid.into_iter().zip(size).filter(|g| g.1 > 0.0).map(|(c, n)| (c, n / all)).collect()
    }
    /// The colour that's still missing the most.
    fn next(&self, have: &[[f32; 3]]) -> Option<[f32; 3]> {
        self.groups
            .iter()
            .filter_map(|g| {
                let d = have.iter().map(|h| apart(*h, g.0)).fold(1.0f32, f32::min);
                (d > 0.055).then_some((d * d * g.1.powf(0.4), g.0))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|x| self.pure(x.1))
    }
    /// Averages are a little grey, so the strongest colour nearby stands for them. Not a darker one: people name a thing after its side in
    /// the light.
    fn pure(&self, m: [f32; 3]) -> [f32; 3] {
        self.bins
            .iter()
            .filter(|b| apart(b.c, m) < 0.085 && b.c[0] > m[0] - 0.012)
            .max_by(|a, b| {
                let s = |b: &Bin| b.n.sqrt() * (0.05 + b.c[1].hypot(b.c[2]));
                s(a).total_cmp(&s(b))
            })
            .map_or(m, |b| b.c)
    }
    /// The n colours that say the most about it, from dark to light. The two groups whose loss would be noticed the least become one, until
    /// there are n left. A small but special colour stays longer than its size says.
    pub fn palette(&self, n: usize) -> Vec<Swatch> {
        let mut l: Vec<_> = self.groups.iter().filter(|g| g.1 > 0.0012).copied().collect();
        let heavy = |x: f32| x.powf(0.36);
        while l.len() > n.max(1) {
            let mut best = (f32::MAX, 0, 0);
            for i in 0..l.len() {
                for j in i + 1..l.len() {
                    let (a, b) = (heavy(l[i].1), heavy(l[j].1));
                    let cost = a * b / (a + b) * apart(l[i].0, l[j].0).powi(2);
                    if cost < best.0 {
                        best = (cost, i, j);
                    }
                }
            }
            let (_, i, j) = best;
            let b = l.swap_remove(j);
            let a = &mut l[i];
            let all = a.1 + b.1;
            for k in 0..3 {
                a.0[k] = (a.0[k] * a.1 + b.0[k] * b.1) / all;
            }
            a.1 = all;
        }
        l.sort_by(|a, b| b.1.total_cmp(&a.1));
        let mut out: Vec<([f32; 3], Swatch)> = vec![];
        let mut want: std::collections::VecDeque<[f32; 3]> = l.iter().map(|g| self.pure(g.0)).collect();
        loop {
            let c = match want.pop_front() {
                Some(c) => c,
                None if out.len() < n => match self.next(&out.iter().map(|o| o.0).collect::<Vec<_>>()) {
                    Some(c) => c,
                    None => break,
                },
                None => break,
            };
            if out.iter().any(|o| apart(o.0, c) < 0.05) {
                if want.is_empty() && out.len() >= n {
                    break;
                }
                if want.is_empty() && self.next(&out.iter().map(|o| o.0).collect::<Vec<_>>()).is_none_or(|x| x == c) {
                    break;
                }
                continue;
            }
            let at = self.place(c);
            out.push((c, Swatch { c: self.at(at.0, at.1), at: Some(at) }));
        }
        let mut out: Vec<Swatch> = out.into_iter().map(|o| o.1).collect();
        out.sort_by(|a, b| light(a.c).total_cmp(&light(b.c)));
        out.dedup_by(|a, b| a.c == b.c);
        out
    }
}
/// For tests: the colours of a picture file, as a picture.
#[cfg(debug_assertions)]
pub fn try_out(from: &str, to: &str, n: usize) {
    let Some(p) = pixels(&Src::File(from.into(), 0), 1280) else { return eprintln!("can't read {from}") };
    let t = std::time::Instant::now();
    let s = Seen::of(p);
    let l = s.palette(n);
    let took = t.elapsed().as_millis();
    println!("{} ms  {}", took, l.iter().map(|s| format!("{} {}", hex(s.c), name(s.c))).collect::<Vec<_>>().join(", "));
    let _ = std::fs::write(to, png(&strip(&l.iter().map(|s| s.c).collect::<Vec<_>>())).unwrap_or_default());
}

/* ---------- Files ---------- */

/// A swatch file, which Photoshop, Illustrator and InDesign can load.
pub fn ase(title: &str, l: &[(String, Rgb)]) -> Vec<u8> {
    let text = |s: &str| {
        let u: Vec<u16> = s.encode_utf16().chain([0]).collect();
        let mut o = (u.len() as u16).to_be_bytes().to_vec();
        for c in u {
            o.extend(c.to_be_bytes());
        }
        o
    };
    let mut out = b"ASEF\0\x01\0\0".to_vec();
    out.extend((l.len() as u32 + 2).to_be_bytes());
    let mut block = |kind: u16, body: Vec<u8>| {
        out.extend(kind.to_be_bytes());
        out.extend((body.len() as u32).to_be_bytes());
        out.extend(body);
    };
    block(0xc001, text(title));
    for (n, c) in l {
        let mut b = text(n);
        b.extend(b"RGB ");
        for v in c {
            b.extend((*v as f32 / 255.0).to_be_bytes());
        }
        b.extend(2u16.to_be_bytes());
        block(1, b);
    }
    block(0xc002, vec![]);
    out
}
/// The colours next to each other, as a picture.
fn strip(l: &[Rgb]) -> Px {
    let (w, h, rad) = (1280u32, 240u32, 28.0f32);
    let mut px = vec![0u8; (w * h * 4) as usize];
    let n = l.len().max(1) as u32;
    for y in 0..h {
        for x in 0..w {
            let c = l[(x * n / w).min(n - 1) as usize];
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            let dx = (rad - fx).max(fx - (w as f32 - rad)).max(0.0);
            let dy = (rad - fy).max(fy - (h as f32 - rad)).max(0.0);
            let a = (rad - (dx * dx + dy * dy).sqrt() + 0.5).within(0.0, 1.0);
            let i = ((y * w + x) * 4) as usize;
            for k in 0..3 {
                px[i + k] = (c[2 - k] as f32 * a).round() as u8;
            }
            px[i + 3] = (a * 255.0).round() as u8;
        }
    }
    Px { px, w, h }
}

/* ---------- The page ---------- */

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Swatch {
    pub c: Rgb,
    /// Where it is in the picture, from 0 to 1.
    pub at: Option<(f32, f32)>,
}
impl App {
    /// The colours of one picture, or the page to choose one.
    pub fn open_colours(&mut self, path: Option<&str>) {
        match path {
            Some(p) => {
                let p = p.replace('\\', "/");
                let src = if Path::new(&p).is_absolute() { Src::File(p.clone().into(), 0) } else { self.file_src(&p) };
                self.colours_of(src, stem(&p), p.clone());
            }
            None => {
                self.look_at_media();
                self.page(Shelf::default());
            }
        }
    }
    pub fn colours_of(&mut self, src: Src, title: &str, from: String) {
        let p = Colours { src: Some(src), title: title.into(), from, ..Default::default() };
        self.page(p);
    }
    pub fn open_palette(&mut self, i: usize) {
        let Some(s) = self.s.palettes.get(i).cloned() else { return };
        let list: Vec<Swatch> =
            s.colours.iter().enumerate().filter_map(|(i, c)| Some(Swatch { c: parse(c)?, at: s.places.get(i).copied() })).collect();
        let full = self.picture_path(&s.from);
        let src = (!s.from.is_empty() && full.is_file())
            .then(|| if Path::new(&s.from).is_absolute() { Src::File(full, 0) } else { self.file_src(&s.from) });
        self.page(Colours { src, title: s.name, from: s.from, list, ..Default::default() });
    }
    /// Says that something is on the clipboard now.
    pub fn copy_text(&mut self, t: &str, said: &str) {
        self.os.copy(t);
        self.sound(Sound::Saved);
        self.toasts.hurry(self.t);
        self.toasts.with("copy", format!("Copied {said}."), Act::None);
    }
}
/// The page to begin with: the palettes you kept, and pictures to take colours from.
#[derive(Default)]
struct Shelf {
    pictures: Vec<(String, Src)>,
    body: Body,
    begun: bool,
    seen: u64,
}
impl Shelf {
    fn fill(&mut self, a: &App) {
        let mut l: Vec<(i64, String)> = a.v.pictures().filter(|f| ext(&f.path) != "svg").map(|f| (f.time, f.path.clone())).collect();
        for al in &a.media.albums {
            if al.id == "pictures" || al.id == "renders" || al.id == "screenshots" {
                l.extend(al.list.iter().filter(|o| !o.film).take(60).map(|o| (o.time, o.text())));
            }
        }
        l.sort_by(|a, b| b.cmp(a));
        l.dedup_by(|a, b| a.1 == b.1);
        self.pictures = l
            .into_iter()
            .take(36)
            .map(|(_, p)| {
                let s = if Path::new(&p).is_absolute() { Src::File((&p).into(), 0) } else { a.file_src(&p) };
                (p, s)
            })
            .collect();
        self.seen = a.media.albums.iter().map(|x| x.list.len() as u64).sum();
    }
}
impl View for Shelf {
    fn name(&self) -> &'static str {
        "colours"
    }
    fn changed(&mut self, a: &mut App) {
        self.fill(a);
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Open")];
        if (0..a.s.palettes.len()).any(|i| a.ui.focus == id(("kept palette", i))) {
            l.push((Cap::Options, "Options"));
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("ribbons", "Colours".into(), Some(8)))
    }
    fn dropped(&mut self, a: &mut App, l: &[String]) -> bool {
        let Some(p) = l.iter().find(|p| is_picture(&p.replace('\\', "/"))) else { return false };
        let p = p.clone();
        a.open_colours(Some(&p));
        true
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.fill(a);
            a.ui.want = Some(if a.s.palettes.is_empty() { id("colours own") } else { id(("kept palette", 0usize)) });
        }
        if a.media.albums.iter().map(|x| x.list.len() as u64).sum::<u64>() != self.seen {
            self.fill(a);
        }
        a.ui.fallback = id("colours own");
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let y = a.page_head("Colours", "", vec![]);
        let wide = w - edge * 2.0;
        let gap = 14.0 * u;
        let kept = a.s.palettes.clone();
        let cols = ((wide + gap) / (a.m(230.0, 340.0) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let ch = a.m(92.0, 124.0);
        let cols2 = ((wide + gap) / (a.m(140.0, 190.0) + gap)).floor().max(2.0) as usize;
        let cw2 = (wide - gap * (cols2 - 1) as f32) / cols2 as f32;
        let ch2 = cw2 * 0.68;
        let hs = a.m(14.0, 20.0);
        let head = hs * 1.33 + 14.0 * u;
        let n2 = self.pictures.len() + 2;
        let all = if kept.is_empty() { 0.0 } else { head + kept.len().div_ceil(cols) as f32 * (ch + gap) + 22.0 * u }
            + head
            + n2.div_ceil(cols2) as f32 * (ch2 + gap)
            + 110.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let mut top = 2.0 * u;
        let mut row = 3;
        if !kept.is_empty() {
            a.g.text("Kept", edge, y + top - at, font(hs).weight(600), wide, white(1.0));
            top += head;
            for (i, s) in kept.iter().enumerate() {
                let b = r(edge + (i % cols) as f32 * (cw + gap), y + top - at + (i / cols) as f32 * (ch + gap), cw, ch);
                a.ui.row = row + (i / cols) as u32;
                let key = id(("kept palette", i));
                self.body.at(key, b.y - y + at - 60.0 * u, b.bottom() - y + at);
                {
                    let q = a.ui.put(&a.g, key, b, act(move |a| a.open_palette(i)));
                    q.alt = act(move |a| {
                        let at = a.options_place(false);
                        let mut o = Options::new("", at);
                        o.add("copy", "Copy the codes", move |a| {
                            if let Some(s) = a.s.palettes.get(i) {
                                let t = s.colours.join(", ");
                                a.copy_text(&t, "all of them");
                            }
                        });
                        o.add("trash-2", "Take it away", move |a| {
                            if i < a.s.palettes.len() {
                                let s = a.s.palettes.remove(i);
                                a.s.dirty = true;
                                a.sound(Sound::Untick);
                                a.undo_with(format!("{} is back.", s.name), move |a| {
                                    a.s.palettes.insert(i.min(a.s.palettes.len()), s.clone());
                                    a.s.dirty = true;
                                    true
                                });
                                a.toasts.with("undo-2", "Gone. Ctrl+Z brings it back.", act(|a| a.undo()));
                            }
                        });
                        a.open(o);
                    });
                }
                a.draw_palette_card(key, b, &s.name, &s.colours);
            }
            row += kept.len().div_ceil(cols) as u32;
            top += kept.len().div_ceil(cols) as f32 * (ch + gap) + 22.0 * u;
        }
        a.g.text("Take them from a picture", edge, y + top - at, font(hs).weight(600), wide, white(1.0));
        top += head;
        for i in 0..n2 {
            let b = r(edge + (i % cols2) as f32 * (cw2 + gap), y + top - at + (i / cols2) as f32 * (ch2 + gap), cw2, ch2);
            a.ui.row = row + (i / cols2) as u32;
            let key = match i {
                0 => id("colours own"),
                1 => id("colours paste"),
                _ => id(("colours of", i)),
            };
            self.body.at(key, b.y - y + at - 60.0 * u, b.bottom() - y + at);
            let act_ = match i {
                0 => act(|a| {
                    let l = a.choose_pictures("Choose a picture", false);
                    if let Some(p) = l.first() {
                        let p = p.clone();
                        a.open_colours(Some(&p));
                    }
                }),
                1 => act(|a| a.colours_paste()),
                _ => {
                    let p = self.pictures[i - 2].0.clone();
                    act(move |a| a.open_colours(Some(&p)))
                }
            };
            a.ui.put(&a.g, key, b, act_);
            if b.y > h || b.bottom() < y - 30.0 * u {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let rad = 14.0 * u;
            if i < 2 {
                a.g.glass(b, rad, mix(GLASS, GLASS_HOT, hot), 0.12 + 0.2 * hot);
                let s = a.m(20.0, 28.0);
                a.g.icon(if i == 0 { "monitor-up" } else { "clipboard-paste" }, b.cx() - s / 2.0, b.cy() - s * 0.95, s, 1.8, white(0.95));
                let t = a.m(12.0, 15.5);
                a.g.text(
                    if i == 0 { "From this computer" } else { "Paste" },
                    b.x,
                    b.cy() + s * 0.35,
                    font(t).weight(500).centre(),
                    b.w,
                    white(0.95),
                );
            } else {
                let s = self.pictures[i - 2].1.clone();
                a.g.block(b, rad, white(0.05));
                a.art(&s, Size::Tile, b, rad, (0.5, 0.35));
                if hot > 0.0 {
                    a.g.frame(b.grow(-0.5), rad, 1.0, white(0.35 * hot));
                }
            }
            a.ring(key, b, rad);
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.ctrl && p.key == Key::Char('v') {
            a.colours_paste();
            return true;
        }
        if p.ctrl || p.alt {
            return false;
        }
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 130.0 * a.u);
    }
}
impl App {
    pub fn colours_paste(&mut self) {
        match self.os.paste_picture() {
            Some(b) => {
                let n = self.t.to_bits();
                self.colours_of(Src::Shot(Shot(n, std::sync::Arc::new(b))), "Pasted picture", String::new());
            }
            None => {
                self.sound(Sound::Problem);
                self.toasts.problem("There's no picture on the clipboard. Copy one first.");
            }
        }
    }
    /// A kept palette: its colours side by side, and its name below them.
    pub fn draw_palette_card(&mut self, key: u64, b: R, name: &str, l: &[String]) {
        let u = self.u;
        let rad = 14.0 * u;
        let hot = self.ui.ease(key ^ 3, (self.ui.hot(key) || self.ui.lit(key)) as u8 as f32, 0.15);
        self.g.glass(b, rad, mix(GLASS, GLASS_HOT, hot), 0.12 + 0.2 * hot);
        let s = self.m(12.0, 15.5);
        let p = 10.0 * u;
        let foot = s * 1.33 + 9.0 * u;
        let q = r(b.x + p, b.y + p, b.w - p * 2.0, b.h - p * 2.0 - foot);
        let n = l.len().max(1) as f32;
        let gap = 4.0 * u;
        let cw = (q.w - gap * (n - 1.0)) / n;
        for (i, c) in l.iter().enumerate() {
            self.g.block(r(q.x + i as f32 * (cw + gap), q.y, cw, q.h), 7.0 * u, paint_of(parse(c).unwrap_or([128, 128, 128])));
        }
        self.g.text(name, q.x + 2.0 * u, q.bottom() + 8.0 * u, font(s).weight(500), q.w, white(0.95));
        self.ring(key, b, rad);
    }
}

#[derive(Default)]
pub struct Colours {
    src: Option<Src>,
    title: String,
    /// The picture's path, if it has one.
    from: String,
    seen: Option<Rc<Seen>>,
    door: Option<mpsc::Receiver<Option<Seen>>>,
    bad: bool,
    list: Vec<Swatch>,
    at: usize,
    held: Option<usize>,
    place: R,
    body: Body,
    begun: bool,
    came: f64,
}
fn swatch_id(i: usize) -> u64 {
    id(("swatch", i))
}
impl Colours {
    fn codes(&self) -> Vec<(&'static str, String, String)> {
        let c = self.list.get(self.at).map_or([0; 3], |s| s.c);
        let (h, s, l) = hsl(c);
        let k = cmyk(c);
        vec![
            ("HEX", hex(c), hex(c)),
            ("RGB", format!("{}, {}, {}", c[0], c[1], c[2]), format!("rgb({}, {}, {})", c[0], c[1], c[2])),
            ("HSL", format!("{h}°, {s}%, {l}%"), format!("hsl({h}, {s}%, {l}%)")),
            ("CMYK, roughly", format!("{}, {}, {}, {}", k[0], k[1], k[2], k[3]), format!("{}, {}, {}, {}", k[0], k[1], k[2], k[3])),
        ]
    }
    /// What they're called. The second one of the same name gets a number.
    fn names(&self) -> Vec<String> {
        let mut l: Vec<String> = vec![];
        for s in &self.list {
            let n = name(s.c);
            let k = l.iter().filter(|x| **x == n || x.strip_prefix(&n).is_some_and(|r| r.trim().parse::<u8>().is_ok())).count();
            l.push(if k == 0 { n } else { format!("{n} {}", k + 1) });
        }
        l
    }
    fn hexes(&self) -> Vec<String> {
        self.list.iter().map(|s| hex(s.c)).collect()
    }
    fn kept(&self, a: &App) -> Option<usize> {
        let l = self.hexes();
        a.s.palettes.iter().position(|p| p.colours == l)
    }
    fn keep(&mut self, a: &mut App) {
        if self.list.is_empty() {
            return a.sound(Sound::End);
        }
        if let Some(i) = self.kept(a) {
            a.s.palettes.remove(i);
            a.sound(Sound::Untick);
        } else {
            a.s.palettes.insert(
                0,
                Saved {
                    name: self.title.clone(),
                    colours: self.hexes(),
                    places: self.list.iter().filter_map(|s| s.at).collect(),
                    from: self.from.clone(),
                    at: a.now,
                },
            );
            a.s.palettes.truncate(60);
            a.s.add("palettes");
            a.sound(Sound::Tick);
            a.toasts.with("star", "Kept. You find it again under Colours.", Act::None);
            a.check_trophies();
        }
        a.s.dirty = true;
        a.renew_info();
    }
    fn to_note(&mut self, a: &mut App) {
        if self.list.is_empty() {
            return a.sound(Sound::End);
        }
        let (l, names, title) = (self.list.iter().map(|s| s.c).collect::<Vec<_>>(), self.names(), self.title.clone());
        let notes = a.facts.recent.clone();
        a.note_box("Which note do they go into?", notes, None, move |a: &mut App, n: &str| {
            let since = a.undos.len();
            let Some(b) = png(&strip(&l)) else { return };
            let Some(p) = a.put_in(&b, &format!("Colours of {title}.png"), stem(n)) else { return };
            let codes: Vec<String> = l.iter().zip(&names).map(|(c, n)| format!("`{}` {n}", hex(*c))).collect();
            let line = format!("![[{}]]\n{}", last(&p), codes.join(" · "));
            if !a.change(n, "", |t| Some(crate::change::under_notes(t, &line))) {
                return;
            }
            a.as_one(since, "The colours are out of the note again.");
            a.v.refresh();
            a.sound(Sound::Saved);
            let q = n.to_string();
            a.toasts.with("palette", format!("They're in {} now.", stem(n)), act(move |a| a.open_note(&q, None)));
        });
    }
    fn menu(&mut self, a: &mut App) {
        let at = a.options_place(false);
        let at = if at.h > a.g.h * 0.4 { r(at.x + 14.0 * a.u, at.bottom() - 62.0 * a.u, at.w, 1.0) } else { at };
        let mut o = Options::new("", at);
        let l = self.hexes();
        let l2 = l.join(", ");
        if let Some(c) = self.list.get(self.at).map(|s| s.c) {
            o.add("blend", "What goes with it…", move |a| a.open_wheel(Some(c)));
        }
        o.add("copy", "Copy all codes", move |a| a.copy_text(&l2, "all of them"));
        let css: String = self
            .list
            .iter()
            .zip(self.names())
            .map(|(s, n)| format!("--{}: {};\n", n.to_lowercase().replace(' ', "-"), hex(s.c).to_lowercase()))
            .collect();
        o.add("file-text", "Copy as CSS", move |a| a.copy_text(&css, "them as CSS"));
        let (t, named) = (self.title.clone(), self.names().into_iter().zip(self.list.iter().map(|s| s.c)).collect::<Vec<_>>());
        o.add("swatch-book", "Swatch file for Photoshop…", move |a| {
            let b = ase(&t, &named);
            if let Some(p) = a.put_in(&b, &format!("{t}.ase"), "Colours") {
                a.v.refresh();
                a.sound(Sound::Saved);
                let full = a.v.full(&p);
                a.os.reveal(Path::new(&full));
                a.toasts.with("swatch-book", "Saved. Photoshop, Illustrator and InDesign can load it.", Act::None);
            }
        });
        o.gap();
        if self.list.len() > 2 {
            let i = self.at;
            o.add("minus", "Leave this colour out", move |a| {
                a.with_view::<Colours, _>(|v, a| v.less(a, i));
            });
        }
        if self.seen.is_some() {
            o.add("rotate-ccw", "Find them again", |a| {
                a.with_view::<Colours, _>(|v, a| {
                    let n = v.list.len().max(3);
                    if let Some(s) = &v.seen {
                        v.list = s.palette(n);
                        v.at = 0;
                        v.came = a.t;
                        a.ui.want = Some(swatch_id(0));
                        a.sound(Sound::Choose);
                    }
                });
            });
        }
        a.open(o);
    }
    fn less(&mut self, a: &mut App, i: usize) {
        if self.list.len() <= 2 || i >= self.list.len() {
            return a.sound(Sound::End);
        }
        self.list.remove(i);
        self.at = self.at.min(self.list.len() - 1);
        if (0..9).any(|k| a.ui.focus == swatch_id(k)) {
            a.ui.want = Some(swatch_id(self.at));
        }
        a.sound(Sound::Untick);
    }
    fn more(&mut self, a: &mut App) {
        let Some(s) = &self.seen else { return a.sound(Sound::End) };
        if self.list.len() >= 8 {
            return a.sound(Sound::End);
        }
        let have: Vec<[f32; 3]> = self.list.iter().map(|x| lab(x.c)).collect();
        let Some(c) = s.next(&have) else { return a.sound(Sound::End) };
        let at = s.place(c);
        let new = Swatch { c: s.at(at.0, at.1), at: Some(at) };
        let i = self.list.iter().position(|x| light(x.c) > light(new.c)).unwrap_or(self.list.len());
        self.list.insert(i, new);
        self.at = i;
        if (0..9).any(|k| a.ui.focus == swatch_id(k)) {
            a.ui.want = Some(swatch_id(i));
        }
        a.sound(Sound::Tick);
    }
}
impl View for Colours {
    fn name(&self) -> &'static str {
        "palette"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        self.src.clone().or(Some(Src::Paint("ribbons", "Colours".into(), Some(8))))
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.5, ..PAGE_LOOK }
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Copy"), (Cap::Tick, if self.kept(a).is_some() { "Take away" } else { "Keep" })];
        if a.pad.is_none() {
            l.extend([(Cap::Text("+"), ""), (Cap::Text("−"), "More or fewer")]);
        }
        l.extend([(Cap::Options, "Options"), (Cap::Back, "Back")]);
        l
    }
    fn dropped(&mut self, a: &mut App, l: &[String]) -> bool {
        let Some(p) = l.iter().find(|p| is_picture(&p.replace('\\', "/"))) else { return false };
        let p = p.clone();
        a.open_colours(Some(&p));
        true
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(if self.list.is_empty() { id("page back") } else { swatch_id(0) });
            self.came = a.t;
            if let Some(s) = self.src.clone() {
                let (tx, rx) = mpsc::channel();
                let wake = a.wake.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(pixels(&s, 1280).map(Seen::of));
                    wake();
                });
                self.door = Some(rx);
            } else if self.list.is_empty() {
                self.bad = true;
            }
        }
        if let Some(d) = &self.door {
            match d.try_recv() {
                Ok(s) => {
                    self.door = None;
                    match s {
                        Some(s) => {
                            if self.list.is_empty() {
                                self.list = s.palette(5);
                                self.came = a.t;
                                if a.ui.focus == id("page back") {
                                    a.ui.want = Some(swatch_id(0));
                                }
                            }
                            self.bad = self.list.is_empty();
                            self.seen = Some(Rc::new(s));
                        }
                        None => self.bad = self.list.is_empty(),
                    }
                }
                Err(mpsc::TryRecvError::Empty) => a.ui.moving = true,
                _ => self.door = None,
            }
        }
        a.ui.fallback = if self.list.is_empty() { id("page back") } else { swatch_id(self.at.min(self.list.len() - 1)) };
        if let Some(i) = (0..self.list.len()).find(|i| a.ui.focus == swatch_id(*i)) {
            self.at = i;
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let kept = self.kept(a).is_some();
        let y = a.page_head(
            "Colours",
            &self.title.clone(),
            if self.list.is_empty() {
                vec![(Some("images"), "Another picture".into(), Act::Tell(1))]
            } else {
                vec![
                    (Some("images"), "Another picture".into(), Act::Tell(1)),
                    (Some("star"), if kept { "Kept" } else { "Keep" }.into(), Act::Tell(2)),
                    (Some("file-plus"), "Put in a note…".into(), Act::Tell(3)),
                ]
            },
        );
        if self.bad {
            a.g.text("This picture can't be opened here.", edge, y + 12.0 * u, font(a.m(15.0, 21.0)), w - edge * 2.0, QUIET);
            let l = vec![(Cap::Back, "Back")];
            if a.top_view_is_drawn() {
                a.draw_hints(&l);
            }
            return;
        }
        let two = w / u > 1240.0;
        let gap = 48.0 * u;
        let lw = if two { (w - edge * 2.0 - gap) * 0.62 } else { w - edge * 2.0 };
        let rw = if two { w - edge * 2.0 - gap - lw } else { lw };
        let sh = a.m(78.0, 112.0);
        let bare = self.src.as_ref().is_none_or(|s| a.pics.failed(s, Size::Whole));
        // No picture: the colours get its place.
        let ph = if two {
            h - y - 78.0 * u - sh - 22.0 * u
        } else if bare {
            0.0
        } else {
            h * 0.36
        };
        let dh = self.details_height(a);
        let all = if two { (h - y).max(dh + 90.0 * u) } else { ph + 22.0 * u + sh + 34.0 * u + dh + 110.0 * u };
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let y0 = y - at;
        // The picture and its markers.
        if let Some(src) = self.src.clone() {
            let room = r(edge, y0, lw, ph);
            if let Some(p) = a.pics.get(&src, Size::Whole) {
                let s = (room.w / p.w).min(room.h / p.h);
                let b = r(room.x + (room.w - p.w * s) / 2.0, room.y + (room.h - p.h * s) / 2.0, p.w * s, p.h * s);
                a.g.shadow(b, 30.0 * u, 0.4);
                a.g.part(&p, b, 14.0 * u, 1.0, b);
                self.place = b;
            } else if a.pics.failed(&src, Size::Whole) {
                self.place = R::default();
            } else {
                a.ui.moving = true;
            }
        }
        let b = self.place;
        if b.w > 1.0 {
            let key = id("colours picture");
            a.ui.row = 1;
            a.ui.put(&a.g, key, b, Act::None).mouse_only = true;
            let come = a.ui.since(self.came, 0.05, 0.5);
            for pass in 0..2 {
                for (i, s) in self.list.iter().enumerate() {
                    let Some((px, py)) = s.at else { continue };
                    let on = i == self.at;
                    if on != (pass == 1) {
                        continue;
                    }
                    let k = a.ui.ease(
                        id(("marker", i)),
                        if self.held == Some(i) {
                            1.25
                        } else if on {
                            1.0
                        } else {
                            0.72
                        },
                        0.16,
                    ) * spring((come * 1.6 - i as f32 * 0.08).within(0.0, 1.0));
                    let d = a.m(17.0, 21.0) * k;
                    let (cx, cy) = (b.x + b.w * px, b.y + b.h * py);
                    a.g.dot(cx, cy + 1.5 * u, d + 4.5 * u, night(0.28));
                    a.g.dot(cx, cy, d, white(1.0));
                    a.g.dot(cx, cy, d - 3.2 * u.max(0.8 * a.dpi), paint_of(s.c));
                }
            }
        }
        // The colours themselves.
        let sy = if two { y + ph + 22.0 * u } else { y0 + ph + 22.0 * u };
        let (sy, sh) = if bare && two { (y + 8.0 * u, ph + sh + 14.0 * u) } else { (sy, sh) };
        let tall = bare && two;
        let bd = a.m(34.0, 44.0);
        let sw = lw - bd - 14.0 * u;
        let n = self.list.len();
        let g = 10.0 * u;
        let cw = (sw - g * (n.max(1) - 1) as f32) / n.max(1) as f32;
        let come = a.ui.since(self.came, 0.0, 0.6);
        for i in 0..n {
            let s = self.list[i];
            let key = swatch_id(i);
            let up = a.ui.ease(key ^ 9, (i == self.at) as u8 as f32, 0.2);
            let f = glide((come * 1.7 - i as f32 * 0.09).within(0.0, 1.0));
            let b = r(edge + i as f32 * (cw + g), sy - 7.0 * u * up + (1.0 - f) * 26.0 * u, cw, sh + 7.0 * u * up);
            a.ui.row = 3;
            self.body.at(key, sy - y0 - if two { 1e5 } else { 60.0 * u }, sy - y0 + sh);
            {
                let q = a.ui.put(&a.g, key, b, Act::Tell(100 + i as u32));
                q.first = i == self.at;
                q.alt = Act::Tell(4);
            }
            a.g.save();
            a.g.fade(f);
            let rad = 14.0 * u;
            a.g.block(b, rad, paint_of(s.c));
            a.g.frame(b.grow(-0.5), rad, 1.0, white(0.14));
            let ink = ink_on(s.c);
            let t = font(a.m(11.5, 16.0)).weight(600).digits();
            if cw > a.g.wide("#MMMMMM", t) * 0.86 {
                a.g.text(&hex(s.c), b.x + 13.0 * u, b.bottom() - 13.0 * u - t.size * 1.33, t, cw - 18.0 * u, ink);
                if tall {
                    let n = a.g.words(&name(s.c), font(a.m(14.0, 19.0)).weight(600), cw - 22.0 * u);
                    a.g.say(&n, b.x + 13.0 * u, b.bottom() - 18.0 * u - t.size * 1.33 - n.h, ink);
                }
            }
            a.g.restore();
            a.ring(key, b, rad);
        }
        for (i, icon, on, tell) in [(0usize, "plus", n < 8 && self.seen.is_some(), 5u32), (1, "minus", n > 2, 6)] {
            if n == 0 {
                break;
            }
            let b = r(
                edge + lw - bd,
                if tall {
                    sy + sh - bd * (2 - i) as f32 - 10.0 * u * (1 - i) as f32
                } else {
                    sy + i as f32 * (sh - bd * 2.0).max(0.0) + i as f32 * bd
                },
                bd,
                bd,
            );
            let key = id(("colours how many", i));
            a.ui.row = 3;
            a.ui.put(&a.g, key, b, Act::Tell(tell)).mouse_only = i == 1;
            let hot = a.ui.hot(key) || a.ui.lit(key);
            a.g.block(b, bd, white(if hot && on { 0.26 } else { 0.13 }));
            let s = bd * 0.44;
            a.g.icon(icon, b.cx() - s / 2.0, b.cy() - s / 2.0, s, 2.0, white(if on { 0.95 } else { 0.3 }));
            a.ring(key, b, bd / 2.0);
        }
        if n > 0 {
            let (dx, dy) = if two { (edge + lw + gap, y0) } else { (edge, sy + sh + 34.0 * u) };
            self.details(a, dx, dy, rw, -y0);
        } else if self.door.is_some() {
            a.g.text("Looking at the picture…", edge, sy + sh * 0.3, font(a.m(13.0, 17.0)).centre(), lw, QUIET);
        }
        let l = self.hints(a);
        self.body.end(a, &l);
        // A magnifier while you move a marker.
        if let (Some(i), Some(src)) = (self.held, self.src.clone())
            && let Some(s) = self.list.get(i).copied()
            && let Some((px, py)) = s.at
            && let Some(p) = a.pics.get(&src, Size::Whole)
        {
            let d = a.m(120.0, 168.0);
            let (cx, cy) = (b.x + b.w * px, b.y + b.h * py);
            let up = cy - d * 0.78 > y;
            let q = r((cx - d / 2.0).within(8.0, w - d - 8.0), if up { cy - d * 1.28 } else { cy + d * 0.28 }, d, d);
            let z = 7.0;
            a.g.shadow(q, 26.0 * u, 0.6);
            a.g.dot(q.cx(), q.cy(), d / 2.0 + 4.0 * u, white(1.0));
            a.g.part(&p, q, d / 2.0, 1.0, r(q.cx() - b.w * px * z, q.cy() - b.h * py * z, b.w * z, b.h * z));
            let e = 9.0 * u;
            a.g.ring(q.cx(), q.cy(), e, 2.0 * u, white(1.0));
            a.g.ring(q.cx(), q.cy(), e + 1.6 * u, 1.0 * u, night(0.6));
            let t = font(a.m(12.0, 15.0)).weight(600).digits();
            let tw = a.g.wide(&hex(s.c), t);
            let c = r(
                q.cx() - tw / 2.0 - 12.0 * u,
                if up { q.y - t.size * 2.1 } else { q.bottom() + t.size * 0.6 },
                tw + 24.0 * u,
                t.size * 1.7,
            );
            a.g.block(c, c.h, paint_of(s.c));
            a.g.text(&hex(s.c), c.x + 12.0 * u, c.cy() - t.size * 0.665, t, tw + 4.0, ink_on(s.c));
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => {
                a.close(true);
                a.settle();
                if a.top_view().is_none_or(|v| v.name() != "colours") {
                    a.open_colours(None);
                }
            }
            2 => self.keep(a),
            3 => self.to_note(a),
            4 => {
                if !a.ui.keys
                    && let Some(i) = (0..self.list.len()).find(|i| a.ui.hot(swatch_id(*i)))
                {
                    self.at = i;
                }
                self.menu(a);
            }
            5 => self.more(a),
            6 => {
                let i = self.at;
                self.less(a, i);
            }
            100..110 => {
                self.at = n as usize - 100;
                if let Some(s) = self.list.get(self.at) {
                    let h = hex(s.c);
                    a.copy_text(&h, &h);
                }
            }
            200..210 => {
                if let Some((_, _, c)) = self.codes().get(n as usize - 200).cloned() {
                    a.copy_text(&c, &c);
                }
            }
            300..320 => {
                if let Some(s) = self.list.get(self.at)
                    && let Some(c) = ramp(s.c).get(n as usize - 300)
                {
                    let h = hex(*c);
                    a.copy_text(&h, &h);
                }
            }
            _ => {}
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.ctrl && p.key == Key::Char('c') {
            let l = self.hexes().join(", ");
            if !l.is_empty() {
                a.copy_text(&l, "all of them");
            }
            return true;
        }
        if p.ctrl && p.key == Key::Char('v') {
            a.colours_paste();
            return true;
        }
        if !p.plain() {
            return false;
        }
        let detail = (0..4usize).any(|i| a.ui.focus == id(("code", i))) || a.ui.focus == id(("ramp", 0usize));
        match p.key {
            Key::Char('x') if !p.again => self.keep(a),
            Key::Char('+' | '=') => self.more(a),
            Key::Char('-' | '−') | Key::Delete if !p.again => {
                let i = self.at;
                self.less(a, i);
            }
            Key::Left if detail && !self.list.is_empty() => {
                a.ui.set(swatch_id(self.at));
                a.sound(Sound::Move);
            }
            Key::Char('o') if !p.again && !self.list.is_empty() => self.menu(a),
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0 * a.u);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let b = self.place;
        match m {
            Mouse::Down(x, y) => {
                if b.w < 1.0 || a.ui.under(x, y).is_none_or(|s| s.id != id("colours picture")) {
                    return false;
                }
                let near = (0..self.list.len())
                    .filter_map(|i| {
                        let (px, py) = self.list[i].at?;
                        Some((i, (b.x + b.w * px - x).hypot(b.y + b.h * py - y)))
                    })
                    .min_by(|p, q| p.1.total_cmp(&q.1));
                match near {
                    Some((i, d)) if d < 34.0 * a.u.max(a.dpi * 0.8) => {
                        self.held = Some(i);
                        self.at = i;
                    }
                    _ if self.seen.is_some() && self.at < self.list.len() => {
                        self.held = Some(self.at);
                        self.pull(x, y);
                    }
                    _ => return false,
                }
                a.sound(Sound::Move);
                true
            }
            Mouse::Move(x, y) => {
                if self.held.is_none() {
                    return false;
                }
                self.pull(x, y);
                true
            }
            Mouse::Up(..) => {
                if self.held.take().is_none() {
                    return false;
                }
                a.sound(Sound::Choose);
                true
            }
        }
    }
}
impl Colours {
    /// The marker you hold goes here, and takes the colour that's there.
    fn pull(&mut self, x: f32, y: f32) {
        let b = self.place;
        let Some(i) = self.held else { return };
        let at = (((x - b.x) / b.w).within(0.0, 0.9999), ((y - b.y) / b.h).within(0.0, 0.9999));
        if let (Some(seen), Some(s)) = (&self.seen, self.list.get_mut(i)) {
            s.at = Some(at);
            s.c = seen.at(at.0, at.1);
        }
    }
    fn details_height(&self, a: &App) -> f32 {
        let u = a.u;
        let head = a.m(13.0, 17.0) * 1.33 + 12.0 * u;
        a.m(96.0, 138.0)
            + 14.0 * u
            + 4.0 * (a.m(36.0, 46.0) + 7.0 * u)
            + 20.0 * u
            + head
            + a.m(34.0, 48.0)
            + 24.0 * u
            + head
            + a.m(62.0, 86.0)
    }
    /// The one you're on: what it's called, its codes, its tints and what can be read on it.
    fn details(&mut self, a: &mut App, x: f32, y: f32, w: f32, off: f32) {
        let u = a.u;
        let c = self.list[self.at].c;
        let rad = 14.0 * u;
        let bh = a.m(96.0, 138.0);
        let b = r(x, y, w, bh);
        let now = paint_of(c);
        let mut shown = now;
        for i in 0..3 {
            shown[i] = a.ui.ease(id(("colour now", i)), now[i], 0.22);
        }
        a.g.block(b, rad, shown);
        a.g.frame(b.grow(-0.5), rad, 1.0, white(0.14));
        let ink = ink_on(c);
        let big = a.m(17.0, 25.0);
        let t = a.g.words(&name(c), font(big).weight(600), w - 36.0 * u);
        a.g.say(&t, x + 18.0 * u, b.bottom() - 14.0 * u - t.h, ink);
        let mut y = y + bh + 14.0 * u;
        let rh = a.m(36.0, 46.0);
        let s = a.m(12.5, 16.5);
        for (i, (l, v, _)) in self.codes().into_iter().enumerate() {
            let key = id(("code", i));
            let b = r(x, y, w, rh);
            a.ui.row = 10 + i as u32;
            self.body.at(key, y + off - 20.0 * u, y + off + rh);
            a.ui.put(&a.g, key, b, Act::Tell(200 + i as u32));
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.g.glass(b, 11.0 * u, mix(GLASS, GLASS_HOT, hot), 0.08 + 0.18 * hot);
            let ty = b.cy() - s * 0.665;
            a.g.text(l, x + 16.0 * u, ty, font(s), w * 0.42, QUIET);
            let e = s * 1.05;
            let tx = b.right() - 16.0 * u - e - 12.0 * u;
            a.g.text(&v, x + w * 0.3, ty, font(s).weight(600).digits().right(), tx - x - w * 0.3, white(1.0));
            a.g.icon("copy", b.right() - 16.0 * u - e, b.cy() - e / 2.0, e, 2.0, white(0.35 + 0.6 * hot));
            a.ring(key, b, 11.0 * u);
            y += rh + 7.0 * u;
        }
        let hs = a.m(13.0, 17.0);
        let head = |a: &mut App, y: &mut f32, t: &str| {
            a.g.text(t, x, *y, font(hs).weight(600), w, white(0.95));
            *y += hs * 1.33 + 12.0 * u;
        };
        y += 13.0 * u;
        head(a, &mut y, "Darker and lighter");
        let th = a.m(34.0, 48.0);
        let l = ramp(c);
        let g = 5.0 * u;
        let tw = (w - g * (l.len() - 1) as f32) / l.len() as f32;
        for (i, t) in l.iter().enumerate() {
            let key = id(("ramp", i));
            let b = r(x + i as f32 * (tw + g), y, tw, th);
            a.ui.row = 16;
            self.body.at(key, y + off - 50.0 * u, y + off + th);
            a.ui.put(&a.g, key, b, Act::Tell(300 + i as u32));
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.g.block(b.grow(1.5 * u * hot), 8.0 * u, paint_of(*t));
            a.ring(key, b, 8.0 * u);
        }
        y += th + 24.0 * u;
        {
            let t = font(a.m(11.5, 14.0)).right();
            a.g.text("4.5 or more reads well", x, y + hs * 0.18, t, w, QUIET);
        }
        head(a, &mut y, "Text on this colour");
        let mut l: Vec<Rgb> = vec![[255, 255, 255], [0, 0, 0]];
        l.extend(self.list.iter().enumerate().filter(|(i, _)| *i != self.at).map(|(_, s)| s.c));
        let n = l.len().min(((w + g) / (a.m(52.0, 62.0) + g)).floor().max(2.0) as usize);
        let tw = (w - g * (n - 1) as f32) / n as f32;
        let th = a.m(38.0, 52.0);
        for (i, t) in l.iter().take(n).enumerate() {
            let q = contrast(c, *t);
            let b = r(x + i as f32 * (tw + g), y, tw, th);
            a.g.block(b, 8.0 * u, paint_of(c));
            a.g.frame(b.grow(-0.5), 8.0 * u, 1.0, white(0.16));
            let s = a.m(16.0, 22.0);
            a.g.text("Aa", b.x, b.cy() - s * 0.68, font(s).weight(600).centre(), b.w, paint_of(*t));
            let f = font(a.m(11.0, 13.5)).weight(600).digits();
            let said = format!("{q:.1}");
            let nw = a.g.wide(&said, f);
            let e = f.size * 0.95;
            let all = nw + e + 4.0 * u;
            let tx = b.cx() - all / 2.0;
            let ty = b.bottom() + 6.0 * u;
            let (icon, ink) = if q >= 4.5 {
                ("check", white(0.95))
            } else if q >= 3.0 {
                ("a-large-small", white(0.75))
            } else {
                ("x", white(0.45))
            };
            a.g.icon(icon, tx, ty + f.size * 0.2, e, 2.4, ink);
            a.g.text(&said, tx + e + 4.0 * u, ty, f, nw + 4.0, ink);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn codes() {
        assert_eq!(hex([26, 43, 60]), "#1A2B3C");
        assert_eq!(parse("#1A2B3C"), Some([26, 43, 60]));
        assert_eq!(parse("1a2b3c"), Some([26, 43, 60]));
        assert_eq!(parse("#12"), None);
        assert_eq!(hsl([255, 0, 0]), (0, 100, 50));
        assert_eq!(hsl([0, 128, 128]), (180, 100, 25));
        assert_eq!(cmyk([255, 0, 0]), [0, 100, 100, 0]);
        assert_eq!(cmyk([0, 0, 0]), [0, 0, 0, 100]);
        assert!((contrast([0; 3], [255; 3]) - 21.0).abs() < 0.01);
    }
    #[test]
    fn there_and_back() {
        for c in [[0, 0, 0], [255, 255, 255], [12, 200, 140], [250, 20, 90], [128, 128, 128], [3, 9, 250]] {
            let q = rgb(lab(c));
            for i in 0..3 {
                assert!((q[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} {q:?}");
            }
        }
    }
    #[test]
    fn called() {
        let mut bad = vec![];
        for (c, n) in [
            ("FF0000", "Red"),
            ("FFFFFF", "White"),
            ("000000", "Near black"),
            ("0000FF", "Blue"),
            ("FFFF00", "Yellow"),
            ("008000", "Green"),
            ("00FF00", "Green"),
            ("FFA500", "Orange"),
            ("808080", "Grey"),
            ("008080", "Teal"),
            ("654321", "Brown"),
            ("000080", "Navy"),
            ("DC143C", "Red"),
            ("FA8072", "Coral"),
            ("FF7F50", "Coral"),
            ("FFD700", "Gold"),
            ("808000", "Olive"),
            ("87CEEB", "Sky blue"),
            ("4682B4", "Blue"),
            ("800080", "Purple"),
            ("FF00FF", "Magenta"),
            ("FF69B4", "Pink"),
            ("FFC0CB", "Pale rose"),
            ("A52A2A", "Brick red"),
            ("800000", "Maroon"),
            ("D2691E", "Burnt orange"),
            ("8B4513", "Brown"),
            ("D2B48C", "Tan"),
            ("F5F5DC", "Ivory"),
            ("E6E6FA", "Lavender"),
            ("40E0D0", "Turquoise"),
            ("4B0082", "Dark violet"),
            ("7F955D", "Olive"),
            ("A1A86F", "Light olive"),
            ("2C747F", "Teal"),
            ("E0CF99", "Sand"),
            ("5A5537", "Umber"),
            ("092332", "Ink"),
            ("164555", "Petrol"),
        ] {
            let c = parse(c).unwrap();
            if name(c) != n {
                bad.push(format!("{} is {}, not {n} {:?} {}", hex(c), name(c), lab(c), {
                    let [_, a, b] = lab(c);
                    b.atan2(a).to_degrees().rem_euclid(360.0)
                }));
            }
        }
        assert!(bad.is_empty(), "\n{}", bad.join("\n"));
    }
    #[test]
    fn found() {
        let (w, h) = (120u32, 90u32);
        let mut px = vec![];
        for y in 0..h {
            for x in 0..w {
                let c: [u8; 3] = if x < 80 {
                    [20, 40, 90]
                } else if y < 60 {
                    [230, 200, 60]
                } else {
                    [200, 30, 40]
                };
                px.extend([c[2], c[1], c[0], 255]);
            }
        }
        let s = Seen::of(Px { px, w, h });
        let l = s.palette(3);
        assert_eq!(l.iter().map(|x| x.c).collect::<Vec<_>>(), vec![[20, 40, 90], [200, 30, 40], [230, 200, 60]]);
        let (x, y) = l[1].at.unwrap();
        assert!(x > 0.66 && y > 0.66);
        assert!(s.palette(8).len() <= 8);
        assert!(Seen::of(Px { px: vec![0; 400], w: 10, h: 10 }).palette(5).is_empty());
    }
    #[test]
    fn swatch_file() {
        let b = ase("Sea", &[("Red".into(), [255, 0, 0])]);
        assert_eq!(&b[..4], b"ASEF");
        assert_eq!(u32::from_be_bytes(b[8..12].try_into().unwrap()), 3);
        assert_eq!(b.len(), 12 + 6 + 2 + 8 + 6 + 2 + 8 + 4 + 12 + 2 + 6);
    }
}
