// Linear-light conversion helpers for GFX-LINEAR: converts CPU-side sRGB sky/fog/paint colours into linear radiance
// space when hardware sRGB textures (`SRGB8_ALPHA8`) and the Khronos PBR Neutral filmic curve are active.

import type { Sky } from './sky';

type Rgb = [number, number, number];

/** Converts a single sRGB channel (or HDR value > 1) to linear light. */
export function srgbToLin(c: number): number {
  if (c <= 0) return 0;
  return c <= 0.04045 ? c / 12.92 : Math.pow((c + 0.055) / 1.055, 2.4);
}

/** Converts an RGB triple from sRGB to linear light. */
export function rgbToLin(c: readonly [number, number, number]): Rgb {
  return [srgbToLin(c[0]), srgbToLin(c[1]), srgbToLin(c[2])];
}

/** Converts a display-space `Sky` into linear radiance while keeping night skies readable and low suns golden. */
export function linearSky(s: Sky): Sky {
  const light = rgbToLin(s.light);
  // Lift deep midnight slightly in linear space so night stays readable deep blue rather than pitch black.
  const floor = 0.028 * (1 - s.day);
  const direct: Rgb = [
    Math.pow(Math.max(s.direct[0], 0), 1.9),
    Math.pow(Math.max(s.direct[1], 0), 1.9),
    Math.pow(Math.max(s.direct[2], 0), 1.9),
  ];
  return {
    ...s,
    zenith: rgbToLin(s.zenith),
    horizon: rgbToLin(s.horizon),
    light: [Math.max(light[0], floor), Math.max(light[1], floor * 1.15), Math.max(light[2], floor * 1.75)],
    direct,
  };
}

/** Converts the 17-entry RGB paint palette (`51` floats) from sRGB into linear space. */
export function linearPalette(palette: Float32Array): Float32Array {
  const out = new Float32Array(palette.length);
  for (let i = 0; i < palette.length; i++) out[i] = srgbToLin(palette[i]);
  return out;
}
