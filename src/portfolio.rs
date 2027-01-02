//! Portfolio maker: pick your best work, say a few words about each, and get a page and a PDF to show people.
use crate::{app::*, boxes::Form, boxes::Options, gfx::*, pages::Body, pics::*, sounds::Sound, ui::*, vault::last};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};

/// Where the finished portfolio goes, in your notes folder.
const INTO: &str = "Files/Portfolio";

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Piece {
    pub file: String,
    pub title: String,
    pub words: String,
}
#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Folio {
    pub title: String,
    pub name: String,
    pub about: String,
    pub pieces: Vec<Piece>,
}

fn load(data: &Path) -> Folio {
    crate::base::kept_in(&data.join("portfolio.json"))
}
fn save(data: &Path, f: &Folio) -> std::io::Result<()> {
    crate::base::keep_in(&data.join("portfolio.json"), f)
}
use crate::recall::is_picture;

/* ---------- The finished thing ---------- */

/// A piece ready to be laid out: its picture as a JPEG, if it could be read.
struct Laid {
    title: String,
    words: String,
    picture: Option<(Vec<u8>, u32, u32)>,
}
fn picture(file: &str) -> Option<(Vec<u8>, u32, u32)> {
    let mut p = pixels(&Src::File(PathBuf::from(file), 0), 2200)?;
    // What you can see through goes white, as on paper.
    for c in p.px.chunks_exact_mut(4) {
        let see = 255 - c[3];
        for v in &mut c[..3] {
            *v = v.saturating_add(see);
        }
        c[3] = 255;
    }
    let (w, h) = (p.w, p.h);
    Some((jpeg(&p, 0.9)?, w, h))
}

/// The letters a PDF's plain fonts have (Windows' western ones).
fn win_ansi(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| match c {
            '\u{20}'..='\u{7e}' | '\u{a0}'..='\u{ff}' => c as u8,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            '…' => 0x85,
            '€' => 0x80,
            '\t' | '\n' => b' ',
            _ => b'?',
        })
        .collect()
}
/// Breaks text into lines of about this many letters.
fn lines(text: &str, long: usize, most: usize) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for para in text.lines() {
        let mut line = String::new();
        for word in para.split_whitespace() {
            if !line.is_empty() && line.chars().count() + word.chars().count() + 1 > long {
                out.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    if out.len() > most {
        out.truncate(most);
        if let Some(l) = out.last_mut() {
            l.push('…');
        }
    }
    out
}
fn say(out: &mut Vec<u8>, font: u8, size: f32, x: f32, y: f32, grey: f32, text: &str) {
    out.extend(format!("BT /F{font} {size} Tf {grey} {grey} {grey} rg {x:.1} {y:.1} Td (").bytes());
    for b in win_ansi(text) {
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out.extend(b") Tj ET\n");
}
/// An A4 PDF on its side: a cover, then a page for each piece.
fn pdf(folio: &Folio, pieces: &[Laid]) -> Vec<u8> {
    const W: f32 = 842.0;
    const H: f32 = 595.0;
    let mut objects: Vec<Vec<u8>> = vec![vec![]; 4];
    objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    for (i, name) in [(2usize, "Helvetica"), (3, "Helvetica-Bold")] {
        objects[i] = format!("<< /Type /Font /Subtype /Type1 /BaseFont /{name} /Encoding /WinAnsiEncoding >>").into_bytes();
    }
    let stream = |head: &str, body: &[u8]| {
        let mut o = format!("<< {head} /Length {} >>\nstream\n", body.len()).into_bytes();
        o.extend_from_slice(body);
        o.extend_from_slice(b"\nendstream");
        o
    };
    let mut pages: Vec<usize> = vec![];
    let mut page = |objects: &mut Vec<Vec<u8>>, content: Vec<u8>, image: Option<usize>| {
        objects.push(stream("", &content));
        let content_at = objects.len();
        let x = image.map_or(String::new(), |n| format!("/XObject << /Im {n} 0 R >>"));
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> {x} >> /Contents {content_at} 0 R >>"
            )
            .into_bytes(),
        );
        pages.push(objects.len());
    };
    // The cover.
    let mut c = format!("0.055 0.066 0.102 rg 0 0 {W} {H} re f 0.29 0.55 1 rg 70 300 64 5 re f\n").into_bytes();
    say(&mut c, 2, 48.0, 70.0, 330.0, 1.0, &folio.title);
    say(&mut c, 1, 20.0, 70.0, 262.0, 0.85, &folio.name);
    for (i, l) in lines(&folio.about, 92, 8).iter().enumerate() {
        say(&mut c, 1, 13.0, 70.0, 222.0 - i as f32 * 19.0, 0.7, l);
    }
    page(&mut objects, c, None);
    for (n, p) in pieces.iter().enumerate() {
        let mut c = vec![];
        let image = p.picture.as_ref().map(|(data, iw, ih)| {
            objects.push(stream(
                &format!(
                    "/Type /XObject /Subtype /Image /Width {iw} /Height {ih} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode"
                ),
                data,
            ));
            let k = (762.0 / *iw as f32).min(430.0 / *ih as f32);
            let (dw, dh) = (*iw as f32 * k, *ih as f32 * k);
            c.extend(format!("q {dw:.2} 0 0 {dh:.2} {:.2} {:.2} cm /Im Do Q\n", (W - dw) / 2.0, 125.0 + (430.0 - dh) / 2.0).bytes());
            objects.len()
        });
        say(&mut c, 2, 19.0, 40.0, 90.0, 0.08, &p.title);
        for (i, l) in lines(&p.words, 120, 3).iter().enumerate() {
            say(&mut c, 1, 11.5, 40.0, 68.0 - i as f32 * 16.0, 0.3, l);
        }
        say(&mut c, 1, 10.0, W - 56.0, 24.0, 0.55, &(n + 1).to_string());
        page(&mut objects, c, image);
    }
    let kids: Vec<String> = pages.iter().map(|p| format!("{p} 0 R")).collect();
    objects[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).into_bytes();
    let mut out = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut at = vec![];
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let table = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for a in at {
        out.extend(format!("{a:010} 00000 n \n").bytes());
    }
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n", objects.len() + 1).bytes());
    out
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn page(folio: &Folio, pieces: &[Laid]) -> String {
    let mut body = format!(
        "<header><h1>{}</h1><h2>{}</h2><p>{}</p></header>\n",
        esc(&folio.title),
        esc(&folio.name),
        esc(&folio.about).replace('\n', "<br>")
    );
    for (i, p) in pieces.iter().enumerate() {
        let img = if p.picture.is_some() {
            format!("<img src=\"{:02}.jpg\" alt=\"{}\" loading=\"lazy\">", i + 1, esc(&p.title))
        } else {
            String::new()
        };
        body += &format!("<figure>{img}<figcaption><h3>{}</h3><p>{}</p></figcaption></figure>\n", esc(&p.title), esc(&p.words));
    }
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{}</title>\n<style>\nbody{{margin:0;background:#0e111a;color:#eef0f6;font:17px/1.6 'Segoe UI',system-ui,sans-serif}}\nheader,figure{{max-width:1080px;margin:0 auto;padding:0 24px}}\nheader{{padding-top:18vh;padding-bottom:12vh}}\nh1{{font-size:clamp(40px,8vw,88px);line-height:1;margin:0 0 12px}}\nh2{{font-weight:400;color:#8fb4ff;margin:0 0 24px}}\nheader p{{max-width:60ch;color:#b9bfce}}\nfigure{{margin-bottom:14vh}}\nimg{{width:100%;height:auto;border-radius:6px;display:block}}\nh3{{margin:22px 0 4px;font-size:24px}}\nfigcaption p{{margin:0;max-width:70ch;color:#b9bfce}}\n</style></head><body>\n{body}</body></html>\n",
        esc(&folio.title)
    )
}

/// Writes the page and the PDF into a folder. Gives the PDF, and how many pictures weren't there any more.
fn write(folio: &Folio, into: &Path) -> std::io::Result<(PathBuf, usize)> {
    let pieces: Vec<Laid> =
        folio.pieces.iter().map(|p| Laid { title: p.title.clone(), words: p.words.clone(), picture: picture(&p.file) }).collect();
    let mut folio = folio.clone();
    if folio.title.is_empty() {
        folio.title = "Portfolio".into();
    }
    let folio = &folio;
    let web = into.join("Page");
    fs::create_dir_all(&web)?;
    let mut gone = 0;
    for (i, p) in pieces.iter().enumerate() {
        let file = web.join(format!("{:02}.jpg", i + 1));
        if let Some((data, ..)) = &p.picture {
            fs::write(file, data)?;
        } else {
            gone += 1;
            let _ = fs::remove_file(file);
        }
    }
    // Pictures of pieces you took out since would still be in the folder you share.
    for i in pieces.len() + 1..1000 {
        if fs::remove_file(web.join(format!("{i:02}.jpg"))).is_err() {
            break;
        }
    }
    fs::write(web.join("index.html"), page(folio, &pieces))?;
    let out = into.join("Portfolio.pdf");
    let part = into.join("Portfolio.part");
    fs::write(&part, pdf(folio, &pieces))?;
    fs::rename(part, &out)?;
    Ok((out, gone))
}

/* ---------- The page in the app ---------- */

#[derive(Default)]
pub struct FolioPage {
    body: Body,
    folio: Option<Folio>,
    making: bool,
}
fn piece_key(p: &Piece) -> u64 {
    id(("portfolio piece", &p.file))
}

impl App {
    pub fn open_portfolio(&mut self) {
        self.s.add("portfolio");
        self.open(FolioPage::default());
    }
    /// Changes the portfolio and keeps it.
    fn change_folio(&mut self, work: impl FnOnce(&mut Folio)) {
        let mut f = load(&self.data);
        work(&mut f);
        if let Err(e) = save(&self.data, &f) {
            return self.toasts.problem(format!("The portfolio couldn't be saved: {e}"));
        }
        self.with_view::<FolioPage, _>(|p, _| p.folio = Some(f));
    }
    fn edit_piece(&mut self, file: String) {
        let Some(p) = load(&self.data).pieces.into_iter().find(|p| p.file == file) else { return };
        let f = Form::new("portfolio piece", "About this piece", "Save")
            .icon("images")
            .fill("Its title", &p.title, 1)
            .fill("A few words: what it is, what you made it with, why", &p.words, 3)
            .save(move |a, f| {
                let (title, words) = (f.text(0).trim().to_string(), f.text(1).trim().to_string());
                a.change_folio(|x| {
                    if let Some(p) = x.pieces.iter_mut().find(|p| p.file == file) {
                        (p.title, p.words) = (title, words);
                    }
                });
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(f);
    }
    fn edit_cover(&mut self) {
        let f = load(&self.data);
        let form = Form::new("portfolio cover", "The cover", "Save")
            .icon("pencil")
            .fill("The title, e.g. Selected work", &f.title, 1)
            .fill("Your name", &f.name, 1)
            .fill("A line or two about you", &f.about, 3)
            .save(|a, f| {
                let v: Vec<String> = (0..3).map(|i| f.text(i).trim().to_string()).collect();
                a.change_folio(|x| (x.title, x.name, x.about) = (v[0].clone(), v[1].clone(), v[2].clone()));
                a.sound(Sound::Saved);
                Ok(())
            });
        self.open(form);
    }
    fn add_pieces(&mut self, files: &[String]) {
        let mut n = 0;
        self.change_folio(|f| {
            for file in files.iter().filter(|p| is_picture(p)) {
                if !f.pieces.iter().any(|p| &p.file == file) {
                    let name = last(&file.replace('\\', "/")).to_string();
                    let title = name.rsplit_once('.').map_or(name.clone(), |x| x.0.to_string());
                    f.pieces.push(Piece { file: file.clone(), title, words: String::new() });
                    n += 1;
                }
            }
        });
        if n == 0 {
            self.sound(Sound::End);
            return self.toasts.with("images", "No new pictures in that.", Act::None);
        }
        self.sound(Sound::Saved);
        self.toasts.with("images", format!("{} added. Open one to say what it is.", crate::base::amount(n, "piece")), Act::None);
    }
    fn make_portfolio(&mut self) {
        let folio = load(&self.data);
        if folio.pieces.is_empty() {
            self.sound(Sound::End);
            return self.toasts.with("images", "Add a picture of your work first.", Act::None);
        }
        let mut busy = false;
        self.with_view::<FolioPage, _>(|p, _| busy = std::mem::replace(&mut p.making, true));
        if busy {
            return;
        }
        let into = self.v.full(INTO);
        let (send, get) = mpsc::channel();
        let making = std::thread::spawn(move || {
            let _ = send.send(write(&folio, &into).map_err(|e| e.to_string()));
        });
        // (A test waits for it, so what it made is there at once.)
        if !self.os.real {
            let _ = making.join();
        }
        self.busy_with.push(Box::new(move |a| {
            let done = match get.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(d) => d,
                Err(_) => Err("something went wrong on the way".into()),
            };
            a.with_view::<FolioPage, _>(|p, _| p.making = false);
            match done {
                Ok((file, gone)) => {
                    a.v.refresh();
                    a.s.add("made portfolio");
                    a.sound(Sound::Saved);
                    let file = file.to_string_lossy().into_owned();
                    a.toasts.with("file-text", "Your portfolio is ready. Press here to open it.", act(move |a| a.open_outside(&file)));
                    if gone > 0 {
                        let are = if gone == 1 { "isn't" } else { "aren't" };
                        a.toasts.problem(format!(
                            "{} {are} there any more, so only the words are in it.",
                            crate::base::amount(gone, "picture")
                        ));
                    }
                }
                Err(e) => a.toasts.problem(format!("The portfolio couldn't be made: {e}")),
            }
            false
        }));
    }
}

impl FolioPage {
    fn on(&self, a: &App) -> Option<usize> {
        self.folio.as_ref()?.pieces.iter().position(|p| piece_key(p) == a.ui.focus)
    }
    fn options(&self, a: &mut App, i: usize) {
        let Some(p) = self.folio.as_ref().and_then(|f| f.pieces.get(i)).cloned() else { return };
        let mut o = Options::new(&p.title, a.options_place(true));
        let x = p.file.clone();
        o.add("pencil", "What it is…", move |a| a.edit_piece(x.clone()));
        for (icon, name, by) in [("chevron-left", "Move it earlier", -1i32), ("chevron-right", "Move it later", 1)] {
            let x = p.file.clone();
            o.add(icon, name, move |a| {
                a.change_folio(|f| {
                    if let Some(i) = f.pieces.iter().position(|p| p.file == x) {
                        let j = (i as i32 + by).clamp(0, f.pieces.len() as i32 - 1) as usize;
                        f.pieces.swap(i, j);
                    }
                })
            });
        }
        let x = p.file.clone();
        o.add("trash-2", "Take it out", move |a| {
            a.change_folio(|f| f.pieces.retain(|p| p.file != x));
            a.sound(Sound::Untick);
        });
        a.open(o);
    }
}

impl View for FolioPage {
    fn name(&self) -> &'static str {
        "portfolio"
    }
    fn state(&self) -> String {
        let f = self.folio.clone().unwrap_or_default();
        format!("{} pieces: {}", f.pieces.len(), f.pieces.iter().map(|p| p.title.as_str()).collect::<Vec<_>>().join(", "))
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        a.add_pieces(paths);
        // (Read again: it was just changed.)
        self.folio = None;
        true
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![];
        if self.on(a).is_some() {
            l.extend([(Cap::Open, "What it is"), (Cap::Options, "More")]);
        }
        l.push((Cap::Back, "Back"));
        l
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let folio = self.folio.get_or_insert_with(|| load(&a.data)).clone();
        let list = &folio.pieces;
        a.ui.fallback = list.first().map_or(id(("page button", 0)), piece_key);
        let y = a.page_head(
            "Portfolio",
            &if list.is_empty() { String::new() } else { crate::base::amount(list.len(), "piece") },
            vec![
                (
                    Some("image-plus"),
                    "Add work".into(),
                    act(|a| {
                        let files = a.os.choose(
                            "Choose pictures of your best work",
                            false,
                            &[("Pictures", "*.png;*.jpg;*.jpeg;*.webp;*.bmp;*.gif;*.tif;*.tiff;*.avif")],
                            true,
                            None,
                        );
                        if !files.is_empty() {
                            a.add_pieces(&files);
                        }
                    }),
                ),
                (Some("pencil"), "Cover".into(), act(|a| a.edit_cover())),
                (Some("file-text"), if self.making { "Making it…".into() } else { "Make it".into() }, act(|a| a.make_portfolio())),
            ],
        );
        let gap = 18.0 * u;
        let wide = w - edge * 2.0;
        let across = ((wide + gap) / (a.m(240.0, 340.0) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (across - 1) as f32) / across as f32;
        let ch = cw * 0.7;
        let text = a.m(46.0, 64.0);
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, list.len().div_ceil(across) as f32 * (ch + text + gap) + 90.0 * u - (h - y));
        self.body.begin(a, y);
        if list.is_empty() {
            a.g.text(
                "Press Add work, or drop pictures here. Then Make it gives you a page and a PDF to show people.",
                edge,
                y + 8.0 * u,
                font(a.m(15.0, 20.0)),
                wide,
                QUIET,
            );
        }
        for (i, p) in list.iter().enumerate() {
            let top = (i / across) as f32 * (ch + text + gap);
            let b = r(edge + (i % across) as f32 * (cw + gap), y + top - at, cw, ch);
            let key = piece_key(p);
            self.body.at(key, top, top + ch + text);
            a.ui.put(&a.g, key, b, Act::Tell(i as u32));
            if b.bottom() + text < 0.0 || b.y > h {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, a.ui.lit(key) as u8 as f32, 0.14);
            a.card_glass(b, hot, 14.0 * u);
            a.art(&a.pics.file(&p.file), Size::Card, b.grow(-3.0 * u), 12.0 * u, (0.5, 0.5));
            a.ring(key, b, 14.0 * u);
            a.g.text(&p.title, b.x + 2.0 * u, b.bottom() + 8.0 * u, font(a.m(13.0, 18.0)).weight(600).lines(1), cw, white(0.96));
            let words = if p.words.is_empty() { "Nothing said about it yet" } else { &p.words };
            a.g.text(words, b.x + 2.0 * u, b.bottom() + a.m(27.0, 40.0), font(a.m(11.5, 16.0)).lines(1), cw, QUIET);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if let Some(file) = self.folio.as_ref().and_then(|f| f.pieces.get(n as usize)).map(|p| p.file.clone()) {
            a.edit_piece(file);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.plain()
            && p.key == Key::Char('o')
            && let Some(i) = self.on(a)
        {
            self.options(a, i);
            return true;
        }
        crate::pages::page_key(a, &mut self.body, p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pdf_that_hangs_together() {
        let folio = Folio { title: "Work (2026)".into(), name: "A — B".into(), about: "one two ".repeat(80), pieces: vec![] };
        let pieces = [Laid { title: "Chair".into(), words: "oak".into(), picture: Some((vec![0xff, 0xd8, 0xff, 0xd9], 4, 3)) }];
        let out = pdf(&folio, &pieces);
        let text = String::from_utf8_lossy(&out);
        assert!(text.starts_with("%PDF-1.4") && text.ends_with("%%EOF\n"));
        assert!(text.contains("/Count 2") && text.contains("Work \\(2026\\)") && text.contains("/Filter /DCTDecode"));
        // Every entry of the table points at its object.
        let table = &out[out.windows(5).rposition(|w| w == b"\nxref").unwrap() + 1..];
        for (i, line) in String::from_utf8_lossy(table).lines().skip(3).take_while(|l| l.ends_with("n ")).enumerate() {
            let at: usize = line[..10].parse().unwrap();
            assert!(out[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
        }
        assert_eq!(win_ansi("a’b—é€ω"), [b'a', 0x92, b'b', 0x97, 0xe9, 0x80, b'?']);
        assert_eq!(lines("aa bb cc", 5, 4), ["aa bb", "cc"]);
        assert!(page(&folio, &pieces).contains("<img src=\"01.jpg\""));
    }
}
