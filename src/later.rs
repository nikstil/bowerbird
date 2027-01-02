//! Writes files on the side, so the screen never waits for the disk. Of each file only the newest version is written, one after the other.
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Condvar, Mutex, MutexGuard},
};

type Job = Box<dyn FnOnce() -> io::Result<()> + Send>;
struct Desk {
    waiting: Vec<(PathBuf, Job)>,
    /// The one that's being written right now.
    busy: Option<PathBuf>,
    /// What went wrong, until somebody asks.
    wrong: Vec<(PathBuf, io::Error)>,
    begun: bool,
    at_once: bool,
}
static DESK: Mutex<Desk> = Mutex::new(Desk { waiting: vec![], busy: None, wrong: vec![], begun: false, at_once: cfg!(test) });
static BELL: Condvar = Condvar::new();

fn desk() -> MutexGuard<'static, Desk> {
    DESK.lock().unwrap_or_else(|e| e.into_inner())
}
/// From now on everything is written at once, for tests that look at the files.
pub fn at_once() {
    desk().at_once = true;
}
/// Has a file written soon. An older version of it that's still waiting is left out.
pub fn write(path: &Path, job: impl FnOnce() -> io::Result<()> + Send + 'static) -> io::Result<()> {
    if desk().at_once {
        return job();
    }
    hand_over(path, job);
    Ok(())
}
fn hand_over(path: &Path, job: impl FnOnce() -> io::Result<()> + Send + 'static) {
    let mut d = desk();
    d.waiting.retain(|w| w.0 != path);
    d.waiting.push((path.into(), Box::new(job)));
    if !std::mem::replace(&mut d.begun, true) {
        std::thread::spawn(run);
    }
    BELL.notify_all();
}
/// The same for something that's kept in a small file of its own.
pub fn keep<T: serde::Serialize + Send + 'static>(path: &Path, what: T) -> io::Result<()> {
    let p = path.to_path_buf();
    write(path, move || crate::base::put_file(&p, &serde_json::to_vec(&what)?))
}
fn run() {
    let mut d = desk();
    loop {
        if d.waiting.is_empty() {
            d = BELL.wait(d).unwrap_or_else(|e| e.into_inner());
            continue;
        }
        let (path, job) = d.waiting.remove(0);
        d.busy = Some(path.clone());
        drop(d);
        let done = job();
        d = desk();
        d.busy = None;
        if let Err(e) = done {
            d.wrong.push((path, e));
        }
        BELL.notify_all();
    }
}
/// Waits until this file is written: before it's read again. None: until all of them are, before the app ends.
pub fn settle(path: Option<&Path>) {
    let mut d = desk();
    let open = |d: &Desk| {
        path.map_or(d.busy.is_some() || !d.waiting.is_empty(), |p| d.busy.as_deref() == Some(p) || d.waiting.iter().any(|w| w.0 == p))
    };
    while open(&d) {
        d = BELL.wait(d).unwrap_or_else(|e| e.into_inner());
    }
}
/// What couldn't be written since the last time somebody asked.
pub fn wrong() -> Vec<(PathBuf, io::Error)> {
    std::mem::take(&mut desk().wrong)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    /// However often a file is handed over, what ends up on the disk is the newest version, and waiting for it really waits.
    #[test]
    fn the_newest_version_wins() {
        let dir = std::env::temp_dir().join(format!("bowerbird-later-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (file, written) = (dir.join("a.json"), Arc::new(AtomicUsize::new(0)));
        for n in 0..200 {
            let (p, w) = (file.clone(), written.clone());
            hand_over(&file, move || {
                std::thread::sleep(std::time::Duration::from_millis(3));
                w.fetch_add(1, Ordering::Relaxed);
                std::fs::write(p, n.to_string())
            });
        }
        settle(Some(&file));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "199");
        assert!(written.load(Ordering::Relaxed) < 200, "older versions that waited were written too");
        // What fails is told, once.
        let bad = dir.join("b.json");
        hand_over(&bad, || Err(io::Error::other("no room")));
        settle(None);
        assert_eq!(wrong().iter().filter(|w| w.0 == bad).count(), 1);
        assert_eq!(wrong().iter().filter(|w| w.0 == bad).count(), 0);
        let _ = std::fs::remove_dir_all(dir);
    }
}
