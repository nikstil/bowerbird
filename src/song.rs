//! Music: the song of a note, played softly, and sound files of your own. Windows reads the files, so mp3, m4a, wav, flac and wma all work.
use crate::base::Within;
use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{LazyLock, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Media::{
            Audio::{WAVEFORMATEX, XAudio2::*},
            MediaFoundation::*,
        },
        System::{
            Com::*,
            LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW},
        },
    },
    core::*,
};

/// Whether Windows has all these parts of itself.
fn there(parts: &[&str]) -> bool {
    parts.iter().all(|p| unsafe { LoadLibraryExW(&HSTRING::from(*p), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_ok())
}
/// Starts the parts of Windows that read songs and films. Some editions (N) come without them, and calling them there would end the app.
pub unsafe fn start_media(how: u32) -> Result<()> {
    static THERE: LazyLock<bool> = LazyLock::new(|| there(&["mfplat.dll", "mfreadwrite.dll"]));
    if !*THERE {
        return Err(Error::new(windows::Win32::Foundation::E_NOTIMPL, "this edition of Windows comes without its media parts"));
    }
    unsafe { MFStartup(MF_VERSION, how) }
}

const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
/// A music file that gives its samples bit by bit, 16 bits each.
struct File {
    r: IMFSourceReader,
    rate: u32,
    ways: u16,
}
impl File {
    unsafe fn open(p: &Path) -> Result<File> {
        unsafe {
            let r = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), None)?;
            r.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            r.SetStreamSelection(AUDIO, true)?;
            let t = MFCreateMediaType()?;
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_PCM)?;
            t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
            r.SetCurrentMediaType(AUDIO, None, &t)?;
            let c = r.GetCurrentMediaType(AUDIO)?;
            Ok(File {
                rate: c.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?,
                ways: c.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.within(1, 8) as u16,
                r,
            })
        }
    }
    /// The next bit. None: that was all.
    unsafe fn more(&self) -> Option<Vec<u8>> {
        unsafe {
            loop {
                let mut flags = 0;
                let mut s = None;
                self.r.ReadSample(AUDIO, 0, None, Some(&mut flags), None, Some(&mut s)).ok()?;
                if let Some(s) = s {
                    let b = s.ConvertToContiguousBuffer().ok()?;
                    let (mut p, mut n) = (std::ptr::null_mut(), 0);
                    b.Lock(&mut p, None, Some(&mut n)).ok()?;
                    let v = std::slice::from_raw_parts(p, n as usize).to_vec();
                    let _ = b.Unlock();
                    return Some(v);
                }
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return None;
                }
            }
        }
    }
}
/// A short sound file as the sound player wants it: 48000 a second, two channels.
pub fn samples(p: &Path) -> Option<Vec<u8>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        start_media(MFSTARTUP_LITE).ok()?;
        let all = (|| {
            let f = File::open(p).ok()?;
            let most = f.rate as usize * f.ways as usize * 2 * 12;
            let mut b = vec![];
            while b.len() < most
                && let Some(x) = f.more()
            {
                b.extend(x);
            }
            Some((b, f.rate, f.ways as usize))
        })();
        let _ = MFShutdown();
        let (b, rate, ways) = all?;
        let s: Vec<i16> = b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        let n = s.len() / ways;
        if n < 2 {
            return None;
        }
        let at = |i: usize, w: usize| s[i.min(n - 1) * ways + w.min(ways - 1)] as f64;
        let k = rate as f64 / 48000.0;
        let mut out = Vec::with_capacity((n as f64 / k) as usize * 4);
        for i in 0..(n as f64 / k) as usize {
            let x = i as f64 * k;
            let (a, f) = (x as usize, x.fract());
            for w in 0..2 {
                out.extend(((at(a, w) * (1.0 - f) + at(a + 1, w) * f) as i16).to_le_bytes());
            }
        }
        Some(out)
    }
}

enum Ask {
    Play(PathBuf, f32),
    Level(f32),
    Stop,
}
#[derive(Default)]
pub struct Songs {
    send: Option<mpsc::Sender<Ask>>,
    now: Option<(PathBuf, f32)>,
    pub silent: bool,
    pub log: Vec<String>,
}
impl Songs {
    pub fn new(silent: bool) -> Songs {
        Songs { silent, ..Default::default() }
    }
    /// What should be heard now, and how loud. The rest goes by itself: it fades in and out, and starts again at the end.
    pub fn want(&mut self, song: Option<(PathBuf, f32)>) {
        if song == self.now {
            return;
        }
        let mut ask = match (&song, &self.now) {
            (Some(s), Some(n)) if s.0 == n.0 => Ask::Level(s.1),
            (Some(s), _) => {
                self.log.push(format!("song {}", s.0.file_name().map_or(String::new(), |f| f.to_string_lossy().into_owned())));
                Ask::Play(s.0.clone(), s.1)
            }
            (None, _) => {
                self.log.push("song off".into());
                Ask::Stop
            }
        };
        self.now = song;
        if self.silent {
            return;
        }
        if let Some(s) = &self.send {
            match s.send(ask) {
                Ok(()) => return,
                Err(back) => {
                    ask = back.0;
                    self.send = None;
                }
            }
        }
        // It had gone to sleep.
        if matches!(ask, Ask::Play(..)) {
            let (s, r) = mpsc::channel();
            let _ = s.send(ask);
            self.send = Some(s);
            let _ = thread::Builder::new().name("song".into()).spawn(move || unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
                if start_media(MFSTARTUP_LITE).is_ok() {
                    let _ = run(r);
                    let _ = MFShutdown();
                }
            });
        }
    }
}
struct Playing {
    path: PathBuf,
    file: Option<File>,
    v: IXAudio2SourceVoice,
    held: VecDeque<Vec<u8>>,
    level: f32,
    to: f32,
    empty: u32,
}
impl Playing {
    unsafe fn new(engine: &IXAudio2, path: PathBuf, to: f32) -> Result<Playing> {
        unsafe {
            let f = File::open(&path)?;
            let size = f.ways * 2;
            let mut v = None;
            engine.CreateSourceVoice(
                &mut v,
                &WAVEFORMATEX {
                    wFormatTag: 1,
                    nChannels: f.ways,
                    nSamplesPerSec: f.rate,
                    nAvgBytesPerSec: f.rate * size as u32,
                    nBlockAlign: size,
                    wBitsPerSample: 16,
                    cbSize: 0,
                },
                0,
                2.0,
                None::<&IXAudio2VoiceCallback>,
                None,
                None,
            )?;
            let v = v.ok_or(Error::empty())?;
            v.SetVolume(0.0, 0)?;
            v.Start(0, 0)?;
            Ok(Playing { path, file: Some(f), v, held: VecDeque::new(), level: 0.0, to, empty: 0 })
        }
    }
    /// Keeps a few seconds ready. At the end it starts again.
    unsafe fn fill(&mut self) {
        unsafe {
            let mut s = XAUDIO2_VOICE_STATE::default();
            self.v.GetState(&mut s, XAUDIO2_VOICE_NOSAMPLESPLAYED);
            while self.held.len() > s.BuffersQueued as usize {
                self.held.pop_front();
            }
            while self.held.iter().map(|b| b.len()).sum::<usize>() < 700_000 && self.held.len() < 60 && self.empty < 3 {
                let Some(f) = &self.file else { return };
                let mut b = vec![];
                while b.len() < 65536
                    && let Some(x) = f.more()
                {
                    b.extend(x);
                }
                if b.is_empty() {
                    self.empty += 1;
                    self.file = File::open(&self.path).ok();
                    continue;
                }
                self.empty = 0;
                let x = XAUDIO2_BUFFER { AudioBytes: b.len() as u32, pAudioData: b.as_ptr(), ..Default::default() };
                if self.v.SubmitSourceBuffer(&x, None).is_err() {
                    return;
                }
                self.held.push_back(b);
            }
        }
    }
    unsafe fn end(self) {
        unsafe {
            let _ = self.v.Stop(0, 0);
            let _ = self.v.FlushSourceBuffers();
            self.v.DestroyVoice();
        }
    }
}
/// Plays until there's been nothing to play for a while.
unsafe fn run(asks: mpsc::Receiver<Ask>) -> Result<()> {
    unsafe {
        let mut engine = None;
        XAudio2CreateWithVersionInfo(&mut engine, 0, XAUDIO2_DEFAULT_PROCESSOR, 0x0A000000)?;
        let engine: IXAudio2 = engine.ok_or(Error::empty())?;
        let mut master = None;
        engine.CreateMasteringVoice(&mut master, 2, 0, 0, PCWSTR::null(), None, windows::Win32::Media::Audio::AudioCategory_GameMedia)?;
        let mut list: Vec<Playing> = vec![];
        let mut quiet = Instant::now();
        loop {
            let moving = list.iter().any(|p| p.level != p.to);
            match asks.recv_timeout(Duration::from_millis(if moving {
                25
            } else if list.is_empty() {
                4000
            } else {
                600
            })) {
                Ok(Ask::Play(path, to)) => {
                    for p in &mut list {
                        p.to = 0.0;
                    }
                    if let Ok(p) = Playing::new(&engine, path, to) {
                        list.push(p);
                    }
                }
                Ok(Ask::Level(to)) => {
                    if let Some(p) = list.last_mut() {
                        p.to = to;
                    }
                }
                Ok(Ask::Stop) => {
                    for p in &mut list {
                        p.to = 0.0;
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            for p in &mut list {
                p.fill();
                let step = if p.to < p.level { 0.03 } else { 0.006 };
                p.level = if (p.to - p.level).abs() <= step { p.to } else { p.level + step * (p.to - p.level).signum() };
                let _ = p.v.SetVolume(p.level, 0);
            }
            let (keep, gone): (Vec<_>, Vec<_>) = std::mem::take(&mut list).into_iter().partition(|p| p.level > 0.0 || p.to > 0.0);
            list = keep;
            for p in gone {
                p.end();
            }
            if !list.is_empty() {
                quiet = Instant::now();
            } else if quiet.elapsed().as_secs() > 60 {
                break;
            } // lets go of the speakers
        }
        for p in list {
            p.end();
        }
        engine.StopEngine();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_reads_a_sound_file() {
        let v = samples(Path::new(r"C:\Windows\Media\tada.wav")).unwrap();
        let secs = v.len() as f64 / 192000.0;
        assert!(secs > 0.5 && secs < 8.0, "{secs}");
        assert!(v.chunks_exact(2).any(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs() > 2000));
        assert!(samples(Path::new(r"C:\Windows\win.ini")).is_none());
    }
    #[test]
    fn a_song_starts_again_after_a_quiet_minute() {
        let (send, gone) = mpsc::channel();
        drop(gone);
        let mut s = Songs { send: Some(send), ..Default::default() };
        s.want(Some((PathBuf::from(r"C:\Windows\Media\tada.wav"), 0.0)));
        assert!(s.send.as_ref().is_some_and(|x| x.send(Ask::Stop).is_ok()));
        s.want(None);
    }
    #[test]
    fn a_missing_part_of_windows_is_noticed() {
        assert!(there(&["kernel32.dll"]));
        assert!(!there(&["kernel32.dll", "no-such-part-of-windows.dll"]));
    }
    #[test]
    fn a_song_keeps_going_without_being_heard() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let song = PathBuf::from(r"C:\Windows\Media\tada.wav");
            if start_media(MFSTARTUP_LITE).is_err() || !song.exists() {
                return println!("Windows has no media parts here: not tried");
            }
            let mut e = None;
            XAudio2CreateWithVersionInfo(&mut e, 0, XAUDIO2_DEFAULT_PROCESSOR, 0x0A000000).unwrap();
            let e = e.unwrap();
            let mut m = None;
            let to = windows::Win32::Media::Audio::AudioCategory_GameMedia;
            if e.CreateMasteringVoice(&mut m, 2, 0, 0, PCWSTR::null(), None, to).is_err() {
                return println!("there's nothing here to hear it with: not tried");
            }
            let mut p = Playing::new(&e, song, 0.0).unwrap();
            p.fill();
            let ready: usize = p.held.iter().map(|b| b.len()).sum();
            assert!(ready >= 700_000, "{ready}");
            let mut s = XAUDIO2_VOICE_STATE::default();
            thread::sleep(Duration::from_millis(400));
            p.v.GetState(&mut s, 0);
            let n = s.SamplesPlayed;
            assert!(n > 4000, "{n}");
            p.end();
        }
    }
}
