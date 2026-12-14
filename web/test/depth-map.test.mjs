// Tests for block texture depth & normal map generation (web/src/render/depth-map.ts), run with `node --test web/test`.

import assert from 'node:assert/strict';
import test from 'node:test';
import { buildDepthMaps, buildLayerDepthMap, RELIEF_UNIT } from '../src/render/depth-map.ts';

function makeSolid(size, r, g, b, a = 255) {
  const buf = new Uint8Array(size * size * 4);
  for (let i = 0; i < size * size; i++) {
    buf[i * 4] = r; buf[i * 4 + 1] = g; buf[i * 4 + 2] = b; buf[i * 4 + 3] = a;
  }
  return buf;
}

test('flat uniform textures produce neutral normals and zero relief strength', () => {
  const flat = makeSolid(32, 160, 160, 160);
  const out = buildLayerDepthMap(flat, 32);
  assert.equal(out.length, 32 * 32 * 4);
  for (let i = 0; i < 32 * 32; i++) {
    assert.equal(out[i * 4], 128, 'nx neutral');
    assert.equal(out[i * 4 + 1], 128, 'ny neutral');
    assert.equal(out[i * 4 + 2], 128, 'height mid');
    assert.equal(out[i * 4 + 3], 0, 'zero strength on flat texture');
  }
  assert.equal(RELIEF_UNIT, 12);
});

test('sand-like sinusoidal ripples produce clear crests, troughs, opposing slopes, and wrap seamlessly', () => {
  const size = 64;
  const sand = new Uint8Array(size * size * 4);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const wave = Math.sin((x / size) * Math.PI * 4); // 2 full horizontal waves across tile
      const v = Math.round(210 + wave * 18); // subtle pale-sand wave contrast
      const o = (y * size + x) * 4;
      sand[o] = v; sand[o + 1] = Math.round(v * 0.92); sand[o + 2] = Math.round(v * 0.72); sand[o + 3] = 255;
    }
  }
  const out = buildLayerDepthMap(sand, size);
  const at = (x, y) => {
    const o = (y * size + x) * 4;
    return { nx: out[o], ny: out[o + 1], h: out[o + 2], s: out[o + 3] };
  };
  const crest = at(8, 16);   // sin(pi/2) = +1
  const trough = at(24, 16); // sin(3pi/2) = -1
  const rising = at(0, 16);  // dH/dx > 0 -> normal tilts -x (nx < 128)
  const falling = at(16, 16); // dH/dx < 0 -> normal tilts +x (nx > 128)

  assert.ok(crest.s > 180, `sand ripples get strong relief (${crest.s})`);
  assert.ok(crest.h > trough.h + 80, `crest (${crest.h}) well above trough (${trough.h})`);
  assert.ok(rising.nx < 115, `rising slope tilts -x (${rising.nx})`);
  assert.ok(falling.nx > 140, `falling slope tilts +x (${falling.nx})`);
  assert.equal(rising.ny, 128, 'horizontal wave has neutral ny');
  // Toroidal wrap seam: x=0 matches x=size/2 (one full wave period away) with no edge discontinuity.
  assert.equal(at(0, 16).nx, at(32, 16).nx, 'wave wraps seamlessly across tile boundary');
});

test('ore-like coloured mineral veins gain depth relief even at matched stone luminance', () => {
  const size = 32;
  // Mid-grey stone (128, 128, 128) with an isoluminant green malachite band in the centre (66, 178, 80 -> lum ~128).
  const ore = makeSolid(size, 128, 128, 128);
  for (let y = 10; y < 22; y++) {
    for (let x = 10; x < 22; x++) {
      const o = (y * size + x) * 4;
      ore[o] = 66; ore[o + 1] = 178; ore[o + 2] = 80; ore[o + 3] = 255;
    }
  }
  const out = buildLayerDepthMap(ore, size);
  const stoneH = out[(2 * size + 2) * 4 + 2];
  const veinH = out[(16 * size + 16) * 4 + 2];
  const strength = out[(16 * size + 16) * 4 + 3];
  assert.ok(strength > 150, `chroma vein activates relief (${strength})`);
  assert.ok(veinH > stoneH + 60, `mineral vein (${veinH}) stands proud of stone (${stoneH})`);
});

test('buildDepthMaps handles multi-layer stacks including transparent cutouts cleanly', () => {
  const size = 16;
  const layerBytes = size * size * 4;
  const stack = new Uint8Array(layerBytes * 2);
  stack.set(makeSolid(size, 0, 0, 0, 0), 0); // empty transparent layer
  const noisy = makeSolid(size, 120, 100, 80, 255);
  for (let i = 0; i < size * size; i++) {
    noisy[i * 4] = i % 2 === 0 ? 90 : 150;
  }
  stack.set(noisy, layerBytes);
  const out = buildDepthMaps(stack, size, 2);
  assert.equal(out.length, stack.length);
  assert.equal(out[3], 0, 'transparent layer stays neutral');
  assert.ok(out[layerBytes + 3] > 180, 'textured second layer has active relief');
});
