import * as L from './lib.mjs';
const { TAU, PI, sin, cos, sqrt, lerp, curve, arc, ring, mirror, turn, move, shade, cut, band, along, star, inside, rng, hypot, atan2, max, min } = L;
const both = l => [...l, ...l.map(mirror)];
const F = {};
// A star like on a compass rose: every point has a light and a dark side.
export function facets(x, y, r, n, inner, a, bold, fine, hatch, gap = 1.3) {
  const p = star(x, y, r, n, inner, a); bold.push(p);
  for (let i = 0; i < n; i++) { const tip = p[i * 2], side = p[i * 2 + 1]; if (fine) fine.push([[x, y], tip]); if (hatch) hatch.push(...shade([[x, y], tip, side], (a + i * TAU / n) * 180 / PI + 90, gap, { inset: 0.25 })); }
}

// Places: a tower on a rock in the sea, with the moon behind it.
F.tower = () => {
  const bold = [], fine = [], hatch = [], rand = rng(5);
  const rock = curve([[-70, 80], [-64, 66], [-52, 60], [-46, 48], [-34, 44], [-27, 33], [-10, 31], [14, 32], [28, 33], [36, 43], [48, 47], [54, 58], [66, 63], [73, 80]]);
  const body = [[-20, 33], [-15.5, -30], [15.5, -30], [20, 33]], drum = [[-11, -44], [-10.5, -61], [10.5, -61], [11, -44]];
  const roof = [[-15, -60], [0, -94], [15, -60]];
  bold.push(rock, [[-20, 33], [-15.5, -30]], [[15.5, -30], [20, 33]], [[-11, -44], [-10.5, -60]], [[11, -44], [10.5, -60]], [...roof, roof[0]]);
  // the walk around the top, with its teeth
  bold.push([[-15.5, -30], [-21, -36], [21, -36], [15.5, -30], [-15.5, -30]]);
  const teeth = [[-21, -36], [-21, -45]]; for (let i = 0; i < 5; i++) { const x = -21 + i * 9.2; teeth.push([x, -45], [x + 5.2, -45]); if (i < 4) teeth.push([x + 5.2, -40.5], [x + 9.2, -40.5]); } teeth.push([21, -45], [21, -36]); bold.push(teeth);
  for (let i = 0; i < 5; i++) fine.push([[-13 + i * 6.5, -30], [-17 + i * 8.5, -36]]);
  // a flag
  bold.push([[0, -94], [0, -108]]); bold.push(curve([[0, -107], [8, -109], [15, -105], [24, -107]]), curve([[0, -99], [8, -101], [15, -97.5], [19, -98.5]]), [[24, -107], [18.5, -103], [19, -98.5]]);
  // a turret at its side
  bold.push([[16.8, -12], [16.8, -14], [32, -14], [32, 6], [25, 17], [18.9, 20]], [[14.8, -14], [24.4, -38], [34, -14], [14.8, -14]]); fine.push([[18.2, 6], [32, 6]], [[17.4, -10], [32, -10]]);
  const turret = [[17, -14], [32, -14], [32, 6], [25, 17], [18.9, 20]];
  // windows and the door
  const win = (x, y, w, h) => [[x - w, y + h], [x - w, y], ...arc(x, y, w, PI, TAU), [x + w, y + h], [x - w, y + h]];
  const holes = [win(-3, -16, 3, 8), win(2.5, 6, 3, 8), win(0, -52, 2.6, 5), win(25, -4, 2.2, 5)]; bold.push(...holes); for (const h of holes) hatch.push(...shade(h, 90, 1.3, { inset: 0.3 }));
  const door = win(-6.5, 24, 5, 9.4); bold.push(door); hatch.push(...shade(door, 90, 1.5));
  // steps down to the water
  let x = -7, y = 35; for (let i = 0; i < 9; i++) { const w = 5 + i * 1.1; fine.push([[x - w, y], [x + w, y]]); x += [-3, -4, -3, 1, 4, 5, 4, 2, 0][i]; y += 4.9; }
  // shade
  hatch.push(...shade(body, 0, 2.3, { from: t => 0.60 + 0.1 * sin(t * 9), holes, wild: 0.16, seed: 3 }), ...shade(drum, 0, 2.1, { from: 0.55, holes, seed: 4 }), ...shade(turret, 0, 2.2, { from: 0.5, holes, seed: 6 }));
  for (let i = 1; i < 9; i++) { const k = i / 9; hatch.push([[0 + 15 * (k * 2 - 1) * 0.12, -90 + 2], [15 * (k * 2 - 1), -60.6]].map(([a, b], j) => j ? [a, b] : [a, -94 + 34 * (k > 0.5 ? 0.14 : 0.42)])); }
  for (let i = 1; i < 6; i++) { const k = i / 6; hatch.push([[24.4 + 9.6 * (k * 2 - 1) * (k > 0.5 ? 0.25 : 0.5), k > 0.5 ? -32 : -26], [24.4 + 9.6 * (k * 2 - 1), -14.6]]); }
  // stones
  for (const [sx, sy] of [[-14, -20], [-12, -4], [-15.5, 8], [-9, 14], [-16, 22], [6, -22], [8, 24], [-13.5, -12]]) fine.push([[sx, sy + 3], [sx, sy], [sx + 4.4, sy]]);
  const land = [...rock, [73, 80]], sea = 80;
  hatch.push(...shade(land, 14, 2.7, { from: t => 0.74 - 0.05 * sin(t * 13), wild: 0.12, seed: 8 }), ...shade(land, 14, 2.7, { from: t => 0.40 + 0.03 * sin(t * 11), to: t => 0.52 + 0.04 * sin(t * 9), wild: 0.10, seed: 9, skip: t => t < 0.42 }), ...shade(land, 14, 2.7, { to: t => 0.10 + 0.04 * sin(t * 15), wild: 0.08, seed: 10 }));
  for (const l of [[[-52, 60], [-44, 66], [-46, 74]], [[-34, 44], [-26, 54], [-30, 62], [-24, 72]], [[36, 43], [30, 54], [36, 62]], [[54, 58], [48, 66], [52, 74]]]) fine.push(curve(l));
  for (const [y0, a, b] of [[80, -92, 92], [86, -80, 84], [92, -58, 66], [97, -32, 40]]) { const l = []; for (let q = a; q <= b; q += 2) l.push([q, y0 + 1.5 * sin(q * 0.33 + y0)]); (y0 === 80 ? bold : fine).push(l); }
  // the moon
  const moon = [...arc(-52, -48, 25, 0.62, TAU - 1.1), ...arc(-42, -53, 21, TAU - 1.35, 0.88 - 0, 21).reverse().slice(0, 0)];
  const m1 = arc(-52, -50, 24, -0.95 + TAU * 0, 0.95 - TAU, 24), m2 = arc(-36.5, -50, 19.7, -1.72, 1.72 - TAU, 19.7);
  const crescent = [...arc(-54, -50, 24, 0.9, TAU - 0.9), ...arc(-37.4, -50, 18.8, TAU - 1.62, 1.62)]; bold.push([...crescent, crescent[0]]); hatch.push(...shade(crescent, 0, 2.1, { to: 0.42, seed: 2 }));
  return { shape: [[[-20, 33], [-15.5, -30], [-21, -36], [-21, -45], [-11, -45], [-10.5, -60], [-15, -60], [0, -94], [15, -60], [10.5, -60], [11, -45], [21, -45], [21, -36], [15.5, -30], [16.8, -14], [24.4, -38], [34, -14], [32, 6], [25, 17], [19, 20], [20, 33]], land, crescent, curve([[0, -107], [8, -109], [15, -105], [24, -107]]).concat([[18.5, -103]], curve([[0, -99], [8, -101], [15, -97.5], [19, -98.5]]).reverse())], bold, fine, hatch,
    stars: [[0, -94], [-21, -45], [21, -45], [24.4, -38], [0, -52], [2.5, 6], [-46, 48], [54, 58], [-72, -34], [-6.5, 24], [-33, -34], [32, 6], [-70, 80], [73, 80], [24, -107], [0, -16]] };
};

// Characters: somebody on the road, with a staff and a light.
F.wanderer = () => {
  const bold = [], fine = [], hatch = [];
  const hood = curve([[1, -84], [-9, -80], [-17, -68], [-19, -55], [-17, -44]]), hoodR = curve([[1, -84], [11, -77], [18, -65], [19, -52], [15, -42]]);
  const face = curve([[2, -72], [-7, -66], [-10, -55], [-6, -44], [3, -39], [11, -45], [13, -56], [9, -67]], true);
  const left = curve([[-17, -44], [-28, -36], [-35, -22], [-38, 0], [-43, 32], [-52, 66], [-58, 86]]), right = curve([[15, -42], [27, -33], [34, -14], [39, 14], [46, 48], [58, 80]]);
  const hem = curve([[-58, 86], [-44, 90], [-36, 84], [-22, 91], [-8, 86], [6, 92], [22, 86], [38, 89], [58, 80]]);
  const cloak = [...left, ...hem, ...right.slice().reverse(), ...hoodR.slice().reverse().reverse().reverse(), ...hood];
  bold.push(hood, hoodR, [...face, face[0]], left, right, hem);
  hatch.push(...shade(face, 0, 1.7, { inset: 0.4, holes: [star(2, -55, 7.4, 4, 0.3).slice(0, -1)] }), ...shade(face, 90, 1.7, { inset: 0.4, holes: [star(2, -55, 7.4, 4, 0.3).slice(0, -1)] }));
  bold.push(star(2, -55, 6.4, 4, 0.3));
  // the edge of the hood, the clasp, the collar
  fine.push(curve([[3, -78], [-9, -71], [-14, -57], [-11, -44], [-3, -36]]), curve([[3, -78], [13, -71], [17, -57], [14, -44], [5, -36]]));
  bold.push(ring(1.5, -33, 3.6)); fine.push(ring(1.5, -33, 1.6));
  bold.push(curve([[-17, -44], [-8, -36], [-2, -33]]), curve([[15, -42], [9, -36], [5, -33]]));
  // the arm that holds the staff
  const arm = curve([[-29, -32], [-44, -20], [-60, -11]]).concat(curve([[-60, -11], [-63, -4], [-61, 4]]), curve([[-61, 4], [-58, 20], [-50, 33], [-43, 38]])); bold.push(arm); fine.push(curve([[-60, -11], [-57, -3], [-61, 4]]));
  const sleeve = [...arm, [-41, 20], [-38, 0], [-34, -24]]; hatch.push(...shade(sleeve, 34, 2.1, { from: t => 0.56 + 0.1 * sin(t * 14), seed: 12, wild: 0.2 }));
  fine.push(curve([[-57, -3], [-50, 10], [-46, 26]]), curve([[-52, -13], [-44, 2], [-42, 16]]));
  bold.push(curve([[-64, 0], [-71, -3], [-74, -8], [-69, -12], [-62, -9], [-59, -4]]));
  for (const k of [0, 1, 2]) fine.push(curve([[-73.5 + k * 0.4, -8 + k * 2.9], [-68, -7.4 + k * 2.9]]));
  // the staff, with a hook and a light
  const sx = -68; bold.push([[sx - 1.6, -80], [sx - 1.6, -11]], [[sx + 1.6, -80], [sx + 1.6, -12]], [[sx - 1.6, -1], [sx - 1.6, 92]], [[sx + 1.6, 2], [sx + 1.6, 92]], [[sx - 1.6, 92], [sx + 1.6, 92]]);
  bold.push(curve([[sx - 1.6, -80], [sx - 2, -94], [sx + 9, -103], [sx + 21, -98], [sx + 23, -87], [sx + 17, -82]]), curve([[sx + 1.6, -80], [sx + 2, -91], [sx + 9, -98], [sx + 17, -95], [sx + 19, -88], [sx + 17, -82]]));
  const lx = sx + 18; bold.push([[lx, -82], [lx, -77]], [[lx - 7, -70], [lx, -77], [lx + 7, -70], [lx - 7, -70]], [[lx - 6, -70], [lx - 7.5, -54], [lx + 7.5, -54], [lx + 6, -70]], [[lx - 8.5, -54], [lx + 8.5, -54], [lx + 6, -50.5], [lx - 6, -50.5], [lx - 8.5, -54]]);
  fine.push([[lx, -70], [lx, -66]], [[lx - 3, -70], [lx - 3.6, -54]], [[lx + 3, -70], [lx + 3.6, -54]]); bold.push(star(lx, -61.5, 4.2, 4, 0.34));
  for (let i = 0; i < 16; i++) { const a = i / 16 * TAU + 0.1; if (sin(a) < -0.8) continue; hatch.push([[lx + cos(a) * 12, -62 + sin(a) * 13], [lx + cos(a) * (i % 2 ? 17 : 21), -62 + sin(a) * (i % 2 ? 18 : 22)]]); }
  // folds, and their shade
  const folds = [[[-6, -30], [-14, 6], [-20, 48], [-22, 90]], [[-14, -36], [-26, -4], [-33, 40], [-40, 87]], [[4, -29], [2, 12], [-4, 52], [-8, 86]], [[8, -31], [15, 6], [18, 46], [22, 86]], [[12, -37], [25, -8], [32, 34], [42, 87]]].map(l => curve(l)); bold.push(folds[2]); fine.push(folds[0], folds[1], folds[3], folds[4]);
  const body = [...left, ...hem, ...right.slice().reverse()];
  for (const f of folds) for (let i = 0; i < 34; i++) { const t = 0.10 + i / 34 * 0.88, p = along(f, t), w = 2 + 8 * t * (0.65 + 0.35 * sin(i * 1.9)); hatch.push([[p.x + 0.8, p.y], [p.x + w, p.y - w * 0.32]]); }
  for (let i = 0; i < 40; i++) { const t = 0.05 + i / 40 * 0.93, p = along(right, t), w = 4 + 9 * t * (0.7 + 0.3 * sin(i * 2.3)); hatch.push([[p.x - 0.9, p.y], [p.x - w, p.y + w * 0.3]]); }
  for (let i = 0; i < 18; i++) { const t = 0.08 + i / 18 * 0.86, p = along(hoodR, t); hatch.push([[p.x - 0.8, p.y], [p.x - 3.5 - 1.5 * sin(i * 1.7), p.y + 1]]); }
  fine.push(...[[[-48, 82], [-40, 80.5]], [[30, 82], [40, 82]]]);
  for (const [y, a, b] of [[95, -84, 78], [100, -56, 50]]) { const l = []; for (let q = a; q <= b; q += 3) l.push([q, y + 0.9 * sin(q * 0.21 + y)]); fine.push(l); }
  return { shape: [[...left, ...hem, ...right.slice().reverse(), ...hoodR.slice().reverse(), ...hood], [...arm, [-41, 20], [-38, 0], [-34, -24]]], bold, fine, hatch, stars: [[2, -55], [sx + 9, -101], [1.5, -33], [-60, -4], [lx, -61.5], [34, -14], [-58, 86], [58, 80], [1, -84], [-4, 52], [46, 48], [-43, 32], [6, 92], [sx, 92], [-35, -22], [15, 6]] };
};

// Factions: a banner.
F.banner = () => {
  const bold = [], fine = [], hatch = [];
  const wave = (y, k) => { const l = []; for (let i = 0; i <= 24; i++) { const x = lerp(-46, 46, i / 24); l.push([x, y + k * sin(i / 24 * TAU * 1.5 + 0.4)]); } return l; };
  const top = wave(-62, 1.6), side = curve([[46, -62], [44, -30], [47, 4], [44, 40], [46, 64]]), sideL = curve([[-46, -62], [-44, -30], [-47, 4], [-44, 40], [-46, 64]]);
  const bottom = curve([[46, 64], [38, 80], [34, 95]]).concat(curve([[34, 95], [22, 80], [15, 62]]), curve([[15, 62], [8, 82], [0, 101]]), curve([[0, 101], [-8, 82], [-15, 62]]), curve([[-15, 62], [-22, 80], [-34, 95]]), curve([[-34, 95], [-38, 80], [-46, 64]]));
  const cloth = [...top, ...side, ...bottom, ...sideL.slice().reverse()]; bold.push([...cloth, cloth[0]]);
  // pole, bar and cords
  bold.push([[-58, -70], [58, -70], [58, -66], [-58, -66], [-58, -70]], ring(-61.5, -68, 3.6), ring(61.5, -68, 3.6), [[-2, -70], [-2, -88]], [[2, -70], [2, -88]], [[-2, -66], [-2, -62]], [[2, -66], [2, -62]]);
  const tip = [[0, -110], [-5.5, -97], [-2, -89], [2, -89], [5.5, -97], [0, -110]]; bold.push(tip); fine.push([[0, -108], [0, -90]]); hatch.push(...shade(tip, 0, 1.6, { from: 0.5 }));
  for (let i = 0; i < 7; i++) { const x = -42 + i * 14; fine.push([[x - 2.4, -62], [x - 2.4, -71.5], [x + 2.4, -71.5], [x + 2.4, -62]]); }
  for (const s of [-1, 1]) { bold.push(curve([[s * 58, -66], [s * 66, -46], [s * 60, -26], [s * 66, -12]])); const t = [[s * 66 - 3, -12], [s * 66 + 3, -12], [s * 66 + 4.6, 6], [s * 66 - 4.6, 6]]; bold.push([...t, t[0]]); for (let i = 0; i < 5; i++) fine.push([[s * 66 - 2.2 + i * 1.1, -11], [s * 66 - 3.6 + i * 1.8, 6]]); }
  // a border, and the sun and moon in the middle
  const inner = (y0, y1) => [curve([[-39, y0], [-37.4, -28], [-40, 4], [-37.4, 40], [-38.6, y1]]), curve([[39, y0], [37.4, -28], [40, 4], [37.4, 40], [38.6, y1]])];
  fine.push(...inner(-53, 58)); fine.push(wave(-54, 1.3).filter(p => Math.abs(p[0]) < 39)); fine.push([[-38.6, 58], [38.6, 58]]);
  const cx = 0, cy = 2; bold.push(ring(cx, cy, 26), ring(cx, cy, 15.5)); fine.push(ring(cx, cy, 23.6));
  for (let i = 0; i < 16; i++) { const a = i / 16 * TAU, w = 0.10; fine.push([[cx + cos(a - w) * 16.4, cy + sin(a - w) * 16.4], [cx + cos(a) * 22.4, cy + sin(a) * 22.4], [cx + cos(a + w) * 16.4, cy + sin(a + w) * 16.4]]); }
  facets(cx, cy, 13.4, 4, 0.36, -PI / 2, bold, fine, hatch); facets(cx, cy, 8.6, 4, 0.5, -PI / 4, fine, null, null);
  const tri = y => { const l = []; for (let i = 0; i <= 12; i++) l.push([-36 + i * 6, y + (i % 2 ? -5 : 0)]); return l; }; fine.push(tri(-42), [[-37.6, -40.2], [37.6, -40.2]], [[-37.6, -49], [37.6, -49]], tri(53), [[-37.8, 46], [37.8, 46]], [[-37.8, 54.6], [37.8, 54.6]]);
  for (const x of [-34, 0, 34]) { bold.push(ring(x, 76 + (x ? 0 : 5), 3.4)); }
  // folds
  const hole = [ring(cx, cy, 27)], clothP = cloth;
  hatch.push(...shade(clothP, 0, 2.5, { from: t => 0.86 + 0.04 * sin(t * 20), seed: 3, wild: 0.06, holes: hole }), ...shade(clothP, 0, 2.5, { from: 0, to: t => 0.07 + 0.03 * sin(t * 17), seed: 4, wild: 0.05, holes: hole, skip: t => t > 0.72 }));
  for (const [x, a, b, w] of [[-22, -36, -8, 7], [24, -34, -14, 8], [-26, 22, 44, 7], [20, 28, 44, 9]]) for (let y = a; y < b; y += 2.5) hatch.push([[x, y], [x + w * (0.6 + 0.4 * sin(y)), y]]);
  return { shape: [cloth], bold, fine, hatch, stars: [[0, 2], [0, -106], [-61.5, -68], [61.5, -68], [0, 81], [-34, 95], [34, 95], [-46, 4], [46, 4], [0, -40], [-26, 2], [26, 2], [-66, -4], [66, -4], [-15, 62], [15, 62]] };
};

// Creatures: a dragon that winds through the sky.
F.dragon = () => {
  const bold = [], fine = [], hatch = [];
  const mid = curve([[-50, -56], [-34, -66], [-12, -66], [6, -54], [8, -36], [-6, -22], [-28, -14], [-48, 0], [-56, 22], [-46, 46], [-20, 60], [12, 60], [38, 46], [50, 24], [48, 2], [58, -14], [76, -16], [86, -4], [80, 12]]);
  const w = t => t < 0.12 ? lerp(8, 8.6, t / 0.12) : t < 0.55 ? lerp(8.6, 15.5, Math.sin((t - 0.12) / 0.43 * PI / 2)) : lerp(15.5, 1.1, ((t - 0.55) / 0.45) ** 0.92);
  const [a, b] = band(mid, w, 150); bold.push(a, b); const body = [...a, ...b.slice().reverse()];
  // the belly: a line inside, with a rib every few steps
  const [, belly] = band(mid, t => w(t) * 0.42, 150); const [bellyL] = band(mid, t => w(t) * 0.42, 150); fine.push(bellyL.slice(4, 146));
  for (let i = 5; i < 144; i += 1.5) { const t = i / 150, p = along(mid, t), q = w(t), n = [sin(p.a), -cos(p.a)], f = [cos(p.a), sin(p.a)]; hatch.push(curve([[p.x + n[0] * q * 0.95, p.y + n[1] * q * 0.95], [p.x + n[0] * q * 0.68 + f[0] * q * 0.14, p.y + n[1] * q * 0.68 + f[1] * q * 0.14], [p.x + n[0] * q * 0.42, p.y + n[1] * q * 0.42]], false, 12)); }
  // scales on its back
  for (let i = 3; i < 140; i += 2.35) { const t = i / 150, q = w(t); if (q < 3.4) continue; const row = Math.round(i / 2.35) % 2;
    for (const k of row ? [-0.80, -0.42, -0.04] : [-0.61, -0.23, 0.15]) { const p = along(mid, t), n = [sin(p.a), -cos(p.a)], f = [cos(p.a), sin(p.a)], s = q * 0.19, at = (u, v) => [p.x + n[0] * (k * q + u) + f[0] * v, p.y + n[1] * (k * q + u) + f[1] * v]; if (k * q - s < -q * 1.02) continue; hatch.push(curve([at(-s, -s * 0.5), at(-s * 0.7, s * 0.7), at(0, s * 1.15), at(s * 0.7, s * 0.7), at(s, -s * 0.5)], false, 9)); } }
  // spikes along its back
  for (let i = 9; i < 143; i += 4.6) { const t = i / 150, p = along(mid, t), q = w(t), n = [-sin(p.a), cos(p.a)], f = [cos(p.a), sin(p.a)], h = 2.6 + q * 0.42, s = 1.4 + q * 0.17; bold.push(curve([[p.x + n[0] * q - f[0] * s, p.y + n[1] * q - f[1] * s], [p.x + n[0] * (q + h * 0.55) + f[0] * s * 0.2, p.y + n[1] * (q + h * 0.55) + f[1] * s * 0.2], [p.x + n[0] * (q + h) + f[0] * s * 2.2, p.y + n[1] * (q + h) + f[1] * s * 2.2]], false, 6).concat([[p.x + n[0] * q + f[0] * s, p.y + n[1] * q + f[1] * s]])); }
  // the end of its tail
  const tip = [[79, 11], [70, 16], [74, 32], [87, 20], [82, 11.5]]; bold.push([...tip, tip[0]]); fine.push([[80.5, 11.5], [76, 28]]); hatch.push(...shade(tip, 0, 1.8, { from: 0.55 }));
  // the head, seen from the side
  const head = curve([[-46, -63.5], [-54, -69], [-64, -66], [-74, -57], [-86, -52], [-93, -47], [-92.5, -42], [-86, -40.5]]).concat(curve([[-86, -40.5], [-76, -43], [-66, -42.5], [-58, -44]]));
  const jaw = curve([[-58, -44], [-66, -38], [-76, -34], [-85, -31.5], [-84, -28], [-74, -27.5], [-62, -31], [-53, -38], [-46, -48.5]]);
  bold.push(head, jaw); const skull = [...head, ...jaw];
  bold.push(curve([[-68, -58], [-64, -61], [-59, -59.5], [-62, -56], [-68, -58]], false, 4)); fine.push(ring(-63.4, -58.6, 1.2)); fine.push(curve([[-72, -62], [-64, -66.5], [-56, -63]]), curve([[-89.5, -47.5], [-87.5, -49], [-86, -47.2]]));
  for (const [x, y] of [[-83, -40.9], [-77.5, -42], [-72, -42.4], [-67, -42]]) bold.push([[x - 1.6, y], [x, y + 4.6], [x + 1.6, y]]); for (const [x, y] of [[-80, -33.2], [-74.5, -35], [-69.5, -36.7]]) bold.push([[x - 1.4, y], [x, y - 3.6], [x + 1.4, y - 0.4]]);
  for (const h of [[[-56, -68], [-48, -78], [-36, -84], [-22, -84]], [[-50, -67], [-42, -73], [-32, -76.5], [-21, -76]]]) { const [p, q] = band(curve(h), t => 3 * (1 - t) + 0.1, 24); bold.push([...p, ...q.slice().reverse()]); for (let i = 1; i < 14; i++) hatch.push([p[i], q[i + 1]]); }
  bold.push(curve([[-48, -50], [-40, -42], [-44, -36], [-34, -34], [-36, -27], [-26, -28]]), curve([[-86, -40], [-95, -34], [-98, -22], [-92, -14]]), curve([[-82, -29], [-88, -20], [-86, -10]]));
  for (let i = 0; i < 12; i++) { const p = along(jaw, 0.35 + i / 12 * 0.6); hatch.push([[p.x, p.y - 0.7], [p.x + 1.8, p.y - 4.6 - 2 * sin(i * 1.7)]]); }
  // a wing
  const root = [2, -44], tips = [[24, -98], [52, -90], [74, -68], [80, -42]], wing = [];
  bold.push(curve([root, [6, -62], [12, -78], tips[0]])); const joint = [12, -76];
  for (const p of tips.slice(1)) bold.push(curve([joint, [lerp(joint[0], p[0], 0.5) + 3, lerp(joint[1], p[1], 0.5) - 6], p]));
  let edge = [tips[0]]; for (let i = 0; i < 3; i++) { const [p, q] = [tips[i], tips[i + 1]]; edge.push(...curve([p, [lerp(p[0], q[0], 0.5) - 8 + i * 0.5, lerp(p[1], q[1], 0.5) + 6 - i], q]).slice(1)); } edge.push(...curve([tips[3], [54, -40], [34, -28], [12, -28]]).slice(1)); bold.push(edge);
  const skin = [joint, ...edge, root]; hatch.push(...shade(skin, 24, 2.5, { from: t => 0.72 + 0.12 * sin(t * 12), seed: 5, wild: 0.18 })); for (const [p, k] of [[[38, -76], 0.5], [[58, -62], 0.5], [[56, -46], 0.5]]) fine.push(curve([joint, [lerp(joint[0], p[0], k) + 1, lerp(joint[1], p[1], k) - 1.5], p]));
  return { shape: [body, skull, skin, tip], bold, fine, hatch, stars: [[-63.4, -58.6], ...[0.17, 0.30, 0.42, 0.53, 0.64, 0.74, 0.86].map(t => { const p = along(mid, t); return [p.x, p.y]; }), [24, -98], [80, -42], [74, 32], [52, -90], [-22, -84], [74, -68], [-93, -47], [-70, 52]] };
};

// Items: a key, with a star in its bow.
F.key = () => {
  let bold = [], fine = [], hatch = [];
  const cx = 0, cy = -56, lobes = 4, R = 34; const outer = [], inner = [];
  for (let i = 0; i < 3; i++) { const a = -PI / 2 + (i - 1) * 1.62, x = cx + cos(a) * 21, y = cy + sin(a) * 21; outer.push([x, y]); }
  const big = ring(cx, cy, 27), hole = ring(cx, cy, 18.4); bold.push(big, hole); fine.push(ring(cx, cy, 24.6));
  for (const a of [-PI / 2, -PI, 0]) { const x = cx + cos(a) * 33.6, y = cy + sin(a) * 33.6; bold.push(ring(x, y, 8.4), ring(x, y, 3.6)); hatch.push(...shade(ring(x, y, 8.4), 0, 1.5, { from: 0.58, holes: [ring(x, y, 3.6)] })); }
  for (const a of [-PI * 0.25, -PI * 0.75, PI * 0.17, PI * 0.83]) { const x = cx + cos(a) * 30.4, y = cy + sin(a) * 30.4; bold.push(ring(x, y, 3.2)); }
  facets(cx, cy, 16.4, 4, 0.30, -PI / 2, bold, fine, hatch, 1.2); for (let i = 0; i < 32; i++) { const a = i / 32 * TAU; hatch.push([[cx + cos(a) * 25, cy + sin(a) * 25], [cx + cos(a) * 18.9, cy + sin(a) * 18.9]]); }
  // the neck
  const rings = [[-28.6, 7.4, 3.4], [-24.4, 9.6, 3.6], [-20, 7, 3.2]]; for (const [y, w, h] of rings) { const b = [[-w, y], [w, y], [w, y + h], [-w, y + h]]; bold.push([...b, b[0]]); hatch.push(...shade(b, 90, 1.25, { skip: t => t < 0.55 })); }
  const shaft = [[-4.4, -16.4], [4.4, -16.4], [4.4, 88], [-4.4, 88]]; bold.push([[-4.4, -16.4], [-4.4, 88]], [[4.4, -16.4], [4.4, 40]], [[4.4, 80], [4.4, 88]]); hatch.push(...shade(shaft, 0, 1.9, { from: 0.56, wild: 0.2 }));
  for (const y of [4, 8, 28, 32]) bold.push([[-4.4, y], [4.4, y]]); for (let i = 0; i < 7; i++) fine.push([[-4.4, 10 + i * 2.6], [4.4, 12 + i * 2.6]]);
  const end = [[-6.4, 88], [6.4, 88], [6.4, 92], [-6.4, 92]]; bold.push([...end, end[0]], curve([[-4.6, 92], [-4, 98], [0, 101], [4, 98], [4.6, 92]]));
  // the bit
  const bit = [[4.4, 40], [38, 40], [38, 50], [31, 50], [31, 55], [38, 55], [38, 80], [28, 80], [28, 73], [22, 73], [22, 80], [4.4, 80]]; bold.push(bit); const cross = [[16, 46], [23.5, 56], [16, 66], [8.5, 56]]; bold.push([...cross, cross[0]], ring(30.5, 64, 3.4));
  hatch.push(...shade(bit, 0, 2, { from: t => 0.5 + 0.1 * sin(t * 9), holes: [cross, ring(30.5, 64, 3.4)], seed: 7 }));
  const spin = l => l.map(q => turn(q, 34, 0, 0)); const ribbon = curve([[-6, 20], [-26, 14], [-40, 26], [-34, 44], [-50, 52], [-62, 44]]), rb = band(ribbon, t => 3.6 + 1.2 * sin(t * 9), 40);
  bold = spin(bold); fine = spin(fine); hatch = spin(hatch); const S = p => turn([p], 34)[0];
  return { shape: spin([[...big], ...[-PI / 2, -PI, 0].map(a => ring(cx + cos(a) * 33.6, cy + sin(a) * 33.6, 8.4)), [[-9, -29], [9, -29], [9, -17], [4.4, -17], [4.4, 40], [38, 40], [38, 80], [4.4, 80], [6, 92], [0, 101], [-6, 92], [-4.4, 88], [-4.4, -17], [-9, -17]]]), bold, fine, hatch,
    stars: [[cx, cy], [cx, cy - 33.6], [cx - 33.6, cy], [cx + 33.6, cy], [0, 101], [38, 40], [38, 80], [0, -22], [0, 6], [14.5, 55], [-27, cy - 4], [0, 30], [22, 80], [30.5, 64], [0, 62], [0, 44]].map(S) };
};

// Events: a comet.
F.comet = () => {
  const bold = [], fine = [], hatch = [], rand = rng(11), hx = -44, hy = 44;
  // the tail: lines that leave the head together and part on their way
  const lines = 15, ends = [];
  for (let i = 0; i < lines; i++) { const k = i / (lines - 1) * 2 - 1, long = 1 - 0.28 * Math.abs(k) - 0.10 * (i % 2), a = -0.79 + k * 0.10, from = [hx + cos(a + k * 1.25) * 24, hy + sin(a + k * 1.25) * 24], far = 168 * long, b = -0.72 + k * 0.235, to = [hx + cos(b) * far, hy + sin(b) * far], m = [hx + cos(-0.80 + k * 0.30) * far * 0.5, hy + sin(-0.80 + k * 0.30) * far * 0.5]; const l = curve([from, m, to]); (i % 2 ? fine : bold).push(l); ends.push(l); }
  for (let i = 0; i < lines; i += 2) { const p = ends[i][ends[i].length - 1]; bold.push(star(p[0] + 2.4, p[1] - 2.2, i % 4 ? 2.8 : 4.4, 4, 0.34)); } for (let i = 1; i < lines; i += 2) { const p = ends[i][ends[i].length - 1]; bold.push(ring(p[0] + 1.6, p[1] - 1.6, 0.9)); }
  for (let i = 0; i < lines - 1; i++) for (let j = 0; j < 9; j++) { const t = 0.03 + j * 0.052 + rand() * 0.02, p = along(ends[i], t), q = along(ends[i + 1], t + 0.02), e = 0.26 + 0.5 * rand(); hatch.push([[lerp(p.x, q.x, e * 0.4), lerp(p.y, q.y, e * 0.4)], ...[0.5, 1].map(z => { const p2 = along(ends[i], t + 0.10 * z), q2 = along(ends[i + 1], t + 0.02 + 0.10 * z); return [lerp(p2.x, q2.x, e * 0.4), lerp(p2.y, q2.y, e * 0.4)]; })]); }
  // the head
  bold.push(ring(hx, hy, 24), ring(hx, hy, 12.5)); fine.push(ring(hx, hy, 21.6)); facets(hx, hy, 40, 8, 0.30, -PI / 2 + PI / 8, bold.slice(0, 0), null, null);
  for (let i = 0; i < 16; i++) { const a = i / 16 * TAU + PI / 16, toTail = Math.abs(((a + 0.79 + PI) % TAU + TAU) % TAU - PI); if (toTail < 0.95) continue; const long = i % 2 ? 37 : 47, w = 0.105; const t = [[hx + cos(a - w) * 25.4, hy + sin(a - w) * 25.4], [hx + cos(a) * long, hy + sin(a) * long], [hx + cos(a + w) * 25.4, hy + sin(a + w) * 25.4]]; bold.push(t); hatch.push(...shade([[hx + cos(a) * 25.4, hy + sin(a) * 25.4], t[1], t[2]], a * 180 / PI, 0.9, { inset: 0.3 })); }
  for (let i = 0; i < 24; i++) { const a = i / 24 * TAU; fine.push([[hx + cos(a) * 14, hy + sin(a) * 14], [hx + cos(a) * (i % 2 ? 17 : 20), hy + sin(a) * (i % 2 ? 17 : 20)]]); }
  facets(hx, hy, 11.4, 4, 0.4, -PI / 4, bold, fine, hatch, 1.1);
  // small stars it passes
  for (const [x, y, s] of [[-70, -48, 5], [-34, -74, 3.4], [58, 62, 5], [22, 84, 3.2], [86, 24, 3.4], [-88, -10, 3]]) bold.push(star(x, y, s, 4, 0.32)); for (const [x, y] of [[-54, -66], [-80, -30], [40, 74], [74, 42], [6, 92], [-14, -92]]) bold.push(ring(x, y, 0.9));
  const edge = [...ends[0], ...ends.slice(1, -1).map(l => l[l.length - 1]), ...ends[lines - 1].slice().reverse()];
  return { shape: [ring(hx, hy, 24), edge], bold, fine, hatch, stars: [[hx, hy], ...[7, 2, 12, 5, 9, 0, 14].map(i => { const p = along(ends[i], [0.95, 0.7, 0.72, 0.5, 0.45, 0.98, 0.98][[7, 2, 12, 5, 9, 0, 14].indexOf(i)]); return [p.x, p.y]; }), [-70, -48], [58, 62], [-86, 60], [-60, 88], [7, 0], [86, 24], [-34, -74], [22, 84]] };
};

// Beliefs: a sun that looks back.
F.sun = () => {
  const bold = [], fine = [], hatch = [];
  const rays = []; bold.push(ring(0, 0, 40), ring(0, 0, 34)); fine.push(ring(0, 0, 37)); for (let i = 0; i < 72; i++) { const a = i / 72 * TAU; hatch.push([[cos(a) * 34.4, sin(a) * 34.4], [cos(a) * 36.6, sin(a) * 36.6]]); }
  for (let i = 0; i < 16; i++) { const a = i / 16 * TAU - PI / 2;
    if (i % 2 === 0) { const w = 0.205, t = [[cos(a - w) * 41, sin(a - w) * 41], [cos(a) * 102, sin(a) * 102], [cos(a + w) * 41, sin(a + w) * 41]]; bold.push(t); rays.push(t); fine.push([[cos(a) * 41, sin(a) * 41], t[1]]); hatch.push(...shade([[cos(a) * 41, sin(a) * 41], t[1], t[2]], a * 180 / PI + 90, 1.75, { inset: 0.3 })); }
    else { const side = s => { const l = []; for (let k = 0; k <= 20; k++) { const q = k / 20, d = 41 + 45 * q, w = 6.4 * (1 - q) ** 0.8 * s, sway = 5.2 * sin(q * TAU * 0.95) * (0.35 + 0.65 * q); l.push([cos(a) * d - sin(a) * (w + sway), sin(a) * d + cos(a) * (w + sway)]); } return l; }; const [p, q] = [side(-1), side(1)]; bold.push([...p, ...q.slice().reverse()]); rays.push([...p, ...q.slice().reverse()]); for (let k = 1; k < 18; k += 1) hatch.push([[lerp(p[k][0], q[k][0], 0.55), lerp(p[k][1], q[k][1], 0.55)], [lerp(p[k][0], q[k][0], 0.95), lerp(p[k][1], q[k][1], 0.95)]]); } }
  // the eye
  const up = curve([[-28, 1], [-17, -11.5], [0, -16], [17, -11.5], [28, 1]]), low = curve([[-28, 1], [-16, 11], [0, 14.5], [16, 11], [28, 1]]); bold.push(up, low); const eye = [...up, ...low.slice().reverse()];
  bold.push(ring(0, -1.2, 11.6), ring(0, -1.2, 4.8)); fine.push(ring(0, -1.2, 9.8)); for (let i = 0; i < 28; i++) { const a = i / 28 * TAU; hatch.push([[cos(a) * 5.4, -1.2 + sin(a) * 5.4], [cos(a) * (i % 2 ? 9.2 : 7.6), -1.2 + sin(a) * (i % 2 ? 9.2 : 7.6)]]); } hatch.push(...shade(ring(0, -1.2, 4.8), 0, 1, { inset: 0.2, holes: [ring(1.6, -3, 1.3)] })); bold.push(ring(1.6, -3, 1.3));
  bold.push(curve([[-27, -9], [-15, -20.5], [0, -24.5], [15, -20.5], [27, -9]])); fine.push(curve([[-24, 12], [-13, 20], [0, 22.6], [13, 20], [24, 12]]));
  for (let i = 0; i < 9; i++) { const k = i / 8, x = lerp(-21, 21, k), y = 15.4 - 6.5 * (2 * k - 1) ** 2 + 0.6; fine.push([[x, y], [x * 1.13, y + 5.6]]); }
  hatch.push(...shade(eye, 0, 1.9, { to: 0.15, holes: [ring(0, -1.2, 11.6)], seed: 2, wild: 0.08 }), ...shade(eye, 0, 1.9, { from: 0.86, holes: [ring(0, -1.2, 11.6)], seed: 3, wild: 0.08 })); hatch.push(...shade(ring(0, 0, 34), 0, 2.3, { from: 0.86, wild: 0.06, seed: 4 }), ...shade(ring(0, 0, 34), 0, 2.3, { to: 0.12, wild: 0.06, seed: 5 }));
  return { shape: [ring(0, 0, 40), ...rays], bold, fine, hatch, stars: [[0, -1.2], ...[0, 4, 2, 6, 1, 3, 5, 7].map(i => { const a = i / 8 * TAU - PI / 2; return [cos(a) * 98, sin(a) * 98]; }), ...[1, 5, 3, 7].map(i => { const a = (i + 0.5) / 8 * TAU - PI / 2; return [cos(a) * 84, sin(a) * 84]; }), [-28, 1], [28, 1], [0, 22.6]] };
};

// Cultures: a vase that tells a story in bands.
F.vase = () => {
  const bold = [], fine = [], hatch = [];
  const side = curve([[17, -84], [13.5, -78], [12.4, -64], [14, -52], [26, -42], [41, -28], [48, -8], [46, 14], [36, 38], [23, 58], [15.5, 70], [15, 76]]), sideL = mirror(side); bold.push(side, sideL);
  const at = y => { for (let i = 1; i < side.length; i++) if (side[i][1] >= y) { const [a, b] = [side[i - 1], side[i]]; return lerp(a[0], b[0], (y - a[1]) / (b[1] - a[1] || 1)); } return 15; };
  const belt = (y, k = 1, d = 0.11) => { const w = at(y) * k; return arc(0, y, w, 0, PI, w * d, 26); };
  bold.push(ring(0, -84, 17.6, 3.6), ring(0, -84, 13, 2.2)); hatch.push(...shade(ring(0, -84, 13, 2.2), 0, 1));
  const foot = [[-15, 76], [15, 76], [23, 85], [23, 90], [-23, 90], [-23, 85]]; bold.push([...foot, foot[0]], [[-23, 85], [23, 85]]); hatch.push(...shade(foot, 90, 1.7, { skip: t => t < 0.56, seed: 2 }));
  const handle = curve([[13, -70], [24, -78], [38, -74], [45, -58], [44, -40], [38, -31]]), [h1, h2] = band(handle, t => 2.9 - 0.7 * sin(t * PI), 40);
  for (const m of [l => l, mirror]) { bold.push(m(h1), m(h2)); for (let i = 2; i < 38; i += 1.6) { const k = Math.floor(i); hatch.push(m([h1[k], [lerp(h1[k][0], h2[k][0], 0.6), lerp(h1[k][1], h2[k][1], 0.6)]])); } bold.push(m(curve([[38, -31], [34, -25], [38, -22]]))); }
  for (const [y, b] of [[-54, 1], [-50.5, 0], [-38, 1], [-34.5, 0], [-15, 0], [-11.5, 1], [16, 1], [19.5, 0], [35, 0], [38.5, 1], [62, 1], [65, 0]]) (b ? bold : fine).push(belt(y));
  const bend = (x, y) => [x * at(y), y + sqrt(max(0, 1 - x * x)) * at(y) * 0.11];
  // rays at the neck, waves, a frieze of birds and the sun, zigzags and leaves
  for (let i = -5; i <= 5; i++) { const k = i / 5.6; fine.push([bend(k - 0.07, -39), bend(k, -49), bend(k + 0.07, -39)]); }
  for (let i = -7; i <= 6; i++) { const k = (i + 0.5) / 7.2; const c = bend(sin(k * 1.45), -24.6), w = 3.5 * Math.cos(k * 1.35) + 0.6, l = []; for (let q = 0; q <= 26; q++) { const a = q / 26 * TAU * 1.35 + PI, r = 1 - q / 30; l.push([c[0] + cos(a) * w * r, c[1] + sin(a) * 4.6 * r]); } fine.push(l); }
  const teeth = (y0, y1, n) => { const l = []; for (let i = 0; i <= n * 2; i++) l.push(bend(sin((i / n - 1) * PI / 2 * 0.99), i % 2 ? y0 : y1)); return l; }; bold.push(teeth(21.6, 32.8, 13)); fine.push(teeth(24.6, 35.4, 13).slice(1, -1));
  for (let i = -4; i <= 4; i++) { const k = sin(i / 4.6 * PI / 2), b = bend(k * 0.86, 60), t = bend(k, 41.5), w = 3.6 * Math.cos(i / 4.6 * PI / 2) + 0.4; bold.push(curve([b, [lerp(b[0], t[0], 0.5) - w, lerp(b[1], t[1], 0.5)], t, [lerp(b[0], t[0], 0.5) + w, lerp(b[1], t[1], 0.5)], b])); fine.push([b, [lerp(b[0], t[0], 0.8), lerp(b[1], t[1], 0.8)]]); }
  const sy = 7.6; bold.push(ring(0, sy, 5.4)); for (let i = 0; i < 12; i++) { const a = i / 12 * TAU; fine.push([[cos(a) * 6.8, sy + sin(a) * 6.8], [cos(a) * (i % 2 ? 8.6 : 10.4), sy + sin(a) * (i % 2 ? 8.6 : 10.4)]]); } hatch.push(...shade(ring(0, sy, 5.4), 0, 1.2, { from: 0.5 }));
  for (const [x, d, k] of [[21, -1, 1], [35.5, -1, 0.78], [-21, 1, 1], [-35.5, 1, 0.78]]) { const y = 6.5 - (k < 1 ? 2.4 : 0), p = l => l.map(([a, b]) => [x + a * d * k, y + b * k]); bold.push(p(curve([[9.5, -3.4], [6.4, -4.6], [4.4, -2.2], [0, 1], [-5, 0.6], [-9.6, -2.4], [-5, 4.6], [1, 5], [5.4, 1], [6.8, -1.6], [9.5, -3.4]]))); bold.push(p(curve([[1.4, 0.6], [-2, -6.4], [-8, -9.4], [-6, -3], [-3.6, 0.6]]))); fine.push(p([[0, 5], [-0.6, 9.4], [2, 9.4]]), p([[2.4, 4.6], [2.6, 9.4], [5, 9.4]])); }
  const body = [...sideL, ...side.slice().reverse()]; hatch.push(...shade(body, 0, 2.05, { from: t => 0.83 + 0.03 * sin(t * 25), wild: 0.05, seed: 6 }), ...shade(body, 0, 2.05, { to: t => 0.07 + 0.02 * sin(t * 19), wild: 0.04, seed: 7 }));
  return { shape: [body, ring(0, -84, 17.6, 3.6), foot, [...h1, ...h2.slice().reverse()], mirror([...h1, ...h2.slice().reverse()])], bold, fine, hatch, stars: [[0, sy], [-17.6, -84], [17.6, -84], [-45, -58], [45, -58], [-48, -8], [48, -8], [0, 61], [-23, 90], [23, 90], [-36, 38], [36, 38], [0, -45], [-21, 6], [21, 6], [0, -22]] };
};

// Projects: dividers that draw a circle.
F.dividers = () => {
  const bold = [], fine = [], hatch = [], ty = -64, spread = 23.5;
  const leg = (s) => { const l = [[-4.6, 0], [-6.6, 20], [-6.4, 62], [-4.4, 104], [-1.2, 148], [0, 156], [1.2, 148], [4.4, 104], [6.4, 62], [6.6, 20], [4.6, 0]]; return turn(move(l, 0, ty), s * spread, 0, ty); };
  const A = leg(1), B = leg(-1), hinge = ring(0, ty, 14);
  // the circle they draw, with marks, and a square behind them
  const g0 = 0.30, g1 = PI - 0.30, cy = 14, R = 90; const circle = arc(0, cy, R, g0, g1); bold.push(circle); fine.push(arc(0, cy, R + 5, g0, g1));
  for (let i = 0; i <= 50; i++) { const a = lerp(g0, g1, i / 50), k = i % 10 === 0 ? 9 : i % 5 === 0 ? 7 : 5; (i % 5 ? hatch : fine).push([[cos(a) * R, cy + sin(a) * R], [cos(a) * (R + k), cy + sin(a) * (R + k)]]); }
  for (const l of [A, B]) { const parts = cut([...l, l[0]], hinge, false); bold.push(...parts); }
  const arm = (s, y) => turn([[0, y]], s * spread, 0, 0)[0].map((v, i) => i ? v + ty : v);
  // the bar with its screw
  const bar = arc(0, ty, 74, PI / 2 - 0.56, PI / 2 + 0.56, 74), bar2 = arc(0, ty, 79, PI / 2 - 0.56, PI / 2 + 0.56, 79); for (const b of [bar, bar2]) for (const p of cut(b, A, false)) bold.push(...cut(p, B, false)); bold.push([bar[0], bar2[0]], [bar[bar.length - 1], bar2[bar2.length - 1]]);
  for (let i = 1; i < 34; i++) { const a = lerp(PI / 2 - 0.55, PI / 2 + 0.55, i / 34), p = [cos(a) * 75, ty + sin(a) * 75]; if (!inside(A, ...p) && !inside(B, ...p)) hatch.push([p, [cos(a) * 78, ty + sin(a) * 78]]); }
  for (const s of [1, -1]) { const c = arm(s, 76.5); bold.push(ring(c[0], c[1], 4.6)); fine.push([[c[0] - 3, c[1] - 2], [c[0] + 3, c[1] + 2]]); }
  // the hinge and the knob
  bold.push(hinge, ring(0, ty, 6.4)); fine.push(ring(0, ty, 11.4)); facets(0, ty, 5.6, 4, 0.4, -PI / 2, fine, null, null); for (let i = 0; i < 28; i++) { const a = i / 28 * TAU; hatch.push([[cos(a) * 7.4, ty + sin(a) * 7.4], [cos(a) * 10.6, ty + sin(a) * 10.6]]); }
  const knob = [[-4, ty - 13.4], [-5, ty - 20], [-3, ty - 22], [-3, ty - 30], [-6.4, ty - 32], [-6.4, ty - 38], [6.4, ty - 38], [6.4, ty - 32], [3, ty - 30], [3, ty - 22], [5, ty - 20], [4, ty - 13.4]]; bold.push(knob, [[-6.4, ty - 32], [6.4, ty - 32]], [[-5, ty - 20], [5, ty - 20]]); for (let i = 1; i < 9; i++) hatch.push([[-6.4 + i * 1.42, ty - 37.4], [-6.4 + i * 1.42, ty - 32.6]]); hatch.push(...shade(knob, 0, 1.4, { from: 0.55, skip: t => t < 0.33 }));
  // legs: a line down the middle and shade on one side
  for (const [l, s] of [[A, 1], [B, -1]]) { for (const [y0, y1] of [[17, 66], [86, 132]]) fine.push([arm(s, y0), arm(s, y1)]); hatch.push(...shade(l, s * spread, 1.9, { from: 0.56, wild: 0.16, skip: t => t < 0.09, seed: 3 + s }).filter(q => !inside(hinge, ...q[0]))); for (const y of [104, 107]) { const w = 4.4, p = arm(s, y), n = [cos(s * spread * PI / 180) * w, sin(s * spread * PI / 180) * w]; bold.push([[p[0] - n[0], p[1] - n[1]], [p[0] + n[0], p[1] + n[1]]]); } }
  // what's being made
  const q = 17, qx = 0, qy = 46, h = sqrt(3) / 2 * q, topF = [[qx, qy - q], [qx + h, qy - q / 2], [qx, qy], [qx - h, qy - q / 2]], leftF = [[qx - h, qy - q / 2], [qx, qy], [qx, qy + q], [qx - h, qy + q / 2]], rightF = [[qx + h, qy - q / 2], [qx, qy], [qx, qy + q], [qx + h, qy + q / 2]];
  bold.push([...topF, topF[0]], [topF[3], leftF[3], leftF[2], rightF[3], topF[1]], [topF[2], leftF[2]]); hatch.push(...shade(rightF, 90, 1.7, { seed: 4 }), ...shade(leftF, 30, 3.2, { seed: 5 })); const sq = [topF[0], topF[1], rightF[3], leftF[2], leftF[3], topF[3]];
  return { shape: [A, B, hinge, knob, sq], bold, fine, hatch, stars: [[0, ty], arm(1, 156), arm(-1, 156), [0, ty - 38], arm(1, 76.5), arm(-1, 76.5), [0, cy + R], [0, 46], [0, 63], arm(1, 38), arm(-1, 38), [cos(g0) * R, cy + sin(g0) * R], [cos(g1) * R, cy + sin(g1) * R], arm(1, 112), arm(-1, 112), [0, 29]] };
};

// School: an owl on an open book.
F.owl = () => {
  const bold = [], fine = [], hatch = [], ey = -48;
  const headR = curve([[0, -76], [12, -76], [24, -82], [37, -97]]).concat(curve([[37, -97], [38, -84], [43, -70], [44, -54], [38, -38], [30, -28]]));
  bold.push(headR, mirror(headR)); const head = [...headR, ...mirror(headR).reverse()];
  const wing = curve([[30, -28], [44, -18], [55, 2], [58, 26], [52, 46], [40, 62], [31, 66]]).concat(curve([[31, 66], [36, 46], [36, 22], [30, 0], [22, -18]])); bold.push(wing, mirror(wing));
  const chest = [...curve([[22, -18], [30, 0], [36, 22], [36, 46], [28, 62], [16, 68]]), ...curve([[-16, 68], [-28, 62], [-36, 46], [-36, 22], [-30, 0], [-22, -18]]), [-30, -28], [30, -28]]; bold.push(curve([[31, 60], [22, 67], [16, 68]]), curve([[-31, 60], [-22, 67], [-16, 68]]));
  for (const s of [-1, 1]) { const x = 19 * s; bold.push(ring(x, ey, 17.6), ring(x, ey, 9.4), ring(x, ey, 4.8)); fine.push(ring(x, ey, 15.4)); for (let i = 0; i < 40; i++) { const a = i / 40 * TAU; hatch.push([[x + cos(a) * 10.4, ey + sin(a) * 10.4], [x + cos(a) * (i % 2 ? 14.6 : 13), ey + sin(a) * (i % 2 ? 14.6 : 13)]]); } for (let i = 0; i < 24; i++) { const a = i / 24 * TAU; hatch.push([[x + cos(a) * 5.6, ey + sin(a) * 5.6], [x + cos(a) * 8.4, ey + sin(a) * 8.4]]); } hatch.push(...shade(ring(x, ey, 4.8), 0, 0.95, { inset: 0.2, holes: [ring(x + 1.6, ey - 1.8, 1.3)] })); bold.push(ring(x + 1.6, ey - 1.8, 1.3)); }
  const beak = [...curve([[0, -47], [4.6, -40], [3.4, -32], [0, -26]]), ...curve([[0, -26], [-3.4, -32], [-4.6, -40], [0, -47]])]; bold.push(beak); fine.push([[0, -45], [0, -28]]); hatch.push(...shade(beak, 0, 1.3, { from: 0.52 }));
  bold.push(curve([[0, -47], [6, -62], [18, -69], [34, -74]]), curve([[0, -47], [-6, -62], [-18, -69], [-34, -74]])); for (let i = 1; i < 9; i++) { const p = along(curve([[0, -47], [6, -62], [18, -69], [34, -74]]), i / 9); for (const s of [1, -1]) hatch.push([[s * p.x, p.y], [s * (p.x + 1.5), p.y - 5.4]]); }
  // feathers on the forehead, around the face and on the chest
  for (let r = 0; r < 3; r++) for (let i = -r; i <= r; i++) fine.push(curve([[i * 6 - 3, -73.6 + r * 5.2], [i * 6, -70 + r * 5.2], [i * 6 + 3, -73.6 + r * 5.2]], false, 5));
  for (let r = 0; r < 10; r++) { const y = -18 + r * 8.6, w = r < 1 ? 17 : r < 8 ? 26 + 4 * sin(r / 7 * PI) - (r > 5 ? 2 : 0) : 21 - (r - 8) * 7, n = Math.round(w / 5.4); for (let i = 0; i < n; i++) { const x = (i - (n - 1) / 2) * (w * 2 / n), k = w / n * 0.92; fine.push(curve([[x - k, y], [x - k * 0.62, y + 4.4], [x, y + 6.4], [x + k * 0.62, y + 4.4], [x + k, y]], false, 8)); hatch.push([[x, y + 1], [x, y + 5]], [[x + k * 0.4, y + 1.4], [x + k * 0.4, y + 4.2]]); } }
  // wings: short feathers at the top, long ones below
  for (const m of [l => l, mirror]) { for (let r = 0; r < 4; r++) for (let i = 0; i < 3; i++) { const y = -14 + r * 7.6, x = 33 + r * 2.6 + i * 6 - (r === 0 ? 1 : 0), l = curve([[x - 3, y], [x - 1.6, y + 5], [x + 1, y + 6.6], [x + 3.2, y + 3.6], [x + 3.4, y - 1]], false, 7); if (l.every(p => inside(wing, ...p))) fine.push(m(l)); }
    for (let i = 0; i < 5; i++) { const x0 = 38.6 + i * 4.1, l = curve([[x0, 18 + i * 1.2], [x0 + 0.6 - i * 0.2, 36], [x0 - 2.6 - i * 1.2, 54 - i * 2.2]]); for (const p of cut(l, wing)) { (i % 2 ? fine : bold).push(m(p)); for (let j = 1; j < 11; j++) { const q = along(p, j / 11); hatch.push(m([[q.x, q.y], [q.x + 2.7, q.y - 2.2]])); } } } }
  hatch.push(...shade(head, 0, 2.2, { from: 0.93, wild: 0.03, seed: 4, skip: t => t < 0.2 }), ...shade(head, 0, 2.2, { to: 0.06, wild: 0.03, seed: 5, skip: t => t < 0.2 }));
  // feet and book
  for (const s of [-1, 1]) for (let i = 0; i < 3; i++) bold.push(curve([[s * 13 + (i - 1) * 4.6 - 2, 68], [s * 13 + (i - 1) * 5.2 - 2.4, 74], [s * 13 + (i - 1) * 5.4, 77.5], [s * 13 + (i - 1) * 5.2 + 2.4, 74], [s * 13 + (i - 1) * 4.6 + 2, 68]]));
  const page = curve([[0, 80], [14, 74.6], [34, 74], [62, 78]]), under = curve([[0, 91], [16, 85.6], [36, 85], [66, 89]]); for (const m of [l => l, mirror]) { bold.push(m([...page, [66, 89]]), m(under)); for (let i = 1; i < 4; i++) fine.push(m(curve([[0, 80 + i * 2.8], [15, 74.6 + i * 2.8], [35, 74 + i * 2.8], [62 + i, 78 + i * 2.8]]))); bold.push(m(curve([[0, 95], [17, 89.6], [37, 89], [70, 93]])), m([[66, 89], [70, 93]])); } bold.push([[0, 80], [0, 95]]);
  for (const m of [l => l, mirror]) for (let i = 0; i < 9; i++) { const x = 26 + i * 4.2; hatch.push(m([[x, 74.6 + (x - 26) * 0.09], [x + 1.4, 84.6 + (x - 26) * 0.1]])); }
  const book = [...page, [66, 89], [70, 93], ...curve([[0, 95], [17, 89.6], [37, 89], [70, 93]]).reverse()];
  return { shape: [head, chest, wing, mirror(wing), book, mirror(book)], bold, fine, hatch, stars: [[0, 24], [-19, ey], [19, ey], [37, -97], [-37, -97], [58, 26], [-58, 26], [0, -30], [66, 86], [-66, 86], [0, 80], [31, 66], [-31, 66], [0, 50], [42, -14], [-42, -14]] };
};

// All other notes: a moth, because they come flying in.
F.moth = () => {
  const bold = [], fine = [], hatch = [];
  const fore = curve([[4, -22], [16, -40], [38, -60], [66, -72], [92, -74], [97, -66]]).concat(curve([[97, -66], [90, -46], [80, -26], [62, -6], [40, 4], [18, 4], [6, -4]]));
  const hind = curve([[8, 0], [30, 6], [54, 4], [70, 12], [76, 30], [70, 50], [58, 64], [48, 68]]).concat(curve([[48, 68], [40, 58], [28, 48], [16, 32], [7, 14]]));
  const small = (l, k, x, y) => l.map(([a, b]) => [x + (a - x) * k, y + (b - y) * k]);
  for (const m of [l => l, mirror]) {
    bold.push(m([...fore, fore[0]]), ...cut([...hind, hind[0]], fore, false).map(m));
    // bands that follow the edge
    const f2 = small(fore, 0.90, 8, -14), f3 = small(fore, 0.70, 8, -14), h2 = small(hind, 0.88, 8, 6), h3 = small(hind, 0.62, 8, 6); fine.push(m(f2.slice(24)), m(f3.slice(18)), ...cut(h2, fore, false).map(m), ...cut(h3, fore, false).map(m));
    for (let i = 0; i < 46; i++) { const p = along(fore, 0.44 + i / 46 * 0.5), q = along(f2, 0.44 + i / 46 * 0.5); hatch.push(m([[p.x, p.y], [lerp(p.x, q.x, 0.86), lerp(p.y, q.y, 0.86)]])); }
    for (let i = 0; i < 50; i++) { const p = along(hind, 0.2 + i / 50 * 0.76), q = along(h2, 0.2 + i / 50 * 0.76), l = [[p.x, p.y], [lerp(p.x, q.x, 0.86), lerp(p.y, q.y, 0.86)]]; if (!inside(fore, ...l[1])) hatch.push(m(l)); }
    for (let i = 0; i < 13; i++) { const p = along(f3, 0.30 + i / 13 * 0.62), q = along(f2, 0.30 + i / 13 * 0.62), a = along(f2, 0.30 + (i + 0.5) / 13 * 0.62); fine.push(m(curve([[lerp(p.x, q.x, 0.3), lerp(p.y, q.y, 0.3)], [lerp(p.x, a.x, 0.82), lerp(p.y, a.y, 0.82)], [lerp(along(f3, 0.30 + (i + 1) / 13 * 0.62).x, along(f2, 0.30 + (i + 1) / 13 * 0.62).x, 0.3), lerp(along(f3, 0.30 + (i + 1) / 13 * 0.62).y, along(f2, 0.30 + (i + 1) / 13 * 0.62).y, 0.3)]], false, 6))); }
    // eyes on its wings
    const eye = (x, y, r) => { bold.push(m(ring(x, y, r)), m(ring(x, y, r * 0.48))); fine.push(m(ring(x, y, r * 0.78))); for (let i = 0; i < 22; i++) { const a = i / 22 * TAU; hatch.push(m([[x + cos(a) * r * 0.54, y + sin(a) * r * 0.54], [x + cos(a) * r * 0.74, y + sin(a) * r * 0.74]])); } hatch.push(...shade(ring(x, y, r * 0.48), 0, 1, { from: 0.4 }).map(m)); };
    eye(50, -38, 9.6); eye(46, 32, 8);
    // veins
    for (const [x, y] of [[36, -53], [30, -30], [36, -16], [24, -6]]) fine.push(...cut(curve([[8, -14], [lerp(8, x, 0.5), lerp(-14, y, 0.5) - 2], [x, y]]), ring(50, -38, 10.4), false).map(m)); for (const [x, y] of [[34, 14], [33, 24], [26, 38]]) fine.push(...cut(curve([[9, 8], [lerp(9, x, 0.5), lerp(8, y, 0.5) + 1], [x, y]]), fore, false).map(m));
    // feelers like feathers
    const feel = curve([[3, -36], [10, -56], [22, -72], [38, -84]]); bold.push(m(feel)); for (let i = 1; i < 16; i++) { const p = along(feel, i / 16), w = 5.4 * sin(i / 16 * PI) + 1; hatch.push(m([[p.x, p.y], [p.x + cos(p.a - 1) * w, p.y + sin(p.a - 1) * w]]), m([[p.x, p.y], [p.x + cos(p.a + 1) * w, p.y + sin(p.a + 1) * w]])); }
    hatch.push(...shade(fore, -38, 2.3, { to: t => 0.16 + 0.05 * sin(t * 17), seed: 4, wild: 0.08 }).map(m));
  }
  // body
  const furR = curve([[0, -38], [6, -34], [8.6, -24], [8, -10], [6.4, -2]]), bodyR = curve([[6.4, -2], [8.2, 10], [7.4, 28], [4, 46], [0, 56]]); const half = [...furR, ...bodyR], body = [...half, ...mirror(half).reverse()]; bold.push(half, mirror(half)); bold.push(ring(-3.4, -35, 1.8), ring(3.4, -35, 1.8));
  for (let y = 0; y < 52; y += 5.2) { const w = y < 10 ? 7.6 : lerp(8, 1.4, ((y - 10) / 46) ** 1.4); fine.push(curve([[-w, y], [0, y + 2.6], [w, y]], false, 6)); hatch.push([[w * 0.35, y + 3.8], [w * 0.9, y + 3.2]], [[w * 0.42, y + 5], [w * 0.88, y + 4.5]]); }
  for (let r = 0; r < 8; r++) for (let i = -2; i <= 2; i++) { const x = i * 2.9 + (r % 2 ? 1.4 : 0), y = -32 + r * 3.9; if (Math.abs(x) < 7.2) hatch.push([[x, y], [x * 1.08, y + 3.2]]); }
  return { shape: [fore, mirror(fore), hind, mirror(hind), body], bold, fine, hatch, stars: [[0, -20], [50, -38], [-50, -38], [97, -66], [-97, -66], [46, 32], [-46, 32], [38, -84], [-38, -84], [48, 68], [-48, 68], [0, 56], [76, 30], [-76, 30], [0, 16], [62, -6], [-62, -6]] };
};

// For sections of your own: a ship, a whale, an hourglass and a stag's crown of branches.
F.ship = () => {
  const bold = [], fine = [], hatch = [];
  const hull = curve([[-74, 22], [-66, 34], [-56, 52], [-44, 66]]).concat([[46, 66]], curve([[46, 66], [60, 52], [68, 34], [72, 14]])), deck = curve([[-74, 22], [-52, 32], [-20, 38], [16, 38], [40, 34]]).concat([[40, 34], [42, 16]], curve([[42, 16], [56, 15], [72, 14]]));
  bold.push(hull, deck); const wood = [...hull, ...deck.slice().reverse()];
  for (const k of [0.25, 0.5, 0.75]) { const l = []; for (let i = 0; i <= 30; i++) { const x = lerp(-72, 71, i / 30), top = x < 40 ? 38 - 16 * Math.abs((x - 0) / 74) ** 2.2 : 20, bot = 66; l.push([x, lerp(top, bot, k)]); } fine.push(...cut(l, wood)); }
  hatch.push(...shade(wood, 0, 2.2, { from: t => 0.70 + 0.05 * sin(t * 14), seed: 2, wild: 0.14, skip: t => t < 0.2 }), ...shade(wood, 0, 2.2, { to: 0.16, seed: 3, wild: 0.1, skip: t => t < 0.24 }));
  for (let i = 0; i < 5; i++) { const x = -34 + i * 15; bold.push(ring(x, 48, 2.6)); } for (let i = 0; i < 3; i++) bold.push([[47 + i * 7, 21], [51.4 + i * 7, 21], [51.4 + i * 7, 26.4], [47 + i * 7, 26.4], [47 + i * 7, 21]]);
  bold.push(curve([[-74, 22], [-86, 10], [-100, 2]]), curve([[-70, 27], [-84, 14], [-100, 4]])); // the bowsprit
  const sail = (x, top, w0, w1, h, belly) => { const l = curve([[x - w0, top], [x - w1 - belly * 0.4, top + h * 0.55], [x - w1 - belly, top + h]]), rr = curve([[x + w0, top], [x + w1 - belly * 0.6, top + h * 0.5], [x + w1 - belly, top + h]]), b = curve([[x - w1 - belly, top + h], [x - belly * 0.5, top + h - 5], [x + w1 - belly, top + h]]); const p = [...l, ...b, ...rr.slice().reverse()]; bold.push([...p, p[0]], [[x - w0 - 3, top], [x + w0 + 3, top]]); fine.push(curve([[x - w0 * 0.33, top], [x - w1 * 0.36 - belly * 0.7, top + h - 3.4]]), curve([[x + w0 * 0.33, top], [x + w1 * 0.30 - belly * 0.8, top + h - 3.6]])); hatch.push(...shade(p, 0, 2.3, { from: t => 0.72 + 0.06 * sin(t * 8), seed: Math.round(x + top), wild: 0.12 }), ...shade(p, 0, 2.3, { from: 0.30, to: t => 0.38 + 0.04 * sin(t * 11), seed: Math.round(x - top), wild: 0.08, skip: t => t < 0.3 })); return p; };
  const sails = [sail(-40, -58, 14, 20, 30, 5), sail(-40, -22, 20, 25, 38, 6), sail(6, -78, 15, 22, 32, 5), sail(6, -40, 22, 28, 52, 7)]; const late = [[60, -48], [34, 10], [66, 12]], lat = [...curve([[60, -48], [46, -16], [34, 10]]), ...curve([[34, 10], [50, 8], [66, 12]]), ...curve([[66, 12], [66, -18], [60, -48]])]; bold.push(lat); hatch.push(...shade(lat, 0, 2.3, { from: 0.6, seed: 8 }));
  for (const [x, y0, y1] of [[-40, -78, 34], [6, -98, 38], [57, -62, 15]]) { let l = [[[x - 1.4, y0], [x - 1.4, y1]], [[x + 1.4, y0], [x + 1.4, y1]]]; for (const p of [...sails, lat]) l = l.flatMap(q => cut(q, p, false)); bold.push(...l); bold.push(ring(x, y0 - 1.6, 1.6)); }
  for (const [x, y, k] of [[-40, -78, 1], [6, -98, 1.2], [57, -62, 0.9]]) { bold.push(curve([[x + 1.4, y], [x + 9 * k, y + 2], [x + 17 * k, y - 2], [x + 26 * k, y + 1.4]]), curve([[x + 1.4, y + 6 * k], [x + 9 * k, y + 6.4 * k], [x + 17 * k, y + 2.4 * k], [x + 26 * k, y + 1.4]])); }
  for (const [a, b] of [[[-100, 3], [-40, -70]], [[-94, 7], [-54, -58]], [[6, -90], [-24, 36]], [[6, -90], [40, 30]]]) { let l = [[a, b]]; for (const p of [...sails, lat]) l = l.flatMap(q => cut(q, p, false)); fine.push(...l); }
  for (const [y0, a, b, k] of [[68, -96, 96, 2.6], [75, -84, 88, 2], [82, -62, 70, 1.7], [89, -36, 46, 1.4]]) { const l = []; for (let q = a; q <= b; q += 2) l.push([q, y0 + k * sin(q * 0.27 + y0) + (y0 === 68 ? -1 : 0)]); (y0 === 68 ? bold : fine).push(l); }
  return { shape: [wood, ...sails, lat], bold, fine, hatch, stars: [[6, -100], [-40, -80], [57, -64], [-100, 3], [72, 14], [6, -40], [-40, -22], [46, 66], [-44, 66], [60, -48], [-26, 48], [11, 48], [-65, 16], [27, 12], [-60, -58], [28, -46]] };
};
F.whale = () => {
  const bold = [], fine = [], hatch = [];
  const back = curve([[-92, 6], [-88, -18], [-70, -36], [-42, -44], [-10, -40], [20, -24], [44, -4], [60, 4], [72, -4], [78, -18]]), under = curve([[-92, 6], [-90, 24], [-76, 40], [-48, 50], [-14, 48], [18, 38], [46, 24], [66, 16], [80, 2], [84, -14]]);
  bold.push(back, under); const body = [...back, ...under.slice().reverse()];
  const fluke = [...curve([[78, -18], [66, -30], [58, -48], [62, -62]]), ...curve([[62, -62], [72, -48], [84, -40], [86, -30]]), ...curve([[86, -30], [92, -42], [102, -48], [108, -44]]).map(([x, y]) => [x - 4, y]), ...curve([[104, -44], [104, -30], [96, -20], [84, -14]])]; bold.push(fluke); hatch.push(...shade([...fluke, [80, -16]], 30, 2, { from: 0.62, seed: 5 }));
  const mouth = curve([[-91, 14], [-76, 12], [-60, 4], [-48, 6]]); bold.push(mouth); bold.push(ring(-46, -4, 3.2)); fine.push(curve([[-52, -8], [-46, -10.6], [-40, -7]])); hatch.push(...shade(ring(-46, -4, 3.2), 0, 1, { inset: 0.2, holes: [ring(-45, -5, 0.9)] }));
  const belly = [...mouth, ...curve([[-48, 6], [-34, 22], [-8, 32], [22, 30], [52, 20]])]; fine.push(curve([[-48, 6], [-34, 22], [-8, 32], [22, 30], [52, 20]])); const bellyP = [...belly, ...under.slice().reverse().filter(p => p[0] < 52)];
  for (let i = 1; i < 8; i++) { const l = []; for (let k = 0; k <= 26; k++) { const t = k / 26, a = along(belly, 0.02 + t * 0.94), b = along(under, 0.09 + t * 0.62); l.push([lerp(a.x, b.x, i / 8), lerp(a.y, b.y, i / 8)]); } hatch.push(l); }
  const fin = [...curve([[-34, 26], [-26, 48], [-10, 66], [10, 74]]), ...curve([[10, 74], [8, 58], [-2, 40], [-14, 28]])]; bold.push(fin); hatch.push(...shade(fin, 40, 1.9, { from: 0.45, seed: 6 }));
  for (let r = 0; r < 7; r++) for (let i = 0; i < 26; i++) { const t = 0.10 + i / 26 * 0.68 + (r % 2) * 0.013, p = along(back, t), d = 3 + r * 3.6; if (d > 26 * sin(t * 2.9) + 3) continue; const x = p.x - sin(p.a) * d, y = p.y + cos(p.a) * d; hatch.push([[x, y], [x + cos(p.a) * (3.4 - r * 0.36), y + sin(p.a) * (3.4 - r * 0.36)]]); }
  // its breath
  for (const [dx, h, k] of [[-16, 34, 1], [-9, 44, 1], [0, 50, 0], [9, 44, -1], [16, 34, -1]]) { const l = curve([[-58, -46], [-58 + dx * 0.4, -46 - h * 0.7], [-58 + dx, -46 - h], [-58 + dx * 1.7, -46 - h * 0.86]]); (k ? fine : bold).push(k ? l : [[-58, -46], [-58, -98]]); }
  for (const [x, y] of [[-86, -72], [-74, -86], [-42, -86], [-30, -72]]) bold.push(star(x, y, 3, 4, 0.34)); bold.push(star(-58, -103, 4.2, 4, 0.34));
  for (const [y0, a, b] of [[70, -100, -30], [78, -78, 60], [86, -46, 40], [64, 30, 98]]) { const l = []; for (let q = a; q <= b; q += 2) l.push([q, y0 + 2 * sin(q * 0.22 + y0)]); fine.push(l); }
  return { shape: [body, [...fluke, [80, -16]], fin], bold, fine, hatch, stars: [[-46, -4], [62, -62], [104, -44], [-58, -103], [10, 74], [-92, 6], [44, -4], [-10, -40], [-48, 50], [18, 38], [-70, -36], [78, -18], [-86, -72], [-30, -72], [46, 24], [-8, 32]] };
};
F.glass = () => {
  const bold = [], fine = [], hatch = [];
  const side = curve([[30, -66], [34, -46], [28, -26], [12, -10], [3.4, 0], [12, 10], [28, 26], [34, 46], [30, 66]]); bold.push(side, mirror(side)); fine.push(side.map(([x, y]) => [x - 2.6, y]).slice(3, -3), mirror(side.map(([x, y]) => [x - 2.6, y]).slice(3, -3)));
  const plate = (y, s) => { const p = [[-48, y], [48, y], [48, y + s * 7], [-48, y + s * 7]], q = [[-42, y + s * 7], [42, y + s * 7], [38, y + s * 13], [-38, y + s * 13]]; bold.push([...p, p[0]], [...q, q[0]]); hatch.push(...shade(p, 90, 1.8, { skip: t => t < 0.62, seed: 1 }), ...shade(q, 90, 1.8, { skip: t => t < 0.66, seed: 2 })); for (let i = 0; i < 13; i++) fine.push(ring(-42 + i * 7, y + s * 3.5, 1.5)); return [p, q]; };
  const parts = [...plate(-66, -1), ...plate(66, 1)];
  const cols = []; for (const s of [-1, 1]) { const c = []; for (let i = 0; i <= 60; i++) { const y = lerp(-66, 66, i / 60), w = 2.6 + 1.6 * Math.abs(cos(y / 66 * PI * 2.5)) + (Math.abs(y) < 5 ? 1.6 : 0); c.push([y, w]); } const p = [...c.map(([y, w]) => [s * 43 - w, y]), ...c.slice().reverse().map(([y, w]) => [s * 43 + w, y])]; cols.push(p); bold.push([...p, p[0]]); hatch.push(...shade(p, 0, 2.2, { from: 0.5, seed: 3 })); }
  const glass = [...side, ...mirror(side).reverse()];
  const top = curve([[-27, -24], [-10, -29], [8, -25], [27, -28]]), heap = curve([[-29.6, 62], [-20, 52], [-8, 38], [0, 32], [9, 39], [20, 50], [29.6, 62]]); const sandTop = [...top, ...side.filter(p => p[1] > -26 && p[1] < 0).map(([x, y]) => [x - 2.6, y]), ...mirror(side.filter(p => p[1] > -26 && p[1] < 0).map(([x, y]) => [x - 2.6, y])).reverse()], sandLow = [...heap, [29, 65], [-29, 65]]; bold.push(top, heap); const rand = rng(4);
  for (const [p, n] of [[sandTop, 210], [sandLow, 260]]) { let k = 0; for (let i = 0; i < 6000 && k < n; i++) { const x = -34 + 68 * rand(), y = -66 + 132 * rand(); if (inside(p, x, y)) { hatch.push([[x, y], [x + 0.5, y]]); k++; } } }
  bold.push([[0, -2], [0, 31]]); for (let i = 0; i < 9; i++) hatch.push([[-1.6 + rand() * 3.2, 3 + i * 3], [-1.6 + rand() * 3.2, 3.8 + i * 3]]);
  fine.push(curve([[-26, -58], [-29, -44], [-24, -32]]), curve([[-24, 30], [-29.6, 44], [-27, 56]])); hatch.push(...shade(glass, 0, 2.2, { from: 0.9, seed: 9, wild: 0.04 }));
  for (const [y, s] of [[-79, -1], [79, 1]]) { bold.push([[-6, y], [-6, y + s * 5], [6, y + s * 5], [6, y]]); facets(0, y + s * 14, 9, 4, 0.36, -PI / 2, bold, fine, hatch, 1.2); }
  return { shape: [...parts, ...cols, glass], bold, fine, hatch, stars: [[0, 0], [0, -93], [0, 93], [-48, -73], [48, -73], [-48, 73], [48, 73], [0, 32], [-43, 0], [43, 0], [-27, -24], [27, -28], [-29.6, 62], [29.6, 62], [0, 52], [0, -50]] };
};

// The middle of a hemisphere: a rose like on a sea chart. shape: its light sides.
F.rose = () => {
  const bold = [], fine = [], hatch = [], shape = [], back = star(0, 0, 62, 4, 0.36, -PI / 4), front = star(0, 0, 100, 4, 0.24, -PI / 2);
  for (const l of cut(back, front.slice(0, -1), false)) bold.push(l); bold.push(front);
  for (const [p, n, a] of [[back, 4, -PI / 4], [front, 4, -PI / 2]]) for (let i = 0; i < n; i++) { const tip = p[i * 2], one = p[i * 2 + 1], two = p[(i * 2 + n * 2 - 1) % (n * 2)]; if (p === front) { fine.push([[0, 0], tip], [[0, 0], one]); shape.push([[0, 0], tip, one]); hatch.push(...shade([[0, 0], tip, two], (a + i * TAU / n) * 180 / PI + 90, 3.2, { inset: 0.4 })); } else { shape.push([[tip[0] * 0.42, tip[1] * 0.42], tip, [one[0] * 1, one[1] * 1]]); } }
  for (const r of [44, 49]) fine.push(...cut(ring(0, 0, r), front.slice(0, -1), false).flatMap(l => cut(l, back.slice(0, -1), false))); for (let i = 0; i < 48; i++) { const a = i / 48 * TAU, p = [[cos(a) * 44, sin(a) * 44], [cos(a) * 49, sin(a) * 49]]; if (!inside(front, ...p[0]) && !inside(back, ...p[0]) && !inside(back, ...p[1])) hatch.push(p); }
  return { shape, bold, fine, hatch, stars: [[0, 0]] };
};
// The marks on the moon.
F.moon = () => {
  const fine = [], hatch = [], bold = [], shape = [], disc = ring(0, 0, 99);
  const seas = [curve([[-62, -38], [-40, -58], [-14, -52], [-8, -30], [-24, -10], [-52, -8], [-68, -20]], true), curve([[6, -48], [26, -58], [42, -42], [36, -24], [14, -24]], true), curve([[20, -14], [46, -18], [58, 2], [42, 20], [22, 12]], true), curve([[60, -30], [74, -34], [80, -16], [68, -8]], true), curve([[-78, 0], [-52, 2], [-40, 22], [-52, 46], [-70, 38], [-84, 18]], true), curve([[-26, 26], [-4, 22], [6, 40], [-12, 54], [-28, 44]], true)];
  for (const p of seas) { shape.push(p); }
  for (const [x, y, r] of [[-6, 74, 9], [26, 62, 6], [34, 40, 4], [-30, 66, 5], [12, 4, 5], [-8, 8, 4], [70, 26, 6], [58, 48, 5], [-24, -76, 5], [30, -78, 4], [-88, -18, 3.4], [46, 72, 4]]) { fine.push(ring(x, y, r)); hatch.push(...shade(ring(x, y, r), 0, 2.2, { to: 0.45 })); }
  for (let i = 0; i < 14; i++) { const a = i / 14 * TAU + 0.2; hatch.push([[-6 + cos(a) * 12, 74 + sin(a) * 12], [-6 + cos(a) * (18 + 9 * (i % 3)), 74 + sin(a) * (18 + 9 * (i % 3))]].map(p => p)); }
  return { shape, bold: [], fine, hatch: hatch.flatMap(l => cut(l, disc)), stars: [] };
};
export default F;
