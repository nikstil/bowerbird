//! Today's note: one page for each day, a key away. Made the first time you open it, then it's just a note.
use crate::{app::*, base::*, sounds::Sound};

pub fn path_of(t: i64) -> String {
    let (y, m, d) = civil(t);
    format!("Daily/{y}-{m:02}-{d:02}.md")
}
/// What a new day's page starts with.
pub fn page_for(t: i64) -> String {
    let (y, m, d) = civil(t);
    let day = WEEKDAYS[(days_from(y, m, d) + 4).rem_euclid(7) as usize];
    let month = MONTHS[(m as usize).saturating_sub(1).min(11)];
    format!("# {day} {d} {month} {y}\n\n## Plan\n\n- [ ] \n\n## Notes\n\n\n## One good thing\n\n")
}

impl App {
    pub fn open_today(&mut self) {
        let path = path_of(self.now);
        if !self.v.has(&path) {
            if let Err(e) = self.v.create(&path, page_for(self.now).as_bytes()) {
                return self.toasts.problem(format!("Today's note couldn't be made: {e}"));
            }
            self.edits += 1;
        }
        self.s.add("today");
        self.sound(Sound::Page);
        self.open_note(&path, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_page_is_named_by_its_day() {
        let t = days_from(2026, 12, 31) * DAY + 3600;
        assert_eq!(path_of(t), "Daily/2026-12-31.md");
        assert!(page_for(t).starts_with("# Thursday 31 December 2026\n"), "{}", page_for(t));
    }
}
