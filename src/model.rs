//! The model viewer: turns .glb, .gltf, .obj and .stl models around in the app, drawn here without the graphics card.
//! A .blend or .fbx goes through Blender first and comes back as a .glb.
use crate::{app::*, base::*, blender::Kind, gfx::*, pages::Choice, pics::Px, ui::*, vault::last};
use std::{path::Path, rc::Rc, sync::mpsc};

/// The most triangles that are read; more would turn too slowly.
const MOST: usize = 2_000_000;

pub struct Paint {
    /// Linear light, as glTF has it.
    pub colour: [f32; 3],
    pub picture: Option<Px>,
    pub metal: f32,
    pub rough: f32,
}
impl Default for Paint {
    fn default() -> Paint {
        Paint { colour: [0.55; 3], picture: None, metal: 0.0, rough: 0.6 }
    }
}

#[derive(Default)]
pub struct Model {
    pub points: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// Three points and the paint of each triangle.
    pub tris: Vec<([u32; 3], u16)>,
    pub paints: Vec<Paint>,
}

type V = [f32; 3];
fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn times(a: V, k: f32) -> V {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn unit(a: V) -> V {
    let l = dot(a, a).sqrt();
    if l > 1e-12 { times(a, 1.0 / l) } else { [0.0, 0.0, 1.0] }
}

impl Model {
    /// Points without a normal of their own get the average of the faces around them, and the whole thing is put in the
    /// middle at a size of one.
    fn finish(mut self) -> Result<Model, String> {
        if self.tris.is_empty() {
            return Err("There are no surfaces in it.".into());
        }
        let missing = self.normals.iter().any(|n| *n == [0.0; 3]) || self.normals.len() != self.points.len();
        if missing {
            self.normals.resize(self.points.len(), [0.0; 3]);
            let had: Vec<bool> = self.normals.iter().map(|n| *n != [0.0; 3]).collect();
            for (t, _) in &self.tris {
                let [a, b, c] = t.map(|i| self.points[i as usize]);
                let n = cross(sub(b, a), sub(c, a));
                for i in *t {
                    if !had[i as usize] {
                        self.normals[i as usize] = add(self.normals[i as usize], n);
                    }
                }
            }
            for n in &mut self.normals {
                *n = unit(*n);
            }
        }
        self.uvs.resize(self.points.len(), [0.0; 2]);
        if self.paints.is_empty() {
            self.paints.push(Paint::default());
        }
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for (t, _) in &self.tris {
            for i in *t {
                let p = self.points[i as usize];
                for k in 0..3 {
                    low[k] = low[k].min(p[k]);
                    high[k] = high[k].max(p[k]);
                }
            }
        }
        let middle = times(add(low, high), 0.5);
        let reach = self.tris.iter().flat_map(|(t, _)| *t).map(|i| {
            let d = sub(self.points[i as usize], middle);
            dot(d, d)
        });
        let reach = reach.fold(0.0f32, f32::max).sqrt();
        if !(reach > 1e-9 && reach.is_finite()) {
            return Err("It has no size.".into());
        }
        for p in &mut self.points {
            *p = times(sub(*p, middle), 1.0 / reach);
        }
        Ok(self)
    }
}

pub fn load(path: &Path) -> Result<Model, String> {
    let long = std::fs::metadata(path).map_err(|_| "That file isn't there any more.".to_string())?.len();
    if long > 400 << 20 {
        return Err("It's over 400 MB, too large to turn here.".into());
    }
    let bytes = std::fs::read(path).map_err(|e| format!("It couldn't be read: {e}"))?;
    let beside = path.parent().unwrap_or(Path::new("."));
    // Only files beside the model or below it are read along with it.
    let near = |name: &str| -> Option<Vec<u8>> {
        let p = Path::new(name);
        let plain = p.components().all(|c| matches!(c, std::path::Component::Normal(_) | std::path::Component::CurDir));
        if plain { std::fs::read(beside.join(p)).ok() } else { None }
    };
    let end = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    match end.as_str() {
        "obj" => obj(&String::from_utf8_lossy(&bytes), &near),
        "stl" => stl(&bytes),
        "glb" | "gltf" => gltf(&bytes, &near),
        _ => Err("That kind of file needs Blender.".into()),
    }?
    .finish()
}

fn obj(text: &str, near: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Model, String> {
    let (mut v, mut vt, mut vn) = (Vec::<V>::new(), Vec::<[f32; 2]>::new(), Vec::<V>::new());
    let mut m = Model::default();
    let mut seen = std::collections::HashMap::<(usize, usize, usize), u32>::new();
    let mut named = std::collections::HashMap::<String, u16>::new();
    m.paints.push(Paint::default());
    let mut paint = 0u16;
    let nums = |rest: &str| -> Vec<f32> { rest.split_whitespace().map(|n| n.parse().unwrap_or(0.0)).collect() };
    for line in text.lines() {
        let (word, rest) = line.trim().split_once(char::is_whitespace).unwrap_or((line.trim(), ""));
        match word {
            "v" | "vn" => {
                let n = nums(rest);
                if n.len() >= 3 {
                    if word == "v" { v.push([n[0], n[1], n[2]]) } else { vn.push([n[0], n[1], n[2]]) }
                }
            }
            "vt" => {
                let n = nums(rest);
                vt.push([n.first().copied().unwrap_or(0.0), 1.0 - n.get(1).copied().unwrap_or(0.0)]);
            }
            "mtllib" => {
                let lib = near(rest.trim()).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                let mut at: Option<u16> = None;
                for l in lib.lines() {
                    let (w, r) = l.trim().split_once(char::is_whitespace).unwrap_or((l.trim(), ""));
                    match w {
                        "newmtl" if m.paints.len() < 4000 => {
                            at = Some(m.paints.len() as u16);
                            named.insert(r.trim().to_string(), m.paints.len() as u16);
                            m.paints.push(Paint::default());
                        }
                        "Kd" => {
                            let n = nums(r);
                            if let (Some(i), true) = (at, n.len() >= 3) {
                                m.paints[i as usize].colour = [n[0], n[1], n[2]];
                            }
                        }
                        "map_Kd" => {
                            // The name may follow settings; take the last word.
                            let name = r.split_whitespace().last().unwrap_or("").replace('\\', "/");
                            if let (Some(i), Some(px)) = (at, near(&name).and_then(|b| crate::pics::unpack(&b))) {
                                m.paints[i as usize].picture = Some(px);
                                m.paints[i as usize].colour = [1.0; 3];
                            }
                        }
                        _ => {}
                    }
                }
            }
            "usemtl" => paint = named.get(rest.trim()).copied().unwrap_or(0),
            "f" => {
                let corners: Vec<u32> = rest
                    .split_whitespace()
                    .filter_map(|c| {
                        let mut p = c.split('/');
                        // 1-based, or counted back from the end.
                        let at = |s: Option<&str>, len: usize| -> usize {
                            match s.and_then(|s| s.parse::<i64>().ok()) {
                                Some(n) if n > 0 && n as usize <= len => n as usize,
                                Some(n) if n < 0 && (-n) as usize <= len => len - (-n) as usize + 1,
                                _ => 0,
                            }
                        };
                        let key = (at(p.next(), v.len()), at(p.next(), vt.len()), at(p.next(), vn.len()));
                        if key.0 == 0 {
                            return None;
                        }
                        Some(*seen.entry(key).or_insert_with(|| {
                            m.points.push(v[key.0 - 1]);
                            m.uvs.push(if key.1 > 0 { vt[key.1 - 1] } else { [0.0; 2] });
                            m.normals.push(if key.2 > 0 { unit(vn[key.2 - 1]) } else { [0.0; 3] });
                            m.points.len() as u32 - 1
                        }))
                    })
                    .collect();
                for i in 1..corners.len().saturating_sub(1) {
                    m.tris.push(([corners[0], corners[i], corners[i + 1]], paint));
                }
                if m.tris.len() > MOST {
                    return Err("It has more than two million triangles.".into());
                }
            }
            _ => {}
        }
    }
    Ok(m)
}

fn stl(b: &[u8]) -> Result<Model, String> {
    let mut m = Model::default();
    // STL stands on Z; here up is Y.
    let turn = |x: f32, y: f32, z: f32| [x, z, -y];
    let counted = b.get(80..84).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize);
    if let Some(n) = counted.filter(|n| 84 + n * 50 == b.len()) {
        if n > MOST {
            return Err("It has more than two million triangles.".into());
        }
        for t in b[84..].chunks_exact(50) {
            let f = |at: usize| f32::from_le_bytes([t[at], t[at + 1], t[at + 2], t[at + 3]]);
            let first = m.points.len() as u32;
            for c in 0..3 {
                let at = 12 + c * 12;
                m.points.push(turn(f(at), f(at + 4), f(at + 8)));
            }
            m.tris.push(([first, first + 1, first + 2], 0));
        }
    } else {
        let text = String::from_utf8_lossy(b);
        for line in text.lines() {
            let mut p = line.split_whitespace();
            if p.next() == Some("vertex") {
                let mut n = || p.next().and_then(|n| n.parse().ok()).unwrap_or(0.0f32);
                let (x, y, z) = (n(), n(), n());
                m.points.push(turn(x, y, z));
                if m.points.len().is_multiple_of(3) {
                    let l = m.points.len() as u32;
                    m.tris.push(([l - 3, l - 2, l - 1], 0));
                }
            }
            if m.tris.len() > MOST {
                return Err("It has more than two million triangles.".into());
            }
        }
    }
    // Flat faces, as they were cut.
    Ok(m)
}

/// A place in the world: turned, stretched and moved.
#[derive(Clone, Copy)]
struct Placed {
    rows: [[f32; 4]; 3],
}
impl Placed {
    const NONE: Placed = Placed { rows: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]] };
    fn point(&self, p: V) -> V {
        self.rows.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + r[3])
    }
    fn way(&self, p: V) -> V {
        self.rows.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2])
    }
    fn then(&self, child: &Placed) -> Placed {
        let mut rows = [[0.0; 4]; 3];
        for (i, row) in rows.iter_mut().enumerate() {
            for (j, x) in row.iter_mut().enumerate() {
                *x = (0..3).map(|k| self.rows[i][k] * child.rows[k][j]).sum::<f32>() + if j == 3 { self.rows[i][3] } else { 0.0 };
            }
        }
        Placed { rows }
    }
    fn of(node: &serde_json::Value) -> Placed {
        let list =
            |key: &str| -> Option<Vec<f32>> { Some(node.get(key)?.as_array()?.iter().map(|v| v.as_f64().unwrap_or(0.0) as f32).collect()) };
        if let Some(m) = list("matrix").filter(|m| m.len() == 16) {
            // Written column by column.
            return Placed { rows: [[m[0], m[4], m[8], m[12]], [m[1], m[5], m[9], m[13]], [m[2], m[6], m[10], m[14]]] };
        }
        let t = list("translation").filter(|v| v.len() == 3).unwrap_or(vec![0.0; 3]);
        let q = list("rotation").filter(|v| v.len() == 4).unwrap_or(vec![0.0, 0.0, 0.0, 1.0]);
        let s = list("scale").filter(|v| v.len() == 3).unwrap_or(vec![1.0; 3]);
        let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
        let r = [
            [1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)],
            [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)],
            [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)],
        ];
        let mut rows = [[0.0; 4]; 3];
        for i in 0..3 {
            rows[i] = [r[i][0] * s[0], r[i][1] * s[1], r[i][2] * s[2], t[i]];
        }
        Placed { rows }
    }
}

fn gltf(bytes: &[u8], near: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<Model, String> {
    use serde_json::Value as J;
    let bad = || "The file is damaged or not glTF 2.".to_string();
    let word = |at: usize| bytes.get(at..at + 4).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize);
    let (json, bin) = if bytes.starts_with(b"glTF") {
        let long = word(12).ok_or_else(bad)?;
        let json = bytes.get(20..20 + long).ok_or_else(bad)?;
        let next = 20 + long;
        let bin = word(next).and_then(|n| bytes.get(next + 8..next + 8 + n)).map(<[u8]>::to_vec);
        (serde_json::from_slice::<J>(json).map_err(|_| bad())?, bin)
    } else {
        (serde_json::from_slice::<J>(bytes).map_err(|_| bad())?, None)
    };
    if json["extensionsRequired"]
        .as_array()
        .is_some_and(|a| a.iter().any(|e| e.as_str().is_some_and(|e| e.contains("draco") || e.contains("meshopt"))))
    {
        return Err("It's compressed in a way the viewer can't open. Choose the .blend, or export it without compression.".into());
    }
    let at = |v: &J| v.as_u64().map(|n| n as usize);
    let mut bin = bin;
    let buffers: Vec<Vec<u8>> = json["buffers"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|b| match b["uri"].as_str() {
                    None => bin.take().unwrap_or_default(),
                    Some(u) if u.starts_with("data:") => u.split_once("base64,").and_then(|x| unbase64(x.1)).unwrap_or_default(),
                    Some(u) => near(&u.replace("%20", " ")).unwrap_or_default(),
                })
                .collect()
        })
        .unwrap_or_default();
    let view = |n: usize| -> Option<(&[u8], usize)> {
        let v = &json["bufferViews"][n];
        let buffer = buffers.get(at(&v["buffer"])?)?;
        let start = at(&v["byteOffset"]).unwrap_or(0);
        let long = at(&v["byteLength"])?;
        Some((buffer.get(start..start.checked_add(long)?)?, at(&v["byteStride"]).unwrap_or(0)))
    };
    // The numbers of an accessor, so many to each.
    let read = |n: &J, each: usize| -> Option<Vec<f64>> {
        let a = &json["accessors"][at(n)?];
        let count = at(&a["count"])?;
        if count > 4 * MOST {
            return None;
        }
        let kind = at(&a["componentType"])?;
        let size = match kind {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            _ => return None,
        };
        let (data, stride) = view(at(&a["bufferView"])?)?;
        let stride = if stride == 0 { size * each } else { stride };
        let start = at(&a["byteOffset"]).unwrap_or(0);
        let plain = a["normalized"].as_bool() != Some(true);
        let mut out = Vec::with_capacity(count * each);
        for i in 0..count {
            for k in 0..each {
                let o = start + i * stride + k * size;
                let s = data.get(o..o + size)?;
                let (value, top) = match kind {
                    5120 => (f64::from(s[0] as i8), 127.0),
                    5121 => (f64::from(s[0]), 255.0),
                    5122 => (f64::from(i16::from_le_bytes([s[0], s[1]])), 32767.0),
                    5123 => (f64::from(u16::from_le_bytes([s[0], s[1]])), 65535.0),
                    5125 => (f64::from(u32::from_le_bytes([s[0], s[1], s[2], s[3]])), f64::from(u32::MAX)),
                    _ => (f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])), 1.0),
                };
                out.push(if plain || kind == 5126 { value } else { value / top });
            }
        }
        Some(out)
    };
    let mut m = Model::default();
    if let Some(list) = json["materials"].as_array() {
        for mat in list.iter().take(4000) {
            let pbr = &mat["pbrMetallicRoughness"];
            let mut p = Paint { colour: [1.0; 3], picture: None, metal: 1.0, rough: 1.0 };
            if let Some(c) = pbr["baseColorFactor"].as_array() {
                for (k, v) in c.iter().take(3).enumerate() {
                    p.colour[k] = v.as_f64().unwrap_or(1.0) as f32;
                }
            }
            p.metal = pbr["metallicFactor"].as_f64().unwrap_or(1.0) as f32;
            p.rough = pbr["roughnessFactor"].as_f64().unwrap_or(1.0) as f32;
            if pbr.get("metallicRoughnessTexture").is_some() {
                (p.metal, p.rough) = (0.0, 0.5);
            }
            if let Some(t) = at(&pbr["baseColorTexture"]["index"])
                && let Some(img) = at(&json["textures"][t]["source"])
            {
                let img = &json["images"][img];
                let data = match (at(&img["bufferView"]), img["uri"].as_str()) {
                    (Some(v), _) => view(v).map(|x| x.0.to_vec()),
                    (None, Some(u)) if u.starts_with("data:") => u.split_once("base64,").and_then(|x| unbase64(x.1)),
                    (None, Some(u)) => near(&u.replace("%20", " ")),
                    _ => None,
                };
                p.picture = data.and_then(|d| crate::pics::unpack(&d));
            }
            m.paints.push(p);
        }
    }
    let plain = m.paints.len() as u16;
    m.paints.push(Paint::default());
    let nodes = json["nodes"].as_array().cloned().unwrap_or_default();
    let scene = at(&json["scene"]).unwrap_or(0);
    let mut todo: Vec<(usize, Placed, u32)> = json["scenes"][scene]["nodes"]
        .as_array()
        .map(|a| a.iter().filter_map(|n| Some((at(n)?, Placed::NONE, 0))).collect())
        .unwrap_or_default();
    if todo.is_empty() {
        todo = (0..nodes.len()).map(|n| (n, Placed::NONE, 0)).collect();
    }
    let mut visited = 0;
    while let Some((n, parent, deep)) = todo.pop() {
        visited += 1;
        let Some(node) = nodes.get(n) else { continue };
        if visited > 100_000 || deep > 64 {
            break;
        }
        let here = parent.then(&Placed::of(node));
        for child in node["children"].as_array().into_iter().flatten().filter_map(at) {
            todo.push((child, here, deep + 1));
        }
        let Some(mesh) = at(&node["mesh"]) else { continue };
        for part in json["meshes"][mesh]["primitives"].as_array().into_iter().flatten() {
            if at(&part["mode"]).unwrap_or(4) != 4 {
                continue;
            }
            let Some(pos) = read(&part["attributes"]["POSITION"], 3) else { continue };
            let count = pos.len() / 3;
            let normals = read(&part["attributes"]["NORMAL"], 3).filter(|n| n.len() == pos.len());
            let uvs = read(&part["attributes"]["TEXCOORD_0"], 2).filter(|u| u.len() == count * 2);
            let first = m.points.len() as u32;
            if first as usize + count > 4 * MOST {
                return Err("It has more than two million triangles.".into());
            }
            for i in 0..count {
                m.points.push(here.point([pos[i * 3] as f32, pos[i * 3 + 1] as f32, pos[i * 3 + 2] as f32]));
                m.normals.push(match &normals {
                    Some(n) => unit(here.way([n[i * 3] as f32, n[i * 3 + 1] as f32, n[i * 3 + 2] as f32])),
                    None => [0.0; 3],
                });
                m.uvs.push(match &uvs {
                    Some(u) => [u[i * 2] as f32, u[i * 2 + 1] as f32],
                    None => [0.0; 2],
                });
            }
            let paint = at(&part["material"]).map(|n| n as u16).filter(|n| *n < plain).unwrap_or(plain);
            let order: Vec<u32> = match part.get("indices") {
                Some(i) => read(i, 1).map(|v| v.into_iter().map(|x| x as u32).collect()).unwrap_or_default(),
                None => (0..count as u32).collect(),
            };
            for t in order.chunks_exact(3) {
                if t.iter().all(|i| (*i as usize) < count) {
                    m.tris.push(([first + t[0], first + t[1], first + t[2]], paint));
                }
            }
            if m.tris.len() > MOST {
                return Err("It has more than two million triangles.".into());
            }
        }
    }
    Ok(m)
}

pub fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let (mut bits, mut n) = (0u32, 0);
    for c in s.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' => continue,
            _ => return None,
        };
        bits = (bits << 6) | u32::from(v);
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    Some(out)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Look {
    Colours,
    Clay,
    Wires,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Eye {
    pub round: f32,
    pub up: f32,
    pub far: f32,
}
impl Default for Eye {
    fn default() -> Eye {
        Eye { round: 0.6, up: 0.35, far: 3.3 }
    }
}

struct Corner {
    /// Where it lands on the picture, and one over how deep it is.
    x: f32,
    y: f32,
    near: f32,
    normal: V,
    seen: bool,
}

fn to_screen_light(c: f32) -> u8 {
    // Linear light to what a screen shows.
    (c.within(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8
}

/// Draws the model as seen from the eye into a picture with nothing behind it. `fine` draws twice as large and shrinks it,
/// for smooth edges.
pub fn render(m: &Model, eye: Eye, look: Look, w: u32, h: u32, fine: bool) -> Px {
    let k = if fine { 2 } else { 1 };
    let (bw, bh) = ((w * k) as usize, (h * k) as usize);
    let (sr, cr) = eye.round.sin_cos();
    let (su, cu) = eye.up.sin_cos();
    // The model is turned about its upright, then tipped toward you.
    let turn = |p: V| -> V {
        let (x, z) = (p[0] * cr - p[2] * sr, p[0] * sr + p[2] * cr);
        [x, p[1] * cu - z * su, p[1] * su + z * cu]
    };
    let focal = (bw.min(bh) as f32 / 2.0) / (17.0f32.to_radians().tan());
    let corners: Vec<Corner> = m
        .points
        .iter()
        .zip(&m.normals)
        .map(|(p, n)| {
            let v = turn(*p);
            let deep = eye.far - v[2];
            let seen = deep > 0.05;
            let near = 1.0 / deep.max(0.05);
            Corner { x: bw as f32 / 2.0 + v[0] * focal * near, y: bh as f32 / 2.0 - v[1] * focal * near, near, normal: turn(*n), seen }
        })
        .collect();
    let key = unit([-0.45, 0.65, 0.62]);
    let fill = unit([0.8, 0.05, 0.45]);
    let half = unit(add(key, [0.0, 0.0, 1.0]));
    let mut buf = vec![0u8; bw * bh * 4];
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(12);
    // More parts than cores: where there's much to see, one part takes far longer than another.
    let band = bh.div_ceil(cores * 2).max(1);
    let parts = std::sync::Mutex::new(buf.chunks_mut(band * bw * 4).enumerate().collect::<Vec<_>>());
    std::thread::scope(|s| {
        for _ in 0..cores {
            let (corners, m, parts) = (&corners, &m, &parts);
            s.spawn(move || {
                while let Some((at, rows)) = {
                    let p = parts.lock().unwrap().pop();
                    p
                } {
                    let top = at * band;
                    let tall = rows.len() / (bw * 4);
                    let mut depth = vec![0.0f32; bw * tall];
                    for (t, paint) in &m.tris {
                        let [a, b, c] = t.map(|i| &corners[i as usize]);
                        if !(a.seen && b.seen && c.seen) {
                            continue;
                        }
                        let low = a.y.min(b.y).min(c.y);
                        let high = a.y.max(b.y).max(c.y);
                        if high < top as f32 || low >= (top + tall) as f32 {
                            continue;
                        }
                        let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                        if area.abs() < 1e-9 {
                            continue;
                        }
                        let x0 = a.x.min(b.x).min(c.x).floor().max(0.0) as usize;
                        let x1 = (a.x.max(b.x).max(c.x).ceil().max(0.0) as usize).min(bw);
                        let y0 = (low.floor().max(top as f32)) as usize;
                        let y1 = (high.ceil().max(0.0) as usize).min(top + tall);
                        let paint = &m.paints[(*paint as usize).min(m.paints.len() - 1)];
                        let uv = t.map(|i| m.uvs[i as usize]);
                        for y in y0..y1 {
                            let py = y as f32 + 0.5;
                            for x in x0..x1 {
                                let px = x as f32 + 0.5;
                                let wa = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) / area;
                                let wb = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) / area;
                                let wc = 1.0 - wa - wb;
                                if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                                    continue;
                                }
                                let near = wa * a.near + wb * b.near + wc * c.near;
                                let d = (y - top) * bw + x;
                                if near <= depth[d] {
                                    continue;
                                }
                                depth[d] = near;
                                let o = d * 4;
                                // Which part of each corner this is, allowing for distance.
                                let (pa, pb, pc) = (wa * a.near / near, wb * b.near / near, wc * c.near / near);
                                let mut n = unit(add(add(times(a.normal, pa), times(b.normal, pb)), times(c.normal, pc)));
                                if n[2] < -0.15 {
                                    n = times(n, -1.0);
                                }
                                let mut colour = match look {
                                    Look::Colours => paint.colour,
                                    _ => [0.5, 0.47, 0.44],
                                };
                                if look == Look::Colours
                                    && let Some(pic) = &paint.picture
                                {
                                    let u = (pa * uv[0][0] + pb * uv[1][0] + pc * uv[2][0]).rem_euclid(1.0);
                                    let v = (pa * uv[0][1] + pb * uv[1][1] + pc * uv[2][1]).rem_euclid(1.0);
                                    let tx = ((u * pic.w as f32) as u32).min(pic.w - 1);
                                    let ty = ((v * pic.h as f32) as u32).min(pic.h - 1);
                                    let s = &pic.px[((ty * pic.w + tx) * 4) as usize..];
                                    // Pictures are BGRA in screen values; back to linear.
                                    let lin = |b: u8| {
                                        let f = f32::from(b) / 255.0;
                                        f * f
                                    };
                                    colour = [colour[0] * lin(s[2]), colour[1] * lin(s[1]), colour[2] * lin(s[0])];
                                }
                                let (metal, rough) = if look == Look::Colours { (paint.metal, paint.rough) } else { (0.0, 0.8) };
                                let lambert = dot(n, key).max(0.0) * 0.85 + dot(n, fill).max(0.0) * 0.28;
                                let sky = 0.16 + 0.14 * (n[1] * 0.5 + 0.5);
                                let gloss = dot(n, half).max(0.0).powf(4.0 + (1.0 - rough) * 90.0) * (1.0 - rough) * 0.9;
                                let rim = (1.0 - n[2].max(0.0)).powi(3) * (0.10 + 0.25 * metal);
                                let mut lit = [0.0f32; 3];
                                for k in 0..3 {
                                    // Metals show little of their own colour except in what they reflect.
                                    let flat = colour[k] * (sky + lambert) * (1.0 - metal * 0.55);
                                    let shine = (1.0 - metal) + metal * colour[k] * 2.2;
                                    lit[k] = flat + gloss * shine + rim + metal * colour[k] * (n[1] * 0.5 + 0.5) * 0.35;
                                }
                                if look == Look::Wires {
                                    // Close to a side: how many pixels away, from how far across the triangle this is.
                                    let side = |w: f32, p: &Corner, q: &Corner| w * area.abs() / ((p.x - q.x).hypot(p.y - q.y)).max(1e-6);
                                    let close = side(wa, b, c).min(side(wb, c, a)).min(side(wc, a, b));
                                    if close < 0.6 * k_of(bw, w) {
                                        lit = [0.04, 0.05, 0.07];
                                    }
                                }
                                rows[o] = to_screen_light(lit[2]);
                                rows[o + 1] = to_screen_light(lit[1]);
                                rows[o + 2] = to_screen_light(lit[0]);
                                rows[o + 3] = 255;
                            }
                        }
                    }
                }
            });
        }
    });
    if k == 1 {
        return Px { px: buf, w, h };
    }
    let mut out = vec![0u8; (w * h * 4) as usize];
    let rows = (h as usize).div_ceil(cores).max(1);
    std::thread::scope(|s| {
        for (part, from) in out.chunks_mut(rows * w as usize * 4).zip(buf.chunks(rows * 2 * bw * 4)) {
            s.spawn(move || {
                for (to, two) in part.chunks_exact_mut(w as usize * 4).zip(from.chunks_exact(bw * 8)) {
                    let (over, under) = two.split_at(bw * 4);
                    for ((t, a), b) in to.chunks_exact_mut(4).zip(over.chunks_exact(8)).zip(under.chunks_exact(8)) {
                        for c in 0..4 {
                            t[c] = ((a[c] as u16 + a[c + 4] as u16 + b[c] as u16 + b[c + 4] as u16) / 4) as u8;
                        }
                    }
                }
            });
        }
    });
    Px { px: out, w, h }
}
fn k_of(buffer: usize, shown: u32) -> f32 {
    buffer as f32 / shown.max(1) as f32
}

/// What a picture shows: from where, in which look, how large, and whether it's the fine one.
type Seen = (Eye, u8, u32, u32, bool);
#[derive(Default)]
pub struct ModelPage {
    file: Option<String>,
    model: Option<std::sync::Arc<Model>>,
    door: Option<mpsc::Receiver<Result<Model, String>>>,
    eye: Eye,
    look: u8,
    spin: bool,
    spun: f64,
    /// The picture last drawn and what it was drawn for.
    pic: Option<(Rc<Pic>, Seen)>,
    /// The next one, which is painted on the side so the page never stands still.
    next: Option<(Seen, mpsc::Receiver<Px>)>,
    /// From where you looked in the last picture, and since when.
    was: (Eye, f64),
    held: Option<(f32, f32)>,
    canvas: (f32, f32, f32, f32),
}

impl App {
    pub fn open_model(&mut self, file: Option<String>) {
        self.s.add("model");
        let mut page = ModelPage::default();
        if let Some(f) = file {
            page.take(self, &f);
        }
        self.open(page);
    }
    /// What Blender made of a .blend or .fbx.
    pub fn show_exported(&mut self, path: &str) {
        let of = self.blender_job().map(|j| j.file);
        if self.with_view::<ModelPage, _>(|p, a| p.load(a, path, of.clone())).is_none() {
            let mut page = ModelPage::default();
            page.load(self, path, of);
            self.open(page);
        }
    }
}

impl ModelPage {
    fn take(&mut self, a: &mut App, file: &str) {
        let end = file.rsplit('.').next().unwrap_or("").to_lowercase();
        if end == "blend" || end == "fbx" {
            a.blender_start(Kind::Export, file);
        } else {
            self.load(a, file, None);
        }
    }
    /// Reads a model on the side; `of` is the file it stands for.
    fn load(&mut self, a: &mut App, path: &str, of: Option<String>) {
        let (tx, rx) = mpsc::channel();
        let wake = a.wake.clone();
        let p = std::path::PathBuf::from(path);
        std::thread::spawn(move || {
            let _ = tx.send(load(&p));
            wake();
        });
        self.door = Some(rx);
        self.file = Some(of.unwrap_or_else(|| path.to_string()));
    }
    fn choose(a: &mut App) {
        let files = a.os.choose("Choose a model", false, &[("Models", crate::blender::MODELS)], false, None);
        if let Some(f) = files.into_iter().next() {
            a.with_view::<ModelPage, _>(|p, a| p.take(a, &f));
        }
    }
}

impl View for ModelPage {
    fn name(&self) -> &'static str {
        "model"
    }
    fn state(&self) -> String {
        match &self.model {
            Some(m) => format!("{} triangles, round {:.2}, up {:.2}, look {}", m.tris.len(), self.eye.round, self.eye.up, self.look),
            None if self.door.is_some() => "reading".into(),
            None => "no model".into(),
        }
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Choose"), (Cap::Back, "Back")]
    }
    fn dropped(&mut self, a: &mut App, paths: &[String]) -> bool {
        if let Some(p) = paths.first() {
            self.take(a, p);
        }
        true
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.eye.far = (self.eye.far * (1.0 + dy * 0.1)).within(1.4, 12.0);
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        if let Some(d) = &self.door {
            match d.try_recv() {
                Ok(Ok(m)) => {
                    self.model = Some(std::sync::Arc::new(m));
                    self.door = None;
                    (self.pic, self.next) = (None, None);
                    self.eye = Eye::default();
                }
                Ok(Err(e)) => {
                    self.door = None;
                    a.toasts.problem(e);
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.door = None;
                    a.toasts.problem("That model couldn't be read.");
                }
                Err(mpsc::TryRecvError::Empty) => a.ui.wake_at(a.t + 0.1),
            }
        }
        let name = self.file.as_deref().map(|f| last(&f.replace('\\', "/")).to_string()).unwrap_or_default();
        let count = self.model.as_ref().map(|m| format!("{name}   {}", amount(m.tris.len(), "triangle"))).unwrap_or(name);
        let y = a.page_head("Model viewer", &count, vec![(Some("folder"), "Choose a file".into(), act(ModelPage::choose))]);
        a.ui.fallback = id(("page button", 0));
        let busy = a.blender_job().filter(|j| j.kind == Kind::Export && j.end.is_none());
        let Some(model) = self.model.clone() else {
            let said = if busy.is_some() {
                "Blender is opening it…"
            } else if self.door.is_some() {
                "Reading it…"
            } else {
                "Choose a .glb, .obj, .stl, .blend or .fbx, or drop it here. Drag to turn it, scroll to come closer."
            };
            a.g.text(said, edge, y + 8.0 * u, font(a.m(15.0, 20.0)).lines(3), (w - edge * 2.0).min(900.0 * u), QUIET);
            a.draw_hints(&self.hints(a));
            return;
        };
        a.ui.row = 3;
        let mut chips: Vec<Choice> = [(Look::Colours, "Colours"), (Look::Clay, "Clay"), (Look::Wires, "Wires")]
            .iter()
            .enumerate()
            .map(|(i, x)| (None, x.1.to_string(), i as u8 == self.look, Act::Tell(i as u32)))
            .collect();
        chips.push((Some("rotate-cw"), "Turn by itself".into(), self.spin, Act::Tell(3)));
        chips.push((Some("play"), "Make a turntable film".into(), false, Act::Tell(4)));
        let top = y + a.choices("model look", edge, y, w - edge * 2.0, &chips) + 12.0 * u;
        let canvas = r(edge, top, w - edge * 2.0, (h - 70.0 * u - top).max(120.0 * u));
        self.canvas = (canvas.x, canvas.y, canvas.w, canvas.h);
        a.ui.row = 4;
        let key = id("model canvas");
        a.ui.put(&a.g, key, canvas, Act::None);
        a.ring(key, canvas, 18.0 * u);
        if self.spin {
            self.eye.round += (a.t - self.spun).within(0.0, 0.05) as f32 * 0.6;
            a.ui.moving = true;
        }
        self.spun = a.t;
        // Drawn again only when something about the view changed: coarse while it moves, fine once it rests.
        if self.was.0 != self.eye {
            self.was = (self.eye, a.t);
        }
        let moving = self.held.is_some() || self.spin || (self.pic.is_some() && a.t - self.was.1 < 0.2);
        if moving && !self.spin {
            a.ui.wake_at(self.was.1 + 0.21);
        }
        let scale = a.px().recip().within(1.0, 2.0);
        let (pw, ph) = ((canvas.w * scale) as u32, (canvas.h * scale) as u32);
        let (dw, dh) = if moving { (pw / 2, ph / 2) } else { (pw, ph) };
        let want = (self.eye, self.look, dw.max(16), dh.max(16), !moving);
        if let Some((of, door)) = &self.next
            && let Ok(px) = door.try_recv()
        {
            self.pic = crate::pics::bare(&a.g, &px).map(|p| (p, *of));
            self.next = None;
        }
        if self.next.is_none() && self.pic.as_ref().is_none_or(|p| p.1 != want) {
            let look = [Look::Colours, Look::Clay, Look::Wires][self.look.min(2) as usize];
            let work = move || render(&model, want.0, look, want.2, want.3, want.4);
            if a.testing {
                self.pic = crate::pics::bare(&a.g, &work()).map(|p| (p, want));
            } else {
                let ((tell, door), wake) = (mpsc::channel(), a.wake.clone());
                std::thread::spawn(move || {
                    let _ = tell.send(work());
                    wake();
                });
                self.next = Some((want, door));
            }
        }
        a.g.block(canvas, 18.0 * u, white(0.05));
        if let Some(p) = &self.pic {
            a.g.whole(&p.0, canvas, 1.0, (0.5, 0.5));
        }
        a.draw_hints(&self.hints(a));
    }
    fn press(&mut self, a: &mut App, n: u32) {
        match n {
            0..=2 => self.look = n as u8,
            3 => self.spin = !self.spin,
            _ => {
                if let Some(f) = self.file.clone()
                    && a.blender_start(Kind::Turntable, &f)
                {
                    a.toasts.with("rotate-cw", "Blender is making the film. It will be next to the model.", Act::None);
                }
            }
        }
    }
    fn mouse_passes(&self) -> bool {
        false
    }
    fn mouse(&mut self, a: &mut App, m: Mouse) -> bool {
        let (x0, y0, cw, ch) = self.canvas;
        match m {
            Mouse::Down(x, y) if self.model.is_some() && x >= x0 && x < x0 + cw && y >= y0 && y < y0 + ch => {
                self.held = Some((x, y));
                a.ui.set(id("model canvas"));
                true
            }
            Mouse::Move(x, y) if self.held.is_some() => {
                let (px, py) = self.held.unwrap_or((x, y));
                let k = 3.2 / cw.min(ch).max(1.0);
                self.eye.round += (x - px) * k;
                self.eye.up = (self.eye.up + (y - py) * k).within(-1.45, 1.45);
                self.held = Some((x, y));
                true
            }
            Mouse::Up(..) if self.held.is_some() => {
                self.held = None;
                true
            }
            _ => false,
        }
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        if self.model.is_none() || !a.ui.is(id("model canvas")) {
            return false;
        }
        match p.key {
            Key::Left => self.eye.round -= 0.15,
            Key::Right => self.eye.round += 0.15,
            Key::Up if self.eye.up > -1.4 => self.eye.up -= 0.15,
            Key::Down if self.eye.up < 1.4 => self.eye.up += 0.15,
            Key::Enter => self.spin = !self.spin,
            Key::Char('+' | '=') => self.eye.far = (self.eye.far * 0.88).within(1.4, 12.0),
            Key::Char('-') => self.eye.far = (self.eye.far * 1.13).within(1.4, 12.0),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const CUBE: &str = "v -1 -1 -1\nv 1 -1 -1\nv 1 1 -1\nv -1 1 -1\nv -1 -1 1\nv 1 -1 1\nv 1 1 1\nv -1 1 1\n\
        f 1 4 3 2\nf 5 6 7 8\nf 1 2 6 5\nf 2 3 7 6\nf 3 4 8 7\nf 4 1 5 8\n";
    #[test]
    fn a_cube_is_read_and_drawn() {
        let m = obj(CUBE, &|_| None).unwrap().finish().unwrap();
        assert_eq!((m.points.len(), m.tris.len()), (8, 12));
        let px = render(&m, Eye { round: 0.0, up: 0.0, far: 3.6 }, Look::Colours, 64, 64, true);
        // Solid in the middle, nothing in the corner.
        assert_eq!(px.px[(32 * 64 + 32) * 4 + 3], 255);
        assert_eq!(px.px[3], 0);
    }
    #[test]
    fn broken_files_are_refused_not_trusted() {
        assert!(gltf(b"glTF\x02\0\0\0\xff\xff\xff\xff\xff\xff\xff\x7fJSON", &|_| None).is_err());
        assert!(obj("f 9 9 9\nv 0 0 0", &|_| None).unwrap().finish().is_err());
        assert!(stl(b"solid x\nendsolid x\n").unwrap().finish().is_err());
        assert_eq!(unbase64("aGVsbG8=").unwrap(), b"hello");
    }
}
