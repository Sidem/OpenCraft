// Sensor and Power Breaker panel (`LOGIC-CTRL`): opens on right-clicking a Sensor (Ctrl for one that is a switch) or a
// Power Breaker. A sensor is one of nine modes, shown three by three with the sign the block wears; below them only what
// that mode has to set: what it reads, its two dials, and the radio channels, which stay folded away until used.
// Signal wires are strung by hand in the world (engine `power_tools/signals.rs`), so here they are only counted.
// Modes, readings, dials and their limits are the engine's (`api/logic.rs`): a new one shows up by itself.

import './machine.css';
import './sensor-panel.css';
import type { Game } from '../wasm/engine.js';
import { hex } from './colour';
import { button, h } from './dom';
import { type Dial, makeDial, setDial } from './sensor-dial';

type Kind = 'none' | 'sensor' | 'breaker';

/** What a mode says about itself (`Game.logic_op_dials`). */
interface Mode {
  rule: string;
  hears: boolean;
  first: [number, number];
  names: string[];
  /** Lowest and highest seconds of each dial; none for a reading, whose dials go by what it reads. */
  seconds: [number, number][];
}

interface Chip {
  btn: HTMLButtonElement;
  pulse: HTMLElement;
}

export class LogicPanel {
  onClose: (resume: boolean) => void = () => {};

  private readonly backdrop = h('div', 'mp-backdrop hidden');
  private readonly dialog = h('div', 'mp lg-dialog');
  private readonly heading = h('h2');
  private readonly livePill = button('lg-live-pill on', '', () => this.game.flip_switch(...this.at));
  private readonly liveText = h('span');
  private readonly readingEl = h('span', 'lg-reading hidden');

  private readonly sensorBody = h('div', 'mp-body');
  private readonly advanced = h('details', 'lg-section');
  private readonly sources = h('details', 'lg-section');
  private readonly sourceTitle = h('summary', 'lg-label');
  private readonly modes: Mode[] = [];
  private readonly modeButtons: HTMLButtonElement[] = [];
  private readonly ruleEl = h('p', 'lg-rule');
  private readonly statSection = h('div', 'lg-section');
  private readonly statButtons: HTMLButtonElement[] = [];
  private readonly dialSection = h('div', 'lg-section');
  private readonly onDial: Dial;
  private readonly offDial: Dial;
  private readonly gauge = h('div', 'lg-gauge');
  private readonly gaugeBand = h('div', 'lg-gauge-band');
  private readonly gaugeNeedle = h('div', 'lg-gauge-needle hidden');
  private readonly radio = h('details', 'lg-section');
  private readonly hearRow = h('div', 'lg-grid');
  private readonly hearLabel = h('span', 'lg-label', 'Hears');
  private hearChips: Chip[] = [];
  private sendChips: Chip[] = [];

  private readonly breakerBody = h('div', 'mp-body hidden');
  private readonly breakerToggle = button('lg-breaker-btn closed', '', () => this.toggleBreaker());
  private breakerChips: Chip[] = [];

  private kind: Kind = 'none';
  private at: [number, number, number] = [0, 0, 0];
  private stat = 0;
  private op = 0;
  private onAt = 0;
  private offAt = 0;
  private outCh = 0;
  private hears: number[] = [];
  private breakerCh = 0;
  private breakerClosed = true;

  /** `tile(layer)` is a copy of a block texture, for the modes' signs. */
  constructor(private readonly game: Game, tile: (layer: number) => HTMLCanvasElement) {
    this.dialog.setAttribute('role', 'dialog');
    this.dialog.setAttribute('aria-modal', 'true');
    this.dialog.tabIndex = -1;

    this.livePill.append(h('span', 'lg-live-dot'), this.liveText);
    const meta = h('div', 'lg-head-meta');
    meta.append(this.readingEl, this.livePill);
    const closeBtn = button('close-btn', '×', () => this.close(true));
    closeBtn.setAttribute('aria-label', 'Close');
    const head = h('div', 'mp-head');
    head.append(this.heading, meta, closeBtn);

    const modeGrid = h('div', 'lg-modes');
    const gates = h('div', 'lg-modes');
    this.advanced.append(h('summary', 'lg-label', 'Logic gates & memory'), gates);
    for (let i = 0; i < game.logic_op_count(); i++) {
      const [hears, on, off, ...s] = game.logic_op_dials(i);
      const seconds: [number, number][] = s.length ? [[s[0], s[1]], [s[2], s[3]]] : [];
      const names = game.logic_op_dial_names(i).split('\n');
      this.modes.push({ rule: game.logic_op_rule(i), hears: hears !== 0, first: [on, off], names, seconds });
      const b = button('lg-mode', '', () => this.setMode(i));
      b.append(tile(game.logic_op_layer(i)), h('span', '', game.logic_op_name(i)));
      b.title = this.modes[i].rule;
      this.modeButtons.push(b);
      (hears ? gates : modeGrid).append(b);
    }

    const statGrid = h('div', 'lg-grid');
    for (let i = 0; i < game.logic_stat_count(); i++) {
      const b = button('lg-chip', game.logic_stat_name(i), () => this.setStat(i));
      this.statButtons.push(b);
      statGrid.append(b);
    }
    this.sources.append(this.sourceTitle, statGrid);
    this.statSection.append(this.sources);

    this.onDial = makeDial((v) => {
      this.onAt = v;
      this.commitSensor();
    });
    this.offDial = makeDial((v) => {
      this.offAt = v;
      this.commitSensor();
    });
    this.gauge.append(this.gaugeBand, this.gaugeNeedle);
    this.dialSection.append(this.onDial.row, this.offDial.row, this.gauge);

    this.hearChips = this.channelChips(this.hearRow, 1, (ch) => this.toggleHears(ch));
    const sendRow = h('div', 'lg-grid');
    this.sendChips = this.channelChips(sendRow, 0, (ch) => {
      this.outCh = ch;
      this.commitSensor();
    });
    const fold = h('summary', 'lg-label', 'Radio channels');
    fold.title = 'Signals over any distance, without a wire';
    this.radio.append(fold, this.hearLabel, this.hearRow, h('span', 'lg-label', 'Sends'), sendRow);
    this.sensorBody.append(modeGrid, this.advanced, this.statSection, this.ruleEl, this.dialSection, this.radio,
      h('p', 'lg-rule', 'Copper Wire · right-click this block, then a machine or gate. Repeat to disconnect. Power is separate.'), this.footer());

    const brState = h('div', 'lg-section');
    brState.append(this.breakerToggle);
    const brCh = h('div', 'lg-section');
    const brGrid = h('div', 'lg-grid');
    this.breakerChips = this.channelChips(brGrid, 0, (ch) => {
      this.breakerCh = ch;
      this.commitBreaker();
    });
    brCh.append(h('span', 'lg-label', 'Hears'), brGrid);
    this.breakerBody.append(brState, brCh, this.footer());

    this.dialog.append(head, this.sensorBody, this.breakerBody);
    this.backdrop.append(this.dialog);
    this.backdrop.addEventListener('pointerdown', (e) => {
      if (e.target === this.backdrop) this.close(true);
    });
    this.backdrop.addEventListener('contextmenu', (e) => e.preventDefault());
    window.addEventListener('keydown', (e) => {
      if (this.isOpen && e.key === 'Escape') {
        e.preventDefault();
        this.close(true);
      }
    });
    document.body.append(this.backdrop);
  }

  private footer(): HTMLElement {
    const footer = h('div', 'lg-footer');
    footer.append(button('secondary-btn', 'Done', () => this.close(true)));
    return footer;
  }

  /** A chip a channel into `row`, from channel `first` on (0 is none); the array is indexed by channel. */
  private channelChips(row: HTMLElement, first: number, onClick: (ch: number) => void): Chip[] {
    const chips: Chip[] = [];
    for (let ch = first; ch <= this.game.logic_channel_count(); ch++) {
      const btn = button('lg-chip', '', () => onClick(ch));
      const swatch = h('span', 'lg-swatch');
      swatch.style.background = hex(this.game.logic_channel_colour(ch));
      const pulse = h('span', 'lg-pulse');
      btn.append(swatch, this.game.logic_channel_name(ch), ...(ch > 0 ? [pulse] : []));
      chips[ch] = { btn, pulse };
      row.append(btn);
    }
    return chips;
  }

  get isOpen(): boolean {
    return !this.backdrop.classList.contains('hidden');
  }

  /** Opens for a Sensor or Power Breaker at `(x, y, z)`; returns false if neither stands there. */
  open(x: number, y: number, z: number): boolean {
    const s = this.game.sensor_state(x, y, z);
    const b = this.game.breaker_state(x, y, z);
    if (s.length === 0 && b.length === 0) return false;
    this.at = [x, y, z];
    this.kind = s.length ? 'sensor' : 'breaker';
    if (s.length) {
      [, this.stat, this.op, this.onAt, this.offAt, this.outCh] = s;
      this.hears = [s[6], s[7]].filter((ch) => ch > 0);
      this.advanced.open = this.modes[this.op].hears;
      this.sources.open = false;
      this.radio.open = this.outCh > 0 || this.hears.length > 0;
    } else {
      this.breakerClosed = b[0] !== 0;
      this.breakerCh = b[1];
    }
    this.heading.textContent = s.length ? 'Sensor' : 'Power Breaker';
    this.sensorBody.classList.toggle('hidden', !s.length);
    this.breakerBody.classList.toggle('hidden', s.length > 0);
    this.backdrop.classList.remove('hidden');
    this.update();
    this.dialog.focus();
    return true;
  }

  close(resume: boolean): void {
    if (!this.isOpen) return;
    this.kind = 'none';
    this.backdrop.classList.add('hidden');
    this.onClose(resume);
  }

  private setMode(op: number): void {
    if (op === this.op) return;
    this.op = op;
    [this.onAt, this.offAt] = this.modes[op].first;
    if (!this.modes[op].hears) this.hears = [];
    this.commitSensor();
  }

  private setStat(stat: number): void {
    this.stat = stat;
    this.sources.open = false;
    const [lo, hi] = this.game.logic_stat_bounds(stat);
    const [on, off] = this.game.logic_stat_dials(stat);
    const fit = (v: number) => Math.max(lo, Math.min(hi, v));
    [this.onAt, this.offAt] = on === undefined ? [fit(this.onAt), fit(this.offAt)] : [on, off];
    this.commitSensor();
  }

  /** It hears two channels at most: a third takes the place of the one picked first. */
  private toggleHears(ch: number): void {
    this.hears = this.hears.includes(ch) ? this.hears.filter((c) => c !== ch) : [...this.hears, ch].slice(-2);
    this.commitSensor();
  }

  private commitSensor(): void {
    const [a = 0, b = 0] = this.hears;
    this.game.configure_sensor(...this.at, this.stat, this.op, this.onAt, this.offAt, this.outCh, a, b);
    this.update();
  }

  private toggleBreaker(): void {
    this.breakerCh = 0;
    this.breakerClosed = !this.breakerClosed;
    this.commitBreaker();
  }

  private commitBreaker(): void {
    this.game.set_breaker(...this.at, this.breakerCh, this.breakerClosed);
    this.update();
  }

  /** Follows the block each frame while open: its light, its reading and the channels that are on. */
  update(): void {
    if (!this.isOpen) return;
    const s = this.kind === 'sensor' ? this.game.sensor_state(...this.at) : this.game.breaker_state(...this.at);
    if (s.length === 0) return this.close(true);
    const on = s[0] !== 0;
    this.livePill.classList.toggle('on', on);
    this.livePill.classList.toggle('off', !on);
    if (this.kind === 'sensor') this.showSensor(s, on);
    else this.showBreaker(s, on);
  }

  private showSensor(s: Int32Array, on: boolean): void {
    const mode = this.modes[this.op];
    const reading = mode.seconds.length === 0;
    const isSwitch = !mode.hears && mode.seconds[0]?.[1] === 0;
    this.liveText.textContent = on ? 'ON' : 'OFF';
    this.livePill.disabled = !isSwitch;
    this.livePill.title = isSwitch ? 'Click: flip' : '';
    const unit = reading ? this.game.logic_stat_unit(this.stat) : 's';
    const pulse = reading && this.game.logic_stat_name(this.stat) === 'Belt Pulse';
    const live = pulse ? (s[8] ? 'Belt connected' : '') : mode.hears ? `${s[10]} / ${s[11]} inputs` : s[8] !== 0 && !isSwitch ? `${s[9]}${unit}` : '';
    const missing = reading && !s[8];
    this.readingEl.textContent = missing ? 'No source' : live;
    this.sourceTitle.textContent = 'Reads · ' + this.game.logic_stat_name(this.stat) + '   /   Change';
    this.readingEl.classList.toggle('hidden', !missing && live === '');
    this.modeButtons.forEach((b, i) => b.classList.toggle('active', i === this.op));
    const low = this.onAt <= this.offAt;
    this.ruleEl.textContent = missing ? 'No reading · output off. Turn the rear towards the source or change the reading.'
      : pulse ? 'One tick per transfer off the belt behind. Connect to Toggle to see each change, or Delay with a longer OFF time.'
      : reading && unit === 'h' ? 'Runs from ' + this.onAt + ':00 until ' + this.offAt + ':00, including across midnight.'
      : reading ? 'ON ' + (low ? '≤ ' : '≥ ') + this.onAt + unit + '   ·   OFF ' + (low ? '≥ ' : '≤ ') + this.offAt + unit + '   ·   Holds its state between thresholds.'
      : isSwitch ? 'Right-click to flip. Ctrl + right-click to edit. Set a return time for a button.' : mode.rule;
    this.statSection.classList.toggle('hidden', !reading);
    this.statButtons.forEach((b, i) => b.classList.toggle('active', i === this.stat));

    const [lo, hi] = reading ? this.game.logic_stat_bounds(this.stat) : [0, 1];
    const [onRange, offRange] = reading ? [[lo, hi], [lo, hi]] : mode.seconds;
    setDial(this.onDial, mode.names[0], onRange, this.onAt, unit);
    setDial(this.offDial, mode.names[1], offRange, this.offAt, unit, isSwitch ? 'never' : undefined);
    this.dialSection.classList.toggle('hidden', pulse || (onRange[1] === onRange[0] && offRange[1] === offRange[0]));
    this.gauge.classList.toggle('hidden', !reading);
    const share = (v: number) => Math.max(0, Math.min(100, ((v - lo) / Math.max(1, hi - lo)) * 100));
    const [a, b] = [share(Math.min(this.onAt, this.offAt)), share(Math.max(this.onAt, this.offAt))];
    this.gaugeBand.style.left = `${a}%`;
    this.gaugeBand.style.width = `${Math.max(2, b - a)}%`;
    this.gaugeNeedle.classList.toggle('hidden', s[8] === 0);
    this.gaugeNeedle.style.left = `${Math.min(99, share(s[9]))}%`;

    this.hearLabel.classList.toggle('hidden', !mode.hears);
    this.hearRow.classList.toggle('hidden', !mode.hears);
    this.showChips(this.hearChips, this.hears);
    this.showChips(this.sendChips, [this.outCh]);
  }

  private showBreaker(s: Int32Array, closed: boolean): void {
    this.breakerClosed = closed;
    this.liveText.textContent = closed ? 'CONNECTED' : 'ISOLATED';
    this.livePill.disabled = true;
    this.livePill.title = '';
    const wires = s[2];
    this.readingEl.textContent = wires === 1 ? '1 signal wire' : `${wires} signal wires`;
    this.readingEl.classList.toggle('hidden', wires === 0);
    this.breakerToggle.disabled = wires > 0;
    this.breakerToggle.title = wires > 0 ? 'Its signal wires switch it' : '';
    this.breakerToggle.className = `lg-breaker-btn ${closed ? 'closed' : 'open'}`;
    this.breakerToggle.textContent = wires ? 'Controlled by signal wire' : closed ? 'Isolate this branch' : 'Connect this branch';
    this.showChips(this.breakerChips, [this.breakerCh]);
  }

  private showChips(chips: Chip[], picked: number[]): void {
    const mask = this.game.logic_channel_mask();
    chips.forEach(({ btn, pulse }, ch) => {
      btn.classList.toggle('active', picked.includes(ch));
      pulse.classList.toggle('live', ((mask >> ch) & 1) !== 0);
    });
  }
}
