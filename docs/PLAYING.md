# Playing OpenCraft

The player's manual: controls, worlds, co-op, crafting, upgrades and sound. The factory itself (deposits,
machines, power, research and every later era) is in [FACTORY.md](FACTORY.md), towns in [TOWNS.md](TOWNS.md). New players get the basics from
the in-game tips (`crates/engine/src/hints.rs`). Keep this file in sync for anything player-visible.

## Controls

| Input               | Action                                    |
| ------------------- | ----------------------------------------- |
| WASD                | Move                                      |
| Space               | Jump; in water, hold to swim up (at a bank, it climbs you out) |
| Shift               | Sprint                                    |
| C or Ctrl           | Crouch (you won't walk off edges)         |
| Hold left mouse     | Mine the targeted block (one press keeps to trees, ground, ore or built blocks) |
| Right mouse (hold)  | Place the selected block                  |
| Right mouse drag with belts | Lay a line of belts: press on the ground, drag to where it should end (it turns once and climbs or drops one-block steps by itself), release to build. Left-click cancels |
| Middle mouse / V    | **Pipette:** pick the block, machine or ghost you point at into your hand (from your hotbar, backpack, or a fresh stack in Creative; falls back across tiers of the same family), matching its facing and slab/stair/roof shape. With a Paint Sprayer in hand, copies the surface paint under your crosshair |
| R                   | Turn the belt, splitter/filter/merger, stair, pitched roof slope or vertical slab you point at; while holding a quarry, assembler or shaped block, turn it before placing |
| Shift + R / Shift + wheel | With a building block or roof tile in hand, cycle placement shape (**Cube**, **Half Slab ½**, **Quarter Slab ¼**, **Tall Slab ¾**, **Stairs**, **Pitched Slope 45°**, **Vertical Slab ½**, **Trim Panel ¼**). Aim at the upper/lower half of a face for top/bottom or inverted placement; click a matching slab's open face to stack it thicker (`¼→½→¾→Full`). Stairs and pitched roofs auto-connect inner and outer hip/valley corners |
| I                   | Pick up the item on the belt you point at, or the one you clicked to select if it is within reach; it goes into your pack, or stays if there is no room |
| Left-click an item  | Select it on its belt: its readout stays up and follows it; click elsewhere to let go |
| B                   | Ghost mode (opens with the **Assembly** research; automated building opens later with **Construction Drones**): right-click plants a free ghost of the held block or machine (again on it removes it), left-click marks the aimed block for tear-down (red outline; again clears it), R turns it, reach 16, no mining; a ghost shows as a see-through blue copy of the building inside a cyan outline, a card on the right lists the keys that work now (B is its first row), and the label lists what the ghosts need. Placing the real block on a ghost builds it facing the same way |
| X                   | Builds the ghost under the crosshair at once (hands' reach), or the nearest one, taking its item from anywhere in the pack; a notice names a missing item or says why it can't go up. Held: builds every ghost within 16 blocks, the lowest first, as far as the pack goes |
| Z (ghost mode) | Held on a machine: takes it and what its belts and pipes lead to, with their poles, fibre nodes and sensors, further the longer it is held; letting go copies what glows gold. Tapped at two corners: copies what stands between them (a corner aimed at the floor means the cell above it), settings, wires and building blocks included. Held at the second corner: the box stays, and the wheel pushes the side you look toward out (forward) or pulls it in (back), shown white, so the box reaches into the air and the ground; letting go copies. Shift+Z takes only the aimed blocks, also a floor. With a blueprint in hand, right-click plans it (what is in the way shows red and is left out), R turns it, Z puts it away and Ctrl+Z takes the last one back (a corner marked by mistake goes first). Enter copies a box the game offers |
| Y, Shift+Y (ghost mode) | The card on the left lists the parts your plans take. Y gets them (the personal drone fetches, the hands craft, the card names the machine for the rest) or stops; Shift+Y shows raw materials instead |
| Ctrl+C / Ctrl+V | In ghost mode, Ctrl+C copies the blueprint in hand as text, to send or keep in a file; Ctrl+V takes a blueprint copied as text in hand |
| L | Blueprint library, one for all your worlds in this browser: each blueprint as a picture from above with what it holds and what you are missing. Folders, search, copy as text (Ctrl+C on a card), paste (Ctrl+V). Unnamed copies are kept until newer ones push them out. **Any Mk / Exact Mk** sets, for the whole world, whether plans are built with the closest Mk carried or only the one they name |
| Right-click (Planner in hand) | Marks a site: a corner block, then the opposite one (reach 64); a panel picks dig, fill, flatten (with the level) or a tunnel (with its section). Right-click a marked site to look at it or remove it |
| Y | With a Personal Drone in your pack: its panel. Fetch anything in boxes or machine outputs within 64 blocks, fetch the parts for a hand craft and craft it, put the backpack away into boxes holding the same items, store one stack; orders queue. It never fills a box on a belt line (fed by a belt or miner, or feeding a belt) nor an empty labelled box; a box labelled "Misc (drone fills)" takes, last, anything that has no other box. In the inventory, Drone (or Alt-click) picks slots to send to storage or fill; slots it serves show a ring, an arrow and seconds left, on the hotbar too. It also tops up the hand stack when it drops to a quarter (a panel switch) |
| Shift+Y | The drone fetches a stack more of the item in your hand |
| Jump (in the air) | With a Coal Jetpack in your pack: keep holding it to climb on a plume of fire, burning a coal from your pack every 10 seconds; with a charged Hover Pack, hold it to hover until you land (jump rises, crouch sinks). Either pack with nothing left to burn glides while you hold jump |
| Shift-click gear (inventory) | Wears it: back (hauler pack: 27 more backpack slots, 18 more for each Mk up to Mk5 with 99; four kits of the tier raise the worn pack in place from a button in the inventory, no need to take it off), boots (spring: jump 2 blocks; servo: step up a whole block as you walk, 15% faster), torso (exo frame: your hands reach 8 blocks instead of 5), head (Headlamp, from a lamp, plate and wire with no research: lights the way like a lamp in hand; X-ray goggles light too), belt (Tool Belt Mk1–Mk5: digs stone, wood and soil 2× to 10× as fast whatever you hold; from Mk3, crouch to dig wide; plates then kits raise it in place). Researched under Hauler Gear, Field Gear and Exosuit |
| Right mouse on a box | Open it like a chest: click moves stacks with the cursor, Shift-click moves a whole stack between box and inventory. Hold C to place against it instead |
| Pallet Jack / Electric Forklift | Place on flat floor (**RMB**), **RMB** to operate (**LMB** picks up an empty one), **RMB** to fork or set down a full Storage Box intact (keeping tier, stacks, Mk2+ locks and label), **Space** to step off and park even while loaded. Pallet Jack (Assembly): slow, strictly flat floor, floor-level boxes. Electric Forklift (Electronics): faster, maintenance-free, climbs half-slab & 45° ramps, lifts/stacks boxes up to +3 blocks high. Both roll faster on paved floors |
| Right mouse on a miner | Take everything it holds |
| Right mouse on a smelter, constructor, assembler, filter, generator, lab or quarry | Open its panel. Hold C to place against it instead |
| E                   | Inventory and build menu. Its equipment slots stand in two rows either side of your robot, upper-body gear on top, each on the side where that gear shows on you (a lit dot marks what is worn; an empty slot shows a faint sketch of the gear it takes); what you wear is drawn on your robot for everyone to see |
| T                   | Research: choose what labs work on        |
| P                   | Analytics hub: power by source, materials made and used, machine health |
| H                   | Skip the tip on screen (the menu can show tips again); on a "Machine stopped" or "Good to know" card, the world counts it as learned |
| M                   | The map: everywhere you've been, your pins, filter chips and the ore guide (drag to move, wheel to zoom, click to pin, rest on a mark to see what it is) |
| G                   | Use your **left hand** (J puts the selected item there; with no device there, G uses one in your right hand). A **scanner**: each press pings and lists the deposits around you (held, it pings again every two seconds); hold an ore in your right hand to look for that ore only. Hold **G** on the ground with a **core drill** there to sample it; aim at a deposit with a miner in your right hand and it forecasts that miner: its rate, how long the deposit lasts and how many miners already work it. A **telescope** there: G raises and lowers it, and a ruin your crosshair crosses goes on the map |
| Telescope           | In the left hand, **G** to look through it (first person), **wheel** zooms 2× to 8×, **left-click** pins the ground you look at (an empty note, editable on the map); while you look, every pin is a coloured column of light, even from far beyond the fog |
| Bladerang           | Hold it, **right-click** to throw it: it loops out 12 blocks and back, cutting the small plants of the natural ground (grass, dirt, sand, basalt, granite) under its path, and carries home the loose items it passes. Cut plants drop nothing and never grow back (a new floor on that ground stays bare too); trees and placed blocks are not touched. Two iron ingots and two sticks |
| Rope                | Four leaves and two sticks, no research. Hold it and **right-click** a free cell under a block or beside one: it hangs straight down, up to 8 cells per coil (right-click its foot to hang more). Climb it like a ladder; mining any part takes the whole strand back, one coil per 8 cells |
| Line Hook           | Research **Field Gear**. In the left hand, **G** fires it at what you aim at within 24 blocks: a block pulls you to it and holds you while G stays down; a power line carries you along it, on across its poles. **Jump** lets go with a hop |
| Flamethrower        | Tech **Flamethrower** (after Refining; 4 steel plates, 2 pipes, 2 iron rods, 1 empty barrel). Hold **right-click** for a continuous blowtorch flame: clears grass and ground plants where you aim (like a weed torch — never ignites neighbouring ground plants) and sets grown trees and saplings ablaze. Burning trees flare across their canopy, smoulder down their trunk, spread bounded by heat (water stops it) and leave **Charcoal** at their foot. Runs on **naphtha or diesel barrels** from the refinery or cracker (returns empty barrels; never accepts coal; never wears out) and never harms placed blocks, machines or houses. Charcoal serves as coal everywhere else (fuel, recipes, jetpack and towns) |
| Paint Sprayer       | Tech **Architecture** (2 iron plates, 2 iron rods, 1 gear). Hold **right-click** on any paintable building block (concrete, plaster, bricks, basalt tiles, metal panels, catwalks, roof tiles, timber frame — including all slabs, stairs and pitched roofs) to spray **only the aimed surface**, letting you paint interior walls, exterior facades and floors different colours on the same block. **`Shift + R`** or **`Shift + Wheel`** cycles the 16 pigment swatches plus **Strip Paint** (free); **`R`** eyedroppers the surface under your crosshair. One pigment sprays **24 surfaces** (free in Creative). Wood species stay natural-only |
| Glass Kiln          | Tech **Architecture** (6 stone bricks, 4 iron plates, 2 glass). A burner brick furnace that automatically melts **Glass** (`4`), **Sand** (`4`) or **Quartz** (`2`) together with any of the 16 **pigments** (`1`) into **4 Stained Glass** blocks (5 primary hues with Architecture, 11 mixed hues with Pigments). With **Clay & Kilns** it fires **Clay** (`2`) into terracotta roof tiles; with **Porcelain & Glazes**, **Kaolin** (`2`) and **Granite** (`1`) into porcelain tiles, and porcelain (`4`) with green or red pigment into turquoise or amber glazed tiles |
| Seismic Thumper     | Tech **Seismic Prospecting** (Purple Science, after **Advanced Scanning** in Blue Science and **Ore Scanning** in White Science; 2×2×2, 40 kW; **R** turns its slice axis). Wire to a power pole and **right-click** to open the Seismic Tomography Console: sends acoustic pulses down to bedrock across a 64-block vertical slice or an interactive **3D Volume** (`3`, 48×48 cutaway). Switch between **Tomography**, **Seismogram** and **3D Volume** (`1`–`3`); in 2D modes scrub parallel slices ±32 blocks (`Wheel`/arrows/slider), rotate 90° (`R`), and click & drag to measure tunnel/shaft distances; in 3D mode drag to orbit, scroll to zoom, peel strata with **Peel Y**, and toggle layer filters. Click **Pin Spot** (`P`) to drop a map pin, or upgrade to **Mk2** (purple kits, mineral classes & separated tunnels) and **Mk3** (gold kits, razor-sharp ore IDs) |
| N                   | Show or hide the minimap until you next start a game or reload (top right, north up; diamonds mark ore you've seen, rings veins and lodes you've prospected, squares your machines, pins your pins) |
| 1–9 / mouse wheel   | Select hotbar slot                        |
| J                   | Swap the selected slot with your **left hand** (the dashed slot beside the hotbar; it is also in the inventory screen, where you click it with the cursor). A torch or lamp in either hand lights the ground, machines and players around you, brighter than the dark but never darker than daylight; it shines through walls. A scanner, core drill, telescope or line hook works from the left hand (**G**), or from the right when the left holds none; everything else (placing, tools that aim) works from the selected slot only |
| Q                   | Drop one item                             |
| Shift + X           | X-ray goggles on or off, once worn in the **Head** slot (Shift-click them in the inventory; tech "X-ray Goggles", after Hoists): your belts, pipes and machines show through the ground within about 28 blocks, tinted cyan; a badge at the top shows the state and the choice is kept in this browser |
| F                   | Toggle fly mode, in creative worlds only (Space / C: up / down); a normal world has the jetpack and hover pack |
| Shift + F           | Raise a flare on the ground you look at (up to 192 blocks): a column of light in your colour that every player in the world sees for a minute, flickering as it burns out; at most 12 burn at once |
| Hold Tab            | Who is playing with you (in a shared game) |
| K                   | Mute / unmute sound                       |
| O                   | Open the sound designer                   |
| F3                  | Debug stats                               |
| Esc                 | Release the mouse; in a panel, close it   |

Mined blocks drop as items, which are pulled into your inventory when you get close. In the inventory screen
(E), click a slot to pick up a stack and click again to put it down. Shift-click moves a stack between the
hotbar and the backpack. **Right-click** a stack to take half of it (an odd stack gives the larger half);
right-click it again to take half of what is left and add it to the stack in your hand. With a stack in
hand, **Shift-right-click** puts one item into a slot (an empty one, or the same item with room), and
Shift-right-click outside the window throws one item out; **drag a stack out of the window** and let go
to throw the whole stack. With an empty hand, Shift-right-click moves every
stack of that item (between hotbar and backpack, or box and inventory). Tools always move whole. These work
on a box's slots too. **Sort** (beside "Backpack", and beside a box's slots when you have one open)
merges partial stacks and orders everything by item; the hotbar keeps the layout you made, and old tools never
merge. A storage box shows on its lid what it holds most of, turned to face you; the
**Label** menu in its screen (type to search) shows a category's icon instead (Ores, Metals, Tools...), or
**Contents** to go back.

Holding a machine bigger than one block shows a see-through ghost where it would stand (red where something is in
the way). A short belt sticks out of every side that takes or gives items, with arrows and an item riding it: two blue
arrows pointing in where it takes items, two orange arrows pointing out where its product leaves, one violet arrow
where a byproduct leaves. The hint line names those sides as you see them, and R turns it all with the machine.
Holding a belt shows the same arrows on the machines you have built nearby.

**Analytics (P)** is a hub with four tabs (keys 1 to 4). *Overview* shows power, machines and materials at a glance and lists what needs attention. *Power* shows how much power the grids could make, how much is used and how much the machines asked for (when that is above what is used, the grid is short and everything on it slows down), stacked by source (generators, turbines, solar, water wheels...) and by the kind of machine using it. *Materials* graphs what is made and what is used up of each item, a minute at a time: filter by group (raw materials, ingots, parts, electronics...), search, switch between Made, Used, Both and Balance, click a row to plot it, hover a row to light its line. *Machines* shows what holds machines back, per kind of machine, and the slowest ones with where they stand; **Show on map** on a row opens the map with every machine of that kind circled in its health colour (grey dashed when idle; hover a circle for its speed, cause and place). The buttons at the top pick the timescale, from the last minute to the last three hours. Every machine also says how close to full speed it has run over the last ten seconds, for example "Efficiency 62%: lost 25% to waiting for input, 13% to low power": it is in the machine's panel and on the readout when you look at a machine. Above it, the panel and readout say what the machine takes and makes a minute at full speed ("Full speed: takes 40 Iron Ore, makes 40 Iron Ingot a minute"), in every state, so you can plan how many machines a line needs. A belt's readout says how many items a minute it moved over the last ten seconds and how much of its most that is ("Moves 36 items a minute, 21% of the 171 it can carry"). The graphs start when you open the world; they are not saved.

New worlds have a sea and ponds. Water flows: dig beside the sea and it pours in and refills any hole or
trench at or below its level, however far. Elsewhere water runs up to 7 blocks from its source, getting
shallower, and falls over edges; wall it off and the flow dries up. Blocks and machines can be placed
straight into water. In water you swim (Space rises), and dropped items float.

## Saving and worlds

Your world saves itself: every minute, whenever you pause (Esc), and when you switch tabs or close the page.
Opening the game again brings back the world you played last. Press **Continue** and everything is where
you left it, machines still running.

The **Worlds** list in the pause menu manages several worlds:

- **New world** takes a name, an optional seed and a mode. A number gives that exact world, any other text
  works as a seed too, and leaving it blank picks one at random. **Normal** is the game as designed.
  **Creative** is for testing: every technology is already researched and the inventory (E) gets an
  **All items** tab (click for a full stack, Shift-click for one). The mode is chosen when the world is made
  and can't be changed afterwards, and a creative world is marked "creative" in the list.
- **Play** switches to another world (the current one is saved first).
- **Export** downloads a world as an `.ocworld` file, and **Import** adds one, so you can keep a backup or
  move a world to another browser.
- **Delete** removes a world for good, after asking.
- **Upgrade deposits** appears for older worlds whose underground deposits layer is behind the latest rules (solo or co-op host only). Clicking it applies newer deposits to ground you have not edited while leaving your base, machines, terrain, rivers and trees unchanged; a new world has the terrain, river and tree changes too.

New worlds start you in low, gently rolling country (mountains rise only a few hundred blocks out) and have
**biomes**: plains and forest around where you start, sandy deserts over sandstone,
highlands over granite, wet lowlands thick with trees, and bare black basalt fields. Within them lie
forests of their own, each with its trees: warm dry savanna (acacias and baobabs), cold boreal forest (pines and
birches), eucalyptus woodland, bamboo forest in warm lowlands and redwood forest on wet highlands; cherry trees
gather in groves on the plains and palms lean over warm beaches. A grown tree comes down whole: hold the button at its
trunk near the ground (a red mark on the bark counts double, then moves); it falls away from you and drops its own
wood's logs (bamboo drops bamboo) where it lands, its branches as sticks and a sapling or two. It takes about as long
as digging out its trunk would; an axe is quicker. Logs you place stand upright as separate pillars and break one by one. The rock under
each biome decides which ores lie in it: coal and limestone in the lowlands, copper and quartz in the
highlands, quartz and limestone in the deserts, rich iron in the basalt, a bit of everything on the plains.
Deep veins and lodes give themselves away at the surface: rusty soil above iron, dark soil above coal,
blue-green soil above copper and pale soil above limestone and quartz. Point at a stained block and it
tells you what lies below and how many blocks down. Ore rarely reaches the surface:
look for it where the rock is bare, on cliffs, bare mountain tops, deserts and basalt fields. Each ore keeps to
its own depth below the ground: limestone and coal lie shallow, iron a little deeper, copper deeper still,
quartz deepest. Every new world has two small patches each of coal, iron and copper showing 28 to 110
blocks from where you start. **Bauxite**, the ore of aluminium, lies only in deserts and basalt fields at least 300
blocks from where you start (600 in worlds made before the newest generator), shallow and showing on bare rock as
brick-red balls in red clay: it takes a trip (the ore guide, key M, says so). It leaves no stain. **Clay** lies in
smooth grey-brown beds along rivers, lakes, ponds and shallow shores, often the first block you dig there, and white
**kaolin** in pockets on highland granite 150 or more blocks out; neither leaves a stain. In new worlds
**oil sand** (plains and lowlands, 200 or more blocks out) and **uranium** (highlands and basalt fields, 400 or more
out) lie deep underground, never at the surface and without a stain: find them with the scanner (its filter and
bearing cover them), and note they have no use yet. Caves are rare in new worlds: they gather in a few zones.
Worlds made before this keep the terrain and ore they were made with (the
oldest ones, before biomes, are "classic terrain"), so nothing you built there changes.

**The map** (M) shows everywhere you have been, north up; the browser remembers it with the world.
Ore you have seen at the surface is marked with a diamond, so a patch spotted in passing is easy to find
again. Click the map to drop a **pin** (an ore, home or a note, with a few words); pins show on the
minimap too, at its edge when they are far away. Rest the mouse on a mark or a pin, on the map or on the
minimap (while the cursor is free, in a menu or panel), and a small box says what it is: an ore and its kind
of deposit (never how much is left), a machine, a town and how it is doing, a terraforming site, a
satellite's cover, or your pin's kind and note. **Show on the map**, beside the map, has chips that hide
machines, towns, sites, satellite cover, any one ore or any kind of pin (the name above a row of chips
hides the row); they apply to the map and the minimap, the pin list follows, and the browser remembers
them. Beside the map, **Finding ore** charts how deep each ore
lies, which biomes hold it and how to spot it, with this world's own numbers.

A day lasts 20 minutes, from sunrise through a golden dusk to a dark blue night with stars; the pause menu
shows the day and the time. Light is simulated per block: forest floors lie in shade, caves are dark even
at noon, and a shaft you dig lets the sky in. **Torches** (a stick and a coal ore make 4)
stand on top of any block and light about 11 blocks around them, full light within 4; they drop when the block
under them goes. **Lamps** (glass, an iron plate and 2 copper wire make two) are far stronger: full light within
17 blocks, fading out about 31 blocks away, in a warm glow, day and night. Machines, belts, the items on
them and dropped items are lit by the same light as the ground they stand on: a lamp lights a factory at
night, and a machine under a roof or in a cave is dark. **LED lamps** (tech "LED Lamps", after Architecture and
Electronics; glass, silicon and 2 copper wire make two) need no power either and light twice the area of a lamp:
right-click one to set its brightness (three steps, full light within 12, 18 or 24 blocks; a placed LED starts at the
brightest, never weaker than a lamp) and its colour. The lamp
and its halo take the colour; the light on the ground stays plain, since block light has one channel. The same tech
gives **street lamps** (4 iron rod, 2 iron plate and an LED): a post four blocks tall whose arm leans the way you
faced, with the brightest LED light at its top. Walls and machines below that height don't shade it, but its ground
pool is 3 blocks smaller than an LED's standing on the ground. Breaking any part removes the whole lamp.

Worlds are stored in this browser only. Clearing the site's data deletes them, so export any world you
want to keep. The game also keeps each world's previous save as a backup and uses it automatically if the
latest save can't be read.

If your browser deletes site data when you close it, turn on **Settings > Saving > Ask me to export my worlds
before the tab closes**. Closing the tab then shows the browser's own "leave site?" prompt (a page cannot add
buttons to it); stay, and the game offers to export this world or all of them. It is off by default, and a
browser that wipes site data also wipes this setting, so turn it on again each visit.

## Playing together

Up to four players can build in one world. **Play together** in the pause menu:

- Type your name; others see it above your head.
- **Host this world** opens the world you're playing to others and shows a code and a link. Send the link
  (or the code) to your friends. Your browser runs the world and keeps it saved, so it stays open only
  while your tab does.
- To join, paste a friend's link or code into the box and press **Join**. Your own world is saved first.
  Friends who come back later get their things back where they left them.
- Hold **Tab** in game to see who is playing and their ping. **Leave** (or closing the tab) takes you out;
  when the host leaves, the game ends for everyone and **Back to my worlds** returns to yours. A player
  whose connection drops is removed after 10 seconds of silence (their things wait for them), and a saved
  world opens without the players who were connected when it was saved.

Players connect directly (WebRTC). A small Cloudflare Worker (`signal/`) only introduces them; no game data
passes through it. Some networks (strict company or mobile networks) block direct connections, and the
game then says it couldn't connect.

## Crafting and upgrades

Craft in the build menu (E). It groups recipes by kind; type in its search box to find a recipe
or everything made from a material, and filter by what is unlocked (the default), what you can craft now, what misses materials and what
research still locks. Hover a recipe for its description, materials and how long it takes; click it to queue one,
Shift-click for up to five, or **Alt-click** it (or press **+ To-do** in the item guide) to pin a **To-do shopping list** on your HUD showing how many you hold and the combined materials you still need.

**The item guide answers "how do I get this?" for every item.** The search also finds what no hand recipe makes
(concrete, quicklime, steel, ore), as dashed tiles, and ranks: items named by what you typed come first (even locked
ones), then what is made from them; Enter opens the best match's page. Click one, or any recipe you cannot craft yet, and
its page lists every way to get it: by hand, in which machine from what (and the research it needs), or where in the
world to find it (for ore: how deep, in which lands, how to spot it). Every ingredient, machine and product on a page
opens its own page, so you can follow a chain to the ground, then come back with Back. A machine way also says how
many machines feed how many at full speed ("3 Smelter to 2 Constructor (Iron Ingot)"). A missing material on a
recipe's hover card says where it comes from.

**Crafting takes time and queues.** Each hand craft runs for a second or a few seconds (60 ticks plus 20 per material, at most
20 s; a plate 1.7 s, a miner 6 s), one after another, shown above the hotbar; click ✕ to cancel that
order and get everything back, including the parts it had already made. The materials are paid when you queue.
If you hold the raw materials for something that needs parts, asking for it queues the parts too, in the right
order: a Miner Mk1 from 14 iron ingots and 3 copper ingots queues 5 plates, 4 rods and 3 wire crafts and then the
miner. The queue shows each step in that order, parts first and what you asked for last (a storage box from 2 logs and 4 iron ingots: planks, plates, then the box); a part you already hold is used, not made again. Only what the inventory can pay for is queued. The time each craft takes is in `crates/engine/src/recipes/timing.rs`. Leaving a co-op world returns the queue to your inventory.

**Taking things apart.** Right-click a recipe in the build menu to take apart one of that item you hold (what one
craft makes: four belts, one machine), Shift-right-click for up to five. You get back about four in five of each
material, and a little of the lost iron as scrap metal (a smelter melts 3 scrap into an iron ingot); the card says
exactly what. A Miner made by mistake gives back enough for a Coal Miner. Tools cannot be taken apart, nor the few
items that a machine makes more cheaply than the hand recipe (empty barrels, underpasses Mk2 and up).

**House pieces** (Building section, crafted by hand): wooden and iron doors (right-click to open or close; two stacked swing
together, an open one can be walked through and will not close on you), roof tiles in three colours (stone bricks plus iron,
coal or copper), thatch, plaster, timber frame, wood floor, windows and chimney bricks. All are whole blocks. A **sign** (4 planks, 2
sticks) is a board two blocks wide, from where you place it to your right: right-click it to write up to four lines and pick
the board's and the letters' colours on a colour wheel. Everyone in a co-op world sees it; blueprints copy it blank.

**Bootstrapping, without raw ore in a recipe.** Nothing is built from raw ore. Wood comes first (Materials): a log
saws into 4 planks (a building block that also burns briefly; every wood keeps its colour in planks, floors and doors,
and any wood works in any recipe), and 2 planks make 4 sticks, for tools, torches, poles
and **ladders** (4 sticks make 3). A ladder is a see-through frame you climb: stand in it and hold jump to go up,
crouch to go down, let go to stay put. Belt lifts climb the same way. Then: 16 stone make a **stone furnace** (the
Smelter), which you feed by hand (right-click it) with iron or copper ore and coal ore or logs; it melts ingots and you
take them from its panel. From ingots you craft, by hand and slowly, iron plates (2 ingots), iron rods (1),
screws (a rod makes 4) and copper wire (an ingot makes 2). Those make the first machines: a Miner Mk1 costs 5 plates,
4 rods and 6 wire, four belts a plate and a rod, a box 8 planks and 2 plates, a generator 4 plates, 8 wire and 12
stone, two poles 2 sticks and 2 wire. Once a constructor (10 iron ingots, 4 copper ingots, 8 stone) makes the
parts for you, hand crafting is for one-offs. Also by recipe: a constructor is as above; a splitter or a merger 2 iron plates and
2 belts, a filter 2 iron plates, 2 copper wire and 2 belts, an assembler 12 iron plates, 6 gears, 12 copper wire and
4 iron rods; a boiler 24 stone bricks, 8 steel plates and 6 pipes, a steam turbine 12 steel plates, 4 motors and 16
copper wire, a crusher 6 steel plates, 2 motors and 4 gears, a silo 24 steel plates, 8 concrete and 4 steel beams, an
arc furnace 10 steel plates, 16 stone bricks and 24 copper wire, an electrolytic cell 12 steel plates, 16 stone bricks,
24 copper wire and 4 circuits. Two lifts cost 2 iron rods and 2 belts, and an
pair of underpasses 4 belts (6 Mk2 belts for a Mk2 pair, 8 Mk3 and 10 Mk4: as many belts as the blocks they reach; underpasses are only made in pairs). A belt ejector costs 4 iron plates, 2 iron rods and 2 belts. A research lab costs 6 iron plates, 8 copper wire and 4 belts;
Mk2 machines their Mk1 and green kits (see Upgrades); four torches a stick and a coal ore; two lamps a glass block,
an iron plate and 2 copper wire; a pump 6 iron plates, 4 iron rods and 6 copper wire; four pipes 2 iron plates; an
outlet 3 iron plates and 2 iron rods; a quarry 12 iron plates, 8 iron rods, 16 screws and 8 copper wire; a forester (after Forestry, purple packs) 8 iron plates,
6 iron rods, 8 screws, 6 copper wire and 8 planks: it needs flat grass or dirt in front of it (11 deep, 11 wide; the
held preview marks what is in the way in red) and fells, bucks and replants the trees there for about 6 logs a minute
(give it a few saplings to start). Mk2 and Mk3 work twice and three times as fast on 14×17 and 17×23 patches, as far
as the ground is flat (the fence shows what it works). The bridge to
electricity is the **Coal Miner** (4 iron plates, 3 iron rods and 8 stone, no copper): it burns coal ore or logs
(right-click it to open it and give it fuel) instead of drawing power, digs a third as much as a Mk1 and keeps 40%, and
has no upgrades. On a coal deposit it keeps a few coal back from its own digging, so it runs by itself. A belt that
ends at it feeds it coal ore or logs, so one coal line can keep a row of them going. A new world starts at a small
stopped line: mend it, and its box pays for two coal miners (iron, stone and coal), and the tips walk you to the nearest
coal and iron patches, marked where they lie, to set one on each. Hand-mining an outcrop or two and a furnace then cover
your first electric miner, generator and poles. After that, let them do the work.

- **Upgrades.** Machines come in tiers, shown by the coloured stripe on them (white Mk1, green Mk2, blue Mk3,
  purple Mk4, orange-gold Mk5, with one dot per Mk). Their icons, and those of gear that comes in tiers, carry a small chip in the same colour (bottom left; the name says the Mk, and the colour-blind tier colours in Settings print it on the chip); a dashed corner (top right) marks an item that works from the left hand. Green kits (2 gears, 4 screws and 2 copper wire make 4) upgrade a placed machine in place,
  keeping everything it holds: hold kits and right-click a miner, smelter or constructor (4 kits), or hold
  the button and drag along a belt line (1 kit a belt). A Miner Mk2 draws twice as fast (where the deposit
  allows) and keeps 75% of what it draws instead of 60% (20 kW); a Smelter Mk2 works twice as fast on a
  quarter less fuel an ingot; a Constructor Mk2 twice as fast at 30 kW; a Belt Mk2 carries items at 2
  blocks a second and mixes freely with Mk1 belts. The Mk2 items are also crafted: the Mk1 plus its kits.
  Assemblers and blast furnaces upgrade too, at 8 kits a step. Blue kits (a motor, 2 steel plates and 4 screws
  make 4, in an assembler) take Mk2 to Mk3 once Mk3 Logistics (belts) or Mk3 Machines is done: a Belt Mk3
  moves 4 blocks a second (about 10 items), a Miner Mk3 draws four times as fast and keeps 85% (45 kW), and
  smelters, constructors, assemblers and blast furnaces work three times as fast; the Smelter Mk3 is
  electric (40 kW) and burns no fuel. Power poles, storage boxes, pumps, quarries, labs and the coal generator
  upgrade too: a Mk3 pole (a pylon) links 32 blocks and reaches 9, boxes hold 24, 36 and 48 stacks, pumps and
  quarries do 2, 4 and 6 a second, a Mk3 lab works three times as fast and skips the packs of every fifth unit,
  and a Mk2 generator gives 100 kW and a quarter more from the same fuel. Purple kits (2 circuits, a motor and
  2 steel plates make 4, in an assembler; purple science packs need circuits too) take Mk3 to Mk4 once Mk4
  Logistics or Mk4 Machines is done: a Belt Mk4 moves 8 blocks a second (about 20 items), a Miner Mk4 draws six
  times as fast and keeps 92% (90 kW), smelters, constructors, assemblers and blast furnaces work five times as
  fast (a smelter 80 kW), a Mk4 pole (a substation) links 32 blocks and reaches 16, and a Mk4 lab works four
  times as fast and skips the packs of every third unit; Mk4 Logistics also takes boxes to 60 stacks. Pumps and
  quarries stop at Mk3. Gold kits take boxes to Mk5 (72 stacks), and a pumpjack to Mk2 (its first step up, so it
  takes gold kits: twice the draw, 97% of the oil kept, 160 kW), once Mk5 Machines is done.
- **Machine panels.** Right-click a smelter, constructor, assembler, arc furnace, boiler, crusher, silo, filter, generator, lab or quarry to see what it's doing, put items in
  straight from your inventory (ore, fuel, ingots, packs), and take what it made. The panel opens next to your
  inventory: click a held stack into one of its slots, Shift-click a stack in your inventory to put it in, or click
  a filled slot to take it.

## Ruins

New worlds hold the ruins of an older factory: a cracked concrete slab with rusted machines, girder poles, a broken run of plating
and a collapsed shaft. The first lies 150 to 300 blocks from where you start (walk out in any direction; flat dry land only), and
about one more turns up in every 500 by 500 blocks. Break the rusted blocks for scrap metal (machines may hold a circuit); a smelter
melts 3 scrap into an iron ingot. The shaft drops about ten blocks to a chamber of spent rock with one more machine at the bottom.
Each slab holds a logbook (a green book on the concrete, it cannot be broken): right-click it to read. A page points you to ground
that holds an ore (with a button to pin it on your map), or gives a recipe tip; ruins far from the start also tell the story of the
people who left them.

## If the game runs slowly

The home page tells you if your browser isn't using your graphics card, and how to change that: check it first. **Settings >
Picture** has sharpness, render distance and smooth edges. With **Automatic** on, the game lowers its sharpness when it
runs slowly and tells you; anything more it only suggests, on the home page. **Settings > Picture > Performance report** has
a report to copy if you want to tell us about a problem. **F3** shows the frame rate.

## Music and sound

The menu's **Sound** page has a **Master** dial over everything (drag it, scroll on it, use the arrow keys, double-click to
reset; a short sound plays when you stop) and a volume slider and a mute button each for sound effects, ambience (wind,
water, birds), **Factory beat** (nearby working machines play a warm, quantised groove on a shared beat—at most the four
nearest families within 26 blocks—so a healthy line hums along and a starved or blocked machine leaves a gap you can hear;
music ducks softly underneath) and music, and a choice of how the music is picked: **By place** (the default: night, caves, deserts and highlands each have a
piece of their own, the two Open Ground pieces play by day and at the coast; a piece plays now and then with a few quiet
minutes between, and the music changes only after you have stayed somewhere about 20 seconds), **Always calm** (soft, slow
pieces one after another) or **Always adventurous** (fuller pieces). Switching crossfades. **K** (or **Mute all**) mutes the
master, so unmuting brings your own mix back; **Reset levels** returns every level to its start. Settings are kept in the
browser.

## Sound designer

Press **O** in game to tune every sound with dials. You don't need
any sound-design experience to use it.

- **Materials** (Stone, Dirt, Grass, Sand, Wood, Leaves, Metal): each has ten dials with plain meanings, such as
  Pitch (deep ↔ high), Tone (muffled ↔ bright), Crunch (smooth ↔ gritty), Scatter (one hit ↔ many bits),
  Snap (soft ↔ sharp), Thud, Ring, Length, Volume and Variation. Hover over a dial for an explanation.
- **Listen** buttons play mining, breaking, placing, footsteps and landing on the material. Walk and mining
  loops keep playing while you turn dials. Pressing O while looking at a block opens that block's material.
- **Actions** adjusts footsteps, landing, pickup and so on for every material at once.
- Changes apply in the game immediately and are saved in the browser.
- **Copy settings** exports the whole design as JSON. To make a design the built-in default, paste it over
  DEFAULT_DESIGN in web/src/audio/settings.ts, since it uses the same shape.
