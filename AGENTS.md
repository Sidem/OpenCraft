# TekBloom — shared agent contract

All development agents (Codex, Claude, Grok, Gemini and others) must follow the
existing architecture and workflow in [CLAUDE.md](CLAUDE.md), including scoped
changes, deterministic simulation, source budgets, per-module tests and checks.

## 3D assets: Sculta-first, hybrid runtime

- Read [docs/ART_STYLE.md](docs/ART_STYLE.md) and [tools/sculta/README.md](tools/sculta/README.md) for asset work.
- The redesign order and the foundation work are in [docs/SCULTA_PLAN.md](docs/SCULTA_PLAN.md); tick finished assets in [tools/sculta/ASSETS.md](tools/sculta/ASSETS.md) and check with `npm run art:status -- --probe`.
- Use the pinned Sculta release: `npm run art:setup`. Agents can invoke its optional stdio MCP via `npm run art:mcp`; prefer reproducible scripts as the checked-in source.
- Author geometry in `tools/sculta/*.sculta` or composable JS family recipes. Reuse shared palette, primitives, anchors and Mk modules; don't duplicate all five variants.
- Keep gameplay specs/ports/footprint/tier indexes unchanged. Existing status/progress drives authored rigid pivots; idle/blocked machines must not pretend to work. Use procedural effects for dynamic emissions and the existing shaders.
- Run `npm run art:build`, `npm run art:check`, the standard build/check, and `npm run art:gallery` / `npm run art:verify` to validate actual engine records. Review photos and all tiers at play distance.
- Do not edit generated Rust or the binary mesh pack manually. Keep IDs stable, materials consistent, and geometry within the measured per-mesh budget. Sculta is authoring-only, never shipped with the game.
- Release candidates are pinned and reviewed in dedicated PRs. Never change the pin or auto-merge upstream tool changes without a reproducible build and art review.
