// Distant coarse terrain past the loaded render distance (GFX-FAR), so mountain ranges show on the horizon.
// Rebuilds only when the camera crosses a 64-block snap boundary or the render distance changes (zero work when standing).
// Drawn in one call after loaded opaque chunks and before the sky, sharing the extended aerial horizon fog.

import { createProgram, uniforms } from './gl';
import { FOG } from './shaders';
import type { Sky } from './sky';

const SNAP = 64;
const FLOATS_PER_VERT = 9; // x, y, z, nx, ny, nz, r, g, b

export class FarTerrainPass {
  /** Supplies coarse world-space distant terrain triangles from wasm (`game.far_terrain_mesh`). */
  meshSource: ((cx: number, cz: number, innerBlocks: number) => Float32Array) | undefined;

  private readonly prog: WebGLProgram;
  private readonly u;
  private readonly vao: WebGLVertexArrayObject;
  private readonly vbo: WebGLBuffer;
  private vertCount = 0;
  private snapX = 1e9;
  private snapZ = 1e9;
  private builtRadius = -1;

  constructor(private readonly gl: WebGL2RenderingContext, linear = false) {
    this.prog = createProgram(gl, VERT, FRAG, linear ? ['LINEAR'] : []);
    this.u = uniforms(gl, this.prog, [
      'u_viewProj', 'u_eye', 'u_skyLight', 'u_sunDir', 'u_direct', 'u_fogColor', 'u_fog',
    ] as const);
    this.vao = gl.createVertexArray()!;
    this.vbo = gl.createBuffer()!;
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    const stride = FLOATS_PER_VERT * 4;
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, stride, 0);
    gl.enableVertexAttribArray(1);
    gl.vertexAttribPointer(1, 3, gl.FLOAT, false, stride, 12);
    gl.enableVertexAttribArray(2);
    gl.vertexAttribPointer(2, 3, gl.FLOAT, false, stride, 24);
    gl.bindVertexArray(null);
  }

  /** Rebuilds the coarse ring only when the player crosses a 64-block snap step (standing scene does nothing). */
  poll(eye: readonly [number, number, number], viewRadius: number, enabled: boolean): void {
    if (!enabled || !this.meshSource) return;
    const sx = Math.round(eye[0] / SNAP) * SNAP;
    const sz = Math.round(eye[2] / SNAP) * SNAP;
    if (sx === this.snapX && sz === this.snapZ && viewRadius === this.builtRadius) return;
    this.snapX = sx;
    this.snapZ = sz;
    this.builtRadius = viewRadius;
    const data = this.meshSource(sx, sz, Math.max(64, (viewRadius - 0.15) * 32));
    this.vertCount = Math.floor(data.length / FLOATS_PER_VERT);
    const gl = this.gl;
    gl.bindBuffer(gl.ARRAY_BUFFER, this.vbo);
    gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW);
  }

  /** Draws the coarse distant terrain ring in 1 draw call; returns 0 or 1. */
  draw(viewProj: Float32Array, eye: readonly [number, number, number], sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] }): number {
    if (this.vertCount === 0) return 0;
    const gl = this.gl, u = this.u;
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.uniform3f(u.u_eye, eye[0], eye[1], eye[2]);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform2f(u.u_fog, ...fog.range);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(2, 4);
    gl.bindVertexArray(this.vao);
    gl.drawArrays(gl.TRIANGLES, 0, this.vertCount);
    gl.bindVertexArray(null);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    return 1;
  }

  release(): void {
    if (this.vertCount === 0) return;
    this.gl.bindBuffer(this.gl.ARRAY_BUFFER, this.vbo);
    this.gl.bufferData(this.gl.ARRAY_BUFFER, 0, this.gl.STATIC_DRAW);
    this.vertCount = 0;
    this.snapX = 1e9;
    this.snapZ = 1e9;
  }
}

const VERT = /* glsl */ `#version 300 es
precision highp float;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec3 a_col;
uniform mat4 u_viewProj;
uniform vec3 u_eye;
uniform vec3 u_skyLight;
uniform vec3 u_sunDir;
uniform vec3 u_direct;
out vec3 v_col;
out vec3 v_rel;
void main() {
  vec3 rel = a_pos - u_eye;
  vec3 albedo = a_col;
#ifdef LINEAR
  albedo = pow(max(albedo, 0.0), vec3(2.2));
  float ndl = max(dot(a_norm, u_sunDir), 0.0);
  vec3 light = u_skyLight * (0.36 + 0.16 * a_norm.y) + u_direct * (ndl * 0.95);
#else
  float ndl = max(dot(a_norm, u_sunDir), 0.0);
  vec3 light = u_skyLight * (0.56 + 0.16 * a_norm.y) + u_direct * (ndl * 0.52);
#endif
  v_col = albedo * light;
  v_rel = rel;
  gl_Position = u_viewProj * vec4(rel, 1.0);
}
`;

const FRAG = /* glsl */ `#version 300 es
precision highp float;
${FOG}
in vec3 v_col;
in vec3 v_rel;
out vec4 o_color;
void main() {
  // Subtle aerial blue-haze lift on far mountain silhouettes before merging into horizon fog.
  float dist = length(v_rel);
  float haze = smoothstep(260.0, 1120.0, dist);
  vec3 c = mix(v_col, u_fogColor, haze * 0.88);
  o_color = vec4(applyFog(c, v_rel), 1.0);
}
`;
