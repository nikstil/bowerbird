//! A large clock over a slow picture, for a second screen or while you're away: with the weather, the sound and what's next.
use crate::{app::*, base::*, gfx::*, pics::*, sounds::Sound, ui::*};

pub struct Ambient {
    /// Your own pictures behind it, or the painting of the look.
    pictures: Vec<(Src, String)>,
    at: usize,
    since: f64,
    /// When something was last touched: only then the keys are shown.
    seen: f64,
    from: Option<(f32, f32)>,
    /// It came by itself, so anything ends it.
    alone: bool,
}
const PAINTINGS: [(&str, usize); 8] =
    [("aurora", 7), ("crests", 6), ("horizon", 10), ("contours", 4), ("lights", 1), ("forest", 2), ("halo", 8), ("ribbons", 11)];
/// Each picture stays this long, in seconds.
const STAY: f64 = 45.0;

impl App {
    pub fn open_ambient(&mut self, alone: bool) {
        let pictures = PAINTINGS.iter().map(|(p, c)| (Src::Paint(p, format!("ambient {p}"), Some(*c)), String::new())).collect();
        let at = (self.now.div_euclid(DAY) as usize) % PAINTINGS.len();
        self.s.add("ambient");
        self.open_box(Box::new(Ambient { pictures, at, since: self.t, seen: self.t, from: None, alone }), true);
    }
}
impl Ambient {
    fn turn(&mut self, a: &mut App, d: i32) {
        self.at = (self.at as i32 + d).rem_euclid(self.pictures.len() as i32) as usize;
        self.since = a.t;
        self.seen = a.t;
    }
    /// What happens next: something planned, or the next exam or day you wait for.
    fn next(&self, a: &mut App) -> Option<String> {
        if let Some((said, _)) = a.next_said() {
            return Some(said);
        }
        let today = a.now.div_euclid(DAY);
        let exam = a.facts.exams.first().map(|e| (days_between(a.now, e.due.at), e.title.clone()));
        let day = a.s.counts_to.iter().find(|c| c.day >= today).map(|c| (c.day - today, c.title.clone()));
        let (n, title) = [exam, day].into_iter().flatten().min_by_key(|x| x.0)?;
        Some(match n {
            0 => format!("{title} today"),
            1 => format!("{title} tomorrow"),
            n => format!("{title} in {n} days"),
        })
    }
}
impl View for Ambient {
    fn name(&self) -> &'static str {
        "ambient"
    }
    fn state(&self) -> String {
        format!("picture {}", self.at)
    }
    fn closing(&self) -> Sound {
        Sound::Home
    }
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn look(&self, _a: &App) -> Look {
        Look { dim: 0.16, ..Default::default() }
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        self.pictures.get(self.at).map(|p| p.0.clone())
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        vec![
            (Cap::Text("←"), ""),
            (Cap::Text("→"), "Picture"),
            (Cap::Text("↑"), if a.scape_plays() { "Another sound" } else { "Sound" }),
            (Cap::Text("↓"), "Silence"),
            (Cap::Back, "Back"),
        ]
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, u) = (a.g.w, a.g.h, a.u);
        a.ui.put(&a.g, id("ambient"), r(-9.0, -9.0, 1.0, 1.0), Act::None).first = true;
        a.ui.fallback = id("ambient");
        a.no_mouse = a.t - self.seen > 3.0;
        if a.t - self.since > STAY && !a.testing {
            self.at = (self.at + 1) % self.pictures.len();
            self.since = a.t;
        }
        a.ui.wake_at(self.since + STAY);
        a.ui.wake_at(a.t + 60.0 - a.now.rem_euclid(60) as f64);
        // It moves a little every minute, so nothing burns into the screen.
        let minute = a.now.div_euclid(60);
        let (dx, dy) = (
            a.ui.ease(id("ambient x"), ((minute * 37 % 61) - 30) as f32, 4.0) * u,
            a.ui.ease(id("ambient y"), ((minute * 53 % 41) - 20) as f32, 4.0) * u,
        );
        let come = smooth(a.ui.since(self.since.min(self.seen), 0.0, 0.9));
        a.g.blend(r(0.0, 0.0, w, h), 0.0, (0.0, h), (0.0, h * 0.2), &[(0.0, night(0.5)), (1.0, night(0.08))]);
        a.g.save();
        a.g.fade(come);
        let size = (h * 0.30).min(w * 0.20);
        let words = clock(a.now);
        let t = a.g.words(&words, font(size).weight(250).digits().height(1.0).apart(-0.03), w);
        let (cx, cy) = (w / 2.0 + dx, h * 0.44 + dy);
        a.g.say(&t, cx - t.w / 2.0, cy - t.h / 2.0, white(0.97));
        // The seconds as a thin line below it.
        let line = size * 1.5;
        let part = a.now.rem_euclid(60) as f32 / 60.0;
        let ly = cy + size * 0.60;
        a.g.block(r(cx - line / 2.0, ly, line, 2.0 * u), u, white(0.16));
        let k = a.ui.ease(id("ambient secs"), part, 0.9);
        a.g.block(r(cx - line / 2.0, ly, (line * k).max(2.0 * u), 2.0 * u), u, accent(0.9));
        a.ui.wake_at(a.t + 1.0);
        let small = a.m(16.0, 27.0);
        let date = a.g.words(&long_date(a.now), font(small).weight(500), w);
        a.g.say(&date, cx - date.w / 2.0, ly + 22.0 * u, white(0.92));
        if let Some(n) = self.next(a) {
            let t = a.g.words(&n, font(small * 0.72).weight(450), w * 0.8);
            a.g.say(&t, cx - t.w / 2.0, ly + 26.0 * u + date.h, QUIET);
        }
        // What's playing, small at the bottom.
        let music = a
            .playing
            .now
            .as_ref()
            .filter(|h| h.on)
            .map(|h| if h.artist.is_empty() { h.title.clone() } else { format!("{}  ·  {}", h.title, h.artist) });
        let said = music.map(|m| ("music", m)).or_else(|| a.scape_plays().then(|| ("cloud-rain", a.scape_name())));
        if let Some((icon, said)) = said.filter(|s| !s.1.is_empty()) {
            let f = font(small * 0.66).weight(500);
            let s = small * 0.72;
            let tw = a.g.wide(&said, f).min(w * 0.7);
            let x = cx - (tw + s + 12.0 * u) / 2.0;
            let y = h - 118.0 * u + dy;
            a.g.icon(icon, x, y + small * 0.08, s, 2.0, white(0.8));
            a.g.text(&said, x + s + 12.0 * u, y, f, tw + 4.0, white(0.85));
        }
        a.g.restore();
        if a.t - self.seen < 5.0 && a.top_view_is_drawn() && !self.alone {
            a.draw_hints(&self.hints(a));
            a.ui.wake_at(self.seen + 5.0);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.alone {
            a.close(false);
            return true;
        }
        self.seen = a.t;
        match p.key {
            Key::Left => self.turn(a, -1),
            Key::Right | Key::Enter => self.turn(a, 1),
            Key::Up => {
                if a.scape_plays() {
                    a.next_place();
                } else {
                    a.turn_scape(true);
                }
            }
            Key::Down => a.turn_scape(false),
            Key::Esc | Key::Back => a.close(false),
            // The keys for music and sound still work.
            Key::Char('p' | 'm' | 'r') | Key::F(_) | Key::Space => return false,
            _ => {}
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, _dy: f32) {
        a.close(false);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Move(x, y) => {
                let (x0, y0) = *self.from.get_or_insert((x, y));
                if (x - x0).hypot(y - y0) > 14.0 * a.dpi {
                    if self.alone {
                        a.close(false)
                    } else {
                        self.seen = a.t
                    }
                    self.from = Some((x, y));
                }
            }
            Mouse::Down(..) => a.close(false),
            Mouse::Up(..) => {}
        }
        true
    }
}
