use super::*;
use crate::block::{LEAVES, STONE, WATER};
use crate::tests::{build_mine, find_outcrop_block, run_until_ready};
use crate::Game;

fn world() -> Game {
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    g
}

fn read(g: &Game, eye: Vec3) -> [f32; FLOATS] {
    survey(&g.sim.world, &g.sim.factory, &g.sim.settlements, eye)
}

/// An eye a few blocks above the ground at (x, z).
fn above_ground(g: &Game, x: i32, z: i32) -> Vec3 {
    Vec3::new(f64::from(x) + 0.5, f64::from(g.sim.world.generator().height_at(x, z)) + 4.5, f64::from(z) + 0.5)
}

/// A 41 × 41 slab of water at height `y` around `cell`.
fn fill(g: &mut Game, cell: IVec3, y: i32) {
    for dx in -20..=20 {
        for dz in -20..=20 {
            g.sim.world.set_block_anywhere_later(IVec3::new(cell.x + dx, y, cell.z + dz), WATER);
        }
    }
}

#[test]
fn open_ground_reads_as_sky_and_the_height_it_is_at() {
    let g = world();
    let eye = above_ground(&g, 0, 0);
    let r = read(&g, eye);
    assert_eq!((r[BIOME], r[SKY], r[DEPTH]), (0.0, 1.0, 0.0), "spawn is plains under open sky");
    assert!((r[HEIGHT] - (eye.y as f32 - SEA_LEVEL as f32)).abs() < 1e-3);
    assert!(r[OPEN] > 0.8, "the spawn is mostly open: {}", r[OPEN]);
    assert_eq!((r[SEA], r[FRESH], r[DIN]), (0.0, 0.0, 0.0));
}

#[test]
fn a_roof_closes_the_sky_and_leaves_only_dim_it() {
    let mut g = world();
    let eye = above_ground(&g, 0, 0);
    let cell = eye.floor();
    g.sim.world.set_block_anywhere(IVec3::new(cell.x, cell.y + 5, cell.z), LEAVES);
    let leafy = read(&g, eye)[SKY];
    assert!(leafy > 0.0 && leafy < 1.0, "one leaf block dims the sky to {leafy}");
    g.sim.world.set_block_anywhere(IVec3::new(cell.x, cell.y + 6, cell.z), STONE);
    assert_eq!(read(&g, eye)[SKY], 0.0, "stone closes it");
}

/// The landing height of the grid column holding block column (x, z).
fn landing(grid: &[f32], x: i32, z: i32) -> f32 {
    let (i, j) = ((x - grid[0] as i32) / roof::STRIDE, (z - grid[1] as i32) / roof::STRIDE);
    grid[2 + j as usize * roof::SIDE + i as usize]
}

#[test]
fn rain_lands_on_the_ground_and_stops_on_a_roof() {
    let mut g = world();
    let eye = above_ground(&g, 0, 0);
    let cell = eye.floor();
    let grid = roof::roof_grid(&g.sim.world, eye);
    assert_eq!(grid.len(), 2 + roof::SIDE * roof::SIDE);
    assert!(
        grid[0] <= (cell.x - 14) as f32 && grid[0] >= (cell.x - 18) as f32,
        "the grid is centred on the eye: {}",
        grid[0]
    );
    let ground = g.sim.world.generator().height_at(cell.x, cell.z) as f32;
    assert!((landing(&grid, cell.x, cell.z) - (ground + 1.0)).abs() <= 1.0, "open ground catches it at the surface");
    // A roof two blocks over the head (stone, then leaves and a plant do not matter) lifts the landing height over it.
    for dx in -2..=2 {
        for dz in -2..=2 {
            g.sim.world.set_block_anywhere_later(IVec3::new(cell.x + dx, cell.y + 3, cell.z + dz), STONE);
        }
    }
    let roofed = roof::roof_grid(&g.sim.world, eye);
    assert_eq!(landing(&roofed, cell.x, cell.z), (cell.y + 4) as f32, "under the roof nothing falls below its top");
    assert!(
        landing(&roofed, cell.x + 8, cell.z) < landing(&roofed, cell.x, cell.z),
        "beside the roof it still reaches the ground"
    );
}

#[test]
fn a_cave_reads_as_roofed_to_the_top_of_the_range() {
    let g = world();
    let top = above_ground(&g, 0, 0);
    let deep = Vec3::new(top.x, top.y - 24.0, top.z);
    let grid = roof::roof_grid(&g.sim.world, deep);
    let here = landing(&grid, deep.x as i32, deep.z as i32);
    assert!(here > deep.y as f32 + 20.0, "inside rock the drops stop far overhead: {here} for an eye at {}", deep.y);
}

#[test]
fn depth_counts_blocks_below_the_surface() {
    let g = world();
    let top = above_ground(&g, 0, 0);
    let deep = Vec3::new(top.x, top.y - 24.0, top.z);
    let r = read(&g, deep);
    assert!((r[DEPTH] - 19.5).abs() < 1e-3, "{}", r[DEPTH]);
}

#[test]
fn water_at_sea_level_is_sea_and_other_water_is_fresh() {
    let mut g = world();
    let cell = above_ground(&g, 0, 0).floor();
    fill(&mut g, cell, SEA_LEVEL);
    let eye = Vec3::new(f64::from(cell.x) + 0.5, f64::from(SEA_LEVEL) + 3.5, f64::from(cell.z) + 0.5);
    let r = read(&g, eye);
    assert!(r[SEA] > 0.9, "standing over a sea: {}", r[SEA]);
    assert_eq!(r[FRESH], 0.0, "sea water is not fresh water");
    fill(&mut g, cell, SEA_LEVEL + 12);
    let high = read(&g, Vec3::new(eye.x, f64::from(SEA_LEVEL) + 14.5, eye.z));
    assert!(high[FRESH] > 0.5, "a pool just below: {}", high[FRESH]);
    assert!(high[SEA] < r[SEA], "the sea is quieter from 12 blocks up: {} against {}", high[SEA], r[SEA]);
}

/// What a stream (a strip of still water 3 blocks wide and 1 deep, 20 blocks each way) reads as `d` blocks to the side.
fn stream_at(g: &mut Game, d: i32) -> f32 {
    let cell = above_ground(g, 0, 0).floor();
    let y = SEA_LEVEL + 30;
    for dx in -20..=20 {
        for dz in 0..3 {
            g.sim.world.set_block_anywhere_later(IVec3::new(cell.x + dx, y, cell.z + dz), WATER);
        }
    }
    read(g, Vec3::new(f64::from(cell.x) + 0.5, f64::from(y) + 2.5, f64::from(cell.z) + 1.5 + f64::from(d)))[FRESH]
}

#[test]
fn a_stream_fades_quickly_with_distance() {
    let mut g = world();
    let levels = [0, 3, 6, 9, 12].map(|d| stream_at(&mut g, d));
    println!("stream by distance {levels:?}");
    assert!(levels[0] > 0.6, "beside the stream: {levels:?}");
    assert!(levels.windows(2).all(|w| w[1] < w[0]), "fades steadily: {levels:?}");
    assert!(levels[2] < 0.5 * levels[0], "half the din by 6 blocks: {levels:?}");
    assert!(levels[3] < 0.15, "a whisper at 9 blocks: {levels:?}");
    assert_eq!(levels[4], 0.0, "out of earshot at 12: {levels:?}");
}

#[test]
fn leaves_around_read_as_trees() {
    let mut g = world();
    let eye = above_ground(&g, 0, 0);
    let cell = eye.floor();
    assert!(read(&g, eye)[TREES] < 0.5, "a few natural trees near spawn at most");
    for dx in -9..=9 {
        for dz in -9..=9 {
            for dy in [2, 4, 6] {
                g.sim.world.set_block_anywhere_later(IVec3::new(cell.x + dx, cell.y + dy, cell.z + dz), LEAVES);
            }
        }
    }
    assert!(read(&g, eye)[TREES] > 0.9);
}

#[test]
fn only_working_machines_make_din_and_it_fades_with_distance() {
    let mut g = world();
    let (p, _) = find_outcrop_block(&mut g, 6);
    let (m, _) = build_mine(&mut g, p);
    let at = Vec3::new(f64::from(m.x) + 0.5, f64::from(m.y) + 1.5, f64::from(m.z) + 0.5);
    g.skip_time(5.0);
    let near = read(&g, at)[DIN];
    let farther = read(&g, Vec3::new(at.x + 14.0, at.y, at.z))[DIN];
    assert!(near > 0.2 && farther > 0.0 && farther < near, "near {near}, farther {farther}");
    assert_eq!(read(&g, Vec3::new(at.x + 200.0, at.y, at.z))[DIN], 0.0);
}

#[test]
fn town_reading_reports_nearest_awake_town_stage() {
    let mut g = world();
    let eye = above_ground(&g, 0, 0);
    assert_eq!(read(&g, eye)[TOWN], 0.0);
    let mut town = crate::settlements::Town::new(IVec3::new(10, 64, 10), 0);
    town.built = 3;
    g.sim.settlements.towns.push(town);
    assert_eq!(read(&g, eye)[TOWN], 3.0);
    assert_eq!(read(&g, Vec3::new(200.0, eye.y, 200.0))[TOWN], 0.0);
    g.sim.settlements.towns[0].dormant = true;
    assert_eq!(read(&g, eye)[TOWN], 0.0);
}

#[test]
fn grass_cells_finds_open_lit_turf_and_skips_cleared_bare_and_covered() {
    let mut g = world();
    let eye = above_ground(&g, 0, 0);
    let cell = eye.floor();
    let gy = g.sim.world.generator().height_at(cell.x, cell.z);
    let here = IVec3::new(cell.x, gy, cell.z);
    g.sim.world.set_block_anywhere(here, crate::block::GRASS);
    g.sim.world.set_block_anywhere(here + IVec3::new(0, 1, 0), crate::block::AIR);

    let has = |cells: &[u32], p: IVec3| {
        let (ox, oy, oz) = (cells[0] as i32, cells[1] as i32, cells[2] as i32);
        cells[3..].chunks_exact(4).any(|chunk| {
            let w = chunk[0];
            let x = ox + (w & 127) as i32;
            let y = oy + ((w >> 7) & 127) as i32;
            let z = oz + ((w >> 14) & 127) as i32;
            IVec3::new(x, y, z) == p
        })
    };

    let initial = grass::grass_cells(&mut g.sim.world, &g.sim.stock, eye);
    assert!(initial.len() > 200, "spawn meadow should yield many turf cells (got {})", initial.len() - 3);
    assert!(has(&initial, here), "open lit grass under the player should be included");

    // Covering grass with stone excludes it.
    g.sim.world.set_block_anywhere(here + IVec3::new(0, 1, 0), STONE);
    assert!(!has(&grass::grass_cells(&mut g.sim.world, &g.sim.stock, eye), here), "covered grass must be excluded");
    g.sim.world.set_block_anywhere(here + IVec3::new(0, 1, 0), crate::block::AIR);

    // Marking the top face bare (freshly dug sod) excludes it.
    g.sim.world.set_bare_anywhere(here, 1 << 2);
    assert!(!has(&grass::grass_cells(&mut g.sim.world, &g.sim.stock, eye), here), "bare-top sod must be excluded");
    g.sim.world.set_bare_anywhere(here, 0);

    // Sickle-clearing the column excludes it.
    g.sim.world.clear_column(here.x, here.z);
    assert!(
        !has(&grass::grass_cells(&mut g.sim.world, &g.sim.stock, eye), here),
        "sickle-cleared column must be excluded"
    );
}

#[test]
fn a_camera_far_outside_the_world_reads_empty_surroundings() {
    let mut g = world();
    for y in [WORLD_HEIGHT + 74, WORLD_HEIGHT + 1000, -100, -1000] {
        let eye = Vec3::new(0.5, f64::from(y) + 0.5, 0.5);
        assert_eq!(
            grass::grass_cells(&mut g.sim.world, &g.sim.stock, eye).len(),
            3,
            "only the origin, no grass, from y {y}"
        );
        assert_eq!(roof::roof_grid(&g.sim.world, eye).len(), 2 + roof::SIDE * roof::SIDE, "a whole grid from y {y}");
        let r = read(&g, eye);
        assert_eq!((r[FRESH], r[TREES], r[DIN]), (0.0, 0.0, 0.0), "nothing near to hear from y {y}");
    }
}
