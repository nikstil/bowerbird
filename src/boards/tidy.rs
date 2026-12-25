//! Puts what's on a board in order: pictures in even rows, linked cards as a tree, notes spread out by their links.
use super::*;
use crate::base::Within;

/// The room between two things.
const GAP: f32 = 20.0;

/// Tidies some things, or everything if there are none. What's in a frame stays in its frame.
pub fn tidy(b: &mut Board, only: &[String]) {
    let chosen: Vec<usize> = (0..b.nodes.len()).filter(|i| only.is_empty() || only.contains(&b.nodes[*i].id)).collect();
    let frames: Vec<usize> = chosen.iter().copied().filter(|i| b.nodes[*i].is_frame()).collect();
    let mut inside = std::collections::HashSet::new();
    for f in &frames {
        let l: Vec<usize> = b.inside(*f).into_iter().filter(|i| !b.nodes[*i].is_frame()).collect();
        if l.is_empty() {
            continue;
        }
        let from = (b.nodes[*f].at.x + GAP, b.nodes[*f].at.y + GAP);
        arrange(b, &l, from, Some(b.nodes[*f].at.w - GAP * 2.0));
        let space = l.iter().map(|i| b.nodes[*i].at).reduce(around).unwrap();
        let at = &mut b.nodes[*f].at;
        *at = r(at.x, at.y, space.right() + GAP - at.x, space.bottom() + GAP - at.y);
        inside.extend(l);
    }
    // Then the frames themselves, and everything that isn't in one.
    let free: Vec<usize> = chosen.iter().copied().filter(|i| !frames.contains(i) && !inside.contains(i)).collect();
    if let Some(space) = free.iter().map(|i| b.nodes[*i].at).reduce(around) {
        arrange(b, &free, (space.x, space.y), None);
    }
    if frames.len() > 1 {
        let space = frames.iter().map(|i| b.nodes[*i].at).reduce(around).unwrap();
        let was: Vec<R> = b.nodes.iter().map(|n| n.at).collect();
        let held: Vec<(usize, Vec<usize>)> = frames.iter().map(|f| (*f, b.inside(*f))).collect();
        shelves(b, &frames, (space.x, space.y), None, GAP * 3.0);
        for (f, l) in held {
            let (dx, dy) = (b.nodes[f].at.x - was[f].x, b.nodes[f].at.y - was[f].y);
            for i in l.into_iter().filter(|i| !frames.contains(i)) {
                b.nodes[i].at = was[i].moved(dx, dy);
            }
        }
    }
    apart(b, &frames, &free);
}
/// Frames and loose things don't lie on top of each other afterwards.
fn apart(b: &mut Board, frames: &[usize], free: &[usize]) {
    let (Some(a), Some(c)) = (frames.iter().map(|i| b.nodes[*i].at).reduce(around), free.iter().map(|i| b.nodes[*i].at).reduce(around))
    else {
        return;
    };
    if a.meets(&c) {
        let dy = a.bottom() + GAP * 3.0 - c.y;
        for i in free {
            b.nodes[*i].at.y += dy;
        }
    }
}
fn arrange(b: &mut Board, l: &[usize], at: (f32, f32), wide: Option<f32>) {
    let linked = |i: usize| {
        b.edges.iter().any(|e| {
            (e.from.0 == b.nodes[i].id || e.to.0 == b.nodes[i].id)
                && l.iter().any(|j| *j != i && (b.nodes[*j].id == e.from.0 || b.nodes[*j].id == e.to.0))
        })
    };
    let (tree_, rest): (Vec<usize>, Vec<usize>) = l.iter().copied().partition(|i| linked(*i));
    let (pics, cards): (Vec<usize>, Vec<usize>) = rest.into_iter().partition(|i| b.nodes[*i].picture().is_some());
    let mut y = at.1;
    let mut under = |b: &Board, l: &[usize]| {
        if let Some(s) = l.iter().map(|i| b.nodes[*i].at).reduce(around) {
            y = s.bottom() + GAP * 2.0;
        }
        y
    };
    let mut from = at;
    if !tree_.is_empty() {
        tree(b, &tree_, from);
        from.1 = under(b, &tree_);
    }
    if !pics.is_empty() {
        rows(b, &pics, from, wide);
        from.1 = under(b, &pics);
    }
    if !cards.is_empty() {
        shelves(b, &cards, from, wide, GAP);
    }
}
/// In the order you'd read them in.
pub fn in_order(b: &Board, l: &[usize]) -> Vec<usize> {
    let mut l = l.to_vec();
    l.sort_by(|x, y| b.nodes[*x].at.y.total_cmp(&b.nodes[*y].at.y));
    let mut out: Vec<usize> = vec![];
    while !l.is_empty() {
        // A row is everything that begins above the middle of the highest one.
        let first = b.nodes[l[0]].at;
        let (mut row, rest): (Vec<usize>, Vec<usize>) = l.into_iter().partition(|i| b.nodes[*i].at.y < first.y + first.h * 0.5);
        row.sort_by(|x, y| b.nodes[*x].at.x.total_cmp(&b.nodes[*y].at.x));
        out.extend(row);
        l = rest;
    }
    out
}
/// Pictures next to each other in rows of the same width, each picture whole.
fn rows(b: &mut Board, l: &[usize], (x0, y0): (f32, f32), wide: Option<f32>) {
    let l = in_order(b, l);
    let shape = |b: &Board, i: usize| b.nodes[i].at.w / b.nodes[i].at.h;
    let mut tall: Vec<f32> = l.iter().map(|i| b.nodes[*i].at.h).collect();
    tall.sort_by(f32::total_cmp);
    let h = tall[tall.len() / 2].within(140.0, 420.0);
    let area: f32 = l.iter().map(|i| (h * shape(b, *i) + GAP) * (h + GAP)).sum();
    let wide = wide.unwrap_or(0.0).max((area * 1.65).sqrt()).max(h * 1.2);
    // A little wider or narrower, so that the last row is as full as it can be.
    let left = |wide: f32| {
        let mut w = 0.0;
        for i in &l {
            w += h * shape(b, *i) + if w > 0.0 { GAP } else { 0.0 };
            if w >= wide {
                w = 0.0;
            }
        }
        if w == 0.0 { 0.0 } else { 1.0 - w / wide }
    };
    let wide = (0..=16)
        .map(|k| wide * (0.84 + k as f32 * 0.025))
        .min_by(|a, b| (left(*a) + (a / wide - 1.0).abs() * 0.3).total_cmp(&(left(*b) + (b / wide - 1.0).abs() * 0.3)))
        .unwrap();
    let (mut row, mut y): (Vec<usize>, f32) = (vec![], y0);
    let mut before = h;
    let mut place = |b: &mut Board, row: &[usize], y: &mut f32, last: bool| {
        let sum: f32 = row.iter().map(|i| shape(b, *i)).sum();
        let mut rh = (wide - GAP * (row.len() - 1) as f32) / sum;
        if last && rh > before * 1.12 {
            // It would be much higher than the others, so it stays short.
            rh = before;
        }
        before = rh;
        let mut x = x0;
        for i in row {
            let w = rh * shape(b, *i);
            b.nodes[*i].at = r(x, *y, w, rh);
            x += w + GAP;
        }
        *y += rh + GAP;
    };
    for i in l {
        row.push(i);
        let w: f32 = row.iter().map(|i| h * shape(b, *i)).sum::<f32>() + GAP * (row.len() - 1) as f32;
        if w >= wide {
            place(b, &row, &mut y, false);
            row.clear();
        }
    }
    if !row.is_empty() {
        place(b, &row, &mut y, true);
    }
}
/// Cards in columns of the same width, each under the shortest one.
fn shelves(b: &mut Board, l: &[usize], (x0, y0): (f32, f32), wide: Option<f32>, gap: f32) {
    let l = in_order(b, l);
    let cw = l.iter().map(|i| b.nodes[*i].at.w).fold(0.0, f32::max);
    let area: f32 = l.iter().map(|i| (cw + gap) * (b.nodes[*i].at.h + gap)).sum();
    let cols = match wide {
        Some(w) => ((w + gap) / (cw + gap)).floor(),
        None => ((area * 1.5).sqrt() / (cw + gap)).round(),
    }
    .within(1.0, l.len() as f32) as usize;
    let mut end = vec![y0; cols];
    for i in l {
        let c = (0..cols).min_by(|a, b| end[*a].total_cmp(&end[*b])).unwrap();
        let h = b.nodes[i].at.h;
        (b.nodes[i].at.x, b.nodes[i].at.y) = (x0 + c as f32 * (cw + gap), end[c]);
        end[c] += h + gap;
    }
}
/// Linked cards as a tree from left to right: what a line goes to stands behind where it comes from.
fn tree(b: &mut Board, l: &[usize], (x0, y0): (f32, f32)) {
    let index: HashMap<&str, usize> = l.iter().map(|i| (b.nodes[*i].id.as_str(), *i)).collect();
    let mut next: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut into: std::collections::HashSet<usize> = Default::default();
    for e in &b.edges {
        if let (Some(f), Some(t)) = (index.get(e.from.0.as_str()), index.get(e.to.0.as_str()))
            && f != t
        {
            next.entry(*f).or_default().push(*t);
            into.insert(*t);
        }
    }
    let order = in_order(b, l);
    for v in next.values_mut() {
        v.sort_by_key(|i| order.iter().position(|o| o == i));
        v.dedup();
    }
    let mut seen: std::collections::HashSet<usize> = Default::default();
    let mut place: Vec<(usize, R)> = vec![];
    /// Puts one and all that follow it. Returns how high that is.
    fn put(
        b: &Board,
        i: usize,
        x: f32,
        y: f32,
        next: &HashMap<usize, Vec<usize>>,
        seen: &mut std::collections::HashSet<usize>,
        place: &mut Vec<(usize, R)>,
    ) -> f32 {
        seen.insert(i);
        let n = b.nodes[i].at;
        let kids: Vec<usize> = next.get(&i).into_iter().flatten().copied().filter(|k| !seen.contains(k)).collect();
        for k in &kids {
            seen.insert(*k);
        }
        let (mut ky, from) = (y, place.len());
        for k in &kids {
            ky += put(b, *k, x + n.w + 90.0, ky, next, seen, place) + GAP;
        }
        let all = (ky - GAP - y).max(0.0);
        let h = all.max(n.h);
        // A single thing with few behind it stands in the middle of them, and the other way round.
        if n.h > all {
            for p in &mut place[from..] {
                p.1.y += (n.h - all) / 2.0;
            }
        }
        place.push((i, r(x, y + (h - n.h) / 2.0, n.w, n.h)));
        h
    }
    let mut y = y0;
    // First those that nothing leads to; then whatever goes round in a circle.
    for round in 0..2 {
        for i in &order {
            if !seen.contains(i) && (round == 1 || !into.contains(i)) {
                y += put(b, *i, x0, y, &next, &mut seen, &mut place) + GAP * 2.5;
            }
        }
    }
    for (i, at) in place {
        b.nodes[i].at = at;
    }
}

/// Spreads everything out as if the lines were springs and the cards pushed each other away.
pub fn spread(b: &mut Board) {
    let n = b.nodes.len();
    if n == 0 {
        return;
    }
    let index: HashMap<String, usize> = b.nodes.iter().enumerate().map(|(i, n)| (n.id.clone(), i)).collect();
    let lines: Vec<(usize, usize)> = b.edges.iter().filter_map(|e| Some((*index.get(&e.from.0)?, *index.get(&e.to.0)?))).collect();
    // They begin on a spiral, so it always comes out the same.
    let mut p: Vec<(f32, f32)> = (0..n)
        .map(|i| {
            let (a, d) = (i as f32 * 2.399963, 170.0 * (i as f32 + 0.5).sqrt());
            (d * a.cos(), d * a.sin())
        })
        .collect();
    let steps = 260;
    for step in 0..steps {
        let heat = 1.0 - step as f32 / steps as f32;
        let mut f = vec![(0.0f32, 0.0f32); n];
        for i in 0..n {
            for j in i + 1..n {
                let (dx, dy) = (p[i].0 - p[j].0, (p[i].1 - p[j].1) * 1.35);
                let d2 = (dx * dx + dy * dy).max(400.0);
                let push = 95_000.0 / d2;
                let d = d2.sqrt();
                let (fx, fy) = (dx / d * push, dy / d * push);
                f[i].0 += fx;
                f[i].1 += fy;
                f[j].0 -= fx;
                f[j].1 -= fy;
            }
            // Nothing floats away.
            f[i].0 -= p[i].0 * 0.012;
            f[i].1 -= p[i].1 * 0.02;
        }
        for (i, j) in &lines {
            let (dx, dy) = (p[*j].0 - p[*i].0, p[*j].1 - p[*i].1);
            let d = dx.hypot(dy).max(1.0);
            let pull = (d - 380.0) * 0.045;
            let (fx, fy) = (dx / d * pull, dy / d * pull);
            f[*i].0 += fx;
            f[*i].1 += fy;
            f[*j].0 -= fx;
            f[*j].1 -= fy;
        }
        let most = 60.0 * heat + 2.0;
        for i in 0..n {
            let k = f[i].0.hypot(f[i].1).max(0.001);
            let s = (k.min(most)) / k;
            p[i].0 += f[i].0 * s;
            p[i].1 += f[i].1 * s;
        }
    }
    // As wide as a screen, not as round as it came out.
    let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
    for q in &p {
        lo = (lo.0.min(q.0), lo.1.min(q.1));
        hi = (hi.0.max(q.0), hi.1.max(q.1));
    }
    let wider = ((hi.1 - lo.1 + 200.0) * 1.75 / (hi.0 - lo.0 + 260.0)).within(1.0, 2.0);
    for (n, (x, y)) in b.nodes.iter_mut().zip(p.into_iter().map(|(x, y)| (x * wider, y))) {
        (n.at.x, n.at.y) = (x - n.at.w / 2.0, y - n.at.h / 2.0);
    }
    unstack(b);
}
/// Moves cards apart until none lies on another.
fn unstack(b: &mut Board) {
    for _ in 0..80 {
        let mut moved = false;
        for i in 0..b.nodes.len() {
            for j in i + 1..b.nodes.len() {
                let (p, q) = (b.nodes[i].at.grow(GAP), b.nodes[j].at);
                if !p.meets(&q) {
                    continue;
                }
                moved = true;
                let (ox, oy) = ((p.w + q.w) / 2.0 - (p.cx() - q.cx()).abs(), (p.h + q.h) / 2.0 - (p.cy() - q.cy()).abs());
                if ox < oy {
                    let d = ox / 2.0 * if p.cx() < q.cx() { 1.0 } else { -1.0 };
                    b.nodes[i].at.x -= d;
                    b.nodes[j].at.x += d;
                } else {
                    let d = oy / 2.0 * if p.cy() < q.cy() { 1.0 } else { -1.0 };
                    b.nodes[i].at.y -= d;
                    b.nodes[j].at.y += d;
                }
            }
        }
        if !moved {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clear(b: &Board) -> bool {
        (0..b.nodes.len()).all(|i| {
            (i + 1..b.nodes.len())
                .all(|j| b.nodes[i].is_frame() || b.nodes[j].is_frame() || !b.nodes[i].at.grow(-1.0).meets(&b.nodes[j].at))
        })
    }
    #[test]
    fn pictures_come_in_even_rows() {
        let mut b = Board::default();
        for i in 0..14 {
            let w = [320.0, 180.0, 420.0, 240.0][i % 4];
            b.nodes.push(Node::new(What::File(format!("p{i}.png"), String::new()), r((i % 3) as f32 * 50.0, i as f32 * 30.0, w, 240.0)));
        }
        let shapes: Vec<f32> = b.nodes.iter().map(|n| n.at.w / n.at.h).collect();
        tidy(&mut b, &[]);
        assert!(clear(&b));
        for (n, s) in b.nodes.iter().zip(shapes) {
            assert!((n.at.w / n.at.h - s).abs() < 0.01, "a picture lost its shape");
        }
        // All rows but the last end at the same place.
        let end = b.nodes.iter().map(|n| n.at.right()).fold(0.0, f32::max);
        let mut rows: Vec<(i32, f32)> = vec![];
        for n in &b.nodes {
            let y = n.at.y.round() as i32;
            match rows.iter_mut().find(|r| r.0 == y) {
                Some(r) => r.1 = r.1.max(n.at.right()),
                None => rows.push((y, n.at.right())),
            }
        }
        rows.sort_by_key(|r| r.0);
        assert!(rows.len() > 1 && rows[..rows.len() - 1].iter().all(|r| (r.1 - end).abs() < 1.0));
    }
    #[test]
    fn a_tree_and_a_web_have_nothing_on_top_of_each_other() {
        let mut b = Board::default();
        for i in 0..12 {
            b.nodes.push(Node::new(What::Text(i.to_string()), r(0.0, 0.0, 200.0, 60.0 + (i % 3) as f32 * 40.0)));
        }
        for i in 1..12 {
            let e = Edge::new((b.nodes[(i - 1) / 3].id.clone(), None), (b.nodes[i].id.clone(), None));
            b.edges.push(e);
        }
        let mut web = b.clone();
        tidy(&mut b, &[]);
        assert!(clear(&b));
        assert!(b.nodes[1].at.x > b.nodes[0].at.right(), "what follows stands behind it");
        spread(&mut web);
        assert!(clear(&web));
    }
    #[test]
    fn what_is_in_a_frame_stays_there() {
        let mut b = Board::default();
        b.nodes.push(Node::new(What::Frame("A".into()), r(0.0, 0.0, 500.0, 400.0)));
        for i in 0..4 {
            b.nodes.push(Node::new(What::Text("x".into()), r(20.0 + i as f32 * 90.0, 30.0 + i as f32 * 20.0, 180.0, 80.0)));
        }
        b.nodes.push(Node::new(What::Text("outside".into()), r(700.0, 0.0, 180.0, 80.0)));
        tidy(&mut b, &[]);
        assert!(clear(&b));
        assert_eq!(b.inside(0), vec![1, 2, 3, 4]);
    }
}
