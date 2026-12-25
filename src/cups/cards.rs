//! The cards under a game: what you've earned, how long you've played, your pictures and clips, notes about it, and help on the web.
use super::*;
use crate::{
    app::*,
    gfx::*,
    home::*,
    things::*,
    ui::*,
    vault::{GAME_NOTES, stem},
};
use std::rc::Rc;

/// The same name, however it's written: "MEGA-Game: Two" and "mega game two".
fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
/// A name that a file can have.
fn file_name(title: &str) -> String {
    let t: String = title.replace(": ", " - ").chars().filter(|c| !r#"\/:*?"<>|#^[]"#.contains(*c)).collect();
    t.trim().trim_matches('.').to_string()
}

/// How a trophy looks on its card, one of the app or one of a game.
pub struct CupFace<'a> {
    pub rank: &'a str,
    pub name: &'a str,
    pub about: &'a str,
    pub line: String,
    /// How far you are.
    pub part: Option<f32>,
    pub on: bool,
    /// Since when a gleam goes over it.
    pub gleam: Option<f64>,
}
impl App {
    /// Draws a trophy on its card. The place of the card is taken already.
    pub fn cup_card(&mut self, k: u64, b: R, c: &CupFace) {
        let u = self.u;
        let hot = self.ui.ease(k ^ 3, (self.ui.hot(k) || self.ui.lit(k)) as u8 as f32, 0.15);
        let rad = 16.0 * u;
        if c.on {
            let mut from = crate::world::rank_colour(c.rank);
            from[3] = 0.2 + 0.06 * hot;
            let mut to = from;
            to[3] = 0.05;
            self.g.glass(b, rad, GLASS, 0.14 + 0.2 * hot);
            self.g.blend(b, rad, (b.x, b.cy()), (b.right(), b.cy()), &[(0.0, from), (1.0, to)]);
        } else {
            self.g.glass(b, rad, mix(rgba(38, 49, 66, 0.14), GLASS, hot), 0.08 + 0.12 * hot);
        }
        let d = self.m(40.0, 54.0);
        let x = b.x + 20.0 * u;
        self.draw_cup(c.rank, x, b.cy() - d / 2.0, d, c.on);
        let tx = x + d + 18.0 * u;
        let tw = b.right() - tx - 18.0 * u;
        let dim = if c.on { 1.0 } else { 0.72 };
        let name = self.g.words(c.name, font(self.m(14.5, 20.0)).weight(600), tw);
        let goal = self.g.words(c.about, font(self.m(12.5, 16.5)).height(1.3).lines(2), tw);
        let s = self.m(11.5, 14.5);
        let last_h = s * 1.33;
        let gap = 5.0 * u;
        let mut ty = b.cy() - (name.h + goal.h + last_h + gap) / 2.0;
        self.g.say(&name, tx, ty, white(dim));
        ty += name.h;
        self.g.say(&goal, tx, ty, white(0.8 * dim));
        ty += goal.h + gap;
        let lw = self.g.text(&c.line, tx, ty, font(s), tw, white(if c.on { 0.8 } else { 0.55 })).0;
        let bx = tx + lw + 12.0 * u;
        let bw = b.right() - 20.0 * u - bx;
        if let Some(part) = c.part.filter(|_| bw > 24.0 * u) {
            let bh = self.m(3.0, 4.0);
            let bar = r(bx, ty + last_h / 2.0 - bh / 2.0 + u, bw, bh);
            self.g.block(bar, bh, white(0.16));
            if part > 0.0 {
                self.g.block(r(bar.x, bar.y, (bw * part).max(bh), bh), bh, crate::world::rank_colour(c.rank));
            }
        }
        if let Some(since) = c.gleam {
            let k = self.ui.since(since, 0.0, 0.9);
            if k < 1.0 {
                let at = (b.x + b.w * (1.3 * k - 0.15), b.cy());
                self.g.sheen(b, rad, at, b.h * 1.1, 0.5 * (k * std::f32::consts::PI).sin());
                self.ui.moving = true;
            }
        }
        self.ring(k, b, rad);
    }

    /// The window comes to the front, or something else does.
    pub fn front(&mut self, on: bool) {
        let back = on && !self.in_front;
        self.in_front = on;
        // Back from a game: maybe you've earned something in it.
        if back && let Some(t) = self.last_game().filter(|t| t.id.starts_with("steam:")) {
            self.peek(&t);
        }
    }
    /// Says what's new in a game since it was looked at last.
    pub fn new_cups(&mut self, game: &str, was: &Cups, is: &Arc<Cups>) {
        let had: std::collections::HashSet<&str> = was.all.iter().filter(|c| c.on).map(|c| c.id.as_str()).collect();
        let new: Vec<&Cup> = is.latest().into_iter().filter(|c| !had.contains(c.id.as_str())).collect();
        let (Some(first), Some(t)) = (new.first(), self.things.find(game).cloned()) else { return };
        let what = match new.len() {
            1 => first.name.clone(),
            n => format!("{} and {} more", first.name, n - 1),
        };
        let done = is.whole();
        self.sound(crate::sounds::Sound::Trophy);
        let said = if done { format!("You've earned everything in {}: {what}", t.title) } else { format!("New in {}: {what}", t.title) };
        let id = first.id.clone();
        self.toasts.with("trophy", said, act(move |a| a.open_cups_at(&t, &id)));
    }

    /// The note about a game: one with its name, wherever it is.
    pub fn game_note(&self, title: &str) -> Option<String> {
        let name = plain(title);
        let mut l: Vec<&String> =
            self.v.notes.keys().filter(|p| !p.starts_with("Templates/") && !p.starts_with("Files/") && plain(stem(p)) == name).collect();
        l.sort_by_key(|p| p.len());
        l.first().map(|p| p.to_string())
    }
    fn start_game_note(&mut self, title: &str) {
        let text = "# {{title}}\n\n## To do\n\n## Notes\n";
        match self.make_note(GAME_NOTES, &file_name(title), "Game", text, "note", |t| t) {
            Ok(p) => {
                self.renew();
                self.sound(crate::sounds::Sound::Open);
                self.write_at(&p, usize::MAX);
            }
            Err(e) => self.toasts.problem(e),
        }
    }
    /// Where a to-do about a game goes. The note is made with the first one.
    pub fn game_place(&self, title: &str) -> String {
        self.game_note(title).unwrap_or_else(|| format!("{GAME_NOTES}/{}.md", file_name(title)))
    }

    /// What can be done with a trophy you don't have yet.
    pub fn cup_options(&mut self, game: &str, c: &Cup, at: R) {
        let mut o = crate::boxes::Options::new(&c.name, at);
        let what = format!("{game} {} achievement", c.name);
        o.add("globe", "Look for help", move |a| a.web_search(None, &what));
        let what = format!("{game} {} achievement", c.name);
        o.add("play", "Look for a video", move |a| a.web_search(Some("YouTube"), &what));
        if !c.on {
            let (game, name) = (game.to_string(), c.name.clone());
            o.add("list-checks", "Make it a to-do", move |a| {
                let p = a.game_place(&game);
                a.put_todo(&p, &format!("Trophy: {name}"));
                a.renew();
            });
        }
        let name = c.name.clone();
        o.add("copy", "Copy its name", move |a| a.copy_text(&name, &name));
        self.open(o);
    }

    /// Everything about a game, as rows of cards.
    pub fn game_rows(&mut self, t: &Rc<Thing>, inside: &Inside, info: &mut Info) {
        let mut l = vec![];
        if let Some(c) = &inside.cups {
            let (th, cups) = (t.clone(), c.clone());
            l.push(App::card(
                ("cups", &t.id),
                (300.0, 230.0),
                Face::Own(Rc::new(move |a: &mut App, b, hot, radius| draw_ring(a, b, hot, radius, &cups))),
                act(move |a| a.open_cups(&th)),
            ));
        }
        let counted = self.used_since(&t.id, self.now.div_euclid(DAY) - 13) >= 60;
        if t.time > 0 || counted {
            let th = t.clone();
            let go: Act = if counted { act(|a| a.open_time()) } else { Act::None };
            l.push(App::card(
                ("game time", &t.id),
                (300.0, 230.0),
                Face::Own(Rc::new(move |a: &mut App, b, hot, radius| draw_time(a, b, hot, radius, &th))),
                go,
            ));
        }
        if let Some(c) = &inside.cups {
            let one = |x: &Cup, kicker: &'static str| {
                let (th, y, key) = (t.clone(), x.clone(), id(("cup", &t.id, &x.id)));
                let (th2, y2) = (t.clone(), x.clone());
                let mut card = App::card(
                    ("cup", &t.id, &x.id),
                    (270.0, 200.0),
                    Face::Own(Rc::new(move |a: &mut App, b, hot, radius| draw_cup_card(a, (key, b), hot, radius, (kicker, &y)))),
                    act(move |a| a.open_cups_at(&th, &y2.id)),
                );
                let y = x.clone();
                card.alt = act(move |a| {
                    let at = a.options_place(false);
                    a.cup_options(&th2.title, &y, at);
                });
                card
            };
            l.extend(c.next().into_iter().filter(|c| !c.hidden).take(3).map(|x| one(x, "Next")));
            l.extend(c.latest().into_iter().take(if c.whole() { 6 } else { 3 }).map(|x| one(x, "")));
        }
        if !l.is_empty() {
            let title = if inside.cups.is_some() { "Trophies" } else { "Your time" };
            info.rows.push(Row { key: "cups", title: title.into(), widgets: false, cards: l });
        }
        self.game_pictures(t, inside, info);
        self.game_notes(t, info);
        let web = |key: &str, icon: &'static str, about: &str, title: &str, go: Act| {
            App::card(("game web", key), (190.0, 150.0), Face::Thing { icon, about: about.into(), title: title.into() }, go)
        };
        let look = |what: &str| {
            let w = format!("{} {what}", t.title);
            act(move |a: &mut App| a.web_search(None, &w))
        };
        let film = |what: &str| {
            let w = format!("{} {what}", t.title);
            act(move |a: &mut App| a.web_search(Some("YouTube"), &w))
        };
        let mut l = vec![
            web("guide", "map", "Stuck?", "Guide", look("guide")),
            web("wiki", "book-open", "Look it up", "Wiki", look("wiki")),
            web("music", "music", "To listen to", "Soundtrack", film("soundtrack")),
            web("films", "play", "To watch", "Videos", film("gameplay")),
        ];
        if let Some(n) = t.id.strip_prefix("steam:") {
            let to = format!("steam://nav/games/details/{n}");
            l.push(web("steam", "gamepad-2", "In your library", "Steam", act(move |a| a.open_outside(&to))));
        }
        info.rows.push(Row { key: "web", title: "More about it".into(), widgets: false, cards: l });
    }
    /// Your screenshots and clips, the latest first.
    fn game_pictures(&mut self, t: &Rc<Thing>, inside: &Inside, info: &mut Info) {
        // The clips come from the library of Media. It may not have been read yet.
        if !self.media.ready {
            self.look_at_media();
        }
        let name = plain(&t.title);
        let of_it = |p: &Path| {
            // In a folder with the name of the game, or a file that begins with it.
            name.len() > 2
                && (p.parent().and_then(|d| d.file_name()).is_some_and(|d| plain(&d.to_string_lossy()) == name)
                    || plain(stem(&p.to_string_lossy())).starts_with(&name))
        };
        let mut l: Vec<crate::media::One> =
            self.media.albums.iter().filter(|a| a.id != "notes").flat_map(|a| a.list.iter()).filter(|o| of_it(&o.path)).cloned().collect();
        for (p, time) in &inside.files {
            if !l.iter().any(|o| o.path == *p) {
                l.push(crate::media::One { path: p.clone(), time: *time, film: false, size: (0, 0), secs: 0.0, bytes: 0 });
            }
        }
        l.sort_by(|a, b| b.time.cmp(&a.time).then(a.path.cmp(&b.path)));
        l.dedup_by(|a, b| a.path == b.path);
        let title = match (l.iter().any(|o| o.film), l.iter().any(|o| !o.film)) {
            (true, true) => "Your screenshots and clips",
            (true, false) => "Your clips",
            _ => "Your screenshots",
        };
        let films: Vec<String> = l.iter().filter(|o| o.film).map(|o| o.text()).collect();
        let cards: Vec<Card> = l
            .iter()
            .take(24)
            .map(|o| {
                let mut c = self.one_card(o, "");
                let (p, films, film) = (o.text(), films.clone(), o.film);
                c.act = act(move |a| if film { a.open_films(films.clone(), &p) } else { a.show_file(&p) });
                c
            })
            .collect();
        info.rows.push(Row { key: "files", title: title.into(), widgets: false, cards });
    }
    /// The note about it with its to-dos, or the way to start one.
    fn game_notes(&mut self, t: &Rc<Thing>, info: &mut Info) {
        let mut l = vec![];
        let title = t.title.clone();
        if let Some(p) = self.game_note(&t.title) {
            let i = self.note_item(&p);
            let when = self.v.note(&p).map_or(0, |n| n.time);
            let kicker = format!("Your note, {}", time_ago(when, self.now));
            let q = p.clone();
            l.push(App::card(
                ("game note", &p),
                (236.0, 160.0),
                Face::Note { kicker, title: i.title.clone(), src: i.art.clone(), at: self.focal(&p) },
                act(move |a| a.open_note(&q, None)),
            ));
            let todos: Vec<_> = self.facts.todos.iter().filter(|x| x.path == p && !x.done).take(6).cloned().collect();
            l.extend(self.todo_cards(todos, false));
        } else {
            let face = Face::Thing { icon: "file-text", about: "Tips, builds, where you were".into(), title: "Start a note".into() };
            l.push(App::card(("game note", "new"), (236.0, 160.0), face, act(move |a| a.start_game_note(&title))));
        }
        let (place, has) = (self.game_place(&t.title), self.game_note(&t.title).is_some());
        let face = Face::Thing { icon: "plus", about: "What to do next".into(), title: "Add a to-do".into() };
        l.push(App::card(("game to-do", &t.id), (190.0, 150.0), face, act(move |a| a.game_todo(&place))));
        info.rows.push(Row {
            key: "game notes",
            title: if has { "Your notes about it" } else { "Notes" }.into(),
            widgets: false,
            cards: l,
        });
    }
    fn game_todo(&mut self, place: &str) {
        let p = place.to_string();
        let f = crate::boxes::Form::new("todo", &format!("To do in {}", stem(place)), "Add")
            .field("Beat the second boss", 1)
            .says(|a, f| crate::change::due_says(a, f.text(0)))
            .save(move |a, f| {
                let t = f.text(0).trim().to_string();
                if t.is_empty() {
                    return Err("Write what you want to do first.".into());
                }
                a.put_todo(&p, &t);
                a.renew();
                Ok(())
            });
        self.open(f);
    }
}

/// How far you are with a game, and how many of each kind you have.
fn draw_ring(a: &mut App, b: R, hot: f32, radius: f32, c: &Cups) {
    let u = a.u;
    a.card_glass(b, hot, radius);
    let done = c.whole();
    let best = crate::world::rank_colour("platinum");
    if done {
        let (mut from, mut to) = (best, best);
        (from[3], to[3]) = (0.22, 0.02);
        a.g.blend(b, radius, (b.x, b.y), (b.right(), b.bottom()), &[(0.0, from), (1.0, to)]);
    }
    let pad = b.h * 0.17;
    let d = b.h - pad * 2.0;
    let (cx, cy) = (b.x + pad + d / 2.0, b.cy());
    let w = d * 0.1;
    a.g.ring(cx, cy, d / 2.0 - w / 2.0, w, white(0.12));
    let part = a.ui.ease_from(id(("cups ring", c.all.len(), &c.all[0].name)), 0.0, c.part(), 0.7);
    if part > 0.0 {
        a.g.arc(cx, cy, d / 2.0 - w / 2.0, part, w, if done { best } else { accent(1.0) });
    }
    if done {
        let s = d * 0.42;
        a.g.icon("trophy", cx - s / 2.0, cy - s / 2.0, s, 1.8, best);
    } else {
        let t = a.g.words(&format!("{:.0}%", (c.part() * 100.0).floor()), font(d * 0.25).weight(700).digits(), d);
        a.g.say(&t, cx - t.w / 2.0, cy - t.h / 2.0, white(1.0));
    }
    let x = cx + d / 2.0 + 18.0 * u;
    let wide = b.right() - x - 14.0 * u;
    let small = font(a.m(12.0, 16.0));
    let big = a.g.words(&c.earned().to_string(), font(a.m(24.0, 36.0)).weight(600).digits().height(1.0), wide);
    let row = a.m(15.0, 21.0);
    let gap = 9.0 * u;
    let mut y = cy - (big.h + gap + row) / 2.0;
    a.g.say(&big, x, y, white(1.0));
    // With a large number next to it the long text doesn't always fit, and a cut one looks like a mistake.
    let long = if done {
        "Every one of them".to_string()
    } else {
        format!("of {} {}", c.all.len(), if c.all.len() == 1 { "trophy" } else { "trophies" })
    };
    let room = wide - big.w - 7.0 * u;
    let said = if a.g.words(&long, small, 9999.0).w <= room { long } else { format!("of {}", c.all.len()) };
    a.g.text(&said, x + big.w + 7.0 * u, y + big.h - small.size * 1.42, small, room, QUIET);
    y += big.h + gap;
    let mut cx = x;
    for (n, rank) in c.ranks().into_iter().zip(["gold", "silver", "bronze"]).filter(|x| x.0 > 0) {
        let s = row * 0.9;
        a.g.icon("trophy", cx, y + (row - s) / 2.0, s, 2.0, crate::world::rank_colour(rank));
        cx += s + 5.0 * u;
        cx += a.g.text(&n.to_string(), cx, y + (row - small.size * 1.33) / 2.0, small.weight(600).digits(), wide, white(0.95)).0 + 14.0 * u;
    }
}
/// How long you've played: in all and lately, with a bar for each of the last 14 days if the app was there to count.
fn draw_time(a: &mut App, b: R, hot: f32, radius: f32, t: &Thing) {
    let u = a.u;
    a.card_glass(b, hot, radius);
    let (px, py) = (20.0 * u, 16.0 * u);
    let small = font(a.m(12.0, 16.0));
    let foot = small.size * 1.33;
    let today = a.now.div_euclid(DAY);
    let days: Vec<u32> = (0..14).map(|i| a.s.used.days.get(&(today - 13 + i)).and_then(|d| d.get(&t.id)).copied().unwrap_or(0)).collect();
    let most = *days.iter().max().unwrap_or(&0);
    let bars = most >= 60;
    let wide = if bars { b.w * 0.56 } else { b.w } - px * 2.0;
    a.g.text("Time played", b.x + px, b.y + py, small, wide, QUIET);
    let mins = if t.time > 0 { t.time } else { a.used_since(&t.id, 0) as i64 / 60 };
    let (n, unit) = match mins {
        ..60 => (mins, "minutes"),
        60..120 => (1, "hour"),
        _ => (mins / 60, "hours"),
    };
    let week = days[7..].iter().sum::<u32>();
    let line = if week >= 60 {
        format!("{} this week", crate::focus::spent(week))
    } else if t.lately > 0 {
        format!("{} in two weeks", crate::focus::spent(t.lately as u32 * 60))
    } else {
        t.when(a.now)
    };
    a.g.text(&line, b.x + px, b.bottom() - py - foot, small, wide, QUIET);
    let big = a.g.words(&crate::base::spaced(n), font(a.m(27.0, 42.0)).weight(500).digits().height(1.0), wide);
    let y = (b.y + py + b.bottom() - py - big.h) / 2.0;
    a.g.say(&big, b.x + px, y, white(1.0));
    a.g.text(unit, b.x + px + big.w + 7.0 * u, y + big.h - small.size * 1.45, small, (wide - big.w).max(10.0), white(0.95));
    if !bars {
        return;
    }
    let most = most.max(1800) as f32;
    let (x0, room) = (b.x + b.w * 0.56, b.w * 0.44 - px);
    let step = (room + 3.0 * u) / 14.0;
    for (i, n) in days.iter().enumerate() {
        let bar = r(x0 + step * i as f32, b.y + py, step - 3.0 * u, b.h - py * 2.0);
        let k = a.ui.ease_from(id(("game day", &t.id, i)), 0.0, *n as f32 / most, 0.5);
        a.g.block(bar, 2.5 * u, white(0.07));
        let high = bar.h * k;
        if high > 1.0 {
            a.g.block(r(bar.x, bar.bottom() - high, bar.w, high), 2.5 * u, if i == 13 { accent(0.95) } else { white(0.55) });
        }
    }
}
/// One trophy as a card of its own.
fn draw_cup_card(a: &mut App, (key, b): (u64, R), hot: f32, radius: f32, (kicker, c): (&str, &Cup)) {
    let u = a.u;
    a.card_glass(b, hot, radius);
    if c.on {
        let mut from = crate::world::rank_colour(c.rank());
        let mut to = from;
        (from[3], to[3]) = (0.2, 0.02);
        a.g.blend(b, radius, (b.x, b.y), (b.right(), b.bottom()), &[(0.0, from), (1.0, to)]);
    }
    let pad = 18.0 * u;
    let d = b.h * 0.36;
    a.draw_cup(c.rank(), b.x + pad, b.cy() - d / 2.0, d, c.on);
    let small = font(a.m(11.5, 14.5));
    let x = b.x + pad + d + 14.0 * u;
    let wide = b.right() - pad - x;
    let share = match c.share {
        s if s < 0.0 => String::new(),
        s if s < 1.0 => "under 1 % have it".into(),
        s => format!("{s:.0} % have it"),
    };
    let head = match (kicker.is_empty(), share.is_empty()) {
        (true, _) => capital(&share),
        (false, true) => kicker.into(),
        _ => format!("{kicker}   ·   {share}"),
    };
    let foot = small.size * 1.33;
    let name = a.g.words(&c.name, font(a.m(14.0, 19.0)).weight(600).height(1.2).lines(2), wide);
    let gap = 5.0 * u;
    let mut y = b.cy() - (foot * if head.is_empty() { 1.0 } else { 2.0 } + name.h + gap * 2.0) / 2.0;
    if !head.is_empty() {
        a.g.text(&head, x, y, small, wide, QUIET);
        y += foot + gap;
    }
    a.g.say(&name, x, y, white(1.0));
    y += name.h + gap;
    let lw = a.g.text(&c.state(a.now), x, y, small, wide, white(if c.on { 0.9 } else { 0.7 })).0;
    if !c.on && c.need > 1.0 {
        let bx = x + lw + 10.0 * u;
        let bh = a.m(3.0, 4.0);
        let bar = r(bx, y + foot / 2.0 - bh / 2.0 + u, b.right() - pad - bx, bh);
        if bar.w > 16.0 * u {
            a.g.block(bar, bh, white(0.16));
            let part = a.ui.ease_from(key ^ 7, 0.0, c.part(), 0.5);
            if part > 0.0 {
                a.g.block(r(bar.x, bar.y, (bar.w * part).max(bh), bh), bh, crate::world::rank_colour(c.rank()));
            }
        }
    }
}
