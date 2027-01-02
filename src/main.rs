#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod accounts;
mod alarms;
mod ambient;
mod app;
mod arrange;
mod ask;
mod audio;
mod backup;
mod base;
mod blender;
mod boards;
mod bower;
mod boxes;
mod browser;
mod calendar;
mod carry;
mod cartography;
mod causes;
mod centre;
mod change;
mod checkup;
mod coach;
mod colours;
mod columns;
mod command;
mod copied;
mod copies;
mod couch;
mod cross;
mod cups;
mod daily;
mod design;
mod duel;
mod editor;
mod enlarge;
mod explain;
mod eyes;
mod field;
mod float;
mod focus;
mod fonts;
mod gaming;
mod gfx;
mod groups;
mod guide;
mod home;
mod homes;
mod icons;
mod ideas;
mod inside;
mod kept;
mod kerning;
mod keys;
mod kin;
mod laptop;
mod later;
mod layouts;
mod leave;
mod live;
mod looks;
mod lore;
mod map;
mod md;
mod media;
mod mini;
mod mixer;
mod mockup;
mod model;
mod more;
mod note;
mod open;
mod pad;
mod pages;
mod paint;
mod paintshop;
mod panes;
mod parts;
mod pc;
mod phone;
mod pick;
mod picker;
mod pics;
mod plan;
mod player;
mod playing;
mod portfolio;
mod practise;
mod printcheck;
mod qr;
mod queue;
mod reader;
mod recall;
mod revise;
mod ring;
#[cfg(any(debug_assertions, feature = "measure"))]
mod sampler;
mod scapes;
mod scenes;
mod search;
mod session;
mod settings;
mod share;
mod shelf;
mod shield;
mod shop3d;
mod shot;
mod show;
mod sketch;
mod sky;
mod small;
mod snip;
mod song;
mod sounds;
mod speed;
mod spell;
mod squeeze;
mod stars;
mod store;
mod studio;
mod study;
mod terrain;
mod things;
mod tidy;
mod times;
mod toast;
mod today;
mod tools;
mod tour;
mod typing;
mod ui;
mod used;
mod vault;
mod video;
mod viewer;
mod voice;
mod web;
mod wheel;
mod whereami;
mod wild;
mod win;
mod window;
mod windows;
mod work;
mod world;
mod worldly;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    // Or one that turns a few pages into pictures, for the reader.
    if args.get(1).is_some_and(|a| a == "--pdf-pages") {
        reader::render(&args[2..]);
        return;
    }
    // A second process of the app that only reads PDFs, so nothing in them can stop the app itself.
    if args.get(1).is_some_and(|a| a == "--read-inside") && args.len() > 2 {
        inside::read_all(args[3..].iter().map(Into::into).collect(), args[2].clone().into());
        return;
    }
    #[cfg(debug_assertions)]
    if args.get(1).is_some_and(|a| a == "try-alone") {
        println!("{}: add-ons kept out: {}", args.get(2).map_or("this one", |s| s), win::keeps_out());
        if args.get(2).is_none() {
            win::keep_out();
            println!("after asking: {}", win::keeps_out());
            let me = std::env::current_exe().unwrap();
            let _ = std::process::Command::new(me).args(["try-alone", "a program it starts"]).status();
        }
        return;
    }
    #[cfg(debug_assertions)]
    if args.get(1).is_some_and(|a| a == "try-bar") {
        win::Os::try_bar();
        return;
    }
    #[cfg(debug_assertions)]
    if args.get(1).is_some_and(|a| a == "try-playing") {
        crate::playing::try_out();
        return;
    }
    #[cfg(debug_assertions)]
    if args.get(1).is_some_and(|a| a == "colours-of") {
        crate::colours::try_out(&args[2], &args[3], args.get(4).and_then(|n| n.parse().ok()).unwrap_or(5));
        return;
    }
    if args.get(1).is_some_and(|a| a == "paint") {
        let out = &args[2];
        let (w, h) = (640u32, 360u32);
        let kinds = [
            "landscape",
            "ribbons",
            "contours",
            "lights",
            "crest",
            "horizon",
            "forest",
            "facets",
            "trails",
            "halo",
            "weave",
            "map",
            "aurora",
            "atlas",
        ];
        let mut sheet = tiny_skia::Pixmap::new(w * 4 + 50, h * 4 + 50).unwrap();
        for (i, kind) in kinds.iter().enumerate() {
            let big = std::time::Instant::now();
            let _ = paint::paint(kind, "Frostgate", None, 1920, 1080);
            let ms = big.elapsed().as_millis();
            let mut px = paint::paint(kind, "Frostgate", Some(paint::PALETTES[i % 12]), w, h);
            for p in px.chunks_exact_mut(4) {
                p.swap(0, 2);
            }
            let one = tiny_skia::PixmapRef::from_bytes(&px, w, h).unwrap();
            sheet.draw_pixmap(
                (i as u32 % 4 * (w + 10) + 10) as i32,
                (i as u32 / 4 * (h + 10) + 10) as i32,
                one,
                &Default::default(),
                Default::default(),
                None,
            );
            println!("{kind:10} {ms} ms at 1920 by 1080");
        }
        sheet.save_png(out).unwrap();
        return;
    }
    // one painting as a file: kind, name, width, height, file. For tests that need pictures.
    if args.get(1).is_some_and(|a| a == "paint-one") {
        let n = |i: usize| args[i].parse::<u32>().unwrap();
        let kinds = [
            "landscape",
            "ribbons",
            "contours",
            "lights",
            "crest",
            "horizon",
            "forest",
            "facets",
            "trails",
            "halo",
            "weave",
            "map",
            "aurora",
            "atlas",
        ];
        let kind = kinds.iter().find(|k| **k == args[2]).unwrap();
        let (w, h) = (n(4), n(5));
        let px = paint::paint(kind, &args[3], Some(paint::PALETTES[args[3].len() * 5 % 12]), w, h);
        shot::save(&px, w, h, &args[6]);
        return;
    }
    if args.get(1).is_some_and(|a| a == "film-one") {
        let n = |i: usize| args[i].parse::<u32>().unwrap();
        if let Err(e) = video::make(&args[2], n(3), n(4), n(5)) {
            println!("{e}");
        }
        return;
    }
    let of = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let data = of("--data")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.join("data"))).unwrap_or("data".into()));
    let vault = of("--vault").unwrap_or_default();
    share::watch_for_crashes(&data);
    if share::setup(&args) {
        return;
    }
    if let Some(steps) = of("--run") {
        let size = of("--size").unwrap_or("1600x900".into());
        let (w, h) = size.split_once('x').unwrap();
        std::process::exit(shot::run(
            vault.as_ref(),
            data.as_ref(),
            w.parse().unwrap(),
            h.parse().unwrap(),
            &steps,
            args.iter().any(|a| a == "--look"),
        ));
    }
    // A build that was only made to be tested never shows itself: it needs steps to follow.
    if of("--window").is_none()
        && !args.iter().any(|a| a == "--really")
        && std::env::current_exe().is_ok_and(|e| e.components().any(|c| c.as_os_str() == "target"))
    {
        println!("This is a test build. It needs --run, --window or --really.");
        std::process::exit(2);
    }
    // Anything that isn't an option is a file or folder that was dropped on the program.
    let mut files = vec![];
    let mut i = 1;
    while i < args.len() {
        if args[i].starts_with("--") {
            i += 2;
        } else {
            files.push(args[i].clone());
            i += 1;
        }
    }
    let script = of("--window").unwrap_or_default();
    let size = of("--size").and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse().ok()?, h.parse().ok()?))
    });
    let quiet = !script.is_empty();
    if let Err(e) = window::run(window::Start {
        vault,
        data: data.clone(),
        quiet,
        size,
        hidden: of("--where").is_some_and(|w| w == "main"),
        strong: of("--chip").map(|c| c == "strong"),
        after: of("--after").and_then(|p| p.parse().ok()),
        broke: of("--broke").is_some(),
        files,
        script,
    }) {
        win::note_problem(&data, &format!("The start failed: {e:?}"));
        eprintln!("{e:?}");
        if quiet {
            std::process::exit(1);
        }
        win::say_box(&format!(
            "Bowerbird couldn't start: {}\n\nIt can help to restart the computer or to update the driver of the graphics chip.",
            e.message()
        ));
        std::process::exit(1);
    }
}
