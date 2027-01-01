//! Things for the laptop itself: rules, windows that stay on top, and files made smaller, converted or renamed.
pub mod filepage;
pub mod files;
pub mod ontop;
pub mod rules;

use crate::app::*;

impl App {
    pub fn open_laptop(&mut self, which: &'static str) {
        self.s.add(which);
        match which {
            "rules" => self.page(rules::RulesPage::default()),
            "ontop" => self.page(ontop::TopPage::default()),
            "fit" => self.page(filepage::FilePage::new(filepage::Job::Fit)),
            "convert" => self.page(filepage::FilePage::new(filepage::Job::Convert)),
            "rename" => self.page(filepage::FilePage::new(filepage::Job::Rename)),
            _ => {}
        }
    }
}
