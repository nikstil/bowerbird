//! The section Tools: the study timer, the calendar, colours from pictures, and your fonts.
use crate::{app::*, base::*, boxes::Options, focus::spent, home::*, stars::Part, ui::*};

pub const TOOLS: &str = "Tools";
/// The page of Google's assistant: its name as a tile and as a page, and its address.
pub const GEMINI: &str = "tool:gemini";
const GEMINI_AT: &str = "https://gemini.google.com/app";
/// The sky, opened on the part of your notes where you are.
pub const SKIES: [(&str, &str); 4] = [
    ("sky:World", "Only your world: its places, people and events, and what ties them together."),
    ("sky:School", "Only your studies: your classes and what they have in common."),
    ("sky:Projects", "Only your projects, and the notes they lean on."),
    ("sky:Days", "Your days and loose notes, and what they're about."),
];
/// Its name, its title, its icon, its painting with its colours, and what it does.
/// The tool whose page has this name.
pub fn key_named(view: &str) -> Option<&'static str> {
    ALL.iter().map(|t| t.0).find(|k| *k == view)
}
pub const ALL: [(&str, &str, &str, &str, usize, &str); 114] = [
    (
        "psd",
        "Look inside a PSD",
        "file-image",
        "facets",
        1,
        "A Photoshop file's layers and folders without Photoshop, each as a picture of its own.",
    ),
    ("values", "Flat values", "contrast", "halo", 2, "A picture in a few flat greys, to block in a painting from."),
    ("lightball", "Light ball", "sun", "lights", 4, "A head or a ball under your own lights, such as grey left and red right."),
    ("skin", "Skin mixer", "palette", "ribbons", 5, "Light, middle and shadow skin tones under any light."),
    ("brushes", "Brush shelf", "brush", "weave", 3, "Every brush in your .abr files, each with a real stroke."),
    ("separations", "Shirt separations", "layers", "crest", 0, "A design split into ink colours for screen printing."),
    ("riso", "Riso and halftone", "grid-3x3", "lights", 2, "Print effects with real dots."),
    ("trace", "Trace to vector", "spline", "contours", 1, "A drawing becomes shapes in an SVG file."),
    ("pose", "Pose doll", "user-round", "halo", 3, "A figure to bend and light, that floats over your painting."),
    ("rules", "Rules", "zap", "contours", 4, "When a game starts or at a set time, do something by itself."),
    ("fit", "Make it fit", "gauge", "facets", 5, "A picture, film or sound made small enough for a size limit."),
    ("convert", "Convert", "repeat", "weave", 0, "HEIC, WebP, MOV or Word into the kind you need."),
    ("rename", "Rename many", "pencil", "ribbons", 1, "Many files renamed at once, shown first, with undo."),
    ("ontop", "Keep on top", "pin", "halo", 2, "Any window kept above the others."),
    ("ladder", "Tier ladder", "arrow-up-down", "halo", 3, "Your power tiers as a ladder, with your characters standing on it."),
    ("spell", "Spell lab", "zap", "lights", 4, "Energy and burn for any spell, by your own rules."),
    ("lineages", "Lineage table", "users", "weave", 5, "Every people and creature of your world, side by side."),
    ("factions", "Faction web", "network", "crest", 0, "Your factions and who they're tied to."),
    ("thread", "Pull one thread", "git-fork", "trails", 1, "Take one event away and see what comes loose."),
    ("forms", "Form maker", "file-text", "facets", 2, "Papers from inside your world, stamped and signed."),
    ("posters", "Propaganda posters", "image", "ribbons", 3, "Posters for your factions, in your own words."),
    ("citycut", "City in section", "layers", "contours", 4, "Your city cut through: the street above, what's under below."),
    ("flyover", "Fly over your map", "map", "halo", 5, "Your map in three dimensions, and a landscape for Blender."),
    ("combos", "Combo notebook", "swords", "crest", 0, "Combos drawn as directions and buttons, by character or game."),
    ("sums", "Design sums", "calculator", "facets", 2, "Print sizes, type scales, bleed, ratios and nine more sums."),
    ("sheets", "Paper and patterns", "layout-grid", "weave", 3, "Grids, guides, storyboard and swatch sheets, gradients and noise."),
    ("picturelab", "Picture lab", "image", "halo", 4, "Notan, value and colour maps, crops, resize, watermark and more."),
    ("reports", "Vault reports", "file-text", "contours", 5, "Orphan notes, conflicts, glossary, quest hooks and more."),
    ("disk", "Files and drives", "hard-drive", "ribbons", 0, "Big files, sorting downloads, zip, checksums and more."),
    ("gametools", "Games and controller", "gamepad-2", "lights", 1, "Button and drift tests, save backups, a speedrun timer."),
    ("joys", "Drills and small joys", "dices", "crest", 2, "Value and colour drills, gesture timer, dice, prompts."),
    ("trainer", "Input trainer", "gamepad-2", "lights", 1, "What you press, as you press it, against your combo with its timing."),
    ("mods", "Mod snapshot", "layers", "weave", 2, "Your mod lists before and after, for when a game breaks."),
    ("measure", "Measure from a photo", "ruler", "facets", 3, "Mark one thing you know, such as a door, and measure the rest."),
    ("camera", "Photo to camera", "camera", "contours", 4, "Draw along a photo's walls and get a matching Blender camera."),
    ("realsize", "Real-size check", "box", "halo", 5, "Finds the four-metre chair in a .blend before you light it."),
    ("samples", "Fewest samples", "gauge", "ribbons", 0, "Renders the middle at several settings; pick the lowest clean one."),
    ("slow", "What makes it slow", "zap", "weave", 1, "The heaviest objects and largest textures of a .blend."),
    ("skies", "Skies on a shelf", "sun", "lights", 2, "Your HDRI skies as mirror balls, side by side."),
    ("projboard", "Project board", "layers", "crest", 3, "Your projects' to-dos in To do, Doing and Done, dragged between."),
    ("internships", "Internships", "landmark", "contours", 4, "Where you applied, who answered and what's next."),
    ("commands", "Voice commands", "mic", "halo", 4, "Press F8 and say “open Blender”, “go to Games” or “pause music”."),
    ("phone", "Send to phone", "smartphone", "lights", 2, "A code your phone scans to get a file or a link from this computer."),
    ("knows", "Who knows what", "eye", "halo", 1, "What each character knows in the year you pick."),
    ("trade", "Trade routes", "route", "atlas", 3, "Goods moving between the places on your map."),
    ("feasts", "Festivals", "calendar", "aurora", 5, "Holy days and feasts on your world's own calendar."),
    ("wardrobe", "Wardrobe", "palette", "ribbons", 4, "Clothing and colours for each culture."),
    ("buildings", "Building styles", "house", "crest", 2, "What houses look like in each region, with pictures."),
    ("meetings", "Chance meetings", "dices", "lights", 0, "A random encounter from your places and peoples."),
    ("story", "Story so far", "book-open", "horizon", 1, "A page for someone new to your world, made from your notes."),
    ("model", "Model viewer", "move", "facets", 2, "Turn a model around: .glb, .obj, .stl, and .blend or .fbx through Blender."),
    ("turntable", "Turntable", "rotate-cw", "trails", 4, "One press, and Blender films your model turning. The film is saved beside it."),
    ("materials", "Material shelf", "circle-dot", "lights", 1, "Every material in a .blend on its own ball, to browse."),
    ("guess", "Render guess", "timer", "horizon", 0, "How long an animation will take to render, from timing one frame of it."),
    (
        "printcheck",
        "Print check",
        "scan",
        "weave",
        3,
        "Drop your artwork on it: whether it's sharp enough for A4 or a poster, has bleed, and has colours ink can print.",
    ),
    ("kerning", "Kerning game", "type", "halo", 5, "Space a word by hand and see how close you get to the type designer's spacing."),
    (
        "explain",
        "Explain it back",
        "message-circle-more",
        "halo",
        1,
        "Explain a topic from memory, then see what your note has that you left out.",
    ),
    ("sprint", "Answer sprint", "timer", "trails", 3, "An exam question and five minutes to outline the answer."),
    ("mixups", "Mix-ups", "repeat", "weave", 0, "The cards you keep getting wrong, each beside the one it looks like."),
    ("duel", "Movement duel", "layers", "horizon", 4, "Two design movements side by side, and a quiz on telling them apart."),
    ("today", "Today's note", "notebook-pen", "ribbons", 2, "A page for today, made when you first open it. Ctrl+D from anywhere."),
    ("reader", "Reader", "file-text", "weave", 1, "Your PDFs, each opened at the page you stopped on."),
    ("mockup", "Mockups", "image", "lights", 3, "Your design as a framed poster, on a tote bag, on a phone and on a book."),
    ("stress", "Logo stress test", "scan-eye", "halo", 5, "Your logo tiny, in one colour, reversed, on a photograph and blurred."),
    ("critique", "Critique", "pin", "trails", 0, "Pin numbered comments on your work, tick a checklist, see it in grey."),
    ("present", "Crit presenter", "presentation", "horizon", 2, "Your work full screen, with a three-minute speaking clock."),
    ("causes", "Cause chains", "route", "trails", 4, "Link your world's events: what happened because of what."),
    ("canon", "Canon", "square-check", "weave", 2, "Mark each part of your world as settled or still a draft."),
    ("queue", "Render queue", "play", "lights", 0, "Line up .blend files and they're rendered one after another while you're away."),
    ("coach", "Shortcut coach", "keyboard", "halo", 3, "One Blender or Photoshop shortcut a day, and a quiz on the ones you know."),
    ("bower", "The bower", "award", "ribbons", 4, "Your bird's collection: something new for everything you finish."),
    ("couch", "Couch mode", "gamepad-2", "horizon", 1, "Use your controller as a mouse and keyboard in other programs."),
    ("whereami", "Where was I", "flag", "trails", 5, "When a game closes, note where you got to, and see it next time."),
    (
        "session",
        "Study session",
        "graduation-cap",
        "trails",
        1,
        "One press starts the timer, a sound and today's cards, and at the end it shows what you did.",
    ),
    (
        "boards",
        "Boards",
        "layout-dashboard",
        "weave",
        8,
        "Pictures, notes, links and thoughts on one big board: a moodboard, a mind map or your whole world.",
    ),
    (
        "practise",
        "Practise",
        "square-stack",
        "halo",
        1,
        "Cards from your notes. Each one comes back just before you'd forget it, and all of them before the exam.",
    ),
    ("scenes", "Scenes", "clapperboard", "crests", 6, "Sets up the look, the sounds, a timer, your notes and programs with one press."),
    (
        "quick",
        "Quick bar",
        "zap",
        "trails",
        0,
        "One line for everything: a sum, a size, a timer, a colour, your notes and programs. With its own key it opens over whatever you're doing.",
    ),
    (
        "mini",
        "Mini window",
        "picture-in-picture",
        "forest",
        5,
        "A small card that stays above other programs: your timer, what plays, the soundscape and what's next.",
    ),
    (
        "plan",
        "Day plan",
        "calendar-clock",
        "horizon",
        10,
        "Today as hours: pull your to-dos onto them, or let the app plan it. Lectures come back every week by themselves.",
    ),
    (
        "sky",
        "Sky of notes",
        "orbit",
        "aurora",
        1,
        "All your notes as one picture that grows with them: trails in a night sky, a city, a library, an airport and six more looks.",
    ),
    (
        "times",
        "Timeline",
        "hourglass",
        "trails",
        5,
        "Everything with a year on one line: the events of your world, or the movements and works in your study cards. You can also put them in order as a game.",
    ),
    (
        "habits",
        "Habits",
        "repeat",
        "crests",
        2,
        "Small things you want to do again and again. One press a day, and you see how long you've kept it up.",
    ),
    (
        "year",
        "Your year",
        "grid-3x3",
        "facets",
        1,
        "A square for every day: the more you did, the brighter. To-dos, study time, cards, notes and habits.",
    ),
    (
        "time",
        "Time",
        "clock",
        "horizon",
        3,
        "How long you played each game, and used each program if you want that. It never leaves this computer.",
    ),
    (
        "changed",
        "What changed",
        "history",
        "contours",
        4,
        "Every note that changed today, yesterday and before that. What this app changed can be taken back.",
    ),
    (
        "checkup",
        "Check-up",
        "list-checks",
        "weave",
        2,
        "Goes through all your notes and finds what's broken: links that lead nowhere, missing pictures, double names. One press puts it right.",
    ),
    ("focus", "Focus", "timer", "halo", 2, "A study timer. It says when it's time for a break, and remembers what you worked on."),
    ("calendar", "Calendar", "calendar", "crest", 6, "Your to-dos, exams and lectures, day by day."),
    ("colours", "Colours", "palette", "aurora", 10, "Take the colours out of any picture, ready for Photoshop, Illustrator or a website."),
    (
        "wheel",
        "Colour wheel",
        "blend",
        "halo",
        10,
        "What goes with a colour: opposite, neighbours, three or four, on the painter's wheel or the screen's. Take the first one from anywhere on your screen.",
    ),
    (
        "ambient",
        "Ambient",
        "moon-star",
        "aurora",
        11,
        "A large clock over a slow picture, with the rain and what's next. For a second screen, or while you're away.",
    ),
    ("news", "What's new", "sparkles", "aurora", 6, "What came with the last versions, and which of it you've tried."),
    ("fonts", "Fonts", "case-sensitive", "contours", 4, "Every font on this computer, shown with your own words."),
    (
        "scapes",
        "Soundscapes",
        "cloud-rain",
        "lights",
        1,
        "Rain on the window, a night train, a campfire: to study with, or to fall asleep to.",
    ),
    (
        "looks",
        "Look studio",
        "wand-sparkles",
        "facets",
        7,
        "Colours, background, weather, corners and fonts: make the menu look like yours.",
    ),
    (
        "sounds",
        "Sound studio",
        "audio-waveform",
        "ribbons",
        7,
        "Change every sound of the menu, or take a whole set. It says whether they fit together.",
    ),
    (
        "gemini",
        "Gemini",
        "message-circle-more",
        "halo",
        6,
        "Google's assistant, inside the app. Your chat stays where you left it while you do other things.",
    ),
    ("browser", "Browser", "globe", "lights", 5, "Browse the internet inside the app, with the ads kept out."),
    (
        "snip",
        "Screen snip",
        "scissors",
        "trails",
        3,
        "Take part of the screen, draw on it, then keep it in a note, float it or copy it. Ctrl + Shift + S.",
    ),
    (
        "layouts",
        "Window layouts",
        "app-window",
        "lights",
        2,
        "Your floating windows kept under a name, like Study or Build, and back in place with one press.",
    ),
    ("revise", "Revision plan", "list-checks", "trails", 1, "Your exam topics, spread over the days left. What you miss moves on."),
    ("recall", "Picture cards", "images", "lights", 6, "Design work with part covered: name it, who made it, when and the movement."),
    (
        "slide",
        "Slide catcher",
        "clipboard",
        "halo",
        2,
        "Copy a lecture slide, then press this: its words are read and kept, so the search finds them.",
    ),
    (
        "cartography",
        "Map studio",
        "mountain",
        "lights",
        3,
        "Draw coasts, rivers and borders. The drawing becomes your world's map, for your places.",
    ),
    (
        "kin",
        "Family trees",
        "users",
        "lights",
        3,
        "Family trees and faction charts, drawn from what your world's notes say about each other.",
    ),
    ("portfolio", "Portfolio", "file-text", "lights", 3, "Pick your best work, say a few words, and get a page and a PDF to show people."),
    ("writing", "Writing mode", "pencil", "lights", 3, "Only your words, soft keys and a word goal. In any note: Ctrl+Shift+W."),
    ("sketch", "Sketch pad", "pencil", "lights", 3, "Draw with the mouse or a pen and put it in a note. In any note: Ctrl+Shift+D."),
    ("voice", "Voice note", "mic", "lights", 3, "Hold F9 and talk, or press it and press it again. It lands in your Inbox."),
    (
        "mirror",
        "Float a window",
        "picture-in-picture-2",
        "lights",
        3,
        "A live view of another program's window that stays on top, like a render while you work.",
    ),
    ("desk", "Desk", "clock", "lights", 3, "The time, what's coming and what's left to do, on your second screen."),
    ("guide", "Show me around", "sparkles", "lights", 3, "The main things, one card at a time."),
    ("work", "Work shelf", "layers", "halo", 4, "Your latest Blender and Photoshop files, with their pictures. One press opens them."),
];

impl App {
    pub fn tool_item(&self, which: &str) -> Option<Item> {
        // The sky on one part of your notes.
        if let Some((key, text)) = SKIES.iter().find(|s| s.0 == which) {
            let sky = self.tool_item("sky")?;
            return Some(Item { id: format!("tool:{key}"), what: What::Tool(key), text: text.to_string(), ..sky });
        }
        let t = ALL.iter().find(|t| t.0 == which)?;
        Some(Item {
            section: TOOLS.into(),
            label: "Tool".into(),
            text: t.5.into(),
            ..self.plain_item(&format!("tool:{}", t.0), t.1, What::Tool(t.0), t.2, t.3, Some(t.4))
        })
    }
    pub fn tool_items(&self) -> Vec<Item> {
        crate::groups::in_order().into_iter().filter_map(|k| self.tool_item(k)).map(|i| Item { fixed: true, ..i }).collect()
    }
    /// What a tool wants to say right now, in a word or two on its tile.
    pub fn live_word(&mut self, which: &str) -> Option<String> {
        let today = self.now.div_euclid(DAY);
        let some = |n: usize, t: String| (n > 0).then_some(t);
        match which {
            "focus" => self.timer.as_ref().map(|r| crate::focus::digits(r.left)),
            "calendar" => {
                let n = self.facts.todos.iter().filter(|t| t.due.is_some_and(|d| d.at.div_euclid(DAY) <= today)).count();
                some(n, format!("{n} due"))
            }
            "practise" => {
                let n = self.cards_today().0;
                some(n, amount(n, "card"))
            }
            "plan" => self.next_said().map(|x| x.0),
            "checkup" => self.check_said(),
            "scapes" => self.scape_plays().then(|| self.scape_name()),
            "scenes" => self.s.scenes.on.as_ref().map(|b| b.name.clone()),
            "habits" => {
                let l = &self.s.daily.habits;
                let done = l.iter().filter(|h| h.days.contains(&today)).count();
                some(l.len(), if done == l.len() { "All done".into() } else { format!("{done} of {}", l.len()) })
            }
            "mini" => self.pane_open(crate::panes::Which::Mini).then(|| "On".into()),
            "session" => (self.s.session.on && self.timer_runs()).then(|| "Running".into()),
            "time" => {
                let n: u32 = self.s.used.days.get(&today).map_or(0, |d| d.values().sum());
                (n >= 60).then(|| spent(n))
            }
            _ => None,
        }
    }
    /// Google's assistant on a page inside the app. It's still there, with your chat, when you come back.
    pub fn open_gemini(&mut self) {
        // The same key takes you back.
        if self.top_view().is_some_and(|v| v.name() == "web") && self.web.open_id().as_deref() == Some(GEMINI) {
            return self.close(false);
        }
        self.s.add("gemini");
        let own = crate::store::Own { target: GEMINI_AT.into(), title: "Gemini".into(), kind: "site".into(), ..Default::default() };
        let mut page = crate::things::own_thing(&own, self.now, &self.data);
        page.id = GEMINI.into();
        self.show_main();
        self.open_web(&std::rc::Rc::new(page), None);
    }
    pub fn open_tool(&mut self, which: &str) {
        let (tool, part) = which.split_once(':').map_or((which, None), |w| (w.0, Part::ALL.into_iter().find(|p| p.name() == w.1)));
        self.s.tools_used.insert(tool.into());
        *self.s.tool_uses.entry(tool.into()).or_default() += 1;
        self.s.dirty = true;
        match tool {
            "gemini" => self.open_gemini(),
            "browser" => self.open_browser(),
            "snip" => self.snip(),
            "layouts" => self.open_layouts(),
            "work" => self.open_work(),
            "guide" => self.open_guide(),
            "mirror" => self.pick_mirror(),
            "desk" => self.open_desk(),
            "voice" => self.voice(),
            "sketch" => self.open_sketch(None),
            "writing" => self.open_writing(),
            "portfolio" => self.open_portfolio(),
            "kin" => self.open_kin(),
            "cartography" => self.open_cartography(),
            "knows" => self.open_world(0),
            "trade" => self.open_world(1),
            "feasts" => self.open_world(2),
            "wardrobe" => self.open_world(3),
            "buildings" => self.open_world(4),
            "meetings" => self.open_world(5),
            "story" => self.open_world(6),
            "phone" => self.choose_for_phone(),
            "commands" => self.voice_command(),
            "printcheck" => self.open_printcheck(None),
            "model" => self.open_model(None),
            "turntable" => self.open_blender(crate::blender::Kind::Turntable),
            "materials" => self.open_blender(crate::blender::Kind::Materials),
            "guess" => self.open_blender(crate::blender::Kind::Guess),
            "kerning" => self.open_kerning(),
            "projboard" => self.page(crate::columns::ColumnsPage::new(crate::columns::Kind::Projects)),
            "internships" => self.page(crate::columns::ColumnsPage::new(crate::columns::Kind::Work)),
            "measure" | "camera" | "realsize" | "samples" | "slow" | "skies" => {
                if let Some(k) = key_named(which) {
                    self.open_shop3d(k)
                }
            }
            "combos" | "trainer" | "mods" => {
                if let Some(k) = key_named(which) {
                    self.open_gaming(k)
                }
            }
            "ladder" | "spell" | "lineages" | "factions" | "thread" | "forms" | "posters" | "citycut" | "flyover" => {
                if let Some(k) = key_named(which) {
                    self.open_lore(k)
                }
            }
            "rules" | "fit" | "convert" | "rename" | "ontop" => {
                if let Some(k) = key_named(which) {
                    self.open_laptop(k)
                }
            }
            "psd" | "values" | "lightball" | "skin" | "brushes" | "separations" | "riso" | "trace" | "pose" => {
                if let Some(k) = key_named(which) {
                    self.open_paint(k)
                }
            }
            "sums" | "sheets" | "picturelab" | "reports" | "disk" | "gametools" | "joys" => self.open_more(which, None),
            "explain" => self.open_study(0),
            "sprint" => self.open_study(1),
            "mixups" => self.open_study(2),
            "duel" => self.open_duel(),
            "today" => self.open_today(),
            "reader" => self.open_reader(None),
            "mockup" => self.open_mockup(),
            "stress" => self.open_stress(),
            "critique" => self.open_critique(),
            "present" => self.open_present(),
            "causes" => self.open_world(7),
            "canon" => self.open_world(8),
            "queue" => self.open_queue(),
            "coach" => self.open_coach(),
            "couch" => self.open_couch(),
            "bower" => self.open_bower(),
            "whereami" => self.open_whereami(),
            "slide" => self.catch_slide(),
            "revise" => self.open_revise(),
            "recall" => self.open_recall(),
            "habits" => self.open_habits(),
            "year" => self.open_year(),
            "changed" => self.open_changed(),
            "checkup" => self.open_checkup(),
            "session" => self.open_session(None),
            "news" => self.open_news(),
            "wheel" => self.open_wheel(None),
            "ambient" => self.open_ambient(false),
            "time" => self.open_time(),
            "plan" => self.open_plan(None),
            "sky" => self.open_sky_on(part, None),
            "times" => self.open_times(None),
            "quick" => self.quick_bar(),
            "mini" => {
                self.switch_mini();
                self.renew_info();
            }
            "focus" => self.open_focus(None),
            "calendar" => self.open_calendar(None),
            "colours" => self.open_colours(None),
            "sounds" => self.open_studio(None),
            "scapes" => self.open_scapes(),
            "looks" => self.open_looks(),
            "scenes" => self.open_scenes(),
            "practise" => self.open_practise(None),
            "boards" => self.open_boards(),
            _ => self.open_fonts(),
        }
    }
    pub fn tool_options(&self, o: &mut Options, which: &'static str) {
        o.add("arrow-right", "Open", move |a| a.open_tool(which));
        match which {
            "focus" if self.timer.is_none() => o.add("play", "Start the timer", |a| {
                a.timer_start();
                a.open_focus(None);
            }),
            "calendar" => o.add("list-plus", "Add a to-do…", |a| a.add_todo(None)),
            "colours" => o.add("clipboard-paste", "Colours of a copied picture", |a| a.colours_paste()),
            "scapes" => {
                o.add(if self.scape_plays() { "square" } else { "play" }, if self.scape_plays() { "Stop it" } else { "Play it" }, |a| {
                    a.switch_scape()
                })
            }
            _ => {}
        }
        o.gap();
    }
    pub fn tool_info(&mut self, which: &str, info: &mut Info, more: Button) {
        let button =
            |label: &str, icon: Option<&'static str>, act: Act| Button { key: id(("tool", label)), label: label.into(), icon, act };
        let facts = self.facts.clone();
        let row = |key: &'static str, title: &str, cards: Vec<Card>| Row { key, title: title.into(), widgets: false, cards };
        match which {
            "focus" => {
                let days = self.studied_days(7);
                let (today, week) = (self.studied_on(self.now.div_euclid(DAY)), days.iter().map(|d| d.1).sum::<u32>());
                let mut meta = vec![];
                if today >= 60 {
                    meta.push(format!("{} today", spent(today)));
                }
                if week >= 60 && week > today {
                    meta.push(format!("{} in 7 days", spent(week)));
                }
                info.meta = meta.join("   ·   ");
                let on = self.timer.is_some();
                info.buttons = vec![button(if on { "Show" } else { "Open" }, None, act(|a| a.open_focus(None)))];
                if !on {
                    info.buttons.push(button(
                        &format!("Start {} minutes", self.s.timer.minutes),
                        Some("play"),
                        act(|a| {
                            a.timer_start();
                            a.open_focus(None);
                        }),
                    ));
                }
                let mut cards = vec![];
                if week >= 60 {
                    cards.push(Self::card("tool week", (290.0, 190.0), Face::Studied, act(|a| a.open_focus(None))));
                }
                let done = self.studied_for(&days);
                for s in self.subjects() {
                    let n = done.iter().find(|x| x.0 == s.id).map_or(0, |x| x.1);
                    let (i, at) = (s.id.clone(), self.focal(&s.id));
                    cards.push(Self::card(
                        ("subject card", &s.id),
                        (196.0, 130.0),
                        Face::Note { kicker: if n >= 60 { spent(n) } else { String::new() }, title: s.title, src: s.src, at },
                        act(move |a| a.open_focus(Some(&i))),
                    ));
                }
                info.rows.push(row("subjects", "Work on", cards));
            }
            "calendar" => {
                info.meta = long_date(self.now);
                info.buttons = vec![
                    button("Open", None, act(|a| a.open_calendar(None))),
                    button("Add a to-do", Some("plus"), act(|a| a.add_todo(None))),
                ];
                let mut l: Vec<(i64, Card)> = facts.exams.iter().take(6).map(|e| (e.due.at, self.exam_card(e))).collect();
                let list = self.with_done(facts.todos.iter().filter(|t| t.due.is_some()).take(14).cloned().collect(), None);
                let at: Vec<i64> = list.iter().map(|t| t.due.map_or(i64::MAX, |d| d.at)).collect();
                l.extend(at.into_iter().zip(self.todo_cards(list, true)).filter(|x| x.0 < i64::MAX));
                l.sort_by_key(|x| x.0);
                info.rows.push(row("coming", "Coming up", l.into_iter().take(14).map(|x| x.1).collect()));
            }
            "colours" => {
                let n = self.s.palettes.len();
                if n > 0 {
                    info.meta = amount(n, "palette");
                }
                info.buttons = vec![
                    button("Choose a picture", None, act(|a| a.open_colours(None))),
                    button("Paste one", Some("clipboard-paste"), act(|a| a.colours_paste())),
                ];
                info.rows.push(row(
                    "palettes",
                    "Palettes you kept",
                    self.s
                        .palettes
                        .iter()
                        .take(16)
                        .enumerate()
                        .map(|(i, p)| {
                            Self::card(
                                ("palette card", i, &p.name),
                                (270.0, 176.0),
                                Face::Palette { name: p.name.clone(), colours: p.colours.clone() },
                                act(move |a| a.open_palette(i)),
                            )
                        })
                        .collect(),
                ));
            }
            "practise" => {
                let (n, first) = self.cards_today();
                info.meta = if n > 0 { format!("{n} for today") } else { String::new() };
                info.buttons = vec![button("Open", None, act(|a| a.open_practise(None)))];
                if let Some(d) = first {
                    let p = d.id.clone();
                    info.buttons.push(button("Start", Some("play"), act(move |a| a.start_cards(&p))));
                }
                info.rows.push(row(
                    "decks",
                    "Decks",
                    self.decks()
                        .into_iter()
                        .take(12)
                        .map(|d| {
                            let p = self.plan_of(&d);
                            let id_ = d.id.clone();
                            Self::card(
                                ("deck card", &d.id),
                                (226.0, 140.0),
                                Face::Note {
                                    kicker: if p.today() > 0 { format!("{} for today", p.today()) } else { String::new() },
                                    src: self.deck_art(&d),
                                    title: d.name.clone(),
                                    at: (0.5, 0.5),
                                },
                                act(move |a| a.open_practise(Some(&id_))),
                            )
                        })
                        .collect(),
                ));
            }
            "scenes" => {
                let on = self.s.scenes.on.as_ref().map(|b| b.name.clone());
                info.meta = on
                    .as_ref()
                    .map(|n| format!("{n} is on"))
                    .or(self.usual_scene().map(|s| format!("You often start {} around now", s.name)))
                    .unwrap_or_default();
                info.buttons = vec![button("Open", None, act(|a| a.open_scenes()))];
                if on.is_some() {
                    info.buttons.push(button(
                        "End it",
                        Some("square"),
                        act(|a| {
                            a.end_scene();
                            a.renew_info();
                        }),
                    ));
                }
                info.rows.push(row(
                    "scenes",
                    "Scenes",
                    self.s
                        .scenes
                        .list
                        .iter()
                        .map(|s| {
                            let n = s.name.clone();
                            Self::card(
                                ("scene card", &s.name),
                                (226.0, 140.0),
                                Face::Note { kicker: String::new(), src: s.src(), title: s.name.clone(), at: (0.5, 0.5) },
                                act(move |a| {
                                    if let Some(i) = a.scene_called(&n) {
                                        a.start_scene(i);
                                    }
                                }),
                            )
                        })
                        .collect(),
                ));
            }
            "boards" => {
                let l = self.board_list();
                info.meta = if l.is_empty() { String::new() } else { amount(l.len(), "board") };
                info.buttons = vec![button("Open", None, act(|a| a.open_boards()))];
                info.rows.push(row("boards", "Your boards", l.into_iter().take(12).map(|p| self.board_tile(&p)).collect()));
            }
            "plan" => {
                let l = self.day_of(self.today());
                info.meta = match self.next_thing() {
                    Some(p) => format!("{} at {}", p.title, crate::plan::time(p.from)),
                    None if l.is_empty() => String::new(),
                    None => "Nothing more today".into(),
                };
                info.buttons = vec![
                    button("Open", None, act(|a| a.open_plan(None))),
                    button(
                        "Plan it for me",
                        Some("wand-sparkles"),
                        act(|a| {
                            a.open_plan(None);
                            a.settle();
                            let d = a.today();
                            a.plan_for_me(d);
                        }),
                    ),
                ];
            }
            "habits" => {
                let today = self.now.div_euclid(DAY);
                let (n, done) = (self.s.daily.habits.len(), self.s.daily.habits.iter().filter(|h| h.days.contains(&today)).count());
                if n > 0 {
                    info.meta = format!("{done} of {n} done today");
                }
                info.buttons =
                    vec![button("Open", None, act(|a| a.open_habits())), button("New habit", Some("plus"), act(|a| a.edit_habit(None)))];
                info.rows.push(row("habits", "Today", self.daily_cards("habits").unwrap_or_default()));
            }
            "year" => {
                info.buttons = vec![button("Open", None, act(|a| a.open_year()))];
                info.rows.push(row("year", "The last months", self.daily_cards("year").unwrap_or_default()));
            }
            "time" => {
                let today = self.now.div_euclid(DAY);
                let n: u32 = self.s.used.days.get(&today).map_or(0, |d| d.values().sum());
                info.meta = if n >= 60 { format!("{} today", spent(n)) } else { String::new() };
                info.buttons = vec![button("Open", None, act(|a| a.open_time()))];
            }
            "session" => {
                let on = self.s.session.on && self.timer_runs();
                info.buttons = vec![button(if on { "Show" } else { "Open" }, None, act(|a| a.open_session(None)))];
                if let Some(e) = facts.exams.first() {
                    let n = days_between(self.now, e.due.at);
                    info.meta =
                        if n <= 0 { format!("{} is today", e.title) } else { format!("{} in {}", e.title, amount(n as usize, "day")) };
                }
            }
            "news" => {
                let (n, all) = self.news_tried();
                info.meta = format!("{n} of {all} tried");
                info.buttons = vec![button("Open", None, act(|a| a.open_news()))];
            }
            "wheel" => {
                info.buttons = vec![
                    button("Open", None, act(|a| a.open_wheel(None))),
                    button("From the screen", Some("pipette"), act(|a| a.pick_colour())),
                ];
                let l: Vec<String> = self.s.picked.iter().take(8).cloned().collect();
                if !l.is_empty() {
                    let first = crate::colours::parse(&l[0]);
                    info.rows.push(row(
                        "picked",
                        "Taken from the screen",
                        vec![Self::card(
                            "picked",
                            (330.0, 140.0),
                            Face::Palette { name: "The last ones".into(), colours: l },
                            act(move |a| a.open_wheel(first)),
                        )],
                    ));
                }
            }
            "ambient" => info.buttons = vec![button("Start", None, act(|a| a.open_ambient(false)))],
            "changed" => {
                let today = self.now.div_euclid(DAY);
                let n = self.v.notes.values().filter(|n| n.time.div_euclid(DAY) == today).count();
                info.meta = if n > 0 { format!("{} today", amount(n, "note")) } else { "Nothing yet today".into() };
                info.buttons = vec![button("Open", None, act(|a| a.open_changed()))];
            }
            "checkup" => {
                let n = self.check_said().map(|_| self.to_check().len());
                info.meta = match n {
                    None => String::new(),
                    Some(0) => "All in order".into(),
                    Some(1) => "One thing to look at".into(),
                    Some(n) => format!("{n} things to look at"),
                };
                info.buttons = vec![button("Look through them", None, act(|a| a.open_checkup()))];
            }
            t if t.starts_with("sky") => {
                if t == "sky" {
                    let (n, l) = self.sky_count();
                    info.meta = format!("{}, {}", amount(n, "note"), amount(l, "link"));
                }
                let t = t.to_string();
                info.buttons = vec![button("Open", None, act(move |a| a.open_tool(&t)))];
            }
            "times" => {
                let l = self.time_lines();
                info.meta = match l.len() {
                    0 => String::new(),
                    1 => l[0].about(),
                    n => format!("{n} timelines"),
                };
                info.buttons = vec![button("Open", None, act(|a| a.open_times(None)))];
                if l.len() > 1 {
                    info.buttons.push(button("Choose one", Some("layers"), act(|a| a.choose_line())));
                }
            }
            "quick" => {
                info.meta = if self.s.quick_key.is_empty() { "It has no key yet".into() } else { self.s.quick_key.replace('+', " + ") };
                info.buttons = vec![
                    button("Open", None, act(|a| a.quick_bar())),
                    button(
                        if self.s.quick_key.is_empty() { "Give it a key" } else { "Change its key" },
                        Some("keyboard"),
                        act(|a| a.open_settings_named("Keys")),
                    ),
                ];
            }
            "mini" => {
                let on = self.pane_open(crate::panes::Which::Mini);
                info.meta = if on { "It's there while you use other programs".into() } else { String::new() };
                info.buttons = vec![
                    button(
                        if on { "Close it" } else { "Open" },
                        None,
                        act(|a| {
                            a.switch_mini();
                            a.renew_info();
                        }),
                    ),
                    button(
                        if self.s.mini.comes { "Comes with the timer: on" } else { "Comes with the timer: off" },
                        Some("timer"),
                        act(|a| {
                            a.s.mini.comes = !a.s.mini.comes;
                            a.s.dirty = true;
                            a.sound(if a.s.mini.comes { crate::sounds::Sound::Tick } else { crate::sounds::Sound::Untick });
                            a.renew_info();
                        }),
                    ),
                ];
            }
            "looks" => {
                info.meta = self.look_name();
                info.buttons = vec![button("Open", None, act(|a| a.open_looks()))];
            }
            "scapes" => {
                let on = self.scape_plays();
                info.meta = if on { format!("{} plays", self.scape_name()) } else { self.scape_name() };
                info.buttons = vec![
                    button("Open", None, act(|a| a.open_scapes())),
                    button(
                        if on { "Stop" } else { "Play" },
                        Some(if on { "square" } else { "play" }),
                        act(|a| {
                            a.switch_scape();
                            a.renew_info();
                        }),
                    ),
                ];
                let names: Vec<String> = self
                    .s
                    .scape
                    .own
                    .iter()
                    .map(|m| m.name.clone())
                    .chain(crate::scapes::mix::PLACES.iter().map(|p| p.name.to_string()))
                    .collect();
                info.rows.push(row(
                    "places",
                    "Places",
                    names
                        .into_iter()
                        .map(|n| {
                            let go = n.clone();
                            Self::card(
                                ("place card", &n),
                                (226.0, 140.0),
                                Face::Note {
                                    kicker: String::new(),
                                    src: crate::scapes::page::place_art(&n),
                                    title: n.clone(),
                                    at: (0.5, 0.5),
                                },
                                act(move |a| {
                                    a.play_place(&go);
                                    a.sound(crate::sounds::Sound::Choose);
                                    a.renew_info();
                                }),
                            )
                        })
                        .collect(),
                ));
            }
            "sounds" => {
                let n = (0..crate::studio::bench::COUNT).filter(|i| self.bench.changed(*i)).count();
                info.meta = if !self.bench.set.is_empty() {
                    self.bench.set.clone()
                } else if n > 0 {
                    format!("{} changed", amount(n, "sound"))
                } else {
                    "As they came".into()
                };
                info.buttons = vec![button("Open", None, act(|a| a.open_studio(None)))];
            }
            // Every other tool: its own page, and nothing more on the tile.
            k if k != "fonts" => {
                if let Some(k) = key_named(k) {
                    info.buttons = vec![button("Open", None, act(move |a| a.open_tool(k)))];
                }
            }
            _ => {
                // favourites that were uninstalled wait until they're back
                let mut l = self.s.loved_fonts.clone();
                l.retain(|n| self.g.has_family(n));
                if !l.is_empty() {
                    info.meta = amount(l.len(), "favourite");
                }
                info.buttons = vec![button("Open", None, act(|a| a.open_fonts()))];
                let mut l2 = l.clone();
                l2.sort_by(|a, b| natural(a, b));
                let cards = l2
                    .iter()
                    .take(24)
                    .map(|n| {
                        let (one, all) = (n.clone(), l2.clone());
                        Self::card(
                            ("font tile", n),
                            (270.0, 180.0),
                            Face::Font { name: n.clone() },
                            act(move |a| a.open_font(&one, all.clone())),
                        )
                    })
                    .collect();
                info.rows.push(row("fonts", "Your favourites", cards));
            }
        }
        info.buttons.push(more);
    }
}

#[cfg(test)]
mod every_tool {
    #[test]
    fn has_an_icon_that_exists() {
        for t in super::ALL {
            assert!(crate::icons::ICONS.iter().any(|i| i.0 == t.2), "{} wants the icon {}", t.0, t.2);
        }
    }
}
