//! The end: closing the app from Home, and the question whether you're sure.
use crate::{app::*, gfx::*, sounds::Sound, ui::*};

/// What's in the category Close: its name, its icon and what it does.
pub const LEAVES: [(&str, &str, &str); 7] = [
    ("Close the app", "log-out", "Your notes and settings are saved."),
    ("Keep it in the background", "eye-off", "The window goes away. Timers and the quick bar go on."),
    ("Minimise", "minus", "Down to the taskbar."),
    ("Lock", "lock", "You need your PIN or password to come back."),
    ("Sleep", "moon", "Everything stays open."),
    ("Restart Windows", "refresh-cw", "Save your work in other programs first."),
    ("Shut down", "power", "Save your work in other programs first."),
];

/// Yes or no.
pub struct Sure {
    title: String,
    text: String,
    yes: Act,
    begun: bool,
}
impl View for Sure {
    fn name(&self) -> &'static str {
        "sure"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn closing(&self) -> Sound {
        Sound::Cancel
    }
    fn state(&self) -> String {
        format!("{} {}", self.title, self.text)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Choose"), (Cap::Open, "Take it"), (Cap::Back, "No")]
    }
    fn draw(&mut self, a: &mut App) {
        let k = a.px();
        let w = (470.0 * k).min(a.g.w - 32.0 * k);
        let inner = w - 64.0 * k;
        let title = a.g.words(&self.title, font(25.0 * k).bold().height(1.25).lines(3).centre(), inner);
        let text = a.g.words(&self.text, font(15.5 * k).height(1.42).lines(5).centre(), inner);
        let bh = 46.0 * k;
        let h = 34.0 * k + title.h + 10.0 * k + text.h + 26.0 * k + bh + 30.0 * k;
        let b = r(((a.g.w - w) / 2.0).round(), ((a.g.h - h) * 0.46).round(), w, h);
        a.panel(b, 22.0 * k);
        let x = b.x + 32.0 * k;
        let mut y = b.y + 34.0 * k;
        a.g.say(&title, x, y, white(1.0));
        y += title.h + 10.0 * k;
        a.g.say(&text, x, y, QUIET);
        y += text.h + 26.0 * k;
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(id(("sure", a.s.close_yes)));
        }
        a.ui.fallback = id(("sure", a.s.close_yes));
        a.ui.row = 1;
        let gap = 12.0 * k;
        let bw = (inner - gap) / 2.0;
        for (i, (label, yes, act)) in [("No", false, Act::Tell(2)), ("Yes", true, Act::Tell(1))].into_iter().enumerate() {
            a.small(id(("sure", yes)), r(x + i as f32 * (bw + gap), y, bw, bh), label, None, yes == a.s.close_yes, act);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        a.close(n == 1);
        if n == 1 {
            a.settle();
            a.run(self.yes.clone(), 0);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let yes = match p.key {
            Key::Char('y') => true,
            Key::Char('n') => false,
            _ => return false,
        };
        if p.plain() && !p.again {
            self.press(a, if yes { 1 } else { 2 });
        }
        true
    }
}
impl App {
    pub fn go_leave(&mut self, n: usize) {
        match LEAVES[n].0 {
            "Close the app" => self.ask_to_close(),
            "Keep it in the background" => self.asks.push("rest"),
            "Minimise" => self.asks.push("small"),
            "Lock" => self.power("lock"),
            "Sleep" => self.power("sleep"),
            "Restart Windows" => self.ask_power("restart"),
            _ => self.ask_power("off"),
        }
    }
    /// Closes the app for good, after a question if you want one.
    pub fn ask_to_close(&mut self) {
        if !self.s.close_ask {
            return self.asks.push("quit");
        }
        let text = self.lost_by_closing();
        self.open(Sure { title: "Close Bowerbird?".into(), text, yes: act(|a| a.asks.push("quit")), begun: false });
    }
    /// Restarting and shutting down always ask: other programs may have something that isn't saved.
    pub fn ask_power(&mut self, what: &'static str) {
        let title = if what == "off" { "Shut down the computer?" } else { "Restart the computer?" };
        let text = "Save your work in other programs first.".into();
        self.open(Sure { title: title.into(), text, yes: act(move |a| a.power(what)), begun: false });
    }
    /// Asks before something that can't be taken back.
    pub fn ask_sure(&mut self, title: &str, text: &str, yes: impl Fn(&mut App) + 'static) {
        self.open(Sure { title: title.into(), text: text.into(), yes: act(yes), begun: false });
    }
    /// What stops together with the app.
    fn lost_by_closing(&self) -> String {
        let mut l = vec![];
        if let Some((_, left, _)) = self.next_alarm()
            && left < 12 * 3600
        {
            l.push("your timer");
        }
        if !self.s.quick_key.is_empty() {
            l.push("the quick bar");
        }
        if self.playing.now.as_ref().is_some_and(|h| h.on && h.whose != crate::playing::Whose::Other) {
            l.push("what's playing");
        }
        if self.pane_open(crate::panes::Which::Mini) {
            l.push("the mini window");
        }
        match l.pop() {
            None => "Everything is saved.".into(),
            Some(x) if l.is_empty() => format!("Everything is saved. This also stops {x}."),
            Some(x) => format!("Everything is saved. This also stops {} and {x}.", l.join(", ")),
        }
    }
}
