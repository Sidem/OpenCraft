// The mouse wheel as steps (input.ts): one per click of a wheel, but a touchpad swipe, which sends dozens of tiny moves,
// counts by how far it went. Each wheel event used to be a step, so a gentle swipe flew through the hotbar or grew a
// blueprint box by twenty blocks. Pure, tested in web/test/wheel-steps.test.mjs.

/** Pixels of travel that make a step: a wheel click is 48 to 120, a touchpad move a few. */
const STEP_PX = 40;
/** A move after this long a pause starts afresh and always steps, so a slow single click is never lost. */
const PAUSE_MS = 200;
/** Pixels per line and per page, for wheel events counted that way. */
const LINE_PX = 40;
const PAGE_PX = 800;

export class WheelSteps {
  private travel = 0;
  private last = -Infinity;

  /** The step a wheel event makes: -1 (up, away from you), 1 (down) or 0. `mode` is `WheelEvent.deltaMode`. */
  step(deltaY: number, mode: number, now: number): number {
    const px = deltaY * (mode === 1 ? LINE_PX : mode === 2 ? PAGE_PX : 1);
    const fresh = now - this.last > PAUSE_MS;
    this.last = now;
    if (px === 0) return 0;
    if (fresh || Math.sign(px) !== Math.sign(this.travel)) this.travel = 0;
    this.travel += px;
    if (!fresh && Math.abs(this.travel) < STEP_PX) return 0;
    this.travel = 0;
    return Math.sign(px);
  }
}
