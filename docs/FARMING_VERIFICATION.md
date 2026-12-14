# OpenCraft • Farm scaling and release tests

Continue from [the implementation plan](FARMING_IMPLEMENTATION.md) after FOOD-LESSONS. All values below are proposed targets. Record measured values and failed cases in the handoff. Retain the same seed, world age, settings, route and player count between comparisons.

## FARM-SCALE

**Own** `farm/`, `stock/`, `food/tests/pull.rs`, `settlements/`, Site Grader preview, Planner, storage, personal drone and optional Logic Bench examples.

### Build a self-sustaining district

1. Start with one dry tile. Preview the nearest channel at soil level within Manhattan distance three. Highlight the cells that would gain moisture before an edit. For a larger field preview pump, pipe and sprinkler coverage. Use the actual moisture query for both preview and simulation.
2. Offer a level soil pad in the Site Grader. Calculate dirt required and preserve channels, buildings and protected ground. Show the area a Farm Depot can actually work up to 16×16. Reuse the Planner and construction drones to copy it. Show why a tile is skipped.
3. Keep seed and local feed minimums ahead of export. Default the stove to a bounded output buffer. Route meals by belt to a bunk box and ingredients separately to the town. Show meals remaining per person and winter days of usable stock in the silo. Base coverage on net demand and usable stock after reserves. Show surplus explicitly when demand is zero.
4. Allow an existing personal drone to fetch an eligible packed meal from a designated source when the reserve falls below its target. Reuse range, charging and transport limits. Respect ownership and box filters. Reserve cargo atomically, release on cancellation and return undelivered meals. A railway outpost can supply the same box. Disable fetching if automatic eating is off unless explicitly requested.
5. Offer one optional example after the line works. Use the existing stock sensor and copper wire to pause a stove when a meal box is full. Later examples can water dry soil and protect feed before export. The basic route needs no puzzle, wire or circuit.

### Test real delivery

Run `cargo test -q pull_report -- --ignored --nocapture` to establish potential yields. Repeat with actual transport and full side outputs. Keep at least one reproducible district fixture. Include the following cases.

| Case | What to compare | Failure to investigate |
|---|---|---|
| Temperate harbour city, crops only | Wheat, potatoes and soy over a full growing year including winter | Check soy harvest timing, protein and fat coverage, then land use |
| Mixed district at the same demand | Cattle, milk, dairy, grain, feed, manure and optional meat | Check founder protection, feed bottlenecks and byproduct jams |
| Fishing in winter | One platform and two on the same ground, then separate grounds | Distinguish sharing the sustainable catch from a stalled belt |
| Storage versus greenhouse | Same winter start, stored harvest versus heated supply | Compare power, fuel, capital, area and manual visits |
| Distributed kitchen | One and four players, nearby and remote, with and without drones | Test simultaneous orders, full inventory, blocked output, box removal and a lost route |

Report net delivered nutrients per day, goods actually saved, occupied area including channels, peak power, machine count and minutes of manual intervention. Separate cost of the capital build from steady-state cost. Compare gross to delivered yields before touching crop or livestock multipliers. Confirm a plant-only city can meet demand and a mixed district has a useful land, time or reliability advantage. Record the actual footprint and remaining bottleneck for each.

## FARM-VERIFY

**Own** repeatable scenarios, playtest script, review save and results. Use the original 0.20.5 route at 8074b3d as the factory control. Compare the candidate against the same settings. Use fresh starts for onboarding and a separate save for advanced inspection.

### Automated and migration checks

- Re-run the seed sweep and all payment, stock, recipe and research tests. Check hidden Fishing Grounds, a petroleum-free drone build and the complete route through Earthworks.
- Load an existing v15 world and the latest pre-change farming save. Verify original terrain, buildings, queued tech, inventory, achievements, pens, food balances and outstanding contracts. Ensure no hut appears inside old builds. Save, reload twice and rejoin. Count starter grants per identity.
- Log host and client simulation hashes at a common tick before and after each transfer, rest, disconnect, late join and reload. Check per-player balances and town credit explicitly. Test different frame rates, unloaded farm chunks and a player sleeping while another works.
- Begin full with three ordinary meals per person. At normal speed expect 10 minutes left after 60 minutes and zero forced interruptions. Repeat four-player with 12 meals. Then begin with an empty reserve and an active kitchen. Measure first refill and unattended time. Block fuel and verify a single useful warning and recovery without travel lockout.
- Supply a review save with a cooking station, working belt, seeded field, harbour bill, healthy cow, genuinely surplus animal, optional processing branch, blocked byproduct and enough storage to experiment. Include coordinates, a route and expected observations. Never overwrite a player's save.

### Uncoached playtests

Give ten new players the objective “Get iron moving and make yourself a meal.” Do not reveal the hut location. Observe first actions, missed cues, food detours, time of first voluntary cook, replant, first refill and abandoned projects. Then ask what they think happens to the last potato, when they expect harvest, and why they might expand a farm. Run a separate factory-only comparison, varying build order between players to reduce familiarity effects.

| Acceptance target | First adjustment if missed |
|---|---|
| At least 8 of 10 repair the belt first and cook locally without help | Improve sightline and stove placement, remove competing prompts |
| At least 8 of 10 explain replanting and growth time | Clarify seed and growth preview or replace the warm start with a second bed |
| Median first powered miner and first White research each within 10% of baseline | Inspect objective order, pack costs and time diverted to food |
| One uninterrupted hour with sufficient reserves in solo and co-op | Trace auto-eating, ownership and delivery before increasing capacity |
| Players can identify the first saving and next bill | Put before and after counts and credit on the same depot panel |
| Working winter routes without compulsory animal products or logic | Resolve blocked outputs, shortages and storage capacity first |

Start with a fed benefit alone. Only if players routinely ignore food, compare mild manual fatigue using the same seeds. Keep the variant with more voluntary cooking and fewer abandoned tasks. Do not trade safety or basic mobility for engagement. Report sample size, medians, outliers, observations and missing evidence separately. A scripted run cannot count as a human playtest.

## FARM-RELEASE

**Own** integration and release recommendation after FARM-VERIFY. Resolve incompatible saves, duplication, lost goods, desyncs, stranded players and mandatory optional branches before release. List unmet targets with evidence and owners. Keep untested human outcomes marked pending.

1. Reconcile allocated IDs, save versions, protocol and migration fixtures across merged tasks. Rebuild release WASM, run `npm run check` and `npm run build`. Smoke-test the generated client from a clean profile and an existing save. Review frame time and memory at the district fixture.
2. Check controls, recipe sources, machine panels, tooltips, research text, achievements, patch notes and version metadata against the final rules. Include F2 inspection with equipped gear, pointer loss, cramped rooms and returning to normal play.
3. Hand off build revision, scenario seeds, fixture location, results, known limits, rollback path to the backed-up pre-update save, and a release or hold recommendation. Publishing remains a separate action.

## WILD-CATCH • optional follow-up

Start after FARM-RELEASE and a simulation-backed wildlife habitat system. Current scenery is insufficient as a source of items. Let tracks reveal a habitat as a first catch reveals fishing. Attract an available pair into a valid empty pen. Resolve by deterministic seed, habitat, location and tick. Deduct from the finite local population once, show recovery and reuse STOCK-TRADE protections. Test competing players, a changed enclosure, disappearing visuals, save/load and depleted habitat. Provide the same crops-only route.

Direct hunting remains a separate design decision. If approved, offer an optional management job with a modest game-meat yield, the existing stove and a visible recovery period. Keep research, mandatory resources and factory progression independent of it.
