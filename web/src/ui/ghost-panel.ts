// The ghost-mode controls panel: a small card on the right edge that says "you are in ghost mode" and shows the
// keys that work right now, as key caps and one or two words each (with the player's own keyboard layout:
// keyboard-layout.ts). B, the way out, is always the first row. The rows follow the blueprint keys' state
// (`ghost_stage`: 0 nothing marked, 1 one corner marked, 2 a box selected, 3 a blueprint in hand, 4 a line being
// taken, 5 a box held to resize), so the panel always says what the next Z does. To add a control: a row in `ROWS` (and the key in `input.ts`).

import './ghost-panel.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';
import { keyLabels } from './keyboard-layout';

/** A mouse button, or a key place (`KeyboardEvent.code`), printed with the player's layout. */
type Icon = { mouse: 'left' | 'right' | 'wheel' } | { key: string };

interface Row {
  icons: Icon[];
  word: string;
  /** The longer answer, as a tooltip. */
  tip: string;
}

const RIGHT: Icon = { mouse: 'right' };
const LEFT: Icon = { mouse: 'left' };
const WHEEL: Icon = { mouse: 'wheel' };
const Z: Icon = { key: 'KeyZ' };
const R: Icon = { key: 'KeyR' };
const ENTER: Icon = { key: 'Enter' };
const SHIFT: Icon = { key: 'ShiftLeft' };
const CTRL: Icon = { key: 'ControlLeft' };

/** Clears the corner or box marked, so a wrong corner is one key away from gone. */
const CANCEL: Row = { icons: [CTRL, Z], word: 'Cancel', tip: 'Clear the gold box (Z at the sky does too)' };

/** The way out, first in every stage. */
const EXIT: Row = { icons: [{ key: 'KeyB' }], word: 'Exit', tip: 'Leave ghost mode (your ghosts stay)' };

const PLAN: Row[] = [
  { icons: [RIGHT], word: 'Plant / remove', tip: 'Plant a ghost of the block or machine in hand, or remove the ghost you aim at' },
  { icons: [LEFT], word: 'Tear down', tip: 'Mark the aimed block for tear-down (drones break marked blocks); click again to unmark' },
  { icons: [R], word: 'Turn', tip: 'Turn what you will plant a quarter turn' },
];

/** Works whatever is in hand, so it is shown in the stages where you are not busy marking a box. */
const BUILD: Row = {
  icons: [{ key: 'KeyX' }],
  word: 'Build, hold: all',
  tip: 'Build the ghost you aim at. Hold to build everything within 16 blocks, as far as your pack goes',
};

const LIBRARY: Row = { icons: [{ key: 'KeyL' }], word: 'Library', tip: 'Every blueprint you have copied or been sent' };

/** By `ghost_stage`. */
const ROWS: Row[][] = [
  [
    ...PLAN,
    BUILD,
    { icons: [Z], word: 'Hold: copy a line', tip: 'Hold on a machine: it and everything its belts and pipes lead to, further the longer you hold' },
    { icons: [Z], word: 'Copy a box', tip: 'Press at one corner of what you want to copy, then at the opposite one (twice on one machine copies just that)' },
    LIBRARY,
  ],
  [
    { icons: [Z], word: 'Copy to here', tip: 'Copy everything in the gold box: recipes, filters and wires included. Aim at the sky to cancel' },
    { icons: [Z, WHEEL], word: 'Hold: resize', tip: 'Hold Z here instead: the box stays, and the wheel grows or shrinks the side you look toward (also up into the air and down into the ground). Let go to copy' },
    { icons: [SHIFT, Z], word: 'Only these blocks', tip: 'Copy just the blocks between the two you aimed at, also a floor, and nothing above' },
    CANCEL,
  ],
  [
    { icons: [ENTER], word: 'Copy', tip: 'Copy what stands in the gold box' },
    { icons: [Z], word: 'Other corner', tip: 'Aim at a block and press Z to mark a different box' },
    CANCEL,
  ],
  [
    { icons: [RIGHT], word: 'Plan it here', tip: 'Plant the blueprint as ghosts where the green box stands; red parts are in the way of something and are left out' },
    { icons: [R], word: 'Turn', tip: 'Turn the blueprint a quarter turn' },
    { icons: [CTRL, Z], word: 'Undo', tip: 'Take back the last blueprint you planned (what is built stays)' },
    { icons: [CTRL, { key: 'KeyC' }], word: 'Copy as text', tip: 'Put the blueprint on the clipboard as text, to send or keep in a file (Ctrl+V takes it back)' },
    BUILD,
    { icons: [Z], word: 'Put away', tip: 'Put the blueprint away' },
  ],
  [{ icons: [Z], word: 'Let go: copy', tip: 'Copies everything in gold, wires and recipes included' }],
  [
    { icons: [WHEEL], word: 'Grow / shrink', tip: 'Forward pushes the white side out, back pulls it in. Look up, down or to a side to pick the side' },
    { icons: [Z], word: 'Let go: copy', tip: 'Copies everything in the gold box, wires and recipes included' },
  ],
];

export class GhostPanel {
  private readonly el = h('div', 'ghost-panel hidden');
  private drawn = -1;

  constructor(private readonly game: Game) {
    document.getElementById('hud')!.append(this.el);
    keyLabels.subscribe(() => (this.drawn = -1)); // redrawn with the new caps
  }

  /** Call every frame: shown in ghost mode, redrawn only when the stage changes. */
  update(): void {
    const on = this.game.ghost_mode();
    this.el.classList.toggle('hidden', !on);
    if (!on) {
      this.drawn = -1;
      return;
    }
    const stage = this.game.ghost_stage();
    if (stage !== this.drawn) this.draw(stage);
  }

  private draw(stage: number): void {
    this.drawn = stage;
    const head = h('div', 'ghost-head');
    head.append(h('span', 'ghost-title', 'Ghost mode'));
    this.el.replaceChildren(head, this.row(EXIT, 'ghost-exit'));
    for (const row of ROWS[stage] ?? []) this.el.append(this.row(row));
  }

  private row(row: Row, extra = ''): HTMLElement {
    const el = h('div', `ghost-row ${extra}`.trim());
    el.title = row.tip;
    const icons = h('span', 'ghost-icons');
    for (const icon of row.icons) icons.append(this.icon(icon));
    el.append(icons, h('span', 'ghost-word', row.word));
    return el;
  }

  private icon(icon: Icon): HTMLElement {
    if ('key' in icon) return h('span', 'ghost-cap', keyLabels.label(icon.key));
    const mouse = h('span', `ghost-mouse lit-${icon.mouse}`);
    mouse.append(h('i', 'left'), h('i', 'right'));
    return mouse;
  }
}
