// Breath-of-the-Wild inspired GLSL for the 22-bone skinned player avatar (`avatars.ts`).
// Vertex shader performs smooth 4-bone LBS skinning, anatomical per-phalanx finger curling (relaxed, item cup, tool
// wrap, clenched fist) and smooth eyelid blinking. Fragment shader applies soft-stepped wrapped cel lighting, warm
// subsurface skin terminator, Fresnel rim lighting, anisotropic hair sheen, procedural stylized eyes and tunic trim.

import { BIND, BONE, MAT } from './avatar-geo';
import { FOG, HELD_LIGHT, LIGHT } from './shaders';
import { SHADOW_GLSL } from './shadow-glsl';

const f = (n: number): string => n.toFixed(4);
const handL = BIND[BONE.handL]!;
const handR = BIND[BONE.handR]!;

export const AVATAR_VERT = /* glsl */ `#version 300 es
precision highp float;
precision highp int;

layout(location = 0) in vec3 a_pos;
layout(location = 1) in vec3 a_norm;
layout(location = 2) in vec4 a_joints;
layout(location = 3) in vec4 a_weights;
layout(location = 4) in vec4 a_uvMat;  // u, v, materialId, unused
layout(location = 5) in vec4 a_extra;  // ao, partBit, fingerCode, aux (fingerT or blinkDrop)

uniform mat4 u_viewProj;
uniform vec4 u_bones[66]; // 22 bones * 3 affine rows
uniform vec4 u_meta[2];   // [0]: light, blink, gripL, gripR | [1]: curlL, curlR, partMask, time
uniform vec3 u_skyLight;
${LIGHT}

out vec3 v_norm;
out vec3 v_rel;
out vec2 v_uv;
out float v_ao;
out float v_blink;
out vec3 v_tint;
out float v_sky;
flat out int v_mat;

vec2 rot2(vec2 p, float a) {
  float c = cos(a), s = sin(a);
  return vec2(p.x * c - p.y * s, p.x * s + p.y * c);
}

// Smoothly bends a finger vertex around a horizontal Z hinge at (pivX, pivY) when below pivY.
void bendFinger(inout vec3 p, inout vec3 n, float pivX, float pivY, float angle) {
  float k = smoothstep(pivY + 0.008, pivY - 0.008, p.y);
  float a = angle * k;
  vec2 d = p.xy - vec2(pivX, pivY);
  p.xy = vec2(pivX, pivY) + rot2(d, a);
  n.xy = rot2(n.xy, a);
}

// Transforms a bind-pose point & normal by one 3x4 affine bone matrix.
void applyBone(int j, vec3 p, vec3 n, out vec3 outP, out vec3 outN) {
  int o = j * 3;
  vec4 r0 = u_bones[o], r1 = u_bones[o + 1], r2 = u_bones[o + 2];
  vec4 p4 = vec4(p, 1.0);
  outP = vec3(dot(r0, p4), dot(r1, p4), dot(r2, p4));
  outN = vec3(dot(r0.xyz, n), dot(r1.xyz, n), dot(r2.xyz, n));
}

void main() {
  int partBit = int(a_extra.y + 0.5);
  int mask = int(u_meta[1].z + 0.5);
  if ((partBit & mask) == 0) {
    gl_Position = vec4(0.0, 0.0, 2.0, 1.0);
    v_norm = vec3(0.0, 1.0, 0.0); v_rel = vec3(0.0); v_uv = vec2(0.0);
    v_ao = 1.0; v_blink = 0.0; v_tint = vec3(1.0); v_sky = 1.0; v_mat = 0;
    return;
  }

  vec3 pos = a_pos;
  vec3 norm = a_norm;
  int mat = int(a_uvMat.z + 0.5);
  float blink = u_meta[0].y;

  // Smooth anatomical finger curling in bind-pose hand-local space before hand bone skinning!
  float fCode = a_extra.z;
  if (abs(fCode) > 0.5) {
    float side = fCode > 0.0 ? 1.0 : -1.0;
    int fid = int(abs(fCode) + 0.5);
    vec3 handOrigin = side > 0.0
      ? vec3(${f(handR[0])}, ${f(handR[1])}, ${f(handR[2])})
      : vec3(${f(handL[0])}, ${f(handL[1])}, ${f(handL[2])});
    vec3 lp = pos - handOrigin;
    float mode = side > 0.0 ? u_meta[0].w : u_meta[0].z;
    float curl = side > 0.0 ? u_meta[1].y : u_meta[1].x;

    if (fid == 1) {
      // Opposable thumb: bend distal IP first, then CMC opposition for pinch, shaft/tool wrap, cradle, or fist!
      float oppose, flex;
      if (mode > 2.5) {
        // Edge pinch (GRIP_PINCH): thumb opposes clearly inward across the top rail of a flat slab/belt!
        float open = clamp(curl, 0.0, 1.0);
        oppose = mix(0.76, 0.54, open);
        flex = mix(0.68, 0.46, open);
      } else if (mode > 1.5) {
        // Shaft / tool wrap (GRIP_TOOL): aperture scales smoothly to shaft thickness (curl = 1.0 for thin tools).
        float k = mix(0.72, 1.0, clamp(curl, 0.0, 1.0));
        oppose = 0.92 * k;
        flex = 0.95 * k;
      } else if (mode > 0.5) {
        oppose = 0.42;
        flex = 0.36;
      } else {
        oppose = 0.22 + 0.76 * curl;
        flex = 0.16 + 0.85 * curl;
      }
      float t = a_extra.w;
      vec3 root = vec3(-side * 0.008, -0.028, -0.032);
      vec3 ip = vec3(-side * 0.015, -0.064, -0.056);
      float k2 = smoothstep(0.45, 0.85, t);
      vec3 d2 = lp - ip;
      d2.xy = rot2(d2.xy, -side * flex * 0.72 * k2);
      norm.xy = rot2(norm.xy, -side * flex * 0.72 * k2);
      lp = ip + d2;
      float k1 = smoothstep(0.0, 0.45, t);
      vec3 d = lp - root;
      d.xz = rot2(d.xz, -side * oppose * 0.90 * k1);
      norm.xz = rot2(norm.xz, -side * oppose * 0.90 * k1);
      d.xy = rot2(d.xy, -side * flex * 0.65 * k1);
      norm.xy = rot2(norm.xy, -side * flex * 0.65 * k1);
      lp = root + d;
    } else {
      // 4 fingers (index=2..pinky=5): resting cascade -> item cradle -> shaft/tool wrap -> edge pinch -> tight fist!
      float idx = float(fid - 2);
      float yRoot = fid == 2 ? -0.077 : (fid == 3 ? -0.081 : (fid == 4 ? -0.079 : -0.073));
      float fLen  = fid == 2 ?  0.082 : (fid == 3 ?  0.091 : (fid == 4 ?  0.084 :  0.068));
      float mcp, pip, dip;
      if (mode > 2.5) {
        // Edge pinch (GRIP_PINCH): fingers extend cleanly underneath a flat slab/belt to support its bottom face!
        float open = clamp(curl, 0.0, 1.0);
        mcp = mix(0.36, 0.16, open) + 0.04 * idx;
        pip = mix(0.32, 0.18, open) + 0.03 * idx;
        dip = mix(0.20, 0.12, open);
      } else if (mode > 1.5) {
        // Shaft / tool wrap (GRIP_TOOL): closed cylindrical fist scaled cleanly to shaft thickness (curl)!
        float k = mix(0.68, 1.0, clamp(curl, 0.0, 1.0));
        mcp = (1.18 + 0.05 * idx) * k;
        pip = (1.25 + 0.04 * idx) * k;
        dip = 0.88 * k;
      } else if (mode > 0.5) {
        // Item cradle: gently cupped palm & fingers hugging the outer-lower side and bottom edge of a carried block!
        mcp = 0.42 + 0.06 * idx;
        pip = 0.48 + 0.05 * idx;
        dip = 0.32;
      } else {
        // Bare hand: graceful relaxed cascade at rest, clenching cleanly into a real fist as curl -> 1.
        mcp = (0.16 + 0.09 * idx) + (1.28 - 0.05 * idx) * curl;
        pip = (0.24 + 0.08 * idx) + 1.24 * curl;
        dip = (0.14 + 0.04 * idx) + 0.78 * curl;
      }
      // Bend distal-to-proximal (DIP -> PIP -> MCP) so each joint evaluates at its exact bind-pose Y!
      float sgn = -side;
      bendFinger(lp, norm, -side * 0.004, yRoot - fLen * 0.72, sgn * dip);
      bendFinger(lp, norm, -side * 0.004, yRoot - fLen * 0.40, sgn * pip);
      bendFinger(lp, norm, -side * 0.004, yRoot, sgn * mcp);
    }
    pos = handOrigin + lp;
  }

  // Smooth upper-eyelid blink closure on eye & lash vertices.
  if ((mat == ${MAT.eyeIris} || mat == ${MAT.eyelid}) && blink > 0.001) {
    float drop = blink * a_extra.w;
    pos.y = mix(pos.y, 1.644, drop * 0.88);
  }

  // 4-bone Linear Blend Skinning.
  ivec4 ji = ivec4(a_joints + 0.5);
  vec4 w = a_weights;
  vec3 sp = vec3(0.0), sn = vec3(0.0);
  vec3 tp, tn;
  if (w.x > 0.0001) { applyBone(ji.x, pos, norm, tp, tn); sp += tp * w.x; sn += tn * w.x; }
  if (w.y > 0.0001) { applyBone(ji.y, pos, norm, tp, tn); sp += tp * w.y; sn += tn * w.y; }
  if (w.z > 0.0001) { applyBone(ji.z, pos, norm, tp, tn); sp += tp * w.z; sn += tn * w.z; }
  if (w.w > 0.0001) { applyBone(ji.w, pos, norm, tp, tn); sp += tp * w.w; sn += tn * w.w; }

  uint light = uint(u_meta[0].x + 0.5) & 255u;
  v_rel = sp;
  v_norm = normalize(sn);
  v_uv = a_uvMat.xy;
  v_ao = a_extra.x;
  v_blink = blink;
  v_tint = lightTint(light, u_skyLight);
  v_sky = float(light & 15u) / 15.0;
  v_mat = mat;
  gl_Position = u_viewProj * vec4(sp, 1.0);
}
`;

export const AVATAR_FRAG = /* glsl */ `#version 300 es
precision highp float;
precision highp int;

${FOG}
${HELD_LIGHT}
${SHADOW_GLSL}

in vec3 v_norm;
in vec3 v_rel;
in vec2 v_uv;
in float v_ao;
in float v_blink;
in vec3 v_tint;
in float v_sky;
flat in int v_mat;

uniform vec3 u_skyLight;
uniform vec3 u_sunDir;
uniform vec3 u_direct;

out vec4 fragColor;

float hash21(vec2 p) {
  p = fract(p * vec2(234.34, 435.345));
  p += dot(p, p + 34.23);
  return fract(p.x * p.y);
}

void main() {
  vec3 N = normalize(v_norm);
  vec3 V = normalize(-v_rel);
  vec3 L = normalize(u_sunDir);
  float ndl = dot(N, L);
  float ndv = max(dot(N, V), 0.0);

  // Material albedo, specular/rim parameters, and procedural craft details (BotW stylized palette).
  vec3 col = vec3(0.8);
  float specStr = 0.08, specPow = 20.0, rimStr = 0.24, sssStr = 0.0;
  bool isHair = false;

  if (v_mat == ${MAT.skin} || v_mat == ${MAT.face}) {
    col = vec3(0.93, 0.72, 0.57);
    if (v_mat == ${MAT.face}) {
      // Subtle warm healthy cheek blush + crisp BotW anime mouth line & soft lower-lip shadow right on the face!
      float cheek = smoothstep(0.42, 0.22, abs(v_uv.y - 0.42)) * smoothstep(0.06, 0.16, abs(v_uv.x - 0.25)) * smoothstep(0.28, 0.16, abs(v_uv.x - 0.25));
      col = mix(col, vec3(0.95, 0.62, 0.52), cheek * 0.18);
      // Clean subtle anime mouth line at front center (u = 0.25 is -Z front, v ≈ 0.225 is y ≈ 1.581).
      float mx = (v_uv.x - 0.25) * 14.5;
      float smileCurve = 0.008 * mx * mx;
      float my = (v_uv.y - (0.222 + smileCurve)) * 42.0;
      float mouthLine = smoothstep(0.55, 0.15, abs(my)) * smoothstep(0.85, 0.45, abs(mx));
      float lowerLip = smoothstep(0.75, 0.25, abs((v_uv.y - 0.205) * 42.0)) * smoothstep(0.58, 0.20, abs(mx));
      col = mix(col, vec3(0.56, 0.30, 0.25), mouthLine * 0.68);
      col = mix(col, vec3(0.84, 0.56, 0.44), lowerLip * 0.32);
    }
    sssStr = 0.42; specStr = 0.05; rimStr = 0.26;
  } else if (v_mat == ${MAT.tunic}) {
    // Vibrant Champion's explorer teal with subtle woven canvas texture and tailored pale-gold hem & collar trim!
    float weave = (sin(v_uv.x * 160.0) * sin(v_uv.y * 120.0)) * 0.022;
    col = vec3(0.11, 0.48, 0.53) + weave;
    // Gold-cream embroidered border near tunic hem (v = 0.02..0.09) and neckline (v = 0.94..0.99)!
    float hemBand = smoothstep(0.015, 0.03, v_uv.y) * smoothstep(0.095, 0.080, v_uv.y);
    float diamond = smoothstep(0.45, 0.65, abs(fract(v_uv.x * 14.0) - 0.5) * 2.0 + abs((v_uv.y - 0.055) / 0.032));
    float neckBand = smoothstep(0.93, 0.955, v_uv.y);
    vec3 goldTrim = vec3(0.86, 0.74, 0.44);
    col = mix(col, goldTrim, clamp(hemBand * (0.45 + 0.55 * (1.0 - diamond)) + neckBand * 0.75, 0.0, 1.0));
    // Subtle vertical tunic front placket seam.
    float frontPlacket = smoothstep(0.022, 0.008, abs(v_uv.x - 0.25)) * smoothstep(0.42, 0.55, v_uv.y);
    col = mix(col, vec3(0.08, 0.34, 0.39), frontPlacket * 0.55);
    specStr = 0.07; rimStr = 0.30;
  } else if (v_mat == ${MAT.undershirt}) {
    col = vec3(0.92, 0.89, 0.81);
    specStr = 0.05; rimStr = 0.20;
  } else if (v_mat == ${MAT.trousers}) {
    float twill = sin((v_uv.x * 80.0 + v_uv.y * 110.0)) * 0.018;
    col = vec3(0.20, 0.27, 0.36) + twill;
    specStr = 0.06; rimStr = 0.22;
  } else if (v_mat == ${MAT.leather} || v_mat == ${MAT.glove}) {
    float grain = (hash21(floor(v_uv * 48.0)) - 0.5) * 0.035;
    col = (v_mat == ${MAT.glove} ? vec3(0.36, 0.21, 0.12) : vec3(0.45, 0.25, 0.14)) + grain;
    // Crisp stitched lighter edge along cuff/belt borders.
    float edge = smoothstep(0.08, 0.02, v_uv.y) + smoothstep(0.92, 0.98, v_uv.y);
    col = mix(col, vec3(0.58, 0.36, 0.21), clamp(edge, 0.0, 1.0) * 0.35);
    specStr = 0.20; specPow = 28.0; rimStr = 0.26;
  } else if (v_mat == ${MAT.leatherDark}) {
    col = vec3(0.26, 0.15, 0.09);
    specStr = 0.18; specPow = 24.0; rimStr = 0.22;
  } else if (v_mat == ${MAT.brass}) {
    col = vec3(0.88, 0.69, 0.27);
    specStr = 0.65; specPow = 42.0; rimStr = 0.38;
  } else if (v_mat == ${MAT.scarf}) {
    float wool = sin(v_uv.x * 120.0) * 0.02;
    col = vec3(0.84, 0.36, 0.14) + wool;
    float stripe = smoothstep(0.84, 0.88, v_uv.y) * smoothstep(0.96, 0.92, v_uv.y);
    col = mix(col, vec3(0.94, 0.78, 0.42), stripe * 0.8);
    specStr = 0.06; rimStr = 0.34;
  } else if (v_mat == ${MAT.hair}) {
    // Rich sunlit golden-chestnut adventurer hair with gentle organic strand tone variation!
    float strand = sin(v_uv.x * 22.0) * 0.032;
    col = mix(vec3(0.36, 0.21, 0.12), vec3(0.62, 0.39, 0.22), clamp(0.48 + 0.46 * (1.0 - v_uv.y) + strand, 0.0, 1.0));
    isHair = true; specStr = 0.30; specPow = 20.0; rimStr = 0.38;
  } else if (v_mat == ${MAT.eyeIris}) {
    // Confident, focused BotW hero eye: clean sclera, slightly upper-lidded rich cerulean-teal iris, crisp dual glints!
    if (v_blink > 0.68) {
      col = mix(vec3(0.91, 0.70, 0.55), vec3(0.14, 0.09, 0.07), smoothstep(0.35, 0.10, v_uv.y));
    } else {
      vec2 p = vec2((v_uv.x - 0.47) * 1.65, (v_uv.y - 0.54) * 1.15);
      float r = length(p);
      // Clean warm off-white sclera with soft upper-lid cast shadow.
      vec3 sclera = mix(vec3(0.97, 0.96, 0.93), vec3(0.76, 0.79, 0.86), smoothstep(0.60, 0.96, v_uv.y));
      // Deep navy-teal outer limbal ring -> vibrant cerulean-teal iris -> luminous bright lower crescent -> crisp pupil!
      vec3 irisBase = mix(vec3(0.08, 0.34, 0.48), vec3(0.28, 0.74, 0.78), smoothstep(0.22, -0.34, p.y));
      irisBase = mix(irisBase, vec3(0.04, 0.14, 0.22), smoothstep(0.30, 0.45, r));
      // Soft shadow cast by upper lash across top third of iris (classic calm heroic anime look!).
      irisBase *= mix(1.0, 0.62, smoothstep(0.58, 0.90, v_uv.y));
      vec3 eyeCol = mix(irisBase, sclera, smoothstep(0.42, 0.47, r));
      // Crisp dark pupil
      eyeCol = mix(vec3(0.04, 0.06, 0.10), eyeCol, smoothstep(0.18, 0.22, r));
      // Two crisp white specular catchlights!
      float glint1 = 1.0 - smoothstep(0.055, 0.090, length(p - vec2(-0.15, 0.12)));
      float glint2 = 1.0 - smoothstep(0.028, 0.052, length(p - vec2(0.14, -0.16)));
      eyeCol = mix(eyeCol, vec3(1.0, 0.99, 0.97), clamp(glint1 + glint2 * 0.65, 0.0, 1.0));
      // Crisp dark upper lash line.
      eyeCol = mix(eyeCol, vec3(0.10, 0.07, 0.06), smoothstep(0.82, 0.96, v_uv.y) * 0.92);
      col = eyeCol;
    }
    specStr = 0.0; rimStr = 0.04;
  } else if (v_mat == ${MAT.eyelid} || v_mat == ${MAT.brow}) {
    col = v_mat == ${MAT.eyelid} ? vec3(0.12, 0.08, 0.07) : vec3(0.26, 0.15, 0.10);
    specStr = 0.02; rimStr = 0.06;
  } else if (v_mat == ${MAT.lip}) {
    col = vec3(0.76, 0.44, 0.36);
    sssStr = 0.30; specStr = 0.08; rimStr = 0.10;
  } else if (v_mat == ${MAT.bootSole}) {
    col = vec3(0.14, 0.12, 0.11);
    specStr = 0.08; rimStr = 0.12;
  }

  // Convert sRGB material palette to linear light before shading when linear pipeline is active.
#ifdef LINEAR
  col = pow(max(col, vec3(0.0)), vec3(2.2));
#endif

  float shadow = sunShadow(v_rel);
  float skyShare = v_sky;

  // BotW soft-stepped wrapped cel shading: crisp warm sunlit band + cool atmospheric shadow band!
  float faceWrap = v_mat == ${MAT.face} || v_mat == ${MAT.eyeIris} ? 0.25 : 0.0;
  float cel = smoothstep(-0.16 - faceWrap, 0.26 + faceWrap * 0.5, ndl) * shadow;
  // Subtle warm subsurface glow right along the skin shadow terminator (signature anime/BotW skin warmth).
  float term = exp(-pow((ndl + 0.04) * 3.8, 2.0)) * shadow * sssStr;
  vec3 sssTint = vec3(0.95, 0.30, 0.16) * term * 0.22;

  // Hemisphere ambient with baked contact AO + dynamic held torch light!
  float hemi = N.y * 0.5 + 0.5;
  vec3 tint = max(v_tint, heldGlow(v_rel));
  vec3 amb = mix(vec3(0.58, 0.62, 0.72), vec3(0.94, 0.96, 1.00), hemi) * AMBIENT * tint * (0.48 + 0.52 * v_ao);

  // Direct sun contribution.
  vec3 sunCol = u_direct * DIRECT * skyShare * (cel * 0.96 + 0.10 * shadow * max(ndl, 0.0));
  vec3 lit = col * (amb + sunCol) + col * sssTint;

  // Specular highlight: anisotropic-style hair crown sheen OR clean material specular.
  vec3 H = normalize(L + V);
  if (isHair) {
    float band = exp(-pow((dot(N, H) - 0.82) * 8.0, 2.0)) * smoothstep(0.15, 0.55, N.y + 0.35);
    lit += vec3(0.95, 0.76, 0.55) * u_direct * DIRECT * skyShare * shadow * band * specStr;
  } else if (specStr > 0.01) {
    float sp = pow(max(dot(N, H), 0.0), specPow) * cel;
    lit += mix(vec3(1.0), col * 1.35, 0.35) * u_direct * DIRECT * skyShare * sp * specStr;
  }

  // Crisp BotW Fresnel Rim Light along silhouettes (attenuated in occluded hollows so back-hair tips never glow grey).
  float fresnel = pow(1.0 - ndv, 3.0);
  float sunRim = smoothstep(-0.2, 0.65, ndl) * shadow;
  vec3 rimCol = mix(u_skyLight * 0.28, u_direct * 0.92, sunRim) * skyShare;
  lit += rimCol * fresnel * rimStr * smoothstep(0.76, 0.96, v_ao);

  fragColor = vec4(applyFog(lit, v_rel), 1.0);
}
`;
