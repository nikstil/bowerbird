//! Copies of your notes in one zip file: every week by itself, or whenever you like.
use crate::{app::*, base::*, sounds::Sound, ui::*};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::mpsc,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Backup {
    pub weekly: bool,
    pub last: i64,
    /// Every day, not every week.
    pub daily: bool,
    /// A second folder each backup is copied to, like one on your NAS. Empty: none.
    pub copy_to: String,
    /// Copy the work files you changed there too.
    pub work: bool,
    pub last_work: i64,
}
impl Default for Backup {
    fn default() -> Backup {
        Backup { weekly: true, last: 0, daily: false, copy_to: String::new(), work: false, last_work: 0 }
    }
}
/// So many are kept of each kind.
const KEPT: usize = 10;

/// Copies the backup into the second folder, keeping only so many there too.
fn second_copy(file: &Path, to: &Path, kind: &str) -> io::Result<()> {
    fs::create_dir_all(to)?;
    let name = file.file_name().ok_or_else(|| io::Error::other("no name"))?;
    let part = to.join(name).with_extension("part");
    fs::copy(file, &part)?;
    fs::rename(&part, to.join(name))?;
    tidy(to, kind);
    Ok(())
}

/// Copies work files changed after `since` into a folder named for the day. Returns how many.
fn copy_work(found: &[(PathBuf, std::time::SystemTime)], since: i64, to: &Path, day: &str) -> usize {
    let after = std::time::UNIX_EPOCH + std::time::Duration::from_secs(since.max(0) as u64);
    let mut n = 0;
    for (p, t) in found {
        if *t <= after || p.starts_with(to) || p.metadata().is_ok_and(|m| m.len() > 2 << 30) {
            continue;
        }
        let Some(name) = p.file_name() else { continue };
        // Two files of the same name from different folders are kept apart by their folder's name.
        let dir = to.join("Work").join(day);
        let mut into = dir.join(name);
        if into.exists() {
            let from = p.parent().and_then(Path::file_name).unwrap_or_default().to_string_lossy();
            into = dir.join(format!("{from} - {}", name.to_string_lossy()));
        }
        if fs::create_dir_all(&dir).is_ok() && fs::copy(p, &into).is_ok() {
            n += 1;
        }
    }
    n
}

fn crc_table() -> &'static [u32; 256] {
    static T: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    T.get_or_init(|| std::array::from_fn(|i| (0..8).fold(i as u32, |c, _| if c & 1 == 1 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 })))
}
fn crc(b: &[u8]) -> u32 {
    let t = crc_table();
    !b.iter().fold(!0u32, |c, x| t[((c ^ *x as u32) & 255) as usize] ^ (c >> 8))
}
/// A zip file without squeezing: pictures are squeezed already, and words are small.
struct Zip<W: Write> {
    out: W,
    at: u64,
    list: Vec<u8>,
    n: u16,
}
impl<W: Write> Zip<W> {
    fn new(out: W) -> Zip<W> {
        Zip { out, at: 0, list: vec![], n: 0 }
    }
    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        self.at += b.len() as u64;
        self.out.write_all(b)
    }
    fn add(&mut self, name: &str, body: &[u8], time: i64) -> io::Result<()> {
        let (y, m, d) = civil(time);
        let date = ((y - 1980).within(0, 127) << 9 | m << 5 | d) as u16;
        let secs = time.rem_euclid(DAY);
        let clock = (secs / 3600) << 11 | (secs % 3600 / 60) << 5 | (secs % 60 / 2);
        let from = self.at as u32;
        let mut same = vec![];
        // Version 2.0, names in UTF-8, stored as it is.
        for x in [20u16, 0x0800, 0, clock as u16, date] {
            same.extend(x.to_le_bytes());
        }
        for x in [crc(body), body.len() as u32, body.len() as u32] {
            same.extend(x.to_le_bytes());
        }
        same.extend((name.len() as u16).to_le_bytes());
        same.extend([0, 0]);
        self.put(b"PK\x03\x04")?;
        self.put(&same)?;
        self.put(name.as_bytes())?;
        self.put(body)?;
        self.list.extend(b"PK\x01\x02\x14\x00");
        self.list.extend(&same);
        self.list.extend([0; 10]);
        self.list.extend(from.to_le_bytes());
        self.list.extend(name.as_bytes());
        self.n += 1;
        Ok(())
    }
    fn end(mut self) -> io::Result<()> {
        let (from, list) = (self.at as u32, std::mem::take(&mut self.list));
        self.put(&list)?;
        let mut e = b"PK\x05\x06\0\0\0\0".to_vec();
        e.extend(self.n.to_le_bytes());
        e.extend(self.n.to_le_bytes());
        e.extend((list.len() as u32).to_le_bytes());
        e.extend(from.to_le_bytes());
        e.extend([0, 0]);
        self.put(&e)?;
        self.out.flush()
    }
}
fn all_files(at: &Path, list: &mut Vec<PathBuf>) {
    for e in fs::read_dir(at).into_iter().flatten().flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name == ".trash" || name.starts_with("~$") || name == "desktop.ini" {
            continue;
        }
        match e.file_type() {
            Ok(t) if t.is_dir() => all_files(&e.path(), list),
            Ok(t) if t.is_file() => list.push(e.path()),
            _ => {}
        }
    }
}
/// Writes everything below a folder into one file. Words only: notes, boards and tables, without pictures. Returns how many files, how many
/// bytes, and how many files were too large or couldn't be read.
fn write(from: &Path, to: &Path, words: bool) -> io::Result<(usize, u64, usize)> {
    let part = to.with_extension("part");
    let done = write_into(from, &part, words).and_then(|x| fs::rename(&part, to).map(|_| x));
    if done.is_err() {
        let _ = fs::remove_file(&part);
    }
    done
}
fn write_into(from: &Path, part: &Path, words: bool) -> io::Result<(usize, u64, usize)> {
    let mut l = vec![];
    all_files(from, &mut l);
    l.sort();
    if words {
        l.retain(|p| {
            p.extension().is_some_and(|e| ["md", "canvas", "base", "json", "txt", "csv"].iter().any(|x| e.eq_ignore_ascii_case(x)))
        });
    }
    if l.is_empty() {
        return Err(io::Error::other("there's nothing in the folder"));
    }
    let mut z = Zip::new(BufWriter::new(File::create(part)?));
    let (mut n, mut size, mut left) = (0, 0u64, 0);
    for p in l {
        // The file format ends at 4 GB and 65,535 files.
        let Ok(m) = p.metadata() else { continue };
        if m.len() > 1 << 30 || size + m.len() > 3_900_000_000 || n >= 65_000 {
            left += 1;
            continue;
        }
        let mut b = Vec::with_capacity(m.len() as usize);
        if File::open(&p).and_then(|mut f| f.read_to_end(&mut b)).is_err() {
            left += 1;
            continue;
        }
        let name = p.strip_prefix(from).unwrap_or(&p).to_string_lossy().replace('\\', "/");
        let time = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64);
        z.add(&name, &b, time + offset())?;
        n += 1;
        size += m.len();
    }
    z.end()?;
    Ok((n, size, left))
}
/// The oldest ones go. Only what this app made itself counts: in a folder of yours there may be other files with such a name.
fn tidy(folder: &Path, kind: &str) {
    let ours = |p: &PathBuf| {
        let name = p.file_name().map_or_else(Default::default, |n| n.to_string_lossy());
        name.strip_prefix(kind).and_then(|n| n.strip_prefix(' ')).and_then(|n| n.strip_suffix(".zip")).is_some_and(is_stamp)
    };
    let mut l: Vec<PathBuf> = fs::read_dir(folder).into_iter().flatten().flatten().map(|e| e.path()).filter(ours).collect();
    l.sort();
    for p in l.iter().take(l.len().saturating_sub(KEPT)) {
        let _ = fs::remove_file(p);
    }
}
impl App {
    pub fn choose_backup_copy(&mut self) {
        if !self.s.backup.copy_to.is_empty() {
            let mut o = crate::boxes::Options::new("Second copy", crate::gfx::r(self.ui.mouse().0, self.ui.mouse().1, 1.0, 1.0));
            o.add("folder", "Choose another folder", |a| a.pick_backup_copy());
            o.add("x", "Stop copying", |a| {
                a.s.backup.copy_to.clear();
                a.s.dirty = true;
                a.renew();
            });
            return self.open(o);
        }
        self.pick_backup_copy();
    }
    fn pick_backup_copy(&mut self) {
        let chosen = self.os.choose("Choose a folder on your NAS or another drive", true, &[], false, None);
        if let Some(f) = chosen.into_iter().next() {
            self.s.backup.copy_to = f;
            self.s.dirty = true;
            self.sound(Sound::Saved);
            self.renew();
            self.back_up(false);
        }
    }
    fn backups(&self) -> PathBuf {
        self.data.join("backups")
    }
    /// How many there are, and how much room they take.
    pub fn backups_said(&self) -> String {
        // (It's on a page that's drawn many times a second, and this reads a folder.)
        thread_local!(static SAID: crate::base::Worked<(i64, i64), String> = const { crate::base::Worked::new() });
        SAID.with(|s| s.get((self.t as i64 / 2, self.s.backup.last), || self.count_backups()).to_string())
    }
    fn count_backups(&self) -> String {
        let l: Vec<u64> = fs::read_dir(self.backups())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .collect();
        if l.is_empty() {
            "None yet.".into()
        } else {
            format!(
                "{} so far, {}. The last one: {}.",
                amount(l.len(), "backup"),
                size_said(l.iter().sum()),
                time_ago(self.s.backup.last, self.now)
            )
        }
    }
    /// Once a week, only the words: that's quick and small.
    pub fn tend_backup(&mut self) {
        let often = if self.s.backup.daily { DAY } else { 7 * DAY };
        if self.s.backup.weekly && self.now - self.s.backup.last > often && !self.v.gone && !self.v.notes.is_empty() {
            self.s.backup.last = self.now;
            self.s.dirty = true;
            self.back_up(true);
        }
    }
    /// Makes one now. Words: without pictures and films, and without saying much.
    pub fn back_up(&mut self, words: bool) {
        if !words {
            self.s.add("backups");
        }
        let folder = self.backups();
        if let Err(e) = fs::create_dir_all(&folder) {
            return self.toasts.problem(format!("Couldn't make a backup: {}.", crate::change::why(&e)));
        }
        let kind = if words { "Notes" } else { "Everything" };
        let to = folder.join(format!("{kind} {}.zip", stamp(self.now)));
        let (from, file) = (self.v.root.clone(), to.clone());
        let (say, door) = mpsc::channel();
        let wake = self.wake.clone();
        let copy_to = (!self.s.backup.copy_to.is_empty()).then(|| PathBuf::from(&self.s.backup.copy_to));
        let work = (self.s.backup.work && copy_to.is_some()).then_some(self.s.backup.last_work);
        if work.is_some() {
            self.s.backup.last_work = self.now;
        }
        // A test looks for work only where it's told.
        let folders = if self.os.real { crate::work::folders(&self.v.root) } else { vec![self.v.root.clone()] };
        let day = iso(self.now);
        std::thread::spawn(move || {
            let done = write(&from, &file, words);
            tidy(&folder, kind);
            let mut away = None;
            if let Some(to) = copy_to {
                if done.is_ok() && second_copy(&file, &to, kind).is_err() {
                    away = Some("The second copy couldn't be made. Is your NAS or drive connected?".to_string());
                }
                if let Some(since) = work {
                    copy_work(&crate::work::look(&folders, &[]), since, &to, &day);
                }
            }
            let _ = say.send((done, away));
            wake();
        });
        if !words {
            self.toasts.plain("Making a backup of everything…");
        }
        self.busy_with.push(Box::new(move |a| {
            match door.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok((done, Some(away))) => {
                    a.toasts.problem(away);
                    if done.is_ok() {
                        a.s.backup.last = a.now;
                        a.s.dirty = true;
                    }
                }
                Ok((Ok((n, size, left)), None)) => {
                    a.s.backup.last = a.now;
                    a.s.dirty = true;
                    if !words {
                        let p = to.clone();
                        a.sound(Sound::Saved);
                        a.toasts.with(
                            "archive",
                            format!("Backup made: {}, {}. Press here to see it.", amount(n, "file"), size_said(size)),
                            act(move |a| a.os.reveal(&p)),
                        );
                        if left > 0 {
                            let are = if left == 1 { "is" } else { "are" };
                            a.toasts.problem(format!("{} {are} too large or in use, so {are}n't in it.", amount(left, "file")));
                        }
                    } else {
                        a.log.push(format!("backup of {n} notes"));
                    }
                }
                Ok((Err(e), None)) => a.toasts.problem(format!("Couldn't make a backup: {}.", crate::change::why(&e))),
                Err(_) => a.toasts.problem("Couldn't make a backup."),
            }
            false
        }));
    }
    pub fn show_backups(&mut self) {
        let f = self.backups();
        let _ = fs::create_dir_all(&f);
        let f = f.to_string_lossy().to_string();
        self.os.open(&f, "");
    }
}
pub fn size_said(n: u64) -> String {
    match n {
        0..1_000_000 => format!("{} KB", (n / 1000).max(1)),
        1_000_000..1_000_000_000 => format!("{:.0} MB", n as f64 / 1e6),
        _ => format!("{:.1} GB", n as f64 / 1e9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_zip_windows_can_open() {
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        let mut b = vec![];
        let mut z = Zip::new(&mut b);
        z.add("a/Café.md", b"hello", 1_798_000_000).unwrap();
        z.add("b.md", b"", 1_798_000_000).unwrap();
        z.end().unwrap();
        assert_eq!(&b[..4], b"PK\x03\x04");
        let end = &b[b.len() - 22..];
        assert_eq!(&end[..4], b"PK\x05\x06");
        assert_eq!(end[10], 2);
        let (size, from) =
            (u32::from_le_bytes(end[12..16].try_into().unwrap()) as usize, u32::from_le_bytes(end[16..20].try_into().unwrap()) as usize);
        assert_eq!(from + size + 22, b.len());
        assert_eq!(&b[from..from + 4], b"PK\x01\x02");
    }
}
