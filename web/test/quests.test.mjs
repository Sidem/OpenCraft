// Unit tests for the early-game quest snapshot parser and multi-stage resource pipeline math (`ui/quest-model.ts`).

import assert from 'node:assert/strict';
import test from 'node:test';
import { parseChapterMeta, parseQuestSnapshot, pipelineSegments, questProgressFraction } from '../src/ui/quest-model.ts';

test('parseChapterMeta parses tab-separated chapter title, subtitle and accent', () => {
  const ch = parseChapterMeta(1, 'First Electric Grid\tPower one miner\t#fa9549');
  assert.deepEqual(ch, {
    index: 1,
    title: 'First Electric Grid',
    subtitle: 'Power one miner',
    accent: '#fa9549',
  });
});

test('parseQuestSnapshot decodes meta, next action, backpack/remote pipelines and objectives', () => {
  const raw = [
    'M\t2\t1\t20\t0\tGather for Your First Grid\t22 iron, 8 copper, 12 stone & 2 sticks\tCraft in [E].\t20,30,1',
    'A\tCollect Iron Ingot from the output box\tWatch ingots flow into storage.\tStorage Box · 12m E',
    'P\tIron (14 miner + 8 gen)\t22\t0\t0\t22\t0\t12\t0\t256\t22\t\t20:0:1,30:0:1\tCollect Iron Ingot from output box\t0\t22',
    'P\tCopper (3 miner + 4 gen + 1 poles)\t8\t0\t0\t8\t0\t13\t0\t257\t8\t\t20:0:1,30:0:1\tReady in [E]\t8\t0',
    'O\t22\t22\t1\t256\tSmelt 22 Iron Ingots',
    'O\t8\t8\t1\t257\tSmelt 8 Copper Ingots',
  ].join('\n');

  const snap = parseQuestSnapshot(raw);
  assert.ok(snap);
  assert.equal(snap.id, 2);
  assert.equal(snap.chapter, 1);
  assert.equal(snap.done, false);
  assert.equal(snap.nextAction, 'Collect Iron Ingot from the output box');
  assert.equal(snap.contextHint, 'Watch ingots flow into storage.');
  assert.equal(snap.bearing, 'Storage Box · 12m E');
  assert.deepEqual(snap.unlocks, [20, 30, 1]);
  assert.equal(snap.pipelines.length, 2);
  assert.equal(snap.pipelines[0].backpackReady, 0);
  assert.equal(snap.pipelines[0].remoteReady, 22);
  assert.equal(pipelineSegments(snap.pipelines[0]).needsCollect, true);
  assert.equal(pipelineSegments(snap.pipelines[1]).needsCollect, false);
  assert.equal(snap.pipelines[1].actionHint, 'Ready in [E]');
  assert.equal(snap.objectives.length, 2);
});

test('pipelineSegments computes ready-to-craft from ingots + built without requiring manual parts', () => {
  const seg = pipelineSegments({
    label: 'Iron (14 miner + 8 gen)',
    goal: 22,
    builtUnits: 8,
    partsUnits: 0,
    ingotUnits: 14,
    rawUnits: 0,
    rawItem: 12,
    rawHave: 0,
    ingotItem: 256,
    ingotHave: 14,
    parts: [],
    targets: [
      { item: 20, have: 0, need: 1 },
      { item: 30, have: 1, need: 1 },
    ],
    actionHint: 'Ready in [E]',
    backpackReady: 22,
    remoteReady: 0,
  });
  assert.equal(seg.total, 22);
  assert.equal(seg.ready, 22);
  assert.equal(seg.remaining, 0);
  assert.equal(seg.isAcquired, true);
  assert.equal(seg.isReady, true);
  assert.equal(seg.isBuilt, false);
  assert.equal(seg.needsCollect, false);
  assert.equal(Math.round(seg.builtPct + seg.ingotsPct), 100);
});

test('questProgressFraction averages objective progress and returns 1 when done', () => {
  const partial = parseQuestSnapshot(
    ['M\t2\t1\t20\t0\tT\tS\tB\t', 'O\t11\t22\t0\t256\tA', 'O\t8\t8\t1\t257\tB'].join('\n'),
  );
  assert.ok(partial);
  assert.equal(questProgressFraction(partial), 0.75);

  const done = parseQuestSnapshot(['M\t2\t1\t20\t1\tT\tS\tB\t', 'O\t0\t22\t0\t256\tA'].join('\n'));
  assert.ok(done);
  assert.equal(questProgressFraction(done), 1);
});
