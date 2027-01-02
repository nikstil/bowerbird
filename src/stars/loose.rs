//! Finds what's still missing between your notes: names that are mentioned without a link.
use crate::vault::{Note, Vault, stem};
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

/// One note names another one, but doesn't link to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Loose {
    pub from: String,
    pub to: String,
    /// On which line, where in it, and the words that stand there.
    pub line: usize,
    pub at: usize,
    pub words: String,
    /// What's around it, to see what it's about.
    pub around: String,
}
/// Letters that belong to a word.
fn letter(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '’'
}
/// The parts of a line where a link can't go: links, code, addresses.
fn closed(line: &str) -> Vec<(usize, usize)> {
    let mut out = vec![];
    for (open, close) in [("[[", "]]"), ("`", "`"), ("](", ")"), ("<", ">"), ("$", "$")] {
        let mut at = 0;
        while let Some(i) = line[at..].find(open) {
            let from = at + i;
            let Some(n) = line[from + open.len()..].find(close) else { break };
            let to = from + open.len() + n + close.len();
            out.push((from, to));
            at = to;
        }
    }
    let mut at = 0;
    while let Some(i) = line[at..].find("://") {
        let from = line[..at + i].rfind(char::is_whitespace).map_or(0, |x| x + 1);
        let to = line[at + i..].find(char::is_whitespace).map_or(line.len(), |x| at + i + x);
        out.push((from, to));
        at = to;
    }
    out
}
/// Names too common to be meant as a note.
fn common(name: &str) -> bool {
    let low = name.to_lowercase();
    name.chars().filter(|c| c.is_alphabetic()).count() < 4
        || [
            "home",
            "inbox",
            "notes",
            "world",
            "school",
            "projects",
            "files",
            "templates",
            "agents",
            "claude",
            "readme",
            "ideas",
            "places",
            "events",
            "items",
        ]
        .contains(&low.as_str())
}
/// What the search needs, so it can run on a thread of its own.
pub struct Notes {
    pub notes: Vec<Arc<Note>>,
    pub links: HashMap<String, Vec<String>>,
    /// Notes about a whole section.
    pub index: HashSet<String>,
}
impl Notes {
    pub fn of(v: &Vault) -> Notes {
        let notes: Vec<Arc<Note>> = v.notes.values().cloned().collect();
        let links = notes.iter().map(|n| (n.path.clone(), v.links_in(&n.path).to_vec())).filter(|l| !l.1.is_empty()).collect();
        let index = notes.iter().filter(|n| v.is_index(&n.path)).map(|n| n.path.clone()).collect();
        Notes { notes, links, index }
    }
}
/// `left`: pairs that shouldn't be linked.
pub fn find(v: &Notes, left: &[(String, String)], most: usize) -> Vec<Loose> {
    // Every name by its first word, the longest names first.
    let mut names: HashMap<String, Vec<(String, String)>> = HashMap::new();
    for n in &v.notes {
        let (p, name) = (&n.path, stem(&n.path));
        // Notes at the top, like Home or Welcome, have names that are ordinary words.
        if super::hidden(p) || v.index.contains(p) || common(name) || !p.contains('/') {
            continue;
        }
        let low = name.to_lowercase();
        let first: String = low.chars().skip_while(|c| !letter(*c)).take_while(|c| letter(*c)).collect();
        if !first.is_empty() {
            names.entry(first).or_default().push((low, p.clone()));
        }
    }
    for l in names.values_mut() {
        l.sort_by_key(|x| std::cmp::Reverse(x.0.len()));
    }
    let mut out = vec![];
    for n in &v.notes {
        let p = &n.path;
        if super::hidden(p) || p.starts_with("Files/") {
            continue;
        }
        let linked = v.links.get(p).map_or(&[][..], |l| l);
        let mut had: Vec<&str> = vec![];
        let mut code = false;
        for (i, line) in n.text.lines().enumerate().skip(n.body) {
            let t = line.trim_start();
            if t.starts_with("```") || t.starts_with("~~~") {
                code = !code;
            }
            if code || t.starts_with('#') || t.is_empty() || line.is_ascii() && line.len() < 4 {
                continue;
            }
            // Lowercase can be longer or shorter in a few languages; then places wouldn't fit.
            let low = line.to_lowercase();
            if low.len() != line.len() || !line.is_ascii() && !low.char_indices().map(|c| c.0).eq(line.char_indices().map(|c| c.0)) {
                continue;
            }
            let mut shut: Option<Vec<(usize, usize)>> = None;
            let mut at = 0;
            while at < low.len() {
                let c = low[at..].chars().next().unwrap();
                if !letter(c) {
                    at += c.len_utf8();
                    continue;
                }
                let word = low[at..].find(|c: char| !letter(c)).map_or(low.len(), |x| at + x);
                if let Some(list) = names.get(&low[at..word]) {
                    let hit = list.iter().find(|(name, to)| {
                        let end = at + name.len();
                        low[at..].starts_with(name.as_str()) && !low[end..].starts_with(letter) && to != p
                    });
                    if let Some((name, to)) = hit {
                        let end = at + name.len();
                        let shut = shut.get_or_insert_with(|| closed(line));
                        // One word in small letters is usually just the word.
                        let meant = name.contains(' ') || line[at..].starts_with(char::is_uppercase) && !starts_sentence(line, at);
                        if meant
                            && !linked.contains(to)
                            && !left.iter().any(|l| l.0 == *p && l.1 == *to)
                            && !had.contains(&to.as_str())
                            && !shut.iter().any(|s| at < s.1 && end > s.0)
                        {
                            had.push(to);
                            out.push(Loose {
                                from: p.clone(),
                                to: to.clone(),
                                line: i,
                                at,
                                words: line[at..end].to_string(),
                                around: around(line, at, end),
                            });
                            if out.len() >= most {
                                return out;
                            }
                        }
                        at = end;
                        continue;
                    }
                }
                at = word;
            }
        }
    }
    out
}
/// Whether something is the first word of a sentence, where every word is written large.
fn starts_sentence(line: &str, at: usize) -> bool {
    let before = line[..at].trim_end();
    before.is_empty() || before.ends_with(['.', '!', '?', ':', '-', '*', '•', '|', ']'])
}
fn around(line: &str, from: usize, to: usize) -> String {
    let a = line[..from].char_indices().rev().nth(34).map_or(0, |x| x.0);
    let a = if a == 0 { 0 } else { line[a..from].find(' ').map_or(a, |x| a + x + 1) };
    let b = line[to..].char_indices().nth(46).map_or(line.len(), |x| to + x.0);
    let b = if b == line.len() { b } else { line[to..b].rfind(' ').map_or(b, |x| to + x) };
    let t = crate::base::plain(line[a..b].trim_start_matches(['-', '*', '#', '>', ' '])).replace("**", "").replace("__", "");
    format!("{}{t}{}", if a > 0 { "…" } else { "" }, if b < line.len() { "…" } else { "" })
}
/// The note with the link in it, or nothing if the words aren't there any more.
pub fn link(text: &str, l: &Loose) -> Option<String> {
    let mut at = 0;
    for (i, line) in text.split_inclusive('\n').enumerate() {
        if i == l.line {
            let here = at + l.at;
            let end = here + l.words.len();
            if text.get(here..end)? != l.words {
                return None;
            }
            let name = stem(&l.to);
            let link = if name == l.words { format!("[[{name}]]") } else { format!("[[{name}|{}]]", l.words) };
            // In a table the line between them would end the cell.
            let link = if line.trim_start().starts_with('|') { link.replace('|', "\\|") } else { link };
            return Some(format!("{}{link}{}", &text[..here], &text[end..]));
        }
        at += line.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn where_a_link_cannot_go() {
        let l = "See [[Frostgate|the gate]] and `Frostgate` or https://a.b/Frostgate now";
        let c = closed(l);
        assert!(c.iter().any(|s| &l[s.0..s.1] == "[[Frostgate|the gate]]"));
        assert!(c.iter().any(|s| &l[s.0..s.1] == "`Frostgate`"));
        assert!(c.iter().any(|s| &l[s.0..s.1] == "https://a.b/Frostgate"));
    }
    #[test]
    fn puts_in_the_link() {
        let l = |words: &str, at| Loose {
            from: "a.md".into(),
            to: "World/Places/Frostgate Harbour.md".into(),
            line: 1,
            at,
            words: words.into(),
            around: String::new(),
        };
        assert_eq!(
            link("x\nShe left Frostgate Harbour.\n", &l("Frostgate Harbour", 9)).as_deref(),
            Some("x\nShe left [[Frostgate Harbour]].\n")
        );
        assert_eq!(
            link("x\nto frostgate harbour\n", &l("frostgate harbour", 3)).as_deref(),
            Some("x\nto [[Frostgate Harbour|frostgate harbour]]\n")
        );
        assert_eq!(link("x\nsomething else\n", &l("Frostgate Harbour", 9)), None);
        assert!(starts_sentence("- Frostgate", 2) && !starts_sentence("in Frostgate", 3));
    }
}
