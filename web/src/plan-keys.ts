// The keys of ghost mode and blueprints, handed on to the engine: `main.ts` offers every action here first. What each
// key does next is the controls card's to say (ui/ghost-panel.ts); what happened comes back as a notice.
// To add a key: an `Action` in input.ts, a case here, a row in ui/control-bindings.ts and in ui/ghost-panel.ts.

import type { Action } from './input';
import type { Game } from './wasm/engine.js';

export class PlanKeys {
  private readonly game: Game;
  private readonly notice: (text: string) => void;

  constructor(game: Game, notice: (text: string) => void) {
    this.game = game;
    this.notice = notice;
  }

  /** Whether `a` was one of these keys (a notice of "" says nothing). */
  action(a: Action): boolean {
    const g = this.game;
    switch (a.kind) {
      case 'ghost':
        this.notice(g.toggle_ghost_mode()); // "" unless research locks it
        return true;
      case 'build-ghost':
        this.notice(g.build_ghost()); // "" when the build was queued
        return true;
      case 'blueprint-mark':
        g.blueprint_mark(a.exact);
        return true;
      case 'blueprint-undo':
        if (g.ghost_mode()) this.notice(g.blueprint_undo());
        return true;
      case 'console':
        // Enter copies a box the game offers to copy; otherwise it opens the chat line.
        if (a.typed || g.ghost_stage() !== 2) return false;
        g.blueprint_copy_selection();
        return true;
      default:
        return false;
    }
  }
}