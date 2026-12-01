// Pure speedrunning logic: formatting game-time splits and deltas, LiveSplit-style PB & best-segment comparison,
// split presets, and localStorage persistence for overlay customisation and Personal Best records.
// Tested directly by `node --test web/test/speedrun.test.mjs` (keep Node type-strip safe: no enums or param props).

export type OverlayCorner = 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right';
export type DeltaTone = '' | 'ahead' | 'behind' | 'gold';

export interface MilestoneMeta {
  index: number;
  id: string;
  name: string;
  group: string;
  icon: number;
}

export interface SpeedrunSettings {
  enabled: boolean;
  title: string;
  subtitle: string;
  position: OverlayCorner;
  opacity: number;
  compact: boolean;
  showIcons: boolean;
  showDeltas: boolean;
  showDecimals: boolean;
  showPrevSegment: boolean;
  autoSavePb: boolean;
  selected: string[];
}

export interface SpeedrunRecords {
  /** Best recorded split time (seconds from start of world) per milestone id. */
  pb: Record<string, number>;
  /** Best recorded individual segment duration (seconds) per milestone id. */
  bestSeg: Record<string, number>;
  /** Number of runs/worlds tracked. */
  runs: number;
  /** World ids already counted toward `runs`. */
  seenWorlds: string[];
}

export interface SplitRow {
  meta: MilestoneMeta;
  reached: boolean;
  active: boolean;
  runTime: number | null;
  pbTime: number | null;
  displayTime: string;
  deltaText: string;
  deltaTone: DeltaTone;
}

export interface RunEvaluation {
  rows: SplitRow[];
  timerTone: 'running' | 'ahead' | 'behind' | 'done';
  prevSegText: string;
  prevSegTone: DeltaTone;
}

export const PRESET_SCIENCE: readonly string[] = [
  'white_science',
  'green_science',
  'blue_science',
  'purple_science',
  'gold_science',
  'first_rocket',
];

export const PRESET_CORE: readonly string[] = [
  'first_ore',
  'iron_ingot',
  'first_miner',
  'first_power',
  'white_science',
  'green_science',
  'steel',
  'blue_science',
  'crude_oil',
  'purple_science',
  'gold_science',
  'first_rocket',
  'space_elevator',
];

export const DEFAULT_SETTINGS: SpeedrunSettings = {
  enabled: false,
  title: 'OpenCraft',
  subtitle: 'Any% · Science Splits',
  position: 'bottom-right',
  opacity: 88,
  compact: false,
  showIcons: true,
  showDeltas: true,
  showDecimals: true,
  showPrevSegment: true,
  autoSavePb: true,
  selected: [...PRESET_CORE],
};

const SETTINGS_KEY = 'opencraft.speedrun.ui';
const RECORDS_KEY = 'opencraft.speedrun.pb';
const CORNERS: readonly OverlayCorner[] = ['top-left', 'top-right', 'bottom-left', 'bottom-right'];

/** Formats a split time like LiveSplit: `0:42`, `10:50`, `1:02:53`. */
export function fmtSplitTime(seconds: number): string {
  if (!Number.isFinite(seconds) || seconds < 0) return '—';
  const total = Math.floor(seconds);
  const h = Math.floor(total / 3600);
  const m = Math.floor((total % 3600) / 60);
  const s = total % 60;
  const ss = String(s).padStart(2, '0');
  if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${ss}`;
  return `${m}:${ss}`;
}

/** Splits the big running timer into its main digits and optional `.hh` hundredths. */
export function fmtBigTimer(seconds: number, decimals: boolean): { main: string; frac: string } {
  const safe = Number.isFinite(seconds) && seconds >= 0 ? seconds : 0;
  const totalHundredths = Math.floor(safe * 100);
  const whole = Math.floor(totalHundredths / 100);
  const hh = totalHundredths % 100;
  const h = Math.floor(whole / 3600);
  const m = Math.floor((whole % 3600) / 60);
  const s = whole % 60;
  const main = h > 0 ? `${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}` : `${m}:${String(s).padStart(2, '0')}`;
  const frac = decimals ? `.${String(hh).padStart(2, '0')}` : '';
  return { main, frac };
}

/** Formats a delta vs PB like LiveSplit: `-4.7`, `+12.3`, `-1:05`. */
export function fmtDelta(deltaSec: number): string {
  if (!Number.isFinite(deltaSec)) return '';
  const sign = deltaSec < -0.049 ? '-' : '+';
  const abs = Math.abs(deltaSec);
  if (abs < 60) return `${sign}${abs.toFixed(1)}`;
  const whole = Math.floor(abs);
  const h = Math.floor(whole / 3600);
  const m = Math.floor((whole % 3600) / 60);
  const s = whole % 60;
  if (h > 0) return `${sign}${h}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  return `${sign}${m}:${String(s).padStart(2, '0')}`;
}

/** Evaluates visible splits, deltas, gold segments, timer colour and previous-segment delta. */
export function evaluateSplits(
  metas: readonly MilestoneMeta[],
  selectedIds: readonly string[],
  currentSec: number,
  runTimesSec: readonly (number | null)[],
  records: SpeedrunRecords,
): RunEvaluation {
  const byId = new Map(metas.map((m) => [m.id, m]));
  const chosen = selectedIds.map((id) => byId.get(id)).filter((m): m is MilestoneMeta => m !== undefined);
  const activeIdx = chosen.findIndex((m) => runTimesSec[m.index] === null);

  let prevRunTime = 0;
  let prevPbTime: number | null = 0;
  let lastSegDelta: number | null = null;
  let lastSegGold = false;
  let latestDelta: number | null = null;

  const rows: SplitRow[] = chosen.map((meta, rowIdx) => {
    const runTime = runTimesSec[meta.index] ?? null;
    const pbTime = typeof records.pb[meta.id] === 'number' ? records.pb[meta.id] : null;
    const reached = runTime !== null;
    const active = rowIdx === activeIdx;

    let deltaText = '';
    let deltaTone: DeltaTone = '';
    if (reached) {
      const segDur = Math.max(0, runTime - prevRunTime);
      const bestSeg = records.bestSeg[meta.id];
      const isGold = typeof bestSeg === 'number' && segDur < bestSeg - 0.05;
      if (pbTime !== null) {
        const d = runTime - pbTime;
        deltaText = fmtDelta(d);
        deltaTone = isGold ? 'gold' : d <= 0 ? 'ahead' : 'behind';
        latestDelta = d;
        if (prevPbTime !== null) {
          lastSegDelta = segDur - Math.max(0, pbTime - prevPbTime);
          lastSegGold = isGold;
        }
      } else if (isGold) {
        deltaTone = 'gold';
      }
      prevRunTime = runTime;
      prevPbTime = pbTime;
    } else if (active && pbTime !== null && currentSec > pbTime) {
      const liveDelta = currentSec - pbTime;
      deltaText = fmtDelta(liveDelta);
      deltaTone = 'behind';
      latestDelta = liveDelta;
    }

    const displayTime = reached ? fmtSplitTime(runTime) : pbTime !== null ? fmtSplitTime(pbTime) : '—';
    return { meta, reached, active, runTime, pbTime, displayTime, deltaText, deltaTone };
  });

  const allDone = rows.length > 0 && activeIdx === -1;
  let timerTone: RunEvaluation['timerTone'] = 'running';
  if (allDone) timerTone = 'done';
  else if (latestDelta !== null) timerTone = latestDelta > 0.05 ? 'behind' : 'ahead';

  const prevSegText = lastSegDelta !== null ? fmtDelta(lastSegDelta) : '—';
  const prevSegTone: DeltaTone =
    lastSegDelta === null ? '' : lastSegGold ? 'gold' : lastSegDelta <= 0 ? 'ahead' : 'behind';

  return { rows, timerTone, prevSegText, prevSegTone };
}

/** Merges achieved milestone times from a run into `records`, returning whether any PB or best segment improved. */
export function mergeRecords(
  records: SpeedrunRecords,
  metas: readonly MilestoneMeta[],
  runTimesSec: readonly (number | null)[],
): boolean {
  let changed = false;
  let prevTime = 0;
  for (const m of metas) {
    const t = runTimesSec[m.index];
    if (t === null || !Number.isFinite(t) || t < 0) continue;
    const oldPb = records.pb[m.id];
    if (oldPb === undefined || t < oldPb - 0.01) {
      records.pb[m.id] = Number(t.toFixed(2));
      changed = true;
    }
    const seg = Math.max(0, t - prevTime);
    const oldSeg = records.bestSeg[m.id];
    if (oldSeg === undefined || seg < oldSeg - 0.01) {
      records.bestSeg[m.id] = Number(seg.toFixed(2));
      changed = true;
    }
    prevTime = t;
  }
  return changed;
}

export class SpeedrunStore {
  readonly settings: SpeedrunSettings;
  readonly records: SpeedrunRecords;
  private readonly listeners = new Set<() => void>();

  constructor(worldId: string) {
    this.settings = loadSettings();
    this.records = loadRecords();
    if (worldId && !this.records.seenWorlds.includes(worldId)) {
      this.records.seenWorlds.push(worldId);
      if (this.records.seenWorlds.length > 500) this.records.seenWorlds.shift();
      this.records.runs = Math.max(this.records.runs + 1, this.records.seenWorlds.length);
      this.saveRecords();
    }
  }

  subscribe(fn: () => void): () => void {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  updateSettings(patch: Partial<SpeedrunSettings>): void {
    Object.assign(this.settings, patch);
    this.settings.opacity = Math.round(Math.min(100, Math.max(40, this.settings.opacity)));
    this.saveSettings();
    this.notify();
  }

  resetSettings(): void {
    Object.assign(this.settings, { ...DEFAULT_SETTINGS, selected: [...DEFAULT_SETTINGS.selected] });
    this.saveSettings();
    this.notify();
  }

  recordRun(metas: readonly MilestoneMeta[], runTimesSec: readonly (number | null)[]): boolean {
    if (!mergeRecords(this.records, metas, runTimesSec)) return false;
    this.saveRecords();
    this.notify();
    return true;
  }

  clearRecords(): void {
    this.records.pb = {};
    this.records.bestSeg = {};
    this.saveRecords();
    this.notify();
  }

  private saveSettings(): void {
    try {
      localStorage.setItem(SETTINGS_KEY, JSON.stringify(this.settings));
    } catch {
      // Storage unavailable.
    }
  }

  private saveRecords(): void {
    try {
      localStorage.setItem(RECORDS_KEY, JSON.stringify(this.records));
    } catch {
      // Storage unavailable.
    }
  }

  private notify(): void {
    for (const fn of this.listeners) fn();
  }
}

function loadSettings(): SpeedrunSettings {
  const out: SpeedrunSettings = { ...DEFAULT_SETTINGS, selected: [...DEFAULT_SETTINGS.selected] };
  try {
    const raw = JSON.parse(localStorage.getItem(SETTINGS_KEY) ?? 'null') as Record<string, unknown> | null;
    if (!raw || typeof raw !== 'object') return out;
    if (typeof raw.enabled === 'boolean') out.enabled = raw.enabled;
    if (typeof raw.title === 'string' && raw.title.trim()) out.title = raw.title.slice(0, 48);
    if (typeof raw.subtitle === 'string') out.subtitle = raw.subtitle.slice(0, 48);
    if (typeof raw.position === 'string' && CORNERS.includes(raw.position as OverlayCorner)) {
      out.position = raw.position as OverlayCorner;
    }
    if (typeof raw.opacity === 'number' && Number.isFinite(raw.opacity)) {
      out.opacity = Math.round(Math.min(100, Math.max(40, raw.opacity)));
    }
    if (typeof raw.compact === 'boolean') out.compact = raw.compact;
    if (typeof raw.showIcons === 'boolean') out.showIcons = raw.showIcons;
    if (typeof raw.showDeltas === 'boolean') out.showDeltas = raw.showDeltas;
    if (typeof raw.showDecimals === 'boolean') out.showDecimals = raw.showDecimals;
    if (typeof raw.showPrevSegment === 'boolean') out.showPrevSegment = raw.showPrevSegment;
    if (typeof raw.autoSavePb === 'boolean') out.autoSavePb = raw.autoSavePb;
    if (Array.isArray(raw.selected)) {
      const ids = raw.selected.filter((x): x is string => typeof x === 'string');
      if (ids.length > 0) out.selected = ids;
    }
  } catch {
    // Ignore corrupt localStorage.
  }
  return out;
}

function loadRecords(): SpeedrunRecords {
  const out: SpeedrunRecords = { pb: {}, bestSeg: {}, runs: 0, seenWorlds: [] };
  try {
    const raw = JSON.parse(localStorage.getItem(RECORDS_KEY) ?? 'null') as Record<string, unknown> | null;
    if (!raw || typeof raw !== 'object') return out;
    if (raw.pb && typeof raw.pb === 'object') {
      for (const [k, v] of Object.entries(raw.pb as Record<string, unknown>)) {
        if (typeof v === 'number' && Number.isFinite(v) && v >= 0) out.pb[k] = v;
      }
    }
    if (raw.bestSeg && typeof raw.bestSeg === 'object') {
      for (const [k, v] of Object.entries(raw.bestSeg as Record<string, unknown>)) {
        if (typeof v === 'number' && Number.isFinite(v) && v >= 0) out.bestSeg[k] = v;
      }
    }
    if (typeof raw.runs === 'number' && Number.isFinite(raw.runs) && raw.runs >= 0) out.runs = Math.floor(raw.runs);
    if (Array.isArray(raw.seenWorlds)) {
      out.seenWorlds = raw.seenWorlds.filter((x): x is string => typeof x === 'string').slice(-500);
    }
  } catch {
    // Ignore corrupt localStorage.
  }
  return out;
}
