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
4. **The art's look survives.** With Filmic lighting off, light stays in display space (the art pack was graded there)
   and the tone curve is the identity below its knee and only rolls highlights off.

## Baseline (2026-12-05, RTX 3060, Chrome, factory save standing at the base)

GPU ms per frame, 1904×985 / 3824×2065: whole frame 2.3 / 4.35 (about 1.65 ms of it fixed geometry cost); leaf cards
0.85 / 1.40 (37%, 0.68 fixed); terrain 0.52 / 0.97; static machines 0.32 / 0.66; items and belts 0.22 / 0.31; sky
0.11 / 0.48; water, grass and rain 0.14 / 0.25. CPU `render()` 0.4 ms for about 420 draw calls.

Prototype costs measured in the same frame (1080p / 4K GPU ms): HDR target + resolve + composite 0.33 / 1.9; bloom
0.13 / 0.44; SSAO at half resolution 0.13 / 0.55; shadow cascades (camera-centred, 2048²) of 48, 128 and 320 blocks
0.33, 0.49, 1.31 (resolution independent; 44, 152 and 688 draw calls); screen-space march, 32 taps, whole screen 0.26 /
1.14; light shafts, 32 taps, half resolution 0.39 / 0.86; voxel ray march, 48 steps, half resolution 0.74 / 2.2 (worst
case). A laptop iGPU is roughly 6–8× slower than this card (public benchmarks, not measured here).

## Built (all steps, GFX-TIME..GFX-VOXEL, v0.20.0): where each effect lives and what it costs

How each was built: `git log --grep=GFX-` and the module headers. Same card and save, 1904×985, `GPU=1`, mean GPU ms
(runs vary about ±0.1 with the card's clock). All passes on: frame about 4.3 ms; glow and shadows off: 2.30.

| Effect (setting) | Module | GPU ms |
|---|---|---|
| Glow: HDR target, bloom, tone curve (**Glow**) | `render/post.ts` | 0.27 |
| Sun shadows, three cascades (**Sun shadows**) | `render/shadows.ts` | 0.28 noon, 0.51 dawn; 0.05 with Wind motion off |
| Far leaf and cover LOD, cutout slice culling | `foliage.rs` `shaped_far`, `shaped.ts` | leaves 0.90 → 0.28–0.52 |
| Multi-draw quad pools | `render/quad-pool.ts` | draw calls 481–602 → 44–99 |
| Ambient occlusion (**Ambient occlusion**) | `render/ssao.ts` | 0.25–0.35 |
| Depth-aware water, refraction, SSR (**Water reflections**) | `water-glsl.ts`, `water.ts` | 0.29 |
| Light shafts (**Light shafts**) | `render/shafts.ts` | 0.34–0.46 dawn |
| Volumetric clouds (**Volumetric clouds**) | `render/sky/vol-clouds.ts`, `weather/reading.rs` | 0.21 |
| Coloured LED light, stained-glass tint | `light/rgb.rs`, `mesher/quad.rs` | about 0 |
| Linear light, PBR Neutral curve (**Filmic lighting**) | `render/linear.ts`, `post-glsl.ts` | about 0 |
| Distant horizon rings (**Distant horizon**) | `api/far_terrain.rs`, `render/far-terrain.ts` | 0.01 |
| Voxel occupancy tracing (**Voxel tracing**, off by default) | `api/voxel_occ.rs`, `render/voxel-rt.ts` | 0.39 |

## Open

No GFX step is open. WebGPU only when a step needs compute (hundreds of lights, GPU culling); everything above runs on
WebGL2.
