//! Print check: whether a picture is sharp enough for a paper size, has bleed, and has colours that ink can't make.
use crate::{
    app::*,
    gfx::*,
    pages::Body,
    pages::Choice,
    pics::{Px, Src, at_once},
    ui::*,
};
use std::{path::PathBuf, rc::Rc};

/// Paper sizes in millimetres, standing up.
const PAPERS: [(&str, f32, f32); 9] = [
    ("A6", 105.0, 148.0),
    ("A5", 148.0, 210.0),
    ("A4", 210.0, 297.0),
    ("A3", 297.0, 420.0),
    ("A2", 420.0, 594.0),
    ("A1", 594.0, 841.0),
    ("Poster 50 × 70", 500.0, 700.0),
    ("Square 30", 300.0, 300.0),
    ("Business card", 55.0, 85.0),
];
/// What a print shop usually asks for on every side.
const BLEED: f32 = 3.0;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Level {
    Good,
    Watch,
    Bad,
}
#[derive(Clone, Debug, Default)]
pub struct Art {
    pub w: u32,
    pub h: u32,
    pub cmyk: bool,
    /// How much of it is see-through, 0 to 1.
    pub see_through: f32,
    /// How much of it is brighter than inks can print, 0 to 1.
    pub too_bright: f32,
}
pub struct Finding {
    pub level: Level,
    pub title: String,
    pub words: String,
}

/// The paper turned the way the picture lies.
fn turned(art: &Art, paper: usize) -> (f32, f32) {
    let (_, w, h) = PAPERS[paper.min(PAPERS.len() - 1)];
    if art.w > art.h { (h, w) } else { (w, h) }
}
fn pixels_at(mm: f32, dpi: f32) -> u32 {
    (mm / 25.4 * dpi).round() as u32
}

pub fn check(art: &Art, paper: usize) -> Vec<Finding> {
    let mut out = vec![];
    let mut add = |level, title: String, words: String| out.push(Finding { level, title, words });
    let (w, h) = turned(art, paper);
    let name = PAPERS[paper.min(PAPERS.len() - 1)].0;
    let shape = art.w as f32 / art.h.max(1) as f32;
    let near = |a: f32, b: f32| (a / b - 1.0).abs() < 0.006;
    let with_bleed = near(shape, (w + 2.0 * BLEED) / (h + 2.0 * BLEED)) && !near(shape, w / h);
    let (tw, th) = if with_bleed { (w + 2.0 * BLEED, h + 2.0 * BLEED) } else { (w, h) };
    // Filling the paper, the shorter way decides how far the dots are apart.
    let dpi = (art.w as f32 / (tw / 25.4)).min(art.h as f32 / (th / 25.4));
    let (level, how) = if dpi >= 295.0 {
        (Level::Good, "Sharp, even held in the hand.")
    } else if dpi >= 195.0 {
        (Level::Watch, "Fine for a poster seen from a step away, a little soft up close.")
    } else if dpi >= 115.0 {
        (Level::Watch, "Only for something big seen from across a room.")
    } else {
        (Level::Bad, "It will look blurry or blocky.")
    };
    add(level, format!("{:.0} dots an inch at {name}", dpi), how.to_string());
    if level != Level::Good {
        add(
            Level::Watch,
            format!("Sharp up to {:.0} × {:.0} cm", art.w as f32 / 300.0 * 2.54, art.h as f32 / 300.0 * 2.54),
            format!("For {name} at full sharpness it needs {} × {} pixels.", pixels_at(w, 300.0), pixels_at(h, 300.0)),
        );
    }
    if with_bleed {
        add(Level::Good, "Bleed is there".into(), format!("It's {BLEED:.0} mm larger than {name} on every side, to be cut off."));
    } else {
        add(
            Level::Watch,
            "No bleed".into(),
            format!(
                "If anything touches the edge, make it {} × {} pixels ({BLEED:.0} mm more on each side), or a white sliver can show.",
                pixels_at(w + 2.0 * BLEED, 300.0),
                pixels_at(h + 2.0 * BLEED, 300.0)
            ),
        );
        if !near(shape, w / h) {
            let (cut_w, cut_h) = if shape > w / h { (h * shape - w, 0.0) } else { (0.0, w / shape - h) };
            let which = if cut_w > 0.0 {
                format!("{:.0} mm off each side", cut_w / 2.0)
            } else {
                format!("{:.0} mm off top and bottom", cut_h / 2.0)
            };
            add(
                Level::Watch,
                "Its shape isn't the paper's".into(),
                format!("Filling {name} cuts {which}. Fitting all of it leaves white edges."),
            );
        }
    }
    if art.cmyk {
        add(Level::Good, "Colours are CMYK".into(), "Made for ink already.".into());
    } else if art.too_bright > 0.02 {
        add(
            Level::Watch,
            format!("{:.0}% is brighter than ink", art.too_bright * 100.0),
            "Vivid greens, blues and pinks like these print duller. Look at it with View > Proof Colours in Photoshop.".into(),
        );
    } else {
        add(
            Level::Good,
            "Colours will hold".into(),
            "It's in RGB, which most print shops take. Its colours are within what ink can do.".into(),
        );
    }
    if art.see_through > 0.001 {
        add(Level::Watch, "It has see-through areas".into(), "They print as the paper, usually white.".into());
    }
    add(Level::Good, "Keep words 5 mm in".into(), "Anything closer to the edge can be cut into.".into());
    out
}

/// Whether the file's own header says it's in print colours (only JPEG and TIFF can).
fn is_cmyk(b: &[u8]) -> bool {
    if b.starts_with(&[0xff, 0xd8]) {
        let mut i = 2;
        while i + 9 < b.len() && b[i] == 0xff {
            let kind = b[i + 1];
            if (0xc0..=0xcf).contains(&kind) && ![0xc4, 0xc8, 0xcc].contains(&kind) {
                return b[i + 9] == 4;
            }
            if kind == 0xff || (0xd0..=0xd9).contains(&kind) || kind == 0x01 {
                i += if kind == 0xff { 1 } else { 2 };
                continue;
            }
            i += 2 + usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        }
        return false;
    }
    let little = b.starts_with(b"II*\0");
    if !little && !b.starts_with(b"MM\0*") {
        return false;
    }
    let two =
        |at: usize| b.get(at..at + 2).map(|s| if little { u16::from_le_bytes([s[0], s[1]]) } else { u16::from_be_bytes([s[0], s[1]]) });
    let four = |at: usize| {
        b.get(at..at + 4).map(|s| {
            let s = [s[0], s[1], s[2], s[3]];
            if little { u32::from_le_bytes(s) } else { u32::from_be_bytes(s) }
        })
    };
    let Some(start) = four(4).map(|n| n as usize) else { return false };
    (0..two(start).unwrap_or(0) as usize).any(|i| {
        let entry = start + 2 + i * 12;
        // What the numbers of a pixel mean: 5 is ink.
        two(entry) == Some(262) && two(entry + 8) == Some(5)
    })
}

/// The colours that screens can show and ink can't: very strong and bright greens, blues and pinks.
fn too_bright(r: u8, g: u8, b: u8) -> bool {
    let (h, s, v) = crate::wheel::hsv([r, g, b]);
    s > 0.82 && v > 0.82 && ((75.0..170.0).contains(&h) || (190.0..290.0).contains(&h) || (295.0..340.0).contains(&h))
}

#[derive(Default)]
pub struct PrintPage {
    body: Body,
    file: Option<String>,
    art: Option<Art>,
    pic: Option<Rc<Pic>>,
    paper: usize,
}

impl App {
    pub fn open_printcheck(&mut self, file: Option<String>) {
        self.s.add("printcheck");
        let mut page = PrintPage { paper: 2, ..Default::default() };
        if let Some(f) = file {
            page.load(self, &f);
        }
        self.open(page);
    }
}

impl PrintPage {
    fn load(&mut self, a: &mut App, path: &str) {
        let path = path.to_string();
        if a.testing {
            let seen = look_at(&path);
            return self.got(a, path, seen);
        }
        // A scan for a poster takes a while to read, so the screen doesn't wait for it.
        a.in_background(move || {
            let seen = look_at(&path);
            Box::new(move |a: &mut App| {
                a.with_view::<PrintPage, _>(|p, a| p.got(a, path, seen));
            })
        });
    }
    fn got(&mut self, a: &mut App, path: String, seen: Option<(Art, Px)>) {
        let Some((art, px)) = seen else {
            return a.toasts.problem("That file can't be read as a picture. PNG, JPEG, TIFF, WebP and BMP work.");
        };
        self.art = Some(art);
        self.pic = at_once(&a.g, &px);
        self.file = Some(path);
    }
}
/// Everything that can be known about a file before it's printed, and a small picture of it.
fn look_at(path: &str) -> Option<(Art, Px)> {
    let file = PathBuf::from(path);
    let (w, h) = crate::pics::measure(&file)?;
    let px = crate::pics::pixels(&Src::File(file.clone(), 0), 700)?;
    let head = std::fs::File::open(&file).ok().map(|f| {
        let mut b = vec![];
        let _ = std::io::Read::read_to_end(&mut std::io::Read::take(f, 1 << 20), &mut b);
        b
    });
    let (mut clear, mut bright, mut all) = (0usize, 0usize, 0usize);
    for p in px.px.chunks_exact(4) {
        all += 1;
        if p[3] < 250 {
            clear += 1;
        }
        if p[3] > 8 {
            let un = |v: u8| (u32::from(v) * 255 / u32::from(p[3])).min(255) as u8;
            bright += usize::from(too_bright(un(p[2]), un(p[1]), un(p[0])));
        }
    }
    let all = all.max(1) as f32;
    let art = Art { w, h, cmyk: head.is_some_and(|b| is_cmyk(&b)), see_through: clear as f32 / all, too_bright: bright as f32 / all };
    Some((art, px))
}

impl View for PrintPage {
    fn name(&self) -> &'static str {
        "printcheck"
    }
    fn state(&self) -> String {
        match &self.art {
            Some(art) => {
                let l = check(art, self.paper);
                format!(
                    "{} {}x{}: {}",
                    PAPERS[self.paper].0,
                    art.w,
                    art.h,
                    l.iter().map(|f| f.title.as_str()).collect::<Vec<_>>().join("; ")
                )
            }
            None => "no picture".into(),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.load(a, p);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let choose = act(|a| {
            let files = a.os.choose(
                "Choose the artwork to check",
                false,
                &[("Pictures", "*.png;*.jpg;*.jpeg;*.tif;*.tiff;*.webp;*.bmp")],
                false,
                None,
            );
            if let Some(f) = files.into_iter().next() {
                a.with_view::<PrintPage, _>(|p, a| p.load(a, &f));
            }
        });
        let name = self.file.as_deref().map(|f| crate::vault::stem(&f.replace('\\', "/")).to_string()).unwrap_or_default();
        let count = self.art.as_ref().map(|r| format!("{name}   {} × {} pixels", r.w, r.h)).unwrap_or_default();
        let y = a.page_head("Print check", &count, vec![(Some("image-plus"), "Choose a file".into(), choose)]);
        a.ui.fallback = id(("page button", 0));
        let Some(art) = self.art.clone() else {
            a.g.text(
                "Choose your artwork, or drop it here. It says whether it's sharp enough to print, has bleed, and has colours ink can print.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)).lines(3),
                (w - edge * 2.0).min(900.0 * u),
                QUIET,
            );
            a.draw_hints(&self.hints(a));
            return;
        };
        a.ui.row = 3;
        let chips: Vec<Choice> =
            PAPERS.iter().enumerate().map(|(i, p)| (None, p.0.to_string(), i == self.paper, Act::Tell(i as u32))).collect();
        let top = y + a.choices("print paper", edge, y, w - edge * 2.0, &chips) + 18.0 * u;
        let bottom = h - 80.0 * u;
        // The picture with where it would be cut, and how far in words should stay.
        let left = (w - edge * 2.0) * 0.45;
        let frame = r(edge, top, left, (bottom - top).max(120.0 * u));
        if let Some(p) = &self.pic {
            let shown = a.g.whole(p, frame, 1.0, (0.5, 0.0));
            let (pw, ph) = turned(&art, self.paper);
            let shape = art.w as f32 / art.h.max(1) as f32;
            let bleeds = (shape / ((pw + 6.0) / (ph + 6.0)) - 1.0).abs() < 0.006 && (shape / (pw / ph) - 1.0).abs() >= 0.006;
            // Where the paper ends on the picture when it fills it.
            let paper = if bleeds {
                shown.grow(-(BLEED / (pw + 6.0) * shown.w))
            } else {
                let k = (shown.w / pw).min(shown.h / ph);
                r(shown.cx() - pw * k / 2.0, shown.cy() - ph * k / 2.0, pw * k, ph * k)
            };
            a.g.frame(paper, 0.0, 2.0 * a.px(), rgba(255, 90, 90, 0.95));
            a.g.frame(paper.grow(-(5.0 / pw * paper.w)), 0.0, 1.0 * a.px(), white(0.75));
        }
        // What was found.
        let x = frame.right() + 28.0 * u;
        let wide = w - edge - x;
        let found = check(&art, self.paper);
        self.body.follow(a, bottom - top);
        let t = font(a.m(12.5, 16.0)).lines(4).height(1.35);
        let words: Vec<_> = found.iter().map(|f| a.g.words(&f.words, t, wide - 58.0 * u)).collect();
        let tall: Vec<f32> = words.iter().map(|w| w.h + a.m(40.0, 52.0)).collect();
        let at = self.body.scroll.step(&mut a.ui, tall.iter().map(|h| h + 10.0 * u).sum::<f32>() - (bottom - top));
        self.body.begin(a, top);
        let mut cy = top - at;
        for (i, f) in found.iter().enumerate() {
            let b = r(x, cy, wide, tall[i]);
            a.g.block(b, 14.0 * u, white(0.07));
            let (icon, c) = match f.level {
                Level::Good => ("check", rgba(120, 220, 150, 1.0)),
                Level::Watch => ("info", rgba(255, 200, 110, 1.0)),
                Level::Bad => ("x", rgba(255, 120, 110, 1.0)),
            };
            a.g.icon(icon, b.x + 16.0 * u, b.y + 14.0 * u, 22.0 * u, 2.4, c);
            a.g.text(&f.title, b.x + 50.0 * u, b.y + 11.0 * u, font(a.m(14.0, 18.0)).weight(700).lines(1), wide - 60.0 * u, white(1.0));
            a.g.say(&words[i], b.x + 50.0 * u, b.y + a.m(31.0, 40.0), QUIET);
            cy += tall[i] + 10.0 * u;
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, _a: &mut App, n: u32) {
        self.paper = (n as usize).min(PAPERS.len() - 1);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        crate::pages::page_key(a, &mut self.body, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn art(w: u32, h: u32) -> Art {
        Art { w, h, ..Default::default() }
    }
    fn titles(a: &Art, paper: usize) -> Vec<String> {
        check(a, paper).into_iter().map(|f| f.title).collect()
    }
    #[test]
    fn what_print_shops_care_about() {
        // A4 at 300 dots an inch, with 3 mm of bleed on each side.
        let good = art(2551, 3579);
        let t = titles(&good, 2);
        assert!(t[0].starts_with("300 dots") || t[0].starts_with("299 dots"), "{t:?}");
        assert!(t.iter().any(|t| t == "Bleed is there"));
        // A small square on A4 stands up: soft, without bleed, and the wrong shape.
        let t = titles(&art(1000, 1000), 2);
        assert!(t[0].starts_with("86 dots"), "{t:?}");
        assert!(t.iter().any(|t| t == "No bleed") && t.iter().any(|t| t.starts_with("Its shape")));
        // Lying down, the paper is turned with it.
        assert!(titles(&art(3508, 2480), 2)[0].starts_with("300 dots"));
    }
    #[test]
    fn print_colours_are_told_apart() {
        // A tiny JPEG header with four parts to a pixel.
        let j = [0xff, 0xd8, 0xff, 0xc0, 0x00, 0x14, 8, 0, 1, 0, 1, 4, 0, 0, 0, 0, 0, 0];
        assert!(is_cmyk(&j));
        let mut three = j;
        three[11] = 3;
        assert!(!is_cmyk(&three));
        assert!(too_bright(0, 255, 40) && !too_bright(200, 120, 90));
    }
}
