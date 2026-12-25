//! Puts what websites remember into the app's own browser, and takes it out again. It needs a page for that, which nobody sees and which
//! is gone a moment later.
use super::{
    firefox::{Asks, Cookie},
    sites::belongs,
};
use crate::{
    app::App,
    web::{Says, say},
};
use std::collections::{BTreeMap, VecDeque};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    Win32::Foundation::E_POINTER,
    core::{Error, HSTRING, Interface, PCWSTR, PWSTR, Result},
};

pub enum Job {
    Put(Vec<Cookie>),
    /// Forgets a website, by its name in the list.
    Out(String),
    All,
}
/// What came of it.
#[derive(Debug, PartialEq)]
pub enum Did {
    /// For each website how much of it arrived.
    Put(BTreeMap<String, usize>),
    Out(String, usize),
    All,
    Failed,
}
#[derive(Default)]
pub struct Jar {
    jobs: VecDeque<Job>,
    hand: Option<ICoreWebView2Controller>,
    making: bool,
    busy: bool,
    /// When the last one was finished.
    done: f64,
}
impl Jar {
    pub fn on(&self) -> bool {
        self.making || self.busy || self.hand.is_some() || !self.jobs.is_empty()
    }
}
unsafe fn text(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    unsafe { crate::web::got(f) }
}
/// Everything that's in the list the engine gives.
unsafe fn each(l: Option<ICoreWebView2CookieList>, mut f: impl FnMut(&ICoreWebView2Cookie)) {
    unsafe {
        let Some(l) = l else { return };
        let mut n = 0;
        let _ = l.Count(&mut n);
        for i in 0..n {
            if let Ok(c) = l.GetValueAtIndex(i) {
                f(&c);
            }
        }
    }
}
unsafe fn put(m: &ICoreWebView2CookieManager, c: &Cookie) -> Result<()> {
    unsafe {
        let [name, value, host, path] = [&c.name, &c.value, &c.host, &c.path].map(HSTRING::from);
        let k = m.CreateCookie(&name, &value, &host, &path)?;
        k.SetExpires(c.until as f64)?;
        k.SetIsHttpOnly(c.hidden)?;
        k.SetIsSecure(c.secure)?;
        k.SetSameSite(match c.from {
            Asks::Any => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_NONE,
            Asks::Links => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_LAX,
            Asks::Own => COREWEBVIEW2_COOKIE_SAME_SITE_KIND_STRICT,
        })?;
        m.AddOrUpdateCookie(&k)
    }
}
unsafe fn work(v: &ICoreWebView2, j: Job) -> Result<()> {
    unsafe {
        let m = v.cast::<ICoreWebView2_2>()?.CookieManager()?;
        match j {
            Job::Put(l) => {
                for c in &l {
                    // A single one that's refused is no reason to leave out the others.
                    let _ = put(&m, c);
                }
                m.GetCookies(
                    PCWSTR::null(),
                    &GetCookiesCompletedHandler::create(Box::new(move |_, there| {
                        let mut n = BTreeMap::new();
                        each(there, |k| {
                            let (name, host) = (text(|p| k.Name(p)), text(|p| k.Domain(p)));
                            if let Some(c) = l.iter().find(|c| c.name == name && c.host == host)
                                && text(|p| k.Value(p)) == c.value
                            {
                                *n.entry(super::sites::key_of(&host)).or_insert(0) += 1;
                            }
                        });
                        say(Says::Jar(Did::Put(n)));
                        Ok(())
                    })),
                )
            }
            Job::Out(key) => {
                let m2 = m.clone();
                m.GetCookies(
                    PCWSTR::null(),
                    &GetCookiesCompletedHandler::create(Box::new(move |_, there| {
                        let mut n = 0;
                        each(there, |k| {
                            if belongs(&text(|p| k.Domain(p)), &key) && m2.DeleteCookie(k).is_ok() {
                                n += 1;
                            }
                        });
                        say(Says::Jar(Did::Out(key, n)));
                        Ok(())
                    })),
                )
            }
            Job::All => v.cast::<ICoreWebView2_13>()?.Profile()?.cast::<ICoreWebView2Profile2>()?.ClearBrowsingData(
                COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_PROFILE,
                &ClearBrowsingDataCompletedHandler::create(Box::new(|r| {
                    say(Says::Jar(if r.is_ok() { Did::All } else { Did::Failed }));
                    Ok(())
                })),
            ),
        }
    }
}
impl App {
    pub fn jar(&mut self, j: Job) {
        self.web.jar.jobs.push_back(j);
        self.tend_jar();
    }
    /// The page for it is there, or it can't be made.
    pub fn jar_made(&mut self, r: Result<ICoreWebView2Controller>) {
        let j = &mut self.web.jar;
        j.making = false;
        match r {
            Ok(c) => {
                unsafe {
                    let _ = c.SetIsVisible(false);
                }
                j.hand = Some(c);
                self.tend_jar();
            }
            Err(e) => self.jar_failed(e),
        }
    }
    pub fn jar_failed(&mut self, e: Error) {
        self.log.push(format!("accounts: {e}"));
        let j = &mut self.web.jar;
        (j.making, j.busy) = (false, false);
        j.jobs.clear();
        self.jar_did(Did::Failed);
    }
    pub fn jar_did(&mut self, d: Did) {
        let j = &mut self.web.jar;
        (j.busy, j.done) = (false, self.t);
        self.accounts_did(d);
        self.tend_jar();
    }
    /// Does what's next, and puts the page away when nothing is.
    pub fn tend_jar(&mut self) {
        let t = self.t;
        let j = &mut self.web.jar;
        if j.busy || j.making || !j.on() {
            return;
        }
        let Some(hand) = &j.hand else {
            j.making = true;
            return self.need_page();
        };
        if let Some(job) = j.jobs.pop_front() {
            j.busy = true;
            let r = unsafe { hand.CoreWebView2().and_then(|v| work(&v, job)) };
            if let Err(e) = r {
                self.jar_failed(e);
            }
        } else if t - j.done > 1.5 {
            if let Some(c) = j.hand.take() {
                unsafe {
                    let _ = c.Close();
                }
            }
            self.web.rest();
        } else {
            self.ui.wake_at(j.done + 1.6);
        }
    }
}
/// For the engine's answer to making a page.
pub fn made(r: Result<()>, c: Option<ICoreWebView2Controller>) -> Says {
    Says::Hand(r.and_then(|_| c.ok_or(Error::from(E_POINTER))))
}
