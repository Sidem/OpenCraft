// The water pass and the underwater look. Liquid quads are stored after each chunk's opaque and cutout
// quads (engine `mesher.rs`); this draws them last, blended, without depth writes, chunks back to front,
// from both sides (the surface shows from below). With the camera in water the fog turns blue-green and
// short and the sky is not drawn. Ice (engine `weather/ice.rs`) comes from the engine's table each frame, looked up
// per vertex by the cold index and kind the mesher packs. Presentation only. To change the look: the constants below
// and the `WATER` variant in shaders.ts.

import { createProgram, uniforms } from './gl';
import { uploadHeldLights } from './held-light';
import { MultiDrawBatch, packOrigin, type QuadSlot } from './quad-pool';
import * as S from './shaders';
import type { WaterConstants } from './frame';
import type { Sky } from './sky';

type Rgb = [number, number, number];

/** Underwater fog: its colour in full daylight, and where it starts and ends (blocks from the camera). */
const UNDERWATER_FOG: Rgb = [0.09, 0.3, 0.36];
const UNDERWATER_RANGE: [number, number] = [-6, 20];

/** What the pass reads from a chunk mesh (renderer.ts `ChunkMesh`). */
interface WaterMesh {
  x: number;
  y: number;
  z: number;
  vao: WebGLVertexArrayObject | null;
  cubeSlot: QuadSlot | null;
  opaque: number;
  cutout: number;
  liquid: number;
}

/** Fog colour and range for this frame: the horizon's, or underwater's (dimmed by the daylight). */
export function fogFor(sky: Sky, underwater: boolean, range: [number, number]): { color: Rgb; range: [number, number] } {
  if (!underwater) return { color: sky.horizon, range };
  const color = UNDERWATER_FOG.map((c, i) => c * (0.25 + 0.75 * sky.light[i])) as Rgb;
  return { color, range: UNDERWATER_RANGE };
}

export class WaterPass {
  private readonly prog: WebGLProgram;
  private readonly u;

  constructor(private readonly gl: WebGL2RenderingContext, private readonly batch: MultiDrawBatch) {
    this.prog = createProgram(gl, S.chunkVert, S.litFrag, batch.ext ? ['WATER', 'MULTI_DRAW'] : ['WATER']);
    this.u = uniforms(gl, this.prog, [
      'u_viewProj', 'u_offset', 'u_worldOrigin', 'u_drawOffset', 'u_tex', 'u_fogColor', 'u_fog', 'u_skyLight', 'u_time', 'u_sunDir', 'u_direct', 'u_held',
      'u_waterLayer', 'u_wind', 'u_skyZenith', 'u_skyHorizon',
    ] as const);
  }

  /** The engine's constants (frame.ts `waterConstants`): every liquid vertex's texture layer. */
  constants: WaterConstants = { layer: 0 };

  /** Draws the liquid quads of `vis` (sorted front to back); returns [draw calls, quads]. */
  draw(vis: readonly WaterMesh[], viewProj: Float32Array, eye: Rgb, sky: Sky, fog: { color: Rgb; range: [number, number] },
    wind: readonly [number, number, number, number]): [number, number] {
    const gl = this.gl, u = this.u, c = this.constants;
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.uniform1i(u.u_tex, 0);
    gl.uniform1f(u.u_waterLayer, c.layer);
    gl.uniform4f(u.u_wind, wind[0], wind[1], wind[2], wind[3]);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_skyZenith, ...sky.zenith);
    gl.uniform3f(u.u_skyHorizon, ...sky.horizon);
    gl.uniform2f(u.u_fog, ...fog.range);
    uploadHeldLights(gl, u.u_held);
    gl.uniform1f(u.u_time, (performance.now() / 1000) % 1000);
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
    gl.depthMask(false);
    gl.disable(gl.CULL_FACE);
    this.batch.begin();
    const period = S.TERRAIN_TINT_PERIOD, wrap = (v: number) => ((v % period) + period) % period;
    for (let i = vis.length - 1; i >= 0; i--) {
      const m = vis[i];
      if (m.liquid === 0 || !m.vao) continue;
      const first = (m.cubeSlot?.start ?? 0) + m.opaque + m.cutout;
      this.batch.push(m.vao, u.u_drawOffset, u.u_offset, u.u_worldOrigin, first, m.liquid,
        m.x * 32 - eye[0], m.y * 32 - eye[1], m.z * 32 - eye[2],
        wrap(m.x * 32), m.y * 32, wrap(m.z * 32), packOrigin(m.x, m.y, m.z));
    }
    const [calls, quads] = this.batch.end(u.u_drawOffset);
    gl.enable(gl.CULL_FACE);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    return [calls, quads];
  }
}
