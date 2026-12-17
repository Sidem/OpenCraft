# TekBloom: notes for coding agents

Browser voxel sandbox × factory builder: a deterministic 60 Hz Rust → wasm engine (`crates/engine`) with a thin TypeScript/WebGL2 host (`web/src`). Live at <https://sidem.github.io/TekBloom/>.

## Session start (minimal tokens — do NOT read whole docs upfront)

1. Run `node scripts/plan.mjs brief next` (or `brief <TASK_ID>`). It prints the exact task, acceptance criteria, open questions to confirm first, its linked spec (if any), and **only** the binding decisions for that task's tags.
2. Read the task's linked spec (`docs/specs/<topic>.md`, if named) and the area guide you touch (`crates/engine/CLAUDE.md` or `web/src/CLAUDE.md`).
3. Locate files with `node scripts/plan.mjs map` (layered overview), `map <layer|keyword>`, or `map --knobs` — never guess or scan the whole tree.
4. Read evergreen guides only when needed: `docs/EXTENDING.md` (wiring blocks/items/machines/actions), `docs/WORKFLOW.md` (commands, browser pane, Windows, deploy, music), `docs/ART_STYLE.md` (art pipeline & `plan.mjs art`).

## Top priority: keep the codebase small and cheap to work on

TekBloom is written **entirely by AI coding agents**. Every cold start costs tokens — treat context cost like frame time:

- **Changes stay local.** One feature = one module/folder + at most one registration line per table. No god objects. Content (blocks, items, recipes, machines, techs) is data (`tier: u8`, `ProcessSpec` rows, append-only ids).
- **Size budgets (`npm run check`):** source files warn at 400 / fail at 600 lines (tests excluded); CSS 300/500; `CLAUDE.md` 60/100 lines. Split a file before adding to one over its warn limit.
- **Tests live in `src/<module>/tests.rs`**, never inline. Prefer headless Rust scenario tests over the browser pane.
- **Module headers are mandatory** (`//!` in Rust, `//` or `/*` in TS: owns, invariants, how to extend). They power `plan.mjs map` and are enforced by `scripts/check-map.mjs` alongside deterministic-core isolation.
- **Boring, explicit code.** No speculative abstractions before the second instance. Never mirror constants between Rust and TS (expose a getter) or copy numbers into docs. Delete dead code at once.
- **One scoped step per session.** Finish green (`npm run check`). When a task finishes, run `node scripts/plan.mjs done <ID>` (record any new settled choice in `plan/decisions.jsonl`, resolve answered questions in `plan/questions.jsonl`).

## Architecture & invariants

- **Layers:** `Game` (`lib.rs`, `api/*.rs` thin forwarders) → local hands & presentation → deterministic core `Sim` (`sim.rs`). Core changes **only** via queued `Action`s applied at 60 Hz ticks, answers with `SimEvent`s, and never depends on frame time, loaded chunks (use `*_anywhere`), camera, UI, or hash-map order.
- **Co-op & saves:** Lockstep 2–4 players over WebRTC (`Sim::state_hash` uses canonical save bytes). Any save-format change bumps `SAVE_VERSION` with migration + fixture test. New worldgen uses a new generator version (released versions stay pinned).
- **Performance:** State and hot loops in Rust, zero-copy views to TS, wasm size watched (`npx vite build`). Measure with `scripts/bench-flight.mjs` / `frame-bench.mjs`. A standing scene remeshes nothing (`bench-flight.mjs <save> 60 0 8 0 still`); repeated simulation edits use `set_block_anywhere_later`.

## Essentials (details in `docs/WORKFLOW.md`)

- **Pushing to `main` deploys the live site** (GitHub Pages). Never push without asking. Commit only when asked.
- **Every shipped build bumps the version** (`package.json`, `crates/engine/Cargo.toml`, and `web/src/patch-notes.md`; +0.0.1 fixes, +0.1.0 major) so co-op peers tell builds apart. Docs/test-only pushes don't.
- **Windows:** PowerShell 5.1 (no `&&`) and file tools only. Write commit messages to a file and run `git commit -F <file>` (no UTF-8 BOM).
- **Baseline:** `npm run build:wasm` (once), then `npm run check` before commits. Browser visual proof: `preview_start` name `tekbloom`, drive `window.tekbloom.game`.

## Asset authoring

For all 3D changes, follow the shared Sculta-first contract in [AGENTS.md](AGENTS.md) and the reproducible workflow in [tools/sculta/README.md](tools/sculta/README.md).
