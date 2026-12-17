# Sculta redesign plan

Goal: every 3D asset in TekBloom is authored as a Sculta recipe in `tools/sculta`, in the TekBloom style, and the
icon, the held item and the placed model all come from that one recipe. Progress lives in
[tools/sculta/ASSETS.md](../tools/sculta/ASSETS.md) (213 boxes); `npm run art:status` counts them and
`npm run art:status -- --probe` checks against the engine that no model is missing from the list (311 engine models
named, 2026-12-17). Tasks are `SCULTA-*` and `ART-*` in the plan store (`node scripts/plan.mjs`, track "art").

## Where we start (measured 2026-12-17)

The pilot pipeline (`tools/sculta/README.md`) builds 30 meshes: Smelter, Assembler and Research Center bodies in
five tiers plus three animated parts. It is a good proof, and it does not scale yet:

| Finding | Evidence | Consequence |
|---|---|---|
| Icons and held items still use the old boxes | Held Smelter and hotbar icon show the old model next to placed Sculta Smelters (browser, dev build) | The same machine looks two ways |
| Ghost previews skip meshes | `drawGhost` (`render/boxes.ts`) has no mesh pass, but `process::model::draw` emits mesh records | Planned pilots draw only their leftover box parts (by code; confirm in SCULTA-DRAW) |
| Mesh data is JSON text in the JS bundle | 2.14 MB for 27,680 vertices (77.5 bytes each), +210 KB gzipped, parsed at startup | At ~450 meshes it would be tens of MB (fixed by SCULTA-BIN: 559 KB binary pack, bundle 3.37 to 1.23 MB) |
| Mesh ids stop at 511 | `push_mesh` asserts `id < 512`; the packer kept 22 bits of the mode word | Tiers, animated parts and items need roughly 450 ids (fixed by SCULTA-BIN: 1..1023) |
| Colours are baked into vertices | 20 distinct RGB values across the 30 meshes; the shader forces glow to 0 on meshes | Tier colours ignore the player's palette setting; status lamps and furnace glow can't be authored (fixed by SCULTA-MAT: material names, runtime palette, tier and status materials, glow) |
| Triangles grow a lot | Old Smelter about 10 boxes (~120 triangles), Sculta Smelter 552 (Mk1) to 2,064 (Mk5) | Fine for rare machines, not for belts |
| Belts set the budget | Bench save `artifacts/bench/factory.ocworld`: about 4,600 belt cells, 31,876 static and 24,457 dynamic box instances near the player | Belts and items on belts need strict budgets and a far LOD |
| Animation is hand-written per machine | `factory/process/hybrid.rs` matches block ids and moves each part in code; the generated table assumed five tiers (fixed by SCULTA-REG) | Every new machine would need Rust code, against "content is data" (fixed by SCULTA-ANIM: motions and smoke anchors are recipe data) |
| Static meshes batch per chunk and per mesh id | `render/hybrid-meshes.ts` makes a VAO per chunk per id; `drawDynamic` allocates maps and arrays each frame | Draw calls and garbage grow with variety |

## Foundation (do before mass production)

Each step is one task, one session or two, finished green with `npm run check` and `npm run art:check`.

1. **SCULTA-REG, asset registry.** Recipes declare their target as data: block and tier, item, or animated part of a
   machine, with any number of tiers. The build generates one table that maps (block, tier) and item to mesh ids;
   `hybrid.rs` becomes one generic lookup. Done when adding a machine needs a recipe and one registry line, no Rust.
2. **SCULTA-BIN, binary mesh pack.** Positions as int16 in the mesh's bounds, octahedral normals, a material byte,
   uint16 indices; one file loaded beside the texture pack, not imported into the bundle. Raise mesh ids to 1023.
   Done when the 30 pilot meshes load from the binary with identical pixels and the bundle loses the 2.1 MB.
3. **SCULTA-MAT, material slots.** Recipes name materials from one palette file (`web/src/art/mesh-palette.json`, the
   brand guide colours per D-080: petrol and ivory bodies, poppy only on moving parts, heat orange, power cyan); the
   vertex keeps a material index; the shader reads colour, roughness grain and glow from a small runtime table. Tier
   colour slots follow `item_tier_colour` and the player's palette; glow slots light status lamps and hot parts.
   Done when changing the palette changes the pilots without rebuilding geometry, and a lamp glows.
4. **SCULTA-ANIM, parts and anchors as data.** Named parts in a recipe get a pivot and a channel (spin, slide,
   hinge, bob) driven by live status, progress or the clock, with tier speeds. Named anchors export ports, the
   product display, smoke and flame sources, lamps, the hand grip and item slots. Done when the pilots' governor, scan
   head and petals run from data and `hybrid.rs` has no per-machine code. Shipped: spin, slide (a bob is a vertical
   slide) and hinge on the working clock, and smoke anchors. A progress driver and the other anchor kinds arrive with
   their first user (the grip with SCULTA-ICONS), each one variant in `sculta/mod.rs` and its use in `hybrid.rs`.
5. **SCULTA-DRAW, renderer scaling.** One instance buffer per mesh id across chunks, no per-frame allocation, meshes
   in the ghost and red ghost passes and in shadows, and a distance LOD (an authored low recipe or the box proxy).
   Set budgets per class (belt pieces, items on belts, common machines, rare machines) from measurements with
   `scripts/bench-flight.mjs` and `frame-bench.mjs` on the bench save. Done when a factory of pilots and Sculta belts
   stays inside the frame budget and "a standing scene remeshes nothing" still holds.
6. **SCULTA-ICONS, one model everywhere.** Icons, held items, dropped items and items on belts come from the mesh:
   either the icon painter draws meshes, or the build bakes an icon atlas from Sculta's iso view export. Grip comes
   from the hand anchor or the mesh bounds (`avatars/grasp.rs`). Done when the held Smelter matches the placed one.
7. **SCULTA-REVIEW, review tooling.** `gallery.mjs` takes any family list and lays out every tier idle and working
   in four rotations; the build writes a contact sheet per family; `art:build` skips recipes whose source hash is
   unchanged; a test keeps every mesh inside its footprint and hit box. Then **SCULTA-PILOTS** moves the three pilots
   onto all of the above.

## Redesign order

Each phase is a task (`ART-P1` to `ART-P10`); work inside a phase goes family by family, one family per session.

1. **Belts and the starter line** first: the most seen and most numerous assets, the brand's "Tek", and the
   real test of the budgets and LOD. Then miners, storage, poles and the first machines a new player builds.
2. **Early industry, water and power.** 3. **Farming, towns and rail.** 4. **Oil, gas, chemistry and heavy power.**
5. **Computing, lasers and space.** 6. **Vehicles and flying machines** (trains, drones, lifters, rockets).
7. to 9. **Items**: parts and materials, food, tools and gear. Colour families (barrels, pigments, packs, kits, ore
   heaps) share one mesh through material slots. Items ride belts by the thousand, so they get the tightest budget.
10. **Characters and creatures** last and only after an evaluation: the surveyor, townsfolk and animals use skinned
   or posed organic meshes in their own renderers, and Sculta is a B-rep modeller. Keep them unless a trial wins.

Not Sculta work: cube blocks, shaped terrain blocks (doors, ladders, fences, railings), trees, plants, crops and
effects stay in their pipelines (`docs/ART_STYLE.md`).

## Per-asset workflow

1. Read the old model (`plan.mjs map <name>`) for footprint, ports, moving parts and what the icon must show.
2. Write or extend the recipe from shared components (`tools/sculta/components.mjs`); tiers add modules.
3. `npm run art:build`, look at the contact sheet, then `npm run art:gallery` and check in the browser pane.
4. `npm run art:check`, `npm run check`, `npm run art:status -- --probe`; tick the box in `ASSETS.md`.

## Open questions (plan store)

- The Research Center wears the whole flower; the guide keeps it for the title and the odd maker's mark.
- Where the art track ranks against the farming release.
