// The quarry console's bird's-eye view (ui/quarry.ts): the ground round the quarry from above, turned so the quarry
// faces up the picture, read from `game.quarry_view` (layout in the engine's `quarry_view.rs`). Over it, the square
// the quarry will dig at the width being chosen, with its size and depth written in it, and the quarry itself with an
// arrow. One cell is one block; ground lower than the quarry shows darker, so the pit shows as it deepens.
// To mark something more on the view: draw it in `paint` after the cells.

import type { Game } from '../wasm/engine.js';
import { h } from './dom';

const REFRESH_MS = 500;
const CELL = 22;
const HEADER = 3;
const AMBER = '#fbbf24';

type Pos = [number, number, number];

export class QuarryView {
  readonly el = h('div', 'gr-map-frame qy-frame');
  private readonly canvas = h('canvas', 'gr-map-canvas');
  private readonly ctx: CanvasRenderingContext2D;
  private data: Uint8Array = new Uint8Array(0);
  private pos: Pos = [0, 0, 0];
  private readAt = 0;
  private drawn = '';

  constructor(private readonly game: Game) {
    this.ctx = this.canvas.getContext('2d')!;
    this.el.append(this.canvas);
  }

  /** Reads the ground now and then, and repaints when it, the width or the depth changes. */
  update(pos: Pos, width: number, depth: number, force: boolean): void {
    const now = performance.now();
    const moved = pos.some((v, i) => v !== this.pos[i]);
    if (force || moved || now - this.readAt >= REFRESH_MS) {
      this.pos = [...pos];
      this.data = this.game.quarry_view(...pos);
      this.readAt = now;
      this.drawn = '';
    }
    const key = `${width}|${depth}`;
    if (key !== this.drawn) {
      this.drawn = key;
      this.paint(width, depth);
    }
  }

  private paint(width: number, depth: number): void {
    const d = this.data;
    if (d.length < HEADER) return;
    const [cols, rows, margin] = d;
    const [W, H] = [cols * CELL, rows * CELL];
    if (this.canvas.width !== W || this.canvas.height !== H) {
      [this.canvas.width, this.canvas.height] = [W, H];
      this.el.style.aspectRatio = `${cols} / ${rows}`;
    }
    const c = this.ctx;
    c.fillStyle = '#0d1118';
    c.fillRect(0, 0, W, H);
    for (let r = 0; r < rows; r++) {
      for (let col = 0; col < cols; col++) {
        const i = HEADER + (r * cols + col) * 4;
        if (d[i + 3] === 0) continue;
        c.fillStyle = `rgb(${d[i]},${d[i + 1]},${d[i + 2]})`;
        c.fillRect(col * CELL, r * CELL, CELL, CELL);
      }
    }
    // Block lines, so the cells can be counted.
    c.fillStyle = 'rgba(0, 0, 0, 0.18)';
    for (let col = 1; col < cols; col++) c.fillRect(col * CELL, 0, 1, H);
    for (let r = 1; r < rows; r++) c.fillRect(0, r * CELL, W, 1);
    // The quarry: the middle column, `margin` rows from the bottom; its box starts on the row above.
    const mid = (cols - 1) / 2;
    const qRow = rows - 1 - margin;
    const [bx, by, side] = [(mid - (width - 1) / 2) * CELL, (qRow - width) * CELL, width * CELL];
    c.fillStyle = 'rgba(251, 191, 36, 0.16)';
    c.fillRect(bx, by, side, side);
    c.strokeStyle = AMBER;
    c.lineWidth = 2;
    c.strokeRect(bx + 1, by + 1, side - 2, side - 2);
    this.label(bx + side / 2, by + side / 2, `${width} × ${width}`, `${depth} deep`);
    const [qx, qy] = [mid * CELL, qRow * CELL];
    c.fillStyle = '#facc15';
    c.fillRect(qx + 3, qy + 3, CELL - 6, CELL - 6);
    c.fillStyle = '#1f2937';
    c.beginPath();
    c.moveTo(qx + CELL / 2, qy + 6);
    c.lineTo(qx + CELL - 7, qy + CELL - 7);
    c.lineTo(qx + 7, qy + CELL - 7);
    c.closePath();
    c.fill();
  }

  /** The box's size and depth, centred at `(x, y)` on a dark plate. */
  private label(x: number, y: number, size: string, depth: string): void {
    const c = this.ctx;
    c.textAlign = 'center';
    c.textBaseline = 'middle';
    c.font = '700 15px ui-monospace, monospace';
    const w = Math.max(c.measureText(size).width, c.measureText(depth).width) + 14;
    c.fillStyle = 'rgba(8, 11, 17, 0.78)';
    c.fillRect(x - w / 2, y - 20, w, 40);
    c.fillStyle = AMBER;
    c.fillText(size, x, y - 8);
    c.font = '600 12px ui-monospace, monospace';
    c.fillStyle = '#e5e7eb';
    c.fillText(depth, x, y + 10);
  }
}
