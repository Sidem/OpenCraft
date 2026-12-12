use super::*;
use crate::block::{
    ARC_FURNACE, ASSEMBLER, BELT, BLAST_FURNACE, CONSTRUCTOR, DRONE_PORT, GENERATOR, POLE, PUMP, QUARRY, RAIL, SMELTER,
    SOLAR_PANEL, STORAGE, TURBINE,
};
use crate::lessons::SIDE_BIT;
use crate::math::IVec3;
use crate::settlements::Settlements;
use crate::world::World;

fn place(f: &mut Factory, block: crate::block::BlockId, x: i32) {
    let pos = IVec3::new(x, 0, 0);
    f.place(&mut World::new(1, 2), block, pos, 0, pos, 0);
}

#[test]
fn a_tip_done_once_stays_done_in_the_world_and_its_save() {
    use crate::action::Action;
    use crate::bytes::{ByteReader, ByteWriter};
    use crate::sim::{PlayerId, Sim};
    let mut sim = Sim::new(7, 2);
    sim.apply(PlayerId(0), Action::Give { item: IRON_ORE.into(), count: 3 });
    sim.step();
    assert_eq!(sim.hints_reached, 1, "found ore");
    // The ore is used up or put away: the live progress goes back, the world's does not.
    sim.players[0].as_mut().unwrap().inventory = Inventory::default();
    for _ in 0..2 * crate::TICK_RATE {
        sim.step();
    }
    let inv = &sim.players[0].as_ref().unwrap().inventory;
    assert_eq!(progress(inv, &sim.factory), 0);
    assert_eq!(sim.hints_reached, 1);

    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(7, 2);
    back.read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    assert_eq!(back.hints_reached, 1, "saved with the world");
}

#[test]
fn hints_follow_what_the_player_has_done() {
    let (mut inv, mut f) = (Inventory::default(), Factory::default());
    assert_eq!(progress(&inv, &f), 0);
    inv.add(IRON_ORE.into(), 3);
    assert_eq!(progress(&inv, &f), 1, "found ore");
    inv.add(IRON_INGOT, 2);
    assert_eq!(progress(&inv, &f), 2, "smelted");
    inv.add(MINER.into(), 1);
    assert_eq!(progress(&inv, &f), 3, "crafted a miner");
    place(&mut f, MINER, 0);
    assert_eq!(progress(&inv, &f), 4, "placed it");
    place(&mut f, GENERATOR, 5);
    assert_eq!(progress(&inv, &f), 4, "a generator but no pole yet");
    place(&mut f, POLE, 8);
    assert_eq!(progress(&inv, &f), 5, "powered");
    assert!(HINTS[4].text.contains("dig straight down"), "where more stone is");
    place(&mut f, BELT, 1);
    assert_eq!(progress(&inv, &f), 5, "a belt but no box yet");
    place(&mut f, STORAGE, 2);
    assert_eq!(progress(&inv, &f), 6);
    place(&mut f, SMELTER, 3);
    assert_eq!(progress(&inv, &f), 7);
    place(&mut f, CONSTRUCTOR, 4);
    assert_eq!(progress(&inv, &f), 8);
    place(&mut f, QUARRY, 7);
    assert_eq!(progress(&inv, &f), 9, "stone by machine");
    f.research.add_unit(crate::research::ids::UNDERPASSES);
    assert_eq!(progress(&inv, &f), 10, "researching a lab tech");
    place(&mut f, PUMP, 6);
    assert_eq!(progress(&inv, &f), 11, "moved water");
    let mechanics = TECHS.iter().position(|t| t.name == "Mechanics").unwrap() as u8;
    (0..TECHS[mechanics as usize].units).for_each(|_| f.research.add_unit(mechanics));
    assert_eq!(progress(&inv, &f), 12, "kits");
    place(&mut f, ASSEMBLER, 20);
    assert_eq!(progress(&inv, &f), 13);
    place(&mut f, BLAST_FURNACE, 30);
    assert_eq!(progress(&inv, &f), 14);
    place(&mut f, TURBINE, 40);
    assert_eq!(progress(&inv, &f), 15);
    place(&mut f, ARC_FURNACE, 50);
    assert_eq!(progress(&inv, &f), 16, "silicon");
    let n = HINTS.len() - 9; // the chemistry hints (oil, nuclear, gold), the compute and the orbit hints come last
    f.research.open_ring(crate::research::Ring::Violet);
    assert_eq!(progress(&inv, &f), n - 8, "violet science");
    place(&mut f, SOLAR_PANEL, 60);
    assert_eq!(progress(&inv, &f), n - 7, "solar");
    f.research.finish("Construction Drones");
    assert_eq!(progress(&inv, &f), n - 7, "researching drones is not yet a port");
    place(&mut f, DRONE_PORT, 70);
    assert_eq!(progress(&inv, &f), n - 6, "a drone port");
    assert_eq!(f.insert(IVec3::new(70, 0, 0), crate::item::DRONE, 2), 2);
    assert_eq!(progress(&inv, &f), n - 5, "drones in it: ghost mode is the next tip");
    inv.worn[4] = crate::item::JETPACK;
    assert_eq!(progress(&inv, &f), n - 4, "flying");
    inv.add(crate::item::PLANNER, 1);
    assert_eq!(progress(&inv, &f), n - 3, "terraforming");
    let bauxite = TECHS.iter().position(|t| t.name == "Bauxite Processing").unwrap() as u8;
    (0..TECHS[bauxite as usize].units).for_each(|_| f.research.add_unit(bauxite));
    assert_eq!(progress(&inv, &f), n - 2, "far ground");
    place(&mut f, RAIL, 80);
    assert_eq!(progress(&inv, &f), n - 1, "rails");
    inv.add(crate::item::HOVER_PACK, 1);
    assert_eq!(progress(&inv, &f), n, "the older hints are done");
    place(&mut f, crate::block::PUMPJACK, 90);
    assert_eq!(progress(&inv, &f), n + 1, "oil");
    place(&mut f, crate::block::REACTOR, 100);
    assert_eq!(progress(&inv, &f), n + 2, "nuclear");
    f.research.open_ring(crate::research::Ring::Gold);
    assert_eq!(progress(&inv, &f), n + 3, "gold science");
    place(&mut f, crate::block::DATACENTER, 110);
    assert_eq!(progress(&inv, &f), n + 4, "compute");
    place(&mut f, crate::block::LASER_EMITTER, 120);
    assert_eq!(progress(&inv, &f), n + 5, "lasers");
    let survey = TECHS.iter().position(|t| t.name == "AI Survey").unwrap() as u8;
    (0..TECHS[survey as usize].units).for_each(|_| f.research.add_unit(survey));
    assert_eq!(progress(&inv, &f), n + 6, "smarter tools");
    place(&mut f, crate::block::LAUNCH_SITE, 130);
    assert_eq!(progress(&inv, &f), n + 7, "a launch site");
    f.orbit.launch(crate::item::SURVEY_SATELLITE, IVec3::ZERO, 0);
    assert_eq!(progress(&inv, &f), n + 7, "a survey satellite is not yet the other kinds");
    f.orbit.launch(crate::item::POWER_SATELLITE, IVec3::ZERO, 0);
    assert_eq!(progress(&inv, &f), n + 8, "satellites of another kind");
    place(&mut f, crate::block::POD_LAUNCHER, 150);
    assert_eq!(progress(&inv, &f), HINTS.len(), "all done");
    assert!(HINTS.iter().all(|h| !h.text.is_empty()));
    // Markup the host draws (`web/src/ui/hints.ts`): `*words*` and `[keys]` come in closed pairs.
    for h in HINTS {
        assert_eq!(h.text.matches('*').count() % 2, 0, "{}", h.text);
        assert_eq!(h.text.matches('[').count(), h.text.matches(']').count(), "{}", h.text);
    }
}

#[test]
fn a_later_step_skips_the_earlier_hints() {
    let (inv, mut f) = (Inventory::default(), Factory::default());
    place(&mut f, SMELTER, 0);
    assert_eq!(progress(&inv, &f), 2, "a furnace but no miner");
    place(&mut f, BELT, 1);
    place(&mut f, STORAGE, 2);
    assert_eq!(progress(&inv, &f), 2, "the opening's line (furnace, belts, boxes) leaves the miner tips");
    place(&mut f, MINER, 3);
    place(&mut f, GENERATOR, 4);
    assert_eq!(progress(&inv, &f), 7, "a powered miner beside a belt line with a smelter");
}

#[test]
fn town_tips_show_once_settlements_is_researched_and_clear_as_the_town_grows() {
    let mut f = Factory::default();
    let mut s = Settlements::default();
    let base = SIDE_BASE as u32;
    assert!(side(&f, &s, 0).is_empty(), "not researched yet");
    let settlements = TECHS.iter().position(|t| t.name == "Settlements").unwrap() as u8;
    (0..TECHS[settlements as usize].units).for_each(|_| f.research.add_unit(settlements));
    let food = base + crate::hints::FOOD_SIDE as u32;
    let fish = food + 3;
    assert_eq!(side(&f, &s, 0), [base, base + 1, base + 2, food, fish]);
    assert_eq!(side(&f, &s, 1 << SIDE_BIT), [base + 1, base + 2, food, fish], "a taught tip stays away");
    assert!(text(food as usize).starts_with("Food:"));
    assert!(text(base as usize).starts_with("Found a town"));
    assert_eq!(text(base as usize + 9), "");
    let before = progress(&Inventory::default(), &f);
    s.towns.push(crate::settlements::Town::new(IVec3::new(0, 70, 900), 0));
    assert_eq!(side(&f, &s, 0), [base + 1, base + 2, food, fish], "founded");
    s.made.insert(crate::item::OILY_FISH);
    assert_eq!(side(&f, &s, 0), [base + 1, base + 2, food], "a fish on the rod");
    s.towns[0].built = 1;
    assert_eq!(side(&f, &s, 0), [base + 2, food], "its camp stands; the food tip waits for its first meal");
    assert_eq!(progress(&Inventory::default(), &f), before, "side tips never move the main order");
    place(&mut f, RAIL, 0);
    assert_eq!(side(&f, &s, 0), [food], "a rail line can carry its goods");
    let fed = 1 << (SIDE_BIT as usize + crate::hints::FOOD_SIDE);
    assert!(side(&f, &s, fed).is_empty(), "a town has eaten (`settlements/run.rs` teaches it)");
}

/// The Fields & Crops and Pastures tips come with their techs and go for good once a tractor works and a herd grazes:
/// a depot without power or a gate without animals still needs its tip.
#[test]
fn the_farm_tips_stay_until_the_tractor_works_and_a_herd_grazes() {
    use crate::block::{AIR, FARM_DEPOT, GRASS, PASTURE_GATE, WOOD_FENCE};
    use crate::sim::Sim;
    let tip = |name: &str| SIDE_HINTS.iter().position(|h| h.after == name).unwrap() as u32 + SIDE_BASE as u32;
    let (fields, pastures) = (tip("Fields & Crops"), tip("Pastures"));
    let mut sim = Sim::new(1337, 2);
    let shown = |sim: &Sim| {
        let open = side(&sim.factory, &sim.settlements, sim.taught);
        (open.contains(&fields), open.contains(&pastures))
    };
    assert_eq!(shown(&sim), (false, false));
    sim.factory.research.finish("Fields & Crops");
    assert_eq!(shown(&sim), (true, false));
    sim.factory.research.finish("Pastures");
    assert_eq!(shown(&sim), (true, true));

    // A fenced 6×6 lawn high in the air, its gate in the fence.
    let y = 150;
    for x in 0..8 {
        for z in 0..8 {
            sim.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            let edge = x == 0 || z == 0 || x == 7 || z == 7;
            sim.world.set_block_anywhere(IVec3::new(x, y, z), if edge { WOOD_FENCE } else { AIR });
        }
    }
    let gate = IVec3::new(3, y, 0);
    sim.world.set_block_anywhere(gate, AIR);
    place_at(&mut sim, PASTURE_GATE, gate);
    place_at(&mut sim, FARM_DEPOT, IVec3::new(40, y, 40));
    let second = |sim: &mut Sim| (0..2 * crate::TICK_RATE).for_each(|_| sim.step());
    second(&mut sim);
    assert_eq!(shown(&sim), (true, true), "an empty pen and a depot without power");
    assert_eq!(sim.factory.insert(gate, crate::item::CATTLE_CRATE, 1), 1);
    second(&mut sim);
    assert_eq!(shown(&sim), (true, false), "cattle behind the gate");
    let bit = SIDE_BIT + pastures - SIDE_BASE as u32;
    assert!(sim.taught & (1 << bit) != 0, "and taught for good");
}

fn place_at(sim: &mut crate::sim::Sim, block: crate::block::BlockId, pos: IVec3) {
    sim.world.set_block_anywhere(pos, block);
    sim.factory.place(&mut sim.world, block, pos, 0, pos, 0);
}

/// A rod needs no tech, so coming near circling sea birds opens the fishing tip in a world without towns; walking on
/// keeps it, and the first fish ends it.
#[test]
fn sea_birds_nearby_open_the_fishing_tip_before_any_town() {
    let tip = (SIDE_BASE + super::FISH_SIDE) as u32;
    let mut g = crate::Game::new(1337, 2);
    assert!(g.hint_text(tip).starts_with("Go fishing"));
    assert_eq!(g.sim.fish.ground(g.sim.world.generator(), (0, 0)).map(|f| f.hot.is_empty()), Some(false));
    let (x, z) = g.sim.fish.ground(g.sim.world.generator(), (0, 0)).unwrap().hot[0];
    let eye = |x: i32, z: i32| crate::math::Vec3::new(f64::from(x), 70.0, f64::from(z));
    g.render_eye = eye(x + 5_000, z);
    g.scan_birds();
    let far = g.need.birds;
    g.render_eye = eye(x + 40, z);
    g.need.birds = false;
    g.scan_birds();
    assert!(g.need.birds && g.hint_side().contains(&tip), "birds 40 blocks off (far: {far})");
    g.render_eye = eye(0, 0);
    assert!(g.hint_side().contains(&tip), "it stays while the player walks on");
    g.sim.settlements.made.insert(crate::item::WHITE_FISH);
    g.run_ticks(crate::TICK_RATE + 1);
    assert!(!g.hint_side().contains(&tip), "done with the first fish");
}

/// Tip markup the host draws comes in closed pairs, and a tech of that name exists.
#[test]
fn side_tips_are_well_formed() {
    for h in SIDE_HINTS {
        assert!(TECHS.iter().any(|t| t.name == h.after), "{}", h.after);
        assert_eq!(h.text.matches('*').count() % 2, 0, "{}", h.text);
        assert_eq!(h.text.matches('[').count(), h.text.matches(']').count(), "{}", h.text);
    }
}

#[test]
fn the_food_tip_only_names_a_wild_field_where_one_grows() {
    use crate::worldgen::{WorldGen, WORLDGEN_VERSION};
    let tip = (super::SIDE_BASE + super::FOOD_SIDE) as u32;
    let game = |version| crate::Game::with_generator(WorldGen::with_version(1337, version), 2);
    let new = game(WORLDGEN_VERSION).hint_text(tip);
    assert!(new.contains("wild field of *potatoes*") && !new.contains("harbour"), "{new}");
    // Worlds from the last release (version 15) have no wild fields: a harbour trades the first seed there.
    let old = game(15);
    assert!(old.sim.world.generator().wild_fields_around(0, 0).is_empty());
    let text = old.hint_text(tip);
    assert!(text.contains("harbour") && !text.contains("wild"), "{text}");
    assert!(old.sim.settlements.offers(crate::item::POTATO), "and the harbour does offer potatoes, never made before");
}
