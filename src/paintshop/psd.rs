//! Reading Photoshop's own files, without Photoshop: the layers and folders, and their points when asked. Only reads.
use crate::mockup::Art;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Layer,
    Folder,
    /// The hidden mark where a folder's layers end.
    End,
}
#[derive(Clone, Debug)]
pub struct Layer {
    pub name: String,
    pub sort: Sort,
    pub rect: (i32, i32, i32, i32),
    pub opacity: u8,
    pub blend: [u8; 4],
    pub visible: bool,
    /// How many folders it's inside.
    pub depth: usize,
    /// For each channel: which one, and where its bytes are.
    channels: Vec<(i16, usize, usize)>,
}
pub struct Psd {
    pub w: u32,
    pub h: u32,
    mode: u16,
    channels: usize,
    wide: bool,
    /// The layers, the top one first.
    pub layers: Vec<Layer>,
    /// The first extra channel says what can be seen through. Otherwise it's only a selection that was saved.
    see_through: bool,
    merged: usize,
    data: Vec<u8>,
}

struct At<'a> {
    d: &'a [u8],
    i: usize,
}
impl At<'_> {
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let s = self.d.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        Some(self.take(1)?[0])
    }
    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.take(2)?.try_into().ok()?))
    }
    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.take(4)?.try_into().ok()?))
    }
    fn i32(&mut self) -> Option<i32> {
        Some(self.u32()? as i32)
    }
    fn len(&mut self, wide: bool) -> Option<usize> {
        if wide { usize::try_from(u64::from_be_bytes(self.take(8)?.try_into().ok()?)).ok() } else { Some(self.u32()? as usize) }
    }
    fn skip(&mut self, n: usize) -> Option<()> {
        self.take(n).map(|_| ())
    }
}

/// Runs of the same byte, and runs of different ones.
fn unpack(from: &[u8], out: &mut Vec<u8>, want: usize) {
    let end = out.len() + want;
    let mut i = 0;
    while i < from.len() && out.len() < end {
        let n = from[i] as i8;
        i += 1;
        if n >= 0 {
            let n = n as usize + 1;
            out.extend_from_slice(&from[i..(i + n).min(from.len())]);
            i += n;
        } else if n != -128 {
            let b = from.get(i).copied().unwrap_or(0);
            out.extend(std::iter::repeat_n(b, (1 - n as i32) as usize));
            i += 1;
        }
    }
    out.resize(end, 0);
}

impl Psd {
    pub fn open(data: Vec<u8>) -> Result<Psd, &'static str> {
        const BROKEN: &str = "That file is damaged or cut short.";
        let mut a = At { d: &data, i: 0 };
        if a.take(4) != Some(b"8BPS") {
            return Err("That isn't a Photoshop file.");
        }
        let wide = a.u16().ok_or(BROKEN)? == 2;
        a.skip(6).ok_or(BROKEN)?;
        let channels = a.u16().ok_or(BROKEN)? as usize;
        let (h, w) = (a.u32().ok_or(BROKEN)?, a.u32().ok_or(BROKEN)?);
        let depth = a.u16().ok_or(BROKEN)?;
        let mode = a.u16().ok_or(BROKEN)?;
        if depth != 8 || !matches!(mode, 1 | 3 | 4) {
            return Err("Only 8-bit pictures in RGB, CMYK or grey can be read.");
        }
        if w == 0 || h == 0 || w > 30_000 || h > 30_000 || (w as u64) * (h as u64) > 120_000_000 {
            return Err("That picture is too large to open here.");
        }
        for _ in 0..2 {
            let n = a.u32().ok_or(BROKEN)? as usize;
            a.skip(n).ok_or(BROKEN)?;
        }
        let section = a.len(wide).ok_or(BROKEN)?;
        let after = a.i.checked_add(section).filter(|e| *e <= data.len()).ok_or(BROKEN)?;
        let mut layers = vec![];
        let mut see_through = false;
        if section > 0 && a.len(wide).ok_or(BROKEN)? > 0 {
            let count = a.u16().ok_or(BROKEN)? as i16;
            see_through = count < 0;
            let count = count.unsigned_abs() as usize;
            if count > 4000 {
                return Err(BROKEN);
            }
            let mut sizes = vec![];
            for _ in 0..count {
                let rect = (a.i32().ok_or(BROKEN)?, a.i32().ok_or(BROKEN)?, a.i32().ok_or(BROKEN)?, a.i32().ok_or(BROKEN)?);
                let n = a.u16().ok_or(BROKEN)? as usize;
                let mut parts = vec![];
                for _ in 0..n {
                    let id = a.u16().ok_or(BROKEN)? as i16;
                    parts.push((id, a.len(wide).ok_or(BROKEN)?));
                }
                a.skip(4).ok_or(BROKEN)?;
                let blend: [u8; 4] = a.take(4).ok_or(BROKEN)?.try_into().map_err(|_| BROKEN)?;
                let opacity = a.u8().ok_or(BROKEN)?;
                a.u8().ok_or(BROKEN)?;
                let flags = a.u8().ok_or(BROKEN)?;
                a.u8().ok_or(BROKEN)?;
                let extra = a.u32().ok_or(BROKEN)? as usize;
                let end = a.i + extra;
                let n = a.u32().ok_or(BROKEN)? as usize;
                a.skip(n).ok_or(BROKEN)?;
                let n = a.u32().ok_or(BROKEN)? as usize;
                a.skip(n).ok_or(BROKEN)?;
                let n = a.u8().ok_or(BROKEN)? as usize;
                let mut name = String::from_utf8_lossy(a.take(n).ok_or(BROKEN)?).into_owned();
                a.skip((4 - (n + 1) % 4) % 4).ok_or(BROKEN)?;
                let mut sort = Sort::Layer;
                while a.i + 12 <= end {
                    let sign = a.take(4).ok_or(BROKEN)?;
                    if sign != b"8BIM" && sign != b"8B64" {
                        break;
                    }
                    let key: [u8; 4] = a.take(4).ok_or(BROKEN)?.try_into().map_err(|_| BROKEN)?;
                    let len = a.u32().ok_or(BROKEN)? as usize;
                    let next = a.i + len + len % 2;
                    match &key {
                        b"luni" => {
                            let n = a.u32().ok_or(BROKEN)? as usize;
                            let units: Vec<u16> =
                                a.take(n * 2).ok_or(BROKEN)?.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                            name = String::from_utf16_lossy(&units).trim_end_matches('\0').to_string();
                        }
                        b"lsct" => {
                            sort = match a.u32().ok_or(BROKEN)? {
                                1 | 2 => Sort::Folder,
                                3 => Sort::End,
                                _ => Sort::Layer,
                            }
                        }
                        _ => {}
                    }
                    a.i = next;
                }
                a.i = end;
                sizes.push(parts);
                layers.push(Layer { name, sort, rect, opacity, blend, visible: flags & 2 == 0, depth: 0, channels: vec![] });
            }
            for (l, parts) in layers.iter_mut().zip(sizes) {
                for (id, len) in parts {
                    l.channels.push((id, a.i, len));
                    a.skip(len).ok_or(BROKEN)?;
                }
            }
        }
        layers.reverse();
        let mut depth = 0usize;
        for l in &mut layers {
            if l.sort == Sort::End {
                depth = depth.saturating_sub(1);
            }
            l.depth = depth;
            if l.sort == Sort::Folder {
                depth += 1;
            }
        }
        Ok(Psd { w, h, mode, channels, wide, layers, see_through, merged: after, data })
    }
    /// One channel of a layer as plain bytes.
    fn channel(&self, at: usize, len: usize, w: usize, h: usize) -> Option<Vec<u8>> {
        let d = self.data.get(at..at + len)?;
        let mut a = At { d, i: 0 };
        let how = a.u16()?;
        let mut out = Vec::with_capacity(w * h);
        match how {
            0 => out.extend_from_slice(a.take(w * h)?),
            1 => {
                let mut rows = vec![];
                for _ in 0..h {
                    rows.push(if self.wide { a.u32()? as usize } else { a.u16()? as usize });
                }
                for n in rows {
                    unpack(a.take(n)?, &mut out, w);
                }
            }
            _ => return None,
        }
        Some(out)
    }
    fn colour(&self, planes: &[Vec<u8>], i: usize) -> [u8; 3] {
        let v = |n: usize| planes.get(n).and_then(|p| p.get(i)).copied().unwrap_or(0);
        match self.mode {
            1 => [v(0); 3],
            // Photoshop keeps CMYK upside down: 255 is no ink.
            4 => std::array::from_fn(|n| (v(n) as u32 * v(3) as u32 / 255) as u8),
            _ => [v(0), v(1), v(2)],
        }
    }
    fn colour_planes(&self) -> usize {
        match self.mode {
            1 => 1,
            4 => 4,
            _ => 3,
        }
    }
    /// The channels put together to points.
    fn coloured(&self, planes: &[Vec<u8>], alpha: Option<&Vec<u8>>, w: usize, h: usize) -> Vec<u8> {
        let mut px = vec![255; w * h * 4];
        crate::base::by_rows(&mut px, w * 4, |y, row| {
            for (x, to) in row.chunks_exact_mut(4).enumerate() {
                let i = y * w + x;
                let c = self.colour(planes, i);
                to[..3].copy_from_slice(&c[..3]);
                if let Some(a) = alpha {
                    to[3] = a[i];
                }
            }
        });
        px
    }
    /// A layer's points, in its own rectangle.
    pub fn points(&self, l: &Layer) -> Option<Art> {
        let (top, left, bottom, right) = l.rect;
        let (w, h) = ((right - left).max(0) as usize, (bottom - top).max(0) as usize);
        if w == 0 || h == 0 || w > 30_000 || h > 30_000 || w * h > 120_000_000 {
            return None;
        }
        let find = |id: i16| l.channels.iter().find(|c| c.0 == id).and_then(|c| self.channel(c.1, c.2, w, h));
        let planes: Vec<Vec<u8>> = (0..self.colour_planes()).map(|n| find(n as i16).unwrap_or_else(|| vec![0; w * h])).collect();
        let alpha = find(-1);
        Some(Art { w: w as u32, h: h as u32, px: self.coloured(&planes, alpha.as_ref(), w, h) })
    }
    /// What the file looks like with everything as you saved it.
    pub fn flat(&self) -> Option<Art> {
        let (w, h) = (self.w as usize, self.h as usize);
        let mut a = At { d: self.data.get(self.merged..)?, i: 0 };
        let how = a.u16()?;
        let mut planes = vec![];
        let want = self.channels.min(5);
        match how {
            0 => {
                for _ in 0..want {
                    planes.push(a.take(w * h)?.to_vec());
                }
            }
            1 => {
                let mut rows = vec![];
                for _ in 0..h * self.channels {
                    rows.push(if self.wide { a.u32()? as usize } else { a.u16()? as usize });
                }
                for c in 0..want {
                    let mut out = Vec::with_capacity(w * h);
                    for y in 0..h {
                        unpack(a.take(rows[c * h + y])?, &mut out, w);
                    }
                    planes.push(out);
                }
            }
            _ => return None,
        }
        let alpha = planes.get(self.colour_planes()).filter(|_| self.see_through);
        Some(Art { w: self.w, h: self.h, px: self.coloured(&planes, alpha, w, h) })
    }
    /// The layers that make up the one at `i`: itself, or everything in the folder that shows.
    fn parts(&self, i: usize) -> Vec<usize> {
        let l = &self.layers[i];
        if l.sort != Sort::Folder {
            return vec![i];
        }
        let mut out = vec![];
        let mut hidden_below: Option<usize> = None;
        for (j, x) in self.layers.iter().enumerate().skip(i + 1) {
            if x.depth <= l.depth {
                break;
            }
            if hidden_below.is_some_and(|d| x.depth > d) {
                continue;
            }
            hidden_below = None;
            match x.sort {
                Sort::Folder if !x.visible => hidden_below = Some(x.depth),
                Sort::Layer if x.visible => out.push(j),
                _ => {}
            }
        }
        out
    }
    /// The layer or folder at `i` on a see-through sheet the size of the picture.
    pub fn alone(&self, i: usize) -> Art {
        let mut sheet = Art { w: self.w, h: self.h, px: vec![0; self.w as usize * self.h as usize * 4] };
        // The bottom one first.
        for j in self.parts(i).into_iter().rev() {
            let l = &self.layers[j];
            if let Some(art) = self.points(l) {
                lay(&mut sheet, &art, (l.rect.1, l.rect.0), l.opacity, &l.blend);
            }
        }
        sheet
    }
}

/// Puts a layer on what's under it, the way its blend mode says.
fn lay(under: &mut Art, over: &Art, at: (i32, i32), opacity: u8, blend: &[u8; 4]) {
    for y in 0..over.h as i32 {
        let uy = y + at.1;
        if uy < 0 || uy >= under.h as i32 {
            continue;
        }
        for x in 0..over.w as i32 {
            let ux = x + at.0;
            if ux < 0 || ux >= under.w as i32 {
                continue;
            }
            let s = &over.px[(y as usize * over.w as usize + x as usize) * 4..][..4];
            let sa = s[3] as f32 / 255.0 * opacity as f32 / 255.0;
            if sa <= 0.0 {
                continue;
            }
            let d = &mut under.px[(uy as usize * under.w as usize + ux as usize) * 4..][..4];
            let da = d[3] as f32 / 255.0;
            let out = sa + da * (1.0 - sa);
            for c in 0..3 {
                let (a, b) = (d[c] as f32 / 255.0, s[c] as f32 / 255.0);
                let mixed = match blend {
                    b"mul " => a * b,
                    b"scrn" => a + b - a * b,
                    b"over" => {
                        if a < 0.5 {
                            2.0 * a * b
                        } else {
                            1.0 - 2.0 * (1.0 - a) * (1.0 - b)
                        }
                    }
                    b"dark" => a.min(b),
                    b"lite" => a.max(b),
                    b"lddg" => (a + b).min(1.0),
                    _ => b,
                };
                let top = (1.0 - da) * b + da * mixed;
                d[c] = ((sa * top + da * a * (1.0 - sa)) / out * 255.0 + 0.5) as u8;
            }
            d[3] = (out * 255.0 + 0.5) as u8;
        }
    }
}

#[cfg(test)]
pub fn small_file() -> Vec<u8> {
    // Two layers of 2 by 2 in a folder, on a picture of 4 by 4.
    let mut f: Vec<u8> = b"8BPS".to_vec();
    f.extend([0, 1, 0, 0, 0, 0, 0, 0, 0, 3, 0, 0, 0, 4, 0, 0, 0, 4, 0, 8, 0, 3]);
    f.extend([0; 8]);
    let record = |name: &str, rect: [i32; 4], section: Option<u32>, data: &mut Vec<u8>, channels: &mut Vec<u8>, colour: [u8; 3]| {
        for v in rect {
            data.extend(v.to_be_bytes());
        }
        let points = ((rect[2] - rect[0]) * (rect[3] - rect[1])) as usize;
        data.extend(3u16.to_be_bytes());
        for (id, v) in colour.iter().enumerate() {
            data.extend((id as i16).to_be_bytes());
            data.extend(((points + 2) as u32).to_be_bytes());
            channels.extend([0, 0]);
            channels.extend(std::iter::repeat_n(*v, points));
        }
        data.extend(b"8BIMnorm");
        data.extend([255, 0, 0, 0]);
        let mut extra = vec![0; 8];
        extra.push(name.len() as u8);
        extra.extend(name.bytes());
        while (extra.len() - 8) % 4 != 0 {
            extra.push(0);
        }
        if let Some(s) = section {
            extra.extend(b"8BIMlsct");
            extra.extend(4u32.to_be_bytes());
            extra.extend(s.to_be_bytes());
        }
        data.extend((extra.len() as u32).to_be_bytes());
        data.extend(extra);
    };
    let (mut records, mut channels) = (vec![], vec![]);
    record("end", [0; 4], Some(3), &mut records, &mut channels, [0; 3]);
    record("red", [0, 0, 2, 2], None, &mut records, &mut channels, [255, 0, 0]);
    record("blue", [2, 2, 4, 4], None, &mut records, &mut channels, [0, 0, 255]);
    record("Version A", [0; 4], Some(1), &mut records, &mut channels, [0; 3]);
    let mut info = 4i16.to_be_bytes().to_vec();
    info.extend(records);
    info.extend(channels);
    let mut section = (info.len() as u32).to_be_bytes().to_vec();
    section.extend(info);
    f.extend((section.len() as u32).to_be_bytes());
    f.extend(section);
    f.extend([0, 0]);
    for v in [10u8, 20, 30] {
        f.extend([v; 16]);
    }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folders_and_layers_are_read() {
        let p = Psd::open(small_file()).unwrap();
        let said: Vec<(&str, Sort, usize)> = p.layers.iter().map(|l| (l.name.as_str(), l.sort, l.depth)).collect();
        assert_eq!(said, [("Version A", Sort::Folder, 0), ("blue", Sort::Layer, 1), ("red", Sort::Layer, 1), ("end", Sort::End, 0)]);
        let folder = p.alone(0);
        assert_eq!(&folder.px[..4], &[255, 0, 0, 255]);
        assert_eq!(&folder.px[(3 * 4 + 3) * 4..][..4], &[0, 0, 255, 255]);
        assert_eq!(folder.px[(2 * 4) * 4 + 3], 0);
        assert_eq!(&p.flat().unwrap().px[..4], &[10, 20, 30, 255]);
    }
    #[test]
    fn packed_rows_unpack() {
        let mut out = vec![];
        unpack(&[254, 7, 1, 1, 2], &mut out, 5);
        assert_eq!(out, [7, 7, 7, 1, 2]);
    }
    #[test]
    fn rubbish_is_refused() {
        assert!(Psd::open(b"nope".to_vec()).is_err());
        let mut cut = small_file();
        cut.truncate(60);
        assert!(Psd::open(cut).is_err());
    }
}
