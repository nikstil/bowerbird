//! Clean paste (Ctrl+Shift+V), and giving a pasted address its page's name.
use std::sync::mpsc;

/// Text from Word, a website or an AI without its mess.
pub fn clean(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text: String = text
        .chars()
        .filter(|c| !matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}' | '\u{00ad}' | '\u{2060}'))
        .map(|c| if matches!(c, '\u{00a0}' | '\u{2007}' | '\u{202f}' | '\u{2009}') { ' ' } else { c })
        .collect();
    let mut lines: Vec<String> = text.split('\n').map(line).collect();
    // What chat assistants say before and after the thing you wanted.
    let opens = ["sure", "certainly", "of course", "absolutely", "here's", "here is", "great question"];
    while lines.first().is_some_and(|l| l.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    if lines.len() > 1 {
        let l = lines[0].to_lowercase();
        if opens.iter().any(|o| l.starts_with(o)) && (l.ends_with(':') || l.ends_with('!')) {
            lines.remove(0);
        }
    }
    let closes = [
        "let me know if",
        "would you like",
        "i hope this helps",
        "hope this helps",
        "do you want me to",
        "if you'd like, i can",
        "feel free to ask",
    ];
    while lines.len() > 1
        && lines.last().is_some_and(|l| l.is_empty() || l == "---" || closes.iter().any(|c| l.to_lowercase().starts_with(c)))
    {
        lines.pop();
    }
    // Lines broken by a PDF's margins become sentences again.
    let mut out: Vec<String> = vec![];
    for l in lines {
        if l.is_empty() {
            if out.last().is_some_and(|p| !p.is_empty()) {
                out.push(l);
            }
            continue;
        }
        if let Some(prev) = out.last_mut()
            && wrapped(prev, &l)
        {
            if prev.ends_with('-') {
                prev.pop();
            } else {
                prev.push(' ');
            }
            prev.push_str(&l);
            continue;
        }
        out.push(l);
    }
    out.join("\n").trim_matches('\n').to_string()
}
fn plain(l: &str) -> bool {
    let t = l.trim_start();
    !t.is_empty()
        && !t.starts_with(['#', '-', '*', '>', '|', '`', '!'])
        && !t.split_once(". ").is_some_and(|(n, _)| n.parse::<u32>().is_ok())
}
fn wrapped(prev: &str, next: &str) -> bool {
    plain(next)
        && next.starts_with(char::is_lowercase)
        && !prev.is_empty()
        && !prev.starts_with(['#', '|', '`'])
        && prev.chars().count() > 30
        && prev.ends_with(|c: char| c.is_alphabetic() || c == ',' || c == '-')
}
fn line(l: &str) -> String {
    let body = l.trim_start();
    let mut indent: String = l[..l.len() - body.len()].replace('\t', "  ");
    let mut body = body.trim_end().to_string();
    for b in ['•', '·', '●', '▪', '◦', '‣', '\u{f0b7}'] {
        if let Some(rest) = body.strip_prefix(b) {
            body = format!("- {}", rest.trim_start());
        }
    }
    if let Some(rest) = body.strip_prefix("o\t") {
        indent.push_str("  ");
        body = format!("- {}", rest.trim_start());
    }
    // One space between words, and no [12] left from a web page's footnotes.
    let mut out = String::with_capacity(body.len());
    let mut chars = body.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == ' ' || c == '\t' {
            if !out.ends_with(' ') && !out.is_empty() {
                out.push(' ');
            }
            continue;
        }
        if c == '[' && out.ends_with(|p: char| p.is_alphanumeric() || ".,;:)\"".contains(p)) {
            let digits = body[i + 1..].chars().take_while(char::is_ascii_digit).count();
            if (1..=3).contains(&digits) && body[i + 1 + digits..].starts_with(']') {
                for _ in 0..=digits {
                    chars.next();
                }
                continue;
            }
        }
        out.push(c);
    }
    indent + out.trim_end()
}
/// The text, if it's one web address and nothing else.
pub fn lone_url(t: &str) -> Option<&str> {
    let t = t.trim();
    let ok = (t.starts_with("https://") || t.starts_with("http://"))
        && t.len() < 600
        && !t.contains(|c: char| c.is_whitespace() || "<>\"()[]".contains(c));
    let file = t.split(['?', '#']).next().unwrap_or("").to_lowercase();
    let big = [".zip", ".exe", ".msi", ".mp4", ".mkv", ".mp3", ".iso", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".pdf"];
    (ok && !big.iter().any(|e| file.ends_with(e))).then_some(t)
}
fn entities(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.find(';').filter(|e| *e < 12);
        let made = end.and_then(|e| match &rest[1..e] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "ndash" => Some('–'),
            "mdash" => Some('—'),
            "rsquo" => Some('’'),
            "lsquo" => Some('‘'),
            n => n
                .strip_prefix("#x")
                .or_else(|| n.strip_prefix("#X"))
                .map(|h| u32::from_str_radix(h, 16).ok())
                .unwrap_or_else(|| n.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        });
        match (made, end) {
            (Some(c), Some(e)) => {
                out.push(c);
                rest = &rest[e + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
/// The name a web page gives itself, made safe to sit inside a link.
pub fn title_of(html: &str) -> Option<String> {
    let low = html.to_ascii_lowercase();
    let open = low.find("<title")?;
    let start = open + low[open..].find('>')? + 1;
    let end = start + low[start..].find("</title")?;
    let t = entities(&html[start..end])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(['[', '('], "(")
        .replace([']'], ")")
        .replace('|', "–");
    let t: String = t.chars().take(110).collect();
    (!t.trim().is_empty()).then(|| t.trim().to_string())
}
/// Asks the page for its name, off to one side. Nothing is sent but the request for the page.
fn fetch(url: &str) -> Option<String> {
    use std::{io::Read, os::windows::process::CommandExt};
    let curl = std::path::PathBuf::from(std::env::var_os("SystemRoot")?).join("System32/curl.exe");
    let mut child = std::process::Command::new(curl)
        .args(["-sL", "--max-time", "8", "--max-redirs", "5", "--compressed", "--proto", "=http,https", "--proto-redir", "=http,https"])
        .args(["-A", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Bowerbird", "--"])
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .ok()?;
    let mut page = vec![];
    // The name is near the top; the rest isn't read.
    let _ = child.stdout.take()?.take(600_000).read_to_end(&mut page);
    let _ = child.kill();
    let _ = child.wait();
    title_of(&String::from_utf8_lossy(&page))
}
pub fn name_later(url: &str, wake: std::sync::Arc<dyn Fn() + Send + Sync>, testing: bool) -> mpsc::Receiver<Option<String>> {
    let (send, got) = mpsc::channel();
    let url = url.to_string();
    if testing {
        let host = url.split('/').nth(2).unwrap_or("").to_string();
        let _ = send.send(Some(format!("Page at {host}")));
    } else {
        std::thread::spawn(move || {
            let _ = send.send(fetch(&url));
            wake();
        });
    }
    got
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mess_is_cleaned_away() {
        let t = "Sure! Here's the text:\r\n\r\n\r\n• First\u{a0}point[1]\r\n•   Second point\u{200b}\r\n\r\n\r\n\r\nThe industrial revolution changed how designers\r\nworked with machines.\r\n\r\nLet me know if you'd like more.";
        assert_eq!(clean(t), "- First point\n- Second point\n\nThe industrial revolution changed how designers worked with machines.");
        // Links, footnote-like names and lists are left alone.
        assert_eq!(clean("See [[Note 1]] and [2] items\n- a\n- b"), "See [[Note 1]] and [2] items\n- a\n- b");
        assert_eq!(clean("A short heading\nnext line"), "A short heading\nnext line");
    }
    #[test]
    fn names_are_read_from_pages() {
        assert_eq!(title_of("<html><head><TITLE>Tom &amp; Jerry | Home &#8211; x</title>").unwrap(), "Tom & Jerry – Home – x");
        assert_eq!(title_of("<title data-x=\"1\">\n  A [b]\n</title>").unwrap(), "A (b)");
        assert!(title_of("<p>no</p>").is_none());
        assert_eq!(lone_url(" https://a.com/x?y=1 "), Some("https://a.com/x?y=1"));
        assert!(lone_url("https://a.com/f.zip").is_none() && lone_url("see https://a.com").is_none() && lone_url("file:///c").is_none());
    }
}
