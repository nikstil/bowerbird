//! Sizes and shapes: "A4 in px", "3 cm in inch", "16:9 1280", "golden 960", "scale 16 1.25", "#ff8800".
use super::sums::{copied, number, shown};
use crate::base::Within;
use crate::colours::{Rgb, contrast, hex, hsl, name, parse};

/// One answer: what it says, what that means, and what you get when you copy it.
#[derive(Clone, Debug, PartialEq)]
pub struct Answer {
    pub value: String,
    pub about: String,
    pub copy: String,
    pub icon: &'static str,
    pub colour: Option<Rgb>,
}
impl Answer {
    fn new(value: impl Into<String>, about: impl Into<String>, icon: &'static str) -> Answer {
        let value = value.into();
        Answer { copy: value.replace('\u{202f}', ""), value, about: about.into(), icon, colour: None }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Length,
    Weight,
    Heat,
    Data,
    Time,
    Speed,
    Angle,
    Volume,
}
/// Its names, what it's called in an answer, and how much it is of the first one of its kind: metres, kilos, bytes, seconds, metres a
/// second, degrees and litres.
struct Unit {
    names: &'static [&'static str],
    shown: &'static str,
    kind: Kind,
    size: f64,
}
const fn unit(names: &'static [&'static str], shown: &'static str, kind: Kind, size: f64) -> Unit {
    Unit { names, shown, kind, size }
}
const INCH: f64 = 0.0254;
static UNITS: [Unit; 47] = [
    unit(&["px", "pixel", "pixels"], "px", Kind::Length, INCH / 96.0),
    unit(&["pt", "point", "points"], "pt", Kind::Length, INCH / 72.0),
    unit(&["pc", "pica", "picas"], "pc", Kind::Length, INCH / 6.0),
    unit(&["rem", "em"], "rem", Kind::Length, INCH / 6.0),
    unit(&["mm", "millimetre", "millimetres", "millimeter", "millimeters"], "mm", Kind::Length, 0.001),
    unit(&["cm", "centimetre", "centimetres", "centimeter", "centimeters"], "cm", Kind::Length, 0.01),
    unit(&["m", "metre", "metres", "meter", "meters"], "m", Kind::Length, 1.0),
    unit(&["km", "kilometre", "kilometres", "kilometer", "kilometers"], "km", Kind::Length, 1000.0),
    unit(&["in", "inch", "inches", "\"", "″"], "in", Kind::Length, INCH),
    unit(&["ft", "foot", "feet", "'", "′"], "ft", Kind::Length, 0.3048),
    unit(&["yd", "yard", "yards"], "yd", Kind::Length, 0.9144),
    unit(&["mi", "mile", "miles"], "mi", Kind::Length, 1609.344),
    unit(&["kg", "kilo", "kilos", "kilogram", "kilograms"], "kg", Kind::Weight, 1.0),
    unit(&["g", "gram", "grams"], "g", Kind::Weight, 0.001),
    unit(&["mg"], "mg", Kind::Weight, 1e-6),
    unit(&["lb", "lbs", "pound", "pounds"], "lb", Kind::Weight, 0.45359237),
    unit(&["oz", "ounce", "ounces"], "oz", Kind::Weight, 0.028349523125),
    unit(&["t", "ton", "tons", "tonne", "tonnes"], "t", Kind::Weight, 1000.0),
    unit(&["c", "°c", "celsius"], "°C", Kind::Heat, 1.0),
    unit(&["f", "°f", "fahrenheit"], "°F", Kind::Heat, 2.0),
    unit(&["k", "kelvin"], "K", Kind::Heat, 3.0),
    unit(&["b", "byte", "bytes"], "bytes", Kind::Data, 1.0),
    unit(&["kb"], "KB", Kind::Data, 1024.0),
    unit(&["mb"], "MB", Kind::Data, 1048576.0),
    unit(&["gb"], "GB", Kind::Data, 1073741824.0),
    unit(&["tb"], "TB", Kind::Data, 1099511627776.0),
    unit(&["ms"], "ms", Kind::Time, 0.001),
    unit(&["s", "sec", "secs", "second", "seconds"], "s", Kind::Time, 1.0),
    unit(&["min", "mins", "minute", "minutes"], "min", Kind::Time, 60.0),
    unit(&["h", "hr", "hrs", "hour", "hours"], "h", Kind::Time, 3600.0),
    unit(&["day", "days"], "days", Kind::Time, 86400.0),
    unit(&["week", "weeks"], "weeks", Kind::Time, 604800.0),
    unit(&["m/s"], "m/s", Kind::Speed, 1.0),
    unit(&["km/h", "kmh", "kph"], "km/h", Kind::Speed, 1.0 / 3.6),
    unit(&["mph"], "mph", Kind::Speed, 0.44704),
    unit(&["kn", "knot", "knots"], "kn", Kind::Speed, 0.514444),
    unit(&["°", "deg", "degree", "degrees"], "°", Kind::Angle, 1.0),
    unit(&["rad", "radian", "radians"], "rad", Kind::Angle, 57.29577951308232),
    unit(&["turn", "turns"], "turns", Kind::Angle, 360.0),
    unit(&["l", "litre", "litres", "liter", "liters"], "l", Kind::Volume, 1.0),
    unit(&["ml"], "ml", Kind::Volume, 0.001),
    unit(&["cl"], "cl", Kind::Volume, 0.01),
    unit(&["dl"], "dl", Kind::Volume, 0.1),
    unit(&["cup", "cups"], "cups", Kind::Volume, 0.24),
    unit(&["tbsp", "tablespoon", "tablespoons"], "tbsp", Kind::Volume, 0.0147867648),
    unit(&["tsp", "teaspoon", "teaspoons"], "tsp", Kind::Volume, 0.00492892159),
    unit(&["gal", "gallon", "gallons"], "gal", Kind::Volume, 3.785411784),
];
fn unit_of(s: &str) -> Option<&'static Unit> {
    let s = s.trim().to_lowercase();
    UNITS.iter().find(|u| u.names.contains(&s.as_str()))
}
fn heat(v: f64, from: f64, to: f64) -> f64 {
    let c = match from as u8 {
        1 => v,
        2 => (v - 32.0) / 1.8,
        _ => v - 273.15,
    };
    match to as u8 {
        1 => c,
        2 => c * 1.8 + 32.0,
        _ => c + 273.15,
    }
}
/// Turns so much of one unit into another. `ppi`: how many pixels go into an inch.
fn turned(v: f64, from: &Unit, to: &Unit, ppi: f64) -> f64 {
    if from.kind == Kind::Heat {
        return heat(v, from.size, to.size);
    }
    let size = |u: &Unit| if u.shown == "px" { INCH / ppi } else { u.size };
    v * size(from) / size(to)
}
/// Two digits behind the point are enough for a size, and more only for something tiny.
fn tidy(v: f64) -> f64 {
    let k = if v.abs() >= 1.0 || v == 0.0 { 100.0 } else { 10f64.powi(2 - v.abs().log10().floor() as i32) };
    (v * k).round() / k
}

/// Paper in millimetres.
const PAPER: [(&str, f64, f64); 37] = [
    ("a0", 841.0, 1189.0),
    ("a1", 594.0, 841.0),
    ("a2", 420.0, 594.0),
    ("a3", 297.0, 420.0),
    ("a4", 210.0, 297.0),
    ("a5", 148.0, 210.0),
    ("a6", 105.0, 148.0),
    ("a7", 74.0, 105.0),
    ("a8", 52.0, 74.0),
    ("a9", 37.0, 52.0),
    ("a10", 26.0, 37.0),
    ("b0", 1000.0, 1414.0),
    ("b1", 707.0, 1000.0),
    ("b2", 500.0, 707.0),
    ("b3", 353.0, 500.0),
    ("b4", 250.0, 353.0),
    ("b5", 176.0, 250.0),
    ("b6", 125.0, 176.0),
    ("b7", 88.0, 125.0),
    ("b8", 62.0, 88.0),
    ("b9", 44.0, 62.0),
    ("b10", 31.0, 44.0),
    ("c3", 324.0, 458.0),
    ("c4", 229.0, 324.0),
    ("c5", 162.0, 229.0),
    ("c6", 114.0, 162.0),
    ("dl", 110.0, 220.0),
    ("sra3", 320.0, 450.0),
    ("sra4", 225.0, 320.0),
    ("letter", 215.9, 279.4),
    ("legal", 215.9, 355.6),
    ("tabloid", 279.4, 431.8),
    ("business card", 85.0, 55.0),
    ("postcard", 148.0, 105.0),
    ("passport photo", 35.0, 45.0),
    ("cd cover", 120.0, 120.0),
    ("vinyl", 315.0, 315.0),
];
/// Screens and the pictures that websites ask for, in pixels.
const SCREENS: [(&str, &str, u32, u32); 26] = [
    ("hd", "HD", 1280, 720),
    ("720p", "HD", 1280, 720),
    ("full hd", "Full HD", 1920, 1080),
    ("fhd", "Full HD", 1920, 1080),
    ("1080p", "Full HD", 1920, 1080),
    ("qhd", "QHD", 2560, 1440),
    ("1440p", "QHD", 2560, 1440),
    ("2k", "QHD", 2560, 1440),
    ("4k", "4K", 3840, 2160),
    ("uhd", "4K", 3840, 2160),
    ("8k", "8K", 7680, 4320),
    ("instagram post", "An Instagram post, 4:5", 1080, 1350),
    ("instagram square", "A square Instagram post", 1080, 1080),
    ("instagram story", "An Instagram story", 1080, 1920),
    ("instagram", "An Instagram post, 4:5", 1080, 1350),
    ("story", "A story", 1080, 1920),
    ("reel", "A reel", 1080, 1920),
    ("tiktok", "A TikTok video", 1080, 1920),
    ("youtube thumbnail", "A YouTube thumbnail", 1280, 720),
    ("thumbnail", "A YouTube thumbnail", 1280, 720),
    ("youtube banner", "A YouTube banner", 2560, 1440),
    ("behance cover", "A Behance cover", 808, 632),
    ("dribbble shot", "A Dribbble shot", 1600, 1200),
    ("linkedin banner", "A LinkedIn banner", 1584, 396),
    ("app icon", "An app icon", 1024, 1024),
    ("link preview", "The picture of a shared link", 1200, 630),
];

fn divisor(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { divisor(b, a % b) }
}
/// "16:9", or "1.85:1" if it isn't a simple shape.
pub fn shape(w: f64, h: f64) -> String {
    let r = w / h.max(1e-9);
    for (a, b) in [
        (1, 1),
        (16, 9),
        (9, 16),
        (4, 3),
        (3, 4),
        (3, 2),
        (2, 3),
        (16, 10),
        (10, 16),
        (4, 5),
        (5, 4),
        (21, 9),
        (2, 1),
        (1, 2),
        (5, 7),
        (7, 5),
    ] {
        if (r - a as f64 / b as f64).abs() < 0.0015 * r {
            return format!("{a}:{b}");
        }
    }
    let d = divisor(w.round() as u64, h.round() as u64).max(1);
    let (a, b) = (w.round() as u64 / d, h.round() as u64 / d);
    if a <= 32 && b <= 32 {
        format!("{a}:{b}")
    } else if r >= 1.0 {
        format!("{}:1", tidy(r))
    } else {
        format!("1:{}", tidy(1.0 / r))
    }
}

/// Splits off "at 300 dpi" at the end.
fn dots(t: &str) -> (String, Option<f64>) {
    for end in ["dpi", "ppi"] {
        if let Some(rest) = t.trim_end().strip_suffix(end) {
            let rest = rest.trim_end();
            let from = rest.rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + rest[i..].chars().next().map_or(1, char::len_utf8));
            if let Ok(n) = rest[from..].parse::<f64>()
                && n >= 1.0
            {
                let left = rest[..from].trim_end();
                let left = left.strip_suffix(" at").or_else(|| left.strip_suffix('@')).unwrap_or(left);
                return (left.trim_end_matches([',', ' ']).to_string(), Some(n));
            }
        }
    }
    (t.trim().to_string(), None)
}
/// "3 cm in inch" → "3 cm" and "inch"
fn into(t: &str) -> (&str, Option<&'static Unit>) {
    for word in [" in ", " to ", " as ", " into ", " = ", " > ", "→"] {
        if let Some((a, b)) = t.rsplit_once(word)
            && let Some(u) = unit_of(b)
        {
            return (a.trim(), Some(u));
        }
    }
    (t, None)
}
/// All numbers in a text, if there's nothing else in it but signs and spaces.
fn numbers(t: &str, comma: bool) -> Option<Vec<f64>> {
    let c: Vec<char> = t.chars().collect();
    let (mut out, mut i) = (vec![], 0);
    while i < c.len() {
        if c[i].is_ascii_digit() {
            let (n, to) = number(&c, i, comma)?;
            out.push(n);
            i = to;
        } else if c[i].is_whitespace() || matches!(c[i], ',' | ';' | '%' | '/' | '°' | '(' | ')') {
            i += 1;
        } else {
            return None;
        }
    }
    Some(out)
}
fn from_hsl(h: f64, s: f64, l: f64) -> Rgb {
    let (s, l) = (s / 100.0, l / 100.0);
    let much = s * l.min(1.0 - l);
    let part = |n: f64| {
        let k = (n + h / 30.0).rem_euclid(12.0);
        l - much * (k - 3.0).min(9.0 - k).within(-1.0, 1.0)
    };
    [part(0.0), part(8.0), part(4.0)].map(|v| (v * 255.0).round().within(0.0, 255.0) as u8)
}
/// A colour however it's written: #F80, ff8800, rgb(255 136 0), hsl 32 100 50.
pub fn colour(t: &str) -> Option<Rgb> {
    let t = t.trim().to_lowercase();
    let bare = t.trim_start_matches('#');
    if t.starts_with('#') && bare.len() == 3 && bare.is_ascii() {
        return parse(&bare.chars().flat_map(|c| [c, c]).collect::<String>());
    }
    if bare.len() == 6 && (t.starts_with('#') || bare.contains(|c: char| c.is_ascii_alphabetic())) {
        return parse(bare);
    }
    let of = |name: &str| t.strip_prefix(name).and_then(|r| numbers(r.trim_start_matches('a'), false)).filter(|l| l.len() >= 3);
    if let Some(l) = of("rgb") {
        return l[..3].iter().all(|v| *v <= 255.0).then(|| [l[0] as u8, l[1] as u8, l[2] as u8]);
    }
    if let Some(l) = of("hsl") {
        return (l[1] <= 100.0 && l[2] <= 100.0).then(|| from_hsl(l[0], l[1], l[2]));
    }
    let l = of("cmyk").filter(|l| l.len() == 4 && l.iter().all(|v| *v <= 100.0))?;
    let one = |i: usize| (255.0 * (1.0 - l[i] / 100.0) * (1.0 - l[3] / 100.0)).round() as u8;
    Some([one(0), one(1), one(2)])
}
/// How well one colour can be read on the other, in words.
pub fn reads(c: f32) -> &'static str {
    if c >= 7.0 {
        "Easy to read at any size"
    } else if c >= 4.5 {
        "Good for text"
    } else if c >= 3.0 {
        "Only for large text"
    } else {
        "Too weak for text"
    }
}

/// Everything there is to say about a size, a shape or a colour. Empty if it isn't one.
pub fn answers(text: &str, comma: bool) -> Vec<Answer> {
    let low = text.trim().to_lowercase();
    let say = |v: f64| shown(tidy(v), comma);
    let pair = |w: f64, h: f64, unit: &str| format!("{} × {} {unit}", say(w), say(h)).trim_end().to_string();

    // Colours.
    for word in [" on ", " vs ", " and "] {
        if let Some((a, b)) = low.split_once(word)
            && let (Some(a), Some(b)) = (colour(a), colour(b))
        {
            let c = contrast(a, b);
            return vec![Answer {
                colour: Some(a),
                ..Answer::new(
                    format!("{} : 1", say(c as f64)),
                    format!("{} on {}: {}", hex(a), hex(b), reads(c).to_lowercase()),
                    "contrast",
                )
            }];
        }
    }
    if let Some(c) = colour(&low) {
        let (h, s, l) = hsl(c);
        let of = |v: String, about: String| Answer { colour: Some(c), ..Answer::new(v, about, "palette") };
        let (w, k) = (contrast(c, [255, 255, 255]), contrast(c, [0, 0, 0]));
        let on = if w >= k { ("White", w) } else { ("Black", k) };
        return vec![
            of(hex(c), name(c)),
            of(format!("rgb({}, {}, {})", c[0], c[1], c[2]), "Red, green and blue".into()),
            of(format!("hsl({h}, {s}%, {l}%)"), "Hue, strength and lightness".into()),
            of(format!("{} text reads best on it", on.0), format!("{} : 1, {}", say(on.1 as f64), reads(on.1).to_lowercase())),
        ];
    }

    // "golden 960", "scale 16 1.25", "grid 1200 12 24"
    let words: Vec<&str> = low.split_whitespace().collect();
    let rest = words.get(1..).map(|w| w.join(" ")).unwrap_or_default();
    match (words.first().copied().unwrap_or(""), numbers(&rest, comma)) {
        ("golden", Some(l)) if l.len() == 1 && l[0] > 0.0 => {
            let (v, phi) = (l[0], 1.618_033_988_749_895);
            return vec![
                Answer::new(format!("{} + {}", say(v / phi), say(v - v / phi)), format!("{} cut at the golden section", say(v)), "ruler"),
                Answer::new(pair(v, v / phi, ""), "A golden rectangle this wide", "scaling"),
                Answer::new(pair(v, v * phi, ""), "And one that stands upright", "scaling"),
            ];
        }
        ("scale", Some(l)) if !l.is_empty() && l[0] > 0.0 && l.get(1).is_none_or(|k| *k > 1.0) => {
            let k = l.get(1).copied().unwrap_or(1.25);
            let n = l.get(2).copied().unwrap_or(6.0).within(2.0, 12.0) as i32;
            let sizes: Vec<String> = (0..n).map(|i| copied((l[0] * k.powi(i) * 100.0).round() / 100.0, comma)).collect();
            return vec![Answer::new(
                sizes.join("   "),
                format!("Text sizes from {}, each {} times the one before", say(l[0]), say(k)),
                "case-sensitive",
            )];
        }
        ("grid", Some(l)) if l.len() >= 2 && l[1] >= 1.0 && l[1] <= 64.0 => {
            let (gap, edge) = (l.get(2).copied().unwrap_or(0.0), l.get(3).copied().unwrap_or(0.0));
            let one = (l[0] - edge * 2.0 - gap * (l[1] - 1.0)) / l[1];
            if one > 0.0 {
                let mut about = format!("Each of {} columns in {}", say(l[1]), say(l[0]));
                if gap > 0.0 {
                    about += &format!(", {} between them", say(gap));
                }
                if edge > 0.0 {
                    about += &format!(", {} at the sides", say(edge));
                }
                return vec![Answer::new(say(one), about, "columns-3")];
            }
        }
        _ => {}
    }

    let (left, ppi) = dots(&low);
    let (left, to) = into(&left);
    let left = left.trim();

    // Paper and screens.
    let (sheet, bleed) = match left.split_once(" bleed").or_else(|| left.split_once(" with bleed")) {
        Some((a, b)) => (
            a.trim_end_matches(" with").trim(),
            Some(numbers(b.trim_end_matches("mm"), comma).and_then(|l| l.first().copied()).unwrap_or(3.0)),
        ),
        None => (left, None),
    };
    let (sheet, lying) = match sheet.strip_suffix(" landscape") {
        Some(s) => (s, true),
        None => (sheet, false),
    };
    if let Some(p) = PAPER.iter().find(|p| p.0 == sheet || sheet.strip_suffix(" paper") == Some(p.0)) {
        let more = bleed.unwrap_or(0.0) * 2.0;
        let (mut w, mut h) = (p.1 + more, p.2 + more);
        if lying {
            std::mem::swap(&mut w, &mut h);
        }
        let name = if p.0.len() <= 4 && p.0.ends_with(|c: char| c.is_ascii_digit()) || p.0 == "dl" {
            p.0.to_uppercase()
        } else {
            crate::base::capital(p.0)
        };
        let name = match bleed {
            Some(b) => format!("{name} with {} mm bleed", say(b)),
            None => name,
        };
        let px = |ppi: f64| {
            Answer::new(
                format!("{} × {} px", shown((w / 25.4 * ppi).round(), comma), shown((h / 25.4 * ppi).round(), comma)),
                format!(
                    "{name} at {} dpi{}",
                    say(ppi),
                    if ppi == 300.0 {
                        ", for print"
                    } else if ppi == 96.0 {
                        ", on a screen"
                    } else {
                        ""
                    }
                ),
                "scaling",
            )
        };
        if let Some(d) = ppi {
            return vec![px(d)];
        }
        let of = |u: &Unit| {
            let f = |v: f64| turned(v / 1000.0, &UNITS[6], u, 96.0);
            Answer::new(pair(f(w), f(h), u.shown), name.clone(), "file")
        };
        return match to {
            Some(u) if u.shown == "px" => [300.0, 150.0, 96.0, 72.0].map(px).to_vec(),
            Some(u) if u.kind == Kind::Length => vec![of(u)],
            Some(_) => vec![],
            None => vec![of(&UNITS[4]), px(300.0), px(96.0), of(&UNITS[1]), of(&UNITS[8])],
        };
    }
    if let Some(s) = SCREENS.iter().find(|s| s.0 == left) {
        return vec![Answer::new(
            format!("{} × {} px", s.2, s.3),
            format!("{}, {}", s.1, shape(s.2 as f64, s.3 as f64)).replace(", 4:5, 4:5", ", 4:5"),
            "monitor",
        )];
    }

    let c: Vec<char> = left.chars().collect();
    let Some((n, at)) = number(&c, if c.first() == Some(&'-') { 1 } else { 0 }, comma) else { return vec![] };
    let n = if c[0] == '-' { -n } else { n };
    let after: String = c[at..].iter().collect::<String>().trim().to_string();

    // 16:9 1280
    if let Some(r) = after.strip_prefix(':') {
        let r = r.trim_start();
        let rc: Vec<char> = r.chars().collect();
        if let Some((m, end)) = number(&rc, 0, comma)
            && n > 0.0
            && m > 0.0
        {
            let tail: String = rc[end..].iter().collect();
            let tail = tail.trim().trim_end_matches("px").trim_start_matches("at ").trim_start_matches("of ").trim().to_string();
            if let Some(l) = numbers(&tail, comma).filter(|l| l.len() == 1) {
                let v = l[0];
                let size = |w: f64, h: f64, about: String| Answer::new(format!("{} × {}", say(w), say(h)), about, "scaling");
                return vec![
                    size(v, (v * m / n).round(), format!("{}:{}, {} wide", say(n), say(m), say(v))),
                    size((v * n / m).round(), v, format!("{}:{}, {} high", say(n), say(m), say(v))),
                ];
            }
        }
        return vec![];
    }
    // 1920x1080, 1920x1080 to 800, 1920x1080 at 50%
    if let Some(r) = ["x", "×", "by ", "*"].iter().find_map(|s| after.strip_prefix(s)) {
        let rc: Vec<char> = r.trim_start().chars().collect();
        if let Some((m, end)) = number(&rc, 0, comma)
            && n > 0.0
            && m > 0.0
        {
            let tail: String = rc[end..].iter().collect::<String>().trim().trim_start_matches("px").trim().to_string();
            if n < 200.0 && m < 200.0 && tail.is_empty() {
                return vec![]; // that's a sum
            }
            let how = shape(n, m);
            if tail.is_empty() {
                let mega = n * m / 1e6;
                return vec![
                    Answer::new(
                        how.clone(),
                        format!(
                            "The shape of {}{}",
                            pair(n, m, ""),
                            if mega >= 0.1 { format!(", {} megapixels", say((mega * 100.0).round() / 100.0)) } else { String::new() }
                        ),
                        "scaling",
                    ),
                    Answer::new(pair((n / 2.0).round(), (m / 2.0).round(), ""), "Half of it", "scaling"),
                    Answer::new(pair(n * 2.0, m * 2.0, ""), "Twice as large", "scaling"),
                ];
            }
            let part = tail.ends_with('%');
            let v = tail.trim_start_matches("to ").trim_start_matches("at ").trim_end_matches("px").trim_end_matches("wide").trim();
            let high = v.ends_with("high");
            if let Some(v) = numbers(v.trim_end_matches("high").trim(), comma).filter(|l| l.len() == 1).map(|l| l[0]) {
                let k = if part {
                    v / 100.0
                } else if high {
                    v / m
                } else {
                    v / n
                };
                return vec![Answer::new(
                    pair((n * k).round(), (m * k).round(), ""),
                    format!("{} at {} %", pair(n, m, ""), say(k * 100.0)),
                    "scaling",
                )];
            }
        }
        return vec![];
    }
    // 5'11"
    if let Some(r) = after.strip_prefix('\'')
        && let Some(l) = numbers(r.trim_end_matches(['"', '\'']), comma).filter(|l| l.len() == 1)
    {
        let m = n * 0.3048 + l[0] * INCH;
        return vec![
            Answer::new(format!("{} cm", say(m * 100.0)), format!("{} feet and {} inches", say(n), say(l[0])), "ruler"),
            Answer::new(format!("{} m", say(m)), "In metres", "ruler"),
        ];
    }
    // 3 cm in inch
    let Some(from) = unit_of(&after) else { return vec![] };
    let ppi_ = ppi.unwrap_or(96.0);
    let of = |to: &Unit| {
        let v = tidy(turned(n, from, to, ppi_));
        let mut about = format!("{} {}", say(n), from.shown);
        if [from.shown, to.shown].contains(&"px") {
            about += &format!(", at {} px to an inch", say(ppi_));
        } else if [from.shown, to.shown].contains(&"rem") {
            about += ", when 1 rem is 16 px";
        }
        let gap = if to.shown == "°" { "" } else { " " };
        Answer {
            copy: copied(v, comma),
            ..Answer::new(
                format!("{}{gap}{}", shown(v, comma), to.shown),
                about,
                if from.kind == Kind::Time {
                    "clock"
                } else if from.kind == Kind::Data {
                    "hard-drive"
                } else if from.kind == Kind::Weight {
                    "scale"
                } else {
                    "ruler"
                },
            )
        }
    };
    if let Some(t) = to {
        return if t.kind == from.kind && !std::ptr::eq(t, from) { vec![of(t)] } else { vec![] };
    }
    let usual: &[&str] = match from.kind {
        Kind::Length if from.size < 0.03 && n.abs() * from.size < 3.0 => &["mm", "cm", "in", "px", "pt"],
        Kind::Length => &["m", "km", "cm", "ft", "mi"],
        Kind::Weight => &["kg", "g", "lb", "oz"],
        Kind::Heat => &["°C", "°F", "K"],
        Kind::Data => &["MB", "GB", "KB", "TB"],
        Kind::Time => &["min", "h", "s", "days"],
        Kind::Speed => &["km/h", "m/s", "mph"],
        Kind::Angle => &["°", "rad", "turns"],
        Kind::Volume => &["l", "ml", "cups", "tbsp"],
    };
    usual.iter().filter(|s| **s != from.shown).filter_map(|s| UNITS.iter().find(|u| u.shown == *s)).map(of).take(4).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn first(t: &str) -> String {
        answers(t, false).first().map_or("-".into(), |a| a.value.replace('\u{202f}', " "))
    }
    fn all(t: &str) -> String {
        answers(t, false).iter().map(|a| a.value.replace('\u{202f}', " ")).collect::<Vec<_>>().join(" | ")
    }
    #[test]
    fn units() {
        for (t, want) in [
            ("3 cm in inch", "1.18 in"),
            ("12 pt in px", "16 px"),
            ("1 in to mm", "25.4 mm"),
            ("100 px in cm at 300 dpi", "0.847 cm"),
            ("5 kg in lb", "11.02 lb"),
            ("20 c in f", "68 °F"),
            ("90 min in h", "1.5 h"),
            ("2 gb in mb", "2048 MB"),
            ("100 km/h in mph", "62.14 mph"),
            ("180 deg in rad", "3.14 rad"),
            ("5'11\"", "180.34 cm"),
            ("2 rem in px", "32 px"),
            ("-40 f in c", "-40 °C"),
            ("1500 m in km", "1.5 km"),
            ("3cm in in", "1.18 in"),
            ("0.5 mm in in", "0.0197 in"),
        ] {
            assert_eq!(first(t), want, "{t}");
        }
        assert_eq!(all("3 cm"), "30 mm | 1.18 in | 113.39 px | 85.04 pt");
        assert_eq!(answers("3 cm in inch", false)[0].copy, "1.18");
        assert_eq!(all("3 cm in kg"), "");
        assert_eq!(answers("3,5 cm in mm", true)[0].value, "35 mm");
    }
    #[test]
    fn paper_and_screens() {
        assert_eq!(all("A4"), "210 × 297 mm | 2480 × 3508 px | 794 × 1123 px | 595.28 × 841.89 pt | 8.27 × 11.69 in");
        assert_eq!(all("a4 in px"), "2480 × 3508 px | 1240 × 1754 px | 794 × 1123 px | 595 × 842 px");
        assert_eq!(first("a3 at 150 dpi"), "1754 × 2480 px");
        assert_eq!(first("a3 300dpi"), "3508 × 4961 px");
        assert_eq!(first("a4 with bleed"), "216 × 303 mm");
        assert_eq!(first("a4 landscape in cm"), "29.7 × 21 cm");
        assert_eq!(first("business card bleed 2"), "89 × 59 mm");
        assert_eq!(first("4k"), "3840 × 2160 px");
        assert_eq!(first("instagram story"), "1080 × 1920 px");
    }
    #[test]
    fn shapes() {
        assert_eq!(all("16:9 1280"), "1280 × 720 | 2276 × 1280");
        assert_eq!(first("1920x1080"), "16:9");
        assert_eq!(first("1920x1080 to 800"), "800 × 450");
        assert_eq!(first("1920 x 1080 at 50%"), "960 × 540");
        assert_eq!(first("1920x1080 to 540 high"), "960 × 540");
        assert_eq!(first("golden 960"), "593.31 + 366.69");
        assert_eq!(first("scale 16 1.25 5"), "16   20   25   31.25   39.06");
        assert_eq!(first("grid 1200 12 24"), "78");
        assert_eq!((shape(2480.0, 3508.0), shape(1000.0, 1000.0), shape(1999.0, 1001.0)), ("1:1.41".into(), "1:1".into(), "2:1".into()));
        assert_eq!(first("12x7"), "-");
    }
    #[test]
    fn colours() {
        assert_eq!(colour("#f80"), Some([255, 136, 0]));
        assert_eq!(colour("ff8800"), Some([255, 136, 0]));
        assert_eq!(colour("rgb(255, 136, 0)"), Some([255, 136, 0]));
        assert_eq!(colour("hsl(32, 100%, 50%)"), Some([255, 136, 0]));
        assert_eq!(colour("hsl 0 0 100"), Some([255, 255, 255]));
        assert_eq!(colour("hsl 210 50 40"), Some([51, 102, 153]));
        assert_eq!(colour("cmyk 0 0 0 100"), Some([0, 0, 0]));
        assert_eq!(first("#ff8800"), "#FF8800");
        assert_eq!(first("#fff on #000"), "21 : 1");
        for t in ["123456", "facade house", "#12", "rgb 300 0 0", "deco"] {
            assert_eq!(colour(t), None, "{t}");
        }
    }
    #[test]
    fn nothing_of_the_kind() {
        for t in ["", "frostgate", "tea 4 min", "12*7", "25", "in 3 days", "16:9", "3", "to", "a", "10 people"] {
            assert_eq!(all(t), "", "{t}");
        }
    }
}
