// The chunk meshes on the GPU: one vertex buffer each (cubes, then their light bytes) plus the round trunks and leaf cards
// beside it (shaped.ts), all sharing one quad index buffer. `cull` picks the chunks a set of frustum planes can see, sorted
// front to back; the main view and the shadow cascades (shadows.ts) both use it. Meshes are uploaded from wasm memory as
// they arrive and never kept as views. To add a per-chunk list: a count in `ChunkMesh` and its slice in `upsert`.

import { boxInFrustum } from './mat4';
import { deleteShaped, uploadShaped, type ShapedPart } from './shaped';

export const CHUNK = 32;

export interface ChunkMesh {
  x: number;
  y: number;
  z: number;
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  capacity: number;
  opaque: number;
  cutout: number;
  liquid: number;
  translucent: number;
  shaped: ShapedPart | null;
  dist: number;
  /** Hysteresis flag for GFX-LEAF near/far canopy selection (terrain.ts). */
  farLeaves: boolean;
}

export const chunkKey = (x: number, y: number, z: number) => ((x + 1048576) * 2097152 + (z + 1048576)) * 16 + y;

export class ChunkMeshes {
  readonly all = new Map<number, ChunkMesh>();
  readonly quadIndex: WebGLBuffer;
  private quadCapacity = 0;
  private seasonMask: Uint32Array | undefined;

  constructor(private readonly gl: WebGL2RenderingContext) {
    this.quadIndex = gl.createBuffer()!;
    this.ensureQuadCapacity(1 << 15);
  }

  /** Stores the 2-bit seasonal layer role mask so `uploadShaped` partitions tufts and flowers cleanly. */
  setSeasonMask(mask: Uint32Array): void {
    this.seasonMask = mask;
  }

  /**
   * Creates or replaces a chunk mesh. `verts` may be a view into wasm memory; it is consumed immediately. It holds the
   * packed vertices, then one [light, paint] byte pair per vertex (`mesher.rs`), read as attribute 1. Quads come opaque,
   * then cutout, then liquid, then translucent. `shaped` (also a view) is the round trunks and leaf cards (shaped.ts);
   * `shapedFar` holds the far-LOD leaf cards (`mesher/foliage.rs`).
   */
  upsert(x: number, y: number, z: number, verts: Uint32Array, opaque: number, cutout: number, liquid: number,
    translucent: number, shaped: Uint32Array, shapedOpaque: number, shapedCutout: number, shapedTranslucent: number,
    shapedFar?: Uint32Array): void {
    const key = chunkKey(x, y, z);
    let mesh = this.all.get(key);
    const total = opaque + cutout + liquid + translucent;
    const farQuads = shapedFar ? (shapedFar.length / 12) | 0 : 0;
    const shapedTotal = shapedOpaque + shapedCutout + shapedTranslucent + farQuads;
    if (total + shapedTotal === 0) {
      if (mesh) this.delete(key, mesh);
      return;
    }
    const gl = this.gl;
    this.ensureQuadCapacity(Math.max(total, shapedTotal));
    if (!mesh) {
      const vao = gl.createVertexArray()!;
      const vbo = gl.createBuffer()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribIPointer(0, 1, gl.UNSIGNED_INT, 4, 0);
      gl.enableVertexAttribArray(1);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quadIndex);
      gl.bindVertexArray(null);
      mesh = { x, y, z, vao, vbo, capacity: 0, opaque: 0, cutout: 0, liquid: 0, translucent: 0, shaped: null, dist: 0, farLeaves: false };
      this.all.set(key, mesh);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbo);
    gl.bindVertexArray(mesh.vao);
    gl.vertexAttribIPointer(1, 2, gl.UNSIGNED_BYTE, 2, total * 16); // [light, paint] bytes follow the vertices
    gl.bindVertexArray(null);
    if (verts.byteLength > mesh.capacity) {
      gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STATIC_DRAW);
      mesh.capacity = verts.byteLength;
    } else {
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, verts);
    }
    mesh.opaque = opaque; mesh.cutout = cutout; mesh.liquid = liquid; mesh.translucent = translucent;
    mesh.shaped = uploadShaped(gl, mesh.shaped, this.quadIndex, shaped, shapedOpaque, shapedCutout, shapedTranslucent, shapedFar, this.seasonMask);
  }

  remove(x: number, y: number, z: number): void {
    const key = chunkKey(x, y, z), mesh = this.all.get(key);
    if (mesh) this.delete(key, mesh);
  }

  /** Fills `out` with the meshes inside `planes` (camera-relative to `eye`), nearest first. */
  cull(out: ChunkMesh[], planes: Float32Array, eye: readonly [number, number, number]): ChunkMesh[] {
    const [ex, ey, ez] = eye;
    out.length = 0;
    for (const m of this.all.values()) {
      const ox = m.x * CHUNK - ex, oy = m.y * CHUNK - ey, oz = m.z * CHUNK - ez;
      if (!boxInFrustum(planes, ox, oy, oz, ox + CHUNK, oy + CHUNK, oz + CHUNK)) continue;
      const cx = ox + 16, cy = oy + 16, cz = oz + 16;
      m.dist = cx * cx + cy * cy + cz * cz;
      out.push(m);
    }
    return out.sort((a, b) => a.dist - b.dist);
  }

  /** One shared index buffer (0,1,2, 0,2,3 per quad) serves every chunk. */
  ensureQuadCapacity(quads: number): void {
    if (quads <= this.quadCapacity) return;
    let cap = Math.max(this.quadCapacity, 1024);
    while (cap < quads) cap *= 2;
    const idx = new Uint32Array(cap * 6);
    for (let q = 0, i = 0; q < cap; q++) {
      const v = q * 4;
      idx[i++] = v; idx[i++] = v + 1; idx[i++] = v + 2;
      idx[i++] = v; idx[i++] = v + 2; idx[i++] = v + 3;
    }
    const gl = this.gl;
    // Rebinding the same buffer object keeps every chunk VAO's element binding valid.
    gl.bindVertexArray(null);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quadIndex);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    this.quadCapacity = cap;
  }

  private delete(key: number, mesh: ChunkMesh): void {
    this.gl.deleteVertexArray(mesh.vao);
    this.gl.deleteBuffer(mesh.vbo);
    if (mesh.shaped) deleteShaped(this.gl, mesh.shaped);
    this.all.delete(key);
  }
}
