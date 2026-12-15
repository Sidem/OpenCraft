//! Unit and scenario tests for early-game quests, resource processing pipelines, and playtest regressions (`quests/`).

use super::*;
use crate::action::Action;
use crate::block::{
    BELT, COAL_MINER, COAL_ORE, CONSTRUCTOR, COPPER_ORE, GENERATOR, IRON_ORE, LAB, LOG, POLE, QUARRY, SMELTER,
    SPLITTER, STONE, TORCH,
};
use crate::bytes::{ByteReader, ByteWriter};
use crate::codex::Codex;
use crate::deposits::{DepositKey, Tier};
use crate::factory::{Factory, LabBlocker};
use crate::inventory::Inventory;
use crate::item::{COPPER_INGOT, GREEN_KIT, GREEN_PACK, IRON_INGOT, IRON_PLATE, RED_PACK, SCANNER, STICK};
use crate::math::IVec3;
use crate::opening::Progress;
use crate::research::{ids, Ring, TECHS};
use crate::sim::{PlayerId, Sim};
use crate::world::World;

fn step_factory(f: &mut Factory, world: &mut World) {
    let mut events = Vec::new();
    f.update(world, 1, &mut events);
}

fn mk_ctx<'a>(
    inv: &'a Inventory,
    factory: &'a Factory,
    codex: &'a Codex,
    quests: Quests,
    scanned: bool,
) -> EvalContext<'a> {
    EvalContext {
        inv,
        factory,
        codex,
        opening: None,
        quests,
        gear_works: false,
        scanned,
        player_pos: IVec3::ZERO,
        selected_pole: None,
        copper_patch: None,
    }
}

#[test]
fn first_grid_small_kit_and_full_kit_both_earn_immediate_credit() {
    let (mut inv, mut f, codex, q) = (Inventory::default(), Factory::default(), Codex::default(), Quests::default());
    let mut world = World::new(7, 2);

    // Q2: First Electric Grid starts at 0/22 iron, 0/8 copper, 0/12 stone, 0/2 sticks.
    let s0 = evaluate_quest(FIRST_GRID_GATHER_ID, &mk_ctx(&inv, &f, &codex, q, false)).unwrap();
    assert!(!s0.done);
    assert_eq!(s0.pipelines.len(), 4);
    assert_eq!(
        (s0.pipelines[0].goal, s0.pipelines[1].goal, s0.pipelines[2].goal, s0.pipelines[3].goal),
        (22, 8, 12, 2)
    );

    // 22 iron ingots, 8 copper ingots, 12 stone, and 2 sticks in backpack completes Q2 and passes real craft check!
    inv.add(IRON_INGOT, 22);
    inv.add(COPPER_INGOT, 8);
    inv.add(STONE.into(), 12);
    inv.add(STICK, 2);
    let s1 = evaluate_quest(FIRST_GRID_GATHER_ID, &mk_ctx(&inv, &f, &codex, q, false)).unwrap();
    assert_eq!(s1.pipelines[0].action_hint, "Ready in [E]");
    assert_eq!(s1.pipelines[1].action_hint, "Ready in [E]");
    assert!(s1.done, "22 iron + 8 copper + 12 stone + 2 sticks completes First Electric Grid gather");

    // Route A: Place & light 1 small grid on Copper with just 1 pole -> Q2, Q3, and Q6 (Copper) ALL earn credit!
    inv = Inventory::default();
    let gen = IVec3::new(0, 10, 0);
    let pole = IVec3::new(2, 10, 0);
    let cu_m = IVec3::new(2, 10, 2);
    let dep = |ore, idx| Some(DepositKey { tier: Tier::Outcrop, cx: 0, cz: 0, ore, index: idx });
    f.place(&mut world, GENERATOR, gen, 0, gen, 0);
    f.place(&mut world, POLE, pole, 0, pole, 0);
    f.insert(gen, COAL_ORE.into(), 4);
    f.add_miner(cu_m, 3, dep(COPPER_ORE, 3), 0);
    f.connect(pole, gen);
    f.connect(pole, cu_m);
    step_factory(&mut f, &mut world);
    let ctx = mk_ctx(&inv, &f, &codex, q, false);
    assert!(quest_completed_live(FIRST_GRID_GATHER_ID, &ctx), "working small grid credits Q2 even with 1 pole");
    assert!(quest_completed_live(FIRST_GRID_CRAFT_ID, &ctx), "small grid completes Light One Powered Grid");
    assert!(quest_completed_live(6, &ctx), "electric copper miner completes Q6 immediately");
    assert!(!quest_completed_live(4, &ctx), "coal electric miner not yet placed");

    // Route B: Add electric coal & iron miners on the same small pole count -> Q4 & Q5 complete without 12 poles!
    let coal_m = IVec3::new(3, 10, 0);
    let iron_m = IVec3::new(4, 10, 0);
    f.add_miner(coal_m, 3, dep(COAL_ORE, 1), 0);
    f.add_miner(iron_m, 3, dep(IRON_ORE, 2), 0);
    f.connect(pole, coal_m);
    f.connect(pole, iron_m);
    step_factory(&mut f, &mut world);
    let ctx2 = mk_ctx(&inv, &f, &codex, q, false);
    assert!(quest_completed_live(4, &ctx2), "electric coal miner powered");
    assert!(quest_completed_live(5, &ctx2), "electric iron miner powered");
    assert!(quest_completed_live(6, &ctx2), "electric copper miner powered");
}

#[test]
fn ready_in_e_excludes_committed_fuel_and_distinguishes_remote_storage() {
    let mut g = crate::Game::new_normal(1337, 2);
    g.sim.opening.as_mut().unwrap().progress = Progress::Over;

    // 1. Starter Camp Stove has 4 committed fuel logs — empty inventory MUST NOT show wood/sticks complete!
    let s0 = evaluate_quest(FIRST_GRID_GATHER_ID, &g.quest_ctx()).unwrap();
    assert_eq!(s0.pipelines[3].total(), 0, "starter stove fuel logs must not count as gatherable wood/sticks");
    assert_eq!(s0.pipelines[3].raw_have, 0);

    // 2. Put 22 iron ingots in the output box (remote), 0 in backpack: total is 22, but NOT "Ready in [E]"!
    let o = g.sim.opening.unwrap();
    g.sim.factory.take_contents(o.out, |_, n| n);
    g.sim.factory.box_store(o.out, IRON_INGOT, 22);
    g.sim.factory.box_store(o.out, COPPER_INGOT, 8);
    g.sim.factory.box_store(o.out, STONE.into(), 12);
    let s_remote = evaluate_quest(FIRST_GRID_GATHER_ID, &g.quest_ctx()).unwrap();
    assert_eq!(s_remote.pipelines[0].ingot_units, 22);
    assert_eq!(s_remote.pipelines[0].backpack_ready, 0);
    assert_eq!(s_remote.pipelines[0].remote_ready, 22);
    assert!(
        s_remote.pipelines[0].action_hint.contains("Collect") && s_remote.pipelines[0].action_hint.contains("box"),
        "remote iron must ask to collect, not Ready in [E]: {}",
        s_remote.pipelines[0].action_hint
    );

    // 3. Moving stock from box to backpack must NOT create extra credit, and only now becomes "Ready in [E]".
    g.act(Action::TakeContents { pos: o.out });
    g.give(LOG, 1);
    g.run_ticks(2);
    let s_bp = evaluate_quest(FIRST_GRID_GATHER_ID, &g.quest_ctx()).unwrap();
    assert_eq!(s_bp.pipelines[0].total(), 22, "moving stock never creates extra credit");
    assert_eq!(s_bp.pipelines[0].backpack_ready, 22);
    assert_eq!(s_bp.pipelines[0].remote_ready, 0);
    assert_eq!(s_bp.pipelines[0].action_hint, "Ready in [E]");
}

#[test]
fn starter_box_take_does_not_award_mining_or_smelting_achievements_and_opening_quests_complete() {
    let mut g = crate::Game::new_normal(1337, 2);
    let o = g.sim.opening.unwrap();

    // Taking preloaded starter stock from output box while belt is broken must NOT award First Strike or Iron Age!
    g.act(Action::TakeContents { pos: o.out });
    g.run_ticks(2);
    assert!(!g.sim.codex.achievement_done(0), "First Strike must not unlock from starter box coal");
    assert!(!g.sim.codex.achievement_done(1), "Iron Age must not unlock from starter box ingots");
    assert!(!g.quest_is_done(0), "opening quest 0 still incomplete while belt is broken");

    // Partial stock (11 ingots + 16 stone in inventory): opening Craft text says "Build one now."
    g.sim.opening.as_mut().unwrap().progress = Progress::Mining;
    let craft_step = g.opening_step();
    let txt = g.opening_text(craft_step);
    assert!(txt.contains("Build one now"), "partial stock text: {txt}");

    // Queue 1 Burner Miner craft -> opening text refreshes immediately to "Crafting Burner Miner"!
    let recipe = crate::recipes::RECIPES.iter().position(|r| r.output == COAL_MINER.into()).unwrap() as u16;
    g.act(Action::Craft { recipe, times: 1 });
    g.run_ticks(1);
    let queued_txt = g.opening_text(craft_step);
    assert!(queued_txt.contains("Crafting Burner Miner"), "queued craft refreshes text: {queued_txt}");

    // Finishing the opening marks Q0 & Q1 done immediately so journal never opens at 0/18!
    g.sim.opening.as_mut().unwrap().progress = Progress::Over;
    assert!(g.quest_is_done(0) && g.quest_is_done(1), "opening quests complete when opening ends");
    assert!(g.quest_completed_count() >= 2);
}

#[test]
fn start_with_one_coal_and_research_lab_blockers_work() {
    let mut g = crate::Game::new_normal(1337, 2);
    let o = g.sim.opening.unwrap();
    let coal = o.coal.unwrap();

    // Place Burner Miner on coal and verify machine_self_fuels + InsertCount(1).
    g.give(COAL_MINER, 1);
    g.give(COAL_ORE, 8);
    g.run_ticks(1);
    let slot = g.inventory().slots.iter().position(|s| s.item == COAL_MINER.into()).unwrap() as u8;
    let miner_pos = coal + IVec3::new(0, 1, 0);
    g.act(Action::PlaceBlock { pos: miner_pos, slot, facing: 0, against: coal });
    g.run_ticks(1);
    assert!(g.machine_self_fuels(miner_pos.x, miner_pos.y, miner_pos.z));
    g.insert_into_machine_count(miner_pos.x, miner_pos.y, miner_pos.z, COAL_ORE, 1);
    g.run_ticks(1);
    assert_eq!(g.inventory().count(COAL_ORE.into()), 7, "Start with 1 coal leaves 7 in pack");

    // Select Ore Scanning with no lab built -> research_blocker reports no_lab!
    g.set_research(ids::ORE_SCANNING as i32);
    g.run_ticks(1);
    assert_eq!(g.research_blocker(), "no_lab");
    assert_eq!(g.sim.factory.lab_blocker(ids::ORE_SCANNING), LabBlocker::NoLab);
}

#[test]
fn factory_automation_and_science_quests_complete() {
    let mut world = World::new(7, 2);
    let mut f = Factory::default();
    let (mut inv, codex, q) = (Inventory::default(), Codex::default(), Quests::default());

    let gen = IVec3::new(0, 10, 0);
    let pole = IVec3::new(2, 10, 0);
    let coal_m = IVec3::new(3, 10, 0);
    let iron_m = IVec3::new(4, 10, 0);
    let dep = |ore, idx| Some(DepositKey { tier: Tier::Outcrop, cx: 0, cz: 0, ore, index: idx });
    f.place(&mut world, GENERATOR, gen, 0, gen, 0);
    f.place(&mut world, POLE, pole, 0, pole, 0);
    f.insert(gen, COAL_ORE.into(), 4);
    f.add_miner(coal_m, 3, dep(COAL_ORE, 1), 0);
    f.add_miner(iron_m, 3, dep(IRON_ORE, 2), 0);
    f.connect(pole, gen);
    f.connect(pole, coal_m);
    f.connect(pole, iron_m);

    // Q7: Coal line + ore line to smelter + output belt.
    let sm = IVec3::new(5, 10, 1);
    f.place(&mut world, SMELTER, sm, 0, sm, 0);
    f.add_belt(IVec3::new(3, 10, 1), 1);
    f.add_belt(IVec3::new(4, 10, 1), 1);
    f.add_belt(IVec3::new(6, 10, 1), 1);
    step_factory(&mut f, &mut world);
    assert!(quest_completed_live(7, &mk_ctx(&inv, &f, &codex, q, false)), "coal + ore + output lines");

    // Q8: Constructor wired + recipe set.
    let con = IVec3::new(2, 10, -2);
    f.place(&mut world, CONSTRUCTOR, con, 0, con, 0);
    f.connect(pole, con);
    let plate_row =
        crate::recipes::MACHINE_RECIPES.iter().position(|r| r.main().0 == IRON_PLATE).expect("iron plate") as u16;
    f.set_recipe(con, Some(plate_row));
    step_factory(&mut f, &mut world);
    assert!(quest_completed_live(8, &mk_ctx(&inv, &f, &codex, q, false)), "constructor wired + recipe");

    // Q9: Belt routing deed + router placed.
    f.research.belts_laid = 40;
    f.place(&mut world, SPLITTER, IVec3::new(7, 10, 1), 0, IVec3::new(7, 10, 1), 0);
    assert!(quest_completed_live(9, &mk_ctx(&inv, &f, &codex, q, false)), "40 belts + splitter");

    // Q10: Research Lab built & wired.
    let lab = IVec3::new(2, 10, 2);
    f.place(&mut world, LAB, lab, 0, lab, 0);
    f.connect(pole, lab);
    step_factory(&mut f, &mut world);
    assert!(quest_completed_live(10, &mk_ctx(&inv, &f, &codex, q, false)), "lab built & wired");

    // Q11: 15 white packs crafted & loaded.
    inv.add(RED_PACK, 14);
    f.insert(lab, RED_PACK, 1);
    assert!(quest_completed_live(11, &mk_ctx(&inv, &f, &codex, q, false)), "15 white packs");

    // Q12: Finish Ore Scanning tech.
    for _ in 0..TECHS[ids::ORE_SCANNING as usize].units {
        f.research.add_unit(ids::ORE_SCANNING);
    }
    assert!(quest_completed_live(12, &mk_ctx(&inv, &f, &codex, q, false)), "first lab tech complete");

    // Q14: Scanner crafted + scanned.
    inv.add(SCANNER, 1);
    assert!(!quest_completed_live(14, &mk_ctx(&inv, &f, &codex, q, false)));
    assert!(quest_completed_live(14, &mk_ctx(&inv, &f, &codex, q, true)));

    // Q15 & Q16: Quarry & deep vein miner.
    let qpos = IVec3::new(4, 10, 0);
    f.place(&mut world, QUARRY, qpos, 0, qpos, 0);
    f.connect(pole, qpos);
    let deep_m = IVec3::new(3, 10, 2);
    let vein = Some(DepositKey { tier: Tier::Vein, cx: 0, cz: 0, ore: IRON_ORE, index: 9 });
    f.add_miner(deep_m, 3, vein, 0);
    f.connect(pole, deep_m);
    f.add_belt(IVec3::new(4, 10, 2), 1);
    step_factory(&mut f, &mut world);
    assert!(quest_completed_live(16, &mk_ctx(&inv, &f, &codex, q, false)), "deep vein mined & hauled");

    // Q13: Green Science & Upgrade Kits.
    inv.add(GREEN_PACK, 1);
    f.research.open_ring(Ring::Green);
    for _ in 0..TECHS[ids::MECHANICS as usize].units {
        f.research.add_unit(ids::MECHANICS);
    }
    inv.add(GREEN_KIT, 4);
    f.place(&mut world, BELT, IVec3::new(8, 10, 0), 0, IVec3::new(8, 10, 0), 1);
    assert!(quest_completed_live(13, &mk_ctx(&inv, &f, &codex, q, false)), "upgraded belt to Mk2");
}

#[test]
fn torch_side_quest_offers_at_dusk_and_underground_without_hijacking_main_goal() {
    let mut g = crate::Game::new_normal(2024, 2);
    g.sim.opening.as_mut().unwrap().progress = Progress::Over;

    // Morning on surface: Q2 is recommended, no side offer.
    assert_eq!(g.quest_recommended(), FIRST_GRID_GATHER_ID as i32);
    assert_eq!(g.quest_side_offer(), -1);

    // Dusk: recommended STAYS Q2 (does not hijack pinned/main destination!), while side offer surfaces Light the Night.
    g.sim.tick = crate::daytime::DAY_TICKS * 10 / 24;
    assert_eq!(g.quest_recommended(), FIRST_GRID_GATHER_ID as i32);
    assert_eq!(g.quest_side_offer(), TORCH_QUEST_ID as i32);

    // Morning again, but player descends underground -> side offer surfaces Light the Night immediately!
    g.sim.tick = 0;
    let ground = g.sim.world.generator().height_at(0, 0);
    g.bodies[0].as_mut().unwrap().pos.y = (ground - 5) as f64;
    assert_eq!(g.quest_side_offer(), TORCH_QUEST_ID as i32, "underground descent offers lighting help");

    // Craft/give 4 torches, place one, and put one in offhand ([J]).
    g.act(Action::Give { item: TORCH.into(), count: 4 });
    g.run_ticks(2);
    g.sim.quests.note_events(&[crate::sim::SimEvent::BlockPlaced {
        player: PlayerId(0),
        pos: IVec3::ZERO,
        block: TORCH,
    }]);
    let slot = g.inventory().slots.iter().position(|s| s.item == TORCH.into()).expect("torch");
    g.act(Action::SelectSlot { slot: slot as u8 });
    g.act(Action::Offhand { swap: true });
    g.run_ticks(crate::TICK_RATE);
    assert!(g.quest_is_done(TORCH_QUEST_ID as u32));
    assert_eq!(g.quest_side_offer(), -1);
}

#[test]
fn starter_hut_camp_stove_never_triggers_check_stall_prompt() {
    let mut g = crate::Game::new_normal(2024, 2);
    let hut = g.sim.opening.expect("opening").hut.expect("workers hut");
    g.bodies[0].as_mut().unwrap().pos = hut.stove.as_vec3() + crate::math::Vec3::new(1.5, 0.0, 0.0);
    g.run_ticks(crate::stall_lesson::STALL_TICKS as u32 + 120);
    assert!(g.stall_lesson().is_none(), "idle starter camp stove must never trigger Check prompt");
    assert!(g.recipe_lesson().is_none(), "starter camp stove must never trigger No Recipe prompt");
}

#[test]
fn quest_completion_persists_in_world_and_save_round_trip() {
    let mut sim = Sim::new(7, 2);
    sim.apply(PlayerId(0), Action::Give { item: IRON_INGOT, count: 22 });
    sim.apply(PlayerId(0), Action::Give { item: COPPER_INGOT, count: 8 });
    sim.apply(PlayerId(0), Action::Give { item: STONE.into(), count: 12 });
    sim.apply(PlayerId(0), Action::Give { item: LOG.into(), count: 1 });
    for _ in 0..crate::TICK_RATE {
        sim.step();
    }
    assert!(sim.quests.is_done(FIRST_GRID_GATHER_ID), "22 iron + 8 copper + 12 stone + 1 log marks Q2 done");

    sim.players[0].as_mut().unwrap().inventory = Inventory::default();
    sim.step();
    assert!(sim.quests.is_done(FIRST_GRID_GATHER_ID), "quest completion is monotonic");

    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut loaded = Sim::new(7, 2);
    loaded.read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    assert_eq!(loaded.quests, sim.quests);
    assert_eq!(loaded.state_hash(), sim.state_hash());
}

#[test]
fn quest_definitions_have_valid_chapters_and_balanced_markup() {
    assert!(QUESTS.len() <= 56);
    for q in QUESTS {
        assert!((q.chapter as usize) < CHAPTERS.len(), "{}", q.title);
        assert!(!q.title.is_empty() && !q.blurb.is_empty(), "{}", q.title);
        assert_eq!(q.blurb.matches('*').count() % 2, 0, "unbalanced * in {}", q.title);
        assert_eq!(q.blurb.matches('[').count(), q.blurb.matches(']').count(), "unbalanced [] in {}", q.title);
    }
}
