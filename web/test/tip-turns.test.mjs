import { test } from 'node:test';
import assert from 'node:assert/strict';
import { TipTurns, TURN_MS } from '../src/ui/tip-turns.ts';

/** Runs `turns` for `ms` with `open`, a frame a second, and says which tips had the card in order. */
function run(turns, clock, open, ms) {
  const shown = [];
  for (const end = clock.now + ms; clock.now < end; clock.now += 1000) {
    const tip = turns.pick(open, clock.now);
    if (shown.at(-1) !== tip) shown.push(tip);
  }
  return shown;
}

test('open tips take turns, in order, so none hides the others', () => {
  const [turns, clock] = [new TipTurns(), { now: 0 }];
  assert.deepEqual(run(turns, clock, [1000, 1004, 1007, 16], TURN_MS * 5), [1000, 1004, 1007, 16, 1000]);
});

test('a lone tip keeps the card, and a done one hands it to the tip seen least', () => {
  const [turns, clock] = [new TipTurns(), { now: 0 }];
  assert.deepEqual(run(turns, clock, [3], TURN_MS * 3), [3]);
  assert.deepEqual(run(turns, clock, [1000, 4], 5000), [1000], 'the main tip moved on and a side tip opened');
  assert.deepEqual(run(turns, clock, [4], 5000), [4]);
  assert.deepEqual(run(turns, clock, [], 5000), [-1]);
});

test('a new tip waits for its turn, and time away from the game uses none up', () => {
  const [turns, clock] = [new TipTurns(), { now: 0 }];
  assert.equal(turns.pick([1000, 5], clock.now), 1000);
  clock.now += TURN_MS * 4;
  assert.equal(turns.pick([1000, 1007, 5], clock.now), 1000);
  assert.deepEqual(run(turns, clock, [1000, 1007, 5], TURN_MS + 5000), [1000, 1007]);
});
