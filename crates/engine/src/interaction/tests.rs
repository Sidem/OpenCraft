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
