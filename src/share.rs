//! What it takes to hand the app to other people: a page that says what's kept and what goes online, a report for a problem,
//! what happened at the last crash, new versions, a copy on a USB stick, installing, and looks and sounds as one file.
use crate::{app::*, boxes::Options, gfx::*, pages::*, sounds::Sound, ui::*};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::mpsc,
};

/// Where the project lives.
pub const PROJECT: &str = "https://github.com/nikstil/bowerbird";
const LATEST: &str = "https://api.github.com/repos/nikstil/bowerbird/releases/latest";
const VERSION: &str = env!("CARGO_PKG_VERSION");

/* ---------- Crashes ---------- */

/// From here on, whatever makes the app stop is written down in `data/crash.log`.
pub fn watch_for_crashes(data: &Path) {
    let log = data.join("crash.log");
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let what =
            info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned());
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        let when = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let entry = format!("Bowerbird {VERSION}, at {when}\n{}\nin {at}\n\n", what.unwrap_or_else(|| "No reason given.".into()));
        let _ = fs::create_dir_all(log.parent().unwrap_or(Path::new(".")));
        let mut all = fs::read_to_string(&log).unwrap_or_default() + &entry;
        // The last few are enough.
        while all.len() > 16_000 {
            match all.find("\n\n") {
                Some(i) if i + 2 < all.len() => all.drain(..i + 2),
                _ => break,
            };
        }
        let _ = fs::write(&log, all);
        before(info);
    }));
}
/// The last entry of the log: when, and what it said.
fn last_crash(log: &str) -> Option<(i64, String)> {
    let entry = log.trim_end().rsplit("\n\n").next()?;
    let first = entry.lines().next()?;
    let when = first.rsplit("at ").next()?.trim().parse().ok()?;
    Some((when, entry.lines().skip(1).collect::<Vec<_>>().join("\n")))
}
/// What kind of thing went wrong, for somebody who doesn't write programs.
fn in_plain_words(entry: &str) -> &'static str {
    let e = entry.to_lowercase();
    if e.contains("out of range") || e.contains("out of bounds") || e.contains("char boundary") {
        "It looked for something in a list or a text that wasn't there."
    } else if e.contains("memory") || e.contains("alloc") {
        "It ran out of memory."
    } else if e.contains("device") || e.contains("0x887a") {
        "The graphics card stopped answering, often after a driver update."
    } else if e.contains("unwrap") || e.contains("none` value") {
        "Something it counted on was missing."
    } else {
        "Something happened that the app didn't expect."
    }
}
/// Without your name, your computer's name and where your notes are.
pub fn nameless(text: &str, secrets: &[(String, &str)]) -> String {
    let mut out = text.replace('\\', "/");
    // The longest first, so a folder goes before the name inside it.
    let mut secrets: Vec<(String, &str)> = secrets.iter().filter(|s| s.0.len() > 2).map(|s| (s.0.replace('\\', "/"), s.1)).collect();
    secrets.sort_by_key(|s| std::cmp::Reverse(s.0.len()));
    for (secret, instead) in secrets {
        let mut from = 0;
        while let Some(i) = out.to_ascii_lowercase()[from..].find(&secret.to_ascii_lowercase()) {
            let at = from + i;
            out.replace_range(at..at + secret.len(), instead);
            from = at + instead.len();
        }
    }
    out
}

/* ---------- New versions ---------- */

#[derive(Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub url: String,
    pub size: u64,
}
fn numbers(v: &str) -> [u32; 3] {
    let mut n = [0; 3];
    for (i, part) in v.trim().trim_start_matches(['v', 'V']).split('.').take(3).enumerate() {
        n[i] = part.parse().unwrap_or(0);
    }
    n
}
/// The release in the project's answer, if it's newer than this one and comes from the project.
pub fn newer(answer: &str, than: &str) -> Option<Release> {
    let v: serde_json::Value = serde_json::from_str(answer).ok()?;
    let version = v["tag_name"].as_str()?.trim_start_matches(['v', 'V']).to_string();
    if numbers(&version) <= numbers(than) {
        return None;
    }
    let file = v["assets"].as_array()?.iter().find(|a| a["name"].as_str() == Some("Bowerbird.exe"))?;
    let url = file["browser_download_url"].as_str()?;
    if !url.starts_with(&format!("{PROJECT}/releases/download/")) {
        return None;
    }
    Some(Release { version, url: url.into(), size: file["size"].as_u64()? })
}

/* ---------- On a stick, and installed ---------- */

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    let mut n = 0;
    if from.is_file() {
        if let Some(p) = to.parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(from, to)?;
        return Ok(1);
    }
    for e in fs::read_dir(from)? {
        let e = e?;
        let name = e.file_name();
        if e.file_type()?.is_symlink() || [".git", ".trash", "node_modules"].iter().any(|s| name.eq_ignore_ascii_case(s)) {
            continue;
        }
        n += copy_tree(&e.path(), &to.join(name))?;
    }
    Ok(n)
}
/// What of the app's own folder goes on a stick. Not the websites' sign-ins, and not what's made again by itself.
const TAKEN: [&str; 5] = ["studio", "icons", "kerning.json", "blender", "sketches"];

/// A copy of the app that runs from where it is, with its settings, and your notes if they're to come.
pub fn to_stick(exe: &Path, data: &Path, notes: Option<&Path>, to: &Path) -> Result<u64, String> {
    let home = to.join("Bowerbird");
    let fail = |what: &str, e: std::io::Error| format!("{what} couldn't be copied: {e}");
    if notes.is_some_and(|n| home.starts_with(n)) || home.starts_with(data) {
        return Err("Choose a folder outside your notes and the app's own folder.".into());
    }
    let mut n = copy_tree(exe, &home.join("Bowerbird.exe")).map_err(|e| fail("The app", e))?;
    for name in TAKEN {
        let from = data.join(name);
        if from.exists() {
            n += copy_tree(&from, &home.join("data").join(name)).map_err(|e| fail("Its settings", e))?;
        }
    }
    let mut settings: serde_json::Value =
        fs::read(data.join("settings.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!({}));
    settings["vault"] = if notes.is_some() { "./Notes".into() } else { "".into() };
    settings["start_with_windows"] = false.into();
    fs::create_dir_all(home.join("data")).map_err(|e| fail("Its settings", e))?;
    fs::write(home.join("data/settings.json"), settings.to_string()).map_err(|e| fail("Its settings", e))?;
    if let Some(notes) = notes {
        n += copy_tree(notes, &home.join("Notes")).map_err(|e| fail("Your notes", e))?;
    }
    Ok(n)
}

pub struct Places {
    pub app: PathBuf,
    pub menu: PathBuf,
    /// The line Windows keeps for removing it. None in tests.
    pub key: Option<String>,
}
impl Places {
    pub fn usual() -> Option<Places> {
        let local = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
        let roaming = PathBuf::from(std::env::var_os("APPDATA")?);
        Some(Places {
            app: local.join("Programs").join("Bowerbird"),
            menu: roaming.join("Microsoft").join("Windows").join("Start Menu").join("Programs"),
            key: Some(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Bowerbird".into()),
        })
    }
    fn exe(&self) -> PathBuf {
        self.app.join("Bowerbird.exe")
    }
    fn link(&self) -> PathBuf {
        self.menu.join("Bowerbird.lnk")
    }
}
pub fn install(exe: &Path, p: &Places) -> Result<PathBuf, String> {
    let to = p.exe();
    if exe != to {
        fs::create_dir_all(&p.app).map_err(|e| format!("The folder couldn't be made: {e}"))?;
        fs::copy(exe, &to).map_err(|e| format!("It couldn't be copied. If Bowerbird is open, close it first. ({e})"))?;
    }
    fs::create_dir_all(&p.menu).map_err(|e| e.to_string())?;
    if !crate::win::make_shortcut(&p.link(), &to) {
        return Err("The Start menu shortcut couldn't be made.".into());
    }
    if let Some(key) = &p.key {
        let quoted = format!("\"{}\"", to.display());
        for (name, value) in [
            ("DisplayName", "Bowerbird".to_string()),
            ("DisplayVersion", VERSION.to_string()),
            ("InstallLocation", p.app.display().to_string()),
            ("DisplayIcon", to.display().to_string()),
            ("UninstallString", format!("{quoted} --uninstall")),
        ] {
            crate::win::set_registry(key, name, &value);
        }
    }
    Ok(to)
}
/// Takes away what installing added. Your settings stay, and so does the program that's running: the caller ends it first.
pub fn uninstall(p: &Places) {
    let _ = fs::remove_file(p.link());
    if let Some(key) = &p.key {
        crate::win::drop_registry(key);
    }
}
/// Deletes a file a moment from now, when whoever is running from it has ended.
fn delete_later(file: &Path) {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let _ = std::process::Command::new("cmd")
        .raw_arg(format!("/c ping -n 3 127.0.0.1 >nul & del /q \"{}\"", file.display()))
        .creation_flags(NO_WINDOW)
        .spawn();
}
/// What the program does when it's run to install or to remove itself. True if it was one of those.
pub fn setup(args: &[String]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let named = exe.file_stem().is_some_and(|s| s.to_string_lossy().to_lowercase().contains("setup"));
    let removing = args.iter().any(|a| a == "--uninstall");
    if !(removing || named || args.iter().any(|a| a == "--install")) {
        return false;
    }
    let Some(places) = Places::usual() else { return true };
    if removing {
        if crate::win::ask_box("Remove Bowerbird from this computer?\n\nYour notes and your settings stay where they are.", true) {
            uninstall(&places);
            crate::win::ask_box(
                &format!("Bowerbird is removed. Its settings are still in {}, which you can delete.", places.app.join("data").display()),
                false,
            );
            // Only now: the file can't go while this box holds the program open.
            delete_later(&places.exe());
        }
    } else if crate::win::ask_box(
        &format!("Install Bowerbird {VERSION} for you?\n\nIt goes in {} with a Start menu shortcut.", places.app.display()),
        true,
    ) {
        match install(&exe, &places) {
            Ok(to) => {
                let _ = std::process::Command::new(to).spawn();
            }
            Err(e) => {
                crate::win::ask_box(&e, false);
            }
        }
    }
    true
}

/* ---------- Looks and sounds as one file ---------- */

#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct Pack {
    /// Which version wrote it.
    pub bowerbird: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<crate::looks::Style>,
    /// The look's background picture, if it's one of your own: its name and what's in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<(String, Bytes)>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sounds: Option<crate::studio::bench::Set>,
}
/// A file inside the file. It's kept as text, a third of the size that a list of numbers takes. Both can be read.
pub struct Bytes(pub Vec<u8>);
impl serde::Serialize for Bytes {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&crate::command::base64(&self.0))
    }
}
impl<'de> serde::Deserialize<'de> for Bytes {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Bytes, D::Error> {
        struct Either;
        impl<'de> serde::de::Visitor<'de> for Either {
            type Value = Bytes;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a file as text or as numbers")
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Bytes, E> {
                crate::model::unbase64(s).map(Bytes).ok_or_else(|| E::custom("damaged"))
            }
            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut l: A) -> Result<Bytes, A::Error> {
                let mut b = vec![];
                while let Some(x) = l.next_element()? {
                    b.push(x);
                }
                Ok(Bytes(b))
            }
        }
        d.deserialize_any(Either)
    }
}
/// A name that's only a name: nothing in it that leads to another folder.
fn file_name(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c) && !c.is_control()).collect();
    let clean = clean.trim().trim_matches('.').trim();
    if clean.is_empty() { "Shared".into() } else { clean.chars().take(60).collect() }
}

impl App {
    fn secrets(&self) -> Vec<(String, &'static str)> {
        let var = |n: &str| std::env::var(n).unwrap_or_default();
        vec![
            (self.s.vault.clone(), "<notes>"),
            (self.data.to_string_lossy().into_owned(), "<data>"),
            (var("USERPROFILE"), "<home>"),
            (var("USERNAME"), "<name>"),
            (var("COMPUTERNAME"), "<computer>"),
        ]
    }
    pub fn pack(&mut self, name: &str) -> Pack {
        let mut look = self.s.style.clone();
        look.name = name.to_string();
        let back = Path::new(&look.back);
        let picture = (!look.back.is_empty() && !look.back.starts_with("paint "))
            .then(|| {
                let file = if back.is_absolute() { back.to_path_buf() } else { self.v.full(&look.back) };
                let bytes = fs::read(&file).ok().filter(|b| b.len() < 30_000_000)?;
                Some((file_name(&file.file_name()?.to_string_lossy()), Bytes(bytes)))
            })
            .flatten();
        // Where your picture lies is nobody else's business.
        if !look.back.starts_with("paint ") {
            look.back = String::new();
        }
        Pack { bowerbird: VERSION.into(), look: Some(look), picture, sounds: self.bench.any_changed().then(|| self.bench.portable(name)) }
    }
    pub fn share_pack(&mut self) {
        let Some(dir) = self.os.choose("Where should the file go?", true, &[], false, None).pop() else { return };
        let name = file_name(&if self.s.style.name.is_empty() { "My look".to_string() } else { self.s.style.name.clone() });
        let pack = self.pack(&name);
        self.s.add("pack");
        let to = Path::new(&dir).join(format!("{name}.bowerpack"));
        match serde_json::to_vec(&pack).map_err(std::io::Error::from).and_then(|b| fs::write(&to, b)) {
            Ok(()) => {
                self.sound(Sound::Saved);
                self.toasts.plain(format!("Saved {name}.bowerpack. Whoever drops it on Bowerbird gets your look and sounds."));
                self.os.reveal(&to);
            }
            Err(e) => self.toasts.problem(format!("The file can't be written: {e}")),
        }
    }
    pub fn open_pack(&mut self, path: &str) {
        let Some(pack) = fs::read(path).ok().filter(|b| b.len() < 120_000_000).and_then(|b| serde_json::from_slice::<Pack>(&b).ok()) else {
            return self.toasts.problem("That file isn't a Bowerbird look, or it's damaged.");
        };
        if pack.look.is_none() && pack.sounds.is_none() {
            return self.toasts.problem("There's nothing in that file.");
        }
        let what = match (&pack.look, &pack.sounds) {
            (Some(_), Some(_)) => "look and sounds",
            (Some(_), None) => "look",
            _ => "sounds",
        };
        let pack = std::cell::RefCell::new(Some(pack));
        self.ask_sure(
            &format!("Use this {what}?"),
            match what {
                "look" => "Your own look is kept in the Look studio.",
                "sounds" => "It can be undone in the Sound studio.",
                _ => "Your own look is kept in the Look studio, and the sounds can be undone in the Sound studio.",
            },
            move |a| {
                if let Some(p) = pack.borrow_mut().take() {
                    a.wear_pack(p);
                }
            },
        );
    }
    fn wear_pack(&mut self, pack: Pack) {
        if let Some(mut look) = pack.look {
            let mine = crate::looks::Style { name: "My look before".into(), ..self.s.style.clone() };
            self.s.styles.retain(|l| l.name != mine.name);
            self.s.styles.insert(0, mine);
            if let Some((name, bytes)) = pack.picture {
                let dir = self.data.join("shared");
                let to = dir.join(file_name(&name));
                if fs::create_dir_all(&dir).and_then(|_| fs::write(&to, bytes.0)).is_ok() {
                    look.back = to.to_string_lossy().into_owned();
                }
            } else if !look.back.starts_with("paint ") {
                look.back = String::new();
            }
            self.take_look(look);
        }
        if let Some(set) = pack.sounds {
            let name = file_name(&set.name);
            self.bench.take(set, &name);
        }
        self.s.dirty = true;
        self.sound(Sound::Saved);
    }

    /* ---------- Problems ---------- */

    /// What a report says. Nothing in it names you, your computer or your notes.
    pub fn report(&mut self) -> String {
        let build = crate::win::registry(false, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuild").unwrap_or_default();
        let screen = self.os.screen();
        let crash = fs::read_to_string(self.data.join("crash.log")).ok().and_then(|l| last_crash(&l)).map(|c| c.1);
        let text = format!(
            "**What happened**\n\n\n**What you did just before**\n\n\n**About this computer**\n- Bowerbird {VERSION}\n- Windows build {build}\n- Screen {}x{} at {:.0}%\n- {} notes\n\n**Last crash**\n```\n{}\n```\n",
            screen.all[2],
            screen.all[3],
            screen.dpi * if screen.dpi > 8.0 { 100.0 / 96.0 } else { 100.0 },
            self.v.files.len(),
            crash.as_deref().unwrap_or("none")
        );
        nameless(&text, &self.secrets())
    }
    pub fn open_report(&mut self) {
        let text = self.report();
        self.open(Leaf {
            name: "report",
            title: "Report a problem",
            sections: vec![
                ("This is what goes in it".into(), text.replace("**", "").replace("```\n", "")),
                (
                    "Nothing is sent from here".into(),
                    "Copy it, or open the report page with it filled in. You read it, add what happened, and send it yourself.".into(),
                ),
            ],
            buttons: vec![("copy", "Copy", 1), ("external-link", "Open the report page", 2)],
            body: Default::default(),
        });
    }
    pub fn open_crash(&mut self) {
        let log = fs::read_to_string(self.data.join("crash.log")).unwrap_or_default();
        let sections = match last_crash(&log) {
            Some((when, entry)) => {
                let (y, m, d) = crate::base::civil(when);
                vec![
                    (
                        format!("The last time was {d} {} {y}", crate::base::MONTHS[(m as usize).saturating_sub(1).min(11)]),
                        in_plain_words(&entry).into(),
                    ),
                    ("What it wrote down".into(), entry),
                    ("Your notes".into(), "Each change is written the moment you make it, so nothing you saved is lost.".into()),
                ]
            }
            None => vec![("Nothing to tell".into(), "The app hasn't stopped unexpectedly.".into())],
        };
        self.open(Leaf {
            name: "crash",
            title: "What went wrong",
            sections,
            buttons: vec![("message-circle-more", "Report it", 3)],
            body: Default::default(),
        });
    }
    pub fn open_privacy(&mut self) {
        let said = |a: &str, b: &str| (a.to_string(), b.to_string());
        self.open(Leaf {
            name: "privacy",
            title: "Privacy",
            sections: vec![
                said(
                    "Kept on this computer",
                    "Your settings, tiles, trophies, older versions of notes, small copies of pictures and the words found in your PDFs are in the data folder beside the program. Websites you sign in to inside the app are remembered in data\\web, including any you chose to bring over from Firefox. Your notes stay in their own folder.",
                ),
                said(
                    "Goes online by itself",
                    "The lists of ads to block, from easylist.to, once a week. Settings > Websites turns that off. New versions, only if you switch that on in Settings > About.",
                ),
                said(
                    "Goes online when you use it",
                    "Web pages, searches and players talk to their own sites, as in any browser. An answer card (Ctrl + Enter) sends your question to Google, and Translate on a snip sends the words it read. The pages are drawn by Microsoft's WebView2, which checks addresses with Microsoft SmartScreen.",
                ),
                said(
                    "Stays on this computer",
                    "Reading words in pictures and PDFs, and voice commands, are done by Windows here. Send to phone offers one file on your home network, only while its code is on the screen.",
                ),
                said("Never", "No account, no statistics, no ads of its own, and nobody is told what you write."),
            ],
            buttons: vec![("folder-open", "Show what's kept", 4)],
            body: Default::default(),
        });
    }
    /// Once at the start, and now and then: was there a crash, is there a new version.
    pub fn tend_share(&mut self) {
        if std::mem::replace(&mut self.shared_told, true) || !self.os.real {
            return;
        }
        let crashed = fs::read_to_string(self.data.join("crash.log")).ok().and_then(|l| last_crash(&l)).map(|c| c.0);
        if let Some(when) = crashed.filter(|w| *w > self.s.crash_seen) {
            self.s.crash_seen = when;
            self.s.dirty = true;
            self.toasts.with("info", "Bowerbird stopped unexpectedly last time. Press here to see why.", act(|a| a.open_crash()));
        }
        if self.s.updates {
            self.look_for_update(false);
        }
    }
    /// Asks the project whether there's a newer version. `say`: also tell you when there isn't.
    pub fn look_for_update(&mut self, say: bool) {
        if !self.os.real {
            return;
        }
        let file = self.data.join("updates").join("latest.json");
        let now = self.now;
        let (tell, door) = mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = fs::create_dir_all(file.parent().unwrap_or(Path::new(".")));
            let _ = fs::remove_file(&file);
            let got = crate::shield::download(&format!("{LATEST}?t={now}"), &file);
            let found = got.then(|| fs::read_to_string(&file).ok()).flatten().and_then(|a| newer(&a, VERSION));
            let _ = tell.send(found);
            wake();
        });
        self.busy_with.push(Box::new(move |a| {
            match door.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(Some(r)) => {
                    let text = format!("Bowerbird {} is out. Press here to install it.", r.version);
                    let r = std::rc::Rc::new(r);
                    a.toasts.with(
                        "download",
                        text,
                        act(move |a| {
                            let r = r.clone();
                            a.ask_sure(
                                &format!("Install version {}?", r.version),
                                "It's fetched from the project, put in place of this one, and the app starts again.",
                                move |a| a.install_update(&r),
                            );
                        }),
                    );
                }
                _ if say => a.toasts.plain("Nothing newer was found."),
                _ => {}
            }
            false
        }));
    }
    fn install_update(&mut self, r: &Release) {
        let Ok(exe) = std::env::current_exe() else { return };
        let fresh = self.data.join("updates").join("Bowerbird.exe");
        let (url, size, to) = (r.url.clone(), r.size, fresh.clone());
        let (tell, door) = mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = fs::remove_file(&to);
            // Whole, and a program.
            let good = crate::shield::download(&url, &to)
                && fs::metadata(&to).is_ok_and(|m| m.len() == size)
                && fs::read(&to).is_ok_and(|b| b.starts_with(b"MZ"));
            let _ = tell.send(good);
            wake();
        });
        self.toasts.plain("Fetching the new version…");
        self.busy_with.push(Box::new(move |a| {
            match door.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(true) => {
                    // The running program can be renamed, but not written over.
                    let old = exe.with_file_name("Bowerbird (before the update).exe");
                    let _ = fs::remove_file(&old);
                    let put = fs::rename(&exe, &old).and_then(|_| match fs::copy(&fresh, &exe) {
                        Ok(_) => Ok(()),
                        Err(e) => {
                            let _ = fs::rename(&old, &exe);
                            Err(e)
                        }
                    });
                    match put {
                        Ok(()) => a.asks.push("restart"),
                        Err(e) => a.toasts.problem(format!("The new version couldn't be put in place: {e}")),
                    }
                }
                _ => a.toasts.problem("The download didn't arrive whole. Nothing was changed."),
            }
            false
        }));
    }

    /* ---------- On a stick ---------- */

    pub fn choose_stick(&mut self) {
        let at = self.ui.spot(self.ui.focus).map_or(r(self.g.w / 2.0, self.g.h / 2.0, 1.0, 1.0), |s| s.r);
        let mut o = Options::new("Put Bowerbird on a drive", at);
        o.add("file-text", "With my notes", |a| a.put_on_drive(true));
        o.add("settings", "Only the app and settings", |a| a.put_on_drive(false));
        self.open(o);
    }
    fn put_on_drive(&mut self, notes: bool) {
        let Some(dir) = self.os.choose("Which drive or folder?", true, &[], false, None).pop() else { return };
        let Ok(exe) = std::env::current_exe() else { return };
        let _ = self.s.save();
        crate::later::settle(None);
        let data = std::path::absolute(&self.data).unwrap_or_else(|_| self.data.clone());
        let vault = notes.then(|| self.v.full(""));
        let (tell, door) = mpsc::channel();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            let _ = tell.send(to_stick(&exe, &data, vault.as_deref(), Path::new(&dir)));
            wake();
        });
        self.toasts.plain("Copying. You can carry on meanwhile.");
        self.busy_with.push(Box::new(move |a| {
            match door.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(Ok(n)) => {
                    a.sound(Sound::Saved);
                    a.toasts.plain(format!("Done: {n} files, in a folder called Bowerbird. Website sign-ins stay here."));
                }
                Ok(Err(e)) => a.toasts.problem(e),
                Err(_) => a.toasts.problem("The copy stopped."),
            }
            false
        }));
    }
    pub fn install_here(&mut self) {
        let (Some(places), Ok(exe)) = (Places::usual(), std::env::current_exe()) else { return };
        if !self.os.real {
            return;
        }
        let text = format!("A copy goes in {} with a Start menu shortcut. It starts fresh, with its own settings.", places.app.display());
        self.ask_sure("Install Bowerbird?", &text, move |a| match Places::usual().map(|p| install(&exe, &p)) {
            Some(Ok(_)) => {
                a.sound(Sound::Saved);
                a.toasts.plain("Installed. It's in the Start menu.");
            }
            Some(Err(e)) => a.toasts.problem(e),
            None => {}
        });
    }
}

/* ---------- A page of text ---------- */

/// A page that only says something, with a button or two.
pub struct Leaf {
    name: &'static str,
    title: &'static str,
    sections: Vec<(String, String)>,
    buttons: Vec<(&'static str, &'static str, u32)>,
    body: Body,
}
impl View for Leaf {
    fn name(&self) -> &'static str {
        self.name
    }
    fn state(&self) -> String {
        self.sections.iter().map(|s| format!("{}: {}", s.0, s.1)).collect::<Vec<_>>().join(" | ")
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 120.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let buttons = self.buttons.iter().map(|b| (Some(b.0), b.1.to_string(), Act::Tell(b.2))).collect();
        let y = a.page_head(self.title, "", buttons);
        a.ui.fallback = id((self.name, 0usize));
        let wide = (w - edge * 2.0).min(a.m(720.0, 1180.0));
        let (head, text) = (font(a.m(15.0, 21.0)).weight(600), font(a.m(13.0, 17.0)).height(1.45).lines(60));
        self.body.follow(a, h - y);
        let pad = a.m(16.0, 24.0);
        let gap = 12.0 * u;
        let set: Vec<_> =
            self.sections.iter().map(|s| (a.g.words(&s.0, head, wide - pad * 2.0), a.g.words(&s.1, text, wide - pad * 2.0))).collect();
        let all: f32 = set.iter().map(|(t, b)| t.h + b.h + pad * 2.0 + 6.0 * u + gap).sum::<f32>() + 80.0 * u;
        let at = self.body.scroll.step(&mut a.ui, all - (h - y));
        self.body.begin(a, y);
        let mut ly = 6.0 * u;
        for (i, (title, body)) in set.iter().enumerate() {
            let high = title.h + body.h + pad * 2.0 + 6.0 * u;
            let b = r(edge, y + ly - at, wide, high);
            let key = id((self.name, i));
            self.body.at(key, ly, ly + high);
            a.ui.row = 10 + i as u32;
            a.ui.put(&a.g, key, b, Act::None);
            if b.bottom() > y - 20.0 * u && b.y < h {
                a.g.glass(b, 16.0 * u, GLASS, 0.12);
                a.g.say(title, b.x + pad, b.y + pad, white(1.0));
                a.g.say(body, b.x + pad, b.y + pad + title.h + 6.0 * u, white(0.86));
                a.ring(key, b, 16.0 * u);
            }
            ly += high + gap;
        }
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            1 => {
                let text = a.report();
                a.copy_text(&text, "the report");
            }
            2 => {
                let text = a.report();
                a.sound(Sound::Open);
                let some: String = text.chars().take(3000).collect();
                a.open_outside(&format!("{PROJECT}/issues/new?body={}", crate::open::encode(&some)));
            }
            3 => a.open_report(),
            4 => {
                let p = std::path::absolute(&a.data).unwrap_or(a.data.clone());
                a.open_outside(&p.to_string_lossy());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn room(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bb share {name} {}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }
    #[test]
    fn a_crash_is_written_down() {
        let d = room("crash");
        watch_for_crashes(&d);
        let _ = std::panic::catch_unwind(|| panic!("on purpose"));
        let _ = std::panic::take_hook();
        let (_, entry) = last_crash(&fs::read_to_string(d.join("crash.log")).unwrap()).unwrap();
        assert!(entry.starts_with("on purpose") && entry.contains("share.rs"), "{entry}");
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn names_are_taken_out() {
        let secrets = vec![("Sam".to_string(), "<name>"), (r"C:\Users\Sam".to_string(), "<home>"), (String::new(), "<notes>")];
        assert_eq!(nameless(r"at c:\users\sam\x.rs, hi SAM", &secrets), "at <home>/x.rs, hi <name>");
    }
    #[test]
    fn the_last_crash_is_read_back() {
        let log = "Bowerbird 3.3, at 100\nfirst\nin a.rs:1\n\nBowerbird 3.3, at 200\nindex out of bounds\nin b.rs:2\n\n";
        let (when, entry) = last_crash(log).unwrap();
        assert_eq!((when, entry.as_str()), (200, "index out of bounds\nin b.rs:2"));
        assert!(in_plain_words(&entry).contains("list"));
        assert!(last_crash("").is_none());
    }
    #[test]
    fn only_a_newer_release_from_the_project() {
        let answer = |tag: &str, url: &str| {
            format!(r#"{{"tag_name":"{tag}","assets":[{{"name":"Bowerbird.exe","size":5,"browser_download_url":"{url}"}}]}}"#)
        };
        let own = format!("{PROJECT}/releases/download/v3.4/Bowerbird.exe");
        assert_eq!(newer(&answer("v3.4", &own), "3.3.0").unwrap().version, "3.4");
        assert!(newer(&answer("v3.3", &own), "3.3.0").is_none());
        assert!(newer(&answer("v3.10", &own), "3.9.0").is_some());
        assert!(newer(&answer("v9.0", "https://elsewhere.example/Bowerbird.exe"), "3.3.0").is_none());
        assert!(newer(r#"{"message":"Not Found"}"#, "3.3.0").is_none());
    }
    #[test]
    fn a_stick_takes_settings_and_notes_but_no_sign_ins() {
        let d = room("stick");
        for (name, text) in [
            ("app.exe", "MZ"),
            ("data/settings.json", r#"{"vault":"C:/n","x":1}"#),
            ("data/web/cookies", "no"),
            ("data/studio/now.json", "{}"),
            ("notes/a.md", "a"),
            ("notes/.trash/b.md", "b"),
        ] {
            let p = d.join(name);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        to_stick(&d.join("app.exe"), &d.join("data"), Some(&d.join("notes")), &d.join("usb")).unwrap();
        let home = d.join("usb/Bowerbird");
        assert!(home.join("Bowerbird.exe").exists() && home.join("Notes/a.md").exists() && home.join("data/studio/now.json").exists());
        assert!(!home.join("data/web").exists() && !home.join("Notes/.trash").exists());
        let s: serde_json::Value = serde_json::from_slice(&fs::read(home.join("data/settings.json")).unwrap()).unwrap();
        assert_eq!((s["vault"].as_str(), s["x"].as_i64()), (Some("./Notes"), Some(1)));
        assert!(to_stick(&d.join("app.exe"), &d.join("data"), Some(&d.join("notes")), &d.join("notes")).is_err());
        let _ = fs::remove_dir_all(&d);
    }
    #[test]
    fn installing_and_removing_in_a_folder_of_its_own() {
        let d = room("install");
        fs::write(d.join("x.exe"), "MZ").unwrap();
        let p = Places { app: d.join("app"), menu: d.join("menu"), key: None };
        let to = install(&d.join("x.exe"), &p).unwrap();
        assert!(to.exists() && d.join("menu/Bowerbird.lnk").exists());
        // Compared as files: a folder can have a second, short name, such as RUNNER~1.
        let leads = crate::win::shortcut(&d.join("menu/Bowerbird.lnk").to_string_lossy()).unwrap().0;
        assert_eq!(fs::canonicalize(leads).unwrap(), fs::canonicalize(&to).unwrap());
        uninstall(&p);
        assert!(!d.join("menu/Bowerbird.lnk").exists() && to.exists(), "the program itself goes afterwards");
        let _ = fs::remove_dir_all(&d);
    }
}
