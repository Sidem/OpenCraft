# Graphics: light, effects and their cost (GFX, 2026-12-05)

Required reading for any GFX-* step. Presentation only: nothing here touches the core, saves or the state hash.

## Why, and the rules

The picture was one forward pass with no post-processing: light baked per vertex (`light.rs`, sky and block light
0..15), a weak sun with no shadows (`shaders.ts` `AMBIENT`/`DIRECT`: the sun gave about a third of a lit face's light,
because without shadows a strong sun would light faces that should be in shade), colours clipped at 1.0, water that
reflects nothing, one flat cloud layer. The GPU was nearly idle on a mid-range card and near its limit on a laptop
iGPU, so every effect is a setting, and the game turns effects off before it lowers sharpness.

Rules for every step:

1. **Measure before and after** on `artifacts/bench/factory.ocworld`: `GPU=1 node scripts/frame-bench.mjs <dist> chrome gpu
   <save>` prints GPU milliseconds per pass (`render/gpu-timer.ts`, Chrome only). Note the numbers in the step's line.
2. **Weak GPUs keep today's look.** Each effect has an off switch in Quality; `render/quality.ts` `LADDER` says what
   Automatic turns off first. With every effect off the frame costs what it did before GFX (from the next load: Glow
   decides how the canvas is made).
3. **A standing scene does no work** (plan 3.2): cached shadow cascades redraw only when the sun, the camera or the
   geometry near them moves.
4. **The art's look survives.** Light stays in display space (the art pack was graded there); the tone curve is the
   identity below its knee and only rolls highlights off. A linear-light pipeline is its own step, judged by the user.

## Baseline (2026-12-05, RTX 3060, Chrome, factory save standing at the base)

GPU ms per frame, 1904×985 / 3824×2065: whole frame 2.3 / 4.35 (about 1.65 ms of it fixed geometry cost); leaf cards
0.85 / 1.40 (37%, 0.68 fixed); terrain 0.52 / 0.97; static machines 0.32 / 0.66; items and belts 0.22 / 0.31; sky
0.11 / 0.48; water, grass and rain 0.14 / 0.25. CPU `render()` 0.4 ms for about 420 draw calls.

Prototype costs measured in the same frame (1080p / 4K GPU ms): HDR target + resolve + composite 0.33 / 1.9; bloom
0.13 / 0.44; SSAO at half resolution 0.13 / 0.55; shadow cascades (camera-centred, 2048²) of 48, 128 and 320 blocks
0.33, 0.49, 1.31 (resolution independent; 44, 152 and 688 draw calls); screen-space march, 32 taps, whole screen 0.26 /
1.14; light shafts, 32 taps, half resolution 0.39 / 0.86; voxel ray march, 48 steps, half resolution 0.74 / 2.2 (worst
case). A laptop iGPU is roughly 6–8× slower than this card (public benchmarks, not measured here).

After GFX-AUTO (same card and save, 1904×985, `GPU=1`, mean GPU ms a frame; runs vary about ±0.1 with the card's
clock): noon 2.30 with glow and shadows off (the baseline), 2.50 with glow, 2.93 with both (shadows 0.28; 0.05 with
Wind motion off, the near cascade then resting); dawn 3.21 with both (shadows 0.51, the low sun's longer span). Glow is
0.27 against 0.10 for the plain copy a page loaded with Glow needs for its antialiasing.

## Steps (in order; tick here and add a line to `docs/DEV_PLAN.md` section 6)

- [x] **GFX-TIME** GPU time per pass: `render/gpu-timer.ts` (timer queries, off unless asked), `frame-bench.mjs` `GPU=1`.
- [x] **GFX-SKY** The sky is drawn after the opaque world at the far plane, so it shades only the pixels it shows.
- [x] **GFX-WATER1** Water reflects the sky: a Fresnel mix towards the sky's colour in the reflected direction, more
  opaque at grazing angles. Done when a lake at noon and at dusk shows the sky's gradient.
- [x] **GFX-POST** `render/post.ts`: the scene draws into its own target, 16-bit float with Glow (own 4× MSAA when
  Smooth edges is on; a page loaded with Glow makes its canvas without antialiasing), a bloom from the highlights
  (lamps, glowing texels, flames, the sun and its glint), a tone curve that rolls highlights off, and a mild grade (cool
  shade, warm light: `docs/ART_STYLE.md` 2.1). Setting **Glow**.
- [x] **GFX-SHADOW** `render/shadows.ts`: three camera-centred cascades in one depth array, sun by day and moon by night,
  each spanning less along the light away from the sun than towards it (a low sun lays the span along the ground). A
  cascade redraws when the light turns, the camera moves past a step or a chunk near it changes; the nearest also every
  other frame while leaves sway, so with Wind motion off a standing scene draws none. Terrain, trees, leaves
  (alpha-tested) and static machines cast; terrain, trees, boxes and grass receive; water doesn't yet. With shadows on,
  the sun is stronger and the ambient weaker (`u_lightMix`), lamps unchanged. Setting **Sun shadows**.
- [x] **GFX-AUTO** Automatic walks `LADDER`: glow and shadows off together (one step big enough to judge), then
  sharpness 75% and 50%.
- [x] **GFX-LEAF** Leaf cards and ground cover (`shaped_cutout`, 178.6k visible quads on `factory.ocworld`: 30% hidden
  tufts, 41% 3D cover, 26% leaf cards, 3% spring-hidden litter): far canopies (`>64` blocks, 2-block hysteresis) draw
  fewer, `1.55×` larger cards (`foliage.rs` `shaped_far`, skipping buried blocks and half of dense faces; `season.rs` split
  with `phenology.rs`); `shaped.ts`/`terrain.ts` partition cutout slices once on upload to skip hidden tufts, inactive
  litter, dormant flowers, bare/shedding deciduous leaf bins and `>74`-block cover with zero remeshes (and in far shadow
  cascades, with `DEPTH_ONLY` and `NO_WIND`); canopy wind fades over `64..80` blocks; `v_field` moved per-vertex for shaped
  passes, `u_glow` skipped on shaped cutouts. RTX 3060 `factory.ocworld` 1904×985 (`GPU=1`): `leaves` 0.90–0.92 (1.00–1.06
  at lower clock) → 0.28–0.52 ms, noon 0.97 → 0.34 ms (frame 3.04 → 2.41 ms; visible quads 300k → 162k, draw calls 436 →
  392); frozen-time pixel diff within 64 blocks: 97.2% within ±2/255 (`p99` 3/255).
- [x] **GFX-DRAW** `WEBGL_multi_draw` for chunk passes, water and shadow cascades (`render/quad-pool.ts`: 64K-quad paged
  cube & shaped arenas, 128-draw batches, automatic fallback loop when the extension is absent). Measured on RTX 3060
  `factory.ocworld` noon: draw calls 481–602 → 44–99 (shadow calls 156 → 21), CPU shadow submit 1.19 → 0.27 ms (-77%),
  GPU frame 4.29 → 4.17 ms (p50 2.9 → 2.3 ms).
- [x] **GFX-SSAO** Half-resolution ambient occlusion from the depth buffer (`render/ssao.ts`, `post.ts` `resolveOpaque`):
  8-tap golden-angle spiral with min-delta depth normals, separable half-res depth-aware bilateral blur, and 1-tap
  multiplicative composite onto opaque geometry before sky/water/glow so machines, belts and items sit grounded. Setting
  **Ambient occlusion** (in `LADDER`). RTX 3060 `factory.ocworld` 1904×985: `ssao` ~0.25–0.35 ms (0.61 ms before moving
  V-blur to half-res).
- [x] **GFX-WATER2** Depth-aware water (`water-glsl.ts`, `water.ts`, `post.ts` `resolveOpaque(true)`): soft shorelines
  with bank foam, Beer-Lambert depth absorption, depth-safe screen-space refraction, 16-step SSR on water pixels only
  (falling back to sky Fresnel), and shadow-masked sun glint (`sunShadow`). Setting **Water reflections** (in `LADDER`).
  RTX 3060 `factory.ocworld` 1904×985 noon: `water` 0.29 ms (frame 3.24 ms).
- [x] **GFX-SHAFTS** Half-resolution volumetric light shafts (`render/shafts.ts`): 24-tap interleaved-noise ray march
  through the shadow cascades with Henyey-Greenstein scattering, separable depth-aware half-res bilateral blur and
  additive composite; skips when shadows are off or the light is below the horizon. Setting **Light shafts** (in
  `LADDER`). RTX 3060 `factory.ocworld` 1904×985 dawn: `shafts` 0.46 ms (lower clock; ~0.34 ms at boost).
- [x] **GFX-CLOUDS** Volumetric clouds (`render/sky/vol-clouds.ts`, `weather/reading.rs` `cloud_field_rg`, `api/weather.rs`
  `cloud_field`): 32×32 RG8 atmosphere field uploaded only when `weather/air.rs` steps (every 10 in-game minutes; zero
  standing work), half-res 20-step Beer-powder ray march skipping terrain pixels via depth, far-plane `LEQUAL` composite
  keeping crisp silhouettes; replaces flat clouds when on. Setting **Volumetric clouds** (in `LADDER`). RTX 3060
  `factory.ocworld` 1904×985 sky view: `clouds` 0.21 ms.
- [x] **GFX-RGB** Coloured block light and stained-glass sky tinting (`light/rgb.rs`, `light.rs`, `mesher/quad.rs`,
  `quad-pool.ts`, `shaders.ts`): 3-channel RGB light flood for custom-coloured LEDs (overlapping hues mix per channel,
  zero extra flood on outdoor chunks without coloured LEDs or stained glass) and stained glass filtering both block
  light and direct sky columns; cube vertex light attribute grows by 2 bytes (`uvec4` 16 B/quad). RTX 3060
  `factory.ocworld` 1904×985 noon: `terrain` 0.70 ms (0.00 ms GPU overhead; frame 3.71 ms with all passes on).
- [x] **GFX-LINEAR** Linear light with hardware `SRGB8_ALPHA8` textures (`render/linear.ts`, `post-glsl.ts` Khronos
  PBR Neutral filmic tone curve + sRGB encode, re-tuned `SHADOWED_LIGHT_LIN`, `FACE_SHADE`, `AO_CURVE`, `BLOCK_LIGHT`
  and `skyAt` linear conversion). Setting **Filmic lighting** (applies on reload; off keeps display-space `RGBA8`
  unchanged). GPU overhead ~0.00 ms at equal clock; before/after screenshots captured for user review before push.
- [x] **GFX-FAR** Distant coarse terrain past the render distance (`api/far_terrain.rs`, `render/far-terrain.ts`):
  two concentric snapped rings (`step 16` out to 512 blocks, `step 32` out to 1152 blocks) from `WorldGen::height_at` /
  `biome_at`, rebuilt only on 64-block camera steps (zero standing work), drawn in 1 call with extended aerial horizon
  fog so mountain ranges show on the horizon. Setting **Distant horizon** (in `LADDER`). RTX 3060 `factory.ocworld`
  1904×985: `far` 0.01 ms (frame 3.78 ms).
- [x] **GFX-VOXEL** Experimental 3D voxel occupancy tracing (`api/voxel_occ.rs`, `render/voxel-rt.ts`): camera-centred
  128×64×128 `R8` 3D occupancy texture packed from loaded chunks only on 16-block camera steps or nearby chunk edits
  (zero standing work); half-res 4-ray macro overhang AO + 22-step voxel contact sun shadows with separable depth-aware
  bilateral blur. Setting **Voxel tracing** (off by default, experimental). RTX 3060 `factory.ocworld` 1904×985:
  `voxel` 0.39 ms (all passes combined 4.33 ms).
- WebGPU only when a step needs compute (hundreds of lights, GPU culling); everything above runs on WebGL2.
