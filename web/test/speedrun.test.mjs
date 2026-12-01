// Pure unit tests for speedrunning split formatting, PB/gold-segment evaluation and record merging
// (web/src/ui/speedrun-model.ts), run with `node --test web/test`.

import assert from 'node:assert/strict';
import test from 'node:test';
import {
  evaluateSplits,
  fmtBigTimer,
  fmtDelta,
  fmtSplitTime,
  mergeRecords,
} from '../src/ui/speedrun-model.ts';

const METAS = [
  { index: 0, id: 'first_ore', name: 'First Ore', group: 'early', icon: 1 },
  { index: 1, id: 'green_science', name: 'Green Science', group: 'science', icon: 2 },
  { index: 2, id: 'blue_science', name: 'Blue Science', group: 'science', icon: 3 },
];

test('split times, big timer and deltas format like LiveSplit', () => {
  assert.equal(fmtSplitTime(42.8), '0:42');
  assert.equal(fmtSplitTime(650.2), '10:50');
  assert.equal(fmtSplitTime(3773), '1:02:53');
  assert.deepEqual(fmtBigTimer(656.489, true), { main: '10:56', frac: '.48' });
  assert.deepEqual(fmtBigTimer(656.489, false), { main: '10:56', frac: '' });
  assert.equal(fmtDelta(-4.72), '-4.7');
  assert.equal(fmtDelta(12.34), '+12.3');
  assert.equal(fmtDelta(-65.4), '-1:05');
});

test('evaluateSplits highlights the first unreached milestone, computes PB deltas and detects gold segments', () => {
  const records = {
    pb: { first_ore: 30, green_science: 300, blue_science: 900 },
    bestSeg: { first_ore: 25, green_science: 260, blue_science: 580 },
    runs: 5,
    seenWorlds: ['w1'],
  };
  // Reached first_ore in 20s (gold + ahead by -10s), currently at 310s (past green_science PB of 300s -> live +10.0 behind).
  const ev = evaluateSplits(METAS, ['first_ore', 'green_science', 'blue_science'], 310, [20, null, null], records);
  assert.equal(ev.rows.length, 3);
  assert.equal(ev.rows[0].reached, true);
  assert.equal(ev.rows[0].deltaText, '-10.0');
  assert.equal(ev.rows[0].deltaTone, 'gold');
  assert.equal(ev.rows[1].active, true);
  assert.equal(ev.rows[1].deltaText, '+10.0');
  assert.equal(ev.rows[1].deltaTone, 'behind');
  assert.equal(ev.rows[2].displayTime, '15:00');
  assert.equal(ev.timerTone, 'behind');
  assert.equal(ev.prevSegText, '-10.0');
  assert.equal(ev.prevSegTone, 'gold');
});

test('mergeRecords updates PB and best segment times monotonically', () => {
  const records = { pb: {}, bestSeg: {}, runs: 1, seenWorlds: [] };
  assert.equal(mergeRecords(records, METAS, [40, 340, null]), true);
  assert.equal(records.pb.first_ore, 40);
  assert.equal(records.pb.green_science, 340);
  assert.equal(records.bestSeg.green_science, 300);

  // Slower run does not overwrite PB; faster segment still updates bestSeg.
  assert.equal(mergeRecords(records, METAS, [50, 345, null]), true);
  assert.equal(records.pb.first_ore, 40);
  assert.equal(records.pb.green_science, 340);
  assert.equal(records.bestSeg.green_science, 295);

  // Identical slower run makes no changes.
  assert.equal(mergeRecords(records, METAS, [50, 350, null]), false);
});
