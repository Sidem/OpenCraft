use super::*;
use crate::block::{
    BlockId, ARC_FURNACE, ASSEMBLER, BAUXITE_ORE, BLAST_FURNACE, COAL_ORE, CONSTRUCTOR, CRUSHER, ELECTROLYTIC_CELL,
    GENERATOR, IRON_ORE, LIMESTONE, MINER, POLE, QUARTZ_ORE, SAND, SLAG, SMELTER, STONE, STONE_BRICKS,
};
use crate::bytes::{ByteReader, ByteWriter};
use crate::factory::tests::{powered, recipe_for, run};
use crate::factory::tiers::FAMILIES;
use crate::factory::upgrades::Step;
use crate::item::{
    ALUMINIUM_INGOT, ALUMINIUM_PLATE, BATTERY, CIRCUIT, COPPER_WIRE, CRUSHED_BAUXITE, CRUSHED_IRON, GEAR, GREEN_KIT,
    IRON_INGOT, IRON_PLATE, IRON_ROD, MOTOR, QUICKLIME, SILICON, STEEL_INGOT, WASHED_IRON,
};
use crate::research::{Research, TECHS};
use crate::world::World;

/// Test-only: taking items as a fresh world's research allows.
impl Processor {
    pub(crate) fn accept_fresh(&mut self, item: ItemId) -> bool {
        self.insert(item, 1, &Research::default().machine_recipes_unlocked()) == 1
    }

    pub(crate) fn can_accept_fresh(&self, item: ItemId) -> bool {
        self.room_for(item, &Research::default().machine_recipes_unlocked()) > 0
    }
}

fn place(f: &mut Factory, block: BlockId, pos: IVec3, tier: u8) {
    f.place(&mut World::new(1, 2), block, pos, 0, pos - IVec3::new(0, 1, 0), tier);
}

#[test]
fn every_spec_has_a_row_per_tier_and_fitting_buffers() {
    for s in SPECS {
        let family = FAMILIES.iter().find(|f| f.block == s.block).map_or(1, |f| f.items.len());
        assert!(s.tiers.len() >= family, "block {} has fewer tier rows than items", s.block);
        let [input, fuel, out] = s.buffers;
        let steam = s.tiers.iter().any(|t| {
            let sources = [
                Energy::Boiler,
                Energy::Turbine,
                Energy::Solar,
                Energy::Accumulator,
                Energy::Hydro,
                Energy::Rectenna,
                Energy::Reactor,
                Energy::Compute,
                Energy::Cooling,
                Energy::Optimizer,
                Energy::Beam,
            ];
            sources.contains(&t.energy) || matches!(t.energy, Energy::Hoist | Energy::Seismic)
        });
        assert!(
            steam
                || matches!(
                    s.pick,
                    Pick::Hangar
                        | Pick::Research
                        | Pick::Eject
                        | Pick::Bulk
                        | Pick::Irrigate
                        | Pick::GrowLight
                        | Pick::Heat
                        | Pick::Pasture
                        | Pick::Fish
                        | Pick::Bench
                )
                || (input > 0 || s.pick.stores()) && out > 0,
            "block {}",
            s.block
        );
        assert_eq!(
            fuel > 0,
            s.tiers.iter().any(|t| matches!(t.energy, Energy::Burner | Energy::Boiler)),
            "only burners hold fuel (block {})",
            s.block
        );
        assert_eq!(crate::factory::machine(s.block).map(|m| m.kind), Some(crate::factory::Kind::Process));
    }
}

#[test]
fn a_mk2_smelter_works_twice_as_fast_on_a_quarter_less_fuel() {
    let ingots = |tier: u8, seconds: f64| {
        let mut f = Factory::default();
        place(&mut f, SMELTER, IVec3::ZERO, tier);
        assert_eq!(f.insert(IVec3::ZERO, IRON_ORE.into(), 20), 20);
        assert_eq!(f.insert(IVec3::ZERO, COAL_ORE.into(), 1), 1);
        run(&mut f, seconds, |_| {});
        let s = f.smelter_at(IVec3::ZERO);
        (s.out.count(IRON_INGOT), s.status)
    };
    // A coal fuels 8 s of Mk1 work: 5⅓ ingots at Mk1, 7⅑ at Mk2 (in 5⅓ s).
    assert_eq!(ingots(0, 6.0), (4, Status::Working));
    assert_eq!(ingots(0, 12.0), (5, Status::NoFuel));
    assert_eq!(ingots(1, 6.0), (7, Status::NoFuel));
}

#[test]
fn a_mk2_constructor_presses_twice_as_fast_and_draws_twice_the_power() {
    let plates = |tier: u8| {
        let mut f = Factory::default();
        powered(&mut f);
        place(&mut f, CONSTRUCTOR, IVec3::ZERO, tier);
        assert!(f.set_recipe(IVec3::ZERO, Some(recipe_for(IRON_PLATE))).is_some());
        f.insert(IVec3::ZERO, IRON_INGOT, 20);
        run(&mut f, 4.05, |_| {});
        (f.constructor_at(IVec3::ZERO).out.count(IRON_PLATE), f.power.demand[0])
    };
    assert_eq!(plates(0), (2, 15));
    assert_eq!(plates(1), (4, 30));
}

#[test]
fn machine_speed_research_makes_a_constructor_press_faster() {
    let plates = |level: u32| {
        let mut f = Factory::default();
        powered(&mut f);
        place(&mut f, CONSTRUCTOR, IVec3::ZERO, 0);
        assert!(f.set_recipe(IVec3::ZERO, Some(recipe_for(IRON_PLATE))).is_some());
        f.insert(IVec3::ZERO, IRON_INGOT, 20);
        (0..level).for_each(|_| f.research.add_unit(crate::research::ids::MACHINE_SPEED)); // Machine Speed
        run(&mut f, 4.05, |_| {});
        f.constructor_at(IVec3::ZERO).out.count(IRON_PLATE)
    };
    assert_eq!((plates(0), plates(50)), (2, 5), "x2.5 at level 50: 0.8 s a plate");
}

#[test]
fn mining_research_raises_a_miners_draw() {
    let mut f = Factory::default();
    place(&mut f, MINER, IVec3::ZERO, 0);
    (0..10).for_each(|_| f.research.add_unit(crate::research::ids::MINING_PRODUCTIVITY)); // Mining Productivity
    f.update(&mut World::new(1, 2), 1, &mut Vec::new());
    assert_eq!((f.miner_at(IVec3::ZERO).boost, f.miner_at(IVec3::ZERO).rate()), (1300, 1.3));
}

#[test]
fn masonry_lets_smelters_fire_stone_and_limestone() {
    let mut f = Factory::default();
    place(&mut f, SMELTER, IVec3::ZERO, 0);
    assert_eq!(f.insert(IVec3::ZERO, STONE.into(), 4), 0, "bricks are locked");
    assert!(!f.smelter_at(IVec3::ZERO).can_accept_fresh(LIMESTONE.into()));
    let masonry = TECHS.iter().position(|t| t.name == "Masonry").unwrap() as u8;
    (0..TECHS[masonry as usize].units).for_each(|_| f.research.add_unit(masonry));
    assert_eq!(f.insert(IVec3::ZERO, STONE.into(), 4), 4);
    f.insert(IVec3::ZERO, COAL_ORE.into(), 1);
    run(&mut f, 6.05, |_| {});
    assert_eq!(f.smelter_at(IVec3::ZERO).out.count(STONE_BRICKS.into()), 2, "2 stone a brick, 3 s each");
    f.take_contents(IVec3::ZERO, |_, n| n);
    assert_eq!(f.insert(IVec3::ZERO, LIMESTONE.into(), 1), 1);
    run(&mut f, 2.05, |_| {});
    assert_eq!(f.smelter_at(IVec3::ZERO).out.count(QUICKLIME), 1);
}

#[test]
fn a_smelter_upgrades_in_place_with_four_kits() {
    let mut f = Factory::default();
    place(&mut f, SMELTER, IVec3::ZERO, 0);
    f.insert(IVec3::ZERO, IRON_ORE.into(), 5);
    assert_eq!(f.next_upgrade(IVec3::ZERO), Some(Step { block: SMELTER, tier: 1, kit: GREEN_KIT, kits: 4, colour: 1 }));
    assert!(f.upgrade(IVec3::ZERO));
    let s = f.smelter_at(IVec3::ZERO);
    assert_eq!((s.tier, s.stats().speed, s.input.total()), (1, 2000, 5));
    let text = f.describe(IVec3::ZERO).unwrap();
    assert!(text.starts_with("@tier|2|") && text.contains("Waiting for"), "{text}");
}

#[test]
fn an_input_its_recipe_no_longer_takes_is_named_so_the_player_takes_it_out() {
    // An assembler on purple kits whose slots still hold the parts of the recipe before the update (2026-12-11, D-053):
    // three slots full, two of them of parts the kit no longer takes, so the servo and beam it waits for cannot come in.
    let mut p = Processor::new(IVec3::ZERO, spec(ASSEMBLER).unwrap(), 0);
    p.set_recipe(Some(recipe_for(crate::item::VIOLET_KIT)));
    for item in [CIRCUIT, MOTOR, crate::item::STEEL_PLATE] {
        p.input.add(item, 64);
    }
    p.status = Status::NoInput;
    assert_eq!(p.stray(), Some(MOTOR));
    assert_eq!(p.status_text(), "Holds Motor, which this recipe no longer uses: take it out to make room");
    p.input.remove(MOTOR, 64);
    p.input.remove(crate::item::STEEL_PLATE, 64);
    assert_eq!(p.stray(), None);
    assert!(p.status_text().starts_with("Waiting for 1 Servo"), "{}", p.status_text());
}

#[test]
fn version_18_processors_had_no_facing_and_load_facing_north() {
    let mut p = Processor::new(IVec3::new(1, 2, 3), spec(CONSTRUCTOR).unwrap(), 1);
    p.dir = 2;
    p.recipe = Some(recipe_for(IRON_PLATE));
    let mut w = ByteWriter::default();
    p.write_state(&mut w);
    // Version 18 wrote the same record without the facing byte after position (12), block and tier.
    let mut old = w.bytes.clone();
    assert_eq!(old.remove(14), 2);
    let mut r = ByteReader::new(&old);
    r.version = 18;
    let back = Processor::read_state(&mut r).unwrap();
    assert_eq!((back.pos, back.tier, back.dir, back.recipe), (p.pos, 1, 0, p.recipe));
    assert_eq!(r.u8(), None, "every byte read");
}

/// A factory saved by version 17: a smelter at the origin a third into a batch (2 ore, 2 coal, 2 ingots,
/// 270 ticks of fire) and a constructor at (2, 0, 0) pressing plates, 1.5 s into a batch (5 ingots, 1
/// plate), with the pole and generator that power it.
const V17_FACTORY: &str =
    "000000000000000000000000010000000000000000000000000000000800020000000700020000000001020000000100\
    001e0000000e01000000000000000100000002000000000000000000000001020000010500000002010100000001905f0100000000000100\
    0000000100000003000000030000000000000007003f000000fa320000010000000200000003000000000000000000000000000000000000\
    00000000000000000000000000ff0700000000000000000000000000000000000000000000000000000000000000";

#[test]
fn version_17_smelters_and_constructors_load_as_processors_mid_batch() {
    let hex = V17_FACTORY;
    let bytes: Vec<u8> = (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).unwrap()).collect();
    let mut r = ByteReader::new(&bytes);
    r.version = 17;
    let mut f = Factory::read_state(&mut World::new(1, 2), &mut r).unwrap();
    let s = f.smelter_at(IVec3::ZERO);
    assert_eq!((s.batch, s.progress, s.burn, s.status), (Some(0), 30_000, 270_000, Status::Working));
    assert_eq!((s.input.total(), s.fuel.total(), s.out.total(), s.tier), (2, 2, 2, 0));
    let c = f.constructor_at(IVec3::new(2, 0, 0));
    let plates = Some(recipe_for(IRON_PLATE));
    assert_eq!((c.recipe, c.batch, c.progress, c.input.total(), c.out.total()), (plates, plates, 90_000, 5, 1));
    // Today's format round-trips, and both carry on where they were.
    let mut w = ByteWriter::default();
    f.write_state(&mut w);
    let mut again = ByteWriter::default();
    Factory::read_state(&mut World::new(1, 2), &mut ByteReader::new(&w.bytes)).unwrap().write_state(&mut again);
    assert!(again.bytes == w.bytes);
    run(&mut f, 1.0, |_| {});
    assert_eq!(f.smelter_at(IVec3::ZERO).out.count(IRON_INGOT), 3, "the batch finished 1 s later");
    assert_eq!(f.constructor_at(IVec3::new(2, 0, 0)).out.count(IRON_PLATE), 2, "and the plate 0.5 s later");
}

const NORTH: u8 = 0;
const EAST: u8 = 1;
const SOUTH: u8 = 2;

fn v(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

/// A box of `n` `item` at `from` and a belt from it into the cell ahead, facing `dir`.
fn feed(f: &mut Factory, from: IVec3, dir: u8, item: ItemId, n: u32) {
    f.add_storage(from);
    f.stock(from, item, n);
    f.add_belt(from + crate::factory::DIRS[dir as usize], dir);
}

/// A blast furnace at the origin facing north, ore from behind, coal and quicklime from its left, and a
/// belt and box at its front (steel).
fn blast_furnace(ore: u32, coal: u32, lime: u32) -> Factory {
    let mut f = Factory::default();
    research_done(&mut f, "Steelmaking");
    f.place(&mut World::new(1, 2), BLAST_FURNACE, IVec3::ZERO, NORTH, IVec3::ZERO, 0);
    feed(&mut f, v(0, 0, -3), SOUTH, IRON_ORE.into(), ore);
    feed(&mut f, v(-2, 0, 0), EAST, COAL_ORE.into(), coal);
    feed(&mut f, v(-2, 0, -1), EAST, QUICKLIME, lime);
    f.add_belt(v(0, 0, 1), SOUTH);
    f.add_storage(v(0, 0, 2));
    f
}

#[test]
fn a_blast_furnace_makes_steel_at_its_front_and_slag_at_its_side() {
    let mut f = blast_furnace(4, 2, 2);
    f.add_belt(v(2, 0, 0), EAST);
    f.add_storage(v(3, 0, 0));
    run(&mut f, 11.0, |_| {});
    assert_eq!(f.storage_count_at(v(0, 0, 2), STEEL_INGOT), 2, "4 s a batch, no power needed");
    assert_eq!(f.storage_count_at(v(3, 0, 0), SLAG.into()), 2);
    assert_eq!(f.processors[0].status, Status::NoInput);
}

#[test]
fn a_blast_furnace_takes_crushed_iron_or_ore_without_being_told_which() {
    let mut f = Factory::default();
    f.place(&mut World::new(1, 2), BLAST_FURNACE, IVec3::ZERO, NORTH, IVec3::ZERO, 0);
    research_done(&mut f, "Steelmaking");
    assert_eq!(f.insert(IVec3::ZERO, CRUSHED_IRON, 2), 0, "not before Ore Crushing");
    research_done(&mut f, "Ore Crushing");
    for (item, n) in [(CRUSHED_IRON, 4), (COAL_ORE.into(), 2), (QUICKLIME, 2)] {
        assert_eq!(f.insert(IVec3::ZERO, item, n), n);
    }
    run(&mut f, 8.05, |_| {});
    let furnace = &f.processors[0];
    assert_eq!((furnace.out.count(STEEL_INGOT), furnace.side.count(SLAG.into())), (2, 2));
    // Coal sitting in front of the iron in its slots doesn't make it wait for raw ore, and ore works as before.
    for (item, n) in [(COAL_ORE.into(), 1), (QUICKLIME, 1), (IRON_ORE.into(), 2)] {
        f.processors[0].input.add(item, n);
    }
    run(&mut f, 4.05, |_| {});
    assert_eq!(f.processors[0].out.count(STEEL_INGOT), 3);
    // Washed iron, after Ore Washing.
    for (item, n) in [(COAL_ORE.into(), 1), (QUICKLIME, 1), (WASHED_IRON, 2)] {
        assert_eq!(f.insert(IVec3::ZERO, item, n), if item == WASHED_IRON { 0 } else { n }, "not before Ore Washing");
    }
    research_done(&mut f, "Ore Washing");
    assert_eq!(f.insert(IVec3::ZERO, WASHED_IRON, 2), 2);
    run(&mut f, 4.05, |_| {});
    assert_eq!(f.processors[0].out.count(STEEL_INGOT), 4);
}

#[test]
fn one_input_cannot_crowd_the_others_out_of_a_blast_furnace() {
    let mut f = Factory::default();
    f.place(&mut World::new(1, 2), BLAST_FURNACE, IVec3::ZERO, NORTH, IVec3::ZERO, 0);
    research_done(&mut f, "Steelmaking");
    research_done(&mut f, "Ore Crushing");
    // A long belt of quicklime arrives first: it fills one slot (a stack) and no more.
    let lime = crate::item::stack_size(QUICKLIME);
    assert_eq!(f.insert(IVec3::ZERO, QUICKLIME, lime * 3), lime);
    assert_eq!(f.processors[0].input.slots.iter().filter(|s| s.item == QUICKLIME).count(), 1);
    // So crushed iron and coal still get in, and it works.
    assert_eq!(f.insert(IVec3::ZERO, CRUSHED_IRON, 2), 2);
    assert_eq!(f.insert(IVec3::ZERO, COAL_ORE.into(), 1), 1);
    run(&mut f, 4.05, |_| {});
    assert_eq!(f.processors[0].out.count(STEEL_INGOT), 1);
    // A machine holds at most a stack of an item (a one-slot smelter, a stack).
    let mut s = Factory::default();
    s.place(&mut World::new(1, 2), SMELTER, IVec3::ZERO, NORTH, IVec3::ZERO, 0);
    assert_eq!(s.insert(IVec3::ZERO, IRON_ORE.into(), 200), 64);
}

#[test]
fn every_recipe_input_fits_in_one_slot() {
    for r in crate::recipes::MACHINE_RECIPES.iter() {
        for &(item, n) in r.inputs {
            assert!(n <= crate::item::stack_size(item), "a recipe needs {n} of {item:?}, more than a stack");
        }
    }
}

#[test]
fn a_player_can_take_a_stuck_input_back_by_hand() {
    let mut f = Factory::default();
    research_done(&mut f, "Steelmaking");
    f.place(&mut World::new(1, 2), BLAST_FURNACE, IVec3::ZERO, NORTH, IVec3::ZERO, 0);
    f.insert(IVec3::ZERO, QUICKLIME, 10);
    f.insert(IVec3::ZERO, COAL_ORE.into(), 4);
    let slot = f.processors[0].input.slots.iter().position(|s| s.item == QUICKLIME).unwrap();
    let mut taken = Vec::new();
    f.take_slot(IVec3::ZERO, slot, |item, n| {
        taken.push((item, n));
        3
    });
    assert_eq!(taken, [(QUICKLIME, 10)]);
    assert_eq!(f.processors[0].input.count(QUICKLIME), 7, "what the taker couldn't hold stays");
    assert_eq!(f.processors[0].input.count(COAL_ORE.into()), 4);
    // An empty slot, a slot past the end and a missing machine do nothing.
    f.take_slot(IVec3::ZERO, 200, |_, _| panic!("nothing there"));
    f.take_slot(v(5, 5, 5), 0, |_, _| panic!("no machine"));
}

#[test]
fn crushed_iron_in_a_blast_furnace_waits_for_ore_crushing() {
    let f = Factory::default();
    assert!(!f.research.machine_recipes_unlocked()[crate::recipes::BLAST_CRUSHED_RECIPE as usize]);
}

#[test]
fn a_blast_furnace_with_nowhere_for_slag_stops_and_says_so() {
    let mut f = blast_furnace(40, 20, 20);
    run(&mut f, 90.0, |_| {});
    assert_eq!(f.storage_count_at(v(0, 0, 2), STEEL_INGOT), 16, "the side buffer holds 16 slag");
    let p = &f.processors[0];
    assert_eq!((p.status, p.side.count(SLAG.into())), (Status::OutputFull, 16));
    let text = f.describe(IVec3::ZERO).unwrap();
    assert!(text.contains("Side output full (Slag)"), "{text}");
    // Taking the slag by hand starts it again.
    let mut slag = 0;
    f.take_contents(IVec3::ZERO, |item, n| {
        slag += n * u32::from(item == SLAG.into());
        n
    });
    assert_eq!(slag, 16);
    run(&mut f, 5.0, |_| {});
    assert_eq!(f.storage_count_at(v(0, 0, 2), STEEL_INGOT), 17);
}

#[test]
fn a_blast_furnace_saves_its_byproduct_buffer() {
    let mut f = Factory::default();
    f.place(&mut World::new(1, 2), BLAST_FURNACE, IVec3::ZERO, EAST, IVec3::ZERO, 0);
    f.processors[0].side.add(SLAG.into(), 5);
    let mut w = ByteWriter::default();
    f.write_state(&mut w);
    let back = Factory::read_state(&mut World::new(1, 2), &mut ByteReader::new(&w.bytes)).unwrap();
    assert_eq!(back.processors[0].side.count(SLAG.into()), 5);
    assert!(back.processors[0].contents().contains(&Stack { item: SLAG.into(), count: 5 }));
    let mut again = ByteWriter::default();
    back.write_state(&mut again);
    assert!(again.bytes == w.bytes);
}

#[test]
fn a_mk3_smelter_is_electric_and_burns_nothing() {
    let ingots = |tier: u8| {
        let mut f = Factory::default();
        powered(&mut f);
        place(&mut f, SMELTER, IVec3::ZERO, tier);
        assert_eq!(f.insert(IVec3::ZERO, IRON_ORE.into(), 20), 20);
        let fuel = f.insert(IVec3::ZERO, COAL_ORE.into(), 1);
        run(&mut f, 3.05, |_| {});
        (f.smelter_at(IVec3::ZERO).out.count(IRON_INGOT), fuel, f.power.demand[0])
    };
    // A Mk3 makes 3 ingots a 1.5 s: 6 in 3 s at 40 kW, and takes no coal (the Mk1 fires up on the one).
    assert_eq!(ingots(2), (6, 0, 40));
    assert_eq!(ingots(0).1, 1);
}

#[test]
fn upgrading_a_burning_smelter_to_mk3_hands_it_to_the_grid() {
    let mut f = Factory::default();
    powered(&mut f);
    place(&mut f, SMELTER, IVec3::ZERO, 1);
    f.insert(IVec3::ZERO, IRON_ORE.into(), 20);
    assert!(f.upgrade(IVec3::ZERO) && f.next_upgrade(IVec3::ZERO).is_some_and(|s| s.tier == 3));
    run(&mut f, 3.05, |_| {});
    let s = f.smelter_at(IVec3::ZERO);
    assert_eq!((s.tier, s.energy(), s.out.count(IRON_INGOT), s.status), (2, Energy::Electric, 6, Status::Working));
}

#[test]
fn a_mk3_constructor_presses_three_times_as_fast_and_draws_45_kw() {
    let mut f = Factory::default();
    powered(&mut f);
    place(&mut f, CONSTRUCTOR, IVec3::ZERO, 2);
    assert!(f.set_recipe(IVec3::ZERO, Some(recipe_for(IRON_PLATE))).is_some());
    f.insert(IVec3::ZERO, IRON_INGOT, 20);
    run(&mut f, 4.05, |_| {});
    assert_eq!((f.constructor_at(IVec3::ZERO).out.count(IRON_PLATE), f.power.demand[0]), (6, 45));
}

#[test]
fn assemblers_and_blast_furnaces_work_faster_at_each_tier() {
    let motors = |tier: u8| {
        let mut f = Factory::default();
        powered(&mut f);
        f.place(&mut World::new(1, 2), ASSEMBLER, IVec3::ZERO, NORTH, IVec3::ZERO, tier);
        f.set_recipe(IVec3::ZERO, Some(recipe_for(MOTOR)));
        for (item, n) in [(IRON_ROD, 6), (GEAR, 12), (COPPER_WIRE, 24)] {
            f.insert(IVec3::ZERO, item, n);
        }
        run(&mut f, 5.05, |_| {});
        (f.processors[0].out.count(MOTOR), f.power.demand[0])
    };
    // A motor takes 5 s at Mk1, 2.5 s at Mk2 and 5/3 s at Mk3; the assembler draws 20, 40 and 60 kW.
    assert_eq!([motors(0), motors(1), motors(2)], [(1, 20), (2, 40), (3, 60)]);
    let steel = |tier: u8| {
        let mut f = Factory::default();
        f.place(&mut World::new(1, 2), BLAST_FURNACE, IVec3::ZERO, NORTH, IVec3::ZERO, tier);
        research_done(&mut f, "Steelmaking");
        for (item, n) in [(IRON_ORE.into(), 8), (COAL_ORE.into(), 4), (QUICKLIME, 4)] {
            f.insert(IVec3::ZERO, item, n);
        }
        run(&mut f, 4.05, |_| {});
        f.processors[0].out.count(STEEL_INGOT)
    };
    assert_eq!([steel(0), steel(1), steel(2)], [1, 2, 3]);
}

/// Research done, as if a lab had finished the tech named `name`.
fn research_done(f: &mut Factory, name: &str) {
    let tech = TECHS.iter().position(|t| t.name == name).unwrap() as u8;
    (0..TECHS[tech as usize].units).for_each(|_| f.research.add_unit(tech));
}

#[test]
fn an_assembler_builds_a_long_distance_pole_and_poles_come_from_logs() {
    use crate::block::{LOG, LONG_POLE, PLANKS};
    use crate::item::{ALUMINIUM_PLATE, STEEL_BEAM, STICK};
    let mut f = Factory::default();
    powered(&mut f);
    let gen = v(3, 3, 1);
    f.place(&mut World::new(1, 2), GENERATOR, gen, 0, gen, 1);
    f.insert(gen, COAL_ORE.into(), 64);
    f.research.complete_all();
    // A constructor saws planks from a log, another sticks from planks, an assembler makes poles from sticks and wire.
    place(&mut f, CONSTRUCTOR, v(0, 0, 0), 0);
    assert!(f.set_recipe(v(0, 0, 0), Some(recipe_for(PLANKS.into()))).is_some());
    assert_eq!(f.insert(v(0, 0, 0), LOG.into(), 1), 1);
    place(&mut f, CONSTRUCTOR, v(4, 0, 0), 0);
    assert!(f.set_recipe(v(4, 0, 0), Some(recipe_for(STICK))).is_some());
    assert_eq!(f.insert(v(4, 0, 0), PLANKS.into(), 2), 2);
    f.place(&mut World::new(1, 2), ASSEMBLER, v(0, 0, 3), NORTH, v(0, 0, 3), 0);
    assert!(f.set_recipe(v(0, 0, 3), Some(recipe_for(POLE.into()))).is_some());
    f.insert(v(0, 0, 3), STICK, 2);
    f.insert(v(0, 0, 3), COPPER_WIRE, 2);
    // A second assembler builds the tower: three kinds, steel beams, aluminium plates and wire.
    f.place(&mut World::new(1, 2), ASSEMBLER, v(4, 0, 3), NORTH, v(4, 0, 3), 0);
    assert!(f.set_recipe(v(4, 0, 3), Some(recipe_for(LONG_POLE.into()))).is_some());
    for (item, n) in [(STEEL_BEAM, 12), (ALUMINIUM_PLATE, 16), (COPPER_WIRE, 60)] {
        assert_eq!(f.insert(v(4, 0, 3), item, n), n, "a stack of each fits");
    }
    run(&mut f, 21.0, |_| {});
    assert_eq!(f.processors[0].out.count(PLANKS.into()), 4, "a log saws into four planks");
    assert_eq!(f.processors[1].out.count(STICK), 4);
    assert_eq!(f.processors[2].out.count(POLE.into()), 2);
    assert_eq!(f.processors[3].out.count(LONG_POLE.into()), 1);
}

#[test]
fn a_crusher_line_gives_one_and_a_half_ingots_an_ore() {
    // Box of ore, crusher, smelter (with coal), box: 40 ore make 20 batches of 3 crushed, 60 ingots.
    let mut f = Factory::default();
    powered(&mut f);
    research_done(&mut f, "Ore Crushing");
    feed(&mut f, v(0, 0, 0), EAST, IRON_ORE.into(), 40);
    place(&mut f, CRUSHER, v(2, 0, 0), 0);
    f.add_belt(v(3, 0, 0), EAST);
    place(&mut f, SMELTER, v(4, 0, 0), 0);
    feed(&mut f, v(4, 0, -2), SOUTH, COAL_ORE.into(), 20);
    f.add_belt(v(5, 0, 0), EAST);
    f.add_storage(v(6, 0, 0));
    run(&mut f, 200.0, |_| {});
    assert_eq!(f.storage_count_at(v(6, 0, 0), IRON_INGOT), 60, "1.5 ingots an ore");
    assert_eq!(f.processors[0].power(), 30);
}

#[test]
fn a_crusher_needs_its_research_and_grinds_slag_to_sand() {
    let mut f = Factory::default();
    powered(&mut f);
    place(&mut f, CRUSHER, IVec3::ZERO, 0);
    assert_eq!(f.insert(IVec3::ZERO, IRON_ORE.into(), 4), 0, "locked until Ore Crushing");
    research_done(&mut f, "Ore Crushing");
    assert_eq!(f.insert(IVec3::ZERO, SLAG.into(), 2), 2);
    run(&mut f, 1.0, |_| {});
    assert_eq!(f.power.demand[0], 30);
    run(&mut f, 1.05, |_| {});
    assert_eq!(f.processors[0].out.count(SAND.into()), 2, "a second a slag");
    let text = f.describe(IVec3::ZERO).unwrap();
    assert!(!text.starts_with("Mk"), "one-tier machines say no Mk: {text}");
}

#[test]
fn quartz_and_coal_become_circuits_through_an_arc_furnace_and_an_assembler() {
    let mut f = Factory::default();
    powered(&mut f);
    // The arc furnace (120 kW) and assembler (20 kW) need more than one small generator gives.
    for z in [-1, 1] {
        let gen = v(3, 3, z);
        f.place(&mut World::new(1, 2), GENERATOR, gen, 0, gen, 1);
        f.insert(gen, COAL_ORE.into(), 64);
    }
    research_done(&mut f, "Electronics");
    // Quartz from behind and coal from the left into the arc furnace; its silicon runs straight into an
    // assembler behind it, which also takes wire from its left and plates from its right.
    f.place(&mut World::new(1, 2), ARC_FURNACE, IVec3::ZERO, NORTH, IVec3::ZERO, 0);
    assert!(f.set_recipe(IVec3::ZERO, Some(recipe_for(SILICON))).is_some());
    feed(&mut f, v(0, 0, -3), SOUTH, QUARTZ_ORE.into(), 8);
    feed(&mut f, v(-2, 0, 0), EAST, COAL_ORE.into(), 8);
    f.add_belt(v(0, 0, 1), SOUTH);
    f.place(&mut World::new(1, 2), ASSEMBLER, v(0, 0, 3), NORTH, v(0, 0, 3), 0);
    assert!(f.set_recipe(v(0, 0, 3), Some(recipe_for(CIRCUIT))).is_some());
    feed(&mut f, v(-2, 0, 3), EAST, COPPER_WIRE, 24);
    feed(&mut f, v(3, 0, 3), 3, IRON_PLATE, 8);
    f.add_belt(v(0, 0, 4), SOUTH);
    f.add_storage(v(0, 0, 5));
    run(&mut f, 60.0, |_| {});
    // 8 quartz and 8 coal make 8 silicon (4 s each); every 3 wire, plate and silicon make 2 circuits.
    assert_eq!(f.storage_count_at(v(0, 0, 5), CIRCUIT), 16);
    assert_eq!(f.processors[0].power(), 120);
}

/// Moves everything `from` holds into `to` (what a belt between them would do), returning what moved.
fn carry(f: &mut Factory, from: IVec3, to: IVec3) -> u32 {
    let mut taken = Vec::new();
    f.take_contents(from, |item, n| {
        taken.push((item, n));
        n
    });
    taken.into_iter().map(|(item, n)| f.insert(to, item, n)).sum()
}

#[test]
fn bauxite_becomes_batteries_through_a_crusher_a_cell_a_constructor_and_an_assembler() {
    let mut f = Factory::default();
    powered(&mut f);
    // The cell draws 300 kW: four Mk2 generators and a second pole cover it.
    f.place(&mut World::new(1, 2), POLE, v(4, 3, 2), 0, v(4, 3, 2), 0);
    for (x, z) in [(3, -1), (3, 1), (4, -1), (4, 1)] {
        f.place(&mut World::new(1, 2), GENERATOR, v(x, 3, z), 0, v(x, 3, z), 1);
        f.insert(v(x, 3, z), COAL_ORE.into(), 64);
    }
    let (crusher, cell, constructor, assembler) = (v(0, 0, 0), v(0, 0, 4), v(6, 0, 0), v(6, 0, 4));
    assert_eq!(f.insert(crusher, BAUXITE_ORE.into(), 4), 0, "locked until Bauxite Processing");
    research_done(&mut f, "Bauxite Processing");
    research_done(&mut f, "Acids, Lye and Lubricants");
    place(&mut f, CRUSHER, crusher, 0);
    f.place(&mut World::new(1, 2), ELECTROLYTIC_CELL, cell, NORTH, cell, 0);
    place(&mut f, CONSTRUCTOR, constructor, 0);
    f.place(&mut World::new(1, 2), ASSEMBLER, assembler, NORTH, assembler, 0);
    assert!(f.set_recipe(cell, Some(recipe_for(ALUMINIUM_INGOT))).is_some());
    assert!(f.set_recipe(constructor, Some(recipe_for(ALUMINIUM_PLATE))).is_some());
    assert!(f.set_recipe(assembler, Some(recipe_for(BATTERY))).is_some());

    // 10 ore make 15 crushed bauxite (2 s a batch of 2 ore).
    assert_eq!(f.insert(crusher, BAUXITE_ORE.into(), 10), 10);
    run(&mut f, 10.1, |_| {});
    assert_eq!(f.processors[0].out.count(CRUSHED_BAUXITE), 15);
    // 15 crushed and 2 quicklime make 2 ingots (12 s a pair) and 2 slag, which waits at the byproduct hatch.
    assert_eq!(carry(&mut f, crusher, cell), 15);
    assert_eq!(f.insert(cell, QUICKLIME, 2), 2);
    run(&mut f, 12.5, |_| {});
    let cell_at = f.processors.iter().position(|p| p.pos == cell).unwrap();
    assert_eq!(
        (f.processors[cell_at].out.count(ALUMINIUM_INGOT), f.processors[cell_at].side.count(SLAG.into())),
        (2, 2)
    );
    // The ingots press to plates (3 s each), which an assembler turns into 2 alkaline batteries with wire and a lye
    // barrel (6 s), keeping the drum.
    assert_eq!(carry(&mut f, cell, constructor), 2);
    run(&mut f, 6.5, |_| {});
    assert_eq!(carry(&mut f, constructor, assembler), 2);
    f.insert(assembler, crate::item::LYE_BARREL, 1);
    f.insert(assembler, COPPER_WIRE, 8);
    run(&mut f, 6.5, |_| {});
    let assembler_at = f.processors.iter().position(|p| p.pos == assembler).unwrap();
    assert_eq!(f.processors[assembler_at].out.count(BATTERY), 2);
}

#[test]
fn a_chemical_plant_fills_two_acid_batteries_and_gives_the_barrel_back() {
    use crate::item::{ACID_BARREL, EMPTY_BARREL};
    let all = [true; crate::recipes::MACHINE_RECIPES.len()];
    let mut p = Processor::new(IVec3::ZERO, &super::refinery::PLANT_SPEC, 0);
    p.set_recipe(Some(crate::recipes::ACID_BATTERY_ROW));
    for (item, n) in [(ALUMINIUM_PLATE, 2), (COPPER_WIRE, 8), (ACID_BARREL, 1)] {
        assert_eq!(p.insert(item, n, &all), n, "{} fits", crate::item::name(item));
    }
    for _ in 0..7 * crate::TICK_RATE {
        p.step(&mut [], crate::factory::power::FULL_SPEED, &all);
    }
    assert_eq!((p.out.count(BATTERY), p.side.count(EMPTY_BARREL), p.input.total()), (2, 1, 0));
    let locked =
        Research::default().locked_by(crate::research::Unlock::MachineRecipe(crate::recipes::ACID_BATTERY_ROW));
    assert_eq!(locked.map(|t| TECHS[t as usize].name), Some("Acids, Lye and Lubricants"));
}

#[test]
fn lye_is_wood_ash_and_water_in_a_barrel_like_acid_and_unlocks_with_it() {
    use crate::item::{EMPTY_BARREL, LYE_BARREL, WOOD_ASH};
    use crate::recipes::{water_use, ACID_RECIPE, LYE_ROW, MACHINE_RECIPES};
    let r = &MACHINE_RECIPES[LYE_ROW as usize];
    assert_eq!((r.inputs, r.outputs), (&[(WOOD_ASH, 2), (EMPTY_BARREL, 1)][..], &[(LYE_BARREL, 1)][..]));
    assert!(super::refinery::PLANT_SPEC.recipe(LYE_ROW).is_some());
    assert_eq!(water_use(LYE_ROW), water_use(ACID_RECIPE));
    let tech = |row| Research::default().locked_by(crate::research::Unlock::MachineRecipe(row));
    assert_eq!(tech(LYE_ROW), Some(crate::research::ids::BAUXITE_PROCESSING));
    assert_eq!(
        tech(crate::recipes::BAUXITE_RECIPES[3]),
        Some(crate::research::ids::BAUXITE_PROCESSING),
        "the alkaline battery and lye unlock together at Bauxite Processing for the petroleum-free route"
    );
}

#[test]
fn an_arc_furnace_takes_only_its_recipes_inputs_a_stack_of_each() {
    let mut f = Factory::default();
    powered(&mut f);
    f.place(&mut World::new(1, 2), ARC_FURNACE, IVec3::ZERO, NORTH, IVec3::ZERO, 0);
    assert!(f.set_recipe(IVec3::ZERO, Some(recipe_for(SILICON))).is_some());
    assert_eq!(f.insert(IVec3::ZERO, QUARTZ_ORE.into(), 200), 64, "one stack, so coal still fits");
    assert_eq!(f.insert(IVec3::ZERO, COAL_ORE.into(), 5), 5);
    assert_eq!(f.insert(IVec3::ZERO, IRON_ORE.into(), 5), 0);
}

/// `cargo test --release bench_chemistry -- --ignored --nocapture`: one tick of a Milestone 10 plant on one grid, 20
/// dry water wheels (each reads 30 cells of world a tick), 8 working reactors, 8 refineries, 8 diesel generators,
/// 4 winches and four riders asking the hoist rate every tick.
#[test]
#[ignore]
fn bench_chemistry() {
    use crate::block::{DIESEL_GENERATOR, HOIST, REACTOR, REFINERY, WATER_WHEEL, WINCH};
    let (mut world, mut f) = (World::new(1, 2), Factory::default());
    let mut put = |f: &mut Factory, block, x: i32, z: i32| {
        let pos = IVec3::new(x, 100, z);
        f.place(&mut world, block, pos, 0, pos - IVec3::new(0, 1, 0), if block == POLE { 3 } else { 0 });
    };
    for (row, block) in [WATER_WHEEL, REACTOR, REFINERY, DIESEL_GENERATOR, WINCH].into_iter().enumerate() {
        for i in 0..if block == WATER_WHEEL { 20 } else { 8 } {
            put(&mut f, block, i * 8, row as i32 * 8);
        }
    }
    for x in (0..160).step_by(8) {
        for z in (0..48).step_by(8) {
            put(&mut f, POLE, x + 4, z + 4);
        }
    }
    for p in f.processors.iter_mut().filter(|p| p.spec.block == REACTOR) {
        p.input.add(crate::item::FUEL_CELL, 4);
    }
    let mut events = Vec::new();
    let (mut worst, mut at, start) = (std::time::Duration::ZERO, 0, std::time::Instant::now());
    for tick in 0..3000u64 {
        let t = std::time::Instant::now();
        f.update(&mut world, tick, &mut events);
        for i in 0..4 {
            f.hoist_rate(Vec3::new(i as f64 * 8.0, 100.0, 0.0), &mut |_, _, _| HOIST);
        }
        if tick > 0 && t.elapsed() > worst {
            (worst, at) = (t.elapsed(), tick); // tick 0 generates the chunks the wheels read: the game has them loaded
        }
    }
    println!("chemistry: {:?} a tick on average, {worst:?} worst (tick {at})", start.elapsed() / 3000);
}

#[test]
fn a_depot_from_before_the_perks_loads_with_empty_perk_buffers() {
    let mut p = Processor::new(IVec3::new(4, 5, 6), spec(crate::block::TOWN_DEPOT).unwrap(), 0);
    p.out.add(STONE_BRICKS.into(), 30);
    // Save 51 wrote no perk buffers: no input slots, and no out buffer with its round-robin position at the end.
    (p.input, p.side) = (Buffer::new(0), Buffer::new(0));
    let mut w = ByteWriter::default();
    p.write_state(&mut w);
    w.bytes.truncate(w.bytes.len() - 4);
    let mut r = ByteReader::new(&w.bytes);
    r.version = 51;
    let back = Processor::read_state(&mut r).expect("a save-51 depot loads");
    assert_eq!(r.u8(), None, "every byte read");
    assert_eq!((back.input.slots.len(), back.side.slots.len()), (8, 8));
    assert_eq!(back.out.count(STONE_BRICKS.into()), 30);
}

#[test]
fn a_constructor_fed_pine_logs_saws_pine_planks_and_oak_logs_still_make_oak() {
    use crate::wood::{item as wood_item, Form};
    let planks = |logs: ItemId| {
        let mut f = Factory::default();
        powered(&mut f);
        place(&mut f, CONSTRUCTOR, IVec3::ZERO, 0);
        assert!(f.set_recipe(IVec3::ZERO, Some(recipe_for(crate::block::PLANKS.into()))).is_some());
        assert_eq!(f.insert(IVec3::ZERO, logs, 2), 2, "takes the logs");
        run(&mut f, 12.0, |_| {});
        let out = &f.constructor_at(IVec3::ZERO).out;
        (0..crate::wood::WOODS).map(|w| out.count(wood_item(w, Form::Planks))).collect::<Vec<u32>>()
    };
    let mut pine = vec![0; crate::wood::WOODS];
    pine[2] = 8;
    let mut oak = vec![0; crate::wood::WOODS];
    oak[0] = 8;
    assert_eq!(planks(wood_item(2, Form::Log)), pine, "two logs sawn, four planks each, all pine");
    assert_eq!(planks(wood_item(0, Form::Log)), oak);
}

#[test]
fn a_depot_takes_any_wood_where_its_town_asks_for_planks() {
    use super::specs::spec;
    use crate::factory::Want;
    let planks: ItemId = crate::block::PLANKS.into();
    let pine = crate::wood::item(2, crate::wood::Form::Planks);
    let mut depot = Processor::new(IVec3::ZERO, spec(crate::block::TOWN_DEPOT).unwrap(), 0);
    depot.extra = Extra::Depot { wants: vec![Want { item: planks, cap: 100, perk: false, bonus: false }] };
    assert_eq!(depot.room_for(pine, &[]), 100, "pine planks fit where the town wants planks");
    assert_eq!(depot.insert(pine, 60, &[]), 60);
    assert_eq!(depot.insert(planks, 60, &[]), 40, "the cap counts every wood");
    assert_eq!(depot.room_for(crate::wood::item(2, crate::wood::Form::Log), &[]), 0, "a log is no planks");
}

#[test]
fn food_and_wool_take_only_the_depot_slots_its_goods_leave_free() {
    use super::specs::spec;
    use crate::factory::Want;
    use crate::item::{FLOUR, IRON_PLATE};
    let mut depot = Processor::new(IVec3::ZERO, spec(crate::block::TOWN_DEPOT).unwrap(), 0);
    let stack = crate::item::stack_size(IRON_PLATE);
    let slots = depot.out.slots.len() as u32;
    // The town wants all but two slots of iron plates; flour is a bonus it never asks for.
    let wants = vec![
        Want { item: IRON_PLATE, cap: (slots - 2) * stack, perk: false, bonus: false },
        Want { item: FLOUR, cap: 1000, perk: false, bonus: true },
    ];
    depot.extra = Extra::Depot { wants };
    let flour = crate::item::stack_size(FLOUR);
    assert_eq!(depot.room_for(FLOUR, &[]), 2 * flour, "two free slots for flour, the rest kept for plates");
    assert_eq!(depot.insert(FLOUR, 5 * flour, &[]), 2 * flour);
    assert_eq!(depot.insert(IRON_PLATE, slots * stack, &[]), (slots - 2) * stack, "the plates still fit");
}
