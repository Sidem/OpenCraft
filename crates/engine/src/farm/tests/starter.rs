//! A small first harvest can start a depot, with a separate slot for fertiliser.
use super::*;
#[test]
fn one_stack_of_potatoes_sows_the_ground_it_can_cover() {
    use crate::block::{COAL_ORE, FARM_DEPOT, GENERATOR, POLE};
    let mut sim = Sim::new(2024, 2);
    // Advance to warm early summer (day 10) so wheat emerges and ripens quickly.
    sim.tick = 10 * DAY_TICKS;
    let y = 90;
    // Depot at (0, y, 0) facing North (dir=0 -> back = -Z, right = +X).
    // 16x16 field lies at x in -7..=8, z in -17..=-2, ground at y - 1.
    for z in -20..=6 {
        for x in -10..=12 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..6 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
        }
    }
    let depot = IVec3::new(0, y, 0);
    sim.factory.place(&mut sim.world, FARM_DEPOT, depot, 0, IVec3::new(0, y - 1, 0), 0);
    // Power via Generator + Pole within range.
    let gen = IVec3::new(-3, y, 1);
    let pole = IVec3::new(-1, y, 1);
    sim.factory.place(&mut sim.world, GENERATOR, gen, 0, IVec3::new(-3, y - 1, 1), 0);
    sim.factory.place(&mut sim.world, POLE, pole, 0, IVec3::new(-1, y - 1, 1), 0);
    sim.factory.insert(gen, COAL_ORE.into(), 64);

    sim.step();
    assert_eq!(sim.factory.insert(depot, item::BONE_MEAL, 32), 32);
    assert_eq!(sim.factory.insert(depot, item::POTATO, 64), 64);
    let input = &sim.factory.processor_at(depot, FARM_DEPOT).input;
    assert_eq!(input.slots[2].item, item::BONE_MEAL);
    for _ in 0..6000 {
        sim.step();
        if let Some(f) =
            sim.farms.fields.iter().find(|f| f.kind == FieldKind::Machine && f.status == FieldStatus::Growing)
        {
            assert!(f.cells > 0 && f.cells < 256);
            assert!(CropId::Potatoes.spec().seed_items(f.cells) <= 64);
            assert!(CropId::Potatoes.spec().seed_items(f.cells + 1) > 64);
            return;
        }
    }
    panic!("starter field did not grow");
}
