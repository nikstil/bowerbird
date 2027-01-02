//! Cards in columns that you drag between: your projects' to-dos, and places you've applied to.
use crate::{app::*, base::*, boxes::Form, gfx::*, pages::*, sounds::Sound, ui::*, vault::stem};

const ADD: u32 = 1;
const OPEN: u32 = 2;
const PICK: u32 = 100;
const CARD: u32 = 1_000_000;

pub const APPLY: &str = "Projects/Internships.md";
const STAGES: [&str; 5] = ["To apply", "Applied", "Interview", "Offer", "No"];
const LANES: [&str; 3] = ["To do", "Doing", "Done"];
const HEAD: &str = "| Where | Role | Applied | Stage | Next |";

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Projects,
    Work,
}
#[derive(Clone, Debug, PartialEq)]
struct Card {
    column: usize,
    title: String,
    under: String,
    path: String,
    line: usize,
}
/// The column a to-do's mark puts it in.
pub fn lane(mark: char) -> Option<usize> {
    match mark {
        ' ' => Some(0),
        '/' => Some(1),
        'x' | 'X' => Some(2),
        _ => None,
    }
}
/// Gives the to-do on this line another mark.
pub fn remark(text: &str, line: usize, said: &str, mark: char) -> Option<String> {
    let mut lines: Vec<String> = text.split('\n').map(String::from).collect();
    let fits = |l: &String| {
        let t = l.trim_start();
        (t.starts_with("- [") || t.starts_with("* [") || t.starts_with("+ [")) && t.contains(said)
    };
    let at = if lines.get(line).is_some_and(fits) { line } else { lines.iter().position(fits)? };
    let open = lines[at].find('[')? + 1;
    let old = lines[at][open..].chars().next()?;
    lines[at].replace_range(open..open + old.len_utf8(), &mark.to_string());
    Some(lines.join("\n"))
}
fn cells(l: &str) -> Vec<String> {
    let t = l.trim().trim_start_matches('|').trim_end_matches('|');
    t.split('|').map(|c| c.trim().to_string()).collect()
}
/// The rows of the applications table: (line number, cells).
pub fn applications(text: &str) -> Vec<(usize, [String; 5])> {
    let mut out = vec![];
    let mut table = false;
    for (i, l) in text.lines().enumerate() {
        if !l.trim_start().starts_with('|') {
            table = false;
            continue;
        }
        let c = cells(l);
        if c.first().is_some_and(|h| h.eq_ignore_ascii_case("where")) {
            table = true;
        } else if table && c.iter().any(|v| !v.is_empty() && !v.chars().all(|x| "-: ".contains(x))) {
            out.push((i, std::array::from_fn(|k| c.get(k).cloned().unwrap_or_default())));
        }
    }
    out
}
fn row(c: &[String; 5]) -> String {
    format!("| {} |", c.iter().map(|v| v.replace(['|', '\n', '\r'], "/")).collect::<Vec<_>>().join(" | "))
}
/// Moves a row to another stage; the day it was sent is filled in the first time.
pub fn restage(text: &str, line: usize, who: &str, stage: usize, today: &str) -> Option<String> {
    let found = applications(text);
    let (at, mut c) = found.iter().find(|r| r.0 == line && r.1[0] == who).or_else(|| found.iter().find(|r| r.1[0] == who))?.clone();
    c[3] = STAGES[stage].to_string();
    if stage > 0 && c[2].is_empty() {
        c[2] = today.to_string();
    }
    let mut lines: Vec<&str> = text.split('\n').collect();
    let new = row(&c) + if lines[at].ends_with('\r') { "\r" } else { "" };
    lines[at] = &new;
    Some(lines.join("\n"))
}

pub struct ColumnsPage {
    kind: Kind,
    cards: Vec<Card>,
    projects: Vec<String>,
    on: usize,
    /// The notes and the choice these cards were read for.
    of: Option<(u64, usize)>,
    /// The card held, where it was taken, and where it is now.
    drag: Option<(usize, (f32, f32), (f32, f32))>,
    shown: Vec<(usize, R)>,
    lanes: Vec<R>,
    body: Body,
}
impl ColumnsPage {
    pub fn new(kind: Kind) -> ColumnsPage {
        ColumnsPage {
            kind,
            cards: vec![],
            projects: vec![],
            on: 0,
            of: None,
            drag: None,
            shown: vec![],
            lanes: vec![],
            body: Default::default(),
        }
    }
    fn names(&self) -> &'static [&'static str] {
        match self.kind {
            Kind::Projects => &LANES,
            Kind::Work => &STAGES,
        }
    }
    fn read(&mut self, a: &App) {
        self.cards.clear();
        match self.kind {
            Kind::Work => {
                let Some(n) = a.v.note(APPLY) else { return };
                for (line, c) in applications(&n.text) {
                    let column = STAGES.iter().position(|s| s.eq_ignore_ascii_case(&c[3])).unwrap_or(0);
                    let mut under = vec![c[1].clone()];
                    if !c[2].is_empty() {
                        under.push(format!("Sent {}", c[2]));
                    }
                    if !c[4].is_empty() {
                        under.push(format!("Next: {}", c[4]));
                    }
                    under.retain(|u| !u.is_empty());
                    self.cards.push(Card { column, title: c[0].clone(), under: under.join("\n"), path: APPLY.into(), line });
                }
            }
            Kind::Projects => {
                let mut notes: Vec<(String, Vec<Card>)> = vec![];
                for p in a.v.notes_in("Projects") {
                    let Some(n) = a.v.note(&p) else { continue };
                    let name = stem(&p).to_string();
                    let cards: Vec<Card> = n
                        .tasks
                        .iter()
                        .filter(|t| !t.text.trim().is_empty())
                        .filter_map(|t| {
                            Some(Card {
                                column: lane(t.mark)?,
                                title: crate::base::plain(&t.text),
                                under: name.clone(),
                                path: p.clone(),
                                line: t.line,
                            })
                        })
                        .collect();
                    if !cards.is_empty() {
                        notes.push((name, cards));
                    }
                }
                self.projects = notes.iter().map(|n| n.0.clone()).collect();
                self.on = self.on.min(self.projects.len());
                for (i, (_, cards)) in notes.into_iter().enumerate() {
                    if self.on == 0 || self.on == i + 1 {
                        self.cards.extend(cards);
                    }
                }
            }
        }
    }
    fn move_to(&mut self, a: &mut App, i: usize, column: usize) {
        let Some(c) = self.cards.get(i).cloned() else { return };
        if c.column == column {
            return;
        }
        let kind = self.kind;
        let today = iso(a.now);
        let done = a.change(&c.path, "The note is as it was.", |t| match kind {
            Kind::Work => restage(t, c.line, &c.title, column, &today),
            Kind::Projects => {
                let said = t
                    .split('\n')
                    .nth(c.line)
                    .filter(|l| crate::base::plain(l).contains(&c.title))
                    .and_then(|l| l.split_once("] "))
                    .map(|x| x.1.trim_end().to_string());
                remark(t, c.line, said.as_deref().unwrap_or(&c.title), [' ', '/', 'x'][column])
            }
        });
        if done {
            a.sound(if column + 1 == 3 && kind == Kind::Projects { Sound::Tick } else { Sound::Select });
        } else {
            a.toasts.problem("That card's line wasn't found. Open the note to move it.");
        }
    }
    fn add(&mut self, a: &mut App) {
        match self.kind {
            Kind::Work => a.open(
                Form::new("new application", "A place to apply to", "Keep")
                    .icon("landmark")
                    .field("Where, such as a studio or company", 1)
                    .field("Role (can be empty)", 1)
                    .field("What's next, such as send portfolio by 20 Jan", 1)
                    .save(|a, f| {
                        let place = f.text(0).trim().to_string();
                        if place.is_empty() {
                            return Err("Write where it is.".into());
                        }
                        let c = [place, f.text(1).trim().into(), String::new(), STAGES[0].into(), f.text(2).trim().into()];
                        if a.v.note(APPLY).is_none() {
                            let start = format!(
                                "---\ntype: applications\n---\n# Internships\n\n{HEAD}\n| --- | --- | --- | --- | --- |\n{}\n",
                                row(&c)
                            );
                            a.v.create(APPLY, start.as_bytes()).map_err(|e| format!("The note couldn't be made: {e}"))?;
                            a.renew();
                        } else if !a.change(APPLY, "The note is as it was.", |t| {
                            let mut lines: Vec<String> = t.split('\n').map(String::from).collect();
                            match applications(t).last() {
                                Some(last) => lines.insert(last.0 + 1, row(&c)),
                                None => lines.extend([String::new(), HEAD.into(), "| --- | --- | --- | --- | --- |".into(), row(&c)]),
                            }
                            Some(lines.join("\n"))
                        }) {
                            return Err("The note couldn't be changed.".into());
                        }
                        a.sound(Sound::Saved);
                        Ok(())
                    }),
            ),
            Kind::Projects => {
                if self.on == 0 {
                    return a.toasts.plain("Choose a project above first, then add its to-do.");
                }
                let name = self.projects[self.on - 1].clone();
                a.open(Form::new("new card", "A new to-do", "Keep").icon("circle-plus").field("What is there to do?", 1).save(
                    move |a, f| {
                        let what = f.text(0).trim().replace('\n', " ");
                        if what.is_empty() {
                            return Err("Write what there is to do.".into());
                        }
                        let path =
                            a.v.notes_in("Projects").into_iter().find(|p| stem(p) == name).ok_or("That project isn't there any more.")?;
                        if !a.change(&path, "The note is as it was.", |t| {
                            Some(crate::worldly::add_line(t, "To-dos", &format!("- [ ] {what}")))
                        }) {
                            return Err("The note couldn't be changed.".into());
                        }
                        a.sound(Sound::Saved);
                        Ok(())
                    },
                ));
            }
        }
    }
}
fn card_key(i: usize) -> u64 {
    id(("column card", i))
}
impl View for ColumnsPage {
    fn name(&self) -> &'static str {
        match self.kind {
            Kind::Projects => "projboard",
            Kind::Work => "internships",
        }
    }
    fn state(&self) -> String {
        self.cards.iter().map(|c| format!("{} in {}", c.title, self.names()[c.column])).collect::<Vec<_>>().join("; ")
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Move it on"), (Cap::Text("Drag"), "Move anywhere"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        // Left and right: to what lies beside it in the next column that has something.
        if let Key::Left | Key::Right = p.key
            && let Some(now) = (0..self.cards.len()).find(|i| card_key(*i) == a.ui.focus)
        {
            let spot = |i: usize| a.ui.spot(card_key(i)).map(|s| s.r);
            let Some(from) = spot(now) else { return false };
            let way = if p.key == Key::Left { -1.0 } else { 1.0 };
            let far = |r: R| ((r.x - from.x) * way, (r.y - from.y).abs());
            let to = (0..self.cards.len())
                .filter_map(|i| Some((i, far(spot(i)?))))
                .filter(|(_, f)| f.0 > 1.0)
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0).then(a.1.1.total_cmp(&b.1.1)));
            return match to {
                Some((i, _)) => {
                    a.ui.set(card_key(i));
                    a.sound(Sound::Move);
                    true
                }
                None => false,
            };
        }
        page_key(a, &mut self.body, p)
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        match m {
            Mouse::Down(x, y) => {
                let on = self.shown.iter().find(|s| x >= s.1.x && x <= s.1.right() && y >= s.1.y && y <= s.1.bottom());
                let Some(&(i, _)) = on else { return false };
                self.drag = Some((i, (x, y), (x, y)));
                true
            }
            Mouse::Move(x, y) => {
                if let Some(d) = &mut self.drag {
                    d.2 = (x, y);
                }
                self.drag.is_some()
            }
            Mouse::Up(_, _) => {
                let Some((i, from, to)) = self.drag.take() else { return false };
                if (to.0 - from.0).hypot(to.1 - from.1) < 8.0 * a.u {
                    self.press(a, CARD + i as u32);
                } else if let Some(col) = self.lanes.iter().position(|l| to.0 >= l.x && to.0 <= l.right()) {
                    self.move_to(a, i, col);
                }
                true
            }
        }
    }
    fn draw(&mut self, a: &mut App) {
        if self.of != Some((a.v.rev, self.on)) {
            self.read(a);
            self.of = Some((a.v.rev, self.on));
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let (title, add, note) = match self.kind {
            Kind::Projects => ("Project board", "Add a to-do", None),
            Kind::Work => ("Internships", "Add a place", a.v.note(APPLY).map(|_| stem(APPLY).to_string())),
        };
        let mut buttons = vec![(Some("plus"), add.to_string(), Act::Tell(ADD))];
        if let Some(n) = note {
            buttons.push((Some("file-text"), n, Act::Tell(OPEN)));
        }
        let mut y = a.page_head(title, "", buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        if self.kind == Kind::Projects && !self.projects.is_empty() {
            let mut l = vec!["All projects".to_string()];
            l.extend(self.projects.clone());
            y = crate::lore::pages::many_chips(a, "board project", edge, y, wide, &l, self.on, PICK, 3, "Which project?");
        }
        if self.cards.is_empty() {
            let t = match self.kind {
                Kind::Projects => {
                    "To-dos in your project notes show up here: open ones under To do, [/] under Doing, ticked ones under Done."
                }
                Kind::Work => "Keep track of where you applied, who answered and what's next. Press “Add a place” to begin.",
            };
            a.g.text(t, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        let names = self.names();
        let gap = 14.0 * u;
        let cw = (wide - gap * (names.len() - 1) as f32) / names.len() as f32;
        self.lanes = (0..names.len()).map(|i| r(edge + i as f32 * (cw + gap), y, cw, h - y)).collect();
        let head = a.m(34.0, 44.0);
        for (i, name) in names.iter().enumerate() {
            let l = self.lanes[i];
            let n = self.cards.iter().filter(|c| c.column == i).count();
            let over = self.drag.is_some_and(|d| d.2.0 >= l.x && d.2.0 <= l.right());
            a.g.block(r(l.x, l.y, l.w, head - 6.0 * u), 10.0 * u, if over { accent(0.35) } else { white(0.07) });
            a.g.text(&format!("{name}  {n}"), l.x, l.y + 6.0 * u, font(a.m(13.5, 18.0)).bold().centre(), l.w, white(0.95));
        }
        y += head;
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        self.shown.clear();
        let mut tall = vec![0.0f32; names.len()];
        // How many of each column were put down already.
        let mut place = vec![0u32; names.len()];
        let order: Vec<Card> = self.cards.clone();
        for (i, c) in order.iter().enumerate() {
            let l = self.lanes[c.column];
            let title = font(a.m(13.5, 17.0)).weight(700).lines(3);
            let small = font(a.m(12.0, 15.0)).lines(3);
            let th = a.g.words(&c.title, title, cw - 24.0 * u).h;
            let uh = if c.under.is_empty() { 0.0 } else { a.g.words(&c.under, small, cw - 24.0 * u).h + 4.0 * u };
            let each = th + uh + 20.0 * u;
            let card = r(l.x, top + tall[c.column], cw, each);
            let key = card_key(i);
            a.ui.row = 20 + place[c.column];
            place[c.column] += 1;
            a.ui.put(&a.g, key, card, Act::Tell(CARD + i as u32));
            self.body.at(key, tall[c.column], tall[c.column] + each + 8.0 * u);
            tall[c.column] += each + 8.0 * u;
            if card.y > h || card.bottom() < y {
                continue;
            }
            self.shown.push((i, card));
            let held = self.drag.is_some_and(|d| d.0 == i);
            a.g.block(
                card,
                10.0 * u,
                white(if held {
                    0.03
                } else if a.ui.lit(key) {
                    0.13
                } else {
                    0.06
                }),
            );
            if !held {
                a.g.text(&c.title, card.x + 12.0 * u, card.y + 10.0 * u, title, cw - 24.0 * u, white(0.97));
                if !c.under.is_empty() {
                    a.g.text(&c.under, card.x + 12.0 * u, card.y + 14.0 * u + th, small, cw - 24.0 * u, QUIET);
                }
                a.ring(key, card, 10.0 * u);
            }
        }
        let all = tall.iter().fold(0.0f32, |m, &t| m.max(t));
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
        if let Some((i, from, to)) = self.drag
            && (to.0 - from.0).hypot(to.1 - from.1) >= 8.0 * u
            && let Some(c) = self.cards.get(i)
        {
            let card = r(to.0 - cw / 2.0, to.1 - 24.0 * u, cw, 56.0 * u);
            a.g.block(card, 10.0 * u, night(0.92));
            a.g.block(card, 10.0 * u, accent(0.35));
            a.g.text(&c.title, card.x + 12.0 * u, card.y + 10.0 * u, font(a.m(13.5, 17.0)).weight(700).lines(2), cw - 24.0 * u, white(1.0));
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            ADD => self.add(a),
            OPEN => a.open_note(APPLY, None),
            n if n >= CARD => {
                let i = (n - CARD) as usize;
                if let Some(c) = self.cards.get(i) {
                    let next = (c.column + 1) % self.names().len();
                    self.move_to(a, i, next);
                }
            }
            n if n >= PICK => {
                self.on = (n - PICK) as usize;
                self.body = Default::default();
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_move_between_columns() {
        let t = "## To-dos\r\n- [ ] One\r\n  - [/] Two, due 3 Jan\r\n";
        let n = remark(t, 2, "Two, due 3 Jan", 'x').unwrap();
        assert!(n.contains("- [x] Two, due 3 Jan\r\n") && n.contains("- [ ] One"));
        assert_eq!((lane(' '), lane('/'), lane('x'), lane('-')), (Some(0), Some(1), Some(2), None));
        let t = format!("# Internships\n\n{HEAD}\n| --- | --- | --- | --- | --- |\n| Studio A | Junior |  | To apply | send it |\n");
        let rows = applications(&t);
        assert_eq!(rows.len(), 1);
        let n = restage(&t, rows[0].0, "Studio A", 1, "2027-01-02").unwrap();
        assert!(n.contains("| Studio A | Junior | 2027-01-02 | Applied | send it |"), "{n}");
    }
}
