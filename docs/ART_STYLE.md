# Art style & texture pack pipeline

TekBloom ships a 128×128 WebP texture array (`web/src/art/pack_<n>.webp`, `pack_glow.png`, `pack.json`; the natural layers' six looks apart and lossy, `pack_looks_<n>.webp` from `tools/art/looks.py`) built offline by `tools/art/` (Python + numpy + Pillow) and merged over the engine's procedural fallbacks by `web/src/render/art-pack.ts` (`?art=off` shows procedural fallbacks).

Check live painted vs. placeholder coverage anytime with `node scripts/plan.mjs art` (or `--missing`). Everything here is presentation only — it never touches core state, saves, or `GOLDEN_HASH`.

## 1. Dual style rules

1. **Natural blocks & building materials → photo-referenced realism (`real=True` in `tools/art/registry.py`):**
   - Procedural seamlessly wrapping structure coloured from CC0 photo scans (`tools/art/reference/materials.json` via `real.colour(mat, field)`): continuous tone, no ink outlines, no ordered dither, true mineralogy (e.g., green malachite/azurite copper, pitchblende + fluorescent yellow autunite uranium).
   - Relief contrast may run up to 2× photo lightness spread so blocks read at distance without normal maps; natural tiles rotate per block in the mesher to prevent grid repetition.
   - **Sunny key-art vegetation grade (`tools/art/grade.py`):** green texels in grass, canopies and plants are lifted in Oklab (lightness ×1.25 / canopies ×1.4, chroma ×1.4, +3° toward yellow) at pack export while `check.py` judges painted realism pre-grade.
2. **Machines, items & icons → Ember & Aether stylized (`tools/art/kit.py`, `icons.py`, `items.py`):**
   - Low-key navy-ink shadows (`#0d1421`–`#1e2a3b`) → warm highlights (warm light, cool dark); hard-edged bevelled industrial plates (`kit.Face` parts over a bevelled base), bronze/steel/firebrick fittings, ember orange for fuel/heat and aether cyan for power/electrics.
   - **Glow (`pack_glow.png`, separate `R8` texture array):** only true light sources glow (furnace mouths, energy slits, status lenses, glowing crystals); never glow for decoration. Alpha stays coverage (0 or 255 for cutouts, keeping albedo under transparent texels).
3. **Tier colours & accessibility:**
   - Rarity ladder (`factory::upgrades::TIER_COLOURS`): Mk1 white, Mk2 green, Mk3 blue, Mk4 purple, Mk5 orange-gold (red kept for Mk6). Art stays painted in `tier_palette::PAINTED` and the host recolours stripes/kits/packs at load for standard vs. colour-blind palettes (`render/tier-paint.ts`).
   - Run `await tekbloom.iconCheck()` in the game page (`ui/icon-check.ts`) after changing icons to verify tier pairs remain distinct at 32 px in both palettes.
   - Ores must differ by pattern and lightness as well as hue across normal, protan, deutan and tritan vision.

## 2. Pipeline commands (`tools/art/`)

```
tools/art/*.py  -->  web/src/art/pack_<n>.webp, pack_glow.png, pack.json  -->  render/art-pack.ts  -->  Renderer
```

| Command | Purpose |
|---|---|
| `python tools/art/build.py [name …]` | Render tiles to `artifacts/art2/tiles/` + 2×2 review sheet; full run writes `web/src/art/pack*` |
| `python tools/art/check.py` | Automated gate (exits 1 on failure): wrap seams, 128-px phase detail, value range, cutout coverage, realism distance/edges/spread vs. holdout photos, colour-blind ore separation |
| `python tools/art/realism.py fetch` / `reference` / `score` | Fetch CC0 reference scans to git-ignored `artifacts/art2/refs/`, rebuild `reference/materials.json`, score tiles |
| `python tools/art/compare.py artifacts/art2/current.bin` | Before/after sheet against engine procedural layers (dump with `OC_DUMP=<file> cargo test -q --release dump_layers -- --ignored`) |
| `node scripts/plan.mjs art [--missing]` | Diff `crates/engine/src/block/tex.rs` layers against `web/src/art/pack.json` |

## 3. Adding a new texture layer

1. Append a `pub const` in `crates/engine/src/block/tex.rs` (never renumber; cube face layers must stay `< 512`, item/model layers may pass 512) and add a procedural fallback in `crates/engine/src/textures/<set>.rs` (magenta placeholder test in `textures/tests.rs` checks).
2. Add a seeded recipe in `tools/art/` returning `lib.rgba(...)`, append an `Entry` in `tools/art/registry.py` (`tiles=False` for non-wrapping panels/icons; `real=True` for photo-referenced natural materials), and run `build.py` + `check.py`.
3. Keep pack download size under 4 MB and machine box models lean (~12 boxes for common machines; round parts via `push_round` / `cylinder` / `frustum`, checked by `factory/tests/fake_round.rs`).

## TekBloom Mk family assets

New machine geometry uses the Sculta-first hybrid pipeline in tools/sculta/README.md. Mk1 mechanical, Mk2 reinforced, Mk3 electrified, Mk4 precision automation, Mk5 Bloom: preserve functional silhouette and ports, add tier-specific modules and state-driven movement. Colours follow the brand guide (D-080): petrol #153239 and ivory #FBF2DC bodies, poppy #FF7462 only on moving parts and petal folds (never casings), heat orange, power cyan and tier colours unchanged; copper, steel and graphite are metal finishes. Machines repeat the tread angle and petal fold; the full flower is for the title and occasional maker's marks. Order and progress: [SCULTA_PLAN.md](SCULTA_PLAN.md).
