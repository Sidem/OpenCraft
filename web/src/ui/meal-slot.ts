// The meal slot (FOOD-RETUNE; engine `food/hunger.rs` reserve): the ready-to-eat stack auto-eat takes from, drawn as a
// slot with the stomach's fill as a bar along its foot, amber when low, and a dot that is green while auto-eat is on.
// The HUD shows it at the end of the hotbar (`hunger-cue.ts`); the inventory screen makes it clickable
// (`meal-reserve.ts`). Reads every number from `game.hunger_state()`; never mirrors an engine constant.

import './meal-slot.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';
import { showAmount } from './hud';

const ICON_PX = 64;

export class MealSlot {
  readonly root = h('div', 'slot meal-slot');
  private readonly icon = h('canvas');
  private readonly count = h('span', 'count');
  private readonly fill = h('div', 'meal-fill');
  private readonly auto = h('span', 'meal-auto');
  private item = -1;
  private n = -1;
  private last = '';

  constructor(private readonly game: Game, private readonly drawIcon: (item: number) => HTMLCanvasElement) {
    this.icon.width = this.icon.height = ICON_PX;
    const bar = h('div', 'meal-bar');
    bar.append(this.fill);
    this.root.append(this.auto, this.icon, this.count, bar);
  }

  /** Redraws what changed. `always`: show it even while hunger is paused (the inventory screen). */
  update(always: boolean): void {
    const [sat, max, resItem, resCount, autoOn, draining, lowWarn, projMin] = this.game.hunger_state();
    const show = !this.game.is_creative() && (always || draining === 1 || resCount > 0);
    this.root.classList.toggle('hidden', !show);
    if (!show) return;
    const item = resCount > 0 ? resItem : 0;
    if (item !== this.item || resCount !== this.n) {
      const ctx = this.icon.getContext('2d')!;
      ctx.clearRect(0, 0, ICON_PX, ICON_PX);
      if (resCount > 0) ctx.drawImage(this.drawIcon(item), 0, 0);
      showAmount(this.game, this.root, this.count, item, resCount);
      this.root.dataset.item = resCount > 0 ? String(item) : '';
      this.root.dataset.count = resCount > 0 ? String(resCount) : '';
      this.item = item;
      this.n = resCount;
    }
    const pct = max > 0 ? Math.round((sat * 100) / max) : 100;
    const key = `${pct} ${autoOn} ${lowWarn} ${projMin}`;
    if (key === this.last) return;
    this.last = key;
    this.fill.style.width = `${pct}%`;
    this.root.classList.toggle('low', lowWarn === 1);
    this.auto.classList.toggle('on', autoOn === 1);
    const dur = projMin >= 60 ? `${Math.floor(projMin / 60)} h ${projMin % 60} min` : `${projMin} min`;
    this.root.title = `Meal slot · ${dur} of food · auto-eat ${autoOn === 1 ? 'on' : 'off'}`;
  }
}
