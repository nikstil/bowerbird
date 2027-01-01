//! Web pages inside the app. Edge's engine draws them in a window of their own on top of ours. It only starts when you open a page, and
//! stops a while after you've left it.
use crate::app::Event;
use crate::{
    app::*,
    base::*,
    gfx::*,
    pics::*,
    playing::{Heard, Whose},
    sounds::Sound,
    things::{Sort as Of, Thing},
    ui::*,
    vault::*,
    window::{self, Got},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{Input::KeyboardAndMouse::*, Shell::SHCreateMemStream},
    },
    core::{BOOL, Error, HSTRING, Interface, PCWSTR, PWSTR, Result},
};

/// What a page tells the app. It can do that at any moment, so it goes in the same queue as what Windows says.
pub enum Says {
    Ready(Result<ICoreWebView2Environment>),
    Made(u32, Result<ICoreWebView2Controller>),
    Began(u32),
    There(u32),
    Done(u32, Option<&'static str>),
    Name(u32, String),
    At(u32, String),
    Back(u32, bool, bool),
    Tells(u32, String),
    Opens(u32, String),
    Google(u32),
    /// Ctrl+P was pressed in a page.
    Pop(u32),
    /// A key of the Browser was pressed in a page: t, w, a tab, or k.
    Key(u32, char),
    /// What was selected in a page, to keep.
    Clip(u32, String),
    Whole(u32, bool),
    Plays(u32, bool),
    Died(u32, bool),
    Still(u32, Vec<u8>),
    Icon(u32, Vec<u8>),
    /// The page nobody sees, for the accounts.
    Hand(Result<ICoreWebView2Controller>),
    Jar(crate::accounts::jar::Did),
}
pub fn say(s: Says) {
    window::tell(Got::Web(s));
}

pub struct Tab {
    n: u32,
    id: String,
    /// Its first address.
    want: String,
    own: Option<(String, PathBuf)>,
    pdf: bool,
    name: String,
    at: String,
    control: Option<ICoreWebView2Controller>,
    view: Option<ICoreWebView2>,
    /// There's something to see.
    there: bool,
    /// When it may show.
    from: f64,
    wrong: Option<&'static str>,
    busy: bool,
    back: bool,
    forward: bool,
    whole: bool,
    plays: bool,
    shown: bool,
    place: (i32, i32, i32, i32),
    /// When you left it, and whether it sleeps since.
    left: Option<f64>,
    asleep: bool,
    /// A picture that takes its place while something else is on top of it.
    still: Option<Src>,
    asked: Option<f64>,
    begun: f64,
    /// What it plays.
    media: Option<Heard>,
    /// Only its film is shown, small or on the page of the player.
    solo: bool,
    /// How large you had made the page.
    zoom: f64,
    /// You didn't open it: it's only there for what it says, on the answer card.
    behind: bool,
    /// It floats in a window of its own.
    out: Option<Out>,
    /// The window it's in right now, when that isn't the app's.
    inside: isize,
}
/// Where a floating page lies.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Out {
    /// The window it's in. 0: not made yet.
    pub window: isize,
    /// Its place in that window.
    pub at: (i32, i32, i32, i32),
    /// Only its film.
    pub film: bool,
    /// How large things are drawn on the screen that window is on.
    pub dpi: f32,
}
#[derive(Default)]
pub struct Web {
    env: Option<ICoreWebView2Environment>,
    starting: bool,
    tabs: Vec<Tab>,
    count: u32,
    /// The page that's on the screen now, whether something is on top of it, and its place.
    front: Option<(u32, bool, R)>,
    /// The page whose film is shown somewhere else in the app.
    pub small: Option<(u32, bool, R)>,
    /// A page was closed, or something in it changed.
    pub news: bool,
    focused: bool,
    last: Option<u32>,
    stills: u64,
    /// What websites remember.
    pub jar: crate::accounts::jar::Jar,
}
impl Web {
    fn tab(&mut self, n: u32) -> Option<&mut Tab> {
        self.tabs.iter_mut().find(|t| t.n == n)
    }
    pub fn shows(&self) -> bool {
        self.tabs.iter().any(|t| t.shown)
    }
    /// Whether a whole page covers the window.
    pub fn covers(&self) -> bool {
        self.tabs.iter().any(|t| t.shown && !t.solo && t.out.is_none())
    }
    /// Takes a page out of the app: it goes on in a floating window.
    pub fn take_out(&mut self, n: u32) {
        if let Some(x) = self.tab(n) {
            (x.out, x.left, x.still, x.asked) = (Some(Out::default()), None, None, None);
        }
    }
    pub fn bring_in(&mut self, n: u32) {
        if let Some(x) = self.tab(n) {
            x.out = None;
        }
    }
    /// The floating window a page is in, and where.
    pub fn lend(&mut self, n: u32, to: Out) {
        if let Some(x) = self.tab(n)
            && x.out.is_some()
        {
            x.out = Some(to);
        }
    }
    pub fn there(&self, n: u32) -> bool {
        self.tabs.iter().any(|t| t.n == n)
    }
    /// The name of what's on a page: what it plays, or its own.
    pub fn title(&self, n: u32) -> Option<String> {
        let t = self.tabs.iter().find(|t| t.n == n)?;
        Some(t.media.as_ref().map(|m| m.title.clone()).filter(|x| !x.is_empty()).unwrap_or_else(|| t.name.clone()))
    }
    pub fn sounding(&self, n: u32) -> bool {
        self.tabs.iter().any(|t| t.n == n && t.media.as_ref().is_some_and(|m| m.on))
    }
    pub fn can_go_back(&self, n: u32) -> bool {
        self.tabs.iter().any(|t| t.n == n && t.back)
    }
    pub fn go_back(&self, n: u32) {
        if let Some(v) = self.tabs.iter().find(|t| t.n == n).and_then(|t| t.view.as_ref()) {
            unsafe {
                let _ = v.GoBack();
            }
        }
    }
    pub fn reload(&mut self, n: u32) {
        if let Some(x) = self.tab(n) {
            x.wrong = None;
            if let Some(v) = &x.view {
                unsafe {
                    let _ = v.Reload();
                }
            }
        }
    }
    /// The address of a page, and the shape of the film on it, if it has one.
    pub fn playing_on(&self, n: u32) -> (String, Option<f32>) {
        let Some(t) = self.tabs.iter().find(|t| t.n == n) else { return Default::default() };
        let address = if t.at.is_empty() { t.want.clone() } else { t.at.clone() };
        let film = t.media.as_ref().map(|m| m.film).filter(|f| *f > 0.0).or_else(|| {
            // A video that hasn't started to play yet is one all the same.
            let youtube = host(&address).ends_with("youtube.com");
            (youtube && (address.contains("/watch") || address.contains("/shorts/"))).then_some(16.0 / 9.0)
        });
        (address, film.map(|f| f.within(0.4, 3.0)))
    }
    /// Moves floating pages into their windows and back, and keeps them where they belong there. main: the app's window.
    pub fn tend_floats(&mut self, main: HWND) {
        for x in &mut self.tabs {
            let Some(c) = x.control.clone() else { continue };
            let Some(out) = x.out else {
                if x.inside != 0 {
                    // Back home, out of sight until you open it.
                    unsafe {
                        let _ = c.SetIsVisible(false);
                        let _ = c.SetParentWindow(main);
                        if x.solo {
                            x.solo = false;
                            let _ = c.SetZoomFactor(x.zoom);
                            if let Some(v) = &x.view {
                                let _ = v.PostWebMessageAsString(&HSTRING::from("media solo off"));
                            }
                        }
                    }
                    (x.inside, x.shown, x.place) = (0, false, (0, 0, 0, 0));
                }
                continue;
            };
            if out.window == 0 {
                continue;
            }
            unsafe {
                if x.inside != out.window {
                    if c.SetParentWindow(HWND(out.window as *mut _)).is_err() {
                        continue;
                    }
                    (x.inside, x.place) = (out.window, (0, 0, 0, 0));
                }
                if x.asleep {
                    x.asleep = false;
                    if let Some(v) = x.view.as_ref().and_then(|v| v.cast::<ICoreWebView2_3>().ok()) {
                        let _ = v.Resume();
                    }
                }
                if let Some(v) = x.view.as_ref().and_then(|v| v.cast::<ICoreWebView2_19>().ok()) {
                    let _ = v.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
                }
                // Only its film: said once the page is there to hear it.
                let film = out.film && x.there;
                if film != x.solo {
                    if film {
                        let _ = c.ZoomFactor(&mut x.zoom);
                    }
                    x.solo = film;
                    x.place = (0, 0, 0, 0);
                    if let Some(v) = &x.view {
                        let _ = v.PostWebMessageAsString(&HSTRING::from(if film { "media solo on" } else { "media solo off" }));
                    }
                    if !film {
                        let _ = c.SetZoomFactor(x.zoom);
                    }
                }
                if x.place != out.at {
                    let p = out.at;
                    let to = RECT { left: p.0, top: p.1, right: p.2, bottom: p.3 };
                    if x.solo {
                        // A small film is a large page seen from far away, so the website doesn't rearrange itself.
                        let zoom = ((p.2 - p.0) as f64 / out.dpi.max(0.5) as f64 / 1000.0).within(0.25, 1.0);
                        let _ = c.SetBoundsAndZoomFactor(to, zoom);
                    } else {
                        let _ = c.SetBounds(to);
                    }
                    x.place = p;
                }
                let show = x.there || x.wrong.is_some();
                if show != x.shown {
                    x.shown = show;
                    let _ = c.SetIsVisible(show);
                }
            }
        }
    }
    pub fn media(&mut self, n: u32) -> Option<&mut Heard> {
        self.tab(n)?.media.as_mut()
    }
    pub fn medias(&self) -> impl Iterator<Item = &Heard> {
        self.tabs.iter().filter_map(|t| t.media.as_ref())
    }
    /// Whether the film of a page can be seen now, and the picture that takes its place.
    pub fn solo_of(&self, n: u32) -> (bool, Option<Src>) {
        self.tabs
            .iter()
            .find(|t| t.n == n && t.out.is_none())
            .map_or((false, None), |t| (t.shown && t.solo, t.still.clone().filter(|_| t.solo)))
    }
    pub fn is_out(&self, n: u32) -> bool {
        self.tabs.iter().any(|t| t.n == n && t.out.is_some())
    }
    pub fn tile_of(&self, n: u32) -> Option<String> {
        self.tabs.iter().find(|t| t.n == n).map(|t| t.id.clone())
    }
    /// Tells a page what to do with what it plays. One that was asleep wakes up first.
    pub fn play(&mut self, n: u32, what: &str) {
        if let Some(x) = self.tab(n)
            && x.asleep
        {
            x.asleep = false;
            unsafe {
                if let Some(v) = x.view.as_ref().and_then(|v| v.cast::<ICoreWebView2_3>().ok()) {
                    let _ = v.Resume();
                }
            }
        }
        self.send(n, &format!("media {what}"));
    }
    /// When the window comes back to the front, the page gets the keys again.
    pub fn refocus(&mut self) {
        self.focused = false;
    }
    /// Pages that still play something while you're in the menu.
    pub fn playing(&self) -> Option<(u32, String)> {
        self.tabs.iter().find(|t| t.plays && t.media.is_none() && t.left.is_some()).map(|t| (t.n, t.name.clone()))
    }
    pub fn stop(&mut self, n: u32) {
        self.news = true;
        if let Some(i) = self.tabs.iter().position(|t| t.n == n) {
            let t = self.tabs.remove(i);
            crate::shield::gone(n);
            if let Some(c) = t.control {
                unsafe {
                    let _ = c.Close();
                }
            }
        }
        self.rest();
    }
    /// Without a page the engine isn't needed.
    pub fn rest(&mut self) {
        if self.tabs.is_empty() && !self.jar.on() {
            self.env = None;
        }
    }
    /// Loads the pages of some websites again, so they show who you are now. Says whether one of them is open.
    pub fn sign_in(&self, theirs: impl Fn(&str) -> bool) -> bool {
        let mut open = false;
        for t in self.tabs.iter().filter(|t| theirs(host(&t.want)) || theirs(host(&t.at))) {
            if let Some(v) = &t.view {
                // You may still be on the page where you tried to sign in.
                let door = ["accounts.", "login.", "signin.", "auth."].iter().any(|d| host(&t.at).starts_with(d));
                unsafe {
                    let _ = if door || t.at.is_empty() { v.Navigate(&HSTRING::from(t.want.as_str())) } else { v.Reload() };
                }
                open |= t.left.is_none();
            }
        }
        open
    }
    /// For tests: which pages there are.
    pub fn about(&self) -> String {
        self.tabs
            .iter()
            .map(|t| {
                let how = [
                    (t.behind, "behind the card"),
                    (t.out.is_some() && t.inside != 0, "floating"),
                    (t.out.is_some() && t.inside == 0, "floating, not moved yet"),
                    (t.shown, "shown"),
                    (t.asleep, "asleep"),
                    (t.busy, "busy"),
                    (t.control.is_none(), "not made"),
                ];
                let how: Vec<&str> = how.iter().filter(|h| h.0).map(|h| h.1).collect();
                let kept = crate::shield::count(t.n);
                let kept = if kept > 0 { format!(", {kept} ads kept out") } else { String::new() };
                format!("  page {} “{}”, {} {}{kept}\n", t.n, t.name, how.join(", "), t.wrong.unwrap_or(""))
            })
            .collect::<String>()
            + if self.env.is_some() { "" } else { "  the engine is off\n" }
    }
    /// The page behind the answer card.
    pub fn behind(&self) -> Option<u32> {
        self.tabs.iter().find(|t| t.behind).map(|t| t.n)
    }
    /// It has said everything, so it needs no more turns.
    pub fn calm_behind(&self) {
        if let Some(c) = self.tabs.iter().find(|t| t.behind).and_then(|t| t.control.as_ref()) {
            unsafe {
                let _ = c.SetIsVisible(false);
            }
        }
    }
    pub fn stop_behind(&mut self) {
        while let Some(n) = self.behind() {
            self.stop(n);
        }
    }
    /// It becomes a page like any other.
    pub fn keep_behind(&mut self, n: u32, quiet: bool) {
        if let Some(t) = self.tab(n) {
            t.behind = false;
            if let Some(v) = t.view.as_ref().and_then(|v| v.cast::<ICoreWebView2_8>().ok()).filter(|_| !quiet) {
                unsafe {
                    let _ = v.SetIsMuted(false);
                }
            }
        }
    }
    pub fn stop_all(&mut self) {
        while let Some(t) = self.tabs.first() {
            let n = t.n;
            self.stop(n);
        }
    }
    /// All but the floating ones: the app's window closes, theirs don't.
    pub fn stop_docked(&mut self) {
        while let Some(t) = self.tabs.iter().find(|t| t.out.is_none()) {
            let n = t.n;
            self.stop(n);
        }
    }
    pub fn hide(&mut self) {
        for t in &mut self.tabs {
            // A floating page stays where it is.
            if t.shown
                && t.out.is_none()
                && let Some(c) = &t.control
            {
                t.shown = false;
                unsafe {
                    let _ = c.SetIsVisible(false);
                }
            }
        }
    }
    pub fn moved(&self) {
        for t in &self.tabs {
            if let Some(c) = &t.control {
                unsafe {
                    let _ = c.NotifyParentWindowPositionChanged();
                }
            }
        }
    }
    /// Runs something in the page that's open. For tests.
    pub fn ask(&mut self, js: &str) {
        if let Some(v) = self.tabs.iter().rev().find(|t| t.left.is_none()).and_then(|t| t.view.as_ref()) {
            unsafe {
                let _ = v.ExecuteScript(
                    &HSTRING::from(js),
                    &ExecuteScriptCompletedHandler::create(Box::new(|_, r| {
                        println!("  js: {r}");
                        Ok(())
                    })),
                );
            }
        } else {
            println!("  js: no page");
        }
    }
    fn send(&self, n: u32, text: &str) {
        if let Some(v) = self.tabs.iter().find(|t| t.n == n).and_then(|t| t.view.as_ref()) {
            unsafe {
                let _ = v.PostWebMessageAsString(&HSTRING::from(text));
            }
        }
    }
}
/// A text that has to be given back to Windows.
pub unsafe fn got(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    unsafe {
        let mut p = PWSTR::null();
        if f(&mut p).is_err() || p.is_null() {
            return String::new();
        }
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
fn yes(f: impl FnOnce(*mut BOOL) -> Result<()>) -> bool {
    let mut b = BOOL(0);
    let _ = f(&mut b);
    b.as_bool()
}
pub fn host(u: &str) -> &str {
    let r = u.split_once("://").map_or(u, |x| x.1);
    let r = r.split(['/', '?', '#']).next().unwrap_or("");
    r.rsplit_once('@').map_or(r, |x| x.1).split(':').next().unwrap_or("")
}
/// Whether two addresses belong to the same website.
fn same_site(a: &str, b: &str) -> bool {
    let [a, b] = [a, b].map(|u| crate::accounts::sites::end_of(host(u)));
    !a.is_empty() && a == b
}
fn web_name(s: &str) -> String {
    let mut o = String::new();
    for c in s.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            o.push(c);
        } else if !o.ends_with('-') && !o.is_empty() {
            o.push('-');
        }
    }
    let o = o.trim_end_matches('-').to_string();
    if o.is_empty() { "page".into() } else { o.chars().take(50).collect() }
}
/// The address of a file.
pub fn file_address(p: &str) -> String {
    let mut o = String::from("file:///");
    for b in p.replace('\\', "/").bytes() {
        if b.is_ascii_alphanumeric() || b"/:-_.~()!$&'*+,;=@".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// What the ad blocker calls a kind of thing a page fetches.
fn kind_of(c: COREWEBVIEW2_WEB_RESOURCE_CONTEXT) -> &'static str {
    match c {
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "document",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xmlhttprequest",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_WEBSOCKET => "websocket",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
        COREWEBVIEW2_WEB_RESOURCE_CONTEXT_CSP_VIOLATION_REPORT => "csp_report",
        _ => "other",
    }
}
/// Runs a script in a page and doesn't wait for anything.
unsafe fn run(v: &ICoreWebView2, js: &str) {
    unsafe {
        let _ = v.ExecuteScript(&HSTRING::from(js), &ExecuteScriptCompletedHandler::create(Box::new(|_, _| Ok(()))));
    }
}
/// Hides the empty places where ads would have been.
unsafe fn dress(v: &ICoreWebView2) {
    unsafe {
        let Some((selectors, except, no_more)) = crate::shield::hides(&got(|p| v.Source(p))) else { return };
        run(v, &crate::shield::style(&selectors));
        if no_more {
            return;
        }
        let page = v.clone();
        let names = "JSON.stringify({c:[...new Set([].concat(...[...document.querySelectorAll('[class]')].map(e=>[...e.classList])))].slice(0,5000),i:[...document.querySelectorAll('[id]')].map(e=>e.id).slice(0,2000)})";
        let _ = v.ExecuteScript(
            &HSTRING::from(names),
            &ExecuteScriptCompletedHandler::create(Box::new(move |_, r| {
                let found = serde_json::from_str::<String>(&r).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok());
                if let Some(found) = found {
                    let list = |k: &str| -> Vec<String> {
                        found[k].as_array().map_or_else(Vec::new, |l| l.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                    };
                    let more = crate::shield::hides_for(&list("c"), &list("i"), &except);
                    if !more.is_empty() {
                        run(&page, &crate::shield::style(&more));
                    }
                }
                Ok(())
            })),
        );
    }
}
/// Everything a new page needs: its settings, and who listens to it.
unsafe fn prepare(t: &Tab, c: &ICoreWebView2Controller, kept: &str, icon: bool, quiet: bool) -> Result<ICoreWebView2> {
    unsafe {
        let v = c.CoreWebView2()?;
        let n = t.n;
        let mut k = 0i64;
        let s = v.Settings()?;
        s.SetIsStatusBarEnabled(false)?;
        s.SetAreHostObjectsAllowed(false)?;
        s.SetAreDevToolsEnabled(false)?;
        if quiet || t.behind {
            v.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
        }
        if t.behind {
            v.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(include_str!("ask/answer.js")), None)?;
        }
        if let Some((host, folder)) = &t.own {
            v.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(
                &HSTRING::from(host.as_str()),
                &HSTRING::from(folder.as_os_str()),
                COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS,
            )?;
        }
        let js = format!(
            "const OWN = {}, ICON = {icon}, KEPT = {};\n{}",
            t.own.is_some(),
            if kept.is_empty() { "null" } else { kept },
            include_str!("page.js")
        );
        v.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(format!("(() => {{ {js} }})();")), None)?;
        // Ads and trackers: asked about one by one, and refused before they're fetched.
        if crate::shield::covers("https://www.youtube.com/") {
            v.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(include_str!("youtube.js")), None)?;
        }
        v.AddWebResourceRequestedFilter(&HSTRING::from("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        v.add_WebResourceRequested(
            &WebResourceRequestedEventHandler::create(Box::new(move |v, a| {
                let (Some(v), Some(a)) = (v, a) else { return Ok(()) };
                let asked = a.Request()?;
                let url = got(|p| asked.Uri(p));
                let mut what = COREWEBVIEW2_WEB_RESOURCE_CONTEXT_OTHER;
                a.ResourceContext(&mut what)?;
                if crate::shield::blocks(n, &url, &got(|p| v.Source(p)), kind_of(what)) {
                    let no = v.cast::<ICoreWebView2_2>()?.Environment()?.CreateWebResourceResponse(
                        None,
                        403,
                        &HSTRING::from("Blocked"),
                        &HSTRING::from(""),
                    )?;
                    a.SetResponse(&no)?;
                }
                Ok(())
            })),
            &mut k,
        )?;
        v.add_NavigationStarting(
            &NavigationStartingEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    {
                        let u = got(|p| a.Uri(p));
                        crate::shield::going(n, &u);
                        if u.contains("/signin/rejected") || u.contains("disallowed_useragent") {
                            a.SetCancel(true)?;
                            say(Says::Google(n));
                        } else {
                            say(Says::Began(n));
                        }
                    }
                }
                Ok(())
            })),
            &mut k,
        )?;
        v.cast::<ICoreWebView2_2>()?.add_DOMContentLoaded(
            &DOMContentLoadedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v {
                    dress(&v);
                }
                say(Says::There(n));
                Ok(())
            })),
            &mut k,
        )?;
        v.add_NavigationCompleted(
            &NavigationCompletedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let mut code = 0;
                if let Ok(b) = a.cast::<ICoreWebView2NavigationCompletedEventArgs2>() {
                    let _ = b.HttpStatusCode(&mut code);
                }
                let mut e = COREWEBVIEW2_WEB_ERROR_STATUS_UNKNOWN;
                let _ = a.WebErrorStatus(&mut e);
                if e == COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED {
                    return Ok(());
                }
                let fine = yes(|b| a.IsSuccess(b)) || code >= 400;
                say(Says::Done(
                    n,
                    (!fine).then(|| match e {
                        COREWEBVIEW2_WEB_ERROR_STATUS_HOST_NAME_NOT_RESOLVED | COREWEBVIEW2_WEB_ERROR_STATUS_DISCONNECTED => {
                            "It can't be reached. Are you connected to the internet?"
                        }
                        COREWEBVIEW2_WEB_ERROR_STATUS_TIMEOUT => "It took too long to answer.",
                        COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_COMMON_NAME_IS_INCORRECT
                        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_EXPIRED
                        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_IS_INVALID
                        | COREWEBVIEW2_WEB_ERROR_STATUS_CERTIFICATE_REVOKED => "Its connection isn't safe, so it stays closed here.",
                        _ => "It didn't answer the way it should.",
                    }),
                ));
                Ok(())
            })),
            &mut k,
        )?;
        v.add_DocumentTitleChanged(
            &DocumentTitleChangedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v {
                    say(Says::Name(n, got(|p| v.DocumentTitle(p))));
                }
                Ok(())
            })),
            &mut k,
        )?;
        v.add_SourceChanged(
            &SourceChangedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v {
                    say(Says::At(n, got(|p| v.Source(p))));
                }
                Ok(())
            })),
            &mut k,
        )?;
        v.add_HistoryChanged(
            &HistoryChangedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v {
                    say(Says::Back(n, yes(|b| v.CanGoBack(b)), yes(|b| v.CanGoForward(b))));
                }
                Ok(())
            })),
            &mut k,
        )?;
        v.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let t = got(|p| a.TryGetWebMessageAsString(p));
                    if !t.is_empty() {
                        say(Says::Tells(n, t));
                    }
                }
                Ok(())
            })),
            &mut k,
        )?;
        // A link that wants a new window: a real pop-up, for example to sign in, gets one. Anything else is up to the app.
        v.add_NewWindowRequested(
            &NewWindowRequestedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    if a.WindowFeatures().is_ok_and(|f| yes(|b| f.HasSize(b))) {
                        return Ok(());
                    }
                    a.SetHandled(true)?;
                    if yes(|b| a.IsUserInitiated(b)) {
                        say(Says::Opens(n, got(|p| a.Uri(p))));
                    }
                }
                Ok(())
            })),
            &mut k,
        )?;
        v.add_ContainsFullScreenElementChanged(
            &ContainsFullScreenElementChangedEventHandler::create(Box::new(move |v, _| {
                if let Some(v) = v {
                    say(Says::Whole(n, yes(|b| v.ContainsFullScreenElement(b))));
                }
                Ok(())
            })),
            &mut k,
        )?;
        v.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(move |_, a| {
                if let Some(a) = a {
                    let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND_UNKNOWN_PROCESS_EXITED;
                    let _ = a.ProcessFailedKind(&mut kind);
                    if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED {
                        say(Says::Died(n, true));
                    } else if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED {
                        say(Says::Died(n, false));
                    }
                }
                Ok(())
            })),
            &mut k,
        )?;
        if let Ok(v) = v.cast::<ICoreWebView2_8>() {
            v.add_IsDocumentPlayingAudioChanged(
                &IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |v, _| {
                    if let Some(v) = v.and_then(|v| v.cast::<ICoreWebView2_8>().ok()) {
                        say(Says::Plays(n, yes(|b| v.IsDocumentPlayingAudio(b))));
                    }
                    Ok(())
                })),
                &mut k,
            )?;
        }
        // Keys of the app that also work in a page. All others belong to the page.
        let pdf = t.pdf;
        c.add_AcceleratorKeyPressed(
            &AcceleratorKeyPressedEventHandler::create(Box::new(move |_, a| {
                let Some(a) = a else { return Ok(()) };
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_UP;
                a.KeyEventKind(&mut kind)?;
                if kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && kind != COREWEBVIEW2_KEY_EVENT_KIND_SYSTEM_KEY_DOWN {
                    return Ok(());
                }
                let mut vk = 0;
                a.VirtualKey(&mut vk)?;
                let on = |k: VIRTUAL_KEY| GetAsyncKeyState(k.0 as i32) < 0;
                let (ctrl, shift, alt) = (on(VK_CONTROL), on(VK_SHIFT), on(VK_MENU));
                if vk == VK_F4.0 as u32 && alt {
                    a.SetHandled(true)?;
                    window::tell(Got::Close);
                    return Ok(());
                }
                // The Browser's own keys, and Ctrl+Shift+K to keep what's selected.
                let browser_key = match (vk, ctrl, shift, alt) {
                    (0x54, true, false, false) => Some('t'),
                    (0x57, true, false, false) => Some('w'),
                    (0x09, true, false, false) => Some('\t'),
                    (0x4B, true, true, false) => Some('k'),
                    _ => None,
                };
                if let Some(c) = browser_key {
                    a.SetHandled(true)?;
                    say(Says::Key(n, c));
                    return Ok(());
                }
                // Ctrl+P floats the page, or brings a floating one back.
                if vk == 0x50 && ctrl && !shift && !alt {
                    a.SetHandled(true)?;
                    say(Says::Pop(n));
                    return Ok(());
                }
                if pdf && vk == VK_ESCAPE.0 as u32 {
                    say(Says::Tells(n, "esc".into()));
                    return Ok(());
                }
                let key = match (vk, ctrl, shift, alt) {
                    (0x7a, false, false, false) => Key::F(11),
                    (0x48, true, true, false) => Key::Char('h'),
                    (0x4a, true, false, false) => Key::Char('j'),
                    (0x47, true, false, false) => Key::Char('g'),
                    (0x20, true, false, false) => Key::Space,
                    _ => return Ok(()),
                };
                a.SetHandled(true)?;
                window::tell(Got::App(Event::Key(Press { key, ctrl, shift, alt, again: false, pad: false })));
                Ok(())
            })),
            &mut k,
        )?;
        Ok(v)
    }
}

impl App {
    /// Opens a website, a page of your own or a PDF, right here.

    /// This site may show its ads, or may not any more. The page is loaded anew.
    pub fn shield_toggle(&mut self, n: u32, thing: Rc<Thing>) {
        let Some((at, own)) = self.web.tab(n).map(|t| (t.at.clone(), t.own.is_some())) else { return };
        let site = crate::accounts::sites::end_of(host(&at)).to_string();
        let allowed = if self.s.ads_allowed.remove(&site) {
            false
        } else {
            self.s.ads_allowed.insert(site.clone());
            true
        };
        self.s.dirty = true;
        crate::shield::set(self.s.block_ads, &self.s.ads_allowed);
        let said = if allowed { format!("{site} may show its ads.") } else { format!("Ads are kept out of {site} again.") };
        self.toasts.with("shield", said, Act::None);
        self.web.stop(n);
        self.busy_with.push(Box::new(move |a| {
            a.close(true);
            a.settle();
            // (A page of your own opens at its own first file again.)
            a.open_web(&thing, (!own).then_some(at.as_str()));
            false
        }));
    }
    /// Asks the page for what's selected, to put in your Inbox.
    pub fn web_clip(&mut self, n: u32) {
        let Some(v) = self.web.tab(n).and_then(|x| x.view.clone()) else { return };
        unsafe {
            let _ = v.ExecuteScript(
                &HSTRING::from("String(window.getSelection()).slice(0, 4000)"),
                &ExecuteScriptCompletedHandler::create(Box::new(move |_, result| {
                    say(Says::Clip(n, result));
                    Ok(())
                })),
            );
        }
    }
    /// What came back: the words as JSON.
    pub fn keep_clip(&mut self, n: u32, picked: &str) {
        let words: String = serde_json::from_str(picked).unwrap_or_default();
        if words.trim().is_empty() {
            return self.toasts.problem("Select some words on the page first.");
        }
        let Some((name, at)) = self.web.tab(n).map(|x| (x.name.clone(), x.at.clone())) else { return };
        self.save_clip(&words, &name, &at);
    }
    pub fn save_clip(&mut self, words: &str, name: &str, at: &str) {
        self.s.add("clipped");
        let quoted: Vec<String> = words.trim().lines().map(|l| format!("> {}", l.trim())).collect();
        // Brackets in a title would break the link; a space or bracket in an address too.
        let title = name.replace(['[', ']'], "").trim().to_string();
        let link = at.replace(' ', "%20").replace('(', "%28").replace(')', "%29");
        let (y, m, d) = civil(self.now);
        let block = format!(
            "{}\n> — [{}]({link}), {d} {} {y}\n",
            quoted.join("\n"),
            if title.is_empty() { "The page" } else { &title },
            MONTHS[(m as usize).saturating_sub(1).min(11)]
        );
        if self.v.note("Inbox.md").is_none() {
            if let Err(e) = self.v.create("Inbox.md", b"") {
                return self.toasts.problem(format!("Your Inbox couldn't be made: {e}"));
            }
            self.renew();
        }
        let done = self.change("Inbox.md", "It's out of your Inbox again.", |t| {
            let nl = if t.contains("\r\n") { "\r\n" } else { "\n" };
            let gap = if t.is_empty() {
                String::new()
            } else if t.ends_with(nl) {
                nl.to_string()
            } else {
                format!("{nl}{nl}")
            };
            Some(format!("{t}{gap}{}", block.replace('\n', nl)))
        });
        if done {
            self.sound(Sound::Saved);
            self.toasts.with("check", "Kept in your Inbox.", Act::None);
        }
    }
    pub fn open_web(&mut self, t: &Rc<Thing>, at: Option<&str>) {
        self.log.push(format!("web {}", t.title));
        let first = if t.sort == Of::Page {
            let p = Path::new(&t.target);
            let file = p.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned());
            Some((p.parent().unwrap_or(p).to_path_buf(), file))
        } else {
            None
        };
        let own = first.as_ref().map(|(folder, _)| {
            (
                format!("{}.example", web_name(&folder.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned()))),
                folder.clone(),
            )
        });
        let pdf = t.sort == Of::File;
        let to = match (&own, &first) {
            (Some((host, _)), Some((_, file))) => {
                format!("https://{host}/{}", at.map(String::from).or_else(|| self.s.pages.get(&t.id).cloned()).unwrap_or(file.clone()))
            }
            _ if pdf => file_address(&t.target),
            _ => at.unwrap_or(&t.target).to_string(),
        };
        if self.things.find(&t.id).is_some() || self.things.own.iter().any(|x| x.id == t.id) {
            self.s.note_opened(&t.id, self.now);
        }
        if t.sort == Of::Page && self.things.site().is_some_and(|s| s.id == t.id) {
            let day = self.now.div_euclid(DAY);
            if self.s.counts.insert("study day".into(), day) != Some(day) {
                self.s.add("study");
                self.check_trophies();
            }
            self.s.dirty = true;
        }
        // The page may still be there from last time.
        let n = match self.web.tabs.iter().position(|x| x.id == t.id) {
            Some(i) => {
                let x = &mut self.web.tabs[i];
                if at.is_some() && !x.at.starts_with(&to) {
                    x.want = to.clone();
                    x.there = false;
                    if let Some(v) = &x.view {
                        unsafe {
                            let _ = v.Navigate(&HSTRING::from(to));
                        }
                    }
                }
                if x.wrong.is_some() {
                    x.wrong = None;
                    x.there = false;
                    if let Some(v) = &x.view {
                        unsafe {
                            let _ = v.Reload();
                        }
                    }
                }
                x.n
            }
            None => self.new_tab(t, to, own, pdf, false),
        };
        // It was floating: it's back in the app now.
        if let Some(w) = self.float_of(n) {
            self.close_pane(w);
        }
        self.web.bring_in(n);
        // Only one page is on the screen at a time.
        for l in &mut self.views {
            if l.view.as_ref().is_some_and(|v| v.name() == "web") {
                l.closing = true;
                l.quiet = true;
            }
        }
        self.settle();
        let home = self.views.is_empty();
        if home {
            self.leave(&t.id);
        } else {
            self.sound(Sound::Open);
        }
        self.open_box(Box::new(WebPage { n, thing: t.clone(), since: self.t, esc: None, told: false, address: None }), true);
        self.renew_home();
    }
    /// Opens a page out of sight, for what it says.
    pub fn open_behind(&mut self, t: &Thing) -> u32 {
        self.new_tab(t, t.target.clone(), None, false, true)
    }
    fn new_tab(&mut self, t: &Thing, to: String, own: Option<(String, PathBuf)>, pdf: bool, behind: bool) -> u32 {
        // The ad blocker wakes with the first page. (A test only downloads lists when it asks to.)
        crate::shield::set(self.s.block_ads, &self.s.ads_allowed);
        if self.s.block_ads {
            crate::shield::start(self.data.join("adblock"), !self.testing || std::env::var_os("BOWERBIRD_LISTS").is_some());
        }
        // Floating pages have windows of their own, they don't count here.
        let browsing = |x: &Tab| crate::browser::is_browser(&x.id);
        while self.web.tabs.iter().filter(|x| x.out.is_none() && !browsing(x)).count() >= 3
            && let Some(old) = self
                .web
                .tabs
                .iter()
                .filter(|x| x.out.is_none() && !browsing(x) && x.left.is_some() && !x.plays && !x.media.as_ref().is_some_and(|m| m.on))
                // (Gemini goes last: your chat is in it.)
                .min_by(|a, b| {
                    let worth = |x: &Tab| (x.id == crate::tools::GEMINI, x.media.is_some());
                    worth(a).cmp(&worth(b)).then(a.left.unwrap().total_cmp(&b.left.unwrap()))
                })
                .map(|x| x.n)
        {
            self.web.stop(old);
        }
        self.web.count += 1;
        let n = self.web.count;
        self.web.tabs.push(Tab {
            n,
            id: t.id.clone(),
            want: to,
            own,
            pdf,
            name: t.title.clone(),
            at: String::new(),
            control: None,
            view: None,
            there: false,
            from: 0.0,
            wrong: None,
            busy: true,
            back: false,
            forward: false,
            whole: false,
            plays: false,
            shown: false,
            place: (0, 0, 0, 0),
            left: None,
            asleep: false,
            still: None,
            asked: None,
            begun: self.t,
            media: None,
            solo: false,
            zoom: 1.0,
            behind,
            out: None,
            inside: 0,
        });
        self.start_web(n);
        n
    }
    fn start_web(&mut self, n: u32) {
        let h = self.os.window;
        if h.is_invalid() {
            return;
        }
        if let Some(e) = self.web.env.clone() {
            unsafe {
                if let Err(e) = e.CreateCoreWebView2Controller(
                    h,
                    &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |r, c| {
                        say(Says::Made(n, r.and_then(|_| c.ok_or(Error::from(E_POINTER)))));
                        Ok(())
                    })),
                ) {
                    say(Says::Made(n, Err(e)));
                }
            }
            return;
        }
        self.start_engine();
    }
    /// The accounts need a page nobody sees, to tell the engine what websites remember.
    pub fn need_page(&mut self) {
        let Some(e) = self.web.env.clone() else { return self.start_engine() };
        let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(|r, c| {
            say(crate::accounts::jar::made(r, c));
            Ok(())
        }));
        if let Err(e) = unsafe { e.CreateCoreWebView2Controller(self.os.window, &made) } {
            self.jar_failed(e);
        }
    }
    fn start_engine(&mut self) {
        if self.web.starting || self.os.window.is_invalid() {
            return;
        }
        self.web.starting = true;
        let folder = self.data.join("web");
        let _ = std::fs::create_dir_all(&folder);
        let folder = std::path::absolute(&folder).unwrap_or(folder);
        unsafe {
            let o = CoreWebView2EnvironmentOptions::default();
            o.set_is_custom_crash_reporting_enabled(true);
            o.set_additional_browser_arguments("--autoplay-policy=no-user-gesture-required".to_string());
            o.set_scroll_bar_style(COREWEBVIEW2_SCROLLBAR_STYLE_FLUENT_OVERLAY);
            let o: ICoreWebView2EnvironmentOptions = o.into();
            if let Err(e) = CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(folder.as_os_str()),
                &o,
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(|r, e| {
                    say(Says::Ready(r.and_then(|_| e.ok_or(Error::from(E_POINTER)))));
                    Ok(())
                })),
            ) {
                say(Says::Ready(Err(e)));
            }
        }
    }
    /// The page can't be shown at all, for example because Edge's engine is missing: the browser takes over.
    fn web_gone(&mut self, n: u32, e: Error) {
        self.log.push(format!("web page: {e}"));
        let u = self.web.tab(n).map(|t| t.want.clone());
        let id_ = self.web.tab(n).map(|t| t.id.clone()).unwrap_or_default();
        if self.web.tab(n).is_some_and(|t| t.behind) {
            self.answer_away();
        }
        self.web.stop(n);
        self.close_web();
        if let Some(t) = self.things.find(&id_) {
            self.open_outside(&t.target.clone());
        } else if let Some(u) = u {
            self.open_outside(&u);
        }
        self.toasts.problem("Pages can't be shown in here right now, so your browser opens it.");
    }
    pub fn close_web(&mut self) {
        for l in &mut self.views {
            if l.view.as_ref().is_some_and(|v| v.name() == "web") {
                l.closing = true;
            }
        }
        self.settle();
    }
    /// Where the copies of what your own pages save are.
    fn page_file(&self, host: &str) -> PathBuf {
        self.data.join("pages").join(format!("{}.json", host.trim_end_matches(".example")))
    }

    pub fn web_says(&mut self, s: Says) {
        let t = self.t;
        match s {
            Says::Ready(r) => {
                self.web.starting = false;
                let waiting: Vec<u32> = self.web.tabs.iter().filter(|x| x.control.is_none()).map(|x| x.n).collect();
                match r {
                    Ok(e) => {
                        self.web.env = Some(e);
                        for n in waiting {
                            self.start_web(n);
                        }
                        if self.web.jar.on() {
                            self.need_page();
                        }
                    }
                    Err(e) => {
                        for n in waiting {
                            self.web_gone(n, e.clone());
                        }
                        if self.web.jar.on() {
                            self.jar_failed(e);
                        }
                    }
                }
            }
            Says::Icon(n, b) => self.keep_icon(n, &b),
            Says::Hand(r) => self.jar_made(r),
            Says::Jar(d) => self.jar_did(d),
            Says::Made(n, r) => {
                let quiet = self.testing;
                let icon =
                    self.web.tab(n).is_some_and(|x| x.own.is_none() && !x.pdf && !x.behind && !icon_file(&self.data, &x.want).exists());
                let kept = self
                    .web
                    .tab(n)
                    .and_then(|x| x.own.clone())
                    .map(|o| {
                        std::fs::read_to_string(self.page_file(&o.0))
                            .ok()
                            .filter(|t| serde_json::from_str::<BTreeMap<String, String>>(t).is_ok())
                            .unwrap_or_default()
                    })
                    .unwrap_or_default();
                let Some(x) = self.web.tab(n) else {
                    if let Ok(c) = r {
                        unsafe {
                            let _ = c.Close();
                        }
                    }
                    return;
                };
                match r.and_then(|c| unsafe {
                    c.SetIsVisible(false)?;
                    if x.behind {
                        // It stands far outside the window, where nobody sees it. A hidden page would only get a turn once a second.
                        c.SetBounds(RECT { left: -9000, top: 0, right: -7500, bottom: 1100 })?;
                        c.SetIsVisible(true)?;
                    }
                    let v = prepare(x, &c, &kept, icon, quiet)?;
                    v.Navigate(&HSTRING::from(x.want.as_str()))?;
                    Ok((c, v))
                }) {
                    Ok((c, v)) => {
                        x.control = Some(c);
                        x.view = Some(v);
                    }
                    Err(e) => self.web_gone(n, e),
                }
            }
            Says::Began(n) => {
                if let Some(x) = self.web.tab(n) {
                    x.busy = true;
                    x.begun = t;
                    if x.media.take().is_none() {
                        return;
                    }
                }
                self.web.news = true;
            }
            Says::There(n) => {
                if let Some(x) = self.web.tab(n) {
                    if !x.there {
                        x.there = true;
                        x.from = t + 0.1;
                    }
                    x.wrong = None;
                }
            }
            Says::Done(n, wrong) => {
                if wrong.is_some() && self.web.behind() == Some(n) {
                    self.answer_says(n, "offline");
                }
                if let Some(x) = self.web.tab(n) {
                    x.busy = false;
                    x.wrong = wrong;
                    if !x.there {
                        x.there = true;
                        x.from = t;
                    }
                }
            }
            Says::Name(n, s) => {
                if let Some(x) = self.web.tab(n) {
                    if !s.is_empty() && x.own.is_none() && !x.pdf && s != host(&x.at) && s != host(&x.want) {
                        x.name = s;
                    }
                }
            }
            Says::At(n, u) => {
                if let Some(x) = self.web.tab(n) {
                    x.at = u.clone();
                    if let Some((host, _)) = &x.own
                        && let Some(p) = u.strip_prefix(&format!("https://{host}/"))
                    {
                        let (id_, p) = (x.id.clone(), p.to_string());
                        self.s.pages.insert(id_, p);
                        self.s.dirty = true;
                    }
                }
            }
            Says::Back(n, b, f) => {
                if let Some(x) = self.web.tab(n) {
                    (x.back, x.forward) = (b, f);
                }
            }
            Says::Opens(n, u) => {
                let near = self.web.tab(n).is_some_and(|x| same_site(&x.at, &u));
                if u.starts_with("http") && self.web.tab(n).is_some_and(|x| crate::browser::is_browser(&x.id) && x.out.is_none()) {
                    // In the Browser, a link for a new window gets a new page of its own.
                    self.browser_new(Some(&u));
                } else if near && let Some(v) = self.web.tab(n).and_then(|x| x.view.clone()) {
                    unsafe {
                        let _ = v.Navigate(&HSTRING::from(u));
                    }
                } else if u.starts_with("http") || u.starts_with("mailto:") {
                    self.open_outside(&u);
                }
            }
            Says::Key(n, 'k') => self.web_clip(n),
            Says::Key(n, c) => {
                if self.web.tab(n).is_some_and(|x| crate::browser::is_browser(&x.id) && x.out.is_none()) {
                    match c {
                        't' => self.browser_new(None),
                        'w' => self.browser_close(),
                        _ => self.browser_next(),
                    }
                }
            }
            Says::Clip(n, picked) => self.keep_clip(n, &picked),
            Says::Pop(n) => match self.float_of(n) {
                Some(w) => self.dock_float(w),
                None => self.pop_out(),
            },
            Says::Google(n) if self.web.behind() == Some(n) => self.answer_says(n, "none"),
            Says::Google(n) => {
                let u = self.web.tab(n).map(|x| if x.at.is_empty() || x.at == "about:blank" { x.want.clone() } else { x.at.clone() });
                if let Some(x) = self.web.tab(n) {
                    x.busy = false;
                }
                if self.has_firefox() {
                    self.toasts.hurry(t);
                    self.toasts.with("key-round", "Google doesn't let you sign in here, but Firefox can hand it over", Act::None);
                    self.open_accounts(Some("https://accounts.google.com/"));
                } else if let Some(u) = u {
                    self.open_outside(&u);
                    self.toasts.hurry(t);
                    self.toasts.with("external-link", "Google doesn't let you sign in here, so it opened in your browser.", Act::None);
                }
            }
            Says::Whole(n, on) => {
                if let Some(x) = self.web.tab(n) {
                    x.whole = on;
                    if x.out.is_none() && on != self.filled && (on || !self.s.full) {
                        self.asks.push("full");
                    }
                }
            }
            Says::Plays(n, on) => {
                if let Some(x) = self.web.tab(n) {
                    x.plays = on;
                }
            }
            Says::Died(n, all) => {
                if let Some(b) = self.web.behind().filter(|b| all || *b == n) {
                    self.answer_says(b, "broken");
                }
                if all {
                    self.web.env = None;
                    for x in &mut self.web.tabs {
                        x.control = None;
                        x.view = None;
                        x.shown = false;
                        x.wrong = Some("The page stopped working.");
                        x.busy = false;
                    }
                } else if let Some(x) = self.web.tab(n) {
                    x.wrong = Some("The page stopped working.");
                    x.busy = false;
                }
            }
            Says::Still(n, b) => {
                self.web.stills += 1;
                let k = self.web.stills;
                if let Some(x) = self.web.tab(n)
                    && x.asked.is_some()
                    && !b.is_empty()
                {
                    x.still = Some(Src::Shot(Shot(k, Arc::new(b))));
                }
            }
            Says::Tells(n, m) if m.starts_with("answer ") => {
                if self.web.behind() == Some(n) {
                    self.answer_says(n, &m[7..]);
                }
            }
            Says::Tells(n, m) if m == "media off" => {
                if let Some(x) = self.web.tab(n) {
                    x.media = None;
                }
                self.web.news = true;
            }
            Says::Tells(n, m) if m.starts_with("media ") => {
                let Ok(j) = serde_json::from_str::<serde_json::Value>(&m[6..]) else { return };
                let text = |k: &str| j[k].as_str().unwrap_or("").to_string();
                let num = |k: &str| j[k].as_f64().unwrap_or(0.0) as f32;
                let yes = |k: &str| j[k].as_bool().unwrap_or(false);
                let app = self.web.tile_of(n).and_then(|i| self.things.find(&i).map(|t| t.title.clone()));
                let Some(x) = self.web.tab(n) else { return };
                let title = text("title");
                let art = x.media.take().filter(|o| o.title == title).and_then(|o| o.art);
                let app = crate::player::service(&x.at)
                    .map(String::from)
                    .or(app)
                    .unwrap_or_else(|| site_of(if x.at.is_empty() { &x.want } else { &x.at }));
                if self.testing {
                    println!("  page {n} {} {title}, {:.0} of {:.0}", if yes("on") { "plays" } else { "paused" }, num("at"), num("secs"));
                }
                let x = self.web.tab(n).unwrap();
                x.media = Some(Heard {
                    whose: Whose::Page(n),
                    id: format!("page:{n}"),
                    app,
                    title,
                    artist: text("artist"),
                    album: text("album"),
                    art,
                    on: yes("on"),
                    back: yes("back"),
                    next: yes("next"),
                    secs: num("secs"),
                    at: num("at"),
                    since: std::time::Instant::now(),
                    rate: num("rate").within(0.1, 4.0),
                    seek: yes("seek"),
                    level: Some(num("volume")),
                    film: if yes("video") { num("shape").within(0.4, 3.0) } else { 0.0 },
                });
                self.web.news = true;
            }
            Says::Tells(n, m) if m.starts_with("cover") => {
                let b = from_64(m.get(6..).unwrap_or(""));
                if b.len() > 300
                    && b.len() < 3 << 20
                    && b.starts_with(&[0xff, 0xd8])
                    && let Some(h) = self.web.media(n)
                {
                    h.art = Some(Shot(id(("cover", &b)), Arc::new(b)));
                    self.web.news = true;
                }
            }
            Says::Tells(n, m) if m == "tap" => self.tapped(n),
            Says::Tells(n, m) if m == "icon" => {
                if let Some(v) = self.web.tab(n).and_then(|x| x.view.as_ref()?.cast::<ICoreWebView2_15>().ok()) {
                    unsafe {
                        let _ = v.GetFavicon(
                            COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,
                            &GetFaviconCompletedHandler::create(Box::new(move |_, s| {
                                if let Some(s) = s {
                                    say(Says::Icon(n, all_of(&s)));
                                }
                                Ok(())
                            })),
                        );
                    }
                }
            }
            Says::Tells(n, m) if m.starts_with("icon ") && m.len() < 400_000 => self.keep_icon(n, &from_64(&m[5..])),
            Says::Tells(n, m) => {
                if m == "esc" && !self.web.is_out(n) {
                    let at = self.web.tab(n).map(|x| x.own.is_some() || x.pdf).unwrap_or(false);
                    if self.top_view().is_some_and(|v| v.name() == "web") {
                        let leave = at
                            || self
                                .with_view::<WebPage, _>(|p, a| {
                                    let again = p.esc.is_some_and(|e| a.t - e < 2.5);
                                    p.esc = Some(a.t);
                                    again
                                })
                                .unwrap_or(false);
                        if leave {
                            self.back();
                        }
                    }
                } else if let Some(j) = m.strip_prefix("keep ")
                    && let Some((host, _)) = self.web.tab(n).and_then(|x| x.own.clone())
                    && m.len() < 8_000_000
                    && serde_json::from_str::<BTreeMap<String, String>>(j).is_ok()
                {
                    let f = self.page_file(&host);
                    let _ = std::fs::create_dir_all(f.parent().unwrap());
                    if std::fs::write(f.with_extension("new"), j).is_ok() {
                        let _ = std::fs::rename(f.with_extension("new"), &f);
                    }
                    self.read_progress();
                }
            }
        }
    }
    /// The website's own picture goes on its tile.
    fn keep_icon(&mut self, n: u32, png: &[u8]) {
        let Some(x) = self.web.tab(n) else { return };
        if !png.starts_with(b"\x89PNG") || !x.at.is_empty() && !same_site(&x.at, &x.want) {
            return;
        }
        let f = icon_file(&self.data, &x.want.clone());
        let _ = std::fs::create_dir_all(f.parent().unwrap());
        if std::fs::write(&f, png).is_ok() {
            self.renew_own();
            self.renew_home();
        }
    }
    /// How far you are in the study site: for each part how many you know, how many there are, and your best test.
    pub fn read_progress(&mut self) {
        let Some(folder) = self.things.site().map(|t| t.folder.clone()) else { return };
        let name = web_name(&folder.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned()));
        let Ok(t) = std::fs::read_to_string(self.page_file(&name)) else { return };
        let Ok(all) = serde_json::from_str::<BTreeMap<String, String>>(&t) else { return };
        let mut out = BTreeMap::new();
        for (k, v) in all {
            if let Some(p) = k.strip_suffix("-sum")
                && let Ok(j) = serde_json::from_str::<serde_json::Value>(&v)
            {
                let p = p.rsplit_once("-v").map_or(p, |x| x.0);
                out.insert(
                    p.to_string(),
                    (j["k"].as_u64().unwrap_or(0) as u32, j["n"].as_u64().unwrap_or(0) as u32, j["b"].as_f64().map(|b| b.round() as u32)),
                );
            }
        }
        if out != self.progress {
            self.progress = out;
            self.renew_home();
        }
    }
    pub fn web_bar(&self) -> f32 {
        let whole = self.with_top_tab(|t| t.whole).unwrap_or(false);
        if whole { 0.0 } else { self.m(42.0, 46.0) }
    }
    fn with_top_tab<T>(&self, f: impl FnOnce(&Tab) -> T) -> Option<T> {
        let n = self.web.front_n()?;
        self.web.tabs.iter().find(|t| t.n == n).map(f)
    }

    /// Puts pages where they belong: on the screen, behind a picture of themselves, asleep, or away.
    pub fn web_is_open(&self) -> bool {
        !self.web.tabs.is_empty()
    }
    pub fn tend_web(&mut self) {
        let front = self.web.front.take();
        let small = self.web.small.take().filter(|s| front.is_none_or(|f| f.0 != s.0));
        let t = self.t;
        if front.is_none()
            && self.in_front
            && let Some(at) = self.grown.as_ref().filter(|g| g.all && !g.back).map(|g| g.start)
        {
            if t - at > 9.0 {
                self.menu_back();
            } else {
                self.ui.wake_at(at + 9.1);
            }
        }
        // What you started didn't come to the front.
        if front.is_none() && self.web.last.is_some() && !self.views.iter().any(|l| l.view.as_ref().is_some_and(|v| v.name() == "web")) {
            self.menu_back();
        } // the picture goes back to its tile
        self.web.last = front.map(|f| f.0);
        if self.web.tabs.is_empty() {
            return;
        }
        let mut focus = None;
        let mut away = None;
        for i in 0..self.web.tabs.len() {
            let x = &self.web.tabs[i];
            let solo = small.is_some_and(|f| f.0 == x.n);
            let on = if solo { small } else { front.filter(|f| f.0 == x.n) };
            let (n, still) = (x.n, x.still.clone());
            let got_still = still.as_ref().is_some_and(|s| self.pics.get(s, Size::Whole).is_some());
            let x = &mut self.web.tabs[i];
            // A floating page is looked after with its window (see `tend_floats`).
            let Some(c) = x.control.clone().filter(|_| !x.behind && x.out.is_none() && x.inside == 0) else { continue };
            let mut show = on.is_some() && x.there && x.wrong.is_none() && t >= x.from;
            if on.is_some() && !show && x.there && x.wrong.is_none() {
                self.ui.wake_at(x.from);
            }
            if on.is_some() && solo != x.solo {
                // Only its film, or all of the page again. It's out of sight until it looks the way it should.
                if x.shown {
                    x.shown = false;
                    unsafe {
                        let _ = c.SetIsVisible(false);
                    }
                }
                x.solo = solo;
                x.still = None;
                x.asked = None;
                show = false;
                x.from = t + if solo { 0.16 } else { 0.08 };
                self.ui.wake_at(x.from);
                x.place = (0, 0, 0, 0);
                if solo {
                    unsafe {
                        let _ = c.ZoomFactor(&mut x.zoom);
                    }
                }
                let v = x.view.clone();
                if let Some(v) = v {
                    unsafe {
                        let _ = v.PostWebMessageAsString(&HSTRING::from(if solo { "media solo on" } else { "media solo off" }));
                    }
                }
            }
            match on {
                Some((_, over, b)) => {
                    if x.left.take().is_some() {
                        x.asleep = false;
                        unsafe {
                            if let Some(v) = x.view.as_ref().and_then(|v| v.cast::<ICoreWebView2_19>().ok()) {
                                let _ = v.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL);
                            }
                        }
                    }
                    if over && show {
                        if x.asked.is_none() && x.shown {
                            x.asked = Some(t);
                            x.still = None;
                            ask_still(x);
                        }
                        if got_still || x.asked.is_none_or(|a| t - a > 0.45) {
                            show = false;
                        } else {
                            self.ui.moving = true;
                        }
                    } else if !over && x.asked.is_some() {
                        x.asked = None;
                        self.ui.wake_at(t + 0.4);
                    } else if !over && x.still.is_some() && x.shown {
                        x.still = None;
                    }
                    let p = (b.x.round() as i32, b.y.round() as i32, b.right().round() as i32, b.bottom().round() as i32);
                    if p != x.place {
                        let same = (p.2 - p.0, p.3 - p.1) == (x.place.2 - x.place.0, x.place.3 - x.place.1);
                        let first = x.place == (0, 0, 0, 0);
                        x.place = p;
                        let to = RECT { left: p.0, top: p.1, right: p.2, bottom: p.3 };
                        // A small film is a large page seen from far away, so the website doesn't rearrange itself.
                        let zoom = if solo { (b.w as f64 / self.dpi as f64 / 1000.0).within(0.25, 1.0) } else { x.zoom };
                        unsafe {
                            let _ = if first && zoom > 0.0 || solo && !same { c.SetBoundsAndZoomFactor(to, zoom) } else { c.SetBounds(to) };
                        }
                    }
                    if show && !over && !solo {
                        focus = Some(c.clone());
                    }
                }
                None => {
                    let plays = x.plays || x.media.as_ref().is_some_and(|m| m.on);
                    if plays {
                        x.left = Some(t);
                    }
                    let since = *x.left.get_or_insert(t);
                    x.still = None;
                    x.asked = None;
                    // Something you only paused stays longer.
                    let (rest, end) = if x.media.is_some() { (60.0, 3600.0) } else { (4.0, 600.0) };
                    if t - since > end && !plays {
                        away = Some(n);
                    } else if t - since > rest && !x.asleep && !plays {
                        x.asleep = true;
                        if let Some(v) = &x.view {
                            unsafe {
                                if let Ok(v) = v.cast::<ICoreWebView2_3>() {
                                    let _ = v.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
                                }
                                if let Ok(v) = v.cast::<ICoreWebView2_19>() {
                                    let _ = v.SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW);
                                }
                            }
                        }
                    }
                    self.ui.wake_at(if plays {
                        t + 30.0
                    } else if x.asleep {
                        since + end + 1.0
                    } else {
                        since + rest + 0.1
                    });
                }
            }
            if show != x.shown {
                x.shown = show;
                unsafe {
                    let _ = c.SetIsVisible(show);
                }
                if !show && on.is_none() && x.plays && x.media.is_none() {
                    let name = x.name.clone();
                    self.toasts.with("volume-2", format!("{name} keeps playing. Click here to stop it."), act(move |a| a.web.stop(n)));
                }
            }
        }
        if let Some(n) = away {
            self.web.stop(n);
        }
        // The keys go to the page while it's in front, and come back to the app when it isn't.
        let want = focus.is_some() && self.in_front && !self.testing && !std::mem::take(&mut self.address_on);
        if want != self.web.focused {
            self.web.focused = want;
            unsafe {
                if let Some(c) = focus.filter(|_| want) {
                    let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                } else if self.in_front && !self.testing {
                    let _ = SetFocus(Some(self.os.window));
                }
            }
        }
    }
}
/// Where the picture of a website is kept.
pub fn icon_file(data: &Path, url: &str) -> PathBuf {
    data.join("icons").join(format!("{}.png", web_name(&site_of(url))))
}
fn from_64(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut bits, mut n) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => break,
        };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    out
}
unsafe fn all_of(s: &IStream) -> Vec<u8> {
    unsafe {
        let mut i = STATSTG::default();
        if s.Stat(&mut i, STATFLAG_NONAME).is_err() {
            return vec![];
        }
        let mut b = vec![0u8; i.cbSize as usize];
        let mut read = 0;
        let _ = s.Seek(0, STREAM_SEEK_SET, None);
        let _ = s.Read(b.as_mut_ptr() as _, b.len() as u32, Some(&mut read));
        b.truncate(read as usize);
        b
    }
}
/// A picture of the page as it is now.
fn ask_still(t: &Tab) {
    let n = t.n;
    let Some(v) = &t.view else { return };
    unsafe {
        let Some(s) = SHCreateMemStream(None) else { return };
        let s2 = s.clone();
        let _ = v.CapturePreview(
            COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG,
            &s,
            &CapturePreviewCompletedHandler::create(Box::new(move |r| {
                say(Says::Still(n, if r.is_ok() { all_of(&s2) } else { vec![] }));
                Ok(())
            })),
        );
    }
}
impl Web {
    /// The Browser's pages that are open: id, number and title, in the order they were opened.
    pub fn browser_tabs(&self) -> Vec<(String, u32, String)> {
        let mut all: Vec<(String, u32, String)> = self
            .tabs
            .iter()
            .filter(|t| crate::browser::is_browser(&t.id) && t.out.is_none())
            .map(|t| (t.id.clone(), t.n, if t.name.is_empty() || t.name == "Browser" { "Start".into() } else { t.name.clone() }))
            .collect();
        all.sort_by_key(|t| t.1);
        all
    }
    /// The tile of the page that's on the screen.
    pub fn open_id(&self) -> Option<String> {
        let n = self.last?;
        self.tabs.iter().find(|t| t.n == n).map(|t| t.id.clone())
    }
    fn front_n(&self) -> Option<u32> {
        self.front.map(|f| f.0).or(self.last)
    }
}

/* ---------- The screen around it ---------- */

pub struct WebPage {
    n: u32,
    thing: Rc<Thing>,
    since: f64,
    /// When you last pressed Esc.
    esc: Option<f64>,
    /// You've been told that something is wrong.
    told: bool,
    /// The Browser's address, while you type one.
    address: Option<crate::field::Field>,
}
impl WebPage {
    /// Which page it shows, and what you opened it from.
    pub fn what(&self) -> (u32, Rc<Thing>) {
        (self.n, self.thing.clone())
    }
    fn browser(&self) -> bool {
        crate::browser::is_browser(&self.thing.id)
    }
    /// Starts typing an address.
    pub fn edit_address(&mut self, a: &mut App) {
        if !self.browser() {
            return;
        }
        let at = a.web.tab(self.n).map(|x| x.at.clone()).filter(|u| u.starts_with("http")).unwrap_or_default();
        let mut f = crate::field::Field::new(&at, "Search, or type an address", false);
        (f.from, f.at, f.blink) = (0, f.text.len(), a.t);
        self.address = Some(f);
        a.address_on = true;
        a.sound(Sound::Select);
    }
    fn go_typed(&mut self, a: &mut App) {
        let Some(f) = self.address.take() else { return };
        let Some(to) = crate::browser::address_of(&f.text, &a.s.engine) else { return };
        if let Some(x) = a.web.tab(self.n) {
            x.want = to.clone();
            (x.there, x.wrong) = (false, None);
            if let Some(v) = &x.view {
                unsafe {
                    let _ = v.Navigate(&HSTRING::from(to));
                }
            }
        }
        a.sound(Sound::Open);
    }
    fn reload(&self, a: &mut App) {
        let t = a.t;
        if a.web.tab(self.n).is_none_or(|x| x.control.is_none()) {
            let th = self.thing.clone();
            a.web.stop(self.n);
            a.close(true);
            a.settle();
            return a.open_web(&th, None);
        }
        if let Some(x) = a.web.tab(self.n) {
            x.busy = true;
            x.begun = t;
            if x.wrong.take().is_some() {
                x.there = false;
            }
            if let Some(v) = &x.view {
                unsafe {
                    let _ = if x.at.is_empty() || x.at == "about:blank" { v.Navigate(&HSTRING::from(x.want.as_str())) } else { v.Reload() };
                }
            }
        }
    }
    fn turn(&self, a: &mut App, back: bool) {
        if let Some(x) = a.web.tab(self.n)
            && let Some(v) = &x.view
            && (if back { x.back } else { x.forward })
        {
            unsafe {
                let _ = if back { v.GoBack() } else { v.GoForward() };
            }
            a.sound(Sound::Page);
        } else {
            a.sound(Sound::End);
        }
    }
    fn outside(&self, a: &mut App) {
        let u = a
            .web
            .tab(self.n)
            .map(|x| if x.own.is_some() || x.pdf || x.at.is_empty() { None } else { Some(x.at.clone()) })
            .flatten()
            .unwrap_or(self.thing.target.clone());
        a.close(false);
        a.settle();
        a.open_outside(&u);
    }
}
impl View for WebPage {
    fn pulls(&self, _a: &App) -> (bool, bool) {
        (false, false)
    }
    fn name(&self) -> &'static str {
        "web"
    }
    fn closing(&self) -> Sound {
        Sound::Home
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn scene(&self, _a: &App) -> Option<Src> {
        Some(self.thing.hero.clone().or(self.thing.cover.clone()).unwrap_or(self.thing.art.clone()))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![]
    }
    fn draw(&mut self, a: &mut App) {
        let (w, h, d, k) = (a.g.w, a.g.h, a.dpi, a.px());
        let live = !a.ui.off;
        if live && a.web.tab(self.n).is_none() {
            let t = self.thing.clone();
            let since = self.since;
            a.busy_with.push(Box::new(move |a| {
                a.close(true);
                a.settle();
                a.open_web(&t, None);
                false
            }));
            self.since = since;
        }
        if live {
            match a.web.tab(self.n).and_then(|x| x.wrong) {
                Some(_) if !self.told => {
                    self.told = true;
                    a.ui.want = Some(id("web try"));
                }
                None => self.told = false,
                _ => {}
            }
        }
        let Some(x) = a.web.tabs.iter().find(|x| x.n == self.n) else { return };
        let (name, at, own, wrong, busy, back, there, whole, shown, still, begun) = (
            x.name.clone(),
            x.at.clone(),
            x.own.is_some() || x.pdf,
            x.wrong,
            x.busy,
            x.back,
            x.there,
            x.whole,
            x.shown,
            x.still.clone(),
            x.begun,
        );
        let bar = if whole { 0.0 } else { a.m(42.0, 46.0) };
        let over = a.ui.layer < a.ui.top;
        let place = r(0.0, bar, w, h - bar);
        if live {
            // (The on-screen keyboard has to be seen over the page.)
            a.web.front = Some((self.n, over || self.address.is_some() && a.typing.up, place));
            a.address_on |= self.address.is_some();
        }
        if live && !shown {
            a.g.fill(r(0.0, 0.0, w, h), night(0.5 * smooth(a.ui.since(self.since, 0.35, 0.4))));
        }
        if let Some(p) = still.as_ref().and_then(|s| a.pics.get(s, Size::Whole)) {
            a.g.image(&p, place, 0.0, 1.0, (0.5, 0.0));
            let dark = if live { a.ui.ease(id("web dark"), over as u8 as f32, 0.2) } else { 0.0 };
            a.g.fill(place, night(0.45 * dark));
        }
        if bar > 0.0 {
            a.g.fill(r(0.0, 0.0, w, bar), rgba(9, 14, 23, 1.0));
            a.g.fill(r(0.0, bar - d.max(1.0), w, d.max(1.0)), white(0.09));
            a.ui.row = 1;
            let (bh, pad) = (30.0 * d, 8.0 * d);
            let y = (bar - bh) / 2.0;
            let mut x = pad;
            let button = |a: &mut App, x: &mut f32, key: &'static str, icon: &'static str, label: &str, on: bool, f: Act| {
                let t = font(14.0 * d).weight(500);
                let tw = if label.is_empty() { 0.0 } else { a.g.wide(label, t) + 8.0 * d };
                let bw = if tw > 0.0 { 17.0 * d + tw + 24.0 * d } else { 34.0 * d };
                let b = r(*x, y, bw, bh);
                let id_ = id(key);
                if on {
                    a.ui.put(&a.g, id_, b, f);
                }
                let hot = on && (a.ui.hot(id_) || a.ui.lit(id_) && !shown);
                let e = a.ui.ease(id_ ^ 5, hot as u8 as f32, 0.12);
                a.g.block(b, 8.0 * d, white(0.05 + 0.13 * e));
                let c = white(if on { 0.95 } else { 0.28 });
                let s = 17.0 * d;
                let ix = if tw > 0.0 { b.x + 11.0 * d } else { b.cx() - s / 2.0 };
                a.g.icon(icon, ix, b.cy() - s / 2.0, s, 2.0, c);
                if tw > 0.0 {
                    let q = a.g.words(label, t, tw + 4.0);
                    a.g.say(&q, ix + s + 7.0 * d, b.cy() - q.h / 2.0, c);
                }
                if !shown {
                    a.ring(id_, b, 8.0 * d);
                }
                *x += bw + 6.0 * d;
            };
            button(a, &mut x, "web menu", "house", "Menu", true, act(|a| a.back()));
            let pages = if self.browser() { a.web.browser_tabs() } else { vec![] };
            button(
                a,
                &mut x,
                "web back",
                "arrow-left",
                "",
                back,
                act(|a| {
                    a.with_view::<WebPage, _>(|p, a| p.turn(a, true));
                }),
            );
            button(
                a,
                &mut x,
                "web again",
                "refresh-cw",
                "",
                true,
                act(|a| {
                    a.with_view::<WebPage, _>(|p, a| p.reload(a));
                }),
            );
            // The Browser's pages, each with its number and a few letters of its name.
            if !pages.is_empty() {
                let room_for = if pages.len() > 3 { 5 } else { 12 };
                for (i, (tab, n, title)) in pages.iter().enumerate() {
                    let short: String = title.chars().take(room_for).collect();
                    let label = format!("{}  {}", i + 1, short.trim());
                    let from = x;
                    let to = tab.clone();
                    let key = ["web tab 1", "web tab 2", "web tab 3", "web tab 4", "web tab 5", "web tab 6"][i.min(5)];
                    button(a, &mut x, key, "globe", &label, true, act(move |a| a.browse(&to, None)));
                    if *n == self.n {
                        a.g.frame(r(from, y, x - from - 6.0 * d, bh), 8.0 * d, 1.5 * d, accent(0.95));
                    }
                }
                button(a, &mut x, "web tab new", "plus", "", pages.len() < crate::browser::TABS, act(|a| a.browser_new(None)));
                button(a, &mut x, "web tab close", "x", "", true, act(|a| a.browser_close()));
            }
            let mut right = if a.framed && !a.filled { a.left_of_window() } else { w - pad + 6.0 * d };
            right -= 40.0 * d;
            let mut rx = right;
            button(
                a,
                &mut rx,
                "web outside",
                "external-link",
                "",
                true,
                act(|a| {
                    a.with_view::<WebPage, _>(|p, a| p.outside(a));
                }),
            );
            right -= 40.0 * d;
            let mut rx = right;
            button(a, &mut rx, "web float", "picture-in-picture-2", "", true, act(|a| a.pop_out()));
            // The shield: how much was kept out of this page. Pressing it lets this site show its ads, or not any more.
            let shielded = a.s.block_ads && at.starts_with("http") && !host(&at).ends_with("spotify.com");
            if shielded {
                let kept = crate::shield::count(self.n);
                let says = if !crate::shield::covers(&at) {
                    "Ads on".to_string()
                } else if kept > 0 {
                    kept.to_string()
                } else {
                    String::new()
                };
                let bw = if says.is_empty() { 34.0 * d } else { 41.0 * d + a.g.wide(&says, font(14.0 * d).weight(500)) + 8.0 * d };
                right -= bw + 6.0 * d;
                let mut rx = right;
                button(
                    a,
                    &mut rx,
                    "web shield",
                    "shield",
                    &says,
                    true,
                    act(|a| {
                        a.with_view::<WebPage, _>(|p, a| a.shield_toggle(p.n, p.thing.clone()));
                    }),
                );
            }
            if !own && !at.is_empty() {
                right -= 40.0 * d;
                let mut rx = right;
                let from = at.clone();
                button(a, &mut rx, "web accounts", "key-round", "", true, act(move |a| a.open_accounts(Some(&from))));
            }
            if at.starts_with("http") && !own {
                let n = self.n;
                right -= 40.0 * d;
                let mut rx = right;
                button(a, &mut rx, "web clip", "scissors", "", true, act(move |a| a.web_clip(n)));
                right -= 40.0 * d;
                let mut rx = right;
                let link = at.clone();
                button(a, &mut rx, "web phone", "smartphone", "", true, act(move |a| a.open_phone(&link)));
            }
            if let Some((said, ..)) = a.timer_said() {
                let t = font(14.0 * d).weight(500);
                let bw = 41.0 * d + a.g.wide(&said, t) + 8.0 * d;
                let mut rx = right - bw - 6.0 * d;
                right -= bw + 6.0 * d;
                button(a, &mut rx, "web focus", "timer", &said, true, act(|a| a.open_focus(None)));
            }
            // A message takes the place of the title: over the page nothing else can be seen.
            let room = r(x + 10.0 * d, 0.0, right - x - 20.0 * d, bar);
            let ty = font(14.5 * d).weight(600);
            let says = if self.esc.is_some_and(|e| a.t - e < 2.5) {
                a.ui.wake_at(self.esc.unwrap() + 2.5);
                Some("Press Esc once more for the menu".to_string())
            } else {
                // What the buttons without words do.
                let named = [
                    ("web shield", "Ads and trackers kept out. Press to allow them on this site, or to stop again."),
                    ("web back", "Back"),
                    ("web again", "Load it again"),
                    ("web accounts", "Bring your account over from Firefox"),
                    ("web outside", "Open in your browser"),
                    ("web float", "Float it (Ctrl+P)"),
                    ("web clip", "Keep the selected words in your Inbox (Ctrl+Shift+K)"),
                    ("web phone", "Send this link to your phone"),
                    ("web tab new", "New page (Ctrl+T)"),
                    ("web tab close", "Close this page (Ctrl+W)"),
                ];
                a.toasts.shows().or_else(|| named.iter().find(|n| a.ui.hot(id(n.0))).map(|n| n.1.to_string()))
            };
            if let Some(s) = says.filter(|_| self.address.is_none()) {
                a.g.text(&s, room.x, (bar - 20.0 * d) / 2.0, ty.centre(), room.w, white(1.0));
            } else if self.browser() {
                let bw = (w * 0.46).clamp(220.0 * d, 820.0 * d).min(room.w);
                let bx = (w / 2.0 - bw / 2.0).within(room.x, (room.right() - bw).max(room.x));
                let b = r(bx, y, bw, bh);
                let key = id("web address");
                a.ui.put(
                    &a.g,
                    key,
                    b,
                    act(|a| {
                        a.with_view::<WebPage, _>(|p, a| p.edit_address(a));
                    }),
                );
                let on = self.address.is_some();
                let e = a.ui.ease(key ^ 3, (on || a.ui.hot(key)) as u8 as f32, 0.12);
                a.g.block(b, bh / 2.0, white(0.06 + 0.08 * e));
                if on {
                    a.g.frame(b, bh / 2.0, d, accent(0.9));
                }
                let s = 14.0 * d;
                let secure = at.starts_with("https://");
                a.g.icon(if secure && !on { "lock" } else { "search" }, b.x + 12.0 * d, b.cy() - s / 2.0, s, 2.2, white(0.6));
                let inner = r(b.x + 34.0 * d, b.y + (bh - 20.0 * d) / 2.0, b.w - 46.0 * d, 20.0 * d);
                if let Some(mut f) = self.address.take() {
                    a.g.clip(inner);
                    a.draw_field(&mut f, inner, 14.0 * d, true);
                    a.g.unclip();
                    self.address = Some(f);
                } else {
                    let shown = if at.starts_with("http") { at.as_str() } else { "Search, or type an address" };
                    let q = a.g.words(shown, font(14.0 * d).lines(1), inner.w);
                    a.g.say(&q, inner.x, b.cy() - q.h / 2.0, if at.starts_with("http") { white(0.92) } else { QUIET });
                }
                if !shown {
                    a.ring(key, b, bh / 2.0);
                }
            } else {
                let site = if own || at.is_empty() { String::new() } else { site_of(&at) };
                let sw = if site.is_empty() { 0.0 } else { a.g.wide(&site, font(13.0 * d)) + 12.0 * d };
                let nw = a.g.wide(&name, ty).min(room.w - sw).max(0.0);
                let mid = (w / 2.0).within(room.x + (nw + sw) / 2.0, (room.right() - (nw + sw) / 2.0).max(room.x + (nw + sw) / 2.0));
                let q = a.g.words(&name, ty, nw + 1.0);
                a.g.say(&q, mid - (nw + sw) / 2.0, (bar - q.h) / 2.0, white(0.95));
                if sw > 0.0 {
                    let z = a.g.words(&site, font(13.0 * d), sw);
                    a.g.say(&z, mid - (nw + sw) / 2.0 + nw + 12.0 * d, (bar - z.h) / 2.0 + 0.5 * d, QUIET);
                }
            }
            if busy && wrong.is_none() && there {
                let t = ((a.t - begun) * 0.8) as f32 % 1.0;
                let q = w * 0.28;
                let x = -q + (w + q) * glide(t);
                a.g.blend(
                    r(x, bar - 2.0 * d, q, 2.0 * d),
                    0.0,
                    (x, 0.0),
                    (x + q, 0.0),
                    &[(0.0, white(0.0)), (0.5, white(0.9)), (1.0, white(0.0))],
                );
                a.ui.wake_at(a.t + 1.0 / 60.0);
            }
        }
        if !live || shown || still.is_some() {
            return;
        }
        if let Some(why) = wrong {
            let mid = h * 0.42;
            let s = 44.0 * k;
            a.g.icon("triangle-alert", (w - s) / 2.0, mid - 96.0 * k, s, 1.8, white(0.9));
            let t = a.g.text(
                &format!("{} couldn't be opened", self.thing.title),
                w * 0.1,
                mid - 34.0 * k,
                font(27.0 * k).weight(600).centre().lines(2),
                w * 0.8,
                white(1.0),
            );
            a.g.text(why, w * 0.15, mid - 24.0 * k + t.1, font(16.0 * k).centre().lines(2), w * 0.7, QUIET);
            a.ui.row = 2;
            let y = mid + 50.0 * k + t.1;
            let (one, two) = (128.0 * k, 214.0 * k);
            let x = (w - one - two - 12.0 * k) / 2.0;
            a.small(
                id("web try"),
                r(x, y, one, 42.0 * k),
                "Try again",
                None,
                true,
                act(|a| {
                    a.with_view::<WebPage, _>(|p, a| p.reload(a));
                }),
            );
            a.small(
                id("web other"),
                r(x + one + 12.0 * k, y, two, 42.0 * k),
                "Open in your browser",
                None,
                false,
                act(|a| {
                    a.with_view::<WebPage, _>(|p, a| p.outside(a));
                }),
            );
        } else if a.t - self.since > 0.7 {
            let e = smooth(a.ui.since(self.since, 0.7, 0.4));
            a.g.save();
            a.g.fade(e);
            let turn = (a.t * 1.1) as f32 % 1.0;
            let (cx, cy, q) = (w / 2.0, h * 0.5, 17.0 * k);
            a.g.ring(cx, cy, q, 3.0 * k, white(0.16));
            a.g.save();
            a.g.spin(cx, cy, turn * 360.0);
            a.g.arc(cx, cy, q, 0.28, 3.0 * k, white(1.0));
            a.g.restore();
            a.g.text(&self.thing.title, w * 0.1, cy + q + 18.0 * k, font(17.0 * k).weight(500).centre().lines(1), w * 0.8, white(0.9));
            a.g.restore();
            a.ui.moving = true;
        } else {
            a.ui.wake_at(self.since + 0.7);
        }
    }
    fn typing(&self) -> bool {
        self.address.is_some()
    }
    fn writes(&mut self, _a: &App) -> Option<crate::typing::Writes<'_>> {
        self.address.as_mut().map(crate::typing::Writes::find)
    }
    fn text(&mut self, a: &mut App, t: &str) {
        if let Some(f) = &mut self.address {
            f.put(t);
            f.blink = a.t;
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if let Some(f) = &mut self.address {
            if p.key == Key::Esc {
                self.address = None;
                a.sound(Sound::Close);
            } else if f.key(p, &mut a.os, a.t) == crate::field::Did::Enter {
                self.go_typed(a);
            }
            return true;
        }
        if self.browser() && (p.ctrl && p.key == Key::Char('l') || p.pad && p.key == Key::Char('/')) {
            self.edit_address(a);
            return true;
        }
        if p.ctrl && p.shift && matches!(p.key, Key::Char('k' | 'K')) {
            a.web_clip(self.n);
            return true;
        }
        if self.browser() && p.ctrl && matches!(p.key, Key::Char('t' | 'w') | Key::Tab) {
            match p.key {
                Key::Char('t') => a.browser_new(None),
                Key::Char('w') => a.browser_close(),
                _ => a.browser_next(),
            }
            return true;
        }
        if p.pad {
            let there = a.web.tabs.iter().any(|x| x.n == self.n && x.shown);
            if there {
                match p.key {
                    Key::Left => a.web.send(self.n, "go -1 0"),
                    Key::Right => a.web.send(self.n, "go 1 0"),
                    Key::Up => a.web.send(self.n, "go 0 -1"),
                    Key::Down => a.web.send(self.n, "go 0 1"),
                    Key::Enter => a.web.send(self.n, "click"),
                    Key::Char('q') => self.turn(a, true),
                    Key::Char('e') => self.turn(a, false),
                    _ => return !matches!(p.key, Key::Esc | Key::Char('c' | 'h' | 'j')),
                }
                return true;
            }
            return matches!(p.key, Key::Char('q' | 'e'));
        }
        match p.key {
            Key::Left if p.alt => self.turn(a, true),
            Key::Right if p.alt => self.turn(a, false),
            Key::F(5) => self.reload(a),
            Key::Char('r') if p.ctrl => self.reload(a),
            Key::Char('q' | 'e' | 'x' | 'o') if p.plain() => {}
            _ => return false,
        }
        true
    }
    fn wheel(&mut self, a: &mut App, dx: f32, dy: f32) {
        if a.pad.is_some() {
            a.web.send(self.n, &format!("roll {} {}", dx * 100.0, dy * 100.0));
        }
    }
}
