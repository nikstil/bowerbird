//! The keys of the keyboard on the screen: the letters of the keyboards you have in Windows, signs and accents.
use windows::Win32::{Globalization::*, UI::Input::KeyboardAndMouse::*};

/// What a key does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Does {
    Write(char),
    /// One of the suggested words.
    Word(usize),
    Shift,
    Page(Page),
    Language,
    Space,
    Line,
    Left,
    Right,
    Delete,
    Done,
}
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Page {
    #[default]
    Letters,
    Signs,
    Accents,
}
/// A letter, small and big.
type Pair = (char, char);
#[derive(Clone, PartialEq, Debug)]
pub struct Layout {
    /// The language: "EN".
    pub name: String,
    pub rows: [Vec<Pair>; 3],
}
/// The places of the keys with letters, by the number that a real keyboard gives them.
const CODES: [&[u32]; 3] = [
    &[0x10, 0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x1b],
    &[0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x28, 0x2b],
    &[0x56, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, 0x31, 0x32, 0x33, 0x34, 0x35],
];

pub fn english() -> Layout {
    let row = |s: &str| s.chars().map(|c| (c, c.to_ascii_uppercase())).collect();
    Layout { name: "EN".into(), rows: [row("qwertyuiop"), row("asdfghjkl"), row("zxcvbnm")] }
}
/// The keyboards you have in Windows, the one you use now first.
pub fn yours() -> Vec<Layout> {
    let mut l: Vec<Layout> = vec![];
    unsafe {
        let mut all = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
        GetKeyboardLayoutList(Some(&mut all));
        let now = GetKeyboardLayout(0);
        all.sort_by_key(|h| *h != now);
        for h in all {
            if let Some(x) = of(h)
                && !l.iter().any(|y| y.rows == x.rows)
            {
                l.push(x);
            }
        }
    }
    if l.is_empty() {
        l.push(english());
    }
    l
}
unsafe fn of(h: HKL) -> Option<Layout> {
    let rows = CODES.map(|codes| {
        codes
            .iter()
            .filter_map(|c| {
                let small = unsafe { written(h, *c, false) }.filter(|c| c.is_alphabetic())?;
                let big = unsafe { written(h, *c, true) }.filter(|c| c.is_alphabetic());
                Some((small, big.unwrap_or(small.to_uppercase().next().unwrap_or(small))))
            })
            .collect::<Vec<Pair>>()
    });
    let mut name = [0u16; 9];
    let n = unsafe { GetLocaleInfoW(h.0 as usize as u32 & 0xffff, LOCALE_SISO639LANGNAME, Some(&mut name)) };
    let name = String::from_utf16_lossy(&name[..(n.max(1) - 1) as usize]).to_uppercase();
    (rows.iter().map(|r| r.len()).sum::<usize>() >= 20).then_some(Layout { name, rows })
}
/// What a key writes. It doesn't disturb an accent you've begun on the real keyboard.
unsafe fn written(h: HKL, code: u32, shift: bool) -> Option<char> {
    const LEAVE_IT: u32 = 4;
    let mut state = [0u8; 256];
    if shift {
        state[VK_SHIFT.0 as usize] = 0x80;
    }
    let mut out = [0u16; 8];
    unsafe {
        let key = MapVirtualKeyExW(code, MAPVK_VSC_TO_VK_EX, Some(h));
        (ToUnicodeEx(key, code, &state, &mut out, LEAVE_IT, Some(h)) == 1).then(|| char::from_u32(out[0] as u32)).flatten()
    }
}

impl Layout {
    fn has(&self, from: char, to: char) -> bool {
        self.rows.iter().flatten().any(|p| (from..=to).contains(&p.0))
    }
    fn accents(&self) -> [&'static str; 3] {
        if self.has('α', 'ω') {
            ["άέήίόύώϊϋΐΰ", "«»·;!€–—…°’", "αβγδεζηθικλ"]
        } else if self.has('а', 'я') {
            ["ёйъіїєґўђћџ", "«»№₽₴€–—…°’", "јљњѓќѕәғқңө"]
        } else {
            ["àáâäãåæçèéê", "ëìíîïñòóôöõ", "øœßšùúûüýÿž"]
        }
    }
    /// The rows of keys, each with how wide it is. more: there's another language. line: a new line can be made.
    pub fn keys(&self, page: Page, big: bool, more: bool, line: bool) -> Vec<Vec<(Does, f32)>> {
        let longest = self.rows[0].len().max(self.rows[1].len()).max(self.rows[2].len() + 1);
        let cols = if page == Page::Letters { longest.max(11) } else { 11 };
        let one = |c: char| (Does::Write(c), 1.0);
        let mut l = vec!["1234567890".chars().map(one).chain([(Does::Delete, (cols - 10) as f32)]).collect::<Vec<_>>()];
        let raise = |c: char| if big { c.to_uppercase().next().filter(|b| c != 'ß' && b.is_alphabetic()).unwrap_or(c) } else { c };
        match page {
            Page::Letters => {
                for (row, more) in self.rows.iter().zip(["-()", "':\"", ",.?!/"]) {
                    let mut r: Vec<_> = if l.len() == 3 { vec![(Does::Shift, 1.0)] } else { vec![] };
                    r.extend(row.iter().map(|p| one(if big { p.1 } else { p.0 })));
                    let left = cols - r.len();
                    r.extend(more.chars().take(left).map(one));
                    let short = (cols - r.len()) as f32;
                    if let Some(last) = r.last_mut() {
                        last.1 += short;
                    }
                    l.push(r);
                }
            }
            Page::Signs => l.extend(["!?@#&%€$£*+", "()[]{}<>/\\|", ".,:;'\"-_=~…"].map(|r| r.chars().map(one).collect())),
            Page::Accents => l.extend(self.accents().map(|r| r.chars().map(|c| one(raise(c))).collect())),
        }
        let other = |p: Page| if page == p { Page::Letters } else { p };
        let mut r = vec![(Does::Page(other(Page::Signs)), 1.0), (Does::Page(other(Page::Accents)), 1.0)];
        if more {
            r.push((Does::Language, 1.0));
        }
        let mut end = vec![(Does::Left, 1.0), (Does::Right, 1.0)];
        if line {
            end.push((Does::Line, 1.0));
        }
        end.push((Does::Done, 2.0));
        let taken: f32 = r.iter().chain(&end).map(|k| k.1).sum();
        r.push((Does::Space, cols as f32 - taken));
        r.extend(end);
        l.push(r);
        l
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_row_is_as_wide() {
        let mut german = english();
        german.rows[0].push(('ü', 'Ü'));
        german.rows[1].extend([('ö', 'Ö'), ('ä', 'Ä')]);
        let mut long = english();
        long.rows[0].extend([('х', 'Х'), ('ъ', 'Ъ')]);
        for l in [english(), german, long] {
            for page in [Page::Letters, Page::Signs, Page::Accents] {
                for (more, line) in [(false, false), (true, true)] {
                    let rows = l.keys(page, true, more, line);
                    assert_eq!(rows.len(), 5);
                    let wide: Vec<f32> = rows.iter().map(|r| r.iter().map(|k| k.1).sum()).collect();
                    assert!(wide.iter().all(|w| *w == wide[0]), "{} {page:?}: {wide:?}", l.name);
                }
            }
        }
        assert_eq!(english().keys(Page::Letters, false, false, false)[1][0].0, Does::Write('q'));
        assert_eq!(english().keys(Page::Letters, true, false, false)[3][1].0, Does::Write('Z'));
        assert_eq!(english().keys(Page::Accents, true, false, false)[3][2].0, Does::Write('ß'));
    }
    #[test]
    fn your_own_keyboards() {
        let l = yours();
        assert!(!l.is_empty() && l.iter().all(|l| l.rows.iter().flatten().count() >= 20 && l.name.len() >= 2), "{l:?}");
    }
}
