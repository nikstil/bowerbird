//! The last things you copied, while the app runs. Nothing of it is ever written down.
use crate::{app::*, base::*, boxes::*, change::natural_short, pics::*, sounds::Sound, ui::*};
use std::sync::Arc;

#[derive(Clone)]
pub enum What {
    Words(String),
    Picture(Arc<Vec<u8>>),
}
#[derive(Clone)]
pub struct Copied {
    pub what: What,
    pub at: i64,
    n: u64,
}
const MOST: usize = 12;

impl App {
    /// Something new was copied, here or in another program.
    pub fn just_copied(&mut self) {
        if !self.s.remember_copied || self.os.copied_secret() {
            return;
        }
        let what = match Some(self.os.paste()).filter(|t| !t.trim().is_empty() && t.len() < 200_000) {
            Some(t) => What::Words(t),
            None => {
                let Some(p) = self.os.has_picture().then(|| self.os.copied_picture()).flatten() else { return };
                let at = self.now;
                return self.in_background(move || {
                    let b = p.png().filter(|b| b.len() < 40_000_000);
                    Box::new(move |a| {
                        if let Some(b) = b {
                            a.add_copied(What::Picture(Arc::new(b)), at);
                        }
                    })
                });
            }
        };
        self.add_copied(what, self.now);
    }
    fn add_copied(&mut self, what: What, at: i64) {
        let same = |c: &Copied| match (&c.what, &what) {
            (What::Words(a), What::Words(b)) => a == b,
            (What::Picture(a), What::Picture(b)) => a == b,
            _ => false,
        };
        self.copied.retain(|c| !same(c));
        self.copied_n += 1;
        self.copied.insert(0, Copied { what, at, n: self.copied_n });
        self.copied.truncate(MOST);
    }
    fn copy_again(&mut self, n: u64) {
        self.s.add("copied");
        let Some(c) = self.copied.iter().find(|c| c.n == n).cloned() else { return };
        match &c.what {
            What::Words(t) => {
                self.os.copy(t);
            }
            What::Picture(b) => {
                let png = b.to_vec();
                self.close(true);
                return self.copy_png(png, |a, ok| {
                    a.sound(if ok { Sound::Saved } else { Sound::Problem });
                    if ok {
                        a.toasts.with("copy", "Copied again. Ctrl+V puts it anywhere.", Act::None)
                    } else {
                        a.toasts.problem("Another program is using the clipboard. Try again.")
                    }
                });
            }
        }
        self.sound(Sound::Saved);
        self.close(true);
        self.toasts.with("copy", "Copied again. Ctrl+V puts it anywhere.", Act::None);
    }
    /// Puts a picture on the clipboard, then says whether it got there.
    pub fn copy_png(&mut self, png: Vec<u8>, then: impl FnOnce(&mut App, bool) + Send + 'static) {
        self.in_background(move || {
            let p = crate::win::ForClipboard::new(png);
            Box::new(move |a: &mut App| {
                let ok = a.os.copy_picture(&p);
                then(a, ok);
            })
        });
    }
    /// The list. The first time it asks whether it may remember them.
    pub fn open_copied(&mut self) {
        if !self.s.remember_copied {
            let f = Form::new("remember copied", "Remember what you copy?", "Switch it on")
                .icon("clipboard-list")
                .says(|_, _| {
                    "The last twelve texts and pictures you copied, also in other programs, to use them again. \
                     Only as long as this app runs: nothing is written down, and what password managers copy is left out."
                        .into()
                })
                .save(|a, _| {
                    a.s.remember_copied = true;
                    a.s.dirty = true;
                    a.just_copied();
                    a.sound(Sound::Tick);
                    a.toasts.with("clipboard-list", "From now on it remembers what you copy. Press Y to see it.", Act::None);
                    Ok(())
                });
            return self.open(f);
        }
        let b = Chooser::new("copied", "What you copied", 900.0, (420.0, 74.0), |a, find| {
            let find = fold(find);
            a.copied
                .iter()
                .filter(|c| find.is_empty() || matches!(&c.what, What::Words(t) if fold(t).contains(&find)))
                .map(|c| {
                    let n = c.n;
                    let ago = match a.now - c.at {
                        0..60 => "Just now".to_string(),
                        s @ 60..3600 => format!("{} min ago", s / 60),
                        _ => format!("At {}", clock(c.at)),
                    };
                    let base = Cell { key: id(("copied", n)), act: act(move |a| a.copy_again(n)), ..Default::default() };
                    match &c.what {
                        What::Words(t) => Cell {
                            title: natural_short(&t.split_whitespace().collect::<Vec<_>>().join(" "), 90),
                            about: format!("{ago}, {}", amount(t.chars().count(), "letter")),
                            icon: if t.trim().starts_with("http") { "link" } else { "type" },
                            ..base
                        },
                        What::Picture(p) => Cell {
                            title: "A picture".into(),
                            about: ago,
                            icon: "image",
                            src: Some(Src::Shot(Shot(n | 1 << 62, p.clone()))),
                            ..base
                        },
                    }
                })
                .collect()
        })
        .about("Press one to copy it again. All of this is forgotten when the app closes.")
        .empty("Nothing copied since the app started.")
        .filter("Find");
        self.open(b);
    }
}
