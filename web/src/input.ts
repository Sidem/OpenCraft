// Keyboard and mouse input. Held state (movement, mining, using) is read every frame; one-shot
// keys become `Action`s that main.ts drains with `takeActions()`. Gameplay input is captured only
// while playing in first person with pointer lock active. To add a key: a variant, a line in the
// keydown handler, and its handling in main.ts's action loop.

import { WheelSteps } from './wheel-steps.ts';

export type Action =
  | { kind: 'slot'; slot: number }
  | { kind: 'unselect' }
  | { kind: 'scroll'; delta: number }
  | { kind: 'fly' }
  | { kind: 'drop' }
  | { kind: 'swap-hands' }
  | { kind: 'pipette' }
  | { kind: 'mute' }
  | { kind: 'sound-lab' }
  | { kind: 'inventory' }
  | { kind: 'research' }
  | { kind: 'codex' }
  | { kind: 'analytics' }
  | { kind: 'rotate' }
  | { kind: 'bend' }
  | { kind: 'ghost' }
  | { kind: 'fetch' }
  | { kind: 'drone' }
  | { kind: 'take-item' }
  | { kind: 'scan-target' }
  | { kind: 'blueprint-mark'; exact: boolean }
  | { kind: 'blueprint-undo' }
  | { kind: 'blueprints' }
  | { kind: 'hint' }
  | { kind: 'quests' }
  | { kind: 'flare' }
  | { kind: 'map' }
  | { kind: 'calendar' }
  | { kind: 'world-map' }
  | { kind: 'build-ghost' }
  | { kind: 'toggle-xray' }
  | { kind: 'console'; typed: string }
  | { kind: 'debug' };

export interface Movement {
  forward: number;
  strafe: number;
  jump: boolean;
  sprint: boolean;
  crouch: boolean;
}

/** Keyboard/mouse state. Gameplay input is only captured while the pointer is locked to the canvas. */
export class Input {
  locked = false;
  mining = false;
  using = false;
  onLockChange: (locked: boolean) => void = () => {};
  /** Called synchronously inside the F9 keydown gesture so browser capture/save pickers stay allowed. */
  onRecord: () => void = () => {};

  private readonly keys = new Set<string>();
  private lookX = 0;
  private lookY = 0;
  private actions: Action[] = [];
  private wheel = new WheelSteps();

  private readonly canvas: HTMLCanvasElement;

  constructor(canvas: HTMLCanvasElement) {
    this.canvas = canvas;
    document.addEventListener('pointerlockchange', () => {
      this.locked = document.pointerLockElement === canvas;
      if (!this.locked) this.reset();
      this.onLockChange(this.locked);
    });
    window.addEventListener('keydown', (e) => this.onKey(e, true));
    window.addEventListener('keyup', (e) => this.onKey(e, false));
    window.addEventListener('blur', () => this.reset());
    document.addEventListener('mousemove', (e) => {
      if (!this.locked) return;
      this.lookX += e.movementX;
      this.lookY += e.movementY;
    });
    canvas.addEventListener('mousedown', (e) => {
      if (!this.locked) return;
      if (this.held('F2')) return;
      if (e.button === 0) this.mining = true;
      else if (e.button === 1) this.actions.push({ kind: 'pipette' });
      else if (e.button === 2) this.using = true;
      e.preventDefault();
    });
    window.addEventListener('mouseup', (e) => {
      if (e.button === 0) this.mining = false;
      else if (e.button === 2) this.using = false;
    });
    canvas.addEventListener('contextmenu', (e) => e.preventDefault());
    window.addEventListener(
      'wheel',
      (e) => {
        if (!this.locked) return;
        e.preventDefault();
        const delta = this.wheel.step(e.deltaY, e.deltaMode, e.timeStamp);
        if (delta !== 0) this.actions.push({ kind: 'scroll', delta });
      },
      { passive: false },
    );
  }

  /** Requests raw (unaccelerated) mouse input where supported, falling back to plain pointer lock. */
  async lock(): Promise<void> {
    const request = this.canvas.requestPointerLock as (opts?: { unadjustedMovement?: boolean }) => Promise<void> | void;
    try {
      await request.call(this.canvas, { unadjustedMovement: true });
    } catch {
      try {
        await request.call(this.canvas);
      } catch {
        // Browsers refuse re-locking for ~1s after Escape; the user can simply click again.
      }
    }
  }

  unlock(): void {
    this.locked = false;
    this.reset();
    document.exitPointerLock();
    this.onLockChange(false);
  }

  movement(): Movement {
    const k = (code: string) => (this.keys.has(code) ? 1 : 0);
    return {
      forward: Math.max(k('KeyW'), k('ArrowUp')) - Math.max(k('KeyS'), k('ArrowDown')),
      strafe: Math.max(k('KeyD'), k('ArrowRight')) - Math.max(k('KeyA'), k('ArrowLeft')),
      jump: this.keys.has('Space'),
      sprint: this.keys.has('ShiftLeft') || this.keys.has('ShiftRight'),
      crouch: this.keys.has('KeyC') || this.keys.has('ControlLeft') || this.keys.has('ControlRight'),
    };
  }

  /** Whether G, the left hand's use key, is held (engine `left_hand.rs`). */
  get leftUsing(): boolean {
    return this.keys.has('KeyG');
  }

  /** Whether key `code` is held (only while playing), e.g. Tab for the player list. */
  held(code: string): boolean {
    return this.keys.has(code);
  }

  takeLook(): [number, number] {
    const d: [number, number] = [this.lookX, this.lookY];
    this.lookX = this.lookY = 0;
    return d;
  }

  takeActions(): Action[] {
    const a = this.actions;
    this.actions = [];
    return a;
  }

  private onKey(e: KeyboardEvent, down: boolean): void {
    if (e.code === 'F3') {
      e.preventDefault();
      if (down && !e.repeat) this.actions.push({ kind: 'debug' });
      return;
    }
    if (e.code === 'F9') {
      if ((e.target as HTMLElement | null)?.closest?.('input, textarea, select')) return;
      e.preventDefault();
      if (down && !e.repeat) this.onRecord();
      return;
    }
    if (!this.locked) return;
    if (e.code === 'F2') {
      e.preventDefault();
      if (e.repeat || down === this.held('F2')) return;
      // A frame can contain both the last orbit gesture and keyup. Keep it out of normal play.
      this.lookX = this.lookY = 0;
      this.wheel = new WheelSteps();
      if (down) {
        this.keys.add('F2');
        this.mining = this.using = false;
      } else {
        this.keys.delete('F2');
        this.actions = this.actions.filter(a => a.kind === 'debug' || a.kind === 'mute');
      }
      return;
    }
    if (e.code === 'Escape') {
      if (down) this.unlock();
      return;
    }
    // Ctrl is crouch, so browser shortcuts stay off while playing (Ctrl+W can't be blocked: main.ts asks). Copy and
    // paste stay on: they carry blueprints as text (plan-keys.ts).
    const clipboard = e.code === 'KeyC' || e.code === 'KeyV';
    if ((e.ctrlKey || e.metaKey) && !clipboard) e.preventDefault();
    if (down) this.keys.add(e.code);
    else this.keys.delete(e.code);
    if (down && !e.repeat) {
      const digit = /^Digit([1-9])$/.exec(e.code);
      if (digit) this.actions.push({ kind: 'slot', slot: Number(digit[1]) - 1 });
      else if (e.code === 'Digit0') this.actions.push({ kind: 'unselect' });
      else if (e.code === 'KeyF') this.actions.push({ kind: e.shiftKey ? 'flare' : 'fly' });
      else if (e.code === 'KeyQ') this.actions.push({ kind: 'drop' });
      else if (e.code === 'KeyJ') this.actions.push({ kind: 'swap-hands' });
      else if (e.code === 'KeyV' && !e.ctrlKey && !e.metaKey) this.actions.push({ kind: 'pipette' });
      else if (e.code === 'KeyK') this.actions.push({ kind: 'mute' });
      else if (e.code === 'KeyM') this.actions.push({ kind: 'world-map' });
      else if (e.code === 'KeyO') this.actions.push({ kind: 'sound-lab' });
      else if (e.code === 'KeyE') this.actions.push({ kind: 'inventory' });
      else if (e.code === 'KeyR') this.actions.push({ kind: e.shiftKey ? 'bend' : 'rotate' });
      else if (e.code === 'KeyB') this.actions.push({ kind: 'ghost' });
      else if (e.code === 'KeyY') this.actions.push({ kind: e.shiftKey ? 'fetch' : 'drone' });
      else if (e.code === 'KeyI') this.actions.push({ kind: 'take-item' });
      else if (e.code === 'KeyU') this.actions.push({ kind: 'scan-target' });
      else if (e.code === 'KeyZ') this.actions.push(e.ctrlKey ? { kind: 'blueprint-undo' } : { kind: 'blueprint-mark', exact: e.shiftKey });
      else if (e.code === 'KeyL') this.actions.push({ kind: 'blueprints' });
      else if (e.code === 'KeyT') this.actions.push({ kind: e.shiftKey ? 'codex' : 'research' });
      else if (e.code === 'KeyP') this.actions.push({ kind: 'analytics' });
      else if (e.code === 'KeyH') this.actions.push({ kind: e.shiftKey ? 'quests' : 'hint' });
      else if (e.code === 'Enter' || e.code === 'NumpadEnter') this.actions.push({ kind: 'console', typed: '' });
      else if (e.code === 'Slash' || e.code === 'Backquote') this.actions.push({ kind: 'console', typed: '/' });
      else if (e.code === 'KeyN') this.actions.push({ kind: e.shiftKey ? 'calendar' : 'map' });
      else if (e.code === 'KeyX') this.actions.push({ kind: e.shiftKey ? 'toggle-xray' : 'build-ghost' });
    }
    if (e.code === 'Space' || e.code === 'Tab' || e.code.startsWith('Arrow')) e.preventDefault();
  }

  private reset(): void {
    if (this.held('F2')) {
      this.actions = [];
      this.wheel = new WheelSteps();
    }
    this.keys.clear();
    this.mining = false;
    this.using = false;
    this.lookX = this.lookY = 0;
  }
}
