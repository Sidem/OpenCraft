//! Writes a creative showcase save with every building, machine, train, lighting fixture, decor/house/ceramic block,
//! wood, ore, natural block and shape side by side on a flat sky plaza (ignored: a tool, not a check):
//!   cargo test -q -p tekbloom-engine building_gallery -- --ignored --nocapture
//! Output: `artifacts/building-gallery.raw.ocworld` (raw save bytes; gzip to `artifacts/building-gallery.ocworld`).
//! Every building faces South (+Z) with its front edge aligned on the row line, separated by 2-block gaps and wide
//! walkways with Note Signs labeling every row.

use std::collections::HashSet;

use super::run_until_ready;
use crate::block::*;
use crate::colour;
use crate::factory::{self, footprint};
use crate::item::{LOCOMOTIVE, WAGON};
use crate::math::IVec3;
use crate::shape;
use crate::Game;

const SEED: u32 = 42;
const FLOOR_Y: i32 = 140;
const SIGN_BG: u32 = 0x1e2430;
const SIGN_INK: u32 = 0xf5f0e1;

pub(super) fn place_direct_machine(g: &mut Game, pos: IVec3, block: BlockId, facing: u8, tier: u8) {
    if matches!(block, UNDERPASS_IN | UNDERPASS_OUT) {
        let exit = pos + factory::DIRS[(facing % 4) as usize];
        g.sim.world.set_block_anywhere_later(pos, UNDERPASS_IN);
        g.sim.world.set_block_anywhere_later(exit, UNDERPASS_IN);
        g.sim.factory.add_pass(&factory::PassPlan { entry: pos, exit, slot: 0, facing, exit_facing: facing }, tier);
        return;
    }
    if let Some(fp) = footprint::of(block) {
        let cells = fp.cells(pos, footprint::layout_dir(block, facing));
        for (i, &c) in cells.iter().enumerate() {
            g.sim.world.set_block_anywhere_later(c, if i == 0 { block } else { MACHINE_PART });
        }
    } else {
        g.sim.world.set_block_anywhere_later(pos, block);
    }
    g.sim.factory.place(&mut g.sim.world, block, pos, facing, pos - IVec3::new(0, 1, 0), tier);
}

pub(super) fn fp_size(block: BlockId) -> [i32; 3] {
    footprint::of(block).map_or([1, 1, 1], |fp| fp.size)
}

fn put_sign(g: &mut Game, x: i32, y: i32, z: i32, text: &str) {
    g.place_at(x, y, z, SIGN, 0);
    g.edit_sign(x, y, z, text, SIGN_BG, SIGN_INK);
    g.run_ticks(1);
}

/// Places a row of machines along +X with front edges aligned at `z`, facing South (`facing = 0`).
/// Returns the next row's Z coordinate (further North).
fn place_machine_row(
    g: &mut Game,
    x_start: i32,
    z: i32,
    label: &str,
    blocks: &[BlockId],
    placed: &mut HashSet<BlockId>,
) -> i32 {
    put_sign(g, x_start - 4, FLOOR_Y + 1, z, label);
    let mut x = x_start;
    let mut max_d = 1;
    for &b in blocks {
        let [w, d, _h] = fp_size(b);
        max_d = max_d.max(d);
        let anchor = IVec3::new(x, FLOOR_Y + 1, z);
        // Appropriate substrate under extractors / water machines.
        match b {
            COAL_MINER => {
                g.sim.world.set_block_anywhere_later(anchor - IVec3::new(0, 1, 0), COAL_ORE);
            }
            MINER => {
                g.sim.world.set_block_anywhere_later(anchor - IVec3::new(0, 1, 0), IRON_ORE);
            }
            PUMPJACK => g.fill_blocks(x, FLOOR_Y, z - d + 1, x + w - 1, FLOOR_Y, z, OIL_SAND),
            GAS_WELL => g.fill_blocks(x, FLOOR_Y, z - d + 1, x + w - 1, FLOOR_Y, z, GAS_SHALE),
            FORESTER => g.fill_blocks(x - 1, FLOOR_Y, z - 4, x + 1, FLOOR_Y, z - 1, GRASS),
            WATER_WHEEL => g.fill_blocks(x, FLOOR_Y, z - d + 1, x + w - 1, FLOOR_Y, z, WATER),
            PUMP => {
                g.sim.world.set_block_anywhere_later(IVec3::new(x, FLOOR_Y, z - 1), WATER);
            }
            CABLE => {
                // Small stone bracket holding the hanging cable.
                g.fill_blocks(x, FLOOR_Y + 1, z - 1, x, FLOOR_Y + 3, z - 1, STONE_BRICKS);
                g.sim.world.set_block_anywhere_later(IVec3::new(x, FLOOR_Y + 3, z), STONE_BRICKS);
            }
            _ => {}
        }
        let y = if b == CABLE { FLOOR_Y + 2 } else { FLOOR_Y + 1 };
        place_direct_machine(g, IVec3::new(x, y, z), b, 0, 0);
        placed.insert(b);
        x += w + 2;
    }
    z - max_d - 6
}

fn place_rail_row(g: &mut Game, x_start: i32, z: i32, placed: &mut HashSet<BlockId>) -> i32 {
    put_sign(g, x_start - 4, FLOOR_Y + 1, z, "ROW 8\nRAIL, DOCKS\n& TRAINS");
    let nodes = [0, 8, 16, 24, 32];
    for &dx in &nodes {
        g.place_at(x_start + dx, FLOOR_Y + 1, z, RAIL, 64);
    }
    for pair in nodes.windows(2) {
        g.connect_at(x_start + pair[0], FLOOR_Y + 1, z, x_start + pair[1], FLOOR_Y + 1, z);
    }
    g.place_at(x_start + 8, FLOOR_Y + 1, z, LOADING_DOCK, 64);
    g.place_at(x_start + 24, FLOOR_Y + 1, z, UNLOADING_DOCK, 64);
    g.sim.factory.set_signal(IVec3::new(x_start + 16, FLOOR_Y + 1, z), true);
    g.train_at(x_start, FLOOR_Y + 1, z, LOCOMOTIVE.0);
    g.train_at(x_start, FLOOR_Y + 1, z, WAGON.0);
    placed.insert(RAIL);
    placed.insert(LOADING_DOCK);
    placed.insert(UNLOADING_DOCK);
    z - 8
}

fn place_tier_row(g: &mut Game, x_start: i32, z: i32) -> i32 {
    put_sign(g, x_start - 4, FLOOR_Y + 1, z, "ROW 9\nTIER MARKS\nMk1 - Mk5");
    let samples: &[(BlockId, u8)] = &[(BELT, 4), (MINER, 5), (POLE, 4), (STORAGE, 5), (ASSEMBLER, 5)];
    let mut x = x_start;
    for &(b, tiers) in samples {
        let [w, _d, _h] = fp_size(b);
        for t in 0..tiers {
            if b == MINER {
                g.sim.world.set_block_anywhere_later(IVec3::new(x, FLOOR_Y, z), IRON_ORE);
            }
            place_direct_machine(g, IVec3::new(x, FLOOR_Y + 1, z), b, 0, t);
            x += w + 1;
        }
        x += 2;
    }
    z - 8
}

fn place_fixtures_row(g: &mut Game, x_start: i32, z: i32) -> i32 {
    put_sign(g, x_start - 4, FLOOR_Y + 1, z, "ROW 10\nLIGHTS, DOORS\n& FIXTURES");
    let mut x = x_start;
    let y = FLOOR_Y + 1;
    // Street lamp (1x1x4)
    g.place_at(x, y, z, STREET, 2);
    x += 3;
    // Lamp, Torch, Panel Light
    for &b in &[LAMP, TORCH, PANEL_LIGHT] {
        g.sim.world.set_block_anywhere_later(IVec3::new(x, y, z), b);
        x += 2;
    }
    // LED lamps: 3 brightness steps + 5 colours
    let leds: &[(u32, u32)] = &[
        (0, 0xfff3d6),
        (1, 0xfff3d6),
        (2, 0xfff3d6),
        (2, 0xff4444),
        (2, 0x44dd66),
        (2, 0x4488ff),
        (2, 0xffaa22),
        (2, 0xcc55ff),
    ];
    for &(step, rgb) in leds {
        g.place_at(x, y, z, LED, 0);
        g.set_led(x, y, z, step, rgb);
        g.run_ticks(1);
        x += 2;
    }
    // Sample Note Sign
    put_sign(g, x, y, z, "NOTE SIGN\nSample Text");
    x += 4;
    // Ladder on a 2-tall stone post (flat against North face, dir = 0)
    g.fill_blocks(x, y, z - 1, x, y + 1, z - 1, STONE_BRICKS);
    g.sim.world.set_shaped_anywhere(IVec3::new(x, y, z), LADDER, shape::ladder_shape(0));
    g.sim.world.set_shaped_anywhere(IVec3::new(x, y + 1, z), LADDER, shape::ladder_shape(0));
    x += 3;
    // Hanging rope from a 4-tall arch
    g.fill_blocks(x, y, z - 1, x, y + 3, z - 1, STONE_BRICKS);
    g.sim.world.set_block_anywhere_later(IVec3::new(x, y + 3, z), STONE_BRICKS);
    g.fill_blocks(x, y, z, x, y + 2, z, ROPE);
    x += 3;
    // 1x2 flat doors (Oak closed/open, Iron closed/open, plus all 9 other woods closed/open)
    for &b in &[WOOD_DOOR, WOOD_DOOR_OPEN, IRON_DOOR, IRON_DOOR_OPEN] {
        g.sim.world.set_shaped_anywhere(IVec3::new(x, y, z), b, shape::door_lower(2));
        g.sim.world.set_shaped_anywhere(IVec3::new(x, y + 1, z), b, shape::door_upper(2));
        x += 2;
    }
    for w in 0..OTHER_WOODS {
        let closed = door_of(w);
        let open = toggled(closed).unwrap();
        g.sim.world.set_shaped_anywhere(IVec3::new(x, y, z), closed, shape::door_lower(2));
        g.sim.world.set_shaped_anywhere(IVec3::new(x, y + 1, z), closed, shape::door_upper(2));
        g.sim.world.set_shaped_anywhere(IVec3::new(x + 1, y, z), open, shape::door_lower(2));
        g.sim.world.set_shaped_anywhere(IVec3::new(x + 1, y + 1, z), open, shape::door_upper(2));
        x += 3;
    }
    z - 7
}

fn place_blocks_row(g: &mut Game, x_start: i32, z: i32) -> i32 {
    put_sign(g, x_start - 4, FLOOR_Y + 1, z, "ROW 11\nDECOR, HOUSE,\nCLAY & GLASS");
    let mut x = x_start;
    let y = FLOOR_Y + 1;
    let blocks: &[BlockId] = &[
        CONCRETE,
        BASALT_TILES,
        GRANITE_BRICKS,
        SANDSTONE_BRICKS,
        SLAG_BRICKS,
        STONE_BRICKS,
        GLASS,
        FRAMED_GLASS,
        METAL_PANEL,
        CATWALK,
        RAILING,
        RED_ROOF,
        SLATE_ROOF,
        GREEN_ROOF,
        THATCH,
        TIMBER_FRAME,
        WOOD_FLOOR,
        WINDOW,
        CHIMNEY_BRICKS,
        PLASTER,
        CLAY_BRICKS,
        TERRACOTTA,
        PORCELAIN,
        TURQUOISE_TILES,
        AMBER_TILES,
        RUSTED_PLATING,
        RUSTED_MACHINE,
        RUSTED_GIRDER,
        LOGBOOK,
        VAULT_DOOR,
    ];
    for &b in blocks {
        g.sim.world.set_block_anywhere_later(IVec3::new(x, y, z), b);
        x += 2;
    }
    // 16 Painted Concretes (1..=16) right behind the first half, and 16 Stained Glasses beside them
    let wall_z = z - 3;
    let mut wx = x_start;
    for hue in 1..=(colour::COUNT as u8) {
        let p = IVec3::new(wx, y, wall_z);
        g.sim.world.set_block_anywhere_later(p, CONCRETE);
        g.sim.world.set_paint_anywhere(p, colour::all_faces(hue));
        wx += 1;
    }
    wx += 2;
    for i in 0..(STAINED_GLASS_COUNT as BlockId) {
        g.sim.world.set_block_anywhere_later(IVec3::new(wx, y, wall_z), STAINED_GLASS_FIRST + i);
        wx += 1;
    }
    z - 9
}

fn place_woods_nature_shapes_row(g: &mut Game, x_start: i32, z: i32) -> i32 {
    put_sign(g, x_start - 4, FLOOR_Y + 1, z, "ROW 12\nWOODS, ORES\n& SHAPES");
    let mut x = x_start;
    let y = FLOOR_Y + 1;
    // Woods: (log, planks, floor, leaves, sapling)
    let woods: &[(BlockId, BlockId, BlockId, BlockId, BlockId)] = &[
        (LOG, PLANKS, WOOD_FLOOR, LEAVES, SAPLING),
        (BIRCH_LOG, planks_of(0), floor_of(0), BIRCH_LEAVES, BIRCH_SAPLING),
        (PINE_LOG, planks_of(1), floor_of(1), PINE_LEAVES, PINE_SAPLING),
        (PALM_LOG, planks_of(2), floor_of(2), PALM_FRONDS, PALM_SAPLING),
        (CHERRY_LOG, planks_of(3), floor_of(3), CHERRY_BLOSSOM, CHERRY_SAPLING),
        (BAOBAB_LOG, planks_of(4), floor_of(4), BAOBAB_LEAVES, BAOBAB_SAPLING),
        (ACACIA_LOG, planks_of(5), floor_of(5), ACACIA_LEAVES, ACACIA_SAPLING),
        (REDWOOD_LOG, planks_of(6), floor_of(6), REDWOOD_NEEDLES, REDWOOD_SAPLING),
        (EUCALYPTUS_LOG, planks_of(7), floor_of(7), EUCALYPTUS_LEAVES, EUCALYPTUS_SAPLING),
        (BAMBOO, planks_of(8), floor_of(8), BAMBOO_LEAVES, BAMBOO_SHOOT),
    ];
    for &(log, planks, floor, leaves, sapling) in woods {
        g.sim.world.set_block_anywhere_later(IVec3::new(x, y, z), log);
        g.sim.world.set_block_anywhere_later(IVec3::new(x + 1, y, z), planks);
        g.sim.world.set_block_anywhere_later(IVec3::new(x + 2, y, z), floor);
        g.sim.world.set_block_anywhere_later(IVec3::new(x + 3, y, z), leaves);
        g.sim.world.set_block_anywhere_later(IVec3::new(x + 4, FLOOR_Y, z), GRASS);
        g.sim.world.set_block_anywhere_later(IVec3::new(x + 4, y, z), sapling);
        x += 6;
    }
    // Snag + Cactus
    g.sim.world.set_block_anywhere_later(IVec3::new(x, y, z), SNAG_LOG);
    g.sim.world.set_block_anywhere_later(IVec3::new(x + 2, FLOOR_Y, z), SAND);
    g.sim.world.set_block_anywhere_later(IVec3::new(x + 2, y, z), CACTUS);

    // Row 12b (3 blocks north): Natural blocks, Ores & Block Shapes
    let nz = z - 4;
    let mut nx = x_start;
    let nature: &[BlockId] = &[
        STONE,
        GRANITE,
        SANDSTONE,
        BASALT,
        LIMESTONE,
        DIRT,
        GRASS,
        SAND,
        SLAG,
        SPENT_ROCK,
        BEDROCK,
        ICE,
        SPRING,
        CLAY,
        KAOLIN,
        COAL_ORE,
        IRON_ORE,
        COPPER_ORE,
        QUARTZ_ORE,
        BAUXITE_ORE,
        OIL_SAND,
        URANIUM_ORE,
        GAS_SHALE,
        RUSTY_SOIL,
        DARK_SOIL,
        GREEN_SOIL,
        PALE_SOIL,
        RUSTY_SAND,
        DARK_SAND,
        GREEN_SAND,
        PALE_SAND,
    ];
    for &b in nature {
        g.sim.world.set_block_anywhere_later(IVec3::new(nx, y, nz), b);
        nx += 2;
    }
    // Shapes showcase
    nx += 2;
    let shapes: &[(BlockId, u8)] = &[
        (STONE_BRICKS, shape::SLAB_B1),
        (STONE_BRICKS, shape::SLAB_B2),
        (STONE_BRICKS, shape::SLAB_B3),
        (STONE_BRICKS, shape::SLAB_T2),
        (STONE_BRICKS, shape::VSLAB_HALF_BASE),
        (STONE_BRICKS, shape::VSLAB_QUARTER_BASE),
        (STONE_BRICKS, shape::STAIR_BASE),
        (STONE_BRICKS, shape::STAIR_INV_BASE),
        (RED_ROOF, shape::SLOPE_BASE),
        (RED_ROOF, shape::SLOPE_INV_BASE),
    ];
    for &(b, s) in shapes {
        g.sim.world.set_shaped_anywhere(IVec3::new(nx, y, nz), b, s);
        nx += 2;
    }
    nz - 6
}

#[test]
#[ignore]
fn building_gallery() {
    let mut g = Game::new_creative(SEED, 6);
    run_until_ready(&mut g);

    // Clear weather + crisp bright late-morning sun.
    let clear_in = g.weather_ahead(0);
    if clear_in > 0.0 {
        g.skip_time(clear_in);
    }
    let tod = g.time_of_day();
    if !(0.38..=0.58).contains(&tod) {
        let ahead = (0.43 - tod + 1.0) % 1.0;
        g.skip_time(ahead * g.day_seconds());
    }

    let x0 = 0;
    let z0 = 0;
    // Large flat concrete plaza at FLOOR_Y, wide enough for all 12 rows.
    let (xa, xb) = (x0 - 10, x0 + 96);
    let (za, zb) = (z0 - 132, z0 + 12);
    g.fill_blocks(xa, FLOOR_Y - 1, za, xb, FLOOR_Y - 1, zb, STONE);
    g.fill_blocks(xa, FLOOR_Y, za, xb, FLOOR_Y, zb, CONCRETE);
    g.fill_blocks(xa, FLOOR_Y + 1, za, xb, FLOOR_Y + 18, zb, AIR);
    // Subtle dark walkway strip along the West entrance avenue.
    g.fill_blocks(x0 - 6, FLOOR_Y, za + 2, x0 - 2, FLOOR_Y, zb - 2, BASALT_TILES);

    let mut placed = HashSet::new();
    let mut z = z0;

    z = place_machine_row(
        &mut g,
        x0,
        z,
        "ROW 1\nLOGISTICS &\nSTORAGE",
        &[
            BELT,
            RAMP_UP,
            RAMP_DOWN,
            LIFT,
            UNDERPASS_IN,
            UNDERPASS_OUT,
            POWER_BELT,
            SPLITTER,
            FILTER,
            MERGER,
            BELT_EJECTOR,
            STORAGE,
            SILO,
            SENSOR,
            LOGIC_BENCH,
            WINCH,
            UPGRADER,
        ],
        &mut placed,
    );
    z = place_machine_row(
        &mut g,
        x0,
        z,
        "ROW 2\nEXTRACTION &\nWATER",
        &[COAL_MINER, MINER, QUARRY, PUMPJACK, GAS_WELL, FORESTER, THUMPER, SITE_GRADER, PUMP, PIPE, OUTLET],
        &mut placed,
    );
    z = place_machine_row(
        &mut g,
        x0,
        z,
        "ROW 3\nSMELTING &\nPROCESSING",
        &[
            SMELTER,
            CONSTRUCTOR,
            CRUSHER,
            ASSEMBLER,
            BLAST_FURNACE,
            ARC_FURNACE,
            GLASS_KILN,
            WASHER,
            RECYCLER,
            ELECTROLYTIC_CELL,
        ],
        &mut placed,
    );
    z = place_machine_row(
        &mut g,
        x0,
        z,
        "ROW 4\nPOWER &\nWIRING",
        &[
            GENERATOR,
            BOILER,
            TURBINE,
            WATER_WHEEL,
            SOLAR_PANEL,
            ACCUMULATOR,
            DIESEL_GENERATOR,
            GAS_TURBINE,
            REACTOR,
            COOLING_TOWER,
            POLE,
            LONG_POLE,
            CABLE,
        ],
        &mut placed,
    );
    z = place_machine_row(
        &mut g,
        x0,
        z,
        "ROW 5\nCHEMISTRY &\nNATURAL GAS",
        &[REFINERY, CRACKER, CHEMICAL_PLANT, ELECTROLYSER, CENTRIFUGE, WELLHEAD_SEPARATOR, GAS_PLANT, STEAM_REFORMER],
        &mut placed,
    );
    z = place_machine_row(
        &mut g,
        x0,
        z,
        "ROW 6\nRESEARCH, AI,\nLASERS, DRONES",
        &[
            LAB,
            RESEARCH_CENTER,
            CHIP_FAB,
            DATACENTER,
            AI_LAB,
            OPTIMIZER,
            FIBRE_NODE,
            LASER_EMITTER,
            LASER_MIRROR,
            LASER_RECEIVER,
            DATA_RECEIVER,
            DRONE_PORT,
            SWARM_HUB,
            WEATHER_STATION,
        ],
        &mut placed,
    );
    z = place_machine_row(
        &mut g,
        x0,
        z,
        "ROW 7\nMEGASTRUCTURES\nSPACE & TOWNS",
        &[TOWN_DEPOT, ELEVATOR_ANCHOR, GROUND_STATION, POD_LAUNCHER, LANDING_PAD, RECTENNA, LAUNCH_SITE],
        &mut placed,
    );
    z = place_rail_row(&mut g, x0, z, &mut placed);
    z = place_tier_row(&mut g, x0, z);
    z = place_fixtures_row(&mut g, x0, z);
    z = place_blocks_row(&mut g, x0, z);
    let final_z = place_woods_nature_shapes_row(&mut g, x0, z);

    // Assert every non-legacy machine in `factory::machine` is present!
    let legacy = [MINER_MK2, FAST_BELT];
    let missing: Vec<_> = (0..BLOCK_COUNT as BlockId)
        .filter(|&b| factory::machine(b).is_some() && !legacy.contains(&b) && !placed.contains(&b))
        .map(|b| (b, crate::block::def(b).name))
        .collect();
    assert!(missing.is_empty(), "Missing machines from gallery: {missing:?}");

    // Start player on the south-west entrance plaza, hovering slightly, looking north-east across all rows.
    g.toggle_fly();
    g.teleport((x0 - 4) as f64 + 0.5, (FLOOR_Y + 4) as f64, (z0 + 7) as f64 + 0.5);
    g.set_look(0.35, -0.22);
    g.run_ticks(5);

    let bytes = g.save();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("building-gallery.raw.ocworld");
    std::fs::write(&path, &bytes).unwrap();
    println!(
        "wrote {} ({} bytes); {} unique machines placed; rows span z={}..={}",
        path.display(),
        bytes.len(),
        placed.len(),
        final_z,
        z0
    );

    // Verify round-trip reload.
    let back = Game::load(&bytes, 6).expect("saved building gallery loads cleanly");
    assert!(back.is_creative());
    assert!(back.sim.factory.count(factory::Kind::Process) > 50);
}
