//! Reading tables, tiers and kinds out of world notes.
use crate::{causes::names_in, vault::*, worldly};

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub head: Vec<String>,
    /// The cells as they're written, links and all.
    pub rows: Vec<Vec<String>>,
    pub path: String,
}
/// A cell without its link brackets and marks.
pub fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(at) = rest.find("[[") {
        out.push_str(&rest[..at]);
        let Some(end) = rest[at..].find("]]") else { break };
        let inside = &rest[at + 2..at + end];
        out.push_str(inside.rsplit('|').next().unwrap_or(inside));
        rest = &rest[at + end + 2..];
    }
    out.push_str(rest);
    out.replace("**", "").replace('`', "").replace("\\|", "|").trim().to_string()
}
fn cells(line: &str) -> Vec<String> {
    let l = line.trim().replace("\\|", "\u{1}");
    let l = l.strip_prefix('|').unwrap_or(&l);
    let l = l.strip_suffix('|').unwrap_or(l);
    // A bar inside [[a|b]] belongs to the link.
    let (mut out, mut now, mut deep) = (vec![], String::new(), 0i32);
    let mut chars = l.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '[' if chars.peek() == Some(&'[') => {
                deep += 1;
                now.push(c);
            }
            ']' if chars.peek() == Some(&']') => {
                deep -= 1;
                now.push(c);
            }
            '|' if deep <= 0 => out.push(std::mem::take(&mut now)),
            _ => now.push(c),
        }
    }
    out.push(now);
    out.iter().map(|c| c.replace('\u{1}', "|").trim().to_string()).collect()
}
/// The tables of a note's text.
pub fn tables(text: &str, path: &str) -> Vec<Table> {
    let mut out = vec![];
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    while i + 1 < lines.len() {
        let dash = lines[i + 1].trim();
        if lines[i].trim_start().starts_with('|') && dash.starts_with('|') && dash.chars().all(|c| "|-: ".contains(c)) && dash.contains('-')
        {
            let head: Vec<String> = cells(lines[i]).iter().map(|c| plain(c)).collect();
            let mut rows = vec![];
            let mut j = i + 2;
            while j < lines.len() && lines[j].trim_start().starts_with('|') {
                let mut r = cells(lines[j]);
                r.resize(head.len(), String::new());
                rows.push(r);
                j += 1;
            }
            out.push(Table { head, rows, path: path.to_string() });
            i = j;
        } else {
            i += 1;
        }
    }
    out
}
/// The biggest table of your world that `want` says yes to.
pub fn find_table(v: &Vault, want: impl Fn(&Table) -> bool) -> Option<Table> {
    v.notes_in("World")
        .into_iter()
        .filter_map(|p| v.note(&p).map(|n| tables(&n.text, &p)))
        .flatten()
        .filter(|t| want(t))
        .max_by_key(|t| t.rows.len())
}
/// "1–4" is (1, 4), "Super-Tier" is 15 and "Arcane" 16.
pub fn range(s: &str) -> Option<(u32, u32)> {
    let t = plain(s).to_lowercase();
    if t.contains("super") {
        return Some((15, 15));
    }
    if t.contains("arcane") || t.contains("omega") || t.contains('ω') {
        return Some((16, 16));
    }
    let nums: Vec<u32> = t.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    match nums.as_slice() {
        [a] => Some((*a, *a)),
        [a, b, ..] => Some((*a.min(b), *a.max(b))),
        _ => None,
    }
}
/// The tier a note speaks of: its `tier` property, or "Tier 9" in its summary or first lines.
pub fn tier_said(n: &Note) -> Option<u32> {
    if let Some(t) = n.prop("tier") {
        return range(t).map(|r| r.1);
    }
    let start: String =
        n.prop("summary").map(str::to_string).into_iter().chain(Some(n.text.chars().take(700).collect())).collect::<Vec<_>>().join(" ");
    let low = start.to_lowercase();
    if low.contains("super-tier") {
        return Some(15);
    }
    let at = low.find("tier ")?;
    low[at + 5..].split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}
/// A world note, ready to list.
#[derive(Clone, Debug)]
pub struct Entry {
    pub path: String,
    pub name: String,
    pub kind: &'static str,
    pub summary: String,
    pub home: String,
    pub tier: Option<u32>,
}
pub fn entries(v: &Vault, kind: &'static str, folder: &str) -> Vec<Entry> {
    worldly::of_kind(v, kind, folder)
        .into_iter()
        .filter_map(|p| {
            let n = v.note(&p)?;
            let home = n.prop("home").or_else(|| n.prop("region")).or_else(|| n.prop("base")).map(names_in).unwrap_or_default().join(", ");
            Some(Entry { name: stem(&p).to_string(), kind, summary: v.summary_of(&p), home, tier: tier_said(n), path: p })
        })
        .collect()
}
/// Which notes of a list each note links to.
pub fn links_among(v: &Vault, paths: &[String]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    for (i, p) in paths.iter().enumerate() {
        for l in v.links_in(p) {
            if let Some(j) = paths.iter().position(|q| q.eq_ignore_ascii_case(l) || stem(q).eq_ignore_ascii_case(stem(l)))
                && i != j
                && !out.contains(&(i.min(j), i.max(j)))
            {
                out.push((i.min(j), i.max(j)));
            }
        }
    }
    out
}
/// The sentences of a note that name one of these.
pub fn sentences(text: &str, names: &[&str], most: usize) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines().filter(|l| !l.starts_with("---") && !l.starts_with('#') && !l.trim_start().starts_with('|')) {
        for s in line.split_inclusive(['.', '!', '?']) {
            let p = plain(s).trim_start_matches(['-', '*', ' ']).to_string();
            if names.iter().any(|n| p.to_lowercase().contains(&n.to_lowercase())) && p.len() > 8 && !out.contains(&p) {
                out.push(p);
                if out.len() >= most {
                    return out;
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tables_are_read_with_links_in_them() {
        let t = "text\n| Tier | Who |\n| --- | :--- |\n| 1–4 | [[A|The A]] & **B** |\n| Super-Tier | x \\| y |\n\nmore";
        let l = tables(t, "p");
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].head, ["Tier", "Who"]);
        assert_eq!(l[0].rows.len(), 2);
        assert_eq!(plain(&l[0].rows[0][1]), "The A & B");
        assert_eq!(plain(&l[0].rows[1][1]), "x | y");
        assert_eq!(range(&l[0].rows[0][0]), Some((1, 4)));
        assert_eq!(range(&l[0].rows[1][0]), Some((15, 15)));
        assert_eq!(range("Arcane"), Some((16, 16)));
        assert_eq!(range("none"), None);
    }
}
