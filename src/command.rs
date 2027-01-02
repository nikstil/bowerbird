//! Voice commands: press F8 and say "open Blender". Windows' own speech recogniser does the listening, on this computer,
//! and only for the phrases listed here; no sound is kept or sent anywhere.
use crate::{app::*, playing::Ask, sounds::Sound, things::Thing, ui::*};
use std::{io::Write, rc::Rc, sync::mpsc};

#[derive(Clone)]
enum Order {
    Page(String),
    Tab(String),
    Thing(Rc<Thing>),
    Back,
    Music(Ask),
}

/// What the recogniser is told: listen once for one of these, and say which.
/// `wave` takes the sound from a file, for checking it without a microphone.
pub fn script(phrases: &[String], wave: Option<&str>) -> String {
    let all = base64(phrases.join("\n").as_bytes());
    let from = match wave {
        Some(w) => format!("$r.SetInputToWaveFile('{}')", w.replace('\'', "''")),
        None => "$r.SetInputToDefaultAudioDevice()".into(),
    };
    [
        "$ErrorActionPreference = 'Stop'; try { Add-Type -AssemblyName System.Speech",
        &format!("$p = [string[]]([Text.Encoding]::UTF8.GetString([Convert]::FromBase64String('{all}')) -split \"`n\")"),
        "$i = [System.Speech.Recognition.SpeechRecognitionEngine]::InstalledRecognizers() | Where-Object { $_.Culture.TwoLetterISOLanguageName -eq 'en' } | Select-Object -First 1",
        "if (-not $i) { throw 'Windows has no English speech recogniser. Add English under Settings, Time & language.' }",
        "$r = New-Object System.Speech.Recognition.SpeechRecognitionEngine $i",
        "$c = New-Object System.Speech.Recognition.Choices; $c.Add($p)",
        "$g = New-Object System.Speech.Recognition.GrammarBuilder; $g.Culture = $i.Culture; $g.Append($c)",
        "$r.LoadGrammar((New-Object System.Speech.Recognition.Grammar $g))",
        &from,
        "$got = $r.Recognize([TimeSpan]::FromSeconds(7))",
        "if ($got) { 'BB ' + $got.Confidence.ToString([Globalization.CultureInfo]::InvariantCulture) + '|' + $got.Text } else { 'BB none' } } catch { 'BB error|' + $_.Exception.Message }",
    ]
    .join("; ")
}

/// Runs the recogniser and returns what it heard, if it was sure enough.
pub fn listen(script: &str) -> Result<Option<String>, String> {
    use std::os::windows::process::CommandExt;
    const NO_WINDOW: u32 = 0x0800_0000;
    let mut child = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", "-"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|e| format!("The recogniser couldn't be started: {e}"))?;
    if let Some(mut to) = child.stdin.take() {
        to.write_all(script.as_bytes()).and_then(|_| to.write_all(b"\r\n\r\n")).map_err(|e| e.to_string())?;
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let out = String::from_utf8_lossy(&out.stdout);
    let said = out.lines().find_map(|l| l.trim().strip_prefix("BB ")).ok_or("The recogniser didn't answer.")?;
    match said.split_once('|') {
        Some(("error", why)) => Err(why.to_string()),
        Some((sure, phrase)) if sure.parse::<f32>().is_ok_and(|s| s >= 0.4) => Ok(Some(phrase.to_string())),
        _ => Ok(None),
    }
}

pub fn base64(b: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = c.iter().enumerate().fold(0u32, |n, (i, x)| n | (u32::from(*x) << (16 - 8 * i)));
        for i in 0..4 {
            out.push(if i <= c.len() { SIGNS[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}

/// How a name is said: without signs that a voice can't pronounce.
fn spoken(name: &str) -> String {
    name.chars()
        .map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl App {
    fn orders(&self) -> Vec<(String, Order)> {
        let mut all: Vec<(String, Order)> = vec![
            ("go back".into(), Order::Back),
            ("play music".into(), Order::Music(Ask::Toggle)),
            ("pause music".into(), Order::Music(Ask::Pause)),
            ("next song".into(), Order::Music(Ask::Next)),
            ("previous song".into(), Order::Music(Ask::Back)),
        ];
        for t in &self.home.tabs {
            all.push((format!("go to {}", spoken(t)), Order::Tab(t.clone())));
        }
        for t in self.things.games.iter().chain(&self.things.apps).chain(&self.things.own).chain(&self.things.players) {
            all.push((format!("open {}", spoken(&t.title)), Order::Thing(t.clone())));
        }
        for title in crate::search::Search::page_titles(self) {
            all.push((format!("open {}", spoken(&title)), Order::Page(title)));
        }
        all
    }
    /// Listens for one command.
    pub fn voice_command(&mut self) {
        if std::mem::replace(&mut self.listening, true) {
            return;
        }
        self.s.add("commands");
        let orders = self.orders();
        let phrases: Vec<String> = orders.iter().map(|o| o.0.clone()).collect();
        let text = script(&phrases, None);
        self.sound(Sound::Select);
        self.toasts.plain("Listening… say “open Blender”, “go to Games” or “pause music”.");
        let (tx, rx) = mpsc::channel();
        let wake = self.wake.clone();
        // A test never uses the microphone.
        if self.os.real {
            std::thread::spawn(move || {
                let _ = tx.send(listen(&text));
                wake();
            });
        } else {
            let _ = tx.send(Ok(std::mem::take(&mut self.os.answer).into_iter().next()));
        }
        self.busy_with.push(Box::new(move |a| {
            let heard = match rx.try_recv() {
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(h) => h,
                Err(_) => Err("The recogniser stopped.".into()),
            };
            a.listening = false;
            a.toasts.hurry(a.t);
            match heard {
                Ok(Some(phrase)) => match orders.iter().find(|o| o.0.eq_ignore_ascii_case(&phrase)) {
                    Some((said, order)) => {
                        a.toasts.with("mic", format!("“{said}”"), Act::None);
                        a.obey(order.clone());
                    }
                    None => a.toasts.problem(format!("There's nothing to do for “{phrase}”.")),
                },
                Ok(None) => a.toasts.problem("Didn't catch that. Press F8 and try again."),
                Err(e) => a.toasts.problem(e),
            }
            false
        }));
    }
    fn obey(&mut self, order: Order) {
        match order {
            Order::Page(p) => {
                self.open_named(&p);
            }
            Order::Tab(t) => self.show_tab(&t),
            Order::Thing(t) => self.launch(&t),
            Order::Back => self.back(),
            Order::Music(ask) => self.player(ask),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_as_they_are_said() {
        assert_eq!(spoken("Counter-Strike 2™"), "Counter Strike 2");
        assert_eq!(base64(b"hello!?"), "aGVsbG8hPw==");
    }
    /// Has Windows speak a command into a file, and the recogniser listen to the file.
    /// `cargo test hears_a_spoken_command -- --ignored`
    #[test]
    #[ignore]
    fn hears_a_spoken_command() {
        let wave = std::env::temp_dir().join(format!("bb voice {}.wav", std::process::id()));
        let path = wave.to_string_lossy().into_owned();
        let speak = format!(
            "Add-Type -AssemblyName System.Speech; $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.SelectVoiceByHints('Female', 'NotSet', 0, [Globalization.CultureInfo]'en-US'); $s.SetOutputToWaveFile('{path}'); $s.Speak('open Blender'); $s.Dispose(); 'BB 1|spoken'"
        );
        assert_eq!(listen(&speak).unwrap().as_deref(), Some("spoken"));
        let phrases: Vec<String> = ["open Blender", "open Photoshop", "go to Games", "pause music"].map(String::from).to_vec();
        let heard = listen(&script(&phrases, Some(&path)));
        let _ = std::fs::remove_file(&wave);
        assert_eq!(heard.unwrap().as_deref(), Some("open Blender"));
    }
}
