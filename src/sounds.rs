//! The sounds, from the least to the most important. Made by tools/sounds/make.mjs, 48000 points a second in stereo.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum Sound {
    Move,
    End,
    Select,
    Back,
    Section,
    Untick,
    Tick,
    Choose,
    Cancel,
    Close,
    Options,
    Page,
    Popup,
    Saved,
    Problem,
    Home,
    Open,
    Trophy,
    Start,
}

pub struct Made {
    pub name: &'static str,
    pub gain: f32,
    /// Milliseconds before the same sound may be heard again, and while a key is held down (0: as usual).
    pub gap: u32,
    pub held: u32,
    pub pcm: &'static [u8],
}

pub const SOUNDS: [(Sound, Made); 19] = [
    (Sound::Move, Made { name: "move", gain: 0.2281, gap: 25, held: 60, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/move.pcm")) }),
    (Sound::End, Made { name: "end", gain: 0.3323, gap: 25, held: 400, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/end.pcm")) }),
    (Sound::Select, Made { name: "select", gain: 0.4021, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/select.pcm")) }),
    (Sound::Back, Made { name: "back", gain: 0.6149, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/back.pcm")) }),
    (
        Sound::Section,
        Made { name: "section", gain: 0.2841, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/section.pcm")) },
    ),
    (Sound::Untick, Made { name: "untick", gain: 0.3197, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/untick.pcm")) }),
    (Sound::Tick, Made { name: "tick", gain: 0.3670, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/tick.pcm")) }),
    (Sound::Choose, Made { name: "choose", gain: 0.2803, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/choose.pcm")) }),
    (Sound::Cancel, Made { name: "cancel", gain: 0.4284, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/cancel.pcm")) }),
    (Sound::Close, Made { name: "close", gain: 0.1863, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/close.pcm")) }),
    (
        Sound::Options,
        Made { name: "options", gain: 0.3294, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/options.pcm")) },
    ),
    (Sound::Page, Made { name: "page", gain: 0.2346, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/page.pcm")) }),
    (Sound::Popup, Made { name: "popup", gain: 0.3259, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/popup.pcm")) }),
    (Sound::Saved, Made { name: "saved", gain: 0.4686, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/saved.pcm")) }),
    (
        Sound::Problem,
        Made { name: "problem", gain: 0.5979, gap: 60, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/problem.pcm")) },
    ),
    (Sound::Home, Made { name: "home", gain: 0.4341, gap: 700, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/home.pcm")) }),
    (Sound::Open, Made { name: "open", gain: 0.5371, gap: 900, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/open.pcm")) }),
    (Sound::Trophy, Made { name: "trophy", gain: 0.3208, gap: 900, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/trophy.pcm")) }),
    (Sound::Start, Made { name: "start", gain: 0.3316, gap: 900, held: 0, pcm: include_bytes!(concat!(env!("OUT_DIR"), "/start.pcm")) }),
];
