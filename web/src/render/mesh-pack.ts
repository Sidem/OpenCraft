// Reads the binary Sculta mesh pack (art/hybrid-meshes.bin, written by tools/sculta/pack.mjs, which documents the
// layout): the material names and, per mesh, its 16-byte vertices (GPU-ready: i16 position xyzw and normal xyz read as
// normalized shorts, then a u8 material index) and u16 indices. Materials are coloured at runtime from
// art/mesh-palette.json (`meshMaterials`). To change the layout, bump VERSION here and in pack.mjs together.

export const VERSION = 2;
export const GPU_VERTEX = 16;
/** Materials the mesh shader's table holds (`u_meshMat` in box-glsl.ts); a pack with more shows an error. */
export const MESH_MATERIALS = 32;

export interface PackedMesh { id: number; vertices: ArrayBuffer; indices: Uint16Array }
export interface MeshPack { materials: string[]; meshes: PackedMesh[] }

export function readMeshPack(buffer: ArrayBuffer): MeshPack {
  const view = new DataView(buffer), bytes = new Uint8Array(buffer);
  const magic = String.fromCharCode(...bytes.subarray(0, 4));
  if (magic !== 'TBMS' || view.getUint16(4, true) !== VERSION) throw new Error(`mesh pack: expected TBMS v${VERSION}`);
  const materialCount = view.getUint16(6, true), count = view.getUint32(8, true);
  const materials: string[] = [];
  let at = 12;
  for (let i = 0; i < materialCount; i++) {
    const n = bytes[at];
    materials.push(String.fromCharCode(...bytes.subarray(at + 1, at + 1 + n)));
    at += 1 + n;
  }
  at = Math.ceil(at / 4) * 4;
  const table = at;
  at += count * 12;
  const meshes: PackedMesh[] = [];
  for (let m = 0; m < count; m++) {
    const id = view.getUint16(table + m * 12, true);
    const verts = view.getUint32(table + m * 12 + 4, true), n = view.getUint32(table + m * 12 + 8, true);
    const vertices = buffer.slice(at, at + verts * GPU_VERTEX);
    at += verts * GPU_VERTEX;
    meshes.push({ id, vertices, indices: new Uint16Array(buffer.slice(at, at + n * 2)) });
    at += Math.ceil((n * 2) / 4) * 4;
  }
  return { materials, meshes };
}

/** One palette entry (art/mesh-palette.json). */
export interface MeshMaterial { colour?: string; glow?: number; tier?: boolean; status?: boolean }

/** The four status-lamp states a dynamic part's tint carries (`factory/process/hybrid.rs`). */
export const STATUS_STATES = ['off', 'working', 'full', 'problem'] as const;

/** sRGB hex to the linear colour the mesh shader works in (the same curve Sculta applies to `color=`). */
export function linearColour(hex: string): [number, number, number] {
  const c = (i: number) => {
    const s = parseInt(hex.slice(i, i + 2), 16) / 255;
    return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return [c(1), c(3), c(5)];
}

/**
 * The shader's material table for the pack's names: rgb, then w = glow + 2 * kind (kind 0 own colour, 1 tier colour,
 * 2 status lamp). A name the palette lacks shows magenta, so it is seen at once.
 */
export function meshMaterials(names: string[], palette: Record<string, MeshMaterial>): Float32Array {
  const table = new Float32Array(names.length * 4);
  names.forEach((name, i) => {
    const m = palette[name];
    const kind = !m ? 0 : m.status ? 2 : m.tier ? 1 : 0;
    table.set([...(m?.colour ? linearColour(m.colour) : m ? [1, 1, 1] : [1, 0, 1]), (m?.glow ?? 0) + 2 * kind], i * 4);
  });
  return table;
}
