//! The world save file: a header, the seed, the core (`Sim::write_state`, the same bytes the state
//! hash covers), then what the authority keeps (bodies and loose items). Everything else, such as
//! meshes, links, deposit members and the camera, is derived and rebuilt on load.
//!
//! Layout: magic `OCW1`, `SAVE_VERSION`, the world's generator version (its `ground` layer; from save 81 followed after `seed` by `water`, `cover`, `deposits`), seed, core, local player id,
//! bodies, loose items. A world keeps the generator layers it was made with (1..=`WORLDGEN_VERSION`), so older
//! worlds regenerate their untouched terrain exactly as before while opting into newer deposits (`worldgen/layers.rs`). Invariants: loading refuses, with a
//! message a player can read, any file from a newer format or generator, a format older than
//! `OLDEST_VERSION`, and any damaged file; it
//! never panics on bad bytes. To save something new: write and read it in its type's `write_state` /
//! `read_state` and bump `SAVE_VERSION`. Older saves keep loading when a read can follow the old layout
//! cheaply (`ByteReader::version`); otherwise raise `OLDEST_VERSION`.
//!
//! Versions: 1 = items as `u8` block ids; 2 = items as `u16` `ItemId`s; 3 = adds the smelter list;
//! 4 = adds the constructor list; 5 = adds the router (splitter, filter) list; 6 = belts have a shape;
//! 7 = adds the generator and pole lists, constructor progress in thousandths of a tick; 8 = adds the lab
//! list and the research after the deposits; 9 = miners and belts say whether they are the upgraded kind;
//! 10 = players have keys, and players away (left with a key) follow the players; 11 = block timers
//! (leaf decay, grass) follow the factory; 12 = saplings (block 29 and sapling timers, kind 3);
//! 13 = the flow queue; 14 = pipework and Fluid Handling; 15 = the quarry list; 16 = generators store
//! energy (kW·ticks) instead of ticks of fire; 17 = terraforming sites follow the quarries; 18 = one
//! processor list (with tiers) replaces the smelter and constructor lists; 19 = processors have a facing
//! (multi-block machines); 20 = labs hold a slot for blue packs; 21 = boxes, generators, poles, labs,
//! pumps and quarries have a tier; 22 = labs hold a slot for violet packs (a cable's tier is 15, was 3);
//! 23 = each player's queue of hand crafts follows their key; 24 = the player's power wires follow the
//! quarries (older saves are wired by range once); 30 = the rail list follows the sensors; 31 = rail nodes have a heading and the tracks follow the rails; 32 = the trains follow the tracks; 33 = each train also saves its wagons, cargo and dock stop; 34 = and its schedule; 35 = a rail node also saves whether it has a signal; 36 = each player's helpers also save the hover pack's hover, charge and pole; 37 = cargo routes and cargo drones in flight follow the construction drones; 38 = the game mode (normal or creative) follows the cargo; 45 = the satellites in orbit follow the research (older saves have none); 46 = the drop pods in flight follow the satellites; 47 = where the opening scene is follows the game mode; 48 = the towns (`settlements/`) follow the opening scene; 49 = each town's stage, order deliveries, stall and upkeep tick; 50 = each town's plots, cursor and drones; 51 = whether each town is dormant; 52 = a town depot's perk buffers, and whether each queued hand craft costs half; 53 = each harbour's product and what it has been paid, and the towns' tally of goods made; 54 = a pod launcher or landing pad saves its channel (older saves read the way it faced); 55 = the ground cover the sickle cleared follows the world's edited chunks (older saves have none); 57 = the opening scene saves how far it got (older saves read it from the scene, `Opening::migrate`), and one byte at the end of the core says how far the main tips got (older saves start at 0); 58 = four bytes after it are the lessons taught (`lessons.rs`; older saves read every stall lesson as taught); 59 = a miner of tier 5, the coal miner, saves its fuel stack and energy after its tier byte (no older miner has that tier); 60 = each player's inventory also saves the left-hand stack (`offhand.rs`) after the worn gear (older saves have it empty); 61 = nothing new is written, but long-distance poles stand four high: older saves fill each one's fourth layer with machine parts where it is air (`Factory::raise_old_towers`); 62 = each belt saves its bend after its tier (older belts are straight); 63 = the note signs (`signs/`) end the core (older saves have none); 64 = nothing new is written, but a dock is one cell standing on the track: older saves clear its other three cells (`Factory::shrink_old_docks`); 65 = each train also saves its speed and the distance it has driven (`trains/motion.rs`); 66 = and its id (`trains/view.rs`); 69 = each storage box saves its label after its round-robin position (`factory/box_label.rs`; older boxes show what they hold); 70 = a pumpjack saves whether it is compact after its carry (`factory/process/pump.rs`; older ones were one block and stay so); 71 = each player's personal drone saves its home, job queue and trip in flight (`helpers/drone/`; an older errand loads as its fetch, waiting to fly again); 72 = a filter saves its rules, the items picked for each output and which takes everything else (`factory/filter_rules.rs`; an older filter sends its one item straight on, everything else to the sides); 73 = trees being chopped and falling (`sim/felling.rs`); 74 = nothing new is written, but older worlds count the no-recipe and upgrade lessons as taught (`lessons::KNOWN_BEFORE_74`); 75 = nothing new is written, but older worlds count the planner lesson as taught (`lessons::KNOWN_BEFORE_75`); 76 = nothing new is written, but older worlds count the map lesson as taught (`lessons::KNOWN_BEFORE_76`); 77 = block ids are `u16` (below 255 still one byte); 78 = each player's worn gear has a seventh slot, Head (`equipment.rs`; older saves have it empty); 79 = the LED lamps' colours (`led/`) end the core (older saves have none); 80 = manually switched-off machines (`factory/switch.rs`) end the core (older saves have none); 81 = the header records the four generator layers (`ground`, then after `seed`, `water`, `cover`, `deposits`; older saves read all four as their one generator version); 82 = active fires (`sim/fire/`, blazes, grass fronts and flamethrower tanks) end the core (older saves have none); 83 = world-wide codex bitset of obtained items (`codex/`) ends the core (older saves seed it from inventories and storage boxes); 84 = sparse per-chunk block shape modifiers (`world/shapes.rs`, `shape/`) end the core (older saves have none); 90 = bare turf faces (`world/sod.rs`) end the core (older saves have none); 91 = waterlogged belts (`world/waterlog.rs`) end the core (older saves have none); 92 = the atmosphere (`weather/air.rs`: its grid of temperature, vapour, cloud, pressure and rain) ends the core (older worlds start their air at rest); 95 = nothing new is written, but older worlds lose the tree wood felled trees left floating, and its leaves decay (`Sim::clear_strays`); 96 = a quarry's width and depth bytes are its width and its layers below it (older saves stored indices into fixed lists: `factory/quarry/dig_box.rs` `legacy`); 98 = a storage box's slot locks follow its label (`factory/box_locks.rs`).

use crate::bytes::{ByteReader, ByteWriter};
use crate::entities::Items;
use crate::player::Player;
use crate::sim::PlayerId;
use crate::worldgen::{Layers, WorldGen, LAYERS_SAVED, WORLDGEN_VERSION};
use crate::Game;

/// The format of everything after the header. Bump on any change to what is written.
/// 99 = nothing new is written, but the ore washer is 1×1×1 with ports: older saves clear its other seven cells (`Factory::shrink_old_washers`).
/// 100 = placed Pallet Jacks and Electric Forklifts (`lifters/`) end the core (older saves have none).
/// 101 = `TownDrone::shape` follows `TownDrone::load` (older saves default to `shape::FULL`).
/// 102 = speedrunning milestone timestamps (`milestones/`) end the core (older saves start empty).
/// 103 = Power Belt (`Shape::Power`, block 289): belt shape byte accepts index 7 (older saves have shapes 0..=6).
/// 104 = how the ghosts are to be set up (`factory/setup.rs`) ends the core (older saves have none).
/// 105 = Site Grader saves a multi-layer `FloorStack` (`STATE_VER = 4`; v1/v2/v3 single-floor graders migrate cleanly).
/// 106 = 5×9 backpack pages: 54 base slots (`INVENTORY_SLOTS`), +45 per Hauler Pack tier (`MAX_SLOTS` 279), and `u16`
/// inventory/drone slot indices (older saves read 36+99 slots and `u8` slot indices).
/// 107 = Agricultural fields and crops (`farm/`, with per-cell `planted_mask`) end the core (older saves start empty).
/// 108 = Universal `LOGIC-CTRL` sensor stat/op/dials/channels & Power Breakers (`factory/sensor.rs`, `factory/pole.rs`).
/// 109 = 7-pool Broadbalk soil N/P/K state & pending fertiliser inputs on `Field` (`farm/soil.rs`).
/// 110 = Freeform glass greenhouse enclosure, active heater boost, and grow-light lease on `Field` (`farm/greenhouse.rs`).
/// 111 = Autonomous livestock pens, Mendelian genomes & grazing pastures (`stock/`, older saves start empty).
/// 112 = A pen saves its grass per block, and an animal no longer saves a gait angle (`stock/save.rs`; a 111 pen
/// spreads its one cover value over its blocks).
/// 113 = Fished grounds' stocks (`fish/`) follow the livestock (older saves have none fished).
/// 114 = Symmetric food (`FOOD-SYM`): the farming branch's ids (items from 479, blocks from 290, machine rows from 243)
/// renumbered densely after its cuts. 107..=113 were only ever written by unreleased test builds, so they are refused.
/// 115 = Signal wires (`factory/signal.rs`) and the solved logic puzzles (`codex/puzzles.rs`) end the core; a sensor's
/// modes are renumbered and it saves what a toggle and a delay remember (`SensorConfig::read_v114`).
/// 116 = Farm Depot has a third input dedicated to fertiliser (old mixed stacks are retained), and a belt saves whether it
/// handed an item on this tick (`Belt::pulse`).
/// 117 = whether a sensor has ever switched a machine by itself (`Codex::automatic`) ends the core.
/// 118 = each town plot saves what is laid on the way to its door (`settlements/walks.rs`; older plots have none).
/// 119 = each town saves carried food-discount credit, rotating tie cursor, and last-fed tick (`settlements/state.rs`).
/// 120 = workers' hut site (`opening/hut.rs`), starter warm-bed state (`farm/save.rs`), bounded berry forage regrowth
/// (`food/forage.rs`), and per-identity first-entry food grants (`food/starter.rs`).
/// 121 = per-player hunger, packed-meal reserve, auto-eat toggle, and home shelter binding (`food/hunger.rs`, `rest/shelter.rs`).
/// 122 = this year's fruit taken from trees (`food/fruit.rs`) replaces the berry regrowth list; the unreleased Berry Bush
/// block (307) reads as air (`ByteReader::block`) and the hut keeps its cherry tree's foot where the bush was.
/// 123 = 2×1×1 bed shapes (`shape::BED_FOOT_BASE..=55`) and real-time `play_ticks` saved after loose items so recorded
/// play time never speeds up during accelerated sleep (`api/save.rs`).
/// 124 = `Inventory::selected` may be `NO_SLOT` (`HOTBAR_SLOTS`, empty hands / no hotbar slot selected).
/// 125 = each quarry saves its excavation mode (`factory/quarry/dig_box.rs::QuarryMode`; older saves default to `Shaft`).
/// 126 = completed early-game quest bitmask (`quests/`, `Sim::quests`; older saves start at 0 and auto-sync).
/// 127 = the generator dispatch order and priorities (`factory/dispatch.rs`), then each player's pickup filter
/// (`pickup.rs`), end the core (older saves draw in the old fixed order and pick up everything).
/// 128 = underpass partner coordinates; old positional pairs are linked and old stock converted to pairs.
pub const SAVE_VERSION: u32 = 128;
/// The oldest format that still loads.
const OLDEST_VERSION: u32 = 1;
/// Formats only unreleased test builds of the farming update wrote, whose farm ids have moved since.
const TEST_BUILDS: std::ops::RangeInclusive<u32> = 107..=113;
const MAGIC: &[u8] = b"OCW1";
const DAMAGED: &str = "This world file is damaged and can't be loaded.";
const NEWER: &str = "This world was saved by a newer version of TekBloom. Reload the page to update.";

impl Game {
    /// The whole world as save bytes.
    pub(crate) fn save_bytes(&self) -> Vec<u8> {
        let mut w = ByteWriter::default();
        let gen = self.sim.world.generator();
        let layers = gen.layers();
        w.bytes.extend_from_slice(MAGIC);
        w.u32(SAVE_VERSION);
        w.u32(layers.ground);
        w.u32(gen.seed());
        w.u32(layers.water);
        w.u32(layers.cover);
        w.u32(layers.deposits);
        self.sim.write_state(&mut w);
        w.u8(self.local.0);
        w.count(self.bodies.len());
        for body in &self.bodies {
            w.bool(body.is_some());
            if let Some(body) = body {
                body.write_state(&mut w);
            }
        }
        self.items.write_state(&mut w);
        w.u64(self.play_ticks);
        w.bytes
    }

    /// A game from save bytes, or why it can't be loaded, in words for the player.
    pub(crate) fn from_save(bytes: &[u8], view_radius: u32) -> Result<Game, String> {
        let mut r = ByteReader::new(bytes);
        if r.bytes(MAGIC.len()) != Some(MAGIC) {
            return Err("This is not an TekBloom world file.".into());
        }
        let (Some(version), Some(worldgen)) = (r.u32(), r.u32()) else { return Err(DAMAGED.into()) };
        if version > SAVE_VERSION || worldgen > WORLDGEN_VERSION {
            return Err(NEWER.into());
        }
        if version < OLDEST_VERSION {
            return Err("This world was saved by an older version of TekBloom that can't be loaded any more.".into());
        }
        if TEST_BUILDS.contains(&version) {
            return Err(
                "This world was saved by a test build of the farming update and can't be loaded any more.".into()
            );
        }
        if worldgen == 0 {
            return Err(DAMAGED.into());
        }
        let Some(seed) = r.u32() else { return Err(DAMAGED.into()) };
        let layers = if version >= LAYERS_SAVED {
            let (Some(water), Some(cover), Some(deposits)) = (r.u32(), r.u32(), r.u32()) else {
                return Err(DAMAGED.into());
            };
            Layers { ground: worldgen, water, cover, deposits }
        } else {
            Layers::uniform(worldgen)
        };
        if layers.any_newer() {
            return Err(NEWER.into());
        }
        if layers.any_zero() {
            return Err(DAMAGED.into());
        }
        r.version = version;
        let at = r.clone();
        read_game(&mut r, seed, layers, view_radius)
            .or_else(|| {
                // A save 89 written while the water wheel rework was unreleased (local builds of 2026-11-26) ended each pipe,
                // pump and outlet with its stream level; read such a file once more that way.
                let mut r = at.clone();
                r.pipe_level_byte = version == 89;
                r.pipe_level_byte.then(|| read_game(&mut r, seed, layers, view_radius)).flatten()
            })
            .or_else(|| {
                // A save 92 written by an unreleased local Site Grader prototype had 12 output slots and v2 grader bytes.
                let mut r = at.clone();
                r.grader_v2_layout = version == 92;
                r.grader_v2_layout.then(|| read_game(&mut r, seed, layers, view_radius)).flatten()
            })
            .ok_or_else(|| DAMAGED.into())
    }
}

fn read_game(r: &mut ByteReader, seed: u32, layers: Layers, view_radius: u32) -> Option<Game> {
    let mut g = Game::with_generator(WorldGen::with_layers(seed, layers), view_radius);
    g.sim.read_state(r)?;
    g.local = PlayerId(r.u8()?);
    let bodies = r.count()?;
    if bodies > 256 {
        return None;
    }
    g.bodies.clear();
    for _ in 0..bodies {
        let present = r.bool()?;
        g.bodies.push(if present { Some(Player::read_state(r)?) } else { None });
    }
    g.items = Items::read_state(r)?;
    g.play_ticks = if r.version >= 123 { r.u64()? } else { g.sim.tick };
    // The local player must exist in the core and as a body, and nothing may follow.
    let local_body = g.bodies.get(g.local.0 as usize).is_some_and(Option::is_some);
    if !r.is_done() || !local_body || g.sim.player(g.local).is_none() {
        return None;
    }
    g.prev_eye = g.body().eye();
    g.render_eye = g.prev_eye;
    Some(g)
}

#[cfg(test)]
mod tests;
