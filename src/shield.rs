//! Ads and trackers stay out of the web pages in the app, the way Brave does it: with its library (adblock-rust) and the public lists
//! EasyList and EasyPrivacy, which the app fetches itself and renews every week. A line of your own in `data/adblock/own.txt` counts too.
use crate::{accounts::sites::end_of, web::host};
use adblock::{Engine, lists::FilterSet, request::Request};
use std::{
    cell::RefCell,
    collections::{BTreeSet, HashMap, HashSet},
    path::PathBuf,
    sync::mpsc,
    time::{Duration, SystemTime},
};

const LISTS: [(&str, &str); 2] =
    [("easylist.txt", "https://easylist.to/easylist/easylist.txt"), ("easyprivacy.txt", "https://easylist.to/easylist/easyprivacy.txt")];
/// Spotify forbids it and suspends accounts for it: its pages are left alone.
const LEFT_ALONE: &str = "spotify.com";
const WEEK: Duration = Duration::from_secs(7 * 86400);

#[derive(Default)]
struct Shield {
    engine: Option<Engine>,
    coming: Option<mpsc::Receiver<Engine>>,
    started: bool,
    on: bool,
    allowed: BTreeSet<String>,
    /// How many things each page was kept from fetching.
    counts: HashMap<u32, u32>,
    /// The address each page is on its way to, so it isn't taken for a frame inside itself.
    going: HashMap<u32, String>,
}
impl Shield {
    fn arrive(&mut self) {
        if let Some(e) = self.coming.as_ref().and_then(|c| c.try_recv().ok()) {
            (self.engine, self.coming) = (Some(e), None);
        }
    }
}
thread_local!(static SHIELD: RefCell<Shield> = RefCell::default());

/// Reads the lists, off the main thread. `fetch`: whether they may be downloaded.
pub fn start(dir: PathBuf, fetch: bool) {
    SHIELD.with_borrow_mut(|s| {
        if std::mem::replace(&mut s.started, true) {
            return;
        }
        let (to, coming) = mpsc::channel();
        s.coming = Some(coming);
        std::thread::spawn(move || {
            if let Some(e) = read(dir, fetch) {
                let _ = to.send(e);
            }
        });
    });
}
fn age(p: &std::path::Path) -> Option<Duration> {
    SystemTime::now().duration_since(p.metadata().ok()?.modified().ok()?).ok()
}
fn read(dir: PathBuf, fetch: bool) -> Option<Engine> {
    let _ = std::fs::create_dir_all(&dir);
    if fetch {
        for (name, from) in LISTS {
            let to = dir.join(name);
            if age(&to).is_none_or(|a| a > WEEK) {
                let part = dir.join(format!("{name}.part"));
                if download(from, &part) && part.metadata().is_ok_and(|m| m.len() > 100_000) {
                    let _ = std::fs::rename(&part, &to);
                } else {
                    let _ = std::fs::remove_file(&part);
                }
            }
        }
    }
    let files: Vec<PathBuf> = LISTS.iter().map(|l| dir.join(l.0)).chain([dir.join("own.txt")]).filter(|p| p.exists()).collect();
    if files.is_empty() {
        return None;
    }
    // Read once, then kept ready: the next start takes a moment instead of a second.
    let kept = dir.join("ready.bin");
    let newest = files.iter().filter_map(|p| age(p)).min()?;
    if age(&kept).is_some_and(|a| a < newest) {
        let mut e = Engine::default();
        if std::fs::read(&kept).ok().is_some_and(|b| e.deserialize(&b).is_ok()) {
            return Some(e);
        }
    }
    let mut set = FilterSet::new(false);
    for f in &files {
        if let Ok(text) = std::fs::read_to_string(f) {
            set.add_filter_list(text, Default::default());
        }
    }
    let e = Engine::new_with_filter_set(set);
    let _ = std::fs::write(&kept, e.serialize());
    Some(e)
}
pub(crate) fn download(from: &str, to: &std::path::Path) -> bool {
    use windows::Win32::System::Com::Urlmon::URLDownloadToFileW;
    let (from, to) = (windows_core::HSTRING::from(from), windows_core::HSTRING::from(to.as_os_str()));
    unsafe { URLDownloadToFileW(None, &from, &to, 0, None).is_ok() }
}

/// What you chose: whether to block at all, and the sites where you don't want it.
pub fn set(on: bool, allowed: &BTreeSet<String>) {
    SHIELD.with_borrow_mut(|s| {
        s.on = on;
        if s.allowed != *allowed {
            s.allowed = allowed.clone();
        }
    });
}
/// Whether ads are kept out of the page at this address.
pub fn covers(page: &str) -> bool {
    let site = end_of(host(page));
    page.starts_with("http") && site != LEFT_ALONE && SHIELD.with_borrow(|s| s.on && !s.allowed.contains(&*site))
}
/// A page is on its way somewhere: what's counted for it starts again.
pub fn going(n: u32, to: &str) {
    SHIELD.with_borrow_mut(|s| {
        s.counts.remove(&n);
        s.going.insert(n, to.to_string());
    });
}
pub fn gone(n: u32) {
    SHIELD.with_borrow_mut(|s| {
        s.counts.remove(&n);
        s.going.remove(&n);
    });
}
/// How much was kept out of a page.
pub fn count(n: u32) -> u32 {
    SHIELD.with_borrow(|s| s.counts.get(&n).copied().unwrap_or(0))
}
/// Whether something a page wants to fetch is an ad or a tracker.
pub fn blocks(n: u32, url: &str, page: &str, kind: &str) -> bool {
    SHIELD.with_borrow_mut(|s| {
        s.arrive();
        let mut kind = kind;
        let going = s.going.get(&n).map_or(page, |g| g.as_str());
        if kind == "document" {
            // The page itself always loads. A frame in it may be an ad.
            if url == going || url == page {
                return false;
            }
            kind = "subdocument";
        }
        let Some(e) = &s.engine else { return false };
        let page = if page.starts_with("http") { page } else { going };
        let site = end_of(host(page));
        if !s.on || site == LEFT_ALONE || s.allowed.contains(&*site) {
            return false;
        }
        let yes = Request::new(url, page, kind, "get").is_ok_and(|r| e.check_network_request(&r).should_block());
        if yes {
            *s.counts.entry(n).or_default() += 1;
        }
        yes
    })
}
/// The parts of a page to hide, and what the page's own names have to be looked up with afterwards.
pub fn hides(page: &str) -> Option<(Vec<String>, HashSet<String>, bool)> {
    if !covers(page) {
        return None;
    }
    SHIELD.with_borrow_mut(|s| {
        s.arrive();
        let r = s.engine.as_ref()?.url_cosmetic_resources(page);
        Some((r.hide_selectors.into_iter().collect(), r.exceptions, r.generichide))
    })
}
/// More to hide, for the classes and ids the page really uses.
pub fn hides_for(classes: &[String], ids: &[String], except: &HashSet<String>) -> Vec<String> {
    SHIELD.with_borrow(|s| s.engine.as_ref().map_or_else(Vec::new, |e| e.hidden_class_id_selectors(classes, ids, except)))
}
/// A script that hides these.
pub fn style(selectors: &[String]) -> String {
    let rules: Vec<String> = selectors.iter().map(|s| format!("{s}{{display:none!important}}")).collect();
    format!(
        "(()=>{{let s=document.getElementById('bowerbird-shield');if(!s){{s=document.createElement('style');s.id='bowerbird-shield';(document.head||document.documentElement).appendChild(s)}}s.textContent+={}}})()",
        serde_json::to_string(&rules.join("\n")).unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_ads_out_but_not_the_page_or_spotify() {
        let mut set = FilterSet::new(false);
        set.add_filter_list("||ads.example.com^\n##.advert\n".into(), Default::default());
        SHIELD.with_borrow_mut(|s| (s.engine, s.on) = (Some(Engine::new_with_filter_set(set)), true));
        assert!(blocks(1, "https://ads.example.com/x.js", "https://news.example.org/", "script"));
        assert!(!blocks(1, "https://news.example.org/a.js", "https://news.example.org/", "script"));
        assert!(!blocks(1, "https://ads.example.com/x.js", "https://open.spotify.com/", "script"));
        assert!(!blocks(2, "https://ads.example.com/", "https://ads.example.com/", "document"));
        assert_eq!(count(1), 1);
    }
}
#[cfg(test)]
mod real {
    use super::*;
    /// Downloads the real lists, so only when asked: `cargo test real_lists -- --ignored`.
    #[test]
    #[ignore]
    fn real_lists_keep_known_ads_out() {
        let dir = std::env::temp_dir().join("bowerbird-lists-test");
        let t = std::time::Instant::now();
        let e = read(dir.clone(), true).expect("no lists");
        println!("first read {:?}", t.elapsed());
        let t = std::time::Instant::now();
        assert!(read(dir.clone(), false).is_some());
        println!("from the kept copy {:?}", t.elapsed());
        for f in ["easylist.txt", "easyprivacy.txt", "ready.bin"] {
            println!("{f}: {} KB", dir.join(f).metadata().unwrap().len() / 1024);
        }
        let blocked =
            |u: &str| e.check_network_request(&Request::new(u, "https://news.example.org/", "script", "get").unwrap()).should_block();
        assert!(blocked("https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js"));
        assert!(blocked("https://www.google-analytics.com/analytics.js"));
        assert!(!blocked("https://news.example.org/app.js"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
