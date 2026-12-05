// The chunk passes: a program over chunk or shaped vertices (`terrainProgram`), this frame's uniforms for it
// (`bindTerrain`) and one pass over a list of chunks (`drawChunks`). The main view draws them with `litFrag`; the shadow
// cascades (shadows.ts) draw the same vertex shaders depth-only, so leaves sway and drop with the seasons in both. To
// add a uniform every chunk pass needs: a name in `NAMES`, a field in `TerrainLook`, a line in `bindTerrain`.

import { CHUNK, type ChunkMesh } from './chunk-meshes';
import { createProgram, uniforms } from './gl';
import { uploadHeldLights } from './held-light';
import * as S from './shaders';
import { SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';

type Rgb = readonly [number, number, number];
const IDENTITY3 = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]);

const NAMES = ['u_viewProj', 'u_offset', 'u_worldOrigin', 'u_tex', 'u_glow', 'u_fogColor', 'u_fog', 'u_skyLight', 'u_sunDir',
  'u_direct', 'u_ground', 'u_turns', 'u_colourPalette', 'u_held', 'u_pivot', 'u_turn', 'u_seasonMask', 'u_seasonFoliage',
  'u_seasonGround', 'u_wind', 'u_hideTufts', ...SUN_UNIFORMS] as const;

export function terrainProgram(gl: WebGL2RenderingContext, vert: string, frag: string, defines: string[]) {
  const prog = createProgram(gl, vert, frag, ['TERRAIN', ...defines]);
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

/** A pass's quads in one chunk: how many, the first, and the vertex array holding them. */
export type Draws = (m: ChunkMesh) => [number, number, WebGLVertexArrayObject | null];

export function bindTerrain(gl: WebGL2RenderingContext, p: TerrainProgram, look: TerrainLook): void {
  const u = p.u;
  gl.useProgram(p.prog);
  gl.uniformMatrix4fv(u.u_viewProj, false, look.viewProj);
  gl.uniform1i(u.u_tex, 0);
  gl.uniform1i(u.u_glow, S.GLOW_UNIT);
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

/** Draws `draws` of each chunk in `list` (nearest first, or farthest first), camera-relative to `eye`; [calls, quads]. */
export function drawChunks(gl: WebGL2RenderingContext, p: TerrainProgram, list: readonly ChunkMesh[], draws: Draws,
  eye: readonly [number, number, number], backToFront = false): [number, number] {
  const [ex, ey, ez] = eye, period = S.TERRAIN_TINT_PERIOD;
  let calls = 0, quads = 0;
  for (let k = 0; k < list.length; k++) {
    const m = list[backToFront ? list.length - 1 - k : k];
    const [n, first, vao] = draws(m);
    if (n === 0 || !vao) continue;
    gl.uniform3f(p.u.u_offset, m.x * CHUNK - ex, m.y * CHUNK - ey, m.z * CHUNK - ez);
    gl.uniform3f(p.u.u_worldOrigin, (m.x * CHUNK) % period, (m.y * CHUNK) % period, (m.z * CHUNK) % period);
    gl.bindVertexArray(vao);
    gl.drawElements(gl.TRIANGLES, n * 6, gl.UNSIGNED_INT, first * 24);
    calls++;
    quads += n;
  }
  return [calls, quads];
}

/** The four chunk lists in drawing order: cubes, trunks, cutout cubes, leaf cards. */
export const OPAQUE: Draws = (m) => [m.opaque, 0, m.vao];
export const SHAPED_OPAQUE: Draws = (m) => [m.shaped?.opaque ?? 0, 0, m.shaped?.vao ?? null];
export const CUTOUT: Draws = (m) => [m.cutout, m.opaque, m.vao];
export const SHAPED_CUTOUT: Draws = (m) => [m.shaped?.cutout ?? 0, m.shaped?.opaque ?? 0, m.shaped?.vao ?? null];
