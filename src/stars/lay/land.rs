//! The themes seen from far above: the airport at night, and the islands on a sea chart.
use super::*;

/// An airport at night. Every section is a pier, and the planes at its gates are its notes.
pub fn airport(p: &Plan) -> Laid {
    const PIER: f32 = 15.0;
    const BRIDGE: f32 = 15.0;
    const LANE: f32 = 64.0;
    const HALL: f32 = 46.0;
    let members = p.members();
    // A longer note is a larger plane: how long it is.
    let size = |n: &Note| match n.words {
        _ if n.ghost => 56.0,
        _ if n.hub => 118.0,
        w if w >= 700.0 => 118.0,
        w if w >= 180.0 => 92.0,
        w if w >= 70.0 => 74.0,
        _ => 60.0,
    };
    let pitch = |n: &Note| size(n) * 0.90 + 21.0;
    let many: Vec<usize> = (0..members.len()).filter(|g| !members[*g].is_empty()).collect();
    // The gates of a pier, left and right by turns. It ends where it's long enough.
    type Gate = (usize, bool, f32);
    let piers = |most: f32| {
        let mut out: Vec<(usize, Vec<Gate>, f32, f32)> = vec![];
        for g in &many {
            let all: f32 = members[*g].iter().map(|i| pitch(&p.notes[*i])).sum::<f32>() / 2.0;
            let parts = (all / most).ceil().max(1.0);
            let end = all / parts + 30.0;
            let (mut l, mut y, mut w) = (vec![], [0.0f32; 2], 60.0f32);
            for i in &members[*g] {
                let n = &p.notes[*i];
                let side = (y[1] < y[0]) as usize;
                if y[side] + pitch(n) * 0.5 > end && !l.is_empty() {
                    out.push((*g, std::mem::take(&mut l), y[0].max(y[1]), w));
                    (y, w) = ([0.0; 2], 60.0);
                }
                let side = (y[1] < y[0]) as usize;
                l.push((*i, side == 1, y[side] + pitch(n) / 2.0));
                y[side] += pitch(n);
                w = w.max(size(n));
            }
            out.push((*g, l, y[0].max(y[1]), w));
        }
        out
    };
    // Up and down by turns, and as long as it takes for the whole to have the shape of the screen.
    let layout = |most: f32| {
        let l = piers(most);
        let (mut x, mut at, mut up, mut down) = (0.0, vec![], 0.0f32, 0.0f32);
        for pair in l.chunks(2) {
            let half = pair.iter().map(|q| PIER + BRIDGE + q.3).fold(0.0, f32::max);
            at.push(x + half);
            x += half * 2.0 + LANE;
            up = up.max(pair[0].2);
            down = down.max(pair.get(1).map_or(0.0, |q| q.2));
        }
        (l, at, x - LANE, up, down)
    };
    let all: f32 = p.notes.iter().map(pitch).sum::<f32>() / 2.0;
    let best = (0..26).map(|k| 150.0 * 1.19f32.powi(k)).filter(|m| *m < all * 1.3 + 200.0).map(|m| {
        let (_, _, w, up, down) = layout(m);
        let h = up + down + HALL * 2.0 + 420.0;
        ((w / p.wide).max(h), m)
    });
    let most = best.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(400.0, |b| b.1);
    let (l, at, wide_, up, down) = layout(most);
    let mut out = Laid {
        spots: vec![Spot { at: (0.0, 0.0), shape: Shape::Disc(0.0, 0.0, 1.0), tag: Tag::new(R::default(), 1.0), size: 1.0 }; p.notes.len()],
        ..Default::default()
    };
    out.grounds = vec![Ground { tag: Tag::new(R::default(), 1.0), area: R::default() }; members.len()];
    let root = 74.0;
    let (top, low) = (-HALL - root - up - 74.0, HALL + root + down + 74.0);
    let s = &mut out.shards;
    let field = r(-70.0, top, wide_ + 140.0, low - top);
    s.push(Shard::rect(field, [0.036, 0.042, 0.055, 1.0]).round(10.0));
    s.push(Shard::rect(field, [0.60, 0.68, 0.85, 0.07]).made(Stuff::Squares, 46.0).more(0.35));
    // The runway lies below everything.
    let run = r(-170.0, low + 40.0, wide_ + 340.0, 74.0);
    s.push(Shard::rect(run, [0.030, 0.034, 0.044, 1.0]));
    for y in [run.y + 5.0, run.bottom() - 5.0] {
        s.push(Shard::cube(run.cx(), y, run.w / 2.0, 5.0, rgb(0xFFF1D0, 0.95)).made(Stuff::Lamps, 42.0));
    }
    s.push(Shard::line((run.x + 190.0, run.cy()), (run.right() - 190.0, run.cy()), 2.6, [0.92, 0.94, 1.0, 0.62]).dashed(74.0));
    for side in [0.0, 1.0] {
        for k in 0..6 {
            let x = between(run.x + 62.0, run.right() - 62.0, side);
            s.push(Shard::cube(x, run.y + 15.0 + k as f32 * 8.8, 24.0, 2.3, [0.92, 0.94, 1.0, 0.6]));
        }
        let x = between(run.x - 9.0, run.right() + 9.0, side);
        s.push(
            Shard::cube(x, run.cy(), run.h / 2.0, 5.0, rgb(if side == 0.0 { 0x37E08A } else { 0xFF4438 }, 1.0))
                .turned(PI / 2.0)
                .made(Stuff::Lamps, 9.0),
        );
        let n = Tag::new(r(x + if side == 0.0 { 112.0 } else { -172.0 }, run.cy() - 21.0, 60.0, 42.0), 30.0)
            .heavy(700)
            .ink([0.92, 0.94, 1.0, 0.62]);
        out.signs.push((if side == 0.0 { "09" } else { "27" }.into(), n));
    }
    // The way there, with its blue lamps.
    let taxi = rgb(0xF2C230, 0.60);
    let blue = rgb(0x4C7DFF, 0.95);
    for y in [top + 30.0, low - 30.0] {
        s.push(Shard::cube(field.cx(), y, field.w / 2.0 - 20.0, 0.9, taxi));
        for o in [-13.0, 13.0] {
            s.push(Shard::cube(field.cx(), y + o, field.w / 2.0 - 20.0, 3.2, blue).made(Stuff::Lamps, 54.0));
        }
    }
    for x in [field.x + 26.0, field.right() - 26.0] {
        s.push(Shard::cube(x, (low + run.cy()) / 2.0 - 14.0, 0.9, (run.cy() - low) / 2.0 + 16.0, taxi));
        s.push(Shard::cube(x, (top + low) / 2.0, 0.9, (low - top) / 2.0 - 30.0, taxi));
    }
    // The hall in the middle, where all piers begin.
    let hall = r(-22.0, -HALL * 0.62, wide_ + 44.0, HALL * 1.24);
    s.push(Shard::light(hall.cx(), 0.0, hall.w * 0.62, [0.75, 0.80, 1.0, 0.10]));
    let mut piers_: Vec<Shard> = vec![];
    for (n, (g, gates, _, _)) in l.iter().enumerate() {
        let c = p.sections[*g].colour;
        let (x, way) = (at[n / 2], if n % 2 == 0 { -1.0 } else { 1.0 });
        let first = HALL + root - 20.0;
        let y_of = |y: f32| way * (first + y);
        let long = gates.iter().map(|q| q.2 + pitch(&p.notes[q.0]) / 2.0).fold(0.0, f32::max);
        let end = way * (first + long + 4.0);
        let body = if way < 0.0 { r(x - PIER, end, PIER * 2.0, -end) } else { r(x - PIER, 0.0, PIER * 2.0, end) };
        piers_.push(Shard::light(x, (end + way * HALL) / 2.0, long * 0.6 + 90.0, with(c, 0.09)));
        piers_.push(Shard::rect(body, [0.155, 0.17, 0.205, 1.0]).round(4.0).made(Stuff::Metal, 0.0));
        piers_.push(Shard::rect(body.grow(-4.0), [0.085, 0.095, 0.12, 1.0]).round(2.0));
        for o in [-1.0, 1.0] {
            piers_.push(Shard::cube(x + o * (PIER - 2.0), body.cy(), 1.1, body.h / 2.0 - 4.0, with(mix(c, [1.0; 4], 0.25), 0.95)));
        }
        piers_.push(Shard::cube(x, body.cy(), body.h / 2.0 - 8.0, 2.8, rgb(0xFFE7B8, 0.8)).turned(PI / 2.0).made(Stuff::Lamps, 15.0));
        let area = &mut out.grounds[*g].area;
        let reach = gates.iter().map(|q| size(&p.notes[q.0])).fold(60.0, f32::max) + PIER + BRIDGE;
        let mine = r(x - reach, body.y.min(end), reach * 2.0, body.h);
        *area = if area.w > 0.0 { around_both(*area, mine) } else { mine };
        // The name of the pier stands at its end.
        if out.grounds[*g].tag.room.w == 0.0 {
            let t = (reach * 2.0 / wide(&p.sections[*g].name, 1.0)).within(15.0, 26.0);
            let y = end + way * 21.0;
            out.grounds[*g].tag =
                Tag::new(r(x - reach - 20.0, y - t * 0.7, reach * 2.0 + 40.0, t * 1.4), t).heavy(700).ink(with(mix(c, [1.0; 4], 0.3), 1.0));
        }
        for (i, right, y) in gates {
            let note = &p.notes[*i];
            let (long, side) = (size(note), if *right { 1.0 } else { -1.0 });
            let y = y_of(*y) - 7.0;
            let nose = x + side * (PIER + BRIDGE);
            let mid = nose + side * long / 2.0;
            // A yellow line to the gate, and the bridge over it.
            s.push(Shard::cube(mid + side * 6.0, y, long / 2.0 + 10.0, 0.6, with(taxi, if note.ghost { 0.9 } else { 0.5 })).of(*i));
            if note.ghost {
                let q = r(mid - long / 2.0, y - long * 0.40, long, long * 0.80);
                s.push(Shard::rect(q, rgb(0xFF5A4D, 0.55)).frame(1.1).of(*i));
                s.push(Shard::rect(q, rgb(0xFF5A4D, 0.06)).of(*i));
            } else {
                piers_.push(
                    stroke(
                        (x + side * (PIER - 2.0), y - side * way * 5.0),
                        (nose + side * long * 0.10, y - 4.6),
                        4.6,
                        [0.30, 0.33, 0.39, 1.0],
                    )
                    .of(*i),
                );
                s.push(
                    Shard::cube(mid, y + long * 0.035, long * 0.5, long * 0.5, [0.0, 0.0, 0.0, 0.55])
                        .made(Stuff::Plane, 0.0)
                        .turned(if *right { PI } else { 0.0 })
                        .of(*i),
                );
                let out_ = Shard::cube(mid, y, long * 0.5, long * 0.5, mix(c, [1.0; 4], 0.05))
                    .made(Stuff::Plane, 0.0)
                    .turned(if *right { PI } else { 0.0 })
                    .of(*i);
                piers_.push(out_);
                // Red on its left, green on its right, white at the tail.
                let wing = long * 0.44;
                let back = mid + side * long * 0.21;
                for (o, hex) in [(-1.0, 0xFF4438), (1.0, 0x37E08A)] {
                    piers_.push(Shard::light(back, y + side * -o * wing, 6.5, rgb(hex, 0.95)).of(*i));
                }
                piers_.push(Shard::light(mid + side * long * 0.47, y, 6.0, [1.0, 1.0, 1.0, 0.9]).of(*i));
            }
            let w = long + 26.0;
            out.spots[*i] = Spot {
                at: (mid, y),
                shape: Shape::Box(r(mid - long / 2.0 - 4.0, y - long * 0.45 - 1.0, long + 8.0, long * 0.90 + 18.0)),
                tag: Tag::new(r(mid - w / 2.0 + side * 6.0, y + long * 0.45 + 1.0, w, 14.0), 10.4).heavy(600).ink([
                    1.0,
                    1.0,
                    1.0,
                    if note.ghost { 0.55 } else { 0.92 },
                ]),
                size: long * 1.4,
            };
        }
    }
    let s = &mut out.shards;
    s.extend(piers_);
    s.push(Shard::rect(hall, [0.19, 0.21, 0.25, 1.0]).round(5.0).made(Stuff::Metal, 0.0));
    s.push(Shard::rect(hall.grow(-5.0), [0.10, 0.11, 0.14, 1.0]).round(3.0));
    for o in [-0.34, 0.0, 0.34] {
        s.push(Shard::cube(hall.cx(), hall.h * o, hall.w / 2.0 - 14.0, 3.4, rgb(0xFFE7B8, 0.9)).made(Stuff::Lamps, 17.0));
    }
    out.bounds = r(run.x - 24.0, top - 12.0, run.w + 48.0, run.bottom() - top + 30.0);
    out
}

/// The nearest notes decide how far a point of the sea is from land. Smooth, so bays and capes come by themselves.
struct Coast {
    cells: HashMap<(i32, i32), Vec<(f32, f32)>>,
    seed: u32,
}
impl Coast {
    const CELL: f32 = 130.0;
    fn of(l: &[(f32, f32)], seed: u32) -> Coast {
        let mut cells: HashMap<(i32, i32), Vec<(f32, f32)>> = HashMap::new();
        for q in l {
            cells.entry(((q.0 / Self::CELL).floor() as i32, (q.1 / Self::CELL).floor() as i32)).or_default().push(*q);
        }
        Coast { cells, seed }
    }
    fn rough(&self, x: f32, y: f32) -> f32 {
        let (ix, iy) = (x.floor(), y.floor());
        let (fx, fy) = (x - ix, y - iy);
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let at = |a: f32, b: f32| luck(self.seed ^ (a as i32 as u32).wrapping_mul(73_856_093), (b as i32 as u32).wrapping_mul(19_349_663));
        between(between(at(ix, iy), at(ix + 1.0, iy), sx), between(at(ix, iy + 1.0), at(ix + 1.0, iy + 1.0), sx), sy) - 0.5
    }
    fn far(&self, x: f32, y: f32) -> f32 {
        let (cx, cy) = ((x / Self::CELL).floor() as i32, (y / Self::CELL).floor() as i32);
        let mut sum = 0.0;
        for i in -1..=1 {
            for j in -1..=1 {
                for q in self.cells.get(&(cx + i, cy + j)).into_iter().flatten() {
                    sum += (-(x - q.0).hypot(y - q.1) / 15.0).exp();
                }
            }
        }
        let d = if sum < 1e-9 { 320.0 } else { -15.0 * sum.ln() };
        d + self.rough(x * 0.018, y * 0.018) * 34.0 + self.rough(x * 0.05, y * 0.05) * 15.0 + self.rough(x * 0.13, y * 0.13) * 5.0
    }
}
/// A sea chart. Every section is an island, and with every note it gets more land.
pub fn islands(p: &Plan) -> Laid {
    const APART: f32 = 60.0;
    const SHORE: f32 = 70.0;
    let members = p.members();
    let many: Vec<usize> = (0..members.len()).filter(|g| !members[*g].is_empty()).collect();
    // The towns of each island, from the middle outwards, in a shape of its own.
    let towns: Vec<Vec<(f32, f32)>> = many
        .iter()
        .map(|g| {
            let seed = crate::stars::seed(&p.sections[*g].name);
            let (long, lean) = (1.0 + 0.45 * luck(seed, 1), (luck(seed, 2) - 0.5) * 1.1);
            (0..members[*g].len())
                .map(|k| {
                    let (d, a) = (APART * (k as f32 + 0.35).sqrt(), k as f32 * 2.399_963 + luck(seed, 3) * TAU);
                    let (x, y) = (d * a.cos() * long, d * a.sin() / long.sqrt());
                    (x * lean.cos() - y * lean.sin(), x * lean.sin() + y * lean.cos())
                })
                .collect()
        })
        .collect();
    let boxes: Vec<R> = towns
        .iter()
        .map(|t| {
            let b =
                t.iter().fold((f32::MAX, f32::MIN, f32::MAX, f32::MIN), |b, q| (b.0.min(q.0), b.1.max(q.0), b.2.min(q.1), b.3.max(q.1)));
            r(b.0, b.2, b.1 - b.0, b.3 - b.2).grow(SHORE + 26.0)
        })
        .collect();
    let sizes: Vec<(f32, f32)> =
        many.iter().zip(&boxes).map(|(g, b)| (b.w.max(wide(&p.sections[*g].name, 30.0) + 30.0), b.h + 52.0)).collect();
    let at = pack(&sizes, 44.0, p.wide);
    let mut out = Laid {
        spots: vec![Spot { at: (0.0, 0.0), shape: Shape::Disc(0.0, 0.0, 1.0), tag: Tag::new(R::default(), 1.0), size: 1.0 }; p.notes.len()],
        ..Default::default()
    };
    out.grounds = vec![Ground { tag: Tag::new(R::default(), 1.0), area: R::default() }; members.len()];
    let (w, h) =
        many.iter().enumerate().fold((400.0f32, 220.0f32), |b, (k, _)| (b.0.max(at[k].0 + sizes[k].0), b.1.max(at[k].1 + sizes[k].1)));
    let sheet = r(0.0, 0.0, w, h).grow(56.0);
    let ink = rgb(0xD9B98A, 1.0);
    let s = &mut out.shards;
    s.push(Shard::rect(sheet, rgb(0x0A1A26, 1.0)).made(Stuff::Land, 0.5));
    let mut x: f32 = (sheet.x / 240.0).ceil() * 240.0;
    while x < sheet.right() {
        s.push(Shard::cube(x, sheet.cy(), 0.5, sheet.h / 2.0, with(ink, 0.10)));
        x += 240.0;
    }
    let mut y = (sheet.y / 240.0).ceil() * 240.0;
    while y < sheet.bottom() {
        s.push(Shard::cube(sheet.cx(), y, sheet.w / 2.0, 0.5, with(ink, 0.10)));
        y += 240.0;
    }
    let fine = if p.notes.len() > 2500 { 12.0 } else { 7.0 };
    let waves: &[f32] = if p.notes.len() > 2500 { &[7.0, 17.0, 31.0] } else { &[5.0, 11.5, 19.5, 29.5, 42.0] };
    let mut roads: Vec<Shard> = vec![];
    for (k, g) in many.iter().enumerate() {
        let c = p.sections[*g].colour;
        let b = boxes[k];
        let (ox, oy) = (at[k].0 + sizes[k].0 / 2.0 - b.cx(), at[k].1 + 46.0 - b.y);
        let coast = Coast::of(&towns[k], crate::stars::seed(&p.sections[*g].name));
        let area = b.grow(46.0);
        let (nx, ny) = ((area.w / fine).ceil() as usize + 1, (area.h / fine).ceil() as usize + 1);
        let far: Vec<f32> =
            (0..nx * ny).map(|q| coast.far(area.x + (q % nx) as f32 * fine, area.y + (q / nx) as f32 * fine) - SHORE).collect();
        let point = |x: f32, y: f32| (area.x + x * fine + ox, area.y + y * fine + oy);
        // The land itself, in rows. It's the same colour everywhere, so the parts can lie over each other.
        let land = mix(rgb(0x1E2A2C, 1.0), c, 0.13);
        for y in 0..ny - 1 {
            let mut from = None;
            for x in 0..nx - 1 {
                let v = [far[y * nx + x], far[y * nx + x + 1], far[(y + 1) * nx + x + 1], far[(y + 1) * nx + x]];
                let inside = v.iter().filter(|v| **v < 0.0).count();
                if inside == 4 {
                    from.get_or_insert(x);
                }
                if let Some(f) = from.filter(|_| inside < 4 || x + 2 == nx) {
                    let to = if inside == 4 { x + 1 } else { x };
                    let (a, b) = (point(f as f32, y as f32), point(to as f32, y as f32 + 1.0));
                    s.push(Shard::rect(r(a.0, a.1, b.0 - a.0, b.1 - a.1).grow(0.7), land).made(Stuff::Land, 1.0));
                    from = None;
                }
                if inside == 0 || inside == 4 {
                    continue;
                }
                // At the shore only a part of the cell is land.
                let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                let mut poly: Vec<(f32, f32)> = vec![];
                for e in 0..4 {
                    let (a, b) = (v[e], v[(e + 1) % 4]);
                    let (p0, p1) = (corners[e], corners[(e + 1) % 4]);
                    if a < 0.0 {
                        poly.push(point(x as f32 + p0.0, y as f32 + p0.1));
                    }
                    if (a < 0.0) != (b < 0.0) {
                        let t = a / (a - b);
                        poly.push(point(x as f32 + between(p0.0, p1.0, t), y as f32 + between(p0.1, p1.1, t)));
                    }
                }
                for t in (1..poly.len() - 1).step_by(2) {
                    let q = [poly[0], poly[t], poly[t + 1], *poly.get(t + 2).unwrap_or(&poly[t + 1])];
                    let m = q.iter().fold((0.0, 0.0), |m, c| (m.0 + c.0 / 4.0, m.1 + c.1 / 4.0));
                    s.push(Shard::four(q.map(|c| (c.0 + (c.0 - m.0) * 0.16, c.1 + (c.1 - m.1) * 0.16)), land).as_(5, 1.0));
                }
            }
        }
        // The coast, and the lines of the water that get fainter further out.
        for (n, level) in [0.0].iter().chain(waves).enumerate() {
            let c = if n == 0 { with(mix(ink, [1.0; 4], 0.25), 1.0) } else { with(ink, 0.52 * 0.70f32.powi(n as i32 - 1)) };
            let width = if n == 0 { 1.7 } else { 0.75 };
            for y in 0..ny - 1 {
                for x in 0..nx - 1 {
                    let v = [far[y * nx + x], far[y * nx + x + 1], far[(y + 1) * nx + x + 1], far[(y + 1) * nx + x]].map(|v| v - level);
                    let mut cut: [(f32, f32); 4] = [(0.0, 0.0); 4];
                    let mut many = 0;
                    let corners = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
                    for e in 0..4 {
                        let (a, b) = (v[e], v[(e + 1) % 4]);
                        if (a < 0.0) != (b < 0.0) {
                            let (p0, p1, t) = (corners[e], corners[(e + 1) % 4], a / (a - b));
                            cut[many] = point(x as f32 + between(p0.0, p1.0, t), y as f32 + between(p0.1, p1.1, t));
                            many += 1;
                        }
                    }
                    for q in (0..many.saturating_sub(1)).step_by(2) {
                        s.push(stroke(cut[q], cut[q + 1], width, c));
                    }
                }
            }
        }
        let here: HashMap<usize, (f32, f32)> = members[*g].iter().zip(&towns[k]).map(|(i, t)| (*i, (t.0 + ox, t.1 + oy))).collect();
        // Roads between notes that are linked, the shortest first, and never a second way.
        let mut ways: Vec<(f32, usize, usize)> = p
            .links
            .iter()
            .filter_map(|(a, b)| {
                let (x, y) = (here.get(a)?, here.get(b)?);
                Some(((x.0 - y.0).hypot(x.1 - y.1), *a, *b))
            })
            .filter(|w| w.0 < 190.0)
            .collect();
        ways.sort_by(|a, b| a.0.total_cmp(&b.0).then((a.1, a.2).cmp(&(b.1, b.2))));
        let mut part: HashMap<usize, usize> = HashMap::new();
        fn root(part: &mut HashMap<usize, usize>, mut i: usize) -> usize {
            while let Some(n) = part.get(&i).copied().filter(|n| *n != i) {
                i = n;
            }
            i
        }
        for (_, a, b) in ways {
            let (x, y) = (root(&mut part, a), root(&mut part, b));
            if x != y {
                part.insert(x, y);
                let (q, t) = (here[&a], here[&b]);
                let bow = (luck(a as u32, b as u32) - 0.5) * 0.3;
                let m = ((q.0 + t.0) / 2.0 - (t.1 - q.1) * bow, (q.1 + t.1) / 2.0 + (t.0 - q.0) * bow);
                roads.push(Shard::curve(q, m, t, 1.0, with(ink, 0.30)));
            }
        }
        for i in &members[*g] {
            let n = &p.notes[*i];
            let (x, y) = here[i];
            let light = mix(c, [1.0, 0.97, 0.9, 1.0], 0.35);
            let dark = rgb(0x0E1719, 1.0);
            // A hamlet, a village, a town, a city and a capital.
            let size = match n.words {
                _ if n.ghost => 5.0,
                _ if n.hub => 11.5,
                w if w >= 600.0 => 10.0,
                w if w >= 200.0 => 7.6,
                w if w >= 80.0 => 5.6,
                _ => 4.2,
            };
            if n.ghost {
                roads.push(Shard::disc(x, y, size + 1.5, land).of(*i));
                roads.push(Shard::ring(x, y, size, 1.0, with(light, 0.75)).of(*i));
            } else {
                roads.push(Shard::light(x, y, size * 3.2, with(c, 0.30)).of(*i));
                if n.hub || n.words >= 600.0 {
                    roads.push(Shard::cube(x, y, size, size, dark).of(*i));
                    roads.push(Shard::cube(x, y, size, size, light).frame(1.7).of(*i));
                    roads.push(Shard::disc(x, y, size * 0.52, light).of(*i));
                } else {
                    roads.push(Shard::disc(x, y, size, dark).of(*i));
                    roads.push(Shard::ring(x, y, size - 0.7, 1.5, light).of(*i));
                    if n.words >= 80.0 {
                        roads.push(Shard::disc(x, y, size * 0.45, light).of(*i));
                    }
                }
            }
            let t = if size > 9.0 { 12.4 } else { 10.6 };
            out.spots[*i] = Spot {
                at: (x, y),
                shape: Shape::Disc(x, y, 22.0),
                tag: Tag::new(r(x - 52.0, y + size + 2.5, 104.0, t * 2.5), t)
                    .lines(2)
                    .heavy(if size > 7.0 { 700 } else { 550 })
                    .ink(with(mix(ink, [1.0; 4], 0.72), if n.ghost { 0.55 } else { 0.96 })),
                size: 120.0,
            };
        }
        let t = (b.w / wide(&p.sections[*g].name, 1.2)).within(19.0, 44.0);
        out.grounds[*g] = Ground {
            tag: Tag::new(r(at[k].0, at[k].1 + 30.0 - t * 0.9, sizes[k].0, t * 1.4), t)
                .heavy(600)
                .ink(with(mix(c, [1.0, 0.97, 0.9, 1.0], 0.40), 1.0)),
            area: r(b.x + ox, b.y + oy - 34.0, b.w, b.h + 34.0),
        };
    }
    s.extend(roads);
    // The edge of the sheet, measured in black and white.
    for (a, n) in [(sheet.grow(-5.0), 1.0), (sheet.grow(-15.0), 1.0), (sheet, 1.6)] {
        s.push(Shard::rect(a, with(ink, 0.75)).frame(n));
    }
    let step = 60.0f32;
    for side in [0, 1] {
        let mut x = sheet.x + 15.0;
        let mut on = true;
        while x < sheet.right() - 15.0 {
            let w = step.min(sheet.right() - 15.0 - x);
            if on {
                s.push(Shard::rect(r(x, if side == 0 { sheet.y + 5.0 } else { sheet.bottom() - 15.0 }, w, 10.0), with(ink, 0.55)));
            }
            (x, on) = (x + step, !on);
        }
        let mut y = sheet.y + 15.0;
        on = false;
        while y < sheet.bottom() - 15.0 {
            let h = step.min(sheet.bottom() - 15.0 - y);
            if on {
                s.push(Shard::rect(r(if side == 0 { sheet.x + 5.0 } else { sheet.right() - 15.0 }, y, 10.0, h), with(ink, 0.55)));
            }
            (y, on) = (y + step, !on);
        }
    }
    out.bounds = sheet.grow(16.0);
    out
}
