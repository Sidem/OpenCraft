# Extending OpenCraft

Module locations and headers are queried live via `node scripts/plan.mjs map <area>` (and `map --knobs` for tuning constants). These recipes describe how to wire new content, machines, APIs, UI, saved state, and sounds.

## Content architecture rules

1. **Variants are data:** tiers/modes index a stats table (`tier: u8`), never booleans or a block per variant.
2. **Behaviour per kind, numbers per row:** every inputs-to-outputs machine is a `Processor` driven by a `ProcessSpec` row (`factory/process/specs.rs`); add a new machine module only for genuinely new behaviour.
3. **Recipes belong to categories** (`Category::*`), not machines, with multiple outputs/byproducts and flows.
4. **Unlocks are one enum** (`Unlock::Recipe`, `MachineRecipe`, `Upgrade`, `Feature`, `Bonus`).
5. **Next free ids come from code, never docs:** blocks `BLOCK_COUNT` (`block/mod.rs`), items last constant in `item/later.rs`, layers `tex::COUNT` (`block/tex.rs`), techs `TECHS.len()`, machine recipes `MACHINE_RECIPES.len()`. **All ids append only** (saves store them by number).
6. **Content lints keep tables honest:** `recipes/tests.rs` and `research/tests.rs` verify reachability, no cycles, real prerequisite dependencies, and sources/uses; `node scripts/recipe-graph.mjs --pull` checks every new material has a lasting want.

## How to add…

**A block.** Append an id constant in `block/mod.rs` (or a set's file like `block/decor.rs`), add a `DEFS` row in `block/defs.rs` (`cube`, `ore`, or `machine` from `make.rs`). Since `BLOCK_COUNT` is already past 256, every new placeable block also needs an `EXTRA` item row paired in `WIDE_BLOCK_ITEMS` (`item.rs`; enforced by test). New look: append a `tex` constant (`block/tex.rs`), add a procedural fallback in `textures/<set>.rs`, and paint the 128×128 pack tile in `tools/art/` (`docs/ART_STYLE.md`).

**An item or recipe.** Append an item id constant in `item/later.rs`, add an `EXTRA` row in `item.rs`, and add a model in `item_models/` (round parts use `cylinder` / `frustum` / `bar_x`, never crossed boxes: `factory/tests/fake_round.rs` checks). Hand recipe: `pub const` in `recipes/<set>.rs`, listed in `RECIPES` (`recipes/mod.rs`), locked via `Unlock::Recipe(item)`. Machine recipe: append to the last table joined into `MACHINE_RECIPES` (`recipes/machine.rs`), locked via `Unlock::MachineRecipe(index)`.

**A player-configurable machine setting** (recipe, label, channel). Add its `Action` + saved bytes AND a `Setup` variant in `factory/setup.rs`, or blueprints and ghosts forget it.

**A tech.** Append a row at the bottom of `research/later.rs` (open end of `TECHS`; saves store progress by index): name, blurb, ring/wedge, prerequisites by index (must be real ingredient dependencies), packs, units, seconds, unlocks. A new science pack needs an item, recipe, and `PACKS` entry.

**A processor** (inputs → outputs). Add a `ProcessSpec` row in `factory/process/basic.rs` or its own file, list it in `SPECS` (`specs.rs`), add a `MACHINES` row (`Kind::Process`), block + `WIDE_BLOCK_ITEMS` item, hand recipe, and `factory/tiers.rs` family if tiered. Kind-specific state lives as a variant in `process/extra.rs`, never a new `Processor` field.

**A machine with its own behaviour.** (1) `factory/<machine>.rs`: struct (`Buffer` if holding items), `new`, `step`, `impl Machine` (bytes, contents, readout, model), tuning constants. (2) `factory/mod.rs` + `table.rs`: `Kind` and `Slot` variants, `MACHINES` row, `Vec` field; follow compiler errors through `match`es (`place`, `remove`, `take_contents`, `describe`), add to `state.rs`, `update`, `write_instances`, and `links.rs`. Power: `Power::balance`, `Power::rebuild`, `wiring.rs` (`powered_cells`, `power_slots`). Belt-fed: `Slot::is_sink` and `Sinks`. Panel: `panel: true`, `panel()`, and `panel.rs`. (3) Block, `WIDE_BLOCK_ITEMS` item, recipe, and tests in `factory/tests.rs`.

**A wasm API method.** Put a thin forwarder in `api/<area>.rs` (logic lives in a module), run `npm run build:wasm`, and call from TS (types in `web/src/wasm/engine.d.ts`). Never mirror engine constants in TS; expose a getter (`api/content.rs`).

**A UI panel.** `web/src/ui/<panel>.ts` (header comment required) + `<panel>.css` imported at top. Build DOM with `h()` / `button()` (`ui/dom.ts`), reuse `.secondary-btn` / `.close-btn`, wire in `main.ts` (and `input.ts` if hotkeyed). Follow "show, don't write" (`plan/decisions.jsonl` `D-006`).

**Core state, actions, or events.** State: field on `Sim` (`sim.rs`) or its owner (per-player in `PlayerCore`), plus bytes in `write_state`/`read_state` (shared by saves and `state_hash`). Mutation: `Action` variant, `action/apply.rs` arm, `action/codec.rs` tag (append only), queued via `act` / `act_as`. Reaction (sound, toast, loose item): `SimEvent` variant + `events.rs` arm. Body-related authority state: `authority.rs` indexed by `PlayerId`.

**Saved state & worldgen.** Bump `SAVE_VERSION` (`save.rs`) on any byte-layout change; branch on `ByteReader::version` with a fixture test so old saves keep loading. Any worldgen change uses a new generator version (`worldgen/mod.rs`); released versions never change.

**A sound material or event.** Material: constant in `block::sound` + `DEFS` rows; append in `MATERIALS`, `MATERIAL_LABELS`, `DEFAULT_DESIGN.materials` (`web/src/audio/settings.ts`). Event: constant in `sound.rs`, entry in `EVENT_ACTIONS` (`audio/sound.ts`), action in `audio/settings.ts`.
