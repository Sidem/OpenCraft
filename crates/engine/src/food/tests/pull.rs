//! How hard food pulls on a farm: town appetite against what one field, one pen and one fishing ground give, all in
//! kcal per game day, read from the engine's own tables. A report, not a check: `cargo test -q pull_report --
//! --ignored --nocapture`.

use crate::block::{AIR, GRASS, PASTURE_GATE, WOOD_FENCE};
use crate::daytime::{DAY_TICKS, YEAR_DAYS};
use crate::farm::crops::{CropId, CELL_M2, ITEM_KG};
use crate::farm::thermal::schedule_crop;
use crate::fish::Fisheries;
use crate::item::{ItemId, OILY_FISH, WHITE_FISH};
use crate::math::IVec3;
use crate::recipes::MACHINE_RECIPES;
use crate::settlements::{food_need, upkeep};
use crate::sim::Sim;
use crate::stock::Species;
use crate::weather::Climate;
use crate::worldgen::{WorldGen, SEA_LEVEL};

use super::super::{kcal, SORTING};

/// Real energy of grains the Mill takes (USDA, kcal per kg): wheat and soybeans are not foods a town eats whole.
const WHEAT_KCAL_KG: u64 = 3390;
const SOY_KCAL_KG: u64 = 4460;
/// A Farm Depot's field: 16 by 16 cells (`factory/process/farm_depot::FIELD_SPAN`).
const FIELD_CELLS: u64 = 16 * 16;
/// Unfertilised soil gives about a sixth of the crop's best (`D-050`, Broadbalk).
const FLOOR_DIV: u64 = 6;
/// What a person eats in a day.
const PERSON_KCAL_DAY: u64 = 2500;

/// Days of a year a pen is measured over: the second half, when a starter pair has bred up.
const PEN_FROM: u64 = 18;
const PEN_TO: u64 = 36;
const PEN_DAYS: u64 = PEN_TO - PEN_FROM;

/// What a pen gave over the measured days.
struct PenDays {
    product: ItemId,
    products: u64,
    crates: u64,
    feed_tenths: u64,
}

/// A 7x7 fenced grass pen from one starter crate of `sp` with the default herd size, its trough kept full, run for
/// a year: what it gave from `PEN_FROM` on.
fn pen_days(sp: Species) -> PenDays {
    let mut sim = Sim::new(77, 1);
    let y = 80;
    for z in -5..=5 {
        for x in -5..=5 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..=3 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
            if (x.abs() == 4 || z.abs() == 4) && x.abs() <= 4 && z.abs() <= 4 && (x, z) != (0, 4) {
                sim.world.set_block_anywhere(IVec3::new(x, y, z), WOOD_FENCE);
            }
        }
    }
    let gate = IVec3::new(0, y, 4);
    sim.world.set_block_anywhere(gate, PASTURE_GATE);
    sim.factory.place(&mut sim.world, PASTURE_GATE, gate, 0, IVec3::new(0, y - 1, 4), 0);
    sim.step();
    sim.factory.insert(gate, sp.spec().crate_item, 1);
    for _ in 0..5 {
        sim.step();
    }
    let mut pen = sim.stock.pen_at(gate).expect("pen").clone();
    let mut out = PenDays { product: sp.spec().product_item, products: 0, crates: 0, feed_tenths: 0 };
    for tick in DAY_TICKS..DAY_TICKS * PEN_TO {
        pen.trough_dm_tenths = pen.trough_dm_tenths.max(10_000);
        let before = pen.trough_dm_tenths;
        let o = pen.step(&sim.world, &sim.atmosphere, tick, true);
        if tick >= DAY_TICKS * PEN_FROM {
            out.products += u64::from(o.main_count);
            out.crates += u64::from(o.crate_count);
            out.feed_tenths += u64::from(before - pen.trough_dm_tenths);
        }
    }
    out
}

/// Food energy per macro that `n` of `item` give once their source's processor has split them (a food machine
/// recipe that takes it), or as they are if they are food already.
fn processed(item: ItemId, n: u64) -> [u64; 3] {
    let row =
        MACHINE_RECIPES.iter().find(|r| SORTING.contains(&r.category) && r.inputs.first().is_some_and(|i| i.0 == item));
    let Some(r) = row else { return kcal(item).map(|k| k * n) };
    let per = u64::from(r.inputs[0].1);
    let mut k = [0u64; 3];
    for &(o, c) in r.outputs {
        for (m, e) in kcal(o).iter().enumerate() {
            k[m] += e * u64::from(c) * n / per;
        }
    }
    k
}
fn total(k: [u64; 3]) -> u64 {
    k.iter().sum()
}

/// Harvests a field of `crop` sown again the day it ripens gives in a temperate year.
fn harvests_a_year(crop: CropId) -> u64 {
    let climate = Climate::of(0, 0);
    let (mut tick, mut n) = (0u64, 0u64);
    let end = YEAR_DAYS * DAY_TICKS * 4;
    while tick < end {
        let s = schedule_crop(climate, SEA_LEVEL, tick, crop, 1000, 0);
        if !s.can_ripen() || s.ripe_tick >= end {
            break;
        }
        n += 1;
        tick = s.ripe_tick + 1;
    }
    n / 4
}

#[test]
#[ignore]
fn pull_report() {
    let minutes_a_day = DAY_TICKS / crate::settlements::MINUTE;
    println!("A game day is {minutes_a_day} minutes; a year {YEAR_DAYS} days.\n");
    let pct = crate::settlements::FOOD_PCT;
    println!("TOWNS (kcal a game day a town eats when fed in full; its goods then {pct}% fewer)");
    let names = ["harbour", "river", "highland", "forge"];
    for (kind, name) in names.iter().enumerate() {
        for built in 1..=5u8 {
            let need = total(food_need(kind as u8, built, |_| true)) * minutes_a_day;
            let goods: u32 = upkeep(kind as u8, built, |_| true).iter().map(|l| l.1).sum();
            println!("  {name:9} stage {built}: eats {need:>11}  goods {goods:>5} items/min");
        }
    }

    println!("\nONE FARM DEPOT FIELD ({FIELD_CELLS} cells of {CELL_M2} m2), temperate");
    for (crop, kcal_kg) in [
        (CropId::Wheat, WHEAT_KCAL_KG),
        (CropId::Potatoes, total(kcal(crate::item::POTATO)) / ITEM_KG),
        (CropId::Soybeans, SOY_KCAL_KG),
    ] {
        let spec = crop.spec();
        let n = harvests_a_year(crop);
        let kg_best = u64::from(spec.ymax_kg_ha) * CELL_M2 * FIELD_CELLS / 10_000;
        let day = |kg: u64| kg * kcal_kg * n / YEAR_DAYS;
        println!(
            "  {:9} {n} harvest(s)/yr, {:>6} items best: {:>11} kcal/day best, {:>10} unfertilised",
            spec.name,
            kg_best / ITEM_KG,
            day(kg_best),
            day(kg_best / FLOOR_DIV)
        );
    }

    // A stage-5 harbour city's protein (the most protein-hungry kind), which pens and platforms are measured against.
    let protein_need = food_need(0, 5, |_| true)[2] * minutes_a_day;
    println!("\nPROTEIN a stage-5 harbour city needs a day: {protein_need} kcal");
    println!(
        "\nONE PEN from a starter crate, default herd, trough kept full, days {PEN_FROM}..{PEN_TO} (after processing)"
    );
    for sp in Species::ALL {
        let p = pen_days(sp);
        let k = processed(p.product, p.products).map(|m| m / PEN_DAYS);
        let c = processed(sp.spec().crate_item, p.crates).map(|m| m / PEN_DAYS);
        let protein = k[2] + c[2];
        println!(
            "  {:8} {:>5} products, {:>3} crates, {:>4} feed items a day: {:>9} kcal/day, protein {:>8}; pens for the city's protein: {}",
            sp.spec().name,
            p.products / PEN_DAYS,
            p.crates / PEN_DAYS,
            p.feed_tenths / PEN_DAYS / 100,
            total(k) + total(c),
            protein,
            if protein == 0 { "-".to_string() } else { protein_need.div_ceil(protein).to_string() }
        );
    }
    println!("\nFISHING GROUNDS near spawn, seed 1337 (MSY; one platform takes a quarter)");
    let gen = WorldGen::new(1337);
    let f = Fisheries::default();
    let mut shown = 0;
    'grounds: for cz in -3..=3 {
        for cx in -3..=3 {
            if let Some(g) = f.ground(&gen, (cx, cz)) {
                let item = if g.kind == crate::fish::OILY { OILY_FISH } else { WHITE_FISH };
                let per_kg = total(kcal(item)) / crate::food::food(item).map_or(1, |f| f.kg);
                let day = g.msy_kg_year() * per_kg / YEAR_DAYS;
                let protein =
                    processed(item, g.msy_kg_year() / 4 / YEAR_DAYS / crate::food::food(item).map_or(1, |f| f.kg))[2];
                println!(
                    "  ground {:?}: {:>11} kcal/day at MSY, {:>10} a platform, protein {:>8}: platforms for the city: {}",
                    g.id,
                    day,
                    day / 4,
                    protein,
                    protein_need.div_ceil(protein.max(1))
                );
                shown += 1;
                if shown == 4 {
                    break 'grounds;
                }
            }
        }
    }

    println!("\nONE PERSON: {PERSON_KCAL_DAY} kcal a day");
}
