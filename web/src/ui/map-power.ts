// The maps' power layer: every power line and pole in the colour of its grid (the engine's `world_map_power`; the
// colours are the in-world grid accents), drawn under the marks on the world map (worldmap.ts) and the corner minimap
// (minimap.ts). The "Power lines" chip of the map filter (category `power`) hides it.

import { hex } from './pins';

/** Draws `lines` (`[ax, az, bx, bz, 0xRRGGBB]` each, world columns); `at` turns a column's centre into canvas pixels,
 * `width` is the line's width in canvas pixels. */
export function drawPowerLines(
  c: CanvasRenderingContext2D,
  lines: ArrayLike<number>,
  at: (x: number, z: number) => [number, number],
  width: number,
): void {
  c.save();
  c.lineCap = 'round';
  for (let i = 0; i + 4 < lines.length; i += 5) {
    const [ax, ay] = at(lines[i] + 0.5, lines[i + 1] + 0.5);
    const [bx, by] = at(lines[i + 2] + 0.5, lines[i + 3] + 0.5);
    const colour = hex(lines[i + 4]);
    if (ax === bx && ay === by) {
      // A pole: a dot with a dark rim so it reads on any ground.
      c.beginPath();
      c.arc(ax, ay, width * 1.4, 0, Math.PI * 2);
      c.fillStyle = colour;
      c.fill();
      c.lineWidth = width * 0.6;
      c.strokeStyle = 'rgba(0, 0, 0, 0.6)';
      c.stroke();
      continue;
    }
    c.beginPath();
    c.moveTo(ax, ay);
    c.lineTo(bx, by);
    c.lineWidth = width + 2;
    c.strokeStyle = 'rgba(0, 0, 0, 0.45)';
    c.stroke();
    c.lineWidth = width;
    c.strokeStyle = colour;
    c.stroke();
  }
  c.restore();
}
