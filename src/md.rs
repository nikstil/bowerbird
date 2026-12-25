//! Reads Markdown the way Obsidian writes it, into a flat list of blocks that can be laid out under each other.
use crate::{
    field::units,
    gfx::{Align, Mark},
    vault::ext,
};
use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// A piece of text with everything that's special in it.
#[derive(Clone, Default, Debug)]
pub struct Text {
    pub text: String,
    pub marks: Vec<Mark>,
    /// From, to, and where it leads.
    pub links: Vec<(u32, u32, String)>,
    /// Parts with something behind them: 0 code, 1 highlight, 2 tag.
    pub backs: Vec<(u32, u32, u8)>,
}
impl Text {
    pub fn plain(s: &str) -> Text {
        Text { text: s.into(), ..Default::default() }
    }
}
#[derive(Clone, Debug)]
pub enum Block {
    Head(u8, Text),
    Para(Text),
    Item(Bullet, Text),
    Code(String, String),
    Table { head: Vec<Text>, rows: Vec<Vec<Text>>, align: Vec<Align> },
    Picture { to: String, width: Option<f32>, about: String },
    File(String),
    List(String),
    Rule,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Bullet {
    Dot,
    Number(u64),
    Box(bool),
    /// More text under an item.
    None,
}
#[derive(Clone, Debug)]
pub struct Piece {
    pub block: Block,
    pub line: usize,
    /// How deep in a list.
    pub deep: usize,
    /// How deep in a quote.
    pub quote: usize,
    /// The box of a callout this belongs to.
    pub callout: Option<usize>,
    /// Close to the one above, like list items.
    pub tight: bool,
}
#[derive(Clone, Debug)]
pub struct Callout {
    pub kind: String,
    pub title: Text,
}

/// Builds one text, with its marks.
#[derive(Default)]
struct Build {
    t: Text,
    bold: usize,
    italic: usize,
    strike: usize,
    high: Option<u32>,
    link: Vec<(u32, String)>,
}
impl Build {
    fn len(&self) -> u32 {
        units(&self.t.text)
    }
    fn add(&mut self, s: &str, code: bool) {
        if s.is_empty() {
            return;
        }
        let from = self.len();
        self.t.text.push_str(s);
        let to = self.len();
        let linked = !self.link.is_empty();
        if self.bold + self.italic + self.strike > 0 || linked || code {
            self.t.marks.push(Mark {
                from,
                to,
                bold: self.bold > 0,
                italic: self.italic > 0,
                strike: self.strike > 0,
                mono: code,
                ink: if linked {
                    1
                } else if code {
                    4
                } else {
                    0
                },
                ..Default::default()
            });
        }
        if code {
            self.t.backs.push((from, to, 0));
        }
    }
    /// Normal text: finds highlights, comments, tags and bare addresses in it.
    fn say(&mut self, s: &str) {
        crate::pattern!(SPECIAL, r"==|%%|https?://[^\s<>)\]]+|(?:^|[\s(])#[A-Za-z_][\w/-]*");
        if !self.link.is_empty() {
            return self.add(s, false);
        }
        let mut at = 0;
        for m in SPECIAL.find_iter(s) {
            let t = m.as_str();
            if m.start() < at {
                continue;
            }
            self.add(&s[at..m.start()], false);
            at = m.end();
            if t == "==" {
                match self.high.take() {
                    Some(f) => {
                        let to = self.len();
                        self.t.backs.push((f, to, 1));
                    }
                    None => self.high = Some(self.len()),
                }
            } else if t == "%%" {
                at = s[at..].find("%%").map_or(s.len(), |i| at + i + 2);
            } else if t.starts_with("http") {
                let u = t.trim_end_matches(['.', ',', ';', ':', '!', '?']);
                let from = self.len();
                let short = u.split("://").nth(1).unwrap_or(u).trim_start_matches("www.").trim_end_matches('/');
                let short: String =
                    if short.chars().count() > 48 { short.chars().take(46).collect::<String>() + "…" } else { short.into() };
                self.link.push((from, String::new()));
                self.add(&short, false);
                self.link.pop();
                let to = self.len();
                self.t.links.push((from, to, u.into()));
                self.add(&t[u.len()..], false);
            } else {
                let tag = t.trim_start_matches(|c: char| c != '#');
                self.add(&t[..t.len() - tag.len()], false);
                let from = self.len();
                self.t.text.push_str(&tag[1..]);
                let to = self.len();
                self.t.backs.push((from, to, 2));
            }
        }
        self.add(&s[at..], false);
    }
    fn done(&mut self) -> Text {
        let mut b = std::mem::take(self);
        if let Some(f) = b.high {
            let i = crate::field::byte_at(&b.t.text, f);
            b.t.text.insert_str(i, "==");
        }
        let n = b.t.text.trim_end().len();
        b.t.text.truncate(n);
        b.t
    }
}

/// text: the note without its properties. first: the line it starts on.
#[allow(unused_assignments)] // the last piece of a list resets what the next one would read
pub fn read(text: &str, first: usize) -> (Vec<Piece>, Vec<Callout>) {
    let o = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_WIKILINKS
        | Options::ENABLE_FOOTNOTES;
    let starts: Vec<usize> = std::iter::once(0).chain(text.match_indices('\n').map(|m| m.0 + 1)).collect();
    let line_of = |at: usize| first + starts.partition_point(|s| *s <= at) - 1;
    let (mut out, mut callouts): (Vec<Piece>, Vec<Callout>) = Default::default();
    let mut b = Build::default();
    let mut lists: Vec<Option<u64>> = vec![];
    let mut item: Option<(Bullet, usize)> = None;
    let mut fresh = false;
    let mut quotes: Vec<Option<usize>> = vec![];
    let mut quote_new = false;
    let mut code: Option<(String, String)> = None;
    let mut table: Option<(Vec<Align>, Vec<Vec<Text>>)> = None;
    let mut picture: Option<(String, usize)> = None;
    let mut line = first;
    let mut tight_from: Option<usize> = None;
    macro_rules! put {
        ($block:expr, $line:expr) => {{
            let deep = lists.len();
            let tight = tight_from.is_some() && deep > 0;
            out.push(Piece { block: $block, line: $line, deep, quote: quotes.len(), callout: quotes.iter().rev().find_map(|q| *q), tight });
            if deep > 0 {
                tight_from = Some(0);
            }
        }};
    }
    // Text that's waiting becomes a paragraph or the text of an item.
    macro_rules! flush {
        () => {{
            let mut t = b.done();
            if !t.text.is_empty() || (fresh && item.is_some()) {
                if quote_new {
                    quote_new = false;
                    crate::pattern!(CALL, r"^\[!([\w-]+)\][+-]?[ \t]*([^\n]*)\n?");
                    if let Some(m) = CALL.captures(&t.text) {
                        let (kind, title) = (m[1].to_lowercase(), m[2].to_string());
                        let cut = units(&m[0]);
                        let n = m[0].len();
                        callouts.push(Callout {
                            title: Text::plain(&if title.is_empty() { crate::base::capital(&kind) } else { title }),
                            kind,
                        });
                        *quotes.last_mut().unwrap() = Some(callouts.len() - 1);
                        t.text = t.text[n..].into();
                        let shift = |v: u32| v.saturating_sub(cut);
                        t.marks.retain(|m| m.to > cut);
                        for m in &mut t.marks {
                            m.from = shift(m.from);
                            m.to = shift(m.to);
                        }
                        t.links.retain(|l| l.1 > cut);
                        for l in &mut t.links {
                            l.0 = shift(l.0);
                            l.1 = shift(l.1);
                        }
                        t.backs.retain(|l| l.1 > cut);
                        for l in &mut t.backs {
                            l.0 = shift(l.0);
                            l.1 = shift(l.1);
                        }
                        put!(Block::Para(Text::default()), line);
                        if t.text.is_empty() {
                            continue;
                        }
                    }
                }
                if !lists.is_empty()
                    && let Some((m, l)) = &item
                {
                    let mark = if fresh { m.clone() } else { Bullet::None };
                    let l = *l;
                    put!(Block::Item(mark, t), l);
                    fresh = false;
                } else {
                    put!(Block::Para(t), line);
                }
            }
        }};
    }
    for (e, at) in Parser::new_ext(text, o).into_offset_iter() {
        match e {
            Event::Start(Tag::Paragraph) => line = line_of(at.start),
            Event::End(TagEnd::Paragraph) => flush!(),
            Event::Start(Tag::Heading { .. }) => {
                flush!();
                line = line_of(at.start);
                tight_from = None;
            }
            Event::End(TagEnd::Heading(l)) => {
                let t = b.done();
                let n = match l {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    _ => 6,
                };
                put!(Block::Head(n, t), line);
            }
            Event::Start(Tag::BlockQuote(_)) => {
                flush!();
                line = line_of(at.start);
                quotes.push(None);
                quote_new = true;
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                flush!();
                quotes.pop();
                quote_new = false;
            }
            Event::Start(Tag::List(n)) => {
                flush!();
                if lists.is_empty() {
                    tight_from = None;
                }
                lists.push(n);
            }
            Event::End(TagEnd::List(_)) => {
                flush!();
                lists.pop();
                if lists.is_empty() {
                    tight_from = None;
                    item = None;
                }
            }
            Event::Start(Tag::Item) => {
                flush!();
                let m = match lists.last_mut() {
                    Some(Some(n)) => {
                        *n += 1;
                        Bullet::Number(*n - 1)
                    }
                    _ => Bullet::Dot,
                };
                item = Some((m, line_of(at.start)));
                fresh = true;
            }
            Event::End(TagEnd::Item) => {
                flush!();
                fresh = false;
            }
            Event::TaskListMarker(on) => {
                if let Some(i) = &mut item {
                    i.0 = Bullet::Box(on);
                }
            }
            Event::Start(Tag::CodeBlock(k)) => {
                flush!();
                line = line_of(at.start);
                code = Some((
                    match k {
                        CodeBlockKind::Fenced(l) => l.to_string(),
                        _ => String::new(),
                    },
                    String::new(),
                ));
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((l, t)) = code.take() {
                    let t = t.trim_end_matches('\n').to_string();
                    if l == "query" {
                        put!(Block::List(t), line);
                    } else {
                        put!(Block::Code(l, t), line);
                    }
                }
            }
            Event::Start(Tag::Table(a)) => {
                flush!();
                line = line_of(at.start);
                table = Some((
                    a.into_iter()
                        .map(|a| match a {
                            Alignment::Right => Align::Right,
                            Alignment::Center => Align::Centre,
                            _ => Align::Left,
                        })
                        .collect(),
                    vec![],
                ));
            }
            Event::Start(Tag::TableHead | Tag::TableRow) => {
                if let Some(t) = &mut table {
                    t.1.push(vec![]);
                }
            }
            Event::End(TagEnd::TableCell) => {
                let x = b.done();
                if let Some(t) = &mut table {
                    t.1.last_mut().unwrap().push(x);
                }
            }
            Event::End(TagEnd::Table) => {
                if let Some((align, mut rows)) = table.take() {
                    let head = if rows.is_empty() { vec![] } else { rows.remove(0) };
                    put!(Block::Table { head, rows, align }, line);
                }
            }
            Event::Start(Tag::Strong) => b.bold += 1,
            Event::End(TagEnd::Strong) => b.bold = b.bold.saturating_sub(1),
            Event::Start(Tag::Emphasis) => b.italic += 1,
            Event::End(TagEnd::Emphasis) => b.italic = b.italic.saturating_sub(1),
            Event::Start(Tag::Strikethrough) => b.strike += 1,
            Event::End(TagEnd::Strikethrough) => b.strike = b.strike.saturating_sub(1),
            Event::Start(Tag::Link { dest_url, .. }) => {
                let from = b.len();
                b.link.push((from, dest_url.to_string()));
            }
            Event::End(TagEnd::Link) => {
                if let Some((from, to)) = b.link.pop() {
                    if b.len() == from {
                        b.link.push((from, String::new()));
                        b.add(&to.clone(), false);
                        b.link.pop();
                    }
                    let end = b.len();
                    b.t.links.push((from, end, to));
                }
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let to = dest_url.to_string();
                if table.is_none() {
                    flush!();
                }
                picture = Some((to, b.t.text.len()));
            }
            Event::End(TagEnd::Image) => {
                if let Some((to, from)) = picture.take() {
                    let about = b.t.text[from.min(b.t.text.len())..].to_string();
                    b.t.text.truncate(from);
                    let end = b.len();
                    b.t.marks.retain(|m| m.to <= end);
                    let clean = to.split('#').next().unwrap_or(&to);
                    let e = ext(clean);
                    let size = about.rsplit('|').next().and_then(|s| s.split('x').next().unwrap().trim().parse::<f32>().ok());
                    let web = clean.starts_with("http");
                    let about = if size.is_some() || about == to { String::new() } else { about };
                    let l = line_of(at.start);
                    if web || crate::vault::PICTURES.contains(&e.as_str()) {
                        put!(Block::Picture { to: clean.into(), width: size, about }, l);
                    } else if e == "base" {
                        put!(Block::List(format!("base:{clean}")), l);
                    } else {
                        put!(Block::File(to), l);
                    }
                }
            }
            Event::Text(t) => {
                if let Some(c) = &mut code {
                    c.1.push_str(&t);
                } else {
                    b.say(&t);
                }
            }
            Event::Code(t) => b.add(&t, true),
            Event::SoftBreak | Event::HardBreak => b.add("\n", false),
            Event::Rule => {
                flush!();
                put!(Block::Rule, line_of(at.start));
            }
            Event::InlineHtml(h) => {
                let l = h.to_lowercase();
                if l.starts_with("<br") {
                    b.add("\n", false);
                }
            }
            Event::Html(h) => {
                let l = h.trim();
                if !l.starts_with("<!--") && !l.is_empty() {
                    let bare = l.split('<').filter_map(|p| p.split_once('>').map(|x| x.1)).collect::<Vec<_>>().join("");
                    if !bare.trim().is_empty() {
                        b.add(bare.trim(), false);
                        flush!();
                    }
                }
            }
            Event::FootnoteReference(n) => {
                let s = format!("[{n}]");
                b.add(&s, false);
            }
            Event::Start(Tag::FootnoteDefinition(n)) => {
                flush!();
                line = line_of(at.start);
                b.add(&format!("[{n}] "), false);
            }
            _ => {}
        }
    }
    flush_end(&mut b, &mut out, line);
    (out, callouts)
}
fn flush_end(b: &mut Build, out: &mut Vec<Piece>, line: usize) {
    let t = b.done();
    if !t.text.is_empty() {
        out.push(Piece { block: Block::Para(t), line, deep: 0, quote: 0, callout: None, tight: false });
    }
}
