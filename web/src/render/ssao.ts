// Half-resolution screen-space ambient occlusion from the opaque depth buffer (GFX-SSAO). Grounds instanced machines,
// belts, items and block creases that have no baked voxel AO. Three passes: 10-tap hemisphere AO at half resolution
// (rotated by interleaved gradient noise, using min-delta depth normals to avoid edge halos), horizontal depth-aware
// bilateral blur, and vertical blur composited multiplicatively onto the opaque scene before sky/water/glow.

import { createProgram, uniforms } from './gl';
import { FULL_VERT } from './post-glsl';

const DEPTH_UNIT = 8;
const AO_UNIT = 9;

interface HalfTarget { tex: WebGLTexture; fbo: WebGLFramebuffer }

export class SsaoPass {
  private readonly aoProg;
  private readonly blurProg;
  private readonly applyProg;
  private readonly vao: WebGLVertexArrayObject;
  private w = 0;
  private h = 0;
  private a: HalfTarget | null = null;
  private b: HalfTarget | null = null;

  constructor(private readonly gl: WebGL2RenderingContext) {
    const prog = (frag: string, defines: string[], names: readonly string[]) => {
      const p = createProgram(gl, FULL_VERT, frag, defines);
      return { prog: p, u: uniforms(gl, p, names) };
    };
    this.aoProg = prog(AO_FRAG, [], ['u_depth', 'u_proj', 'u_texel']);
    this.blurProg = prog(BLUR_FRAG, [], ['u_src', 'u_depth', 'u_proj', 'u_dir']);
    this.applyProg = prog(APPLY_FRAG, [], ['u_src']);
    this.vao = gl.createVertexArray()!;
  }

  /** Computes half-res AO from `depthTex` and multiplies it onto `targetFbo` (`w` × `h`). Returns draw calls (4). */
  apply(depthTex: WebGLTexture, proj: Float32Array, w: number, h: number, targetFbo: WebGLFramebuffer): number {
    const gl = this.gl;
    const hw = Math.max(2, w >> 1), hh = Math.max(2, h >> 1);
    if (hw !== this.w || hh !== this.h) {
      this.release();
      this.a = this.makeHalf(hw, hh);
      this.b = this.makeHalf(hw, hh);
      this.w = hw;
      this.h = hh;
    }
    const p0 = 1 / proj[0], p5 = 1 / proj[5], p10 = proj[10], p14 = proj[14];
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
    gl.depthMask(false);
    gl.bindVertexArray(this.vao);

    gl.activeTexture(gl.TEXTURE0 + DEPTH_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, depthTex);

    // 1. Half-res AO (8-tap golden-angle spiral)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.a!.fbo);
    gl.viewport(0, 0, hw, hh);
    gl.useProgram(this.aoProg.prog);
    gl.uniform1i(this.aoProg.u.u_depth, DEPTH_UNIT);
    gl.uniform4f(this.aoProg.u.u_proj, p0, p5, p10, p14);
    gl.uniform2f(this.aoProg.u.u_texel, 1 / w, 1 / h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 2. Horizontal bilateral blur (half-res)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.b!.fbo);
    gl.useProgram(this.blurProg.prog);
    gl.activeTexture(gl.TEXTURE0 + AO_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.a!.tex);
    gl.uniform1i(this.blurProg.u.u_src, AO_UNIT);
    gl.uniform1i(this.blurProg.u.u_depth, DEPTH_UNIT);
    gl.uniform4f(this.blurProg.u.u_proj, p0, p5, p10, p14);
    gl.uniform2f(this.blurProg.u.u_dir, 1 / hw, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 3. Vertical bilateral blur (half-res)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.a!.fbo);
    gl.bindTexture(gl.TEXTURE_2D, this.b!.tex);
    gl.uniform2f(this.blurProg.u.u_dir, 0, 1 / hh);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 4. Full-res 1-tap multiplicative composite onto opaque scene
    gl.bindFramebuffer(gl.FRAMEBUFFER, targetFbo);
    gl.viewport(0, 0, w, h);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.DST_COLOR, gl.ZERO);
    gl.useProgram(this.applyProg.prog);
    gl.bindTexture(gl.TEXTURE_2D, this.a!.tex);
    gl.uniform1i(this.applyProg.u.u_src, AO_UNIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.disable(gl.BLEND);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindVertexArray(null);
    gl.depthMask(true);
    gl.enable(gl.DEPTH_TEST);
    gl.enable(gl.CULL_FACE);
    return 4;
  }

  release(): void {
    const gl = this.gl;
    for (const t of [this.a, this.b]) {
      if (!t) continue;
      gl.deleteTexture(t.tex);
      gl.deleteFramebuffer(t.fbo);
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

const VIEW_POS = /* glsl */ `
uniform sampler2D u_depth;
uniform vec4 u_proj; // (1/proj[0], 1/proj[5], proj[10], proj[14])
float linearZ(vec2 uv) {
  float d = texture(u_depth, uv).r;
  return -u_proj.w / ((d * 2.0 - 1.0) + u_proj.z);
}
vec3 viewPos(vec2 uv, float vz) {
  vec2 ndc = uv * 2.0 - 1.0;
  return vec3(ndc * u_proj.xy * (-vz), vz);
}
`;

const AO_FRAG = /* glsl */ `#version 300 es
precision highp float;
${VIEW_POS}
uniform vec2 u_texel;
in vec2 v_uv;
out vec4 o_color;
void main() {
  float d0 = texture(u_depth, v_uv).r;
  if (d0 >= 0.9999) { o_color = vec4(1.0); return; }
  float z0 = -u_proj.w / ((d0 * 2.0 - 1.0) + u_proj.z);
  float dist = -z0;
  if (dist > 68.0) { o_color = vec4(1.0); return; }
  vec3 P = viewPos(v_uv, z0);

  // Reconstruct view normal using minimum-depth finite differences so silhouette edges stay halo-free.
  vec2 dx = vec2(u_texel.x * 2.0, 0.0), dy = vec2(0.0, u_texel.y * 2.0);
  float zl = linearZ(v_uv - dx), zr = linearZ(v_uv + dx);
  float zd = linearZ(v_uv - dy), zu = linearZ(v_uv + dy);
  vec3 dPdx = abs(zr - z0) < abs(z0 - zl) ? viewPos(v_uv + dx, zr) - P : P - viewPos(v_uv - dx, zl);
  vec3 dPdy = abs(zu - z0) < abs(z0 - zd) ? viewPos(v_uv + dy, zu) - P : P - viewPos(v_uv - dy, zd);
  vec3 N = normalize(cross(dPdx, dPdy));

  const float R = 0.72;
  vec2 screenR = min(vec2(R / (dist * u_proj.x), R / (dist * u_proj.y)) * 0.5, u_texel * 36.0);
  float ang0 = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) * 6.2831853;
  float occ = 0.0;
  for (int i = 0; i < 8; i++) {
    float fi = float(i) + 0.5;
    float frac = fi * 0.125;
    float ang = ang0 + fi * 2.3999632; // golden angle
    vec2 suv = v_uv + vec2(cos(ang), sin(ang)) * (screenR * frac);
    if (suv.x <= 0.0 || suv.x >= 1.0 || suv.y <= 0.0 || suv.y >= 1.0) continue;
    float zs = linearZ(suv);
    vec3 v = viewPos(suv, zs) - P;
    float d2 = dot(v, v);
    if (d2 < 1e-4) continue;
    float invD = inversesqrt(d2);
    float ndv = dot(N, v * invD) - 0.12;
    float falloff = smoothstep(R * 1.9, R * 0.15, d2 * invD);
    occ += max(ndv, 0.0) * falloff;
  }
  float fade = 1.0 - smoothstep(42.0, 68.0, dist);
  float ao = clamp(1.0 - (occ * 0.125) * 1.35 * fade, 0.42, 1.0);
  o_color = vec4(ao, ao, ao, 1.0);
}
`;

const BLUR_FRAG = /* glsl */ `#version 300 es
precision highp float;
${VIEW_POS}
uniform sampler2D u_src;
uniform vec2 u_dir;
in vec2 v_uv;
out vec4 o_color;
const float W[5] = float[5](0.12, 0.22, 0.32, 0.22, 0.12);
void main() {
  float d0 = texture(u_depth, v_uv).r;
  if (d0 >= 0.9999) { o_color = vec4(1.0); return; }
  float z0 = -u_proj.w / ((d0 * 2.0 - 1.0) + u_proj.z);
  float sum = 0.0, wsum = 0.0;
  for (int i = -2; i <= 2; i++) {
    vec2 uv = v_uv + u_dir * float(i);
    float zs = linearZ(uv);
    float w = W[i + 2] * exp(-abs(zs - z0) * 2.8);
    sum += texture(u_src, uv).r * w;
    wsum += w;
  }
  float ao = wsum > 1e-4 ? sum / wsum : 1.0;
  o_color = vec4(ao, 0.0, 0.0, 1.0);
}
`;

const APPLY_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_src;
in vec2 v_uv;
out vec4 o_color;
void main() {
  float ao = texture(u_src, v_uv).r;
  o_color = vec4(ao, ao, ao, 1.0);
}
`;
