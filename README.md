# Bowerbird

A home screen for your own things, on Windows: notes, studying, world building, games, programs, websites, music and a box of tools, laid out like
the menu of a games console and usable with keyboard, mouse or controller. Written in Rust and drawn with Direct3D and Direct2D.

It is named after the bird that builds a display out of the things it finds.

**This is a first upload of a project that is still growing.** Expect rough edges.

## What it does

- **Notes:** reads a folder of Markdown notes, such as an Obsidian vault: to-dos, exams, projects, links, pictures, a calendar, a timeline and
  your notes as a star chart. Every change it makes can be undone.
- **Studying:** revision plans up to an exam, study cards, picture cards, a focus timer.
- **World building:** places, characters and factions, a map you draw yourself, family trees.
- **Games and programs:** installed Steam games with their trophies and play time, your programs and latest files.
- **Web and music:** a built-in browser that blocks ads, and players for music and video.
- **Making:** screen snips, a sketch pad, voice notes, a portfolio builder.
- **Floating windows:** up to ten pages, films, notes or live views of other programs, kept beside your work.
- **Sounds and looks:** every sound and colour can be changed.

## Building it

You need Windows 10 or 11, [Rust](https://rustup.rs) with the MSVC toolchain, and Microsoft's Build Tools with a Windows SDK (the build uses its
`fxc.exe` and `rc.exe`).

```powershell
cargo build --release
```

The program is `target\release\bowerbird.exe`. It keeps its settings in a `data` folder beside itself. On its first start it uses the Obsidian
vault you opened last, or asks where your notes are, and shows you around.

## What goes over the network

- The ad blocker downloads the EasyList and EasyPrivacy filter lists from easylist.to, and refreshes them weekly. It can be switched off in
  Settings > Websites.
- Web pages, players and searches you open in the app talk to their own sites, as in any browser.
- Nothing about you or your notes is sent anywhere by the app.

Some websites' terms don't allow blocking their ads. Whether to use it there is your choice.

## For whoever works on it

`DEV.md` explains how the code is laid out. `cargo test` runs the unit tests. The screen tests are not in this repository yet.

## Licence

[MIT](LICENSE). The icons and filter lists made by others are listed in [THIRD-PARTY.md](THIRD-PARTY.md).
