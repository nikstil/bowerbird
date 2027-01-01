//! Documents and posters from inside your world, in your own words, made as pictures.
use crate::{
    app::*,
    boxes::Form,
    gfx::*,
    pages::*,
    paintshop,
    pics::{Px, at_once, png},
    sounds::Sound,
    ui::*,
};
use std::rc::Rc;

const WORDS: u32 = 1;
const KEEP: u32 = 2;
const STYLE: u32 = 100;
const INK: u32 = 200;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Form,
    Poster,
}
const FORMS: [&str; 3] = ["Official form", "Memo", "Stamped notice"];
const POSTERS: [&str; 4] = ["Blocks", "Warning", "Sunrise", "Rays"];
const INKS: [(&str, [u8; 3]); 5] =
    [("Red", [184, 40, 46]), ("Blue", [28, 74, 150]), ("Amber", [214, 136, 24]), ("Teal", [14, 118, 112]), ("Violet", [98, 54, 150])];

#[derive(Clone, Debug)]
pub struct Words {
    pub title: String,
    pub number: String,
    pub from: String,
    pub to: String,
    pub body: String,
    pub stamp: String,
}
impl Words {
    fn start(kind: Kind) -> Words {
        let w = |s: &str| s.to_string();
        match kind {
            Kind::Form => Words {
                title: w("Official notice"),
                number: w("Form 1-A"),
                from: w("The Office"),
                to: w("Whom it concerns"),
                body: w("Write what this paper says. Press Words to change any of it."),
                stamp: w("Filed"),
            },
            Kind::Poster => Words {
                title: w("Stand together"),
                number: w(""),
                from: w(""),
                to: w(""),
                body: w("Your slogan goes here"),
                stamp: w("A message for everyone"),
            },
        }
    }
}
pub struct PaperPage {
    kind: Kind,
    style: usize,
    ink: usize,
    words: Words,
    made: Option<(Rc<Pic>, Px)>,
    body: Body,
}
fn copy(p: &Px) -> Px {
    Px { px: p.px.clone(), w: p.w, h: p.h }
}
impl PaperPage {
    pub fn new(a: &mut App, kind: Kind) -> PaperPage {
        let mut p = PaperPage { kind, style: 0, ink: 0, words: Words::start(kind), made: None, body: Default::default() };
        p.render(a);
        p
    }
    fn size(&self) -> (u32, u32) {
        match self.kind {
            Kind::Form => (1240, 1754),
            Kind::Poster => (1200, 1600),
        }
    }
    /// Draws the paper into a picture. Only outside of a frame.
    fn render(&mut self, a: &mut App) {
        let (w, h) = self.size();
        let ink = INKS[self.ink].1;
        let ground = match (self.kind, self.style) {
            (Kind::Form, _) => rgba(241, 236, 224, 1.0),
            (Kind::Poster, 0) => rgba(236, 229, 212, 1.0),
            (Kind::Poster, 1) => rgba(18, 18, 20, 1.0),
            (Kind::Poster, 2) => rgba(28, 30, 62, 1.0),
            _ => rgba(ink[0], ink[1], ink[2], 1.0),
        };
        let Ok(t) = a.g.paint_begin(w, h, ground) else { return a.toasts.problem("The picture couldn't be made.") };
        match self.kind {
            Kind::Form => self.paper(a, w as f32, h as f32),
            Kind::Poster => self.poster(a, w as f32, h as f32),
        }
        match a.g.paint_end(t) {
            Ok(px) => {
                let px = Px { px, w, h };
                self.made = at_once(&a.g, &px).map(|pic| (pic, px));
            }
            Err(_) => a.toasts.problem("The picture couldn't be made."),
        }
    }
    fn paper(&self, a: &mut App, w: f32, h: f32) {
        let [r0, g0, b0] = INKS[self.ink].1;
        let ink = rgba(r0, g0, b0, 1.0);
        let black = rgba(28, 26, 24, 1.0);
        let soft = rgba(28, 26, 24, 0.55);
        let m = 110.0;
        let wide = w - m * 2.0;
        let words = &self.words;
        let line = |a: &mut App, y: f32| a.g.block(r(m, y, wide, 3.0), 0.0, black);
        let mut y = m;
        if self.style == 1 {
            a.g.text("MEMORANDUM", m, y, font(64.0).bold(), wide, black);
            y += 96.0;
            line(a, y);
            y += 30.0;
            for (k, v) in [("TO", &words.to), ("FROM", &words.from), ("REF", &words.number), ("RE", &words.title)] {
                a.g.text(k, m, y, font(26.0).weight(700), 150.0, soft);
                a.g.text(v, m + 170.0, y, font(28.0), wide - 170.0, black);
                y += 52.0;
            }
            y += 12.0;
            line(a, y);
            y += 50.0;
        } else {
            if self.style == 2 {
                a.g.block(r(0.0, 0.0, w, 46.0), 0.0, ink);
                a.g.block(r(0.0, h - 46.0, w, 46.0), 0.0, ink);
            }
            a.g.text(&words.from.to_uppercase(), m, y, font(28.0).weight(700), wide * 0.7, soft);
            a.g.text(&words.number, w - m - 300.0, y, font(28.0).weight(700), 300.0, ink);
            y += 60.0;
            a.g.text(&words.title.to_uppercase(), m, y, font(62.0).bold().lines(2), wide, black);
            y += 170.0;
            line(a, y);
            y += 28.0;
            a.g.text("ADDRESSED TO", m, y, font(22.0).weight(700), 260.0, soft);
            a.g.text(&words.to, m + 280.0, y - 3.0, font(30.0), wide - 280.0, black);
            y += 60.0;
            line(a, y);
            y += 50.0;
        }
        a.g.text(&words.body, m, y, font(31.0).lines(20), wide, black);
        // Boxes to tick and a line to sign, as real forms have.
        let low = h - 330.0;
        if self.style == 0 {
            for (i, t) in ["Received", "Read aloud", "Refused"].iter().enumerate() {
                let x = m + i as f32 * 300.0;
                for (bx, by, bw, bh) in [(0.0, 0.0, 34.0, 3.0), (0.0, 31.0, 34.0, 3.0), (0.0, 0.0, 3.0, 34.0), (31.0, 0.0, 3.0, 34.0)] {
                    a.g.block(r(x + bx, low + by, bw, bh), 0.0, black);
                }
                a.g.text(t, x + 52.0, low + 1.0, font(26.0), 240.0, black);
            }
        }
        a.g.block(r(m, h - 170.0, 420.0, 2.0), 0.0, black);
        a.g.text("Signature", m, h - 155.0, font(22.0), 300.0, soft);
        // The stamp, set at a slant.
        if !words.stamp.is_empty() {
            let (sw, sh) = (420.0, 120.0);
            let (cx, cy) = (w - m - sw / 2.0, h - 220.0);
            let red = rgba(r0, g0, b0, 0.85);
            a.g.spin(cx, cy, -8.0);
            for (pad, thick) in [(0.0, 8.0), (14.0, 3.0)] {
                let (x0, y0, x1, y1) = (cx - sw / 2.0 + pad, cy - sh / 2.0 + pad, cx + sw / 2.0 - pad, cy + sh / 2.0 - pad);
                for (ax, ay, bx, by) in [(x0, y0, x1, y0), (x1, y0, x1, y1), (x1, y1, x0, y1), (x0, y1, x0, y0)] {
                    a.g.line(ax, ay, bx, by, thick, red);
                }
            }
            let word = a.g.words(&words.stamp.to_uppercase(), font(56.0).bold(), sw - 50.0);
            a.g.say(&word, cx - word.w / 2.0, cy - word.h / 2.0, red);
            a.g.plainly(1.0);
        }
    }
    fn poster(&self, a: &mut App, w: f32, h: f32) {
        let [r0, g0, b0] = INKS[self.ink].1;
        let ink = rgba(r0, g0, b0, 1.0);
        let words = &self.words;
        let cream = rgba(236, 229, 212, 1.0);
        let black = rgba(18, 18, 20, 1.0);
        let big = |a: &mut App, y: f32, c: Colour, size: f32| {
            a.g.text(&words.title.to_uppercase(), 70.0, y, font(size).bold().centre().lines(3), w - 140.0, c)
        };
        match self.style {
            0 => {
                a.g.dot(w * 0.62, h * 0.34, w * 0.34, ink);
                a.g.block(r(0.0, h * 0.5, w * 0.55, h * 0.06), 0.0, black);
                a.g.block(r(w * 0.14, h * 0.18, w * 0.16, h * 0.4), 0.0, black);
                big(a, h * 0.62, black, 130.0);
                a.g.text(&words.body, 80.0, h * 0.86, font(48.0).weight(600).centre().lines(2), w - 160.0, ink);
                a.g.text(&words.stamp.to_uppercase(), 80.0, h - 70.0, font(28.0).weight(700).centre(), w - 160.0, black);
            }
            1 => {
                let yellow = rgba(250, 196, 24, 1.0);
                let mut x = -h;
                while x < w + h {
                    a.g.line(x, 0.0, x + 300.0, 300.0, 60.0, yellow);
                    a.g.line(x, h - 300.0, x + 300.0, h, 60.0, yellow);
                    x += 160.0;
                }
                a.g.block(r(0.0, 200.0, w, h - 400.0), 0.0, black);
                a.g.icon("triangle-alert", w / 2.0 - 160.0, 250.0, 320.0, 1.6, yellow);
                big(a, h * 0.42, cream, 130.0);
                a.g.text(&words.body, 90.0, h * 0.68, font(48.0).centre().lines(3), w - 180.0, yellow);
                a.g.text(&words.stamp.to_uppercase(), 90.0, h - 260.0, font(28.0).weight(700).centre(), w - 180.0, cream);
            }
            2 => {
                for i in 0..40 {
                    let k = i as f32 / 40.0;
                    let mix = |x: u8, y: f32| (y + (x as f32 - y) * k) as u8;
                    a.g.block(r(0.0, h * 0.7 * k, w, h * 0.7 / 40.0 + 1.0), 0.0, rgba(mix(r0, 28.0), mix(g0, 30.0), mix(b0, 62.0), 1.0));
                }
                a.g.dot(w / 2.0, h * 0.66, w * 0.27, rgba(255, 226, 150, 1.0));
                a.g.block(r(0.0, h * 0.68, w, h * 0.32), 0.0, black);
                big(a, h * 0.09, cream, 130.0);
                a.g.text(&words.body, 90.0, h * 0.74, font(52.0).centre().lines(3), w - 180.0, cream);
                a.g.text(&words.stamp.to_uppercase(), 90.0, h - 90.0, font(28.0).weight(700).centre(), w - 180.0, rgba(255, 226, 150, 1.0));
            }
            _ => {
                let (cx, cy) = (w / 2.0, h * 0.4);
                for i in 0..24 {
                    let t = i as f32 / 24.0 * std::f32::consts::TAU;
                    a.g.line(
                        cx + t.cos() * 220.0,
                        cy + t.sin() * 220.0,
                        cx + t.cos() * 1800.0,
                        cy + t.sin() * 1800.0,
                        56.0,
                        rgba(236, 229, 212, 0.22),
                    );
                }
                a.g.dot(cx, cy, 250.0, cream);
                a.g.icon("bird", cx - 140.0, cy - 150.0, 280.0, 1.8, ink);
                a.g.block(r(0.0, h * 0.63, w, h * 0.37), 0.0, black);
                big(a, h * 0.66, cream, 120.0);
                a.g.text(&words.body, 90.0, h * 0.86, font(46.0).centre().lines(2), w - 180.0, cream);
                a.g.text(&words.stamp.to_uppercase(), 90.0, h - 70.0, font(26.0).weight(700).centre(), w - 180.0, rgba(236, 229, 212, 0.7));
            }
        }
    }
    fn ask(&self, a: &mut App) {
        let w = self.words.clone();
        let form = match self.kind {
            Kind::Form => Form::new("paper words", "The words", "Use them")
                .icon("file-text")
                .fill("Title", &w.title, 1)
                .fill("Reference number", &w.number, 1)
                .fill("From", &w.from, 1)
                .fill("To", &w.to, 1)
                .fill("What it says", &w.body, 6)
                .fill("Stamp (can be empty)", &w.stamp, 1),
            Kind::Poster => Form::new("poster words", "The words", "Use them")
                .icon("file-text")
                .fill("The big words", &w.title, 1)
                .fill("The line under them", &w.body, 2)
                .fill("Small print at the bottom", &w.stamp, 1),
        };
        let kind = self.kind;
        a.open(form.save(move |a, f| {
            let t = |i: usize| f.text(i).trim().to_string();
            let words = match kind {
                Kind::Form => Words { title: t(0), number: t(1), from: t(2), to: t(3), body: t(4), stamp: t(5) },
                Kind::Poster => {
                    Words { title: t(0), number: String::new(), from: String::new(), to: String::new(), body: t(1), stamp: t(2) }
                }
            };
            a.with_view::<PaperPage, _>(|v, a| {
                v.words = words;
                v.render(a);
            });
            Ok(())
        }));
    }
}
impl View for PaperPage {
    fn name(&self) -> &'static str {
        match self.kind {
            Kind::Form => "forms",
            Kind::Poster => "posters",
        }
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        let style = match self.kind {
            Kind::Form => FORMS[self.style],
            Kind::Poster => POSTERS[self.style],
        };
        format!("{style}, {}: {}", INKS[self.ink].0, self.words.title)
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let (title, list): (&str, &[&str]) = match self.kind {
            Kind::Form => ("Form maker", &FORMS),
            Kind::Poster => ("Propaganda posters", &POSTERS),
        };
        let mut y = a.page_head(
            title,
            "",
            vec![(Some("pencil"), "Words".to_string(), Act::Tell(WORDS)), (Some("save"), "Keep".to_string(), Act::Tell(KEEP))],
        );
        a.ui.fallback = id(("page button", 0));
        let left = (420.0 * u).min((w - edge * 2.0) * 0.45);
        let styles: Vec<String> = list.iter().map(|s| s.to_string()).collect();
        y = super::pages::chips(a, "paper style", edge, y, left, &styles, self.style, STYLE, 3);
        let inks: Vec<String> = INKS.iter().map(|s| s.0.to_string()).collect();
        super::pages::chips(a, "paper ink", edge, y, left, &inks, self.ink, INK, 8);
        if let Some((pic, px)) = &self.made {
            let room = r(edge + left + 24.0 * u, a.m(130.0, 170.0), w - edge * 2.0 - left - 24.0 * u, h - a.m(130.0, 170.0) - 70.0 * u);
            let k = (room.w / px.w as f32).min(room.h / px.h as f32);
            let shown = r(room.x + (room.w - px.w as f32 * k) / 2.0, room.y, px.w as f32 * k, px.h as f32 * k);
            a.g.block(r(shown.x + 8.0 * u, shown.y + 10.0 * u, shown.w, shown.h), 4.0 * u, night(0.45));
            a.g.image(pic, shown, 4.0 * u, 1.0, (0.5, 0.5));
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            WORDS => self.ask(a),
            KEEP => {
                let Some((_, px)) = &self.made else { return };
                let folder = if self.kind == Kind::Form { "Forms" } else { "Posters" };
                let name: String = self.words.title.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).take(60).collect();
                let name = if name.trim().is_empty() { folder.to_string() } else { name.trim().to_string() };
                let px = copy(px);
                let Some(bytes) = png(&px) else { return a.toasts.problem("The picture couldn't be made.") };
                if let Some(p) = paintshop::save_bytes(a, folder, &name, "png", &bytes) {
                    paintshop::kept(a, &p);
                }
            }
            n if n >= INK => {
                self.ink = ((n - INK) as usize).min(INKS.len() - 1);
                a.sound(Sound::Tick);
                self.render(a);
            }
            n if n >= STYLE => {
                self.style = (n - STYLE) as usize;
                a.sound(Sound::Tick);
                self.render(a);
            }
            _ => {}
        }
    }
}
