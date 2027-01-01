//! The themes that grow from a middle: star trails, the wafer, and the panes of glass.
use super::*;

const M: (f32, f32) = (0.0, 0.0);
/// The name of a section around the outside.
fn rim(name: &str, far: f32, mid: f32, size: f32, c: Colour) -> Tag {
    let low = mid.sin() > 0.08;
    let w = wide(name, size) * 1.12;
    let p = around(M, far, mid);
    Tag::new(r(p.0 - w / 2.0, p.1 - size, w, size * 2.0), size)
        .bow(M, far + if low { size * 0.72 } else { 0.0 }, mid, low)
        .ink(c)
        .heavy(600)
}

/// The sky over a long night: each star leaves a trail around the pole.
pub fn trails(p: &Plan) -> Laid {
    const STEP: f32 = 34.0;
    const FIRST: f32 = 132.0;
    const GAP: f32 = 24.0;
    let members = p.members();
    let long = |i: usize| {
        let n = &p.notes[i];
        if n.ghost {
            wide(&n.name, 10.5).within(44.0, 130.0)
        } else {
            (40.0 + 7.4 * n.words.sqrt()).max(wide(&n.name, 11.5).min(190.0)).within(64.0, 330.0)
        }
    };
    let mut need: Vec<f32> = members.iter().map(|m| m.iter().map(|i| long(*i) + GAP).sum::<f32>()).collect();
    // A small section gets enough of the sky for a name to fit.
    let least = (need.iter().sum::<f32>() * 0.042).max(150.0);
    for n in need.iter_mut().filter(|n| **n > 0.0) {
        *n = n.max(least);
    }
    let shares = shares(&need, 0.07, -PI / 2.0 + 0.035);
    let mut out = Laid {
        spots: vec![Spot { at: M, shape: Shape::Disc(0.0, 0.0, 1.0), tag: Tag::new(R::default(), 1.0), size: 1.0 }; p.notes.len()],
        ..Default::default()
    };
    let mut edge = FIRST + STEP * 2.0;
    let mut marks = vec![];
    for (g, m) in members.iter().enumerate() {
        let (from, turn) = shares[g];
        let c = p.sections[g].colour;
        let (mut ring, mut at) = (0, 0.0);
        for i in m {
            let n = &p.notes[*i];
            let mut far = FIRST + ring as f32 * STEP;
            // Where the section is too narrow for a name, it has no stars yet.
            while at == 0.0 && far * turn < long(*i).min(118.0) {
                ring += 1;
                far += STEP;
            }
            if at > 0.0 && at + long(*i) > far * turn {
                ring += 1;
                at = 0.0;
                far += STEP;
            }
            // Close to the pole there isn't room for every length.
            let l = long(*i).min(far * turn);
            // Each ring begins a little later, so there are no gaps in a row.
            let spare = if at == 0.0 { ((far * turn - l).max(0.0) * 0.3 * luck(n.seed, 3)).min(40.0) } else { 0.0 };
            let (a0, a1) = (from + (at + spare) / far, from + (at + spare + l) / far);
            at += spare + l + GAP;
            let w = if n.ghost { 1.2 } else { 2.3 + 1.5 * (n.links as f32).sqrt().min(4.0) / 2.0 + if n.hub { 1.8 } else { 0.0 } };
            let light = mix(c, [1.0, 1.0, 1.0, 1.0], if n.hub { 0.5 } else { 0.10 + 0.22 * luck(n.seed, 1) });
            // Around the pole they all turn the same way, so the star itself is at the end with the smaller angle.
            let trail = Shard::arc(0.0, 0.0, far, w, a1, a0 - a1, with(light, if n.ghost { 0.55 } else { 1.0 })).of(*i);
            marks.push(if n.ghost { trail } else { trail.as_(1, 0.0) });
            let head = around(M, far, a0);
            if !n.ghost {
                marks.push(Shard::light(head.0, head.1, 9.0 + w * 3.2, with(light, 0.62)).of(*i));
                marks.push(Shard::disc(head.0, head.1, w * 0.66, [1.0, 1.0, 1.0, 1.0]).of(*i));
            }
            let mid = (a0 + a1) / 2.0;
            let low = mid.sin() > 0.0;
            let (q, tall) = (around(M, far, mid), 11.5);
            let tag = Tag::new(r(q.0 - l / 2.0 - 5.0, q.1 - 9.0, l + 10.0, 18.0), tall)
                .bow(M, far - if low { 9.5 } else { 17.5 }, mid, low)
                .heavy(if n.hub { 700 } else { 500 })
                .ink(with(mix(c, [1.0, 1.0, 1.0, 1.0], 0.72), if n.ghost { 0.5 } else { 0.95 }));
            out.spots[*i] = Spot { at: q, shape: Shape::Arc(M, far, 8.0, a0, a1 - a0), tag, size: l.max(90.0) };
            edge = edge.max(far + STEP * 0.5);
        }
    }
    // Faint ones without a note, all equally long, as in a real photo.
    // They go on far beyond it, so the sky has no end on a wide screen.
    let wide_sky = edge * 2.05;
    let dust = ((wide_sky / 30.0).powi(2) * 1.9).min(9000.0) as u32;
    let hues = [0xA9C4FF, 0xCFE0FF, 0xFFFFFF, 0xFFE9CF, 0xFFCB94, 0xFFB27A];
    for k in 0..dust {
        let far = (luck(k, 1).sqrt() * wide_sky).max(14.0);
        let inside = far > FIRST - 20.0 && far < edge;
        let a = (0.05 + 0.20 * luck(k, 2).powi(3)) * if inside { 0.5 } else { 1.25 };
        let fade = 1.0 - ((far - edge) / (wide_sky - edge)).within(0.0, 1.0).powi(2);
        let c = rgb(hues[(luck(k, 3) * 5.99) as usize], a * fade);
        let star = Shard::arc(0.0, 0.0, far, 0.8 + luck(k, 4) * 0.9, luck(k, 5) * TAU, -0.24, c);
        out.shards.push(star);
    }
    let title = title_size(edge);
    for (g, (from, turn)) in shares.iter().enumerate() {
        if members[g].is_empty() {
            out.grounds.push(Ground { tag: Tag::new(R::default(), 1.0), area: R::default() });
            continue;
        }
        let c = p.sections[g].colour;
        // A long way around goes in parts, or you'd see its corners.
        let parts = (turn / 0.8).ceil().max(1.0);
        for k in 0..parts as u32 {
            out.shards.push(Shard::arc(0.0, 0.0, edge + 22.0, 1.3, from + turn * k as f32 / parts, turn / parts, with(c, 0.55)));
        }
        for a in [*from, from + turn] {
            let (x, y) = (around(M, edge + 14.0, a), around(M, edge + 30.0, a));
            out.shards.push(stroke(x, y, 1.3, with(c, 0.55)));
        }
        let mid = from + turn / 2.0;
        let tag = rim(&p.sections[g].name, edge + 34.0 + title * 0.25, mid, title, c);
        // What the section covers, for flying to it.
        let mut b = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for k in 0..=12 {
            for far in [FIRST - 20.0, edge + 50.0] {
                let q = around(M, far, from + turn * k as f32 / 12.0);
                b = (b.0.min(q.0), b.1.max(q.0), b.2.min(q.1), b.3.max(q.1));
            }
        }
        out.grounds.push(Ground { tag, area: r(b.0, b.2, b.1 - b.0, b.3 - b.2) });
    }
    // The pole, which stands still.
    out.shards.push(Shard::light(0.0, 0.0, 46.0, [0.80, 0.88, 1.0, 0.5]));
    out.shards.push(Shard::disc(0.0, 0.0, 2.4, [1.0; 4]));
    out.shards.extend(marks);
    spread(&mut out.grounds, edge + 34.0);
    let all = edge + 34.0 + title * 1.7;
    out.bounds = r(-all, -all, all * 2.0, all * 2.0);
    out
}

/// A round disc of silicon, cut into chips.
pub fn wafer(p: &Plan) -> Laid {
    const DIE: f32 = 92.0;
    const STREET: f32 = 5.0;
    const PITCH: f32 = DIE + STREET;
    let members = p.members();
    // A long note is a large chip.
    let size = |i: usize| -> (i32, i32) {
        let n = &p.notes[i];
        match n.words {
            _ if n.ghost => (1, 1),
            _ if n.hub => (2, 2),
            w if w >= 900.0 => (2, 2),
            w if w >= 300.0 => (2, 1),
            _ => (1, 1),
        }
    };
    let need: Vec<usize> = members.iter().map(|m| m.iter().map(|i| (size(*i).0 * size(*i).1) as usize).sum()).collect();
    let all: usize = need.iter().sum();
    let mut out = Laid {
        spots: vec![Spot { at: M, shape: Shape::Disc(0.0, 0.0, 1.0), tag: Tag::new(R::default(), 1.0), size: 1.0 }; p.notes.len()],
        ..Default::default()
    };
    let mut cells: Vec<(i32, i32)>;
    let mut radius = ((all as f32 * 1.12 + 6.0) / PI).sqrt() * PITCH + PITCH * 0.6;
    // A larger one until all of them fit.
    let (mut owner, mut taken): (HashMap<(i32, i32), usize>, HashMap<(i32, i32), usize>);
    let corner = |c: (i32, i32)| (c.0 as f32 * PITCH - PITCH / 2.0, c.1 as f32 * PITCH - PITCH / 2.0);
    loop {
        let many = (radius / PITCH) as i32 + 1;
        cells = (-many..=many)
            .flat_map(|y| (-many..=many).map(move |x| (x, y)))
            .filter(|c| {
                let (x, y) = corner(*c);
                [(0.0, 0.0), (PITCH, 0.0), (0.0, PITCH), (PITCH, PITCH)].iter().all(|o| (x + o.0).hypot(y + o.1) < radius - 12.0)
            })
            .collect();
        if cells.len() < all.max(1) {
            radius += PITCH * 0.25;
            continue;
        }
        // Around the circle, each section takes as many as it needs, and a part of what's spare.
        let far = |c: &(i32, i32)| (c.0 as f32).hypot(c.1 as f32);
        let angle = |c: &(i32, i32)| ((c.1 as f32 + 0.01).atan2(c.0 as f32 + 0.013) + PI / 2.0).rem_euclid(TAU);
        cells.sort_by(|a, b| angle(a).total_cmp(&angle(b)).then(far(a).total_cmp(&far(b))));
        owner = HashMap::new();
        let (mut at, mut sum) = (0, 0.0);
        for (g, n) in need.iter().enumerate() {
            sum += *n as f32 / all.max(1) as f32;
            let to =
                if g + 1 == need.len() { cells.len() } else { ((sum * cells.len() as f32).round() as usize).max(at + n).min(cells.len()) };
            for c in &cells[at..to] {
                owner.insert(*c, g);
            }
            at = to;
        }
        taken = HashMap::new();
        let mut fits = true;
        for (g, m) in members.iter().enumerate() {
            let mut mine: Vec<(i32, i32)> = cells.iter().copied().filter(|c| owner.get(c) == Some(&g)).collect();
            mine.sort_by(|a, b| far(a).total_cmp(&far(b)).then(a.cmp(b)));
            let mut first = 0;
            for i in m {
                while first < mine.len() && taken.contains_key(&mine[first]) {
                    first += 1;
                }
                let (w, h) = size(*i);
                let room = |c: &(i32, i32), w: i32, h: i32| {
                    (0..w).all(|x| (0..h).all(|y| owner.get(&(c.0 + x, c.1 + y)) == Some(&g) && !taken.contains_key(&(c.0 + x, c.1 + y))))
                };
                // Not too far out for a large one. Then it's as large as what there is.
                let found = mine[first..].iter().take(260).find(|c| room(c, w, h)).map(|c| (*c, w, h));
                let Some((c, w, h)) = found.or_else(|| mine.get(first).map(|c| (*c, 1, 1))) else {
                    fits = false;
                    break;
                };
                for x in 0..w {
                    for y in 0..h {
                        taken.insert((c.0 + x, c.1 + y), *i);
                    }
                }
                let (x, y) = corner(c);
                let b = r(x + STREET / 2.0, y + STREET / 2.0, w as f32 * PITCH - STREET, h as f32 * PITCH - STREET);
                let t = if w > 1 { 13.0 } else { 10.4 };
                let strip = r(b.x + 5.0, b.bottom() - t * 1.55 - 5.0, b.w - 10.0, t * 1.55);
                let ghost = p.notes[*i].ghost;
                out.spots[*i] = Spot {
                    at: (b.cx(), b.cy()),
                    shape: Shape::Box(b),
                    tag: Tag::new(strip, t).heavy(600).ink([1.0, 1.0, 1.0, if ghost { 0.6 } else { 0.95 }]),
                    size: b.w.max(b.h),
                };
            }
        }
        if fits {
            break;
        }
        radius += PITCH * 0.25;
    }
    let s = &mut out.shards;
    s.push(Shard::light(0.0, 0.0, radius * 1.45, [0.25, 0.32, 0.50, 0.20]));
    s.push(Shard::disc(0.0, 0.0, radius, [1.0; 4]).as_(1, 0.0));
    for (n, c) in cells.iter().enumerate() {
        if !taken.contains_key(c) {
            let (x, y) = corner(*c);
            let tint = owner.get(c).map_or([0.5; 4], |g| p.sections[*g].colour);
            let grey = mix([0.16, 0.18, 0.22, 1.0], tint, 0.10);
            s.push(
                Shard::cube(x + PITCH / 2.0, y + PITCH / 2.0, DIE / 2.0, DIE / 2.0, with(grey, 0.75)).made(Stuff::Die, n as f32 * 0.377),
            );
        }
    }
    for (i, spot) in out.spots.iter().enumerate() {
        let (Shape::Box(b), n) = (spot.shape, &p.notes[i]) else { continue };
        let c = p.sections[n.group].colour;
        if n.ghost {
            s.push(Shard::rect(b, [0.03, 0.035, 0.05, 0.9]).of(i));
            s.push(Shard::rect(b.grow(-5.0), with(c, 0.5)).frame(1.0).of(i));
        } else {
            s.push(Shard::rect(b, vary(c, n.seed, 0.16)).round(1.5).made(Stuff::Die, luck(n.seed, 9) * 90.0).of(i));
        }
        let t = spot.tag.room;
        s.push(Shard::rect(t, [0.012, 0.016, 0.028, if n.ghost { 0.0 } else { 0.82 }]).round(1.5).of(i));
    }
    // A seam of gold between two sections.
    let gold = rgb(0xE9C27A, 0.95);
    for c in &cells {
        let (x, y) = corner(*c);
        if owner.get(&(c.0 + 1, c.1)).is_some_and(|o| Some(o) != owner.get(c)) {
            s.push(Shard::cube(x + PITCH, y + PITCH / 2.0, 1.1, PITCH / 2.0 + 1.1, gold));
        }
        if owner.get(&(c.0, c.1 + 1)).is_some_and(|o| Some(o) != owner.get(c)) {
            s.push(Shard::cube(x + PITCH / 2.0, y + PITCH, PITCH / 2.0 + 1.1, 1.1, gold));
        }
    }
    for (g, m) in members.iter().enumerate() {
        if m.is_empty() {
            out.grounds.push(Ground { tag: Tag::new(R::default(), 1.0), area: R::default() });
            continue;
        }
        let mine: Vec<(f32, f32)> = owner.iter().filter(|o| *o.1 == g).map(|o| corner(*o.0)).collect();
        let b = mine.iter().fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |b, q| {
            (b.0.min(q.0), b.1.max(q.0 + PITCH), b.2.min(q.1), b.3.max(q.1 + PITCH))
        });
        let sum = mine.iter().fold((0.0, 0.0), |s, q| {
            let (x, y) = (q.0 + PITCH / 2.0, q.1 + PITCH / 2.0);
            let d = x.hypot(y).max(1.0);
            (s.0 + x / d, s.1 + y / d)
        });
        let size = title_size(radius);
        let tag = rim(&p.sections[g].name, radius + size * 0.55, sum.1.atan2(sum.0), size, p.sections[g].colour);
        out.grounds.push(Ground { tag, area: r(b.0, b.2, b.1 - b.0, b.3 - b.2) });
    }
    spread(&mut out.grounds, radius);
    let all = radius + title_size(radius) * 1.8;
    out.bounds = r(-all, -all, all * 2.0, all * 2.0);
    out
}
/// Names around a rim that would touch move apart.
fn spread(l: &mut [Ground], radius: f32) {
    let mut order: Vec<usize> = (0..l.len()).filter(|i| l[*i].tag.bow.is_some()).collect();
    let mid = |g: &Ground| g.tag.bow.unwrap().2.rem_euclid(TAU);
    order.sort_by(|a, b| mid(&l[*a]).total_cmp(&mid(&l[*b])));
    let n = order.len();
    if n < 2 {
        return;
    }
    for _ in 0..60 {
        for k in 0..n {
            let (a, b) = (order[k], order[(k + 1) % n]);
            let half = |g: &Ground| (g.tag.room.w * 0.5 + g.tag.size * 0.5) / radius;
            let gap = (mid(&l[b]) - mid(&l[a])).rem_euclid(TAU);
            let less = half(&l[a]) + half(&l[b]) - gap;
            if less > 0.0 && gap < PI {
                for (i, d) in [(a, -less / 2.0), (b, less / 2.0)] {
                    let bow = l[i].tag.bow.unwrap();
                    let m = bow.2 + d;
                    let low = m.sin() > 0.08;
                    let far = bow.1 - if bow.3 { l[i].tag.size * 0.72 } else { 0.0 } + if low { l[i].tag.size * 0.72 } else { 0.0 };
                    l[i].tag.bow = Some((bow.0, far, m, low));
                    let q = around(M, far, m);
                    l[i].tag.room.x = q.0 - l[i].tag.room.w / 2.0;
                    l[i].tag.room.y = q.1 - l[i].tag.room.h / 2.0;
                }
            }
        }
    }
}

/// The best way to write a name into a pane: how wide, how large, and on how many lines.
fn inside(q: &[(f32, f32); 4], m: (f32, f32), name: &str) -> (f32, f32, u32) {
    // How far the pane reaches to both sides of its middle, at this height.
    let reach = |y: f32| {
        let (mut left, mut right) = (f32::MAX, f32::MIN);
        for k in 0..4 {
            let (a, b) = (q[k], q[(k + 1) % 4]);
            if (a.1 - y) * (b.1 - y) <= 0.0 && (a.1 - b.1).abs() > 0.001 {
                let x = a.0 + (b.0 - a.0) * (y - a.1) / (b.1 - a.1);
                (left, right) = (left.min(x), right.max(x));
            }
        }
        if left > right { 0.0 } else { (m.0 - left).min(right - m.0).max(0.0) }
    };
    let room = |t: f32, lines: u32| {
        let h = t * LINE * lines as f32 / 2.0 - t * 0.22;
        (reach(m.1 - h).min(reach(m.1 + h)).min(reach(m.1)) * 2.0 - 7.0).max(1.0)
    };
    let mut t = 12.0;
    while t > 6.2 {
        for lines in 1..=4 {
            let w = room(t, lines);
            if wraps(name, t, w).is_some_and(|n| n <= lines) {
                return (w + 3.0, t, lines);
            }
        }
        t -= 0.4;
    }
    let lines = (1..=3).max_by(|a, b| (room(t, *a) * *a as f32).total_cmp(&(room(t, *b) * *b as f32))).unwrap();
    (room(t, lines).max(20.0), t, lines)
}

/// Two kinds of rhombs that fill a plane without ever repeating.
pub fn penrose(p: &Plan) -> Laid {
    const EDGE: f32 = 92.0;
    const PHI: f32 = 1.618_034;
    let members = p.members();
    let all = p.notes.len();
    let want = (all as f32 * 1.10 + 12.0).max(24.0);
    // How far it has to reach, then as many cuts as that takes.
    let radius = (want * 0.813 * 0.833 * EDGE * EDGE / PI).sqrt() + EDGE;
    let cuts = ((radius * 1.25 / EDGE).ln() / PHI.ln()).ceil().max(2.0) as i32;
    let start = EDGE * PHI.powi(cuts);
    type P = (f32, f32);
    let mut l: Vec<(bool, P, P, P)> = (0..10)
        .map(|i| {
            let (b, c) = (around(M, start, (2 * i - 1) as f32 * PI / 10.0), around(M, start, (2 * i + 1) as f32 * PI / 10.0));
            if i % 2 == 0 { (false, M, c, b) } else { (false, M, b, c) }
        })
        .collect();
    let on = |a: P, b: P| (a.0 + (b.0 - a.0) / PHI, a.1 + (b.1 - a.1) / PHI);
    let reach = radius + EDGE * 3.0;
    for k in 0..cuts {
        let size = start / PHI.powi(k);
        let mut new = Vec::with_capacity(l.len() * 3);
        for (fat, a, b, c) in l {
            // What's too far out is left out at once.
            if [a, b, c].iter().all(|q| q.0.hypot(q.1) > reach + size) {
                continue;
            }
            if fat {
                let (q, t) = (on(b, a), on(b, c));
                new.extend([(true, t, c, a), (true, q, t, b), (false, t, q, a)]);
            } else {
                let q = on(a, b);
                new.extend([(false, c, q, b), (true, q, c, a)]);
            }
        }
        l = new;
    }
    // Two halves make a rhomb. They have the same middle, give or take what numbers lose on the way.
    fn same<T: Copy>(map: &HashMap<(i32, i32), T>, q: (f32, f32)) -> Option<T> {
        let (x, y) = ((q.0 / 6.0).round() as i32, (q.1 / 6.0).round() as i32);
        (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))).find_map(|(i, j)| map.get(&(x + i, y + j)).copied())
    }
    let key = |q: P| ((q.0 / 6.0).round() as i32, (q.1 / 6.0).round() as i32);
    let mut seen: HashMap<(i32, i32), ()> = HashMap::new();
    let mut tiles: Vec<([P; 4], bool, P)> = vec![];
    for (fat, a, b, c) in l {
        let m = ((b.0 + c.0) / 2.0, (b.1 + c.1) / 2.0);
        if m.0.hypot(m.1) < reach && same(&seen, m).is_none() {
            seen.insert(key(m), ());
            tiles.push(([a, b, (b.0 + c.0 - a.0, b.1 + c.1 - a.1), c], fat, m));
        }
    }
    let far = |t: &([P; 4], bool, P)| t.2.0.hypot(t.2.1);
    tiles.sort_by(|a, b| far(a).total_cmp(&far(b)).then(a.2.0.total_cmp(&b.2.0)));
    let keep = tiles.len().min((want as usize).max(all));
    tiles.truncate(keep + (want.sqrt() * 2.2) as usize);
    // Around the middle, each section takes as many as it has notes.
    let angle = |t: &P| ((t.1 + 0.02).atan2(t.0 + 0.03) + PI / 2.0).rem_euclid(TAU);
    let mut order: Vec<usize> = (0..keep).collect();
    order.sort_by(|a, b| angle(&tiles[*a].2).total_cmp(&angle(&tiles[*b].2)));
    let mut owner = vec![usize::MAX; tiles.len()];
    let mut out = Laid {
        spots: vec![Spot { at: M, shape: Shape::Disc(0.0, 0.0, 1.0), tag: Tag::new(R::default(), 1.0), size: 1.0 }; all],
        ..Default::default()
    };
    let mut note_of = vec![usize::MAX; tiles.len()];
    let (mut at, mut sum) = (0, 0);
    for (g, m) in members.iter().enumerate() {
        sum += m.len();
        let to =
            if sum == all { keep } else { ((sum as f32 / all.max(1) as f32 * keep as f32).round() as usize).max(at + m.len()).min(keep) };
        let mut mine: Vec<usize> = if m.is_empty() { vec![] } else { order[at..to].to_vec() };
        at = if m.is_empty() { at } else { to };
        for t in &mine {
            owner[*t] = g;
        }
        mine.sort();
        for i in m {
            let n = &p.notes[*i];
            // Short ones and names without a note go to the narrow panes.
            let narrow = n.ghost || n.words < 60.0;
            let k = mine.iter().take(7).position(|t| tiles[*t].1 != narrow).unwrap_or(0);
            let t = mine.remove(k);
            note_of[t] = *i;
        }
    }
    let s = &mut out.shards;
    s.push(Shard::light(0.0, 0.0, radius * 1.7, [0.30, 0.34, 0.55, 0.22]));
    let mut edges: HashMap<(i32, i32), (usize, P, P)> = HashMap::new();
    let mut seams = vec![];
    for (k, (q, _, m)) in tiles.iter().enumerate() {
        let i = note_of[k];
        for e in 0..4 {
            let (a, b) = (q[e], q[(e + 1) % 4]);
            let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            match same(&edges, mid) {
                Some(other) if other.0 != owner[k] && other.0 != usize::MAX && owner[k] != usize::MAX => seams.push((a, b)),
                Some(_) => {}
                None => {
                    edges.insert(key(mid), (owner[k], a, b));
                }
            }
        }
        // A little smaller, so the lead shows between them.
        let small = |k: f32| q.map(|c| (m.0 + (c.0 - m.0) * k, m.1 + (c.1 - m.1) * k));
        if i == usize::MAX {
            let c = if owner[k] == usize::MAX { [0.5, 0.55, 0.7, 0.10] } else { with(p.sections[owner[k]].colour, 0.22) };
            s.push(Shard::four(small(0.955), c).as_(4, 1.0));
            continue;
        }
        let n = &p.notes[i];
        let c = p.sections[n.group].colour;
        if n.ghost {
            s.push(Shard::four(small(0.95), with(c, 0.10)).of(i));
            s.push(Shard::four(small(0.90), with(c, 0.60)).as_(4, 1.1).of(i));
        } else {
            let deep = vary(mix(c, [c[0] * c[0], c[1] * c[1], c[2] * c[2], 1.0], 0.35), n.seed, 0.20);
            let tint = if n.hub { mix(deep, [1.0, 0.97, 0.9, 1.0], 0.6) } else { deep };
            s.push(Shard::four(small(0.955), tint).as_(1, luck(n.seed, 2) * 7.0).of(i));
        }
        let (w, t, lines) = inside(q, *m, &n.name);
        // Dark letters on yellow and on pale glass.
        let pale = !n.ghost && (n.hub || c[0] * 0.30 + c[1] * 0.59 + c[2] * 0.11 > 0.76);
        let ink = if pale { rgb(0x0C0B12, 0.95) } else { [1.0, 1.0, 1.0, if n.ghost { 0.6 } else { 0.95 }] };
        let h = t * LINE * lines as f32;
        out.spots[i] = Spot {
            at: *m,
            shape: Shape::Four(small(0.97)),
            tag: Tag::new(r(m.0 - w / 2.0, m.1 - h / 2.0, w, h), t).lines(lines).heavy(650).ink(ink),
            size: 130.0,
        };
    }
    let gold = rgb(0xF0D9A6, 0.95);
    for (a, b) in seams {
        s.push(stroke(a, b, 2.6, gold));
    }
    let edge = tiles[..keep].iter().map(|t| t.0.iter().map(|q| q.0.hypot(q.1)).fold(0.0, f32::max)).fold(0.0, f32::max);
    for (g, m) in members.iter().enumerate() {
        if m.is_empty() {
            out.grounds.push(Ground { tag: Tag::new(R::default(), 1.0), area: R::default() });
            continue;
        }
        let mut b = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        let mut way = (0.0, 0.0);
        for (k, t) in tiles[..keep].iter().enumerate().filter(|t| owner[t.0] == g) {
            let _ = k;
            for q in &t.0 {
                b = (b.0.min(q.0), b.1.max(q.0), b.2.min(q.1), b.3.max(q.1));
            }
            let d = far(t).max(1.0);
            way = (way.0 + t.2.0 / d, way.1 + t.2.1 / d);
        }
        let size = title_size(edge);
        let tag = rim(&p.sections[g].name, edge + size * 0.7, way.1.atan2(way.0), size, p.sections[g].colour);
        out.grounds.push(Ground { tag, area: r(b.0, b.2, b.1 - b.0, b.3 - b.2) });
    }
    spread(&mut out.grounds, edge);
    let all = edge + title_size(edge) * 2.0;
    out.bounds = r(-all, -all, all * 2.0, all * 2.0);
    out
}
