// The surveyor faces -Z in bind space. All rigid details follow the head, including the hard hat.
// Only the neck blends into the chest, so looking up never pulls the chin or the collar apart.
import {
  addLoft, addTube, BONE, MAT, PART_BIT, pushSkinVert, VERT_FLOATS,
  type LoftRing, type SkinBuilder, type Vec3,
} from './avatar-geo.ts';

const HEAD = [[BONE.head, 1]] as const;
const BODY = PART_BIT.body;
const EYE_Y = 1.641;

// Profile dimensions in millimetres. A slightly squared cross section gives the temples and
// jaw distinct planes. The bridge and tip of the nose are part of the same continuous surface.
type Section = [height: number, width: number, depth: number, offsetZ: number, nose: number, ao: number];
const PROFILE: Section[] = [
  [1510, 40, 42, -50, 0, .66],
  [1522, 67, 68, -36, 0, .78],
  [1544, 87, 87, -17, 0, .91],
  [1568, 92, 96, -8, 0, .97],
  [1586, 94, 98, -4, 0, 1],
  [1595, 96, 99, -3, 10, .89],
  [1603, 98, 100, -2, 23, .98],
  [1612, 100, 101, -1, 21, 1],
  [1626, 101, 102, 2, 15, 1],
  [1641, 100, 102, 4, 10, .91],
  [1654, 101, 105, 3, 6, .93],
  [1665, 102, 108, 4, 2, .99],
  [1692, 102, 109, 6, 0, .89],
  [1720, 97, 104, 8, 0, .76],
  [1758, 73, 83, 9, 0, .75],
  [1778, 36, 40, 10, 0, .74],
];

function ring(y: number, rx: number, rz: number, z = 0, v = 0, ao = 1): LoftRing {
  return { cx: 0, cy: y / 1000, cz: z / 1000, rx: rx / 1000, rz: rz / 1000, v, ao, bw: HEAD };
}

export function buildAvatarHead(b: SkinBuilder): void {
  addLoft(b, [
    { ...ring(1425, 91, 80, 9, 0, .64), bw: [[BONE.chest, .65], [BONE.neck, .35]] },
    { ...ring(1470, 70, 65, 5, .35, .91), bw: [[BONE.chest, .18], [BONE.neck, .82]] },
    { ...ring(1524, 68, 68, 9, .72, .73), bw: [[BONE.neck, .54], [BONE.head, .46]] },
    ring(1588, 72, 76, 15, 1, .62),
  ], 16, MAT.skin, BODY);
  const skull = PROFILE.map(([y, w, d, z, nose, ao]): LoftRing => ({
    ...ring(y, w, d, z, (y - 1510) / 1000, ao),
    shape: a => {
      const front = Math.max(0, Math.sin(a)), side = Math.abs(Math.cos(a));
      const bridge = nose / d * Math.exp(-((side / .159) ** 2)) * front;
      const jaw = Math.max(0, (1568 - y) / 58);
      return [1 + .11 * front ** 2, 1 + .29 * side ** 2 + bridge, .019 * jaw * (1 - front)];
    },
  }));
  addLoft(b, skull, 48, MAT.face, BODY, true, true);
  for (const side of [-1, 1]) {
    const ear = [ring(1606, 6, 8), ring(1616, 12, 14), ring(1641, 14, 17, 4), ring(1654, 10, 12, 5), ring(1658, 5, 7, 5)];
    addLoft(b, ear.map(r => ({ ...r, cx: side * .101 })), 10, MAT.skin, BODY, true, true);
    eye(b, side);
  }
  // Cropped hairline slopes down behind the ears. Its upper edge tucks under the hat.
  const taper = (a: number) => .054 * Math.sin(a) + .008 * Math.cos(a) ** 2;
  addLoft(b, [
    { ...ring(1624, 99, 91, 6, 0, .7), shape: a => [1, 1, taper(a)] },
    { ...ring(1634, 104, 104, 6, .26), shape: a => [1, 1, taper(a)] },
    { ...ring(1678, 108, 115, 7, .68), shape: a => [1, 1, .42 * taper(a)] },
    ring(1726, 102, 109, 7, 1),
  ], 32, MAT.hair, BODY);
  hardHat(b);
}

// The eye patch, upper lid and brow share the same curved surface. Keep their outer edges
// embedded as the cheek turns away. The blink is applied before skinning in the vertex shader.
function eye(b: SkinBuilder, side: number): void {
  const start = b.v.length / VERT_FLOATS;
  const front = (x: number) => -.101 + 1.95 * x * x;
  const cols = 12;
  for (let row = 0; row <= 4; row++) {
    for (let c = 0; c <= cols; c++) {
      const u = c / cols, v = row / 4, s = u * 2 - 1;
      const x = side * (.039 + .018 * s);
      const h = Math.sqrt(1.002 - s * s);
      const y = EYE_Y + (v - .45) * .014 * h + .001 * s;
      pushSkinVert(b, x, y, front(x) - .0015 * h, x * 5, .08 * (v - .5), -1, HEAD, u, v, MAT.eyeIris, 1, BODY);
      if (c === cols || row === 4) continue;
      const a = start + row * (cols + 1) + c, d = a + cols + 1;
      if (side > 0) b.idx.push(a, d, a + 1, a + 1, d, d + 1);
      else b.idx.push(a, a + 1, d, a + 1, d + 1, d);
    }
  }
  const brow = [[16, 660, 3.4], [28, 662, 4.2], [48, 665, 4.2], [60, 664, 3.4], [69, 659, 1.2]];
  addTube(b, brow.map(([x, y, r]) => ({
    p: [side * x / 1000, 1 + y / 1000, front(x / 1000) - .004] as Vec3,
    ru: r / 1000, rw: .0038, v: 0, ao: 1, bw: HEAD,
  })), 7, [0, 1, 0], MAT.brow, BODY, true, true);
}

function hardHat(b: SkinBuilder): void {
  // Flared rain lip, narrow graphite tape and a raised central reinforcement.
  const brim = (a: number): Vec3 => {
    const f = Math.max(0, Math.sin(a));
    return [1, 1 + .26 * f ** 3, .012 * f - .009 * Math.max(0, -Math.sin(a))];
  };
  addLoft(b, [ring(1676, 119, 130, 6, 0, .58), ring(1678, 132, 140, 6, .07, .73),
    ring(1686, 132, 140, 6, .10), ring(1691, 117, 124, 6, .14)].map(r => ({ ...r, shape: brim })),
    32, MAT.helmet, BODY, true, true);
  addLoft(b, [
    ring(1680, 117, 125, 6, .14, .74), ring(1712, 117, 125, 6, .34),
    ring(1744, 112, 121, 6, .52), ring(1776, 98, 105, 6, .7),
    ring(1801, 73, 80, 6, .88), ring(1814, 38, 48, 6, 1),
  ], 28, MAT.helmet, BODY, true, true);
  addLoft(b, [ring(1706, 119, 127, 6), ring(1724, 118, 126, 6, 1)], 28, MAT.bootSole, BODY);
  const arc = [[-114, 1735], [-105, 1768], [-76, 1800], [-43, 1815], [6, 1819], [55, 1815], [88, 1800], [117, 1768], [126, 1735]];
  for (const sign of [-1, 0, 1]) {
    addTube(b, arc.map(([z, y], i) => ({
      p: [sign * .046, (y - Math.abs(sign) * 9) / 1000, .006 + (z - 6) * (sign ? .935 : 1) / 1000] as Vec3,
      ru: sign ? .007 : .018, rw: .007, v: i / 8, ao: .98, bw: HEAD,
    })), 8, [1, 0, 0], MAT.helmet, BODY, true, true);
  }
  // Inset enamel badge on the front of the band.
  for (const [radius, z, mat] of [[.024, -.119, MAT.bootSole], [.017, -.128, MAT.brass], [.009, -.131, MAT.bootSole]]) {
    addTube(b, [z, z - .006].map(depth => ({
      p: [0, 1.726, depth] as Vec3, ru: radius, rw: radius, v: 0, ao: 1, bw: HEAD,
    })), 8, [1, 0, 0], mat, BODY, true, true);
  }
}
