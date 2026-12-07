// Offscreen recording watermark and external browser-tab indicator (title + favicon) for capture/recorder.ts.
// The watermark renders only onto the offscreen recording canvas in the bottom-right corner with the itch.io
// link, never on the live game screen; the recording indicator updates only the browser tab chrome so no
// recording UI ever appears inside the captured viewport in any mode.

import { WATERMARK_URL, formatDuration } from './settings';

const REC_FAVICON =
  "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E" +
  "%3Cpath fill='%2360a040' d='M8 1l7 3.5-7 3.5-7-3.5z'/%3E" +
  "%3Cpath fill='%23806040' d='M1 4.5l7 3.5v7l-7-3.5z'/%3E" +
  "%3Cpath fill='%23604830' d='M15 4.5l-7 3.5v7l7-3.5z'/%3E" +
  "%3Ccircle cx='12.5' cy='12.5' r='3.2' fill='%23ef4444' stroke='%23161b18' stroke-width='0.9'/%3E%3C/svg%3E";

const PAUSED_FAVICON =
  "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 16 16'%3E" +
  "%3Cpath fill='%2360a040' d='M8 1l7 3.5-7 3.5-7-3.5z'/%3E" +
  "%3Cpath fill='%23806040' d='M1 4.5l7 3.5v7l-7-3.5z'/%3E" +
  "%3Cpath fill='%23604830' d='M15 4.5l-7 3.5v7l7-3.5z'/%3E" +
  "%3Ccircle cx='12.5' cy='12.5' r='3.2' fill='%23f59e42' stroke='%23161b18' stroke-width='0.9'/%3E%3C/svg%3E";

/** Draws a small, crisp bottom-right watermark with the OpenCraft cube mark and itch.io link. */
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

  // Tiny isometric voxel cube matching the OpenCraft icon.
  drawMiniCube(ctx, x + padX, y + (pillH - iconSize) / 2, iconSize);

  ctx.shadowColor = 'rgba(0, 0, 0, 0.65)';
  ctx.shadowBlur = 3;
  ctx.shadowOffsetY = 1;
  ctx.fillStyle = 'rgba(244, 242, 236, 0.88)';
  ctx.fillText(WATERMARK_URL, x + padX + iconSize + gap, y + pillH / 2 + 0.5);
  ctx.restore();
}

function drawMiniCube(ctx: CanvasRenderingContext2D, x: number, y: number, size: number): void {
  const s = size / 16;
  const poly = (pts: [number, number][], fill: string) => {
    ctx.beginPath();
    ctx.moveTo(x + pts[0][0] * s, y + pts[0][1] * s);
    for (let i = 1; i < pts.length; i++) ctx.lineTo(x + pts[i][0] * s, y + pts[i][1] * s);
    ctx.closePath();
    ctx.fillStyle = fill;
    ctx.fill();
  };
  poly([[8, 1], [15, 4.5], [8, 8], [1, 4.5]], '#60a040');
  poly([[1, 4.5], [8, 8], [8, 15], [1, 11.5]], '#806040');
  poly([[15, 4.5], [8, 8], [8, 15], [15, 11.5]], '#604830');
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
