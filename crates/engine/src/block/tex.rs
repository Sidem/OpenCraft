//! Texture array layers, one per `textures::pixel` pattern. Append new layers at the end, never
//! renumber (the art branch appends too; the second to merge renumbers its own).
//!
//! Alternates: the layers in `WITH_ALTERNATES` have three more looks each, stored in that order from
//! `FIRST_ALT`; the mesher gives each block one of the four, chosen by its position, so ore seams and
//! canopies don't repeat. `textures` draws an alternate with its base's pattern (`look`). To add one:
//! append it to `WITH_ALTERNATES` and give it three layers (only possible before the next group).

pub const STONE: u16 = 0;
pub const DIRT: u16 = 1;
pub const GRASS_TOP: u16 = 2;
pub const GRASS_SIDE: u16 = 3;
pub const SAND: u16 = 4;
pub const LOG_SIDE: u16 = 5;
pub const LOG_TOP: u16 = 6;
pub const LEAVES: u16 = 7;
pub const COAL_ORE: u16 = 8;
pub const IRON_ORE: u16 = 9;
pub const COPPER_ORE: u16 = 10;
pub const BEDROCK: u16 = 11;
pub const SPENT_ROCK: u16 = 12;
pub const BELT_TOP: u16 = 13;
pub const FRAME: u16 = 14;
pub const MINER_SIDE: u16 = 15;
pub const MINER_TOP: u16 = 16;
pub const DRILL: u16 = 17;
pub const BOX_SIDE: u16 = 18;
pub const BOX_TOP: u16 = 19;
pub const LAMP_GREEN: u16 = 20;
pub const LAMP_YELLOW: u16 = 21;
pub const LAMP_RED: u16 = 22;
pub const IRON_INGOT: u16 = 23;
pub const COPPER_INGOT: u16 = 24;
pub const SMELTER_SIDE: u16 = 25;
pub const SMELTER_TOP: u16 = 26;
pub const IRON_PLATE: u16 = 27;
pub const COPPER_WIRE: u16 = 28;
pub const CONSTRUCTOR_SIDE: u16 = 29;
pub const CONSTRUCTOR_TOP: u16 = 30;
pub const SPLITTER_TOP: u16 = 31;
pub const FILTER_TOP: u16 = 32;
pub const RAMP_UP_SIDE: u16 = 33;
pub const RAMP_DOWN_SIDE: u16 = 34;
pub const LIFT_SIDE: u16 = 35;
pub const UNDERPASS_IN_SIDE: u16 = 36;
pub const UNDERPASS_OUT_SIDE: u16 = 37;
pub const GENERATOR_SIDE: u16 = 38;
pub const GENERATOR_TOP: u16 = 39;
pub const POLE_SIDE: u16 = 40;
pub const LAB_SIDE: u16 = 41;
pub const LAB_TOP: u16 = 42;
pub const RED_PACK: u16 = 43;
pub const GREEN_PACK: u16 = 44;
pub const MINER_MK2_SIDE: u16 = 45;
pub const FAST_BELT_TOP: u16 = 46;
pub const AVATAR_SUIT: u16 = 47;
pub const AVATAR_SKIN: u16 = 48;
pub const AVATAR_HELMET: u16 = 49;
pub const AVATAR_IRIS: u16 = 50;
pub const STONE_PICKAXE: u16 = 51;
pub const STONE_AXE: u16 = 52;
pub const STONE_SHOVEL: u16 = 53;
pub const IRON_PICKAXE: u16 = 54;
pub const IRON_AXE: u16 = 55;
pub const IRON_SHOVEL: u16 = 56;
pub const SAPLING: u16 = 57;
pub const GRANITE: u16 = 58;
pub const SANDSTONE: u16 = 59;
pub const BASALT: u16 = 60;
pub const LIMESTONE: u16 = 61;
pub const QUARTZ_ORE: u16 = 62;
pub const GLASS: u16 = 63;
/// The stained dirt under each surface hint (its bottom face).
pub const RUSTY_SOIL: u16 = 64;
pub const DARK_SOIL: u16 = 65;
pub const GREEN_SOIL: u16 = 66;
pub const PALE_SOIL: u16 = 67;
pub const SCANNER: u16 = 68;
pub const CORE_DRILL: u16 = 69;
pub const IRON_ROD: u16 = 70;
pub const SCREW: u16 = 71;
pub const FLASK_GLASS: u16 = 72;
/// Layers 73..91: three alternates for each of `WITH_ALTERNATES` (see the module header).
pub const FIRST_ALT: u16 = 73;
/// Surface hints over grass: a grass top and grass edge a shade off the plain ones.
pub const RUSTY_GRASS_TOP: u16 = 91;
pub const DARK_GRASS_TOP: u16 = 92;
pub const GREEN_GRASS_TOP: u16 = 93;
pub const PALE_GRASS_TOP: u16 = 94;
pub const RUSTY_GRASS_SIDE: u16 = 95;
pub const DARK_GRASS_SIDE: u16 = 96;
pub const GREEN_GRASS_SIDE: u16 = 97;
pub const PALE_GRASS_SIDE: u16 = 98;
/// Surface hints over sand.
pub const RUSTY_SAND: u16 = 99;
pub const DARK_SAND: u16 = 100;
pub const GREEN_SAND: u16 = 101;
pub const PALE_SAND: u16 = 102;
/// Tool and device model materials: a planed wooden handle and forged steel.
pub const HANDLE: u16 = 103;
pub const STEEL: u16 = 104;
/// The lamp block (the `LAMP_*` layers above are machine status lights).
pub const LAMP: u16 = 105;
/// Water (`block::WATER`).
pub const WATER: u16 = 106;
/// The quarry's status light while it waits for its pit to be pumped dry.
pub const LAMP_BLUE: u16 = 107;
/// The torch (`block::TORCH`), drawn on crossed quads like the sapling.
pub const TORCH: u16 = 108;
/// Processed wood (`textures/wood.rs`): planks, the ladder's sides and top, the stick item.
pub const PLANKS: u16 = 109;
pub const LADDER: u16 = 110;
pub const LADDER_TOP: u16 = 111;
pub const STICK: u16 = 112;
/// A gear (`textures/items.rs`).
pub const GEAR: u16 = 113;
/// Tier stripes, Mk1 to Mk5 (`textures/stripes.rs`): the tier colour with 1 to 5 pips. Kits wear them too.
pub const STRIPE_1: u16 = 114;
pub const STRIPE_5: u16 = 118;
/// Masonry (`textures/masonry.rs`): stone bricks, the quicklime item.
pub const STONE_BRICKS: u16 = 119;
pub const QUICKLIME: u16 = 120;
/// Assembly (`textures/assembly.rs`): the assembler's housing, port hatches (in, out), concrete, the motor.
pub const ASSEMBLER_SIDE: u16 = 121;
pub const ASSEMBLER_TOP: u16 = 122;
pub const PORT_IN: u16 = 123;
pub const PORT_OUT: u16 = 124;
pub const CONCRETE: u16 = 125;
pub const MOTOR: u16 = 126;
/// Steelmaking (`textures/steel.rs`): the blast furnace's housing, the byproduct hatch, slag, the steel
/// ingot, plate and beam, the steel tools and the forged head material they wear.
pub const BLAST_SIDE: u16 = 127;
pub const BLAST_TOP: u16 = 128;
pub const PORT_SIDE: u16 = 129;
pub const SLAG: u16 = 130;
pub const STEEL_INGOT: u16 = 131;
pub const STEEL_PLATE: u16 = 132;
pub const STEEL_BEAM: u16 = 133;
pub const STEEL_PICKAXE: u16 = 134;
pub const STEEL_AXE: u16 = 135;
pub const STEEL_SHOVEL: u16 = 136;
pub const STEEL_HEAD: u16 = 137;
/// Blue tier (Blue Science, `textures/steel.rs`): the pack, and the Mk3 belt top and miner housing.
pub const BLUE_PACK: u16 = 138;
pub const BELT_MK3_TOP: u16 = 139;
pub const MINER_MK3_SIDE: u16 = 140;
/// Heavy industry (`textures/heavy.rs`): the boiler, steam turbine, crusher and silo, and crushed ore.
pub const BOILER_SIDE: u16 = 141;
pub const BOILER_TOP: u16 = 142;
pub const TURBINE_SIDE: u16 = 143;
pub const TURBINE_TOP: u16 = 144;
pub const CRUSHER_SIDE: u16 = 145;
pub const CRUSHER_TOP: u16 = 146;
pub const SILO_SIDE: u16 = 147;
pub const SILO_TOP: u16 = 148;
pub const CRUSHED_IRON: u16 = 149;
pub const CRUSHED_COPPER: u16 = 150;
/// Electronics (`textures/electronics.rs`): the arc furnace, silicon, the circuit and the violet science pack.
pub const ARC_SIDE: u16 = 151;
pub const ARC_TOP: u16 = 152;
pub const SILICON: u16 = 153;
pub const CIRCUIT: u16 = 154;
pub const VIOLET_PACK: u16 = 155;
pub const BELT_MK4_TOP: u16 = 156;
pub const MINER_MK4_SIDE: u16 = 157;
/// Solar power (`textures/solar.rs`): the panel's cells and back, the accumulator's roof and casing.
pub const SOLAR_TOP: u16 = 158;
pub const SOLAR_SIDE: u16 = 159;
pub const ACCUMULATOR_TOP: u16 = 160;
pub const ACCUMULATOR_SIDE: u16 = 161;
/// Surveyor materials (`textures/avatar.rs`).
pub const AVATAR_JOINT: u16 = 162;
pub const AVATAR_TRIM: u16 = 163;
pub const AVATAR_PACK: u16 = 164;
/// Neutral, featureless cover for unexplored strategy-map columns.
pub const STRATEGY_FOG: u16 = 165;
/// The Scanner Mk2's screen (`textures/tools.rs`).
pub const SCANNER_MK2: u16 = 166;
/// Robotics parts (`textures/robotics.rs`):the drone chain's items.
pub const PROCESSOR: u16 = 167;
pub const SERVO: u16 = 168;
pub const ACTUATOR: u16 = 169;
pub const DRONE_CELL: u16 = 170;
pub const GUIDANCE: u16 = 171;
pub const DRONE: u16 = 172;
pub const DRONE_PORT_TOP: u16 = 173;
pub const DRONE_PORT_SIDE: u16 = 174;
pub const JETPACK: u16 = 175;
pub const PERSONAL_DRONE: u16 = 176;
pub const PLANNER: u16 = 177;
pub const PIPE_WATER: u16 = 178;
pub const PIPE_STEAM: u16 = 179;
/// Worn gear icons (`textures/gear.rs`).
pub const HAULER_PACK: u16 = 180;
pub const HAULER_PACK_MK2: u16 = 181;
pub const SPRING_BOOTS: u16 = 182;
pub const SERVO_BOOTS: u16 = 183;
pub const EXO_FRAME: u16 = 184;
pub const MINING_RIG: u16 = 185;
/// Layers 186–332, aluminium to the ruins (`tex/later.rs`).
mod later;
/// The decor set's layers, 333 on (`block/decor.rs`, `textures/decor.rs`).
pub use super::decor::layers::*;
pub use later::*;
/// Plain materials the item models are built from (`item_models`, `textures/materials.rs`), 347 on: brushed
/// steel, dark gunmetal, black rubber, brass, canvas webbing, and the two paint colours of the kit (ember, aether).
pub const MAT_METAL: u16 = LAYERS_END;
pub const MAT_GUNMETAL: u16 = LAYERS_END + 1;
pub const MAT_RUBBER: u16 = LAYERS_END + 2;
pub const MAT_BRASS: u16 = LAYERS_END + 3;
pub const MAT_FABRIC: u16 = LAYERS_END + 4;
pub const MAT_EMBER: u16 = LAYERS_END + 5;
pub const MAT_AETHER: u16 = LAYERS_END + 6;
/// The house set's layers, 354 on (`block/house.rs`, `textures/house.rs`).
pub use super::house::layers::*;
/// The tier paints, 367 on: one flat tier colour each, worn by the Mk studs (`factory/tier_mark.rs`,
/// `textures/stripes.rs`).
pub const TIER_PAINT_1: u16 = HOUSE_LAYERS_END;
pub const TIER_PAINT_5: u16 = HOUSE_LAYERS_END + 4;
/// The plate of a machine's product display (`textures/machines.rs` `sign`).
pub const SIGN: u16 = TIER_PAINT_5 + 1;
/// What flies (`textures/flight.rs`): the rocket's stainless hull and black heat tiles, the drop pod's white hull and
/// charred heat shield, and the exhaust: its white-hot core, flame, cooling tail and the shock diamonds (all glowing).
pub const ROCKET_STEEL: u16 = SIGN + 1;
pub const ROCKET_TILE: u16 = SIGN + 2;
pub const CAPSULE_HULL: u16 = SIGN + 3;
pub const CAPSULE_SHIELD: u16 = SIGN + 4;
pub const PLUME_CORE: u16 = SIGN + 5;
pub const PLUME_FLAME: u16 = SIGN + 6;
pub const PLUME_TAIL: u16 = SIGN + 7;
pub const PLUME_DIAMOND: u16 = SIGN + 8;
/// The train (`textures/transport.rs`): a wheel's face (spokes, so a turning wheel shows it) and the cab's tinted glass.
pub const WHEEL: u16 = SIGN + 9;
pub const CAB_GLASS: u16 = SIGN + 10;
/// Copper windings as rings: `COPPER_WIRE` run across the way round, for a round spool's winding (`item_models`: a
/// round body's side takes its texture's x round it and its y along it, which is how the cable block's stripes run).
pub const COIL: u16 = CAB_GLASS + 1;
/// The personal drone in flight (`companion_view.rs`): its moulded shell (pale, a teal pin-stripe, panel seams and
/// vents) and the carbon-fibre weave of its arms.
pub const DRONE_SHELL: u16 = COIL + 1;
pub const DRONE_CARBON: u16 = COIL + 2;
/// The note signs' text (`signs/view.rs`): two layers a slot, the host paints them (`web/src/render/sign-faces.ts`).
pub const SIGN_FACE: u16 = DRONE_CARBON + 1;
pub const SIGN_FACE_LAST: u16 = SIGN_FACE + 2 * crate::signs::view::SLOTS as u16 - 1;
/// Generator 12's species, after every other (`block/trees.rs`, `textures/trees.rs`).
pub use super::trees::layers::*;
pub use super::woods::layers::*;
/// The upgrade kits' cases, after every other layer: the whole face in the tier colour with one pip per Mk, for Mk2
/// to Mk5 (`kit_paint`, `textures/stripes.rs`; the kit models in `item_models/components.rs`).
pub const KIT_PAINT_2: u16 = WOOD_LAYERS_END;
pub const KIT_PAINT_5: u16 = KIT_PAINT_2 + 3;
/// The merger's top (`block/merger.rs`): three arrows meeting in one (`textures.rs` `router_top`).
pub const MERGER_TOP: u16 = KIT_PAINT_5 + 1;
/// The X-ray goggles' icon (`textures/gear.rs`; the worn model is `item_models/wear.rs`).
pub const XRAY_GOGGLES: u16 = MERGER_TOP + 1;
/// The LED lamp's diffuser (`block/led.rs`, `textures/led.rs`): frosted white in a dark frame, so a tint reads on it.
pub const LED_PANEL: u16 = XRAY_GOGGLES + 1;
/// The ground pigments' heaps (`textures/decor.rs` `pigment`; the colours are the coloured concretes').
pub const PIGMENT_RED: u16 = LED_PANEL + 1;
pub const PIGMENT_GREEN: u16 = LED_PANEL + 2;
pub const PIGMENT_BLACK: u16 = LED_PANEL + 3;
pub const PIGMENT_WHITE: u16 = LED_PANEL + 4;
pub const PIGMENT_YELLOW: u16 = LED_PANEL + 5;
/// The mixed-hue concretes' faces (`block/tints.rs`; painted from `recipes/dye.rs` `HUES` by `textures/decor.rs`). Their pigment
/// heaps reuse these layers, so a hue costs one cube layer (the budget under 512 is shared with stained glass later).
pub const TINT_FIRST: u16 = PIGMENT_YELLOW + 1;
pub const fn tint_layer(i: u16) -> u16 {
    TINT_FIRST + i
}
pub const TINT_LAST: u16 = tint_layer(crate::block::TINT_COUNT as u16 - 1);
/// Stained glass panes (`block/glass.rs`): sixteen translucent layers under 512 (`textures/decor.rs`, art pack `decor.py`).
pub const STAINED_GLASS_FIRST: u16 = TINT_LAST + 1;
pub const fn stained_glass_layer(i: u16) -> u16 {
    STAINED_GLASS_FIRST + i
}
pub const STAINED_GLASS_LAST: u16 = stained_glass_layer(crate::block::STAINED_GLASS_COUNT as u16 - 1);
/// Natural gas (`block/gas.rs`, `textures/gas.rs`): gas shale (cube layer 507, under 512), then the five gas barrels
/// and the five gas machines' side/top paints (508..=522; non-cube item and box textures have no 512 cap).
pub const GAS_SHALE: u16 = STAINED_GLASS_LAST + 1;
pub const RAW_GAS_BARREL: u16 = GAS_SHALE + 1;
pub const METHANE_BARREL: u16 = GAS_SHALE + 2;
pub const ETHANE_BARREL: u16 = GAS_SHALE + 3;
pub const LPG_BARREL: u16 = GAS_SHALE + 4;
pub const ETHYLENE_BARREL: u16 = GAS_SHALE + 5;
pub const GAS_WELL_SIDE: u16 = GAS_SHALE + 6;
pub const GAS_WELL_TOP: u16 = GAS_SHALE + 7;
pub const SEPARATOR_SIDE: u16 = GAS_SHALE + 8;
pub const SEPARATOR_TOP: u16 = GAS_SHALE + 9;
pub const GAS_PLANT_SIDE: u16 = GAS_SHALE + 10;
pub const GAS_PLANT_TOP: u16 = GAS_SHALE + 11;
pub const GAS_TURBINE_SIDE: u16 = GAS_SHALE + 12;
pub const GAS_TURBINE_TOP: u16 = GAS_SHALE + 13;
pub const REFORMER_SIDE: u16 = GAS_SHALE + 14;
pub const REFORMER_TOP: u16 = GAS_SHALE + 15;
/// Fire items (FIRE1/FIRE2, model/item layers past 512): charred wood billets, tan vented shroud, olive tank, chrome bell.
pub const CHARCOAL: u16 = REFORMER_TOP + 1;
pub const FLAMETHROWER: u16 = CHARCOAL + 1;
pub const FLAMETHROWER_TANK: u16 = FLAMETHROWER + 1;
pub const FLAMETHROWER_CHROME: u16 = FLAMETHROWER_TANK + 1;
/// Seismic Thumper (F-SEIS, model/item layers past 512): slate instrument housing, transducer deck and hazard piston.
pub const THUMPER_SIDE: u16 = FLAMETHROWER_CHROME + 1;
pub const THUMPER_TOP: u16 = THUMPER_SIDE + 1;
pub const THUMPER_PISTON: u16 = THUMPER_TOP + 1;
/// Glass Kiln & Paint Sprayer (L-COLOUR, model/item layers past 512).
pub const KILN_SIDE: u16 = THUMPER_PISTON + 1;
pub const KILN_TOP: u16 = KILN_SIDE + 1;
pub const KILN_GLOW: u16 = KILN_TOP + 1;
pub const PAINT_SPRAYER: u16 = KILN_GLOW + 1;
/// Work Gloves Mk1–Mk4 (TREE-CORE, model/item layers past 512; Mk5 is `CRAFT_GLOVES`).
pub const WORK_GLOVES: u16 = PAINT_SPRAYER + 1;
pub const WORK_GLOVES_MK2: u16 = WORK_GLOVES + 1;
pub const WORK_GLOVES_MK3: u16 = WORK_GLOVES + 2;
pub const WORK_GLOVES_MK4: u16 = WORK_GLOVES + 3;
/// Clay and kilns (MAT-CLAY, `block/clay.rs`, `textures/clay.rs`): two soft ores and five fired ceramics.
pub const CLAY: u16 = WORK_GLOVES_MK4 + 1;
pub const KAOLIN: u16 = CLAY + 1;
pub const CLAY_BRICKS: u16 = CLAY + 2;
pub const TERRACOTTA: u16 = CLAY + 3;
pub const PORCELAIN: u16 = CLAY + 4;
pub const TURQUOISE_TILES: u16 = CLAY + 5;
pub const AMBER_TILES: u16 = CLAY + 6;
/// The Tool Belt Mk1–Mk5 (GEAR-BELT, `textures/gear.rs`; placeholders until the art pass).
pub const TOOL_BELT: u16 = AMBER_TILES + 1;
pub const TOOL_BELT_MK2: u16 = TOOL_BELT + 1;
pub const TOOL_BELT_MK3: u16 = TOOL_BELT + 2;
pub const TOOL_BELT_MK4: u16 = TOOL_BELT + 3;
pub const TOOL_BELT_MK5: u16 = TOOL_BELT + 4;
/// A hanging rope's strand on crossed quads (GEAR-ROPE, `textures/plants.rs`).
pub const ROPE: u16 = TOOL_BELT_MK5 + 1;
/// Telescoping Bucket-Wheel Site Grader (`textures/grader.rs`, model/item layers past 512):
/// weathered ochre-yellow hull plating, louvered diesel cowling, forged crawler treads, box-girder truss and buckets.
pub const GRADER_YELLOW: u16 = ROPE + 1;
pub const GRADER_LOUVRE: u16 = GRADER_YELLOW + 1;
pub const GRADER_TREAD: u16 = GRADER_YELLOW + 2;
pub const GRADER_TRUSS: u16 = GRADER_YELLOW + 3;
pub const GRADER_BUCKET: u16 = GRADER_YELLOW + 4;
/// Translucent ice (`block/ice.rs`, `textures/geology.rs`).
pub const ICE: u16 = GRADER_BUCKET + 1;
/// Wet mossy aquifer rock (`block/spring.rs`, `textures/geology.rs`).
pub const SPRING: u16 = ICE + 1;
/// The Mk1 belts' side rails (`textures/stripes.rs` `belt_rail`): the Mk1 stripe in the chevrons' own colour. Not a tier
/// layer, so no palette recolours it and a Mk1 belt's sides always match its chevrons (user, 2026-11-29).
pub const BELT_RAIL_1: u16 = SPRING + 1;
/// Belt ejector housing (`block/ejector.rs`, `textures/machines.rs`): riveted steel with throw-direction chevron.
pub const EJECTOR_SIDE: u16 = BELT_RAIL_1 + 1;
pub const EJECTOR_TOP: u16 = EJECTOR_SIDE + 1;
/// Quarry gantry rig (`factory/quarry/model.rs`, `textures/machines.rs`): hydraulic control unit and structural truss.
pub const QUARRY_SIDE: u16 = EJECTOR_TOP + 1;
pub const QUARRY_TOP: u16 = QUARRY_SIDE + 1;
pub const QUARRY_TRUSS: u16 = QUARRY_TOP + 1;
/// Pump and outlet housings (`factory/pipe_model.rs`, `textures/piping.rs`).
pub const PUMP_SIDE: u16 = QUARRY_TRUSS + 1;
pub const PUMP_TOP: u16 = PUMP_SIDE + 1;
pub const OUTLET_SIDE: u16 = PUMP_TOP + 1;
/// Research Center wall and deck (`factory/process/center.rs`, `textures/compute.rs`; its dome is `CENTER_DOME`).
pub const CENTER_SIDE: u16 = OUTLET_SIDE + 1;
pub const CENTER_TOP: u16 = CENTER_SIDE + 1;
/// Handheld 3D torch materials (`item_models/fire.rs`, `textures/fire.rs`): weathered scorched hardwood shaft,
/// cross-laced dark leather grip wrap, and charred resin-soaked pitch head with glowing ember fissures.
pub const TORCH_WOOD: u16 = CENTER_TOP + 1;
pub const TORCH_WRAP: u16 = TORCH_WOOD + 1;
pub const TORCH_EMBER: u16 = TORCH_WRAP + 1;
/// Farming (`FARM-FIELD`, `textures/farm.rs`): tilled farmland loam, the three crops, and straw.
pub const FARMLAND_TOP: u16 = TORCH_EMBER + 1;
pub const WHEAT_GRAIN: u16 = FARMLAND_TOP + 1;
pub const SOYBEANS: u16 = WHEAT_GRAIN + 1;
pub const POTATO: u16 = SOYBEANS + 1;
pub const STRAW: u16 = POTATO + 1;
/// The Mill's products and stones (`FOOD-SYM`, `textures/farm.rs`).
pub const FLOUR: u16 = STRAW + 1;
pub const BRAN: u16 = FLOUR + 1;
pub const VEG_OIL: u16 = BRAN + 1;
pub const VEG_PROTEIN: u16 = VEG_OIL + 1;
pub const MILL_STONE: u16 = VEG_PROTEIN + 1;
/// Bulk grain silo galvanized steel rings and standing-seam conical roof (`TOWN-FOOD`, `textures/farm.rs`).
pub const GRAIN_SILO_STEEL: u16 = MILL_STONE + 1;
pub const GRAIN_SILO_ROOF: u16 = GRAIN_SILO_STEEL + 1;
/// Farm Depot tractor enamel green paint (`FARM-HARVEST`, `textures/farm.rs`).
pub const TRACTOR_GREEN: u16 = GRAIN_SILO_ROOF + 1;
/// Full-spectrum horticultural LED strip texture (`LOGIC-CTRL`, `textures/farm.rs`).
pub const GROW_DIODE: u16 = TRACTOR_GREEN + 1;
/// Powdery pale-grey wood ash potash fertiliser (`FARM-SOIL`, `textures/farm.rs`).
pub const WOOD_ASH: u16 = GROW_DIODE + 1;
/// Livestock & grazing pasture textures (`FARM-STOCK`, `textures/farm.rs`).
pub const WOOD_FENCE: u16 = WOOD_ASH + 1;
pub const MILK_CHURN: u16 = WOOD_FENCE + 1;
pub const EGG_SHELL: u16 = MILK_CHURN + 1;
pub const WOOL_FLEECE: u16 = EGG_SHELL + 1;
pub const MANURE_FYM: u16 = WOOL_FLEECE + 1;
/// Dairy & Abattoir product textures (`FOOD-SYM`, `textures/farm.rs`).
pub const CHEESE_WHEEL: u16 = MANURE_FYM + 1;
pub const BUTTER_GOLD: u16 = CHEESE_WHEEL + 1;
pub const WHEY_CREAM: u16 = BUTTER_GOLD + 1;
pub const BEEF_CUT: u16 = WHEY_CREAM + 1;
pub const MUTTON_CUT: u16 = BEEF_CUT + 1;
pub const PORK_CUT: u16 = MUTTON_CUT + 1;
pub const CHICKEN_CUT: u16 = PORK_CUT + 1;
pub const BONE_MEAL: u16 = CHICKEN_CUT + 1;
pub const ANIMAL_FAT: u16 = BONE_MEAL + 1;
/// The lye barrel's drum (`textures/chemistry.rs`): the alkaline battery's electrolyte, leached from wood ash.
pub const LYE_BARREL: u16 = ANIMAL_FAT + 1;
/// The Fish House's products (`FOOD-FISH`, `textures/farm.rs`).
pub const FISH_FILLET: u16 = LYE_BARREL + 1;
pub const FISH_OIL: u16 = FISH_FILLET + 1;
pub const FISHMEAL: u16 = FISH_OIL + 1;
/// The signs of a sensor's nine modes (`LogicOp`'s order), and the letters on a logic bench's posts (`textures/logic.rs`).
pub const LOGIC_FIRST: u16 = FISHMEAL + 1;
pub const POST_FIRST: u16 = LOGIC_FIRST + 9;
pub const POST_LAST: u16 = POST_FIRST + 4;
/// The Research Center's dome shell (`factory/process/center.rs`, `textures/compute.rs`), made to go round it.
pub const CENTER_DOME: u16 = POST_LAST + 1;
/// Surveyor materials.
pub const HAIR: u16 = CENTER_DOME + 1;
pub const LINEN: u16 = HAIR + 1;
pub const LEATHER: u16 = LINEN + 1;
pub const LIP: u16 = LEATHER + 1;
pub const DENIM: u16 = LIP + 1;
pub const COUNT: usize = DENIM as usize + 1;

/// The layer a belt's side rails wear: Mk1 its own rail, the higher tiers their stripe.
pub const fn belt_rail(tier: u8) -> u16 {
    if tier == 0 {
        BELT_RAIL_1
    } else {
        stripe(tier)
    }
}

/// The case layer of the kit of tier `tier` (1 is Mk2, the green kit).
pub const fn kit_paint(tier: u8) -> u16 {
    KIT_PAINT_2 + tier as u16 - 1
}

/// The stripe layer of tier `tier` (0 is Mk1).
pub const fn stripe(tier: u8) -> u16 {
    STRIPE_1 + tier as u16
}

/// The paint layer of tier `tier` (0 is Mk1).
pub const fn paint(tier: u8) -> u16 {
    TIER_PAINT_1 + tier as u16
}

/// How many alternates a layer with any has.
pub const ALTERNATES: u16 = 3;
/// The layers with alternates, in the order their alternates are stored.
pub const WITH_ALTERNATES: [u16; 6] = [COAL_ORE, IRON_ORE, COPPER_ORE, LIMESTONE, QUARTZ_ORE, LEAVES];

/// The first of `layer`'s alternates, or 0 when it has none.
pub const fn alternates(layer: u16) -> u16 {
    let mut i = 0;
    while i < WITH_ALTERNATES.len() {
        if WITH_ALTERNATES[i] == layer {
            return FIRST_ALT + i as u16 * ALTERNATES;
        }
        i += 1;
    }
    0
}

/// The layer whose pattern `layer` draws and which look of it this is (0 = the layer itself).
pub const fn look(layer: u16) -> (u16, u16) {
    let end = FIRST_ALT + WITH_ALTERNATES.len() as u16 * ALTERNATES;
    if layer < FIRST_ALT || layer >= end {
        return (layer, 0);
    }
    let i = layer - FIRST_ALT;
    (WITH_ALTERNATES[(i / ALTERNATES) as usize], i % ALTERNATES + 1)
}
