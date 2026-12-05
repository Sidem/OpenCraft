// Volumetric clouds marched through the atmosphere's wrapping 32×32 cloud field (`weather/air.rs`, GFX-CLOUDS).
// Approaching weather fronts and storm banks are visible across the horizon; replaces the flat cloud layer when on.
// Renders at half resolution only on sky pixels (`depth >= 0.9999`), then composites at the far plane with hardware depth
// test (`LEQUAL`) so foreground trees, hills and machines keep razor-sharp silhouettes.

import { createProgram, uniforms } from '../gl';
import { FULL_VERT } from '../post-glsl';
import type { Sky } from '../sky';
import { cloudColours } from '../sky';
import { CLOUD_UNIT, windOf } from './clouds';
import type { SkyLook } from './weather';

const DEPTH_UNIT = 8;
const VOL_UNIT = 9;
const AIR_UNIT = 10;
const GRID_N = 32;

interface HalfTarget { tex: WebGLTexture; fbo: WebGLFramebuffer }

export class VolCloudsPass {
  private readonly marchProg;
  private readonly applyProg;
  private readonly vao: WebGLVertexArrayObject;
  private readonly airTex: WebGLTexture;
  private period = 12288;
  private w = 0;
  private h = 0;
  private target: HalfTarget | null = null;

  constructor(private readonly gl: WebGL2RenderingContext) {
    const p1 = createProgram(gl, FULL_VERT, VOL_CLOUD_FRAG);
    this.marchProg = {
      prog: p1,
      u: uniforms(gl, p1, [
        'u_forward', 'u_right', 'u_up', 'u_eye', 'u_sun', 'u_horizon',
        'u_cloudLit', 'u_cloudDark', 'u_params', 'u_depth', 'u_cloudTex', 'u_airTex',
      ] as const),
    };
    const p2 = createProgram(gl, APPLY_VERT, APPLY_FRAG);
    this.applyProg = { prog: p2, u: uniforms(gl, p2, ['u_src'] as const) };
    this.vao = gl.createVertexArray()!;
    this.airTex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, this.airTex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RG8, GRID_N, GRID_N);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.REPEAT);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.REPEAT);
    // Neutral fair-weather fallback before the first atmosphere upload.
    const init = new Uint8Array(GRID_N * GRID_N * 2);
    for (let i = 0; i < init.length; i += 2) init[i] = 72;
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, GRID_N, GRID_N, gl.RG, gl.UNSIGNED_BYTE, init);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  }

  /** Uploads the 32×32 RG8 atmosphere cloud field when `weather/air.rs` advances (every 10 in-game minutes). */
  setField(rg: Uint8Array, period: number): void {
    if (rg.length !== GRID_N * GRID_N * 2) return;
    const gl = this.gl;
    this.period = period > 0 ? period : 12288;
    gl.bindTexture(gl.TEXTURE_2D, this.airTex);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, GRID_N, GRID_N, gl.RG, gl.UNSIGNED_BYTE, rg);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  }

  /** Draws volumetric clouds at half resolution on sky pixels and composites at the far plane onto `targetFbo`. */
  draw(sky: Sky, look: SkyLook, yaw: number, pitch: number, fovY: number, aspect: number,
    eye: readonly [number, number, number], days: number, cloudTex: WebGLTexture,
    depthTex: WebGLTexture, w: number, h: number, targetFbo: WebGLFramebuffer, linear = false): number {
    const gl = this.gl;
    const hw = Math.max(2, w >> 1), hh = Math.max(2, h >> 1);
    if (hw !== this.w || hh !== this.h) {
      this.release();
      this.target = this.makeHalf(hw, hh);
      this.w = hw;
      this.h = hh;
    }
    const cp = Math.cos(pitch), sp = Math.sin(pitch), cy = Math.cos(yaw), sy = Math.sin(yaw);
    const ty = Math.tan(fovY / 2), tx = ty * aspect;
    const f: [number, number, number] = [sy * cp, sp, -cy * cp];
    const s: [number, number, number] = [cy, 0, sy];
    const up: [number, number, number] = [s[1] * f[2] - s[2] * f[1], s[2] * f[0] - s[0] * f[2], s[0] * f[1] - s[1] * f[0]];
    const colours = cloudColours(sky, look, linear);

    gl.bindVertexArray(this.vao);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
    gl.depthMask(false);

    // 1. Half-res volumetric ray march (skips non-sky pixels via depthTex).
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.target!.fbo);
    gl.viewport(0, 0, hw, hh);
    gl.useProgram(this.marchProg.prog);
    const u = this.marchProg.u;
    gl.uniform3f(u.u_forward, ...f);
    gl.uniform3f(u.u_right, s[0] * tx, s[1] * tx, s[2] * tx);
    gl.uniform3f(u.u_up, up[0] * ty, up[1] * ty, up[2] * ty);
    gl.uniform3f(u.u_eye, eye[0], eye[1], eye[2]);
    gl.uniform3f(u.u_sun, ...sky.sun);
    gl.uniform3f(u.u_horizon, ...sky.horizon);
    gl.uniform3f(u.u_cloudLit, ...colours.lit);
    gl.uniform3f(u.u_cloudDark, ...colours.dark);
    gl.uniform4f(u.u_params, look.cover, windOf(days), 1 / this.period, look.gloom);

    gl.activeTexture(gl.TEXTURE0 + CLOUD_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, cloudTex);
    gl.uniform1i(u.u_cloudTex, CLOUD_UNIT);
    gl.activeTexture(gl.TEXTURE0 + DEPTH_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, depthTex);
    gl.uniform1i(u.u_depth, DEPTH_UNIT);
    gl.activeTexture(gl.TEXTURE0 + AIR_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.airTex);
    gl.uniform1i(u.u_airTex, AIR_UNIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 2. Full-res composite at the far plane (depth LEQUAL keeps terrain/tree silhouettes razor-sharp).
    gl.bindFramebuffer(gl.FRAMEBUFFER, targetFbo);
    gl.viewport(0, 0, w, h);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(false);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(this.applyProg.prog);
    gl.activeTexture(gl.TEXTURE0 + VOL_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.target!.tex);
    gl.uniform1i(this.applyProg.u.u_src, VOL_UNIT);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    gl.activeTexture(gl.TEXTURE0);
    gl.disable(gl.BLEND);
    gl.depthMask(true);
    gl.enable(gl.CULL_FACE);
    gl.bindVertexArray(null);
    return 2;
  }

  release(): void {
    if (!this.target) return;
    this.gl.deleteTexture(this.target.tex);
    this.gl.deleteFramebuffer(this.target.fbo);
    this.target = null;
    this.w = this.h = 0;
  }

  private makeHalf(w: number, h: number): HalfTarget {
    const gl = this.gl;
    const tex = gl.createTexture()!;
    gl.bindTexture(gl.TEXTURE_2D, tex);
    gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, w, h);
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

const VOL_CLOUD_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform vec3 u_forward, u_right, u_up, u_eye, u_sun, u_horizon;
uniform vec3 u_cloudLit, u_cloudDark;
uniform vec4 u_params; // (localCover, wind, 1/period, localGloom)
uniform sampler2D u_depth;
uniform sampler2D u_cloudTex;
uniform sampler2D u_airTex;
in vec2 v_uv;
out vec4 o_color;

const float BASE_Y = 300.0;
const float TOP_Y = 470.0;
const float INV_H = 1.0 / (TOP_Y - BASE_Y);

float sampleDensity(vec3 p, out float gloom) {
  vec2 air = texture(u_airTex, p.xz * u_params.z + 0.5).rg;
  // Blend local weather reading overhead with the real spatial atmosphere field across the sky.
  float dist = length(p.xz - u_eye.xz);
  float localBlend = exp(-dist * 0.0018);
  float cover = mix(air.r, u_params.x, localBlend * 0.65);
  gloom = mix(air.g, u_params.w, localBlend * 0.65);
  float h = clamp((p.y - BASE_Y) * INV_H, 0.0, 1.0);
  // Cumulus profile: flat base, billowy top that towers higher in stormy air.
  float prof = smoothstep(0.0, 0.15, h) * (1.0 - smoothstep(0.55 + 0.35 * gloom, 1.0, h));
  if (prof <= 0.001) return 0.0;
  vec2 wind = vec2(u_params.y * 0.9, u_params.y * 0.38);
  vec2 q1 = p.xz * 0.00085 + wind;
  vec2 q2 = p.xz * 0.0022 - wind * 1.25 + vec2(h * 0.14, h * 0.09);
  vec2 q3 = p.xz * 0.0046 + wind * 0.6 + vec2(h * 0.32, -h * 0.24);
  float n = texture(u_cloudTex, q1).r * 0.56 + texture(u_cloudTex, q2).r * 0.28 + texture(u_cloudTex, q3).r * 0.16;
  float thresh = 1.0 - clamp(cover * 0.96, 0.08, 0.96);
  float d = smoothstep(thresh - 0.03, thresh + 0.15, n) * prof;
  return d * (0.9 + 0.75 * gloom);
}

void main() {
  // Skip pixels covered by opaque terrain, trees or factory geometry.
  if (texture(u_depth, v_uv).r < 0.9999) { o_color = vec4(0.0); return; }
  vec2 ndc = v_uv * 2.0 - 1.0;
  vec3 dir = normalize(u_forward + ndc.x * u_right + ndc.y * u_up);
  if (dir.y < 0.015) { o_color = vec4(0.0); return; }

  float y0 = max(BASE_Y - u_eye.y, 10.0);
  float y1 = max(TOP_Y - u_eye.y, y0 + 20.0);
  float t0 = min(y0 / dir.y, 5500.0);
  float t1 = min(y1 / dir.y, 6200.0);
  if (t1 <= t0 + 1.0) { o_color = vec4(0.0); return; }

  const int STEPS = 20;
  float dt = (t1 - t0) / float(STEPS);
  float jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
  vec3 lightDir = u_sun.y >= -0.05 ? u_sun : -u_sun;
  float cosT = dot(dir, lightDir);
  // Dual-lobe Henyey-Greenstein: bright silver lining toward sun + gentle back-scatter.
  float hgFwd = 0.0796 * (1.0 - 0.4225) / pow(max(1.4225 - 1.3 * cosT, 0.04), 1.5);
  float phase = mix(0.65, 1.0, clamp(hgFwd * 0.55 + 0.25, 0.0, 1.5));

  vec3 accum = vec3(0.0);
  float trans = 1.0;
  for (int i = 0; i < STEPS; i++) {
    float t = t0 + (float(i) + jitter) * dt;
    vec3 p = u_eye + dir * t;
    // Gentle horizon curvature so far fronts sink naturally toward the skyline.
    p.y += (t * t) * 0.0000045;
    float gloom;
    float d = sampleDensity(p, gloom);
    if (d > 0.004) {
      // 3-step light march toward sun/moon for self-shadowed cloud bellies and bright tops.
      float ld = 0.0, gTmp;
      ld += sampleDensity(p + lightDir * 24.0, gTmp) * 24.0;
      ld += sampleDensity(p + lightDir * 64.0, gTmp) * 40.0;
      ld += sampleDensity(p + lightDir * 128.0, gTmp) * 64.0;
      float beer = exp(-ld * 0.022);
      float powder = 1.0 - exp(-ld * 0.045);
      float h = clamp((p.y - BASE_Y) * INV_H, 0.0, 1.0);
      float lit = clamp(beer * mix(0.45, 1.0, powder) * phase + 0.22 * h, 0.0, 1.25);
      vec3 dark = mix(u_cloudDark, u_cloudDark * 0.62, gloom);
      vec3 c = mix(dark, u_cloudLit, clamp(lit, 0.0, 1.0));
      // Blend distant clouds into the horizon colour for clean atmospheric depth.
      float fog = 1.0 - exp(-t * 0.00026);
      c = mix(c, u_horizon, fog * 0.78);
      float stepAlpha = 1.0 - exp(-d * dt * 0.016);
      accum += trans * c * stepAlpha;
      trans *= 1.0 - stepAlpha;
      if (trans < 0.02) break;
    }
  }
  float alpha = (1.0 - trans) * smoothstep(0.015, 0.14, dir.y);
  o_color = vec4(accum * smoothstep(0.015, 0.14, dir.y), alpha);
}
`;

const APPLY_VERT = /* glsl */ `#version 300 es
out vec2 v_uv;
void main() {
  v_uv = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
  gl_Position = vec4(v_uv * 2.0 - 1.0, 1.0, 1.0); // far plane: hardware depth test protects foreground edges
}
`;

const APPLY_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_src;
in vec2 v_uv;
out vec4 o_color;
void main() {
  o_color = texture(u_src, v_uv);
}
`;
