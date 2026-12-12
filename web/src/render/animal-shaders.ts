// GLSL for the livestock renderer (animals.ts): the vertex shader poses each sculpted mesh (phenotype morphology,
// eased pose weights, head pitch, the stance/swing leg cycle with knee bend, tail swish, body bob, growth scale)
// and the fragment shader colours it (coat palettes and 3D piebald patterns by phenotype, OpenCraft lighting and
// fog). Instance layout: animals.ts `STRIDE` floats from the engine's `animal_view.rs`.

import { KNEE_FRAC } from './animal-meshes';
import { FOG, HELD_LIGHT, LIGHT } from './shaders';
import { SHADOW_GLSL } from './shadow-glsl';

export const VERT = /* glsl */ `#version 300 es
precision highp float;
precision highp int;

// Per-vertex sculpted organic mesh attributes:
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec4 a_meta; // (partId, pivotY, pivotX, matZone)

// Per-instance packed animal data (3 vec4 = 12 floats from stock::pack_visible_animals):
layout(location = 3) in vec4 i_posYaw;   // (x, y, z, yawRad)
layout(location = 4) in vec4 i_anim;     // (species+male*4, pose weights, ageFrac, strideCm + legPhase)
layout(location = 5) in vec4 i_pheno;    // (bodyScale, pheno0Packed, pheno1Packed, lightByte)

uniform mat4 u_viewProj;
uniform vec3 u_eye;
uniform vec3 u_skyLight;
uniform float u_time;
uniform float u_restDrop;
uniform vec2 u_headPivot;
uniform vec4 u_graze;  // neck direction (rad), stretch (m), pitch (rad), neck root length (m): animal-poses.ts

out vec3 v_norm;
out vec3 v_local;
out vec3 v_rel;
out vec4 v_genes;   // (coatTone, spotAmount, patternSeed, speciesAndMale)
out float v_zone;
out float v_lid;  // how closed an eye is (0 open, 1 shut)
out float v_lightByte;
out vec3 v_tint;
out vec3 v_sun;
out float v_amb;
${LIGHT}

vec2 rot2(vec2 p, float a) {
  float c = cos(a), s = sin(a);
  return vec2(p.x * c - p.y * s, p.x * s + p.y * c);
}

const float DUTY = 0.62;     // share of the cycle a foot stays planted
const float PI = 3.14159265;

// One leg at cycle position p (0..1): (hip swing -1..1, knee bend 0..1). Planted, the leg sweeps back at a steady
// rate (matching ground speed); lifted, it bends at the knee and swings forward on an eased arc.
vec2 legCycle(float p) {
  if (p < DUTY) return vec2(mix(1.0, -1.0, p / DUTY), 0.0);
  float s = (p - DUTY) / (1.0 - DUTY);
  return vec2(mix(-1.0, 1.0, s * s * (3.0 - 2.0 * s)), sin(PI * s));
}

// The grazing head (rel from the head pivot): the neck stretches past its root and tips down until the muzzle
// reaches the grass. Same motion as animal-poses.ts headStretch, which fits the stretch: change both together.
vec2 grazeHead(vec2 rel, float g) {
  vec2 dir = vec2(cos(u_graze.x), sin(u_graze.x));
  float along = dot(rel, dir);
  rel += dir * (u_graze.y * g * smoothstep(0.0, u_graze.w, along));
  return rot2(rel, u_graze.z * g);
}

void main() {
  int partId = int(a_meta.x + 0.5);
  float pivY = a_meta.y;
  float pivX = a_meta.z;
  float zone = a_meta.w;

  float spRaw = i_anim.x;
  float spIdx = mod(floor(spRaw + 0.5), 4.0);
  float isMale = step(3.5, spRaw);
  // Pose weights eased by the engine, 6 bits each: walk, graze, rest, court.
  uint pose = uint(i_anim.y + 0.5);
  float walking = float(pose & 63u) / 63.0;
  float grazing = float((pose >> 6u) & 63u) / 63.0;
  float resting = float((pose >> 12u) & 63u) / 63.0;
  float courting = float((pose >> 18u) & 63u) / 63.0;
  float ageFrac = clamp(i_anim.z, 0.0, 1.0);
  float stride = floor(i_anim.w) * 0.01;  // metres per leg cycle at adult mesh scale
  float phase = fract(i_anim.w);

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
  float side = patSeed > 0.5 ? 1.0 : -1.0;  // which way this animal turns its head and leans when lying down

  // Eyes close toward their centre when lying down, and blink for a quarter second every few seconds otherwise.
  v_lid = 0.0;
  if (zone > 4.5) {
    float blink = 1.0 - smoothstep(0.0, 0.03, abs(fract(u_time / 4.3 + patSeed * 7.0) - 0.5));
    v_lid = max(smoothstep(0.45, 0.85, resting), blink);
    // Shut, it narrows to a wider dark lid line.
    pos.y = mix(pos.y, pivY, v_lid * 0.7);
    pos.x = pivX + (pos.x - pivX) * (1.0 + 0.3 * v_lid);
  }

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

  // 2. Articulated skeletal animation driven by the eased pose weights and the leg cycle:
  // Breathing slows and deepens when lying down.
  float breathe = sin(u_time * mix(2.1, 1.2, resting) + patSeed * 6.283) * mix(0.012, 0.024, resting);
  float nod = walking * sin(phase * 4.0 * PI);  // two head dips and body bobs a cycle, one per front footfall

  // Head and neck: grazing stretches it down to the grass, sweeps it side to side and tugs up to tear each bite;
  // courting lifts it; lying down lowers it and turns it to one side.
  if (partId == 1 || partId == 7 || partId == 8 || partId == 9) {
    float tear = grazing * pow(max(0.0, sin(u_time * 5.0 + patSeed * 12.0)), 6.0) * 0.16;
    float pitch = tear + courting * 0.14 - resting * 0.3 + nod * 0.05;
    vec2 rel = rot2(grazeHead(pos.xy - u_headPivot, grazing), pitch);
    pos.xy = u_headPivot + rel;
    norm.xy = rot2(norm.xy, u_graze.z * grazing + pitch);
    float turn = grazing * sin(u_time * 0.8 + patSeed * 9.0) * 0.3 + resting * 0.75 * side;
    vec2 xz = rot2(vec2(pos.x - u_headPivot.x, pos.z), turn);
    pos.xz = vec2(u_headPivot.x + xz.x, xz.y);
    norm.xz = rot2(norm.xz, turn);
  }

  // Legs: lateral-sequence walk (left hind, left fore, right hind, right fore a quarter apart; hens alternate), each
  // bending at the knee about KNEE_FRAC of its hip height, or folded under the body when resting.
  if (partId >= 2 && partId <= 5) {
    bool biped = spIdx > 2.5;
    bool front = partId <= 3 && !biped;
    float lag = biped ? (partId == 2 ? 0.0 : 0.5)
      : partId == 4 ? 0.0 : partId == 2 ? 0.25 : partId == 5 ? 0.5 : 0.75;
    vec2 cyc = legCycle(fract(phase - lag));
    // Swing just wide enough that a planted foot travels the stride's planted share at the hip's radius.
    float reach = asin(clamp(stride * DUTY / (2.0 * pivY), 0.0, 0.6));
    float hip = walking * reach * cyc.x + resting * (front ? -0.35 : 0.55);
    float knee = -walking * (front ? 1.0 : 0.8) * cyc.y + resting * (front ? -2.3 : -1.9);
    float kneeY = pivY * ${KNEE_FRAC};
    float below = smoothstep(kneeY + 0.05 * pivY, kneeY - 0.05 * pivY, pos.y);
    vec2 kr = rot2(vec2(pos.x - pivX, pos.y - kneeY), knee * below);
    pos.x = pivX + kr.x;
    pos.y = kneeY + kr.y;
    vec2 kn = rot2(vec2(norm.x, norm.y), knee * below);
    vec2 rel = vec2(pos.x - pivX, pos.y - pivY);
    vec2 r2 = rot2(rel, hip);
    pos.x = pivX + r2.x;
    pos.y = pivY + r2.y;
    vec2 nr = rot2(kn, hip);
    norm.x = nr.x; norm.y = nr.y;
  }

  // Gentle tail swish:
  if (partId == 6) {
    float swish = sin(u_time * 3.4 + patSeed * 18.0) * (0.18 + 0.12 * walking);
    vec2 rel = vec2(pos.y - pivY, pos.z);
    vec2 r2 = rot2(rel, swish);
    pos.y = pivY + r2.x;
    pos.z = r2.y;
  }

  // Lying down, the body leans a little onto one side (rolls about its long axis).
  float roll = resting * 0.12 * side;
  pos.zy = rot2(pos.zy, roll);
  norm.zy = rot2(norm.zy, roll);

  // Whole-body vertical bob (walk stride / resting sink / breathing):
  float bodyDrop = -resting * u_restDrop + nod * 0.012 + breathe * (partId == 0 ? 1.0 : 0.4);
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

export const FRAG = /* glsl */ `#version 300 es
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
in float v_lid;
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
  } else if (zone == 2 || zone == 5) {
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
  vec3 light = v_amb * tint + v_sun * shade;
  vec3 lit = c * light;
  // An open eye shines with a wet highlight where it faces the viewer; a closed one doesn't.
  if (zone == 5) lit += light * (0.7 * smoothstep(0.75, 0.97, dot(n, normalize(-v_rel))) * (1.0 - v_lid));
  o_color = vec4(applyFog(lit, v_rel), 1.0);
}
`;
