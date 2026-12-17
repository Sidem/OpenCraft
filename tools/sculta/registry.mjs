// Sculta asset registry. Every module in families/ is one family and needs no other registration:
//   export const block = 'SMELTER';        // the block's const name in crates/engine/src/block (checked by rustc)
//   export const tiers = 5;                // any count; the engine uses the last one for higher tiers
//   export function body(tier) {...}       // DSL source of the static model for that zero-based tier
//   export const parts = {dial: {mesh(tier) {...}, motion(tier) {...}}};  // optional animated parts, see MOTION
//   export function anchors(tier) {...}    // optional points the engine uses, see ANCHOR
// Coordinates are Sculta's (Z up, the machine's footprint centre at the origin); the build turns them into the
// game's Y-up frame. Mesh ids are stable: ids.json maps each mesh name to its id. `art:build` appends new names with
// the next free id; `art:check` fails when a name has none. Ids of removed meshes stay reserved, never reused.
import fs from 'node:fs';
import assert from 'node:assert/strict';

const dir = new URL('./families/', import.meta.url);
const idsFile = new URL('./ids.json', import.meta.url);

// MOTION: how an animated part moves, driven by the machine's clock while it works (factory/process/hybrid.rs).
//   kind     'spin' turns it about the vertical axis through its pivot, `rate` radians a second;
//            'slide' moves it along `axis` by `amp` * sin(phase); 'hinge' tilts it about the X axis through its pivot
//            to `base` + `amp` * sin(phase) radians. phase = clock * `rate` + copy * `stagger`.
//   pivot    where the part's own origin sits on the machine; author the part around its origin.
//   rest     slide offset or hinge angle while the machine doesn't work (a spinning part stops at 0).
//   copies   1, 2 or 4: the part repeated by quarter turns about the machine's vertical centre axis.
const MOTION = { kind: ['spin', 'slide', 'hinge'], defaults: { amp: 0, base: 0, rest: 0, axis: [1, 0, 0], copies: 1, stagger: 0 } };
// ANCHOR: a named point. kind 'smoke' is a chimney mouth that smokes while the machine works; `size` scales the puffs.
const ANCHOR = ['smoke'];

const vec = (v) => Array.isArray(v) && v.length === 3 && v.every(Number.isFinite);
function motion(m, where) {
  const out = { ...MOTION.defaults, ...m };
  assert(MOTION.kind.includes(out.kind), where + ': motion kind ' + out.kind);
  assert(vec(out.pivot) && vec(out.axis), where + ': pivot and axis are [x, y, z]');
  for (const k of ['rate', 'amp', 'base', 'rest', 'stagger']) assert(Number.isFinite(out[k]), where + ': ' + k);
  assert([1, 2, 4].includes(out.copies), where + ': copies is 1, 2 or 4');
  const known = ['kind', 'pivot', 'rate', ...Object.keys(MOTION.defaults)];
  for (const k of Object.keys(m)) assert(known.includes(k), where + ': unknown motion field ' + k);
  return out;
}
function anchors(list, where) {
  assert(Array.isArray(list), where + ': anchors(tier) returns a list');
  for (const a of list) {
    assert(ANCHOR.includes(a.kind) && vec(a.at) && Number.isFinite(a.size) && a.size > 0, where + ': anchor ' + JSON.stringify(a));
  }
  return list;
}

const files = fs.readdirSync(dir).filter((f) => f.endsWith('.mjs')).sort();
export const families = [];
for (const f of files) {
  const m = await import(new URL(f, dir));
  const name = f.slice(0, -4);
  assert.match(name, /^[a-z][a-z0-9_]*$/, 'family file name: ' + f);
  assert.match(m.block ?? '', /^[A-Z][A-Z0-9_]*$/, f + ': export const block = the block const name');
  assert(Number.isInteger(m.tiers) && m.tiers >= 1, f + ': export const tiers >= 1');
  assert.equal(typeof m.body, 'function', f + ': export function body(tier)');
  for (const [part, p] of Object.entries(m.parts ?? {})) {
    assert.match(part, /^[a-z][a-z0-9_]*$/, f + ': part ' + part);
    assert(typeof p.mesh === 'function' && typeof p.motion === 'function', f + ': part ' + part + ' needs mesh(tier) and motion(tier)');
  }
  assert(!m.parts?.body, f + ': "body" is not a part name');
  assert(!families.some((o) => o.block === m.block), f + ': another family already targets ' + m.block);
  const tiers = Array.from({ length: m.tiers }, (_, t) => t);
  families.push({
    name, block: m.block, tiers: m.tiers,
    makers: [['body', m.body, null], ...Object.entries(m.parts ?? {}).map(([part, p]) => [part, p.mesh, p.motion])],
    anchors: tiers.map((t) => anchors(m.anchors?.(t) ?? [], f + ' tier ' + t)),
  });
}

const ids = JSON.parse(fs.readFileSync(idsFile, 'utf8'));
export const recipes = families.flatMap((f) =>
  f.makers.flatMap(([part, make, move]) =>
    Array.from({ length: f.tiers }, (_, tier) => {
      const name = f.name + (part === 'body' ? '' : '-' + part) + '-mk' + (tier + 1);
      const motion_ = move && motion(move(tier), name);
      return { name, family: f.name, block: f.block, part, tier, id: ids[name], source: make(tier), motion: motion_ };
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
  fs.writeFileSync(idsFile, JSON.stringify(ids, null, 2) + '\n');
}
