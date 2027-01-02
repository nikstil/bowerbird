//! The city cut through the middle: what's above ground over what's below, from a table in your notes.
use super::data::{self, Table};
use crate::{app::*, gfx::*, pages::*, sounds::Sound, ui::*};

const PICK: u32 = 100;
const OPEN: u32 = 1;

#[derive(Default)]
pub struct CityPage {
    read: bool,
    table: Option<Table>,
    on: Option<(usize, bool)>,
    links: Vec<String>,
    body: Body,
}
/// A table that has what's above in its first column and what's below in its second.
pub fn is_cut(t: &Table) -> bool {
    let has = |i: usize, words: &[&str]| t.head.get(i).is_some_and(|h| words.iter().any(|w| h.to_lowercase().contains(w)));
    has(0, &["surface", "above", "upper"]) && has(1, &["mirror", "under", "below", "lower"]) && !t.rows.is_empty()
}
/// A cell as a name and what's said after it: "Name: the rest".
pub fn name_and_rest(cell: &str) -> (String, String) {
    let p = data::plain(cell);
    match p.split_once(':') {
        Some((n, r)) => (n.trim().to_string(), r.trim().to_string()),
        None => (p, String::new()),
    }
}
fn links_of(cell: &str) -> Vec<String> {
    cell.split("[[").skip(1).filter_map(|p| p.split_once("]]")).map(|p| p.0.split('|').next().unwrap_or("").to_string()).collect()
}
impl View for CityPage {
    fn name(&self) -> &'static str {
        "citycut"
    }
    fn state(&self) -> String {
        let names: Vec<String> = self.table.as_ref().map_or_else(Vec::new, |t| {
            t.rows.iter().map(|r| format!("{} over {}", name_and_rest(&r[0]).0, name_and_rest(&r[1]).0)).collect()
        });
        names.join("; ")
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn changed(&mut self, _a: &mut App) {
        self.read = false;
    }
    fn draw(&mut self, a: &mut App) {
        if !self.read {
            self.read = true;
            self.table = data::find_table(&a.v, is_cut);
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let buttons =
            if self.links.is_empty() { vec![] } else { vec![(Some("file-text"), format!("Open {}", self.links[0]), Act::Tell(OPEN))] };
        let y = a.page_head("City in section", "", buttons);
        a.ui.fallback = id(("page button", 0));
        let Some(t) = self.table.clone() else {
            let text = "A table in your World whose first column is above ground (its head says “Surface” or “Above”) and second is below (“Mirror”, “Under” or “Below”) becomes a cut through the city.";
            a.g.text(text, edge, y, font(a.m(15.0, 20.0)).lines(4), (w - edge * 2.0).min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        };
        let wide = w - edge * 2.0;
        let detail = a.m(130.0, 170.0);
        let space = h - y - detail - 70.0 * u;
        let n = t.rows.len();
        let cw = wide / n as f32;
        let ground = y + space * 0.52;
        // The sky, the skyline, the street, then rock.
        a.g.block(r(edge, y, wide, space), 16.0 * u, rgba(24, 32, 62, 0.9));
        let mut rnd = 97u32;
        let mut next = move || {
            rnd = rnd.wrapping_mul(1103515245).wrapping_add(12345);
            ((rnd >> 16) & 1023) as f32 / 1023.0
        };
        for i in 0..n * 5 {
            let bw = cw / 5.0;
            let bh = (0.18 + next() * 0.55) * space * 0.34;
            let x = edge + i as f32 * bw;
            a.g.block(r(x + 2.0 * u, ground - bh, bw - 4.0 * u, bh), 2.0 * u, rgba(12, 16, 36, 1.0));
            for k in 0..(bh / (14.0 * u)) as usize {
                if next() > 0.55 {
                    a.g.block(
                        r(x + 6.0 * u + next() * (bw - 20.0 * u), ground - bh + 6.0 * u + k as f32 * 14.0 * u, 5.0 * u, 3.0 * u),
                        1.0,
                        rgba(140, 220, 255, 0.8),
                    );
                }
            }
        }
        a.g.block(r(edge, ground, wide, y + space - ground), 0.0, rgba(44, 30, 28, 1.0));
        a.g.block(r(edge, ground - 2.0 * u, wide, 5.0 * u), 0.0, accent(0.9));
        for (i, row) in t.rows.iter().enumerate() {
            let x = edge + i as f32 * cw;
            let above = name_and_rest(&row[0]);
            let below = name_and_rest(&row[1]);
            for (under, name) in [(false, &above.0), (true, &below.0)] {
                let area = if under {
                    r(x + 8.0 * u, ground + space * 0.16, cw - 16.0 * u, space * 0.26)
                } else {
                    r(x + 8.0 * u, y + 14.0 * u, cw - 16.0 * u, space * 0.15)
                };
                let key = id(("city", i, under));
                a.ui.row = if under { 7 } else { 5 };
                a.ui.put(&a.g, key, area, Act::Tell(PICK + (i * 2 + under as usize) as u32));
                let on = self.on == Some((i, under));
                let fill = if on {
                    accent(0.4)
                } else if a.ui.lit(key) {
                    white(0.2)
                } else {
                    night(0.55)
                };
                a.g.block(area, 10.0 * u, fill);
                a.g.text(
                    name,
                    area.x + 8.0 * u,
                    area.y + area.h / 2.0 - a.m(18.0, 24.0),
                    font(a.m(15.0, 19.0)).bold().centre().lines(2),
                    area.w - 16.0 * u,
                    white(0.98),
                );
                a.ring(key, area, 10.0 * u);
            }
            // The way down between them.
            let sx = x + cw / 2.0;
            a.g.line(sx, ground, sx, ground + space * 0.16, 4.0 * u, white(0.5));
            for k in 0..5 {
                let ry = ground + 4.0 * u + k as f32 * space * 0.03;
                a.g.line(sx - 7.0 * u, ry, sx + 7.0 * u, ry, 2.0 * u, white(0.5));
            }
            if let Some(choke) = row.get(2) {
                a.g.text(
                    &data::plain(choke),
                    x + 10.0 * u,
                    ground + 8.0 * u,
                    font(a.m(10.5, 14.0)).lines(3),
                    cw / 2.0 - 20.0 * u,
                    white(0.75),
                );
            }
        }
        let card = r(edge, y + space + 12.0 * u, wide, detail - 12.0 * u);
        a.g.block(card, 12.0 * u, white(0.06));
        let (title, text) = match self.on {
            Some((i, under)) => {
                let (name, rest) = name_and_rest(&t.rows[i][under as usize]);
                let who = t.rows[i].get(3).map(|s| data::plain(s)).unwrap_or_default();
                (name, if who.is_empty() { rest } else { format!("{rest}\n{who}") })
            }
            None => ("Press a district".to_string(), "Above is the street, below is what's under it.".to_string()),
        };
        a.g.text(&title, card.x + 18.0 * u, card.y + 12.0 * u, font(a.m(17.0, 22.0)).bold(), card.w - 36.0 * u, white(0.98));
        a.g.text(&text, card.x + 18.0 * u, card.y + a.m(40.0, 52.0), font(a.m(12.5, 16.0)).lines(5), card.w - 36.0 * u, white(0.85));
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= PICK {
            let (i, under) = (((n - PICK) / 2) as usize, (n - PICK) % 2 == 1);
            self.on = Some((i, under));
            self.links = self.table.as_ref().and_then(|t| t.rows.get(i)).map(|r| links_of(&r[under as usize])).unwrap_or_default();
            a.sound(Sound::Tick);
        } else if n == OPEN
            && let Some(link) = self.links.first()
            && let Some(p) = a.v.linked(link, "World/World.md")
        {
            a.open_note(&p, None);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_cut_is_known_by_its_heads() {
        let t = |a: &str, b: &str| Table { head: vec![a.into(), b.into()], rows: vec![vec!["x".into(), "y".into()]], path: String::new() };
        assert!(is_cut(&t("Surface District", "Cellar Mirror")));
        assert!(is_cut(&t("Above ground", "Below")));
        assert!(!is_cut(&t("Tier", "Bracket")));
        assert_eq!(name_and_rest("[[A|The Quay]]: towers"), ("The Quay".to_string(), "towers".to_string()));
    }
}
