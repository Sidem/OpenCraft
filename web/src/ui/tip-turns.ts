// Whose turn it is on the tip card (ui/hints.ts) when several tips are open at once. A tip keeps the card until it is
// done, skipped, or has had it for `TURN_MS`; then the open tip the player has not seen for longest takes over, in the
// order given (side tips before the main one). So a tip the player can't act on yet never hides the others.
// Pure and per page: nothing is stored. To change how long a tip stays: `TURN_MS`.

/** How long a tip keeps the card while others wait. */
export const TURN_MS = 3 * 60_000;
/** The most time one call counts, so a paused or hidden game doesn't use a turn up. */
const STEP_MS = 1000;

export class TipTurns {
  private current = -1;
  /** Time the current tip has had the card, and all time counted so far. */
  private held = 0;
  private clock = 0;
  private last = -Infinity;
  /** When each tip last had the card. */
  private readonly seen = new Map<number, number>();

  /** The tip to show at `now` (ms) out of the `open` ones, or -1 for none. */
  pick(open: readonly number[], now: number): number {
    const dt = Math.min(Math.max(now - this.last, 0), STEP_MS);
    this.last = now;
    this.clock += dt;
    this.held += dt;
    const stays = open.includes(this.current);
    if (stays) this.seen.set(this.current, this.clock);
    if (stays && (this.held < TURN_MS || open.length === 1)) return this.current;
    let next = -1;
    for (const tip of open) {
      if (tip !== this.current && (next < 0 || this.when(tip) < this.when(next))) next = tip;
    }
    this.current = next;
    this.held = 0;
    return next;
  }

  private when(tip: number): number {
    return this.seen.get(tip) ?? -1;
  }
}
