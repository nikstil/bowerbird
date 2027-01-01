//! Your invented world: names nobody has yet, questions that make you think, sparks for something new, and trophies.
use crate::pattern;
use crate::{
    app::*,
    base::*,
    gfx::*,
    sounds::Sound,
    ui::{Act, act},
    vault::*,
};
use std::{cell::Cell, collections::BTreeMap};

thread_local! { static SEED: Cell<u64> = Cell::new(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) | 1); }
/// The same luck every time, for tests.
pub fn seed(n: u64) {
    SEED.set(n | 1);
}
/// A number from 0 up to, but not including, n.
pub fn luck(n: usize) -> usize {
    let mut x = SEED.get();
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    SEED.set(x);
    ((x.wrapping_mul(0x2545F4914F6CDD1D) >> 33) as usize) % n.max(1)
}
pub fn pick<'a, T: ?Sized>(l: &[&'a T]) -> &'a T {
    l[luck(l.len())]
}
fn word(s: &'static str) -> &'static str {
    let l: Vec<&str> = s.split(' ').collect();
    l[luck(l.len())]
}

const STARTS: &str = "Ar Bel Bri Cal Cor Dar El Fen Gal Hal Il Is Jor Kel Lor Mar Mir Ner Or Per Quen Ras Sel Tam Tor Ul Ves Wil Yor Zan";
const ENDS: &str = "a an dra en eth ia in is la mir na or os ra ric wen wyn";
const FRONTS: &str = "Ash Black Bright Cold Dusk Ember Fair Grey Hollow Iron Long Marsh Night Oak Raven Salt Stone Thorn Tide Winter";
const VOWELS: &str = "aeiouy";

/// A first name. Once you have a few names of your own, it borrows their sound.
fn first(own: &[String]) -> String {
    let ends = |s: &str| s.ends_with(|c| VOWELS.contains(c));
    let starts = |s: &str| s.starts_with(|c| VOWELS.contains(c));
    if own.len() >= 3 && luck(5) < 3 {
        // The front of one of your names and the back of another, cut at a vowel.
        let cut = |s: &str, front: bool| -> Option<String> {
            let c: Vec<char> = s.to_lowercase().chars().collect();
            let at: Vec<usize> = (1..c.len().saturating_sub(1)).filter(|&i| VOWELS.contains(c[i]) && !VOWELS.contains(c[i + 1])).collect();
            let i = *at.get(luck(at.len()))?;
            Some(if front { c[..=i].iter().collect() } else { c[i + 1..].iter().collect() })
        };
        let (a, b) = (&own[luck(own.len())], &own[luck(own.len())]);
        if a != b
            && let (Some(x), Some(y)) = (cut(a, true), cut(b, false))
        {
            let n = x + &y;
            if (3..=10).contains(&n.chars().count()) {
                return capital(&n);
            }
        }
    }
    let (start, end) = (word(STARTS), word(ENDS));
    let middle = if luck(2) == 0 { word("a e i o an ar en il ir or") } else { "" };
    format!("{start}{}{end}", if ends(middle) && starts(end) { "" } else { middle })
}
fn name_of(kind: &str, own: &[String]) -> String {
    let f = |a: &'static str| word(a);
    let firsts: Vec<String> =
        own.iter().filter_map(|n| n.split_whitespace().next()).filter(|w| w.len() > 2 && *w != "The").map(String::from).collect();
    match (kind, luck(6)) {
        ("character", 0..2) => first(&firsts),
        ("character", 2..4) => {
            format!("{} {}{}", first(&firsts), f(FRONTS), f("brook burn dale field gate hand heart mark mere song ward water well wood"))
        }
        ("character", _) => format!(
            "{} the {}",
            first(&firsts),
            f("Quiet Unlucky Patient Younger Ferryman Mapmaker Kind Late Unburnt Twice-Born Bellringer Debtor")
        ),
        ("place", 0..2) => format!("{}{}", f(FRONTS), f("mere ford gate hollow reach fall moor watch cross well port stead crag")),
        ("place", 2..4) => format!(
            "The {} {}",
            f("Silent Drowned Glass Amber Broken Painted Sunken Whispering Upside-Down Borrowed Unfinished"),
            f("Market Stairs Gardens Archive Harbour Quarter Observatory Orchard Mines Causeway Lighthouse Library Bridge")
        ),
        ("place", _) => {
            if firsts.len() >= 3 {
                first(&firsts)
            } else {
                format!("{}{}", f(STARTS), f("ath oss una ane ovar umel issa"))
            }
        }
        ("faction", 0..3) => format!(
            "The {} {}",
            f("Ember Salt Hollow Paper Midnight Copper Gilded Silent Ninth Crooked Velvet Winter"),
            f("Court Guild Company Circle Hand Council Choir Watch Order Assembly League")
        ),
        ("faction", _) => format!(
            "{} of the {} {}",
            f("Order Keepers Children Friends House"),
            f("Broken Hidden Last Open Patient Burning"),
            f("Bell Lantern Key Crown Compass Tide Loom Candle Door Mask Scale")
        ),
        ("creature", 0..3) => format!(
            "{}{}",
            f("Ash Glass Mire Thorn Moon Salt Ember Frost Bone Silk Echo Dust"),
            f("wolf moth stag eel crow hound toad lynx heron beetle whale fox")
        ),
        ("creature", _) => format!(
            "The {} {}",
            f("Hollow Many-Eyed Sleeping Lantern Weeping Clockwork Borrowed"),
            f("Serpent Stag Moth Whale Heron Toad Hound")
        ),
        ("item", 0..3) => format!(
            "The {} {}",
            f("Weeping Patient Last Borrowed Singing Unfinished Second Blind Hungry Honest"),
            f("Compass Lantern Blade Crown Key Mirror Ledger Bell Coat Map Needle Flute Hourglass")
        ),
        ("item", _) => format!("{}'s {}", first(&[]), f("Compass Lantern Blade Key Mirror Ledger Bell Coat Map Needle Flute")),
        ("event", 0..2) => format!(
            "The {} {}",
            f("Long Silent Second Great Seven-Day Hungry Last False"),
            f("Winter Siege Flood Truce Coronation Harvest Eclipse Vote Voyage Feast")
        ),
        ("event", 2..4) => {
            format!("The Night of {}", pick(&["Lanterns", "Open Doors", "Falling Stars", "Empty Chairs", "Nine Bells", "Paper Boats"]))
        }
        ("event", _) => format!("The Fall of {}", name_of("place", &[])).replace("of The", "of the"),
        ("belief", _) => format!(
            "The {} of the {}",
            f("Way Promise Teaching Vow Song Rite Gift"),
            pick(&["Turning Sea", "Two Moons", "Unlit Lamp", "First Breath", "Kind Dead", "Hidden Root", "Ninth Door", "Patient Stone"])
        ),
        ("culture", 0..3) => format!("The {}{}", f(STARTS), f("ani une essi ori athi umi")),
        _ => format!(
            "The {}",
            pick(&[
                "Marshfolk",
                "Lampkeepers",
                "Salt Walkers",
                "Hill Singers",
                "Bridge People",
                "Night Weavers",
                "River Counters",
                "Snow Readers"
            ])
        ),
    }
}

pub const QUESTIONS: [&str; 57] = [
    "What do people here fear after dark?",
    "What can money never buy here?",
    "What does everyone eat, and who goes without?",
    "What would you hear first, arriving at night?",
    "Which law does everybody quietly break?",
    "What happened here that nobody talks about?",
    "Who is in charge, and who really decides?",
    "What do children here dream of becoming?",
    "What do people do with their dead?",
    "What is the most valuable thing you could steal?",
    "How does news travel, and how wrong is it by the time it arrives?",
    "What does the sky look like when something bad is coming?",
    "Which animal does nobody dare to hurt?",
    "What do people swear on when they make a promise?",
    "What should never be said out loud?",
    "What is the oldest thing still standing?",
    "What ran out long ago, and what do people use instead?",
    "What do two strangers do when they meet on the road?",
    "Which journey does everybody make once?",
    "What does magic, or technology, cost the one who uses it?",
    "Which smell means home?",
    "What do the rich throw away and the poor collect?",
    "What lie is every traveller told?",
    "Which colour does nobody wear, and why?",
    "What do people think lies past the edge of the map?",
    "What is celebrated every year, and what has everyone forgotten about it?",
    "Which job does everyone need done, but nobody respect?",
    "What kind of weather stops everything?",
    "How do people tell the time?",
    "Which game does everybody know?",
    "Who or what gets the blame when things go wrong?",
    "What is normal here that would shock a visitor?",
    "Which word can't be translated?",
    "What was the last war about, and what do people say it was about?",
    "What is the punishment for stealing bread?",
    "What would make a whole city go silent?",
    "What is the first thing you smell in {place}?",
    "Who is not welcome in {place}?",
    "What does {place} look like an hour before dawn?",
    "What is buried under {place}?",
    "What are people from {place} teased about?",
    "What would be lost if {place} burned down?",
    "What does {character} want, but would never admit?",
    "Who does {character} owe, and what?",
    "What does {character} always carry?",
    "Which lie does {character} tell most often?",
    "Where was {character} the day everything changed?",
    "What does {faction} do in secret?",
    "What would break {faction} apart?",
    "What does {creature} do when it thinks nobody is watching?",
    "What do parents tell their children about {creature}?",
    "Who had {item} before, and how did they lose it?",
    "What goes wrong if you use {item} too often?",
    "Who gained the most from {event}?",
    "What does {belief} promise, and what does it ask in return?",
    "Who stopped believing in {belief}, and why?",
    "What would surprise you at dinner with {culture}?",
];
/// What to ask after an answer.
const NEXT: [&str; 8] = [
    "Who would want to change that?",
    "Since when has it been like that?",
    "What would happen if it suddenly stopped?",
    "Who doesn't know about it yet?",
    "What does it cost them?",
    "Who found out the hard way?",
    "How does an outsider first notice?",
    "What do they tell their children about it?",
];

const STRANGE: [&str; 28] = [
    "the bells ring by themselves",
    "nobody casts a shadow at noon",
    "the river runs uphill once a year",
    "every door is painted shut on one side",
    "the dead still get letters",
    "it hasn't rained inside the walls for a century",
    "the stars are in the wrong places",
    "all the clocks agree, and all are wrong",
    "people pay with memories",
    "the statues have moved again",
    "nobody remembers building it",
    "the birds repeat what was said last night",
    "every mirror shows yesterday",
    "no one born there can leave",
    "the ground hums before bad news",
    "all the maps leave out the same street",
    "the lighthouse shines inland",
    "names wear out and must be replaced",
    "the snow falls warm",
    "the oldest tree gives orders",
    "there is one more stair at night",
    "fire burns cold there",
    "the sea has been gone for three days",
    "every house has a room nobody opens",
    "the moon is kept in a tower",
    "laughter is taxed",
    "it's always the same Tuesday",
    "the bread tastes of whatever you miss most",
];
const PEOPLE: [&str; 20] = [
    "A mapmaker",
    "A retired thief",
    "The youngest judge",
    "A ferryman",
    "A baker with a famous mother",
    "A tax collector",
    "The last bellringer",
    "A doctor without a licence",
    "A lighthouse keeper",
    "A runaway bride",
    "The town's only painter",
    "A gravedigger",
    "A courier",
    "An exiled prince",
    "A clockmaker",
    "A translator",
    "A smuggler of books",
    "A failed prophet",
    "A bored guard",
    "A beekeeper",
];
const TROUBLES: [&str; 20] = [
    "who owes a favour to the wrong person",
    "who has started to forget faces",
    "who is being mistaken for someone dead",
    "who found something that wasn't lost",
    "who can't tell anyone what they saw",
    "who has one day left to decide",
    "who promised two people the same thing",
    "who lied once and has to keep going",
    "who is the only one still looking",
    "who has to leave by morning",
    "who sold the wrong thing",
    "who has stopped sleeping",
    "who got a letter from themselves",
    "whose hands won't do as they're told",
    "who knows how it ends",
    "who was paid too much for something small",
    "who isn't allowed to come home",
    "who is hiding a guest",
    "who is loved for something they didn't do",
    "who broke the one rule",
];
/// Three cards: a place, something strange about it, and a person with a problem.
pub fn spark(v: &Vault, which: usize) -> String {
    match which {
        0 => suggest(v, "place"),
        1 => capital(pick(&STRANGE)),
        _ => format!("{} {}", pick(&PEOPLE), pick(&TROUBLES)),
    }
}

/// A name nobody in your world has yet.
pub fn suggest(v: &Vault, kind: &str) -> String {
    let own: Vec<String> =
        v.notes.values().filter(|n| n.prop("type").is_some_and(|t| t.trim().eq_ignore_ascii_case(kind))).map(|n| n.name.clone()).collect();
    let taken = |n: &str| v.notes.values().any(|x| x.name.eq_ignore_ascii_case(n));
    let mut name = name_of(kind, &own);
    for _ in 0..40 {
        if !taken(&name) {
            break;
        }
        name = name_of(kind, &own);
    }
    name
}
/// Names that appear in your world's notes but have no note of their own yet, the most used first.
pub fn missing_names(v: &Vault) -> Vec<(String, usize)> {
    let mut found: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    // Every note's name, ready to be asked about: going through them all for each word took seconds with thousands of notes.
    let plain = |n: &str| n.to_lowercase().trim_start_matches("the ").to_string();
    let names: std::collections::HashSet<String> = v.notes.values().map(|x| plain(&x.name)).collect();
    let has = |n: &str| names.contains(&plain(n));
    pattern!(LINK, r"!?\[\[([^\]|#]+)[^\]]*\]\]");
    pattern!(NAME, r"[a-z,;] ((?:[A-Z][a-z]{2,})(?: (?:of the |of )?[A-Z][a-z]{2,})*)");
    let common = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
        "January",
        "February",
        "March",
        "April",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
        "English",
        "God",
        "Mr",
        "Mrs",
    ];
    // Reading thousands of notes takes a moment, so it's shared between the processor's cores.
    let mut paths = v.notes_in("World");
    paths.push(index_path("World"));
    let hits = crate::vault::in_parts(&paths, 200, |part| {
        let mut out: Vec<(String, usize)> = vec![];
        for p in part {
            let Some(n) = v.note(p) else { continue };
            let body: String = n.lines().skip(n.body).collect::<Vec<_>>().join("\n");
            for m in LINK.captures_iter(&body) {
                let t = last(m[1].trim()).to_string();
                if !m[0].starts_with('!') && v.linked(&t, p).is_none() && !t.is_empty() && ext(&t).is_empty() {
                    out.push((t, 3));
                }
            }
            let text = LINK.replace_all(&body, " ");
            for m in NAME.captures_iter(&text) {
                let t = m[1].to_string();
                if !common.contains(&t.split(' ').next().unwrap()) && !has(&t) {
                    out.push((t, 1));
                }
            }
        }
        out
    });
    for (name, worth) in hits {
        let f = found.entry(name).or_default();
        f.0 += worth;
        f.1 += 1;
    }
    let mut l: Vec<_> = found.into_iter().filter(|(n, c)| c.0 > 1 && !has(n)).collect();
    l.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    l.truncate(8);
    l.into_iter().map(|(n, c)| (n, c.1)).collect()
}

/* ---------- Trophies ---------- */

#[derive(Default, Clone)]
pub struct Stats {
    kinds: [usize; 8],
    world: usize,
    pictures: usize,
    links: usize,
    done: usize,
    lectures: usize,
    answers: usize,
    quick: usize,
    days: usize,
    tiles: usize,
    games: usize,
    study: usize,
    focus: usize,
    palettes: usize,
    fonts: usize,
    goose: usize,
    /// The other counters, and how long you've kept up your best habit.
    other: BTreeMap<String, usize>,
    kept_up: usize,
    tried: (usize, usize),
}
impl Stats {
    fn n(&self, what: &str) -> usize {
        self.other.get(what).copied().unwrap_or(0)
    }
}
/// Where a trophy can be earned: what the button says, and the way there.
pub fn way_to(id: &str) -> Option<(&'static str, Act)> {
    let there = |f: fn(&mut App)| Some(("Take me there", act(f)));
    if let Some(k) = KINDS.iter().find(|k| k.id == id) {
        let k = k.id;
        return Some(("Make one", act(move |a| a.new_note(k, None))));
    }
    match id {
        "answer" | "answers" => Some(("Ask me one", act(|a| a.ask_question()))),
        "picture" | "link" | "kinds" | "places" | "characters" | "pictures" | "links" | "world" => there(|a| a.show_tab("World")),
        "done" | "dones" | "hundred" => there(|a| a.open_todos()),
        "quick" => Some(("Write one", act(|a| a.quick_note()))),
        "lecture" | "lectures" => there(|a| a.show_tab("School")),
        "tile" => there(|a| a.choose_program(false)),
        "game" => there(|a| a.show_tab("Games")),
        "focus" | "focused" => there(|a| a.open_focus(None)),
        "palette" => there(|a| a.open_tool("colours")),
        "font" => there(|a| a.open_tool("fonts")),
        "session" => there(|a| a.open_session(None)),
        "cards" => there(|a| a.open_practise(None)),
        "order" => Some(("Play it", act(|a| a.play_order()))),
        "board" => there(|a| a.open_boards()),
        "scape" => there(|a| a.open_scapes()),
        "scene" => there(|a| a.open_scenes()),
        "look" => there(|a| a.open_looks()),
        "studio" => there(|a| a.open_studio(None)),
        "plan" => there(|a| a.open_plan(None)),
        "sky" | "linked" => there(|a| a.open_sky(None)),
        "habit" => there(|a| a.open_habits()),
        "quickbar" => there(|a| a.quick_bar()),
        "wheel" => there(|a| a.open_wheel(None)),
        "healthy" => there(|a| a.open_checkup()),
        "explorer" => there(|a| a.open_news()),
        _ => None,
    }
}
#[derive(Default)]
pub struct Trophies {
    pub stats: Stats,
}
#[derive(Clone, Debug)]
pub struct Trophy {
    pub id: &'static str,
    pub rank: &'static str,
    pub name: &'static str,
    pub goal: &'static str,
    pub need: usize,
    pub have: usize,
    pub date: Option<String>,
    pub hidden: bool,
}
type Count = fn(&Stats) -> usize;
const TROPHIES: [(&str, &str, &str, &str, Count, usize); 49] = [
    ("place", "bronze", "Firm ground", "Make your first place.", |s| s.kinds[0], 1),
    ("character", "bronze", "Nice to meet you", "Make your first character.", |s| s.kinds[1], 1),
    ("faction", "bronze", "Picking sides", "Make your first faction.", |s| s.kinds[2], 1),
    ("creature", "bronze", "It has teeth", "Make your first creature.", |s| s.kinds[3], 1),
    ("item", "bronze", "Finders keepers", "Make your first item.", |s| s.kinds[4], 1),
    ("event", "bronze", "Back in the day", "Make your first event.", |s| s.kinds[5], 1),
    ("belief", "bronze", "Leap of faith", "Make your first belief.", |s| s.kinds[6], 1),
    ("culture", "bronze", "Local customs", "Make your first culture.", |s| s.kinds[7], 1),
    ("answer", "bronze", "Good question", "Answer a question about your world.", |s| s.answers, 1),
    ("picture", "bronze", "Picture this", "Give something in your world its own picture.", |s| s.pictures, 1),
    ("link", "bronze", "They know each other", "Link two notes in your world.", |s| s.links, 1),
    ("done", "bronze", "Off the list", "Tick off a to-do.", |s| s.done, 1),
    ("quick", "bronze", "Note to self", "Save a quick note to your Inbox.", |s| s.quick, 1),
    ("lecture", "bronze", "Front row", "Make your first lecture note.", |s| s.lectures, 1),
    ("tile", "bronze", "Make yourself at home", "Add a tile of your own.", |s| s.tiles, 1),
    ("game", "bronze", "Press start", "Start a game from here.", |s| s.games, 1),
    ("focus", "bronze", "Deep breath", "Finish a focus session.", |s| s.focus, 1),
    ("palette", "bronze", "Colour thief", "Keep the colours of a picture.", |s| s.palettes, 1),
    ("font", "bronze", "Just your type", "Make a font your favourite.", |s| s.fonts, 1),
    ("focused", "silver", "In the zone", "Finish 20 focus sessions.", |s| s.focus, 20),
    ("session", "bronze", "Hit the books", "Finish a study session.", |s| s.n("over"), 1),
    ("cards", "silver", "Card shark", "Answer 200 cards.", |s| s.n("cards"), 200),
    ("order", "silver", "History buff", "Put a timeline in perfect order.", |s| s.n("orders perfect"), 1),
    ("board", "bronze", "Blank canvas", "Make your first board.", |s| s.n("boards"), 1),
    ("scape", "bronze", "White noise", "Play a soundscape.", |s| s.n("scapes"), 1),
    ("scene", "bronze", "Set the scene", "Start a scene.", |s| s.n("scenes"), 1),
    ("look", "bronze", "Dressing up", "Change how the app looks.", |s| s.n("looks"), 1),
    ("studio", "silver", "Sound designer", "Mix a sound of your own.", |s| s.n("mixes"), 1),
    ("plan", "bronze", "Master plan", "Plan something in your day.", |s| s.n("planned"), 1),
    ("sky", "bronze", "Stargazer", "Look at the sky of your notes.", |s| s.n("sky"), 1),
    ("linked", "silver", "Constellation", "Link 10 notes in the sky or on a timeline.", |s| s.n("linked"), 10),
    ("habit", "silver", "Creature of habit", "Keep a habit up for 7 days.", |s| s.kept_up, 7),
    ("quickbar", "bronze", "Faster than a mouse", "Use the quick bar 10 times.", |s| s.n("quickbar"), 10),
    ("wheel", "bronze", "Colour theory", "See what goes with a colour.", |s| s.n("wheel"), 1),
    ("healthy", "silver", "Clean bill of health", "Have a check-up find nothing wrong in your notes.", |s| s.n("in order"), 1),
    ("explorer", "gold", "Tried everything", "Try every new thing there is.", |s| s.tried.0, 36),
    ("kinds", "silver", "A bit of everything", "Have one of every kind of World note.", |s| s.kinds.iter().filter(|k| **k > 0).count(), 8),
    ("places", "silver", "Well travelled", "Have 10 places.", |s| s.kinds[0], 10),
    ("characters", "silver", "Crowded tavern", "Have 10 characters.", |s| s.kinds[1], 10),
    ("answers", "silver", "Deep thinker", "Answer 10 questions about your world.", |s| s.answers, 10),
    ("pictures", "silver", "Gallery opening", "Give 10 things in your world their own picture.", |s| s.pictures, 10),
    ("links", "silver", "It's all connected", "Have 25 links between notes in your world.", |s| s.links, 25),
    ("dones", "silver", "On a roll", "Tick off 25 to-dos.", |s| s.done, 25),
    ("lectures", "silver", "Good student", "Have 10 lecture notes.", |s| s.lectures, 10),
    ("study", "silver", "Exam mode", "Open the study site on 7 different days.", |s| s.study, 7),
    ("days", "silver", "Regular", "Open the menu on 7 different days.", |s| s.days, 7),
    ("world", "gold", "Worldbuilder", "Have 50 notes in your world.", |s| s.world, 50),
    ("hundred", "gold", "Unstoppable", "Tick off 100 to-dos.", |s| s.done, 100),
    ("months", "gold", "Part of the furniture", "Open the menu on 60 different days.", |s| s.days, 60),
];
pub fn rank_colour(rank: &str) -> Colour {
    match rank {
        "silver" => rgba(207, 216, 226, 1.0),
        "gold" => rgba(243, 201, 90, 1.0),
        "platinum" => rgba(174, 224, 255, 1.0),
        _ => rgba(220, 154, 104, 1.0),
    }
}

impl App {
    /// One thing in the bower for each thing finished.
    pub fn bower_counts(&mut self) -> crate::bower::Counts {
        self.count_trophies();
        let s = &self.trophies.stats;
        let earned = TROPHIES.iter().filter(|t| (t.4)(s) >= t.5).count();
        let made = ["mockup kept", "stress kept", "critique kept", "queue done", "boards", "sketched", "made portfolio", "picture card"]
            .iter()
            .map(|k| s.n(k))
            .sum();
        [s.done, s.focus + s.n("over"), s.n("cards").div_ceil(10), s.quick + s.lectures + s.answers, made, earned, s.world / 5]
    }
    /// What one kind of thing in the bower was for, the newest first: a line and, where there is one, the note.
    pub fn bower_story(&mut self, kind: usize) -> Vec<(String, Option<String>)> {
        self.count_trophies();
        let name = |p: &str| (crate::vault::stem(p).to_string(), Some(p.to_string()));
        let count = |k: &str, one: &str| (self.s.count(k) > 0).then(|| (format!("{}: {one}", self.s.count(k)), None));
        let mut out: Vec<(String, Option<String>)> = match kind {
            0 => {
                let mut l = vec![];
                for p in self.v.todo_notes() {
                    let Some(n) = self.v.note(&p) else { continue };
                    for t in n.tasks.iter().rev().filter(|t| t.mark == 'x' || t.mark == 'X') {
                        l.push((t.text.clone(), Some(p.clone())));
                    }
                }
                l
            }
            1 => [count("focus", "focus timers finished"), count("over", "times you went past the timer")].into_iter().flatten().collect(),
            2 => count("cards", "cards answered").into_iter().collect(),
            3 => self.recents().iter().take(12).map(|(p, _)| name(p)).collect(),
            4 => [
                count("mockup kept", "mockups kept"),
                count("stress kept", "logo tests kept"),
                count("critique kept", "critiques kept"),
                count("queue done", "renders done from the queue"),
                count("boards", "boards made"),
                count("sketched", "sketches"),
                count("made portfolio", "portfolios made"),
                count("picture card", "picture cards"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            5 => {
                let won = self.s.trophies.clone().unwrap_or_default();
                let mut l: Vec<(String, String)> =
                    TROPHIES.iter().filter_map(|t| won.get(t.0).map(|day| (day.clone(), format!("{}  ·  {day}", t.2)))).collect();
                l.sort_by(|a, b| b.0.cmp(&a.0));
                l.into_iter().map(|x| (x.1, None)).collect()
            }
            _ => {
                let l = if self.v.has_folder("World") { self.v.notes_in("World") } else { vec![] };
                l.iter().map(|p| name(p)).collect()
            }
        };
        out.truncate(12);
        out
    }
    pub fn count_trophies(&mut self) {
        let world = if self.v.has_folder("World") { self.v.notes_in("World") } else { vec![] };
        let mut s = Stats { world: world.len(), ..Default::default() };
        for p in &world {
            if let Some(k) = self.v.kind_of(p) {
                s.kinds[KINDS.iter().position(|x| x.id == k.id).unwrap()] += 1;
            }
            if self.v.cover_of(p).is_some() {
                s.pictures += 1;
            }
            s.links += self
                .v
                .links_in(p)
                .iter()
                .filter(|l| *l != p && l.starts_with("World/") && self.v.note(l).is_some() && !self.v.is_index(l))
                .count();
        }
        s.done = self.v.todo_notes().iter().filter_map(|p| self.v.note(p)).map(|n| n.done()).sum();
        s.lectures = if self.v.has_folder("School") { self.v.notes_in("School").iter().filter(|p| !self.v.is_class(p)).count() } else { 0 };
        let c = |k: &str| self.s.count(k).max(0) as usize;
        (s.answers, s.quick, s.days, s.games, s.study, s.goose, s.focus, s.palettes, s.fonts, s.tiles) = (
            c("answers"),
            c("quick"),
            c("days"),
            c("games"),
            c("study"),
            c("goose"),
            c("focus"),
            c("palettes"),
            c("fonts"),
            self.s.own.len().max(c("tiles")),
        );
        s.other = self.s.counts.iter().map(|(k, n)| (k.clone(), (*n).max(0) as usize)).collect();
        let today = self.now.div_euclid(DAY);
        s.kept_up = self.s.daily.habits.iter().filter(|h| h.times >= 7).map(|h| h.kept_up(today) as usize).max().unwrap_or(0);
        s.tried = self.news_tried();
        self.trophies.stats = s;
    }
    /// Every trophy: the platinum one first, then the rest, and a hidden one once you've found it.
    pub fn trophy_list(&self) -> Vec<Trophy> {
        let none = BTreeMap::new();
        let dates = self.s.trophies.as_ref().unwrap_or(&none);
        let s = &self.trophies.stats;
        let mut l: Vec<Trophy> = TROPHIES
            .iter()
            .map(|&(id, rank, name, goal, count, need)| Trophy {
                id,
                rank,
                name,
                goal,
                need,
                have: count(s).min(need),
                date: dates.get(id).cloned(),
                hidden: false,
            })
            .collect();
        l.insert(
            0,
            Trophy {
                id: "all",
                rank: "platinum",
                name: "Master of worlds",
                goal: "Earn every other trophy.",
                need: l.len(),
                have: l.iter().filter(|t| t.date.is_some()).count(),
                date: dates.get("all").cloned(),
                hidden: false,
            },
        );
        l.push(Trophy {
            id: "goose",
            rank: "gold",
            name: "Honkers",
            goal: "Get on this app idea.",
            need: 1,
            have: s.goose.min(1),
            date: dates.get("goose").cloned(),
            hidden: true,
        });
        l
    }
    /// Hands out what you've earned. What you already had when you started here counts too, without a message.
    pub fn check_trophies(&mut self) {
        self.count_trophies();
        let first = self.s.trophies.is_none();
        let today = iso(self.now);
        if first {
            self.s.trophies = Some(BTreeMap::new());
            self.s.dirty = true;
        }
        let mut earned = vec![];
        for _ in 0..2 {
            for t in self.trophy_list().into_iter().filter(|t| t.date.is_none() && t.have >= t.need) {
                self.s.trophies.as_mut().unwrap().insert(t.id.into(), today.clone());
                self.s.dirty = true;
                earned.push(t);
            }
        } // twice, because the last one depends on the others
        if !first && self.s.trophy_messages {
            for t in &earned {
                self.toasts.cup("You earned a trophy", t.name, t.rank);
            }
        }
        if !earned.is_empty() {
            self.renew_info();
        }
    }

    /* ---------- Questions ---------- */

    /// The question that's waiting for you, with the names of your own notes in it.
    pub fn question(&mut self) -> String {
        let gone = !self.s.about.is_empty() && !self.v.has(&self.s.about);
        if self.s.question.is_empty() || gone {
            self.new_question();
        }
        self.s.question.clone()
    }
    pub fn new_question(&mut self) {
        let mut all: Vec<(String, String)> = vec![];
        for q in QUESTIONS {
            match q.find('{') {
                None => all.push((q.into(), String::new())),
                Some(i) => {
                    let k = &q[i + 1..q.find('}').unwrap()];
                    for p in self.v.notes_in("World") {
                        if self.v.kind_of(&p).is_some_and(|x| x.id == k) {
                            let n = stem(&p);
                            let name = n.strip_prefix("The ").map_or(n.to_string(), |r| format!("the {r}"));
                            all.push((q.replace(&format!("{{{k}}}"), &name), p.clone()));
                        }
                    }
                }
            }
        }
        let fresh: Vec<&(String, String)> = all.iter().filter(|q| !self.s.asked.contains(&q.0)).collect();
        let own: Vec<&(String, String)> = fresh.iter().copied().filter(|q| !q.1.is_empty()).collect(); // every other one is about something you made
        let from = if !own.is_empty() && luck(2) == 0 {
            own
        } else if fresh.is_empty() {
            self.s.asked.clear();
            all.iter().collect()
        } else {
            fresh
        };
        let (q, p) = from[luck(from.len())].clone();
        self.s.asked.push(q.clone());
        let n = self.s.asked.len();
        if n > 150 {
            self.s.asked.drain(..n - 150);
        }
        self.s.question = q;
        self.s.about = p;
        self.s.dirty = true;
    }
    /// A question that builds on the answer you just gave.
    pub fn follow_up(&mut self) -> String {
        NEXT[luck(NEXT.len())].to_string()
    }
    pub fn honk(&mut self) {
        self.sound(Sound::Trophy);
        self.s.counts.insert("goose".into(), 1);
        self.s.dirty = true;
        self.toasts.plain("Quak quak! Get on this app idea.");
        self.check_trophies();
    }
}
