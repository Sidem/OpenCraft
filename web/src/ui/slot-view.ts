// One inventory-screen slot as drawn (inventory.ts): its icon, its count or wear bar, and its hover text (name, uses
// left, what worn gear does). Redraws the icon only when the item or count changed. To show more on a slot: here.

import type { Game } from '../wasm/engine.js';
import { iconEpoch, showAmount } from './hud';

export const ICON_PX = 64;

export interface SlotView {
  root: HTMLDivElement;
  icon: HTMLCanvasElement;
  count: HTMLSpanElement;
  item: number;
  n: number;
}

/** The icon epoch each slot was last drawn in: a new tier palette (`hud.repaintLayers`) redraws every slot. */
const drawn = new WeakMap<SlotView, number>();

/** Shows `n` of `item` (nothing when `n` is 0) in slot `s`; `data-item` and `data-count` feed the controls bar and
 * the rich hover info box (`item-tooltip.ts`). */
export function drawSlot(game: Game, icon: (item: number) => HTMLCanvasElement, s: SlotView, item: number, n: number): void {
  s.root.title = '';
  s.root.dataset.item = n > 0 ? String(item) : '';
  s.root.dataset.count = n > 0 ? String(n) : '';
  if (item === s.item && n === s.n && drawn.get(s) === iconEpoch.n) return;
  drawn.set(s, iconEpoch.n);
  const ctx = s.icon.getContext('2d')!;
  ctx.clearRect(0, 0, ICON_PX, ICON_PX);
  if (n > 0) ctx.drawImage(icon(item), 0, 0);
  showAmount(game, s.root, s.count, item, n);
  s.item = item;
  s.n = n;
}
