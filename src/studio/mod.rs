//! The sound studio: makes, changes and checks every sound of the menu.
//!
//! `knobs` says what can be changed, `synth` and `effects` turn that into sound, `listen` measures it,
//! `check` finds what's wrong with it, `words` understands "warmer, like wood", `ideas` suggests relatives of a
//! sound and mixes two sets, `packs` holds the ready-made sets, `bench` keeps everything and makes it out of sight,
//! and `page` and `draw` are what you see.

pub mod bench;
pub mod check;
pub mod draw;
pub mod effects;
pub mod ideas;
pub mod knobs;
pub mod listen;
pub mod packs;
pub mod page;
pub mod synth;
pub mod words;

use crate::sounds::SOUNDS;
use bench::Bench;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

/// Sound files of your own that are named after a sound: which one, the file, and a stamp that changes with it.
pub fn own_files(folder: &Path) -> Vec<(usize, PathBuf, u64)> {
    let mut l: Vec<(usize, PathBuf, u64)> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            let name = p.file_stem()?.to_string_lossy().trim().to_lowercase();
            let i = SOUNDS.iter().position(|s| s.1.name.eq_ignore_ascii_case(&name))?;
            let m = e.metadata().ok().filter(|m| m.is_file())?;
            let when = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            Some((i, p, m.len() ^ when << 20))
        })
        .collect();
    l.sort_by(|a, b| a.1.cmp(&b.1));
    l.dedup_by_key(|x| x.0);
    l
}

/// The opening sound, if it was changed. It's needed before anything else is there, so it has to lie ready.
pub fn opening(data: &Path, vault: &Path) -> Option<(Arc<Vec<u8>>, f32)> {
    let mut b = Bench::new(data.join("sounds"), crate::song::samples, Arc::new(|| {}));
    b.own_files(own_files(&vault.join("Files/Bowerbird/Sounds")));
    b.ready(bench::COUNT - 1)
}
