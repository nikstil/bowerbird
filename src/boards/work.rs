//! What you can do on a board: add things, colour, connect, copy, tidy, and take it out as a picture.
use super::{draw::*, page::*, *};
use crate::base::Within;
use std::sync::mpsc;

/// The most pictures that are added at once.
const MANY: usize = 80;

impl BoardPage {
    pub(super) fn tool(&mut self, a: &mut App, n: u32) {
        match n {
            0 => {
                let colour = self.one().map(|i| self.board.nodes[i].colour.clone()).unwrap_or_default();
                let at = self.free_spot(a, 250.0, 60.0);
                self.new_card(a, (at.0 + 125.0, at.1 + 26.0), &colour);
            }
            1 => {
                let l = a.choose_pictures("Which pictures?", true);
                if !l.is_empty() {
                    self.add_files(a, &l, None);
                }
            }
            2 => a.choose_board_notes(),
            3 => a.ask_board_link(),
            4 => self.frame(a),
            5 => self.find_colours(a),
            6 => self.tidy(a),
            7 => {
                self.fit(a);
                a.sound(Sound::Choose);
            }
            8 => self.step_back(a, true),
            9 => self.step_back(a, false),
            _ => {}
        }
    }
    /// The thing closest to the middle of the screen.
    pub(super) fn nearest_middle(&self, a: &App) -> Option<usize> {
        let (x, y) = self.lens(a).back(a.g.w / 2.0, a.g.h / 2.0);
        let l = self.board.nodes.iter().enumerate().filter(|(_, n)| !n.is_frame());
        l.min_by(|p, q| (p.1.at.cx() - x).hypot(p.1.at.cy() - y).total_cmp(&(q.1.at.cx() - x).hypot(q.1.at.cy() - y))).map(|x| x.0)
    }
    /// Room for something new: in the middle of the screen, or as close to it as nothing else is.
    fn free_spot(&self, a: &App, w: f32, h: f32) -> (f32, f32) {
        let (cx, cy) = self.lens(a).back(a.g.w / 2.0, a.g.h / 2.0);
        let free = |x: f32, y: f32| {
            let b = r(x - w / 2.0, y - h / 2.0, w, h).grow(16.0);
            !self.board.nodes.iter().any(|n| !n.is_frame() && n.at.meets(&b))
        };
        for ring in 0..40 {
            let d = ring as f32 * 70.0;
            for k in 0..(ring * 6).max(1) {
                let t = k as f32 / (ring * 6).max(1) as f32 * std::f32::consts::TAU;
                let (x, y) = (cx + d * t.cos() * 1.3, cy + d * t.sin());
                if free(x, y) {
                    return (x - w / 2.0, y - h / 2.0);
                }
            }
        }
        (cx - w / 2.0, cy - h / 2.0)
    }
    fn folder(&self) -> String {
        format!("{FOLDER}/{}", stem(&self.path))
    }
    /// Puts new things on the board, tidied and around a point, and chooses them.
    pub(super) fn add_nodes(&mut self, a: &mut App, l: Vec<Node>, at: Option<(f32, f32)>) {
        if l.is_empty() {
            return;
        }
        self.stop_typing(a);
        self.mark();
        let mut b = Board { nodes: l, ..Default::default() };
        if b.nodes.len() > 1 && b.nodes.iter().all(|n| n.at.x == 0.0 && n.at.y == 0.0) {
            tidy::tidy(&mut b, &[]);
        }
        let space = b.space(None).unwrap();
        let (x, y) = match at {
            Some((x, y)) => (x - space.w / 2.0, y - space.h / 2.0),
            None => self.free_spot(a, space.w, space.h),
        };
        self.on = b.nodes.iter().map(|n| n.id.clone()).collect();
        self.line = None;
        self.from_t = a.t;
        for mut n in b.nodes {
            n.at = n.at.moved(x - space.x, y - space.y);
            // They grow out of their middle.
            self.from.insert(n.id.clone(), n.at.zoomed(0.55));
            self.board.nodes.push(n);
        }
        let space = self.board.space(Some(&self.on)).unwrap();
        self.show_all(a, space.grow(24.0));
        a.sound(Sound::Popup);
        self.touch(a);
    }
    /// Files, web links and text, dropped or chosen.
    pub(super) fn add_files(&mut self, a: &mut App, paths: &[String], at: Option<(f32, f32)>) {
        let mut l: Vec<Node> = vec![];
        let mut files: Vec<String> = vec![];
        for p in paths {
            if let Some(t) = p.strip_prefix("text:") {
                l.push(of_text(a, t));
                continue;
            }
            let path = std::path::Path::new(p);
            if path.is_dir() {
                let mut inside: Vec<String> = std::fs::read_dir(path)
                    .into_iter()
                    .flatten()
                    .flatten()
                    .map(|e| e.path().to_string_lossy().into_owned())
                    .filter(|f| is_picture(&f.replace('\\', "/")))
                    .collect();
                inside.sort_by(|a, b| natural(a, b));
                files.extend(inside);
            } else {
                files.push(p.clone());
            }
        }
        let more = files.len().saturating_sub(MANY);
        let folder = self.folder();
        files.truncate(MANY);
        // Much to copy, such as a film: on the side, and the cards come when it's there.
        let much =
            |f: &String| if std::path::Path::new(f).starts_with(&a.v.root) { 0 } else { std::fs::metadata(f).map_or(0, |m| m.len()) };
        if !a.testing && files.iter().map(much).sum::<u64>() > 24_000_000 {
            let (coming, root, to) = (a.data.join("coming"), a.v.root.clone(), paths.to_vec());
            a.toasts.plain("Copying them in…");
            return a.in_background(move || {
                let _ = std::fs::create_dir_all(&coming);
                let mut got: HashMap<String, std::path::PathBuf> = HashMap::new();
                for (i, f) in files.iter().enumerate().filter(|(_, f)| !std::path::Path::new(f).starts_with(&root)) {
                    let part = coming.join(format!("{}-{i}", std::process::id()));
                    if std::fs::copy(f, &part).is_ok() {
                        got.insert(f.clone(), part);
                    }
                }
                Box::new(move |a: &mut App| {
                    a.brought = got;
                    if a.with_view::<BoardPage, _>(|v, a| v.add_files(a, &to, at)).is_none() {
                        a.toasts.plain("The board was closed before they were copied, so they aren't on it.");
                    }
                    for p in std::mem::take(&mut a.brought).into_values() {
                        let _ = std::fs::remove_file(p);
                    }
                })
            });
        }
        for f in files {
            let slashed = f.replace('\\', "/");
            let mine = std::path::Path::new(&f).starts_with(&a.v.root);
            let known =
                is_picture(&slashed) || ["pdf", "md", "canvas"].contains(&ext(&slashed).as_str()) || crate::media::is_film(&slashed);
            if !known && !mine {
                // Something else on this computer: a card that leads to it.
                l.push(Node::new(What::Link(format!("file:///{slashed}")), r(0.0, 0.0, 260.0, 90.0)));
                continue;
            }
            if let Some(p) = a.copy_in(&f, &folder) {
                l.push(of_file(a, &p));
            }
        }
        a.v.refresh();
        if more > 0 {
            a.toasts.plain(format!("{more} pictures were left out: {MANY} at once is the most."));
        }
        self.add_nodes(a, l, at);
    }

    /* ---------- Colours, frames, lines ---------- */

    pub(super) fn colour(&mut self, a: &mut App, colour: &str) {
        self.mark();
        if let Some(l) = &self.line {
            for e in self.board.edges.iter_mut().filter(|e| e.id == *l) {
                e.colour = colour.into();
            }
        }
        for n in self.board.nodes.iter_mut().filter(|n| self.on.contains(&n.id)) {
            n.colour = colour.into();
        }
        a.sound(Sound::Choose);
        self.touch(a);
    }
    /// A frame around what's chosen, or an empty one.
    fn frame(&mut self, a: &mut App) {
        self.stop_typing(a);
        let at = match self.board.space(Some(&self.on)).filter(|_| !self.on.is_empty()) {
            Some(b) => b.grow(24.0),
            None => {
                let (x, y) = self.free_spot(a, 620.0, 400.0);
                r(x, y, 620.0, 400.0)
            }
        };
        self.mark();
        let n = Node::new(What::Frame(String::new()), at);
        self.on = vec![n.id.clone()];
        self.board.nodes.insert(0, n);
        a.sound(Sound::Popup);
        self.touch(a);
        self.bring(a, at.grow(30.0));
        self.name_frame(a, 0);
    }
    pub(super) fn name_frame(&mut self, a: &mut App, i: usize) {
        let What::Frame(label) = self.board.nodes[i].what.clone() else { return };
        let id_ = self.board.nodes[i].id.clone();
        a.open(Form::new("frame", "What's in this frame?", "Done").icon("frame").fill("Its name", &label, 1).all_chosen().save(
            move |a, f| {
                let t = f.text(0).trim().to_string();
                a.with_view::<BoardPage, _>(|v, a| {
                    if let Some(i) = v.board.find(&id_) {
                        v.mark();
                        v.board.nodes[i].what = What::Frame(t);
                        v.touch(a);
                    }
                });
                a.sound(Sound::Saved);
                Ok(())
            },
        ));
    }
    pub(super) fn name_line(&mut self, a: &mut App) {
        let Some(e) = self.board.edges.iter().find(|e| Some(&e.id) == self.line.as_ref()) else { return };
        let (id_, label) = (e.id.clone(), e.label.clone());
        a.open(
            Form::new("line", "What does this line say?", "Done")
                .icon("spline")
                .fill("Such as “leads to” or “sister of”", &label, 1)
                .all_chosen()
                .save(move |a, f| {
                    let t = f.text(0).trim().to_string();
                    a.with_view::<BoardPage, _>(|v, a| {
                        v.mark();
                        for e in v.board.edges.iter_mut().filter(|e| e.id == id_) {
                            e.label = t.clone();
                        }
                        v.touch(a);
                    });
                    a.sound(Sound::Saved);
                    Ok(())
                }),
        );
    }
    fn tidy(&mut self, a: &mut App) {
        self.stop_typing(a);
        if self.board.nodes.len() < 2 {
            return a.sound(Sound::End);
        }
        self.mark();
        self.glide_from(a);
        let only = if self.on.len() > 1 { self.on.clone() } else { vec![] };
        tidy::tidy(&mut self.board, &only);
        self.from_t = a.t;
        a.sound(Sound::Page);
        self.touch(a);
        if only.is_empty() {
            self.fit(a);
        }
    }

    /* ---------- Copying ---------- */

    /// What's chosen, as a small board of its own, with the lines in between.
    fn part(&self) -> Board {
        let nodes: Vec<Node> = self.board.nodes.iter().filter(|n| self.on.contains(&n.id)).cloned().collect();
        let edges = self.board.edges.iter().filter(|e| self.on.contains(&e.from.0) && self.on.contains(&e.to.0)).cloned().collect();
        Board { nodes, edges, ..Default::default() }
    }
    pub(super) fn copy(&mut self, a: &mut App) {
        let b = self.part();
        if b.nodes.is_empty() {
            return a.sound(Sound::End);
        }
        let said = if b.nodes.len() == 1 { "it".to_string() } else { amount(b.nodes.len(), "thing") };
        let text = match b.nodes.as_slice() {
            [Node { what: What::Text(t) | What::Link(t), .. }] => t.clone(),
            _ => b.write(),
        };
        a.copy_text(&text, &said);
    }
    /// Puts copies of some things on the board, with new names.
    fn put_part(&mut self, a: &mut App, b: Board, dx: f32, dy: f32) {
        self.mark();
        let mut names: HashMap<String, String> = HashMap::new();
        self.on.clear();
        self.line = None;
        self.from_t = a.t;
        for mut n in b.nodes {
            let id_ = new_id();
            names.insert(std::mem::replace(&mut n.id, id_.clone()), id_.clone());
            self.from.insert(id_.clone(), n.at);
            n.at = n.at.moved(dx, dy);
            self.on.push(id_);
            if n.is_frame() { self.board.nodes.insert(0, n) } else { self.board.nodes.push(n) }
        }
        for mut e in b.edges {
            if let (Some(f), Some(t)) = (names.get(&e.from.0), names.get(&e.to.0)) {
                (e.id, e.from.0, e.to.0) = (new_id(), f.clone(), t.clone());
                self.board.edges.push(e);
            }
        }
        a.sound(Sound::Popup);
        self.touch(a);
        if let Some(space) = self.board.space(Some(&self.on)) {
            self.bring(a, space.grow(20.0));
        }
    }
    pub(super) fn double(&mut self, a: &mut App) {
        let b = self.part();
        if b.nodes.is_empty() {
            return a.sound(Sound::End);
        }
        self.put_part(a, b, 28.0, 28.0);
    }
    pub(super) fn paste(&mut self, a: &mut App) {
        let at = if a.ui.keys { None } else { Some(self.lens(a).back(a.ui.mouse().0, a.ui.mouse().1)) };
        if let Some(png) = a.os.paste_picture() {
            let folder = self.folder();
            if let Some(p) = a.put_in(&png, "Pasted.png", &folder) {
                a.v.refresh();
                let n = of_file(a, &p);
                self.add_nodes(a, vec![n], at);
            }
            return;
        }
        let t = a.os.paste();
        if t.trim().is_empty() {
            return a.sound(Sound::End);
        }
        // Copied from a board, here or in Obsidian.
        if t.trim_start().starts_with('{')
            && let Some(b) = Board::read(&t).filter(|b| !b.nodes.is_empty())
        {
            let space = b.space(None).unwrap();
            let (x, y) = at.map_or_else(|| self.free_spot(a, space.w, space.h), |(x, y)| (x - space.w / 2.0, y - space.h / 2.0));
            return self.put_part(a, b, x - space.x, y - space.y);
        }
        let n = of_text(a, t.trim());
        self.add_nodes(a, vec![n], at);
    }

    /* ---------- What there is to choose ---------- */

    pub(super) fn node_options(&mut self, a: &mut App) {
        let me = |f: fn(&mut BoardPage, &mut App)| {
            move |a: &mut App| {
                a.with_view::<BoardPage, _>(f);
            }
        };
        let spot = self.spot_of_chosen(a);
        let one = self.one();
        let title = match one.map(|i| &self.board.nodes[i].what) {
            Some(What::File(p, _)) => stem(p).to_string(),
            Some(What::Frame(t)) if !t.is_empty() => t.clone(),
            Some(_) => "This one".into(),
            None => amount(self.on.len(), "thing"),
        };
        let mut o = Options::new(&title, spot);
        if let Some(i) = one {
            let what = self.board.nodes[i].what.clone();
            let (icon, label) = match &what {
                What::Text(_) => ("pen-line", "Write in it"),
                What::Frame(_) => ("pen-line", "Rename…"),
                What::File(p, _) if is_picture(p) => ("maximize", "Look at it"),
                _ => ("arrow-right", "Open"),
            };
            o.add(icon, label, me(|v, a| v.press(a, 1)));
            if let What::File(p, _) = &what
                && is_picture(p)
            {
                let p = p.clone();
                let q = p.clone();
                o.add("palette", "Its colours", move |a| a.open_colours(Some(&q)));
                o.add("pin", "Keep it above other programs", move |a| a.keep_on_top(vec![p.clone()], 0));
            }
            if !matches!(what, What::Frame(_)) {
                o.add(
                    "arrow-right",
                    "Add the next card",
                    me(|v, a| {
                        if let Some(i) = v.one() {
                            v.next_card(a, i, Side::Right)
                        }
                    }),
                );
                o.add(
                    "spline",
                    "Connect it with…",
                    me(|v, a| {
                        v.linking = v.on.first().cloned();
                        a.sound(Sound::Choose);
                        a.toasts.plain("Now choose the other one.");
                    }),
                );
            }
        }
        o.add("palette", "Colour…", me(|v, a| v.colour_options(a)));
        if self.on.len() > 1 {
            o.add("layout-grid", "Tidy these up", me(|v, a| v.tool(a, 6)));
            o.add("frame", "Put a frame around them", me(|v, a| v.tool(a, 4)));
        }
        o.add("copy-plus", "Double it", me(|v, a| v.double(a)));
        if one.is_some_and(|i| !self.board.nodes[i].is_frame()) {
            o.add(
                "bring-to-front",
                "Bring it to the front",
                me(|v, a| {
                    if let Some(i) = v.one() {
                        v.mark();
                        let n = v.board.nodes.remove(i);
                        v.board.nodes.push(n);
                        a.sound(Sound::Choose);
                        v.touch(a);
                    }
                }),
            );
            o.add(
                "send-to-back",
                "Send it to the back",
                me(|v, a| {
                    if let Some(i) = v.one() {
                        v.mark();
                        let n = v.board.nodes.remove(i);
                        v.board.nodes.insert(0, n);
                        a.sound(Sound::Choose);
                        v.touch(a);
                    }
                }),
            );
        }
        o.gap();
        o.add(
            "trash-2",
            if self.on.len() > 1 { "Take them off the board" } else { "Take it off the board" },
            me(|v, a| v.remove_chosen(a)),
        );
        a.open(o);
    }
    pub(super) fn line_options(&mut self, a: &mut App) {
        let me = |f: fn(&mut BoardPage, &mut App)| {
            move |a: &mut App| {
                a.with_view::<BoardPage, _>(f);
            }
        };
        let arrows = self.board.edges.iter().find(|e| Some(&e.id) == self.line.as_ref()).map_or((false, true), |e| e.arrows);
        let mut o = Options::new("This line", r(a.g.w / 2.0 - 40.0, a.g.h * 0.4, 80.0, 10.0));
        o.add("pen-line", "What it says…", me(|v, a| v.name_line(a)));
        o.add("palette", "Colour…", me(|v, a| v.colour_options(a)));
        fn set(v: &mut BoardPage, a: &mut App, arrows: (bool, bool)) {
            v.mark();
            let l = v.line.clone();
            for e in v.board.edges.iter_mut().filter(|e| Some(&e.id) == l.as_ref()) {
                e.arrows = arrows;
            }
            a.sound(Sound::Choose);
            v.touch(a);
        }
        for (label, icon, to, f) in [
            ("Arrow at its end", "arrow-right", (false, true), (|v, a| set(v, a, (false, true))) as fn(&mut BoardPage, &mut App)),
            ("Arrows at both ends", "arrow-left-right", (true, true), |v, a| set(v, a, (true, true))),
            ("No arrows", "minus", (false, false), |v, a| set(v, a, (false, false))),
        ] {
            o.add(if arrows == to { "check" } else { icon }, label, me(f));
        }
        o.gap();
        o.add("trash-2", "Take it away", me(|v, a| v.remove_chosen(a)));
        a.open(o);
    }
    fn colour_options(&mut self, a: &mut App) {
        let spot = self.spot_of_chosen(a);
        let mut o = Options::new("Colour", spot);
        for i in 0..=6usize {
            let label = if i == 0 { "None" } else { PAPERS[i - 1].0 };
            o.add(if i == 0 { "ban" } else { "circle" }, label, move |a| {
                a.with_view::<BoardPage, _>(|v, a| v.colour(a, &if i == 0 { String::new() } else { i.to_string() }));
            });
        }
        a.open(o);
    }
    fn spot_of_chosen(&self, a: &App) -> R {
        if !a.ui.keys {
            return r(a.ui.mouse().0, a.ui.mouse().1 - 6.0, 1.0, 1.0);
        }
        match self.board.space(Some(&self.on)) {
            Some(b) if !self.on.is_empty() => {
                let b = self.lens(a).on(b);
                r(b.cx() - 60.0 * a.u, b.cy(), 120.0 * a.u, 10.0)
            }
            _ => r(a.g.w / 2.0 - 40.0, a.g.h * 0.4, 80.0, 10.0),
        }
    }
    pub(super) fn board_options(&mut self, a: &mut App) {
        let me = |f: fn(&mut BoardPage, &mut App)| {
            move |a: &mut App| {
                a.with_view::<BoardPage, _>(f);
            }
        };
        let at = if a.ui.keys { r(a.g.w / 2.0 - 40.0, a.g.h * 0.24, 80.0, 10.0) } else { r(a.ui.mouse().0, a.ui.mouse().1, 1.0, 1.0) };
        let mut o = Options::new(stem(&self.path), at);
        o.add("type", "Write a card", me(|v, a| v.tool(a, 0)));
        o.add("image-plus", "Add pictures…", me(|v, a| v.tool(a, 1)));
        o.add("file-text", "Add notes…", me(|v, a| v.tool(a, 2)));
        o.add("globe", "Add a link…", me(|v, a| v.tool(a, 3)));
        o.add("clipboard-paste", "Paste", me(|v, a| v.paste(a)));
        o.gap();
        o.add("layout-grid", "Tidy up", me(|v, a| v.tool(a, 6)));
        o.add("palette", "Find the colours of its pictures", me(|v, a| v.tool(a, 5)));
        o.add("presentation", "Show it", me(|v, a| v.begin_show(a)));
        o.gap();
        o.add(
            "image-down",
            "Save it as a picture",
            me(|v, a| {
                v.save(a);
                a.board_picture_out(v.path.clone(), false)
            }),
        );
        o.add(
            "copy",
            "Copy it as a picture",
            me(|v, a| {
                v.save(a);
                a.board_picture_out(v.path.clone(), true)
            }),
        );
        let p = self.path.clone();
        o.add("pen-line", "Rename…", move |a| a.rename(&p));
        a.open(o);
    }

    /* ---------- The colours of its pictures ---------- */

    /// Looks for the colours of the chosen pictures, or of all of them, and puts samples below.
    fn find_colours(&mut self, a: &mut App) {
        let chosen = self.on.len() > 1 || self.one().is_some_and(|i| self.board.nodes[i].picture().is_some());
        let l: Vec<(R, Src)> = self
            .board
            .nodes
            .iter()
            .filter(|n| !chosen || self.on.contains(&n.id))
            .filter_map(|n| Some((n.at, a.file_src(n.picture()?))))
            .take(24)
            .collect();
        if l.is_empty() {
            a.toasts.plain("There are no pictures here to take colours from yet.");
            return a.sound(Sound::End);
        }
        let space = l.iter().map(|x| x.0).reduce(around).unwrap();
        let (tx, rx) = mpsc::channel();
        let wake = a.wake.clone();
        let srcs: Vec<Src> = l.into_iter().map(|x| x.1).collect();
        std::thread::spawn(move || {
            let _ = tx.send(together(&srcs).map(|p| colours::Seen::of(p).palette(6)));
            wake();
        });
        let path = self.path.clone();
        a.busy_with.push(Box::new(move |a| {
            let l = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(Some(l)) => l,
                _ => return false,
            };
            a.with_view::<BoardPage, _>(|v, a| {
                if v.path != path {
                    return;
                }
                let n = l.len() as f32;
                let gap = 14.0;
                let w = ((space.w - gap * (n - 1.0)) / n).within(96.0, 170.0);
                let mut at = r(space.x, space.bottom() + 40.0, w, w * 0.92);
                while v.board.nodes.iter().any(|n| !n.is_frame() && n.at.meets(&r(at.x, at.y, (w + gap) * l.len() as f32, at.h))) {
                    at.y += 40.0;
                }
                let nodes: Vec<Node> = l
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        Node::new(What::Text(format!("{} {}", colours::hex(s.c), colours::name(s.c))), at.moved(i as f32 * (w + gap), 0.0))
                    })
                    .collect();
                let all = nodes.iter().map(|n| n.at).reduce(around).unwrap();
                v.add_nodes(a, nodes, Some((all.cx(), all.cy())));
            });
            false
        }));
    }
}
/// Several pictures as one, each as large as the others, to find colours that hold them together.
fn together(l: &[Src]) -> Option<Px> {
    let parts: Vec<Px> = l.iter().filter_map(|s| crate::pics::pixels(s, 150)).collect();
    let (w, h) = (parts.iter().map(|p| p.w).max()?, parts.iter().map(|p| p.h).sum::<u32>());
    let mut px = vec![0u8; (w * h * 4) as usize];
    let mut y = 0;
    for p in &parts {
        for row in 0..p.h {
            let (from, to) = ((row * p.w * 4) as usize, ((y + row) * w * 4) as usize);
            let n = (p.w * 4) as usize;
            px[to..to + n].copy_from_slice(&p.px[from..from + n]);
        }
        y += p.h;
    }
    Some(Px { px, w, h })
}
/// A card for some text, or for a web address.
fn of_text(a: &App, t: &str) -> Node {
    let t = t.trim();
    let web = (t.starts_with("http://") || t.starts_with("https://")) && !t.contains(char::is_whitespace);
    if web {
        return Node::new(What::Link(t.into()), r(0.0, 0.0, 280.0, 100.0));
    }
    let w = if t.chars().count() > 260 { 380.0 } else { 260.0 };
    let mut n = Node::new(What::Text(t.into()), r(0.0, 0.0, w, a.card_height(t, w)));
    if n.swatch().is_some() {
        n.at = r(0.0, 0.0, 150.0, 138.0);
    }
    n
}
/// A card for a file of the vault.
pub(super) fn of_file(a: &App, p: &str) -> Node {
    let (w, h) = if is_picture(p) {
        let (w, h) = a.shape_of(p);
        // About as large as the others, whatever its shape.
        let k = (90_000.0 / (w * h).max(1.0)).sqrt();
        ((w * k).within(60.0, 900.0), (h * k).within(60.0, 900.0))
    } else if ext(p) == "md" {
        (260.0, if a.v.cover_of(p).is_some() { 240.0 } else { 130.0 })
    } else if crate::media::is_film(p) {
        (320.0, 180.0)
    } else {
        (240.0, 120.0)
    };
    Node::new(What::File(p.into(), String::new()), r(0.0, 0.0, w, h))
}

impl App {
    /// Notes to put on the board that's open, each with a switch.
    pub(super) fn choose_board_notes(&mut self) {
        self.open(
            Chooser::new("board notes", "Which notes?", 960.0, (296.0, 64.0), |a, find| {
                let words = fold(find);
                let on: Vec<String> = a
                    .with_view::<BoardPage, _>(|v, _| {
                        v.board
                            .nodes
                            .iter()
                            .filter_map(|n| match &n.what {
                                What::File(p, _) => Some(p.clone()),
                                _ => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let l: Vec<String> =
                    a.facts.recent.iter().filter(|p| words.is_empty() || fold(stem(p)).contains(&words)).take(60).cloned().collect();
                l.into_iter()
                    .map(|p| {
                        let is = on.contains(&p);
                        let i = a.note_item(&p);
                        let icon = a.v.kind_of(&p).map_or("file-text", |k| k.icon);
                        Cell {
                            key: id(("board note", &p)),
                            title: i.title,
                            about: i.section,
                            icon,
                            on: Some(is),
                            act: act(move |a| {
                                a.with_view::<BoardPage, _>(|v, a| {
                                    if is {
                                        let l: Vec<String> = v
                                            .board
                                            .nodes
                                            .iter()
                                            .filter(|n| matches!(&n.what, What::File(q, _) if *q == p))
                                            .map(|n| n.id.clone())
                                            .collect();
                                        v.mark();
                                        v.board.remove(&l);
                                        a.sound(Sound::Untick);
                                        v.touch(a);
                                    } else {
                                        let n = of_file(a, &p);
                                        v.add_nodes(a, vec![n], None);
                                    }
                                });
                            }),
                            ..Default::default()
                        }
                    })
                    .collect()
            })
            .filter("Search your notes"),
        );
    }
    pub(super) fn ask_board_link(&mut self) {
        let clip = self.os.paste();
        let clip = clip.trim();
        let web = clip.starts_with("http") && !clip.contains(char::is_whitespace) && clip.len() < 400;
        self.open(Form::new("board link", "Which page?", "Add it").icon("globe").fill("https://", if web { clip } else { "" }, 1).save(
            |a, f| {
                let t = f.text(0).trim().to_string();
                if t.is_empty() {
                    return Err("Type or paste the address first.".into());
                }
                let t = if t.contains("://") { t } else { format!("https://{t}") };
                a.with_view::<BoardPage, _>(|v, a| v.add_nodes(a, vec![Node::new(What::Link(t), r(0.0, 0.0, 280.0, 100.0))], None));
                Ok(())
            },
        ));
    }
    /// Opens something from a board. Pictures can be browsed: the next one is the next on the board.
    pub(super) fn open_on_board(&mut self, p: &str, part: &str, board: &Board) {
        if is_picture(p) {
            let all: Vec<usize> = (0..board.nodes.len()).filter(|i| board.nodes[*i].picture().is_some()).collect();
            let list: Vec<String> = tidy::in_order(board, &all)
                .into_iter()
                .filter_map(|i| board.nodes[i].picture().map(String::from))
                .filter(|p| self.v.has(p))
                .collect();
            return self.show_list(list, p);
        }
        match ext(p).as_str() {
            "canvas" => self.open_board(p),
            "md" => {
                let want = fold(part.rsplit('#').next().unwrap_or(""));
                let line = if want.is_empty() {
                    None
                } else {
                    self.v
                        .note(p)
                        .and_then(|n| n.lines().position(|l| l.starts_with('#') && fold(l.trim_start_matches('#').trim()) == want))
                };
                self.open_note(p, line);
            }
            _ => self.show_file(p),
        }
    }
    pub(super) fn open_address(&mut self, u: &str) {
        self.open_target(u);
    }
    /// Whether all pictures of a board are there, in the size they're needed in.
    fn board_ready(&mut self, b: &Board, s: f32) -> bool {
        let mut there = true;
        for n in &b.nodes {
            let What::File(p, _) = &n.what else { continue };
            let (p, w, h) = if is_picture(p) {
                (p.clone(), n.at.w * s, n.at.h * s)
            } else if let Some(c) = self.v.cover_of(p) {
                (c, n.at.w * s, n.at.w * s * 0.72)
            } else {
                continue;
            };
            if !self.v.has(&p) {
                continue;
            }
            let src = self.file_src(&p);
            there &= self.board_picture(&src, w, h, false).1;
        }
        there
    }
    /// The whole board as a picture: in a file, or on the clipboard.
    pub fn board_picture_out(&mut self, path: String, copy: bool) {
        let Some(b) = self.board_of(&path).filter(|b| !b.nodes.is_empty()) else { return self.sound(Sound::End) };
        let space = b.space(None).unwrap().grow(60.0);
        let s = (7000.0 / space.w).min(5200.0 / space.h).min(2.0);
        let (w, h) = ((space.w * s).round().max(1.0) as u32, (space.h * s).round().max(1.0) as u32);
        let lens = Lens { x: -space.x * s, y: -space.y * s, s };
        let begun = self.t;
        let mut packing: Option<mpsc::Receiver<Option<Vec<u8>>>> = None;
        self.toasts.plain("Making the picture…");
        self.busy_with.push(Box::new(move |a| {
            if let Some(rx) = &packing {
                let png = match rx.try_recv() {
                    Err(mpsc::TryRecvError::Empty) => return true,
                    Ok(Some(p)) => p,
                    _ => {
                        a.toasts.problem("The picture couldn't be made.");
                        return false;
                    }
                };
                a.toasts.hurry(a.t);
                if copy {
                    a.copy_png(png, |a, ok| {
                        a.sound(if ok { Sound::Saved } else { Sound::Problem });
                        if ok {
                            a.toasts.with("copy", "The board is on the clipboard, as a picture.", Act::None)
                        } else {
                            a.toasts.problem("Another program is using the clipboard. Try again.")
                        }
                    });
                } else if let Some(p) = a.put_in(&png, &format!("{}.png", stem(&path)), FOLDER) {
                    a.v.refresh();
                    let full = a.v.full(&p);
                    a.os.reveal(&full);
                    a.sound(Sound::Saved);
                    a.toasts.with("image-down", format!("Saved: {w} by {h} pixels."), Act::None);
                }
                return false;
            }
            // First all of its pictures have to be there.
            if !a.board_ready(&b, s) && a.t - begun < 15.0 {
                return true;
            }
            let ground = [0.043, 0.055, 0.082, 1.0];
            let Ok(t) = a.g.paint_begin(w, h, ground) else {
                a.toasts.problem("The picture couldn't be made.");
                return false;
            };
            a.draw_board(&b, lens, &Dress { view: r(0.0, 0.0, w as f32, h as f32), ..Default::default() });
            match a.g.paint_end(t) {
                Ok(px) => {
                    let (tx, rx) = mpsc::channel();
                    let wake = a.wake.clone();
                    std::thread::spawn(move || {
                        let _ = tx.send(crate::pics::png(&Px { px, w, h }));
                        wake();
                    });
                    packing = Some(rx);
                    true
                }
                Err(_) => {
                    a.toasts.problem("The picture couldn't be made.");
                    false
                }
            }
        }));
    }
    /// A note or a picture got another name or place: boards that show it know the new one.
    pub fn boards_follow(&mut self, old: &str, new: &str) {
        for p in self.board_list() {
            let Some(b) = self.board_of(&p) else { continue };
            if !b.nodes.iter().any(|n| matches!(&n.what, What::File(f, _) if f == old)) {
                continue;
            }
            let mut b = (*b).clone();
            for n in &mut b.nodes {
                if let What::File(f, _) = &mut n.what
                    && f == old
                {
                    *f = new.into();
                }
            }
            let text = b.write();
            let _ = self.v.edit(&p, |_| Some(text));
        }
    }
}
