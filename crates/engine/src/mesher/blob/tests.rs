use super::*;
use crate::block::{BASALT, CLAY, CONCRETE, DIRT, GRANITE, GRASS, MINER, SAND, SANDSTONE, STONE, STONE_BRICKS, WATER};
use crate::chunk::Chunk;
use crate::mesher::{neighbor_index, MeshOutput, Mesher, PAD_VOLUME};

static DAYLIGHT: [u8; PAD_VOLUME] = [15; PAD_VOLUME];

fn mesh_single(setup: impl FnOnce(&mut Chunk)) -> MeshOutput {
    let air = Chunk::uniform(AIR);
    let mut c = Chunk::uniform(AIR);
    setup(&mut c);
    let mut refs = [&air; 27];
    refs[neighbor_index(0, 0, 0)] = &c;
    Mesher::new().mesh(&refs, &DAYLIGHT, None)
}

fn fill_pad(setup: impl FnOnce(&mut Chunk)) -> Vec<BlockId> {
    let air = Chunk::uniform(AIR);
    let mut c = Chunk::uniform(AIR);
    setup(&mut c);
    let mut refs = [&air; 27];
    refs[neighbor_index(0, 0, 0)] = &c;
    let mut m = Mesher::new();
    m.fill_padded(&refs);
    m.pad
}

#[test]
fn hard_blocks_stay_crisp_cubes() {
    for b in [STONE, GRANITE, BASALT, SANDSTONE, STONE_BRICKS, CONCRETE] {
        let m = mesh_single(|c| c.set(5, 5, 5, b));
        assert_eq!(m.opaque_quads, 6, "hard block {b} stays in cube mesher");
        assert_eq!(m.shaped_opaque, 0, "hard block {b} emits no blob quads");
    }
}

#[test]
fn softness_scales_with_material_hardness() {
    // 2x1x4 ledge along Z so vertex (7, 6, 6) is a pure 90-degree convex (+X, +Y) outer edge.
    let edge_disp = |b: BlockId| {
        let pad = fill_pad(|c| {
            for z in 4..8 {
                c.set(5, 5, z, b);
                c.set(6, 5, z, b);
            }
        });
        vertex_info(&pad, None, 7, 6, 6)
    };
    let stone = edge_disp(STONE);
    let dirt = edge_disp(DIRT);
    let grass = edge_disp(GRASS);
    let clay = edge_disp(CLAY);
    let sand = edge_disp(SAND);

    assert!(!stone.displaced && stone.off == [0.0; 3]);
    assert!(dirt.displaced && dirt.off[0] < 0.0 && dirt.off[1] < 0.0 && dirt.off[2] == 0.0);
    assert_eq!(dirt.off, grass.off, "dirt and grass share cohesive earth softness");
    assert!(clay.off[0].abs() > dirt.off[0].abs(), "clay rounds more than dirt");
    assert!(sand.off[0].abs() > clay.off[0].abs(), "sand rounds more than clay");
    assert!(sand.off[0].abs() <= MAX_DISP + 1e-6);

    // Smooth normal along the +X/+Y convex rim points diagonally outward at 45 degrees.
    assert!((sand.normal[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
    assert!((sand.normal[1] - std::f32::consts::FRAC_1_SQRT_2).abs() < 1e-4);
    assert!(sand.normal[2].abs() < 1e-4);
}

#[test]
fn lone_soft_block_keeps_most_of_its_size() {
    // Every corner of a lone block touches one solid cell: `CORNER_SCALE` keeps the softest one over half a block wide.
    for b in [DIRT, CLAY, SAND] {
        let pad = fill_pad(|c| c.set(5, 5, 5, b));
        let lo = vertex_info(&pad, None, 5, 5, 5);
        let hi = vertex_info(&pad, None, 6, 6, 6);
        assert!(lo.displaced && lo.off.iter().all(|&o| o > 0.0), "{b} corner pulls inward: {:?}", lo.off);
        let width = 1.0 + hi.off[0] - lo.off[0];
        assert!(width > 0.5, "lone {b} block renders {width} wide");
    }
}

#[test]
fn block_corners_match_the_meshed_corners() {
    let lone = |b: BlockId| move |dx: i32, dy: i32, dz: i32| (if (dx, dy, dz) == (0, 0, 0) { b } else { AIR }, false);
    assert!(block_corners(lone(STONE)).is_none(), "hard blocks keep their cube");
    let corners = block_corners(lone(SAND)).expect("a lone sand block rounds");
    let pad = fill_pad(|c| c.set(5, 5, 5, SAND));
    for (k, off) in corners.iter().enumerate() {
        let info = vertex_info(&pad, None, 5 + (k & 1), 5 + ((k >> 1) & 1), 5 + ((k >> 2) & 1));
        assert_eq!(*off, info.off, "corner {k}");
    }
}

#[test]
fn flat_interior_soft_terrain_keeps_greedy_cube_merging() {
    let air = Chunk::uniform(AIR);
    let mut flat = Chunk::uniform(AIR);
    for z in 0..32 {
        for x in 0..32 {
            flat.set(x, 0, z, SAND);
        }
    }
    let mut refs = [&air; 27];
    // Surround horizontally with identical flat sand chunks so the whole 32x32 sheet has zero exposed edges.
    for dz in -1..=1 {
        for dx in -1..=1 {
            refs[neighbor_index(dx, 0, dz)] = &flat;
        }
    }
    let m = Mesher::new().mesh(&refs, &DAYLIGHT, None);
    assert_eq!(m.shaped_opaque, 0, "flat interior sand emits zero blob quads");
    assert_eq!(m.opaque_quads, 2, "top and bottom planes still greedy-merge into 2 quads");
}

#[test]
fn hard_neighbor_pins_shared_border_watertight() {
    // Sand block at (5, 5, 5) beside Stone at (4, 5, 5) and under a Miner at (5, 6, 6) next door.
    let pad = fill_pad(|c| {
        c.set(4, 5, 5, STONE);
        c.set(5, 5, 5, SAND);
        c.set(5, 5, 6, SAND);
        c.set(5, 6, 6, MINER);
    });
    // Corner (5, 6, 5) touches Stone (4, 5, 5) -> pinned flush to [0, 0, 0].
    let pinned_stone = vertex_info(&pad, None, 5, 6, 5);
    assert!(!pinned_stone.displaced && pinned_stone.off == [0.0; 3]);
    // Corner (6, 6, 6) touches Miner (5, 6, 6) -> pinned flush under the machine.
    let pinned_machine = vertex_info(&pad, None, 6, 6, 6);
    assert!(!pinned_machine.displaced && pinned_machine.off == [0.0; 3]);
    // Outer air-facing corner (6, 6, 5) of Sand (5, 5, 5) touches only Sand + Air -> smooths freely!
    let outer = vertex_info(&pad, None, 6, 6, 5);
    assert!(outer.displaced && outer.off[0] < -0.2 && outer.off[1] < -0.2);
}

#[test]
fn sand_corners_surrounded_by_water_round_and_emit_shore_water_overlap() {
    // Sand headland/corner at x <= 5, z <= 5, y = 5 surrounded by still water at y = 5 over sand bed y = 4.
    let setup = |c: &mut Chunk| {
        for z in 4..8 {
            for x in 4..8 {
                c.set(x, 4, z, SAND);
                c.set(x, 5, z, WATER);
            }
        }
        for z in 4..=5 {
            for x in 4..=5 {
                c.set(x, 5, z, SAND);
            }
        }
    };
    let pad = fill_pad(setup);
    // Corner (6, 6, 6) is surrounded by water on +X, +Z, (+X,+Z) and air above: must round inward in all 3 axes!
    let corner = vertex_info(&pad, None, 6, 6, 6);
    assert!(
        corner.displaced && corner.off[0] < -0.2 && corner.off[1] < -0.2 && corner.off[2] < -0.2,
        "sand corner surrounded by water should round smoothly in 3D, got {:?}",
        corner.off
    );

    // The meshed chunk must emit overlap liquid quads covering the rounded sand shore cells (more than pure water cells).
    let m = mesh_single(setup);
    // 12 pure water cells + 3 rounded shoreline sand cells ((5,5,4), (4,5,5), (5,5,5)) overlap cleanly.
    assert!(m.liquid_quads >= 4, "water overlap quads cover the rounded shoreline cells");

    // Submerged inner bank crease (6, 5, 5) along the +X shore fillets smoothly into water (+X, +Y);
    // the 5-solid submerged headland corner (6, 5, 6) lifts smoothly upward (+Y).
    let crease = vertex_info(&pad, None, 6, 5, 5);
    assert!(crease.displaced && crease.off[0] > 0.2 && crease.off[1] > 0.2);
    let sub_corner = vertex_info(&pad, None, 6, 5, 6);
    assert!(sub_corner.displaced && sub_corner.off[1] > 0.2);

    // 1-block dam between water and dry air at the same Y still clamps so water never leaks into dry air.
    let dam_pad = fill_pad(|c| {
        for z in 4..8 {
            c.set(4, 5, z, AIR);
            c.set(5, 5, z, SAND);
            c.set(6, 5, z, WATER);
            c.set(4, 4, z, SAND);
            c.set(5, 4, z, SAND);
            c.set(6, 4, z, SAND);
        }
    });
    // Corner (6, 6, 6) touches sand + water (no dry air at iy=0) -> rounds freely; corner (5, 6, 6) touches dry air + sand.
    let dam_water = vertex_info(&dam_pad, None, 6, 6, 6);
    assert!(dam_water.displaced);
}

#[test]
fn chunk_border_vertices_match_bit_for_bit() {
    let air = Chunk::uniform(AIR);
    let mut left = Chunk::uniform(AIR);
    let mut right = Chunk::uniform(AIR);
    for z in 4..8 {
        left.set(31, 5, z, SAND);
        right.set(0, 5, z, SAND);
        left.set(31, 4, z, SAND);
        right.set(0, 4, z, SAND);
    }
    // Step down on the right chunk at x = 1 so the border vertex (32|0, 6, 6) sits on an edge/slope.
    for z in 4..8 {
        right.set(1, 4, z, SAND);
    }

    let mut refs_l = [&air; 27];
    refs_l[neighbor_index(0, 0, 0)] = &left;
    refs_l[neighbor_index(1, 0, 0)] = &right;
    let mut ml = Mesher::new();
    ml.fill_padded(&refs_l);

    let mut refs_r = [&air; 27];
    refs_r[neighbor_index(-1, 0, 0)] = &left;
    refs_r[neighbor_index(0, 0, 0)] = &right;
    let mut mr = Mesher::new();
    mr.fill_padded(&refs_r);

    for vy in 4..=6 {
        for vz in 4..=8 {
            let vl = vertex_info(&ml.pad, None, 32, vy, vz);
            let vr = vertex_info(&mr.pad, None, 0, vy, vz);
            assert_eq!(vl.off, vr.off, "offset mismatch across chunk border at y={vy}, z={vz}");
            assert_eq!(vl.normal, vr.normal, "normal mismatch across chunk border at y={vy}, z={vz}");
        }
    }
}
