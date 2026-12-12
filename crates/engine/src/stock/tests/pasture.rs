//! Per-block pasture: grazing wears down the blocks a herd actually feeds on, a grazer on bare grass walks to lush
//! grass nearby, and older saves (one cover value per pen) load with it spread over the pen.

use crate::bytes::{ByteReader, ByteWriter};
use crate::daytime::DAY_TICKS;
use crate::stock::pen::{STARVING, WELL_FED};
use crate::stock::{AnimalAction, Pen, Stock, MAX_COVER_KG_HA, MIN_GRAZE_COVER};

use super::bouts::cattle_pen;

/// Cover on every grass block of `pen`, in block order.
fn grass_blocks(pen: &Pen) -> Vec<u16> {
    pen.cover.iter().copied().filter(|c| *c > 0).collect()
}

#[test]
fn grazing_leaves_patches_where_the_herd_fed() {
    let (sim, mut pen) = cattle_pen(3);
    assert_eq!(grass_blocks(&pen).len(), 49);
    for tick in DAY_TICKS + 1..DAY_TICKS + DAY_TICKS / 2 {
        pen.step(&sim.world, &sim.atmosphere, tick, true);
    }
    let blocks = grass_blocks(&pen);
    let (lo, hi) = (*blocks.iter().min().unwrap(), *blocks.iter().max().unwrap());
    let grazed = blocks.iter().filter(|c| **c < 3000).count();
    // Half a day of six cows: some blocks are bitten well down, others barely touched.
    assert!(hi - lo >= 800 && (3..49).contains(&grazed), "lo {lo} hi {hi} grazed {grazed} of 49");
    assert!(lo >= MIN_GRAZE_COVER && hi <= MAX_COVER_KG_HA);
    let mean = blocks.iter().map(|c| u32::from(*c)).sum::<u32>() / 49;
    assert_eq!(u32::from(pen.cover_kg_ha), mean);
}

#[test]
fn condition_stays_green_in_a_grazed_pen_and_falls_when_the_herd_starves() {
    let (sim, mut pen) = cattle_pen(1);
    let (mut lowest, mut hungriest) = (100, 0);
    for tick in DAY_TICKS + 1..DAY_TICKS * 2 {
        pen.step(&sim.world, &sim.atmosphere, tick, true);
        lowest = lowest.min(pen.card().pct.unwrap());
        hungriest = hungriest.max(pen.animals.iter().map(|a| a.hunger).max().unwrap());
    }
    assert!(hungriest > 400, "the herd did get hungry between meals ({hungriest})");
    assert!(lowest >= crate::food::card::GOOD, "a herd with grass never warns: {lowest}%");
    for (hunger, pct) in [(WELL_FED, 100), (750, 50), (STARVING, 0), (1000, 0)] {
        pen.animals.iter_mut().for_each(|a| a.hunger = hunger);
        assert_eq!(pen.card().pct, Some(pct), "hunger {hunger}");
    }
}

#[test]
fn a_hungry_grazer_on_bare_grass_walks_to_lush_grass_and_eats_it() {
    let (sim, mut pen) = cattle_pen(1);
    pen.trough_dm_tenths = 0;
    // All grass is grazed to its floor except a 2×2 patch a few blocks from the middle.
    let (x0, z0, w) = (pen.min_x, pen.min_z, i32::from(pen.width));
    let patch = [(-3, 1), (-2, 1), (-3, 2), (-2, 2)];
    for (i, c) in pen.cover.iter_mut().enumerate() {
        let (x, z) = (x0 + i as i32 % w, z0 + i as i32 / w);
        if *c > 0 {
            *c = if patch.contains(&(x, z)) { MAX_COVER_KG_HA } else { MIN_GRAZE_COVER };
        }
    }
    for (i, a) in pen.animals.iter_mut().enumerate() {
        (a.x_mm, a.z_mm, a.yaw_mrad) = (1500 * i as i32, 0, 0);
        (a.hunger, a.tiredness, a.action) = (800, 0, AnimalAction::Idle);
    }
    let patch_cover = |p: &Pen| patch.iter().map(|&(x, z)| u32::from(p.grass().at(x, z))).sum::<u32>();
    let full = patch_cover(&pen);
    for tick in DAY_TICKS / 2..DAY_TICKS / 2 + 3600 {
        pen.step(&sim.world, &sim.atmosphere, tick, true);
    }
    assert!(patch_cover(&pen) + 50 <= full, "the patch was grazed: {} of {full}", patch_cover(&pen));
    let rest = grass_blocks(&pen).iter().filter(|c| **c > MIN_GRAZE_COVER).count();
    assert_eq!(rest, 4, "only the lush patch was above the floor, so only it was eaten");
}

/// The stock of the bouts test's 7×7 pasture, saved at version 111 (before grass per block) with a pair of cows
/// ten seconds in and the pen's cover set to 2900 kg/ha.
const V111_STOCK: &[u8] = include_bytes!("v111_stock.bin");

#[test]
fn a_version_111_pen_spreads_its_cover_over_every_block_and_saves_per_block() {
    let mut r = ByteReader::new(V111_STOCK);
    r.version = 111;
    let stock = Stock::read_state(&mut r).expect("v111 stock loads");
    assert!(r.is_done());
    let pen = &stock.pens[0];
    assert_eq!((pen.animals.len(), pen.cover_kg_ha, pen.cover.len()), (2, 2900, 49));
    assert!(pen.cover.iter().all(|c| *c == 2900));

    let mut w = ByteWriter::default();
    stock.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    r.version = crate::save::SAVE_VERSION;
    let back = Stock::read_state(&mut r).expect("loads");
    assert!(r.is_done());
    assert_eq!((&back.pens[0].cover, &back.pens[0].animals), (&pen.cover, &pen.animals));
}
