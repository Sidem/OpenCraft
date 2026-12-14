// "Picture quality" on the menu's settings page, and what Auto does while playing: it drives `AutoQuality` with played frames,
// applies its steps, says so, and puts a suggestion on the launcher when it can do no more. It reuses the Comfort section's row styles
// (comfort.css). Applying a setting to the renderer and engine is `apply`. To add a control: a row in the constructor.

import './quality.css';
import type { Game } from '../wasm/engine.js';
import { AutoQuality, type AutoStep } from '../render/auto-quality';
import type { FrameTimes } from '../render/frame-stats';
import { LADDER, levelOf, type QualityStore, RADII, type Rung, SCALES } from '../render/quality';
import type { Renderer } from '../render/renderer';
import { button, h } from './dom';

export interface QualitySources {
  store: QualityStore;
  game: Game;
  renderer: Renderer;
  frames: FrameTimes;
  /** Shows a short line over the game. */
  notice: (text: string) => void;
}

export class QualityPanel {
  readonly el = h('div', 'comfort');
  /** The suggestion on the launcher, when Auto ran out of things it may change. */
  readonly suggestion = h('div', 'quality-suggestion hidden');
  private readonly sync: (() => void)[] = [];
  private readonly auto: AutoQuality;

  constructor(private readonly src: QualitySources) {
    const { store } = src;
    this.auto = new AutoQuality(levelOf(store.settings), LADDER.length - 1);
    this.el.append(
      this.choices('Sharpness', SCALES.map((s) => `${s}%`), () => SCALES.indexOf(store.settings.scale as (typeof SCALES)[number]), (i) => store.choose('scale', SCALES[i])),
      h('p', 'comfort-help', 'Draws fewer pixels and stretches them to fit. The first thing to lower on a slow graphics card.'),
      this.choices('Render distance', RADII.map(String), () => RADII.indexOf(store.settings.radius as (typeof RADII)[number]), (i) => store.choose('radius', RADII[i])),
      h('p', 'comfort-help', 'How many chunks away the world is shown. Shorter is easier on both the processor and the graphics card.'),
      this.choices('Lush grass', ['Off', 'Low', 'Full'], () => store.settings.grass, (i) => store.choose('grass', i as 0 | 1 | 2)),
      h('p', 'comfort-help', '3D grass blades around you that follow the seasons and bend in the wind.'),
      this.choices('Soft blocks', ['Off', 'On'], () => Number(store.settings.softBlocks), (i) => store.choose('softBlocks', i === 1)),
      h('p', 'comfort-help', 'Rounds the edges of soft natural ground (dirt, grass, clay and sand). Turn off to render them as regular cubes.'),
      this.choices('Wind motion', ['Off', 'On'], () => Number(store.settings.windMotion), (i) => store.choose('windMotion', i === 1)),
      h('p', 'comfort-help', 'Swaying tree canopies, plants, grass, water ripples and wind-slanted rain. Turn off for reduced motion.'),
      this.choices('Smooth edges', ['Off', 'On'], () => Number(store.settings.antialias), (i) => store.choose('antialias', i === 1)),
      h('p', 'comfort-help', 'Antialiasing. With Glow off, a change here applies the next time you load the game.'),
      this.choices('Sun shadows', ['Off', 'On'], () => Number(store.settings.shadows), (i) => store.choose('shadows', i === 1)),
      h('p', 'comfort-help', 'Trees, buildings and hills cast shadows from the sun and moon.'),
      this.choices('Glow', ['Off', 'On'], () => Number(store.settings.glow), (i) => store.choose('glow', i === 1)),
      h('p', 'comfort-help', 'Lamps, embers and the sun on water glow softly, and bright light rolls off instead of clipping.'),
      this.choices('Ambient occlusion', ['Off', 'On'], () => Number(store.settings.ssao), (i) => store.choose('ssao', i === 1)),
      h('p', 'comfort-help', 'Soft contact shading where machines, items and blocks meet.'),
      this.choices('Water reflections', ['Off', 'On'], () => Number(store.settings.waterDetail), (i) => store.choose('waterDetail', i === 1)),
      h('p', 'comfort-help', 'Soft shorelines, underwater refraction and reflections on open water.'),
      this.choices('Light shafts', ['Off', 'On'], () => Number(store.settings.shafts), (i) => store.choose('shafts', i === 1)),
      h('p', 'comfort-help', 'Soft sunbeams streaming through trees and buildings (needs Sun shadows).'),
      this.choices('Volumetric clouds', ['Off', 'On'], () => Number(store.settings.volClouds), (i) => store.choose('volClouds', i === 1)),
      h('p', 'comfort-help', '3D clouds shaped by the world weather grid so approaching fronts show on the horizon.'),
      this.choices('Filmic lighting', ['Off', 'On'], () => Number(store.settings.linearLight), (i) => store.choose('linearLight', i === 1)),
      h('p', 'comfort-help', 'Physically linear light with sRGB textures and filmic highlight roll-off. Applies the next time you load the game.'),
      this.choices('Distant horizon', ['Off', 'On'], () => Number(store.settings.farTerrain), (i) => store.choose('farTerrain', i === 1)),
      h('p', 'comfort-help', 'Coarse distant terrain past the render distance so mountain ranges show on the horizon.'),
      this.choices('Voxel tracing', ['Off', 'On'], () => Number(store.settings.voxelTrace), (i) => store.choose('voxelTrace', i === 1)),
      h('p', 'comfort-help', 'Experimental: 3D occupancy tracing near you for long-range overhang occlusion and voxel contact shadows.'),
      this.choices('Sharpen', ['Off', 'On'], () => Number(store.settings.sharpen), (i) => store.choose('sharpen', i === 1)),
      h('p', 'comfort-help', 'Crisper textures and edges, stronger below 100% sharpness.'),
      this.choices('Automatic', ['Off', 'On'], () => Number(store.settings.auto), (i) => store.set('auto', i === 1)),
      h('p', 'comfort-help', 'Turns off glow and shadows, then lowers the sharpness, when the game runs slowly, and tells you when it does. Picking any setting above turns it off.'),
      button('secondary-btn', 'Reset to defaults', () => store.reset()),
    );
    store.subscribe(() => {
      this.auto.level = levelOf(store.settings);
      this.apply();
      this.sync.forEach((fn) => fn());
    });
  }

  /** Once per drawn frame. `playing`: nothing covers the game, so the frame says something about play. */
  update(now: number, scriptMs: number, playing: boolean): void {
    const { store, frames } = this.src;
    if (!playing || !store.settings.auto || frames.lastMs === 0) return;
    this.act(this.auto.frame(now, frames.lastMs, scriptMs));
  }

  private act(step: AutoStep): void {
    const { store, notice } = this.src;
    if (step === null) return;
    if (step === 'suggest-drawing' || step === 'suggest-script') {
      if (this.suggest(step === 'suggest-drawing')) notice('The game is still running slowly. Press Esc for a suggestion.');
      return;
    }
    const to = LADDER[this.auto.level], what = changed(store.settings, to);
    store.setAll(to);
    if (step === 'lower') notice(`Running slowly, so ${what}. You can change this in Settings.`);
    else notice(`Picture back up: ${what}.`);
  }

  /** Offered and never just done, because the player would see the difference. What is offered follows the measurements
   *  (2026-11-08, `scripts/frame-bench.mjs`): when drawing is the limit smooth edges cost more than distance does;
   *  when the script is the limit only a shorter distance helps. False when there is nothing to offer. */
  private suggest(drawing: boolean): boolean {
    const { store } = this.src;
    const shorter = [...RADII].reverse().find((r) => r < store.settings.radius);
    if (drawing && store.settings.antialias) {
      this.offer('Turning off smooth edges would ease the load, but edges will look more jagged. It applies the next time you load the game.', 'Turn them off', () => store.set('antialias', false));
      return true;
    }
    if (shorter === undefined) return false;
    this.offer(`A shorter render distance (${shorter} instead of ${store.settings.radius}) would ease the load, but you will see less of the world.`, `Use ${shorter}`, () => store.set('radius', shorter));
    return true;
  }

  private offer(text: string, yes: string, accept: () => void): void {
    const close = () => this.suggestion.classList.add('hidden');
    this.suggestion.classList.remove('hidden');
    this.suggestion.replaceChildren(
      h('strong', '', 'The game is running slowly'),
      h('p', '', text),
      button('secondary-btn', yes, () => {
        accept();
        close();
      }),
      button('secondary-btn', 'No thanks', close),
    );
  }

  private apply(): void {
    const { store, game, renderer } = this.src;
    renderer.setScale(store.settings.scale / 100);
    renderer.setGlow(store.settings.glow);
    renderer.setShadows(store.settings.shadows);
    renderer.setSsao(store.settings.ssao);
    renderer.setWaterDetail(store.settings.waterDetail);
    renderer.setShafts(store.settings.shafts);
    renderer.setVolClouds(store.settings.volClouds);
    renderer.setFarTerrain(store.settings.farTerrain);
    renderer.setVoxelTrace(store.settings.voxelTrace);
    renderer.post.sharpen = store.settings.sharpen;
    renderer.setSmoothEdges(store.settings.antialias);
    renderer.setViewRadius(store.settings.radius);
    renderer.setGrassQuality(store.settings.grass);
    renderer.setWindMotion(store.settings.windMotion);
    game.set_soft_blocks(store.settings.softBlocks);
    renderer.grass.invalidate();
    game.set_wind_motion(store.settings.windMotion);
    game.set_view_radius(store.settings.radius);
  }

  private choices(label: string, names: string[], current: () => number, pick: (i: number) => void): HTMLElement {
    const row = h('div', 'comfort-row');
    const buttons = names.map((n, i) => button('secondary-btn', n, () => pick(i)));
    this.sync.push(() => buttons.forEach((b, i) => b.classList.toggle('active', i === current())));
    row.append(h('span', 'comfort-label', label), h('div', 'comfort-choices'));
    row.lastElementChild!.append(...buttons);
    return row;
  }
}

/** What a step from `from` to `to` changed, as a phrase. */
function changed(from: Rung, to: Rung): string {
  const parts: string[] = [];
  if (from.glow !== to.glow || from.shadows !== to.shadows) parts.push(to.glow ? 'glow and sun shadows are on' : 'glow and sun shadows are off');
  if (from.scale !== to.scale) parts.push(`the picture is ${to.scale}% sharp`);
  return parts.join(' and ') || 'nothing changed';
}
