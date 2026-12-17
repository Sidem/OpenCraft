// Tests for the binary Sculta mesh pack, run with `node --test web/test/*.test.mjs`: what tools/sculta/pack.mjs writes,
// web/src/render/mesh-pack.ts reads back (positions and normals within one 16-bit step, material names and indices
// exact), the committed pack decodes and names only palette materials, and the shader table encodes each kind.

import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { packMeshes } from '../../tools/sculta/pack.mjs';
import { GPU_VERTEX, linearColour, meshMaterials, readMeshPack } from '../src/render/mesh-pack.ts';

const arrayBuffer = (b) => b.buffer.slice(b.byteOffset, b.byteOffset + b.byteLength);
const palette = JSON.parse(readFileSync(new URL('../src/art/mesh-palette.json', import.meta.url), 'utf8'));

test('a packed mesh reads back within one step, with exact materials and indices', () => {
  const data = [
    -0.5, 0.5, 0.25, 0, 0, 2.5, 0, 2,
    0.5, -0.5, -0.125, 0, 1.2, 0, -1.6, 0,
    0, 0, 0.5, 0, 0, 0, -3, 1,
  ];
  const pack = readMeshPack(arrayBuffer(packMeshes([{ id: 777, data, indices: [0, 1, 2] }], ['ivory', 'tier', 'status_lamp'])));
  assert.deepEqual(pack.materials, ['ivory', 'tier', 'status_lamp']);
  const [mesh] = pack.meshes;
  assert.equal(mesh.id, 777);
  assert.deepEqual([...mesh.indices], [0, 1, 2]);
  const v = new DataView(mesh.vertices);
  assert.equal(mesh.vertices.byteLength, 3 * GPU_VERTEX);
  for (let i = 0; i < 3; i++) {
    const d = data.slice(i * 8, i * 8 + 8), o = i * GPU_VERTEX;
    for (let a = 0; a < 3; a++) assert.ok(Math.abs(v.getInt16(o + a * 2, true) / 32767 - d[a]) <= 0.5 / 32767);
    const len = Math.hypot(d[4], d[5], d[6]);
    for (let a = 0; a < 3; a++) assert.ok(Math.abs(v.getInt16(o + 8 + a * 2, true) / 32767 - d[4 + a] / len) <= 0.5 / 32767);
    assert.equal(v.getUint8(o + 14), d[7]);
  }
});

test('the committed pack decodes and every material it names is in the palette', () => {
  const pack = readMeshPack(arrayBuffer(readFileSync(new URL('../src/art/hybrid-meshes.bin', import.meta.url))));
  assert.ok(pack.meshes.length > 0);
  assert.equal(new Set(pack.meshes.map((m) => m.id)).size, pack.meshes.length);
  for (const name of pack.materials) assert.ok(palette.materials[name], `material ${name} missing from mesh-palette.json`);
  for (const m of pack.meshes) assert.ok(m.indices.length > 0 && m.indices.length % 3 === 0);
});

test('the material table encodes colour, glow and kind', () => {
  const t = meshMaterials(['petrol', 'tier_lamp', 'status_lamp', 'nope'], palette.materials);
  assert.deepEqual([...t.slice(0, 3)].map((v) => +v.toFixed(5)), linearColour('#153239').map((v) => +v.toFixed(5)));
  assert.equal(t[3], 0, 'own colour, no glow');
  assert.ok(Math.abs(t[7] - (2 + 0.6)) < 1e-6, 'tier colour, glow 0.6');
  assert.equal(t[11], 4 + 1, 'status lamp, glow 1');
  assert.deepEqual([...t.slice(12, 16)], [1, 0, 1, 0], 'unknown name shows magenta');
  assert.deepEqual(linearColour('#FFFFFF'), [1, 1, 1]);
});
