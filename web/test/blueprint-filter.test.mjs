// Tests for what the blueprint library shows and shares (web/src/ui/blueprint-filter.ts).

import assert from 'node:assert/strict';
import test from 'node:test';
import { shareText, shown } from '../src/ui/blueprint-filter.ts';

const all = [
  { id: 'a', title: 'Iron line', folder: 'Iron', used: 10, contents: 'Smelter Conveyor Belt' },
  { id: 'b', title: 'Chip Fab ×2', folder: '', used: 30, contents: 'Chip Fab Storage Box' },
  { id: 'c', title: 'Plates', folder: 'Iron', used: 20, contents: 'Constructor Conveyor Belt' },
];
const ids = (list) => list.map((b) => b.id).join('');

test('the newest used come first, by folder and by every word searched, also of what is in them', () => {
  assert.equal(ids(shown(all, '', '')), 'bca');
  assert.equal(ids(shown(all, 'Iron', '')), 'ca');
  assert.equal(ids(shown(all, '', 'BELT')), 'ca');
  assert.equal(ids(shown(all, '', 'iron smelter')), 'a');
  assert.equal(ids(shown(all, 'Iron', 'fab')), '');
});

test('a blueprint is sent with a heading, unless the message would get too long for it', () => {
  const one = { title: 'Iron line', pieces: 12, code: 'OCBP1.abc' };
  assert.equal(shareText([one]), 'OpenCraft blueprint: Iron line (12 pieces)\nOCBP1.abc');
  const long = { ...one, code: `OCBP1.${'x'.repeat(1980)}` };
  assert.equal(shareText([long]), long.code);
  assert.equal(shareText([one, one]), 'OCBP1.abc\nOCBP1.abc');
});