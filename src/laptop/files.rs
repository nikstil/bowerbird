//! The sums behind the file tools. Your own files are never written over: what's made goes beside them.
use std::{
    path::{Path, PathBuf},
    process::Command,
};

const QUIET: u32 = 0x0800_0000;
fn hidden(mut c: Command) -> Command {
    use std::os::windows::process::CommandExt;
    c.creation_flags(QUIET);
    c
}
/// A program that's somewhere on the PATH.
pub fn find_program(name: &str) -> Option<PathBuf> {
    std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(name)).find(|p| p.is_file())
}
/// A name beside a file that nothing has yet: "photo (small).jpg".
pub fn beside(file: &Path, tag: &str, ext: &str) -> PathBuf {
    let stem = file.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let folder = file.parent().unwrap_or(Path::new("."));
    let tag = if tag.is_empty() { String::new() } else { format!(" ({tag})") };
    (1u32..)
        .map(|i| {
            let n = if i == 1 { String::new() } else { format!(" {i}") };
            folder.join(format!("{stem}{tag}{n}.{ext}"))
        })
        .find(|p| !p.exists())
        .unwrap_or_default()
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Sort {
    Picture,
    Film,
    Sound,
    Word,
    Other,
}
pub fn sort_of(file: &Path) -> Sort {
    match file.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).as_deref() {
        Some("png" | "jpg" | "jpeg" | "webp" | "heic" | "heif" | "bmp" | "tif" | "tiff" | "gif") => Sort::Picture,
        Some("mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "wmv") => Sort::Film,
        Some("mp3" | "wav" | "m4a" | "flac" | "ogg" | "aac" | "wma" | "opus") => Sort::Sound,
        Some("docx") => Sort::Word,
        _ => Sort::Other,
    }
}
pub fn size_said(bytes: u64) -> String {
    if bytes >= 1_000_000 { format!("{:.1} MB", bytes as f64 / 1_048_576.0) } else { format!("{} KB", bytes.div_ceil(1024)) }
}
fn ffmpeg() -> Result<PathBuf, String> {
    find_program("ffmpeg.exe").ok_or_else(|| "This needs FFmpeg. Install it with: winget install ffmpeg".to_string())
}
/// Runs FFmpeg. What it was making is thrown away if it fails.
fn run(mut c: Command, making: &Path) -> Result<(), String> {
    let out = c.stdin(std::process::Stdio::null()).output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        let _ = std::fs::remove_file(making);
        let why = String::from_utf8_lossy(&out.stderr);
        Err(why.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("It didn't work.").to_string())
    }
}
fn seconds_of(text: &str) -> Option<f64> {
    let t = text.split("Duration: ").nth(1)?.split(',').next()?;
    let mut s = 0.0;
    for part in t.trim().split(':') {
        s = s * 60.0 + part.parse::<f64>().ok()?;
    }
    Some(s)
}
/// JPEG has no see-through: it goes onto white.
fn on_white(mut px: crate::pics::Px) -> crate::pics::Px {
    for p in px.px.chunks_exact_mut(4) {
        let rest = 255 - p[3];
        for v in &mut p[..3] {
            *v = v.saturating_add(rest);
        }
    }
    px
}
/// Makes a picture smaller than `limit` bytes: first by packing harder, then by making it smaller.
fn fit_picture(file: &Path, limit: u64) -> Result<PathBuf, String> {
    let path = file.to_string_lossy();
    for room in [6000u32, 4000, 3000, 2400, 1920, 1440, 1080, 800, 600, 400] {
        let px =
            on_white(crate::pics::pixels(&crate::pics::Src::File(path.to_string().into(), 0), room).ok_or("That picture can't be read.")?);
        for quality in [0.92f32, 0.82, 0.7, 0.55] {
            let bytes = crate::pics::jpeg(&px, quality).ok_or("It couldn't be written.")?;
            if bytes.len() as u64 <= limit {
                let to = beside(file, "small", "jpg");
                std::fs::write(&to, bytes).map_err(|e| e.to_string())?;
                return Ok(to);
            }
        }
    }
    Err("Even very small it doesn't fit.".into())
}
fn fit_film(file: &Path, limit: u64, sound_only: bool) -> Result<PathBuf, String> {
    let f = ffmpeg()?;
    let mut look = hidden(Command::new(&f));
    look.arg("-i").arg(file);
    let text = String::from_utf8_lossy(&look.output().map_err(|e| e.to_string())?.stderr).into_owned();
    let long = seconds_of(&text).filter(|s| *s > 0.1).ok_or("I couldn't tell how long it is.")?;
    // Bits for each second, with a little to spare for the wrapping.
    let all = limit as f64 * 8.0 * 0.94 / long;
    let sound = if sound_only { all.min(320_000.0) } else { (all * 0.15).clamp(32_000.0, 128_000.0) };
    let picture = all - sound;
    if (sound_only && sound < 24_000.0) || (!sound_only && picture < 40_000.0) {
        return Err("It's too long to fit in that size.".into());
    }
    let to = beside(file, "small", if sound_only { "mp3" } else { "mp4" });
    let mut c = hidden(Command::new(&f));
    c.args(["-hide_banner", "-loglevel", "error", "-i"]).arg(file);
    if sound_only {
        c.args(["-vn", "-b:a", &format!("{}", sound as u64)]);
    } else {
        // Fewer points when there are few bits to give them.
        let tall = if picture < 500_000.0 {
            360
        } else if picture < 1_500_000.0 {
            480
        } else if picture < 4_000_000.0 {
            720
        } else {
            1080
        };
        c.args(["-vf", &format!("scale=-2:'min({tall},ih)'"), "-c:v", "libx264", "-preset", "medium", "-pix_fmt", "yuv420p"]);
        c.args(["-b:v", &format!("{}", picture as u64), "-maxrate", &format!("{}", (picture * 1.1) as u64)]);
        c.args(["-bufsize", &format!("{}", (picture * 2.0) as u64), "-c:a", "aac", "-b:a", &format!("{}", sound as u64)]);
    }
    c.arg(&to);
    run(c, &to)?;
    let made = std::fs::metadata(&to).map_or(0, |m| m.len());
    if made > limit {
        let _ = std::fs::remove_file(&to);
        return Err(format!("The smallest I could make it was {}.", size_said(made)));
    }
    Ok(to)
}
pub fn fit(file: &Path, limit: u64) -> Result<PathBuf, String> {
    let now = std::fs::metadata(file).map_err(|e| e.to_string())?.len();
    if now <= limit {
        return Err(format!("It's already {}.", size_said(now)));
    }
    match sort_of(file) {
        Sort::Picture => fit_picture(file, limit),
        Sort::Film => fit_film(file, limit, false),
        Sort::Sound => fit_film(file, limit, true),
        _ => Err("Only pictures, films and sounds can be made smaller.".into()),
    }
}
/// The words of a Word file as Markdown: headings, lists, bold and italic.
pub fn word_to_markdown(xml: &str) -> String {
    let mut out = String::new();
    for para in xml.split("</w:p>") {
        let style = para.split("<w:pStyle w:val=\"").nth(1).and_then(|s| s.split('"').next()).unwrap_or("");
        let mut line = String::new();
        for run in para.split("</w:r>") {
            // Only what belongs to this run.
            let run = run.rsplit_once("<w:r>").or_else(|| run.rsplit_once("<w:r ")).map_or("", |x| x.1);
            let mut text = String::new();
            let mut rest = run;
            loop {
                let (t, tab, br) = (rest.find("<w:t"), rest.find("<w:tab/>"), rest.find("<w:br/>"));
                let Some(at) = [t, tab, br].into_iter().flatten().min() else { break };
                if Some(at) == tab {
                    text.push('\t');
                    rest = &rest[at + 8..];
                } else if Some(at) == br {
                    text.push('\n');
                    rest = &rest[at + 7..];
                } else {
                    rest = &rest[at + 4..];
                    if !rest.starts_with('>') && !rest.starts_with(' ') {
                        continue;
                    }
                    let Some(open) = rest.find('>') else { break };
                    let Some(end) = rest.find("</w:t>") else { break };
                    text.push_str(&rest[open + 1..end.max(open + 1)]);
                    rest = &rest[end + 6..];
                }
            }
            if text.is_empty() {
                continue;
            }
            let mark = |tag: &str| run.contains(&format!("<w:{tag}/>")) || run.contains(&format!("<w:{tag} w:val=\"1\"/>"));
            let core = text.trim();
            if !core.is_empty() && (mark("b") || mark("i")) {
                let sign = match (mark("b"), mark("i")) {
                    (true, true) => "***",
                    (true, false) => "**",
                    _ => "*",
                };
                text = text.replacen(core, &format!("{sign}{core}{sign}"), 1);
            }
            line += &text;
        }
        let line = line.replace("****", "").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'");
        let line = line.replace("&amp;", "&");
        if line.trim().is_empty() {
            continue;
        }
        let head = style.strip_prefix("Heading").and_then(|n| n.parse::<usize>().ok());
        if let Some(n) = head {
            out += &format!("{} {}\n\n", "#".repeat(n.clamp(1, 6)), line.trim().trim_matches('*'));
        } else if style == "Title" {
            out += &format!("# {}\n\n", line.trim().trim_matches('*'));
        } else if para.contains("<w:numPr>") {
            if out.ends_with("\n\n") && out.trim_end().lines().last().is_some_and(|l| l.starts_with("- ")) {
                out.pop();
            }
            out += &format!("- {}\n\n", line.trim());
        } else {
            out += &format!("{line}\n\n");
        }
    }
    out.trim_end().to_string() + "\n"
}
fn word(file: &Path) -> Result<PathBuf, String> {
    // Windows' own tar can open the file: it's a zip.
    let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap_or_default()).join("System32").join("tar.exe");
    let mut c = hidden(Command::new(tar));
    c.arg("-xOf").arg(file).arg("word/document.xml");
    let out = c.output().map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.is_empty() {
        return Err("That Word file couldn't be opened.".into());
    }
    let to = beside(file, "", "md");
    std::fs::write(&to, word_to_markdown(&String::from_utf8_lossy(&out.stdout))).map_err(|e| e.to_string())?;
    Ok(to)
}
/// What a kind of file can become.
pub fn targets(sort: Sort) -> &'static [&'static str] {
    match sort {
        Sort::Picture => &["jpg", "png"],
        Sort::Film => &["mp4", "mp3", "gif"],
        Sort::Sound => &["mp3", "wav"],
        Sort::Word => &["md"],
        Sort::Other => &[],
    }
}
pub fn convert(file: &Path, to: &str) -> Result<PathBuf, String> {
    let sort = sort_of(file);
    if !targets(sort).contains(&to) {
        return Err(format!("This file can't become {to}."));
    }
    match sort {
        Sort::Word => word(file),
        Sort::Picture => {
            let path = file.to_string_lossy();
            let px = crate::pics::pixels(&crate::pics::Src::File(path.to_string().into(), 0), 16_000)
                .ok_or("That picture can't be read. HEIC needs Microsoft's HEIF extension.")?;
            let px = if to == "jpg" { on_white(px) } else { px };
            let bytes = if to == "png" { crate::pics::png(&px) } else { crate::pics::jpeg(&px, 0.93) }.ok_or("It couldn't be written.")?;
            let out = beside(file, "", to);
            std::fs::write(&out, bytes).map_err(|e| e.to_string())?;
            Ok(out)
        }
        _ => {
            let out = beside(file, "", to);
            let mut c = hidden(Command::new(ffmpeg()?));
            c.args(["-hide_banner", "-loglevel", "error", "-i"]).arg(file);
            match to {
                "mp4" => c.args(["-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k"]),
                "gif" => c.args(["-vf", "fps=12,scale=640:-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"]),
                "mp3" => c.args(["-vn", "-b:a", "192k"]),
                _ => c.args(["-vn"]),
            };
            c.arg(&out);
            run(c, &out)?;
            Ok(out)
        }
    }
}

/// How files can be renamed all at once.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Naming {
    Numbered,
    Prefix,
    Replace,
    Lower,
    Dashes,
    Dated,
}
/// The new names, in the same order. `a` and `b` are the words typed; `days` are the dates the files were last changed.
pub fn new_names(old: &[String], how: Naming, a: &str, b: &str, days: &[String]) -> Vec<String> {
    let wide = old.len().to_string().len().max(2);
    old.iter()
        .enumerate()
        .map(|(i, name)| {
            let (stem, ext) = match name.rsplit_once('.') {
                Some((s, e)) if !s.is_empty() => (s, format!(".{e}")),
                _ => (name.as_str(), String::new()),
            };
            let stem = match how {
                Naming::Numbered => format!("{} {:0wide$}", if a.is_empty() { stem } else { a }, i + 1),
                Naming::Prefix => format!("{a}{stem}"),
                Naming::Replace if !a.is_empty() => stem.replace(a, b),
                Naming::Replace => stem.to_string(),
                Naming::Lower => return name.to_lowercase(),
                Naming::Dashes => stem.split_whitespace().collect::<Vec<_>>().join("-"),
                Naming::Dated => format!("{} {stem}", days.get(i).map_or("", String::as_str)).trim().to_string(),
            };
            let safe: String = stem.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
            if safe.trim().is_empty() { name.clone() } else { format!("{}{ext}", safe.trim()) }
        })
        .collect()
}
/// Why these new names can't be used, if they can't.
pub fn clash(files: &[PathBuf], names: &[String]) -> Option<String> {
    let mut seen = std::collections::HashSet::new();
    let olds: std::collections::HashSet<String> = files.iter().map(|f| f.to_string_lossy().to_lowercase()).collect();
    for (f, n) in files.iter().zip(names) {
        let to = f.with_file_name(n);
        let key = to.to_string_lossy().to_lowercase();
        if !seen.insert(key.clone()) {
            return Some(format!("Two files would both be called {n}."));
        }
        if to.exists() && !olds.contains(&key) {
            return Some(format!("A file called {n} is already there."));
        }
    }
    None
}
/// Renames, by way of names nothing has, so that files can swap. Says what went from where to where.
pub fn rename_all(files: &[PathBuf], names: &[String]) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    if let Some(why) = clash(files, names) {
        return Err(why);
    }
    let waiting: Vec<PathBuf> =
        files.iter().enumerate().map(|(i, f)| f.with_file_name(format!("~renaming-{}-{i}", std::process::id()))).collect();
    let mut moved = vec![];
    for (f, w) in files.iter().zip(&waiting) {
        if let Err(e) = std::fs::rename(f, w) {
            for (f, w) in &moved {
                let _ = std::fs::rename(w, f);
            }
            return Err(format!("{}: {e}", f.display()));
        }
        moved.push((f.clone(), w.clone()));
    }
    let mut done = vec![];
    for (i, (f, w)) in moved.iter().enumerate() {
        let to = f.with_file_name(&names[i]);
        match std::fs::rename(w, &to) {
            Ok(()) => done.push((f.clone(), to)),
            Err(e) => {
                // All of them go back: first out of each other's way, then to their old names.
                for (k, (_, to)) in done.iter().enumerate() {
                    let _ = std::fs::rename(to, &moved[k].1);
                }
                for (f, w) in &moved {
                    let _ = std::fs::rename(w, f);
                }
                return Err(format!("{}: {e}", names[i]));
            }
        }
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_are_made_and_clashes_seen() {
        let old = vec!["IMG 1.JPG".to_string(), "IMG 2.JPG".to_string()];
        assert_eq!(new_names(&old, Naming::Numbered, "room", "", &[]), ["room 01.JPG", "room 02.JPG"]);
        assert_eq!(new_names(&old, Naming::Replace, "IMG", "photo", &[]), ["photo 1.JPG", "photo 2.JPG"]);
        assert_eq!(new_names(&old, Naming::Lower, "", "", &[]), ["img 1.jpg", "img 2.jpg"]);
        assert_eq!(new_names(&old, Naming::Dashes, "", "", &[]), ["IMG-1.JPG", "IMG-2.JPG"]);
        let files: Vec<PathBuf> = old.iter().map(PathBuf::from).collect();
        assert!(clash(&files, &["a".to_string(), "A".to_string()]).is_some());
    }
    #[test]
    fn files_can_swap_names_and_nothing_is_lost() {
        let d = std::env::temp_dir().join(format!("bowerbird-rename-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "first").unwrap();
        std::fs::write(d.join("b.txt"), "second").unwrap();
        std::fs::write(d.join("c.txt"), "third").unwrap();
        let files = vec![d.join("a.txt"), d.join("b.txt")];
        assert!(rename_all(&files, &["c.txt".into(), "a.txt".into()]).is_err());
        rename_all(&files, &["b.txt".into(), "a.txt".into()]).unwrap();
        assert_eq!(std::fs::read_to_string(d.join("b.txt")).unwrap(), "first");
        assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "second");
        // One name that Windows doesn't take: then all of them keep their old ones, and nothing is left in between.
        let _ = rename_all(&files, &["new.txt".into(), "no|good.txt".into()]).unwrap_err();
        let mut left: Vec<String> = std::fs::read_dir(&d).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
        left.sort();
        assert_eq!(left, ["a.txt", "b.txt", "c.txt"]);
        assert_eq!(std::fs::read_to_string(d.join("a.txt")).unwrap(), "second");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn a_word_file_becomes_markdown() {
        let xml = r#"<w:p><w:pPr><w:pStyle w:val="Heading2"/></w:pPr><w:r><w:t>Title</w:t></w:r></w:p><w:p><w:r><w:t xml:space="preserve">Some </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>bold</w:t></w:r><w:r><w:t xml:space="preserve"> &amp; plain</w:t></w:r></w:p><w:p><w:pPr><w:numPr></w:numPr></w:pPr><w:r><w:t>one</w:t></w:r></w:p><w:p><w:pPr><w:numPr></w:numPr></w:pPr><w:r><w:t>two</w:t></w:r></w:p>"#;
        assert_eq!(word_to_markdown(xml), "## Title\n\nSome **bold** & plain\n\n- one\n- two\n");
    }
    #[test]
    fn a_new_name_never_takes_an_old_file() {
        assert_eq!(beside(Path::new("C:/x/photo.png"), "small", "jpg"), Path::new("C:/x/photo (small).jpg"));
        assert_eq!(seconds_of("  Duration: 00:01:30.50, start"), Some(90.5));
    }
}
