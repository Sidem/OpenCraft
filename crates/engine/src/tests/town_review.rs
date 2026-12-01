//! Writes a creative review savegame showcasing the reworked towns (all 4 kinds across stages 1-5),
//! pitched/stepped/sloped roofs, flat 1×2 doors (all 11 types closed & open), flat wall ladders on all
//! 4 facings, plus a real live growing Harbour town on natural coastal terrain right beside the plaza:
//!   cargo test -q -p opencraft-engine town_review -- --ignored --nocapture
//! Output: `artifacts/town-rework-review.raw.ocworld` (gzip to `artifacts/town-rework-review.ocworld`).

use super::run_until_ready;
use crate::action::Action;
use crate::block::*;
use crate::item::ItemId;
use crate::math::IVec3;
use crate::settlements::{self, Town, KINDS, ORDERS, PALETTES, SPAWN_CLEAR};
use crate::shape;
use crate::sim::PlayerId;
use crate::worldgen::{Water, WorldGen, SEA_LEVEL};
use crate::Game;

const SEED: u32 = 2024;
const P: PlayerId = PlayerId(0);
const SIGN_BG: u32 = 0x1e2430;
const SIGN_INK: u32 = 0xf5f0e1;

fn put_sign(g: &mut Game, x: i32, y: i32, z: i32, text: &str) {
    g.place_at(x, y, z, SIGN, 0);
    g.edit_sign(x, y, z, text, SIGN_BG, SIGN_INK);
    g.run_ticks(1);
}

fn find_harbour_site(gen: &WorldGen) -> IVec3 {
    const STEP: i32 = 24;
    for r in SPAWN_CLEAR / STEP..=2400 / STEP {
        let side = 2 * r + 1;
        for k in 0..side * side {
            let (i, j) = (k % side - r, k / side - r);
            if i.abs().max(j.abs()) != r {
                continue;
            }
            let (x, z) = (i * STEP, j * STEP);
            if gen.open_water(x, z) == Some(Water::Sea) {
                let y = gen.height_at(x, z).max(SEA_LEVEL) + 1;
                return IVec3::new(x, y, z);
            }
        }
    }
    panic!("no harbour site found");
}

fn stamp_building(g: &mut Game, corner: IVec3, kind: usize, stage: usize, idx: usize, door_side: u8) {
    let s = &settlements::BUILDINGS[stage][idx];
    for c in settlements::cells(s, &PALETTES[kind], door_side) {
        if c.pos.y < -1 {
            continue;
        }
        let at = corner + c.pos;
        if c.shape == shape::FULL {
            g.sim.world.set_block_anywhere_later(at, c.block);
        } else {
            g.sim.world.set_shaped_anywhere(at, c.block, c.shape);
        }
    }
}

fn build_doors_and_ladders_pavilion(g: &mut Game, x0: i32, floor_y: i32, z: i32) {
    let y = floor_y + 1;
    put_sign(
        g,
        x0 - 4,
        y,
        z + 2,
        "DOORS & LADDERS\nFlat wall ladders (4 sides)\nAll 11 1x2 flat doors\nRight-click to open/close",
    );

    // 4-tall climbable stone-brick pillar with flat wall ladders on N, E, S, W faces.
    let px = x0 + 2;
    let pz = z;
    g.fill_blocks(px, y, pz, px, y + 3, pz, STONE_BRICKS);
    g.sim.world.set_shaped_anywhere(IVec3::new(px, y + 4, pz), STONE_BRICKS, shape::SLAB_B2);
    for (dir, off) in crate::factory::DIRS.iter().enumerate() {
        let cell = IVec3::new(px, y, pz) - *off;
        for dy in 0..4 {
            g.sim.world.set_shaped_anywhere(cell + IVec3::new(0, dy, 0), LADDER, shape::ladder_shape(dir as u8));
        }
    }
    put_sign(g, px, y, pz + 3, "WALL LADDERS\nFlat on all 4 sides\nWalk up & jump to climb");

    // Arcade wall showcasing all 11 1x2 doors (Closed + Open pairs, facing South +Z).
    let mut doors: Vec<BlockId> = vec![WOOD_DOOR, IRON_DOOR];
    for w in 0..OTHER_WOODS {
        doors.push(door_of(w));
    }
    let wall_x0 = x0 + 8;
    let wall_len = doors.len() as i32 * 4 + 1;
    g.fill_blocks(wall_x0, y, z, wall_x0 + wall_len - 1, y + 2, z, PLASTER);
    // Decorative stone-brick plinth + sloped slate roof cap along the door arcade wall.
    for x in wall_x0..wall_x0 + wall_len {
        g.sim.world.set_shaped_anywhere(IVec3::new(x, y + 3, z), SLATE_ROOF, shape::SLAB_B2);
    }
    for (i, &closed) in doors.iter().enumerate() {
        let open = toggled(closed).unwrap();
        let dx = wall_x0 + 1 + i as i32 * 4;
        // Closed 1x2 door
        g.sim.world.set_shaped_anywhere(IVec3::new(dx, y, z), closed, shape::door_lower(2));
        g.sim.world.set_shaped_anywhere(IVec3::new(dx, y + 1, z), closed, shape::door_upper(2));
        // Open 1x2 door beside it
        g.sim.world.set_shaped_anywhere(IVec3::new(dx + 2, y, z), open, shape::door_lower(2));
        g.sim.world.set_shaped_anywhere(IVec3::new(dx + 2, y + 1, z), open, shape::door_upper(2));
        // Pillar divider between pairs
        g.fill_blocks(dx + 3, y, z, dx + 3, y + 2, z, STONE_BRICKS);
    }
    g.fill_blocks(wall_x0, y, z, wall_x0, y + 2, z, STONE_BRICKS);
    put_sign(g, wall_x0 + 2, y, z + 3, "ALL 11 1x2 DOORS\nOak, Iron + 9 Woods\nClosed & Open pairs");
}

fn build_town_showcase(g: &mut Game, x0: i32, floor_y: i32, z_start: i32) {
    // Six representative buildings per town kind covering Stages 1-5 and all 4 roof silhouettes.
    let picks: &[(usize, usize)] = &[
        (0, 0), // Stage 1 Camp Cottage (Gable, camp roof)
        (1, 2), // Stage 2 Hamlet Workshop (Monitor clerestory + chimney)
        (2, 1), // Stage 3 Village 2-Storey Townhouse (Gable + ladder)
        (2, 3), // Stage 3 Village Watchtower (3-storey Crenel + ladder)
        (3, 3), // Stage 4 Town Bell Tower (3-storey Hip spire + ladder)
        (4, 2), // Stage 5 City Great Hall (3-storey Hip + chimney + ladder)
    ];
    let labels = [
        "HARBOUR\nStone, Pine, Plaster\nThatch & Slate Roofs",
        "RIVER TOWN\nClay Bricks, Timber Frame\nThatch & Terracotta",
        "HIGHLAND WORKSHOP\nGranite, Concrete, Porcelain\nGreen Copper Roofs",
        "BASALT FORGE\nBasalt, Slag, Metal Panel\nRed Roofs & Iron Doors",
    ];
    let mut z = z_start;
    for (kind, label) in labels.iter().enumerate() {
        put_sign(g, x0 - 4, floor_y + 1, z + 4, label);
        g.place_at(x0 - 3, floor_y + 1, z + 6, STREET, 1);
        let mut x = x0;
        for &(stage, idx) in picks {
            let s = &settlements::BUILDINGS[stage][idx];
            let corner = IVec3::new(x, floor_y + 1, z - s.d);
            stamp_building(g, corner, kind, stage, idx, 3); // door faces South (+Z)
            x += s.w + 3;
        }
        z -= 16;
    }
}

#[test]
#[ignore]
fn town_review() {
    let mut g = Game::new_creative(SEED, 6);
    run_until_ready(&mut g);

    // Clear weather and bright late-morning sunlight.
    let clear_in = g.weather_ahead(0);
    if clear_in > 0.0 {
        g.skip_time(clear_in);
    }
    let tod = g.time_of_day();
    if !(0.38..=0.58).contains(&tod) {
        let ahead = (0.43 - tod + 1.0) % 1.0;
        g.skip_time(ahead * g.day_seconds());
    }

    // 1. Found a real live Harbour town on natural coastal terrain and grow it through Hamlet,
    // then kick off Village construction so drones are actively building when opened!
    let depot = find_harbour_site(g.sim.world.generator());
    g.sim.apply(P, Action::Give { item: ItemId::block(TOWN_DEPOT), count: 1 });
    let depot_slot = g.sim.player(P).unwrap().inventory.slots.iter().position(|s| s.count > 0).unwrap() as u8;
    g.sim
        .apply(P, Action::PlaceBlock { pos: depot, slot: depot_slot, facing: 0, against: depot - IVec3::new(0, 1, 0) });
    assert_eq!(g.sim.settlements.towns.len(), 1, "live harbour founded at {depot:?}");
    let upkeep = |sim: &mut crate::sim::Sim| {
        let lines = sim.settlements.towns[0].upkeep(&sim.settlements.made);
        let store = sim.factory.depot_store(depot).unwrap();
        for (item, n) in lines {
            let have = store.count_like(item);
            if have < n * 2 {
                store.add(item, n * 2 - have);
            }
        }
    };
    // Deliver Stage 1 (Camp) and let drones finish every Camp building on natural terrain & stilts.
    let mut need: Vec<(ItemId, u32)> = ORDERS[0].to_vec();
    for tick in 0..36000u32 {
        if tick % 120 == 0 {
            let store = g.sim.factory.depot_store(depot).unwrap();
            for (item, rem) in &mut need {
                let put = (*rem).min(64);
                if put > 0 {
                    let left = store.add(*item, put);
                    *rem -= put - left;
                }
            }
        }
        if tick % 600 == 0 {
            upkeep(&mut g.sim);
        }
        g.sim.step();
        let t: &Town = &g.sim.settlements.towns[0];
        if t.built == 1 && t.cursor as usize == t.plots.len() && t.drones.is_empty() {
            break;
        }
    }
    // Deliver Stage 2 (Hamlet) smoothly through the depot store until it triggers, then let drones fly out!
    let mut need2: Vec<(ItemId, u32)> = ORDERS[1].to_vec();
    for tick in 0..3600u32 {
        if tick % 60 == 0 {
            upkeep(&mut g.sim);
            let store = g.sim.factory.depot_store(depot).unwrap();
            for (item, rem) in &mut need2 {
                let put = (*rem).min(128);
                if put > 0 {
                    let left = store.add(*item, put);
                    *rem -= put - left;
                }
            }
        }
        g.sim.step();
        if g.sim.settlements.towns[0].built >= 2 {
            break;
        }
    }
    upkeep(&mut g.sim);
    for _ in 0..600 {
        g.sim.step();
    }
    let live_town = &g.sim.settlements.towns[0];
    assert!(live_town.built >= 2, "live town reached hamlet stage");
    assert!(!live_town.plots.is_empty(), "live town planned real coastal plots");

    // 2. Build the elevated review plaza just east of the live Harbour so both are visible together!
    let floor_y = depot.y + 10;
    let x0 = depot.x + 48;
    let z0 = depot.z + 18;
    let (xa, xb) = (x0 - 8, x0 + 68);
    let (za, zb) = (z0 - 76, z0 + 12);
    g.fill_blocks(xa, floor_y - 1, za, xb, floor_y - 1, zb, STONE);
    g.fill_blocks(xa, floor_y, za, xb, floor_y, zb, STONE_BRICKS);
    g.fill_blocks(xa, floor_y + 1, za, xb, floor_y + 24, zb, AIR);
    // Clean basalt walkway strip down the west avenue.
    g.fill_blocks(x0 - 6, floor_y, za + 2, x0 - 2, floor_y, zb - 2, BASALT_TILES);

    build_doors_and_ladders_pavilion(&mut g, x0, floor_y, z0);
    build_town_showcase(&mut g, x0, floor_y, z0 - 12);
    put_sign(
        &mut g,
        x0 - 4,
        floor_y + 1,
        z0 + 8,
        &format!(
            "TOWN REWORK REVIEW\nNorth: Doors, Ladders\n  & all 4 Town Kinds\nWest: Live {} ({},{})",
            KINDS[0].name, depot.x, depot.z
        ),
    );

    // Give the player handy building blocks, 1x2 doors, and flat ladders in the hotbar to test immediately.
    let hotbar: &[BlockId] =
        &[WOOD_DOOR, IRON_DOOR, door_of(0), LADDER, TERRACOTTA, CLAY_BRICKS, TIMBER_FRAME, SLATE_ROOF, STONE_BRICKS];
    let inv = &mut g.sim.players[P.0 as usize].as_mut().unwrap().inventory;
    for (slot, &b) in hotbar.iter().enumerate() {
        inv.slots[slot] = crate::inventory::Stack { item: ItemId::block(b), count: 64 };
    }

    // Place player on the south plaza looking North across the Doors & Ladders Pavilion and all 4 town avenues.
    g.toggle_fly();
    g.teleport((x0 + 12) as f64 + 0.5, (floor_y + 3) as f64, (z0 + 10) as f64 + 0.5);
    g.set_look(-0.08, -0.14);
    g.run_ticks(5);

    let bytes = g.save();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../artifacts");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("town-rework-review.raw.ocworld");
    std::fs::write(&path, &bytes).unwrap();
    println!(
        "wrote {} ({} bytes); live {} at {:?} (stage {}, {} plots, {} drones active); plaza at x={}..={}, z={}..={}, y={}",
        path.display(),
        bytes.len(),
        KINDS[0].name,
        depot,
        g.sim.settlements.towns[0].built,
        g.sim.settlements.towns[0].plots.len(),
        g.sim.settlements.towns[0].drones.len(),
        xa,
        xb,
        za,
        zb,
        floor_y,
    );

    // Verify clean round-trip load.
    let back = Game::load(&bytes, 6).expect("saved town review world loads cleanly");
    assert!(back.is_creative());
    assert_eq!(back.sim.settlements.towns.len(), 1);
    assert!(back.sim.settlements.towns[0].built >= 2);
}
