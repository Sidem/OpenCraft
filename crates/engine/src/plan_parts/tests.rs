use super::*;
use crate::block::{MINER, SMELTER, STONE, STORAGE};
use crate::item::{GREEN_KIT, IRON_PLATE, IRON_ROD, SMELTER_MK2};
use crate::TICK_RATE;

/// A ready game with `n` smelter ghosts planned in the air beside the player.
fn planned(n: i32) -> Game {
    let mut g = Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    let at = g.body().pos.floor() + IVec3::new(4, 6, 0);
    for i in 0..n {
        g.act(Action::PlantGhost { pos: at + IVec3::new(0, 0, i), block: SMELTER, facing: 0, tier: 0 });
    }
    g.run_ticks(1);
    assert_eq!(g.sim.ghosts.len(), n as usize);
    g
}

fn give(g: &mut Game, item: ItemId, count: u32) {
    let me = g.local;
    g.sim.apply(me, Action::Give { item, count });
}

/// A box in the drone's reach holding `count` of `item`.
fn stocked(g: &mut Game, item: ItemId, count: u32) {
    let spot = g.body().pos.floor() + IVec3::new(10, 2, 0);
    give(g, PERSONAL_DRONE, 1);
    give(g, STORAGE.into(), 1);
    let slot = g.inventory().slots.iter().position(|s| s.item == STORAGE.into()).unwrap() as u8;
    let me = g.local;
    g.sim.apply(me, Action::PlaceBlock { pos: spot, slot, facing: 0, against: spot });
    g.sim.factory.stock(spot, item, count);
    g.run_ticks(2);
}

const FURNACE: ItemId = ItemId::block(SMELTER);

#[test]
fn the_card_counts_what_the_plans_take_and_any_mk_serves() {
    let mut g = planned(3);
    let id = u32::from(FURNACE.0);
    assert_eq!(g.part_rows(false), [id, 3, 0, 0, 0]);
    give(&mut g, FURNACE, 1);
    give(&mut g, SMELTER_MK2, 1);
    assert_eq!(g.part_rows(false), [id, 3, 2, 0, 0]);
    g.act(Action::ExactPlans { on: true });
    g.run_ticks(1);
    assert_eq!(g.part_rows(false), [id, 3, 1, 0, 0]);
    // Two smelters still missing: 32 stone.
    assert_eq!(g.part_rows(true), [u32::from(STONE), 32, 0, 0, 0]);
}

#[test]
fn the_drone_brings_what_the_boxes_hold_and_hands_make_the_rest() {
    let mut g = planned(3);
    stocked(&mut g, FURNACE, 2);
    give(&mut g, STONE.into(), 16);
    assert_eq!(g.part_rows(false)[3], 2, "in boxes");
    g.toggle_gather();
    g.run_ticks(60 * TICK_RATE);
    assert_eq!(g.inventory().count(FURNACE), 3);
    assert_eq!(g.inventory().count(STONE.into()), 0);
    assert!(!g.gather.on, "it stops by itself");
}

#[test]
fn without_a_drone_hands_make_as_many_as_the_pack_allows() {
    let mut g = planned(3);
    give(&mut g, STONE.into(), 40);
    g.toggle_gather();
    g.run_ticks(60 * TICK_RATE);
    assert_eq!(g.inventory().count(FURNACE), 2, "as far as the stone goes");
    assert_eq!(g.inventory().count(STONE.into()), 8);
    assert!(!g.gather.on);
    // What is left is named: 8 more stone, which is found in the world.
    assert_eq!(g.short_rows(), [u32::from(STONE), 8, 0, 0]);
}

#[test]
fn what_hands_cannot_make_names_the_machine_that_does() {
    let mut g = planned(0);
    let at = g.body().pos.floor() + IVec3::new(4, 6, 0);
    g.act(Action::PlantGhost { pos: at, block: MINER, facing: 0, tier: 0 });
    g.run_ticks(1);
    give(&mut g, IRON_PLATE, 5);
    give(&mut g, IRON_ROD, 4);
    let rows = g.short_rows();
    let ingot = u32::from(crate::item::COPPER_INGOT.0);
    assert_eq!(rows[..3], [ingot, 3, 1], "{rows:?}");
    assert_eq!(rows[3], u32::from(FURNACE.0), "a smelter melts it");
}

#[test]
fn a_friends_mk5_plan_is_made_with_the_mk_the_player_knows_and_nothing_is_upgraded_for_it() {
    let mut g = planned(0);
    let at = g.body().pos.floor() + IVec3::new(4, 6, 0);
    for i in 0..3 {
        g.act(Action::PlantGhost { pos: at + IVec3::new(0, 0, i), block: SMELTER, facing: 0, tier: 4 });
    }
    g.run_ticks(1);
    give(&mut g, FURNACE, 1);
    give(&mut g, STONE.into(), 32);
    give(&mut g, GREEN_KIT, 40);
    // Not researched: the ones it knows do. Researched: one Mk1 is there already, so more of those, no upgrades.
    g.toggle_gather();
    g.run_ticks(5 * TICK_RATE);
    g.sim.factory.research.complete_all();
    g.run_ticks(60 * TICK_RATE);
    assert_eq!((g.inventory().count(FURNACE), g.inventory().count(GREEN_KIT)), (3, 40));
    assert!(g.short_rows().is_empty() && !g.gather.on);
}

#[test]
fn the_blueprint_in_hand_is_what_the_card_is_about() {
    let mut g = planned(2);
    let a = g.sim.ghosts.iter().next().unwrap().pos;
    g.sim.world.set_block_anywhere(a - IVec3::new(0, 3, 0), STONE);
    let bp = crate::blueprint::Blueprint::copy(&g.sim, a - IVec3::new(0, 3, 0), a - IVec3::new(0, 3, 0), String::new());
    // A lone natural block is no blueprint; plan one from a machine instead.
    assert!(bp.is_err());
    stocked(&mut g, IRON_PLATE, 1);
    let spot = g.body().pos.floor() + IVec3::new(10, 2, 0);
    let bp = crate::blueprint::Blueprint::copy(&g.sim, spot, spot, String::new()).unwrap();
    g.library.list.push(bp);
    g.library.held = Some(g.library.list.len() - 1);
    g.ghost_mode = true;
    assert_eq!(g.part_rows(false)[..2], [u32::from(STORAGE), 1]);
    g.ghost_mode = false;
    assert_eq!(g.part_rows(false)[..2], [u32::from(FURNACE.0), 2]);
}
