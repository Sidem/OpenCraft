use super::*;

mod district;
mod pull;
mod verify;
use crate::item::{BEEF, BONE_MEAL, BRAN, CHICKEN, FISHMEAL, MUTTON, PORK, WHEY};
use crate::recipes::{Category, MACHINE_RECIPES};

const CARBS: usize = 0;
const FAT: usize = 1;
const PROTEIN: usize = 2;

/// Food-machine outputs that are not eaten: what goes back to the farm.
const NOT_FOOD: [ItemId; 4] = [BRAN, WHEY, BONE_MEAL, FISHMEAL];

#[test]
fn every_food_has_one_sane_row_and_every_food_machine_output_is_sorted() {
    for (i, f) in FOODS.iter().enumerate() {
        assert!(f.kg > 0, "{:?} weighs nothing", f.item);
        assert!(f.g_per_kg.iter().sum::<u64>() <= 1000, "{:?} is more than its own mass", f.item);
        assert!(kcal(f.item).iter().sum::<u64>() > 0, "{:?} carries no energy", f.item);
        assert!(FOODS[..i].iter().all(|g| g.item != f.item), "{:?} has two rows", f.item);
    }
    for r in MACHINE_RECIPES.iter().filter(|r| SORTING.contains(&r.category)) {
        for &(item, _) in r.outputs {
            assert!(food(item).is_some() || NOT_FOOD.contains(&item), "{item:?} from a food machine is not sorted");
        }
    }
    for item in [MILK, EGGS, POTATO].into_iter().chain(crate::fish::rod::CAUGHT) {
        assert!(food(item).is_some(), "{item:?} is eaten as it comes, so it needs a row");
    }
}

#[test]
fn shares_follow_real_energy() {
    // Flour: 760 g carbs, 10 g fat, 100 g protein a kg -> 3,040 + 90 + 400 kcal.
    assert_eq!(shares(FLOUR), [861, 25, 113]);
    assert_eq!(shares(VEG_OIL), [0, 1000, 0]);
    assert_eq!(shares(WHITE_FISH)[PROTEIN], 919);
    assert_eq!(shares(crate::item::WHEAT), [0; 3], "grain is milled before it is eaten");
    assert_eq!(kcal(FLOUR), [30_400, 900, 4_000]);
}

#[test]
fn a_macro_counts_once_a_rich_enough_food_is_made_and_the_total_stays() {
    let river = [60, 25, 15];
    assert_eq!(diet(1000, river, |_| false), [0; 3], "nothing made: no food asked");
    // Flour is 86% carbs but only 3% fat and 11% protein: below the 25% and 15% a river town eats.
    assert_eq!(diet(1000, river, |i| i == FLOUR), [1000, 0, 0], "flour alone: all the energy as carbs");
    let with_butter = diet(1000, river, |i| i == FLOUR || i == BUTTER);
    assert_eq!(with_butter, [1000 * 60 / 85, 1000 * 25 / 85, 0], "butter turns on fat, still the whole budget");
    assert_eq!(diet(1000, river, |_| true), [600, 250, 150], "everything made: the kind's own mix");
}

#[test]
fn cover_takes_the_purest_rich_enough_food_for_each_short_macro() {
    let held = |i: ItemId| if i == FLOUR || i == WHITE_FISH || i == VEG_OIL { 1000 } else { 0 };
    let need = [0, 0, 36_000];
    let (eat, fed) = cover(held, need);
    assert_eq!(eat, vec![(WHITE_FISH, 17)], "protein comes from fish, not flour (17 cod at 2,160 kcal of protein)");
    assert_eq!(fed, 1000);

    let need = [100_000, 30_000, 40_000];
    let (eat, fed) = cover(held, need);
    let mut got = [0u64; 3];
    for &(item, n) in &eat {
        assert!(n <= held(item));
        (0..3).for_each(|m| got[m] += kcal(item)[m] * u64::from(n));
    }
    assert!((0..3).all(|m| got[m] >= need[m]) && fed == 1000, "{got:?} covers {need:?}");
    assert!(got[CARBS] < need[CARBS] + kcal(FLOUR)[CARBS], "no more flour than the carbs need");
}

#[test]
fn cover_meets_what_it_can_and_says_how_much() {
    let held = |i: ItemId| match i {
        i if i == FLOUR => 100,
        i if i == VEG_OIL => 100,
        i if i == WHITE_FISH => 2,
        _ => 0,
    };
    // Far more protein than two cod hold: carbs and fat are met, protein only by the two cod.
    let need = [50_000, 20_000, 500_000];
    let (eat, fed) = cover(held, need);
    assert!(eat.contains(&(WHITE_FISH, 2)), "{eat:?}");
    // Carbs and fat are met; protein is what the two cod and the flour eaten for carbs hold.
    let protein: u64 = eat.iter().map(|&(i, n)| kcal(i)[PROTEIN] * u64::from(n)).sum();
    assert!(protein < 500_000);
    assert_eq!(fed, (50_000 + 20_000 + protein) * 1000 / 570_000);
    // Flour is no protein food (a tenth of its energy, the need asks most of it): it is not eaten for protein.
    assert!(eat.iter().all(|l| l.0 != FLOUR || u64::from(l.1) * kcal(FLOUR)[CARBS] < 50_000 + kcal(FLOUR)[CARBS]));
    assert_eq!(cover(|_| 0, [0, 1, 0]), (Vec::new(), 0));
    assert_eq!(cover(|_| 0, [0; 3]), (Vec::new(), 0), "nothing needed: nothing taken");
}
/// The symmetry lint (`FOOD-SYM`, `docs/specs/archive/food.md` section 2): each food processor takes every raw good of its
/// source and nothing else, and splits it into the same four slots: Carbs, Fat, Protein, then what goes back to the
/// farm, always last (it leaves by the side). Fat and the farm slot are one generic item per building; a food in a
/// slot is richest in that slot's macro.
#[test]
fn every_processor_takes_its_whole_source_and_fills_the_same_four_slots() {
    use crate::item::{ANIMAL_FAT, CHEESE, VEG_PROTEIN};
    let crops: Vec<ItemId> = crate::farm::crops::CROPS.iter().map(|c| c.item).collect();
    let animals: Vec<ItemId> = crate::stock::species::SPECIES.iter().map(|s| s.crate_item).collect();
    /// A processor, the raw goods of its source, and what fills each of its four slots.
    type Slots = (Category, Vec<ItemId>, [&'static [ItemId]; 4]);
    let fish = crate::fish::rod::CAUGHT.to_vec();
    let slots: [Slots; 4] = [
        (Category::Milling, crops, [&[FLOUR], &[VEG_OIL], &[VEG_PROTEIN], &[BRAN]]),
        (Category::Dairy, vec![MILK], [&[], &[BUTTER], &[CHEESE], &[WHEY]]),
        (Category::Abattoir, animals, [&[], &[ANIMAL_FAT], &[BEEF, MUTTON, PORK, CHICKEN], &[BONE_MEAL]]),
        (Category::Filleting, fish, [&[], &[FISH_OIL], &[FISH_FILLET], &[FISHMEAL]]),
    ];
    assert_eq!(SORTING.to_vec(), slots.iter().map(|p| p.0).collect::<Vec<_>>(), "one row a processor");
    for (category, source, slot) in &slots {
        assert!(slot[1].len() <= 1 && slot[3].len() == 1, "{category:?}: one fat and one farm item");
        for (m, items) in slot.iter().take(3).enumerate() {
            for &item in *items {
                let s = shares(item);
                assert!((0..3).all(|o| s[m] >= s[o]), "{item:?} is richest in the macro of its slot ({s:?})");
            }
        }
        let rows: Vec<_> = MACHINE_RECIPES.iter().filter(|r| r.category == *category).collect();
        for raw in source {
            assert!(rows.iter().any(|r| r.inputs[0].0 == *raw), "{category:?} takes {raw:?}");
        }
        for r in rows {
            assert!(r.inputs.len() == 1 && source.contains(&r.inputs[0].0), "{category:?} takes only its source");
            let mut used = [false; 4];
            for (k, &(item, _)) in r.outputs.iter().enumerate() {
                let s = (0..4).find(|&s| slot[s].contains(&item)).unwrap_or_else(|| panic!("{item:?} has no slot"));
                assert!(!used[s], "{:?}: two outputs in one slot", r.inputs[0].0);
                used[s] = true;
                assert_eq!(s == 3, k + 1 == r.outputs.len(), "{item:?}: the farm item is the last output");
            }
            assert!(used[3], "{:?} gives something back to the farm", r.inputs[0].0);
        }
    }
}

/// The card shape every food source shares (`food/card.rs`): status, one bar, yields, then a key chip for the detail,
/// which shows as chips instead while crouching.
#[test]
fn a_source_card_shows_one_bar_and_its_yields_and_details_on_crouch() {
    use super::card::SourceCard;
    let card = SourceCard {
        state: "Wheat · 40%".to_string(),
        tone: "ok",
        health: "Fertility",
        pct: Some(30),
        yields: vec![(crate::item::WHEAT, 12)],
        detail: vec!["N 30%".to_string()],
        action: None,
    };
    let kinds = |s: &str| s.lines().map(|l| l.split('|').next().unwrap_or("").to_string()).collect::<Vec<_>>();
    let shown = card.render(false);
    assert_eq!(kinds(&shown), ["@status", "@bar", "@items", "\tHold Ctrl=Details"], "{shown}");
    assert!(shown.contains("@bar|Fertility|30|100|30%|err"), "30% is poor: {shown}");
    let crouched = card.render(true);
    assert_eq!(kinds(&crouched), ["@status", "@bar", "@items", "@stats"], "{crouched}");
    let empty = SourceCard { pct: None, yields: Vec::new(), detail: Vec::new(), ..card };
    assert_eq!(kinds(&empty.render(false)), ["@status", "@bar"], "nothing to measure: an empty bar, no chips");
    let ripe = SourceCard { action: Some("Harvest"), ..empty };
    assert!(ripe.render(false).ends_with("\tRMB=Harvest"), "a right click's job is a key chip");
}

/// The Fish House against the ledger (`docs/specs/fish.md` section 2): every output is the nearest whole item to the
/// real split of its batch, and a batch fits the one stack of a fish the machine holds.
#[test]
fn the_fish_house_splits_fish_as_the_ledger_says() {
    /// Fishmeal from a tonne of offal, and oil from a tonne of white-fish offal (IFFO), in per mille.
    const MEAL: u64 = 225;
    const LIVER_OIL: u64 = 48;
    const MEAL_KG: u64 = 10;
    // Whole fish and its fillet share, in per mille.
    for (fish, edible) in [(WHITE_FISH, 400), (OILY_FISH, 500)] {
        let r = MACHINE_RECIPES.iter().find(|r| r.category == Category::Filleting && r.inputs[0].0 == fish).unwrap();
        let n = r.inputs[0].1;
        assert!(n <= crate::item::stack_size(fish), "{n} fish fit one slot");
        let grams =
            |item: ItemId, kg: u64| 1000 * kg * r.outputs.iter().find(|o| o.0 == item).map_or(0, |o| u64::from(o.1));
        let (whole, fillet) = (food(fish).unwrap(), food(FISH_FILLET).unwrap());
        let batch = u64::from(n) * whole.kg * 1000;
        let offal = batch * (1000 - edible) / 1000;
        // A lean fish's oil is its liver's; an oily one's is the fat its lean fillets leave.
        let fat =
            (batch * whole.g_per_kg[FAT] - (batch - offal) * fillet.g_per_kg[FAT].min(whole.g_per_kg[FAT])) / 1000;
        let oil = fat.max(offal * LIVER_OIL / 1000);
        let oil_kg = food(FISH_OIL).unwrap().kg;
        for (item, kg, want) in
            [(FISH_FILLET, fillet.kg, batch - offal), (FISH_OIL, oil_kg, oil), (FISHMEAL, MEAL_KG, offal * MEAL / 1000)]
        {
            let got = grams(item, kg);
            assert!(
                got > 0 && got.abs_diff(want) <= kg * 500,
                "{fish:?}: {got} g of {item:?}, the ledger says {want} g"
            );
        }
        let out = grams(FISH_FILLET, fillet.kg) + grams(FISH_OIL, oil_kg) + grams(FISHMEAL, MEAL_KG);
        assert!(out < batch, "{fish:?}: {out} g out of {batch} g; the rest is water");
    }
}

/// A Fish House on power: any whole fish, no recipe to pick, the meal out of the side; what it makes is wanted (D-010).
#[test]
fn a_fish_house_splits_both_fish_and_everything_it_makes_is_wanted() {
    use crate::block::{COAL_ORE, FISH_HOUSE, GENERATOR, POLE};
    use crate::math::IVec3;
    let mut sim = crate::sim::Sim::new(77, 1);
    let (gen, pole, house) = (IVec3::new(0, 80, 0), IVec3::new(3, 80, 0), IVec3::new(6, 80, 0));
    for (block, at) in [(GENERATOR, gen), (POLE, pole), (FISH_HOUSE, house)] {
        sim.factory.place(&mut sim.world, block, at, 0, at - IVec3::new(0, 1, 0), 0);
    }
    sim.factory.insert(gen, COAL_ORE.into(), 64);
    assert_eq!(sim.factory.insert(house, FLOUR, 1), 0, "only fish");
    assert_eq!((sim.factory.insert(house, WHITE_FISH, 50), sim.factory.insert(house, OILY_FISH, 60)), (50, 60));
    for _ in 0..1000 {
        sim.step();
    }
    let p = sim.factory.processor_at(house, FISH_HOUSE);
    assert_eq!((p.out.count(FISH_FILLET), p.out.count(FISH_OIL)), (9, 2), "fillet and oil out the front");
    assert_eq!((p.side.count(FISHMEAL), p.out.count(FISHMEAL)), (3, 0), "fishmeal out the side");

    assert!(crate::farm::is_fertiliser(FISHMEAL));
    assert!(crate::recipes::burn_time(FISH_OIL).is_some());
    for item in [FISH_FILLET, FISH_OIL] {
        let eaten = (0..4u8).all(|k| crate::settlements::food_need(k, 2, |i| i == item) != [0; 3]);
        assert!(eaten, "{item:?} feeds every kind of town");
    }
}

/// `MEAL-STOVE`: explicit player-food whitelist — raw ingredients and town-macro inputs cannot be eaten,
/// and ready-to-eat portions match the spec (`FOOD-RETUNE`: a full stomach is one day, snack a quarter, meal half,
/// mixed meal three quarters).
#[test]
fn player_food_whitelist_excludes_raw_ingredients_and_uses_exact_portions() {
    use crate::item::{ANIMAL_FAT, CHERRIES, MIXED_MEAL, PACKED_MEAL, SOYBEANS, VEG_PROTEIN, WHEAT};
    assert_eq!(PLAYER_FOODS.len(), 5);
    assert_eq!(satiety_ticks(CHERRIES), SNACK_TICKS);
    assert_eq!(satiety_ticks(crate::item::COCONUT), SNACK_TICKS);
    assert_eq!(satiety_ticks(CHEESE), SNACK_TICKS);
    assert_eq!(satiety_ticks(PACKED_MEAL), MEAL_TICKS);
    assert_eq!(satiety_ticks(MIXED_MEAL), MIXED_MEAL_TICKS);
    let meal: &PlayerFood = player_food(PACKED_MEAL).unwrap();
    assert_eq!(player_food(CHERRIES).unwrap().kind.ticks(), SNACK_TICKS);
    assert_eq!(meal.kind, PortionKind::Ordinary);
    assert_eq!(meal.kind.ticks(), MEAL_TICKS);
    assert_eq!(player_food(MIXED_MEAL).unwrap().kind.ticks(), MIXED_MEAL_TICKS);
    assert_eq!((SNACK_TICKS, MEAL_TICKS, MIXED_MEAL_TICKS, MAX_SATIETY), (18_000, 36_000, 54_000, 72_000));

    // Never infer edibility from town macros: raw crops, flour, raw meat, raw fish, milk, eggs, butter, oils are not edible.
    for raw in [
        POTATO,
        WHEAT,
        SOYBEANS,
        FLOUR,
        VEG_OIL,
        VEG_PROTEIN,
        MILK,
        EGGS,
        BUTTER,
        BEEF,
        MUTTON,
        PORK,
        CHICKEN,
        ANIMAL_FAT,
        WHITE_FISH,
        OILY_FISH,
        FISH_FILLET,
        FISH_OIL,
        BRAN,
        WHEY,
        BONE_MEAL,
        FISHMEAL,
    ] {
        assert!(!is_edible(raw), "{raw:?} must not be directly edible");
        assert_eq!(satiety_ticks(raw), 0);
    }

    // Cooked meals are kept out of town food macros until audited (`MEAL-STOVE`); raw tree fruit is a town food,
    // cherries for Carbs and the coconut for Fat (`FRUIT`, D-076).
    for player_only in [PACKED_MEAL, MIXED_MEAL] {
        assert!(food(player_only).is_none(), "{player_only:?} must stay out of town FOODS");
    }
    let richest = |item| (0..3).max_by_key(|&m| shares(item)[m]).unwrap();
    assert_eq!((richest(CHERRIES), richest(crate::item::COCONUT)), (0, 1), "cherries are Carbs, the coconut Fat");
}

/// `MEAL-STOVE`: every cooking recipe outputs an edible meal, scales conservatively with input energy (zero duplication),
/// and includes a plant-only mixed meal option.
#[test]
fn cooking_recipes_never_duplicate_food_energy_and_include_plant_mixed_meals() {
    use crate::item::{MIXED_MEAL, PACKED_MEAL, SOYBEANS, VEG_PROTEIN};
    let cooking: Vec<_> = MACHINE_RECIPES.iter().filter(|r| r.category == Category::Cooking).collect();
    assert!(!cooking.is_empty());

    // Potato starter recipe: 1 potato -> 2 packed meals in 10 s (20 minutes of food).
    let potato_row = &MACHINE_RECIPES[crate::recipes::COOK_POTATO_ROW as usize];
    assert_eq!(potato_row.category, Category::Cooking);
    assert_eq!(potato_row.inputs, &[(POTATO, 1)]);
    assert_eq!(potato_row.outputs, &[(PACKED_MEAL, 2)]);
    assert_eq!(potato_row.seconds, 10.0);

    // Plant-only mixed meal options exist (Flour + Veg Protein, Potato + Soybeans).
    assert!(cooking.iter().any(|r| { r.outputs[0].0 == MIXED_MEAL && r.inputs == [(FLOUR, 1), (VEG_PROTEIN, 1)] }));
    assert!(cooking.iter().any(|r| { r.outputs[0].0 == MIXED_MEAL && r.inputs == [(POTATO, 1), (SOYBEANS, 1)] }));

    // Zero duplication: for every recipe whose inputs are all in FOODS, output meal-days never exceed the
    // conservative 2,300 kcal/day floor (with single rod catch explicitly allowed 1 meal per whole fish),
    // and mixed recipes never yield more satiety ticks than cooking their inputs separately.
    let single_ticks = |item: ItemId| -> Option<u64> {
        cooking
            .iter()
            .find(|r| r.inputs.len() == 1 && r.inputs[0] == (item, 1))
            .map(|r| u64::from(r.outputs[0].1) * u64::from(satiety_ticks(r.outputs[0].0)))
    };
    for r in &cooking {
        assert_eq!(r.outputs.len(), 1);
        let (out_item, out_n) = r.outputs[0];
        assert!(is_edible(out_item), "{out_item:?} must be edible");
        let out_ticks = u64::from(out_n) * u64::from(satiety_ticks(out_item));
        if r.inputs.len() == 1 {
            let (in_item, in_n) = r.inputs[0];
            if in_item != OILY_FISH {
                let in_kcal: u64 = kcal(in_item).iter().sum::<u64>() * u64::from(in_n);
                // At least 2,300 kcal per packed meal (`MEAL_TICKS`) of satiety.
                assert!(
                    in_kcal * u64::from(MEAL_TICKS) >= out_ticks * 2_300,
                    "{:?}: {in_kcal} kcal cannot legitimately yield {out_ticks} ticks",
                    r.inputs
                );
            }
        } else {
            // Mixed recipe trades ingredients for density: never exceeds sum of individual cooked ticks (or raw kcal floor).
            if r.inputs.iter().all(|&(it, _)| food(it).is_some()) {
                let in_kcal: u64 = r.inputs.iter().map(|&(it, n)| kcal(it).iter().sum::<u64>() * u64::from(n)).sum();
                assert!(
                    in_kcal * u64::from(MEAL_TICKS) >= out_ticks * 2_500,
                    "mixed recipe {:?} duplicates energy: {in_kcal} kcal -> {out_ticks} ticks",
                    r.inputs
                );
            }
            if r.inputs.iter().all(|&(it, _)| single_ticks(it).is_some()) {
                let separate: u64 = r.inputs.iter().map(|&(it, n)| single_ticks(it).unwrap() * u64::from(n)).sum();
                assert!(
                    out_ticks <= separate,
                    "mixed recipe {:?} yields more satiety ({out_ticks}) than cooking separately ({separate})",
                    r.inputs
                );
            }
        }
    }
}

/// `MEAL-STOVE`: hand loading and belt feeding produce identical outputs on Camp Stove; mixed recipes (`Pick::Chosen`)
/// do not steal reserved single ingredients; output backing up stops cleanly before spending fuel or ingredients.
#[test]
fn camp_stove_hand_matches_belt_protects_reserved_food_and_stops_cleanly_when_full() {
    use crate::block::{BELT, COAL_ORE, STOVE};
    use crate::item::{PACKED_MEAL, SOYBEANS};
    use crate::math::IVec3;

    // 0. Camp Stove is portless like the Smelter: no dedicated input/output gates, yet belts work on any side.
    assert!(
        crate::factory::footprint::ported(STOVE).is_none(),
        "Camp Stove should have no dedicated input/output gates"
    );

    // 1. Hand vs belt parity: two identical stoves, one hand-loaded and one belt-fed with 1 potato + 1 coal.
    let mut sim_hand = crate::sim::Sim::new(55, 1);
    let at = IVec3::new(0, 80, 0);
    let below = |p: IVec3| p - IVec3::new(0, 1, 0);
    sim_hand.factory.place(&mut sim_hand.world, STOVE, at, 0, below(at), 0);
    sim_hand.factory.set_recipe(at, Some(crate::recipes::COOK_POTATO_ROW));
    assert_eq!(sim_hand.factory.insert(at, POTATO, 1), 1);
    assert_eq!(sim_hand.factory.insert(at, COAL_ORE.into(), 1), 1);

    let mut sim_belt = crate::sim::Sim::new(55, 1);
    sim_belt.factory.place(&mut sim_belt.world, STOVE, at, 0, below(at), 0);
    sim_belt.factory.set_recipe(at, Some(crate::recipes::COOK_POTATO_ROW));
    // Processor dir=0 faces back toward the placer: Front (Out) = +Z, Back (In) = -Z, Left/Right (In) = ±X.
    // Put input boxes -> belts on Back (-Z, dir=2 into stove) and Left (-X, dir=1 into stove), and let output stay in out buffer.
    let back_belt = at + IVec3::new(0, 0, -1);
    let back_box = at + IVec3::new(0, 0, -2);
    let left_belt = at + IVec3::new(-1, 0, 0);
    let left_box = at + IVec3::new(-2, 0, 0);
    sim_belt.factory.place(&mut sim_belt.world, crate::block::STORAGE, back_box, 2, below(back_box), 0);
    sim_belt.factory.place(&mut sim_belt.world, BELT, back_belt, 2, below(back_belt), 0);
    sim_belt.factory.place(&mut sim_belt.world, crate::block::STORAGE, left_box, 1, below(left_box), 0);
    sim_belt.factory.place(&mut sim_belt.world, BELT, left_belt, 1, below(left_belt), 0);
    crate::inventory::add_to_slots(sim_belt.factory.box_slots_mut(back_box).unwrap(), POTATO, 1);
    crate::inventory::add_to_slots(sim_belt.factory.box_slots_mut(left_box).unwrap(), COAL_ORE.into(), 1);

    for _ in 0..900 {
        sim_hand.step();
        sim_belt.step();
    }
    let ph = sim_hand.factory.processor_at(at, STOVE);
    let pb = sim_belt.factory.processor_at(at, STOVE);
    assert_eq!(ph.out.count(PACKED_MEAL), 2, "hand-loaded stove cooks 2 meals");
    assert_eq!(pb.out.count(PACKED_MEAL), 2, "belt-fed stove matches hand run");

    // Belts also connect on the front (input) and right (output) faces, just like a Smelter.
    let mut sim_any_side = crate::sim::Sim::new(58, 1);
    sim_any_side.factory.place(&mut sim_any_side.world, STOVE, at, 0, below(at), 0);
    sim_any_side.factory.set_recipe(at, Some(crate::recipes::COOK_POTATO_ROW));
    let front_belt = at + IVec3::new(0, 0, 1);
    let front_box = at + IVec3::new(0, 0, 2);
    let right_belt = at + IVec3::new(1, 0, 0);
    let right_box = at + IVec3::new(2, 0, 0);
    sim_any_side.factory.place(&mut sim_any_side.world, crate::block::STORAGE, front_box, 0, below(front_box), 0);
    sim_any_side.factory.place(&mut sim_any_side.world, BELT, front_belt, 0, below(front_belt), 0); // -Z into Front
    sim_any_side.factory.place(&mut sim_any_side.world, BELT, right_belt, 1, below(right_belt), 0); // +X out of Right
    sim_any_side.factory.place(&mut sim_any_side.world, crate::block::STORAGE, right_box, 1, below(right_box), 0);
    crate::inventory::add_to_slots(sim_any_side.factory.box_slots_mut(front_box).unwrap(), POTATO, 1);
    crate::inventory::add_to_slots(sim_any_side.factory.box_slots_mut(front_box).unwrap(), COAL_ORE.into(), 1);
    for _ in 0..1200 {
        sim_any_side.step();
    }
    assert_eq!(
        sim_any_side.factory.storage_count_at(right_box, PACKED_MEAL),
        2,
        "portless stove takes belts on Front and outputs on Right like a Smelter"
    );

    // 2. Mixed recipe does not steal reserved food: select Potato + Soybeans, insert only Potato + fuel.
    let mixed_row = MACHINE_RECIPES
        .iter()
        .position(|r| r.category == Category::Cooking && r.inputs == [(POTATO, 1), (SOYBEANS, 1)])
        .unwrap();
    let mut sim = crate::sim::Sim::new(56, 1);
    sim.factory.place(&mut sim.world, STOVE, at, 0, below(at), 0);
    sim.factory.set_recipe(at, Some(mixed_row as u16));
    assert_eq!(sim.factory.insert(at, POTATO, 1), 1);
    assert_eq!(sim.factory.insert(at, COAL_ORE.into(), 1), 1);
    for _ in 0..700 {
        sim.step();
    }
    let p = sim.factory.processor_at(at, STOVE);
    assert_eq!(p.input.count(POTATO), 1, "reserved potato must not be consumed without soybeans");
    assert_eq!(p.fuel.count(COAL_ORE.into()), 1, "fuel must not burn while waiting on second mixed ingredient");
    assert_eq!(p.out.count(PACKED_MEAL), 0);

    // 3. Output backing up stops cleanly before spending fuel or ingredients and loses nothing.
    let mut sim_full = crate::sim::Sim::new(57, 1);
    sim_full.factory.place(&mut sim_full.world, STOVE, at, 0, below(at), 0);
    sim_full.factory.set_recipe(at, Some(crate::recipes::COOK_POTATO_ROW));
    // Fill output slot to stack limit (24 packed meals = 12 potatoes).
    assert_eq!(sim_full.factory.insert(at, POTATO, 14), 14);
    assert_eq!(sim_full.factory.insert(at, COAL_ORE.into(), 14), 14);
    for _ in 0..9000 {
        sim_full.step();
    }
    let p = sim_full.factory.processor_at(at, STOVE);
    assert_eq!(p.out.count(PACKED_MEAL), 24, "output stops at full stack");
    assert_eq!(p.input.count(POTATO), 2, "remaining 2 potatoes untouched once output is full");
    let fuel_left = p.fuel.count(COAL_ORE.into());
    let burn_left = p.burn;
    // Step further while blocked: neither ingredients nor fuel should drain.
    for _ in 0..1000 {
        sim_full.step();
    }
    let p2 = sim_full.factory.processor_at(at, STOVE);
    assert_eq!(p2.out.count(PACKED_MEAL), 24);
    assert_eq!(p2.input.count(POTATO), 2);
    assert_eq!(p2.fuel.count(COAL_ORE.into()), fuel_left, "blocked stove must not spend extra fuel");
    assert_eq!(p2.burn, burn_left, "blocked stove must not burn remaining ember while output is full");
}

/// `FOOD-RETUNE`: a 4-potato hand harvest cooks into 80 minutes of food (it was 4 hours), and the meal slot takes a
/// ready-to-eat stack from the cursor or a shift-click, gives it back to an empty cursor and refuses anything else.
#[test]
fn retuned_potato_food_and_the_meal_slot_clicks() {
    use crate::action::Action;
    use crate::food::hunger::MEAL_SLOT_CLICK;
    use crate::item::PACKED_MEAL;
    use crate::sim::{PlayerId, Sim};
    const P0: PlayerId = PlayerId(0);

    let potato_row = &MACHINE_RECIPES[crate::recipes::COOK_POTATO_ROW as usize];
    let (meal, per_potato) = potato_row.outputs[0];
    assert_eq!(4 * per_potato * satiety_ticks(meal) / 3_600, 80, "one harvest = 80 minutes of food");

    let mut sim = Sim::new(44, 1);
    sim.starter_grants.activate(true);
    sim.apply(P0, Action::Give { item: POTATO, count: 3 });
    sim.apply(P0, Action::Give { item: PACKED_MEAL, count: 5 });
    let slot_of =
        |sim: &Sim, item| sim.player(P0).unwrap().inventory.slots.iter().position(|s| s.item == item).unwrap();

    // A raw potato on the cursor is refused and stays on the cursor.
    let p = slot_of(&sim, POTATO) as u16;
    sim.apply(P0, Action::ClickSlot { slot: p, shift: false });
    sim.apply(P0, Action::PackMeal { slot: MEAL_SLOT_CLICK, count: 0 });
    let core = sim.player(P0).unwrap();
    assert!(core.hunger.reserve.is_empty());
    assert_eq!((core.inventory.cursor.item, core.inventory.cursor.count), (POTATO, 3));
    sim.apply(P0, Action::ClickSlot { slot: p, shift: false });

    // Meals on the cursor go in; an empty cursor takes them back out.
    let m = slot_of(&sim, PACKED_MEAL) as u16;
    sim.apply(P0, Action::ClickSlot { slot: m, shift: false });
    sim.apply(P0, Action::PackMeal { slot: MEAL_SLOT_CLICK, count: 0 });
    let core = sim.player(P0).unwrap();
    assert_eq!((core.hunger.reserve.item, core.hunger.reserve.count), (PACKED_MEAL, 5));
    assert!(core.inventory.cursor.is_empty());
    sim.apply(P0, Action::PackMeal { slot: MEAL_SLOT_CLICK, count: 0 });
    assert_eq!(sim.player(P0).unwrap().inventory.cursor.count, 5);
    assert!(sim.player(P0).unwrap().hunger.reserve.is_empty());
    sim.apply(P0, Action::ClickSlot { slot: m, shift: false });

    // Shift-click packs meals into the slot but moves a potato as before.
    sim.apply(P0, Action::ClickSlot { slot: m, shift: true });
    sim.apply(P0, Action::ClickSlot { slot: p, shift: true });
    let core = sim.player(P0).unwrap();
    assert_eq!(core.hunger.reserve.count, 5);
    assert_eq!(core.inventory.count(PACKED_MEAL), 0);
    assert_eq!(core.inventory.count(POTATO), 3, "a potato is never packed");
}

/// `HUNGER`: integer satiety ticks, zero-waste auto-eat timing (normal vs accelerated parity), mixed meals at zero
/// before warning, manual waste confirmation, fed hand-work benefit without locomotion/powered-tool impairment,
/// Creative/away/opening pauses, two players sharing a stove, late join, full inventory, and save 1 tick before auto-eat.
#[test]
fn hunger_satiety_auto_eat_parity_and_persistence() {
    use crate::action::Action;
    use crate::block::STOVE;
    use crate::item::{MIXED_MEAL, PACKED_MEAL};
    use crate::math::IVec3;
    use crate::mode::Mode;
    use crate::sim::{PlayerId, Sim};

    const P0: PlayerId = PlayerId(0);
    const P1: PlayerId = PlayerId(1);

    // 1. Opening pauses hunger until miner lesson finishes (`Progress::Over`); Creative always pauses.
    let mut g = crate::Game::new_normal(22, 2);
    assert!(!g.sim.hunger_draining(), "hunger pauses during opening miner lesson");
    g.run_ticks(300);
    assert_eq!(g.sim.player(P0).unwrap().hunger.satiety, MAX_SATIETY);

    // Finish opening -> hunger drains 1/tick and fed hand-work bonus (+15%) is active.
    g.sim.opening.as_mut().unwrap().progress = crate::opening::Progress::Over;
    assert!(g.sim.hunger_draining());
    assert_eq!(g.sim.fed_hand_bonus(P0), FED_HAND_BONUS_PERMILLE);

    // Creative pauses hunger immediately.
    let mut creative = Sim::new(7, 1);
    creative.starter_grants.activate(true);
    creative.set_mode(Mode::Creative);
    assert!(!creative.hunger_draining());
    for _ in 0..100 {
        creative.step();
    }
    assert_eq!(creative.player(P0).unwrap().hunger.satiety, MAX_SATIETY);

    // 2. Exact auto-eat schedule (`FOOD-RETUNE`): from full (20m) with 3 packed meals (10m each), meals consume
    // with zero waste at 10m, 20m and 30m (20m left after 30m); and from 15m, at 5m, 15m and 25m.
    let mut h_full = Hunger::full();
    h_full.reserve = crate::inventory::Stack { item: PACKED_MEAL, count: 3 };
    let mut ate_full = Vec::new();
    for t in 1..=108_000u32 {
        if h_full.step_tick().is_some() {
            ate_full.push(t);
        }
    }
    assert_eq!(ate_full, vec![36_000, 72_000, 108_000], "zero-waste packed meals from full at 10, 20, 30 min");
    assert_eq!((h_full.satiety, h_full.reserve.count, h_full.hungry_ticks), (MAX_SATIETY, 0, 0));

    let mut h_day = Hunger::full();
    h_day.satiety = MIXED_MEAL_TICKS; // 15 min
    h_day.reserve = crate::inventory::Stack { item: PACKED_MEAL, count: 3 };
    let mut ate_day = Vec::new();
    for t in 1..=108_000u32 {
        if h_day.step_tick().is_some() {
            ate_day.push(t);
        }
    }
    assert_eq!(ate_day, vec![18_000, 54_000, 90_000], "from 15m start, meals fire at 5, 15, 25 min");
    assert_eq!((h_day.satiety, h_day.reserve.count, h_day.hungry_ticks), (MIXED_MEAL_TICKS, 0, 0));

    // 3. A mixed meal (15m) auto-eats as soon as it fits, before any warning or hungry_ticks.
    let mut h_mix = Hunger::full();
    h_mix.reserve = crate::inventory::Stack { item: MIXED_MEAL, count: 1 };
    for _ in 0..54_000 {
        h_mix.step_tick();
    }
    assert_eq!(h_mix.satiety, MAX_SATIETY, "mixed meal consumed cleanly at tick 54,000");
    assert_eq!(h_mix.reserve.count, 0);
    assert_eq!(h_mix.hungry_ticks, 0, "zero hungry ticks when mixed meal fits at 0");
    assert!(!h_mix.is_low_warning());

    // 4. Normal vs accelerated rest run parity: identical Sim state hashes and satiety after 20 min.
    let setup = || {
        let mut s = Sim::new(42, 1);
        s.tick = crate::daytime::DAY_TICKS - crate::daytime::START;
        s.starter_grants.activate(true);
        let p = s.players[0].as_mut().unwrap();
        p.hunger.reserve = crate::inventory::Stack { item: PACKED_MEAL, count: 2 };
        let bed = IVec3::new(2, s.world.generator().height_at(2, 2) + 1, 2);
        s.put_bed(P0, bed, 0);
        (s, bed)
    };
    let (mut normal, _) = setup();
    let (mut accel, bed) = setup();
    accel.apply(P0, Action::Rest(crate::rest::Lying { at: bed, pace: 8 }));
    assert_eq!(accel.rest_speed(), 8);
    // Run 72,005 ticks: normal 1 tick/iter, accelerated in 8-tick bursts.
    for _ in 0..72_005 {
        normal.step();
    }
    let mut rem = 72_005;
    while rem > 0 {
        let step = rem.min(accel.rest_speed());
        for _ in 0..step {
            accel.step();
        }
        rem -= step;
    }
    assert_eq!(normal.player(P0).unwrap().hunger, accel.player(P0).unwrap().hunger);
    assert_eq!(normal.state_hash(), accel.state_hash(), "normal and fast-rest runs match bit-for-bit");

    // 5. Manual eat waste confirmation, raw ingredient rejection, pack/unpack, and save 1 tick before auto-eat.
    let mut sim = Sim::new(43, 1);
    sim.starter_grants.activate(true);
    sim.apply(P0, Action::Give { item: PACKED_MEAL, count: 2 });
    sim.apply(P0, Action::Give { item: POTATO, count: 2 });
    // Raw potato cannot be eaten or packed.
    sim.apply(P0, Action::Eat { slot: 1, allow_waste: true });
    sim.apply(P0, Action::PackMeal { slot: 1, count: 2 });
    assert_eq!(sim.player(P0).unwrap().inventory.count(POTATO), 2);
    // Eating when full with allow_waste = false is refused; allow_waste = true explicitly consumes.
    sim.apply(P0, Action::Eat { slot: 0, allow_waste: false });
    assert_eq!(sim.player(P0).unwrap().inventory.count(PACKED_MEAL), 2, "refuses silent waste");
    sim.apply(P0, Action::Eat { slot: 0, allow_waste: true });
    assert_eq!(sim.player(P0).unwrap().inventory.count(PACKED_MEAL), 1, "explicit waste confirmed");
    // Pack remaining meal into reserve, drain to 1 tick before auto-eat, save & reload, then step 1 tick!
    sim.apply(P0, Action::PackMeal { slot: 0, count: 1 });
    assert_eq!(sim.player(P0).unwrap().hunger.reserve.count, 1);
    sim.players[0].as_mut().unwrap().hunger.satiety = 36_001; // 1 tick before 36,000 lets a 36,000 meal fit exactly
    let mut w = crate::bytes::ByteWriter::default();
    sim.write_state(&mut w);
    let mut reloaded = Sim::new(43, 1);
    let mut r = crate::bytes::ByteReader::new(&w.bytes);
    reloaded.read_state(&mut r).expect("reload 1 tick before auto-eat");
    assert_eq!(reloaded.player(P0).unwrap().hunger.satiety, 36_001);
    assert_eq!(reloaded.player(P0).unwrap().hunger.reserve.count, 1);
    reloaded.step();
    assert_eq!(reloaded.player(P0).unwrap().hunger.satiety, MAX_SATIETY, "auto-eats on the exact next tick");
    assert_eq!(reloaded.player(P0).unwrap().hunger.reserve.count, 0);

    // 6. Empty reserve -> removes fed bonus, records hungry_ticks; disconnect/reconnect preserves balance & reserve;
    // two players sharing a stove + late join.
    sim.players[0].as_mut().unwrap().hunger.satiety = 0;
    sim.players[0].as_mut().unwrap().hunger.reserve = Default::default();
    assert_eq!(sim.fed_hand_bonus(P0), 0, "empty removes fed hand-work benefit");
    sim.step();
    assert_eq!(sim.player(P0).unwrap().hunger.hungry_ticks, 1);

    sim.apply(P1, Action::Join { key: 999 });
    assert_eq!(sim.player(P1).unwrap().hunger.satiety, MAX_SATIETY, "late joiner starts full");
    assert_eq!(sim.player(P1).unwrap().hunger.reserve.count, 1, "starter meal begins in reserve");
    sim.apply(P1, Action::Give { item: PACKED_MEAL, count: 3 });
    let s1 = sim.player(P1).unwrap().inventory.slots.iter().position(|s| s.item == PACKED_MEAL).unwrap() as u16;
    sim.apply(P1, Action::PackMeal { slot: s1, count: 3 });
    sim.apply(P1, Action::ToggleAutoEat { on: false });
    sim.apply(P1, Action::Leave { pos: crate::math::Vec3::ZERO });
    // While away, P1's hunger does not drain.
    for _ in 0..500 {
        sim.step();
    }
    sim.apply(P1, Action::Join { key: 999 });
    let h1 = sim.player(P1).unwrap().hunger;
    assert_eq!((h1.satiety, h1.reserve.count, h1.auto_eat), (MAX_SATIETY, 4, false), "away preserves hunger & reserve");

    // Two players sharing one stove both take cooked meals cleanly.
    let at = IVec3::new(0, 80, 0);
    sim.factory.place(&mut sim.world, STOVE, at, 0, at - IVec3::new(0, 1, 0), 0);
    sim.factory.set_recipe(at, Some(crate::recipes::COOK_POTATO_ROW));
    sim.factory.insert(at, POTATO, 2);
    sim.factory.insert(at, crate::block::COAL_ORE.into(), 2);
    for _ in 0..1300 {
        sim.step();
    }
    assert_eq!(sim.factory.processor_at(at, STOVE).out.count(PACKED_MEAL), 4);
    sim.apply(P0, Action::TakeContents { pos: at });
    assert_eq!(sim.player(P0).unwrap().inventory.count(PACKED_MEAL), 4);
}
