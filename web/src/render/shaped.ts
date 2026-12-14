// Branches, leaf cards and ground cover: the chunk meshes' "shaped" list (engine `mesher/shaped.rs` says how a vertex
// is packed: three u32, position, normal, light and texture together). On upload, cutout quads are partitioned once into
// contiguous sub-slices (rigid blocks, near leaves evergreen + 8 drop-hash bins, ground cover, flowers, litter, tufts,
// and far-LOD leaves evergreen + 8 drop-hash bins), so terrain.ts and shadows.ts skip hidden tufts, dormant flowers,
// inactive litter, bare winter crowns and distant ground cover and swap near/far canopies with zero remeshing (GFX-LEAF).

import { LIGHT, TERRAIN_FIELD, TERRAIN_TINT_PERIOD } from './shaders';
import type { QuadSlot, ShapedPool } from './quad-pool';

/** Evergreen species bitmask (pine 2, palm 4, redwood 7, eucalyptus 8, bamboo 9): always cover = 1.0. */
const EVERGREEN_MASK = (1 << 2) | (1 << 4) | (1 << 7) | (1 << 8) | (1 << 9);
/** Reusable upload staging buffer so partitioning shaped cutout slices allocates nothing per chunk. */
let scratch = new Uint32Array(0);
const nearCounts = new Uint32Array(8);
const farCounts = new Uint32Array(8);
const nearPos = new Uint32Array(8);
const farPos = new Uint32Array(8);

/** A chunk's shaped list on the GPU: opaque quads, partitioned cutout + far leaf slices, then translucent. */
export interface ShapedPart {
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer | null; // null when backed by a `ShapedPool` page
  slot: QuadSlot | null;
  capacity: number;
  opaque: number;
  cutout: number;
  translucent: number;
  translucentFirst: number;
  rigidFirst: number; rigid: number;
  nearFirst: number; nearEvg: number; nearDecidMask: number; nearBins: Uint32Array;
  coverFirst: number; cover: number;
  flowersFirst: number; flowers: number;
  litterFirst: number; litter: number; litterMask: number;
  tuftsFirst: number; tufts: number;
  farFirst: number; farEvg: number; farDecidMask: number; farBins: Uint32Array;
}

const dropBin = (w0: number, w1: number) => (((((w0 >>> 30) << 4) | ((w1 >>> 15) & 15)) * 45 + 13) & 63) >>> 3;

function copyQuad(dst: Uint32Array, dq: number, src: Uint32Array, sq: number): void {
  const di = dq * 12, si = sq * 12;
  for (let k = 0; k < 12; k++) dst[di + k] = src[si + k];
}

/** Uploads `words` (plus optional `farWords` far-LOD leaf cards) into `part` (in `pool` when provided, else standalone); null when empty. */
export function uploadShaped(gl: WebGL2RenderingContext, part: ShapedPart | null, quadIndex: WebGLBuffer,
  words: Uint32Array, opaque: number, cutout: number, translucent = 0,
  farWords?: Uint32Array, seasonMask?: Uint32Array, pool?: ShapedPool): ShapedPart | null {
  const farCount = farWords ? (farWords.length / 12) | 0 : 0;
  const totalQuads = opaque + cutout + farCount + translucent;
  if (totalQuads === 0) {
    if (part) deleteShaped(gl, part, pool);
    return null;
  }
  if (!part) {
    let vao: WebGLVertexArrayObject, vbo: WebGLBuffer | null = null, slot: QuadSlot | null = null;
    if (pool) {
      slot = pool.alloc(totalQuads);
      vao = pool.pages[slot.page].vao;
    } else {
      vao = gl.createVertexArray()!;
      vbo = gl.createBuffer()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribIPointer(0, 3, gl.UNSIGNED_INT, 12, 0);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, quadIndex);
      gl.bindVertexArray(null);
    }
    part = {
      vao, vbo, slot, capacity: 0, opaque: 0, cutout: 0, translucent: 0, translucentFirst: 0,
      rigidFirst: 0, rigid: 0, nearFirst: 0, nearEvg: 0, nearDecidMask: 0, nearBins: new Uint32Array(9),
      coverFirst: 0, cover: 0, flowersFirst: 0, flowers: 0, litterFirst: 0, litter: 0, litterMask: 0,
      tuftsFirst: 0, tufts: 0, farFirst: 0, farEvg: 0, farDecidMask: 0, farBins: new Uint32Array(9),
    };
  } else if (pool && part.slot && totalQuads > part.slot.cap) {
    pool.free(part.slot);
    part.slot = pool.alloc(totalQuads);
    part.vao = pool.pages[part.slot.page].vao;
  }
  const base = part.slot ? part.slot.start : 0;
  let uploadData: Uint32Array;
  if (cutout === 0 && farCount === 0) {
    uploadData = words;
    part.rigidFirst = part.nearFirst = part.coverFirst = part.flowersFirst = part.litterFirst = part.tuftsFirst = part.farFirst = base + opaque;
    part.rigid = part.nearEvg = part.nearDecidMask = part.cover = part.flowers = part.litter = part.litterMask = part.tufts = part.farEvg = part.farDecidMask = 0;
    part.nearBins.fill(0);
    part.farBins.fill(0);
    part.translucentFirst = base + opaque;
  } else {
    const need = totalQuads * 12;
    if (scratch.length < need) scratch = new Uint32Array(Math.max(need, scratch.length * 2, 4096));
    if (opaque > 0) scratch.set(words.subarray(0, opaque * 12), 0);
    nearCounts.fill(0);
    farCounts.fill(0);
    let nRigid = 0, nNearEvg = 0, nearDecidMask = 0, nCover = 0, nFlowers = 0, nLitter = 0, litterMask = 0, nTufts = 0;
    let nFarEvg = 0, farDecidMask = 0;
    const roleOf = (li: number) => (seasonMask && li < 2048 ? (seasonMask[li >>> 4] >>> ((li & 15) * 2)) & 3 : 0);

    for (let q = 0; q < cutout; q++) {
      const i = (opaque + q) * 12;
      const w0 = words[i], w1 = words[i + 1], w2 = words[i + 2];
      const kind = (w0 >>> 24) & 7;
      if (kind === 0) {
        const meta = w2 >>> 27, sp = Math.min(meta & 15, 9);
        if ((meta & 16) !== 0) { nLitter++; litterMask |= 1 << sp; }
        else if ((EVERGREEN_MASK & (1 << sp)) !== 0) nNearEvg++;
        else { nearCounts[dropBin(w0, w1)]++; nearDecidMask |= 1 << sp; }
      } else if (kind === 7 && (w0 & (1 << 30)) === 0) {
        const role = roleOf((w2 >>> 16) & 2047);
        if (role === 1) nTufts++;
        else if (role === 3) nFlowers++;
        else nCover++;
      } else {
        nRigid++;
      }
    }
    if (farWords) {
      for (let q = 0; q < farCount; q++) {
        const i = q * 12;
        const w0 = farWords[i], w1 = farWords[i + 1], w2 = farWords[i + 2];
        const sp = Math.min((w2 >>> 27) & 15, 9);
        if ((EVERGREEN_MASK & (1 << sp)) !== 0) nFarEvg++;
        else { farCounts[dropBin(w0, w1)]++; farDecidMask |= 1 << sp; }
      }
    }

    let pRigid = opaque;
    let pNearEvg = pRigid + nRigid;
    let cur = pNearEvg + nNearEvg;
    part.nearBins[0] = 0;
    for (let b = 0; b < 8; b++) { nearPos[b] = cur; cur += nearCounts[b]; part.nearBins[b + 1] = cur - (pNearEvg + nNearEvg); }
    let pCover = cur, pFlowers = pCover + nCover, pLitter = pFlowers + nFlowers, pTufts = pLitter + nLitter;
    let pFarEvg = pTufts + nTufts;
    cur = pFarEvg + nFarEvg;
    part.farBins[0] = 0;
    for (let b = 0; b < 8; b++) { farPos[b] = cur; cur += farCounts[b]; part.farBins[b + 1] = cur - (pFarEvg + nFarEvg); }

    part.rigidFirst = base + pRigid; part.rigid = nRigid;
    part.nearFirst = base + pNearEvg; part.nearEvg = nNearEvg; part.nearDecidMask = nearDecidMask;
    part.coverFirst = base + pCover; part.cover = nCover;
    part.flowersFirst = base + pFlowers; part.flowers = nFlowers;
    part.litterFirst = base + pLitter; part.litter = nLitter; part.litterMask = litterMask;
    part.tuftsFirst = base + pTufts; part.tufts = nTufts;
    part.farFirst = base + pFarEvg; part.farEvg = nFarEvg; part.farDecidMask = farDecidMask;
    part.translucentFirst = base + cur;

    for (let q = 0; q < cutout; q++) {
      const sq = opaque + q, i = sq * 12;
      const w0 = words[i], w1 = words[i + 1], w2 = words[i + 2];
      const kind = (w0 >>> 24) & 7;
      let dq: number;
      if (kind === 0) {
        const meta = w2 >>> 27, sp = Math.min(meta & 15, 9);
        if ((meta & 16) !== 0) dq = pLitter++;
        else if ((EVERGREEN_MASK & (1 << sp)) !== 0) dq = pNearEvg++;
        else dq = nearPos[dropBin(w0, w1)]++;
      } else if (kind === 7 && (w0 & (1 << 30)) === 0) {
        const role = roleOf((w2 >>> 16) & 2047);
        dq = role === 1 ? pTufts++ : role === 3 ? pFlowers++ : pCover++;
      } else {
        dq = pRigid++;
      }
      copyQuad(scratch, dq, words, sq);
    }
    if (farWords) {
      for (let q = 0; q < farCount; q++) {
        const i = q * 12;
        const w0 = farWords[i], w1 = farWords[i + 1], w2 = farWords[i + 2];
        const sp = Math.min((w2 >>> 27) & 15, 9);
        const dq = (EVERGREEN_MASK & (1 << sp)) !== 0 ? pFarEvg++ : farPos[dropBin(w0, w1)]++;
        copyQuad(scratch, dq, farWords, q);
      }
    }
    if (translucent > 0) scratch.set(words.subarray((opaque + cutout) * 12, (opaque + cutout + translucent) * 12), cur * 12);
    uploadData = scratch.subarray(0, need);
  }

  if (pool && part.slot) {
    pool.upload(part.slot, uploadData);
  } else {
    gl.bindBuffer(gl.ARRAY_BUFFER, part.vbo);
    if (uploadData.byteLength > part.capacity) {
      gl.bufferData(gl.ARRAY_BUFFER, uploadData, gl.STATIC_DRAW);
      part.capacity = uploadData.byteLength;
    } else {
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, uploadData);
    }
  }
  part.opaque = opaque;
  part.cutout = cutout;
  part.translucent = translucent;
  return part;
}

export function deleteShaped(gl: WebGL2RenderingContext, part: ShapedPart, pool?: ShapedPool): void {
  if (pool && part.slot) {
    pool.free(part.slot);
    return;
  }
  gl.deleteVertexArray(part.vao);
  if (part.vbo) gl.deleteBuffer(part.vbo);
}

// The outputs match chunkVert's (shaders.ts), so `litFrag` serves both; SHAPED adds a card's corner, from which the
// fragment shader rounds a leaf card's outline. `DEPTH_ONLY` strips lighting outputs for the shadow cascades.
export const shapedVert = /* glsl */ `#version 300 es
#ifdef MULTI_DRAW
#extension GL_ANGLE_multi_draw : require
#endif
precision highp float;
precision highp int;

layout(location = 0) in uvec3 a_vert;

uniform mat4 u_viewProj;
#ifdef MULTI_DRAW
uniform vec4 u_drawOffset[128]; // .xyz = chunk origin - eye, .w = packed (mx&7 | (my&7)<<3 | (mz&7)<<6)
#else
uniform vec3 u_offset; // chunk origin minus camera position
uniform vec3 u_worldOrigin; // chunk origin modulo the tint's period
#endif
uniform vec3 u_pivot; // a falling tree: the pivot in the part's local space (falling.ts)
uniform mat3 u_turn; // and how far it has tipped; the identity for chunks
uniform uvec4 u_seasonMask[32]; // 2 bits per layer: 0 none, 1 grass, 2 woodland, 3 flower
uniform vec4 u_seasonFoliage[30]; // 0..9 leafA, 10..19 leafB (w=cover), 20..29 litter (w=cover)
uniform vec4 u_seasonGround[3]; // [0] grass, [1] woodland, [2] (budding, flowerCover, 0, 0)
uniform vec4 u_wind; // (dirX, dirZ, strength 0..1+, integrated phase) shared with GrassPass
uniform float u_hideTufts; // 1 when 3D Lush Grass replaces flat GRASS_TUFT cutout sprites

out vec3 v_uvl;
out vec2 v_card;
out float v_bud;
#ifndef DEPTH_ONLY
uniform vec3 u_skyLight;
out float v_light;
out vec3 v_sun;
out vec3 v_tint;
out vec3 v_rel;
out float v_field;
out vec2 v_open;
flat out uint v_paintId;
flat out uint v_seasonRole;
flat out uint v_leafMeta;
out float v_leafHash;
${LIGHT}
${TERRAIN_FIELD}
vec3 octahedral(uint bits) {
  vec2 e = vec2(float(bits & 255u), float(bits >> 8u)) / 255.0 * 2.0 - 1.0;
  vec3 n = vec3(e.x, 1.0 - abs(e.x) - abs(e.y), e.y);
  if (n.y < 0.0) n.xz = (1.0 - abs(n.zx)) * vec2(n.x >= 0.0 ? 1.0 : -1.0, n.z >= 0.0 ? 1.0 : -1.0);
  return normalize(n);
}
#endif

const uint SCALE_U = 100u; // engine SHAPED_SCALE
const float SCALE = 100.0;
const int OFFSET = 2; // engine SHAPED_OFFSET
// Distance fades: full fidelity <= 64 blocks (4096); cover fades by 74 blocks (5476), canopy wind by 80 blocks (6400).
const float NEAR_D2 = 4096.0;
const float COVER_FAR_D2 = 5476.0;
const float INV_COVER_D2 = 1.0 / (COVER_FAR_D2 - NEAR_D2);
const float WIND_FAR_D2 = 6400.0;
const float INV_WIND_D2 = 1.0 / (WIND_FAR_D2 - NEAR_D2);
// Species canopy flexibility (0 oak, 1 birch, 2 pine, 3 cherry, 4 palm, 5 baobab, 6 acacia, 7 redwood, 8 eucalyptus, 9 bamboo).
const float SPECIES_FLEX[10] = float[10](0.85, 1.15, 0.55, 1.10, 1.45, 0.70, 1.05, 0.50, 1.15, 1.35);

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
  uint w0 = a_vert.x, w1 = a_vert.y, w2 = a_vert.z;
  // Split integer cell and 1/100th offset in uint math so undisplaced corners match chunkVert bit-for-bit
  // even when a driver optimizes / 100.0 to * 0.01f (closing flat-to-blob terrain seam pinholes).
  uvec3 q = uvec3(w0 & 4095u, (w0 >> 12u) & 4095u, w1 & 4095u);
  uvec3 qi = q / SCALE_U;
  vec3 p = vec3(ivec3(qi) - OFFSET) + vec3(q - qi * SCALE_U) / SCALE;
  uint kind = (w0 >> 24u) & 7u;
  uint li = (w2 >> 16u) & 2047u;
  bool rigid = (w0 & (1u << 30u)) != 0u;
  uint seasonRole = 0u;
#ifndef DEPTH_ONLY
  v_paintId = (kind == 0u || (kind == 7u && !rigid)) ? 0u : (w2 >> 27u);
  v_leafMeta = 0u;
  v_leafHash = 0.0;
#endif
  v_bud = 1.0;
  bool hidden = false;
  vec2 uv = vec2(0.0);
  v_card = vec2(-1.0);
  vec3 rel0 = offset + p;
  float dist2 = dot(rel0, rel0);
  if (kind == 0u) {
    // A leaf card: its corner, which part of the texture, and the blocks the texture spans (engine foliage.rs).
    uint b = (w1 >> 12u) & 4095u;
    vec2 corner = vec2(float(b & 1u), float((b >> 1u) & 3u) * 0.5);
    uint part = (b >> 3u) & 15u;
    uv = corner * (float(b >> 7u) / 8.0) + vec2(float(part & 3u) * 0.37, float(part >> 2u) * 0.29);
    v_card = corner;
    uint meta = w2 >> 27u;
    uint sp = min(meta & 15u, 9u);
    bool isLitter = (meta & 16u) != 0u;
    uint dropBits = ((w0 >> 30u) << 4u) | part;
    float cardHash = (float(((dropBits * 45u + 13u) & 63u)) + 0.5) / 64.0;
    float cover = isLitter ? u_seasonFoliage[20u + sp].w : u_seasonFoliage[10u + sp].w;
    if (cardHash >= cover) {
      hidden = true;
    } else if (!isLitter && cover < 0.999 && u_seasonGround[2].x > 0.01) {
      float age = clamp((cover - cardHash) / 0.22, 0.0, 1.0);
      v_bud = mix(1.0, mix(0.42, 1.0, age), u_seasonGround[2].x);
    }
#ifndef DEPTH_ONLY
    v_leafMeta = sp | (isLitter ? 16u : 0u) | 32u;
    v_leafHash = cardHash;
#endif
    // Canopy wind sway only near the camera (<= 64 blocks full, smoothly faded to 0 by 80 blocks; litter stays pinned).
    if (!hidden && !isLitter && u_wind.z > 0.001 && dist2 < WIND_FAR_D2) {
      float windFade = clamp((WIND_FAR_D2 - dist2) * INV_WIND_D2, 0.0, 1.0);
      vec3 wp = worldOrigin + p;
      vec2 wdir = u_wind.xy;
      vec2 wperp = vec2(-wdir.y, wdir.x);
      float flex = SPECIES_FLEX[sp];
      float gust = sin(dot(wp.xz, wdir) * 0.16 - u_wind.w * 0.65 + wp.y * 0.07) * 0.65
                 + sin(dot(wp.xz, wdir * 0.6 + wperp * 0.8) * 0.31 - u_wind.w * 1.15 + cardHash * 4.5) * 0.35;
      float flutter = sin(u_wind.w * 2.9 + cardHash * 6.28318 + dot(wp, vec3(0.7, 0.4, 0.5))) * (0.35 + 0.65 * corner.y);
      float wAmp = u_wind.z * flex * windFade;
      vec2 swayXZ = wdir * (0.14 * wAmp * (0.45 + 0.55 * gust))
                  + wperp * (0.045 * wAmp * gust + 0.028 * wAmp * flutter);
      float swayY = (0.022 * wAmp * flutter - 0.03 * wAmp * max(0.0, gust)) * (0.4 + 0.6 * corner.x);
      p.xz += swayXZ;
      p.y += swayY;
    }
  } else if (kind >= 1u && kind <= 3u) {
    uint a = kind - 1u;
    uv = vec2(float((w1 >> 12u) & 4095u) / 256.0, -p[a]); // around, then along the trunk
  } else if (kind >= 4u && kind <= 6u) {
    uint a = kind - 4u;
    uv = vec2(p[(a + 1u) % 3u], p[(a + 2u) % 3u]);
    uint sw = li >> 4u;
    seasonRole = li < 2048u ? ((u_seasonMask[sw >> 2u][sw & 3u] >> ((li & 15u) * 2u)) & 3u) : 0u;
  } else if (kind == 7u) {
    // Ground cover (engine mesher/cover/shape.rs) and rigid shaped blocks (bit 30 set in mesher/blocks/mod.rs):
    // 6-bit u and v in 60ths, drawn whole without the leaf-card mask.
    uint b = (w1 >> 12u) & 4095u;
    uv = vec2(float(b & 63u), float((b >> 6u) & 63u)) / 60.0;
    uint sw = li >> 4u;
    seasonRole = li < 2048u ? ((u_seasonMask[sw >> 2u][sw & 3u] >> ((li & 15u) * 2u)) & 3u) : 0u;
    if (!rigid) {
      if (dist2 >= COVER_FAR_D2 || (u_hideTufts > 0.5 && seasonRole == 1u)) {
        hidden = true;
      } else if (seasonRole == 3u && u_seasonGround[2].y < 0.999) {
        float flowerHash = (float(w2 >> 27u) + 0.5) / 32.0;
        if (flowerHash >= u_seasonGround[2].y) hidden = true;
      }
      if (!hidden) {
        float coverFade = clamp((COVER_FAR_D2 - dist2) * INV_COVER_D2, 0.0, 1.0);
        float rawH = clamp(p.y - floor(p.y + 0.002), 0.0, 1.0);
        float h = min(rawH, (1.0 - uv.y) * 0.85);
        float flex = h * h * smoothstep(0.03, 0.10, h);
        if (flex > 0.0005 && (u_wind.z > 0.001 || dist2 < 16.0)) {
          vec2 dispXZ = vec2(0.0);
          if (u_wind.z > 0.001) {
            vec2 wxz = worldOrigin.xz + p.xz;
            vec2 cellXZ = floor(wxz);
            float cHash = fract(sin(dot(cellXZ, vec2(127.1, 311.7))) * 43758.5453);
            vec2 wdir = u_wind.xy;
            vec2 wperp = vec2(-wdir.y, wdir.x);
            float gust = sin(dot(wxz, wdir) * 0.28 - u_wind.w) * 0.65
                       + sin(dot(wxz, wdir * 0.7 + wperp * 0.7) * 0.54 - u_wind.w * 1.45 + cHash * 4.0) * 0.35;
            float flutter = sin(u_wind.w * 2.3 + cHash * 6.28318) * 0.035 * (0.4 + u_wind.z);
            float supple = seasonRole == 0u ? 0.55 : 1.0;
            float wAmp = u_wind.z * (0.55 + 0.55 * gust) * supple;
            dispXZ = (wdir * (0.34 * wAmp) + wperp * (0.07 * gust * u_wind.z * supple + flutter)) * flex * coverFade;
          }
          if (dist2 < 16.0 && abs(rel0.y + 1.62) < 1.35) {
            float footDist = length(rel0.xz);
            float push = smoothstep(0.95, 0.15, footDist) * 0.42 * smoothstep(0.03, 0.25, h);
            dispXZ += (rel0.xz / max(footDist, 0.05)) * push;
          }
          p.xz += dispXZ;
          p.y -= min(h * 0.32, dot(dispXZ, dispXZ) * 0.45);
        }
        if (coverFade < 1.0) p.y -= h * (1.0 - coverFade);
      }
    }
  }
  v_uvl = vec3(uv, float(li));
  vec3 rel = offset + u_pivot + u_turn * (p - u_pivot);
#ifndef DEPTH_ONLY
  float aoT = float((w0 >> 27u) & 7u) / 7.0;
  uint light = w1 >> 24u;
  vec3 n = u_turn * octahedral(w2 & 65535u);
  vec3 n2 = n * n;
#ifdef LINEAR
  float ao = mix(0.25, 1.0, aoT * (0.72 + 0.28 * aoT));
  float shade = n2.x * 0.55 + n2.z * 0.76 + n2.y * (n.y >= 0.0 ? 1.0 : 0.31);
#else
  float ao = mix(0.4, 1.0, aoT);
  float shade = n2.x * 0.72 + n2.z * 0.86 + n2.y * (n.y >= 0.0 ? 1.0 : 0.52);
#endif
  v_light = shade * AMBIENT * ao;
  v_sun = sunLight(n, light) * ao;
  v_tint = lightTint(light, u_skyLight);
  v_rel = rel;
  v_seasonRole = seasonRole;
  if (kind == 7u && !hidden && !rigid) {
    float sky = exp2((15.0 - float(light & 15u)) * -0.321928095);
    float rawH = clamp(p.y - floor(p.y + 0.002), 0.0, 1.0);
    float h = min(rawH, (1.0 - uv.y) * 0.85);
    float rl = length(rel);
    float backLit = rl > 1e-4 ? pow(max(dot(rel / rl, u_sunDir), 0.0), 3.0) : 0.0;
    v_sun += u_direct * (backLit * smoothstep(0.04, 0.35, h) * sky * 0.28);
  }
  vec2 groundXZ = (worldOrigin + p).xz;
  v_field = terrainField(groundXZ / 16.0, ${TERRAIN_TINT_PERIOD / 16}.0) * 0.65
          + terrainField(groundXZ / 64.0, ${TERRAIN_TINT_PERIOD / 64}.0) * 0.35;
  v_open = vec2(clamp(float(light & 15u) - 12.0, 0.0, 3.0) / 3.0, smoothstep(0.45, 0.8, n.y));
#endif
  gl_Position = hidden ? vec4(2.0, 2.0, 2.0, 1.0) : u_viewProj * vec4(rel, 1.0);
}
`;
