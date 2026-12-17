// The chunk passes: a program over chunk or shaped vertices (`terrainProgram`), this frame's uniforms for it
// (`bindTerrain`), batched chunk drawing (`drawChunks`), and the LOD/seasonal-aware leaf & cover pass
// (`drawLeavesCutout`, GFX-LEAF). When `WEBGL_multi_draw` is present (`quad-pool.ts`), each pass draws up to 128 chunks
// per pool page in one `multiDrawElementsWEBGL` call, falling back to a plain draw loop otherwise (GFX-DRAW).

import { CHUNK, type ChunkMesh } from './chunk-meshes';
import { RELIEF_UNIT } from './depth-map';
import { createProgram, uniforms } from './gl';
import { uploadHeldLights } from './held-light';
import { MultiDrawBatch, packOrigin } from './quad-pool';
import * as S from './shaders';
import { SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';
import { LOOKS_UNIT } from './turn-glsl';
export { uploadTurns } from './turn-glsl';

type Rgb = readonly [number, number, number];
const IDENTITY3 = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]);
/** Near leaf LOD stays active everywhere <= 64 blocks; 2-block hysteresis prevents ring-edge flicker. */
const NEAR_LEAF_D2 = 64 * 64;
const FAR_LEAF_D2 = 66 * 66;
/** Ground cover and fallen litter fade out by 74 blocks; chunks further than this skip them entirely. */
const COVER_MAX_D2 = 74 * 74;
const leafCover = new Float32Array(10);

const NAMES = ['u_viewProj', 'u_offset', 'u_worldOrigin', 'u_drawOffset', 'u_tex', 'u_glow', 'u_relief', 'u_fogColor', 'u_fog', 'u_skyLight', 'u_sunDir',
  'u_direct', 'u_ground', 'u_turns', 'u_colourPalette', 'u_held', 'u_pivot', 'u_turn', 'u_seasonMask', 'u_seasonFoliage',
  'u_seasonGround', 'u_wind', 'u_hideTufts', 'u_looks', ...SUN_UNIFORMS] as const;

export function terrainProgram(gl: WebGL2RenderingContext, vert: string, frag: string, defines: string[], multiDraw = false) {
  const defs = multiDraw ? ['TERRAIN', 'MULTI_DRAW', ...defines] : ['TERRAIN', ...defines];
  const prog = createProgram(gl, vert, frag, defs);
  return { prog, u: uniforms(gl, prog, NAMES) };
}

export type TerrainProgram = ReturnType<typeof terrainProgram>;

/** What every chunk pass shares this frame. */
export interface TerrainLook {
  viewProj: Float32Array;
  fogColor: Rgb;
  fog: readonly [number, number];
  skyLight: Rgb;
  sunDir: Rgb;
  direct: Rgb;
  ground: readonly [number, number];
  seasonGround: Float32Array;
  seasonFoliage: Float32Array;
  wind: readonly [number, number, number, number];
  hideTufts: boolean;
}

/** A pass's quads in one chunk: [quadCount, firstQuadInPage, vao, pageIndex]. */
export type Draws = (m: ChunkMesh) => [number, number, WebGLVertexArrayObject | null, number];

export function bindTerrain(gl: WebGL2RenderingContext, p: TerrainProgram, look: TerrainLook): void {
  const u = p.u;
  gl.useProgram(p.prog);
  gl.uniformMatrix4fv(u.u_viewProj, false, look.viewProj);
  gl.uniform1i(u.u_tex, 0);
  gl.uniform1i(u.u_glow, S.GLOW_UNIT);
  if (u.u_relief) gl.uniform1i(u.u_relief, RELIEF_UNIT);
  if (u.u_looks) gl.uniform1i(u.u_looks, LOOKS_UNIT); // never left on unit 0, the colour array's: a type clash fails the draw
  gl.uniform3f(u.u_fogColor, ...look.fogColor);
  gl.uniform3f(u.u_skyLight, ...look.skyLight);
  gl.uniform3f(u.u_sunDir, ...look.sunDir);
  gl.uniform3f(u.u_direct, ...look.direct);
  gl.uniform2f(u.u_fog, ...look.fog);
  gl.uniform2f(u.u_ground, ...look.ground);
  gl.uniform4fv(u.u_seasonGround, look.seasonGround);
  if (u.u_seasonFoliage) gl.uniform4fv(u.u_seasonFoliage, look.seasonFoliage);
  if (u.u_wind) gl.uniform4f(u.u_wind, ...look.wind);
  if (u.u_hideTufts) gl.uniform1f(u.u_hideTufts, look.hideTufts ? 1 : 0);
  uploadHeldLights(gl, u.u_held);
  uploadSunLight(gl, u);
  gl.uniform3f(u.u_pivot, 0, 0, 0);
  gl.uniformMatrix3fv(u.u_turn, false, IDENTITY3);
}

/** Draws `draws` of each chunk in `list` via `batch` (grouped by pool page when opaque for 1 draw/page); [calls, quads]. */
export function drawChunks(batch: MultiDrawBatch, p: TerrainProgram, list: readonly ChunkMesh[], draws: Draws,
  eye: readonly [number, number, number], pageCount: number, backToFront = false): [number, number] {
  const [ex, ey, ez] = eye, period = S.TERRAIN_TINT_PERIOD, u = p.u;
  batch.begin();
  const emit = (m: ChunkMesh, n: number, first: number, vao: WebGLVertexArrayObject) => {
    batch.push(vao, u.u_drawOffset, u.u_offset, u.u_worldOrigin, first, n,
      m.x * CHUNK - ex, m.y * CHUNK - ey, m.z * CHUNK - ez,
      (m.x * CHUNK) % period, (m.y * CHUNK) % period, (m.z * CHUNK) % period, packOrigin(m.x, m.y, m.z));
  };
  if (backToFront || pageCount <= 1) {
    for (let k = 0; k < list.length; k++) {
      const m = list[backToFront ? list.length - 1 - k : k];
      const [n, first, vao] = draws(m);
      if (n > 0 && vao) emit(m, n, first, vao);
    }
  } else {
    for (let pg = 0; pg < pageCount; pg++) {
      for (let k = 0; k < list.length; k++) {
        const m = list[k];
        const [n, first, vao, page] = draws(m);
        if (n > 0 && vao && page === pg) emit(m, n, first, vao);
      }
    }
  }
  return batch.end(u.u_drawOffset);
}

/** Squared distance from `eye` to the closest point of chunk `m`'s 32³ box. */
function chunkMinDist2(m: ChunkMesh, ex: number, ey: number, ez: number): number {
  const ox = m.x * CHUNK, oy = m.y * CHUNK, oz = m.z * CHUNK;
  const dx = ex < ox ? ox - ex : ex > ox + CHUNK ? ex - (ox + CHUNK) : 0;
  const dy = ey < oy ? oy - ey : ey > oy + CHUNK ? ey - (oy + CHUNK) : 0;
  const dz = ez < oz ? oz - ez : ez > oz + CHUNK ? ez - (oz + CHUNK) : 0;
  return dx * dx + dy * dy + dz * dz;
}

/** Active deciduous quad count from a chunk's 10-bit species mask and 8-bin cumulative counts. */
function decidCount(mask: number, bins: Uint32Array): number {
  if (mask === 0) return 0;
  let maxCover = 0;
  for (let m = mask; m !== 0; ) {
    const bit = m & -m, sp = 31 - Math.clz32(bit);
    if (leafCover[sp] > maxCover) maxCover = leafCover[sp];
    m ^= bit;
  }
  if (maxCover <= 0.001) return 0;
  if (maxCover >= 0.999) return bins[8];
  return bins[Math.min(8, Math.ceil(maxCover * 8))];
}

/**
 * Draws the shaped cutout pass via `batch` (leaf cards, ground cover, litter, rigid shaped cutouts), skipping hidden
 * tufts, dormant flowers, inactive litter, bare/shedding deciduous bins and distant ground cover, and choosing near vs
 * far canopy LOD by chunk distance (GFX-LEAF + GFX-DRAW). `mode`: 0 main view, 1..3 shadow cascades 0..2.
 */
export function drawLeavesCutout(batch: MultiDrawBatch, p: TerrainProgram, list: readonly ChunkMesh[],
  eye: readonly [number, number, number], look: TerrainLook, pageCount: number, mode: 0 | 1 | 2 | 3): [number, number] {
  const [ex, ey, ez] = eye, period = S.TERRAIN_TINT_PERIOD, u = p.u;
  const sf = look.seasonFoliage;
  let activeLitter = 0;
  for (let s = 0; s < 10; s++) {
    leafCover[s] = sf[40 + s * 4 + 3];
    if (sf[80 + s * 4 + 3] > 0.001) activeLitter |= 1 << s;
  }
  const flowersOn = look.seasonGround[9] > 0.001;
  const tuftsOn = !look.hideTufts;
  batch.begin();
  const pages = Math.max(1, pageCount);

  for (let pg = 0; pg < pages; pg++) {
    for (let k = 0; k < list.length; k++) {
      const m = list[k], sh = m.shaped;
      if (!sh || (sh.slot && sh.slot.page !== pg)) continue;
      if (sh.cutout === 0 && sh.farEvg === 0 && sh.farDecidMask === 0) continue;
      const minD2 = chunkMinDist2(m, ex, ey, ez);
      let useFar: boolean;
      if (mode === 0) {
        if (minD2 <= NEAR_LEAF_D2) m.farLeaves = false;
        else if (minD2 >= FAR_LEAF_D2) m.farLeaves = true;
        useFar = m.farLeaves;
      } else if (mode === 1) {
        useFar = false;
      } else if (mode === 2) {
        useFar = minD2 > NEAR_LEAF_D2;
      } else {
        useFar = true;
      }

      const drawCover = mode === 0 ? minD2 < COVER_MAX_D2 : mode === 1 || (mode === 2 && minD2 <= NEAR_LEAF_D2);
      const drawLitter = mode === 0 && minD2 < COVER_MAX_D2 && (sh.litterMask & activeLitter) !== 0;
      const drawTufts = tuftsOn && (mode === 0 ? minD2 < COVER_MAX_D2 : mode === 1);
      const nearCount = !useFar ? sh.nearEvg + decidCount(sh.nearDecidMask, sh.nearBins) : 0;
      const farCount = useFar ? sh.farEvg + decidCount(sh.farDecidMask, sh.farBins) : 0;

      const ox = m.x * CHUNK - ex, oy = m.y * CHUNK - ey, oz = m.z * CHUNK - ez;
      const wx = (m.x * CHUNK) % period, wy = (m.y * CHUNK) % period, wz = (m.z * CHUNK) % period;
      const po = packOrigin(m.x, m.y, m.z);

      let runStart = 0, runEnd = 0;
      const flush = () => {
        const n = runEnd - runStart;
        if (n > 0) batch.push(sh.vao, u.u_drawOffset, u.u_offset, u.u_worldOrigin, runStart, n, ox, oy, oz, wx, wy, wz, po);
        runStart = runEnd = 0;
      };
      const add = (first: number, count: number) => {
        if (count <= 0) return;
        if (runEnd === runStart) { runStart = first; runEnd = first + count; }
        else if (first === runEnd) runEnd = first + count;
        else { flush(); runStart = first; runEnd = first + count; }
      };

      add(sh.rigidFirst, sh.rigid);
      add(sh.nearFirst, nearCount);
      if (drawCover) {
        add(sh.coverFirst, sh.cover);
        if (flowersOn) add(sh.flowersFirst, sh.flowers);
      }
      if (drawLitter) add(sh.litterFirst, sh.litter);
      if (drawTufts) add(sh.tuftsFirst, sh.tufts);
      add(sh.farFirst, farCount);
      flush();
    }
  }
  return batch.end(u.u_drawOffset);
}

/** The four chunk lists in drawing order: cubes, trunks, cutout cubes, leaf cards. */
export const OPAQUE: Draws = (m) => [m.opaque, m.cubeSlot?.start ?? 0, m.vao, m.cubeSlot?.page ?? 0];
export const SHAPED_OPAQUE: Draws = (m) => [m.shaped?.opaque ?? 0, m.shaped?.slot?.start ?? 0, m.shaped?.vao ?? null, m.shaped?.slot?.page ?? 0];
export const CUTOUT: Draws = (m) => [m.cutout, (m.cubeSlot?.start ?? 0) + m.opaque, m.vao, m.cubeSlot?.page ?? 0];
export const SHAPED_CUTOUT: Draws = (m) => [m.shaped?.cutout ?? 0, (m.shaped?.slot?.start ?? 0) + (m.shaped?.opaque ?? 0), m.shaped?.vao ?? null, m.shaped?.slot?.page ?? 0];
