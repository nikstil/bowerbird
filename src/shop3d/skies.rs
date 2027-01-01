//! Your HDRI skies as shiny balls, side by side, so you can pick one without opening each in Blender.
use crate::{
    app::*,
    gfx::*,
    laptop::files::find_program,
    pages::*,
    pics::{Px, at_once},
    sounds::Sound,
    ui::*,
};
use std::{
    path::{Path, PathBuf},
    rc::Rc,
    sync::mpsc,
};

const FOLDER: u32 = 1;
const PICK: u32 = 100;
const W: usize = 512;
const H: usize = 256;

/// The sky as light values, one channel after another: green, blue, red.
pub fn ball(sky: &[f32], size: usize) -> Px {
    let mut out = vec![0u8; size * size * 4];
    let (g, b, r) = (&sky[..W * H], &sky[W * H..W * H * 2], &sky[W * H * 2..]);
    // Brightness is judged from the whole sky, so a bright sun doesn't black out the rest.
    let mean: f32 = (0..W * H).step_by(7).map(|i| (r[i] + g[i] + b[i]).max(0.0).ln_1p()).sum::<f32>() / (W * H / 7) as f32;
    let gain = 0.6 / mean.max(0.05);
    let tone = |v: f32| {
        let v = (v.max(0.0) * gain).min(1e4);
        ((v / (1.0 + v)).powf(1.0 / 2.2) * 255.0 + 0.5).min(255.0) as u8
    };
    for py in 0..size {
        for px in 0..size {
            let (mut sum, mut hit) = ([0.0f32; 3], 0.0f32);
            // Four points in each, so the edge is smooth.
            for (ox, oy) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)] {
                let x = (px as f32 + ox) / size as f32 * 2.0 - 1.0;
                let y = 1.0 - (py as f32 + oy) / size as f32 * 2.0;
                let d = x * x + y * y;
                if d > 1.0 {
                    continue;
                }
                let z = (1.0 - d).sqrt();
                let (rx, ry, rz) = (2.0 * z * x, 2.0 * z * y, 2.0 * z * z - 1.0);
                let u = rx.atan2(rz) / std::f32::consts::TAU + 0.5;
                let v = 0.5 - ry.clamp(-1.0, 1.0).asin() / std::f32::consts::PI;
                let i = ((v * H as f32) as usize).min(H - 1) * W + ((u * W as f32) as usize) % W;
                sum[0] += r[i];
                sum[1] += g[i];
                sum[2] += b[i];
                hit += 1.0;
            }
            if hit == 0.0 {
                continue;
            }
            let o = (py * size + px) * 4;
            let cover = hit / 4.0;
            // Blue first, and already multiplied by how much of the point the ball covers.
            out[o] = (tone(sum[2] / hit) as f32 * cover) as u8;
            out[o + 1] = (tone(sum[1] / hit) as f32 * cover) as u8;
            out[o + 2] = (tone(sum[0] / hit) as f32 * cover) as u8;
            out[o + 3] = (cover * 255.0) as u8;
        }
    }
    Px { px: out, w: size as u32, h: size as u32 }
}
/// Reads an .hdr or .exr as light values.
fn read_sky(ffmpeg: &Path, file: &Path) -> Option<Vec<f32>> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(file)
        .args(["-frames:v", "1", "-vf", &format!("scale={W}:{H}"), "-f", "rawvideo", "-pix_fmt", "gbrpf32le", "-"])
        .creation_flags(0x0800_0000)
        .output()
        .ok()?;
    (out.stdout.len() == W * H * 12).then(|| out.stdout.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}
pub fn skies_in(folder: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "hdr" | "exr")))
        .collect();
    out.sort();
    out.truncate(200);
    out
}
#[derive(Default)]
pub struct SkiesPage {
    read: bool,
    files: Vec<PathBuf>,
    balls: Vec<Option<Rc<Pic>>>,
    door: Option<mpsc::Receiver<(usize, Option<Px>)>>,
    body: Body,
}
impl SkiesPage {
    fn open_folder(&mut self, a: &mut App, folder: &Path) {
        self.files = skies_in(folder);
        self.balls = vec![None; self.files.len()];
        self.body = Default::default();
        self.door = None;
        if self.files.is_empty() {
            return a.toasts.problem("There are no .hdr or .exr skies in that folder.");
        }
        let Some(ffmpeg) = find_program("ffmpeg.exe") else {
            return a.toasts.problem("This needs FFmpeg. Install it with: winget install ffmpeg");
        };
        let (send, got) = mpsc::channel();
        let (wake, list) = (a.wake.clone(), self.files.clone());
        let work = move || {
            for (i, f) in list.iter().enumerate() {
                let made = read_sky(&ffmpeg, f).map(|s| ball(&s, 300));
                if send.send((i, made)).is_err() {
                    return;
                }
                wake();
            }
        };
        self.door = Some(got);
        if a.testing {
            work();
        } else {
            std::thread::spawn(work);
        }
    }
}
impl View for SkiesPage {
    fn name(&self) -> &'static str {
        "skies"
    }
    fn state(&self) -> String {
        format!("{} skies, {} drawn", self.files.len(), self.balls.iter().filter(|b| b.is_some()).count())
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Copy its place"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first().map(PathBuf::from) {
            let folder = if p.is_dir() { p } else { p.parent().map(Path::to_path_buf).unwrap_or_default() };
            let _ = std::fs::create_dir_all(&a.data);
            let _ = std::fs::write(a.data.join("skies.txt"), folder.to_string_lossy().as_bytes());
            self.open_folder(a, &folder);
        }
        true
    }
    fn draw(&mut self, a: &mut App) {
        if !self.read {
            self.read = true;
            if let Ok(f) = std::fs::read_to_string(a.data.join("skies.txt")) {
                self.open_folder(a, Path::new(f.trim()));
            }
        }
        if let Some(door) = &self.door {
            while let Ok((i, px)) = door.try_recv() {
                if let Some(slot) = self.balls.get_mut(i) {
                    *slot = px.and_then(|p| at_once(&a.g, &p));
                }
            }
        }
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let count = if self.files.is_empty() { String::new() } else { format!("{}", self.files.len()) };
        let y = a.page_head("Skies on a shelf", &count, vec![(Some("folder"), "Choose a folder".to_string(), Act::Tell(FOLDER))]);
        a.ui.fallback = id(("page button", 0));
        let wide = w - edge * 2.0;
        if self.files.is_empty() {
            let t = "Choose the folder your HDRI skies are in. Each one is shown as a mirror ball; press one to copy where it is.";
            a.g.text(t, edge, y, font(a.m(15.0, 20.0)).lines(3), wide.min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        }
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        let gap = 18.0 * u;
        let cols = (wide / a.m(220.0, 300.0)).floor().max(2.0) as usize;
        let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
        let each = cw + a.m(30.0, 40.0);
        for (i, f) in self.files.iter().enumerate() {
            let cell = r(edge + (i % cols) as f32 * (cw + gap), top + (i / cols) as f32 * (each + gap), cw, cw);
            let key = id(("sky", i));
            a.ui.row = 5 + (i / cols) as u32;
            a.ui.put(&a.g, key, cell, Act::Tell(PICK + i as u32));
            self.body.at(key, cell.y - top, each);
            if cell.y > h || cell.bottom() + 40.0 * u < y {
                continue;
            }
            let inner = cell.grow(-if a.ui.lit(key) { 4.0 * u } else { 12.0 * u });
            match &self.balls[i] {
                Some(p) => a.g.image(p, inner, 0.0, 1.0, (0.5, 0.5)),
                None => a.g.dot(inner.cx(), inner.cy(), inner.w / 2.0, white(0.06)),
            }
            let name = f.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            a.g.text(&name, cell.x, cell.bottom() + 4.0 * u, font(a.m(12.5, 16.0)).centre(), cw, white(0.9));
            a.ring(key, cell, cw / 2.0);
        }
        let all = self.files.len().div_ceil(cols) as f32 * (each + gap);
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            FOLDER => {
                if let Some(f) = a.os.choose("Choose the folder with your skies", true, &[], false, None).into_iter().next() {
                    self.dropped(a, &[f]);
                }
            }
            n if n >= PICK => {
                if let Some(f) = self.files.get((n - PICK) as usize) {
                    let path = f.to_string_lossy().into_owned();
                    a.copy_text(&path, "Where the sky is, copied. Paste it into Blender's file box.");
                    a.sound(Sound::Select);
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_red_sky_makes_a_red_ball() {
        let mut sky = vec![0.0; W * H * 3];
        sky[W * H * 2..].fill(2.0);
        let b = ball(&sky, 64);
        let mid = (32 * 64 + 32) * 4;
        assert!(b.px[mid + 2] > 100 && b.px[mid] < 10 && b.px[mid + 3] == 255);
        assert_eq!(b.px[3], 0);
    }
}
