// Tests for the shared blueprint library (web/src/save/blueprint-store.ts) with a pretend engine and storage.

import assert from 'node:assert/strict';
import test from 'node:test';
import { BlueprintLibrary, blueprintRows } from '../src/save/blueprint-store.ts';

/** An engine whose blueprints are `id:name` texts. */
function engine() {
  const list = [];
  const g = {
    version: 0,
    list,
    add: (id, name = '') => {
      if (!list.some((b) => b.id === id)) (list.push({ id, name }), g.version++);
    },
    remove: (id) => (list.splice(list.findIndex((b) => b.id === id), 1), g.version++),
    rename: (id, name) => ((list.find((b) => b.id === id).name = name), g.version++),
    blueprint_version: () => g.version,
    blueprint_list: () => list.map((b) => `${b.id}\t3\t${b.name ? 1 : 0}\t${b.name || 'Smelter'}`).join('\n'),
    blueprint_code: (i) => `${list[i].id}:${list[i].name}`,
    blueprint_paste: (text) => text.split('\n').forEach((t) => g.add(...t.split(':'))),
    blueprint_import: (bytes) => bytes.forEach((b) => g.add(`old${b}`, `World ${b}`)),
  };
  return g;
}

function storage(worlds = []) {
  const records = new Map();
  return {
    records,
    worlds,
    writes: 0,
    library: async () => [...records],
    changeLibrary(put, gone) {
      this.writes++;
      put.forEach(([id, r]) => records.set(id, r));
      gone.forEach((id) => records.delete(id));
      return Promise.resolve();
    },
    list: async () => worlds,
    put: async (w) => void (worlds[worlds.findIndex((x) => x.id === w.id)] = w),
  };
}

test('a copy made in one world is there in the next, with its name, folder and text', async () => {
  const store = storage();
  const [a, first] = [engine(), engine()];
  const library = await BlueprintLibrary.open(store, a);
  a.add('x1');
  a.add('x2', 'Steel');
  await library.sync();
  library.setNote('x2', { folder: 'Metal' });
  await library.sync();
  const again = await BlueprintLibrary.open(store, first);
  assert.deepEqual(blueprintRows(first).map((r) => [r.id, r.named, r.title]).sort(), [['x1', false, 'Smelter'], ['x2', true, 'Steel']]);
  assert.equal(again.note('x2').folder, 'Metal');
});

test('only what changed is written, and nothing while nothing does', async () => {
  const store = storage();
  const g = engine();
  const library = await BlueprintLibrary.open(store, g);
  g.add('a');
  g.add('b');
  await library.sync();
  const before = store.records.get('a');
  const writes = store.writes;
  await library.sync();
  assert.equal(store.writes, writes);
  g.rename('b', 'Wall');
  await library.sync();
  assert.equal(store.records.get('b').code, 'b:Wall');
  assert.equal(store.records.get('a'), before, 'untouched');
});

test('deleting removes only what this page had: another tab keeps its own', async () => {
  const store = storage();
  const [one, two] = [engine(), engine()];
  const [tabOne, tabTwo] = [await BlueprintLibrary.open(store, one), await BlueprintLibrary.open(store, two)];
  one.add('mine');
  await tabOne.sync();
  two.add('theirs');
  await tabTwo.sync();
  one.remove('mine');
  await tabOne.sync();
  assert.deepEqual([...store.records.keys()], ['theirs']);
});

test('blueprints kept by worlds before 0.19 join the library once, from every world', async () => {
  const worlds = [{ id: 'w1', blueprints: [1, 2] }, { id: 'w2' }, { id: 'w3', blueprints: [2, 3] }];
  const store = storage(worlds);
  await BlueprintLibrary.open(store, engine());
  assert.deepEqual([...store.records.keys()].sort(), ['old1', 'old2', 'old3']);
  assert.ok(worlds.every((w) => !w.blueprints), 'the worlds let go of them');
});

test('without storage the library still works for the page', async () => {
  const g = engine();
  const library = await BlueprintLibrary.open(null, g);
  g.add('a');
  await library.sync();
  assert.equal(blueprintRows(g).length, 1);
});