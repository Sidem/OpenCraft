//! Torches: where they stand and what happens when their block goes; on a bare core.

use super::*;
use crate::action::Action;
use crate::block::{BlockId, STONE, WATER};
use crate::item::ItemId;
use crate::sim::tests::SEED;
use crate::sim::PlayerId;

const A: PlayerId = PlayerId(0);
/// High enough to be open sky everywhere near the origin.
const SKY: i32 = 200;

fn at(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

/// Tries to place a torch at `pos` from player A's inventory; whether it is there afterwards.
fn place_torch(sim: &mut Sim, pos: IVec3) -> bool {
    sim.apply(A, Action::Give { item: TORCH.into(), count: 1 });
    let slot = sim.player(A).unwrap().inventory.slots.iter().position(|s| s.item == TORCH.into()).unwrap();
    sim.apply(A, Action::PlaceBlock { pos, slot: slot as u8, facing: 0, against: pos - UP });
    sim.block(pos) == TORCH
}

fn put(sim: &mut Sim, pos: IVec3, b: BlockId) {
    sim.world.set_block_anywhere(pos, b);
}

#[test]
fn a_torch_stands_only_on_a_solid_block_in_an_empty_cell() {
    let mut sim = Sim::new(SEED, 2);
    assert!(!place_torch(&mut sim, at(0, SKY, 0)), "not in the air");
    put(&mut sim, at(2, SKY - 1, 0), STONE);
    put(&mut sim, at(2, SKY, 0), WATER);
    assert!(!place_torch(&mut sim, at(2, SKY, 0)), "not in water");
    put(&mut sim, at(0, SKY - 1, 0), STONE);
    assert!(place_torch(&mut sim, at(0, SKY, 0)));
}

#[test]
fn a_torch_drops_when_its_block_is_broken() {
    let mut sim = Sim::new(SEED, 2);
    put(&mut sim, at(0, SKY - 1, 0), STONE);
    assert!(place_torch(&mut sim, at(0, SKY, 0)));
    sim.events.clear();
    sim.apply(A, Action::BreakBlock { pos: at(0, SKY - 1, 0) });
    assert_eq!(sim.block(at(0, SKY, 0)), AIR);
    let torch = |e: &SimEvent| matches!(e, SimEvent::Dropped { item, .. } if *item == ItemId::from(TORCH));
    assert_eq!(sim.events.iter().filter(|e| torch(e)).count(), 1, "the torch comes off as an item");
}

#[test]
fn torches_mount_on_all_four_wall_faces_reject_ceilings_and_drop_when_their_wall_breaks() {
    let mut sim = Sim::new(SEED, 2);
    let wall = at(0, SKY, 0);
    put(&mut sim, wall, STONE);
    // Underside of a ceiling: refused when no floor lies underneath.
    sim.apply(A, Action::Give { item: TORCH.into(), count: 6 });
    let slot = sim.player(A).unwrap().inventory.slots.iter().position(|s| s.item == TORCH.into()).unwrap() as u8;
    sim.apply(A, Action::PlaceBlock { pos: wall - UP, slot, facing: 0, against: wall });
    assert_eq!(sim.block(wall - UP), AIR, "cannot hang a torch upside-down from a ceiling");

    let cases = [
        (IVec3::new(0, 0, 1), WALL_TORCH_N),
        (IVec3::new(-1, 0, 0), WALL_TORCH_E),
        (IVec3::new(0, 0, -1), WALL_TORCH_S),
        (IVec3::new(1, 0, 0), WALL_TORCH_W),
    ];
    for (normal, expected) in cases {
        let pos = wall + normal;
        sim.apply(A, Action::PlaceBlock { pos, slot, facing: 0, against: wall });
        assert_eq!(sim.block(pos), expected, "mounted on wall face {normal:?}");
    }
    // Breaking one wall torch directly drops the standard TORCH item.
    sim.events.clear();
    sim.apply(A, Action::BreakBlock { pos: wall + IVec3::new(0, 0, 1) });
    assert_eq!(sim.block(wall + IVec3::new(0, 0, 1)), AIR);
    let is_torch_drop = |e: &SimEvent| matches!(e, SimEvent::Dropped { item, .. } if *item == ItemId::from(TORCH));
    assert_eq!(sim.events.iter().filter(|e| is_torch_drop(e)).count(), 1);

    // Breaking the wall block pops off the remaining three wall torches as TORCH items.
    sim.events.clear();
    sim.apply(A, Action::BreakBlock { pos: wall });
    for (normal, _) in &cases[1..] {
        assert_eq!(sim.block(wall + *normal), AIR, "wall torch at {normal:?} popped off");
    }
    assert_eq!(sim.events.iter().filter(|e| is_torch_drop(e)).count(), 3, "all three remaining wall torches dropped");
}
