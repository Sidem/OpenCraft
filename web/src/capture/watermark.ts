// Offscreen recording watermark and external browser-tab indicator (title + favicon) for capture/recorder.ts.
// The watermark renders only onto the offscreen recording canvas in the bottom-right corner with the itch.io
// link, never on the live game screen; the recording indicator updates only the browser tab chrome so no
// recording UI ever appears inside the captured viewport in any mode.

import { WATERMARK_URL, formatDuration } from './settings';

// The open TekBloom flower (art/brand/icon.svg, a 192-unit box centred on 0): one petal and its fold, turned 5 times.
const PETAL = 'M-37.618 -51.777C-31 -71 -20 -83 -3 -83C18 -83 31 -68 32.418 -53.077L33.975 -22.29L25.961 -10.489' +
  'A28 28 0 0 0 3.412 -27.791L-6 -45Z';
const FOLD = 'M32.418 -53.077L37.618 -51.777L40.943 -19.612L27.486 -5.343A28 28 0 0 0 25.961 -10.489L33.975 -22.29Z';
const TURNS = [0, 72, 144, 216, 288];

/** The tab icon with a status dot in the corner. */
function statusFavicon(dot: string): string {
  const ring = (d: string, fill: string) =>
    TURNS.map((a) => `<path fill='${fill}' transform='rotate(${a})' d='${d}'/>`).join('');
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' viewBox='-96 -96 192 192'>${ring(FOLD, '#FF7462')}` +
    `${ring(PETAL, '#153239')}<circle cx='62' cy='62' r='32' fill='${dot}' stroke='#161b18' stroke-width='10'/></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}

const REC_FAVICON = statusFavicon('#ef4444');
const PAUSED_FAVICON = statusFavicon('#f59e42');

/** Draws a small, crisp bottom-right watermark with the TekBloom flower and itch.io link. */
export function drawWatermark(ctx: CanvasRenderingContext2D, width: number, height: number): void {
  const fontSize = Math.max(11, Math.min(22, Math.round(height * 0.017)));
  const margin = Math.max(10, Math.round(fontSize * 0.85));
  const padX = Math.round(fontSize * 0.65);
  const padY = Math.round(fontSize * 0.38);
  const iconSize = Math.round(fontSize * 0.95);
  const gap = Math.round(fontSize * 0.45);

  ctx.save();
  ctx.font = `600 ${fontSize}px system-ui, -apple-system, "Segoe UI", sans-serif`;
  ctx.textBaseline = 'middle';
  ctx.textAlign = 'left';

  const textW = ctx.measureText(WATERMARK_URL).width;
  const pillW = Math.ceil(padX * 2 + iconSize + gap + textW);
  const pillH = Math.ceil(fontSize + padY * 2);
  const x = width - margin - pillW;
  const y = height - margin - pillH;
  const radius = Math.round(pillH * 0.36);

  // Subtle dark translucent pill so the link stays legible over bright snow, sky, or dark caves.
  ctx.beginPath();
  roundedRect(ctx, x, y, pillW, pillH, radius);
  ctx.fillStyle = 'rgba(16, 21, 18, 0.56)';
  ctx.fill();
  ctx.lineWidth = 1;
  ctx.strokeStyle = 'rgba(255, 255, 255, 0.16)';
  ctx.stroke();

  drawFlower(ctx, x + padX, y + (pillH - iconSize) / 2, iconSize);

  ctx.shadowColor = 'rgba(0, 0, 0, 0.65)';
  ctx.shadowBlur = 3;
  ctx.shadowOffsetY = 1;
  ctx.fillStyle = 'rgba(244, 242, 236, 0.88)';
  ctx.fillText(WATERMARK_URL, x + padX + iconSize + gap, y + pillH / 2 + 0.5);
  ctx.restore();
}

/** The flower on the dark pill: ivory petals with petrol fold cutouts (the brand guide's dark-surface form). */
function drawFlower(ctx: CanvasRenderingContext2D, x: number, y: number, size: number): void {
  const petal = new Path2D(PETAL);
  const fold = new Path2D(FOLD);
  ctx.save();
  ctx.translate(x + size / 2, y + size / 2);
  ctx.scale(size / 192, size / 192);
  for (const [path, fill] of [[fold, '#153239'], [petal, '#FBF2DC']] as const) {
    ctx.fillStyle = fill;
    for (const a of TURNS) {
      ctx.save();
      ctx.rotate((a * Math.PI) / 180);
      ctx.fill(path);
      ctx.restore();
    }
  }
  ctx.restore();
}

function roundedRect(ctx: CanvasRenderingContext2D, x: number, y: number, w: number, h: number, r: number): void {
  const rr = Math.min(r, w / 2, h / 2);
  ctx.moveTo(x + rr, y);
  ctx.lineTo(x + w - rr, y);
  ctx.quadraticCurveTo(x + w, y, x + w, y + rr);
  ctx.lineTo(x + w, y + h - rr);
  ctx.quadraticCurveTo(x + w, y + h, x + w - rr, y + h);
  ctx.lineTo(x + rr, y + h);
  ctx.quadraticCurveTo(x, y + h, x, y + h - rr);
  ctx.lineTo(x, y + rr);
  ctx.quadraticCurveTo(x, y, x + rr, y);
  ctx.closePath();
}

/** Shows recording status strictly in the browser tab title and favicon (never inside the game viewport). */
export class TabIndicator {
  private readonly baseTitle = document.title;
  private readonly iconLink = document.querySelector<HTMLLinkElement>('link[rel="icon"]');
  private readonly baseIcon = this.iconLink?.href ?? '';

  update(state: 'idle' | 'starting' | 'recording' | 'paused' | 'saving', elapsedSec: number): void {
    if (state === 'recording') {
      document.title = `● ${formatDuration(elapsedSec)} · ${this.baseTitle}`;
      if (this.iconLink) this.iconLink.href = REC_FAVICON;
    } else if (state === 'paused') {
      document.title = `❚❚ ${formatDuration(elapsedSec)} · ${this.baseTitle}`;
      if (this.iconLink) this.iconLink.href = PAUSED_FAVICON;
    } else {
      document.title = this.baseTitle;
      if (this.iconLink && this.baseIcon) this.iconLink.href = this.baseIcon;
    }
  }
}
