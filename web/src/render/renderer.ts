// WebGL2 world renderer: the sky (sky.ts: day, night and weather), chunk meshes (opaque then cutout pass,
// frustum-culled, front to back with fog in the horizon colour), instanced boxes (boxes.ts), water (water.ts:
// blended, last, and the underwater fog), then the overlays (outlines.ts: mining cracks, the target outline, a dragged
// belt line, placement boxes).
// Chunk meshes are uploaded from wasm memory as they arrive and share one quad index buffer. A chunk's round trunks
// and canopies are a second list beside its cubes (shaped.ts), drawn in passes of their own after each cube pass.

import { BoxPipeline } from './boxes';
import { FirePipeline } from './fire';
import { GrassPass } from './grass';
import { HaloPipeline } from './halos';
import { SmokePipeline } from './smoke';
import type { FrameInfo, RenderStats, WaterConstants } from './frame';
import { deleteShaped, shapedVert, uploadShaped, type ShapedPart } from './shaped';
import { createProgram, uniforms } from './gl';
import { PrecipPass } from './precip';
import { setHeldLights, uploadHeldLights } from './held-light';
import { boxInFrustum, frustumPlanes, multiply, perspective, viewRotation } from './mat4';
import { Falling } from './falling';
import { Overlays } from './outlines';
import * as S from './shaders';
import { skyAt, SkyPass } from './sky';
import { skyFrame } from './sky/astro';
import { DEFAULTS as SKY_DEFAULTS, type SkySettings } from './sky/settings';
import { WeatherSky } from './sky/weather';
import { fogFor, WaterPass } from './water';

const CHUNK = 32;
const IDENTITY3 = new Float32Array([1, 0, 0, 0, 1, 0, 0, 0, 1]);

interface ChunkMesh {
  x: number;
  y: number;
  z: number;
  vao: WebGLVertexArrayObject;
  vbo: WebGLBuffer;
  capacity: number;
  opaque: number;
  cutout: number;
  liquid: number;
  translucent: number;
  shaped: ShapedPart | null;
  dist: number;
}

export type { FrameInfo, RenderStats } from './frame';

/** A pass's quads in one chunk: how many, the first, and the vertex array holding them. */
type Draws = (m: ChunkMesh) => [number, number, WebGLVertexArrayObject | null];

const chunkKey = (x: number, y: number, z: number) => ((x + 1048576) * 2097152 + (z + 1048576)) * 16 + y;

export class Renderer {
  readonly gl: WebGL2RenderingContext;
  readonly stats: RenderStats = { meshes: 0, visible: 0, drawCalls: 0, quads: 0 };

  private readonly meshes = new Map<number, ChunkMesh>();
  private readonly visible: ChunkMesh[] = [];
  private readonly quadIndex: WebGLBuffer;
  private quadCapacity = 0;
  private texture: WebGLTexture | null = null;
  private glowTexture: WebGLTexture | null = null;
  private texSize = 0;

  private readonly opaque;
  private readonly cutout;
  private readonly translucent;
  private readonly shapedOpaque;
  private readonly shapedCutout;
  private readonly shapedTranslucent;

  private readonly boxes: BoxPipeline;
  private readonly halos: HaloPipeline;
  private readonly smoke: SmokePipeline;
  private readonly fire: FirePipeline;
  private readonly sky: SkyPass;
  private readonly water: WaterPass;
  private readonly overlays: Overlays;
  readonly falling: Falling; // trees coming down (falling.ts); main.ts feeds it from `take_fallen`

  private readonly proj = new Float32Array(16);
  private readonly view = new Float32Array(16);
  private readonly viewProj = new Float32Array(16);
  private readonly planes = new Float32Array(24);

  fovY = (100 * Math.PI) / 180; // vertical field of view in radians (the comfort setting)
  skySettings: SkySettings = SKY_DEFAULTS; // how the sky is drawn (sky/settings.ts, set from the menu)
  readonly weather = new WeatherSky(); // the weather as drawn (`.ease.value`); the rain and snow pass reads it
  readonly precip: PrecipPass; // rain, snow and the ground's wet or snowy look (precip.ts)
  readonly grass: GrassPass; // lush seasonal 3D grass blades around the camera (grass.ts)
  private grassQuality: 0 | 1 | 2 = 2;
  private windMotion = true;
  private scale = 1;
  private windNow = 0;
  private windVec: [number, number, number, number] = [1, 0, 0.2, 0];

  constructor(private readonly canvas: HTMLCanvasElement, private viewRadius: number, instanceFloats: number, antialias = true) {
    const gl = canvas.getContext('webgl2', {
      antialias,
      alpha: false,
      depth: true,
      stencil: false,
      powerPreference: 'high-performance',
    });
    if (!gl) throw new Error('WebGL2 is not available in this browser.');
    this.gl = gl;

    const lit = ['u_viewProj', 'u_offset', 'u_worldOrigin', 'u_tex', 'u_glow', 'u_fogColor', 'u_fog', 'u_skyLight', 'u_sunDir', 'u_direct', 'u_ground', 'u_turns', 'u_colourPalette', 'u_held', 'u_pivot', 'u_turn', 'u_seasonMask', 'u_seasonFoliage', 'u_seasonGround', 'u_wind', 'u_hideTufts'] as const;
    const pass = (vert: string, defines: string[]) => {
      const prog = createProgram(gl, vert, S.litFrag, ['TERRAIN', ...defines]);
      return { prog, u: uniforms(gl, prog, lit) };
    };
    this.opaque = pass(S.chunkVert, []);
    this.cutout = pass(S.chunkVert, ['CUTOUT']);
    this.translucent = pass(S.chunkVert, ['TRANSLUCENT']);
    this.shapedOpaque = pass(shapedVert, ['SHAPED']);
    this.shapedCutout = pass(shapedVert, ['SHAPED', 'CUTOUT']);
    this.shapedTranslucent = pass(shapedVert, ['SHAPED', 'TRANSLUCENT']);

    this.quadIndex = gl.createBuffer()!;
    this.ensureQuadCapacity(1 << 15);
    this.boxes = new BoxPipeline(gl, instanceFloats);
    this.halos = new HaloPipeline(gl);
    this.smoke = new SmokePipeline(gl);
    this.fire = new FirePipeline(gl);
    this.sky = new SkyPass(gl);
    this.water = new WaterPass(gl);
    this.precip = new PrecipPass(gl);
    this.grass = new GrassPass(gl);
    this.overlays = new Overlays(gl);
    this.falling = new Falling(gl, this.quadIndex, (quads) => this.ensureQuadCapacity(quads));
  }

  setViewRadius(r: number): void { this.viewRadius = r; }
  /** The share of the screen's pixels' width drawn: 1 sharp, 0.5 half as many each way (quality.ts). */
  setScale(s: number): void { this.scale = s; }
  /** Lush 3D grass density: 0 Off, 1 Low, 2 Full (quality.ts, grass.ts). */
  setGrassQuality(q: 0 | 1 | 2): void { this.grassQuality = q; }
  /** Enables or disables wind motion across trees, plants, grass, water and rain (quality.ts). */
  setWindMotion(on: boolean): void { this.windMotion = on; }
  /** Refreshes the instanced grass cell buffer before zero-copy wasm memory views are created for this frame. */
  pollGrass(eye: [number, number, number], now: number): void { this.grass.poll(eye, this.grassQuality, now); }
  /** Water's constants from the engine: its texture layer (liquid vertices don't carry one) and ice's (water.ts). */
  setWater(c: WaterConstants): void { this.water.constants = c; }

  setTextures(pixels: Uint8Array, size: number, layers: number, glow: Uint8Array | null = null): void {
    const gl = this.gl;
    const upload = (format: number, base: number, data: Uint8Array, w: number, depth: number) => {
      const tex = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, tex);
      gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, format, w, w, depth, 0, base, gl.UNSIGNED_BYTE, data);
      gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, gl.NEAREST_MIPMAP_LINEAR);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_S, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_T, gl.REPEAT);
      return tex;
    };
    this.texture = upload(gl.RGBA8, gl.RGBA, pixels, size, layers);
    this.texSize = size;
    const aniso = gl.getExtension('EXT_texture_filter_anisotropic');
    if (aniso) {
      const max = gl.getParameter(aniso.MAX_TEXTURE_MAX_ANISOTROPY_EXT) as number;
      gl.texParameterf(gl.TEXTURE_2D_ARRAY, aniso.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(8, max));
    }
    // Self-light, one byte a texel on its own unit; without any, a single black layer (array layers clamp).
    this.glowTexture = glow ? upload(gl.R8, gl.RED, glow, size, layers) : upload(gl.R8, gl.RED, new Uint8Array(1), 1, 1);
  }

  /** Replaces one layer of the block textures (`size` × `size` RGBA, the size `setTextures` was given): a sign's text. */
  paintLayer(layer: number, pixels: Uint8Array): void {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.texture);
    gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, layer, this.texSize, this.texSize, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
  }

  /** Rebuilds the block textures' mipmaps after `paintLayer`. */
  refreshMipmaps(): void {
    this.gl.bindTexture(this.gl.TEXTURE_2D_ARRAY, this.texture);
    this.gl.generateMipmap(this.gl.TEXTURE_2D_ARRAY);
  }

  /** How each layer turns per block (`game.texture_turns()`: two bits a layer, 128 words = 32 uvec4s); all zeros turns none. */
  setTurns(mask: Uint32Array): void {
    for (const pass of [this.opaque, this.cutout, this.translucent]) {
      this.gl.useProgram(pass.prog);
      this.gl.uniform4uiv(pass.u.u_turns, mask);
    }
  }

  /** Uploads the 17-entry RGB surface paint palette (`game.colour_palette()`, 51 floats) to every terrain pass. */
  setColourPalette(palette: Float32Array): void {
    for (const pass of [this.opaque, this.cutout, this.translucent, this.shapedOpaque, this.shapedCutout, this.shapedTranslucent]) {
      this.gl.useProgram(pass.prog);
      this.gl.uniform3fv(pass.u.u_colourPalette, palette);
    }
  }

  /** Uploads the 2-bit seasonal layer role mask (`game.season_layers()`, 128 words = 32 uvec4s) to every terrain pass. */
  setSeasonLayers(mask: Uint32Array): void {
    for (const pass of [this.opaque, this.cutout, this.translucent, this.shapedOpaque, this.shapedCutout, this.shapedTranslucent]) {
      this.gl.useProgram(pass.prog);
      this.gl.uniform4uiv(pass.u.u_seasonMask, mask);
    }
  }

  /**
   * Creates or replaces a chunk mesh. `verts` may be a view into wasm memory; it is consumed
   * immediately and never retained. It holds the packed vertices, then one light byte per vertex
   * (`mesher.rs`), read as attribute 1. Quads come opaque, then cutout, then liquid. `shaped` (also a view) is the
   * round trunks and canopies, `shapedOpaque` quads then `shapedCutout` (shaped.ts).
   */
  upsertChunk(x: number, y: number, z: number, verts: Uint32Array, opaque: number, cutout: number, liquid: number,
    translucent = 0, shaped: Uint32Array = new Uint32Array(0), shapedOpaque = 0, shapedCutout = 0, shapedTranslucent = 0): void {
    const key = chunkKey(x, y, z);
    let mesh = this.meshes.get(key);
    const total = opaque + cutout + liquid + translucent;
    const shapedTotal = shapedOpaque + shapedCutout + shapedTranslucent;
    if (total + shapedTotal === 0) {
      if (mesh) this.deleteMesh(key, mesh);
      return;
    }
    const gl = this.gl;
    this.ensureQuadCapacity(Math.max(total, shapedTotal));
    if (!mesh) {
      const vao = gl.createVertexArray()!;
      const vbo = gl.createBuffer()!;
      gl.bindVertexArray(vao);
      gl.bindBuffer(gl.ARRAY_BUFFER, vbo);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribIPointer(0, 1, gl.UNSIGNED_INT, 4, 0);
      gl.enableVertexAttribArray(1);
      gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quadIndex);
      gl.bindVertexArray(null);
      mesh = { x, y, z, vao, vbo, capacity: 0, opaque: 0, cutout: 0, liquid: 0, translucent: 0, shaped: null, dist: 0 };
      this.meshes.set(key, mesh);
    }
    gl.bindBuffer(gl.ARRAY_BUFFER, mesh.vbo);
    gl.bindVertexArray(mesh.vao);
    gl.vertexAttribIPointer(1, 2, gl.UNSIGNED_BYTE, 2, total * 16); // [light, paint] bytes follow the vertices
    gl.bindVertexArray(null);
    if (verts.byteLength > mesh.capacity) {
      gl.bufferData(gl.ARRAY_BUFFER, verts, gl.STATIC_DRAW);
      mesh.capacity = verts.byteLength;
    } else {
      gl.bufferSubData(gl.ARRAY_BUFFER, 0, verts);
    }
    mesh.opaque = opaque; mesh.cutout = cutout; mesh.liquid = liquid; mesh.translucent = translucent;
    mesh.shaped = uploadShaped(gl, mesh.shaped, this.quadIndex, shaped, shapedOpaque, shapedCutout, shapedTranslucent);
  }

  removeChunk(x: number, y: number, z: number): void {
    const key = chunkKey(x, y, z), mesh = this.meshes.get(key);
    if (mesh) this.deleteMesh(key, mesh);
  }
  /** Creates or replaces one cached static box chunk (`static_boxes/`). */
  upsertStaticBoxes(x: number, y: number, z: number, bounds: ArrayLike<number>, cubes: Float32Array, cubeCount: number, round: Float32Array, roundCount: number): void {
    this.boxes.upsertStaticChunk(chunkKey(x, y, z), x, y, z, bounds, cubes, cubeCount, round, roundCount);
  }
  removeStaticBoxes(x: number, y: number, z: number): void { this.boxes.removeStaticChunk(chunkKey(x, y, z)); }

  private deleteMesh(key: number, mesh: ChunkMesh): void {
    this.gl.deleteVertexArray(mesh.vao);
    this.gl.deleteBuffer(mesh.vbo);
    if (mesh.shaped) deleteShaped(this.gl, mesh.shaped);
    this.meshes.delete(key);
  }

  /** One shared index buffer (0,1,2, 0,2,3 per quad) serves every chunk. */
  private ensureQuadCapacity(quads: number): void {
    if (quads <= this.quadCapacity) return;
    let cap = Math.max(this.quadCapacity, 1024);
    while (cap < quads) cap *= 2;
    const idx = new Uint32Array(cap * 6);
    for (let q = 0, i = 0; q < cap; q++) {
      const v = q * 4;
      idx[i++] = v; idx[i++] = v + 1; idx[i++] = v + 2;
      idx[i++] = v; idx[i++] = v + 2; idx[i++] = v + 3;
    }
    const gl = this.gl;
    // Rebinding the same buffer object keeps every chunk VAO's element binding valid.
    gl.bindVertexArray(null);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.quadIndex);
    gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, idx, gl.STATIC_DRAW);
    this.quadCapacity = cap;
  }

  private resize(): void {
    const dpr = Math.min(window.devicePixelRatio || 1, 2) * this.scale;
    const w = Math.max(1, Math.round(this.canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(this.canvas.clientHeight * dpr));
    if (this.canvas.width !== w || this.canvas.height !== h) {
      this.canvas.width = w;
      this.canvas.height = h;
    }
  }

  render(f: FrameInfo): void {
    const gl = this.gl;
    this.resize();
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    const look = this.weather.look(this.skySettings, f.weather, performance.now()); // undefined: the plain sky
    const sky = skyAt(f.time, look);
    const now = performance.now(), drawn = look ? this.weather.ease.value : undefined;
    const wdt = this.windNow > 0 ? Math.min((now - this.windNow) / 1000, 0.1) : 1 / 60;
    this.windNow = now;
    const wease = 1 - Math.exp(-wdt * 2.5);
    const wv = this.windVec;
    wv[0] += (f.wind[0] - wv[0]) * wease;
    wv[1] += (f.wind[1] - wv[1]) * wease;
    const wlen = Math.hypot(wv[0], wv[1]) || 1;
    wv[0] /= wlen;
    wv[1] /= wlen;
    const targetWind = this.windMotion ? Math.min(1.5, 0.16 + f.wind[2] / 10.0) : 0;
    wv[2] = this.windMotion ? wv[2] + (targetWind - wv[2]) * wease : 0;
    if (this.windMotion) wv[3] = (wv[3] + wdt * (1.2 + wv[2] * 2.4)) % (Math.PI * 200);
    this.smoke.stepWind(wdt, f.wind[2], this.windMotion);
    const ground = this.precip.groundLook(drawn, this.skySettings.precip, now);
    const murk = 1 - 0.35 * (look?.gloom ?? 0); // gloom shortens the sight
    const fog = fogFor(sky, f.underwater, [this.viewRadius * CHUNK * 0.95 * 0.55 * murk, this.viewRadius * CHUNK * 0.95 * murk]);
    if (f.underwater) {
      gl.clearColor(...fog.color, 1);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    } else {
      gl.clear(gl.DEPTH_BUFFER_BIT);
      const view = { settings: this.skySettings, frame: skyFrame(f.days), time: performance.now() / 1000, days: f.days, look };
      this.sky.draw(sky, f.yaw, f.pitch, this.fovY, this.canvas.width / this.canvas.height, f.satellites, view);
    }
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.enable(gl.CULL_FACE);
    gl.cullFace(gl.BACK);
    gl.disable(gl.BLEND);

    const far = (this.viewRadius + 3) * CHUNK * 1.8;
    perspective(this.proj, this.fovY, this.canvas.width / this.canvas.height, 0.05, far);
    viewRotation(this.view, f.yaw, f.pitch);
    multiply(this.viewProj, this.proj, this.view);
    frustumPlanes(this.planes, this.viewProj);

    // Frustum-cull chunks, then draw front to back so early-z rejects hidden fragments.
    const [ex, ey, ez] = f.eye;
    const vis = this.visible;
    vis.length = 0;
    for (const m of this.meshes.values()) {
      const ox = m.x * CHUNK - ex, oy = m.y * CHUNK - ey, oz = m.z * CHUNK - ez;
      if (!boxInFrustum(this.planes, ox, oy, oz, ox + CHUNK, oy + CHUNK, oz + CHUNK)) continue;
      const cx = ox + 16, cy = oy + 16, cz = oz + 16;
      m.dist = cx * cx + cy * cy + cz * cz;
      vis.push(m);
    }
    vis.sort((a, b) => a.dist - b.dist);

    const [fogStart, fogEnd] = fog.range;
    setHeldLights(f.held);
    gl.activeTexture(gl.TEXTURE0 + S.GLOW_UNIT);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.glowTexture);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.texture);

    let drawCalls = 0, quads = 0;
    const drawPass = (pass: typeof this.opaque, draws: Draws, backToFront = false) => {
      gl.useProgram(pass.prog);
      gl.uniformMatrix4fv(pass.u.u_viewProj, false, this.viewProj);
      gl.uniform1i(pass.u.u_tex, 0);
      gl.uniform1i(pass.u.u_glow, S.GLOW_UNIT);
      gl.uniform3f(pass.u.u_fogColor, ...fog.color);
      gl.uniform3f(pass.u.u_skyLight, ...sky.light);
      gl.uniform3f(pass.u.u_sunDir, ...sky.lightDir);
      gl.uniform3f(pass.u.u_direct, ...sky.direct);
      gl.uniform2f(pass.u.u_fog, fogStart, fogEnd);
      gl.uniform2f(pass.u.u_ground, ground[0], ground[1]);
      gl.uniform4fv(pass.u.u_seasonGround, f.seasonGround);
      if (pass.u.u_seasonFoliage) gl.uniform4fv(pass.u.u_seasonFoliage, f.seasonFoliage);
      if (pass.u.u_wind) gl.uniform4f(pass.u.u_wind, wv[0], wv[1], wv[2], wv[3]);
      if (pass.u.u_hideTufts) gl.uniform1f(pass.u.u_hideTufts, this.grassQuality > 0 ? 1 : 0);
      uploadHeldLights(gl, pass.u.u_held);
      gl.uniform3f(pass.u.u_pivot, 0, 0, 0);
      gl.uniformMatrix3fv(pass.u.u_turn, false, IDENTITY3);
      for (let k = 0; k < vis.length; k++) {
        const m = vis[backToFront ? vis.length - 1 - k : k];
        const [n, first, vao] = draws(m);
        if (n === 0) continue;
        gl.uniform3f(pass.u.u_offset, m.x * CHUNK - ex, m.y * CHUNK - ey, m.z * CHUNK - ez);
        const period = S.TERRAIN_TINT_PERIOD;
        gl.uniform3f(pass.u.u_worldOrigin, (m.x * CHUNK) % period, (m.y * CHUNK) % period, (m.z * CHUNK) % period);
        gl.bindVertexArray(vao);
        gl.drawElements(gl.TRIANGLES, n * 6, gl.UNSIGNED_INT, first * 24);
        drawCalls++;
        quads += n;
      }
    };
    // Cubes, then trunks and inner canopies; then the cutout cubes, then the leafy shells.
    const passes: [typeof this.opaque, Draws][] = [
      [this.opaque, (m) => [m.opaque, 0, m.vao]],
      [this.shapedOpaque, (m) => [m.shaped?.opaque ?? 0, 0, m.shaped?.vao ?? null]],
      [this.cutout, (m) => [m.cutout, m.opaque, m.vao]],
      [this.shapedCutout, (m) => [m.shaped?.cutout ?? 0, m.shaped?.opaque ?? 0, m.shaped?.vao ?? null]],
    ];
    for (const [pass, draws] of passes) {
      if (pass === this.shapedCutout) gl.disable(gl.CULL_FACE);
      drawPass(pass, draws);
      if (pass === this.shapedOpaque || pass === this.shapedCutout) {
        drawCalls += this.falling.draw(pass.u, pass === this.shapedCutout, now, [ex, ey, ez]);
      }
    }
    gl.enable(gl.CULL_FACE);

    // Before the solid boxes, so the depth buffer holds only terrain and the view shows exactly what the ground hides.
    drawCalls += this.boxes.drawXray(this.viewProj, sky, fog, f.xray, f.xrayCount, f.xrayRound, f.xrayRoundCount, f.xrayRadius, f.xrayFade, f.beltScroll);
    drawCalls += this.boxes.drawStatic(this.viewProj, this.planes, [ex, ey, ez], sky, fog, f.beltScroll);
    drawCalls += this.boxes.draw(this.viewProj, sky, fog, f.boxes, f.boxCount, f.round, f.roundCount, undefined, f.beltScroll);
    const [grassCalls] = this.grass.draw(this.viewProj, f.eye, sky, fog, f.seasonGround, ground, wv, this.grassQuality);
    drawCalls += grassCalls;
    const [waterCalls, waterQuads] = this.water.draw(vis, this.viewProj, [ex, ey, ez], sky, fog, wv);
    drawCalls += waterCalls;
    quads += waterQuads;
    if (vis.some((m) => m.translucent > 0 || (m.shaped?.translucent ?? 0) > 0)) {
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      drawPass(this.translucent, (m) => [m.translucent, m.opaque + m.cutout + m.liquid, m.vao], true);
      drawPass(this.shapedTranslucent, (m) => [m.shaped?.translucent ?? 0, (m.shaped?.opaque ?? 0) + (m.shaped?.cutout ?? 0), m.shaped?.vao ?? null], true);
      gl.depthMask(true);
      gl.disable(gl.BLEND);
    }
    drawCalls += this.boxes.drawGhost(this.viewProj, sky, fog, f.ghost, f.ghostCount, f.ghostRound, f.ghostRoundCount, false, f.beltScroll);
    drawCalls += this.boxes.drawGhost(this.viewProj, sky, fog, f.red, f.redCount, f.redRound, f.redRoundCount, true, f.beltScroll);
    // The ghost writes no depth, so a port behind it still shows its marks; a wall still hides them.
    drawCalls += this.boxes.draw(this.viewProj, sky, fog, f.marks, f.marksCount, f.marksRound, f.marksRoundCount, undefined, f.beltScroll);
    drawCalls += this.smoke.draw(this.view, this.proj, f.eye, sky, fog, [wv[0], wv[1]], f.smoke, f.smokeCount, f.smokeFloats, f.smokePhase);
    drawCalls += this.halos.draw(this.view, this.proj, sky, fog.range, f.halos, f.haloCount, f.haloFloats);
    drawCalls += this.fire.draw(this.view, this.proj, f.renderTime, fog.range, f.fire, f.fireCount, f.fireFloats);
    if (!f.underwater) drawCalls += this.precip.draw(this.viewProj, f.eye, sky, drawn, this.skySettings.precip, now, wv);

    drawCalls += this.overlays.draw(this.viewProj, f, [ex, ey, ez]);
    gl.bindVertexArray(null);

    this.stats.meshes = this.meshes.size;
    this.stats.visible = vis.length;
    this.stats.drawCalls = drawCalls;
    this.stats.quads = quads;
  }

  /** Where a camera-relative point shows on the canvas in the last frame, in CSS pixels, or null if it
   * is behind the camera. */
  project(x: number, y: number, z: number): [number, number] | null {
    const m = this.viewProj;
    const w = m[3] * x + m[7] * y + m[11] * z + m[15];
    if (w < 0.05) return null;
    const cx = (m[0] * x + m[4] * y + m[8] * z + m[12]) / w;
    const cy = (m[1] * x + m[5] * y + m[9] * z + m[13]) / w;
    return [(cx * 0.5 + 0.5) * this.canvas.clientWidth, (0.5 - cy * 0.5) * this.canvas.clientHeight];
  }
}
