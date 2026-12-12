// The townsfolk figure (web/src/render/townsfolk-mesh.ts): every triangle faces outward, so none vanishes to culling.

import assert from 'node:assert/strict';
import test from 'node:test';
import { buildFolkMesh, PART } from '../src/render/townsfolk-mesh.ts';

for (const [far, most] of [[false, 3600], [true, 1200]]) test(`every triangle of the townsfolk figure faces the way its normals do (${far ? 'far' : 'near'})`, () => {
  const { verts, indices } = buildFolkMesh(far);
  const at = (i, k) => verts[i * 10 + k];
  const wrong = new Map();
  for (let t = 0; t + 2 < indices.length; t += 3) {
    const [a, b, c] = [indices[t], indices[t + 1], indices[t + 2]];
    const e = (i, k) => at(i, k) - at(a, k);
    const n = [0, 1, 2].map((k) => e(b, (k + 1) % 3) * e(c, (k + 2) % 3) - e(b, (k + 2) % 3) * e(c, (k + 1) % 3));
    if (Math.hypot(...n) < 1e-7) continue; // a pole's empty triangle
    const dot = n.reduce((s, v, k) => s + v * (at(a, 3 + k) + at(b, 3 + k) + at(c, 3 + k)), 0);
    if (dot < 0) wrong.set(at(a, 6), (wrong.get(at(a, 6)) ?? 0) + 1);
  }
  assert.deepEqual([...wrong], [], `inverted triangles by part (${JSON.stringify(PART)})`);
  assert.ok(indices.length / 3 < most, `${indices.length / 3} triangles`);
});
