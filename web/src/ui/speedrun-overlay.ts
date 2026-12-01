// LiveSplit-style speedrunning HUD overlay (optional, toggled and customised in Settings -> Speedrun):
// displays the run title & attempt count, selected milestone splits with item icons, PB deltas and times,
// the large live game-time running clock, and the previous-segment footer. Reads game ticks directly from
// the engine (`play_seconds`, `milestone_ticks`); auto-updates PB on Normal worlds when enabled.

import './speedrun-overlay.css';
import type { Game } from '../wasm/engine.js';
import { h } from './dom';
import { iconEpoch } from './hud';
import {
  evaluateSplits,
  fmtBigTimer,
  type MilestoneMeta,
  type SpeedrunStore,
} from './speedrun-model';

const ICON_PX = 20;

export function readMilestoneMetas(game: Game): MilestoneMeta[] {
  const n = game.milestone_count();
  const out: MilestoneMeta[] = [];
  for (let i = 0; i < n; i++) {
    const [id, name, group, iconStr] = game.milestone_meta(i).split('\n');
    if (id) out.push({ index: i, id, name: name || id, group: group || '', icon: Number(iconStr) || 0 });
  }
  return out;
}

export function readMilestoneSeconds(game: Game): (number | null)[] {
  const rate = Math.max(1, game.tick_rate());
  const raw = game.milestone_ticks();
  const out: (number | null)[] = new Array(raw.length);
  for (let i = 0; i < raw.length; i++) out[i] = raw[i] >= 0 ? raw[i] / rate : null;
  return out;
}

export class SpeedrunOverlay {
  readonly el = h('div', 'sr-hud hidden');
  readonly metas: readonly MilestoneMeta[];

  private readonly titleEl = h('div', 'sr-title');
  private readonly subEl = h('div', 'sr-sub');
  private readonly runsEl = h('div', 'sr-runs');
  private readonly listEl = h('div', 'sr-list');
  private readonly timerMain = h('span', 'sr-tmain', '0:00');
  private readonly timerFrac = h('span', 'sr-tfrac', '.00');
  private readonly timerBox = h('div', 'sr-timer');
  private readonly footerEl = h('div', 'sr-foot');
  private readonly prevValEl = h('span', 'sr-prev-val', '—');

  private lastVersion = -1;
  private lastIconEpoch = -1;
  private lastWholeSec = -1;
  private dirty = true;

  constructor(
    private readonly game: Game,
    private readonly store: SpeedrunStore,
    private readonly icon: (item: number) => HTMLCanvasElement,
  ) {
    this.metas = readMilestoneMetas(game);

    const head = h('div', 'sr-head');
    const titleWrap = h('div', 'sr-titles');
    titleWrap.append(this.titleEl, this.subEl);
    head.append(titleWrap, this.runsEl);

    this.timerBox.append(this.timerMain, this.timerFrac);
    this.footerEl.append(h('span', 'sr-prev-lbl', 'Previous Segment'), this.prevValEl);
    this.el.append(head, this.listEl, this.timerBox, this.footerEl);

    document.getElementById('hud')!.append(this.el);
    store.subscribe(() => {
      this.dirty = true;
      this.applyChrome();
    });
    this.applyChrome();
  }

  /** Call once per frame from main.ts. No-ops cheaply while hidden unless a new milestone should auto-save PB. */
  update(): void {
    const ver = this.game.milestone_version();
    if (ver !== this.lastVersion) {
      this.lastVersion = ver;
      this.dirty = true;
      if (this.store.settings.autoSavePb && !this.game.is_creative()) {
        this.store.recordRun(this.metas, readMilestoneSeconds(this.game));
      }
    }
    if (!this.store.settings.enabled) return;

    const sec = this.game.play_seconds();
    const { main, frac } = fmtBigTimer(sec, this.store.settings.showDecimals);
    this.timerMain.textContent = main;
    this.timerFrac.textContent = frac;

    const whole = Math.floor(sec);
    if (this.dirty || this.lastIconEpoch !== iconEpoch.n || whole !== this.lastWholeSec) {
      this.dirty = false;
      this.lastIconEpoch = iconEpoch.n;
      this.lastWholeSec = whole;
      this.redrawSplits(sec);
    }
  }

  private applyChrome(): void {
    const s = this.store.settings;
    this.el.classList.toggle('hidden', !s.enabled);
    this.el.classList.toggle('sr-compact', s.compact);
    this.el.dataset.pos = s.position;
    this.el.style.setProperty('--sr-alpha', String(s.opacity / 100));
    this.titleEl.textContent = s.title || 'OpenCraft';
    this.subEl.textContent = s.subtitle;
    this.subEl.classList.toggle('hidden', !s.subtitle);
    this.runsEl.textContent = String(this.store.records.runs);
    this.footerEl.classList.toggle('hidden', !s.showPrevSegment);
  }

  private redrawSplits(sec: number): void {
    const s = this.store.settings;
    const times = readMilestoneSeconds(this.game);
    const ev = evaluateSplits(this.metas, s.selected, sec, times, this.store.records);

    const nodes = ev.rows.map((row) => {
      const line = h('div', row.active ? 'sr-row sr-active' : row.reached ? 'sr-row sr-done' : 'sr-row');
      if (s.showIcons) {
        const c = h('canvas', 'sr-icon');
        c.width = c.height = ICON_PX;
        c.getContext('2d')!.drawImage(this.icon(row.meta.icon), 0, 0, ICON_PX, ICON_PX);
        line.append(c);
      }
      line.append(h('span', 'sr-name', row.meta.name));
      if (s.showDeltas) {
        const d = h('span', row.deltaTone ? `sr-delta sr-${row.deltaTone}` : 'sr-delta', row.deltaText);
        line.append(d);
      }
      line.append(h('span', 'sr-time', row.displayTime));
      return line;
    });
    this.listEl.replaceChildren(...nodes);

    this.timerBox.dataset.tone = ev.timerTone;
    this.prevValEl.textContent = ev.prevSegText;
    this.prevValEl.className = ev.prevSegTone ? `sr-prev-val sr-${ev.prevSegTone}` : 'sr-prev-val';
  }
}
