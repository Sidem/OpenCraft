// Zero-dependency CLI for TekBloom's structured plan store (`plan/`), live code map, art coverage, and integrity lint.
//   node scripts/plan.mjs status | next [n] | brief <ID|next> | decisions [--tag T] [--search Q] [--all]
//   node scripts/plan.mjs questions [--all] | map [query|--knobs] | art [--missing] | done <ID> [--note "..."] | check
import fs from 'node:fs';
import path from 'node:path';
import { ROOT, formatOverview, formatQuery, formatKnobs } from './codemap.mjs';

const PLAN_DIR = path.join(ROOT, 'plan');
const TASKS_FILE = path.join(PLAN_DIR, 'tasks.json');
const DONE_FILE = path.join(PLAN_DIR, 'done.jsonl');
const DECISIONS_FILE = path.join(PLAN_DIR, 'decisions.jsonl');
const QUESTIONS_FILE = path.join(PLAN_DIR, 'questions.jsonl');
const SPECS_DIR = path.join(ROOT, 'docs/specs');

const VALID_TASK_STATUS = new Set(['next', 'queued', 'in_progress', 'paused', 'parked', 'dropped']);
const VALID_DECISION_STATUS = new Set(['active', 'superseded']);
const VALID_QUESTION_STATUS = new Set(['open', 'resolved']);
const TRACK_LABELS = {
  food: 'Food & Farming (Next)',
  living: 'Living World & Feel',
  sea: 'Sea & Ships',
  materials: 'Geology, Materials & Chemistry',
  art: 'TekBloom Art (Sculta)',
  wave4: 'Long-term & Space Elevator',
  backlog: 'Backlog (Parked / Paused)',
};

function readJsonl(file) {
  if (!fs.existsSync(file)) return [];
  const lines = fs.readFileSync(file, 'utf8').split(/\r?\n/).filter((l) => l.trim());
  return lines.map((l, i) => {
    try { return JSON.parse(l); } catch (e) { throw new Error(`${path.relative(ROOT, file)}:${i + 1}: ${e.message}`); }
  });
}

function loadPlan() {
  if (!fs.existsSync(TASKS_FILE)) return null;
  const tasks = JSON.parse(fs.readFileSync(TASKS_FILE, 'utf8'));
  const done = readJsonl(DONE_FILE);
  const decisions = readJsonl(DECISIONS_FILE);
  const questions = readJsonl(QUESTIONS_FILE);
  return { tasks, done, decisions, questions };
}

function pkgVersion() {
  try { return JSON.parse(fs.readFileSync(path.join(ROOT, 'package.json'), 'utf8')).version; } catch { return '?'; }
}

function activeQueue(tasks) {
  return tasks.filter((t) => t.status === 'in_progress' || t.status === 'next' || t.status === 'queued')
    .sort((a, b) => a.rank - b.rank);
}

function isMet(depId, doneIds) { return doneIds.has(depId); }

function cmdStatus() {
  const p = loadPlan();
  if (!p) { console.log('No local plan/ folder found.'); return; }
  const doneIds = new Set(p.done.map((d) => d.id));
  const open = activeQueue(p.tasks);
  const paused = p.tasks.filter((t) => t.status === 'paused');
  const parked = p.tasks.filter((t) => t.status === 'parked');
  const openQs = p.questions.filter((q) => q.status === 'open');
  const activeDecs = p.decisions.filter((d) => d.status === 'active');
  const totalSess = open.reduce((s, t) => s + (t.sessions || 0), 0);

  console.log(`TekBloom Plan  v${pkgVersion()}  |  ${open.length} open (${totalSess} sess) · ${paused.length} paused · ${parked.length} parked · ${openQs.length} open Qs · ${activeDecs.length} active decisions`);
  console.log('');
  const byTrack = new Map();
  for (const t of open) {
    if (!byTrack.has(t.track)) byTrack.set(t.track, []);
    byTrack.get(t.track).push(t);
  }
  for (const [track, list] of byTrack) {
    const sess = list.reduce((s, t) => s + (t.sessions || 0), 0);
    console.log(`== ${TRACK_LABELS[track] ?? track} (${list.length} tasks, ${sess} sess) ==`);
    for (const t of list) {
      const marker = t.status === 'in_progress' ? '[WIP]' : t.status === 'next' ? '[NEXT]' : '     ';
      const unmet = (t.needs ?? []).filter((n) => !isMet(n, doneIds));
      const depStr = unmet.length ? `  (needs: ${unmet.join(', ')})` : '';
      const qCount = openQs.filter((q) => q.task === t.id).length;
      const qStr = qCount ? `  [${qCount} Q]` : '';
      console.log(`  ${String(t.rank).padStart(2)}. ${marker} ${t.id.padEnd(13)} ${t.title} (${t.sessions}s)${depStr}${qStr}`);
    }
    console.log('');
  }
  if (paused.length) {
    console.log(`Paused: ${paused.map((t) => `${t.id} (${t.title})`).join('; ')}`);
  }
  console.log(`Parked backlog: ${parked.length} items (${parked.map((t) => t.id).join(', ')})`);
  console.log('\nCommands: `plan next`, `plan brief <ID|next>`, `plan questions`, `plan decisions --tag <t>`, `plan map [area]`, `npm run hub`');
}

function cmdNext(count = 5) {
  const p = loadPlan();
  if (!p) { console.log('No local plan/ folder found.'); return; }
  const doneIds = new Set(p.done.map((d) => d.id));
  const openQs = p.questions.filter((q) => q.status === 'open');
  const queue = activeQueue(p.tasks).slice(0, count);
  console.log(`Next ${queue.length} open tasks (v${pkgVersion()}):`);
  for (const t of queue) {
    const unmet = (t.needs ?? []).filter((n) => !isMet(n, doneIds));
    const qCount = openQs.filter((q) => q.task === t.id).length;
    console.log(`  ${t.rank}. [${t.status}] ${t.id} (${t.sessions}s, impact ${t.impact}) — ${t.title}`);
    if (unmet.length) console.log(`     needs: ${unmet.join(', ')}`);
    if (t.spec) console.log(`     spec:  ${t.spec}`);
    if (qCount) console.log(`     open questions: ${qCount} (run \`plan brief ${t.id}\`)`);
  }
}

function cmdBrief(target) {
  const p = loadPlan();
  if (!p) { console.log('No local plan/ folder found.'); return; }
  const doneIds = new Set(p.done.map((d) => d.id));
  let task;
  if (!target || target.toLowerCase() === 'next') {
    const q = activeQueue(p.tasks);
    task = q.find((t) => (t.needs ?? []).every((n) => isMet(n, doneIds))) ?? q[0];
  } else {
    task = p.tasks.find((t) => t.id.toLowerCase() === target.toLowerCase());
  }
  if (!task) { console.error(`Task "${target}" not found in plan/tasks.json.`); process.exit(1); }

  const unmet = (task.needs ?? []).filter((n) => !isMet(n, doneIds));
  console.log(`# TASK BRIEF: ${task.id}`);
  console.log(`Title:    ${task.title}`);
  console.log(`Track:    ${TRACK_LABELS[task.track] ?? task.track} | Status: ${task.status} | Rank: ${task.rank} | Impact: ${task.impact}/5 | Est: ${task.sessions} sess`);
  console.log(`Tags:     ${(task.tags ?? []).join(', ')}`);
  console.log(`Needs:    ${(task.needs ?? []).length ? task.needs.map((n) => `${n}${isMet(n, doneIds) ? ' (done)' : ' (UNMET)'}`).join(', ') : 'none'}`);
  if (unmet.length) console.log(`WARNING:  Blocked on unmet dependencies: ${unmet.join(', ')}`);
  if (task.spec) console.log(`Spec:     ${task.spec}  (read this before designing/coding)`);
  if (task.notes) console.log(`Notes:    ${task.notes}`);
  console.log(`Done when: ${task.done_when}`);

  const qs = p.questions.filter((q) => q.status === 'open' && q.task === task.id);
  if (qs.length) {
    console.log('\n## Open questions to confirm with the user first');
    for (const q of qs) console.log(`- [${q.id}] ${q.question}\n  Recommendation: ${q.recommendation}`);
  }

  const tagSet = new Set(['always', ...(task.tags ?? [])]);
  const relevant = p.decisions.filter((d) => d.status === 'active' && (d.tags ?? []).some((t) => tagSet.has(t)));
  const always = relevant.filter((d) => (d.tags ?? []).includes('always'));
  const scoped = relevant.filter((d) => !(d.tags ?? []).includes('always'));

  console.log(`\n## Binding decisions (${always.length} universal + ${scoped.length} matching [${(task.tags ?? []).join(', ')}])`);
  for (const d of always) console.log(`- [${d.id}] ${d.rule}`);
  if (scoped.length) {
    console.log('');
    for (const d of scoped) console.log(`- [${d.id} | ${d.tags.join(',')}] ${d.rule}`);
  }
  console.log('\nNext: run `node scripts/plan.mjs map <area>` for relevant files, and read area `CLAUDE.md` as needed.');
}

function cmdDecisions(args) {
  const p = loadPlan();
  if (!p) { console.log('No local plan/ folder found.'); return; }
  const showAll = args.includes('--all');
  const tagIdx = args.indexOf('--tag');
  const tag = tagIdx >= 0 ? args[tagIdx + 1]?.toLowerCase() : null;
  const searchIdx = args.indexOf('--search');
  const search = searchIdx >= 0 ? args[searchIdx + 1]?.toLowerCase() : null;

  let list = showAll ? p.decisions : p.decisions.filter((d) => d.status === 'active');
  if (tag) list = list.filter((d) => (d.tags ?? []).some((t) => t.toLowerCase() === tag));
  if (search) list = list.filter((d) => d.rule.toLowerCase().includes(search) || d.id.toLowerCase().includes(search));

  console.log(`Decisions (${list.length}${showAll ? ', including superseded' : ' active'}):`);
  for (const d of list) {
    const st = d.status === 'superseded' ? ` [SUPERSEDED by ${d.superseded_by}]` : '';
    console.log(`  ${d.id} (${d.date}) [${(d.tags ?? []).join(',')}]${st}: ${d.rule}`);
  }
}

function cmdQuestions(args) {
  const p = loadPlan();
  if (!p) { console.log('No local plan/ folder found.'); return; }
  const showAll = args.includes('--all');
  const list = showAll ? p.questions : p.questions.filter((q) => q.status === 'open');
  if (!list.length) { console.log('No open questions.'); return; }
  console.log(`Questions (${list.length}):`);
  for (const q of list) {
    console.log(`  ${q.id} [${q.status} | ${q.task}]: ${q.question}`);
    if (q.recommendation) console.log(`     rec: ${q.recommendation}`);
  }
}

function cmdArt(args) {
  const showMissing = args.includes('--missing');
  const texFiles = [path.join(ROOT, 'crates/engine/src/block/tex.rs'), path.join(ROOT, 'crates/engine/src/block/tex/later.rs')];
  const defined = new Map();
  for (const f of texFiles) {
    if (!fs.existsSync(f)) continue;
    const src = fs.readFileSync(f, 'utf8');
    for (const m of src.matchAll(/pub const ([A-Z0-9_]+)\s*:\s*u16\s*=\s*(\d+)\s*;/g)) {
      defined.set(+m[2], m[1]);
    }
  }
  const packPath = path.join(ROOT, 'web/src/art/pack.json');
  const pack = fs.existsSync(packPath) ? JSON.parse(fs.readFileSync(packPath, 'utf8')) : [];
  const painted = new Map(pack.map((e) => [e.layer, e.name]));
  const maxLayer = Math.max(...defined.keys(), ...painted.keys(), 0);
  const missingNamed = [...defined.entries()].filter(([id]) => !painted.has(id)).sort((a, b) => a[0] - b[0]);

  console.log(`Art pack coverage: ${painted.size} painted layers in web/src/art/pack.json (highest layer id: ${maxLayer}).`);
  console.log(`Explicitly numbered tex constants: ${defined.size} total, ${defined.size - missingNamed.length} painted, ${missingNamed.length} engine-placeholder only.`);
  if (showMissing && missingNamed.length) {
    console.log('\nUnpainted named tex constants (engine placeholder):');
    for (const [id, name] of missingNamed) console.log(`  ${String(id).padStart(4)}  ${name}`);
  } else if (missingNamed.length) {
    console.log('Run `node scripts/plan.mjs art --missing` to list unpainted named layers.');
  }
}

function cmdDone(args) {
  const id = args[0];
  if (!id) { console.error('Usage: node scripts/plan.mjs done <ID> [--note "..."]'); process.exit(1); }
  const p = loadPlan();
  if (!p) { console.error('No plan/ directory found.'); process.exit(1); }
  const idx = p.tasks.findIndex((t) => t.id.toLowerCase() === id.toLowerCase());
  if (idx < 0) { console.error(`Task "${id}" not found in plan/tasks.json.`); process.exit(1); }
  const task = p.tasks[idx];
  const openQs = p.questions.filter((q) => q.status === 'open' && q.task === task.id);
  if (openQs.length) {
    console.error(`Refusing to close ${task.id}: resolve open questions first (${openQs.map((q) => q.id).join(', ')}).`);
    process.exit(1);
  }
  const noteIdx = args.indexOf('--note');
  const note = noteIdx >= 0 ? args[noteIdx + 1] : undefined;
  const entry = {
    id: task.id,
    title: task.title,
    track: task.track,
    date: new Date().toISOString().slice(0, 10),
    version: `v${pkgVersion()}`,
    ...(note ? { note } : {}),
  };
  p.tasks.splice(idx, 1);
  const nextOpen = activeQueue(p.tasks)[0];
  if (nextOpen && nextOpen.status === 'queued') nextOpen.status = 'next';
  fs.writeFileSync(TASKS_FILE, JSON.stringify(p.tasks, null, 2) + '\n');
  fs.appendFileSync(DONE_FILE, JSON.stringify(entry) + '\n');
  console.log(`Marked ${task.id} done -> plan/done.jsonl (${entry.version}).`);
  if (task.spec && !p.tasks.some((t) => t.spec === task.spec)) {
    console.log(`Spec "${task.spec}" has no remaining open tasks: move it to docs/specs/archive/.`);
  }
}

function cmdCheck() {
  if (!fs.existsSync(PLAN_DIR)) {
    console.log('plan/ absent (local-only); skipped');
    process.exit(0);
  }
  const failures = [];
  let p;
  try { p = loadPlan(); } catch (e) { console.log(`FAIL parse: ${e.message}`); process.exit(1); }

  const taskIds = new Set();
  const doneIds = new Set(p.done.map((d) => d.id));
  const usedSpecs = new Set();

  for (const t of p.tasks) {
    if (!t.id || !t.title || !t.track || !t.done_when) failures.push(`task ${t.id || '?'}: missing required field (id/title/track/done_when)`);
    if (taskIds.has(t.id)) failures.push(`task ${t.id}: duplicate id`);
    taskIds.add(t.id);
    if (!VALID_TASK_STATUS.has(t.status)) failures.push(`task ${t.id}: invalid status "${t.status}"`);
    if (typeof t.rank !== 'number') failures.push(`task ${t.id}: numeric rank required`);
    if (!Array.isArray(t.needs)) failures.push(`task ${t.id}: needs must be an array`);
    if (!Array.isArray(t.tags) || !t.tags.length) failures.push(`task ${t.id}: tags must be a non-empty array`);
    if (t.spec) {
      usedSpecs.add(t.spec);
      if (!fs.existsSync(path.join(ROOT, t.spec))) failures.push(`task ${t.id}: spec "${t.spec}" does not exist`);
    }
  }
  for (const t of p.tasks) {
    for (const dep of t.needs ?? []) {
      if (!taskIds.has(dep) && !doneIds.has(dep)) failures.push(`task ${t.id}: unknown dependency "${dep}"`);
    }
  }
  // Cycle detection on open tasks
  const byId = new Map(p.tasks.map((t) => [t.id, t]));
  const state = new Map();
  const visit = (id, trail) => {
    if (state.get(id) === 2) return;
    if (state.get(id) === 1) { failures.push(`dependency cycle: ${[...trail, id].join(' -> ')}`); return; }
    state.set(id, 1);
    for (const dep of byId.get(id)?.needs ?? []) if (byId.has(dep)) visit(dep, [...trail, id]);
    state.set(id, 2);
  };
  for (const t of p.tasks) visit(t.id, []);

  // Orphan active specs check (docs/specs/*.md excluding archive/)
  if (fs.existsSync(SPECS_DIR)) {
    for (const e of fs.readdirSync(SPECS_DIR, { withFileTypes: true })) {
      if (!e.isFile() || !e.name.endsWith('.md')) continue;
      const sp = `docs/specs/${e.name}`;
      if (!usedSpecs.has(sp)) failures.push(`orphan spec ${sp}: no task in plan/tasks.json references it (move to docs/specs/archive/)`);
    }
  }

  // Decisions validation
  const decIds = new Set();
  for (const d of p.decisions) {
    if (!d.id || !d.date || !d.rule) failures.push(`decision ${d.id || '?'}: missing id/date/rule`);
    if (decIds.has(d.id)) failures.push(`decision ${d.id}: duplicate id`);
    decIds.add(d.id);
    if (!VALID_DECISION_STATUS.has(d.status)) failures.push(`decision ${d.id}: invalid status "${d.status}"`);
    if (d.status === 'active' && d.superseded_by) failures.push(`decision ${d.id}: active decision has superseded_by`);
    if (d.status === 'superseded' && !d.superseded_by) failures.push(`decision ${d.id}: superseded decision missing superseded_by`);
  }
  for (const d of p.decisions) {
    if (d.superseded_by && !decIds.has(d.superseded_by)) failures.push(`decision ${d.id}: superseded_by "${d.superseded_by}" does not exist`);
  }

  // Questions validation
  const qIds = new Set();
  for (const q of p.questions) {
    if (!q.id || !q.task || !q.question) failures.push(`question ${q.id || '?'}: missing id/task/question`);
    if (qIds.has(q.id)) failures.push(`question ${q.id}: duplicate id`);
    qIds.add(q.id);
    if (!VALID_QUESTION_STATUS.has(q.status)) failures.push(`question ${q.id}: invalid status "${q.status}"`);
    if (q.status === 'open' && !taskIds.has(q.task)) failures.push(`question ${q.id}: open question points to missing/done task "${q.task}"`);
  }

  for (const f of failures) console.log(`FAIL ${f}`);
  if (failures.length) { console.log(`${failures.length} plan problem(s)`); process.exit(1); }
  const open = activeQueue(p.tasks).length;
  const actDec = p.decisions.filter((d) => d.status === 'active').length;
  const openQ = p.questions.filter((q) => q.status === 'open').length;
  console.log(`plan ok (${open} open tasks, ${actDec} active decisions, ${openQ} open questions)`);
}

const [cmd = 'status', ...rest] = process.argv.slice(2);
switch (cmd) {
  case 'status': cmdStatus(); break;
  case 'next': cmdNext(+(rest[0] || 5)); break;
  case 'brief': cmdBrief(rest[0]); break;
  case 'decisions': cmdDecisions(rest); break;
  case 'questions': cmdQuestions(rest); break;
  case 'map':
    if (rest.includes('--knobs')) console.log(formatKnobs());
    else if (rest.length) console.log(formatQuery(rest.join(' ')));
    else console.log(formatOverview());
    break;
  case 'art': cmdArt(rest); break;
  case 'done': cmdDone(rest); break;
  case 'check': cmdCheck(); break;
  default:
    console.log('Usage: node scripts/plan.mjs [status|next [n]|brief <ID|next>|decisions|questions|map [query|--knobs]|art [--missing]|done <ID>|check]');
    process.exit(cmd === 'help' || cmd === '--help' ? 0 : 1);
}
