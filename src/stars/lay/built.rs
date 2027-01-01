//! The themes that are built up: the city at night, and the library.
use super::*;

/// From the plan of the city to the screen: seen from above at an angle.
fn iso(x: f32, y: f32, high: f32) -> (f32, f32) {
    ((x - y) * 0.866_025, (x + y) * 0.5 - high)
}
/// How high the tower of a note is.
fn high(n: &Note) -> f32 {
    if n.ghost { 20.0 } else { (16.0 + 6.4 * n.words.sqrt()).within(30.0, 330.0) * if n.hub { 1.35 } else { 1.0 } }
}
/// Every section is a district, every note a tower. The highest stand at the back, so each one can be seen.
pub fn city(p: &Plan) -> Laid {
    const PLOT: f32 = 46.0;
    const PITCH: f32 = 78.0;
    const EDGE: f32 = 26.0;
    let members = p.members();
    let mut out = Laid {
        spots: vec![Spot { at: (0.0, 0.0), shape: Shape::Disc(0.0, 0.0, 1.0), tag: Tag::new(R::default(), 1.0), size: 1.0 }; p.notes.len()],
        ..Default::default()
    };
    let grid = |n: usize| {
        let across = (n as f32).sqrt().ceil().max(1.0) as usize;
        (across, n.div_ceil(across).max(1))
    };
    let many: Vec<usize> = (0..members.len()).filter(|g| !members[*g].is_empty()).collect();
    let sizes: Vec<(f32, f32)> = many
        .iter()
        .map(|g| {
            let (a, d) = grid(members[*g].len());
            (a as f32 * PITCH - (PITCH - PLOT) + EDGE * 2.0, d as f32 * PITCH - (PITCH - PLOT) + EDGE * 2.0)
        })
        .collect();
    // Turned like this, a square plan is almost twice as wide as high.
    let at = pack(&sizes, 74.0, (p.wide / 1.73).within(0.8, 1.3));
    let mut areas = vec![R::default(); members.len()];
    let mut names = vec![Tag::new(R::default(), 1.0); members.len()];
    let mut towers: Vec<(f32, usize, (f32, f32))> = vec![];
    let s = &mut out.shards;
    let (mut wide_, mut deep) = (0.0f32, 0.0f32);
    for (k, _) in many.iter().enumerate() {
        wide_ = wide_.max(at[k].0 + sizes[k].0);
        deep = deep.max(at[k].1 + sizes[k].1);
    }
    let (ground, middle) = ((wide_ + deep) * 0.866, iso(wide_ / 2.0, deep / 2.0, 0.0));
    s.push(Shard::disc(middle.0, middle.1, ground * 0.82, [0.10, 0.13, 0.22, 0.62]).as_(2, 0.004));
    // The long streets between the districts.
    for (k, g) in many.iter().enumerate() {
        let c = p.sections[*g].colour;
        let ((x, y), (w, d)) = (at[k], sizes[k]);
        let four =
            |m: f32| [iso(x - m, y - m, 0.0), iso(x + w + m, y - m, 0.0), iso(x + w + m, y + d + m, 0.0), iso(x - m, y + d + m, 0.0)];
        s.push(Shard::four(four(0.0), mix([0.030, 0.036, 0.056, 1.0], c, 0.055)));
        s.push(Shard::four(four(2.0), with(c, 0.75)).as_(4, 1.3));
        for (way, long) in [(PI / 6.0, w), (-PI / 6.0, d)] {
            for side in [-1.0, 1.0] {
                let across = way > 0.0;
                let q = if across {
                    (x + w / 2.0, if side > 0.0 { y + d + 15.0 } else { y - 15.0 })
                } else {
                    (if side > 0.0 { x + w + 15.0 } else { x - 15.0 }, y + d / 2.0)
                };
                let m = iso(q.0, q.1, 0.0);
                s.push(Shard::cube(m.0, m.1, long / 2.0, 4.0, rgb(0xFFC27A, 0.75)).turned(way).made(Stuff::Lamps, 26.0));
            }
        }
        let (a, rows) = grid(members[*g].len());
        for n in 1..a {
            let m = iso(x + EDGE + n as f32 * PITCH - (PITCH - PLOT) / 2.0, y + d / 2.0, 0.0);
            s.push(Shard::cube(m.0, m.1, d / 2.0 - 6.0, 0.8, with(c, 0.16)).turned(-PI / 6.0));
        }
        for n in 1..rows {
            let m = iso(x + w / 2.0, y + EDGE + n as f32 * PITCH - (PITCH - PLOT) / 2.0, 0.0);
            s.push(Shard::cube(m.0, m.1, w / 2.0 - 6.0, 0.8, with(c, 0.16)).turned(PI / 6.0));
        }
        // The best places at the back for the highest ones.
        let mut plots: Vec<(usize, usize)> = (0..rows).flat_map(|r| (0..a).map(move |c| (c, r))).collect();
        plots.sort_by_key(|q| (q.0 + q.1, q.0.abs_diff(q.1), q.0));
        let mut mine = members[*g].clone();
        mine.sort_by_key(|i| (std::cmp::Reverse((high(&p.notes[*i]) / 12.0) as i32), p.notes[*i].order, *i));
        for (i, (c, r)) in mine.into_iter().zip(plots) {
            let q = (x + EDGE + c as f32 * PITCH, y + EDGE + r as f32 * PITCH);
            towers.push((q.0 + q.1, i, q));
        }
        let (l, t, r_, b) = (iso(x, y + d, 0.0).0, iso(x, y, 200.0).1, iso(x + w, y, 0.0).0, iso(x + w, y + d, 0.0).1);
        areas[*g] = r(l, t, r_ - l, b - t + 40.0);
        // Its name lies on the street in front.
        let size = (w / wide(&p.sections[*g].name, 1.0) * 0.72).within(15.0, 44.0f32.max(title_over(&sizes, 1.73) * 0.9));
        let m = iso(x + w / 2.0, y + d + 33.0 + size * 0.2, 0.0);
        names[*g] =
            Tag::new(r(m.0 - w / 2.0, m.1 - size * 0.8, w, size * 1.6), size).turn(30.0).heavy(700).ink(with(mix(c, [1.0; 4], 0.25), 0.95));
    }
    towers.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    for (_, i, (x, y)) in towers {
        let n = &p.notes[i];
        let c = p.sections[n.group].colour;
        let h = high(n);
        // Not all of them fill their ground.
        let (w, d) = (PLOT * (0.80 + 0.20 * luck(n.seed, 1)), PLOT * (0.80 + 0.20 * luck(n.seed, 2)));
        let (x, y) = (x + (PLOT - w) / 2.0, y + (PLOT - d) / 2.0);
        let (back, east, front, west) = (iso(x, y, h), iso(x + w, y, h), iso(x + w, y + d, h), iso(x, y + d, h));
        let down = |q: (f32, f32)| (q.0, q.1 + h);
        let light = vary(c, n.seed, 0.22);
        if n.ghost {
            for (a, b) in
                [(back, east), (east, front), (front, west), (west, back), (east, down(east)), (front, down(front)), (west, down(west))]
            {
                s.push(stroke(a, b, 1.1, with(c, 0.75)).of(i));
            }
            s.push(Shard::four([down(back), down(east), down(front), down(west)], with(c, 0.14)).of(i));
        } else {
            let foot = iso(x + w / 2.0, y + d / 2.0, 0.0);
            s.push(Shard::light(foot.0, foot.1 + 6.0, 52.0, with(c, 0.16)).of(i));
            s.push(Shard::four([west, front, down(front), down(west)], light).as_(2, 1.0).of(i));
            s.push(Shard::four([front, east, down(east), down(front)], light).as_(2, 0.0).of(i));
            s.push(Shard::four([back, east, front, west], light).as_(3, 0.0).of(i));
            let top = ((back.0 + front.0) / 2.0, (back.1 + front.1) / 2.0);
            if n.hub {
                s.push(stroke(top, (top.0, top.1 - 58.0), 1.6, [0.75, 0.8, 0.9, 1.0]).of(i));
                s.push(Shard::light(top.0, top.1 - 58.0, 26.0, with(c, 0.9)).of(i));
                s.push(Shard::disc(top.0, top.1 - 58.0, 2.4, [1.0; 4]).of(i));
            } else if h > 120.0 {
                s.push(stroke(top, (top.0, top.1 - 15.0), 1.0, [0.45, 0.48, 0.56, 1.0]).of(i));
                s.push(Shard::light(top.0, top.1 - 15.0, 11.0, rgb(0xFF3B30, 0.85)).of(i));
            } else if luck(n.seed, 4) > 0.45 {
                let q = iso(x + w * 0.35, y + d * 0.35, h);
                s.push(Shard::cube(q.0, q.1, 7.0, 2.6, [0.17, 0.20, 0.27, 1.0]).of(i));
            }
        }
        let roof = back.1
            - if n.hub {
                62.0
            } else if h > 120.0 && !n.ghost {
                17.0
            } else {
                0.0
            };
        let mid = (front.0 + back.0) / 2.0;
        out.spots[i] = Spot {
            at: (mid, (back.1 + front.1) / 2.0),
            shape: Shape::Six([back, east, down(east), down(front), down(west), west]),
            tag: Tag::new(r(mid - 62.0, roof - 15.0, 124.0, 14.0), 10.6).heavy(600).plate().ink([
                1.0,
                1.0,
                1.0,
                if n.ghost { 0.65 } else { 0.96 },
            ]),
            size: 150.0f32.max(h),
        };
    }
    out.grounds = (0..members.len()).map(|g| Ground { tag: names[g], area: areas[g] }).collect();
    out.bounds = bounds_of(&out.grounds, &out.spots, 24.0);
    out
}

/// A library: every section has a case, every note a book as thick as it is long.
pub fn stacks(p: &Plan) -> Laid {
    const SHELF: f32 = 176.0;
    const HEAD: f32 = 46.0;
    const SIDE: f32 = 9.0;
    let members = p.members();
    let mut out = Laid {
        spots: vec![Spot { at: (0.0, 0.0), shape: Shape::Disc(0.0, 0.0, 1.0), tag: Tag::new(R::default(), 1.0), size: 1.0 }; p.notes.len()],
        ..Default::default()
    };
    let thick = |n: &Note| if n.ghost { 15.0 } else { (12.0 + 1.06 * n.words.sqrt()).within(18.0, 62.0) };
    // The books of each section on as many shelves as make a good case.
    let cases: Vec<Vec<Vec<usize>>> = members
        .iter()
        .map(|m| {
            let all: f32 = m.iter().map(|i| thick(&p.notes[*i]) + 1.4).sum();
            let many = (1..=m.len().max(1)).min_by(|a, b| {
                let bad = |n: usize| ((all / n as f32 + SIDE * 2.0).max(190.0) / (n as f32 * SHELF + HEAD) / 1.5).ln().abs();
                bad(*a).total_cmp(&bad(*b))
            });
            let many = many.unwrap_or(1);
            let mut room = (all / many as f32).max(172.0) + 6.0;
            // A little wider, rather than a last shelf with a single book.
            loop {
                let mut shelves: Vec<Vec<usize>> = vec![vec![]];
                let mut at = 0.0;
                for i in m {
                    let w = thick(&p.notes[*i]) + 1.4;
                    if at + w > room && at > 0.0 {
                        shelves.push(vec![]);
                        at = 0.0;
                    }
                    at += w;
                    shelves.last_mut().unwrap().push(*i);
                }
                if shelves.len() <= many {
                    break shelves;
                }
                room += 6.0;
            }
        })
        .collect();
    let long = |l: &[usize]| l.iter().map(|i| thick(&p.notes[*i]) + 1.4).sum::<f32>();
    let many: Vec<usize> = (0..members.len()).filter(|g| !members[*g].is_empty()).collect();
    let mut sizes: Vec<(f32, f32)> = many
        .iter()
        .map(|g| {
            let w = cases[*g].iter().map(|s| long(s)).fold(172.0, f32::max) + SIDE * 2.0 + 14.0;
            (w.max(wide(&p.sections[*g].name, 20.0) + 70.0), HEAD + cases[*g].len() as f32 * SHELF + 6.0)
        })
        .collect();
    // The more cases, the larger their names have to be to be read from far away.
    let title = title_over(&sizes, p.wide);
    let head = title * 2.3;
    for s in &mut sizes {
        s.1 += head - HEAD;
    }
    let at = pack(&sizes, 54.0, p.wide);
    let mut areas = vec![R::default(); members.len()];
    let mut names = vec![Tag::new(R::default(), 1.0); members.len()];
    let s = &mut out.shards;
    let steel = [0.085, 0.093, 0.112, 1.0];
    for (k, g) in many.iter().enumerate() {
        let c = p.sections[*g].colour;
        let b = r(at[k].0, at[k].1, sizes[k].0, sizes[k].1);
        areas[*g] = b;
        s.push(Shard::light(b.cx(), b.cy(), b.w.max(b.h) * 0.9, with(c, 0.07)));
        let inner = r(b.x, b.y + head, b.w, b.h - head);
        s.push(Shard::rect(inner, [0.020, 0.022, 0.029, 1.0]));
        names[*g] = Tag::new(r(b.x + 2.0, b.y + title * 0.3, b.w - 4.0, title * 1.5), title)
            .left()
            .heavy(700)
            .ink(with(mix(c, [1.0; 4], 0.35), 1.0));
        for (row, shelf) in cases[*g].iter().enumerate() {
            let top = inner.y + 6.0 + row as f32 * SHELF;
            let floor = top + SHELF - 6.0;
            // Light from under the shelf above.
            s.push(
                Shard::cube(
                    b.cx(),
                    (top + floor) / 2.0,
                    b.w / 2.0 - SIDE,
                    (floor - top) / 2.0,
                    with(mix(c, [1.0, 0.95, 0.86, 1.0], 0.62), 0.20),
                )
                .made(Stuff::Shine, 0.0),
            );
            s.push(Shard::cube(b.cx(), top + 0.9, b.w / 2.0 - SIDE, 0.9, with(mix(c, [1.0, 0.96, 0.9, 1.0], 0.75), 0.95)));
            let mut x = b.x + SIDE + 5.0;
            for i in shelf {
                let n = &p.notes[*i];
                let w = thick(n);
                let h = if n.hub { 156.0 } else { 126.0 + 26.0 * luck(n.seed, 1) };
                let book = r(x, floor - h, w, h);
                x += w + 1.4;
                if n.ghost {
                    // A gap, with a slip that says what's missing.
                    s.push(Shard::rect(book.grow(-2.0), with(c, 0.10)).of(*i));
                    s.push(Shard::rect(book.grow(-2.0), with(c, 0.55)).frame(0.9).of(*i));
                } else {
                    let cloth = match (luck(n.seed, 2) * 10.0) as u32 {
                        0..=1 => mix(rgb(0x14161C, 1.0), c, 0.12),
                        2 => rgb(0xCFC7B4, 1.0),
                        3..=5 => mix([c[0] * 0.34, c[1] * 0.34, c[2] * 0.34, 1.0], rgb(0x20242E, 1.0), 0.25),
                        _ => [c[0] * 0.62, c[1] * 0.62, c[2] * 0.62, 1.0],
                    };
                    let bands = (luck(n.seed, 3) * 3.99).floor();
                    let cloth = if n.hub { rgb(0xE8E2D2, 1.0) } else { vary(cloth, n.seed, 0.10) };
                    s.push(Shard::rect(book, cloth).round(1.2).made(Stuff::Spine, if w > 20.0 { bands } else { bands.min(1.0) }).of(*i));
                }
                let pale = n.hub || !n.ghost && (luck(n.seed, 2) * 10.0) as u32 == 2;
                let t = if w > 40.0 {
                    13.0
                } else if w > 24.0 {
                    11.4
                } else {
                    10.0
                };
                let lines = if w > 46.0 { 2 } else { 1 };
                let (len, tall) = (h - 30.0, t * 1.4 * lines as f32);
                let m = (book.cx(), book.cy() - 1.0);
                let ink = if pale { rgb(0x15161B, 0.95) } else { [1.0, 0.985, 0.95, if n.ghost { 0.6 } else { 0.95 }] };
                out.spots[*i] = Spot {
                    at: (book.cx(), book.cy()),
                    shape: Shape::Box(book),
                    tag: Tag::new(r(m.0 - len / 2.0, m.1 - tall / 2.0, len, tall), t).lines(lines).turn(90.0).ink(ink).heavy(600),
                    size: 170.0,
                };
            }
            s.push(Shard::rect(r(b.x, floor, b.w, 6.0), steel).made(Stuff::Metal, 0.0));
        }
        for x in [b.x, b.right() - SIDE] {
            s.push(Shard::rect(r(x, inner.y, SIDE, inner.h), steel).made(Stuff::Metal, 0.0));
        }
        s.push(Shard::rect(r(b.x, inner.y, b.w, 6.0), steel).made(Stuff::Metal, 0.0));
        s.push(Shard::rect(r(b.x, inner.y - 1.6, b.w, 1.6), with(c, 0.9)));
    }
    out.grounds = (0..members.len()).map(|g| Ground { tag: names[g], area: areas[g] }).collect();
    out.bounds = bounds_of(&out.grounds, &out.spots, 34.0);
    out
}
