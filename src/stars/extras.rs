//! What you can do with the map besides flying around: light up some of the notes, go back in time, find the way from one note to another,
//! pick several, go on a tour, come back to places, read a note right there and keep it all as a picture.
use super::lay::THEMES;
use super::page::*;
use super::*;
use crate::base::Within;
use crate::md;
use crate::open::{fits, words_of};

/// What makes notes light up.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Light {
    #[default]
    None,
    Fresh,
    New,
    Dusty,
    Long,
    Linked,
    Todos,
    Alone,
    Missing,
    Bare,
}
pub const LIGHTS: [(Light, &str, &str); 9] = [
    (Light::Fresh, "clock", "Changed lately"),
    (Light::New, "sparkles", "New since last time"),
    (Light::Dusty, "hourglass", "Not opened for long"),
    (Light::Long, "text", "The longest"),
    (Light::Linked, "waypoints", "The most linked"),
    (Light::Todos, "list-checks", "With open to-dos"),
    (Light::Alone, "unlink", "Linked with nothing"),
    (Light::Missing, "circle-dashed", "Named, but no note yet"),
    (Light::Bare, "image-off", "Without a picture"),
];
/// A note that's read right on the map.
pub struct Reading {
    pub path: String,
    /// How large and how far in each piece of text is, and the text.
    pub list: Vec<(u8, usize, md::Text)>,
    pub scroll: f32,
    pub to: f32,
    pub tall: f32,
    pub glide: Glider,
}
pub struct Tour {
    pub stops: Vec<usize>,
    pub at: usize,
    pub next: f64,
}
#[derive(Default)]
pub struct Extras {
    /// The row of themes at the bottom, how far it's in, and a small picture of each.
    pub themes: bool,
    pub strip: f32,
    /// How high the bar below the map is, while it comes and goes.
    pub bar: f32,
    pub small: Vec<Option<(u64, Rc<super::lay::Laid>)>>,
    pub small_door: Option<std::sync::mpsc::Receiver<(usize, super::lay::Laid)>>,
    pub small_for: u64,
    pub clicked: f64,
    pub picked: HashSet<usize>,
    /// The notes on the way from one to another.
    pub way: Vec<usize>,
    pub touring: Option<Tour>,
    /// How far back in time: 1 is now. And whether it's running.
    pub time: Option<f32>,
    pub playing: bool,
    pub reading: Option<Reading>,
    pub light: Light,
    /// How much each note lights up, and for which map and light that was worked out.
    pub levels: Vec<f32>,
    levels_for: (u64, Light),
    /// The notes you were at, and where among them you are.
    trail: Vec<String>,
    at: usize,
    walking: bool,
}
impl Extras {
    pub fn state(&self) -> String {
        format!(
            "light {:?} ({}) | time {} | way {} | picked {} | tour {} | reading {} | themes {} | trail {}/{}",
            self.light,
            self.levels.iter().filter(|l| **l > 0.01).count(),
            self.time.map_or("-".into(), |t| format!("{t:.2}")),
            self.way.len(),
            self.picked.len(),
            self.touring.as_ref().map_or("-".into(), |t| format!("{}/{}", t.at + 1, t.stops.len())),
            self.reading.as_ref().map_or("-", |r| stem(&r.path)),
            self.themes,
            self.at,
            self.trail.len(),
        )
    }
    pub fn remember(&mut self, path: String) {
        if self.walking || path.is_empty() || self.trail.get(self.at.wrapping_sub(1)) == Some(&path) {
            return;
        }
        self.trail.truncate(self.at);
        self.trail.push(path);
        if self.trail.len() > 200 {
            self.trail.remove(0);
        }
        self.at = self.trail.len();
    }
}
/// A note's text with one more tag.
fn with_tag(text: &str, tag: &str) -> Option<String> {
    let n = Note::read("x.md", 0, text.to_string());
    let mut all: Vec<String> = n
        .props
        .iter()
        .filter(|p| p.0.eq_ignore_ascii_case("tags") || p.0.eq_ignore_ascii_case("tag"))
        .flat_map(|p| p.1.iter().map(|t| t.trim_start_matches('#').to_string()))
        .filter(|t| !t.is_empty())
        .collect();
    if all.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
        return None;
    }
    all.push(tag.into());
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let line = format!("tags: [{}]", all.join(", "));
    let bare = with_prop(&with_prop(text, "tags", None), "tag", None);
    Some(match bare.strip_prefix("---").and_then(|r| r.strip_prefix(nl)) {
        Some(rest) if Note::read("x.md", 0, bare.clone()).body > 0 => format!("---{nl}{line}{nl}{rest}"),
        _ => format!("---{nl}{line}{nl}---{nl}{bare}"),
    })
}
/// "3 January 2027"
/// Where a menu opens: below its button at the top, also when a key opened it.
fn under(a: &App, n: u32) -> R {
    a.ui.spots.iter().find(|s| matches!(s.act, Act::Tell(x) if x == n)).map_or_else(|| a.options_place(true), |s| s.r)
}
pub fn day_of(t: i64) -> String {
    let (y, m, d) = civil(t);
    format!("{d} {} {y}", MONTHS[m as usize - 1])
}

impl SkyPage {
    /// How much each note lights up.
    pub fn light_up(&mut self, a: &App) {
        let want = (self.map, self.extras.light);
        if self.extras.levels_for == want {
            return;
        }
        self.extras.levels_for = want;
        let (sky, now) = (self.sky.clone(), a.now);
        let light = self.extras.light;
        let most = |f: &dyn Fn(&Star) -> usize| sky.stars.iter().map(f).max().unwrap_or(1).max(1) as f32;
        let (words, links) = (most(&|s| s.words), most(&|s| if s.hub { 0 } else { s.near.len() }));
        let opened: HashMap<&str, i64> =
            if light == Light::Dusty { a.s.opened.iter().map(|o| (o.0.as_str(), o.1)).collect() } else { HashMap::new() };
        let touched = |s: &Star| s.time.max(opened.get(s.path.as_str()).copied().unwrap_or(0));
        let oldest = sky.stars.iter().filter(|s| !s.ghost()).map(touched).min().unwrap_or(now);
        let since = a.s.sky.looked.0;
        self.extras.levels = sky
            .stars
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let real = !s.ghost();
                match light {
                    Light::None => 1.0,
                    Light::Fresh if real => (1.0 - (now - s.time).max(0) as f32 / (30.0 * DAY as f32)).max(0.0),
                    Light::New if real => (since > 0 && self.made[i] > since) as u8 as f32,
                    Light::Dusty if real => {
                        let k = (now - touched(s)) as f32 / (now - oldest).max(1) as f32;
                        ((k - 0.45) / 0.55).within(0.0, 1.0)
                    }
                    Light::Long => (s.words as f32 / words).sqrt().powf(1.4),
                    Light::Linked => {
                        if s.hub {
                            1.0
                        } else {
                            (s.near.len() as f32 / links).powf(0.8)
                        }
                    }
                    Light::Todos => {
                        if s.todos > 0 {
                            0.55 + (s.todos as f32 * 0.09).min(0.45)
                        } else {
                            0.0
                        }
                    }
                    Light::Alone => (real && s.near.is_empty() && !s.hub) as u8 as f32,
                    Light::Missing => !real as u8 as f32,
                    Light::Bare => (real && !s.picture) as u8 as f32,
                    _ => 0.0,
                }
            })
            .collect();
    }
    pub fn new_since(&self, a: &App) -> usize {
        let since = a.s.sky.looked.0;
        if since == 0 {
            return 0;
        }
        (0..self.sky.stars.len()).filter(|i| !self.sky.stars[*i].ghost() && self.made.get(*i).is_some_and(|m| *m > since)).count()
    }
    fn set_light(&mut self, a: &mut App, l: Light) {
        a.s.add("sky lights");
        self.extras.light = l;
        a.sound(Sound::Section);
        self.light_up(a);
        if l != Light::None {
            let n = self.extras.levels.iter().filter(|l| **l > 0.01).count();
            if n == 0 {
                a.toasts.plain("None of these notes are like that.");
                self.extras.light = Light::None;
            }
        }
    }
    fn lights(&mut self, a: &mut App) {
        let mut o = Options::new("Light up", under(a, LIGHT));
        for (l, icon, name) in LIGHTS {
            let on = self.extras.light == l;
            o.add(if on { "check" } else { icon }, name, move |a| {
                a.with_view::<SkyPage, _>(|v, a| v.set_light(a, if on { Light::None } else { l }));
            });
        }
        if self.extras.light != Light::None {
            o.gap();
            o.add("x", "All of them again", |a| {
                a.with_view::<SkyPage, _>(|v, a| v.set_light(a, Light::None));
            });
        }
        a.open(o);
    }

    /* ---------- The way from one note to another ---------- */

    pub fn ask_way(&mut self, a: &mut App, from: usize) {
        a.s.add("sky way");
        let sky = self.sky.clone();
        let mut list: Vec<usize> = (0..sky.stars.len()).filter(|i| *i != from && !sky.stars[*i].ghost()).collect();
        list.sort_by_key(|i| (sky.stars[*i].hub, std::cmp::Reverse(sky.stars[*i].time)));
        let list = list.into_iter().map(|i| sky.stars[i].path.clone()).collect();
        let start = sky.stars[from].key();
        a.note_box(&format!("From {} to…", sky.stars[from].name), list, None, move |a, p| {
            let (start, p) = (start.clone(), p.to_string());
            a.with_view::<SkyPage, _>(|v, a| {
                let at = |k: &str| v.sky.stars.iter().position(|s| s.key() == k);
                if let (Some(i), Some(j)) = (at(&start), at(&p)) {
                    v.show_way(a, i, j);
                }
            });
        });
    }
    fn show_way(&mut self, a: &mut App, i: usize, j: usize) {
        match self.sky.way(i, j) {
            Some(w) => {
                a.sound(Sound::Section);
                self.frame(a, &w, 0.66);
                self.on = i;
                self.chosen = false;
                self.extras.way = w;
            }
            None => {
                let (x, y) = (&self.sky.stars[i].name, &self.sky.stars[j].name);
                a.toasts.plain(format!("No links lead from {x} to {y} yet."));
            }
        }
    }

    /* ---------- Back and forth ---------- */

    fn walk(&mut self, a: &mut App, d: i32) {
        loop {
            let to = self.extras.at as i32 + d;
            if to < 1 || to > self.extras.trail.len() as i32 {
                return a.sound(Sound::End);
            }
            self.extras.at = to as usize;
            let p = self.extras.trail[to as usize - 1].clone();
            if let Some(i) = self.star(&p) {
                a.sound(if d < 0 { Sound::Back } else { Sound::Move });
                self.extras.walking = true;
                self.go(a, i, true);
                self.extras.walking = false;
                return;
            }
        }
    }
    fn place_at(&mut self, a: &mut App, n: u8) {
        let Some(p) = a.s.sky.places.get(&n).cloned() else {
            return a.toasts.plain(format!("Nothing is kept under {n} yet. Ctrl + {n} keeps where you are."));
        };
        let part = Part::ALL.into_iter().find(|x| x.name() == p.part);
        let there = |v: &SkyPage| v.sky.stars.iter().position(|s| s.key() == p.note);
        if self.show.part != part || self.show.around.is_some() || self.show.section.is_some() {
            self.show = Show { part, ..Default::default() };
            self.start_at(&p.note);
            self.lay(a, How::Other);
            return a.sound(Sound::Section);
        }
        let Some(i) = there(self) else { return a.toasts.plain(format!("{} isn't there any more.", p.name)) };
        a.sound(Sound::Select);
        self.go(a, i, true);
        let at = self.laid.spots[i].at;
        self.fly(at, p.zoom);
    }
    fn keep_place(&mut self, a: &mut App, n: u8) {
        a.s.add("sky places");
        let Some(s) = self.sky.stars.get(self.on) else { return };
        let part = self.show.part.map_or("", Part::name).to_string();
        a.s.sky.places.insert(n, Saved { name: s.name.clone(), note: s.key(), zoom: self.to_zoom, part });
        a.s.dirty = true;
        a.sound(Sound::Saved);
        a.toasts.plain(format!("{} is kept under {n}. Press {n} to come back.", s.name));
    }

    /* ---------- Several at once ---------- */

    pub fn pick(&mut self, a: &mut App, i: usize) {
        if self.sky.stars.get(i).is_none_or(|s| s.ghost()) {
            return a.sound(Sound::End);
        }
        if self.extras.picked.remove(&i) {
            a.sound(Sound::Untick);
        } else {
            self.extras.picked.insert(i);
            a.sound(Sound::Tick);
        }
        self.chosen = false;
    }
    pub fn pick_in(&mut self, a: &mut App, from: (f32, f32), to: (f32, f32)) {
        a.s.add("sky picked");
        let b = r(from.0.min(to.0), from.1.min(to.1), (from.0 - to.0).abs(), (from.1 - to.1).abs());
        if b.w.max(b.h) < 6.0 * a.dpi {
            if let Some(i) = self.note_at(a, to.0, to.1) {
                self.pick(a, i);
            }
            return;
        }
        let l: Vec<usize> = (0..self.laid.spots.len())
            .filter(|i| {
                let p = self.place(a, self.laid.spots[*i].at);
                b.has(p.0, p.1) && !self.sky.stars[*i].ghost() && self.shown.get(*i).is_some_and(|s| s[0] > 0.2)
            })
            .collect();
        a.sound(if l.is_empty() { Sound::End } else { Sound::Tick });
        self.extras.picked.extend(l);
        self.chosen = false;
    }
    fn picked_paths(&self) -> Vec<String> {
        let mut l: Vec<String> = self.extras.picked.iter().filter_map(|i| self.sky.stars.get(*i)).map(|s| s.path.clone()).collect();
        l.sort();
        l
    }
    fn do_picked(&mut self, a: &mut App, what: u32) {
        let l = self.picked_paths();
        if l.is_empty() {
            return;
        }
        match what {
            0 => {
                let mut all: Vec<&Star> = self.sky.stars.iter().filter(|s| !s.ghost() && !s.hub && !l.contains(&s.path)).collect();
                all.sort_by_key(|s| std::cmp::Reverse(s.time));
                let list = all.into_iter().map(|s| s.path.clone()).collect();
                a.note_box(&format!("Link {} with…", amount(l.len(), "note")), list, None, move |a, to| {
                    let from = a.undos.len();
                    let n = l.iter().filter(|p| a.link_to(p, to)).count();
                    if n > 0 {
                        a.as_one(from, if n == 1 { "The link is gone again." } else { "The links are gone again." });
                        a.toasts.take_back();
                        a.toasts.with(
                            "link-2",
                            format!("{} linked with {}. Ctrl+Z takes it back.", amount(n, "note"), stem(to)),
                            act(|a| a.undo()),
                        );
                        a.sound(Sound::Saved);
                    }
                    a.with_view::<SkyPage, _>(|v, _| v.extras.picked.clear());
                });
            }
            1 => a.open(Form::new("sky tag", "A tag for all of them", "Add it").icon("tag").field("One word, such as draft", 1).save(
                move |a, f| {
                    let t = f.text(0).trim().trim_start_matches('#').replace(' ', "-");
                    if t.is_empty() || !t.chars().all(|c| c.is_alphanumeric() || "-_/".contains(c)) || t.chars().all(|c| c.is_numeric()) {
                        return Err("Write one word, with letters in it.".into());
                    }
                    let from = a.undos.len();
                    let n = l.iter().filter(|p| a.change(p, &format!("A tag in {}", stem(p)), |x| with_tag(x, &t))).count();
                    if n == 0 {
                        return Err("All of them have that tag already.".into());
                    }
                    a.as_one(from, format!("#{t} is off again."));
                    a.toasts.take_back();
                    a.toasts.with("tag", format!("{} got #{t}. Ctrl+Z takes it back.", amount(n, "note")), act(|a| a.undo()));
                    a.with_view::<SkyPage, _>(|v, _| v.extras.picked.clear());
                    Ok(())
                },
            )),
            2 => {
                // Next to the first one, in the same folder.
                let folder = l[0].rsplit_once('/').map_or(String::new(), |f| f.0.to_string());
                let folder = if folder.is_empty() { "Projects".to_string() } else { folder };
                a.open(Form::new("sky list", "A note that lists them", "Make it").icon("list").field("What it's called", 1).save(
                    move |a, f| {
                        let list: String = l.iter().map(|p| format!("- [[{}]]\n", stem(p))).collect();
                        let p = a.make_note(&folder, f.text(0), "", "", "note", |_| format!("# {{{{title}}}}\n\n{list}"))?;
                        a.with_view::<SkyPage, _>(|v, _| v.extras.picked.clear());
                        a.renew();
                        a.open_note(&p, None);
                        Ok(())
                    },
                ));
            }
            3 => {
                let t: Vec<String> = l.iter().map(|p| format!("[[{}]]", stem(p))).collect();
                if a.os.copy(&t.join("\n")) {
                    a.sound(Sound::Saved);
                    a.toasts.plain(format!("{} copied as links", amount(l.len(), "note")));
                }
            }
            _ => {
                a.sound(Sound::Cancel);
                self.extras.picked.clear();
            }
        }
    }

    /* ---------- A tour, a surprise, and what's missing ---------- */

    /// Flies past the notes that matter most: of each section the most linked one, and the largest sections get a few.
    fn tour(&mut self, a: &mut App) {
        a.s.add("sky tour");
        let sky = self.sky.clone();
        let mut stops = vec![];
        for (g, group) in sky.groups.iter().enumerate().filter(|g| g.1.stars > 0) {
            let mut l: Vec<usize> = (0..sky.stars.len()).filter(|i| sky.stars[*i].group == g && !sky.stars[*i].ghost()).collect();
            l.sort_by_key(|i| (std::cmp::Reverse(sky.stars[*i].near.len() * 3 + sky.stars[*i].words / 40), *i));
            stops.extend(l.into_iter().take(1 + (group.stars / 12).min(2)));
        }
        stops.truncate(16);
        if stops.len() < 2 {
            return a.toasts.plain("There are too few notes for a tour yet.");
        }
        self.leave_modes();
        a.sound(Sound::Section);
        let first = stops[0];
        self.extras.touring = Some(Tour { stops, at: 0, next: a.t + 5.5 });
        self.go(a, first, true);
    }
    pub fn tend_tour(&mut self, a: &mut App) {
        let Some(t) = &mut self.extras.touring else { return };
        if a.t < t.next {
            return a.ui.wake_at(t.next);
        }
        if t.at + 1 >= t.stops.len() {
            self.extras.touring = None;
            self.chosen = false;
            self.fit(a);
            self.slow = true;
            a.sound(Sound::Back);
            return;
        }
        t.at += 1;
        t.next = a.t + 5.0;
        let i = t.stops[t.at];
        a.sound(Sound::Move);
        self.go(a, i, true);
    }
    fn surprise(&mut self, a: &mut App) {
        let l: Vec<usize> =
            (0..self.sky.stars.len()).filter(|i| *i != self.on && !self.sky.stars[*i].ghost() && !self.sky.stars[*i].hub).collect();
        if l.is_empty() {
            return a.sound(Sound::End);
        }
        a.sound(Sound::Select);
        let n = (a.t * 7919.0) as usize ^ a.now as usize;
        self.go(a, l[n % l.len()], true);
    }
    /// The note you haven't opened for the longest time.
    fn dust_off(&mut self, a: &mut App) {
        let opened: HashMap<&str, i64> = a.s.opened.iter().map(|o| (o.0.as_str(), o.1)).collect();
        let sky = self.sky.clone();
        let seen = self.extras.trail.clone();
        let i = (0..sky.stars.len())
            .filter(|i| !sky.stars[*i].ghost() && !sky.stars[*i].hub && !seen.contains(&sky.stars[*i].path))
            .min_by_key(|i| sky.stars[*i].time.max(opened.get(sky.stars[*i].path.as_str()).copied().unwrap_or(0)));
        let Some(i) = i else { return a.sound(Sound::End) };
        a.sound(Sound::Select);
        self.go(a, i, true);
    }
    fn missing(&mut self, a: &mut App) {
        a.s.add("sky missing");
        let mut l: Vec<(String, usize)> = self.sky.stars.iter().filter(|s| s.ghost()).map(|s| (s.name.clone(), s.near.len())).collect();
        if l.is_empty() {
            return a.toasts.plain("Every name you've linked has a note.");
        }
        l.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| natural(&x.0, &y.0)));
        let b = Chooser::new("missing notes", "Named, but no note yet", 760.0, (220.0, 84.0), move |_, find| {
            let w = words_of(find);
            l.iter()
                .filter(|m| fits(&m.0, &w))
                .take(120)
                .map(|m| {
                    let n = m.0.clone();
                    Cell {
                        key: id(("missing", &m.0)),
                        title: m.0.clone(),
                        about: format!("Named in {}", amount(m.1, "note")),
                        icon: "circle-plus",
                        act: act(move |a| {
                            a.close(true);
                            a.settle();
                            a.choose_kind(Some(&n));
                        }),
                        ..Default::default()
                    }
                })
                .collect()
        })
        .about("The ones you've named most come first.")
        .filter("Find a name");
        a.open(b);
    }
    /// A new note in the section you're looking at.
    fn add_to(&mut self, a: &mut App, g: usize) {
        let Some(g) = self.sky.groups.get(g) else { return };
        match (g.kind, g.part) {
            (Some(k), _) => a.new_note_with(k.id, None, "", None),
            (_, Part::World) => a.choose_kind(None),
            (_, Part::School) => a.new_class(),
            (_, Part::Projects) => a.new_project(),
            _ => a.quick_note(),
        }
    }
    pub fn add_here(&mut self, a: &mut App, x: f32, y: f32) {
        a.s.add("sky added");
        self.extras.clicked = 0.0;
        let p = self.point(a, x, y);
        let far = |i: &usize| (self.laid.spots[*i].at.0 - p.0).hypot(self.laid.spots[*i].at.1 - p.1);
        if let Some(i) = (0..self.laid.spots.len()).min_by(|a, b| far(a).total_cmp(&far(b))) {
            self.add_to(a, self.sky.stars[i].group);
        }
    }

    /* ---------- Time ---------- */

    fn start_time(&mut self, a: &mut App, play: bool) {
        a.s.add("sky time");
        self.leave_modes();
        self.extras.themes = false;
        self.chosen = false;
        self.extras.light = Light::None;
        self.extras.time = Some(if play { 0.0 } else { 1.0 });
        self.extras.playing = play;
        a.sound(Sound::Section);
        self.fit(a);
        self.slow = true;
    }
    pub fn tend_time(&mut self, a: &mut App) {
        let (Some(t), true) = (self.extras.time, self.extras.playing) else { return };
        // All of it in about as long as it takes to hear a short tune, however much there is.
        let secs = (self.sky.stars.len() as f32 * 0.09).within(6.0, 22.0);
        let t = t + a.ui.dt / secs;
        self.extras.time = Some(t.min(1.0));
        if t >= 1.0 {
            self.extras.playing = false;
            a.sound(Sound::Tick);
        }
        a.ui.moving = true;
    }
    pub fn time_to(&mut self, a: &mut App, x: f32) {
        let b = self.bar;
        self.extras.playing = false;
        self.extras.time = Some(((x - b.x) / b.w.max(1.0)).within(0.0, 1.0));
        a.ui.moving = true;
    }
    /// The day it was at this point in time.
    pub fn day_at(&self, t: f32) -> i64 {
        let n = ((t * self.rank.len() as f32).ceil() / self.rank.len().max(1) as f32).max(1.0 / self.rank.len().max(1) as f32);
        (0..self.rank.len()).filter(|i| self.rank[*i] <= n + 1e-4).map(|i| self.made[i]).max().unwrap_or(0)
    }

    /* ---------- Reading ---------- */

    fn read_here(&mut self, a: &mut App) {
        a.s.add("sky read");
        let Some(s) = self.sky.stars.get(self.on).filter(|s| !s.ghost()) else { return a.sound(Sound::End) };
        let Some(n) = a.v.note(&s.path).cloned() else { return };
        let list = md::read(&n.lines().skip(n.body).collect::<Vec<_>>().join("\n"), 0)
            .0
            .into_iter()
            .filter_map(|p| {
                Some(match p.block {
                    md::Block::Head(l, t) => (l.min(3), 0, t),
                    md::Block::Para(t) => (10, p.quote, t),
                    md::Block::Item(b, mut t) => {
                        let mark = match b {
                            md::Bullet::Dot => "•  ".to_string(),
                            md::Bullet::Number(n) => format!("{n}.  "),
                            md::Bullet::Box(false) => "☐  ".into(),
                            md::Bullet::Box(true) => "☑  ".into(),
                            md::Bullet::None => String::new(),
                        };
                        let by = mark.encode_utf16().count() as u32;
                        t.text = mark + &t.text;
                        for m in &mut t.marks {
                            (m.from, m.to) = (m.from + by, m.to + by);
                        }
                        (11, p.deep, t)
                    }
                    md::Block::Code(_, t) => (12, 0, md::Text::plain(&t)),
                    md::Block::Table { head, rows, .. } => {
                        let line = |l: &[md::Text]| l.iter().map(|t| t.text.as_str()).collect::<Vec<_>>().join("  ·  ");
                        let mut t = line(&head);
                        rows.iter().for_each(|r| t += &format!("\n{}", line(r)));
                        (12, 0, md::Text::plain(&t))
                    }
                    _ => return None,
                })
            })
            .collect();
        a.sound(Sound::Popup);
        self.chosen = true;
        self.extras.reading = Some(Reading { path: s.path.clone(), list, scroll: 0.0, to: 0.0, tall: 0.0, glide: Glider::default() });
    }
    pub fn read_wheel(&mut self, a: &mut App, dy: f32) -> bool {
        let over = a.ui.keys || self.panel.has(a.ui.mouse_once().0, a.ui.mouse_once().1);
        let Some(r) = self.extras.reading.as_mut().filter(|_| over) else { return false };
        r.to = (r.to + dy * 90.0 * a.u).within(0.0, (r.tall - self.panel.h * 0.86).max(0.0));
        a.ui.moving = true;
        true
    }

    /* ---------- The picture ---------- */

    /// The whole map as a large picture, kept with your files.
    fn poster(&mut self, a: &mut App) {
        a.s.add("sky poster");
        let b = self.laid.bounds.grow(60.0);
        if b.w <= 1.0 {
            return;
        }
        // Large enough to read every name, as far as a picture can go.
        let small = self.laid.spots.iter().map(|s| s.tag.size).fold(20.0, f32::min);
        let scale = (11.0 / small).max(4096.0 / b.w.max(b.h)).min(11000.0 / b.w.max(b.h));
        let (w, h) = ((b.w * scale).round() as u32, (b.h * scale).round() as u32);
        let Ok(s) = a.g.paint_begin(w, h, [0.0, 0.0, 0.0, 1.0]) else { return a.toasts.problem("The picture couldn't be made.") };
        self.draw_whole(a, r(0.0, 0.0, w as f32, h as f32), scale, (b.cx(), b.cy()));
        let px = match a.g.paint_end(s) {
            Ok(px) => Px { px, w, h },
            Err(e) => return a.toasts.problem(format!("The picture couldn't be made: {e}")),
        };
        let name = format!("{}, {}", self.show.part.map_or("All notes", Part::name), THEMES[self.theme].1);
        a.toasts.plain("Making the picture…");
        a.in_background(move || {
            let bytes = png(&px);
            Box::new(move |a: &mut App| {
                let Some(bytes) = bytes else { return a.toasts.problem("The picture couldn't be made.") };
                if let Some(p) = crate::paintshop::save_bytes(a, "Maps", &name, "png", &bytes) {
                    a.sound(Sound::Saved);
                    let q = p.clone();
                    a.toasts.with("image", format!("Kept as {p}"), act(move |a| a.show_picture(&q)));
                }
            })
        });
    }
    fn arrange(&mut self, a: &mut App) {
        let mut o = Options::new("In which order", under(a, MORE));
        for (n, (icon, name)) in
            [("clock", "As they came"), ("a-large-small", "By name"), ("text", "The longest first"), ("waypoints", "The most linked first")]
                .into_iter()
                .enumerate()
        {
            let on = a.s.sky.order == n as u8;
            o.add(if on { "check" } else { icon }, name, move |a| {
                a.s.sky.order = n as u8;
                a.s.dirty = true;
                a.sound(Sound::Section);
                a.with_view::<SkyPage, _>(|v, a| v.lay(a, How::Theme));
            });
        }
        a.open(o);
    }
    fn places(&mut self, a: &mut App) {
        let mut o = Options::new("Places you kept", under(a, MORE));
        for (n, p) in &a.s.sky.places {
            let n = *n;
            o.add("map-pin", &format!("{n}   {}", p.name), move |a| {
                a.with_view::<SkyPage, _>(|v, a| v.place_at(a, n));
            });
        }
        if let Some(n) = (1..=9u8).find(|n| !a.s.sky.places.contains_key(n)) {
            o.gap();
            o.add("plus", &format!("Keep where I am, under {n}"), move |a| {
                a.with_view::<SkyPage, _>(|v, a| v.keep_place(a, n));
            });
        }
        a.open(o);
    }
    /// Everything else the map can do.
    pub fn more(&mut self, a: &mut App) {
        fn on(o: &mut Options, icon: &'static str, label: &str, f: impl Fn(&mut SkyPage, &mut App) + Copy + 'static) {
            o.add(icon, label, move |a| {
                a.with_view::<SkyPage, _>(|v, a| f(v, a));
            });
        }
        let mut o = Options::new("The map", under(a, MORE));
        on(&mut o, "palette", "Themes", |v, a| v.press(a, THEMES_));
        on(&mut o, "lightbulb", "Light up some of them…", |v, a| v.press(a, LIGHT));
        on(&mut o, "list", "In which order…", |v, a| v.arrange(a));
        on(&mut o, if a.s.sky.lines { "check" } else { "spline" }, "Show every link", |v, a| v.turn_lines(a));
        on(&mut o, if a.s.sky.mini { "check" } else { "map" }, "Small map in the corner", |v, a| v.turn_mini(a));
        o.gap();
        on(&mut o, "history", "Watch it grow", |v, a| v.start_time(a, true));
        on(&mut o, "compass", "Take a tour", |v, a| v.tour(a));
        on(&mut o, "dices", "Surprise me", |v, a| v.surprise(a));
        on(&mut o, "hourglass", "The one not opened for longest", |v, a| v.dust_off(a));
        on(&mut o, "circle-dashed", "Named, but no note yet…", |v, a| v.missing(a));
        o.gap();
        on(&mut o, "map-pin", "Places you kept…", |v, a| v.places(a));
        on(&mut o, "image-down", "Keep it as a picture", |v, a| v.poster(a));
        a.open(o);
    }
    fn turn_lines(&mut self, a: &mut App) {
        a.s.sky.lines = !a.s.sky.lines;
        a.s.dirty = true;
        a.sound(if a.s.sky.lines { Sound::Tick } else { Sound::Untick });
    }
    fn turn_mini(&mut self, a: &mut App) {
        a.s.sky.mini = !a.s.sky.mini;
        a.s.dirty = true;
        a.sound(if a.s.sky.mini { Sound::Tick } else { Sound::Untick });
    }
    fn turn_part(&mut self, a: &mut App, d: i32) {
        let have: Vec<u32> =
            (0..5).filter(|n| *n == 0 || self.all.groups.iter().any(|g| g.part == Part::ALL[*n as usize - 1] && g.stars > 0)).collect();
        let now = self.show.part.and_then(|p| Part::ALL.iter().position(|x| *x == p)).map_or(0, |i| i as u32 + 1);
        let i = have.iter().position(|n| *n == now).unwrap_or(0) as i32 + d;
        self.press(a, PART + have[i.rem_euclid(have.len() as i32) as usize]);
    }

    /* ---------- Keys and buttons ---------- */

    pub fn do_extra(&mut self, a: &mut App, n: u32) {
        match n {
            THEMES_ => {
                self.extras.themes = !self.extras.themes;
                a.sound(if self.extras.themes { Sound::Popup } else { Sound::Close });
                if self.extras.themes {
                    self.leave_modes();
                    self.extras.time = None;
                    self.extras.reading = None;
                    self.chosen = false;
                }
                self.fit(a);
                self.slow = true;
                a.ui.want = Some(if self.extras.themes { id(("sky theme", self.theme)) } else { star_key(self.on) });
            }
            LIGHT => self.lights(a),
            MORE => self.more(a),
            READ if self.extras.reading.is_some() => {
                a.sound(Sound::Close);
                self.extras.reading = None;
            }
            READ => self.read_here(a),
            MINI => self.turn_mini(a),
            PLAY => {
                let run = !self.extras.playing;
                self.extras.playing = run;
                if run && self.extras.time.is_none_or(|t| t >= 1.0) {
                    self.extras.time = Some(0.0);
                }
                a.sound(Sound::Tick);
            }
            CLOSE => {
                self.extra_back(a);
            }
            ADD => {
                if let Some(g) = self.ground {
                    self.add_to(a, g);
                }
            }
            ONLY => {
                let Some(g) = self.ground else { return };
                let name = self.sky.groups[g].name.clone();
                a.sound(Sound::Section);
                self.show = Show { part: self.show.part, section: Some(name), around: None };
                self.lay(a, How::Other);
            }
            n if (PICKED..PICKED + 5).contains(&n) => self.do_picked(a, n - PICKED),
            _ => {}
        }
    }
    /// True if the key did something.
    pub fn extra_key(&mut self, a: &mut App, p: Press) -> bool {
        if p.alt && matches!(p.key, Key::Left | Key::Right) {
            self.walk(a, if p.key == Key::Left { -1 } else { 1 });
            return true;
        }
        if p.ctrl
            && let Key::Char(c @ '1'..='9') = p.key
        {
            self.keep_place(a, c as u8 - b'0');
            return true;
        }
        if !p.plain() || self.connect.is_some() {
            return false;
        }
        if self.extras.themes {
            let d = match p.key {
                Key::Left => -1,
                Key::Right => 1,
                Key::Enter | Key::Char('t') => {
                    self.press(a, THEMES_);
                    return true;
                }
                Key::Up | Key::Down => return true,
                _ => 0,
            };
            if d != 0 {
                let n = (self.theme as i32 + d).rem_euclid(THEMES.len() as i32) as usize;
                self.set_theme(a, n);
                a.ui.want = Some(id(("sky theme", n)));
                return true;
            }
        }
        if let Some(t) = self.extras.time {
            let step = 1.0 / (self.rank.len().max(1) as f32).min(60.0);
            match p.key {
                Key::Left | Key::Right => {
                    self.extras.playing = false;
                    self.extras.time = Some((t + if p.key == Key::Left { -step } else { step }).within(0.0, 1.0));
                    a.sound(Sound::Move);
                }
                Key::Space | Key::Enter | Key::Char('x') => self.press(a, PLAY),
                _ => return false,
            }
            return true;
        }
        if self.extras.reading.is_some() {
            match p.key {
                Key::Up | Key::Down => {
                    self.read_wheel(a, if p.key == Key::Up { -1.0 } else { 1.0 });
                    return true;
                }
                Key::PageUp | Key::PageDown => {
                    self.read_wheel(a, if p.key == Key::PageUp { -5.0 } else { 5.0 });
                    return true;
                }
                _ => {}
            }
        }
        if let Some(t) = &mut self.extras.touring {
            match p.key {
                Key::Right => {
                    t.next = a.t;
                    a.ui.moving = true;
                    return true;
                }
                Key::Left => {
                    t.at = t.at.saturating_sub(2);
                    t.next = a.t;
                    a.ui.moving = true;
                    return true;
                }
                _ => {}
            }
        }
        match p.key {
            Key::Char('t') => self.press(a, THEMES_),
            Key::Char('l') => self.press(a, LIGHT),
            Key::Char('h') => self.start_time(a, false),
            Key::Char('w') => self.ask_way(a, self.on),
            Key::Char('r') => self.surprise(a),
            Key::Char('a') => self.turn_lines(a),
            Key::Char('v') => self.turn_mini(a),
            Key::Char('p') => self.pick(a, self.on),
            Key::Space => self.press(a, READ),
            Key::Char('q') => self.turn_part(a, -1),
            Key::Char('e') => self.turn_part(a, 1),
            Key::Char(c @ '1'..='9') => self.place_at(a, c as u8 - b'0'),
            _ => return false,
        }
        true
    }
    /// One step back out of what you were doing.
    pub fn extra_back(&mut self, a: &mut App) -> bool {
        let x = &mut self.extras;
        if x.themes {
            self.press(a, THEMES_);
            return true;
        }
        if x.reading.take().is_some() {
            a.sound(Sound::Close);
            return true;
        }
        if x.time.take().is_some() {
            x.playing = false;
        } else if x.touring.take().is_some() {
            self.fit(a);
            self.slow = true;
        } else if !x.way.is_empty() {
            x.way.clear();
        } else if !x.picked.is_empty() {
            x.picked.clear();
        } else if x.light != Light::None {
            x.light = Light::None;
        } else if self.ground.take().is_none() {
            return false;
        }
        a.sound(Sound::Back);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_tag_goes_where_tags_are() {
        assert_eq!(with_tag("Hello", "draft").unwrap(), "---\ntags: [draft]\n---\nHello");
        assert_eq!(with_tag("---\ntype: place\n---\nHi", "draft").unwrap(), "---\ntags: [draft]\ntype: place\n---\nHi");
        let t = with_tag("---\ntags:\n  - old\ntype: place\n---\nHi", "draft").unwrap();
        assert_eq!(t, "---\ntags: [old, draft]\ntype: place\n---\nHi");
        assert_eq!(with_tag(&t, "Draft"), None);
    }
}
