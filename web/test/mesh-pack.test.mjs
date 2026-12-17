// Tests for the binary Sculta mesh pack, run with `node --test web/test`: what tools/sculta/pack.mjs writes,
// web/src/render/mesh-pack.ts reads back (positions and normals within one 16-bit step, colours exact), and the
// committed pack decodes.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { packMeshes } from '../../tools/sculta/pack.mjs';
import { GPU_VERTEX, readMeshPack } from '../src/render/mesh-pack.ts';

const arrayBuffer = (b) => b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);

test('a packed mesh reads back within one step, with exact colours and indices', () => {
  const data = [
    -0.5, 0.5, 0.25, 0, 0, 2.5, 0, 0.380056, 0.073239, 0.030074,
    0.5, -0.5, -0.125, 0, 1.2, 0, -1.6, 0.95, 0.9, 0.81,
    0, 0, 0.5, 0, 0, 0, -3, 0.380056, 0.073239, 0.030074,
  ];
  const [mesh] = readMeshPack(arrayBuffer(packMeshes([{ id: 777, data, indices: [0, 1, 2] }])));
  assert.equal(mesh.id, 777);
  assert.deepEqual([...mesh.indices], [0, 1, 2]);
  const v = new DataView(mesh.vertices);
  assert.equal(mesh.vertices.byteLength, 3 * GPU_VERTEX);
  for (let i = 0; i < 3; i++) {
    const d = data.slice(i * 10, i * 10 + 10), o = i * GPU_VERTEX;
    for (let a = 0; a < 3; a++) assert.ok(Math.abs(v.getInt16(o + a * 2, true) / 32767 - d[a]) <= 0.5 / 32767);
    const len = Math.hypot(d[4], d[5], d[6]);
    for (let a = 0; a < 3; a++) assert.ok(Math.abs(v.getInt16(o + 8 + a * 2, true) / 32767 - d[4 + a] / len) <= 0.5 / 32767);
    for (let k = 0; k < 3; k++) assert.equal(v.getFloat32(o + 16 + k * 4, true), Math.fround(d[7 + k]));
  }
});

test('the committed pack decodes', () => {
  const meshes = readMeshPack(arrayBuffer(readFileSync(new URL('../src/art/hybrid-meshes.bin', import.meta.url))));
  assert.ok(meshes.length > 0);
  assert.equal(new Set(meshes.map((m) => m.id)).size, meshes.length);
  for (const m of meshes) assert.ok(m.indices.length > 0 && m.indices.length % 3 === 0);
});
