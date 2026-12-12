// The marks painted onto an item icon (GEAR-ICONS: the outline says what, the chip says the tier), in the icon's own
// pixels so every panel that shows the icon shows them too (`hud.ts` itemIcon caches the result):
// - a tier chip, bottom left (the slot's key label is top left, its count bottom right): a small square in the tier's
//   colour (`item_tier_colour`). The standard palette assumes normal colour sight, so its chip is colour alone (user,
//   2026-11-29); with the colour-blind palette (`chosen_tier_palette`) the chip is larger and carries the Mk number, so
//   colour is never the only cue there;
// - a dashed corner, top right, on items that work from the left hand (`item_left_hand`; the left-hand slot is dashed);
// - a food's Carbs / Fat / Protein strip, bottom left where a tier chip would be (foods have no tier), sized by its
//   share of each in its energy (`food_shares`, colours from `food-strip.ts`).
// To mark something new: a painter here, called from `itemIcon`.

import { MACRO_COLOURS } from './food-strip';

/** The chip's side as a share of the icon: colour alone, and with the Mk number (colour-blind palette). */
const CHIP = 0.25;
const CHIP_NUMBERED = 0.38;
const DARK = '#10131a';

/** Paints the tier chip in colour `colour` (0xRRGGBB) on a `px`-pixel icon; `mk` (1 is Mk1) adds the number. */
export function paintTierChip(ctx: CanvasRenderingContext2D, px: number, colour: number, mk?: number): void {
  const side = Math.round(px * (mk ? CHIP_NUMBERED : CHIP)), y = px - side, rim = mk ? 2 : 1;
  ctx.fillStyle = DARK;
  ctx.fillRect(0, y, side, side);
  ctx.fillStyle = `#${colour.toString(16).padStart(6, '0')}`;
  ctx.fillRect(rim, y + rim, side - 2 * rim, side - 2 * rim);
  if (!mk) return;
  ctx.font = `bold ${Math.round(side * 0.72)}px system-ui, sans-serif`;
  ctx.textAlign = 'center';
  ctx.textBaseline = 'middle';
  ctx.lineWidth = Math.max(2, side / 8);
  ctx.strokeStyle = DARK;
  const [cx, cy] = [side / 2, y + side / 2 + 1];
  ctx.strokeText(String(mk), cx, cy);
  ctx.fillStyle = '#ffffff';
  ctx.fillText(String(mk), cx, cy);
}

/** Paints a food's strip (`shares` per mille: Carbs, Fat, Protein) bottom left on a `px`-pixel icon; nothing for 0s. */
export function paintFoodStrip(ctx: CanvasRenderingContext2D, px: number, shares: ArrayLike<number>): void {
  const total = shares[0] + shares[1] + shares[2];
  if (total === 0) return;
  const w = Math.round(px * 0.5), hgt = Math.max(3, Math.round(px * 0.11)), y = px - hgt;
  ctx.fillStyle = DARK;
  ctx.fillRect(0, y - 1, w + 2, hgt + 1);
  let x = 1;
  for (let m = 0; m < 3; m++) {
    const seg = m === 2 ? w + 1 - x : Math.round((w * shares[m]) / total);
    ctx.fillStyle = MACRO_COLOURS[m];
    ctx.fillRect(x, y, seg, hgt - 1);
    x += seg;
  }
}

/** Paints the left hand's dashed corner on a `px`-pixel icon. */
export function paintLeftMark(ctx: CanvasRenderingContext2D, px: number): void {
  const arm = Math.round(px * 0.34), w = Math.max(2, Math.round(px / 20)), inset = w;
  ctx.save();
  ctx.beginPath();
  ctx.moveTo(px - inset - arm, inset);
  ctx.lineTo(px - inset, inset);
  ctx.lineTo(px - inset, inset + arm);
  ctx.strokeStyle = DARK;
  ctx.lineWidth = w + 2;
  ctx.setLineDash([]);
  ctx.stroke();
  ctx.strokeStyle = '#cfd6e2';
  ctx.lineWidth = w;
  ctx.setLineDash([w * 1.5, w]);
  ctx.stroke();
  ctx.restore();
}
