//! What you've earned in your games, read from the files that Steam keeps on this computer. Nothing is asked of the internet.
pub mod all;
mod cards;
pub use cards::CupFace;
mod page;

use crate::base::*;
use serde_json::Value;
use std::{collections::HashMap, fs, path::Path, sync::Arc};

/// One achievement of a game.
#[derive(Clone, Debug, PartialEq)]
pub struct Cup {
    pub id: String,
    pub name: String,
    pub about: String,
    /// The game doesn't want to give it away before you have it.
    pub hidden: bool,
    pub on: bool,
    /// When you earned it, in the time of this computer. 0 if nobody knows.
    pub when: i64,
    /// How many of all players have it, in percent. Below 0 if that isn't known.
    pub share: f32,
    /// How far you are with something that's counted. need is 0 if nothing is.
    pub have: f32,
    pub need: f32,
}
impl Cup {
    /// Gold for what only few have, bronze for what most have.
    pub fn rank(&self) -> &'static str {
        if self.share < 0.0 || self.share >= 22.0 {
            "bronze"
        } else if self.share >= 7.0 {
            "silver"
        } else {
            "gold"
        }
    }
    pub fn part(&self) -> f32 {
        if self.need > 0.0 { (self.have / self.need).within(0.0, 1.0) } else { 0.0 }
    }
    /// "12 % of players have it"
    pub fn rarity(&self) -> String {
        match self.share {
            s if s < 0.0 => String::new(),
            s if s < 1.0 => "Fewer than 1 % of players have it".into(),
            s => format!("{s:.0} % of players have it"),
        }
    }
    /// When you got it, or how far you are.
    pub fn state(&self, now: i64) -> String {
        if self.on && self.when > 0 {
            format!("Earned {}", crate::media::day_said(self.when, now))
        } else if self.on {
            "Earned".into()
        } else if self.need > 1.0 && self.have > 0.0 {
            format!("{} of {}", whole(self.have), whole(self.need))
        } else {
            "Not yet".into()
        }
    }
}
/// A number the way people write it: 12 500, and 2.5 only if it isn't whole.
fn whole(n: f32) -> String {
    if n.fract().abs() > 0.05 && n < 1000.0 { format!("{n:.1}") } else { crate::base::spaced(n.round() as i64) }
}
/// All achievements of a game.
#[derive(Debug, Default, PartialEq)]
pub struct Cups {
    pub all: Vec<Cup>,
    /// When the files they come from were changed.
    stamp: [i64; 3],
}
impl Cups {
    pub fn earned(&self) -> usize {
        self.all.iter().filter(|c| c.on).count()
    }
    pub fn whole(&self) -> bool {
        self.earned() == self.all.len()
    }
    pub fn part(&self) -> f32 {
        self.earned() as f32 / self.all.len().max(1) as f32
    }
    /// How many gold, silver and bronze ones you have.
    pub fn ranks(&self) -> [usize; 3] {
        ["gold", "silver", "bronze"].map(|r| self.all.iter().filter(|c| c.on && c.rank() == r).count())
    }
    /// What you earned, the latest first.
    pub fn latest(&self) -> Vec<&Cup> {
        let mut l: Vec<&Cup> = self.all.iter().filter(|c| c.on).collect();
        l.sort_by_key(|c| std::cmp::Reverse(c.when));
        l
    }
    /// What you don't have yet: first what's nearly done, then what most players have. Secrets come last.
    pub fn next(&self) -> Vec<&Cup> {
        let near = |c: &Cup| (c.part() * 100.0).max(c.share.max(0.0) * 0.8);
        let mut l: Vec<&Cup> = self.all.iter().filter(|c| !c.on).collect();
        l.sort_by(|a, b| a.hidden.cmp(&b.hidden).then(near(b).total_cmp(&near(a))));
        l
    }
}

/// A value in one of Steam's packed files.
#[derive(Debug)]
enum Val {
    Map(Vec<(String, Val)>),
    Text(String),
    Num(u32),
    Far(f32),
}
impl Val {
    fn get(&self, name: &str) -> Option<&Val> {
        self.map().iter().find(|x| x.0.eq_ignore_ascii_case(name)).map(|x| &x.1)
    }
    fn map(&self) -> &[(String, Val)] {
        if let Val::Map(l) = self { l } else { &[] }
    }
    fn text(&self) -> String {
        match self {
            Val::Text(t) => t.clone(),
            Val::Num(n) => (*n as i32).to_string(),
            Val::Far(f) => f.to_string(),
            Val::Map(_) => String::new(),
        }
    }
    fn number(&self) -> f32 {
        match self {
            Val::Num(n) => *n as i32 as f32,
            Val::Far(f) => *f,
            _ => self.text().trim().parse().unwrap_or(0.0),
        }
    }
    /// The words in English, or in whatever language there is.
    fn words(&self) -> String {
        match self {
            Val::Map(l) => self.get("english").or(l.iter().find(|x| x.0 != "token").map(|x| &x.1)).map_or(String::new(), Val::text),
            _ => self.text(),
        }
        .trim()
        .to_string()
    }
}
/// Reads a packed file from its beginning to its end.
struct Pack<'a> {
    b: &'a [u8],
    at: usize,
}
impl Pack<'_> {
    fn byte(&mut self) -> Option<u8> {
        self.at += 1;
        self.b.get(self.at - 1).copied()
    }
    fn four(&mut self) -> Option<u32> {
        self.at += 4;
        self.b.get(self.at - 4..self.at)?.try_into().ok().map(u32::from_le_bytes)
    }
    fn text(&mut self) -> Option<String> {
        let rest = self.b.get(self.at..)?;
        let n = rest.iter().position(|c| *c == 0)?;
        self.at += n + 1;
        Some(String::from_utf8_lossy(&rest[..n]).into_owned())
    }
    fn map(&mut self, deep: usize) -> Option<Val> {
        if deep > 24 {
            return None;
        }
        let mut l = vec![];
        while let Some(t) = self.byte() {
            if t == 8 || t == 11 {
                break;
            }
            let name = self.text()?;
            let v = match t {
                0 => self.map(deep + 1)?,
                1 => Val::Text(self.text()?),
                2 | 4 | 6 => Val::Num(self.four()?),
                3 => Val::Far(f32::from_bits(self.four()?)),
                7 | 10 => {
                    let low = self.four()?;
                    self.four()?;
                    Val::Num(low)
                }
                _ => return None,
            };
            l.push((name, v));
        }
        Some(Val::Map(l))
    }
}
fn unpack(b: &[u8]) -> Option<Val> {
    Pack { b, at: 0 }.map(0)
}

/// Reads what a game has to earn, and what you have. old is what was read before: it's used again if nothing has changed.
/// root is Steam's folder, user the folder of whoever is signed in, and game the number of the game.
pub fn read(root: &Path, user: &str, game: &str, old: Option<&Arc<Cups>>) -> Option<Arc<Cups>> {
    let stats = root.join("appcache\\stats");
    let files = [
        stats.join(format!("UserGameStatsSchema_{game}.bin")),
        stats.join(format!("UserGameStats_{user}_{game}.bin")),
        root.join("userdata").join(user).join(format!("config\\librarycache\\{game}.json")),
    ];
    let stamp = files.each_ref().map(|f| crate::things::time_of(f));
    if let Some(o) = old
        && o.stamp == stamp
    {
        return Some(o.clone());
    }
    let mut all = fs::read(&files[0]).ok().and_then(|b| unpack(&b)).map_or(vec![], |plan| {
        let mine = fs::read(&files[1]).ok().and_then(|b| unpack(&b));
        packed(&plan, mine.as_ref())
    });
    if let Some(v) = fs::read(&files[2]).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
        listed(&v, &mut all);
    }
    (!all.is_empty()).then(|| Arc::new(Cups { all, stamp }))
}
/// The plan of a game says what there is, and your own file which of it you have.
fn packed(plan: &Val, mine: Option<&Val>) -> Vec<Cup> {
    let none = Val::Map(vec![]);
    let stats = plan.map().iter().find_map(|x| x.1.get("stats")).unwrap_or(&none);
    let mine = mine.and_then(|m| m.get("cache")).unwrap_or(&none);
    let count = |name: &str| -> f32 {
        let Some((n, s)) = stats.map().iter().find(|s| s.1.get("name").is_some_and(|n| n.text() == name)) else { return 0.0 };
        let far = s.get("type").is_some_and(|t| ["FLOAT", "2", "AVGRATE", "3"].contains(&t.text().as_str()));
        match mine.get(n).and_then(|m| m.get("data")) {
            Some(Val::Num(x)) if far => f32::from_bits(*x),
            Some(v) => v.number(),
            None => 0.0,
        }
    };
    let mut all = vec![];
    for (n, s) in stats.map() {
        let Some(bits) = s.get("bits") else { continue };
        let have = mine.get(n);
        let set = match have.and_then(|h| h.get("data")) {
            Some(Val::Num(x)) => *x,
            _ => 0,
        };
        let times = have.and_then(|h| h.get("AchievementTimes"));
        for (bit, x) in bits.map() {
            let Ok(at) = bit.parse::<u32>() else { continue };
            let show = x.get("display").unwrap_or(&none);
            let mut c = Cup {
                id: x.get("name").map_or(String::new(), Val::text),
                name: show.get("name").map_or(String::new(), Val::words),
                about: show.get("desc").map_or(String::new(), Val::words),
                hidden: show.get("hidden").is_some_and(|h| h.number() > 0.0),
                on: at < 32 && set >> at & 1 == 1,
                when: 0,
                share: -1.0,
                have: 0.0,
                need: 0.0,
            };
            if c.name.is_empty() {
                c.name = c.id.replace('_', " ");
            }
            if let Some(Val::Num(t)) = times.and_then(|t| t.get(bit)) {
                (c.on, c.when) = (true, local(*t as i64));
            }
            if let Some(p) = x.get("progress") {
                let low = p.get("min_val").map_or(0.0, Val::number);
                c.need = p.get("max_val").map_or(0.0, Val::number) - low;
                if let Some(v) = p.get("value").and_then(|v| v.get("operand1")) {
                    c.have = (count(&v.text()) - low).max(0.0).min(c.need);
                }
            }
            all.push(c);
        }
    }
    all
}
/// Steam's list for its own library says how many players have each one. It isn't always complete.
fn listed(v: &Value, all: &mut Vec<Cup>) {
    let mut at: HashMap<String, usize> = all.iter().enumerate().map(|(i, c)| (c.id.clone(), i)).collect();
    let alone = all.is_empty();
    let mut take = |x: &Value| {
        let s = |k: &str| x[k].as_str().unwrap_or("").trim().to_string();
        let f = |k: &str| x[k].as_f64().unwrap_or(0.0) as f32;
        let key = s("strID");
        let i = match at.get(&key) {
            Some(i) => *i,
            None if alone && !key.is_empty() => {
                at.insert(key.clone(), all.len());
                let hidden = x["bHidden"].as_bool().unwrap_or(false);
                let (name, about) = (s("strName"), s("strDescription"));
                all.push(Cup { id: key, name, about, hidden, on: false, when: 0, share: -1.0, have: 0.0, need: 0.0 });
                all.len() - 1
            }
            None => return,
        };
        let c = &mut all[i];
        if f("flAchieved") > 0.0 {
            c.share = f("flAchieved");
        }
        if x["bAchieved"].as_bool() == Some(true) {
            c.on = true;
            if let Some(t) = x["rtUnlocked"].as_i64().filter(|t| *t > 0 && c.when == 0) {
                c.when = local(t);
            }
        }
        if c.need == 0.0 && f("flMaxProgress") > f("flMinProgress") {
            c.need = f("flMaxProgress") - f("flMinProgress");
            c.have = (f("flCurrentProgress") - f("flMinProgress")).max(0.0).min(c.need);
        }
    };
    for part in v.as_array().into_iter().flatten() {
        let data = &part[1]["data"];
        match part[0].as_str() {
            Some("achievements") => {
                for k in ["vecHighlight", "vecUnachieved", "vecAchievedHidden"] {
                    data[k].as_array().into_iter().flatten().for_each(&mut take);
                }
            }
            Some("achievementmap") => {
                let inner = data.as_str().and_then(|t| serde_json::from_str::<Value>(t).ok());
                for game in inner.as_ref().unwrap_or(data).as_array().into_iter().flatten() {
                    game[1].as_array().into_iter().flatten().for_each(|x| take(&x[1]));
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(b: &mut Vec<u8>, t: &str) {
        b.extend(t.as_bytes());
        b.push(0);
    }
    fn open(b: &mut Vec<u8>, t: &str) {
        b.push(0);
        text(b, t);
    }
    fn said(b: &mut Vec<u8>, k: &str, v: &str) {
        b.push(1);
        text(b, k);
        text(b, v);
    }
    fn num(b: &mut Vec<u8>, k: &str, v: u32) {
        b.push(2);
        text(b, k);
        b.extend(v.to_le_bytes());
    }
    fn plan() -> Vec<u8> {
        let mut b = vec![];
        open(&mut b, "9");
        open(&mut b, "stats");
        open(&mut b, "1");
        said(&mut b, "type", "INT");
        said(&mut b, "name", "steps");
        b.push(8);
        open(&mut b, "2");
        open(&mut b, "bits");
        for (i, n) in ["first", "walker", "secret"].into_iter().enumerate() {
            open(&mut b, &i.to_string());
            said(&mut b, "name", n);
            open(&mut b, "display");
            open(&mut b, "name");
            said(&mut b, "german", "Anders");
            said(&mut b, "english", &capital(n));
            b.push(8);
            said(&mut b, "desc", "What to do");
            num(&mut b, "hidden", (n == "secret") as u32);
            b.push(8);
            if n == "walker" {
                open(&mut b, "progress");
                num(&mut b, "min_val", 0);
                said(&mut b, "max_val", "500");
                open(&mut b, "value");
                said(&mut b, "operation", "statvalue");
                said(&mut b, "operand1", "steps");
                b.extend([8, 8]);
            }
            b.push(8);
        }
        b.extend([8, 8, 8, 8, 8]);
        b
    }
    fn mine() -> Vec<u8> {
        let mut b = vec![];
        open(&mut b, "cache");
        open(&mut b, "1");
        num(&mut b, "data", 320);
        b.push(8);
        open(&mut b, "2");
        num(&mut b, "data", 1);
        open(&mut b, "AchievementTimes");
        num(&mut b, "0", 1_766_000_000);
        b.extend([8, 8, 8, 8]);
        b
    }
    #[test]
    fn reads_packed_files() {
        let all = packed(&unpack(&plan()).unwrap(), unpack(&mine()).as_ref());
        assert_eq!(
            all.iter().map(|c| (c.name.as_str(), c.on, c.hidden)).collect::<Vec<_>>(),
            [("First", true, false), ("Walker", false, false), ("Secret", false, true)]
        );
        assert!(all[0].when > 1_765_900_000);
        assert_eq!((all[1].have, all[1].need), (320.0, 500.0));
        assert_eq!(all[1].state(0), "320 of 500");
    }
    #[test]
    fn broken_files_do_no_harm() {
        let whole = plan();
        for n in 0..whole.len() {
            let _ = unpack(&whole[..n]).map(|v| packed(&v, None));
            let mut b = whole.clone();
            b[n] = b[n].wrapping_add(7);
            let _ = unpack(&b).map(|v| packed(&v, unpack(&whole[..n]).as_ref()));
        }
        assert!(unpack(&[0, 65].repeat(200)).is_none());
    }
    #[test]
    fn says_how_rare() {
        let mut all = packed(&unpack(&plan()).unwrap(), None);
        let map = r#"[[9,[["first",{"strID":"first","flAchieved":81.5}],["walker",{"strID":"walker","flAchieved":12.0}],["x",{"strID":"x","flAchieved":2}]]]]"#;
        let v = serde_json::json!([
            ["achievements", {"data": {"vecHighlight": [{"strID": "secret", "flAchieved": 0.4, "bAchieved": true, "rtUnlocked": 1766000000}]}}],
            ["achievementmap", {"data": map}]
        ]);
        listed(&v, &mut all);
        assert_eq!(all.iter().map(|c| c.rank()).collect::<Vec<_>>(), ["bronze", "silver", "gold"]);
        assert_eq!(all.len(), 3);
        assert!(all[2].on && all[2].when > 0);
        assert_eq!(all[2].rarity(), "Fewer than 1 % of players have it");
        let cups = Cups { all, stamp: [0; 3] };
        assert_eq!(cups.earned(), 1);
        assert_eq!(cups.next()[0].id, "first");
    }
}
