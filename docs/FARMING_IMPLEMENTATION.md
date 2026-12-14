# OpenCraft • Human surveyor and farming implementation plan

**Goal** — Repair a line, make a meal, automate the kitchen, then feed a settlement. A factory player can ignore livestock, fishing and logic. Terrain, research and industrial production remain the main ways to progress.

Read [the design review](FARMING_DESIGN_REVIEW.md) for measurements and rationale. The comparison uses main 8074b3d and farming ef25bc5. The human avatar, shared hand model and held F2 camera are implemented separately. See the [surveyor model preview](surveyor-preview.png) for the base outfit. Everything below is pending until its tests and handoff are complete. Numerical targets are initial experiments.

## How to take a task

Run `node scripts/plan.mjs brief <ID>` for local decisions and dependency status when the local plan is available. The table also works on a clean checkout without the ignored plan directory. Source paths are relative to `crates/engine/src` unless specified. Each task owns its tests, help text, item artwork and player-facing patch note. Finish with `cargo fmt --all`, focused engine tests, rebuilt bindings after API changes, and `npm run check`. Record changed files, actual results, remaining risks and the next ready IDs. Mark completed work in the local planner with `node scripts/plan.mjs done <ID>`.

| ID | Deliverable | Start after |
|---|---|---|
| FARM-PACE | Keep optional discoveries off the critical path and restore early Earthworks | Ready |
| TOWN-CREDIT | Carry fractional food savings and show the actual bill | Ready |
| STOCK-TRADE | Make starter animals breeding stock and protect the pasture economy | Ready |
| MEAL-STOVE | Cook existing foods with one belt-compatible stove | Ready |
| HOME-START | Add a discoverable starter hut, recovery food and first garden | MEAL-STOVE |
| HUNGER | Add per-person satiety, packed meals and safe automatic eating | HOME-START |
| HOME-REST | Recognise shelter and supply the player from an adjacent box | HUNGER |
| FOOD-LESSONS | Teach one working food line at a time through context | FARM-PACE, STOCK-TRADE, HOME-REST, TOWN-CREDIT |
| FARM-SCALE | Connect fields to terrain, storage, transport and optional sensors | FOOD-LESSONS |
| FOOD-RETUNE | Faster hunger, smaller stove yields and a meal slot ([meals spec](specs/meals.md)) | Ready |
| FRUIT | Fruit from trees replaces wild berries | FOOD-RETUNE |
| ORCHARD | Farm Depot collects fruit from planted trees | FRUIT |
| MEAL-EFFECTS | One timed food effect per player | FRUIT |
| FARM-VERIFY | Verify the survival and factory progression before release | FARM-SCALE, ORCHARD, MEAL-EFFECTS |
| FARM-RELEASE | Release integration and migration verification | FARM-VERIFY |
| WILD-CATCH | Optional habitat and herd capture | WILD and FARM-RELEASE |

FOOD-PULL and REST are already complete. The first four tasks can be designed independently. Integrate changes to shared recipe tables, tech indices and save readers in series. Rebase before allocating IDs. Keep DEFENCE-SPEC separate from this update.

## Shared contracts

- Keep rules in Rust. Only queued actions change the simulation. UI reads getters and previews computed by the same pure functions used for a transaction. No browser timers, render-only wildlife, loaded chunk dependence or unordered iteration in the core.
- Append IDs. A serialized change owns a migration, previous-version fixture, canonical hash and host/client round trip. Coordinate each version bump with any intervening changes. Preserve pinned generators. Build the hut through the normal opening's one-time world edits. Never stamp it into an existing base.
- One food icon and one optional reserve. No thirst, spoilage, sleep debt or player nutrition ratios. Keep the existing town energy model separate from player portions. No forced diet, death, loss of flight or mandatory logic circuits. Keep Creative free of needs.
- Draw one nearby lesson at a time. Never replace the broken-belt and miner prompts. Reuse furnace panels, source cards, overlays, recipes, controls and achievement patterns. Use visible changes and short tooltips. Avoid new modal tutorials.
- Treat old worlds, late joiners and four players as normal cases. A shared world milestone cannot prove that a particular player has received supplies or learned a personal action.

## FARM-PACE

**Own** `research/{rings,later,violet,queue}.rs`, `api/research.rs`, `hints.rs`, `web/src/ui/research-now.ts`.

1. Define one engine function for the required count in White, Green, Blue and Purple. Start with 3, 6, 10 and 14. Use it for pack gating and progress displays. Each completed ordinary tech counts once. Preserve ingredient requirements, deeds and permanently opened rings. Fishing discovery cannot move the target.
2. Reveal Fields & Crops on a first harvest or Settlements. Require Assembly and Fluid Handling in Blue. Preserve existing research, queued choices and a route for older saves. Keep Settlements as the prerequisite for Pastures while harbours supply breeding pairs. Avoid revealing unavailable stock as an immediate objective.
3. Move access to barrels, the chemical plant, wood-ash lye and the alkaline battery to the aluminium path. Include glass and fluid prerequisites. Keep petroleum recipes under their existing chemistry techs. A complete, craftable route must reach Construction Drones via Bauxite Processing, Robotics and Processors. Keep acid batteries valuable. Generate the next missing prerequisite from the research data. Correct outdated Red/White and Oil Refining labels.
4. Keep Green's new input for the first playtest. Show missing iron plates on migrated lines. Compare first automation times before adjusting project units. Keep the pack and kit cost checks.

**Prove** hidden, discovered and completed Fishing Grounds leave the target unchanged. Load the prior queued research fixtures. Build an actual drone with no petroleum in a scenario. Sum unique Purple dependencies including Earthworks and compare 620 before, 1,140 on the reviewed branch, target 740 or less.

## TOWN-CREDIT

**Own** `settlements/{run,orders,state}.rs`, `food/mod.rs`, `api/towns.rs`, `web/src/ui/town.ts`.

1. Keep whole food demand, optional wool and existing caps. Compute one prospective payment containing base lines, food used, wool used, net lines and the next credit. Exclude late goods and wares as today. Never take the last required unit off a line.
2. Use integer fixed point. With coverage in thousandths use 100,000 units of credit per saved good. Earn eligible quantity × (33 × coverage + 10,000 when wool is present). Allocate whole savings proportionally, then use largest remainders with a rotating tie breaker. Carry the remaining fraction across payments. Bound carry and avoid accumulating impossible savings at line floors.
3. Commit food, goods, credit and tie cursor together on successful payment. A stalled tick, preview or panel refresh earns nothing. Start old towns at zero. Show the real upcoming bill, savings and carried credit. Trigger the shared meal from a successful delivery even when it emptied the buffer.

**Prove** at a 10+10 harbour camp four potatoes save one item and leave credit. Over 100 identical payments the rounding error is below one item. Cover no food, wool only, full diet, partially stocked and stalled depots, reload, dismantle and co-op.

## STOCK-TRADE

**Own** `settlements/perks/harbour/`, `stock/pen.rs`, `factory/process/pasture_gate.rs`, `recipes/farm.rs`.

1. Make each harbour starter contract stop after one breeding pair. Use a distinct starter delivery accepted only by a matching empty enclosed gate. Recheck eligibility at delivery, preserve undelivered stock, and prevent immediate processing or resale. Selling a replacement after a lost herd must remain possible during shortages. Existing transport crates keep working.
2. Keep founders protected. Reserve enough adults of each sex, protect pregnancies, and leave the herd intact when output is full. Only genuine surplus enters the ordinary transport crate route. Keep relocation and processing separate player choices.
3. Preview fence gaps, enclosure, grazing or feed requirement, and first output. Show milk from a healthy starting cow by the next collection. Teach routing milk, eggs, wool and manure before offering the surplus processing route.

**Prove** stone and logs alone cannot produce meat through repeated orders, duplicate requests or two players ordering at once. Exercise every species, blocked belts, unrelated full pens, lost herds, reloading mid-delivery and moving surplus to a new paddock.

## MEAL-STOVE

**Own** `food/`, `item/later.rs`, `recipes/`, `factory/process/`, item models, icons and guide. Coordinate appended recipe rows with FARM-PACE.

1. Add a player-food table with snack, ordinary and mixed portions. Explicitly whitelist ready-to-eat items. Never infer edibility from town macros. Flour, raw meat, raw fish and oil are ingredients. A berry or cheese snack grants half a day. A packed meal grants one day. A mixed meal grants one and a half.
2. One fuelled stove using familiar inputs, front output, progress and blocked states. Start with one potato item giving three portions in roughly ten seconds. Add bread from flour, cooked eggs, meat or a single rod catch. Scale portions by input energy, declare each quantity in data and test for duplication. A mixed meal trades ingredients for density, including a plant-only grain and soy option.
3. Accept early hand loading and later belt input through the same machine. One clear recipe selection handles mixed inputs. Stop before spending fuel or ingredients if output cannot fit. Keep town discounts based on known foods until converted dishes have an audited energy value.

**Prove** hand and belt runs match, mixed recipes do not steal reserved food, output backing up loses nothing, and raw ingredients cannot be eaten. Include a meal item and a working stove in the review save. No hunger drain in this step.

## HOME-START

**Own** `opening.rs`, `api/opening.rs`, `farm/{mod,thermal,crops}.rs`, first-join supplies, forage and opening tests.

1. Add a workers' hut within 20 blocks, in sight but clear of the iron line, resource patches and build tiles. Leave a gap in its roof, a usable bunk, cold stove, a little fuel, a berry bush and four ripe potato cells. Use normal interactions. Do not require a straw bed or a harbour. Check discoverability from spawn and from the running miner.
2. On first entry give each person one packed meal. In an established world also grant plantable potatoes and expose the stove recipe. Persist receipt per identity. Handle a full inventory with a claimable grant. Reconnecting never duplicates supplies. Keep the old generator and terrain untouched.
3. Harvest one cell for four potatoes. Mark the last one with a sprout and exclude it from bulk cooking by default. Allow deliberate override. Give the first planting at the marked starter bed one visible warm start, targeting 8–12 normal minutes under starter conditions. Persist its spent state. Show the real calendar estimate on ordinary soil. If players misread this, use a second partly grown bed instead.
4. Give a ripe bush one edible snack, show the depleted state and a regrowth estimate. Use a deterministic world clock and a bounded record of recently gathered sites. Include a harvestable leafy fallback in older terrain. Keep forage manual and out of factory recipes. Never depend on seeing a particular ruin.

**Prove** sweep seeds 0–999 including 2, 22 and 23. Assert reachability, belt and miner clearances, forage and first yield. Test a stripped hut, lost seed, no nearby water or town, four simultaneous arrivals, late join, mid-growth reload and a built-up v15 save.

## HUNGER

**Own** per-player state and tick, inventory, queued actions, `rest/mod.rs`, `save/`, HUD and inventory controls. Start only once recovery works.

1. Store integer ticks of satiety. At 60 Hz one minute is 3,600 ticks. Start full at 108,000. Add 36,000 for a snack, 72,000 for a meal or 108,000 for a mixed meal. Drain one per active simulation tick after the miner lesson, immediately on established worlds with supplies. Pause for Creative, absent players and a paused simulation.
2. Offer Eat and Pack in inventory. Give the reserve a visible count, projected duration and auto-eat toggle. Auto-eat only from that slot, at the first tick the entire portion fits. At zero consume a fitting meal before showing a warning. Make manual waste explicit. Keep planting, fishing and other world controls unchanged.
3. Start with a small hand-work benefit while fed. Show one quiet low warning with the nearest available food source. Empty removes the benefit. Do not change locomotion, flight, build reach, powered tools, machines or research. Record minutes spent hungry before experimenting with fatigue.
4. Apply this logic per simulated tick during fast rest. Stop before an uncovered tick. Keep the reserve, toggle and balance with the player through death-free recovery, transfers, disconnects and migration. Default old characters to full once.

**Prove** compare identical normal and accelerated runs. At full, three ordinary meals should first be consumed at 10, 30 and 50 minutes. Test mixed meals at zero, no reserve, interrupted rest, two people sharing a stove, late join, full inventory and a save one tick before auto-eating.

## HOME-REST

**Own** `rest/`, bed interaction, storage transfer, home marker and wake preview.

1. Recognise a roof with usable headroom and windbreaks on two sides, or an existing town room. Use the same bounded block query for preview and use. Highlight the missing roof or open side. Re-evaluate after edits. Let outdoor beds keep today's rest behavior.
2. On sheltered use offer Set home, refill from a designated adjacent box and optional wake targets. Show the selected box and exact transfer. Fill only the chosen reserve up to its limit in deterministic player order. Never pull from unrelated storage. Losing the bed clears its service and marker.
3. Show expected wake time and reserve left. Allow personal refill while others work. Accelerate only by existing group consent. Cap the skip at the earliest unsafe meal boundary, a wake target or a participant leaving. Use the same safety stop outdoors.

**Prove** exercise roof repair and removal, a valid town room, outdoor rest, two boxes, an empty kitchen, simultaneous requests for the last meal, absent players, a destroyed bed and interruption at each supported speed.

## FOOD-LESSONS

**Own** `hints.rs`, `hints/side.rs`, `lessons/`, `codex/achievements.rs`, machine source cards and town UI.

Only offer a lesson when its inputs are available. Dismiss on success, allow skipping and recover the instructions in the guide. Respect actions done out of order. Use this sequence as priorities, never as a chain of mandatory unlocks.

| Trigger | Show one action | Visible result or next choice |
|---|---|---|
| Miners running | Pick the ripe potatoes | Sprout marks the last seed |
| First harvest | Cook one potato | Three meals, then pack or replant |
| First sowing | Inspect growth estimate | Return to factory work while it grows |
| Bunk in view | Patch the roof | Home marker and meal refill |
| First harvest at scale | Inspect Farm Depot reserve | Seed stays, surplus leaves on the belt |
| Harbour camp | Deliver four potatoes | Show actual savings and credit on the bill |
| Birds or first rod catch | Cook the catch | Reveal Fishing Grounds, then platform and Fish House |
| Grass and a breeding pair | Close a pasture and place the gate | Milk within one healthy collection interval, about two minutes |
| Milk or manure backs up | Connect Dairy or return manure to fields | Cheese, butter, whey for feed or fertility |
| Bran, wool demand or spare feed | Offer chickens, sheep or pigs respectively | Eggs, wool or extra stock |
| Surplus adult available | Keep, relocate or send surplus to the Abattoir | Route meat and fat forward and bone meal back to soil |

**Prove** a player can finish the industrial route without accepting optional lessons. Walk each branch with one missing input. The hint should explain that input or yield to another actionable objective. Never recommend processing founders.

## Scaling, release and optional wildlife

Continue with [FARM-SCALE through WILD-CATCH](FARMING_VERIFICATION.md) for automation, scenario fixtures, playtests and release criteria.
