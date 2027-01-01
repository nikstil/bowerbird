//! Tools for painting and print work.
pub mod abr;
pub mod brushes;
pub mod flat;
pub mod lab;
pub mod light;
pub mod psd;
pub mod psdpage;

use crate::{app::*, mockup::Art, pics::*, sounds::Sound, vault::stem};

pub const PICTURES: (&str, &str) = ("Pictures", "*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.webp;*.bmp");

/// Ready to be shown, or saved.
pub fn pixels_of(a: &Art) -> Px {
    let px =
        a.px.chunks_exact(4)
            .flat_map(|p| {
                let k = |v: u8| (u32::from(v) * u32::from(p[3]) / 255) as u8;
                [k(p[2]), k(p[1]), k(p[0]), p[3]]
            })
            .collect();
    Px { px, w: a.w, h: a.h }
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
pub fn save_art(a: &mut App, folder: &str, name: &str, art: &Art) -> Option<String> {
    let bytes = png(&pixels_of(art))?;
    save_bytes(a, folder, name, "png", &bytes)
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
