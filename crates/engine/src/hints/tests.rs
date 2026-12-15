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
    assert!(HINTS[4].text.contains("stepped trench") && HINTS[4].text.contains("shallow stone"), "where more stone is");
    assert!(HINTS[4].text.contains("22 iron") && HINTS[4].text.contains("8 copper"), "first small grid budget");
    place(&mut f, BELT, 1);
    assert_eq!(progress(&inv, &f), 5, "a belt but no box yet");
    place(&mut f, STORAGE, 2);
    assert_eq!(progress(&inv, &f), 6);
    place(&mut f, SMELTER, 3);
    place(&mut f, BELT, 4);
    assert_eq!(progress(&inv, &f), 7);
    place(&mut f, CONSTRUCTOR, 6);
    assert_eq!(progress(&inv, &f), 8);
    place(&mut f, QUARRY, 7);
    assert_eq!(progress(&inv, &f), 9, "stone by machine");
    f.research.add_unit(crate::research::ids::UNDERPASSES);
    assert_eq!(progress(&inv, &f), 10, "researching a lab tech");
    let mechanics = TECHS.iter().position(|t| t.name == "Mechanics").unwrap() as u8;
    (0..TECHS[mechanics as usize].units).for_each(|_| f.research.add_unit(mechanics));
    assert_eq!(progress(&inv, &f), 11, "kits");
    place(&mut f, ASSEMBLER, 20);
    assert_eq!(progress(&inv, &f), 12);
    place(&mut f, BLAST_FURNACE, 30);
    assert_eq!(progress(&inv, &f), 13);
    place(&mut f, PUMP, 35);
    assert_eq!(progress(&inv, &f), 14, "moved water before steam");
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
    place(&mut f, MINER, 10);
    place(&mut f, GENERATOR, 14);
    place(&mut f, POLE, 12);
    assert_eq!(progress(&inv, &f), 5, "a powered miner without an adjacent belt/box still shows carry-ore");
    place(&mut f, BELT, 11);
    assert_eq!(progress(&inv, &f), 7, "a powered miner feeding a belt with a belt-fed smelter skips to constructor");
}

#[test]
fn opening_scene_never_auto_skips_carry_ore_or_smelter_tips() {
    let mut g = crate::Game::new_normal(2024, 2);
    let o = g.sim.opening.unwrap();
    let (coal, iron) = (o.coal.unwrap(), o.iron.unwrap());
    let up = IVec3::new(0, 1, 0);
    // Finish the opening with two coal miners.
    place_at(&mut g.sim, COAL_MINER, coal + up);
    place_at(&mut g.sim, COAL_MINER, iron + up);
    g.sim.opening.as_mut().unwrap().progress = crate::opening::Progress::Over;
    assert_eq!(g.hint_progress(), 4, "starts on Go electric");

    // Placing only a generator + pole (still only coal miners) does NOT finish Go electric or skip Tips 6-7.
    let gen = iron + IVec3::new(0, 1, 4);
    place_at(&mut g.sim, GENERATOR, gen);
    place_at(&mut g.sim, POLE, gen + IVec3::new(2, 0, 0));
    assert_eq!(g.hint_progress(), 4, "still needs an electric Miner Mk1");

    // Placing an electric Miner Mk1 finishes Go electric -> lands on Tip 6 (Carry the ore away), NOT Tip 8!
    let mk1 = iron + IVec3::new(2, 1, 0);
    place_at(&mut g.sim, MINER, mk1);
    assert_eq!(g.hint_progress(), 5, "shows Carry the ore away despite opening belts and boxes");

    // Adding a belt beside the Miner Mk1 finishes Tip 6 -> lands on Tip 7 (Ingots by belt), NOT Tip 8!
    let belt = mk1 + IVec3::new(1, 0, 0);
    place_at(&mut g.sim, BELT, belt);
    assert_eq!(g.hint_progress(), 6, "shows Ingots by belt despite the opening scene's furnace");

    // Adding a smelter beside that belt finishes Tip 7 -> moves on to Tip 8 (Constructor).
    place_at(&mut g.sim, SMELTER, belt + IVec3::new(1, 0, 0));
    assert_eq!(g.hint_progress(), 7, "now advances to Make parts (Constructor)");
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
    assert_eq!(shown(&sim), (true, false), "Pastures hint waits until a harbour camp can supply breeding pairs");
    let mut harbour = crate::settlements::Town::new(IVec3::new(0, 70, 900), crate::settlements::HARBOUR);
    harbour.built = 1;
    sim.settlements.towns.push(harbour);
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
    let with_hut = crate::Game::new_normal(1337, 2).hint_text(tip);
    assert!(with_hut.contains("hut's garden") && with_hut.contains("wild field"), "{with_hut}");
    // Worlds from the last release (version 15) have no wild fields: a harbour trades the first seed there.
    let old = game(15);
    assert!(old.sim.world.generator().wild_fields_around(0, 0).is_empty());
    let text = old.hint_text(tip);
    assert!(text.contains("harbour") && !text.contains("wild"), "{text}");
    assert!(old.sim.settlements.offers(crate::item::POTATO), "and the harbour does offer potatoes, never made before");
}

#[test]
fn drones_hint_names_live_next_missing_prerequisite_and_labels_are_current() {
    let mut g = crate::Game::new(1337, 2);
    g.sim.factory.research.open_ring(crate::research::Ring::Violet);
    for name in ["Electronics", "Ore Crushing", "Glass", "Fluid Handling", "Processors", "Robotics"] {
        g.sim.factory.research.finish(name);
    }
    let text = g.hint_text(super::DRONES as u32);
    assert!(text.contains("*Bauxite Processing*"), "should point to Bauxite Processing next: {text}");
    g.sim.factory.research.finish("Bauxite Processing");
    let text = g.hint_text(super::DRONES as u32);
    assert!(text.contains("*Construction Drones*"), "should point to Construction Drones once prereqs done: {text}");
    for h in HINTS {
        assert!(!h.text.contains("Red tech") && !h.text.contains("Red *deeds*"), "stale Red label: {}", h.text);
        assert!(!h.text.contains("Oil Processing"), "stale Oil Processing label: {}", h.text);
    }
}

/// `FOOD-LESSONS`: contextual food lessons stay silent during opening miners, only trigger when inputs are available,
/// yield cleanly when an input is missing, skip out-of-order completed actions, remain dismissible & recoverable in
/// the guide, never gate the industrial route, and never recommend processing founders.
#[test]
fn food_lessons_follow_available_inputs_yield_when_missing_and_protect_founders() {
    use crate::action::Action;
    use crate::block::{AIR, GRASS, PASTURE_GATE, PLANKS, WOOD_FENCE};
    use crate::hints::{next_food_lesson, FoodLessonId, FOOD_LESSON_COUNT};
    use crate::item::{BRAN, CATTLE_PAIR, MILK, POTATO, WHITE_FISH};
    use crate::sim::{PlayerId, Sim};

    const P0: PlayerId = PlayerId(0);

    // 1. Silent during opening belt/miner lesson; activates once opening finishes.
    let mut g = crate::Game::new_normal(22, 2);
    assert_eq!(next_food_lesson(&g.sim, P0, 0), None, "never replaces opening belt/miner prompt");
    g.sim.opening.as_mut().unwrap().progress = crate::opening::Progress::Over;
    let (id, _) = next_food_lesson(&g.sim, P0, 0).expect("ripe potatoes ready");
    assert_eq!(id, FoodLessonId::PickPotatoes);

    // At night, an unsheltered hut bunk prioritizes PatchRoof ahead of PickPotatoes so the player can rest.
    g.sim.tick = crate::daytime::DAY_TICKS * 3 / 4; // dark (~01:00)
    assert!(crate::daytime::is_dark(g.sim.tick));
    let (night_id, night_text) = next_food_lesson(&g.sim, P0, 0).expect("patch roof at night");
    assert_eq!(night_id, FoodLessonId::PatchRoof);
    assert!(night_text.contains("rest through the night"), "{night_text}");
    g.sim.tick = 0;

    // Dismissing PickPotatoes yields cleanly to PatchRoof (since no potato held yet for CookPotato, no sown field yet!).
    let mask = 1u32 << (FoodLessonId::PickPotatoes as u8);
    assert_eq!(next_food_lesson(&g.sim, P0, mask).map(|x| x.0), Some(FoodLessonId::PatchRoof));
    // Every dismissed lesson remains recoverable in the guide.
    assert!(!g.food_lesson_text(FoodLessonId::PickPotatoes as u32, mask).is_empty());
    assert_eq!(g.food_lesson_count() as usize, FOOD_LESSON_COUNT);

    // 2. Harvest 1 cell -> CookPotato becomes actionable (potatoes + starter stove available).
    let hut = g.sim.opening.unwrap().hut.unwrap();
    g.act(Action::Harvest { pos: hut.garden });
    g.run_ticks(1);
    assert_eq!(next_food_lesson(&g.sim, P0, 0).map(|x| x.0), Some(FoodLessonId::CookPotato));

    // Patch roof out of order -> PatchRoof automatically completes and never nags later.
    g.sim.world.set_block_anywhere(hut.roof_gap, PLANKS);
    let mask_cook = 1u32 << (FoodLessonId::CookPotato as u8);
    assert_ne!(next_food_lesson(&g.sim, P0, mask_cook).map(|x| x.0), Some(FoodLessonId::PatchRoof));

    // 3. Sow 1 potato -> InspectGrowth becomes actionable; dismiss -> HarbourPotatoes waits for an awake harbour!
    let slot = g.inventory().slots.iter().position(|s| s.item == POTATO).unwrap() as u8;
    g.act(Action::Sow { pos: hut.garden, slot });
    g.run_ticks(1);
    assert_eq!(next_food_lesson(&g.sim, P0, mask_cook).map(|x| x.0), Some(FoodLessonId::InspectGrowth));
    let mask3 = mask_cook | (1u32 << (FoodLessonId::InspectGrowth as u8));
    assert_eq!(next_food_lesson(&g.sim, P0, mask3), None, "no harbour/fish/pair yet -> yields quietly");

    // 4. Catch fish -> CookCatch; hold cattle pair -> ClosePasture; milk -> DairyOrManure; bran + harbour -> chickens.
    let mut s = Sim::new(77, 1);
    s.codex.record(WHITE_FISH);
    assert_eq!(next_food_lesson(&s, P0, 0).map(|x| x.0), Some(FoodLessonId::CookCatch));
    let m_fish = 1u32 << (FoodLessonId::CookCatch as u8);

    s.apply(P0, Action::Give { item: CATTLE_PAIR, count: 1 });
    assert_eq!(next_food_lesson(&s, P0, m_fish).map(|x| x.0), Some(FoodLessonId::ClosePasture));
    let m_past = m_fish | (1u32 << (FoodLessonId::ClosePasture as u8));

    s.apply(P0, Action::Give { item: MILK, count: 4 });
    assert_eq!(next_food_lesson(&s, P0, m_past).map(|x| x.0), Some(FoodLessonId::DairyOrManure));
    let m_dairy = m_past | (1u32 << (FoodLessonId::DairyOrManure as u8));

    // Secondary species needs an awake built harbour + bran.
    s.apply(P0, Action::Give { item: BRAN, count: 2 });
    assert_eq!(next_food_lesson(&s, P0, m_dairy), None, "missing harbour -> yields instead of nagging");
    let mut h = crate::settlements::Town::new(IVec3::new(300, 70, 300), crate::settlements::HARBOUR);
    h.built = 1;
    h.dormant = false;
    s.settlements.towns.push(h);
    let (sid, stext) = next_food_lesson(&s, P0, m_dairy).expect("harbour + bran offers chickens");
    assert_eq!(sid, FoodLessonId::SecondarySpecies);
    assert!(stext.contains("chickens"), "{stext}");
    let m_sec = m_dairy | (1u32 << (FoodLessonId::SecondarySpecies as u8));

    // 5. SurplusAdult NEVER recommends processing founders: stock a pen with founders only -> None!
    let y = 80;
    for z in -4..=4 {
        for x in -4..=4 {
            s.world.set_block_anywhere(IVec3::new(x, y - 1, z), GRASS);
            for dy in 0..=3 {
                s.world.set_block_anywhere(IVec3::new(x, y + dy, z), AIR);
            }
            if (x.abs() == 3 || z.abs() == 3) && (x, z) != (0, 3) {
                s.world.set_block_anywhere(IVec3::new(x, y, z), WOOD_FENCE);
            }
        }
    }
    let gate = IVec3::new(0, y, 3);
    s.factory.place(&mut s.world, PASTURE_GATE, gate, 0, IVec3::new(0, y - 1, 3), 0);
    s.step();
    s.factory.insert(gate, CATTLE_PAIR, 1);
    s.step();
    assert_eq!(next_food_lesson(&s, P0, m_sec), None, "founders only: NEVER recommends Abattoir/processing");

    // Add genuinely surplus adult offspring (`mother_id != 0`, mature, both sexes beyond target/2 breeding reserve).
    let pen = s.stock.pens.iter_mut().find(|p| p.gate == gate).unwrap();
    let template = pen.animals[0].clone();
    pen.target_head = 2;
    for extra_id in 10..14u32 {
        let mut a = template.clone();
        a.id = extra_id;
        a.mother_id = 1;
        a.male = extra_id % 2 == 0;
        a.age_ticks = crate::daytime::DAY_TICKS * 20;
        pen.animals.push(a);
    }
    let (surp_id, surp_text) = next_food_lesson(&s, P0, m_sec).expect("genuine surplus adult offers choice");
    assert_eq!(surp_id, FoodLessonId::SurplusAdult);
    assert!(surp_text.contains("never founders") && surp_text.contains("Abattoir"), "{surp_text}");
}
