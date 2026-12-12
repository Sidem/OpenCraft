use super::*;
use crate::action::Action;
use crate::block::{COAL_ORE, IRON_ORE, URANIUM_ORE};
use crate::item::{ACID_BARREL, FUEL_CELL, HYDROGEN_BARREL, IRON_INGOT, OXYGEN_BARREL, SILICON};
use crate::sim::{PlayerId, Sim, SimEvent};

#[test]
fn every_form_references_a_valid_item_and_documented_element() {
    for f in FORMS {
        assert!(f.item.is_valid(), "invalid item {:?} for Z={}", f.item, f.z);
        assert!(element_info(f.z).is_some(), "missing ElementInfo for Z={}", f.z);
    }
    for e in ELEMENTS {
        assert!(FORMS.iter().any(|f| f.z == e.z), "element Z={} has no forms", e.z);
    }
    assert!(ACHIEVEMENTS.len() <= 32, "unlocked_mask is u32");
    for a in ACHIEVEMENTS {
        assert!(a.icon.is_valid(), "invalid icon for achievement {}", a.title);
    }
}

#[test]
fn events_record_items_unlock_elements_and_achievements_and_round_trip() {
    let mut c = Codex::default();
    assert_eq!((c.discovered_elements(), c.unlocked_count()), (0, 0));
    c.note(&[
        SimEvent::Gained { player: PlayerId(0), item: IRON_ORE.into(), count: 1 },
        SimEvent::Produced { item: IRON_INGOT, count: 1 },
        SimEvent::Crafted { player: PlayerId(0), item: SILICON, count: 1 },
    ]);
    assert!(c.has(IRON_ORE.into()));
    assert!(c.has(IRON_INGOT));
    assert!(c.has(SILICON));
    assert!(c.element_discovered(26) && c.element_discovered(14));
    assert!(!c.element_discovered(92));
    assert_eq!(c.discovered_elements(), 2);
    // First Strike (0), Iron Age (1), Silicon Valley (4) are unlocked.
    let mask = c.unlocked_mask();
    assert!(mask & (1 << 0) != 0, "First Strike");
    assert!(mask & (1 << 1) != 0, "Iron Age");
    assert!(mask & (1 << 4) != 0, "Silicon Valley");
    assert!(mask & (1 << 12) == 0, "Atomic Era still locked");

    // Round-trip through canonical bytes.
    let mut w = ByteWriter::default();
    c.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    assert_eq!(Codex::read_state(&mut r), Some(c));
}

#[test]
fn full_element_and_split_water_rules_work() {
    let mut c = Codex::default();
    c.record(HYDROGEN_BARREL);
    assert_eq!(c.achievement_progress(10), (1, 2), "Split Water needs both H2 and O2");
    assert!(!c.achievement_done(10));
    c.record(OXYGEN_BARREL);
    assert!(c.achievement_done(10));

    // Uranium has two forms: ore and fuel cell.
    assert_eq!(c.element_forms_done(92), (0, 2));
    c.record(URANIUM_ORE.into());
    assert_eq!(c.element_forms_done(92), (1, 2));
    c.record(FUEL_CELL);
    assert_eq!(c.element_forms_done(92), (2, 2));
    assert!(c.achievement_done(12), "Atomic Era");
}

/// The food achievements: one per source, and Food Industries once every processor (`food::SORTING`) has run, whichever
/// raw good it was fed, since the good it looks for comes out of every batch of that processor and of no other machine.
#[test]
fn food_achievements_follow_the_sources_and_the_four_processors() {
    use crate::item::{BONE_MEAL, BRAN, FISHMEAL, MILK, OILY_FISH, POTATO, WHEY};
    let index = |title| ACHIEVEMENTS.iter().position(|a| a.title == title).unwrap();
    for (title, item) in [("First Harvest", POTATO), ("Good Shepherd", MILK), ("Catch of the Day", OILY_FISH)] {
        let mut c = Codex::default();
        assert!(!c.achievement_done(index(title)));
        c.record(item);
        assert!(c.achievement_done(index(title)), "{title}");
    }
    let goods = [BRAN, WHEY, BONE_MEAL, FISHMEAL];
    assert_eq!(goods.len(), crate::food::SORTING.len());
    for (good, category) in goods.into_iter().zip(crate::food::SORTING) {
        for r in crate::recipes::MACHINE_RECIPES {
            let makes = r.outputs.iter().any(|o| o.0 == good);
            assert_eq!(makes, r.category == category, "{} from {:?}", crate::item::name(good), r.category);
        }
    }
    let mut c = Codex::default();
    for (i, good) in goods.into_iter().enumerate() {
        assert_eq!(c.achievement_progress(index("Food Industries")), (i as u32, 4));
        c.record(good);
    }
    assert!(c.achievement_done(index("Food Industries")));
}

/// The town achievements read the towns and the food tip's lesson, so they need no save bytes of their own.
#[test]
fn town_achievements_follow_the_first_town_and_its_first_meal_and_survive_a_load() {
    let done = |s: &Sim| {
        let index = |title| ACHIEVEMENTS.iter().position(|a| a.title == title).unwrap();
        (s.codex.achievement_done(index("Founder")), s.codex.achievement_done(index("Dinner Is Served")))
    };
    let mut sim = Sim::new(42, 1);
    sim.step();
    assert_eq!(done(&sim), (false, false));
    sim.settlements.towns.push(crate::settlements::Town::new(crate::math::IVec3::new(0, 70, 900), 0));
    sim.step();
    assert_eq!(done(&sim), (true, false));
    sim.taught |= 1 << (crate::lessons::SIDE_BIT as usize + crate::hints::FOOD_SIDE);
    sim.step();
    assert_eq!(done(&sim), (true, true));
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(42, 1);
    let mut r = ByteReader::new(&w.bytes);
    r.version = crate::save::SAVE_VERSION;
    back.read_state(&mut r).expect("loads");
    assert_eq!(done(&back), (true, true), "at once on load, so nothing is announced again");
}

#[test]
fn sim_step_folds_events_deterministically_and_give_records_items() {
    let (mut a, mut b) = (Sim::new(42, 1), Sim::new(42, 1));
    for s in [&mut a, &mut b] {
        s.queue(0, PlayerId(0), Action::PickUp { item: COAL_ORE.into(), count: 2 });
        s.queue(1, PlayerId(0), Action::PickUp { item: ACID_BARREL, count: 1 });
        s.step();
        s.step();
    }
    assert_eq!(a.state_hash(), b.state_hash());
    assert!(a.codex.has(COAL_ORE.into()));
    assert!(a.codex.has(ACID_BARREL));
    assert!(a.codex.element_discovered(6) && a.codex.element_discovered(16));
}
