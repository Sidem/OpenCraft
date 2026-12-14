// Block texture depth & normal maps: derives a seamless per-layer RGBA8 relief texture array (`R,G` tangent normal,
// `B` normalised height/depth, `A` relief strength) from the composed block atlas, plus the GLSL helpers that apply
// depth-driven lighting (sun, sky/ambient micro-cavity, held torches) and depth-following snow cover so ores, dirt,
// grass, sand ripples and farmland furrows stay legible even under heavy snow. Presentation only.
// To tune: relief slope, snow accumulation thresholds, or bump strength constants below.

/** Dedicated WebGL texture unit for the block relief/depth array (units 0..11 are owned by other passes). */
export const RELIEF_UNIT = 12;

/** Minimum per-layer height std-dev before relief activates (keeps flat solid colours and glass smooth). */
const MIN_STD = 0.007;
/** Layer std-dev where relief reaches full strength (lets subtle sand waves read cleanly without clipping ores). */
const FULL_STD = 0.048;

function clampByte(v: number): number {
  return v <= 0 ? 0 : v >= 255 ? 255 : Math.round(v);
}

function smoothstep(edge0: number, edge1: number, x: number): number {
  const t = Math.max(0, Math.min(1, (x - edge0) / (edge1 - edge0)));
  return t * t * (3 - 2 * t);
}

/** One separable toroidal `[1, 2, 1] / 4` blur pass from `src` into `dst` using `tmp`. */
function blurPass(src: Float32Array, tmp: Float32Array, dst: Float32Array, size: number): void {
  const pow2 = (size & (size - 1)) === 0;
  const mask = size - 1;
  for (let y = 0; y < size; y++) {
    const row = y * size;
    for (let x = 0; x < size; x++) {
      const xm = pow2 ? (x - 1) & mask : (x + size - 1) % size;
      const xp = pow2 ? (x + 1) & mask : (x + 1) % size;
      tmp[row + x] = (src[row + xm] + src[row + x] * 2 + src[row + xp]) * 0.25;
    }
  }
  for (let y = 0; y < size; y++) {
    const ym = (pow2 ? (y - 1) & mask : (y + size - 1) % size) * size;
    const y0 = y * size;
    const yp = (pow2 ? (y + 1) & mask : (y + 1) % size) * size;
    for (let x = 0; x < size; x++) {
      dst[y0 + x] = (tmp[ym + x] + tmp[y0 + x] * 2 + tmp[yp + x]) * 0.25;
    }
  }
}

interface Scratch {
  raw: Float32Array;
  smooth: Float32Array;
  broad: Float32Array;
  tmp: Float32Array;
}

function makeScratch(count: number): Scratch {
  return {
    raw: new Float32Array(count),
    smooth: new Float32Array(count),
    broad: new Float32Array(count),
    tmp: new Float32Array(count),
  };
}

function computeLayer(src: Uint8Array, srcOff: number, dst: Uint8Array, dstOff: number, size: number, sc: Scratch): void {
  const count = size * size;
  let mr = 0, mg = 0, mb = 0, opaque = 0;
  for (let i = 0; i < count; i++) {
    const o = srcOff + i * 4;
    if (src[o + 3] >= 128) {
      mr += src[o];
      mg += src[o + 1];
      mb += src[o + 2];
      opaque++;
    }
  }
  if (opaque < 16) {
    for (let i = 0; i < count; i++) {
      const o = dstOff + i * 4;
      dst[o] = 128; dst[o + 1] = 128; dst[o + 2] = 128; dst[o + 3] = 0;
    }
    return;
  }
  mr /= opaque;
  mg /= opaque;
  mb /= opaque;

  // Height combines perceptual luminance (cracks/troughs dark, ridges/crests bright) with chroma deviation
  // orthogonal to luminance so coloured mineral veins (copper, iron, uranium, bauxite) gain sculpted relief.
  const { raw, smooth, broad, tmp } = sc;
  let sum = 0;
  for (let i = 0; i < count; i++) {
    const o = srcOff + i * 4;
    if (src[o + 3] < 128) {
      raw[i] = -1;
      continue;
    }
    const r = src[o], g = src[o + 1], b = src[o + 2];
    const lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255;
    const dr = r - mr, dg = g - mg, db = b - mb;
    const dlum = 0.299 * dr + 0.587 * dg + 0.114 * db;
    const cr = dr - dlum, cg = dg - dlum, cb = db - dlum;
    const chroma = Math.sqrt(cr * cr + cg * cg + cb * cb) / 255;
    const v = lum + 0.55 * chroma;
    raw[i] = v;
    sum += v;
  }
  const mean = sum / opaque;
  let varSum = 0;
  for (let i = 0; i < count; i++) {
    if (raw[i] < 0) {
      raw[i] = mean;
    } else {
      const d = raw[i] - mean;
      varSum += d * d;
    }
  }
  const std = Math.sqrt(varSum / opaque);
  const strength = smoothstep(MIN_STD, FULL_STD, std);
  if (strength < 0.01) {
    for (let i = 0; i < count; i++) {
      const o = dstOff + i * 4;
      dst[o] = 128; dst[o + 1] = 128; dst[o + 2] = 128; dst[o + 3] = 0;
    }
    return;
  }

  // Normalise per-layer height around 0.5 so subtle textures (sand ripples) and high-contrast ones (ores) both fill 0..1.
  const invSpan = 0.5 / Math.max(std * 2.35, 0.055);
  for (let i = 0; i < count; i++) {
    const h = 0.5 + (raw[i] - mean) * invSpan;
    raw[i] = h < 0 ? 0 : h > 1 ? 1 : h;
  }

  // Multi-scale filtering: `smooth` preserves fine dirt/grass grain & cracks; `broad` captures sand waves & ore masses.
  blurPass(raw, tmp, smooth, size);
  blurPass(smooth, tmp, broad, size);
  blurPass(broad, tmp, raw, size); // reuse `raw` for 3-pass broad height

  const pow2 = (size & (size - 1)) === 0;
  const mask = size - 1;
  const slope = (size >= 64 ? 2.8 : 2.1) * strength;
  const strengthByte = clampByte(strength * 255);
  const step2 = size >= 32 ? 2 : 1;

  for (let y = 0; y < size; y++) {
    const ym1 = (pow2 ? (y - 1) & mask : (y + size - 1) % size) * size;
    const y0 = y * size;
    const yp1 = (pow2 ? (y + 1) & mask : (y + 1) % size) * size;
    const ym2 = (pow2 ? (y - step2) & mask : (y + size - step2) % size) * size;
    const yp2 = (pow2 ? (y + step2) & mask : (y + step2) % size) * size;
    for (let x = 0; x < size; x++) {
      const xm1 = pow2 ? (x - 1) & mask : (x + size - 1) % size;
      const xp1 = pow2 ? (x + 1) & mask : (x + 1) % size;
      const xm2 = pow2 ? (x - step2) & mask : (x + size - step2) % size;
      const xp2 = pow2 ? (x + step2) & mask : (x + step2) % size;

      // Fine Sobel gradient on `smooth` + broad Sobel gradient on `raw` (3-pass blurred height).
      const fx = (smooth[ym1 + xp1] + 2 * smooth[y0 + xp1] + smooth[yp1 + xp1]
        - smooth[ym1 + xm1] - 2 * smooth[y0 + xm1] - smooth[yp1 + xm1]) * 0.25;
      const fy = (smooth[yp1 + xm1] + 2 * smooth[yp1 + x] + smooth[yp1 + xp1]
        - smooth[ym1 + xm1] - 2 * smooth[ym1 + x] - smooth[ym1 + xp1]) * 0.25;
      const bx = (raw[ym2 + xp2] + 2 * raw[y0 + xp2] + raw[yp2 + xp2]
        - raw[ym2 + xm2] - 2 * raw[y0 + xm2] - raw[yp2 + xm2]) * 0.25;
      const by = (raw[yp2 + xm2] + 2 * raw[yp2 + x] + raw[yp2 + xp2]
        - raw[ym2 + xm2] - 2 * raw[ym2 + x] - raw[ym2 + xp2]) * 0.25;

      const gx = fx * 0.58 + bx * 0.42;
      const gy = fy * 0.58 + by * 0.42;
      const vx = -gx * slope;
      const vy = -gy * slope;
      const invLen = 1 / Math.sqrt(vx * vx + vy * vy + 1);
      const h = smooth[y0 + x] * 0.52 + raw[y0 + x] * 0.48;

      const o = dstOff + (y0 + x) * 4;
      dst[o] = clampByte((vx * invLen * 0.5 + 0.5) * 255);
      dst[o + 1] = clampByte((vy * invLen * 0.5 + 0.5) * 255);
      dst[o + 2] = clampByte(h * 255);
      dst[o + 3] = strengthByte;
    }
  }
}

/** Builds a packed RGBA8 relief/depth+normal texture array matching `pixels` (`layers` tiles of `size` × `size`). */
export function buildDepthMaps(pixels: Uint8Array, size: number, layers: number): Uint8Array {
  const layerBytes = size * size * 4;
  const out = new Uint8Array(layers * layerBytes);
  const sc = makeScratch(size * size);
  for (let l = 0; l < layers; l++) {
    computeLayer(pixels, l * layerBytes, out, l * layerBytes, size, sc);
  }
  return out;
}

/** Builds one `size` × `size` RGBA8 relief/depth+normal tile (for single-layer updates like `paintLayer`). */
export function buildLayerDepthMap(layerPixels: Uint8Array, size: number): Uint8Array {
  const out = new Uint8Array(size * size * 4);
  computeLayer(layerPixels, 0, out, 0, size, makeScratch(size * size));
  return out;
}

/**
 * GLSL helpers for terrain depth-map lighting and snow relief (`litFrag` under `#ifdef TERRAIN`):
 * - Transforms tangent-space normal `(nx, ny, nz)` through the tile's `turnUv` matrix and face `(T, B, N)` basis.
 * - Shapes snow accumulation by the underlying texture's depth map (`h`) so troughs fill first and ridges/veins/waves
 *   stay legible under snow, while preserving sculpted snow normals for directional sun, ambient and torch lighting.
 */
export const RELIEF_GLSL = /* glsl */ `
uniform sampler2DArray u_relief; // R,G: tangent normal xy, B: normalised height/depth, A: relief strength
uniform vec3 u_sunDir; // live sun/moon direction for per-fragment depth-map lighting

#ifndef SHAPED
const vec3 RELIEF_N[8] = vec3[8](
  vec3(1, 0, 0), vec3(-1, 0, 0), vec3(0, 1, 0), vec3(0, -1, 0),
  vec3(0, 0, 1), vec3(0, 0, -1), vec3(0, 0.7, 0), vec3(0, 0.7, 0)
);
const vec3 RELIEF_T[8] = vec3[8](
  vec3(0, 0, -1), vec3(0, 0, 1), vec3(1, 0, 0), vec3(1, 0, 0),
  vec3(1, 0, 0), vec3(-1, 0, 0), vec3(1, 0, 0), vec3(0, 0, 1)
);
const vec3 RELIEF_B[8] = vec3[8](
  vec3(0, -1, 0), vec3(0, -1, 0), vec3(0, 0, 1), vec3(0, 0, -1),
  vec3(0, -1, 0), vec3(0, -1, 0), vec3(0, -1, 0), vec3(0, -1, 0)
);

// Perturbed world-space normal from the depth map, accounting for per-block tile rotation/mirroring (turnM).
vec3 reliefWorldNormal(uint face, vec2 nt, mat2 turnM, float scale) {
  if (face >= 6u || scale <= 0.001) return RELIEF_N[face];
  vec2 ft = (transpose(turnM) * nt) * scale;
  float len2 = dot(ft, ft);
  if (len2 > 0.75) ft *= inversesqrt(len2) * 0.866;
  float nz = sqrt(max(0.0, 1.0 - dot(ft, ft)));
  return normalize(RELIEF_T[face] * ft.x + RELIEF_B[face] * ft.y + RELIEF_N[face] * nz);
}

// Modulates held torch/fire light by the perturbed surface normal so cave walls and ore seams show 3D relief.
vec3 reliefHeldGlow(vec3 rel, vec3 worldN, vec3 faceN, float reliefAmt) {
  float g = 0.0;
  for (int i = 0; i < HELD_LIGHTS; i++) {
    float w = u_held[i].w;
    if (w <= 0.001) break;
    vec3 toL = u_held[i].xyz - rel;
    float d = length(toL);
    float f = clamp((1.0 - d / w) * 1.6, 0.0, 1.0);
    float dirBoost = 1.0;
    if (reliefAmt > 0.001 && d > 0.02) {
      vec3 ldir = toL / d;
      float nd = clamp(dot(worldN, ldir), 0.0, 1.0);
      float fd = max(dot(faceN, ldir), 0.15);
      dirBoost = mix(1.0, clamp(0.65 + 0.65 * (nd / max(fd, 0.35)), 0.55, 1.45), reliefAmt * 0.65);
    }
    g = max(g, f * f * dirBoost);
  }
  return (g * BLOCK_LIGHT + CAVE_FLOOR) * LAMP_KEEP;
}
#endif

// Applies depth-map snow accumulation to albedo rgb and returns the effective snow coverage (0..1).
float applyDepthSnow(inout vec3 rgb, float cover, float h, float strength) {
  if (cover <= 0.001) return 0.0;
  float rh = mix(0.5, h, strength);
  // Troughs & crevices (low rh) collect snow first; ridges, ore veins, sand crests & grass tips resist longer.
  float valleySnow = smoothstep(rh * 0.62 - 0.08, rh * 0.62 + 0.36, cover);
  // Even at full snow cover, protruding ridges keep subtle underlying contrast instead of turning flat white.
  float snowMix = mix(cover * 0.88, valleySnow * mix(0.94, 0.62, smoothstep(0.54, 0.94, rh)), strength);
  // Cool shadowed snow in hollows vs bright crisp white on raised crests.
  vec3 snowCol = mix(vec3(0.76, 0.83, 0.93), vec3(0.95, 0.97, 1.0), smoothstep(0.12, 0.88, rh));
#ifdef LINEAR
  snowCol = snowCol * snowCol;
#endif
  rgb = mix(rgb, snowCol, snowMix);
  return snowMix;
}
`;
