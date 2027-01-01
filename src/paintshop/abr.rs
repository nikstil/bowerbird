//! Reading brush files (.abr, as Photoshop has written them since version 7): the shape of every brush tip.
use crate::mockup::Art;

#[derive(Clone)]
pub struct Tip {
    pub w: u32,
    pub h: u32,
    /// How much paint at each point.
    pub px: Vec<u8>,
}

fn be16(d: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(i..i + 2)?.try_into().ok()?))
}
fn be32(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?))
}
fn one(d: &[u8], short: bool) -> Option<Tip> {
    // A name made of signs, then numbers that aren't needed here.
    let mut i = 37 + if short { 10 } else { 264 };
    let [top, left, bottom, right] = [0, 4, 8, 12].map(|o| be32(d, i + o).map(|v| v as i32));
    let (w, h) = (right?.checked_sub(left?)?, bottom?.checked_sub(top?)?);
    i += 16;
    let depth = be16(d, i)?;
    let packed = *d.get(i + 2)?;
    i += 3;
    if !(1..=6000).contains(&w) || !(1..=6000).contains(&h) || !matches!(depth, 8 | 16) {
        return None;
    }
    let (w, h) = (w as usize, h as usize);
    let row = w * depth as usize / 8;
    let mut raw = Vec::with_capacity(row * h);
    if packed == 0 {
        raw.extend_from_slice(d.get(i..i + row * h)?);
    } else {
        let mut at = i + h * 2;
        for y in 0..h {
            let n = be16(d, i + y * 2)? as usize;
            let from = d.get(at..at + n)?;
            at += n;
            let end = raw.len() + row;
            let mut k = 0;
            while k < from.len() && raw.len() < end {
                let c = from[k] as i8;
                k += 1;
                if c >= 0 {
                    let c = c as usize + 1;
                    raw.extend_from_slice(from.get(k..k + c)?);
                    k += c;
                } else if c != -128 {
                    raw.extend(std::iter::repeat_n(*from.get(k)?, (1 - c as i32) as usize));
                    k += 1;
                }
            }
            raw.resize(end, 0);
        }
    }
    let px = if depth == 16 { raw.chunks_exact(2).map(|c| c[0]).collect() } else { raw };
    Some(Tip { w: w as u32, h: h as u32, px })
}
/// Every tip in a brush file.
pub fn tips(d: &[u8]) -> Result<Vec<Tip>, &'static str> {
    let version = be16(d, 0).ok_or("That isn't a brush file.")?;
    let sub = be16(d, 2).ok_or("That isn't a brush file.")?;
    if !(6..=10).contains(&version) {
        return Err("This brush file is from a very old Photoshop. Save it again from a newer one.");
    }
    let mut i = 4;
    let mut out = vec![];
    while i + 12 <= d.len() && &d[i..i + 4] == b"8BIM" {
        let len = be32(d, i + 8).unwrap_or(0) as usize;
        let end = (i + 12).saturating_add(len).min(d.len());
        if &d[i + 4..i + 8] == b"samp" {
            let mut at = i + 12;
            while at + 4 <= end && out.len() < 400 {
                let size = be32(d, at).unwrap_or(0) as usize;
                if size == 0 {
                    break;
                }
                let stop = (at + 4).saturating_add(size).min(end);
                if let Some(t) = one(&d[at + 4..stop], sub == 1) {
                    out.push(t);
                }
                at += 4 + size.div_ceil(4) * 4;
            }
        }
        i = end + end % 2;
    }
    if out.is_empty() {
        Err("There are no brush tips in that file. Round brushes that Photoshop draws itself aren't stored as pictures.")
    } else {
        Ok(out)
    }
}
/// A tip made smaller, so that stamping it is quick.
fn small(t: &Tip, side: u32) -> (u32, u32, Vec<f32>) {
    let k = (t.w.max(t.h) as f32 / side as f32).max(1.0);
    let (w, h) = (((t.w as f32 / k) as u32).max(1), ((t.h as f32 / k) as u32).max(1));
    let mut px = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            // The middle of the points it stands for.
            let (x0, y0) = ((x as f32 * k) as u32, (y as f32 * k) as u32);
            let (x1, y1) = ((((x + 1) as f32 * k) as u32).min(t.w), (((y + 1) as f32 * k) as u32).min(t.h));
            let (mut sum, mut n) = (0u32, 0u32);
            for yy in y0..y1.max(y0 + 1).min(t.h) {
                for xx in x0..x1.max(x0 + 1).min(t.w) {
                    sum += t.px[(yy * t.w + xx) as usize] as u32;
                    n += 1;
                }
            }
            px.push(sum as f32 / n.max(1) as f32 / 255.0);
        }
    }
    (w, h, px)
}
/// A real stroke with this tip: thin at the ends, along a wave.
pub fn stroke(t: &Tip, wide: u32, high: u32, ink: [u8; 3]) -> Art {
    let mut cover = vec![0.0f32; (wide * high) as usize];
    let (tw, th, tip) = small(t, (high as f32 * 0.55) as u32);
    let step = (tw.min(th) as f32 * 0.16).max(1.0);
    let margin = tw as f32 * 0.6;
    let mut x = margin;
    while x < wide as f32 - margin {
        let k = (x - margin) / (wide as f32 - margin * 2.0).max(1.0);
        let press = (k * std::f32::consts::PI).sin().max(0.0).powf(0.55) * 0.75 + 0.25;
        let y = high as f32 / 2.0 + (k * std::f32::consts::TAU).sin() * high as f32 * 0.18;
        let (w, h) = (tw as f32 * press, th as f32 * press);
        let (x0, y0) = (x - w / 2.0, y - h / 2.0);
        for py in y0.max(0.0) as u32..((y0 + h).ceil().max(0.0) as u32).min(high) {
            for px in x0.max(0.0) as u32..((x0 + w).ceil().max(0.0) as u32).min(wide) {
                let (u, v) = (((px as f32 - x0) / press) as i32, ((py as f32 - y0) / press) as i32);
                if u >= 0 && v >= 0 && (u as u32) < tw && (v as u32) < th {
                    let a = tip[(v as u32 * tw + u as u32) as usize] * 0.5;
                    let c = &mut cover[(py * wide + px) as usize];
                    *c += a * (1.0 - *c);
                }
            }
        }
        x += step;
    }
    let px = cover.iter().flat_map(|&a| [ink[0], ink[1], ink[2], (a * 255.0) as u8]).collect();
    Art { w: wide, h: high, px }
}

#[cfg(test)]
pub fn small_file() -> Vec<u8> {
    // Version 6.2 with one 8 by 8 round tip.
    let mut tip = vec![b'a'; 37];
    tip.extend([0; 264]);
    for v in [0u32, 0, 8, 8] {
        tip.extend(v.to_be_bytes());
    }
    tip.extend([0, 8, 0]);
    for y in 0..8i32 {
        for x in 0..8i32 {
            tip.push(if (x * 2 - 7).pow(2) + (y * 2 - 7).pow(2) <= 49 { 255 } else { 0 });
        }
    }
    let mut samp = (tip.len() as u32).to_be_bytes().to_vec();
    samp.extend(&tip);
    while samp.len() % 4 != 0 {
        samp.push(0);
    }
    let mut f = vec![0, 6, 0, 2];
    f.extend(b"8BIMsamp");
    f.extend((samp.len() as u32).to_be_bytes());
    f.extend(samp);
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tip_is_read_and_paints_a_stroke() {
        let t = tips(&small_file()).unwrap();
        assert_eq!((t.len(), t[0].w, t[0].h), (1, 8, 8));
        let s = stroke(&t[0], 200, 60, [0, 0, 0]);
        assert!(s.px.chunks_exact(4).filter(|p| p[3] > 100).count() > 300);
    }
    #[test]
    fn other_files_are_refused() {
        assert!(tips(b"nothing here at all").is_err());
        assert!(tips(&[0, 1, 0, 2]).is_err());
    }
}
