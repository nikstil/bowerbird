//! Accounts: takes over from Firefox which websites know you, so you're signed in to them in the app too. You pick them from a list. Chrome,
//! Edge and Opera lock theirs, so nobody else can read them, and the app doesn't try to.
mod book;
pub mod firefox;
pub mod jar;
pub mod sites;

use crate::{app::*, base::*, boxes::*, pics::*, sounds::Sound, ui::*, web::host};
use jar::{Did, Job};
use sites::Site;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::PathBuf,
    sync::{Arc, mpsc},
};

enum Found {
    Nobody,
    Sites(&'static str, Vec<Site>, Vec<&'static str>),
    Icons(Vec<(String, Arc<Vec<u8>>, bool)>),
}
#[derive(Default)]
pub struct Accounts {
    /// A folder to look in instead of the real one. Tests never look in the real one.
    pub from: Option<PathBuf>,
    door: Option<mpsc::Receiver<Found>>,
    browser: &'static str,
    sites: Vec<Site>,
    /// The picture of a website, and whether it's a dark one.
    icons: HashMap<String, (Src, bool)>,
    chosen: BTreeSet<String>,
    /// The website you need it for.
    only: Option<String>,
    /// They're on their way into the app.
    busy: bool,
}
/// Whether a picture is so dark that it needs a light ground.
fn is_dark(png: &[u8]) -> Option<bool> {
    let p = unpack(png)?;
    let (mut light, mut all) = (0u64, 0u64);
    for c in p.px.chunks_exact(4) {
        // The colours are already dimmed by how clear they are.
        light += c[2] as u64 * 3 + c[1] as u64 * 6 + c[0] as u64;
        all += c[3] as u64 * 10;
    }
    Some(all > 0 && light * 100 < all * 34)
}
fn look(from: Option<PathBuf>, testing: bool, now: i64, say: impl Fn(Found)) {
    let home = if testing && from.is_none() { None } else { firefox::find(from.as_deref()) };
    let Some((home, all)) = home.and_then(|h| firefox::cookies(&h.folder, now).map(|c| (h, c))) else { return say(Found::Nobody) };
    let (sites, elsewhere) = sites::sort(all, now);
    let names: Vec<String> = sites.iter().map(|s| s.key.clone()).collect();
    say(Found::Sites(home.name, sites, elsewhere));
    let icons = firefox::icons(&home.folder, &names);
    say(Found::Icons(names.into_iter().zip(icons).filter_map(|(n, i)| i.and_then(|i| Some((n, i.clone(), is_dark(&i)?)))).collect()));
}
/// Names in a sentence.
fn names(l: &[String]) -> String {
    match l {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}
impl App {
    /// The websites that remember you in Firefox. site: the address you need it for, if there is one.
    pub fn open_accounts(&mut self, site: Option<&str>) {
        self.sound(Sound::Popup);
        self.s.add("accounts");
        let (say, door) = mpsc::channel();
        let (from, testing, now, wake) = (self.accounts.from.clone(), self.testing, self.now, self.wake.clone());
        std::thread::spawn(move || {
            look(from, testing, now, |f| {
                let _ = say.send(f);
                wake();
            });
        });
        self.accounts.only = site.map(|s| sites::key_of(host(s)));
        self.accounts.door = Some(door);
    }
    /// Whether there's a Firefox to take something over from.
    pub fn has_firefox(&self) -> bool {
        (!self.testing || self.accounts.from.is_some()) && firefox::find(self.accounts.from.as_deref()).is_some()
    }
    pub fn tend_accounts(&mut self) {
        self.tend_jar();
        let here = self.views.iter().any(|l| !l.closing && l.view.as_ref().is_some_and(|v| v.name() == "accounts"));
        let a = &mut self.accounts;
        let Some(d) = &a.door else {
            if !here && !a.busy && !a.sites.is_empty() {
                // Nothing of it is kept longer than the list is open.
                (a.sites, a.chosen) = Default::default();
            }
            return;
        };
        match d.try_recv() {
            Ok(Found::Nobody) => {
                (a.sites, a.browser, a.door) = (vec![], "", None);
                self.show_accounts(&[]);
            }
            Ok(Found::Sites(browser, sites, elsewhere)) => {
                (a.sites, a.browser) = (sites, browser);
                let tiles: BTreeSet<String> =
                    self.things.all().filter(|t| t.target.starts_with("http")).map(|t| sites::key_of(host(&t.target))).collect();
                let a = &mut self.accounts;
                a.chosen = match &a.only {
                    Some(o) => a.sites.iter().filter(|s| s.key == *o).map(|s| s.key.clone()).collect(),
                    None => a
                        .sites
                        .iter()
                        .filter(|s| tiles.contains(&s.key) && !self.s.brought.contains_key(&s.key))
                        .map(|s| s.key.clone())
                        .collect(),
                };
                self.show_accounts(&elsewhere);
            }
            Ok(Found::Icons(l)) => {
                a.door = None;
                a.icons =
                    l.into_iter().map(|(n, b, dark)| (n.clone(), (Src::Shot(Shot(id(("account icon", &n)) | 1 << 61, b)), dark))).collect();
                self.renew_accounts();
            }
            Err(mpsc::TryRecvError::Empty) => self.ui.moving = true,
            Err(_) => a.door = None,
        }
    }
    fn renew_accounts(&mut self) {
        if let Some(i) = self.views.iter().position(|l| l.view.as_ref().is_some_and(|v| v.name() == "accounts")) {
            self.with(i, |v, a| v.changed(a));
        }
    }
    fn show_accounts(&mut self, elsewhere: &[&str]) {
        let n = self.accounts.sites.len();
        let google = self.accounts.sites.iter().any(|s| s.key.starts_with("Google"));
        let mut note = String::new();
        if google {
            note = "Google may sign you out again in one of the two now and then.".into();
        }
        if !elsewhere.is_empty() {
            let l: Vec<String> = elsewhere.iter().map(|s| s.to_string()).collect();
            note =
                format!("{note} {} can't be brought over. Sign in to {} here once.", names(&l), if l.len() > 1 { "those" } else { "it" });
        }
        let browser = if self.accounts.browser.is_empty() { "Firefox" } else { self.accounts.browser };
        let about = match &self.accounts.only {
            Some(o) if !self.accounts.sites.iter().any(|s| s.key == *o) => {
                format!("{o} doesn't know you in {browser}. Sign in there first, then come back here. These do know you:")
            }
            _ if n == 0 => String::new(),
            _ => format!(
                "These websites know you in {browser}. Tick the ones that should know you in the app too. It all stays on this computer."
            ),
        };
        let empty = if self.accounts.browser.is_empty() {
            "There's no Firefox on this computer. Chrome, Edge and Opera lock their sign-ins, so no other program can read them. \
             Open the website here and sign in once. The app remembers it."
                .to_string()
        } else {
            format!("No website knows you in {browser} right now.")
        };
        let mut b = Chooser::new("accounts", "Bring your accounts over", 930.0, (270.0, 66.0), |a, words| {
            let words = fold(words);
            let only = a.accounts.only.clone();
            let mut l: Vec<&Site> = a.accounts.sites.iter().filter(|s| words.is_empty() || fold(&s.key).contains(&words)).collect();
            l.sort_by_key(|s| only.as_ref() != Some(&s.key));
            l.into_iter()
                .map(|s| {
                    let (key, k2, k3) = (s.key.clone(), s.key.clone(), s.key.clone());
                    let is = a.accounts.chosen.contains(&key);
                    let icon = a.accounts.icons.get(&key);
                    Cell {
                        key: id(("account", &key)),
                        title: key.clone(),
                        about: match a.s.brought.get(&key) {
                            Some(t) => format!("In the app since {}", time_ago(*t, a.now)),
                            None => format!("Used {}", time_ago(s.seen, a.now)),
                        },
                        icon: "globe",
                        badge: Some(Badge { src: icon.map(|i| i.0.clone()), dark: icon.is_some_and(|i| i.1) }),
                        on: Some(is),
                        act: act(move |a| {
                            if a.accounts.busy {
                                return;
                            }
                            if !a.accounts.chosen.remove(&k2) {
                                a.accounts.chosen.insert(k2.clone());
                            }
                            a.sound(if is { Sound::Untick } else { Sound::Tick });
                            a.renew_accounts();
                        }),
                        alt: act(move |a| a.account_options(&k3)),
                        ..Default::default()
                    }
                })
                .collect()
        })
        .about(&about)
        .note(note.trim())
        .empty(&empty)
        .main(|a| {
            let l: Vec<&String> = a.accounts.chosen.iter().collect();
            if a.accounts.busy {
                return Some(("Bringing them over…".into(), Act::None));
            }
            match l[..] {
                [] => None,
                [one] => Some((format!("Bring over {one}"), act(|a| a.bring_over()))),
                _ => Some((format!("Bring over {}", l.len()), act(|a| a.bring_over()))),
            }
        });
        if n > 15 {
            b = b.filter("Search");
        }
        self.open(b);
    }
    fn account_options(&mut self, key: &str) {
        let mut o = Options::new(key, self.options_place(true));
        let (k, k2) = (key.to_string(), key.to_string());
        o.add("external-link", "Open it in the app", move |a| a.open_here(&sites::door(&k), &k));
        if self.s.brought.contains_key(key) {
            o.add("log-out", "Sign out in the app", move |a| a.jar(Job::Out(k2.clone())));
        }
        self.open(o);
    }
    fn bring_over(&mut self) {
        let a = &mut self.accounts;
        let l: Vec<firefox::Cookie> = a.sites.iter().filter(|s| a.chosen.contains(&s.key)).flat_map(|s| s.cookies.clone()).collect();
        if l.is_empty() || std::mem::replace(&mut a.busy, true) {
            return;
        }
        self.sound(Sound::Choose);
        self.jar(Job::Put(l));
        self.renew_accounts();
    }
    /// Asks first: it's gone for every website.
    pub fn ask_sign_out(&mut self) {
        self.ask_sure(
            "Sign out of every website?",
            "This is only about the app. Open pages close, and websites forget what they saved here. Your browser stays signed in.",
            |a| {
                a.web.stop_all();
                a.close_web();
                a.jar(Job::All);
            },
        );
    }
    /// The engine is done with it.
    pub fn accounts_did(&mut self, d: Did) {
        match d {
            Did::Put(there) => {
                self.accounts.busy = false;
                let chosen = std::mem::take(&mut self.accounts.chosen);
                let (good, bad): (Vec<String>, Vec<String>) = chosen.into_iter().partition(|k| there.contains_key(k));
                for k in &good {
                    self.s.brought.insert(k.clone(), self.now);
                }
                self.s.dirty = true;
                if !bad.is_empty() {
                    self.toasts.problem(format!("{} didn't let itself be brought over. Sign in there once.", names(&bad)));
                }
                if !good.is_empty() {
                    self.sound(Sound::Saved);
                    self.shut_accounts();
                    let first = good[0].clone();
                    // The page you came from shows it right away.
                    let there = self.web.sign_in(|h| good.iter().any(|k| sites::belongs(h, k)));
                    let what = if good.len() == 1 && !there { act(move |a| a.open_here(&sites::door(&first), &first)) } else { Act::None };
                    self.toasts.with("key-round", format!("Brought over: {}", names(&good)), what);
                }
            }
            Did::Out(key, n) => {
                self.s.brought.remove(&key);
                self.s.dirty = true;
                self.renew_accounts();
                self.sound(Sound::Saved);
                let k = key.clone();
                self.web.sign_in(|h| sites::belongs(h, &k));
                self.toasts.with(
                    "log-out",
                    if n > 0 { format!("Signed out of {key} in the app") } else { format!("{key} didn't know you in the app") },
                    Act::None,
                );
            }
            Did::All => {
                self.s.brought = BTreeMap::new();
                self.s.dirty = true;
                self.renew_accounts();
                self.sound(Sound::Saved);
                self.toasts.with("log-out", "You're signed out of every website in the app", Act::None);
            }
            Did::Failed => {
                self.accounts.busy = false;
                self.renew_accounts();
                self.toasts.problem("That didn't work. Try it again in a moment.");
            }
        }
    }
    fn shut_accounts(&mut self) {
        for l in &mut self.views {
            if l.view.as_ref().is_some_and(|v| v.name() == "accounts") {
                l.closing = true;
            }
        }
        self.settle();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// 25 December 2026.
    const NOW: i64 = 1_798_200_000;
    fn made_up() -> PathBuf {
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/firefox").into()
    }
    #[test]
    fn reads_a_made_up_firefox() {
        let home = firefox::find(Some(&made_up())).unwrap();
        let all = firefox::cookies(&home.folder, NOW).unwrap();
        let (l, elsewhere) = sites::sort(all, NOW);
        let keys: Vec<&str> = l.iter().map(|s| s.key.as_str()).collect();
        assert_eq!(keys, ["Spotify", "Google and YouTube", "GitHub", "SoundCloud", "Pinterest", "zoo.example", "campfire-notes.example"]);
        assert_eq!(elsewhere, ["Discord"]);
        // What was written last counts, and it's still in the second file.
        let spotify = &l[0].cookies;
        assert_eq!(spotify.iter().find(|c| c.name == "sp_dc").unwrap().value, "the-newer-one-0123456789");
        assert!(!spotify.iter().any(|c| c.name.starts_with("_ga")));
        let long = l[5].cookies.iter().find(|c| c.name == "zoo_long").unwrap();
        assert_eq!((long.value.len(), long.secure, long.hidden, long.from), (3500, true, true, firefox::Asks::Own));
        assert!(!format!("{:?}", long).contains(&long.value));
        let icons = firefox::icons(&home.folder, &l.iter().map(|s| s.key.clone()).collect::<Vec<_>>());
        let there: Vec<bool> = icons.iter().map(|i| i.is_some()).collect();
        assert_eq!(there, [true, true, true, false, false, true, false]);
        assert_eq!(icons[2].as_ref().and_then(|i| is_dark(i)), Some(true));
        assert_eq!(icons[0].as_ref().and_then(|i| is_dark(i)), Some(false));
    }
    #[test]
    fn tests_never_look_in_the_real_one() {
        look(None, true, NOW, |f| assert!(matches!(f, Found::Nobody)));
    }
}
