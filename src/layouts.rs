//! Saved window layouts: the floating windows you have, kept under a name, and put back where they were with one press.
use crate::{app::*, boxes::Form, boxes::Options, float::Holds, panes::Which, sounds::Sound, store::Own, ui::*};
use serde::{Deserialize, Serialize};
use std::rc::Rc;

#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Layout {
    pub name: String,
    pub items: Vec<Placed>,
}
#[derive(Clone, Default, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Placed {
    /// "page", "view" or "music".
    pub what: String,
    /// The page's thing, or the view's name.
    pub name: String,
    /// The page's address, or the note it shows.
    pub about: String,
    pub title: String,
    pub at: [i32; 4],
    pub pinned: bool,
}

impl App {
    /// The floating windows there are now.
    fn windows_now(&self) -> Vec<Placed> {
        let mut list = vec![];
        for p in self.panes.iter().filter(|p| matches!(p.which, Which::Float(_)) && p.going.is_none()) {
            let Some(f) = &p.float else { continue };
            let base = Placed { title: f.title.clone(), at: p.at, pinned: f.pinned, ..Default::default() };
            list.push(match &f.what {
                Holds::Page { thing, .. } => Placed { what: "page".into(), name: thing.id.clone(), about: thing.target.clone(), ..base },
                Holds::Music => Placed { what: "music".into(), ..base },
                Holds::View => {
                    let Some(v) = p.views.iter().rev().find(|l| !l.closing).and_then(|l| l.view.as_ref()) else { continue };
                    Placed { what: "view".into(), name: v.name().into(), about: v.about().unwrap_or_default(), ..base }
                }
            });
        }
        list
    }
    fn open_placed(&mut self, x: &Placed) {
        match x.what.as_str() {
            "music" => return self.float_music(),
            "page" => match x.name.as_str() {
                "gemini" => self.open_gemini(),
                crate::browser::BROWSER => self.open_browser(),
                id if crate::browser::is_browser(id) => self.open_browser(),
                id => {
                    let thing = self.things.find(id).cloned().unwrap_or_else(|| {
                        let own = Own { target: x.about.clone(), title: x.title.clone(), kind: "site".into(), ..Default::default() };
                        Rc::new(crate::things::own_thing(&own, self.now, &self.data))
                    });
                    self.open_web(&thing, None);
                }
            },
            _ => {
                let p = x.about.as_str();
                match x.name.as_str() {
                    "note" | "editor" if self.v.has(p) => self.open_note(p, None),
                    "board" if self.v.has(p) => self.open_board(p),
                    "todos" => self.open_todos(),
                    "trophies" => self.open_trophies(None),
                    n => match crate::tools::key_named(n) {
                        Some(tool) => self.open_tool(tool),
                        None => return,
                    },
                }
            }
        }
        self.pop_out();
    }
    pub fn open_layout(&mut self, name: &str) {
        let Some(layout) = self.s.layouts.iter().find(|l| l.name == name).cloned() else { return };
        if self.floating() > 0 {
            self.drop_floats();
        }
        let mut missing = 0;
        for x in &layout.items {
            let before: Vec<Which> = self.panes.iter().filter(|p| p.going.is_none()).map(|p| p.which).collect();
            self.open_placed(x);
            let new = self.panes.iter().find(|p| p.going.is_none() && matches!(p.which, Which::Float(_)) && !before.contains(&p.which));
            let Some(which) = new.map(|p| p.which) else {
                missing += 1;
                continue;
            };
            self.float_put(which, x.at);
            if let Some(f) = self.panes.iter_mut().find(|p| p.which == which).and_then(|p| p.float.as_mut()) {
                f.pinned = x.pinned;
            }
            self.settle();
        }
        self.s.add("layout");
        if missing > 0 {
            self.toasts.problem(format!("{missing} of the windows in {name} couldn't be opened again."));
        }
    }
    fn save_layout(&mut self) {
        let items = self.windows_now();
        if items.is_empty() {
            self.sound(Sound::End);
            return self.toasts.with("app-window", "Float some windows first (Ctrl + P), then save them.", Act::None);
        }
        let n = items.len();
        let first = ["Study", "Build", "Design", "Relax"].iter().find(|w| !self.s.layouts.iter().any(|l| l.name == **w));
        let f = Form::new("layout", "Save these windows", "Save")
            .icon("app-window")
            .fill("Study", first.copied().unwrap_or(""), 1)
            .says(move |a, f| {
                let name = f.text(0).trim();
                if a.s.layouts.iter().any(|l| l.name.eq_ignore_ascii_case(name)) {
                    format!("This takes the place of the layout called {name}.")
                } else {
                    format!("{n} windows, where they are now.")
                }
            })
            .save(move |a, f| {
                let name = f.text(0).trim().to_string();
                if name.is_empty() {
                    return Err("It needs a name.".into());
                }
                a.s.layouts.retain(|l| !l.name.eq_ignore_ascii_case(&name));
                a.s.layouts.push(Layout { name: name.clone(), items: items.clone() });
                a.s.dirty = true;
                a.sound(Sound::Saved);
                a.toasts.with("app-window", format!("{name} is saved."), Act::None);
                Ok(())
            });
        self.open(f);
    }
    fn forget_layout(&mut self, name: String) {
        let Some(i) = self.s.layouts.iter().position(|l| l.name == name) else { return };
        let gone = self.s.layouts.remove(i);
        self.s.dirty = true;
        self.sound(Sound::Untick);
        self.undo_with(format!("{name} is back."), move |a| {
            a.s.layouts.push(gone.clone());
            a.s.dirty = true;
            true
        });
        self.toasts.with("undo-2", format!("Forgot {name}. Ctrl+Z brings it back."), act(|a| a.undo()));
    }
    /// What you can do with layouts.
    pub fn open_layouts(&mut self) {
        let mut o = Options::new("Window layouts", self.options_place(true));
        for l in self.s.layouts.clone() {
            let name = l.name.clone();
            o.add("app-window", &format!("Open {name}"), move |a| a.open_layout(&name));
        }
        o.add("save", "Save the windows you have now…", |a| a.save_layout());
        for l in self.s.layouts.clone() {
            let name = l.name.clone();
            o.add("trash-2", &format!("Forget {name}"), move |a| a.forget_layout(name.clone()));
        }
        self.open(o);
    }
}
