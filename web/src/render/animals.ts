// Dedicated WebGL2 instanced smooth-shaded organic animal renderer (`FARM-STOCK`, `D-052`).
// Renders all 4 sculpted non-voxel species (Cattle, Sheep, Pig, Chicken) in up to 4 draw calls with:
// - Articulated skeletal vertex animation (4-beat walk gait, grazing head-lower + nibble, resting fold-down + breathing,
//   tail swish, calf-to-adult morphology scaling)
// - Real Mendelian diploid phenotype shader (coat base palette, 3D organic piebald/spotted markings from NEURAL_CREST,
//   curved horn/comb scaling from HORN_CREST, fleece fluff displacement from COAT_DENSITY, ear droop from EAR_SHAPE,
//   and body build scaling from GROWTH_IGF1)
// - Native OpenCraft sun/sky/shadow/fog/held-light/linear lighting. Presentation only; zero core state.

import { buildAllSpeciesMeshes } from './animal-meshes';
import { createProgram, uniforms } from './gl';
import { uploadHeldLights } from './held-light';
import { FOG, HELD_LIGHT, LIGHT } from './shaders';
import { SHADOW_GLSL, SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';
import type { Sky } from './sky';

const STRIDE = 12; // matches Rust `stock::ANIMAL_STRIDE`
const MAX_PER_SPECIES = 256;

const VERT = /* glsl */ `#version 300 es
precision highp float;
precision highp int;

// Per-vertex sculpted organic mesh attributes:
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec4 a_meta; // (partId, pivotY, pivotX, matZone)

// Per-instance packed animal data (3 vec4 = 12 floats from stock::pack_visible_animals):
layout(location = 3) in vec4 i_posYaw;   // (x, y, z, yawRad)
layout(location = 4) in vec4 i_anim;     // (species+male*4, action, ageFrac, gaitRad)
layout(location = 5) in vec4 i_pheno;    // (bodyScale, pheno0Packed, pheno1Packed, lightByte)

uniform mat4 u_viewProj;
uniform vec3 u_eye;
uniform vec3 u_skyLight;
uniform float u_time;
uniform float u_restDrop;
uniform vec2 u_headPivot;

out vec3 v_norm;
out vec3 v_local;
out vec3 v_rel;
out vec4 v_genes;   // (coatTone, spotAmount, patternSeed, speciesAndMale)
out float v_zone;
out float v_lightByte;
out vec3 v_tint;
out vec3 v_sun;
out float v_amb;
${LIGHT}

vec2 rot2(vec2 p, float a) {
  float c = cos(a), s = sin(a);
  return vec2(p.x * c - p.y * s, p.x * s + p.y * c);
}

void main() {
  int partId = int(a_meta.x + 0.5);
  float pivY = a_meta.y;
  float pivX = a_meta.z;
  float zone = a_meta.w;

  float spRaw = i_anim.x;
  float spIdx = mod(floor(spRaw + 0.5), 4.0);
  float isMale = step(3.5, spRaw);
  int action = int(i_anim.y + 0.5); // 0 Idle, 1 Walk, 2 Graze, 3 Rest, 4 Court, 5 Excrete
  float ageFrac = clamp(i_anim.z, 0.0, 1.0);
  float gait = i_anim.w;

  // Unpack diploid phenotype bytes cleanly from exact 24-bit integer floats:
  uint p0 = uint(i_pheno.y + 0.5);
  uint p1 = uint(i_pheno.z + 0.5);
  float coatTone = float(p0 & 255u) / 255.0;
  float spotAmt  = float((p0 >> 8u) & 255u) / 255.0;
  float fleece   = float((p0 >> 16u) & 255u) / 255.0;
  float hornSize = float(p1 & 255u) / 255.0;
  float earDroop = float((p1 >> 8u) & 255u) / 255.0;
  float patSeed  = float((p1 >> 16u) & 255u) / 255.0;

  vec3 pos = a_pos;
  vec3 norm = a_norm;

  // 1. Phenotype morphology (diploid alleles shaping the smooth 3D sculpture!):
  if (partId == 0) {
    // COAT_DENSITY puffs torso smoothly along normal (fluffy sheep wool / shaggy highland cattle).
    float puff = (spIdx > 0.5 && spIdx < 1.5) ? 0.075 : 0.026;
    pos += norm * (fleece - 0.35) * puff;
  } else if (partId == 7) {
    // HORN_CREST scales curved horns (0 = polled!) or tall crimson rooster comb!
    float hScale = hornSize * mix(0.25, 1.0, ageFrac);
    if (spIdx > 2.5) hScale = mix(0.35, 1.15, hornSize) * mix(0.65, 1.35, isMale);
    vec3 anchor = vec3(u_headPivot.x + 0.16, u_headPivot.y + 0.22, 0.0);
    pos = mix(anchor, pos, clamp(hScale, 0.0, 1.35));
  } else if (partId == 8 || partId == 9) {
    // EAR_SHAPE tilts sculpted ears from perked upright to charmingly droopy.
    float side = (partId == 8) ? 1.0 : -1.0;
    float tilt = (earDroop - 0.35) * 0.85 * side;
    vec2 rel = vec2(pos.z - 0.12 * side, pos.y - pivY);
    vec2 r2 = rot2(rel, tilt);
    pos.z = 0.12 * side + r2.x;
    pos.y = pivY + r2.y;
  }

  // Juvenile proportions: calves/lambs/piglets/chicks have slightly larger heads & gentler builds.
  if (partId == 1 || partId == 7 || partId == 8 || partId == 9) {
    float headBoost = mix(1.22, 1.0, ageFrac);
    pos = vec3(u_headPivot.x, u_headPivot.y, 0.0) + (pos - vec3(u_headPivot.x, u_headPivot.y, 0.0)) * headBoost;
  }

  // Save un-animated model-space coordinates so piebald/spotted coat patterns stay anchored to the skin!
  v_local = pos;

  // 2. Articulated skeletal animation driven by NN action & gait phase:
  float moving = (action == 1 || action == 4) ? 1.0 : 0.0;
  float grazing = (action == 2) ? 1.0 : 0.0;
  float resting = (action == 3) ? 1.0 : 0.0;
  float breathe = sin(u_time * 2.1 + patSeed * 6.283) * 0.012;

  // Head/neck pitch (lowers to nibble grass when Grazing, lifts gently when Courting, tucks when Resting):
  if (partId == 1 || partId == 7 || partId == 8 || partId == 9) {
    float nibble = grazing * sin(u_time * 7.5 + patSeed * 12.0) * 0.07;
    float pitch = -grazing * 0.92 + nibble + (action == 4 ? 0.14 : 0.0) - resting * 0.25 + moving * sin(gait * 2.0) * 0.04;
    vec2 rel = vec2(pos.x - u_headPivot.x, pos.y - u_headPivot.y);
    vec2 r2 = rot2(rel, pitch);
    pos.x = u_headPivot.x + r2.x;
    pos.y = u_headPivot.y + r2.y;
    vec2 nr = rot2(vec2(norm.x, norm.y), pitch);
    norm.x = nr.x; norm.y = nr.y;
  }

  // 4-beat articulated leg gait (or tucked legs when resting):
  if (partId >= 2 && partId <= 5) {
    float phaseOff = (partId == 2) ? 0.0 : (partId == 3) ? 3.14159 : (partId == 4) ? 1.5708 : 4.7124;
    float swing = moving * sin(gait + phaseOff) * 0.42;
    float fold = resting * ((partId <= 3) ? -1.15 : 1.15);
    float ang = swing + fold;
    vec2 rel = vec2(pos.x - pivX, pos.y - pivY);
    vec2 r2 = rot2(rel, ang);
    pos.x = pivX + r2.x;
    pos.y = pivY + r2.y;
    vec2 nr = rot2(vec2(norm.x, norm.y), ang);
    norm.x = nr.x; norm.y = nr.y;
  }

  // Gentle tail swish:
  if (partId == 6) {
    float swish = sin(u_time * 3.4 + patSeed * 18.0) * (0.18 + 0.12 * moving);
    vec2 rel = vec2(pos.y - pivY, pos.z);
    vec2 r2 = rot2(rel, swish);
    pos.y = pivY + r2.x;
    pos.z = r2.y;
  }

  // Whole-body vertical bob (walk stride / resting sink / breathing):
  float bodyDrop = -resting * u_restDrop + moving * abs(sin(gait)) * 0.025 + breathe * (partId == 0 ? 1.0 : 0.4);
  pos.y = max(0.0, pos.y + bodyDrop);

  // Overall juvenile -> adult scale * IGF-1 growth build allele!
  float totalScale = mix(0.50, 1.0, ageFrac) * i_pheno.x * mix(1.0, 1.08, isMale);
  pos *= totalScale;

  // Rotate by heading yaw (0 -> +X, +PI/2 -> +Z matching engine sincos_mrad):
  float cy = cos(i_posYaw.w), sy = sin(i_posYaw.w);
  vec3 wpos = vec3(
    pos.x * cy - pos.z * sy,
    pos.y,
    pos.x * sy + pos.z * cy
  ) + i_posYaw.xyz;
  vec3 wnorm = normalize(vec3(
    norm.x * cy - norm.z * sy,
    norm.y,
    norm.x * sy + norm.z * cy
  ));

  vec3 rel = wpos - u_eye;
  gl_Position = u_viewProj * vec4(rel, 1.0);

  uint light = uint(i_pheno.w + 0.5) & 255u;
  v_norm = wnorm;
  v_rel = rel;
  v_genes = vec4(coatTone, spotAmt, patSeed, spRaw);
  v_zone = zone;
  v_lightByte = i_pheno.w;
  v_amb = mix(0.76, 1.0, wnorm.y * 0.5 + 0.5) * AMBIENT;
  v_sun = sunLight(wnorm, light);
  v_tint = lightTint(light, u_skyLight);
}
`;

const FRAG = /* glsl */ `#version 300 es
precision highp float;
precision highp int;
${FOG}
${HELD_LIGHT}
${SHADOW_GLSL}

in vec3 v_norm;
in vec3 v_local;
in vec3 v_rel;
in vec4 v_genes;
in float v_zone;
in float v_lightByte;
in vec3 v_tint;
in vec3 v_sun;
in float v_amb;
out vec4 o_color;

// Smooth 3D value noise for organic non-voxel piebald / spotted / belted coat patterns:
float hash31(vec3 p) {
  p = fract(p * 0.1031);
  p += dot(p, p.yzx + 33.33);
  return fract((p.x + p.y) * p.z);
}

float noise3(vec3 x) {
  vec3 i = floor(x);
  vec3 f = fract(x);
  f = f * f * (3.0 - 2.0 * f);
  return mix(
    mix(mix(hash31(i), hash31(i + vec3(1,0,0)), f.x),
        mix(hash31(i + vec3(0,1,0)), hash31(i + vec3(1,1,0)), f.x), f.y),
    mix(mix(hash31(i + vec3(0,0,1)), hash31(i + vec3(1,0,1)), f.x),
        mix(hash31(i + vec3(0,1,1)), hash31(i + vec3(1,1,1)), f.x), f.y),
    f.z
  );
}

vec3 coatColor(int sp, float tone, float spotAmt, float patSeed, vec3 lp) {
  // Rich realistic species palettes driven by COAT_BASE allele (tone 0..1):
  vec3 baseCol, patchCol;
  if (sp == 0) {
    // Cattle: cream/Jersey fawn -> warm Hereford russet -> mahogany -> black Angus; cream-white piebald spots!
    vec3 c0 = vec3(0.86, 0.78, 0.62);
    vec3 c1 = vec3(0.62, 0.34, 0.18);
    vec3 c2 = vec3(0.30, 0.19, 0.13);
    vec3 c3 = vec3(0.14, 0.13, 0.14);
    baseCol = tone < 0.33 ? mix(c0, c1, tone * 3.0)
            : tone < 0.66 ? mix(c1, c2, (tone - 0.33) * 3.0)
            : mix(c2, c3, (tone - 0.66) * 3.0);
    patchCol = vec3(0.95, 0.93, 0.89);
  } else if (sp == 1) {
    // Sheep: warm ivory fleece -> oatmeal -> heather grey -> charcoal Jacob spots
    baseCol = mix(vec3(0.94, 0.91, 0.84), vec3(0.56, 0.52, 0.46), tone);
    patchCol = mix(vec3(0.24, 0.21, 0.19), vec3(0.96, 0.95, 0.92), step(0.5, tone));
  } else if (sp == 2) {
    // Pig: rosy pink -> Tamworth ginger -> saddleback dark charcoal; contrasting belt/spots!
    vec3 c0 = vec3(0.91, 0.68, 0.65);
    vec3 c1 = vec3(0.76, 0.44, 0.30);
    vec3 c2 = vec3(0.32, 0.28, 0.27);
    baseCol = tone < 0.5 ? mix(c0, c1, tone * 2.0) : mix(c1, c2, (tone - 0.5) * 2.0);
    patchCol = tone < 0.5 ? vec3(0.26, 0.22, 0.21) : vec3(0.93, 0.76, 0.72);
  } else {
    // Chicken: white Leghorn -> golden Buff -> Rhode Island chestnut -> black Australorp; speckled plumage!
    vec3 c0 = vec3(0.94, 0.91, 0.83);
    vec3 c1 = vec3(0.84, 0.56, 0.24);
    vec3 c2 = vec3(0.56, 0.24, 0.14);
    vec3 c3 = vec3(0.18, 0.17, 0.19);
    baseCol = tone < 0.33 ? mix(c0, c1, tone * 3.0)
            : tone < 0.66 ? mix(c1, c2, (tone - 0.33) * 3.0)
            : mix(c2, c3, (tone - 0.66) * 3.0);
    patchCol = tone > 0.5 ? vec3(0.94, 0.89, 0.78) : vec3(0.34, 0.22, 0.14);
  }

  // Organic 3D piebald / spotted coat pattern from diploid NEURAL_CREST allele:
  if (spotAmt > 0.04) {
    float freq = (sp == 3) ? 7.5 : 2.9;
    float n = noise3(lp * freq + vec3(patSeed * 19.3, patSeed * 7.1, patSeed * 13.7));
    float thresh = mix(0.82, 0.36, spotAmt);
    float mask = smoothstep(thresh - 0.06, thresh + 0.06, n);
    baseCol = mix(baseCol, patchCol, mask);
  }
  return baseCol;
}

void main() {
  int sp = int(mod(floor(v_genes.w + 0.5), 4.0));
  int zone = int(v_zone + 0.5);
  vec3 c;
  if (zone == 0) {
    c = coatColor(sp, v_genes.x, v_genes.y, v_genes.z, v_local);
  } else if (zone == 1) {
    // Muzzle / face / udder / pig snout:
    c = (sp == 1) ? mix(vec3(0.22, 0.20, 0.19), vec3(0.80, 0.74, 0.64), 1.0 - v_genes.x)
      : (sp == 2) ? vec3(0.94, 0.66, 0.66)
      : vec3(0.88, 0.68, 0.64);
  } else if (zone == 2) {
    // Hooves & glossy dark eyes:
    c = vec3(0.11, 0.10, 0.11);
  } else if (zone == 3) {
    // Ivory curved horns on cattle/sheep; golden beak/legs & crimson comb on chicken:
    c = (sp == 3) ? (v_local.y > 0.50 || v_local.y < 0.43 && v_local.x > 0.15 ? vec3(0.84, 0.16, 0.15) : vec3(0.92, 0.68, 0.18))
      : vec3(0.84, 0.78, 0.64);
  } else {
    // Soft lighter underbelly / folded wing accent:
    c = mix(coatColor(sp, v_genes.x, 0.0, v_genes.z, v_local), vec3(0.94, 0.90, 0.84), 0.38);
  }

  // Subtle organic hemisphere rim shading for smooth non-voxel depth:
  vec3 n = normalize(v_norm);
  float rim = 1.0 + 0.10 * pow(1.0 - abs(dot(n, normalize(-v_rel))), 2.5);
  c *= rim;
  #ifdef LINEAR
  c = pow(max(c, vec3(0.0)), vec3(2.2));
  #endif

  vec3 tint = max(v_tint, heldGlow(v_rel));
  float shade = sunShadow(v_rel);
  vec3 lit = c * (v_amb * tint + v_sun * shade);
  o_color = vec4(applyFog(lit, v_rel), 1.0);
}
`;

const NAMES = [
  'u_viewProj', 'u_eye', 'u_skyLight', 'u_sunDir', 'u_direct', 'u_fogColor', 'u_fog', 'u_held',
  'u_time', 'u_restDrop', 'u_headPivot', ...SUN_UNIFORMS,
] as const;

interface SpeciesGpu {
  vao: WebGLVertexArrayObject;
  instVbo: WebGLBuffer;
  indexCount: number;
  restDrop: number;
  headPivot: [number, number];
  buf: Float32Array;
  count: number;
}

export class AnimalPass {
  /** Supplies packed nearby animal instances from the engine (`game.visible_animals()`). */
  source: (() => Float32Array) | undefined;

  private readonly prog: WebGLProgram;
  private readonly u;
  private readonly species: SpeciesGpu[];
  private totalCount = 0;

  constructor(private readonly gl: WebGL2RenderingContext, linear = false) {
    this.prog = createProgram(gl, VERT, FRAG, linear ? ['LINEAR'] : []);
    this.u = uniforms(gl, this.prog, NAMES);
    const meshes = buildAllSpeciesMeshes();
    this.species = meshes.map((m) => {
      const vao = gl.createVertexArray()!;
      const vbo = gl.createBuffer()!;
      const ebo = gl.createBuffer()!;
      const instVbo = gl.createBuffer()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
      gl.bufferData(gl.ARRAY_BUFFER, m.verts, gl.STATIC_DRAW);
      const vStride = 10 * 4;
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, vStride, 0);
      gl.enableVertexAttribArray(1);
      gl.vertexAttribPointer(1, 3, gl.FLOAT, false, vStride, 12);
      gl.enableVertexAttribArray(2);
      gl.vertexAttribPointer(2, 4, gl.FLOAT, false, vStride, 24);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ebo);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, m.indices, gl.STATIC_DRAW);

      gl.bindBuffer(gl.ARRAY_BUFFER, instVbo);
      gl.bufferData(gl.ARRAY_BUFFER, MAX_PER_SPECIES * STRIDE * 4, gl.DYNAMIC_DRAW);
      const iStride = STRIDE * 4;
      for (let k = 0; k < 3; k++) {
        gl.enableVertexAttribArray(3 + k);
        gl.vertexAttribPointer(3 + k, 4, gl.FLOAT, false, iStride, k * 16);
        gl.vertexAttribDivisor(3 + k, 1);
      }
      gl.bindVertexArray(null);
      return {
        vao,
        instVbo,
        indexCount: m.indices.length,
        restDrop: m.restDrop,
        headPivot: m.headPivot,
        buf: new Float32Array(MAX_PER_SPECIES * STRIDE),
        count: 0,
      };
    });
  }

  /** Polls nearby visible animals before zero-copy Wasm memory views are taken. */
  poll(): void {
    if (!this.source) return;
    const raw = this.source();
    for (const s of this.species) s.count = 0;
    this.totalCount = 0;
    const n = (raw.length / STRIDE) | 0;
    for (let i = 0; i < n; i++) {
      const off = i * STRIDE;
      const sp = (Math.round(raw[off + 4]!) & 3);
      const bucket = this.species[sp];
      if (!bucket || bucket.count >= MAX_PER_SPECIES) continue;
      bucket.buf.set(raw.subarray(off, off + STRIDE), bucket.count * STRIDE);
      bucket.count++;
      this.totalCount++;
    }
    const gl = this.gl;
    for (const s of this.species) {
      if (s.count === 0) continue;
      gl.bindBuffer(gl.ARRAY_BUFFER, s.instVbo);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, s.buf.subarray(0, s.count * STRIDE));
    }
  }

  /** Draws all nearby sculpted animals in up to 4 instanced calls; returns [drawCalls, triangles]. */
  draw(
    viewProj: Float32Array, eye: [number, number, number], sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] }, nowMs: number,
  ): [number, number] {
    if (this.totalCount === 0) return [0, 0];
    const gl = this.gl, u = this.u;
    gl.enable(gl.CULL_FACE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.uniform3f(u.u_eye, eye[0], eye[1], eye[2]);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform2f(u.u_fog, ...fog.range);
    gl.uniform1f(u.u_time, nowMs * 0.001);
    uploadHeldLights(gl, u.u_held);
    uploadSunLight(gl, u);

    let calls = 0, tris = 0;
    for (const s of this.species) {
      if (s.count === 0) continue;
      gl.uniform1f(u.u_restDrop, s.restDrop);
      gl.uniform2f(u.u_headPivot, s.headPivot[0], s.headPivot[1]);
      gl.bindVertexArray(s.vao);
      gl.drawElementsInstanced(gl.TRIANGLES, s.indexCount, gl.UNSIGNED_SHORT, 0, s.count);
      calls++;
      tris += (s.indexCount / 3) * s.count;
    }
    gl.bindVertexArray(null);
    return [calls, tris];
  }
}
