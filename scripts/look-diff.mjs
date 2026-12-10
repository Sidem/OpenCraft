// Does a build still look the same? Compares the views `frame-bench.mjs` wrote with `SHOTS=<dir>` for two builds, pixel by
// pixel, and writes side-by-sides (before | after | difference) as PNGs a person can check. No dependencies.
//   node scripts/look-diff.mjs <before-dir> <after-dir> [png-dir]
// Per view: mean ΔE (CIE76 in CIELAB after a 1-pixel Gaussian blur, roughly what the eye resolves at desk distance), and the
// share of pixels over 2.3 (a just noticeable difference) and over 10 (plainly different). The same build shot twice gives
// the noise floor; a change is a look change only when it clearly exceeds that.
import { readdirSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import { deflateSync } from 'node:zlib';

const [before, after, pngDir] = process.argv.slice(2);
if (!after) throw new Error('usage: node scripts/look-diff.mjs <before-dir> <after-dir> [png-dir]');

/** A shot: 8-byte header (width, height) then RGBA rows bottom-up, as WebGL reads them. */
function read(file) {
  const b = readFileSync(file);
  return { w: b.readUInt32LE(0), h: b.readUInt32LE(4), px: b.subarray(8) };
}

const toLinear = new Float32Array(256).map((_, i) => { const c = i / 255; return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4; });

/** Linear RGB, blurred by a separable Gaussian (sigma 1 px), as three planes. */
function blurred({ w, h, px }) {
  const k = [0.0044, 0.054, 0.242, 0.399, 0.242, 0.054, 0.0044];
  const planes = [0, 1, 2].map((c) => { const p = new Float32Array(w * h); for (let i = 0; i < w * h; i++) p[i] = toLinear[px[i * 4 + c]]; return p; });
  const tmp = new Float32Array(w * h);
  for (const p of planes) {
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      let s = 0;
      for (let j = -3; j <= 3; j++) s += k[j + 3] * p[y * w + Math.min(w - 1, Math.max(0, x + j))];
      tmp[y * w + x] = s;
    }
    for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
      let s = 0;
      for (let j = -3; j <= 3; j++) s += k[j + 3] * tmp[Math.min(h - 1, Math.max(0, y + j)) * w + x];
      p[y * w + x] = s;
    }
  }
  return planes;
}

function lab(r, g, b, out) {
  const f = (t) => (t > 0.008856 ? Math.cbrt(t) : 7.787 * t + 16 / 116);
  const x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.9505), y = f(0.2126 * r + 0.7152 * g + 0.0722 * b), z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.089);
  out[0] = 116 * y - 16; out[1] = 500 * (x - y); out[2] = 200 * (y - z);
}

const CRC = new Uint32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0; });
function crc32(buf) { let c = 0xffffffff; for (const b of buf) c = CRC[(c ^ b) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0; }
function png(w, h, rgb) {
  const raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) rgb.copy(raw, y * (w * 3 + 1) + 1, y * w * 3, (y + 1) * w * 3);
  const chunk = (type, data) => {
    const len = Buffer.alloc(4), crc = Buffer.alloc(4), td = Buffer.concat([Buffer.from(type), data]);
    len.writeUInt32BE(data.length);
    crc.writeUInt32BE(crc32(td));
    return Buffer.concat([len, td, crc]);
  };
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4); ihdr[8] = 8; ihdr[9] = 2;
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', ihdr), chunk('IDAT', deflateSync(raw, { level: 6 })), chunk('IEND', Buffer.alloc(0))]);
}

if (pngDir) mkdirSync(pngDir, { recursive: true });
const rows = [];
for (const name of readdirSync(before).filter((f) => f.endsWith('.rgba')).sort()) {
  const a = read(path.join(before, name)), b = read(path.join(after, name));
  if (a.w !== b.w || a.h !== b.h) throw new Error(`${name}: ${a.w}×${a.h} vs ${b.w}×${b.h}`);
  const { w, h } = a, pa = blurred(a), pb = blurred(b), la = [0, 0, 0], lb = [0, 0, 0], de = new Float32Array(w * h);
  let sum = 0, jnd = 0, plain = 0;
  for (let i = 0; i < w * h; i++) {
    lab(pa[0][i], pa[1][i], pa[2][i], la);
    lab(pb[0][i], pb[1][i], pb[2][i], lb);
    const d = Math.hypot(la[0] - lb[0], la[1] - lb[1], la[2] - lb[2]);
    de[i] = d; sum += d;
    if (d > 2.3) jnd++;
    if (d > 10) plain++;
  }
  const row = { view: name.replace('.rgba', ''), meanDE: +(sum / (w * h)).toFixed(3), overJnd: +((100 * jnd) / (w * h)).toFixed(2), overTen: +((100 * plain) / (w * h)).toFixed(3) };
  rows.push(row);
  console.log(`${row.view}  mean ΔE ${row.meanDE.toFixed(3)}  >2.3: ${row.overJnd.toFixed(2)}%  >10: ${row.overTen.toFixed(3)}%`);
  if (pngDir) {
    // Half size, top-down: before | after | difference (ΔE × 25 in red, ΔE over 10 in yellow).
    const hw = w >> 1, hh = h >> 1, out = Buffer.alloc(hw * 3 * hh * 3);
    for (let y = 0; y < hh; y++) for (let x = 0; x < hw; x++) {
      const src = ((h - 1 - y * 2) * w + x * 2), o = (y * hw * 3 + x) * 3;
      for (let c = 0; c < 3; c++) { out[o + c] = a.px[src * 4 + c]; out[o + hw * 3 + c] = b.px[src * 4 + c]; }
      const d = Math.max(de[src], de[src + 1], de[src - w] ?? 0, de[src - w + 1] ?? 0);
      out[o + hw * 6] = Math.min(255, d * 25); out[o + hw * 6 + 1] = d > 10 ? 255 : 0; out[o + hw * 6 + 2] = 0;
    }
    writeFileSync(path.join(pngDir, `${row.view}.png`), png(hw * 3, hh, out));
  }
}
const mean = (k) => rows.reduce((s, r) => s + r[k], 0) / rows.length;
console.log(`all views  mean ΔE ${mean('meanDE').toFixed(3)}  >2.3: ${mean('overJnd').toFixed(2)}%  >10: ${mean('overTen').toFixed(3)}%  (worst view mean ΔE ${Math.max(...rows.map((r) => r.meanDE)).toFixed(3)})`);
