// Weak-machine performance gate: `npm run perf [-- <save.ocworld>] [--update]` (default artifacts/bench/factory.ocworld,
// local only). Builds the page into artifacts/bench/dist, then times the engine standing still for 30 s
// (bench-flight.mjs `still`: frames over 8 ms, meshes made) and the browser with its script slowed 4×, 3 runs each
// (frame-bench.mjs): uncapped for what a frame costs (median p50, p95), and at 60 Hz vsync as players have it for the
// frames that miss it (median count over 25 ms). Timings belong to a machine: the first run stores them in
// artifacts/bench/perf-baseline.json, later runs fail when one is worse by more than `TOLERANCE` (`--update` stores the
// new ones). Needs `npm run build:wasm` first; keep the machine idle while it runs (other load skews every number).
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const TOLERANCE = 0.15;
/** Counts that may grow by this many before they fail (a frame or two of noise). */
const SLACK = { over8: 2, missed: 5 };
const args = process.argv.slice(2);
const save = path.resolve(args.find((a) => !a.startsWith('--')) ?? path.join(root, 'artifacts/bench/factory.ocworld'));
const store = path.join(root, 'artifacts/bench/perf-baseline.json');
const dist = path.join(root, 'artifacts/bench/dist');

const run = (cmd, cmdArgs, env = {}) => {
  const r = spawnSync(cmd, cmdArgs, { cwd: root, encoding: 'utf8', shell: process.platform === 'win32', env: { ...process.env, ...env }, maxBuffer: 64 << 20 });
  if (r.status !== 0) throw new Error(`${cmd} ${cmdArgs.join(' ')} failed:\n${r.stdout}${r.stderr}`);
  return r.stdout;
};
const num = (text, re, what) => {
  const m = text.match(re);
  if (!m) throw new Error(`no ${what} in:\n${text}`);
  return Number(m[1]);
};

if (!existsSync(save)) throw new Error(`no save at ${save}: pass one`);
run('npx', ['vite', 'build', '--outDir', dist, '--emptyOutDir']);
const still = run('node', ['scripts/bench-flight.mjs', save, '30', '0', '8', '0', 'still']);
const weak = { CPU: '4', ONLY_PLAYING: '1', REPEAT: '3' };
const uncapped = run('node', ['scripts/frame-bench.mjs', dist, 'chrome', 'gpu', save], weak);
const vsync = run('node', ['scripts/frame-bench.mjs', dist, 'chrome', 'gpu', save], { ...weak, VSYNC: '1' });
const now = {
  over8: num(still, /over 8 ms: (\d+)/, 'standing frames over 8 ms'),
  meshes: num(still, /meshes (\d+)/, 'standing meshes'),
  p50: num(uncapped, /median of \d+: p50 ([\d.]+)/, 'p50'),
  p95: num(uncapped, /p95 ([\d.]+) \[/, 'p95'),
  missed: num(vsync, />25ms ([\d.]+) \[/, 'frames over 25 ms at vsync'),
};
console.log(`standing 30 s: ${now.over8} frames over 8 ms, ${now.meshes} meshes; cpu×4: p50 ${now.p50} p95 ${now.p95} ms uncapped, ${now.missed} frames over 25 ms at vsync`);

if (args.includes('--update') || !existsSync(store)) {
  writeFileSync(store, JSON.stringify({ save: path.basename(save), ...now }, null, 2));
  console.log(`stored as this machine's baseline: ${path.relative(root, store)}`);
} else {
  const was = JSON.parse(readFileSync(store, 'utf8'));
  const worse = Object.keys(now).filter((k) => now[k] > was[k] * (1 + TOLERANCE) + (SLACK[k] ?? 0));
  for (const k of worse) console.log(`worse: ${k} ${was[k]} → ${now[k]}`);
  console.log(worse.length ? `${worse.length} number(s) worse than the baseline` : 'no worse than the baseline');
  process.exit(worse.length ? 1 : 0);
}
