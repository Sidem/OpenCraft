//! Behaviour bouts: a herd's day measured headlessly (how long grazing and lying bouts last, what share of the day
//! each takes) and the daily balance they drive (pasture eaten, dung, milk), so behaviour changes keep the farm's
//! numbers.

use crate::block::{AIR, GRASS, PASTURE_GATE, WOOD_FENCE};
use crate::daytime::{sunlight, DAY_TICKS};
use crate::item::{CATTLE_CRATE, WHEAT};
use crate::math::IVec3;
use crate::sim::Sim;
use crate::stock::{AnimalAction, Pen};

/// A 7×7 fenced grass pasture (the pen test's) stocked with `pairs` breeding pairs of adult cattle.
pub(super) fn cattle_pen(pairs: u32) -> (Sim, Pen) {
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
    sim.factory.insert(gate, CATTLE_CRATE, pairs);
    sim.factory.insert(gate, WHEAT, 20);
    for _ in 0..5 {
        sim.step();
    }
    let mut pen = sim.stock.pen_at(gate).expect("pen").clone();
    // Keep the measured herd constant across the faster breeding and crating cycles.
    pen.target_head = (pairs * 2) as u8;
    for a in &mut pen.animals {
        a.repro_cooldown = u32::MAX;
    }
    assert_eq!(pen.animals.len() as u32, pairs * 2);
    (sim, pen)
}

/// What a herd did over some days.
#[derive(Debug, Default)]
struct Day {
    /// Share of animal-time spent grazing and lying (permille).
    graze_permille: u64,
    rest_permille: u64,
    /// Mean grazing and lying bout (seconds of real time).
    graze_bout_s: u64,
    rest_bout_s: u64,
    /// Lying share at night vs in full daylight (permille).
    rest_night_permille: u64,
    rest_noon_permille: u64,
    /// Per game day: pasture eaten (kg/ha), dung fertility added to the pasture, milk and manure.
    eaten_kg_ha: u64,
    dung: u64,
    milk: u64,
    manure: u64,
}

/// Runs `pen` for `days` game days from day 1 and measures it.
fn measure(sim: &Sim, mut pen: Pen, days: u64) -> Day {
    let n = pen.animals.len();
    let (mut graze, mut rest, mut graze_bouts, mut rest_bouts) = (0u64, 0u64, 0u64, 0u64);
    let (mut night, mut night_rest, mut noon, mut noon_rest) = (0u64, 0u64, 0u64, 0u64);
    let (mut eaten, mut dung, mut milk, mut manure) = (0u64, 0u64, 0u64, 0u64);
    let mut last: Vec<AnimalAction> = pen.animals.iter().map(|a| a.action).collect();
    let start = DAY_TICKS;
    for tick in start..start + days * DAY_TICKS {
        let (cover, fert) = (pen.cover_kg_ha, pen.dung_fertility);
        let out = pen.step(&sim.world, &sim.atmosphere, tick, true);
        milk += u64::from(out.main_count);
        manure += u64::from(out.manure_count);
        if tick % DAY_TICKS != 0 {
            eaten += u64::from(cover.saturating_sub(pen.cover_kg_ha));
            dung += u64::from(pen.dung_fertility.saturating_sub(fert));
        }
        let sun = sunlight(tick);
        let (is_night, is_noon) = (sun < 250, sun > 900);
        for (i, a) in pen.animals.iter().take(n).enumerate() {
            let (g, r) = (a.action == AnimalAction::Graze, a.action == AnimalAction::Rest);
            graze += u64::from(g);
            rest += u64::from(r);
            graze_bouts += u64::from(g && last[i] != AnimalAction::Graze);
            rest_bouts += u64::from(r && last[i] != AnimalAction::Rest);
            if is_night {
                night += 1;
                night_rest += u64::from(r);
            }
            if is_noon {
                noon += 1;
                noon_rest += u64::from(r);
            }
            last[i] = a.action;
        }
    }
    let total = days * DAY_TICKS * n as u64;
    Day {
        graze_permille: graze * 1000 / total,
        rest_permille: rest * 1000 / total,
        graze_bout_s: graze / graze_bouts.max(1) / 60,
        rest_bout_s: rest / rest_bouts.max(1) / 60,
        rest_night_permille: night_rest * 1000 / night.max(1),
        rest_noon_permille: noon_rest * 1000 / noon.max(1),
        eaten_kg_ha: eaten / days,
        dung: dung / days,
        milk: milk / days,
        manure: manure / days,
    }
}

#[test]
fn cattle_graze_and_lie_down_in_long_bouts_mostly_at_night() {
    let (sim, pen) = cattle_pen(1);
    // Noon is short: over 3 days the pair's share of it lying down is still noisy (373, then 349, 329 and 314 permille
    // over 6, 12 and 24).
    let day = measure(&sim, pen, 6);
    // A game hour is 50 s: grazing bouts of about an hour, lying bouts of one to two, a third of the day grazing
    // and about half lying, nearly all night lying and much less at noon.
    assert!(day.graze_bout_s >= 30 && day.rest_bout_s >= 60, "{day:?}");
    assert!((200..=400).contains(&day.graze_permille), "{day:?}");
    assert!((350..=600).contains(&day.rest_permille), "{day:?}");
    assert!(day.rest_night_permille >= 650 && day.rest_noon_permille * 2 <= day.rest_night_permille, "{day:?}");
}

#[test]
fn bouts_keep_the_daily_pasture_milk_and_dung_balance() {
    // Measured on the pre-bout behaviour (6b03eb2): one pair ate 514 kg/ha a day off this 49-block pen and three pairs
    // gave 3 milk, 3 manure and 284 dung fertility a day. That code took at least 1 kg/ha off every block per full
    // bite; a bite now takes the calibrated 18 kg/ha off the one block grazed, so the pen mean falls 18/49 as fast
    // (189), and three pairs eat three times that before the grass reaches its floor.
    let (sim, pen) = cattle_pen(1);
    let pair = measure(&sim, pen, 3);
    assert!((170..=210).contains(&pair.eaten_kg_ha), "{pair:?}");
    let (sim, pen) = cattle_pen(3);
    let herd = measure(&sim, pen, 3);
    assert!(herd.eaten_kg_ha * 10 >= pair.eaten_kg_ha * 27, "{herd:?}");
    assert!(herd.milk >= 3 && herd.manure >= 3 && herd.dung >= 250, "{herd:?}");
}
