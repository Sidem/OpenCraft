# OpenCraft | The first meal and the first food factory

Design review, 13 December 2026. Comparison of local `main` (8074b3d) and `feat/farming` (ef25bc5). Proposed tuning is for playtesting. This review changes no game rules or project decisions.

**Keep the broken belt as the opening. Let the player solve lunch once, then use the same skills to feed a city.** A player who loves factories should be able to spend an hour building a railway without interrupting it for chores. A player who loves farming should have a reason to build that railway.

## What changes for a player

| Milestone | Before the update | On the branch | Design consequence |
|---|---|---|---|
| First minute | Replace and rotate a loose belt, see iron reach the box, build coal-powered miners for coal and iron. | The same opening. Hand farming, fishing and beds are available in principle. | Keep one problem on screen. Food can be visible scenery until the line runs. |
| First powered line | Copper, generator, poles, electric mining, belts, storage, constructors and quarry. | A rod needs no research. Wild crops can be harvested and replanted. There is no action to eat them. | A curious player can find ingredients well before learning what they are for. |
| White and Green science | Deeds and labs, water, upgrades, assembly, blueprints and steel. | The Green pack now needs an extra belt and an iron plate. The main food hint waits for Settlements. | The natural place for a small automatic kitchen is here, while the player is learning inputs and outputs. |
| Blue science | Electronics, steam, grading, sensors and settlements offer several directions. Towns turn industrial deliveries into local services. | Fields and Pastures follow Settlements research. A catch reveals Fishing Grounds. Logic adds wires, nine sensor modes and 16 bench puzzles. | This is where too many things can appear at once. Show one job when its inputs are in reach. |
| Purple science | Drones, the Planner, large terrain changes, long-range logistics, oil and aluminium. | Greenhouses extend the season. Drone cells and batteries now pull aluminium and chemistry into the route to Earthworks. | The tools that remove repetitive work arrive later. Keep the Blue Site Grader useful for farms. |
| Gold and Sky | Research centers, computing, rockets, satellites, long-distance supply and the space elevator by a developed settlement. | The same horizon. Food and wool can reduce local bills, people use the town, and resting accelerates the entire simulation. | Show the benefit in trains, materials and people. Keep every food source optional. |

The queued hunger design would give each person roughly one meal per 20-minute game day, about 30 minutes from full to empty, weakness when empty and a bonus for cooking. The branch currently has no player hunger, player cooking, shelter requirement or manual hunt. Beds and finished town rooms already run the world at 4–8× while everyone rests. A bed outdoors works. Animals have needs of their own.

## Where the numbers change the design

### Industrial pacing deserves its own balance pass

I ran the same cost and prerequisite calculation against isolated copies of both commits. The cost measure is the engine's cheapest raw-material route per pack, with 1.0 equal to one raw item. It excludes transport, energy, machine construction, player time and production bottlenecks.

| Metric | Before | Branch | Change |
|---|---:|---:|---:|
| White pack | 1.504 | 1.504 | Same |
| Green pack | 1.256 | 2.634 | +110% |
| Blue pack | 3.881 | 4.506 | +16% |
| Purple pack | 6.635 | 7.574 | +14% |
| Gold pack | 8.799 | 12.634 | +44% |
| Entire finite research tree | 141,993 | 183,921 | +29.5% |
| Blue completions needed for Purple | 10 of 19 | 11 of 22 | One extra, even if Fishing Grounds is hidden |
| Purple completions needed for Gold | 14 of 27 | 14 of 28 | Same count, additional chemistry dependency |
| Purple techs on the Earthworks path | 4 | 8 | Doubled |
| Research units on that Purple path | 620 | 1,140 | +84% |
| Raw materials for those units | 8,231 | 18,489 | +125% |

The Earthworks calculation follows unique research prerequisites within Purple, including Earthworks itself. Each unit takes one of each pack through Purple. Earlier rings and building the actual drones are additional. These numbers cannot predict elapsed playtime.

1. **Keep the new Green recipe for the first test.** It corrects the oddity that Green used to be cheaper than White. Let the first Green pack teach the extra input. If the total wait hurts, tune the units of the first Green projects rather than adding special recipes. On imported saves flag the old line's missing iron plate explicitly.
2. **Use stable unlock targets of 3 White, 6 Green, 10 Blue and 14 Purple.** All completed techs in a ring can count toward its target. Keep the pack ingredient prerequisites. Adding or discovering optional activities should never move the goal. Show the same target in the HUD and research map.
3. **Give alkaline batteries an independent path.** The current chain adds Bauxite Processing, Oil Refining, Plastics and Acids, Lye and Lubricants before Construction Drones. Yet the wood-ash route needs no petroleum ingredient. Prototype moving barrels, the chemical plant, lye and the alkaline battery recipe to the aluminium path, with glass and fluid handling available. Keep oil, plastics, acid batteries and lubricants in chemistry. Require aluminium, processors and robotics for construction drones. This would bring the Purple portion of Earthworks to 740 units with the existing costs. Show the next missing prerequisite from the live tree. The current hint jumps from Processors and Robotics straight to Construction Drones.
4. **Separate personal growing from founding a town.** A tractor currently requires 150 research units from the start of Blue if earlier prerequisites are met, including 100 for Settlements. Try Fields & Crops after Assembly and Fluid Handling with a first harvest as discovery. Keep a visible route for old saves and let Settlements reveal it too. Keep Pastures linked to Settlements while the harbour supplies stock. Offer a pasture introduction only when a breeding pair is obtainable.

### Getting through the first day

I sampled generator seeds 0–999 using the starting region, the center of the wild plot and the crop scheduler used at sowing. Distances are straight-line horizontal blocks from the origin. Times assume sowing at minute 10, full light, no added heat and ordinary game speed. These are schedule predictions, not timed player runs.

| Question | Result | Meaning |
|---|---|---|
| Can the first ruin supply everyone? | 949 potato plots, 51 missing starting ruins. Examples include seeds 2, 22 and 23. Median plot distance 199 blocks, 90th percentile 244. | A hint pointing to the first ruin can lead nowhere nearby. Older generators through v15 have no wild plots. |
| When does a newly planted potato ripen? | At the origin, 130–150 more minutes, median 130. At the ruin plots, median 130, 90th percentile 170. One plot had no scheduled ripe time. | The proposed full stomach empties several times before the first harvest. Even the earliest ruin replant in the sample took 50 more minutes. |
| What does finding a plot buy? | 16 ripe cells × 4 potato items = 64. At one item per meal, that is 21 hours 20 minutes for one player before replanting. | The first discovery can remove the reason to farm for an entire playthrough. Let the first garden teach, then let settlements create demand. |
| Can potatoes make the first bed? | A bed requires three planks and four straw. Wheat and soy give straw. Potatoes give none. | Make a basic bedroll from local materials or put a used bunk in the opening. Keep the straw bed as an upgrade. |

### How a first delivery can feel wasted

A harbour camp normally consumes ten planks and ten glass per minute. With no wool, one to four potato items in a payment save **zero goods**. Four meet about 26% of its minute of food and earn an 8% discount, rounded down separately on both lines. Five save one plank and one glass. Eight still save two goods in total. The first harvest from a single wild cell is exactly four.

Keep the current ceiling of 33% on eligible goods and 10% extra for wool. Carry fractional savings forward per town and show them on the receipt. With four potatoes, put one whole saved item on the first bill, keep the fractional remainder and rotate the line receiving the saving. Preview the actual next bill and credit before accepting a delivery. For the first successful delivery, show a shared meal by the depot even if the buffer is empty immediately afterward. A tiny delivery deserves a visible response.

### Why a pen needs protection from trade

Every species currently costs four stone and six logs per crate at a harbour. The contract repeats, even during a shortage. The Abattoir accepts that same crate directly. A cattle crate gives 56 beef, eight fat and six bone meal. A chicken crate gives one chicken and one bone meal. The player can automate stone and logs into beef and fertiliser without ever building a paddock.

Offer a **breeding pair** as a harbour delivery to an empty Pasture Gate. Make the existing surplus crate the Abattoir input. Allow replacements when the herd is gone. Keep legitimate bulk livestock trade as a later option only if its transport and purchase costs compete fairly with breeding. Keep imported pairs out of the slaughter line without asking the player to manage a new currency.

### How big should a food factory be?

The engine's food report gives a camp 2.324 million kcal of demand per game day and a city 66.4 million. A 2,500 kcal player is about one nine-hundredth of a camp. Even four players cannot drive industrial demand. The small kitchen can be efficient and generous.

| Source in the engine report | Output or requirement | What to test |
|---|---|---|
| One full temperate field, best soil | 39.05M kcal/day wheat, 13.29M potatoes, 2.50M soy before processing | The model gets nine wheat and potato harvests a year and one soy harvest. Check a plant-only town through winter before increasing animal yields again. |
| Harbour city protein from one species | 8 cattle pens, 24 chicken pens or 63 pig pens | These are single-source equivalents. Cattle include dairy and meat. Give pigs a reason to exist as converters of surplus feed, and value sheep primarily for wool. |
| Harbour city protein from fishing | 21–143 platform equivalents across four sampled grounds on seed 1337 | A ground has a shared sustainable catch. Show expected catch on placement and warn when another platform will mostly divide existing output. |

These are estimates from `cargo test -q pull_report -- --ignored --nocapture`. The field figures are potential gross yields. The pen scenario keeps feed available, permits surplus collection and measures days 18–36. Fish use estimated sustainable yields. None models a complete working belt network. Compare delivered food per hectare, per machine and per minute of player attention before changing multipliers.

## Proposed first session

Times are targets for the first playtest. Trigger help from what the player does. Never interrupt the ore lesson for a meal.

| Moment | What the player sees and does | What it teaches |
|---|---|---|
| 0–5 minutes | Restore the broken belt. The starter hut is visible off to one side. No survival objective. | Fixing a line makes the world move. |
| After the miners start | A half-roofed workers’ hut within 20 blocks contains a cold stove, a bunk and one ripe potato cell per player. Each person starts with one packed meal. | The previous workers lived here. The player can make the place their own. |
| First harvest | One click gives four potatoes. The stove suggests cooking one. A sprout icon marks the last one as reserved for planting. | One resource has two uses. A seed is simply some of the harvest kept back. |
| First cook | Put a log and a potato in a stove with the familiar furnace panel. Watch the fire light. A batch produces three packed meals in about ten seconds. | Fuel, input, work, output. The same stove will accept belts. |
| First sowing | Use a potato on grass, then on tilled soil. Show a harvest estimate and a green sprout. Return to copper and power while it grows. | Waiting is productive when another project is available. |
| First dusk or rain | Complete the missing roof. A small bed icon changes from exposed to sheltered. Using the bunk offers rest until dawn or the next harvest. | Building changes how a place works. Machines keep running while the player rests. |
| First powered workshop | Feed the stove from storage and send meals to a box by the bunk. Walking past tops up the player's selected reserve. | The second time a chore occurs, the player can design it away. |

**Make the first planted crop pay off in 8–12 minutes.** Prototype a small started bed at the hut with visible sprouts or a warm frame. Give it a single, clearly signalled head start and a modest harvest. Show the real season estimate before the next sowing. If players assume every potato will grow that fast, remove the exception. Instead let them harvest the already growing second bed while their own sowing follows the ordinary calendar. Avoid a hidden multiplier on all hand plots that makes a tractor feel worse.

**Guarantee recovery.** Offer a clearly recognisable edible berry bush near the hut and along grassy travel routes. A handful fills about half a day and never goes into industrial belts. An exhausted patch visibly regrows. Give migrated players a meal and plantable potatoes on first join, plus a renewable local fallback such as hand-gathering berries from leafy vegetation. Older saves should never need a coastline, a finished harbour or terrain regeneration to eat. Distribute supplies per person, including late joiners. Creative ignores needs.

### One human need, one home

- Start full. Target a 30-minute capacity and a 20-minute cooked meal at normal speed. Use a single food icon. Show time remaining when low or inspecting the inventory. No separate thirst, sleep, temperature, variety or nutrient meters.
- Give a packed meal slot an automatic option. Consume only designated meals when the full portion fits. Never eat seed stock, ingredient stacks or cargo by surprise. Keep eating in the inventory so right-click still tills and sows. One potato crate contains about 7,690 kcal in the town model, which makes three daily portions a reasonable abstraction. A small prepared-meal reserve keeps an expedition legible.
- Make food affect the person. Try a modest hand-work benefit while fed. At empty, lose that benefit first and show the closest practical solution. Test mild manual work fatigue only if players consistently ignore food. Preserve walking, building, basic mining, machines, research and airborne controls. Cutting thrust in midair punishes exploration and a missed warning can strand the player.
- A sheltered bunk needs a roof with usable headroom and wind cover on two sides. Show the missing condition while aiming. A town room qualifies. Keep outdoor rest viable. A sheltered bunk sets a home marker, can refill meals from an adjacent box and adds automatic wake options. No room score or furniture checklist.
- During accelerated rest, show the projected wake time and meal reserve. Wake before a player would run empty. In co-op one person can use home services independently. Only time acceleration needs everyone. Do not drain absent players.
- Treat Kestrel as a human surveyor's industrial suit. A fabric cuff, flexible glove, open visor at rest and matching workwear on townsfolk will communicate the change. A meal animation can stay small and keep the camera still.

### Three meals are enough for a first release

| Choice | Example | Reason to make it |
|---|---|---|
| Immediate snack | Berries or a portion of cheese | Emergency food away from home. |
| One cooked ingredient | Baked potatoes, bread from flour, cooked fish, eggs or meat | Reliable everyday travel food. Give all routes comparable duration. |
| Packed mixed meal | Potato with eggs, grain with soy, or fish with potatoes | More time per carried slot, up to the 30-minute capacity. A convenience for long trips. |

Use the same stove and meal slot throughout. Keep the recipe name and icon for flavour. Scale batch counts to the input, including a single rod catch. A town's food table contains raw chicken, animal fat, flour and oil as bulk ingredients. Give the player a distinct ready-to-eat flag. The menu should never suggest drinking a can of oil. Let a player live entirely on crops if they wish. Keep spoilage out of the first release.

## What comes after the garden

Teach the same sequence wherever possible. Find a source, take a small yield, build a collector, process the surplus and route the byproduct back. Use the existing source card and show only a problem the player can fix now.

| First encounter | Small action | Automation | Why expand? |
|---|---|---|---|
| Potato patch | Harvest, reserve one, replant | Farm Depot keeps seed, works the available area up to 16×16, exports surplus | Feed a camp directly, then buffer winter stock |
| Wheat or soy | Bring a sample home from a ruin or harbour | Mill sends food forward and bran to the right | Wheat supplies volume and straw. Soy supplies protein and fat without livestock. |
| Birds circling offshore | Craft a rod, catch and cook one fish | A first catch reveals Fishing Grounds. Platform feeds Fish House. | Reliable winter supply, fishmeal for the farm |
| Grass and a breeding pair | Close a fence, install the unpowered gate, watch cattle graze and collect milk | Send milk into a Dairy and return manure to farmland | Cheese and butter for towns, feed from whey, fertility without repeated hand work |
| Bran accumulating | Offer chickens once the player has feed. Show the trough running low. | Belt feed to the gate and eggs to storage | A byproduct becomes another food source |
| Wool demand or feed surplus | Sheep on grass or pigs on a feed line | Wool goes directly to towns. Pigs turn excess feed into saleable stock. | Wool stacks with food savings. Pigs make sense where feed is cheap. |
| Surplus adults | Choose to keep, move or process an extra pair | Filter surplus crates to another paddock or an Abattoir. Route meat and fat forward and bone meal back to crops. | An optional high-volume chain that never sacrifices breeding stock |

**Cattle before chickens** makes sense here because the current cattle graze and chickens require feed. Offer a pasture preview with the missing fence segment, grazing area and the next output. Show the first milk within one existing collection interval, about two minutes, for a healthy adult starter cow. Keep genetics and detailed hunger behind inspection. Treat the starter cow as already lactating. A calf and a healthy pasture can explain sustained production without a manual milking schedule.

**Hunting can reuse fishing's discovery loop.** Keep it out of the required opening. The existing project direction excludes manual hunting and treats free wildlife as scenery. For the next iteration, let tracks reveal a habitat, let a player attract a breeding pair to an empty pen, then use the existing livestock chain. If direct hunting becomes a goal, use a voluntary game-management job with a finite local population, one modest game-meat yield and a visible recovery period. Use the same cooking recipes. Avoid another combat tree or a unique progression material. Do not promise an interaction with an animal that only exists on one player's screen.

**Give farming a landscape problem.** A first dry plot should point to a channel at soil level within three blocks. A larger project uses a pump, pipe and sprinkler. Let the Site Grader preview a level soil pad with space for channels, using dirt from the quarry. Then let the Planner and drones repeat that design. Before winter, show how many days the silo covers. A greenhouse is one answer alongside storage, fishing and remote supply. Reward the moment the first winter passes on supplies the player planned.

**Keep logic optional.** A working farm should reseed with no signal wiring. When the player inspects an overfull meal box, offer one practical job on the Logic Bench, stopping the stove when the box is full. Later offer a moisture-controlled sprinkler or reserve feed before export. Use the same sensor and copper wire in the factory. Leave truth tables, timers and memory for players who choose them.

**Make human needs scale through logistics.** One stove beside a hut becomes a belt-fed kitchen. A box by the bunk tops up a chosen reserve. A personal drone later fetches a meal from an eligible box. Railway depots and remote worksites can hold the same supplies. Show the player's reserve separately from the town's stock. Once distribution works, the player should only intervene when a line breaks or they choose a new project.

## What to build and measure first

1. **Protect the existing route.** Fix the science threshold, the misleading drone hint, fractional food credit and repeat starter imports. Test a factory-only run against the previous build.
2. **Build one playable loop.** Ship the hut, potato, stove, reserve slot and nearby recovery together in a test build. Start with a positive food benefit. Add the mild empty-state penalty in a second test with the same seeds. Keep the version that produces more voluntary cooking and fewer abandoned builds.
3. **Connect one town.** Put a harbour camp, nearby field and gate in a review save. Give the player one goal, reducing next minute's bill. Let them choose crops, fish or dairy. Watch where they look for the result.
4. **Scale to winter and co-op.** Test an entire season with a silo and a greenhouse as alternative solutions. Check four players, a newcomer to an established world, a disconnected player, a missing bed, a depleted kitchen and a migrated v15 save. Check the same food reserves and bills on both peers after save/load and accelerated rest.
5. **Leave wildlife and other threats for a separate test.** Introducing combat at the same time would make it hard to tell why new players leave.

### Playtest targets

| Test | First target | If it fails |
|---|---|---|
| Factory-only players on identical seeds | Median time to first powered miner and first White research within 10% of main | Remove intervening prompts and inspect pack bottlenecks before reducing hunger further |
| Ten first-time players without coaching | At least eight repair the belt first and find a meal without leaving the starter area | Improve sightlines and move the stove closer before adding text |
| First harvest | At least eight can explain how to replant and what the wait buys them | Make sprout, seed reserve, timing and the next factory task visible |
| Automation | A stocked kitchen sustains an hour of building without an eating prompt, including four-player play with adequate supply | Fix reserve access, refill behavior and distribution |
| Town feedback | Players can point to the exact goods saved on their first delivery | Display before/after quantities and carried credit at the depot |
| Route diversity | A crop-only city is viable, a mixed district fits a reasonable area, and a working pen beats buying mature stock | Compare running cost, footprint and delivered output including all blocked side products |

These are proposed acceptance criteria. No human playtest was conducted. Track time spent seeking food, unscheduled trips home, abandoned tasks, first successful automatic refill and the reason a player gave for building their second farm. Ask what they were trying to do when hunger appeared.

### Evidence map

All source paths below are relative to `crates/engine/src`.

- Opening and guidance — `opening.rs`, `hints.rs`, `hints/side.rs`, `api/opening.rs` and `codex/achievements.rs`.
- Progression — `research/rings.rs`, `research/later.rs`, `research/violet.rs`, `recipes/machine.rs` and `recipes/ladder/tests.rs`.
- Growing and rest — `daytime.rs`, `worldgen/ruins.rs`, `farm/mod.rs`, `farm/thermal.rs`, `farm/crops.rs`, `recipes/house.rs` and `rest/mod.rs`.
- Production and demand — `food/mod.rs`, `food/tests/pull.rs`, `stock/pen.rs`, `recipes/farm.rs`, `settlements/orders.rs`, `settlements/run.rs` and `settlements/perks/harbour/price.rs`.
- Scope — repository decisions D-067 through D-072 and queued task HUNGER. Ready-to-eat flags, safer empty-state behavior, the starter hut and future hunting are design proposals, including changes to those decisions.
