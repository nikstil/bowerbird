//! Sums as you'd type them: "12*7", "15% of 80", "200 + 10%", "sqrt 2 * 3", "3(4+1)".

use crate::base::Within;
#[derive(Clone, Debug, PartialEq)]
enum Part {
    Num(f64),
    /// + - * / ^ and m for "mod".
    Op(char),
    Open,
    Close,
    Between,
    Percent,
    /// "5!"
    Bang,
    Name(&'static str),
}

const FUNCTIONS: [&str; 13] = ["sqrt", "root", "sin", "cos", "tan", "abs", "round", "floor", "ceil", "ln", "log", "min", "max"];

/// Reads a number that starts at `at`. `comma`: "3,5" is three and a half here, otherwise the comma stands between thousands.
pub fn number(t: &[char], at: usize, comma: bool) -> Option<(f64, usize)> {
    let mut i = at;
    while i < t.len() && (t[i].is_ascii_digit() || matches!(t[i], '.' | ',') && t.get(i + 1).is_some_and(|c| c.is_ascii_digit())) {
        i += 1;
    }
    let s: String = t[at..i].iter().collect();
    if !s.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let (dots, commas) = (s.matches('.').count(), s.matches(',').count());
    let threes = |c: char| {
        s.split(c).skip(1).all(|p| p.len() == 3 || p.contains(['.', ',']))
            && !s.starts_with(c)
            && s.split(c).next().is_some_and(|p| p.len() < 4)
    };
    // The one that comes last, or only once, stands before the part behind the point.
    let point = match (dots, commas) {
        (0, 0) => None,
        (1, 0) => (!(comma && threes('.') && s.split('.').next() != Some("0"))).then_some('.'),
        (0, 1) => (comma || !threes(',') || s.starts_with("0,")).then_some(','),
        (_, 0) | (0, _) => None,
        _ => Some(if s.rfind('.') > s.rfind(',') { '.' } else { ',' }),
    };
    let clean: String = s.chars().filter(|c| c.is_ascii_digit() || Some(*c) == point).map(|c| if c == ',' { '.' } else { c }).collect();
    clean.parse().ok().map(|n| (n, i))
}

fn parts(text: &str, comma: bool) -> Option<Vec<Part>> {
    let t: Vec<char> = text.chars().collect();
    let mut out: Vec<Part> = vec![];
    let mut i = 0;
    while i < t.len() {
        let c = t[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c.is_ascii_digit()
            || matches!(c, '.' | ',')
                && t.get(i + 1).is_some_and(|c| c.is_ascii_digit())
                && !matches!(out.last(), Some(Part::Num(_) | Part::Close))
        {
            let (n, to) = number(&t, i, comma)?;
            out.push(Part::Num(n));
            i = to;
            continue;
        }
        i += 1;
        let part = match c {
            '+' => Part::Op('+'),
            '-' | '−' | '–' => Part::Op('-'),
            '*' if t.get(i) == Some(&'*') => {
                i += 1;
                Part::Op('^')
            }
            '*' | '×' | '·' => Part::Op('*'),
            '/' | '÷' | ':' => Part::Op('/'),
            '^' => Part::Op('^'),
            '²' | '³' => {
                out.push(Part::Op('^'));
                Part::Num(if c == '²' { 2.0 } else { 3.0 })
            }
            '(' | '[' => Part::Open,
            ')' | ']' => Part::Close,
            ',' | ';' => Part::Between,
            '%' => Part::Percent,
            '!' => Part::Bang,
            '√' => Part::Name("sqrt"),
            'π' => Part::Num(std::f64::consts::PI),
            c if c.is_alphabetic() => {
                let from = i - 1;
                while i < t.len() && t[i].is_alphabetic() {
                    i += 1;
                }
                let w: String = t[from..i].iter().collect::<String>().to_lowercase();
                match w.as_str() {
                    "x" | "times" | "of" => Part::Op('*'),
                    "plus" | "and" => Part::Op('+'),
                    "minus" => Part::Op('-'),
                    "over" => Part::Op('/'),
                    "divided" => {
                        let rest: String = t[i..].iter().collect();
                        i += rest.to_lowercase().strip_prefix(" by").map_or(0, |_| 3);
                        Part::Op('/')
                    }
                    "mod" => Part::Op('m'),
                    "percent" => Part::Percent,
                    "squared" => {
                        out.push(Part::Op('^'));
                        Part::Num(2.0)
                    }
                    "cubed" => {
                        out.push(Part::Op('^'));
                        Part::Num(3.0)
                    }
                    "half" => Part::Num(0.5),
                    "third" => Part::Num(1.0 / 3.0),
                    "quarter" => Part::Num(0.25),
                    "pi" => Part::Num(std::f64::consts::PI),
                    "phi" => Part::Num(1.618_033_988_749_895),
                    "e" => Part::Num(std::f64::consts::E),
                    "ans" => Part::Name("ans"),
                    w => Part::Name(FUNCTIONS.into_iter().find(|f| *f == w)?),
                }
            }
            _ => return None,
        };
        out.push(part);
    }
    Some(out)
}

struct Sum {
    l: Vec<Part>,
    at: usize,
    last: Option<f64>,
}

impl Sum {
    fn next(&self) -> Option<&Part> {
        self.l.get(self.at)
    }
    fn takes(&mut self, p: &Part) -> bool {
        let yes = self.next() == Some(p);
        self.at += yes as usize;
        yes
    }
    /// The value, and whether it was only "so many percent".
    fn all(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut part) = self.product()?;
        loop {
            let sign = match self.next() {
                Some(Part::Op('+')) => 1.0,
                Some(Part::Op('-')) => -1.0,
                _ => return Some((v, part)),
            };
            self.at += 1;
            let (w, percent) = self.product()?;
            // "200 + 10%" is ten percent more.
            v += sign * if percent && !part { v * w } else { w };
            part &= percent;
        }
    }
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut part) = self.signed()?;
        loop {
            let how = match self.next() {
                Some(Part::Op(c @ ('*' | '/' | 'm'))) => *c,
                // "2pi" and "3(4+1)"
                Some(Part::Open | Part::Name(_) | Part::Num(_))
                    if self.at > 0
                        && !matches!((&self.l[self.at - 1], self.next()), (Part::Num(_), Some(Part::Num(n))) if *n != std::f64::consts::PI && *n != std::f64::consts::E) =>
                {
                    self.at -= 1;
                    '*'
                }
                _ => return Some((v, part)),
            };
            self.at += 1;
            let (w, _) = self.signed()?;
            part = false;
            v = match how {
                '*' => v * w,
                '/' => v / w,
                _ => v.rem_euclid(w),
            };
        }
    }
    fn signed(&mut self) -> Option<(f64, bool)> {
        if self.takes(&Part::Op('-')) {
            return self.signed().map(|(v, p)| (-v, p));
        }
        if self.takes(&Part::Op('+')) {
            return self.signed();
        }
        self.power()
    }
    fn power(&mut self) -> Option<(f64, bool)> {
        let v = self.one()?;
        if self.takes(&Part::Percent) {
            return Some((v / 100.0, true));
        }
        if self.takes(&Part::Op('^')) {
            return self.signed().map(|(w, _)| (v.powf(w), false));
        }
        Some((v, false))
    }
    fn one(&mut self) -> Option<f64> {
        let p = self.next()?.clone();
        self.at += 1;
        let mut v = match p {
            Part::Num(n) => n,
            Part::Open => {
                let v = self.all()?.0;
                // A bracket at the very end may stay open while you're still typing.
                if !self.takes(&Part::Close) && self.next().is_some() {
                    return None;
                }
                v
            }
            Part::Name("ans") => self.last?,
            Part::Name(f @ ("min" | "max")) => {
                self.takes(&Part::Open);
                let mut v = self.all()?.0;
                while self.takes(&Part::Between) {
                    let w = self.all()?.0;
                    v = if f == "min" { v.min(w) } else { v.max(w) };
                }
                self.takes(&Part::Close);
                v
            }
            Part::Name(f) => {
                let v = self.power()?.0;
                match f {
                    "sqrt" | "root" => v.sqrt(),
                    "sin" => v.to_radians().sin(),
                    "cos" => v.to_radians().cos(),
                    "tan" => v.to_radians().tan(),
                    "abs" => v.abs(),
                    "round" => v.round(),
                    "floor" => v.floor(),
                    "ceil" => v.ceil(),
                    "ln" => v.ln(),
                    _ => v.log10(),
                }
            }
            _ => return None,
        };
        while self.takes(&Part::Bang) {
            if v < 0.0 || v > 170.0 || v.fract() != 0.0 {
                return None;
            }
            v = (1..=v as u64).map(|n| n as f64).product();
        }
        Some(v)
    }
}

/// What a sum comes to, or nothing if it isn't one. `last` is the answer before it: "ans" stands for it, and "* 2" goes on from it.
pub fn sum(text: &str, last: Option<f64>, comma: bool) -> Option<f64> {
    let text = text.trim();
    // Nobody types a sum this long, and thousands of brackets inside each other would stop the app.
    if text.len() > 300 {
        return None;
    }
    let asked = text.starts_with('=');
    let bare = text.trim_start_matches('=').trim_end_matches(['=', ' ', '?']).trim();
    // A date or a time isn't a sum.
    let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    if bare.split('-').count() == 3 && bare.split('-').all(digits)
        || bare.split('/').count() == 3 && bare.split('/').all(digits)
        || bare.contains(':')
    {
        return None;
    }
    let mut l = parts(bare, comma)?;
    if matches!(l.first(), Some(Part::Op(_)))
        && !(l.len() == 2 && last.is_none())
        && last.is_some()
        && !matches!(l.first(), Some(Part::Op('-')) if l.len() > 2)
    {
        l.insert(0, Part::Name("ans"));
    }
    let works = l.iter().any(|p| matches!(p, Part::Op(_) | Part::Name(_) | Part::Percent | Part::Bang))
        || l.iter().filter(|p| matches!(p, Part::Num(_) | Part::Open)).count() > 1;
    let constant = l.len() == 1 && ["pi", "phi", "π"].contains(&bare.to_lowercase().as_str());
    if l.is_empty() || !works && !asked && !constant || l.iter().all(|p| !matches!(p, Part::Num(_) | Part::Name("ans"))) {
        return None;
    }
    let mut s = Sum { l, at: 0, last };
    let v = s.all()?.0;
    (s.at == s.l.len() && v.is_finite()).then(|| if v.abs() < 1e-12 { 0.0 } else { v })
}

/// A number to copy: at most ten digits that count, and nothing between the thousands.
pub fn copied(v: f64, comma: bool) -> String {
    let whole = v.round();
    if v != 0.0 && !(1e-6..1e15).contains(&v.abs()) {
        return format!("{v:.6e}");
    }
    let mut s = if (v - whole).abs() < 1e-9 * v.abs().max(1.0) {
        format!("{whole:.0}")
    } else {
        let before = v.abs().log10().floor().max(0.0) as usize + 1;
        let t = format!("{v:.*}", 10usize.saturating_sub(before).within(2, 8));
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    };
    if s == "-0" {
        s = "0".into();
    }
    if comma { s.replace('.', ",") } else { s }
}
/// The same to look at: with a little room between the thousands.
pub fn shown(v: f64, comma: bool) -> String {
    let s = copied(v, comma);
    if s.contains('e') {
        let (a, b) = s.split_once('e').unwrap();
        return format!("{} × 10^{}", a.trim_end_matches('0').trim_end_matches('.'), b);
    }
    let end = s.find(['.', ',']).unwrap_or(s.len());
    let start = s.starts_with('-') as usize;
    if end - start < 5 {
        return s;
    }
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > start && i < end && (end - i) % 3 == 0 {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(t: &str) -> Option<String> {
        sum(t, Some(10.0), false).map(|v| copied(v, false))
    }
    #[test]
    fn everyday_sums() {
        for (t, want) in [
            ("12*7", "84"),
            ("12x7", "84"),
            ("12 × 7", "84"),
            ("15% of 80", "12"),
            ("200 + 10%", "220"),
            ("200 - 25%", "150"),
            ("80 * 15%", "12"),
            ("1/3", "0.33333333"),
            ("(3+4)*2", "14"),
            ("3(4+1)", "15"),
            ("2^10", "1024"),
            ("2**3", "8"),
            ("-2^2", "-4"),
            ("sqrt 2", "1.41421356"),
            ("sqrt(16)+1", "5"),
            ("√81", "9"),
            ("sin 30", "0.5"),
            ("2pi", "6.28318531"),
            ("5!", "120"),
            ("10 mod 3", "1"),
            ("1,234.5 + 1", "1235.5"),
            ("1,000 * 2", "2000"),
            ("half of 90", "45"),
            ("max(3; 9; 4)", "9"),
            ("9 squared", "81"),
            ("0.1+0.2", "0.3"),
            ("(2+3", "5"),
            ("=5", "5"),
            ("ans/4", "2.5"),
            ("* 3", "30"),
            ("+5", "15"),
            ("100 divided by 8", "12.5"),
            ("20% + 5%", "0.25"),
            ("1920/1080", "1.77777778"),
            ("7 + 3 =", "10"),
        ] {
            assert_eq!(s(t).as_deref(), Some(want), "{t}");
        }
    }
    #[test]
    fn not_a_sum() {
        for t in [
            "",
            "frostgate",
            "2026",
            "15 jan",
            "16:9",
            "2026-12-25",
            "25/12/2026",
            "a4",
            "3 cm",
            "tea 4 min",
            "e",
            "x",
            "harbour tower",
            "1+",
            "5 6",
            "1/0",
            "+",
            "%",
        ] {
            assert_eq!(s(t), None, "{t}");
        }
        assert_eq!(sum("+5", None, false), Some(5.0));
    }
    #[test]
    fn with_a_comma() {
        let c = |t: &str| sum(t, None, true).map(|v| copied(v, true));
        assert_eq!(c("3,5 + 2").as_deref(), Some("5,5"));
        assert_eq!(c("1.234,5 * 2").as_deref(), Some("2469"));
        assert_eq!(c("1.500 + 1").as_deref(), Some("1501"));
        assert_eq!(c("0.500 + 1").as_deref(), Some("1,5"));
        assert_eq!(c("3.5 + 2").as_deref(), Some("5,5"));
    }
    #[test]
    fn to_look_at() {
        assert_eq!(shown(1234567.0, false), "1\u{202f}234\u{202f}567");
        assert_eq!(shown(-1234.5, false), "-1234.5");
        assert_eq!(shown(12345.678, false), "12\u{202f}345.678");
        assert_eq!(shown(1e20, false), "1 × 10^20");
        assert_eq!(copied(0.1 + 0.2, false), "0.3");
    }
}
