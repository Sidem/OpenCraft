// Logic & Power Breaker Console (`LOGIC-CTRL`): opens on right-clicking a Sensor (`block::SENSOR`) or Power Breaker
// (`block::POWER_BREAKER`). Renders live ON/OFF status, live stat readings, mode tabs (Threshold, Timer, AND/OR/NOT/XOR),
// universal stat picker, dual hysteresis/timer dials with a live gauge needle, and 8 colour-coded signal channels.

import './machine.css';
import './sensor-panel.css';
import type { Game } from '../wasm/engine.js';
import { hex } from './colour';
import { button, h } from './dom';

type Kind = 'none' | 'sensor' | 'breaker';

export class LogicPanel {
  onClose: (resume: boolean) => void = () => {};

  private readonly backdrop = h('div', 'mp-backdrop hidden');
  private readonly dialog = h('div', 'mp lg-dialog');
  private readonly heading = h('h2', '', 'Logic Controller');
  private readonly livePill = h('span', 'lg-live-pill on');
  private readonly liveText = h('span', '', 'ON');
  private readonly readingEl = h('span', 'lg-reading hidden');

  // Sensor controls
  private readonly sensorBody = h('div', 'mp-body');
  private readonly opButtons: HTMLButtonElement[] = [];
  private readonly statSection = h('div', 'lg-section');
  private readonly statButtons: HTMLButtonElement[] = [];
  private readonly dialSection = h('div', 'lg-section');
  private readonly onLabel = h('span', 'lg-dial-name', 'On at');
  private readonly offLabel = h('span', 'lg-dial-name', 'Off at');
  private readonly onSlider = h('input', 'lg-slider') as HTMLInputElement;
  private readonly offSlider = h('input', 'lg-slider') as HTMLInputElement;
  private readonly onValEl = h('span', 'lg-dial-val');
  private readonly offValEl = h('span', 'lg-dial-val');
  private readonly gaugeBand = h('div', 'lg-gauge-band');
  private readonly gaugeNeedle = h('div', 'lg-gauge-needle hidden');
  private readonly gateSection = h('div', 'lg-section');
  private readonly inABtns: { btn: HTMLButtonElement; pulse: HTMLElement }[] = [];
  private readonly inBBtns: { btn: HTMLButtonElement; pulse: HTMLElement }[] = [];
  private readonly inBRow = h('div', 'lg-grid');
  private readonly inBLabel = h('span', 'lg-label', 'Input Channel B');
  private readonly outBtns: { btn: HTMLButtonElement; pulse: HTMLElement | null }[] = [];

  // Breaker controls
  private readonly breakerBody = h('div', 'mp-body hidden');
  private readonly breakerToggle = button('lg-breaker-btn closed', 'CLOSED — Conducting Power', () => this.toggleBreaker());
  private readonly breakerChBtns: { btn: HTMLButtonElement; pulse: HTMLElement | null }[] = [];

  private kind: Kind = 'none';
  private at: [number, number, number] = [0, 0, 0];
  private stat = 0;
  private op = 0;
  private onAt = 75;
  private offAt = 95;
  private outCh = 0;
  private inA = 1;
  private inB = 2;
  private breakerCh = 0;
  private breakerClosed = true;

  constructor(private readonly game: Game) {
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

    // Mode tabs
    const opSection = h('div', 'lg-section');
    const opGrid = h('div', 'lg-grid');
    for (let i = 0; i < game.logic_op_count(); i++) {
      const b = button('lg-chip', game.logic_op_name(i), () => {
        this.op = i;
        if (i === 3) {
          this.onAt = Math.max(1, Math.min(300, this.onAt || 5));
          this.offAt = Math.max(1, Math.min(300, this.offAt || 5));
        }
        this.commitSensor();
      });
      this.opButtons.push(b);
      opGrid.append(b);
    }
    opSection.append(h('span', 'lg-label', 'Mode'), opGrid);

    // Universal Stat picker
    const statGrid = h('div', 'lg-grid');
    for (let i = 0; i < game.logic_stat_count(); i++) {
      const b = button('lg-chip', game.logic_stat_name(i), () => {
        this.stat = i;
        const [lo, hi] = this.game.logic_stat_bounds(i);
        if (i === 4) {
          this.onAt = 18;
          this.offAt = 6;
        } else {
          this.onAt = Math.max(lo, Math.min(hi, this.onAt));
          this.offAt = Math.max(lo, Math.min(hi, this.offAt));
        }
        this.commitSensor();
      });
      this.statButtons.push(b);
      statGrid.append(b);
    }
    this.statSection.append(h('span', 'lg-label', 'Measured Stat'), statGrid);

    // Dual hysteresis / timer sliders + visual gauge
    this.onSlider.type = 'range';
    this.offSlider.type = 'range';
    this.onSlider.addEventListener('input', () => {
      this.onAt = Number(this.onSlider.value);
      this.commitSensor();
    });
    this.offSlider.addEventListener('input', () => {
      this.offAt = Number(this.offSlider.value);
      this.commitSensor();
    });
    const rowOn = h('div', 'lg-dial-row');
    rowOn.append(this.onLabel, this.onSlider, this.onValEl);
    const rowOff = h('div', 'lg-dial-row');
    rowOff.append(this.offLabel, this.offSlider, this.offValEl);
    const gauge = h('div', 'lg-gauge');
    gauge.append(this.gaugeBand, this.gaugeNeedle);
    this.dialSection.append(h('span', 'lg-label', 'Dials & Hysteresis'), rowOn, rowOff, gauge);

    // Logic Gate channel inputs
    const inAGrid = h('div', 'lg-grid');
    const chCount = game.logic_channel_count();
    for (let ch = 1; ch <= chCount; ch++) {
      const a = this.makeChannelChip(ch, () => {
        this.inA = ch;
        this.commitSensor();
      });
      this.inABtns.push({ btn: a.btn, pulse: a.pulse! });
      inAGrid.append(a.btn);
      const b = this.makeChannelChip(ch, () => {
        this.inB = ch;
        this.commitSensor();
      });
      this.inBBtns.push({ btn: b.btn, pulse: b.pulse! });
      this.inBRow.append(b.btn);
    }
    this.gateSection.append(h('span', 'lg-label', 'Input Channel A'), inAGrid, this.inBLabel, this.inBRow);

    // Output broadcast channel (0 = Local, 1..=8 = Signal Channels)
    const outSection = h('div', 'lg-section');
    const outGrid = h('div', 'lg-grid');
    for (let ch = 0; ch <= chCount; ch++) {
      const item = this.makeChannelChip(ch, () => {
        this.outCh = ch;
        this.commitSensor();
      });
      this.outBtns.push(item);
      outGrid.append(item.btn);
    }
    outSection.append(h('span', 'lg-label', 'Output Signal'), outGrid);

    const footer = h('div', 'lg-footer');
    footer.append(button('secondary-btn', 'Done', () => this.close(true)));
    this.sensorBody.append(opSection, this.statSection, this.dialSection, this.gateSection, outSection, footer);

    // Power Breaker body
    const brStateSec = h('div', 'lg-section');
    brStateSec.append(h('span', 'lg-label', 'Manual Switch (when set to Local)'), this.breakerToggle);
    const brChSec = h('div', 'lg-section');
    const brChGrid = h('div', 'lg-grid');
    for (let ch = 0; ch <= chCount; ch++) {
      const item = this.makeChannelChip(ch, () => {
        this.breakerCh = ch;
        this.commitBreaker();
      });
      this.breakerChBtns.push(item);
      brChGrid.append(item.btn);
    }
    brChSec.append(h('span', 'lg-label', 'Control Channel'), brChGrid);
    const brFoot = h('div', 'lg-footer');
    brFoot.append(button('secondary-btn', 'Done', () => this.close(true)));
    this.breakerBody.append(brStateSec, brChSec, brFoot);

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

  private makeChannelChip(ch: number, onClick: () => void): { btn: HTMLButtonElement; pulse: HTMLElement | null } {
    const btn = button('lg-chip', '', onClick);
    const swatch = h('span', 'lg-swatch');
    swatch.style.background = hex(this.game.logic_channel_colour(ch));
    const label = ch === 0 ? 'Local' : `${ch} ${this.game.logic_channel_name(ch)}`;
    const pulse = ch > 0 ? h('span', 'lg-pulse') : null;
    if (pulse) btn.append(swatch, label, pulse);
    else btn.append(swatch, label);
    return { btn, pulse };
  }

  get isOpen(): boolean {
    return !this.backdrop.classList.contains('hidden');
  }

  /** Opens for a Sensor or Power Breaker at `(x, y, z)`; returns false if neither stands there. */
  open(x: number, y: number, z: number): boolean {
    const s = this.game.sensor_state(x, y, z);
    if (s.length >= 10) {
      this.kind = 'sensor';
      this.at = [x, y, z];
      this.stat = s[1];
      this.op = s[2];
      this.onAt = s[3];
      this.offAt = s[4];
      this.outCh = s[5];
      this.inA = s[6];
      this.inB = s[7];
      this.heading.textContent = 'Logic Controller';
      this.sensorBody.classList.remove('hidden');
      this.breakerBody.classList.add('hidden');
      this.backdrop.classList.remove('hidden');
      this.syncUI();
      this.dialog.focus();
      return true;
    }
    const b = this.game.breaker_state(x, y, z);
    if (b.length >= 2) {
      this.kind = 'breaker';
      this.at = [x, y, z];
      this.breakerClosed = b[0] !== 0;
      this.breakerCh = b[1];
      this.heading.textContent = 'Power Breaker';
      this.sensorBody.classList.add('hidden');
      this.breakerBody.classList.remove('hidden');
      this.backdrop.classList.remove('hidden');
      this.syncUI();
      this.dialog.focus();
      return true;
    }
    return false;
  }

  close(resume: boolean): void {
    if (!this.isOpen) return;
    this.kind = 'none';
    this.backdrop.classList.add('hidden');
    this.onClose(resume);
  }

  /** Refreshes live ON/OFF status, live stat needle, and active channel pulses each frame while open. */
  update(): void {
    if (!this.isOpen) return;
    this.syncUI();
  }

  private commitSensor(): void {
    this.game.configure_sensor(...this.at, this.stat, this.op, this.onAt, this.offAt, this.outCh, this.inA, this.inB);
    this.syncUI();
  }

  private toggleBreaker(): void {
    this.breakerCh = 0;
    this.breakerClosed = !this.breakerClosed;
    this.commitBreaker();
  }

  private commitBreaker(): void {
    this.game.set_breaker(...this.at, this.breakerCh, this.breakerClosed);
    this.syncUI();
  }

  private syncUI(): void {
    const mask = this.game.logic_channel_mask();
    const isLive = (ch: number) => ((mask >> ch) & 1) !== 0;
    if (this.kind === 'sensor') {
      const s = this.game.sensor_state(...this.at);
      if (s.length < 10) {
        this.close(true);
        return;
      }
      const on = s[0] !== 0;
      this.livePill.className = `lg-live-pill ${on ? 'on' : 'off'}`;
      this.liveText.textContent = on ? 'ON' : 'OFF';
      const isTimer = this.op === 3;
      const isThreshold = this.op === 0;
      const isGate = this.op >= 4;
      const unit = isTimer ? 's' : this.game.logic_stat_unit(this.stat);
      if (s[8] !== 0 && (isThreshold || isTimer)) {
        this.readingEl.textContent = `${s[9]}${unit}`;
        this.readingEl.classList.remove('hidden');
      } else {
        this.readingEl.classList.add('hidden');
      }
      this.opButtons.forEach((b, i) => b.classList.toggle('active', i === this.op));
      this.statSection.classList.toggle('hidden', !isThreshold);
      this.statButtons.forEach((b, i) => b.classList.toggle('active', i === this.stat));
      this.dialSection.classList.toggle('hidden', !(isThreshold || isTimer));
      const [lo, hi] = isTimer ? [1, 120] : Array.from(this.game.logic_stat_bounds(this.stat));
      this.onSlider.min = String(lo);
      this.onSlider.max = String(hi);
      this.offSlider.min = String(lo);
      this.offSlider.max = String(hi);
      this.onSlider.value = String(this.onAt);
      this.offSlider.value = String(this.offAt);
      this.onLabel.textContent = isTimer ? 'On time' : 'On at';
      this.offLabel.textContent = isTimer ? 'Off time' : 'Off at';
      this.onValEl.textContent = `${this.onAt}${unit}`;
      this.offValEl.textContent = `${this.offAt}${unit}`;
      const span = Math.max(1, hi - lo);
      const aPct = ((Math.min(this.onAt, this.offAt) - lo) / span) * 100;
      const bPct = ((Math.max(this.onAt, this.offAt) - lo) / span) * 100;
      this.gaugeBand.style.left = `${Math.max(0, Math.min(100, aPct))}%`;
      this.gaugeBand.style.width = `${Math.max(2, Math.min(100, bPct - aPct))}%`;
      if (s[8] !== 0 && isThreshold) {
        const vPct = ((s[9] - lo) / span) * 100;
        this.gaugeNeedle.style.left = `${Math.max(0, Math.min(99, vPct))}%`;
        this.gaugeNeedle.classList.remove('hidden');
      } else {
        this.gaugeNeedle.classList.add('hidden');
      }
      this.gateSection.classList.toggle('hidden', !isGate);
      const isNot = this.op === 6;
      this.inBLabel.classList.toggle('hidden', isNot);
      this.inBRow.classList.toggle('hidden', isNot);
      this.inABtns.forEach((item, idx) => {
        item.btn.classList.toggle('active', idx + 1 === this.inA);
        item.pulse.classList.toggle('live', isLive(idx + 1));
      });
      this.inBBtns.forEach((item, idx) => {
        item.btn.classList.toggle('active', idx + 1 === this.inB);
        item.pulse.classList.toggle('live', isLive(idx + 1));
      });
      this.outBtns.forEach((item, ch) => {
        item.btn.classList.toggle('active', ch === this.outCh);
        if (item.pulse) item.pulse.classList.toggle('live', isLive(ch));
      });
    } else if (this.kind === 'breaker') {
      const b = this.game.breaker_state(...this.at);
      if (b.length < 2) {
        this.close(true);
        return;
      }
      const closed = b[0] !== 0;
      this.breakerClosed = closed;
      this.livePill.className = `lg-live-pill ${closed ? 'on' : 'off'}`;
      this.liveText.textContent = closed ? 'CLOSED' : 'OPEN';
      this.readingEl.classList.add('hidden');
      this.breakerToggle.className = `lg-breaker-btn ${closed ? 'closed' : 'open'}`;
      this.breakerToggle.textContent = closed ? 'CLOSED — Click to Cut Sub-Grid' : 'OPEN — Click to Restore Power';
      this.breakerChBtns.forEach((item, ch) => {
        item.btn.classList.toggle('active', ch === this.breakerCh);
        if (item.pulse) item.pulse.classList.toggle('live', isLive(ch));
      });
    }
  }
}
