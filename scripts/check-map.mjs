// Enforces module headers (powering `scripts/plan.mjs map`), engine layer classification, and deterministic-core
// isolation (CORE never imports VIEW). Exits 1 on any failure and prints only the failures.
//   node scripts/check-map.mjs   (part of npm run check)
import fs from 'node:fs';
import path from 'node:path';
import { ROOT, ENGINE, ENGINE_LAYERS, CORE, VIEW, EXEMPT, walkFiles, readHeader } from './codemap.mjs';

const failures = [];
const rel = (p) => path.relative(ROOT, p).split(path.sep).join('/');

// 1. Every top-level engine module is classified into ENGINE_LAYERS (so nothing escapes the live map or core/view split).
const classified = new Set(Object.values(ENGINE_LAYERS).flat());
for (const e of fs.readdirSync(path.join(ROOT, ENGINE), { withFileTypes: true })) {
  if (e.name === 'tests' || e.name === 'tests.rs' || e.name === 'CLAUDE.md') continue;
  const stem = e.name.replace(/\.rs$/, '');
  if (!classified.has(stem)) {
    failures.push(`layer: engine module "${e.name}" is missing from ENGINE_LAYERS in scripts/codemap.mjs`);
  }
}

// 2. Every non-test engine (.rs) and web (.ts) module starts with a descriptive header comment (`//!`, `//`, or `/*`).
for (const p of walkFiles(path.join(ROOT, ENGINE), ['.rs'])) {
  if (!readHeader(p)) failures.push(`header: ${rel(p)} must start with a \`//!\` module summary`);
}
for (const p of walkFiles(path.join(ROOT, 'web/src'), ['.ts'])) {
  if (!readHeader(p)) failures.push(`header: ${rel(p)} must start with a \`//\` or \`/*\` module summary`);
}

// 3. The deterministic core never imports a presentation / hands / API module (`crate::x` with x in VIEW).
const view = new Set(VIEW);
for (const top of CORE) {
  const file = path.join(ROOT, ENGINE, `${top}.rs`);
  const dir = path.join(ROOT, ENGINE, top);
  const files = [...(fs.existsSync(file) ? [file] : []), ...(fs.existsSync(dir) ? [...walkFiles(dir, ['.rs'])] : [])];
  for (const f of files) {
    const r = rel(f).slice(ENGINE.length + 1);
    const src = fs.readFileSync(f, 'utf8');
    const named = [...src.matchAll(/crate::(\w+)/g)].map((m) => m[1]);
    for (const [, group] of src.matchAll(/crate::\{([^}]*)\}/g)) {
      named.push(...group.split(',').map((g) => g.trim().split('::')[0]));
    }
    for (const n of new Set(named)) {
      if (view.has(n) && !EXEMPT[r]?.may.includes(n)) {
        failures.push(`layer: core file ${r} names crate::${n}`);
      }
    }
  }
}

for (const line of failures) console.log(line);
console.log(failures.length ? `${failures.length} map or layer problem(s)` : 'code map headers and core layer ok');
process.exit(failures.length ? 1 : 0);
