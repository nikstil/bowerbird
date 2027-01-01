//! The themes that lie flat: the painting, the trays with cut stones, and the sheet music.
use super::*;

const NOWHERE: Spot = Spot {
    at: (0.0, 0.0),
    shape: Shape::Disc(0.0, 0.0, 1.0),
    tag: Tag {
        room: R { x: 0.0, y: 0.0, w: 0.0, h: 0.0 },
        size: 1.0,
        lines: 1,
        align: Align::Left,
        turn: 0.0,
        bow: None,
        ink: [1.0; 4],
        heavy: 600,
        plate: false,
    },
    size: 1.0,
};

/// Cuts a field in two, and both again, until each part belongs to one. They keep their order, so a new one changes little.
fn cut(l: &[(usize, f32)], a: R, seed: u32, out: &mut Vec<(usize, R)>) {
    let Some(first) = l.first() else { return };
    if l.len() == 1 {
        out.push((first.0, a));
        return;
    }
    let all: f32 = l.iter().map(|x| x.1).sum();
    // Somewhere near the middle, but never quite there.
    let want = all * between(0.34, 0.66, luck(seed, 1));
    let (mut sum, mut at, mut best) = (0.0, 1, f32::MAX);
    for (k, x) in l.iter().enumerate().take(l.len() - 1) {
        sum += x.1;
        if (sum - want).abs() < best {
            (best, at) = ((sum - want).abs(), k + 1);
        }
    }
    let part: f32 = l[..at].iter().map(|x| x.1).sum::<f32>() / all;
    let (x, y) = if a.w > a.h * 1.12 {
        (r(a.x, a.y, a.w * part, a.h), r(a.x + a.w * part, a.y, a.w * (1.0 - part), a.h))
    } else {
        (r(a.x, a.y, a.w, a.h * part), r(a.x, a.y + a.h * part, a.w, a.h * (1.0 - part)))
    };
    cut(&l[..at], x, seed.wrapping_mul(31).wrapping_add(7), out);
    cut(&l[at..], y, seed.wrapping_mul(17).wrapping_add(3), out);
}
/// One painting with black bars. A field is as large as what you wrote.
pub fn stijl(p: &Plan) -> Laid {
    let members = p.members();
    let ranks = p.ranks();
    let size = |i: usize| {
        let n = &p.notes[i];
        if n.ghost { 4200.0 } else { (5200.0 + 300.0 * n.words.powf(0.62)).min(42000.0) }
    };
    // The name of a section is a field of its own.
    let least = (p.notes.iter().enumerate().map(|(i, _)| size(i)).sum::<f32>() * 1.15 / p.wide.within(1.2, 2.4)).sqrt() * 0.023;
    let title = |g: usize, m: &[usize]| {
        let all = m.iter().map(|i| size(*i)).sum::<f32>();
        let need = (wide(&p.sections[g].name, least) * 1.2 + 20.0) * (least * 3.2);
        (all * 0.09).within(9000.0, 90000.0).max(need.min(all * 0.35)).max(wide(&p.sections[g].name, 20.0) * 62.0)
    };
    let many: Vec<usize> = (0..members.len()).filter(|g| !members[*g].is_empty()).collect();
    let need: Vec<(usize, f32)> =
        many.iter().map(|g| (*g, title(*g, &members[*g]) + members[*g].iter().map(|i| size(*i)).sum::<f32>())).collect();
    let all: f32 = need.iter().map(|n| n.1).sum::<f32>().max(20000.0);
    let h = (all / p.wide.within(1.2, 2.4)).sqrt();
    let canvas = r(0.0, 0.0, all / h, h);
    let mut large = need.clone();
    large.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let mut fields = vec![];
    cut(&large, canvas, 11, &mut fields);
    let mut out = Laid { spots: vec![NOWHERE; p.notes.len()], ..Default::default() };
    out.grounds = vec![Ground { tag: Tag::new(R::default(), 1.0), area: R::default() }; members.len()];
    let s = &mut out.shards;
    let black = [0.004, 0.004, 0.006, 1.0];
    s.push(Shard::rect(canvas.grow(26.0), black).made(Stuff::Plain, 0.0));
    let bone = rgb(0xDDD6C6, 1.0);
    for (g, a) in fields {
        let c = p.sections[g].colour;
        let m = &members[g];
        let mut l: Vec<(usize, f32)> = vec![(usize::MAX, title(g, m))];
        l.extend(m.iter().map(|i| (*i, size(*i))));
        let mut parts = vec![];
        cut(&l, a.grow(-4.5), crate::stars::seed(&p.sections[g].name), &mut parts);
        out.grounds[g].area = a;
        for (i, f) in parts {
            let f = f.grow(-2.6);
            let pad = (f.w.min(f.h) * 0.10).within(5.0, 15.0);
            if i == usize::MAX {
                s.push(Shard::rect(f, bone).made(Stuff::Paint, g as f32));
                let bar = (f.h * 0.09).within(4.0, 15.0);
                s.push(Shard::rect(r(f.x, f.bottom() - bar, f.w, bar), c).made(Stuff::Paint, g as f32 + 0.5));
                let t = ((f.w - pad * 2.0) / wide(&p.sections[g].name, 1.10)).min(f.h * 0.46).within(7.0, 76.0);
                out.grounds[g].tag =
                    Tag::new(r(f.x + pad, f.y + pad * 0.5, f.w - pad * 2.0 + 4.0, t * 1.4), t).left().heavy(800).ink(rgb(0x0B0B0E, 1.0));
                continue;
            }
            let n = &p.notes[i];
            let (fill, dark) = match ranks[i] {
                _ if n.ghost => (rgb(0x0C0D11, 1.0), false),
                _ if n.hub => (bone, true),
                1 => (rgb(0xB4231C, 1.0), false),
                2 => (rgb(0x16429C, 1.0), false),
                3 => (rgb(0xE2AE1B, 1.0), true),
                _ => (
                    match (luck(n.seed, 1) * 12.0) as u32 {
                        0 => mix(rgb(0x2A2D35, 1.0), c, 0.55),
                        1..=3 => rgb(0x30333C, 1.0),
                        4..=7 => rgb(0x22252D, 1.0),
                        _ => rgb(0x191B22, 1.0),
                    },
                    false,
                ),
            };
            s.push(Shard::rect(f, fill).made(Stuff::Paint, luck(n.seed, 2) * 5.0).of(i));
            if n.ghost {
                s.push(Shard::rect(f.grow(-4.0), with(c, 0.5)).frame(1.0).of(i));
            }
            let inner = f.w - pad * 2.0;
            let (t, lines) = best(&n.name, inner, f.h - pad * 1.6, 26.0, 7.4);
            let ink = if dark { rgb(0x0B0B0E, 0.96) } else { [1.0, 0.99, 0.96, if n.ghost { 0.55 } else { 0.94 }] };
            out.spots[i] = Spot {
                at: (f.cx(), f.cy()),
                shape: Shape::Box(f),
                tag: Tag::new(r(f.x + pad, f.y + pad * 0.7, inner, t * LINE * lines as f32), t).left().lines(lines).heavy(700).ink(ink),
                size: f.w.max(f.h * 1.5),
            };
        }
    }
    out.bounds = canvas.grow(40.0);
    out
}

/// Cut stones on dark velvet. The longer a note, the larger its stone.
pub fn gems(p: &Plan) -> Laid {
    const W: f32 = 116.0;
    const H: f32 = 132.0;
    const HEAD: f32 = 44.0;
    const EDGE: f32 = 16.0;
    let members = p.members();
    let many: Vec<usize> = (0..members.len()).filter(|g| !members[*g].is_empty()).collect();
    let grid: Vec<(usize, usize)> = many
        .iter()
        .map(|g| {
            let n = members[*g].len();
            let least = ((wide(&p.sections[*g].name, 20.0) + 30.0) / W).ceil() as usize;
            let across = ((n as f32 * 1.55 * H / W).sqrt().round() as usize).max(least).within(1, n.max(least));
            (across, n.div_ceil(across))
        })
        .collect();
    let mut sizes: Vec<(f32, f32)> = grid.iter().map(|g| (g.0 as f32 * W + EDGE * 2.0, g.1 as f32 * H + EDGE * 2.0 + HEAD)).collect();
    let title = title_over(&sizes, p.wide);
    let head = title * 2.2;
    for s in &mut sizes {
        s.1 += head - HEAD;
    }
    let at = pack(&sizes, 40.0, p.wide);
    let mut out = Laid { spots: vec![NOWHERE; p.notes.len()], ..Default::default() };
    out.grounds = vec![Ground { tag: Tag::new(R::default(), 1.0), area: R::default() }; members.len()];
    let brass = rgb(0xA98A55, 1.0);
    for (k, g) in many.iter().enumerate() {
        let c = p.sections[*g].colour;
        let b = r(at[k].0, at[k].1, sizes[k].0, sizes[k].1);
        let tray = r(b.x, b.y + head, b.w, b.h - head);
        let s = &mut out.shards;
        s.push(Shard::light(b.cx(), b.cy(), b.w.max(b.h) * 0.8, with(c, 0.05)));
        s.push(Shard::rect(tray, mix([0.046, 0.050, 0.068, 1.0], c, 0.045)).made(Stuff::Velvet, 0.0));
        s.push(Shard::rect(tray, brass).frame(2.2).made(Stuff::Metal, 0.0));
        s.push(Shard::rect(tray.grow(-5.0), with(brass, 0.35)).frame(0.8));
        out.grounds[*g] = Ground {
            tag: Tag::new(r(b.x + 1.0, b.y + title * 0.35, b.w - 4.0, title * 1.5), title)
                .left()
                .heavy(700)
                .ink(with(mix(c, [1.0; 4], 0.35), 1.0)),
            area: b,
        };
        for (q, i) in members[*g].iter().enumerate() {
            let n = &p.notes[*i];
            let (x, y) = (tray.x + EDGE + (q % grid[k].0) as f32 * W + W / 2.0, tray.y + EDGE + (q / grid[k].0) as f32 * H + 49.0);
            let size = if n.ghost { 15.0 } else { (12.0 + 1.35 * n.words.sqrt()).within(17.0, 44.0) };
            if n.ghost {
                s.push(Shard::ring(x, y, size, 1.2, with(c, 0.55)).of(*i));
                s.push(Shard::disc(x, y, size - 3.0, [0.0, 0.0, 0.0, 0.45]).of(*i));
            } else {
                s.push(Shard::light(x + 3.0, y + size * 0.55, size * 1.5, [c[0] * 0.5, c[1] * 0.5, c[2] * 0.5, 0.5]).of(*i));
                let cut = [0.0, 1.0, 2.0, 4.0, 5.0, 3.0, 6.0, 7.0][p.sections[*g].kind % 8];
                let stone = if n.hub { [0.90, 0.95, 1.0, 1.0] } else { vary(c, n.seed, 0.26) };
                s.push(
                    Shard::cube(x, y, size * 1.2, size * 1.2, stone)
                        .made(Stuff::Gem, luck(n.seed, 7) * 9.0)
                        .more(if n.hub { 0.0 } else { cut })
                        .of(*i),
                );
                // (The box is a little larger than the stone, because some cuts are longer than they're wide.)
            }
            out.spots[*i] = Spot {
                at: (x, y),
                shape: Shape::Box(r(x - W / 2.0 + 3.0, y - 46.0, W - 6.0, H - 6.0)),
                tag: Tag::new(r(x - W / 2.0 + 7.0, y + 46.0, W - 14.0, 29.0), 10.8).lines(2).heavy(550).ink([
                    1.0,
                    1.0,
                    1.0,
                    if n.ghost { 0.55 } else { 0.90 },
                ]),
                size: W,
            };
        }
    }
    out.bounds = bounds_of(&out.grounds, &out.spots, 30.0);
    out
}

/// Sheet music: a piece for each section, read from left to right. Long notes are long, and the more links, the higher.
pub fn score(p: &Plan) -> Laid {
    const GAP: f32 = 10.0;
    const STAFF: f32 = GAP * 4.0;
    const ROW: f32 = 178.0;
    const HEAD: f32 = 52.0;
    const FROM: f32 = 66.0;
    let members = p.members();
    // How high a note stands comes from how it compares with the others.
    let mut by: Vec<usize> = (0..p.notes.len()).collect();
    by.sort_by_key(|i| (p.notes[*i].links, *i));
    let mut pitch = vec![0i32; p.notes.len()];
    for (k, i) in by.iter().enumerate() {
        pitch[*i] = (k as f32 / p.notes.len().max(1) as f32 * 10.99) as i32 - 1;
    }
    let long = |n: &Note| if n.ghost { 54.0 } else { 56.0 + (n.words / 26.0).min(34.0) };
    let month = |t: i64| (crate::base::civil(t).0, crate::base::civil(t).1);
    let many: Vec<usize> = (0..members.len()).filter(|g| !members[*g].is_empty()).collect();
    // The rows of each piece: which notes, and where each stands.
    let pieces: Vec<(Vec<Vec<(usize, f32)>>, f32)> = many
        .iter()
        .map(|g| {
            let m = &members[*g];
            let all: f32 = m.iter().map(|i| long(&p.notes[*i])).sum();
            let rows = (1..=m.len()).min_by(|a, b| {
                let bad = |n: usize| ((all / n as f32 + FROM + 30.0).max(300.0) / (n as f32 * ROW + HEAD) / 2.6).ln().abs();
                bad(*a).total_cmp(&bad(*b))
            });
            let room = FROM + (all / rows.unwrap_or(1) as f32).max(180.0) + 60.0;
            let mut out: Vec<Vec<(usize, f32)>> = vec![vec![]];
            let mut x = FROM;
            for i in m {
                let w = long(&p.notes[*i]);
                if x + w > room && !out.last().unwrap().is_empty() {
                    out.push(vec![]);
                    x = FROM;
                }
                out.last_mut().unwrap().push((*i, x + w / 2.0));
                x += w;
            }
            (out, room)
        })
        .collect();
    let mut sizes: Vec<(f32, f32)> =
        many.iter().zip(&pieces).map(|(g, q)| (q.1.max(wide(&p.sections[*g].name, 24.0) + 40.0), HEAD + q.0.len() as f32 * ROW)).collect();
    let title = title_over(&sizes, p.wide).max(24.0);
    let head = title * 2.15;
    for s in &mut sizes {
        s.1 += head - HEAD;
    }
    let at = pack(&sizes, 70.0, p.wide);
    let mut out = Laid { spots: vec![NOWHERE; p.notes.len()], ..Default::default() };
    out.grounds = vec![Ground { tag: Tag::new(R::default(), 1.0), area: R::default() }; members.len()];
    let ink = rgb(0xF2EFE6, 1.0);
    for (k, g) in many.iter().enumerate() {
        let c = p.sections[*g].colour;
        let b = r(at[k].0, at[k].1, sizes[k].0, sizes[k].1);
        out.grounds[*g] = Ground {
            tag: Tag::new(r(b.x, b.y + 2.0, b.w, title * 1.42), title).left().heavy(700).ink(with(mix(c, [1.0; 4], 0.35), 1.0)),
            area: b,
        };
        let mut last = None;
        for (n, row) in pieces[k].0.iter().enumerate() {
            let top = b.y + head + n as f32 * ROW + 32.0;
            let end = if n + 1 == pieces[k].0.len() {
                row.last().map_or(b.right(), |l| b.x + l.1 + long(&p.notes[l.0]) / 2.0 + 12.0)
            } else {
                b.right()
            };
            let s = &mut out.shards;
            for l in 0..5 {
                s.push(Shard::cube((b.x + end) / 2.0, top + l as f32 * GAP, (end - b.x) / 2.0, 0.5, with(ink, 0.42)));
            }
            s.push(Shard::cube(b.x + 0.7, top + STAFF / 2.0, 0.7, STAFF / 2.0 + 0.5, with(ink, 0.7)));
            // At the end of the piece a thin and a thick one.
            if n + 1 == pieces[k].0.len() {
                s.push(Shard::cube(end - 7.0, top + STAFF / 2.0, 0.6, STAFF / 2.0 + 0.5, with(ink, 0.8)));
                s.push(Shard::cube(end - 2.0, top + STAFF / 2.0, 2.0, STAFF / 2.0 + 0.5, with(ink, 0.9)));
            } else {
                s.push(Shard::cube(end - 0.6, top + STAFF / 2.0, 0.6, STAFF / 2.0 + 0.5, with(ink, 0.7)));
            }
            out.signs.push(("\u{1D11E}".into(), Tag::new(r(b.x + 8.0, top - 26.0, 40.0, 92.0), 62.0).left().ink(with(ink, 0.95))));
            let y_of = |i: usize| top + STAFF - pitch[i] as f32 * GAP / 2.0;
            // How long each lasts: with a flag, black, hollow, or without a stem.
            let last_ = |i: usize| match p.notes[i].words {
                _ if p.notes[i].ghost => 9,
                w if w < 75.0 => 0,
                w if w < 220.0 => 1,
                w if w < 700.0 => 2,
                _ => 3,
            };
            let mut q = 0;
            while q < row.len() {
                let (i, x) = row[q];
                let note = &p.notes[i];
                let m = month(note.made);
                if note.made > 0 && !note.ghost && last != Some(m) {
                    if last.is_some() && q > 0 {
                        let bar = b.x + x - long(note) / 2.0 - 1.0;
                        s.push(Shard::cube(bar, top + STAFF / 2.0, 0.6, STAFF / 2.0 + 0.5, with(ink, 0.7)));
                    }
                    let name = format!("{} {}", &crate::base::MONTHS[(m.1.max(1) - 1) as usize][..3], m.0);
                    out.signs.push((
                        name,
                        Tag::new(r(b.x + x - long(note) / 2.0 + 3.0, top - 33.0, 90.0, 14.0), 10.0).left().heavy(600).ink(with(c, 0.9)),
                    ));
                    last = Some(m);
                }
                // Up to four short ones in a row hang together.
                let mut group = 1;
                while last_(i) == 0
                    && q + group < row.len()
                    && group < 4
                    && last_(row[q + group].0) == 0
                    && month(p.notes[row[q + group].0].made) == m
                {
                    group += 1;
                }
                let l = &row[q..q + group];
                let mean = l.iter().map(|n| pitch[n.0]).sum::<i32>() as f32 / group as f32;
                let up = mean < 4.0;
                let way = if up { -1.0 } else { 1.0 };
                // The beam over them leans a little.
                let (fy, ty) = (y_of(l[0].0), y_of(l[group - 1].0));
                let lean = ((ty - fy) * 0.3).within(-8.0, 8.0);
                let far = l.iter().map(|n| way * y_of(n.0)).fold(f32::MIN, f32::max) * way + way * 32.0;
                let stem_x = |x: f32| b.x + x + if up { 6.1 } else { -6.1 };
                for (z, (i, x)) in l.iter().enumerate() {
                    let (x0, y) = (b.x + x, y_of(*i));
                    let note = &p.notes[*i];
                    let kind = last_(*i);
                    let head = if note.hub { mix(c, [1.0; 4], 0.1) } else { mix(ink, c, 0.55) };
                    // Lines of its own when it's above or below.
                    let mut k = -2;
                    while k >= pitch[*i] {
                        s.push(Shard::cube(x0, top + STAFF - k as f32 * GAP / 2.0, 11.0, 0.5, with(ink, 0.5)).of(*i));
                        k -= 2;
                    }
                    let mut k = 10;
                    while k <= pitch[*i] {
                        s.push(Shard::cube(x0, top + STAFF - k as f32 * GAP / 2.0, 11.0, 0.5, with(ink, 0.5)).of(*i));
                        k += 2;
                    }
                    if kind == 9 {
                        for t in [0.75, -0.75] {
                            s.push(Shard::cube(x0, y, 6.2, 0.9, with(c, 0.9)).turned(t).of(*i));
                        }
                    } else {
                        let large = if note.hub { 1.35 } else { 1.0 };
                        s.push(Shard::light(x0, y, 19.0 * large, with(c, 0.20)).of(*i));
                        s.push(
                            Shard::cube(x0, y, 7.0 * large, 6.6 * large, head)
                                .made(
                                    Stuff::Head,
                                    if kind == 2 {
                                        1.0
                                    } else if kind == 3 {
                                        2.0
                                    } else {
                                        0.0
                                    },
                                )
                                .of(*i),
                        );
                    }
                    if kind < 3 {
                        let to = if group > 1 { far + lean * (z as f32 / (group - 1) as f32 - 0.5) } else { y + way * 35.0 };
                        s.push(Shard::cube(stem_x(*x), (y + to) / 2.0 - way * 1.0, 0.65, (y - to).abs() / 2.0, head).of(*i));
                        if kind == 0 && group == 1 {
                            let sx = stem_x(*x);
                            s.push(Shard::curve((sx, to), (sx + 2.0, to - way * 9.0), (sx + 9.0, to - way * 18.0), 2.2, head).of(*i));
                        }
                    }
                    // The words under it, by turns higher and lower, so each has room.
                    let low = ((q + z) % 2) as f32;
                    let w = long(note) * 2.0 - 14.0;
                    out.spots[*i] = Spot {
                        at: (x0, y),
                        shape: Shape::Box(r(x0 - long(note) / 2.0 + 2.0, top - 34.0, long(note) - 4.0, STAFF + 92.0)),
                        tag: Tag::new(r(x0 - w / 2.0, top + STAFF + 20.0 + low * 16.0, w, 14.0), 10.6).heavy(550).ink([
                            1.0,
                            1.0,
                            1.0,
                            if note.ghost { 0.55 } else { 0.88 },
                        ]),
                        size: 110.0,
                    };
                }
                if group > 1 {
                    let (a, z) = (stem_x(l[0].1), stem_x(l[group - 1].1));
                    let (y0, y1) = (far - lean * 0.5, far + lean * 0.5);
                    let w = -way * 4.6;
                    s.push(Shard::four([(a - 0.6, y0), (z + 0.6, y1), (z + 0.6, y1 + w), (a - 0.6, y0 + w)], mix(ink, c, 0.55)));
                }
                q += group;
            }
        }
    }
    out.bounds = bounds_of(&out.grounds, &out.spots, 40.0);
    out
}
