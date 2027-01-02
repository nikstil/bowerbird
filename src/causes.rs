//! Two more tabs of the world workshop: cause chains, where an event says what it happened because of, and canon, where you
//! mark what's settled and what's still a draft. Both are written into the notes as properties.
use crate::{app::*, base::Worked, boxes::Options, gfx::*, pages::Body, pages::Choice, sounds::Sound, ui::*, vault::*, worldly};
use std::{collections::BTreeSet, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub struct Happening {
    pub path: String,
    pub name: String,
    pub year: Option<i32>,
    /// The events it happened because of, by name.
    pub because: Vec<String>,
}

/// The names in "[[A]]; [[B|the war]]" or "A; B".
pub fn names_in(value: &str) -> Vec<String> {
    let bare = |s: &str| s.trim().trim_matches(['[', ']']).split(['|', '#']).next().unwrap_or("").trim().to_string();
    let mut out: Vec<String> = if value.contains("[[") {
        value.split("[[").skip(1).filter_map(|p| p.split_once("]]")).map(|p| bare(p.0)).collect()
    } else {
        value.split(';').map(bare).collect()
    };
    out.retain(|n| !n.is_empty());
    out
}

pub fn events(v: &Vault) -> Vec<Happening> {
    let mut all: Vec<Happening> = worldly::of_kind(v, "event", "Events")
        .into_iter()
        .filter_map(|p| {
            let n = v.note(&p)?;
            let because =
                n.props.iter().filter(|x| x.0.eq_ignore_ascii_case("because")).flat_map(|x| x.1.iter()).flat_map(|x| names_in(x)).collect();
            Some(Happening { name: stem(&p).to_string(), year: n.prop("when").and_then(worldly::year_of), because, path: p })
        })
        .collect();
    all.sort_by(|a, b| a.year.unwrap_or(i32::MAX).cmp(&b.year.unwrap_or(i32::MAX)).then(a.name.cmp(&b.name)));
    all
}

fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
/// What an event led to.
pub fn effects<'a>(all: &'a [Happening], name: &str) -> Vec<&'a Happening> {
    all.iter().filter(|e| e.because.iter().any(|b| same(b, name))).collect()
}
/// Everything that came before it along the chain, each once, nearest first.
pub fn roots(all: &[Happening], name: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut seen = BTreeSet::from([name.to_lowercase()]);
    let mut waiting = vec![name.to_string()];
    let mut i = 0;
    while let Some(now) = waiting.get(i).cloned() {
        i += 1;
        for b in all.iter().filter(|e| same(&e.name, &now)).flat_map(|e| e.because.iter()) {
            if seen.insert(b.to_lowercase()) {
                out.push(b.clone());
                waiting.push(b.clone());
            }
        }
    }
    out
}
/// Whether making `cause` a cause of `name` would go round in a circle.
pub fn circles(all: &[Happening], name: &str, cause: &str) -> bool {
    same(name, cause) || roots(all, cause).iter().any(|r| same(r, name))
}
/// A cause that comes after what it caused.
pub fn out_of_order(all: &[Happening], e: &Happening) -> Vec<String> {
    let Some(year) = e.year else { return vec![] };
    e.because.iter().filter(|b| all.iter().any(|x| same(&x.name, b) && x.year.is_some_and(|y| y > year))).cloned().collect()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Unmarked,
    Settled,
    Draft,
}
pub fn state_of(value: Option<&str>) -> State {
    match value.map(|v| v.trim().to_lowercase()).as_deref() {
        Some("yes" | "canon" | "settled" | "true") => State::Settled,
        Some("draft" | "no" | "false") => State::Draft,
        _ => State::Unmarked,
    }
}
/// The world's own notes, without its index and lists.
pub fn entries(v: &Vault) -> Rc<Vec<(String, State)>> {
    thread_local!(static KEPT: Worked<u64, Vec<(String, State)>> = const { Worked::new() });
    KEPT.with(|k| {
        k.get(v.rev, || {
            let mut all: Vec<(String, State)> = v
                .notes_in("World")
                .into_iter()
                .filter(|p| {
                    !p.ends_with("/World.md") && *p != "World.md" && !p.starts_with("World/Lore/") && !p.ends_with("Story so far.md")
                })
                .filter_map(|p| v.note(&p).map(|n| (p.clone(), state_of(n.prop("canon")))))
                .collect();
            all.sort_by_cached_key(|x| stem(&x.0).to_lowercase());
            all
        })
    })
}

pub const PICK: u32 = 1_000_000;
pub const MARK: u32 = 2_000_000;
pub const FILTER: u32 = 3_000_000;

fn write_causes(a: &mut App, path: &str, causes: &[String]) {
    let value = causes.iter().map(|c| format!("[[{c}]]")).collect::<Vec<_>>().join("; ");
    let value = (!value.is_empty()).then_some(value);
    if !a.change(path, "The causes are as they were.", |t| Some(with_prop(t, "because", value.as_deref()))) {
        a.toasts.problem("The note couldn't be changed.");
    }
}

/// What can be done with an event.
pub fn choose(a: &mut App, n: usize) {
    let all = events(&a.v);
    let Some(e) = all.get(n).cloned() else { return };
    let at = a.ui.spot(a.ui.focus).map_or(r(a.g.w / 2.0, a.g.h / 3.0, 1.0, 1.0), |s| s.r);
    let mut o = Options::new(&e.name, at);
    let path = e.path.clone();
    o.add("notebook-pen", "Open its note", move |a| a.open_note(&path, None));
    for c in &e.because {
        let (path, rest, c) = (e.path.clone(), e.because.clone(), c.clone());
        o.add("x", &format!("Not because of {c}"), move |a| {
            let left: Vec<String> = rest.iter().filter(|x| !same(x, &c)).cloned().collect();
            write_causes(a, &path, &left);
        });
    }
    // Earlier events first, then the rest.
    let mut others: Vec<&Happening> = all
        .iter()
        .filter(|x| !circles(&all, &e.name, &x.name) && !e.because.iter().any(|b| same(b, &x.name)))
        .filter(|x| !matches!((x.year, e.year), (Some(y), Some(mine)) if y > mine))
        .collect();
    others.sort_by_key(|x| match (x.year, e.year) {
        (Some(y), Some(mine)) if y <= mine => (0, i64::from(mine - y)),
        _ => (1, 0),
    });
    for x in others.into_iter().take(30) {
        let (path, now, c) = (e.path.clone(), e.because.clone(), x.name.clone());
        let label = match x.year {
            Some(y) => format!("Because of {} ({y})", x.name),
            None => format!("Because of {}", x.name),
        };
        o.add("plus", &label, move |a| {
            let more: Vec<String> = now.iter().cloned().chain([c.clone()]).collect();
            write_causes(a, &path, &more);
            a.sound(Sound::Tick);
        });
    }
    a.open(o);
}

/// Turns a note's mark: unmarked, settled, draft.
pub fn mark(a: &mut App, n: usize, filter: usize) {
    let list = shown(&a.v, filter);
    let Some((path, state)) = list.get(n).cloned() else { return };
    let value = match state {
        State::Unmarked => Some("yes"),
        State::Settled => Some("draft"),
        State::Draft => None,
    };
    if a.change(&path, "The mark is as it was.", |t| Some(with_prop(t, "canon", value))) {
        a.sound(if value == Some("yes") { Sound::Tick } else { Sound::Untick });
    } else {
        a.toasts.problem("The note couldn't be changed.");
    }
}
fn shown(v: &Vault, filter: usize) -> Rc<Vec<(String, State)>> {
    if filter == 0 {
        return entries(v);
    }
    thread_local!(static KEPT: Worked<(u64, usize), Vec<(String, State)>> = const { Worked::new() });
    KEPT.with(|k| {
        k.get((v.rev, filter), || {
            let want = [State::Settled, State::Draft, State::Unmarked][filter.min(3) - 1];
            entries(v).iter().filter(|x| x.1 == want).cloned().collect()
        })
    })
}

/// An event with its lines: what led to it, what it led to, and years that don't fit.
struct Told {
    event: Happening,
    lines: [String; 3],
}
/// Worked out once for each change to the notes: following every chain takes a while in a big world.
fn told(v: &Vault) -> Rc<Vec<Told>> {
    thread_local!(static KEPT: Worked<u64, Vec<Told>> = const { Worked::new() });
    KEPT.with(|k| {
        k.get(v.rev, || {
            let all = events(v);
            all.iter()
                .map(|e| {
                    let because = if e.because.is_empty() { String::new() } else { format!("Because of: {}", e.because.join(", ")) };
                    let led: Vec<&str> = effects(&all, &e.name).iter().map(|x| x.name.as_str()).collect();
                    let led = if led.is_empty() { String::new() } else { format!("Led to: {}", led.join(", ")) };
                    let wrong = out_of_order(&all, e);
                    let wrong =
                        if wrong.is_empty() { String::new() } else { format!("Check the years: {} comes after it.", wrong.join(", ")) };
                    Told { event: e.clone(), lines: [because, led, wrong] }
                })
                .collect()
        })
    })
}
/// How tall each event's card is at this width. Laying out hundreds of lines every frame is too much, so it's done once.
fn heights(a: &mut App, all: &[Told], inner: f32, small: Type) -> Rc<Vec<f32>> {
    type Kept = Option<(u64, u32, u32, usize, Rc<Vec<f32>>)>;
    thread_local!(static KEPT: std::cell::RefCell<Kept> = const { std::cell::RefCell::new(None) });
    let key = (a.v.rev, inner.to_bits(), a.u.to_bits(), all.len());
    if let Some(h) = KEPT.with_borrow(|k| k.as_ref().filter(|k| (k.0, k.1, k.2, k.3) == key).map(|k| k.4.clone())) {
        return h;
    }
    let (u, base) = (a.u, a.m(46.0, 62.0));
    let h: Rc<Vec<f32>> = Rc::new(
        all.iter()
            .map(|t| base + t.lines.iter().filter(|l| !l.is_empty()).map(|l| a.g.words(l, small, inner).h + 2.0 * u).sum::<f32>())
            .collect(),
    );
    KEPT.with_borrow_mut(|k| *k = Some((key.0, key.1, key.2, key.3, h.clone())));
    h
}
pub fn draw_causes(a: &mut App, body: &mut Body, top: f32, bottom: f32) {
    let (u, w, edge) = (a.u, a.g.w, a.edge());
    let wide = (w - edge * 2.0).min(a.m(1000.0, 1600.0));
    let all = told(&a.v);
    if all.is_empty() {
        a.g.text("Your world has no events yet.", edge, top, font(a.m(14.0, 18.0)), wide, QUIET);
        return;
    }
    body.follow(a, bottom - top);
    let at = body.scroll.at;
    body.begin(a, top);
    let start = top - at;
    let mut y = start;
    let (name, small) = (font(a.m(14.5, 19.0)).weight(700), font(a.m(12.0, 15.0)).lines(3).height(1.4));
    let col = a.m(86.0, 120.0);
    let tall = heights(a, &all, wide - col - 36.0 * u, small);
    for (i, t) in all.iter().enumerate() {
        let e = &t.event;
        let inner = wide - col - 36.0 * u;
        let high = tall.get(i).copied().unwrap_or_else(|| a.m(46.0, 62.0));
        let b = r(edge, y, wide, high);
        let key = id(("cause", i));
        body.at(key, y - start, y - start + high);
        if i > 0 && !body.near(a, key, y - start, y - start + high) {
            y += high + 8.0 * u;
            continue;
        }
        a.ui.row = 5 + i as u32;
        a.ui.put(&a.g, key, b, Act::Tell(PICK + i as u32));
        if b.bottom() > top - 40.0 * u && b.y < bottom {
            a.g.block(b, 14.0 * u, white(if a.ui.lit(key) { 0.14 } else { 0.07 }));
            let year = e.year.map_or("?".into(), |y| y.to_string());
            a.g.text(&year, b.x + 16.0 * u, b.y + a.m(12.0, 16.0), font(a.m(17.0, 23.0)).bold(), col, accent(1.0));
            // The thread from one to the next.
            if !e.because.is_empty() {
                a.g.block(r(b.x + col - 8.0 * u, b.y + 8.0 * u, 3.0 * u, high - 16.0 * u), 1.5 * u, accent(0.7));
            }
            a.g.text(&e.name, b.x + col + 12.0 * u, b.y + a.m(12.0, 16.0), name, inner, white(1.0));
            let lines: Vec<(Rc<Words>, Colour)> = t
                .lines
                .iter()
                .zip([white(0.9), accent(1.0), rgba(255, 176, 92, 1.0)])
                .filter(|l| !l.0.is_empty())
                .map(|l| (a.g.words(l.0, small, inner), l.1))
                .collect();
            let mut ly = b.y + a.m(36.0, 48.0);
            for (words, c) in &lines {
                a.g.say(words, b.x + col + 12.0 * u, ly, *c);
                ly += words.h + 2.0 * u;
            }
            a.ring(key, b, 14.0 * u);
        }
        y += high + 8.0 * u;
    }
    body.scroll.step(&mut a.ui, y - start - (bottom - top) + 20.0 * u);
}

pub fn draw_canon(a: &mut App, body: &mut Body, filter: usize, top: f32, bottom: f32) {
    let (u, w, edge) = (a.u, a.g.w, a.edge());
    let wide = w - edge * 2.0;
    let all = entries(&a.v);
    let count = |s: State| all.iter().filter(|x| x.1 == s).count();
    let labels = [
        format!("All {}", all.len()),
        format!("Settled {}", count(State::Settled)),
        format!("Draft {}", count(State::Draft)),
        format!("Not marked {}", count(State::Unmarked)),
    ];
    let chips: Vec<Choice> = labels.into_iter().enumerate().map(|(i, l)| (None, l, i == filter, Act::Tell(FILTER + i as u32))).collect();
    a.ui.row = 4;
    let top = top + a.choices("canon filter", edge, top, wide, &chips) + 14.0 * u;
    let list = shown(&a.v, filter);
    if list.is_empty() {
        a.g.text("Nothing here.", edge, top, font(a.m(14.0, 18.0)), wide, QUIET);
        return;
    }
    body.follow(a, bottom - top);
    let at = body.scroll.at;
    body.begin(a, top);
    let gap = 10.0 * u;
    let cols = ((wide / a.m(300.0, 420.0)) as usize).clamp(1, 4);
    let cw = (wide - gap * (cols - 1) as f32) / cols as f32;
    let high = a.m(50.0, 66.0);
    for (i, (path, state)) in list.iter().enumerate() {
        let b = r(edge + (i % cols) as f32 * (cw + gap), top - at + (i / cols) as f32 * (high + gap), cw, high);
        let key = id(("canon", i));
        body.at(key, b.y - top + at, b.bottom() - top + at);
        if i > 0 && !body.near(a, key, b.y - top + at, b.bottom() - top + at) {
            continue;
        }
        a.ui.row = 5 + (i / cols) as u32;
        a.ui.put(&a.g, key, b, Act::Tell(MARK + i as u32));
        if b.bottom() < top - 40.0 * u || b.y > bottom {
            continue;
        }
        let (icon, label, c) = match state {
            State::Settled => ("square-check", "Settled", rgba(92, 214, 140, 1.0)),
            State::Draft => ("pencil", "Draft", rgba(255, 190, 80, 1.0)),
            State::Unmarked => ("square", "Not marked", white(0.55)),
        };
        a.g.block(b, 12.0 * u, white(if a.ui.lit(key) { 0.14 } else { 0.07 }));
        a.g.icon(icon, b.x + 14.0 * u, b.y + high / 2.0 - a.m(9.0, 12.0), a.m(18.0, 24.0), 2.0, c);
        let x = b.x + a.m(44.0, 56.0);
        a.g.text(stem(path), x, b.y + high * 0.14, font(a.m(13.5, 18.0)).weight(600), b.right() - x - 10.0 * u, white(1.0));
        a.g.text(label, x, b.y + high * 0.58, font(a.m(11.0, 14.0)), b.right() - x - 10.0 * u, c);
        a.ring(key, b, 12.0 * u);
    }
    body.scroll.step(&mut a.ui, list.len().div_ceil(cols) as f32 * (high + gap) - (bottom - top) + 20.0 * u);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn h(name: &str, year: i32, because: &[&str]) -> Happening {
        Happening { path: String::new(), name: name.into(), year: Some(year), because: because.iter().map(|s| s.to_string()).collect() }
    }
    #[test]
    fn chains_are_followed_and_circles_refused() {
        let all = vec![h("War", 1, &[]), h("Famine", 3, &["War"]), h("Revolt", 5, &["famine"]), h("Odd", 2, &["Revolt"])];
        assert_eq!(roots(&all, "Revolt"), ["famine", "War"]);
        assert_eq!(effects(&all, "War")[0].name, "Famine");
        assert!(circles(&all, "War", "Revolt"));
        assert!(!circles(&all, "Revolt", "War"));
        assert_eq!(out_of_order(&all, &all[3]), ["Revolt"]);
    }
    #[test]
    fn names_and_marks() {
        assert_eq!(names_in("[[The War|war]]; [[Famine]]"), ["The War", "Famine"]);
        assert_eq!(names_in("War; Famine"), ["War", "Famine"]);
        assert_eq!(state_of(Some("Yes")), State::Settled);
        assert_eq!(state_of(Some("draft")), State::Draft);
        assert_eq!(state_of(None), State::Unmarked);
    }
}
