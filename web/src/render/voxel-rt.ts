// Experimental 3D voxel occupancy tracing pass (GFX-VOXEL): packs a camera-centred 128×64×128 R8 3D texture from
// loaded chunks (`game.voxel_occupancy`) only when the camera steps 16 blocks or a chunk inside the volume changes
// (standing scene does zero work). Traces 4 macro-AO hemisphere rays and a 24-step voxel sun shadow ray at half
// resolution from the opaque depth buffer, blurs bilaterally and multiplies onto opaque geometry.

import { createProgram, uniforms } from './gl';
import { FULL_VERT } from './post-glsl';
import type { Sky } from './sky';

const DEPTH_UNIT = 8;
const AO_UNIT = 9;
const VOXEL_UNIT = 11;
const VOL_XZ = 128;
const VOL_Y = 64;
const SNAP = 16;

interface HalfTarget { tex: WebGLTexture; fbo: WebGLFramebuffer }

export class VoxelTracePass {
  /** Supplies the 128×64×128 R8 occupancy bytes from wasm (`game.voxel_occupancy`). */
  occSource: ((ox: number, oy: number, oz: number) => Uint8Array) | undefined;

  private readonly traceProg;
  private readonly blurProg;
  private readonly applyProg;
  private readonly vao: WebGLVertexArrayObject;
  private readonly invView = new Float32Array(9);
  private occTex: WebGLTexture | null = null;
  private ox = 1e9;
  private oy = 1e9;
  private oz = 1e9;
  private dirty = true;
  private w = 0;
  private h = 0;
  private a: HalfTarget | null = null;
  private b: HalfTarget | null = null;

  constructor(private readonly gl: WebGL2RenderingContext) {
    const prog = <const K extends string>(frag: string, names: readonly K[]) => {
      const p = createProgram(gl, FULL_VERT, frag);
      return { prog: p, u: uniforms(gl, p, names) };
    };
    this.traceProg = prog(TRACE_FRAG, [
      'u_depth', 'u_occ', 'u_proj', 'u_invView', 'u_eyeOff', 'u_sunDir', 'u_params',
    ] as const);
    this.blurProg = prog(BLUR_FRAG, ['u_src', 'u_depth', 'u_proj', 'u_dir'] as const);
    this.applyProg = prog(APPLY_FRAG, ['u_src'] as const);
    this.vao = gl.createVertexArray()!;
  }

  /** Marks the occupancy volume stale when a chunk overlapping it is updated or unloaded. */
  touch(cx: number, cy: number, cz: number): void {
    if (!this.occTex) return;
    const x0 = cx * 32, y0 = cy * 32, z0 = cz * 32;
    if (x0 + 32 > this.ox && x0 < this.ox + VOL_XZ
      && y0 + 32 > this.oy && y0 < this.oy + VOL_Y
      && z0 + 32 > this.oz && z0 < this.oz + VOL_XZ) {
      this.dirty = true;
    }
  }

  /** Refreshes the 3D occupancy texture only when the camera steps 16 blocks or a chunk inside it changed. */
  poll(eye: readonly [number, number, number], enabled: boolean): void {
    if (!enabled || !this.occSource) return;
    const ox = Math.floor(eye[0] / SNAP) * SNAP - (VOL_XZ >> 1);
    const oy = Math.max(0, Math.floor(eye[1] / SNAP) * SNAP - (VOL_Y >> 1));
    const oz = Math.floor(eye[2] / SNAP) * SNAP - (VOL_XZ >> 1);
    if (!this.dirty && this.occTex && ox === this.ox && oy === this.oy && oz === this.oz) return;
    this.ox = ox;
    this.oy = oy;
    this.oz = oz;
    this.dirty = false;
    const bytes = this.occSource(ox, oy, oz);
    if (bytes.length !== VOL_XZ * VOL_Y * VOL_XZ) return;
    const gl = this.gl;
    if (!this.occTex) {
      this.occTex = gl.createTexture()!;
      gl.activeTexture(gl.TEXTURE0 + VOXEL_UNIT);
      gl.bindTexture(gl.TEXTURE_3D, this.occTex);
      gl.texStorage3D(gl.TEXTURE_3D, 1, gl.R8, VOL_XZ, VOL_XZ, VOL_Y);
      gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_3D, gl.TEXTURE_WRAP_R, gl.CLAMP_TO_EDGE);
    } else {
      gl.activeTexture(gl.TEXTURE0 + VOXEL_UNIT);
      gl.bindTexture(gl.TEXTURE_3D, this.occTex);
    }
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texSubImage3D(gl.TEXTURE_3D, 0, 0, 0, 0, VOL_XZ, VOL_XZ, VOL_Y, gl.RED, gl.UNSIGNED_BYTE, bytes);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
    gl.activeTexture(gl.TEXTURE0);
  }

  /** Traces macro voxel AO and contact sun shadows at half resolution and multiplies onto `targetFbo`. */
  apply(depthTex: WebGLTexture, view: Float32Array, proj: Float32Array, eye: readonly [number, number, number],
    sky: Sky, shadowsOn: boolean, w: number, h: number, targetFbo: WebGLFramebuffer): number {
    if (!this.occTex) return 0;
    const gl = this.gl;
    const hw = Math.max(2, w >> 1), hh = Math.max(2, h >> 1);
    if (hw !== this.w || hh !== this.h) {
      this.releaseTargets();
      this.a = this.makeHalf(hw, hh);
      this.b = this.makeHalf(hw, hh);
      this.w = hw;
      this.h = hh;
    }
    const iv = this.invView;
    iv[0] = view[0]; iv[1] = view[4]; iv[2] = view[8];
    iv[3] = view[1]; iv[4] = view[5]; iv[5] = view[9];
    iv[6] = view[2]; iv[7] = view[6]; iv[8] = view[10];
    const p0 = 1 / proj[0], p5 = 1 / proj[5], p10 = proj[10], p14 = proj[14];
    const sunStrength = Math.max(sky.direct[0], sky.direct[1], sky.direct[2]) > 0.04 && sky.lightDir[1] > 0.03
      ? (shadowsOn ? 0.25 : 0.55) : 0;

    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
    gl.depthMask(false);
    gl.bindVertexArray(this.vao);

    gl.activeTexture(gl.TEXTURE0 + DEPTH_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, depthTex);
    gl.activeTexture(gl.TEXTURE0 + VOXEL_UNIT);
    gl.bindTexture(gl.TEXTURE_3D, this.occTex);

    // 1. Half-res voxel DDA trace (4 macro-AO rays + 1 sun contact ray)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.a!.fbo);
    gl.viewport(0, 0, hw, hh);
    gl.useProgram(this.traceProg.prog);
    const tu = this.traceProg.u;
    gl.uniform1i(tu.u_depth, DEPTH_UNIT);
    gl.uniform1i(tu.u_occ, VOXEL_UNIT);
    gl.uniform4f(tu.u_proj, p0, p5, p10, p14);
    gl.uniformMatrix3fv(tu.u_invView, false, iv);
    gl.uniform3f(tu.u_eyeOff, eye[0] - this.ox, eye[1] - this.oy, eye[2] - this.oz);
    gl.uniform3f(tu.u_sunDir, ...sky.lightDir);
    gl.uniform4f(tu.u_params, sunStrength, 1 / w, 1 / h, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 2. Horizontal bilateral blur
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.b!.fbo);
    gl.useProgram(this.blurProg.prog);
    gl.activeTexture(gl.TEXTURE0 + AO_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.a!.tex);
    gl.uniform1i(this.blurProg.u.u_src, AO_UNIT);
    gl.uniform1i(this.blurProg.u.u_depth, DEPTH_UNIT);
    gl.uniform4f(this.blurProg.u.u_proj, p0, p5, p10, p14);
    gl.uniform2f(this.blurProg.u.u_dir, 1 / hw, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 3. Vertical bilateral blur
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.a!.fbo);
    gl.bindTexture(gl.TEXTURE_2D, this.b!.tex);
    gl.uniform2f(this.blurProg.u.u_dir, 0, 1 / hh);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 4. Full-res multiplicative composite onto opaque scene
    gl.bindFramebuffer(gl.FRAMEBUFFER, targetFbo);
    gl.viewport(0, 0, w, h);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.DST_COLOR, gl.ZERO);
    gl.useProgram(this.applyProg.prog);
    gl.bindTexture(gl.TEXTURE_2D, this.a!.tex);
    gl.uniform1i(this.applyProg.u.u_src, AO_UNIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.activeTexture(gl.TEXTURE0);
    gl.disable(gl.BLEND);
    gl.depthMask(true);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.CULL_FACE);
    gl.bindVertexArray(null);
    return 4;
  }

  release(): void {
    this.releaseTargets();
    if (this.occTex) {
      this.gl.deleteTexture(this.occTex);
      this.occTex = null;
    }
    this.dirty = true;
    this.ox = this.oy = this.oz = 1e9;
  }

  private releaseTargets(): void {
    for (const t of [this.a, this.b]) {
      if (!t) continue;
      this.gl.deleteTexture(t.tex);
      this.gl.deleteFramebuffer(t.fbo);
    }
    this.a = this.b = null;
    this.w = this.h = 0;
  }

  private makeHalf(w: number, h: number): HalfTarget {
    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.R8, w, h);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    const fbo = gl.createFramebuffer()!;
    gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return { tex, fbo };
  }
}

const TRACE_FRAG = /* glsl */ `#version 300 es
precision highp float;
precision highp sampler3D;
uniform sampler2D u_depth;
uniform sampler3D u_occ;
uniform vec4 u_proj;
uniform mat3 u_invView;
uniform vec3 u_eyeOff; // eye - volume origin, in voxels
uniform vec3 u_sunDir;
uniform vec4 u_params; // (sunStrength, 1/w, 1/h, 0)
in vec2 v_uv;
out vec4 o_color;

const vec3 VOL = vec3(${VOL_XZ}.0, ${VOL_Y}.0, ${VOL_XZ}.0);
const vec3 INV_VOL = 1.0 / VOL;

float linearZ(vec2 uv) {
  float d = texture(u_depth, uv).r;
  return -u_proj.w / ((d * 2.0 - 1.0) + u_proj.z);
}
vec3 viewPos(vec2 uv, float vz) {
  return vec3((uv * 2.0 - 1.0) * u_proj.xy * (-vz), vz);
}
float occAt(vec3 p) {
  if (any(lessThan(p, vec3(0.0))) || any(greaterThanEqual(p, VOL))) return 0.0;
  // Volume storage is (x, z, y) -> WebGL texImage3D (width=128, height=128, depth=64) or (x, z, y).
  // Packed as x + z*128 + y*128*128 => GL (s=x, t=z, r=y).
  return texture(u_occ, vec3(p.x, p.z, p.y) * vec3(INV_VOL.x, INV_VOL.z, INV_VOL.y)).r;
}
float traceRay(vec3 orig, vec3 dir, int steps, float stepLen) {
  float hit = 0.0;
  for (int i = 1; i <= 24; i++) {
    if (i > steps) break;
    float t = float(i) * stepLen;
    float o = occAt(orig + dir * t);
    if (o > 0.25) {
      float w = o > 0.75 ? 1.0 : 0.45;
      hit = max(hit, w * (1.0 - float(i - 1) / float(steps + 2)));
      if (hit > 0.92) break;
    }
  }
  return hit;
}

void main() {
  float d = texture(u_depth, v_uv).r;
  if (d >= 0.9999) { o_color = vec4(1.0); return; }
  float vz = -u_proj.w / ((d * 2.0 - 1.0) + u_proj.z);
  vec3 vp = viewPos(v_uv, vz);
  vec3 rel = u_invView * vp;
  vec3 p = u_eyeOff + rel;
  vec3 margin = min(p, VOL - p);
  float edge = clamp(min(margin.x, min(margin.y, margin.z)) / 8.0, 0.0, 1.0);
  if (edge <= 0.001) { o_color = vec4(1.0); return; }

  // Min-delta depth normal (halo-free at silhouettes)
  vec2 tx = u_params.yz;
  vec3 vL = viewPos(v_uv - vec2(tx.x, 0.0), linearZ(v_uv - vec2(tx.x, 0.0)));
  vec3 vR = viewPos(v_uv + vec2(tx.x, 0.0), linearZ(v_uv + vec2(tx.x, 0.0)));
  vec3 vD = viewPos(v_uv - vec2(0.0, tx.y), linearZ(v_uv - vec2(0.0, tx.y)));
  vec3 vU = viewPos(v_uv + vec2(0.0, tx.y), linearZ(v_uv + vec2(0.0, tx.y)));
  vec3 dx = abs(vR.z - vz) < abs(vL.z - vz) ? (vR - vp) : (vp - vL);
  vec3 dy = abs(vU.z - vz) < abs(vD.z - vz) ? (vU - vp) : (vp - vD);
  vec3 n = normalize(u_invView * normalize(cross(dx, dy)));
  vec3 orig = p + n * 0.55;

  // Orthonormal tangent basis + interleaved gradient rotation
  vec3 up = abs(n.y) < 0.95 ? vec3(0.0, 1.0, 0.0) : vec3(1.0, 0.0, 0.0);
  vec3 t1 = normalize(cross(up, n)), t2 = cross(n, t1);
  float ang = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) * 6.2831853;
  float ao = 0.0;
  for (int i = 0; i < 4; i++) {
    float a = ang + float(i) * 1.5707963;
    vec3 rd = normalize(n * 0.65 + (t1 * cos(a) + t2 * sin(a)) * 0.76);
    ao += traceRay(orig, rd, 8, 1.25);
  }
  ao = (ao * 0.25) * 0.42;

  float sh = 0.0;
  if (u_params.x > 0.01 && dot(n, u_sunDir) > 0.05) {
    sh = traceRay(orig + u_sunDir * 0.3, u_sunDir, 22, 1.0) * u_params.x;
  }
  float shade = mix(1.0, clamp((1.0 - ao) * (1.0 - sh), 0.35, 1.0), edge);
  o_color = vec4(shade, 0.0, 0.0, 1.0);
}
`;

const BLUR_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform sampler2D u_depth;
uniform vec4 u_proj;
uniform vec2 u_dir;
in vec2 v_uv;
out vec4 o_color;
float linZ(vec2 uv) {
  float d = texture(u_depth, uv).r;
  return d >= 0.9999 ? 200.0 : u_proj.w / ((d * 2.0 - 1.0) + u_proj.z);
}
void main() {
  float z0 = linZ(v_uv);
  float sum = texture(u_src, v_uv).r * 0.32, wSum = 0.32;
  const float W[4] = float[4](0.22, 0.12, 0.22, 0.12);
  const float O[4] = float[4](-1.5, -3.0, 1.5, 3.0);
  for (int i = 0; i < 4; i++) {
    vec2 uv = clamp(v_uv + u_dir * O[i], vec2(0.001), vec2(0.999));
    float dz = abs(linZ(uv) - z0) / max(z0 * 0.08, 0.4);
    float w = W[i] * exp(-dz * dz * 2.0);
    sum += texture(u_src, uv).r * w;
    wSum += w;
  }
  o_color = vec4(sum / wSum, 0.0, 0.0, 1.0);
}
`;

const APPLY_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_src;
in vec2 v_uv;
out vec4 o_color;
void main() {
  float v = texture(u_src, v_uv).r;
  o_color = vec4(v, v, v, 1.0);
}
`;
