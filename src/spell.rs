//! Spelling, checked by Windows' own dictionaries. Nothing leaves the computer.
use crate::vault::Vault;
use std::{
    collections::{HashMap, HashSet},
    hash::{Hash, Hasher},
    rc::Rc,
};
use windows::{
    Win32::{Globalization::*, System::Com::*},
    core::*,
};

#[derive(Default)]
pub struct Spell {
    all: Vec<ISpellChecker>,
    begun: bool,
    seen: HashMap<u64, Rc<Vec<(u32, u32)>>>,
    names: HashSet<String>,
    pub learned: Vec<String>,
}
impl Spell {
    fn begin(&mut self) {
        if std::mem::replace(&mut self.begun, true) {
            return;
        }
        unsafe {
            let Ok(f) = CoCreateInstance::<_, ISpellCheckerFactory>(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) else { return };
            for l in [w!("en-GB"), w!("en-US")] {
                if f.IsSupported(l).is_ok_and(|y| y.as_bool())
                    && let Ok(c) = f.CreateSpellChecker(l)
                {
                    self.all.push(c);
                }
            }
        }
    }
    fn wrong(c: &ISpellChecker, t: &[u16]) -> Vec<(u32, u32)> {
        unsafe {
            let Ok(l) = c.Check(PCWSTR(t.as_ptr())) else { return vec![] };
            let mut out = vec![];
            let mut e: Option<ISpellingError> = None;
            while l.Next(&mut e).is_ok()
                && let Some(x) = e.take()
            {
                let (s, n) = (x.StartIndex().unwrap_or(0), x.Length().unwrap_or(0));
                if n > 0 {
                    out.push((s, s + n));
                }
            }
            out
        }
    }
    /// Words that are spelled wrong, by where they are. Names of your notes, words in links and code, and short capitals are left alone.
    pub fn check(&mut self, text: &str, v: &Vault) -> Rc<Vec<(u32, u32)>> {
        self.begin();
        if self.all.is_empty() || text.len() < 3 {
            return Rc::new(vec![]);
        }
        let mut h = std::hash::DefaultHasher::new();
        text.hash(&mut h);
        let key = h.finish();
        if let Some(w) = self.seen.get(&key) {
            return w.clone();
        }
        if self.seen.len() > 4000 {
            self.seen.clear();
        }
        if self.names.is_empty() {
            self.names = v
                .notes
                .values()
                .flat_map(|n| n.name.split(|c: char| !c.is_alphanumeric()).map(|w| w.to_lowercase()).collect::<Vec<_>>())
                .collect();
            self.names.insert("obsidian".into());
        }
        let u: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let mut skip: Vec<(u32, u32)> = vec![];
        crate::pattern!(NOT, r"`[^`]*`|\[\[[^\]]*\]\]|\]\([^)]*\)|https?://\S+|\S+@\S+|\S*[\\/]\S*|\S*\.\w{2,4}\b|#\w+");
        for m in NOT.find_iter(text) {
            skip.push((crate::field::units(&text[..m.start()]), crate::field::units(&text[..m.end()])));
        }
        let mut lists = self.all.iter().map(|c| Self::wrong(c, &u));
        let mut out = lists.next().unwrap_or_default();
        for l in lists {
            out.retain(|w| l.contains(w));
        }
        let names = &self.names;
        let learned = &self.learned;
        out.retain(|w| {
            let t = String::from_utf16_lossy(&u[w.0 as usize..w.1 as usize]);
            let low = t.to_lowercase();
            let low = low.trim_end_matches("'s").trim_end_matches("’s");
            !skip.iter().any(|s| w.0 < s.1 && w.1 > s.0)
                && !names.contains(low)
                && !learned.iter().any(|l| l == low)
                && !t.chars().any(|c| c.is_ascii_digit())
                && !(t.chars().count() <= 5 && t.chars().all(|c| c.is_uppercase()))
                && t.chars().filter(|c| c.is_alphabetic()).count() > 1
        });
        let r = Rc::new(out);
        self.seen.insert(key, r.clone());
        r
    }
    pub fn better(&mut self, word: &str) -> Vec<String> {
        self.begin();
        let Some(c) = self.all.first() else { return vec![] };
        let w: Vec<u16> = word.encode_utf16().chain([0]).collect();
        let mut out = vec![];
        unsafe {
            if let Ok(l) = c.Suggest(PCWSTR(w.as_ptr())) {
                loop {
                    let mut p = [PWSTR::null()];
                    let mut n = 0;
                    let _ = l.Next(&mut p, Some(&mut n));
                    if n == 0 || p[0].is_null() || out.len() >= 5 {
                        break;
                    }
                    out.push(p[0].to_string().unwrap_or_default());
                    CoTaskMemFree(Some(p[0].0 as _));
                }
            }
        }
        out
    }
    /// Remembers a word, in this app only.
    pub fn learn(&mut self, word: &str) {
        self.learned.push(word.to_lowercase());
        self.seen.clear();
    }
    /// Only these words, from now on.
    pub fn relearn(&mut self, words: &[String]) {
        self.learned = words.to_vec();
        self.seen.clear();
    }
    pub fn forget_names(&mut self) {
        self.names.clear();
        // A name that's new may be underlined somewhere.
        self.seen.clear();
    }
}
