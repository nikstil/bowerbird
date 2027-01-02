//! Every font on this computer, shown with your own words.
use crate::typing::{Done, Writes};
use crate::{app::*, base::*, boxes::Options, field::*, gfx::*, pages::*, pics::Src, sounds::Sound, ui::*};
use std::{path::Path, rc::Rc, sync::mpsc};
use windows::{
    Win32::Graphics::DirectWrite::*,
    core::{BOOL, Interface, w},
};

pub const SAMPLE: &str = "Sphinx of black quartz";
const LONG: &str = "How quickly daft jumping zebras vex. Pack my box with five dozen liquor jugs, then read this once more in a smaller size to see how it holds up. Numbers such as 1984 and 2027, a price of €24.50 and a time like 17:35 matter too.";
const SIZES: [f32; 8] = [56.0, 44.0, 34.0, 27.0, 21.0, 17.0, 14.0, 12.0];
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ\nabcdefghijklmnopqrstuvwxyz\n0123456789 .,:;!? “” ‘’ &@#%€$ +−×÷= ()[]{} éèçñöüß";
const CHIPS: [(&str, Option<Kind>); 9] = [
    ("All", None),
    ("Favourites", None),
    ("Added by you", None),
    ("Serif", Some(Kind::Serif)),
    ("Sans serif", Some(Kind::Sans)),
    ("Monospace", Some(Kind::Mono)),
    ("Handwriting", Some(Kind::Hand)),
    ("Display", Some(Kind::Display)),
    ("Symbols", Some(Kind::Symbols)),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Serif,
    Sans,
    Mono,
    Hand,
    Display,
    Symbols,
    Other,
}
impl Kind {
    pub fn said(self) -> &'static str {
        CHIPS.iter().find(|c| c.1 == Some(self)).map_or("Other", |c| c.0)
    }
}
pub struct Face {
    pub name: String,
    pub weight: u16,
    pub italic: bool,
    pub wide: u8,
}
pub struct Family {
    pub name: String,
    pub kind: Kind,
    /// It didn't come with Windows: it's in your own folder of fonts.
    pub own: bool,
    pub faces: Vec<Face>,
    pub file: String,
    pub by: String,
    has: Box<[(u32, u32)]>,
}
impl Family {
    pub fn has(&self, c: char) -> bool {
        let c = c as u32;
        let i = self.has.partition_point(|r| r.1 < c);
        self.has.get(i).is_some_and(|r| r.0 <= c)
    }
    fn writes(&self, t: &str) -> bool {
        t.chars().all(|c| c.is_whitespace() || self.has(c))
    }
    /// The first signs of a font that has no letters.
    fn signs(&self, n: usize) -> String {
        let from = |least: u32| -> Vec<char> {
            self.has
                .iter()
                .flat_map(|r| r.0.max(least)..=r.1)
                .filter(|c| !(0x7f..=0xa0).contains(c) && !(0xfe00..=0xfe0f).contains(c))
                .filter_map(char::from_u32)
                .filter(|c| !c.is_whitespace() && !c.is_control())
                .take(n)
                .collect()
        };
        if self.has('😀') {
            return from(0x1f300).into_iter().collect();
        }
        let l = from(0x2190);
        if l.len() >= n.min(12) { l } else { from(0x21) }.into_iter().collect()
    }
    /// The style that's nearest to a plain one.
    fn plain(&self) -> usize {
        (0..self.faces.len())
            .min_by_key(|i| {
                let f = &self.faces[*i];
                (f.wide.abs_diff(5) as u32) * 1000 + (f.weight.abs_diff(400) as u32) + f.italic as u32 * 500
            })
            .unwrap_or(0)
    }
    fn also(&self) -> String {
        let l: Vec<&str> = [
            ('ω', "Greek"),
            ('ж', "Cyrillic"),
            ('ש', "Hebrew"),
            ('ع', "Arabic"),
            ('あ', "Japanese"),
            ('한', "Korean"),
            ('你', "Chinese"),
            ('ไ', "Thai"),
        ]
        .iter()
        .filter(|c| self.has(c.0))
        .map(|c| c.1)
        .collect();
        l.join(", ")
    }
}

/* ---------- Reading them ---------- */

fn said(s: &IDWriteLocalizedStrings) -> Option<String> {
    unsafe {
        let (mut i, mut there) = (0, BOOL(0));
        let _ = s.FindLocaleName(w!("en-us"), &mut i, &mut there);
        if !there.as_bool() {
            i = 0;
        }
        let n = s.GetStringLength(i).ok()? as usize;
        let mut b = vec![0u16; n + 1];
        s.GetString(i, &mut b).ok()?;
        let t = String::from_utf16_lossy(&b[..n]).trim().to_string();
        (!t.is_empty()).then_some(t)
    }
}
fn path_of(f: &IDWriteFontFace) -> Option<String> {
    unsafe {
        let mut n = 0;
        f.GetFiles(&mut n, None).ok()?;
        let mut l: Vec<Option<IDWriteFontFile>> = vec![None; n.max(1) as usize];
        f.GetFiles(&mut n, Some(l.as_mut_ptr())).ok()?;
        let file = l.into_iter().next()??;
        let (mut key, mut size) = (std::ptr::null_mut(), 0);
        file.GetReferenceKey(&mut key, &mut size).ok()?;
        let from: IDWriteLocalFontFileLoader = file.GetLoader().ok()?.cast().ok()?;
        let n = from.GetFilePathLengthFromKey(key, size).ok()? as usize;
        let mut b = vec![0u16; n + 1];
        from.GetFilePathFromKey(key, size, &mut b).ok()?;
        Some(String::from_utf16_lossy(&b[..n]))
    }
}
/// What the font's maker says it is: the class in its OS/2 table.
fn class_of(f: &IDWriteFontFace) -> u8 {
    unsafe {
        let (mut data, mut size, mut held, mut there) = (std::ptr::null_mut(), 0u32, std::ptr::null_mut(), BOOL(0));
        if f.TryGetFontTable(u32::from_le_bytes(*b"OS/2"), &mut data, &mut size, &mut held, &mut there).is_err() || !there.as_bool() {
            return 0;
        }
        let c = if size > 31 { *(data as *const u8).add(30) } else { 0 };
        f.ReleaseFontTable(held);
        c
    }
}
fn kind_of(name: &str, p: [u8; 10], class: u8, mono: bool, latin: bool, symbol: bool) -> Kind {
    let n = name.to_lowercase();
    let is = |l: &[&str]| l.iter().any(|w| n.contains(w));
    if symbol || is(&["emoji", "icons", "dings", "marlett", "symbol"]) {
        return Kind::Symbols;
    }
    if !latin {
        return if p[0] == 5 { Kind::Symbols } else { Kind::Other };
    }
    if mono || p[0] == 2 && p[3] == 9 || is(&[" mono", "monospace", "console", "typewriter"]) {
        return Kind::Mono;
    }
    if p[0] == 3 || class == 10 || is(&["script", "handwriting", " hand", "brush", "marker"]) {
        return Kind::Hand;
    }
    if p[0] == 4 || class == 9 {
        return Kind::Display;
    }
    if p[0] == 2 {
        match p[1] {
            2..=10 => return Kind::Serif,
            11..=15 => return Kind::Sans,
            _ => {}
        }
    }
    match class {
        1..=5 | 7 => return Kind::Serif,
        8 => return Kind::Sans,
        _ => {}
    }
    if is(&[
        "sans",
        "grotesk",
        "grotesque",
        "gothic",
        "poppins",
        "inter",
        "montserrat",
        "roboto",
        "lato",
        "oswald",
        "raleway",
        "nunito",
        "ubuntu",
        "manrope",
        "outfit",
        "futura",
        "helvetica",
        "univers",
        "avenir",
        "gotham",
        "bebas",
        "archivo",
        "barlow",
        "rubik",
        "karla",
        "figtree",
        "satoshi",
        "anton",
    ]) {
        return Kind::Sans;
    }
    if is(&[
        "serif",
        "slab",
        "roman",
        "times",
        "garamond",
        "caslon",
        "bodoni",
        "baskerville",
        "playfair",
        "merriweather",
        "lora",
        "didot",
        "crimson",
        "spectral",
    ]) {
        return Kind::Serif;
    }
    Kind::Other
}
fn one(set: &IDWriteFontCollection, i: u32, home: &str) -> Option<Family> {
    unsafe {
        let f = set.GetFontFamily(i).ok()?;
        let name = said(&f.GetFamilyNames().ok()?)?;
        if name.starts_with(['@', '.']) {
            return None;
        }
        let mut faces: Vec<Face> = vec![];
        for j in 0..f.GetFontCount() {
            let Ok(x) = f.GetFont(j) else { continue };
            if x.GetSimulations() != DWRITE_FONT_SIMULATIONS_NONE {
                continue;
            }
            let new = Face {
                name: x.GetFaceNames().ok().and_then(|n| said(&n)).unwrap_or_else(|| "Regular".into()),
                weight: x.GetWeight().0 as u16,
                italic: x.GetStyle() != DWRITE_FONT_STYLE_NORMAL,
                wide: x.GetStretch().0 as u8,
            };
            if !faces.iter().any(|o| (o.weight, o.italic, o.wide) == (new.weight, new.italic, new.wide)) {
                faces.push(new);
            }
        }
        faces.sort_by_key(|f| (f.wide.abs_diff(5), f.wide, f.italic, f.weight));
        let main: IDWriteFont1 =
            f.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).ok()?.cast().ok()?;
        let mut n = 0;
        let _ = main.GetUnicodeRanges(None, &mut n);
        let mut l = vec![DWRITE_UNICODE_RANGE::default(); n as usize];
        if n > 0 {
            main.GetUnicodeRanges(Some(&mut l), &mut n).ok()?;
        }
        let mut has: Vec<(u32, u32)> = l.iter().take(n as usize).map(|r| (r.first, r.last)).collect();
        has.sort();
        let info = |id| {
            let (mut s, mut there) = (None, BOOL(0));
            main.GetInformationalStrings(id, &mut s, &mut there).ok()?;
            said(&s?)
        };
        let by = info(DWRITE_INFORMATIONAL_STRING_DESIGNER).or_else(|| info(DWRITE_INFORMATIONAL_STRING_MANUFACTURER)).unwrap_or_default();
        let face = main.CreateFontFace().ok();
        let file = face.as_ref().and_then(path_of).unwrap_or_default();
        let class = face.as_ref().map_or(0, class_of);
        let mut family = Family { kind: Kind::Other, own: file.to_lowercase().starts_with(home), faces, file, by, has: has.into(), name };
        if family.faces.is_empty() || family.has.is_empty() {
            return None;
        }
        family.kind = kind_of(
            &family.name,
            main.GetPanose().values,
            class,
            main.IsMonospacedFont().as_bool(),
            family.has('a') && family.has('A'),
            main.IsSymbolFont().as_bool(),
        );
        Some(family)
    }
}
pub fn read() -> Vec<Family> {
    unsafe {
        // (One of its own: while the shared one reads hundreds of fonts, all other text has to wait.)
        let Ok(dw) = DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_ISOLATED) else { return vec![] };
        let mut set = None;
        if dw.GetSystemFontCollection(&mut set, true).is_err() {
            return vec![];
        }
        let Some(set) = set else { return vec![] };
        let home = crate::win::env_path("LOCALAPPDATA", r"Microsoft\Windows\Fonts").to_string_lossy().to_lowercase();
        let mut l: Vec<Family> = (0..set.GetFontFamilyCount()).filter_map(|i| one(&set, i, &home)).collect();
        l.sort_by(|a, b| natural(&a.name, &b.name));
        l
    }
}

/// What's known about the fonts. They're read when you first need them.
#[derive(Default)]
pub struct Fonts {
    pub list: Option<Rc<Vec<Family>>>,
    door: Option<mpsc::Receiver<Vec<Family>>>,
}
impl App {
    pub fn read_fonts(&mut self) {
        if self.fonts.door.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tx.send(read());
            wake();
        });
        self.fonts.door = Some(rx);
    }
    /// Takes them in once they're read. Says whether something new came.
    fn fonts_come(&mut self) -> bool {
        let Some(d) = &self.fonts.door else { return false };
        match d.try_recv() {
            Ok(l) => {
                self.fonts.door = None;
                self.fonts.list = Some(Rc::new(l));
                true
            }
            Err(mpsc::TryRecvError::Empty) => {
                if self.fonts.list.is_none() {
                    self.ui.moving = true;
                }
                false
            }
            _ => {
                self.fonts.door = None;
                false
            }
        }
    }
    pub fn open_fonts(&mut self) {
        self.page(FontList::default());
    }
    pub fn open_font(&mut self, name: &str, list: Vec<String>) {
        let at = list.iter().position(|n| n == name).unwrap_or(0);
        let list = if list.is_empty() { vec![name.to_string()] } else { list };
        self.page(FontPage { list, at, ..Default::default() });
    }
    /// Whether the app could be written in it: it needs letters, figures and signs, not pictures.
    fn can_write(&self, name: &str) -> bool {
        let Some(f) = self.fonts.list.as_ref().and_then(|l| l.iter().find(|f| f.name == name)) else { return false };
        f.kind != Kind::Symbols && f.writes("ABCXYZ abcxyz 0123456789 .,:;!?-+%&/()'")
    }
    /// Asks what the app should use it for: all text, or one of the three kinds. What has it already gets the app's own font back.
    /// `cut` is the style that was picked, such as Bold. The plain one leaves every text as heavy as it comes.
    fn use_font(&mut self, name: &str, cut: Cut) {
        let at = self.options_place(false);
        let style = if cut == Cut::default() { String::new() } else { format!(" {}", cut.said()) };
        let mut o = Options::new(&format!("Use {name}{style} for"), at);
        let now = self.s.style.fonts();
        let cuts = self.s.style.cuts;
        let face = |c: Cut| (c.weight, c.italic);
        let all = now.iter().all(|f| f == name) && cuts.iter().all(|c| face(*c) == face(cut));
        let n = name.to_string();
        o.add(if all { "check" } else { "a-large-small" }, "All text", move |a| a.take_font(None, &n, cut));
        for (i, (what, icon)) in crate::looks::TEXTS.into_iter().enumerate() {
            let n = name.to_string();
            o.add(if now[i] == name && face(cuts[i]) == face(cut) { "check" } else { icon }, what, move |a| a.take_font(Some(i), &n, cut));
        }
        self.open(o);
    }
    fn take_font(&mut self, which: Option<usize>, name: &str, cut: Cut) {
        let was = self.s.style.clone();
        let has = |i: usize| was.fonts()[i] == name && (was.cuts[i].weight, was.cuts[i].italic) == (cut.weight, cut.italic);
        let own = which.map_or_else(|| (0..3).all(has), has);
        self.s.style.set_font(which, if own { "" } else { name });
        self.s.style.set_cut(which, if own { Cut::default() } else { cut });
        self.style_changed();
        self.sound(Sound::Choose);
        self.s.add("fonted");
        let what = which.map_or("All text", |i| crate::looks::TEXTS[i].0);
        let is = if which.is_some() { "are" } else { "is" };
        let style = if cut == Cut::default() { String::new() } else { format!(" {}", cut.said()) };
        let said = if own { format!("{what} {is} in the app's own font again.") } else { format!("{what} {is} in {name}{style} now.") };
        self.toasts.hurry(self.t);
        self.toasts.with("type", format!("{said} Ctrl+Z undoes it."), act(|a| a.undo()));
        self.undo_with("The fonts are as they were.".into(), move |a| {
            a.s.style = was.clone();
            a.style_changed();
            true
        });
    }
    fn love_font(&mut self, name: &str) {
        match self.s.loved_fonts.iter().position(|n| n == name) {
            Some(i) => {
                self.s.loved_fonts.remove(i);
                self.sound(Sound::Untick);
            }
            None => {
                self.s.loved_fonts.push(name.into());
                self.s.add("fonts");
                self.sound(Sound::Tick);
                self.check_trophies();
            }
        }
        self.s.dirty = true;
        self.renew_info();
    }
    pub fn font_words(&self) -> String {
        let t = self.s.font_text.trim();
        if t.is_empty() { SAMPLE.into() } else { t.into() }
    }
    fn font_menu(&mut self, name: &str) {
        let at = self.options_place(false);
        let mut o = Options::new(name, at);
        let loved = self.s.loved_fonts.iter().any(|n| n == name);
        let n = name.to_string();
        o.add("star", if loved { "Not a favourite any more" } else { "Make it a favourite" }, move |a| a.love_font(&n));
        let n = name.to_string();
        o.add("copy", "Copy its name", move |a| a.copy_text(&n, "its name"));
        if self.can_write(name) {
            let n = name.to_string();
            o.add("case-sensitive", "Use in the app", move |a| a.use_font(&n, Cut::default()));
        }
        let Some(f) = self.fonts.list.as_ref().and_then(|l| l.iter().find(|f| f.name == name)) else { return self.open(o) };
        let css = format!(
            "font-family: \"{}\", {};",
            f.name,
            match f.kind {
                Kind::Serif => "serif",
                Kind::Mono => "monospace",
                Kind::Hand => "cursive",
                _ => "sans-serif",
            }
        );
        o.add("file-text", "Copy as CSS", move |a| a.copy_text(&css, "it as CSS"));
        if !f.file.is_empty() {
            let p = f.file.clone();
            o.gap();
            o.add("folder-open", "Show its file", move |a| a.os.reveal(Path::new(&p)));
        }
        self.open(o);
    }
}

/* ---------- All of them ---------- */

fn card_id(name: &str) -> u64 {
    id(("font card", name))
}
fn field_id(i: usize) -> u64 {
    id(("font field", i))
}
#[derive(Default)]
struct FontList {
    /// Fonts whose letters were read from their files already.
    ready: std::collections::HashSet<usize>,
    fields: [Field; 2],
    boxes: [R; 2],
    on: Option<usize>,
    pull: bool,
    kind: usize,
    kinds: Vec<usize>,
    shown: Vec<usize>,
    body: Body,
    begun: bool,
    /// The one you looked at last, to come back to.
    want: Option<String>,
}
impl FontList {
    fn fill(&mut self, a: &App) {
        let Some(l) = a.fonts.list.clone() else { return };
        let fits = |f: &Family, i: usize| match i {
            0 => f.kind != Kind::Symbols,
            1 => a.s.loved_fonts.contains(&f.name),
            2 => f.own,
            _ => CHIPS[i].1 == Some(f.kind),
        };
        self.kinds = (0..CHIPS.len()).filter(|i| *i < 2 || l.iter().any(|f| fits(f, *i))).collect();
        if !self.kinds.contains(&self.kind) {
            self.kind = 0;
        }
        let find: Vec<String> = fold(&self.fields[1].text).split_whitespace().map(String::from).collect();
        self.shown = l
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                (fits(f, self.kind) || self.kind == 0 && !find.is_empty()) && {
                    let n = fold(&f.name);
                    find.iter().all(|w| n.contains(w.as_str()))
                }
            })
            .map(|x| x.0)
            .collect();
    }
    fn typed(&mut self, a: &mut App) {
        if self.on == Some(0) {
            a.s.font_text = self.fields[0].text.clone();
            a.s.dirty = true;
        } else {
            self.fill(a);
            self.body.scroll.to = 0.0;
        }
    }
    fn first(&self, a: &App) -> Option<u64> {
        let l = a.fonts.list.as_ref()?;
        self.shown.first().map(|i| card_id(&l[*i].name))
    }
    /// Out of the text field, to the first font. Esc also leads out when there is none.
    fn leave(&mut self, a: &mut App, out: bool) {
        a.ui.want = self.first(a).or(out.then(|| id("page back")));
        a.sound(if a.ui.want.is_some() { Sound::Move } else { Sound::End });
    }
    fn here(&self, a: &App) -> Option<String> {
        let l = a.fonts.list.as_ref()?;
        self.shown.iter().map(|i| &l[*i].name).find(|n| card_id(n) == a.ui.focus).cloned()
    }
    fn size(&mut self, a: &mut App, by: f32) {
        let to = (a.s.font_size + by).within(20.0, 96.0);
        if to == a.s.font_size {
            return a.sound(Sound::End);
        }
        a.s.font_size = to;
        a.s.dirty = true;
        a.sound(Sound::Move);
    }
}
impl View for FontList {
    fn name(&self) -> &'static str {
        "fonts"
    }
    fn typing(&self) -> bool {
        self.on.is_some()
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        let done = Done::Press(Press::of(Key::Enter), "Done".into());
        Some(Writes { at_once: false, by_press: true, done, ..Writes::find(&mut self.fields[self.on?]) })
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("contours", "Fonts".into(), Some(4)))
    }
    fn changed(&mut self, a: &mut App) {
        self.fill(a);
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if self.on.is_some() {
            return vec![(Cap::Open, "Done"), (Cap::Back, "Back")];
        }
        let mut l = vec![(Cap::Open, "Open")];
        if self.here(a).is_some() {
            l.push((Cap::Tick, "Favourite"));
        }
        if a.pad.is_none() {
            l.extend([(Cap::Text("+"), ""), (Cap::Text("−"), "Size")]);
        }
        l.extend([(Cap::Options, "Options"), (Cap::Back, "Back")]);
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            self.fields = [Field::new(&a.s.font_text, "Type your own words", false), Field::new("", "Find a font", false)];
            a.read_fonts();
            self.fill(a);
            a.ui.want = Some(self.first(a).unwrap_or(id("page back")));
        }
        if a.fonts_come() {
            let none = self.shown.is_empty();
            self.fill(a);
            if none && self.on.is_none() {
                a.ui.want = self.first(a);
            }
        }
        if let Some(n) = self.want.take() {
            a.ui.want = Some(card_id(&n));
        }
        self.on = (0..2).find(|i| a.ui.focus == field_id(*i));
        a.ui.fallback = self.first(a).unwrap_or(id("page back"));
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let wide = w - edge * 2.0;
        let count = if self.shown.is_empty() { String::new() } else { self.shown.len().to_string() };
        let mut y = a.page_head("Fonts", &count, vec![]);
        // Your words, and a name to look for.
        let (fh, gap, size) = (a.m(40.0, 54.0), 14.0 * u, a.m(14.0, 20.0));
        let two = w > 760.0 * a.dpi;
        a.ui.row = 3;
        for i in 0..2 {
            let b = if two {
                let first = wide * 0.66 - gap / 2.0;
                if i == 0 { r(edge, y, first, fh) } else { r(edge + first + gap, y, wide - first - gap, fh) }
            } else {
                r(edge, y + i as f32 * (fh + 8.0 * u), wide, fh)
            };
            if !two && i == 1 {
                a.ui.row += 1;
            }
            let key = field_id(i);
            a.ui.put(&a.g, key, b, Act::Tell(1 + i as u32));
            let on = self.on == Some(i);
            let hot = a.ui.hot(key);
            a.g.glass(
                b,
                14.0 * u,
                white(if on {
                    0.16
                } else if hot {
                    0.14
                } else {
                    0.09
                }),
                0.14,
            );
            if on && !a.ui.off {
                a.g.frame(b.grow(-0.75 * a.dpi), 13.0 * u, 1.5 * a.dpi, white(0.85));
            }
            let s = size * 1.05;
            a.g.icon(if i == 0 { "type" } else { "search" }, b.x + 18.0 * u, b.cy() - s / 2.0, s, 2.0, QUIET);
            let t = r(b.x + 18.0 * u + s + 14.0 * u, b.cy() - size * 0.725, b.w - s - 50.0 * u, size * 1.45);
            self.boxes[i] = t;
            let mut f = std::mem::take(&mut self.fields[i]);
            a.draw_field(&mut f, t, size, on && !a.ui.off);
            self.fields[i] = f;
        }
        y += if two { fh } else { fh * 2.0 + 8.0 * u } + 14.0 * u;
        a.ui.row += 1;
        let l: Vec<Choice> =
            self.kinds.iter().map(|i| (None, CHIPS[*i].0.to_string(), *i == self.kind, Act::Tell(100 + *i as u32))).collect();
        if !l.is_empty() {
            y += a.choices("font kinds", edge, y, wide, &l) + 20.0 * u;
        }
        let Some(list) = a.fonts.list.clone() else {
            a.g.text("Reading your fonts…", edge, y + 8.0 * u, font(a.m(15.0, 20.0)), wide, QUIET);
            return;
        };
        if self.shown.is_empty() {
            let t = if !self.fields[1].text.trim().is_empty() {
                format!("No font called “{}”{}.", self.fields[1].text.trim(), if self.kind == 0 { "" } else { " in this group" })
            } else if self.kind == 1 {
                format!(
                    "No favourites yet. Press {} on a font you like, and you find it here.",
                    if a.pad == Some(crate::pad::Kind::Xbox) || a.pad.is_none() { "X" } else { "□" }
                )
            } else {
                "Nothing here.".into()
            };
            a.g.text(&t, edge, y + 8.0 * u, font(a.m(15.0, 20.0)).lines(2), wide, QUIET);
        }
        let row0 = a.ui.row + 1;
        let big = a.s.font_size * u.max(0.7 * a.dpi);
        let cols = ((wide + gap) / ((a.m(290.0, 440.0) + big * 1.5) + gap)).floor().max(1.0) as usize;
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let line = big * 1.42;
        let ch = line + a.m(46.0, 62.0);
        let all = self.shown.len().div_ceil(cols) as f32 * (ch + gap) + 110.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let words = a.font_words();
        let small = font(a.m(12.0, 15.5));
        // A font that wasn't used yet has to be read from its file first. Only a few in each picture, so nothing stops.
        let (began, mut late) = (std::time::Instant::now(), false);
        for (i, n) in self.shown.iter().enumerate() {
            let f = &list[*n];
            let b = r(edge + (i % cols) as f32 * (cw + gap), y + 2.0 * u + (i / cols) as f32 * (ch + gap) - at, cw, ch);
            let key = card_id(&f.name);
            self.body.at(key, b.y - y + at, b.bottom() - y + at);
            if i > 0 && !self.body.near(a, key, b.y - y + at, b.bottom() - y + at) {
                continue;
            }
            a.ui.row = row0 + (i / cols) as u32;
            {
                let s = a.ui.put(&a.g, key, b, Act::Tell(1000 + *n as u32));
                s.alt = Act::Tell(100_000 + *n as u32);
            }
            if b.y > h || b.bottom() < y - 20.0 * u {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            let rad = 16.0 * u;
            a.g.glass(b, rad, mix(GLASS, GLASS_HOT, hot), 0.1 + 0.2 * hot);
            let signs = f.kind == Kind::Symbols;
            let lacks = !signs && !f.writes(&words);
            let ready = self.ready.contains(n) || a.testing || began.elapsed().as_secs_f32() < 0.003;
            if ready {
                let shown = if signs { f.signs(24) } else { words.clone() };
                let t = font(big).family(a.g.family(&f.name));
                let v = a.g.words(&shown, t, 20000.0);
                let come = if self.ready.insert(*n) && !a.testing { 0.0 } else { 1.0 };
                let come = a.ui.ease_from(key ^ 9, come, 1.0, 0.16);
                let q = r(b.x + 22.0 * u, b.y + 10.0 * u, b.w - 44.0 * u, line);
                let ty = q.y + (line - v.h) / 2.0;
                let ink = white(if lacks { 0.4 } else { 0.98 } * come);
                if v.w > q.w {
                    a.g.soft_clip(r(b.x + 4.0 * u, b.y + 2.0 * u, b.w - 8.0 * u, line + 14.0 * u), [0.0, 0.0, 70.0 * u, 0.0]);
                    a.g.say(&v, q.x, ty, ink);
                    a.g.unsoft();
                } else {
                    a.g.say(&v, q.x, ty, ink);
                }
            }
            late |= !ready;
            let ny = b.bottom() - 15.0 * u - small.size * 1.33;
            let more = if lacks {
                "Lacks some of these letters".to_string()
            } else if f.faces.len() > 1 {
                amount(f.faces.len(), "style")
            } else {
                String::new()
            };
            let mw = if more.is_empty() {
                0.0
            } else {
                a.g.text(&more, b.x + 22.0 * u, ny, small.right(), b.w - 44.0 * u, QUIET);
                a.g.wide(&more, small) + 16.0 * u
            };
            let mut nx = b.x + 22.0 * u;
            if a.s.loved_fonts.contains(&f.name) {
                let s = small.size * 1.05;
                a.g.icon("star", nx, ny + small.size * 0.14, s, 2.4, SOON);
                nx += s + 8.0 * u;
            }
            a.g.text(&f.name, nx, ny, small.weight(600), (b.right() - 22.0 * u - mw - nx).max(40.0 * u), white(0.92));
            a.ring(key, b, rad);
        }
        if late {
            a.ui.moving = true;
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let list = a.fonts.list.clone();
        let name = |i: u32| list.as_ref().and_then(|l| l.get(i as usize)).map(|f| f.name.clone());
        match n {
            1 | 2 => a.ui.want = Some(field_id(n as usize - 1)),
            100..200 => {
                self.kind = n as usize - 100;
                self.fill(a);
                self.body.scroll.to = 0.0;
                a.sound(Sound::Choose);
            }
            1000..100_000 => {
                if let Some(n) = name(n - 1000) {
                    let l = list.as_ref().map(|l| self.shown.iter().map(|i| l[*i].name.clone()).collect()).unwrap_or_default();
                    a.open_font(&n, l);
                }
            }
            _ => {
                if let Some(n) = name(n - 100_000) {
                    a.font_menu(&n);
                }
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if let Some(i) = self.on {
            return match p.key {
                Key::Enter => {
                    if !p.again {
                        self.leave(a, false);
                    }
                    true
                }
                Key::Esc => {
                    if i == 1 && !self.fields[1].text.is_empty() {
                        self.fields[1] = Field::new("", "Find a font", false);
                        self.typed(a);
                        a.sound(Sound::Cancel);
                    } else {
                        self.leave(a, true);
                    }
                    true
                }
                Key::Up | Key::Down | Key::Tab => false,
                _ if p.pad => false,
                _ => {
                    let mut f = std::mem::take(&mut self.fields[i]);
                    let did = f.key(p, &mut a.os, a.t);
                    self.fields[i] = f;
                    match did {
                        Did::Changed => {
                            self.typed(a);
                            true
                        }
                        Did::Nothing => matches!(p.key, Key::Back | Key::Delete | Key::Char(_) | Key::Space) && !p.ctrl && !p.alt,
                        Did::Line(..) => false,
                        _ => true,
                    }
                }
            };
        }
        if p.ctrl && p.key == Key::Char('f') {
            a.ui.want = Some(field_id(1));
            a.ui.keys = true;
            return true;
        }
        if p.ctrl && p.key == Key::Char('c') {
            if let Some(n) = self.here(a) {
                a.copy_text(&n, "its name");
            }
            return true;
        }
        if p.plain() {
            match p.key {
                Key::Char('+' | '=') => {
                    self.size(a, 6.0);
                    return true;
                }
                Key::Char('-' | '−') => {
                    self.size(a, -6.0);
                    return true;
                }
                Key::Char('x') if !p.again => {
                    match self.here(a) {
                        Some(n) => {
                            a.love_font(&n);
                            self.fill(a);
                            if self.kind == 1 && !self.shown.is_empty() {
                                a.ui.want = self.first(a);
                            }
                        }
                        None => a.sound(Sound::End),
                    }
                    return true;
                }
                _ => {}
            }
        }
        page_key(a, &mut self.body, p)
    }
    fn text(&mut self, a: &mut App, t: &str) {
        if let Some(i) = self.on {
            self.fields[i].put(t);
            self.fields[i].blink = a.t;
            self.typed(a);
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let size = a.m(14.0, 20.0);
        let hit = |s: &FontList, x: f32, y: f32| s.boxes.iter().position(|b| b.grow(12.0 * a.u).has(x, y));
        match m {
            Mouse::Down(x, y) => {
                let Some(i) = hit(self, x, y) else { return false };
                if a.ui.under(x, y).is_none_or(|s| s.id != field_id(i)) {
                    return false;
                }
                a.ui.set(field_id(i));
                self.on = Some(i);
                let mut f = std::mem::take(&mut self.fields[i]);
                a.click_field(&mut f, self.boxes[i], size, x, y, false);
                self.fields[i] = f;
                self.pull = true;
                true
            }
            Mouse::Move(x, y) => {
                let (true, Some(i)) = (self.pull, self.on) else { return false };
                let mut f = std::mem::take(&mut self.fields[i]);
                a.click_field(&mut f, self.boxes[i], size, x, y, true);
                self.fields[i] = f;
                true
            }
            Mouse::Up(..) => std::mem::take(&mut self.pull),
        }
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 130.0 * a.u);
    }
}

/* ---------- One of them ---------- */

#[derive(Default)]
struct FontPage {
    list: Vec<String>,
    at: usize,
    face: Option<usize>,
    body: Body,
    begun: bool,
    came: f64,
    from: f32,
}
fn face_id(i: usize) -> u64 {
    id(("font face", i))
}
impl FontPage {
    /// The style that's selected on this page. The plain one counts as none: every text stays as heavy as it comes.
    fn picked(&self, a: &App, name: &str) -> Cut {
        let family = a.fonts.list.as_ref().and_then(|l| l.iter().find(|f| f.name == name));
        match family.zip(self.face) {
            Some((f, i)) if i != f.plain() => {
                f.faces.get(i).map_or(Cut::default(), |v| Cut { weight: v.weight, italic: v.italic, ..Default::default() })
            }
            _ => Cut::default(),
        }
    }
    fn go(&mut self, a: &mut App, d: i32) {
        let to = self.at as i32 + d;
        if to < 0 || to as usize >= self.list.len() {
            return a.sound(Sound::End);
        }
        self.at = to as usize;
        self.face = None;
        self.came = a.t;
        self.from = d as f32;
        self.body.scroll.to = 0.0;
        a.sound(Sound::Page);
        if (0..200).any(|i| a.ui.focus == face_id(i)) {
            a.ui.want = Some(id("font plain"));
        }
        let n = self.list[self.at].clone();
        a.with_view::<FontList, _>(|v, _| v.want = Some(n));
    }
}
impl View for FontPage {
    fn name(&self) -> &'static str {
        "font"
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("contours", "Fonts".into(), Some(4)))
    }
    fn closing(&self) -> Sound {
        Sound::Back
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Open, "Copy its name"), (Cap::Tick, "Favourite")];
        if self.list.len() > 1 {
            if a.pad.is_some() {
                l.extend([(Cap::Text("L2"), ""), (Cap::Text("R2"), "Another font")]);
            } else {
                l.extend([(Cap::Text("PgUp"), ""), (Cap::Text("PgDn"), "Another font")]);
            }
        }
        l.extend([(Cap::Options, "Options"), (Cap::Back, "Back")]);
        l
    }
    fn draw(&mut self, a: &mut App) {
        if !std::mem::replace(&mut self.begun, true) {
            if a.fonts.list.is_none() {
                a.read_fonts();
            }
            self.came = a.t;
            self.from = 0.0;
            a.ui.want = Some(id("font plain"));
        }
        a.fonts_come();
        let name = self.list.get(self.at).cloned().unwrap_or_default();
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let loved = a.s.loved_fonts.contains(&name);
        let list = a.fonts.list.clone();
        let family = list.as_ref().and_then(|l| l.iter().find(|f| f.name == name));
        let mut buttons = vec![
            (Some("star"), if loved { "A favourite" } else { "Favourite" }.into(), Act::Tell(1)),
            (Some("copy"), "Copy its name".into(), Act::Tell(2)),
        ];
        if a.can_write(&name) {
            let cut = self.picked(a, &name);
            let on = (0..3).any(|i| a.s.style.fonts()[i] == name && a.s.style.cuts[i] == cut);
            let what = match cut.said() {
                s if s.is_empty() => if on { "Used in the app" } else { "Use in the app" }.to_string(),
                s if on => format!("{s} is in use"),
                s => format!("Use {s} in the app"),
            };
            buttons.push((Some("case-sensitive"), what, Act::Tell(3)));
        }
        let count = family.filter(|f| f.faces.len() > 1).map_or(String::new(), |f| amount(f.faces.len(), "style"));
        let y = a.page_head(&name, &count, buttons);
        a.ui.fallback = id("page back");
        let Some(f) = family else {
            let t = if list.is_some() { "This font isn't on this computer any more." } else { "Reading your fonts…" };
            a.g.text(t, edge, y + 8.0 * u, font(a.m(15.0, 20.0)), w - edge * 2.0, QUIET);
            return;
        };
        let plain = f.plain();
        if let Some(i) = (0..f.faces.len()).find(|i| a.ui.focus == face_id(*i) || *i == plain && a.ui.focus == id("font plain")) {
            self.face = Some(i);
        }
        let face = self.face.unwrap_or(plain).min(f.faces.len() - 1);
        a.ui.fallback = if face == plain { id("font plain") } else { face_id(face) };
        let two = w / u > 1180.0;
        let gap = 40.0 * u;
        let lw = if two { (w - edge * 2.0 - gap) * 0.66 } else { w - edge * 2.0 };
        let rw = if two { w - edge * 2.0 - gap - lw } else { lw };
        let come = glide(a.ui.since(self.came, 0.0, 0.32));
        let slide = (1.0 - come) * 46.0 * u * self.from;
        // The specimen: your words large, all letters, and some text to read.
        let v = &f.faces[face];
        let t = |a: &App, size: f32| font(size).family(a.g.family(&f.name)).weight(v.weight).stretch(v.wide);
        let t = |a: &App, size: f32| if v.italic { t(a, size).italic() } else { t(a, size) };
        let signs = f.kind == Kind::Symbols;
        let words = if signs { f.signs(14) } else { a.font_words() };
        let pad = 34.0 * u;
        let iw = lw - pad * 2.0;
        let most = a.m(54.0, 104.0);
        let mut big = most;
        let wide = a.g.wide(&words, t(a, most));
        if wide > iw {
            big = most * iw / wide * 0.985;
            if big < most * 0.56 {
                big = most * 0.8;
                while big > a.m(24.0, 40.0) && a.g.words(&words, t(a, big).lines(0).height(1.2), iw).lines > 2 {
                    big *= 0.88;
                }
            }
        }
        let head = a.g.words(&words, t(a, big).lines(2).height(1.2), iw);
        let mid = a.m(19.0, 30.0);
        let letters = if signs { f.signs(150) } else { LETTERS.chars().filter(|c| c.is_whitespace() || f.has(*c)).collect() };
        let all = a.g.words(&letters, t(a, mid).lines(if two { 5 } else { 0 }).height(1.42), iw);
        let read = a.m(13.5, 19.0);
        let ph0 = pad * 2.0 + head.h.max(big * 1.2) + 26.0 * u + all.h;
        let room = h - y - 80.0 * u;
        let rows = if signs {
            0
        } else if two {
            ((room - ph0 - 30.0 * u) / (read * 1.55)).floor().max(0.0) as u32
        } else {
            6
        };
        let used = ph0;
        let text = (rows > 0).then(|| a.g.words(LONG, t(a, read).lines(rows.min(6)).height(1.55), iw));
        let used = used + text.as_ref().map_or(0.0, |t| t.h + 30.0 * u);
        let steps: Vec<f32> = if signs {
            vec![]
        } else {
            let l: Vec<f32> = SIZES.iter().map(|s| s * u.max(0.8 * a.dpi)).collect();
            let high = |l: &[f32]| l.iter().map(|s| s * 1.5).sum::<f32>() + 22.0 * u;
            let from = if two { (0..l.len()).find(|i| used + high(&l[*i..]) <= room).unwrap_or(l.len()) } else { 3 };
            l[from..].to_vec()
        };
        let ph = if two { room } else { used + steps.iter().map(|s| s * 1.5).sum::<f32>() + 22.0 * u };
        let rh = a.m(38.0, 50.0);
        let facts: Vec<(&str, String)> = [
            ("Kind", f.kind.said().to_string()),
            ("Made by", f.by.clone()),
            ("Also writes", f.also()),
            ("File", crate::vault::last(&f.file.replace('\\', "/")).to_string()),
        ]
        .into_iter()
        .filter(|x| !x.1.is_empty())
        .collect();
        let fs = a.m(12.0, 15.5);
        let side = f.faces.len() as f32 * (rh + 6.0 * u) + 24.0 * u + facts.len() as f32 * fs * 1.95;
        let draw = |a: &mut App, y0: f32| {
            let b = r(edge, y0, lw, ph);
            a.g.glass(b, 20.0 * u, GLASS, 0.12);
            a.g.clip(b);
            a.g.save();
            a.g.fade(0.25 + 0.75 * come);
            let lacks = !signs && !f.writes(&words);
            let x = b.x + pad + slide;
            let mut y = b.y + pad;
            a.g.say(&head, x, y, white(if lacks { 0.45 } else { 1.0 }));
            y += head.h.max(big * 1.2) + 26.0 * u;
            a.g.say(&all, x, y, white(0.86));
            y += all.h + 30.0 * u;
            if let Some(t) = &text {
                a.g.say(t, x, y, white(0.72));
                y += t.h + 26.0 * u;
            }
            let ns = a.m(10.5, 13.5);
            let nw = a.g.wide("00", font(ns).digits()) + 16.0 * u;
            for s in &steps {
                let q = a.g.words(&words.replace('\n', " "), t(a, *s).lines(1).height(1.5), iw - nw);
                a.g.text(&(s / u.max(0.8 * a.dpi)).round().to_string(), x, y + s * 0.95 - ns * 0.86, font(ns).digits(), nw, white(0.5));
                a.g.say(&q, x + nw, y, white(0.9));
                y += s * 1.5;
            }
            a.g.restore();
            a.g.unclip();
            if lacks {
                a.g.text("It lacks some of your letters", b.x + pad, b.y + 11.0 * u, font(a.m(11.5, 13.5)), iw, SOON);
            }
        };
        if two {
            draw(a, y);
        }
        let total = if two { side + 110.0 * u } else { ph + 26.0 * u + side + 110.0 * u };
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, total - (h - y));
        self.body.begin(a, y);
        let y0 = y - at;
        if !two {
            draw(a, y0);
        }
        let (x, mut sy) = if two { (edge + lw + gap, y0) } else { (edge, y0 + ph + 26.0 * u) };
        let ts = a.m(15.0, 21.0);
        for (i, v) in f.faces.iter().enumerate() {
            let key = if i == plain { id("font plain") } else { face_id(i) };
            let b = r(x, sy, rw, rh);
            a.ui.row = 3 + i as u32;
            self.body.at(
                key,
                sy - y0 - if i == 0 { 1e5 } else { 10.0 * u },
                sy - y0 + rh + if i + 1 == f.faces.len() { 24.0 * u + facts.len() as f32 * fs * 1.95 } else { 0.0 },
            );
            {
                let q = a.ui.put(&a.g, key, b, Act::Tell(100 + i as u32));
                q.first = i == face;
            }
            let on = a.ui.ease(id(("face on", i)), (i == face) as u8 as f32, 0.15);
            let hot = a.ui.ease(key ^ 3, a.ui.hot(key) as u8 as f32, 0.15);
            if b.bottom() > 0.0 && b.y < h {
                a.g.glass(b, 12.0 * u, mix(GLASS, GLASS_HOT, on.max(hot * 0.6)), 0.06 + 0.2 * on);
                let mut t = font(ts).family(if signs { 0 } else { a.g.family(&f.name) }).weight(v.weight).stretch(v.wide);
                if v.italic {
                    t = t.italic();
                }
                let q = a.g.words(&v.name, t, rw - 90.0 * u);
                a.g.say(&q, b.x + 18.0 * u, b.cy() - q.h / 2.0, white(0.75 + 0.25 * on));
                a.g.text(&v.weight.to_string(), b.x + 18.0 * u, b.cy() - fs * 0.665, font(fs).right().digits(), rw - 36.0 * u, QUIET);
            }
            a.ring(key, b, 12.0 * u);
            sy += rh + 6.0 * u;
        }
        sy += 18.0 * u;
        for (l, t) in &facts {
            a.g.text(l, x + 4.0 * u, sy, font(fs), rw * 0.32, QUIET);
            a.g.text(t, x + rw * 0.32, sy, font(fs).weight(500), rw * 0.68, white(0.9));
            sy += fs * 1.95;
        }
        let l = self.hints(a);
        self.body.end(a, &l);
    }
    fn press(&mut self, a: &mut App, n: u32) {
        let Some(name) = self.list.get(self.at).cloned() else { return };
        match n {
            1 => a.love_font(&name),
            2 => a.copy_text(&name, "its name"),
            3 => {
                let cut = self.picked(a, &name);
                a.use_font(&name, cut);
            }
            _ => {
                let i = n as usize - 100;
                if self.face == Some(i) || a.ui.keys {
                    a.copy_text(&name, "its name");
                } else {
                    self.face = Some(i);
                    a.sound(Sound::Move);
                }
            }
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        let Some(name) = self.list.get(self.at).cloned() else { return false };
        if p.ctrl && p.key == Key::Char('c') {
            a.copy_text(&name, "its name");
            return true;
        }
        if !p.plain() {
            return false;
        }
        match p.key {
            Key::PageDown | Key::Char(']') => self.go(a, 1),
            Key::PageUp | Key::Char('[') => self.go(a, -1),
            Key::Char('x') if !p.again => a.love_font(&name),
            Key::Char('o') if !p.again => a.font_menu(&name),
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 110.0 * a.u);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn kinds() {
        let p = |a: &[u8]| {
            let mut o = [0; 10];
            o[..a.len()].copy_from_slice(a);
            o
        };
        assert_eq!(kind_of("Arial", p(&[2, 11, 6, 4]), 8, false, true, false), Kind::Sans);
        assert_eq!(kind_of("Georgia", p(&[2, 4, 5, 2]), 0, false, true, false), Kind::Serif);
        assert_eq!(kind_of("Consolas", p(&[2, 11, 6, 9]), 8, true, true, false), Kind::Mono);
        assert_eq!(kind_of("Ink Free", p(&[3, 8]), 0, false, true, false), Kind::Hand);
        assert_eq!(kind_of("Wingdings", p(&[5]), 12, false, false, true), Kind::Symbols);
        assert_eq!(kind_of("Poppins", p(&[]), 0, false, true, false), Kind::Sans);
        assert_eq!(kind_of("Noto Sans Khmer UI", p(&[2, 11]), 0, false, false, false), Kind::Other);
    }
    #[test]
    fn letters() {
        let f = Family {
            name: "A".into(),
            kind: Kind::Sans,
            own: false,
            faces: vec![
                Face { name: "Bold".into(), weight: 700, italic: false, wide: 5 },
                Face { name: "Regular".into(), weight: 400, italic: false, wide: 5 },
                Face { name: "Narrow".into(), weight: 400, italic: false, wide: 3 },
            ],
            file: String::new(),
            by: String::new(),
            has: vec![(0x20, 0x7e), (0x3b1, 0x3c9)].into(),
        };
        assert!(f.has('a') && f.has('ω') && !f.has('é') && !f.has('ж'));
        assert!(f.writes("Once upon a time") && !f.writes("Été"));
        assert_eq!(f.plain(), 1);
        assert_eq!(f.also(), "Greek");
        assert_eq!(f.signs(3), "!\"#");
    }
    #[test]
    fn reads() {
        let l = read();
        assert!(l.len() > 20);
        let s = l.iter().find(|f| f.name == "Segoe UI").unwrap();
        assert!(s.faces.len() > 3 && s.kind == Kind::Sans && s.has('ω') && s.file.to_lowercase().ends_with(".ttf") && !s.own);
    }
}
