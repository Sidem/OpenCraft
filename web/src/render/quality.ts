// Quality settings: how sharp the picture is, how far the world reaches, antialiasing, the glow and sun shadows, and whether the
// game may lower them itself (auto-quality.ts, on `LADDER`). `QualityStore` keeps them in localStorage and tells subscribers
// (ui/quality.ts shows and applies them). Presentation only: nothing here reaches the core or a save. `?rd=` is a test setting
// and wins for the page, and then nothing is stored. To add a setting: a field in `QualitySettings` and `DEFAULTS`, a line in
// `load`, a row in ui/quality.ts.

/** Percent of the screen's pixels drawn, best first. */
export const SCALES = [100, 75, 50] as const;
/** Render distances offered, in chunks. */
export const RADII = [4, 6, 8, 12, 16] as const;
export const DEFAULT_RADIUS = 8;

/** What Auto lowers, best first (`AutoQuality` levels index it): the effects go before the sharpness, since on a slow
 *  graphics card they cost about a quarter of the frame (measure with `GPU=1 node scripts/frame-bench.mjs`) and are
 *  missed less. */
export const LADDER: readonly Rung[] = [
  { glow: true, shadows: true, ssao: true, waterDetail: true, shafts: true, volClouds: true, farTerrain: true, scale: 100 },
  { glow: false, shadows: false, ssao: false, waterDetail: false, shafts: false, volClouds: false, farTerrain: false, scale: 100 },
  { glow: false, shadows: false, ssao: false, waterDetail: false, shafts: false, volClouds: false, farTerrain: false, scale: 75 },
  { glow: false, shadows: false, ssao: false, waterDetail: false, shafts: false, volClouds: false, farTerrain: false, scale: 50 },
];
export type Rung = Pick<QualitySettings, 'glow' | 'shadows' | 'scale'> & Partial<Pick<QualitySettings, 'ssao' | 'waterDetail' | 'shafts' | 'volClouds' | 'farTerrain'>>;

/** The best rung that is nowhere better than `s`: lowering from there never turns something on. */
export function levelOf(s: Rung): number {
  const i = LADDER.findIndex((r) =>
    r.scale <= s.scale && (!r.glow || s.glow) && (!r.shadows || s.shadows)
    && (!r.ssao || (s.ssao ?? true)) && (!r.waterDetail || (s.waterDetail ?? true))
    && (!r.shafts || (s.shafts ?? true)) && (!r.volClouds || (s.volClouds ?? true))
    && (!r.farTerrain || (s.farTerrain ?? true)));
  return i < 0 ? LADDER.length - 1 : i;
}

export interface QualitySettings {
  scale: number;
  radius: number;
  /** Lush 3D instanced grass blades: 0 Off, 1 Low, 2 Full (render/grass.ts). */
  grass: 0 | 1 | 2;
  /** Smooth rounded edges on soft natural ground (dirt, grass, clay, sand); off draws classic crisp cubes. */
  softBlocks: boolean;
  /** Wind sway on trees, plants, grass, water and rain (WIND-FX); off for reduced motion. */
  windMotion: boolean;
  /** Applies at the next page load: a WebGL context can't change it. */
  antialias: boolean;
  /** A bloom around what is brighter than white, a grade and soft highlights (render/post.ts). */
  glow: boolean;
  /** Shadows cast by the sun and moon (render/shadows.ts). */
  shadows: boolean;
  /** Half-resolution depth ambient occlusion (render/ssao.ts, GFX-SSAO). */
  ssao: boolean;
  /** Depth-aware water shorelines, refraction and screen-space reflections (render/water.ts, GFX-WATER2). */
  waterDetail: boolean;
  /** Half-resolution volumetric light shafts through the shadow cascades (render/shafts.ts, GFX-SHAFTS). */
  shafts: boolean;
  /** Volumetric 3D clouds driven by the atmosphere's spatial cloud field (render/sky/vol-clouds.ts, GFX-CLOUDS). */
  volClouds: boolean;
  /** Linear-light shading with hardware sRGB textures and Khronos PBR Neutral filmic curve (GFX-LINEAR; applies on reload). */
  linearLight: boolean;
  /** Coarse distant terrain rings past render distance so mountains show on the horizon (render/far-terrain.ts, GFX-FAR). */
  farTerrain: boolean;
  /** Experimental 3D voxel occupancy tracing for macro AO and contact shadows (render/voxel-rt.ts, GFX-VOXEL). */
  voxelTrace: boolean;
  /** Contrast-adaptive sharpening of the finished picture, harder below 100% scale (render/post.ts). Auto leaves it
   *  on: it costs next to nothing and helps most when Auto lowers the scale. */
  sharpen: boolean;
  auto: boolean;
}

export const DEFAULTS: QualitySettings = {
  scale: 100, radius: DEFAULT_RADIUS, grass: 2, softBlocks: true, windMotion: true, antialias: true, glow: true, shadows: true, ssao: true, waterDetail: true, shafts: true, volClouds: true, linearLight: true, farTerrain: true, voxelTrace: false, sharpen: true, auto: true,
};

const STORAGE_KEY = 'opencraft.quality';

function load(): QualitySettings {
  const s = { ...DEFAULTS };
  try {
    const rec = JSON.parse(localStorage.getItem(STORAGE_KEY) ?? 'null') as Record<string, unknown> | null;
    if (typeof rec !== 'object' || rec === null) return s;
    if ((SCALES as readonly unknown[]).includes(rec.scale)) s.scale = rec.scale as number;
    if ((RADII as readonly unknown[]).includes(rec.radius)) s.radius = rec.radius as number;
    if (rec.grass === 0 || rec.grass === 1 || rec.grass === 2) s.grass = rec.grass;
    if (typeof rec.softBlocks === 'boolean') s.softBlocks = rec.softBlocks;
    if (typeof rec.windMotion === 'boolean') s.windMotion = rec.windMotion;
    if (typeof rec.antialias === 'boolean') s.antialias = rec.antialias;
    if (typeof rec.glow === 'boolean') s.glow = rec.glow;
    if (typeof rec.shadows === 'boolean') s.shadows = rec.shadows;
    if (typeof rec.ssao === 'boolean') s.ssao = rec.ssao;
    if (typeof rec.waterDetail === 'boolean') s.waterDetail = rec.waterDetail;
    if (typeof rec.shafts === 'boolean') s.shafts = rec.shafts;
    if (typeof rec.volClouds === 'boolean') s.volClouds = rec.volClouds;
    if (typeof rec.linearLight === 'boolean') s.linearLight = rec.linearLight;
    if (typeof rec.farTerrain === 'boolean') s.farTerrain = rec.farTerrain;
    if (typeof rec.voxelTrace === 'boolean') s.voxelTrace = rec.voxelTrace;
    if (typeof rec.sharpen === 'boolean') s.sharpen = rec.sharpen;
    if (typeof rec.auto === 'boolean') s.auto = rec.auto;
  } catch {
    // Storage unavailable or corrupt: the defaults.
  }
  return s;
}

export class QualityStore {
  settings: QualitySettings;
  /** The render distance came from the address, so this page stores nothing. */
  private readonly temporary: boolean;
  private readonly listeners: (() => void)[] = [];

  /** `radius`: the page's `?rd=`, or null. */
  constructor(radius: number | null = null) {
    this.temporary = radius !== null;
    this.settings = radius === null ? load() : { ...load(), radius };
  }

  /** Calls `fn` after every change, and now unless `now` is false. */
  subscribe(fn: () => void, now = true): void {
    this.listeners.push(fn);
    if (now) fn();
  }

  set<K extends keyof QualitySettings>(key: K, value: QualitySettings[K]): void {
    this.settings = { ...this.settings, [key]: value };
    this.changed();
  }

  /** Auto's change of several settings at once. */
  setAll(values: Partial<QualitySettings>): void {
    this.settings = { ...this.settings, ...values };
    this.changed();
  }

  /** The player chose: the game stops changing things for them. */
  choose<K extends keyof QualitySettings>(key: K, value: QualitySettings[K]): void {
    this.settings = { ...this.settings, [key]: value, auto: false };
    this.changed();
  }

  reset(): void {
    this.settings = { ...DEFAULTS };
    this.changed();
  }

  private changed(): void {
    try {
      if (!this.temporary) localStorage.setItem(STORAGE_KEY, JSON.stringify(this.settings));
    } catch {
      // Not persisted; the settings still apply for this session.
    }
    for (const fn of this.listeners) fn();
  }
}
