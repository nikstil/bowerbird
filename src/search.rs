//! Search: your notes and what's in them, games, programs, websites and the app's own pages, all from one line.
use crate::typing::Writes;
use crate::{
    app::*, ask::Offer, base::*, boxes::Options, field::*, gfx::*, home::Item, media::MEDIA, pics::*, sounds::Sound, things, tools::TOOLS,
    ui::*, vault::*,
};

#[derive(Default)]
pub struct Hit {
    pub title: String,
    pub about: String,
    pub kind: String,
    pub icon: &'static str,
    pub src: Option<Src>,
    pub at: (f32, f32),
    /// The words you typed are bold in the name, or in the line below it.
    pub marked: (bool, bool),
    pub score: f32,
    pub act: Act,
    pub alt: Act,
    /// How to do the same without the big window, from the quick bar.
    pub out: Act,
    /// It happens in the big window.
    pub big: bool,
    pub sure: bool,
    pub colour: Option<crate::colours::Rgb>,
    pub fill: Option<String>,
    /// What Enter does, if its kind doesn't say so.
    pub verb: &'static str,
}
impl From<Offer> for Hit {
    fn from(o: Offer) -> Hit {
        Hit {
            title: o.title,
            about: o.about,
            kind: o.kind.into(),
            icon: o.icon,
            src: o.src,
            at: (0.5, 0.5),
            score: o.score,
            act: o.act,
            big: o.big,
            sure: o.sure,
            colour: o.colour,
            fill: o.fill,
            verb: o.verb,
            ..Default::default()
        }
    }
}
pub struct Search {
    pub f: Field,
    at: R,
    places: Vec<String>,
    place: usize,
    pub words: Vec<String>,
    pub hits: Vec<Hit>,
    pub on: usize,
    scroll: Scroll,
    view: f32,
    pub begun: bool,
    pull: bool,
    /// It's inside the quick bar.
    small: bool,
    /// This one asks once more.
    sure: Option<usize>,
}
const MOST: usize = 24;

/// Where the words are in a text, counted the way text is drawn.
pub fn marks(text: &str, words: &[String]) -> Vec<Mark> {
    let (t, low): (Vec<char>, Vec<char>) = (text.chars().collect(), fold(text).chars().collect());
    if t.len() != low.len() {
        return vec![];
    }
    let mut at = vec![0u32];
    for c in &t {
        at.push(at[at.len() - 1] + c.len_utf16() as u32);
    }
    let mut on = vec![false; t.len()];
    for w in words {
        let w: Vec<char> = w.chars().collect();
        if w.is_empty() || w.len() > low.len() {
            continue;
        }
        for i in 0..=low.len() - w.len() {
            if low[i..i + w.len()] == w[..] && (w.len() > 1 || i == 0 || !low[i - 1].is_alphanumeric()) {
                on[i..i + w.len()].fill(true);
            }
        }
    }
    let (mut out, mut i) = (vec![], 0);
    while i < on.len() {
        let s = i;
        while i < on.len() && on[i] {
            i += 1;
        }
        if i > s {
            out.push(Mark { from: at[s], to: at[i], bold: true, ink: 5, ..Default::default() });
        } else {
            i += 1;
        }
    }
    out
}
/// A long line starts a little before the word that was found.
fn near_word(text: &str, words: &[String]) -> String {
    let (t, low) = (text.chars().collect::<Vec<_>>(), fold(text));
    let at = words.iter().filter_map(|w| low.find(w.as_str()).map(|b| low[..b].chars().count())).min().unwrap_or(0);
    if at < 60 || t.len() != low.chars().count() {
        return text.into();
    }
    let from = (at - 40..at).find(|i| t[*i] == ' ').unwrap_or(at);
    format!("…{}", t[from..].iter().collect::<String>().trim_start())
}
fn hit(title: &str, about: &str, icon: &'static str, score: f32, f: impl Fn(&mut App) + 'static) -> Hit {
    Hit {
        title: title.into(),
        about: about.into(),
        kind: String::new(),
        icon,
        src: None,
        at: (0.5, 0.5),
        marked: (true, false),
        score,
        act: act(f),
        big: true,
        ..Default::default()
    }
}

impl Search {
    fn new() -> Search {
        Search {
            f: Field::new("", "Search", false),
            at: R::default(),
            places: vec![],
            place: 0,
            words: vec![],
            hits: vec![],
            on: 0,
            scroll: Scroll::default(),
            view: 0.0,
            begun: false,
            pull: false,
            small: false,
            sure: None,
        }
    }
    /// The one inside the quick bar.
    pub fn small() -> Search {
        let mut s = Search::new();
        s.f.hint = "Type anything".into();
        s.small = true;
        s
    }
    fn of(&self, a: &App, i: &Item, about: String, score: f32) -> Hit {
        let (one, two) = (i.clone(), i.clone());
        Hit {
            title: i.title.clone(),
            about,
            kind: if i.label.is_empty() { last(&i.section).into() } else { i.label.clone() },
            icon: i.icon,
            src: Some(i.thing().filter(|t| t.cover.is_none()).and_then(|t| t.face.clone()).unwrap_or_else(|| i.picture().clone())),
            at: a.focal(&i.id),
            marked: (true, false),
            score,
            out: i.thing().filter(|t| !matches!(t.sort, things::Sort::Page)).map_or(Act::None, |t| {
                let t = t.clone();
                act(move |a| a.launch_out(&t))
            }),
            act: act(move |a| a.open_item(&one)),
            big: true,
            alt: act(move |a| a.options(two.clone(), false)),
            ..Default::default()
        }
    }
    /// How well a name fits every word. Nothing if one of them isn't in it.
    fn fits(&self, name: &str) -> f32 {
        let n = fold(name);
        let mut sum = 0.0;
        for w in &self.words {
            let r = rate(&n, w);
            if r <= 0.0 {
                return 0.0;
            }
            sum += r * 10.0;
        }
        sum + 5.0 + if n == self.words.join(" ") { 6.0 } else { 0.0 }
    }
    pub fn find(&mut self, a: &mut App) {
        if self.places.is_empty() {
            self.places = vec!["Everywhere".into()];
            self.places.extend(a.home.tabs.iter().filter(|t| *t != "Home").cloned());
        }
        self.words = fold(&self.f.text).split_whitespace().map(String::from).collect();
        let place = self.places[self.place].clone();
        let all = self.place == 0;
        let here = |s: &str| all || s == place;
        let mut l: Vec<Hit> = vec![];
        let query = self.f.text.trim().to_string();
        let things = a.things.clone();
        let used = |a: &App, id_: &str| a.s.opened.iter().find(|o| o.0 == id_).map(|o| o.1);
        let about = |a: &App, t: &things::Thing| {
            if t.played > 0 {
                t.when(a.now)
            } else if let Some(w) = used(a, &t.id) {
                format!("Opened {}", time_ago(w, a.now))
            } else if !t.about.is_empty() {
                t.about.clone()
            } else if t.sort.is_game() {
                "Ready to play".into()
            } else {
                "On this computer".into()
            }
        };
        if self.words.is_empty() && self.small {
            self.hits = self.at_first(a);
            return;
        }
        if self.words.is_empty() {
            let ids: Vec<(String, i64)> = a.s.opened.clone();
            for (p, when) in ids {
                if l.len() >= 8 {
                    break;
                }
                if let Some(i) = a.item_of(&p)
                    && here(&i.section)
                {
                    l.push(self.of(a, &i, format!("Opened {}", time_ago(when, a.now)), 0.0));
                }
            }
            for p in a.facts.clone().recent.iter() {
                if l.len() >= 8 {
                    break;
                }
                let i = a.note_item(p);
                if here(&i.section) && used(a, p).is_none() {
                    let w = a.v.note(p).map_or(0, |n| n.time);
                    l.push(self.of(a, &i, format!("Changed {}", time_ago(w, a.now)), 0.0));
                }
            }
            if !all {
                for t in things.all().filter(|t| t.sort.section() == place && used(a, &t.id).is_none()) {
                    if l.len() >= 8 {
                        break;
                    }
                    let i = a.thing_item(t);
                    l.push(self.of(a, &i, about(a, t), 0.0));
                }
            }
            if place == MEDIA {
                a.look_at_media();
                for o in a.media.latest(8) {
                    let i = a.one_item(&o);
                    if used(a, &i.id).is_none() && l.len() < 8 {
                        l.push(self.of(a, &i, o.facts(), 0.0));
                    }
                }
            }
            if place == TOOLS {
                // The ones you use most first.
                let most = a.most_used();
                let mut tools = a.tool_items();
                tools.sort_by_key(|i| most.iter().position(|m| i.id.strip_prefix("tool:") == Some(*m)).unwrap_or(usize::MAX));
                for i in tools {
                    let t = i.text.clone();
                    l.push(self.of(a, &i, t, 0.0));
                }
            }
            self.hits = l;
            return;
        }
        for f in a.v.search(&query, a.now) {
            let i = a.note_item(&f.path);
            if !here(&i.section) {
                continue;
            }
            let fresh = a.s.opened.iter().take(12).position(|o| o.0 == f.path).map_or(0.0, |n| 1.5 - n as f32 * 0.1);
            let (p, line) = (f.path.clone(), f.line);
            let text = if line.is_some() { near_word(&f.text, &self.words) } else { f.text.clone() };
            let mut h = self.of(a, &i, text, f.score + fresh - if i.index { 2.0 } else { 0.0 });
            h.marked = (true, true);
            if line.is_some() {
                h.act = act(move |a| a.open_note(&p, line));
            }
            l.push(h);
        }
        for t in things.all().filter(|t| here(t.sort.section())) {
            let whole = things.programs.iter().find(|p| p.1 == t.target).map_or("", |p| &p.0);
            // "Adobe Photoshop".
            let s = self.fits(&t.title).max(self.fits(&site_of(&t.target)) - 2.0).max(if whole.is_empty() {
                0.0
            } else {
                self.fits(whole) - 0.5
            });
            if s > 0.0 {
                let i = a.thing_item(t);
                let about = about(a, t);
                l.push(self.of(a, &i, about, s + if used(a, &t.id).is_some() { 1.0 } else { 0.0 }));
            }
        }
        if (all || place == MEDIA) && a.home.tabs.iter().any(|t| t == MEDIA) {
            a.look_at_media();
            let mut more: Vec<(f32, crate::media::One)> = vec![];
            for o in a.media.albums.iter().filter(|x| x.id != "notes").flat_map(|x| x.list.iter()) {
                let s = self.fits(&o.name());
                if s > 0.0 {
                    more.push((s, o.clone()));
                }
            }
            more.sort_by(|x, y| y.0.total_cmp(&x.0).then(y.1.time.cmp(&x.1.time)).then(x.1.path.cmp(&y.1.path)));
            more.dedup_by(|x, y| x.1.path == y.1.path);
            for (s, o) in more.into_iter().take(if all { 5 } else { MOST }) {
                let i = a.one_item(&o);
                l.push(self.of(a, &i, o.facts(), s - 4.0));
            }
        }
        if all || place == TOOLS {
            for p in a.board_list() {
                let name = stem(&p).to_string();
                let mut s = self.fits(&name);
                let mut about = "A board".to_string();
                if s == 0.0
                    && let Some(t) = a.board_of(&p).map(|b| b.words())
                {
                    let low = fold(&t);
                    if self.words.iter().all(|w| low.contains(w.as_str())) {
                        s = 5.0;
                        about = near_word(&t, &self.words);
                    }
                }
                if s > 0.0 {
                    let mut h = hit(&name, &about, "layout-dashboard", s, move |a| a.open_board(&p));
                    h.kind = "Board".into();
                    h.marked = (true, s <= 5.0);
                    l.push(h);
                }
            }
        }
        if place == TOOLS {
            for i in a.tool_items() {
                let s = self.fits(&i.title);
                if s > 0.0 {
                    let t = i.text.clone();
                    l.push(self.of(a, &i, t, s));
                }
            }
        }
        let named = |l: &[Hit], n: &str| l.iter().any(|h| h.title.eq_ignore_ascii_case(n));
        if all || place == "Apps" {
            let mut more: Vec<Hit> = things
                .programs
                .iter()
                .filter(|(n, to)| !named(&l, n) && !things.all().any(|t| t.target == *to || t.title.eq_ignore_ascii_case(n)))
                .filter_map(|(n, to)| {
                    let s = self.fits(n);
                    if s < 8.5 {
                        return None;
                    }
                    let ((n1, t1), (n2, t2)) = ((n.clone(), to.clone()), (n.clone(), to.clone()));
                    let mut h = hit(n, "In the Start menu", "app-window", s - 3.0, move |a| a.open_program(&n1, &t1));
                    h.kind = "Program".into();
                    h.big = false;
                    h.src = Some(Src::Shell(to.into()));
                    h.alt = act(move |a| {
                        let at = a.options_place(false);
                        let mut o = Options::new(&n2, at);
                        let (n, t) = (n2.clone(), t2.clone());
                        o.add("external-link", "Open", move |a| {
                            a.close(true);
                            a.settle();
                            a.open_program(&n, &t);
                        });
                        let (n, t) = (n2.clone(), t2.clone());
                        o.add("plus", "Make a tile for it", move |a| a.add_program(&n, &t));
                        a.open(o);
                    });
                    Some(h)
                })
                .collect();
            more.sort_by(|a, b| b.score.total_cmp(&a.score));
            l.extend(more.into_iter().take(6));
        }
        if all {
            l.extend(Self::pages(a).into_iter().filter_map(|mut h| {
                let n = fold(&h.title);
                if !self.words.iter().all(|w| word_start(&n, w)) {
                    return None;
                }
                // What you open more often comes first.
                let often = crate::tools::ALL
                    .iter()
                    .find(|t| t.1 == h.title)
                    .and_then(|t| a.s.tool_uses.get(t.0))
                    .map_or(0.0, |n| (*n as f32).min(8.0) * 0.2);
                h.score = 14.0 + often + if n == self.words.join(" ") { 9.0 } else { 0.0 };
                Some(h)
            }));
        }
        if all {
            l.extend(a.offers(&query).into_iter().map(Hit::from));
        }
        // Words inside your PDFs, and the names of your work files.
        if all && !self.small && query.chars().count() >= 3 {
            a.read_pdfs();
            l.extend(crate::inside::matches(&a.pdfs, &self.words, 6).into_iter().map(|(path, about, score)| {
                let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                let file = path.to_string_lossy().into_owned();
                hit(&name, &about, "file-text", score, move |a| a.open_outside(&file))
            }));
        }
        l.sort_by(|a, b| b.score.total_cmp(&a.score));
        l.truncate(MOST);
        if all
            && !query.contains(' ')
            && let Some(o) = things::own_of(&if query.contains("://") { query.clone() } else { format!("https://{query}") }, a.now)
            && o.kind == "site"
        {
            let end = site_of(&o.target).rsplit('.').next().unwrap_or("").to_string();
            if site_of(&o.target).contains('.') && end.len() > 1 && end.chars().all(|c| c.is_ascii_alphabetic()) {
                let u = o.target.clone();
                let (u2, mut h) = (u.clone(), hit(&format!("Open {}", site_of(&u)), "A website", "globe", 0.0, move |a| a.open_target(&u)));
                h.out = act(move |a| a.open_outside(&u2));
                h.marked.0 = false;
                if l.is_empty() {
                    l.push(h);
                } else {
                    l.insert(1, h);
                }
            }
        }
        if (all || place == "World")
            && a.home.tabs.iter().any(|t| t == "World")
            && query.chars().count() > 1
            && !query.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|', '#', '^', '[', ']'])
            && !a.v.named(&self.words.join(" "))
            && !crate::ask::question(&query)
        {
            let q = query.clone();
            let mut h = hit(&format!("Make “{query}” in your world"), "A place, a character or anything else", "plus", 0.0, move |a| {
                a.choose_kind(Some(&q))
            });
            h.marked.0 = false;
            l.push(h);
        }
        if all {
            // What fits best with nothing else still comes last, but a question wants its answer. A name that starts with what you
            // typed comes before even that: "where your time" is a page of this app.
            let begins = query.trim().to_lowercase();
            for h in a.last_offers(&query).into_iter().map(Hit::from) {
                let named = l.iter().rposition(|x| x.title.to_lowercase().starts_with(&begins)).map_or(0, |i| i + 1);
                let at = if h.score > 0.0 { l.iter().position(|x| x.score < h.score).unwrap_or(l.len()).max(named) } else { l.len() };
                l.insert(at, h);
            }
        }
        self.hits = l;
        if ["honk", "quak", "quak quak", "honkers"].contains(&self.words.join(" ").as_str()) {
            a.honk();
        }
    }
    /// Opens a page of the app by its name, the way a search result does.
    pub fn open_page_of(a: &mut App, name: &str) -> bool {
        let hit = Search::pages(a).into_iter().find(|h| h.title.eq_ignore_ascii_case(name));
        match hit {
            Some(h) => {
                a.run(h.act, 0);
                true
            }
            None => false,
        }
    }
    /// The names of the app's pages, for saying them.
    pub fn page_titles(a: &App) -> Vec<String> {
        Search::pages(a).into_iter().map(|h| h.title.to_string()).collect()
    }
    /// Things in the app that aren't notes.
    fn pages(a: &App) -> Vec<Hit> {
        let mut l = vec![
            hit("To-dos", "Everything still open", "list-checks", 0.0, |a| a.open_todos()),
            hit("Trophies", "What you've earned so far", "trophy", 0.0, |a| a.open_trophies(None)),
            hit("Settings", "How the app looks, sounds and starts", "settings", 0.0, |a| a.open_settings()),
            hit("Quick note", "Straight to your Inbox", "notebook-pen", 0.0, |a| a.quick_note()),
            hit("Add a to-do", "To any note", "list-plus", 0.0, |a| a.add_todo(None)),
            hit("How it runs", "Speed, memory and room on your disk", "gauge", 0.0, |a| a.open_speed()),
            hit("Calendar", "To-dos, exams and lectures by day", "calendar", 0.0, |a| a.open_calendar(None)),
            hit("Timeline", "Everything with a year on one line", "hourglass", 0.0, |a| a.open_times(None)),
            hit("Study session", "The timer, today's cards and a sound at once", "graduation-cap", 0.0, |a| a.open_session(None)),
            hit("Gemini", "Google's assistant, inside the app", "message-circle-more", 0.0, |a| a.open_gemini()),
            hit("Browser", "Browse the internet, the web, inside the app", "globe", 0.0, |a| a.open_browser()),
            hit("Screen snip", "Screenshot part of the screen and draw on it", "scissors", 0.0, |a| a.snip()),
            hit("Window layouts", "Saved floating windows: Study, Build", "app-window", 0.0, |a| a.open_layouts()),
            hit("Work shelf", "Latest Blender and Photoshop files", "layers", 0.0, |a| a.open_work()),
            hit("Slide catcher", "Keep a copied lecture slide and its words", "clipboard", 0.0, |a| a.catch_slide()),
            hit("Show me around", "The main things, one card at a time", "sparkles", 0.0, |a| a.open_guide()),
            hit("Float a window", "A live view of another program, on top", "picture-in-picture-2", 0.0, |a| a.pick_mirror()),
            hit("Desk", "The time and what's left to do, on your second screen", "clock", 0.0, |a| a.open_desk()),
            hit("Voice note", "Talk, and it lands in your Inbox (F9)", "mic", 0.0, |a| a.voice()),
            hit("Sketch pad", "Draw with the mouse or a pen, into a note", "pencil", 0.0, |a| a.open_sketch(None)),
            hit("Writing mode", "Only your words, soft keys and a word goal", "pencil", 0.0, |a| a.open_writing()),
            hit("Portfolio", "A page and a PDF of your best work", "file-text", 0.0, |a| a.open_portfolio()),
            hit("Family trees", "Who's related to whom, and the factions", "users", 0.0, |a| a.open_kin()),
            hit("Map studio", "Draw your world's map: coasts, rivers, borders", "mountain", 0.0, |a| a.open_cartography()),
            hit("Model viewer", "Turn a 3D model around", "move", 0.0, |a| a.open_model(None)),
            hit("Turntable", "A film of your model turning, made by Blender", "rotate-cw", 0.0, |a| {
                a.open_blender(crate::blender::Kind::Turntable)
            }),
            hit("Material shelf", "The materials of a .blend, each on a ball", "circle-dot", 0.0, |a| {
                a.open_blender(crate::blender::Kind::Materials)
            }),
            hit("Render guess", "How long will this render take?", "timer", 0.0, |a| a.open_blender(crate::blender::Kind::Guess)),
            hit("Who knows what", "What each character knows in the year you pick.", "eye", 0.0, |a| a.open_world(0)),
            hit("Trade routes", "Goods moving between the places on your map.", "route", 0.0, |a| a.open_world(1)),
            hit("Festivals", "Holy days and feasts on your world's own calendar.", "calendar", 0.0, |a| a.open_world(2)),
            hit("Wardrobe", "Clothing and colours for each culture.", "palette", 0.0, |a| a.open_world(3)),
            hit("Building styles", "What houses look like in each region, with pictures.", "house", 0.0, |a| a.open_world(4)),
            hit("Chance meetings", "A random encounter from your places and peoples.", "dices", 0.0, |a| a.open_world(5)),
            hit("Story so far", "A page for someone new to your world, made from your notes.", "book-open", 0.0, |a| a.open_world(6)),
            hit("Cause chains", "What led to what in your world's history", "route", 0.0, |a| a.open_world(7)),
            hit("Canon", "Mark what's settled and what's still a draft", "square-check", 0.0, |a| a.open_world(8)),
            hit("Render queue", "Blender files, rendered one after another", "play", 0.0, |a| a.open_queue()),
            hit("The bower", "Your bird's collection: one thing for everything you finish", "award", 0.0, |a| a.open_bower()),
            hit("Couch mode", "Run the whole laptop from your controller", "gamepad-2", 0.0, |a| a.open_couch()),
            hit("Where was I", "A line about where you got to in each game", "flag", 0.0, |a| a.open_whereami()),
            hit("Shortcut coach", "One Blender or Photoshop shortcut a day, and a quiz", "keyboard", 0.0, |a| a.open_coach()),
            hit("Privacy", "What's kept here and what goes online", "lock", 0.0, |a| a.open_privacy()),
            hit("Report a problem", "A report with nothing personal in it", "message-circle-more", 0.0, |a| a.open_report()),
            hit("Put it on a USB drive", "Runs from the drive with its settings", "move", 0.0, |a| a.choose_stick()),
            hit("Share your look and sounds", "One file to give somebody", "external-link", 0.0, |a| a.share_pack()),
            hit("Voice commands", "Say what to open (F8)", "mic", 0.0, |a| a.voice_command()),
            hit("Send to phone", "A code your phone scans to get a file", "smartphone", 0.0, |a| a.choose_for_phone()),
            hit("Print check", "Is your artwork sharp enough, with bleed and printable colours?", "scan", 0.0, |a| a.open_printcheck(None)),
            hit("Kerning game", "Space a word by hand and get a score", "type", 0.0, |a| a.open_kerning()),
            hit("Explain it back", "From memory, then what your note has that you left out", "message-circle-more", 0.0, |a| {
                a.open_study(0)
            }),
            hit("Answer sprint", "Five minutes to outline an exam answer", "timer", 0.0, |a| a.open_study(1)),
            hit("Mix-ups", "The cards you keep confusing, side by side", "repeat", 0.0, |a| a.open_study(2)),
            hit("Movement duel", "Two design movements side by side, and a quiz", "layers", 0.0, |a| a.open_duel()),
            hit("Today's note", "A page for today (Ctrl+D)", "notebook-pen", 0.0, |a| a.open_today()),
            hit("Reader", "PDFs, opened where you stopped", "file-text", 0.0, |a| a.open_reader(None)),
            hit("Mockups", "Your design on a poster, tote, phone or book", "image", 0.0, |a| a.open_mockup()),
            hit("Logo stress test", "Tiny, one colour, reversed, blurred", "scan-eye", 0.0, |a| a.open_stress()),
            hit("Critique", "Pin comments on your work, with a checklist", "pin", 0.0, |a| a.open_critique()),
            hit("Crit presenter", "Your work as slides, with a three-minute clock", "presentation", 0.0, |a| a.open_present()),
            hit("Safe copies", "Dated copies of your work files", "history", 0.0, |a| a.open_work()),
            hit("Revision plan", "Exam topics for today, spread over the days left", "list-checks", 0.0, |a| a.open_revise()),
            hit("Picture cards", "Name design work: designer, year, movement", "images", 0.0, |a| a.open_recall()),
            hit("Float this", "What's open goes into its own window (Ctrl+P)", "picture-in-picture-2", 0.0, |a| a.pop_out()),
            hit(
                "What's new",
                concat!("Everything in version ", env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR")),
                "sparkles",
                0.0,
                |a| a.open_news(),
            ),
            hit("What you copied", "The last twelve things, to use them again", "clipboard-list", 0.0, |a| a.open_copied()),
            hit("Colour wheel", "What goes with a colour", "blend", 0.0, |a| a.open_wheel(None)),
            hit("Colour from the screen", "Take one from anywhere", "pipette", 0.0, |a| a.pick_colour()),
            hit("Ambient", "A large clock over a slow picture", "moon-star", 0.0, |a| a.open_ambient(false)),
            hit("Back up everything", "One zip file with all your notes and pictures", "archive", 0.0, |a| a.back_up(false)),
            hit("Reopen what you closed", "Ctrl+Shift+T does that too", "history", 0.0, |a| a.reopen()),
            hit("Open windows", "Switch to another program", "app-window", 0.0, |a| a.open_windows()),
            hit("Volume mixer", "How loud each program is", "volume-2", 0.0, |a| a.open_mixer()),
            hit("Where your time goes", "How long you played and used things", "clock", 0.0, |a| a.open_time()),
            hit("Habits", "What you want to do again and again", "repeat", 0.0, |a| a.open_habits()),
            hit("New sticky note", "A few words on Today", "sticky-note", 0.0, |a| a.edit_sticky(None)),
            hit("Days until", "Count the days until something", "hourglass", 0.0, |a| a.edit_until(None)),
            hit("Your year", "A square for every day", "grid-3x3", 0.0, |a| a.open_year()),
            hit("Check-up", "Finds broken links, missing pictures and double names", "list-checks", 0.0, |a| a.open_checkup()),
            hit("What changed", "Notes that changed today and before", "history", 0.0, |a| a.open_changed()),
            hit("Sky of notes", "All your notes and their links, in ten looks", "orbit", 0.0, |a| a.open_sky(None)),
            hit("The order of the menu", "Put the categories in your own order", "arrow-up-down", 0.0, |a| a.arrange_menu()),
            hit("Fly over your map", "First person, with the keys or a controller", "map", 0.0, |a| a.open_tool("flyover")),
            hit("Day plan", "Today as hours, and your timetable", "calendar-clock", 0.0, |a| a.open_plan(None)),
            hit("Focus", "A study timer, with your week", "timer", 0.0, |a| a.open_focus(None)),
            hit("Colours", "A palette from any picture", "palette", 0.0, |a| a.open_colours(None)),
            hit("Fonts", "Every font, with your own words", "case-sensitive", 0.0, |a| a.open_fonts()),
            hit("Sound studio", "Change every sound of the menu", "audio-waveform", 0.0, |a| a.open_studio(None)),
            hit("Soundscapes", "Rain, waves, a campfire, quiet music", "cloud-rain", 0.0, |a| a.open_scapes()),
            hit("Practise", "Cards from your notes, ready for the exam", "square-stack", 0.0, |a| a.open_practise(None)),
            hit("Scenes", "A look, sounds and programs in one press", "clapperboard", 0.0, |a| a.open_scenes()),
            hit("Boards", "Pictures, notes and thoughts on one big board", "layout-dashboard", 0.0, |a| a.open_boards()),
            hit("Look studio", "Colours, fonts, background, weather and corners", "wand-sparkles", 0.0, |a| a.open_looks()),
            hit("Showcase", "Your pictures across the whole screen", "gallery-horizontal-end", 0.0, |a| a.open_showcase()),
            hit("All notes", "Everything in your vault", "library", 0.0, |a| a.open_shelf("", None)),
            hit("Keys", "Every key and button", "keyboard", 0.0, |a| a.open_keys()),
            hit("Accounts", "Bring your sign-ins over from Firefox", "key-round", 0.0, |a| a.open_accounts(None)),
            hit("Sort the Inbox", "One thought at a time", "inbox", 0.0, |a| a.sort_inbox()),
        ];
        if a.home.tabs.iter().any(|t| t == MEDIA) {
            for (i, name, icon) in [
                ("pictures", "Pictures", "image"),
                ("screenshots", "Screenshots", "camera"),
                ("renders", "Renders", "box"),
                ("films", "Videos", "clapperboard"),
            ] {
                if !a.media.ready || a.media.album(i).is_some() {
                    l.push(hit(name, "In Media", icon, 0.0, move |a| a.open_gallery(i, None)));
                }
            }
        }
        if a.home.tabs.iter().any(|t| t == "World") {
            l.push(hit("Map", "The map of your world", "map", 0.0, |a| a.open_map(None)));
            l.push(hit("Three cards", "An idea for your world", "sparkles", 0.0, |a| a.open_sparks()));
            for k in &KINDS {
                let n = k.id;
                l.push(hit(k.many, "In your world", k.icon, 0.0, move |a| a.open_shelf("World", Some(n))));
            }
        }
        if a.s.tools {
            for (name, about, family) in crate::more::features() {
                l.push(hit(name, about, crate::more::icon_of(family), 0.0, move |a| a.open_more(family, Some(name))));
            }
            for (group, key, title, about) in crate::settings::every_setting(a) {
                l.push(hit(&title, &format!("A setting · {about}"), "settings", -0.5, move |a| a.open_setting(group, key)));
            }
        }
        // What's new knows a few things by name that have no page of their own.
        for (name, text, icon, go) in crate::tour::everything() {
            if !l.iter().any(|h| h.title.eq_ignore_ascii_case(name)) {
                l.push(hit(name, text, icon, 0.0, go));
            }
        }
        l
    }
    fn turn(&mut self, a: &mut App, d: i32) {
        let n = self.places.len() as i32;
        if n == 0 {
            return;
        }
        self.place = (self.place as i32 + d).rem_euclid(n) as usize;
        a.sound(Sound::Select);
        self.again(a);
    }
    fn again(&mut self, a: &mut App) {
        self.on = 0;
        self.sure = None;
        self.scroll.to = 0.0;
        self.find(a);
    }
    /// Does what a line says. The search goes away first, so what opens lies on the page you came from.
    fn choose(&mut self, a: &mut App, i: usize) {
        let Some(h) = self.hits.get(i) else { return a.sound(Sound::End) };
        if let Some(t) = &h.fill {
            let t = t.clone();
            self.f.set_all(&t);
            a.sound(Sound::Choose);
            return self.again(a);
        }
        if h.sure && self.sure != Some(i) {
            a.sound(Sound::Popup);
            self.on = i;
            self.sure = Some(i);
            return;
        }
        let f = h.act.clone();
        a.sound(Sound::Select);
        a.close(true);
        a.busy_with.push(Box::new(move |a| {
            a.settle();
            a.run(f.clone(), 0);
            false
        }));
    }
    /// What the quick bar shows before you type: what runs, what's next, and what you opened last.
    fn at_first(&self, a: &mut App) -> Vec<Hit> {
        let mut l: Vec<Hit> = a.offers_now().into_iter().map(Hit::from).collect();
        for (p, when) in a.s.opened.clone() {
            if l.len() >= 4 {
                break;
            }
            if let Some(i) = a.item_of(&p) {
                l.push(self.of(a, &i, format!("Opened {}", time_ago(when, a.now)), 0.0));
            }
        }
        let n = 8usize.saturating_sub(l.len()).max(2);
        l.extend(a.offers_to_try(n).into_iter().map(Hit::from));
        l
    }
    fn go(&mut self, a: &mut App, d: i32) {
        let to = (self.on as i32 + d).within(0, (self.hits.len() as i32 - 1).max(0)) as usize;
        a.sound(if to == self.on { Sound::End } else { Sound::Move });
        self.on = to;
        let k = a.m(50.0, 62.0);
        let y = to as f32 * k;
        self.scroll.max = f32::MAX;
        self.scroll.show(y, y + k, self.view, 0.0, 0.0);
        self.sure = None;
    }
}
impl View for Search {
    fn name(&self) -> &'static str {
        "search"
    }
    fn sort(&self) -> Sort {
        Sort::Box
    }
    fn typing(&self) -> bool {
        true
    }
    fn writes(&mut self, _a: &App) -> Option<Writes<'_>> {
        Some(Writes::find(&mut self.f))
    }
    fn closing(&self) -> Sound {
        Sound::Close
    }
    fn hints(&self, a: &App) -> Vec<(Cap, &'static str)> {
        let mut l = vec![(Cap::Text("↑"), ""), (Cap::Text("↓"), "Move"), (Cap::Open, "Open")];
        if a.pad.is_some() {
            l.extend([(Cap::Left, ""), (Cap::Right, "Where to look")]);
        } else {
            l.push((Cap::Text("Tab"), "Where to look"));
        }
        l.push((Cap::Back, "Close"));
        l
    }
    fn changed(&mut self, a: &mut App) {
        if self.begun {
            self.find(a);
            self.on = self.on.min(self.hits.len().saturating_sub(1));
        }
    }
    fn draw(&mut self, a: &mut App) {
        if !self.begun {
            self.begun = true;
            self.find(a);
        }
        // An island a little above the middle of the screen: the line, and what it found hanging below.
        let u = a.u;
        let (w, h) = (a.g.w, a.g.h);
        let wide = (780.0 * u).max(560.0 * a.dpi).min(w - 32.0 * a.dpi);
        let x = ((w - wide) / 2.0).round();
        let pad = 24.0 * u;
        let size = a.m(19.0, 28.0);
        let head = a.m(58.0, 74.0);
        let typed = !self.f.text.trim().is_empty();
        let ch = a.m(28.0, 34.0);
        let chips = if typed || self.place > 0 { ch + 14.0 * u } else { 0.0 };
        let row = a.m(50.0, 62.0);
        // With the keyboard on the screen it moves up out of its way, and shows as many as fit above it.
        let keys = a.typing_top();
        let normal = (h * 0.31 - head / 2.0).max(16.0 * u);
        let to = keys.map_or(normal, |y| normal.min(y - 30.0 * u - head - chips - 4.0 * row).max(16.0 * u));
        let top = a.ui.ease(id("search top"), to, 0.16).round();
        let low = keys.map_or(h - 60.0 * u, |y| y - 30.0 * u);
        let room = ((low - top - head - chips) / row).floor().max(2.0) as usize;
        let rows = self.hits.len().min(room).min(if typed { 7 } else { 4 });
        let list_high = if self.hits.is_empty() { row } else { rows as f32 * row };
        let want = head + chips + list_high + 16.0 * u;
        let high = a.ui.ease(id("search high"), want, 0.16);
        let card = r(x, top, wide, high);
        a.ui.cover(&a.g, card);
        a.g.shadow(card.moved(0.0, 12.0 * u), 36.0 * u, 0.6);
        let round = (head / 2.0).min(28.0 * u);
        a.g.glass(card, round, [0.05, 0.058, 0.078, 0.84], 0.34);

        // The line you type in.
        a.ui.row = 1;
        let cy = card.y + head / 2.0;
        let s = size * 1.05;
        a.g.icon("search", x + pad, cy - s / 2.0, s, 2.2, white(0.75));
        let fid = id("search field");
        a.ui.put(&a.g, fid, r(x, card.y, wide, head), Act::None).first = true;
        let lx = x + pad + s + 14.0 * u;
        let mut right = x + wide - pad;
        if !self.f.text.is_empty() {
            let c = size * 1.2;
            let b = r(right - c, cy - c / 2.0, c, c);
            let key = id("search clear");
            a.ui.put(&a.g, key, b, Act::Tell(1)).mouse_only = true;
            let k = a.ui.ease(key, a.ui.hot(key) as u8 as f32, 0.12);
            a.g.dot(b.cx(), b.cy(), c / 2.0, white(0.14 + 0.14 * k));
            let s = c * 0.5;
            a.g.icon("x", b.cx() - s / 2.0, b.cy() - s / 2.0, s, 2.2, white(0.9));
            right -= c + 14.0 * u;
        }
        // What Ctrl and Enter do with what you've typed.
        if typed && a.pad.is_none() && wide > 600.0 * a.dpi {
            let (ts, ky) = (a.m(11.0, 13.5), a.m(19.0, 24.0));
            let said = a.g.words(if a.s.answers { "Ask Google" } else { "Web" }, font(ts).label(), 200.0 * u);
            right -= said.w;
            a.g.say(&said, right, cy - said.h / 2.0, QUIET);
            let cw = a.g.wide("Ctrl + Enter", font(ts)) + 14.0 * u;
            right -= cw + 7.0 * u;
            a.draw_cap("Ctrl + Enter", r(right, cy - ky / 2.0, cw, ky), ts);
            right -= 14.0 * u;
        }
        self.at = r(lx, cy - size * 1.45 / 2.0, (right - lx).max(80.0 * u), size * 1.45);
        let mut f = std::mem::take(&mut self.f);
        a.draw_field(&mut f, self.at, size, true);
        self.f = f;

        a.g.clip(card);
        let mut y = card.y + head;
        a.g.fill(r(x, y - u, wide, u.max(1.0)), white(0.12));
        // Where to look.
        if chips > 0.0 {
            y += 10.0 * u;
            let t = font(a.m(12.0, 15.0)).label().weight(500);
            let mut cx = x + pad - 6.0 * u;
            for (i, p) in self.places.iter().enumerate() {
                let on = i == self.place;
                let label = last(p);
                let cw = a.g.wide(label, t) + ch * 0.8;
                if cx + cw > x + wide - pad / 2.0 {
                    break;
                }
                let b = r(cx, y, cw, ch);
                let key = id(("search place", i));
                a.ui.put(&a.g, key, b, Act::Tell(100 + i as u32)).mouse_only = true;
                let hot = a.ui.hot(key);
                a.g.block(b, ch, if on { white(0.95) } else { white(if hot { 0.22 } else { 0.1 }) });
                let c = a.g.words(label, t.centre(), cw);
                a.g.say(&c, cx, b.cy() - c.h / 2.0, if on { INK } else { white(1.0) });
                cx += cw + 6.0 * u;
            }
            y += ch + 4.0 * u;
        }
        y += 8.0 * u;
        self.view = list_high;
        let list = r(x, y, wide, (card.bottom() - y - 6.0 * u).max(0.0));
        let at = self.scroll.step(&mut a.ui, self.hits.len() as f32 * row - self.view);
        if self.hits.is_empty() {
            let what = self.f.text.trim();
            let text = if what.is_empty() {
                "Type a word to look for something.".to_string()
            } else if self.place > 0 {
                format!("Nothing found for “{what}” in {}. Press Tab to look everywhere.", last(&self.places[self.place]))
            } else {
                format!("Nothing found for “{what}”. Try fewer letters, or another word.")
            };
            let t = a.g.words(&text, font(a.m(13.5, 17.0)).lines(2), wide - 2.0 * pad);
            a.g.say(&t, x + pad, y + (row - t.h) / 2.0, QUIET);
        }
        a.g.clip(list);
        a.ui.seen = Some(a.g.on_screen(list));
        a.ui.row = 2;
        for (i, q) in self.hits.iter().enumerate() {
            let b = r(x + 8.0 * u, y + i as f32 * row - at, wide - 16.0 * u, row - 2.0 * u);
            if b.bottom() < list.y || b.y > list.bottom() {
                continue;
            }
            let key = id(("found", i));
            {
                let s = a.ui.put(&a.g, key, b, Act::Tell(1000 + i as u32));
                s.mouse_only = true;
                s.alt = q.alt.clone();
            }
            let on = self.on == i;
            let hot = a.ui.hot(key);
            let k = a.ui.ease(
                key,
                if on {
                    0.16
                } else if hot {
                    0.08
                } else {
                    0.0
                },
                0.12,
            );
            if k > 0.002 {
                a.g.block(b, 14.0 * u, white(k));
            }
            let s = row - 14.0 * u;
            let p = r(b.x + 10.0 * u, b.cy() - s / 2.0, s, s);
            let (round, mark) = (10.0 * u, s * 0.5);
            let sure = self.sure == Some(i);
            match &q.src {
                _ if q.colour.is_some() => {
                    a.g.block(p, round, crate::colours::paint_of(q.colour.unwrap()));
                    a.g.frame(p.grow(-0.5 * u), round, u, white(0.25));
                }
                Some(Src::Shell(_)) => {
                    a.g.block(p, round, white(0.1));
                    if let Some(pic) = q.src.as_ref().and_then(|s| a.pics.get(s, Size::Tile)) {
                        a.g.whole(&pic, p.grow(-7.0 * u), 1.0, (0.5, 0.5));
                    } else if q.src.as_ref().is_some_and(|s| a.pics.failed(s, Size::Tile)) {
                        a.g.icon(q.icon, p.cx() - mark / 2.0, p.cy() - mark / 2.0, mark, 2.0, white(0.95));
                    }
                }
                Some(src) => {
                    if if a.ui.keys { on } else { hot } {
                        a.thumb = Some(p);
                    }
                    let src = if a.pics.failed(src, Size::Tile) { Src::Paint("ribbons", q.title.clone(), None) } else { src.clone() };
                    a.art(&src, Size::Tile, p, round, q.at);
                }
                None => {
                    a.g.block(p, round, if sure { LATE } else { white(0.12) });
                    a.g.icon(q.icon, p.cx() - mark / 2.0, p.cy() - mark / 2.0, mark, 2.0, white(0.95));
                }
            }
            let kw = if q.kind.is_empty() {
                0.0
            } else {
                let t = a.g.words(&q.kind, font(a.m(11.0, 14.0)), 200.0 * u);
                a.g.say(&t, b.right() - 14.0 * u - t.w, b.cy() - t.h / 2.0, QUIET);
                t.w + 18.0 * u
            };
            let tx = p.right() + 14.0 * u;
            let tw = (b.right() - 14.0 * u - kw - tx).max(60.0 * u);
            let none = vec![];
            let big = font(a.m(14.0, 19.0)).weight(600);
            let title = if sure {
                a.g.words("Press Enter once more", big, tw)
            } else if q.marked.0 {
                a.g.rich(&q.title, &marks(&q.title, &self.words), big, tw)
            } else {
                a.g.rich(&q.title, &none, big, tw)
            };
            if q.about.is_empty() {
                a.g.say(&title, tx, b.cy() - title.h / 2.0, white(1.0));
                continue;
            }
            let ty = font(a.m(11.5, 15.0));
            let about =
                if q.marked.1 { a.g.rich(&q.about, &marks(&q.about, &self.words), ty, tw) } else { a.g.rich(&q.about, &none, ty, tw) };
            let top = b.cy() - (title.h + about.h) / 2.0;
            a.g.say(&title, tx, top, white(1.0));
            a.g.say(&about, tx, top + title.h, QUIET);
        }
        a.ui.seen = None;
        a.g.unclip();
        a.g.unclip();
        if a.top_view_is_drawn() {
            let l = self.hints(a);
            a.draw_hints(&l);
        }
    }
    fn press(&mut self, a: &mut App, n: u32) {
        if n >= 1000 {
            self.choose(a, n as usize - 1000);
        } else if n == 1 {
            self.f.from = 0;
            self.f.at = self.f.text.len();
            self.f.put("");
            self.again(a);
        } else {
            self.place = n as usize - 100;
            self.again(a);
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        match p.key {
            // Google's AI answers in a small card, without opening a page.
            Key::Enter if p.ctrl => {
                let t = self.f.text.trim().to_string();
                if t.is_empty() {
                    a.sound(Sound::End);
                } else if !p.again {
                    a.close(true);
                    a.busy_with.push(Box::new(move |a| {
                        a.settle();
                        if a.s.answers {
                            a.ask_google(&t)
                        } else {
                            a.web_search(None, &t)
                        }
                        false
                    }));
                }
            }
            Key::Tab => self.turn(a, if p.shift { -1 } else { 1 }),
            Key::Char('q') if p.pad => self.turn(a, -1),
            Key::Char('e') if p.pad => self.turn(a, 1),
            Key::Up if !p.ctrl => self.go(a, -1),
            Key::Down if !p.ctrl => self.go(a, 1),
            Key::PageUp => self.go(a, -6),
            Key::PageDown => self.go(a, 6),
            Key::Enter => {
                if !p.again {
                    self.choose(a, self.on);
                }
            }
            Key::Char('o') if p.pad => {
                if let Some(f) = self.hits.get(self.on).map(|h| h.alt.clone()).filter(|f| f.some()) {
                    a.run(f, 0);
                }
            }
            _ if p.pad => return false,
            _ => {
                return match self.f.key(p, &mut a.os, a.t) {
                    Did::Changed => {
                        self.again(a);
                        true
                    }
                    Did::Nothing => {
                        matches!(p.key, Key::Left | Key::Right | Key::Back | Key::Delete | Key::Char(_) | Key::Space) && !p.ctrl
                    }
                    Did::Line(..) => false,
                    _ => true,
                };
            }
        }
        true
    }
    fn text(&mut self, a: &mut App, t: &str) {
        self.f.put(t);
        self.f.blink = a.t;
        self.again(a);
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.scroll.by(dy * 90.0 * a.u);
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let size = a.m(19.0, 28.0);
        match m {
            Mouse::Down(x, y) if self.at.grow(6.0 * a.u).has(x, y) => {
                let mut f = std::mem::take(&mut self.f);
                a.click_field(&mut f, self.at, size, x, y, false);
                self.f = f;
                self.pull = true;
                true
            }
            Mouse::Move(x, y) if self.pull => {
                let mut f = std::mem::take(&mut self.f);
                a.click_field(&mut f, self.at, size, x, y, true);
                self.f = f;
                true
            }
            Mouse::Up(..) => std::mem::take(&mut self.pull),
            _ => false,
        }
    }
}
impl App {
    pub fn open_search(&mut self) {
        self.open(Search::new());
    }
    /// Starts something from the Start menu.
    pub fn open_program(&mut self, name: &str, target: &str) {
        if self.os.open(target, "") {
            self.sound(Sound::Open);
            self.toasts.with("app-window", format!("Opening {name}…"), Act::None);
        } else {
            self.toasts.problem(format!("{name} couldn't be opened."));
        }
    }
}
