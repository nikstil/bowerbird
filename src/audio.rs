//! Plays the sounds. A thread of its own talks to the speakers, so a sound starts the moment you press.
use crate::base::Within;
use crate::{
    sounds::{SOUNDS, Sound},
    studio::{
        bench::{COUNT, Feel},
        knobs::Recipe,
    },
};
use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Media::Audio::{WAVEFORMATEX, XAudio2::*},
    System::Com::*,
};
use windows::core::*;

enum Ask {
    /// Which sound, how loud, how high and how far to a side.
    Play(usize, f32, f32, f32),
    Hush(Option<usize>),
    Ready,
    /// This one was changed: its samples and how loud they are. None: as it came.
    Put(usize, Option<(Arc<Vec<u8>>, f32)>),
    /// Something from the studio, just to listen to.
    Hear(Arc<Vec<u8>>, f32, f32, f32),
    Stop,
}
pub struct Audio {
    send: Option<mpsc::Sender<Ask>>,
    thread: Option<thread::JoinHandle<()>>,
    next: Option<usize>,
    last: (usize, f64),
    pub held: bool,
    pub on: bool,
    pub volume: u32,
    /// Where the last key went: how far to the right and how far up (-1 to 1).
    pub way: (f32, f32),
    /// Softer for now: at night, or while music plays.
    pub softer: f32,
    count: u32,
    pub heard: Vec<&'static str>,
    /// How each sound differs from one time to the next.
    pub feel: [Feel; COUNT],
}

fn index(s: Sound) -> usize {
    SOUNDS.iter().position(|x| x.0 == s).unwrap()
}
/// A sound is never quite the same twice, like real things you touch. How high it is (1: as it was made), how far to the left (-1) or right
/// (1), and how loud. The long ones stay as they are.
pub fn vary(f: &Feel, count: u32, (right, up): (f32, f32)) -> (f32, f32, f32) {
    const STEPS: [f32; 7] = [0.0, 1.0, -0.6, 0.5, -1.0, 0.25, -0.35];
    let step = |by: u32| STEPS[(count * by) as usize % 7];
    let cents = f.cents * step(1) + f.lean_cents * (up + right / 3.0);
    let side = f.lean_side * right + f.side * step(3);
    (2f32.powf(cents / 1200.0).within(0.25, 2.0), side.within(-1.0, 1.0), 10f32.powf(-f.softer * step(2).abs() / 20.0))
}
/// A key going down: a short brush of noise over a low knock. 48000 samples a second, two channels, 16 bits.
fn key_click() -> Arc<Vec<u8>> {
    static MADE: std::sync::OnceLock<Arc<Vec<u8>>> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let (mut seed, mut slow, mut slower) = (0x2545_f491u32, 0.0f32, 0.0f32);
        let mut out = vec![];
        for i in 0..2400 {
            let t = i as f32 / 48000.0;
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let noise = seed as f32 / u32::MAX as f32 * 2.0 - 1.0;
            // Only the middle of the noise, so it doesn't hiss.
            slow += (noise - slow) * 0.35;
            slower += (noise - slower) * 0.05;
            let brush = (slow - slower) * (-t * 260.0).exp();
            let knock = (std::f32::consts::TAU * 190.0 * t).sin() * (-t * 140.0).exp();
            let v = ((brush * 0.55 + knock * 0.3) * (t * 2000.0).min(1.0)).clamp(-1.0, 1.0);
            let s = (v * 20000.0) as i16;
            out.extend(s.to_le_bytes());
            out.extend(s.to_le_bytes());
        }
        Arc::new(out)
    })
    .clone()
}
struct Watch(Arc<AtomicBool>);
impl IXAudio2EngineCallback_Impl for Watch {
    fn OnProcessingPassStart(&self) {}
    fn OnProcessingPassEnd(&self) {}
    fn OnCriticalError(&self, _: HRESULT) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Audio {
    /// Without speakers it only keeps a list of what it would have played, for tests.
    pub fn new(speakers: bool) -> Audio {
        let (mut send, mut thread) = (None, None);
        if speakers {
            let (s, r) = mpsc::channel();
            send = Some(s);
            thread = thread::Builder::new().name("sounds".into()).spawn(move || run(r)).ok();
        }
        Audio {
            send,
            thread,
            next: None,
            last: (0, -1e6),
            held: false,
            on: true,
            volume: 70,
            way: (0.0, 0.0),
            softer: 1.0,
            count: 0,
            heard: vec![],
            feel: std::array::from_fn(|i| Feel::of(&Recipe::made(SOUNDS[i].1.name))),
        }
    }
    pub fn speaks(&self) -> bool {
        self.send.is_some()
    }
    fn tell(&self, a: Ask) {
        if let Some(s) = &self.send {
            let _ = s.send(a);
        }
    }
    /// Have the speakers ready before they're needed.
    pub fn ready(&self) {
        if self.on {
            self.tell(Ask::Ready);
        }
    }
    /// Puts a changed sound in place of the one that came with the app: samples (48000 a second, two channels, 16 bits) and how loud they
    /// are.
    pub fn put(&self, i: usize, made: Option<(Arc<Vec<u8>>, f32)>) {
        self.tell(Ask::Put(i, made));
    }
    /// Plays something from the studio right away: its samples, how loud they are, and how much higher, to which side and how loud it is
    /// this time. Alone: whatever plays now stops.
    pub fn hear(&mut self, pcm: Arc<Vec<u8>>, gain: f32, (high, side, loud): (f32, f32, f32), alone: bool) {
        self.next = None;
        self.heard.push("studio");
        if alone {
            self.tell(Ask::Hush(None));
        }
        self.tell(Ask::Hear(pcm, self.strength() * gain * loud, high, side));
    }
    /// A soft key, for writing mode: never twice quite the same.
    pub fn tap(&mut self) {
        if !self.on {
            return;
        }
        self.heard.push("key");
        self.count += 1;
        const STEPS: [f32; 7] = [0.0, 1.0, -0.6, 0.5, -1.0, 0.25, -0.35];
        let step = STEPS[self.count as usize * 3 % 7];
        self.tell(Ask::Hear(key_click(), self.strength() * 0.5 * (1.0 - 0.2 * step.abs()), 1.0 + 0.07 * step, 0.25 * step));
    }
    /// Ask for a sound. When several are asked for at the same moment, only the most important one plays.
    pub fn ask(&mut self, s: Sound) {
        let s = index(s);
        if self.next.is_none_or(|n| s > n) {
            self.next = Some(s);
        }
    }
    /// Whether something more important than a pop-up opening was heard just now.
    pub fn busy(&self, now: f64) -> bool {
        now - self.last.1 < 0.8 && self.last.0 > index(Sound::Popup)
    }
    /// Plays what was asked for.
    pub fn flush(&mut self, now: f64) {
        let Some(i) = self.next.take() else { return };
        if !self.on {
            return;
        }
        let (s, made) = &SOUNDS[i];
        let since = (now - self.last.1) * 1000.0;
        let same = self.last.0 == i;
        let soft = self.held && made.held > 0;
        let gap = if soft { made.held } else { made.gap } as f64;
        if if same { since < gap } else { since < 80.0 && i < self.last.0 } {
            if self.held && *s == Sound::End {
                self.last.1 = now;
            }
            return;
        } // once is enough, however long you hold it
        if *s == Sound::Open && since < 500.0 && [Sound::Select, Sound::Choose].contains(&SOUNDS[self.last.0].0) {
            return;
        } // you've just heard yourself choose this
        self.last = (i, now);
        self.heard.push(made.name);
        self.tell(Ask::Hush(Some(i)));
        self.count += 1;
        let (high, side, loud) = vary(&self.feel[i], self.count, self.way);
        self.tell(Ask::Play(i, self.strength() * loud * if soft { 0.6 } else { 1.0 }, high, side));
    }
    fn strength(&self) -> f32 {
        (self.volume as f32 / 100.0).powi(2) * self.softer
    }
    /// Plays only this sound, right away, for the settings: not the one of the button you pressed for it.
    pub fn play(&mut self, s: Sound) {
        let i = index(s);
        self.next = None;
        self.last = (i, self.last.1);
        self.heard.push(SOUNDS[i].1.name);
        self.tell(Ask::Hush(None));
        self.tell(Ask::Play(i, self.strength(), 1.0, 0.0));
    }
    /// Fades out everything.
    pub fn hush(&mut self) {
        self.next = None;
        self.tell(Ask::Hush(None));
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        self.tell(Ask::Stop);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Speakers {
    engine: IXAudio2,
    _master: IXAudio2MasteringVoice,
    voices: Vec<Voice>,
    broken: Arc<AtomicBool>,
    _watch: ScopedInterface<'static, IXAudio2EngineCallback>,
    awake: bool,
    /// The last sound that had to make room: the speakers may still be reading it for a moment.
    _before: Option<Arc<Vec<u8>>>,
}
struct Voice {
    v: IXAudio2SourceVoice,
    sound: usize,
    since: Instant,
    level: f32,
    fading: bool,
    _keep: Option<Arc<Vec<u8>>>,
}

unsafe fn open() -> Option<Speakers> {
    unsafe {
        let mut engine = None;
        XAudio2CreateWithVersionInfo(&mut engine, 0, XAUDIO2_DEFAULT_PROCESSOR, 0x0A000000).ok()?;
        let engine: IXAudio2 = engine?;
        let broken = Arc::new(AtomicBool::new(false));
        let watch = IXAudio2EngineCallback::new(Box::leak(Box::new(Watch(broken.clone()))));
        engine.RegisterForCallbacks(&*watch).ok()?;
        let mut master = None;
        engine
            .CreateMasteringVoice(&mut master, 2, 48000, 0, PCWSTR::null(), None, windows::Win32::Media::Audio::AudioCategory_SoundEffects)
            .ok()?;
        let format = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 2,
            nSamplesPerSec: 48000,
            nAvgBytesPerSec: 192000,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        let voices = (0..10)
            .filter_map(|_| {
                let mut v = None;
                engine.CreateSourceVoice(&mut v, &format, 0, 2.0, None::<&IXAudio2VoiceCallback>, None, None).ok()?;
                Some(Voice { v: v?, sound: 0, since: Instant::now(), level: 0.0, fading: false, _keep: None })
            })
            .collect();
        Some(Speakers { engine, _master: master?, voices, broken, _watch: watch, awake: true, _before: None })
    }
}
impl Speakers {
    unsafe fn left(v: &Voice) -> u32 {
        unsafe {
            let mut s = XAUDIO2_VOICE_STATE::default();
            v.v.GetState(&mut s, XAUDIO2_VOICE_NOSAMPLESPLAYED);
            s.BuffersQueued
        }
    }
    unsafe fn wake(&mut self) {
        unsafe {
            if !self.awake {
                self.awake = self.engine.StartEngine().is_ok();
                if !self.awake {
                    self.broken.store(true, Ordering::Relaxed);
                }
            }
        }
    }
    unsafe fn play(&mut self, i: usize, level: f32, high: f32, side: f32, own: Option<(Arc<Vec<u8>>, f32)>) {
        unsafe {
            self.wake();
            let at = self
                .voices
                .iter()
                .position(|v| Self::left(v) == 0)
                .unwrap_or_else(|| (0..self.voices.len()).min_by_key(|&i| self.voices[i].since).unwrap_or(0));
            let Some(v) = self.voices.get_mut(at) else { return };
            let pcm: &[u8] = match (&own, SOUNDS.get(i)) {
                (Some(o), _) => &o.0,
                (None, Some(s)) => s.1.pcm,
                _ => return,
            };
            if pcm.len() < 8 {
                return;
            }
            let gain = own.as_ref().map_or_else(|| SOUNDS[i].1.gain, |o| o.1);
            let _ = v.v.Stop(0, 0);
            let _ = v.v.FlushSourceBuffers();
            (v.sound, v.since, v.level, v.fading) = (i, Instant::now(), level * gain, false);
            let _ = v.v.SetVolume(v.level, 0);
            let _ = v.v.SetFrequencyRatio(high, 0);
            let (l, r) = ((1.0 - side).min(1.0), (1.0 + side).min(1.0));
            let _ = v.v.SetOutputMatrix(None, 2, 2, [l, 0.0, 0.0, r].as_ptr(), 0);
            let b = XAUDIO2_BUFFER {
                Flags: XAUDIO2_END_OF_STREAM,
                AudioBytes: pcm.len() as u32 & !3,
                pAudioData: pcm.as_ptr(),
                ..Default::default()
            };
            if v.v.SubmitSourceBuffer(&b, None).is_err() || v.v.Start(0, 0).is_err() {
                self.broken.store(true, Ordering::Relaxed);
            }
            self._before = std::mem::replace(&mut v._keep, own.map(|o| o.0));
        }
    }
}
fn run(asks: mpsc::Receiver<Ask>) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let mut own: HashMap<usize, (Arc<Vec<u8>>, f32)> = HashMap::new();
        let mut out = open();
        let mut used = Instant::now();
        let mut tried = Instant::now();
        loop {
            let fading = out.as_ref().is_some_and(|o| o.voices.iter().any(|v| v.fading));
            let ask = asks.recv_timeout(if fading { Duration::from_millis(12) } else { Duration::from_secs(20) });
            if out.as_ref().is_some_and(|o| o.broken.load(Ordering::Relaxed)) || (out.is_none() && tried.elapsed().as_secs() > 3) {
                if let Some(o) = out.take() {
                    o.engine.StopEngine();
                }
                out = open();
                tried = Instant::now();
            } // other headphones, perhaps
            match ask {
                Ok(Ask::Stop) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Ok(Ask::Put(i, made)) => {
                    match made {
                        Some(m) => own.insert(i, m),
                        None => own.remove(&i),
                    };
                }
                Ok(Ask::Hear(pcm, level, high, side)) => {
                    used = Instant::now();
                    if let Some(o) = &mut out {
                        o.play(usize::MAX, level, high, side, Some((pcm, 1.0)));
                    }
                }
                Ok(Ask::Ready) => {
                    used = Instant::now();
                    if let Some(o) = &mut out {
                        o.wake();
                    }
                }
                Ok(Ask::Play(i, level, high, side)) => {
                    used = Instant::now();
                    if let Some(o) = &mut out {
                        o.play(i, level, high, side, own.get(&i).cloned());
                    }
                }
                Ok(Ask::Hush(which)) => {
                    if let Some(o) = &mut out {
                        for v in &mut o.voices {
                            if which.is_none_or(|w| w == v.sound) && Speakers::left(v) > 0 {
                                v.fading = true;
                            }
                        }
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
            if let Some(o) = &mut out {
                for v in o.voices.iter_mut().filter(|v| v.fading) {
                    v.level *= 0.84;
                    if v.level < 0.002 || Speakers::left(v) == 0 {
                        let _ = v.v.Stop(0, 0);
                        let _ = v.v.FlushSourceBuffers();
                        v.fading = false;
                    } else {
                        let _ = v.v.SetVolume(v.level, 0);
                    }
                }
                // Let go of the speakers when it's been quiet, so the computer can sleep. Not too soon: wireless headphones doze off and
                // miss the next one.
                if o.awake && used.elapsed().as_secs() > 120 {
                    o.engine.StopEngine();
                    o.awake = false;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Close to how the sound was made, but never the same twice in a row, and going right sounds from the right.
    #[test]
    fn sounds_vary() {
        let vary = |s: Sound, count: u32, way: (f32, f32)| super::vary(&Feel::of(&Recipe::made(SOUNDS[index(s)].1.name)), count, way);
        for (s, long) in [
            (Sound::Move, false),
            (Sound::Section, false),
            (Sound::End, false),
            (Sound::Home, true),
            (Sound::Trophy, true),
            (Sound::Start, true),
        ] {
            for n in 0..50 {
                let (a, b) = (vary(s, n, (0.0, 0.0)), vary(s, n + 1, (0.0, 0.0)));
                if long {
                    assert_eq!(a, (1.0, 0.0, 1.0));
                } else {
                    assert!((a.0 - b.0).abs() > 0.004, "{n}: {a:?} {b:?}");
                }
                for way in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                    let v = vary(s, n, way);
                    assert!((0.88..=1.12).contains(&v.0), "{n} {way:?}: {v:?}");
                    if !long {
                        assert_eq!(v.1.partial_cmp(&0.0), way.0.partial_cmp(&0.0));
                    }
                }
            }
        }
        assert!(vary(Sound::Move, 3, (0.0, 1.0)).0 > vary(Sound::Move, 3, (0.0, -1.0)).0, "up is higher than down");
    }
}
