//! Item registry: `ItemId` and one `ItemDef` per item (name, stack size, look, the block it places).
//!
//! Invariants: ids below 256 are the blocks with the same number, and their rows are derived from
//! `block::BLOCK_DEFS`, so block ids and old saves stay valid items. Non-block items start at 256
//! (`EXTRA`, in id order). Block ids are `u16`: a block of 256 or more is an `EXTRA` row that places it,
//! paired with it in `WIDE_BLOCK_ITEMS` (`ItemId::block` and `as_block` read the pairs). `ItemId::NONE` (air) is "no item". Every item is drawn as a box with three
//! texture layers (top, side, bottom) and proportions `size`: blocks are full cubes. Manufactured
//! loose items and HUD icons additionally use the presentation-only assemblies in `item_models`.
//!
//! To add an item: an id constant (append, never renumber; ids are saved) and its `EXTRA` row, plus a
//! texture layer in `block::tex` with its pattern in `textures::pixel` if it needs a new look.

use crate::block::{self, tex, BlockId, AIR, BLOCK_COUNT, FACE_BOTTOM, FACE_SIDE, FACE_TOP};
use crate::tools::{DEVICE_TIER, IRON_TIER, STEEL_TIER, STONE_TIER};

mod later;
mod rows;
pub use later::*;
use rows::*;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct ItemId(pub u16);

impl ItemId {
    pub const NONE: ItemId = ItemId(AIR);

    /// The item that is the block `b`: the same number below 256, else its row of `WIDE_BLOCK_ITEMS`
    /// (`NONE` for a wide block with no item, like water).
    pub const fn block(b: BlockId) -> ItemId {
        if b < 256 {
            return ItemId(b);
        }
        let mut i = 0;
        while i < WIDE_BLOCK_ITEMS.len() {
            if WIDE_BLOCK_ITEMS[i].0 == b {
                return WIDE_BLOCK_ITEMS[i].1;
            }
            i += 1;
        }
        ItemId::NONE
    }

    /// The block this item *is* (the inverse of [`ItemId::block`]): not what it places, which is
    /// [`ItemId::places`]. `None` for every other item.
    pub fn as_block(self) -> Option<BlockId> {
        if self.0 < 256 {
            return Some(self.0);
        }
        WIDE_BLOCK_ITEMS.iter().find(|&&(_, item)| item == self).map(|&(b, _)| b)
    }

    /// The block this item puts into the world, if it can be placed. Every tier of a tiered machine
    /// places its family's block (`factory/tiers.rs`).
    pub fn places(self) -> Option<BlockId> {
        if let Some((block, _)) = crate::factory::tiers::placed_by(self) {
            return Some(block);
        }
        def(self).map(|d| d.places).filter(|&b| b != AIR)
    }

    /// A real item (not `NONE`, and in the table).
    pub fn is_valid(self) -> bool {
        self != ItemId::NONE && def(self).is_some()
    }
}

impl From<BlockId> for ItemId {
    fn from(b: BlockId) -> ItemId {
        ItemId::block(b)
    }
}

pub const IRON_INGOT: ItemId = ItemId(256);
pub const COPPER_INGOT: ItemId = ItemId(257);
pub const IRON_PLATE: ItemId = ItemId(258);
pub const IRON_ROD: ItemId = ItemId(259);
pub const SCREW: ItemId = ItemId(260);
pub const COPPER_WIRE: ItemId = ItemId(261);
/// The White Science Pack. Science packs wear their ring's tier colour (`tier_palette::PACK_LAYERS`); the identifiers keep
/// the colours they were first painted in (red, violet).
pub const RED_PACK: ItemId = ItemId(262);
pub const GREEN_PACK: ItemId = ItemId(263);
pub const STONE_PICKAXE: ItemId = ItemId(264);
pub const STONE_AXE: ItemId = ItemId(265);
pub const STONE_SHOVEL: ItemId = ItemId(266);
pub const IRON_PICKAXE: ItemId = ItemId(267);
pub const IRON_AXE: ItemId = ItemId(268);
pub const IRON_SHOVEL: ItemId = ItemId(269);
pub const SCANNER: ItemId = ItemId(270);
pub const CORE_DRILL: ItemId = ItemId(271);
pub const STICK: ItemId = ItemId(272);
pub const GEAR: ItemId = ItemId(273);
/// Upgrade kits (`factory/upgrades.rs`), one per tier from Mk2.
pub const GREEN_KIT: ItemId = ItemId(274);
pub const QUICKLIME: ItemId = ItemId(275);
/// Mk2 of the processors (`factory/tiers.rs`): they place the Mk1 block at tier 1.
pub const SMELTER_MK2: ItemId = ItemId(276);
pub const CONSTRUCTOR_MK2: ItemId = ItemId(277);
/// Assembled from a rod, gears and wire (Assembly); blue packs, kits and later machines use it.
pub const MOTOR: ItemId = ItemId(278);
/// Steelmaking: a blast furnace's product, pressed into plates and beams by a constructor.
pub const STEEL_INGOT: ItemId = ItemId(279);
pub const STEEL_PLATE: ItemId = ItemId(280);
pub const STEEL_BEAM: ItemId = ItemId(281);
pub const STEEL_PICKAXE: ItemId = ItemId(282);
pub const STEEL_AXE: ItemId = ItemId(283);
pub const STEEL_SHOVEL: ItemId = ItemId(284);
/// Blue science (Blue Science): made by assemblers only; labs hold a slot for it.
pub const BLUE_PACK: ItemId = ItemId(285);
/// The kit that raises machines to Mk3 (blue stripe).
pub const BLUE_KIT: ItemId = ItemId(286);
/// Mk3 of belts, miners, smelters and constructors, and Mk2 and Mk3 of the multi-block machines
/// (`factory/tiers.rs`): each places its family's block at that tier.
pub const BELT_MK3: ItemId = ItemId(287);
pub const MINER_MK3: ItemId = ItemId(288);
pub const SMELTER_MK3: ItemId = ItemId(289);
pub const CONSTRUCTOR_MK3: ItemId = ItemId(290);
pub const ASSEMBLER_MK2: ItemId = ItemId(291);
pub const ASSEMBLER_MK3: ItemId = ItemId(292);
pub const BLAST_FURNACE_MK2: ItemId = ItemId(293);
pub const BLAST_FURNACE_MK3: ItemId = ItemId(294);
/// Mk2 and Mk3 of poles, boxes, pumps, quarries and labs, and Mk2 of the generator (same rule).
pub const POLE_MK2: ItemId = ItemId(295);
pub const POLE_MK3: ItemId = ItemId(296);
pub const BOX_MK2: ItemId = ItemId(297);
pub const BOX_MK3: ItemId = ItemId(298);
pub const PUMP_MK2: ItemId = ItemId(299);
pub const PUMP_MK3: ItemId = ItemId(300);
pub const QUARRY_MK2: ItemId = ItemId(301);
pub const QUARRY_MK3: ItemId = ItemId(302);
pub const LAB_MK2: ItemId = ItemId(303);
pub const LAB_MK3: ItemId = ItemId(304);
pub const GENERATOR_MK2: ItemId = ItemId(305);
/// Ore a crusher makes (Ore Crushing): it smelts to an ingot a piece, so an ore gives one and a half.
pub const CRUSHED_IRON: ItemId = ItemId(306);
pub const CRUSHED_COPPER: ItemId = ItemId(307);
/// Electronics: silicon from an arc furnace, and the circuit an assembler makes from it.
pub const SILICON: ItemId = ItemId(308);
pub const CIRCUIT: ItemId = ItemId(309);
/// The Purple Science Pack: made by assemblers only; labs hold a fourth slot for it. The Purple Kit raises machines to
/// Mk4 (`factory/upgrades.rs`).
pub const VIOLET_PACK: ItemId = ItemId(310);
pub const VIOLET_KIT: ItemId = ItemId(311);
/// Mk4 of belts, miners, processors, poles and labs (`factory/tiers.rs`): each places its family's block at tier 3.
pub const BELT_MK4: ItemId = ItemId(312);
pub const MINER_MK4: ItemId = ItemId(313);
pub const SMELTER_MK4: ItemId = ItemId(314);
pub const CONSTRUCTOR_MK4: ItemId = ItemId(315);
pub const ASSEMBLER_MK4: ItemId = ItemId(316);
pub const BLAST_FURNACE_MK4: ItemId = ItemId(317);
pub const POLE_MK4: ItemId = ItemId(318);
pub const LAB_MK4: ItemId = ItemId(319);
/// Advanced Scanning: a scanner that lists deposits twice as far (`prospect.rs`).
pub const SCANNER_MK2: ItemId = ItemId(320);
/// The drone chain (Processors to Construction Drones; assembler recipes only): each part feeds the next, the drone last.
pub const PROCESSOR: ItemId = ItemId(321);
pub const SERVO: ItemId = ItemId(322);
pub const ACTUATOR: ItemId = ItemId(323);
pub const DRONE_CELL: ItemId = ItemId(324);
pub const GUIDANCE_MODULE: ItemId = ItemId(325);
pub const DRONE: ItemId = ItemId(326);
/// Drone port tiers 2 to 4 (`factory/tiers.rs`): each places the port block at its tier.
pub const DRONE_PORT_MK2: ItemId = ItemId(327);
pub const DRONE_PORT_MK3: ItemId = ItemId(328);
pub const DRONE_PORT_MK4: ItemId = ItemId(329);
/// Personal helpers (`helpers/`): a jetpack that burns coal from the pack, and a drone that fetches from boxes.
pub const JETPACK: ItemId = ItemId(330);
pub const PERSONAL_DRONE: ItemId = ItemId(331);
/// Earthworks (Milestone 8): marks terraforming sites for drone ports to work (`site_hands.rs`).
pub const PLANNER: ItemId = ItemId(332);
/// Worn gear (`equipment.rs`): one item fits one equipment slot, and none stacks.
pub const HAULER_PACK: ItemId = ItemId(333);
pub const HAULER_PACK_MK2: ItemId = ItemId(334);
pub const SPRING_BOOTS: ItemId = ItemId(335);
pub const SERVO_BOOTS: ItemId = ItemId(336);
pub const EXO_FRAME: ItemId = ItemId(337);
pub const MINING_RIG: ItemId = ItemId(338);
/// Aluminium (Bauxite Processing): crushed bauxite, the cell's ingot, the plate pressed from it and the battery.
pub const CRUSHED_BAUXITE: ItemId = ItemId(339);
pub const ALUMINIUM_INGOT: ItemId = ItemId(340);
pub const ALUMINIUM_PLATE: ItemId = ItemId(341);
pub const BATTERY: ItemId = ItemId(342);
/// Trains (the Trains tech): a locomotive, put on a rail node (`factory/trains.rs`).
pub const LOCOMOTIVE: ItemId = ItemId(343);
/// A wagon (the Freight tech), coupled behind a locomotive: a box's worth of slots, loaded at docks.
pub const WAGON: ItemId = ItemId(344);
/// A rail signal (the Freight tech), put on a rail node: one train at a time in the track between signals.
pub const RAIL_SIGNAL: ItemId = ItemId(345);
/// The hover pack (the Hover Pack tech): kept in the pack, charged near a power pole (`helpers/`).
pub const HOVER_PACK: ItemId = ItemId(346);
/// A cargo drone (the Cargo Drones tech): kept in a drone port, it flies loads to another port (`drones/cargo.rs`).
pub const CARGO_DRONE: ItemId = ItemId(347);
/// Each wood's logs after the oak's (`wood.rs` order: birch, pine, palm, cherry, baobab, acacia, redwood, eucalyptus),
/// then bamboo: what a felled tree drops (`sim/felling.rs`).
pub const FIRST_WOOD_LOG: ItemId = ItemId(FORESTER_MK3.0 + 1);
/// Stack size of every item except tools (whose stack is their uses: tools.rs).
pub const MAX_STACK: u32 = 64;

pub struct ItemDef {
    pub name: &'static str,
    /// Most items one slot holds.
    pub stack: u32,
    /// Texture layers of its model and icon: top, side, bottom.
    pub tex: [u16; 3],
    /// Model proportions (x, y, z); 1.0 on every axis is a full cube.
    pub size: [f32; 3],
    /// The block it places, or `AIR`.
    pub places: BlockId,
}

/// Whether `id` is a fluid barrel (one of the drums).
pub fn is_barrel(id: ItemId) -> bool {
    def(id).is_some_and(|d| d.size == BARREL_SIZE)
}

/// Looks up an item; `None` for ids in neither table.
#[inline]
pub fn def(id: ItemId) -> Option<&'static ItemDef> {
    let i = id.0 as usize;
    if i < 256 {
        BLOCK_ITEMS.get(i)
    } else {
        EXTRA.get(i - 256)
    }
}

pub fn name(id: ItemId) -> &'static str {
    def(id).map_or("", |d| d.name)
}

/// Most of `id` one slot holds (unknown items: [`MAX_STACK`]).
#[inline]
pub fn stack_size(id: ItemId) -> u32 {
    def(id).map_or(MAX_STACK, |d| d.stack)
}

/// Blocks with ids of 256 and up and the item each is. Item ids stay dense (the tables are `0..ITEM_COUNT`), so
/// such an item is an ordinary `EXTRA` row whose `places` is the block; list the pair here, in block order.
pub const WIDE_BLOCK_ITEMS: [(BlockId, ItemId); 42] = [
    (block::GAS_WELL, GAS_WELL_ITEM),
    (block::WELLHEAD_SEPARATOR, WELLHEAD_SEPARATOR_ITEM),
    (block::GAS_PLANT, GAS_PLANT_ITEM),
    (block::GAS_TURBINE, GAS_TURBINE_ITEM),
    (block::STEAM_REFORMER, STEAM_REFORMER_ITEM),
    (block::THUMPER, THUMPER_ITEM),
    (block::GLASS_KILN, GLASS_KILN_ITEM),
    (block::CLAY, CLAY_ITEM),
    (block::KAOLIN, KAOLIN_ITEM),
    (block::CLAY_BRICKS, CLAY_BRICKS_ITEM),
    (block::TERRACOTTA, TERRACOTTA_ITEM),
    (block::PORCELAIN, PORCELAIN_ITEM),
    (block::TURQUOISE_TILES, TURQUOISE_TILES_ITEM),
    (block::AMBER_TILES, AMBER_TILES_ITEM),
    (block::ELEVATOR_ANCHOR, ELEVATOR_ANCHOR_ITEM),
    (block::WEATHER_STATION, WEATHER_STATION_ITEM),
    (block::SITE_GRADER, SITE_GRADER_ITEM),
    (block::ROPE, ROPE_ITEM),
    (block::ICE, ICE_ITEM),
    (block::PLACED_BIRCH_LOG, ItemId(FIRST_WOOD_LOG.0)),
    (block::PLACED_PINE_LOG, ItemId(FIRST_WOOD_LOG.0 + 1)),
    (block::PLACED_PALM_LOG, ItemId(FIRST_WOOD_LOG.0 + 2)),
    (block::PLACED_CHERRY_LOG, ItemId(FIRST_WOOD_LOG.0 + 3)),
    (block::PLACED_BAOBAB_LOG, ItemId(FIRST_WOOD_LOG.0 + 4)),
    (block::PLACED_ACACIA_LOG, ItemId(FIRST_WOOD_LOG.0 + 5)),
    (block::PLACED_REDWOOD_LOG, ItemId(FIRST_WOOD_LOG.0 + 6)),
    (block::PLACED_EUCALYPTUS_LOG, ItemId(FIRST_WOOD_LOG.0 + 7)),
    (block::PLACED_BAMBOO, ItemId(FIRST_WOOD_LOG.0 + 8)),
    (block::POWER_BELT, POWER_BELT_ITEM),
    (block::MILL, MILL_ITEM),
    (block::BAKERY, BAKERY_ITEM),
    (block::OIL_PRESS, OIL_PRESS_ITEM),
    (block::GRAIN_SILO, GRAIN_SILO_ITEM),
    (block::FARM_DEPOT, FARM_DEPOT_ITEM),
    (block::SPRINKLER, SPRINKLER_ITEM),
    (block::POWER_BREAKER, POWER_BREAKER_ITEM),
    (block::GROW_LIGHT, GROW_LIGHT_ITEM),
    (block::HEATER, HEATER_ITEM),
    (block::PASTURE_GATE, PASTURE_GATE_ITEM),
    (block::WOOD_FENCE, WOOD_FENCE_ITEM),
    (block::DAIRY, DAIRY_ITEM),
    (block::ABATTOIR, ABATTOIR_ITEM),
];

/// How many item ids there are: the table is `0..ITEM_COUNT`, blocks then `EXTRA`.
pub const ITEM_COUNT: usize = 256 + EXTRA.len();

const EXTRA: [ItemDef; 268] = [
    ingot("Iron Ingot", tex::IRON_INGOT),
    ingot("Copper Ingot", tex::COPPER_INGOT),
    part("Iron Plate", tex::IRON_PLATE, [0.85, 0.14, 0.85]),
    part("Iron Rod", tex::IRON_ROD, [1.0, 0.2, 0.2]),
    part("Screws", tex::SCREW, [0.35, 0.35, 0.35]),
    part("Copper Wire", tex::COPPER_WIRE, [0.6, 0.4, 0.6]),
    part("White Science Pack", tex::RED_PACK, [0.4, 0.6, 0.4]),
    part("Green Science Pack", tex::GREEN_PACK, [0.4, 0.6, 0.4]),
    tool("Stone Pickaxe", tex::STONE_PICKAXE, &STONE_TIER),
    tool("Stone Axe", tex::STONE_AXE, &STONE_TIER),
    tool("Stone Shovel", tex::STONE_SHOVEL, &STONE_TIER),
    tool("Iron Pickaxe", tex::IRON_PICKAXE, &IRON_TIER),
    tool("Iron Axe", tex::IRON_AXE, &IRON_TIER),
    tool("Iron Shovel", tex::IRON_SHOVEL, &IRON_TIER),
    tool("Scanner", tex::SCANNER, &DEVICE_TIER),
    tool("Core Drill", tex::CORE_DRILL, &DEVICE_TIER),
    part("Stick", tex::STICK, [1.0, 0.14, 0.14]),
    part("Gear", tex::GEAR, [0.8, 0.2, 0.8]),
    part("Green Kit", tex::kit_paint(1), KIT),
    part("Quicklime", tex::QUICKLIME, [0.6, 0.4, 0.6]),
    machine("Smelter Mk2", [tex::SMELTER_TOP, tex::SMELTER_SIDE, tex::SMELTER_TOP]),
    machine("Constructor Mk2", [tex::CONSTRUCTOR_TOP, tex::CONSTRUCTOR_SIDE, tex::FRAME]),
    part("Motor", tex::MOTOR, [0.8, 0.55, 0.5]),
    ingot("Steel Ingot", tex::STEEL_INGOT),
    part("Steel Plate", tex::STEEL_PLATE, [0.85, 0.14, 0.85]),
    part("Steel Beam", tex::STEEL_BEAM, [1.0, 0.3, 0.3]),
    tool("Steel Pickaxe", tex::STEEL_PICKAXE, &STEEL_TIER),
    tool("Steel Axe", tex::STEEL_AXE, &STEEL_TIER),
    tool("Steel Shovel", tex::STEEL_SHOVEL, &STEEL_TIER),
    part("Blue Science Pack", tex::BLUE_PACK, [0.4, 0.6, 0.4]),
    part("Blue Kit", tex::kit_paint(2), KIT),
    machine("Belt Mk3", [tex::BELT_MK3_TOP, tex::FRAME, tex::FRAME]),
    machine("Miner Mk3", [tex::MINER_TOP, tex::MINER_MK3_SIDE, tex::FRAME]),
    machine("Smelter Mk3", [tex::SMELTER_TOP, tex::SMELTER_SIDE, tex::SMELTER_TOP]),
    machine("Constructor Mk3", [tex::CONSTRUCTOR_TOP, tex::CONSTRUCTOR_SIDE, tex::FRAME]),
    machine("Assembler Mk2", [tex::ASSEMBLER_TOP, tex::ASSEMBLER_SIDE, tex::FRAME]),
    machine("Assembler Mk3", [tex::ASSEMBLER_TOP, tex::ASSEMBLER_SIDE, tex::FRAME]),
    machine("Blast Furnace Mk2", [tex::BLAST_TOP, tex::BLAST_SIDE, tex::FRAME]),
    machine("Blast Furnace Mk3", [tex::BLAST_TOP, tex::BLAST_SIDE, tex::FRAME]),
    machine("Power Pole Mk2", [tex::FRAME, tex::POLE_SIDE, tex::FRAME]),
    machine("Power Pole Mk3", [tex::FRAME, tex::POLE_SIDE, tex::FRAME]),
    machine("Storage Box Mk2", [tex::BOX_TOP, tex::BOX_SIDE, tex::BOX_TOP]),
    machine("Storage Box Mk3", [tex::BOX_TOP, tex::BOX_SIDE, tex::BOX_TOP]),
    machine("Pump Mk2", [tex::STEEL, tex::GENERATOR_SIDE, tex::FRAME]),
    machine("Pump Mk3", [tex::STEEL, tex::GENERATOR_SIDE, tex::FRAME]),
    machine("Quarry Mk2", [tex::STEEL, tex::MINER_MK2_SIDE, tex::FRAME]),
    machine("Quarry Mk3", [tex::STEEL, tex::MINER_MK2_SIDE, tex::FRAME]),
    machine("Research Lab Mk2", [tex::LAB_TOP, tex::LAB_SIDE, tex::FRAME]),
    machine("Research Lab Mk3", [tex::LAB_TOP, tex::LAB_SIDE, tex::FRAME]),
    machine("Coal Generator Mk2", [tex::GENERATOR_TOP, tex::GENERATOR_SIDE, tex::FRAME]),
    part("Crushed Iron", tex::CRUSHED_IRON, [0.6, 0.4, 0.6]),
    part("Crushed Copper", tex::CRUSHED_COPPER, [0.6, 0.4, 0.6]),
    ingot("Silicon", tex::SILICON),
    part("Circuit", tex::CIRCUIT, [0.7, 0.1, 0.7]),
    part("Purple Science Pack", tex::VIOLET_PACK, [0.4, 0.6, 0.4]),
    part("Purple Kit", tex::kit_paint(3), KIT),
    machine("Belt Mk4", [tex::BELT_MK4_TOP, tex::FRAME, tex::FRAME]),
    machine("Miner Mk4", [tex::MINER_TOP, tex::MINER_MK4_SIDE, tex::FRAME]),
    machine("Smelter Mk4", [tex::SMELTER_TOP, tex::SMELTER_SIDE, tex::SMELTER_TOP]),
    machine("Constructor Mk4", [tex::CONSTRUCTOR_TOP, tex::CONSTRUCTOR_SIDE, tex::FRAME]),
    machine("Assembler Mk4", [tex::ASSEMBLER_TOP, tex::ASSEMBLER_SIDE, tex::FRAME]),
    machine("Blast Furnace Mk4", [tex::BLAST_TOP, tex::BLAST_SIDE, tex::FRAME]),
    machine("Power Pole Mk4", [tex::FRAME, tex::POLE_SIDE, tex::FRAME]),
    machine("Research Lab Mk4", [tex::LAB_TOP, tex::LAB_SIDE, tex::FRAME]),
    tool("Scanner Mk2", tex::SCANNER_MK2, &DEVICE_TIER),
    part("Processor", tex::PROCESSOR, [0.6, 0.12, 0.6]),
    part("Servo", tex::SERVO, [0.55, 0.4, 0.4]),
    part("Actuator", tex::ACTUATOR, [0.8, 0.4, 0.4]),
    part("Drone Cell", tex::DRONE_CELL, [0.5, 0.6, 0.35]),
    part("Guidance Module", tex::GUIDANCE, [0.55, 0.1, 0.55]),
    part("Drone", tex::DRONE, [0.8, 0.3, 0.8]),
    machine("Drone Port Mk2", [tex::DRONE_PORT_TOP, tex::DRONE_PORT_SIDE, tex::FRAME]),
    machine("Drone Port Mk3", [tex::DRONE_PORT_TOP, tex::DRONE_PORT_SIDE, tex::FRAME]),
    machine("Drone Port Mk4", [tex::DRONE_PORT_TOP, tex::DRONE_PORT_SIDE, tex::FRAME]),
    device("Coal Jetpack", tex::JETPACK, [0.5, 0.66, 0.4]),
    device("Personal Drone", tex::PERSONAL_DRONE, [0.6, 0.25, 0.6]),
    device("Planner", tex::PLANNER, [0.6, 0.7, 0.12]),
    device("Hauler Pack", tex::HAULER_PACK, PACK),
    device("Hauler Pack Mk2", tex::HAULER_PACK_MK2, PACK),
    device("Spring Boots", tex::SPRING_BOOTS, BOOTS),
    device("Servo Boots", tex::SERVO_BOOTS, BOOTS),
    device("Exo Frame", tex::EXO_FRAME, [0.6, 0.95, 0.4]),
    device("Mining Rig", tex::MINING_RIG, [0.7, 0.62, 0.4]),
    part("Crushed Bauxite", tex::CRUSHED_BAUXITE, [0.6, 0.4, 0.6]),
    ingot("Aluminium Ingot", tex::ALUMINIUM_INGOT),
    part("Aluminium Plate", tex::ALUMINIUM_PLATE, [0.85, 0.14, 0.85]),
    part("Battery", tex::BATTERY, [0.4, 0.6, 0.4]),
    ItemDef { name: "Locomotive", stack: 8, tex: [tex::LOCOMOTIVE; 3], size: [0.9, 0.47, 0.4], places: AIR },
    ItemDef { name: "Wagon", stack: 8, tex: [tex::WAGON; 3], size: [0.9, 0.37, 0.4], places: AIR },
    ItemDef { name: "Rail Signal", stack: 64, tex: [tex::SIGNAL; 3], size: [0.4, 0.8, 0.4], places: AIR },
    device("Hover Pack", tex::HOVER_PACK, [0.8, 0.5, 0.4]),
    part("Cargo Drone", tex::CARGO_DRONE, [0.8, 0.55, 0.8]),
    barrel("Empty Barrel", tex::EMPTY_BARREL),
    barrel("Crude Oil Barrel", tex::CRUDE_BARREL),
    barrel("Naphtha Barrel", tex::NAPHTHA_BARREL),
    barrel("Diesel Barrel", tex::DIESEL_BARREL),
    barrel("Heavy Oil Barrel", tex::HEAVY_OIL_BARREL),
    part("Sulfur", tex::SULFUR, [0.6, 0.4, 0.6]),
    part("Plastic", tex::PLASTIC, [0.85, 0.12, 0.6]),
    barrel("Acid Barrel", tex::ACID_BARREL),
    barrel("Lubricant Barrel", tex::LUBRICANT_BARREL),
    barrel("Hydrogen Barrel", tex::HYDROGEN_BARREL),
    barrel("Oxygen Barrel", tex::OXYGEN_BARREL),
    part("Washed Iron", tex::WASHED_IRON, [0.6, 0.4, 0.6]),
    part("Washed Copper", tex::WASHED_COPPER, [0.6, 0.4, 0.6]),
    part("Washed Bauxite", tex::WASHED_BAUXITE, [0.6, 0.4, 0.6]),
    machine("Research Center Mk2", [tex::LAB_TOP, tex::LAB_SIDE, tex::FRAME]),
    machine("Research Center Mk3", [tex::LAB_TOP, tex::LAB_SIDE, tex::FRAME]),
    machine("Research Center Mk4", [tex::LAB_TOP, tex::LAB_SIDE, tex::FRAME]),
    part("Fuel Cell", tex::FUEL_CELL, [0.35, 0.8, 0.35]),
    part("Gold Science Pack", tex::GOLD_PACK, [0.4, 0.6, 0.4]),
    part("Gold Kit", tex::kit_paint(4), KIT),
    machine("Miner Mk5", [tex::MINER_TOP, tex::MINER_MK5_SIDE, tex::FRAME]),
    machine("Smelter Mk5", [tex::SMELTER_TOP, tex::SMELTER_SIDE, tex::SMELTER_TOP]),
    machine("Constructor Mk5", [tex::CONSTRUCTOR_TOP, tex::CONSTRUCTOR_SIDE, tex::FRAME]),
    machine("Assembler Mk5", [tex::ASSEMBLER_TOP, tex::ASSEMBLER_SIDE, tex::FRAME]),
    machine("Blast Furnace Mk5", [tex::BLAST_TOP, tex::BLAST_SIDE, tex::FRAME]),
    machine("Drone Port Mk5", [tex::DRONE_PORT_TOP, tex::DRONE_PORT_SIDE, tex::FRAME]),
    machine("Research Center Mk5", [tex::LAB_TOP, tex::LAB_SIDE, tex::FRAME]),
    machine("Underpass Mk2", [tex::FAST_BELT_TOP, tex::UNDERPASS_IN_SIDE, tex::FRAME]),
    machine("Underpass Mk3", [tex::BELT_MK3_TOP, tex::UNDERPASS_IN_SIDE, tex::FRAME]),
    machine("Underpass Mk4", [tex::BELT_MK4_TOP, tex::UNDERPASS_IN_SIDE, tex::FRAME]),
    ItemDef { name: "Recycling Coin", stack: COIN_STACK, tex: [tex::COIN; 3], size: [0.6, 0.1, 0.6], places: AIR },
    barrel("Pure Water Barrel", tex::PURE_WATER_BARREL),
    part("Wafer", tex::WAFER, [0.7, 0.08, 0.7]),
    part("AI Accelerator", tex::ACCELERATOR, [0.8, 0.12, 0.6]),
    device("Hauler Pack Mk3", tex::HAULER_PACK_MK3, PACK),
    device("Hauler Pack Mk4", tex::HAULER_PACK_MK4, PACK),
    device("Hauler Pack Mk5", tex::HAULER_PACK_MK5, PACK),
    device("Work Gloves Mk5", tex::CRAFT_GLOVES, [0.5, 0.8, 0.2]),
    part("Light Frame", tex::LIGHT_FRAME, [0.85, 0.3, 0.85]),
    part("Rocket Engine", tex::ROCKET_ENGINE, [0.7, 0.8, 0.7]),
    part("Fuel Tank", tex::FUEL_TANK, [0.6, 0.85, 0.6]),
    part("Avionics", tex::AVIONICS, [0.7, 0.14, 0.7]),
    barrel("Rocket Fuel Barrel", tex::ROCKET_FUEL_BARREL),
    part("Survey Satellite", tex::SURVEY_SATELLITE, [0.9, 0.5, 0.9]),
    part("Comms Satellite", tex::COMMS_SATELLITE, [0.9, 0.5, 0.9]),
    part("Power Satellite", tex::POWER_SATELLITE, [0.9, 0.5, 0.9]),
    part("Science Satellite", tex::SCIENCE_SATELLITE, [0.9, 0.5, 0.9]),
    part("Drop Pod", tex::DROP_POD, [0.8, 0.9, 0.8]),
    part("Scrap Metal", tex::SCRAP, [0.6, 0.3, 0.6]),
    device("Telescope", tex::MAT_BRASS, [0.9, 0.3, 0.3]),
    device("Bladerang", tex::STEEL, [0.75, 0.08, 0.75]),
    machine("Forester Mk2", [tex::FRAME, tex::LOG_SIDE, tex::FRAME]),
    machine("Forester Mk3", [tex::FRAME, tex::LOG_SIDE, tex::FRAME]),
    log("Birch Log", tex::BIRCH_SIDE, block::PLACED_BIRCH_LOG),
    log("Pine Log", tex::PINE_SIDE, block::PLACED_PINE_LOG),
    log("Palm Log", tex::PALM_SIDE, block::PLACED_PALM_LOG),
    log("Cherry Log", tex::CHERRY_SIDE, block::PLACED_CHERRY_LOG),
    log("Baobab Log", tex::BAOBAB_SIDE, block::PLACED_BAOBAB_LOG),
    log("Acacia Log", tex::ACACIA_SIDE, block::PLACED_ACACIA_LOG),
    log("Redwood Log", tex::REDWOOD_SIDE, block::PLACED_REDWOOD_LOG),
    log("Eucalyptus Log", tex::EUCALYPTUS_SIDE, block::PLACED_EUCALYPTUS_LOG),
    ItemDef { size: [0.3, 1.0, 0.3], ..log("Bamboo", tex::BAMBOO_SIDE, block::PLACED_BAMBOO) },
    machine("Storage Box Mk4", [tex::BOX_TOP, tex::BOX_SIDE, tex::BOX_TOP]),
    machine("Storage Box Mk5", [tex::BOX_TOP, tex::BOX_SIDE, tex::BOX_TOP]),
    machine("Pumpjack Mk2", [tex::PUMPJACK_TOP, tex::PUMPJACK_SIDE, tex::FRAME]),
    device("X-ray Goggles", tex::XRAY_GOGGLES, [0.8, 0.3, 0.5]),
    part("Red Pigment", tex::PIGMENT_RED, [0.6, 0.4, 0.6]),
    part("Green Pigment", tex::PIGMENT_GREEN, [0.6, 0.4, 0.6]),
    part("Black Pigment", tex::PIGMENT_BLACK, [0.6, 0.4, 0.6]),
    part("White Pigment", tex::PIGMENT_WHITE, [0.6, 0.4, 0.6]),
    part("Yellow Pigment", tex::PIGMENT_YELLOW, [0.6, 0.4, 0.6]),
    part("Blue Pigment", tex::tint_layer(0), [0.6, 0.4, 0.6]),
    part("Orange Pigment", tex::tint_layer(1), [0.6, 0.4, 0.6]),
    part("Purple Pigment", tex::tint_layer(2), [0.6, 0.4, 0.6]),
    part("Cyan Pigment", tex::tint_layer(3), [0.6, 0.4, 0.6]),
    part("Lime Pigment", tex::tint_layer(4), [0.6, 0.4, 0.6]),
    part("Pink Pigment", tex::tint_layer(5), [0.6, 0.4, 0.6]),
    part("Sky Pigment", tex::tint_layer(6), [0.6, 0.4, 0.6]),
    part("Grey Pigment", tex::tint_layer(7), [0.6, 0.4, 0.6]),
    part("Brown Pigment", tex::tint_layer(8), [0.6, 0.4, 0.6]),
    part("Maroon Pigment", tex::tint_layer(9), [0.6, 0.4, 0.6]),
    part("Navy Pigment", tex::tint_layer(10), [0.6, 0.4, 0.6]),
    barrel("Raw Gas Barrel", tex::RAW_GAS_BARREL),
    barrel("Methane Barrel", tex::METHANE_BARREL),
    barrel("Ethane Barrel", tex::ETHANE_BARREL),
    barrel("LPG Barrel", tex::LPG_BARREL),
    barrel("Ethylene Barrel", tex::ETHYLENE_BARREL),
    wide_machine("Gas Well", [tex::GAS_WELL_TOP, tex::GAS_WELL_SIDE, tex::FRAME], block::GAS_WELL),
    wide_machine(
        "Wellhead Separator",
        [tex::SEPARATOR_TOP, tex::SEPARATOR_SIDE, tex::FRAME],
        block::WELLHEAD_SEPARATOR,
    ),
    wide_machine("Gas Plant", [tex::GAS_PLANT_TOP, tex::GAS_PLANT_SIDE, tex::FRAME], block::GAS_PLANT),
    wide_machine("Gas Turbine", [tex::GAS_TURBINE_TOP, tex::GAS_TURBINE_SIDE, tex::FRAME], block::GAS_TURBINE),
    wide_machine("Steam Reformer", [tex::REFORMER_TOP, tex::REFORMER_SIDE, tex::FRAME], block::STEAM_REFORMER),
    part("Charcoal", tex::CHARCOAL, [0.55, 0.35, 0.55]),
    device("Flamethrower", tex::FLAMETHROWER, [0.9, 0.35, 0.28]),
    wide_machine("Seismic Thumper", [tex::THUMPER_TOP, tex::THUMPER_SIDE, tex::FRAME], block::THUMPER),
    machine("Seismic Thumper Mk2", [tex::THUMPER_TOP, tex::THUMPER_SIDE, tex::FRAME]),
    machine("Seismic Thumper Mk3", [tex::THUMPER_TOP, tex::THUMPER_SIDE, tex::FRAME]),
    wide_machine("Glass Kiln", [tex::KILN_TOP, tex::KILN_SIDE, tex::FRAME], block::GLASS_KILN),
    device("Paint Sprayer", tex::PAINT_SPRAYER, [0.68, 0.44, 0.28]),
    device("Work Gloves", tex::WORK_GLOVES, [0.5, 0.8, 0.2]),
    device("Work Gloves Mk2", tex::WORK_GLOVES_MK2, [0.5, 0.8, 0.2]),
    device("Work Gloves Mk3", tex::WORK_GLOVES_MK3, [0.5, 0.8, 0.2]),
    device("Work Gloves Mk4", tex::WORK_GLOVES_MK4, [0.5, 0.8, 0.2]),
    wide_block("Clay", tex::CLAY, AIR),
    wide_block("Kaolin", tex::KAOLIN, AIR),
    wide_block("Clay Bricks", tex::CLAY_BRICKS, block::CLAY_BRICKS),
    wide_block("Terracotta Tiles", tex::TERRACOTTA, block::TERRACOTTA),
    wide_block("Porcelain Tiles", tex::PORCELAIN, block::PORCELAIN),
    wide_block("Turquoise Tiles", tex::TURQUOISE_TILES, block::TURQUOISE_TILES),
    wide_block("Amber Tiles", tex::AMBER_TILES, block::AMBER_TILES),
    device("Tool Belt", tex::TOOL_BELT, [0.9, 0.6, 0.2]),
    device("Tool Belt Mk2", tex::TOOL_BELT_MK2, [0.9, 0.6, 0.2]),
    device("Tool Belt Mk3", tex::TOOL_BELT_MK3, [0.9, 0.6, 0.2]),
    device("Tool Belt Mk4", tex::TOOL_BELT_MK4, [0.9, 0.6, 0.2]),
    device("Tool Belt Mk5", tex::TOOL_BELT_MK5, [0.9, 0.6, 0.2]),
    wide_machine("Elevator Anchor", [tex::STEEL, tex::CONCRETE, tex::FRAME], block::ELEVATOR_ANCHOR),
    wide_machine("Weather Station", [tex::PIGMENT_WHITE, tex::STEEL, tex::FRAME], block::WEATHER_STATION),
    wide_machine("Site Grader", [tex::GRADER_YELLOW, tex::GRADER_LOUVRE, tex::GRADER_TREAD], block::SITE_GRADER),
    device("Headlamp", tex::LAMP, [0.7, 0.3, 0.5]),
    wide_block("Rope", tex::ROPE, block::ROPE),
    device("Line Hook", tex::MAT_GUNMETAL, [0.5, 0.8, 0.3]),
    wide_block("Ice", tex::ICE, block::ICE),
    ItemDef { name: "Pallet Jack", stack: 4, tex: [tex::MAT_EMBER; 3], size: [0.86, 0.56, 0.62], places: AIR },
    ItemDef {
        name: "Electric Forklift",
        stack: 4,
        tex: [tex::GRADER_YELLOW; 3],
        size: [0.86, 0.88, 0.72],
        places: AIR,
    },
    machine("Belt Lift Mk2", [tex::FRAME, tex::LIFT_SIDE, tex::FRAME]),
    machine("Belt Lift Mk3", [tex::FRAME, tex::LIFT_SIDE, tex::FRAME]),
    machine("Belt Lift Mk4", [tex::FRAME, tex::LIFT_SIDE, tex::FRAME]),
    wide_machine("Power Belt", [tex::BELT_TOP, tex::COPPER_WIRE, tex::FRAME], block::POWER_BELT),
    machine("Power Belt Mk2", [tex::FAST_BELT_TOP, tex::COPPER_WIRE, tex::FRAME]),
    machine("Power Belt Mk3", [tex::BELT_MK3_TOP, tex::COPPER_WIRE, tex::FRAME]),
    machine("Power Belt Mk4", [tex::BELT_MK4_TOP, tex::COPPER_WIRE, tex::FRAME]),
    part("Barley", tex::BARLEY_GRAIN, [0.84, 0.40, 0.62]),
    part("Wheat", tex::WHEAT_GRAIN, [0.56, 0.84, 0.56]),
    part("Maize", tex::MAIZE_GRAIN, [0.75, 0.48, 0.5]),
    part("Rice", tex::RICE_GRAIN, [0.68, 0.54, 0.68]),
    part("Soybeans", tex::SOYBEANS, [0.76, 0.42, 0.62]),
    part("Potatoes", tex::POTATO, [0.68, 0.52, 0.54]),
    part("Clover Seed", tex::CLOVER_SEED, [0.62, 0.68, 0.62]),
    part("Cover Seed", tex::COVER_SEED, [0.56, 0.72, 0.56]),
    part("Straw", tex::STRAW, [0.84, 0.58, 0.58]),
    wide_machine("Grain Mill", [tex::MILL_STONE, tex::PLANKS, tex::FRAME], block::MILL),
    wide_machine("Bakery", [tex::BAKERY_BRICK, tex::BAKERY_BRICK, tex::FRAME], block::BAKERY),
    wide_machine("Oil Press", [tex::STEEL, tex::PRESS_BRASS, tex::FRAME], block::OIL_PRESS),
    part("Flour", tex::FLOUR, [0.60, 0.68, 0.60]),
    part("Bran", tex::BRAN, [0.68, 0.46, 0.68]),
    part("Bread", tex::BREAD_CRUST, [0.82, 0.44, 0.50]),
    part("Milled Rice", tex::RICE_GRAIN, [0.66, 0.58, 0.54]),
    part("Soy Oil", tex::SOY_OIL, [0.46, 0.78, 0.46]),
    part("Soymeal", tex::SOYMEAL, [0.74, 0.46, 0.58]),
    wide_machine("Grain Silo", [tex::GRAIN_SILO_ROOF, tex::GRAIN_SILO_STEEL, tex::FRAME], block::GRAIN_SILO),
    wide_machine("Farm Depot", [tex::GRAIN_SILO_ROOF, tex::TRACTOR_GREEN, tex::FRAME], block::FARM_DEPOT),
    wide_machine("Sprinkler", [tex::MAT_BRASS, tex::PIPE_WATER, tex::FRAME], block::SPRINKLER),
    wide_machine("Power Breaker", [tex::MAT_BRASS, tex::MAT_GUNMETAL, tex::FRAME], block::POWER_BREAKER),
    wide_machine("Grow Light", [tex::STEEL, tex::GROW_DIODE, tex::GROW_DIODE], block::GROW_LIGHT),
    part("Wood Ash", tex::WOOD_ASH, [0.64, 0.56, 0.64]),
    wide_machine("Greenhouse Heater", [tex::MAT_BRASS, tex::STEEL, tex::MAT_GUNMETAL], block::HEATER),
    wide_machine("Pasture Gate", [tex::MAT_BRASS, tex::PLANKS, tex::FRAME], block::PASTURE_GATE),
    wide_machine("Wood Fence", [tex::WOOD_FENCE, tex::WOOD_FENCE, tex::WOOD_FENCE], block::WOOD_FENCE),
    part("Milk", tex::MILK_CHURN, [0.54, 0.72, 0.54]),
    part("Eggs", tex::EGG_SHELL, [0.76, 0.36, 0.60]),
    part("Wool", tex::WOOL_FLEECE, [0.76, 0.58, 0.62]),
    part("Manure", tex::MANURE_FYM, [0.76, 0.50, 0.76]),
    part("Cattle Crate", tex::PLANKS, [0.84, 0.74, 0.84]),
    part("Sheep Crate", tex::PLANKS, [0.80, 0.68, 0.80]),
    part("Pig Crate", tex::PLANKS, [0.80, 0.64, 0.80]),
    part("Chicken Crate", tex::PLANKS, [0.76, 0.56, 0.76]),
    wide_machine("Dairy", [tex::STEEL, tex::MILK_CHURN, tex::FRAME], block::DAIRY),
    wide_machine("Abattoir", [tex::MEAT_CUT, tex::STEEL, tex::FRAME], block::ABATTOIR),
    part("Cheese", tex::CHEESE_WHEEL, [0.76, 0.36, 0.76]),
    part("Butter", tex::BUTTER_GOLD, [0.70, 0.32, 0.48]),
    part("Whey", tex::WHEY_CREAM, [0.56, 0.66, 0.56]),
    part("Meat", tex::MEAT_CUT, [0.76, 0.44, 0.60]),
    part("Hide", tex::HIDE_LEATHER, [0.74, 0.40, 0.54]),
    part("Bone Meal", tex::BONE_MEAL, [0.60, 0.68, 0.60]),
    part("Blood Meal", tex::BLOOD_MEAL, [0.60, 0.68, 0.60]),
    part("Tallow", tex::TALLOW_WAX, [0.68, 0.40, 0.56]),
];

/// A wood's log: bark round, the oak's rings at the ends; it places nothing.
const fn log(name: &'static str, side: u16, places: BlockId) -> ItemDef {
    ItemDef { name, stack: MAX_STACK, tex: [tex::LOG_TOP, side, tex::LOG_TOP], size: [1.0, 1.0, 1.0], places }
}

/// One row per block: its name and faces, placeable blocks place themselves.
static BLOCK_ITEMS: [ItemDef; BLOCK_COUNT] = {
    const EMPTY: ItemDef = ItemDef { name: "", stack: MAX_STACK, tex: [0; 3], size: [1.0; 3], places: AIR };
    let mut t = [EMPTY; BLOCK_COUNT];
    let mut i = 0;
    while i < BLOCK_COUNT {
        let b = &block::DEFS[i];
        let f = b.faces;
        t[i] = ItemDef {
            name: b.name,
            stack: MAX_STACK,
            tex: [f[FACE_TOP], f[FACE_SIDE], f[FACE_BOTTOM]],
            size: [1.0; 3],
            places: if b.placeable { i as BlockId } else { AIR },
        };
        i += 1;
    }
    t
};

#[cfg(test)]
mod tests;
