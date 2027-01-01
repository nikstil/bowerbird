//! QR codes (ISO/IEC 18004), for text as bytes at error correction level M. The steps follow Project Nayuki's
//! description of the standard.

/// Error correction bytes in each block, and blocks, for versions 1 to 40.
const EACH: [usize; 40] = [
    10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
    28, 28, 28, 28, 28, 28,
];
const BLOCKS: [usize; 40] = [
    1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29, 31, 33, 35, 37, 38, 40, 43,
    45, 47, 49,
];

pub struct Code {
    pub size: usize,
    dark: Vec<bool>,
}
impl Code {
    pub fn dark(&self, x: usize, y: usize) -> bool {
        self.dark[y * self.size + x]
    }
}

/// How many modules are left for data and correction.
fn room(ver: usize) -> usize {
    let mut n = (16 * ver + 128) * ver + 64;
    if ver >= 2 {
        let align = ver / 7 + 2;
        n -= (25 * align - 10) * align - 55;
        if ver >= 7 {
            n -= 36;
        }
    }
    n
}
fn holds(ver: usize) -> usize {
    room(ver) / 8 - EACH[ver - 1] * BLOCKS[ver - 1]
}

fn times(a: u8, b: u8) -> u8 {
    let mut z = 0u32;
    for i in (0..8).rev() {
        z = (z << 1) ^ ((z >> 7) * 0x11D);
        z ^= u32::from((b >> i) & 1) * u32::from(a);
    }
    z as u8
}
/// Reed-Solomon: the bytes that follow `data` so that damage can be put right.
fn correction(data: &[u8], n: usize) -> Vec<u8> {
    let mut divisor = vec![0u8; n];
    divisor[n - 1] = 1;
    let mut root = 1u8;
    for _ in 0..n {
        for j in 0..n {
            divisor[j] = times(divisor[j], root);
            if j + 1 < n {
                divisor[j] ^= divisor[j + 1];
            }
        }
        root = times(root, 2);
    }
    let mut rest = vec![0u8; n];
    for &b in data {
        let factor = b ^ rest.remove(0);
        rest.push(0);
        for (r, d) in rest.iter_mut().zip(&divisor) {
            *r ^= times(*d, factor);
        }
    }
    rest
}

struct Grid {
    size: usize,
    dark: Vec<bool>,
    /// Part of the pattern, not of the message.
    fixed: Vec<bool>,
}
impl Grid {
    fn set(&mut self, x: usize, y: usize, dark: bool) {
        self.dark[y * self.size + x] = dark;
        self.fixed[y * self.size + x] = true;
    }
    fn finder(&mut self, cx: i32, cy: i32) {
        for dy in -4..=4i32 {
            for dx in -4..=4i32 {
                let (x, y) = (cx + dx, cy + dy);
                if x >= 0 && y >= 0 && (x as usize) < self.size && (y as usize) < self.size {
                    let d = dx.abs().max(dy.abs());
                    self.set(x as usize, y as usize, d != 2 && d != 4);
                }
            }
        }
    }
    fn format(&mut self, mask: u32) {
        // Level M is written as 00.
        let data = mask;
        let mut rest = data;
        for _ in 0..10 {
            rest = (rest << 1) ^ ((rest >> 9) * 0x537);
        }
        let bits = ((data << 10) | rest) ^ 0x5412;
        let bit = |i: u32| (bits >> i) & 1 == 1;
        for i in 0..6 {
            self.set(8, i as usize, bit(i));
        }
        self.set(8, 7, bit(6));
        self.set(8, 8, bit(7));
        self.set(7, 8, bit(8));
        for i in 9..15 {
            self.set(14 - i as usize, 8, bit(i));
        }
        let size = self.size;
        for i in 0..8 {
            self.set(size - 1 - i as usize, 8, bit(i));
        }
        for i in 8..15 {
            self.set(8, size - 15 + i as usize, bit(i));
        }
        self.set(8, size - 8, true);
    }
    fn masked(&mut self, mask: u32) {
        for y in 0..self.size {
            for x in 0..self.size {
                let flip = match mask {
                    0 => (x + y) % 2 == 0,
                    1 => y % 2 == 0,
                    2 => x % 3 == 0,
                    3 => (x + y) % 3 == 0,
                    4 => (x / 3 + y / 2) % 2 == 0,
                    5 => x * y % 2 + x * y % 3 == 0,
                    6 => (x * y % 2 + x * y % 3) % 2 == 0,
                    _ => ((x + y) % 2 + x * y % 3) % 2 == 0,
                };
                let i = y * self.size + x;
                self.dark[i] ^= flip && !self.fixed[i];
            }
        }
    }
    /// How hard it would be to read: long runs, blocks, and too much of one colour.
    fn penalty(&self) -> usize {
        let n = self.size;
        let mut p = 0;
        for across in [true, false] {
            for a in 0..n {
                let (mut last, mut run) = (false, 0);
                for b in 0..n {
                    let d = if across { self.dark[a * n + b] } else { self.dark[b * n + a] };
                    if b > 0 && d == last {
                        run += 1;
                        if run == 5 {
                            p += 3;
                        } else if run > 5 {
                            p += 1;
                        }
                    } else {
                        (last, run) = (d, 1);
                    }
                }
            }
        }
        for y in 0..n - 1 {
            for x in 0..n - 1 {
                let d = self.dark[y * n + x];
                if d == self.dark[y * n + x + 1] && d == self.dark[(y + 1) * n + x] && d == self.dark[(y + 1) * n + x + 1] {
                    p += 3;
                }
            }
        }
        let dark = self.dark.iter().filter(|d| **d).count();
        p + (dark * 20).abs_diff(n * n * 10) / (n * n) * 10
    }
}

/// The code for a text, or nothing if it's too long (over about 2,300 bytes).
pub fn encode(text: &[u8]) -> Option<Code> {
    let ver = (1..=40).find(|&v| 4 + if v < 10 { 8 } else { 16 } + text.len() * 8 <= holds(v) * 8)?;
    let mut bits: Vec<bool> = vec![];
    let mut put = |value: u32, n: u32| (0..n).rev().for_each(|i| bits.push((value >> i) & 1 == 1));
    put(4, 4);
    put(text.len() as u32, if ver < 10 { 8 } else { 16 });
    text.iter().for_each(|&b| put(u32::from(b), 8));
    let full = holds(ver) * 8;
    bits.resize(bits.len() + (full - bits.len()).min(4), false);
    bits.resize(bits.len().div_ceil(8) * 8, false);
    let mut data: Vec<u8> = bits.chunks(8).map(|c| c.iter().fold(0, |a, &b| (a << 1) | u8::from(b))).collect();
    for i in 0..holds(ver) - data.len() {
        data.push(if i % 2 == 0 { 0xEC } else { 0x11 });
    }
    // Split into blocks, the later ones a byte longer, then dealt out a byte from each in turn.
    let (blocks, each) = (BLOCKS[ver - 1], EACH[ver - 1]);
    let total = room(ver) / 8;
    let short = blocks - total % blocks;
    let short_data = total / blocks - each;
    let mut at = 0;
    let parts: Vec<(&[u8], Vec<u8>)> = (0..blocks)
        .map(|i| {
            let n = short_data + usize::from(i >= short);
            let d = &data[at..at + n];
            at += n;
            (d, correction(d, each))
        })
        .collect();
    let mut all = Vec::with_capacity(total);
    for i in 0..=short_data {
        all.extend(parts.iter().filter_map(|p| p.0.get(i)));
    }
    for i in 0..each {
        all.extend(parts.iter().map(|p| p.1[i]));
    }

    let size = ver * 4 + 17;
    let mut g = Grid { size, dark: vec![false; size * size], fixed: vec![false; size * size] };
    for i in 0..size {
        g.set(6, i, i % 2 == 0);
        g.set(i, 6, i % 2 == 0);
    }
    g.finder(3, 3);
    g.finder(size as i32 - 4, 3);
    g.finder(3, size as i32 - 4);
    if ver > 1 {
        let count = ver / 7 + 2;
        let step = if ver == 32 { 26 } else { (ver * 4 + count * 2 + 1) / (count * 2 - 2) * 2 };
        let mut places = vec![6];
        let mut p = size - 7;
        while places.len() < count {
            places.insert(1, p);
            p -= step;
        }
        for (i, &x) in places.iter().enumerate() {
            for (j, &y) in places.iter().enumerate() {
                // Not on the three finders.
                if (i == 0 && j == 0) || (i == 0 && j == count - 1) || (i == count - 1 && j == 0) {
                    continue;
                }
                for dy in 0..5 {
                    for dx in 0..5 {
                        let d = (dx as i32 - 2).abs().max((dy as i32 - 2).abs());
                        g.set(x + dx - 2, y + dy - 2, d != 1);
                    }
                }
            }
        }
    }
    g.format(0);
    if ver >= 7 {
        let mut rest = ver as u32;
        for _ in 0..12 {
            rest = (rest << 1) ^ ((rest >> 11) * 0x1F25);
        }
        let v = ((ver as u32) << 12) | rest;
        for i in 0..18 {
            let dark = (v >> i) & 1 == 1;
            let (a, b) = (size - 11 + i % 3, i / 3);
            g.set(a, b, dark);
            g.set(b, a, dark);
        }
    }
    // The message goes up and down in two columns at a time, from the right.
    let mut i = 0;
    let mut right = size as i32 - 1;
    while right >= 1 {
        if right == 6 {
            right = 5;
        }
        for vert in 0..size {
            for j in 0..2 {
                let x = right as usize - j;
                let up = (right + 1) & 2 == 0;
                let y = if up { size - 1 - vert } else { vert };
                if !g.fixed[y * size + x] && i < all.len() * 8 {
                    g.dark[y * size + x] = (all[i / 8] >> (7 - i % 8)) & 1 == 1;
                    i += 1;
                }
            }
        }
        right -= 2;
    }
    let best = (0..8).min_by_key(|&m| {
        g.masked(m);
        g.format(m);
        let p = g.penalty();
        g.masked(m);
        p
    })?;
    g.masked(best);
    g.format(best);
    Some(Code { size, dark: g.dark })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sizes_and_room() {
        assert_eq!((holds(1), holds(10), holds(40)), (16, 216, 2334));
        assert_eq!(encode(b"hi").unwrap().size, 21);
        assert!(encode(&[b'a'; 3000]).is_none());
        // With QR_OUT set, writes codes to check against a real reader.
        if let Ok(dir) = std::env::var("QR_OUT") {
            for (i, len) in [5usize, 60, 140, 400, 900, 1500].iter().enumerate() {
                let text: String = "https://example.com/a?b=c&d=".chars().chain("0123456789abcdef".chars().cycle()).take(*len).collect();
                let c = encode(text.as_bytes()).unwrap();
                let rows: String =
                    (0..c.size).map(|y| (0..c.size).map(|x| if c.dark(x, y) { '#' } else { '.' }).collect::<String>() + "\n").collect();
                std::fs::write(format!("{dir}/{i}.txt"), format!("{text}\n{rows}")).unwrap();
            }
        }
    }
}
