// GLSL ES 3.00 sources (the boxes' vertex shader is in box-glsl.ts, the trees' in shaped.ts; `SHAPED` is their
// fragment variant: no turning tiles, a canopy textured along its triangle's main axis). `CUTOUT` is defined for the alpha-tested (leaves) variant only, so the
// opaque pass never contains `discard` and keeps early-z. `TERRAIN` (chunk meshes only) adds a
// gentle world-anchored shift in tone across blocks; texels are always sampled exactly as drawn, so
// the pixel art stays crisp. Repetition is broken by alternates per block (the mesher) and, for natural layers,
// by turning each block's tile in place (`turnUv`, engine `block/turn.rs`), which keeps greedy quads merged.
// `WATER` is the translucent liquid variant (render/water.ts); its GLSL lives in water-glsl.ts.
import { RELIEF_GLSL } from './depth-map';
import { SHADOW_GLSL } from './shadow-glsl';
import { WATER_FRAG, WATER_FRAG_DECL, WATER_VERT, WATER_VERT_DECL } from './water-glsl';

export const TERRAIN_TINT_PERIOD = 256;
/** Smooth 2D value-noise helper shared by litFrag (terrain cubes) and shapedVert (per-vertex for small shaped quads). */
export const TERRAIN_FIELD = /* glsl */ `
float terrainHash(vec2 p) {
  return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
// Smooth value noise with 'cells' lattice cells per period, so it wraps with u_worldOrigin.
float terrainField(vec2 p, float cells) {
  vec2 cell = floor(p), f = fract(p);
  f = f * f * (3.0 - 2.0 * f);
  float a = terrainHash(mod(cell, cells)), b = terrainHash(mod(cell + vec2(1, 0), cells));
  float c = terrainHash(mod(cell + vec2(0, 1), cells)), d = terrainHash(mod(cell + vec2(1, 1), cells));
  return mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
}
`;
/** The texture unit of the self-light array (`u_glow`); 1 and 2 belong to the rain mask and the clouds. */
export const GLOW_UNIT = 4;
/** Dynamic point lights the shader can show at once: up to 4 held torches + up to 12 fire lights (engine `held_light::MAX_LIGHTS`). */
export const HELD_LIGHT_SLOTS = 16;

export const FOG = /* glsl */ `
uniform vec3 u_fogColor;
uniform vec2 u_fog; // start, end (world units from the camera)
vec3 applyFog(vec3 col, vec3 rel) {
  float f = clamp((length(rel) - u_fog.x) / (u_fog.y - u_fog.x), 0.0, 1.0);
  return mix(col, u_fogColor, f * f);
}
`;

// `u_lightMix` (shadow-glsl.ts): the sky's ambient share and the sun's, which shadows change; unset (zero) it falls back
// to the shares before shadows. Lamps and the cave floor are scaled back up by `LAMP_KEEP`, so a weaker sky never dims them.
const LAMP_COLOUR = /* glsl */ `
#ifdef LINEAR
const vec3 BLOCK_LIGHT = vec3(1.55, 0.88, 0.36);
const float CAVE_FLOOR = 0.008;
#else
const vec3 BLOCK_LIGHT = vec3(1.1, 0.88, 0.6);
const float CAVE_FLOOR = 0.05;
#endif
uniform highp vec3 u_lightMix;
#ifdef LINEAR
#define AMBIENT (u_lightMix.x > 0.0 ? u_lightMix.x : 0.64)
#define DIRECT (u_lightMix.x > 0.0 ? u_lightMix.y : 0.44)
#define LAMP_KEEP (0.64 / AMBIENT)
#else
#define AMBIENT (u_lightMix.x > 0.0 ? u_lightMix.x : 0.8)
#define DIRECT (u_lightMix.x > 0.0 ? u_lightMix.y : 0.34)
#define LAMP_KEEP (0.8 / AMBIENT)
#endif
`;

// The lights players hold (engine held_light.rs; render/held-light.ts fills the uniform): a torch in a hand lights what
// is near it, in the lamps' colour, as bright as the baked light there or brighter. Added per fragment, not per vertex,
// because one merged quad can span the whole lit circle.
export const HELD_LIGHT = /* glsl */ `
${LAMP_COLOUR}
const int HELD_LIGHTS = ${HELD_LIGHT_SLOTS};
uniform vec4 u_held[HELD_LIGHTS]; // camera-relative x, y, z and the reach in blocks (0: no light)
vec3 heldGlow(vec3 rel) {
  float g = 0.0;
  for (int i = 0; i < HELD_LIGHTS; i++) {
    float w = u_held[i].w;
    if (w <= 0.001) break;
    float f = clamp((1.0 - length(rel - u_held[i].xyz) / w) * 1.6, 0.0, 1.0);
    g = max(g, f * f);
  }
  return (g * BLOCK_LIGHT + CAVE_FLOOR) * LAMP_KEEP;
}
`;

// The colour of a cell's light (sky light | block light << 4, each 0..15, from light.rs), shared by the
// terrain and the instanced boxes so machines and items are lit like the ground beside them. Each sky
// light level below 15 dims by a fifth; block light (lamps) is warm and fades a little more gently;
// caves keep a faint floor. That light is the ambient part (`AMBIENT` of a face's shade); `sunLight` adds
// the sun (the moon at night) on top, in its own colour, to faces turned towards it and only where the
// sky reaches, so a low sun still lights the slopes facing it gold while the rest falls into shade.
export const LIGHT = /* glsl */ `
${LAMP_COLOUR}
uniform vec3 u_sunDir; // towards the sun by day, the moon by night (render/sky.ts)
uniform vec3 u_direct; // that light's colour and strength
// log2(0.8) = -0.321928095, log2(0.84) = -0.251538767: single-instruction exp2 instead of pow().
#ifdef LINEAR
#define SKY_DECAY -0.58
#define LAMP_DECAY -0.45
#else
#define SKY_DECAY -0.321928095
#define LAMP_DECAY -0.251538767
#endif
vec3 lightTint(uint light, vec3 skyLight) {
  float sky = exp2((15.0 - float(light & 15u)) * SKY_DECAY);
  float lamp = exp2((15.0 - float(light >> 4u)) * LAMP_DECAY) * step(1.0, float(light >> 4u));
  return max(sky * skyLight, lamp * BLOCK_LIGHT * LAMP_KEEP) + CAVE_FLOOR * LAMP_KEEP;
}
// Without shadow maps the sky light stands in for shade (squared, so the sun fades fast under cover); with them it only
// keeps the sun out of caves and deep cover, and the cascades (sunShadow in the fragment shader) cast the rest.
vec3 sunReach(uint light) {
  float sky = exp2((15.0 - float(light & 15u)) * -0.321928095);
  float reach = u_lightMix.z > 0.5 ? smoothstep(0.0, 0.5, sky) : sky * sky;
  return u_direct * (DIRECT * reach);
}
vec3 sunLight(vec3 n, uint light) {
  return sunReach(light) * max(dot(n, u_sunDir), 0.0);
}
`;

export const chunkVert = /* glsl */ `#version 300 es
#ifdef MULTI_DRAW
#extension GL_ANGLE_multi_draw : require
#endif
precision highp float;
precision highp int;

layout(location = 0) in uint a_vert;
layout(location = 1) in uvec4 a_light; // .x = sky | block<<4, .y = paint | (layer>>9)<<5, .z = r | g<<4, .w = b | skyTint<<4 (GFX-RGB)

uniform mat4 u_viewProj;
#ifdef MULTI_DRAW
uniform vec4 u_drawOffset[128]; // .xyz = chunk origin - eye, .w = packed (mx&7 | (my&7)<<3 | (mz&7)<<6)
#else
uniform vec3 u_offset; // chunk origin minus camera position
uniform vec3 u_worldOrigin; // chunk origin modulo the tint's 256-block period
#endif
uniform vec3 u_skyLight; // daylight colour (render/sky.ts)

out vec3 v_uvl;
out float v_light;
out vec3 v_sun;
out vec3 v_tint;
out vec3 v_rel;
out vec2 v_ground;
out vec2 v_open; // how much open sky this vertex has (0..1) and 1 on an upward face: where rain wets and snow lies
#ifndef WATER
flat out uint v_paintId;
flat out uint v_seasonRole;
flat out uint v_face;
out vec3 v_sunBase;
uniform uvec4 u_turns[32]; // two bits per layer (2048 layers): how its blocks may turn (engine block/turn.rs)
uniform uvec4 u_seasonMask[32]; // two bits per layer: 0 none, 1 grass, 2 woodland, 3 flower
uniform vec4 u_wind; // (dirX, dirZ, strength, phase) shared with GrassPass & shapedVert for saplings
// The face's offset in world tile cells (xy), its plane and side (z), and how it may turn (w): 0 not, 1 mirror,
// 2 mirror and flip upside down, 3 any of eight ways.
flat out vec4 v_turn;
#else
${WATER_VERT_DECL}
#endif

// Faces +X, -X, +Y, -Y, +Z, -Z, then a plant's two diagonal quads (lit mostly from above).
#ifdef LINEAR
const float FACE_SHADE[8] = float[8](0.55, 0.55, 1.0, 0.31, 0.76, 0.76, 0.83, 0.83);
const float AO_CURVE[4] = float[4](0.25, 0.46, 0.72, 1.0);
#else
const float FACE_SHADE[8] = float[8](0.72, 0.72, 1.0, 0.52, 0.86, 0.86, 0.9, 0.9);
const float AO_CURVE[4] = float[4](0.40, 0.60, 0.80, 1.0);
#endif
const vec3 FACE_NORMAL[8] = vec3[8](vec3(1, 0, 0), vec3(-1, 0, 0), vec3(0, 1, 0), vec3(0, -1, 0), vec3(0, 0, 1),
                                    vec3(0, 0, -1), vec3(0, 0.7, 0), vec3(0, 0.7, 0));
// Stained-glass sky tints matching light/rgb.rs SKY_TINT_IDX (0 clear, 1..13 chromatic hues).
const vec3 SKY_TINT[16] = vec3[16](
  vec3(1.00, 1.00, 1.00), vec3(1.00, 0.36, 0.32), vec3(0.38, 0.94, 0.42), vec3(1.00, 0.90, 0.34),
  vec3(0.34, 0.58, 1.00), vec3(1.00, 0.60, 0.26), vec3(0.80, 0.44, 1.00), vec3(0.30, 0.92, 0.98),
  vec3(0.72, 0.98, 0.32), vec3(1.00, 0.68, 0.78), vec3(0.58, 0.84, 1.00), vec3(0.80, 0.56, 0.38),
  vec3(0.82, 0.26, 0.38), vec3(0.28, 0.42, 0.86), vec3(1.00, 1.00, 1.00), vec3(1.00, 1.00, 1.00)
);
${LIGHT}
vec3 lightTintRgb(uvec4 l4, vec3 skyLight) {
  float sky = exp2((15.0 - float(l4.x & 15u)) * SKY_DECAY);
  uint bl = l4.x >> 4u;
  float lamp = exp2((15.0 - float(bl)) * LAMP_DECAY) * step(1.0, float(bl));
  vec3 skyCol = sky * skyLight;
  uint st = l4.w >> 4u;
  if (st > 0u) {
    vec3 stc = SKY_TINT[st];
#ifdef LINEAR
    stc = stc * stc;
#endif
    skyCol *= stc;
  }
  uint r = l4.z & 15u, g = l4.z >> 4u, b = l4.w & 15u;
#ifdef LINEAR
  vec3 rgb = vec3(float(r), float(g), float(b)) / 15.0;
  vec3 lampCol = (r | g | b) == 0u ? BLOCK_LIGHT : (rgb * rgb) * 1.55;
#else
  vec3 lampCol = (r | g | b) == 0u ? BLOCK_LIGHT : vec3(float(r), float(g), float(b)) * (1.1 / 15.0);
#endif
  return max(skyCol, lamp * lampCol * LAMP_KEEP) + CAVE_FLOOR * LAMP_KEEP;
}
// UVs come from the position, so merged quads tile their texture (wrap = REPEAT).
vec2 faceUv(uint face, vec3 p) {
  if (face == 0u) return vec2(-p.z, -p.y);
  if (face == 1u) return vec2(p.z, -p.y);
  if (face == 2u) return p.xz;
  if (face == 3u) return vec2(p.x, -p.z);
  if (face == 4u) return vec2(p.x, -p.y);
  if (face == 5u) return vec2(-p.x, -p.y);
  if (face == 6u) return vec2(p.x, -p.y);
  return vec2(p.z, -p.y);
}
void main() {
#ifdef MULTI_DRAW
  vec4 dOff = u_drawOffset[gl_DrawID];
  vec3 offset = dOff.xyz;
  uint po = uint(dOff.w);
  vec3 worldOrigin = vec3(float(po & 7u), float((po >> 3u) & 7u), float((po >> 6u) & 7u)) * 32.0;
#else
  vec3 offset = u_offset;
  vec3 worldOrigin = u_worldOrigin;
#endif
  vec3 p = vec3(float(a_vert & 63u), float((a_vert >> 6u) & 63u), float((a_vert >> 12u) & 63u));
  uint face = (a_vert >> 18u) & 7u;
  uint ao = (a_vert >> 21u) & 3u;
#ifdef WATER
${WATER_VERT}
#endif

  vec2 uv = faceUv(face, p);

#ifdef WATER
  v_uvl = vec3(uv, u_waterLayer);
  v_light = FACE_SHADE[face];
  v_sun = vec3(0.0);
#else
  uint light = a_light.x;
  uint li = (a_vert >> 23u) | ((a_light.y >> 5u) << 9u);
  v_paintId = a_light.y & 31u;
  v_uvl = vec3(uv, float(li));
  v_light = (face >= 6u ? 0.84 : FACE_SHADE[face]) * AMBIENT * AO_CURVE[ao];
  v_face = face;
  v_sunBase = sunReach(light) * AO_CURVE[ao];
  if ((a_light.w >> 4u) > 0u) v_sunBase *= SKY_TINT[a_light.w >> 4u];
  v_sun = v_sunBase * max(dot(FACE_NORMAL[face], u_sunDir), 0.0);
  // How this layer may turn, and what the hash in turnUv reads; every vertex of a quad agrees.
  vec3 w = worldOrigin + p;
  float plane = face < 2u ? w.x : (face < 4u ? w.y : w.z);
  uint tw = li >> 4u;
  uint how = li < 2048u ? ((u_turns[tw >> 2u][tw & 3u] >> ((li & 15u) * 2u)) & 3u) : 0u;
  v_seasonRole = li < 2048u ? ((u_seasonMask[tw >> 2u][tw & 3u] >> ((li & 15u) * 2u)) & 3u) : 0u;
  v_turn = vec4(faceUv(face, worldOrigin), plane * 8.0 + float(face), float(how));
  // Sway sapling tops (face >= 6, ao == 3; torches emit block light 14 in their own cell and stay rigid).
  if (face >= 6u && ao == 3u && (light >> 4u) < 14u) {
    vec2 wdir = u_wind.xy;
    vec2 wperp = vec2(-wdir.y, wdir.x);
    float gust = sin(dot(w.xz, wdir) * 0.28 - u_wind.w) * 0.65
               + sin(dot(w.xz, wdir * 0.7 + wperp * 0.7) * 0.54 - u_wind.w * 1.45) * 0.35;
    vec2 disp = (wdir * (0.18 * u_wind.z * (0.55 + 0.55 * gust)) + wperp * (0.04 * gust * u_wind.z));
    vec3 fRel = offset + p;
    if (abs(fRel.y + 1.62) < 1.35) {
      float fd = length(fRel.xz);
      disp += (fRel.xz / max(fd, 0.05)) * smoothstep(0.95, 0.15, fd) * 0.26;
    }
    p.xz += disp;
    p.y -= min(0.12, dot(disp, disp) * 0.35);
  }
#endif
  v_tint = lightTintRgb(a_light, u_skyLight);
  v_rel = offset + p;
  v_ground = (worldOrigin + p).xz;
  v_open = vec2(clamp(float(a_light.x & 15u) - 12.0, 0.0, 3.0) / 3.0, face == 2u ? 1.0 : 0.0);
  gl_Position = u_viewProj * vec4(v_rel, 1.0);
}
`;

export const litFrag = /* glsl */ `#version 300 es
precision highp float;
precision highp int;
precision highp sampler2DArray;

uniform sampler2DArray u_tex;
uniform sampler2DArray u_glow; // self-light 0..1 a texel (art pack): lit as if by itself, whatever the daylight
${FOG}
${HELD_LIGHT}
${SHADOW_GLSL}
in vec3 v_uvl;
in float v_light;
in vec3 v_sun;
in vec3 v_tint;
in vec3 v_rel;
out vec4 o_color;

#ifdef BOXES
uniform bool u_mesh;
in vec3 v_meshColor;
in float v_meshGlow;
in float v_haze; // 0 for a beacon, which the fog doesn't hide
in vec4 v_beacon; // a tinted beacon's colour and 1 (a flat light, whatever the texture), else 0
uniform vec4 u_ghost; // a see-through pass (render/boxes.ts drawGhost): tint and opacity; opacity 0 draws solid
uniform vec2 u_xray; // the X-ray pass (drawXray): its radius in blocks (0: not that pass) and where the fade starts, as a share
#endif
#ifdef TERRAIN
${RELIEF_GLSL}
#ifdef SHAPED
in float v_field;
#else
in vec2 v_ground;
flat in uint v_face;
in vec3 v_sunBase;
${TERRAIN_FIELD}
#endif
in vec2 v_open;
flat in uint v_paintId;
flat in uint v_seasonRole;
uniform vec2 u_ground; // wet ground and snow cover, 0..1 (render/precip.ts)
uniform vec3 u_colourPalette[17]; // 0 = unpainted, 1..=16 = surface paint hues (engine colour/mod.rs)
uniform vec4 u_seasonGround[3]; // [0] grass tint, [1] woodland tint, [2] (budding, flowerCover, 0, 0)
#ifndef SHAPED
flat in vec4 v_turn;
uint turnHash(ivec3 c) {
  uvec3 u = uvec3(c + 4096);
  uint h = (u.x * 0x8da6b343u) ^ (u.y * 0xd8163841u) ^ (u.z * 0xcb1ab31fu);
  h ^= h >> 16u;
  h *= 0x7feb352du;
  h ^= h >> 15u;
  h *= 0x846ca68bu;
  return h ^ (h >> 16u);
}
// A turning block's tile in one of its orientations, picked by the block's cell; the gradients turn with it so the
// mip level stays the same across block edges. Also returns the tile's 2×2 orientation matrix for normal mapping.
vec2 turnUv(vec2 uv, inout vec2 dx, inout vec2 dy, out mat2 turnM) {
  if (v_turn.w == 0.0) { turnM = mat2(1.0); return uv; }
  vec2 cell = floor(uv);
  uint h = turnHash(ivec3(cell + v_turn.xy, v_turn.z));
  mat2 m = mat2((h & 1u) == 1u ? -1.0 : 1.0, 0.0, 0.0, 1.0);
  if (v_turn.w > 2.5) {
    uint r = (h >> 1u) & 3u;
    vec2 cs = r == 0u ? vec2(1, 0) : (r == 1u ? vec2(0, 1) : (r == 2u ? vec2(-1, 0) : vec2(0, -1)));
    m = mat2(cs.x, cs.y, -cs.y, cs.x) * m;
  } else if (v_turn.w > 1.5 && (h & 2u) == 2u) {
    m[1][1] = -1.0;
  }
  dx = m * dx;
  dy = m * dy;
  turnM = m;
  return cell + 0.5 + m * (uv - cell - 0.5);
}
#endif
#endif
#ifdef SHAPED
// Branches and leaf cards (render/shaped.ts); cards round off and scale with spring buds.
in vec2 v_card;
flat in uint v_leafMeta;
in float v_leafHash;
in float v_bud;
uniform vec4 u_seasonFoliage[30];
float cardMask() {
  if (v_card.x < 0.0) return 1.0;
  vec2 d = (v_card * 2.0 - 1.0) / max(v_bud, 0.35);
  return 1.0 - smoothstep(0.8, 1.0, dot(d, d));
}
#endif
#ifdef WATER
${WATER_FRAG_DECL}
#endif

void main() {
#if !defined(CUTOUT) && !(defined(TERRAIN) && !defined(SHAPED))
  vec3 tint = max(v_tint, heldGlow(v_rel));
#endif
#ifdef WATER
${WATER_FRAG}
#else
  vec3 uvl = v_uvl;
#if defined(TERRAIN) && !defined(SHAPED)
  vec2 dx = dFdx(uvl.xy), dy = dFdy(uvl.xy);
  mat2 turnM;
  uvl.xy = turnUv(uvl.xy, dx, dy, turnM);
  vec4 c = textureGrad(u_tex, uvl, dx, dy);
#else
  vec4 c = texture(u_tex, uvl);
#endif
#ifdef BOXES
  if (u_mesh) {
    float grain = 0.90 + 0.18 * dot(c.rgb, vec3(0.299, 0.587, 0.114));
#ifdef LINEAR
    c = vec4(v_meshColor * grain, 1.0);
#else
    c = vec4(pow(max(v_meshColor, vec3(0.0)), vec3(1.0 / 2.2)) * grain, 1.0);
#endif
  }
#endif
#ifdef SHAPED
  c.a *= cardMask();
#endif
#ifdef CUTOUT
  if (c.a < 0.5) discard;
#if !(defined(TERRAIN) && !defined(SHAPED))
  vec3 tint = max(v_tint, heldGlow(v_rel));
#endif
#endif
#ifdef TERRAIN
  if (v_paintId > 0u && v_paintId < 17u) {
    vec3 paint = u_colourPalette[v_paintId];
    float lum = dot(c.rgb, vec3(0.299, 0.587, 0.114));
    float k = clamp(lum / 0.58, 0.25, 1.45);
    c.rgb = k <= 1.0 ? paint * k : mix(paint, vec3(1.0), clamp((k - 1.0) * 0.55, 0.0, 0.55));
  }
  // Patches of about 16 and 64 blocks, a few percent brighter and warmer or darker and cooler.
#ifdef SHAPED
  float field = v_field;
#else
  float field = terrainField(v_ground / 16.0, ${TERRAIN_TINT_PERIOD / 16}.0) * 0.65
              + terrainField(v_ground / 64.0, ${TERRAIN_TINT_PERIOD / 64}.0) * 0.35;
#endif
  c.rgb *= mix(vec3(0.93, 0.96, 1.0), vec3(1.05, 1.03, 0.95), field);
#ifdef SHAPED
  if ((v_leafMeta & 32u) != 0u) {
    uint sp = v_leafMeta & 15u;
    float lum = dot(c.rgb, vec3(0.299, 0.587, 0.114));
    if ((v_leafMeta & 16u) != 0u) {
      vec3 lc = u_seasonFoliage[20u + sp].rgb;
      if (lc.r >= 0.0) c.rgb = clamp(lc * mix(vec3(0.88, 0.94, 0.96), vec3(1.12, 1.04, 0.92), v_leafHash) * lum, 0.0, 1.0);
    } else {
      vec4 la = u_seasonFoliage[sp], lb = u_seasonFoliage[10u + sp];
      if (la.w > 0.001) {
        vec3 target = mix(la.rgb, lb.rgb, clamp(field * 0.58 + v_leafHash * 0.52 - 0.06, 0.0, 1.0));
        c.rgb = mix(c.rgb, clamp(target * lum, 0.0, 1.0), clamp(la.w + (field - 0.5) * 0.96 * la.w * (1.0 - la.w), 0.0, 1.0));
      }
    }
  }
#endif
  if (v_seasonRole == 1u) {
    c.rgb = mix(c.rgb, clamp(c.rgb * u_seasonGround[0].rgb, 0.0, 1.0), smoothstep(-0.02, 0.08, c.g - c.r * 0.88) * u_seasonGround[0].w);
  } else if (v_seasonRole == 2u) {
    c.rgb = clamp(c.rgb * u_seasonGround[1].rgb, 0.0, 1.0);
  }
  // Rain darkens the ground that sees the sky; snow follows the block's depth map so ores, dirt, grass, sand
  // ripples and farmland furrows remain legible instead of turning uniform white.
  c.rgb *= 1.0 - 0.3 * u_ground.x * v_open.x;
  float cover = smoothstep(field * 0.7, field * 0.7 + 0.3, u_ground.y) * v_open.x * v_open.y;
#ifndef SHAPED
  vec4 relMap = textureGrad(u_relief, uvl, dx, dy);
  float snowMix = applyDepthSnow(c.rgb, cover, relMap.b, relMap.a);
#else
  vec4 relMap = texture(u_relief, uvl);
  float snowMix = applyDepthSnow(c.rgb, cover, relMap.b, v_card.x < 0.0 ? relMap.a : 0.0);
#endif
#endif
  float litAmbient = v_light;
  vec3 sun = v_sun;
#if defined(TERRAIN) && !defined(SHAPED)
  float reliefFade = 1.0 - smoothstep(42.0, 74.0, length(v_rel));
  float reliefStr = (v_face < 6u ? relMap.a : 0.0) * reliefFade;
  vec3 faceN = RELIEF_N[v_face];
  vec3 worldN = reliefWorldNormal(v_face, relMap.rg * 2.0 - 1.0, turnM, mix(1.0, 0.82, snowMix) * reliefFade);
  vec3 tint = max(v_tint, reliefHeldGlow(v_rel, worldN, faceN, reliefStr));
  if (v_face < 6u && reliefStr > 0.001) {
    float faceLit = smoothstep(-0.08, 0.14, dot(faceN, u_sunDir));
    float bumpDot = max(dot(worldN, u_sunDir), 0.0) * faceLit;
    float spec = 0.0;
    if (snowMix > 0.01) {
      float rl = length(v_rel);
      vec3 hv = rl > 1e-4 ? u_sunDir - v_rel / rl : u_sunDir;
      float hl = length(hv);
      if (hl > 1e-4) spec = pow(max(dot(worldN, hv / hl), 0.0), 18.0) * snowMix * faceLit * reliefFade * 0.16;
    }
    sun = mix(v_sun, v_sunBase * (bumpDot + spec), reliefFade);
    float cavity = mix(0.84, 1.12, relMap.b);
    float skySlope = 1.0 + (worldN.y - faceN.y) * 0.28 + (dot(worldN, u_sunDir) - dot(faceN, u_sunDir)) * mix(0.14, 0.26, snowMix);
    litAmbient = v_light * mix(1.0, clamp(cavity * skySlope, 0.68, 1.32), reliefStr);
  }
#elif defined(TERRAIN) && defined(SHAPED)
  if (v_card.x < 0.0) {
    float reliefFade = 1.0 - smoothstep(42.0, 74.0, length(v_rel));
    litAmbient = v_light * mix(1.0, mix(0.88, 1.10, relMap.b), relMap.a * reliefFade);
  }
#endif
#ifdef BOXES
  vec3 hazed = v_rel * v_haze;
#else
  vec3 hazed = v_rel;
#endif
#if defined(SHAPED) && defined(CUTOUT)
  float glow = 0.0;
#elif defined(TERRAIN) && !defined(SHAPED)
  float glow = textureGrad(u_glow, uvl, dx, dy).r;
#else
  float glow = texture(u_glow, uvl).r;
#endif
  #ifdef BOXES
  if (u_mesh) glow = v_meshGlow; // a mesh's own glow comes from its material (box-glsl.ts), not the art pack
  #endif
  // A self-lit texel is brighter than any lit one, hottest where its colour is strongest, so a lamp reads as giving
  // light even at noon (its halo, render/halos.ts, does the rest).
#ifdef LINEAR
  vec3 shown = mix(c.rgb * (litAmbient * tint + sun * sunShadow(v_rel)), c.rgb * 1.25 + c.rgb * c.rgb * 0.65, glow);
#else
  vec3 shown = mix(c.rgb * (litAmbient * tint + sun * sunShadow(v_rel)), c.rgb * 1.2 + c.rgb * c.rgb * 0.75, glow);
#endif
#ifdef BOXES
  shown = mix(shown, v_beacon.rgb, v_beacon.a);
#endif
#ifdef TRANSLUCENT
  o_color = vec4(applyFog(shown, hazed), c.a);
#else
  o_color = vec4(applyFog(shown, hazed), 1.0);
#endif
#ifdef BOXES
  if (u_xray.x > 0.0) {
    // X-ray goggles (render/boxes.ts drawXray): what sits behind the ground is unlit, so draw it flat in the texture's
    // own colours, tinted, and fade it out towards the radius so the edge is soft.
    float edge = 1.0 - smoothstep(u_xray.x * u_xray.y, u_xray.x, length(v_rel));
    o_color = vec4(mix(c.rgb * 0.9, u_ghost.rgb, 0.4), u_ghost.a * edge);
  } else if (u_ghost.a > 0.0) o_color = vec4(mix(o_color.rgb, u_ghost.rgb, 0.4), u_ghost.a);
#endif
#endif
}
`;
