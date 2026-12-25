//! Short messages at the top right, one at a time.
use crate::base::Within;
use crate::{app::*, gfx::*, sounds::Sound, ui::*};
use std::collections::VecDeque;

pub struct Toast {
    kicker: String,
    text: String,
    icon: &'static str,
    cup: Option<&'static str>,
    act: Act,
    start: f64,
    secs: f64,
}
#[derive(Default)]
pub struct Toasts {
    list: VecDeque<Toast>,
    now: Option<Toast>,
    pub said: Vec<String>,
}
impl Toasts {
    fn push(&mut self, t: Toast) {
        self.said.push(if t.kicker.is_empty() { t.text.clone() } else { format!("{}: {}", t.kicker, t.text) });
        if self.now.as_ref().is_some_and(|n| n.text == t.text) || self.list.iter().any(|n| n.text == t.text) {
            return;
        }
        if self.list.len() > 4 {
            match self.list.iter().rposition(|n| n.cup.is_some()) {
                Some(i) => {
                    self.list.remove(i);
                }
                None => {
                    self.list.pop_front();
                }
            }
        }
        let at = if t.cup.is_none() { self.list.iter().position(|n| n.cup.is_some()) } else { None }.unwrap_or(self.list.len());
        // A trophy can wait, "Undo" can't.
        self.list.insert(at, t);
    }
    /// The message that's on the screen now.
    pub fn shows(&self) -> Option<String> {
        self.now.as_ref().map(|n| if n.kicker.is_empty() { n.text.clone() } else { format!("{}: {}", n.kicker, n.text) })
    }
    pub fn plain(&mut self, text: impl Into<String>) {
        self.with("check", text, Act::None)
    }
    pub fn problem(&mut self, text: impl Into<String>) {
        self.with("triangle-alert", text, Act::None)
    }
    pub fn with(&mut self, icon: &'static str, text: impl Into<String>, act: Act) {
        let text = text.into();
        let secs = 3.6 + text.chars().count() as f64 * 0.025;
        self.push(Toast { kicker: String::new(), text, icon, cup: None, act, start: 0.0, secs })
    }
    pub fn cup(&mut self, kicker: &str, text: &str, rank: &'static str) {
        self.push(Toast {
            kicker: kicker.into(),
            text: text.into(),
            icon: "trophy",
            cup: Some(rank),
            act: act(|a| a.open_trophies(None)),
            start: 0.0,
            secs: 4.5,
        })
    }
    /// Takes back the last message, if it isn't on the screen yet, so a small window can show it.
    pub fn take_back(&mut self) -> Option<(&'static str, String)> {
        let i = self.list.iter().rposition(|n| n.cup.is_none())?;
        self.list.remove(i).map(|n| (n.icon, n.text))
    }
    pub fn tidy(&mut self, t: f64) {
        if self.now.as_ref().is_some_and(|n| t - n.start > n.secs + 0.3) {
            self.now = None;
        }
        let next = self.list.front().map(|n| n.cup.is_some());
        if let Some(n) = &mut self.now
            && let Some(cup) = next
            && t - n.start < n.secs
            && t - n.start
                > if n.cup.is_none() {
                    1.1
                } else if cup {
                    f64::MAX
                } else {
                    1.8
                }
        {
            n.start = t - n.secs;
        }
        if self.now.is_none()
            && let Some(mut n) = self.list.pop_front()
        {
            n.start = t;
            self.now = Some(n);
        }
    }
    pub fn hurry(&mut self, t: f64) {
        if let Some(n) = &mut self.now
            && n.cup.is_none()
        {
            n.start = n.start.min(t - n.secs);
        }
    }
}
impl App {
    pub fn draw_toasts(&mut self) {
        if self.web.covers() {
            if let Some(n) = &self.toasts.now {
                let at = n.start + n.secs + 0.32;
                self.ui.wake_at(at);
            }
            return;
        } // a page covers it, so its bar shows the message
        let Some(n) = self.toasts.now.take() else { return };
        let t = self.t;
        let k = self.px();
        let age = t - n.start;
        if age < 0.02 && n.cup.is_some() {
            self.sound(Sound::Trophy);
            self.audio.flush(t);
        }
        let come = if self.ui.calm { 1.0 } else { glide((age / 0.42) as f32) };
        let go = ((age - n.secs) / 0.24).within(0.0, 1.0) as f32;
        if come < 1.0 || go > 0.0 {
            self.ui.moving = true;
        } else {
            self.ui.wake_at(n.start + n.secs);
        }
        let size = 15.5 * k;
        let round = 38.0 * k;
        let most = (520.0 * k).min(self.g.w - 32.0 * k);
        let ty = font(size).height(1.35).lines(3).weight(if n.cup.is_some() { 600 } else { 400 });
        let words = self.g.words(&n.text, ty, most - round - 60.0 * k);
        let kicker = (!n.kicker.is_empty()).then(|| self.g.words(&n.kicker, font(13.5 * k), most - round - 60.0 * k));
        let wide = words.w.max(kicker.as_ref().map_or(0.0, |w| w.w));
        let high = words.h + kicker.as_ref().map_or(0.0, |w| w.h);
        let (w, h) = (12.0 * k + round + 13.0 * k + wide + 24.0 * k, high.max(round) + 24.0 * k);
        let a = r(self.g.w - w - 28.0 * self.u, 28.0 * self.u, w, h);
        // An open menu stays readable: the message steps aside.
        let aside =
            self.keep_clear.take().filter(|c| c.meets(&a)).map_or(0.0, |c| (a.right() - c.x + 14.0 * k).min(a.x - 12.0 * k).max(0.0));
        let aside = self.ui.ease(id("toast aside"), aside, 0.25);
        let a = a.moved(-aside, -40.0 * k * (1.0 - come));
        self.g.save();
        self.g.fade(come * (1.0 - go));
        self.g.shadow(a.moved(0.0, 10.0 * k), 34.0 * k, 0.5);
        self.g.glass(a, 19.0 * k, PANEL, 0.34);
        let (x, cy) = (a.x + 12.0 * k, a.cy());
        match n.cup {
            Some(c) => self.draw_cup(c, x, cy - round / 2.0, round, true),
            None => {
                self.g.dot(x + round / 2.0, cy, round / 2.0, white(0.14));
                let s = 19.0 * k;
                self.g.icon(n.icon, x + (round - s) / 2.0, cy - s / 2.0, s, 2.2, white(1.0));
            }
        }
        let tx = x + round + 13.0 * k;
        let mut y = cy - high / 2.0;
        if let Some(w) = &kicker {
            self.g.say(w, tx, y, QUIET);
            y += w.h;
        }
        self.g.say(&words, tx, y, white(1.0));
        self.g.restore();
        if n.act.some() && go == 0.0 {
            let l = self.ui.layer;
            self.ui.layer = self.ui.top;
            let s = self.ui.put(&self.g, id("toast"), a, n.act.clone());
            s.mouse_only = true;
            self.ui.layer = l;
        }
        self.toasts.now = Some(n);
    }
}
