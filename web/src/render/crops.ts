// GPU-instanced 3D crops (`FARM-FIELD`): one camera-centered instanced draw call of tapered 3D stalks and heads
// (zero alpha discard, early-Z friendly) planted neatly along farmland furrows, polled from `game.crop_cells()`
// (engine `surroundings/crops.rs`). Growth height, colour ripening, crop-specific colours (golden wheat, tan soy pods,
// white potato flowers, wilted frost), and wind sway are computed on the GPU — 0 chunk remeshes while growing.
// Presentation only: zero core state. To tune: `STALKS_PER_CELL`, `FADE_START`, `FADE_END`, `VERT`.

import { createProgram, uniforms } from './gl';
import { uploadHeldLights } from './held-light';
import { FOG, HELD_LIGHT, LIGHT } from './shaders';
import { SHADOW_GLSL, SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';
import type { Sky } from './sky';

const STALKS_PER_CELL = 12;
const MAX_CELLS = 4096; // 64 × 64 RG32UI texture (matches engine `surroundings/crops.rs`)
const POLL_MS = 280;
const MOVE_POLL_SQ = 2.25;
const FADE_START = 36.0;
const FADE_END = 48.0;

/** 3 blades per clump: 5 verts / 3 tris each (15 verts, 9 tris). Each vertex stores (across -1..1, height 0..1,
 *  subBlade 0..2); `VERT` bends the same blades into each crop's own plant. */
const CLUMP_VERTS = new Float32Array([
  -1.0, 0.0, 0, 1.0, 0.0, 0, -0.72, 0.52, 0, 0.72, 0.52, 0, 0.0, 1.0, 0,
  -1.0, 0.0, 1, 1.0, 0.0, 1, -0.72, 0.52, 1, 0.72, 0.52, 1, 0.0, 1.0, 1,
  -1.0, 0.0, 2, 1.0, 0.0, 2, -0.72, 0.52, 2, 0.72, 0.52, 2, 0.0, 1.0, 2,
]);
const CLUMP_INDICES = new Uint16Array([
  0, 1, 2, 1, 3, 2, 2, 3, 4,
  5, 6, 7, 6, 8, 7, 7, 8, 9,
  10, 11, 12, 11, 13, 12, 12, 13, 14,
]);

const VERT = /* glsl */ `#version 300 es
precision highp float;
precision highp int;
precision highp usampler2D;

layout(location = 0) in vec3 a_blade;

uniform mat4 u_viewProj;
uniform usampler2D u_cells;
uniform ivec3 u_origin;
uniform vec3 u_eye;
uniform vec3 u_skyLight;
uniform vec2 u_ground; // wet, snow (0..1)
uniform vec4 u_wind;   // (dirX, dirZ, strength, phase)

out vec3 v_col;
out float v_light;
out vec3 v_sun;
out vec3 v_tint;
out vec3 v_rel;
out vec3 v_norm;
out float v_h;
out float v_open;
${LIGHT}
uint hash3(uvec3 p) {
  uint h = p.x * 374761393u + p.y * 668265263u + p.z * 2147483647u;
  h = (h ^ (h >> 13u)) * 1274126177u;
  return h ^ (h >> 16u);
}

// Young sprout RGB -> mature ripe RGB per crop id (engine farm/crops.rs: 0 Wheat, 1 Soybeans, 2 Potatoes).
const vec3 YOUNG_COL[3] = vec3[3](vec3(0.28, 0.56, 0.20), vec3(0.26, 0.52, 0.22), vec3(0.22, 0.48, 0.20));
const vec3 RIPE_COL[3] = vec3[3](vec3(0.84, 0.68, 0.24), vec3(0.54, 0.42, 0.26), vec3(0.30, 0.54, 0.24));
const vec3 TIP_COL[3] = vec3[3](vec3(0.96, 0.80, 0.32), vec3(0.68, 0.52, 0.34), vec3(0.86, 0.84, 0.94));

void main() {
  int cellIdx = gl_InstanceID / ${STALKS_PER_CELL};
  int stalkIdx = gl_InstanceID - cellIdx * ${STALKS_PER_CELL};
  uvec4 raw = texelFetch(u_cells, ivec2(cellIdx & 63, cellIdx >> 6), 0);
  uint w0 = raw.x, w1 = raw.y;
  ivec3 wcell = u_origin + ivec3(int(w0 & 127u), int((w0 >> 7u) & 127u), int((w0 >> 14u) & 127u));
  uint light = (w0 >> 21u) & 255u;
  uint crop = w0 >> 29u;
  float progress = float(w1 & 255u) / 255.0;
  uint status = (w1 >> 8u) & 7u;
  float maxH = float((w1 >> 11u) & 255u) * 0.01;
  float moist = float((w1 >> 19u) & 255u) / 250.0;

  // 4 neat east-west planting furrows × 3 clumps per furrow matching FARMLAND_TOP ridges.
  int furrow = stalkIdx & 3;
  int along = stalkIdx >> 2;
  uint h1 = hash3(uvec3(wcell + 4096) ^ uvec3(uint(stalkIdx) * 23u, uint(stalkIdx) * 41u, uint(stalkIdx) * 59u));
  float r0 = float(h1 & 255u) / 255.0;
  float r1 = float((h1 >> 8u) & 255u) / 255.0;
  float r2 = float((h1 >> 16u) & 255u) / 255.0;
  float r3 = float((h1 >> 24u) & 255u) / 255.0;

  vec2 sub = vec2((float(along) + 0.18 + 0.64 * r0) / 3.0, (float(furrow) + 0.35 + 0.30 * r1) * 0.25);
  vec3 root = vec3(wcell) + vec3(sub.x, 1.0, sub.y);
  vec3 rel0 = root - u_eye;
  float dist = length(rel0.xz);
  float fade = 1.0 - smoothstep(${FADE_START.toFixed(1)}, ${FADE_END.toFixed(1)}, dist);
  if (fade <= 0.01) {
    gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
    return;
  }

  float h = a_blade.y;
  int sb = int(a_blade.z + 0.5);
  float ang = r2 * 6.2831853 + float(sb) * 2.0943951;
  vec2 side = vec2(-sin(ang), cos(ang));
  vec2 fwd = vec2(cos(ang), sin(ang));

  float stageH = mix(0.10, maxH, pow(progress, 0.72));
  if (status == 4u) stageH *= 0.45; // frosted crops wilt low
  float height = stageH * (0.86 + 0.28 * r3) * fade;
  float width = mix(0.032, 0.068, clamp(maxH, 0.4, 1.4) * 0.65) * (0.85 + 0.3 * progress);
  float lean = (0.04 + 0.16 * r1) * h * h * (status == 4u ? 2.4 : 1.0);

  // Wind wave across the field.
  float wPhase = u_wind.w * 1.15 - dot(root.xz, u_wind.xy) * 0.55 + r2 * 2.5;
  float sway = (sin(wPhase) * 0.55 + sin(wPhase * 2.1 + 1.1) * 0.25 + 0.25) * u_wind.z * 0.16 * height * h * h;

  // Sprouts of every crop are the same three blades; 'grown' bends them into the crop's own outline, so a field can be
  // told apart by its shape alone.
  float grown = smoothstep(0.12, 0.55, progress);
  bool foot = h < 0.25, tip = h > 0.75;
  float x = a_blade.x * width, out2 = lean, y = height * h;
  float gx, gout, gy;
  float bloom = 0.0; // how much of TIP_COL this vertex wears
  if (crop == 0u) {
    // Wheat: one thin straight stem, its heavy ear two crossed spindles on top, nodding as it ripens.
    float ear = smoothstep(0.40, 0.75, progress);
    float nod = 0.07 * smoothstep(0.7, 1.0, progress);
    if (sb == 0) {
      gx = sign(a_blade.x) * (foot ? 0.016 : 0.010);
      gy = height * h * 0.80;
      gout = nod * h * h * 0.5;
    } else {
      gx = sign(a_blade.x) * (foot ? 0.010 : tip ? 0.0 : 0.040 * ear + 0.010);
      gy = height * (foot ? 0.70 : tip ? 1.04 : 0.84);
      gout = foot ? nod * 0.4 : tip ? nod * 1.3 : nod * 0.8;
      ang = r2 * 6.2831853 + float(sb) * 1.5707963;
      side = vec2(-sin(ang), cos(ang));
      bloom = ear;
    }
    fwd = vec2(cos(r2 * 6.2831853), sin(r2 * 6.2831853));
  } else if (crop == 1u) {
    // Soybeans: a bush. An upright stem and two branches forking off it, each ending in a broad pointed leaf; ripe, the
    // leaves shrink to hanging pods.
    float pods = smoothstep(0.75, 1.0, progress);
    float from = sb == 0 ? 0.0 : 0.22 + 0.10 * float(sb);
    float reach = (sb == 0 ? 0.05 : 0.17) * (0.8 + 0.4 * r1);
    gx = sign(a_blade.x) * (foot ? 0.014 : tip ? 0.0 : mix(0.095, 0.050, pods));
    gout = foot ? 0.0 : tip ? reach * 1.35 : reach;
    gy = height * (foot ? from : tip ? mix(1.0, 0.62, pods * float(sb > 0)) - 0.12 * float(sb) : 0.80 - 0.12 * float(sb));
    bloom = pods * (tip ? 1.0 : foot ? 0.0 : 0.7);
  } else {
    // Potatoes: a low mound of broad leaves arching out and down, and a few white flowers held above it.
    bool flower = sb == 0 && stalkIdx % 3 == 0;
    if (flower) {
      bloom = smoothstep(0.50, 0.75, progress) * (foot ? 0.0 : 1.0);
      gx = sign(a_blade.x) * (foot ? 0.008 : tip ? 0.0 : 0.050);
      gy = height * (foot ? 0.55 : tip ? 1.12 : 1.02);
      gout = foot ? 0.0 : 0.02;
    } else {
      float reach = 0.22 * (0.8 + 0.4 * r1);
      gx = sign(a_blade.x) * (foot ? 0.020 : tip ? 0.0 : 0.110);
      gout = foot ? 0.0 : tip ? reach : reach * 0.55;
      gy = height * (foot ? 0.0 : tip ? 0.42 : 0.74);
    }
  }
  x = mix(x, gx * fade, grown);
  out2 = mix(out2, gout * (status == 4u ? 1.6 : 1.0) * fade, grown);
  y = mix(y, gy, grown);

  vec3 pos = root;
  pos.xz += side * x + fwd * out2 + u_wind.xy * sway;
  pos.y += y - sway * 0.12;
  vec3 rel = pos - u_eye;
  gl_Position = u_viewProj * vec4(rel, 1.0);

  // Colour transitions smoothly from fresh sprout green to mature golden/blossom tips (or brown-grey when frosted).
  float ripeMix = smoothstep(0.45, 0.98, progress);
  vec3 baseCol = mix(YOUNG_COL[crop], RIPE_COL[crop], ripeMix);
  vec3 col = mix(baseCol, TIP_COL[crop], bloom * grown);
  // Dry soil gently dulls foliage; frosted crops turn withered taupe-brown.
  col = mix(col * vec3(1.02, 0.92, 0.76), col, clamp(moist * 1.4, 0.0, 1.0));
  if (status == 4u) col = mix(col, vec3(0.42, 0.36, 0.28), 0.72);
  col *= mix(0.72, 1.08, h);
  #ifdef LINEAR
  col = pow(max(col, vec3(0.0)), vec3(2.2));
  #endif

  vec3 n = normalize(vec3(fwd.x * 0.35, 1.0, fwd.y * 0.35));
  float ao = mix(0.84, 1.0, h);
  v_col = col;
  v_light = mix(0.92, 1.0, n.y) * AMBIENT * ao;
  v_sun = sunLight(n, light) * ao;
  v_tint = lightTint(light, u_skyLight);
  v_rel = rel;
  v_norm = n;
  v_h = h;
  v_open = clamp(float(light & 15u) - 12.0, 0.0, 3.0) / 3.0;
}
`;

const FRAG = /* glsl */ `#version 300 es
precision highp float;
precision highp int;
${FOG}
${HELD_LIGHT}
${SHADOW_GLSL}
uniform vec2 u_ground;
in vec3 v_col;
in float v_light;
in vec3 v_sun;
in vec3 v_tint;
in vec3 v_rel;
in vec3 v_norm;
in float v_h;
in float v_open;
out vec4 o_color;

void main() {
  vec3 c = v_col;
  c *= 1.0 - 0.25 * u_ground.x * v_open;
  float frost = u_ground.y * smoothstep(0.45, 1.0, v_h) * v_open * 0.55;
  c = mix(c, vec3(0.90, 0.93, 0.98), frost);
  vec3 tint = max(v_tint, heldGlow(v_rel));
  float shade = sunShadowN(v_rel, normalize(v_norm));
  vec3 lit = c * (v_light * tint + v_sun * shade);
  o_color = vec4(applyFog(lit, v_rel), 1.0);
}
`;

const NAMES = [
  'u_viewProj', 'u_cells', 'u_origin', 'u_eye', 'u_skyLight', 'u_sunDir', 'u_direct',
  'u_fogColor', 'u_fog', 'u_held', 'u_ground', 'u_wind', ...SUN_UNIFORMS,
] as const;

export class CropPass {
  /** Supplies nearby packed planted farmland cells from the engine (`game.crop_cells()`). */
  cellSource: (() => Uint32Array) | undefined;

  private readonly prog: WebGLProgram;
  private readonly u;
  private readonly vao: WebGLVertexArrayObject;
  private readonly tex: WebGLTexture;
  private readonly texBuf = new Uint32Array(MAX_CELLS * 2);
  private origin: [number, number, number] = [0, 0, 0];
  private cellCount = 0;
  private pollEye: [number, number, number] = [1e9, 1e9, 1e9];
  private polled = -1e9;

  constructor(private readonly gl: WebGL2RenderingContext, linear = false) {
    this.prog = createProgram(gl, VERT, FRAG, linear ? ['LINEAR'] : []);
    this.u = uniforms(gl, this.prog, NAMES);
    this.vao = gl.createVertexArray()!;
    const vbo = gl.createBuffer()!;
    const ebo = gl.createBuffer()!;
    gl.bindVertexArray(this.vao);
    gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
    gl.bufferData(gl.ARRAY_BUFFER, CLUMP_VERTS, gl.STATIC_DRAW);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ebo);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, CLUMP_INDICES, gl.STATIC_DRAW);
    gl.bindVertexArray(null);

    this.tex = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG32UI, 64, 64, 0, gl.RG_INTEGER, gl.UNSIGNED_INT, this.texBuf);
    gl.activeTexture(gl.TEXTURE0);
  }

  /** Polls nearby planted farmland cells before zero-copy wasm memory views are taken. */
  poll(eye: [number, number, number], now: number): void {
    if (!this.cellSource) return;
    const dx = eye[0] - this.pollEye[0], dy = eye[1] - this.pollEye[1], dz = eye[2] - this.pollEye[2];
    if (now - this.polled > POLL_MS || dx * dx + dy * dy + dz * dz > MOVE_POLL_SQ) {
      this.polled = now;
      this.pollEye = [eye[0], eye[1], eye[2]];
      this.refresh();
    }
  }

  /** Draws all nearby 3D crops in one instanced call; returns [drawCalls, triangles]. */
  draw(
    viewProj: Float32Array, eye: [number, number, number], sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] },
    ground: [number, number], wind: readonly [number, number, number, number],
  ): [number, number] {
    if (this.cellCount === 0) return [0, 0];
    const gl = this.gl, u = this.u;
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.uniform1i(u.u_cells, 3);
    gl.uniform3i(u.u_origin, this.origin[0], this.origin[1], this.origin[2]);
    gl.uniform3f(u.u_eye, eye[0], eye[1], eye[2]);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform2f(u.u_fog, ...fog.range);
    gl.uniform2f(u.u_ground, ground[0], ground[1]);
    gl.uniform4f(u.u_wind, wind[0], wind[1], wind[2], wind[3]);
    uploadHeldLights(gl, u.u_held);
    uploadSunLight(gl, u);

    gl.disable(gl.CULL_FACE);
    gl.bindVertexArray(this.vao);
    const instances = this.cellCount * STALKS_PER_CELL;
    gl.drawElementsInstanced(gl.TRIANGLES, CLUMP_INDICES.length, gl.UNSIGNED_SHORT, 0, instances);
    gl.enable(gl.CULL_FACE);
    gl.activeTexture(gl.TEXTURE0);
    return [1, instances * 9];
  }

  private refresh(): void {
    const raw = this.cellSource!();
    if (raw.length < 3) {
      this.cellCount = 0;
      return;
    }
    this.origin = [raw[0] | 0, raw[1] | 0, raw[2] | 0];
    const count = Math.min(MAX_CELLS, (raw.length - 3) >> 1);
    this.cellCount = count;
    if (count === 0) return;
    this.texBuf.set(raw.subarray(3, 3 + count * 2), 0);
    const rows = Math.ceil(count / 64);
    const gl = this.gl;
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, 64, rows, gl.RG_INTEGER, gl.UNSIGNED_INT, this.texBuf, 0);
    gl.activeTexture(gl.TEXTURE0);
  }
}
