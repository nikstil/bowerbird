//! Studio sums: the little calculations of print, type, screens and rendering.
use crate::{app::*, base::*, boxes::Form, gfx::*, pages::*, sounds::Sound, ui::*};

const PICK: u32 = 100;
const LESS: u32 = 200;
const MORE: u32 = 300;
const TYPE: u32 = 400;
const COPY: u32 = 500;

/// A number you set: its name, where it starts, the size of a step, and names if it's a choice.
pub struct In(pub &'static str, pub f64, pub f64, pub &'static [&'static str]);
pub struct Sum {
    pub name: &'static str,
    pub about: &'static str,
    pub inputs: &'static [In],
    pub run: fn(&[f64], i64) -> Vec<(String, String)>,
}
fn n(v: f64, places: usize) -> String {
    let s = format!("{v:.places$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}
fn row(a: impl Into<String>, b: impl Into<String>) -> (String, String) {
    (a.into(), b.into())
}
fn px(mm: f64, dpi: f64) -> f64 {
    (mm / 25.4 * dpi).round()
}
fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a.max(1) } else { gcd(b, a % b) }
}
const RATIOS: &[&str] = &["1.125", "1.2", "1.25", "1.333", "1.414", "1.5", "1.618"];
const UNITS: &[&str] = &["mm", "points", "pixels", "inches", "picas"];
const PAPERS: [(&str, f64, f64); 11] = [
    ("A0", 841.0, 1189.0),
    ("A1", 594.0, 841.0),
    ("A2", 420.0, 594.0),
    ("A3", 297.0, 420.0),
    ("A4", 210.0, 297.0),
    ("A5", 148.0, 210.0),
    ("A6", 105.0, 148.0),
    ("B2", 500.0, 707.0),
    ("B5", 176.0, 250.0),
    ("US Letter", 215.9, 279.4),
    ("US Tabloid", 279.4, 431.8),
];
pub const SUMS: &[Sum] = &[
    Sum {
        name: "Print size from pixels",
        about: "How big a picture prints.",
        inputs: &[In("Width in pixels", 3000.0, 100.0, &[]), In("Height in pixels", 2000.0, 100.0, &[])],
        run: |v, _| {
            [300.0, 240.0, 150.0]
                .iter()
                .map(|&d| {
                    row(
                        format!("At {d:.0} dpi"),
                        format!("{} × {} cm  ({} × {} in)", n(v[0] / d * 2.54, 1), n(v[1] / d * 2.54, 1), n(v[0] / d, 1), n(v[1] / d, 1)),
                    )
                })
                .collect()
        },
    },
    Sum {
        name: "Pixels for a print",
        about: "The canvas to make for a print.",
        inputs: &[
            In("Width in mm", 297.0, 5.0, &[]),
            In("Height in mm", 420.0, 5.0, &[]),
            In("Dots per inch", 300.0, 10.0, &[]),
            In("Bleed in mm", 3.0, 1.0, &[]),
        ],
        run: |v, _| {
            let (w, h) = (v[0] + 2.0 * v[3], v[1] + 2.0 * v[3]);
            vec![
                row("Canvas with bleed", format!("{} × {} px", px(w, v[2]), px(h, v[2]))),
                row("Without bleed", format!("{} × {} px", px(v[0], v[2]), px(v[1], v[2]))),
                row("Bleed on each side", format!("{} px", px(v[3], v[2]))),
            ]
        },
    },
    Sum {
        name: "Type scale maker",
        about: "Sizes that belong together.",
        inputs: &[In("Body size in px", 16.0, 1.0, &[]), In("Ratio", 2.0, 1.0, RATIOS)],
        run: |v, _| {
            let r: f64 = RATIOS[v[1] as usize % RATIOS.len()].parse().unwrap_or(1.25);
            [("Display", 4), ("Heading 1", 3), ("Heading 2", 2), ("Heading 3", 1), ("Body", 0), ("Small", -1), ("Caption", -2)]
                .iter()
                .map(|&(name, k)| row(name, format!("{} px", n(v[0] * r.powi(k), 1))))
                .collect()
        },
    },
    Sum {
        name: "Paper sizes",
        about: "Millimetres, inches and pixels.",
        inputs: &[In("Dots per inch", 300.0, 10.0, &[])],
        run: |v, _| {
            PAPERS
                .iter()
                .map(|p| {
                    row(
                        p.0,
                        format!(
                            "{} × {} mm   {} × {} in   {} × {} px",
                            n(p.1, 1),
                            n(p.2, 1),
                            n(p.1 / 25.4, 1),
                            n(p.2 / 25.4, 1),
                            px(p.1, v[0]),
                            px(p.2, v[0])
                        ),
                    )
                })
                .collect()
        },
    },
    Sum {
        name: "Bleed and safe area",
        about: "The three boxes of a print job.",
        inputs: &[
            In("Trim width in mm", 85.0, 1.0, &[]),
            In("Trim height in mm", 55.0, 1.0, &[]),
            In("Bleed in mm", 3.0, 0.5, &[]),
            In("Safe margin in mm", 4.0, 0.5, &[]),
        ],
        run: |v, _| {
            let safe = (v[0] - 2.0 * v[3], v[1] - 2.0 * v[3]);
            let safe =
                if safe.0 > 0.0 && safe.1 > 0.0 { format!("{} × {} mm", n(safe.0, 1), n(safe.1, 1)) } else { "No room left".into() };
            vec![
                row("Document (with bleed)", format!("{} × {} mm", n(v[0] + 2.0 * v[2], 1), n(v[1] + 2.0 * v[2], 1))),
                row("Trim (finished size)", format!("{} × {} mm", n(v[0], 1), n(v[1], 1))),
                row("Safe (keep words inside)", safe),
            ]
        },
    },
    Sum {
        name: "Aspect ratio finder",
        about: "The ratio, and other sizes with it.",
        inputs: &[In("Width", 1920.0, 10.0, &[]), In("Height", 1080.0, 10.0, &[])],
        run: |v, _| {
            let (w, h) = (v[0].max(1.0).round() as u64, v[1].max(1.0).round() as u64);
            let g = gcd(w, h);
            let r = v[0] / v[1].max(1.0);
            let mut out = vec![row("Ratio", format!("{} : {}", w / g, h / g)), row("As a number", n(r, 3))];
            for side in [1080.0, 2048.0, 3840.0] {
                out.push(row(format!("{side:.0} wide"), format!("{side:.0} × {}", (side / r).round())));
            }
            out
        },
    },
    Sum {
        name: "Line length check",
        about: "Characters per line, and whether that reads well.",
        inputs: &[In("Type size in points", 11.0, 0.5, &[]), In("Column width in mm", 90.0, 2.0, &[])],
        run: |v, _| {
            let chars = (v[1] / 25.4 * 72.0) / (v[0].max(1.0) * 0.48);
            let verdict = if chars < 40.0 {
                "Too short: lines break often"
            } else if chars > 80.0 {
                "Too long: the eye gets lost"
            } else {
                "Comfortable"
            };
            vec![
                row("Characters per line", format!("about {}", chars.round())),
                row("Verdict", verdict),
                row("For about 66 characters", format!("{} mm wide", n(66.0 * v[0] * 0.48 / 72.0 * 25.4, 0))),
            ]
        },
    },
    Sum {
        name: "Unit changer",
        about: "Points, picas, millimetres, inches and pixels.",
        inputs: &[In("Amount", 100.0, 1.0, &[]), In("Unit", 0.0, 1.0, UNITS), In("Dots per inch", 300.0, 10.0, &[])],
        run: |v, _| {
            let dpi = v[2].max(1.0);
            let inches = match v[1] as usize % 5 {
                0 => v[0] / 25.4,
                1 => v[0] / 72.0,
                2 => v[0] / dpi,
                3 => v[0],
                _ => v[0] / 6.0,
            };
            vec![
                row("Millimetres", n(inches * 25.4, 2)),
                row("Points", n(inches * 72.0, 2)),
                row("Pixels", n(inches * dpi, 0)),
                row("Inches", n(inches, 3)),
                row("Picas", n(inches * 6.0, 2)),
            ]
        },
    },
    Sum {
        name: "Column grid maker",
        about: "Column widths for a page or screen.",
        inputs: &[
            In("Page width", 1440.0, 10.0, &[]),
            In("Side margin", 80.0, 4.0, &[]),
            In("Columns", 12.0, 1.0, &[]),
            In("Gutter", 24.0, 4.0, &[]),
        ],
        run: |v, _| {
            let cols = v[2].max(1.0).round();
            let width = (v[0] - 2.0 * v[1] - (cols - 1.0) * v[3]) / cols;
            if width <= 0.0 {
                return vec![row("Each column", "No room: fewer columns, or smaller margins and gutters")];
            }
            let mut out = vec![row("Each column", n(width, 2)), row("Text area", n(v[0] - 2.0 * v[1], 1))];
            for span in [2.0, 3.0, 4.0, 6.0] {
                if span <= cols {
                    out.push(row(format!("{span:.0} columns wide"), n(span * width + (span - 1.0) * v[3], 1)));
                }
            }
            out
        },
    },
    Sum {
        name: "Book spine width",
        about: "How wide the spine of a book will be.",
        inputs: &[In("Pages", 120.0, 4.0, &[]), In("Paper weight in gsm", 100.0, 10.0, &[]), In("Cover thickness in mm", 0.3, 0.1, &[])],
        run: |v, _| {
            let w = v[0] / 2.0 * v[1] * 0.00125 + 2.0 * v[2];
            vec![
                row("Spine", format!("about {} mm", n(w, 1))),
                row("For a perfect-bound book", if w < 4.0 { "Too thin to print on" } else { "Wide enough for a title" }),
            ]
        },
    },
    Sum {
        name: "Lens field of view",
        about: "What a focal length sees.",
        inputs: &[
            In("Focal length in mm", 35.0, 1.0, &[]),
            In("Sensor width in mm", 36.0, 1.0, &[]),
            In("Distance in metres", 3.0, 0.25, &[]),
        ],
        run: |v, _| {
            let f = v[0].max(1.0);
            let wide = 2.0 * (v[1] / (2.0 * f)).atan();
            let tall = 2.0 * (v[1] * 2.0 / 3.0 / (2.0 * f)).atan();
            vec![
                row("Across", format!("{}°", n(wide.to_degrees(), 1))),
                row("Up and down (3:2)", format!("{}°", n(tall.to_degrees(), 1))),
                row("Seen at that distance", format!("{} × {} m", n(v[2] * v[1] / f, 2), n(v[2] * v[1] * 2.0 / 3.0 / f, 2))),
            ]
        },
    },
    Sum {
        name: "Render time budget",
        about: "What finishes by morning.",
        inputs: &[In("Frames", 250.0, 10.0, &[]), In("Seconds per frame", 45.0, 5.0, &[]), In("Frames per second", 24.0, 1.0, &[])],
        run: |v, now| {
            let secs = v[0].max(0.0) * v[1].max(0.0);
            let end = now + secs as i64;
            vec![
                row("Takes", format!("{} h {} min", (secs / 3600.0) as u64, (secs / 60.0) as u64 % 60)),
                row("Done at", format!("{}{}", clock(end), if secs > 86400.0 { " in a day or more" } else { "" })),
                row("Makes a film of", format!("{} s", n(v[0] / v[2].max(1.0), 1))),
                row("Frames in 8 hours", n((8.0 * 3600.0 / v[1].max(0.01)).floor(), 0)),
            ]
        },
    },
    Sum {
        name: "Human proportions",
        about: "Where the joints are on a figure.",
        inputs: &[In("Height in cm", 175.0, 1.0, &[]), In("Heads tall", 7.5, 0.25, &[])],
        run: |v, _| {
            let head = v[0] / v[1].max(4.0);
            let mut out = vec![row("One head", format!("{} cm", n(head, 1)))];
            for (name, at) in [
                ("Chin", 1.0),
                ("Nipples", 2.0),
                ("Navel and elbows", 3.0),
                ("Hips and wrists", 4.0),
                ("Mid thigh, fingertips", 5.0),
                ("Below the knees", 6.0),
                ("Soles", 7.5),
            ] {
                // Head and chest keep to the head's own size; the legs take what a taller figure adds.
                let heads = v[1].max(4.0);
                let down = if at <= 3.0 { at * head } else { 3.0 * head + (at - 3.0) / 4.5 * (heads - 3.0) * head };
                out.push(row(format!("{name}, from the top"), format!("{} cm", n(down, 1))));
            }
            out
        },
    },
];

pub struct SumsPage {
    on: usize,
    values: Vec<Vec<f64>>,
    shown: Vec<(String, String)>,
    body: Body,
}
impl SumsPage {
    pub fn new(which: Option<&str>) -> SumsPage {
        let on = which.and_then(|w| SUMS.iter().position(|s| s.name == w)).unwrap_or(0);
        SumsPage {
            on,
            values: SUMS.iter().map(|s| s.inputs.iter().map(|i| i.1).collect()).collect(),
            shown: vec![],
            body: Default::default(),
        }
    }
    fn value_said(&self, i: usize) -> String {
        let In(_, _, _, names) = &SUMS[self.on].inputs[i];
        let v = self.values[self.on][i];
        if names.is_empty() { n(v, 2) } else { names[v as usize % names.len()].to_string() }
    }
    fn step(&mut self, i: usize, by: f64) {
        let In(_, _, step, names) = &SUMS[self.on].inputs[i];
        let v = &mut self.values[self.on][i];
        if names.is_empty() {
            *v = ((*v + by * step) * 1000.0).round() / 1000.0;
            *v = v.max(0.0);
        } else {
            *v = (*v as i64 + by as i64).rem_euclid(names.len() as i64) as f64;
        }
    }
}
impl View for SumsPage {
    fn name(&self) -> &'static str {
        "sums"
    }
    fn any(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
    fn state(&self) -> String {
        format!("{}: {}", SUMS[self.on].name, self.shown.iter().map(|r| format!("{} = {}", r.0, r.1)).collect::<Vec<_>>().join("; "))
    }
    fn hints(&self, _a: &App) -> Vec<(Cap, &'static str)> {
        vec![(Cap::Open, "Type or copy"), (Cap::Back, "Back")]
    }
    fn wheel(&mut self, _a: &mut App, _dx: f32, dy: f32) {
        self.body.scroll.by(dy * 140.0);
    }
    fn key(&mut self, a: &mut App, p: Press) -> bool {
        page_key(a, &mut self.body, p)
    }
    fn draw(&mut self, a: &mut App) {
        let (u, w, h, edge) = (a.u, a.g.w, a.g.h, a.edge());
        let y = a.page_head("Studio sums", SUMS[self.on].about, vec![]);
        let names: Vec<String> = SUMS.iter().map(|s| s.name.to_string()).collect();
        let wide = w - edge * 2.0;
        let y = crate::lore::pages::chips(a, "sum", edge, y, wide, &names, self.on, PICK, 3);
        a.ui.fallback = id(("sum", self.on));
        let s = &SUMS[self.on];
        self.shown = (s.run)(&self.values[self.on], a.now);
        self.body.follow(a, h - y);
        let at = self.body.scroll.at;
        self.body.begin(a, y);
        let top = y - at;
        // What you set, on the left; what comes out, on the right.
        let left = (wide * 0.38).min(460.0 * u);
        let each = a.m(54.0, 70.0);
        for (i, In(label, _, _, _)) in s.inputs.iter().enumerate() {
            let cy = top + i as f32 * (each + 10.0 * u);
            a.g.block(r(edge, cy, left, each), 12.0 * u, white(0.05));
            a.g.text(label, edge + 14.0 * u, cy + 8.0 * u, font(a.m(12.0, 15.0)), left, QUIET);
            a.g.text(
                &self.value_said(i),
                edge + 14.0 * u,
                cy + each / 2.0 - 2.0 * u,
                font(a.m(18.0, 24.0)).bold().digits(),
                left * 0.6,
                white(0.98),
            );
            a.ui.row = 20 + i as u32;
            let size = each * 0.66;
            let minus = r(edge + left - size * 2.3, cy + (each - size) / 2.0, size, size);
            let plus = r(edge + left - size * 1.15, cy + (each - size) / 2.0, size, size);
            let typed = r(edge, cy, left - size * 2.5, each);
            let k = id(("sum value", i));
            a.ui.put(&a.g, k, typed, Act::Tell(TYPE + i as u32));
            self.body.at(k, cy - top, each);
            a.ring(k, typed, 12.0 * u);
            a.small(id(("sum less", i)), minus, "−", None, false, Act::Tell(LESS + i as u32));
            a.small(id(("sum more", i)), plus, "+", None, false, Act::Tell(MORE + i as u32));
        }
        let x = edge + left + 24.0 * u;
        let rw = wide - left - 24.0 * u;
        let line = a.m(40.0, 52.0);
        for (i, (name, value)) in self.shown.iter().enumerate() {
            let cy = top + i as f32 * (line + 6.0 * u);
            let row = r(x, cy, rw, line);
            let key = id(("sum row", i));
            a.ui.row = 40 + i as u32;
            a.ui.put(&a.g, key, row, Act::Tell(COPY + i as u32));
            self.body.at(key, cy - top, line + 6.0 * u);
            a.g.block(row, 10.0 * u, white(if a.ui.lit(key) { 0.12 } else { 0.05 }));
            let ty = cy + line / 2.0 - a.m(9.0, 12.0);
            a.g.text(name, x + 14.0 * u, ty, font(a.m(13.0, 17.0)), rw * 0.36, white(0.75));
            a.g.text(value, x + rw * 0.38, ty, font(a.m(14.5, 19.0)).weight(700).digits(), rw * 0.6, white(0.98));
            a.ring(key, row, 10.0 * u);
        }
        let all = (self.shown.len() as f32 * (line + 6.0 * u)).max(s.inputs.len() as f32 * (each + 10.0 * u));
        self.body.scroll.step(&mut a.ui, all + 40.0 * u - (h - y));
        self.body.end(a, &self.hints(a));
    }
    fn press(&mut self, a: &mut App, k: u32) {
        match k {
            k if k >= COPY => {
                if let Some(row) = self.shown.get((k - COPY) as usize) {
                    let v = row.1.clone();
                    a.copy_text(&v, "Copied.");
                    a.sound(Sound::Select);
                }
            }
            k if k >= TYPE => {
                let i = (k - TYPE) as usize;
                let label = SUMS[self.on].inputs[i].0;
                if !SUMS[self.on].inputs[i].3.is_empty() {
                    return self.step(i, 1.0);
                }
                let now = self.value_said(i);
                a.open(Form::new("sum number", label, "Use it").icon("calculator").fill(label, &now, 1).save(move |a, f| {
                    let v: f64 = f.text(0).trim().replace(',', ".").parse().map_err(|_| "Write a number.".to_string())?;
                    a.with_view::<SumsPage, _>(|p, _| p.values[p.on][i] = v.max(0.0));
                    Ok(())
                }));
            }
            k if k >= MORE => self.step((k - MORE) as usize, 1.0),
            k if k >= LESS => self.step((k - LESS) as usize, -1.0),
            k if k >= PICK => {
                self.on = (k - PICK) as usize;
                self.body = Default::default();
                a.sound(Sound::Tick);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(name: &str, v: &[f64]) -> Vec<(String, String)> {
        (SUMS.iter().find(|s| s.name == name).unwrap().run)(v, 0)
    }
    #[test]
    fn sums_come_out_right() {
        assert_eq!(run("Pixels for a print", &[210.0, 297.0, 300.0, 3.0])[0].1, "2551 × 3579 px");
        assert_eq!(run("Aspect ratio finder", &[1920.0, 1080.0])[0].1, "16 : 9");
        assert_eq!(run("Unit changer", &[25.4, 0.0, 300.0])[2].1, "300");
        assert_eq!(run("Column grid maker", &[1440.0, 80.0, 12.0, 24.0])[0].1, "84.67");
        // Every sum runs with its starting numbers, and with zeros.
        for s in SUMS {
            let start: Vec<f64> = s.inputs.iter().map(|i| i.1).collect();
            assert!(!(s.run)(&start, 100).is_empty(), "{}", s.name);
            assert!(!(s.run)(&vec![0.0; s.inputs.len()], 100).is_empty(), "{}", s.name);
        }
    }
}
