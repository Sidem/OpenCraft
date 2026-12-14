// Heroic BotW-inspired head, expressive stylized anime face, and lush cohesive layered hair (`avatars.ts`).
// Nose bridge & tip are sculpted smoothly into the continuous head loft (no separate stuck-on nose piece),
// eyes sit cleanly under confident angled brows with natural upper-lid overlap, and every hair lock shares
// the head's soft normal field (`softMix = 0.65`) so bangs, side locks and back layers shade as one lush mane.

import {
  addLoft, addRibbon, addTube, BONE, computeSmoothNormals, MAT, PART_BIT, pushSkinVert, VERT_FLOATS,
  type LoftRing, type RibbonPoint, type SkinBuilder,
} from './avatar-geo.ts';

/** Builds neck, continuous sculpted head + integrated nose, ears, confident almond eyes, brows, and lush layered hair. */
export function buildAvatarHead(b: SkinBuilder): void {
  buildNeckAndHead(b);
  buildFaceFeatures(b);
  buildLushHair(b);
}

/**
 * Single continuous sculpted neck -> clean youthful anime jawline -> full cheeks -> integrated nose ridge ->
 * rounded cranium. Soft normal blending (`softMix = 0.52`) ensures flattering BotW wrap-around facial lighting.
 */
function buildNeckAndHead(b: SkinBuilder): void {
  // Sturdy athletic neck blending cleanly from trapezius up into jaw base.
  addLoft(b, [
    { cx: 0, cy: 1.428, cz: 0.006, rx: 0.068, rz: 0.066, v: 0.00, ao: 0.74, bw: [[BONE.chest, 0.55], [BONE.neck, 0.45]] },
    { cx: 0, cy: 1.478, cz: 0.006, rx: 0.056, rz: 0.057, v: 0.38, ao: 0.90, bw: [[BONE.neck, 0.85], [BONE.chest, 0.15]] },
    { cx: 0, cy: 1.524, cz: 0.008, rx: 0.054, rz: 0.056, v: 0.74, ao: 0.86, bw: [[BONE.neck, 0.45], [BONE.head, 0.55]] },
    { cx: 0, cy: 1.572, cz: 0.012, rx: 0.058, rz: 0.060, v: 1.00, ao: 0.74, bw: [[BONE.head, 1]] },
  ], 16, MAT.skin, PART_BIT.body, false, false);

  // Integrated sculpted face profile: clean tapered chin, soft youthful cheeks, and subtle integrated anime nose!
  const faceShape = (chinPinch: number, cheekFull: number, noseBump: number, backFull: number) =>
    (a: number): readonly [number, number, number] => {
      const sa = Math.sin(a); // +1 front (-Z), -1 back (+Z)
      const ca = Math.abs(Math.cos(a)); // 1 sides
      const front = Math.max(0, sa);
      const back = Math.max(0, -sa);
      // Crisp narrow nose ridge right at center front (a = PI/2 -> ca = 0, front = 1).
      const nose = noseBump * Math.exp(-Math.pow(ca / 0.14, 2)) * Math.pow(front, 6);
      const sx = 1 - chinPinch * Math.pow(front, 2.0) + cheekFull * Math.pow(ca * front, 1.4);
      const sz = 1 + chinPinch * 0.22 * Math.pow(front, 3) + nose + backFull * back;
      const dy = -chinPinch * 0.012 * Math.pow(front, 2.4);
      return [sx, sz, dy];
    };

  // Higher radial resolution (28 segs) so the integrated nose ridge, jawline and cheekbones are silky-smooth!
  const headRings: LoftRing[] = [
    { cx: 0, cy: 1.536, cz: -0.022, rx: 0.030, rz: 0.032, v: 0.00, ao: 0.80, bw: [[BONE.head, 1]], shape: faceShape(0.20, 0.00, 0.00, 0.00) },
    { cx: 0, cy: 1.554, cz: -0.014, rx: 0.064, rz: 0.072, v: 0.10, ao: 0.90, bw: [[BONE.head, 1]], shape: faceShape(0.16, 0.06, 0.00, 0.02) },
    { cx: 0, cy: 1.580, cz: -0.006, rx: 0.085, rz: 0.094, v: 0.22, ao: 0.97, bw: [[BONE.head, 1]], shape: faceShape(0.10, 0.09, 0.00, 0.04) },
    { cx: 0, cy: 1.608, cz: -0.002, rx: 0.097, rz: 0.102, v: 0.35, ao: 1.00, bw: [[BONE.head, 1]], shape: faceShape(0.05, 0.07, 0.04, 0.04) },
    // Delicate sculpted nose tip right at y = 1.622!
    { cx: 0, cy: 1.622, cz: -0.001, rx: 0.100, rz: 0.103, v: 0.43, ao: 1.00, bw: [[BONE.head, 1]], shape: faceShape(0.03, 0.05, 0.135, 0.04) },
    { cx: 0, cy: 1.640, cz:  0.001, rx: 0.102, rz: 0.104, v: 0.52, ao: 1.00, bw: [[BONE.head, 1]], shape: faceShape(0.01, 0.03, 0.080, 0.04) },
    { cx: 0, cy: 1.658, cz:  0.003, rx: 0.104, rz: 0.105, v: 0.61, ao: 1.00, bw: [[BONE.head, 1]], shape: faceShape(0.00, 0.01, 0.035, 0.05) },
    { cx: 0, cy: 1.686, cz:  0.006, rx: 0.105, rz: 0.108, v: 0.72, ao: 0.96, bw: [[BONE.head, 1]], shape: faceShape(0.00, 0.00, 0.00, 0.05) },
    { cx: 0, cy: 1.724, cz:  0.010, rx: 0.099, rz: 0.105, v: 0.84, ao: 0.90, bw: [[BONE.head, 1]] },
    { cx: 0, cy: 1.762, cz:  0.012, rx: 0.078, rz: 0.086, v: 0.94, ao: 0.88, bw: [[BONE.head, 1]] },
    { cx: 0, cy: 1.786, cz:  0.012, rx: 0.040, rz: 0.044, v: 1.00, ao: 0.88, bw: [[BONE.head, 1]] },
  ];
  addLoft(b, headRings, 28, MAT.face, PART_BIT.body, true, true, [0, 1.648, 0.006], 0.54);
}

/** Confident almond eyes, angled brows, clean sculpted ears; subtle anime mouth is painted cleanly on the face in GLSL. */
function buildFaceFeatures(b: SkinBuilder): void {
  for (const side of [-1, 1] as const) {
    // Clean sculpted slightly pointed adventurer ears peeking naturally between the side locks!
    addTube(b, [
      { p: [side * 0.096, 1.622, 0.006], ru: 0.010, rw: 0.016, v: 0.0, ao: 0.86, bw: [[BONE.head, 1]] },
      { p: [side * 0.114, 1.644, 0.014], ru: 0.011, rw: 0.020, v: 0.45, ao: 0.98, bw: [[BONE.head, 1]] },
      { p: [side * 0.125, 1.662, 0.026], ru: 0.008, rw: 0.014, v: 0.82, ao: 1.00, bw: [[BONE.head, 1]] },
      { p: [side * 0.130, 1.671, 0.034], ru: 0.003, rw: 0.005, v: 1.0, ao: 0.96, bw: [[BONE.head, 1]] },
    ], 8, [side, 0.2, 0], MAT.face, PART_BIT.body, true, true);

    buildConfidentEye(b, side);

    // Expressive confident angled eyebrow sitting close above the upper lash line (BotW hero focus!).
    addTube(b, [
      { p: [side * 0.018, 1.671, -0.103], ru: 0.0032, rw: 0.0032, v: 0.0, ao: 0.94, bw: [[BONE.head, 1]] },
      { p: [side * 0.040, 1.675, -0.100], ru: 0.0042, rw: 0.0040, v: 0.45, ao: 1.00, bw: [[BONE.head, 1]] },
      { p: [side * 0.062, 1.673, -0.091], ru: 0.0030, rw: 0.0030, v: 0.82, ao: 0.96, bw: [[BONE.head, 1]] },
      { p: [side * 0.072, 1.668, -0.083], ru: 0.0018, rw: 0.0018, v: 1.0, ao: 0.90, bw: [[BONE.head, 1]] },
    ], 6, [0, 1, 0], MAT.brow, PART_BIT.body, true, true);
  }
}

/**
 * Confident, slightly narrowed BotW-style almond eye conforming smoothly around the cheekbone: upper lash sits low
 * enough to cover the top edge of the iris so the expression reads calm, focused and heroic instead of startled.
 */
function buildConfidentEye(b: SkinBuilder, side: -1 | 1): void {
  const vertStart = b.v.length / VERT_FLOATS;
  const idxStart = b.idx.length;
  const cols = 10, rows = 6;
  const cx = side * 0.042, cy = 1.648;
  const hw = 0.0245, hh = 0.0138;

  for (let r = 0; r <= rows; r++) {
    const v = r / rows; // 0 bottom lid .. 1 top lid
    for (let c = 0; c <= cols; c++) {
      const u = c / cols; // 0 inner corner .. 1 outer corner
      const su = u * 2 - 1;
      // Sleek heroic almond envelope: slightly flatter lower lid, crisp arched upper lid tapering at corners!
      const env = Math.pow(Math.max(0.02, 1 - su * su), 0.56);
      const lift = 0.0022 * (u - 0.35);
      const lx = cx + side * su * hw;
      const ly = cy + (v * 2 - 1) * hh * env + lift;
      const zFace = -Math.sqrt(Math.max(0.002, 0.107 * 0.107 - lx * lx * 0.80)) - 0.0022;
      pushSkinVert(
        b, lx, ly, zFace, side * 0.25 * u, (v - 0.5) * 0.15, -0.96,
        [[BONE.head, 1]], u, v, MAT.eyeIris, 1.0, PART_BIT.body, 0, v,
      );
    }
  }
  const stride = cols + 1;
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const a = vertStart + r * stride + c, b0 = a + 1, d = a + stride, e = d + 1;
      if (side > 0) b.idx.push(a, e, b0, a, d, e);
      else b.idx.push(a, b0, e, a, e, d);
    }
  }
  // Crisp dark upper lash line arching neatly over the eye.
  addTube(b, [
    { p: [cx - side * hw * 0.94, cy - 0.001, -0.105], ru: 0.0022, rw: 0.0022, v: 0, ao: 0.92, bw: [[BONE.head, 1]], aux: 0.3 },
    { p: [cx - side * hw * 0.20, cy + hh * 0.96, -0.104], ru: 0.0036, rw: 0.0030, v: 0.38, ao: 0.98, bw: [[BONE.head, 1]], aux: 0.95 },
    { p: [cx + side * hw * 0.45, cy + hh * 0.92, -0.097], ru: 0.0038, rw: 0.0030, v: 0.72, ao: 0.98, bw: [[BONE.head, 1]], aux: 0.95 },
    { p: [cx + side * hw * 1.06, cy + 0.003, -0.085], ru: 0.0024, rw: 0.0022, v: 1.0, ao: 0.92, bw: [[BONE.head, 1]], aux: 0.4 },
  ], 6, [0, 1, 0], MAT.eyelid, PART_BIT.body, true, true);
  computeSmoothNormals(b, vertStart, idxStart, [0, 1.648, -0.01], 0.7);
}

/**
 * Lush, cohesive Breath-of-the-Wild style layered adventurer hair:
 * 1. Voluminous sculpted outer hair crown (flared softly around temples & back, NOT a tight swim-cap!).
 * 2. Wide, softly overlapping swept bangs & iconic ear-framing side locks.
 * 3. Layered back hair flow & dynamic explorer tail on `BONE.hairTail`.
 * Every hair volume & lock blends its normals 65% toward `(0, 1.68, 0.01)` so the entire hairstyle shades as one
 * silky, cohesive hand-painted mass with a continuous BotW specular halo!
 */
function buildLushHair(b: SkinBuilder): void {
  const hairCenter = [0, 1.685, 0.012] as const;

  // 1. Voluminous sculpted base hair mass (lush fullness over crown, temples and back of head).
  const domeShape = (a: number): readonly [number, number, number] => {
    const front = Math.max(0, Math.sin(a));
    const side = Math.abs(Math.cos(a));
    // Softly lift hairline over the forehead (`front`) while giving breezy layered volume at sides & back!
    return [1.0 + 0.08 * side, 1.04 + 0.06 * Math.max(0, -Math.sin(a)), 0.044 * Math.pow(front, 1.35)];
  };
  addLoft(b, [
    { cx: 0, cy: 1.560, cz: 0.032, rx: 0.088, rz: 0.098, v: 0.00, ao: 0.76, bw: [[BONE.head, 0.65], [BONE.hairTail, 0.35]], shape: domeShape },
    { cx: 0, cy: 1.628, cz: 0.022, rx: 0.114, rz: 0.118, v: 0.26, ao: 0.88, bw: [[BONE.head, 0.85], [BONE.hairTail, 0.15]], shape: domeShape },
    { cx: 0, cy: 1.696, cz: 0.016, rx: 0.123, rz: 0.126, v: 0.54, ao: 0.97, bw: [[BONE.head, 1]], shape: domeShape },
    { cx: 0, cy: 1.758, cz: 0.014, rx: 0.114, rz: 0.118, v: 0.78, ao: 1.00, bw: [[BONE.head, 1]] },
    { cx: 0, cy: 1.804, cz: 0.012, rx: 0.082, rz: 0.086, v: 0.93, ao: 1.00, bw: [[BONE.head, 1]] },
    { cx: 0, cy: 1.824, cz: 0.012, rx: 0.036, rz: 0.038, v: 1.00, ao: 1.00, bw: [[BONE.head, 1]] },
  ], 22, MAT.hair, PART_BIT.body, false, true, hairCenter, 0.68);

  // Helper for wide, cohesive, softly shaded BotW hair sheets (`softMix = 0.68` eliminates spiky shading seams!).
  const sheet = (pts: readonly [number, number, number, number, number, number][], tailW = 0) => {
    const rp: RibbonPoint[] = pts.map(([x, y, z, hw, th, t]) => {
      const len = Math.hypot(x, y - 1.68, z - 0.01) || 1;
      const wTail = tailW * Math.pow(t, 1.3);
      return {
        p: [x, y, z],
        out: [x / len, (y - 1.68) / len, (z - 0.01) / len],
        halfW: hw, thick: th, v: t, ao: 0.84 + 0.16 * (1 - t * 0.25),
        bw: wTail > 0.01 ? [[BONE.head, 1 - wTail], [BONE.hairTail, wTail]] : [[BONE.head, 1]],
      };
    });
    addRibbon(b, rp, MAT.hair, PART_BIT.body, true, true, hairCenter, 0.68);
  };

  // 2. Wide, graceful off-center swept bangs (parted on left, sweeping smoothly across forehead & right temple like Link!).
  // Main right-sweeping hero fringe
  sheet([
    [-0.038, 1.816, -0.025, 0.058, 0.024, 0.00],
    [ 0.010, 1.786, -0.106, 0.062, 0.024, 0.34],
    [ 0.056, 1.732, -0.118, 0.048, 0.019, 0.70],
    [ 0.092, 1.676, -0.098, 0.014, 0.008, 1.00],
  ]);
  // Soft center wispy accent lock peeking lightly toward the brow bridge
  sheet([
    [-0.032, 1.812, -0.030, 0.040, 0.020, 0.00],
    [-0.016, 1.766, -0.114, 0.036, 0.019, 0.42],
    [ 0.004, 1.716, -0.121, 0.024, 0.014, 0.76],
    [ 0.018, 1.684, -0.114, 0.007, 0.005, 1.00],
  ]);
  // Left-sweeping temple fringe framing the left brow cleanly
  sheet([
    [-0.042, 1.814, -0.020, 0.054, 0.023, 0.00],
    [-0.076, 1.772, -0.092, 0.054, 0.022, 0.38],
    [-0.102, 1.716, -0.096, 0.040, 0.017, 0.72],
    [-0.112, 1.662, -0.074, 0.012, 0.007, 1.00],
  ]);
  // Outer right temple sweep blending into the side-lock
  sheet([
    [ 0.022, 1.806, -0.012, 0.050, 0.022, 0.00],
    [ 0.080, 1.764, -0.078, 0.048, 0.020, 0.40],
    [ 0.110, 1.706, -0.080, 0.036, 0.016, 0.74],
    [ 0.116, 1.652, -0.058, 0.011, 0.007, 1.00],
  ]);

  // 3. Iconic BotW cheek-framing side locks (sweeping gently forward past the ears along the jawline!).
  for (const s of [-1, 1] as const) {
    sheet([
      [s * 0.082, 1.768, -0.014, 0.036, 0.019, 0.00],
      [s * 0.114, 1.700, -0.032, 0.034, 0.017, 0.36],
      [s * 0.112, 1.622, -0.038, 0.026, 0.014, 0.72],
      [s * 0.092, 1.556, -0.032, 0.009, 0.006, 1.00],
    ], 0.25);
    // Soft full layer draping behind the ear
    sheet([
      [s * 0.088, 1.758, 0.032, 0.046, 0.020, 0.00],
      [s * 0.120, 1.686, 0.058, 0.046, 0.019, 0.40],
      [s * 0.112, 1.608, 0.068, 0.034, 0.015, 0.75],
      [s * 0.088, 1.545, 0.068, 0.011, 0.006, 1.00],
    ], 0.50);
  }

  // 4. Layered back explorer hair mane + short dynamic ponytail/nape locks animated by `BONE.hairTail`!
  for (const [ox, lenY, outZ, hw] of [
    [ 0.000, 1.480, 0.144, 0.056],
    [-0.056, 1.510, 0.130, 0.048],
    [ 0.056, 1.510, 0.130, 0.048],
    [-0.092, 1.540, 0.104, 0.040],
    [ 0.092, 1.540, 0.104, 0.040],
  ] as const) {
    sheet([
      [ox * 0.62, 1.770, 0.060, hw, 0.022, 0.00],
      [ox * 0.88, 1.678, 0.124, hw * 1.06, 0.022, 0.36],
      [ox * 1.00, (1.678 + lenY) * 0.5, outZ, hw * 0.82, 0.017, 0.72],
      [ox * 1.04, lenY, outZ + 0.012, 0.012, 0.007, 1.00],
    ], 0.85);
  }
}
