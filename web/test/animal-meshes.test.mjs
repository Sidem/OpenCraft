// Winding verification for procedural sculpted non-voxel animal meshes (web/src/render/animal-meshes.ts).

import assert from 'node:assert/strict';
import test from 'node:test';
import { buildAllSpeciesMeshes } from '../src/render/animal-meshes.ts';

test('every non-degenerate triangle across all 4 species faces outward (CCW)', () => {
  const meshes = buildAllSpeciesMeshes();
  assert.equal(meshes.length, 4);
  for (let sp = 0; sp < meshes.length; sp++) {
    const { verts, indices } = meshes[sp];
    let checked = 0;
    let inverted = 0;
    for (let t = 0; t + 2 < indices.length; t += 3) {
      const i0 = indices[t] * 10;
      const i1 = indices[t + 1] * 10;
      const i2 = indices[t + 2] * 10;
      const e1x = verts[i1] - verts[i0], e1y = verts[i1 + 1] - verts[i0 + 1], e1z = verts[i1 + 2] - verts[i0 + 2];
      const e2x = verts[i2] - verts[i0], e2y = verts[i2 + 1] - verts[i0 + 1], e2z = verts[i2 + 2] - verts[i0 + 2];
      const cx = e1y * e2z - e1z * e2y;
      const cy = e1z * e2x - e1x * e2z;
      const cz = e1x * e2y - e1y * e2x;
      if (Math.hypot(cx, cy, cz) < 1e-7) continue; // pole cap degenerate triangle
      const nx = verts[i0 + 3] + verts[i1 + 3] + verts[i2 + 3];
      const ny = verts[i0 + 4] + verts[i1 + 4] + verts[i2 + 4];
      const nz = verts[i0 + 5] + verts[i1 + 5] + verts[i2 + 5];
      checked++;
      if (cx * nx + cy * ny + cz * nz < 0) inverted++;
    }
    assert.ok(checked > 200, `species ${sp} should have >200 triangles`);
    assert.equal(inverted, 0, `species ${sp} has ${inverted} inverted triangles`);
  }
});
