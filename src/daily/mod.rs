//! Small things for every day: habits, sticky notes, days you're waiting for, to-dos that come back, and what you did.
use crate::{
    app::*,
    base::*,
    boxes::*,
    gfx::*,
    home::{Card, Face},
    pages::Body,
    pics::*,
    sounds::Sound,
    ui::*,
    vault::*,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

mod again;
mod changed;
mod diary;
mod habits;
mod stickies;
mod until;

pub use again::{said_again, written};
pub use diary::Did;
pub use habits::Habit;
pub use stickies::Sticky;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Daily {
    pub habits: Vec<Habit>,
    pub stickies: Vec<Sticky>,
    /// What you did, per day. Days are counted from 1970.
    pub diary: BTreeMap<i64, Did>,
}

impl App {
    /// The cards on Today that come from here. Nothing if the name is another card's.
    pub fn daily_cards(&mut self, name: &str) -> Option<Vec<Card>> {
        Some(match name {
            "habits" => self.habit_card().into_iter().collect(),
            "stickies" => self.sticky_cards(),
            "until" => self.until_cards(),
            "year" => self.year_card().into_iter().collect(),
            _ => return None,
        })
    }
    /// A card's glass, as all others on Today have it.
    pub fn card_glass(&self, b: R, hot: f32, radius: f32) {
        self.g.glass(b, radius, mix(GLASS, GLASS_HOT, hot), 0.13 + 0.2 * hot);
    }
    /// Small squares, one for each day: a week from top to bottom, the latest on the right. `level`: how full a day is, from 0 to 1, or
    /// nothing for one that hasn't come yet.
    fn day_squares(&self, at: (f32, f32), size: f32, gap: f32, first: i64, days: i64, level: impl Fn(i64) -> f32, colour: Colour) {
        for i in 0..days {
            let day = first + i;
            let (col, row) = (i / 7, i % 7);
            let b = r(at.0 + col as f32 * (size + gap), at.1 + row as f32 * (size + gap), size, size);
            let k = level(day);
            let c = if k <= 0.0 { white(0.09) } else { [colour[0], colour[1], colour[2], 0.26 + 0.74 * k.min(1.0)] };
            self.g.block(b, size * 0.26, c);
        }
    }
}
/// The Monday on or before a day.
fn monday(day: i64) -> i64 {
    day - (weekday(day * DAY) as i64 + 6) % 7
}
