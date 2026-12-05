// The chunk meshes on the GPU: cube chunks and shaped chunks sub-allocate quad slots from shared 256K-quad GPU pools
// (`quad-pool.ts`), all sharing one fixed quad index buffer so chunk passes and shadow cascades can draw in batched
// `WEBGL_multi_draw` calls (GFX-DRAW). `cull` picks visible chunks sorted front to back; the main view and shadow
// cascades both use it. Meshes are uploaded from wasm memory as they arrive and never kept as views.

import { boxInFrustum } from './mat4';
import { CubePool, PAGE_QUADS, ShapedPool, type QuadSlot } from './quad-pool';
import { deleteShaped, uploadShaped, type ShapedPart } from './shaped';

export const CHUNK = 32;

export interface ChunkMesh {
  x: number;
  y: number;
  z: number;
  vao: WebGLVertexArrayObject | null;
  cubeSlot: QuadSlot | null;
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
  readonly cubePool: CubePool;
  readonly shapedPool: ShapedPool;
  private quadCapacity = 0;
  private seasonMask: Uint32Array | undefined;

  constructor(private readonly gl: WebGL2RenderingContext) {
    this.quadIndex = gl.createBuffer()!;
    this.ensureQuadCapacity(PAGE_QUADS);
    this.cubePool = new CubePool(gl, this.quadIndex);
    this.shapedPool = new ShapedPool(gl, this.quadIndex);
  }

  /** Stores the 2-bit seasonal layer role mask so `uploadShaped` partitions tufts and flowers cleanly. */
  setSeasonMask(mask: Uint32Array): void {
    this.seasonMask = mask;
  }

  /**
   * Creates or replaces a chunk mesh. `verts` and `shaped` may be views into wasm memory; they are consumed immediately.
   * Quads come opaque, then cutout, then liquid, then translucent. `shapedFar` holds the far-LOD leaf cards.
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
    if (!mesh) {
      mesh = { x, y, z, vao: null, cubeSlot: null, opaque: 0, cutout: 0, liquid: 0, translucent: 0, shaped: null, dist: 0, farLeaves: false };
      this.all.set(key, mesh);
    }
    if (total === 0) {
      if (mesh.cubeSlot) { this.cubePool.free(mesh.cubeSlot); mesh.cubeSlot = null; mesh.vao = null; }
    } else {
      if (!mesh.cubeSlot || total > mesh.cubeSlot.cap) {
        if (mesh.cubeSlot) this.cubePool.free(mesh.cubeSlot);
        mesh.cubeSlot = this.cubePool.alloc(total);
        mesh.vao = this.cubePool.pages[mesh.cubeSlot.page].vao;
      }
      this.cubePool.upload(mesh.cubeSlot, verts, total);
    }
    mesh.opaque = opaque; mesh.cutout = cutout; mesh.liquid = liquid; mesh.translucent = translucent;
    mesh.shaped = uploadShaped(gl, mesh.shaped, this.quadIndex, shaped, shapedOpaque, shapedCutout, shapedTranslucent, shapedFar, this.seasonMask, this.shapedPool);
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

  /** One shared index buffer (0,1,2, 0,2,3 per quad) serves every chunk page and falling tree. */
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
    gl.bindVertexArray(null);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quadIndex);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    this.quadCapacity = cap;
  }

  private delete(key: number, mesh: ChunkMesh): void {
    if (mesh.cubeSlot) this.cubePool.free(mesh.cubeSlot);
    if (mesh.shaped) deleteShaped(this.gl, mesh.shaped, this.shapedPool);
    this.all.delete(key);
  }
}
