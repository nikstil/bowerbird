//! Sticky notes on Today: a few words on coloured paper.
use super::*;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sticky {
    pub text: String,
    /// Which of the papers.
    pub paper: usize,
    pub at: i64,
}
/// The papers: a name, the colour at the top and at the bottom.
const PAPERS: [(&str, Colour, Colour); 6] = [
    ("Yellow", rgba(255, 233, 138, 1.0), rgba(255, 214, 96, 1.0)),
    ("Pink", rgba(255, 190, 212, 1.0), rgba(250, 160, 192, 1.0)),
    ("Blue", rgba(176, 220, 255, 1.0), rgba(140, 198, 250, 1.0)),
    ("Green", rgba(190, 238, 184, 1.0), rgba(156, 220, 156, 1.0)),
    ("Violet", rgba(216, 200, 255, 1.0), rgba(192, 170, 250, 1.0)),
    ("White", rgba(250, 248, 242, 1.0), rgba(232, 228, 218, 1.0)),
];
const DARK: Colour = rgba(38, 32, 28, 1.0);

impl App {
    pub(super) fn sticky_cards(&mut self) -> Vec<Card> {
        (0..self.s.daily.stickies.len())
            .map(|i| {
                let s = self.s.daily.stickies[i].clone();
                let at = s.at;
                let mut card = App::card(
                    ("sticky", at),
                    (212.0, 160.0),
                    Face::Own(Rc::new(move |a: &mut App, b, hot, radius| draw(a, b, hot, radius, &s))),
                    act(move |a| a.edit_sticky(Some(at))),
                );
                card.alt = act(move |a| a.sticky_options(at));
                card
            })
            .collect()
    }
    /// Writes a new one, or changes one.
    pub fn edit_sticky(&mut self, at: Option<i64>) {
        let old = at.and_then(|at| self.s.daily.stickies.iter().find(|s| s.at == at)).cloned();
        let papers = PAPERS.iter().enumerate().map(|(i, p)| Chip { icon: "", label: p.0.into(), value: i.to_string() }).collect();
        let on = old.as_ref().map_or(self.s.daily.stickies.last().map_or(0, |s| (s.paper + 1) % PAPERS.len()), |o| o.paper);
        self.open(
            Form::new("sticky", if old.is_some() { "Sticky note" } else { "New sticky note" }, "Stick it on Today")
                .icon("sticky-note")
                .fill("A few words you want to see", old.as_ref().map_or("", |o| &o.text), 4)
                .chips("Paper", "paper", papers, Some(on))
                .save(move |a, f| {
                    let text = f.text(0).trim().to_string();
                    let paper = f.chosen(0).and_then(|p| p.parse().ok()).unwrap_or(0);
                    if text.is_empty() {
                        return Err("It's still empty.".into());
                    }
                    match at.and_then(|at| a.s.daily.stickies.iter_mut().find(|s| s.at == at)) {
                        Some(s) => (s.text, s.paper) = (text, paper),
                        None => {
                            a.stick(&text, paper);
                            return Ok(());
                        }
                    }
                    a.s.dirty = true;
                    a.sound(Sound::Saved);
                    a.renew_info();
                    Ok(())
                }),
        );
    }
    /// Puts a new one on Today.
    pub fn stick(&mut self, text: &str, paper: usize) {
        // Each has a time of its own, which is also its name.
        let mut at = self.now;
        while self.s.daily.stickies.iter().any(|s| s.at == at) {
            at += 1;
        }
        self.s.daily.stickies.push(Sticky { text: text.into(), paper: paper % PAPERS.len(), at });
        if !self.s.widgets.iter().any(|w| w == "stickies") {
            self.s.widgets.insert(0, "stickies".into());
        }
        self.s.add("stickies");
        self.s.dirty = true;
        self.sound(Sound::Saved);
        self.toasts.with("sticky-note", "It's on Today now.", act(|a| a.show_tab("Today")));
        self.check_trophies();
        self.renew_info();
    }
    pub fn throw_sticky(&mut self, at: i64) {
        let Some(i) = self.s.daily.stickies.iter().position(|s| s.at == at) else { return };
        let s = self.s.daily.stickies.remove(i);
        self.s.dirty = true;
        self.sound(Sound::Untick);
        self.undo_with("The sticky note is back.".into(), move |a| {
            let n = a.s.daily.stickies.len().min(i);
            a.s.daily.stickies.insert(n, s.clone());
            a.s.dirty = true;
            a.renew_info();
            true
        });
        self.toasts.with("sticky-note", "Gone. Ctrl+Z brings it back.", act(|a| a.undo()));
        self.renew_info();
    }
    fn sticky_options(&mut self, at: i64) {
        let Some(s) = self.s.daily.stickies.iter().find(|s| s.at == at).cloned() else { return };
        let mut o = Options::new(&natural_line(&s.text), self.options_place(true));
        o.add("pencil", "Change it…", move |a| a.edit_sticky(Some(at)));
        o.add("sticky-note", "Another one…", |a| a.edit_sticky(None));
        let t = natural_line(&s.text);
        o.add("list-checks", "Make it a to-do", move |a| {
            a.put_todo("Inbox.md", &t);
            a.throw_sticky(at);
        });
        let t = s.text.clone();
        o.add("inbox", "Move it to your Inbox", move |a| {
            if a.add_line("Inbox.md", &format!("- {}", t.replace('\n', "\n  ")), "It's out of your Inbox again.") {
                a.throw_sticky(at);
            }
        });
        let t = s.text.clone();
        o.add("copy", "Copy", move |a| a.copy_text(&t, "Copied."));
        o.add("trash-2", "Throw it away", move |a| a.throw_sticky(at));
        self.open(o);
    }
}
fn natural_line(t: &str) -> String {
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}
fn draw(a: &mut App, b: R, hot: f32, _radius: f32, s: &Sticky) {
    let u = a.u;
    let p = PAPERS[s.paper % PAPERS.len()];
    // Each hangs a little differently.
    let lean = ((s.at * 7919 % 100) as f32 / 100.0 - 0.5) * 2.6 * (1.0 - hot);
    let b = r(b.x + 5.0 * u, b.y + 3.0 * u, b.w - 10.0 * u, b.h - 6.0 * u);
    a.g.save();
    a.g.spin(b.cx(), b.y + b.h * 0.1, lean);
    a.g.shadow(b.moved(0.0, 5.0 * u), 16.0 * u, 0.30 + 0.12 * hot);
    a.g.blend(b, 5.0 * u, (b.x, b.y), (b.x, b.bottom()), &[(0.0, p.1), (0.14, p.1), (1.0, p.2)]);
    // The strip that sticks.
    a.g.fill(r(b.x, b.y, b.w, 20.0 * u), [0.0, 0.0, 0.0, 0.045]);
    let pad = 17.0 * u;
    let n = s.text.chars().count();
    let size = a.m(
        13.0,
        if n < 30 {
            23.0
        } else if n < 90 {
            18.5
        } else {
            15.5
        },
    );
    let room = b.h - 20.0 * u - pad * 1.7;
    let lines = (room / (size * 1.32)).floor().max(1.0) as u32;
    let t = a.g.words(&s.text, font(size).weight(500).height(1.32).lines(lines), b.w - pad * 2.0);
    a.g.say(&t, b.x + pad, b.y + 20.0 * u + pad * 0.8, DARK);
    a.g.restore();
}
