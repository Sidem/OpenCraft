use crate::block::{self, mine_kind, BlockId, MineKind, AIR, BELT, DIRT, PINE_LOG, STORAGE};
use crate::math::IVec3;
use crate::raycast::RayHit;
use crate::Game;

const UP: IVec3 = IVec3::new(0, 1, 0);
const DT: f32 = 1.0 / 60.0;

/// A streamed-in world with a dirt block in the open air above and beside the player, and that cell.
fn ground() -> (Game, IVec3) {
    let mut g = Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    let dirt = g.body().eye().floor() + IVec3::new(3, 2, 3);
    g.sim.world.set_block_anywhere(dirt, DIRT);
    (g, dirt)
}

fn put_machine(g: &mut Game, block: BlockId, pos: IVec3) {
    g.sim.world.set_block(pos, block);
    g.sim.factory.place(&mut g.sim.world, block, pos, 0, pos - UP, 0);
}

fn at(g: &Game, pos: IVec3) -> BlockId {
    g.sim.world.get_block(pos).unwrap_or(AIR)
}

/// Keeps the crosshair on `pos` with the button held for `frames` frames (or until it breaks), stepping the core.
fn hold_on(g: &mut Game, pos: IVec3, frames: u32) {
    for _ in 0..frames {
        let id = at(g, pos);
        if block::replaceable(id) {
            return;
        }
        g.target = Some(RayHit { block: pos, normal: UP, id });
        g.update_mining(DT);
        g.sim.step();
    }
}

#[test]
fn blocks_fall_into_four_kinds() {
    for (id, kind) in [
        (block::DIRT, MineKind::Natural),
        (block::GRANITE, MineKind::Natural),
        (block::ICE, MineKind::Natural),
        (block::IRON_ORE, MineKind::Ore),
        (block::CLAY, MineKind::Ore),
        (block::PINE_LOG, MineKind::Tree),
        (block::LOG, MineKind::Tree),
        (block::LEAVES, MineKind::Tree),
        (block::SAPLING, MineKind::Tree),
        (block::BELT, MineKind::Built),
        (block::POLE, MineKind::Built),
        (block::PIPE, MineKind::Built),
        (block::STONE_BRICKS, MineKind::Built),
        (block::GLASS, MineKind::Built),
    ] {
        assert_eq!(mine_kind(id), kind, "{}", block::def(id).name);
    }
}

#[test]
fn a_held_press_does_not_dig_on_from_a_belt_or_machine_into_the_dirt_below() {
    for made in [BELT, STORAGE] {
        let (mut g, dirt) = ground();
        put_machine(&mut g, made, dirt + UP);
        g.set_mining(true);
        hold_on(&mut g, dirt + UP, 600);
        assert_eq!(at(&g, dirt + UP), AIR, "{} broke", block::def(made).name);
        hold_on(&mut g, dirt, 600);
        assert_eq!(at(&g, dirt), DIRT, "still held after the {}: the dirt is not dug", block::def(made).name);
        assert_eq!(g.mine_progress, 0.0);
    }
}

#[test]
fn a_held_press_on_a_tree_does_not_dig_the_ground_under_it() {
    let (mut g, dirt) = ground();
    g.sim.world.set_block_anywhere(dirt + UP, PINE_LOG);
    g.set_mining(true);
    hold_on(&mut g, dirt + UP, 30);
    // The tree is felled (gone) while the button stays down.
    g.sim.world.set_block_anywhere(dirt + UP, AIR);
    hold_on(&mut g, dirt, 600);
    assert_eq!(at(&g, dirt), DIRT);
}

#[test]
fn a_held_press_digs_on_through_the_same_kind() {
    let (mut g, dirt) = ground();
    g.sim.world.set_block_anywhere(dirt + UP, DIRT);
    g.set_mining(true);
    hold_on(&mut g, dirt + UP, 600);
    hold_on(&mut g, dirt, 600);
    assert_eq!((at(&g, dirt + UP), at(&g, dirt)), (AIR, AIR), "both dirt blocks dug in one press");
}

#[test]
fn a_fresh_press_digs_the_dirt_under_a_broken_belt() {
    let (mut g, dirt) = ground();
    put_machine(&mut g, BELT, dirt + UP);
    g.set_mining(true);
    hold_on(&mut g, dirt + UP, 600);
    hold_on(&mut g, dirt, 120);
    assert_eq!(at(&g, dirt), DIRT);
    g.set_mining(false);
    g.update_mining(DT);
    g.set_mining(true);
    hold_on(&mut g, dirt, 600);
    assert_eq!(at(&g, dirt), AIR, "released and pressed again on the dirt, it is dug");
}

#[test]
fn leaves_are_walkable_and_aim_hits_trunk_behind_them() {
    use crate::block::{LEAVES, OAK_TREE_LOG, PINE_LEAVES, PINE_LOG};
    use crate::math::Vec3;

    let (mut g, dirt) = ground();
    let base = dirt + UP;
    // Clear space around player and place leaves directly in front of a trunk 2 blocks ahead (-Z).
    for dz in 0..=4 {
        for dy in 0..=3 {
            g.sim.world.set_block_anywhere(base + IVec3::new(0, dy, -dz), AIR);
        }
    }
    let leaf_pos = base + IVec3::new(0, 1, -2);
    let trunk_pos = base + IVec3::new(0, 1, -3);
    g.sim.world.set_block_anywhere(leaf_pos, PINE_LEAVES);
    g.sim.world.set_block_anywhere(trunk_pos, PINE_LOG);
    g.sim.world.set_block_anywhere(trunk_pos - UP, PINE_LOG);

    // Leaves have no solid collision box so players walk straight through them.
    assert!(g.sim.world.cell_boxes(leaf_pos.x, leaf_pos.y, leaf_pos.z).slice().is_empty());

    // Aiming straight through the leaf block hits the tree trunk behind it.
    let stand = base.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
    g.body_mut().pos = stand;
    g.body_mut().yaw = 0.0; // -Z
    g.body_mut().pitch = 0.0;
    g.update_target();
    let hit = g.target.expect("should target trunk through leaves");
    assert_eq!((hit.block, hit.id), (trunk_pos, PINE_LOG), "crosshair hits trunk behind leaves");

    // Without a trunk behind the leaf block, aiming still targets the leaf block itself (placed leaves stay breakable).
    g.sim.world.set_block_anywhere(leaf_pos, LEAVES);
    g.sim.world.set_block_anywhere(trunk_pos, AIR);
    g.sim.world.set_block_anywhere(trunk_pos - UP, AIR);
    g.update_target();
    let leaf_hit = g.target.expect("should fall back to leaf block when no trunk is behind it");
    assert_eq!((leaf_hit.block, leaf_hit.id), (leaf_pos, LEAVES));

    // Also works for oak tree trunks behind oak leaves.
    g.sim.world.set_block_anywhere(trunk_pos, OAK_TREE_LOG);
    g.update_target();
    let oak_hit = g.target.expect("should target oak trunk behind oak leaves");
    assert_eq!((oak_hit.block, oak_hit.id), (trunk_pos, OAK_TREE_LOG));
}

#[test]
fn an_animal_in_front_of_a_block_takes_the_aim_so_clicks_do_not_reach_through_it() {
    use crate::math::Vec3;
    use crate::stock::{Animal, Genome, Pen, Species};

    let (mut g, dirt) = ground();
    let base = dirt + UP;
    for dz in 0..=4 {
        for dy in 0..=3 {
            g.sim.world.set_block_anywhere(base + IVec3::new(0, dy, -dz), AIR);
        }
    }
    // Ground four blocks ahead, looked down at past where the sheep will stand.
    let wall = base + IVec3::new(0, -1, -4);
    g.sim.world.set_block_anywhere(wall, DIRT);
    g.body_mut().pos = base.as_vec3() + Vec3::new(0.5, 0.0, 0.5);
    g.body_mut().yaw = 0.0; // -Z
    g.body_mut().pitch = -0.38;
    g.update_target();
    assert_eq!(g.target.map(|h| h.block), Some(wall), "with nothing between, the wall is aimed at");

    // A sheep stands two blocks ahead, between the player and the wall.
    let mut pen = Pen::new(1, base + IVec3::new(5, 0, 0), 7, 0);
    let mut rng = 1u64;
    let genome = Genome::founder(Species::Sheep, &mut rng);
    let (x, y, z) = (base.x * 1000 + 500, base.y * 1000, (base.z - 2) * 1000 + 500);
    pen.animals.push(Animal::new(1, Species::Sheep, false, x, y, z, 0, u64::MAX / 2, 0, genome));
    g.sim.stock.pens.push(pen);
    g.update_target();
    assert_eq!(g.target, None, "the sheep blocks the wall behind it");
}

#[test]
fn hand_tilling_requires_holding_use_for_duration_and_resets_if_released() {
    let (mut g, dirt) = ground();
    g.sim.world.set_block_anywhere(dirt + UP, AIR);
    g.body_mut().input.crouch = true;
    g.select_slot(0); // ensure empty hand
    if !g.inventory().selected_stack().is_empty() {
        g.select_slot(8);
    }
    g.target = Some(RayHit { block: dirt, normal: UP, id: DIRT });
    g.using = true;

    // A short press (5 frames) builds progress without tilling immediately.
    for _ in 0..5 {
        g.update_placing(DT);
        g.sim.step();
    }
    assert_eq!(at(&g, dirt), DIRT, "tilling must not be instant");
    let mid = g.mine_progress();
    assert!(mid > 0.05 && mid < 0.9, "progress climbs while holding use (got {mid})");

    // Releasing RMB resets progress and leaves dirt untouched.
    g.using = false;
    g.update_placing(DT);
    assert_eq!(g.mine_progress(), 0.0, "releasing resets tilling progress");
    assert_eq!(at(&g, dirt), DIRT);

    // Holding RMB across the full duration turns dirt into FARMLAND and clears progress.
    g.using = true;
    for _ in 0..60 {
        if at(&g, dirt) == block::FARMLAND {
            break;
        }
        g.target = Some(RayHit { block: dirt, normal: UP, id: at(&g, dirt) });
        g.update_placing(DT);
        g.sim.step();
    }
    assert_eq!(at(&g, dirt), block::FARMLAND, "holding for the tilling duration turns dirt into farmland");
    assert_eq!(g.mine_progress(), 0.0, "progress resets after tilling completes");

    // Creative mode still tills immediately on a single tick.
    let dirt2 = dirt + IVec3::new(1, 0, 0);
    g.sim.world.set_block_anywhere(dirt2, DIRT);
    g.sim.world.set_block_anywhere(dirt2 + UP, AIR);
    g.sim.mode = crate::mode::Mode::Creative;
    g.use_cooldown = 0.0;
    g.target = Some(RayHit { block: dirt2, normal: UP, id: DIRT });
    g.update_placing(DT);
    g.sim.step();
    assert_eq!(at(&g, dirt2), block::FARMLAND, "creative mode tills immediately");
}
