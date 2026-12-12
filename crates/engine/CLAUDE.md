# Engine conventions (crates/engine)

Rust → wasm. Owns all game state and hot loops. Module lookup: `node scripts/plan.mjs map [area|--knobs]`.

## Layout

- One feature, one module or folder (`mod.rs`). Tests live in `src/<module>/tests.rs` via `#[cfg(test)] mod tests;` (`src/tests.rs` for Game scenarios), never inline. Test-only helpers are `#[cfg(test)]`.
- `Game` (`lib.rs`) is a thin facade over `Sim` (`sim.rs`), authority (`authority.rs`: bodies, loose items) and local player hands/view. `api/*.rs` methods only forward for the local player. Multi-field logic lives in child modules (`interaction.rs`, `authority.rs`, `events.rs`) with `pub(crate)` methods.
- `Game` never mutates `Sim` directly: queue `self.act(Action::…)` (`act_as` for another player), applied next tick. Only `World`'s render cache is touched directly. `Sim.players` and `Game.bodies` index by `PlayerId`.
- Start every `.rs` file with a `//!` header (owns, invariants, how to extend — enforced by `check-map.mjs` and powering `plan.mjs map`), then public items, then helpers. Balance numbers are named constants atop their module. Format: `rustfmt.toml` (width 120).

## Testing

- `npm run check` before commits; `cargo test --workspace -q` (filter: `cargo test -q <name>`) to iterate.
- Prefer headless scenario tests: `src/tests.rs` (`run_until_ready`, `find_outcrop_block`, `build_mine`, `g.act`/`g.run_ticks(1)`), `action/tests.rs` (bare `Sim`), `net/tests.rs` (`pair()`), `factory/tests.rs` (`run`, `stocked_box`).
- Keep tests fast: bulk block edits use `set_block_anywhere_later`; fuzz loops sample bytes. Worldgen tests use fixed seeds (2024, 1337, 7).
- Repeated simulation world edits (growth, pumps, felling) use `set_block_anywhere_later`, never `set_block_anywhere`; liquid edits wait 0.15 s in `world/settle.rs`.

## Wasm size (`npx vite build`; diff with `node scripts/wasm-sizes.mjs`)

- No float formatting (`{:.1}`, `to_string()` on floats: ~25 KB) — round to integers or format in TS.
- No new std sort instantiations (5–9 KB each): use `math::sort_small_by_key`; mark heavy sort keys `#[inline(never)]`.
- Justify any new crate; prefer hand-written byte serialisation over serde.

## Determinism

- Core state (`Sim`) changes only in `Sim::step`: queued actions, then factory by `TICK`. Never read frame time, loaded chunks, camera, `Sounds`, UI state, or hash-map order; report outward via `SimEvent`.
- Wire new core state into `write_state` and `read_state` (`bytes.rs`) so saves and `state_hash` match. Format change bumps `SAVE_VERSION`; worldgen change adds a generator version (`worldgen/mod.rs`).
- Core reads/edits use `World::block_anywhere_or_generate` / `set_block_anywhere` (never `get_block`/`set_block`, which only see loaded chunks). Queries never create state (`deposits::owner_of` / `DepositState::survey`, never `Deposits::lookup`).

## Keep the round planet possible (`plan/decisions.jsonl` D-008, `docs/specs/space.md`)

New work: (1) asks one function of position for up/gravity (no new hard-coded `-y` outside grid physics); (2) keeps generator passes local; (3) keeps orbits pure functions of tick; (4) saves no new infinite-plane global x/z grids (ATMOS air grid is the noted exception); (5) rises space elevator along up; (6) keeps `u16` block-id headroom. Read latitude, hour and season per place.

## Gotchas

- `pub` field of a parent-private type trips `private_interfaces`: use `pub(crate)`.
- `Factory::relink` runs lazily when `dirty` is set: read links only after an `update`.
- `ItemId` (`item.rs`): ids < 256 are blocks (`BlockId` is `u16`; blocks >= 256 pair in `WIDE_BLOCK_ITEMS`). Append ids, never renumber released ones (unreleased branch ids may be compacted: D-057).
