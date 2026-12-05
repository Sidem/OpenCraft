import { test } from 'node:test';
import assert from 'node:assert/strict';
import { WheelSteps } from '../src/wheel-steps.ts';

/** Steps from `events` of [deltaY, ms since the last one], in pixels. */
function steps(events, mode = 0) {
  const w = new WheelSteps();
  let now = 1000;
  return events.map(([dy, dt]) => w.step(dy, mode, (now += dt)));
}

test('every click of a mouse wheel is a step, however fast it spins', () => {
  assert.deepEqual(steps([[100, 500], [100, 30], [100, 30], [-100, 30]]), [1, 1, 1, -1]);
  assert.deepEqual(steps([[48, 500], [48, 30], [48, 30]]), [1, 1, 1], 'Firefox clicks of 48 px');
  assert.deepEqual(steps([[3, 500], [-3, 30]], 1), [1, -1], 'clicks counted in lines');
});

test('a touchpad swipe steps by how far it went, not by how many moves it sent', () => {
  const swipe = Array.from({ length: 20 }, () => [-4, 16]);
  const taken = steps(swipe).filter((s) => s !== 0);
  assert.deepEqual(taken, [-1, -1], '80 px: the first move, then one more step');
});

test('a slow single click is never lost, even a small one', () => {
  assert.deepEqual(steps([[4, 600], [4, 600]]), [1, 1]);
});
