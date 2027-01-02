//! When this happens, do that: when a game starts, at a time of day, when the laptop is unplugged.
use crate::{
    app::*,
    base::*,
    boxes::{Chip, Form},
    gfx::*,
    pages::*,
    sounds::Sound,
    ui::*,
};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// What sets a rule off.
pub const WHENS: [(&str, &str); 6] = [
    ("game-starts", "A game starts"),
    ("game-closes", "A game closes"),
    ("time", "At a time"),
    ("opens", "Bowerbird opens"),
    ("battery", "Unplugged"),
    ("mains", "Plugged in"),
];
/// What it does.
pub const DOS: [(&str, &str); 5] = [
    ("open", "Open a program"),
    ("close", "Close a program"),
    ("scene", "Start a scene"),
    ("sound", "Play a soundscape"),
    ("say", "Show a message"),
];

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Rule {
    pub when: String,
    /// The game's name (empty: any game) or the time, "17:30".
    pub which: String,
    pub act: String,
    pub what: String,
    /// A program opened for a game closes with it.
    pub close_after: bool,
    pub off: bool,
    /// The day a timed rule last ran.
    pub ran: i64,
}
impl Rule {
    pub fn said(&self) -> String {
        let when = match self.when.as_str() {
            "game-starts" if self.which.is_empty() => "When any game starts".into(),
            "game-starts" => format!("When {} starts", self.which),
            "game-closes" if self.which.is_empty() => "When any game closes".into(),
            "game-closes" => format!("When {} closes", self.which),
            "time" => format!("Every day at {}", self.which),
            "opens" => "When Bowerbird opens".into(),
            "battery" => "When the laptop is unplugged".into(),
            _ => "When the laptop is plugged in".into(),
        };
        let then = match self.act.as_str() {
            "open" if self.close_after => format!("open {} until it closes", short(&self.what)),
            "open" => format!("open {}", short(&self.what)),
            "close" => format!("close {}", short(&self.what)),
            "scene" => format!("start the scene {}", self.what),
            "sound" => format!("play {}", self.what),
            _ => format!("say “{}”", self.what),
        };
        format!("{when}, {then}")
    }
    /// Is this the moment for it?
    pub fn fits(&self, what: &str, game: &str) -> bool {
        !self.off
            && self.when == what
            && (self.which.is_empty() || !what.starts_with("game") || game.to_lowercase().contains(&self.which.to_lowercase()))
    }
    /// A timed rule is due from its minute until ten minutes after, once a day.
    pub fn due(&self, now: i64) -> bool {
        let Some(at) = minutes_of(&self.which) else { return false };
        let since = now.rem_euclid(DAY) - at * 60;
        !self.off && self.when == "time" && (0..600).contains(&since) && self.ran != now.div_euclid(DAY)
    }
}
/// "17:30", "7.05" or "9pm" as minutes after midnight.
pub fn minutes_of(t: &str) -> Option<i64> {
    let t = t.trim().to_lowercase();
    let (t, add) = match (t.strip_suffix("pm"), t.strip_suffix("am")) {
        (Some(x), _) => (x.trim().to_string(), Some(12)),
        (_, Some(x)) => (x.trim().to_string(), Some(0)),
        _ => (t, None),
    };
    let (h, m) = t.split_once([':', '.']).unwrap_or((&t, "0"));
    let (mut h, m): (i64, i64) = (h.trim().parse().ok()?, m.trim().parse().ok()?);
    if let Some(add) = add {
        if !(1..=12).contains(&h) {
            return None;
        }
        h = h % 12 + add;
    }
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}
fn short(target: &str) -> String {
    let p = Path::new(target);
    match (p.is_absolute(), p.file_stem()) {
        (true, Some(s)) => s.to_string_lossy().into_owned(),
        _ => target.to_string(),
    }
}
fn stem(p: &str) -> String {
    Path::new(p).file_stem().map_or_else(String::new, |s| s.to_string_lossy().to_lowercase())
}

/// The rules and what's been going on with them.
#[derive(Default)]
pub struct Rules {
    pub list: Vec<Rule>,
    loaded: bool,
    /// "Bowerbird opens" has had its turn.
    begun: bool,
    battery: Option<bool>,
    /// Programs opened for a game, to close with it: the game and the program.
    opened: Vec<(String, String)>,
}

impl App {
    pub fn load_rules(&mut self) {
        if self.rules.loaded {
            return;
        }
        self.rules.loaded = true;
        self.rules.list = crate::base::kept_in(&self.data.join("rules.json"));
    }
    pub fn save_rules(&mut self) {
        let _ = crate::base::keep_in(&self.data.join("rules.json"), &self.rules.list);
    }
    /// Called now and then while the app runs.
    pub fn tend_rules(&mut self) {
        // A rule names programs as your lists do, so it waits until those are read.
        if !self.things.ready {
            return;
        }
        let first = !std::mem::replace(&mut self.rules.begun, true);
        self.load_rules();
        let events: Vec<(bool, String)> = std::mem::take(&mut *crate::whereami::EVENTS.lock().unwrap_or_else(|e| e.into_inner()));
        if first {
            self.rule_moment("opens", "");
        }
        for (began, game) in events {
            self.game_rules(began, &game);
        }
        let battery = self.on_battery;
        if self.rules.battery.is_some_and(|b| b != battery) {
            self.rule_moment(if battery { "battery" } else { "mains" }, "");
        }
        self.rules.battery = Some(battery);
        let (now, today) = (self.now, self.now.div_euclid(DAY));
        let due: Vec<usize> = (0..self.rules.list.len()).filter(|&i| self.rules.list[i].due(now)).collect();
        if !due.is_empty() {
            for &i in &due {
                self.rules.list[i].ran = today;
            }
            self.save_rules();
            for i in due {
                let rule = self.rules.list[i].clone();
                self.run_rule(&rule, "");
            }
        }
    }
    pub fn game_rules(&mut self, began: bool, game: &str) {
        self.load_rules();
        self.rule_moment(if began { "game-starts" } else { "game-closes" }, game);
        if !began {
            let mine: Vec<String> = self.rules.opened.iter().filter(|o| o.0 == game).map(|o| o.1.clone()).collect();
            self.rules.opened.retain(|o| o.0 != game);
            for program in mine {
                self.close_program(&program);
            }
        }
    }
    fn rule_moment(&mut self, what: &str, game: &str) {
        let list: Vec<Rule> = self.rules.list.iter().filter(|r| r.fits(what, game)).cloned().collect();
        for rule in list {
            self.run_rule(&rule, game);
        }
    }
    /// A program by the name in your lists or the Start menu, or a path: what to open, and with what.
    pub fn program_called(&self, name: &str) -> Option<(String, String)> {
        let want = name.trim().to_lowercase();
        if want.is_empty() {
            return None;
        }
        if let Some(t) = self.things.all().find(|t| t.title.to_lowercase() == want) {
            return Some((t.target.clone(), t.args.clone()));
        }
        if let Some(p) = self.things.programs.iter().find(|p| p.0.to_lowercase() == want) {
            return Some((p.1.clone(), String::new()));
        }
        if let Some(t) = self.things.all().find(|t| t.title.to_lowercase().starts_with(&want)) {
            return Some((t.target.clone(), t.args.clone()));
        }
        if let Some(p) = self.things.programs.iter().find(|p| p.0.to_lowercase().starts_with(&want)) {
            return Some((p.1.clone(), String::new()));
        }
        let name = name.trim();
        (Path::new(name).is_absolute() || name.starts_with("http://") || name.starts_with("https://"))
            .then(|| (name.to_string(), String::new()))
    }
    fn windows_of(&self, program: &str) -> Vec<isize> {
        let want = match self.program_called(program) {
            Some((t, _)) if t.to_lowercase().ends_with(".exe") || t.to_lowercase().ends_with(".lnk") => stem(&t),
            _ => program.to_lowercase(),
        };
        let open = self.os.windows_open();
        open.iter().filter(|o| stem(&o.path) == want || o.name.to_lowercase() == program.to_lowercase()).map(|o| o.window).collect()
    }
    /// Asks a program to close, as its own close button does. It can still ask about unsaved work.
    fn close_program(&mut self, program: &str) {
        for w in self.windows_of(program) {
            self.os.close_window(w);
        }
    }
    pub fn run_rule(&mut self, rule: &Rule, game: &str) {
        self.s.add("rules-ran");
        match rule.act.as_str() {
            "open" => {
                let Some((target, args)) = self.program_called(&rule.what) else {
                    return self.toasts.problem(format!("A rule couldn't find {}.", rule.what));
                };
                // One that's already open is yours: it isn't closed later.
                if !self.windows_of(&rule.what).is_empty() {
                    return;
                }
                self.os.open(&target, &args);
                if rule.close_after && !game.is_empty() {
                    self.rules.opened.push((game.to_string(), rule.what.clone()));
                }
            }
            "close" => self.close_program(&rule.what),
            "scene" => match self.scene_called(&rule.what) {
                Some(i) => self.start_scene(i),
                None => self.toasts.problem(format!("A rule couldn't find the scene {}.", rule.what)),
            },
            "sound" => self.play_place(&rule.what),
            _ => {
                self.sound(Sound::Saved);
                self.toasts.with("zap", rule.what.clone(), act(|a| a.open_laptop("rules")));
            }
        }
    }
    /// Why a new rule wouldn't work, if it wouldn't.
    fn rule_wrong(&self, r: &Rule) -> Option<String> {
        if r.when == "time" && minutes_of(&r.which).is_none() {
            return Some("Type the time like 17:30.".into());
        }
        match r.act.as_str() {
            "open" if self.program_called(&r.what).is_none() => {
                Some("I don't know that program. Use its name from Apps, or its full path.".into())
            }
            "scene" if self.scene_called(&r.what).is_none() => Some("There's no scene with that name.".into()),
            _ if r.what.trim().is_empty() => Some("Say what it should do.".into()),
            _ => None,
        }
    }
    fn new_rule(&mut self) {
        let chip = |value: &str, label: &str| Chip { icon: "", label: label.into(), value: value.into() };
        let chips = |l: &[(&str, &str)]| l.iter().map(|x| chip(x.0, x.1)).collect::<Vec<_>>();
        self.open(
            Form::new("new rule", "A new rule", "Make it")
                .icon("zap")
                .chips("When", "when", chips(&WHENS), Some(0))
                .field("Which game (empty for any), or the time like 17:30", 1)
                .chips("Then", "act", chips(&DOS), Some(0))
                .field("What: a program, scene, sound or your message", 1)
                .chips("With a game", "after", vec![chip("stay", "Leave it open"), chip("close", "Close it with the game")], Some(0))
                .save(|a, f| {
                    let mut r = Rule {
                        when: f.chosen(0).unwrap_or("game-starts").into(),
                        which: f.text(0).trim().into(),
                        act: f.chosen(1).unwrap_or("open").into(),
                        what: f.text(1).trim().into(),
                        close_after: f.chosen(2) == Some("close"),
                        off: false,
                        ran: 0,
                    };
                    if let Some(why) = a.rule_wrong(&r) {
                        return Err(why);
                    }
                    // Made just after its time, it begins tomorrow.
                    if r.due(a.now) {
                        r.ran = a.now.div_euclid(DAY);
                    }
                    a.load_rules();
                    a.rules.list.push(r);
                    a.save_rules();
                    a.s.add("rule-made");
                    Ok(())
                }),
        );
    }
}

const NEW: u32 = 1;
const FLIP: u32 = 100;
const DROP: u32 = 1000;

#[derive(Default)]
pub struct RulesPage {
    body: Body,
}
impl View for RulesPage {
    fn name(&self) -> &'static str {
        "rules"
    }
    fn state(&self) -> String {
        "rules".into()
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "On or off"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        a.load_rules();
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let mut y = a.page_head("Rules", "", vec![(Some("plus"), "New rule".to_string(), Act::Tell(NEW))]);
        a.ui.fallback = id(("page button", 0));
        let wide = (w - edge * 2.0).min(1100.0 * u);
        if a.rules.list.is_empty() {
            let t = "Nothing yet. A rule does one thing by itself when something happens, such as opening your music when a game starts, or showing a message at 22:00.";
            a.g.text(t, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        a.g.text("Rules work while Bowerbird is open or waiting by the clock.", edge, y, font(a.m(13.0, 17.0)), wide, QUIET);
        y += a.m(28.0, 38.0);
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let each = a.m(50.0, 66.0);
        let gap = 8.0 * u;
        let list = a.rules.list.clone();
        for (i, rule) in list.iter().enumerate() {
            let cy = top + i as f32 * (each + gap);
            let del = each;
            let row = r(edge, cy, wide - del - gap, each);
            let key = id(("rule", i));
            a.ui.row = 5 + i as u32;
            a.ui.put(&a.g, key, row, Act::Tell(FLIP + i as u32));
            self.body.at(key, cy - top, cy - top + each + gap);
            a.g.block(row, 10.0 * u, white(if a.ui.lit(key) { 0.13 } else { 0.06 }));
            let s = a.m(20.0, 26.0);
            let icon = if rule.off { "circle" } else { "circle-check" };
            a.g.icon(icon, edge + 16.0 * u, cy + (each - s) / 2.0, s, 1.9, if rule.off { white(0.45) } else { accent(1.0) });
            let tx = edge + 28.0 * u + s;
            a.g.text(
                &rule.said(),
                tx,
                cy + each / 2.0 - a.m(9.0, 12.0),
                font(a.m(14.0, 18.0)),
                row.right() - tx - 12.0 * u,
                white(if rule.off { 0.5 } else { 0.95 }),
            );
            a.ring(key, row, 10.0 * u);
            let bin = r(edge + wide - del, cy, del, each);
            let bk = id(("rule bin", i));
            a.ui.put(&a.g, bk, bin, Act::Tell(DROP + i as u32));
            a.g.block(bin, 10.0 * u, white(if a.ui.lit(bk) { 0.18 } else { 0.06 }));
            a.g.icon("trash-2", bin.x + (del - s) / 2.0, cy + (each - s) / 2.0, s, 1.8, white(0.75));
            a.ring(bk, bin, 10.0 * u);
        }
        let all = list.len() as f32 * (each + gap);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            NEW => a.new_rule(),
            n if n >= DROP => {
                let i = (n - DROP) as usize;
                if i < a.rules.list.len() {
                    let gone = a.rules.list.remove(i);
                    a.save_rules();
                    let back = gone.clone();
                    a.toasts.with(
                        "trash-2",
                        "Rule removed. Press to bring it back.",
                        act(move |a| {
                            a.rules.list.push(back.clone());
                            a.save_rules();
                        }),
                    );
                }
            }
            n if n >= FLIP => {
                if let Some(r) = a.rules.list.get_mut((n - FLIP) as usize) {
                    r.off = !r.off;
                    a.save_rules();
                    a.sound(Sound::Tick);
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
    fn times_are_read_and_rules_fit_their_moment() {
        assert_eq!(minutes_of("17:30"), Some(1050));
        assert_eq!(minutes_of("9pm"), Some(1260));
        assert_eq!(minutes_of("12am"), Some(0));
        assert_eq!(minutes_of("25:00"), None);
        let r = Rule { when: "game-starts".into(), which: "tern".into(), act: "say".into(), what: "x".into(), ..Default::default() };
        assert!(r.fits("game-starts", "Lantern Run"));
        assert!(!r.fits("game-closes", "Lantern Run"));
        assert!(!r.fits("game-starts", "Other"));
        let t = Rule { when: "time".into(), which: "17:30".into(), ..Default::default() };
        let day = 20_000 * DAY;
        assert!(!t.due(day + 1049 * 60));
        assert!(t.due(day + 1050 * 60 + 5));
        assert!(!t.due(day + 1061 * 60));
        assert!(!Rule { ran: 20_000, ..t }.due(day + 1050 * 60 + 5));
    }
}
