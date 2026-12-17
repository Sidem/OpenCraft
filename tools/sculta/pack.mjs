// Writes the binary Sculta mesh pack (web/src/art/hybrid-meshes.bin) that web/src/render/mesh-pack.ts reads.
// Little-endian. Header: "TBMS", u16 version, u16 material count, u32 mesh count; materials: per name a u8 length
// and its ASCII bytes, padded to 4 bytes; table: per mesh u16 id, u16 0, u32 vertex count, u32 index count; then per
// mesh its vertices and u16 indices, padded to 4 bytes. A vertex is 16 bytes and goes to the GPU as is: i16 position
// xyz (normalized to the mesh bounds, at most +-0.5, times 32767) and 0; i16 unit normal xyz times 32767; u8 material
// index; u8 0. Materials are names, coloured at runtime from web/src/art/mesh-palette.json. To change the layout,
// bump VERSION here and in mesh-pack.ts together.
import assert from 'node:assert/strict';

export const VERSION = 2;
const VERTEX_BYTES = 16;
const snorm = (v) => Math.max(-32767, Math.min(32767, Math.round(v * 32767)));

/** assets: [{id, data: [px,py,pz,0, nx,ny,nz, material] per unique vertex, indices}], materials: names -> Buffer. */
export function packMeshes(assets, materials) {
  assert(materials.length > 0 && materials.length <= 255, 'between 1 and 255 materials');
  const meshes = assets.map(({ id, data, indices }) => {
    const verts = data.length / 8;
    const body = Buffer.alloc(verts * VERTEX_BYTES + Math.ceil((indices.length * 2) / 4) * 4);
    for (let v = 0; v < verts; v++) {
      const d = data.slice(v * 8, v * 8 + 8), o = v * VERTEX_BYTES;
      assert(d.slice(0, 3).every((p) => Math.abs(p) <= 0.5 + 1e-6), 'position outside the mesh bounds');
      const len = Math.hypot(d[4], d[5], d[6]);
      assert(len > 0, 'zero normal');
      assert(Number.isInteger(d[7]) && d[7] >= 0 && d[7] < materials.length, 'material index');
      for (let a = 0; a < 3; a++) body.writeInt16LE(snorm(d[a]), o + a * 2);
      for (let a = 0; a < 3; a++) body.writeInt16LE(snorm(d[4 + a] / len), o + 8 + a * 2);
      body.writeUInt8(d[7], o + 14);
    }
    indices.forEach((i, k) => body.writeUInt16LE(i, verts * VERTEX_BYTES + k * 2));
    return { id, verts, count: indices.length, body };
  });
  const names = Buffer.concat(materials.map((n) => {
    assert.match(n, /^[a-z][a-z0-9_]{0,62}$/, 'material name ' + n);
    return Buffer.concat([Buffer.from([n.length]), Buffer.from(n, 'ascii')]);
  }));
  const namesPadded = Buffer.concat([names, Buffer.alloc((4 - (names.length % 4)) % 4)]);
  const head = Buffer.alloc(12);
  head.write('TBMS', 0, 'ascii');
  head.writeUInt16LE(VERSION, 4);
  head.writeUInt16LE(materials.length, 6);
  head.writeUInt32LE(meshes.length, 8);
  const table = Buffer.alloc(meshes.length * 12);
  meshes.forEach((m, i) => {
    assert(m.id > 0 && m.id < 65536);
    table.writeUInt16LE(m.id, i * 12);
    table.writeUInt32LE(m.verts, i * 12 + 4);
    table.writeUInt32LE(m.count, i * 12 + 8);
  });
  return Buffer.concat([head, namesPadded, table, ...meshes.map((m) => m.body)]);
}
