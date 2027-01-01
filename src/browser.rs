//! The Browser: a start page with your sites, and an address you can type at the top. Its pages are the app's usual web pages, with
//! the ads kept out (see [`crate::shield`]).
use crate::{app::*, ask::coded, things::Sort, ui::*};
use std::{fs, rc::Rc};

pub const BROWSER: &str = "browser";

/// Where typing something in the address bar leads: an address, or a search for it.
pub fn address_of(typed: &str, engine: &str) -> Option<String> {
    let t = typed.trim();
    if t.is_empty() {
        return None;
    }
    let low = t.to_lowercase();
    if ["http://", "https://", "file://"].iter().any(|s| low.starts_with(s)) {
        return Some(t.into());
    }
    let first = t.split(['/', '?', '#']).next().unwrap_or("");
    let local = first == "localhost" || first.starts_with("localhost:");
    let named = first.split('.').count() > 1 && first.split('.').all(|p| !p.is_empty()) && !t.contains(' ');
    Some(match (local, named) {
        (true, _) => format!("http://{t}"),
        (_, true) => format!("https://{t}"),
        _ => format!("{}{}", search_at(engine), coded(t)),
    })
}
fn search_at(engine: &str) -> &'static str {
    crate::ask::WEB.iter().find(|w| w.1 == engine).map_or(crate::ask::WEB[0].2, |w| w.2)
}
fn safe(t: &str) -> String {
    t.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// The start page: a box to search from, and your sites.
fn start_page(engine: &str, sites: &[(String, String)]) -> String {
    let tiles: String = sites
        .iter()
        .map(|(name, to)| {
            let letter = name.chars().next().unwrap_or('?').to_uppercase().to_string();
            format!("<a href=\"{}\"><b>{}</b><span>{}</span></a>", safe(to), safe(&letter), safe(name))
        })
        .collect();
    format!(
        "<!doctype html><meta charset=utf-8><title>Browser</title><style>
html,body{{margin:0;height:100%;background:radial-gradient(120% 90% at 50% 0,#1b2a44,#080c14 70%);color:#eef2f8;font:16px 'Segoe UI Variable','Segoe UI',sans-serif}}
main{{max-width:760px;margin:0 auto;padding:16vh 24px 40px;text-align:center}}
h1{{font-weight:300;font-size:40px;margin:0 0 28px;letter-spacing:1px}}
input{{width:100%;box-sizing:border-box;padding:16px 24px;border-radius:30px;border:1px solid #ffffff2a;background:#ffffff10;color:inherit;font:inherit;font-size:18px;outline:none}}
input:focus{{border-color:#fff8;background:#ffffff18}}
nav{{display:flex;flex-wrap:wrap;gap:14px;justify-content:center;margin-top:44px}}
a{{width:104px;padding:14px 6px;border-radius:16px;color:inherit;text-decoration:none;display:flex;flex-direction:column;align-items:center;gap:10px}}
a:hover,a:focus{{background:#ffffff14;outline:none}}
b{{width:52px;height:52px;border-radius:14px;display:grid;place-items:center;background:#ffffff16;font-weight:600;font-size:22px}}
span{{font-size:13px;max-width:100%;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}}
</style><main><h1>Where to?</h1><form><input autofocus placeholder=\"Search, or type an address\" aria-label=\"Search or address\"></form><nav>{tiles}</nav></main>
<script>
document.querySelector('form').addEventListener('submit', e => {{
  e.preventDefault();
  const t = document.querySelector('input').value.trim();
  if (!t) return;
  location.href = /^https?:\\/\\//i.test(t) ? t : /^[^\\s\\/]+\\.[^\\s\\/]+(\\/\\S*)?$/.test(t) ? 'https://' + t : {search} + encodeURIComponent(t);
}});
</script>",
        search = serde_json::to_string(search_at(engine)).unwrap_or_default()
    )
}

/// So many pages at once.
pub const TABS: usize = 6;

pub fn is_browser(id: &str) -> bool {
    id == BROWSER || id.strip_prefix(BROWSER).is_some_and(|rest| rest.starts_with(':'))
}

impl App {
    /// A new page in the Browser.
    pub fn browser_new(&mut self, at: Option<&str>) {
        let open = self.web.browser_tabs();
        if open.len() >= TABS {
            return self.toasts.problem("That's six pages already. Close one first (Ctrl+W).");
        }
        let free = (2..).map(|k| format!("{BROWSER}:{k}")).find(|id| !open.iter().any(|t| t.0 == *id)).unwrap_or_default();
        let id = if open.iter().any(|t| t.0 == BROWSER) { free } else { BROWSER.to_string() };
        if !open.is_empty() {
            self.s.add("tabs");
        }
        self.browse(&id, at);
    }
    /// Shows an address in the Browser: on a new page, or on the one that's up when there's no room for more.
    pub fn browser_show(&mut self, url: &str) {
        if self.web.browser_tabs().len() < TABS {
            return self.browser_new(Some(url));
        }
        let now = self.web.open_id().filter(|id| is_browser(id)).unwrap_or_else(|| BROWSER.into());
        self.browse(&now, Some(url));
    }
    /// The next page along, round to the first.
    pub fn browser_next(&mut self) {
        let open = self.web.browser_tabs();
        let now = self.web.open_id().and_then(|id| open.iter().position(|t| t.0 == id)).unwrap_or(0);
        if open.len() > 1 {
            let next = open[(now + 1) % open.len()].0.clone();
            self.browse(&next, None);
        }
    }
    /// Closes the page on the screen; with the last one, the Browser.
    pub fn browser_close(&mut self) {
        let open = self.web.browser_tabs();
        let Some(i) = self.web.open_id().and_then(|id| open.iter().position(|t| t.0 == id)) else { return };
        if open.len() == 1 {
            let n = open[i].1;
            self.back();
            self.web.stop(n);
            return;
        }
        let next = open[if i + 1 < open.len() { i + 1 } else { i - 1 }].0.clone();
        let n = open[i].1;
        self.browse(&next, None);
        self.web.stop(n);
    }
    /// The Browser, where you left it.
    pub fn open_browser(&mut self) {
        if self.top_view().is_some_and(|v| v.name() == "web") && self.web.open_id().is_some_and(|id| is_browser(&id)) {
            return;
        }
        self.s.add("browser");
        // The page of it you were on last, if it's still there.
        let id = self.web.open_id().filter(|id| is_browser(id)).or_else(|| self.web.browser_tabs().first().map(|t| t.0.clone()));
        self.browse(id.as_deref().unwrap_or(BROWSER), None);
    }
    /// Opens one page of the Browser: a new one begins at the start page, or at an address.
    pub fn browse(&mut self, tab: &str, at: Option<&str>) {
        let mut sites: Vec<(String, String)> = self
            .things
            .own
            .iter()
            .chain(&self.things.players)
            .filter(|t| t.sort == Sort::Site)
            .map(|t| (t.title.clone(), t.target.clone()))
            .collect();
        for (name, to) in
            [("Google", "https://www.google.com/"), ("YouTube", "https://www.youtube.com/"), ("Wikipedia", "https://wikipedia.org/")]
        {
            if !sites.iter().any(|s| s.0.eq_ignore_ascii_case(name)) {
                sites.push((name.into(), to.into()));
            }
        }
        sites.truncate(12);
        let dir = self.data.join("browser");
        let file = std::path::absolute(dir.join("start.html")).unwrap_or_else(|_| dir.join("start.html"));
        if let Err(e) = fs::create_dir_all(&dir).and_then(|_| fs::write(&file, start_page(&self.s.engine, &sites))) {
            return self.toasts.with("triangle-alert", format!("The Browser couldn't be started: {e}"), Act::None);
        }
        let own = crate::store::Own {
            target: crate::web::file_address(&file.to_string_lossy()),
            title: "Browser".into(),
            kind: "site".into(),
            ..Default::default()
        };
        let mut page = crate::things::own_thing(&own, self.now, &self.data);
        page.id = tab.into();
        page.about = "Browse the internet, without ads".into();
        self.show_main();
        self.open_web(&Rc::new(page), at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_you_type_becomes_an_address_or_a_search() {
        let at = |t| address_of(t, "Google").unwrap();
        assert_eq!(at("bbc.co.uk"), "https://bbc.co.uk");
        assert_eq!(at("https://example.org/a b"), "https://example.org/a b");
        assert_eq!(at("localhost:8000/x"), "http://localhost:8000/x");
        assert_eq!(at("cats and dogs"), "https://www.google.com/search?q=cats%20and%20dogs");
        assert_eq!(at("what is 2.5"), "https://www.google.com/search?q=what%20is%202.5");
        assert!(address_of("   ", "Google").is_none());
        assert!(address_of("hello", "DuckDuckGo").unwrap().starts_with("https://duckduckgo.com"));
    }
}
