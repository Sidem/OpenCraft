// Pure TypeScript data types, snapshot parser, and pipeline segment math for the early-game quest system
// (`api/quests.rs`, `ui/quest-pipeline.ts`, `ui/quest-hud.ts`, `ui/quest-journal.ts`).
// No DOM or wasm imports so `web/test/quests.test.mjs` can unit-test every calculation directly under Node.

export interface QuestChapter {
  index: number;
  title: string;
  subtitle: string;
  accent: string;
}

export interface PipelineItemCount {
  item: number;
  have: number;
  need: number;
}

export interface QuestPipeline {
  label: string;
  goal: number;
  builtUnits: number;
  partsUnits: number;
  ingotUnits: number;
  rawUnits: number;
  rawItem: number;
  rawHave: number;
  ingotItem: number;
  ingotHave: number;
  parts: PipelineItemCount[];
  targets: PipelineItemCount[];
  actionHint: string;
  backpackReady: number;
  remoteReady: number;
}

export interface QuestObjective {
  label: string;
  cur: number;
  target: number;
  done: boolean;
  icon: number;
}

export interface QuestSnap {
  id: number;
  chapter: number;
  icon: number;
  done: boolean;
  title: string;
  subtitle: string;
  blurb: string;
  nextAction: string;
  contextHint: string;
  bearing: string;
  unlocks: number[];
  pipelines: QuestPipeline[];
  objectives: QuestObjective[];
}

export interface PipelineSegments {
  total: number;
  ready: number;
  remaining: number;
  builtPct: number;
  partsPct: number;
  ingotsPct: number;
  rawPct: number;
  acquiredPct: number;
  isAcquired: boolean;
  isReady: boolean;
  isBuilt: boolean;
  needsCollect: boolean;
}

/** Parses `game.quest_chapter_meta(index)` (`"title\tsubtitle\taccent"`). */
export function parseChapterMeta(index: number, raw: string): QuestChapter {
  const [title = '', subtitle = '', accent = '#fa9549'] = raw.split('\t');
  return { index, title, subtitle, accent };
}

function parseItemCounts(csv: string): PipelineItemCount[] {
  if (!csv) return [];
  return csv
    .split(',')
    .filter(Boolean)
    .map((tok) => {
      const [item, have, need] = tok.split(':').map(Number);
      return { item, have, need };
    });
}

/** Parses `game.quest_snapshot(id)` structured `M` / `A` / `P` / `O` lines into a typed snapshot. */
export function parseQuestSnapshot(raw: string): QuestSnap | null {
  if (!raw.trim()) return null;
  let snap: QuestSnap | null = null;
  for (const line of raw.split('\n')) {
    if (!line) continue;
    const cols = line.split('\t');
    const kind = cols[0];
    if (kind === 'M' && cols.length >= 9) {
      const unlocks = cols[8]
        ? cols[8]
            .split(',')
            .map((v) => Number(v))
            .filter((n) => Number.isFinite(n) && n > 0)
        : [];
      snap = {
        id: Number(cols[1]),
        chapter: Number(cols[2]),
        icon: Number(cols[3]),
        done: cols[4] === '1',
        title: cols[5],
        subtitle: cols[6],
        blurb: cols[7],
        nextAction: '',
        contextHint: '',
        bearing: '',
        unlocks,
        pipelines: [],
        objectives: [],
      };
    } else if (kind === 'A' && snap && cols.length >= 4) {
      snap.nextAction = cols[1] ?? '';
      snap.contextHint = cols[2] ?? '';
      snap.bearing = cols[3] ?? '';
    } else if (kind === 'P' && snap && cols.length >= 14) {
      const builtUnits = Number(cols[3]);
      const partsUnits = Number(cols[4]);
      const ingotUnits = Number(cols[5]);
      const rawUnits = Number(cols[6]);
      const ingotItem = Number(cols[9]);
      const globalReady = ingotItem > 0 ? builtUnits + partsUnits + ingotUnits : builtUnits + partsUnits + ingotUnits + rawUnits;
      const backpackReady = cols.length >= 15 ? Number(cols[14]) : globalReady;
      const remoteReady = cols.length >= 16 ? Number(cols[15]) : 0;
      snap.pipelines.push({
        label: cols[1],
        goal: Number(cols[2]),
        builtUnits,
        partsUnits,
        ingotUnits,
        rawUnits,
        rawItem: Number(cols[7]),
        rawHave: Number(cols[8]),
        ingotItem,
        ingotHave: Number(cols[10]),
        parts: parseItemCounts(cols[11]),
        targets: parseItemCounts(cols[12]),
        actionHint: cols[13],
        backpackReady,
        remoteReady,
      });
    } else if (kind === 'O' && snap && cols.length >= 6) {
      snap.objectives.push({
        cur: Number(cols[1]),
        target: Number(cols[2]),
        done: cols[3] === '1',
        icon: Number(cols[4]),
        label: cols[5],
      });
    }
  }
  return snap;
}

/** Computes clamped 0..100 segment widths for a multi-stage processing pipeline bar. */
export function pipelineSegments(p: QuestPipeline): PipelineSegments {
  const goal = Math.max(1, p.goal);
  const built = Math.min(goal, Math.max(0, p.builtUnits));
  const parts = Math.min(goal - built, Math.max(0, p.partsUnits));
  const ingots = Math.min(goal - built - parts, Math.max(0, p.ingotUnits));
  const raw = Math.min(goal - built - parts - ingots, Math.max(0, p.rawUnits));
  const total = built + parts + ingots + raw;
  const ready = p.ingotItem > 0 ? built + parts + ingots : total;
  const pct = (n: number) => Math.round((n / goal) * 1000) / 10;
  return {
    total,
    ready,
    remaining: Math.max(0, goal - total),
    builtPct: pct(built),
    partsPct: pct(parts),
    ingotsPct: pct(ingots),
    rawPct: pct(raw),
    acquiredPct: pct(total),
    isAcquired: total >= p.goal,
    isReady: ready >= p.goal,
    isBuilt: built >= p.goal,
    needsCollect: p.remoteReady > 0 && p.backpackReady < p.goal,
  };
}

/** Overall 0..1 progress fraction of a quest across all of its objectives. */
export function questProgressFraction(q: QuestSnap): number {
  if (q.done) return 1;
  if (q.objectives.length === 0) return 0;
  let sum = 0;
  for (const o of q.objectives) {
    sum += o.done ? 1 : Math.min(1, o.cur / Math.max(1, o.target));
  }
  return sum / q.objectives.length;
}
