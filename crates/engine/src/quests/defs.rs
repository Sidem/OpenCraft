//! Static chapter and quest metadata (`CHAPTERS`, `QUESTS`) for the 18 early-game quests (`quests/`).
//!
//! Owns: human-facing quest titles, subtitles, guidance blurbs, chapter assignments, icons, and next-step item chips.
//! Invariants: `QUESTS` is append-only once released (saved `Quests::done` bits index it, max 56). Every blurb has
//! balanced `*emphasis*` and `[keycap]` pairs (verified by `quests/tests.rs`).
//! To extend: append a `QuestDef` here and add its live evaluation arm in `quests/eval.rs`.

use crate::block::{
    BELT, COAL_MINER, COAL_ORE, CONSTRUCTOR, COPPER_ORE, FILTER, GENERATOR, IRON_ORE, LAB, LIFT, LOG, MERGER, MINER,
    MINER_MK2, POLE, QUARRY, SMELTER, SPLITTER, STORAGE, TORCH,
};
use crate::item::{
    ItemId, COPPER_INGOT, COPPER_WIRE, GEAR, GREEN_KIT, GREEN_PACK, IRON_INGOT, IRON_PLATE, IRON_ROD, RED_PACK,
    SCANNER, SCANNER_MK2, SCREW, STICK,
};

use super::ChapterInfo;

pub(super) const fn b(block: crate::block::BlockId) -> ItemId {
    ItemId::block(block)
}

/// First Electric Grid gather quest index (`22 iron, 8 copper, 12 stone, 2 sticks`).
pub const FIRST_GRID_GATHER_ID: usize = 2;
/// First Electric Grid build & wire quest index (`1× Generator + 1+ Pole + 1× Miner Mk1`).
pub const FIRST_GRID_CRAFT_ID: usize = 3;
/// Index of the "Light the Night" torch side quest in `QUESTS`.
pub const TORCH_QUEST_ID: usize = 17;

pub const CHAPTERS: &[ChapterInfo] = &[
    ChapterInfo { title: "Opening", subtitle: "Repair the line & fire up fuel miners", accent: "#4ade80" },
    ChapterInfo {
        title: "First Electric Grid",
        subtitle: "Power one electric miner & let it pay for expansion",
        accent: "#fa9549",
    },
    ChapterInfo {
        title: "Expand & Automate",
        subtitle: "Power coal, iron & copper, then belt smelters & constructors",
        accent: "#38bdf8",
    },
    ChapterInfo {
        title: "Science & Research",
        subtitle: "Build a lab, craft packs & unlock Mk2 kits",
        accent: "#a78bfa",
    },
    ChapterInfo {
        title: "Scanner & Deep Ore",
        subtitle: "Survey underground & quarry to rich veins",
        accent: "#34d399",
    },
    ChapterInfo { title: "Side Quests", subtitle: "Handy survival & lighting tips", accent: "#c084fc" },
];

pub struct QuestDef {
    pub chapter: u8,
    pub icon: ItemId,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub blurb: &'static str,
    pub unlocks: &'static [ItemId],
}

pub const QUESTS: &[QuestDef] = &[
    // --- Chapter 0: Opening (0..2) ---
    QuestDef {
        chapter: 0,
        icon: b(BELT),
        title: "Mend the Iron Line",
        subtitle: "Reconnect the loose belt and get the starter furnace running",
        blurb: "You diagnosed a stopped factory line, replaced the missing *Conveyor Belt*, turned it with [R] \
                toward the furnace, and watched iron ingots flow into storage.",
        unlocks: &[b(BELT), b(SMELTER), IRON_INGOT],
    },
    QuestDef {
        chapter: 0,
        icon: b(COAL_MINER),
        title: "Starter Fuel Miners",
        subtitle: "Craft and light Burner Miners on coal and iron",
        blurb: "You built two *Burner Miners* (runs on fuel, mines any ore), placed a storage box beside your coal \
                miner, and lit both starter deposits so ore keeps coming while you work.",
        unlocks: &[b(COAL_MINER), b(STORAGE), b(COAL_ORE)],
    },
    // --- Chapter 1: First Electric Grid (2..4) ---
    QuestDef {
        chapter: 1,
        icon: b(COPPER_ORE),
        title: "Gather for Your First Grid",
        subtitle: "22 iron, 8 copper, 12 stone & 2 sticks for 1× Generator, 1× Miner Mk1 & 2× Poles",
        blurb: "Bring iron ore from your iron miner into the lit smelter (refuel it from your coal box if needed). \
                For your first *8 copper*, move a *Burner Miner* to copper or craft a third (11 iron + 8 stone extra, \
                outside this electric budget) — hand-mining wastes most of each block. Dig a stepped trench or \
                nearby stone for *12 stone*, and chop wood for *2 sticks*.",
        unlocks: &[b(GENERATOR), b(MINER), b(POLE)],
    },
    QuestDef {
        chapter: 1,
        icon: b(GENERATOR),
        title: "Light One Powered Grid",
        subtitle: "Build, fuel & wire 1× Coal Generator, 1+ Pole, and 1× Miner Mk1",
        blurb: "Craft a *Coal Generator*, *2 Power Poles*, and *1 Miner Mk1* in [E]. Place and fuel the generator \
                with coal, place a *Power Pole* within 5 blocks — placing selects it automatically! Aim at the \
                generator and [Right-click] to connect, then aim at your *Miner Mk1* (copper is a great first site!) \
                and [Right-click] to watch *5 kW* draw and fast ore arrive.",
        unlocks: &[b(GENERATOR), b(POLE), b(MINER)],
    },
    // --- Chapter 2: Expand & Automate (4..10) ---
    QuestDef {
        chapter: 2,
        icon: b(COAL_ORE),
        title: "Expand: Electric Coal Miner",
        subtitle: "Your generator uses coal — power a Miner Mk1 on Coal",
        blurb: "Your generator burns coal. Can the coal mine feed it? Decide whether to move the generator to coal, \
                chain *Power Poles* over, or run a belt. The full 3-miner kit (*50 iron*, *19 copper*, *12 stone*, \
                *12 sticks*) is tracked below as a planning guide — working grids always earn credit even with fewer poles.",
        unlocks: &[b(MINER), b(POLE), b(COAL_ORE)],
    },
    QuestDef {
        chapter: 2,
        icon: b(IRON_ORE),
        title: "Expand: Electric Iron Miner",
        subtitle: "Power an electric Miner Mk1 on an iron deposit",
        blurb: "Place a *Miner Mk1* against an *iron ore* block and connect it to your power grid. With coal and \
                iron both electric, you'll keep 60% of every ore block automatically.",
        unlocks: &[b(IRON_ORE), IRON_INGOT],
    },
    QuestDef {
        chapter: 2,
        icon: b(COPPER_ORE),
        title: "Expand: Electric Copper Miner",
        subtitle: "Power an electric Miner Mk1 on a copper deposit",
        blurb: "Set a *Miner Mk1* on *copper ore* and connect it to your power grid. Steady copper funds more poles, \
                constructors, labs, and science packs.",
        unlocks: &[b(COPPER_ORE), COPPER_INGOT],
    },
    QuestDef {
        chapter: 2,
        icon: b(SMELTER),
        title: "Coal Lines to Smelters",
        subtitle: "Belt coal fuel & ore into furnaces automatically",
        blurb: "Stop carrying coal by hand! Drag belts ([Right-click] and drag) from your *coal miner* into your \
                *Stone Furnace* so it stays fueled, feed ore in on another belt, and pull ingots out onto a belt or \
                *Storage Box*.",
        unlocks: &[b(BELT), b(STORAGE), IRON_INGOT],
    },
    QuestDef {
        chapter: 2,
        icon: b(CONSTRUCTOR),
        title: "Power & Set a Constructor",
        subtitle: "Connect a constructor to power and automate plates, rods or wire",
        blurb: "A *Constructor* turns ingots into *plates*, *rods*, *screws*, and *wire* automatically so you stop \
                waiting on hand crafts. Place one, wire it to a power pole, and [Right-click] it to pick a recipe.",
        unlocks: &[IRON_PLATE, IRON_ROD, COPPER_WIRE, SCREW],
    },
    QuestDef {
        chapter: 2,
        icon: b(SPLITTER),
        title: "Split & Route Your Belts",
        subtitle: "Lay 40 belts to unlock Splitters, Mergers & Filters",
        blurb: "Laying *40 belts* automatically completes the *Belt Routing* deed! Place a *Splitter*, *Merger*, or \
                *Filter* to share one coal line cleanly between your generators and smelters.",
        unlocks: &[b(SPLITTER), b(MERGER), b(FILTER)],
    },
    // --- Chapter 3: Science & Research (10..14) ---
    QuestDef {
        chapter: 3,
        icon: b(LAB),
        title: "Build a Research Lab",
        subtitle: "15 iron ingots & 4 copper ingots → craft, place & power a Lab",
        blurb: "A *Research Lab* consumes science packs to unlock scanners, steel, Mk2 kits, trains, and drones. \
                Smelt the ingots, craft a lab in [E], place it down, and wire it to a power pole (*10 kW*).",
        unlocks: &[b(LAB), RED_PACK],
    },
    QuestDef {
        chapter: 3,
        icon: RED_PACK,
        title: "Craft White Science Packs",
        subtitle: "15 packs = 30 iron ingots + 15 copper ingots → load into Lab",
        blurb: "Each *White Science Pack* needs *2 iron ingots* and *1 copper ingot* worth of parts. Craft *15 packs* \
                in [E] (or feed them from constructors) and drop or belt them into your *Research Lab*.",
        unlocks: &[RED_PACK, b(LAB)],
    },
    QuestDef {
        chapter: 3,
        icon: SCANNER,
        title: "First Research Breakthrough",
        subtitle: "Open [T], pick a White tech & finish your first unlock",
        blurb:
            "Press [T] to open the *Research Tree* and choose a starter tech — *Ore Scanning* (for deep ore), \
                *Underpasses*, or *Masonry* are great first picks. Keep your lab powered and stocked until it finishes!",
        unlocks: &[SCANNER, b(LIFT)],
    },
    QuestDef {
        chapter: 3,
        icon: GREEN_KIT,
        title: "Green Science & Upgrade Kits",
        subtitle: "Unlock Mechanics, craft Green Kits & upgrade to Mk2",
        blurb: "Finish 3 White techs/deeds and craft a *Green Science Pack* to open the *Green Ring*. Research \
                *Mechanics* for *Green Kits*, then hold kits and [Right-click] a machine or drag along belts to \
                upgrade them to *Mk2*!",
        unlocks: &[GREEN_PACK, GREEN_KIT, b(MINER_MK2), GEAR],
    },
    // --- Chapter 4: Scanner & Deep Ore (14..17) ---
    QuestDef {
        chapter: 4,
        icon: SCANNER,
        title: "Scan for Underground Ore",
        subtitle: "Equip the Scanner and ping hidden deposits with [G]",
        blurb: "Surface outcrops are small — the real riches lie below. After researching *Ore Scanning*, craft a \
                *Scanner* in [E], put it in your left hand with [J] (or hold it), and press [G] to reveal underground \
                *veins* and *lodes* within 48 blocks.",
        unlocks: &[SCANNER, b(QUARRY)],
    },
    QuestDef {
        chapter: 4,
        icon: b(QUARRY),
        title: "Quarry to Deep Veins & Lodes",
        subtitle: "Power a Quarry and excavate down to underground ore",
        blurb: "A *Quarry* digs a real pit in front of it (*10 kW*) while leaving ore standing for miners! Place it \
                above a scanned deposit, [Right-click] to set width & depth, add an output box/belt, and uncover a \
                *Vein* or *Lode*.",
        unlocks: &[b(QUARRY), b(LIFT)],
    },
    QuestDef {
        chapter: 4,
        icon: b(MINER_MK2),
        title: "Tap a Deep Vein or Lode",
        subtitle: "Mine high-grade underground ore & haul it to the surface",
        blurb: "Deep *Veins* hold 10× the ore per block of outcrops, and *Lodes* hold 20×! Place an electric *Miner* \
                directly on your uncovered vein or lode, wire it down the shaft, and run belts or *Lifts* to carry \
                its ore out.",
        unlocks: &[b(MINER), b(LIFT), SCANNER_MK2],
    },
    // --- Chapter 5: Side Quests (17..) ---
    QuestDef {
        chapter: 5,
        icon: b(TORCH),
        title: "Light the Night",
        subtitle: "Craft torches, place one, and hold one in your left hand ([J])",
        blurb: "Darkness slows mining and hides shafts! Craft *Torches* in [E] (*1 stick + 1 coal* makes 4), \
                [Right-click] blocks or walls to light up your camp, and press [J] while holding a torch to carry \
                it in your *left hand* while building.",
        unlocks: &[b(TORCH), STICK, b(LOG)],
    },
];
