// The meal slot beside the hotbar in the inventory screen (HUNGER, FOOD-RETUNE): a click puts a ready-to-eat cursor
// stack in or picks the slot up, Shift-click moves it back to the backpack, right-click eats one (a second right-click
// confirms when part of it would be wasted), and the chip under it turns auto-eat on or off. Shift-click on a meal in
// the backpack packs it here (engine `action/clicks.rs`). Every rule is the engine's (`click_meal_slot`, `pack_meal`,
// `eat_meal`, `eat_waste_ticks`); the slot is drawn by `meal-slot.ts`.

import './meal-reserve.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import { MealSlot } from './meal-slot';

/** The engine's "the meal slot itself" slot index for `eat_meal` and `pack_meal`. */
const RESERVE = 0xffff;

export class MealReserveBar {
  readonly el = h('div', 'meal-reserve');
  private readonly slot: MealSlot;
  private readonly autoBtn: HTMLButtonElement;
  private confirming = false;

  constructor(private readonly game: Game, icon: (item: number) => HTMLCanvasElement) {
    this.slot = new MealSlot(game, icon);
    this.slot.root.dataset.slot = 'meal';
    this.slot.root.addEventListener('pointerdown', (e) => this.press(e));
    this.slot.root.addEventListener('contextmenu', (e) => e.preventDefault());
    this.autoBtn = button('meal-auto-btn', 'Auto', () => this.game.toggle_auto_eat(this.game.hunger_state()[4] !== 1));
    this.el.append(this.slot.root, this.autoBtn);
  }

  private press(e: PointerEvent): void {
    if (e.button !== 0 && e.button !== 2) return;
    e.preventDefault();
    e.stopPropagation();
    const g = this.game;
    const n = g.hunger_state()[3];
    if (e.button === 0) {
      this.confirming = false;
      if (e.shiftKey && n > 0 && g.cursor_count() === 0) g.pack_meal(RESERVE, n);
      else g.click_meal_slot();
      return;
    }
    if (n === 0) return;
    const waste = g.eat_waste_ticks(RESERVE);
    if (waste > 0 && !this.confirming) {
      this.confirming = true;
      return;
    }
    this.confirming = false;
    g.eat_meal(RESERVE, true);
  }

  update(): void {
    this.slot.update(true);
    const on = this.game.hunger_state()[4] === 1;
    this.el.classList.toggle('hidden', this.slot.root.classList.contains('hidden'));
    this.autoBtn.classList.toggle('on', on);
    this.autoBtn.title = on ? 'Auto-eat on: eats from the meal slot when a whole portion fits' : 'Auto-eat off';
    this.slot.root.classList.toggle('confirm', this.confirming);
    if (this.confirming) {
      const over = Math.ceil(this.game.eat_waste_ticks(RESERVE) / 3_600);
      this.slot.root.title = `Right-click again to eat now (${over} min over full)`;
    }
  }
}
