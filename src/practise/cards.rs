//! Cards to practise with, read from notes. They are plain lines, so they can be read anywhere:
//! `question :: answer`, `**word**: what it means`, a line with a ==word== that's left out, or a
//! heading that is a question, with its answer below. What comes after " — " in an answer is extra.
use crate::base::*;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Ask,
    /// A word and what it means: can be asked both ways.
    Term,
    /// A sentence with a word left out.
    Blank,
    /// True or false.
    Truth,
    /// The answer is a list of points.
    Points,
}
#[derive(Clone, Debug)]
pub struct Card {
    /// The same for as long as the question is, whatever happens to its answer.
    pub key: u64,
    pub kind: Kind,
    pub front: String,
    pub picture: Option<PathBuf>,
    pub back: String,
    pub more: String,
    pub points: Vec<String>,
    /// Under which heading it is.
    pub chapter: usize,
    pub line: usize,
}
#[derive(Clone, Debug, Default)]
pub struct Deck {
    /// The note it comes from.
    pub id: String,
    pub name: String,
    pub chapters: Vec<String>,
    pub cards: Vec<Card>,
}

/// The same number for the same words, in every version of the app.
pub fn key_of(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
/// "## Heading" as its level and its words.
fn heading(t: &str) -> Option<(usize, &str)> {
    let n = t.bytes().take_while(|b| *b == b'#').count();
    (1..=6).contains(&n).then(|| t[n..].strip_prefix(' ').map(|h| (n, h.trim()))).flatten()
}
/// A line without its bullet, and how far it's indented.
fn bullet(l: &str) -> (usize, &str, bool) {
    let deep = l.chars().take_while(|c| c.is_whitespace()).map(|c| if c == '\t' { 4 } else { 1 }).sum();
    let t = l.trim();
    for b in ["- ", "* ", "+ "] {
        if let Some(r) = t.strip_prefix(b) {
            return (deep, r.trim(), true);
        }
    }
    let n = t.bytes().take_while(|b| b.is_ascii_digit()).count();
    match t[n..].strip_prefix(". ") {
        Some(r) if n > 0 => (deep, r.trim(), true),
        _ => (deep, t, false),
    }
}
/// A to-do isn't something to learn.
fn is_task(t: &str) -> bool {
    t.starts_with('[') && t.chars().nth(2) == Some(']')
}
fn asked(t: &str) -> Option<(&str, &str)> {
    let at = t.find(" ::")?;
    let rest = &t[at + 3..];
    (rest.is_empty() || rest.starts_with(' ')).then(|| (t[..at].trim(), rest.trim()))
}
fn term(t: &str) -> Option<(&str, &str)> {
    let rest = t.strip_prefix("**")?;
    let (word, rest) = rest.split_once("**")?;
    let rest = rest.trim_start();
    let rest = [":", "–", "—", "-", "="].iter().find_map(|s| rest.strip_prefix(s))?.trim();
    // "**Files:** …" is a label, not a word to learn.
    (!word.is_empty() && !word.ends_with(':') && rest.len() > 2).then_some((word.trim(), rest))
}
/// The picture in a line, as it's written there, and the line without it.
fn picture_in(t: &str) -> (Option<String>, String) {
    if let Some(a) = t.find("![[")
        && let Some(b) = t[a..].find("]]")
    {
        let name = t[a + 3..a + b].split('|').next().unwrap_or("").to_string();
        return (Some(name), format!("{} {}", &t[..a], &t[a + b + 2..]).trim().to_string());
    }
    if let Some(a) = t.find("![")
        && let Some(m) = t[a..].find("](")
        && let Some(b) = t[a + m..].find(')')
    {
        let path = t[a + m + 2..a + m + b].trim_matches(['<', '>']).to_string();
        return (Some(path), format!("{} {}", &t[..a], &t[a + m + b + 1..]).trim().to_string());
    }
    (None, t.to_string())
}
/// The sentence that has the blank, with the one before it.
fn around(t: &str, at: usize) -> String {
    if t.chars().count() <= 130 {
        return t.to_string();
    }
    let ends: Vec<usize> =
        t.match_indices(['.', '!', '?']).filter(|(i, _)| t[i + 1..].starts_with(' ') || t.len() == i + 1).map(|(i, _)| i + 1).collect();
    let to = ends.iter().find(|e| **e > at).copied().unwrap_or(t.len());
    let before: Vec<usize> = ends.iter().copied().filter(|e| *e <= at).collect();
    // The one before it comes along if they're short together.
    let from = match before.len() {
        0 => 0,
        1 => {
            if to <= 170 {
                0
            } else {
                before[0]
            }
        }
        n => {
            if to - before[n - 2] <= 170 {
                before[n - 2]
            } else {
                before[n - 1]
            }
        }
    };
    t[from..to].trim().to_string()
}
fn split_more(t: &str) -> (String, String) {
    match t.split_once(" — ") {
        Some((a, b)) if !a.trim().is_empty() => (plain(a), plain(b)),
        _ => (plain(t), String::new()),
    }
}

/// Reads all cards in a note. `find` turns the name of a picture into a file.
pub fn read(text: &str, find: &dyn Fn(&str) -> Option<PathBuf>) -> (Vec<String>, Vec<Card>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut i = if lines.first().is_some_and(|l| l.trim() == "---") {
        lines.iter().skip(1).position(|l| l.trim() == "---").map_or(0, |p| p + 2)
    } else {
        0
    };
    let mut chapters = vec![String::new()];
    let mut cards: Vec<Card> = vec![];
    let mut code = false;
    let below = |from: usize, deep: usize| -> (Vec<String>, usize) {
        let mut l = vec![];
        let mut n = from;
        while n < lines.len() {
            let (d, t, is) = bullet(lines[n]);
            if !is || d <= deep || t.is_empty() {
                break;
            }
            l.push(plain(t));
            n += 1;
        }
        (l, n)
    };
    while i < lines.len() {
        let (at, raw) = (i, lines[i]);
        i += 1;
        let t = raw.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            code = !code;
        }
        if code || t.is_empty() || t.starts_with('|') || t.starts_with("```") || t.starts_with("~~~") {
            continue;
        }
        let mut add = |kind, front: String, picture: Option<PathBuf>, back: String, more: String, points: Vec<String>, chapter: usize| {
            if (front.is_empty() && picture.is_none()) || (back.is_empty() && points.is_empty()) {
                return;
            }
            let name = picture.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let key = key_of(&format!("{front}\n{name}{}", if kind == Kind::Blank { &back } else { "" }));
            cards.push(Card { key, kind, front, picture, back, more, points, chapter, line: at });
        };
        if let Some((_, h)) = heading(t) {
            let h = plain(h);
            if h.ends_with('?') {
                let mut words = vec![];
                let mut points = vec![];
                while i < lines.len() && heading(lines[i].trim()).is_none() && words.len() + points.len() < 12 {
                    let (_, b, is) = bullet(lines[i]);
                    if !b.is_empty() && !is_task(b) && !b.starts_with("![") && !b.contains(" :: ") {
                        if is { points.push(plain(b)) } else { words.push(plain(b)) }
                    }
                    i += 1;
                }
                let kind = if words.is_empty() { Kind::Points } else { Kind::Ask };
                add(kind, h, None, words.join(" "), String::new(), points, chapters.len() - 1);
            } else {
                chapters.push(h);
            }
            continue;
        }
        let (deep, b, _) = bullet(raw);
        if is_task(b) {
            continue;
        }
        let chapter = chapters.len() - 1;
        if let Some((front, back)) = asked(b) {
            let (pic, front) = picture_in(front);
            let pic = pic.and_then(|p| find(&p));
            let front = plain(&front);
            if back.is_empty() {
                let (points, n) = below(i, deep);
                i = n;
                add(Kind::Points, front, pic, String::new(), String::new(), points, chapter);
            } else {
                let (back, more) = split_more(back);
                let low = front.to_lowercase();
                let kind = if low.starts_with("true or false") && (back == "True" || back == "False") { Kind::Truth } else { Kind::Ask };
                let front = if kind == Kind::Truth {
                    front["true or false".len()..].trim_start_matches([':', '?', '.', ' ']).to_string()
                } else {
                    front
                };
                add(kind, front, pic, back, more, vec![], chapter);
            }
        } else if let Some((word, meaning)) = term(b) {
            let (back, more) = split_more(meaning);
            add(Kind::Term, plain(word), None, back, more, vec![], chapter);
        } else if b.contains("==") {
            // Each marked word is left out once.
            let parts: Vec<&str> = b.split("==").collect();
            if parts.len() % 2 == 1 && b.split_whitespace().count() >= 4 {
                for n in (1..parts.len()).step_by(2).take(12) {
                    let mut front = String::new();
                    let mut hole = 0;
                    for (m, p) in parts.iter().enumerate() {
                        if m == n {
                            hole = front.len();
                            front.push('\u{1}');
                        } else {
                            front.push_str(p);
                        }
                    }
                    add(
                        Kind::Blank,
                        plain(&around(&front, hole)).replace('\u{1}', "_____"),
                        None,
                        plain(parts[n]),
                        String::new(),
                        vec![],
                        chapter,
                    );
                }
            }
        }
    }
    (chapters, cards)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn it_reads_cards() {
        let t = "---\ntype: x\n---\n# Colour\n- **Hue**: The pure colour\n- **Files:** somewhere\n- What is a tint? :: Colour + white — not *black*\n- True or false: A shade is lighter. :: False — it's darker\n- [ ] Learn this :: no\n\n## The work\n- ![[a.png|200]] Which movement is this? :: De Stijl — Piet Mondrian, 1930\n- Name the parts :: \n  - One\n  - Two\n- Screens use ==RGB== and print uses ==CMYK== inks.\n```\na :: b\n```\n## What is design?\nIt solves a problem.\n- And it looks good\n## Next\n**Tone** - Pure colour + grey\nstd::fs is code";
        let (ch, c) = read(t, &|n| Some(PathBuf::from(n)));
        assert_eq!(ch, ["", "Colour", "The work", "Next"]);
        let said: Vec<String> =
            c.iter().map(|c| format!("{:?}|{}|{}|{}|{}|{}", c.kind, c.front, c.back, c.more, c.points.join(","), c.chapter)).collect();
        assert_eq!(
            said,
            [
                "Term|Hue|The pure colour|||1",
                "Ask|What is a tint?|Colour + white|not black||1",
                "Truth|A shade is lighter.|False|it's darker||1",
                "Ask|Which movement is this?|De Stijl|Piet Mondrian, 1930||2",
                "Points|Name the parts|||One,Two|2",
                "Blank|Screens use _____ and print uses CMYK inks.|RGB|||2",
                "Blank|Screens use RGB and print uses _____ inks.|CMYK|||2",
                "Ask|What is design?|It solves a problem.||And it looks good|2",
                "Term|Tone|Pure colour + grey|||3",
            ]
        );
        assert_eq!(c[3].picture, Some(PathBuf::from("a.png")));
        assert_ne!(c[5].key, c[6].key);
    }
    #[test]
    fn a_long_text_shows_only_what_is_around_the_blank() {
        let t = format!("{} The word is _____ here. After it.", "This is a sentence that is quite long and says little. ".repeat(6));
        let s = around(&t, t.find("_____").unwrap());
        assert!(s.contains("_____") && s.len() < 120 && !s.contains("After it"), "{s}");
    }
}
