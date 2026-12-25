//! Which word you mean, and which one comes next: from your own notes first, then from the words that are used most. Nothing leaves the
//! computer.
use crate::vault::Note;
use std::{collections::HashMap, sync::Arc};

#[derive(Clone, PartialEq, Debug)]
pub struct Word {
    pub text: String,
    /// How many bytes before the cursor it replaces.
    pub cut: usize,
    /// It's the name of a note.
    pub name: bool,
}
#[derive(Default)]
pub struct Guess {
    /// In small letters, as it's written, and how much it counts. In the order of the alphabet.
    words: Vec<(Box<str>, Box<str>, f32)>,
    /// Which words follow each other in your notes: the places of both in the list, and how often.
    pairs: Vec<(u32, u32, u32)>,
    /// The names of your notes, in small letters and as they are.
    names: Vec<(Box<str>, Box<str>)>,
}
const COMMON: &str = include_str!("common.txt");
const MIDDLE: [&str; 6] = ["the", "and", "a", "of", "to", "is"];
const START: [&str; 5] = ["The", "I", "It", "A", "In"];

fn of_word(c: char) -> bool {
    c.is_alphabetic() || matches!(c, '\'' | '’')
}
/// Every word of a line, and whether a sentence begins with it. None: what comes next doesn't belong to what was before.
fn words_of(line: &str, mut f: impl FnMut(Option<(&str, bool)>)) {
    let mut begins = true;
    for part in line.split_whitespace() {
        if part.contains("://") || part.contains(['\\', '`', '_', '@']) {
            f(None);
            continue;
        }
        for w in part.split_inclusive(|c: char| !of_word(c)) {
            let end = w.chars().next_back().filter(|c| !of_word(*c));
            let w = w.trim_matches(|c: char| !c.is_alphabetic());
            if w.chars().count() > 1 || matches!(w, "a" | "A" | "I") {
                f(Some((w, begins)));
                begins = false;
            }
            if matches!(end, Some('.' | '!' | '?' | ':' | '|' | '#')) {
                begins = true;
                f(None);
            }
        }
    }
    f(None);
}
/// Whether a sentence begins at the end of this text.
pub fn begins(before: &str) -> bool {
    let line = before.rsplit('\n').next().unwrap_or("");
    crate::pattern!(MARKS, r"^\s*(?:#{1,6} |[-*+] (?:\[.\] )?|\d+[.)] |> )*");
    let rest = &line[MARKS.find(line).map_or(0, |m| m.end())..];
    let said = rest.trim_end();
    said.is_empty() || said.len() < rest.len() && said.ends_with(['.', '!', '?']) && !said.ends_with("..")
}
fn big(t: &str) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect())
}
/// Big letters where you've typed some.
fn fit(part: &str, form: &str) -> String {
    let up = |c: char| c.is_uppercase();
    if part.chars().count() > 1 && part.chars().all(up) {
        form.to_uppercase()
    } else if part.chars().next().is_some_and(up) {
        big(form)
    } else {
        form.into()
    }
}

impl Guess {
    pub fn learn(notes: &[Arc<Note>]) -> Guess {
        #[derive(Default)]
        struct Seen {
            low: String,
            small: u32,
            big: u32,
            form: String,
            common: f32,
        }
        let mut places: HashMap<String, u32> = HashMap::new();
        let mut seen: Vec<Seen> = vec![];
        let mut pairs: HashMap<(u32, u32), u32> = HashMap::new();
        let mut place = |seen: &mut Vec<Seen>, w: &str| {
            let low = w.to_lowercase();
            *places.entry(low).or_insert_with_key(|low| {
                seen.push(Seen { low: low.clone(), ..Default::default() });
                seen.len() as u32 - 1
            })
        };
        let all = COMMON.split_whitespace().count() as f32;
        for (i, w) in COMMON.split_whitespace().enumerate() {
            let p = place(&mut seen, w) as usize;
            if seen[p].common == 0.0 {
                seen[p].common = 1.0 + 3.0 * (1.0 - i as f32 / all);
                seen[p].form = w.into();
            }
        }
        for n in notes {
            let mut code = false;
            for line in n.text.get(n.body..).unwrap_or("").lines() {
                if line.trim_start().starts_with("```") {
                    code = !code;
                    continue;
                }
                if code {
                    continue;
                }
                let mut last = None;
                words_of(line, |w| {
                    let Some((w, begins)) = w else {
                        last = None;
                        return;
                    };
                    let p = place(&mut seen, w);
                    let s = &mut seen[p as usize];
                    if !w.starts_with(char::is_uppercase) {
                        s.small += 1;
                    } else {
                        s.big += 1;
                        if !begins && s.common == 0.0 {
                            s.form = w.into();
                        }
                    }
                    if let Some(l) = last.replace(p) {
                        *pairs.entry((l, p)).or_default() += 1;
                    }
                });
            }
        }
        let mut order: Vec<u32> = (0..seen.len() as u32).collect();
        order.sort_by(|a, b| seen[*a as usize].low.cmp(&seen[*b as usize].low));
        let mut now = vec![0u32; seen.len()];
        for (i, p) in order.iter().enumerate() {
            now[*p as usize] = i as u32;
        }
        let words = order
            .iter()
            .map(|p| {
                let s = &seen[*p as usize];
                let n = s.small + s.big;
                let form = if s.form.is_empty() || s.small > 0 && s.common == 0.0 { &s.low } else { &s.form };
                (s.low.as_str().into(), form.as_str().into(), s.common + if n > 0 { 1.5 + 1.6 * (n as f32).ln_1p() } else { 0.0 })
            })
            .collect();
        let mut pairs: Vec<(u32, u32, u32)> = pairs.into_iter().map(|((a, b), n)| (now[a as usize], now[b as usize], n)).collect();
        pairs.sort_unstable();
        let mut names: Vec<(Box<str>, Box<str>)> = notes
            .iter()
            .filter(|n| n.name.chars().count() > 2 && n.name.chars().any(char::is_alphabetic))
            .map(|n| (n.name.to_lowercase().into(), n.name.as_str().into()))
            .collect();
        names.sort_unstable();
        names.dedup();
        Guess { words, pairs, names }
    }
    fn place(&self, low: &str) -> Option<u32> {
        self.words.binary_search_by(|w| (*w.0).cmp(low)).ok().map(|i| i as u32)
    }
    fn after(&self, p: u32) -> &[(u32, u32, u32)] {
        let from = self.pairs.partition_point(|x| x.0 < p);
        &self.pairs[from..from + self.pairs[from..].partition_point(|x| x.0 == p)]
    }
    /// What may come at the end of this text. prose: sentences are written here.
    pub fn now(&self, before: &str, prose: bool, most: usize) -> Vec<Word> {
        let line = before.rsplit('\n').next().unwrap_or("");
        let part = &line[line.trim_end_matches(|c| of_word(c)).len()..];
        let rest = &line[..line.len() - part.len()];
        if rest.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '#' | '/' | '\\' | '@' | '_' | '.')) {
            return vec![];
        }
        let mut found: Vec<(f32, Word)> = vec![];
        // The name of a note, even if it has several words.
        let mut starts = vec![];
        let mut at = line.len();
        while starts.len() < 4 && at > 0 {
            at = line[..at].trim_end().trim_end_matches(|c: char| !c.is_whitespace() && !matches!(c, '[' | '(' | '"')).len();
            starts.push(at);
            at = line[..at].trim_end_matches(|c: char| !c.is_whitespace()).len();
        }
        for s in starts {
            let tail = line[s..].to_lowercase();
            if tail.chars().count() < 2 {
                continue;
            }
            let from = self.names.partition_point(|n| *n.0 < *tail);
            for (_, name) in self.names[from..].iter().take_while(|n| n.0.starts_with(&tail)).take(3) {
                if name.len() > tail.len() || **name != line[s..] {
                    // With more than one word it can hardly be anything else.
                    let score = if tail.contains(' ') { 30.0 } else { 7.0 + tail.chars().count() as f32 * 0.8 };
                    found.push((score, Word { text: name.to_string(), cut: line.len() - s, name: true }));
                }
            }
        }
        let last = rest.trim_end();
        let last = &last[last.trim_end_matches(of_word).len()..];
        let next = self.place(&last.to_lowercase()).map_or(&[][..], |p| self.after(p));
        if part.is_empty() {
            for (_, b, n) in next {
                found.push((3.0 * (*n as f32).ln_1p(), Word { text: self.words[*b as usize].1.to_string(), cut: 0, name: false }));
            }
        } else {
            let low = part.to_lowercase();
            let from = self.words.partition_point(|w| *w.0 < *low);
            for (i, w) in self.words[from..].iter().take_while(|w| w.0.starts_with(&low)).enumerate() {
                let text = fit(part, &w.1);
                if text != part {
                    let p = (from + i) as u32;
                    let follows = next.binary_search_by(|x| x.1.cmp(&p)).map_or(0.0, |k| 3.0 * (next[k].2 as f32).ln_1p());
                    found.push((w.2 + follows, Word { text, cut: part.len(), name: false }));
                }
            }
        }
        found.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<Word> = vec![];
        let begins = prose && begins(before);
        let more = if part.is_empty() && prose { if begins { &START[..] } else { &MIDDLE[..] } } else { &[] };
        let more = more.iter().map(|w| Word { text: w.to_string(), cut: 0, name: false });
        for mut w in found.into_iter().map(|f| f.1).chain(more) {
            if begins && part.is_empty() {
                w.text = big(&w.text);
            }
            if out.len() < most
                && !out.iter().any(|o| o.text.to_lowercase() == w.text.to_lowercase())
                && w.text.to_lowercase() != last.to_lowercase()
            {
                out.push(w);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn learned() -> Guess {
        let note = |name: &str, text: &str| Arc::new(Note::read(&format!("World/{name}.md"), 0, text.into()));
        Guess::learn(&[
            note(
                "Lantern Reef",
                "The lighthouse of Orla stands on the reef. Every lighthouse keeper knows Orla.\n- the lighthouse burns whale oil",
            ),
            note("Orla", "Orla keeps the lighthouse. See https://example.com/zebrafish and `zebracode`."),
        ])
    }
    fn texts(g: &Guess, before: &str) -> Vec<String> {
        g.now(before, true, 5).into_iter().map(|w| w.text).collect()
    }
    #[test]
    fn your_own_words_come_first() {
        let g = learned();
        assert_eq!(texts(&g, "we saw the lig")[0], "lighthouse");
        assert_eq!(texts(&g, "Lig")[0], "Lighthouse");
        assert_eq!(texts(&g, "we met or")[0], "Orla");
        assert!(texts(&g, "beca").contains(&"because".to_string()));
        assert!(!texts(&g, "zeb").iter().any(|w| w.starts_with("zebra")));
        assert!(texts(&g, "in 199").is_empty() && texts(&g, "#lig").is_empty());
    }
    #[test]
    fn names_of_several_words() {
        let g = learned();
        let w = &g.now("they sailed to lantern r", true, 5)[0];
        assert_eq!((w.text.as_str(), w.cut, w.name), ("Lantern Reef", "lantern r".len(), true));
    }
    #[test]
    fn what_comes_next() {
        let g = learned();
        assert_eq!(texts(&g, "on the ")[0], "lighthouse");
        assert_eq!(texts(&g, "")[0], "The");
        assert_eq!(texts(&g, "It burned. ")[0], "The");
        assert!(g.now("", false, 5).is_empty());
    }
    #[test]
    fn where_sentences_begin() {
        for t in ["", "- ", "- [ ] ", "# ", "One. ", "Really? ", "a\n"] {
            assert!(begins(t), "{t:?}");
        }
        for t in ["a", "One.", "one two ", "wait... ", "3 "] {
            assert!(!begins(t), "{t:?}");
        }
    }
}
