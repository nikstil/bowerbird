//! Which websites remember you in Firefox. It's only read when you ask for it, and it stays in the memory of this computer.
use super::book::*;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
};

/// What a website keeps with you to know you again. Its value is never shown, printed or saved by the app.
#[derive(Clone, PartialEq)]
pub struct Cookie {
    pub name: String,
    pub value: String,
    /// The website. With a dot in front it counts for everything below it too.
    pub host: String,
    pub path: String,
    /// In seconds since 1970.
    pub until: i64,
    pub seen: i64,
    pub secure: bool,
    /// The page itself can't read it.
    pub hidden: bool,
    pub from: Asks,
}
/// Whether it's sent along when another website asks for something.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Asks {
    Any,
    Links,
    Own,
}
impl std::fmt::Debug for Cookie {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "{} at {}{}", self.name, self.host, self.path)
    }
}

/// Browsers that keep things the way Firefox does.
const KIN: [(&str, &str, &str); 6] = [
    ("Firefox", "APPDATA", "Mozilla/Firefox"),
    ("Firefox", "LOCALAPPDATA", "Packages/Mozilla.Firefox_n80bbvh6b1yt2/LocalCache/Roaming/Mozilla/Firefox"),
    ("LibreWolf", "APPDATA", "librewolf"),
    ("Waterfox", "APPDATA", "Waterfox"),
    ("Zen", "APPDATA", "zen"),
    ("Floorp", "APPDATA", "Floorp"),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Home {
    pub name: &'static str,
    pub folder: PathBuf,
}
fn changed(folder: &Path) -> Option<std::time::SystemTime> {
    let last = |n: &str| std::fs::metadata(folder.join(n)).and_then(|m| m.modified()).ok();
    last("cookies.sqlite").max(last("cookies.sqlite-wal"))
}
/// The profiles in a folder of Firefox: those in the usual place, and those its list names.
fn profiles(root: &Path) -> Vec<PathBuf> {
    let mut l: Vec<PathBuf> = std::fs::read_dir(root.join("Profiles")).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default();
    let ini = std::fs::read_to_string(root.join("profiles.ini")).unwrap_or_default();
    for p in ini.lines().filter_map(|t| t.strip_prefix("Path=")).map(|p| root.join(p.trim())) {
        if !l.contains(&p) {
            l.push(p);
        }
    }
    l
}
/// The browser and the profile that were used last. from: a folder to look in instead, for tests.
pub fn find(from: Option<&Path>) -> Option<Home> {
    let roots: Vec<(&str, PathBuf)> = match from {
        Some(f) => vec![("Firefox", f.to_path_buf())],
        None => KIN.iter().filter_map(|k| Some((k.0, PathBuf::from(std::env::var_os(k.1)?).join(k.2)))).collect(),
    };
    let all = roots.into_iter().flat_map(|(name, r)| profiles(&r).into_iter().map(move |folder| Home { name, folder }));
    all.filter_map(|h| Some((changed(&h.folder)?, h))).max_by_key(|x| x.0).map(|x| x.1)
}
/// Everything websites keep in a profile and that still counts.
pub fn cookies(profile: &Path, now: i64) -> Option<Vec<Cookie>> {
    let b = Book::open(&profile.join("cookies.sqlite"), true)?;
    let t = b.table("moz_cookies")?;
    let at = |n: &str| t.column(n);
    let (name, value, host, path, until) = (at("name")?, at("value")?, at("host")?, at("path")?, at("expiry")?);
    let (part, seen, secure, hidden, from) = (at("originAttributes"), at("lastAccessed"), at("isSecure"), at("isHttpOnly"), at("sameSite"));
    let mut l = vec![];
    b.each(&t, |_, v| {
        let get = |i: Option<usize>| i.and_then(|i| v.get(i)).copied().unwrap_or(Val::None);
        // Those of a container, and those a website only has inside another one, belong there.
        if !get(part).text().is_empty() {
            return true;
        }
        // Newer versions count in thousandths of a second.
        let mut end = get(Some(until)).int();
        if end > 100_000_000_000 {
            end /= 1000;
        }
        let secure = get(secure).int() != 0;
        let c = Cookie {
            name: get(Some(name)).text().into(),
            value: get(Some(value)).text().into(),
            host: get(Some(host)).text().to_lowercase(),
            path: get(Some(path)).text().into(),
            until: end,
            seen: get(seen).int() / 1_000_000,
            secure,
            hidden: get(hidden).int() != 0,
            from: match get(from).int() {
                2 => Asks::Own,
                0 if secure => Asks::Any,
                _ => Asks::Links,
            },
        };
        if c.until > now && !c.host.is_empty() && !(c.name.is_empty() && c.value.is_empty()) {
            l.push(c);
        }
        true
    });
    Some(l)
}
/// The pictures of websites, as they stand on their tabs. sites: their names in the list.
pub fn icons(profile: &Path, sites: &[String]) -> Vec<Option<Arc<Vec<u8>>>> {
    let mut out = vec![None; sites.len()];
    let Some(b) = Book::open(&profile.join("favicons.sqlite"), false) else { return out };
    let (Some(pages), Some(both), Some(icons)) = (b.table("moz_pages_w_icons"), b.table("moz_icons_to_pages"), b.table("moz_icons")) else {
        return out;
    };
    let mut hosts: HashMap<String, Option<usize>> = HashMap::new();
    let mut of_page: HashMap<i64, usize> = HashMap::new();
    let Some(address) = pages.column("page_url") else { return out };
    b.each(&pages, |id, v| {
        let h = crate::web::host(v.get(address).map_or("", |v| v.text())).to_lowercase();
        let i = *hosts.entry(h).or_insert_with_key(|h| {
            let k = super::sites::key_of(h);
            sites.iter().position(|s| *s == k)
        });
        if let Some(i) = i {
            of_page.insert(id, i);
        }
        true
    });
    // How often each picture was on a page of the website.
    let mut count: HashMap<(usize, i64), usize> = HashMap::new();
    b.each(&both, |_, v| {
        if let [page, icon, ..] = v
            && let Some(i) = of_page.get(&page.int())
        {
            *count.entry((*i, icon.int())).or_default() += 1;
        }
        true
    });
    let (Some(wide), Some(data)) = (icons.column("width"), icons.column("data")) else { return out };
    for (i, o) in out.iter_mut().enumerate() {
        let mut l: Vec<(usize, i64)> = count.iter().filter(|c| c.0.0 == i).map(|c| (*c.1, c.0.1)).collect();
        l.sort_unstable_by(|a, b| b.cmp(a));
        *o = l
            .iter()
            .take(24)
            .filter_map(|(n, id)| {
                b.row(&icons, *id, |v| {
                    let w = v.get(wide)?.int();
                    let d = v.get(data)?.bytes();
                    // The one on most pages, unless it's too small to look good.
                    (d.starts_with(b"\x89PNG") && (16..=512).contains(&w)).then(|| ((w >= 48, *n, w), Arc::new(d.to_vec())))
                })?
            })
            .max_by_key(|x| x.0)
            .map(|x| x.1);
    }
    out
}
