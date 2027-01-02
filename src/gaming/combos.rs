//! Combos written in numpad notation, drawn as directions and buttons. They live in a note you can edit anywhere.
use crate::{
    app::*,
    base::Worked,
    boxes::{Chip, Form},
    gfx::*,
    pages::*,
    sounds::Sound,
    ui::*,
    vault::stem,
};
use std::rc::Rc;

pub const NOTE: &str = "Projects/Combos.md";
const NEW: u32 = 1;
const OPEN: u32 = 2;
const GROUP: u32 = 100;
const PRACTISE: u32 = 1000;

/// One step of a combo: where the stick goes, what's pressed, and words such as "j." in front.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Move {
    pub pre: String,
    pub dirs: Vec<u8>,
    pub button: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Combo {
    pub group: String,
    pub moves: Vec<Move>,
    pub about: String,
}
/// "j.236S" is a jump, down to forward, and S.
pub fn move_of(word: &str) -> Move {
    let mut m = Move::default();
    let mut rest = word.trim();
    for p in ["dl.", "j.", "c.", "f.", "jc.", "cr.", "st."] {
        if rest.to_lowercase().starts_with(p) {
            m.pre.push_str(p);
            rest = &rest[p.len()..];
        }
    }
    let digits: String = rest.chars().take_while(|c| ('1'..='9').contains(c)).collect();
    m.dirs = digits.bytes().map(|b| b - b'0').collect();
    m.button = rest[digits.len()..].trim().to_string();
    m
}
/// Moves are parted by ">", ",", "~" or "xx".
pub fn moves_of(line: &str) -> Vec<Move> {
    line.replace(" xx ", ">").split(['>', ',', '~']).map(str::trim).filter(|w| !w.is_empty()).map(move_of).collect()
}
/// "## Name" starts a group; "- 5K > 5H: what it's for" is a combo.
pub fn combos_in(text: &str) -> Vec<Combo> {
    let mut group = String::new();
    let mut out = vec![];
    for l in text.lines() {
        if let Some(h) = l.strip_prefix("## ") {
            group = h.trim().to_string();
        } else if let Some(c) = l.trim().strip_prefix("- ") {
            let (notation, about) = c.split_once(": ").unwrap_or((c, ""));
            let moves = moves_of(notation);
            // Ordinary sentences in a list are left alone.
            if !moves.is_empty()
                && moves.iter().all(|m| !m.dirs.is_empty() || (!m.button.is_empty() && m.button.len() <= 4 && !m.button.contains(' ')))
            {
                out.push(Combo { group: group.clone(), moves, about: about.trim().to_string() });
            }
        }
    }
    out
}
/// The arrow of a numpad direction, as steps right and down (5 is none).
pub fn way(d: u8) -> (f32, f32) {
    let (x, y) = (((d - 1) % 3) as f32 - 1.0, 1.0 - ((d - 1) / 3) as f32);
    (x, y)
}
/// A direction arrow in a circle.
pub fn draw_dir(g: &mut Gfx, x: f32, y: f32, size: f32, d: u8, c: Colour) {
    let (cx, cy, r) = (x + size / 2.0, y + size / 2.0, size * 0.34);
    let (dx, dy) = way(d);
    if dx == 0.0 && dy == 0.0 {
        return g.dot(cx, cy, size * 0.1, c);
    }
    let n = (dx * dx + dy * dy).sqrt();
    let (ux, uy) = (dx / n, dy / n);
    let (tx, ty) = (cx + ux * r, cy + uy * r);
    let w = size * 0.09;
    g.line(cx - ux * r, cy - uy * r, tx, ty, w, c);
    for side in [-1.0f32, 1.0] {
        let (bx, by) = (-ux * 0.75 - uy * side * 0.62, -uy * 0.75 + ux * side * 0.62);
        g.line(tx, ty, tx + bx * r * 0.85, ty + by * r * 0.85, w, c);
    }
}
fn button_colour(b: &str) -> Colour {
    match b.to_uppercase().chars().next().unwrap_or(' ') {
        'P' => rgba(232, 118, 180, 1.0),
        'K' => rgba(82, 150, 236, 1.0),
        'S' => rgba(74, 184, 120, 1.0),
        'H' => rgba(224, 82, 72, 1.0),
        'D' => rgba(238, 166, 56, 1.0),
        _ => rgba(140, 140, 160, 1.0),
    }
}
/// Draws a move from x; gives back its width. `lit` marks it as done.
pub fn draw_move(a: &mut App, x: f32, y: f32, size: f32, m: &Move, lit: bool) -> f32 {
    let mut at = x;
    let back = if lit { accent(0.45) } else { white(0.09) };
    let pre = if m.pre.is_empty() { 0.0 } else { a.g.words(&m.pre, font(size * 0.42).bold(), 200.0).w + 4.0 };
    let button = if m.button.is_empty() { 0.0 } else { size.max(a.g.words(&m.button, font(size * 0.45).bold(), 200.0).w + size * 0.4) };
    let total = pre + m.dirs.len() as f32 * size * 0.74 + button + size * 0.3;
    a.g.block(r(x, y - size * 0.12, total, size * 1.24), size * 0.3, back);
    at += size * 0.15;
    if !m.pre.is_empty() {
        a.g.text(&m.pre, at, y + size * 0.27, font(size * 0.42).bold(), 200.0, white(0.75));
        at += pre;
    }
    for &d in &m.dirs {
        draw_dir(&mut a.g, at, y + size * 0.13, size * 0.74, d, white(0.96));
        at += size * 0.74;
    }
    if !m.button.is_empty() {
        a.g.block(r(at + size * 0.04, y + size * 0.06, button - size * 0.08, size * 0.88), size * 0.44, button_colour(&m.button));
        a.g.text(&m.button, at, y + size * 0.23, font(size * 0.45).bold().centre(), button, white(1.0));
    }
    total
}

#[derive(Default)]
pub struct ComboPage {
    group: usize,
    body: Body,
    shown: Vec<Combo>,
}
fn read(a: &App) -> Rc<Vec<Combo>> {
    thread_local!(static KNOWN: Worked<u64, Vec<Combo>> = const { Worked::new() });
    KNOWN.with(|k| k.get(a.v.rev, || a.v.note(NOTE).map_or_else(Vec::new, |n| combos_in(&n.text))))
}
fn groups(all: &[Combo]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in all {
        if !out.contains(&c.group) {
            out.push(c.group.clone());
        }
    }
    out
}
impl App {
    fn new_combo(&mut self, group: &str) {
        let chips: Vec<Chip> =
            groups(&read(self)).into_iter().filter(|g| !g.is_empty()).map(|g| Chip { icon: "", label: g.clone(), value: g }).collect();
        let on = chips.iter().position(|c| c.value == group);
        let mut f = Form::new("new combo", "A new combo", "Keep")
            .icon("swords")
            .field("The combo, such as 5K > 5H > 236S", 1)
            .field("What it's for (can be empty)", 1)
            .fill("For which character or game", if on.is_some() { "" } else { group }, 1);
        if !chips.is_empty() {
            f = f.chips("Or one you have", "group", chips, on);
        }
        self.open(f.save(|a, f| {
            let combo = f.text(0).trim().replace('\n', " ");
            if moves_of(&combo).is_empty() {
                return Err("Write the combo, parted by > or commas.".into());
            }
            let group = match f.text(2).trim() {
                "" => f.chosen(0).unwrap_or("Combos").to_string(),
                g => g.to_string(),
            };
            let about = f.text(1).trim().replace('\n', " ");
            let line = if about.is_empty() { format!("- {combo}") } else { format!("- {combo}: {about}") };
            if a.v.note(NOTE).is_none() {
                let start = "---\ntype: combos\n---\nCombos in numpad notation. A heading is a character or game.\n";
                a.v.create(NOTE, start.as_bytes()).map_err(|e| format!("The note couldn't be made: {e}"))?;
                a.renew();
            }
            if !a.change(NOTE, "The note is as it was.", |t| Some(crate::worldly::add_line(t, &group, &line))) {
                return Err("The note couldn't be changed.".into());
            }
            a.sound(Sound::Saved);
            Ok(())
        }));
    }
}
impl View for ComboPage {
    fn name(&self) -> &'static str {
        "combos"
    }
    fn state(&self) -> String {
        self.shown.iter().map(|c| format!("{} moves {}", c.moves.len(), c.about)).collect::<Vec<_>>().join("; ")
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Practise"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let all = read(a);
        let names = groups(&all);
        self.group = self.group.min(names.len().saturating_sub(1));
        let mut buttons = vec![(Some("plus"), "New combo".to_string(), Act::Tell(NEW))];
        if a.v.note(NOTE).is_some() {
            buttons.push((Some("file-text"), stem(NOTE).to_string(), Act::Tell(OPEN)));
        }
        let mut y = a.page_head("Combo notebook", "", buttons);
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        if all.is_empty() {
            let t = "Write combos as numbers and buttons: 236S is a quarter circle forward and S, j.H is H in the air. They're kept in a note called Combos.";
            a.g.text(t, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        if names.len() > 1 || !names[0].is_empty() {
            let l: Vec<String> = names.iter().map(|n| if n.is_empty() { "Other".into() } else { n.clone() }).collect();
            y = crate::lore::pages::many_chips(a, "combo group", edge, y, wide, &l, self.group, GROUP, 3, "Which fighter?");
        }
        self.shown = all.iter().filter(|c| c.group == names[self.group]).cloned().collect();
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let mut cy = y - at;
        let size = a.m(36.0, 48.0);
        let shown = std::mem::take(&mut self.shown);
        for (i, c) in shown.iter().enumerate() {
            // Measure first, then draw: long combos take more lines.
            let widths: Vec<f32> = c
                .moves
                .iter()
                .map(|m| {
                    let pre = if m.pre.is_empty() { 0.0 } else { a.g.words(&m.pre, font(size * 0.42).bold(), 200.0).w + 4.0 };
                    let b = if m.button.is_empty() {
                        0.0
                    } else {
                        size.max(a.g.words(&m.button, font(size * 0.45).bold(), 200.0).w + size * 0.4)
                    };
                    pre + m.dirs.len() as f32 * size * 0.74 + b + size * 0.3
                })
                .collect();
            let gap = size * 0.6;
            let mut lines = 1;
            let mut x = 0.0;
            for wd in &widths {
                if x + wd > wide - 40.0 * u && x > 0.0 {
                    lines += 1;
                    x = 0.0;
                }
                x += wd + gap;
            }
            let about = if c.about.is_empty() { 0.0 } else { a.m(26.0, 34.0) };
            let each = lines as f32 * (size * 1.5) + about + 22.0 * u;
            let card = r(edge, cy, wide, each);
            let key = id(("combo", i));
            a.ui.row = 20 + i as u32;
            a.ui.put(&a.g, key, card, Act::Tell(PRACTISE + i as u32));
            self.body.at(key, cy - (y - at), cy - (y - at) + each + 10.0 * u);
            if cy < h && card.bottom() > y - each {
                a.g.block(card, 14.0 * u, white(if a.ui.lit(key) { 0.11 } else { 0.05 }));
                if !c.about.is_empty() {
                    a.g.text(&c.about, card.x + 20.0 * u, cy + 12.0 * u, font(a.m(13.5, 17.0)).weight(700), wide - 40.0 * u, accent(1.0));
                }
                let (mut x, mut ly) = (card.x + 20.0 * u, cy + 14.0 * u + about);
                for (k, (m, wd)) in c.moves.iter().zip(&widths).enumerate() {
                    if x + wd > card.right() - 20.0 * u && x > card.x + 20.0 * u {
                        x = card.x + 20.0 * u;
                        ly += size * 1.5;
                    }
                    draw_move(a, x, ly, size, m, false);
                    x += wd;
                    if k + 1 < c.moves.len() {
                        a.g.icon("chevron-right", x + gap * 0.1, ly + size * 0.25, size * 0.5, 2.0, white(0.5));
                    }
                    x += gap;
                }
                a.ring(key, card, 14.0 * u);
            }
            cy += each + 10.0 * u;
        }
        self.shown = shown;
        let all = cy + at - y;
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            NEW => {
                let g = self.shown.first().map_or(String::new(), |c| c.group.clone());
                a.new_combo(&g);
            }
            OPEN => a.open_note(NOTE, None),
            n if n >= PRACTISE => {
                if let Some(c) = self.shown.get((n - PRACTISE) as usize).cloned() {
                    a.s.add("trainer");
                    a.page(super::trainer::TrainerPage::new(Some(c)));
                }
            }
            n if n >= GROUP => {
                self.group = (n - GROUP) as usize;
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
    fn numpad_notation_is_read() {
        let m = moves_of("5K > c.S, 236H xx j.632146HS");
        assert_eq!(m.len(), 4);
        assert_eq!(m[0], Move { pre: String::new(), dirs: vec![5], button: "K".into() });
        assert_eq!(m[1].pre, "c.");
        assert_eq!(m[2], Move { pre: String::new(), dirs: vec![2, 3, 6], button: "H".into() });
        assert_eq!(m[3].dirs, [6, 3, 2, 1, 4, 6]);
        assert_eq!(way(6), (1.0, 0.0));
        assert_eq!(way(1), (-1.0, 1.0));
        assert_eq!(way(8), (0.0, -1.0));
        let c = combos_in("## A\n- 5K > 2D: off a poke\n- just words\n## B\n- 5P");
        assert_eq!((c.len(), c[0].group.as_str(), c[0].about.as_str(), c[1].group.as_str()), (2, "A", "off a poke", "B"));
    }
}
