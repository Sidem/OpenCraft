// Rigid authored instance batches: cached static chunks and a small dynamic mesh ring. The geometry comes from the
// binary mesh pack (mesh-pack.ts), fetched once beside the other art instead of riding in the JS bundle; a chunk that
// arrives before it keeps its records and gets its batches on the first draw after the pack has loaded. Vertices name a
// material; colours, glow, tier colours and status lamps come from art/mesh-palette.json and the tier-colour setting
// (`setMeshTierColours`) through a small uniform table (box-glsl.ts), uploaded to each program that draws meshes.
import { boxInFrustum } from './mat4';
import {
  GPU_VERTEX, linearColour, MESH_MATERIALS, meshMaterials, readMeshPack, STATUS_STATES, type MeshMaterial,
} from './mesh-pack';
import palette from '../art/mesh-palette.json';

const PACK_URL = new URL('../art/hybrid-meshes.bin', import.meta.url).href;

// Status lamp colours (rgb, then 1 lit or 0 off) and the current tier colours, shared by every HybridMeshes.
const statusTable = new Float32Array(
  STATUS_STATES.flatMap((s) => [...linearColour(palette.status[s]), s === 'off' ? 0 : 1]),
);
let tierTable: Float32Array = new Float32Array(8 * 3);
let tierVersion = 0;

/** The machines' tier colours (0xRRGGBB, Mk1 first) as the tier-colour setting shows them (`render/tier-wire.ts`). */
export function setMeshTierColours(colours: readonly number[]): void {
  tierTable = new Float32Array(8 * 3);
  colours.slice(0, 8).forEach((c, i) => tierTable.set(linearColour('#' + c.toString(16).padStart(6, '0')), i * 3));
  tierVersion++;
}

type Location = WebGLUniformLocation | null;
interface MaterialUniforms { mat: Location; tier: Location; status: Location; sent: string }

// Authored geometry shares the engine's packed box transform, light and chunk lifetime.
// Word 6 bit 30 marks a mesh, bits 20..29 its ID (box_pack/mod.rs).
type Uniforms = { u_mesh: WebGLUniformLocation | null; u_round: WebGLUniformLocation | null; u_offset: WebGLUniformLocation | null };
type Vec3 = readonly [number, number, number];
interface Batch { vao: WebGLVertexArrayObject; instances: WebGLBuffer; count: number; verts: number }
interface Geometry { buffer: WebGLBuffer; index: WebGLBuffer; verts: number; slots: Batch[]; next: number }
interface Chunk { origin: Vec3; bounds: number[]; batches: Batch[]; pending: Map<number, Uint32Array> | null }

export class HybridMeshes {
  private readonly models = new Map<number, Geometry>();
  private readonly chunks = new Map<number, Chunk>();
  private loaded = false;
  private materials: Float32Array = new Float32Array(0);
  private readonly programs = new Map<WebGLProgram, MaterialUniforms>();

  constructor(private readonly gl: WebGL2RenderingContext, private readonly stride: number) {
    fetch(PACK_URL)
      .then((response) => {
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        return response.arrayBuffer();
      })
      .then((buffer) => this.load(buffer))
      .catch((error) => console.error('Sculta mesh pack failed to load', error));
  }

  private load(buffer: ArrayBuffer): void {
    const gl = this.gl;
    const pack = readMeshPack(buffer);
    if (pack.materials.length > MESH_MATERIALS) {
      console.error(`mesh pack: ${pack.materials.length} materials, the shader holds ${MESH_MATERIALS}`);
    }
    const named = palette.materials as Record<string, MeshMaterial>;
    this.materials = meshMaterials(pack.materials.slice(0, MESH_MATERIALS), named);
    for (const mesh of pack.meshes) {
      const vertices = gl.createBuffer()!;
      gl.bindBuffer(gl.ARRAY_BUFFER, vertices);
      gl.bufferData(gl.ARRAY_BUFFER, mesh.vertices, gl.STATIC_DRAW);
      const index = gl.createBuffer()!;
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, index);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
      this.models.set(mesh.id, { buffer: vertices, index, verts: mesh.indices.length, slots: [], next: 0 });
    }
    this.loaded = true;
  }

  /** Sends the material, tier and status tables to the program in use when it lacks the current ones. */
  private bindMaterials(): void {
    const gl = this.gl, prog = gl.getParameter(gl.CURRENT_PROGRAM) as WebGLProgram | null;
    if (!prog) return;
    let u = this.programs.get(prog);
    if (!u) {
      const at = (name: string) => gl.getUniformLocation(prog, name);
      u = { mat: at('u_meshMat'), tier: at('u_meshTier'), status: at('u_meshStatus'), sent: '' };
      this.programs.set(prog, u);
    }
    const now = this.materials.length + ':' + tierVersion;
    if (u.sent === now || !this.materials.length) return;
    gl.uniform4fv(u.mat, this.materials);
    gl.uniform3fv(u.tier, tierTable);
    gl.uniform4fv(u.status, statusTable);
    u.sent = now;
  }

  /** Builds a chunk's batches once the pack is in; records of ids the pack lacks are dropped. */
  private adopt(chunk: Chunk): void {
    if (!this.loaded || !chunk.pending) return;
    for (const [id, words] of chunk.pending) {
      const mesh = this.models.get(id);
      if (!mesh) continue;
      const batch = this.batch(mesh);
      this.upload(batch, words, this.gl.STATIC_DRAW);
      chunk.batches.push(batch);
    }
    chunk.pending = null;
  }

  private batch(mesh: Geometry): Batch {
    const gl = this.gl;
    const vao = gl.createVertexArray()!, instances = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.index);
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffer);
    for (const [loc, count, type, normalized, offset] of [
      [0, 4, gl.SHORT, true, 0], [4, 3, gl.SHORT, true, 8], [5, 1, gl.UNSIGNED_BYTE, false, 14],
    ] as const) {
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, count, type, normalized, GPU_VERTEX, offset);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, instances);
    const stride = this.stride * 4;
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, stride, 0);
    gl.vertexAttribIPointer(2, 4, gl.UNSIGNED_INT, stride, 12);
    gl.vertexAttribIPointer(3, 1, gl.UNSIGNED_INT, stride, 28);
    for (const loc of [1, 2, 3]) {
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribDivisor(loc, 1);
    }
    gl.bindVertexArray(null);
    return { vao, instances, count: 0, verts: mesh.verts };
  }

  /** Copy packed words bit-for-bit: converting the bitfield words through arithmetic can canonicalize NaNs. */
  private group(records: Float32Array, count: number): Map<number, Uint32Array> {
    const words = new Uint32Array(records.buffer, records.byteOffset, count * this.stride);
    const ids = new Map<number, number[]>();
    for (let i = 0; i < words.length; i += this.stride) {
      const w = words[i + 6];
      if (!(w & 0x40000000)) continue;
      const id = (w >>> 20) & 1023;
      let offsets = ids.get(id);
      if (!offsets) ids.set(id, offsets = []);
      offsets.push(i);
    }
    const result = new Map<number, Uint32Array>();
    for (const [id, offsets] of ids) {
      const data = new Uint32Array(offsets.length * this.stride);
      offsets.forEach((i, j) => data.set(words.subarray(i, i + this.stride), j * this.stride));
      result.set(id, data);
    }
    return result;
  }

  private upload(batch: Batch, words: Uint32Array, usage: number): void {
    this.gl.bindBuffer(this.gl.ARRAY_BUFFER, batch.instances);
    this.gl.bufferData(this.gl.ARRAY_BUFFER, words, usage);
    batch.count = words.length / this.stride;
  }

  upsert(key: number, origin: Vec3, bounds: ArrayLike<number>, records: Float32Array, count: number): void {
    this.remove(key);
    const pending = this.group(records, count);
    if (!pending.size) return;
    const chunk: Chunk = { origin, bounds: Array.from(bounds), batches: [], pending };
    this.adopt(chunk);
    this.chunks.set(key, chunk);
  }

  remove(key: number): void {
    const chunk = this.chunks.get(key);
    if (!chunk) return;
    for (const batch of chunk.batches) {
      this.gl.deleteBuffer(batch.instances);
      this.gl.deleteVertexArray(batch.vao);
    }
    this.chunks.delete(key);
  }

  private drawBatch(batch: Batch): void {
    const gl = this.gl;
    gl.bindVertexArray(batch.vao);
    gl.drawElementsInstanced(gl.TRIANGLES, batch.verts, gl.UNSIGNED_SHORT, 0, batch.count);
  }

  drawStatic(planes: Float32Array, eye: Vec3, u: Uniforms): number {
    const gl = this.gl;
    gl.uniform1i(u.u_mesh, 1);
    gl.uniform1i(u.u_round, 0);
    this.bindMaterials();
    let calls = 0;
    for (const chunk of this.chunks.values()) {
      if (chunk.pending) this.adopt(chunk);
      const {origin, bounds: b, batches} = chunk;
      const x = origin[0] - eye[0], y = origin[1] - eye[1], z = origin[2] - eye[2];
      if (!boxInFrustum(planes,x+b[0],y+b[1],z+b[2],x+b[3],y+b[4],z+b[5])) continue;
      gl.uniform3f(u.u_offset,x,y,z);
      for (const batch of batches) { this.drawBatch(batch); calls++; }
    }
    gl.uniform1i(u.u_mesh, 0);
    gl.bindVertexArray(null);
    return calls;
  }

  drawDynamic(records: Float32Array, count: number, u: Uniforms): number {
    const gl = this.gl;
    const groups = this.group(records, count);
    if (!groups.size) return 0;
    gl.uniform1i(u.u_mesh, 1);
    gl.uniform1i(u.u_round, 0);
    this.bindMaterials();
    gl.uniform3f(u.u_offset, 0, 0, 0);
    for (const [id, words] of groups) {
      const mesh = this.models.get(id);
      if (!mesh) continue;
      if (mesh.slots.length < 4) mesh.slots.push(this.batch(mesh));
      const batch = mesh.slots[mesh.next % mesh.slots.length];
      mesh.next = (mesh.next + 1) % 4;
      this.upload(batch, words, gl.STREAM_DRAW);
      this.drawBatch(batch);
    }
    gl.uniform1i(u.u_mesh, 0);
    gl.bindVertexArray(null);
    return groups.size;
  }
}

