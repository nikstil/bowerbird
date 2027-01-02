//! The text of all notes together in one file, beside the settings. Windows looks into every file the first time a program opens it, and with
//! thousands of notes that takes a second or more. One large file is there after a few milliseconds.
//!
//! It's only a copy: a note counts as the same if it was last written at the same moment and is as long. Everything else is read from its
//! own file.
use crate::vault::{File, Note};
use std::{collections::HashMap, fs, ops::Range, path::Path, sync::Arc};

const MARK: &[u8; 4] = b"CMN1";
/// With fewer notes than this it isn't worth the trouble.
pub const WORTH: usize = 300;

#[derive(Default)]
pub struct Shelf {
    all: Vec<u8>,
    /// When each was written, how long its file was, and where its text is.
    at: HashMap<String, (u64, u64, Range<usize>)>,
}
impl Shelf {
    pub fn open(file: &Path) -> Shelf {
        let Ok(all) = fs::read(file) else { return Shelf::default() };
        let mut at = HashMap::new();
        let mut i = MARK.len();
        let number = |i: usize| all.get(i..i + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()));
        while all.starts_with(MARK) && i < all.len() {
            let (Some(name), Some(stamp), Some(size), Some(long)) = (number(i), number(i + 8), number(i + 16), number(i + 24)) else {
                break;
            };
            let Some(from) = (i + 32).checked_add(name as usize) else { break };
            let Some(to) = from.checked_add(long as usize) else { break };
            let Some(name) = all.get(i + 32..from).and_then(|b| std::str::from_utf8(b).ok()) else { break };
            if to > all.len() {
                break;
            }
            at.insert(name.to_string(), (stamp, size, from..to));
            i = to;
        }
        Shelf { all, at }
    }
    /// The text of a note, if its file is still the same.
    pub fn text(&self, f: &File) -> Option<String> {
        let (stamp, size, part) = self.at.get(&f.path)?;
        if (*stamp, *size) != (f.stamp, f.size) || f.stamp == 0 {
            return None;
        }
        String::from_utf8(self.all[part.clone()].to_vec()).ok()
    }
}

/// Puts these notes on the shelf, instead of what was there.
pub fn fill(file: &Path, notes: &[(File, Arc<Note>)]) -> std::io::Result<()> {
    let mut all = Vec::with_capacity(notes.iter().map(|n| n.0.path.len() + n.1.text.len() + 32).sum::<usize>() + 4);
    all.extend_from_slice(MARK);
    for (f, n) in notes {
        for v in [f.path.len() as u64, f.stamp, f.size, n.text.len() as u64] {
            all.extend_from_slice(&v.to_le_bytes());
        }
        all.extend_from_slice(f.path.as_bytes());
        all.extend_from_slice(n.text.as_bytes());
    }
    let part = file.with_extension("part");
    crate::base::write_through(&part, &all)?;
    fs::rename(&part, file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let file = std::env::temp_dir().join(format!("shelf-test-{}.notes", std::process::id()));
        assert!(Shelf::open(&file).at.is_empty());
        let one = |path: &str, stamp, text: &str| {
            (File { path: path.into(), time: 5, size: text.len() as u64, stamp }, Arc::new(Note::read(path, 5, text.into())))
        };
        let l = [one("World/Übersee.md", 7, "# Übersee\n\nA place"), one("Empty.md", 8, "")];
        fill(&file, &l).unwrap();
        let s = Shelf::open(&file);
        assert_eq!(s.at.len(), 2);
        assert_eq!(s.text(&l[0].0).unwrap(), "# Übersee\n\nA place");
        assert_eq!(s.text(&l[1].0).unwrap(), "");
        // Written again since then, or as long as before by accident.
        assert!(s.text(&File { stamp: 9, ..l[0].0.clone() }).is_none());
        assert!(s.text(&File { size: 1, ..l[0].0.clone() }).is_none());
        // One that broke off in the middle still gives what's whole.
        let all = fs::read(&file).unwrap();
        fs::write(&file, &all[..all.len() - 3]).unwrap();
        assert_eq!(Shelf::open(&file).at.len(), 1);
        let _ = fs::remove_file(&file);
    }
}
