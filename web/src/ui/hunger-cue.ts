// Hunger on the HUD (HUNGER, HOME-START, FOOD-RETUNE): the meal slot at the end of the hotbar (`meal-slot.ts`: the
// packed reserve, the stomach's fill and auto-eat), the nearest food source in its tooltip when low, and a
// "Claim meal" chip in the left column while first-entry supplies wait for room. Reads all numbers from the engine.

import './hunger-cue.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import { MealSlot } from './meal-slot';

export class HungerCue {
  private readonly el = h('div', 'hidden');
  private readonly slot: MealSlot;
  private lowHint = '';
  private wasLow = false;

  constructor(private readonly game: Game, icon: (item: number) => HTMLCanvasElement) {
    this.el.id = 'hunger-cue';
    this.el.append(button('claim-btn', 'Claim meal', () => this.game.claim_starter()));
    document.getElementById('hud-left')!.append(this.el);
    this.slot = new MealSlot(game, icon);
    const bar = document.getElementById('hotbar')!;
    const offhand = bar.querySelector('.slot.offhand');
    bar.insertBefore(this.slot.root, offhand ? offhand.nextSibling : null);
  }

  /** Once a frame: the meal slot, the low-food hint and the claim chip. */
  update(): void {
    this.slot.update(false);
    this.el.classList.toggle('hidden', this.game.pending_starter_count() === 0);
    const low = this.game.hunger_state()[6] === 1;
    if (low && !this.wasLow) this.lowHint = this.game.nearest_food_hint();
    this.wasLow = low;
    if (low && this.lowHint && !this.slot.root.title.includes(this.lowHint)) {
      this.slot.root.title += ` · low: ${this.lowHint}`;
    }
  }
}
