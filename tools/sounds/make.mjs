// Bowerbird's own sounds, made from nothing but sums: struck wood, struck glass, paper and a bird.
// node tools/sounds/make.mjs writes assets/sounds/*.pcm (48000 points a second, two sides, 16 bit).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
const RATE = 48000, TAU = Math.PI * 2;
const out = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', '..', 'assets', 'sounds');

// The same numbers every time, so the files only change when this file does.
let seed = 1;
const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647) * 2 - 1;

const sheet = seconds => [new Float64Array(seconds * RATE | 0), new Float64Array(seconds * RATE | 0)];
/** Adds a voice at `at` seconds, `side` from -1 (left) to 1 (right). */
function add(s, at, seconds, side, f) {
  const l = Math.cos((side + 1) * Math.PI / 4), r = Math.sin((side + 1) * Math.PI / 4);
  const from = at * RATE | 0, n = seconds * RATE | 0;
  for (let i = 0; i < n && from + i < s[0].length; i++) {
    const v = f(i / RATE, seconds);
    s[0][from + i] += v * l;
    s[1][from + i] += v * r;
  }
}
const rise = (t, a) => Math.min(1, t / a);
/** Something struck: its tones, how strong each is and how fast it dies. */
function struck(s, at, hz, level, side, tones, decay) {
  add(s, at, decay * 6, side, t => {
    let v = 0;
    for (const [times, strength, dies] of tones) v += strength * Math.sin(TAU * hz * times * t) * Math.exp(-t / (decay * dies));
    return v * level * rise(t, 0.0015);
  });
}
const WOOD = [[1, 1, 1], [3.93, 0.32, 0.3], [9.2, 0.1, 0.12]];
const GLASS = [[1, 1, 1], [2.76, 0.42, 0.55], [5.4, 0.18, 0.3], [8.93, 0.07, 0.18]];
const wood = (s, at, hz, level = 1, side = 0, decay = 0.05) => struck(s, at, hz, level, side, WOOD, decay);
const glass = (s, at, hz, level = 1, side = 0, decay = 0.18) => struck(s, at, hz, level, side, GLASS, decay);
/** Air or paper: noise through a band that can slide. */
function air(s, at, seconds, from, to, level, side = 0, q = 2.2, shape = t => Math.sin(Math.PI * t)) {
  let low = 0, band = 0;
  add(s, at, seconds, side, t => {
    const x = t / seconds, f = 2 * Math.sin(Math.PI * (from * (to / from) ** x) / RATE);
    low += f * band;
    band += f * (rand() - low - band / q);
    return band * level * shape(x);
  });
}
/** A bird's whistle: one tone that slides, with a flutter. */
function chirp(s, at, seconds, from, to, level, side = 0, flutter = 28, depth = 0.03) {
  let phase = 0;
  add(s, at, seconds, side, t => {
    const x = t / seconds, hz = from * (to / from) ** x * (1 + depth * Math.sin(TAU * flutter * t));
    phase += TAU * hz / RATE;
    return (Math.sin(phase) + 0.18 * Math.sin(2 * phase)) * level * Math.sin(Math.PI * x) ** 1.4;
  });
}
/** A soft held tone. */
function pad(s, at, seconds, hz, level, side = 0, attack = 0.25) {
  add(s, at, seconds, side, t => {
    const env = rise(t, attack) * Math.min(1, (seconds - t) / (seconds * 0.55));
    return (Math.sin(TAU * hz * t) + 0.5 * Math.sin(TAU * hz * 1.003 * t + 1) + 0.16 * Math.sin(TAU * hz * 2 * t)) * env * level;
  });
}
/** A small room around it. */
function room(s, wet, seconds = 0.5) {
  for (const [c, delays] of [[0, [1423, 1781, 2137, 2551]], [1, [1493, 1867, 2203, 2647]]]) {
    const dry = s[c].slice(), sum = new Float64Array(dry.length);
    for (const d of delays) {
      const buf = new Float64Array(d), back = 10 ** (-3 * d / RATE / seconds);
      let damp = 0;
      for (let i = 0, j = 0; i < dry.length; i++, j = (j + 1) % d) {
        const y = buf[j];
        damp += 0.45 * (y - damp);
        buf[j] = dry[i] + damp * back;
        sum[i] += y / delays.length;
      }
    }
    for (let i = 0; i < dry.length; i++) s[c][i] = dry[i] + sum[i] * wet;
  }
}
/** Brings it to a loudness (of the part that can be heard), never past 0.95, and ends it without a click. */
function finish(s, loud) {
  const n = s[0].length;
  const peak = () => Math.max(...s.map(c => c.reduce((m, v) => Math.max(m, Math.abs(v)), 0)));
  for (let round = 0; round < 6; round++) {
    const p = peak();
    let sum = 0, k = 0;
    for (const c of s) for (const v of c) if (Math.abs(v) > p * 0.05) { sum += v * v; k++; }
    const gain = loud / Math.sqrt(sum / k);
    for (const c of s) for (let i = 0; i < n; i++) {
      const v = c[i] * gain;
      c[i] = Math.abs(v) < 0.7 ? v : Math.sign(v) * (0.7 + 0.25 * Math.tanh((Math.abs(v) - 0.7) / 0.25));
    }
  }
  const tail = Math.min(n, RATE * 0.03 | 0);
  for (const c of s) for (let i = 0; i < tail; i++) c[n - 1 - i] *= i / tail;
  const b = Buffer.alloc(n * 4);
  for (let i = 0; i < n; i++) for (let c = 0; c < 2; c++) b.writeInt16LE(Math.round(s[c][i] * 32767), i * 4 + c * 2);
  return b;
}
const make = (name, seconds, loud, f) => {
  seed = 7 + name.length * 131;
  const s = sheet(seconds);
  f(s);
  fs.writeFileSync(path.join(out, name + '.pcm'), finish(s, loud));
};
const C5 = 523.25, D5 = 587.33, E5 = 659.25, G5 = 783.99, A5 = 880, B5 = 987.77, D6 = 1174.66, E6 = 1318.51, G6 = 1567.98;

make('move', 0.16, 0.30, s => { wood(s, 0, D6, 1, 0, 0.022); air(s, 0, 0.02, 3200, 2600, 0.25, 0, 1.2); });
make('end', 0.2, 0.32, s => { wood(s, 0, 247, 1, 0, 0.035); wood(s, 0.012, 196, 0.5, 0, 0.03); });
make('select', 0.6, 0.24, s => { wood(s, 0, E5, 0.9, -0.2, 0.06); glass(s, 0.055, B5, 0.7, 0.2, 0.11); room(s, 0.25, 0.35); });
make('back', 0.55, 0.23, s => { wood(s, 0, B5, 0.7, 0.2, 0.045); wood(s, 0.07, E5, 1, -0.2, 0.07); room(s, 0.2, 0.3); });
make('section', 0.5, 0.21, s => {
  air(s, 0, 0.2, 700, 2600, 0.5, -0.35, 3);
  glass(s, 0.06, G5, 0.55, 0.3, 0.09);
  room(s, 0.22, 0.3);
});
make('untick', 0.12, 0.23, s => { chirp(s, 0, 0.09, 900, 430, 1, 0, 0, 0); });
make('tick', 0.6, 0.17, s => { wood(s, 0, G5, 0.6, -0.1, 0.03); glass(s, 0.03, D6, 0.8, 0.1, 0.12); glass(s, 0.09, G6, 0.6, 0.25, 0.14); room(s, 0.3, 0.45); });
make('choose', 0.34, 0.26, s => { wood(s, 0, G5, 0.9, -0.15, 0.04); wood(s, 0.05, D6, 0.8, 0.15, 0.05); room(s, 0.15, 0.25); });
make('cancel', 0.3, 0.22, s => { wood(s, 0, 392, 1, 0, 0.04); wood(s, 0.085, 370, 0.7, 0, 0.04); });
make('close', 0.38, 0.19, s => { air(s, 0, 0.22, 2400, 500, 0.6, 0, 3); wood(s, 0.1, 330, 0.7, 0, 0.05); room(s, 0.15, 0.25); });
make('options', 0.18, 0.25, s => { chirp(s, 0, 0.045, 520, 1040, 0.8, 0, 0, 0); wood(s, 0.035, A5, 0.8, 0, 0.028); });
make('page', 0.45, 0.16, s => {
  for (let i = 0; i < 9; i++) {
    const at = 0.008 + i * 0.026 + Math.abs(rand()) * 0.012;
    air(s, at, 0.035 + Math.abs(rand()) * 0.03, 1800 + Math.abs(rand()) * 3400, 1400 + Math.abs(rand()) * 2000, 0.3 + Math.abs(rand()) * 0.4, -0.5 + i / 8, 1.1);
  }
  air(s, 0, 0.3, 900, 1500, 0.18, 0, 1.4);
});
make('popup', 0.36, 0.27, s => { chirp(s, 0, 0.11, 380, 1180, 0.9, -0.2, 0, 0); glass(s, 0.09, D6, 0.4, 0.2, 0.06); room(s, 0.2, 0.3); });
make('saved', 1.05, 0.18, s => { [C5, E5, G5, B5 * 1.0].forEach((f, i) => glass(s, i * 0.07, f, 0.7, -0.45 + i * 0.3, 0.2)); room(s, 0.35, 0.7); });
make('problem', 0.45, 0.31, s => { wood(s, 0, 220, 1, -0.1, 0.06); wood(s, 0.002, 233, 0.8, 0.1, 0.06); wood(s, 0.16, 208, 1, 0, 0.07); });
make('home', 1.5, 0.18, s => {
  [[196, -0.3], [293.66, 0.3], [392, 0]].forEach(([f, side]) => pad(s, 0, 1.3, f, 0.3, side, 0.08));
  wood(s, 0, 392, 0.8, 0, 0.12);
  glass(s, 0.12, D5, 0.35, 0.3, 0.25);
  room(s, 0.4, 0.8);
});
make('open', 1.1, 0.2, s => {
  air(s, 0, 0.4, 400, 3000, 0.35, 0, 3);
  [G5, B5, D6].forEach((f, i) => glass(s, 0.18 + i * 0.075, f, 0.7, -0.4 + i * 0.4, 0.2));
  pad(s, 0.1, 0.85, 392, 0.14);
  room(s, 0.35, 0.7);
});
make('trophy', 1.3, 0.23, s => {
  chirp(s, 0, 0.11, 2100, 3100, 0.45, -0.4, 34, 0.04);
  chirp(s, 0.13, 0.09, 2500, 2200, 0.4, -0.2, 34, 0.04);
  chirp(s, 0.25, 0.2, 2300, 3500, 0.45, 0.25, 26, 0.05);
  [G5, D6, E6, G6].forEach((f, i) => glass(s, 0.42 + i * 0.065, f, 0.75, -0.45 + i * 0.3, 0.22));
  room(s, 0.35, 0.8);
});
make('start', 3.6, 0.2, s => {
  [[146.83, -0.2], [220, 0.25], [293.66, -0.4], [369.99, 0.4], [E5, 0]].forEach(([f, side], i) => pad(s, i * 0.12, 3.2 - i * 0.12, f, i ? 0.22 : 0.3, side, 0.7));
  [D5, A5, E6].forEach((f, i) => glass(s, 0.55 + i * 0.22, f, 0.35, -0.5 + i * 0.5, 0.45));
  chirp(s, 1.35, 0.13, 2000, 3000, 0.12, -0.5, 30, 0.04);
  chirp(s, 1.52, 0.18, 2700, 3400, 0.12, -0.45, 24, 0.05);
  room(s, 0.5, 1.4);
});
console.log('made 19 sounds in', out);
