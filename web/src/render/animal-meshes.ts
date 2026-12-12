// Procedural non-voxel smooth low-poly organic meshes for FARM-STOCK livestock (`D-052`):
// Cattle (0), Sheep (1), Pig (2), and Chicken (3).
// Every body part is sculpted from smooth lofted ellipsoids, capped tapered tubes, and curved horns with
// continuous smooth vertex normals — explicitly avoiding a blocky voxel/Minecraft look. Legs (`addLeg`) have two
// segments that bend at `KNEE_FRAC` of the hip height and grow out of a shoulder or thigh muscle sunk into the barrel,
// so no seam shows while they swing. The barrel's extent is mirrored in the engine's `SpeciesSpec::body_*` collision
// capsule: change both together.
//
// Vertex layout (10 floats/vert):
//   pos (3): local metres, feet at y = 0, animal facing +X (matching engine yaw = 0 -> +X)
//   norm (3): smooth unit surface normal
//   meta (4): (partId, pivotY, pivotX, matZone)
//     partId: 0 torso, 1 neck/head/muzzle, 2 FL leg, 3 FR leg, 4 BL leg, 5 BR leg, 6 tail, 7 horn/comb, 8 L ear, 9 R ear
//     matZone: 0 coat/wool, 1 muzzle/skin/udder, 2 hoof/tuft, 3 horn/beak/comb, 4 belly/accent, 5 eye (its
//       pivot is the eye's centre, which the shader closes it toward)

export interface SpeciesMesh {
  verts: Float32Array;
  indices: Uint16Array;
  headPivot: [number, number];
}

type Tuple3 = [number, number, number];

/** Material zone of an eye: dark, and closed by the shader when resting or blinking. */
const EYE = 5;
type Zones = [number, number];

interface Builder {
  v: number[];
  idx: number[];
}

function makeBuilder(): Builder {
  return { v: [], idx: [] };
}

function pushVert(
  b: Builder, x: number, y: number, z: number,
  nx: number, ny: number, nz: number,
  partId: number, pivY: number, pivX: number, zone: number,
): number {
  const len = Math.hypot(nx, ny, nz) || 1;
  const id = b.v.length / 10;
  b.v.push(x, y, z, nx / len, ny / len, nz / len, partId, pivY, pivX, zone);
  return id;
}

/** Smooth sculpted ellipsoid with optional slight bottom flattening and yaw/pitch tilt. */
function addEllipsoid(
  b: Builder, cx: number, cy: number, cz: number,
  rx: number, ry: number, rz: number,
  partId: number, pivY: number, pivX: number, zone: number,
  segs = 10, rings = 7, pitch = 0, roll = 0,
): void {
  const cp = Math.cos(pitch), sp = Math.sin(pitch);
  const cr = Math.cos(roll), sr = Math.sin(roll);
  const base = b.v.length / 10;
  for (let r = 0; r <= rings; r++) {
    const phi = (r / rings) * Math.PI;
    const sinP = Math.sin(phi), cosP = Math.cos(phi);
    for (let s = 0; s <= segs; s++) {
      const th = (s / segs) * Math.PI * 2;
      const cosT = Math.cos(th), sinT = Math.sin(th);
      const lx = rx * sinP * cosT;
      const ly = ry * cosP;
      const lz = rz * sinP * sinT;
      // Rotate local offset by pitch (XY) then roll (YZ)
      const px = lx * cp - ly * sp;
      const py0 = lx * sp + ly * cp;
      const py = py0 * cr - lz * sr;
      const pz = py0 * sr + lz * cr;
      // Exact ellipsoid surface normal
      const lnx = (sinP * cosT) / Math.max(rx, 0.01);
      const lny = cosP / Math.max(ry, 0.01);
      const lnz = (sinP * sinT) / Math.max(rz, 0.01);
      const pnx = lnx * cp - lny * sp;
      const pny0 = lnx * sp + lny * cp;
      const pny = pny0 * cr - lnz * sr;
      const pnz = pny0 * sr + lnz * cr;
      pushVert(b, cx + px, cy + py, cz + pz, pnx, pny, pnz, partId, pivY, pivX, zone);
    }
  }
  const stride = segs + 1;
  for (let r = 0; r < rings; r++) {
    for (let s = 0; s < segs; s++) {
      const a = base + r * stride + s;
      const c = a + stride;
      b.idx.push(a, a + 1, c, a + 1, c + 1, c);
    }
  }
}

/**
 * Smooth tapered organic tube lofted between (x0,y0,z0) and (x1,y1,z1), closed by rounded hemispherical end caps
 * (an open end showed as a hole where a leg met the body).
 */
function addLimb(
  b: Builder,
  x0: number, y0: number, z0: number, r0: number,
  x1: number, y1: number, z1: number, r1: number,
  partId: number, pivY: number, pivX: number, zone: number,
  segs = 8,
): void {
  const dx = x1 - x0, dy = y1 - y0, dz = z1 - z0;
  const len = Math.hypot(dx, dy, dz) || 1;
  const tx = dx / len, ty = dy / len, tz = dz / len;
  // Orthogonal frame (u, w)
  let ux = Math.abs(ty) < 0.9 ? 0 : 1, uy = Math.abs(ty) < 0.9 ? 1 : 0, uz = 0;
  const dot = ux * tx + uy * ty + uz * tz;
  ux -= dot * tx; uy -= dot * ty; uz -= dot * tz;
  const ul = Math.hypot(ux, uy, uz) || 1;
  ux /= ul; uy /= ul; uz /= ul;
  const wx = ty * uz - tz * uy, wy = tz * ux - tx * uz, wz = tx * uy - ty * ux;

  // Profile rings from the start cap's pole to the end cap's pole: [distance along the axis, radius, normal's axial
  // and radial parts].
  const caps = 3, rings = 4;
  const profile: [number, number, number, number][] = [];
  for (let i = caps; i >= 1; i--) {
    const phi = (i / caps) * Math.PI * 0.5;
    profile.push([-r0 * Math.sin(phi), r0 * Math.cos(phi), -Math.sin(phi), Math.cos(phi)]);
  }
  for (let i = 0; i <= rings; i++) {
    const t = i / rings;
    profile.push([len * t, r0 + (r1 - r0) * t, 0, 1]);
  }
  for (let i = 1; i <= caps; i++) {
    const phi = (i / caps) * Math.PI * 0.5;
    profile.push([len + r1 * Math.sin(phi), r1 * Math.cos(phi), Math.sin(phi), Math.cos(phi)]);
  }

  const base = b.v.length / 10;
  for (const [along, rad, nAx, nRad] of profile) {
    const cx = x0 + tx * along, cy = y0 + ty * along, cz = z0 + tz * along;
    for (let s = 0; s <= segs; s++) {
      const a = (s / segs) * Math.PI * 2;
      const ca = Math.cos(a), sa = Math.sin(a);
      const rx = ux * ca + wx * sa;
      const ry = uy * ca + wy * sa;
      const rz = uz * ca + wz * sa;
      pushVert(
        b, cx + rx * rad, cy + ry * rad, cz + rz * rad,
        rx * nRad + tx * nAx, ry * nRad + ty * nAx, rz * nRad + tz * nAx,
        partId, pivY, pivX, zone,
      );
    }
  }
  const stride = segs + 1;
  for (let i = 0; i < profile.length - 1; i++) {
    for (let s = 0; s < segs; s++) {
      const a = base + i * stride + s;
      const c = a + stride;
      b.idx.push(a, a + 1, c, a + 1, c + 1, c);
    }
  }
}

/** Legs bend at this share of their hip (pivot) height; `animals.ts` bends the lower leg about the same point. */
export const KNEE_FRAC = 0.47;

/** One leg: its x/z under the body, hip (pivot) and foot heights, and radii at the hip, knee and foot. */
interface Leg {
  x: number; z: number; hip: number; foot: number;
  rHip: number; rKnee: number; rFoot: number;
  /** Shoulder or thigh muscle sunk into the barrel so the leg grows out of the body: centre y and radii. */
  muscle: [number, number, number, number];
  /** Hoof or foot: radii, and the colour zones of the upper and lower leg. */
  hoof: Tuple3;
  zones: Zones;
}

/** A two-segment leg (thigh/forearm, then cannon/shank) with its muscle and hoof, all one part pivoting at the hip. */
function addLeg(b: Builder, leg: Leg, pid: number): void {
  const { x, z, hip, foot } = leg;
  const knee = hip * KNEE_FRAC;
  const [my, mrx, mry, mrz] = leg.muscle;
  addEllipsoid(b, x, my, z, mrx, mry, mrz, pid, hip, x, leg.zones[0], 9, 6);
  addLimb(b, x, hip, z, leg.rHip, x, knee, z, leg.rKnee, pid, hip, x, leg.zones[0], 9);
  addLimb(b, x, knee, z, leg.rKnee, x, foot, z, leg.rFoot, pid, hip, x, leg.zones[1], 8);
  const [hx, hy, hz] = leg.hoof;
  addEllipsoid(b, x + hx * 0.15, hy, z, hx, hy, hz, pid, hip, x, 2, 7, 4);
}

/** Four legs mirrored across the body: front at `fx`, hind at `hx`, `w` out from the middle. */
function addFourLegs(
  b: Builder, fx: number, hx: number, w: number, front: Omit<Leg, 'x' | 'z'>, hind: Omit<Leg, 'x' | 'z'>,
): void {
  addLeg(b, { ...front, x: fx, z: w }, 2);
  addLeg(b, { ...front, x: fx, z: -w }, 3);
  addLeg(b, { ...hind, x: hx, z: w }, 4);
  addLeg(b, { ...hind, x: hx, z: -w }, 5);
}

/** Smooth curved horn sculpted along a 4-point quadratic sweep (scaled by diploid HORN_CREST allele in shader!). */
function addCurvedHorn(
  b: Builder,
  bx: number, by: number, bz: number, side: number,
  lenOut: number, lenUp: number, lenFwd: number, rBase: number,
  pivY: number, pivX: number,
): void {
  const segs = 6, steps = 5;
  const base = b.v.length / 10;
  for (let i = 0; i <= steps; i++) {
    const t = i / steps;
    const rad = Math.max(0.008, rBase * (1 - t * 0.85));
    const px = bx + lenFwd * t * t;
    const py = by + lenUp * (t * 0.45 + 0.55 * t * t);
    const pz = bz + side * lenOut * Math.sin(t * Math.PI * 0.68);
    // Tangent approximation
    const tx = 2 * lenFwd * t + 0.05;
    const ty = lenUp * (0.45 + 1.1 * t) + 0.05;
    const tz = side * lenOut * Math.cos(t * Math.PI * 0.68) * Math.PI * 0.68;
    const tl = Math.hypot(tx, ty, tz) || 1;
    const ntx = tx / tl, nty = ty / tl, ntz = tz / tl;
    let ux = 0, uy = 1, uz = 0;
    if (Math.abs(nty) > 0.85) { ux = 1; uy = 0; }
    const d = ux * ntx + uy * nty + uz * ntz;
    ux -= d * ntx; uy -= d * nty; uz -= d * ntz;
    const ul = Math.hypot(ux, uy, uz) || 1;
    ux /= ul; uy /= ul; uz /= ul;
    const wx = nty * uz - ntz * uy, wy = ntz * ux - ntx * uz, wz = ntx * uy - nty * ux;
    for (let s = 0; s <= segs; s++) {
      const a = (s / segs) * Math.PI * 2;
      const ca = Math.cos(a), sa = Math.sin(a);
      const nx = ux * ca + wx * sa, ny = uy * ca + wy * sa, nz = uz * ca + wz * sa;
      pushVert(b, px + nx * rad, py + ny * rad, pz + nz * rad, nx, ny, nz, 7, pivY, pivX, 3);
    }
  }
  const stride = segs + 1;
  for (let i = 0; i < steps; i++) {
    for (let s = 0; s < segs; s++) {
      const a = base + i * stride + s;
      const c = a + stride;
      b.idx.push(a, a + 1, c, a + 1, c + 1, c);
    }
  }
}

/** Species 0: Cattle — sculpted dairy/beef cow or bull (~1.65 m long, 1.25 m shoulder). */
function buildCattle(): SpeciesMesh {
  const b = makeBuilder();
  const hPivY = 0.96, hPivX = 0.56;
  // Barrel torso, muscular chest, rounded rump & soft lighter underbelly
  addEllipsoid(b, -0.02, 0.92, 0.0, 0.64, 0.34, 0.33, 0, 0, 0, 0, 12, 8);
  addEllipsoid(b, 0.36, 0.95, 0.0, 0.32, 0.32, 0.29, 0, 0, 0, 0, 10, 7);
  addEllipsoid(b, -0.44, 0.94, 0.0, 0.30, 0.30, 0.30, 0, 0, 0, 0, 10, 7);
  addEllipsoid(b, -0.04, 0.66, 0.0, 0.44, 0.14, 0.22, 0, 0, 0, 4, 8, 5);
  // Warm pink udder under rear belly
  addEllipsoid(b, -0.28, 0.60, 0.0, 0.15, 0.11, 0.14, 0, 0, 0, 1, 8, 5);
  // Smooth curved neck + sculpted tapering head + broad pink muzzle + glossy dark eyes
  addLimb(b, 0.44, 0.94, 0.0, 0.22, 0.78, 1.12, 0.0, 0.16, 1, hPivY, hPivX, 0, 9);
  addEllipsoid(b, 0.84, 1.12, 0.0, 0.23, 0.17, 0.15, 1, hPivY, hPivX, 0, 10, 7, -0.22);
  addEllipsoid(b, 1.04, 1.03, 0.0, 0.12, 0.11, 0.13, 1, hPivY, hPivX, 1, 8, 6);
  addEllipsoid(b, 0.88, 1.18, 0.13, 0.036, 0.036, 0.026, 1, 1.18, 0.88, EYE, 6, 4);
  addEllipsoid(b, 0.88, 1.18, -0.13, 0.036, 0.036, 0.026, 1, 1.18, 0.88, EYE, 6, 4);
  // Sweeping curved ivory horns (scaled 0..1 by diploid HORN_CREST allele!)
  addCurvedHorn(b, 0.77, 1.24, 0.11, 1, 0.22, 0.16, 0.10, 0.042, hPivY, hPivX);
  addCurvedHorn(b, 0.77, 1.24, -0.11, -1, 0.22, 0.16, 0.10, 0.042, hPivY, hPivX);
  // Sculpted ears (partId 8 & 9 tilt by EAR_SHAPE allele!)
  addEllipsoid(b, 0.75, 1.19, 0.19, 0.05, 0.045, 0.12, 8, 1.19, 0.75, 0, 7, 5, 0, 0.22);
  addEllipsoid(b, 0.75, 1.19, -0.19, 0.05, 0.045, 0.12, 9, 1.19, 0.75, 0, 7, 5, 0, -0.22);
  // 4 two-segment legs rising out of a shoulder and a ham inside the barrel, dark hooves
  const leg = {
    hip: 0.95, foot: 0.1, rKnee: 0.07, rFoot: 0.056, hoof: [0.072, 0.055, 0.068] as Tuple3, zones: [0, 0] as Zones,
  };
  addFourLegs(b, 0.34, -0.43, 0.17,
    { ...leg, rHip: 0.115, muscle: [0.8, 0.17, 0.24, 0.12] },
    { ...leg, rHip: 0.13, muscle: [0.8, 0.21, 0.26, 0.13] });
  // Slender hanging tail + tufted tip
  addLimb(b, -0.66, 0.96, 0.0, 0.032, -0.76, 0.42, 0.0, 0.022, 6, 0.96, -0.66, 0, 6);
  addEllipsoid(b, -0.77, 0.36, 0.0, 0.042, 0.085, 0.042, 6, 0.96, -0.66, 2, 6, 5);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), headPivot: [hPivX, hPivY] };
}

/** Species 1: Sheep — plump smooth woolly cloud body, sculpted oval face, curled horns, slim dark legs. */
function buildSheep(): SpeciesMesh {
  const b = makeBuilder();
  const hPivY = 0.68, hPivX = 0.34;
  // Soft puffed woolly body (multiple overlapping smooth ellipsoids for organic fleece contour)
  addEllipsoid(b, -0.02, 0.62, 0.0, 0.44, 0.28, 0.29, 0, 0, 0, 0, 12, 8);
  addEllipsoid(b, 0.20, 0.66, 0.0, 0.26, 0.24, 0.25, 0, 0, 0, 0, 10, 7);
  addEllipsoid(b, -0.26, 0.63, 0.0, 0.26, 0.24, 0.26, 0, 0, 0, 0, 10, 7);
  // Woolly topknot + smooth slender face & muzzle
  addEllipsoid(b, 0.44, 0.78, 0.0, 0.12, 0.10, 0.11, 1, hPivY, hPivX, 0, 8, 6);
  addEllipsoid(b, 0.56, 0.70, 0.0, 0.17, 0.11, 0.10, 1, hPivY, hPivX, 1, 9, 6, -0.35);
  addEllipsoid(b, 0.56, 0.74, 0.085, 0.026, 0.026, 0.02, 1, 0.74, 0.56, EYE, 6, 4);
  addEllipsoid(b, 0.56, 0.74, -0.085, 0.026, 0.026, 0.02, 1, 0.74, 0.56, EYE, 6, 4);
  // Swept ram horns (recessive HORN_CREST!) & cute side ears
  addCurvedHorn(b, 0.44, 0.80, 0.09, 1, 0.15, 0.08, -0.08, 0.032, hPivY, hPivX);
  addCurvedHorn(b, 0.44, 0.80, -0.09, -1, 0.15, 0.08, -0.08, 0.032, hPivY, hPivX);
  addEllipsoid(b, 0.45, 0.74, 0.14, 0.04, 0.032, 0.095, 8, 0.74, 0.45, 1, 7, 5, 0, -0.25);
  addEllipsoid(b, 0.45, 0.74, -0.14, 0.04, 0.032, 0.095, 9, 0.74, 0.45, 1, 7, 5, 0, 0.25);
  // 4 slender dark legs under woolly shoulders and thighs, hooves
  const leg = {
    hip: 0.62, foot: 0.06, rKnee: 0.045, rFoot: 0.04, hoof: [0.048, 0.036, 0.046] as Tuple3, zones: [1, 1] as Zones,
  };
  addFourLegs(b, 0.22, -0.24, 0.12,
    { ...leg, rHip: 0.07, muscle: [0.5, 0.1, 0.15, 0.08], zones: [0, 1] },
    { ...leg, rHip: 0.075, muscle: [0.5, 0.12, 0.16, 0.09], zones: [0, 1] });
  // Bobbed fluffy tail
  addEllipsoid(b, -0.48, 0.60, 0.0, 0.08, 0.09, 0.075, 6, 0.62, -0.44, 0, 7, 5);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), headPivot: [hPivX, hPivY] };
}

/** Species 2: Pig — plump round barrel body, smooth snout disc, floppy sculpted ears, curly tail. */
function buildPig(): SpeciesMesh {
  const b = makeBuilder();
  const hPivY = 0.50, hPivX = 0.34;
  // Plump smooth barrel body & lighter underbelly
  addEllipsoid(b, -0.02, 0.48, 0.0, 0.46, 0.26, 0.27, 0, 0, 0, 0, 12, 8);
  addEllipsoid(b, -0.02, 0.34, 0.0, 0.34, 0.14, 0.21, 0, 0, 0, 4, 8, 5);
  // Smooth rounded head + flat pink snout disc + eyes
  addEllipsoid(b, 0.46, 0.52, 0.0, 0.21, 0.18, 0.17, 1, hPivY, hPivX, 0, 10, 7);
  addEllipsoid(b, 0.66, 0.48, 0.0, 0.065, 0.082, 0.092, 1, hPivY, hPivX, 1, 8, 6);
  addEllipsoid(b, 0.54, 0.58, 0.13, 0.026, 0.026, 0.02, 1, 0.58, 0.54, EYE, 6, 4);
  addEllipsoid(b, 0.54, 0.58, -0.13, 0.026, 0.026, 0.02, 1, 0.58, 0.54, EYE, 6, 4);
  // Large triangular-oval pig ears (droop controlled by EAR_SHAPE!)
  addEllipsoid(b, 0.42, 0.66, 0.14, 0.095, 0.032, 0.085, 8, 0.66, 0.42, 1, 7, 5, 0.35, -0.25);
  addEllipsoid(b, 0.42, 0.66, -0.14, 0.095, 0.032, 0.085, 9, 0.66, 0.42, 1, 7, 5, 0.35, 0.25);
  // 4 stout trotter legs under round shoulders and hams
  const leg = {
    hip: 0.48, foot: 0.05, rKnee: 0.055, rFoot: 0.048, hoof: [0.052, 0.032, 0.048] as Tuple3, zones: [0, 0] as Zones,
  };
  addFourLegs(b, 0.25, -0.27, 0.13,
    { ...leg, rHip: 0.08, muscle: [0.36, 0.11, 0.14, 0.09] },
    { ...leg, rHip: 0.085, muscle: [0.37, 0.13, 0.15, 0.1] });
  // Cute curled piggy tail
  addEllipsoid(b, -0.49, 0.52, 0.02, 0.045, 0.065, 0.045, 6, 0.50, -0.46, 1, 7, 5);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), headPivot: [hPivX, hPivY] };
}

/** Species 3: Chicken — teardrop sculpted plump hen/rooster, arched tail fan, golden beak, crimson comb! */
function buildChicken(): SpeciesMesh {
  const b = makeBuilder();
  const hPivY = 0.34, hPivX = 0.13;
  // Plump teardrop oval body + folded sculpted side wings
  addEllipsoid(b, -0.02, 0.28, 0.0, 0.22, 0.16, 0.15, 0, 0, 0, 0, 10, 7, 0.16);
  addEllipsoid(b, -0.02, 0.29, 0.145, 0.16, 0.10, 0.042, 0, 0, 0, 4, 8, 5, 0.10);
  addEllipsoid(b, -0.02, 0.29, -0.145, 0.16, 0.10, 0.042, 0, 0, 0, 4, 8, 5, 0.10);
  // Upswept sculpted tail-feather plume
  addEllipsoid(b, -0.24, 0.40, 0.0, 0.14, 0.10, 0.06, 6, 0.34, -0.18, 0, 8, 6, -0.78);
  // Graceful neck + neat round head + golden tapered beak + crimson wattle + glossy eyes
  addLimb(b, 0.11, 0.32, 0.0, 0.085, 0.18, 0.45, 0.0, 0.065, 1, hPivY, hPivX, 0, 8);
  addEllipsoid(b, 0.20, 0.47, 0.0, 0.082, 0.082, 0.074, 1, hPivY, hPivX, 0, 8, 6);
  addLimb(b, 0.26, 0.46, 0.0, 0.036, 0.36, 0.44, 0.0, 0.008, 1, hPivY, hPivX, 3, 6);
  addEllipsoid(b, 0.24, 0.41, 0.0, 0.028, 0.038, 0.022, 1, hPivY, hPivX, 3, 6, 4);
  addEllipsoid(b, 0.23, 0.49, 0.065, 0.016, 0.016, 0.012, 1, 0.49, 0.23, EYE, 5, 4);
  addEllipsoid(b, 0.23, 0.49, -0.065, 0.016, 0.016, 0.012, 1, 0.49, 0.23, EYE, 5, 4);
  // Scalloped crimson rooster/hen comb (partId 7 scaled by HORN_CREST allele & sex!)
  addEllipsoid(b, 0.19, 0.565, 0.0, 0.075, 0.048, 0.018, 7, hPivY, hPivX, 3, 7, 5);
  // 2 legs: feathered drumsticks inside the body, slender golden shanks and feet
  for (const [lz, pid] of [[0.065, 2], [-0.065, 3]] as const) {
    addLeg(b, {
      x: 0.0, z: lz, hip: 0.22, foot: 0.02, rHip: 0.03, rKnee: 0.017, rFoot: 0.015,
      muscle: [0.17, 0.06, 0.07, 0.05], hoof: [0.055, 0.014, 0.032], zones: [0, 3],
    }, pid);
  }
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), headPivot: [hPivX, hPivY] };
}

export function buildAllSpeciesMeshes(): SpeciesMesh[] {
  return [buildCattle(), buildSheep(), buildPig(), buildChicken()];
}
