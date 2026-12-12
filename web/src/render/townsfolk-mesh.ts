// The townsfolk figure (`townsfolk.ts`): one sculpted low-poly person facing +X, feet at y = 0, about 1.6 m tall, with
// every hair style, hat and prop in the same mesh. `townsfolk-shaders.ts` hides the parts a person doesn't have and
// bends arms and legs at the joints below. Built with `sculpt.ts`, whose vertex layout it uses.
//
// To add a part: a `PART` id, its shapes here, and when it shows (and how it moves) in the vertex shader.

import { addBox, addEllipsoid, addLathe, addLimb, makeBuilder } from './sculpt.ts';

/** Body parts (meta x). Left is -Z, right is +Z. */
export const PART = {
  torso: 0, head: 1, legL: 2, legR: 3, armL: 4, armR: 5, hair: 6, longHair: 7, bun: 8, beard: 9,
  straw: 10, cap: 11, apron: 12, skirt: 13, crate: 14, bowl: 15, bed: 16,
} as const;

/** Material zones (meta w), coloured by the fragment shader. */
export const ZONE = {
  skin: 0, coat: 1, legs: 2, shoe: 3, hair: 4, eye: 5, mouth: 6, straw: 7, cap: 8, leather: 9, wood: 10, clay: 11,
  blanket: 12, sheet: 13,
} as const;

/** Joints (metres) the shader bends the mesh at. */
export const JOINT = { hip: 0.66, knee: 0.36, shoulder: 1.13, shoulderZ: 0.2, elbow: 0.89, neck: 1.22 } as const;

export interface FolkMesh {
  verts: Float32Array;
  indices: Uint16Array;
}

/** The figure, or with `far` a coarser one without the small parts of the face, for people some way off. */
export function buildFolkMesh(far = false): FolkMesh {
  const b = makeBuilder(far ? 0.42 : 1);
  const { hip, knee, shoulder, shoulderZ, elbow, neck } = JOINT;

  // A belted coat, closed below and round the neck.
  addLathe(b, 0, 0, [
    [0.6, 0, 0], [0.6, 0.15, 0.195], [0.66, 0.148, 0.192], [0.8, 0.132, 0.172], [0.86, 0.13, 0.17], [0.97, 0.136, 0.182],
    [1.08, 0.134, 0.19], [1.15, 0.108, 0.168], [1.195, 0.068, 0.085], [1.21, 0, 0],
  ], PART.torso, 0, 0, ZONE.coat, 12);

  // Head: neck, skull, nose, ears, brows, eyes and a mouth that opens to speak.
  addLimb(b, 0, 1.17, 0, 0.056, 0.005, 1.28, 0, 0.054, PART.head, neck, 0, ZONE.skin, 6);
  addEllipsoid(b, 0.01, 1.4, 0, 0.148, 0.17, 0.143, PART.head, neck, 0, ZONE.skin, 11, 8);
  if (!far) addEllipsoid(b, 0.158, 1.382, 0, 0.028, 0.026, 0.024, PART.head, neck, 0, ZONE.skin, 7, 5);
  for (const side of [1, -1]) {
    if (!far) addEllipsoid(b, 0, 1.392, side * 0.145, 0.026, 0.04, 0.018, PART.head, neck, 0, ZONE.skin, 5, 4);
    addEllipsoid(b, 0.139, 1.418, side * 0.056, 0.014, 0.024, 0.017, PART.head, 1.418, 0.139, ZONE.eye, 6, 4);
    if (!far) addEllipsoid(b, 0.137, 1.462, side * 0.057, 0.012, 0.008, 0.03, PART.head, neck, 0, ZONE.hair, 5, 3);
  }
  if (!far) addEllipsoid(b, 0.142, 1.322, 0, 0.012, 0.009, 0.032, PART.head, 1.322, 0.142, ZONE.mouth, 7, 4);

  // Hair: a cap of it, and what hangs, sits or grows under it.
  addEllipsoid(b, -0.034, 1.437, 0, 0.142, 0.156, 0.157, PART.hair, neck, 0, ZONE.hair, 10, 7);
  addEllipsoid(b, -0.085, 1.3, 0, 0.088, 0.2, 0.14, PART.longHair, neck, 0, ZONE.hair, 8, 6);
  addEllipsoid(b, -0.12, 1.57, 0, 0.066, 0.062, 0.066, PART.bun, neck, 0, ZONE.hair, 8, 6);
  addEllipsoid(b, 0.076, 1.302, 0, 0.088, 0.078, 0.108, PART.beard, neck, 0, ZONE.hair, 9, 6);

  // Hats.
  addLathe(b, -0.015, 0, [
    [1.5, 0.1, 0.1], [1.488, 0.28, 0.28], [1.5, 0.288, 0.288], [1.525, 0.17, 0.17], [1.6, 0.155, 0.155],
    [1.645, 0.11, 0.11], [1.655, 0, 0],
  ], PART.straw, neck, 0, ZONE.straw, 12);
  addLathe(b, -0.018, 0, [
    [1.45, 0.16, 0.152], [1.46, 0.176, 0.17], [1.505, 0.176, 0.17], [1.515, 0.166, 0.16], [1.58, 0.135, 0.13],
    [1.63, 0.075, 0.072], [1.642, 0, 0],
  ], PART.cap, neck, 0, ZONE.cap, 12);

  for (const side of [1, -1]) {
    const leg = side > 0 ? PART.legR : PART.legL, arm = side > 0 ? PART.armR : PART.armL;
    const lz = side * 0.092, sz = side * shoulderZ;
    addLimb(b, 0, hip, lz, 0.078, 0, knee, lz, 0.058, leg, hip, 0, ZONE.legs, 6);
    addLimb(b, 0, knee, lz, 0.058, 0, 0.1, lz, 0.048, leg, hip, 0, ZONE.legs, 6);
    addEllipsoid(b, 0.034, 0.048, lz, 0.098, 0.048, 0.054, leg, hip, 0, ZONE.shoe, 9, 6);
    addLimb(b, 0, shoulder - 0.01, sz, 0.06, 0, elbow, sz + side * 0.022, 0.049, arm, shoulder, 0, ZONE.coat, 6);
    addLimb(b, 0, elbow, sz + side * 0.022, 0.049, 0, 0.69, sz + side * 0.022, 0.041, arm, shoulder, 0, ZONE.coat, 6);
    addEllipsoid(b, 0.006, 0.642, sz + side * 0.02, 0.036, 0.046, 0.028, arm, shoulder, 0, ZONE.skin, 7, 5);
  }

  // Work apron over the front, and a long skirt in place of the coat's hem.
  addEllipsoid(b, 0.098, 0.8, 0, 0.056, 0.27, 0.148, PART.apron, 0, 0, ZONE.leather, 8, 6);
  addLathe(b, 0, 0, [
    [0.3, 0, 0], [0.29, 0.2, 0.235], [0.32, 0.206, 0.24], [0.5, 0.178, 0.215], [0.68, 0.152, 0.192], [0.8, 0.12, 0.16], [0.82, 0, 0],
  ], PART.skirt, hip, 0, ZONE.coat, 12);

  // Props: a load from the depot, a bowl, and a bed on the floor (pallet, pillow, blanket) along the lying body.
  addBox(b, 0.33, 0.94, 0, 0.13, 0.1, 0.175, PART.crate, 0, 0, ZONE.wood);
  addLathe(b, 0.3, -0.06, [
    [0.88, 0, 0], [0.88, 0.036, 0.036], [0.905, 0.07, 0.07], [0.935, 0.08, 0.08], [0.93, 0.066, 0.066], [0.92, 0, 0],
  ], PART.bowl, 0, 0, ZONE.clay, 10);
  addBox(b, 0.08, 0.03, 0, 0.86, 0.03, 0.34, PART.bed, 0, 0, ZONE.sheet);
  addEllipsoid(b, -0.6, 0.08, 0, 0.13, 0.055, 0.23, PART.bed, 0, 0, ZONE.sheet, 9, 6);
  addEllipsoid(b, 0.33, 0.07, 0, 0.75, 0.3, 0.34, PART.bed, 0, 0, ZONE.blanket, 10, 6);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx) };
}
