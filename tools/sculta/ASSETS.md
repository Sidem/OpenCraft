# Sculta redesign checklist

Every 3D asset the game draws, grouped in the order of `docs/SCULTA_PLAN.md`. `npm run art:status` counts the boxes;
`npm run art:status -- --probe` also asks the engine for every model it draws and fails if one is missing here.

Tick an asset only when all four hold:
1. Every tier's in-world model comes from a Sculta recipe (`tools/sculta`), animated parts included.
2. Its inventory icon and its held, dropped and belt-riding model come from the same recipe (needs SCULTA-ICONS).
3. It was reviewed in the gallery at play distance, idle and working, in all four rotations.
4. It fits its triangle budget (needs SCULTA-DRAW) and `npm run art:check` passes.

"pilot" marks a placed model already built in Sculta (2026-12-17) whose icon and held model are still the old boxes.

## 0 · Foundation (pipeline work, see the plan)

- [x] SCULTA-REG: data-driven asset registry (no Rust per asset, any tier count)
- [x] SCULTA-BIN: binary mesh pack loaded with the art, mesh ids up to 1023
- [ ] SCULTA-MAT: material slots (brand palette, tier colours, glow) instead of baked colours
- [ ] SCULTA-ANIM: animated parts and anchors as recipe data
- [ ] SCULTA-DRAW: renderer scaling, ghosts, LOD and triangle budgets, measured
- [ ] SCULTA-ICONS: icons and held, dropped and belt items from the same meshes
- [ ] SCULTA-REVIEW: general gallery, contact sheets, incremental build
- [ ] Retrofit the three pilots (Smelter, Assembler, Research Center) onto the foundation

## 1 · Belts and the starter line

- [ ] Conveyor Belt (Mk1), Belt Mk2, Belt Mk3, Belt Mk4 · `factory/belt_model.rs` · budget-critical: about 4,600 belt cells in the bench save
- [ ] Belt Ramp Up and Belt Ramp Down · `factory/belt_shape.rs`
- [ ] Belt Lift Mk1–Mk4
- [ ] Underpass Mk1–Mk4 (with Underpass Exit)
- [ ] Splitter · `factory/router_model.rs`
- [ ] Merger
- [ ] Filter
- [ ] Belt Ejector
- [ ] Power Belt Mk1–Mk4
- [ ] Burner Miner
- [ ] Miner Mk1–Mk5 · `factory/miner_model.rs`
- [ ] Storage Box Mk1–Mk5
- [ ] Power Pole Mk1–Mk4 · `factory/pole.rs`
- [ ] Power Cable
- [ ] Coal Generator Mk1–Mk2
- [ ] Research Lab Mk1–Mk4
- [ ] Smelter Mk1–Mk5 · pilot
- [ ] Constructor Mk1–Mk5 · `process/press_view.rs`
- [ ] Assembler Mk1–Mk5 · pilot
- [ ] Torch (wall torch and held)
- [ ] Sign
- [ ] Camp Stove
- [ ] Bed

## 2 · Early industry, water and power

- [ ] Blast Furnace Mk1–Mk5
- [ ] Crusher
- [ ] Ore Washer
- [ ] Boiler · `process/steam_view.rs`
- [ ] Steam Turbine
- [ ] Pump Mk1–Mk3 · `factory/pipe_model.rs`
- [ ] Pipe
- [ ] Outlet
- [ ] Water Wheel · `process/hydro/view.rs`
- [ ] Hoist Winch
- [ ] Quarry Mk1–Mk3 · `factory/quarry/model.rs`
- [ ] Forester Mk1–Mk3
- [ ] Silo
- [ ] Solar Panel
- [ ] Accumulator
- [ ] Power Breaker
- [ ] Long-Distance Pole · `factory/pole_tower.rs`
- [ ] Sensor · `factory/sensor/view.rs`
- [ ] Logic Bench
- [ ] Drone Port Mk1–Mk5
- [ ] Upgrader
- [ ] Recycler
- [ ] Glass Kiln
- [ ] Weather Station
- [ ] Seismic Thumper Mk1–Mk3
- [ ] Site Grader
- [ ] Street Lamp · `street/model.rs`

## 3 · Farming, towns and rail

- [ ] Mill
- [ ] Grain Silo
- [ ] Farm Depot
- [ ] Sprinkler
- [ ] Grow Light
- [ ] Greenhouse Heater
- [ ] Pasture Gate
- [ ] Dairy
- [ ] Abattoir
- [ ] Fish House
- [ ] Fishing Platform
- [ ] Town Depot
- [ ] Loading Dock and Unloading Dock
- [ ] Rail
- [ ] Rail Signal

## 4 · Oil, gas, chemistry and heavy power

- [ ] Pumpjack Mk1–Mk2 · `process/pump/view.rs`
- [ ] Refinery
- [ ] Cracker
- [ ] Chemical Plant
- [ ] Diesel Generator
- [ ] Electrolyser
- [ ] Electrolytic Cell
- [ ] Centrifuge
- [ ] Gas Well
- [ ] Wellhead Separator
- [ ] Gas Plant
- [ ] Gas Turbine
- [ ] Steam Reformer
- [ ] Arc Furnace
- [ ] Nuclear Reactor
- [ ] Cooling Tower

## 5 · Computing, lasers and space

- [ ] Research Center Mk1–Mk5 · pilot
- [ ] Chip Fab
- [ ] Datacenter
- [ ] AI Lab
- [ ] Optimizer
- [ ] Fibre Node
- [ ] Laser Emitter
- [ ] Laser Receiver
- [ ] Laser Mirror
- [ ] Data Receiver
- [ ] Swarm Hub
- [ ] Launch Site
- [ ] Rectenna
- [ ] Ground Station
- [ ] Pod Launcher
- [ ] Landing Pad
- [ ] Elevator Anchor

## 6 · Vehicles and flying machines

- [ ] Locomotive · `factory/trains/model.rs`
- [ ] Wagon
- [ ] Drone (construction drone, in flight and as item) · `drone_view.rs`
- [ ] Cargo Drone
- [ ] Personal Drone · `companion_view.rs`
- [ ] Pallet Jack · `lifters/model.rs`
- [ ] Electric Forklift
- [ ] Rocket in flight and Drop Pod · `orbit_fx.rs`

## 7 · Parts and materials (items)

- [ ] Iron Ingot
- [ ] Copper Ingot
- [ ] Steel Ingot
- [ ] Aluminium Ingot
- [ ] Iron Plate
- [ ] Steel Plate
- [ ] Aluminium Plate
- [ ] Iron Rod
- [ ] Steel Beam
- [ ] Screws
- [ ] Copper Wire
- [ ] Gear
- [ ] Stick
- [ ] Scrap Metal
- [ ] Silicon
- [ ] Wafer
- [ ] Plastic
- [ ] Sulfur
- [ ] Quicklime
- [ ] Charcoal
- [ ] Wood Ash
- [ ] Ore heaps, one mesh: Crushed Iron, Crushed Copper, Crushed Bauxite, Washed Iron, Washed Copper, Washed Bauxite
- [ ] Science packs, one mesh: White Science Pack, Green Science Pack, Blue Science Pack, Purple Science Pack, Gold Science Pack
- [ ] Upgrade kits, one mesh: Green Kit, Blue Kit, Purple Kit, Gold Kit
- [ ] Motor
- [ ] Circuit
- [ ] Processor
- [ ] Servo
- [ ] Actuator
- [ ] Battery
- [ ] Fuel Cell
- [ ] Drone Cell
- [ ] Guidance Module
- [ ] AI Accelerator
- [ ] Barrels, one mesh: Empty Barrel, Crude Oil Barrel, Naphtha Barrel, Diesel Barrel, Heavy Oil Barrel, Acid Barrel, Lubricant Barrel, Hydrogen Barrel, Oxygen Barrel, Pure Water Barrel, Rocket Fuel Barrel, Raw Gas Barrel, Methane Barrel, Ethane Barrel, LPG Barrel, Ethylene Barrel, Lye Barrel
- [ ] Pigments, one mesh: Red Pigment, Green Pigment, Black Pigment, White Pigment, Yellow Pigment, Blue Pigment, Orange Pigment, Purple Pigment, Cyan Pigment, Lime Pigment, Pink Pigment, Sky Pigment, Grey Pigment, Brown Pigment, Maroon Pigment, Navy Pigment
- [ ] Light Frame
- [ ] Rocket Engine
- [ ] Fuel Tank
- [ ] Avionics
- [ ] Survey Satellite
- [ ] Comms Satellite
- [ ] Power Satellite
- [ ] Science Satellite

## 8 · Food and farm goods (items)

- [ ] Wheat
- [ ] Soybeans
- [ ] Potatoes
- [ ] Straw
- [ ] Flour
- [ ] Bran
- [ ] Vegetable Oil
- [ ] Vegetable Protein
- [ ] Milk
- [ ] Eggs
- [ ] Wool
- [ ] Manure
- [ ] Bone Meal
- [ ] Cheese
- [ ] Butter
- [ ] Whey
- [ ] Beef
- [ ] Mutton
- [ ] Pork
- [ ] Chicken
- [ ] Animal Fat
- [ ] White Fish
- [ ] Oily Fish
- [ ] Fish Fillet
- [ ] Fish Oil
- [ ] Fishmeal
- [ ] Cherries
- [ ] Coconut
- [ ] Packed Meal
- [ ] Hearty Meal
- [ ] Animal crates, one mesh with an animal per kind: Cattle Crate, Sheep Crate, Pig Crate, Chicken Crate
- [ ] Breeding pairs, sharing the crate: Cattle Breeding Pair, Sheep Breeding Pair, Pig Breeding Pair, Chicken Breeding Pair

## 9 · Tools and gear (items, worn and held)

- [ ] Scanner and Scanner Mk2
- [ ] Core Drill
- [ ] Planner
- [ ] Telescope
- [ ] Bladerang
- [ ] X-ray Goggles
- [ ] Flamethrower
- [ ] Paint Sprayer
- [ ] Headlamp
- [ ] Line Hook
- [ ] Fishing Rod
- [ ] Coal Jetpack
- [ ] Hover Pack
- [ ] Hauler Pack Mk1–Mk5
- [ ] Spring Boots
- [ ] Servo Boots
- [ ] Exo Frame
- [ ] Work Gloves Mk1–Mk5
- [ ] Tool Belt Mk1–Mk5

## 10 · Characters and creatures (own renderers; evaluate Sculta first)

- [ ] Surveyor avatar and first-person hands · `web/src/render/avatar-*.ts`, skinned 22-bone rig
- [ ] Townsfolk · `web/src/render/townsfolk-mesh.ts`
- [ ] Cattle, Sheep, Pig, Chicken (live animals) · `web/src/render/animal-meshes.ts`
- [ ] Wild animals (WILD, not built yet)

## Not Sculta assets (stay in the terrain, shaped and texture pipelines)

- Cube blocks: stone, soils, sands, ores, bricks, planks, floors, tiles, roofs, glass, stained glass, concretes, lamps, Metal Panel, Hoist Shaft, Clay, Kaolin and the rest of the voxel palette (textures, `tools/art`).
- Shaped blocks meshed with the terrain: Ladder, all doors, Wood Fence, Railing, Catwalk, Window, Rope, Timber Frame, Cactus.
- Trees and plants: logs, branches, leaves, saplings (Sapling, Birch Sapling, Pine Sapling, Palm Sapling, Cherry Sapling, Baobab Sapling, Acacia Sapling, Redwood Sapling, Eucalyptus Sapling, Bamboo Shoot), ground cover, crops in fields (`render/crops.ts`).
- Effects: smoke, fire, sparks, water, sky.
