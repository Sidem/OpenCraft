// Visual Resource Processing Pipeline component (`ui/quest-pipeline.css`): renders a multi-stage segmented
// progress bar (Built -> Optional Parts -> Smelted Ingots -> Raw Ore) with an isometric item-flow strip underneath
// showing live resource counts (`Raw Ore › Smelted Ingots › Built Targets`). Shared by the HUD card and Quest Journal.

import './quest-pipeline.css';
import { h } from './dom';
import { pipelineSegments, type QuestPipeline } from './quest-model';
import { richText } from './tip-text';

const ICON_PX = 64;

function iconCanvas(icon: (id: number) => HTMLCanvasElement, item: number, cls: string): HTMLCanvasElement {
  const c = h('canvas', cls);
  c.width = c.height = ICON_PX;
  c.getContext('2d')!.drawImage(icon(item), 0, 0);
  return c;
}

/** Builds a visual resource-processing pipeline block (compact for HUD, expanded with legend for Journal). */
export function renderPipeline(
  p: QuestPipeline,
  icon: (id: number) => HTMLCanvasElement,
  itemName: (id: number) => string,
  compact: boolean,
): HTMLElement {
  const seg = pipelineSegments(p);
  const wrap = h('div', `qp-card${compact ? ' qp-compact' : ''}${seg.isReady ? ' qp-done' : ''}`);

  // Header: title, live acquired/goal count, and smart next-step hint chip.
  const head = h('div', 'qp-head');
  const title = h('span', 'qp-label', p.label);
  const right = h('span', 'qp-meta');
  const count = h('span', `qp-count${seg.isReady && !seg.needsCollect ? ' qp-count-ok' : ''}`, `${seg.total}/${p.goal}`);
  const readyToCraft = p.actionHint === 'Ready in [E]';
  const hint = h('span', `qp-hint${seg.isBuilt ? ' qp-hint-ok' : readyToCraft ? ' qp-hint-ready' : ''}`);
  richText(hint, seg.isBuilt ? 'Built ✓' : p.actionHint);
  right.append(count, hint);
  head.append(title, right);

  // Stacked processing bar (Built -> Parts if held -> Smelted Ingots -> Raw Ore).
  const track = h('div', 'qp-track');
  track.title =
    `${p.label}: ${seg.total}/${p.goal} acquired` +
    (p.ingotItem > 0
      ? ` (${p.builtUnits} built, ${p.ingotUnits + p.partsUnits} smelted/ready, ${p.rawUnits} raw ore)`
      : ` (${p.builtUnits} built, ${p.rawUnits} in stock)`);
  const addSeg = (cls: string, pct: number, label: string) => {
    if (pct <= 0) return;
    const s = h('div', `qp-seg ${cls}`);
    s.style.width = `${pct}%`;
    s.title = label;
    track.append(s);
  };
  addSeg('qp-seg-built', seg.builtPct, `Built: ${p.builtUnits}`);
  addSeg('qp-seg-parts', seg.partsPct, `Parts already crafted: ${p.partsUnits}`);
  addSeg('qp-seg-ingots', seg.ingotsPct, `Smelted ingots: ${p.ingotUnits}`);
  addSeg('qp-seg-raw', seg.rawPct, p.ingotItem > 0 ? `Raw ore: ${p.rawUnits}` : `Collected: ${p.rawUnits}`);

  // Isometric icon stage-flow strip: Ore -> Ingot -> (Parts only if already held) -> Built Targets.
  const flow = h('div', 'qp-flow');
  const stages: HTMLElement[] = [];

  // Stage 1: Raw material (Ore or Stone)
  stages.push(
    stageChip(
      'raw',
      icon,
      [{ item: p.rawItem, text: String(p.rawHave), title: `${itemName(p.rawItem)}: ${p.rawHave}` }],
      p.rawHave > 0,
      compact ? '' : p.ingotItem > 0 ? 'Ore' : 'Collected',
    ),
  );

  // Stage 2: Smelted Ingot (for metals)
  if (p.ingotItem > 0) {
    stages.push(
      stageChip(
        'ingots',
        icon,
        [{ item: p.ingotItem, text: String(p.ingotHave), title: `${itemName(p.ingotItem)}: ${p.ingotHave}` }],
        p.ingotHave > 0,
        compact ? '' : 'Ingots',
      ),
    );
  }

  // Optional Parts chip ONLY when the player already holds intermediate parts (hand-crafting auto-makes them).
  if (p.partsUnits > 0) {
    const heldParts = p.parts
      .filter((pt) => pt.have > 0)
      .map((pt) => ({
        item: pt.item,
        text: String(pt.have),
        title: `${itemName(pt.item)}: ${pt.have} in stock (counted toward goal)`,
      }));
    if (heldParts.length > 0) {
      stages.push(stageChip('parts', icon, heldParts, true, compact ? '' : 'Parts'));
    }
  }

  // Stage 3: Final Built Target(s) (e.g. 3× Miner Mk1 & 1× Coal Generator)
  if (p.targets.length > 0) {
    const tItems = p.targets.map((t) => ({
      item: t.item,
      text: `${Math.min(t.have, t.need)}/${t.need}`,
      title: `${itemName(t.item)}: ${t.have} / ${t.need}`,
    }));
    const anyBuilt = p.targets.some((t) => t.have > 0);
    stages.push(stageChip('built', icon, tItems, anyBuilt, compact ? '' : 'Built'));
  }

  stages.forEach((st, idx) => {
    if (idx > 0) flow.append(h('span', 'qp-arrow', '›'));
    flow.append(st);
  });

  wrap.append(head, track, flow);

  // Full Journal mode adds a crisp color legend explaining the bar segments.
  if (!compact) {
    const leg = h('div', 'qp-legend');
    const addLeg = (cls: string, text: string, val: number) => {
      const item = h('span', `qp-leg-item${val > 0 ? ' qp-leg-on' : ''}`);
      item.append(h('i', `qp-dot ${cls}`), h('span', '', `${text} ${val}`));
      leg.append(item);
    };
    addLeg('qp-dot-built', 'Built', p.builtUnits);
    if (p.partsUnits > 0) addLeg('qp-dot-parts', 'Parts', p.partsUnits);
    if (p.ingotItem > 0) addLeg('qp-dot-ingots', 'Ingots', p.ingotUnits);
    addLeg('qp-dot-raw', p.ingotItem > 0 ? 'Raw Ore' : 'In Stock', p.rawUnits);
    if (p.remoteReady > 0) {
      leg.append(h('span', 'qp-leg-rem', `· ${p.backpackReady} pack, ${p.remoteReady} remote`));
    } else if (seg.remaining > 0) {
      leg.append(h('span', 'qp-leg-rem', `· ${seg.remaining} left`));
    }
    wrap.append(leg);
  }

  return wrap;
}

interface ChipItem {
  item: number;
  text: string;
  title: string;
}

function stageChip(
  kind: 'raw' | 'ingots' | 'parts' | 'built',
  icon: (id: number) => HTMLCanvasElement,
  items: ChipItem[],
  active: boolean,
  caption: string,
): HTMLElement {
  const chip = h('div', `qp-stage qp-stage-${kind}${active ? ' qp-stage-on' : ''}`);
  const row = h('div', 'qp-stage-row');
  row.append(h('i', `qp-dot qp-dot-${kind}`));
  for (const it of items) {
    const unit = h('span', 'qp-unit');
    unit.title = it.title;
    unit.append(iconCanvas(icon, it.item, 'qp-ico'), h('span', 'qp-val', it.text));
    row.append(unit);
  }
  chip.append(row);
  if (caption) chip.append(h('span', 'qp-cap', caption));
  return chip;
}
