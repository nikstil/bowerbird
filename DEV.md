# Bowerbird: notes for whoever works on the code

A main menu like a games console's for notes, games, programs, websites, pictures and a few tools. Rust, Direct3D/Direct2D, no window toolkit. Windows only.

## Files (src/)
- main.rs: arguments. window.rs: the real window, its loop and its start, dropping files, the key from anywhere, starting only once.
- base.rs: dates and text. vault.rs: notes (read, search, change). change.rs: everything that changes a note, with undo. store.rs: settings.
- gfx.rs: drawing. bg.hlsl: the big background and glass. paint.rs: paintings. pics.rs: pictures, loaded on other threads. enlarge.rs: small pictures made larger. icons.rs and sounds.rs are made by scripts, don't edit them by hand.
- audio.rs: sounds. song.rs: a note's song and own sound files. ui.rs: focus, clicks, springs. field.rs: a text field. pad.rs: controllers (Raw Input and XInput).
- app.rs: state, events, one frame, and `trait View` for every page, sheet and pop-up. home.rs: sections, tiles, cards. cross.rs: Home itself, a row of categories with a list that goes round (what used to be Home is the section Today).
- Pages: note.rs, md.rs (Markdown), editor.rs, spell.rs, pages.rs (to-dos, trophies, all notes, and what all pages share), map.rs, search.rs, centre.rs (Control Centre, Recent), show.rs (showcase, opening), settings.rs, viewer.rs (pictures), world.rs and ideas.rs (world building, trophies), boxes.rs (pop-ups), toast.rs (messages).
- float.rs: floating windows, their header, the music pill, and taking things out of the app and back.
- things.rs: games, programs, websites and files as tiles. open.rs: opening them. web.rs and page.js: web pages inside the app (WebView2). win.rs: small talks with Windows.
- media.rs: the section Media (albums and the gallery). video.rs: films (Media Foundation), also inside notes. playing.rs: what plays, in the app or in another program (Windows' media controls). player.rs: the player itself: your own songs, the page Player and the small one in the corner. YouTube, Spotify and the like are web pages (web.rs) that page.js tells what to do; on the page Player and in the corner only their film is shown.
- tools.rs: the section Tools. focus.rs: the study timer. calendar.rs, colours.rs, fonts.rs: one tool each.
- shot.rs: test steps. wild.rs: random input, for tests. sampler.rs: a profiler, only in test builds.
- shot/every.rs: a test that presses every button of a page and names the ones that do nothing (`tests/every.sh`).
- typing/: the keyboard on the screen, for a controller. mod.rs: when it comes up, what the buttons do, how it looks. layout.rs: the keys, from the keyboards installed in Windows. guess.rs: suggests words from the notes and common.txt. A view with something to type in answers `writes()`, that's all it needs. What's on top moves up while the keyboard is there (`App.typing.lift`), so its places on the screen aren't what it drew.

New in 2.0 (every file and folder begins with a line that says what it's for):
- studio/: the Sound studio. `recipe` and `knobs` say what a sound is made of (95 dials, 8 layers), `synth`, `effects` and `material` make it, `listen` measures it, `words` understands "shorter, wooden", `check` finds sounds that are too alike, `bench` holds what's being worked on with undo, `page` and `draw` show it. Sounds are made on a thread and kept; the app plays the finished ones.
- scapes/: Soundscapes, made while they play (`dsp`, `live`): nothing is recorded. sky.rs: their weather behind the menu. looks/: the Look studio (`Style` in store.rs is what a look is). scenes/: a look, a sound and programs together.
- practise/: cards that come back. `deck` reads them from notes, `memory` says when each comes back (the open method FSRS), `round` asks. session.rs: the study session around it.
- boards/: boards as JSON Canvas files in `Files/Boards`, so Obsidian opens them too. plan/: the day plan. times/: the timeline. stars/: the sky of notes (see below).
- ask/: what a line means in the search and the quick bar: sums, sizes, dates, timers. alarms.rs: what rings.
- panes.rs, small.rs: small windows (quick bar, mini.rs, pictures on top, messages) with a chain and a picture of their own. eyes.rs: ways to look at a picture. pick.rs: a colour from the screen. wheel.rs: the colour wheel.
- pc.rs, windows.rs, mixer.rs: power, windows and volume of the computer. In tests `Os.real` is false: it only writes down what it would have done. used.rs: time played and used. copied.rs: the clipboard, only in memory. backup.rs: zip files of the notes.
- daily/: habits, sticky notes, days until, to-dos that come back, the year, what changed. ambient.rs: the large clock. tour.rs: What's new. speed.rs: How it runs. checkup.rs: goes through the notes for broken links, missing pictures, double names and the like, a few per frame, and puts them right. cups/: what you've earned in your games, read from Steam's packed files on this computer (mod.rs reads them, cards.rs has the cards under a game's tile, page.rs all trophies of a game, all.rs all games). parts.rs: sliders, rows and cards that pages share.
- squeeze.rs, kept.rs: backgrounds packed for the chip (BC7) and kept in `data/pictures`. shelf.rs: the text of all notes in one file. More about both below.

New in 2.6: the search and the quick bar are an island a little above the middle of the screen (search.rs `draw`, `Sort::Box`), which moves up above the on-screen keyboard. Ctrl + Enter asks Google's AI from both. Each of the three fonts has a style (`gfx::Cut`, `Style.cuts`), and `expect fonts` says it. A result whose name starts with what was typed stays above the answer offer.

New in 2.7: dragging Home's categories stops at the first and the last one (cross.rs `row_under`). Gemini is a tool of its own (tools.rs `open_gemini`, Ctrl + G there and back): Google's real page in a tab that is given up last when room runs out. Signing in goes through the accounts, because Google refuses it inside an app (web.rs `Says::Google`).

New in 2.8: floating windows (float.rs), up to ten. Each is one more small window (`Which::Float`) with a header to carry it, edges to pull, a pin (above every program, or only above the app, its owner) and a way back in. A web page moves over as it is with `SetParentWindow` (web.rs `take_out`, `lend`, `tend_floats`); those windows have no `WS_EX_NOREDIRECTIONBITMAP`, or the page wouldn't show. A film shows alone, as on the mini player. A page of the app moves its `Layer` into the window and back. Music is a pill that opens under the mouse. Ctrl + P floats and docks, Ctrl + Shift + P closes all.

New in 2.3: the app is called Bowerbird (it was Console Menu). The folder is still `console-app`. Own sound files are looked for in `Files/Bowerbird/Sounds`; `.obsidian/plugins/console-menu` is the Obsidian plugin's and keeps its name.

New in 2.4 and 2.5: the icon is a bowerbird looking back over its wing with a chip in its beak, since 2.5 in white on a blue plate with the clipped corner of the chip. `assets/icon-source/make.html` draws it in three strengths (16 to 24 px is the head, chest and chip up close; 32 to 48 has wider cuts; 64 and up is the full one); run `node take.mjs <chrome> <file url of make.html> <empty profile folder>` there, then copy `app.ico` up into `assets`.

New in 2.2:
- carry.rs: taking the mini window or a message card somewhere with the mouse. It never leaves its screen, edges pull it in.
- leave.rs: closing the app, the question before it (`ask_sure`), and shutting down.
- explain.rs: what a setting does when it's on or off, for those that don't say it themselves (a test checks that every choice has words).
- 3.4: duel.rs, study.rs (explain it back, answer sprint, mix-ups), today.rs, reader.rs (a second process turns PDF pages into pictures, `--pdf-pages`), mockup.rs and design.rs (mockups, stress test, critique, presenter), causes.rs (cause chains and canon, two tabs of the world workshop), queue.rs (render queue; `cargo test renders_for_real -- --ignored` with `BB_BLEND` renders for real), coach.rs, couch.rs (the controller thread drives the pointer while another program is in front, never in a game), whereami.rs (a thread looks every ten seconds for games; the test step `closed <game>` stands in for one closing), bower.rs (painted with tiny_skia). Anything that paints for more than a frame (map studio, the bower) runs on a side thread; `a.testing` paints in place, and the test step `painted <tool>` takes the real path. `opening <tool>` times a page from press to first picture.
- keys.rs: every key and button, for the keyboard, a PlayStation or an Xbox controller. The one in your hand is shown first.
- ask/answer.rs and answer.js: Google's AI answers in a small card. The page is opened behind the app and only its answer is read. If Google changes its page, the card gives up and offers the search.
- accounts/: brings the websites you're signed in to over from Firefox, only when you press the button. Never read a real profile in a test (tests/make-firefox.mjs makes one), never print or save a cookie's value.
- Fonts: three voices (titles, descriptions, buttons), chosen in the Look studio or in the font list.
- **The sky of notes** has ten looks. `stars/lay/` works out where everything goes (round, built, flat, land: one function per look, each from the same `Plan`, on a thread), and gives back `Laid`: a spot and a name for each note, a name for each section, and `Shard`s. shards.rs + shards.hlsl draw all shards of a look in one call (rows: two triangles each, distance fields for the edges); they stay on the chip until the notes change, so moving costs nothing per note. `stars/page.rs` is the page (moving, finding, links), `extras.rs` its tools (lights, time, tour, way, places, picking, poster), `show.rs` the drawing. A new look: a layout function, an entry in `THEMES`, a material in the shader, and `sky1` walks through all of them. Every look has to stay readable with 6,000 notes (`V=<folder> bash target/tests/big.sh`), so section names grow with the map and small ones give way.

New in 3.0:
- shield.rs keeps ads out of every page: EasyList and EasyPrivacy (easylist.to, weekly, plus own.txt, kept compiled in ready.bin) with the adblock crate; youtube.js skips YouTube's ads. Spotify is left alone on purpose: it suspends accounts for blocking. Never add it.
- browser.rs is the Browser tool (address bar in web.rs, start page written to data/browser/start.html).
- Studying: revise.rs (plan() is pure), recall.rs (picture cards in data/picture-cards).
- Making: snip.rs, sketch.rs (pen pressure from WM_POINTER in window.rs), voice.rs (waveIn; a test never opens the microphone), portfolio.rs (writes its own PDF).
- World: cartography.rs (drawing kept in Files/World/Drawn map.json; its natural look, with climates from latitude, winds and mountains, is painted by terrain.rs, which can also wall a region in with ice and storms), kin.rs (reads parents, partner, siblings, faction, leader, allies, enemies).
- Files: work.rs (the work shelf; shelf.rs is something else: all notes' text), inside.rs (Windows OCR; PDFs are read by a second process, `--read-inside`, because Windows' PDF reader crashed the app on the way out), copies.rs.
- Windows: layouts.rs, live.rs (DWM thumbnails of other programs, the desk, the Run key for starting with Windows; a test never writes the registry).
- guide.rs is the first-time tour (`tour_due` is set when there are no settings yet); writing mode is in editor.rs.

New in 3.3:
- picker.rs (colour square). Fonts: size and letter spacing are part of `Cut`.
- Design and 3D: printcheck.rs, kerning.rs, model.rs (software rasterizer: obj, stl, glb, gltf; blend and fbx go through Blender), blender.rs with blender/*.py (runs Blender quietly; never in a test).
- worldly.rs (World workshop: seven tabs, all written into notes as plain lines and properties).
- Browser pages: ids `browser`, `browser:2`… (browser.rs, chips in web.rs). Web clips: `save_clip` into Inbox.md.
- qr.rs (own encoder, checked against OpenCV with QR_OUT set), phone.rs (serves one file on the home network while its code is up).
- pc.rs `place_window` for Side by side; snip.rs Translate (inside.rs reads, translate.google.com shows).
- command.rs: voice commands with System.Speech in a PowerShell child, a fixed list of phrases. `cargo test hears_a_spoken_command -- --ignored` checks it without a microphone.
- share.rs: privacy, problem report (`nameless`), crash log (panic hook), updates from the releases page (off unless switched on), stick copy, `--install`/`--uninstall`, .bowerpack files. PRIVACY.md must say the same as `open_privacy`.
- backup.rs can copy backups and work files to a second place.

## Rules
- Everything is drawn anew each frame from models that are only rebuilt when something changes. A frame is only drawn when something moves. `App::frame` returns in how many seconds the next one is needed.
- `u` = min(w/1600, h/900), at least 0.62 times the screen's scale: all sizes are written for a 1600 x 900 window. `m(least, size)` keeps text readable in small windows.
- Drawing a button also registers a Spot (place, row, what it does). Keys move between spots, clicks look them up. Every id must be unique, also across pages lying on top of each other. Two spots with one id make Enter do nothing; the tests look for that.
- Before a note changes: read it again, keep the old version in `data/history`. Every change gets an undo.
- Nothing typed gets lost: `Editor::finish` puts text that can't be saved into the history, `App.unsaved` keeps pop-ups open, `Run.unsaved` tries the settings again.
- When the notes folder disappears (`Vault.gone`) nothing is forgotten, nothing is written, and no new folder is made in its place.
- Renaming a note also changes its heading, links to it, and everything the settings know it by (pins, covers, study time).
- The app itself goes online only for the ad lists (shield.rs) and, if switched on or asked, for new versions (share.rs). Everything else is web pages opened in it. Anything new goes into PRIVACY.md and the privacy page first.
- Everything it remembers is in `data/` beside the program, never in %APPDATA%.
- No crates with C code: cl.exe would start Microsoft's usage-data helper. Linking is done by rust-lld (set in .cargo/config.toml in the user folder).
- Programs from the Start menu have names like `shell:AppsFolder\...`. Those aren't files: never make them absolute or ask whether they exist. Entries whose program is gone are left out (`win::left_behind`). A tile whose icon can't be read shows its name instead.
- Something only counts as opened once Windows has really opened it (`Peeks.tried` in things.rs puts the old date back).
- New settings: add them to the struct and to `Default` in store.rs. One entry that can't be read never costs the others (`Store::read`). New cards for the overview (the first tile of Today, called Welcome in the code): add them to `new_cards` and raise `KNOWN`.

## How it stays fast
- **Start** (window.rs `run`): the window, the opening sound and a light come first, while the graphics chip's driver wakes up on another thread (that alone takes about 0.18 s on NVIDIA). Notes are read on a thread. Games, programs and Media are looked up once the menu shows.
- **Kept ready**: a background is painted or read once, squeezed to BC7 on a thread (squeeze.rs) and kept in `data/pictures/*.pic` (kept.rs). It comes back in 1.5 to 3 ms instead of 60 to 220. Raise `VERSION` in kept.rs when a painting changes, or old ones stay.
- **The shelf**: from 300 notes on, their text is also kept in `data/notes.shelf` (shelf.rs). Windows looks into every file the first time a program opens it, so 3,000 notes took 1.3 s after a cold start, and take 20 ms from the shelf. A note is only taken from it when its size and date still fit.
- **Add-ons kept out**: `win::keep_out` stops old-style add-ons of other programs from loading themselves into this one (one laptop's sound software cost 40 ms at every start). Only for this process, and not when an old-style input method is installed. `LET_IN=1` lets them in, to compare.
- **At rest** the interface is one finished picture (the "sheet"), and the chip only moves the background behind it (`App::drift`). The light round the selected tile and the glint are drawn over the finished sheet (`Shine`, `home.rs draw_shine`), so they don't cost a new one. After a minute and a half without anybody (`App::rests`) the background comes to a gentle stop, and nothing is drawn at all.
- **Icons** that stay on the screen are kept as finished shapes (`Gfx::strokes`), at most one new one per picture. Glows use a row of colours that's stored once (`gfx::Row`), only their strength changes.
- **What ruins that:** anything that asks for a frame all the time. `ease` never comes to rest on a value that keeps changing. The tests complain when a page never rests; `App.why` and `App.moves("part")` say what moved.
- **Movement** uses springs that keep their speed when the goal changes (ui.rs `Way`, `Glider`, `Scroll`), and time follows the screen's even rhythm (window.rs `moment`).
- **Long work** belongs on a thread with a door (an mpsc receiver) that's read once per frame, like media.rs, colours.rs and fonts.rs do. `App.busy_with` is only for short things in pieces.
- **Left alone** the app lets go of its pictures (`Run::let_go`), and comes back within a few hundredths of a second.

## Views
- `App::with(i, f)` takes a view out of its place while `f` runs. So `a.with_view::<V,_>` finds nothing from inside V itself. When a note changed meanwhile, `with` calls the view's own `changed`.
- A page: `page_head`, then `Body` for scrolling, then `draw_hints`. The simplest examples are `TodoPage` in pages.rs and `FontList` in fonts.rs.
- `App::comes_back("name", |a| …)`: when the page of that name is closed, this opens what was there before (What's new and the Look studio use it). `App.menu_at` is where the last options menu stood, so one that's opened from it stands in the same place.
- A `Form` closes itself before its `save` runs. `.all_chosen()` selects the text in it, so typing replaces it: use it for every rename.
- `thumb` is the little picture of the selected row; it grows into the page that opens. `Starting` makes room when a game or program starts.
- `Type.family(g.family("Name"))` draws with any installed font, `Gfx::has_family` says if it's there.
- The background comes from the page on top (`scene` and `look`). What grew out of a tile, such as a website's picture, only overrules it while the web page itself is on top (`App::set_stage`).
- Cards with a picture: the brighter the picture, the darker the veil behind the words (`draw_card` in home.rs).

## Memory and the graphics chip
- On mains it draws with the strongest chip that has a screen, on battery with the one its own screen hangs on.
- Pictures on an NVIDIA chip are in the chip's own memory. Intel's are in normal memory, and its driver uses more than twice their size. That's why pics.rs keeps few, `Gfx::rest` gives spare memory back when nothing moves, and `Run::let_go` keeps only what's on the screen when the app is left alone.
- The driver works without threads of its own (`D3D11_CREATE_DEVICE_PREVENT_INTERNAL_THREADING_OPTIMIZATIONS`) and drawing takes no lock (`SetMultithreadProtected` is off): together about a third less work for the same picture. Other threads may make textures (`upload`), but only the main thread may use `Gfx::im`. The driver then no longer stops a program that draws without waiting for the screen, so off the screen (wild.rs, tests) call `catch_up` now and then, or pictures pile up for seconds. Before 3.7 a picture was ready later that way (12 instead of 3 ms), now it isn't any more, so compare the step `gpu` with the last version before every new one (`BB_THREADS=1` in a measuring build switches the old way on).
- Two numbers are easy to mix up: what the app really has in memory (Task Manager shows this one, `Working Set - Private`) and what it asked Windows for (`PrivateMemorySize64`, about four times as much because of the driver). The step `mem` prints both. Compare only like with like.
- The first time a new program file shows a web page, NVIDIA's driver prepares something inside the app and keeps about 170 MB for it. It does so once per program file (and makes a new file in `%LOCALAPPDATA%\NVIDIA\DXCache` for it), so it only shows in the first run after an update or of a freshly copied exe. It isn't a leak: `let_go` gives it back (232 to 11 MB) and it doesn't come back. So measure memory in the second run. `blocks` (debug builds) lists the largest pieces of memory.
- When the chip is lost, the program starts itself again without the opening. After a crash too, if it had run for at least 20 seconds (`win::guard`); what happened is in `data/problem.txt`.

## Tests

`tests/public` (with the made-up notes in `tests/example` and `tests/example-more`) is in the repository: `bash tests/public/run.sh`. The other screen tests described here need this computer and stay out of it. `bash docs/make.sh` makes the front page's pictures.
Never on the real vault, never with a visible window, never with sound, never on your own music player. Look first whether a game is running: then run less at the same time, and with `nice -n 19`. Games and programs that a test "opens" are only written down (`Os.log`). A build inside `target` refuses to open a normal window (`--really` overrides that).
- `cargo test`
- `VAULT=<folder with thousands of notes> tests/all.sh skbig`: the sky with very many notes.
- `tests/all.sh a b c`: runs those step files without a window, nine at a time (four minutes for all), each on a fresh copy of the vault with an example world in it and the settings in `tests/data/<name>`, if there are any. Without names: all of them. `EXE=release` tests the final build, `SIZE=`, `SET='{"effects":"off"}'` and `VAULT=folder` change how they start. Results and pictures go to `target/tests`.
- `tests/media.sh` makes the pictures and clips for Media once (all.sh calls it). They're painted; no real ones are used.
- `tests/win.sh a [size]`: the same steps in the real window, off the screen and silent. `WHERE=main` puts it on the main screen, but invisible. Needed for web pages, songs, films, dropping files and controllers. `tests/wins.sh` runs all of those, three at a time.
- `tests/same.sh "../older versions/1.2/Console Menu.exe"` walks through 60 screens with that version and with this one, and puts the pictures side by side in `target/tests/shots/same-1.jpg` and so on. **Look at them before every new version.** The other tests check texts and behaviour, so they once missed that all program tiles had lost their icons.
- `KEEP=1` with win.sh starts a second time with what it remembered the first time, `DATA=<folder>` starts with that folder's `settings.json` (`up1`: settings of an older version have to survive the update).
- `tests/restart.sh`: closes and starts the app twice while the study timer runs. A step file that begins with `time …` also starts the app at that time.
- `tests/again.sh a`: the same steps twice on the same notes, to see what a second start still has to do (pictures and notes that are kept ready).
- `node tests/differ.mjs shots/same-old- shots/same-new-` says which of same.sh's pictures differ the most, so those are looked at first.
- `tests/versus.sh "../older versions/2.0/Console Menu.exe" 4` starts that version and this one in turns and compares the first picture, the memory and the work at rest. Numbers from different days can't be compared: the driver alone takes 185 to 215 ms, depending on what else is running.
- `kg1` measures what the keyboard on the screen costs (alone, `SIZE=2560x1440 EXE=release`), `kg2` takes a picture of the page of a real game.
- every.sh selects a button before it presses it. Where selecting already does the job, such as a day in the calendar, it says DEAD although all is well.
- `tests/wild.sh [how many] [first seed] [runs]`: random keys, words, clicks, sizes, drops and changes from outside, like a cat on the keyboard. Run it after bigger changes: it found every crash so far.
- `node tests/sheet.mjs out.jpg <columns> <width> files…` puts test pictures on one sheet to look at, `node tests/crop.mjs in.png out.png x y w h 3` enlarges a part of one.
- The steps are explained by shot.rs, for example `key`, `text`, `click <a text on the screen>`, `pad`, `drop`, `write`, `time`, `pass <minutes>`, `music title|artist|program|seconds|picture`, `settle` (until nothing moves), `shot`, `expect`. `expect not` is the opposite. `expect scene <what>` checks the background, `expect icons there` that every program tile has its icon. `print spots`, `print texts` and `print log` show what's there.
- For the keyboard on the screen: `keys some words` presses its keys, `expect keys <part of its state>` and `print keys` read it. Empty means it isn't there. A `key` step puts the controller down, a `pad` step takes it up again.
- `tests/steam.mjs` makes up a Steam folder with games, trophies and times (nothing real in it). The step `swap a > b` renames a file in there, `games` reads it again, `front on|off` is coming back to the app and leaving it.
- A test without a line `home` begins on Today, because most of them are about rows of tiles. `tab <name>` goes to a section, `hold x y x2 y2` takes a tile along, `drag` pulls right away, `expect cat <name>` and `print cross` are about Home, `expect playing <words>` and `print playing` about the player.
- o1 to o8 test Home, the sound page and moving tiles. In the real window: x11 (Home), x9 (your own songs; tests/songs.mjs makes three silent ones), x8 and x10 (YouTube and Spotify's page, they need the internet), x7 (a YouTube page).
- `click`, `menu` and `move` on something outside the window fail, because a person couldn't do it either: scroll there first (`wheel 3`).
- Pages that come up by themselves are quiet in tests. `news` lets What's new open, as after an update.
- `rest` and `calm` check that nothing is drawn when nobody is there, `sz` takes pictures of the newer pages in a small window, `sp1` and `sp2` look at How it runs, `wx` at weather behind a tile that grows, `fd1` at Find in the sky.
- At the end a test in the window says how many pictures came late, and what each of them was waiting for.
- A line `slow:` names every gap of more than 40 ms between two pictures. `shot` causes one itself, because saving takes about 250 ms at 2560x1440.
- `node tests/browser.mjs <empty folder> <firefox.exe> <test program> [address title]` pauses a film in a separate Firefox without a window and almost without sound. It never touches anything else that plays: it only looks for that one title.
- In the real window the first key only skips the opening animation: begin with `until found`, `key Esc`.
- Measuring, always with the final build (`EXE=release`), never while something else is running: `tests/win.sh idle 2560x1440` (processor at rest), `wake` (memory when left alone and after coming back), `webmem` (with a web page; it takes 100 seconds, so with `SECS=130`, because messages on the screen put off the moment the app lets go), and with all.sh `glide` (how even the movement is) and `gpu` (what one picture costs the chip).
- Debug builds only: `bowerbird colours-of <picture> <out.png>` shows what the colour tool finds, `bowerbird try-playing` prints what Windows says is playing, `bowerbird try-bar` tries the progress on the taskbar button with a window of its own.

- **Where the time goes:** `cargo build --profile measure --features measure` makes a final build with a profiler in it (sampler.rs, only in such builds). `SAMPLE_START=1` watches the start from the first moment, `window`, `chip` or `draw` only that part. In a window test the step `sample` shows what the last seconds were spent on.

## Formatting
`cargo fmt` with rustfmt.toml (140 wide). rustfmt leaves a whole statement alone when a text in it is longer than a line, so break long texts with `\`.

## Build
`cargo build --release` (about two minutes), then copy target/release/bowerbird.exe to `../app/Bowerbird.exe` (close the app first, leave `../app/data` alone). The version is in Cargo.toml and in assets/app.rc, the icon in assets. Earlier versions are in `../older versions` (before 2.3 the program was called `Console Menu.exe`). The icon sketches for Bowerbird are in assets/icon-source/sketches.

- **3.5 (the top 50):** `gaming/` (combo notes in `Projects/Combos.md`, XInput trainer, read-only Vortex mod lists), `shop3d/` (Blender side jobs: size, slow, samples, camera; HDRI balls with FFmpeg), `paintshop/`, `laptop/` (rules, fit, convert, rename, keep on top), `lore/` (pages read from World notes; no names hard-coded), `columns.rs` (project board: `[ ]`, `[/]`, `[x]`; internships table), `tidy.rs` (clean paste on Ctrl+Shift+V; a pasted address gets its page's title through curl.exe), `video/extra.rs`. `vault::open_mark` says whether a to-do is still open (`/` is started). A test checks every tool's icon exists.
- **3.6 (the top 100):** `more/` holds seven families of small tools (`sums`, `sheets`, `lab`, `reports`, `disk`, `games`, `joys`); `more::features()` puts every one in the search by name, and `settings::every_setting` does the same for switches. `more/text.rs` are the text jobs in the editor's menu, `video/extra.rs` exports with FFmpeg. File moves keep an undo list; nothing is overwritten. Keys 1 to 9 on Home open tiles.
- **3.6.1 (speed and bugs):** slow work goes through `App::in_background(work)`, whose result runs back on the screen thread (a test runs it in place). Never check every note for every word (`world::missing_names` keeps a set of names and reads notes on all cores). `more::disk::guarded` refuses to move or remove files in folders that hold notes, programs or Windows. Over 1,500 links the sky draws straight threads.
- **3.7 (full scan, less use):** a picture on the screen costs about 0.3 ms even when nothing is drawn, so what counts is how many are made. A new background is only drawn again once its edges have moved half a point (`App::comes_in`), the light around a tile in every second picture of a fast screen (`drift_step`), nothing at all 30 s after the last touch or behind another program (`REST`, `rests`). Words on pictures keep their soft shadow as one picture (`Gfx::soft`), rings their shape (`Gfx::arc`). `Gfx::threads` draws thousands of thin curves, dots, stars, glows and rings in one call (threads.hlsl; 6,000 stars went from 45 to 160 pictures a second); not inside a layer, so the sky closes its soft edges for it. Text that grows or turns a little in every picture is made from scratch each time by Direct2D: use steps of half a point and half a degree. Small files of the tools go through `base::keep_in` and `kept_in`. Big pictures are read with `design::read_for`.
- **3.8 (sky, flight, order):** `lore/fly.rs` is a walk or flight in first person over the map: `terrain::raise` makes heights, water, cloud and wood from the drawing (16 bits each), ground.rs + ground.hlsl march rays through them and lower their sharpness while you move if the chip can't keep up (`sharp`). The pointer is caught only while the window is in front (`View::grabs`, `turned`). Held keys come from `Os::down`, sticks from `pad::grip` for pages that say `flies()`. **The order of things** is written down in three tables: `groups::GROUPS` (tools; a tool may be in several, `sky:World` opens the sky on that part), `settings::ORDER` (which row is on which page) and `App::tabs`. Tests fail when a tool or a setting is in none. `tool_uses` and `visits` count what's opened, for Most used. arrange.rs is a list to put in order with keys, controller or mouse. Steps: `push x y x y r2` holds the sticks, `down 87` holds a key, `turn dx dy` looks around, `on <id>` picks a tile of the list that's showing, `settings <page>`.
- **3.9 (everything read again):** ways to keep a page quick, each with its rule in the code:
  - `base::Worked` keeps something worked out from the notes until its key changes (`v.rev` goes up with every change of a note). `base::QuickMap` is a map several times as fast as the usual one.
  - `Body::near` says whether a row is worth drawing. Call `body.at` for every row, `ui.put` and the drawing only for near ones, and always put down the first one.
  - still.rs: `resting(key, rect, draw)` keeps a part of a page as one picture once it's been the same twice. The key must name everything it depends on. signs.rs and letters.rs stamp icons, small rings, dots and turned letters from sheets on the chip.
  - later.rs writes files on a thread of its own, the newest version of each path last (`write`, `keep`); `settle` waits for it. `App::in_background` does other long work and hands the result back.
  - `Gfx::paint_shown` shows something painted without reading it back from the chip; `pixels_of` reads it when it's kept. `base::by_rows` fills a picture on several cores.
  - Fonts are listed with a factory of their own: the shared one holds up all other text while it reads.
  - Measuring: a build with `--features measure` has a profiler (`BB_SAMPLE=1`), the step `prims` (what each kind of shape costs) and `painted <tool>` (how long a page takes to appear the way it does in the real window).
- **A mouse that only moves** makes no new picture as long as it stays over the same thing (`App::only_passes`). Drawing code that follows the mouse asks `ui.mouse()`, which notes that this page needs every move; `ui.mouse_once()` is for what doesn't. A page whose `mouse` does something with a move says so with `mouse_passes` = false.
- **Trying what makes it faster:** `cargo build --profile quick --features measure` takes half a minute. The step `use Right Down` presses keys and says what that costs, `BB_SAMPLE=1` shows where the time goes meanwhile, `BB_OFF=text` (or icon, shadow, block, blend, glass, pic, layer, all …) leaves one kind of drawing out. Compare second starts (`KEEP=1`), because the first one still paints artwork. `tests/usage.sh` prints a table of what the app uses in different moments (`EXES="before quick"` compares two builds), `sweep 3` moves the mouse, and after `use` it says how long a press took to reach the screen.
