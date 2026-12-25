//! Finds a place for every star. Each kind of note is a figure in the sky, and its notes stand on it: the first ones at its corners, and
//! when there are more, inside it. The figures stand around the middle of their hemisphere: your world has one, everything else the other.
//!
//! Runs on a thread of its own. A note that had a place keeps it, so a new one never moves the others.
use super::figures::*;
use std::f32::consts::{PI, TAU};

/// How close two stars may stand.
const APART: f32 = 29.0;
/// How much larger a figure is than it was drawn, if nothing asks for more.
const LARGE: f32 = 1.5;
/// No figure is smaller than this part of the largest one beside it.
const LEAST: f32 = 0.42;
/// The rose in the middle of a hemisphere.
pub const ROSE: f32 = 66.0;
/// How wide the rim is, for a hemisphere of 1.
pub const RIM: f32 = 0.082;

#[derive(Clone, Default, Debug)]
pub struct Plan {
    /// For each group its hemisphere and its figure. One without a figure stands around the middle.
    pub groups: Vec<(usize, Option<usize>)>,
    /// The star that goes first in a group.
    pub hub: Vec<Option<usize>>,
    /// Which group each star belongs to.
    pub group: Vec<usize>,
    pub links: Vec<(usize, usize)>,
    /// The place it had.
    pub was: Vec<Option<u16>>,
    /// Names without a note. They stand near a note that names them.
    pub ghost: Vec<bool>,
}
#[derive(Clone, Default, Debug)]
pub struct Placed {
    pub at: Vec<(f32, f32)>,
    /// The number of its place on the figure.
    pub place: Vec<u16>,
    /// The middle of each group, and how large it is.
    pub groups: Vec<(f32, f32, f32)>,
    /// The middle of each hemisphere, and how large it is without its rim.
    pub halves: Vec<(f32, f32, f32)>,
    /// The first places on the figures that nobody has yet, and whose they are.
    pub free: Vec<(f32, f32, usize)>,
}

/// The outlines in a path of a figure, as points.
fn outlines(d: &str) -> Vec<Vec<(f32, f32)>> {
    let b = d.as_bytes();
    let (mut i, mut out) = (0, vec![]);
    let (mut x, mut y, mut line): (f32, f32, Vec<(f32, f32)>) = (0.0, 0.0, vec![]);
    let number = |i: &mut usize| -> f32 {
        while *i < b.len() && b[*i] == b' ' {
            *i += 1;
        }
        let from = *i;
        if *i < b.len() && b[*i] == b'-' {
            *i += 1;
        }
        let mut dot = false;
        while *i < b.len() && (b[*i].is_ascii_digit() || b[*i] == b'.' && !dot) {
            dot |= b[*i] == b'.';
            *i += 1;
        }
        d[from..*i].parse().unwrap_or(0.0)
    };
    while i < b.len() {
        match b[i] {
            b'M' => {
                i += 1;
                (x, y) = (number(&mut i), number(&mut i));
                line = vec![(x, y)];
            }
            b'z' => {
                i += 1;
                out.push(std::mem::take(&mut line));
            }
            b'l' | b' ' => i += 1,
            _ => {
                let from = i;
                (x, y) = (x + number(&mut i), y + number(&mut i));
                line.push((x, y));
                if i == from {
                    break;
                }
            }
        }
    }
    out
}
fn inside(shape: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut on = false;
    let mut b = shape[shape.len() - 1];
    for a in shape {
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            on = !on;
        }
        b = *a;
    }
    on
}
/// Places for this many stars: the corners of the figure, then always the one that's furthest from all others.
fn room(f: &Figure, n: usize) -> Vec<(f32, f32)> {
    let mut out: Vec<(f32, f32)> = f.stars.to_vec();
    if n <= out.len() {
        return out;
    }
    let shape = outlines(f.shape);
    let step = if n <= 400 {
        2.4
    } else if n <= 1600 {
        1.2
    } else {
        0.6
    };
    let many = (104.0 / step) as i32;
    let mut free: Vec<(f32, f32, f32)> = (-many..=many)
        .flat_map(|j| (-many..=many).map(move |i| (i as f32 * step + (j % 2) as f32 * step * 0.5, j as f32 * step)))
        .filter(|p| shape.iter().any(|s| inside(s, p.0, p.1)))
        .map(|p| (p.0, p.1, out.iter().map(|o| (o.0 - p.0).powi(2) + (o.1 - p.1).powi(2)).fold(f32::MAX, f32::min)))
        .collect();
    while out.len() < n {
        let Some(best) = free.iter().max_by(|a, b| a.2.total_cmp(&b.2)).copied().filter(|p| p.2 > 0.0) else { break };
        out.push((best.0, best.1));
        for p in &mut free {
            p.2 = p.2.min((best.0 - p.0).powi(2) + (best.1 - p.1).powi(2));
        }
    }
    // More than fit: they stand around it.
    for k in 0..n.saturating_sub(out.len()) {
        let (d, a) = (110.0 + 6.0 * (k as f32).sqrt(), k as f32 * 2.399_963);
        out.push((d * a.cos(), d * a.sin()));
    }
    out
}
/// The places around the middle: the first is the middle itself.
fn around(k: usize) -> (f32, f32) {
    if k == 0 {
        return (0.0, 0.0);
    }
    let (d, a) = (((ROSE + 24.0).powi(2) + 300.0 * k as f32).sqrt(), k as f32 * 2.399_963 + 0.5);
    (d * a.cos(), d * a.sin())
}
/// How close the two closest ones are.
fn closest(l: &[(f32, f32)]) -> f32 {
    let mut cells: std::collections::HashMap<(i32, i32), Vec<(f32, f32)>> = Default::default();
    let cell = 12.0;
    let mut best = f32::MAX;
    for p in l {
        let (cx, cy) = ((p.0 / cell).floor() as i32, (p.1 / cell).floor() as i32);
        for x in cx - 1..=cx + 1 {
            for y in cy - 1..=cy + 1 {
                for q in cells.get(&(x, y)).into_iter().flatten() {
                    best = best.min((p.0 - q.0).hypot(p.1 - q.1));
                }
            }
        }
        cells.entry((cx, cy)).or_default().push(*p);
    }
    best
}

pub fn place(plan: &Plan) -> Placed {
    let n = plan.group.len();
    let mut near: Vec<Vec<usize>> = vec![vec![]; n];
    for (a, b) in &plan.links {
        near[*a].push(*b);
        near[*b].push(*a);
    }
    let mut members: Vec<Vec<usize>> = vec![vec![]; plan.groups.len()];
    for (i, g) in plan.group.iter().enumerate() {
        members[*g].push(i);
    }
    let mut out = Placed { at: vec![(0.0, 0.0); n], place: vec![0; n], ..Default::default() };
    // Where each stands on its own figure, and how large that has to be.
    let mut sizes = vec![];
    let mut empty: Vec<Vec<(f32, f32)>> = vec![];
    for (g, (_, figure)) in plan.groups.iter().enumerate() {
        let mine = &members[g];
        let ghosts = mine.iter().filter(|i| plan.ghost[**i]).count();
        let places: Vec<(f32, f32)> = match figure {
            Some(f) => {
                let f = &FIGURES[*f];
                room(f, if ghosts > 0 { (mine.len() + 8).max(f.stars.len() + ghosts + 12) } else { mine.len() })
            }
            None => (0..mine.len() + 1).map(around).collect(),
        };
        let mut taken = vec![false; places.len()];
        let mut had = vec![false; n];
        // The main note goes first. Then those that had a place, if it's still theirs.
        let first = plan.hub[g];
        if let Some(h) = first {
            (out.place[h], had[h], taken[0]) = (0, true, true);
        } else if figure.is_none() {
            taken[0] = true;
        }
        for i in mine {
            if let Some(w) = plan.was[*i].map(usize::from).filter(|w| *w < places.len() && !taken[*w])
                && !had[*i]
            {
                (out.place[*i], had[*i], taken[w]) = (w as u16, true, true);
            }
        }
        let mut new: Vec<usize> = mine.iter().copied().filter(|i| !had[*i]).collect();
        new.sort_by_key(|i| (plan.ghost[*i], std::cmp::Reverse(near[*i].len()), *i));
        for i in new {
            let known: Vec<(f32, f32)> =
                near[i].iter().filter(|j| plan.group[**j] == g && had[**j]).map(|j| places[out.place[*j] as usize]).collect();
            let far = |k: usize| known.iter().map(|q| (q.0 - places[k].0).hypot(q.1 - places[k].1)).sum::<f32>();
            // One of the best places that are left, close to what it's linked with. A name without a note doesn't take a corner.
            let from = if plan.ghost[i] { figure.map_or(0, |f| FIGURES[f].stars.len()) } else { 0 };
            let look = if plan.ghost[i] { usize::MAX } else { 4 };
            let free = (0..places.len()).filter(|k| !taken[*k] && *k >= from).take(look);
            let k = free.min_by(|x, y| far(*x).total_cmp(&far(*y))).or_else(|| taken.iter().position(|t| !t)).unwrap_or(0);
            (out.place[i], had[i], taken[k]) = (k as u16, true, true);
        }
        let used: Vec<(f32, f32)> = mine.iter().map(|i| places[out.place[*i] as usize]).collect();
        let size = match figure {
            Some(_) => LARGE.max(APART / closest(&used).max(0.5)),
            None => 1.0,
        };
        for i in mine {
            let p = places[out.place[*i] as usize];
            out.at[*i] = (p.0 * size, p.1 * size);
        }
        empty.push(
            places
                .iter()
                .zip(&taken)
                .take(figure.map_or(0, |f| FIGURES[f].stars.len().min(12)))
                .filter(|p| !p.1)
                .map(|p| (p.0.0 * size, p.0.1 * size))
                .collect(),
        );
        sizes.push(match figure {
            Some(_) => 104.0 * size,
            None => used.iter().map(|p| p.0.hypot(p.1) + 30.0).fold(ROSE + 14.0, f32::max),
        });
    }
    // One with few notes beside one with hundreds still has to be seen.
    for g in 0..plan.groups.len() {
        let (half, figure) = plan.groups[g];
        if figure.is_none() {
            continue;
        }
        let most = (0..plan.groups.len())
            .filter(|o| plan.groups[*o].0 == half && plan.groups[*o].1.is_some())
            .map(|o| sizes[o])
            .fold(0.0, f32::max);
        let k = (most * LEAST / sizes[g]).max(1.0);
        if k > 1.0 {
            sizes[g] *= k;
            for i in &members[g] {
                out.at[*i] = (out.at[*i].0 * k, out.at[*i].1 * k);
            }
            for p in &mut empty[g] {
                *p = (p.0 * k, p.1 * k);
            }
        }
    }
    // Around the middle of its hemisphere, each as much of the circle as it needs.
    let mut mid = vec![(0.0f32, 0.0f32); plan.groups.len()];
    let many = plan.groups.iter().map(|g| g.0 + 1).max().unwrap_or(0);
    let mut large = vec![0.0f32; many];
    for half in 0..many {
        let ring: Vec<usize> = (0..plan.groups.len()).filter(|g| plan.groups[*g].0 == half && plan.groups[*g].1.is_some()).collect();
        let core = (0..plan.groups.len())
            .filter(|g| plan.groups[*g].0 == half && plan.groups[*g].1.is_none())
            .map(|g| sizes[g])
            .fold(ROSE, f32::max);
        // With room for its name.
        let r = |g: usize| sizes[g] + 12.0;
        let widest = ring.iter().map(|g| r(*g)).fold(0.0, f32::max);
        if ring.len() == 1 {
            // Alone it stands in the middle, and the rose above it.
            large[half] = widest + core * 1.2;
            mid[ring[0]] = (0.0, core * 0.8);
            for g in (0..plan.groups.len()).filter(|g| plan.groups[*g].0 == half && plan.groups[*g].1.is_none()) {
                mid[g] = (0.0, core * 0.8 - widest - core * 0.55);
            }
            continue;
        }
        let gap = |i: usize, d: f32| {
            let both = r(ring[i]) + r(ring[(i + 1) % ring.len()]);
            2.0 * (both / 2.0 / d).min(1.0).asin()
        };
        let sum = |d: f32| (0..ring.len()).map(|i| gap(i, d)).sum::<f32>();
        let mut far = widest + core;
        if !ring.is_empty() && sum(far) > TAU {
            let (mut lo, mut hi) = (far, far * 40.0);
            for _ in 0..40 {
                let m = (lo + hi) / 2.0;
                if sum(m) > TAU { lo = m } else { hi = m }
            }
            far = hi;
        }
        let spare = if ring.is_empty() { 0.0 } else { (TAU - sum(far)) / ring.len() as f32 };
        // Your world begins at the top like a clock, the other one with the first at the bottom.
        let mut a = if half == 0 && many > 1 { -PI / 2.0 + PI / ring.len().max(1) as f32 } else { PI / 2.0 };
        for (i, g) in ring.iter().enumerate() {
            mid[*g] = (far * a.cos(), far * a.sin());
            a += gap(i, far) + spare;
        }
        large[half] = if ring.is_empty() { core * 1.6 } else { far + widest };
    }
    // Both are equally large, so the one with less in it is drawn larger.
    let whole = large.iter().copied().fold(1.0, f32::max);
    let half_way = if many > 1 { whole * (1.0 + RIM) * 1.015 } else { 0.0 };
    for half in 0..many {
        out.halves.push((if half == 0 { -half_way } else { half_way }, 0.0, whole));
    }
    for (g, (half, _)) in plan.groups.iter().enumerate() {
        let k = (whole / large[*half].max(1.0)).min(3.0);
        let (x, y) = (out.halves[*half].0 + mid[g].0 * k, mid[g].1 * k);
        // Around the middle nothing grows.
        let grow = if plan.groups[g].1.is_some() { k } else { 1.0 };
        for i in &members[g] {
            let p = out.at[*i];
            out.at[*i] = (x + p.0 * grow, y + p.1 * grow);
        }
        out.free.extend(empty[g].iter().map(|p| (x + p.0 * grow, y + p.1 * grow, g)));
        out.groups.push((x, y, sizes[g] * grow));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Your world with three figures and everything else with two.
    fn sky(n: usize) -> Plan {
        let groups = vec![(0, None), (0, Some(0)), (0, Some(1)), (0, Some(2)), (1, None), (1, Some(3)), (1, Some(4))];
        let group: Vec<usize> = (0..n).map(|i| i % groups.len()).collect();
        let many = groups.len();
        Plan {
            hub: (0..many).map(|g| Some(g).filter(|g| *g < n)).collect(),
            links: (0..n).filter(|i| i + many < n).map(|i| (i, i + many)).collect(),
            was: vec![None; n],
            ghost: vec![false; n],
            groups,
            group,
        }
    }
    #[test]
    fn none_cover_each_other_and_all_stay_in_their_half() {
        for n in [1, 7, 40, 240, 1500] {
            let (p, from) = (sky(n), std::time::Instant::now());
            let s = place(&p);
            println!("{n} stars: {:?}, hemisphere {:.0}", from.elapsed(), s.halves[0].2);
            assert!(closest(&s.at) > 20.0 || n == 1, "{n}: {} apart", closest(&s.at));
            for i in 0..n {
                let h = s.halves[p.groups[p.group[i]].0];
                assert!((s.at[i].0 - h.0).hypot(s.at[i].1 - h.1) <= h.2, "{i} of {n} stands outside");
            }
            for a in 0..s.groups.len() {
                for b in 0..a {
                    let (p, q) = (s.groups[a], s.groups[b]);
                    assert!((p.0 - q.0).hypot(p.1 - q.1) >= (p.2 + q.2) * 0.93, "{n}: figures {a} and {b} are on top of each other");
                }
            }
        }
    }
    #[test]
    fn a_new_star_leaves_the_others_where_they_are() {
        let p = sky(50);
        let s = place(&p);
        let mut q = sky(51);
        q.was = s.place.iter().map(|a| Some(*a)).chain([None]).collect();
        let t = place(&q);
        for i in 0..50 {
            assert_eq!(s.place[i], t.place[i]);
            assert!((s.at[i].0 - t.at[i].0).hypot(s.at[i].1 - t.at[i].1) < 1.0, "{i} moved");
        }
    }
    #[test]
    fn small_and_empty_skies() {
        assert_eq!(place(&Plan::default()).at.len(), 0);
        // One figure alone, with a name that has no note yet.
        let one = place(&Plan {
            groups: vec![(0, Some(3))],
            hub: vec![None],
            group: vec![0, 0],
            links: vec![(0, 1)],
            was: vec![None, None],
            ghost: vec![false, true],
        });
        assert_eq!(one.halves.len(), 1);
        assert!(one.place[1] >= FIGURES[3].stars.len() as u16);
    }
    #[test]
    fn the_figures_are_drawn_well() {
        for f in &FIGURES {
            let l = outlines(f.shape);
            assert!(!l.is_empty() && l.iter().all(|s| s.len() > 2), "{} has no shape", f.name);
            assert!(l.iter().flatten().all(|p| p.0.hypot(p.1) < 125.0), "{} is too large", f.name);
            for d in [f.bold, f.fine, f.hatch] {
                assert!(d.chars().all(|c| c.is_ascii_digit() || " .-Mlz".contains(c)), "{} has something odd in it", f.name);
            }
            if !f.stars.is_empty() && f.name != "rose" {
                assert!(f.stars.len() > 9 && closest(f.stars) > 19.0, "{}: {} apart", f.name, closest(f.stars));
                assert_eq!(room(f, 200).len(), 200);
            }
        }
    }
}
