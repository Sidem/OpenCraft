use crate::action::Action;
use crate::block::{
    AIR, BELT, COAL_ORE, CONSTRUCTOR, FILTER, GENERATOR, IRON_ORE, LIFT, MERGER, POLE, POWER_BELT, SPLITTER, STONE,
    STORAGE,
};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::tests::face_fight::face_fight;
use crate::factory::tests::run;
use crate::factory::{Factory, Hookup};
use crate::item::{POWER_BELT_ITEM, POWER_BELT_MK2, POWER_BELT_MK3, POWER_BELT_MK4};
use crate::math::{IVec3, Vec3};
use crate::sim::{PlayerId, Sim, SimEvent};
use crate::world::World;

const EAST: u8 = 1;

fn place(f: &mut Factory, world: &mut World, block: crate::block::BlockId, pos: IVec3, dir: u8, tier: u8) {
    f.place(world, block, pos, dir, pos - IVec3::new(0, 1, 0), tier);
}

#[test]
fn power_belts_bridge_two_distant_poles_losslessly_and_break_when_line_breaks() {
    let mut world = World::new(1, 2);
    let mut f = Factory { by_hand: true, ..Factory::default() };
    // Two poles 30 blocks apart (far beyond Mk1's 10-block link range), joined by a belt run with Power Belts at each end.
    let pole_a = IVec3::new(0, 10, 2);
    let pole_b = IVec3::new(30, 10, 2);
    let tap_a = IVec3::new(0, 10, 0);
    let tap_b = IVec3::new(30, 10, 0);
    let gen = IVec3::new(0, 10, 4);
    let cons = IVec3::new(30, 10, 4);

    place(&mut f, &mut world, POLE, pole_a, 0, 0);
    place(&mut f, &mut world, POLE, pole_b, 0, 0);
    place(&mut f, &mut world, GENERATOR, gen, 0, 0);
    place(&mut f, &mut world, CONSTRUCTOR, cons, 0, 0);
    f.set_recipe(cons, Some(2)); // Iron Plate in Constructor
    f.insert(gen, COAL_ORE.into(), 8);
    f.insert(cons, crate::item::IRON_INGOT, 8);

    place(&mut f, &mut world, POWER_BELT, tap_a, EAST, 0);
    for x in 1..30 {
        place(&mut f, &mut world, BELT, IVec3::new(x, 10, 0), EAST, 0);
    }
    place(&mut f, &mut world, POWER_BELT, tap_b, EAST, 0);

    f.connect(pole_a, gen);
    f.connect(pole_a, tap_a);
    f.connect(pole_b, cons);
    f.connect(pole_b, tap_b);

    run(&mut f, 0.2, |_| {});
    assert_eq!(f.power.pole_grid[0], f.power.pole_grid[1], "distant poles unite into one grid");
    assert_eq!(f.power.pole_side[0], f.power.pole_side[1], "lossless bridge shares one power side");
    let g = f.power.pole_grid[0] as usize;
    assert_eq!(f.power.demand[g], 15, "constructor draws 15 kW with zero transmission loss");
    assert_eq!(f.power.supply[g], 15);
    assert!(f.describe(tap_a).unwrap().contains("Bridging 2 power belts across 31 belt segments"));

    // Breaking a belt in the middle immediately splits the grids.
    f.remove(IVec3::new(15, 10, 0));
    run(&mut f, 0.1, |_| {});
    assert_ne!(f.power.pole_grid[0], f.power.pole_grid[1], "broken belt splits the power grids");
    assert!(f.describe(tap_a).unwrap().contains("Wired to 1 pole"));

    // Rebuilding the belt bridges them again.
    place(&mut f, &mut world, BELT, IVec3::new(15, 10, 0), EAST, 0);
    run(&mut f, 0.1, |_| {});
    assert_eq!(f.power.pole_grid[0], f.power.pole_grid[1]);
}

#[test]
fn power_conducts_through_lifts_underpasses_and_routers_but_not_parallel_belts_or_boxes() {
    let mut world = World::new(1, 2);
    let mut f = Factory { by_hand: true, ..Factory::default() };

    // Chain: Power Belt (0) -> Underpass pair (1..=4) -> Splitter (5) -> Belt (6) -> Filter (7) -> Belt (8)
    //        -> Merger (9) -> Belt (10) -> Lift column (11, y=10..=11) -> Belt (12, y=12) -> Power Belt (13, y=12)
    let tap_a = IVec3::new(0, 10, 0);
    let tap_b = IVec3::new(13, 12, 0);
    place(&mut f, &mut world, POWER_BELT, tap_a, EAST, 0);
    f.add_pass(
        &crate::factory::PassPlan {
            entry: IVec3::new(1, 10, 0),
            exit: IVec3::new(4, 10, 0),
            slot: 0,
            facing: EAST,
            exit_facing: EAST,
        },
        0,
    );
    place(&mut f, &mut world, SPLITTER, IVec3::new(5, 10, 0), EAST, 0);
    place(&mut f, &mut world, BELT, IVec3::new(6, 10, 0), EAST, 0);
    place(&mut f, &mut world, FILTER, IVec3::new(7, 10, 0), EAST, 0);
    place(&mut f, &mut world, BELT, IVec3::new(8, 10, 0), EAST, 0);
    place(&mut f, &mut world, MERGER, IVec3::new(9, 10, 0), EAST, 0);
    place(&mut f, &mut world, BELT, IVec3::new(10, 10, 0), EAST, 0);
    place(&mut f, &mut world, LIFT, IVec3::new(11, 10, 0), EAST, 0);
    place(&mut f, &mut world, LIFT, IVec3::new(11, 11, 0), EAST, 0);
    place(&mut f, &mut world, BELT, IVec3::new(12, 12, 0), EAST, 0);
    place(&mut f, &mut world, POWER_BELT, tap_b, EAST, 0);

    // Parallel adjacent unlinked belt lane one block away (z = 1) must stay electrically isolated.
    let parallel_tap = IVec3::new(0, 10, 1);
    place(&mut f, &mut world, POWER_BELT, parallel_tap, EAST, 0);
    place(&mut f, &mut world, BELT, IVec3::new(1, 10, 1), EAST, 0);

    // Separate belt line separated by a Storage Box must stay isolated.
    place(&mut f, &mut world, STORAGE, IVec3::new(14, 12, 0), 0, 0);
    let after_box_tap = IVec3::new(15, 12, 0);
    place(&mut f, &mut world, POWER_BELT, after_box_tap, EAST, 0);

    let pole_a = IVec3::new(0, 10, -3);
    let pole_b = IVec3::new(13, 12, -3);
    let pole_parallel = IVec3::new(0, 10, 4);
    let pole_after_box = IVec3::new(15, 12, 4);
    for p in [pole_a, pole_b, pole_parallel, pole_after_box] {
        place(&mut f, &mut world, POLE, p, 0, 0);
    }
    f.connect(pole_a, tap_a);
    f.connect(pole_b, tap_b);
    f.connect(pole_parallel, parallel_tap);
    f.connect(pole_after_box, after_box_tap);

    run(&mut f, 0.1, |_| {});
    assert_eq!(f.power.pole_grid[0], f.power.pole_grid[1], "bridges across underpass, routers and lifts");
    assert_ne!(f.power.pole_grid[0], f.power.pole_grid[2], "parallel adjacent belt does not conduct");
    assert_ne!(f.power.pole_grid[0], f.power.pole_grid[3], "storage box isolates power grids");
}

#[test]
fn each_power_belt_wires_to_at_most_one_pole() {
    let mut world = World::new(1, 2);
    let mut f = Factory { by_hand: true, ..Factory::default() };
    let tap = IVec3::new(0, 10, 0);
    let pole_a = IVec3::new(0, 10, 2);
    let pole_b = IVec3::new(0, 10, -2);
    place(&mut f, &mut world, POWER_BELT, tap, EAST, 0);
    place(&mut f, &mut world, POLE, pole_a, 0, 0);
    place(&mut f, &mut world, POLE, pole_b, 0, 0);

    assert_eq!(f.hookup(pole_a, tap), Hookup::Connect);
    f.connect(pole_a, tap);
    assert_eq!(f.slots_used(pole_a), 1);
    assert_eq!(f.hookup(pole_a, tap), Hookup::Disconnect);
    assert_eq!(f.hookup(pole_b, tap), Hookup::Move(pole_a));

    // Connecting pole B moves the wire from pole A instead of allowing two poles on one Power Belt.
    f.connect(pole_b, tap);
    assert_eq!((f.slots_used(pole_a), f.slots_used(pole_b)), (0, 1));
    assert_eq!(f.wired_pole(tap), Some(pole_b));
}

#[test]
fn power_belts_carry_items_at_tier_speed_drop_true_tier_and_survive_saves() {
    // Throughput check: Mk3 Power Belt carries items through a line at Mk3 speed.
    let mut f = Factory::default();
    let mut world = World::new(1, 2);
    f.add_storage(IVec3::ZERO);
    f.stock(IVec3::ZERO, IRON_ORE.into(), 200);
    for x in 1..=4 {
        place(&mut f, &mut world, POWER_BELT, IVec3::new(x, 0, 0), EAST, 2);
    }
    f.add_storage(IVec3::new(5, 0, 0));
    run(&mut f, 4.0, |_| {});
    let moved = f.storage_count_at(IVec3::new(5, 0, 0), IRON_ORE.into());
    assert!(moved >= 25, "Mk3 Power Belt should carry items fast, moved {moved}");

    // Save/load round trip keeps Shape::Power and tier.
    let mut w = ByteWriter::default();
    f.write_state(&mut w);
    let g = Factory::read_state(&mut world, &mut ByteReader::new(&w.bytes)).expect("reload");
    assert_eq!(g.tiered_at(IVec3::new(2, 0, 0)), Some((POWER_BELT, 2)));
    assert!(g.belt_at(IVec3::new(2, 0, 0)).shape.is_power());

    // Placing and breaking each Mk1–Mk4 Power Belt drops the exact same tier item.
    let mut sim = Sim::new(7, 2);
    let p = PlayerId(0);
    for (tier, item) in [POWER_BELT_ITEM, POWER_BELT_MK2, POWER_BELT_MK3, POWER_BELT_MK4].into_iter().enumerate() {
        let pos = IVec3::new(10 + tier as i32 * 2, 120, 10);
        sim.world.set_block_anywhere(pos, AIR);
        sim.world.set_block_anywhere(pos - IVec3::new(0, 1, 0), STONE);
        sim.apply(p, Action::Give { item, count: 1 });
        let slot = sim.player(p).unwrap().inventory.slots.iter().position(|s| s.item == item).unwrap() as u8;
        sim.apply(p, Action::PlaceBlock { pos, slot, facing: EAST, against: pos - IVec3::new(0, 1, 0) });
        assert_eq!(sim.factory.tiered_at(pos), Some((POWER_BELT, tier as u8)));
        sim.events.clear();
        sim.apply(p, Action::BreakBlock { pos });
        let dropped = sim.events.iter().find_map(|e| match *e {
            SimEvent::Dropped { item, .. } => Some(item),
            _ => None,
        });
        assert_eq!(dropped, Some(item), "Power Belt Mk{} drops itself", tier + 1);
    }
}

#[test]
fn power_belt_model_has_no_fighting_faces() {
    let mut world = World::new(1, 2);
    let mut f = Factory { by_hand: true, ..Factory::default() };
    let pos = IVec3::new(0, 10, 0);
    for tier in 0..4u8 {
        place(&mut f, &mut world, POWER_BELT, pos, EAST, tier);
        f.update(&mut world, 0, &mut Vec::new());
        let mut out = Vec::new();
        f.write_instances(&mut out, pos.as_vec3() + Vec3::new(0.5, 2.0, 4.0), 0.0, 50.0);
        assert_eq!(face_fight(&out), None, "Power Belt Mk{} faces must not fight", tier + 1);
    }
}
