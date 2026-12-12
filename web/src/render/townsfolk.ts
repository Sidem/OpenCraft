// The people of nearby towns (`TOWN-FOLK`): presentation only. The engine says who stands where in which pose and what
// they wear (`game.visible_townsfolk()`, crates/engine/src/townsfolk/). This pass draws those in view: one instanced
// call for the near ones and one for a coarser figure further off (`townsfolk-mesh.ts`), posed and coloured by
// `townsfolk-shaders.ts`. Owned and drawn by AnimalPass (animals.ts), right after the livestock.

import { createProgram, uniforms } from './gl';
import { uploadHeldLights } from './held-light';
import { boxInFrustum, frustumPlanes } from './mat4';
import { SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';
import type { Sky } from './sky';
import { buildFolkMesh } from './townsfolk-mesh';
import { FRAG, VERT } from './townsfolk-shaders';

/** Floats per person: the four instance vec4s of the shader; `connect` checks the engine's `townsfolk_floats()`. */
const STRIDE = 16;
/** More than the engine's `MAX_SHOWN` ever sends. */
const MAX_PEOPLE = 128;
/** Beyond this many blocks the coarser figure does: its edges are a pixel or two off there. */
const NEAR = 12;

const NAMES = [
  'u_viewProj', 'u_eye', 'u_skyLight', 'u_sunDir', 'u_direct', 'u_fogColor', 'u_fog', 'u_held', 'u_time', ...SUN_UNIFORMS,
] as const;

/** One figure and the people drawn with it this frame. */
interface Figure {
  vao: WebGLVertexArrayObject;
  instances: WebGLBuffer;
  indexCount: number;
  people: Float32Array;
  count: number;
}

export class TownsfolkPass {
  private source: (() => Float32Array) | undefined;
  private readonly prog: WebGLProgram;
  private readonly u;
  private readonly near: Figure;
  private readonly far: Figure;
  /** Everyone near the camera this frame, in view or not. */
  private readonly everyone = new Float32Array(MAX_PEOPLE * STRIDE);
  private readonly planes = new Float32Array(24);
  private count = 0;

  constructor(private readonly gl: WebGL2RenderingContext, linear = false) {
    this.prog = createProgram(gl, VERT, FRAG, linear ? ['LINEAR'] : []);
    this.u = uniforms(gl, this.prog, NAMES);
    this.near = this.figure(false);
    this.far = this.figure(true);
  }

  private figure(far: boolean): Figure {
    const gl = this.gl, mesh = buildFolkMesh(far);
    const vao = gl.createVertexArray()!, instances = gl.createBuffer()!;
    gl.bindVertexArray(vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer()!);
    gl.bufferData(gl.ARRAY_BUFFER, mesh.verts, gl.STATIC_DRAW);
    [3, 3, 4].forEach((size, k) => {
      gl.enableVertexAttribArray(k);
      gl.vertexAttribPointer(k, size, gl.FLOAT, false, 40, k * 12);
    });
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer()!);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
    gl.bindBuffer(gl.ARRAY_BUFFER, instances);
    gl.bufferData(gl.ARRAY_BUFFER, MAX_PEOPLE * STRIDE * 4, gl.DYNAMIC_DRAW);
    for (let k = 0; k < STRIDE / 4; k++) {
      gl.enableVertexAttribArray(3 + k);
      gl.vertexAttribPointer(3 + k, 4, gl.FLOAT, false, STRIDE * 4, k * 16);
      gl.vertexAttribDivisor(3 + k, 1);
    }
    gl.bindVertexArray(null);
    return { vao, instances, indexCount: mesh.indices.length, people: new Float32Array(MAX_PEOPLE * STRIDE), count: 0 };
  }

  /** Takes people from `source`, packed `floats` each (`game.townsfolk_floats()`). */
  connect(source: () => Float32Array, floats: number): void {
    if (floats !== STRIDE) throw new Error(`townsfolk are ${floats} floats, the shader reads ${STRIDE}`);
    this.source = source;
  }

  /** Reads this frame's people; call before views into wasm memory are taken. */
  poll(): void {
    if (!this.source) return;
    const raw = this.source();
    this.count = Math.min(raw.length / STRIDE, MAX_PEOPLE);
    this.everyone.set(raw.subarray(0, this.count * STRIDE));
  }

  /** Sorts the people in view into the two figures. */
  private sort(viewProj: Float32Array, eye: [number, number, number]): void {
    const all = this.everyone;
    frustumPlanes(this.planes, viewProj);
    this.near.count = this.far.count = 0;
    for (let i = 0; i < this.count; i++) {
      const o = i * STRIDE, x = all[o]! - eye[0], y = all[o + 1]! - eye[1], z = all[o + 2]! - eye[2];
      // A metre about the feet holds them lying down too, and two above them a raised hand.
      if (!boxInFrustum(this.planes, x - 1, y - 0.5, z - 1, x + 1, y + 2.2, z + 1)) continue;
      const f = Math.hypot(x, y, z) < NEAR ? this.near : this.far;
      f.people.set(all.subarray(o, o + STRIDE), f.count++ * STRIDE);
    }
  }

  /** Draws everyone in view; returns [drawCalls, triangles]. */
  draw(
    viewProj: Float32Array, eye: [number, number, number], sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] }, nowMs: number,
  ): [number, number] {
    if (this.count === 0) return [0, 0];
    this.sort(viewProj, eye);
    if (this.near.count + this.far.count === 0) return [0, 0];
    const gl = this.gl, u = this.u;
    gl.enable(gl.CULL_FACE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.uniform3f(u.u_eye, ...eye);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform2f(u.u_fog, ...fog.range);
    gl.uniform1f(u.u_time, (nowMs * 0.001) % 3600);
    uploadHeldLights(gl, u.u_held);
    uploadSunLight(gl, u);
    let calls = 0, tris = 0;
    for (const f of [this.near, this.far]) {
      if (f.count === 0) continue;
      gl.bindBuffer(gl.ARRAY_BUFFER, f.instances);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, f.people, 0, f.count * STRIDE);
      gl.bindVertexArray(f.vao);
      gl.drawElementsInstanced(gl.TRIANGLES, f.indexCount, gl.UNSIGNED_SHORT, 0, f.count);
      calls++;
      tris += (f.indexCount / 3) * f.count;
    }
    gl.bindVertexArray(null);
    return [calls, tris];
  }
}
