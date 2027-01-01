//! Movement duel: two design movements side by side, and a quiz whose mistakes are remembered, so the two you keep confusing
//! can be looked at together.
use crate::{app::*, boxes::Options, gfx::*, pages::*, sounds::Sound, ui::*};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::Path};

pub struct Movement {
    pub name: &'static str,
    pub years: &'static str,
    pub place: &'static str,
    pub people: &'static str,
    pub ideas: &'static str,
    pub looks: &'static str,
    /// Works, each with its maker and year.
    pub works: [&'static str; 3],
}

#[rustfmt::skip]
pub const MOVEMENTS: [Movement; 19] = [
    Movement { name: "Arts and Crafts", years: "c. 1860–1920", place: "Britain", people: "William Morris, John Ruskin, C. R. Ashbee, C. F. A. Voysey",
        ideas: "Handwork over the machine, honest materials, art and craft as one, better lives for makers", looks: "Dense patterns from plants, visible joints, medieval echoes",
        works: ["Red House (Philip Webb for Morris, 1859)", "Strawberry Thief textile (Morris, 1883)", "Kelmscott Chaucer (1896)"] },
    Movement { name: "Art Nouveau", years: "c. 1890–1910", place: "Belgium, France and across Europe", people: "Alphonse Mucha, Victor Horta, Hector Guimard, Aubrey Beardsley",
        ideas: "A new style for a new century, everything designed together, nature as the model", looks: "Whiplash curves, long hair and stems, flat colour, drawn lettering",
        works: ["Hôtel Tassel (Horta, 1893)", "Gismonda poster (Mucha, 1894)", "Paris Métro entrances (Guimard, 1900)"] },
    Movement { name: "Vienna Secession", years: "1897–1910s", place: "Austria", people: "Gustav Klimt, Joseph Maria Olbrich, Koloman Moser, Josef Hoffmann",
        ideas: "Breaking with the academy, the total work of art, craft workshops", looks: "Squares and grids with ornament, gold, tall narrow formats",
        works: ["Secession Building (Olbrich, 1898)", "Ver Sacrum magazine (1898)", "Wiener Werkstätte (founded 1903)"] },
    Movement { name: "Deutscher Werkbund", years: "1907–1930s", place: "Germany", people: "Hermann Muthesius, Peter Behrens, Henry van de Velde",
        ideas: "Art and industry working together, quality and standard types for mass production", looks: "Plain, solid forms; one identity across buildings, products and print",
        works: ["AEG identity (Behrens, from 1907)", "AEG Turbine Factory (Behrens, 1909)", "Werkbund Exhibition, Cologne (1914)"] },
    Movement { name: "Futurism", years: "1909–1940s", place: "Italy", people: "F. T. Marinetti, Umberto Boccioni, Giacomo Balla, Fortunato Depero",
        ideas: "Speed, machines and noise; tear up the past", looks: "Repeated movement, diagonals, words set free across the page",
        works: ["Futurist Manifesto (Marinetti, 1909)", "Unique Forms of Continuity in Space (Boccioni, 1913)", "Zang Tumb Tumb (Marinetti, 1914)"] },
    Movement { name: "Dada", years: "1916–1924", place: "Zurich, Berlin, Paris, New York", people: "Hugo Ball, Tristan Tzara, Hannah Höch, Marcel Duchamp",
        ideas: "Anti-art: chance and nonsense as protest against the war", looks: "Photomontage, mixed typefaces, found objects",
        works: ["Cabaret Voltaire (Zurich, 1916)", "Fountain (Duchamp, 1917)", "Cut with the Kitchen Knife (Höch, 1919)"] },
    Movement { name: "Constructivism", years: "c. 1915–1930s", place: "Russia", people: "Alexander Rodchenko, El Lissitzky, Vladimir Tatlin, Varvara Stepanova",
        ideas: "Art in the service of the new society; the artist as engineer", looks: "Red and black, bold diagonals, photomontage, heavy type",
        works: ["Beat the Whites with the Red Wedge (Lissitzky, 1919)", "Monument to the Third International, model (Tatlin, 1920)", "Books! poster (Rodchenko, 1924)"] },
    Movement { name: "De Stijl", years: "1917–1931", place: "Netherlands", people: "Theo van Doesburg, Piet Mondrian, Gerrit Rietveld",
        ideas: "Pure abstraction as a universal order", looks: "Straight lines at right angles; red, yellow and blue with black, white and grey",
        works: ["Red and Blue Chair (Rietveld, 1918)", "Schröder House (Rietveld, 1924)", "Composition with Red, Blue and Yellow (Mondrian, 1930)"] },
    Movement { name: "Bauhaus", years: "1919–1933", place: "Germany: Weimar, Dessau, Berlin", people: "Walter Gropius, László Moholy-Nagy, Marcel Breuer, Herbert Bayer, Anni Albers",
        ideas: "Art, craft and technology as one; form follows function; learning in workshops", looks: "Simple geometry, sans-serif type, tubular steel, asymmetry",
        works: ["Wassily chair (Breuer, 1925)", "Universal typeface (Bayer, 1925)", "Dessau building (Gropius, 1926)"] },
    Movement { name: "Art Deco", years: "c. 1920–1940", place: "France, then worldwide", people: "A. M. Cassandre, Tamara de Lempicka, Émile-Jacques Ruhlmann",
        ideas: "Machine-age glamour and luxury; named after the 1925 Paris exhibition", looks: "Sunbursts, zigzags, stepped forms, chrome and lacquer",
        works: ["Nord Express poster (Cassandre, 1927)", "Chrysler Building (Van Alen, 1930)", "Normandie poster (Cassandre, 1935)"] },
    Movement { name: "Streamline Moderne", years: "1930s–1940s", place: "United States", people: "Raymond Loewy, Norman Bel Geddes, Henry Dreyfuss",
        ideas: "Aerodynamic shapes to make goods look fast and sell them", looks: "Rounded noses, speed lines, long horizontals",
        works: ["Chrysler Airflow (1934)", "20th Century Limited locomotive (Dreyfuss, 1938)", "Teardrop pencil sharpener (Loewy, 1933)"] },
    Movement { name: "Swiss Style", years: "1950s–1970s", place: "Switzerland", people: "Josef Müller-Brockmann, Armin Hofmann, Emil Ruder",
        ideas: "Clear, objective communication built on a grid", looks: "Grids, sans-serif, ragged right, photography, lots of space",
        works: ["Helvetica typeface (Miedinger, 1957)", "Giselle poster (Hofmann, 1959)", "Musica Viva posters (Müller-Brockmann, 1950s)"] },
    Movement { name: "Ulm School", years: "1953–1968", place: "Germany", people: "Max Bill, Otl Aicher, Tomás Maldonado, Hans Gugelot",
        ideas: "Design as a method with science behind it; whole systems", looks: "Grey, exact, modular",
        works: ["Ulm stool (Bill and Gugelot, 1954)", "Braun SK 4 record player (Gugelot and Rams, 1956)", "Lufthansa identity (Aicher, 1962)"] },
    Movement { name: "Mid-century Modern", years: "c. 1945–1969", place: "United States and Scandinavia", people: "Charles and Ray Eames, Eero Saarinen, Arne Jacobsen",
        ideas: "Good design for everyday homes with new materials", looks: "Organic curves, moulded plywood and fibreglass, slim legs",
        works: ["Lounge Chair (Eames, 1956)", "Tulip chair (Saarinen, 1956)", "Egg chair (Jacobsen, 1958)"] },
    Movement { name: "Pop", years: "1950s–1970s", place: "Britain and the United States", people: "Richard Hamilton, Andy Warhol, Roy Lichtenstein",
        ideas: "Advertising, comics and mass production as subject matter", looks: "Flat bright colour, dots, repetition, irony",
        works: ["Just What Is It That Makes Today's Homes So Different? (Hamilton, 1956)", "Campbell's Soup Cans (Warhol, 1962)", "Whaam! (Lichtenstein, 1963)"] },
    Movement { name: "Psychedelia", years: "c. 1965–1970", place: "San Francisco and London", people: "Wes Wilson, Victor Moscoso, Rick Griffin",
        ideas: "Posters for a counterculture, made to be decoded slowly", looks: "Vibrating colour pairs, melting lettering, borrowed Art Nouveau",
        works: ["Fillmore concert posters (Wilson, 1966)", "Neon Rose series (Moscoso, 1966)", "Flying Eyeball poster (Griffin, 1968)"] },
    Movement { name: "Punk", years: "mid-1970s–1980s", place: "Britain and the United States", people: "Jamie Reid, Linder Sterling, Arturo Vega",
        ideas: "Do it yourself; attack polish and authority", looks: "Ransom-note letters, photocopies, torn collage",
        works: ["Orgasm Addict sleeve (Sterling, 1977)", "God Save the Queen sleeve (Reid, 1977)", "Ramones logo (Vega, 1970s)"] },
    Movement { name: "Memphis", years: "1980–1987", place: "Milan, Italy", people: "Ettore Sottsass, Michele De Lucchi, Nathalie du Pasquier",
        ideas: "Playfulness against good taste and pure function", looks: "Clashing colour, patterned laminate, odd stacked shapes",
        works: ["Carlton room divider (Sottsass, 1981)", "Tahiti lamp (Sottsass, 1981)", "First Memphis show, Milan (1981)"] },
    Movement { name: "Postmodernism", years: "1970s–1990s", place: "United States and Europe", people: "Robert Venturi, Michael Graves, Wolfgang Weingart, April Greiman",
        ideas: "\"Less is a bore\": quotation, ornament and irony are allowed again", looks: "Broken grids, layered type, classical bits in pastel",
        works: ["Learning from Las Vegas (Venturi and others, 1972)", "Portland Building (Graves, 1982)", "Alessi 9093 kettle (Graves, 1985)"] },
];

/// What you got wrong: how often the second was taken for the first.
#[derive(Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Score {
    pub right: u32,
    pub asked: u32,
    pub mixed: BTreeMap<String, u32>,
}
pub fn load(data: &Path) -> Score {
    crate::base::kept_in(&data.join("duel.json"))
}
fn keep(data: &Path, s: &Score) -> std::io::Result<()> {
    crate::base::keep_in(&data.join("duel.json"), s)
}
/// The pairs you've confused, the worst first.
pub fn mixed_pairs(s: &Score) -> Vec<(usize, usize, u32)> {
    let at = |n: &str| MOVEMENTS.iter().position(|m| m.name == n);
    let mut l: Vec<(usize, usize, u32)> = s
        .mixed
        .iter()
        .filter_map(|(k, n)| {
            let (a, b) = k.split_once('|')?;
            Some((at(a)?, at(b)?, *n))
        })
        .collect();
    l.sort_by(|a, b| b.2.cmp(&a.2).then(a.0.cmp(&b.0)));
    l
}
fn pair_key(a: usize, b: usize) -> String {
    format!("{}|{}", MOVEMENTS[a.min(b)].name, MOVEMENTS[a.max(b)].name)
}

/// A clue and what it belongs to.
pub struct Question {
    pub kind: &'static str,
    pub clue: String,
    pub answer: usize,
    pub choices: [usize; 4],
}
/// A question from a number: the same number, the same question.
pub fn question(seed: u64) -> Question {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut pick = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let n = MOVEMENTS.len();
    let answer = pick(n);
    let m = &MOVEMENTS[answer];
    let (kind, clue) = match pick(4) {
        0 => ("Which movement made this?", m.works[pick(3)].to_string()),
        1 => ("Which movement were they part of?", m.people.to_string()),
        2 => ("Which movement believed this?", m.ideas.to_string()),
        _ => ("Which movement looks like this?", m.looks.to_string()),
    };
    let mut choices = vec![answer];
    // Neighbours in time make it a real question.
    while choices.len() < 4 {
        let near = if choices.len() < 3 { (answer as i64 + pick(7) as i64 - 3).rem_euclid(n as i64) as usize } else { pick(n) };
        if !choices.contains(&near) {
            choices.push(near);
        }
    }
    for i in (1..4).rev() {
        choices.swap(i, pick(i + 1));
    }
    Question { kind, clue, answer, choices: [choices[0], choices[1], choices[2], choices[3]] }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Side,
    Quiz,
    Mixed,
}
pub struct DuelPage {
    tab: Tab,
    two: [usize; 2],
    seed: u64,
    /// What you chose for the question that's up.
    chose: Option<usize>,
    score: Score,
    body: Body,
}

const TAB: u32 = 100;
const LEFT: u32 = 1;
const RIGHT: u32 = 2;
const SHUFFLE: u32 = 3;
const NEXT: u32 = 4;
const CHOICE: u32 = 10;
const PAIR: u32 = 200;

impl App {
    pub fn open_duel(&mut self) {
        self.s.add("duel");
        let seed = self.now as u64;
        let score = load(&self.data);
        let a = (seed % MOVEMENTS.len() as u64) as usize;
        self.page(DuelPage { tab: Tab::Side, two: [a, (a + 1) % MOVEMENTS.len()], seed, chose: None, score, body: Default::default() });
    }
}

impl DuelPage {
    fn choose_one(&mut self, a: &mut App, side: usize) {
        let at = a.ui.spot(a.ui.focus).map_or(r(a.g.w / 2.0, a.g.h / 3.0, 1.0, 1.0), |s| s.r);
        let mut o = Options::new("Which movement?", at);
        for (i, m) in MOVEMENTS.iter().enumerate() {
            o.add("layers", m.name, move |a| {
                a.with_view::<DuelPage, _>(|p, _| p.two[side] = i);
            });
        }
        a.open(o);
    }
    fn answer(&mut self, a: &mut App, c: usize) {
        if self.chose.is_some() {
            return;
        }
        let q = question(self.seed);
        let Some(&chosen) = q.choices.get(c) else { return };
        self.chose = Some(chosen);
        self.score.asked += 1;
        if chosen == q.answer {
            self.score.right += 1;
            // Told apart: the pair counts for less.
            for other in q.choices {
                if let Some(n) = self.score.mixed.get_mut(&pair_key(q.answer, other)) {
                    *n = n.saturating_sub(1);
                }
            }
            self.score.mixed.retain(|_, n| *n > 0);
            a.sound(Sound::Tick);
        } else {
            *self.score.mixed.entry(pair_key(q.answer, chosen)).or_default() += 2;
            a.sound(Sound::Problem);
        }
        if let Err(e) = keep(&a.data, &self.score) {
            a.toasts.problem(format!("The score couldn't be kept: {e}"));
        }
    }
    /// Two movements, row by row. Returns how tall it came out.
    fn compare(&mut self, a: &mut App, two: [usize; 2], y: f32, buttons: bool) -> f32 {
        let (u, w, edge) = (a.u, a.g.w, a.edge());
        let gap = 18.0 * u;
        let wide = (w - edge * 2.0).min(a.m(1100.0, 1700.0));
        let col = (wide - gap) / 2.0;
        let pad = a.m(16.0, 24.0);
        let mut top = y;
        for (i, &m) in two.iter().enumerate() {
            let m = &MOVEMENTS[m];
            let x = edge + i as f32 * (col + gap);
            let h = a.m(64.0, 90.0);
            let b = r(x, y, col, h);
            a.g.glass(b, 16.0 * u, if i == 0 { accent(0.22) } else { GLASS_HOT }, 0.2);
            a.g.text(m.name, x + pad, y + h * 0.14, font(a.m(19.0, 30.0)).bold(), col - pad * 2.0, white(1.0));
            a.g.text(&format!("{}  ·  {}", m.years, m.place), x + pad, y + h * 0.62, font(a.m(12.0, 16.0)), col - pad * 2.0, white(0.85));
            if buttons {
                let key = id(("duel side", i));
                a.ui.row = 4;
                a.ui.put(&a.g, key, b, Act::Tell(if i == 0 { LEFT } else { RIGHT }));
                a.ring(key, b, 16.0 * u);
            }
            top = b.bottom();
        }
        let mut ly = top + 12.0 * u;
        let (label, text) = (font(a.m(11.5, 14.0)).weight(700), font(a.m(13.0, 17.0)).height(1.4).lines(8));
        type Part = fn(&Movement) -> String;
        let rows: [(&str, Part); 4] = [
            ("BELIEVED", |m| m.ideas.into()),
            ("LOOKS LIKE", |m| m.looks.into()),
            ("PEOPLE", |m| m.people.into()),
            ("WORKS", |m| m.works.join("\n")),
        ];
        for (row, (name, of)) in rows.iter().enumerate() {
            let said = two.map(|m| a.g.words(&of(&MOVEMENTS[m]), text, col - pad * 2.0));
            let high = said[0].h.max(said[1].h) + pad * 1.6 + a.m(20.0, 26.0);
            for (i, s) in said.iter().enumerate() {
                let x = edge + i as f32 * (col + gap);
                let b = r(x, ly, col, high);
                let key = id(("duel row", row, i));
                a.ui.row = 5 + row as u32;
                a.ui.put(&a.g, key, b, Act::None);
                self.body.at(key, ly - y + self.body.scroll.at, ly - y + high + self.body.scroll.at);
                a.g.glass(b, 14.0 * u, GLASS, 0.1);
                a.g.text(name, x + pad, ly + pad * 0.8, label, col, accent(1.0));
                a.g.say(s, x + pad, ly + pad * 0.8 + a.m(20.0, 26.0), white(0.92));
                a.ring(key, b, 14.0 * u);
            }
            ly += high + 10.0 * u;
        }
        ly - y
    }
}

impl View for DuelPage {
    fn name(&self) -> &'static str {
        "duel"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        match self.tab {
            Tab::Side => format!("{} against {}", MOVEMENTS[self.two[0]].name, MOVEMENTS[self.two[1]].name),
            Tab::Quiz => {
                let q = question(self.seed);
                format!("{} {} | answer {} | {} of {}", q.kind, q.clue, MOVEMENTS[q.answer].name, self.score.right, self.score.asked)
            }
            Tab::Mixed => mixed_pairs(&self.score)
                .iter()
                .map(|p| format!("{} / {} x{}", MOVEMENTS[p.0].name, MOVEMENTS[p.1].name, p.2))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.tab == Tab::Quiz && p.plain() && !p.again {
            if let Key::Char(c @ '1'..='4') = p.key {
                self.answer(a, c as usize - '1' as usize);
                return true;
            }
        }
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let buttons = if self.tab == Tab::Side { vec![(Some("shuffle"), "Another pair".to_string(), Act::Tell(SHUFFLE))] } else { vec![] };
        let mut y = a.page_head("Movement duel", "", buttons);
        a.ui.fallback = id(("duel tab", self.tab as usize));
        let tabs: Vec<Choice> =
            [(Tab::Side, "layers", "Side by side"), (Tab::Quiz, "circle-help", "Quiz"), (Tab::Mixed, "repeat", "Mix-ups")]
                .iter()
                .enumerate()
                .map(|(i, t)| (Some(t.1), t.2.to_string(), self.tab == t.0, Act::Tell(TAB + i as u32)))
                .collect();
        a.ui.row = 3;
        y += a.choices("duel tab", edge, y, w - edge * 2.0, &tabs) + 20.0 * u;
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let all = match self.tab {
            Tab::Side => self.compare(a, self.two, top, true),
            Tab::Quiz => {
                let q = question(self.seed);
                let wide = (w - edge * 2.0).min(a.m(760.0, 1200.0));
                a.g.text(q.kind, edge, top + 4.0 * u, font(a.m(13.0, 17.0)).weight(600), wide, accent(1.0));
                let clue = a.g.words(&q.clue, font(a.m(19.0, 30.0)).weight(600).height(1.3).lines(5), wide);
                a.g.say(&clue, edge, top + a.m(28.0, 40.0), white(1.0));
                let mut ly = top + a.m(28.0, 40.0) + clue.h + 22.0 * u;
                let high = a.m(46.0, 62.0);
                for (i, &c) in q.choices.iter().enumerate() {
                    let b = r(edge, ly, wide, high);
                    let key = id(("duel choice", i));
                    a.ui.row = 10 + i as u32;
                    a.ui.put(&a.g, key, b, Act::Tell(CHOICE + i as u32));
                    self.body.at(key, ly - top, ly - top + high);
                    let (mark, fill) = match self.chose {
                        Some(_) if c == q.answer => ("  ✓", [0.16, 0.55, 0.32, 0.75]),
                        Some(x) if x == c => ("  ✕", [0.66, 0.2, 0.22, 0.75]),
                        _ => ("", GLASS),
                    };
                    a.g.glass(b, 14.0 * u, fill, 0.14);
                    let label = format!("{}.  {}{mark}", i + 1, MOVEMENTS[c].name);
                    a.g.text(
                        &label,
                        b.x + 20.0 * u,
                        b.y + high / 2.0 - a.m(10.0, 13.0),
                        font(a.m(15.0, 20.0)).weight(500),
                        wide - 40.0 * u,
                        white(1.0),
                    );
                    a.ring(key, b, 14.0 * u);
                    ly += high + 10.0 * u;
                }
                if let Some(chosen) = self.chose {
                    let m = &MOVEMENTS[q.answer];
                    let said = if chosen == q.answer {
                        format!("Yes. {} ({}), {}.", m.name, m.years, m.place)
                    } else {
                        format!("It's {}. {}. You'll find the two under Mix-ups.", m.name, m.ideas.trim_end_matches('.'))
                    };
                    let t = a.g.words(&said, font(a.m(13.0, 17.0)).lines(5).height(1.4), wide);
                    a.g.say(&t, edge, ly + 4.0 * u, white(0.9));
                    ly += t.h + 18.0 * u;
                    let (label, key) = ("Next question", id("duel next"));
                    a.ui.row = 20;
                    let b = a.pill(key, (edge, ly), label, Some("arrow-right"), 0.0, true, Act::Tell(NEXT));
                    self.body.at(key, ly - top, b.bottom() - top);
                    ly = b.bottom();
                }
                let score = format!("{} right of {}", self.score.right, self.score.asked);
                a.g.text(&score, edge, ly + 16.0 * u, font(a.m(12.0, 15.0)), wide, QUIET);
                ly + 40.0 * u - top
            }
            Tab::Mixed => {
                let pairs = mixed_pairs(&self.score);
                if pairs.is_empty() {
                    a.g.text(
                        "Nothing mixed up. Movements you confuse in the quiz show up here.",
                        edge,
                        top + 8.0 * u,
                        font(a.m(15.0, 20.0)),
                        w - edge * 2.0,
                        QUIET,
                    );
                    60.0 * u
                } else {
                    let mut ly = 0.0;
                    for (n, p) in pairs.iter().take(8).enumerate() {
                        let said = format!("{}  and  {}", MOVEMENTS[p.0].name, MOVEMENTS[p.1].name);
                        let key = id(("duel pair", n));
                        a.ui.row = 10 + n as u32;
                        let b = a.pill(key, (edge, top + ly), &said, Some("layers"), a.m(420.0, 700.0), false, Act::Tell(PAIR + n as u32));
                        self.body.at(key, ly, ly + b.h);
                        ly += b.h + 10.0 * u;
                    }
                    ly
                }
            }
        };
        self.body.scroll.step(&mut a.ui, all + 60.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            LEFT => self.choose_one(a, 0),
            RIGHT => self.choose_one(a, 1),
            SHUFFLE => {
                let len = MOVEMENTS.len();
                self.two = [(self.two[0] + 3) % len, (self.two[1] + 7) % len];
                if self.two[0] == self.two[1] {
                    self.two[1] = (self.two[1] + 1) % len;
                }
                a.sound(Sound::Select);
            }
            NEXT => {
                self.seed = self.seed.wrapping_add(1);
                self.chose = None;
                a.ui.want = Some(id(("duel choice", 0usize)));
                a.sound(Sound::Select);
            }
            n if (CHOICE..CHOICE + 4).contains(&n) => self.answer(a, (n - CHOICE) as usize),
            n if (TAB..TAB + 3).contains(&n) => {
                self.tab = [Tab::Side, Tab::Quiz, Tab::Mixed][(n - TAB) as usize];
                self.body = Default::default();
                a.sound(Sound::Section);
            }
            n if n >= PAIR => {
                if let Some(p) = mixed_pairs(&self.score).get((n - PAIR) as usize) {
                    self.two = [p.0, p.1];
                    self.tab = Tab::Side;
                    self.body = Default::default();
                    a.sound(Sound::Open);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_question_has_its_answer_once() {
        for seed in 0..2000 {
            let q = question(seed);
            assert!(q.choices.contains(&q.answer));
            let mut c = q.choices.to_vec();
            c.sort_unstable();
            c.dedup();
            assert_eq!(c.len(), 4, "{seed}");
        }
        assert_eq!(question(7).clue, question(7).clue);
    }
    #[test]
    fn mix_ups_come_worst_first() {
        let mut s = Score::default();
        s.mixed.insert(pair_key(8, 7), 2);
        s.mixed.insert(pair_key(0, 1), 5);
        s.mixed.insert("Nobody|Bauhaus".into(), 9);
        assert_eq!(mixed_pairs(&s).iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), [(0, 1), (7, 8)]);
    }
}
