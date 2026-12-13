//! The feed trough: a herd living on it alone eats its species' daily ration (`SpeciesSpec::feed_tenths_day`), so a
//! chicken pecks grams where a cow eats a bale, and one feed item goes into the trough only as far as it has room.

use crate::block::{AIR, GRASS, PASTURE_GATE, WOOD_FENCE};
use crate::daytime::DAY_TICKS;
use crate::item::{CATTLE_CRATE, CHICKEN_CRATE, PIG_CRATE, SHEEP_CRATE, WHEAT};
use crate::math::IVec3;
use crate::sim::Sim;
use crate::stock::pen::TROUGH_CAP;
use crate::stock::{feed_value_tenths, Pen, Species, MIN_GRAZE_COVER};

/// The bouts test's 7×7 fenced pasture stocked with one adult pair of `crate_item`, its grass grazed to the floor
/// so the pair lives on the trough.
fn trough_pen(crate_item: crate::item::ItemId) -> (Sim, Pen) {
    let mut sim = Sim::new(77, 1);
    let y = 80;
    for z in -5..=5 {
        for x in -5..=5 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..=3 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
            let edge = x.abs() == 4 || z.abs() == 4;
            if edge && x.abs() <= 4 && z.abs() <= 4 && (x, z) != (0, 4) {
                sim.world.set_block_anywhere(IVec3::new(x, y, z), WOOD_FENCE);
            }
        }
    }
    let gate = IVec3::new(0, y, 4);
    sim.world.set_block_anywhere(gate, PASTURE_GATE);
    sim.factory.place(&mut sim.world, PASTURE_GATE, gate, 0, IVec3::new(0, y - 1, 4), 0);
    sim.step();
    sim.factory.insert(gate, crate_item, 1);
    for _ in 0..5 {
        sim.step();
    }
    let mut pen = sim.stock.pen_at(gate).expect("pen").clone();
    pen.target_head = 2;
    for a in &mut pen.animals {
        a.repro_cooldown = u32::MAX;
        a.age_ticks = u64::from(a.species.spec().mature_days) * DAY_TICKS;
    }
    pen.trough_dm_tenths = 20_000;
    (sim, pen)
}

/// Trough feed (tenths of kg) one head eats per game day, measured over `days` days from day 1.
fn eaten_per_head_day(sim: &Sim, mut pen: Pen, days: u64) -> u64 {
    let heads = pen.animals.len() as u64;
    let mut eaten = 0u64;
    for tick in DAY_TICKS..DAY_TICKS * (1 + days) {
        // Keep it from running dry and the grass grazed out (it regrows each morning), so the measure is what they eat.
        pen.trough_dm_tenths = pen.trough_dm_tenths.max(10_000);
        for c in pen.cover.iter_mut().filter(|c| **c > 0) {
            *c = (*c).min(MIN_GRAZE_COVER - 1);
        }
        let start = pen.trough_dm_tenths;
        pen.step(&sim.world, &sim.atmosphere, tick, true);
        eaten += u64::from(start - pen.trough_dm_tenths);
    }
    eaten / heads / days
}

#[test]
fn each_species_eats_its_own_daily_ration_from_the_trough() {
    for (sp, crate_item) in [
        (Species::Cattle, CATTLE_CRATE),
        (Species::Sheep, SHEEP_CRATE),
        (Species::Pig, PIG_CRATE),
        (Species::Chicken, CHICKEN_CRATE),
    ] {
        let (sim, pen) = trough_pen(crate_item);
        let ration = u64::from(sp.spec().feed_tenths_day);
        let eaten = eaten_per_head_day(&sim, pen, 2);
        eprintln!("{sp:?}: eats {eaten} tenths a day, ration {ration}");
        assert!(eaten * 100 >= ration * 85 && eaten * 100 <= ration * 120, "{sp:?}: ate {eaten}, ration {ration}");
    }
}

#[test]
fn a_feed_item_goes_in_only_when_the_trough_has_room_for_all_of_it() {
    let (_, mut pen) = trough_pen(CATTLE_CRATE);
    let wheat = feed_value_tenths(WHEAT);
    // Room for one wheat and most of a second: the first goes in, the second waits in the gate.
    pen.trough_dm_tenths = TROUGH_CAP - 2 * u32::from(wheat) + 1;
    assert!(pen.add_feed(wheat));
    assert!(!pen.add_feed(wheat), "a wheat that would not fit is not swallowed");
    assert_eq!(pen.trough_dm_tenths, TROUGH_CAP - u32::from(wheat) + 1);
}
