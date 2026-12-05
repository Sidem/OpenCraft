// The plan card (in #hud-left): what the blueprint in hand, else the ghosts around, take, while the player plans or
// builds. One tile per part, its bar green for what is carried, blue for what is on its way and amber for what lies in
// boxes the personal drone reaches. Below it what nobody can fetch or craft, with the machine that makes it or the tech
// to research. No mouse here, so its two keys (plan-keys.ts) are printed on it: Y gets the parts, Shift+Y switches to
// raw materials. All of it is counted by the engine (`plan_parts.rs`); redrawn only when a number changed.

import './plan-card.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';
import { keyLabels } from './keyboard-layout';

/** Milliseconds between two looks at the numbers. */
const PAUSE = 200;
const MAX_TILES = 16;
const MAX_SHORT = 5;
const ICON_PX = 64;

export class PlanCard {
  private readonly el = h('section', 'plan-card hidden');
  private raw = false;
  private next = 0;
  private drawn = '';

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
  ) {
    document.getElementById('hud-left')!.append(this.el);
  }

  /** Shift+Y: parts, or what they are made of from the ground up. */
  toggleRaw(): void {
    this.raw = !this.raw;
    this.next = 0;
  }

  /** Call every frame. */
  update(now: number): void {
    const g = this.game;
    if (now < this.next) return;
    this.next = now + PAUSE;
    const rows = g.planning() ? Array.from(g.plan_parts(this.raw)) : [];
    this.el.classList.toggle('hidden', rows.length === 0);
    if (rows.length === 0) {
      this.drawn = '';
      return;
    }
    const short = Array.from(g.plan_short());
    const state = [rows, short, g.plan_gathering(), this.raw, keyLabels.label('KeyY')].join('|');
    if (state !== this.drawn) this.draw(rows, short);
    this.drawn = state;
  }

  private draw(rows: number[], short: number[]): void {
    const busy = this.game.plan_gathering();
    const step = this.game.plan_part_fields();
    const head = h('div', 'plan-head');
    head.append(h('span', 'plan-title', this.raw ? 'Raw materials' : 'Parts'));
    head.append(h('span', 'ghost-cap', keyLabels.label('KeyY')), h('span', 'plan-key', busy ? 'Stop' : 'Get'));
    const shift = h('span', 'ghost-cap', `⇧ ${keyLabels.label('KeyY')}`);
    head.append(shift, h('span', 'plan-key', this.raw ? 'Parts' : 'Raw'));
    const tiles = h('div', 'plan-tiles');
    for (let i = 0; i < rows.length && i < MAX_TILES * step; i += step) tiles.append(this.tile(rows.slice(i, i + step)));
    const more = rows.length / step - MAX_TILES;
    if (more > 0) tiles.append(h('span', 'plan-more', `+${more}`));
    this.el.classList.toggle('busy', busy);
    this.el.replaceChildren(head, tiles);
    if (short.length === 0 || this.raw) return;
    const list = h('div', 'plan-short');
    for (let i = 0; i < short.length && i < MAX_SHORT * 4; i += 4) list.append(this.shortRow(short.slice(i, i + 4)));
    if (short.length / 4 > MAX_SHORT) list.append(h('span', 'plan-more', `+${short.length / 4 - MAX_SHORT}`));
    this.el.append(list);
  }

  private tile([item, need, have, boxes, coming]: number[]): HTMLElement {
    const el = h('div', `plan-tile${have >= need ? ' done' : have + boxes + coming >= need ? '' : ' lack'}`);
    const bar = h('span', 'plan-bar');
    let left = need;
    for (const [kind, n] of [['have', have], ['coming', coming], ['boxes', boxes]] as const) {
      const part = h('i', kind);
      part.style.width = `${(100 * Math.min(n, left)) / need}%`;
      left -= Math.min(n, left);
      bar.append(part);
    }
    const count = h('span', 'plan-count', have >= need ? `✓ ${amount(need)}` : `${amount(have)}/${amount(need)}`);
    el.append(this.canvas(item), count, bar);
    return el;
  }

  /** What is missing and where it comes from: a machine, a tech, or the world. */
  private shortRow([item, n, how, what]: number[]): HTMLElement {
    const el = h('div', 'plan-lack');
    el.append(this.canvas(item), h('span', 'plan-count', amount(n)));
    if (how === 1) el.append(h('span', 'plan-from', '←'), this.canvas(what), h('span', 'plan-name', this.game.item_name(what)));
    else if (how === 2) el.append(h('span', 'plan-from', '🔒'), h('span', 'plan-name', this.game.tech_name(what)));
    else el.append(h('span', 'plan-name', this.game.item_name(item)));
    return el;
  }

  private canvas(item: number): HTMLCanvasElement {
    const c = h('canvas', 'plan-icon');
    c.width = c.height = ICON_PX;
    c.getContext('2d')!.drawImage(this.icon(item), 0, 0);
    return c;
  }
}

/** 12400 as "12.4k": a tile has room for a few digits. */
function amount(n: number): string {
  return n < 10_000 ? String(n) : `${Math.round(n / 100) / 10}k`;
}