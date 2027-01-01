//! The top 100: small tools gathered into families, and a few things for the app itself. Text jobs live in the editor and video exports
//! beside the player.
mod disk;
mod games;
mod joys;
mod lab;
mod reports;
mod sheets;
mod sums;
pub mod text;

use crate::{app::*, sounds::Sound};

/// Each family's key, which is also its tool, with its name and icon.
pub const FAMILIES: [(&str, &str, &str); 7] = [
    ("sums", "Design sums", "calculator"),
    ("sheets", "Paper and patterns", "layout-grid"),
    ("picturelab", "Picture lab", "image"),
    ("reports", "Vault reports", "file-text"),
    ("disk", "Files and drives", "hard-drive"),
    ("gametools", "Games and controller", "gamepad-2"),
    ("joys", "Drills and small joys", "dices"),
];

/// Every single thing inside the families, so the search finds each by its own name: (name, about, family).
pub fn features() -> Vec<(&'static str, &'static str, &'static str)> {
    sums::SUMS
        .iter()
        .map(|s| (s.name, s.about, "sums"))
        .chain(sheets::SHEETS.iter().map(|s| (s.1, s.2, "sheets")))
        .chain(lab::LABS.iter().map(|l| (l.0, l.1, "picturelab")))
        .chain(reports::REPORTS.iter().map(|r| (r.0, r.1, "reports")))
        .chain(disk::JOBS.iter().map(|j| (j.0, j.1, "disk")))
        .chain(games::JOBS.iter().map(|j| (j.0, j.1, "gametools")))
        .chain(joys::JOBS.iter().map(|j| (j.0, j.1, "joys")))
        .collect()
}
pub fn icon_of(family: &str) -> &'static str {
    FAMILIES.iter().find(|f| f.0 == family).map_or("zap", |f| f.2)
}
impl App {
    pub fn open_more(&mut self, family: &str, which: Option<&str>) {
        // For the drills and dice: different each time, the same within a test.
        let seed = if self.testing { 7 } else { self.now as u64 ^ (self.t * 1_000_000.0) as u64 };
        match family {
            "sums" => self.page(sums::SumsPage::new(which)),
            "sheets" => {
                let p = sheets::SheetsPage::new(self, which);
                self.page(p);
            }
            "picturelab" => self.page(lab::LabPage::new(which)),
            "reports" => self.page(reports::ReportsPage::new(which, seed)),
            "disk" => self.page(disk::DiskPage::new(which)),
            "gametools" => self.page(games::GamesPage::new(which)),
            "joys" => self.page(joys::JoysPage::new(which, seed)),
            _ => {}
        }
    }
    /// Keys 1 to 9 on Home open that tile.
    pub fn number_tile(&mut self, i: usize) {
        if !self.views.iter().all(|l| l.closing) || i >= self.home.items.len() {
            return self.sound(Sound::End);
        }
        self.select(i, true);
        let item = self.home.items[i].clone();
        self.sound(Sound::Select);
        self.open_item(&item);
    }
}
