//! Reads SQLite files without SQLite, because Firefox keeps what it knows in those. It only goes through tables and never writes.
use std::{collections::HashMap, fs::File, os::windows::fs::FileExt, path::Path};

/// One value in a row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Val<'a> {
    None,
    Int(i64),
    Real(f64),
    Text(&'a str),
    Bytes(&'a [u8]),
}
impl<'a> Val<'a> {
    pub fn int(self) -> i64 {
        match self {
            Val::Int(n) => n,
            Val::Real(x) => x as i64,
            _ => 0,
        }
    }
    pub fn text(self) -> &'a str {
        if let Val::Text(t) = self { t } else { "" }
    }
    pub fn bytes(self) -> &'a [u8] {
        if let Val::Bytes(b) = self { b } else { &[] }
    }
}

/// Where a table begins, and what its columns are called.
#[derive(Clone, Debug)]
pub struct Table {
    root: u32,
    pub names: Vec<String>,
}
impl Table {
    pub fn column(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|n| n.eq_ignore_ascii_case(name))
    }
}

enum From {
    Whole(Vec<u8>),
    File(File),
}
pub struct Book {
    from: From,
    /// How large a page is, and how much of it is used.
    size: usize,
    used: usize,
    /// What was written last and isn't in the file yet: which page is where.
    late: Vec<u8>,
    newer: HashMap<u32, usize>,
}
/// No table is as deep as this. It stops a broken file from leading in circles.
const DEEP: u32 = 24;
const MOST: usize = 1 << 26;

fn n2(b: &[u8], at: usize) -> Option<usize> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?) as usize)
}
fn n4(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}
/// A number of one to nine bytes, and how many it had.
fn number(b: &[u8], at: usize) -> Option<(i64, usize)> {
    let mut v = 0u64;
    for i in 0..9 {
        let c = *b.get(at + i)? as u64;
        if i == 8 {
            return Some(((v << 8 | c) as i64, 9));
        }
        v = v << 7 | (c & 127);
        if c < 128 {
            return Some((v as i64, i + 1));
        }
    }
    None
}
/// The values of a row.
fn values(b: &[u8]) -> Option<Vec<Val<'_>>> {
    let (head, mut at) = number(b, 0)?;
    let head = head as usize;
    let mut data = head;
    let mut l = vec![];
    while at < head {
        let (kind, n) = number(b, at)?;
        at += n;
        let long = match kind {
            0 | 8 | 9 => 0,
            1..=4 => kind as usize,
            5 => 6,
            6 | 7 => 8,
            k if k >= 12 => ((k - 12) / 2) as usize,
            _ => return None,
        };
        let v = b.get(data..data.checked_add(long)?)?;
        data += long;
        l.push(match kind {
            0 => Val::None,
            8 => Val::Int(0),
            9 => Val::Int(1),
            7 => Val::Real(f64::from_be_bytes(v.try_into().ok()?)),
            1..=6 => {
                let first = if v[0] & 128 > 0 { -1i64 } else { 0 };
                Val::Int(v.iter().fold(first, |n, x| n << 8 | *x as i64))
            }
            k if k % 2 == 0 => Val::Bytes(v),
            _ => std::str::from_utf8(v).map_or(Val::Bytes(v), Val::Text),
        });
    }
    Some(l)
}
/// The names of the columns, out of the words the table was made with.
fn columns(made: &str) -> Vec<String> {
    let inside = made.split_once('(').map_or("", |x| x.1);
    let (mut deep, mut part, mut l) = (0, String::new(), vec![]);
    for c in inside.chars() {
        match c {
            '(' => deep += 1,
            ')' if deep == 0 => break,
            ')' => deep -= 1,
            ',' if deep == 0 => {
                l.push(std::mem::take(&mut part));
                continue;
            }
            _ => {}
        }
        part.push(c);
    }
    l.push(part);
    l.iter()
        .filter_map(|p| p.split_whitespace().next())
        .map(|w| w.split('(').next().unwrap_or("").trim_matches(['"', '`', '[', ']', '\'']).to_string())
        .filter(|w| !w.is_empty() && !["CONSTRAINT", "PRIMARY", "UNIQUE", "CHECK", "FOREIGN"].contains(&w.to_uppercase().as_str()))
        .collect()
}
/// Which pages the second file has, up to the last thing that was finished in it.
fn newer(b: &[u8], size: usize) -> HashMap<u32, usize> {
    let mut l = HashMap::new();
    let Some(kind) = n4(b, 0).filter(|k| k & !1 == 0x377f_0682) else { return l };
    if n4(b, 8) != Some(size as u32) || b.len() < 32 {
        return l;
    }
    let sum = |b: &[u8], mut s: (u32, u32)| {
        for w in b.chunks_exact(8) {
            let word = |i: usize| {
                let x: [u8; 4] = w[i..i + 4].try_into().unwrap();
                if kind & 1 == 1 { u32::from_be_bytes(x) } else { u32::from_le_bytes(x) }
            };
            s.0 = s.0.wrapping_add(word(0)).wrapping_add(s.1);
            s.1 = s.1.wrapping_add(word(4)).wrapping_add(s.0);
        }
        s
    };
    let mut s = sum(&b[..24], (0, 0));
    if (n4(b, 24), n4(b, 28)) != (Some(s.0), Some(s.1)) {
        return l;
    }
    let mut open = vec![];
    for (i, f) in b[32..].chunks_exact(24 + size).enumerate() {
        s = sum(&f[24..], sum(&f[..8], s));
        if f[8..16] != b[16..24] || (n4(f, 16), n4(f, 20)) != (Some(s.0), Some(s.1)) {
            break;
        }
        open.push((n4(f, 0).unwrap_or(0), 32 + i * (24 + size) + 24));
        if n4(f, 4) != Some(0) {
            l.extend(open.drain(..));
        }
    }
    l
}

impl Book {
    /// whole: read it at once, so nothing changes while it's read. Without it only the pages that are needed are read.
    pub fn open(p: &Path, whole: bool) -> Option<Book> {
        let beside = {
            let mut s = p.as_os_str().to_owned();
            s.push("-wal");
            std::path::PathBuf::from(s)
        };
        let last = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        for _ in 0..4 {
            let was = (last(p), last(&beside));
            let late = std::fs::read(&beside).unwrap_or_default();
            let from = if whole { From::Whole(std::fs::read(p).ok()?) } else { From::File(File::open(p).ok()?) };
            // Firefox may be tidying up just now.
            if whole && (last(p), last(&beside)) != was {
                std::thread::sleep(std::time::Duration::from_millis(15));
                continue;
            }
            let mut b = Book { from, size: 512, used: 512, late, newer: HashMap::new() };
            let head = b.read(0, 100)?;
            if !head.starts_with(b"SQLite format 3\0") {
                return None;
            }
            b.size = match n2(&head, 16)? {
                1 => 65536,
                n if n >= 512 && n.is_power_of_two() => n,
                _ => return None,
            };
            b.used = b.size - head[20] as usize;
            b.newer = newer(&b.late, b.size);
            return Some(b);
        }
        None
    }
    fn read(&self, at: usize, long: usize) -> Option<Vec<u8>> {
        match &self.from {
            From::Whole(b) => Some(b.get(at..at + long)?.to_vec()),
            From::File(f) => {
                let mut b = vec![0; long];
                let mut done = 0;
                while done < long {
                    match f.seek_read(&mut b[done..], (at + done) as u64) {
                        Ok(0) | Err(_) => return None,
                        Ok(n) => done += n,
                    }
                }
                Some(b)
            }
        }
    }
    fn page(&self, n: u32) -> Option<Vec<u8>> {
        if let Some(at) = self.newer.get(&n) {
            return Some(self.late.get(*at..*at + self.size)?.to_vec());
        }
        self.read((n.checked_sub(1)? as usize).checked_mul(self.size)?, self.size)
    }
    /// All of a row. What doesn't fit on its page goes on somewhere else.
    fn row_at(&self, page: &[u8], at: usize, long: usize, leaf: bool) -> Option<Vec<u8>> {
        let u = self.used;
        if long > MOST {
            return None;
        }
        let most = if leaf { u - 35 } else { (u - 12) * 64 / 255 - 23 };
        if long <= most {
            return Some(page.get(at..at + long)?.to_vec());
        }
        let least = (u - 12) * 32 / 255 - 23;
        let k = least + (long - least) % (u - 4);
        let here = if k <= most { k } else { least };
        let mut b = page.get(at..at + here)?.to_vec();
        let mut next = n4(page, at + here)?;
        while b.len() < long {
            let p = self.page(next)?;
            let n = (long - b.len()).min(u - 4);
            b.extend_from_slice(p.get(4..4 + n)?);
            next = n4(&p, 0)?;
        }
        Some(b)
    }
    pub fn table(&self, name: &str) -> Option<Table> {
        let mut t = None;
        self.go(1, DEEP, &mut |_, v| {
            if v.len() >= 5 && v[0].text() == "table" && v[1].text() == name {
                t = Some(Table { root: v[3].int() as u32, names: columns(v[4].text()) });
            }
            t.is_none()
        });
        t
    }
    /// Goes through a table. The first thing is the number of the row, and false ends it.
    pub fn each(&self, t: &Table, mut f: impl FnMut(i64, &[Val]) -> bool) {
        self.go(t.root, DEEP, &mut f);
    }
    fn go(&self, n: u32, deep: u32, f: &mut dyn FnMut(i64, &[Val]) -> bool) -> bool {
        let Some(p) = self.page(n).filter(|_| deep > 0) else { return true };
        // The first page begins with the head of the file.
        let h = if n == 1 { 100 } else { 0 };
        let kind = p[h];
        let (Some(cells), true) = (n2(&p, h + 3), [2, 5, 10, 13].contains(&kind)) else { return true };
        let inner = kind < 8;
        let first = h + if inner { 12 } else { 8 };
        for i in 0..cells {
            let Some(mut at) = n2(&p, first + i * 2) else { return true };
            if inner {
                let Some(under) = n4(&p, at) else { return true };
                if !self.go(under, deep - 1, f) {
                    return false;
                }
                at += 4;
                if kind == 5 {
                    continue;
                }
            }
            let Some((long, a)) = number(&p, at) else { continue };
            at += a;
            let mut row = 0;
            if kind == 13 {
                let Some((r, a)) = number(&p, at) else { continue };
                (row, at) = (r, at + a);
            }
            if let Some(b) = self.row_at(&p, at, long as usize, kind == 13)
                && let Some(v) = values(&b)
                && !f(row, &v)
            {
                return false;
            }
        }
        if inner && let Some(last) = n4(&p, h + 8) {
            return self.go(last, deep - 1, f);
        }
        true
    }
    /// One row of a table by its number.
    pub fn row<T>(&self, t: &Table, id: i64, f: impl FnOnce(&[Val]) -> T) -> Option<T> {
        let mut n = t.root;
        for _ in 0..DEEP {
            let p = self.page(n)?;
            let h = if n == 1 { 100 } else { 0 };
            let cells = n2(&p, h + 3)?;
            match p[h] {
                5 => {
                    let mut to = n4(&p, h + 8)?;
                    for i in 0..cells {
                        let at = n2(&p, h + 12 + i * 2)?;
                        if id <= number(&p, at + 4)?.0 {
                            to = n4(&p, at)?;
                            break;
                        }
                    }
                    n = to;
                }
                13 => {
                    for i in 0..cells {
                        let at = n2(&p, h + 8 + i * 2)?;
                        let (long, a) = number(&p, at)?;
                        let (row, b) = number(&p, at + a)?;
                        if row == id {
                            let b = self.row_at(&p, at + a + b, long as usize, true)?;
                            return Some(f(&values(&b)?));
                        }
                    }
                    return None;
                }
                _ => return None,
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers_and_columns() {
        assert_eq!(number(&[0x81, 0x00], 0), Some((128, 2)));
        assert_eq!(number(&[0xff; 9], 0), Some((-1, 9)));
        assert_eq!(number(&[0x80], 0), None);
        assert_eq!(
            columns("CREATE TABLE a (id INTEGER PRIMARY KEY, \"b c\" TEXT, d TEXT DEFAULT (x, 1), CONSTRAINT u UNIQUE (d, id))"),
            ["id", "b", "d"]
        );
        assert_eq!(values(&[4, 1, 15, 9, 0xfe, b'a']), Some(vec![Val::Int(-2), Val::Text("a"), Val::Int(1)]));
        assert_eq!(values(&[9, 1]), None);
    }
    #[test]
    fn a_broken_file_is_no_problem() {
        let p = std::env::temp_dir().join(format!("bowerbird-broken-{}.sqlite", std::process::id()));
        let good = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/firefox/Profiles/made-up/cookies.sqlite")).unwrap();
        for i in 0..400usize {
            let mut b = good.clone();
            for k in 0..12 {
                let at = (i * 7919 + k * 104_729) % b.len().min(9000);
                b[at.max(20)] = (i * 31 + k * 17) as u8;
            }
            b.truncate(good.len() - i * 61 % 5000);
            std::fs::write(&p, &b).unwrap();
            if let Some(b) = Book::open(&p, true)
                && let Some(t) = b.table("moz_cookies")
            {
                b.each(&t, |_, _| true);
                b.row(&t, 3, |v| v.len());
            }
        }
        let _ = std::fs::remove_file(p);
    }
}
