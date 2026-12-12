// Dedicated WebGL2 instanced smooth-shaded organic animal renderer (`FARM-STOCK`, `D-052`).
// Renders all 4 sculpted non-voxel species (Cattle, Sheep, Pig, Chicken) in up to 4 draw calls with:
// - Articulated skeletal vertex animation: a lateral-sequence four-beat walk (biped for hens) where each leg plants
//   for 62% of the cycle and sweeps back at ground speed, then lifts, bends its knee and swings forward; the engine
//   (`animal_view.rs`) steps the cycle by distance walked and eases pose weights (walk, graze, rest, court), so
//   head-lowering, lying down and walking blend instead of snapping. Lying and grazing poses are fitted to each mesh
//   (`animal-poses.ts`). Plus grass-tearing, blinking and sleeping eyes, breathing, head nod, tail swish,
//   calf-to-adult morphology scaling.
// - Real Mendelian diploid phenotype shader (coat base palette, 3D organic piebald/spotted markings from NEURAL_CREST,
//   curved horn/comb scaling from HORN_CREST, fleece fluff displacement from COAT_DENSITY, ear droop from EAR_SHAPE,
//   and body build scaling from GROWTH_IGF1)
// - Native OpenCraft sun/sky/shadow/fog/held-light/linear lighting. Presentation only; zero core state.
// The GLSL lives in `animal-shaders.ts`; this file owns the GPU buffers, instance upload and draw calls. It also
// owns the townsfolk (`townsfolk.ts`) and the sea birds over fishing grounds (`sea-birds.ts`), drawn right after.

import { buildAllSpeciesMeshes } from './animal-meshes';
import { fitPoses } from './animal-poses';
import { FRAG, VERT } from './animal-shaders';
import { createProgram, uniforms } from './gl';
import { SeaBirds } from './sea-birds';
import { uploadHeldLights } from './held-light';
import { SUN_UNIFORMS, uploadSunLight } from './shadow-glsl';
import type { Sky } from './sky';
import { TownsfolkPass } from './townsfolk';

/** Floats per animal: the three instance vec4s of `animal-shaders.ts`; `connect` checks the engine's `animal_floats()`. */
const STRIDE = 12;
const MAX_PER_SPECIES = 256;

const NAMES = [
  'u_viewProj', 'u_eye', 'u_skyLight', 'u_sunDir', 'u_direct', 'u_fogColor', 'u_fog', 'u_held',
  'u_time', 'u_restDrop', 'u_headPivot', 'u_graze', ...SUN_UNIFORMS,
] as const;

interface SpeciesGpu {
  vao: WebGLVertexArrayObject;
  instVbo: WebGLBuffer;
  indexCount: number;
  restDrop: number;
  graze: [number, number, number, number];
  headPivot: [number, number];
  buf: Float32Array;
  count: number;
}

export class AnimalPass {
  /** Supplies packed nearby animal instances from the engine (`game.visible_animals()`). */
  private source: (() => Float32Array) | undefined;

  /** Takes animals from `source`, packed `floats` each (`game.animal_floats()`, which must match the shader), and
   * sea birds and townsfolk from `game` when given. */
  connect(source: () => Float32Array, floats: number, game?: {
    sea_birds(): Float32Array; sea_bird_floats(): number; visible_townsfolk(): Float32Array; townsfolk_floats(): number;
  }): void {
    if (floats !== STRIDE) throw new Error(`animal instances are ${floats} floats, the shader reads ${STRIDE}`);
    this.source = source;
    if (!game) return;
    this.birds.connect(() => game.sea_birds(), game.sea_bird_floats());
    this.folk.connect(() => game.visible_townsfolk(), game.townsfolk_floats());
  }

  /** Sea birds over fishing grounds (`sea-birds.ts`). */
  readonly birds: SeaBirds;
  /** The people of nearby towns (`townsfolk.ts`). */
  readonly folk: TownsfolkPass;

  private readonly prog: WebGLProgram;
  private readonly u;
  private readonly species: SpeciesGpu[];
  private totalCount = 0;

  constructor(private readonly gl: WebGL2RenderingContext, linear = false) {
    this.prog = createProgram(gl, VERT, FRAG, linear ? ['LINEAR'] : []);
    this.u = uniforms(gl, this.prog, NAMES);
    this.birds = new SeaBirds(gl, linear);
    this.folk = new TownsfolkPass(gl, linear);
    const meshes = buildAllSpeciesMeshes();
    this.species = meshes.map((m, species) => {
      const poses = fitPoses(m, species);
      const vao = gl.createVertexArray()!;
      const vbo = gl.createBuffer()!;
      const ebo = gl.createBuffer()!;
      const instVbo = gl.createBuffer()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
      gl.bufferData(gl.ARRAY_BUFFER, m.verts, gl.STATIC_DRAW);
      const vStride = 10 * 4;
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 3, gl.FLOAT, false, vStride, 0);
      gl.enableVertexAttribArray(1);
      gl.vertexAttribPointer(1, 3, gl.FLOAT, false, vStride, 12);
      gl.enableVertexAttribArray(2);
      gl.vertexAttribPointer(2, 4, gl.FLOAT, false, vStride, 24);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, ebo);
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, m.indices, gl.STATIC_DRAW);

      gl.bindBuffer(gl.ARRAY_BUFFER, instVbo);
      gl.bufferData(gl.ARRAY_BUFFER, MAX_PER_SPECIES * STRIDE * 4, gl.DYNAMIC_DRAW);
      const iStride = STRIDE * 4;
      for (let k = 0; k < 3; k++) {
        gl.enableVertexAttribArray(3 + k);
        gl.vertexAttribPointer(3 + k, 4, gl.FLOAT, false, iStride, k * 16);
        gl.vertexAttribDivisor(3 + k, 1);
      }
      gl.bindVertexArray(null);
      return {
        vao,
        instVbo,
        indexCount: m.indices.length,
        restDrop: poses.restDrop,
        graze: poses.graze,
        headPivot: m.headPivot,
        buf: new Float32Array(MAX_PER_SPECIES * STRIDE),
        count: 0,
      };
    });
  }

  /** Polls nearby visible animals before zero-copy Wasm memory views are taken. */
  poll(): void {
    this.birds.poll();
    this.folk.poll();
    if (!this.source) return;
    const raw = this.source();
    for (const s of this.species) s.count = 0;
    this.totalCount = 0;
    const n = (raw.length / STRIDE) | 0;
    for (let i = 0; i < n; i++) {
      const off = i * STRIDE;
      const sp = (Math.round(raw[off + 4]!) & 3);
      const bucket = this.species[sp];
      if (!bucket || bucket.count >= MAX_PER_SPECIES) continue;
      bucket.buf.set(raw.subarray(off, off + STRIDE), bucket.count * STRIDE);
      bucket.count++;
      this.totalCount++;
    }
    const gl = this.gl;
    for (const s of this.species) {
      if (s.count === 0) continue;
      gl.bindBuffer(gl.ARRAY_BUFFER, s.instVbo);
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, s.buf.subarray(0, s.count * STRIDE));
    }
  }

  /** Draws all nearby sculpted animals in up to 4 instanced calls, then the townsfolk and the sea birds; returns [drawCalls, triangles]. */
  draw(
    viewProj: Float32Array, eye: [number, number, number], sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] }, nowMs: number,
  ): [number, number] {
    const [calls, tris] = this.drawAnimals(viewProj, eye, sky, fog, nowMs);
    const birds = this.birds.draw(viewProj, eye, sky, fog, nowMs);
    const folk = this.folk.draw(viewProj, eye, sky, fog, nowMs);
    return [calls + birds[0] + folk[0], tris + birds[1] + folk[1]];
  }

  private drawAnimals(
    viewProj: Float32Array, eye: [number, number, number], sky: Sky,
    fog: { color: [number, number, number]; range: [number, number] }, nowMs: number,
  ): [number, number] {
    if (this.totalCount === 0) return [0, 0];
    const gl = this.gl, u = this.u;
    gl.enable(gl.CULL_FACE);
    gl.enable(gl.DEPTH_TEST);
    gl.depthMask(true);
    gl.disable(gl.BLEND);
    gl.useProgram(this.prog);
    gl.uniformMatrix4fv(u.u_viewProj, false, viewProj);
    gl.uniform3f(u.u_eye, eye[0], eye[1], eye[2]);
    gl.uniform3f(u.u_skyLight, ...sky.light);
    gl.uniform3f(u.u_sunDir, ...sky.lightDir);
    gl.uniform3f(u.u_direct, ...sky.direct);
    gl.uniform3f(u.u_fogColor, ...fog.color);
    gl.uniform2f(u.u_fog, ...fog.range);
    gl.uniform1f(u.u_time, nowMs * 0.001);
    uploadHeldLights(gl, u.u_held);
    uploadSunLight(gl, u);

    let calls = 0, tris = 0;
    for (const s of this.species) {
      if (s.count === 0) continue;
      gl.uniform1f(u.u_restDrop, s.restDrop);
      gl.uniform4f(u.u_graze, ...s.graze);
      gl.uniform2f(u.u_headPivot, s.headPivot[0], s.headPivot[1]);
      gl.bindVertexArray(s.vao);
      gl.drawElementsInstanced(gl.TRIANGLES, s.indexCount, gl.UNSIGNED_SHORT, 0, s.count);
      calls++;
      tris += (s.indexCount / 3) * s.count;
    }
    gl.bindVertexArray(null);
    return [calls, tris];
  }
}
