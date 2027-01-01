//! Prepares what isn't Rust: the program for the graphics chip, and the icon and details Windows shows. Uses tools from the Windows kit.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn kit(tool: &str) -> PathBuf {
    let bin = Path::new(r"C:\Program Files (x86)\Windows Kits\10\bin");
    let mut found: Vec<PathBuf> =
        fs::read_dir(bin).expect("the Windows kit").flatten().map(|d| d.path().join("x64").join(tool)).filter(|p| p.exists()).collect();
    found.sort();
    found.pop().unwrap_or_else(|| panic!("{tool} isn't in the Windows kit"))
}
fn run(command: &mut Command) {
    let out = command.output().expect("couldn't start a tool of the Windows kit");
    if !out.status.success() {
        panic!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    }
}
fn main() {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    for (entry, model) in [
        ("vs", "vs_5_0"),
        ("ps", "ps_5_0"),
        ("ps_calm", "ps_5_0"),
        ("ps_sheet", "ps_5_0"),
        ("ps_sheet_calm", "ps_5_0"),
        ("ps_copy", "ps_5_0"),
        ("ps_glass", "ps_5_0"),
    ] {
        run(Command::new(kit("fxc.exe"))
            .args(["/nologo", "/O3", "/T", model, "/E", entry, "/Fo"])
            .arg(out.join(format!("bg.{entry}")))
            .arg("src/bg.hlsl"));
    }
    for (entry, model) in [("vs_flat", "vs_5_0"), ("vs_bent", "vs_5_0"), ("ps", "ps_5_0")] {
        run(Command::new(kit("fxc.exe"))
            .args(["/nologo", "/O3", "/T", model, "/E", entry, "/Fo"])
            .arg(out.join(format!("shards.{entry}")))
            .arg("src/shards.hlsl"));
    }
    for (entry, model) in [("vs", "vs_5_0"), ("ps", "ps_5_0")] {
        run(Command::new(kit("fxc.exe"))
            .args(["/nologo", "/O3", "/T", model, "/E", entry, "/Fo"])
            .arg(out.join(format!("ground.{entry}")))
            .arg("src/ground.hlsl"));
    }
    if Path::new("assets/app.rc").exists() {
        let made = out.join("app.res");
        run(Command::new(kit("rc.exe")).args(["/nologo", "/fo"]).arg(&made).arg("assets/app.rc"));
        println!("cargo:rustc-link-arg-bins={}", made.display());
    }
    // Parts of Windows that aren't needed for the first picture are only loaded when something uses them.
    for part in [
        "hid",
        "mfplat",
        "mfreadwrite",
        "powrprof",
        "xinput1_4",
        "propsys",
        "xaudio2_8",
        "shell32",
        "shlwapi",
        "d3d11",
        "d2d1",
        "dxgi",
        "dwrite",
    ] {
        println!("cargo:rustc-link-arg-bins=/DELAYLOAD:{part}.dll");
    }
    println!("cargo:rustc-link-arg-bins=delayimp.lib");
    // The sounds in assets/sounds, unless a sound of the same name lies in assets/sounds.local, which is nobody else's and stays out of
    // the repository. BOWERBIRD_PUBLIC=1 builds as if there were none.
    let own = env::var_os("BOWERBIRD_PUBLIC").is_none();
    for name in [
        "back", "cancel", "choose", "close", "end", "home", "move", "open", "options", "page", "popup", "problem", "saved", "section",
        "select", "start", "tick", "trophy", "untick",
    ] {
        let file = format!("{name}.pcm");
        let local = Path::new("assets/sounds.local").join(&file);
        let from = if own && local.exists() { local } else { Path::new("assets/sounds").join(&file) };
        fs::copy(&from, out.join(&file)).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    }
    println!("cargo:rerun-if-env-changed=BOWERBIRD_PUBLIC\ncargo:rerun-if-changed=assets/sounds");
    if Path::new("assets/sounds.local").exists() {
        println!("cargo:rerun-if-changed=assets/sounds.local");
    }
    println!(
        "cargo:rerun-if-changed=src/bg.hlsl\ncargo:rerun-if-changed=src/shards.hlsl\ncargo:rerun-if-changed=src/ground.hlsl\ncargo:rerun-if-changed=assets/app.rc\ncargo:rerun-if-changed=assets/app.ico\ncargo:rerun-if-changed=assets/app.manifest"
    );
}
