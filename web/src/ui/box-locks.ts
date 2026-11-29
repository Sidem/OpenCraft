// The storage box screen's slot locks (Mk2 boxes and up; engine `factory/box_locks.rs`): a padlock in each slot's
// corner, faint until hovered, solid gold on a locked slot. A locked slot keeps what it held when locked: its stack
// never leaves by belt and belts refill it to that count. An emptied locked slot shows a faint picture of what it
// keeps; a padlock with a number shows the count it refills to while the slot holds less. Clicking the padlock sends
// `lock_box_slot` (an action, so co-op players see the same locks); the locks are read back every frame
// (`box_locks`). On a Mk1 box a grey padlock chip in the header says, in its tooltip, which Mk can lock.

import './box-locks.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';

const GHOST_PX = 64;
const PADLOCK =
  '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M4.5 7V5a3.5 3.5 0 0 1 7 0v2" fill="none" stroke="currentColor"' +
  ' stroke-width="1.8"/><rect x="2.5" y="7" width="11" height="8" rx="1.5" fill="currentColor"/></svg>';

interface Lock {
  button: HTMLButtonElement;
  ghost: HTMLCanvasElement;
  keep: HTMLSpanElement;
  /** The item its ghost shows. */
  item: number;
}

export class BoxLocks {
  /** The header chip shown on a box whose slots cannot lock yet. */
  readonly chip = h('span', 'bl-chip hidden');
  private readonly locks: Lock[] = [];
  private box: [number, number, number] | null = null;
  private drawn = '';

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
    /** The box screen's slot elements, slot `i` at `i` (the list grows with upgraded boxes). */
    private readonly roots: () => HTMLElement[],
  ) {
    this.chip.innerHTML = PADLOCK;
    this.chip.title = `Mk${game.box_lock_tier() + 1} boxes and up can lock slots: a locked stack stays in the box`;
  }

  /** Shows the locks of the box at `box` (null: none open). */
  open(box: [number, number, number] | null): void {
    this.box = box;
    this.drawn = '';
    this.update();
  }

  /** Redraws the padlocks when the box's slots or locks changed; call every frame. */
  update(): void {
    const g = this.game;
    const box = this.box;
    const locks = box ? g.box_locks(...box) : new Uint32Array();
    const slots = box ? g.box_slots(...box) : new Uint32Array();
    const key = `${locks.join()}|${slots.join()}`;
    if (key === this.drawn) return;
    this.drawn = key;
    this.chip.classList.toggle('hidden', !box || locks.length > 0 || g.box_label(...box) < 0);
    const roots = this.roots();
    while (this.locks.length < roots.length) this.locks.push(this.make(this.locks.length, roots[this.locks.length]));
    // Only the slots showing: a smaller box after a bigger one hides the rest (their padlocks go with them).
    roots.forEach((root, i) => {
      const l = this.locks[i];
      const kept = locks[i * 2] ?? 0, keep = locks[i * 2 + 1] ?? 0, n = slots[i * 2 + 1] ?? 0;
      const locked = keep > 0;
      root.classList.toggle('bl-locked', locked);
      l.button.classList.toggle('hidden', locks.length === 0 || (!locked && n === 0));
      l.button.classList.toggle('bl-on', locked);
      l.keep.textContent = locked && n < keep ? String(keep) : '';
      const name = locked ? g.item_name(kept) : '';
      l.button.title = locked
        ? `Locked: keeps ${keep} ${name} here, refilled by belts, never sent out · click to unlock`
        : 'Lock: keep this stack in the box (belts refill it to this many and never take it)';
      l.ghost.classList.toggle('hidden', !locked || n > 0);
      if (locked && kept !== l.item) {
        const ctx = l.ghost.getContext('2d')!;
        ctx.clearRect(0, 0, GHOST_PX, GHOST_PX);
        ctx.drawImage(this.icon(kept), 0, 0, GHOST_PX, GHOST_PX);
        l.item = kept;
      }
    });
  }

  /** The padlock and ghost of slot `i`, put into its element `root`. */
  private make(i: number, root: HTMLElement): Lock {
    const button = h('button', 'bl-lock hidden') as HTMLButtonElement;
    button.type = 'button';
    button.innerHTML = PADLOCK;
    const keep = h('span', 'bl-keep');
    button.append(keep);
    // Its own press: the slot under it must not take the click as a stack move.
    button.addEventListener('pointerdown', (e) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.button === 0 && this.box) this.game.lock_box_slot(...this.box, i, !button.classList.contains('bl-on'));
    });
    const ghost = h('canvas', 'bl-ghost hidden');
    ghost.width = ghost.height = GHOST_PX;
    root.append(ghost, button);
    return { button, ghost, keep, item: -1 };
  }
}
