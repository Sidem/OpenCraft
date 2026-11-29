// Quarry console: a two-column dark-glass modal (shared `.gr-` styles in grader-panel.css, its own in quarry.css) that
// opens when the player right-clicks a quarry (`main.ts`, from `take_panel_request`). Left: the ground from above with
// the square it digs (quarry-view.ts), following the width as it is chosen. Right: the pit's width (always square) and
// depth, each a slider, −/+ steppers and a number to type; progress (layer bar, dug, left, rate, time left), the ore it
// uncovered, and its output. Figures come from `quarry_panel` / `quarry_found` (layouts on those getters) at most
// every `REFRESH_MS`, since counting what is left walks the box; every choice queues `set_quarry`, which starts the new
// box over from its top. A new figure: append it to `quarry_panel` and read it in `draw`.

import './machine.css';
import './grader-panel.css';
import './quarry.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import { QuarryView } from './quarry-view';

const REFRESH_MS = 250;
const ICON_PX = 40;

type Pos = [number, number, number];

/** `quarry_panel`, by name. */
interface Figures {
  width: number;
  depth: number;
  paused: boolean;
  layer: number;
  layers: number;
  dug: number;
  left: number;
  maxDepth: number;
  top: number;
  bottom: number;
  speed: number;
  perMinute: number;
  kw: number;
  tier: number;
  held: number;
  used: number;
  slots: number;
}

function figures(d: Uint32Array): Figures {
  return {
    width: d[0], depth: d[1], paused: d[2] === 1, layer: d[3], layers: d[4], dug: d[5], left: d[6],
    maxDepth: d[7], top: d[8], bottom: d[9],
    speed: d[10], perMinute: d[11], kw: d[12], tier: d[13], held: d[14], used: d[15], slots: d[16],
  };
}

interface DimInputs {
  row: HTMLElement;
  input: HTMLInputElement;
  num: HTMLInputElement;
}

/** Minutes as "12 min", "3 h 20 min". */
function duration(min: number): string {
  if (!Number.isFinite(min)) return '—';
  if (min < 60) return `${Math.max(1, Math.round(min))} min`;
  return `${Math.floor(min / 60)} h ${Math.round(min % 60)} min`;
}

export class QuarryPanel {
  onClose: (resume: boolean) => void = () => {};
  private readonly backdrop = h('div', 'mp-backdrop hidden');
  private readonly dialog = h('div', 'mp gr-dialog qy-dialog');
  private readonly title = h('h2', 'gr-title', 'Quarry');
  private readonly pill = h('span', 'gr-pill');
  private readonly pillText = h('span');
  private readonly area = h('span', 'gr-pill');
  private readonly power: HTMLButtonElement;
  private readonly powerText = h('span', 'mp-switch-label', 'On');
  private readonly view: QuarryView;
  private readonly widthIn: DimInputs;
  private readonly depthIn: DimInputs;
  private readonly pitMeta = h('span', 'gr-card-meta');
  /** A width or depth being dragged to on a slider, shown on the view before it is chosen. */
  private pending: { width?: number; depth?: number } = {};
  private readonly layerMeta = h('span', 'gr-card-meta');
  private readonly layerFill = h('div', 'gr-hopper-fill qy-layer-fill');
  private readonly stats = { dug: h('span', 'gr-stat-v'), left: h('span', 'gr-stat-v'), rate: h('span', 'gr-stat-v'), eta: h('span', 'gr-stat-v') };
  private readonly ores = h('div', 'qy-ores');
  private readonly oreMeta = h('span', 'gr-card-meta');
  private readonly outMeta = h('span', 'gr-card-meta');
  private readonly outFill = h('div', 'gr-hopper-fill');
  private readonly takeBtn: HTMLButtonElement;
  private pos: Pos = [0, 0, 0];
  private f: Figures | null = null;
  private readAt = 0;
  private drawn = '';

  constructor(
    private readonly game: Game,
    private readonly icon: (item: number) => HTMLCanvasElement,
    openSlots: (x: number, y: number, z: number) => void,
  ) {
    const [minW, maxW] = game.quarry_widths();
    this.dialog.setAttribute('role', 'dialog');
    this.dialog.tabIndex = -1;
    const head = h('div', 'gr-head');
    const headLeft = h('div', 'gr-head-left');
    this.pill.append(h('span', 'gr-pill-dot'), this.pillText);
    headLeft.append(this.title, this.pill, this.area);
    const slots = button('secondary-btn gr-act-btn', 'Buffers', () => {
      this.close(false);
      openSlots(...this.pos);
    });
    slots.title = 'Its output slots beside your inventory';
    this.power = button('secondary-btn mp-switch', '', () => this.apply({ paused: !this.f?.paused }));
    this.power.append(h('span', 'mp-switch-dot'), this.powerText);
    const headRight = h('div', 'gr-head-right');
    headRight.append(slots, this.power);
    const closeBtn = button('close-btn', '×', () => this.close(true));
    closeBtn.setAttribute('aria-label', 'Close');
    head.append(headLeft, headRight, closeBtn);

    this.view = new QuarryView(game);
    const mapCol = h('div', 'gr-map-col');
    mapCol.append(this.view.el);

    // Pit: width (always square) and depth.
    const pit = this.card('Pit', this.pitMeta);
    this.widthIn = this.dimRow('Width', minW, maxW, 2, 'width');
    this.depthIn = this.dimRow('Depth', 0, 255, 1, 'depth');
    this.widthIn.num.title = 'Blocks across, and as many ahead: always square and odd, so it centres on the quarry';
    this.depthIn.num.title = 'Layers below the quarry\'s own level, down to bedrock';
    pit.append(this.widthIn.row, this.depthIn.row);

    // Progress.
    const prog = this.card('Progress', this.layerMeta);
    const bar = h('div', 'gr-hopper-bar');
    bar.append(this.layerFill);
    const grid = h('div', 'gr-stats');
    grid.append(this.stat('Dug', this.stats.dug), this.stat('Left', this.stats.left), this.stat('/min', this.stats.rate), this.stat('Time', this.stats.eta));
    prog.append(bar, grid);

    // Uncovered ore, and the output.
    const ore = this.card('Ore found', this.oreMeta);
    ore.append(this.ores);
    const out = this.card('Output', this.outMeta);
    const outBar = h('div', 'gr-hopper-bar');
    outBar.append(this.outFill);
    this.takeBtn = button('secondary-btn gr-act-btn', 'Take output', () => {
      this.game.take_machine_output(...this.pos);
      this.readAt = 0;
    });
    out.append(outBar, this.takeBtn);

    const side = h('div', 'gr-side');
    side.append(pit, prog, ore, out);
    const body = h('div', 'gr-body qy-body');
    body.append(mapCol, side);
    this.dialog.append(head, body);
    this.backdrop.append(this.dialog);
    document.body.append(this.backdrop);
    this.backdrop.addEventListener('pointerdown', (e) => e.target === this.backdrop && this.close(true));
    this.backdrop.addEventListener('contextmenu', (e) => e.preventDefault());
    window.addEventListener('keydown', (e) => {
      if (this.isOpen && e.key === 'Escape') {
        e.preventDefault();
        this.close(true);
      }
    });
  }

  get isOpen(): boolean {
    return !this.backdrop.classList.contains('hidden');
  }

  /** Opens the console if `(x, y, z)` is a quarry; returns false for any other machine. */
  open(x: number, y: number, z: number): boolean {
    if (this.game.quarry_panel(x, y, z).length === 0) return false;
    this.pos = [x, y, z];
    this.drawn = '';
    this.readAt = 0;
    this.backdrop.classList.remove('hidden');
    this.dialog.focus();
    this.refresh(true);
    return true;
  }

  close(resume: boolean): void {
    if (!this.isOpen) return;
    this.backdrop.classList.add('hidden');
    this.onClose(resume);
  }

  /** The open quarry's box to outline, as lowest and highest cells, or null while closed. */
  quarryBox(): Int32Array | null {
    return this.isOpen ? this.game.quarry_box(...this.pos) : null;
  }

  /** Call every frame; closes itself when the quarry is gone. */
  update(): void {
    if (this.isOpen) this.refresh(false);
  }

  private refresh(force: boolean): void {
    const now = performance.now();
    if (force || !this.f || now - this.readAt >= REFRESH_MS) {
      const data = this.game.quarry_panel(...this.pos);
      if (data.length === 0) return this.close(true);
      this.f = figures(data);
      this.readAt = now;
    }
    const f = this.f;
    this.view.update(this.pos, this.pending.width ?? f.width, this.pending.depth ?? f.depth, force);
    const status = this.game.machine_status(...this.pos);
    const tone = this.game.quarry_tone(...this.pos);
    const key = `${Object.values(f).join(',')}|${status}|${tone}`;
    if (key !== this.drawn) this.draw(f, status, tone, key);
  }

  private draw(f: Figures, status: string, tone: string, key: string): void {
    this.drawn = key;
    this.title.textContent = `Quarry Mk${f.tier + 1}`;
    this.pillText.textContent = status.split(' · ')[0] || status;
    this.pill.title = status;
    this.pill.dataset.tone = tone;
    this.area.textContent = `${f.width}×${f.width} · ${f.depth} deep`;
    this.power.dataset.on = String(!f.paused);
    this.powerText.textContent = f.paused ? 'Off' : 'On';
    this.depthIn.input.max = this.depthIn.num.max = String(f.maxDepth);
    this.show(this.widthIn, f.width);
    this.show(this.depthIn, f.depth);
    this.pitMeta.textContent = `y ${f.top} → ${f.bottom}`;
    this.layerMeta.textContent = f.layers === 0 ? '—' : `Layer ${Math.min(f.layer, f.layers)} / ${f.layers}`;
    this.layerFill.style.width = `${f.layers ? (100 * Math.min(f.layer - 1, f.layers)) / f.layers : 0}%`;
    const rate = (f.perMinute * f.speed) / 1000;
    this.stats.dug.textContent = f.dug.toLocaleString();
    this.stats.left.textContent = f.left.toLocaleString();
    this.stats.rate.textContent = `${Math.round(rate)}`;
    this.stats.rate.title = `${f.perMinute} a minute at full power · ${f.kw} kW`;
    this.stats.eta.textContent = f.left === 0 ? 'Done' : duration(f.left / rate);
    this.drawOres();
    this.outMeta.textContent = `${f.held} · ${f.used}/${f.slots} slots`;
    this.outFill.style.width = `${f.slots ? (100 * f.used) / f.slots : 0}%`;
    this.takeBtn.disabled = f.held === 0;
    this.takeBtn.textContent = f.held > 0 ? `Take output (${f.held})` : 'Output empty';
  }

  private drawOres(): void {
    const found = this.game.quarry_found(...this.pos);
    const rows: HTMLElement[] = [];
    for (let i = 0; i + 2 < found.length; i += 3) {
      const [ore, tier, y] = [found[i], found[i + 1], found[i + 2]];
      const row = h('div', 'qy-ore');
      const canvas = h('canvas', 'qy-ore-icon');
      canvas.width = canvas.height = ICON_PX;
      canvas.getContext('2d')!.drawImage(this.icon(this.game.block_item(ore)), 0, 0, ICON_PX, ICON_PX);
      row.append(canvas, h('span', 'qy-ore-name', this.game.deposit_label(ore, tier)), h('span', 'qy-ore-y', `y ${y}`));
      rows.push(row);
    }
    this.oreMeta.textContent = String(rows.length);
    this.ores.replaceChildren(...(rows.length ? rows : [h('span', 'qy-none', 'None uncovered yet')]));
  }

  private apply(patch: Partial<{ width: number; depth: number; paused: boolean }>): void {
    const f = this.f;
    if (!f) return;
    const [minW, maxW] = this.game.quarry_widths();
    let width = Math.round(patch.width ?? f.width);
    width = Math.max(minW, Math.min(maxW, width % 2 === 0 ? width + (width > f.width ? 1 : -1) : width));
    const depth = Math.max(0, Math.min(f.maxDepth, Math.round(patch.depth ?? f.depth)));
    const paused = patch.paused ?? f.paused;
    this.pending = {};
    this.game.set_quarry(...this.pos, width, depth, paused);
    // Show the choice at once; the next read confirms it.
    this.f = { ...f, width, depth, paused, bottom: f.top - depth };
    this.drawn = '';
    this.readAt = performance.now() - REFRESH_MS + 60;
    this.refresh(false);
  }

  private card(title: string, meta: HTMLElement): HTMLElement {
    const card = h('section', 'gr-card');
    const head = h('div', 'gr-card-head');
    head.append(h('h3', 'gr-card-title', title), meta);
    card.append(head);
    return card;
  }

  private stat(label: string, value: HTMLElement): HTMLElement {
    const cell = h('div', 'gr-stat');
    cell.append(h('span', 'gr-stat-k', label), value);
    return cell;
  }

  /** Shows `v` on a row, unless its number is being typed in. */
  private show(dim: DimInputs, v: number): void {
    dim.input.value = String(v);
    if (document.activeElement !== dim.num) dim.num.value = String(v);
  }

  /** A slider, −/+ steppers and a number box for `key`. The view follows a drag; the choice is made on release or
   * when a typed number is entered (each new box starts over from its top). */
  private dimRow(label: string, min: number, max: number, step: number, key: 'width' | 'depth'): DimInputs {
    const set = (v: number) => this.apply({ [key]: v });
    const row = h('div', 'gr-dim-row');
    const input = document.createElement('input');
    Object.assign(input, { type: 'range', className: 'gr-range', min: String(min), max: String(max), step: String(step) });
    const num = document.createElement('input');
    Object.assign(num, { type: 'number', className: 'gr-dim-val qy-num', min: String(min), max: String(max), step: String(step) });
    input.addEventListener('input', () => {
      num.value = input.value;
      this.pending[key] = Number(input.value);
      this.refresh(false);
    });
    input.addEventListener('change', () => set(Number(input.value)));
    num.addEventListener('change', () => num.value !== '' && set(Number(num.value)));
    num.addEventListener('keydown', (e) => {
      if (e.key === 'Escape') return;
      e.stopPropagation();
      if (e.key === 'Enter') num.blur();
    });
    const minus = button('gr-step', '−', () => set(Number(input.value) - step));
    const plus = button('gr-step', '+', () => set(Number(input.value) + step));
    row.append(h('span', 'gr-dim-label', label), minus, input, plus, num);
    return { row, input, num };
  }
}
