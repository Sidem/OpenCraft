use super::*;

mod pull;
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
