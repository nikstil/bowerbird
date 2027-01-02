<p align="center">
  <img src="docs/banner.webp" alt="Bowerbird: a home screen for your own things, on Windows">
</p>
<p align="center">
  Notes, studying, invented worlds, games, programs, websites and music, laid out like the menu of a games console.
</p>
<p align="center">
  <a href="https://github.com/nikstil/bowerbird/releases/latest"><b>Download</b></a> ·
  <a href="docs/TOOLS.md">All 114 tools</a> ·
  <a href="docs/KEYS.md">Keys and buttons</a> ·
  <a href="CHANGELOG.md">What's new</a> ·
  <a href="PRIVACY.md">Privacy</a>
</p>
<p align="center">
  <a href="https://github.com/nikstil/bowerbird/releases/latest"><img src="https://img.shields.io/github/v/release/nikstil/bowerbird?label=release&color=3b6fd4" alt="Newest release"></a>
  <a href="https://github.com/nikstil/bowerbird/actions/workflows/tests.yml"><img src="https://github.com/nikstil/bowerbird/actions/workflows/tests.yml/badge.svg?branch=main" alt="Tests"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-3b6fd4" alt="MIT licence"></a>
</p>

![Moving through the menu](docs/film.webp)

It is named after the bird that builds a display out of the things it finds. It works with a keyboard, a mouse or a controller, and it's written in Rust
and drawn with Direct3D and Direct2D, without a browser engine behind the menu. That's why it starts in about a quarter of a second and uses next to nothing
while nothing moves.

## Getting it

You need Windows 11, 64-bit. Windows 10 should do as well, but nobody has tried it yet. Take one of these from the [newest release](https://github.com/nikstil/bowerbird/releases/latest):

| File | For whom |
|---|---|
| **Bowerbird-Setup.exe** | Installs it for you alone, with a Start menu entry. Windows' list of apps removes it again. |
| **Bowerbird.exe** | The same program without installing. Put it in a folder of its own, also on a USB drive, and start it. |

**Windows will warn you the first time**, because the program isn't signed: choose *More info*, then *Run anyway*. GitHub builds both files from the code on this
page, and [you can check that](SECURITY.md).

On its first start it finds the Obsidian vault you opened last, or asks where your notes are, and shows you around in 12 cards. You don't need Obsidian, and you
don't need any notes to begin.

## A look around

| | |
|---|---|
| ![The menu](docs/home.webp)<br>**Home.** Everything you have in one row of categories. | ![A world of notes](docs/world.webp)<br>**World.** Places, people, factions and creatures you made up. |
| ![Flying over a map](docs/flight.webp)<br>**Fly over your map**, on foot or in the air. | ![The sound studio](docs/sounds.webp)<br>**Sound studio.** Every sound of the menu is yours to change. |

**The sky of notes** shows all your notes and their links as one picture, in ten looks. These are six of them, with 389 made-up notes:

| | | |
|---|---|---|
| ![Trails of stars](docs/trails.webp) | ![A city at night](docs/city.webp) | ![A painting](docs/stijl.webp) |
| ![Shelves of books](docs/stacks.webp) | ![A crystal](docs/crystal.webp) | ![Islands](docs/islands.webp) |

## What it does

- **Notes:** reads a folder of Markdown, such as an Obsidian vault: to-dos, exams, projects, pictures, a calendar, a day plan, a timeline, boards, and a search over
  everything, also inside PDFs.
- **Studying:** study cards that come back when you're about to forget them, a revision plan up to each exam, picture cards, a focus timer, a PDF reader.
- **World building:** a map you draw yourself, family trees, factions, a timeline, cause chains, and who knows what in which year.
- **Design and 3D:** colours, fonts, mockups, a print check, a look inside Photoshop files, a model viewer, and turntables and render queues for Blender.
- **Games and programs:** your Steam games with trophies and play time, your programs with their latest files, and rules such as "when this game starts, be quiet".
- **Web and music:** a built-in browser that keeps ads out, YouTube and Spotify in the corner, and a player for your own songs and films.
- **The laptop:** up to ten floating windows, window layouts, screen snips, a sketch pad, voice notes, volume of each program, copies of your files with a date.
- **Your own look and sound:** every colour, font, background and sound can be changed, kept, and shared as one file.

[All 114 tools, one by one](docs/TOOLS.md)

## Your notes stay yours

- They stay where they are, as plain Markdown files. Nothing is imported, and any other program can go on using them.
- It only changes a note when you ask it to. **Ctrl + Z** puts it back, and older versions are kept.
- There's no account, and no statistics are collected. [PRIVACY.md](PRIVACY.md) lists everything that's stored and every place it connects to.

## Getting around

| | Keyboard | Controller |
|---|---|---|
| Move and open | Arrow keys, Enter | D-pad or left stick, ✕ |
| One step back | Esc | ○ |
| Another section | Q and E | L1 and R1 |
| Search | / | △ |
| Options | O, or right-click | ≡ |
| Control Centre | C | PS |
| Undo | Ctrl + Z | |
| From any program | A key you choose, for the menu and for a quick search bar | |

Press **?** in the app for the rest, or read [the whole list](docs/KEYS.md).

## Questions

<details><summary><b>Do I need Obsidian?</b></summary>

No. Any folder of Markdown files will do. If you have Obsidian, both can use the same vault at the same time: links, properties, tags and boards are kept the
way Obsidian keeps them.
</details>

<details><summary><b>Does it run on a Mac or on Linux?</b></summary>

No. It's made of Windows' own parts: Direct3D for drawing, WebView2 for web pages, Media Foundation for films.
</details>

<details><summary><b>Which controllers work?</b></summary>

PlayStation and Xbox controllers, by cable or Bluetooth. Others work if they act as an Xbox controller, which most of them do. A keyboard comes up on the screen
when there's something to type.
</details>

<details><summary><b>Is there another language than English?</b></summary>

Not yet.
</details>

<details><summary><b>Where are my settings, and how do I take them along?</b></summary>

In the folder <code>data</code> beside the program. If you installed it, that's in <code>%LOCALAPPDATA%\Programs\Bowerbird</code>. <b>Settings &gt; About &gt; Put it on a USB drive</b>
copies the app with its settings.
</details>

<details><summary><b>How do I remove it?</b></summary>

If you installed it, in Windows' list of apps. Otherwise delete the program and its <code>data</code> folder. Your notes aren't touched either way.
</details>

<details><summary><b>Is it all right to block ads?</b></summary>

Some websites' terms don't allow it. You can switch it off for one site or for all of them. Ads on Spotify are never blocked, because Spotify suspends accounts for that.
</details>

## Building it

You need [Rust](https://rustup.rs) with the MSVC toolchain, and Microsoft's Build Tools with a Windows SDK (the build uses its `fxc.exe` and `rc.exe`).

```powershell
cargo build --release
```

The program is `target\release\bowerbird.exe`. Run it with `--install` to install it.

`cargo test` runs the unit tests. `bash tests/public/run.sh` plays the app without a window on made-up notes and leaves pictures in `target/public`.

## Helping

Problems and ideas go into [the issues](https://github.com/nikstil/bowerbird/issues/new/choose). [CONTRIBUTING.md](CONTRIBUTING.md) says what fits the project and
how to send code, and [DEV.md](DEV.md) explains how the code is laid out.

## Licence

[MIT](LICENSE). Icons and filter lists made by others are listed in [THIRD-PARTY.md](THIRD-PARTY.md).
