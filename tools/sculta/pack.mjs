// Writes the binary Sculta mesh pack (web/src/art/hybrid-meshes.bin) that web/src/render/mesh-pack.ts reads.
// Little-endian. Header: "TBMS", u16 version, u16 palette size, u32 mesh count; palette: f32 rgb per entry;
// table: per mesh u16 id, u16 0, u32 vertex count, u32 index count; then per mesh its vertices and u16 indices,
// padded to 4 bytes. A vertex is 16 bytes: i16 position xyz (normalized to the mesh bounds, at most +-0.5, times
// 32767) and 0; i16 unit normal xyz times 32767; u8 palette index; u8 0. To change the layout, bump VERSION here
// and in mesh-pack.ts together.
import assert from 'node:assert/strict';

export const VERSION = 1;
const VERTEX_BYTES = 16;
const snorm = (v) => Math.max(-32767, Math.min(32767, Math.round(v * 32767)));

/** assets: [{id, data: [px,py,pz,0, nx,ny,nz, r,g,b] per unique vertex, indices}] -> Buffer. */
export function packMeshes(assets) {
  const palette = [], colourIndex = new Map();
  const colour = (rgb) => {
    const key = rgb.join(',');
    if (!colourIndex.has(key)) { colourIndex.set(key, palette.length); palette.push(rgb); }
    return colourIndex.get(key);
  };
  const meshes = assets.map(({ id, data, indices }) => {
    const verts = data.length / 10;
    const body = Buffer.alloc(verts * VERTEX_BYTES + Math.ceil((indices.length * 2) / 4) * 4);
    for (let v = 0; v < verts; v++) {
      const d = data.slice(v * 10, v * 10 + 10), o = v * VERTEX_BYTES;
      assert(d.slice(0, 3).every((p) => Math.abs(p) <= 0.5 + 1e-6), 'position outside the mesh bounds');
      const len = Math.hypot(d[4], d[5], d[6]);
      assert(len > 0, 'zero normal');
      for (let a = 0; a < 3; a++) body.writeInt16LE(snorm(d[a]), o + a * 2);
      for (let a = 0; a < 3; a++) body.writeInt16LE(snorm(d[4 + a] / len), o + 8 + a * 2);
      body.writeUInt8(colour(d.slice(7, 10)), o + 14);
    }
    indices.forEach((i, k) => body.writeUInt16LE(i, verts * VERTEX_BYTES + k * 2));
    return { id, verts, count: indices.length, body };
  });
  assert(palette.length <= 255, 'more than 255 colours');
  const head = Buffer.alloc(12 + palette.length * 12 + meshes.length * 12);
  head.write('TBMS', 0, 'ascii');
  head.writeUInt16LE(VERSION, 4);
  head.writeUInt16LE(palette.length, 6);
  head.writeUInt32LE(meshes.length, 8);
  palette.forEach((rgb, i) => rgb.forEach((c, k) => head.writeFloatLE(c, 12 + i * 12 + k * 4)));
  meshes.forEach((m, i) => {
    const o = 12 + palette.length * 12 + i * 12;
    assert(m.id > 0 && m.id < 65536);
    head.writeUInt16LE(m.id, o);
    head.writeUInt32LE(m.verts, o + 4);
    head.writeUInt32LE(m.count, o + 8);
  });
  return Buffer.concat([head, ...meshes.map((m) => m.body)]);
}
