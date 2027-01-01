# Bowerbird

A home screen for your own things, on Windows: notes, studying, world building, games, programs, websites, music and a box of tools, laid out like
the menu of a games console and usable with keyboard, mouse or controller. Written in Rust and drawn with Direct3D and Direct2D.

It is named after the bird that builds a display out of the things it finds.

![The menu](docs/home.png)

![A short film of moving about](docs/film.webp)

| | |
|---|---|
| ![The sky of notes](docs/sky.png) | ![Flying over a map](docs/flight.png) |
| ![A world](docs/world.png) | ![Who knows what](docs/knows.png) |

## Getting it

There is no ready-made download yet: [build it](#building-it) with one command. The result is a single file, `bowerbird.exe`. To install it with a
Start menu shortcut, run it with `--install`. Without installing, it keeps everything in a `data` folder beside itself, so it also runs from a USB
drive. It needs Windows 10 or 11 with the WebView2 runtime, which Windows 11 has.

**This is a project that is still growing.** Expect rough edges.

## What it does

- **Notes:** reads a folder of Markdown notes, such as an Obsidian vault: to-dos, exams, projects, links, pictures, a calendar, a timeline and
  a map of all your notes in ten looks. Every change it makes can be undone.
- **Studying:** revision plans up to an exam, study cards, picture cards, a focus timer.
- **World building:** places, characters and factions, a map you draw yourself, family trees.
- **Games and programs:** installed Steam games with their trophies and play time, your programs and latest files.
- **Web and music:** a built-in browser that blocks ads, and players for music and video.
- **Making:** screen snips, a sketch pad, voice notes, a portfolio builder.
- **Floating windows:** up to ten pages, films, notes or live views of other programs, kept beside your work.
- **Sounds and looks:** every sound and colour can be changed, and shared as one file.
- **Design and 3D:** a print check, a kerning game, a model viewer, and turntables, materials and render times from Blender.
- **Extras:** send a file or link to your phone, put two windows side by side, translate a piece of the screen, say what to open.

## Building it

You need Windows 10 or 11, [Rust](https://rustup.rs) with the MSVC toolchain, and Microsoft's Build Tools with a Windows SDK (the build uses its
`fxc.exe` and `rc.exe`).

```powershell
cargo build --release
```

The program is `target\release\bowerbird.exe`. It keeps its settings in a `data` folder beside itself. On its first start it uses the Obsidian
vault you opened last, or asks where your notes are, and shows you around.

## Privacy

[PRIVACY.md](PRIVACY.md) lists everything the app stores and every place it connects to.

Some websites' terms don't allow blocking their ads. Whether to use it there is your choice.

## For whoever works on it

`DEV.md` explains how the code is laid out. `cargo test` runs the unit tests, and `bash tests/public/run.sh` plays the screen tests without a
window on the made-up notes in `tests/example`. `bash docs/make.sh` makes the pictures and the film above again.

## Licence

[MIT](LICENSE). The icons and filter lists made by others are listed in [THIRD-PARTY.md](THIRD-PARTY.md).
