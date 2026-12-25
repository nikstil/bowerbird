//! All boards, each as a small picture of itself.
use super::{draw::*, *};

const NEW: u32 = 1;
const OPEN: u32 = 100;

#[derive(Default)]
pub struct BoardList {
    body: Body,
    begun: bool,
}
fn card(p: &str) -> u64 {
    id(("board card", p))
}
impl App {
    pub fn open_boards(&mut self) {
        self.page(BoardList::default());
    }
    /// The board you worked on last, drawn small. False if it's still being loaded.
    pub fn board_small(&mut self, path: &str, b: R, radius: f32) {
        self.g.block(b, radius, rgba(11, 14, 21, 0.86));
        let Some(board) = self.board_of(path) else { return };
        let Some(space) = board.space(None) else {
            let s = b.h * 0.26;
            self.g.icon("layout-dashboard", b.cx() - s / 2.0, b.cy() - s / 2.0, s, 1.6, white(0.25));
            return;
        };
        let lens = Lens::fit(space, b.grow(-b.h * 0.08), 0.8 * self.dpi);
        self.g.clip(b);
        self.draw_board(&board, lens, &Dress { view: b, ..Default::default() });
        self.g.unclip();
    }
    /// How a new board can begin.
    fn new_board_options(&mut self) {
        let mut o = Options::new("A new board", self.options_place(true));
        o.add("square-dashed", "Empty", |a| a.name_board("Board", |_| Board::default()));
        o.add("images", "With pictures…", |a| {
            let l = a.choose_pictures("Which pictures?", true);
            if !l.is_empty() {
                a.name_board("Moodboard", |_| Board::default());
                a.fresh_files = l;
            }
        });
        o.add("git-fork", "Mind map", |a| {
            a.name_board("Mind map", |a| {
                let mut b = Board::default();
                let mut n = Node::new(What::Text("# The idea".into()), r(0.0, 0.0, 250.0, a.card_height("# The idea", 250.0)));
                n.colour = "3".into();
                b.nodes.push(n);
                b
            })
        });
        o.add("clapperboard", "Storyboard", |a| {
            a.name_board("Storyboard", |_| {
                let mut b = Board::default();
                for i in 0..6 {
                    let (x, y) = ((i % 3) as f32 * 420.0, (i / 3) as f32 * 340.0);
                    b.nodes.push(Node::new(What::Frame(format!("Scene {}", i + 1)), r(x, y, 380.0, 214.0)));
                    b.nodes.push(Node::new(What::Text("What happens".into()), r(x, y + 224.0, 380.0, 52.0)));
                }
                b
            })
        });
        if !self.v.notes_in("World").is_empty() {
            o.add("globe", "Your world, with all its links", |a| a.name_board("My world", |a| a.world_board()));
        }
        o.add("folder", "The notes of a section…", |a| {
            let mut o = Options::new("Which section?", a.options_place(true));
            for s in a.v.section_list() {
                let name = s.clone();
                o.add("folder", &s, move |a| {
                    let s = name.clone();
                    a.name_board(&s.clone(), move |a| {
                        let l: Vec<String> = a.v.notes_in(&s).into_iter().filter(|p| !a.v.is_index(p)).take(150).collect();
                        a.linked_board(&l)
                    })
                });
            }
            a.open(o);
        });
        self.open(o);
    }
    fn name_board(&mut self, name: &str, make: impl Fn(&mut App) -> Board + 'static) {
        let mut f =
            Form::new("new board", "What's it called?", "Make it").icon("layout-dashboard").fill("Its name", name, 1).save(move |a, f| {
                let b = make(a);
                let Some(p) = a.new_board(f.text(0), &b) else { return Err("It couldn't be saved.".into()) };
                a.open_board(&p);
                let l = std::mem::take(&mut a.fresh_files);
                if !l.is_empty() {
                    a.with_view::<BoardPage, _>(|v, a| {
                        v.add_files(a, &l, Some((0.0, 0.0)));
                        v.on.clear();
                    });
                }
                Ok(())
            });
        f = f.all_chosen();
        self.open(f);
    }
    fn board_card_options(&mut self, p: &str) {
        let mut o = Options::new(stem(p), self.options_place(true));
        let path = || p.to_string();
        let q = path();
        o.add("arrow-right", "Open", move |a| a.open_board(&q));
        let q = path();
        o.add("pen-line", "Rename…", move |a| a.rename(&q));
        let q = path();
        o.add("copy-plus", "Double it", move |a| {
            if let Some(b) = a.board_of(&q)
                && let Some(p) = a.new_board(stem(&q), &b)
            {
                a.ui.want = Some(card(&p));
                a.sound(Sound::Saved);
            }
        });
        let q = path();
        o.add("image-down", "Save it as a picture", move |a| a.board_picture_out(q.clone(), false));
        o.gap();
        let q = path();
        o.add("trash-2", "Throw it away", move |a| {
            let full = a.v.full(&q);
            let Ok(text) = std::fs::read(&full) else { return };
            if !a.os.bin(&full) {
                return a.toasts.problem("That didn't work. Another program may be using the file.");
            }
            a.v.refresh();
            a.sound(Sound::Close);
            let r_ = q.clone();
            a.undo_with(format!("“{}” is back.", stem(&q)), move |a| a.v.create(&r_, &text).is_ok());
            a.toasts.with("trash-2", format!("“{}” is in the Recycle Bin. Ctrl+Z brings it back.", stem(&q)), Act::None);
        });
        self.open(o);
    }
}
impl View for BoardList {
    fn name(&self) -> &'static str {
        "boards"
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("weave", "Boards".into(), None))
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        if a.board_list().is_empty() {
            vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
        } else {
            vec![(Cap::Open, "Open"), (Cap::Text("N"), "New"), (Cap::Options, "Options"), (Cap::Back, "Back")]
        }
    }
    fn draw(&mut self, a: &mut App) {
        let l = a.board_list();
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(l.first().map_or(id("first board"), |p| card(p)));
        }
        a.ui.fallback = l.first().map_or(id("first board"), |p| card(p));
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let y = a.page_head(
            "Boards",
            &if l.is_empty() { String::new() } else { l.len().to_string() },
            vec![(Some("plus"), "New board".into(), Act::Tell(NEW))],
        );
        self.body.follow(a, h - y);
        let gap = 22.0 * u;
        let cols = ((w - edge * 2.0 + gap) / (a.m(300.0, 420.0) + gap)).round().max(2.0);
        let cw = (w - edge * 2.0 - gap * (cols - 1.0)) / cols;
        let ch = cw * 0.62;
        let name = a.m(46.0, 60.0);
        let rows = l.len().div_ceil(cols as usize) as f32;
        let off = self.body.scroll.step(&mut a.ui, rows * (ch + name + gap) + 70.0 * u - (h - y));
        self.body.begin(a, y);
        if l.is_empty() {
            let t = font(a.m(24.0, 36.0)).bold();
            a.g.text("No boards yet", edge, y + 30.0 * u, t, w - edge * 2.0, white(1.0));
            let what = "Collect pictures for a project, connect thoughts, or lay out your whole world. \
                        Boards are saved next to your notes, and Obsidian opens them too.";
            let f = font(a.m(15.0, 20.0)).lines(3);
            a.g.text(what, edge, y + 30.0 * u + t.size * 1.6, f, (w - edge * 2.0).min(760.0 * u), QUIET);
            a.ui.row = 3;
            a.pill(
                id("first board"),
                (edge, y + 30.0 * u + t.size * 1.6 + a.m(70.0, 96.0)),
                "Make the first one",
                Some("plus"),
                0.0,
                true,
                Act::Tell(NEW),
            );
        }
        let top = y + 6.0 * u;
        for (i, p) in l.iter().enumerate() {
            let (c, row) = (i % cols as usize, i / cols as usize);
            let by = row as f32 * (ch + name + gap);
            let b = r(edge + c as f32 * (cw + gap), top + by - off, cw, ch);
            let key = card(p);
            a.ui.row = 3 + row as u32;
            self.body.at(key, by, by + ch + name);
            if b.bottom() + name < y - 40.0 || b.y > h + 40.0 {
                a.ui.put(&a.g, key, b, Act::Tell(OPEN + i as u32));
                continue;
            }
            let q = p.clone();
            a.ui.put(&a.g, key, b, Act::Tell(OPEN + i as u32)).alt = act(move |a| a.board_card_options(&q));
            let k = a.ui.ease(key, a.ui.lit(key) as u8 as f32, 0.18);
            a.g.shadow(b, 18.0 * u, 0.3 + 0.2 * k);
            a.board_small(p, b, 16.0 * u);
            a.g.frame(b, 16.0 * u, a.px(), white(0.12));
            a.ring(key, b, 16.0 * u);
            a.g.text(stem(p), b.x + 2.0, b.bottom() + 9.0 * u, font(a.m(15.5, 20.0)).bold(), cw, white(0.75 + 0.25 * k));
            let time = a.v.files.get(p).map_or(0, |f| f.time);
            a.g.text(&capital(&time_ago(time, a.now)), b.x + 2.0, b.bottom() + 9.0 * u + a.m(21.0, 27.0), font(a.m(12.5, 16.0)), cw, QUIET);
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n == NEW {
            a.sound(Sound::Popup);
            return a.new_board_options();
        }
        if let Some(p) = a.board_list().get((n - OPEN) as usize).cloned() {
            a.open_board(&p);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if p.key == Key::Char('n') && p.plain() {
            self.press(a, NEW);
            return true;
        }
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 130.0 * a.u);
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        a.fresh_files = paths.to_vec();
        a.name_board("Moodboard", |_| Board::default());
        true
    }
}
