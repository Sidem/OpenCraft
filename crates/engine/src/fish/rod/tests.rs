//! The fishing rod: a fish bites over a ground and lands when reeled in on the bite, which lowers the ground's stock,
//! finds the Fishing Grounds tech and puts fish on the towns' menus; nothing bites off a ground; a reel too early or
//! too late lands nothing; a line in the water survives a save.

use super::*;
use crate::action::Action;
use crate::bytes::{ByteReader, ByteWriter};
use crate::research::ids::FISHING_GROUNDS;
use crate::research::Ring;

const P: PlayerId = PlayerId(0);
/// Seed 1337's ground (0, 0) is oily fish with a hotspot at (56, 136) (`fish/tests.rs`).
const SEED: u32 = 1337;

/// A sim with a rod in the first slot.
fn angler() -> Sim {
    let mut sim = Sim::new(SEED, 2);
    sim.apply(P, Action::Give { item: FISHING_ROD, count: 1 });
    sim
}

/// The top water cell of column (x, z).
fn surface(sim: &mut Sim, x: i32, z: i32) -> IVec3 {
    (20..=80).rev().map(|y| IVec3::new(x, y, z)).find(|&p| sim.world.block_anywhere_or_generate(p) == WATER).unwrap()
}

fn fish(sim: &Sim, item: ItemId) -> u32 {
    sim.player(P).unwrap().inventory.count(item)
}

#[test]
fn a_fish_bites_over_a_ground_and_reeling_on_the_bite_lands_it_and_lowers_the_stock() {
    let mut sim = angler();
    for ring in [Ring::Green, Ring::Blue] {
        sim.factory.research.open_ring(ring);
    }
    assert!(sim.factory.research.hidden(FISHING_GROUNDS), "the find is hidden before any catch");
    sim.factory.research.enqueue(FISHING_GROUNDS);
    assert!(!sim.factory.research.is_chosen(FISHING_GROUNDS), "and cannot be queued");

    let water = surface(&mut sim, 56, 136);
    sim.apply(P, Action::CastRod { pos: water, slot: 0 });
    let cast = sim.fish.cast(P).expect("the line is in the water");
    let bite = cast.bite.expect("a full ground bites");
    let wait = bite - sim.tick;
    assert!(
        (BITE_MIN_TICKS..BITE_MIN_TICKS + BITE_SPREAD_TICKS).contains(&wait),
        "a full ground bites in {wait} ticks"
    );

    sim.tick = bite + BITE_TICKS / 2;
    sim.apply(P, Action::ReelRod);
    assert_eq!(fish(&sim, OILY_FISH), 1, "an oily ground gives an oily fish");
    assert_eq!(sim.fish.cast(P), None, "the line is out");
    let gen = sim.world.generator();
    let ground = sim.fish.ground_at(gen, 56, 136).unwrap();
    let record = sim.fish.records[&ground.id];
    assert_eq!(u64::from(record.b_kg), ground.k_kg - u64::from(OILY_FISH_KG), "the fish came off the stock");
    assert!(sim.settlements.made.has(OILY_FISH), "towns now order it");

    sim.step();
    assert!(!sim.factory.research.hidden(FISHING_GROUNDS), "the first catch finds the tech");
    sim.factory.research.enqueue(FISHING_GROUNDS);
    assert!(sim.factory.research.is_chosen(FISHING_GROUNDS), "which labs can now research");
}

#[test]
fn nothing_bites_off_a_ground_and_a_reel_off_the_bite_lands_nothing() {
    let mut sim = angler();
    let gen = sim.world.generator();
    let off = (0..400)
        .flat_map(|i| (0..40).map(move |j| (i * 4, j * 16 - 300)))
        .find(|&(x, z)| sim.fish.ground_at(gen, x, z).is_none() && gen.height_at(x, z) < crate::worldgen::SEA_LEVEL - 2)
        .expect("open sea off every ground");
    let water = surface(&mut sim, off.0, off.1);
    sim.apply(P, Action::CastRod { pos: water, slot: 0 });
    assert_eq!(sim.fish.cast(P).unwrap().bite, None, "nothing bites off a ground");
    sim.tick += 60 * 60;
    sim.apply(P, Action::ReelRod);
    assert_eq!(fish(&sim, OILY_FISH) + fish(&sim, WHITE_FISH), 0);

    // Over the ground: too early, then too late.
    let water = surface(&mut sim, 56, 136);
    for late in [false, true] {
        sim.apply(P, Action::CastRod { pos: water, slot: 0 });
        let bite = sim.fish.cast(P).unwrap().bite.unwrap();
        sim.tick = if late { bite + BITE_TICKS + 1 } else { bite - 1 };
        sim.apply(P, Action::ReelRod);
        assert_eq!(fish(&sim, OILY_FISH), 0, "it got away (late: {late})");
    }
    assert!(sim.fish.records.is_empty(), "nothing was taken from the stock");

    // No rod in the slot, or no water: no cast.
    sim.apply(P, Action::CastRod { pos: water, slot: 5 });
    sim.apply(P, Action::CastRod { pos: water + IVec3::new(0, 1, 0), slot: 0 });
    assert_eq!(sim.fish.cast(P), None);
}

#[test]
fn bites_come_later_on_a_fished_down_ground_and_none_on_an_emptied_one() {
    let mut sim = angler();
    let water = surface(&mut sim, 56, 136);
    let gen = sim.world.generator();
    let ground = sim.fish.ground_at(gen, 56, 136).unwrap();
    let today = (sim.tick / DAY_TICKS) as u32;
    let wait_at = |sim: &mut Sim, share_milli: u64| {
        let k = ground.k_kg;
        sim.fish
            .records
            .insert(ground.id, super::super::stock::Record { b_kg: (k * share_milli / 1000) as u32, day: today });
        sim.apply(P, Action::CastRod { pos: water, slot: 0 });
        sim.fish.cast(P).unwrap().bite.map(|b| b - sim.tick)
    };
    let full = wait_at(&mut sim, 1000).unwrap();
    let half = wait_at(&mut sim, 500).unwrap();
    assert!((2 * full - 2..=2 * full + 2).contains(&half), "half the fish, twice the wait: {full} then {half}");
    assert_eq!(wait_at(&mut sim, 10), None, "a ground fished to 1% gives no bite within the longest wait");
}

#[test]
fn a_line_in_the_water_is_saved() {
    let mut sim = angler();
    let water = surface(&mut sim, 56, 136);
    sim.apply(P, Action::CastRod { pos: water, slot: 0 });
    let mut w = ByteWriter::default();
    sim.fish.write_state(&mut w);
    let mut r = ByteReader::new(&w.bytes);
    r.version = crate::save::SAVE_VERSION;
    let back = Fisheries::read_state(&mut r).unwrap();
    assert_eq!(back.cast(P), sim.fish.cast(P));
    assert_eq!(r.u8(), None, "every byte read");
}
