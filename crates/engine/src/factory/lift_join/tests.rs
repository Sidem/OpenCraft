use super::super::tests::{run, stocked_box};
use super::super::Factory;
use crate::block::{BlockId, FILTER, IRON_ORE, LIFT, MERGER, SPLITTER};
use crate::math::IVec3;
use crate::world::World;

const EAST: u8 = 1;
const ROUTERS: [BlockId; 3] = [SPLITTER, FILTER, MERGER];

fn v(x: i32, y: i32) -> IVec3 {
    IVec3::new(x, y, 0)
}

fn router(f: &mut Factory, block: BlockId, pos: IVec3) {
    f.place(&mut World::new(1, 2), block, pos, EAST, pos, 0);
}

/// A lift piece heading east; `drop` places it as a drop (`LIFT_DROP`).
fn lift(f: &mut Factory, pos: IVec3, drop: bool) {
    let facing = EAST | if drop { crate::factory::LIFT_DROP } else { 0 };
    f.place(&mut World::new(1, 2), LIFT, pos, facing, pos - IVec3::new(0, 1, 0), 0);
}

/// How many of the 10 ores reach the box at `at` in 30 s.
fn arrived(f: &mut Factory, at: IVec3) -> u32 {
    run(f, 30.0, |_| {});
    f.storage_count_at(at, IRON_ORE.into())
}

/// A box feeding a router at `r` down a belt from the west, at `r`'s level.
fn fed_router(f: &mut Factory, block: BlockId, r: IVec3) {
    stocked_box(f, r - IVec3::new(2, 0, 0), IRON_ORE.into(), 10);
    f.add_belt(r - IVec3::new(1, 0, 0), EAST);
    router(f, block, r);
}

#[test]
fn a_router_feeds_a_lift_and_takes_from_its_top_at_either_height() {
    for block in ROUTERS {
        let mut f = Factory::default();
        fed_router(&mut f, block, v(0, 0));
        lift(&mut f, v(1, 0), false);
        lift(&mut f, v(1, 1), false);
        f.add_belt(v(2, 2), EAST);
        f.add_storage(v(3, 2));
        assert_eq!(arrived(&mut f, v(3, 2)), 10, "{block}: router into a lift's foot");

        // The top lift hands on one ahead and one up, or into a router right ahead at its own level.
        for level in [2, 1] {
            let mut f = Factory::default();
            stocked_box(&mut f, v(-1, 0), IRON_ORE.into(), 10);
            lift(&mut f, v(0, 0), false);
            lift(&mut f, v(0, 1), false);
            router(&mut f, block, v(1, level));
            f.add_belt(v(2, level), EAST);
            f.add_storage(v(3, level));
            assert_eq!(arrived(&mut f, v(3, level)), 10, "{block}: lift top into a router at level {level}");
        }
    }
}

#[test]
fn a_router_feeds_a_drop_from_above_or_beside_its_top() {
    for block in ROUTERS {
        for (level, placed_as_drop) in [(2, true), (1, true), (2, false), (1, false)] {
            let mut f = Factory::default();
            fed_router(&mut f, block, v(0, level));
            lift(&mut f, v(1, 1), placed_as_drop);
            lift(&mut f, v(1, 0), placed_as_drop);
            f.add_belt(v(2, 0), EAST);
            f.add_storage(v(3, 0));
            let got = arrived(&mut f, v(3, 0));
            assert_eq!(got, 10, "{block}: router at level {level} into a drop (placed as one: {placed_as_drop})");
        }
        // A drop's foot already fed routers.
        let mut f = Factory::default();
        stocked_box(&mut f, v(-1, 2), IRON_ORE.into(), 10);
        f.add_belt(v(0, 2), EAST);
        lift(&mut f, v(1, 1), true);
        lift(&mut f, v(1, 0), true);
        router(&mut f, block, v(2, 0));
        f.add_belt(v(3, 0), EAST);
        f.add_storage(v(4, 0));
        assert_eq!(arrived(&mut f, v(4, 0)), 10, "{block}: drop into a router");
    }
}

#[test]
fn a_router_behind_a_columns_foot_still_lifts() {
    // One piece: the router is behind both its top and its foot, and the foot wins (a lift, as before).
    let mut f = Factory::default();
    fed_router(&mut f, SPLITTER, v(0, 0));
    lift(&mut f, v(1, 0), false);
    f.add_belt(v(2, 1), EAST);
    f.add_storage(v(3, 1));
    assert_eq!(arrived(&mut f, v(3, 1)), 10);
}
