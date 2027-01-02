//! The app: what it knows, what happens when you press something, and how one picture on the screen comes about.
use crate::{
    audio::Audio,
    base::*,
    gfx::*,
    home::{Home, tile_id},
    pics::*,
    sounds::Sound,
    store::Store,
    ui::*,
    vault::*,
    world::Trophies,
};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

pub const PANEL: Colour = rgba(17, 25, 39, 0.76);
/// The colour of frosted glass, which lets the background shine through.
pub const GLASS: Colour = rgba(38, 49, 66, 0.4);
pub const GLASS_HOT: Colour = rgba(104, 124, 156, 0.46);
pub const INK: Colour = rgba(10, 15, 26, 1.0);
pub const QUIET: Colour = white(0.8);
pub const LATE: Colour = rgba(255, 170, 162, 1.0);
pub const NOW: Colour = rgba(255, 192, 122, 1.0);
pub const SOON: Colour = rgba(255, 227, 154, 1.0);
pub fn level_colour(l: Level) -> Colour {
    match l {
        Level::Late => LATE,
        Level::Now => NOW,
        Level::Soon => SOON,
        _ => QUIET,
    }
}

/// What the big background should look like for a screen.
#[derive(Clone, Copy, Default, Debug)]
pub struct Look {
    pub blur: f32,
    pub dim: f32,
    pub shade: f32,
    pub banner: f32,
    pub scroll: f32,
    pub near: f32,
}
pub const HOME_LOOK: Look = Look { blur: 0.0, dim: 0.0, shade: 1.0, banner: 0.0, scroll: 0.0, near: 0.0 };
pub const PAGE_LOOK: Look = Look { blur: 1.0, dim: 0.34, shade: 0.35, banner: 0.0, scroll: 0.0, near: 0.05 };

/// How a view sits on the screen: over everything, as a box in the middle, along the bottom, or as a menu.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sort {
    Page,
    Box,
    Sheet,
    Menu,
}

/// A screen or pop-up on top of the home screen.
/// This view, if it's of that kind.
pub fn kind_of<V: 'static>(v: &mut dyn View) -> Option<&mut V> {
    (v as &mut dyn std::any::Any).downcast_mut::<V>()
}
pub trait View: std::any::Any {
    fn name(&self) -> &'static str;
    fn sort(&self) -> Sort {
        Sort::Page
    }
    fn draw(&mut self, a: &mut App);
    /// A button with Act::Tell was pressed.
    fn press(&mut self, _a: &mut App, _n: u32) {}
    /// Returns true if it dealt with the key.
    fn key(&mut self, _a: &mut App, _p: Press) -> bool {
        false
    }
    fn text(&mut self, _a: &mut App, _t: &str) {}
    /// The text that's being written, for the keyboard that comes up when you use a controller.
    fn writes(&mut self, _a: &App) -> Option<crate::typing::Writes<'_>> {
        None
    }
    /// Whether the sticks of a controller fly here. It asks `pad::grip` where to.
    fn flies(&self) -> bool {
        false
    }
    /// Whether the pointer is hidden and stays where it is, and moving the mouse looks around instead.
    fn grabs(&self) -> bool {
        false
    }
    /// How far the mouse went while the page has it.
    fn turned(&mut self, _a: &mut App, _dx: f32, _dy: f32) {}
    /// Whether letters are typed here, instead of doing something.
    fn typing(&self) -> bool {
        false
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, _dy: f32) {}
    fn mouse(&mut self, _a: &mut App, _m: Mouse) -> bool {
        false
    }
    /// Whether it looks the same when the mouse only moves on over the same thing. Say no if `mouse` does something with that.
    fn mouse_passes(&self) -> bool {
        true
    }
    /// Whether it can be pulled along with the mouse: sideways, and up and down. Asked when the button goes down on something that has no
    /// use for the mouse itself.
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, true)
    }
    /// Esc or the back button. True if it only went one step back inside.
    fn back(&mut self, _a: &mut App) -> bool {
        false
    }
    fn changed(&mut self, _a: &mut App) {}
    /// For tests: what it shows, in words.
    fn state(&self) -> String {
        String::new()
    }
    /// The note it shows.
    fn about(&self) -> Option<String> {
        None
    }
    /// How it can be opened again after it was closed, and what it's called then. Most pages are found by their name.
    fn reopens(&self, _a: &App) -> Option<(String, Act)> {
        None
    }
    /// A note got another name.
    fn moved(&mut self, _a: &mut App, _old: &str, _new: &str) {}
    /// It's about to go away: the last chance to save something.
    fn leave(&mut self, _a: &mut App) {}
    fn dropped(&mut self, _a: &mut App, _paths: &[String]) -> bool {
        false
    }
    fn look(&self, _a: &App) -> Look {
        PAGE_LOOK
    }
    /// The picture behind it, if it's not the one of the selected tile.
    fn scene(&self, _a: &App) -> Option<Src> {
        None
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Open"), (Cap::Back, "Back")]
    }
    /// The sound it makes when it goes away.
    fn closing(&self) -> Sound {
        Sound::Close
    }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mouse {
    Down(f32, f32),
    Move(f32, f32),
    Up(f32, f32),
}
/// A page that's being moved with the mouse button held down, and rolls on when you let go.
pub struct Pull {
    from: (f32, f32),
    ways: (bool, bool),
    /// The number of the view, 0 is the menu.
    of: u64,
    on: bool,
    side: bool,
    held: bool,
    moved: f32,
    /// Pixels a second.
    speed: f32,
}
/// Something you can press, whatever you're holding.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cap {
    Open,
    Back,
    Tick,
    Search,
    Centre,
    Left,
    Right,
    Options,
    Text(&'static str),
}

pub struct Layer {
    pub n: u64,
    pub view: Option<Box<dyn View>>,
    pub back: u64,
    pub opened: f64,
    pub closing: bool,
    pub quiet: bool,
}
pub struct Leaving {
    pub view: Box<dyn View>,
    at: f64,
    /// How far it had come in when it was closed.
    shown: f32,
}
/// How long a screen takes to come in.
fn secs_in(s: Sort) -> f32 {
    match s {
        Sort::Page => 0.35,
        Sort::Menu => 0.16,
        _ => 0.22,
    }
}

/// Facts that take a moment to work out, renewed when a note changes.
#[derive(Default)]
pub struct Facts {
    pub todos: Vec<Todo>,
    pub exams: Vec<Exam>,
    pub recent: Vec<String>,
    /// Names without a note, worked out when they're needed.
    pub missing: std::cell::OnceCell<Vec<(String, usize)>>,
}

/// The big pictures behind everything.
/// Light that runs once around what you're on: the picture, the ring around it, and when it began.
#[derive(Clone, Copy)]
pub struct Shine {
    pub a: R,
    pub ring: R,
    pub round: f32,
    pub width: f32,
    pub radius: f32,
    pub start: f64,
    /// How far the tile itself has come.
    pub strong: f32,
}
impl Shine {
    /// In seconds.
    pub const LASTS: f64 = 1.3;
}
#[derive(Default)]
struct Stage {
    a: Option<Rc<Pic>>,
    b: Option<Rc<Pic>>,
    key: Option<Src>,
    want: Option<Src>,
    since: f64,
    start: f64,
    born: [f64; 2],
    /// Where the slow drift was when each of them came.
    seat: [f64; 2],
    /// How far the drift has come, when that was, and how fast it goes: 1, or less while nobody is there.
    clock: f64,
    clock_at: f64,
    speed: f32,
    turn: [f32; 2],
    /// From which side a picture comes in: -1, 0 or 1.
    side: [f32; 2],
    look: Look,
    sky: crate::sky::Sky,
    hurry: bool,
    /// How long it drifts one way, in seconds, and how long one picture fades into the next.
    way: f32,
    fade: f32,
}

/// After so many seconds without a key, the mouse or a controller the background comes to a stop. Then the app needs nothing at all.
const REST: f64 = 30.0;
impl Stage {
    /// How far the slow drift has come at a moment.
    fn clock(&self, t: f64) -> f64 {
        self.clock + (t - self.clock_at).max(0.0) * self.speed as f64
    }
    /// It never stops or starts with a jerk.
    fn tick(&mut self, t: f64, rests: bool, away: bool) {
        let gone = (t - self.clock_at).within(0.0, 0.2) as f32;
        (self.clock, self.clock_at) = (self.clock(t), t);
        self.speed += (if rests { 0.0 } else { 1.0 } - self.speed) * (1.0 - (-gone / 1.6).exp());
        if rests && (self.speed < 0.02 || away) {
            self.speed = 0.0;
        }
    }
}
pub const WINDOW_BUTTONS: [&str; 3] = ["window min", "window max", "window close"];
#[derive(Clone, Debug)]
pub enum Event {
    Key(Press),
    Up,
    Text(String),
    /// Whether Ctrl and Shift are down, for what the mouse does next.
    Mods(bool, bool),
    Move(f32, f32),
    /// The mouse was moved while the page has it.
    Turn(f32, f32),
    Down(f32, f32),
    Release(f32, f32),
    /// The middle button went down or up.
    Middle(bool, f32, f32),
    Menu(f32, f32),
    Wheel(f32, f32),
    Leave,
    Drop(Vec<String>, f32, f32),
    Files,
}

pub struct App {
    /// A game closed and you haven't been asked where you got to.
    pub asking_where: bool,
    /// Listening for a voice command.
    pub listening: bool,
    /// What there was to tell at the start has been told.
    pub shared_told: bool,
    /// The job Blender is doing for the app, if any.
    pub renders: crate::blender::Shared,
    /// Work being done away from the screen, such as an export or a batch of pictures.
    pub jobs: Vec<std::sync::mpsc::Receiver<Done>>,
    /// Large files that were copied on the side: where each came from, and where it waits.
    pub brought: std::collections::HashMap<String, std::path::PathBuf>,
    /// What comes back when a page is closed that it had opened: that page's name, how to open it again, and the section it was in.
    pub comes_back: Option<(&'static str, fn(&mut App), String)>,
    back_now: Option<(fn(&mut App), String)>,
    /// What came of the last study session.
    pub last_over: Option<crate::session::Over>,
    /// What you copied last, while the app runs.
    pub copied: Vec<crate::copied::Copied>,
    pub copied_n: u64,
    /// When the window has made room for the pipette.
    pub pick_at: f64,
    /// A screen snip that's about to begin.
    pub snipping: Option<crate::snip::Snipping>,
    /// What your PDFs say, and whether reading them has begun.
    pub pdfs: crate::inside::Index,
    pub pdfs_begun: bool,
    pub copies: crate::copies::Copies,
    /// Pages you closed, the last one at the end: what they're called and how they open again.
    pub closed: Vec<(String, Act)>,
    /// How full the controller's battery is, and whether it's charging.
    pub pad_power: Option<(u8, bool)>,
    /// The next one of each to-do that came back, by the one that was ticked.
    pub again: std::collections::HashMap<String, String>,
    pub fonts: crate::fonts::Fonts,
    pub scape: crate::scapes::Scape,
    pub practise: crate::practise::Practise,
    pub boards: crate::boards::Boards,
    /// Pictures for a board that's still being named.
    pub fresh_files: Vec<String>,
    /// The computer runs on its battery now.
    pub on_battery: bool,
    pub g: Gfx,
    pub ui: Ui,
    pub v: Vault,
    pub s: Store,
    pub pics: Pics,
    pub audio: Audio,
    pub trophies: Trophies,
    pub facts: Rc<Facts>,
    pub home: Home,
    pub views: Vec<Layer>,
    pub leaving: Vec<Leaving>,
    pub toasts: crate::toast::Toasts,
    stage: Stage,
    pub now: i64,
    pub hour: i64,
    pub u: f32,
    pub dpi: f32,
    pub t: f64,
    pub testing: bool,
    pub used: f64,
    pub less: bool,
    pub in_front: bool,
    pub data: PathBuf,
    pub pad: Option<crate::pad::Kind>,
    /// The keyboard on the screen.
    pub typing: crate::typing::Typing,
    pub no_mouse: bool,
    /// L2 is down on the controller: the right stick then opens the ring menu.
    pub l2: bool,
    pub rules: crate::laptop::rules::Rules,
    pub busy_with: Vec<Box<dyn FnMut(&mut App) -> bool>>,
    /// The voice note that's being recorded.
    pub voice: Option<crate::voice::Voice>,
    /// Live views of other programs.
    pub mirrors: Vec<crate::live::Mirror>,
    /// Which views the buttons on the screen belong to.
    pub(crate) drawn: Vec<u64>,
    /// The small windows, and the one that's at work.
    pub panes: Vec<crate::panes::Pane>,
    pub pane: Option<crate::panes::Which>,
    /// What the small window that's being drawn wants.
    pub wish: crate::panes::Wish,
    /// The mini window came by itself, and you put it away while it did.
    pub mini_auto: bool,
    pub mini_no: bool,
    /// What was pressed in a small window and is still to be done, and whether it needs the big one.
    pub later: Vec<(Act, bool)>,
    /// A button in a floating window's header that was pressed.
    pub float_press: Option<u32>,
    /// An address is being typed over a web page: the keys are the app's, not the page's.
    pub address_on: bool,
    /// The floating window the controller has hold of, and whether its buttons go into it.
    pub holding: Option<(crate::panes::Which, bool)>,
    /// What came out of the last sum.
    pub last_sum: Option<f64>,
    /// Goes up when a note changes.
    pub edits: u64,
    pub down_at: (f32, f32),
    /// A sound file of yours that plays here.
    pub tune: Option<crate::player::Tune>,
    pub mine: crate::player::Songs,
    /// Where the mouse was when you used it again after a key.
    pub(crate) key_at: Option<(f32, f32)>,
    pub pull: Option<Pull>,
    pub dragging: Option<Drag>,
    pub undos: Vec<crate::change::Step>,
    pub spell: crate::spell::Spell,
    pub grown: Option<Grow>,
    /// Something couldn't be written to a note.
    pub unsaved: bool,
    pub starting: Option<Starting>,
    /// Where the little picture of what you're about to open is, on a list without tiles.
    pub thumb: Option<R>,
    /// The window has its own buttons at the top right.
    pub framed: bool,
    /// It fills the whole screen now.
    pub filled: bool,
    /// What the window should do: "full", "small", "close", "restart", "hotkey".
    pub asks: Vec<&'static str>,
    pub drafts: std::collections::HashMap<String, Vec<String>>,
    pub(crate) opened_views: u64,
    pub log: Vec<String>,
    pub intro: Option<f64>,
    /// When its first picture was there.
    pub intro_seen: Option<f64>,
    /// The last minute the day plan looked whether something begins.
    pub times: crate::times::Times,
    pub stars: crate::stars::Kept,
    /// What pictures from outside your notes are called while the viewer shows them: a name, and a line about it.
    pub captions: std::collections::HashMap<String, (String, String)>,
    pub plan_seen: i64,
    /// What's next, for as long as nothing changes.
    pub plan_next: ((u64, i64), Option<(String, bool)>),
    /// When the background has to be drawn again, because it drifts.
    pub drift_at: f64,
    /// The opening animation is fading: when it began and when it ended.
    pub intro_out: Option<(f64, f64)>,
    /// What to do with the next note that's made, instead of opening it.
    pub after_new: Option<Rc<dyn Fn(&mut App, &str)>>,
    /// Every sound as it is now, and how it's made.
    pub bench: crate::studio::bench::Bench,
    /// What the studio asked to hear and hasn't looked at yet.
    pub ear: Vec<crate::studio::bench::Made>,
    pub os: crate::win::Os,
    /// What was seen in the folders of tiles.
    pub peeks: crate::things::Peeks,
    pub things: Rc<crate::things::Things>,
    pub media: crate::media::Media,
    /// What other programs play.
    pub playing: crate::playing::Playing,
    /// The study timer, while it's in use.
    pub timer: Option<crate::focus::Run>,
    pub film: Option<crate::video::Film>,
    /// When to ask whether the film has moved on.
    pub film_at: f64,
    /// For tests: which part of the picture was the first to move.
    pub why: &'static str,
    pub pace: crate::speed::Pace,
    /// What's new may open by itself. Tests ask for it.
    pub tells_news: bool,
    /// Another page to ask than Google's. For tests.
    pub answers_from: Option<String>,
    /// A menu that no message may cover. It says so in every picture.
    pub keep_clear: Option<R>,
    /// The last check-up of your notes.
    pub check: crate::checkup::Checked,
    /// Where the last menu stood, so the next one opens there when an entry leads to it.
    pub menu_at: Option<R>,
    pub shine: Option<Shine>,
    /// For tests: how many pictures were drawn, and which part still moved in them.
    pub tally: std::collections::BTreeMap<String, u32>,
    /// What the map showed last: the middle and the zoom.
    pub map_at: Option<(f32, f32, f32)>,
    /// Something is being dragged over the window.
    pub over: bool,
    /// The window fills the screen, with its frame.
    pub large: bool,
    /// The mouse is over text you can write in.
    pub text_under: bool,
    /// Where there's text to write in, in the picture that's shown.
    pub text_at: Vec<R>,
    pub web: crate::web::Web,
    pub accounts: crate::accounts::Accounts,
    pub songs: crate::song::Songs,
    /// The song that belongs here, and since when.
    song: (Option<String>, f64),
    pub wake: std::sync::Arc<dyn Fn() + Send + Sync>,
    sounds_were: String,
    /// How far you are in the study site: known, all, best test.
    pub progress: std::collections::BTreeMap<String, (u32, u32, Option<u32>)>,
}
/// A picture that grows from a tile to the whole screen, or back.
pub struct Grow {
    /// The note, game or program it belongs to.
    pub id: String,
    pub from: R,
    pub src: Src,
    pub at: (f32, f32),
    pub start: f64,
    pub back: bool,
    /// A game or program starts: the menu makes room, and only its picture stays.
    pub all: bool,
}
/// What's on the screen while something starts.
pub struct Starting {
    pub title: String,
    pub logo: Option<Src>,
    pub says: &'static str,
}
/// A tile that's being dragged with the mouse.
#[derive(Clone)]
pub struct Drag {
    pub id: String,
    pub grab: f32,
    /// It was held long enough to be picked up.
    pub on: bool,
    pub before: Vec<String>,
    pub since: f64,
    /// It was really moved.
    pub went: bool,
}

impl App {
    pub fn new(
        g: Gfx,
        v: Vault,
        s: Store,
        audio: Audio,
        data: &Path,
        wake: impl Fn() + Send + Sync + 'static,
        os: crate::win::Os,
        testing: bool,
    ) -> App {
        let wake: std::sync::Arc<dyn Fn() + Send + Sync> = std::sync::Arc::new(wake);
        let w = wake.clone();
        let pics = Pics::new(&g, data.join("pictures"), move || w());
        let live = crate::scapes::live::Live::new(audio.speaks());
        let mut a = App {
            fonts: Default::default(),
            scape: crate::scapes::Scape { live, ..Default::default() },
            practise: crate::practise::Practise::load(data),
            boards: Default::default(),
            fresh_files: vec![],
            on_battery: !testing && !crate::win::plugged_in(),
            g,
            ui: Ui::default(),
            v,
            s,
            pics,
            audio,
            trophies: Trophies::default(),
            facts: Default::default(),
            home: Home::default(),
            views: vec![],
            unsaved: false,
            leaving: vec![],
            tune: None,
            mine: Default::default(),
            key_at: None,
            pull: None,
            toasts: Default::default(),
            stage: Stage::default(),
            now: now(),
            hour: 0,
            u: 1.0,
            dpi: 1.0,
            t: 0.0,
            testing,
            used: 0.0,
            less: false,
            in_front: true,
            typing: Default::default(),
            asking_where: true,
            data: data.into(),
            pad: None,
            l2: false,
            rules: Default::default(),
            no_mouse: true,
            busy_with: vec![],
            voice: None,
            mirrors: vec![],
            drawn: vec![],
            panes: vec![],
            pane: None,
            wish: Default::default(),
            mini_auto: false,
            mini_no: false,
            later: vec![],
            float_press: None,
            address_on: false,
            holding: None,
            last_sum: None,
            edits: 0,
            down_at: (0.0, 0.0),
            dragging: None,
            undos: vec![],
            spell: Default::default(),
            grown: None,
            starting: None,
            thumb: None,
            framed: false,
            filled: false,
            asks: vec![],
            drafts: Default::default(),
            opened_views: 0,
            log: vec![],
            intro: None,
            intro_out: None,
            after_new: None,
            bench: crate::studio::bench::Bench::new(data.join("sounds"), crate::song::samples, wake.clone()),
            ear: vec![],
            os,
            peeks: Default::default(),
            things: Default::default(),
            media: Default::default(),
            playing: Default::default(),
            timer: None,
            film: None,
            film_at: f64::MAX,
            why: "",
            pace: Default::default(),
            tells_news: !testing,
            answers_from: None,
            keep_clear: None,
            check: Default::default(),
            menu_at: None,
            shine: None,
            tally: Default::default(),
            map_at: None,
            over: false,
            large: false,
            text_under: false,
            text_at: vec![],
            web: Default::default(),
            accounts: Default::default(),
            songs: crate::song::Songs::new(testing),
            song: (None, 0.0),
            wake,
            renders: Default::default(),
            jobs: vec![],
            brought: Default::default(),
            listening: false,
            shared_told: false,
            sounds_were: "?".into(),
            progress: Default::default(),
            drift_at: f64::MAX,
            intro_seen: None,
            times: Default::default(),
            stars: Default::default(),
            again: Default::default(),
            comes_back: None,
            back_now: None,
            last_over: None,
            copied: vec![],
            copied_n: 0,
            pick_at: 0.0,
            snipping: None,
            pdfs: Default::default(),
            pdfs_begun: false,
            copies: Default::default(),
            closed: vec![],
            pad_power: None,
            captions: Default::default(),
            plan_seen: 0,
            plan_next: ((0, -1), None),
        };
        a.os.wake = Some(a.wake.clone());
        a.ui.keys = true;
        a.spell.relearn(&a.s.words.clone());
        a.effects_changed();
        a.style_changed();
        a.s.dirty = false;
        a.think();
        a.start_home();
        a.look_for_sounds();
        a.timer_back();
        a
    }

    /* ---------- Knowing ---------- */

    /// Works out again what follows from the notes.
    pub fn think(&mut self) {
        let mut recent: Vec<(&String, i64)> =
            self.v.notes.iter().filter(|(p, _)| self.v.section_of(p).is_some()).map(|(p, n)| (p, n.time)).collect();
        recent.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
        let todos = self.v.all_todos(self.now);
        let exams = self.v.exams_with(&todos, self.now);
        self.facts =
            Rc::new(Facts { todos, exams, recent: recent.into_iter().map(|r| r.0.clone()).collect(), missing: Default::default() });
    }
    /// Notes or settings changed: bring everything on the screen up to date.
    pub fn renew(&mut self) {
        self.edits += 1;
        self.panes_stale();
        self.spell.forget_names();
        self.think();
        self.count_notes();
        self.renew_home();
        for i in 0..self.views.len() {
            self.with(i, |v, a| v.changed(a));
        }
        self.check_trophies();
    }
    /// Reads the folder again after something in it changed.
    pub fn files_changed(&mut self) {
        let was = self.v.gone;
        let new = self.v.refresh();
        if self.v.gone != was {
            self.notes_gone();
        } else if new {
            self.renew();
        }
        self.look_for_sounds();
    }
    /// Says so when the folder with the notes isn't there, and when it's back.
    pub fn notes_gone(&mut self) {
        if self.v.gone {
            self.sound(Sound::Problem);
            self.toasts.with(
                "triangle-alert",
                "The folder with your notes isn't there. If you've moved it, press here to show me where it is.",
                act(|a| a.choose_vault()),
            );
        } else {
            self.pics.retry();
            self.toasts.plain("The folder with your notes is back.");
        }
        self.renew();
    }
    /// Sound files of your own, from Files/Bowerbird/Sounds. They're read out of sight, and only when something changed there.
    pub fn look_for_sounds(&mut self) {
        let l = crate::studio::own_files(&self.v.full("Files/Bowerbird/Sounds"));
        let now = l.iter().map(|x| format!("{:?} {}", x.1, x.2)).collect::<Vec<_>>().join("|");
        if now == self.sounds_were {
            return;
        }
        self.sounds_were = now;
        let had: Vec<bool> = (0..crate::studio::bench::COUNT).map(|i| self.bench.plain(i)).collect();
        self.bench.own_files(l);
        for (i, plain) in had.into_iter().enumerate() {
            if !(plain && self.bench.plain(i)) {
                self.sound_changed(i);
            }
        }
    }
    /// A sound of the menu is made another way from now on.
    pub fn sound_changed(&mut self, i: usize) {
        self.audio.feel[i] = self.bench.feel(i);
        let look = self.top_view().is_some_and(|v| v.name() == "studio");
        if self.bench.plain(i) {
            self.audio.put(i, None);
            if !look {
                return;
            }
        }
        self.bench.make(i, look);
    }
    /// Sounds that have been made meanwhile.
    fn sounds_ready(&mut self) {
        let l = self.bench.come();
        if l.is_empty() {
            return;
        }
        self.ui.moving = true;
        for m in l {
            if let crate::studio::bench::For::Menu(i) = m.what
                && !self.bench.plain(i)
            {
                self.audio.put(i, Some((m.pcm.clone(), m.gain)));
            }
            if m.look.is_some() {
                self.ear.push(m);
            }
        }
        if !self.views.iter().any(|v| v.view.as_ref().is_some_and(|v| v.name() == "studio")) {
            self.ear.clear();
        }
    }
    /// The song of the note you're at plays softly. It waits a moment, so passing by doesn't start it.
    fn tend_song(&mut self) {
        self.sounds_ready();
        let on = self.s.songs
            && self.s.sound
            && self.in_front
            && self.intro.is_none()
            && !self.web.covers()
            && self.web.playing().is_none()
            && self.film.is_none()
            && !self.plays_elsewhere();
        let song = if on { self.here().and_then(|p| self.v.note(&p)?.prop("song").and_then(|l| self.v.linked(l, &p))) } else { None };
        if song != self.song.0 {
            self.song = (song, self.t);
        }
        let level = (self.s.volume as f32 / 100.0).powi(2) * 0.4;
        let ready = self.t - self.song.1 >= 0.7;
        if self.song.0.is_some() && !ready {
            self.ui.wake_at(self.song.1 + 0.7);
        }
        let want = self.song.0.as_ref().filter(|_| ready).map(|s| (self.v.full(s), level));
        self.songs.want(want);
    }
    /// The picture file of a note or of the menu, ready to be drawn.
    pub fn file_src(&self, path: &str) -> Src {
        Src::File(self.v.full(path), self.v.files.get(path).map_or(0, |f| f.time))
    }
    /// The picture at a path, wherever it is: among your notes, or anywhere else on the computer.
    pub fn any_src(&self, path: &str) -> Src {
        if std::path::Path::new(path).is_absolute() { self.pics.file(path) } else { self.file_src(path) }
    }

    /* ---------- Views ---------- */

    pub fn open(&mut self, v: impl View + 'static) {
        self.open_box(Box::new(v), false)
    }
    pub fn open_box(&mut self, v: Box<dyn View>, quiet: bool) {
        let now = self.ui.want.take().unwrap_or(self.ui.focus);
        let back = self.views.iter().rev().take_while(|l| l.closing).last().map_or(now, |l| l.back);
        self.opened_views += 1;
        if !quiet {
            let s = match v.sort() {
                Sort::Page => Sound::Page,
                Sort::Menu => Sound::Options,
                _ => Sound::Popup,
            };
            if s != Sound::Popup || !self.audio.busy(self.t) {
                self.sound(s);
            }
        }
        self.views.push(Layer { n: self.opened_views, view: Some(v), back, opened: self.t, closing: false, quiet });
        self.ui.focus = 0;
    }
    /// Closes the uppermost view. quiet: something else makes a sound.
    pub fn close(&mut self, quiet: bool) {
        if let Some(l) = self.views.iter_mut().rev().find(|l| !l.closing) {
            l.closing = true;
            l.quiet = quiet;
        }
    }
    /// Keeps in mind what was closed, to open it again.
    fn remember_closed(&mut self, v: &dyn View) {
        if self.pane.is_some() {
            return;
        }
        let named = |tool: &'static str| -> Option<(String, Act)> { Some((tool.to_string(), act(move |a| a.open_tool(tool)))) };
        let again = v.reopens(self).or_else(|| match (v.name(), v.about()) {
            ("note" | "editor", Some(p)) => Some((crate::vault::stem(&p).to_string(), act(move |a| a.open_note(&p, None)))),
            ("board", Some(p)) => Some((crate::vault::stem(&p).to_string(), act(move |a| a.open_board(&p)))),
            ("settings", _) => Some(("Settings".into(), act(|a| a.open_settings()))),
            ("todos", _) => Some(("To-dos".into(), act(|a| a.open_todos()))),
            ("studio", _) => named("sounds"),
            (n, _) => crate::tools::key_named(n).and_then(named),
        });
        if let Some((name, act)) = again {
            self.closed.retain(|c| c.0 != name);
            self.closed.push((name, act));
            if self.closed.len() > 20 {
                self.closed.remove(0);
            }
        }
    }
    /// Opens what you closed last.
    pub fn reopen(&mut self) {
        match self.closed.pop() {
            Some((_, act)) => {
                self.s.add("reopened");
                self.sound(Sound::Open);
                self.run(act, 0);
            }
            None => {
                self.sound(Sound::End);
                self.toasts.with("history", "You haven't closed anything yet.", Act::None);
            }
        }
    }
    /// When the page called `name` is closed, `open` brings back what was there before.
    pub fn comes_back(&mut self, name: &'static str, open: fn(&mut App)) {
        self.comes_back = Some((name, open, self.home.tab.clone()));
    }
    pub fn close_all(&mut self) {
        for l in &mut self.views {
            l.closing = true;
            l.quiet = true;
        }
    }
    /// Takes away what was closed.
    pub fn settle(&mut self) {
        while let Some(i) = self.views.iter().position(|l| l.closing && l.view.is_some()) {
            let l = self.views.remove(i);
            let mut v = l.view.unwrap();
            self.remember_closed(v.as_ref());
            if self.comes_back.as_ref().is_some_and(|c| c.0 == v.name()) {
                self.back_now = self.comes_back.take().map(|c| (c.1, c.2));
            }
            v.leave(self);
            if !l.quiet {
                self.sound(v.closing());
            }
            if i == self.views.len() {
                self.ui.focus = 0;
                self.ui.want = Some(l.back);
            } else {
                self.views[i].back = l.back;
            }
            let shown = if self.ui.calm { 1.0 } else { glide(((self.t - l.opened) as f32 / secs_in(v.sort())).within(0.0, 1.0)) };
            self.leaving.push(Leaving { view: v, at: self.t, shown });
        }
    }
    /// Lets a view do something with the app. It's taken out of the list meanwhile.
    pub fn with<T>(&mut self, i: usize, f: impl FnOnce(&mut dyn View, &mut App) -> T) -> Option<T> {
        let n = self.views.get(i)?.n;
        let mut v = self.views[i].view.take()?;
        let was = self.edits;
        let out = f(&mut *v, self);
        // What it changed in the notes itself reached all the others, but not this one.
        if self.edits != was {
            v.changed(self);
        }
        if let Some(l) = self.views.iter_mut().find(|l| l.n == n) {
            l.view = Some(v);
        }
        Some(out)
    }
    /// Works with the uppermost view of one kind, if there is one.
    pub fn with_view<V: 'static, T>(&mut self, f: impl FnOnce(&mut V, &mut App) -> T) -> Option<T> {
        let i = self.views.iter_mut().rposition(|l| !l.closing && l.view.as_mut().is_some_and(|v| kind_of::<V>(&mut **v).is_some()))?;
        self.with(i, |v, a| kind_of::<V>(v).map(|v| f(v, a)))?
    }
    pub fn top_view(&self) -> Option<&dyn View> {
        self.views.iter().rev().find(|l| !l.closing).and_then(|l| l.view.as_deref())
    }
    pub fn top_at(&self) -> Option<usize> {
        self.views.iter().rposition(|l| !l.closing)
    }
    pub fn typing(&self) -> bool {
        self.top_view().is_some_and(|v| v.typing())
    }

    /* ---------- What you do ---------- */

    /// How loud the menu may be now: softer at night if you want that, and while something plays.
    fn loudness(&self) -> f32 {
        let night = self.s.night.is((self.now.rem_euclid(DAY) / 60) as i32);
        let music = self.s.under_music && (self.playing.now.as_ref().is_some_and(|h| h.on) || self.scape_plays());
        if night && self.s.night.silent { 0.0 } else { (if night { 0.35 } else { 1.0 }) * (if music { 0.55 } else { 1.0 }) }
    }
    /// For a timer you set yourself. Quiet hours make it softer, but never silent.
    pub fn ring_out(&mut self, s: Sound) {
        self.audio.softer = self.loudness().max(0.35);
        self.audio.ask(s);
    }
    pub fn sound(&mut self, s: Sound) {
        self.audio.softer = self.loudness();
        if self.audio.softer == 0.0 {
            return;
        }
        if s == Sound::Open && self.pad.is_some() && self.s.rumble {
            self.asks.push("tap");
        }
        self.audio.ask(s);
    }
    pub fn run(&mut self, act: Act, layer: u32) {
        match act {
            Act::None => {}
            Act::Run(f) => {
                if self.pane.is_some() {
                    self.later.push((Act::Run(f), false));
                } else {
                    f(self)
                }
            }
            Act::Tell(n) => {
                let i = (layer as usize).wrapping_sub(1);
                if self.views.get(i).is_some_and(|l| self.drawn.get(i) == Some(&l.n)) {
                    self.with(i, |v, a| v.press(a, n));
                }
            }
        }
        self.settle();
    }
    /// Presses what's focused.
    pub fn press_focus(&mut self) {
        if let Some(s) = self.ui.spot(self.ui.focus).cloned()
            && s.layer == self.ui.top
        {
            self.press_spot(s);
        }
    }
    fn press_spot(&mut self, s: Spot) {
        if s.act.some() {
            self.sound(Sound::Select);
            self.run(s.act, s.layer);
        }
    }

    pub fn event(&mut self, e: Event) {
        let still = matches!(e, Event::Files | Event::Up | Event::Leave) || matches!(e, Event::Move(x, y) if (x, y) == self.ui.mouse());
        if !still {
            self.used = self.t;
        }
        if self.pane.is_none() && self.intro.is_some() && matches!(e, Event::Key(_) | Event::Down(..)) {
            self.skip_intro();
            self.audio.flush(self.t);
            return;
        }
        if self.pane.is_none()
            && self.making_room()
            && matches!(e, Event::Key(_) | Event::Text(_) | Event::Down(..) | Event::Menu(..) | Event::Wheel(..))
        {
            let on = match e {
                Event::Down(x, y) => self.ui.under(x, y).map_or(0, |s| s.id),
                _ => 0,
            };
            if !WINDOW_BUTTONS.iter().any(|n| id(*n) == on) {
                let soon = self.grown.as_ref().is_some_and(|g| self.t - g.start < 0.7);
                if !soon && !matches!(e, Event::Key(p) if p.again) {
                    self.menu_back();
                }
                return;
            }
        }
        match e {
            Event::Key(p) => {
                self.key_at = None;
                self.pull = None;
                self.audio.held = p.again;
                self.audio.way = match p.key {
                    Key::Left | Key::Char('q') => (-1.0, 0.0),
                    Key::Right | Key::Char('e') => (1.0, 0.0),
                    Key::Up => (0.0, 1.0),
                    Key::Down => (0.0, -1.0),
                    _ => (0.0, 0.0),
                };
                self.ui.keys = true;
                self.no_mouse = true;
                if !p.pad {
                    self.pad = None;
                }
                self.key(p);
            }
            Event::Up => {
                self.audio.held = false;
                self.l2 = false;
                self.ring_release();
            }
            Event::Mods(ctrl, shift) => {
                self.ui.mods = (ctrl, shift);
                return;
            }
            Event::Middle(down, x, y) => {
                if down && self.top_view().is_none_or(|v| v.name() != "board") || !down && !self.ui.middle {
                    return;
                }
                self.ui.middle = true;
                self.event(if down { Event::Down(x, y) } else { Event::Release(x, y) });
                self.ui.middle = down;
                return;
            }
            Event::Text(t) => {
                if let Some(i) = self.top_at()
                    && self.typing()
                {
                    self.with(i, |v, a| v.text(a, &t));
                }
            }
            Event::Turn(x, y) => {
                if let Some(i) = self.top_at() {
                    self.with(i, |v, a| v.turned(a, x, y));
                }
            }
            Event::Move(x, y) => {
                if (x, y) == self.ui.mouse() && self.ui.mouse_in {
                    return;
                }
                self.ui.mouse_to((x, y));
                self.ui.mouse_in = true;
                self.no_mouse = false;
                self.audio.way = (0.0, 0.0);
                // Once it really moves, and not from a nudge of the table, it counts instead of the keys.
                if self.ui.keys {
                    let from = *self.key_at.get_or_insert((x, y));
                    if (x - from.0).abs().max((y - from.1).abs()) > 12.0 * self.dpi {
                        self.ui.keys = false;
                        self.ui.moving = true;
                    }
                }
                if !self.pull_to(x, y)
                    && self.top_at().and_then(|i| self.with(i, |v, a| v.mouse(a, Mouse::Move(x, y + a.typing.lift)))) != Some(true)
                {
                    self.drag_tile(x);
                }
            }
            Event::Down(x, y) if self.typing_click(x, y) => self.ui.mouse_to((x, y)),
            Event::Down(x, y) => {
                self.ui.keys = false;
                self.ui.mouse_to((x, y));
                self.ui.mouse_in = true;
                self.no_mouse = false;
                self.pad = None;
                self.down_at = (x, y);
                let rolling = self.pull.take().is_some_and(|p| p.on && p.speed.abs() > 60.0 * self.dpi);
                // Then the press only stops it.
                let on = self.ui.under(x, y).cloned();
                if let Some(s) = &on
                    && WINDOW_BUTTONS.iter().any(|n| id(*n) == s.id)
                {
                    self.ui.held = s.id;
                    return;
                }
                if let Some(s) = &on {
                    self.ui.held = if rolling { 0 } else { s.id };
                    if !s.mouse_only {
                        self.ui.set(s.id);
                    }
                }
                if let Some(i) = self.top_at() {
                    let used = self.with(i, |v, a| v.mouse(a, Mouse::Down(x, y + a.typing.lift))) == Some(true);
                    if !used
                        && !rolling
                        && on.is_none()
                        && !self.ui.covered(x, y)
                        && self.views.get(i).and_then(|l| l.view.as_ref()).is_some_and(|v| v.sort() != Sort::Page)
                    {
                        self.back();
                    } else if !used {
                        let of = self.views.get(i).map_or(0, |l| l.n);
                        if let Some(ways) = self.with(i, |v, a| v.pulls(a)) {
                            self.may_pull(x, y, ways, of);
                        }
                    }
                } else {
                    let ways = self.pulls_home();
                    self.may_pull(x, y, ways, 0);
                    if let Some(s) = on {
                        self.hold_tile(s.id, x);
                    }
                }
            }
            Event::Release(x, y) => {
                self.ui.mouse_to((x, y));
                let held = std::mem::take(&mut self.ui.held);
                if WINDOW_BUTTONS.iter().any(|n| id(*n) == held) {
                    if let Some(s) = self.ui.under(x, y).cloned().filter(|s| s.id == held) {
                        self.run(s.act, s.layer);
                    }
                    return;
                }
                if let Some(p) = &mut self.pull {
                    if p.on {
                        p.held = false;
                        self.dragging = None;
                        self.audio.flush(self.t);
                        return;
                    }
                    self.pull = None;
                }
                if let Some(i) = self.top_at()
                    && self.with(i, |v, a| v.mouse(a, Mouse::Up(x, y + a.typing.lift))) == Some(true)
                {
                    self.settle();
                    self.audio.flush(self.t);
                    return;
                }
                if self.drop_tile(true) {
                    self.audio.flush(self.t);
                    return;
                }
                if let Some(s) = self.ui.under(x, y).cloned()
                    && s.id == held
                {
                    self.press_spot(s);
                }
            }
            Event::Menu(x, y) => {
                self.ui.mouse_to((x, y));
                self.ui.keys = false;
                if let Some(s) = self.ui.under(x, y).cloned() {
                    if !s.mouse_only {
                        self.ui.set(s.id);
                    }
                    if s.alt.some() {
                        self.run(s.alt, s.layer);
                    }
                }
            }
            Event::Wheel(dx, dy) if self.typing_roll(dx, dy) => {}
            Event::Wheel(dx, dy) => match {
                self.pull = None;
                self.audio.way = (0.0, 0.0);
                self.top_at()
            } {
                Some(i) => {
                    self.with(i, |v, a| v.wheel(a, dx, dy));
                }
                None => self.wheel_home(dx, dy),
            },
            Event::Leave => {
                self.ui.mouse_in = false;
            }
            Event::Drop(paths, x, y) => {
                self.ui.mouse_to((x, y));
                if self.top_at().and_then(|i| self.with(i, |v, a| v.dropped(a, &paths))) != Some(true) {
                    self.dropped(paths, x, y);
                }
            }
            Event::Files => self.files_changed(),
        }
        self.settle();
        self.audio.flush(self.t);
    }

    /// The button went down here: if the mouse moves, the page goes along.
    fn may_pull(&mut self, x: f32, y: f32, ways: (bool, bool), of: u64) {
        if ways.0 || ways.1 {
            self.pull = Some(Pull { from: (x, y), ways, of, on: false, side: false, held: true, moved: 0.0, speed: 0.0 });
        }
    }
    fn pull_to(&mut self, x: f32, y: f32) -> bool {
        let far = 7.0 * self.dpi;
        if self.dragging.as_ref().is_some_and(|d| d.on) {
            self.pull = None;
        }
        let Some(p) = &mut self.pull else { return false };
        if !p.held {
            return false;
        }
        let (dx, dy) = (p.from.0 - x, p.from.1 - y);
        if !p.on {
            p.side = match p.ways {
                (true, true) => dx.abs() > dy.abs(),
                (side, _) => side,
            };
            if (if p.side { dx } else { dy }).abs() < far {
                return false;
            }
            p.on = true;
            p.from = (x, y);
            self.ui.held = 0;
            self.dragging = None;
            self.ui.moving = true;
            return true;
        }
        let d = if p.side { dx } else { dy };
        let side = p.side;
        p.from = (x, y);
        p.moved += d;
        self.pull_by(d, side);
        true
    }
    /// Whether Home goes along with the mouse right now: sideways, and up or down.
    pub fn pulled_now(&self) -> (bool, bool) {
        match &self.pull {
            Some(p) if p.on && self.views.is_empty() => (p.side, !p.side),
            _ => (false, false),
        }
    }
    /// Moves what's being pulled. False if it's at its end.
    fn pull_by(&mut self, d: f32, side: bool) -> bool {
        let s = d.signum();
        let way = if side { (s, 0.0) } else { (0.0, s) };
        if d == 0.0 {
            return true;
        }
        crate::ui::pulling(d, || match self.top_at() {
            Some(i) => {
                self.with(i, |v, a| v.wheel(a, way.0, way.1));
            }
            None => self.pull_home(d, side),
        })
    }
    /// How fast it's pulled, and how it rolls on after you let go: a little slower all the time.
    fn tend_pull(&mut self) {
        let of = self.top_at().map_or(0, |i| self.views[i].n);
        let (dt, dpi) = (self.ui.dt.within(0.001, 0.05), self.dpi);
        let Some(p) = &mut self.pull else { return };
        if p.of != of {
            self.pull = None;
            return;
        }
        if !p.on {
            return;
        }
        self.ui.moving = true;
        if p.held {
            let now = p.moved / dt;
            p.moved = 0.0;
            p.speed += (now - p.speed) * (1.0 - (-dt / 0.045).exp());
            return;
        }
        const ROLL: f32 = 0.34;
        let left = (-dt / ROLL).exp();
        let (d, side) = (p.speed * ROLL * (1.0 - left), p.side);
        p.speed *= left;
        if p.speed.abs() < 16.0 * dpi || self.ui.calm || !self.pull_by(d, side) {
            self.pull = None;
        }
    }

    fn key(&mut self, p: Press) {
        if p.pad && self.pane.is_none() && self.float_pad(p) {
            return;
        }
        if p.pad && self.typing_key(p) {
            return;
        }
        if let Some(i) = self.top_at()
            && self.with(i, |v, a| v.key(a, p)) == Some(true)
        {
            return;
        }
        let typing = self.typing();
        let at_home = self.views.is_empty();
        if at_home && self.key_home(p) {
            return;
        }
        match p.key {
            Key::Left if p.plain() => self.step(-1, 0),
            Key::Right if p.plain() => self.step(1, 0),
            Key::Up if p.plain() => self.step(0, -1),
            Key::Down if p.plain() => self.step(0, 1),
            Key::Enter if !p.again => self.press_focus(),
            Key::Esc => self.back(),
            Key::Tab => self.step(0, if p.shift { -1 } else { 1 }),
            Key::F(11) => self.full_screen(),
            Key::F(8) if !p.again => self.voice_command(),
            Key::F(9) if !p.again => self.voice(),
            Key::Char('?') | Key::F(1) if !typing => self.open_keys(),
            Key::Char('j') if p.ctrl => self.open_switcher(),
            Key::Char('g') if p.ctrl => self.open_gemini(),
            Key::Char('d') if p.ctrl && !p.shift => self.open_today(),
            Key::Char('p') if p.ctrl && p.shift => self.drop_floats(),
            Key::Char('p') if p.ctrl => self.pop_out(),
            Key::Char('s') if p.ctrl && p.shift => self.snip(),
            Key::Char('l') if p.ctrl && p.shift => self.open_layouts(),
            Key::Char('h') if p.ctrl && p.shift => self.home_and_back(),
            Key::Char('t') if p.ctrl && p.shift => self.reopen(),
            Key::Char(' ') | Key::Space if p.ctrl => self.open_centre(),
            Key::Char('z') if p.ctrl && !typing => self.undo(),
            Key::Char('q') if p.ctrl && !p.again => self.open_ring(false),
            Key::Char(c) if p.plain() && !typing && !p.again => match c {
                '/' => self.open_search(),
                'n' => self.quick_note(),
                't' => self.add_todo(None),
                'c' => self.open_centre(),
                'm' => self.switch_sound(),
                'p' => self.pause_music(),
                'v' => self.open_playing(),
                'f' => self.open_focus(None),
                'g' => self.open_sky(None),
                'a' => self.open_windows(),
                'j' => self.open_session(None),
                'y' => self.open_copied(),
                'u' => self.open_mixer(),
                'i' => self.open_ambient(false),
                'k' => self.open_calendar(None),
                'r' => self.switch_scape(),
                's' => self.open_scenes(),
                'l' => self.open_practise(None),
                'b' => self.open_boards(),
                'w' => self.switch_mini(),
                'd' => self.open_plan(None),
                'h' => self.open_times(None),
                'x' => self.tick_focus(),
                'o' => {
                    if let Some(s) = self.ui.spot(self.ui.focus).cloned()
                        && s.alt.some()
                        && s.layer == self.ui.top
                    {
                        self.run(s.alt, s.layer);
                    } else {
                        self.sound(Sound::End);
                    }
                }
                '1'..='9' => self.number_tile((c as u8 - b'1') as usize),
                'q' => self.next_tab(-1),
                'e' => self.next_tab(1),
                _ => {}
            },
            Key::Space if !typing && !p.again => self.tick_focus(),
            _ => {}
        }
    }
    /// Moves the focus, with the sound that belongs to it.
    pub fn step(&mut self, dx: i32, dy: i32) {
        match self.ui.step(dx, dy) {
            Some(id) => {
                self.ui.set(id);
                self.sound(Sound::Move);
            }
            None => self.sound(Sound::End),
        }
    }
    /// One step back: first inside a view, then out of it.
    pub fn back(&mut self) {
        match self.top_at() {
            Some(i) => {
                if self.with(i, |v, a| v.back(a)) != Some(true) {
                    self.close(false);
                }
            }
            None => self.back_home(),
        }
    }
    pub fn next_tab(&mut self, d: i32) {
        if self.views.iter().all(|l| l.closing || l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page)) {
            self.close_all();
            self.settle();
            self.turn_tab(d);
        }
    }

    /* ---------- One picture ---------- */

    /// Draws everything as it is at this moment. Returns when it wants to be drawn again: 0 right away, more after that many seconds, or
    /// never.
    pub fn frame(&mut self, t: f64) -> f64 {
        self.t = t;
        self.now = now();
        let hour = self.now.div_euclid(3600);
        if self.hour != 0 && hour != self.hour {
            self.hour = hour;
            self.renew();
        }
        self.hour = hour; // "Tomorrow" becomes "Today"
        self.peeked();
        self.media_come();
        self.tend_tune();
        self.playing_come();
        self.tend_timer();
        self.tend_jobs();
        self.tend_alarms();
        self.tend_guide();
        self.tend_news();
        // Only if you went back, and not on to something else.
        if let Some((open, tab)) = self.back_now.take()
            && self.views.is_empty()
            && self.home.tab == tab
        {
            open(self);
        }
        self.tend_plan();
        self.tend_mini();
        self.tend_scape();
        self.settle();
        self.tend_film();
        self.u = (self.g.w / 1600.0).min(self.g.h / 900.0).max(0.62 * self.dpi);
        self.g.normal = self.m(15.0, 20.0);
        self.pics.set_full(self.g.w, self.g.h);
        self.pics.collect(&self.g);
        self.ui.top = self.views.len() as u32;
        self.ui.begin(t);
        // A picture every minute, and when something rings.
        let minute = t + 60.0 - self.now.rem_euclid(60) as f64;
        self.ui.wake_at(minute);
        if let Some(left) = self.s.alarms.iter().map(|a| a.at - self.now).min() {
            let at = t + (left as f64).max(0.05);
            self.ui.wake_at(at);
        }
        self.tend_style();
        self.tend_pull();
        self.tend_typing();
        self.lift_tile();
        self.text_under = false;
        self.text_at.clear();
        self.why = "";
        for mut work in std::mem::take(&mut self.busy_with) {
            if work(self) {
                self.busy_with.push(work);
            }
            self.ui.moving = true;
        }
        // One of them may have opened or closed something.
        self.ui.top = self.views.len() as u32;
        self.moves("work");
        self.shine = None;
        self.toasts.tidy(t);
        let scene = self.set_stage();
        self.moves("the background");
        self.thumb = None;
        self.g.begin(&scene);
        let covered = self.views.iter().any(|l| l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page));
        let sheet = self.views.iter().any(|l| l.view.as_ref().is_some_and(|v| v.sort() == Sort::Sheet && v.name() != "looks"));
        let gone = self.making_room();
        self.ui.hold = gone;
        let out = self.ui.ease(id("menu out"), gone as u8 as f32, 0.26);
        let show = self.ui.ease(id("home shown"), if covered { 0.0 } else { 1.0 }, 0.3);
        if show > 0.003 || !covered {
            // also when it's still invisible, so the tile you came from can be selected
            self.g.save();
            self.g.fade(show * show * (1.0 - out));
            self.ui.layer = 0;
            self.ui.off = covered || gone;
            self.draw_home(sheet);
            self.ui.off = false;
            self.g.restore();
        }
        self.moves("the menu");
        self.draw_grown();
        self.moves("the growing picture");
        self.drawn = self.views.iter().map(|l| l.n).collect();
        let mut i = 0;
        while i < self.leaving.len() {
            let sort = self.leaving[i].view.sort();
            let k = self.ui.since(self.leaving[i].at, 0.0, if sort == Sort::Page { 0.2 } else { 0.16 });
            if k >= 1.0 {
                self.leaving.remove(i);
                continue;
            }
            let mut l = self.leaving.remove(i);
            self.ui.off = true;
            self.g.save();
            let k = l.shown * (1.0 - smooth(k));
            if sort == Sort::Box {
                let (w, h) = (self.g.w, self.g.h);
                self.g.fill(r(0.0, 0.0, w, h), night(0.62 * k));
            }
            self.g.fade(k);
            self.come_in(sort, l.view.name(), k);
            l.view.draw(self);
            self.g.restore();
            self.ui.off = false;
            self.leaving.insert(i, l);
            i += 1;
        }
        self.moves("a page that goes");
        let pages = self.views.iter().take_while(|l| l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page)).count();
        if pages == 0 {
            self.draw_small(0);
        }
        for i in 0..self.views.len() {
            if i > 0 && i == pages {
                self.draw_small(pages);
            }
            self.ui.layer = i as u32 + 1;
            self.ui.row = 0;
            let opened = self.views[i].opened;
            let above = self.views[i + 1..].iter().any(|l| l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page));
            if above {
                continue;
            }
            self.with(i, |v, a| {
                let (w, h) = (a.g.w, a.g.h);
                let k = glide(a.ui.since(opened, 0.0, secs_in(v.sort())));
                let web = v.name() == "web";
                let there = if web { 1.0 } else { 1.0 - out };
                if v.sort() == Sort::Box && !web {
                    a.g.fill(r(0.0, 0.0, w, h), night(0.62 * k * there));
                }
                a.g.save();
                a.g.fade(k * there);
                a.ui.off = gone && !web;
                if a.typing.lift > 0.0 && a.top_at() == Some(i) {
                    a.g.shift(0.0, -a.typing.lift);
                }
                a.come_in(v.sort(), v.name(), k);
                a.moves("a page that comes");
                v.draw(a);
                a.moves(v.name());
                a.ui.off = false;
                a.g.restore();
            });
        }
        if pages > 0 && pages == self.views.len() {
            self.draw_small(pages);
        }
        self.draw_typing();
        self.moves("the keyboard");
        self.draw_starting(out);
        self.tend_web();
        self.tend_accounts();
        self.tend_song();
        self.moves("the start of something");
        self.draw_over();
        self.draw_voice();
        self.draw_toasts();
        self.moves("messages");
        self.draw_window_buttons();
        self.draw_intro();
        self.idle();
        self.moves("the rest");
        let apart = self.g.apart();
        if !apart {
            self.draw_shine();
        }
        let mut done = self.g.end();
        if apart && done.is_ok() && self.shine.is_some() {
            self.g.over();
            self.draw_shine();
            done = self.g.end();
        }
        if let Err(e) = done {
            self.log.push(format!("drawing: {e}"));
        }
        self.ui.end();
        self.tend_stage(t);
        if self.film.is_some() {
            self.drift_at = f64::MAX;
        }
        if self.testing {
            let by = self
                .ui
                .by
                .take()
                .filter(|_| self.ui.moving)
                .map_or(String::new(), |l| format!(" ({}:{}:{})", l.file().trim_start_matches("src\\"), l.line(), l.column()));
            *self.tally.entry(format!("{}{by}", if self.why.is_empty() { "something else" } else { self.why })).or_default() += 1;
        }
        if self.ui.moving { 0.0 } else { (self.ui.wake - t).max(0.0) }
    }
    /// Which background is wanted, for tests.
    pub fn stage_said(&self) -> String {
        self.stage.want.as_ref().map_or(String::new(), |s| format!("{s:?}"))
    }
    /// The pictures in the background, and what they look like right now.
    fn set_stage(&mut self) -> Scene {
        let top = self.views.iter().rposition(|l| l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page));
        let own = top.and_then(|i| self.views[i].view.as_ref().unwrap().scene(self));
        let look = match top {
            Some(i) => self.views[i].view.as_ref().unwrap().look(self),
            None => self.look_home(),
        };
        // a page that lies on top of what grew has a background of its own
        let over = top.is_some_and(|i| self.views[i].view.as_ref().unwrap().name() != "web");
        let show_ = self.views.iter().any(|l| l.view.as_ref().is_some_and(|v| matches!(v.name(), "showcase" | "web" | "picture")));
        let gone = self.grown.as_ref().filter(|g| g.all && !g.back && !over).map(|g| g.src.clone());
        let look = if gone.is_some() { Look { shade: 0.0, near: 0.03, ..HOME_LOOK } } else { look };
        let own = if self.s.style.everywhere && !self.s.style.back.is_empty() && !show_ { None } else { own };
        let back = if top.is_none() || own.is_none() { self.s.style.back_src() } else { None };
        let want = gone.or(own).or(back).or_else(|| self.scene_home());
        let t = self.t;
        let st = &mut self.stage;
        if st.want != want {
            st.want = want;
            st.since = t;
        }
        let show = self.views.iter().any(|l| l.view.as_ref().is_some_and(|v| v.name() == "showcase"));
        let fade_secs = if show {
            2.0
        } else if self.less {
            0.3
        } else {
            0.65
        };
        (st.way, st.fade) = (if show { 26.0 } else { 64.0 }, fade_secs);
        let k = |st: &Stage| ((t - st.start) as f32 / if st.hurry { fade_secs * 0.35 } else { fade_secs }).within(0.0, 1.0);
        let grows = self.grown.as_ref().is_some_and(|g| !(g.all && g.back) && Some(&g.src) == st.want.as_ref());
        let wait = if st.key.is_none() || self.home.instant || show || grows { 0.0 } else { 0.13 };
        if self.stage.want != self.stage.key
            && let Some(src) = self.stage.want.clone()
        {
            if t - self.stage.since >= wait {
                let mut pic = self.pics.get(&src, Size::Full);
                if pic.is_none() && self.pics.failed(&src, Size::Full) {
                    let other = self.painted_home();
                    pic = self.pics.get(&other, Size::Full);
                }
                if let Some(p) = pic {
                    if k(&self.stage) >= 1.0 || self.stage.b.is_none() {
                        let st = &mut self.stage;
                        st.a = st.b.take();
                        st.b = Some(p);
                        st.key = Some(src);
                        st.start = t;
                        st.hurry = grows;
                        st.born = [st.born[1], t];
                        st.seat = [st.seat[1], st.clock(t)];
                        st.side = [st.side[1], if grows || show { 0.0 } else { self.home.side }];
                        st.turn = [st.turn[1], -st.turn[1].signum()];
                        if st.turn[1] == 0.0 {
                            st.turn[1] = -1.0;
                        }
                        self.near_home();
                    } else {
                        let st = &mut self.stage;
                        if !st.hurry {
                            let done = k(st);
                            st.hurry = true;
                            st.start = t - (done * fade_secs * 0.35) as f64;
                        }
                        self.ui.moving = true;
                    }
                }
            } else {
                let at = self.stage.since + wait as f64;
                self.ui.wake_at(at);
            }
        }
        let f = k(&self.stage);
        if f >= 1.0 {
            self.stage.a = None;
        }
        let secs = 0.42;
        let ui = &mut self.ui;
        let now = Look {
            blur: ui.ease(id("s blur"), look.blur, 0.35),
            dim: ui.ease(id("s dim"), look.dim, secs),
            shade: ui.ease(id("s shade"), look.shade, secs),
            banner: ui.ease(id("s banner"), look.banner, 0.5),
            scroll: look.scroll,
            near: ui.ease(id("s near"), look.near, 0.5),
        };
        self.stage.look = now;
        let sky = self.tend_sky(&now);
        self.stage.sky = sky;
        let rests = self.rests(t);
        self.stage.tick(t, rests, !self.in_front);
        let sky = sky.moves().then(|| self.sky_step(&sky));
        // It drifts very slowly, and starts a little closer when it's new.
        let still = self.less || self.ui.calm || now.blur > 0.99 || now.banner > 0.5 && now.scroll > 0.9;
        self.drift_at = match sky {
            Some(s) if self.in_front => t + s,
            _ if still => f64::MAX,
            _ => t + self.drift_step(),
        };
        self.scene_at(t)
    }
    /// Until when one background fades into the next, and until when the new one comes in.
    fn stage_ends(&self) -> [f64; 2] {
        let s = &self.stage;
        [
            if s.a.is_some() { s.start + (s.fade * if s.hurry { 0.35 } else { 1.0 }) as f64 } else { 0.0 },
            if self.less || s.b.is_none() { 0.0 } else { s.born[1] + 1.5 },
        ]
    }
    /// Whether light runs around what you're on.
    fn shines(&self, t: f64) -> bool {
        self.shine.is_some_and(|s| t - s.start < Shine::LASTS)
    }
    /// Whether something moves that isn't part of the interface: a new background on its way in, or light on a tile.
    pub fn stage_moves(&self, t: f64) -> bool {
        self.shines(t) || self.stage_ends().iter().any(|e| t < *e)
    }
    /// While only the background moves, it's put under the finished interface again and again. Drawing all of it is only needed while the
    /// old one still shows through the glass, and once at the end.
    fn tend_stage(&mut self, t: f64) {
        let [fades, comes] = self.stage_ends();
        if t < fades && self.g.leans.get() {
            self.ui.moving = true;
            self.moves("the background fades");
            return;
        }
        let next = if t < fades { fades } else { comes };
        if t < next {
            self.ui.wake_at(next + 0.001);
        }
        if t < next || self.shines(t) {
            let step = self.drift_step();
            self.drift_at = if step > 0.0 { t + step } else { 0.0 }; // as soon as the screen is ready
        }
    }
    /// How long a new background needs to move by half a point at its edges: nobody sees less than that.
    fn comes_in(&self, t: f64) -> f64 {
        let at = |t: f64| {
            let enter = 0.06 * (1.0 - glide((t - self.stage.born[1]) as f32 / 1.5));
            let slide = 0.022 * (1.0 - glide((t - self.stage.start) as f32 / 1.1));
            (enter * 0.5 + slide) * self.g.w
        };
        let fast = (at(t) - at(t + 0.01)).abs() / 0.01;
        (0.5 / fast.max(0.1)) as f64
    }
    fn moves(&mut self, part: &'static str) {
        if self.ui.moving && self.why.is_empty() {
            self.why = part;
        }
    }
    /// How long one picture of the drifting background stays.
    /// Nobody has touched anything for a while, and no slow show runs that's meant to be watched.
    fn rests(&self, t: f64) -> bool {
        (t - self.used > REST || !self.in_front) && self.stage.way > 30.0 && self.top_view().is_none_or(|v| v.name() != "ambient")
    }
    fn drift_step(&self) -> f64 {
        let [fades, comes] = self.stage_ends();
        let shines = self.shines(self.t);
        if self.t < fades {
            0.0
        } else if self.t < comes || shines {
            // The light around the tile is so soft that every second picture of a fast screen looks the same.
            let light = if shines { 1.5 * self.ui.every } else { 0.1 };
            let step = if self.t < comes { light.min(self.comes_in(self.t)) } else { light };
            // The screen only takes whole ones of its own.
            if step < 1.5 * self.ui.every || self.ui.every > 0.0105 { 0.0 } else { step }
        } else if self.stage.speed == 0.0 && !(self.in_front && self.stage.sky.moves()) && self.rests(self.t) {
            f64::MAX
        } else if !self.in_front {
            0.5
        } else if self.stage.sky.moves() {
            self.sky_step(&self.stage.sky)
        } else if self.stage.way < 30.0 {
            1.0 / 30.0
        } else {
            // At its edges it moves by about a third of a point each time, which nobody sees.
            let fast = self.g.w * 0.05 / self.stage.way;
            (0.34 / fast.max(0.1)).within(0.1, 0.25) as f64
        }
    }
    /// The colour of the picture behind everything.
    pub fn picture_tint(&self) -> Option<[f32; 3]> {
        self.g.leans.set(true);
        self.stage.b.as_ref().map(|p| p.tint)
    }
    /// Only the background moves on: everything else stays as it was drawn.
    pub fn drift(&mut self, t: f64) {
        self.t = t;
        let rests = self.rests(t);
        self.stage.tick(t, rests, !self.in_front);
        let s = self.scene_at(t);
        self.g.again(&s);
        if self.shines(t) {
            self.g.over();
            self.draw_shine();
            if let Err(e) = self.g.end() {
                self.log.push(format!("drawing: {e}"));
            }
        }
        let step = self.drift_step();
        self.drift_at = if step > 0.0 { t + step } else { 0.0 };
        if self.testing {
            *self.tally.entry("only the background".into()).or_default() += 1;
        }
    }
    /// The dark colour that text stands on: it takes on some of the picture's own colour.
    pub fn dusk(&self, a: f32) -> Colour {
        self.g.leans.set(true);
        let n = self.scene_at(self.t).night;
        [n[0], n[1], n[2], a]
    }
    fn dark_of(p: &Option<Rc<Pic>>) -> [f32; 3] {
        let Some(p) = p else { return NIGHT };
        let most = p.tint.iter().fold(0.01f32, |a, b| a.max(*b));
        std::array::from_fn(|i| NIGHT[i] * 0.55 + p.tint[i] / most * 0.052)
    }
    /// What the background looks like at a moment.
    fn scene_at(&self, t: f64) -> Scene {
        let now = self.stage.look;
        let slide = if self.less || self.ui.calm { 1.0 } else { glide((t - self.stage.start) as f32 / 1.1) };
        let f = ((t - self.stage.start) as f32 / if self.stage.hurry { self.stage.fade * 0.35 } else { self.stage.fade }).within(0.0, 1.0);
        let turn = self.stage.turn;
        let clock = self.stage.clock(t);
        let drift = |born: f64, seat: f64, turn: f32, p: &Option<Rc<Pic>>| {
            let age = (t - born) as f32;
            let tall = p.as_ref().is_some_and(|p| p.shape() < 1.12);
            let way = if tall || self.less {
                0.0
            } else {
                let c = (((clock - seat) as f32 - 0.7).max(0.0) / self.stage.way) % 2.0;
                if c > 1.0 { 2.0 - c } else { c }
            };
            let enter = if self.less { 0.0 } else { 0.06 * (1.0 - glide(age / 1.5)) };
            [
                0.014 * way * turn,
                -0.011 * way,
                1.0 + 0.07 * way + enter + now.near,
                if tall {
                    0.94
                } else if p.as_ref().is_some_and(|p| p.bright < 2.0 && p.photo) {
                    0.86
                } else {
                    1.0
                },
            ]
        };
        let (mut am, mut bm) = (
            drift(self.stage.born[0], self.stage.seat[0], turn[0], &self.stage.a),
            drift(self.stage.born[1], self.stage.seat[1], turn[1], &self.stage.b),
        );
        let side = self.stage.side[1] * 0.022;
        bm[0] += side * (1.0 - slide);
        am[0] -= side * slide;
        am[2] += 0.05 * slide; // the new one comes in from the side you go to, and pushes the old one away
        let fade = if self.stage.b.is_some() { smooth(f) } else { 0.0 };
        let (na, nb) = (Self::dark_of(&self.stage.a), Self::dark_of(&self.stage.b));
        let night = if self.stage.a.is_none() { nb } else { std::array::from_fn(|i| na[i] + (nb[i] - na[i]) * fade) };
        Scene {
            a: self.stage.a.clone(),
            b: self.stage.b.clone(),
            fade,
            night,
            a_move: am,
            b_move: bm,
            blur: now.blur,
            dim: now.dim,
            shade: now.shade,
            banner: now.banner,
            scroll: now.scroll,
            time: (t % 3600.0) as f32,
            sky: self.stage.sky,
        }
    }

    /* ---------- Growing ---------- */

    /// The picture of a tile or card grows into what it opens.
    pub fn grow_from(&mut self, path: &str) {
        if self.ui.calm
            || self.s.effects == "off"
            || self.views.iter().any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page))
        {
            return;
        }
        let it = self.note_item(path);
        let tile = tile_id(path);
        let near = self
            .thumb
            .take()
            .or_else(|| self.ui.spot(self.ui.focus).filter(|s| s.r.w > 60.0 && s.r.h > 60.0 && s.r.w < self.g.w * 0.5).map(|s| s.r));
        let from = self.ui.spot(tile).map(|s| s.r).filter(|b| b.right() > 0.0 && b.x < self.g.w).or(near);
        let at = self.focal(path);
        if let Some(from) = from {
            self.grown = Some(Grow { id: path.into(), from, src: it.picture().clone(), at, start: self.t, back: false, all: false });
        }
    }
    /// Something is starting, so the menu isn't there for a moment. A web page takes care of itself.
    pub fn making_room(&self) -> bool {
        self.grown.as_ref().is_some_and(|g| g.all && !g.back)
            && !self.views.iter().any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.name() == "web"))
    }
    /// The picture of what you started goes back to its tile, and the menu comes up again.
    pub fn menu_back(&mut self) {
        let (t, tile) = (self.t, self.tile_place());
        let on = self.selected().map(|i| i.id.clone());
        if let Some(g) = &mut self.grown
            && g.all
            && !g.back
        {
            g.back = true;
            g.start = t;
            if on.as_deref() == Some(g.id.as_str()) {
                g.from = tile;
            }
            self.ui.moving = true;
        }
    }
    /// The logo or name of what's starting, at the bottom left.
    fn draw_starting(&mut self, out: f32) {
        let Some(s) = self.starting.take() else { return };
        let Some(g) = &self.grown else { return };
        if !g.all {
            return;
        }
        let (back, start) = (g.back, g.start);
        if self.making_room() || back {
            let e = if back { out } else { smooth(self.ui.since(start, 0.34, 0.5)) };
            if e > 0.003 {
                let (w, h, u) = (self.g.w, self.g.h, self.u);
                self.g.save();
                self.g.fade(e);
                self.g.blend(
                    r(0.0, h * 0.4, w, h * 0.6),
                    0.0,
                    (0.0, h),
                    (0.0, h * 0.4),
                    &[(0.0, night(0.86)), (0.45, night(0.5)), (1.0, night(0.0))],
                );
                let x = self.edge();
                let small = self.m(14.0, 21.0);
                let mut y = h - self.m(40.0, 76.0) - small * 1.33;
                self.g.text(s.says, x, y, font(small), w * 0.5, white(0.8));
                y -= 14.0 * u;
                match s.logo.as_ref().and_then(|l| self.pics.get(l, Size::Card)) {
                    Some(p) => {
                        let k = (560.0 * u / p.w).min(190.0 * u / p.h);
                        self.g.whole(&p, r(x, y - p.h * k, p.w * k, p.h * k), 1.0, (0.0, 1.0));
                    }
                    None => {
                        let t = self.g.words(
                            &s.title,
                            font(self.m(34.0, 64.0)).bold().apart(-0.015).height(1.1).lines(2),
                            (w * 0.6).min(1100.0 * u),
                        );
                        self.g.say(&t, x, y - t.h, white(1.0));
                    }
                }
                self.g.restore();
            }
        }
        self.starting = Some(s);
    }
    /// And back into the tile when it closes.
    pub fn shrink(&mut self, path: &str) {
        if self.ui.calm
            || self.s.effects == "off"
            || self.views.iter().filter(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.sort() == Sort::Page)).count() > 0
            || self.home.deep > 0
        {
            return;
        }
        let Some(i) = self.selected().filter(|i| i.id == path) else { return };
        let (src, b) = (i.picture().clone(), self.tile_place());
        let at = self.focal(path);
        self.grown = Some(Grow { id: path.into(), from: b, src, at, start: self.t, back: true, all: false });
    }
    /// Where a screen is while it comes in: k goes from 0 to 1. It leaves the same way.
    fn come_in(&mut self, sort: Sort, name: &str, k: f32) {
        let (w, h, u) = (self.g.w, self.g.h, self.u);
        match sort {
            Sort::Page => {
                if name != "showcase" {
                    self.g.shift(0.0, 28.0 * u * (1.0 - k))
                }
            }
            Sort::Box => {
                self.g.shift(0.0, 14.0 * u * (1.0 - k));
                self.g.zoom(w / 2.0, h / 2.0, 0.98 + 0.02 * k);
            }
            Sort::Sheet => self.g.shift(0.0, 40.0 * u * (1.0 - k)),
            Sort::Menu => {}
        }
    }
    /// The picture of a tile that grows into what it opens, or shrinks back.
    fn draw_grown(&mut self) {
        let Some(o) = self.grown.take() else { return };
        let k = self.ui.since(
            o.start,
            0.0,
            if o.back {
                0.46
            } else if o.all {
                0.6
            } else {
                0.56
            },
        );
        if k >= 1.0 {
            if o.all && !o.back {
                self.grown = Some(o);
            }
            return;
        }
        let e = if o.back { 1.0 - spring(k / 0.86) } else { spring(k / 0.86) };
        let l = |a: R, b: R| r(a.x + (b.x - a.x) * e, a.y + (b.y - a.y) * e, a.w + (b.w - a.w) * e, a.h + (b.h - a.h) * e);
        let screen = r(0.0, 0.0, self.g.w, self.g.h);
        let little = self.pics.get(&o.src, Size::Card).or_else(|| self.pics.get(&o.src, Size::Tile));
        let Some(p) = self.pics.get(&o.src, Size::Full).filter(|p| self.g.unfold(p)).or(little.clone()) else {
            self.grown = Some(o);
            return;
        };
        // Large it's exactly where the background has it, so in the end you can't tell them apart.
        let shape = if p.photo || p.w > 1000.0 { p.shape() } else { screen.w / screen.h };
        let there = self.placed(&p, shape);
        let seen = there.both(screen);
        let b = l(o.from, seen);
        let fade = if o.back {
            1.0 - smooth(((k - 0.7) / 0.3).max(0.0))
        } else {
            (k * 9.0).min(1.0) * (1.0 - smooth(((k - 0.86) / 0.14).max(0.0)))
        }
        .min(1.0);
        let rad = (o.from.w * 0.125).min(20.0 * self.u) * (1.0 - e);
        if e < 0.98 {
            self.g.shadow(b.moved(0.0, 14.0 * self.u), 50.0 * self.u, 0.55 * (1.0 - e) * fade);
        }
        let soft = if shape < 1.12 {
            [b.w * 0.42 * e, 0.0, 0.0, 0.0]
        } else if shape > 2.5 {
            [0.0, 0.0, 0.0, b.h * 0.48 * e]
        } else {
            [0.0; 4]
        };
        let group = soft != [0.0; 4] && e > 0.02 || fade < 1.0;
        if group {
            self.g.group(b, soft, fade);
        }
        self.g.part(&p, b, rad, 1.0, l(p.over(o.from, o.at), there));
        let small = 1.0 - smooth((e / 0.5).min(1.0));
        if small > 0.0
            && let Some(q) = little
        {
            self.g.part(
                &q,
                b,
                rad,
                small,
                if (q.shape() - p.shape()).abs() < 0.02 { l(q.over(o.from, o.at), there) } else { q.over(b, o.at) },
            );
        }
        if !o.all {
            // the same shades as in bg.hlsl for a note
            let (h, up) = (self.g.h, self.stage.look.scroll * self.stage.look.banner * self.g.h);
            let dark = 1.0 - self.scene_at(self.t).b_move[3];
            if dark > 0.0 {
                self.g.block(b, rad, [0.0, 0.0, 0.0, dark * e]);
            }
            let stops: Vec<_> =
                [0.12, 0.221, 0.461, 0.749, 0.989, 1.0].iter().enumerate().map(|(i, n)| (i as f32 / 5.0, night(n * e))).collect();
            self.g.blend(b, rad, (0.0, h * 0.1 - up), (0.0, h * 0.55 - up), &stops);
        }
        if group {
            self.g.unsoft();
        }
        self.grown = Some(o);
    }
    /// Where all of the big picture behind everything is now. The same sums as in bg.hlsl.
    fn placed(&self, p: &Rc<Pic>, shape: f32) -> R {
        let (w, h, st) = (self.g.w, self.g.h, &self.stage);
        let m = if st.b.as_ref().is_some_and(|b| Rc::ptr_eq(b, p)) {
            self.scene_at(self.t).b_move
        } else {
            [0.0, 0.0, 1.06 + st.look.near, 1.0]
        };
        let screen = w / h;
        let (x0, x1, y0, y1) = if shape < 1.12 {
            (1.0 - shape / screen, 1.0, 0.0, 1.0)
        } else if shape > 2.5 {
            let tall = (screen / shape).max(0.66);
            let half = 0.5 * shape * tall / screen;
            (0.5 - half, 0.5 + half, 0.0, tall)
        } else if shape > screen {
            let half = 0.5 * shape / screen;
            (0.5 - half, 0.5 + half, 0.0, 1.0)
        } else {
            let half = 0.5 * screen / shape;
            (0.0, 1.0, 0.5 - half, 0.5 + half)
        };
        let at = |v: f32, by: f32| 0.5 + (v + by - 0.5) * m[2];
        let up = st.look.scroll * st.look.banner;
        let (x0, x1, y0, y1) = (at(x0, m[0]), at(x1, m[0]), at(y0, m[1]) - up, at(y1, m[1]) - up);
        r(x0 * w, y0 * h, (x1 - x0) * w, (y1 - y0) * h)
    }

    /* ---------- Parts that many screens use ---------- */

    /// The mouse only moves on over the same thing, and nothing on the screen follows it. So there's nothing new to show.
    pub fn only_passes(&self, e: &Event) -> bool {
        let Event::Move(x, y) = e else { return false };
        #[cfg(feature = "measure")]
        if std::env::var_os("BB_EVERY_MOVE").is_some() {
            return false;
        }
        self.views.iter().all(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.mouse_passes()))
            && self.pane.is_none()
            && self.intro.is_none()
            && self.pull.is_none()
            && self.dragging.is_none()
            && self.ui.held == 0
            && self.ui.mouse_in
            && !self.ui.keys
            && !self.no_mouse
            && !self.ui.minded
            && self.t - self.used < 20.0
            && self.ui.under(*x, *y).map_or(0, |s| s.id) == self.ui.over
            && self.text_at.iter().any(|t| t.has(*x, *y)) == self.text_under
    }
    /// Here's text you can write in: the pointer becomes a line.
    pub fn text_here(&mut self, a: R) {
        if self.ui.layer == self.ui.top && !self.ui.off {
            let (at, (x, y)) = (self.g.on_screen(a), self.ui.mouse_once());
            self.text_under |= self.ui.mouse_in && at.has(x, y);
            self.text_at.push(at);
        }
    }
    /// A size that grows with the window but stays readable in a small one.
    pub fn m(&self, least: f32, size: f32) -> f32 {
        (least * self.dpi).max(size * self.u)
    }
    pub fn px(&self) -> f32 {
        self.u.max(self.dpi)
    }
    pub fn edge(&self) -> f32 {
        if self.in_float() { 24.0 * self.u } else { 84.0 * self.u }
    }
    /// Whether what's being drawn or used is in a floating window. There's little room there.
    pub fn in_float(&self) -> bool {
        matches!(self.pane, Some(crate::panes::Which::Float(_)))
    }
    /// Where the buttons of the window begin.
    pub fn left_of_window(&self) -> f32 {
        self.g.w - if self.framed { 138.0 * self.dpi + 6.0 * self.px() } else { 12.0 * self.px() }
    }
    /// The white ring around what's focused.
    pub fn ring(&mut self, id: u64, a: R, radius: f32) {
        if self.ui.lit(id) && !self.ui.off {
            let k = self.ui.since(self.ui.focused_at, 0.0, 0.14);
            let w = self.m(2.0, 3.0);
            let gap = 4.0 * self.u + w / 2.0 + (1.0 - glide(k)) * 5.0 * self.u;
            self.g.frame(a.grow(gap), radius + gap, w, accent(0.35 + 0.65 * k));
        }
    }
    /// A round button with words, an icon or both. Returns where it is.
    pub fn pill(&mut self, key: u64, at: (f32, f32), label: &str, icon: Option<&str>, least: f32, main: bool, act: Act) -> R {
        let (h, size) = (self.m(38.0, 56.0), self.m(14.0, 21.0));
        let t = font(size).label().weight(if main { 600 } else { 500 });
        let tw = if label.is_empty() { 0.0 } else { self.g.wide(label, t) };
        let is = size * 1.1;
        let gap = if icon.is_some() && tw > 0.0 { size * 0.42 } else { 0.0 };
        let inner = tw + gap + if icon.is_some() { is } else { 0.0 };
        let w = if label.is_empty() { h } else { (inner + 56.0 * self.u).max(least) };
        let a = r(at.0, at.1, w, h);
        let on = self.ui.lit(key) || (main && !self.ui.keys);
        let hot = self.ui.hot(key);
        let k = self.ui.ease(key ^ 7, on as u8 as f32, 0.15);
        let k2 = self.ui.ease(key ^ 9, hot as u8 as f32, 0.15);
        let down = self.ui.ease(key ^ 13, if self.ui.pressed(key) { 0.96 } else { 1.0 }, 0.12);
        self.ui.put(&self.g, key, a, act).first = main;
        let b = a.zoomed(down);
        self.g.block(b, h, mix(white(0.2 + 0.12 * k2), accent(if hot { 0.9 } else { 1.0 }), k));
        let c = mix(white(1.0), on_accent(), k);
        let mut x = a.cx() - inner / 2.0;
        if let Some(i) = icon {
            self.g.icon(i, x, a.cy() - is / 2.0, is, 2.0, c);
            x += is + gap;
        }
        if tw > 0.0 {
            let w = self.g.words(label, t, tw + 4.0);
            self.g.say(&w, x, a.cy() - w.h / 2.0 - size * 0.03, c);
        }
        self.ring(key, a, h / 2.0);
        a
    }
    /// What you can press right now, at the bottom right. Returns where it begins.
    pub fn draw_hints(&mut self, hints: &[(Cap, &'static str)]) -> f32 {
        if self.g.w < 760.0 * self.dpi || self.typing.up {
            return self.g.w - self.edge();
        }
        let mut more = hints.to_vec();
        if self.typing.away {
            more.insert(0, (Cap::Search, "Type"));
        }
        let hints = &more;
        let size = self.m(12.0, 15.0);
        let t = font(size).label();
        let high = size * 1.5;
        let mut x = self.g.w - self.edge();
        let y = self.g.h - 26.0 * self.u - high;
        let (mut said, mut caps) = (Vec::with_capacity(hints.len() * 2), Vec::with_capacity(hints.len()));
        for (i, (cap, text)) in hints.iter().enumerate().rev() {
            let joined = i > 0 && hints[i - 1].1.is_empty(); // two keys that do one thing
            if !text.is_empty() {
                let w = self.g.words(text, t, 400.0 * self.u);
                x -= w.w;
                said.push((x, y + (high - w.h) / 2.0, QUIET, w));
                x -= self.m(8.0, 9.0);
            }
            let label = self.cap(*cap);
            let wide = if label.chars().count() == 1 { high * 1.14 } else { self.g.wide(label, t) + size * 1.1 };
            x -= wide;
            caps.push((label, r(x, y, wide, high)));
            x -= if joined { self.m(8.0, 9.0) } else { self.m(22.0, 24.0) };
        }
        // The row stays as it is most of the time, so it's drawn once and then shown as a picture. (It took a quarter of all the work
        // while you moved through Home.)
        let left = (x - 4.0).floor();
        let all = r(left, (y - 4.0).floor(), (self.g.w - left).ceil(), (high + 8.0).ceil());
        let key = id((
            "hints",
            hints,
            &caps.iter().map(|c| c.0).collect::<Vec<_>>(),
            self.g.look(&t),
            [all.x, all.y, all.w, y, size].map(f32::to_bits),
        ));
        if self.g.keep_begin(key, all) {
            for (label, b) in &caps {
                self.draw_cap(label, *b, size);
            }
            for (x, y, c, w) in &said {
                self.g.say(w, *x, *y, *c);
            }
            self.g.keep_end();
        }
        self.g.keep_show(key, all);
        x
    }
    pub fn cap(&self, c: Cap) -> &'static str {
        use crate::pad::Kind::*;
        match (self.pad, c) {
            (_, Cap::Text(t)) => t,
            (None, Cap::Open) => "Enter",
            (None, Cap::Back) => "Esc",
            (None, Cap::Tick) => "X",
            (None, Cap::Search) => "/",
            (None, Cap::Centre) => "C",
            (None, Cap::Left) => "Q",
            (None, Cap::Right) => "E",
            (None, Cap::Options) => "O",
            (Some(PlayStation), Cap::Open) => "✕",
            (Some(PlayStation), Cap::Back) => "○",
            (Some(PlayStation), Cap::Tick) => "□",
            (Some(PlayStation), Cap::Search) => "△",
            (Some(PlayStation), Cap::Centre) => "PS",
            (Some(PlayStation), Cap::Left) => "L1",
            (Some(PlayStation), Cap::Right) => "R1",
            (Some(PlayStation), Cap::Options) => "≡",
            (Some(Xbox), Cap::Open) => "A",
            (Some(Xbox), Cap::Back) => "B",
            (Some(Xbox), Cap::Tick) => "X",
            (Some(Xbox), Cap::Search) => "Y",
            (Some(Xbox), Cap::Centre) => "⧉",
            (Some(Xbox), Cap::Left) => "LB",
            (Some(Xbox), Cap::Right) => "RB",
            (Some(Xbox), Cap::Options) => "≡",
        }
    }
    /// One of the four shapes of a PlayStation controller, `s` large to each side.
    pub fn draw_shape(&self, label: &str, x: f32, y: f32, s: f32, w: f32, c: Colour) {
        match label {
            "✕" => {
                let s = s * 0.8;
                self.g.line(x - s, y - s, x + s, y + s, w, c);
                self.g.line(x + s, y - s, x - s, y + s, w, c);
            }
            "○" => self.g.ring(x, y, s * 0.95, w, c),
            "□" => self.g.frame(r(x - s * 0.8, y - s * 0.8, s * 1.6, s * 1.6), 0.5, w, c),
            _ => {
                let (t, b) = (y - s * 0.95, y + s * 0.65);
                self.g.line(x, t, x + s * 0.95, b, w, c);
                self.g.line(x + s * 0.95, b, x - s * 0.95, b, w, c);
                self.g.line(x - s * 0.95, b, x, t, w, c);
            }
        }
    }
    /// A key, drawn like a key. The signs of a PlayStation controller are drawn as shapes.
    pub fn draw_cap(&self, label: &str, a: R, size: f32) {
        let (x, y, s) = (a.cx(), a.cy(), size * 0.4);
        let w = (size * 0.13).max(1.2);
        let c = white(1.0);
        match label {
            "✕" | "○" | "□" | "△" => {
                self.g.dot(x, y, a.h / 2.0, white(0.18));
                self.draw_shape(label, x, y, s, w, c);
            }
            // A D-pad, and the left and the right stick.
            "✚" | "↔" | "↕" => {
                let k = a.h / 24.0 * 0.78;
                self.g.dot(x, y, a.h / 2.0, white(0.18));
                self.g.icon("d-pad", x - 12.0 * k, y - 12.0 * k, 24.0 * k, 2.0, if label == "✚" { c } else { white(0.55) });
                for d in [-1.0, 1.0] {
                    let (dx, dy) = if label == "↔" { (d, 0.0) } else { (0.0, d) };
                    if label != "✚" {
                        self.g.block(r(x + (dx * 6.0 - 3.0) * k, y + (dy * 6.0 - 3.0) * k, 6.0 * k, 6.0 * k), 1.0 * k, c);
                    }
                }
            }
            "Ⓛ" | "Ⓡ" => {
                self.g.dot(x, y, a.h / 2.0, white(0.18));
                self.g.ring(x, y, a.h * 0.37, w, white(0.75));
                let letter = if label == "Ⓛ" { "L" } else { "R" };
                let t = self.g.words(letter, font(size * 0.7).label().weight(600).centre(), a.w);
                self.g.say(&t, a.x, y - t.h / 2.0, c);
            }
            _ => {
                self.g.block(a, 7.0 * self.u.max(0.86 * self.dpi), white(0.18));
                let t = self.g.words(label, font(size).label().centre(), a.w);
                self.g.say(&t, a.x, a.cy() - t.h / 2.0, c);
            }
        }
    }
    /// A picture or painting in a rounded box, fading in when it's ready.
    pub fn art(&mut self, src: &Src, size: Size, a: R, radius: f32, at: (f32, f32)) -> bool {
        self.art_near(src, size, a, radius, at, 0.0)
    }
    /// near: how much closer it is, from 0 to 1. A picture comes closer when you're on it.
    pub fn art_near(&mut self, src: &Src, size: Size, a: R, radius: f32, at: (f32, f32), near: f32) -> bool {
        match self.pics.get(src, size) {
            Some(p) => {
                let k = self.ui.ease_from(id((src, "shown")), 0.0, 1.0, 0.25);
                if k < 1.0 {
                    self.g.block(a, radius, rgba(24, 34, 47, 1.0));
                }
                self.g.part(&p, a, radius, k, p.over(a, at).zoomed(1.0 + 0.06 * near));
                true
            }
            None => {
                self.g.block(a, radius, rgba(24, 34, 47, 1.0));
                false
            }
        }
    }
    /// The circle in front of a to-do.
    pub fn tick_mark(&self, x: f32, y: f32, d: f32, done: bool, hot: bool) {
        let w = self.m(1.5, 2.0);
        if done {
            self.g.dot(x + d / 2.0, y + d / 2.0, d / 2.0, white(1.0));
        } else {
            self.g.ring(x + d / 2.0, y + d / 2.0, d / 2.0 - w / 2.0, w, white(0.75));
        }
        if done || hot {
            let s = d * 0.66;
            self.g.icon("check", x + (d - s) / 2.0, y + (d - s) / 2.0, s, 3.2, if done { INK } else { white(0.8) });
        }
    }
}

/// What a background job does when it's back on the screen's side.
pub type Done = Box<dyn FnOnce(&mut App) + Send>;
impl App {
    /// Does slow work on another thread, then runs what it returns here. A test waits for it.
    pub fn in_background(&mut self, work: impl FnOnce() -> Done + Send + 'static) {
        if self.testing {
            return work()(self);
        }
        let (send, got) = std::sync::mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = send.send(work());
            wake();
        });
        self.jobs.push(got);
    }
    pub fn tend_jobs(&mut self) {
        let mut done = vec![];
        self.jobs.retain(|r| match r.try_recv() {
            Ok(d) => {
                done.push(d);
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(_) => false,
        });
        done.into_iter().for_each(|d| d(self));
    }
}
