//! What's new: every new thing as a card that leads to it, with a mark on the ones you've tried.
use crate::base::Within;
use crate::{
    app::*,
    gfx::*,
    pages::{Body, page_key},
    pics::Src,
    ui::*,
};

struct New {
    /// The counter that says whether you've tried it.
    count: &'static str,
    title: &'static str,
    text: &'static str,
    icon: &'static str,
    art: (&'static str, usize),
    /// The key that opens it from the menu.
    key: &'static str,
    go: fn(&mut App),
}
/// "2.1"
pub const VERSION: &str = concat!(env!("CARGO_PKG_VERSION_MAJOR"), ".", env!("CARGO_PKG_VERSION_MINOR"));
const fn new(
    count: &'static str,
    title: &'static str,
    text: &'static str,
    icon: &'static str,
    art: (&'static str, usize),
    key: &'static str,
    go: fn(&mut App),
) -> New {
    New { count, title, text, icon, art, key, go }
}
const BIG: [New; 12] = [
    new(
        "sky looks",
        "Ten skies",
        "Trails at night, a city, a library, an airport. Press T in the sky.",
        "orbit",
        ("trails", 4),
        "G",
        |a| a.open_sky(None),
    ),
    new(
        "flew",
        "Fly over your map",
        "Walk or fly through your own land, with the keys or a controller.",
        "mountain",
        ("horizon", 10),
        "",
        |a| a.open_tool("flyover"),
    ),
    new(
        "sky time",
        "Your notes through time",
        "Press H in the sky and watch it grow from the first day.",
        "history",
        ("aurora", 2),
        "",
        |a| a.open_sky(None),
    ),
    new(
        "sky read",
        "Read in the sky",
        "Space shows a note beside the map, so you don't lose your place.",
        "book-open",
        ("halo", 6),
        "",
        |a| a.open_sky(None),
    ),
    new("sky way", "From one note to another", "W finds the chain of links between two notes.", "route", ("contours", 3), "", |a| {
        a.open_sky(None)
    }),
    new(
        "menu order",
        "Your own menu",
        "Put the categories in your order, or by what you use most.",
        "arrow-up-down",
        ("ribbons", 5),
        "",
        |a| a.arrange_menu(),
    ),
    new("sky lights", "Lights", "L lights up what's new, forgotten, unlinked or about one subject.", "lightbulb", ("lights", 1), "", |a| {
        a.open_sky(None)
    }),
    new("sky tour", "A guided tour", "It flies from note to note and tells you what each is about.", "play", ("weave", 8), "", |a| {
        a.open_sky(None)
    }),
    new(
        "sky picked",
        "Many at once",
        "Hold Shift and draw a box, then tag, move or link them together.",
        "square-check",
        ("facets", 7),
        "",
        |a| a.open_sky(None),
    ),
    new(
        "sky missing",
        "Notes that aren't there yet",
        "Names you linked without a note, each one press away from being one.",
        "file-plus",
        ("crests", 5),
        "",
        |a| a.open_sky(None),
    ),
    new(
        "sky places",
        "Places to come back to",
        "Hold Ctrl with 1 to 9 to keep a view, and press the number to return.",
        "map-pin",
        ("trails", 9),
        "",
        |a| a.open_sky(None),
    ),
    new("sky poster", "The sky as a poster", "Large enough to print, in the look you chose.", "image", ("aurora", 7), "", |a| {
        a.open_sky(None)
    }),
];
const MORE: [New; 142] = [
    new(
        "revise",
        "Revision plan",
        "What is on each exam, spread over the days up to it. It replans when you miss one.",
        "graduation-cap",
        ("", 0),
        "",
        |a| a.open_revise(),
    ),
    new("recall", "Picture cards", "Cover part of a design work, then name it, who made it and when.", "images", ("", 0), "", |a| {
        a.open_recall()
    }),
    new("work", "Work shelf", "Your latest Blender and Photoshop files, with their pictures.", "layers", ("", 0), "", |a| a.open_work()),
    new(
        "snipped",
        "Screen snip",
        "Cut out part of the screen, draw on it, and keep it or float it.",
        "crop",
        ("", 0),
        "Ctrl+Shift+S",
        |a| a.snip(),
    ),
    new(
        "layout",
        "Window layouts",
        "Save where your floating windows are, such as for study, and bring them back.",
        "layout-dashboard",
        ("", 0),
        "Ctrl+Shift+L",
        |a| a.open_layouts(),
    ),
    new("browser", "Browser without ads", "Any website inside the app, with ads and trackers kept out.", "globe", ("", 0), "", |a| {
        a.open_browser()
    }),
    new("map studio", "Map studio", "Draw coasts, rivers and borders: that is your world map.", "mountain", ("", 0), "", |a| {
        a.open_cartography()
    }),
    new("kin", "Family trees", "Families and factions, drawn from what your notes say.", "users", ("", 0), "", |a| a.open_kin()),
    new("portfolio", "Portfolio", "Pick your best work and get a clean page and a PDF.", "file-text", ("", 0), "", |a| a.open_portfolio()),
    new("writing mode", "Writing mode", "Only your words, soft keys and a word goal.", "pencil", ("", 0), "Ctrl+Shift+W", |a| {
        a.open_writing()
    }),
    new("sketch pad", "Sketch pad", "Draw with the mouse or a pen, straight into a note.", "pencil", ("", 0), "Ctrl+Shift+D", |a| {
        a.open_sketch(None)
    }),
    new("voice note", "Voice notes", "Hold F9 and talk. It lands in your Inbox.", "mic", ("", 0), "F9", |a| a.voice()),
    new("explained", "Explain it back", "Say a topic in your own words, then see what you left out.", "pencil", ("", 0), "", |a| {
        a.open_tool("explain")
    }),
    new("sprint", "Answer sprint", "Five minutes to outline an essay answer.", "timer", ("", 0), "", |a| a.open_tool("sprint")),
    new("mixups", "Mix-ups", "The cards you keep confusing, side by side.", "layers", ("", 0), "", |a| a.open_tool("mixups")),
    new("duel", "Movement duel", "Two design movements side by side, then a quiz.", "columns-2", ("", 0), "", |a| a.open_tool("duel")),
    new("today", "Today's note", "A page for the day: plan, notes, one good thing.", "calendar", ("", 0), "Ctrl+D", |a| a.open_today()),
    new("reader", "PDF reader", "Lecture slides inside the app, opening where you stopped.", "book-open", ("", 0), "", |a| {
        a.open_tool("reader")
    }),
    new("mockup", "Mockup maker", "Your design on a poster, a tote, a phone or a book.", "image", ("", 0), "", |a| a.open_tool("mockup")),
    new("stress", "Logo stress test", "Your logo tiny, one colour, reversed and on a busy photo.", "search", ("", 0), "", |a| {
        a.open_tool("stress")
    }),
    new("critique", "Critique mode", "Pin comments on your work and check its contrast.", "pin", ("", 0), "", |a| a.open_tool("critique")),
    new("present", "Crit presenter", "Your work full screen, with a three-minute clock.", "presentation", ("", 0), "", |a| {
        a.open_tool("present")
    }),
    new("workshop", "Cause chains and canon", "What led to what in your world, and what's settled.", "route", ("", 0), "", |a| {
        a.open_world(7)
    }),
    new("queue", "Render queue", "Blender files rendered one after another while you're away.", "play", ("", 0), "", |a| a.open_queue()),
    new("coach", "Shortcut coach", "One Blender or Photoshop shortcut a day, and a quiz.", "keyboard", ("", 0), "", |a| a.open_coach()),
    new("couch", "Couch mode", "Your controller runs the whole laptop.", "gamepad-2", ("", 0), "", |a| a.open_couch()),
    new("where page", "Where was I", "Note where you got to in each game.", "flag", ("", 0), "", |a| a.open_whereami()),
    new("bower", "The bower", "Your bird collects something for everything you finish.", "award", ("", 0), "", |a| a.open_bower()),
    new("printcheck", "Print check", "Resolution, bleed and colours, before you pay for the print.", "images", ("", 0), "", |a| {
        a.open_tool("printcheck")
    }),
    new("kerning", "Kerning game", "Space a word by eye and get a score.", "a-large-small", ("", 0), "", |a| a.open_tool("kerning")),
    new("model", "Model viewer", "Turn your 3D models around, without opening Blender.", "layers", ("", 0), "", |a| a.open_tool("model")),
    new(
        "blender",
        "Turntables and renders",
        "A spinning film of a model, your materials as balls, and how long a render takes.",
        "clapperboard",
        ("", 0),
        "",
        |a| a.open_tool("turntable"),
    ),
    new(
        "workshop",
        "World workshop",
        "Who knows what, trade, festivals, clothes, buildings and chance meetings.",
        "users",
        ("", 0),
        "",
        |a| a.open_tool("knows"),
    ),
    new(
        "tabs",
        "Pages in the Browser",
        "Up to six at once, and keep selected words with Ctrl + Shift + K.",
        "globe",
        ("", 0),
        "Ctrl T",
        |a| a.open_browser(),
    ),
    new("phone", "Send to phone", "A code your phone scans to get a file or a link.", "smartphone", ("", 0), "", |a| a.choose_for_phone()),
    new("split", "Side by side", "Two programs, each on half the screen.", "columns-2", ("", 0), "", |a| a.open_windows()),
    new("translated", "Translate a snip", "Cut out foreign text and read it in English.", "languages", ("", 0), "Ctrl+Shift+S", |a| {
        a.snip()
    }),
    new("commands", "Voice commands", "Say what to open: Blender, Games, pause music.", "mic", ("", 0), "F8", |a| a.voice_command()),
    new("pack", "Share your look", "Your look and sounds in one file, and a copy of the app for a USB drive.", "move", ("", 0), "", |a| {
        a.open_settings_named("About")
    }),
    new("slide", "Slide catcher", "Copy a lecture slide: its picture and words are kept and searchable.", "clipboard", ("", 0), "", |a| {
        a.catch_slide()
    }),
    new("safe copies", "Safe copies", "A dated copy of a Blender or Photoshop file each time you save it.", "archive", ("", 0), "", |a| {
        a.open_work()
    }),
    new("mirrored", "Float a window", "A live view of another program on top, like a render.", "picture-in-picture-2", ("", 0), "", |a| {
        a.pick_mirror()
    }),
    new("desk", "Desk", "The time, exams and to-dos on your second screen.", "clock", ("", 0), "", |a| a.open_desk()),
    new("autostart", "Start with Windows", "Off unless you switch it on.", "zap", ("", 0), "", |a| a.open_settings_named("Start")),
    new("tour", "Show me around", "The main things, one card at a time.", "sparkles", ("", 0), "", |a| a.open_guide()),
    new(
        "floated",
        "Floating windows",
        "Pages, films, music and notes in small windows of their own. Up to ten.",
        "picture-in-picture-2",
        ("", 0),
        "Ctrl P",
        |a| {
            a.open_tool("calendar");
            a.settle();
            a.pop_out();
        },
    ),
    new(
        "gemini",
        "Gemini",
        "Google's assistant, inside the app. Your chat stays while you do other things.",
        "message-circle-more",
        ("", 0),
        "Ctrl G",
        |a| a.open_gemini(),
    ),
    new(
        "sessions",
        "Study session",
        "The timer, today's cards, a sound and your to-dos, all with one press.",
        "graduation-cap",
        ("", 0),
        "J",
        |a| a.open_session(None),
    ),
    new(
        "rounds",
        "Practise",
        "Cards that come back just before you'd forget them, up to the day of the exam.",
        "square-stack",
        ("", 0),
        "L",
        |a| a.open_practise(None),
    ),
    new(
        "studio",
        "Sound studio",
        "Shape every sound of the menu, or say what you want in your own words.",
        "sliders-horizontal",
        ("", 0),
        "",
        |a| a.open_studio(None),
    ),
    new(
        "looks",
        "Look studio",
        "Colours, glass, corners, font and weather. Take a look from any picture.",
        "swatch-book",
        ("", 0),
        "",
        |a| {
            a.open_looks();
            a.comes_back("looks", |a| a.open_news());
        },
    ),
    new("scapes", "Soundscapes", "Rain on a window, a café, a night train. Mix your own.", "cloud-rain", ("", 0), "R", |a| {
        a.open_scapes()
    }),
    new("scenes", "Scenes", "A look, a sound and your programs together, for each mood.", "clapperboard", ("", 0), "S", |a| {
        a.open_scenes()
    }),
    new("boards", "Boards", "Pictures, notes and thoughts on one endless board.", "layout-dashboard", ("", 0), "B", |a| a.open_boards()),
    new("planned", "Day plan", "Your day as blocks. Let it fill the gaps for you.", "calendar-clock", ("", 0), "D", |a| a.open_plan(None)),
    new("timeline", "Timeline", "Everything with a year on one line: history, or your own world's.", "hourglass", ("", 0), "H", |a| {
        a.open_times(None)
    }),
    new("sky", "Sky of notes", "All your notes and how they hang together, in ten looks.", "orbit", ("", 0), "G", |a| a.open_sky(None)),
    new(
        "answered",
        "Answers in a card",
        "Ctrl + Enter in the search or the quick bar asks Google's AI, and you stay where you are.",
        "sparkles",
        ("", 0),
        "",
        |a| a.quick_bar(),
    ),
    new("accounts", "Your sign-ins, in the app", "Bring the websites you're signed in to over from Firefox.", "globe", ("", 0), "", |a| {
        a.open_accounts(None)
    }),
    new("fonted", "Your own fonts", "One for titles, one for descriptions and one for buttons.", "a-large-small", ("", 0), "", |a| {
        a.open_looks();
        a.comes_back("looks", |a| a.open_news());
    }),
    new("typed", "Type with a controller", "A keyboard that knows the words and names in your notes.", "keyboard", ("", 0), "", |a| {
        a.open_search();
        if a.pad.is_none() {
            a.toasts.with("gamepad-2", "Take your controller and press a direction: the keyboard comes up.", Act::None);
        }
    }),
    new("game trophies", "Trophies of your games", "What you've earned in Steam's games, and what's next.", "trophy", ("", 0), "", |a| {
        a.open_game_trophies()
    }),
    new("habits", "Habits", "Small things every day, with how long you've kept them up.", "repeat", ("", 0), "", |a| a.open_habits()),
    new("stickies", "Sticky notes", "Coloured notes on Today.", "sticky-note", ("", 0), "", |a| a.edit_sticky(None)),
    new("until", "Days until", "Counts the days to anything.", "hourglass", ("", 0), "", |a| a.edit_until(None)),
    new("year", "Your year", "What you did each day, in squares.", "grid-3x3", ("", 0), "", |a| a.open_year()),
    new("changed", "What changed", "The last two weeks of your notes, and a way back.", "history", ("", 0), "", |a| a.open_changed()),
    new(
        "checkup",
        "Check-up",
        "Finds broken links and missing pictures in your notes, and puts them right.",
        "list-checks",
        ("", 0),
        "",
        |a| a.open_checkup(),
    ),
    new("time", "Where your time goes", "Games, and programs if you like.", "clock", ("", 0), "", |a| a.open_time()),
    new("windows", "Open windows", "Go to any window, or close it.", "app-window", ("", 0), "A", |a| a.open_windows()),
    new("mixer", "Volume mixer", "How loud each program is.", "volume-2", ("", 0), "U", |a| a.open_mixer()),
    new("wheel", "Colour wheel", "What goes with a colour, the way painters see it.", "blend", ("", 0), "", |a| a.open_wheel(None)),
    new("picked", "Colour from the screen", "Take one from anywhere, with a magnifying glass.", "pipette", ("", 0), "", |a| {
        a.pick_colour()
    }),
    new("ambient", "Ambient", "A large clock over a slow picture, for a second screen.", "moon-star", ("", 0), "I", |a| {
        a.open_ambient(false)
    }),
    new("copied", "What you copied", "The last twelve things, to use them again.", "clipboard-list", ("", 0), "Y", |a| a.open_copied()),
    new("orders", "Put in order", "A small game with the dates you have to know.", "arrow-up-down", ("", 0), "", |a| a.play_order()),
    new("lessons", "Timetable", "Your lectures of the week, in the day plan.", "calendar-days", ("", 0), "", |a| a.open_plan(None)),
    new("alarms", "Timers and reminders", "Type “tea 4 min” in the search.", "alarm-clock", ("", 0), "/", |a| a.open_search()),
    new("again", "To-dos that come back", "Write “every Monday” in a to-do.", "refresh-cw", ("", 0), "T", |a| a.add_todo(None)),
    new("eyes", "With other eyes", "A picture in grey, blurred, or as colour-blind people see it.", "eye", ("", 0), "", |a| {
        a.show_tab("Media")
    }),
    new("kept", "Reference on top", "Keep a picture above your other programs.", "pin", ("", 0), "", |a| a.show_tab("Media")),
    new("backups", "Backups", "All your notes in one file, every week by itself.", "archive", ("", 0), "", |a| {
        a.open_settings_named("Notes")
    }),
    new("reopened", "Reopen what you closed", "Like a tab in a browser.", "undo-2", ("", 0), "Ctrl+Shift+T", |a| a.reopen()),
    new("speed", "How it runs", "How fast it opens, what it needs and how smooth it is.", "gauge", ("", 0), "", |a| a.open_speed()),
    new("quickbar", "Quick bar", "One line over any program: sums, sizes, timers, notes, everything.", "zap", ("", 0), "", |a| {
        a.quick_bar()
    }),
    new("night", "Quiet hours", "Softer sounds in the evening, or none.", "moon", ("", 0), "", |a| a.open_settings_named("Sounds")),
    new("mini", "Mini window", "The timer, music and what's next, small beside your work.", "picture-in-picture-2", ("", 0), "W", |a| {
        a.switch_mini();
        a.renew_info();
    }),
    new("psd", "Look inside a PSD", "Its layers and folders as pictures, without Photoshop.", "file-image", ("", 0), "", |a| {
        a.open_tool("psd")
    }),
    new("values", "Flat values", "A picture in three to five greys, to block in a painting.", "contrast", ("", 0), "", |a| {
        a.open_tool("values")
    }),
    new("lightball", "Light ball", "Set coloured lights on a head or ball.", "sun", ("", 0), "", |a| a.open_tool("lightball")),
    new("skin", "Skin mixer", "Light, middle and shadow tones for skin under any light.", "palette", ("", 0), "", |a| a.open_tool("skin")),
    new("brushes", "Brush shelf", "Every brush file with a real stroke.", "brush", ("", 0), "", |a| a.open_tool("brushes")),
    new("separations", "Shirt separations", "A design split into ink colours for screen printing.", "layers", ("", 0), "", |a| {
        a.open_tool("separations")
    }),
    new("riso", "Riso and halftone", "Print effects with real dots, one layer per ink.", "grid-3x3", ("", 0), "", |a| a.open_tool("riso")),
    new("trace", "Trace to vector", "A black and white drawing as a clean SVG.", "spline", ("", 0), "", |a| a.open_tool("trace")),
    new("pose", "Pose doll", "A figure to bend and light while you paint.", "user-round", ("", 0), "", |a| a.open_tool("pose")),
    new("rules", "Rules", "When a game starts, Lossless Scaling opens. When it closes, it goes.", "zap", ("", 0), "", |a| {
        a.open_tool("rules")
    }),
    new("fit", "Make it fit", "Shrinks a file under the size you say.", "gauge", ("", 0), "", |a| a.open_tool("fit")),
    new("convert", "Convert", "HEIC, WebP, MOV or Word into JPG, PNG, MP4 or notes.", "repeat", ("", 0), "", |a| a.open_tool("convert")),
    new("rename", "Rename many", "A whole folder at once, with a preview and undo.", "pencil", ("", 0), "", |a| a.open_tool("rename")),
    new("ontop", "Keep on top", "Any window above the others, with one key if you like.", "pin", ("", 0), "", |a| a.open_tool("ontop")),
    new("ladder", "Tier ladder", "Your characters and peoples on your tiers, so gaps show.", "arrow-up-down", ("", 0), "", |a| {
        a.open_tool("ladder")
    }),
    new("spell", "Spell lab", "Tier, shape and target, by your world's own rules.", "zap", ("", 0), "", |a| a.open_tool("spell")),
    new("lineages", "Lineage table", "Your peoples side by side.", "users", ("", 0), "", |a| a.open_tool("lineages")),
    new("factions", "Faction web", "Who's allied, at war or spying.", "network", ("", 0), "", |a| a.open_tool("factions")),
    new("thread", "Pull one thread", "Take away an event and see what loses its cause.", "git-fork", ("", 0), "", |a| {
        a.open_tool("thread")
    }),
    new("forms", "Form maker", "Your words as a stamped form, memo or notice.", "file-text", ("", 0), "", |a| a.open_tool("forms")),
    new("posters", "Propaganda posters", "A slogan as a poster, with graffiti on top.", "image", ("", 0), "", |a| a.open_tool("posters")),
    new("citycut", "City in section", "Your city cut open, each district a door to its note.", "layers", ("", 0), "", |a| {
        a.open_tool("citycut")
    }),
    new("flyover", "Fly over your map", "Your map as a 3D landscape, or a .blend file.", "map", ("", 0), "", |a| a.open_tool("flyover")),
    new("combos", "Combo notebook", "Combos drawn as directions and buttons.", "swords", ("", 0), "", |a| a.open_tool("combos")),
    new("trainer", "Input trainer", "Your presses live against a combo, with timing.", "gamepad-2", ("", 0), "", |a| {
        a.open_tool("trainer")
    }),
    new("mods", "Mod snapshot", "Your mod lists before and after, for when a game breaks.", "layers", ("", 0), "", |a| a.open_tool("mods")),
    new("measure", "Measure from a photo", "Mark one thing you know in a photo and measure the rest.", "ruler", ("", 0), "", |a| {
        a.open_tool("measure")
    }),
    new("camera", "Photo to camera", "Draw along walls for a matching Blender camera.", "camera", ("", 0), "", |a| a.open_tool("camera")),
    new("realsize", "Real-size check", "Finds the four-metre chair before you light the scene.", "box", ("", 0), "", |a| {
        a.open_tool("realsize")
    }),
    new("samples", "Fewest samples", "The lowest clean render setting, side by side.", "gauge", ("", 0), "", |a| a.open_tool("samples")),
    new("slow", "What makes it slow", "The heaviest objects and textures of a .blend.", "zap", ("", 0), "", |a| a.open_tool("slow")),
    new("skies", "Skies on a shelf", "Your HDRI skies as shiny balls.", "sun", ("", 0), "", |a| a.open_tool("skies")),
    new("projboard", "Project board", "To-dos in three columns you drag between.", "layers", ("", 0), "", |a| a.open_tool("projboard")),
    new("internships", "Internships", "Where you applied and what's next.", "landmark", ("", 0), "", |a| a.open_tool("internships")),
    new(
        "grouped",
        "Tools in groups",
        "Study, Make, World, Play and Laptop, and Tidy up to hide what you never open.",
        "layout-grid",
        ("", 0),
        "",
        |a| a.show_tab("Tools"),
    ),
    new("tutorial", "Tutorial mode", "The video pauses while you work in another program.", "circle-play", ("", 0), "", |a| {
        a.open_gallery("films", None)
    }),
    new("repeat", "Repeat a bit", "Loop and slow down a few seconds of any video.", "repeat", ("", 0), "", |a| {
        a.open_gallery("films", None)
    }),
    new("videonotes", "Video notes", "Each line remembers its second, and a press jumps back.", "file-text", ("", 0), "", |a| {
        a.open_gallery("films", None)
    }),
    new("ringmenu", "Ring menu", "Hold L2 and aim the right stick, or press Ctrl + Q.", "circle-dot", ("", 0), "Ctrl Q", |a| {
        a.open_ring(false)
    }),
    new("hourly", "Home by the hour", "School in the morning, Games in the evening.", "clock", ("", 0), "", |a| {
        a.open_settings_named("Menu")
    }),
    new("homes", "Home from other consoles", "Blades, a grid or a single row instead of the cross.", "layout-grid", ("", 0), "", |a| {
        a.open_settings_named("Look")
    }),
    new("cityrain", "City in the rain", "A skyline behind the menu, with a citadel drifting over.", "sparkles", ("", 0), "", |a| {
        a.open_looks()
    }),
    new("stories", "Every piece has a story", "Press a coin in the bower to see what it was for.", "bird", ("", 0), "", |a| a.open_bower()),
    new(
        "cleanpaste",
        "Clean paste",
        "Text from Word, a website or an AI without its mess.",
        "wand-sparkles",
        ("", 0),
        "Ctrl Shift V",
        |a| a.open_note("Inbox.md", None),
    ),
    new("linknames", "Links with names", "A pasted address turns into the page's title.", "globe", ("", 0), "", |a| {
        a.open_note("Inbox.md", None)
    }),
    new("sums", "Design sums", "Print sizes, type scales, bleed, ratios and more.", "calculator", ("", 0), "", |a| a.open_tool("sums")),
    new("sheets", "Paper and patterns", "Grids, guides, storyboard sheets, gradients and noise.", "layout-grid", ("", 0), "", |a| {
        a.open_tool("sheets")
    }),
    new("picturelab", "Picture lab", "Notan and colour maps, crops, resize and watermark.", "image", ("", 0), "", |a| {
        a.open_tool("picturelab")
    }),
    new("reports", "Vault reports", "Loose ends, conflicts, glossary and quest hooks.", "file-text", ("", 0), "", |a| {
        a.open_tool("reports")
    }),
    new("disk", "Files and drives", "Big files, sorting downloads, zip and checksums.", "hard-drive", ("", 0), "", |a| a.open_tool("disk")),
    new("gametools", "Games and controller", "Test buttons and drift, back up saves, time a run.", "gamepad-2", ("", 0), "", |a| {
        a.open_tool("gametools")
    }),
    new("joys", "Drills and small joys", "Value and colour drills, dice, prompts, a wheel.", "dices", ("", 0), "", |a| a.open_tool("joys")),
    new("textjobs", "Change the text", "In a note, right-click: sort, number, tables and more.", "type", ("", 0), "", |a| {
        a.show_tab("Home")
    }),
    new("exports", "Export from a video", "A frame, a GIF, a trim or the sound alone.", "download", ("", 0), "", |a| {
        a.open_gallery("films", None)
    }),
    new("numberkeys", "Number keys", "On Home, 1 to 9 open those tiles.", "hash", ("", 0), "", |a| a.show_tab("Home")),
];

/// Everything in the list: its name, what it does, its icon, and how to get there.
pub fn everything() -> impl Iterator<Item = (&'static str, &'static str, &'static str, fn(&mut App))> {
    BIG.iter().chain(&MORE).map(|n| (n.title, n.text, n.icon, n.go))
}

impl App {
    fn tried(&self, n: &New) -> bool {
        self.s.count(n.count) > 0
    }
    /// How many of the new things you've tried, and how many there are.
    pub fn news_tried(&self) -> (usize, usize) {
        (BIG.iter().chain(&MORE).filter(|n| self.tried(n)).count(), BIG.len() + MORE.len())
    }
    pub fn open_news(&mut self) {
        self.s.news = false;
        self.s.dirty = true;
        self.page(News::default());
    }
    /// After an update it opens once by itself, when nothing else is going on.
    pub fn tend_news(&mut self) {
        if self.s.news
            && self.tells_news
            && self.in_front
            && self.t > 3.0
            && self.views.is_empty()
            && self.intro.is_none()
            && self.starting.is_none()
        {
            self.open_news();
        }
    }
}

#[derive(Default)]
pub struct News {
    body: Body,
    begun: bool,
}
impl View for News {
    fn name(&self) -> &'static str {
        "news"
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Try it"), (Cap::Back, "Back")]
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(Src::Paint("aurora", "What's new".into(), Some(6)))
    }
    fn reopens(&self, _a: &App) -> Option<(String, Act)> {
        Some(("What's new".into(), act(|a| a.open_news())))
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let key = |i: usize| id(("news", i));
        if !std::mem::replace(&mut self.begun, true) {
            a.ui.want = Some(key(0));
        }
        a.ui.fallback = key(0);
        let (tried, all) = a.news_tried();
        let y = a.page_head("What's new", "", vec![]);
        let wide = w - edge * 2.0;
        let gap = 16.0 * u;
        let cols = ((wide + gap) / (a.m(260.0, 330.0) + gap)).floor().within(1.0, 4.0) as usize;
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let ch = cw * 0.60;
        let cols2 = ((wide + gap) / (a.m(280.0, 400.0) + gap)).floor().within(1.0, 3.0) as usize;
        let cw2 = (wide - gap * (cols2 - 1) as f32) / cols2 as f32;
        let ch2 = a.m(62.0, 82.0);
        let head = a.m(58.0, 78.0);
        let t = a.m(15.0, 20.0);
        let mid = t * 1.4 + 34.0 * u;
        let big = BIG.len().div_ceil(cols) as f32 * (ch + gap);
        let total = head + big + mid + MORE.len().div_ceil(cols2) as f32 * (ch2 + 10.0 * u) + 110.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.step(&mut a.ui, total - (h - y));
        self.body.begin(a, y);
        let mut cy = y - at;
        // How much of it you've seen.
        let words = if tried == all {
            "You've tried everything. There's a trophy for that.".to_string()
        } else {
            format!("Everything in version {VERSION}. Press a card to try it: Esc brings you back here.")
        };
        a.g.text(&words, edge, cy, font(t).weight(450), wide * 0.75, white(0.86));
        let bar = r(edge, cy + t * 1.4 + 12.0 * u, a.m(180.0, 260.0), 5.0 * u);
        a.g.block(bar, 2.5 * u, white(0.16));
        let k = a.ui.ease_from(id("news part"), 0.0, tried as f32 / all as f32, 0.8);
        if k > 0.0 {
            a.g.block(r(bar.x, bar.y, (bar.w * k).max(bar.h), bar.h), 2.5 * u, accent(1.0));
        }
        a.g.text(
            &format!("{tried} of {all} tried"),
            bar.right() + 14.0 * u,
            bar.cy() - a.m(12.0, 14.5) * 0.68,
            font(a.m(12.0, 14.5)).digits(),
            300.0 * u,
            QUIET,
        );
        cy += head;
        for (i, n) in BIG.iter().enumerate() {
            let b = r(edge + (i % cols) as f32 * (cw + gap), cy + (i / cols) as f32 * (ch + gap), cw, ch);
            let key = key(i);
            a.ui.row = 3 + (i / cols) as u32;
            self.body.at(key, b.y - y + at - if i < cols { head } else { 20.0 * u }, b.bottom() - y + at + 20.0 * u);
            let go = n.go;
            a.ui.put(&a.g, key, b, act(go));
            if !b.meets(&r(0.0, y - 40.0 * u, w, h)) {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.18);
            let rad = 18.0 * u;
            let q = b.grow(4.0 * u * hot);
            let src = Src::Paint(n.art.0, format!("new {}", n.title), Some(n.art.1));
            a.art_near(&src, crate::pics::Size::Card, q, rad, (0.5, 0.5), hot);
            a.g.blend(q, rad, (0.0, q.y), (0.0, q.bottom()), &[(0.0, night(0.12)), (0.45, night(0.35)), (1.0, night(0.9))]);
            let s = a.m(26.0, 36.0);
            a.g.icon(n.icon, q.x + 20.0 * u, q.y + 20.0 * u, s, 1.9, white(1.0));
            let title = font(a.m(16.0, 21.0)).weight(650);
            let line = font(a.m(12.0, 14.5)).lines(3).height(1.36);
            let said = a.g.words(n.text, line, q.w - 40.0 * u);
            let ty = q.bottom() - 18.0 * u - said.h;
            a.g.say(&said, q.x + 20.0 * u, ty, white(0.82));
            a.g.text(n.title, q.x + 20.0 * u, ty - title.size * 1.42, title, q.w - 40.0 * u, white(1.0));
            self.corner(a, n, r(q.x, q.y + 20.0 * u, q.w - 18.0 * u, s));
            a.ring(key, q, rad);
        }
        cy += big + 20.0 * u;
        a.g.text("And also", edge, cy, font(t).weight(600), wide, white(1.0));
        cy += t * 1.4 + 14.0 * u;
        for (i, n) in MORE.iter().enumerate() {
            let b = r(edge + (i % cols2) as f32 * (cw2 + gap), cy + (i / cols2) as f32 * (ch2 + 10.0 * u), cw2, ch2);
            let key = key(BIG.len() + i);
            a.ui.row = 40 + (i / cols2) as u32;
            self.body.at(key, b.y - y + at - 20.0 * u, b.bottom() - y + at + 20.0 * u);
            let go = n.go;
            a.ui.put(&a.g, key, b, act(go));
            if !b.meets(&r(0.0, y - 40.0 * u, w, h)) {
                continue;
            }
            let hot = a.ui.ease(key ^ 3, (a.ui.hot(key) || a.ui.lit(key)) as u8 as f32, 0.15);
            a.g.glass(b, 14.0 * u, mix(GLASS, GLASS_HOT, hot), 0.12 + 0.2 * hot);
            let s = a.m(20.0, 26.0);
            a.g.icon(n.icon, b.x + 18.0 * u, b.cy() - s / 2.0, s, 2.0, white(0.95));
            let title = font(a.m(13.5, 17.0)).weight(600);
            let x = b.x + 34.0 * u + s;
            let room = self.corner(a, n, r(b.x, b.cy() - s / 2.0, b.w - 16.0 * u, s));
            a.g.text(n.title, x, b.cy() - title.size * 1.4, title, b.w - (x - b.x) - room - 24.0 * u, white(1.0));
            a.g.text(n.text, x, b.cy() + title.size * 0.1, font(a.m(11.5, 13.5)), b.w - (x - b.x) - room - 24.0 * u, QUIET);
            a.ring(key, b, 14.0 * u);
        }
        let hints = self.hints(a);
        self.body.end(a, &hints);
    }
    fn press(&mut self, _a: &mut App, _n: u32) {}
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn wheel(&mut self, a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 130.0 * a.u);
    }
}
impl News {
    /// A tick on what you've tried, or its key. Returns how wide that is.
    fn corner(&self, a: &mut App, n: &New, b: R) -> f32 {
        let u = a.u;
        if a.tried(n) {
            let d = a.m(20.0, 26.0);
            a.g.dot(b.right() - d / 2.0, b.cy(), d / 2.0, accent(1.0));
            let s = d * 0.62;
            a.g.icon("check", b.right() - d / 2.0 - s / 2.0, b.cy() - s / 2.0, s, 3.0, on_accent());
            return d;
        }
        if n.key.is_empty() || a.pad.is_some() {
            return 0.0;
        }
        let size = a.m(11.5, 14.0);
        let high = size * 1.6;
        let wide = if n.key.chars().count() == 1 { high * 1.1 } else { a.g.wide(n.key, font(size)) + 14.0 * u };
        a.draw_cap(n.key, r(b.right() - wide, b.cy() - high / 2.0, wide, high), size);
        wide
    }
}
