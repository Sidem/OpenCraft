// Skinned 22-bone player avatar & first-person POV arm pass (`renderer.ts`): builds the unified sculpted character
// mesh once (`avatar-body.ts`, `avatar-head.ts`, `avatar-hand.ts`) and draws each visible co-op player, third-person
// body, or first-person POV arm from `game.avatar_ptr()` (`crates/engine/src/avatars/skeleton.rs`) with BotW-style
// cel/rim shading (`avatar-shaders.ts`).

import { buildAvatarBody } from './avatar-body';
import { makeSkinBuilder, VERT_FLOATS } from './avatar-geo';
import { buildAvatarHands } from './avatar-hand';
import { buildAvatarHead } from './avatar-head';
import { AVATAR_FRAG, AVATAR_VERT } from './avatar-shaders';
import { createProgram, uniforms } from './gl';
import { uploadHeldLights } from './held-light';
import { SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';
import type { Sky } from './sky';

/** 22 bones × 12 floats + 8 metadata floats; checked against `game.avatar_floats()`. */
export const AVATAR_STRIDE = 22 * 12 + 8;

const NAMES = [
  'u_viewProj', 'u_bones', 'u_meta', 'u_skyLight', 'u_sunDir', 'u_direct',
  'u_fogColor', 'u_fog', 'u_held', ...SUN_UNIFORMS,
] as const;

export interface AvatarMeshData {
  verts: Float32Array;
  indices: Uint16Array;
}

/** Builds the complete sculpted hero character mesh (body, tunic, boots, head, hair ribbons, and articulated hands). */
export function buildAvatarMesh(): AvatarMeshData {
  const b = makeSkinBuilder();
  buildAvatarBody(b);
  buildAvatarHead(b);
  buildAvatarHands(b);
  return { verts: new Float32Array(b.v), indices: new Uint16Array(b.idx) };
}

export class AvatarPass {
  private readonly prog: WebGLProgram;
  private readonly u;
  private readonly vao: WebGLVertexArrayObject;
  private readonly indexCount: number;
  private readonly bonesBuf = new Float32Array(22 * 12);
  private readonly metaBuf = new Float32Array(8);

  constructor(private readonly gl: WebGL2RenderingContext, linear = false) {
    this.prog = createProgram(gl, AVATAR_VERT, AVATAR_FRAG, linear ? ['LINEAR'] : []);
    this.u = uniforms(gl, this.prog, NAMES);
    const mesh = buildAvatarMesh();
    this.indexCount = mesh.indices.length;
    this.vao = gl.createVertexArray()!;
    gl.bindVertexArray(this.vao);
    const vbo = gl.createBuffer()!;
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, mesh.verts, gl.STATIC_DRAW);
    const stride = VERT_FLOATS * 4;
    const layout: readonly (readonly [number, number])[] = [
      [3, 0], [3, 12], [4, 24], [4, 40], [4, 56], [4, 72],
    ];
    layout.forEach(([size, offset], loc) => {
      gl.enableVertexAttribArray(loc);
      gl.vertexAttribPointer(loc, size, gl.FLOAT, false, stride, offset);
    });
    const ibo = gl.createBuffer()!;
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ibo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, mesh.indices, gl.STATIC_DRAW);
    gl.bindVertexArray(null);
  }

  /** Draws `count` skinned avatars (3rd-person bodies + 1st-person POV arms) from `records`; returns draw calls. */
  draw(
    viewProj: Float32Array, sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] },
    records: Float32Array, count: number,
  ): number {
    if (count <= 0) return 0;
    const gl = this.gl, u = this.u;
    gl.enable(gl.CULL_FACE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform2f(u.u_fog, ...fog.range);
    uploadHeldLights(gl, u.u_held);
    uploadSunLight(gl, u);
    gl.bindVertexArray(this.vao);

    for (let i = 0; i < count; i++) {
      const base = i * AVATAR_STRIDE;
      this.bonesBuf.set(records.subarray(base, base + 264));
      this.metaBuf.set(records.subarray(base + 264, base + AVATAR_STRIDE));
      gl.uniform4fv(u.u_bones, this.bonesBuf);
      gl.uniform4fv(u.u_meta, this.metaBuf);
      gl.drawElements(gl.TRIANGLES, this.indexCount, gl.UNSIGNED_SHORT, 0);
    }
    gl.bindVertexArray(null);
    return count;
  }
}
