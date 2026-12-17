// Reads the binary Sculta mesh pack (art/hybrid-meshes.bin, written by tools/sculta/pack.mjs, which documents the
// layout) into GPU-ready vertex data. A vertex goes to the GPU as 28 bytes: i16 position xyzw and i16 normal xyz + pad
// copied as is (read as normalized shorts), then its palette colour as three f32, so colours stay exact.
// To change the layout, bump VERSION here and in pack.mjs together.

export const VERSION = 1;
const FILE_VERTEX = 16;
export const GPU_VERTEX = 28;

export interface PackedMesh { id: number; vertices: ArrayBuffer; indices: Uint16Array }

export function readMeshPack(buffer: ArrayBuffer): PackedMesh[] {
  const view = new DataView(buffer);
  const magic = String.fromCharCode(...new Uint8Array(buffer, 0, 4));
  if (magic !== 'TBMS' || view.getUint16(4, true) !== VERSION) throw new Error(`mesh pack: expected TBMS v${VERSION}`);
  const colours = view.getUint16(6, true), count = view.getUint32(8, true);
  const palette = new Float32Array(colours * 3);
  for (let i = 0; i < palette.length; i++) palette[i] = view.getFloat32(12 + i * 4, true);
  const table = 12 + colours * 12;
  let at = table + count * 12;
  const meshes: PackedMesh[] = [];
  for (let m = 0; m < count; m++) {
    const id = view.getUint16(table + m * 12, true);
    const verts = view.getUint32(table + m * 12 + 4, true), n = view.getUint32(table + m * 12 + 8, true);
    const out = new ArrayBuffer(verts * GPU_VERTEX);
    const bytes = new Uint8Array(out), floats = new DataView(out);
    for (let v = 0; v < verts; v++) {
      const src = at + v * FILE_VERTEX, dst = v * GPU_VERTEX;
      bytes.set(new Uint8Array(buffer, src, 14), dst);
      const c = view.getUint8(src + 14) * 3;
      for (let k = 0; k < 3; k++) floats.setFloat32(dst + 16 + k * 4, palette[c + k], true);
    }
    at += verts * FILE_VERTEX;
    meshes.push({ id, vertices: out, indices: new Uint16Array(buffer.slice(at, at + n * 2)) });
    at += Math.ceil((n * 2) / 4) * 4;
  }
  return meshes;
}
