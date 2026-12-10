// Vertical geological cross-section cutaway for the Site Grader Flooring & Depth editor (ui/grader-floors.ts).
// Renders grade 0 down to `-maxDepth` with per-block sampled tones, bevel seams, thickness tags, and hatched
// natural terrain below. Clicking a stratum selects it; clicking the untouched natural zone adds a sub-layer.

import { h } from './dom';

export interface ProfileLayer {
  block: number;
  depth: number;
}

const SKY_H = 28;
const CANVAS_W = 156;
const CANVAS_H = 296;

export class GraderFloorProfile {
  readonly el = h('div', 'gf-profile-wrap');
  private readonly canvas = document.createElement('canvas');
  private readonly ctx: CanvasRenderingContext2D;
  private readonly sampleCache = new Map<number, { fill: string; hi: string; lo: string }>();
  private layers: ProfileLayer[] = [];
  private selectedIdx = 0;
  private hoverBand = -1;

  constructor(
    private readonly maxDepth: number,
    private readonly icon: (item: number) => HTMLCanvasElement,
    private readonly itemForBlock: (block: number) => number,
    private readonly onSelectLayer: (index: number) => void,
    private readonly onAddLayer: () => void,
  ) {
    this.canvas.className = 'gf-profile';
    this.canvas.width = CANVAS_W;
    this.canvas.height = CANVAS_H;
    this.ctx = this.canvas.getContext('2d')!;
    this.el.append(this.canvas);
    this.bindPointer();
  }

  /** Repaints the vertical cross-section for `layers` with `selectedIdx` highlighted. */
  render(layers: ProfileLayer[], selectedIdx: number): void {
    this.layers = layers;
    this.selectedIdx = selectedIdx;
    this.paint();
  }

  private paint(): void {
    const ctx = this.ctx;
    const w = this.canvas.width;
    const hPx = this.canvas.height;
    const bandH = (hPx - SKY_H - 6) / this.maxDepth;

    // Sky header & ground datum line.
    const sky = ctx.createLinearGradient(0, 0, 0, SKY_H);
    sky.addColorStop(0, '#0c1220');
    sky.addColorStop(1, '#162033');
    ctx.fillStyle = sky;
    ctx.fillRect(0, 0, w, SKY_H);

    ctx.fillStyle = '#94a3b8';
    ctx.font = '600 17px ui-monospace, monospace';
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'left';
    ctx.fillText('GRADE', 10, SKY_H * 0.5);
    ctx.fillStyle = '#fbbf24';
    ctx.textAlign = 'right';
    ctx.fillText('0m', w - 10, SKY_H * 0.5);

    // Map each depth band `0..maxDepth` to its owning layer index (-1 = natural ground).
    const owner: number[] = new Array(this.maxDepth).fill(-1);
    let cursor = 0;
    this.layers.forEach((layer, idx) => {
      for (let k = 0; k < layer.depth && cursor < this.maxDepth; k++, cursor++) owner[cursor] = idx;
    });

    ctx.fillStyle = '#141923';
    ctx.fillRect(0, SKY_H, w, hPx - SKY_H);

    for (let d = 0; d < this.maxDepth; d++) {
      const y = SKY_H + d * bandH;
      const layerIdx = owner[d];
      if (layerIdx >= 0) {
        const c = this.blockColors(this.layers[layerIdx].block);
        ctx.fillStyle = c.fill;
        ctx.fillRect(4, y, w - 8, bandH);
        ctx.fillStyle = c.hi;
        ctx.fillRect(4, y, w - 8, 2);
        ctx.fillStyle = c.lo;
        ctx.fillRect(4, y + bandH - 2, w - 8, 2);
        ctx.fillStyle = 'rgba(0,0,0,0.22)';
        const cols = 4;
        const stepX = (w - 8) / cols;
        const stag = (d % 2) * (stepX * 0.5);
        for (let k = 1; k <= cols; k++) {
          const sx = 4 + ((k * stepX + stag) % (w - 8));
          ctx.fillRect(Math.round(sx), y + 2, 2, bandH - 4);
        }
      } else {
        ctx.fillStyle = d === 0 ? '#2b4a2b' : d < 3 ? '#25211f' : '#1b2029';
        ctx.fillRect(4, y, w - 8, bandH);
        ctx.strokeStyle = 'rgba(255,255,255,0.05)';
        ctx.lineWidth = 1.5;
        ctx.beginPath();
        ctx.moveTo(6, y + bandH - 2);
        ctx.lineTo(w - 6, y + 2);
        ctx.stroke();
      }
      if (d === this.hoverBand) {
        ctx.fillStyle = 'rgba(255,255,255,0.12)';
        ctx.fillRect(4, y, w - 8, bandH);
      }
      ctx.fillStyle = 'rgba(0,0,0,0.34)';
      ctx.fillRect(4, y + bandH - 1, w - 8, 1);
    }

    // Active stratum frames & thickness badges.
    let yCursor = 0;
    this.layers.forEach((layer, idx) => {
      const y0 = SKY_H + yCursor * bandH;
      const sh = layer.depth * bandH;
      yCursor += layer.depth;
      const sel = idx === this.selectedIdx;
      ctx.strokeStyle = sel ? '#fbbf24' : 'rgba(255,255,255,0.26)';
      ctx.lineWidth = sel ? 3 : 1.5;
      ctx.strokeRect(5, y0 + 1, w - 10, sh - 2);

      const label = `×${layer.depth}`;
      ctx.font = '700 17px ui-monospace, monospace';
      const tw = ctx.measureText(label).width + 12;
      const px = w - tw - 10;
      const py = y0 + (sh - 20) * 0.5;
      ctx.fillStyle = sel ? 'rgba(15, 20, 30, 0.88)' : 'rgba(10, 14, 21, 0.72)';
      ctx.fillRect(px, py, tw, 20);
      ctx.fillStyle = sel ? '#fde047' : '#e2e8f0';
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.fillText(label, px + tw * 0.5, py + 10.5);
    });

    // Label untouched natural terrain below the paved depth.
    const total = this.layers.reduce((sum, l) => sum + l.depth, 0);
    if (total < this.maxDepth) {
      const natY0 = SKY_H + total * bandH;
      const natH = (this.maxDepth - total) * bandH;
      if (natH >= 28) {
        ctx.fillStyle = 'rgba(148, 163, 184, 0.72)';
        ctx.font = '600 16px ui-sans-serif, system-ui, sans-serif';
        ctx.textAlign = 'center';
        ctx.textBaseline = 'middle';
        ctx.fillText('Natural', w * 0.5, natY0 + natH * 0.5);
      }
    }

    // Crisp amber grade-plane datum line across the top surface.
    ctx.fillStyle = '#fbbf24';
    ctx.fillRect(0, SKY_H - 2, w, 3);
  }

  private bindPointer(): void {
    const bandAt = (e: MouseEvent): number => {
      const rect = this.canvas.getBoundingClientRect();
      if (rect.height <= 0) return -1;
      const py = ((e.clientY - rect.top) / rect.height) * this.canvas.height;
      const bandH = (this.canvas.height - SKY_H - 6) / this.maxDepth;
      const b = Math.floor((py - SKY_H) / bandH);
      return b >= 0 && b < this.maxDepth ? b : -1;
    };

    this.canvas.addEventListener('pointermove', (e) => {
      const b = bandAt(e);
      if (b !== this.hoverBand) {
        this.hoverBand = b;
        this.paint();
      }
    });
    this.canvas.addEventListener('pointerleave', () => {
      if (this.hoverBand !== -1) {
        this.hoverBand = -1;
        this.paint();
      }
    });
    this.canvas.addEventListener('click', (e) => {
      const b = bandAt(e);
      if (b < 0) return;
      let cursor = 0;
      for (let i = 0; i < this.layers.length; i++) {
        if (b < cursor + this.layers[i].depth) {
          this.onSelectLayer(i);
          return;
        }
        cursor += this.layers[i].depth;
      }
      this.onAddLayer();
    });
  }

  /** Samples authentic fill/highlight/shadow tones directly from the block's rendered icon canvas. */
  private blockColors(block: number): { fill: string; hi: string; lo: string } {
    const cached = this.sampleCache.get(block);
    if (cached) return cached;
    const item = this.itemForBlock(block);
    let r = 130;
    let g = 138;
    let b = 150;
    if (item > 0) {
      const data = this.icon(item).getContext('2d')?.getImageData(18, 18, 28, 28).data;
      if (data) {
        let sr = 0;
        let sg = 0;
        let sb = 0;
        let n = 0;
        for (let i = 0; i < data.length; i += 4) {
          if (data[i + 3] > 200) {
            sr += data[i];
            sg += data[i + 1];
            sb += data[i + 2];
            n++;
          }
        }
        if (n > 0) {
          r = Math.round(sr / n);
          g = Math.round(sg / n);
          b = Math.round(sb / n);
        }
      }
    }
    const clamp = (v: number) => Math.max(0, Math.min(255, Math.round(v)));
    const entry = {
      fill: `rgb(${r},${g},${b})`,
      hi: `rgb(${clamp(r + 28)},${clamp(g + 28)},${clamp(b + 28)})`,
      lo: `rgb(${clamp(r - 32)},${clamp(g - 32)},${clamp(b - 32)})`,
    };
    this.sampleCache.set(block, entry);
    return entry;
  }
}
