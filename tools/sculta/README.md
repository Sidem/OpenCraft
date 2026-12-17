# TekBloom — Living Industry asset pipeline

## Reviewing the 15 machines

Import `TekBloom-Mk-Research.ocworld` in the launcher. Five rows show Mk1 through
Mk5, front to back (z=0,-6,-12,-18,-24); left smelters (x=-5), center assemblers
(x=0), right research centers (x=5), at y=141. Signs label the machines.
This normal review world has all other research unlocked and Space Elevator
active; the machines are powered and stocked. Their production eventually stops
when inputs run out or output fills; reload for a fresh run or restock/remove
products manually. `TekBloom-Mk-Gallery.ocworld` is the flyable creative counterpart
(research is complete by definition, so its shutters rest).

## Agent authoring commands

| Command | Purpose |
|---|---|
| `npm run art:setup` | Install the exact stable Sculta tool pinned in version.json under ignored .sculta/npm |
| `npm run art:mcp` | Optional stdio MCP bridge to the installed Sculta; configure your agent to run node tools/sculta/mcp.mjs from root |
| `npm run art:build` | Evaluate strict DSL and export 30 GLBs, PNGs, generated DSL and game assets |
| `npm run art:check` | Re-evaluate and require byte-identical generated geometry/metadata |
| `npm run art:update` | Resolve latest stable release, install it, update the version pin |
| `npm run art:gallery` | Generate active normal-world gallery after WASM build |
| `npm run art:gallery:creative` | Generate creative counterpart |
| `npm run art:verify` | Reload saves and assert mesh IDs/animated parts and real Mk names |
| `npm run art:status` | Redesign progress from `ASSETS.md`; add `-- --probe` to check the list against every model the engine draws |

The normal game build needs no Sculta and never ships its GPL code or WASM.
For this offline review an existing upstream 0.4.8-dev snapshot (WASM Git blob
ead438b824f0fc3e7c96ca3506a8477baa02ad43) was used. The pinned published release
0.4.7 is the network-enabled setup target; compare the regenerated assets when
installing it, because the development snapshot may differ. CI refuses the
offline fallback. The weekly Sculta release job downloads the newest stable
release, strictly compiles and checks assets, then proposes changes in a PR
rather than changing live production. GitHub must allow Actions to open PRs.
Do not auto-merge upstream changes; normal CI and visual gallery review apply.

## Author once, parameterize tiers

- `families/<family>.mjs`: one file per asset family, found automatically. It exports
  `block` (the block's const name in `crates/engine/src/block`), `tiers` (any count),
  `body(tier)`, optional animated `parts` (a mesh and a motion per tier: spin, slide or hinge about a pivot, driven
  by the clock while the machine works) and optional `anchors(tier)` (e.g. a smoke mouth); `registry.mjs` documents
  the fields. Author in Sculta coordinates (Z up); the build turns everything into the game frame.
  Hand-authored Mk1 shells sit beside it as `families/*.sculta`.
- `ids.json`: stable mesh id per mesh name; `art:build` appends new meshes, ids are
  never reused. Commit it with the family.
- `components.mjs`: component functions and tier parameters; materials come from the palette below.
- `web/src/art/mesh-palette.json`: the material names a recipe may use and their colours (D-080). The game reads
  it at runtime, so a colour or glow change needs no `art:build`; a new name does. `tier` materials take the
  machine's tier colour from the player's tier-colour setting, `status` materials the status lamp colour (on
  animated parts only: static bodies are cached, so theirs stay off), and `glow` lights a material by itself.
- `build.mjs`: strict Sculta -> GLB validation -> deduplicated vertices, written by
  `pack.mjs` into the binary pack `web/src/art/hybrid-meshes.bin` (16-bit positions
  and normals, a material index per vertex and the material names; the layout is in its header comment), plus the
  generated Rust lookup `factory/process/sculta/meshes.rs` (block, part, tier -> mesh
  id and bounds). The game fetches the pack beside its other art
  (`render/mesh-pack.ts`); it is not part of the JS bundle. Mesh ids run 1..1023.
  Keep opacity, finite values, watertight parts, and <=3000 triangles per mesh.
- `factory/process/hybrid.rs`: any processor whose block has a Sculta body draws it
  in place of its textured casing, at its tier, moves its parts by their motions and
  smokes from its anchors (no code per machine; a new motion or anchor kind goes in
  `sculta/mod.rs` and `hybrid.rs`).
  Existing robot arms, molten casting, sparks, gyro, status lights and port mouths remain.
- Game model, collisions, recipe, world/save format, and upgrade mechanics remain
  authoritative. Keep icons/held models on the existing fallback until an icon
  review is approved. Verify silhouettes at all four rotations and play distance.

| Mk | Silhouette and motion language |
|---|---|
| 1 | Ivory and petrol mechanical shell with copper fittings; simple mechanisms |
| 2 | Braced structures, collars, heavier vents; faster actuation |
| 3 | Induction electrodes/cooling, servos, luminous instrumentation |
| 4 | Precision rails, shields and datarings; shorter/quicker motion cycles |
| 5 | Ivory crown modules; broader research petals |

Colours follow the brand guide (D-080, `docs/ART_STYLE.md`): petrol and ivory bodies,
poppy only on moving parts and petal folds, heat orange, power cyan and tier colours
unchanged. Accents that mark the tier use `tier` or `tier_lamp`, so they follow the
tier-colour setting.

Use existing material textures and lighting rather than unique texture atlases.
No per-building shader, PBR runtime, animation-state serialization or arbitrary
new render loop. The instance record stays eight words (word 6 bit 30 tags a rigid
mesh, bits 20..29 its ID). Indexed geometry is shared; static instances are
cached by chunk; dynamic parts use the same instanced path. Use actual status to
gate any emissions; electric smelters no longer emit chimney smoke.
