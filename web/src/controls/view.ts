// First-person camera and hand adapter: routes movement, mouse look, both hands (G works the left: engine
// left_hand.rs) and scroll-wheel hotbar/telescope input to the engine, and syncs field-of-view and first-person hand visibility from ComfortStore.

import type { ComfortStore } from '../comfort/settings';
import type { Action, Input } from '../input';
import type { Renderer } from '../render/renderer';
import type { Game } from '../wasm/engine';

export class ViewControls {
  private inspecting = false;
  private readonly hud = document.getElementById('hud')!;

  private readonly game: Game;
  private readonly input: Input;

  constructor(game: Game, input: Input, renderer: Renderer, comfort: ComfortStore) {
    this.game = game;
    this.input = input;
    game.set_view_mode(0);
    comfort.subscribe(() => {
      const s = comfort.settings;
      renderer.fovY = (s.fov * Math.PI) / 180;
      this.game.set_view_mode(0);
      this.game.set_show_hand(s.showHand);
      this.game.set_ride_belts(s.rideBelts);
    });
  }

  advance(turn: number): void {
    const inspect = this.input.held('F2');
    if (inspect && !this.inspecting) {
      this.game.cancel_line();
      this.game.close_scope();
    }
    if (this.inspecting && !inspect) this.game.inspect_player(false, 0, 0, 0);
    this.inspecting = inspect;
    if (!this.input.locked) return;
    const m = this.input.movement();
    this.game.set_move(m.forward, m.strafe, m.jump, m.sprint, m.crouch);
    const [dx, dy] = this.input.takeLook();
    if (inspect) this.game.inspect_player(true, dx * turn, dy * turn, 0);
    else if (dx !== 0 || dy !== 0) this.game.look(dx * turn, dy * turn);
    this.game.set_mining(!inspect && this.input.mining);
    this.game.set_using(!inspect && this.input.using);
    this.game.set_left_using(!inspect && this.input.leftUsing);
  }

  /** Hide the HUD only when there is room to show the player. */
  frame(): void {
    this.hud.classList.toggle('inspect-player', this.game.showing_player());
  }

  action(a: Action): boolean {
    if (this.inspecting) {
      if (a.kind === 'scroll') this.game.inspect_player(true, 0, 0, a.delta);
      return a.kind !== 'debug' && a.kind !== 'mute';
    }
    if (a.kind !== 'scroll') return false;
    this.game.scroll_slot(a.delta);
    return true;
  }
}
