// The keys of ghost mode and blueprints, handed on to the engine: `main.ts` offers every action here first. What each
// key does next is the controls card's to say (ui/ghost-panel.ts); what happened comes back as a notice. Ctrl+C and
// Ctrl+V while playing carry the blueprint in hand out as text and a copied one back in (the browser's own copy and paste
// events, so no permission is asked; the library has its own while open: ui/blueprints.ts).
// To add a key: an `Action` in input.ts, a case here, a row in ui/control-bindings.ts and in ui/ghost-panel.ts.

import type { Action } from './input';
import { blueprintRows } from './save/blueprint-store';
import { shareText } from './ui/blueprint-filter';
import type { PlanCard } from './ui/plan-card';
import type { Game } from './wasm/engine.js';

export class PlanKeys {
  private readonly game: Game;
  private readonly card: PlanCard;
  private readonly notice: (text: string) => void;
  /** X has been held since it was pressed without Shift. */
  private building = false;

  constructor(game: Game, card: PlanCard, notice: (text: string) => void) {
    this.game = game;
    this.card = card;
    this.notice = notice;
    document.addEventListener('copy', (e) => this.copy(e));
    document.addEventListener('paste', (e) => this.paste(e));
  }

  /** Call every frame, after the actions: whether X and Z are down. */
  advance(x: boolean, z: boolean): void {
    this.building &&= x;
    this.game.set_building(this.building);
    this.game.set_marking(z);
  }

  /** Whether `a` was one of these keys (a notice of "" says nothing). */
  action(a: Action): boolean {
    const g = this.game;
    switch (a.kind) {
      case 'ghost':
        this.notice(g.toggle_ghost_mode()); // "" unless research locks it
        return true;
      case 'build-ghost':
        this.building = true;
        this.notice(g.build_ghost()); // "" when the build was queued
        return true;
      case 'blueprint-mark':
        g.blueprint_mark(a.exact);
        return true;
      case 'blueprint-undo':
        if (g.ghost_mode()) this.notice(g.blueprint_undo());
        return true;
      case 'drone':
        if (g.ghost_mode()) g.plan_gather();
        return g.ghost_mode();
      case 'fetch':
        if (g.ghost_mode()) this.card.toggleRaw();
        return g.ghost_mode();
      case 'console':
        // Enter copies a box the game offers to copy; otherwise it opens the chat line.
        if (a.typed || g.ghost_stage() !== 2) return false;
        g.blueprint_copy_selection();
        return true;
      default:
        return false;
    }
  }

  /** Ctrl+C while playing in ghost mode: the blueprint in hand as text. */
  private copy(e: ClipboardEvent): void {
    const g = this.game;
    if (!document.pointerLockElement || !g.ghost_mode()) return;
    e.preventDefault();
    const row = blueprintRows(g).find((r) => r.at === g.blueprint_held());
    if (!row) {
      this.notice('Take a blueprint in hand to copy it as text');
      return;
    }
    e.clipboardData?.setData('text/plain', shareText([{ ...row, code: g.blueprint_code(row.at) }]));
    this.notice(`${row.title}: copied as text`);
  }

  /** Ctrl+V while playing: a blueprint copied as text into the library and the hand. */
  private paste(e: ClipboardEvent): void {
    const g = this.game;
    if (!document.pointerLockElement) return;
    const at = g.blueprint_paste(e.clipboardData?.getData('text') ?? '', true);
    if (!/^\d+$/.test(at)) {
      if (g.ghost_mode()) this.notice(at);
      return;
    }
    e.preventDefault();
    g.blueprint_hold(Number(at));
    if (g.blueprint_held() !== Number(at)) this.notice(g.ghost_mode_lock());
  }
}
