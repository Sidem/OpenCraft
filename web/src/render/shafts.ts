// Half-resolution volumetric light shafts marched through the sun/moon shadow cascades (GFX-SHAFTS).
// Strongest in forests at dawn/dusk and hazy weather; skips completely when shadows are off or the light is below the horizon.
// Three half-res passes (24-tap interleaved-noise ray march + separable depth-aware bilateral blur) and a 1-tap full-res additive composite.

import { createProgram, uniforms } from './gl';
import { FULL_VERT } from './post-glsl';
import { CASCADES, SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';
import type { Sky } from './sky';

const DEPTH_UNIT = 8;
const SHAFT_UNIT = 9;
const MIN_DIRECT = 0.04;

interface HalfTarget { tex: WebGLTexture; fbo: WebGLFramebuffer }

export class ShaftsPass {
  private readonly marchProg;
  private readonly blurProg;
  private readonly applyProg;
  private readonly vao: WebGLVertexArrayObject;
  private readonly invView = new Float32Array(9);
  private w = 0;
  private h = 0;
  private a: HalfTarget | null = null;
  private b: HalfTarget | null = null;

  constructor(private readonly gl: WebGL2RenderingContext) {
    const prog = <const K extends string>(frag: string, names: readonly K[]) => {
      const p = createProgram(gl, FULL_VERT, frag);
      return { prog: p, u: uniforms(gl, p, names) };
    };
    this.marchProg = prog(MARCH_FRAG, [
      'u_depth', 'u_proj', 'u_invView', 'u_sunDir', 'u_params', ...SUN_UNIFORMS,
    ] as const);
    this.blurProg = prog(BLUR_FRAG, ['u_src', 'u_depth', 'u_proj', 'u_dir'] as const);
    this.applyProg = prog(APPLY_FRAG, ['u_src', 'u_color'] as const);
    this.vao = gl.createVertexArray()!;
  }

  /** Renders light shafts additively onto `targetFbo` (`w` × `h`). Returns draw calls made (0 or 4). */
  apply(depthTex: WebGLTexture, view: Float32Array, proj: Float32Array, sky: Sky, gloom: number,
    w: number, h: number, targetFbo: WebGLFramebuffer, linear = false): number {
    const peak = Math.max(sky.direct[0], sky.direct[1], sky.direct[2]);
    if (peak < MIN_DIRECT || sky.lightDir[1] < -0.02) return 0;
    const gl = this.gl;
    const hw = Math.max(2, w >> 1), hh = Math.max(2, h >> 1);
    if (hw !== this.w || hh !== this.h) {
      this.release();
      this.a = this.makeHalf(hw, hh);
      this.b = this.makeHalf(hw, hh);
      this.w = hw;
      this.h = hh;
    }
    // `view` is a pure orthonormal rotation, so its inverse 3x3 is its transpose.
    const iv = this.invView;
    iv[0] = view[0]; iv[1] = view[4]; iv[2] = view[8];
    iv[3] = view[1]; iv[4] = view[5]; iv[5] = view[9];
    iv[6] = view[2]; iv[7] = view[6]; iv[8] = view[10];

    const p0 = 1 / proj[0], p5 = 1 / proj[5], p10 = proj[10], p14 = proj[14];
    const lowSun = 1 - Math.min(1, Math.max(0, (sky.lightDir[1] - 0.1) / 0.65));
    const strength = (0.22 + 0.42 * lowSun) * (1 + 0.55 * gloom);

    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.CULL_FACE);
    gl.disable(gl.BLEND);
    gl.depthMask(false);
    gl.bindVertexArray(this.vao);

    gl.activeTexture(gl.TEXTURE0 + DEPTH_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, depthTex);

    // 1. Half-res 24-step shadow-map ray march
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.a!.fbo);
    gl.viewport(0, 0, hw, hh);
    gl.useProgram(this.marchProg.prog);
    uploadSunLight(gl, this.marchProg.u);
    gl.uniform1i(this.marchProg.u.u_depth, DEPTH_UNIT);
    gl.uniform4f(this.marchProg.u.u_proj, p0, p5, p10, p14);
    gl.uniformMatrix3fv(this.marchProg.u.u_invView, false, iv);
    gl.uniform3f(this.marchProg.u.u_sunDir, ...sky.lightDir);
    gl.uniform4f(this.marchProg.u.u_params, strength, lowSun, 96.0, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 2. Horizontal bilateral blur (half-res)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.b!.fbo);
    gl.useProgram(this.blurProg.prog);
    gl.activeTexture(gl.TEXTURE0 + SHAFT_UNIT);
    gl.bindTexture(gl.TEXTURE_2D, this.a!.tex);
    gl.uniform1i(this.blurProg.u.u_src, SHAFT_UNIT);
    gl.uniform1i(this.blurProg.u.u_depth, DEPTH_UNIT);
    gl.uniform4f(this.blurProg.u.u_proj, p0, p5, p10, p14);
    gl.uniform2f(this.blurProg.u.u_dir, 1 / hw, 0);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 3. Vertical bilateral blur (half-res)
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.a!.fbo);
    gl.bindTexture(gl.TEXTURE_2D, this.b!.tex);
    gl.uniform2f(this.blurProg.u.u_dir, 0, 1 / hh);
    gl.drawArrays(gl.TRIANGLES, 0, 3);

    // 4. Full-res additive composite onto scene
    gl.bindFramebuffer(gl.FRAMEBUFFER, targetFbo);
    gl.viewport(0, 0, w, h);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE);
    gl.useProgram(this.applyProg.prog);
    gl.bindTexture(gl.TEXTURE_2D, this.a!.tex);
    gl.uniform1i(this.applyProg.u.u_src, SHAFT_UNIT);
    const warmR = 1 + 0.22 * lowSun, warmG = 0.96 + 0.04 * lowSun, warmB = 0.86 - 0.16 * lowSun;
    const sc = linear ? 0.52 : 1.0;
    gl.uniform3f(this.applyProg.u.u_color, sky.direct[0] * warmR * sc, sky.direct[1] * warmG * sc, sky.direct[2] * warmB * sc);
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

const MARCH_FRAG = /* glsl */ `#version 300 es
precision highp float;
precision highp sampler2DArrayShadow;
uniform sampler2D u_depth;
uniform vec4 u_proj;
uniform mat3 u_invView;
uniform vec3 u_sunDir;
uniform vec4 u_params; // (strength, lowSun, maxDist, 0)
uniform sampler2DArrayShadow u_shadowMap;
uniform mat4 u_shadowMat[${CASCADES}];
uniform vec4 u_shadow;
uniform vec3 u_shadowTexel;
in vec2 v_uv;
out vec4 o_color;

float linearDist(vec2 uv) {
  float d = texture(u_depth, uv).r;
  if (d >= 0.9999) return u_params.z;
  return u_proj.w / ((d * 2.0 - 1.0) + u_proj.z);
}

void main() {
  if (u_shadow.x < 0.5) { o_color = vec4(0.0); return; }
  vec3 viewDir = vec3((v_uv * 2.0 - 1.0) * u_proj.xy, -1.0);
  float viewLen = length(viewDir);
  vec3 rayDir = normalize(u_invView * viewDir);
  float maxT = min(linearDist(v_uv) * viewLen, u_params.z);
  if (maxT < 1.5) { o_color = vec4(0.0); return; }

  // Henyey-Greenstein forward scattering + gentle side scatter so shafts through trees stay legible.
  float cosT = dot(rayDir, u_sunDir);
  const float G = 0.72;
  float hg = (1.0 - G * G) / (4.0 * 3.14159265 * pow(max(1.0 + G * G - 2.0 * G * cosT, 0.02), 1.5));
  float phase = min(hg * 0.48, 0.95) + 0.06 * u_params.y;

  // Hoist orthographic cascade ray projection out of the march loop (affine: mat * (rayDir * t, 1) = origin + step * t).
  const int STEPS = 24;
  float dt = maxT / float(STEPS);
  float jitter = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
  float t0 = jitter * dt;
  vec3 c0 = u_shadowMat[0][3].xyz + (mat3(u_shadowMat[0]) * rayDir) * t0;
  vec3 d0 = (mat3(u_shadowMat[0]) * rayDir) * dt;
  vec3 c1 = u_shadowMat[1][3].xyz + (mat3(u_shadowMat[1]) * rayDir) * t0;
  vec3 d1 = (mat3(u_shadowMat[1]) * rayDir) * dt;
  vec3 c2 = u_shadowMat[2][3].xyz + (mat3(u_shadowMat[2]) * rayDir) * t0;
  vec3 d2 = (mat3(u_shadowMat[2]) * rayDir) * dt;
  float invSz = 0.5 / u_shadow.y;
  float r0 = u_shadowTexel.x * invSz, r1 = u_shadowTexel.y * invSz, r2 = u_shadowTexel.z * invSz;
  float horiz = max(abs(rayDir.x), abs(rayDir.z));
  float dist = horiz * t0, dDist = horiz * dt;
  float w = exp(-t0 * 0.012), wDecay = exp(-dt * 0.012);
  float acc = 0.0, weightSum = 0.0;
  for (int i = 0; i < STEPS; i++) {
    float s = 1.0;
    if (dist < r0 && all(greaterThan(c0, vec3(0.01, 0.01, 0.0))) && all(lessThan(c0, vec3(0.99, 0.99, 1.0)))) {
      s = texture(u_shadowMap, vec4(c0.xy, 0.0, c0.z));
    } else if (dist < r1 && all(greaterThan(c1, vec3(0.01, 0.01, 0.0))) && all(lessThan(c1, vec3(0.99, 0.99, 1.0)))) {
      s = texture(u_shadowMap, vec4(c1.xy, 1.0, c1.z));
    } else if (dist < r2 && all(greaterThan(c2, vec3(0.01, 0.01, 0.0))) && all(lessThan(c2, vec3(0.99, 0.99, 1.0)))) {
      s = texture(u_shadowMap, vec4(c2.xy, 2.0, c2.z));
    }
    acc += s * w;
    weightSum += w;
    c0 += d0; c1 += d1; c2 += d2;
    dist += dDist;
    w *= wDecay;
  }
  float lit = acc / max(weightSum, 0.001);
  // Distance fill: short rays scatter less air than deep valleys/canopies.
  float span = 1.0 - exp(-maxT * 0.024);
  float shaft = clamp(lit * span * phase * u_params.x, 0.0, 1.0);
  o_color = vec4(shaft, 0.0, 0.0, 1.0);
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
  float sum = texture(u_src, v_uv).r * 0.28, wSum = 0.28;
  const float W[4] = float[4](0.21, 0.15, 0.21, 0.15);
  const float O[4] = float[4](-1.5, -3.2, 1.5, 3.2);
  for (int i = 0; i < 4; i++) {
    vec2 uv = clamp(v_uv + u_dir * O[i], vec2(0.001), vec2(0.999));
    float dz = abs(linZ(uv) - z0) / max(z0 * 0.25, 2.0);
    float w = W[i] * exp(-dz * dz * 1.5);
    sum += texture(u_src, uv).r * w;
    wSum += w;
  }
  o_color = vec4(sum / wSum, 0.0, 0.0, 1.0);
}
`;

const APPLY_FRAG = /* glsl */ `#version 300 es
precision highp float;
uniform sampler2D u_src;
uniform vec3 u_color;
in vec2 v_uv;
out vec4 o_color;
void main() {
  float s = texture(u_src, v_uv).r;
  o_color = vec4(u_color * s, 1.0);
}
`;
