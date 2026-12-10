// Procedural non-voxel smooth low-poly organic meshes for FARM-STOCK livestock (`D-052`):
// Cattle (0), Sheep (1), Pig (2), and Chicken (3).
// Every body part is sculpted from smooth lofted ellipsoids, tapered capsules, and curved horns with
// continuous smooth vertex normals — explicitly avoiding a blocky voxel/Minecraft look.
//
// Vertex layout (10 floats/vert):
//   pos (3): local metres, feet at y = 0, animal facing +X (matching engine yaw = 0 -> +X)
//   norm (3): smooth unit surface normal
//   meta (4): (partId, pivotY, pivotX, matZone)
//     partId: 0 torso, 1 neck/head/muzzle, 2 FL leg, 3 FR leg, 4 BL leg, 5 BR leg, 6 tail, 7 horn/comb, 8 L ear, 9 R ear
//     matZone: 0 coat/wool, 1 muzzle/skin/udder, 2 hoof/eye, 3 horn/beak/comb, 4 belly/accent

export interface SpeciesMesh {
  verts: Float32Array;
  indices: Uint16Array;
  restDrop: number;
  headPivot: [number, number];
}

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
      b.idx.push(a, c, a + 1, a + 1, c, c + 1);
    }
  }
}

/** Smooth tapered organic tube lofted between (x0,y0,z0) and (x1,y1,z1) with rounded end caps. */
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

  const base = b.v.length / 10;
  const rings = 4;
  for (let i = 0; i <= rings; i++) {
    const t = i / rings;
    const rad = r0 + (r1 - r0) * t;
    const cx = x0 + dx * t, cy = y0 + dy * t, cz = z0 + dz * t;
    for (let s = 0; s <= segs; s++) {
      const a = (s / segs) * Math.PI * 2;
      const ca = Math.cos(a), sa = Math.sin(a);
      const nx = ux * ca + wx * sa;
      const ny = uy * ca + wy * sa;
      const nz = uz * ca + wz * sa;
      pushVert(b, cx + nx * rad, cy + ny * rad, cz + nz * rad, nx, ny, nz, partId, pivY, pivX, zone);
    }
  }
  const stride = segs + 1;
  for (let i = 0; i < rings; i++) {
    for (let s = 0; s < segs; s++) {
      const a = base + i * stride + s;
      const c = a + stride;
      b.idx.push(a, a + 1, c, a + 1, c + 1, c);
    }
  }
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
  addEllipsoid(b, 0.88, 1.18, 0.13, 0.036, 0.036, 0.026, 1, hPivY, hPivX, 2, 6, 4);
  addEllipsoid(b, 0.88, 1.18, -0.13, 0.036, 0.036, 0.026, 1, hPivY, hPivX, 2, 6, 4);
  // Sweeping curved ivory horns (scaled 0..1 by diploid HORN_CREST allele!)
  addCurvedHorn(b, 0.77, 1.24, 0.11, 1, 0.22, 0.16, 0.10, 0.042, hPivY, hPivX);
  addCurvedHorn(b, 0.77, 1.24, -0.11, -1, 0.22, 0.16, 0.10, 0.042, hPivY, hPivX);
  // Sculpted ears (partId 8 & 9 tilt by EAR_SHAPE allele!)
  addEllipsoid(b, 0.75, 1.19, 0.19, 0.05, 0.045, 0.12, 8, 1.19, 0.75, 0, 7, 5, 0, 0.22);
  addEllipsoid(b, 0.75, 1.19, -0.19, 0.05, 0.045, 0.12, 9, 1.19, 0.75, 0, 7, 5, 0, -0.22);
  // 4 tapered organic legs + dark hooves
  const legs: [number, number, number][] = [
    [0.36, 0.20, 2], [0.36, -0.20, 3], [-0.42, 0.20, 4], [-0.42, -0.20, 5],
  ];
  for (const [lx, lz, pid] of legs) {
    addLimb(b, lx, 0.76, lz, 0.105, lx, 0.10, lz, 0.062, pid, 0.76, lx, 0, 8);
    addEllipsoid(b, lx + 0.01, 0.05, lz, 0.072, 0.055, 0.068, pid, 0.76, lx, 2, 7, 4);
  }
  // Slender hanging tail + tufted tip
  addLimb(b, -0.66, 0.96, 0.0, 0.032, -0.76, 0.42, 0.0, 0.022, 6, 0.96, -0.66, 0, 6);
  addEllipsoid(b, -0.77, 0.36, 0.0, 0.042, 0.085, 0.042, 6, 0.96, -0.66, 2, 6, 5);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), restDrop: 0.44, headPivot: [hPivX, hPivY] };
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
  addEllipsoid(b, 0.56, 0.74, 0.085, 0.026, 0.026, 0.02, 1, hPivY, hPivX, 2, 6, 4);
  addEllipsoid(b, 0.56, 0.74, -0.085, 0.026, 0.026, 0.02, 1, hPivY, hPivX, 2, 6, 4);
  // Swept ram horns (recessive HORN_CREST!) & cute side ears
  addCurvedHorn(b, 0.44, 0.80, 0.09, 1, 0.15, 0.08, -0.08, 0.032, hPivY, hPivX);
  addCurvedHorn(b, 0.44, 0.80, -0.09, -1, 0.15, 0.08, -0.08, 0.032, hPivY, hPivX);
  addEllipsoid(b, 0.45, 0.74, 0.14, 0.04, 0.032, 0.095, 8, 0.74, 0.45, 1, 7, 5, 0, -0.25);
  addEllipsoid(b, 0.45, 0.74, -0.14, 0.04, 0.032, 0.095, 9, 0.74, 0.45, 1, 7, 5, 0, 0.25);
  // 4 slender legs + hooves
  const legs: [number, number, number][] = [
    [0.22, 0.14, 2], [0.22, -0.14, 3], [-0.24, 0.14, 4], [-0.24, -0.14, 5],
  ];
  for (const [lx, lz, pid] of legs) {
    addLimb(b, lx, 0.46, lz, 0.062, lx, 0.06, lz, 0.042, pid, 0.46, lx, 1, 7);
    addEllipsoid(b, lx, 0.035, lz, 0.048, 0.036, 0.046, pid, 0.46, lx, 2, 6, 4);
  }
  // Bobbed fluffy tail
  addEllipsoid(b, -0.48, 0.60, 0.0, 0.08, 0.09, 0.075, 6, 0.62, -0.44, 0, 7, 5);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), restDrop: 0.28, headPivot: [hPivX, hPivY] };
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
  addEllipsoid(b, 0.54, 0.58, 0.13, 0.026, 0.026, 0.02, 1, hPivY, hPivX, 2, 6, 4);
  addEllipsoid(b, 0.54, 0.58, -0.13, 0.026, 0.026, 0.02, 1, hPivY, hPivX, 2, 6, 4);
  // Large triangular-oval pig ears (droop controlled by EAR_SHAPE!)
  addEllipsoid(b, 0.42, 0.66, 0.14, 0.095, 0.032, 0.085, 8, 0.66, 0.42, 1, 7, 5, 0.35, -0.25);
  addEllipsoid(b, 0.42, 0.66, -0.14, 0.095, 0.032, 0.085, 9, 0.66, 0.42, 1, 7, 5, 0.35, 0.25);
  // 4 stout trotter legs
  const legs: [number, number, number][] = [
    [0.24, 0.15, 2], [0.24, -0.15, 3], [-0.26, 0.15, 4], [-0.26, -0.15, 5],
  ];
  for (const [lx, lz, pid] of legs) {
    addLimb(b, lx, 0.34, lz, 0.072, lx, 0.05, lz, 0.048, pid, 0.34, lx, 0, 7);
    addEllipsoid(b, lx, 0.03, lz, 0.052, 0.032, 0.048, pid, 0.34, lx, 2, 6, 4);
  }
  // Cute curled piggy tail
  addEllipsoid(b, -0.49, 0.52, 0.02, 0.045, 0.065, 0.045, 6, 0.50, -0.46, 1, 7, 5);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), restDrop: 0.20, headPivot: [hPivX, hPivY] };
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
  addEllipsoid(b, 0.23, 0.49, 0.065, 0.016, 0.016, 0.012, 1, hPivY, hPivX, 2, 5, 4);
  addEllipsoid(b, 0.23, 0.49, -0.065, 0.016, 0.016, 0.012, 1, hPivY, hPivX, 2, 5, 4);
  // Scalloped crimson rooster/hen comb (partId 7 scaled by HORN_CREST allele & sex!)
  addEllipsoid(b, 0.19, 0.565, 0.0, 0.075, 0.048, 0.018, 7, hPivY, hPivX, 3, 7, 5);
  // 2 slender golden legs + feet
  for (const [lz, pid] of [[0.065, 2], [-0.065, 3]] as const) {
    addLimb(b, 0.0, 0.18, lz, 0.020, 0.0, 0.02, lz, 0.015, pid, 0.18, 0.0, 3, 6);
    addEllipsoid(b, 0.025, 0.015, lz, 0.055, 0.014, 0.032, pid, 0.18, 0.0, 3, 6, 4);
  }
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx), restDrop: 0.11, headPivot: [hPivX, hPivY] };
}

export function buildAllSpeciesMeshes(): SpeciesMesh[] {
  return [buildCattle(), buildSheep(), buildPig(), buildChicken()];
}
