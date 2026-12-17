// WebGL2 world renderer, one frame in this order: the shadow cascades (shadows.ts, when on); then into the scene's
// target (post.ts, with Glow or own antialiasing; else the canvas): chunk meshes (terrain.ts: cubes, trunks, cutout
// cubes, leaf cards; frustum-culled, front to back), instanced boxes (boxes.ts), grass, the sky (sky.ts: drawn at the far
// plane after the opaque world, so it shades only what it shows), water and the other see-through passes, smoke, halos,
// fire, rain and the overlays (outlines.ts); then the bloom and composite (post.ts). Chunk meshes live in
// chunk-meshes.ts. `gpu` (gpu-timer.ts) times the passes when asked. To add a pass: its module, a call here in order,
// and a `gpu.mark` before it.

import { BoxPipeline } from './boxes';
import { AnimalPass } from './animals';
import { AvatarPass } from './avatars';
import { ChunkMeshes, chunkKey, CHUNK, type ChunkMesh } from './chunk-meshes';
import { CropPass } from './crops';
import { buildDepthMaps, buildLayerDepthMap, RELIEF_UNIT } from './depth-map';
import { FirePipeline } from './fire';
import { GpuTimer } from './gpu-timer';
import { GrassPass } from './grass';
import { HaloPipeline } from './halos';
import { SmokePipeline } from './smoke';
import type { FrameInfo, RenderStats, WaterConstants } from './frame';
import { shapedVert } from './shaped';
import { PrecipPass } from './precip';
import { setHeldLights } from './held-light';
import { linearPalette, linearSky } from './linear';
import { frustumPlanes, multiply, perspective, viewRotation } from './mat4';
import { Falling } from './falling';
import { FarTerrainPass } from './far-terrain';
import { Overlays } from './outlines';
import { PostPass } from './post';
import { MultiDrawBatch } from './quad-pool';
import * as S from './shaders';
import { ShadowPass } from './shadows';
import { ShaftsPass } from './shafts';
import { SsaoPass } from './ssao';
import { skyAt, SkyPass } from './sky';
import { skyFrame } from './sky/astro';
import { DEFAULTS as SKY_DEFAULTS, type SkySettings } from './sky/settings';
import { VolCloudsPass } from './sky/vol-clouds';
import { WeatherSky } from './sky/weather';
import { bindTerrain, CUTOUT, drawChunks, drawLeavesCutout, OPAQUE, SHAPED_CUTOUT, SHAPED_OPAQUE, terrainProgram, uploadTurns, type Draws, type TerrainLook, type TerrainProgram } from './terrain';
import { VoxelTracePass } from './voxel-rt';
import { fogFor, WaterPass } from './water';

export type { FrameInfo, RenderStats } from './frame';

const TRANSLUCENT: Draws = (m) => [m.translucent, (m.cubeSlot?.start ?? 0) + m.opaque + m.cutout + m.liquid, m.vao, m.cubeSlot?.page ?? 0];
const SHAPED_TRANSLUCENT: Draws = (m) => [m.shaped?.translucent ?? 0, m.shaped?.translucentFirst ?? 0, m.shaped?.vao ?? null, m.shaped?.slot?.page ?? 0];

export class Renderer {
  readonly gl: WebGL2RenderingContext;
  readonly stats: RenderStats = { meshes: 0, visible: 0, drawCalls: 0, quads: 0 };
  /** GPU time per pass, off unless enabled (gpu-timer.ts). */
  readonly gpu: GpuTimer;

  private readonly chunks: ChunkMeshes;
  private readonly batch: MultiDrawBatch;
  private readonly visible: ChunkMesh[] = [];
  private texture: WebGLTexture | null = null;
  private glowTexture: WebGLTexture | null = null;
  private reliefTexture: WebGLTexture | null = null;
  private texSize = 0;

  private readonly opaque: TerrainProgram;
  private readonly cutout: TerrainProgram;
  private readonly translucent: TerrainProgram;
  private readonly shapedOpaque: TerrainProgram;
  private readonly shapedCutout: TerrainProgram;
  private readonly shapedTranslucent: TerrainProgram;

  private readonly boxes: BoxPipeline;
  private readonly avatars: AvatarPass;
  private readonly halos: HaloPipeline;
  private readonly smoke: SmokePipeline;
  private readonly fire: FirePipeline;
  private readonly sky: SkyPass;
  private readonly volClouds: VolCloudsPass;
  private readonly water: WaterPass;
  private readonly overlays: Overlays;
  private readonly shadows: ShadowPass;
  readonly post: PostPass;
  private readonly ssao: SsaoPass;
  private readonly shafts: ShaftsPass;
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
  readonly crops: CropPass; // instanced 3D crops over planted farmland (crops.ts, 0 remeshes)
  readonly animals: AnimalPass; // smooth sculpted non-voxel autonomous livestock (animals.ts, FARM-STOCK)
  readonly farTerrain: FarTerrainPass; // coarse distant terrain past render distance (far-terrain.ts, GFX-FAR)
  readonly voxelRt: VoxelTracePass; // experimental 3D occupancy tracing (voxel-rt.ts, GFX-VOXEL)
  private grassQuality: 0 | 1 | 2 = 2;
  private windMotion = true;
  private scale = 1;
  private windNow = 0;
  private windVec: [number, number, number, number] = [1, 0, 0.2, 0];
  /** Whether the canvas antialiases by itself; it doesn't when Glow was on at load, as the scene then has its own target. */
  private readonly nativeAA: boolean;
  /** True when linear-light shading with hardware sRGB textures and PBR Neutral tone mapping is active (GFX-LINEAR). */
  private readonly linearOn: boolean;
  private smoothEdges: boolean;
  private glow: boolean;
  private shadowsOn = false;
  private ssaoOn = false;
  private waterDetail = false;
  private shaftsOn = false;
  private volCloudsOn = false;
  private farTerrainOn = false;
  private voxelTraceOn = false;

  constructor(private readonly canvas: HTMLCanvasElement, private viewRadius: number, instanceFloats: number, antialias = true, glow = false, linearLight = false) {
    this.nativeAA = antialias && !glow && !linearLight;
    this.smoothEdges = antialias;
    this.glow = glow;
    const gl = canvas.getContext('webgl2', {
      antialias: this.nativeAA,
      alpha: false,
      depth: true,
      stencil: false,
      powerPreference: 'high-performance',
    });
    if (!gl) throw new Error('WebGL2 is not available in this browser.');
    this.gl = gl;
    this.gpu = new GpuTimer(gl);
    this.chunks = new ChunkMeshes(gl);
    this.batch = new MultiDrawBatch(gl);
    this.post = new PostPass(gl);
    this.linearOn = linearLight && this.post.hasFloat;
    const md = !!this.batch.ext;
    const lin = this.linearOn ? ['LINEAR'] : [];

    const pass = (vert: string, defines: string[]) => terrainProgram(gl, vert, S.litFrag, [...defines, ...lin], md);
    this.opaque = pass(S.chunkVert, []);
    this.cutout = pass(S.chunkVert, ['CUTOUT']);
    this.translucent = pass(S.chunkVert, ['TRANSLUCENT']);
    this.shapedOpaque = pass(shapedVert, ['SHAPED']);
    this.shapedCutout = pass(shapedVert, ['SHAPED', 'CUTOUT']);
    this.shapedTranslucent = pass(shapedVert, ['SHAPED', 'TRANSLUCENT']);

    this.boxes = new BoxPipeline(gl, instanceFloats, this.linearOn);
    this.avatars = new AvatarPass(gl, this.linearOn);
    this.halos = new HaloPipeline(gl);
    this.smoke = new SmokePipeline(gl);
    this.fire = new FirePipeline(gl);
    this.sky = new SkyPass(gl, this.linearOn);
    this.volClouds = new VolCloudsPass(gl);
    this.water = new WaterPass(gl, this.batch, this.linearOn);
    this.precip = new PrecipPass(gl);
    this.grass = new GrassPass(gl, this.linearOn);
    this.crops = new CropPass(gl, this.linearOn);
    this.animals = new AnimalPass(gl, this.linearOn);
    this.farTerrain = new FarTerrainPass(gl, this.linearOn);
    this.voxelRt = new VoxelTracePass(gl);
    this.overlays = new Overlays(gl);
    this.shadows = new ShadowPass(gl, this.chunks, this.boxes, this.batch);
    this.ssao = new SsaoPass(gl);
    this.shafts = new ShaftsPass(gl);
    this.falling = new Falling(gl, this.chunks.quadIndex, (quads) => this.chunks.ensureQuadCapacity(quads));
  }

  setViewRadius(r: number): void { this.viewRadius = r; }
  /** The share of the screen's pixels' width drawn: 1 sharp, 0.5 half as many each way (quality.ts). */
  setScale(s: number): void { this.scale = s; }
  /** Lush 3D grass density: 0 Off, 1 Low, 2 Full (quality.ts, grass.ts). */
  setGrassQuality(q: 0 | 1 | 2): void { this.grassQuality = q; }
  /** Enables or disables wind motion across trees, plants, grass, water and rain (quality.ts). */
  setWindMotion(on: boolean): void { this.windMotion = on; }
  /** Bloom, grade and highlight roll-off (post.ts). */
  setGlow(on: boolean): void { this.glow = on; }
  /** Sun and moon shadows (shadows.ts). */
  setShadows(on: boolean): void { this.shadowsOn = on; }
  /** Half-resolution depth ambient occlusion (ssao.ts, GFX-SSAO). */
  setSsao(on: boolean): void { this.ssaoOn = on; }
  /** Depth-aware water shorelines, refraction and SSR (water.ts, GFX-WATER2). */
  setWaterDetail(on: boolean): void { this.waterDetail = on; }
  /** Half-resolution volumetric light shafts (shafts.ts, GFX-SHAFTS). */
  setShafts(on: boolean): void { this.shaftsOn = on; }
  /** Volumetric clouds from the atmosphere's spatial cloud field (sky/vol-clouds.ts, GFX-CLOUDS). */
  setVolClouds(on: boolean): void { this.volCloudsOn = on; }
  /** Uploads the atmosphere's 32×32 RG8 cloud field when `weather/air.rs` advances. */
  setCloudField(rg: Uint8Array, period: number): void { this.volClouds.setField(rg, period); }
  /** Coarse distant terrain past render distance (far-terrain.ts, GFX-FAR). */
  setFarTerrain(on: boolean): void { this.farTerrainOn = on; }
  /** Experimental 3D voxel occupancy tracing (voxel-rt.ts, GFX-VOXEL). */
  setVoxelTrace(on: boolean): void { this.voxelTraceOn = on; }
  /** Antialiasing: the canvas's own if it was made with it, else the scene target's (post.ts). */
  setSmoothEdges(on: boolean): void { this.smoothEdges = on; }
  /** Refreshes the instanced grass cell buffer, distant horizon ring and 3D occupancy volume before zero-copy views. */
  pollGrass(eye: [number, number, number], now: number): void {
    this.grass.poll(eye, this.grassQuality, now);
    this.crops.poll(eye, now);
    this.animals.poll();
    this.farTerrain.poll(eye, this.viewRadius, this.farTerrainOn);
    this.voxelRt.poll(eye, this.voxelTraceOn);
  }
  /** Water's constants from the engine: its texture layer (liquid vertices don't carry one) and ice's (water.ts). */
  setWater(c: WaterConstants): void { this.water.constants = c; }

  setTextures(pixels: Uint8Array, size: number, layers: number, glow: Uint8Array | null = null): void {
    const gl = this.gl;
    const upload = (format: number, base: number, data: Uint8Array, w: number, depth: number, smooth = false) => {
      const tex = gl.createTexture()!;
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, tex);
      gl.texImage3D(gl.TEXTURE_2D_ARRAY, 0, format, w, w, depth, 0, base, gl.UNSIGNED_BYTE, data);
      gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MIN_FILTER, smooth ? gl.LINEAR_MIPMAP_LINEAR : gl.NEAREST_MIPMAP_LINEAR);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_MAG_FILTER, smooth ? gl.LINEAR : gl.NEAREST);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_S, gl.REPEAT);
      gl.texParameteri(gl.TEXTURE_2D_ARRAY, gl.TEXTURE_WRAP_T, gl.REPEAT);
      return tex;
    };
    this.texture = upload(this.linearOn ? gl.SRGB8_ALPHA8 : gl.RGBA8, gl.RGBA, pixels, size, layers);
    this.texSize = size;
    const aniso = gl.getExtension('EXT_texture_filter_anisotropic');
    const maxAniso = aniso ? Math.min(8, gl.getParameter(aniso.MAX_TEXTURE_MAX_ANISOTROPY_EXT) as number) : 0;
    if (aniso) gl.texParameterf(gl.TEXTURE_2D_ARRAY, aniso.TEXTURE_MAX_ANISOTROPY_EXT, maxAniso);
    // Self-light, one byte a texel on its own unit; without any, a single black layer (array layers clamp).
    this.glowTexture = glow ? upload(gl.R8, gl.RED, glow, size, layers) : upload(gl.R8, gl.RED, new Uint8Array(1), 1, 1);
    // Depth + tangent-normal relief array derived from the composed block atlas (linear filtered for smooth lighting).
    const relief = buildDepthMaps(pixels, size, layers);
    this.reliefTexture = upload(gl.RGBA8, gl.RGBA, relief, size, layers, true);
    if (aniso) gl.texParameterf(gl.TEXTURE_2D_ARRAY, aniso.TEXTURE_MAX_ANISOTROPY_EXT, maxAniso);
  }

  /** Replaces one layer of the block textures (`size` × `size` RGBA, the size `setTextures` was given): a sign's text. */
  paintLayer(layer: number, pixels: Uint8Array): void {
    const gl = this.gl;
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.texture);
    gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, layer, this.texSize, this.texSize, 1, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    if (this.reliefTexture) {
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.reliefTexture);
      gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, layer, this.texSize, this.texSize, 1, gl.RGBA, gl.UNSIGNED_BYTE,
        buildLayerDepthMap(pixels, this.texSize));
    }
  }

  /** Rebuilds the block textures' mipmaps after `paintLayer`. */
  refreshMipmaps(): void {
    this.gl.bindTexture(this.gl.TEXTURE_2D_ARRAY, this.texture);
    this.gl.generateMipmap(this.gl.TEXTURE_2D_ARRAY);
    if (this.reliefTexture) {
      this.gl.bindTexture(this.gl.TEXTURE_2D_ARRAY, this.reliefTexture);
      this.gl.generateMipmap(this.gl.TEXTURE_2D_ARRAY);
    }
  }

  /** How each layer turns per block and its five other looks (`game.texture_turns()`, `texture_looks()`: turn-glsl.ts). */
  setTurns(mask: Uint32Array, looks: Uint16Array): void {
    uploadTurns(this.gl, [this.opaque, this.cutout, this.translucent], mask, looks);
  }

  /** Uploads the 17-entry RGB surface paint palette (`game.colour_palette()`, 51 floats) to every terrain pass. */
  setColourPalette(palette: Float32Array): void {
    const data = this.linearOn ? linearPalette(palette) : palette;
    this.each(this.programs(), (u) => this.gl.uniform3fv(u.u_colourPalette, data));
  }

  /** Uploads the 2-bit seasonal layer role mask (`game.season_layers()`, 128 words = 32 uvec4s) to every terrain pass,
   *  the shadow cascades' too (hidden tufts and dormant flowers cast nothing). */
  setSeasonLayers(mask: Uint32Array): void {
    this.chunks.setSeasonMask(mask);
    this.each([...this.programs(), ...this.shadows.programs], (u) => this.gl.uniform4uiv(u.u_seasonMask, mask));
  }

  /** Creates or replaces a chunk mesh (chunk-meshes.ts `upsert`; the views are consumed now and never kept). */
  upsertChunk(x: number, y: number, z: number, verts: Uint32Array, opaque: number, cutout: number, liquid: number,
    translucent = 0, shaped: Uint32Array = new Uint32Array(0), shapedOpaque = 0, shapedCutout = 0, shapedTranslucent = 0,
    shapedFar?: Uint32Array): void {
    this.chunks.upsert(x, y, z, verts, opaque, cutout, liquid, translucent, shaped, shapedOpaque, shapedCutout, shapedTranslucent, shapedFar);
    this.shadows.touch(x, y, z);
    this.voxelRt.touch(x, y, z);
  }

  removeChunk(x: number, y: number, z: number): void {
    this.chunks.remove(x, y, z);
    this.shadows.touch(x, y, z);
    this.voxelRt.touch(x, y, z);
  }

  /** Creates or replaces one cached static box chunk (`static_boxes/`). */
  upsertStaticBoxes(x: number, y: number, z: number, bounds: ArrayLike<number>, cubes: Float32Array, cubeCount: number, round: Float32Array, roundCount: number): void {
    this.boxes.upsertStaticChunk(chunkKey(x, y, z), x, y, z, bounds, cubes, cubeCount, round, roundCount);
    this.shadows.touch(x, y, z);
  }

  removeStaticBoxes(x: number, y: number, z: number): void {
    this.boxes.removeStaticChunk(chunkKey(x, y, z));
    this.shadows.touch(x, y, z);
  }

  private programs(): TerrainProgram[] {
    return [this.opaque, this.cutout, this.translucent, this.shapedOpaque, this.shapedCutout, this.shapedTranslucent];
  }

  private each(list: TerrainProgram[], set: (u: TerrainProgram['u']) => void): void {
    for (const p of list) {
      this.gl.useProgram(p.prog);
      set(p.u);
    }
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
    const gl = this.gl, t = this.gpu;
    this.resize();
    const look = this.weather.look(this.skySettings, f.weather, performance.now()); // undefined: the plain sky
    const skyRaw = skyAt(f.time, look);
    const sky = this.linearOn ? linearSky(skyRaw) : skyRaw;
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
    const fogRange: [number, number] = this.farTerrainOn
      ? [this.viewRadius * CHUNK * 0.85 * murk, Math.max(this.viewRadius * CHUNK * 2.6, 1120) * murk]
      : [this.viewRadius * CHUNK * 0.95 * 0.55 * murk, this.viewRadius * CHUNK * 0.95 * murk];
    const fog = fogFor(sky, f.underwater, fogRange);

    const far = Math.max((this.viewRadius + 3) * CHUNK * 1.8, this.farTerrainOn ? 1500 : 0);
    perspective(this.proj, this.fovY, this.canvas.width / this.canvas.height, 0.05, far);
    viewRotation(this.view, f.yaw, f.pitch);
    multiply(this.viewProj, this.proj, this.view);
    frustumPlanes(this.planes, this.viewProj);
    const terrain: TerrainLook = {
      viewProj: this.viewProj, fogColor: fog.color, fog: fog.range, skyLight: sky.light, sunDir: sky.lightDir, direct: sky.direct,
      ground, seasonGround: f.seasonGround, seasonFoliage: f.seasonFoliage, wind: wv, hideTufts: this.grassQuality > 0,
    };
    setHeldLights(f.held);

    t.mark('shadows');
    let drawCalls = this.shadows.update(this.shadowsOn, f.eye, sky, fog, terrain, f.beltScroll, this.linearOn), quads = 0;
    const wantShafts = this.shaftsOn && this.shadowsOn && !f.underwater;
    const wantVolClouds = this.volCloudsOn && !f.underwater && !!look && look.clouds > 0;
    const post = this.linearOn || this.glow || this.ssaoOn || this.waterDetail || wantShafts || wantVolClouds || this.voxelTraceOn || (this.smoothEdges && !this.nativeAA);
    if (post) this.post.begin(this.canvas.width, this.canvas.height, this.smoothEdges, this.glow || this.linearOn);
    else {
      this.post.release();
      this.ssao.release();
      this.shafts.release();
      this.volClouds.release();
      this.voxelRt.release();
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    }
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.clearColor(...fog.color, 1);
    gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    gl.enable(gl.DEPTH_TEST);
    gl.depthFunc(gl.LEQUAL);
    gl.depthMask(true);
    gl.enable(gl.CULL_FACE);
    gl.cullFace(gl.BACK);
    gl.disable(gl.BLEND);

    // Front to back so early-z rejects hidden fragments.
    const vis = this.chunks.cull(this.visible, this.planes, f.eye);
    gl.activeTexture(gl.TEXTURE0 + S.GLOW_UNIT);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.glowTexture);
    gl.activeTexture(gl.TEXTURE0 + RELIEF_UNIT);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.reliefTexture);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, this.texture);

    // Cubes, then trunks and inner canopies; then the cutout cubes, then the leafy shells (both sides).
    const cubePages = this.chunks.cubePool.pages.length;
    const shapedPages = this.chunks.shapedPool.pages.length;
    const passes: [TerrainProgram, Draws, string, number][] = [
      [this.opaque, OPAQUE, 'terrain', cubePages], [this.shapedOpaque, SHAPED_OPAQUE, 'trees', shapedPages],
      [this.cutout, CUTOUT, 'terrain', cubePages], [this.shapedCutout, SHAPED_CUTOUT, 'leaves', shapedPages],
    ];
    for (const [p, draws, label, pages] of passes) {
      t.mark(label);
      if (p === this.shapedCutout) gl.disable(gl.CULL_FACE);
      bindTerrain(gl, p, terrain);
      const [calls, n] = p === this.shapedCutout
        ? drawLeavesCutout(this.batch, p, vis, f.eye, terrain, pages, 0)
        : drawChunks(this.batch, p, vis, draws, f.eye, pages);
      drawCalls += calls;
      quads += n;
      if (p === this.shapedOpaque || p === this.shapedCutout) drawCalls += this.falling.draw(p.u, p === this.shapedCutout, now, f.eye);
    }
    gl.enable(gl.CULL_FACE);

    t.mark('boxes');
    // Before the solid boxes, so the depth buffer holds only terrain and the view shows exactly what the ground hides.
    drawCalls += this.boxes.drawXray(this.viewProj, sky, fog, f.xray, f.xrayCount, f.xrayRound, f.xrayRoundCount, f.xrayRadius, f.xrayFade, f.beltScroll);
    drawCalls += this.boxes.drawStatic(this.viewProj, this.planes, f.eye, sky, fog, f.beltScroll);
    drawCalls += this.boxes.draw(this.viewProj, sky, fog, f.boxes, f.boxCount, f.round, f.roundCount, undefined, f.beltScroll);
    drawCalls += this.avatars.draw(this.viewProj, sky, fog, f.avatars, f.avatarCount);
    t.mark('grass');
    drawCalls += this.grass.draw(this.viewProj, f.eye, sky, fog, f.seasonGround, ground, wv, this.grassQuality)[0];
    drawCalls += this.crops.draw(this.viewProj, f.eye, sky, fog, ground, wv)[0];
    drawCalls += this.animals.draw(this.viewProj, f.eye, sky, fog, now)[0];
    let depthResolved = false;
    if (this.ssaoOn && this.post.depthTex && this.post.drawFbo) {
      t.mark('ssao');
      this.post.resolveOpaque(false);
      depthResolved = true;
      drawCalls += this.ssao.apply(this.post.depthTex, this.proj, this.canvas.width, this.canvas.height, this.post.drawFbo);
    } else if (!this.ssaoOn) {
      this.ssao.release();
    }
    if (this.voxelTraceOn && this.post.depthTex && this.post.drawFbo) {
      t.mark('voxel');
      if (!depthResolved) { this.post.resolveOpaque(false); depthResolved = true; }
      drawCalls += this.voxelRt.apply(this.post.depthTex, this.view, this.proj, f.eye, sky, this.shadowsOn, this.canvas.width, this.canvas.height, this.post.drawFbo);
    } else if (!this.voxelTraceOn) {
      this.voxelRt.release();
    }
    if (this.farTerrainOn && !f.underwater) {
      t.mark('far');
      drawCalls += this.farTerrain.draw(this.viewProj, f.eye, sky, fog);
    } else if (!this.farTerrainOn) {
      this.farTerrain.release();
    }
    if (!f.underwater) {
      t.mark('sky');
      const view = { settings: this.skySettings, frame: skyFrame(f.days), time: performance.now() / 1000, days: f.days, look, volumetricClouds: wantVolClouds };
      this.sky.draw(sky, f.yaw, f.pitch, this.fovY, this.canvas.width / this.canvas.height, f.satellites, view);
      drawCalls++;
      if (wantVolClouds && look && this.post.depthTex && this.post.drawFbo) {
        t.mark('clouds');
        if (!depthResolved) { this.post.resolveOpaque(false); depthResolved = true; }
        drawCalls += this.volClouds.draw(sky, look, f.yaw, f.pitch, this.fovY, this.canvas.width / this.canvas.height,
          f.eye, f.days, this.sky.ensureCloudTexture(), this.post.depthTex, this.canvas.width, this.canvas.height, this.post.drawFbo, this.linearOn);
      } else if (!wantVolClouds) {
        this.volClouds.release();
      }
    }
    t.mark('water');
    let waterFx: { color: WebGLTexture; depth: WebGLTexture; proj: Float32Array; w: number; h: number } | undefined;
    if (this.waterDetail && this.post.sceneTex && this.post.depthTex && vis.some((m) => m.liquid > 0)) {
      this.post.resolveOpaque(true);
      depthResolved = true;
      waterFx = { color: this.post.sceneTex, depth: this.post.depthTex, proj: this.proj, w: this.canvas.width, h: this.canvas.height };
    }
    const [waterCalls, waterQuads] = this.water.draw(vis, this.viewProj, f.eye, sky, fog, wv, waterFx);
    drawCalls += waterCalls;
    quads += waterQuads;
    if (wantShafts && this.post.depthTex && this.post.drawFbo) {
      t.mark('shafts');
      if (!depthResolved) this.post.resolveOpaque(false);
      drawCalls += this.shafts.apply(this.post.depthTex, this.view, this.proj, sky, look?.gloom ?? 0, this.canvas.width, this.canvas.height, this.post.drawFbo, this.linearOn);
    } else if (!wantShafts) {
      this.shafts.release();
    }
    if (vis.some((m) => m.translucent > 0 || (m.shaped?.translucent ?? 0) > 0)) {
      gl.enable(gl.BLEND);
      gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA);
      gl.depthMask(false);
      for (const [p, draws, pages] of [[this.translucent, TRANSLUCENT, cubePages], [this.shapedTranslucent, SHAPED_TRANSLUCENT, shapedPages]] as const) {
        bindTerrain(gl, p, terrain);
        drawCalls += drawChunks(this.batch, p, vis, draws, f.eye, pages, true)[0];
      }
      gl.depthMask(true);
      gl.disable(gl.BLEND);
    }
    t.mark('boxes');
    drawCalls += this.boxes.drawGhost(this.viewProj, sky, fog, f.ghost, f.ghostCount, f.ghostRound, f.ghostRoundCount, false, f.beltScroll);
    drawCalls += this.boxes.drawGhost(this.viewProj, sky, fog, f.red, f.redCount, f.redRound, f.redRoundCount, true, f.beltScroll);
    // The ghost writes no depth, so a port behind it still shows its marks; a wall still hides them.
    drawCalls += this.boxes.draw(this.viewProj, sky, fog, f.marks, f.marksCount, f.marksRound, f.marksRoundCount, undefined, f.beltScroll);
    t.mark('effects');
    drawCalls += this.smoke.draw(this.view, this.proj, f.eye, sky, fog, [wv[0], wv[1]], f.smoke, f.smokeCount, f.smokeFloats, f.smokePhase);
    drawCalls += this.halos.draw(this.view, this.proj, sky, fog.range, f.halos, f.haloCount, f.haloFloats);
    drawCalls += this.fire.draw(this.view, this.proj, f.renderTime, fog.range, f.fire, f.fireCount, f.fireFloats);
    if (!f.underwater) drawCalls += this.precip.draw(this.viewProj, f.eye, sky, drawn, this.skySettings.precip, now, wv);
    t.mark('overlays');
    drawCalls += this.overlays.draw(this.viewProj, f, f.eye);
    gl.bindVertexArray(null);
    if (post) {
      t.mark('resolve');
      drawCalls += this.post.end(this.glow, this.linearOn, () => t.mark('post'), this.scale < 0.95);
    }
    t.endFrame();

    this.stats.meshes = this.chunks.all.size;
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
