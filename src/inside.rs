//! What's inside pictures and files: the words on a slide, and the words in your PDFs, so the search finds them. Windows reads them itself,
//! on this computer: nothing is sent anywhere.
use crate::{app::*, base::*, sounds::Sound, ui::*};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use windows::{
    Data::Pdf::PdfDocument,
    Graphics::Imaging::{BitmapDecoder, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::{
        StorageFile,
        Streams::{DataWriter, IRandomAccessStream, InMemoryRandomAccessStream},
    },
    Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx},
    core::{HSTRING, Interface},
};

fn words_of(engine: &OcrEngine, bitmap: &SoftwareBitmap) -> windows::core::Result<String> {
    let found = engine.RecognizeAsync(bitmap)?.join()?;
    let lines = found.Lines()?;
    let mut out = String::new();
    for l in lines {
        out.push_str(&l.Text()?.to_string());
        out.push('\n');
    }
    Ok(out)
}
fn decoded(stream: &IRandomAccessStream) -> windows::core::Result<SoftwareBitmap> {
    stream.Seek(0)?;
    BitmapDecoder::CreateAsync(stream)?.join()?.GetSoftwareBitmapAsync()?.join()
}
fn read_bytes(bytes: &[u8]) -> windows::core::Result<String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let stream = InMemoryRandomAccessStream::new()?;
    let writer = DataWriter::CreateDataWriter(&stream)?;
    writer.WriteBytes(bytes)?;
    writer.StoreAsync()?.join()?;
    writer.DetachStream()?;
    words_of(&engine, &decoded(&stream.cast()?)?)
}
fn read_pages(path: &Path, most: u32) -> windows::core::Result<String> {
    let engine = OcrEngine::TryCreateFromUserProfileLanguages()?;
    let path = std::path::absolute(path).unwrap_or_else(|_| path.into());
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    let pdf = PdfDocument::LoadFromFileAsync(&file)?.join()?;
    let mut out = String::new();
    for i in 0..pdf.PageCount()?.min(most) {
        let page = pdf.GetPage(i)?;
        let stream = InMemoryRandomAccessStream::new()?;
        page.RenderToStreamAsync(&stream)?.join()?;
        out.push_str(&words_of(&engine, &decoded(&stream.cast()?)?)?);
    }
    Ok(out)
}
/// The words in a picture (a PNG or JPEG file's bytes). Run it off the main thread.
pub fn read_picture(bytes: &[u8]) -> Option<String> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    read_bytes(bytes).ok()
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Read {
    pub time: u64,
    pub words: String,
}
/// Your PDFs and work files, and what each PDF says.
pub type Index = Arc<Mutex<BTreeMap<PathBuf, Read>>>;

/// Every PDF and work file under these folders, at most `most` of them, the newest first.
fn pdfs(folders: &[PathBuf], most: usize) -> Vec<(PathBuf, u64)> {
    let mut found = vec![];
    let mut waiting: Vec<(PathBuf, u8)> = folders.iter().map(|f| (f.clone(), 0)).collect();
    while let Some((dir, deep)) = waiting.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let Ok(kind) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().to_lowercase();
            if kind.is_dir() {
                if deep < 5 && !name.starts_with('.') && !matches!(name.as_str(), "appdata" | "node_modules" | "target") {
                    waiting.push((e.path(), deep + 1));
                }
            } else if name.ends_with(".pdf") || crate::work::kind_of(&e.path()).is_some() {
                let t = e
                    .metadata()
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| d.as_secs());
                found.push((e.path(), t));
            }
        }
        // (A folder with very many of them doesn't keep the others from being looked at.)
        if found.len() >= most * 40 {
            break;
        }
    }
    found.sort_by(|a, b| b.1.cmp(&a.1));
    found.dedup_by(|a, b| a.0 == b.0);
    found.truncate(most);
    found
}

/// Reads what's new among the PDFs, one at a time, and keeps what it read in `keep`.
pub fn read_all(folders: Vec<PathBuf>, keep: PathBuf) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let index = Index::default();
    load_index(&keep, &index);
    let found = pdfs(&folders, 600);
    index.lock().unwrap().retain(|p, _| found.iter().any(|f| f.0 == *p));
    let mut new = 0;
    for (path, time) in found {
        if index.lock().unwrap().get(&path).is_some_and(|r| r.time == time) {
            continue;
        }
        // (A file that can't be read is remembered as empty, so it isn't tried over and over. Of your work files only the name counts.)
        let pdf = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"));
        let words = if pdf { read_pages(&path, 30).unwrap_or_default() } else { String::new() };
        index.lock().unwrap().insert(path, Read { time, words });
        new += 1;
        if new % 10 == 0 {
            keep_index(&keep, &index);
        }
    }
    keep_index(&keep, &index);
}
fn load_index(keep: &Path, index: &Index) {
    if let Some(old) = fs::read(keep).ok().and_then(|b| serde_json::from_slice::<Vec<(PathBuf, Read)>>(&b).ok())
        && let Ok(mut i) = index.lock()
    {
        *i = old.into_iter().collect();
    }
}
/// Runs the reading in a process of its own, and takes over what it found: now and then on the way, and at the end.
fn read_apart(folders: Vec<PathBuf>, keep: PathBuf, index: Index) {
    use std::os::windows::process::CommandExt;
    /// Without a window, and only when the computer has nothing better to do.
    const QUIETLY: u32 = 0x0800_0000 | 0x0000_4000;
    load_index(&keep, &index);
    let Ok(me) = std::env::current_exe() else { return };
    let Ok(mut child) = std::process::Command::new(me).arg("--read-inside").arg(&keep).args(&folders).creation_flags(QUIETLY).spawn()
    else {
        return;
    };
    let mut waited = 0;
    while let Ok(None) = child.try_wait() {
        std::thread::sleep(std::time::Duration::from_millis(100));
        waited += 1;
        if waited % 50 == 0 {
            load_index(&keep, &index);
        }
    }
    load_index(&keep, &index);
}
fn keep_index(keep: &Path, index: &Index) {
    let list: Vec<(PathBuf, Read)> = index.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    if let Ok(b) = serde_json::to_vec(&list) {
        let _ = crate::base::put_file(keep, &b);
    }
}

/// A few words around the first place they're found. None if one of them isn't there.
pub fn snippet(text: &str, words: &[String]) -> Option<String> {
    let mut at = None;
    for w in words {
        let p = place_of(text, w)?;
        at.get_or_insert(p);
    }
    let at = at?;
    let from = text[..at].char_indices().rev().nth(29).map_or(0, |x| x.0);
    let part: String = text[from..].chars().take(90).collect();
    Some(part.split_whitespace().collect::<Vec<_>>().join(" "))
}
/// Where a word in small letters is, however the text writes it. This runs through all of your PDFs with every letter you type.
fn place_of(text: &str, word: &str) -> Option<usize> {
    if !word.is_ascii() {
        // (Small letters can be longer than large ones, so the place is found by counting letters.)
        let low = text.to_lowercase();
        let n = low[..low.find(word)?].chars().count();
        return text.char_indices().nth(n).map(|x| x.0);
    }
    let (t, w) = (text.as_bytes(), word.as_bytes());
    let (small, rest) = w.split_first()?;
    let large = small.to_ascii_uppercase();
    let last = t.len().checked_sub(w.len())?;
    (0..=last).find(|i| (t[*i] == *small || t[*i] == large) && t[i + 1..i + w.len()].eq_ignore_ascii_case(rest))
}

/// The files whose name or words hold everything you typed: each with what to show about it, and how well it fits.
pub fn matches(index: &Index, words: &[String], most: usize) -> Vec<(PathBuf, String, f32)> {
    let Ok(all) = index.lock() else { return vec![] };
    let mut list: Vec<(&PathBuf, &Read, f32)> = all
        .iter()
        .filter_map(|(p, r)| {
            let name = p.file_name()?.to_string_lossy().to_lowercase();
            if words.iter().all(|w| name.contains(w.as_str())) {
                Some((p, r, 7.0))
            } else {
                (!words.is_empty() && words.iter().all(|w| place_of(&r.words, w).is_some())).then_some((p, r, 3.0))
            }
        })
        .collect();
    list.sort_by(|a, b| b.2.total_cmp(&a.2).then(b.1.time.cmp(&a.1.time)));
    list.truncate(most);
    let about = |p: &Path, r: &Read, score: f32| {
        if score > 5.0 {
            format!("In {}", p.parent().and_then(|f| f.file_name()).map_or_else(String::new, |f| f.to_string_lossy().into_owned()))
        } else {
            format!("“…{}…”", snippet(&r.words, words).unwrap_or_default())
        }
    };
    list.into_iter().map(|(p, r, s)| (p.clone(), about(p, r, s), s)).collect()
}

impl App {
    /// Starts reading your PDFs, once each time the app runs.
    pub fn read_pdfs(&mut self) {
        if std::mem::replace(&mut self.pdfs_begun, true) {
            return;
        }
        let mut folders: Vec<PathBuf> = self.s.shelf_folders.iter().map(PathBuf::from).collect();
        // A test looks only where it's told.
        if self.os.real {
            if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
                folders.extend(["Desktop", "Documents", "Downloads"].map(|f| home.join(f)));
            }
        }
        folders.push(self.v.root.clone());
        let (keep, index) = (self.data.join("pdf-words.json"), self.pdfs.clone());
        let reading = std::thread::spawn(move || read_apart(folders, keep, index));
        // (A test waits for it, so what it finds is there at once.)
        if !self.os.real {
            let _ = reading.join();
        }
    }
    /// Takes the picture on the clipboard, reads its words and keeps both in the Slides note.
    pub fn catch_slide(&mut self) {
        let Some(png) = self.os.paste_picture().or_else(|| self.os.answer.first().and_then(|f| fs::read(f).ok())) else {
            self.sound(Sound::End);
            return self.toasts.with("clipboard", "Copy a slide first (Win + Shift + S takes one), then catch it here.", Act::None);
        };
        self.in_background(move || {
            let words = read_picture(&png).unwrap_or_default().trim().to_string();
            Box::new(move |a: &mut App| a.keep_slide(&png, &words))
        });
    }
    fn keep_slide(&mut self, png: &[u8], words: &str) {
        let day = civil(self.now);
        let s = self.now.rem_euclid(DAY);
        let stamp = format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", day.0, day.1, day.2, s / 3600, s / 60 % 60, s % 60);
        let name = format!("Slide {stamp}.png");
        if let Err(e) = self.v.create(&format!("Files/Slides/{name}"), png) {
            return self.toasts.problem(format!("Couldn't keep the slide: {e}"));
        }
        let heading = words.lines().find(|l| l.trim().len() > 2).map_or("A slide", str::trim);
        let heading: String = heading.chars().take(60).collect();
        let entry = format!("\n## {heading}\n\n![[{name}]]\n\n{words}");
        if self.add_line("Slides.md", &entry, "The slide is out of your notes again.") {
            self.s.add("slide");
            self.sound(Sound::Saved);
            let said = if words.is_empty() {
                "Slide kept. No words could be read on it.".to_string()
            } else {
                format!("Slide kept: {heading}. The search finds its words.")
            };
            self.toasts.with("image", said, act(|a| a.open_note("Slides.md", None)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_few_words_around_what_you_look_for() {
        let text = "Intro\nThe Bauhaus school was founded in Weimar in 1919 by Walter Gropius.";
        let w = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert!(snippet(text, &w("weimar")).unwrap().contains("founded in Weimar in 1919"));
        assert!(snippet(text, &w("gropius bauhaus")).is_some());
        assert!(snippet(text, &w("gropius swiss")).is_none());
        assert!(snippet("İİİİ weimar", &w("weimar")).is_some());
    }
}
