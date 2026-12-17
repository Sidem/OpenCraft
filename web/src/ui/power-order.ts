// Which fuel-burning generators a grid draws on first (the engine's `factory/dispatch.rs`). `PowerOrder` is the world's
// order of the fuelled kinds, a row of chips in the Power tab (analytics-power.ts) moved with their arrows;
// `PowerPriority` is one generator's First / Normal / Last switch in its machine panel (machine.ts), which beats the
// kind order. Both read the engine every refresh and queue `set_power_order` / `set_power_priority`.

import './power-order.css';
import type { Game } from '../wasm/engine.js';
import { hex } from './analytics-format';
import { dot } from './analytics-tab';
import { button, h } from './dom';

const LEVELS = ['First', 'Normal', 'Last'];
const LEVEL_TIPS = [
  'Runs before every Normal generator on its grid, whatever its kind',
  'Runs in the order of the Power tab',
  'Runs only when every other generator on its grid is used up',
];

export class PowerOrder {
  readonly el = h('section', 'po-order');
  private readonly row = h('ol', 'po-chips');
  private names: string[] = [];
  private colours: string[] = [];
  private drawn = '';

  constructor() {
    const head = h('h3', '', 'Burn fuel in this order');
    head.title = 'Sun, wind, water, batteries and beamed power always come first; then the grids burn fuel in this order';
    this.el.append(head, this.row);
  }

  refresh(g: Game): void {
    if (this.names.length === 0) {
      this.names = g.power_kinds().split('\n');
      this.colours = Array.from(g.power_kind_colours(), hex);
    }
    const order = Array.from(g.power_order());
    const key = order.join(',');
    if (key === this.drawn) return;
    this.drawn = key;
    this.row.replaceChildren(
      ...order.map((kind, i) => {
        const chip = h('li', 'po-chip');
        chip.dataset.kind = String(kind);
        const earlier = button('po-move', '◀', () => g.set_power_order(swap(order, i, i - 1)));
        earlier.title = 'Burn earlier';
        earlier.disabled = i === 0;
        const later = button('po-move', '▶', () => g.set_power_order(swap(order, i, i + 1)));
        later.title = 'Burn later';
        later.disabled = i === order.length - 1;
        chip.append(earlier, h('span', 'po-rank', String(i + 1)), dot(this.colours[kind]), h('span', '', this.names[kind]), later);
        return chip;
      }),
    );
  }
}

export class PowerPriority {
  readonly el = h('div', 'po-priority hidden');
  private readonly buttons: HTMLButtonElement[];
  private pos: [number, number, number] = [0, 0, 0];

  constructor(private readonly game: Game) {
    this.el.title = 'Which generators on the grid run first';
    this.buttons = LEVELS.map((label, level) => {
      const b = button('po-level', label, () => this.game.set_power_priority(...this.pos, level));
      b.title = LEVEL_TIPS[level];
      return b;
    });
    this.el.append(h('span', 'po-label', 'Priority'), ...this.buttons);
  }

  update(pos: [number, number, number]): void {
    this.pos = pos;
    const level = this.game.power_priority(...pos);
    this.el.classList.toggle('hidden', level < 0);
    this.buttons.forEach((b, i) => b.setAttribute('aria-pressed', String(i === level)));
  }
}

function swap(order: number[], a: number, b: number): Uint8Array {
  const out = order.slice();
  [out[a], out[b]] = [out[b], out[a]];
  return Uint8Array.from(out);
}
