// Sculta redesign progress: counts the checklist in ASSETS.md (`- [x]` done, `- [ ]` open, per `##` section) and,
// with --probe, asks the engine for every 3D model it draws so nothing is missing from the list. Needs
// `npm run build:wasm` for --probe. Exit 1 when the probe finds a model asset the checklist does not name.
// Probe: each placeable block is placed alone on a concrete pad high in the sky; a block whose chunk gets static
// boxes or whose site gets dynamic boxes is a model asset. Items count when `item_model` has parts. Blocks that
// need a context the probe cannot give (soil, rail, water, a town site) are listed in CONTEXT below.
import { readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const list = readFileSync(path.join(root, 'tools/sculta/ASSETS.md'), 'utf8');
const CONTEXT = ['Loading Dock', 'Unloading Dock', 'Town Depot', 'Forester', 'Elevator Anchor', 'Fishing Platform'];

// Progress, per section and overall.
let section = '', total = 0, done = 0;
const rows = [];
for (const line of list.split(/\r?\n/)) {
  const head = /^## (.+)/.exec(line);
  if (head) { section = head[1]; rows.push({ section, done: 0, total: 0 }); continue; }
  const box = /^- \[([ x])\]/.exec(line);
  if (!box || !rows.length) continue;
  const row = rows[rows.length - 1];
  row.total++; total++;
  if (box[1] === 'x') { row.done++; done++; }
}
const bar = (d, t) => '#'.repeat(Math.round((20 * d) / Math.max(t, 1))).padEnd(20, '.');
for (const r of rows.filter((r) => r.total)) console.log(`${bar(r.done, r.total)} ${String(r.done).padStart(3)}/${String(r.total).padEnd(3)} ${r.section}`);
console.log(`${bar(done, total)} ${String(done).padStart(3)}/${String(total).padEnd(3)} all (${Math.round((100 * done) / Math.max(total, 1))}%)`);
if (!process.argv.includes('--probe')) process.exit(0);

// Completeness: every model the engine draws must be named in ASSETS.md (a tier "X Mk3" may be named as "X").
const { initSync, Game } = await import(pathToFileURL(path.join(root, 'web/src/wasm/engine.js')).href);
const wasm = initSync({ module: readFileSync(path.join(root, 'web/src/wasm/engine_bg.wasm')) });
const g = Game.new_creative(42, 3);
const pump = (n) => { for (let i = 0; i < n; i++) { g.update(1 / 60); g.begin_work(); while (g.work_step()); while (g.next_event()); } };
for (let i = 0; i < 20000 && !g.ready(); i++) pump(1);
g.toggle_fly();
const items = new Set(g.creative_items());
const names = new Map(), blockItems = new Set();
for (let b = 0; b < g.block_count(); b++) names.set(b, g.block_name(b));
const concrete = [...names].find(([, n]) => n === 'Concrete')[0];
const statics = new Map(), Y = 210, models = new Set(CONTEXT);
let k = 0;
for (const [b, name] of names) {
  const item = g.block_item(b);
  blockItems.add(item);
  if (!item || !items.has(item)) continue;
  const x = (k % 16) * 48 + 8, z = Math.floor(k / 16) * 48 + 8;
  k++;
  g.teleport(x + 0.5, Y + 1, z + 10.5);
  pump(30);
  g.fill_blocks(x - 4, Y - 1, z - 4, x + 4, Y - 1, z + 4, concrete);
  pump(2);
  g.place_item_at(x, Y, z, item, 0);
  pump(20);
  for (let e; (e = g.next_static_box_event()); ) {
    statics.set(`${g.static_box_x()},${g.static_box_y()},${g.static_box_z()}`, e === 1 ? g.static_box_count() + g.static_round_count() : 0);
  }
  let near = 0;
  const [ex, ey, ez] = [g.eye_x(), g.eye_y(), g.eye_z()];
  for (const [ptr, n] of [[g.instance_ptr(), g.instance_count()], [g.round_ptr(), g.round_count()]]) {
    const f = new Float32Array(wasm.memory.buffer, ptr, n * 8);
    for (let i = 0; i < n * 8; i += 8) {
      if (Math.abs(f[i] + ex - x) < 6 && Math.abs(f[i + 2] + ez - z) < 6 && Math.abs(f[i + 1] + ey - Y) < 9) near++;
    }
  }
  if ((statics.get(`${x >> 5},${Y >> 5},${z >> 5}`) ?? 0) > 0 || near > 0) models.add(name);
}
for (const id of items) if (!blockItems.has(id) && g.item_model(id).length > 0) models.add(g.item_name(id));
const word = (n) => new RegExp(`(^|[^\\w-])${n.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}($|[^\\w-])`, 'm').test(list);
const named = (n) => word(n) || word(n.replace(/ Mk\d$/, ''));
const missing = [...models].filter((n) => !named(n)).sort();
console.log(`probe: ${models.size} model assets in the engine, ${missing.length} not in ASSETS.md`);
for (const n of missing) console.log('  missing: ' + n);
process.exit(missing.length ? 1 : 0);
