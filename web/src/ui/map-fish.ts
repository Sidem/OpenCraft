// Fishing grounds on the world map (worldmap.ts): a stipple of dots over the sea where fish live (`game.fish_map`,
// api/fish.rs), one colour per kind of stock, only where the player has been, and a hover line with what the ground
// under the pointer holds (`game.fish_describe`). The grid is read again only when the view or its step changes.
// To add a kind: a colour in KIND_COLOURS (the engine's `fish::KINDS` order).

import type { Game } from '../wasm/engine.js';
import type { Info } from './map-filter';

/** Screen px between samples; each is a dot this share of the spacing wide (radius) and this opaque. */
const SAMPLE_PX = 6;
const DOT = 0.24;
const ALPHA = 0.9;
/** Oily (herring), white (cod), slow-growing stock: warm and bright, to stand out on blue water. */
const KIND_COLOURS = ['#5ff0b4', '#ffd27a', '#d19bff'];

type View = { w: number; h: number; bpp: number; left: number; top: number };

export class MapFish {
  private key = '';
  private cells: Uint8Array = new Uint8Array(0);
  private grid = { x0: 0, z0: 0, step: 8, w: 0 };

  constructor(private readonly game: Game) {}

  /** Tints the grounds in view; `at` turns a world column into overlay pixels. */
  draw(c: CanvasRenderingContext2D, at: (x: number, z: number) => [number, number], dpr: number, v: View): void {
    this.read(v);
    const { x0, z0, step, w } = this.grid;
    const r = Math.max(1, (step / v.bpp) * dpr * DOT);
    c.globalAlpha = ALPHA;
    for (let kind = 1; kind <= KIND_COLOURS.length; kind++) {
      c.fillStyle = KIND_COLOURS[kind - 1];
      c.beginPath();
      for (let i = 0; i < this.cells.length; i++) {
        if (this.cells[i] !== kind) continue;
        const [x, y] = at(x0 + (i % w) * step, z0 + Math.floor(i / w) * step);
        c.moveTo(x + r, y);
        c.arc(x, y, r, 0, Math.PI * 2);
      }
      c.fill();
    }
    c.globalAlpha = 1;
  }

  /** The hover line for the ground at column (x, z), if it lies on the drawn layer. */
  near(x: number, z: number): Info[] {
    const { x0, z0, step, w } = this.grid;
    const i = Math.round((z - z0) / step) * w + Math.round((x - x0) / step);
    if (w === 0 || !this.cells[i]) return [];
    const [name, permille, cells, msyKg] = this.game.fish_describe(Math.floor(x), Math.floor(z)).split('\t');
    if (!name) return [];
    const tonnes = Math.round(Number(msyKg) / 1000);
    return [{
      colour: KIND_COLOURS[this.cells[i] - 1],
      title: `${name} · ${Math.round(Number(permille) / 10)} % stock`,
      detail: `Fishing ground of ${Number(cells).toLocaleString()} cells, about ${tonnes} t of fish a year at most.`,
    }];
  }

  private read(v: View): void {
    let step = 2;
    while (step < v.bpp * SAMPLE_PX) step *= 2;
    const x0 = Math.floor(v.left / step) * step, z0 = Math.floor(v.top / step) * step;
    const w = Math.ceil((v.left + v.w * v.bpp - x0) / step) + 1, h = Math.ceil((v.top + v.h * v.bpp - z0) / step) + 1;
    const key = `${x0},${z0},${w},${h},${step},${this.game.world_map_version()}`;
    if (key === this.key) return;
    this.key = key;
    this.grid = { x0, z0, step, w };
    this.cells = this.game.fish_map(x0, z0, step, w, h);
  }
}
