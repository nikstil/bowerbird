//! For your games: a combo notebook with an input trainer, and snapshots of your mod lists.
pub mod combos;
pub mod mods;
pub mod trainer;

use crate::app::*;

impl App {
    pub fn open_gaming(&mut self, which: &'static str) {
        self.s.add(which);
        match which {
            "combos" => self.page(combos::ComboPage::default()),
            "trainer" => self.page(trainer::TrainerPage::new(None)),
            "mods" => self.page(mods::ModPage::default()),
            _ => {}
        }
    }
}
