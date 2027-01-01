//! Help around Blender: measuring from photos, matching a camera, checking a file, and choosing a sky.
pub mod check;
pub mod photo;
pub mod skies;

use crate::app::*;

impl App {
    pub fn open_shop3d(&mut self, which: &'static str) {
        self.s.add(which);
        match which {
            "measure" => self.page(photo::PhotoPage::new(photo::Job::Measure)),
            "camera" => self.page(photo::PhotoPage::new(photo::Job::Camera)),
            "realsize" => self.page(check::CheckPage::new(check::Job::Size)),
            "slow" => self.page(check::CheckPage::new(check::Job::Slow)),
            "samples" => self.page(check::CheckPage::new(check::Job::Samples)),
            "skies" => self.page(skies::SkiesPage::default()),
            _ => {}
        }
    }
}
