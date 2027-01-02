//! Safe copies: for a file you choose, a dated copy each time you save it, in a folder called "Safe copies" beside it.
use crate::{app::*, base::*, sounds::Sound, ui::*};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

/// How many of each file are kept.
pub const MOST: usize = 20;
/// How often a watched file is looked at.
const EVERY: f64 = 20.0;

#[derive(Default)]
pub struct Copies {
    next: f64,
    /// How each file looked the last time: when it was changed, and how large it was.
    seen: HashMap<PathBuf, (SystemTime, u64)>,
    /// The ones that were looked after since they were changed.
    done: HashMap<PathBuf, (SystemTime, u64)>,
}

fn folder_of(file: &Path) -> PathBuf {
    file.parent().unwrap_or(Path::new(".")).join("Safe copies")
}
/// "room 2026-12-25 23.10.blend" for room.blend.
fn name_of(file: &Path, stamp: &str) -> String {
    let stem = file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let e = file.extension().map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    format!("{stem} {stamp}{e}")
}
/// Whether this is one of our copies of that file, and nothing else of yours.
fn ours(file: &Path, name: &str) -> bool {
    let stem = file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
    let e = file.extension().map_or_else(String::new, |e| format!(".{}", e.to_string_lossy()));
    let Some(stamp) = name.strip_prefix(&format!("{stem} ")).and_then(|n| n.strip_suffix(&e)) else { return false };
    is_stamp(stamp)
}
/// Copies the file, if the newest copy isn't the same as it already, and keeps only the latest ones.
pub fn keep_one(file: &Path, stamp: &str) -> std::io::Result<bool> {
    let dir = folder_of(file);
    fs::create_dir_all(&dir)?;
    let mut have: Vec<String> =
        fs::read_dir(&dir)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| ours(file, n)).collect();
    have.sort();
    let now = file.metadata()?;
    if let Some(last) = have.last()
        && let Ok(m) = dir.join(last).metadata()
        && m.len() == now.len()
        && m.modified().ok() == now.modified().ok()
    {
        return Ok(false);
    }
    let name = name_of(file, stamp);
    let part = dir.join(format!("{name}.part"));
    if let Err(e) = fs::copy(file, &part).and_then(|_| fs::rename(&part, dir.join(&name))) {
        // (Such as when the disk is full: half a copy helps nobody.)
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    if !have.contains(&name) {
        have.push(name);
    }
    have.sort();
    for old in have.iter().take(have.len().saturating_sub(MOST)) {
        let _ = fs::remove_file(dir.join(old));
    }
    Ok(true)
}

impl App {
    fn stamp(&self) -> String {
        stamp(self.now)
    }
    /// Looks at the watched files now and then, and copies those that were saved since.
    pub fn tend_copies(&mut self) {
        if self.s.safe_files.is_empty() {
            return;
        }
        if self.t < self.copies.next {
            return self.ui.wake_at(self.copies.next);
        }
        self.copies.next = self.t + EVERY;
        self.ui.wake_at(self.copies.next);
        for f in self.s.safe_files.clone() {
            let file = PathBuf::from(&f);
            let Ok(m) = file.metadata() else { continue };
            let now = (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len());
            let before = self.copies.seen.insert(file.clone(), now);
            // It has to have stayed the same since the last look: a file that's still being saved waits.
            if before != Some(now) || self.copies.done.insert(file.clone(), now) == Some(now) {
                continue;
            }
            let stamp = self.stamp();
            if self.os.real {
                std::thread::spawn(move || {
                    let _ = keep_one(&file, &stamp);
                });
            } else {
                let _ = keep_one(&file, &stamp);
            }
        }
    }
    pub fn keeps_copies(&self, file: &Path) -> bool {
        self.s.safe_files.iter().any(|f| Path::new(f) == file)
    }
    pub fn toggle_copies(&mut self, file: &Path) {
        let f = file.to_string_lossy().into_owned();
        let name = crate::vault::last(&f).to_string();
        self.s.dirty = true;
        if self.keeps_copies(file) {
            self.s.safe_files.retain(|x| Path::new(x) != file);
            self.sound(Sound::Untick);
            return self.toasts.with("history", format!("No more copies of {name}. The ones made stay."), Act::None);
        }
        self.s.safe_files.push(f.clone());
        let (stamp, file) = (self.stamp(), file.to_path_buf());
        // (A scene can be gigabytes.)
        self.in_background(move || {
            let kept = keep_one(&file, &stamp);
            Box::new(move |a: &mut App| match kept {
                Ok(_) => {
                    a.s.add("safe copies");
                    a.sound(Sound::Saved);
                    let dir = folder_of(&file);
                    a.toasts.with(
                        "history",
                        format!("A copy of {name} is kept each time you save it, the last {MOST}."),
                        act(move |a| a.os.reveal(&dir)),
                    );
                    // (Looked at again soon.)
                    a.copies.next = 0.0;
                }
                Err(e) => {
                    a.s.safe_files.retain(|x| *x != f);
                    a.toasts.problem(format!("A copy couldn't be made: {e}"));
                }
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_the_latest_copies_and_only_removes_its_own() {
        let dir = std::env::temp_dir().join("bowerbird-copies-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("Safe copies")).unwrap();
        let file = dir.join("room.blend");
        fs::write(dir.join("Safe copies/room final.blend"), b"yours").unwrap();
        for i in 0..MOST + 3 {
            fs::write(&file, vec![0u8; i + 1]).unwrap();
            assert!(keep_one(&file, &format!("2026-12-25 10.{i:02}")).unwrap());
        }
        // Nothing changed: no new copy.
        assert!(!keep_one(&file, "2026-12-25 11.00").unwrap());
        let names: Vec<String> =
            fs::read_dir(dir.join("Safe copies")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(names.iter().filter(|n| ours(&file, n)).count(), MOST);
        assert!(names.contains(&"room final.blend".to_string()));
        assert!(!names.contains(&"room 2026-12-25 10.00.blend".to_string()));
        let _ = fs::remove_dir_all(dir);
    }
}
