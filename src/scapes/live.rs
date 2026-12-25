//! Plays the soundscape. A thread of its own makes the sound a little ahead of the speakers, and ends when nothing is left to hear.
use super::{
    dsp::{Block, N, RATE},
    mix::{COUNT, Mixer, Wish},
};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{AudioCategory_GameMedia, WAVEFORMATEX, XAudio2::*};
use windows::Win32::System::{Com::*, Threading::*};
use windows::core::*;

/// What the thread tells the menu, so you can see what you hear.
#[derive(Default)]
struct Shared {
    heard: [AtomicU32; COUNT],
    /// How many times lightning struck, how near and on which side.
    struck: AtomicU32,
    near: AtomicU32,
    side: AtomicU32,
    over: AtomicBool,
}
#[derive(Default)]
pub struct Live {
    speakers: bool,
    tell: Option<mpsc::Sender<Wish>>,
    thread: Option<thread::JoinHandle<()>>,
    shared: Arc<Shared>,
    pub wish: Wish,
    seen: u32,
}
impl Live {
    pub fn new(speakers: bool) -> Live {
        let mut l = Live::default();
        l.speakers = speakers;
        l
    }
    /// What should be heard from now on.
    pub fn want(&mut self, wish: Wish) {
        if wish == self.wish && !(self.shared.over.load(Relaxed) && wish.sounds()) {
            return;
        }
        self.wish = wish.clone();
        if !self.speakers {
            return;
        }
        if self.shared.over.load(Relaxed) || self.tell.is_none() {
            self.tell = None;
            if let Some(t) = self.thread.take() {
                let _ = t.join();
            }
            if !wish.sounds() {
                return;
            }
            let (tell, told) = mpsc::channel();
            self.shared = Arc::default();
            self.seen = 0;
            let (shared, first) = (self.shared.clone(), wish.clone());
            self.thread = thread::Builder::new().name("soundscape".into()).spawn(move || run(told, first, &shared)).ok();
            self.tell = Some(tell);
        }
        if let Some(t) = &self.tell {
            let _ = t.send(wish);
        }
    }
    /// How loud one of the sounds is right now.
    pub fn heard(&self, i: usize) -> f32 {
        f32::from_bits(self.shared.heard[i].load(Relaxed))
    }
    /// Lightning that struck since you last asked: how near it was, from 0 to 1, and on which side.
    pub fn lightning(&mut self) -> Option<(f32, f32)> {
        let n = self.shared.struck.load(Relaxed);
        if n == self.seen {
            return None;
        }
        self.seen = n;
        Some((f32::from_bits(self.shared.near.load(Relaxed)), f32::from_bits(self.shared.side.load(Relaxed))))
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        self.tell = None;
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

struct Broken(Arc<AtomicBool>);
impl IXAudio2EngineCallback_Impl for Broken {
    fn OnProcessingPassStart(&self) {}
    fn OnProcessingPassEnd(&self) {}
    fn OnCriticalError(&self, _: HRESULT) {
        self.0.store(true, Relaxed);
    }
}
struct Speakers {
    voice: IXAudio2SourceVoice,
    _master: IXAudio2MasteringVoice,
    engine: IXAudio2,
    broken: Arc<AtomicBool>,
    _watch: ScopedInterface<'static, IXAudio2EngineCallback>,
}
/// How many blocks wait for the speakers.
const AHEAD: usize = 4;
impl Speakers {
    fn open() -> Option<Speakers> {
        unsafe {
            let mut engine = None;
            XAudio2CreateWithVersionInfo(&mut engine, 0, XAUDIO2_DEFAULT_PROCESSOR, 0x0A000000).ok()?;
            let engine: IXAudio2 = engine?;
            let broken = Arc::new(AtomicBool::new(false));
            let watch = IXAudio2EngineCallback::new(Box::leak(Box::new(Broken(broken.clone()))));
            engine.RegisterForCallbacks(&*watch).ok()?;
            let mut master = None;
            engine.CreateMasteringVoice(&mut master, 2, RATE as u32, 0, PCWSTR::null(), None, AudioCategory_GameMedia).ok()?;
            let bytes = 8;
            let format = WAVEFORMATEX {
                wFormatTag: 3,
                nChannels: 2,
                nSamplesPerSec: RATE as u32,
                nAvgBytesPerSec: RATE as u32 * bytes,
                nBlockAlign: bytes as u16,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            let mut voice = None;
            engine.CreateSourceVoice(&mut voice, &format, 0, 1.0, None::<&IXAudio2VoiceCallback>, None, None).ok()?;
            let voice: IXAudio2SourceVoice = voice?;
            voice.Start(0, 0).ok()?;
            Some(Speakers { voice, _master: master?, engine, broken, _watch: watch })
        }
    }
    fn waiting(&self) -> usize {
        let mut s = XAUDIO2_VOICE_STATE::default();
        unsafe { self.voice.GetState(&mut s, XAUDIO2_VOICE_NOSAMPLESPLAYED) };
        s.BuffersQueued as usize
    }
    fn play(&self, b: &[[f32; 2]]) {
        let b = XAUDIO2_BUFFER { AudioBytes: size_of_val(b) as u32, pAudioData: b.as_ptr() as _, ..Default::default() };
        if unsafe { self.voice.SubmitSourceBuffer(&b, None) }.is_err() {
            self.broken.store(true, Relaxed);
        }
    }
}

fn run(told: mpsc::Receiver<Wish>, mut wish: Wish, shared: &Shared) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_ABOVE_NORMAL);
    }
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_millis() as u32);
    let mut mixer = Mixer::new(seed);
    let mut out = Speakers::open();
    let mut tried = Instant::now();
    // The speakers read a block while the next ones are made: each keeps its place until it has been heard.
    let mut ring: Vec<Vec<[f32; 2]>> = vec![Vec::with_capacity(4096); AHEAD + 2];
    let (mut at, mut gone, mut silent) = (0, false, Instant::now());
    loop {
        if out.as_ref().is_some_and(|o| o.broken.load(Relaxed)) || out.is_none() && tried.elapsed().as_secs() > 2 {
            // Other headphones, perhaps.
            if let Some(o) = out.take() {
                unsafe { o.engine.StopEngine() };
            }
            out = Speakers::open();
            tried = Instant::now();
        }
        loop {
            match told.try_recv() {
                Ok(w) => wish = w,
                Err(mpsc::TryRecvError::Empty) => break,
                Err(_) => {
                    gone = true;
                    break;
                }
            }
        }
        if gone {
            break;
        }
        let long = if wish.near || !wish.sounds() { 1024 } else { 4096 };
        if let Some(o) = &out
            && o.waiting() < AHEAD
        {
            let b = &mut ring[at];
            at = (at + 1) % (AHEAD + 2);
            b.clear();
            let mut one: Block = [[0.0; 2]; N];
            while b.len() < long {
                mixer.run(&wish, &mut one);
                b.extend_from_slice(&one);
            }
            o.play(&ring[(at + AHEAD + 1) % (AHEAD + 2)]);
            for (h, now) in shared.heard.iter().zip(mixer.heard) {
                h.store(now.to_bits(), Relaxed);
            }
            if let Some([near, side]) = mixer.struck.take() {
                shared.near.store(near.to_bits(), Relaxed);
                shared.side.store(side.to_bits(), Relaxed);
                shared.struck.fetch_add(1, Relaxed);
            }
            if wish.sounds() || !mixer.quiet() {
                silent = Instant::now();
            } else if silent.elapsed().as_millis() > 700 {
                break;
            }
            continue;
        }
        match told.recv_timeout(Duration::from_secs_f32(long as f32 / RATE * 0.7)) {
            Ok(w) => wish = w,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => gone = true,
        }
        if out.is_none() && !wish.sounds() {
            break;
        }
    }
    if let Some(o) = &out {
        // Gone in a moment, but without a click.
        for i in (0..12).rev() {
            let _ = unsafe { o.voice.SetVolume((i as f32 / 12.0).powi(2), 0) };
            thread::sleep(Duration::from_millis(7));
        }
        unsafe {
            let _ = o.voice.Stop(0, 0);
            o.engine.StopEngine();
        }
    }
    shared.over.store(true, Relaxed);
}
