use super::*;
use crate::action::Action;
use crate::block::{AIR, CONCRETE, DIRT, STORAGE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::item::{FORKLIFT, IRON_INGOT, IRON_PLATE, PALLET_JACK};
use crate::math::{IVec3, Vec3};
use crate::player::{Drive, Player};
use crate::save::SAVE_VERSION;
use crate::sim::{PlayerId, Sim};

/// Builds a flat test floor at `y = 20` of block `floor` around `(0, 20, 0)`.
fn flat_sim(floor: BlockId) -> Sim {
    let mut sim = Sim::new(42, 2);
    for z in -6..=6 {
        for x in -6..=6 {
            sim.world.set_block_anywhere_later(IVec3::new(x, 20, z), floor);
            for y in 21..=26 {
                sim.world.set_block_anywhere_later(IVec3::new(x, y, z), AIR);
            }
        }
    }
    sim
}

fn give_and_place(sim: &mut Sim, item: ItemId, pos: IVec3) -> u32 {
    let p0 = PlayerId(0);
    sim.apply(p0, Action::Give { item, count: 1 });
    let slot = sim.player(p0).unwrap().inventory.slots.iter().position(|s| s.item == item).unwrap() as u8;
    sim.apply(p0, Action::PlaceLifter { pos, slot, facing: 0 });
    sim.lifters.parked_at(pos).expect("placed lifter").id
}

#[test]
fn pallet_jack_moves_full_mk2_box_with_locks_and_label_intact() {
    let mut sim = flat_sim(CONCRETE);
    let p0 = PlayerId(0);
    let box_a = IVec3::new(1, 21, 0);
    let box_b = IVec3::new(-1, 21, 0);
    let stand = IVec3::new(0, 21, 0);

    // Build a Mk2 storage box with items, a custom label and a Mk2 slot lock.
    sim.world.set_block_anywhere_later(box_a, STORAGE);
    sim.factory.add_storage(box_a);
    sim.factory.upgrade(box_a); // Mk2 (36 slots)
    assert_eq!(sim.factory.box_store(box_a, IRON_INGOT, 64), 0);
    assert_eq!(sim.factory.box_store(box_a, IRON_PLATE, 40), 0);
    sim.factory.set_box_label(box_a, 2);
    sim.factory.lock_box_slot(box_a, 0, true);
    let locks_before = sim.factory.box_locks(box_a).unwrap();
    assert!(!locks_before[0].is_empty());

    // Place a Pallet Jack on flat floor, board it, and lift the full box.
    let id = give_and_place(&mut sim, PALLET_JACK, stand);
    assert_eq!(sim.player(p0).unwrap().inventory.count(PALLET_JACK), 0);
    sim.apply(p0, Action::BoardLifter { id });
    sim.apply(p0, Action::LiftBox { box_pos: box_a, from: stand });

    assert_eq!(sim.world.block_anywhere_or_generate(box_a), AIR);
    assert!(sim.factory.storage_at(box_a).is_none());
    let l = sim.lifters.operated_by(p0).unwrap();
    assert!(l.cargo.is_some());
    assert_eq!(l.lift_timer, TIERS[0].lift_ticks);

    // Cannot drop before hydraulic pump finishes.
    sim.apply(p0, Action::DropBox { target: box_b, from: stand });
    assert_eq!(sim.world.block_anywhere_or_generate(box_b), AIR);

    // Step through hydraulic lift ticks.
    for _ in 0..TIERS[0].lift_ticks {
        sim.step();
    }
    assert_eq!(sim.lifters.operated_by(p0).unwrap().lift_timer, 0);

    // Park while STILL loaded, and verify TakeLifter refuses while loaded!
    sim.apply(p0, Action::ParkLifter { pos: stand, facing: 2 });
    assert!(sim.lifters.operated_by(p0).is_none());
    assert!(sim.lifters.parked_at(stand).unwrap().cargo.is_some());
    sim.apply(p0, Action::TakeLifter { id });
    assert!(sim.lifters.by_id(id).is_some(), "loaded lifter must refuse pickup");

    // Re-board and set the box down at box_b.
    sim.apply(p0, Action::BoardLifter { id });
    sim.apply(p0, Action::DropBox { target: box_b, from: stand });
    assert_eq!(sim.world.block_anywhere_or_generate(box_b), STORAGE);
    let moved = sim.factory.storage_at(box_b).expect("dropped storage");
    assert_eq!(moved.tier, 1);
    assert_eq!(moved.label, 2);
    assert_eq!(moved.buf.slots[0].item, IRON_INGOT);
    assert_eq!(moved.buf.slots[0].count, 64);
    assert_eq!(moved.buf.slots[1].item, IRON_PLATE);
    assert_eq!(moved.buf.slots[1].count, 40);
    assert_eq!(sim.factory.box_locks(box_b).unwrap()[0], locks_before[0]);

    // Park empty and pick up the Pallet Jack back into inventory.
    sim.apply(p0, Action::ParkLifter { pos: stand, facing: 0 });
    sim.apply(p0, Action::TakeLifter { id });
    assert!(sim.lifters.by_id(id).is_none());
    assert_eq!(sim.player(p0).unwrap().inventory.count(PALLET_JACK), 1);
}

#[test]
fn forklift_stacks_high_while_pallet_jack_stays_floor_level() {
    let mut sim = flat_sim(DIRT);
    let p0 = PlayerId(0);
    let stand = IVec3::new(0, 21, 0);
    let base_box = IVec3::new(1, 21, 0);
    let stacked_pos = IVec3::new(1, 22, 0);
    let src_box = IVec3::new(-1, 21, 0);

    sim.world.set_block_anywhere_later(base_box, STORAGE);
    sim.factory.add_storage(base_box);
    sim.world.set_block_anywhere_later(src_box, STORAGE);
    sim.factory.add_storage(src_box);

    // Pallet Jack cannot place onto stacked_pos (dy = +1).
    let pj = give_and_place(&mut sim, PALLET_JACK, stand);
    sim.apply(p0, Action::BoardLifter { id: pj });
    sim.apply(p0, Action::LiftBox { box_pos: src_box, from: stand });
    for _ in 0..TIERS[0].lift_ticks {
        sim.step();
    }
    sim.apply(p0, Action::DropBox { target: stacked_pos, from: stand });
    assert_eq!(sim.world.block_anywhere_or_generate(stacked_pos), AIR);
    // Put box back down and park Pallet Jack.
    sim.apply(p0, Action::DropBox { target: src_box, from: stand });
    sim.apply(p0, Action::ParkLifter { pos: IVec3::new(0, 21, 2), facing: 0 });

    // Electric Forklift lifts src_box and stacks it on top of base_box (dy = +1).
    let fk = give_and_place(&mut sim, FORKLIFT, stand);
    sim.apply(p0, Action::BoardLifter { id: fk });
    sim.apply(p0, Action::LiftBox { box_pos: src_box, from: stand });
    for _ in 0..TIERS[1].lift_ticks {
        sim.step();
    }
    sim.apply(p0, Action::DropBox { target: stacked_pos, from: stand });
    assert_eq!(sim.world.block_anywhere_or_generate(stacked_pos), STORAGE);
    assert!(sim.factory.storage_at(stacked_pos).is_some());
}

#[test]
fn coop_leave_safely_parks_loaded_lifter() {
    let mut sim = flat_sim(CONCRETE);
    let p1 = PlayerId(1);
    sim.apply(p1, Action::Join { key: 999 });
    sim.apply(p1, Action::Give { item: FORKLIFT, count: 1 });
    let slot = sim.player(p1).unwrap().inventory.slots.iter().position(|s| s.item == FORKLIFT).unwrap() as u8;
    let stand = IVec3::new(0, 21, 0);
    let box_pos = IVec3::new(1, 21, 0);
    sim.world.set_block_anywhere_later(box_pos, STORAGE);
    sim.factory.add_storage(box_pos);
    sim.factory.box_store(box_pos, IRON_INGOT, 32);

    sim.apply(p1, Action::PlaceLifter { pos: stand, slot, facing: 0 });
    let id = sim.lifters.parked_at(stand).unwrap().id;
    sim.apply(p1, Action::BoardLifter { id });
    sim.apply(p1, Action::LiftBox { box_pos, from: stand });

    // Guest disconnects while driving a loaded forklift!
    sim.apply(p1, Action::Leave { pos: Vec3::new(2.5, 21.0, 0.5) });
    let parked = sim.lifters.by_id(id).expect("lifter kept on disconnect");
    assert!(parked.operator.is_none());
    assert_eq!(parked.pos, IVec3::new(2, 21, 0));
    assert_eq!(parked.cargo.as_ref().unwrap().buf.slots[0].count, 32);
}

#[test]
fn lifters_round_trip_bytes_and_paved_bonus_applies() {
    let mut sim = flat_sim(CONCRETE);
    let stand = IVec3::new(0, 21, 0);
    let box_pos = IVec3::new(1, 21, 0);
    sim.world.set_block_anywhere_later(box_pos, STORAGE);
    sim.factory.add_storage(box_pos);
    sim.factory.box_store(box_pos, IRON_PLATE, 50);

    let id = give_and_place(&mut sim, PALLET_JACK, stand);
    sim.apply(PlayerId(0), Action::BoardLifter { id });
    sim.apply(PlayerId(0), Action::LiftBox { box_pos, from: stand });

    let mut w = ByteWriter::default();
    sim.lifters.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    r.version = SAVE_VERSION;
    let decoded = Lifters::read_state(&mut r).expect("decode lifters");
    assert_eq!(decoded.list.len(), 1);
    assert_eq!(decoded.list[0].cargo.as_ref().unwrap().buf.slots[0].count, 50);

    assert!(is_paved(CONCRETE));
    assert!(!is_paved(DIRT));
    assert!(TIERS[0].roll_speed(true) > TIERS[0].roll_speed(false));
    assert!(TIERS[1].roll_speed(true) > TIERS[1].roll_speed(false));
    assert!(TIERS[1].speed > TIERS[0].paved_speed);
}

#[test]
fn wheeled_physics_blocks_jumping_and_strict_flat_stops_at_ledge() {
    // Ground only at x <= 0, y = 0; empty void for x > 0.
    let mut p = Player::new(Vec3::new(0.5, 1.0, 0.5));
    p.on_ground = true;
    p.drive = Some(Drive { speed: TIERS[0].speed, step_height: TIERS[0].step_height });
    p.input.forward = 0.0;
    p.input.strafe = 1.0; // move toward +X edge
    p.input.jump = true;
    let mut solid = |x: i32, y: i32, _z: i32| y == 0 && x <= 0;
    let mut block = |x: i32, y: i32, _z: i32| if y == 0 && x <= 0 { CONCRETE } else { AIR };
    for _ in 0..60 {
        p.step(1.0 / 60.0, &mut solid, &mut block);
    }
    assert!(p.pos.y >= 0.99 && p.pos.y <= 1.01, "driving cannot jump or fall off ledge: y={}", p.pos.y);
    assert!(p.pos.x <= 1.35, "strict-flat edge guard stopped at ledge: x={}", p.pos.x);
}

#[test]
fn forklift_climbs_half_slab_ramp_while_pallet_jack_cannot() {
    use crate::shape::{boxes_for, Corner, FULL, SLAB_B2};
    // Flat floor y = 0 for x <= 1, half-slab at (2, 1, 0), full block at (3, 1, 0).
    let mut boxes = |x: i32, y: i32, z: i32| {
        if y == 0 && (0..=4).contains(&x) && z == 0 {
            boxes_for(IVec3::new(x, y, z), FULL, Corner::Straight)
        } else if y == 1 && x == 2 && z == 0 {
            boxes_for(IVec3::new(x, y, z), SLAB_B2, Corner::Straight)
        } else if y == 1 && (3..=4).contains(&x) && z == 0 {
            boxes_for(IVec3::new(x, y, z), FULL, Corner::Straight)
        } else {
            crate::shape::CellBoxes::EMPTY
        }
    };
    let mut block = |x: i32, y: i32, z: i32| {
        if (y == 0 && (0..=4).contains(&x) && z == 0) || (y == 1 && (2..=4).contains(&x) && z == 0) {
            CONCRETE
        } else {
            AIR
        }
    };

    // Tier 0 Pallet Jack stops at the half-slab.
    let mut pj = Player::new(Vec3::new(0.5, 1.0, 0.5));
    pj.on_ground = true;
    pj.drive = Some(Drive { speed: TIERS[0].paved_speed, step_height: TIERS[0].step_height });
    pj.input.strafe = 1.0;
    for _ in 0..120 {
        pj.step_boxes(1.0 / 60.0, &mut boxes, &mut block);
    }
    assert!(pj.pos.y < 1.05, "Pallet Jack must not climb half-slab ramp: y={}", pj.pos.y);
    assert!(pj.pos.x < 1.75, "Pallet Jack blocked by half-slab: x={}", pj.pos.x);

    // Tier 1 Electric Forklift rolls smoothly up the half-slab onto y = 2.0!
    let mut fk = Player::new(Vec3::new(0.5, 1.0, 0.5));
    fk.on_ground = true;
    fk.drive = Some(Drive { speed: TIERS[1].paved_speed, step_height: TIERS[1].step_height });
    fk.input.strafe = 1.0;
    for _ in 0..120 {
        fk.step_boxes(1.0 / 60.0, &mut boxes, &mut block);
    }
    assert!(fk.pos.y >= 1.99, "Electric Forklift climbs half-slab ramp to y=2: y={}", fk.pos.y);
    assert!(fk.pos.x > 2.5, "Electric Forklift rolled past ramp: x={}", fk.pos.x);
}

#[test]
fn moved_storage_box_immediately_feeds_new_adjacent_belt() {
    let mut sim = flat_sim(CONCRETE);
    let p0 = PlayerId(0);
    let stand = IVec3::new(0, 21, 0);
    let box_a = IVec3::new(-1, 21, 0);
    let box_b = IVec3::new(1, 21, 0);
    let belt_pos = IVec3::new(2, 21, 0);

    // Place a belt facing +X leading away from box_b.
    sim.world.set_block_anywhere_later(belt_pos, crate::block::BELT);
    sim.factory.add_belt(belt_pos, 1);

    // Stock box_a with iron ingots and move it to box_b with a Forklift.
    sim.world.set_block_anywhere_later(box_a, STORAGE);
    sim.factory.add_storage(box_a);
    sim.factory.box_store(box_a, IRON_INGOT, 10);

    let fk = give_and_place(&mut sim, FORKLIFT, stand);
    sim.apply(p0, Action::BoardLifter { id: fk });
    sim.apply(p0, Action::LiftBox { box_pos: box_a, from: stand });
    for _ in 0..TIERS[1].lift_ticks {
        sim.step();
    }
    sim.apply(p0, Action::DropBox { target: box_b, from: stand });
    // Stepping the sim relinks the moved box to the belt and pushes an item out onto it.
    for _ in 0..20 {
        sim.step();
    }
    assert!(sim.factory.storage_count_at(box_b, IRON_INGOT) < 10, "moved box should feed adjacent belt after relink");
}

#[test]
fn carried_box_model_rotates_rigidly_with_lifter_yaw() {
    use crate::factory::INSTANCE_FLOATS;
    use std::f64::consts::FRAC_PI_2;

    let mut cargo = Storage::new(IVec3::ZERO);
    cargo.buf.add(IRON_INGOT, 10);
    let lifter =
        Lifter { id: 1, tier: 1, pos: IVec3::ZERO, facing: 0, cargo: Some(cargo), operator: None, lift_timer: 0 };

    let mut unrotated = Vec::new();
    let mut turned = Vec::new();
    model::write_first_person(&mut unrotated, &lifter, Vec3::ZERO, 0.0, 0.0);
    model::write_first_person(&mut turned, &lifter, Vec3::ZERO, FRAC_PI_2, 0.0);
    assert_eq!(unrotated.len(), turned.len());

    // Every single box record (lifter + carried storage box) must rotate its yaw by FRAC_PI_2 and its XZ position
    // around the origin by +90° (x' = -z, z' = x).
    for (a, b) in unrotated.chunks_exact(INSTANCE_FLOATS).zip(turned.chunks_exact(INSTANCE_FLOATS)) {
        assert!((b[0] - (-a[2])).abs() < 1e-4, "x' = -z: {:?} vs {:?}", &a[..4], &b[..4]);
        assert!((b[1] - a[1]).abs() < 1e-4, "y unchanged");
        assert!((b[2] - a[0]).abs() < 1e-4, "z' = x: {:?} vs {:?}", &a[..4], &b[..4]);
        assert!((b[3] - (a[3] + FRAC_PI_2 as f32)).abs() < 1e-4, "yaw rotated: {} vs {}", a[3], b[3]);
    }
}
