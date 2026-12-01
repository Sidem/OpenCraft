// Settings -> Speedrun page (`#speedrun-settings` in index.html): lets the player enable and customise the LiveSplit-style
// speedrunning overlay (live preview behind the Settings panel), choose which milestones appear as splits, and inspect
// all recorded game-time milestones vs their Personal Best records.

import './speedrun-panel.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import {
  fmtDelta,
  fmtSplitTime,
  PRESET_CORE,
  PRESET_SCIENCE,
  type MilestoneMeta,
  type OverlayCorner,
  type SpeedrunStore,
} from './speedrun-model';
import { readMilestoneMetas, readMilestoneSeconds } from './speedrun-overlay';

const CORNERS: readonly { id: OverlayCorner; label: string }[] = [
  { id: 'top-left', label: 'Top left' },
  { id: 'top-right', label: 'Top right' },
  { id: 'bottom-left', label: 'Bottom left' },
  { id: 'bottom-right', label: 'Bottom right' },
];

export class SpeedrunPanel {
  readonly el = h('div', 'srp');
  private readonly metas: readonly MilestoneMeta[];
  private readonly tableBody = h('div', 'srp-table');
  private readonly summaryEl = h('div', 'srp-summary');

  constructor(
    private readonly game: Game,
    private readonly store: SpeedrunStore,
    private readonly icon: (item: number) => HTMLCanvasElement,
  ) {
    this.metas = readMilestoneMetas(game);
    const s = store.settings;

    const syncs: (() => void)[] = [];
    const check = (label: string, get: () => boolean, set: (on: boolean) => void) => {
      const row = h('label', 'srp-check');
      const box = h('input');
      box.type = 'checkbox';
      box.addEventListener('change', () => set(box.checked));
      syncs.push(() => (box.checked = get()));
      row.append(box, label);
      return row;
    };

    const toggleRow = check('Show speedrunning overlay on screen', () => s.enabled, (enabled) => store.updateSettings({ enabled }));
    toggleRow.classList.add('srp-main-toggle');

    // ---- Title & subtitle inputs
    const titleInput = h('input', 'srp-input');
    titleInput.type = 'text';
    titleInput.maxLength = 48;
    titleInput.placeholder = 'Overlay title';
    titleInput.addEventListener('input', () => store.updateSettings({ title: titleInput.value }));
    syncs.push(() => {
      if (document.activeElement !== titleInput) titleInput.value = s.title;
    });

    const subInput = h('input', 'srp-input');
    subInput.type = 'text';
    subInput.maxLength = 48;
    subInput.placeholder = 'Category subtitle (optional)';
    subInput.addEventListener('input', () => store.updateSettings({ subtitle: subInput.value }));
    syncs.push(() => {
      if (document.activeElement !== subInput) subInput.value = s.subtitle;
    });

    const textGrid = h('div', 'srp-inputs');
    textGrid.append(titleInput, subInput);

    // ---- Corner selector
    const posRow = h('div', 'srp-btn-row');
    const posBtns = CORNERS.map((c) =>
      button('secondary-btn', c.label, () => store.updateSettings({ position: c.id })),
    );
    posRow.append(...posBtns);
    syncs.push(() => posBtns.forEach((b, i) => b.classList.toggle('active', CORNERS[i].id === s.position)));

    // ---- Opacity slider
    const opWrap = h('label', 'srp-slider-row');
    const opVal = h('span', 'srp-slider-val');
    const opRange = h('input');
    opRange.type = 'range';
    opRange.min = '40';
    opRange.max = '100';
    opRange.step = '2';
    opRange.addEventListener('input', () => store.updateSettings({ opacity: Number(opRange.value) }));
    syncs.push(() => {
      opRange.value = String(s.opacity);
      opVal.textContent = `${s.opacity}%`;
    });
    opWrap.append(h('span', '', 'Background opacity'), opRange, opVal);

    // ---- Display options grid
    const opts = h('div', 'srp-opts');
    opts.append(
      check('Item icons', () => s.showIcons, (showIcons) => store.updateSettings({ showIcons })),
      check('Deltas vs PB', () => s.showDeltas, (showDeltas) => store.updateSettings({ showDeltas })),
      check('Timer decimals (.00)', () => s.showDecimals, (showDecimals) => store.updateSettings({ showDecimals })),
      check('Previous segment', () => s.showPrevSegment, (showPrevSegment) => store.updateSettings({ showPrevSegment })),
      check('Compact rows', () => s.compact, (compact) => store.updateSettings({ compact })),
      check('Auto-update PB (Normal)', () => s.autoSavePb, (autoSavePb) => store.updateSettings({ autoSavePb })),
    );

    // ---- Split presets + milestone chips
    const presets = h('div', 'srp-btn-row');
    presets.append(
      button('secondary-btn', 'Science Rush', () => store.updateSettings({ selected: [...PRESET_SCIENCE] })),
      button('secondary-btn', 'Full Progression', () => store.updateSettings({ selected: [...PRESET_CORE] })),
      button('secondary-btn', 'All Milestones', () => store.updateSettings({ selected: this.metas.map((m) => m.id) })),
    );

    const chips = h('div', 'srp-chips');
    const chipBtns = this.metas.map((m) => {
      const b = button('srp-chip', m.name, () => {
        const cur = new Set(s.selected);
        if (cur.has(m.id)) {
          if (cur.size > 1) cur.delete(m.id);
        } else {
          cur.add(m.id);
        }
        const ordered = this.metas.map((x) => x.id).filter((id) => cur.has(id));
        store.updateSettings({ selected: ordered });
      });
      chips.append(b);
      return { id: m.id, btn: b };
    });
    syncs.push(() => {
      const set = new Set(s.selected);
      for (const c of chipBtns) c.btn.classList.toggle('active', set.has(c.id));
    });

    // ---- PB actions
    const actions = h('div', 'srp-actions');
    actions.append(
      button('secondary-btn', 'Save run times to PB', () => {
        store.recordRun(this.metas, readMilestoneSeconds(this.game));
        this.drawTable();
      }),
      button('secondary-btn', 'Clear PB', () => store.clearRecords()),
      button('secondary-btn', 'Reset overlay', () => store.resetSettings()),
    );

    const draw = () => {
      syncs.forEach((fn) => fn());
      this.drawTable();
    };
    store.subscribe(draw);
    draw();

    this.el.append(
      toggleRow,
      h('h3', '', 'Overlay layout'),
      textGrid,
      posRow,
      opWrap,
      opts,
      h('h3', '', 'Shown splits'),
      presets,
      chips,
      h('h3', '', 'Milestone records (game time)'),
      this.summaryEl,
      this.tableBody,
      actions,
    );
  }

  /** Refreshes the milestone records table with live game times (call when opening Settings). */
  refresh(): void {
    this.drawTable();
  }

  private drawTable(): void {
    const times = readMilestoneSeconds(this.game);
    const reached = times.filter((t) => t !== null).length;
    const mode = this.game.is_creative() ? 'Creative' : 'Normal';
    this.summaryEl.textContent = `Game time ${fmtSplitTime(this.game.play_seconds())} · ${reached} / ${this.metas.length} milestones · ${mode} · Run #${this.store.records.runs}`;

    const head = h('div', 'srp-trow srp-thead');
    head.append(h('span', '', 'Milestone'), h('span', 'srp-num', 'This run'), h('span', 'srp-num', 'PB'), h('span', 'srp-num', 'Delta'));

    const rows = this.metas.map((m) => {
      const run = times[m.index];
      const pb = this.store.records.pb[m.id];
      const row = h('div', run !== null ? 'srp-trow srp-hit' : 'srp-trow');
      const label = h('span', 'srp-mlabel');
      const c = h('canvas', 'srp-micon');
      c.width = c.height = 18;
      c.getContext('2d')!.drawImage(this.icon(m.icon), 0, 0, 18, 18);
      label.append(c, m.name);

      let deltaText = '—';
      let deltaCls = 'srp-num';
      if (run !== null && typeof pb === 'number') {
        const d = run - pb;
        deltaText = fmtDelta(d);
        deltaCls = d <= 0 ? 'srp-num srp-fast' : 'srp-num srp-slow';
      }
      row.append(
        label,
        h('span', 'srp-num', run !== null ? fmtSplitTime(run) : '—'),
        h('span', 'srp-num', typeof pb === 'number' ? fmtSplitTime(pb) : '—'),
        h('span', deltaCls, deltaText),
      );
      return row;
    });

    this.tableBody.replaceChildren(head, ...rows);
  }
}
