//! Tools that read your world from your notes: nothing about any one world is written into them.
pub mod city;
pub mod data;
pub mod fly;
pub mod pages;
pub mod papers;

use crate::app::*;

impl App {
    pub fn open_lore(&mut self, which: &'static str) {
        self.s.add(which);
        match which {
            "ladder" => self.page(pages::LadderPage::default()),
            "spell" => self.page(pages::SpellPage::default()),
            "lineages" => self.page(pages::LineagePage::default()),
            "factions" => self.page(pages::WebPage::default()),
            "thread" => self.page(pages::ThreadPage::default()),
            "forms" => {
                let p = papers::PaperPage::new(self, papers::Kind::Form);
                self.page(p)
            }
            "posters" => {
                let p = papers::PaperPage::new(self, papers::Kind::Poster);
                self.page(p)
            }
            "citycut" => self.page(city::CityPage::default()),
            "flyover" => self.page(fly::FlyPage::default()),
            _ => {}
        }
    }
}
