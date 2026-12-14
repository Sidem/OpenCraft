// Skinned character mesh primitives and 22-bone bind pose (`avatars.ts`, mirrors `crates/engine/src/avatars/skeleton.rs`).
// Vertex layout (22 floats): pos(3), norm(3), joints(4), weights(4), uvMat(u, v, mat, 0), extra(ao, partBit, finger, aux).
// All builders compute smooth area-weighted vertex normals across rings and support radial normal softening.

export const BONE = {
  pelvis: 0, spine: 1, chest: 2, neck: 3, head: 4, hairTail: 5, scarfTail: 6,
  upperArmL: 7, forearmL: 8, handL: 9, upperArmR: 10, forearmR: 11, handR: 12,
  thighL: 13, shinL: 14, footL: 15, toeL: 16,
  thighR: 17, shinR: 18, footR: 19, toeR: 20, skirtBack: 21,
} as const;

/** Bind-pose joint origins (metres, feet at y = 0, facing -Z). Must match `skeleton.rs::BIND`. */
export const BIND: readonly (readonly [number, number, number])[] = [
  [0.000, 0.940, 0.000],  // 0 pelvis
  [0.000, 1.070, 0.000],  // 1 spine
  [0.000, 1.240, 0.000],  // 2 chest
  [0.000, 1.430, 0.000],  // 3 neck
  [0.000, 1.545, 0.000],  // 4 head
  [0.000, 1.560, 0.095],  // 5 hairTail
  [-0.045, 1.400, 0.105], // 6 scarfTail
  [-0.205, 1.385, 0.005], // 7 upperArmL
  [-0.220, 1.115, 0.015], // 8 forearmL
  [-0.215, 0.865, 0.005], // 9 handL
  [0.205, 1.385, 0.005],  // 10 upperArmR
  [0.220, 1.115, 0.015],  // 11 forearmR
  [0.215, 0.865, 0.005],  // 12 handR
  [-0.095, 0.920, 0.000], // 13 thighL
  [-0.098, 0.495, -0.005],// 14 shinL
  [-0.098, 0.090, 0.008], // 15 footL
  [-0.098, 0.032, -0.105],// 16 toeL
  [0.095, 0.920, 0.000],  // 17 thighR
  [0.098, 0.495, -0.005], // 18 shinR
  [0.098, 0.090, 0.008],  // 19 footR
  [0.098, 0.032, -0.105], // 20 toeR
  [0.000, 0.900, 0.025],  // 21 skirtBack
];

export const PART_BIT = { body: 1, armL: 2, armR: 4 } as const;

export const MAT = {
  skin: 0, face: 1, tunic: 2, tunicTrim: 3, undershirt: 4, trousers: 5,
  leather: 6, leatherDark: 7, brass: 8, scarf: 9, hair: 10,
  eyeWhite: 11, eyeIris: 12, eyelid: 13, brow: 14, lip: 15, bootSole: 16, glove: 17, helmet: 18,
} as const;

export const VERT_FLOATS = 22;

export type Vec3 = readonly [number, number, number];
export type BoneWeight = readonly [number, number]; // [boneIdx, weight]

export interface SkinBuilder {
  v: number[];
  idx: number[];
}

export function makeSkinBuilder(): SkinBuilder {
  return { v: [], idx: [] };
}

/** Packs up to 4 normalized bone weights into `[j0..j3, w0..w3]`. */
function packWeights(bw: readonly BoneWeight[]): [number, number, number, number, number, number, number, number] {
  let sum = 0;
  for (const [, w] of bw) sum += w;
  const inv = sum > 1e-6 ? 1 / sum : 1;
  const j = [0, 0, 0, 0], w = [0, 0, 0, 0];
  for (let i = 0; i < Math.min(4, bw.length); i++) {
    j[i] = bw[i]![0];
    w[i] = bw[i]![1] * inv;
  }
  return [j[0]!, j[1]!, j[2]!, j[3]!, w[0]!, w[1]!, w[2]!, w[3]!];
}

export function pushSkinVert(
  b: SkinBuilder, x: number, y: number, z: number, nx: number, ny: number, nz: number,
  bw: readonly BoneWeight[], u: number, v: number, mat: number,
  ao: number, partBit: number, finger = 0, aux = 0,
): number {
  const len = Math.hypot(nx, ny, nz) || 1;
  const [j0, j1, j2, j3, w0, w1, w2, w3] = packWeights(bw);
  const id = b.v.length / VERT_FLOATS;
  b.v.push(
    x, y, z, nx / len, ny / len, nz / len,
    j0, j1, j2, j3, w0, w1, w2, w3,
    u, v, mat, 0,
    ao, partBit, finger, aux,
  );
  return id;
}

/** Recomputes smooth area-weighted normals for triangles added since `idxStart` on vertices from `vertStart`. */
export function computeSmoothNormals(
  b: SkinBuilder, vertStart: number, idxStart: number,
  softCenter?: Vec3, softMix = 0,
): void {
  const count = b.v.length / VERT_FLOATS - vertStart;
  const acc = new Float32Array(count * 3);
  for (let i = idxStart; i < b.idx.length; i += 3) {
    const ia = b.idx[i]!, ib = b.idx[i + 1]!, ic = b.idx[i + 2]!;
    const oa = ia * VERT_FLOATS, ob = ib * VERT_FLOATS, oc = ic * VERT_FLOATS;
    const ux = b.v[ob]! - b.v[oa]!, uy = b.v[ob + 1]! - b.v[oa + 1]!, uz = b.v[ob + 2]! - b.v[oa + 2]!;
    const vx = b.v[oc]! - b.v[oa]!, vy = b.v[oc + 1]! - b.v[oa + 1]!, vz = b.v[oc + 2]! - b.v[oa + 2]!;
    const nx = uy * vz - uz * vy, ny = uz * vx - ux * vz, nz = ux * vy - uy * vx;
    for (const k of [ia, ib, ic]) {
      const o = (k - vertStart) * 3;
      if (o >= 0 && o < acc.length) { acc[o]! += nx; acc[o + 1]! += ny; acc[o + 2]! += nz; }
    }
  }
  for (let k = 0; k < count; k++) {
    const vo = (vertStart + k) * VERT_FLOATS;
    let nx = acc[k * 3]!, ny = acc[k * 3 + 1]!, nz = acc[k * 3 + 2]!;
    const len = Math.hypot(nx, ny, nz) || 1;
    nx /= len; ny /= len; nz /= len;
    if (softCenter && softMix > 0) {
      let sx = b.v[vo]! - softCenter[0], sy = b.v[vo + 1]! - softCenter[1], sz = b.v[vo + 2]! - softCenter[2];
      const sl = Math.hypot(sx, sy, sz) || 1;
      sx /= sl; sy /= sl; sz /= sl;
      nx = nx * (1 - softMix) + sx * softMix;
      ny = ny * (1 - softMix) + sy * softMix;
      nz = nz * (1 - softMix) + sz * softMix;
      const ml = Math.hypot(nx, ny, nz) || 1;
      nx /= ml; ny /= ml; nz /= ml;
    }
    b.v[vo + 3] = nx; b.v[vo + 4] = ny; b.v[vo + 5] = nz;
  }
}

export interface LoftRing {
  cx: number; cy: number; cz: number;
  rx: number; rz: number;
  v: number; ao: number;
  bw: readonly BoneWeight[];
  /** Optional cross-section modulation `(angle) => [scaleX, scaleZ, dy]` for sculpted anatomy (jaw, chest, tunic slit). */
  shape?: (angle: number) => readonly [number, number, number];
  /** Optional per-vertex bone-weight override by angle (e.g. front vs back skirt hem). */
  bwAt?: (angle: number) => readonly BoneWeight[];
  finger?: number;
  aux?: number;
}

/**
 * Builds a continuous vertical sculpted loft from bottom ring to top ring (`rings[0]` lowest -> `rings[n-1]` highest).
 * Triangles wind CCW viewed from outside. Smooth normals are computed across the entire surface.
 */
export function addLoft(
  b: SkinBuilder, rings: readonly LoftRing[], segs: number, mat: number, partBit: number,
  closeBottom = false, closeTop = false, softCenter?: Vec3, softMix = 0,
): void {
  const vertStart = b.v.length / VERT_FLOATS;
  const idxStart = b.idx.length;
  const row = segs + 1;

  for (const r of rings) {
    for (let s = 0; s <= segs; s++) {
      const a = (s / segs) * Math.PI * 2;
      const ca = Math.cos(a), sa = Math.sin(a); // a=0 -> +X, a=PI/2 -> -Z (front!), a=PI -> -X, a=3PI/2 -> +Z (back)
      const [sx, sz, dy] = r.shape ? r.shape(a) : [1, 1, 0];
      const x = r.cx + r.rx * sx * ca;
      const y = r.cy + dy;
      const z = r.cz - r.rz * sz * sa;
      const bw = r.bwAt ? r.bwAt(a) : r.bw;
      pushSkinVert(b, x, y, z, ca, 0, -sa, bw, s / segs, r.v, mat, r.ao, partBit, r.finger ?? 0, r.aux ?? 0);
    }
  }
  for (let i = 0; i < rings.length - 1; i++) {
    const r0 = vertStart + i * row, r1 = r0 + row;
    for (let s = 0; s < segs; s++) {
      const a = r0 + s, b0 = a + 1, c = r1 + s, d = c + 1;
      b.idx.push(a, b0, d, a, d, c);
    }
  }
  if (closeBottom) {
    const r = rings[0]!;
    const center = pushSkinVert(b, r.cx, r.cy, r.cz, 0, -1, 0, r.bw, 0.5, r.v, mat, r.ao * 0.88, partBit, r.finger ?? 0, r.aux ?? 0);
    for (let s = 0; s < segs; s++) b.idx.push(center, vertStart + s + 1, vertStart + s);
  }
  if (closeTop) {
    const r = rings[rings.length - 1]!;
    const topRow = vertStart + (rings.length - 1) * row;
    const center = pushSkinVert(b, r.cx, r.cy, r.cz, 0, 1, 0, r.bw, 0.5, r.v, mat, r.ao, partBit, r.finger ?? 0, r.aux ?? 0);
    for (let s = 0; s < segs; s++) b.idx.push(center, topRow + s, topRow + s + 1);
  }
  computeSmoothNormals(b, vertStart, idxStart, softCenter, softMix);
}

export interface TubeFrame {
  p: Vec3;
  /** Elliptical half-widths along local `u` (right/dorsal) and `w` (front/palmar). */
  ru: number; rw: number;
  v: number; ao: number;
  bw: readonly BoneWeight[];
  finger?: number;
  aux?: number;
  /** Optional asymmetry shift along `u` and `w`. */
  shiftU?: number; shiftW?: number;
}

/**
 * Sweeps a continuous smooth elliptical tube along `frames` (`frames[0]` -> `frames[n-1]`), with `hintU` orienting the
 * cross-section's `u` axis. Used for arms, legs, fingers, thumb, straps and cuffs.
 */
export function addTube(
  b: SkinBuilder, frames: readonly TubeFrame[], segs: number, hintU: Vec3, mat: number, partBit: number,
  closeStart = false, closeEnd = false, softCenter?: Vec3, softMix = 0,
): void {
  const vertStart = b.v.length / VERT_FLOATS;
  const idxStart = b.idx.length;
  const row = segs + 1;
  const n = frames.length;

  for (let i = 0; i < n; i++) {
    const f = frames[i]!;
    const pPrev = frames[Math.max(0, i - 1)]!.p;
    const pNext = frames[Math.min(n - 1, i + 1)]!.p;
    let tx = pNext[0] - pPrev[0], ty = pNext[1] - pPrev[1], tz = pNext[2] - pPrev[2];
    const tl = Math.hypot(tx, ty, tz) || 1;
    tx /= tl; ty /= tl; tz /= tl;
    // Orthogonal frame (u, w) with u × w = t
    const dot = hintU[0] * tx + hintU[1] * ty + hintU[2] * tz;
    let ux = hintU[0] - dot * tx, uy = hintU[1] - dot * ty, uz = hintU[2] - dot * tz;
    const ul = Math.hypot(ux, uy, uz) || 1;
    ux /= ul; uy /= ul; uz /= ul;
    const wx = ty * uz - tz * uy, wy = tz * ux - tx * uz, wz = tx * uy - ty * ux;
    const su = f.shiftU ?? 0, sw = f.shiftW ?? 0;

    for (let s = 0; s <= segs; s++) {
      const a = (s / segs) * Math.PI * 2;
      const ca = Math.cos(a), sa = Math.sin(a);
      const du = f.ru * ca + su, dw = f.rw * sa + sw;
      const x = f.p[0] + ux * du + wx * dw;
      const y = f.p[1] + uy * du + wy * dw;
      const z = f.p[2] + uz * du + wz * dw;
      pushSkinVert(b, x, y, z, ux * ca + wx * sa, uy * ca + wy * sa, uz * ca + wz * sa,
        f.bw, s / segs, f.v, mat, f.ao, partBit, f.finger ?? 0, f.aux ?? 0);
    }
  }
  for (let i = 0; i < n - 1; i++) {
    const r0 = vertStart + i * row, r1 = r0 + row;
    for (let s = 0; s < segs; s++) {
      const a = r0 + s, b0 = a + 1, c = r1 + s, d = c + 1;
      b.idx.push(a, b0, d, a, d, c);
    }
  }
  if (closeStart) {
    const f = frames[0]!;
    const center = pushSkinVert(b, f.p[0], f.p[1], f.p[2], 0, 1, 0, f.bw, 0.5, f.v, mat, f.ao * 0.9, partBit, f.finger ?? 0, f.aux ?? 0);
    for (let s = 0; s < segs; s++) b.idx.push(center, vertStart + s + 1, vertStart + s);
  }
  if (closeEnd) {
    const f = frames[n - 1]!;
    const endRow = vertStart + (n - 1) * row;
    const center = pushSkinVert(b, f.p[0], f.p[1], f.p[2], 0, -1, 0, f.bw, 0.5, f.v, mat, f.ao, partBit, f.finger ?? 0, f.aux ?? 0);
    for (let s = 0; s < segs; s++) b.idx.push(center, endRow + s, endRow + s + 1);
  }
  computeSmoothNormals(b, vertStart, idxStart, softCenter, softMix);
}

export interface RibbonPoint {
  p: Vec3;
  /** Outward ridge normal (points away from skull/body). */
  out: Vec3;
  /** Half-width across the ribbon and half-thickness along `out`. */
  halfW: number; thick: number;
  v: number; ao: number;
  bw: readonly BoneWeight[];
}

/**
 * Sculpted curved 3D ribbon with a crisp 4-sided diamond/crescent section (BotW layered hair locks & flowing scarf).
 * Catches specular highlights along its ridge and tapers cleanly to a sharp tip.
 */
export function addRibbon(
  b: SkinBuilder, pts: readonly RibbonPoint[], mat: number, partBit: number, capBase = true, capTip = true,
  softCenter?: Vec3, softMix = 0,
): void {
  const vertStart = b.v.length / VERT_FLOATS;
  const idxStart = b.idx.length;
  const n = pts.length;
  // Smooth 6-sided rounded crescent cross-section + repeated seam (7 verts/ring) for silky sculpted hair locks & scarf.
  const prof: readonly (readonly [number, number, number])[] = [
    [0, 1.0, 0.5], [0.58, 0.68, 0.78], [1.0, -0.08, 1.0],
    [0, -0.52, 0.5],
    [-1.0, -0.08, 0.0], [-0.58, 0.68, 0.22], [0, 1.0, 0.5],
  ];
  const row = prof.length;

  for (let i = 0; i < n; i++) {
    const pt = pts[i]!;
    const pPrev = pts[Math.max(0, i - 1)]!.p;
    const pNext = pts[Math.min(n - 1, i + 1)]!.p;
    let tx = pNext[0] - pPrev[0], ty = pNext[1] - pPrev[1], tz = pNext[2] - pPrev[2];
    const tl = Math.hypot(tx, ty, tz) || 1;
    tx /= tl; ty /= tl; tz /= tl;
    const dot = pt.out[0] * tx + pt.out[1] * ty + pt.out[2] * tz;
    let ox = pt.out[0] - dot * tx, oy = pt.out[1] - dot * ty, oz = pt.out[2] - dot * tz;
    const ol = Math.hypot(ox, oy, oz) || 1;
    ox /= ol; oy /= ol; oz /= ol;
    // side = t × out
    const sx = ty * oz - tz * oy, sy = tz * ox - tx * oz, sz = tx * oy - ty * ox;
    for (const [kSide, kOut, u] of prof) {
      const x = pt.p[0] + sx * (pt.halfW * kSide) + ox * (pt.thick * kOut);
      const y = pt.p[1] + sy * (pt.halfW * kSide) + oy * (pt.thick * kOut);
      const z = pt.p[2] + sz * (pt.halfW * kSide) + oz * (pt.thick * kOut);
      pushSkinVert(b, x, y, z, ox, oy, oz, pt.bw, u, pt.v, mat, pt.ao, partBit);
    }
  }
  for (let i = 0; i < n - 1; i++) {
    const r0 = vertStart + i * row, r1 = r0 + row;
    for (let s = 0; s < row - 1; s++) {
      const a = r0 + s, b0 = a + 1, c = r1 + s, d = c + 1;
      b.idx.push(a, b0, d, a, d, c);
    }
  }
  if (capBase) {
    const p0 = pts[0]!;
    const c = pushSkinVert(b, p0.p[0], p0.p[1], p0.p[2], 0, 1, 0, p0.bw, 0.5, p0.v, mat, p0.ao * 0.85, partBit);
    for (let s = 0; s < row - 1; s++) b.idx.push(c, vertStart + s + 1, vertStart + s);
  }
  if (capTip) {
    const pn = pts[n - 1]!;
    const endRow = vertStart + (n - 1) * row;
    const c = pushSkinVert(b, pn.p[0], pn.p[1], pn.p[2], 0, -1, 0, pn.bw, 0.5, pn.v, mat, pn.ao, partBit);
    for (let s = 0; s < row - 1; s++) b.idx.push(c, endRow + s, endRow + s + 1);
  }
  computeSmoothNormals(b, vertStart, idxStart, softCenter, softMix);
}
