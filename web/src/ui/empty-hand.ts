// The empty-hands indicator beside slot 9 on the HUD hotbar (`0` or pressing the active slot number again unselects
// into `Inventory::NO_SLOT`). Lights up while no hotbar slot is selected so holding nothing is obvious at a glance.

import './empty-hand.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';

const NS = 'http://www.w3.org/2000/svg';

/** Minimal open-hand glyph for the empty-hands hotbar slot. */
function handSvg(): SVGSVGElement {
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  svg.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(NS, 'path');
  path.setAttribute(
    'd',
    'M8.5 11.5V6.5a1 1 0 1 1 2 0v4m0-5a1 1 0 1 1 2 0v5m0-4.5a1 1 0 1 1 2 0V11m0-3a1 1 0 1 1 2 0v6.2a5.3 5.3 0 0 1-5.3 5.3h-.9a4.8 4.8 0 0 1-4.1-2.3l-2-3.4a1.1 1.1 0 0 1 1.7-1.4L7.5 14v-2.5z',
  );
  svg.append(path);
  return svg;
}

export class EmptyHandSlot {
  readonly root = h('div', 'slot empty-hand');
  private active: boolean | null = null;

  constructor(private readonly game: Game) {
    this.root.append(h('span', 'key', '0'), handSvg());
    this.root.title = 'Empty hands (0, scroll past 9, or press active slot number again)';
  }

  /** Updates the selected highlight when selection enters or leaves empty hands. */
  update(): void {
    const empty = this.game.selected_slot() >= this.game.hotbar_size();
    if (empty === this.active) return;
    this.active = empty;
    this.root.classList.toggle('selected', empty);
  }
}
