// Sun (or moon) shadows: three cascades round the camera in one depth array, drawn depth-only from the light with the
// chunk passes' own vertex shaders (terrain.ts) and the static boxes. A cascade is a square `REACH` blocks either way of
// the camera, so it doesn't depend on where the camera looks and stays valid while it stands. One is drawn again when the
// light turns by `TURN`, the camera moves `MOVE` or a chunk near it changes (`touch`), the farther two at most one a
// frame; the nearest also every other frame while leaves sway, so a still scene draws none. Each is sampled with the
// matrix it was drawn with, shifted by how far the camera has moved since, so a cached cascade stays put in the world.
// Centres snap to whole texels so edges don't crawl. Fills the shared sun light (shadow-glsl.ts `setSunLight`) every
// frame. To tune: the constants below.

import type { BoxDepth, BoxPipeline } from './boxes';
import { boxVert } from './box-glsl';
import type { ChunkMesh, ChunkMeshes } from './chunk-meshes';
import { CHUNK } from './chunk-meshes';
import { createProgram, uniforms } from './gl';
import { frustumPlanes } from './mat4';
import type { MultiDrawBatch } from './quad-pool';
import * as S from './shaders';
import { shapedVert } from './shaped';
import { CASCADES, setSunLight, SHADOW_DEPTH_FRAG, SHADOW_UNIT } from './shadow-glsl';
import type { Sky } from './sky';
import { bindTerrain, CUTOUT, drawChunks, drawLeavesCutout, OPAQUE, SHAPED_CUTOUT, SHAPED_OPAQUE, terrainProgram, type Draws, type TerrainLook, type TerrainProgram } from './terrain';

type Vec3 = readonly [number, number, number];
type Fog = { color: [number, number, number]; range: [number, number] };
/** Cached far shadow cascades do not animate wind, so their vertex pass skips wind maths completely. */
const NO_WIND = [1, 0, 0, 0] as const;

/** Half the width of each cascade in blocks, nearest first: it shadows what lies within that square round the camera. */
const REACH = [24, 80, 256] as const;
/** How far the camera may move from where a cascade was drawn before it is drawn again. */
const MOVE = [1, 8, 32] as const;
/** How far the light may turn (radians) before a cascade is drawn again: about a second of a day's sun for the nearer
 *  two, a few for the far one, whose texels are coarser. */
const TURN = [0.004, 0.004, 0.012] as const;
const SIZE = 2048;
/** Blocks along the light a cascade spans, away from the sun (its square's receivers, a little above and below) and
 *  towards it (those and the casters beyond). A low sun lays this along the ground, so it is what a frame's shadows cost
 *  at dawn: measured on `artifacts/bench/factory.ocworld`, a symmetric 384 each way tripled the nearest cascade's cost. */
const AWAY = REACH.map((r) => Math.min(384, r * 1.5 + 48));
const TOWARD = REACH.map((r) => Math.min(384, r * 1.5 + 160));
/** Below this direct light (the sun at the horizon, the moon low) nothing is cast and the cascades rest. */
const MIN_DIRECT = 0.04;
/** Depth bias in blocks, folded into each cascade's sampling matrix. */
const BIAS = 0.05;
/** Minimum ms between wind-sway refreshes of the nearest shadow cascade (~20 Hz regardless of display refresh rate). */
const SWAY_MS = 50;

interface Cascade {
  eye: [number, number, number]; // world position of the camera when drawn
  light: [number, number, number];
  mat: Float32Array; // light view-projection of positions relative to `eye`
  drawn: boolean;
  dirty: boolean;
}

export class ShadowPass {
  private tex: WebGLTexture;
  private size = 1;
  private readonly fbos: WebGLFramebuffer[] = [];
  /** Depth programs: cubes, trunks, cutout cubes, leaf cards (their per-layer tables come from the renderer). */
  readonly programs: TerrainProgram[];
  private readonly boxDepth: BoxDepth;
  private readonly cascades: Cascade[];
  private readonly list: ChunkMesh[] = [];
  private readonly planes = new Float32Array(24);
  private readonly sample = new Float32Array(16 * CASCADES);
  private lastSway = 0;

  constructor(private readonly gl: WebGL2RenderingContext, private readonly chunks: ChunkMeshes, private readonly boxes: BoxPipeline,
    private readonly batch: MultiDrawBatch) {
    for (let i = 0; i < CASCADES; i++) this.fbos.push(gl.createFramebuffer()!);
    this.tex = this.allocate(1); // every lit shader declares the sampler, so a tiny one stands in while shadows are off
    const md = !!batch.ext;
    this.programs = [
      terrainProgram(gl, S.chunkVert, SHADOW_DEPTH_FRAG, [], md),
      terrainProgram(gl, shapedVert, SHADOW_DEPTH_FRAG, ['SHAPED', 'DEPTH_ONLY'], md),
      terrainProgram(gl, S.chunkVert, SHADOW_DEPTH_FRAG, ['CUTOUT'], md),
      terrainProgram(gl, shapedVert, SHADOW_DEPTH_FRAG, ['SHAPED', 'CUTOUT', 'DEPTH_ONLY'], md),
    ];
    const prog = createProgram(gl, boxVert, SHADOW_DEPTH_FRAG, ['CUTOUT', 'BOXES', 'DEPTH_ONLY']);
    this.boxDepth = { prog, u: uniforms(gl, prog, ['u_viewProj', 'u_offset', 'u_beltScroll', 'u_round', 'u_mesh', 'u_tex'] as const) };
    this.cascades = REACH.map(() => ({ eye: [0, 0, 0], light: [0, 1, 0], mat: new Float32Array(16), drawn: false, dirty: true }));
  }

  /** The chunk at (x, y, z), in chunks, changed (a mesh or its static boxes): the cascades over it draw again. */
  touch(x: number, _y: number, z: number): void {
    const cx = x * CHUNK + CHUNK / 2, cz = z * CHUNK + CHUNK / 2;
    this.cascades.forEach((c, i) => {
      if (Math.max(Math.abs(cx - c.eye[0]), Math.abs(cz - c.eye[2])) < REACH[i] + 2 * CHUNK) c.dirty = true;
    });
  }

  /** Once a frame, before the scene: draws the cascades that need it and sets the shared sun light. `on` is the setting;
   *  `eye` is the camera's world position. Returns the draw calls made. */
  update(on: boolean, eye: Vec3, sky: Sky, fog: Fog, look: TerrainLook, beltScroll: readonly [number, number, number, number], linear = false): number {
    const want = on ? SIZE : 1;
    if (want !== this.size) {
      this.gl.deleteTexture(this.tex);
      this.tex = this.allocate(want);
      for (const c of this.cascades) c.drawn = false;
    }
    const cast = on && Math.max(...sky.direct) >= MIN_DIRECT;
    const texels = REACH.map((r) => (2 * r) / SIZE);
    if (!cast) {
      for (const c of this.cascades) c.dirty = true;
      setSunLight(on, false, this.sample, 1 / SIZE, texels, linear);
      return 0;
    }
    const light = sky.lightDir, now = performance.now();
    const sway = look.wind[2] > 0 && now - this.lastSway >= SWAY_MS;
    if (sway) this.lastSway = now;
    let calls = 0, cached = false;
    this.cascades.forEach((c, i) => {
      const moved = Math.max(Math.abs(eye[0] - c.eye[0]), Math.abs(eye[1] - c.eye[1]), Math.abs(eye[2] - c.eye[2]));
      const turned = Math.acos(Math.min(1, light[0] * c.light[0] + light[1] * c.light[1] + light[2] * c.light[2]));
      const stale = (i === 0 && sway) || !c.drawn || c.dirty || moved > MOVE[i] || turned > TURN[i];
      // One cached cascade a frame, so the far one never lands on the same frame as the middle one.
      if (!stale || (i > 0 && c.drawn && cached)) return;
      if (i > 0) cached = true;
      calls += this.draw(i, c, eye, light, sky, fog, look, beltScroll);
    });
    this.gl.bindFramebuffer(this.gl.FRAMEBUFFER, null);
    this.cascades.forEach((c, i) => samplingMatrix(this.sample, i * 16, c, eye, BIAS / (AWAY[i] + TOWARD[i])));
    setSunLight(on, true, this.sample, 1 / SIZE, texels, linear);
    return calls;
  }

  /** A depth array of `size`² a cascade, bound to `SHADOW_UNIT` with hardware comparison, its layers on the framebuffers. */
  private allocate(size: number): WebGLTexture {
    const gl = this.gl, tex = gl.createTexture()!;
    gl.activeTexture(gl.TEXTURE0 + SHADOW_UNIT);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, tex);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, gl.DEPTH_COMPONENT24, size, size, CASCADES);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
    gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL);
    gl.activeTexture(gl.TEXTURE0);
    this.fbos.forEach((fbo, i) => {
      gl.bindFramebuffer(gl.FRAMEBUFFER, fbo);
      gl.framebufferTextureLayer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, tex, 0, i);
      gl.drawBuffers([gl.NONE]);
      gl.readBuffer(gl.NONE);
    });
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.size = size;
    return tex;
  }

  private draw(i: number, c: Cascade, eye: Vec3, light: Vec3, sky: Sky, fog: Fog, look: TerrainLook,
    beltScroll: readonly [number, number, number, number]): number {
    const gl = this.gl;
    c.eye = [eye[0], eye[1], eye[2]];
    c.light = [light[0], light[1], light[2]];
    lightMatrix(c.mat, light, eye, REACH[i], TOWARD[i], AWAY[i]);
    c.drawn = true;
    c.dirty = false;
    frustumPlanes(this.planes, c.mat);
    const list = this.chunks.cull(this.list, this.planes, eye);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbos[i]);
    gl.viewport(0, 0, SIZE, SIZE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.clear(gl.DEPTH_BUFFER_BIT);
    // Both sides of every face (a slab or a belt has no back), pushed a little away from the light.
    gl.disable(gl.CULL_FACE);
    gl.enable(gl.POLYGON_OFFSET_FILL);
    gl.polygonOffset(1.5, 2);
    const at = i === 0 ? { ...look, viewProj: c.mat } : { ...look, viewProj: c.mat, wind: NO_WIND };
    const draws: Draws[] = [OPAQUE, SHAPED_OPAQUE, CUTOUT, SHAPED_CUTOUT];
    const cubePages = this.chunks.cubePool.pages.length;
    const shapedPages = this.chunks.shapedPool.pages.length;
    let calls = 0;
    this.programs.forEach((p, k) => {
      bindTerrain(gl, p, at);
      calls += k === 3
        ? drawLeavesCutout(this.batch, p, list, eye, at, shapedPages, (i + 1) as 1 | 2 | 3)[0]
        : drawChunks(this.batch, p, list, draws[k], eye, k === 1 ? shapedPages : cubePages)[0];
    });
    calls += this.boxes.drawStatic(c.mat, this.planes, eye, sky, fog, beltScroll, this.boxDepth);
    gl.disable(gl.POLYGON_OFFSET_FILL);
    gl.enable(gl.CULL_FACE);
    gl.bindVertexArray(null);
    return calls;
  }
}

/** The light's orthographic view-projection of positions relative to `eye`: `reach` blocks either way across, from
 *  `toward` blocks towards the light to `away` from it, its centre snapped to whole texels of the light's own grid. */
function lightMatrix(out: Float32Array, light: Vec3, eye: Vec3, reach: number, toward: number, away: number): void {
  const f = [-light[0], -light[1], -light[2]]; // the way the light travels
  const up = Math.abs(f[1]) > 0.99 ? [1, 0, 0] : [0, 1, 0];
  const s = normalize(cross(f, up)), u = cross(s, f);
  const texel = (2 * reach) / SIZE;
  const ex = dot(s, eye), ey = dot(u, eye);
  const dx = Math.round(ex / texel) * texel - ex, dy = Math.round(ey / texel) * texel - ey;
  const c = [s[0] * dx + u[0] * dy, s[1] * dx + u[1] * dy, s[2] * dx + u[2] * dy];
  // Along the light, -toward..away maps to -1..1.
  const r = 1 / reach, d = 2 / (toward + away), z0 = (toward - away) / (toward + away);
  out.set([
    s[0] * r, u[0] * r, f[0] * d, 0,
    s[1] * r, u[1] * r, f[1] * d, 0,
    s[2] * r, u[2] * r, f[2] * d, 0,
    -dot(s, c) * r, -dot(u, c) * r, -dot(f, c) * d + z0, 1,
  ]);
}

/** Cascade `c`'s matrix for positions relative to the camera now, into texture space (0..1 on all three axes), the
 *  depth pulled `bias` towards the light so a surface doesn't shadow itself. */
function samplingMatrix(out: Float32Array, at: number, c: Cascade, eye: Vec3, bias: number): void {
  const m = c.mat;
  // Positions relative to the camera now sit (eye - c.eye) further along in the cascade's own frame.
  const dx = eye[0] - c.eye[0], dy = eye[1] - c.eye[1], dz = eye[2] - c.eye[2];
  for (let row = 0; row < 3; row++) {
    for (let col = 0; col < 3; col++) out[at + col * 4 + row] = m[col * 4 + row] * 0.5;
    out[at + 12 + row] = (m[12 + row] + m[row] * dx + m[4 + row] * dy + m[8 + row] * dz) * 0.5 + 0.5;
    out[at + 3 + row * 4] = 0;
  }
  out[at + 14] -= bias;
  out[at + 15] = 1;
}

function dot(a: ArrayLike<number>, b: ArrayLike<number>): number {
  return a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
}

function cross(a: ArrayLike<number>, b: ArrayLike<number>): [number, number, number] {
  return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
}

function normalize(v: [number, number, number]): [number, number, number] {
  const l = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / l, v[1] / l, v[2] / l];
}
