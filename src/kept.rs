//! Pictures that took a while to load or paint are kept on the disk: backgrounds squeezed the way the graphics chip wants them (see
//! `squeeze`),
//! tiles the same way, and icons as they are. The next time they're there after a millisecond or two, without painting anything again.
use crate::{
    pics::{Px, Size, Src},
    squeeze,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, SystemTime},
};

/// Goes up when a painter paints something else than before, or when these files change.
const VERSION: u32 = 2;
const MARK: &[u8; 4] = b"CMP2";
/// The mark, five numbers, the colour and how bright it is.
const HEAD: usize = 4 + 5 * 4 + 4 * 4;
/// How much all of them may take on the disk, and how much stays when it's more.
const MOST: u64 = 200 << 20;
const LEFT: u64 = 140 << 20;
/// How much they take now. Nobody knows until the first one is written.
static SUM: AtomicU64 = AtomicU64::new(u64::MAX);

/// A picture as it was kept.
pub struct Kept {
    pub w: u32,
    pub h: u32,
    pub squeezed: bool,
    /// How large the little copy is that comes with it.
    pub little: (u32, u32),
    pub tint: [f32; 3],
    pub bright: f32,
    all: Vec<u8>,
}
fn body(w: u32, h: u32, squeezed: bool) -> usize {
    if squeezed { squeeze::size_of(w, h) } else { (w * h * 4) as usize }
}
impl Kept {
    /// The picture itself.
    pub fn body(&self) -> &[u8] {
        &self.all[HEAD..HEAD + body(self.w, self.h, self.squeezed)]
    }
    /// Its soft copy, or the light it gives off.
    pub fn extra(&self) -> &[u8] {
        &self.all[HEAD + body(self.w, self.h, self.squeezed)..]
    }
}

/// What to keep, once the picture is on its way to the screen.
pub struct Keep {
    pub file: PathBuf,
    pub body: Body,
    pub little: Option<Px>,
    pub tint: [f32; 3],
    pub bright: f32,
}
pub enum Body {
    /// Squeezed already.
    Squares(Vec<u8>, u32, u32),
    /// Still to be squeezed.
    Solid(Px),
    /// You can see through some of it, so it stays as it is.
    Clear(Px),
}

/// The file for a picture in this size. Nothing for pictures that only live for a moment.
pub fn place(dir: &Path, src: &Src, size: Size, full: (u32, u32)) -> Option<PathBuf> {
    let since = |t: SystemTime| t.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let file = |p: &Path| {
        let m = fs::metadata(p).ok()?;
        Some(format!("{}|{}|{}", p.to_string_lossy().to_lowercase(), since(m.modified().ok()?), m.len()))
    };
    let what = match src {
        Src::File(p, _) => format!("file|{}", file(p)?),
        Src::Paint(kind, name, colours) => format!("painting|{kind}|{name}|{colours:?}"),
        Src::Aura(p, name) => format!("aura|{}|{name}", p.to_string_lossy().to_lowercase()),
        // A program can get a new icon without its shortcut changing, so that's looked up again every week.
        Src::Shell(p) => format!(
            "icon|{}|{}",
            file(p).unwrap_or_else(|| p.to_string_lossy().to_lowercase()),
            since(SystemTime::now()) / (7 * 86_400_000_000_000)
        ),
        _ => return None,
    };
    let room = if matches!(size, Size::Full | Size::Small) { full } else { (0, 0) };
    let what = format!("{VERSION}|{size:?}|{}x{}|{what}", room.0, room.1);
    // Two different sums of the same words: together they never meet by accident.
    let sum = |from: u64| what.bytes().fold(from, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    Some(dir.join(format!("{:016x}{:016x}.pic", sum(0xcbf29ce484222325), sum(0x84222325cbf29ce4))))
}

/// Reads one, if it's there and in one piece.
pub fn read(file: &Path) -> Option<Kept> {
    let all = fs::read(file).ok()?;
    if all.len() < HEAD || &all[..4] != MARK {
        return None;
    }
    let n = |i: usize| u32::from_le_bytes(all[4 + i * 4..8 + i * 4].try_into().unwrap());
    let f = |i: usize| f32::from_bits(n(i));
    let k = Kept { w: n(0), h: n(1), little: (n(2), n(3)), squeezed: n(4) == 1, tint: [f(5), f(6), f(7)], bright: f(8), all: vec![] };
    if [k.w, k.h].iter().any(|s| *s == 0 || *s > 16384) || k.little.0.max(k.little.1) > 512 {
        return None;
    }
    if HEAD + body(k.w, k.h, k.squeezed) + (k.little.0 * k.little.1 * 4) as usize != all.len() {
        return None;
    }
    // What was looked at lately stays longest.
    if fs::metadata(file).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(86400))) {
        let _ = fs::File::options().write(true).open(file).and_then(|f| f.set_modified(SystemTime::now()));
    }
    Some(Kept { all, ..k })
}

/// Keeps one. If that doesn't work, it's simply made again the next time.
pub fn write(k: Keep) {
    let (w, h, squeezed, bytes) = match k.body {
        Body::Squares(b, w, h) => (w, h, true, b),
        Body::Solid(p) => (p.w, p.h, true, squeeze::squeeze(&p, 1)),
        Body::Clear(p) => (p.w, p.h, false, p.px),
    };
    let little = k.little.unwrap_or(Px { px: vec![], w: 0, h: 0 });
    let mut all = Vec::with_capacity(HEAD + bytes.len() + little.px.len());
    all.extend_from_slice(MARK);
    for n in [w, h, little.w, little.h, squeezed as u32] {
        all.extend_from_slice(&n.to_le_bytes());
    }
    for v in [k.tint[0], k.tint[1], k.tint[2], k.bright] {
        all.extend_from_slice(&v.to_bits().to_le_bytes());
    }
    all.extend_from_slice(&bytes);
    all.extend_from_slice(&little.px);
    let Some(dir) = k.file.parent() else { return };
    let part = k.file.with_extension("part");
    if fs::create_dir_all(dir).is_err() || fs::write(&part, &all).is_err() {
        return;
    }
    if fs::rename(&part, &k.file).is_err() {
        let _ = fs::remove_file(&part);
        return;
    }
    let before = SUM.load(Ordering::Relaxed);
    let now = if before == u64::MAX { sum(dir).1 } else { before + all.len() as u64 };
    SUM.store(if now > MOST { tidy(dir, LEFT) } else { now }, Ordering::Relaxed);
}

/// How many are kept, and how large they are together.
pub fn sum(dir: &Path) -> (usize, u64) {
    list(dir).iter().fold((0, 0), |s, f| (s.0 + 1, s.1 + f.1))
}
/// Forgets all of them.
pub fn clear(dir: &Path) {
    for f in list(dir) {
        let _ = fs::remove_file(f.2);
    }
    SUM.store(u64::MAX, Ordering::Relaxed);
}
fn list(dir: &Path) -> Vec<(SystemTime, u64, PathBuf)> {
    let mut l: Vec<(SystemTime, u64, PathBuf)> = vec![];
    for f in fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = f.path();
        if p.extension().is_some_and(|e| e == "pic" || e == "part")
            && let Ok(m) = f.metadata()
        {
            l.push((m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len(), p));
        }
    }
    l
}
/// Takes the ones away that weren't used for longest, until only this much is left. Says how much that is.
fn tidy(dir: &Path, left: u64) -> u64 {
    let mut l = list(dir);
    let mut sum: u64 = l.iter().map(|f| f.1).sum();
    l.sort();
    for (_, size, p) in l {
        if sum <= left {
            break;
        }
        if fs::remove_file(p).is_ok() {
            sum -= size;
        }
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let dir = std::env::temp_dir().join(format!("kept-test-{}", std::process::id()));
        let src = Src::Paint("ribbons", "Test".into(), Some(3));
        let at = |src: &Src, size, full| place(&dir, src, size, full);
        let file = at(&src, Size::Full, (320, 180)).unwrap();
        assert_ne!(file, at(&src, Size::Full, (640, 360)).unwrap());
        assert_ne!(file, at(&src, Size::Tile, (320, 180)).unwrap());
        assert_eq!(at(&src, Size::Tile, (640, 360)), at(&src, Size::Tile, (320, 180)));
        assert_ne!(file, at(&Src::Paint("ribbons", "Test".into(), None), Size::Full, (320, 180)).unwrap());
        assert!(at(&Src::File(dir.join("nothing.png"), 0), Size::Full, (320, 180)).is_none());
        assert!(read(&file).is_none());
        let px = || Px { px: crate::paint::paint("ribbons", "Test", None, 320, 180), w: 320, h: 180 };
        let soft = || Some(Px { px: vec![7; 32 * 18 * 4], w: 32, h: 18 });
        for (n, body) in [Body::Solid(px()), Body::Squares(squeeze::squeeze(&px(), 2), 320, 180), Body::Clear(px())].into_iter().enumerate()
        {
            write(Keep { file: file.clone(), body, little: if n == 2 { None } else { soft() }, tint: [0.1, 0.2, 0.3], bright: 0.4 });
            let k = read(&file).unwrap();
            assert_eq!((k.w, k.h, k.squeezed, k.tint, k.bright), (320, 180, n < 2, [0.1, 0.2, 0.3], 0.4));
            if n < 2 {
                assert!(k.body() == squeeze::squeeze(&px(), 1) && k.extra() == soft().unwrap().px);
            } else {
                assert!(k.body() == px().px && k.extra().is_empty());
            }
        }
        // One that broke off in the middle isn't used.
        let all = fs::read(&file).unwrap();
        fs::write(&file, &all[..all.len() - 9]).unwrap();
        assert!(read(&file).is_none());
        // Only as many as there's room for.
        for i in 0..5 {
            fs::write(dir.join(format!("{i}.pic")), vec![0; 1000]).unwrap();
        }
        assert!(tidy(&dir, 2000) <= 2000 && sum(&dir).1 <= 2000);
        clear(&dir);
        assert_eq!(sum(&dir), (0, 0));
        let _ = fs::remove_dir(&dir);
    }
}
