// Fits each species' lying and grazing poses to its sculpted mesh (`animal-meshes.ts`) so both touch the ground:
// how far the body sinks to lie on its belly, and how far the neck stretches for the muzzle to reach the grass at
// the species' grazing pitch. `headStretch` is the same head motion as `grazeHead` in `animal-shaders.ts`: change
// both together. To tune a species, change its `GRAZE_PITCH`; the stretch follows.

import type { SpeciesMesh } from './animal-meshes';

/** Fitted pose numbers a species' draw call passes to the shader. */
export interface Poses {
  /** Metres the body sinks when lying down (lowest torso point to the ground). */
  restDrop: number;
  /** `u_graze`: neck direction (radians from +X), stretch (m), pitch (radians), length of neck root that stays. */
  graze: [number, number, number, number];
}

/** Radians the neck and head tip down when grazing: Cattle, Sheep, Pig, Chicken. */
const GRAZE_PITCH = [-1.2, -1.1, -0.75, -1.25];
/** Metres along the neck from the pivot over which the stretch fades in (the neck root stays in the body). */
const NECK_ROOT = 0.15;
/** Metres the muzzle stops above the ground, and the body sinks below its lowest point. */
const MUZZLE_CLEAR = 0.03;
const BELLY_SINK = 0.02;
const MAX_STRETCH = 0.6;

/** `rel` (from the head pivot) stretched along unit `dir` by `stretch` past the neck root, then turned by `pitch`. */
export function headStretch(
  relX: number, relY: number, dirX: number, dirY: number, stretch: number, root: number, pitch: number,
): [number, number] {
  const along = relX * dirX + relY * dirY;
  const t = Math.min(Math.max(along / root, 0), 1);
  const s = stretch * t * t * (3 - 2 * t);
  const x = relX + dirX * s, y = relY + dirY * s;
  const c = Math.cos(pitch), n = Math.sin(pitch);
  return [x * c - y * n, x * n + y * c];
}

export function fitPoses(m: SpeciesMesh, species: number): Poses {
  const [px, py] = m.headPivot;
  let bellyY = Infinity, far = 0, dirX = 1, dirY = 0;
  const head: [number, number][] = [];
  for (let i = 0; i < m.verts.length; i += 10) {
    const x = m.verts[i]!, y = m.verts[i + 1]!, part = m.verts[i + 6]!;
    if (part === 0) bellyY = Math.min(bellyY, y);
    if (part !== 1) continue;
    head.push([x - px, y - py]);
    const d = Math.hypot(x - px, y - py);
    if (d > far) [far, dirX, dirY] = [d, (x - px) / d, (y - py) / d];
  }
  const pitch = GRAZE_PITCH[species] ?? -1;
  const lowest = (stretch: number): number =>
    Math.min(...head.map(([x, y]) => py + headStretch(x, y, dirX, dirY, stretch, NECK_ROOT, pitch)[1]));
  let lo = 0, hi = MAX_STRETCH;
  if (lowest(0) <= MUZZLE_CLEAR) hi = 0;
  for (let i = 0; i < 24 && hi > 0; i++) {
    const mid = (lo + hi) / 2;
    if (lowest(mid) > MUZZLE_CLEAR) lo = mid; else hi = mid;
  }
  return { restDrop: bellyY - BELLY_SINK, graze: [Math.atan2(dirY, dirX), hi, pitch, NECK_ROOT] };
}
