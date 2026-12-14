use crate::block::{AIR, GRASS, PASTURE_GATE, SENSOR, WOOD_FENCE};
use crate::bytes::{ByteReader, ByteWriter};
use crate::daytime::DAY_TICKS;
use crate::factory::{LogicOp, SensorConfig, StatKind};
use crate::item::{CATTLE_CRATE, CHICKEN_CRATE, EGGS, MANURE, MILK, PIG_CRATE, SHEEP_CRATE, WHEAT, WOOL};
use crate::math::IVec3;
use crate::sim::Sim;

use super::agent::AnimalAction;
use super::brain::{eval_brain, Inputs};
use super::genetics::{Genome, L_COAT_BASE, L_COAT_DENSITY, L_GROWTH_IGF1, L_HORN_CREST, L_NEURAL_CREST};
use super::pen::{MAX_COVER_KG_HA, MIN_GRAZE_COVER};
use super::species::Species;

mod bouts;
mod pasture;
mod trough;

#[test]
fn mendelian_crossover_phenotypes_and_pleiotropy_follow_genetics() {
    // Homozygous parent A: solid coat (nc=0), small/lithe (igf=0), thin coat (coat=0), polled dominant (horn=0).
    let mom = Genome {
        loci: [
            Genome::pack(2, 2),
            Genome::pack(0, 0),
            Genome::pack(0, 0),
            Genome::pack(0, 0),
            Genome::pack(0, 0),
            Genome::pack(4, 4),
            Genome::pack(6, 6),
            Genome::pack(8, 8),
        ],
    };
    // Homozygous parent B: spotted/calm (nc=15), large/+yield (igf=15), thick fleece (coat=15), horned recessive (horn=15).
    let dad = Genome {
        loci: [
            Genome::pack(14, 14),
            Genome::pack(15, 15),
            Genome::pack(15, 15),
            Genome::pack(15, 15),
            Genome::pack(15, 15),
            Genome::pack(12, 12),
            Genome::pack(14, 14),
            Genome::pack(12, 12),
        ],
    };

    let pm = mom.phenotype(Species::Cattle, false);
    let pd = dad.phenotype(Species::Cattle, true);
    // Pleiotropy checks:
    assert!(pd.spot_amount > 200 && pd.docility_mul > pm.docility_mul, "neural-crest spotting linked to docility");
    assert!(
        pd.body_scale_pct > pm.body_scale_pct
            && pd.yield_mul > pm.yield_mul
            && pd.hunger_rate_mul > pm.hunger_rate_mul
            && pd.speed_mul < pm.speed_mul,
        "IGF-1 growth linked to higher yield, higher hunger, and slower sprint speed"
    );
    assert!(
        pd.fleece_thickness > pm.fleece_thickness
            && pd.wool_mul > pm.wool_mul
            && pd.cold_bonus_t > pm.cold_bonus_t
            && pd.heat_penalty_t > pm.heat_penalty_t,
        "coat density linked to higher wool/cold hardiness and higher heat penalty"
    );
    assert!(pm.horn_size == 0 && pd.horn_size > 200, "homozygous polled vs homozygous horned");

    // F1 cross (mom × dad): heterozygotes get 1 allele from mom & 1 from dad -> polled dominates over horned!
    let mut rng = 42u64;
    let mut polled_f1 = 0;
    let mut mid_growth_f1 = 0;
    for _ in 0..40 {
        let f1 = Genome::crossover(mom, dad, &mut rng);
        let p = f1.phenotype(Species::Cattle, true);
        if p.horn_size <= 25 {
            polled_f1 += 1;
        }
        if (95..=112).contains(&p.body_scale_pct) {
            mid_growth_f1 += 1;
        }
        // Every F1 locus receives one allele near mom (0..=3) and one near dad (13..=15) (allowing rare ±1 mutation).
        let (a, b) = f1.alleles(L_COAT_BASE);
        assert!(a <= 3 && b >= 13, "F1 coat alleles ({a}, {b}) must inherit one from each parent");
    }
    assert!(polled_f1 >= 34, "polled allele dominates horned in F1 heterozygotes ({polled_f1}/40)");
    assert!(mid_growth_f1 >= 34, "incomplete dominance yields intermediate F1 body size ({mid_growth_f1}/40)");

    // F2 cross (F1 × F1): recessive horned phenotype re-emerges in ~25% of offspring!
    let f1_clean = Genome {
        loci: [
            Genome::pack(2, 14),
            Genome::pack(0, 15),
            Genome::pack(0, 15),
            Genome::pack(0, 15),
            Genome::pack(0, 15),
            Genome::pack(4, 12),
            Genome::pack(6, 14),
            Genome::pack(8, 12),
        ],
    };
    let mut horned_f2 = 0;
    for _ in 0..200 {
        let f2 = Genome::crossover(f1_clean, f1_clean, &mut rng);
        if f2.phenotype(Species::Cattle, true).horn_size >= 180 {
            horned_f2 += 1;
        }
    }
    assert!((25..=80).contains(&horned_f2), "F2 recessive horned segregation ~25% (got {horned_f2}/200)");
    let _ = (L_NEURAL_CREST, L_GROWTH_IGF1, L_COAT_DENSITY, L_HORN_CREST);
}

#[test]
fn fixed_point_neural_net_responds_to_needs_sight_and_fences() {
    // 1. Hungry & standing on lush grass -> strong graze drive!
    let hungry_on_grass: Inputs = [850, 100, 100, 100, 0, -400, 0, 900, 0, 0, 0, 0, 0, 0];
    let o = eval_brain(&hungry_on_grass, 0, 1000);
    assert!(o.graze > 400 && o.graze > o.rest, "hungry on grass grazes: {o:?}");

    // 2. Tired at night -> strong rest drive & low speed!
    let tired_night: Inputs = [200, 880, 400, 100, 0, 850, 0, 500, 0, 0, 0, 0, 0, 0];
    let o = eval_brain(&tired_night, 0, 1000);
    assert!(o.rest > 400 && o.speed < 200, "tired at night rests: {o:?}");

    // 3. Full bowel -> strong excrete drive!
    let full_bowel: Inputs = [200, 150, 500, 920, 0, -400, 0, 400, 0, 0, 0, 0, 0, 0];
    let o = eval_brain(&full_bowel, 0, 1000);
    assert!(o.excrete > 400, "full bowel triggers excretion: {o:?}");

    // 4. Receptive adult seeing mate to the right -> turns right & courts!
    let sees_mate_right: Inputs = [150, 150, 400, 100, 850, -400, 0, 400, 800, 750, 0, 0, 0, 0];
    let o = eval_brain(&sees_mate_right, 0, 1000);
    assert!(o.court_follow > 300 && o.turn > 150, "receptive animal steers toward visible mate: {o:?}");

    // 5. Fence feeler on the left -> steers right to stay inside pen!
    let fence_left: Inputs = [300, 150, 300, 100, 0, -400, 0, 300, 0, 0, 0, 0, 1000, 0];
    let o = eval_brain(&fence_left, 0, 1000);
    assert!(o.turn > 300, "left fence feeler turns right: {o:?}");
}

#[test]
fn pasture_pen_grazing_reproduction_products_manure_sensors_and_v111_save() {
    let mut sim = Sim::new(77, 1);
    let y = 80;
    // Build a flat 9×9 grass pasture at y-1 with Wood Fence around perimeter (x in -4..=4, z in -4..=4)
    // and Pasture Gate on the south edge (0, y, 4).
    for z in -5..=5 {
        for x in -5..=5 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..=3 {
                sim.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
        }
    }
    let gate = IVec3::new(0, y, 4);
    for z in -4..=4 {
        for x in -4..=4 {
            let edge = x == -4 || x == 4 || z == -4 || z == 4;
            if edge && (x, z) != (0, 4) {
                sim.world.set_block_anywhere(IVec3::new(x, y, z), WOOD_FENCE);
            }
        }
    }
    sim.world.set_block_anywhere(gate, PASTURE_GATE);
    sim.factory.place(&mut sim.world, PASTURE_GATE, gate, 0, IVec3::new(0, y - 1, 4), 0);
    sim.step();

    let pen = sim.stock.pen_at(gate).expect("pasture gate creates pen");
    assert!(pen.enclosed, "fenced grass paddock is detected as enclosed");
    assert_eq!(pen.grass_cells, 49, "7×7 interior grass cells counted");
    assert_eq!(pen.total_cells, 49);
    let card = pen.card();
    assert!(card.state.starts_with("Empty pen") && card.pct.is_none(), "an empty pen: {}", card.state);

    // Stock a starter Cattle Crate + Wheat feed into the Pasture Gate -> spawns a breeding pair (♂ + ♀)!
    assert_eq!(sim.factory.insert(gate, CATTLE_CRATE, 1), 1);
    assert_eq!(sim.factory.insert(gate, WHEAT, 20), 20);
    for _ in 0..5 {
        sim.step();
    }
    let pen = sim.stock.pen_at(gate).unwrap();
    assert_eq!(pen.species, Some(Species::Cattle));
    assert_eq!(pen.animals.len(), 2, "starter crate spawns a breeding pair");
    assert!(pen.trough_dm_tenths > 0, "wheat feed filled the trough");
    // Its card: the herd, how well fed it is, and milk and beef (`stock/card.rs`).
    let card = pen.card();
    assert!(card.state.starts_with("Cattle · "), "{}", card.state);
    assert!(card.pct.is_some_and(|p| p > 0 && p <= 100), "Condition {:?}", card.pct);
    let yields: Vec<_> = card.yields.iter().map(|y| y.0).collect();
    assert_eq!(yields, [crate::item::MILK], "cattle teach milk before surplus beef");
    assert!(card.render(true).contains("Trough "), "grass and trough are the detail");

    // LOGIC-CTRL PastureCover & HerdCount sensors read real pasture stats!
    let s_grass = IVec3::new(1, y, 4);
    let s_herd = IVec3::new(-1, y, 4);
    sim.factory.place(&mut sim.world, SENSOR, s_grass, 0, IVec3::new(1, y - 1, 4), 0);
    sim.factory.place(&mut sim.world, SENSOR, s_herd, 0, IVec3::new(-1, y - 1, 4), 0);
    sim.factory.configure_sensor(
        s_grass,
        SensorConfig {
            stat: StatKind::PastureCover,
            op: LogicOp::Threshold,
            on_at: 80,
            off_at: 95,
            out_ch: 1,
            in_a: 1,
            in_b: 2,
        },
    );
    sim.factory.configure_sensor(
        s_herd,
        SensorConfig {
            stat: StatKind::HerdCount,
            op: LogicOp::Threshold,
            on_at: 2,
            off_at: 0,
            out_ch: 2,
            in_a: 1,
            in_b: 2,
        },
    );
    sim.step();
    assert!(sim.factory.channels[1], "PastureCover sensor reads initial ~68% <= 80%");
    assert!(sim.factory.channels[2], "HerdCount sensor reads 2 >= 2");

    // Simulate autonomous grazing, excretion, and daily Milk + Manure production over several game days!
    let start_cover = sim.stock.pen_at(gate).unwrap().cover_kg_ha;
    {
        let p = sim.stock.pen_at_mut(gate).unwrap();
        // Make animals hungry & close to each other so they actively graze and mate!
        for a in &mut p.animals {
            a.hunger = 780;
            a.x_mm = 0;
            a.z_mm = 0;
        }
    }
    for _ in 0..120 {
        sim.step();
    }
    let pen = sim.stock.pen_at(gate).unwrap();
    assert!(
        pen.cover_kg_ha < start_cover && pen.cover_kg_ha >= MIN_GRAZE_COVER,
        "grazing lowers pasture cover cleanly"
    );

    // Jump 2 game days forward -> daily production emits Milk & Manure out of the Pasture Gate!
    for d in 1..=3 {
        sim.tick = d * DAY_TICKS + 10;
        sim.step();
    }
    let gate_proc = sim.factory.processor_at(gate, PASTURE_GATE);
    assert!(gate_proc.out.count(MILK) >= 2, "dairy cattle yield Milk daily (got {})", gate_proc.out.count(MILK));
    assert!(gate_proc.side.count(MANURE) >= 1, "livestock yield Farmyard Manure on side port");

    // Manure is accepted by FARM-SOIL as a complete N+P+K fertiliser!
    assert!(crate::farm::is_fertiliser(MANURE));

    // Verify all 4 starter breeding pairs (and NOT slaughter crates) are offered at Harbours!
    for pair in [crate::item::CATTLE_PAIR, crate::item::SHEEP_PAIR, crate::item::PIG_PAIR, crate::item::CHICKEN_PAIR] {
        assert!(sim.settlements.offers(pair), "Harbour offers starter breeding pair {pair:?}");
    }
    for cr in [CATTLE_CRATE, SHEEP_CRATE, PIG_CRATE, CHICKEN_CRATE] {
        assert!(!sim.settlements.offers(cr), "Harbour never sells slaughter crate {cr:?}");
    }
    let _ = (EGGS, WOOL, MAX_COVER_KG_HA, AnimalAction::Graze);

    // Round-trip save preserves all pens, bitset masks, per-block grass cover, animals, and diploid genomes!
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    let mut back = Sim::new(77, 1);
    back.read_state(&mut r).expect("v111 save loads cleanly");
    let before = sim.stock.pen_at(gate).unwrap();
    let after = back.stock.pen_at(gate).unwrap();
    assert_eq!(before.animals, after.animals, "every autonomous animal & diploid genome round-trips bit-exact");
    assert_eq!(before.mask, after.mask, "pasture O(1) cell bitset round-trips bit-exact");
    assert_eq!((before.cover_kg_ha, &before.cover), (after.cover_kg_ha, &after.cover));

    // Breaking a fence block unseals the pasture immediately (event-driven)!
    sim.world.set_block_anywhere(IVec3::new(4, y, 0), AIR);
    sim.stock.block_changed(&mut sim.world, IVec3::new(4, y, 0));
    assert!(!sim.stock.pen_at(gate).unwrap().enclosed, "breaking a fence block opens the pasture");
}

#[test]
fn food_dairy_and_abattoir_chains_feed_towns_pastures_soil_and_fuel() {
    use crate::block::{ABATTOIR, COAL_ORE, DAIRY, GENERATOR, POLE};
    use crate::item::{ANIMAL_FAT, BEEF, BONE_MEAL, BUTTER, CHEESE, PORK, WHEY};
    use crate::recipes::burn_time;

    let mut sim = Sim::new(77, 1);
    let y = 80;
    let gen = IVec3::new(0, y, 0);
    let pole = IVec3::new(3, y, 0);
    let dairy = IVec3::new(6, y, 0);
    let abattoir = IVec3::new(6, y, 4);

    sim.factory.place(&mut sim.world, GENERATOR, gen, 0, IVec3::new(0, y - 1, 0), 0);
    sim.factory.insert(gen, COAL_ORE.into(), 64);
    sim.factory.place(&mut sim.world, POLE, pole, 0, IVec3::new(3, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, DAIRY, dairy, 0, IVec3::new(6, y - 1, 0), 0);
    sim.factory.place(&mut sim.world, ABATTOIR, abattoir, 0, IVec3::new(6, y - 1, 4), 0);

    // 20 Milk -> 2 Cheese + 1 Butter (front) + 6 Whey (side): no recipe to pick, the Dairy splits it all.
    assert_eq!(sim.factory.insert(dairy, MILK, 20), 20);
    // A Cattle Crate, then a Pig Crate, into the Abattoir.
    assert_eq!(sim.factory.insert(abattoir, CATTLE_CRATE, 1), 1);

    for _ in 0..600 {
        sim.step();
    }
    let dp = sim.factory.processor_at(dairy, DAIRY);
    assert_eq!((dp.out.count(CHEESE), dp.out.count(BUTTER)), (2, 1), "20 Milk -> 2 Cheese + 1 Butter out the front");
    assert_eq!(dp.side.count(WHEY), 6, "20 Milk -> 6 Whey out the side");

    let ap = sim.factory.processor_at(abattoir, ABATTOIR);
    assert_eq!((ap.out.count(BEEF), ap.out.count(ANIMAL_FAT)), (56, 8), "1 Cattle Crate -> 56 Beef + 8 Animal Fat");
    assert_eq!(ap.side.count(BONE_MEAL), 6, "1 Cattle Crate -> 6 Bone Meal out the side");

    // Any animal: a Pig Crate gives its own meat and the same generic fat and bone meal.
    assert_eq!(sim.factory.insert(abattoir, PIG_CRATE, 1), 1);
    for _ in 0..450 {
        sim.step();
    }
    let ap = sim.factory.processor_at(abattoir, ABATTOIR);
    assert_eq!((ap.out.count(PORK), ap.out.count(ANIMAL_FAT)), (16, 14), "Pig Crate -> 16 Pork + 6 more Animal Fat");
    assert_eq!(ap.side.count(BONE_MEAL), 8);

    // Every output feeds a lasting want (D-010):
    assert!(crate::stock::is_feed_item(WHEY), "Whey feeds livestock troughs");
    assert!(crate::farm::is_fertiliser(BONE_MEAL), "Bone Meal supplies P fertiliser");
    assert!(burn_time(ANIMAL_FAT).is_some_and(|t| t > 4.0), "Animal Fat burns as fuel");
    // Towns eat Cheese, Butter, meat and fat once produced: each turns on the macro it is rich in (FOOD-MACROS).
    for item in [CHEESE, BUTTER, BEEF, PORK, ANIMAL_FAT] {
        let eaten = (0..4u8).any(|k| crate::settlements::food_need(k, 2, |i| i == item) != [0; 3]);
        assert!(eaten, "{item:?} is eaten by towns");
    }
}

#[test]
fn animals_push_each_other_aside_without_overlapping() {
    use crate::stock::collide::{gap_mm, resolve_pen_collisions};
    use crate::stock::genetics::Genome;
    use crate::stock::{Animal, Species};

    let mut rng = 0xCAFE_BABEu64;
    let mut animals: Vec<Animal> = (1..=12)
        .map(|id| {
            let g = Genome::founder(Species::Cattle, &mut rng);
            let yaw = (id as i32 * 811) % 6283;
            Animal::new(id, Species::Cattle, id % 2 == 0, 5_500, 80_000, 5_500, yaw, 200_000, 0, g)
        })
        .collect();
    let contains = |x: i32, z: i32| (0..12).contains(&x) && (0..12).contains(&z);
    for _ in 0..40 {
        resolve_pen_collisions(&mut animals, contains);
    }
    for i in 0..animals.len() {
        for j in (i + 1)..animals.len() {
            let gap = gap_mm(&animals[i], &animals[j]);
            assert!(gap >= -5, "animals {i} & {j} still overlap by {}mm", -gap);
        }
    }
}

#[test]
fn cattle_stand_flank_to_flank_and_nose_to_rump() {
    use crate::stock::collide::{body_of, body_radius_mm, resolve_pen_collisions};
    use crate::stock::genetics::Genome;
    use crate::stock::{Animal, Species};

    // Adult cows (well past maturity) of one genome, so every cow is the same size.
    let g = Genome::founder(Species::Cattle, &mut 0x5EED_C0DEu64);
    let cow = |id: u32, x: i32, z: i32| Animal::new(id, Species::Cattle, false, x, 80_000, z, 0, 50_000_000, 0, g);
    let body = body_of(&cow(9, 0, 0));
    let length = body.front.0 - body.rear.0 + 2 * body.r;
    assert!((1_150..1_700).contains(&length), "an adult cow's barrel is about 1.4 m long: {length} mm");
    let contains = |x: i32, z: i32| (0..20).contains(&x) && (0..20).contains(&z);

    // Side by side, a barrel's width apart plus a hand: nothing pushes them (the old round body kept 1.5 m).
    let width = body_radius_mm(&cow(9, 0, 0)) * 2;
    let mut pair = vec![cow(1, 10_000, 10_000), cow(2, 10_000, 10_000 + width + 60)];
    let before = (pair[0].z_mm, pair[1].z_mm);
    resolve_pen_collisions(&mut pair, contains);
    assert_eq!((pair[0].z_mm, pair[1].z_mm), before, "cows a hand apart stay put");
    assert!(pair[1].z_mm - pair[0].z_mm < 900, "flank to flank under 0.9 m centre to centre");

    // Overlapping side by side: pushed apart only until the coats touch.
    let mut pair = vec![cow(1, 10_000, 10_000), cow(2, 10_000, 10_300)];
    for _ in 0..10 {
        resolve_pen_collisions(&mut pair, contains);
    }
    let apart = pair[1].z_mm - pair[0].z_mm;
    assert!((width - 10..width + 60).contains(&apart), "settle touching: {apart} mm vs width {width} mm");

    // In a line, one behind the other: the follower's centre ends one barrel length back, nose to rump.
    let mut line = vec![cow(1, 10_000, 10_000), cow(2, 9_400, 10_000)];
    for _ in 0..10 {
        resolve_pen_collisions(&mut line, contains);
    }
    let gap = line[0].x_mm - line[1].x_mm;
    assert!((length - 10..length + 60).contains(&gap), "nose to rump {gap} mm vs barrel {length} mm");
}

/// Builds an enclosed 7×7 grass paddock at `(ox, y, oz)` with a Pasture Gate on its north edge.
fn build_paddock(sim: &mut Sim, ox: i32, y: i32, oz: i32) -> IVec3 {
    for x in ox..=ox + 6 {
        for z in oz..=oz + 6 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            let edge = x == ox || x == ox + 6 || z == oz || z == oz + 6;
            sim.world.set_block_anywhere(IVec3::new(x, y, z), if edge { WOOD_FENCE } else { AIR });
            sim.world.set_block_anywhere(IVec3::new(x, y + 1, z), AIR);
        }
    }
    let gate = IVec3::new(ox + 3, y, oz);
    sim.world.set_block_anywhere(gate, PASTURE_GATE);
    sim.factory.place(&mut sim.world, PASTURE_GATE, gate, 0, gate - IVec3::new(0, 1, 0), 0);
    gate
}

/// Places a Harbour camp at `at` that never stalls on upkeep unless `stalled` is set.
fn place_harbour(sim: &mut Sim, at: IVec3) {
    use crate::block::TOWN_DEPOT;
    use crate::settlements::{Town, HARBOUR};
    sim.factory.place(&mut sim.world, TOWN_DEPOT, at, 0, at - IVec3::new(0, 1, 0), 0);
    let mut t = Town::new(at, HARBOUR);
    (t.built, t.planned, t.due) = (1, 1, u64::MAX);
    t.delivered = vec![0; t.order().len()];
    sim.settlements.towns.push(t);
}

#[test]
fn stock_trade_protects_harbour_contracts_founders_and_pasture_economy() {
    use crate::action::Action;
    use crate::block::{ABATTOIR, LOG, RECYCLER, STONE};
    use crate::item::{ItemId, CATTLE_PAIR, CHICKEN_PAIR, PIG_PAIR, SHEEP_PAIR};
    use crate::sim::PlayerId;

    let mut sim = Sim::new(77, 2);
    sim.factory.research.complete_all();
    let y = 120;
    let h1 = IVec3::new(3000, y, -3000);
    let h2 = IVec3::new(3400, y, -3000);
    place_harbour(&mut sim, h1);
    place_harbour(&mut sim, h2);
    let abattoir = IVec3::new(20, y, 0);
    let recycler = IVec3::new(26, y, 0);
    sim.factory.place(&mut sim.world, ABATTOIR, abattoir, 0, abattoir - IVec3::new(0, 1, 0), 0);
    sim.factory.place(&mut sim.world, RECYCLER, recycler, 0, recycler - IVec3::new(0, 1, 0), 0);

    // 1. Stone and logs cannot turn starter pairs into meat or coins: Abattoir and Recycler reject every breeding pair.
    for pair in [CATTLE_PAIR, SHEEP_PAIR, PIG_PAIR, CHICKEN_PAIR] {
        assert_eq!(sim.factory.insert(abattoir, pair, 1), 0, "Abattoir rejects starter pair {pair:?}");
        assert_eq!(sim.factory.insert(recycler, pair, 1), 0, "Recycler rejects starter pair {pair:?}");
    }

    // Without an empty enclosed pen, starter pair orders are refused.
    sim.apply(PlayerId(0), Action::SetHarbourProduct { pos: h1, item: CATTLE_PAIR });
    assert_eq!(sim.settlements.towns[0].product, ItemId::NONE, "needs an empty enclosed gate first");

    // Build an enclosed gate for Cattle, plus an unrelated full Sheep pen.
    let gate_cattle = build_paddock(&mut sim, 0, y, 0);
    let gate_sheep = build_paddock(&mut sim, 40, y, 0);
    sim.step();
    assert!(sim.stock.pen_at(gate_sheep).unwrap().enclosed);
    // Stock sheep pen directly via transport crate (existing crate route still works!).
    assert_eq!(sim.factory.insert(gate_sheep, SHEEP_CRATE, 1), 1);
    sim.step();
    assert_eq!(sim.stock.pen_at(gate_sheep).unwrap().animals.len(), 2);

    // Unrelated full sheep pen does NOT block ordering Cattle for the empty gate, AND blocks Sheep starter pair!
    sim.apply(PlayerId(0), Action::SetHarbourProduct { pos: h1, item: SHEEP_PAIR });
    assert_eq!(sim.settlements.towns[0].product, ItemId::NONE, "Sheep herd already exists");
    sim.apply(PlayerId(0), Action::SetHarbourProduct { pos: h1, item: CATTLE_PAIR });
    assert_eq!(sim.settlements.towns[0].product, CATTLE_PAIR, "Cattle starter pair accepted");

    // Two players ordering at two harbours simultaneously: second harbour refused!
    let p2 = PlayerId(1);
    sim.apply(p2, Action::Join { key: 99 });
    sim.apply(p2, Action::SetHarbourProduct { pos: h2, item: CATTLE_PAIR });
    assert_eq!(sim.settlements.towns[1].product, ItemId::NONE, "duplicate concurrent harbour order refused");

    // Pay halfway (4 stone, 2 logs), save & reload mid-delivery -> preserves paid progress!
    sim.step();
    assert_eq!(sim.factory.insert(h1, ItemId::block(STONE), 4), 4);
    assert_eq!(sim.factory.insert(h1, ItemId::block(LOG), 2), 2);
    for _ in 0..720 {
        sim.step();
    }
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(77, 2);
    let mut reader = ByteReader::new(&w.bytes);
    reader.version = crate::save::SAVE_VERSION;
    back.read_state(&mut reader).expect("reload mid-delivery");
    assert_eq!(back.settlements.towns[0].product, CATTLE_PAIR);
    let sim = &mut back;
    sim.step(); // sync depot wants after reload

    // Finish paying the remaining 4 logs; contract delivers ONE pair and stops!
    assert_eq!(sim.factory.insert(h1, ItemId::block(LOG), 4), 4);
    for _ in 0..2000 {
        sim.step();
    }
    assert_eq!(sim.settlements.towns[0].product, ItemId::NONE, "starter contract stops after one breeding pair");
    let (_, out) = sim.factory.depot_perk(h1).unwrap();
    assert_eq!(out.count(CATTLE_PAIR), 1, "delivered exactly one Cattle Breeding Pair");

    // Repeated order while pair sits undelivered in harbour output -> refused!
    sim.apply(PlayerId(0), Action::SetHarbourProduct { pos: h1, item: CATTLE_PAIR });
    assert_eq!(sim.settlements.towns[0].product, ItemId::NONE, "undelivered pair blocks repeat order");

    // Non-empty gate refuses starter pair (preserving it in input); empty enclosed gate accepts it!
    let mut took = 0;
    sim.factory.take_contents(h1, |it, n| {
        if it == CATTLE_PAIR {
            took += n;
            n
        } else {
            0
        }
    });
    assert_eq!(took, 1);
    assert_eq!(sim.factory.insert(gate_sheep, CATTLE_PAIR, 1), 1);
    sim.step();
    assert_eq!(sim.stock.pen_at(gate_sheep).unwrap().animals.len(), 2, "wrong/non-empty pen refuses starter pair");
    assert_eq!(sim.factory.processor_at(gate_sheep, PASTURE_GATE).input.count(CATTLE_PAIR), 1, "preserved undelivered");
    // Take the refused pair back out of the sheep gate and move it to the empty cattle gate.
    sim.factory.processor_at_mut(gate_sheep, PASTURE_GATE).input.remove(CATTLE_PAIR, 1);

    assert_eq!(sim.factory.insert(gate_cattle, CATTLE_PAIR, 1), 1);
    sim.step();
    assert_eq!(sim.stock.pen_at(gate_cattle).unwrap().animals.len(), 2, "empty enclosed gate accepts starter pair");

    // Healthy starting cow gives milk by the very next 2-minute collection, and card teaches milk/manure before Abattoir.
    let card = sim.stock.pen_at(gate_cattle).unwrap().card();
    assert!(card.yields.iter().any(|&(it, _)| it == MILK), "card shows Milk yield");
    assert!(!card.yields.iter().any(|&(it, _)| it == crate::item::BEEF), "no Abattoir prompt before surplus exists");
    let next_col = (sim.tick / (DAY_TICKS / 10) + 1) * (DAY_TICKS / 10);
    sim.tick = next_col;
    sim.step();
    assert!(
        sim.factory.processor_at(gate_cattle, PASTURE_GATE).out.count(MILK) >= 1,
        "healthy starting cow gives milk by next collection"
    );

    // 2. Founder protection & genuine surplus relocation to a new paddock!
    {
        let pen = sim.stock.pen_at_mut(gate_cattle).unwrap();
        // Founders have mother_id == 0. Even if target_head == 0, founders are never crated.
        let mut out = super::PenOutput::default();
        pen.step(&sim.world, &sim.atmosphere, sim.tick + 1, true);
        assert_eq!(pen.animals.len(), 2, "founders protected");
        // Add a pregnant female offspring + one male offspring -> pregnancy protects her!
        let mature_age = u64::from(Species::Cattle.spec().mature_days) * DAY_TICKS;
        let g = pen.animals[0].genome;
        let mut fem_off = super::Animal::new(10, Species::Cattle, false, 3500, y * 1000, 3500, 0, mature_age, 1, g);
        fem_off.gestation_ticks = 1000;
        let male_off = super::Animal::new(11, Species::Cattle, true, 3500, y * 1000, 3500, 0, mature_age, 1, g);
        pen.animals.push(fem_off);
        pen.animals.push(male_off);
        let _ = &mut out;
    }
    sim.tick = (sim.tick / (DAY_TICKS / 10) + 1) * (DAY_TICKS / 10);
    sim.step();
    assert_eq!(sim.stock.pen_at(gate_cattle).unwrap().animals.len(), 4, "pregnant female protected from crating");

    // Clear pregnancy (with cooldown so they don't re-mate on the same tick), block output -> herd stays intact;
    // free output -> genuine pen-born surplus crates out!
    {
        let pen = sim.stock.pen_at_mut(gate_cattle).unwrap();
        pen.animals[2].gestation_ticks = 0;
        pen.animals[2].repro_cooldown = 10_000;
        let blocked =
            pen.step(&sim.world, &sim.atmosphere, (sim.tick / (DAY_TICKS / 10) + 1) * (DAY_TICKS / 10), false);
        assert_eq!(blocked.crate_count, 0, "blocked belt leaves herd intact");
        assert_eq!(pen.animals.len(), 4);
        let freed = pen.step(&sim.world, &sim.atmosphere, (sim.tick / (DAY_TICKS / 10) + 2) * (DAY_TICKS / 10), true);
        assert_eq!((freed.crate_item, freed.crate_count), (CATTLE_CRATE, 1), "pen-born surplus crates out");
        assert_eq!(pen.animals.len(), 2, "founders remain");
        assert!(pen.animals.iter().all(|a| a.mother_id == 0), "only founders left");
    }

    // Relocate surplus crate to a brand-new paddock!
    let gate_new = build_paddock(sim, 80, y, 0);
    sim.step();
    assert_eq!(sim.factory.insert(gate_new, CATTLE_CRATE, 1), 1);
    sim.step();
    assert_eq!(sim.stock.pen_at(gate_new).unwrap().animals.len(), 2, "surplus crate stocks a new paddock");

    // 3. Lost herd replacement during a harbour shortage!
    sim.stock.remove_pen(gate_cattle);
    sim.stock.remove_pen(gate_new);
    let gate_replace = build_paddock(sim, 120, y, 0);
    sim.step();
    sim.settlements.towns[0].stalled = true; // shortage!
    sim.apply(PlayerId(0), Action::SetHarbourProduct { pos: h1, item: CATTLE_PAIR });
    assert_eq!(sim.settlements.towns[0].product, CATTLE_PAIR, "replacement after lost herd works during shortages");
    let _ = gate_replace;

    // 4. Fence gap preview diagnoses an open fence block!
    let gap_pos = IVec3::new(121, y, 0);
    sim.world.set_block_anywhere(gap_pos, AIR);
    sim.stock.block_changed(&mut sim.world, gap_pos);
    let open_pen = sim.stock.pen_at(gate_replace).unwrap();
    assert!(!open_pen.enclosed);
    assert!(open_pen.gap.is_some(), "diagnoses fence gap cell");
    assert!(open_pen.card().state.contains("Fence gap"), "card previews fence gap: {}", open_pen.card().state);
}
