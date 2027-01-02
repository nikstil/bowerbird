//! Small jobs on text in a note: the selected lines, or the whole note if nothing is selected.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Job {
    Upper,
    Lower,
    Title,
    Sort,
    Number,
    Unique,
    ToTable,
    ToList,
    Spacing,
    Quotes,
    Untick,
    DoneDown,
}
pub const JOBS: [(Job, &str, &str); 12] = [
    (Job::Upper, "UPPER CASE", "a-large-small"),
    (Job::Lower, "lower case", "a-large-small"),
    (Job::Title, "Title Case", "a-large-small"),
    (Job::Sort, "Sort lines A to Z", "arrow-down"),
    (Job::Number, "Number the lines, or take numbers off", "list"),
    (Job::Unique, "Remove repeated lines", "trash-2"),
    (Job::ToTable, "Lines with commas into a table", "layout-grid"),
    (Job::ToList, "Table into a list", "list"),
    (Job::Spacing, "Tidy the spacing", "wand-sparkles"),
    (Job::Quotes, "Curly quotes, or straight again", "pencil"),
    (Job::Untick, "Untick every box", "repeat"),
    (Job::DoneDown, "Move ticked items to the bottom", "arrow-down"),
];
fn small(w: &str) -> bool {
    ["a", "an", "the", "and", "or", "but", "of", "in", "on", "to", "for", "at", "by", "with", "from"].contains(&w)
}
fn title(line: &str) -> String {
    let mut first = true;
    // NASA and PS5 stay as they are, unless it's all in capitals.
    let shouted = !line.chars().any(char::is_lowercase);
    line.split(' ')
        .map(|w| {
            if !shouted && w.chars().filter(|c| c.is_uppercase()).count() > 1 {
                first = false;
                return w.to_string();
            }
            let low = w.to_lowercase();
            let out = if !first && small(&low) {
                low
            } else {
                let mut done = false;
                low.chars()
                    .map(|c| {
                        if !done && c.is_alphabetic() {
                            done = true;
                            c.to_uppercase().to_string()
                        } else {
                            c.to_string()
                        }
                    })
                    .collect()
            };
            if w.chars().any(char::is_alphabetic) {
                first = false;
            }
            out
        })
        .collect::<Vec<_>>()
        .join(" ")
}
/// "- [x] thing", "3. thing", "- thing": the mark in front, and the rest.
fn mark(line: &str) -> (&str, &str) {
    let indent = line.len() - line.trim_start().len();
    let body = &line[indent..];
    let digits = body.chars().take_while(char::is_ascii_digit).count();
    // A box holds exactly one letter. "- [[Note]] thing" and "- [a](link)" are items that begin with a link.
    let boxed = (body.starts_with("- [") || body.starts_with("* ["))
        .then(|| body[3..].chars().next())
        .flatten()
        .filter(|c| body[3 + c.len_utf8()..].starts_with("] "))
        .map(|c| 5 + c.len_utf8());
    let n = if let Some(n) = boxed {
        n
    } else if body.starts_with("- ") || body.starts_with("* ") || body.starts_with("+ ") {
        2
    } else if digits > 0 && body[digits..].starts_with(". ") {
        digits + 2
    } else {
        0
    };
    line.split_at(indent + n)
}
/// Each line with those below it that are further in. They belong to it, and move along with it.
fn families(lines: Vec<&str>) -> Vec<Vec<&str>> {
    let inwards = |l: &str| l.len() - l.trim_start().len();
    let least = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| inwards(l)).min().unwrap_or(0);
    let mut out: Vec<Vec<&str>> = vec![];
    for l in lines {
        match out.last_mut() {
            Some(p) if l.trim().is_empty() || inwards(l) > least => p.push(l),
            _ => out.push(vec![l]),
        }
    }
    out
}
/// The items that are still open, then those that are ticked.
fn open_first<'a>(items: &mut Vec<&'a str>) -> Vec<&'a str> {
    let ticked = |p: &Vec<&str>| mark(p[0]).0.to_lowercase().contains("[x]");
    let (done, open): (Vec<_>, Vec<_>) = families(std::mem::take(items)).into_iter().partition(ticked);
    [open.concat(), done.concat()].concat()
}
fn cells(line: &str) -> Vec<String> {
    line.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect()
}
fn curl(text: &str) -> String {
    if text.contains(['“', '”', '‘', '’']) {
        return text.replace(['“', '”'], "\"").replace(['‘', '’'], "'");
    }
    let mut out = String::with_capacity(text.len());
    let mut before = ' ';
    for c in text.chars() {
        let opening = before.is_whitespace() || "([{-–—".contains(before);
        out.push(match c {
            '"' if opening => '“',
            '"' => '”',
            '\'' if opening => '‘',
            '\'' => '’',
            c => c,
        });
        before = c;
    }
    out
}
pub fn run(job: Job, text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let join = |v: Vec<String>| v.join("\n");
    match job {
        Job::Upper => text.to_uppercase(),
        Job::Lower => text.to_lowercase(),
        Job::Title => join(
            lines
                .iter()
                .map(|l| {
                    let (m, rest) = mark(l);
                    format!("{m}{}", title(rest))
                })
                .collect(),
        ),
        Job::Sort => {
            let mut v: Vec<&str> = lines.clone();
            let tail = if v.last() == Some(&"") { v.pop() } else { None };
            let mut parts = families(v);
            parts.sort_by_key(|p| mark(p[0]).1.to_lowercase());
            let mut v = parts.concat();
            v.extend(tail);
            v.join("\n")
        }
        Job::Number => {
            let numbered = lines.iter().filter(|l| !l.trim().is_empty()).all(|l| {
                let m = mark(l).0.trim();
                m.ends_with('.') && m.trim_end_matches('.').chars().all(|c| c.is_ascii_digit())
            });
            let mut n = 0;
            join(
                lines
                    .iter()
                    .map(|l| {
                        let (m, rest) = mark(l);
                        if l.trim().is_empty() {
                            return l.to_string();
                        }
                        let indent = &m[..m.len() - m.trim_start().len()];
                        if numbered {
                            return format!("{indent}{rest}");
                        }
                        n += 1;
                        // A to-do keeps its box.
                        format!("{indent}{n}. {}{rest}", m.trim_start().strip_prefix(['-', '*']).map_or("", |b| b.trim_start()))
                    })
                    .collect(),
            )
        }
        Job::Unique => {
            let mut seen = std::collections::HashSet::new();
            join(lines.iter().filter(|l| l.trim().is_empty() || seen.insert(l.trim().to_lowercase())).map(|l| l.to_string()).collect())
        }
        Job::ToTable => {
            let rows: Vec<Vec<String>> = lines
                .iter()
                .filter(|l| !l.trim().is_empty())
                .map(|l| mark(l).1.split(',').map(|c| c.trim().replace('|', "\\|")).collect())
                .collect();
            let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
            if cols < 2 {
                return text.to_string();
            }
            let line = |r: &Vec<String>| {
                format!("| {} |", (0..cols).map(|i| r.get(i).cloned().unwrap_or_default()).collect::<Vec<_>>().join(" | "))
            };
            let mut out = vec![line(&rows[0]), format!("|{}", " --- |".repeat(cols))];
            out.extend(rows[1..].iter().map(line));
            join(out)
        }
        Job::ToList => {
            let table: Vec<&&str> = lines.iter().filter(|l| l.trim_start().starts_with('|')).collect();
            if table.is_empty() {
                return text.to_string();
            }
            join(table.iter().filter(|l| !l.chars().all(|c| "|-: ".contains(c))).map(|l| format!("- {}", cells(l).join(", "))).collect())
        }
        Job::Spacing => {
            let mut out: Vec<String> = vec![];
            let mut fence = false;
            for l in &lines {
                if l.trim_start().starts_with("```") {
                    fence = !fence;
                }
                let l = if fence { l.to_string() } else { l.trim_end().to_string() };
                if !fence && l.is_empty() && out.last().is_some_and(String::is_empty) {
                    continue;
                }
                if !fence && l.starts_with('#') && out.last().is_some_and(|p| !p.is_empty()) {
                    out.push(String::new());
                }
                out.push(l);
            }
            join(out)
        }
        Job::Quotes => curl(text),
        Job::Untick => join(
            lines
                .iter()
                .map(|l| {
                    let (m, rest) = mark(l);
                    format!("{}{rest}", m.replace("[x]", "[ ]").replace("[X]", "[ ]"))
                })
                .collect(),
        ),
        Job::DoneDown => {
            // Each run of ticked and unticked items is sorted by itself, so headings stay where they are.
            let (mut out, mut part): (Vec<&str>, Vec<&str>) = (vec![], vec![]);
            for l in &lines {
                let item = mark(l).0.trim_start().get(1..3) == Some(" [");
                let below = !part.is_empty() && !l.trim().is_empty() && l.starts_with([' ', '\t']);
                if item || below {
                    part.push(l);
                } else {
                    out.extend(open_first(&mut part));
                    out.push(l);
                }
            }
            out.extend(open_first(&mut part));
            join(out.into_iter().map(String::from).collect())
        }
    }
}
/// "12 words, 64 letters, about 1 minute to read".
pub fn counted(t: &str) -> String {
    let words = t.split_whitespace().filter(|w| w.chars().any(char::is_alphanumeric)).count();
    let letters = t.chars().filter(|c| !c.is_whitespace()).count();
    let minutes = (words as f32 / 220.0).ceil() as usize;
    format!("{words} words, {letters} characters, about {minutes} {} to read", if minutes == 1 { "minute" } else { "minutes" })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_text_jobs() {
        assert_eq!(run(Job::Title, "- the rise of the machine"), "- The Rise of the Machine");
        assert_eq!(run(Job::Title, "how NASA got to the moon"), "How NASA Got to the Moon");
        assert_eq!(run(Job::Sort, "- b\n- A\n- c\n"), "- A\n- b\n- c\n");
        assert_eq!(run(Job::Sort, "- b\n  - z\n  - y\n- a\n\n- A2\n"), "- a\n\n- A2\n- b\n  - z\n  - y\n");
        assert_eq!(run(Job::Number, "a\nb"), "1. a\n2. b");
        assert_eq!(run(Job::Number, "1. a\n2. b"), "a\nb");
        assert_eq!(run(Job::Unique, "x\ny\nX\n\n\ny"), "x\ny\n\n");
        let t = run(Job::ToTable, "Name, Age\nAda, 36");
        assert_eq!(t, "| Name | Age |\n| --- | --- |\n| Ada | 36 |");
        assert_eq!(run(Job::ToList, &t), "- Name, Age\n- Ada, 36");
        assert_eq!(run(Job::Spacing, "a  \n\n\n\nb\n# H"), "a\n\nb\n\n# H");
        assert_eq!(run(Job::Quotes, "\"Hi\" it's"), "“Hi” it’s");
        assert_eq!(run(Job::Quotes, "“Hi” it’s"), "\"Hi\" it's");
        assert_eq!(run(Job::Untick, "- [x] done"), "- [ ] done");
        assert_eq!(run(Job::DoneDown, "## H\n- [x] a\n- [ ] b\ntext"), "## H\n- [ ] b\n- [x] a\ntext");
        assert_eq!(run(Job::DoneDown, "- [x] a\n  - [ ] a1\n- [ ] b\n  - [x] b1"), "- [ ] b\n  - [x] b1\n- [x] a\n  - [ ] a1");
        assert!(counted("one two three").starts_with("3 words"));
    }
}
