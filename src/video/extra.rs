//! For learning from videos: repeat a few seconds, write notes tied to their moment, and pause while you work along.
use super::*;

pub const REPEAT: u32 = 30;
pub const NOTE: u32 = 31;
pub const LIST: u32 = 32;
pub const TUTORIAL: u32 = 33;
pub const EXPORT: u32 = 34;
pub const LINE: u32 = 200;

/// The note a film's moments are written in.
pub fn notes_of(path: &str) -> String {
    let stem: String = std::path::Path::new(path)
        .file_stem()
        .map_or_else(|| "Video".into(), |s| s.to_string_lossy().chars().filter(|c| !"[]#^|\\/:*?\"<>".contains(*c)).take(60).collect());
    format!("Projects/Video notes/{}.md", stem.trim())
}
pub fn stamp(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// The lines of the note that start with a time: "- 1:23 Like this".
pub fn moments(text: &str) -> Vec<(f64, String)> {
    let mut out: Vec<(f64, String)> = text
        .lines()
        .filter_map(|l| {
            let l = l.trim().strip_prefix('-')?.trim();
            let (t, said) = l.split_once(' ')?;
            if !t.contains(':') {
                return None;
            }
            let mut secs = 0.0;
            for p in t.split(':') {
                secs = secs * 60.0 + p.parse::<u32>().ok()? as f64;
            }
            Some((secs, said.trim().to_string()))
        })
        .collect();
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
/// Whether you're busy in another program: something was pressed there a moment ago.
fn pressing() -> (bool, f64) {
    use windows::Win32::{
        System::SystemInformation::GetTickCount,
        UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO},
    };
    unsafe {
        let down = [0x01, 0x02, 0x04].iter().any(|&k| GetAsyncKeyState(k) as u16 & 0x8000 != 0);
        let mut li = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        let idle = if GetLastInputInfo(&mut li).as_bool() { GetTickCount().wrapping_sub(li.dwTime) as f64 / 1000.0 } else { 0.0 };
        (down, idle)
    }
}
/// What tutorial mode does now: pause, go on, or nothing.
pub fn tutorial_says(elsewhere: bool, pressed: bool, idle: f64, playing: bool, held: bool) -> Option<bool> {
    if playing && elsewhere && pressed {
        Some(false)
    } else if held && (!elsewhere || idle >= 3.0) {
        Some(true)
    } else {
        None
    }
}

impl App {
    /// Once per picture while a film is there.
    pub(super) fn tend_film_extras(&mut self) {
        let Some(f) = &self.film else { return };
        let at = f.at();
        if let (Some(a), Some(b)) = (f.repeat.0, f.repeat.1)
            && f.playing()
            && (at >= b || at < a - 1.0)
            && f.to.is_none()
        {
            self.film_to(a);
        }
        let Some(f) = &self.film else { return };
        if !f.tutorial {
            return;
        }
        // Looked at ten times a second while it's on.
        self.ui.wake_at(self.t + 0.1);
        if self.testing {
            return;
        }
        let me = std::env::current_exe().ok().map(|p| p.to_string_lossy().to_lowercase());
        let front = self.os.front_program().map(|p| p.to_lowercase());
        let elsewhere = front.is_some() && front != me;
        let (pressed, idle) = pressing();
        let (playing, held) = (self.film_plays(), self.film.as_ref().is_some_and(|f| f.held));
        match tutorial_says(elsewhere, pressed, idle, playing, held) {
            Some(false) => {
                self.pause_film();
                if let Some(f) = &mut self.film {
                    f.held = true;
                }
            }
            Some(true) => {
                self.play_film();
                if let Some(f) = &mut self.film {
                    f.held = false;
                }
            }
            None => {}
        }
    }
    pub(super) fn film_extra(&mut self, n: u32) {
        let Some(f) = &mut self.film else { return };
        match n {
            REPEAT => {
                let at = f.at();
                f.repeat = match f.repeat {
                    (None, _) => (Some(at), None),
                    (Some(a), None) if at > a + 0.5 => (Some(a), Some(at)),
                    _ => (None, None),
                };
                let said = match f.repeat {
                    (Some(a), None) => format!("From {}. Press again where it should end.", stamp(a)),
                    (Some(a), Some(b)) => format!("Repeating {} to {}. Press once more to stop.", stamp(a), stamp(b)),
                    _ => "Playing straight through.".to_string(),
                };
                self.toasts.plain(said);
                self.sound(Sound::Tick);
            }
            EXPORT => self.export_menu(),
            TUTORIAL => {
                f.tutorial = !f.tutorial;
                f.held = false;
                let on = f.tutorial;
                self.toasts.plain(if on {
                    "Tutorial mode: float the video (Ctrl+P). It pauses when you click in another program and goes on after."
                } else {
                    "Tutorial mode is off."
                });
                self.sound(Sound::Tick);
            }
            NOTE => {
                let (path, at) = (f.path.clone(), f.at());
                self.pause_film();
                self.open(Form::new("video note", &format!("At {}", stamp(at)), "Keep").icon("pencil").field("What happens here", 2).save(
                    move |a, form| {
                        let said = form.text(0).trim().replace('\n', " ");
                        if said.is_empty() {
                            return Err("Write something first.".into());
                        }
                        let note = notes_of(&path);
                        if a.v.note(&note).is_none() {
                            let start = format!("---\ntype: video notes\nvideo: \"{}\"\n---\n", path.replace('\\', "/").replace('"', ""));
                            a.v.create(&note, start.as_bytes()).map_err(|e| format!("The note couldn't be made: {e}"))?;
                            a.renew();
                        }
                        let line = format!("- {} {}", stamp(at), said);
                        if !a.change(&note, "The note is as it was.", |t| Some(format!("{}\n{line}\n", t.trim_end()))) {
                            return Err("The note couldn't be changed.".into());
                        }
                        a.s.add("video-notes");
                        a.sound(Sound::Saved);
                        a.play_film();
                        Ok(())
                    },
                ));
            }
            _ => {}
        }
    }
    pub(super) fn film_moments(&self) -> Vec<(f64, String)> {
        let Some(f) = &self.film else { return vec![] };
        self.v.note(&notes_of(&f.path)).map_or_else(Vec::new, |n| moments(&n.text))
    }
    pub(super) fn jump_to_moment(&mut self, i: usize) {
        if let Some((at, _)) = self.film_moments().get(i) {
            let at = *at;
            self.film_to(at);
            self.sound(Sound::Move);
        }
    }
}

impl FilmPage {
    /// The row of learning buttons above the timeline, and the list of moments when it's open.
    pub(super) fn draw_extras(&mut self, a: &mut App, bar: R) {
        let Some(f) = &a.film else { return };
        let (repeat, tutorial) = (f.repeat, f.tutorial);
        let u = a.u.max(0.8 * a.dpi);
        let repeat_label = match repeat {
            (None, _) => "Repeat a bit".to_string(),
            (Some(x), None) => format!("From {}…", stamp(x)),
            (Some(x), Some(y)) => format!("{}–{}", stamp(x), stamp(y)),
        };
        let list = a.film_moments();
        let buttons = [
            (Some("repeat"), repeat_label, REPEAT, repeat.0.is_some()),
            (Some("pencil"), "Note".to_string(), NOTE, false),
            (Some("list-checks"), format!("Moments ({})", list.len()), LIST, self.notes_open),
            (Some("eye"), "Tutorial".to_string(), TUTORIAL, tutorial),
            (Some("download"), "Export".to_string(), EXPORT, false),
        ];
        let high = 34.0 * u;
        let widths: Vec<f32> = buttons.iter().map(|b| a.pill_width(&b.1, true)).collect();
        let mut x = bar.right() - widths.iter().sum::<f32>() - 8.0 * u * 4.0;
        let y = bar.y - high - 14.0 * u;
        for (i, ((icon, label, n, on), w)) in buttons.iter().zip(widths).enumerate() {
            a.small(id(("film extra", i)), r(x, y, w, high), label, *icon, *on, Act::Tell(*n));
            x += w + 8.0 * u;
        }
        if !self.notes_open {
            return;
        }
        let pw = (380.0 * u).min(a.g.w * 0.45);
        let each = 44.0 * u;
        let shown = list.len().min(8);
        let ph = shown.max(1) as f32 * (each + 4.0 * u) + 16.0 * u;
        let panel = r(bar.right() - pw, y - ph - 10.0 * u, pw, ph);
        a.g.block(panel, 14.0 * u, night(0.82));
        if list.is_empty() {
            a.g.text(
                "No moments yet. Press Note while it plays.",
                panel.x + 14.0 * u,
                panel.y + 18.0 * u,
                font(14.0 * u),
                pw - 28.0 * u,
                white(0.85),
            );
            return;
        }
        // The ones around where you are.
        let at = a.film.as_ref().map_or(0.0, |f| f.at());
        let now = list.iter().rposition(|m| m.0 <= at + 0.5).unwrap_or(0);
        let first = now.saturating_sub(shown / 2).min(list.len() - shown);
        for (k, i) in (first..first + shown).enumerate() {
            let row = r(panel.x + 8.0 * u, panel.y + 8.0 * u + k as f32 * (each + 4.0 * u), pw - 16.0 * u, each);
            let key = id(("film moment", i));
            a.ui.put(&a.g, key, row, Act::Tell(LINE + i as u32)).mouse_only = true;
            a.g.block(
                row,
                9.0 * u,
                white(if a.ui.hot(key) {
                    0.2
                } else if i == now {
                    0.13
                } else {
                    0.05
                }),
            );
            a.g.text(&stamp(list[i].0), row.x + 10.0 * u, row.y + 12.0 * u, font(13.5 * u).bold().digits(), 70.0 * u, accent(1.0));
            a.g.text(&list[i].1, row.x + 82.0 * u, row.y + 5.0 * u, font(13.0 * u).lines(2), row.w - 92.0 * u, white(0.95));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moments_are_read_and_tutorial_mode_decides() {
        assert_eq!(
            moments("text\n- 1:05 bevel\n- 0:02 start\n- not a time\n- 1:00:03 late"),
            [(2.0, "start".into()), (65.0, "bevel".into()), (3603.0, "late".into())]
        );
        assert_eq!(stamp(3725.4), "1:02:05");
        assert_eq!(stamp(65.0), "1:05");
        assert_eq!(notes_of("C:/v/Donut [part 1].mp4"), "Projects/Video notes/Donut part 1.md");
        assert_eq!(tutorial_says(true, true, 0.0, true, false), Some(false));
        assert_eq!(tutorial_says(true, false, 1.0, false, true), None);
        assert_eq!(tutorial_says(true, false, 4.0, false, true), Some(true));
        assert_eq!(tutorial_says(false, true, 0.0, false, true), Some(true));
    }
}

/// What Export can make from a video, with FFmpeg. The video itself is never changed.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Make {
    Frame,
    Gif,
    Trim,
    Sound,
    Silent,
}
/// The FFmpeg words for each, from `from` to `to` seconds.
pub fn words(make: Make, input: &str, from: f64, to: f64, out: &str) -> Vec<String> {
    let (start, length) = (format!("{from:.2}"), format!("{:.2}", (to - from).max(0.1)));
    let mut w: Vec<&str> = vec!["-hide_banner", "-loglevel", "error", "-n"];
    match make {
        Make::Frame => w.extend(["-ss", &start, "-i", input, "-frames:v", "1"]),
        Make::Gif => w.extend([
            "-ss",
            &start,
            "-t",
            &length,
            "-i",
            input,
            "-vf",
            "fps=12,scale=640:-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse",
            "-loop",
            "0",
        ]),
        Make::Trim => w.extend(["-ss", &start, "-t", &length, "-i", input, "-c", "copy"]),
        Make::Sound => w.extend(["-i", input, "-vn", "-q:a", "2"]),
        Make::Silent => w.extend(["-i", input, "-an", "-c:v", "copy"]),
    }
    w.push(out);
    w.into_iter().map(String::from).collect()
}
impl crate::app::App {
    pub(super) fn export_film(&mut self, make: Make) {
        let Some(f) = &self.film else { return };
        let input = std::path::PathBuf::from(&f.path);
        let at = f.at();
        let (from, to) = match (make, f.repeat) {
            (Make::Frame, _) => (at, at),
            (_, (Some(a), Some(b))) => (a, b),
            (Make::Gif, _) => (at, at + 4.0),
            (Make::Trim, _) => return self.toasts.problem("Choose the part first: press Repeat at its start and its end."),
            _ => (0.0, 0.0),
        };
        let Some(ffmpeg) = crate::laptop::files::find_program("ffmpeg.exe") else {
            return self.toasts.problem("This needs FFmpeg. Install it with: winget install ffmpeg");
        };
        let ext = input.extension().map_or_else(|| "mp4".into(), |e| e.to_string_lossy().into_owned());
        let (tag, ext) = match make {
            Make::Frame => (format!("at {}", stamp(at).replace(':', ".")), "png".to_string()),
            Make::Gif => ("clip".into(), "gif".into()),
            Make::Trim => ("trimmed".into(), ext),
            Make::Sound => ("sound".into(), "mp3".into()),
            Make::Silent => ("no sound".into(), ext),
        };
        let out = crate::laptop::files::beside(&input, &tag, &ext);
        let args = words(make, &input.to_string_lossy(), from, to, &out.to_string_lossy());
        if self.testing {
            self.os.log.push(format!("ffmpeg {make:?} {from:.1} {to:.1}"));
            return;
        }
        self.toasts.plain("Making it…");
        self.in_background(move || {
            use std::os::windows::process::CommandExt;
            let run = std::process::Command::new(ffmpeg).args(args).stdin(std::process::Stdio::null()).creation_flags(0x0800_0000).status();
            let made = run.is_ok_and(|s| s.success()).then_some(out);
            Box::new(move |a: &mut crate::app::App| match made {
                Some(p) => {
                    a.sound(Sound::Saved);
                    let show = crate::ui::act(move |a| a.os.reveal(&p));
                    a.toasts.with("clapperboard", "Made beside the video. Press to show it.", show);
                }
                None => a.toasts.problem("FFmpeg couldn't make it from this video."),
            })
        });
    }
    pub(super) fn export_menu(&mut self) {
        let k = self.px();
        let mut o = crate::boxes::Options::new("Export", crate::gfx::r(self.g.w / 2.0, self.g.h - 140.0 * k, 1.0, 1.0));
        for (icon, label, make) in [
            ("camera", "Save this frame as a picture", Make::Frame),
            ("film", "GIF of the repeated part", Make::Gif),
            ("scissors", "Trim to the repeated part", Make::Trim),
            ("music", "The sound as an MP3", Make::Sound),
            ("volume-x", "A copy without sound", Make::Silent),
        ] {
            o.add(icon, label, move |a| a.export_film(make));
        }
        self.open(o);
    }
}
