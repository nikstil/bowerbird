//! The volume of the computer and of each program that makes a sound.
use crate::{app::*, gfx::*, parts::*, pc::Loud, pics::*, sounds::Sound, ui::*};

#[derive(Default)]
pub struct Mixer {
    sliders: Sliders,
    begun: bool,
    list: Vec<Loud>,
    all: (f32, bool),
    /// When it listened last.
    at: f64,
}
const ALL: &str = "mixer all";
fn key_of(path: &str) -> u64 {
    id(("mixer", path))
}
impl App {
    pub fn open_mixer(&mut self) {
        self.s.add("mixer");
        self.sound(Sound::Popup);
        self.open_box(Box::new(Mixer::default()), true);
    }
}
impl Mixer {
    fn listen(&mut self, a: &mut App) {
        self.at = a.t;
        self.all = a.os.level().unwrap_or((1.0, false));
        let was: Vec<String> = self.list.iter().map(|l| l.path.clone()).collect();
        self.list = a.os.programs_heard();
        // They stay where they are, and new ones come at the end.
        self.list.sort_by_key(|l| (was.iter().position(|w| *w == l.path).unwrap_or(usize::MAX), l.name.to_lowercase()));
        self.list.dedup_by(|a, b| a.path == b.path);
    }
    fn set(&mut self, a: &mut App, key: u64, v: f32) {
        if key == id(ALL) {
            a.os.set_level(v);
            self.all.0 = v;
            if self.all.1 && v > 0.0 {
                a.os.set_mute(false);
                self.all.1 = false;
            }
        } else if let Some(l) = self.list.iter_mut().find(|l| key_of(&l.path) == key) {
            let on = (l.mute && v > 0.0).then_some(false);
            a.os.set_program(&l.path, Some(v), on);
            l.level = v;
            l.mute &= on.is_none();
        }
    }
}
impl View for Mixer {
    fn name(&self) -> &'static str {
        "mixer"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn state(&self) -> String {
        let l: Vec<String> =
            self.list.iter().map(|l| format!("{} {:.0}{}", l.name, l.level * 100.0, if l.mute { " off" } else { "" })).collect();
        format!("all {:.0}{}; {}", self.all.0 * 100.0, if self.all.1 { " off" } else { "" }, l.join(", "))
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Text("←"), ""), (Cap::Text("→"), "Volume"), (Cap::Open, "On or off"), (Cap::Back, "Back")]
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if let Some((k, v)) = self.sliders.key(a, p) {
            self.set(a, k, v);
            a.sound(Sound::Move);
            return true;
        }
        false
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        if let Some((k, v)) = self.sliders.wheel(a, dy) {
            self.set(a, k, v);
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        // The buttons at the right still work.
        if let Mouse::Down(x, y) = m
            && a.ui.under(x, y).is_some_and(|s| matches!(s.act, Act::Tell(n) if n >= 100))
        {
            return false;
        }
        if let Some((k, v)) = self.sliders.mouse(a, m) {
            self.set(a, k, v);
            return true;
        }
        self.sliders.holds()
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let n = n % 100;
        if n == 0 {
            self.all.1 = !self.all.1;
            a.os.set_mute(self.all.1);
            a.sound(Sound::Choose);
        } else if let Some(l) = self.list.get_mut(n as usize - 1) {
            l.mute = !l.mute;
            let (path, off) = (l.path.clone(), l.mute);
            a.os.set_program(&path, None, Some(off));
            a.sound(if off { Sound::Untick } else { Sound::Tick });
        }
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.listen(a);
            a.ui.want = Some(id(ALL));
        } else if a.t - self.at > 0.12 && !self.sliders.holds() {
            self.listen(a);
        }
        if !a.testing {
            a.ui.wake_at(a.t + 0.12);
        }
        let k = a.px();
        a.ui.fallback = id(ALL);
        let n = self.list.len() as f32;
        let rh = slider_height(a, false) + 20.0 * k;
        let w = (560.0 * k).min(a.g.w - 40.0 * k);
        let head = 62.0 * k;
        let h = (head + rh * (n + 1.0) + 26.0 * k + if n == 0.0 { 46.0 * k } else { 0.0 }).min(a.g.h - 40.0 * k);
        let b = r((a.g.w - w) / 2.0, (a.g.h - h) / 2.0, w, h);
        a.panel(b, 22.0 * k);
        a.ui.put(&a.g, id("mixer box"), b, Act::None).mouse_only = true;
        a.g.text("Volume", b.x + 28.0 * k, b.y + 20.0 * k, font(20.0 * k).weight(700), w, white(1.0));
        self.sliders.begin();
        let mut y = b.y + head;
        let rows: Vec<(u64, String, Option<Src>, f32, bool, f32)> =
            std::iter::once((id(ALL), "This computer".to_string(), None, self.all.0, self.all.1, 0.0))
                .chain(
                    self.list.iter().map(|l| {
                        (key_of(&l.path), l.name.clone(), Some(Src::Shell(l.path.replace('/', "\\").into())), l.level, l.mute, l.now)
                    }),
                )
                .collect();
        for (i, (key, name, src, level, off, now)) in rows.into_iter().enumerate() {
            if y + rh > b.bottom() {
                break;
            }
            let s = 30.0 * k;
            let x = b.x + 26.0 * k;
            match &src {
                Some(src) => {
                    a.art(src, Size::Small, r(x, y + (rh - 20.0 * k - s) / 2.0, s, s), 0.0, (0.5, 0.5));
                }
                None => a.g.icon("monitor", x + 3.0 * k, y + (rh - 20.0 * k - s) / 2.0 + 3.0 * k, s - 6.0 * k, 2.0, white(0.95)),
            }
            let sx = x + s + 18.0 * k;
            let bw = 40.0 * k;
            let sw = b.right() - 24.0 * k - bw - 16.0 * k - sx;
            a.ui.row = 1 + i as u32;
            let said = if off { "Off".to_string() } else { format!("{:.0} %", level * 100.0) };
            self.sliders.draw(
                a,
                key,
                (sx, y, sw),
                Slide {
                    label: &name,
                    said: &said,
                    value: if off { 0.0 } else { level },
                    step: 0.05,
                    act: Act::Tell(i as u32),
                    ..Default::default()
                },
            );
            // How loud it is right now.
            if now > 0.004 && !off {
                let m = a.ui.ease(key ^ 8, (now.sqrt() * level).min(1.0), 0.09);
                let ly = y + slider_height(a, false) - 1.0 * k;
                a.g.block(r(sx, ly, (sw * m).max(3.0 * k), 3.0 * k), 1.5 * k, accent(0.9));
            }
            let c = r(b.right() - 24.0 * k - bw, y + (rh - 20.0 * k - bw) / 2.0, bw, bw);
            a.small(id(("mixer off", i)), c, "", Some(if off { "volume-x" } else { "volume-2" }), off, Act::Tell(100 + i as u32));
            y += rh;
        }
        if n == 0.0 {
            a.g.text("No other program makes a sound right now.", b.x + 28.0 * k, y + 2.0 * k, font(14.0 * k), w - 56.0 * k, QUIET);
        }
        if a.top_view_is_drawn() {
            a.draw_hints(&self.hints(a));
        }
    }
}
