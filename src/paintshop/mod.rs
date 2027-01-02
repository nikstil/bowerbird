//! Tools for painting and print work.
pub mod abr;
pub mod brushes;
pub mod flat;
pub mod lab;
pub mod light;
pub mod psd;
pub mod psdpage;

use crate::{app::*, gfx::Pic, mockup::Art, pics::*, sounds::Sound, vault::stem};
use std::{path::Path, rc::Rc};

pub const PICTURES: (&str, &str) = ("Pictures", "*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.webp;*.bmp");

/// Ready to be shown, or saved.
pub fn pixels_of(a: &Art) -> Px {
    let mut px = vec![0u8; a.px.len()];
    for (to, p) in px.chunks_exact_mut(4).zip(a.px.chunks_exact(4)) {
        let k = |v: u8| (u32::from(v) * u32::from(p[3]) / 255) as u8;
        let all = if p[3] == 255 { [p[2], p[1], p[0], 255] } else { [k(p[2]), k(p[1]), k(p[0]), p[3]] };
        to.copy_from_slice(&all);
    }
    Px { px, w: a.w, h: a.h }
}
/// Ready to be looked at.
pub fn shown(a: &App, art: &Art) -> Option<Rc<Pic>> {
    bare(&a.g, &pixels_of(art))
}
pub fn name_of(path: &str) -> String {
    stem(&path.replace('\\', "/")).to_string()
}
/// Saves into the notes' files under a name that's still free, and says where.
pub fn save_bytes(a: &mut App, folder: &str, name: &str, ext: &str, bytes: &[u8]) -> Option<String> {
    let safe: String = name.chars().map(|c| if "\\/:*?\"<>|#[]^".contains(c) { ' ' } else { c }).collect();
    let safe = safe.trim();
    let path = (1..100)
        .map(|i| if i == 1 { format!("Files/{folder}/{safe}.{ext}") } else { format!("Files/{folder}/{safe} {i}.{ext}") })
        .find(|p| !a.v.has(p))?;
    match a.v.create(&path, bytes) {
        Ok(()) => Some(path),
        Err(e) => {
            a.toasts.problem(format!("It couldn't be saved: {e}"));
            None
        }
    }
}
/// A file that was made: its name, what kind it is, and what's in it if that went well.
pub type NewFile = (String, &'static str, Option<Vec<u8>>);
pub fn art_file(name: String, art: &Art) -> NewFile {
    (name, "png", png(&pixels_of(art)))
}
/// Writes files into the notes' files under names that are still free. Returns their paths, and what went wrong.
pub fn put_all(root: &Path, folder: &str, files: Vec<NewFile>) -> (Vec<String>, Option<String>) {
    let (dir, mut paths, mut wrong) = (root.join("Files").join(folder), vec![], None);
    if !root.is_dir() {
        return (paths, Some("the folder with your notes isn't there right now".into()));
    }
    for (name, ext, bytes) in files {
        let safe: String = name.chars().map(|c| if "\\/:*?\"<>|#[]^".contains(c) { ' ' } else { c }).collect();
        let Some(bytes) = bytes else {
            wrong = Some("the picture couldn't be made".into());
            continue;
        };
        for i in 1..1000 {
            let file = if i == 1 { format!("{}.{ext}", safe.trim()) } else { format!("{} {i}.{ext}", safe.trim()) };
            let made = std::fs::create_dir_all(&dir).and_then(|_| std::fs::File::create_new(dir.join(&file)));
            match made.and_then(|mut f| std::io::Write::write_all(&mut f, &bytes)) {
                Ok(()) => paths.push(format!("Files/{folder}/{file}")),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => wrong = Some(crate::change::why(&e)),
            }
            break;
        }
    }
    (paths, wrong)
}
/// Makes files on the side and keeps them in the notes' files, so the picture on the screen never waits. `then` learns where they are.
pub fn keep_aside(
    a: &mut App,
    folder: &'static str,
    work: impl FnOnce() -> Vec<NewFile> + Send + 'static,
    then: impl FnOnce(&mut App, Vec<String>) + Send + 'static,
) {
    let root = a.v.root.clone();
    a.in_background(move || {
        let (paths, wrong) = put_all(&root, folder, work());
        Box::new(move |a: &mut App| {
            a.v.refresh();
            if let Some(e) = wrong {
                a.toasts.problem(format!("It couldn't be saved: {e}"));
            }
            if !paths.is_empty() {
                then(a, paths);
            }
        })
    });
}
/// Says where the last of them is.
pub fn kept_all(a: &mut App, paths: Vec<String>) {
    if let Some(p) = paths.last() {
        kept(a, p);
    }
}
pub fn kept(a: &mut App, path: &str) {
    a.sound(Sound::Saved);
    a.s.add("paint kept");
    a.toasts.plain(format!("Kept in your notes: {path}"));
}

impl App {
    /// Opens one of these tools.
    pub fn open_paint(&mut self, which: &'static str) {
        self.s.add(which);
        use lab::{Kind, LabPage};
        use light::{LightPage, Which};
        match which {
            "values" => self.page(LabPage::new(Kind::Values)),
            "separations" => self.page(LabPage::new(Kind::Inks)),
            "riso" => self.page(LabPage::new(Kind::Dots)),
            "trace" => self.page(LabPage::new(Kind::Trace)),
            "lightball" => self.page(LightPage::new(Which::Ball)),
            "skin" => self.page(LightPage::new(Which::Skin)),
            "pose" => self.page(LightPage::new(Which::Pose)),
            "psd" => self.page(psdpage::PsdPage::default()),
            "brushes" => {
                let found = if self.testing { vec![] } else { brushes::found() };
                self.page(brushes::BrushPage::new(found))
            }
            _ => {}
        }
    }
}
