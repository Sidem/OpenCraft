// The town part of a depot's machine panel (ui/machine.ts), shown on top: the town and its stage, whether it is stalled,
// the open order with a progress bar a line, each upkeep good with how many minutes the depot holds, its food as
// Carbs, Fat and Protein energy a minute (a colour chip each, `food-strip.ts`) with minutes held, and the perk. Read
// from the engine (`town_panel`, `town_heading`, `town_perk`) and redrawn only when those numbers change; the depot's
// slots, the take button and the put-in buttons stay the machine panel's. Hidden for any other machine. A harbour's
// contract work and its product choice follow the perk (ui/harbour.ts).
// A new kind or stage needs no change here: names and numbers come from the engine.

import './town.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';
import { HarbourSection } from './harbour';

type Pos = [number, number, number];

const ICON_PX = 64;

export class TownSection {
  readonly el = h('section', 'tp-town hidden');
  private readonly heading = h('p', 'mp-status');
  private readonly stall = h('p', 'tp-stall');
  private readonly perk = h('p', 'mp-note');
  private readonly orderHead = h('h3');
  private readonly order = h('div', 'tp-lines');
  private readonly upkeepHead = h('h3');
  private readonly upkeep = h('div', 'tp-lines');
  private readonly harbour: HarbourSection;
  private drawn = '';

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
  ) {
    this.harbour = new HarbourSection(game, icon);
    this.el.append(this.heading, this.stall, this.upkeepHead, this.upkeep, this.perk, this.harbour.el, this.orderHead, this.order);
  }

  /** Redraws for the depot at `pos`; false (and hidden) when no town's depot is there. */
  update(pos: Pos): boolean {
    const g = this.game;
    const data = g.town_panel(...pos);
    this.el.classList.toggle('hidden', data.length === 0);
    if (data.length === 0) return false;
    this.harbour.update(pos);
    const credit = g.town_payment_credit(...pos);
    const key = data.join(',') + '|' + credit.join(',');
    if (key === this.drawn) return true;
    this.drawn = key;

    const [, built, stages, stalled, orderLines] = data;
    this.heading.textContent = g.town_heading(...pos);
    this.stall.textContent = stalled ? 'Stalled: a minute of its upkeep is missing. The order waits for supplies.' : '';
    this.stall.classList.toggle('hidden', !stalled);
    this.perk.textContent = g.town_perk(...pos);

    this.orderHead.textContent = built < stages ? `For the next stage (${built + 1} of ${stages})` : 'Fully grown';
    const order: HTMLElement[] = [];
    for (let i = 0; i < orderLines; i++) {
      const [item, got, want] = data.slice(5 + i * 3, 8 + i * 3);
      order.push(this.line(item, `${fmt(got)} / ${fmt(want)}`, got / Math.max(want, 1), got >= want));
    }
    this.order.replaceChildren(...order);

    const at = 5 + orderLines * 3;
    this.upkeepHead.textContent = built === 0 ? 'Camp upkeep per minute' : 'Next payment · once a minute';
    const [saved, carriedBefore, nextCredit, scale] = credit.length >= 6 ? credit : [0, 0, 0, 100000];
    const upkeep: HTMLElement[] = [];
    for (let i = 0; i < data[at]; i++) {
      const [item, n, held] = data.slice(at + 1 + i * 3, at + 4 + i * 3);
      const base = credit.length > 6 + i ? credit[6 + i] : n;
      const bill = base > n ? `${fmt(n)} (was ${fmt(base)})` : fmt(n);
      const stock = held < n ? 'add ' + fmt(n - held) : fmt(held) + ' held';
      const row = this.line(item, bill + ' · ' + stock, -1, held >= n);
      row.classList.toggle('short', built > 0 && held < n);
      upkeep.push(row);
    }
    const food = at + 1 + data[at] * 3;
    const extras: string[] = [];
    for (let i = 0; i < data[food]; i++) {
      const k = food + 1 + 2 * i;
      extras.push(data[k + 1] + ' × ' + g.item_name(data[k]));
    }
    const creditPct = scale > 0 ? Math.floor((nextCredit * 100) / scale) : 0;
    const beforePct = scale > 0 ? Math.floor((carriedBefore * 100) / scale) : 0;
    const parts: string[] = [];
    if (saved > 0) parts.push(`Saves ${fmt(saved)} item${saved === 1 ? '' : 's'}`);
    if (creditPct > 0) parts.push(`${creditPct}% toward next saved item`);
    else if (beforePct > 0 && extras.length === 0) parts.push(`${beforePct}% credit carried`);
    const note = extras.length
      ? `${parts.length ? parts.join(' · ') + ' · ' : ''}Using ${extras.join(' + ')}.`
      : parts.length
        ? `${parts.join(' · ')} · Deliver food or wool to lower the next bill.`
        : 'Optional · food and wool save materials here, carbs, fat and protein together the most.';
    upkeep.push(h('p', 'mp-note', note));
    this.upkeep.replaceChildren(...upkeep);
    return true;
  }

  /** A line: the item's icon and name, a figure, and a progress bar unless `fill` is negative. */
  private line(item: number, figure: string, fill: number, done: boolean): HTMLElement {
    const row = h('div', done ? 'tp-line done' : 'tp-line');
    const c = h('canvas', 'mp-chip-icon');
    c.width = c.height = ICON_PX;
    c.getContext('2d')!.drawImage(this.icon(item), 0, 0);
    row.append(c, h('span', 'tp-name', this.game.item_name(item)), h('span', 'tp-figure', figure));
    if (fill >= 0) {
      const bar = h('div', 'mp-bar tp-bar');
      const f = h('div', 'mp-bar-fill');
      f.style.transform = `scaleX(${Math.min(fill, 1)})`;
      bar.append(f);
      row.append(bar);
    }
    return row;
  }
}

function fmt(n: number): string {
  return n.toLocaleString('en-US');
}