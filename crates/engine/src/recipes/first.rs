//! Hand recipes of the first machines, tools and building blocks (miner, belts, smelter, power, labs, the first packs
//! and kits, assembler, blast furnace, quarry, scanner, lamps, wood), listed in `RECIPES` (`mod.rs`), whose order is
//! the build menu's. To add one: a `pub const` in the file of its era or set, and its name in `RECIPES`.

use crate::block::*;
use crate::item::{
    BLUE_KIT, COPPER_INGOT, COPPER_WIRE, CORE_DRILL, GEAR, GREEN_KIT, GREEN_PACK, IRON_INGOT, IRON_PLATE, IRON_ROD,
    LIFT_MK2, LIFT_MK3, LIFT_MK4, MOTOR, RED_PACK, SCANNER, SCREW, STICK, TELESCOPE, VIOLET_KIT,
};

use super::{b, Group, Recipe};

pub const MINER_RECIPE: Recipe = Recipe {
    output: b(MINER),
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 5), (IRON_ROD, 4), (COPPER_WIRE, 6)],
    blurb: "Place it against an ore block. It drills the whole deposit, recovers 60% of what it draws, \
            and pushes ore into a belt, box, smelter or generator beside it. Needs power (5 kW).",
};

/// The bridge to electricity: no copper, no wire, no power. Always available (no tech unlocks it).
pub const COAL_MINER_RECIPE: Recipe = Recipe {
    output: b(COAL_MINER),
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 4), (IRON_ROD, 3), (b(STONE), 8)],
    blurb: "Place it against an ore block. It burns coal ore or logs instead of power: right-click it to fuel it. \
            Slower and less efficient than electric (a little over half a Mk1's ore, 50% recovery, no upgrades), but \
            it needs no wire. A coal miner on coal keeps its own fire going. Made a Miner by mistake? Right-click its \
            tile to take it apart.",
};

pub const BELT_RECIPE: Recipe = Recipe {
    output: b(BELT),
    group: Group::Logistics,
    count: 4,
    inputs: &[(IRON_PLATE, 1), (IRON_ROD, 1)],
    blurb: "Carries items. Hold right-click and drag to lay a line; it climbs and drops one-block steps \
            by itself. Belts feed belts, machines, and belts from the side. Press R on a belt to turn it.",
};

pub const STORAGE_RECIPE: Recipe = Recipe {
    output: b(STORAGE),
    group: Group::Logistics,
    count: 1,
    inputs: &[(b(PLANKS), 8), (IRON_PLATE, 2)],
    blurb: "Holds 24 stacks. Belts deliver into it; a belt leading away from it is fed from it. \
            Right-click to empty it into your inventory.",
};

pub const SMELTER_RECIPE: Recipe = Recipe {
    output: b(SMELTER),
    group: Group::Production,
    count: 1,
    inputs: &[(b(STONE), 16)],
    blurb: "A stone furnace. Melts iron or copper ore into ingots, sand into glass (and, with Masonry, stone into bricks) while \
            it has fuel: coal ore or logs. Belts bring both in; a belt leading away takes the ingots. \
            Right-click to open it.",
};

pub const CONSTRUCTOR_RECIPE: Recipe = Recipe {
    output: b(CONSTRUCTOR),
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_INGOT, 10), (COPPER_INGOT, 4), (b(STONE), 8)],
    blurb: "Shapes ingots into parts: plates, rods, screws and wire. Right-click to choose what it makes; \
            belts bring the ingots in and take the parts away.",
};

pub const SPLITTER_RECIPE: Recipe = Recipe {
    output: b(SPLITTER),
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 2), (b(BELT), 2)],
    blurb: "Takes items from belts leading into it and shares them between the belts leading away in \
            front, to the left and to the right.",
};

pub const FILTER_RECIPE: Recipe = Recipe {
    output: b(FILTER),
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 2), (COPPER_WIRE, 2), (b(BELT), 2)],
    blurb: "Sorts a belt three ways: pick which items go left, straight on or right, and which way everything \
            else goes. Right-click to set it up.",
};

pub const MERGER_RECIPE: Recipe = Recipe {
    output: b(MERGER),
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 2), (b(BELT), 2)],
    blurb: "Joins up to three belts into one: takes from the belts coming in behind and at the sides in turn, so \
            none is starved, and puts everything out in front.",
};

pub const LIFT_RECIPE: Recipe = Recipe {
    output: b(LIFT),
    group: Group::Logistics,
    count: 2,
    inputs: &[(IRON_ROD, 2), (b(BELT), 2)],
    blurb: "Carries items straight up. Stack lifts facing the same way to climb higher; the top one \
            hands items on one block ahead and one up. You can climb a lift stack like a ladder.",
};

pub const LIFT_MK2_RECIPE: Recipe = Recipe {
    output: LIFT_MK2,
    group: Group::Logistics,
    count: 1,
    inputs: &[(b(LIFT), 1), (GREEN_KIT, 1)],
    blurb: "A belt lift at Belt Mk2 speed (2 blocks/s). Or upgrade a placed lift with a green kit.",
};

pub const LIFT_MK3_RECIPE: Recipe = Recipe {
    output: LIFT_MK3,
    group: Group::Logistics,
    count: 1,
    inputs: &[(LIFT_MK2, 1), (BLUE_KIT, 1)],
    blurb: "A belt lift at Belt Mk3 speed (4 blocks/s). Or upgrade a placed lift with a blue kit.",
};

pub const LIFT_MK4_RECIPE: Recipe = Recipe {
    output: LIFT_MK4,
    group: Group::Logistics,
    count: 1,
    inputs: &[(LIFT_MK3, 1), (VIOLET_KIT, 1)],
    blurb: "A belt lift at Belt Mk4 speed (8 blocks/s). Or upgrade a placed lift with a purple kit.",
};

pub const UNDERPASS_RECIPE: Recipe = Recipe {
    output: b(UNDERPASS_IN),
    group: Group::Logistics,
    count: 2,
    inputs: &[(b(BELT), 4)],
    blurb: "Carries items under up to 4 blocks of anything. Made in pairs: place two facing the same way, the \
            first takes items in, the next one ahead brings them out. Drag a belt line over an obstacle and \
            it places them for you. It moves items at belt speed.",
};

pub const BELT_EJECTOR_RECIPE: Recipe = Recipe {
    output: b(BELT_EJECTOR),
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 4), (IRON_ROD, 2), (b(BELT), 2)],
    blurb:
        "Put it at the end of a belt, facing the way the belt runs: it drops what arrives on the ground in front of \
            it, ten items a second at most, and the belt backs up behind it. Items lying together merge into stacks. \
            It needs no power.",
};

pub const PUMP_RECIPE: Recipe = Recipe {
    output: b(PUMP),
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 6), (IRON_ROD, 4), (COPPER_WIRE, 6)],
    blurb: "Lifts up to 2 blocks of still water a second up to 12 blocks high. Pressure and flow drop with pipe \
            height and lift costs extra power (+14 kW per block climbed, 5 kW base). Can't lower the sea.",
};

pub const PIPE_RECIPE: Recipe = Recipe {
    output: b(PIPE),
    group: Group::Logistics,
    count: 4,
    inputs: &[(IRON_PLATE, 2)],
    blurb: "Joins pumps to outlets. Pipes connect on every side.",
};

pub const OUTLET_RECIPE: Recipe = Recipe {
    output: b(OUTLET),
    group: Group::Logistics,
    count: 1,
    inputs: &[(IRON_PLATE, 3), (IRON_ROD, 2)],
    blurb: "Discharge spout that pours pressurized water out in front of it (faces the way you do). Flow rate and \
            jet pressure depend on pump height and how high the pipes climb.",
};

pub const GENERATOR_RECIPE: Recipe = Recipe {
    output: b(GENERATOR),
    group: Group::Power,
    count: 1,
    inputs: &[(IRON_PLATE, 4), (COPPER_WIRE, 8), (b(STONE), 12)],
    blurb: "Burns coal ore (270 kJ) or logs (135 kJ) into up to 60 kW, and only as much as its grid uses. \
            Place a power pole within 5 blocks; a belt or a miner beside it brings fuel. Right-click to open it.",
};

pub const POLE_RECIPE: Recipe = Recipe {
    output: b(POLE),
    group: Group::Power,
    count: 2,
    inputs: &[(STICK, 2), (COPPER_WIRE, 2)],
    blurb: "Links to every pole within 10 blocks and powers generators and machines within 5. \
            Miners, constructors, splitters, filters, labs, pumps and quarries need power.",
};

pub const LAB_RECIPE: Recipe = Recipe {
    output: b(LAB),
    group: Group::Science,
    count: 1,
    inputs: &[(IRON_PLATE, 6), (COPPER_WIRE, 8), (b(BELT), 4)],
    blurb: "Uses science packs to research new machines (press T to choose what). Belts bring packs in; \
            needs power.",
};

pub const RED_PACK_RECIPE: Recipe = Recipe {
    output: RED_PACK,
    group: Group::Science,
    count: 1,
    inputs: &[(IRON_PLATE, 1), (COPPER_WIRE, 2)],
    blurb: "A lab uses these to research the first techs.",
};

pub const GREEN_PACK_RECIPE: Recipe = Recipe {
    output: GREEN_PACK,
    group: Group::Science,
    count: 1,
    inputs: &[(b(BELT), 3), (IRON_PLATE, 1), (SCREW, 4)],
    blurb: "A lab uses these, with white packs, for later techs.",
};

pub const GREEN_KIT_RECIPE: Recipe = Recipe {
    output: GREEN_KIT,
    group: Group::Materials,
    count: 4,
    inputs: &[(GEAR, 2), (SCREW, 4), (COPPER_WIRE, 2)],
    blurb: "Upgrades machines to Mk2 (green stripe) in place. Hold kits and right-click a miner, smelter or \
            constructor (4 kits), or hold the button and drag along belts (1 kit each).",
};

pub const ASSEMBLER_RECIPE: Recipe = Recipe {
    output: b(ASSEMBLER),
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 12), (GEAR, 6), (COPPER_WIRE, 12), (IRON_ROD, 4)],
    blurb: "Puts parts together: motors, concrete, packs and kits. It is 2×2×2 (R turns it before you place \
            it). Belts bring parts in at the hatches on its back and sides; the front hatch gives. 20 kW.",
};

pub const BLAST_FURNACE_RECIPE: Recipe = Recipe {
    output: b(BLAST_FURNACE),
    group: Group::Production,
    count: 1,
    inputs: &[(b(STONE_BRICKS), 32), (b(CONCRETE), 8), (IRON_PLATE, 12), (MOTOR, 2)],
    blurb: "Makes steel from 2 iron ore, a coal and a quicklime, and slag on the side. It is 2×2×3 (R turns it \
            before you place it). Belts bring the three in at the hatches on its back and left; steel leaves \
            by the front, slag by the right hatch: if slag has nowhere to go it stops. No power.",
};

pub const QUARRY_RECIPE: Recipe = Recipe {
    output: b(QUARRY),
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 12), (IRON_ROD, 8), (SCREW, 16), (COPPER_WIRE, 8)],
    blurb: "Digs the ground in front of it for real, about 2 blocks a second, into a belt or box beside it. \
            Leaves ore standing for miners. Hold it to see its box, R turns it; right-click it to choose the \
            size and depth. Needs 10 kW.",
};

pub const FORESTER_RECIPE: Recipe = Recipe {
    output: b(FORESTER),
    group: Group::Production,
    count: 1,
    inputs: &[(IRON_PLATE, 8), (IRON_ROD, 6), (SCREW, 8), (COPPER_WIRE, 6), (b(PLANKS), 8)],
    blurb:
        "Keeps flat grass or dirt in front of it, 11×11, as a wood lot: its crane's harvester head grips each tree, \
            saws it down, cuts it into logs and brings them home, then plants a sapling, 9 trees in all, about 6 \
            logs a minute onto a belt leading away. Leaves give it saplings; give it a few to start a bare patch. \
            Hold it to see its patch (red where the ground is not flat), R turns it. Needs 20 kW while it works; \
            kits make it faster and its patch bigger.",
};

pub const SCANNER_RECIPE: Recipe = Recipe {
    output: SCANNER,
    group: Group::Tools,
    count: 1,
    inputs: &[(IRON_PLATE, 4), (COPPER_WIRE, 6), (SCREW, 4)],
    blurb: "Hold it and right-click to list the ore deposits within 48 blocks: what, how deep, which way \
            and how big. Never wears out.",
};

pub const CORE_DRILL_RECIPE: Recipe = Recipe {
    output: CORE_DRILL,
    group: Group::Tools,
    count: 1,
    inputs: &[(IRON_PLATE, 6), (COPPER_WIRE, 2), (SCREW, 8)],
    blurb: "Hold right-click on the ground for 3 seconds to learn exactly how much ore lies beneath it, \
            and at what depth. Never wears out.",
};

pub const TELESCOPE_RECIPE: Recipe = Recipe {
    output: TELESCOPE,
    group: Group::Tools,
    count: 1,
    inputs: &[(b(GLASS), 2), (IRON_PLATE, 2), (IRON_ROD, 2)],
    blurb: "Hold it and right-click to look through it; the wheel zooms. Left-click pins the ground you look at, \
            and every pin shows as a column of light in its colour, however far. Never wears out.",
};

pub const LAMP_RECIPE: Recipe = Recipe {
    output: b(LAMP),
    group: Group::Building,
    count: 2,
    inputs: &[(b(GLASS), 1), (IRON_PLATE, 1), (COPPER_WIRE, 2)],
    blurb: "A block that lights up everything within about 20 blocks, day and night: caves, tunnels \
            and your factory after dark.",
};

pub const TORCH_RECIPE: Recipe = Recipe {
    output: b(TORCH),
    group: Group::Building,
    count: 4,
    inputs: &[(STICK, 1), (b(COAL_ORE), 1)],
    blurb: "A small light for the first nights and caves: bright up close, about 5 blocks around. Stands \
            on top of any solid block.",
};

pub const PLANKS_RECIPE: Recipe = Recipe {
    output: b(PLANKS),
    group: Group::Materials,
    count: 4,
    inputs: &[(b(LOG), 1)],
    blurb: "Sawn from a log. Build with them, or make sticks, boxes and more from them. They burn, briefly.",
};

pub const STICK_RECIPE: Recipe = Recipe {
    output: STICK,
    group: Group::Materials,
    count: 4,
    inputs: &[(b(PLANKS), 2)],
    blurb: "Handles for tools, torches and ladders, and posts for power poles. Burns briefly as kindling.",
};

pub const LADDER_RECIPE: Recipe = Recipe {
    output: b(LADDER),
    group: Group::Building,
    count: 3,
    inputs: &[(STICK, 4)],
    blurb: "A frame you climb: stand in it and hold jump to go up, crouch to go down; let go and you stay \
            put. Stack them up a cliff or down a shaft; at the top, walk off onto the ledge.",
};
