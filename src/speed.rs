//! How the app itself runs, measured on your own computer: how fast it opens, what it needs, how even its movement is and how much room it
//! takes.
use crate::base::Within;
use crate::{
    app::*,
    gfx::*,
    pages::{Body, page_key},
    pics::*,
    sounds::Sound,
    ui::*,
};
use std::{collections::VecDeque, path::Path, sync::mpsc};

/// So many pictures fit into the strip.
const MANY: usize = 330;
/// The test for even movement lasts this long, in seconds.
const TEST: f64 = 5.0;
/// Files of the web pages, notes and pictures beside the program, and what they're for.
const PARTS: [(&str, &str); 4] =
    [("pictures", "Pictures kept ready"), ("history", "Older versions of notes"), ("backups", "Backups"), ("web", "Web pages")];

/// How long the pictures were apart. It only counts while someone looks.
#[derive(Default)]
pub struct Pace {
    pub on: bool,
    pub gaps: VecDeque<f32>,
    last: f64,
}
impl Pace {
    /// A picture was handed to the screen. goes_on: the next one follows at once.
    pub fn shown(&mut self, t: f64, goes_on: bool) {
        if !self.on {
            return;
        }
        if self.last > 0.0 {
            self.gaps.push_back(((t - self.last) * 1000.0) as f32);
            if self.gaps.len() > MANY {
                self.gaps.pop_front();
            }
        }
        self.last = if goes_on { t } else { 0.0 };
    }
}

/// What came out of the test.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Result5 {
    all: usize,
    late: usize,
    worst: f32,
}
/// A picture is late if the screen had to show the one before it a second time.
fn is_late(gap: f32, every: f32) -> bool {
    gap > every * 1.6
}
fn sum_up(gaps: &[f32], every: f32) -> Result5 {
    Result5 { all: gaps.len(), late: gaps.iter().filter(|g| is_late(**g, every)).count(), worst: gaps.iter().copied().fold(0.0, f32::max) }
}
/// "0.23 s"
fn secs(ms: u32) -> String {
    format!("{:.2} s", ms as f32 / 1000.0)
}

/// How many bytes a folder takes.
fn weight(dir: &Path) -> u64 {
    let Ok(l) = std::fs::read_dir(dir) else { return 0 };
    l.flatten()
        .map(|e| match e.metadata() {
            Ok(m) if m.is_dir() => weight(&e.path()),
            Ok(m) => m.len(),
            _ => 0,
        })
        .sum()
}
/// What the app takes on the disk, the largest part first.
fn weigh(data: &Path) -> Vec<(&'static str, u64)> {
    let mut l: Vec<(&'static str, u64)> = PARTS.iter().map(|p| (p.1, weight(&data.join(p.0)))).collect();
    let rest = weight(data).saturating_sub(l.iter().map(|x| x.1).sum());
    l.push(("Settings and the rest", rest));
    l.push(("The app", std::env::current_exe().and_then(std::fs::metadata).map_or(0, |m| m.len())));
    l.retain(|x| x.1 > 0);
    l.sort_by_key(|x| std::cmp::Reverse(x.1));
    l
}

#[derive(Default)]
pub struct Speed {
    body: Body,
    begun: bool,
    /// When it last looked, and how much the processor had worked until then.
    looked: f64,
    worked: f64,
    /// Once a second: the share of one core, and the memory in MB.
    past: VecDeque<(f32, f32)>,
    disk: Option<Vec<(&'static str, u64)>>,
    test: Option<f64>,
    result: Option<Result5>,
}
impl App {
    pub fn open_speed(&mut self) {
        self.s.add("speed");
        self.page(Speed::default());
        let data = self.data.clone();
        let (say, hear) = mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = say.send(weigh(&data));
            wake();
        });
        self.busy_with.push(Box::new(move |a| match hear.try_recv() {
            Ok(l) => {
                a.with_view::<Speed, _>(|s, _| s.disk = Some(l));
                false
            }
            Err(e) => e == mpsc::TryRecvError::Empty,
        }));
    }
    /// How long it took to open, from the moment Windows began to start it. In milliseconds.
    pub fn began(&mut self, ms: f64) {
        self.s.starts.push(ms.within(0.0, 60_000.0) as u32);
        let n = self.s.starts.len();
        self.s.starts.drain(..n.saturating_sub(24));
        self.s.dirty = true;
    }
}
impl Speed {
    /// Looks how much the app needs, once a second.
    fn look_again(&mut self, a: &App) {
        if a.t - self.looked < 1.0 {
            return;
        }
        let worked = crate::win::worked();
        if self.looked > 0.0 {
            self.past.push_back((((worked - self.worked) / (a.t - self.looked) * 100.0) as f32, crate::win::memory_now() as f32));
            if self.past.len() > 40 {
                self.past.pop_front();
            }
        }
        (self.looked, self.worked) = (a.t, worked);
    }
    /// Small columns at the foot of a card. The last one is now.
    fn columns(a: &mut App, b: R, l: &[f32], least: f32) {
        let most = l.iter().copied().fold(least, f32::max);
        let gap = 3.0 * a.u;
        let w = ((b.w + gap) / 24.0 - gap).max(1.5);
        for (i, v) in l.iter().rev().take(24).enumerate() {
            let h = (b.h * v / most).max(2.0 * a.u);
            a.g.block(
                r(b.right() - w - i as f32 * (w + gap), b.bottom() - h, w, h),
                (w / 2.0).min(3.0 * a.u),
                if i == 0 { accent(0.95) } else { white(0.26) },
            );
        }
    }
    fn card(a: &mut App, b: R, title: &str, value: &str, about: &str, l: &[f32], least: f32) {
        let (u, pad) = (a.u, a.m(14.0, 24.0));
        a.g.glass(b, 18.0 * u, GLASS, 0.08);
        a.g.text(title, b.x + pad, b.y + pad * 0.8, font(a.m(12.5, 16.0)).weight(500), b.w - pad * 2.0, QUIET);
        let big = font(a.m(26.0, 42.0)).weight(600).digits();
        a.g.text(value, b.x + pad, b.y + pad * 0.8 + a.m(18.0, 26.0), big, b.w - pad * 2.0, white(1.0));
        let small = font(a.m(11.5, 14.5));
        let w = a.g.words(about, small.lines(2), b.w - pad * 2.0);
        a.g.say(&w, b.x + pad, b.bottom() - pad * 0.8 - w.h, QUIET);
        let half = b.w * 0.42;
        Self::columns(a, r(b.right() - pad - half, b.y + pad * 0.9, half, a.m(34.0, 52.0)), l, least);
    }
}
impl View for Speed {
    fn name(&self) -> &'static str {
        "speed"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!(
            "{} seconds, {}",
            self.past.len(),
            if self.test.is_some() { "testing".into() } else { self.result.map_or("no result".into(), |x| format!("{} pictures", x.all)) }
        )
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn leave(&mut self, a: &mut App) {
        a.pace.on = false;
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => {
                a.pace.gaps.clear();
                self.result = None;
                self.test = Some(a.t);
                a.sound(Sound::Choose);
            }
            2 => {
                crate::kept::clear(&a.data.join("pictures"));
                if let Some(l) = &mut self.disk {
                    l.retain(|x| x.0 != PARTS[0].1);
                }
                a.sound(Sound::Untick);
                a.toasts.with("images", "The pictures are gone. They're made again when you need them.", Act::None);
            }
            3 => {
                let p = std::path::absolute(&a.data).unwrap_or(a.data.clone());
                a.open_outside(&p.to_string_lossy());
            }
            _ => {}
        }
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let begin = !std::mem::replace(&mut self.begun, true);
        a.pace.on = true;
        self.look_again(a);
        a.ui.wake_at(self.looked + 1.01);
        let y = a.page_head("How it runs", "", vec![]);
        let (test, empty, folder) = (id("speed test"), id("speed empty"), id("speed folder"));
        a.ui.fallback = test;
        if begin {
            a.ui.want = Some(test);
        }
        let wide = (w - edge * 2.0).min(1560.0 * u);
        let gap = 16.0 * u;
        self.body.follow(a, h - y);
        let (card, strip) = (a.m(128.0, 186.0), a.m(236.0, 350.0));
        let ts = a.m(15.0, 20.0);
        let row = a.m(24.0, 34.0);
        let parts = self.disk.as_ref().map_or(0, |l| l.len());
        let total = card + gap + strip + gap * 2.0 + a.m(74.0, 104.0) + parts as f32 * row + a.m(150.0, 200.0);
        let at = self.body.scroll.step(&mut a.ui, total - (h - y));
        self.body.begin(a, y);
        let mut cy = y + 6.0 * u - at;

        // What it needs.
        let cw = (wide - gap * 2.0) / 3.0;
        let starts: Vec<f32> = a.s.starts.iter().map(|s| *s as f32).collect();
        let last = a.s.starts.last().copied();
        let usual = (a.s.starts.len() > 2).then(|| a.s.starts.iter().sum::<u32>() / a.s.starts.len() as u32);
        let about = usual.map_or("From your click until you see your menu.".to_string(), |n| {
            format!("From your click until you see your menu. Usually {}.", secs(n))
        });
        Self::card(a, r(edge, cy, cw, card), "Opened in", &last.map_or("–".into(), secs), &about, &starts, 400.0);
        let (now, memory) = self.past.back().copied().unwrap_or((0.0, crate::win::memory_now() as f32));
        let mem: Vec<f32> = self.past.iter().map(|p| p.1).collect();
        Self::card(
            a,
            r(edge + cw + gap, cy, cw, card),
            "Memory",
            &format!("{memory:.0} MB"),
            "Less once you leave it alone. Websites you open here come on top.",
            &mem,
            60.0,
        );
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let load: Vec<f32> = self.past.iter().map(|p| p.0).collect();
        Self::card(
            a,
            r(edge + (cw + gap) * 2.0, cy, cw, card),
            "Processor",
            &if self.past.is_empty() { "–".to_string() } else { format!("{now:.1} %") },
            &format!("Of one of your {cores} cores. This page itself needs a little."),
            &load,
            10.0,
        );
        cy += card + gap;

        // How even it moves.
        let b = r(edge, cy, wide, strip);
        a.g.glass(b, 18.0 * u, GLASS, 0.08);
        let pad = a.m(16.0, 28.0);
        let every = (a.ui.every * 1000.0) as f32;
        if let Some(start) = self.test {
            if a.t - start >= TEST {
                self.test = None;
                // The strip only holds the last ones, so the test counts what it holds.
                let l: Vec<f32> = a.pace.gaps.iter().copied().collect();
                self.result = Some(sum_up(&l, every));
                a.sound(Sound::Saved);
            } else {
                a.ui.moving = true;
            }
        }
        a.g.text("Even movement", b.x + pad, b.y + pad * 0.8, font(ts).weight(600), b.w * 0.5, white(1.0));
        let rate = if every > 0.0 { (1000.0 / every).round() } else { 0.0 };
        let said = match (self.test, self.result) {
            (Some(s), _) => format!("Testing, {} seconds left", (TEST - (a.t - s)).ceil().max(1.0)),
            (_, Some(x)) if x.all > 0 => format!(
                "{:.1} % of the last {} pictures were in time. The longest gap was {:.0} ms.",
                (x.all - x.late) as f32 / x.all as f32 * 100.0,
                x.all,
                x.worst
            ),
            _ if rate < 1.0 => "The test shows whether every picture is there in time.".into(),
            _ => format!("Your screen shows {rate:.0} pictures a second. The test shows whether each of them is there in time."),
        };
        a.g.text(&said, b.x + pad, b.y + pad * 0.8 + ts * 1.45, font(a.m(12.5, 16.0)).lines(2), b.w - pad * 2.0 - a.m(150.0, 230.0), QUIET);
        a.ui.row = 5;
        let label = if self.result.is_some() { "Test again" } else { "Test it" };
        let bw = a.pill_width(label, true);
        let bh = a.m(38.0, 56.0);
        let by = b.y + pad * 0.7;
        a.pill(test, (b.right() - pad - bw, by), label, Some("gauge"), bw, false, Act::Tell(1));
        self.body.at(test, 0.0, card + gap + bh + pad);
        // A tile that goes from side to side.
        let track = r(b.x + pad, b.y + a.m(76.0, 112.0), b.w - pad * 2.0, a.m(62.0, 92.0));
        let s = track.h;
        let k = self.test.map_or(0.0, |start| (0.5 - 0.5 * ((a.t - start) / TEST * std::f64::consts::TAU * 2.0).cos()) as f32);
        a.g.block(r(track.x, track.cy() - u, track.w, 2.0 * u), u, white(0.10));
        a.art(
            &Src::Paint("landscape", "How it runs".into(), None),
            Size::Tile,
            r(track.x + (track.w - s) * k, track.y, s, s),
            14.0 * u,
            (0.5, 0.5),
        );
        // How long each picture took to come.
        let bars = r(track.x, track.bottom() + 14.0 * u, track.w, b.bottom() - pad * 0.8 - track.bottom() - 14.0 * u);
        let step = bars.w / MANY as f32;
        let full = every.max(1.0) * 4.0;
        let line = bars.bottom() - bars.h / 4.0;
        a.g.block(r(bars.x, line - 0.5 * u, bars.w, u.max(1.0)), 0.0, white(0.16));
        let n = a.pace.gaps.len();
        for i in 0..n {
            let g = a.pace.gaps[i];
            let bh = (bars.h * (g / full).min(1.0)).max(1.0);
            let c = if !is_late(g, every) {
                white(0.42)
            } else if g < every * 3.0 {
                SOON
            } else {
                LATE
            };
            a.g.fill(r(bars.right() - (n - i) as f32 * step, bars.bottom() - bh, (step - 0.6 * u).max(1.0), bh), c);
        }
        if n == 0 {
            a.g.text("The line is how long your screen waits for each picture.", bars.x, bars.y, font(a.m(11.5, 14.5)), bars.w, QUIET);
        }
        cy += strip + gap * 2.0;

        // Where it takes room.
        if let Some(l) = &self.disk {
            let all: u64 = l.iter().map(|x| x.1).sum();
            a.g.text(&format!("{} on your disk", crate::settings::megabytes(all)), edge, cy, font(ts).weight(600), wide, white(1.0));
            cy += ts * 1.7;
            let bar = r(edge, cy, wide, a.m(12.0, 18.0));
            let shades = [0.92, 0.6, 0.42, 0.3, 0.2, 0.13];
            let grown = a.ui.ease_from(id("speed disk"), 0.0, 1.0, 0.5);
            let mut x = bar.x;
            for (i, (_, n)) in l.iter().enumerate() {
                let bw = (bar.w * (*n as f32 / all.max(1) as f32) * grown).max(3.0 * u);
                a.g.block(r(x, bar.y, bw - 2.0 * u, bar.h), 4.0 * u, if i == 0 { accent(0.95) } else { white(shades[i.min(5)]) });
                x += bw;
            }
            cy += bar.h + 14.0 * u;
            let small = font(a.m(13.0, 17.0));
            let names = l.iter().map(|x| a.g.wide(x.0, small)).fold(0.0, f32::max) + 40.0 * u;
            for (i, (name, n)) in l.iter().enumerate() {
                let s = 11.0 * u;
                a.g.block(r(edge, cy + row / 2.0 - s / 2.0, s, s), 3.0 * u, if i == 0 { accent(0.95) } else { white(shades[i.min(5)]) });
                a.g.text(name, edge + 24.0 * u, cy + row * 0.5 - small.size * 0.68, small, wide, white(0.92));
                a.g.text(
                    &crate::settings::megabytes(*n),
                    edge + 24.0 * u + names,
                    cy + row * 0.5 - small.size * 0.68,
                    small.digits(),
                    wide,
                    QUIET,
                );
                cy += row;
            }
            cy += 14.0 * u;
            a.ui.row = 60;
            let label = "Empty the pictures";
            let bw = a.pill_width(label, true);
            let b1 = a.pill(empty, (edge, cy), label, Some("trash-2"), bw, false, Act::Tell(2));
            let label = "Open folder";
            let bw = a.pill_width(label, true);
            let b2 = a.pill(folder, (b1.right() + 10.0 * u, cy), label, Some("folder-open"), bw, false, Act::Tell(3));
            for (k, b) in [(empty, b1), (folder, b2)] {
                self.body.at(k, cy - y + at - 200.0 * u, b.bottom() - y + at);
            }
        }
        self.body.end(a, &self.hints(a));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_only_while_someone_looks() {
        let mut p = Pace::default();
        p.shown(1.0, true);
        p.shown(1.1, true);
        assert!(p.gaps.is_empty());
        p.on = true;
        for i in 0..5 {
            p.shown(2.0 + i as f64 * 0.006, i < 4);
        }
        // After a rest the wait before the next picture doesn't count.
        p.shown(9.0, true);
        assert_eq!(p.gaps.len(), 4);
        assert!(p.gaps.iter().all(|g| (g - 6.0).abs() < 0.01));
    }
    #[test]
    fn late_ones() {
        let r = sum_up(&[6.0, 6.1, 12.2, 5.9, 30.0], 6.06);
        assert_eq!(r, Result5 { all: 5, late: 2, worst: 30.0 });
        assert_eq!(sum_up(&[], 6.0).all, 0);
        assert_eq!(secs(226), "0.23 s");
    }
    #[test]
    fn weighs_folders() {
        let d = std::env::temp_dir().join("cm-weigh-test");
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("pictures/deep")).unwrap();
        std::fs::write(d.join("pictures/deep/a.pic"), [0u8; 3000]).unwrap();
        std::fs::write(d.join("settings.json"), [0u8; 500]).unwrap();
        let l = weigh(&d);
        assert_eq!(l.iter().find(|x| x.0 == "Pictures kept ready").unwrap().1, 3000);
        assert_eq!(l.iter().find(|x| x.0 == "Settings and the rest").unwrap().1, 500);
        assert!(l.windows(2).all(|w| w[0].1 >= w[1].1));
        let _ = std::fs::remove_dir_all(&d);
    }
}
