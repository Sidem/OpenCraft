// Sculta asset registry. Every module in families/ is one family and needs no other registration:
//   export const block = 'SMELTER';        // the block's const name in crates/engine/src/block (checked by rustc)
//   export const tiers = 5;                // any count; the engine uses the last one for higher tiers
//   export function body(tier) {...}       // DSL source of the static model for that zero-based tier
//   export const parts = {dial(tier) {...}}; // optional animated parts, drawn at pivots by engine code (SCULTA-ANIM)
// Mesh ids are stable: ids.json maps each mesh name to its id. `art:build` appends new names with the next free id;
// `art:check` fails when a name has none. Ids of removed meshes stay reserved, never reused.
import fs from 'node:fs';
import assert from 'node:assert/strict';

const dir = new URL('./families/', import.meta.url);
const idsFile = new URL('./ids.json', import.meta.url);
const MESH_ID_LIMIT = 512; // push_mesh in crates/engine/src/factory/render.rs (raised by SCULTA-BIN)

const files = fs.readdirSync(dir).filter((f) => f.endsWith('.mjs')).sort();
export const families = [];
for (const f of files) {
  const m = await import(new URL(f, dir));
  const name = f.slice(0, -4);
  assert.match(name, /^[a-z][a-z0-9_]*$/, 'family file name: ' + f);
  assert.match(m.block ?? '', /^[A-Z][A-Z0-9_]*$/, f + ': export const block = the block const name');
  assert(Number.isInteger(m.tiers) && m.tiers >= 1, f + ': export const tiers >= 1');
  assert.equal(typeof m.body, 'function', f + ': export function body(tier)');
  for (const part of Object.keys(m.parts ?? {})) assert.match(part, /^[a-z][a-z0-9_]*$/, f + ': part ' + part);
  assert(!m.parts?.body, f + ': "body" is not a part name');
  assert(!families.some((o) => o.block === m.block), f + ': another family already targets ' + m.block);
  families.push({ name, block: m.block, tiers: m.tiers, makers: [['body', m.body], ...Object.entries(m.parts ?? {})] });
}

const ids = JSON.parse(fs.readFileSync(idsFile, 'utf8'));
export const recipes = families.flatMap((f) =>
  f.makers.flatMap(([part, make]) =>
    Array.from({ length: f.tiers }, (_, tier) => {
      const name = f.name + (part === 'body' ? '' : '-' + part) + '-mk' + (tier + 1);
      return { name, family: f.name, block: f.block, part, tier, id: ids[name], source: make(tier) };
    }),
  ),
);

/** Give new meshes the next free id (`write`), or fail listing them (check mode). */
export function assignIds(write) {
  const missing = recipes.filter((r) => r.id === undefined);
  if (!missing.length) return;
  assert(write, 'No mesh id for ' + missing.map((r) => r.name).join(', ') + ': run npm run art:build');
  let next = Math.max(0, ...Object.values(ids)) + 1;
  for (const r of missing) ids[r.name] = r.id = next++;
  assert(next <= MESH_ID_LIMIT, 'Mesh ids past ' + (MESH_ID_LIMIT - 1) + ': needs SCULTA-BIN');
  fs.writeFileSync(idsFile, JSON.stringify(ids, null, 2) + '\n');
}
