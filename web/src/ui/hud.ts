// In-game HUD: crosshair, the top-centre column (#hud-top: target name with detail text and mining bar; the scanner
// pointer joins it from prospect.ts), the left-edge helper status line (#hud-left), hotbar, pickup toasts (and a town's news when it stalls
// or is supplied again: `town_states` compared with the last look, `town_news` for the words; the space elevator's
// sections and stalls the same way: `elevator_state`, `elevator_news`),
// the muted badge and the F3 debug overlay. Reads from the engine each frame; hotbar slots redraw only
// when `inventory_version` changes. `itemIcon` renders the item icons other panels reuse, `showAmount` a
// slot's count or, for a tool (whose count is its uses left), its wear bar.

import './hud.css';
import './hud-columns.css';
import './target-card.css';
import type { FrameTimes } from '../render/frame-stats';
import type { Game } from '../wasm/engine.js';
import { HeldName } from './held-name';
import { paintLeftMark, paintTierChip } from './icon-marks';
import { paintBox, paintParts } from './icon-paint';
import { drawSprite } from './icon-sprite';
import { keyLabels } from './keyboard-layout';
import { OffhandSlot } from './offhand';
import { parseTargetCard, renderTargetCard } from './target-card';
import { type HudControl, renderHudControls } from './target-controls';

const ICON_PX = 64;
const TOAST_MS = 2600;
/** A toast count that means "went into orbit" (keys below it are launch toasts, one per satellite kind). */
const LAUNCHED = -100000;
/** How often the target's detail text (deposit size, machine status) is refreshed. */
const DETAIL_MS = 150;
/** Extra status line and control chips for a belt item (`target_item_state`: 1 pointed, 2 selected, 3 out of reach, 4 in splitter). */
function itemHudExtras(state: number): { note: string; controls: HudControl[] } {
  switch (state) {
    case 1:
      return { note: '', controls: [{ spec: 'I', label: 'Pick up' }, { spec: 'LMB', label: 'Keep selected' }] };
    case 2:
      return { note: 'Selected', controls: [{ spec: 'I', label: 'Pick up' }] };
    case 3:
      return { note: 'Selected · out of reach', controls: [] };
    case 4:
      return { note: 'Selected · held in a splitter', controls: [] };
    default:
      return { note: '', controls: [] };
  }
}
/** Toast keys below this are towns' news, one per town; how often the towns' states are read; `town_states`'s values
 * (api/towns.rs) for a stalled and a dormant town. */
const TOWN_KEY = -200000;
const CODEX_KEY = -300000;
const ELEVATOR_KEY = -400000;
const TOWN_MS = 1000;
const STALLED = 1;
const DORMANT = 2;

interface Slot {
  root: HTMLDivElement;
  icon: HTMLCanvasElement;
  count: HTMLSpanElement;
  item: number;
  n: number;
}

interface Toast {
  el: HTMLDivElement;
  label: HTMLSpanElement;
  count: number;
  until: number;
}

export interface DebugInfo {
  frames: FrameTimes;
  frameMs: number;
  workMs: number;
  meshes: number;
  visible: number;
  drawCalls: number;
  quads: number;
}

const $ = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;

/** Counts how often the item icons were redrawn from new layers (`Hud.repaintLayers`); panels that keep their own copies compare it. */
export const iconEpoch = { n: 0 };

/** Shows a slot's amount: the count, or a wear bar for a tool (its count is the uses left; hud.css). */
export function showAmount(game: Game, root: HTMLElement, count: HTMLElement, item: number, n: number): void {
  const uses = n > 0 ? game.tool_uses(item) : 0;
  root.classList.toggle('tool', uses > 0);
  if (uses > 0) root.style.setProperty('--wear', String(n / uses));
  count.textContent = uses === 0 && n > 1 ? String(n) : '';
}

/** DOM overlay: hotbar, target readout, mining progress, pickup toasts and the F3 debug panel. */
export class Hud {
  private readonly slots: Slot[] = [];
  private readonly offhand: OffhandSlot;
  private readonly icons = new Map<number, HTMLCanvasElement>();
  private readonly layers: HTMLCanvasElement[] = [];
  /** Block names, for the target readout. */
  private readonly names: string[] = [];
  private readonly toasts = new Map<number, Toast>();
  private invVersion = -1;
  private readonly heldName: HeldName;
  private debugVisible = false;
  private lastDebug = 0;
  private lastDetail = 0;
  private detailKey = '';
  private cardCache = '';
  private controlsKey: string | null = null;

  private readonly target = $<HTMLDivElement>('target');
  private readonly targetName = $<HTMLSpanElement>('target-name');
  private readonly targetBadges = $<HTMLSpanElement>('target-badges');
  private readonly targetDetail = $<HTMLDivElement>('target-detail');
  private readonly targetControls = $<HTMLDivElement>('target-controls');
  private readonly mineFill = $<HTMLDivElement>('mine-fill');
  private readonly helperStatus = $<HTMLDivElement>('helper-status');
  private helperText = '';
  private townStates: number[] | null = null;
  private elevatorState: number | null = null;
  private codexMask: number | null = null;
  private lastTowns = 0;
  private readonly toastBox = $<HTMLDivElement>('toasts');
  private readonly debug = $<HTMLPreElement>('debug');
  private readonly mutedBadge = $<HTMLDivElement>('muted');

  constructor(private readonly game: Game, texPixels: Uint8Array, texSize: number) {
    const layerBytes = texSize * texSize * 4;
    for (let i = 0; i * layerBytes < texPixels.length; i++) {
      const c = document.createElement('canvas');
      c.width = c.height = texSize;
      const data = new ImageData(new Uint8ClampedArray(texPixels.slice(i * layerBytes, (i + 1) * layerBytes)), texSize, texSize);
      c.getContext('2d')!.putImageData(data, 0, 0);
      this.layers.push(c);
    }
    for (let id = 0; id < game.block_count(); id++) this.names.push(game.block_name(id));

    const bar = $<HTMLDivElement>('hotbar');
    for (let i = 0; i < game.hotbar_size(); i++) {
      const root = document.createElement('div');
      root.className = 'slot';
      const key = document.createElement('span');
      key.className = 'key';
      key.textContent = String(i + 1);
      const icon = document.createElement('canvas');
      icon.width = icon.height = ICON_PX;
      const count = document.createElement('span');
      count.className = 'count';
      root.append(key, icon, count);
      bar.append(root);
      this.slots.push({ root, icon, count, item: -1, n: -1 });
    }
    this.offhand = new OffhandSlot(game, (item) => this.itemIcon(item));
    bar.append(this.offhand.root);
    this.heldName = new HeldName(game);
    bar.append(this.heldName.el);
    keyLabels.subscribe(() => {
      this.controlsKey = null;
      this.cardCache = '';
    });
  }

  /** Swaps in new pixels for texture layers (a tier palette: render/tier-wire.ts) and redraws every icon from them. */
  repaintLayers(pixels: Map<number, Uint8Array>): void {
    for (const [layer, data] of pixels) {
      const c = this.layers[layer];
      c.getContext('2d')!.putImageData(new ImageData(new Uint8ClampedArray(data), c.width, c.height), 0, 0);
    }
    this.icons.clear();
    iconEpoch.n++;
    for (const slot of this.slots) slot.item = -1; // the hotbar redraws its icons on the next update,
    this.invVersion = -1; // which only looks at the slots when the inventory version moved
  }

  toggleDebug(): void {
    this.debugVisible = !this.debugVisible;
    this.debug.classList.toggle('hidden', !this.debugVisible);
  }

  setMuted(muted: boolean): void {
    this.mutedBadge.classList.toggle('hidden', !muted);
  }

  update(now: number, info: DebugInfo): void {
    const g = this.game;

    if (g.inventory_version() !== this.invVersion) {
      this.invVersion = g.inventory_version();
      const selected = g.selected_slot();
      this.slots.forEach((s, i) => {
        const item = g.slot_item(i);
        const n = g.slot_count(i);
        s.root.classList.toggle('selected', i === selected);
        s.root.dataset.item = n > 0 ? String(item) : '';
        s.root.dataset.count = n > 0 ? String(n) : '';
        s.root.title = '';
        if (item !== s.item || n !== s.n) {
          const ctx = s.icon.getContext('2d')!;
          ctx.clearRect(0, 0, ICON_PX, ICON_PX);
          if (n > 0) ctx.drawImage(this.itemIcon(item), 0, 0);
          showAmount(g, s.root, s.count, item, n);
          s.item = item;
          s.n = n;
        }
      });
      this.offhand.update();
    }
    this.heldName.update(now);

    const line = g.line_label();
    if (line !== '') {
      // Tool/placement preview (title on first line, structured visual rows and control chips below).
      const cut = line.indexOf('\n');
      const title = cut < 0 ? line : line.slice(0, cut);
      const rest = cut < 0 ? '' : line.slice(cut + 1);
      this.target.classList.remove('hidden', 'mining');
      this.showCard(title, rest, []);
      this.detailKey = '';
    } else if (g.has_target() || g.target_item_state() !== 0) {
      this.target.classList.remove('hidden');
      // A belt item under the crosshair, or the one clicked and kept selected, is named instead of its belt.
      const itemName = g.target_item_name();
      const title = itemName || g.target_name();
      const itemState = g.target_item_state();
      const p = g.mine_progress();
      this.mineFill.style.transform = `scaleX(${p})`;
      this.target.classList.toggle('mining', p > 0);
      // Refresh at once on a new target, then a few times a second for live machine status.
      const key = `${g.target_x()},${g.target_y()},${g.target_z()},${g.target_block()},${itemName},${itemState},${iconEpoch.n}`;
      if (key !== this.detailKey || now - this.lastDetail > DETAIL_MS) {
        this.detailKey = key;
        this.lastDetail = now;
        const item = itemHudExtras(itemState);
        const body = [g.target_detail(), item.note].filter(Boolean).join('\n');
        this.showCard(title, body, item.controls);
      }
    } else {
      this.target.classList.add('hidden');
      this.detailKey = '';
      this.cardCache = '';
      this.showControls([]);
    }

    const helpers = g.helper_status();
    if (helpers !== this.helperText) {
      this.helperText = helpers;
      this.helperStatus.textContent = helpers;
      this.helperStatus.classList.toggle('hidden', helpers === '');
    }

    while (g.next_pickup()) this.pushToast(g.pickup_item(), g.pickup_count(), now);
    for (let sat = g.next_launch(); sat !== 0; sat = g.next_launch()) this.pushToast(sat, LAUNCHED, now);
    if (now - this.lastTowns > TOWN_MS) {
      this.townNews(now);
      this.elevatorNews(now);
      this.codexNews(now);
    }
    for (const [item, t] of this.toasts) {
      if (now > t.until) {
        this.toasts.delete(item);
        t.el.classList.add('out');
        setTimeout(() => t.el.remove(), 300);
      }
    }

    if (this.debugVisible && now - this.lastDebug > 200) {
      this.lastDebug = now;
      const f = (v: number, d = 1) => v.toFixed(d);
      const yawDeg = ((g.yaw() * 180) / Math.PI + 360) % 360;
      const facing = ['N (-Z)', 'E (+X)', 'S (+Z)', 'W (-X)'][Math.round(yawDeg / 90) % 4];
      this.debug.textContent = [
        `OpenCraft · ${f(info.frames.fps, 0)} fps · slowest 5% over ${f(info.frames.current.summary().p95Ms, 0)} ms · script ${f(info.frameMs, 2)} ms/frame · worldgen+mesh ${f(info.workMs, 2)} ms`,
        `XYZ ${f(g.player_x(), 2)} / ${f(g.player_y(), 2)} / ${f(g.player_z(), 2)}   facing ${facing}`,
        `mode ${g.flying() ? 'fly' : 'walk'}${g.on_ground() ? ' · on ground' : ''}`,
        `chunks ${g.chunks_loaded()} loaded · ${g.chunks_pending()} queued · ${g.chunks_dirty()} awaiting mesh`,
        `meshes ${info.meshes} · drawn ${info.visible} · ${info.drawCalls} draw calls · ${(info.quads / 1000).toFixed(1)}k quads`,
        `items ${g.item_entities()}` +
          (g.has_target() ? ` · target ${this.names[g.target_block()]} @ ${g.target_x()} ${g.target_y()} ${g.target_z()}` : ''),
        `factory ${g.belts()} belts · ${g.miners()} miners · ${g.boxes()} boxes · ${g.deposits_tracked()} deposits tracked`,
      ].join('\n');
    }
  }

  /** Renders the visual target card and its control chips, skipping DOM work when unchanged. */
  private showCard(title: string, rawBody: string, extraControls: HudControl[]): void {
    const cache = `${iconEpoch.n}\0${title}\0${rawBody}\0${extraControls.map((c) => `${c.spec}=${c.label}`).join('\t')}`;
    if (cache === this.cardCache) return;
    this.cardCache = cache;
    const parsed = parseTargetCard(rawBody);
    renderTargetCard(this.targetName, this.targetBadges, this.targetDetail, title, parsed, {
      itemIcon: (id) => this.itemIcon(id),
      itemName: (id) => this.game.item_name(id),
      tierColour: (id) => this.game.item_tier_colour(id),
    });
    this.showControls([...parsed.controls, ...extraControls]);
  }

  /** Redraws `#target-controls` only when the list of control chips changes. */
  private showControls(controls: HudControl[]): void {
    const key = controls.map((c) => `${c.spec}=${c.label}`).join('\t');
    if (key === this.controlsKey) return;
    this.controlsKey = key;
    renderHudControls(this.targetControls, controls);
  }

  /** A toast per item, adding up; a tool shows no amount, and `LAUNCHED` that a
   * satellite went into orbit (`next_launch`). */
  private pushToast(item: number, count: number, now: number): void {
    const tool = this.game.tool_uses(item) > 0;
    if (count === LAUNCHED) {
      const key = LAUNCHED - item;
      const existing = this.toasts.get(key);
      if (existing) existing.until = now + TOAST_MS;
      else this.addToast(key, item, 'in orbit', 0, now);
      return;
    }
    const key = item;
    const text = (n: number) => (!tool ? `+${n}` : '');
    const existing = this.toasts.get(key);
    if (existing) {
      existing.count += count;
      existing.label.textContent = text(existing.count);
      existing.until = now + TOAST_MS;
      existing.el.classList.remove('bump');
      void existing.el.offsetWidth;
      existing.el.classList.add('bump');
      return;
    }
    this.addToast(key, item, text(count), count, now);
  }

  /** Toasts each town that stalled or is supplied again since the last look (the first look only remembers). */
  private townNews(now: number): void {
    this.lastTowns = now;
    const states = Array.from(this.game.town_states());
    const before = this.townStates;
    this.townStates = states;
    if (!before) return;
    states.forEach((state, i) => {
      if (before[i] === undefined || state === before[i] || state === DORMANT || before[i] === DORMANT) return;
      this.toasts.get(TOWN_KEY - i)?.el.remove();
      const stalled = state === STALLED;
      const label = stalled ? 'stalled' : 'supplied';
      this.addToast(TOWN_KEY - i, this.game.town_depot_item(), label, 0, now, this.game.town_news(i));
      this.toasts.get(TOWN_KEY - i)!.el.classList.toggle('warn', stalled);
    });
  }

  /** Toasts the space elevator's news when a section is done or its climbers stall or are supplied (not when it is
   *  placed, broken or put back). */
  private elevatorNews(now: number): void {
    const state = this.game.elevator_state();
    const before = this.elevatorState;
    this.elevatorState = state;
    if (before === null || state === before || state === 0 || before === 0) return;
    this.toasts.get(ELEVATOR_KEY)?.el.remove();
    const stalled = state % 2 === 0;
    this.addToast(ELEVATOR_KEY, this.game.elevator_anchor_item(), stalled ? 'stalled' : 'climbing', 0, now, this.game.elevator_news());
    this.toasts.get(ELEVATOR_KEY)!.el.classList.toggle('warn', stalled);
  }

  /** Toasts each codex achievement newly unlocked since the previous check (first check only snapshots). */
  private codexNews(now: number): void {
    const mask = this.game.codex_unlocked_mask();
    const before = this.codexMask;
    this.codexMask = mask;
    if (before === null) return;
    const newly = mask & ~before;
    if (newly === 0) return;
    const count = this.game.codex_achievement_count();
    for (let i = 0; i < count; i++) {
      if ((newly & (1 << i)) === 0) continue;
      const [title, , iconStr] = this.game.codex_achievement(i).split('\n');
      this.toasts.get(CODEX_KEY - i)?.el.remove();
      this.addToast(CODEX_KEY - i, Number(iconStr) || 0, 'Achievement', 0, now, title);
    }
  }

  private addToast(key: number, item: number, amount: string, count: number, now: number, words = ''): void {
    const el = document.createElement('div');
    el.className = 'toast';
    const icon = document.createElement('canvas');
    icon.width = icon.height = ICON_PX;
    icon.getContext('2d')!.drawImage(this.itemIcon(item), 0, 0);
    const label = document.createElement('span');
    label.className = 'amount';
    label.textContent = amount;
    const name = document.createElement('span');
    name.textContent = words || this.game.item_name(item);
    el.append(icon, label, name);
    this.toastBox.append(el);
    this.toasts.set(key, { el, label, count, until: now + TOAST_MS });
  }

  /** Isometric icon using the same box assembly as the loose item (blocks keep their single box), fitted to fill the
   * box; a plant-drawn block is its flat picture (`icon-sprite.ts`). */
  itemIcon(item: number): HTMLCanvasElement {
    let c = this.icons.get(item);
    if (c) return c;
    c = document.createElement('canvas');
    c.width = c.height = ICON_PX;
    const ctx = c.getContext('2d')!;
    ctx.imageSmoothingQuality = 'high'; // layers are 64 px and drawn at about 16: filter them down
    const info = this.game.item_icon(item);
    this.icons.set(item, c);
    if (info.length < 10) return c;
    if (info[9]) {
      drawSprite(ctx, this.layers[info[1]], ICON_PX, info[6]);
      return c;
    }
    // The engine's fit (`item_models::icon_frame`) scales each icon to its own bounds, so a thin tool fills the box as
    // a block does.
    const view = { px: ICON_PX, S: ICON_PX * info[6], cx: info[7], cy: info[8] };
    const model = this.game.item_model(item);
    if (model.length) paintParts(ctx, this.layers, view, model, this.game.item_model_floats());
    else paintBox(ctx, this.layers, view, 0, 0, 0, info[3], info[4], info[5], 0, info[0], info[1]);
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    const tier = this.game.item_tier(item), mk = this.game.tier_numbers_shown() ? tier + 1 : undefined;
    if (tier >= 0) paintTierChip(ctx, ICON_PX, this.game.item_tier_colour(item), mk);
    if (this.game.item_left_hand(item)) paintLeftMark(ctx, ICON_PX);
    return c;
  }
}
