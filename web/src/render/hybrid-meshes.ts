// Rigid authored instance batches: cached static chunks and a small dynamic mesh ring.
import { boxInFrustum } from './mat4';
import assets from '../art/hybrid-meshes.json';

// Authored geometry shares the engine's packed box transform, light and chunk lifetime.
// Word 6 bit 30 marks a mesh, bits 20..29 its ID (box_pack/mod.rs).
type Uniforms = { u_mesh: WebGLUniformLocation | null; u_round: WebGLUniformLocation | null; u_offset: WebGLUniformLocation | null };
type Vec3 = readonly [number, number, number];
interface Batch { vao: WebGLVertexArrayObject; instances: WebGLBuffer; count: number; verts: number }
interface Geometry { buffer: WebGLBuffer; index: WebGLBuffer; verts: number; slots: Batch[]; next: number }
interface Chunk { origin: Vec3; bounds: number[]; batches: Batch[] }

export class HybridMeshes {
  private readonly models = new Map<number, Geometry>();
  private readonly chunks = new Map<number, Chunk>();

  constructor(private readonly gl: WebGL2RenderingContext, private readonly stride: number) {
    for (const asset of assets) {
      const buffer = gl.createBuffer()!;
      gl.bindBuffer(gl.ARRAY_BUFFER, buffer);
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(asset.vertices), gl.STATIC_DRAW);
      const index = gl.createBuffer()!;
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, index);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, new Uint16Array(asset.indices), gl.STATIC_DRAW);
      this.models.set(asset.id, { buffer, index, verts: asset.indices.length, slots: [], next: 0 });
    }
  }

  private batch(mesh: Geometry): Batch {
    const gl = this.gl;
    const vao = gl.createVertexArray()!, instances = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, mesh.index);
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.buffer);
    for (const [loc, count, offset] of [[0, 4, 0], [4, 3, 16], [5, 3, 28]]) {
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, count, gl.FLOAT, false, 40, offset);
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
      if (!this.models.has(id)) continue;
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
    const batches: Batch[] = [];
    for (const [id, words] of this.group(records, count)) {
      const batch = this.batch(this.models.get(id)!);
      this.upload(batch, words, this.gl.STATIC_DRAW);
      batches.push(batch);
    }
    if (batches.length) this.chunks.set(key, { origin, bounds: Array.from(bounds), batches });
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
    let calls = 0;
    for (const {origin, bounds: b, batches} of this.chunks.values()) {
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
    gl.uniform3f(u.u_offset, 0, 0, 0);
    for (const [id, words] of groups) {
      const mesh = this.models.get(id)!;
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

