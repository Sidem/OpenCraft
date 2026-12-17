// Live, layered codebase index built directly from module header comments (`//!` in Rust, `//` or `/*` in TS/JS).
// Shared by `scripts/plan.mjs map` (targeted low-token lookups) and `scripts/check-map.mjs` (layer & header lint).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
export const ENGINE = 'crates/engine/src';

/** Top-level engine modules grouped by architectural layer (single source of truth for map + lint). */
export const ENGINE_LAYERS = {
  facade: ['lib', 'frame', 'api', 'events', 'authority', 'grass_sweep', 'ice_sweep'],
  core: [
    'sim', 'action', 'bytes', 'save', 'join', 'math', 'doors', 'deposits', 'daytime', 'weather',
    'crafting', 'take_apart', 'perks', 'mode', 'tools', 'inventory', 'equipment', 'tool_belt',
    'offhand', 'left_hand', 'line_hook', 'research', 'codex', 'milestones', 'ghosts', 'drones',
    'lifters', 'helpers', 'blueprint', 'signs', 'led', 'street', 'satellites', 'pods', 'opening',
    'settlements', 'elevator', 'shape', 'colour', 'hints', 'lessons', 'quests', 'farm', 'stock', 'fish', 'rest',
    'pickup',
  ],
  factory: ['factory'],
  content: ['block', 'item', 'food', 'wood', 'recipes', 'item_models', 'textures'],
  world: ['chunk', 'world', 'worldgen', 'noise', 'light'],
  hands: [
    'interaction', 'player', 'physics', 'up', 'raycast', 'hitbox', 'camera', 'strategy', 'item_select',
    'belt_line', 'upgrade_aim', 'belt_bend', 'shape_hands', 'colour_hands', 'pipette', 'place_refusal',
    'quarry_preview', 'quarry_view', 'forester_preview', 'net_preview', 'footprint_preview', 'port_view', 'town_preview',
    'ghost_mode', 'ghost_models', 'ghost_build', 'plan_parts', 'power_tools', 'rail_tools', 'rail_snap',
    'train_tools', 'dock_tools', 'cargo_tools', 'site_hands', 'helper_hands', 'drone_hands', 'lifter_hands',
    'stall_lesson', 'need_lesson', 'recipe_lesson', 'upgrade_lesson', 'blueprint_lesson', 'planner_lesson',
    'map_lesson', 'first_steps', 'prospect', 'seismic', 'survey', 'telescope', 'bladerang', 'rope_hands',
    'flame_hands', 'flares', 'rod_hands', 'grab',
  ],
  presentation: [
    'mesher', 'entities', 'avatars', 'halos', 'fire_view', 'wire_props', 'held_light', 'drone_view',
    'companion_view', 'orbit_fx', 'sound', 'minimap', 'ore_guide', 'hand_waste', 'xray', 'static_boxes',
    'view_cone', 'box_pack', 'tier_palette', 'item_guide', 'analytics', 'surroundings', 'animal_view', 'fruit_view', 'townsfolk',
  ],
  coop: ['net'],
};

/** Deterministic core modules: never allowed to import VIEW modules (enforced by check-map.mjs). */
export const CORE = [
  'sim', 'action', 'bytes', 'join', 'math', 'deposits', 'daytime', 'inventory', 'equipment', 'offhand', 'tools',
  'crafting', 'perks', 'mode', 'research', 'codex', 'milestones', 'ghosts', 'drones', 'helpers', 'blueprint',
  'satellites', 'pods', 'opening', 'settlements', 'shape', 'colour', 'factory', 'farm', 'stock', 'fish', 'block', 'item', 'food', 'recipes',
  'chunk', 'world', 'worldgen', 'noise', 'weather', 'lifters', 'rest', 'quests', 'pickup',
];

/** Presentation / local-player-hands / API modules forbidden from being imported by CORE. */
export const VIEW = [
  'api', 'interaction', 'camera', 'strategy', 'avatars', 'analytics', 'minimap', 'sound', 'orbit_fx',
  'drone_view', 'surroundings', 'quarry_preview', 'footprint_preview', 'town_preview', 'ghost_mode', 'upgrade_aim',
  'belt_line', 'power_tools', 'rail_tools', 'train_tools', 'cargo_tools', 'site_hands', 'helper_hands', 'hand_waste',
  'held_light', 'survey', 'prospect', 'seismic', 'shape_hands', 'colour_hands', 'pipette', 'events', 'entities',
  'authority', 'lifter_hands', 'animal_view', 'fruit_view', 'townsfolk',
];

/** Core files explicitly allowed to reference specific VIEW modules, and why. */
export const EXEMPT = {
  'blueprint/hands.rs': { may: VIEW, why: 'the local player blueprint hands, not core' },
  'blueprint/line.rs': { may: VIEW, why: 'the local player blueprint hands, not core' },
  'blueprint/sizing.rs': { may: VIEW, why: 'the local player blueprint hands, not core' },
  'blueprint/repeat.rs': { may: VIEW, why: 'the blueprint prompt, presentation' },
  'factory/belt_model.rs': { may: ['entities'], why: 'draws belt items with the loose-item model (push_item_model)' },
  'factory/router_model.rs': { may: ['entities'], why: 'draws the held item and the filter picks with the loose-item model' },
  'factory/port_marks.rs': { may: ['entities'], why: 'draws the item riding a port stub with the loose-item model' },
};

export const KNOBS = [
  ['Ticks & co-op', 'TICK_RATE (lib.rs), INPUT_DELAY, CHECKSUM_TICKS (net/mod.rs), MAX_PLAYERS (authority.rs)'],
  ['Mining', 'HAND_YIELD, taper (deposits.rs), BELTS (tool_belt/mod.rs), MINER_TIERS (factory/miner.rs)'],
  ['Machines', 'MACHINES (factory/table.rs), SPECS (factory/process/specs.rs), MACHINE_RECIPES, FUELS (recipes/machine.rs)'],
  ['Tier tables', 'BELT_TIERS, POLE_TIERS, GENERATOR_TIERS, LAB_TIERS, BOX_SLOTS, QUARRY_TIERS, PUMP_TIERS (factory/*.rs)'],
  ['Research & hand', 'TECHS (research/techs.rs + ring files), RECIPES (recipes/mod.rs), timing (recipes/timing.rs)'],
  ['Towns & elevator', 'UPKEEP_PER_MINUTE, ORDERS (settlements/orders.rs), perks (settlements/perks/), ORDERS/DRAW (elevator/mod.rs)'],
  ['World & weather', 'SEA_LEVEL (worldgen/mod.rs), biomes (worldgen/biome.rs), ores (worldgen/geology.rs), WATER_DELAY (sim/water.rs), air/climate (weather/)'],
];

const SKIP_DIRS = new Set(['node_modules', 'target', 'dist', '.git', 'wasm', '__pycache__']);
const rel = (p) => path.relative(ROOT, p).split(path.sep).join('/');

export function* walkFiles(dir, exts) {
  if (!fs.existsSync(dir)) return;
  const entries = fs.readdirSync(dir, { withFileTypes: true }).sort((a, b) => a.name.localeCompare(b.name));
  for (const e of entries) {
    if (SKIP_DIRS.has(e.name)) continue;
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (e.name === 'tests') continue;
      yield* walkFiles(p, exts);
    } else if (exts.some((ext) => e.name.endsWith(ext))) {
      if (e.name === 'tests.rs') continue;
      yield p;
    }
  }
}

/** Extract a concise 1-line summary from a file's top header comment (`//!`, `//`, `/*`, `"""`). */
export function readHeader(filePath) {
  const fd = fs.openSync(filePath, 'r');
  const buf = Buffer.alloc(1024);
  const n = fs.readSync(fd, buf, 0, buf.length, 0);
  fs.closeSync(fd);
  const lines = buf.toString('utf8', 0, n).replace(/^\uFEFF/, '').split(/\r?\n/);
  const first = (lines[0] ?? '').trim();
  const isRust = filePath.endsWith('.rs');
  let raw = '';

  if (isRust) {
    if (!first.startsWith('//!')) return null;
    const parts = [];
    for (const l of lines) {
      const t = l.trim();
      if (!t.startsWith('//!')) break;
      const body = t.slice(3).trim();
      if (!body) break;
      parts.push(body);
      if (parts.join(' ').length > 130) break;
    }
    raw = parts.join(' ');
  } else if (first.startsWith('//')) {
    const parts = [];
    for (const l of lines) {
      const t = l.trim();
      if (!t.startsWith('//')) break;
      const body = t.slice(2).trim();
      if (!body) break;
      parts.push(body);
      if (parts.join(' ').length > 130) break;
    }
    raw = parts.join(' ');
  } else if (first.startsWith('/*')) {
    const parts = [];
    for (const l of lines) {
      const t = l.trim();
      parts.push(t.replace(/^\/\*+\s*/, '').replace(/\*\/$/, '').replace(/^\*\s*/, '').trim());
      if (t.includes('*/') || parts.join(' ').length > 130) break;
    }
    raw = parts.filter(Boolean).join(' ');
  } else if (filePath.endsWith('.py') && (first.startsWith('"""') || first.startsWith('# '))) {
    raw = first.replace(/^"""/, '').replace(/"""$/, '').replace(/^#\s*/, '').trim();
  } else {
    return null;
  }

  raw = raw.replace(/\s+/g, ' ').trim();
  if (!raw) return null;
  const sent = raw.match(/^(.{18,120}?\.)(?:\s|$)/);
  const out = sent ? sent[1] : raw;
  return out.length > 120 ? out.slice(0, 117) + '...' : out;
}

const layerByMod = new Map();
for (const [layer, mods] of Object.entries(ENGINE_LAYERS)) {
  for (const m of mods) layerByMod.set(m, layer);
}

/** Collect all indexed source files with layer, relative path, and live 1-line header summary. */
export function buildIndex() {
  const entries = [];
  for (const p of walkFiles(path.join(ROOT, ENGINE), ['.rs'])) {
    const r = rel(p);
    const sub = r.slice(ENGINE.length + 1);
    const top = sub.split('/')[0].replace(/\.rs$/, '');
    entries.push({ root: 'engine', layer: layerByMod.get(top) ?? 'unclassified', area: top, path: r, header: readHeader(p) ?? '' });
  }
  for (const p of walkFiles(path.join(ROOT, 'web/src'), ['.ts'])) {
    const r = rel(p);
    const sub = r.slice('web/src/'.length);
    const seg = sub.includes('/') ? sub.split('/')[0] : 'root';
    entries.push({ root: 'web', layer: `web/${seg}`, area: seg, path: r, header: readHeader(p) ?? '' });
  }
  for (const p of walkFiles(path.join(ROOT, 'signal/src'), ['.ts'])) {
    entries.push({ root: 'signal', layer: 'signal', area: 'signal', path: rel(p), header: readHeader(p) ?? '' });
  }
  for (const p of walkFiles(path.join(ROOT, 'scripts'), ['.mjs'])) {
    entries.push({ root: 'scripts', layer: 'scripts', area: 'scripts', path: rel(p), header: readHeader(p) ?? '' });
  }
  return entries;
}

/** Compact layered overview (~45 lines) replacing cold-start reads of CODEMAP.md. */
export function formatOverview() {
  const idx = buildIndex();
  const byLayer = new Map();
  for (const e of idx) {
    if (!byLayer.has(e.layer)) byLayer.set(e.layer, []);
    byLayer.get(e.layer).push(e);
  }
  const lines = [
    'TekBloom live code map (from module headers; drill in with `node scripts/plan.mjs map <layer|keyword>`):',
    '',
    'ENGINE (crates/engine/src) — outer -> inner (core never imports hands/view/api):',
  ];
  const layerOrder = ['facade', 'core', 'factory', 'content', 'world', 'hands', 'presentation', 'coop'];
  for (const l of layerOrder) {
    const list = byLayer.get(l) ?? [];
    const mods = ENGINE_LAYERS[l] ?? [];
    const preview = mods.length <= 12 ? mods.join(', ') : `${mods.slice(0, 12).join(', ')} (+${mods.length - 12} more)`;
    lines.push(`  ${l.padEnd(13)} (${String(list.length).padStart(3)} files)  ${preview}`);
  }
  lines.push('', 'WEB HOST (web/src — thin TypeScript/WebGL2 layer; zero game state):');
  for (const seg of ['root', 'render', 'ui', 'audio', 'net', 'save', 'console']) {
    const list = byLayer.get(`web/${seg}`) ?? [];
    if (!list.length) continue;
    const names = [...new Set(list.map((e) => path.basename(e.path, '.ts')))];
    const preview = names.length <= 10 ? names.join(', ') : `${names.slice(0, 10).join(', ')} (+${names.length - 10} more)`;
    lines.push(`  ${`web/${seg}`.padEnd(13)} (${String(list.length).padStart(3)} files)  ${preview}`);
  }
  lines.push('', 'OUTSIDE THE GAME:');
  for (const l of ['signal', 'scripts']) {
    const list = byLayer.get(l) ?? [];
    lines.push(`  ${l.padEnd(13)} (${String(list.length).padStart(3)} files)  ${list.map((e) => path.basename(e.path)).join(', ')}`);
  }
  lines.push('  tools/art     Python art pack pipeline (build.py, check.py, grade.py, trees.py, woods.py)');
  lines.push('  tools/farm-model  Standalone Rust agronomy & fisheries model');
  lines.push('', 'Tips: `map <layer>` (e.g. `map core`, `map factory`, `map web/render`), `map <keyword>` (e.g. `map weather`), `map --knobs`.');
  return lines.join('\n');
}

/** Query the live index by layer name, area, path substring, or header keyword. */
export function formatQuery(rawTerm, limit = 60) {
  const term = rawTerm.toLowerCase();
  const idx = buildIndex();
  const exactLayer = idx.filter((e) => e.layer.toLowerCase() === term || e.area.toLowerCase() === term);
  const hits = exactLayer.length
    ? exactLayer
    : idx.filter((e) => e.path.toLowerCase().includes(term) || e.header.toLowerCase().includes(term));

  if (!hits.length) return `No modules matching "${rawTerm}". Run \`node scripts/plan.mjs map\` for layers.`;
  const shown = hits.slice(0, limit);
  const lines = [`Matches for "${rawTerm}" (${hits.length} file${hits.length === 1 ? '' : 's'}${hits.length > limit ? `, showing ${limit}` : ''}):`];
  let lastLayer = '';
  for (const h of shown) {
    if (h.layer !== lastLayer) {
      lines.push(`\n[${h.layer}]`);
      lastLayer = h.layer;
    }
    const shortPath = h.path.replace(/^crates\/engine\/src\//, 'engine/').replace(/^web\/src\//, 'web/');
    lines.push(`  ${shortPath}: ${h.header || '(no header)'}`);
  }
  if (hits.length > limit) lines.push(`\n... ${hits.length - limit} more; narrow your query.`);
  return lines.join('\n');
}

export function formatKnobs() {
  return ['Where tuning knobs live (named constants atop each module):', ...KNOBS.map(([k, v]) => `  ${k.padEnd(18)} ${v}`)].join('\n');
}
