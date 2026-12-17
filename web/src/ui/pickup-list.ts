// Items the player leaves on the ground (the engine's `pickup.rs`): walking near one doesn't pull it in; aim at it and
// press I to take it. The button in the backpack header shows how many items are on the list: clicked with a stack held,
// it adds that item; clicked with an empty hand, it opens the list under the hotbar, where a click on an item takes it
// off. Reads `pickup_skips` each frame (cheap) and redraws only when the list changes; changes queue `set_pickup_skip`.

import './pickup-list.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';

const ICON_PX = 64;

export class PickupList {
  readonly button: HTMLButtonElement;
  readonly bar = h('div', 'pl-bar hidden');
  private readonly count = h('span', 'pl-count');
  private readonly items = h('div', 'pl-items');
  /** The list last drawn (`null` before the first draw, so an empty list draws too). */
  private drawn: string | null = null;

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
  ) {
    this.button = button('secondary-btn pl-button', '', () => this.click());
    this.button.title =
      'Leave on the ground: click while holding a stack to stop picking that item up by walking near it ' +
      '(aim at one and press I to take it). Click with an empty hand to see the list.';
    this.button.append(h('span', 'pl-glyph', '⊘'), this.count);
    this.bar.append(h('span', 'pl-head', 'Left on the ground (aim + I takes one)'), this.items);
  }

  private click(): void {
    const g = this.game;
    if (g.cursor_count() > 0) {
      g.set_pickup_skip(g.cursor_item(), true);
      this.bar.classList.remove('hidden');
    } else {
      this.bar.classList.toggle('hidden');
    }
  }

  /** Redraws the count and the list when they changed; call every frame while the screen is open. */
  update(): void {
    const g = this.game;
    const skips = Array.from(g.pickup_skips());
    const key = skips.join(',');
    if (key === this.drawn) return;
    this.drawn = key;
    this.count.textContent = String(skips.length);
    this.button.classList.toggle('pl-some', skips.length > 0);
    const chips: HTMLElement[] = skips.map((item) => {
      const chip = button('pl-item', '', () => g.set_pickup_skip(item, false));
      chip.title = `${g.item_name(item)}: click to pick it up by walking near it again`;
      const c = h('canvas');
      c.width = c.height = ICON_PX;
      c.getContext('2d')!.drawImage(this.icon(item), 0, 0);
      chip.append(c);
      return chip;
    });
    if (chips.length === 0) chips.push(h('span', 'pl-empty', 'Nothing yet: hold a stack and click ⊘'));
    this.items.replaceChildren(...chips);
  }
}
