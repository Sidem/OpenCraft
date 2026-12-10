// Doc pointers that lead nowhere: every `docs/…`, `plan/…` or `scripts/…` file named in source, guides and docs must
// exist. Warns (exit 0) with the list; `--strict` fails on any. `plan/` and `docs/specs/` are local only (.gitignore), so
// where they are absent (a fresh clone, a git worktree) pointers into them are not judged.
//   node scripts/check-refs.mjs [--strict]
// To retire a doc: point its readers somewhere that exists, or drop the pointer.
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const SOURCES = ['crates', 'web/src', 'scripts', 'signal/src', 'docs', 'CLAUDE.md'];
const SKIP = /node_modules|[\\/]target[\\/]|[\\/]wasm[\\/]|[\\/]legacy[\\/]/;
const POINTER = /\b((?:docs|plan|scripts)\/[A-Za-z0-9_\-./]+?\.(?:md|mjs|jsonl|json|js))\b/g;
const LOCAL_ONLY = ['plan/', 'docs/specs/'];

const files = [];
const walk = (p) => {
  if (SKIP.test(p) || !existsSync(p)) return;
  if (statSync(p).isDirectory()) for (const f of readdirSync(p)) walk(path.join(p, f));
  else if (/\.(rs|ts|mjs|md|css)$/.test(p)) files.push(p);
};
for (const s of SOURCES) walk(path.join(root, s));

const missing = new Map();
for (const f of files) {
  for (const m of readFileSync(f, 'utf8').matchAll(POINTER)) {
    const ref = m[1];
    const local = LOCAL_ONLY.find((d) => ref.startsWith(d));
    if (existsSync(path.join(root, ref)) || (local && !existsSync(path.join(root, local)))) continue;
    if (!missing.has(ref)) missing.set(ref, new Set());
    missing.get(ref).add(path.relative(root, f).replaceAll('\\', '/'));
  }
}
const pointers = [...missing.values()].reduce((n, s) => n + s.size, 0);
for (const [ref, where] of [...missing].sort()) console.log(`${ref} (${where.size}): ${[...where].slice(0, 3).join(', ')}${where.size > 3 ? ', …' : ''}`);
console.log(missing.size ? `${missing.size} missing docs named in ${pointers} files` : 'every named doc exists');
process.exit(missing.size && process.argv.includes('--strict') ? 1 : 0);
