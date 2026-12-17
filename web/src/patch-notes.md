# Patch notes

Shown in the menu under "What's new" (ui/patch-notes.ts). Newest first. Each update is a `## date · vX.Y.Z · title`
line followed by `- ` lines, written for players in plain words. Anything else is ignored. Each new update raises the
version in `package.json` (rule: `docs/DECISIONS.md`, "Version numbers"); `web/test/version.test.mjs` checks they agree.

## 2026-12-17 · v0.23.1 · Playtester wishes: power order, pickup list, curved underpasses
- These all came from a playtester's list, thanks a lot for it.
- You can choose which generators burn fuel first. The Power tab has a row with the fuel kinds in order (reactors, fuel generators, steam turbines, gas, diesel), move them with the arrows, e.g. nuclear first, then diesel, then coal. Each generator's panel also has First, Normal and Last, which beats the kind order. Sun, wind, water, batteries and beamed power still come before any fuel.
- Items you don't want can stay on the ground. Hold a stack in the inventory and click the ⊘ button next to Backpack, after that you don't pull that item in by walking past it. Aim at one and press I to take it anyway, like an item on a belt. Click ⊘ with an empty hand to see the list and take items off it.
- Underpasses now come as permanently linked pairs: one item, two clicks (mark the entry, then aim ahead and place the exit). Breaking or upgrading either end affects both. Old worlds keep their existing pairs and recover unpaired pieces; stock is converted to pairs. Underpasses can turn at both ends. Shift+R on an exit makes items come up turned left or right, and on an entry it takes items in from its left or right side, so a belt or machine beside it can feed it.
- Belt lifts and drops connect straight to splitters, mergers and filters, also at the same height, not only one level up.
- Fibre nodes are placed like power poles: the ghost goes as far as the link reaches, Shift snaps it to the full 12 blocks and holding the button with Shift lays a line as you walk. Ctrl places it where you aim.
- The map and minimap show power lines and poles in their grid's color. The "Power lines" chip next to the map hides them.
- The product display on top of the Assembler sits above the new model at every Mk, it used to stick into the taller ones.

## 2026-12-17 · v0.23.0 · New machine models, varied ground and slower grass
- The Smelter, Assembler and Research Center have new models in TekBloom's colors, in all five tiers. They're the first ones made with a new 3D tool, the other machines follow over the next updates.
- Ground, rock, ores and plain concrete come in six looks now, picked per block face, so a big floor, cliff or hillside doesn't show one tile over and over.
- Plain concrete is smoother and paler, without the colored stones in it.
- Power lines are thin round cables with a thread in their grid's color, and poles have round posts.
- Grass doesn't take dug or placed dirt back within seconds anymore. A quarry pit or a trench stays soil for a while and only greens over game days, untouched ground still greens quickly.
- Items going up a lift or down a drop ride in small trays.

## 2026-12-15 · v0.22.0 · OpenCraft is now TekBloom
- **New name, new logo.** Lots of other projects were already called OpenCraft, so the game is now TekBloom. The belt on the T moves and the second o opens into a flower.
- **Your worlds and settings stay.** Nothing to export or import: saves, settings, co-op and `.ocworld` files work as before.

## 2026-12-15 · v0.21.2 · Early-game quests & smoother first electric grid
- **Early-Game Quest Tracker & Quest Journal (`Shift+H`).** Follow one clear next action on a compact HUD card (with map destinations and your "Where you left off" card synced to your current or pinned quest), and open `Shift+H` anytime for full multi-stage resource pipelines (raw ore → smelted ingots → parts → built machines). Completing the broken-belt opening and your first two miners now credits the Opening chapter immediately.
- **Smaller first electric grid.** Your first powered grid now targets **1 Coal Generator, 1 Miner Mk1, and 2 Power Poles** (22 iron, 8 copper, 12 stone, 2 sticks) so your first electric miner can pay for expanding to all three starter ores. Both the small-grid route and the full 3-miner kit earn immediate credit, even with fewer poles.
- **Reliable crafting readiness.** Quest pipelines now separate backpack stock from storage boxes and exclude committed fuel (like the starter camp stove's logs). `"Ready in [E]"` only appears when your backpack actually passes the craft check, and remote ingredients point you straight to the box holding them.
- **Clearer opening, wiring, mining & research feedback.** Renamed *Coal Miner* to **Burner Miner** (*Runs on fuel · mines any ore*), added a **Start with 1** fuel button on self-fueling miners and stabilized the machine panel width, exposed shallow stone beside the starter line, added pit-climbing and underground lighting prompts, improved power-pole auto-selection wiring prompts and endpoint highlights, showed ore yields in consistent per-block units with a first-aim warning and auto-expiring waste notices, stopped preloaded starter box items from awarding mining/smelting achievements, hid stale historical stop-causes on running machine cards, and clearly labeled research selected before building a Research Lab (`Queued · Build and power a Research Lab`) with a recipe link.

## 2026-12-14 · v0.21.1 · Surface quarry modes, distinct metals & surveyor gear
- **New real-world quarry excavation modes.** Open any Quarry console to switch between **Shaft** (straight down), **Terraced** (concentric open-pit benches stepping inward every 2 layers), **Haul ramp** (carves the pit while leaving a walkable clockwise spiral road along the walls), and **Hillside** (slices hills above the quarry top-down to a level floor with stepped highwall benches).
- **Distinct Iron, Steel and Aluminium ingots & plates.** Rebuilt all six 3D models, textures and icons from scratch — warm matte cast Iron bars & riveted sheets, dark blued-steel strapped billet bundles & heavy bolted armor plates, and mirror-silver extruded Aluminium T-ingots & unrolling fluted coils — so every metal is immediately recognizable on belts, in inventories and in hand.
- **Refitted surveyor character & wearable equipment.** Updated the human surveyor model and refitted all wearable gear to match; Hauler Packs and Hover Pack / Coal Jetpack now mount cleanly together on the upper back instead of overlapping.

## 2026-12-14 · v0.21.0 · Farming, animals and fishing
- You play as a human surveyor with rolled sleeves and fingerless gloves. Hold F2 to see yourself and your equipment. Move the mouse to look around your character, scroll to zoom and release F2 to go back.
- Cook ready-to-eat Packed Meals and Hearty Meals on a Camp Stove (works by hand or with belts, and stops cleanly when full). New normal worlds place a small workers' hut near spawn with a bed, a cold stove, a young cherry tree and a ripe patch of starter potatoes; older worlds give you a starter meal, plantable potatoes and a cherry sapling once per player. Bulk-loading a stove protects your last plantable crop seed by default.
- You get hungry, about twice a game day. Put ready-to-eat food in the meal slot next to your hotbar (click it in, or Shift-click it from your backpack) and you eat from it by yourself whenever a whole portion fits, so nothing is wasted. Right-click the slot to eat one right away. A potato cooks into two meals, so a small garden is worth keeping. While you're fed, hand crafting and bare-hand mining are a bit faster. No death, thirst, spoilage or travel penalties, and Creative worlds have no hunger at all.
- Cherry trees and palms bear fruit in autumn, wild ones too. Hit a tree to shake a cherry or a coconut down. Fruit also falls by itself and lies under the tree until winter, right-click the trunk to pick it up. A tree bears only a few a year, so it's a snack on the way, not a larder. The cherry tree at the workers' hut is ripe from the first day. Towns eat fruit too, cherries count as carbs and coconuts as fat.
- Patch a roof and walls around your bed to make a sheltered home, bind an adjacent storage box for one-click meal refills (or personal drone meal delivery), and optionally set a wake target (Dawn, Noon, or Next Harvest) — fast rest stops safely before you ever run out of food.
- Towns like food now. They don't need it, so the towns in your old worlds keep running like before, but a town that gets some uses fewer of its other goods, carrying partial food savings forward across minutes and showing the exact before-and-after bill on the depot panel. Food is carbs, fat and protein, and a mix of all three saves the most.
- Grow wheat, potatoes and soybeans. First by hand, later a Farm Depot sends out a tractor that tills, sows and harvests the field behind it. It starts with whatever seed you give it and keeps some of each harvest to sow again. Sprinklers help when it's dry, and dry tiles preview nearby water channels and sprinkler reach. Nothing grows outside in winter, for that you need a greenhouse: build one out of glass, any shape, and put heaters and grow lights in it.
- People live in the towns now. They move in as a town grows, two or three to a house, and each kind of town has its own clothes. During the day they walk around, carry things and talk to each other, the kids run around together, and some wave when you come by. If there's food in the depot they sit down together to eat, when it rains they stay inside, and at night they sleep at home. You don't have to do anything for them.
- Every new house in a town can be reached on foot. Before, some doors were over the water or too high up, mostly in harbours and river towns. Now the town's drones also build jetties and steps from the doors to the depot. Houses that are already there stay as they are.
- Keep cattle, sheep, pigs and chickens. Fence off some grass, put a Pasture Gate in the fence, and a harbour trades you a starter Breeding Pair for an empty enclosed pen. Founders are protected from auto-crating so only genuine surplus adults are packed into crates, and pens keep healthy sex reserves. Wool saves any town some of its goods, on top of the food.
- Go fishing. Sea birds circle where the fish are, so craft a Fishing Rod and follow them. After your first catch there's a Fishing Platform to research, it always leaves half of the fish in the sea, so a spot never runs empty.
- One building for each kind of food: the Mill takes any crop, the Dairy milk, the Abattoir any animal and the Fish House any fish.
- Fields, herds and fishing grounds each have one bar that shows how they're doing. Straw, manure, wood ash, bone meal and fishmeal make a tired field fertile again.
- In new worlds some ruins have wild crops next to them, for your first seeds. In older worlds you get seeds from a harbour.
- Sensors read a lot more, e.g. soil moisture, the time of day or how full a box is. They can also be a switch, a button, a timer, a logic gate, or something that remembers or waits. Take Copper Wire in hand and click from one to the next to connect them, or to a machine (including a Camp Stove) to switch it, also to a splitter, filter or merger. A sensor next to a belt can count the items that leave it. There's no limit to how many, so you can build anything out of them that adds, counts or decides. A Power Breaker switches a whole grid on and off.
- I think learning this should be playful, so there's a Logic Bench with 16 small puzzles. Each one is a job from a factory, like stopping a miner while its box is full, or counting boxes. You wire it up for real in front of the bench, press Run, and it stops at the first step that's wrong so you can look at your wires. If you're stuck, each puzzle has a wiring guide. There's a star for doing it with few sensors.
- I also went through the recipes of the kits and science packs, since blue and purple kits were too similar, both needed steel plates and motors. Purple kits take a servo and a steel beam now, gold kits take servos and lubricant, and each pack costs clearly more than the one before it. The green pack needs an iron plate too.
- An aluminium ingot takes 5 bauxite, closer to the real world, or a bit less if you wash it first.
- Batteries had no electrolyte before. Now they need a barrel of acid or lye, and lye comes from wood ash and water at Bauxite Processing so alkaline batteries and Construction Drones stay reachable without petroleum. Drones' cells take aluminium plates instead of steel, for lightness.
- If you load an older world: add iron plates to your green pack line, acid or lye to your battery line and aluminium plates to your drone cell line. Assemblers for kits, drone cells and batteries might still hold a part they don't use anymore, they tell you which one to take out.
- Beds. Make one from planks and straw and right-click it to lie down, or right-click with an empty hand inside a town house. While every player lies down, the world runs 4 to 8 times as fast, as fast as the slowest computer keeps up with. Nothing is skipped, so fields, animals and machines keep working through the night. Move to get up.
- Five new techs (with Fields & Crops and Fishing Grounds revealed when you harvest or fish), nine achievements (including Hearty Fare) and context-aware tips for all of this. Tips take turns now, before one you couldn't do yet would hide all the others.
- About twenty machines got reworked 3D models with gauges and lamps, and the Research Center has new textures.
- Hand tilling takes a short hold with a progress bar (instant in Creative), crouch-right-clicking empty farmland turns it back to dirt, and placing a block on farmland reverts it cleanly.
- Coal miners dig faster and recover more ore, sticks and leaves burn as fuel alongside richer vegetable, animal and fish oils, and early-game tips flow more smoothly.
- Terrain blocks have subtle depth relief that stays readable even under snow, hills smooth more cleanly without grass sparkles or flashes, and Settings → Picture adds a "Soft blocks" toggle.
- Fixed water being invisible with "Water reflections" off.
- Fixed queued research getting lost in some older saves.

## 2026-12-10 · v0.20.5 · Steadier frames on slower computers
- Big factories stutter a lot less on slower computers. Crops growing next to a sea pump used to make the game rebuild and relight the same patch of world twice in a row, every few seconds. Now it waits for the sea to refill the hole, reuses light it already worked out, and spreads what is left over several frames.
- New setting in Settings, Picture: "Sharpen". Textures and edges look crisper, a bit more when Sharpness is below 100%, for almost no cost. It is on by default.
- Stained glass now tints the light under it as soon as you place it.
- Machines and belts are a little lighter for the graphics card to draw.
- Fixed garbled characters in the controls preview note and in train route names.

## 2026-12-08 · v0.20.4 · Shoreline crash fix & megabase performance
- **Fixed a crash near chunk-border shorelines.** Soft terrain banks sitting on a chunk edge next to water at `y = 0` or `y = 31` chunk boundaries could crash the chunk mesher a few seconds after loading a world.
- **Smoother frame rates in large factories.** Eliminated WebGL dynamic buffer stalls on instanced machines, belt items, X-ray overlays, halos, fire and smoke; added view-cone culling and pre-packed static caching for X-ray and machine animations; sped up long-playtime machine animations and item model lookups; and reduced GPU work in box shaders, light shafts and wind-swaying shadows.

## 2026-12-08 · v0.20.3 · Smooth soft terrain & walkable foliage
- **Soft terrain edges smooth by material hardness.** Stone, rock, bricks, concrete and machines keep crisp square edges, while dirt, grass, clay and sand round smoothly where they border air or water — sand softest, dirt and grass firmer, clay in between — meeting hard blocks and waterlines seamlessly.
- **Walk straight up smoothed hills.** Single-block steps on grass, dirt, clay and sand now walk up and down smoothly like stairs without needing to jump, while stone walls and taller cliffs still block as before.
- **Walk through tree leaves and chop trunks behind them.** Tree foliage no longer blocks movement (pushing through leaves slows you down slightly), and aiming through low-hanging leaves now hits the tree trunk behind them so you can fell trees without foliage getting in the way.

## 2026-12-07 · v0.20.2 · Built-in video recorder
- **Record gameplay video and game audio right in your browser.** Open **Settings → Record** or press **F9** at any time to start and stop recording without leaving the game.
- Choose **World only** for instant clean 3D footage or **Full game (HUD)** to include your hotbar, minimap and panels, with resolution, frame rate, quality/bitrate presets, audio bitrate, MP4/WebM format, direct-to-disk streaming for long recordings, and live file-size and performance estimates.
- Recording controls never appear inside recorded videos (the browser tab shows the live timer and opening the pause menu pauses capture automatically). Saved MP4 files include customizable `TekBloom - <Title>` metadata and a small bottom-right watermark.

## 2026-12-07 · v0.20.1 · Downward belt lift drag fixes
- Dragging a belt line down a wall inside a tunnel now builds downward Belt Lifts facing the way the preview shows, instead of flipping around and lifting upward when no belt feeds the top yet.
- Dragging a belt line from flat ground or an existing belt into a hole now lays belts to the lip and drops straight down into the hole instead of placing a single rotated lift on the rim.
- Belt-line dragging now ignores ladders and lifts you are standing inside, ghost mode only needs one lift or underpass in your pack to plan full runs, and Belt Lift readouts drop the stray comma before their direction text.

## 2026-12-05 · v0.20.0 · Sun shadows, glow, volumetric sky and reflections
- The sun and the moon cast shadows now. Trees, machines, belts and players throw them, they turn with the time of day, and leaf shadows sway in the wind.
- Bright light glows, like the sun on water or a torch at night, and **Filmic lighting** renders light in linear space with soft highlight roll-off.
- Water now has soft shorelines, depth colour, underwater refraction, screen-space reflections and shadow-masked sun glint.
- Soft contact **Ambient occlusion** grounds machines, belts and items, and **Light shafts** stream through trees and hills at dawn and dusk.
- **Volumetric clouds** follow the world's real weather grid so approaching fronts show on the horizon, and **Distant horizon** draws far mountain ranges past the render distance.
- Coloured LEDs and stained glass tint the light around them and cast coloured pools of sunlight indoors.
- Settings has switches for every new effect (plus experimental **Voxel tracing** for long-range overhang occlusion). If the game runs slowly, **Automatic** quality turns effects off first and only then lowers the sharpness.
- Forests, ground cover and chunk drawing run faster: distant trees use lighter foliage, hidden winter leaves and covered grass tufts are skipped, wind sway runs only nearby, and chunk draws are batched with multi-draw.
- Belts, power belts, lifts, underpasses, routers, poles and cables can be built in water and keep the water around them. Pipes, pumps, outlets and water wheels go in too. Other machines show a red box underwater instead.
- The Forester's crane, bunk and patch show the wood it really cuts, not always oak. Saplings can be planted on any kind of grass.
- A long belt line could leave a gap where a stack ran out partway. Now it carries on with the next stack.

## 2026-12-05 · v0.19.1 · Scroll wheel hotbar fix
- Scrolling while holding **Shift** to sprint now always switches hotbar slots instead of getting stuck cycling a building block's shape or the Paint Sprayer's colour. Use **Shift+R** to cycle block shapes and paint colours.

## 2026-12-05 · v0.19.0 · Ghost mode and blueprints
- Blueprints copy everything now. Before, a copy was only the machines, so every recipe, filter and box label had to be set again and all the wires drawn by hand. Those come along now, also building blocks with their shape and paint, and the copy runs like the original does.
- Hold **Z** on a machine to copy its whole line. It spreads along the belts and pipes for as long as you hold it, and takes the power poles with it. Marking a box with two corners still works, also on the floor.
- Hold **X** to build everything planned around you, as far as your parts go. If a ghost can't go up, X says why.
- A card shows which parts your plans need and what's missing, and **Y** gets them. Your drone fetches what is in storage, what can be crafted by hand gets crafted, and for the rest the card names the machine that makes it. **Shift+Y** switches it to raw materials.
- The Mk doesn't matter anymore. Plans are built with the closest Mk you carry, or only the exact one if you switch that on in the library.
- The library (**L**) is the same in all your worlds, with folders and a search.
- Blueprints can be shared as text: copy one, send it to a friend, and they paste it into their library. Even a few hundred pieces fit in one Discord message.
- Pieces that are in the way of something show up red and are left out, the rest is still planned.
- **Ctrl+Z** takes back the last blueprint you planned, and if you marked a wrong corner it clears that first.
- Marking a box was hard when the thing to copy is partly in the air or underground, since a corner has to be a block you can aim at. Now you can hold **Z** at the second corner, look up, down or at a side and roll the wheel to grow or shrink the box on that side. Letting go copies it.
- **Ctrl+C** copies the blueprint in your hand as text, so you can keep it in a text file or send it, and **Ctrl+V** takes one back in hand. In the library, Ctrl+C copies the one under the mouse.
- Scrolling on a touchpad flew through the hotbar, since every tiny scroll step picked the next slot. Now small steps add up first, so a swipe moves a slot or two, and one click of a mouse wheel is still one slot.
## 2026-12-02 · v0.18.25 · Power Belts & Belt Lifts Mk1–Mk4
- **Power Belts (Mk1–Mk4).** A new powered conveyor unlocked with **Mechanics** (Green science) that carries items like a regular belt while letting a single power pole tap into its copper insulator post to bridge power grids losslessly across any contiguous belt network — including underpasses, lifts, drops, splitters, filters and mergers. Craftable with extra Copper Wire and upgradable from Mk1 to Mk4 with kits or the Upgrader.
- **Belt Lifts Mk2–Mk4 keep their tier.** Breaking an upgraded Belt Lift now drops its true `Belt Lift Mk2`–`Mk4` item instead of Mk1 (and fixes the same drop/blueprint loss for legacy `Fast Belt` and `Miner Mk2` upgraded past Mk2). Belt Lifts Mk2–Mk4 can now be crafted directly, refit in the Upgrader, picked with Pipette (`V`), preserved in blueprints, and identified at a glance by tier studs along their spines.

## 2026-12-01 · v0.18.24 · Music player, turn built buildings & speedrun splits
- **Music player on the Sound page.** See which track is playing, scrub or pause/resume, skip forward and back, loop a favourite piece, or pick any of the 14 tracks directly — and switch back to **Auto · Region & time** (or Calm / Adventurous) whenever you want the soundtrack to follow your biome, time of day, and tech era again.
- **Turn built buildings with R.** Aim at any placed single-block or multi-block machine (including any part cell) and press **R** to turn it 90° clockwise in place, keeping its wires, contents and settings. Square buildings stay on their exact footprint, rectangular ones turn around their centre, and turning is prevented whenever another block, machine or player would overlap.
- **Speedrunning milestones & customizable splits overlay.** Every world now records exact game-time timestamps for 20 progression milestones (from First Ore and White/Green/Blue/Purple/Gold Science to First Rocket and Space Elevator). Open **Settings → Speedrun** to view your run times against Personal Bests and toggle a LiveSplit-style HUD overlay with custom title, corner placement, opacity, item icons, PB deltas, and selectable split presets.

## 2026-11-30 · v0.18.23 · Updated build tools
- **Nothing changes in how the game plays.** It is now built with newer versions of the tools behind it. For co-op, everyone needs to be on this version.

## 2026-11-30 · v0.18.22 · Wall torches, moving torch flames & hotbar names
- **Place torches on walls.** Right-click any solid wall face with a torch to mount it on an angled forged-iron wall sconce, or right-click a floor to stand it upright. Breaking the wall or floor block pops the torch back off as an item.
- **New 3D torch model, textures & moving flames.** Both held and placed torches now have a weathered wooden shaft, stitched leather grip with brass rings, iron brazier cage, glowing charred embers, and a living flame with rising sparks that leans into wind and movement while held in either hand.
- **The selected item's name shows above the hotbar again** when you pick a slot or the item in it changes. Since v0.14.0 only the Paint Sprayer's showed. Blocks you can shape show their shape hint there again too.

## 2026-11-30 · v0.18.21 · Pallet Jack & Electric Forklift
- **Move full storage boxes intact.** Two hands-on warehouse machines let you reorganize factories without breaking boxes and spilling stacks: the **Pallet Jack** (unlocked with **Assembly** in Green science) and the **Electric Forklift** (unlocked with **Electronics** in Blue science, maintenance-free).
- **Place, operate and park while loaded.** Place either machine on flat ground, right-click to operate, right-click a storage box (Mk1–Mk5) to fork it intact — preserving every stack, its tier, lid label and Mk2+ slot locks — and right-click to set it down where belts reconnect at once. Press **Space** to step off and park even while holding a box while you rebuild belts.
- **Flat floors, paved speed bonus and ramps.** Both machines roll on flat solid ground with a speed bonus on paved factory floors (concrete, bricks, planks, tiles, metal panels). The Pallet Jack stays strictly on one flat level; the Electric Forklift is faster, climbs half-slab and 45° loading ramps, and stacks boxes up to 3 blocks high.

## 2026-11-30 · v0.18.20 · Machine, pipe and item art rework
- **1×1 Ore Washer.** The Ore Washer now fits in a single 1×1×1 block while keeping its belt input, clean ore output, tailings side output, and water pipe connection, with a redesigned cylindrical scrubber tank and rotary trommel drum. Existing washers from older saves shrink automatically on load.
- **Reworked industrial 3D models & animations.** Upgraded the Quarry (full-depth truss shoring reaching down to your chosen dig depth, twin-girder overhead bridge, and rotary drill rig), Belt Ejector, Steam Turbine (spinning bladed rotor and load-scaled alternator glow), Arc Furnace (regulating 3-phase electrodes and crackling plasma arcs), Blast Furnace (reciprocating skip car, cycling bell, glowing tuyeres, and molten tap), Solar Panel, Nuclear Reactor, hyperbolic Cooling Tower, Research Lab, Research Center, and round cylindrical Screws.
- **Improved 128 px machine and pipe textures.** Refreshed textures across Pipes, Pumps, Outlets, Hoist Winches, Boilers, Accumulators, Diesel Generators, and all reworked machines.

## 2026-11-29 · v0.18.19 · Lock box slots
- **Mk2 storage boxes and up can lock slots.** Hover a slot in the box and click the padlock in its corner: that stack stays in the box and never goes out on a belt, and belts top it back up to that many after you take some. To keep 20 copper wire and send the rest on, put 20 in a slot and lock it. Sort leaves locked slots where they are.

## 2026-11-29 · v0.18.18 · Concrete looks like concrete
- **Concrete no longer looks like stone.** It is now pale cast concrete, flecked with sand and with small pebbles of mixed stone showing through, and a soft joint round each block, so it stands apart from dark, rough stone in your hotbar and inventory at a glance, and on walls you build.

## 2026-11-29 · v0.18.17 · Filters can send one item two ways
- **An item can now go more than one way out of a filter.** Picking an item for a second way no longer takes it off the first: it goes both ways in turn (⇄ on its chips), so you can send iron left and right and everything else straight on. × on a card takes it off that way only.

## 2026-11-29 · v0.18.16 · Quarry console, logs of every wood, G for scanners
- **A new quarry console.** Right-click a quarry to see the ground from above with the square it will dig, drawn at the size you pick. Set the width (3 to 15, always square) and the depth (down to bedrock) exactly, with the slider, the −/+ buttons, or by typing the number. Progress, dig rate, time left, the ore it found and its output sit beside it, with an On/Off switch and its buffers one click away. Quarries you already placed keep their boxes.
- **Logs of every wood place.** Birch, pine, palm, cherry, baobab, acacia, redwood, eucalyptus and bamboo logs now stand as pillars in their own bark, as thick as their trunks, and mine back as the same log.
- **G uses a scanner in your hand.** Holding a Scanner (or Line Hook or Telescope) in your right hand, with nothing usable in the left, G uses it. In either hand a scanner now scans once per press of G, or keeps scanning while G is held, instead of scanning by itself all the time.

## 2026-11-29 · v0.18.15 · No more floating leaves after felling
- **Felled trees no longer leave leaves floating in the air.** Where two crowns touched, or a tree grew a branch apart from its trunk, felling could leave a bit of branch hidden in the leaves, and those leaves never went away. Felling now takes the whole branch, and leaves already left floating in your world fall away a few seconds after you load it.

## 2026-11-29 · v0.18.14 · Held mining stays on one kind of block
- **Holding the mine button no longer digs into the ground by accident.** One press keeps to the kind of block it started on: trees, natural ground, ores, or things you built. Felling a tree or breaking a belt or machine stops there instead of digging the dirt or sand under it; press again to dig that. A row of dirt or a row of belts still goes in one hold.

## 2026-11-29 · v0.18.13 · Science packs in the tier colours
- **Science packs and research rings follow the tier colours.** The first pack is now the **White Science Pack**, then Green, Blue, **Purple** (was violet) and Gold, the same colours as the Mk1 to Mk5 stripes and kits, so the kit you can make next shows by its pack's colour. The research rings are named and coloured to match, and the violet kit is now the **Purple Kit**. Packs and kits you already have simply change colour.
- **Colour-blind tier colours cover packs too.** With the colour-blind palette (Settings) the packs, kits and research rings all take its colours, so every pack stays easy to tell apart.

## 2026-11-29 · v0.18.12 · Playtest fixes: log pillars, belt lines over holes
- **Logs can be placed again.** Placed logs stand upright as straight pillars: logs side by side stay separate posts instead of growing together like branches.
- **Belt lines stay level over holes.** Dragging a line across a short hole in the ground keeps it straight over the hole instead of stepping down into it and back up. A line that ends in the hole still goes down.
- **Belts carry you: On/Off** (Settings, Comfort & aim). Off, you stand still on a running belt, so you can build from it before you have a hover pack.
- **The Site Grader takes research now.** It is no longer craftable from the start: research **Site Grading** in the blue ring (after Steelmaking and Assembly). Graders you already placed keep working.
- **New tier colours.** Tiers now follow the rarity colours you know from other games: Mk1 white, Mk2 green, Mk3 blue, Mk4 purple, Mk5 orange-gold, on stripes, studs, kits and icons. Red is saved for a tier still to come. Mk1 belts keep amber sides that match their chevrons.
- **Quieter tier marks.** The Mk chip on icons is smaller and shows only the tier's colour; the item's name still says its Mk. With the colour-blind tier colours (Settings) the chip keeps its Mk number, and switching palettes now repaints the hotbar at once.
- **Grass stays off the undersides of blocks.** The underside of a grass block never sees the sun, so it now always shows soil.

## 2026-11-28 · v0.18.11 · Volumetric wind-reactive smoke, redesigned Smelter & Storage Box
- **Volumetric, wind-reactive streaming smoke.** Machine chimneys, locomotives, rocket pads, and burning trees now emit GPU-expanded billowing smoke clouds that curl lazily in calm air and churn chaotically with travelling gusts in high wind. Turning a machine on starts smoke cleanly at the chimney lip and rises upward; shutting it off detaches the plume to drift away naturally instead of flickering.
- **Redesigned Smelter & Storage Box.** Both machines now feature bespoke 3D models, higher-craft 128 px textures, and updated hotbar icons—a refractory-brick iron-banded Smelter with glowing hearth and tapered chimney, and a chamfered oak-and-iron Storage Box with latched lid and recessed iron corners.
- **No manual log placement.** Wood logs can no longer be placed back into the world as blocks (they remain usable for crafting and fuel).

## 2026-11-28 · v0.18.10 · Tidier left hand, mineable ice & finite water with springs
- **A quieter, more useful left hand.** Your left hand now holds only items that do something there—scanners, core drill, telescope, line hook, and lights (torches and lamps). It rests lower at the edge of the screen so it stays out of your view, lifts when you press **G**, and holds torches and lamps compactly (torches now have a slim 3D handheld model).
- **Real, mineable ice on top of frozen water.** In freezing weather only the top layer of still lakes and ponds turns into translucent **Ice** blocks, leaving liquid water underneath. You can mine and place ice blocks anywhere, and they gradually melt back to water (and melt away in your inventory) whenever you are above 0 °C.
- **Mass-conserving finite water & natural river springs.** Inland water above sea level now conserves matter strictly across flowing, leveling, pumping, melting and refreezing—mining ice from a pond smoothly lowers and refills the surface with no dent, melted ice on your floor spreads into thin puddles that evaporate in warm air instead of spawning infinite water, and partially lowered ponds refreeze cleanly by borrowing a fraction from adjacent water. New worlds (worldgen v15) place unbreakable, pluggable **River Spring** aquifer blocks at high-elevation river headwaters and mountain springs that continuously feed downhill streams and rivers, while the ocean remains endless.

## 2026-11-28 · v0.18.9 · Lighter frames
- **The world redraws about three times faster.** Rebuilding a piece of ground after an edit, grass or a newly loaded area now costs a third of what it did, so flying over big bases and old dug worlds no longer stutters.
- **Big factories cost less to look at.** Items on belts behind you are no longer built every frame, and lighting the rest is quicker, so a large base runs lighter while you stand in it.
- **Fewer hitches in big factories.** Machine parts and belt items now send half as much data to the graphics card each frame, so the slower frames in a busy base are about a third shorter.

## 2026-11-28 · v0.18.8 · Smoother grass
- **Spreading grass no longer slows the game.** Grass creeping over an old dug base made the game redraw the ground about 170 times a second; nearby grass now shows up in batches every few seconds instead, and a standing base runs about three times lighter while it spreads.

## 2026-11-27 · v0.18.7 · Gear
- **Your left hand informs, your right hand acts.** Put a scanner, core drill or telescope in your left hand (J) and press **G** to use it. A **G** on the left-hand slot shows when that works.
- **The scanner pings by itself** from the left hand. Hold an ore in your right hand and it looks for that ore only.
- **The core drill forecasts a miner:** hold a miner in your right hand, aim at a deposit, and see its rate, how many years the deposit lasts and how many miners already work it.
- **The telescope maps ruins:** G raises it, and a ruin your crosshair crosses goes on the map.
- You now see your left hand and what it holds, low on the left of the screen.
- **Tiers at a glance:** every machine and piece of gear that comes in tiers shows a chip with its Mk number in its kit's colour (the colour-blind palette applies). Items that work from the left hand have a dashed corner. Work gloves now show one upright glove, and the hover pack shows its two fans.
- **Your robot wears its gear.** Packs, jetpack or hover pack, exo frame, tool belt, boots, gloves and goggles show on your robot, in their tier's colours, so co-op friends can see what you carry. A robot that wears nothing carries no pack. The equipment screen now shows each slot beside where it is worn.
- **Each slot does one new thing.** The exo frame lets your hands reach 8 blocks instead of 5. Servo boots walk up a whole block. A jetpack or hover pack with nothing left to burn glides while you hold jump.
- **New: the Headlamp.** Make it from a lamp, a plate and wire with no research, wear it on your head, and it lights the way like a lamp in hand. X-ray goggles light the way too.
- Fabricator Gloves are now called Work Gloves Mk5.
- **New: Rope.** Make it from leaves and sticks with no research. Right-click under a ledge or overhang and it hangs straight down, up to 8 blocks per coil. Climb it like a ladder, and mine it to take the whole strand back.
- **New: the Line Hook** (Field Gear research). In your left hand, press **G**: it hooks the block you aim at within 24 blocks and pulls you there, holding you while G stays down. Aim at a power line and you ride along it, across poles. Jump to let go.
- **The sickle is now the Bladerang.** Right-click to throw it. It loops out 12 blocks and back, cuts the grass and small plants under it, and brings back the loose items it passes.
- **Flares:** **Shift+F** raises a column of light where you look. Everyone in your world sees it for a minute, in your colour.
- **A tidier inventory.** The equipment slots now sit in two rows beside your robot, with a faint sketch of the gear each slot takes, so the backpack and hotbar always fit on screen. Upgrade buttons show the gear they raise.

## 2026-11-27 · v0.18.6 · Weather
- **A real atmosphere.** Weather is simulated like the real thing: air pressure, temperature, humidity, clouds and wind across the whole world. Highs bring clear skies, lows bring cloud and rain, and they drift in from the west. Warm fronts, cold air over warm ground, and wind blowing up mountains all make rain, so windward slopes and coasts are wetter. Rain and storms come and go on their own, and it snows wherever it is below freezing.
- **Every place has its own temperature** from its climate, the season, the hour and its height, so mountains and cold forests see snow first and deserts never freeze. Snow stays on open ground while it is cold and melts as it warms up.
- **Lakes freeze in winter.** After a few cold days small lakes and ponds ice over, first as a thin grey skin, then thick enough to walk on; flowing water freezes later and the sea only in the coldest places. Colder places and higher lakes freeze sooner and stay frozen longer, and the ice melts again in spring. Pumps and water wheels keep working under it.
- **Weather works on your base:** clouds dim solar panels a little (down to 60% in a storm), and rain makes grass and saplings grow faster.
- **The calendar (Shift+N) shows a forecast:** the temperature now and the weather for the next six days. It is the same simulation run ahead, so it is right.
- **Weather Station** (research Meteorology, after Electronics): put it on a power pole and it measures the weather 640 blocks around. On the map (M), buttons in the corner show the measured temperature, rain and snow, air pressure or wind arrows inside each station's circle; rest the mouse on a spot for its numbers.
- **The weather under the minimap:** the sky, the temperature and the wind's direction and speed, plus humidity and air pressure where a Weather Station measures.
- **Enter opens chat.** In a world shared with friends, type and press Enter to talk to everyone; their lines show over the game for a while. Commands now start with / or ! (try /help); / and the backquote key still open the line with the / typed.
- **Trees and grass follow the year.** Oaks and birches bud fresh green in spring, turn amber, russet and bright gold in autumn, and shed their leaves leaf-by-leaf into bare winter branches. Cherry trees bloom pink in spring, grow deep green for summer, flare orange-red in autumn, and bare their dark bark in winter. Baobabs drop bare and acacias thin out in the dry season, while pines, redwoods, eucalyptus, palms and bamboo stay evergreen all year.
- **Fallen leaves, petals and seasonal meadows.** Grass, tufts, ferns and reeds shift from lush spring green to warm golden autumn and muted winter; wildflowers bloom through spring and summer and rest in winter (ore-indicator plants always stay visible); and shedding trees scatter fallen leaves—and cherry petals in late spring—onto the ground beneath them.
- **Lush 3D grass & dynamic ground plants.** Nearby grassy ground now grows real 3D tufts and taller meadow tussocks that rise thick in spring and summer, turn golden with dry straw tips in autumn, shrink short and sparse under winter frost and snow, ripple in waves with the real wind, and part gently around your feet. Wildflowers, ferns, reeds, bellflowers, dry brush, ore-indicator plants and saplings are now sculpted in curved 3D (domed daisies, cupped poppies, arching ferns and stalks) and sway and part together in the same wind. Adjust grass density anytime in **Options → Quality → Lush grass** (Off, Low or Full).
- **Wind in the trees, on the water and in your ears.** Tree canopies now sway in rolling gusts with species-tuned leaf flutter (airy birches, cherries, palms and bamboo move more freely than dense pines and redwoods; fallen leaves stay on the ground), open unfrozen water ripples downwind with chop and gale whitecaps, rain and snow slant with the wind, and a new ambient leaf-rustle sound rises in leafy woods when the breeze picks up (quieting when deciduous trees shed bare in winter while evergreens keep rustling). Toggle anytime in **Options → Quality → Wind motion**.
- **Your factory plays a groove.** Working machines near you (up to the four closest families within 26 blocks) play warm, pitched acoustic notes locked to a shared beat—marimba, vibraphone, kalimba, Rhodes, glass harp and celesta—moving gently across a four-bar phrase in harmony with the soundtrack. When machines starve, back up or lose power, their notes drop out so you hear stalls before you see them. Background music softens gently underneath, and the Sound page has a **Factory beat** slider and mute toggle.

## 2026-11-27 · v0.18.5 · Whole trees
- **A tree's leaves stay on it.** You can no longer pick leaves off a grown tree one by one; fell the trunk and the whole crown comes down with it.
- **A felled crown gives leaves:** one Leaves for every 4 leaf blocks, landing with the logs, sticks and saplings, so thatch stays easy to make.
- Leaves you placed yourself (a hedge) still break by hand.

## 2026-11-26 · v0.18.4 · Calendar
- **A season chip under the map:** the year as a small ring with today's mark, the season's icon, the day of the season (3/9) and the clock, gold by day and blue by night.
- **Shift+N opens the calendar:** the year ring with every day's daylight, today's day and night hours, and how many days until each season comes and how fast plants grow in it.

## 2026-11-26 · v0.18.3 · Seasons
- **The year has seasons.** A world starts on the first day of spring, and each season lasts 9 days (3 hours of play), so a year is 36 days.
- **Days follow the year.** Summer days are long (up to 16 hours of daylight) and winter days short (8 hours). The sky and solar panels follow them; over a year, panels make as much power as before.
- **Growth follows the seasons.** Grass, saplings and Forester trees grow twice as fast in spring, a little faster in summer, slowly in autumn and not at all in winter. Over a year they grow as much as before, so stock up on logs before winter.
- **The night sky and the snow keep the same year:** the stars turn once in 36 days, and snow falls in winter.

## 2026-11-26 · v0.18.2 · Underwater belts
- **Belts laid under water keep the water around them.** Water stays and flows around and through belts in lakes, streams and sea-level trenches, and breaking a wet belt leaves the water behind while items still move along it as usual.

## 2026-11-26 · v0.18.1 · Green on every side
- **Grass grows on every side that sees daylight**, not only on top: hill steps, banks and the edges of a ditch turn green, and ground in deep shade shows bare soil. Bare dirt near you greens over a few minutes, even where nothing was dug.
- **Fresh holes show soil.** Dig into a lawn and the sides of the hole are bare earth, as in a real garden; grass creeps back over them one side at a time over a few minutes.
- **Grass lives while any side is open.** It turns back to dirt only once every side is covered.
- **A new water wheel.** It stands upright on a timber frame and turns the way falling water pushes it: pour water on one side only, and its paddles carry it round. Water on both sides stalls it.
- **Pumps feel the height.** The higher a pipe climbs, the less water a pump lifts and the more power it needs, up to its tier's limit; a wheel driving a pump that feeds that wheel slowly runs down.
- **Outlets have a spout you can turn.** Place an outlet and its ghost shows where the water will fall; press R to turn it, before or after placing. Water now visibly pours from it.

## 2026-11-26 · v0.18.0 · The space elevator, phase 1
- **A space elevator to build.** Research **Space Elevator** in the Sky ring and place its **anchor** near the depot of a town or a city (one per world; it tells you whether the spot fits). The tether climbs into the sky in **eight sections of 64 blocks**, each a big order of steel beams, aluminium, plastic, chips and, higher up, rocket fuel, brought in by belts.
- **Its climbers keep your factory busy.** From the second section on they use goods every minute; miss a minute and the section waits. Empty fuel barrels come back out of the anchor's front. While its town is stalled, the elevator waits too.
- **You can see it grow.** Every section raises the tether, ringed with red lights every 64 blocks so it stands lit at night, and a climber car rides up the section being built. Right-click the anchor for the open section and the climbers' needs; the HUD tells you when a section is done or the climbers run short.
## 2026-11-25 · v0.17.0 · The Tool Belt
- **One Tool Belt instead of nine tools.** Pickaxes, axes, shovels and the Mining Rig are gone. Wear a **Tool Belt** (6 stone, 4 sticks) and every swing uses the right head for stone, wood or soil, with an empty hand or anything else in it. It never wears out.
- **Five tiers.** Mk1 digs twice as fast as bare hands and keeps 3 ore a block; Mk2 (6 iron plates) four times and 4 ore; Mk3 (Steel Tools, 6 steel plates) six times and 5 ore; Mk4 (4 violet kits) eight; Mk5 (4 gold kits) ten. Raise the worn belt in place from the button in the inventory, like packs and gloves.
- **Crouch to dig wide.** From Mk3, a crouched swing takes a 1×2 column (a walkable tunnel); Mk4 a 3×3 face of the same block; Mk5 cuts up to 32 connected blocks of one kind, a whole vein. It never takes a machine, a town plot or another kind of block.
- **Your old tools move over.** Loading a save wears your best pickaxe, axe or shovel tier (or a worn Mining Rig) as a belt; the old tools stay in your pack for the recycler. The highland workshop no longer mends tools, and tool belts join its half-price gear.
- **Field Gear** now unlocks Spring Boots only.

## 2026-11-25 · v0.16.0 · First-person pipette, To-do list, earlier blueprints & smoother start
- **Middle-click / `V` pipette.** Point at any placed block, machine or ghost and press **Middle mouse** or **`V`** to pull it straight into your hand — matching its direction, tier (or the closest tier you carry) and slab/stair/roof shape. With a **Paint Sprayer** in hand, pipette copies the surface paint under your crosshair.
- **Pinned To-do shopping list.** **Alt-click** any recipe in the build menu (`E`), or click **+ To-do** in the item guide, to pin targets to your HUD (`−` / `+` / `×`). The card tracks how many you hold and sums the missing parts or raw materials across your list.
- **Ghost mode (`B`) & Blueprints (`Z`) unlock in Green Science.** **Assembly** now opens manual ghost planning (`B`), quick ghost building from your pack (`X`), and copying/stamping blueprints (`Z`, `L`) hours earlier; **Construction Drones** in Violet Science still unlocks automated drone ports to build ghosts for you.
- **Red-pack starter techs for your first Research Lab.** **Underpasses**, **Fluid Handling**, **Masonry** and **Ore Scanning** now sit in the **Red ring** costing only **Red Science Packs** alongside the two Red belt deeds, so your first lab has immediate research to run before Green packs unlock.
- **Brisker opening & hand-crafting.** The starter line's output box now holds **11 pre-smelted Iron Ingots** so you can craft your first two Coal Miners right after mending the belt, hand-crafting runs about a third faster across early parts and machines, a misplaced starter belt prompts a clear nudge, and the Quarry tip waits until you have automated parts with a Constructor.
- **Clean first-person view & UI polish.** Retired the experimental third-person, strategy-follow and free-camera modes, fixed tool output counts in the item guide, synced the pause menu's guided-step card with the live HUD, and cleaned up HUD overlap behind the pause menu.

## 2026-11-24 · v0.15.0 · Frontier research tree, ring milestones, red deeds, Work Gloves & clay
- **Rings open by threshold, not gate techs.** Green, Blue, Violet and Gold Science techs are gone: finish any half of the previous ring and know the pack's parts to unlock the next science pack recipe, then craft or assemble your first pack to open the ring. Launching your first rocket opens the Sky ring.
- **Red-ring deeds.** Belt Routing (lay 40 belts) and Belt Lifts (run a belt line up 3 steps) now unlock automatically by doing the job rather than in a lab.
- **Streamlined tree (95 → 76 techs) with only real prerequisites.** Merged Mechanics + Belt Mk2, Mk3/Mk4 Logistics + Machines + Hauler packs into Mk3/Mk4/Mk5 Kits, Rails + Trains + Freight into Railways, Drone Power + Navigation into Construction Drones, Oil Processing + Refining into Oil Refining, Gas Wells + Processing into Natural Gas, Wafers + Accelerators into Chip Fab, Datacenters + Cooling, and AI Research into AI Labs. Split Architecture into Stone Styles, Glass, Metalwork and Paint; moved Forestry to Green, Logic to Blue, and yellow stained glass to Pigments.
- **Work Gloves.** Handcrafting I–III and Fabricator Gloves are now a 5-tier **Work Gloves** chain worn in the Gloves slot (+25% to +125% hand-crafting speed), raised in place with kits just like the Hauler Pack. Existing saves migrate automatically.
- **Deposit depletion forecast.** Hovering any worked deposit or miner on the world map or minimap — or opening a miner's panel — now shows remaining reserve %, units, active miner count, estimated time until dry, and a low-reserve warning when a deposit drops below 15% or 15 minutes left.
- **A new research screen (T) you discover as you go.** Rings run left to right as columns, disciplines are rows, and only what you have found shows: done, ready, and a faint hint of the next step. The next ring stays a lock until you open it. On the left: what your labs are doing, what is ready to start, and a checklist for opening the next ring. Click a tech to see what it unlocks, costs and needs, then press **Research** (double-click starts it, Shift-click queues it). Hover a tech to see the lines to what it needs and what it leads to; finished rings fold into a column of dots.
- **Towns want late goods.** From the village on, each town also uses up one late good of its trade: harbours take batteries, river towns drones, highland workshops AI accelerators and basalt forges aluminium plates. A town starts asking only once your machines have made one, so no village stalls on something you can't make yet.
- **Clay and kilns.** Smooth grey-brown **clay** now lies along rivers, lakes, ponds and shallow shores, and white **kaolin** in pockets on highland granite 150 or more blocks out. **Clay & Kilns** (Green) lets any smelter fire clay into **clay bricks** and the Glass Kiln into **terracotta roof tiles**; **Porcelain & Glazes** (Blue) fires kaolin with granite into **porcelain tiles**, and porcelain with green or red pigment into **turquoise** or **amber glazed tiles**. From the hamlet on, river towns use up clay bricks and terracotta once you have made them. New worlds have clay from the start; older worlds get it with **Worlds → Upgrade deposits**.
- **Codex popups.** A new element, an element with every form found, or an achievement now slides in at the top left with a chime: the element's tile in its colour, or a gold medal for an achievement. Click one to open the Codex on it.

## 2026-11-22 · v0.14.1 · Co-op invites work between the itch.io and web versions
- **Invite links now open the build you are playing.** Hosting from the itch.io version used to give a link to the web version, and joining it was refused as "a different version". The link now opens the same itch.io build, and the same game from either site is recognised as the same version.

## 2026-11-22 · v0.14.0 · Paint Sprayer, Glass Kiln & realistic wood and concrete art
- **Surface-only Paint Sprayer (no more 16 concrete items).** Research **Architecture** to craft the handheld **Paint Sprayer**. Hold **right-click** to spray-paint **just the surface you aim at** on concrete, plaster, masonry bricks, basalt tiles, metal panels, catwalks, roof tiles and timber frame — including every slab, stair and pitched roof slope. Paint the inside of a single-block concrete wall white and the outside red! Press **`Shift + R`** or **`Shift + Wheel`** to cycle all 16 pigment swatches plus **Strip Paint** (free), and press **`R`** to eyedropper any painted surface. One pigment coats **24 surfaces** (free in Creative). Existing coloured concrete in older saves migrates seamlessly to painted concrete.
- **Glass Kiln for stained glass.** Stained glass is now melted in a dedicated brick burner furnace — the **Glass Kiln** (unlocked with **Architecture**). Feed it **Glass**, **Sand** or **Quartz** plus any **Pigment** and fuel (by hand or by belt) to melt matching translucent stained glass (5 ground pigments with Architecture, all 11 mixed hues with Pigments).
- **Clean poured concrete & authentic wood textures.** Removed the dark tie-rod holes from poured concrete, and updated all **10 wood species** — both barks and sawn planks, floors and doors (Oak, Birch, Pine, Palm, Cherry, Baobab, Acacia, Redwood, Eucalyptus and Bamboo) — with species-authentic grain, knots, hues and lightnesses. Wood stays natural-only.

## 2026-11-22 · v0.13.0 · Slabs, stairs and pitched roofs
- **Shape any building block or roof tile.** Hold any building block — stone, bricks, concrete, coloured concrete, any wood's planks or floor, roof tiles (red, slate, green, thatch), plaster, metal, catwalk, glass or stained glass — and press **`Shift + R`** or **`Shift + Wheel`** to switch between **Cube**, **Half Slab (`½`)**, **Quarter Slab (`¼`)**, **Tall Slab (`¾`)**, **Stairs**, **Pitched Slope (45° roof)**, **Vertical Slab (`½`)** and **Trim Panel (`¼`)**. No extra crafting recipes or inventory clutter: one block places one shape and breaks back to one block.
- **Smart snapping, stacking and auto-connecting corners.** Aim at the top or bottom half of a block face to place top/bottom slabs or inverted/upright stairs and roofs; press **`R`** to turn stairs, roof slopes or vertical slabs (before placing or in place). Clicking the open face of a matching slab stacks it thicker (`¼ → ½ → ¾ → Full`) at no extra cost. Stairs and 45° pitched roofs automatically form seamless inner and outer hip/valley corners.
- **Smooth walking on slabs, stairs and roofs.** Walking onto quarter, half and three-quarter slabs puts you at their exact heights; walking up and down staircases and 45° pitched roofs steps smoothly without jumping or bouncing, with gentle camera glide.

## 2026-11-21 · v0.12.0 · Seismic prospecting
- **Scanning progression across eras.** Prospecting now climbs a clear tech ladder: **Ore Scanning** (Green Science) unlocks the **Scanner**, **Advanced Scanning** (Blue Science) unlocks the **Scanner Mk2**, and **Seismic Prospecting** (Violet Science) unlocks the powered 2×2×2 **Seismic Thumper** (40 kW; `R` turns its slice axis). Its animated hydraulic drop-hammer drives acoustic pulses down to bedrock.
- **2D MRI Cross-Sections & Interactive 3D Subsurface Volume.** Right-click a powered thumper to open the Seismic Console. Switch between **Tomography**, **Seismogram** wiggle-trace and **3D Volume** modes (`1`–`3`). In 2D modes, scrub perpendicular slices ±32 blocks like an MRI (`Wheel`, arrow keys or slider), rotate 90° between W–E and N–S (`R`), watch the active slice line move on the top-down radar inset, and click & drag to measure tunnel/shaft distances and angles. In **3D Volume** mode, drag to orbit a 48×48 subsurface cutaway down to bedrock, zoom with the wheel, peel away upper strata with the **Peel Y** slider, toggle layer filters (ores, tunnels, caves, water, terrain roof, active slice plane), and hover any 3D voxel to inspect or pin it to your map (`P`). Upgrade in place to **Mk2** (violet kits: lower noise, separated player tunnels, mineral families) and **Mk3** (gold kits: crisp tomography and confident ore identification).

## 2026-11-21 · v0.11.0 · Flamethrower and fire
- **Liquid-fuel Flamethrower and burning trees to charcoal.** Research **Flamethrower** (after Refining) to craft the hand torch from steel plates, pipes, iron rods and an empty barrel. Runs on **naphtha or diesel barrels** from the refinery or cracker (returning empty barrels; never uses coal). Hold **right-click** for a continuous blue-to-orange torch flame: works like a weed torch on ground plants (clearing right where you aim without igniting neighbouring plants) and sets grown trees and saplings ablaze. Burning trees flare across their canopy and smoulder down their trunk with rising smoke and warm glow before leaving **Charcoal** at their foot.
- **Charcoal works as coal everywhere.** Charcoal burns with the same energy as coal in smelters, boilers, generators, coal miners and jetpacks, and stands in for coal in every hand recipe, machine recipe (steel, silicon) and town order. Fire is peaceful: it burns only what grows and never touches placed blocks, machines or houses.

## 2026-11-21 · v0.10.0 · Natural gas chemistry
- **Deep natural gas fields and gas wells.** Worlds made from this version on — and older worlds whose deposits layer you upgrade in **Worlds → Upgrade deposits** — hold deep **gas shale** veins and lodes 220+ blocks out under plains, lowlands and deserts (scan for them with a Scanner; they leave no surface stain). Research **Gas Wells** (after Oil Processing) to place a **Gas Well** (2×2×3, 90 kW) that fills empty barrels with raw natural gas, and a **Gas Plant** (3×3×4, 140 kW, water pipe) that sweetens 4 raw gas barrels into 2 methane, 1 ethane, 1 LPG and a sulfur.
- **Clean gas power, cheap hydrogen, polyethylene and associated gas.** Research **Gas Processing** (after Gas Wells and Acids and Lubricants) to build the **Gas Turbine** (3×2×2, clean 600 kW power from methane or LPG barrels, returning empty barrels and running ahead of diesel generators), the **Steam Reformer** (2×2×3, 100 kW, turns 1 methane barrel + 2 empties + water into 3 hydrogen barrels at a fifth of the electrolyser's power draw), and the **Wellhead Separator** (2×3×3, 110 kW, replaces a pumpjack over any oil sand deposit — including in old worlds — to extract associated raw gas alongside crude oil). Crackers also steam-crack ethane and LPG into **ethylene** for **polyethylene** plastic in the chemical plant without naphtha, and lubricant barrels now go into rotating gas machines.

## 2026-11-21 · v0.9.9 · Upgrade deposits in old worlds
- **Carry older worlds forward with newer deposits.** World generation is now split into four independent layers (ground, water, cover and deposits). Older worlds whose deposits layer is behind show a one-time notice on the Home page and an **Upgrade deposits** button in the **Worlds** menu: upgrading brings newer underground deposits to ground you have not touched while leaving your terrain, rivers, trees, buildings and running factory completely unchanged (in co-op, the host decides). Creating a **new world** still brings all terrain, river and tree updates.

## 2026-11-20 · v0.9.8 · Eight new soundtracks
- **More music for places, towns, factories and orbit.** Eight new pieces join the soundtrack: **Tide & Timber** on the sea and coast, **Canopy & Moss** in wet lowlands and forests, **Obsidian Forge** on basalt fields, **Lantern Market** inside towns, **Orbital Drift** under the night sky and high altitude once you reach the Gold/Orbit science era, and **three distinct factory tracks** that play near a running factory and shift with your research era — **Copper & Cogs** (Red/Green science), **Iron Cadence** (Blue science) and **Silicon Pulse** (Violet/Gold science). Tracks still stream on demand when they play, so startup stays fast.

## 2026-11-20 · v0.9.7 · Faster factories
- **Big bases run much smoother.** Belts, machines, poles, pipes, tracks and power wires are now kept on the graphics card between frames instead of rebuilt from scratch every frame, and conveyor belt treads scroll directly in the shader. Only moving items, status lights and animated parts update each frame, cutting steady frame times on large factories by roughly a quarter (and more than halving the engine's frame work). Everything looks and behaves identically, including lamps lighting belts, X-ray goggles and strategy view.

## 2026-11-20 · v0.9.6 · Stained glass and uniform coloured concrete
- **Sixteen colours of stained glass.** Unlocked by the **Architecture** tech alongside framed glass and the first concretes, made in an assembler from 4 plain glass plus one or two minerals or metals (no dyes needed). Stained glass is genuinely translucent: you see the world, machines and lamps right through coloured leaded panes, neighbouring panes of the same colour fuse cleanly without internal seams, and both sunlight, lamp light and laser beams pass straight through.
- **All sixteen coloured concretes now share one poured-concrete look.** The eleven Pigments-tech concretes (blue, orange, purple, cyan, lime, pink, sky, grey, brown, maroon and navy) now use the exact same high-resolution poured-concrete texture with board lines and tie-rod holes as plain concrete and the original five coloured concretes.

## 2026-11-20 · v0.9.5 · Visual HUD cards, machine switches, any wood and pole wiring
- **Visual top-of-screen HUD cards.** Aiming at a machine, pole, belt, box, lab or ore deposit now shows coloured tier pills with upgrade kit icons, glowing status dots, isometric recipe flow diagrams, hotbar-style mini inventory slots, segmented efficiency and power/flow/compute bars, pole connection pips and compact keycap/mouse-button control strips instead of walls of text.
- **On/Off switch in every active machine's menu.** Right-click any active machine (including Crafters, Smelters, Miners, Quarries, Generators, Optimizers, Swarm Hubs and Winches) to shut it off and drop its power and fuel draw to zero without tearing it down. Older worlds load with every machine on.
- **Any tree species' wood works everywhere.** Birch, pine and every other species' logs and planks now count for town upkeep and Harbour contracts, burn as fuel in smelters, boilers and generators, recycle for the same value and appear in the item guide.
- **Easier power pole placement and wiring.** Hold **Crouch (`Ctrl` / `C`)** while placing a Power Pole or Long-Distance Pole to place it standalone without auto-wiring to an existing grid. With a pole selected, aim at another pole or machine (a red preview wire highlights a connection about to be cut) and press **R** or **Crouch + Right-click** to connect or sever the wire — or use it on a pole itself to disconnect all its wires.

## 2026-11-18 · v0.9.4 · Pigments tech: eleven more colours
- **A new tech, "Pigments"** (after Acids and Lubricants and Architecture; four packs). The chemical plant makes **blue pigment** from a copper ingot, a barrel of acid and a unit of water (the empty barrel comes back), and **mixes two pigments into a new hue**: orange (red and yellow), purple (red and blue), cyan (blue and green), lime (green and yellow), pink (red and white), sky (blue and white), grey (black and white), brown (red and green), maroon (red and black) and navy (blue and black). Every new pigment tints concrete in an assembler (4 concrete and one pigment make 4 blocks), so there are now **16 coloured concretes**. Acid finally has a second use besides chips. Older worlds load fine; the tech starts unresearched.

## 2026-11-18 · v0.9.3 · Ground pigments
- **Colours now come from pigment.** Five new powders, ground by hand from what you already have: **red** from an iron ingot, **green** from a copper ingot, **black** from coal, **white** from quicklime, **yellow** from sulfur. Coloured concrete (an assembler, 4 concrete and one pigment make 4 blocks) and the three roof tiles (4 tiles from 2 stone bricks and one pigment) take a pigment instead of the raw mineral. Red and green roofs and red and green concrete now cost an ingot's worth of metal where they cost an ore or a smaller pinch before; nothing is locked. More hues from the chemical plant come later. Older worlds load fine.

## 2026-11-18 · v0.9.2 · Street lamps
- **Tall street lamps.** The "LED Lamps" tech also unlocks a street lamp: a slim post four blocks tall that bends over into a lantern, made from iron rods, iron plates and an LED. The arm leans the way you were facing when you placed it, so it reaches over the road in front of you. Its light is the brightest LED light, from high up where low walls and machines don't shade it, but its pool on the ground is 3 blocks smaller than an LED's standing on the ground. Break any part and the whole lamp comes down. Needs no power. Older worlds load fine.

## 2026-11-18 · v0.9.1 · LED lamps
- **LED lamps: brighter light, any colour.** The new tech "LED Lamps" (after Architecture and Electronics) unlocks a lamp made from glass, silicon and copper wire. It lights the ground around it wider than a plain lamp (full light out to 24 blocks, where a lamp's is 17) and needs no power. **Right-click** one to open its panel: three brightness bars (a placed LED starts at the brightest; the dimmer two are for mood), a colour wheel and swatches. The lamp and its glow take the colour you pick; the walls it lights stay plain light. Crouch to place a block against one. Older worlds load fine.

## 2026-11-17 · v0.9.0 · X-ray goggles
- **See your belts, pipes and machines through the ground.** The new **Head** slot holds the X-ray Goggles (tech "X-ray Goggles", after Hoists: steel plates, circuits, copper wire and silicon). Wear them from the inventory with a Shift-click, then press **Shift+X** to switch the view on or off. Buried belts, underpasses, lifts and machines show through the ground within about 28 blocks, tinted cyan; whatever is in the open looks as it always did. A goggles badge at the top and a faint blue rim tell you it is on, and the choice is remembered in this browser. Older worlds load with the Head slot empty.

## 2026-11-17 · v0.8.19 · Firefox textures fixed
- **Firefox shows the right textures again.** Leaves and stone were drawn with the wrong pictures there. Browsers that block canvas reading (a privacy setting or extension) now get the plain built-in textures instead of a black world.

## 2026-11-17 · v0.8.18 · Room for many more blocks
- **Under the hood: the game can now hold far more kinds of block.** Until now it had room for 255 and 220 were taken, which would have stopped the next machines, lamps and glass. Nothing looks different and your worlds load as before. The one cost: the map's remembered tiles take twice the room in this browser, and a loaded world uses more memory for its ground.

## 2026-11-17 · v0.8.17 · Why the chemistry works
- **The chemical machines' recipe cards say what the batch stands for.** Distilling, cracking, plastic, acid, lubricant, pure water, electrolysis, rocket fuel and enriching uranium each carry one line of the real process behind them, on the recipe card in the machine's panel and on the item's page in the build menu.
- **A refinery stuck on diesel now says what to do with it.** The "full" card for a diesel barrel names the diesel generator that burns it for power and the recycler that destroys it for coins, with the research each one needs. Any stuck item that no recipe takes now mentions the recycler too.

## 2026-11-17 · v0.8.16 · Colour-blind colours for the tiers
- **Settings, Picture, "Colour-blind colours": a second set of tier colours.** Mk1 to Mk5 are normally red, green, blue, violet and gold, and a blue and a violet look the same to some eyes. The colour-blind set is blue, vermillion, violet, teal and gold, picked so every pair stays apart for red-green and blue-yellow colour blindness, and it runs from dark to light. The stripes on belts and machines, the upgrade kits, the studs, the item chips and the upgrade outlines all follow it. The pips and the Mk numbers are the same either way, and the choice is kept in this browser only.

## 2026-11-17 · v0.8.15 · Power lines hang from the insulators
- **Wires now leave the crossarm's insulators, not the middle of the post.** A pole's wire picks the insulator on the side the other end lies towards, so a line between two poles runs from the near insulator of one to the near insulator of the other. Several wires on the same side fan out a few centimetres along the arm.
- **Towers hang their wires from the arm tips.** A long-distance tower's wires leave the clamps of its two crossarms, lower arm first, and the lightning wire at the peak carries none. Nothing about power changes: only where the wire is drawn, and the wire you are about to make previews the same way.

## 2026-11-17 · v0.8.14 · A card to point you at the map
- **Walk 150 blocks from where you started and a card tells you about the map.** It says to press M for the map of where you've been, then click it to pin your base so you can find the way back. It goes away once you open the map (or press H), and it never shows in worlds you have already played.

## 2026-11-17 · v0.8.13 · A card for your first planner site
- **Craft the Planner and a card now shows you how to use it.** It says to hold it, then right-click one corner of the ground you want to move, then the opposite corner, and to pick dig, fill or flatten in the panel. It goes away when your first site is marked, or press H to wave it off. Worlds that already have a site never see it.

## 2026-11-17 · v0.8.12 · Build a ghost yourself with X
- **Aim at a ghost and press X to build it now.** The item comes from anywhere in your pack, whether it is in your hand or not, and the building faces the way the ghost does. With the item missing, a line tells you which one. Works in and out of ghost mode, within arm's reach. (In strategy view X still stops walking.) A blueprint stamp plus X is the fast way to build a layout by hand: aim, tap, aim, tap.

## 2026-11-17 · v0.8.11 · Ghosts look like buildings, and ghost mode shows its keys
- **Ghosts are now see-through blue copies of the real building** (machines, belts, poles, boxes), not empty boxes. Stamping a blueprint previews every machine the same way, so you can see what it holds before you place it.
- **Ghost mode has a controls card** on the right. It says you are in ghost mode, puts **B: Exit** at the top, and lists the keys that work right now (plant, tear down, mark a box, copy, deselect, stamp, turn), drawn with your own keyboard layout. The list changes as you mark corners, select a box or hold a blueprint.

## 2026-11-17 · v0.8.10 · A walk through your first blueprint
- When the "Building the same again" tip offers a blueprint and you press B, a card and floating key prompts now lead you through it: **Z** on one corner of your machines, **Z** on the opposite corner, then **Enter** to copy. The prompts follow what you have done, so they always show the next key. Saving a blueprint finishes the lesson, and H dismisses it.

## 2026-11-17 · v0.8.9 · Faster first load
- The picture pack is now 2.7 MB instead of 4.5 MB, with every pixel identical. The game starts sooner on slow connections.

## 2026-11-17 · v0.8.8 · Mergers, clearer splitters and filters, machine doorways
- **New: the merger** (Belt Routing, beside the splitter and filter). Belts come in at the back and both sides, one belt leaves at the front. It takes from each input in turn and skips any that are empty, so one busy belt can no longer starve the others.
- **Splitters, filters and mergers look different at a glance.** The splitter's roof shows gold arrows fanning out, the merger's cyan arrows coming together, and the filter's a sieve over coloured items. Each opening has a cyan band if items go in and a gold band if they come out, and a lit arrow shows which side is served right now. Their inventory icons follow the same colours.
- **One colour language for every port:** cyan means items go in, gold means they come out, and arrows always point the way the items move.
- **Machine ports are now dark doorways** that items disappear into. A small lamp above a doorway lights in the port's colour when a belt is really connected to it, and a connected belt runs straight in or out with no end bar.

## 2026-11-16 · v0.8.7 · Hints for recipes and upgrades
- **An assembler (or chemical plant, upgrader) with no recipe chosen now gets a hint:** a card and a floating **Open** prompt over the machine tell you to right-click it and pick what it makes. It shows once, only when the machine stands near you for a while, and never in worlds you already played.
- **A machine that is running flat out with its inputs piling up now gets an upgrade hint** when you point at it while carrying the kits for its next Mk: a card and an **Open** prompt, where the panel has the upgrade arrow. It shows once, and only when an upgrade would really help.

## 2026-11-15 · v0.8.6 · Bolder upgrade kits
- **Kits are now fully painted in their tier colour,** top and sides, with one white pip per Mk, so you can tell them apart at a glance in a full backpack.
- **The Green Kit is really green** (it was a teal close to blue), and so is everything else that marks Mk2: belt chevrons, miner bands, pole and pump stripes.

## 2026-11-15 · v0.8.5 · A simpler upgrade button
- **The upgrade button is now a picture:** an up arrow and the next Mk, the kit's icon and how many you hold out of how many it needs (red while you are short, a padlock while the research is missing). The hauler pack's button looks the same. The full sentence is in the tooltip.
- **The mining note under the hotbar is gone** from the inventory.

## 2026-11-15 · v0.8.4 · Real recipe times, rates a minute and a second, miner menus
- **Recipe times follow the machine.** The time on a recipe card was always the Mk1 time; a Mk3 smelter now shows the shorter time it really takes, and it changes the moment you upgrade.
- **Every recipe card shows what one machine makes a minute and a second** ("Makes 40/min · 0.67/s"), and each ingredient shows how many it uses a minute, so the ratio between machines reads straight off the panels. The top of a machine's menu is a small table: one row for each item it uses and makes, with the amount per minute and per second.
- **Miners open a menu.** Right-click a miner (any Mk) to see its output, how much ore it makes a minute and a second, how much of the deposit is left and how long it lasts. Right-clicking no longer empties it into your inventory; use the Take output button or click the stack.

## 2026-11-15 · v0.8.3 · Upgrade buildings from their menu
- **An "Upgrade to Mk N" button in a building's menu.** Open a miner, smelter, constructor, assembler, lab, generator or storage box that has a higher Mk and the button shows the next Mk and the kits it costs, with how many you carry. It is greyed out until you have the research and the kits. Nothing inside the building moves.
- **Diesel is half as energy-rich.** A diesel generator still gives up to 400 kW, but a barrel now lasts 50 seconds at full load instead of 100, so it needs twice the barrels.

## 2026-11-15 · v0.8.2 · A keyboard picture on the Controls page
- **The Controls page shows your keyboard.** Every key the game uses is lit in the colour of its group (getting around, building, screens, planning, camera, other). Point at a key, or press it, to see what it does. Pick a group to fade the rest. The list is still below, and the mouse buttons have their own row.
- **It follows your keyboard layout.** The keys are printed the way yours are (French Z Q S D, German Y and Z, Dvorak, Colemak). The game reads your browser's layout when it can, learns from the keys you press otherwise, and lets you pick a layout by hand. The controls themselves stay where they are: W A S D is always the same four keys.
- **The "Turn" prompt in the world and the first steps on the Home page** use the same labels.
- **A new Home page for when you come back.** It shows where you left off (the tip you were on and the research running), four buttons that open the inventory, power and production, research and the map (E, P, T, M), and a few numbers about your world. The handy keys list is gone: every key is under Controls.
- **The Home page greets you with a different line now and then.** The old plain lines are still among them.
- **The menu's header is tidier:** the version number sits small beside the name, and the subtitle is gone.

## 2026-11-15 · v0.8.1 · A tidier menu and a master volume
- **The version number sits next to the game's name** at the top of the menu, where it is easy to see.
- **Settings no longer slide to the side.** The menu stays where it is; behind it the game still shows your changes straight away (field of view, the movement vignette, the crosshair).
- **Settings are in groups.** Tabs along the top: View (camera, field of view, turning speed, your hand), Comfort & aim (the vignette and the crosshair), Picture (sharpness, render distance, the performance report), Sky and Saving. Each fits on about one screen, and the menu remembers the tab you were on.
- **Sound has a master dial.** It turns everything up or down at once and plays a short sound when you let go, so you can judge the level. Sound effects, ambience and music keep their own levels under it. **Mute all** (or K) mutes the master, so when you unmute your own mix comes back. **Reset levels** puts every level back to the start.
- **The sound designer button is gone from the menu.** Press O in game to open the designer, as before.

## 2026-11-15 · v0.8.0 · A better research order, and square research tiles
- **TekBloom has version numbers now.** This is 0.8.0; you can see it at the bottom of the menu and next to each update here from now on. Small updates count up the last number, big additions the middle one, and 1.0 waits until the game has been played and balanced from start to finish.
- **Research tiles are square now,** each with an icon for its kind of research (logistics, power, fluids, electronics, drones, personal gear and so on) in a ring that fills as the research goes. Zoom out and the names get bigger; zoom further and you see only colours. The hover card shows the same icon.
- **The tech tree follows when you need things.** Masonry (bricks, quicklime) and Fluid Handling now come right after Mechanics, and Hydropower no longer waits for Steam Power. Rails need Earthworks, Ore Washing comes with Ore Crushing, Jetpack needs Exosuit gear, and the Hauler packs (Mk2 in Hauler Gear, Mk3 to Mk5 each later) are spread along the game instead of bunched. Auto-Routing and AI Survey now use violet packs instead of gold. Forestry (the forester) moved up to the violet era, after Violet Science. Research you already finished stays finished, but a Forestry already in progress now needs violet packs.

## 2026-11-15 · Bigger boxes, a better pumpjack, and real saplings in your hand
- **Storage boxes go up to Mk5.** Violet kits make a Mk4 box (60 stacks; Mk4 Logistics) and gold kits a Mk5 box (72 stacks; Mk5 Machines). Upgrade a placed box in place, or craft one; what is inside stays.
- **Pumpjack Mk2.** Once Mk5 Machines is done, 4 gold kits upgrade a pumpjack: it draws twice as fast and keeps 97% of the oil instead of 90% (160 kW instead of 90). The oil field's own limit still caps how much it can give, so the most you gain is on a rich reservoir. A pumpjack now stands on a slab wearing its Mk studs.
- **Saplings look like saplings when you hold or drop them.** They were a block with the picture on every side; now they are the plant itself, two crossed sheets like the one you plant, for every tree and the bamboo shoot. The inventory icon is unchanged.
- **A tidier build menu: one tile per building, whatever its Mks.** Smelters, miners, belts, boxes, hauler packs and the rest that come in Mk1, Mk2, … are now a single tile showing the Mks you can see (Mk1–5). Click it and a small popover lists the Mks: craft one, Shift-click for several, right-click to take one apart, and the popover stays open so you can craft more. It never covers the rest of the menu: click anywhere else or press Escape and it goes away. With only one Mk unlocked the tile is just that building.

## 2026-11-14 · Smoother trees
- **No more freeze when a sapling grows into a tree**, and a shorter hitch when a tree falls. The game now redraws a new or fallen tree over the next few frames instead of all at once.

## 2026-11-14 · Felling whole trees, and wood in every colour
- **Trees come down whole.** You no longer dig a grown tree out a block at a time. Swing at its trunk near the ground and keep swinging: a red mark shows on the bark, and hitting it counts twice. When enough is done the tree tips over away from you, and its logs land along where the trunk falls. With a bare hand it takes about as long as digging out every block of the trunk used to; an axe is quicker, as before.
- **Each tree gives its own wood.** Birch, pine, palm, cherry, baobab, acacia, redwood and eucalyptus trees drop their own logs, and bamboo drops bamboo. Branches come down as sticks, and the crown leaves a sapling or two.
- **Planks, floors and doors in every wood's colour.** Saw any log into planks of its own wood, and make floors and doors from them. Every wood works in every recipe that asks for logs or planks, and what you make keeps the colour of the wood you used.
- **Tree fixes.** No more dark patches round the feet of bamboo and baobabs or on pine trunks, palm trunks bend smoothly with their fronds arching from the top, and branch ends taper instead of looking sawn off.
- **Logs you placed, and trees in worlds you already have, still break a block at a time.**
## 2026-11-14 · Eleven kinds of tree, and bamboo
- **New worlds grow real-looking trees.** Leaves are drawn as leaves, not blobs, and every tree grows its own branches: wide oaks, slim birches, pine cones of needles, pink cherry blossom in groves, palms leaning over beaches, flat-topped acacias and fat baobabs on warm dry plains, giant redwoods on wet highlands, pale tall eucalyptus and stands of bamboo in warm lowlands.
- **Forests have their own places.** New worlds have savannas, boreal forests, eucalyptus woodlands, bamboo forests and redwood forests, each with its own trees and ground cover.
- **Trunks stay clear.** No leaves hang around a trunk below its crown, so you can see the wood and reach it from the ground.
- **Each new tree drops its own sapling.** Plant one and it grows into a young tree of its kind. A forester plants and fells them like oaks; it takes the trunk and chips the branches.
- **Worlds you already have keep their trees.** Only new worlds (and new saplings) grow the new ones.
## 2026-11-14 · Lifts that go down, and hover packs that charge from further away
- **Belt lifts can carry items down.** Feed the top of a stack of lifts from a belt one block behind and one up, leave its foot unfed, and the stack lowers items and hands them on straight ahead at the bottom.
- **Dragging a belt line uses lifts at cliffs.** With lifts in your inventory, a line that meets a cliff more than one block high climbs it on a stack of lifts, and a line you point down at lower ground goes down the cliff on lifts. Point level with the top and the line stays level over the drop, as before. The line's card says how many lifts it uses.
- **Hover packs charge as far from a pole as the pole reaches another of its kind:** 10 blocks from a Mk1 pole, 16 from Mk2, 32 from Mk3 and Mk4, and 160 from a long-distance pole (was 6, and 32 for long-distance poles).

## 2026-11-13 · Three-way filters, glowing lamps and your hand in view
- **Filters now sort three ways.** Right-click a filter: its panel shows left, straight on and right as the filter sees them. Add items to each way, remove them with ×, and pick which way gets **everything else**. While the item list is open, Shift-click a stack in your inventory to add it. New filters send everything straight on until you pick something; filters you already built work as before.
- **Lamps glow.** Lamps, torches and panel lights now cast a soft glow around them, strong at night and faint by day.
- **You can see what you hold.** In first person your hand shows low on the right with the tool or block in it, and it swings as you dig. Everything you hold is the same size, a little larger than a block used to be, and stays still on screen as you look up and down. Tools are held by the handle and swing like the real thing: a pick or axe winds up and strikes edge first, a shovel stabs in and levers up, a sickle sweeps across. Other players now hold their tool in the right hand. Don't want it? **Settings → Comfort → Hand in first person.**
- **Power lines stay off the ground.** When a wire between two poles would cut through a hill, a free wooden prop appears to hold it up. It costs nothing and moves if you dig the hill away.
- **Canisters are now called barrels.** Searching "canister" still finds them.
- **Belt lifts look like one belt.** A lift's belt now comes in level with the belt that feeds it, climbs its front in one unbroken run however many lifts you stack, and turns over the top level with the belt it hands to. The plates between stacked lifts are gone.
- **Belt lines look like one belt.** The cross bars between belts that hand items to each other are gone; a bar shows only where a line starts or ends.

## 2026-11-13 · A personal drone that runs your errands
- **Press Y to open your personal drone's panel.** Search anything in the storage boxes and machine outputs within 64 blocks (twice as far as before) and send the drone for a stack or for all of it. It takes from your storage boxes before boxes on a belt line, and those before what machines have made, and makes as many trips as it takes.
- **Need something you have none of?** Search it anyway: if you can craft it by hand, **Fetch parts & craft** sends the drone for the materials and crafts it for you when they arrive. The item's page in the build menu has the same button.
- **Put away** takes every stack in your backpack whose item already has a box nearby back to that box, like quick-stacking into chests. Your hotbar stays as it is. **Store** sends a single stack to its box, or to an empty one. **It never puts anything into a box on a belt line** (one a belt or miner fills, or one that feeds a belt), so your production lines never clog with the wrong items, and it never fills an empty box you labelled. **For everything else, label a box "Misc (drone fills)"** in its box screen: when nothing has a box of its own and no empty box is left, the drone puts it there, several kinds together.
- **It keeps the stack in your hand topped up**: when you have built or used your way down to a quarter of a stack, it fetches the rest by itself. Turn it off in the panel.
- **Orders queue up** and the panel shows what it is doing and when it will be back. The line by your hotbar says so too, and tells you when something is not in reach or there is no room.
- **Order it from your inventory:** press **Drone** above the backpack (or Alt-click a slot) and click the slots you mean. Send the full ones to storage, or fill the empty ones with a stack of anything in reach.
- **See at a glance what it is doing for each slot:** a slot it is filling shows a faint picture of what is coming, a ring that fills up as the drone flies, and the seconds until it lands. A slot it is emptying shows an arrow up. Your hotbar at the bottom of the screen shows the same, so you can watch it without opening anything.
- **Shift+Y** still sends it for a stack more of what you hold, and it lands in your hand. So does a top-up.
- **A new look:** a white quadcopter with carbon arms, spinning props, a camera underneath and red, green and white lights. It flies smoothly, leans into its turns, dips at each box and carries what it picked up on a line under it. Your co-op friends' drones fly too.

## 2026-11-12 · Saving on itch.io
- **If your browser won't let the game save while it's shown inside the itch.io page**, the Worlds page now says so and offers to **open the game in its own tab**, where saving and importing work. This happens when a browser blocks third-party cookies or storage, as many private windows do.

## 2026-11-12 · A real pumpjack
- **The pumpjack is now a full-size oilfield pump**, 2 blocks wide, 3 long and 3 tall. A motor turns a crank with heavy counterweights, two arms rock the walking beam on its A-frame, and the curved horsehead at the front lifts the rod in and out of the wellhead. It moves while it pumps and comes gently to a stop where it is when it waits.
- **Empty canisters go in at the back** (the motor end), and **full ones come out at the front** (the wellhead end).
- **It finds oil under any part of its base**, so you no longer have to line up one exact block over the reservoir.
- **Pumpjacks you already built keep working as they are**: they stay one block, as a small model of the new one. Pick one up and place it again to get the full-size pumpjack.

## 2026-11-12 · See where items go, and what's in each box
- **A see-through ghost shows a big machine before you place it**, right where it will stand. It turns red when something is in the way.
- **Every side that takes or gives items now shows it plainly.** A short belt sticks out of each such side with arrows on it, and an item rides along it: into the machine where it takes items, out where its product leaves, and a single arrow where a byproduct like slag leaves. The ports on the far side show through the ghost, and the hint line names the sides as you see them ("in: far, left · out: near"). Press R and it all turns with the machine.
- **Machines you already built show a pad on the floor at every open side that takes or gives items**: arrows pointing in or out, and the item that goes there. Hold a belt to see the full arrows and belt stubs instead.
- **Storage boxes show what's inside on their lid**: the item they hold most of, standing on a small plate and turned to face you, from any side and as far as you can see the box. Or pick a label from the menu in the box's screen (type to search: Ores, Metals, Parts, Electronics, Tools, Wood, Stone, Fuel, Science) and the box shows that icon instead, full or empty. Your co-op friends see the same labels.
- **Crushed and washed ore, sulfur and quicklime ride belts half again as big**, so the little heaps are easy to tell apart.

## 2026-11-09 · Bigger items on belts
- **Items riding a belt are bigger**, so you can tell plates from rods from ingots at a glance. Fluid canisters ride bigger still. Belts carry exactly as much as before.

## 2026-11-08 · If the game runs slowly
- **The game now tells you when your browser isn't using your graphics card**, and how to turn it on. Without it everything is very slow, so this is the first thing to check.
- **Settings has a new Performance section** with a Copy report button. Play for a minute, copy the report and paste it wherever you tell us about the problem. It holds no names or saves, and goes nowhere unless you paste it.
- **New Picture quality settings:** sharpness, render distance and smooth edges. Render distance now changes while you play, no address tricks needed.
- **The game lowers its own sharpness if it runs slowly**, and tells you when it does. If that isn't enough it suggests something else on the home page, and never changes how the world looks without asking. Turn Automatic off in Settings if you would rather choose yourself.
- The frame counter on F3 now reads true on slow computers, and shows how slow the slowest frames are.

## 2026-11-07 · Round trees
- **Trees are no longer made of cubes.** Trunks are round, with bark all the way round, a wider foot where they meet the ground and rings of end grain where they are cut. Branches running sideways join their trunk.
- **Leaves grow together into one soft, lumpy crown**, shaped by all the leaves around them, with a leafy fringe at the edge and shade inside. A row of trees becomes one hedge-like canopy.
- **Logs you carry, drop or send down a belt are round logs too**, with end grain on their cut ends, in your hand and in the inventory.
- **The forester's crane keeps the tree looking like a tree**: the crown it lifts stays round, and when it cuts the trunk into logs, the trunk slides through the head and a log drops off at each cut, instead of the whole trunk shrinking.
- Only the look changed: you still chop, mine and place logs and leaves block by block, and you bump into them exactly as before.

## 2026-11-07 · The forester
- **A new machine, the forester, keeps a wood lot for you.** Research Forestry (red packs only, right at the start) and place it facing flat grass or dirt: it works an 11×11 patch in front of it, with 9 spots for trees on a grid, and a fence shows its edge. While you hold one, a green outline shows the patch; if stones, holes, water or buildings are in the way, they light up red and it won't place.
- **A harvester crane does the work.** Its knuckle boom swings out, the head grips a trunk, saws it through at the foot, lays the tree down and feeds it through its rollers into logs, then carries them back to the bunk and plants a sapling. Wild trees on its patch are felled too, and its neighbours keep their crowns.
- **A slow but steady supply**: about 6 logs a minute from a full patch. Put a few saplings in it to start; after that it keeps itself in saplings. Logs leave on a belt leading away from it, or take them from its panel. It needs 20 kW while it works.
- **Upgrade it with kits** (unlocked by the same research as the quarry's upgrades): Mk2 works twice as fast on a 14×17 patch, Mk3 three times as fast on 17×23, as far as the ground in front is flat. Its card says how much more ground to flatten.

## 2026-11-07 · Ghosts when you need them, stone when you run out
- **No more stray gold boxes.** Building the same machine a third time used to leave a gold outline standing in the world until you pressed B twice or reloaded. That box now only shows in ghost mode, where it belongs.
- **Ghost mode and blueprints now open with the Construction Drones research**, the drones that build ghosts for you. Before that, B just tells you so, and the blueprint list (L) says what it waits for. Worlds that already researched it keep it.
- **The tips now tell you where more stone is**: under the grass and dirt, so dig straight down. Right after you get power, a new tip shows how a quarry digs stone for you.

## 2026-11-07 · A guided first hour
- **The first coal miners are walked through step by step.** Pressing E makes the Production tab and the Coal Miner glow, so you can see what to click. Once the first miner burns, the tips show you how to put a storage box beside it so the coal it digs piles up. Then they ask for another coal miner, this one for iron.
- **The tips point to the map.** The patch they send you to has a flag on the minimap and on the world map (M).
- **Going electric starts with copper.** The tip asks for one more coal miner and points to the nearest copper patch with a floating marker, a flag on the map and its distance and direction.

## 2026-11-06 · Machines that say what they need
- **A machine waiting for something now names only what is missing**, and how many more: "Waiting for 2 Sand" instead of every ingredient. Point at it and it also says where that comes from: dig sand on a beach or set a quarry there, a crusher makes it from slag, quicklime comes from limestone a scanner finds.
- **A machine stuck with a full output says what its product is good for**: a blast furnace full of slag tells you a crusher turns slag into sand.
- **Short of power?** When a machine near you has worked slowly for want of power for a while, a card says how much it gets and that [P] shows what each grid makes and uses. Open it once and the card is gone for good.
- **Researched Ore Crushing?** A tip now shows how to belt your blast furnaces' slag into a crusher for a steady supply of sand.
- Worlds you already play keep quiet: they count the new cards as already learned.

## 2026-11-05 · Gentle ground, quieter water
- **New worlds no longer start you on a mountain.** Whatever the seed, the land around where you start is low and gently rolling; hills and ranges rise again a few hundred blocks out. Worlds you already have keep their ground.
- **The sea and rivers are much quieter**, a soft wash under the wind and birds instead of the loudest thing around, and the surf now swells as you reach the shore rather than filling the land behind it.
- **Ambience starts quieter**: its slider now begins at 15%. If you have moved it yourself, your setting stays.

## 2026-11-05 · A smoother first five minutes
- **New worlds now start you on two coal miners.** The little stopped line by the start smelts the iron for two coal miners, and its end box also holds the stone and coal they need, so you no longer have to dig for stone first.
- **The tips walk you all the way to them**: craft the coal miners, then follow a floating "Coal" marker to the nearest coal patch, set one on it and light it, then an "Iron" marker to the iron patch for the second. The card says how far and which way, and counts down as you walk.
- **No more Miner Mk1 by mistake at the start**: the opening no longer hands you copper, and the tips only suggest the electric miner once you are ready to build power for it.

## 2026-11-05 · A sunnier world
- **The world now looks more like the game's cover picture.** The daytime sky is a deeper blue, the sun has a wider warm glow, and a clear day has a few white clouds drifting over it with crisper edges.
- **Grass, leaves and plants are brighter and greener**, a fresh meadow green instead of the old dark olive. Bark, soil and stone keep their natural colours.
- **Meadows are fuller:** grass tufts are taller and about twice as common on the plains, and there are more flowers. Poppies and daisies have bigger heads.

## 2026-11-01 · Which way am I facing?
- **The coordinates under the minimap now say which way you face.** The little 3D arrow, which could point towards you or away from you, is gone. Instead each of X, Y and Z ends in a "+" or "−": a solid coloured badge on the axis you face most (so "+" on X means you look towards growing X, east), and a faint sign on any other axis you are also partly facing, such as when looking diagonally or up and down.

## 2026-11-01 · Machines that look the part
- **The assembler is now a robot cell you can watch work**: two orange robot arms pick each part off the conveyor and set it on the fixture, a little work cloud puffs up while the hammer pounds, and the finished item rides out of the front. An overhead gantry carries the turning display of what it makes, at the top centre.
- **The arc furnace** is a round, water-cooled furnace with a domed roof, three graphite electrodes on copper arms from a mast at the back, and a glowing roof, slag door and tap spout while it runs.
- **The blast furnace** is a tall tapering stack with a hot-blast stove, a skip bridge climbing to the top and a glowing tap hole.
- **The electrolytic cell** is a long reduction pot with sloped hood covers and a copper anode beam; its bath glows at the seams while it works.
- **The crusher** is a jaw crusher: a hopper on top, a jaw that pounds, and big flywheels driven by a belt from its motor.

## 2026-10-31 · Straight rails, docks anywhere
- **Rails snap straight.** Aim within about 13 degrees of north, south, east or west (or straight on from the last node) and the node goes onto that line, so straight track is the usual result. The first node of a line faces an axis too. Aim wider and the track still bends as before.
- **Docks go anywhere along straight track.** Hold a dock and aim at the ground along north-south or east-west track: it goes down right there and cuts the track in two. It needs 3 blocks of track on each side, no train on it, and ground under both halves.

## 2026-10-31 · Quicker freight lines
- **Lay a dock in line, like a rail.** Place a rail node, then hold a loading or unloading dock and aim along the track: the dock goes down where you aim, joined to the node, and your rails carry on from it. Where the ground is in the way or missing, the blocks to fill or clear are outlined, as for rails.
- **Shift-click with wagons to couple them all at once** (up to six).
- A dock at the end of a line now joins on to new rails; before, joining track to it did nothing.

## 2026-10-31 · Trains you can read
- **Look at a locomotive or wagon to see how full it is**: how many of its slots are used and what it carries, and what the train is doing ("Loading at a dock", "Running to stop 2 of 3"…).
- **Right-click a train to open it.** Each wagon opens like a chest: take goods out or put them in. The panel shows a bar per wagon, what the train is doing, and its stops; take a stop off with ×, or clear them all.
- **Open wagons show their load**: a heap of what they carry, rising as they fill.

## 2026-10-31 · A modern train
- **The locomotive is now a modern diesel**: a long blue hood with an amber band, a cab with a raked windscreen, headlamps, roof fans and two three-axle bogies. Wagons wear the same colours.
- **Wheels turn as the train moves**, and trains **speed up and brake smoothly**, so they glide into a dock and stop with the first wagon right under the chute or over the grate.

## 2026-10-31 · Docks are part of the track
- **A loading or unloading dock is now a piece of track.** Hold one and the rail nodes it fits are outlined: click one on straight north-south or east-west track and the dock takes its place, keeping the track on both sides. Breaking it gives the rail node back.
- **Trains stop right on the dock.** The loading dock is a gantry with a chute that pours the goods into the wagon below; the unloading dock is a shed with a grate between the rails. Belts feed and empty them from the sides.
- **You can see the trade:** goods pour from the chute, or down through the grate, while a train loads or unloads, and the dock's lamp turns green.
- Docks in older worlds keep their place and what they hold; join track to them to use them again.

## 2026-10-31 · A playtester's notes
- **A machine you upgraded is called by its new Mk everywhere**: on the map, when you look at it, in its panel, on the belts that feed it and in Analytics (P), which now lists each Mk on its own row. Before, an upgraded miner still said "Miner Mk1" on the map.
- **A worked-out deposit stays on the map, crossed out in red**, and a miner standing on one shows as a red-crossed square, so a dead outpost is easy to spot. Before, the deposit's mark simply vanished. Deposits your miners stand on are marked even if you never scanned them. A "Worked out" chip hides them.
- **Power statistics per grid**: with two or more separate power grids, the Power tab of Analytics (P) has a button for each, in the colour its poles wear. Pick one to see only that grid: what it makes, from which sources, which machines use it, and whether it runs short.
- **The world map has a key**: open "What the marks mean" beside the filters to see every mark and what it stands for.
- **Belts can bend where you want them to** (Shift+R on a belt): a bent belt takes items in from its left or right instead of its back, so it can start right beside a constructor, assembler or splitter, pick up its output and carry it along the machine, or turn just before a ramp. A belt simply running past a machine still takes nothing from it. With nothing pointed at, Shift+R bends the first belt of the next line you lay. Corners are now drawn curved, and items ride round them.
- **Signs for notes** (Building section: 4 planks, 2 sticks): a board two blocks wide on a wall, or on two posts in the open. Right-click it to write up to four lines and pick the board's and the letters' colours on a colour wheel. Everyone in a co-op world sees what you write.
- **Sort groups your backpack by kind**: buildings first (in build-menu order, each Mk next to its Mk1), then tools, building blocks, ingredients, raw materials and natural blocks. Storage boxes sort the same way. The hotbar still stays as you set it.

## 2026-10-30 · Trains on solid ground
- **Rails lie on the ground now.** A rail node stands on a solid block: aim at a wall or into the air and it drops to the ground below. The track between two nodes may sink a little into a step or lie up to a block over the ground, where a gravel bed fills the gap, and needs two blocks of room above it.
- **Where a track would float, the blocks to fill are outlined amber; where the ground is in the way, the blocks to clear are red**, and the label counts them. Track you already laid stays as it is.

## 2026-10-30 · Rates where you build
- **Every machine says what it takes and makes a minute at full speed**, in its panel and when you look at it, whatever it is doing: "Full speed: takes 40 Iron Ore, makes 40 Iron Ingot a minute". The numbers are the same ones Analytics (P) measures.
- **A belt says how many items it moved** over the last ten seconds and how much of its most that is: "Moves 36 items a minute, 21% of the 171 it can carry". The build menu lists each belt's most too.
- **The item guide says how many machines feed how many**: "3 Smelter to 2 Constructor (Iron Ingot)".

## 2026-10-30 · Blueprints you can recognise
- **Each blueprint in the library (L) now shows a picture of it from above**: machines as their icons on their footprint, belts as tracks with an arrow the way items go.
- **The card lists what the blueprint holds** ("3 Smelter", "12 Conveyor Belt"), marks in red what you carry too little of, and says what is missing to build it all.
- **Blueprints count pieces, not machines**, since belts and poles are copied too.

## 2026-10-30 · Blueprint keys that do what they say
- **Z always marks a corner.** Two presses aimed at blocks make a box, even when a box was already marked for you: pressing Z used to clear that box first, so the second press only marked one corner. Z aimed at the sky clears a box.
- **Leaving ghost mode forgets a half-marked box**, so the next time you press Z it starts fresh instead of finishing an old corner.
- **The label always says what Z, Enter, R and right-click do next**, also right after copying or stamping.

## 2026-10-30 · Machine icons you can tell apart
- **Sixteen machine icons now look like the real thing** instead of a cube: a cooling tower's waisted chimney, a steam turbine's rotor, a pumpjack nodding over its well, a hoist's headframe, a winch with its hook, a robot arm for the constructor, a coiled power cable with its plug, and more.
- **Shift-upgrading a belt line now upgrades its underpasses too**, both ends of each pair, and the label counts them (an underpass takes two kits).
- **An upgrade kit only raises a machine to its own tier.** Holding the button on an underpass with green kits used to spend your other kits and climb all the way to Mk4.
- **Higher tiers share their machine's icon**, so a Constructor Mk3 looks like a constructor too.
- **Some round parts reappear in icons** (gears, motors, servos, satellites): they had gone missing when drawn after a flat part.

## 2026-10-30 · Round pipes and fixes
- **Pipes are round**, with a steel flange at every joint and a hub where they branch. Joined pipes no longer flicker as you move: they used to draw the same surface twice where they met.
- **Copper wire is a round spool** now, with an axle hole and a loose end.
- **The map's filter chips are back in the side panel.** They had piled up over the close button in the top right corner.
- **Choosing an item in a filter now shows at once** which one is picked, and its line updates.

## 2026-10-29 · Show on map
- **Analytics can now show you where your machines are.** In the Machines tab (P), every kind of machine and every one of the slowest machines has a **Show on map** button. It opens the map with each machine of that kind circled: green at full speed, amber when slowed, red when badly held back, a grey dashed circle when it has nothing to do. A strip at the top counts what holds them back, and resting the mouse on a circle says how fast that machine runs, what stops it and where it stands. From a slowest machine, the map centres on that one. Thanks to a playtester for the idea.

## 2026-10-29 · Round things are round
- **Canisters, wafers, silicon, fuel cells, gears and other round things are now real cylinders**, in the world and in their icons, instead of crossed boxes. Canisters look like oil drums with ridges, a wafer is one disc with its chips on top, and silicon is a crystal lying on its side. Round tanks, columns, boilers and the pump's casing on machines, and the steam engine's boiler and wheels, are round too.
- **The long-distance pole is now a lattice transmission tower 2×2 and 4 high**: legs that lean in, cross bracing, two levels of arms with insulators hanging from them, and the wire on its peak. Towers you already built grow to the new height.
## 2026-10-29 · Turning product displays
- **A machine's product now stands on a small plate on top of it** and turns slowly while the machine works, so you can see what it makes from every side, not just the front. Tall machines (the refinery, cracker, centrifuge, chemical plant and others) carry it on top of their tallest tank or column, where it shows from far away. The plate stops turning when the machine stops.
- The smelter's chimney is a little shorter so it doesn't hide the product beside it, and the crusher has a bar across its hopper for its display.

## 2026-10-28 · Bigger icons
- **Every item icon now fills its box.** Tools, parts, canisters, science packs and other small items used to sit tiny in the middle of their slot; each icon is now sized to its own shape, so a pickaxe or a screw is as large as a block and much easier to recognise. Torches and saplings show as their picture instead of a see-through cube.

## 2026-10-28 · See what a machine makes
- **Every machine that makes items now shows its product** on a small light sign: on the roof of smelters, constructors, crushers, assemblers and the other machines up to the chip fab, or on the front of the tall ones. It shows the recipe you chose, or for a smelter, crusher or washer what it made last; an empty sign means no recipe yet. No need to click a machine to know what it makes.
- **The Mk is easy to see:** every machine that comes in tiers wears one pale stud per Mk on its sides, on a band in the Mk's colour (one stud for Mk1 up to five for Mk5). Storage boxes, labs and generators show their Mk for the first time. Poles wear pale rings, underpasses studs on their hood, and a belt run shows its Mk every six blocks.

## 2026-10-26 · Belt ejector
- **Belt icons look like belts.** Belts, belt lifts, underpasses, splitters, filters and the ejector now show their real shape in the hotbar and menus (a flat belt, a caged lift, a belt running into a hood) instead of a cube, so they are easy to tell apart. Belts and underpasses lying on the ground are flat too.
- **New: the Belt Ejector**, unlocked with Underpasses. Put it at the end of a belt, facing the way the belt runs, and it drops what arrives onto the ground in front of it (up to ten items a second; the belt backs up behind it). It needs no power. It looks like a funnel feeding a brass tube, and items fly out of the tube's mouth in a small arc.
- **Items lying on the ground now merge into stacks** when they sit still close together, so a busy ejector (or a long day of mining) leaves a few piles instead of hundreds of single items. Tools never merge.

## 2026-10-26 · Poles on walls
- **A power pole placed against a wall is bolted to it** (a plate and two struts) instead of standing in the air. Aim at the side of a wall block and place the pole in front of it.
- **A pole now needs the ground under it or a wall beside it.** In open air the spot turns red and the card says why; nothing is placed. Poles you already placed stay as they are.
- **"What's new" shows bold text properly** instead of the stray `**` marks.

## 2026-10-26 · Find out how to get anything
- **The build menu's search now finds every item, not only what you craft by hand.** Type "concrete" and it shows up with the items made in machines or found in the world, on a last page.
- **Click one, or any recipe you cannot craft yet, for its page in the new item guide:** every way to get it (by hand, in which machine from what and the research it needs, or where in the world to dig: how deep, in which lands, how to spot it) and what it is used to make. Every item on a page opens its own page, so concrete leads to quicklime, quicklime to limestone, and limestone to where to dig; Back retraces your steps.
- **A missing material on a recipe's card now says where it comes from** ("made in a Smelter", "found in the world").
- **Search results come best first:** what you typed by name leads (Concrete before the Blast Furnace made from it), in one list that fills the page, even if research still locks it. The best match is lit: press Enter to open its page, or the down arrow to step into the results.

## 2026-10-25 · Ask before closing the tab
- **Settings > Saving has a new option, off by default: ask me to export my worlds before the tab closes.** For browsers that delete site data when you quit. Closing the tab then shows your browser's "leave site?" prompt; choose to stay and the game offers to export this world or all worlds as `.ocworld` files. Such a browser also forgets the option, so turn it on again each visit.

## 2026-10-25 · Steadier panels, shorter craft list
- **The storage box screen keeps its size** while you move the mouse over slots: the controls tips along the bottom wrap instead of widening the panel.
- **A long hand-craft queue shows its first three orders** and a "+6 more queued" count instead of covering the screen; the rest run in turn.

## 2026-10-25 · Playtester fixes
- **The selected item's name shows above the hotbar** when you pick a slot or the item in it changes, then fades.
- **Power poles stand two blocks tall**, with their wires hanging from the top, and have a proper icon: a post with a crossarm, wearing its tier's stripe (the long-distance pole shows its lattice tower). Aim at any part of the pole.
- **A placement that cannot happen now says so.** When you are standing where a block or machine would go, the spot turns red, the card reads "step aside", and a low double knock plays (large machines already showed their red cells; now they knock too, and single blocks like smelters tell you as well).
- **Drag a stack out of the inventory window and let go outside it to throw the whole stack.**

## 2026-10-25 · A truer "machine stopped" prompt
- The floating mouse prompt over a stopped machine now shows only when a right-click really helps (feeding, emptying or fuelling something that opens). A miner without power no longer says "right-click": its card tells you to wire it to a pole.

## 2026-10-25 · Doors, roofs and more for houses
- **Wooden and iron doors** you open and close with right-click (crouch to place something against one instead). Stack two for a doorway: they swing together, and an open door can be walked through. A door will not close on you.
- **Roof tiles** in red, slate and green (stone bricks plus a little iron, coal or copper), **thatch**, **plaster**, **timber frame**, **wood floor**, **windows** and **chimney bricks**, all in the build menu's Building section.
- They are whole blocks for now: sloped roofs, stairs and slabs need a different kind of block shape and come later.

## 2026-10-25 · A torch in your hand, and a second hand
- **A torch or lamp in your hand lights the way**: the ground, machines and other players around you brighten in the lamps' warm colour, and your avatar holds it (look at yourself in third person with V). It shines through walls, like a candle through a thin sheet.
- **A left hand.** Press **J** to swap the selected slot with your left hand (the dashed slot beside the hotbar, also in the inventory screen). The torch keeps glowing from there while you work with a tool in your right hand.
- A tool in your left hand breaks the blocks it is made for when your right hand's tool is not: a pickaxe in one and an axe in the other, and each wears down as it is used.

## 2026-10-25 · Flying is for creative worlds
- **The F key flies only in creative worlds.** In a normal world you get off the ground with the jetpack or the hover pack (worn, and the hover pack charged). A world saved in the middle of a flight comes back on foot.

## 2026-10-25 · Coal miners take coal from belts
- A belt that ends at a **Coal Miner** now feeds it coal ore or logs, so one coal line can keep a whole row of them running. It still takes only fuel, and only up to one full stack.

## 2026-10-25 · Take apart what you built by mistake
- **Right-click a recipe in the build menu** to take apart one of that item you hold: you get back about four in five of each material, and some of the lost iron as scrap metal. The recipe's card says exactly what you get.
- Made a Miner when you meant a Coal Miner? Taking it apart gives back enough plates and rods for the Coal Miner.
- Tools cannot be taken apart, nor the few things a machine makes more cheaply than you can by hand.

## 2026-10-25 · Coal miner: a drill before electricity
- A new **Coal Miner** (4 iron plates, 3 iron rods, 8 stone: no copper) drills ore without any power. Right-click it to give it coal ore or logs; it burns them only while it digs.
- It is the bridge: slower than a Mk1 miner (a third of the ore) and wasteful (it keeps 40% of what it draws), and it cannot be upgraded. Put it on coal and it keeps a few coal back to fuel itself.

## 2026-10-24 · Told when a machine stops
- If a machine near you has stood stopped for half a minute, a **Machine stopped** card says why and what to do (no power, nothing to work on, output full, out of fuel, no water, no ore, or overheated), and a **Check** sign hangs over the machine.
- Each reason is explained **once**: when the machine works again, or when you press **H** on the card, that reason is counted as learned in that world and never shown again. A full machine just waiting is normal in a big base, so it is never nagged about twice.
- There is a quiet minute after each card. The opening's own furnace is left out, and worlds you saved earlier show none of these cards.

## 2026-10-24 · The first tips stay done
- The opening tips ("put the belt back", "turn it", "take the ingots") no longer come back when you later take those belts away to use somewhere else. Once you have mended the line, they are done for good in that world.
- The same goes for the numbered tips: once a tip is done, removing a machine or belt to reuse it never brings it, or an earlier one, back. In a shared game the world remembers the furthest anyone got.
- Worlds you saved earlier load as before; if you had already taken the opening's belts away, those tips stay away. The numbered tips start counting from what you have built when you next load.

## 2026-10-24 · The minimap always comes back
- Hiding the minimap with **N** now lasts only until you start a game or reload; it no longer stays hidden in every world you open afterwards. If anything else ever hides the map while it should be showing, it is put back straight away.

## 2026-10-24 · Point at an item on a belt

- Aim at an item riding a belt and the box names it, with an outline round that one item. Below the name it says **how long the item has been on belts**, **which machine put it there** (a miner, a quarry, a storage box or a machine that made it) and **where that is** from the belt you are looking at, in blocks east or west, south or north, up or down. For a machine's product it also says what the machine makes it from.
- Press **I** to pick that item up into your pack. The readout shows the key whenever you are aiming at an item; if your pack is full the item stays on the belt.
- **Click an item to keep it selected**, which makes a moving item easy to read: its box stays up (with an amber outline) and follows the item along the belts, even when you look away. Click another item to select that one, or click anywhere else to let go. A selected item you are within reach of can still be picked up with **I**; out of reach it says so. The box tells you if the item has been picked up or taken into a machine.
- An item that has waited a long time at the end of a line tells you the line is backed up. A splitter or filter keeps an item's story; a machine that takes it in and makes something new starts a new one.
- Worlds you saved before this update load as before; the items already on their belts say their origin is unknown, but still count their time on belts from now on.

## 2026-10-22 · A sickle to clear the plants

- New **sickle** (two iron ingots and two sticks). Hold it and right-click the ground to cut the grass, flowers, ferns, reeds, dry brush, lichen and ore-hint plants of a 3 by 3 patch; hold the button to sweep across a meadow. A green outline shows the patch before you cut.
- Cut plants leave nothing behind and do not grow back, so a cleared spot stays clear, even if you dig the ground away and put a new floor there. Trees, leaves and logs are not touched: chop those as before.
- In a shared game everyone sees the same cleared ground, and a world you saved keeps it. Worlds you already have load as before.

## 2026-10-22 · A telescope for your pins

- New **telescope** (a few glass lenses, iron plates and rods). Hold it and right-click to look through it: the view zooms in gently, the wheel changes the zoom, and left-click drops a pin on the ground you are looking at (an empty note, ready to name on the map).
- While you look through it, every pin you have is a tall coloured column of light, even through fog and from thousands of blocks away. Lower the telescope and they are gone.

## 2026-10-22 · Hover the map, filter the map

- Rest the mouse on anything on the map or the minimap and a small box tells you what it is: the ore and kind of a deposit you know of (never how much is left), a machine, a town and whether it is growing, short of upkeep or dormant, a terraforming site, a satellite's cover, or your pin's kind and note. On the minimap it works while the cursor is free, in a menu or a panel.
- New "Show on the map" chips beside the world map hide or show machines, towns, sites, satellite cover, each ore and each kind of pin. They apply to the minimap too, the pin list follows them, and they are remembered.

## 2026-10-20 · Pod channels you can name

- Right-click a pod launcher or a landing pad to pick its channel from six colours. A pod goes to the nearest pad on the same colour, whichever way either one faces. The map shows each in its colour, and so does the mark on the machine.
- Worlds you already have keep their routes: the four directions become blue, orange, pink and green.

## 2026-10-18 · Items you can hold

- About 70 items that were a box with a picture on each side are now real 3D models, on the ground, on belts, in your hand and in the inventory: canisters are painted drums, drones have arms and rotors, packs have straps and pockets, the locomotive and wagon are small copies of the real trains, satellites spread their solar wings, and heaps of crushed ore are heaps.
- Plastic is clean white sheets instead of something that looked like styrofoam.

## 2026-10-18 · A new look, and quieter water

- Every block, machine and item is repainted in hand-made 128 × 128 art: glowing windows, lamps and belts, granite with real crystals and mica, rock stains that look like stained ground. Add ?art=off to the address to see the old look.
- Stone, dirt, sand, grass and rock no longer show a repeating grid on large floors and walls: each block's pattern is turned its own way.
- Rivers and the sea are much quieter, and the sound of water together never passes a low limit, so walking along a river no longer hisses over everything else.
- Water has a smooth surface now: a spreading flow thins out in even steps and slopes down to a thin film instead of stepping in three coarse levels, and the gaps where the sides of water were missing at the edge of lakes are gone.
- You can tell still, flowing and falling water apart: still water is calm and glassy, a flow streaks along the way it runs, rapids churn with white foam, and a waterfall pours down in pale streaks. Thin water is clearer, so the ground shows through the end of a flow.

## 2026-10-17 · Sharper plants, a command line, livelier rain

- New research, Architecture (after Masonry and Assembly): 14 blocks for building something that looks good, made in machines. Assemblers tint concrete red, green, black, white or yellow with a pinch of iron ore, copper ore, coal, quicklime or sulfur; smelters fire basalt, granite, sandstone and slag into tiles and bricks; assemblers make framed glass, metal panels, catwalks, railings you walk through, and panel lights.
- Grasses, flowers, ferns, reeds, saplings and the plants that mark ore are drawn in four times the detail: single blades, petals and leaves.
- Press / (or the backquote key) for a command line: weather rain, weather snow 0.5, weather auto, time noon, time dusk, tp 0 100 0, give iron ingot 20, and help for the rest. Press Enter on an empty line to go back to playing. Time and teleport are for worlds of your own.
- In the "By place" music mode the quiet between pieces is now 10 to 30 seconds instead of 2 to 5 minutes.
- The rain no longer sounds like a loop: it gusts and eases, and single drops land at random, higher in the open and duller under a roof.

## 2026-10-17 · Rain and snow

- Rain and snow now fall. Rain streaks down and darkens the ground, and you hear it patter; in snow the flakes drift and snow settles on the ground in patches. Nothing falls indoors, under a roof or in a cave, and the rain on a roof sounds muffled. Birds and crickets go quiet in the rain.
- Settings > Sky has a new switch: Rain and snow (Off, Low or Full). It needs Weather on.

## 2026-10-17 · Clouds and weather

- The sky has weather now: clear most of the time, then clouds roll in, the day turns gloomy and dim, and rain or snow is on its way. It is the same for everyone in a shared game, and it follows the seasons: highlands and cold winters bring snow, deserts stay dry. Stars go out behind the clouds.
- Dusk and dawn glow red and orange, and the clouds catch the colour.
- Settings > Sky has new switches: Weather (Off, Low or Full) and Red dusk and dawn. With both off the sky looks exactly as before. Rain and snow you can see and hear come next.

## 2026-10-17 · The real night sky

- The night sky is now the real one: about 9,000 true stars, the band of the Milky Way with its dark dust lanes, and a moon that goes through its phases (a full moon every eight days). The stars drift through the seasons, so each stretch of nights shows different constellations. Look up from a hilltop.
- Settings has a new Sky section: pick Classic (the old sky), Stars, or Stars and Milky Way, draw faint lines for the constellations, and switch the twinkling off.

## 2026-10-17 · A quieter world

- Wind, water and surf no longer pile up into a roar: the ambient sounds are quieter and share a ceiling, so wind on a hilltop above a river is no louder than the wind alone. Running water now fades out much sooner as you walk away from it, and the sea is heard only near the shore. Crickets and birds call a little less often.

## 2026-10-17 · A door of rings

- Some of the far ruins hide a sealed vault at the foot of their shaft: a heavy iron door you cannot break, with six rings to turn. Right-click it. The far logbooks hint at how the rings work. Behind it waits a small store of parts. New worlds only.

## 2026-10-17 · Ruins of the last factory

- New worlds hold ruins: a cracked concrete slab with rusted machines, girder poles, a broken run of plating where a belt once ran, and a collapsed shaft that drops about ten blocks into a chamber of spent rock. The first one lies 150 to 300 blocks from where you start, and roughly one more in every 500 by 500 blocks of land. Break the rusted blocks to salvage scrap metal (machines may hold a circuit too); a smelter melts three scrap into an iron ingot. Worlds you already have keep their ground.
- Every ruin has a logbook on its slab (a green book you cannot break). Right-click to read it: a page points you to the nearest ground that holds an ore, with a button that pins it on your map, or gives a recipe tip; the far ruins also tell the story of the people who built them.

## 2026-10-17 · Music for every place

- The music now follows where you are. Night, caves, deserts and highlands each have a piece of their own, composed for them (Lantern Hours, Deep Seam, Salt Road, High Pasture); the two Open Ground pieces play by day and at the coast. A piece plays now and then with quiet minutes between, and the music waits until you have stayed somewhere for a few seconds before it changes, so a walk along a shore never makes it jump. On the Sound page you can pick By place (the default), Always calm or Always adventurous.

## 2026-10-17 · The world has a sound

- The world now has sounds of its own, with their own volume slider and mute button on the Sound page (Ambience). Wind picks up as you climb and in the open, and blows dry over deserts and basalt fields; the sea has surf and rivers rush; caves have a low hum and dripping water; birds sing by day near trees and crickets chirp at night. Working machines nearby quiet it all.

## 2026-10-16 · A better first minute

- Plants now show what lies below. Over rusty soil grow rust-orange blooms (iron), over dark soil dark shrubs (coal), over green soil tall teal bells (copper) and over pale soil pale stars (limestone and quartz). The ore guide says so too; point at the soil under one to see how deep the ore is.
- New worlds have forests that differ by place: birches among the oaks on the plains, low broad trees in the lowlands, dark pines on the highlands, cacti in the deserts and bare dead trees on the basalt fields. Birch and pine leaves leave their own saplings, which grow into their own trees. Worlds you already have keep their trees.
- The ground now has plants. Meadows grow grass tufts and clusters of daisies, poppies and bluebells; lowlands are full of ferns; highlands have tufts and bluebells, and lichen on the granite; deserts have dry brush on the sand; basalt fields have lichen and dry brush; reeds stand wherever the bank meets water. They are only for looking at: you walk through them, nothing drops, and they follow the ground when you dig or build. In worlds made before biomes existed there are none.
- New worlds have more natural water: rivers wind through the land, and where the ground drops they spill down as rapids and small waterfalls instead of standing behind dams. Lakes, ponds and the stained soil over ore have irregular shapes instead of circles. Worlds you already have keep the rivers they were made with.
- New research on blue science, Settlements: found your own towns with a town depot. Where you place it decides the town: a harbour on a sea shore, a river town on a river or lake bank, a highland workshop in the granite highlands, a basalt forge in the basalt fields. Towns stand at least 300 blocks apart and away from the spawn plains; while you hold a depot, its outline turns green or red and the label says which town it would found or why none fits.
- Towns grow: each asks for an order of goods (planks, stone bricks and glass first; concrete, steel, lamps, then plastic, circuits and processors later), and a full order builds its next stage, from camp to city. A grown town uses up some of its kind's goods every minute (a harbour planks and glass, a river town stone bricks and lamps, a highland workshop gears and steel plates, a basalt forge coal and quicklime); without them it stalls and its order waits until they arrive. The depot only takes what its town wants, and looking at it shows the order, the upkeep and whether the town is supplied. What towns give back comes in a later update.
- Towns now build themselves: each stage adds a few buildings round the depot, built block by block by the town's own drones from what you delivered. They stand on foundations (on stilts over shallow water), skip steep ground and never touch your own blocks. Each kind builds in its own materials; forges and workshops smoke from every chimney, and windows light up at night. Break a town block and its drones put it back (it drops nothing: it's the town's), unless you fill the gap with something of your own; break a depot and its town falls asleep, keeping everything, until you put a depot back on its marked spot.
- Towns now give back while supplied. A basalt forge takes iron and copper ore and sends out half again the plates and ingots a smelter would; a highland workshop makes hauler packs, jetpacks and gloves half price to craft anywhere and sends worn tools back whole; a river town doubles the reach of drone ports within 128 blocks. A town's goods come out of its depot's front side (onto a belt, or take them by hand); the other three sides take goods in. A stalled town pauses its gift until its upkeep is back.
- Right-click a town depot to see its town: its stage, the open order with a bar for each good, how many minutes of each upkeep good it holds, and its perk. "Take output" takes only what the town gives, never its store. A message tells you when a town stalls (and what it is short of) and when it is supplied again, wherever you are.
- Towns show on the minimap and the map as a little house in their kind's colour, ringed red while stalled and faded while asleep. While you hold a town depot, the map shades the explored ground each kind of town fits, with a legend. Three new tips, once you research Settlements, walk you through founding a town, feeding it and supplying it from far.
- Harbours now take on contract work. Right-click a harbour's depot and pick a product your machines have made (from at least two raw materials, never bauxite or uranium): the harbour takes three times its raw materials, as ore, stone, sand and logs, and sends the product out of its front. It works at the pace of its upkeep, faster as it grows; harbours offer only products your machines make from now on.
- Building the same machine a third time close by now offers a shortcut: a tip shows how to copy a working group as a blueprint and stamp it again, with a box already marked around your previous copy (press B, then Enter).
- Some labels showed garbled characters instead of a dot or a times sign (the blueprint label, the quarry and a few research texts); fixed.
- Placing a long-distance pole now shows whether it will connect before you build it: the outline turns green or red, a wire runs to the pole it will join, the label says how far it is and how many blocks of reach you have left, a light pillar marks the far tower even through the haze, and you hear a soft blip when you step past the edge of its reach. While you hold one, the minimap and the map ring every long-distance pole's reach.
- A new world starts in front of a small production line that has stopped: one belt came loose. Put it back, turn it the right way with R, and the line runs again; its last load of ore becomes the ingots for your first miner. Floating key prompts show what to press where.
- Tips are bigger and easier to skim: a title, the important words highlighted and keys drawn as keys.
- The tip for placing your first miner now also says where to look for ore.
- Mining ore by hand now shows what you kept and how much was lost with each block, and after a few blocks a warning sums it up and points you to a miner.
- A machine's panel now opens next to your inventory: click a held stack into a slot, Shift-click a stack to put it in, click a slot to take it.
- New tips for the space age: building a launch site, what each kind of satellite does, and sending drop pods.
- Rockets roar as they lift off (you hear them from far away) and a toast says when a satellite is in orbit.
- Drop pods now rise out of their launcher, thud down on their pad in a cloud of dust, and each has its own sound.
- On the maps, pod launchers and landing pads show an arrow for their channel, and launch sites show as a rocket.
- Fixed: the research, analytics, map, blueprint and site screens lost their window frame and showed up broken.
- The launch site's recipe list names each rocket by the satellite it sends up (it used to show only the empty canisters).
- The inventory's long line of instructions is gone: a bar along the bottom now shows just the clicks that work on the slot under your pointer.
- Long recipe lists (the Upgrader's) scroll inside their own box instead of stretching the whole panel.

## 2026-10-15 · Hover pack charging from far away

- A long-distance pole charges your hover pack from up to 32 blocks away, so a tower can keep a whole base topped up. Ordinary poles still need you within 6 blocks.
- The hover pack now makes a power-up sound when it starts charging and a power-down sound when the connection drops (you walked out of range, or the pole was removed). They are in the sound designer as Power up and Power down.

## 2026-10-15 · Automating buildings and the Upgrader

- Assemblers now build power poles, long-distance poles, solar panels, accumulators, lamps, storage boxes, underpasses and rails, so a base can build its own parts. Constructors saw logs into planks and planks into sticks.
- The long-distance pole now costs 12 steel beams, 16 aluminium plates and 60 copper wire, and the solar panel 6 silicon, 2 glass and 6 copper wire, so an assembler can hold everything.
- "Choose what it makes" in constructors, assemblers and other machines is redesigned: each recipe is a card with the product and how many a batch makes, the batch time, and an icon chip for every ingredient with its count (byproducts show as "Also gives"). Recipes you cannot use yet sink to the bottom and say what to research, and long lists have a search box.
- New building, the Upgrader (researched with Assembly): belts bring in a Mk1 item and the kits of each step, you choose the tier, and it makes it in one machine, using the kits up. A Mk4 pole is a pole and a green, a blue and a violet kit.

## 2026-10-15 · A research map

- The research screen is a map you can drag and zoom with the wheel: no more scrolling in two directions. It opens on what you are researching now.
- The tree is split into eras by the science packs they need (Red, Green, Blue, Violet, Gold), each with how many of its techs are done. Click an era at the top to fly there.
- Zoomed out you see names, then only coloured tiles for the whole tree at once. A small map in the corner shows where you are; click or drag it to move.
- Search (press /) finds techs by name or by what they unlock, such as "steel". Enter jumps to the next match.
- Each tech shows icons of what it unlocks and how many units it costs; Where I am and Fit all buttons bring you back.

## 2026-10-15 · Drop pods

- New research, Drop Pods (needs Rocketry and Orbital Comms): ship cargo through the sky. An assembler builds drop pods (a light frame, a fuel tank and 10 circuits each).
- The Pod Launcher (3×3×3, 500 kW) takes cargo from belts and a drop pod. Under a comms satellite it loads for 15 seconds, then sends up to 6 stacks. 20 seconds later the pod comes down on a Landing Pad (3×3, no power), which belts empty. Watch it fall.
- A launcher and a pad pair up by the way they face (four channels, shown in their readouts); a pod goes to the nearest pad on its channel that a comms satellite covers. If the pad is full the rest waits in the sky.

## 2026-10-14 · Long-distance power

- New research, Long-Distance Power: the long-distance pole, a lattice tower 2×2 and 3 high, links to other long-distance poles up to 160 blocks away (an ordinary pole only 16), to carry power out to far ore mines and oil wells. It powers machines within 10 blocks, takes 6 connections, and wires like any pole.
- Esc on the pause menu now plays on (if your browser won't give the mouse back at once, click the game).

## 2026-10-14 · Science from orbit

- New research, Orbital Science: an assembler builds science satellites, and the new Ground Station (a 3×3 dish you hang on a power pole and a fibre node) downlinks their data as compute.
- Each science satellite over a ground station gives its data grid 40 TF, up to 100 TF, with no datacenter. The station uses 150 kW. The satellite flies on, so build a constellation.
- A science satellite's circle on the maps is pale blue.

## 2026-10-14 · Power from orbit

- New research, Orbital Power: an assembler builds power satellites, and the new Rectenna (a flat 5×5 field you hang on a power pole) turns their beam into electricity.
- Each power satellite over a rectenna gives it 200 kW, up to 1 MW, day and night with no fuel. The satellite flies on, so a few of them and some accumulators keep a grid steady.
- Orbital power has its own colour on the electricity graph, and a satellite's circle on the maps is pink.

## 2026-10-14 · Comms satellites

- New research, Orbital Comms: an assembler builds comms satellites and the launch site sends them up. Each one covers a circle 1024 blocks wide (drawn in blue on the maps).
- Under a comms satellite, all fibre nodes join into one data grid however far apart they are, so a datacenter can serve labs on the other side of the map.
- A drone port under one reaches four times as far, and its cargo drones fly twice as far. The cover moves on with the satellite, so a dozen up keep it steady.

## 2026-10-14 · Survey satellites show the ground

- A survey satellite now maps what is under it: every iron, coal, copper and other vein or lode inside its circle appears on the minimap and the world map as it passes, and stays there. The circle itself is drawn as a faint gold disc.
- The AI survey stops guessing where a satellite has already found the ore.

## 2026-10-14 · A clearer build list

- The Hover Pack now goes in the Flight pack equipment slot, the same slot as the Jetpack, so you wear one or the other. Carrying it in your backpack no longer does anything.
- The build list has a tab for each category (new: Computing and Space), every Mk of a building sits next to each other, and Diesel Generator and the other power buildings are under Power.
- A bright button at the top of each page tells you what the next page holds, so it is hard to miss that the list continues.
- Hovering a building shows its size, electricity use, fuel and power produced in separate fields, before the description.

## 2026-10-14 · Machine inputs and quiet tabs

- The music now fades out when you switch to another tab or window, and comes back when you return. Two new options on the Sound page let you turn this off for the music, or turn it on for sound effects too.
- A machine now takes at most one stack of each input item, so a belt full of one item can no longer fill the machine and keep the others out.
- Click any filled slot in a machine's panel, inputs and fuel included, to take its items back into your inventory.
- Poles, belts, splitters, pipes and the like are now only hit where you actually see them, not across their whole block, so you can mine the block behind a pole without taking the pole. The highlight outline hugs the model too.

## 2026-10-13 · Coordinates under the minimap

- Your position (X, Y, Z) now shows under the minimap: X in red, Y (height) in green, Z in blue.
- A small 3D gizmo next to it shows the same three colours as axes: red points east, green up, blue south, just like the map. A white arrow shows which way you are looking, including up and down.
- N hides or shows the minimap and this readout together.

## 2026-10-13 · Gears and power lines

- Gears look like gears now: a toothed cog with a hub, in your backpack, on the ground and as the winding wheel on top of a miner (which turns while it works).
- Miners look like drill rigs now: a motor housing with a fan and status lamp on top of a cage with a screw auger inside. While it works the auger turns and plunges, the fan spins and the housing shivers. Miner icons show the same rig in their tier colour.
- Power lines between poles are one smooth, sagging string, even between poles at very different heights, instead of a chain of short pieces.

## 2026-10-12 · Background music

- The game has music now: two versions of one daytime piece. Adventurous is a full orchestra with a fanfare; Ambient is soft and slow, for building.
- There is a new Sound page in the menu with separate volume sliders and mute buttons for sound effects and for music, and a choice between the two tracks. Switching fades smoothly from one to the other.
- K still mutes or unmutes everything.

## 2026-10-12 · A proper analytics screen

- Analytics (P) is now a hub with four tabs: Overview (what needs attention), Power, Materials and Machines. Press 1 to 4 to switch.
- Power shows where the electricity comes from (generators, steam, solar, water wheels...) and which machines use it.
- Materials has groups (raw materials, ingots, parts, electronics...), a search box, and shows what is made and what is used up separately, with a balance. Click an item to draw its line, hover it to make it stand out.
- Machines shows what holds each kind of machine back and lists the slowest ones with where they are.

## 2026-10-11 · A tidier inventory

- The build menu and the backpack are paged now, so nothing scrolls: every category (logistics, power and so on) starts a new page, and a page ends when no more recipes fit. Flip pages with the numbered buttons or the mouse wheel.
- The equipment and the hotbar always stay in view; a bigger hauler pack just adds backpack pages. A storage box now opens beside your inventory.
- Searching knows related words: water finds pumps, pipes and boilers; belt finds splitters and filters; power finds generators and poles.
- Ctrl-click a slot takes one item onto your cursor (again for the next one), and Ctrl-right-click puts one down, so you can build or split a stack a single item at a time.
- Belt Mk3 and Mk4 now look like Mk1 and Mk2 in menus.

## 2026-10-11 · Rockets

- New tech Rocketry (after Electrolysis and Accelerators): build light frames, rocket engines, fuel tanks and avionics in assemblers, and mix rocket fuel in the chemical plant from hydrogen and oxygen.
- The launch site is a big 7×7 pad with a gantry. Feed it 4 frames, 2 engines, 2 tanks, an avionics, 8 fuel canisters and a satellite and it builds a rocket in a minute, then launches the satellite into orbit. The empty canisters come back out.
- Survey satellites (built in an assembler from light frames, solar panels and AI accelerators) circle the sky: look up and you see them as small gold lights, and the launch site says how many are up and how many are over it.
- A satellite does nothing for you yet: what each kind gives comes next.

## 2026-10-11 · Fabricator Gloves

- Research Fabricator Gloves (after Handcrafting III and Gold Science) and craft them: worn in the new Gloves slot of the inventory screen, they make crafting by hand another 50% faster, on top of Handcrafting.
- Old saves keep working; their characters get an empty Gloves slot.

## 2026-10-10 · Better light, new machine looks and smoke

- Sunlight and moonlight now light the sides of blocks that face them, so the world has more depth.
- Water glints in the sun.
- Lamps, machine status lights and laser beams glow brightly at night.
- A working jetpack shows its flames.
- Many machines have new models that show what they do: round tanks and columns for the oil and chemistry machines, a domed reactor, a lying boiler drum, a tube cascade for the centrifuge, a round silo, a winding wheel on the miner, a hopper and jaws on the crusher, and distinct tops for the AI lab, optimizer and swarm hub.
- Loading docks now have a raised hopper and unloading docks a sunken grate, and the two laser receivers look different.
- The locomotive is now a green steam engine with big driving wheels, and wagons have ribs, a dark hold and bogies.
- Furnaces, boilers, coal and diesel generators, the refinery and the cracker puff smoke while they work, and a moving locomotive smokes too.

## 2026-10-10 · A new front door

- The menu is now a launcher: a big Play button with your world beside it, and one page at a time for your
  worlds, playing together, settings, controls and these notes.
- First time here? The home page walks you through your first minutes.
- Settings show live on the game while you change them.
- A link to the game's source code on GitHub, where you can also report a problem.

## 2026-10-10 · Quicker hands

- Research Handcrafting I, II and III: each makes crafting by hand 25% faster.
- The inventory screen is wider and no longer scrolls sideways.
- Phones and tablets get a notice instead of the game, which needs a keyboard and mouse.

## 2026-10-09 · Lasers, swarms and smarter tools

- Laser mirrors turn a beam round corners, and a Data Receiver sends compute down a beam.
- The swarm hub makes nearby drone ports fly half again as many drones.
- Auto-routing: drag a belt line onto a machine and it finds its own way there.
- AI survey: faint rings on the maps guess where ore lies from the stained soil you have seen.
- The jetpack has its own equipment slot, and you can choose which deposit the scanner points to.
- Research can be queued, underpasses are crafted in pairs, and hauler packs go up to 99 slots.

## 2026-10-08 · The age of compute

- Chip fab, wafers and AI accelerators.
- Fibre nodes form a data grid; AI datacenters fill it with compute and need cooling towers.
- AI labs research endless bonus techs: mining productivity, machine speed and drone speed.
- The optimizer speeds up every machine near it.
- Laser links carry power across up to 128 blocks of open air.
- The recycler takes items you no longer need and pays recycling coins for them.
