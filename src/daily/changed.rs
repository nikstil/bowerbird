//! What changed in your notes: today, yesterday and before that. What the app changed itself can be taken back.
use super::*;

impl App {
    pub fn open_changed(&mut self) {
        self.s.add("changed");
        self.page(ChangedPage::default());
    }
}
/// A note that changed.
struct Item {
    path: String,
    time: i64,
    /// Lines that came and lines that went since that day began, if an older version from then was kept.
    lines: Option<(usize, usize)>,
    versions: usize,
    /// How it was before the first change of that day.
    before: Option<std::path::PathBuf>,
}
#[derive(Default)]
pub struct ChangedPage {
    body: Body,
    begun: bool,
    list: Vec<Item>,
}
fn row_key(p: &str) -> u64 {
    id(("changed", p))
}
/// How many lines are new, and how many are gone.
fn compare(old: &str, new: &str) -> (usize, usize) {
    let mut count: std::collections::HashMap<&str, i64> = Default::default();
    for l in new.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        *count.entry(l).or_default() += 1;
    }
    for l in old.lines().map(str::trim_end).filter(|l| !l.is_empty()) {
        *count.entry(l).or_default() -= 1;
    }
    (count.values().filter(|n| **n > 0).sum::<i64>() as usize, -count.values().filter(|n| **n < 0).sum::<i64>() as usize)
}
impl ChangedPage {
    fn read(&mut self, a: &App) {
        let today = a.now.div_euclid(DAY);
        let mut notes: Vec<&std::sync::Arc<Note>> =
            a.v.notes.values().filter(|n| n.time.div_euclid(DAY) > today - 14 && !n.path.starts_with("Templates/")).collect();
        notes.sort_by_key(|n| std::cmp::Reverse(n.time));
        // (What's known of a note stays true until it's changed again.)
        let mut known: std::collections::HashMap<String, Item> = self.list.drain(..).map(|i| (i.path.clone(), i)).collect();
        self.list = notes
            .into_iter()
            .take(80)
            .map(|n| {
                if let Some(i) = known.remove(&n.path).filter(|i| i.time == n.time) {
                    return i;
                }
                let day = iso(n.time);
                let of_day: Vec<_> = a.v.versions(&n.path).into_iter().filter(|v| v.0.starts_with(&day)).collect();
                // The oldest one of that day is how the day began.
                let before = of_day.last().map(|v| v.1.clone());
                let lines = before.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).map(|t| compare(&t, &n.text));
                Item { path: n.path.clone(), time: n.time, lines, versions: of_day.len(), before }
            })
            .collect();
    }
    fn take_back(&mut self, a: &mut App, i: usize) {
        let Some(it) = self.list.get(i) else { return };
        let Some(old) = it.before.as_ref().and_then(|f| std::fs::read_to_string(f).ok()) else {
            a.sound(Sound::End);
            return a.toasts.with("history", "Another program changed this one, so there's no older version here.", Act::None);
        };
        let name = stem(&it.path).to_string();
        let path = it.path.clone();
        if a.change(&path, &format!("{name} is as you left it."), |_| Some(old)) {
            a.sound(Sound::Saved);
            a.toasts.take_back();
            a.toasts.with("history", format!("{name} is as it was that morning. Ctrl+Z undoes this."), act(|a| a.undo()));
        }
    }
    fn on(&self, a: &App) -> Option<usize> {
        self.list.iter().position(|i| row_key(&i.path) == a.ui.focus)
    }
}
impl View for ChangedPage {
    fn name(&self) -> &'static str {
        "changed"
    }
    fn state(&self) -> String {
        self.list.iter().map(|i| format!("{} {:?} {}", stem(&i.path), i.lines, i.versions)).collect::<Vec<_>>().join(" | ")
    }
    fn changed(&mut self, a: &mut App) {
        self.read(a);
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Open")];
        if self.on(a).is_some_and(|i| self.list[i].before.is_some()) {
            l.push((Cap::Tick, "Take it back"));
        }
        l.extend([(Cap::Options, "Older versions"), (Cap::Back, "Back")]);
        l
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if !std::mem::replace(&mut self.begun, true) {
            self.read(a);
            a.ui.want = Some(self.list.first().map_or(id("page back"), |i| row_key(&i.path)));
        }
        a.ui.fallback = self.list.first().map_or(id("page back"), |i| row_key(&i.path));
        let today = a.now.div_euclid(DAY);
        let n = self.list.iter().filter(|i| i.time.div_euclid(DAY) == today).count();
        let y = a.page_head(
            "What changed",
            &if n == 0 { "Nothing yet today".to_string() } else { format!("{} today", amount(n, "note")) },
            vec![],
        );
        let wide = (w - edge * 2.0).min(1180.0 * u);
        let rh = a.m(58.0, 80.0);
        let head = a.m(34.0, 46.0);
        let day_of = |t: i64| t.div_euclid(DAY);
        let heads = self.list.iter().enumerate().filter(|(i, it)| *i == 0 || day_of(self.list[*i - 1].time) != day_of(it.time)).count();
        let all = self.list.len() as f32 * (rh + 8.0 * u) + heads as f32 * head + 100.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        if self.list.is_empty() {
            a.g.text("No note has changed in the last two weeks.", edge, y + 8.0 * u, font(a.m(15.0, 20.0)), wide, QUIET);
        }
        let mut cy = y - at;
        for i in 0..self.list.len() {
            let it = &self.list[i];
            let day = day_of(it.time);
            if i == 0 || day_of(self.list[i - 1].time) != day {
                let t = match today - day {
                    0 => "Today".to_string(),
                    1 => "Yesterday".into(),
                    _ => long_date(it.time),
                };
                a.g.text(&t, edge + 4.0 * u, cy + head * 0.24, font(a.m(13.0, 17.0)).weight(600), wide, QUIET);
                cy += head;
            }
            let b = r(edge, cy, wide, rh);
            cy += rh + 8.0 * u;
            let key = row_key(&it.path);
            self.body.at(key, b.y - y + at, b.bottom() - y + at);
            if i > 0 && !self.body.near(a, key, b.y - y + at, b.bottom() - y + at) {
                continue;
            }
            let (p, q) = (it.path.clone(), it.path.clone());
            a.ui.row = 10 + i as u32;
            {
                let s = a.ui.put(&a.g, key, b, act(move |a| a.open_note(&p, None)));
                s.alt = act(move |a| a.older(&q));
                s.first = true;
            }
            if b.bottom() < y - 20.0 * u || b.y > h {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.card_glass(b, hot, 14.0 * u);
            let note = a.note_item(&it.path);
            let ih = rh - 16.0 * u;
            let f = a.focal(&it.path);
            a.art(&note.picture().clone(), Size::Small, r(b.x + 8.0 * u, b.y + 8.0 * u, ih * 1.5, ih), 8.0 * u, f);
            let x = b.x + ih * 1.5 + 26.0 * u;
            let ts = a.m(14.5, 19.0);
            let bw = a.m(96.0, 128.0);
            let room = b.right() - x - bw - 180.0 * u;
            a.g.text(&note.title, x, b.cy() - ts * 1.42, font(ts).weight(600), room, white(1.0));
            let about = [
                Some(clock(it.time)),
                a.v.section_of(&it.path).map(|s| last(&s).to_string()),
                (it.versions > 0).then(|| amount(it.versions, "older version")),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join("   ·   ");
            a.g.text(&about, x, b.cy() + ts * 0.12, font(ts * 0.8), room, QUIET);
            // How much came and went.
            let mut lx = b.right() - bw - 30.0 * u;
            if let Some((plus, minus)) = it.lines {
                for (t, c) in [(format!("−{minus}"), LATE), (format!("+{plus}"), rgba(150, 232, 170, 1.0))] {
                    let f = font(ts * 0.88).weight(600).digits();
                    let tw = a.g.wide(&t, f);
                    lx -= tw;
                    a.g.text(&t, lx, b.cy() - ts * 0.62, f, tw + 4.0, c);
                    lx -= 14.0 * u;
                }
            }
            if it.before.is_some() {
                let bh = a.m(30.0, 38.0);
                a.small(
                    id(("take back", i)),
                    r(b.right() - bw - 12.0 * u, b.cy() - bh / 2.0, bw, bh),
                    "Take back",
                    Some("undo-2"),
                    false,
                    Act::Tell(100 + i as u32),
                );
                if let Some(s) = a.ui.spot_mut(id(("take back", i))) {
                    s.mouse_only = true;
                }
            }
            a.ring(key, b, 14.0 * u);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= 100 {
            self.take_back(a, (n - 100) as usize);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain()
            && p.key == Key::Char('x')
            && let Some(i) = self.on(a)
        {
            self.take_back(a, i);
            return true;
        }
        crate::pages::page_key(a, &mut self.body, p)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn lines_that_came_and_went() {
        assert_eq!(super::compare("a\nb\nc\n", "a\nc\nd\ne\n"), (2, 1));
        assert_eq!(super::compare("a\r\nb\r\n", "a\nb\n"), (0, 0));
        assert_eq!(super::compare("", "a\na\n"), (2, 0));
    }
}
