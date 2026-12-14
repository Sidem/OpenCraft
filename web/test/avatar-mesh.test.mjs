// Unit tests for the sculpted 22-bone skinned player avatar mesh: validates geometry integrity, unit normals,
// normalized 4-bone skin weights, grounded 1.80 m heroic proportions, and Uint16 index bounds.
import assert from 'node:assert/strict';
import test from 'node:test';
import { buildAvatarBody } from '../src/render/avatar-body.ts';
import { BIND, makeSkinBuilder, PART_BIT, VERT_FLOATS } from '../src/render/avatar-geo.ts';
import { buildAvatarHands } from '../src/render/avatar-hand.ts';
import { buildAvatarHead } from '../src/render/avatar-head.ts';

function buildAll() {
  const b = makeSkinBuilder();
  buildAvatarBody(b);
  buildAvatarHead(b);
  buildAvatarHands(b);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx) };
}

test('sculpted player avatar mesh is finite, unit-normal, normalized-weighted and grounded at 1.80 m', () => {
  const { verts, indices } = buildAll();
  const vertCount = verts.length / VERT_FLOATS;
  assert.ok(vertCount > 1500 && vertCount < 65535, `vertex count ${vertCount} fits Uint16`);
  assert.ok(indices.length > 3000 && indices.length % 3 === 0, 'indexed triangles');
  for (const idx of indices) assert.ok(idx < vertCount, 'index in range');

  let minY = Infinity, maxY = -Infinity;
  let hasBody = false, hasArmL = false, hasArmR = false, fingerVerts = 0;

  for (let i = 0; i < vertCount; i++) {
    const o = i * VERT_FLOATS;
    for (let k = 0; k < VERT_FLOATS; k++) {
      assert.ok(Number.isFinite(verts[o + k]), `vertex ${i}[${k}] finite`);
    }
    const y = verts[o + 1];
    if (y < minY) minY = y;
    if (y > maxY) maxY = y;

    const nLen = Math.hypot(verts[o + 3], verts[o + 4], verts[o + 5]);
    assert.ok(Math.abs(nLen - 1) < 0.02, `vertex ${i} unit normal (${nLen})`);

    let wSum = 0;
    for (let k = 0; k < 4; k++) {
      const j = verts[o + 6 + k];
      const w = verts[o + 10 + k];
      assert.ok(j >= 0 && j < BIND.length, `bone index ${j} in 0..${BIND.length - 1}`);
      assert.ok(w >= 0 && w <= 1.001, `bone weight ${w} valid`);
      wSum += w;
    }
    assert.ok(Math.abs(wSum - 1) < 0.01, `vertex ${i} weights sum to 1 (${wSum})`);

    const partBit = Math.round(verts[o + 19]);
    if (partBit === PART_BIT.body) hasBody = true;
    if (partBit === PART_BIT.armL) hasArmL = true;
    if (partBit === PART_BIT.armR) hasArmR = true;
    if (Math.abs(verts[o + 20]) >= 1) fingerVerts++;
  }

  assert.ok(Math.abs(minY) < 0.01, `boot sole touches ground y = 0 (minY = ${minY.toFixed(4)})`);
  assert.ok(maxY > 1.78 && maxY < 1.88, `heroic ~1.80 m height (maxY = ${maxY.toFixed(4)})`);
  assert.ok(hasBody && hasArmL && hasArmR, 'contains body, left arm and right arm parts');
  assert.ok(fingerVerts > 400, `articulated sculpted fingers present (${fingerVerts} verts)`);
});
