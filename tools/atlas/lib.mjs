// Tools for drawing figures like the ones in old star atlases: smooth outlines, details, and lines for shade.
export const TAU = Math.PI * 2, { sin, cos, PI, sqrt, hypot, atan2, abs, min, max, floor } = Math;
export const lerp = (a, b, t) => a + (b - a) * t;
export function rng(seed) { let s = seed >>> 0; return () => { s = (s + 0x6D2B79F5) >>> 0; let t = s; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; }; }
// A smooth line through points, as many short straight ones.
export function curve(pts, closed = false, step = 6) {
  const n = pts.length, out = [], at = i => closed ? pts[(i + n) % n] : pts[max(0, min(n - 1, i))];
  for (let i = 0; i < (closed ? n : n - 1); i++) {
    const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    // centripetal, so it never makes loops
    const k = (p, q) => max(1e-4, sqrt(hypot(p[0] - q[0], p[1] - q[1]))), t1 = k(a, b), t2 = k(b, c), t3 = k(c, d);
    const m = (j) => {
      const m1 = (c[j] - b[j] + t2 * ((b[j] - a[j]) / t1 - (c[j] - a[j]) / (t1 + t2))), m2 = (c[j] - b[j] + t2 * ((d[j] - c[j]) / t3 - (d[j] - b[j]) / (t2 + t3)));
      return [m1, m2];
    };
    const [mx, my] = [m(0), m(1)], long = hypot(c[0] - b[0], c[1] - b[1]), s = max(2, Math.ceil(long / step * 2));
    for (let q = 0; q < s; q++) {
      const t = q / s, h1 = 2 * t ** 3 - 3 * t ** 2 + 1, h2 = t ** 3 - 2 * t ** 2 + t, h3 = -2 * t ** 3 + 3 * t ** 2, h4 = t ** 3 - t ** 2;
      out.push([h1 * b[0] + h2 * mx[0] + h3 * c[0] + h4 * mx[1], h1 * b[1] + h2 * my[0] + h3 * c[1] + h4 * my[1]]);
    }
  }
  if (!closed) out.push(pts[n - 1]);
  return out;
}
export const arc = (x, y, r, a0, a1, ry = r, n = max(4, Math.ceil(abs(a1 - a0) * sqrt(max(r, ry)) * 1.1))) => Array.from({ length: n + 1 }, (_, i) => { const a = lerp(a0, a1, i / n); return [x + r * cos(a), y + ry * sin(a)]; });
export const ring = (x, y, r, ry = r) => arc(x, y, r, 0, TAU, ry);
export const mirror = l => l.map(([x, y]) => [-x, y]);
export const turn = (l, deg, x = 0, y = 0) => { const a = deg * PI / 180, c = cos(a), s = sin(a); return l.map(([px, py]) => [x + (px - x) * c - (py - y) * s, y + (px - x) * s + (py - y) * c]); };
export const move = (l, dx, dy, k = 1) => l.map(([x, y]) => [x * k + dx, y * k + dy]);
export const inside = (poly, x, y) => { let on = false; for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) { const [a, b] = poly[i], [c, d] = poly[j]; if (b > y !== d > y && x < (c - a) * (y - b) / (d - b) + a) on = !on; } return on; };
// Where a straight line runs inside a shape: pairs of places along it.
export function runs(polys, p, dir) {
  const hits = [];
  for (const poly of polys) for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
    const [ax, ay] = poly[j], [bx, by] = poly[i], ex = bx - ax, ey = by - ay, det = dir[0] * ey - dir[1] * ex;
    if (abs(det) < 1e-9) continue;
    const t = ((ax - p[0]) * ey - (ay - p[1]) * ex) / det, s = ((ax - p[0]) * dir[1] - (ay - p[1]) * dir[0]) / det;
    if (s >= 0 && s < 1) hits.push(t);
  }
  hits.sort((a, b) => a - b);
  const out = []; for (let i = 0; i + 1 < hits.length; i += 2) if (hits[i + 1] - hits[i] > 0.4) out.push([hits[i], hits[i + 1]]);
  return out;
}
// Lines for shade: parallel ones across a shape. from/to: which part of the way across (0 to 1), may depend on the place along the shape.
export function shade(poly, deg, gap, { from = 0, to = 1, wild = 0.12, seed = 1, holes = [], skip = () => false, inset = 0.8 } = {}) {
  const a = deg * PI / 180, d = [cos(a), sin(a)], n = [-d[1], d[0]], rand = rng(seed), out = [];
  const polys = [poly, ...holes]; let lo = 1e9, hi = -1e9;
  for (const [x, y] of poly) { const k = x * n[0] + y * n[1]; lo = min(lo, k); hi = max(hi, k); }
  for (let k = lo + gap * 0.5; k < hi; k += gap) {
    const t = (k - lo) / (hi - lo);
    for (const [s, e] of runs(polys, [n[0] * k, n[1] * k], d)) {
      const f = typeof from === 'function' ? from(t) : from, g = typeof to === 'function' ? to(t) : to, w = e - s;
      let a0 = s + w * (f <= 0 ? 0 : max(0, f + (rand() - 0.5) * wild)), a1 = s + w * (g >= 1 ? 1 : min(1, g + (rand() - 0.5) * wild));
      if (f <= 0) a0 += inset; if (g >= 1) a1 -= inset;
      if (a1 - a0 < 0.9 || skip(t)) continue;
      out.push([[n[0] * k + d[0] * a0, n[1] * k + d[1] * a0], [n[0] * k + d[0] * a1, n[1] * k + d[1] * a1]]);
    }
  }
  return out;
}
// Keeps only what's inside (or outside) a shape.
export function cut(line, poly, keep = true) {
  const out = []; let now = [];
  for (let i = 0; i < line.length - 1; i++) {
    const [a, b] = [line[i], line[i + 1]], n = max(1, Math.ceil(hypot(b[0] - a[0], b[1] - a[1]) / 0.7));
    for (let k = 0; k <= n; k++) {
      const p = [lerp(a[0], b[0], k / n), lerp(a[1], b[1], k / n)];
      if (inside(poly, p[0], p[1]) === keep) now.push(p); else { if (now.length > 1) out.push(now); now = []; }
    }
  }
  if (now.length > 1) out.push(now);
  return out.map(thin);
}
// Leaves out points that a straight line would hit anyway.
export function thin(l, far = 0.07) {
  if (l.length < 3) return l;
  let worst = 0, at = 0; const [a, b] = [l[0], l[l.length - 1]], dx = b[0] - a[0], dy = b[1] - a[1], long = hypot(dx, dy);
  for (let i = 1; i < l.length - 1; i++) { const d = long < 1e-6 ? hypot(l[i][0] - a[0], l[i][1] - a[1]) : abs((l[i][0] - a[0]) * dy - (l[i][1] - a[1]) * dx) / long; if (d > worst) { worst = d; at = i; } }
  return worst <= far ? [a, b] : [...thin(l.slice(0, at + 1), far).slice(0, -1), ...thin(l.slice(at), far)];
}
export const length = l => { let s = 0; for (let i = 1; i < l.length; i++) s += hypot(l[i][0] - l[i - 1][0], l[i][1] - l[i - 1][1]); return s; };
// A place along a line, and which way it goes there.
export function along(l, t) {
  let left = length(l) * t;
  for (let i = 1; i < l.length; i++) { const d = hypot(l[i][0] - l[i - 1][0], l[i][1] - l[i - 1][1]); if (left <= d || i === l.length - 1) { const k = d ? min(1, left / d) : 0; return { x: lerp(l[i - 1][0], l[i][0], k), y: lerp(l[i - 1][1], l[i][1], k), a: atan2(l[i][1] - l[i - 1][1], l[i][0] - l[i - 1][0]) }; } left -= d; }
}
// A band around a line, whose width may change: its two sides.
export function band(l, width, n = 60) {
  const a = [], b = [];
  for (let i = 0; i <= n; i++) { const t = i / n, p = along(l, t), w = width(t); a.push([p.x + sin(p.a) * w, p.y - cos(p.a) * w]); b.push([p.x - sin(p.a) * w, p.y + cos(p.a) * w]); }
  return [a, b];
}
export const star = (x, y, r, n, inner = 0.4, a = -PI / 2) => Array.from({ length: n * 2 + 1 }, (_, i) => { const q = a + i * PI / n, k = i % 2 ? r * inner : r; return [x + cos(q) * k, y + sin(q) * k]; });
const num = v => { const s = (Math.round(v * 10) / 10).toString(); return s.replace(/^(-?)0\./, '$1.'); };
export function path(lines, closed = false) {
  let s = '';
  for (const l of lines) {
    let [x, y] = [Math.round(l[0][0] * 10) / 10, Math.round(l[0][1] * 10) / 10]; s += `M${num(x)} ${num(y)}l`;
    s += l.slice(1).map(p => { const [a, b] = [Math.round(p[0] * 10) / 10, Math.round(p[1] * 10) / 10], o = `${num(a - x)} ${num(b - y)}`; x = a; y = b; return o; }).join(' ').replace(/ -/g, '-');
    if (closed) s += 'z';
  }
  return s;
}
