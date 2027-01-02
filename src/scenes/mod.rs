//! Scenes: one press, and everything is ready for what you're going to do. What it looks like, what
//! you hear, a timer, and the notes and programs that belong to it. When it ends, all is as it was.
pub mod page;

use crate::{
    app::*,
    base::*,
    looks::{Style, back_of},
    pics::Src,
    scapes::{Parts, mix::PLACES, parts_of},
    sounds::Sound,
    ui::*,
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// The soundscape of a scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Hear {
    Quiet,
    Mix { name: String, parts: Parts, mood: usize },
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    pub name: String,
    /// "paint halo 5", or a file.
    pub art: String,
    /// What isn't set stays as it is.
    pub look: Option<Style>,
    pub hear: Option<Hear>,
    /// Whether the menu itself makes sounds.
    pub menu: Option<bool>,
    /// Minutes, 0 is none.
    pub timer: u32,
    pub sleep: u32,
    /// What opens: notes, games, programs and pages of the app. The last one is in front.
    pub open: Vec<String>,
    /// When it was started, the latest last.
    pub starts: VecDeque<i64>,
}
/// How everything was before a scene began.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Before {
    pub name: String,
    style: Style,
    parts: Parts,
    mood: usize,
    place: String,
    plays: bool,
    sound: bool,
    timer: bool,
    since: i64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scenes {
    pub list: Vec<Scene>,
    pub on: Option<Before>,
}
impl Default for Scenes {
    fn default() -> Scenes {
        let hear =
            |n: &str| PLACES.iter().find(|p| p.name == n).map(|p| Hear::Mix { name: p.name.into(), parts: parts_of(p), mood: p.mood });
        let look = |n: &str| crate::looks::ready_look(n);
        let list = vec![
            Scene {
                name: "Study".into(),
                art: "paint trails 1".into(),
                look: look("Midnight"),
                hear: hear("Library"),
                timer: 25,
                open: vec!["page:To-dos".into()],
                ..Default::default()
            },
            Scene {
                name: "World building".into(),
                art: "paint map 5".into(),
                look: look("Fireflies"),
                hear: hear("Forest morning"),
                open: vec!["tab:World".into()],
                ..Default::default()
            },
            Scene {
                name: "Make something".into(),
                art: "paint facets 8".into(),
                look: look("Neon"),
                hear: hear("Café in the rain"),
                ..Default::default()
            },
            Scene {
                name: "Play".into(),
                art: "paint crest 3".into(),
                hear: Some(Hear::Quiet),
                open: vec!["tab:Games".into()],
                ..Default::default()
            },
            Scene {
                name: "Winding down".into(),
                art: "paint horizon 6".into(),
                look: look("Campfire"),
                hear: hear("By the sea"),
                sleep: 30,
                ..Default::default()
            },
        ];
        Scenes { list, on: None }
    }
}
/// How far apart two moments of the day are, in minutes.
fn apart(a: i64, b: i64) -> i64 {
    let d = (a - b).rem_euclid(DAY) / 60;
    d.min(DAY / 60 - d)
}
/// Whether a day belongs to the weekend.
fn weekend(t: i64) -> bool {
    // 1 January 1970 was a Thursday.
    matches!((t.div_euclid(DAY) + 3).rem_euclid(7), 5 | 6)
}
impl Scene {
    pub fn src(&self) -> Src {
        back_of(&self.art).unwrap_or_else(|| Src::Paint("ribbons", self.name.clone(), None))
    }
    /// How often you started it around this time, on this kind of day.
    fn habit(&self, now: i64) -> usize {
        self.starts
            .iter()
            .filter(|t| now - **t < 42 * DAY && now - **t > 3600 && apart(now, **t) <= 75 && weekend(now) == weekend(**t))
            .count()
    }
    /// What it does, in a few words.
    pub fn said(&self) -> String {
        let mut l: Vec<String> = vec![];
        match &self.hear {
            Some(Hear::Mix { name, .. }) => l.push(name.clone()),
            Some(Hear::Quiet) => l.push("No soundscape".into()),
            None => {}
        }
        if self.timer > 0 {
            l.push(format!("{} minutes", self.timer));
        }
        if self.sleep > 0 {
            l.push(format!("asleep in {} minutes", self.sleep));
        }
        if !self.open.is_empty() {
            l.push(format!("opens {}", amount(self.open.len(), "thing")));
        }
        l.join("  ·  ")
    }
}

impl App {
    /// The scene you usually start around this time, if there is one.
    pub fn usual_scene(&self) -> Option<&Scene> {
        if self.s.scenes.on.is_some() {
            return None;
        }
        self.s.scenes.list.iter().map(|s| (s.habit(self.now), s)).filter(|s| s.0 >= 2).max_by_key(|s| s.0).map(|s| s.1)
    }
    pub fn scene_called(&self, name: &str) -> Option<usize> {
        self.s.scenes.list.iter().position(|s| s.name.eq_ignore_ascii_case(name))
    }
    pub fn start_scene(&mut self, i: usize) {
        let Some(s) = self.s.scenes.list.get(i).cloned() else { return };
        let before = self.s.scenes.on.take();
        let k = &self.s.scape;
        // From one scene into the next: what was there before the first one still comes back.
        let mut was = before.unwrap_or(Before {
            name: String::new(),
            style: self.s.style.clone(),
            parts: k.parts.clone(),
            mood: k.mood,
            place: k.place.clone(),
            plays: self.scape_plays(),
            sound: self.s.sound,
            timer: false,
            since: 0,
        });
        was.name = s.name.clone();
        was.since = self.now;
        if let Some(l) = s.look.clone() {
            self.take_look(l);
        }
        match s.hear.clone() {
            Some(Hear::Quiet) if self.scape_plays() => self.turn_scape(false),
            Some(Hear::Mix { name, parts, mood }) => {
                let k = &mut self.s.scape;
                (k.parts, k.mood, k.place) = (parts, mood, name);
                self.turn_scape(true);
            }
            _ => {}
        }
        if let Some(m) = s.menu {
            self.s.sound = m;
            self.audio.on = self.s.sound;
        }
        // What the scene before had set doesn't go on into this one.
        if s.sleep > 0 || self.scape.by_scene {
            self.sleep_in((s.sleep > 0).then_some(s.sleep));
            self.scape.by_scene = s.sleep > 0;
        }
        self.close_all();
        self.settle();
        if s.timer > 0 && !self.timer_runs() {
            self.s.timer.minutes = s.timer;
            self.timer_start();
            was.timer = true;
        } else {
            self.sound(Sound::Open);
        }
        if let Some(l) = self.s.scenes.list.get_mut(i) {
            l.starts.push_back(self.now);
            while l.starts.len() > 60 {
                l.starts.pop_front();
            }
        }
        self.s.scenes.on = Some(was);
        self.s.dirty = true;
        self.s.add("scenes");
        self.toasts.hurry(self.t);
        self.toasts.with("clapperboard", format!("{} is on.", s.name), act(|a| a.open_scenes()));
        self.open_these(&s.open);
        self.renew_home();
        self.check_trophies();
    }
    /// Programs start first, so what's inside the app ends up in front of them only if it was meant to.
    fn open_these(&mut self, l: &[String]) {
        let Some((last, rest)) = l.split_last() else { return };
        for id in rest {
            let thing = self.things.find(id).filter(|t| !matches!(t.sort, crate::things::Sort::Page | crate::things::Sort::Site)).cloned();
            match thing {
                Some(t) => {
                    if self.os.open(&t.target, &t.args) {
                        self.s.note_opened(&t.id, self.now);
                    }
                }
                None => self.open_by_id(id),
            }
        }
        self.open_by_id(last);
    }
    /// Opens a note, a game, a program, a page of the app or one of its sections.
    pub fn open_by_id(&mut self, id: &str) {
        if let Some(n) = id.strip_prefix("page:") {
            self.open_named(n);
        } else if let Some(t) = id.strip_prefix("tab:") {
            self.close_all();
            self.settle();
            self.show_tab(t);
        } else if let Some(i) = self.item_of(id) {
            self.open_item(&i);
        }
    }
    /// The scene is over: it all goes back to how it was.
    pub fn end_scene(&mut self) {
        let Some(was) = self.s.scenes.on.take() else { return };
        self.take_look(was.style);
        let k = &mut self.s.scape;
        (k.parts, k.mood, k.place) = (was.parts, was.mood, was.place);
        self.turn_scape(was.plays);
        self.sleep_in(None);
        if self.s.sound != was.sound {
            self.s.sound = was.sound;
            self.audio.on = self.s.sound;
        }
        if was.timer && self.timer_runs() {
            self.timer_stop();
        }
        self.s.dirty = true;
        self.sound(Sound::Back);
        self.toasts.hurry(self.t);
        self.toasts.with("clapperboard", format!("{} is over.", was.name), Act::None);
        self.renew_home();
    }
    /// Everything as it is now, as a scene.
    pub fn scene_of_now(&self, name: &str) -> Scene {
        let k = &self.s.scape;
        let hear =
            if self.scape_plays() { Hear::Mix { name: self.scape_name(), parts: k.parts.clone(), mood: k.mood } } else { Hear::Quiet };
        let art = if self.s.style.back.is_empty() {
            format!(
                "paint {} {}",
                crate::looks::PAINTINGS[crate::paint::seed_of(name) as usize % crate::looks::PAINTINGS.len()],
                crate::paint::seed_of(name) / 14 % 12
            )
        } else {
            self.s.style.back.clone()
        };
        Scene {
            name: name.into(),
            art,
            look: Some(self.s.style.clone()),
            hear: Some(hear),
            timer: if self.timer_runs() { self.s.timer.minutes } else { 0 },
            ..Default::default()
        }
    }
    /// For the tests: which scene is on, and what it would put back.
    pub fn scenes_said(&self) -> String {
        match &self.s.scenes.on {
            Some(b) => format!("on: {}, before: {} {}", b.name, b.style.name, if b.plays { "with sound" } else { "without sound" }),
            None => format!("off, usual: {}", self.usual_scene().map_or("none", |s| &s.name)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_knows_your_habits() {
        let monday = 20_815 * DAY + 20 * 3600; // Monday 28 December 2026, 20:00
        assert!(!weekend(monday) && weekend(monday - DAY) && weekend(monday - 2 * DAY) && !weekend(monday - 3 * DAY));
        let mut s = Scene::default();
        assert_eq!(s.habit(monday), 0);
        s.starts.extend([monday - 7 * DAY + 1800, monday - 4 * DAY - 2400, monday - DAY, monday - 60 * DAY]);
        assert_eq!(s.habit(monday), 2);
        assert_eq!(s.habit(monday + 5 * 3600), 0);
        assert_eq!(apart(23 * 3600, DAY + 1800), 90);
    }
}
