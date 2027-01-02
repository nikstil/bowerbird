//! Boards: a surface without edges for pictures, notes and thoughts.
//!
//! A board is a JSON Canvas file (`.canvas`, see jsoncanvas.org), so Obsidian and other programs open it too. Anything in
//! the file that this app doesn't know stays as it was.
use crate::{app::*, base::*, boxes::*, colours, gfx::*, pages::*, pics::*, sounds::Sound, ui::*, vault::*};
use serde_json::{Map, Value};
use std::collections::HashMap;

mod draw;
mod list;
mod page;
pub mod tidy;
mod work;

pub use page::BoardPage;

/// Where new boards go, and the pictures you put on them.
pub const FOLDER: &str = "Boards";
/// Where the board with this name is kept.
pub fn board_path(name: &str) -> String {
    format!("Files/{FOLDER}/{name}.canvas")
}

/// What something on a board is.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Text(String),
    /// A file of the vault, and the part of it that's meant, such as a heading.
    File(String, String),
    Link(String),
    /// A frame with a name, around other things.
    Frame(String),
    /// Something another program put there.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub what: What,
    pub at: R,
    /// "1" to "6", or a colour such as "#E07A5F". Empty for none.
    pub colour: String,
    rest: Map<String, Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}
pub const SIDES: [Side; 4] = [Side::Top, Side::Right, Side::Bottom, Side::Left];

/// A line from one thing to another.
#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub id: String,
    pub from: (String, Option<Side>),
    pub to: (String, Option<Side>),
    pub colour: String,
    pub label: String,
    /// Whether there's an arrow where it begins, and where it ends.
    pub arrows: (bool, bool),
    rest: Map<String, Value>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    /// From the lowest to the one on top.
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    rest: Map<String, Value>,
}

impl Side {
    fn read(t: &str) -> Option<Side> {
        Some(match t {
            "top" => Side::Top,
            "right" => Side::Right,
            "bottom" => Side::Bottom,
            "left" => Side::Left,
            _ => return None,
        })
    }
    fn word(self) -> &'static str {
        match self {
            Side::Top => "top",
            Side::Right => "right",
            Side::Bottom => "bottom",
            Side::Left => "left",
        }
    }
    /// The middle of this side of a box.
    pub fn of(self, b: R) -> (f32, f32) {
        match self {
            Side::Top => (b.cx(), b.y),
            Side::Right => (b.right(), b.cy()),
            Side::Bottom => (b.cx(), b.bottom()),
            Side::Left => (b.x, b.cy()),
        }
    }
    pub fn way(self) -> (f32, f32) {
        match self {
            Side::Top => (0.0, -1.0),
            Side::Right => (1.0, 0.0),
            Side::Bottom => (0.0, 1.0),
            Side::Left => (-1.0, 0.0),
        }
    }
    /// The sides where a line between two boxes looks best.
    pub fn between(a: R, b: R) -> (Side, Side) {
        let (dx, dy) = (b.cx() - a.cx(), b.cy() - a.cy());
        // How much room there is between them, sideways and up and down.
        let (gx, gy) = (dx.abs() - (a.w + b.w) / 2.0, dy.abs() - (a.h + b.h) / 2.0);
        if gx >= gy {
            if dx >= 0.0 { (Side::Right, Side::Left) } else { (Side::Left, Side::Right) }
        } else if dy >= 0.0 {
            (Side::Bottom, Side::Top)
        } else {
            (Side::Top, Side::Bottom)
        }
    }
}

/// A name nobody else has.
pub fn new_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNT: AtomicU64 = AtomicU64::new(0);
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    format!("{:016x}", id((t, COUNT.fetch_add(1, Ordering::Relaxed))))
}
fn word(m: &Map<String, Value>, k: &str) -> String {
    m.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}
fn set(m: &mut Map<String, Value>, k: &str, v: &str) {
    if v.is_empty() {
        m.remove(k);
    } else {
        m.insert(k.into(), v.into());
    }
}

impl Node {
    pub fn new(what: What, at: R) -> Node {
        Node { id: new_id(), what, at, colour: String::new(), rest: Map::new() }
    }
    fn read(v: Value) -> Option<Node> {
        let Value::Object(m) = v else { return None };
        let n = |k: &str| m.get(k).and_then(Value::as_f64).unwrap_or(0.0).clamp(-1e7, 1e7) as f32;
        let at = r(n("x"), n("y"), n("width").max(20.0), n("height").max(20.0));
        let what = match word(&m, "type").as_str() {
            "text" => What::Text(word(&m, "text")),
            "file" => What::File(word(&m, "file"), word(&m, "subpath")),
            "link" => What::Link(word(&m, "url")),
            "group" => What::Frame(word(&m, "label")),
            _ => What::Other,
        };
        Some(Node { id: word(&m, "id"), what, at, colour: word(&m, "color"), rest: m }).filter(|n| !n.id.is_empty())
    }
    fn value(&self) -> Value {
        let mut m = self.rest.clone();
        m.insert("id".into(), self.id.clone().into());
        let mut say = |kind: &str, l: &[(&str, &str)]| {
            m.insert("type".into(), kind.into());
            for (k, v) in l {
                m.insert((*k).into(), (*v).into());
            }
        };
        match &self.what {
            What::Text(t) => say("text", &[("text", t)]),
            What::File(f, part) if part.is_empty() => say("file", &[("file", f)]),
            What::File(f, part) => say("file", &[("file", f), ("subpath", part)]),
            What::Link(u) => say("link", &[("url", u)]),
            What::Frame(l) => say("group", &[("label", l)]),
            What::Other => {}
        }
        for (k, v) in [("x", self.at.x), ("y", self.at.y), ("width", self.at.w), ("height", self.at.h)] {
            m.insert(k.into(), (v.round() as i64).into());
        }
        set(&mut m, "color", &self.colour);
        Value::Object(m)
    }
    pub fn is_frame(&self) -> bool {
        matches!(self.what, What::Frame(_))
    }
    /// The path of the picture it shows.
    pub fn picture(&self) -> Option<&str> {
        match &self.what {
            What::File(p, _) if is_picture(p) => Some(p),
            _ => None,
        }
    }
    /// A card with nothing but a colour on it is a sample of that colour. There may be a name behind it.
    pub fn swatch(&self) -> Option<(colours::Rgb, String)> {
        let What::Text(t) = &self.what else { return None };
        let t = t.trim();
        let (code, name) = t.split_once(char::is_whitespace).unwrap_or((t, ""));
        if !code.starts_with('#') || name.contains('\n') && name.trim().contains('\n') || name.len() > 60 {
            return None;
        }
        Some((colours::parse(code)?, name.trim().to_string()))
    }
}
impl Edge {
    pub fn new(from: (String, Option<Side>), to: (String, Option<Side>)) -> Edge {
        Edge { id: new_id(), from, to, colour: String::new(), label: String::new(), arrows: (false, true), rest: Map::new() }
    }
    fn read(v: Value) -> Option<Edge> {
        let Value::Object(m) = v else { return None };
        let end = |n: &str, s: &str| (word(&m, n), Side::read(&word(&m, s)));
        let (from, to) = (end("fromNode", "fromSide"), end("toNode", "toSide"));
        let arrows = (word(&m, "fromEnd") == "arrow", word(&m, "toEnd") != "none");
        Some(Edge { id: word(&m, "id"), from, to, colour: word(&m, "color"), label: word(&m, "label"), arrows, rest: m })
            .filter(|e| !e.from.0.is_empty() && !e.to.0.is_empty())
    }
    fn value(&self) -> Value {
        let mut m = self.rest.clone();
        for (k, v) in
            [("id", &self.id), ("fromNode", &self.from.0), ("toNode", &self.to.0), ("color", &self.colour), ("label", &self.label)]
        {
            set(&mut m, k, v);
        }
        set(&mut m, "fromSide", self.from.1.map_or("", Side::word));
        set(&mut m, "toSide", self.to.1.map_or("", Side::word));
        set(&mut m, "fromEnd", if self.arrows.0 { "arrow" } else { "" });
        set(&mut m, "toEnd", if self.arrows.1 { "" } else { "none" });
        Value::Object(m)
    }
}
impl Board {
    pub fn read(text: &str) -> Option<Board> {
        if text.trim().is_empty() {
            return Some(Board::default());
        }
        let mut rest: Map<String, Value> = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        let mut list = |k: &str| match rest.remove(k) {
            Some(Value::Array(l)) => l,
            _ => vec![],
        };
        let (nodes, edges) = (list("nodes"), list("edges"));
        Some(Board {
            nodes: nodes.into_iter().filter_map(Node::read).collect(),
            edges: edges.into_iter().filter_map(Edge::read).collect(),
            rest,
        })
    }
    /// Written as Obsidian does it: each thing on a line of its own.
    pub fn write(&self) -> String {
        let lines = |l: Vec<Value>| l.iter().map(|v| format!("\t\t{v}")).collect::<Vec<_>>().join(",\n");
        let mut parts = vec![
            format!("\t\"nodes\":[\n{}\n\t]", lines(self.nodes.iter().map(Node::value).collect())),
            format!("\t\"edges\":[\n{}\n\t]", lines(self.edges.iter().map(Edge::value).collect())),
        ];
        parts.extend(self.rest.iter().map(|(k, v)| format!("\t{}:{v}", Value::from(k.as_str()))));
        format!("{{\n{}\n}}", parts.join(",\n"))
    }
    pub fn find(&self, id: &str) -> Option<usize> {
        self.nodes.iter().position(|n| n.id == id)
    }
    /// The space that some of it takes up, or all of it.
    pub fn space(&self, only: Option<&[String]>) -> Option<R> {
        let mut l = self.nodes.iter().filter(|n| only.is_none_or(|o| o.contains(&n.id))).map(|n| n.at);
        let first = l.next()?;
        Some(l.fold(first, around))
    }
    /// What lies in a frame: everything whose middle is inside it.
    pub fn inside(&self, frame: usize) -> Vec<usize> {
        let f = &self.nodes[frame];
        let size = |b: R| b.w * b.h;
        (0..self.nodes.len())
            .filter(|i| *i != frame)
            .filter(|i| {
                let b = self.nodes[*i].at;
                f.at.has(b.cx(), b.cy()) && (!self.nodes[*i].is_frame() || size(b) < size(f.at))
            })
            .collect()
    }
    /// The words on it, to search in.
    pub fn words(&self) -> String {
        let one = |n: &Node| match &n.what {
            What::Text(t) | What::Frame(t) | What::Link(t) => t.clone(),
            What::File(p, _) => stem(p).to_string(),
            What::Other => String::new(),
        };
        self.nodes.iter().map(one).collect::<Vec<_>>().join("\n")
    }
    /// Takes things away, and the lines that went to them.
    pub fn remove(&mut self, ids: &[String]) {
        self.nodes.retain(|n| !ids.contains(&n.id));
        self.edges.retain(|e| !ids.contains(&e.from.0) && !ids.contains(&e.to.0));
    }
}
/// A box around two others.
pub fn around(a: R, b: R) -> R {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    r(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}

/// The six colours of the file format, as paper: what they're called, and how they look here.
pub const PAPERS: [(&str, colours::Rgb); 6] = [
    ("Coral", [242, 139, 125]),
    ("Apricot", [246, 182, 108]),
    ("Yellow", [247, 220, 113]),
    ("Green", [145, 210, 159]),
    ("Blue", [136, 206, 226]),
    ("Violet", [186, 166, 243]),
];

pub fn paper(colour: &str) -> Option<colours::Rgb> {
    match colour.parse::<usize>() {
        Ok(n) if (1..=6).contains(&n) => Some(PAPERS[n - 1].1),
        _ => colours::parse(colour).filter(|_| colour.starts_with('#')),
    }
}

/// A board in the list: read again only when its file has changed.
pub struct Known {
    time: i64,
    size: u64,
    pub board: std::rc::Rc<Board>,
}
#[derive(Default)]
pub struct Boards {
    known: HashMap<String, Known>,
}

impl App {
    /// All boards in the vault, the newest first.
    pub fn board_list(&self) -> Vec<String> {
        let mut l: Vec<(i64, String)> =
            self.v.files.values().filter(|f| f.path.ends_with(".canvas")).map(|f| (f.time, f.path.clone())).collect();
        l.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| natural(&a.1, &b.1)));
        l.into_iter().map(|x| x.1).collect()
    }
    /// What's on a board.
    pub fn board_of(&mut self, path: &str) -> Option<std::rc::Rc<Board>> {
        let f = self.v.files.get(path)?;
        let (time, size) = (f.time, f.size);
        if let Some(k) = self.boards.known.get(path).filter(|k| (k.time, k.size) == (time, size)) {
            return Some(k.board.clone());
        }
        let text = std::fs::read_to_string(self.v.full(path)).ok()?;
        let board = std::rc::Rc::new(Board::read(&text)?);
        self.boards.known.insert(path.into(), Known { time, size, board: board.clone() });
        Some(board)
    }
    pub fn open_board(&mut self, path: &str) {
        let read = std::fs::read_to_string(self.v.full(path)).ok().and_then(|t| Board::read(&t).map(|b| (t, b)));
        match read {
            Some((text, board)) => {
                let view = BoardPage::new(path, text, board);
                // A board that's opened from another one lies on top of it.
                let other = self.with_view::<BoardPage, _>(|v, _| v.path != path).unwrap_or(false);
                if other { self.open(view) } else { self.page(view) }
            }
            None => self.toasts.problem(format!("“{}” can't be read as a board.", stem(path))),
        }
    }
    /// A new board with this on it. Returns where it is.
    pub fn new_board(&mut self, name: &str, board: &Board) -> Option<String> {
        let name: String = name.trim().chars().map(|c| if "\\/:*?\"<>|#^[]".contains(c) { '-' } else { c }).collect();
        let name = if name.is_empty() { "Board".to_string() } else { name };
        let mut path = board_path(&name);
        let mut n = 2;
        while self.v.files.keys().any(|k| k.eq_ignore_ascii_case(&path)) {
            path = board_path(&format!("{name} {n}"));
            n += 1;
        }
        match self.v.create(&path, board.write().as_bytes()) {
            Ok(()) => {
                self.edits += 1;
                self.s.add("boards");
                self.check_trophies();
                Some(path)
            }
            Err(e) => {
                self.toasts.problem(format!("The board couldn't be saved: {e}."));
                None
            }
        }
    }
    /// The board of a note. The first time it's made: the note, what it's linked with, and its pictures.
    pub fn board_for(&mut self, path: &str) {
        let place = board_path(stem(path));
        if self.v.has(&place) {
            return self.open_board(&place);
        }
        let mut l = vec![path.to_string()];
        for p in self.v.links_in(path).iter().chain(self.v.links_to(path)).chain(self.v.related_to(path).iter()) {
            if ext(p) == "md" && !self.v.is_index(p) && !l.contains(p) && l.len() < 24 {
                l.push(p.clone());
            }
        }
        let mut b = self.linked_board(&l);
        let mut pictures = Board {
            nodes: self.v.pictures_for(path).into_iter().take(16).map(|p| work::of_file(self, &p)).collect(),
            ..Default::default()
        };
        tidy::tidy(&mut pictures, &[]);
        if let (Some(a), Some(c)) = (b.space(None), pictures.space(None)) {
            for mut n in pictures.nodes {
                n.at = n.at.moved(a.cx() - c.cx(), a.bottom() + 60.0 - c.y);
                b.nodes.push(n);
            }
        }
        if let Some(p) = self.new_board(stem(path), &b) {
            self.renew_info();
            self.open_board(&p);
        }
    }
    /// The boards that show a note.
    pub fn boards_with(&mut self, path: &str) -> Vec<String> {
        let l = self.board_list();
        l.into_iter()
            .filter(|p| self.board_of(p).is_some_and(|b| b.nodes.iter().any(|n| matches!(&n.what, What::File(f, _) if f == path))))
            .take(6)
            .collect()
    }
    /// A card on the menu that opens a board.
    pub fn board_tile(&self, path: &str) -> crate::home::Card {
        let p = path.to_string();
        App::card(("board tile", path), (270.0, 170.0), crate::home::Face::Board { path: path.into() }, act(move |a| a.open_board(&p)))
    }
    /// How large a picture is, from the beginning of its file.
    pub fn shape_of(&self, path: &str) -> (f32, f32) {
        measure(&self.v.full(path)).map_or((400.0, 300.0), |(w, h)| (w as f32, h as f32))
    }
    /// All of your world on one board, with lines between what belongs together.
    pub fn world_board(&mut self) -> Board {
        let list: Vec<String> = self.v.notes_in("World").into_iter().filter(|p| self.v.kind_of(p).is_some()).collect();
        self.linked_board(&list)
    }
    /// Notes as cards, laid out so that those with links between them are close together.
    pub fn linked_board(&mut self, list: &[String]) -> Board {
        let mut b = Board::default();
        for p in list {
            let tall = self.v.cover_of(p).is_some();
            b.nodes.push(Node::new(What::File(p.clone(), String::new()), r(0.0, 0.0, 260.0, if tall { 240.0 } else { 130.0 })));
        }
        let place: std::collections::HashMap<&str, usize> = list.iter().enumerate().rev().map(|(i, p)| (p.as_str(), i)).collect();
        let mut had = std::collections::HashSet::new();
        for (i, p) in list.iter().enumerate() {
            for q in self.v.links_in(p) {
                if let Some(j) = place.get(q.as_str()).copied().filter(|j| *j != i) {
                    if had.insert((i.min(j), i.max(j))) {
                        let mut e = Edge::new((b.nodes[i].id.clone(), None), (b.nodes[j].id.clone(), None));
                        e.arrows = (false, false);
                        b.edges.push(e);
                    }
                }
            }
        }
        tidy::spread(&mut b);
        b
    }
    /// For tests: what's on the board that's open.
    pub fn board_said(&mut self) -> String {
        self.with_view::<BoardPage, _>(|v, a| v.said(a)).unwrap_or_else(|| "no board".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = r##"{
	"nodes":[
		{"id":"a1","type":"text","text":"# Hello\nthere","x":-125,"y":-60,"width":250,"height":60,"color":"3"},
		{"id":"b2","type":"file","file":"World/Places/Frostgate.md","subpath":"#Rumours","x":200,"y":0,"width":400,"height":400},
		{"id":"c3","type":"group","label":"All","background":"x.png","x":-200,"y":-100,"width":900,"height":600},
		{"id":"d4","type":"hologram","x":0,"y":0,"width":50,"height":50}
	],
	"edges":[
		{"id":"e1","fromNode":"a1","fromSide":"right","toNode":"b2","toSide":"left","toEnd":"none","label":"lives in"}
	],
	"metadata":{"version":"1.0"}
}"##;

    #[test]
    fn a_board_survives_reading_and_writing() {
        let b = Board::read(FILE).unwrap();
        assert_eq!(b.nodes.len(), 4);
        assert_eq!(b.nodes[0].at, r(-125.0, -60.0, 250.0, 60.0));
        assert_eq!(b.edges[0].arrows, (false, false));
        let again = Board::read(&b.write()).unwrap();
        assert_eq!(b, again);
        let text = b.write();
        for kept in ["hologram", "x.png", "\"metadata\":{\"version\":\"1.0\"}", "#Rumours", "\"toEnd\":\"none\"", "\"width\":250"] {
            assert!(text.contains(kept), "{kept} is gone");
        }
        assert!(Board::read("").unwrap().nodes.is_empty());
        assert!(Board::read("not a board").is_none());
    }
    #[test]
    fn frames_know_what_is_inside_and_samples_are_colours() {
        let b = Board::read(FILE).unwrap();
        assert_eq!(b.inside(2), vec![0, 1, 3]);
        let card = |t: &str| Node::new(What::Text(t.into()), R::default());
        assert_eq!(card("#E07A5F Terracotta").swatch(), Some(([224, 122, 95], "Terracotta".into())));
        assert!(card("# Hello").swatch().is_none() && card("#12").swatch().is_none());
    }
    #[test]
    fn lines_choose_the_sides_that_face_each_other() {
        let a = r(0.0, 0.0, 100.0, 50.0);
        assert_eq!(Side::between(a, r(300.0, 10.0, 100.0, 50.0)), (Side::Right, Side::Left));
        assert_eq!(Side::between(a, r(10.0, -200.0, 100.0, 50.0)), (Side::Top, Side::Bottom));
    }
}
