//! Voice notes: hold F9 and talk, or press it once and again when you're done. It lands in your Inbox.
use crate::base::{DAY, civil, clock, long_date};
use crate::{app::*, gfx::*, sounds::Sound, ui::*};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    thread,
    time::Duration,
};
use windows::Win32::Media::Audio::{
    CALLBACK_NULL, HWAVEIN, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WHDR_DONE, waveInAddBuffer, waveInClose, waveInOpen,
    waveInPrepareHeader, waveInReset, waveInStart, waveInUnprepareHeader,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_F9};
use windows::core::PSTR;

const RATE: u32 = 22050;
/// No voice note goes on for longer than this.
const LONGEST: usize = RATE as usize * 2 * 60 * 10;

pub struct Voice {
    stop: Arc<AtomicBool>,
    /// How loud it was a moment ago, and the loudest so far (0 to 32767).
    level: Arc<AtomicU32>,
    loudest: Arc<AtomicU32>,
    thread: Option<thread::JoinHandle<Result<Vec<u8>, String>>>,
    began: f64,
    /// F9 is still down from starting it: letting go ends it, unless that's right away.
    held: bool,
}

/// Listens to the microphone until told to stop. 16-bit samples, one channel.
fn listen(stop: Arc<AtomicBool>, level: Arc<AtomicU32>, loudest: Arc<AtomicU32>) -> Result<Vec<u8>, String> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 1,
        nSamplesPerSec: RATE,
        nAvgBytesPerSec: RATE * 2,
        nBlockAlign: 2,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    let size = size_of::<WAVEHDR>() as u32;
    let mut out = vec![];
    unsafe {
        let mut mic = HWAVEIN::default();
        if waveInOpen(Some(&mut mic), WAVE_MAPPER, &format, None, None, CALLBACK_NULL) != 0 {
            return Err("There's no microphone to listen with, or Windows doesn't let apps use it.".into());
        }
        // Four pieces of a quarter of a second, filled in turn.
        let mut room: Vec<Vec<u8>> = (0..4).map(|_| vec![0u8; RATE as usize / 2]).collect();
        let mut heads: Vec<Box<WAVEHDR>> = room
            .iter_mut()
            .map(|b| Box::new(WAVEHDR { lpData: PSTR(b.as_mut_ptr()), dwBufferLength: b.len() as u32, ..Default::default() }))
            .collect();
        for h in &mut heads {
            waveInPrepareHeader(mic, &mut **h, size);
            waveInAddBuffer(mic, &mut **h, size);
        }
        waveInStart(mic);
        let mut next = 0;
        loop {
            let last = stop.load(Ordering::Relaxed) || out.len() >= LONGEST;
            if last {
                // Gives back every piece, with whatever it has.
                waveInReset(mic);
            }
            for _ in 0..heads.len() {
                let h = &mut heads[next];
                if std::ptr::addr_of!(h.dwFlags).read_unaligned() & WHDR_DONE == 0 {
                    break;
                }
                let got = &room[next][..(h.dwBytesRecorded as usize).min(room[next].len())];
                let peak = got.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() as u32).max().unwrap_or(0);
                level.store(peak, Ordering::Relaxed);
                loudest.fetch_max(peak, Ordering::Relaxed);
                out.extend_from_slice(got);
                if !last {
                    h.dwFlags &= !WHDR_DONE;
                    h.dwBytesRecorded = 0;
                    waveInAddBuffer(mic, &mut **h, size);
                }
                next = (next + 1) % heads.len();
            }
            if last {
                break;
            }
            thread::sleep(Duration::from_millis(40));
        }
        for h in &mut heads {
            waveInUnprepareHeader(mic, &mut **h, size);
        }
        waveInClose(mic);
    }
    Ok(out)
}
/// The samples as a sound file.
fn wav(pcm: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(pcm.len() + 44);
    f.extend(b"RIFF");
    f.extend((pcm.len() as u32 + 36).to_le_bytes());
    f.extend(b"WAVEfmt ");
    f.extend(16u32.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend(1u16.to_le_bytes());
    f.extend(RATE.to_le_bytes());
    f.extend((RATE * 2).to_le_bytes());
    f.extend(2u16.to_le_bytes());
    f.extend(16u16.to_le_bytes());
    f.extend(b"data");
    f.extend((pcm.len() as u32).to_le_bytes());
    f.extend(pcm);
    f
}

impl App {
    /// Starts a voice note, or ends the one that's going.
    pub fn voice(&mut self) {
        if self.voice.is_some() {
            return self.end_voice(true);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (level, loudest) = (Arc::new(AtomicU32::new(0)), Arc::new(AtomicU32::new(0)));
        let (s, l, m) = (stop.clone(), level.clone(), loudest.clone());
        // (A test never touches the microphone: it gets a second of quiet.)
        let thread = if self.os.real {
            thread::Builder::new().name("voice".into()).spawn(move || listen(s, l, m)).ok()
        } else {
            loudest.store(12000, Ordering::Relaxed);
            thread::Builder::new().spawn(move || Ok(vec![0u8; RATE as usize * 2])).ok()
        };
        let held = self.os.real && unsafe { GetAsyncKeyState(VK_F9.0 as i32) } < 0;
        self.voice = Some(Voice { stop, level, loudest, thread, began: self.t, held });
    }
    /// Stops listening. Keeps it, unless it's to be thrown away.
    pub fn end_voice(&mut self, keep: bool) {
        let Some(mut v) = self.voice.take() else { return };
        v.stop.store(true, Ordering::Relaxed);
        let heard = v.thread.take().and_then(|t| t.join().ok()).unwrap_or_else(|| Err("The recording stopped by itself.".into()));
        if !keep {
            self.sound(Sound::Cancel);
            return self.toasts.plain("Voice note thrown away.");
        }
        let pcm = match heard {
            Ok(p) => p,
            Err(e) => {
                self.sound(Sound::Problem);
                return self.toasts.problem(e);
            }
        };
        if pcm.len() < RATE as usize {
            self.sound(Sound::Cancel);
            return self.toasts.plain("That was too short to keep.");
        }
        let day = civil(self.now);
        let s = self.now.rem_euclid(DAY);
        let name = format!("Voice {}-{:02}-{:02} {:02}.{:02}.{:02}.wav", day.0, day.1, day.2, s / 3600, s / 60 % 60, s % 60);
        if let Err(e) = self.v.create(&format!("Files/Voice/{name}"), &wav(&pcm)) {
            return self.toasts.problem(format!("The voice note couldn't be saved: {e}"));
        }
        let line = format!("Voice note, {}, {}:\n![[{name}]]", long_date(self.now), clock(self.now));
        if !self.add_line("Inbox.md", &line, "The voice note is out of your Inbox again.") {
            return;
        }
        self.v.refresh();
        self.s.add("voice note");
        self.sound(Sound::Saved);
        if v.loudest.load(Ordering::Relaxed) < 300 {
            self.toasts.problem("Saved, but it sounds silent. Is your microphone on?");
        } else {
            self.toasts.with("mic", "Voice note saved to your Inbox. Press to see it.", act(|a| a.open_note("Inbox.md", None)));
        }
    }
    /// Letting go of F9 ends the note, when you've been holding it.
    pub fn tend_voice(&mut self) {
        let t = self.t;
        let Some(v) = &mut self.voice else { return };
        // There's no microphone, or it's as long as it can be.
        if v.thread.as_ref().is_some_and(|t| t.is_finished()) {
            return self.end_voice(true);
        }
        if !v.held || unsafe { GetAsyncKeyState(VK_F9.0 as i32) } < 0 {
            return;
        }
        if t - v.began < 0.6 {
            v.held = false;
        } else {
            self.end_voice(true);
        }
    }
    /// What says it's listening, over everything.
    pub fn draw_voice(&mut self) {
        let Some(v) = &self.voice else { return };
        self.ui.moving = true;
        let (w, u) = (self.g.w, self.u);
        let secs = (self.t - v.began).max(0.0) as u32;
        let level = (v.level.load(Ordering::Relaxed) as f32 / 16000.0).min(1.0);
        let held = v.held;
        let (bw, bh) = (self.m(430.0, 600.0), self.m(64.0, 92.0));
        let b = r((w - bw) / 2.0, self.g.h - bh - 30.0 * u, bw, bh);
        self.g.shadow(b, 24.0 * u, 0.6);
        self.g.block(b, bh / 2.0, [0.07, 0.08, 0.11, 0.97]);
        let dot = bh * 0.2 + bh * 0.22 * level;
        let cx = b.x + bh * 0.55;
        self.g.block(r(cx - dot / 2.0, b.cy() - dot / 2.0, dot, dot), dot / 2.0, [0.95, 0.3, 0.3, 1.0]);
        let tx = b.x + bh * 1.05;
        let size = self.m(14.0, 20.0);
        let title = format!("Listening   {}:{:02}", secs / 60, secs % 60);
        self.g.text(&title, tx, b.cy() - size * 1.3, font(size).weight(600).lines(1), bw * 0.5, white(0.97));
        let how = if held { "Let go of F9 to save" } else { "F9 to save" };
        self.g.text(how, tx, b.cy() + size * 0.15, font(size * 0.85).lines(1), bw * 0.5, white(0.6));
        let ph = self.m(38.0, 56.0);
        let (px, py) = (b.right() - self.m(180.0, 254.0), b.cy() - ph / 2.0);
        let save = self.pill(id("voice save"), (px, py), "Save", Some("check"), 0.0, false, act(|a| a.end_voice(true)));
        self.pill(id("voice drop"), (save.right() + 8.0 * u, py), "", Some("trash-2"), 0.0, false, act(|a| a.end_voice(false)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_sound_file_that_says_how_long_it_is() {
        let f = wav(&[1, 2, 3, 4]);
        assert_eq!(f.len(), 48);
        assert_eq!(&f[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(f[4..8].try_into().unwrap()), 40);
        assert_eq!(u32::from_le_bytes(f[40..44].try_into().unwrap()), 4);
    }
}
