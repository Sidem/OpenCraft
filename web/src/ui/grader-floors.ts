// Interactive multi-layer Flooring & Depth editor for the Site Grader Console (ui/grader.ts).
// Combines the vertical ground cross-section (`grader-profile.ts`) with quick presets (Natural, 1× Concrete,
// 1 Stone + 5 Dirt), an editable top-to-bottom stratum stack, and a compact 4×2 block material palette.
// Pure DOM; holds no game state beyond the currently selected layer index for editing.

import './grader-floors.css';
import type { Game } from '../wasm/engine.js';
import { button, h } from './dom';
import { GraderFloorProfile } from './grader-profile';

const ICON_PX = 64;

export interface FloorLayer {
  block: number;
  depth: number;
}

interface FloorPreset {
  label: string;
  tone?: 'nat';
  layers: FloorLayer[];
}

export class GraderFloorsEditor {
  readonly el = h('section', 'gr-card');
  private readonly meta = h('span', 'gr-card-meta', 'Natural · keep ground');
  private readonly presetBtns: { preset: FloorPreset; el: HTMLButtonElement }[];
  private readonly profile: GraderFloorProfile;
  private readonly stackCol = h('div', 'gf-stack-col');
  private readonly paletteLabel = h('span', '', 'Pick a block to pave');
  private readonly paletteHint = h('span', '', '');
  private readonly swatchBtns: { block: number; el: HTMLButtonElement }[];

  private readonly solidChoices: number[];
  private layers: FloorLayer[] = [];
  private selectedIdx = 0;
  private areaTiles = 342;
  private stockByBlock = new Map<number, number>();
  private drawnKey = '';

  constructor(
    private readonly game: Game,
    private readonly maxDepth: number,
    private readonly maxLayers: number,
    private readonly icon: (item: number) => HTMLCanvasElement,
    private readonly itemForBlock: (block: number) => number,
    private readonly onChange: (layers: FloorLayer[]) => void,
  ) {
    this.solidChoices = Array.from(game.grader_floors()).filter((b) => b !== 0);

    const findBlock = (name: string) =>
      this.solidChoices.find((b) => game.block_name(b).toLowerCase() === name.toLowerCase()) ?? 0;
    const concrete = findBlock('Concrete') || this.solidChoices[0] || 0;
    const stone = findBlock('Stone') || concrete;
    const dirt = findBlock('Dirt') || concrete;

    const presets: FloorPreset[] = [
      { label: 'Natural', tone: 'nat', layers: [] },
      { label: `1× ${shortBlockName(game.block_name(concrete))}`, layers: concrete ? [{ block: concrete, depth: 1 }] : [] },
      {
        label: `1 ${shortBlockName(game.block_name(stone))} + 5 ${shortBlockName(game.block_name(dirt))}`,
        layers: stone && dirt ? [{ block: stone, depth: 1 }, { block: dirt, depth: 5 }] : [],
      },
    ];

    const head = h('div', 'gr-card-head');
    head.append(h('h3', 'gr-card-title', 'Flooring & Depth'), this.meta);

    const presetBar = h('div', 'gf-presets');
    this.presetBtns = presets.map((preset) => {
      const btn = button('gf-preset', preset.label, () => {
        this.selectedIdx = 0;
        this.commit(preset.layers.map((l) => ({ ...l })));
      });
      if (preset.tone) btn.dataset.tone = preset.tone;
      presetBar.append(btn);
      return { preset, el: btn };
    });

    this.profile = new GraderFloorProfile(
      maxDepth,
      icon,
      itemForBlock,
      (idx) => {
        this.selectedIdx = idx;
        this.drawnKey = '';
        this.update(this.layers, this.areaTiles, this.stockByBlock);
      },
      () => this.addLayerBelow(),
    );

    const stage = h('div', 'gf-stage');
    stage.append(this.profile.el, this.stackCol);

    const palHead = h('div', 'gf-palette-head');
    palHead.append(this.paletteLabel, this.paletteHint);

    const palette = h('div', 'gf-palette');
    this.swatchBtns = this.solidChoices.map((block) => {
      const fullName = game.block_name(block);
      const btn = button('gf-swatch', '', () => this.pickBlock(block));
      btn.title = `${fullName} — assign to selected layer`;
      const item = this.itemForBlock(block);
      if (item > 0) btn.append(this.iconCanvas(item, 'gf-swatch-icon'));
      btn.append(h('span', 'gf-swatch-name', shortBlockName(fullName)));
      palette.append(btn);
      return { block, el: btn };
    });

    this.el.append(head, presetBar, stage, palHead, palette);
  }

  /** Syncs the editor UI when grader settings, site dimensions, or intake buffer counts change. */
  update(layers: FloorLayer[], areaTiles: number, stockByBlock: Map<number, number>): void {
    const stockKey = Array.from(stockByBlock.entries())
      .sort((a, b) => a[0] - b[0])
      .map(([b, n]) => `${b}:${n}`)
      .join(',');
    const layerKey = layers.map((l) => `${l.block}x${l.depth}`).join('|');
    const key = `${layerKey}#${areaTiles}#${stockKey}#${this.selectedIdx}`;
    if (key === this.drawnKey) return;
    this.drawnKey = key;

    this.layers = layers.map((l) => ({ ...l }));
    this.areaTiles = areaTiles;
    this.stockByBlock = stockByBlock;
    if (this.layers.length === 0) this.selectedIdx = 0;
    else if (this.selectedIdx >= this.layers.length) this.selectedIdx = this.layers.length - 1;

    this.renderControls();
    this.profile.render(this.layers, this.selectedIdx);
  }

  private totalDepth(list: FloorLayer[] = this.layers): number {
    return list.reduce((sum, l) => sum + l.depth, 0);
  }

  private commit(next: FloorLayer[]): void {
    const clean: FloorLayer[] = [];
    let used = 0;
    for (const l of next) {
      if (clean.length >= this.maxLayers || used >= this.maxDepth) break;
      if (l.block <= 0 || l.depth <= 0) continue;
      const d = Math.min(l.depth, this.maxDepth - used);
      clean.push({ block: l.block, depth: d });
      used += d;
    }
    if (this.selectedIdx >= clean.length) this.selectedIdx = Math.max(0, clean.length - 1);
    this.drawnKey = '';
    this.onChange(clean);
  }

  private pickBlock(block: number): void {
    if (this.layers.length === 0) {
      this.selectedIdx = 0;
      this.commit([{ block, depth: 1 }]);
      return;
    }
    const next = this.layers.map((l) => ({ ...l }));
    next[Math.min(this.selectedIdx, next.length - 1)].block = block;
    this.commit(next);
  }

  private addLayerBelow(): void {
    const used = this.totalDepth();
    if (this.layers.length >= this.maxLayers || used >= this.maxDepth) return;
    const prev = this.layers[this.layers.length - 1]?.block ?? 0;
    const dirt = this.solidChoices.find((b) => this.game.block_name(b).toLowerCase() === 'dirt') ?? 0;
    const stone = this.solidChoices.find((b) => this.game.block_name(b).toLowerCase() === 'stone') ?? 0;
    const fallback = this.solidChoices.find((b) => b !== prev) ?? this.solidChoices[0] ?? 0;
    const nextBlock = prev !== dirt && dirt ? dirt : prev !== stone && stone ? stone : fallback;
    if (!nextBlock) return;
    const next = [...this.layers.map((l) => ({ ...l })), { block: nextBlock, depth: 1 }];
    this.selectedIdx = next.length - 1;
    this.commit(next);
  }

  private renderControls(): void {
    const total = this.totalDepth();
    this.meta.textContent = total === 0
      ? 'Natural · keep ground'
      : `${total} / ${this.maxDepth} deep · ${(this.areaTiles * total).toLocaleString()} blk`;

    for (const { preset, el } of this.presetBtns) {
      const match =
        preset.layers.length === this.layers.length &&
        preset.layers.every((p, i) => p.block === this.layers[i].block && p.depth === this.layers[i].depth);
      el.classList.toggle('active', match);
    }

    this.stackCol.textContent = '';
    if (this.layers.length === 0) {
      const card = h('div', 'gf-natural-card');
      const badge = h('div', 'gf-nat-badge');
      badge.append(h('span', 'gf-nat-swatch'), 'Keep ground as-is');
      const sub = h('div', 'gf-nat-sub', 'Cuts hills & fills hollows without replacing natural terrain');
      card.append(badge, sub, button('gf-add-btn', '+ Add surface layer', () => this.addLayerBelow()));
      this.stackCol.append(card);
    } else {
      let depthCursor = 0;
      this.layers.forEach((layer, idx) => {
        const startD = depthCursor;
        const endD = depthCursor + layer.depth - 1;
        depthCursor += layer.depth;
        this.stackCol.append(this.buildRow(layer, idx, startD, endD, total));
      });
      const rem = this.maxDepth - total;
      if (this.layers.length < this.maxLayers && rem > 0) {
        const addBtn = button('gf-add-btn', '', () => this.addLayerBelow());
        addBtn.append(h('span', '', '+ Add layer below'), h('span', 'gf-add-left', `${rem}m left`));
        this.stackCol.append(addBtn);
      }
    }

    const active = this.layers[this.selectedIdx];
    if (!active) {
      this.paletteLabel.textContent = 'Click any block to pave top layer';
      this.paletteHint.textContent = '';
    } else {
      this.paletteLabel.textContent = `${this.selectedIdx === 0 ? 'Layer 1 (Top)' : `Layer ${this.selectedIdx + 1}`} material`;
      this.paletteHint.textContent = `${(this.areaTiles * active.depth).toLocaleString()} blk`;
    }
    for (const s of this.swatchBtns) s.el.classList.toggle('active', active?.block === s.block);
  }

  private buildRow(layer: FloorLayer, idx: number, startD: number, endD: number, total: number): HTMLElement {
    const row = h('div', idx === this.selectedIdx ? 'gf-row selected' : 'gf-row');
    row.addEventListener('click', () => {
      if (this.selectedIdx !== idx) {
        this.selectedIdx = idx;
        this.drawnKey = '';
        this.update(this.layers, this.areaTiles, this.stockByBlock);
      }
    });

    const item = this.itemForBlock(layer.block);
    const iconEl = item > 0 ? this.iconCanvas(item, 'gf-row-icon') : h('span', 'gf-row-icon');
    const info = h('div', 'gf-row-info');
    const rangeLabel = startD === endD
      ? (startD === 0 ? 'Top' : `-${startD}m`)
      : (startD === 0 ? `0..-${endD}m` : `-${startD}..-${endD}m`);
    const stocked = this.stockByBlock.get(layer.block) ?? 0;
    const sub = h('span', 'gf-row-sub', stocked > 0 ? `${rangeLabel} · ${stocked} in` : rangeLabel);
    if (stocked > 0) sub.dataset.stocked = 'true';
    info.append(h('span', 'gf-row-name', shortBlockName(this.game.block_name(layer.block))), sub);

    const stepper = h('div', 'gf-stepper');
    const step = (delta: number, label: string, disabled: boolean, title: string) => {
      const btn = button('gf-step-btn', label, () => {
        if (disabled) return;
        const next = this.layers.map((l) => ({ ...l }));
        next[idx].depth += delta;
        this.commit(next);
      });
      btn.disabled = disabled;
      btn.title = title;
      btn.addEventListener('click', (e) => e.stopPropagation());
      return btn;
    };
    stepper.append(
      step(-1, '−', layer.depth <= 1, 'Decrease layer depth'),
      h('span', 'gf-depth-num', String(layer.depth)),
      step(1, '+', total >= this.maxDepth, 'Increase layer depth'),
    );

    const acts = h('div', 'gf-row-acts');
    if (this.layers.length > 1) {
      const move = (dir: -1 | 1, label: string, disabled: boolean, title: string) => {
        const btn = button('gf-mini-btn', label, () => {
          if (disabled) return;
          const next = this.layers.map((l) => ({ ...l }));
          [next[idx], next[idx + dir]] = [next[idx + dir], next[idx]];
          this.selectedIdx = idx + dir;
          this.commit(next);
        });
        btn.disabled = disabled;
        btn.title = title;
        btn.addEventListener('click', (e) => e.stopPropagation());
        return btn;
      };
      acts.append(
        move(-1, '↑', idx === 0, 'Move layer up'),
        move(1, '↓', idx >= this.layers.length - 1, 'Move layer down'),
      );
    }
    const del = button('gf-mini-btn gf-del', '×', () => {
      const next = this.layers.filter((_, i) => i !== idx);
      if (this.selectedIdx >= next.length) this.selectedIdx = Math.max(0, next.length - 1);
      this.commit(next);
    });
    del.title = 'Remove layer';
    del.addEventListener('click', (e) => e.stopPropagation());
    acts.append(del);

    row.append(iconEl, info, stepper, acts);
    return row;
  }

  private iconCanvas(item: number, cls: string): HTMLCanvasElement {
    const c = h('canvas', cls);
    c.width = c.height = ICON_PX;
    c.getContext('2d')!.drawImage(this.icon(item), 0, 0);
    return c;
  }
}

export function shortBlockName(name: string): string {
  return name.replace(' Bricks', ' Brk');
}
