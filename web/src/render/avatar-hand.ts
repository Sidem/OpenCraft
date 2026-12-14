// True anatomical sculpted hands (`avatars.ts`): shared by both the 3rd-person character and 1st-person POV arms!
// Built as a continuous sculpted metacarpal palm (arched back, cupped palm, fingerless adventurer leather glove, fleshy
// thumb thenar mound) flowing seamlessly into 5 continuous tapered sculpted digits (thumb + 4 fingers) whose vertices
// carry `(fingerId, fingerT)` so `avatar-shaders.ts` curls every phalanx naturally around real knuckle/PIP/DIP joints.

import {
  addLoft, addTube, BIND, BONE, MAT, PART_BIT,
  type LoftRing, type SkinBuilder, type TubeFrame,
} from './avatar-geo.ts';

/**
 * Hand-local coordinate conventions in bind pose (origin at `BIND[handL/R]`):
 * - `-Y` points down along the fingers (wrist at `y = 0`, knuckle ridge at `y = -0.082`, fingertips to `y = -0.174`).
 * - `+X * side` points out from the dorsal back of the hand; `-X * side` faces the palm inward.
 * - `-Z` is the thumb / radial edge; `+Z` is the pinky / ulnar edge.
 */
export function buildAvatarHands(b: SkinBuilder): void {
  for (const side of [-1, 1] as const) {
    buildOneHand(b, side);
  }
}

function buildOneHand(b: SkinBuilder, side: -1 | 1): void {
  const ha = side < 0 ? BONE.handL : BONE.handR;
  const fa = side < 0 ? BONE.forearmL : BONE.forearmR;
  const partBit = side < 0 ? PART_BIT.armL : PART_BIT.armR;
  const [wx, wy, wz] = BIND[ha]!;

  // Anatomical flattened metacarpal palm cross-section: gently arched dorsal back (+X*side), recessed palm (-X*side),
  // fuller fleshy thenar pad toward the thumb (-Z).
  const palmShape = (arch: number, thenar: number) => (a: number): readonly [number, number, number] => {
    const ca = Math.cos(a) * side; // +1 dorsal back, -1 palm face
    const sa = Math.sin(a); // +1 thumb edge (-Z), -1 pinky edge (+Z)
    const sx = ca > 0 ? 1 + arch * ca : 1 - 0.14 * Math.abs(ca) + thenar * Math.max(0, sa);
    // Subtle natural knuckle arch curve along Y across the palm width (middle finger root slightly lower than pinky).
    const dy = -0.004 * (1 - sa * sa) + 0.005 * Math.max(0, -sa);
    return [sx, 1, dy];
  };

  // Continuous sculpted fingerless leather glove palm from wrist (`y = 0`) to knuckle ridge (`y = -0.084`).
  const palmRings: LoftRing[] = [
    { cx: wx, cy: wy - 0.084, cz: wz - 0.001, rx: 0.0155, rz: 0.043, v: 1.00, ao: 0.80, bw: [[ha, 1]], shape: palmShape(0.18, 0.05) },
    { cx: wx, cy: wy - 0.068, cz: wz - 0.002, rx: 0.0175, rz: 0.044, v: 0.80, ao: 0.96, bw: [[ha, 1]], shape: palmShape(0.20, 0.12) },
    { cx: wx, cy: wy - 0.044, cz: wz - 0.003, rx: 0.0195, rz: 0.042, v: 0.52, ao: 1.00, bw: [[ha, 1]], shape: palmShape(0.18, 0.28) },
    { cx: wx, cy: wy - 0.020, cz: wz - 0.002, rx: 0.0225, rz: 0.037, v: 0.24, ao: 0.96, bw: [[ha, 0.92], [fa, 0.08]], shape: palmShape(0.14, 0.24) },
    { cx: wx, cy: wy + 0.004, cz: wz, rx: 0.0265, rz: 0.034, v: 0.00, ao: 0.88, bw: [[ha, 0.72], [fa, 0.28]] },
  ];
  addLoft(b, palmRings, 16, MAT.glove, partBit, true, false);

  // Subtle sculpted knuckle-guard leather ridge across the dorsal knuckles (sleek fitted glove detail).
  addTube(b, [
    { p: [wx + side * 0.014, wy - 0.075, wz - 0.038], ru: 0.005, rw: 0.007, v: 0.0, ao: 0.92, bw: [[ha, 1]] },
    { p: [wx + side * 0.018, wy - 0.077, wz - 0.014], ru: 0.006, rw: 0.008, v: 0.35, ao: 1.00, bw: [[ha, 1]] },
    { p: [wx + side * 0.018, wy - 0.076, wz + 0.012], ru: 0.006, rw: 0.008, v: 0.68, ao: 1.00, bw: [[ha, 1]] },
    { p: [wx + side * 0.013, wy - 0.072, wz + 0.036], ru: 0.005, rw: 0.007, v: 1.0, ao: 0.92, bw: [[ha, 1]] },
  ], 8, [side, 0, 0], MAT.leatherDark, partBit, true, true);

  // 4 continuous tapered anatomical fingers (index=2, middle=3, ring=4, pinky=5) rooted seamlessly into the palm!
  // Each finger tapers smoothly across proximal -> middle -> distal phalanges with subtle knuckle fullness.
  const fingers: readonly (readonly [number, number, number, number, number, number])[] = [
    // [fingerId, zOff, yRoot, length, baseRadX, baseRadZ]
    [2, -0.032, -0.077, 0.082, 0.0098, 0.0102], // index
    [3, -0.010, -0.081, 0.091, 0.0102, 0.0106], // middle
    [4,  0.012, -0.079, 0.084, 0.0096, 0.0100], // ring
    [5,  0.032, -0.073, 0.068, 0.0084, 0.0088], // pinky
  ];

  for (const [id, zOff, yRoot, len, rx0, rz0] of fingers) {
    const fCode = side * id;
    const frames: TubeFrame[] = [
      // Slight overlap inside palm + smooth proximal -> PIP -> middle -> DIP -> rounded fingertip
      { p: [wx + side * 0.001, wy + yRoot + 0.006, wz + zOff], ru: rx0 * 1.08, rw: rz0 * 1.08, v: 0.00, ao: 0.74, bw: [[ha, 1]], finger: fCode, aux: 0.00 },
      { p: [wx + side * 0.001, wy + yRoot - len * 0.14, wz + zOff], ru: rx0 * 0.98, rw: rz0 * 1.00, v: 0.16, ao: 0.92, bw: [[ha, 1]], finger: fCode, aux: 0.16 },
      { p: [wx, wy + yRoot - len * 0.36, wz + zOff], ru: rx0 * 0.92, rw: rz0 * 0.94, v: 0.38, ao: 0.98, bw: [[ha, 1]], finger: fCode, aux: 0.38 },
      { p: [wx - side * 0.001, wy + yRoot - len * 0.56, wz + zOff], ru: rx0 * 0.87, rw: rz0 * 0.88, v: 0.58, ao: 1.00, bw: [[ha, 1]], finger: fCode, aux: 0.58 },
      { p: [wx - side * 0.002, wy + yRoot - len * 0.78, wz + zOff], ru: rx0 * 0.78, rw: rz0 * 0.80, v: 0.80, ao: 1.00, bw: [[ha, 1]], finger: fCode, aux: 0.80 },
      { p: [wx - side * 0.003, wy + yRoot - len * 0.94, wz + zOff], ru: rx0 * 0.64, rw: rz0 * 0.68, v: 0.95, ao: 0.98, bw: [[ha, 1]], finger: fCode, aux: 0.95 },
      { p: [wx - side * 0.003, wy + yRoot - len * 1.00, wz + zOff], ru: rx0 * 0.36, rw: rz0 * 0.40, v: 1.00, ao: 0.95, bw: [[ha, 1]], finger: fCode, aux: 1.00 },
    ];
    addTube(b, frames, 10, [side, 0, 0], MAT.skin, partBit, false, true);
  }

  // Continuous sculpted opposable thumb (`fingerId = 1`) emerging smoothly from the fleshy thenar mound!
  const tCode = side * 1;
  const thumbFrames: TubeFrame[] = [
    { p: [wx - side * 0.006, wy - 0.026, wz - 0.030], ru: 0.0155, rw: 0.0165, v: 0.00, ao: 0.78, bw: [[ha, 1]], finger: tCode, aux: 0.00 },
    { p: [wx - side * 0.012, wy - 0.044, wz - 0.046], ru: 0.0132, rw: 0.0142, v: 0.25, ao: 0.92, bw: [[ha, 1]], finger: tCode, aux: 0.25 },
    { p: [wx - side * 0.015, wy - 0.064, wz - 0.056], ru: 0.0114, rw: 0.0122, v: 0.54, ao: 0.98, bw: [[ha, 1]], finger: tCode, aux: 0.54 },
    { p: [wx - side * 0.016, wy - 0.084, wz - 0.062], ru: 0.0102, rw: 0.0108, v: 0.80, ao: 1.00, bw: [[ha, 1]], finger: tCode, aux: 0.80 },
    { p: [wx - side * 0.016, wy - 0.098, wz - 0.064], ru: 0.0080, rw: 0.0088, v: 0.95, ao: 0.98, bw: [[ha, 1]], finger: tCode, aux: 0.95 },
    { p: [wx - side * 0.016, wy - 0.103, wz - 0.064], ru: 0.0046, rw: 0.0052, v: 1.00, ao: 0.95, bw: [[ha, 1]], finger: tCode, aux: 1.00 },
  ];
  addTube(b, thumbFrames, 10, [side, 0, 0], MAT.skin, partBit, true, true);
}
