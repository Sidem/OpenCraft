// GLSL for the townsfolk (townsfolk.ts): the vertex shader hides the parts a person doesn't have and blends their poses
// (walk, sit, sleep, carry, eat, talk, wave, listen; eased by the engine) at the joints of `townsfolk-mesh.ts`; the
// fragment shader colours skin, hair and clothes and lights them like everything else. Instance layout: the engine's
// `townsfolk/mod.rs`; the look flags: `townsfolk/looks.rs`.

import { FOG, HELD_LIGHT, LIGHT } from './shaders';
import { SHADOW_GLSL } from './shadow-glsl';
import { JOINT, PART, ZONE } from './townsfolk-mesh';

const f = (n: number): string => n.toFixed(4);
const part = (...ids: number[]): string => ids.map((id) => `part == ${id}`).join(' || ');

export const VERT = /* glsl */ `#version 300 es
precision highp float;
precision highp int;
layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec4 a_meta;   // (part, pivotY, pivotX, zone)
layout(location = 3) in vec4 i_place;  // x, y, z, yaw (0 = +X, towards +Z)
layout(location = 4) in vec4 i_pose;   // walk sit sleep carry | eat talk wave listen (6 bits each), leg phase, head turn
layout(location = 5) in vec4 i_look;   // coat, legs, accent (0xRRGGBB), look flags
layout(location = 6) in vec4 i_self;   // size, light byte, own number 0..1, child
uniform mat4 u_viewProj;
uniform vec3 u_eye;
uniform vec3 u_skyLight;
uniform float u_time;
out vec3 v_norm;
out vec3 v_local;
out vec3 v_rel;
out vec3 v_tint;
out vec3 v_sun;
out float v_amb;
out float v_lid;
flat out ivec2 v_kind;   // part, zone
flat out uvec4 v_look;
${LIGHT}

const float PI = 3.14159265;
const float DUTY = 0.6;   // share of the cycle a foot stays planted

vec2 rot2(vec2 p, float a) {
  float c = cos(a), s = sin(a);
  return vec2(p.x * c - p.y * s, p.x * s + p.y * c);
}

// One leg at cycle position p: (hip swing -1..1, knee bend 0..1), planted at ground speed, then lifted through.
vec2 legCycle(float p) {
  if (p < DUTY) return vec2(mix(1.0, -1.0, p / DUTY), 0.0);
  float s = (p - DUTY) / (1.0 - DUTY);
  return vec2(mix(-1.0, 1.0, s * s * (3.0 - 2.0 * s)), sin(PI * s));
}

vec4 weights(float packed) {
  uint w = uint(packed + 0.5);
  return vec4(uvec4(w, w >> 6u, w >> 12u, w >> 18u) & 63u) / 63.0;
}

// Bends what lies below y = joint (within the part) by a about the Z axis through (0, joint).
void bend(inout vec3 p, inout vec3 n, float joint, float a) {
  float k = a * smoothstep(joint + 0.035, joint - 0.035, p.y);
  p.xy = vec2(0.0, joint) + rot2(p.xy - vec2(0.0, joint), k);
  n.xy = rot2(n.xy, k);
}

void main() {
  int part = int(a_meta.x + 0.5);
  int zone = int(a_meta.w + 0.5);
  uint flags = uint(i_look.w + 0.5);
  uint style = (flags >> 6u) & 3u, hat = (flags >> 8u) & 3u;
  bool beard = (flags & 1024u) != 0u, apron = (flags & 2048u) != 0u, skirt = (flags & 4096u) != 0u;
  vec4 a = weights(i_pose.x), c = weights(i_pose.y);
  float walk = a.x, sit = a.y, sleep = a.z, carry = a.w, eat = c.x, talk = c.y, wave = c.z, listen = c.w;
  float phase = i_pose.z, seed = i_self.z, child = i_self.w;
  float t = u_time + seed * 40.0;

  // What this person has on and in hand now.
  bool awake = sleep < 0.5;
  bool has = part == ${PART.hair} ? style != 3u
    : part == ${PART.longHair} ? style == 1u
    : part == ${PART.bun} ? style == 2u
    : part == ${PART.beard} ? beard
    : part == ${PART.straw} ? hat == 1u && awake
    : part == ${PART.cap} ? hat == 2u
    : part == ${PART.apron} ? apron && awake
    : part == ${PART.skirt} ? skirt
    : part == ${PART.crate} ? carry > 0.5
    : part == ${PART.bowl} ? eat > 0.5
    : part == ${PART.bed} ? sleep > 0.5
    : true;

  vec3 pos = a_pos, norm = a_norm;
  v_local = a_pos;
  v_lid = 0.0;
  if (zone == ${ZONE.eye}) {
    float blink = 1.0 - smoothstep(0.0, 0.03, abs(fract(u_time / 3.9 + seed * 7.0) - 0.5));
    v_lid = max(smoothstep(0.4, 0.8, sleep), blink);
    pos.y = mix(pos.y, a_meta.y, v_lid * 0.75);
  } else if (zone == ${ZONE.mouth}) {
    // It opens as they speak and chew.
    float open = talk * (0.6 + 0.6 * sin(t * 11.0) * sin(t * 4.3)) + eat * 0.4 * max(0.0, sin(t * 7.0));
    pos.y = a_meta.y + (pos.y - a_meta.y) * (1.0 + 2.6 * max(open, 0.0));
  }

  float breathe = sin(t * mix(1.9, 1.1, sleep));
  vec2 legR = legCycle(fract(phase)), legL = legCycle(fract(phase + 0.5));
  if (part == ${PART.torso}) pos.x *= 1.0 + 0.02 * breathe;

  if (${part(PART.legL, PART.legR)}) {
    vec2 cyc = part == ${PART.legR} ? legR : legL;
    // Sitting, the knees come up in front and the feet stand on the floor.
    bend(pos, norm, ${f(JOINT.knee)}, -walk * (0.12 + 1.0 * cyc.y) - sit * 1.5);
    bend(pos, norm, 0.1, -1.2 * sleep); // toes under the blanket
    float hip = walk * 0.5 * cyc.x + walk * 0.12 * cyc.y + sit * 1.98;
    pos.xy = vec2(0.0, ${f(JOINT.hip)}) + rot2(pos.xy - vec2(0.0, ${f(JOINT.hip)}), hip);
    norm.xy = rot2(norm.xy, hip);
  } else if (part == ${PART.skirt}) {
    // The skirt swings a little with the steps and lies over the lap when sitting.
    float below = smoothstep(0.78, 0.45, pos.y);
    float swing = below * (walk * 0.16 * legR.x * sign(pos.z) + sit * 1.62);
    pos.xy = vec2(0.0, ${f(JOINT.hip)}) + rot2(pos.xy - vec2(0.0, ${f(JOINT.hip)}), swing);
    norm.xy = rot2(norm.xy, swing);
  } else if (${part(PART.armL, PART.armR)}) {
    bool right = part == ${PART.armR};
    float side = right ? 1.0 : -1.0;
    float still = (1.0 - carry) * (1.0 - eat);
    // Shoulder and elbow angles forward, how far the arm turns in over the chest, and out from the side.
    float upper = -walk * still * 0.42 * (right ? legR.x : legL.x) + 0.03 * breathe;
    float lower = 0.14 + walk * still * 0.3 + sit * still * 0.35;
    float inward = 0.0, out_ = 0.06 + sit * still * 0.1;
    upper += sit * still * 0.55;
    upper += carry * 0.45;
    lower += carry * 1.02;
    if (right) {
      // The spoon goes from the bowl to the mouth and back.
      float bite = smoothstep(-0.2, 0.75, sin(t * 1.5));
      upper += eat * mix(0.4, 0.98, bite);
      lower += eat * mix(1.05, 1.82, bite);
      inward += eat * mix(0.55, 0.6, bite);
      upper += talk * (0.32 + 0.2 * sin(t * 2.7));
      lower += talk * (0.95 + 0.35 * sin(t * 3.9 + 1.0));
      out_ += talk * 0.12 * sin(t * 1.9);
      upper = mix(upper, 2.75, wave);
      lower = mix(lower, 0.3, wave);
      out_ = mix(out_, 0.25 + 0.4 * sin(u_time * 9.0), wave);
    } else {
      upper += eat * 0.36;
      lower += eat * 1.1;
      inward += eat * 0.5;
      upper += talk * (0.2 + 0.1 * sin(t * 2.1));
      lower += talk * (0.75 + 0.25 * sin(t * 3.1));
    }
    upper *= 1.0 - sleep;
    vec3 at = vec3(0.0, ${f(JOINT.shoulder)}, side * ${f(JOINT.shoulderZ)});
    bend(pos, norm, ${f(JOINT.elbow)}, lower * (1.0 - 0.8 * sleep));
    vec3 p = pos - at;
    p.xy = rot2(p.xy, upper);
    norm.xy = rot2(norm.xy, upper);
    // Positive lifts the hand away from the body whichever way the arm points.
    float lift = -side * out_ * (upper > 1.6 ? -1.0 : 1.0);
    p.yz = rot2(p.yz, lift);
    norm.yz = rot2(norm.yz, lift);
    p.xz = rot2(p.xz, -side * inward);
    norm.xz = rot2(norm.xz, -side * inward);
    pos = at + p;
  } else if (${part(PART.head, PART.hair, PART.longHair, PART.bun, PART.beard, PART.straw, PART.cap)}) {
    vec3 at = vec3(0.0, ${f(JOINT.neck)}, 0.0);
    vec3 p = (pos - at) * (1.0 + 0.3 * child);
    // Nodding along while listening, down to the bowl while eating, about while speaking.
    float nod = listen * 0.07 * sin(t * 3.0) * step(0.2, sin(t * 0.9)) - eat * 0.16 + talk * 0.05 * sin(t * 2.3);
    float turn = i_pose.w + talk * 0.1 * sin(t * 1.3) + sleep * 0.35 * (seed > 0.5 ? 1.0 : -1.0);
    p.xy = rot2(p.xy, nod);
    norm.xy = rot2(norm.xy, nod);
    p.xz = rot2(p.xz, turn);
    norm.xz = rot2(norm.xz, turn);
    pos = at + p;
  }

  if (part == ${PART.bed}) {
    if (zone == ${ZONE.blanket}) pos.y *= 1.0 + 0.04 * breathe;
  } else {
    // Sitting drops the hips to the floor; walking bobs, twice a cycle.
    pos.y += -sit * 0.53 + walk * 0.016 * cos(phase * 4.0 * PI) - walk * 0.012;
    // Lying on the back, head towards -X.
    float lie = sleep * 0.5 * PI;
    pos.xy = rot2(pos.xy - vec2(0.0, 0.8 * sleep), lie) + vec2(0.0, 0.2 * sleep);
    norm.xy = rot2(norm.xy, lie);
  }
  pos *= has ? i_self.x : 0.0;

  float cy = cos(i_place.w), sy = sin(i_place.w);
  vec3 world = vec3(pos.x * cy - pos.z * sy, pos.y, pos.x * sy + pos.z * cy) + i_place.xyz;
  vec3 n = normalize(vec3(norm.x * cy - norm.z * sy, norm.y, norm.x * sy + norm.z * cy));
  v_rel = world - u_eye;
  gl_Position = u_viewProj * vec4(v_rel, 1.0);

  uint light = uint(i_self.y + 0.5) & 255u;
  v_norm = n;
  v_kind = ivec2(part, zone);
  v_look = uvec4(uvec3(i_look.xyz + 0.5), flags);
  v_amb = mix(0.76, 1.0, n.y * 0.5 + 0.5) * AMBIENT;
  v_sun = sunLight(n, light);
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
in vec3 v_tint;
in vec3 v_sun;
in float v_amb;
in float v_lid;
flat in ivec2 v_kind;
flat in uvec4 v_look;
out vec4 o_color;

const vec3 SKIN[6] = vec3[6](
  vec3(0.95, 0.80, 0.70), vec3(0.89, 0.70, 0.56), vec3(0.78, 0.57, 0.41),
  vec3(0.64, 0.44, 0.30), vec3(0.48, 0.32, 0.22), vec3(0.35, 0.23, 0.16));
const vec3 HAIR[6] = vec3[6](
  vec3(0.13, 0.11, 0.11), vec3(0.27, 0.18, 0.12), vec3(0.45, 0.28, 0.15),
  vec3(0.66, 0.35, 0.16), vec3(0.83, 0.67, 0.40), vec3(0.72, 0.70, 0.67));

vec3 rgb(uint c) { return vec3(uvec3(c >> 16u, c >> 8u, c) & 255u) / 255.0; }

vec3 coat(int part, float y, vec3 cloth, vec3 accent, bool stripes, bool inside) {
  vec3 c = cloth;
  bool arm = ${part(PART.armL, PART.armR)};
  if (stripes && part != ${PART.skirt}) c = mix(c, accent, step(0.62, fract(y * 13.0)) * 0.85);
  if (arm) return mix(c, accent, step(y, 0.715));                              // cuffs
  if (part == ${PART.skirt}) return mix(c, accent, smoothstep(0.345, 0.335, y)) * (inside ? 0.35 : 1.0); // its hem and lining
  c = mix(c, accent, step(1.135, y) + step(y, 0.63));                          // collar and hem
  return mix(c, vec3(0.20, 0.15, 0.11), step(0.80, y) * step(y, 0.85));        // belt
}

void main() {
  int part = v_kind.x, zone = v_kind.y;
  uint flags = v_look.w;
  vec3 cloth = rgb(v_look.x), accent = rgb(v_look.z), c;
  if (zone == ${ZONE.skin}) c = SKIN[int(flags & 7u)];
  else if (zone == ${ZONE.coat}) {
    bool inside = v_local.y < 0.305 && length(v_local.xz / vec2(0.2, 0.235)) < 0.96;
    c = coat(part, v_local.y, cloth, accent, (flags & 8192u) != 0u, inside);
  }
  else if (zone == ${ZONE.legs}) c = rgb(v_look.y);
  else if (zone == ${ZONE.shoe}) c = vec3(0.25, 0.18, 0.13);
  else if (zone == ${ZONE.hair}) c = HAIR[int((flags >> 3u) & 7u)];
  else if (zone == ${ZONE.eye}) c = mix(vec3(0.10, 0.08, 0.08), SKIN[int(flags & 7u)] * 0.6, v_lid);
  else if (zone == ${ZONE.mouth}) c = SKIN[int(flags & 7u)] * vec3(0.62, 0.36, 0.36);
  else if (zone == ${ZONE.straw}) c = mix(vec3(0.85, 0.70, 0.40), accent, step(1.525, v_local.y) * step(v_local.y, 1.56));
  else if (zone == ${ZONE.cap}) c = mix(accent, cloth, step(1.51, v_local.y));
  else if (zone == ${ZONE.leather}) c = vec3(0.43, 0.29, 0.18);
  else if (zone == ${ZONE.wood}) c = vec3(0.62, 0.45, 0.27) * (0.86 + 0.14 * step(0.14, fract(v_local.y * 15.0)));
  else if (zone == ${ZONE.clay}) c = v_norm.y > 0.6 ? vec3(0.83, 0.66, 0.38) : vec3(0.60, 0.34, 0.24);
  else if (zone == ${ZONE.blanket}) c = mix(cloth, accent, step(0.8, fract(v_local.x * 4.0)));
  else c = vec3(0.85, 0.81, 0.72);

  vec3 n = normalize(v_norm);
  c *= 1.0 + 0.08 * pow(1.0 - abs(dot(n, normalize(-v_rel))), 2.5);
  #ifdef LINEAR
  c = pow(max(c, vec3(0.0)), vec3(2.2));
  #endif
  vec3 tint = max(v_tint, heldGlow(v_rel));
  vec3 light = v_amb * tint + v_sun * sunShadow(v_rel);
  vec3 lit = c * light;
  if (zone == ${ZONE.eye}) lit += light * (0.45 * smoothstep(0.955, 0.985, dot(n, normalize(normalize(-v_rel) + vec3(0.0, 0.45, 0.0)))) * (1.0 - v_lid));
  o_color = vec4(applyFog(lit, v_rel), 1.0);
}
`;
