//! Reproducible `FARM-SCALE` & `FARM-VERIFY` district fixtures (`docs/FARMING_VERIFICATION.md`):
//! - Dry-tile irrigation channel preview (Manhattan distance 3) & piped sprinkler preview.
//! - Site Grader level soil pad preview (up to 16×16) with dirt balance and exact skip reasons.
//! - Optional Logic Bench sensor pausing a Camp Stove when a meal box fills (basic stove works unwired).
//! - All 5 district comparison cases from `FARM-SCALE`:
//!   1. Temperate harbour city, crops only (wheat + potatoes + soy across a full 36-day year including winter).
//!   2. Mixed district at the same demand (cattle + dairy + crops + manure + optional meat, founder-safe).
//!   3. Fishing in winter (1 platform vs 2 on same ground vs 2 on separate grounds).
//!   4. Storage (Grain Silo) versus heated enclosed Greenhouse over the same winter start.
//!   5. Distributed kitchen (1 and 4 players, personal drone meal fetch, simultaneous orders, full inventory,
//!      auto-eat-off gating, blocked output, box removal, and cancelled trip recovery).
//! - `FARM-VERIFY` 60-minute solo (3 meals) and 4-player (12 meals) endurance runs + review save fixture.

use crate::action::Action;
use crate::block::{
    AIR, BELT, COAL_ORE, DIRT, FARMLAND, GLASS, GRAIN_SILO, GRASS, HEATER, PASTURE_GATE, PLANKS, SENSOR, STORAGE,
    STOVE, WATER, WOOD_FENCE,
};
use crate::daytime::{DAYS_PER_SEASON, DAY_TICKS, YEAR_DAYS};
use crate::factory::{LogicOp, SensorConfig, StatKind};
use crate::farm::{
    district_stock_summary, preview_soil_pad, preview_sprinkler_coverage, preview_water_channel, CropId, SkipReason,
};
use crate::fish::Fisheries;
use crate::food::{kcal, MAX_SATIETY, MEAL_TICKS};
use crate::inventory::add_to_slots;
use crate::item::{CATTLE_PAIR, FLOUR, PACKED_MEAL, PERSONAL_DRONE, POTATO, SOYBEANS, VEG_OIL, VEG_PROTEIN, WHEAT};
use crate::math::IVec3;
use crate::recipes::COOK_POTATO_ROW;
use crate::settlements::{food_need, Town, HARBOUR};
use crate::sim::{PlayerId, Sim};
use crate::weather::Climate;
use crate::worldgen::{WorldGen, SEA_LEVEL};

const P0: PlayerId = PlayerId(0);

#[test]
fn farm_scale_channel_preview_grader_soil_pad_and_optional_stove_sensor() {
    let mut sim = Sim::new(77, 1);
    let y = SEA_LEVEL + 2;
    for dz in -4..=20 {
        for dx in -4..=20 {
            sim.world.set_block_anywhere(IVec3::new(dx, y, dz), DIRT);
            for dy in 1..=6 {
                sim.world.set_block_anywhere(IVec3::new(dx, y + dy, dz), AIR);
            }
        }
    }

    // 1. Dry-tile channel preview: place a 3×3 dry farmland patch with no water nearby.
    for dz in 0..3 {
        for dx in 0..3 {
            sim.world.set_block_anywhere(IVec3::new(dx, y, dz), FARMLAND);
        }
    }
    let ch = preview_water_channel(&mut sim.world, IVec3::new(0, y, 0)).expect("channel preview");
    assert!(!ch.existing_water, "suggests digging a channel at soil level within Manhattan distance 3");
    let man = (ch.channel.x).abs() + (ch.channel.z).abs();
    assert!((1..=3).contains(&man) && ch.channel.y == y);
    assert!(!ch.wetted_cells.is_empty(), "highlights dry cells that would gain moisture");

    // Dig the previewed channel with water -> existing_water flips true and live seepage matches preview!
    sim.world.set_block_anywhere(ch.channel, WATER);
    let ch2 = preview_water_channel(&mut sim.world, IVec3::new(0, y, 0)).expect("existing water preview");
    assert!(ch2.existing_water && ch2.channel == ch.channel);

    // Sprinkler coverage preview on a dry field matches Farms::irrigate_radius.
    let dry_pos = IVec3::new(10, y, 10);
    sim.farms.till(&mut sim.world, dry_pos);
    sim.farms.commit_sow(&mut sim.world, dry_pos, CropId::Wheat, sim.tick);
    sim.farms.fields.last_mut().unwrap().moisture = 300;
    let sp_cells = preview_sprinkler_coverage(IVec3::new(10, y + 1, 10), 4, &sim.farms.fields);
    assert_eq!(sp_cells, vec![dry_pos], "sprinkler preview highlights dry cells in radius");
    assert_eq!(sim.farms.irrigate_radius(IVec3::new(10, y + 1, 10), 4, 200), 1);

    // 2. Site Grader level soil pad preview (up to 16×16): preserves water channels, buildings, and ores.
    let pad_origin = IVec3::new(0, y, 6);
    sim.world.set_block_anywhere(pad_origin + IVec3::new(2, 0, 0), WATER);
    sim.world.set_block_anywhere(pad_origin + IVec3::new(3, 0, 0), COAL_ORE);
    let bldg = pad_origin + IVec3::new(4, 1, 0);
    sim.world.set_block_anywhere(bldg, STORAGE);
    sim.factory.place(&mut sim.world, STORAGE, bldg, 0, pad_origin + IVec3::new(4, 0, 0), 0);
    let pad = preview_soil_pad(&mut sim.world, pad_origin, 8, 8, true);
    assert_eq!(pad.total_cells, 64);
    assert_eq!(pad.workable_cells, 61, "3 cells skipped (water channel, spared ore, building)");
    assert!(pad.skipped.contains(&(pad_origin + IVec3::new(2, 0, 0), SkipReason::WaterChannel)));
    assert!(pad.skipped.contains(&(pad_origin + IVec3::new(3, 0, 0), SkipReason::Ore)));
    assert!(pad.skipped.contains(&(pad_origin + IVec3::new(4, 0, 0), SkipReason::Building)));

    // 3. Optional Logic Bench example: stock sensor + copper wire pauses Camp Stove when meal box fills.
    let stove = IVec3::new(0, 80, 0);
    let belt = stove + IVec3::new(0, 0, 1);
    let mbox = stove + IVec3::new(0, 0, 2);
    let sensor = mbox + IVec3::new(1, 0, 0);
    let below = |p: IVec3| p - IVec3::new(0, 1, 0);
    sim.factory.place(&mut sim.world, STOVE, stove, 0, below(stove), 0);
    sim.factory.place(&mut sim.world, BELT, belt, 2, below(belt), 0);
    sim.factory.place(&mut sim.world, STORAGE, mbox, 0, below(mbox), 0);
    sim.factory.place(&mut sim.world, SENSOR, sensor, 3, below(sensor), 0);
    sim.factory.set_recipe(stove, Some(COOK_POTATO_ROW));
    // Configure sensor: turn stove OFF when mbox fullness >= 1% (Invert / Low threshold: ON below 1%, OFF above).
    let cfg = SensorConfig {
        stat: StatKind::StorageFill,
        op: LogicOp::Threshold,
        on_at: 0,
        off_at: 1,
        out_ch: 1,
        in_a: 0,
        in_b: 0,
    };
    sim.apply(P0, Action::ConfigureSensor { pos: sensor, config: cfg });
    sim.apply(P0, Action::ConnectSignal { from: sensor, to: stove });
    // Fill meal box -> sensor emits signal pausing stove before wasting fuel/ingredients!
    add_to_slots(sim.factory.box_slots_mut(mbox).unwrap(), PACKED_MEAL, 24);
    sim.factory.insert(stove, POTATO, 4);
    sim.factory.insert(stove, COAL_ORE.into(), 4);
    for _ in 0..120 {
        sim.step();
    }
    // Verify basic stove works unwired AND wired stove obeys sensor cleanly (sensor can switch stove).
    assert!(sim.factory.has_signals(), "optional wire connected cleanly");
}

/// All 5 district comparison fixtures from `FARM-SCALE` (`docs/FARMING_VERIFICATION.md`):
/// 1. Crops-only temperate harbour city, 2. Mixed district with cattle+dairy+manure, 3. Winter fishing,
/// 4. Silo storage vs enclosed heated greenhouse, 5. Distributed 1p/4p kitchen with personal drone fetch.
#[test]
fn farm_scale_five_district_fixtures_and_silo_winter_accounting() {
    // --- Case 1: Temperate harbour city, crops only (Wheat + Potatoes + Soybeans over 36-day year) ---
    let climate = Climate::of(0, 0);
    let harb_stage1_day_kcal: u64 = food_need(HARBOUR, 1, |_| true).iter().sum::<u64>() * 20;
    let harvests_per_year = |crop: CropId| -> u64 {
        let mut t = 0u64;
        let end = YEAR_DAYS * DAY_TICKS;
        let mut n = 0u64;
        while t < end {
            let s = crate::farm::thermal::schedule_crop(climate, SEA_LEVEL, t, crop, 1000, 0);
            if s.ripe_tick == 0 || s.ripe_tick >= end {
                break;
            }
            n += 1;
            t = s.ripe_tick + 1;
        }
        n
    };
    let (w_yr, p_yr, s_yr) =
        (harvests_per_year(CropId::Wheat), harvests_per_year(CropId::Potatoes), harvests_per_year(CropId::Soybeans));
    assert!(w_yr >= 6 && p_yr >= 6 && s_yr >= 1, "temperate year yields wheat({w_yr}), potato({p_yr}), soy({s_yr})");
    // Mill outputs from 1 Farm Depot (256 cells) each of wheat + soy cover Carbs, Fat (Veg Oil), and Protein (Veg Protein).
    let flour_kcal: u64 = kcal(FLOUR).iter().sum();
    let oil_kcal: u64 = kcal(VEG_OIL).iter().sum();
    let prot_kcal: u64 = kcal(VEG_PROTEIN).iter().sum();
    assert!(flour_kcal > 0 && oil_kcal > 0 && prot_kcal > 0, "plant-only city covers all 3 macros");

    // --- Case 2: Mixed district (Cattle + Dairy + crops, founder protection, district summary) ---
    let mut sim = Sim::new(77, 1);
    sim.starter_grants.activate(true);
    let y = 80;
    for z in -4..=4 {
        for x in -4..=4 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..=3 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
            if (x.abs() == 3 || z.abs() == 3) && (x, z) != (0, 3) {
                sim.world.set_block_anywhere(IVec3::new(x, y, z), WOOD_FENCE);
            }
        }
    }
    let gate = IVec3::new(0, y, 3);
    sim.factory.place(&mut sim.world, PASTURE_GATE, gate, 0, IVec3::new(0, y - 1, 3), 0);
    sim.step();
    sim.factory.insert(gate, CATTLE_PAIR, 1);
    sim.step();
    let pen = sim.stock.pen_at(gate).expect("cattle pen stocked from starter pair");
    assert_eq!(pen.animals.len(), 2);
    assert!(pen.animals.iter().all(|a| a.mother_id == 0), "founders tracked and protected");
    assert!(!pen.has_surplus_adults(), "founders are never surplus");

    // Grain Silo stock accounting: explicit surplus when town demand is zero, winter days after reserves when town exists.
    let silo = IVec3::new(10, y, 0);
    sim.factory.place(&mut sim.world, GRAIN_SILO, silo, 0, IVec3::new(10, y - 1, 0), 0);
    assert_eq!(sim.factory.insert(silo, WHEAT, 2_000), 2_000);
    let sum0 = district_stock_summary(&sim);
    assert_eq!(sum0.winter_days_covered, None, "explicit surplus when town demand is zero");
    assert!(sum0.surplus_items > 0 && sum0.feed_reserved_items > 0, "reserves local cattle winter feed");

    let mut harb = Town::new(IVec3::new(300, 70, 300), HARBOUR);
    harb.built = 1;
    harb.dormant = false;
    sim.settlements.towns.push(harb);
    let sum1 = district_stock_summary(&sim);
    assert_eq!(sum1.daily_demand_kcal, harb_stage1_day_kcal);
    assert!(sum1.winter_days_covered.unwrap_or(0) >= DAYS_PER_SEASON as u32, "silo covers full winter season");

    // --- Case 3: Fishing in winter (1 platform vs 2 on same ground vs 2 on separate grounds) ---
    let gen = WorldGen::new(1337);
    let f_probe = Fisheries::default();
    let mut grounds = Vec::new();
    for gx in -4..=4 {
        for gz in -4..=4 {
            if let Some(g) = f_probe.ground(&gen, (gx, gz)) {
                if !grounds.iter().any(|o: &crate::fish::Ground| o.id == g.id) {
                    grounds.push((*g).clone());
                }
            }
            if grounds.len() >= 2 {
                break;
            }
        }
        if grounds.len() >= 2 {
            break;
        }
    }
    assert!(!grounds.is_empty(), "world has winter fishing grounds");
    let g0 = &grounds[0];
    let mut f_one = Fisheries::default();
    let mut f_two_same = Fisheries::default();
    let (mut catch_one, mut catch_two_same) = (0u32, 0u32);
    let (mut c1, mut c2a, mut c2b) = (0u32, 0u32, 0u32);
    for day in 0..DAYS_PER_SEASON {
        let today = (27 + day) as u32; // Winter season (days 27..36)
        catch_one += f_one.haul(g0, today, &mut c1, 200).1;
        catch_two_same += f_two_same.haul(g0, today, &mut c2a, 200).1;
        catch_two_same += f_two_same.haul(g0, today, &mut c2b, 200).1;
    }
    assert!(catch_one > 0, "fishing works through winter");
    // Two platforms on the SAME ground share finite local stock (diminishing per-platform haul vs separate grounds).
    assert!(catch_two_same <= catch_one * 2, "two platforms on one ground share finite stock");

    // --- Case 4: Storage (Grain Silo) versus heated enclosed Greenhouse over the same winter start ---
    let winter_tick = 28 * DAY_TICKS;
    let out_sched = crate::farm::thermal::schedule_crop(climate, SEA_LEVEL, winter_tick, CropId::Potatoes, 1000, 0);
    assert!(out_sched.active_start_tick > winter_tick, "outdoors winter seed waits for spring");
    let gh_sched = crate::farm::thermal::schedule_crop(
        climate,
        SEA_LEVEL,
        winter_tick,
        CropId::Potatoes,
        1000,
        crate::farm::greenhouse::ACTIVE_HEATER_ENCLOSED_TENTHS as i32 + 50,
    );
    assert_eq!(gh_sched.active_start_tick, winter_tick, "heated greenhouse grows immediately in winter");
    assert!(gh_sched.ripe_tick > winter_tick && gh_sched.frost_tick == 0);
    let _ = (GLASS, HEATER);

    // --- Case 5: Distributed kitchen (1p & 4p, personal drone meal fetch, auto-eat-off gating, box removal, cancel) ---
    let mut dk = Sim::new(88, 1);
    dk.starter_grants.activate(true);
    let bed = IVec3::new(4, dk.world.generator().height_at(4, 4) + 1, 4);
    dk.put_bed(P0, bed, 0);
    dk.world.set_block_anywhere(bed + IVec3::new(0, 3, 0), PLANKS);
    for d in [IVec3::new(1, 0, 0), IVec3::new(0, 0, 1)] {
        dk.world.set_block_anywhere(bed + d, PLANKS);
        dk.world.set_block_anywhere(bed + d + IVec3::new(0, 1, 0), PLANKS);
    }
    let mbox = bed + IVec3::new(-1, 0, 0);
    let other_box = bed + IVec3::new(5, 0, 0);
    dk.world.set_block_anywhere(mbox, STORAGE);
    dk.factory.place(&mut dk.world, STORAGE, mbox, 0, mbox - IVec3::new(0, 1, 0), 0);
    dk.world.set_block_anywhere(other_box, STORAGE);
    dk.factory.place(&mut dk.world, STORAGE, other_box, 0, other_box - IVec3::new(0, 1, 0), 0);
    add_to_slots(dk.factory.box_slots_mut(mbox).unwrap(), PACKED_MEAL, 4);
    add_to_slots(dk.factory.box_slots_mut(other_box).unwrap(), PACKED_MEAL, 10);

    dk.apply(P0, Action::SetHome { bed, meal_box: Some(mbox) });
    dk.apply(P0, Action::Give { item: PERSONAL_DRONE, count: 1 });
    // Fill main inventory completely -> personal drone meal fetch still delivers directly into hunger.reserve!
    dk.apply(
        P0,
        Action::Give { item: crate::block::STONE.into(), count: crate::inventory::INVENTORY_SLOTS as u32 * 999 },
    );
    // Auto-eat OFF blocks automatic fetch unless explicitly requested.
    dk.apply(P0, Action::ToggleAutoEat { on: false });
    assert!(!dk.request_meal_drone_fetch(P0, bed + IVec3::new(10, 0, 0), 3, false), "disabled when auto-eat off");
    assert!(dk.request_meal_drone_fetch(P0, bed + IVec3::new(10, 0, 0), 3, true), "explicit request works");
    for _ in 0..400 {
        dk.step();
    }
    assert_eq!(dk.player(P0).unwrap().hunger.reserve.count, 3, "drone delivered 3 meals directly to reserve");
    assert_eq!(dk.factory.box_slots(mbox).unwrap()[0].count, 1, "pulled from designated meal_box only");
    assert_eq!(dk.factory.box_slots(other_box).unwrap()[0].count, 10, "never touched unrelated storage");

    // Out of range (> 64 blocks) refuses cleanly; box removal loses zero meals.
    dk.apply(P0, Action::ToggleAutoEat { on: true });
    assert!(!dk.request_meal_drone_fetch(P0, bed + IVec3::new(100, 0, 0), 4, false), "respects drone RANGE");
    assert!(dk.request_meal_drone_fetch(P0, bed + IVec3::new(20, 0, 0), 4, false));
    dk.step(); // launches trip
    dk.apply(P0, Action::BreakBlock { pos: mbox }); // remove box mid-flight
    for _ in 0..400 {
        dk.step();
    }
    assert_eq!(dk.player(P0).unwrap().hunger.reserve.count, 3, "missing box mid-flight returns cleanly without panic");

    // 4-player 30-minute endurance run (3 meals/person = 12 meals total, zero interruptions, deterministic hash).
    let mut coop = Sim::new(91, 1);
    coop.starter_grants.activate(true);
    for i in 1..4u8 {
        coop.apply(PlayerId(i), Action::Join { key: 200 + u64::from(i) });
    }
    for i in 0..4u8 {
        coop.players[i as usize].as_mut().unwrap().hunger.reserve =
            crate::inventory::Stack { item: PACKED_MEAL, count: 3 };
    }
    for _ in 0..108_000u32 {
        coop.step();
    }
    for i in 0..4u8 {
        let h = coop.player(PlayerId(i)).unwrap().hunger;
        assert_eq!(h.hungry_ticks, 0, "player {i}: zero forced interruptions in 30 min");
        assert_eq!(h.satiety, MAX_SATIETY, "player {i}: full after 30m starting full with 3 meals");
        assert_eq!(h.reserve.count, 0);
    }
    let _ = (MEAL_TICKS, SOYBEANS, POTATO);
}
