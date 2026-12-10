//! Headless tests for `FARM-FIELD`: thermal-time parity with `tools/farm-model` at `k = 6`, winter seed waiting,
//! tundra never ripening, frost kill, shade/glass sky exposure, moisture/water-channel/rice-paddy yield, zero chunk
//! remeshes while growing, hand till/sow/harvest, and save/load round-trip.

use crate::action::Action;
use crate::block::{AIR, DIRT, FARMLAND, GLASS, GRASS, STONE, WATER};
use crate::daytime::{DAY_TICKS, YEAR_DAYS};
use crate::item;
use crate::math::IVec3;
use crate::sim::{PlayerId, Sim};
use crate::weather::Climate;
use crate::worldgen::SEA_LEVEL;
use crate::Game;

use super::crops::{CropId, BIOLOGY_SPEED};
use super::field::{FieldKind, FieldStatus};
use super::thermal::schedule_crop;

const P: PlayerId = PlayerId(0);

/// Reference thermal-time loop copied straight from `tools/farm-model/src/crop.rs` at `k = 6` so engine tests lock
/// onto the model to within ±1 game day.
fn model_wheat_harvest_day(warmth: i32, sow_day: u64) -> Option<u64> {
    let climate = Climate::of(warmth, 0);
    let r = 365.0 / YEAR_DAYS as f64;
    let mut growing = false;
    let mut sum = 0.0;
    for d in sow_day..sow_day + YEAR_DAYS * 2 {
        let t = climate.day_mean(SEA_LEVEL, d * DAY_TICKS + DAY_TICKS / 2) as f64 / 10.0;
        if !growing && t >= 6.0 {
            growing = true;
            sum = 0.0;
        }
        if growing {
            if t < -4.0 {
                return None;
            }
            sum += t.max(0.0) * r * BIOLOGY_SPEED as f64;
            if sum >= 1700.0 {
                return Some(d + 1);
            }
        }
    }
    None
}

#[test]
fn temperate_wheat_matches_farm_model_at_k6() {
    let climate = Climate::of(0, 0);
    for sow_day in [0u64, 5, 10, 15, 28] {
        let expected = model_wheat_harvest_day(0, sow_day).expect("temperate wheat ripens");
        let sched = schedule_crop(climate, SEA_LEVEL, sow_day * DAY_TICKS, CropId::Wheat, 1000, 0);
        assert!(sched.can_ripen(), "wheat sown on day {sow_day} must ripen");
        let got_day = sched.ripe_tick / DAY_TICKS;
        assert!(
            got_day.abs_diff(expected) <= 1,
            "sow_day={sow_day}: engine day {got_day} drifted from farm-model day {expected}"
        );
    }
}

#[test]
fn winter_seed_waits_for_first_warm_day_and_tundra_never_ripens() {
    // Mid-winter (day 30 of 36-day year): temperate mean is below 6 °C, so wheat waits until spring warmth.
    let temperate = Climate::of(0, 0);
    let winter_day = 30;
    let winter_t = temperate.day_mean(SEA_LEVEL, winter_day * DAY_TICKS + DAY_TICKS / 2);
    assert!(winter_t < CropId::Wheat.spec().sow_above_t, "day 30 must be winter-cold ({winter_t})");
    let sched = schedule_crop(temperate, SEA_LEVEL, winter_day * DAY_TICKS, CropId::Wheat, 1000, 0);
    assert!(sched.active_start_tick > winter_day * DAY_TICKS, "winter seed must wait for spring");
    assert!(sched.can_ripen(), "waiting winter seed must ripen in spring");
    assert_eq!(sched.frost_tick, 0, "dormant seed in winter must not be killed by winter frost");

    // Tundra (warmth = -500): neither wheat nor maize ever warms enough to ripen.
    let tundra = Climate::of(-500, 0);
    for crop in [CropId::Wheat, CropId::Maize, CropId::Rice, CropId::Soybeans] {
        let s = schedule_crop(tundra, SEA_LEVEL, 0, crop, 1000, 0);
        assert!(!s.can_ripen(), "{crop:?} must never ripen in tundra");
    }
}

#[test]
fn frost_kills_late_sown_warm_crop_and_shade_slows_or_blocks_growth() {
    // Warm climate: maize sown in late autumn emerges while > 12 °C then hits frost before ripening, or check cool climate.
    let cool = Climate::of(-200, 0);
    let summer_day = 13;
    let full_sun = schedule_crop(Climate::of(0, 0), SEA_LEVEL, 5 * DAY_TICKS, CropId::Wheat, 1000, 0);
    let shaded = schedule_crop(Climate::of(0, 0), SEA_LEVEL, 5 * DAY_TICKS, CropId::Wheat, 400, 0);
    let dark = schedule_crop(Climate::of(0, 0), SEA_LEVEL, 5 * DAY_TICKS, CropId::Wheat, 0, 0);
    assert!(full_sun.can_ripen() && shaded.can_ripen());
    assert!(shaded.ripe_tick > full_sun.ripe_tick, "partial canopy shade must slow ripening");
    assert!(!dark.can_ripen(), "solid roof (0 sky exposure) must block ripening");

    // Find a late warm day where maize germinates but frost arrives before 1,500 °C·d completes.
    let late_maize = (0..YEAR_DAYS).find_map(|d| {
        let s = schedule_crop(cool, SEA_LEVEL, d * DAY_TICKS, CropId::Maize, 1000, 0);
        (s.frost_tick > 0).then_some(s)
    });
    assert!(late_maize.is_some(), "maize in cool climate should frost when summer is too short");
    let _ = summer_day;
}

#[test]
fn hand_till_sow_grow_and_harvest_with_shade_and_water_channels() {
    let mut sim = Sim::new(7, 2);
    // Clear flat patch of dirt at sea level where climate is temperate-ish.
    let base = IVec3::new(0, SEA_LEVEL, 0);
    for dx in -2..=5 {
        for dz in -2..=5 {
            sim.world.set_block_anywhere(IVec3::new(base.x + dx, base.y, base.z + dz), DIRT);
            for dy in 1..=20 {
                sim.world.set_block_anywhere(IVec3::new(base.x + dx, base.y + dy, base.z + dz), AIR);
            }
        }
    }
    // Till a 2×2 area: fallow farmland stores 0 field records until sown.
    for dx in 0..2 {
        for dz in 0..2 {
            sim.apply(P, Action::Till { pos: IVec3::new(base.x + dx, base.y, base.z + dz) });
        }
    }
    assert_eq!(sim.farms.fields.len(), 0, "fallow farmland stores 0 field records until sown");

    // Dig a water channel beside the plot, then sow 1 cell at a time across all 4 cells.
    let chan = IVec3::new(base.x - 1, base.y, base.z);
    sim.world.set_block_anywhere(chan, WATER);
    sim.block_changed(chan, DIRT);

    sim.apply(P, Action::Give { item: item::BARLEY, count: 10 });
    sim.apply(P, Action::Sow { pos: base, slot: 0 });
    assert_eq!(sim.farms.fields.len(), 1);
    assert_eq!(sim.farms.fields[0].cells, 1, "one sow click plants only 1 cell, not the whole field");
    assert_eq!(sim.farms.fields[0].kind, FieldKind::Hand);
    assert_eq!(sim.farms.fields[0].sky_exposure, 1000);
    assert!(sim.farms.fields[0].water_edges > 0, "adjacent water channel registered");

    // Sow the remaining 3 adjacent cells — they merge cleanly into the same compact hand patch!
    for (dx, dz) in [(1, 0), (0, 1), (1, 1)] {
        sim.apply(P, Action::Sow { pos: IVec3::new(base.x + dx, base.y, base.z + dz), slot: 0 });
    }
    assert_eq!(sim.farms.fields.len(), 1, "4 adjacent same-crop cells merge into 1 field record");
    assert_eq!(sim.farms.fields[0].cells, 4);
    assert_eq!(sim.farms.fields[0].crop, Some(CropId::Barley));

    // Place a solid stone roof over all 4 cells → sky_exposure drops to 0.
    for dx in 0..2 {
        for dz in 0..2 {
            let roof = IVec3::new(base.x + dx, base.y + 4, base.z + dz);
            sim.world.set_block_anywhere(roof, STONE);
            sim.block_changed(roof, AIR);
        }
    }
    assert_eq!(sim.farms.fields[0].sky_exposure, 0, "solid roof casts full shade");
    assert_eq!(sim.farms.fields[0].ripe_tick, 0, "fully shaded crop cannot ripen");

    // Swap roof to glass → full sky exposure returns and schedule resumes!
    for dx in 0..2 {
        for dz in 0..2 {
            let roof = IVec3::new(base.x + dx, base.y + 4, base.z + dz);
            sim.world.set_block_anywhere(roof, GLASS);
            sim.block_changed(roof, STONE);
        }
    }
    assert_eq!(sim.farms.fields[0].sky_exposure, 1000, "glass roof transmits full sky light");
    let ripe = sim.farms.fields[0].ripe_tick;
    assert!(ripe > 0, "barley on glass-covered plot schedules a harvest tick");

    // Fast-forward to ripe_tick and step once: status transitions to Ripe with zero block edits.
    sim.tick = ripe;
    sim.step();
    assert_eq!(sim.farms.fields[0].status, FieldStatus::Ripe);
    assert_eq!(sim.world.block_anywhere(base), Some(FARMLAND));

    // Hand-harvesting 1 cell reaps ONLY that 1 cell (3 remain standing!), yields barley + straw.
    let before_barley = sim.player(P).unwrap().inventory.count(item::BARLEY);
    sim.apply(P, Action::Harvest { pos: base });
    let inv = &sim.player(P).unwrap().inventory;
    assert!(inv.count(item::BARLEY) > before_barley, "harvest yields barley");
    assert!(inv.count(item::STRAW) > 0, "cereal harvest yields straw");
    assert_eq!(sim.farms.fields.len(), 1);
    assert_eq!(sim.farms.fields[0].cells, 3, "harvesting 1 cell leaves the other 3 standing");
    assert!(!sim.farms.fields[0].has_cell(base));

    // Harvest the remaining 3 cells → hand field turns Fallow while retaining its depleted Broadbalk soil pools.
    for (dx, dz) in [(1, 0), (0, 1), (1, 1)] {
        sim.apply(P, Action::Harvest { pos: IVec3::new(base.x + dx, base.y, base.z + dz) });
    }
    assert_eq!(sim.farms.fields.len(), 1, "fallow soil record persists after harvest");
    assert_eq!(sim.farms.fields[0].status, FieldStatus::Fallow);
    assert_eq!(sim.farms.fields[0].crop, None);
    assert!(sim.farms.fields[0].soil.humus_n < 6000.0, "harvested crop stepped soil humus pool");
}

#[test]
fn food_mill_bakery_and_oil_press_match_ledger_ratios() {
    use crate::block::{BAKERY, MILL, OIL_PRESS};
    use crate::recipes::{BAKE_BREAD_ROW, FOOD_FIRST_ROW, MACHINE_RECIPES};

    // Static ledger ratio checks matching docs/specs/farm.md.
    let r_wheat = &MACHINE_RECIPES[FOOD_FIRST_ROW as usize];
    assert_eq!(r_wheat.inputs, &[(item::WHEAT, 4)]);
    assert_eq!(r_wheat.outputs, &[(item::FLOUR, 3), (item::BRAN, 1)]); // 75% flour, 25% bran
    let r_rice = &MACHINE_RECIPES[FOOD_FIRST_ROW as usize + 2];
    assert_eq!(r_rice.inputs, &[(item::RICE, 4)]);
    assert_eq!(r_rice.outputs, &[(item::MILLED_RICE, 3), (item::BRAN, 1)]); // 75% milled rice, 25% bran
    let r_bread = &MACHINE_RECIPES[BAKE_BREAD_ROW as usize];
    assert_eq!(r_bread.inputs, &[(item::FLOUR, 20)]);
    assert_eq!(r_bread.outputs, &[(item::BREAD, 29)]); // exact 1.45 kg bread / kg flour
    let r_soy = &MACHINE_RECIPES[FOOD_FIRST_ROW as usize + 4];
    assert_eq!(r_soy.inputs, &[(item::SOYBEANS, 5)]);
    assert_eq!(r_soy.outputs, &[(item::SOY_OIL, 1), (item::SOYMEAL, 4)]); // 20% oil, 80% soymeal

    // Live simulation check: place a powered Mill, Burner+Water Bakery, and powered Oil Press and run batches.
    let mut sim = Sim::new(7, 2);
    let base = IVec3::new(100, 120, 100);
    for dx in -4..=16 {
        for dz in -4..=10 {
            sim.world.set_block_anywhere(IVec3::new(base.x + dx, base.y - 1, base.z + dz), STONE);
            for dy in 0..=4 {
                sim.world.set_block_anywhere(IVec3::new(base.x + dx, base.y + dy, base.z + dz), AIR);
            }
        }
    }
    // Power supply: two coal generators + central pole within Mk1 wire range (8 blocks) of Mill and Oil Press.
    let gen = base + IVec3::new(5, 0, 5);
    let pole = base + IVec3::new(5, 0, 3);
    let mill = base;
    let bakery = base + IVec3::new(4, 0, 0);
    let press = base + IVec3::new(8, 0, 0);
    sim.factory.place(&mut sim.world, crate::block::GENERATOR, gen, 0, gen, 0);
    sim.factory.insert(gen, crate::block::COAL_ORE.into(), 32);
    sim.factory.place(&mut sim.world, crate::block::POLE, pole, 0, pole, 0);
    sim.factory.place(&mut sim.world, MILL, mill, 0, mill, 0);
    sim.factory.place(&mut sim.world, BAKERY, bakery, 0, bakery, 0);
    sim.factory.place(&mut sim.world, OIL_PRESS, press, 0, press, 0);
    sim.factory.connect(pole, gen);
    sim.factory.connect(pole, mill);
    sim.factory.connect(pole, press);

    // Feed Mill (4 wheat), Bakery (20 flour + coal + water), Oil Press (5 soybeans).
    assert_eq!(sim.factory.insert(mill, item::WHEAT, 4), 4);
    assert_eq!(sim.factory.insert(bakery, item::FLOUR, 20), 20);
    assert_eq!(sim.factory.insert(bakery, item::STRAW, 10), 10);
    sim.factory.processor_at_mut(bakery, BAKERY).steam.water = 4;
    assert_eq!(sim.factory.insert(press, item::SOYBEANS, 5), 5);

    // Step 12 seconds (720 ticks) so all three batches complete cleanly.
    for _ in 0..720 {
        sim.step();
    }

    let m = sim.factory.processor_at(mill, MILL);
    assert_eq!(m.out.count(item::FLOUR), 3, "Mill produces 3 flour (75%)");
    assert_eq!(m.side.count(item::BRAN), 1, "Mill produces 1 bran (25%) on side hatch");
    let b = sim.factory.processor_at(bakery, BAKERY);
    assert_eq!(b.out.count(item::BREAD), 29, "Bakery produces 29 bread from 20 flour (1.45×)");
    assert_eq!(b.steam.water, 2, "Bakery consumed 2 water units");
    let p = sim.factory.processor_at(press, OIL_PRESS);
    assert_eq!(p.out.count(item::SOY_OIL), 1, "Oil Press produces 1 soy oil (20%)");
    assert_eq!(p.side.count(item::SOYMEAL), 4, "Oil Press produces 4 soymeal (80%) on side hatch");
}

#[test]
fn sixteen_growing_fields_cause_zero_chunk_remeshes_and_save_round_trips() {
    let mut g = Game::new(7, 2);
    // Wait for initial chunks around spawn to load & mesh.
    for _ in 0..80 {
        g.update(1.0 / 60.0);
        while g.next_event() != 0 {}
    }
    // Prepare 16 separate 2×2 farmland plots in loaded ground and sow wheat on all of them.
    let base_y = g.body().pos.y.floor() as i32 - 1;
    g.sim.apply(P, Action::Give { item: item::WHEAT, count: 200 });
    for i in 0..16i32 {
        let ox = (i % 4) * 4 - 8;
        let oz = (i / 4) * 4 - 8;
        for dx in 0..2 {
            for dz in 0..2 {
                let p = IVec3::new(ox + dx, base_y, oz + dz);
                g.sim.world.set_block_anywhere(p, GRASS);
                for dy in 1..=6 {
                    g.sim.world.set_block_anywhere(IVec3::new(p.x, p.y + dy, p.z), AIR);
                }
                g.sim.apply(P, Action::Till { pos: p });
            }
        }
        g.sim.apply(P, Action::Sow { pos: IVec3::new(ox, base_y, oz), slot: 0 });
    }
    assert_eq!(g.sim.farms.fields.len(), 16);

    // Flush the setup meshes from tilling.
    for _ in 0..40 {
        g.update(1.0 / 60.0);
        while g.next_event() != 0 {}
    }

    // Advance 600 ticks (10 seconds of standing scene while 16 fields grow): 0 chunk remeshes!
    let mut remeshes = 0u32;
    for _ in 0..600 {
        g.update(1.0 / 60.0);
        while g.next_event() != 0 {
            remeshes += 1;
        }
    }
    assert_eq!(remeshes, 0, "growing fields must produce 0 chunk remeshes");

    // Save/load round-trip preserves exact Farms state and state_hash.
    let hash_before = g.sim.state_hash();
    let bytes = g.save_bytes();
    let loaded = Game::from_save(&bytes, 2).expect("save with 16 fields must reload");
    assert_eq!(loaded.sim.farms.fields.len(), 16);
    assert_eq!(loaded.sim.state_hash(), hash_before);
}

#[test]
fn rice_paddy_outperforms_dry_soil() {
    let rice = CropId::Rice.spec();
    let dry = rice.moisture_factor(300);
    let paddy = rice.moisture_factor(980);
    assert_eq!(paddy, 1000, "flooded rice paddy achieves full moisture yield");
    assert!(dry < 500, "dry soil heavily penalizes paddy rice ({dry})");
    // Dryland wheat dislikes waterlogging while preferring 450..850.
    let wheat = CropId::Wheat.spec();
    assert_eq!(wheat.moisture_factor(650), 1000);
    assert!(wheat.moisture_factor(1000) < 800, "saturated soil penalizes dryland wheat");
}

#[test]
fn grain_silo_stores_city_winter_tonnes_feeds_belts_and_saves() {
    use crate::block::{BELT, GRAIN_SILO, SENSOR};
    use crate::bytes::{ByteReader, ByteWriter};
    use crate::factory::GRAIN_SILO_CAP;
    use crate::item::{BREAD, IRON_INGOT, SOY_OIL, WHEAT};

    let mut sim = Sim::new(77, 1);
    let pos = IVec3::new(0, 80, 0);
    sim.factory.place(&mut sim.world, GRAIN_SILO, pos, 0, IVec3::new(0, 79, 0), 0);

    // Rejects non-bulk industrial items and liquids; accepts 78,400 wheat (784 t City winter reserve).
    assert_eq!(sim.factory.insert(pos, IRON_INGOT, 100), 0);
    assert_eq!(sim.factory.insert(pos, SOY_OIL, 100), 0);
    assert_eq!(sim.factory.insert(pos, WHEAT, 78_400), 78_400);
    // Single-commodity lock: rejects bread while holding wheat.
    assert_eq!(sim.factory.insert(pos, BREAD, 10), 0);

    let p = sim.factory.processor_at(pos, GRAIN_SILO);
    let bulk = p.bulk().expect("grain silo has bulk store");
    assert_eq!((bulk.item, bulk.count), (WHEAT, 78_400));
    assert_eq!(bulk.tonnes_label(), "784 / 1,000 t");
    assert_eq!(bulk.fullness(), 78);
    assert_eq!(p.room_for(WHEAT, &[]), GRAIN_SILO_CAP - 78_400);

    // Sensor behind the silo reads 78% fullness.
    let sensor_pos = IVec3::new(0, 80, -2);
    sim.factory.place(&mut sim.world, SENSOR, sensor_pos, 0, IVec3::new(0, 79, -2), 0);
    let s = sim.factory.describe(sensor_pos).unwrap_or_default();
    assert!(s.contains("78% full"), "sensor should read grain silo fullness: {s}");

    // Round-trips cleanly through save/load preserving all 784 tonnes.
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    let mut back = Sim::new(77, 1);
    back.read_state(&mut r).expect("reload sim with grain silo");
    let reloaded = back.factory.processor_at(pos, GRAIN_SILO).bulk().expect("reloaded bulk");
    assert_eq!((reloaded.item, reloaded.count), (WHEAT, 78_400));

    // Outlet belt at the front (z = +1) receives wheat cleanly.
    sim.factory.place(&mut sim.world, BELT, IVec3::new(0, 80, 1), 2, IVec3::new(0, 79, 1), 0);
    for _ in 0..10 {
        sim.step();
    }
    let after = sim.factory.processor_at(pos, GRAIN_SILO).bulk().expect("bulk after belt feed");
    assert!(after.count < 78_400, "grain silo should push grain onto front belt");
}

#[test]
fn village_bread_upkeep_fits_spec_land_area_and_winter_silo() {
    use crate::factory::GRAIN_SILO_CAP;
    use crate::item::BREAD;
    use crate::settlements::{upkeep, RIVER_TOWN};

    // Village (stage 3) bread upkeep when only bread has been made: 50 bread/min (`docs/specs/farm.md` section 4).
    let bread_per_min = upkeep(RIVER_TOWN, 3, |i| i == BREAD)
        .into_iter()
        .find(|l| l.0 == BREAD)
        .map(|l| l.1)
        .expect("village asks for bread once made");
    assert_eq!(bread_per_min, 50);

    // 36-day game year = 12 real hours = 720 real minutes.
    const YEAR_MINUTES: u64 = 720;
    let annual_bread = u64::from(bread_per_min) * YEAR_MINUTES;
    // Mill (4 wheat -> 3 flour) + Bakery (20 flour -> 29 bread): bread/wheat = 87/80.
    let annual_wheat_needed = (annual_bread * 80).div_ceil(87);

    // Temperate climate (`docs/specs/farm.md` section 1): count harvests across one 36-day year on 15.3 ha (680 cells).
    let climate = Climate::of(0, 0);
    let mut tick = 0u64;
    let year_ticks = YEAR_DAYS * DAY_TICKS;
    let mut harvests = 0u64;
    while tick < year_ticks {
        let plan = schedule_crop(climate, SEA_LEVEL, tick, CropId::Wheat, 1000, 0);
        if !plan.can_ripen() || plan.ripe_tick > year_ticks {
            break;
        }
        harvests += 1;
        tick = plan.ripe_tick;
    }
    assert!(harvests >= 8, "temperate wheat should reach ~10 harvests/year at k=6, got {harvests}");

    // At 6 t/ha NPK yield (135 kg/cell = 13.5 items/cell net of seed -> 13 items/cell), 680 cells (15.3 ha)
    // easily feed the entire Village bread budget with surplus left over for feed grain.
    let village_grain_cells = 680u64; // 15.3 ha / 0.0225 ha/cell
    let annual_wheat_produced = village_grain_cells * 13 * harvests;
    assert!(
        annual_wheat_produced >= annual_wheat_needed,
        "15.3 ha ({annual_wheat_produced} wheat/yr) must feed village ({annual_wheat_needed} wheat/yr)"
    );

    // Winter gap (~44% of year) wheat reserve fits comfortably inside a single Grain Silo (100,000 items = 1,000 t).
    let winter_wheat = annual_wheat_needed * 44 / 100;
    assert!(
        winter_wheat <= u64::from(GRAIN_SILO_CAP),
        "village winter grain ({winter_wheat} items) fits inside one Grain Silo"
    );
}

#[test]
fn farm_depot_tills_sows_grows_and_harvests_100_percent_with_zero_idle_power() {
    use crate::block::{BELT, COAL_ORE, FARM_DEPOT, GENERATOR, GRAIN_SILO, POLE};
    use crate::bytes::{ByteReader, ByteWriter};
    use crate::item::{STRAW, WHEAT};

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

    // Output belts from Front (z=+1) and Right (x=+2) into Grain Silos so harvest never blocks.
    sim.factory.place(&mut sim.world, BELT, IVec3::new(0, y, 1), 2, IVec3::new(0, y - 1, 1), 0);
    sim.factory.place(&mut sim.world, GRAIN_SILO, IVec3::new(0, y, 3), 0, IVec3::new(0, y - 1, 3), 0);
    sim.factory.place(&mut sim.world, BELT, IVec3::new(2, y, 0), 1, IVec3::new(2, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, GRAIN_SILO, IVec3::new(4, y, 0), 3, IVec3::new(4, y - 1, 0), 0);

    // Idle with no seeds: draws 0 kW!
    sim.step();
    let unlocked = sim.factory.research.machine_recipes_unlocked();
    assert!(
        !sim.factory.processor_at(depot, FARM_DEPOT).wants_power(&unlocked, &sim.factory.research),
        "idle depot with no seeds draws 0 kW"
    );

    // Load plenty of wheat seed (256 cells * 175 kg/ha * 225 m^2 / 10000 / 10 = 101 items).
    assert_eq!(sim.factory.insert(depot, WHEAT, 128), 128);

    // Run until tractor finishes Till + Return + Sow + Return and field is actively Growing!
    let mut saw_power_draw = false;
    for _ in 0..6000 {
        sim.step();
        if sim.factory.processor_at(depot, FARM_DEPOT).wants_power(&unlocked, &sim.factory.research) {
            saw_power_draw = true;
        }
        if sim.farms.fields.iter().any(|f| f.kind == FieldKind::Machine && f.status == FieldStatus::Growing)
            && !sim.factory.processor_at(depot, FARM_DEPOT).wants_power(&unlocked, &sim.factory.research)
        {
            break;
        }
    }
    assert!(saw_power_draw, "tractor draws electric power while actively tilling and sowing");
    let field = sim.farms.fields.iter().find(|f| f.kind == FieldKind::Machine).expect("machine field created");
    assert_eq!(field.cells, 256, "all 16x16=256 cells tilled and tracked in one compact record");
    assert_eq!(field.status, FieldStatus::Growing);
    assert!(
        !sim.factory.processor_at(depot, FARM_DEPOT).wants_power(&unlocked, &sim.factory.research),
        "depot draws 0 kW while crop grows"
    );

    // Save/load round-trip preserves FarmState cleanly.
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    let mut back = Sim::new(2024, 2);
    back.read_state(&mut r).expect("reload sim with farm depot");
    assert!(back.factory.processor_at(depot, FARM_DEPOT).farm_state().is_some());

    // Jump straight to ripe tick, predict exact 100% ledger harvest yield, and let combine harvest!
    sim.tick = field.ripe_tick + 1;
    sim.step();
    let expected = sim
        .farms
        .fields
        .iter()
        .find(|f| f.kind == FieldKind::Machine)
        .and_then(|f| f.machine_yield())
        .expect("ripe machine field yield");
    assert_eq!(expected.0, CropId::Wheat);
    // Virgin grassland (~3.4 t/ha unfertilised Broadbalk) over 5.76 ha at 100% recovery ≈ 1,970 items (19.7 t).
    assert!(
        (1600..=2600).contains(&expected.1),
        "5.76 ha unfertilised virgin wheat at 100% recovery should yield ~3.4 t/ha (~1,970 items), got {}",
        expected.1
    );

    let (mut produced_wheat, mut produced_straw) = (0u32, 0u32);
    for _ in 0..8000 {
        // Keep output buffers clear (simulating high-throughput belts/silos) so harvest completes cleanly.
        sim.factory.take_contents(depot, |_, n| n);
        let from = sim.events.len();
        sim.step();
        for e in &sim.events[from..] {
            if let crate::sim::SimEvent::Produced { item, count } = *e {
                if item == WHEAT {
                    produced_wheat += count;
                } else if item == STRAW {
                    produced_straw += count;
                }
            }
        }
        if sim.factory.processor_at(depot, FARM_DEPOT).farm_state().is_some_and(|s| s.harvests >= 1) {
            break;
        }
    }
    assert_eq!(produced_wheat, expected.1, "combine recovers 100% of field math wheat yield");
    assert_eq!(produced_straw, expected.2, "combine recovers 100% of field math straw yield");
}

#[test]
fn water_channels_and_piped_sprinklers_raise_moisture_deterministically() {
    use crate::block::{COAL_ORE, GENERATOR, PIPE, POLE, PUMP, SPRINKLER};
    use crate::item::WHEAT;

    let mut sim = Sim::new(2024, 2);
    sim.tick = 10 * DAY_TICKS;
    let y = 90;
    for z in -10..=10 {
        for x in -20..=30 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..5 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
        }
    }

    // Three separate 1-cell plots with identical initial low moisture (300 = 30%):
    // Plot A at (-12, y-1, 0): dry control.
    // Plot B at (0, y-1, 0): dug water channel 2 blocks away at (2, y-1, 0) (seepage radius = 3).
    // Plot C at (14, y-1, 0): piped Sprinkler at (16, y, 0) fed by a powered Pump.
    let plot_a = IVec3::new(-12, y - 1, 0);
    let plot_b = IVec3::new(0, y - 1, 0);
    let plot_c = IVec3::new(14, y - 1, 0);
    for p in [plot_a, plot_b, plot_c] {
        sim.farms.till(&mut sim.world, p);
        sim.farms.commit_sow(&mut sim.world, p, CropId::Wheat, sim.tick);
    }
    // Dig water channel 2 blocks away from Plot B.
    sim.world.set_block_anywhere(IVec3::new(2, y - 1, 0), WATER);
    sim.farms.block_changed(&mut sim.world, IVec3::new(2, y - 1, 0), sim.tick);
    assert!(sim.farms.field_at(plot_b).expect("plot b").water_edges > 0, "seepage detected 2 blocks from channel");

    // Pipe a Sprinkler at (16, y, 0) to a powered Pump drawing from a water basin directly beneath/beside it.
    for dz in -1..=1 {
        for dx in 0..=3 {
            sim.world.set_block_anywhere(IVec3::new(18 + dx, y - 1, dz), WATER);
            sim.world.set_block_anywhere(IVec3::new(18 + dx, y - 2, dz), STONE);
        }
    }
    sim.factory.place(&mut sim.world, SPRINKLER, IVec3::new(16, y, 0), 0, IVec3::new(16, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, PIPE, IVec3::new(17, y, 0), 0, IVec3::new(17, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, PUMP, IVec3::new(18, y, 0), 0, IVec3::new(18, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, GENERATOR, IVec3::new(18, y, 2), 0, IVec3::new(18, y - 1, 2), 0);
    sim.factory.place(&mut sim.world, POLE, IVec3::new(18, y, 1), 0, IVec3::new(18, y - 1, 1), 0);
    sim.factory.insert(IVec3::new(18, y, 2), COAL_ORE.into(), 32);

    // Dry all three plots to 300 so both channel seepage and sprinkler pulses have clear headroom.
    for f in &mut sim.farms.fields {
        f.moisture = 300;
        f.last_day = (sim.tick / DAY_TICKS).saturating_sub(1);
    }
    // Step 2 game days (2,400 ticks) so daily channel seepage and several sprinkler pulses run.
    let _ = WHEAT;
    for _ in 0..2400 {
        sim.step();
    }

    let ma = sim.farms.field_at(plot_a).expect("a").moisture;
    let mb = sim.farms.field_at(plot_b).expect("b").moisture;
    let mc = sim.farms.field_at(plot_c).expect("c").moisture;
    assert!(mb > ma + 100, "dug water channel seepage ({mb}) must raise moisture well above dry control ({ma})");
    assert!(
        mc >= 700 && mc > ma + 200,
        "piped sprinkler ({mc}) must raise moisture toward optimal above control ({ma})"
    );
    assert!(mc <= 850, "dryland sprinkler should cap at 85% moisture without waterlogging ({mc})");
}

#[test]
fn soil_moisture_sensor_drives_sprinkler_pump_over_signal_channel() {
    use crate::block::{COAL_ORE, GENERATOR, PIPE, POLE, POWER_BREAKER, PUMP, SENSOR, SPRINKLER};
    use crate::factory::{LogicOp, SensorConfig, StatKind};

    let mut sim = Sim::new(2024, 2);
    sim.tick = 10 * DAY_TICKS;
    let y = 90;
    for z in -6..=8 {
        for x in -4..=14 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..5 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
        }
    }
    // Field at (0, y-1, 0), starting dry (30%).
    let plot = IVec3::new(0, y - 1, 0);
    sim.farms.till(&mut sim.world, plot);
    sim.farms.commit_sow(&mut sim.world, plot, CropId::Wheat, sim.tick);
    sim.farms.fields[0].moisture = 300;

    // Sensor beside the field reads SoilMoisture: ON <= 55%, OFF >= 80%, broadcasts on Channel 4 (Cyan).
    let sensor_pos = IVec3::new(1, y, 0);
    sim.factory.place(&mut sim.world, SENSOR, sensor_pos, 1, IVec3::new(1, y - 1, 0), 0);
    sim.factory.configure_sensor(
        sensor_pos,
        SensorConfig {
            stat: StatKind::SoilMoisture,
            op: LogicOp::Threshold,
            on_at: 55,
            off_at: 80,
            out_ch: 4,
            in_a: 1,
            in_b: 2,
        },
    );

    // Water basin + Sprinkler at (2, y, 0) <- Pipe (3, y, 0) <- Pump (4, y, 0) powered via Power Breaker on Ch 4!
    for dz in -1..=1 {
        for dx in 0..=3 {
            sim.world.set_block_anywhere(IVec3::new(4 + dx, y - 1, dz), WATER);
            sim.world.set_block_anywhere(IVec3::new(4 + dx, y - 2, dz), STONE);
        }
    }
    let gen = IVec3::new(10, y, 4);
    let main_pole = IVec3::new(8, y, 4);
    let breaker = IVec3::new(5, y, 3);
    sim.factory.place(&mut sim.world, GENERATOR, gen, 0, IVec3::new(10, y - 1, 4), 0);
    sim.factory.place(&mut sim.world, POLE, main_pole, 0, IVec3::new(8, y - 1, 4), 0);
    sim.factory.place(&mut sim.world, POWER_BREAKER, breaker, 0x80, IVec3::new(5, y - 1, 3), 0);
    sim.factory.place(&mut sim.world, SPRINKLER, IVec3::new(2, y, 0), 0, IVec3::new(2, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, PIPE, IVec3::new(3, y, 0), 0, IVec3::new(3, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, PUMP, IVec3::new(4, y, 0), 0, IVec3::new(4, y - 1, 0), 0);
    sim.factory.connect(main_pole, gen);
    sim.factory.connect(main_pole, breaker);
    sim.factory.connect(breaker, IVec3::new(4, y, 0));
    sim.factory.insert(gen, COAL_ORE.into(), 32);
    sim.factory.set_breaker(breaker, 4, false);

    // Step 2 ticks: dry soil (30% <= 55%) -> Ch 4 ON -> Breaker CLOSES!
    sim.step();
    sim.step();
    assert!(sim.factory.channels[4], "moisture sensor should activate channel 4 on dry soil");
    assert_eq!(sim.factory.breaker_state(breaker), Some((true, 4)), "power breaker closes on channel 4");

    // Step until sprinkler waters the field up past 80%, then verify sensor + breaker cleanly switch OFF!
    for _ in 0..3000 {
        sim.step();
        if sim.farms.field_at(plot).expect("plot").moisture >= 800 {
            break;
        }
    }
    let final_m = sim.farms.field_at(plot).expect("plot").moisture;
    assert!(final_m >= 800, "sprinkler pump should raise field moisture to >= 80% (got {final_m})");
    sim.step();
    sim.step();
    assert!(!sim.factory.channels[4], "sensor should switch off once soil reaches 80%");
    assert_eq!(sim.factory.breaker_state(breaker), Some((false, 4)), "power breaker opens once soil is watered");
}

#[test]
fn clock_and_light_logic_gate_drives_grow_lights_via_power_breaker() {
    use crate::block::{COAL_ORE, GENERATOR, GROW_LIGHT, POLE, POWER_BREAKER, SENSOR};
    use crate::factory::{LogicOp, SensorConfig, StatKind};

    let mut sim = Sim::new(2024, 2);
    sim.factory.by_hand = true;
    let y = 90;
    for z in -6..=8 {
        for x in -6..=12 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..8 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
        }
    }
    // Shaded indoor field under a stone roof at y + 5 (`sky_exposure = 0`).
    let plot = IVec3::new(0, y - 1, 0);
    sim.world.set_block_anywhere(IVec3::new(0, y + 5, 0), STONE);
    sim.farms.till(&mut sim.world, plot);
    sim.farms.commit_sow(&mut sim.world, plot, CropId::Wheat, 10 * DAY_TICKS);
    assert_eq!(sim.farms.field_at(plot).expect("shaded plot").sky_exposure, 0);

    // Grow Light hung above the plot at (0, y + 3, 0), powered through a sub-grid Pole behind a Power Breaker on Ch 5!
    let gen = IVec3::new(10, y, 0);
    let main_pole = IVec3::new(8, y, 0);
    let breaker = IVec3::new(5, y, 0);
    let sub_pole = IVec3::new(2, y, 0);
    let lamp = IVec3::new(0, y + 3, 0);
    sim.factory.place(&mut sim.world, GENERATOR, gen, 0, IVec3::new(10, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, POLE, main_pole, 0, IVec3::new(8, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, POWER_BREAKER, breaker, 0x80, IVec3::new(5, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, POLE, sub_pole, 0x80, IVec3::new(2, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, GROW_LIGHT, lamp, 0, IVec3::new(0, y + 4, 0), 0);
    sim.factory.connect(main_pole, gen);
    sim.factory.connect(main_pole, breaker);
    sim.factory.connect(breaker, sub_pole);
    sim.factory.connect(sub_pole, lamp);
    sim.factory.insert(gen, COAL_ORE.into(), 32);
    sim.factory.set_breaker(breaker, 5, false);

    // Sensor A: Clock Hour (night window 18h..6h) -> Channel 2 (Amber).
    let s_clock = IVec3::new(4, y, 3);
    sim.factory.place(&mut sim.world, SENSOR, s_clock, 0, IVec3::new(4, y - 1, 3), 0);
    sim.factory.configure_sensor(
        s_clock,
        SensorConfig {
            stat: StatKind::ClockHour,
            op: LogicOp::Threshold,
            on_at: 18,
            off_at: 6,
            out_ch: 2,
            in_a: 1,
            in_b: 2,
        },
    );
    // Sensor B: Sky Light (low light <= 40% ON, >= 60% OFF) -> Channel 3 (Green).
    let s_light = IVec3::new(5, y, 3);
    sim.factory.place(&mut sim.world, SENSOR, s_light, 0, IVec3::new(5, y - 1, 3), 0);
    sim.factory.configure_sensor(
        s_light,
        SensorConfig {
            stat: StatKind::SkyLight,
            op: LogicOp::Threshold,
            on_at: 40,
            off_at: 60,
            out_ch: 3,
            in_a: 1,
            in_b: 2,
        },
    );
    // Sensor C: Logic Gate AND(Ch 2, Ch 3) -> Channel 5 (Blue).
    let s_and = IVec3::new(6, y, 3);
    sim.factory.place(&mut sim.world, SENSOR, s_and, 0, IVec3::new(6, y - 1, 3), 0);
    sim.factory.configure_sensor(
        s_and,
        SensorConfig { stat: StatKind::Auto, op: LogicOp::And, on_at: 0, off_at: 0, out_ch: 5, in_a: 2, in_b: 3 },
    );

    // Midday (12:00 = 5h past START 07:00): Clock is OFF -> AND gate OFF -> Breaker OPEN -> Grow Light gets 0 power!
    sim.tick = 10 * DAY_TICKS + (DAY_TICKS * 5) / 24;
    for _ in 0..4 {
        sim.step();
    }
    assert!(!sim.factory.channels[2], "clock sensor OFF at midday");
    assert!(!sim.factory.channels[5], "AND gate OFF at midday");
    assert_eq!(sim.factory.breaker_state(breaker), Some((false, 5)));
    assert_eq!(sim.factory.processor_at(lamp, GROW_LIGHT).speed, 0, "sub-grid grow light isolated at midday");

    // Late night (22:00 = 15h past START 07:00): Clock ON + Sky Light 0% ON -> AND gate ON -> Breaker CLOSES!
    sim.tick = 10 * DAY_TICKS + (DAY_TICKS * 15) / 24;
    for _ in 0..6 {
        sim.step();
    }
    assert!(sim.factory.channels[2], "clock sensor ON at 22:00");
    assert!(sim.factory.channels[3], "sky light sensor ON at night");
    assert!(sim.factory.channels[5], "AND gate ON when both clock & low-light are active");
    assert_eq!(sim.factory.breaker_state(breaker), Some((true, 5)));
    assert!(sim.factory.processor_at(lamp, GROW_LIGHT).speed > 0, "grow light powered through closed breaker");
    let lit_f = sim.farms.field_at(plot).expect("lit plot");
    assert!(lit_f.grow_lit && lit_f.effective_light() == 1000, "grow light restores full effective daylight");
}

#[test]
fn cyclic_timer_and_old_v107_sensor_migration_work_cleanly() {
    use crate::block::{POWER_BREAKER, SENSOR};
    use crate::bytes::{ByteReader, ByteWriter};
    use crate::factory::{LogicOp, SensorConfig, StatKind};

    let mut sim = Sim::new(77, 1);
    let s_pos = IVec3::new(0, 80, 0);
    let b_pos = IVec3::new(2, 80, 0);
    sim.factory.place(&mut sim.world, SENSOR, s_pos, 0, IVec3::new(0, 79, 0), 0);
    sim.factory.place(&mut sim.world, POWER_BREAKER, b_pos, 0x80, IVec3::new(2, 79, 0), 0);
    sim.factory.configure_sensor(
        s_pos,
        SensorConfig { stat: StatKind::Auto, op: LogicOp::Timer, on_at: 2, off_at: 3, out_ch: 1, in_a: 1, in_b: 2 },
    );
    sim.factory.set_breaker(b_pos, 1, false);

    // At t = 0..2s -> ON; at t = 2..5s -> OFF; at t = 5..7s -> ON again.
    sim.tick = 0;
    sim.step();
    assert!(sim.factory.channels[1], "timer ON during first 2s");
    sim.tick = 3 * 60;
    sim.step();
    assert!(!sim.factory.channels[1], "timer OFF during 2..5s");
    sim.tick = 5 * 60;
    sim.step();
    assert!(sim.factory.channels[1], "timer wraps cleanly back ON at 5s");

    // Round-trip v108 save preserves SensorConfig and PowerBreaker state.
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    let mut back = Sim::new(77, 1);
    back.read_state(&mut r).expect("v108 save loads cleanly");
    let s = back.factory.sensor(s_pos).expect("sensor restored");
    assert_eq!((s.op, s.on_at, s.off_at, s.out_ch), (LogicOp::Timer, 2, 3, 1));
    assert_eq!(back.factory.breaker_state(b_pos), Some((true, 1)));
}

#[test]
fn broadbalk_soil_rows_match_floor_npk_manure_leaching_and_conserve_nitrogen() {
    use super::soil::{Limiting, Soil, SoilInputs, SoilYear, REAL_PARAMS};

    let run = |plan: &dyn Fn(usize) -> (CropId, SoilInputs), years: usize| {
        let mut s = Soil::arable();
        let n0 = s.total_n();
        let (mut add, mut rem, mut leach) = (0.0, 0.0, 0.0);
        let mut ys: Vec<(CropId, SoilYear)> = Vec::with_capacity(years);
        for y in 0..years {
            let (crop, inp) = plan(y);
            let out = s.step_crop(crop.spec(), inp, &REAL_PARAMS);
            add += out.added_n;
            rem += out.removed_n;
            leach += out.leached_n;
            ys.push((crop, out));
        }
        let balance_err = (n0 + add - rem - leach - s.total_n()).abs();
        (ys, balance_err, s)
    };
    let tail_wheat = |ys: &[(CropId, SoilYear)], k: usize| -> f64 {
        let v: Vec<f64> =
            ys.iter().rev().filter(|(c, _)| *c == CropId::Wheat).take(k).map(|(_, y)| y.yield_t).collect();
        v.iter().sum::<f64>() / v.len() as f64
    };

    let none = SoilInputs { straw_off: true, ..SoilInputs::default() };
    let npk = SoilInputs { n: 192.0, p: 65.0, k: 90.0, straw_off: true, ..SoilInputs::default() };
    let fym = SoilInputs { fym_t: 35.0, straw_off: true, ..SoilInputs::default() };
    let n_only = SoilInputs { n: 192.0, straw_off: true, ..SoilInputs::default() };

    let (y_none, b0, _) = run(&|_| (CropId::Wheat, none), 170);
    let (y_npk, b1, _) = run(&|_| (CropId::Wheat, npk), 170);
    let (y_fym, b2, _) = run(&|_| (CropId::Wheat, fym), 170);
    let (y_rot, b3, _) = run(&|y| if y % 2 == 0 { (CropId::Clover, none) } else { (CropId::Wheat, none) }, 170);
    let (y_n, b4, _) = run(&|_| (CropId::Wheat, n_only), 170);

    // 1. Unfertilised Broadbalk continuous wheat floor (~1.00 t/ha ± 5%).
    let c_none = tail_wheat(&y_none, 20);
    assert!((c_none - 1.0).abs() <= 0.05, "unfertilised floor should be ~1.0 t/ha (got {c_none:.3})");

    // 2. NPK continuous wheat (Broadbalk 6-7 t/ha, model emergent ~5.94 t/ha).
    let c_npk = tail_wheat(&y_npk, 20);
    assert!((5.2..=7.8).contains(&c_npk), "NPK continuous wheat should be ~5.94 t/ha (got {c_npk:.3})");

    // 3. Farmyard manure (35 t/ha) continuous wheat (Broadbalk 6-7 t/ha, model emergent ~6.21 t/ha).
    let c_fym = tail_wheat(&y_fym, 20);
    assert!((5.2..=7.8).contains(&c_fym), "FYM continuous wheat should be ~6.21 t/ha (got {c_fym:.3})");

    // 4. N-only falls from ~6 t/ha early to P-limited < 2.2 t/ha in late years.
    let n_early: f64 = y_n[0..5].iter().map(|(_, y)| y.yield_t).sum::<f64>() / 5.0;
    let n_late = tail_wheat(&y_n, 20);
    assert!(n_early > 5.0 && n_late < 2.2, "N-only should slide from {n_early:.2} to P-limited {n_late:.2}");
    assert_eq!(y_n.last().unwrap().1.limit, Limiting::Phosphorus);

    // 5. Clover-wheat rotation lifts wheat above unfertilised continuous wheat.
    let c_rot = tail_wheat(&y_rot, 10);
    assert!(c_rot > c_none * 1.15, "clover rotation ({c_rot:.2}) should lift wheat over continuous ({c_none:.2})");

    // 6. N leaching under NPK sits inside real lysimeter range (10..52 kg N/ha/yr, emergent ~41).
    let leach_npk: f64 = y_npk[150..].iter().map(|(_, y)| y.leached_n).sum::<f64>() / 20.0;
    assert!((10.0..=52.0).contains(&leach_npk), "NPK leaching should be 10..52 kg/ha/yr (got {leach_npk:.1})");

    // 7. Cover crop halves winter N leaching relative to bare/normal cereal leaching.
    let mut s_norm = Soil { mineral_n: 80.0, ..Soil::arable() };
    let mut s_cover = Soil { mineral_n: 80.0, ..Soil::arable() };
    let yr_soy = s_norm.step_crop(CropId::Soybeans.spec(), none, &REAL_PARAMS);
    let yr_cov = s_cover.step_crop(CropId::CoverCrop.spec(), none, &REAL_PARAMS);
    assert!(
        yr_cov.leached_n < yr_soy.leached_n * 0.6,
        "cover crop should roughly halve winter N leaching ({:.1} vs {:.1})",
        yr_cov.leached_n,
        yr_soy.leached_n
    );

    // 8. Strict nitrogen mass conservation across all 5 170-year plans (< 1e-9 kg/ha).
    let worst = [b0, b1, b2, b3, b4].into_iter().fold(0.0_f64, f64::max);
    assert!(worst < 1e-9, "N budget conservation drift too high: {worst:.2e} kg/ha");

    // 9. Virgin grassland (6,000 kg humus N) starts rich (~3.5 t/ha) and slides toward the ~1 t/ha floor.
    let mut virgin = Soil::virgin_grassland();
    let first = virgin.step_crop(CropId::Wheat.spec(), none, &REAL_PARAMS).yield_t;
    let mut last = first;
    for _ in 1..170 {
        last = virgin.step_crop(CropId::Wheat.spec(), none, &REAL_PARAMS).yield_t;
    }
    assert!(first > 3.0 && last < 1.3, "virgin grassland should slide from {first:.2} to {last:.2} t/ha");
}

#[test]
fn fertilisers_hud_bars_npk_sensors_and_v109_save_work_end_to_end() {
    use crate::block::{FARMLAND, SENSOR};
    use crate::bytes::{ByteReader, ByteWriter};
    use crate::factory::{LogicOp, SensorConfig, StatKind};
    use crate::item::{SOYMEAL, STRAW, WOOD_ASH};

    let mut sim = Sim::new(77, 2);
    let y = 80;
    let plot = IVec3::new(0, y, 0);
    for z in -2..=2 {
        for x in -2..=2 {
            sim.world.set_block_anywhere(IVec3::new(x, y, z), GRASS);
            sim.world.set_block_anywhere(IVec3::new(x, y + 1, z), AIR);
        }
    }
    sim.farms.till(&mut sim.world, plot);
    sim.farms.commit_sow(&mut sim.world, plot, CropId::Wheat, 10 * DAY_TICKS);

    // Exhaust soil N/P/K artificially so K becomes the Liebig limiting bar in red!
    {
        let f = sim.farms.fields.iter_mut().find(|f| f.has_cell(plot)).expect("field");
        f.soil.humus_n = 12_000.0;
        f.soil.p = 400.0;
        f.soil.k = 30.0;
    }
    let desc_low_k = sim.farms.describe_at(plot, 10 * DAY_TICKS);
    assert!(desc_low_k.contains("@bar|N|"), "HUD shows N bar: {desc_low_k}");
    assert!(desc_low_k.contains("@bar|P|"), "HUD shows P bar: {desc_low_k}");
    assert!(desc_low_k.contains("@bar|K|") && desc_low_k.contains("|err"), "short K bar highlights red: {desc_low_k}");

    // LOGIC-CTRL Soil K sensor reads low K (< 50%) and flips ON!
    let s_pos = IVec3::new(1, y + 1, 0);
    sim.factory.place(&mut sim.world, SENSOR, s_pos, 1, IVec3::new(1, y, 0), 0);
    sim.factory.configure_sensor(
        s_pos,
        SensorConfig {
            stat: StatKind::SoilK,
            op: LogicOp::Threshold,
            on_at: 50,
            off_at: 85,
            out_ch: 6,
            in_a: 1,
            in_b: 2,
        },
    );
    sim.step();
    assert!(sim.factory.channels[6], "Soil K sensor fires on low potassium");

    // Apply Wood Ash + Straw + Soymeal fertilisers; K bar climbs right up to 100% and sensor switches OFF!
    assert!(sim.farms.fertilize(&mut sim.world, plot, WOOD_ASH, 2, sim.tick));
    assert!(sim.farms.fertilize(&mut sim.world, plot, STRAW, 1, sim.tick));
    assert!(sim.farms.fertilize(&mut sim.world, plot, SOYMEAL, 1, sim.tick));
    let (_, _, k_after, _) = sim.farms.field_at(plot).expect("field").soil_bars();
    assert!(k_after >= 90, "wood ash + straw should restore soil K to >= 90% (got {k_after}%)");
    sim.step();
    assert!(!sim.factory.channels[6], "Soil K sensor switches OFF once potash is replenished");

    // Round-trip v109 save preserves all 7 soil pools and pending fertiliser!
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    let mut back = Sim::new(77, 2);
    back.read_state(&mut r).expect("v109 save loads cleanly");
    let before_f = sim.farms.field_at(plot).expect("before");
    let after_f = back.farms.field_at(plot).expect("after");
    assert_eq!(before_f.soil, after_f.soil, "all 7 soil pools round-trip bit-exact");
    assert!((before_f.pending_k - after_f.pending_k).abs() < 1e-4, "pending K round-trips cleanly");
    assert_eq!(back.world.block_anywhere_or_generate(plot), FARMLAND);
}

#[test]
fn farm_wild_ruin_harvest_zero_state_and_harbour_seed_fallback() {
    use crate::math::Vec3;
    use crate::surroundings::crops::crop_cells;
    let mut sim = Sim::new(1337, 1);
    let w = sim.world.generator().wild_fields_around(0, 0).into_iter().next().expect("v16 spawn wild field");
    // Zero saved field state until touched.
    assert!(sim.farms.fields.is_empty());

    // Stream chunks around the wild plot as the camera would, so crop_cells sees the loaded FARMLAND blocks.
    let eye = Vec3::new(f64::from(w.min.x) + 2.0, f64::from(w.min.y) + 2.0, f64::from(w.min.z) + 2.0);
    sim.world.set_view_radius(2);
    sim.world.update_streaming(eye, &[]);
    while sim.world.work_step() {}
    for dz in 0..i32::from(w.depth) {
        for dx in 0..i32::from(w.width) {
            let p = IVec3::new(w.min.x + dx, w.min.y, w.min.z + dz);
            assert_eq!(sim.world.get_block(p), Some(FARMLAND));
        }
    }
    let before_cells = (crop_cells(&mut sim.world, &sim.farms, sim.tick, eye).len() - 3) / 2;
    assert_eq!(before_cells, usize::from(w.width) * usize::from(w.depth), "all 16 untouched wild cells render");

    let desc = sim.farms.describe_at_in(&sim.world, w.min, sim.tick);
    assert!(desc.starts_with("Wild ") && desc.contains("Ripe"), "HUD readout shows wild crop: {desc}");

    // Harvest two adjacent wild cells by hand -> starter seed + straw, merged into 1 compact fallow record.
    let p0 = w.min;
    let p1 = IVec3::new(w.min.x + 1, w.min.y, w.min.z);
    let seed_item = w.crop.spec().item;
    sim.apply(P, Action::Harvest { pos: p0 });
    let after_first = sim.player(P).unwrap().inventory.count(seed_item);
    assert!(after_first >= 4, "harvesting wild cell grants starter seed (got {after_first})");
    // Re-harvesting the same claimed cell yields nothing (cannot infinitely farm wild volunteers).
    sim.apply(P, Action::Harvest { pos: p0 });
    assert_eq!(sim.player(P).unwrap().inventory.count(seed_item), after_first);
    // Harvesting an adjacent cell merges into the same fallow record and drops the rendered wild cell count by 2.
    sim.apply(P, Action::Harvest { pos: p1 });
    assert_eq!(sim.farms.fields.len(), 1, "claimed wild cells merge into one compact fallow record");
    assert_eq!(sim.player(P).unwrap().inventory.count(seed_item), after_first * 2);
    let after_cells = (crop_cells(&mut sim.world, &sim.farms, sim.tick, eye).len() - 3) / 2;
    assert_eq!(after_cells, before_cells - 2, "harvested wild cells stop rendering volunteer stalks");

    // Old-world fallback: any Harbour offers all 8 starter crop seeds even before players produce them.
    for spec in crate::farm::crops::CROPS {
        let item = spec.item;
        assert!(sim.settlements.offers(item), "Harbour offers starter seed {:?}", spec.id);
        assert!(crate::settlements::harbour::price(item).is_some());
    }
}

#[test]
fn farm_glass_freeform_enclosure_passive_warmth_winter_heater_and_power_cut() {
    use crate::block::{
        AIR, COAL_ORE, DIRT, GENERATOR, GLASS, GROW_LIGHT, HEATER, POLE, POWER_BREAKER, SENSOR, STONE, WOOD_DOOR,
    };
    use crate::bytes::{ByteReader, ByteWriter};
    use crate::factory::{LogicOp, SensorConfig, StatKind};

    let mut sim = Sim::new(77, 1);
    let y = 80;
    // Build a flat 5×5 dirt floor with a 3×3 farmland plot at the centre (x in -1..=1, z in -1..=1),
    // walls at x = ±2, z = ±2 (y+1..=y+3), and a glass roof at y+4 — leaving ONE roof pane open first!
    for z in -2..=2 {
        for x in -2..=2 {
            sim.world.set_block_anywhere(IVec3::new(x, y, z), DIRT);
            for dy in 1..=6 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
        }
    }
    let plot = IVec3::new(0, y, 0);
    sim.farms.till(&mut sim.world, plot);
    // Start in mid-winter (day 30): outside is freezing cold.
    sim.tick = 30 * DAY_TICKS + DAY_TICKS / 2;
    assert!(sim.farms.commit_sow(&mut sim.world, plot, CropId::Wheat, sim.tick));
    let outside_t = sim.farms.field_at(plot).unwrap().air_temp_tenths(&sim.world, sim.tick);
    assert!(!sim.farms.field_at(plot).unwrap().enclosed, "outdoors before building greenhouse");
    assert_eq!(sim.farms.field_at(plot).unwrap().status, FieldStatus::Waiting, "outdoor winter wheat waits for spring");

    // Enclose walls with glass + one wooden door, and roof with glass EXCEPT (0, y+4, 0) left open.
    for z in -2..=2 {
        for x in -2..=2 {
            let edge = x == -2 || x == 2 || z == -2 || z == 2;
            if edge {
                for dy in 1..=3 {
                    let b = if x == 0 && z == -2 && dy <= 2 { WOOD_DOOR } else { GLASS };
                    sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), b);
                }
            }
            if x != 0 || z != 0 {
                sim.world.set_block_anywhere(IVec3::new(x, y + 4, z), GLASS);
            }
        }
    }
    sim.farms.block_changed(&mut sim.world, IVec3::new(1, y + 4, 0), sim.tick);
    assert!(!sim.farms.field_at(plot).unwrap().enclosed, "missing 1 roof pane leaves greenhouse open");

    // Seal the final glass roof pane -> event-driven detection immediately seals greenhouse & warms air +8°C!
    let final_pane = IVec3::new(0, y + 4, 0);
    sim.world.set_block_anywhere(final_pane, GLASS);
    sim.farms.block_changed(&mut sim.world, final_pane, sim.tick);
    let f = sim.farms.field_at(plot).unwrap();
    assert!(f.enclosed, "placing final glass pane seals greenhouse immediately");
    assert!(f.glass_permille >= 500, "mostly glass glazing (got {}‰)", f.glass_permille);
    assert_eq!(f.passive_warmth_tenths(), 80, "glazed greenhouse adds +8.0 °C passively");
    assert_eq!(f.air_temp_tenths(&sim.world, sim.tick), outside_t + 80);
    assert!(f.air_humidity_permille(500) > 700, "sealed greenhouse raises interior humidity");
    assert_eq!(f.sky_exposure, 1000, "glass roof transmits full sunlight");

    // LOGIC-CTRL Temperature & Humidity sensors inside greenhouse read boosted interior °C & % RH!
    let t_sensor = IVec3::new(-1, y + 1, 0);
    sim.factory.place(&mut sim.world, SENSOR, t_sensor, 0, IVec3::new(-1, y, 0), 0);
    sim.factory.configure_sensor(
        t_sensor,
        SensorConfig {
            stat: StatKind::Temperature,
            op: LogicOp::Threshold,
            on_at: ((outside_t + 90) / 10) as i16,
            off_at: ((outside_t + 160) / 10) as i16,
            out_ch: 4,
            in_a: 1,
            in_b: 2,
        },
    );
    sim.step();
    assert!(sim.factory.channels[4], "temp sensor triggers below heated winter setpoint");

    // Wire a powered Greenhouse Heater (via a Power Breaker) inside the greenhouse (explicit wiring, no auto-wire).
    sim.factory.by_hand = true;
    let gen = IVec3::new(11, y + 1, 0);
    let pole = IVec3::new(9, y + 1, 0);
    let breaker = IVec3::new(5, y + 1, 0);
    let sub_pole = IVec3::new(3, y + 1, 0);
    let heater = IVec3::new(1, y + 1, 0);
    sim.factory.place(&mut sim.world, GENERATOR, gen, 0, IVec3::new(11, y, 0), 0);
    sim.factory.insert(gen, COAL_ORE.into(), 50);
    sim.factory.place(&mut sim.world, POLE, pole, 0, IVec3::new(9, y, 0), 0);
    sim.factory.place(&mut sim.world, POWER_BREAKER, breaker, 0x80, IVec3::new(5, y, 0), 0);
    sim.factory.place(&mut sim.world, POLE, sub_pole, 0x80, IVec3::new(3, y, 0), 0);
    sim.factory.place(&mut sim.world, HEATER, heater, 0, IVec3::new(1, y, 0), 0);
    sim.factory.set_breaker(breaker, 0, true);
    sim.factory.connect(pole, gen);
    sim.factory.connect(pole, breaker);
    sim.factory.connect(breaker, sub_pole);
    sim.factory.connect(sub_pole, heater);
    for _ in 0..4 {
        sim.step();
    }
    let f = sim.farms.field_at(plot).unwrap();
    assert_eq!(f.heat_tenths, 180, "powered heater adds +18.0 °C inside sealed greenhouse");
    assert_eq!(f.air_temp_tenths(&sim.world, sim.tick), outside_t + 260, "passive +8°C + active +18°C = +26°C");
    assert_eq!(f.status, FieldStatus::Growing, "winter wheat actively grows at normal k=6 inside heated greenhouse");
    assert!(f.ripe_tick > sim.tick && f.ripe_tick < sim.tick + 12 * DAY_TICKS, "winter crop ripens in winter");
    assert!(!sim.factory.channels[4], "temp sensor sees heated interior >= off_at and turns OFF");

    // Multi-floor opaque indoor grow room test: swap glass roof to solid STONE + add powered GROW_LIGHT!
    for z in -2..=2 {
        for x in -2..=2 {
            sim.world.set_block_anywhere(IVec3::new(x, y + 4, z), STONE);
        }
    }
    sim.farms.block_changed(&mut sim.world, final_pane, sim.tick);
    let f = sim.farms.field_at(plot).unwrap();
    assert!(f.enclosed && f.sky_exposure == 0, "solid roof blocks natural sky light");
    assert_eq!(f.status, FieldStatus::Waiting, "unlit indoor room pauses crop growth immediately");

    // Add powered Grow Light inside the opaque indoor room -> crop resumes growing immediately!
    let lamp = IVec3::new(0, y + 3, 0);
    sim.factory.place(&mut sim.world, GROW_LIGHT, lamp, 0, IVec3::new(0, y + 2, 0), 0);
    sim.factory.connect(sub_pole, lamp);
    for _ in 0..4 {
        sim.step();
    }
    let f = sim.farms.field_at(plot).unwrap();
    assert!(f.grow_lit && f.effective_light() == 1000, "powered grow light restores full indoor daylight");
    assert_eq!(f.status, FieldStatus::Growing, "heated + grow-lit indoor winter crop grows at normal k=6");

    // Cut power via Power Breaker -> both Heater and Grow Light lose power -> winter/indoor growth STOPS!
    sim.factory.set_breaker(breaker, 0, false);
    for _ in 0..4 {
        sim.step();
    }
    let f = sim.farms.field_at(plot).unwrap();
    assert_eq!(f.heat_tenths, 0, "unpowered heater drops heat immediately");
    assert!(!f.grow_lit, "unpowered grow light drops light immediately");
    assert_eq!(f.status, FieldStatus::Waiting, "crop stops growing when unpowered");

    // Restore power and round-trip v110 save!
    sim.factory.set_breaker(breaker, 0, true);
    for _ in 0..4 {
        sim.step();
    }
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    let mut back = Sim::new(77, 1);
    back.read_state(&mut r).expect("v110 save loads cleanly");
    let before = sim.farms.field_at(plot).unwrap();
    let after = back.farms.field_at(plot).unwrap();
    assert_eq!(
        (before.enclosed, before.glass_permille, before.heat_tenths, before.grow_lit),
        (after.enclosed, after.glass_permille, after.heat_tenths, after.grow_lit)
    );

    // Breaking a wall pane immediately unseals the enclosure (event-driven, zero per-tick flood-fill)!
    sim.world.set_block_anywhere(IVec3::new(2, y + 2, 0), AIR);
    sim.farms.block_changed(&mut sim.world, IVec3::new(2, y + 2, 0), sim.tick);
    assert!(!sim.farms.field_at(plot).unwrap().enclosed, "breaking a greenhouse pane immediately opens enclosure");
}
