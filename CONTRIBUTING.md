# Contributing to TekBloom

Thanks for helping. TekBloom is written mostly by AI coding agents, so the rules below exist to keep the code
small and cheap to read. They apply to people and agents alike.

## Before you start

- Read [CLAUDE.md](CLAUDE.md), then run `node scripts/plan.mjs map` to browse the codebase by layer. Area conventions are in `crates/engine/CLAUDE.md` and `web/src/CLAUDE.md`.
- For anything bigger than a fix, open an issue first so it can be fitted into the plan.
- Setup, commands and Windows notes: [README](README.md#quick-start) and `docs/WORKFLOW.md`.

## Rules that matter most

- **Keep changes local.** One feature is one module or folder, plus at most one registration line. Content (blocks,
  items, recipes, machines) is data.
- **Size budgets.** Source files warn at 400 lines and fail at 600 (tests excluded). Split before you add.
- **Tests** live in `src/<module>/tests.rs`, never inline. Prefer headless Rust scenario tests over the browser.
- **Determinism.** The core (world edits, factory, deposits, inventories) changes only through queued actions at a
  fixed tick. A change to saved state bumps the save version (see `crates/engine/CLAUDE.md`).
- **Module headers.** Every `.rs` / `.ts` file starts with a short header comment (`//!`, `//`, or `/*`), checked by `npm run check` and indexed by `node scripts/plan.mjs map`.

## Sending a change

1. Branch from `main` and keep the change to one scoped step.
2. Run `npm run build:wasm` once, then `npm run check` (format, clippy, tests, types, size budgets). CI runs the same
   checks on every pull request.
3. Open a pull request. **Merging to `main` deploys the live site**, so only the maintainer merges.

By contributing you agree that your work is licensed under the [MIT license](LICENSE).

### Art development

For 3D asset work follow AGENTS.md and tools/sculta/README.md. Install the pinned authoring tool with
`npm run art:setup`; build and check generated art separately from the normal game runtime.
