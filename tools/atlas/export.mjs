// export.mjs figures.rs: writes the figures the way the app reads them.
import fs from 'node:fs'; import F from './figures.mjs'; import { path, inside, thin } from './lib.mjs';
const tint = { tower: 'E0A95F', wanderer: '86AEE0', banner: 'DE7768', dragon: '84C093', key: 'E6C768', comet: 'B094DE', sun: 'EA9F58', vase: 'D98C6C', dividers: '7CA8E8', owl: '8ECBA2', moth: 'D3AFD0', ship: '79C2C4', whale: '8FA6DE', glass: 'D9B98C', rose: 'E8C07A', moon: 'F3E9CF' };
const about = { tower: 'A tower on a rock in the sea', wanderer: 'Somebody on the road, with a staff and a light', banner: 'A banner', dragon: 'A dragon', key: 'A key', comet: 'A comet', sun: 'A sun with an eye', vase: 'A vase', dividers: 'Dividers that draw a circle', owl: 'An owl on a book', moth: 'A moth', ship: 'A ship', whale: 'A whale', glass: 'An hourglass', rose: 'The rose in the middle of a hemisphere', moon: 'What you see on the moon' };
let out = `//! The figures in the sky, drawn for this app in the manner of old star atlases. Made by \`tools/atlas/export.mjs\`, so don't change them here.\n//!\n//! Each stands in a circle of 100 around the middle.\n\npub struct Figure {\n    pub name: &'static str,\n    /// The colour it's washed with.\n    pub tint: u32,\n    /// Its outline, to fill and to find places in.\n    pub shape: &'static str,\n    /// Strong lines, fine ones, and those that make shade.\n    pub bold: &'static str,\n    pub fine: &'static str,\n    pub hatch: &'static str,\n    /// Where the first notes stand, the most important place first.\n    pub stars: &'static [(f32, f32)],\n}\n`;
const names = Object.keys(F); let bytes = 0;
out += `/// The one with this name.\npub fn figure(name: &str) -> usize {\n    FIGURES.iter().position(|f| f.name == name).unwrap_or(0)\n}\npub const FIGURES: [Figure; ${names.length}] = [\n`;
for (const n of names) {
  const f = F[n](), stars = []; // all outlines go the same way around, so they can lie on top of each other
  const area = l => l.reduce((s, p, i) => { const q = l[(i + 1) % l.length]; return s + p[0] * q[1] - q[0] * p[1]; }, 0); f.shape = f.shape.map(l => area(l) < 0 ? l.slice().reverse() : l);
  for (const p of f.stars) if (stars.every(q => Math.hypot(p[0] - q[0], p[1] - q[1]) >= 19.5)) stars.push(p);
  const far = Math.max(...[...f.bold, ...f.fine].flat().map(p => Math.hypot(p[0], p[1])));
  const l = k => path(f[k].map(q => thin(q, 0.05)), k === 'shape'); const [a, b, c, d] = ['shape', 'bold', 'fine', 'hatch'].map(l); bytes += a.length + b.length + c.length + d.length;
  console.log(n.padEnd(9), 'places', stars.length, 'of', f.stars.length, ' bytes', a.length, b.length, c.length, d.length, ' reaches', far.toFixed(0));
  const wrap = s => { let o = '"', w = 0; for (const part of s.split(/(?<=z|\d)(?=M)/)) { if (w + part.length > 116 && w) { o += '\\\n            '; w = 0; } let p = part; while (p.length > 116) { let at = p.lastIndexOf(' ', 116); if (at < 40) at = p.lastIndexOf('-', 116); o += p.slice(0, at) + '\\\n            '; p = p.slice(at); if (p[0] === ' ') p = '\\x20' + p.slice(1); } o += p; w += p.length; } return o + '"'; };
  const num = v => { const s = (Math.round(v * 10) / 10).toString(); return s.includes('.') ? s : s + '.0'; };
  out += `    // ${about[n]}.\n    Figure {\n        name: "${n}",\n        tint: 0x${tint[n].toLowerCase()},\n        shape: ${wrap(a)},\n        bold: ${wrap(b)},\n        fine: ${wrap(c)},\n        hatch: ${wrap(d)},\n        stars: &[${stars.map(p => `(${num(p[0])}, ${num(p[1])})`).join(', ')}],\n    },\n`;
}
out += '];\n'; fs.writeFileSync(process.argv[2], out); console.log('all', (bytes / 1024).toFixed(0), 'KB');
