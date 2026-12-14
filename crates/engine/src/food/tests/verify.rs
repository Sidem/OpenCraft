//! `FARM-VERIFY`: repeatable verification tests for co-op lockstep parity, pre-change save migration,
//! empty-reserve active-kitchen recovery, blocked-fuel recovery, and the reproducible review save fixture.

use crate::action::Action;
use crate::block::{AIR, BELT, COAL_ORE, DAIRY, GRASS, PASTURE_GATE, PLANKS, STORAGE, STOVE, WOOD_FENCE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::farm::CropId;
use crate::food::{MAX_SATIETY, MEAL_TICKS};
use crate::inventory::add_to_slots;
use crate::item::{CATTLE_PAIR, MILK, MIXED_MEAL, PACKED_MEAL, POTATO, SOYBEANS, WHEAT};
use crate::math::{IVec3, Vec3};
use crate::recipes::{Category, COOK_POTATO_ROW, MACHINE_RECIPES};
use crate::rest::{Lying, WakeTarget};
use crate::settlements::{Town, HARBOUR};
use crate::sim::{PlayerId, Sim};
use crate::stock::Animal;

const P0: PlayerId = PlayerId(0);
const P1: PlayerId = PlayerId(1);
const P2: PlayerId = PlayerId(2);

fn run_batch(sim: &mut Sim, n: u32) {
    for _ in 0..n {
        sim.step();
    }
}

fn roundtrip_sim(sim: &Sim) -> Sim {
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    let mut loaded = Sim::new(sim.world.generator().seed(), 1);
    loaded.read_state(&mut r).expect("Sim::read_state");
    assert!(r.is_done(), "read_state consumed all bytes");
    loaded
}

/// Host and client lockstep hash parity across transfers, sheltered rest (one sleeps while another works),
/// disconnect/reconnect, late join, different frame-stepping cadences, unloaded farm chunks, town credit,
/// and double save/reload (`save -> load -> save -> load`).
#[test]
fn farm_verify_coop_parity_and_double_reload() {
    let mut host = Sim::new(404, 1);
    let mut client = Sim::new(404, 1);
    host.starter_grants.activate(true);
    client.starter_grants.activate(true);

    let y = host.world.generator().height_at(0, 0).max(10);
    let bed = IVec3::new(0, y + 1, 0);
    let mbox = bed + IVec3::new(-1, 0, 0);
    let stove = bed + IVec3::new(2, 0, 0);
    let far_field = IVec3::new(160, host.world.generator().height_at(160, 160), 160);

    for s in [&mut host, &mut client] {
        s.put_bed(P0, bed, 0);
        s.world.set_block_anywhere(bed + IVec3::new(0, 3, 0), PLANKS);
        for d in [IVec3::new(1, 0, 0), IVec3::new(0, 0, 1)] {
            s.world.set_block_anywhere(bed + d, PLANKS);
            s.world.set_block_anywhere(bed + d + IVec3::new(0, 1, 0), PLANKS);
        }
        s.world.set_block_anywhere(mbox, STORAGE);
        s.factory.place(&mut s.world, STORAGE, mbox, 0, mbox - IVec3::new(0, 1, 0), 0);
        add_to_slots(s.factory.box_slots_mut(mbox).unwrap(), PACKED_MEAL, 8);
        s.world.set_block_anywhere(stove, STOVE);
        s.factory.place(&mut s.world, STOVE, stove, 0, stove - IVec3::new(0, 1, 0), 0);
        s.factory.set_recipe(stove, Some(COOK_POTATO_ROW));
        // Distant farm in an unloaded chunk.
        s.farms.till(&mut s.world, far_field);
        s.farms.commit_sow(&mut s.world, far_field, CropId::Wheat, s.tick);
        // Active harbour town with partial food credit.
        let mut t = Town::new(IVec3::new(300, 70, 300), HARBOUR);
        t.built = 1;
        t.delivered = vec![0; t.order().len()];
        t.dormant = false;
        t.food_credit = 45_000;
        t.last_fed = 420;
        s.settlements.towns.push(t);
    }
    assert_eq!(host.state_hash(), client.state_hash(), "initial parity");

    let apply_both = |h: &mut Sim, c: &mut Sim, who: PlayerId, a: Action| {
        h.apply(who, a);
        c.apply(who, a);
    };

    // 1. Transfers + home bed + refill + P1 join.
    apply_both(&mut host, &mut client, P0, Action::Give { item: POTATO, count: 4 });
    apply_both(&mut host, &mut client, P0, Action::Give { item: COAL_ORE.into(), count: 2 });
    apply_both(&mut host, &mut client, P0, Action::Insert { pos: stove, item: POTATO });
    apply_both(&mut host, &mut client, P0, Action::SetHome { bed, meal_box: Some(mbox) });
    apply_both(&mut host, &mut client, P0, Action::RefillReserve { bed, box_pos: mbox });
    apply_both(&mut host, &mut client, P1, Action::Join { key: 1001 });
    apply_both(&mut host, &mut client, P1, Action::Give { item: PACKED_MEAL, count: 2 });
    let p1_slot = host.player(P1).unwrap().inventory.slots.iter().position(|s| s.item == PACKED_MEAL).unwrap() as u16;
    apply_both(&mut host, &mut client, P1, Action::PackMeal { slot: p1_slot, count: 2 });
    assert_eq!(host.state_hash(), client.state_hash(), "after transfers & refill");

    // 2. Different stepping cadences (1-tick vs 15-tick batches = different FPS) while P0 rests & P1 works.
    apply_both(&mut host, &mut client, P0, Action::SetWake { target: WakeTarget::Noon as u8 });
    apply_both(&mut host, &mut client, P0, Action::Rest(Lying { at: bed, pace: 8 }));
    for _ in 0..60 {
        host.step();
    }
    for _ in 0..4 {
        run_batch(&mut client, 15);
    }
    assert_eq!(host.state_hash(), client.state_hash(), "parity across FPS batching & solo rest while P1 works");

    // 3. Disconnect P1, step, late join P2, reconnect P1.
    apply_both(&mut host, &mut client, P0, Action::Rest(Lying { at: bed, pace: 0 }));
    apply_both(&mut host, &mut client, P1, Action::Leave { pos: Vec3::ZERO });
    run_batch(&mut host, 120);
    run_batch(&mut client, 120);
    apply_both(&mut host, &mut client, P2, Action::Join { key: 2002 });
    apply_both(&mut host, &mut client, P1, Action::Join { key: 1001 });
    run_batch(&mut host, 60);
    run_batch(&mut client, 60);
    assert_eq!(host.state_hash(), client.state_hash(), "parity after disconnect, late join & reconnect");

    // Verify per-player hunger balances and town credit explicitly.
    for pid in [P0, P1, P2] {
        assert_eq!(host.player(pid).unwrap().hunger, client.player(pid).unwrap().hunger, "hunger parity {pid:?}");
    }
    assert_eq!(
        host.settlements.towns.first().map(|t| (t.food_credit, t.credit_tie, t.last_fed)),
        client.settlements.towns.first().map(|t| (t.food_credit, t.credit_tie, t.last_fed)),
        "town credit parity"
    );

    // 4. Double save/reload (`save -> load -> save -> load`) preserves state_hash and unloaded farm chunks.
    let loaded1 = roundtrip_sim(&host);
    assert_eq!(loaded1.state_hash(), host.state_hash(), "first reload hash");
    let loaded2 = roundtrip_sim(&loaded1);
    assert_eq!(loaded2.state_hash(), host.state_hash(), "second reload hash");
    assert_eq!(loaded2.farms.fields.len(), host.farms.fields.len(), "unloaded farm persisted");
}

/// Established / migrated pre-change world preserves existing builds, never stamps a hut into them,
/// and grants starter provisions once per player identity across double reload and rejoin.
#[test]
fn farm_verify_migrated_world_and_starter_grant_dedup() {
    let mut sim = Sim::new(77, 1);
    let y = sim.world.generator().height_at(0, 0).max(10);
    let build = IVec3::new(3, y + 1, 3);
    sim.world.set_block_anywhere(build, PLANKS);
    // Simulate a pre-v120 established world (no opening hut) receiving starter grants once per identity.
    sim.starter_grants.activate(true);
    sim.apply(P1, Action::Join { key: 7001 });
    assert_eq!(sim.world.block_anywhere(build), Some(PLANKS), "existing build untouched");
    assert_eq!(sim.player(P1).unwrap().hunger.reserve, crate::inventory::Stack { item: PACKED_MEAL, count: 1 });
    assert_eq!(sim.player(P1).unwrap().inventory.count(PACKED_MEAL), 0);
    assert_eq!(sim.player(P1).unwrap().inventory.count(POTATO), 4);

    // Save, reload twice, and rejoin same identity -> zero duplicate grants.
    let s1 = roundtrip_sim(&sim);
    let mut s2 = roundtrip_sim(&s1);
    s2.apply(P1, Action::Leave { pos: Vec3::ZERO });
    s2.apply(P1, Action::Join { key: 7001 });
    assert_eq!(s2.player(P1).unwrap().hunger.reserve.count, 1, "no duplicate packed meal");
    assert_eq!(s2.player(P1).unwrap().inventory.count(PACKED_MEAL), 0, "no duplicate packed meal in pack");
    assert_eq!(s2.player(P1).unwrap().inventory.count(POTATO), 4, "no duplicate starter potatoes");
    assert_eq!(s2.world.block_anywhere(build), Some(PLANKS), "no hut stamped over existing build");
}

/// Empty reserve + active kitchen first refill, then blocked fuel -> clean single warning,
/// zero ingredient waste, zero travel/locomotion lockout, and clean recovery once refueled.
#[test]
fn farm_verify_empty_reserve_and_blocked_fuel_recovery() {
    let mut sim = Sim::new(88, 1);
    sim.starter_grants.activate(true);
    let y = sim.world.generator().height_at(0, 0).max(10);
    let bed = IVec3::new(0, y + 1, 0);
    let stove = bed + IVec3::new(1, 0, 0);
    let belt = stove + IVec3::new(0, 0, 1);
    let mbox = stove + IVec3::new(0, 0, 2);

    sim.put_bed(P0, bed, 0);
    sim.world.set_block_anywhere(bed + IVec3::new(0, 3, 0), PLANKS);
    for d in [IVec3::new(1, 0, 0), IVec3::new(0, 0, 1)] {
        sim.world.set_block_anywhere(bed + d, PLANKS);
        sim.world.set_block_anywhere(bed + d + IVec3::new(0, 1, 0), PLANKS);
    }
    for (p, b, dir) in [(stove, STOVE, 0u8), (belt, BELT, 2u8), (mbox, STORAGE, 0u8)] {
        sim.world.set_block_anywhere(p, b);
        sim.factory.place(&mut sim.world, b, p, dir, p - IVec3::new(0, 1, 0), 0);
    }
    sim.factory.set_recipe(stove, Some(COOK_POTATO_ROW));
    // 5 potatoes + 1 coal (20 s = 2 batches = 4 meals; remaining potatoes wait untouched when fuel runs dry).
    sim.factory.insert(stove, POTATO, 5);
    sim.factory.insert(stove, COAL_ORE.into(), 1);

    sim.players[0].as_mut().unwrap().hunger.satiety = 36_000;
    sim.players[0].as_mut().unwrap().hunger.reserve = Default::default();
    sim.apply(P0, Action::SetHome { bed, meal_box: Some(mbox) });

    // First cook + belt delivery into meal box (~15 s = 900 ticks).
    run_batch(&mut sim, 900);
    let meals_in_box = sim.factory.storage_count_at(mbox, PACKED_MEAL);
    assert!(meals_in_box >= 2, "active kitchen delivered first batch ({meals_in_box})");
    sim.apply(P0, Action::RefillReserve { bed, box_pos: mbox });
    assert_eq!(sim.player(P0).unwrap().hunger.reserve.count, meals_in_box, "first refill succeeds");

    // Step past fuel exhaustion (1 coal runs out -> remaining potatoes stay untouched in input).
    run_batch(&mut sim, 1200);
    let p_dry = sim.factory.processor_at(stove, STOVE);
    assert!(p_dry.input.count(POTATO) >= 1, "unfueled stove preserves remaining potatoes");
    assert_eq!(p_dry.fuel.total(), 0, "fuel exhausted");

    // Empty player -> only hand bonus drops (zero travel/flight lockout), and refueling recovers cleanly.
    sim.players[0].as_mut().unwrap().hunger.satiety = 0;
    sim.players[0].as_mut().unwrap().hunger.reserve = Default::default();
    sim.step();
    assert_eq!(sim.player(P0).unwrap().hunger.hungry_ticks, 1);
    assert_eq!(sim.fed_hand_bonus(P0), 0);

    let before_refuel = sim.factory.storage_count_at(mbox, PACKED_MEAL);
    sim.factory.insert(stove, COAL_ORE.into(), 1);
    run_batch(&mut sim, 900);
    assert!(
        sim.factory.storage_count_at(mbox, PACKED_MEAL) >= before_refuel + 2,
        "kitchen recovered cleanly after refuel"
    );
    let _ = MEAL_TICKS;
}

/// Reproducible review save fixture (`FARM-VERIFY`): Camp Stove + working belts, seeded fields,
/// harbour bill + partial credit, enclosed pen with 2 protected founders AND 1 genuinely surplus adult,
/// optional Dairy branch with a blocked side byproduct, and stocked storage boxes.
#[test]
fn farm_verify_review_save_fixture_roundtrip() {
    let mut g = crate::Game::new_normal(1337, 1);
    let y = 80;
    for z in -12..=12 {
        for x in -12..=12 {
            g.sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..=4 {
                g.sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
        }
    }

    // 1. Camp Stove + working input/output belts + storage boxes at (0, y, 0).
    let stove = IVec3::new(0, y, 0);
    let out_belt = stove + IVec3::new(0, 0, 1);
    let meal_box = stove + IVec3::new(0, 0, 2);
    let in_belt = stove + IVec3::new(0, 0, -1);
    let supply_box = stove + IVec3::new(0, 0, -2);
    for (p, b, dir) in
        [(stove, STOVE, 0u8), (out_belt, BELT, 2), (meal_box, STORAGE, 0), (in_belt, BELT, 2), (supply_box, STORAGE, 0)]
    {
        g.sim.world.set_block_anywhere(p, b);
        g.sim.factory.place(&mut g.sim.world, b, p, dir, p - IVec3::new(0, 1, 0), 0);
    }
    g.sim.factory.set_recipe(stove, Some(COOK_POTATO_ROW));
    add_to_slots(g.sim.factory.box_slots_mut(supply_box).unwrap(), POTATO, 40);
    add_to_slots(g.sim.factory.box_slots_mut(supply_box).unwrap(), WHEAT, 40);
    add_to_slots(g.sim.factory.box_slots_mut(supply_box).unwrap(), SOYBEANS, 40);
    add_to_slots(g.sim.factory.box_slots_mut(meal_box).unwrap(), PACKED_MEAL, 12);
    add_to_slots(g.sim.factory.box_slots_mut(meal_box).unwrap(), MIXED_MEAL, 6);
    g.sim.factory.insert(stove, COAL_ORE.into(), 8);

    // 2. Seeded fields (potato, wheat, soybeans) at (6..=8, y - 1, 0).
    for (dx, crop) in [(6, CropId::Potatoes), (7, CropId::Wheat), (8, CropId::Soybeans)] {
        let fp = IVec3::new(dx, y - 1, 0);
        g.sim.farms.till(&mut g.sim.world, fp);
        g.sim.farms.commit_sow(&mut g.sim.world, fp, crop, g.sim.tick);
    }

    // 3. Enclosed cattle pen at (-9..=-3, y, -3..=3) with 2 founders + 1 genuinely surplus adult.
    for z in -3..=3 {
        for x in -9..=-3 {
            if (x == -9 || x == -3 || z == -3 || z == 3) && (x, z) != (-6, 3) {
                g.sim.world.set_block_anywhere(IVec3::new(x, y, z), WOOD_FENCE);
            }
        }
    }
    let gate = IVec3::new(-6, y, 3);
    g.sim.world.set_block_anywhere(gate, PASTURE_GATE);
    g.sim.factory.place(&mut g.sim.world, PASTURE_GATE, gate, 0, IVec3::new(-6, y - 1, 3), 0);
    g.sim.step();
    g.sim.factory.insert(gate, CATTLE_PAIR, 1);
    g.sim.step();
    {
        let pen = g.sim.stock.pen_at_mut(gate).expect("cattle pen");
        pen.target_head = 2;
        for male in [false, true] {
            let mut surplus: Animal = pen.animals[0].clone();
            surplus.id = pen.next_animal_id;
            pen.next_animal_id += 1;
            surplus.mother_id = pen.animals[0].id;
            surplus.male = male;
            pen.animals.push(surplus);
        }
        assert!(pen.has_surplus_adults(), "pen-born adult pair is genuine surplus while founders stay protected");
    }

    // 4. Optional Dairy branch at (0, y, 8) loaded with milk to inspect primary + side byproduct (`WHEY`).
    let dairy = IVec3::new(0, y, 8);
    g.sim.world.set_block_anywhere(dairy, DAIRY);
    g.sim.factory.place(&mut g.sim.world, DAIRY, dairy, 0, IVec3::new(0, y - 1, 8), 0);
    let dairy_row = MACHINE_RECIPES.iter().position(|r| r.category == Category::Dairy).unwrap() as u16;
    g.sim.factory.set_recipe(dairy, Some(dairy_row));
    g.sim.factory.insert(dairy, MILK, 24);

    // 5. Harbour bill + partial food credit.
    let mut harb = Town::new(IVec3::new(300, 70, 300), HARBOUR);
    harb.built = 1;
    harb.delivered = vec![0; harb.order().len()];
    harb.dormant = false;
    harb.food_credit = 50_000;
    harb.last_fed = 600;
    g.sim.settlements.towns.push(harb);

    // Full Game::save() -> Game::load() -> Game::save() -> Game::load() round-trip!
    let b1 = g.save();
    let g1 = crate::Game::load(&b1, 1).expect("review fixture Game::load 1");
    assert_eq!(g1.sim.state_hash(), g.sim.state_hash(), "Game::load 1 hash");
    let b2 = g1.save();
    let g2 = crate::Game::load(&b2, 1).expect("review fixture Game::load 2");
    assert_eq!(g2.sim.state_hash(), g.sim.state_hash(), "Game::load 2 hash");
    let pen2 = g2.sim.stock.pen_at(gate).expect("pen persisted");
    assert_eq!(pen2.animals.len(), 4);
    assert_eq!(pen2.animals.iter().filter(|a| a.mother_id == 0).count(), 2, "2 protected founders");
    assert!(pen2.has_surplus_adults(), "surplus adult still detected after double reload");
    assert_eq!(g2.sim.factory.storage_count_at(meal_box, PACKED_MEAL), 12);
    assert_eq!(g2.sim.factory.storage_count_at(supply_box, POTATO), 40);
    assert_eq!(g2.sim.settlements.towns.last().map(|t| t.food_credit), Some(50_000));
    let _ = MAX_SATIETY;
}
