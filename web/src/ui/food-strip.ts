// Carbs, Fat and Protein on screen (FOOD-MACROS, docs/specs/archive/food.md): the three colours (Okabe-Ito amber, yellow and
// reddish purple, apart for the common kinds of colour blindness, and always with the name beside them), a strip that
// shows a food's share of each in its energy (item tooltip), and a colour chip for the town panel's food rows. The
// engine owns the numbers (`food_shares`, `food_macro_names`, `town_panel`); this only draws them. The icon's own small
// strip is painted by `icon-marks.ts` from these colours.

import './food-strip.css';
import { h } from './dom';

/** The three macros' colours, in the engine's order (Carbs, Fat, Protein). */
export const MACRO_COLOURS = ['#e69f00', '#f0e442', '#cc79a7'];

/** A strip of three segments sized by `shares` (per mille), with each named share under it. Empty for no food. */
export function foodStrip(shares: ArrayLike<number>, names: string[]): HTMLElement | null {
  const total = Array.from(shares).reduce((a, b) => a + b, 0);
  if (total === 0) return null;
  const bar = h('div', 'food-strip');
  const legend = h('div', 'food-legend');
  for (let m = 0; m < 3; m++) {
    const pct = Math.round((shares[m] * 100) / total);
    if (pct === 0) continue;
    const seg = h('span', 'food-seg');
    seg.style.flexGrow = String(shares[m]);
    seg.style.background = MACRO_COLOURS[m];
    bar.append(seg);
    const key = h('span', 'food-key');
    key.append(macroChip(m), `${names[m]} ${pct}%`);
    legend.append(key);
  }
  const wrap = h('div', 'food-wrap');
  wrap.append(bar, legend);
  return wrap;
}

/** A small square in macro `m`'s colour, standing in for an item icon. */
export function macroChip(m: number): HTMLElement {
  const chip = h('span', 'food-chip');
  chip.style.background = MACRO_COLOURS[m];
  return chip;
}
