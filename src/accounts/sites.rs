//! Which website is which, and what shows that you're signed in to it.
use super::firefox::Cookie;
use std::collections::BTreeMap;

/// Its name, its addresses, and what it keeps when you're signed in. An address that ends in .* has any ending, and a sign with a =
/// has to have that value.
type Known = (&'static str, &'static [&'static str], &'static [&'static str]);
const KNOWN: &[Known] = &[
    ("Google and YouTube", &["google.*", "youtube.com"], &["SID", "SAPISID", "LOGIN_INFO"]),
    ("Spotify", &["spotify.com"], &["sp_dc"]),
    ("SoundCloud", &["soundcloud.com"], &["oauth_token"]),
    ("Instagram", &["instagram.com"], &["sessionid"]),
    ("Pinterest", &["pinterest.*"], &["_auth=1"]),
    ("Reddit", &["reddit.com"], &["reddit_session"]),
    ("TikTok", &["tiktok.com"], &["sessionid", "sid_tt"]),
    ("Facebook", &["facebook.com", "messenger.com"], &["c_user"]),
    ("X", &["x.com", "twitter.com"], &["auth_token"]),
    ("Threads", &["threads.net", "threads.com"], &["sessionid"]),
    ("Bluesky", &["bsky.app"], &[]),
    ("LinkedIn", &["linkedin.com"], &["li_at"]),
    ("Tumblr", &["tumblr.com"], &["logged_in=1"]),
    ("Twitch", &["twitch.tv"], &["auth-token"]),
    ("Netflix", &["netflix.com"], &["NetflixId"]),
    ("Crunchyroll", &["crunchyroll.com"], &["etp_rt"]),
    ("Bandcamp", &["bandcamp.com"], &["identity"]),
    ("Deezer", &["deezer.com"], &["arl"]),
    ("Last.fm", &["last.fm"], &["sessionid"]),
    ("Vimeo", &["vimeo.com"], &["is_logged_in=1"]),
    ("Figma", &["figma.com"], &["__Host-figma.authn"]),
    ("Adobe and Behance", &["adobe.com", "behance.net"], &[]),
    ("Canva", &["canva.com"], &["CAZ", "CAU"]),
    ("Notion", &["notion.so", "notion.com"], &["token_v2"]),
    ("Dribbble", &["dribbble.com"], &[]),
    ("ArtStation", &["artstation.com"], &[]),
    ("DeviantArt", &["deviantart.com"], &["auth", "auth_secure"]),
    ("Sketchfab", &["sketchfab.com"], &[]),
    ("World Anvil", &["worldanvil.com"], &[]),
    ("GitHub", &["github.com"], &["user_session", "logged_in=yes"]),
    ("Steam", &["steampowered.com", "steamcommunity.com"], &["steamLoginSecure"]),
    ("Epic Games", &["epicgames.com"], &["EPIC_SSO", "REFRESH_EPIC_EG1"]),
    ("PlayStation", &["playstation.com", "sony.com"], &["npsso"]),
    ("itch.io", &["itch.io"], &["itchio"]),
    (
        "Microsoft",
        &["live.com", "microsoft.com", "microsoftonline.com", "office.com", "outlook.com", "xbox.com", "bing.com"],
        &["ESTSAUTHPERSISTENT", "RPSSecAuth", "MSPAuth", "WLSSC"],
    ),
    ("Amazon", &["amazon.*", "primevideo.com"], &["at-*", "sess-at-*"]),
    ("ChatGPT", &["chatgpt.com", "openai.com"], &["__Secure-next-auth.session-token*"]),
    ("Claude", &["claude.ai", "claude.com"], &["sessionKey"]),
    ("Duolingo", &["duolingo.com"], &["jwt_token"]),
    ("Wikipedia", &["wikipedia.org", "wikimedia.org"], &["centralauth_User"]),
    ("Patreon", &["patreon.com"], &["session_id"]),
    ("Goodreads", &["goodreads.com"], &["at-main", "sess-at-main"]),
    ("MyAnimeList", &["myanimelist.net"], &["is_logged_in=1"]),
    ("Dropbox", &["dropbox.com"], &[]),
    ("Trello", &["trello.com", "atlassian.com"], &["cloud.session.token"]),
    ("Slack", &["slack.com"], &["d"]),
];
/// These keep the sign-in somewhere else, where it can't be brought over from.
const ELSEWHERE: [(&str, &str); 5] = [
    ("Discord", "discord.com"),
    ("WhatsApp", "whatsapp.com"),
    ("Telegram", "telegram.org"),
    ("Tidal", "tidal.com"),
    ("Disney+", "disneyplus.com"),
];
/// For adverts, statistics and to keep robots out. Nobody needs these here.
const BORING: [&str; 33] = [
    "_ga",
    "_gid",
    "_gat",
    "_gcl_",
    "_fbp",
    "_fbc",
    "__gads",
    "__gpi",
    "__eoi",
    "_hj",
    "_uet",
    "_clck",
    "_clsk",
    "_scid",
    "_tt_",
    "_ttp",
    "ajs_",
    "amplitude_",
    "mp_",
    "_dd_s",
    "__qca",
    "_pk_",
    "cf_clearance",
    "__cf_bm",
    "_cfuvid",
    "datadome",
    "_abck",
    "bm_",
    "ak_bmsc",
    "incap_ses",
    "visid_incap",
    "nlbi_",
    "IDE",
];

/// What a website is called without what stands in front of it: music.youtube.com is youtube.com.
pub fn end_of(host: &str) -> String {
    /// Endings that have another one in front, like .co.uk.
    const DOUBLE: [&str; 22] = [
        "co", "com", "org", "net", "edu", "ac", "gov", "gob", "gouv", "go", "ne", "or", "mil", "sch", "nhs", "ltd", "plc", "nom", "web",
        "art", "info", "asn",
    ];
    /// Under these everybody has a website of their own.
    const SHARED: [&str; 11] = [
        "github.io",
        "gitlab.io",
        "blogspot.com",
        "wordpress.com",
        "netlify.app",
        "vercel.app",
        "pages.dev",
        "web.app",
        "herokuapp.com",
        "itch.io",
        "myshopify.com",
    ];
    let h = host.trim_matches('.').to_lowercase();
    let p: Vec<&str> = h.split('.').collect();
    if p.iter().all(|x| x.parse::<u8>().is_ok()) {
        return h;
    }
    let last = |n: usize| p[p.len().saturating_sub(n)..].join(".");
    let n = if p.len() > 2 && (p[p.len() - 1].len() == 2 && DOUBLE.contains(&p[p.len() - 2]) || SHARED.contains(&last(2).as_str())) {
        3
    } else {
        2
    };
    last(n)
}
fn is(end: &str, pattern: &str) -> bool {
    match pattern.strip_suffix(".*") {
        Some(p) => end.split('.').next() == Some(p),
        None => end == pattern,
    }
}
fn known(end: &str) -> Option<&'static Known> {
    KNOWN.iter().find(|k| k.1.iter().any(|p| is(end, p)))
}
/// The website an address belongs to, by the name it has in the list.
pub fn key_of(host: &str) -> String {
    let e = end_of(host);
    known(&e).map_or(e, |k| k.0.into())
}
/// Whether something of a host belongs to that website.
pub fn belongs(host: &str, key: &str) -> bool {
    key_of(host) == key
}
/// The address where a website begins.
pub fn door(key: &str) -> String {
    let known = KNOWN.iter().find(|k| k.0 == key);
    let end = match key {
        "Google and YouTube" => "youtube.com".to_string(),
        "Spotify" => "open.spotify.com".into(),
        _ => known.map_or(key.to_string(), |k| k.1[0].replace(".*", ".com")),
    };
    format!("https://{end}/")
}

pub struct Site {
    /// Its name if it's known, else its address.
    pub key: String,
    pub known: bool,
    pub seen: i64,
    pub cookies: Vec<Cookie>,
}
fn sign(c: &Cookie, s: &str) -> bool {
    match (s.split_once('='), s.strip_suffix('*')) {
        (Some((n, v)), _) => c.name == n && c.value == v,
        (_, Some(p)) => c.name.starts_with(p),
        _ => c.name == s && !c.value.is_empty(),
    }
}
/// For websites that aren't known: something long that the page can't read, with a name that sounds like you.
fn likely(c: &Cookie, now: i64) -> bool {
    const YOU: [&str; 15] = [
        "sess", "sid", "auth", "token", "login", "logged", "user", "account", "jwt", "remember", "identity", "sso", "member", "uid",
        "ticket",
    ];
    const NOT: [&str; 9] = ["csrf", "xsrf", "visit", "guest", "anon", "device", "consent", "nonce", "affinity"];
    let n = c.name.to_lowercase();
    c.hidden && c.value.len() >= 16 && c.until > now + 86_400 && YOU.iter().any(|w| n.contains(w)) && !NOT.iter().any(|w| n.contains(w))
}
/// The websites that remember you, the well-known ones first, and the names of those that can't be brought over.
pub fn sort(all: Vec<Cookie>, now: i64) -> (Vec<Site>, Vec<&'static str>) {
    let mut l: BTreeMap<String, Vec<Cookie>> = BTreeMap::new();
    let mut elsewhere = vec![];
    for c in all {
        if BORING.iter().any(|b| c.name.starts_with(b)) {
            continue;
        }
        let end = end_of(&c.host);
        if let Some(e) = ELSEWHERE.iter().find(|e| e.1 == end) {
            if !elsewhere.contains(&e.0) {
                elsewhere.push(e.0);
            }
            continue;
        }
        l.entry(known(&end).map_or(end, |k| k.0.into())).or_default().push(c);
    }
    let mut l: Vec<Site> = l
        .into_iter()
        .filter_map(|(key, cookies)| {
            let k = KNOWN.iter().find(|k| k.0 == key);
            let signs = k.map_or(&[][..], |k| k.2);
            let you = if signs.is_empty() {
                cookies.iter().any(|c| likely(c, now))
            } else {
                cookies.iter().any(|c| signs.iter().any(|s| sign(c, s)))
            };
            let seen = cookies.iter().map(|c| c.seen).max().unwrap_or(0);
            // What you haven't used for half a year has forgotten you as well.
            (you && now - seen < 183 * 86_400).then_some(Site { key, known: k.is_some(), seen, cookies })
        })
        .collect();
    l.sort_by(|a, b| b.known.cmp(&a.known).then(b.seen.cmp(&a.seen)).then(a.key.cmp(&b.key)));
    l.truncate(120);
    elsewhere.sort();
    (l, elsewhere)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_a_website_is_called() {
        for (h, e) in [
            ("www.spotify.com", "spotify.com"),
            (".music.youtube.com", "youtube.com"),
            ("shop.bbc.co.uk", "bbc.co.uk"),
            ("www.ibm.de", "ibm.de"),
            ("me.github.io", "me.github.io"),
            ("127.0.0.1", "127.0.0.1"),
            ("localhost", "localhost"),
            ("moodle.uni.ac.cy", "uni.ac.cy"),
        ] {
            assert_eq!(end_of(h), e);
        }
        assert_eq!(key_of("accounts.google.gr"), "Google and YouTube");
        assert_eq!(key_of("www.google-shop.com"), "google-shop.com");
        assert_eq!(door("Pinterest"), "https://pinterest.com/");
        assert_eq!(door("zoo.example"), "https://zoo.example/");
        assert!(belongs(".open.spotify.com", "Spotify") && !belongs("notspotify.com", "Spotify"));
    }
    #[test]
    fn names_are_only_there_once() {
        let mut l: Vec<&str> = KNOWN.iter().map(|k| k.0).collect();
        l.sort();
        l.dedup();
        assert_eq!(l.len(), KNOWN.len());
    }
}
