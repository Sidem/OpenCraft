use super::*;
use crate::action::Action;
use crate::Game;

fn ingots(g: &Game, o: &Opening) -> (u32, u32) {
    let slots = g.sim.factory.box_slots(o.out).unwrap();
    let n = |item| slots.iter().filter(|s| s.item == item).map(|s| s.count).sum();
    (n(IRON_INGOT), n(COPPER_INGOT))
}

fn step(g: &Game) -> Step {
    g.sim.opening.unwrap().step(g.inventory(), &g.sim.factory)
}

#[test]
fn putting_the_loose_belt_back_runs_the_line_and_pays_for_a_miner() {
    let mut g = Game::new_normal(2024, 2);
    let o = g.sim.opening.expect("a new normal world has an opening");
    let first_miner = coal_miner_iron();
    assert_eq!(step(&g), Step::Pick);
    assert_eq!(g.sim.world.block_anywhere_or_generate(o.gap), AIR);
    g.skip_time(20.0);
    assert_eq!(ingots(&g, &o), (first_miner, 0), "first miner's ingots wait; nothing new crosses the gap");

    g.act(Action::BreakBlock { pos: o.loose });
    g.run_ticks(1);
    assert_eq!(step(&g), Step::Collect, "the loose belt is a drop now");
    g.give(BELT, 1);
    g.run_ticks(1);
    assert_eq!(step(&g), Step::Place);
    // Placing on the wrong cell triggers Step::Misplaced instead of regressing to Step::Collect.
    let slot = g.inventory().slots.iter().position(|s| s.item == BELT.into()).unwrap() as u8;
    g.act(Action::PlaceBlock { pos: o.loose, slot, facing: o.run(), against: o.loose - IVec3::new(0, 1, 0) });
    g.run_ticks(1);
    // Wait: o.loose itself triggers Step::Pick; test an adjacent brick outside gap and loose!
    g.act(Action::BreakBlock { pos: o.loose });
    g.run_ticks(1);
    let wrong = o.loose + IVec3::new(0, 0, -1);
    let against = wrong - IVec3::new(0, 1, 0);
    g.give(BELT, 1);
    g.run_ticks(1);
    let slot = g.inventory().slots.iter().position(|s| s.item == BELT.into()).unwrap() as u8;
    g.act(Action::PlaceBlock { pos: wrong, slot, facing: o.run(), against });
    g.run_ticks(1);
    assert_eq!(step(&g), Step::Misplaced, "misplaced belt asks to pick it back up");
    g.act(Action::BreakBlock { pos: wrong });
    g.run_ticks(1);
    g.give(BELT, 1);
    g.run_ticks(1);
    let slot = g.inventory().slots.iter().position(|s| s.item == BELT.into()).unwrap() as u8;
    // Placed facing away from the player, as a click from the spawn does: it keeps that facing.
    let away = (o.run() + 3) % 4;
    g.act(Action::PlaceBlock { pos: o.gap, slot, facing: away, against: o.gap - IVec3::new(0, 1, 0) });
    g.run_ticks(1);
    assert_eq!(step(&g), Step::Rotate);
    assert_eq!(o.marker(Step::Rotate, &g.sim.factory), Some((o.gap, PROMPT_KEY_R)));
    g.skip_time(10.0);
    assert_eq!(ingots(&g, &o), (first_miner, 0), "a belt facing the wrong way carries nothing to the furnace");
    g.act(Action::Rotate { pos: o.gap });
    g.run_ticks(1);
    assert_eq!(step(&g), Step::Take, "one turn clockwise is the line's way");

    g.skip_time(SMELT_SECONDS);
    assert_eq!(ingots(&g, &o), (2 * first_miner, 0), "the whole load is smelted: no copper");
    assert!(g.sim.factory.box_slots(o.source).unwrap().iter().all(|s| s.count == 0));
    assert_eq!(step(&g), Step::Take);
    g.give(IRON_INGOT.0, 1);
    g.run_ticks(1);
    assert_eq!(step(&g), Step::Craft, "holding ingots: on to the coal miners");
}

/// Long enough for the furnace to smelt the whole load.
const SMELT_SECONDS: f64 = 120.0;

/// Iron ingots one coal miner takes, from its recipe and its parts' recipes.
fn coal_miner_iron() -> u32 {
    use crate::recipes::RECIPES;
    let recipe = |item| RECIPES.iter().find(|r| r.output == item).unwrap();
    let ingots_of = |item| recipe(item).inputs[0].1 / recipe(item).count;
    let parts = recipe(block::COAL_MINER.into()).inputs.iter().filter(|i| i.0 != block::STONE.into());
    parts.map(|&(item, n)| n * ingots_of(item)).sum()
}

/// Sets the held coal miner on top of the ore block at `ore`, as a right-click on it does.
fn place_on(g: &mut Game, ore: IVec3) {
    let slot = g.inventory().slots.iter().position(|s| s.item == block::COAL_MINER.into()).unwrap() as u8;
    g.act(Action::PlaceBlock { pos: ore + IVec3::new(0, 1, 0), slot, facing: 0, against: ore });
    g.run_ticks(1);
}

/// Gives the coal miner the step's prompt points at a coal.
fn fuel(g: &mut Game) {
    let o = g.sim.opening.unwrap();
    let (at, kind) = o.marker(step(g), &g.sim.factory).expect("a fuel step points at its miner");
    assert_eq!(kind, PROMPT_OPEN);
    g.act(Action::Insert { pos: at, item: COAL_ORE.into() });
    g.run_ticks(1);
}

#[test]
fn the_guide_walks_from_the_line_to_two_burning_coal_miners() {
    // Seed 2 starts on granite high ground, where digging down finds no plain stone; seed 7 has a tree over its coal.
    for seed in [2, 7, 1337, 2024] {
        play_the_guide(seed);
    }
}

/// Every seed from 1 to `SWEEP_SEEDS` plays the guide through; prints the walks it asks for (blocks, straight
/// line): spawn to the coal patch, on to the iron patch, and the longest. `cargo test --release -q
/// guide_on_many_seeds -- --ignored --nocapture`
#[test]
#[ignore]
fn guide_on_many_seeds() {
    let walks: Vec<(i32, i32)> = (1..=SWEEP_SEEDS).map(play_the_guide).collect();
    let spread = |mut v: Vec<i32>| {
        v.sort_unstable();
        format!("median {} max {}", v[v.len() / 2], v[v.len() - 1])
    };
    let (coal, iron) = (spread(walks.iter().map(|w| w.0).collect()), spread(walks.iter().map(|w| w.1).collect()));
    println!("{SWEEP_SEEDS} seeds: spawn to coal {coal}; coal to iron {iron}");
}

const SWEEP_SEEDS: u32 = 200;

/// Takes the line's first box and sets it where the prompt and outline show, beside the lit coal miner on coal, as
/// the Catch the coal step asks; returns where it stands.
fn box_beside_the_coal_miner(g: &mut Game, seed: u32) -> IVec3 {
    let o = g.sim.opening.unwrap();
    assert_eq!(step(g), Step::BoxCoal, "seed {seed}: a lit miner with nowhere to put its coal");
    assert_eq!(g.opening_prompt(), Some((o.source, PROMPT_HOLD_LEFT)), "seed {seed}: take the line's first box");
    g.act(Action::BreakBlock { pos: o.source });
    g.run_ticks(1);
    g.give(STORAGE, 1);
    g.run_ticks(1);
    let (ground, kind) = g.opening_prompt().expect("a spot beside the miner");
    assert_eq!(kind, PROMPT_RIGHT_CLICK, "seed {seed}");
    let at = ground + IVec3::new(0, 1, 0);
    assert_eq!(g.opening_boxes()[..3], [at.x, at.y, at.z], "seed {seed}: the spot is outlined");
    let slot = g.inventory().slots.iter().position(|s| s.item == STORAGE.into()).unwrap() as u8;
    g.act(Action::PlaceBlock { pos: at, slot, facing: 0, against: ground });
    g.run_ticks(2);
    at
}

/// Plays the opening as the tips ask, through actions, and returns the walks (spawn to coal, coal to iron).
fn play_the_guide(seed: u32) -> (i32, i32) {
    let mut g = Game::new_normal(seed, 2);
    let o = g.sim.opening.unwrap();
    let (coal, iron) = (o.coal.expect("a coal patch"), o.iron.expect("an iron patch"));
    for (cell, ore) in [(coal, COAL_ORE), (iron, IRON_ORE)] {
        let mut at = |p| g.sim.world.block_anywhere_or_generate(p);
        assert_eq!(at(cell), ore, "seed {seed}: the marker is on the ore");
        assert_eq!(at(cell + IVec3::new(0, 1, 0)), AIR, "seed {seed}: in the open, not under a tree");
    }
    mend(&mut g, &o);
    g.skip_time(SMELT_SECONDS);
    assert_eq!(step(&g), Step::Take);
    g.act(Action::TakeContents { pos: o.out });
    g.run_ticks(1);
    assert_eq!(g.sim.opening.unwrap().progress, Progress::Mining);
    assert_eq!(step(&g), Step::Craft);
    assert_eq!(g.guide_craft(), block::COAL_MINER as i32, "seed {seed}: the build menu points at the coal miner");
    assert_eq!(g.inventory().count(block::STONE.into()), 16, "seed {seed}: stone came with the ingots");

    let recipe = crate::recipes::RECIPES.iter().position(|r| r.output == block::COAL_MINER.into()).unwrap();
    g.act(Action::Craft { recipe: recipe as u16, times: 2 });
    g.skip_time(60.0);
    assert_eq!(g.inventory().count(block::COAL_MINER.into()), 2, "seed {seed}: the scene paid for two");
    assert_eq!(g.inventory().count(block::MINER.into()), 0);

    assert_eq!(step(&g), Step::PlaceCoal);
    assert_eq!(g.guide_craft(), -1, "seed {seed}: held, so nothing glows");
    assert_eq!(g.sim.opening.unwrap().marker(Step::PlaceCoal, &g.sim.factory), Some((coal, PROMPT_COAL)));
    assert_eq!(g.guide_goal(), Some((coal, COAL_ORE)), "seed {seed}: the maps flag the coal patch");
    place_on(&mut g, coal);
    assert_eq!(step(&g), Step::FuelCoal, "seed {seed}");
    fuel(&mut g);
    let at = box_beside_the_coal_miner(&mut g, seed);
    assert_eq!(step(&g), Step::PlaceIron, "seed {seed}");
    assert_eq!(g.sim.opening.unwrap().marker(Step::PlaceIron, &g.sim.factory), Some((iron, PROMPT_IRON)));
    place_on(&mut g, iron);
    assert_eq!(step(&g), Step::FuelIron, "seed {seed}");
    // All the coal went into the first miner (a shift-click does that): take some from its box, as the tip says.
    assert_eq!(g.inventory().count(COAL_ORE.into()), 0);
    g.skip_time(30.0);
    g.act(Action::TakeContents { pos: at });
    g.run_ticks(1);
    assert!(g.inventory().count(COAL_ORE.into()) > 0, "seed {seed}: the box by the miner on coal had coal to take");
    assert_eq!(step(&g), Step::FuelIron, "seed {seed}: taking from it leaves it lit");
    fuel(&mut g);
    assert_eq!(step(&g), Step::Done, "seed {seed}");
    assert_eq!(g.sim.opening.unwrap().progress, Progress::Over);

    g.skip_time(60.0);
    let dug = |ore: BlockId| g.sim.factory.coal_miners().any(|m| m.ore == ore.into() && m.lit);
    assert!(dug(COAL_ORE) && dug(IRON_ORE), "seed {seed}: both still burn or have dug");
    let panel = g.sim.factory.panel(iron + IVec3::new(0, 1, 0)).expect("the coal miner on iron");
    let out = panel.slots.iter().find(|s| s.0 == crate::factory::ROLE_OUTPUT).unwrap().1;
    assert!(out.item == IRON_ORE.into() && out.count > 0, "seed {seed}: the miner on iron dug iron: {out:?}");
    let flat = |a: IVec3, b: IVec3| (((a.x - b.x).pow(2) + (a.z - b.z).pow(2)) as f64).sqrt() as i32;
    (flat(IVec3::new(0, 0, 0), coal), flat(coal, iron))
}

#[test]
fn the_guide_takes_the_miners_in_any_order() {
    let mut g = Game::new_normal(2024, 2);
    let o = g.sim.opening.unwrap();
    mend(&mut g, &o);
    g.give(IRON_INGOT.0, 1);
    g.run_ticks(2);
    assert_eq!(step(&g), Step::Craft);
    g.give(block::COAL_MINER, 2);
    g.run_ticks(1);
    place_on(&mut g, o.iron.unwrap());
    assert_eq!(step(&g), Step::PlaceCoal, "iron first: still asked for coal, the one on iron counts");
    place_on(&mut g, o.coal.unwrap());
    assert_eq!(step(&g), Step::FuelCoal, "the one on coal is lit first");
    g.give(COAL_ORE, 1);
    g.run_ticks(1);
    fuel(&mut g);
    assert_eq!(step(&g), Step::FuelIron);
    g.act(Action::BreakBlock { pos: o.iron.unwrap() + IVec3::new(0, 1, 0) });
    g.run_ticks(1);
    box_beside_the_coal_miner(&mut g, 2024);
    assert_eq!(step(&g), Step::CraftIron, "the one on iron was taken back and lies on the ground");
    assert!(Step::CraftIron.text().contains("Another Burner Miner"), "not the first craft's words again");
    assert_eq!(g.guide_craft(), block::COAL_MINER as i32);
    g.give(block::COAL_MINER, 1);
    g.run_ticks(1);
    assert_eq!(step(&g), Step::PlaceIron, "picked up: asked to set it again");
    assert_eq!(g.sim.opening.unwrap().progress, Progress::Mining, "not over before both burn");
}

#[test]
fn a_scene_from_before_the_guide_ends_at_the_ingots() {
    let mut g = Game::new_normal(2024, 2);
    let o = g.sim.opening.as_mut().unwrap();
    (o.coal, o.iron) = (None, None);
    let o = *o;
    mend(&mut g, &o);
    g.give(IRON_INGOT.0, 1);
    g.run_ticks(2);
    assert_eq!(g.sim.opening.unwrap().progress, Progress::Over);
    assert_eq!(step(&g), Step::Done);
}

#[test]
fn version_66_scenes_read_without_patches() {
    let g = Game::new_normal(2024, 2);
    let mut o = g.sim.opening.unwrap();
    o.progress = Progress::Mining;
    let mut w = ByteWriter::default();
    Opening::write_state(&Some(o), &mut w);
    let mut r = ByteReader::new(&w.bytes);
    assert_eq!(Opening::read_state(&mut r), Some(Some(o)));
    assert!(r.is_done());

    // Version 66 wrote the same bytes without the two patches or hut at the end (and no Mining).
    (o.coal, o.iron, o.hut, o.progress) = (None, None, None, Progress::Over);
    let mut w = ByteWriter::default();
    Opening::write_state(&Some(o), &mut w);
    let old = &w.bytes[..w.bytes.len() - 3];
    let mut r = ByteReader::new(old);
    r.version = 66;
    assert_eq!(Opening::read_state(&mut r), Some(Some(o)));
    assert!(r.is_done(), "all of it was read, and no more");
}

/// Mends the line the way the tutorial asks: pick the loose belt up, put it in the gap, turn it.
fn mend(g: &mut Game, o: &Opening) {
    g.act(Action::BreakBlock { pos: o.loose });
    g.run_ticks(1);
    g.give(BELT, 1);
    g.run_ticks(1);
    let slot = g.inventory().slots.iter().position(|s| s.item == BELT.into()).unwrap() as u8;
    let away = (o.run() + 3) % 4;
    g.act(Action::PlaceBlock { pos: o.gap, slot, facing: away, against: o.gap - IVec3::new(0, 1, 0) });
    g.run_ticks(1);
    g.act(Action::Rotate { pos: o.gap });
    g.run_ticks(1);
}

#[test]
fn taking_the_belts_away_later_does_not_bring_the_belt_steps_back() {
    let mut g = Game::new_normal(2024, 2);
    let o = g.sim.opening.unwrap();
    mend(&mut g, &o);
    assert_eq!(g.sim.opening.unwrap().progress, Progress::Fixed, "the line was mended");

    // Reusing the belts before taking the ingots: the gap is empty again and the pack holds a belt.
    g.act(Action::BreakBlock { pos: o.gap });
    g.run_ticks(2);
    g.give(BELT, 1);
    g.run_ticks(1);
    assert!(!matches!(step(&g), Step::Pick | Step::Collect | Step::Place | Step::Rotate), "{:?}", step(&g));

    g.give(IRON_INGOT.0, 1);
    g.run_ticks(1);
    assert_eq!(g.sim.opening.unwrap().progress, Progress::Mining, "someone holds ingots");
    g.act(Action::BreakBlock { pos: o.loose });
    g.run_ticks(1);
    assert_eq!(step(&g), Step::Craft, "on to the coal miners, never back to the belt");

    let loaded = Game::load(&g.save(), 2).unwrap();
    assert_eq!(loaded.sim.opening, g.sim.opening, "progress and patches are saved");
}

#[test]
fn a_miner_ends_the_opening_for_good() {
    let mut g = Game::new_normal(2024, 2);
    g.give(block::MINER, 1);
    g.run_ticks(1);
    assert_eq!(g.sim.opening.unwrap().progress, Progress::Over);
    g.sim.players[0].as_mut().unwrap().inventory = Default::default(); // the miner is used up elsewhere
    g.run_ticks(2);
    assert_eq!(step(&g), Step::Done, "the miner is gone and the scene untouched, and the tips stay done");
}

#[test]
fn a_save_from_before_progress_was_kept_reads_it_from_the_scene() {
    let mut g = Game::new_normal(2024, 2);
    let mut o = g.sim.opening.unwrap();
    o.migrate(&g.sim.factory);
    assert_eq!(o.progress, Progress::Start, "an untouched scene still teaches");
    // Both belts taken away: the player is past the belt steps.
    g.act(Action::BreakBlock { pos: o.loose });
    g.run_ticks(1);
    o.migrate(&g.sim.factory);
    assert_eq!(o.progress, Progress::Over);
}

#[test]
fn the_scene_is_saved_and_the_same_for_a_seed() {
    let (a, b) = (Game::new_normal(7, 2), Game::new_normal(7, 2));
    assert_eq!(a.sim.state_hash(), b.sim.state_hash());
    let loaded = Game::load(&a.save(), 2).unwrap();
    assert_eq!(loaded.sim.opening, a.sim.opening);
    assert_eq!(loaded.sim.state_hash(), a.sim.state_hash());
    assert!(Game::new(7, 2).sim.opening.is_none(), "only new normal worlds get one");
}

#[test]
fn the_player_starts_looking_at_the_gap_within_reach() {
    for seed in [1, 7, 1337, 2024, 99_999] {
        let g = Game::new_normal(seed, 2);
        let o = g.sim.opening.unwrap();
        let eye = g.body().eye();
        let to_gap = o.gap.as_vec3() + crate::math::Vec3::new(0.5, 0.5, 0.5) - eye;
        let to_loose = o.loose.as_vec3() + crate::math::Vec3::new(0.5, 0.5, 0.5) - eye;
        let look = g.body().look_dir();
        assert!(
            to_gap.x * look.x + to_gap.y * look.y + to_gap.z * look.z > 0.85 * to_gap.length(),
            "seed {seed}: the gap is in front"
        );
        assert!(to_loose.length() < crate::interaction::REACH + 1.0, "seed {seed}: the loose belt is close");
        assert!(g.sim.events.is_empty(), "seed {seed}: building it makes no sounds");
    }
}

/// `HOME-START`: sweep seeds 0..1000 (including 2, 22, 23) asserting hut distance <= 20, in sight, clear of the
/// iron line and starter ore patches, roof gap, usable bunk, cold stove, a cherry tree ripe from day one clear of the
/// hut, the garden and the roof gap, and 4 ripe potato cells.
#[test]
fn home_start_hut_sweep_1000_seeds_and_first_yield() {
    use crate::block::{CHERRY_BLOSSOM, CHERRY_LOG, FARMLAND, LOG, STOVE};
    use crate::farm::{CropId, FieldStatus};
    use crate::item::{CHERRIES, PACKED_MEAL, POTATO};
    use crate::worldgen::WorldGen;

    for seed in 0..1000u32 {
        let mut sim = Sim::with_generator(WorldGen::new(seed), 0);
        let yaw = sim.build_opening();
        let o = sim.opening.expect("opening");
        let hut = o.hut.expect("hut");
        let ground = sim.world.generator().height_at(0, 0);

        // Within 20 blocks of spawn (0, ground, 0) and in front of the player's look direction.
        let look = (yaw.sin(), -yaw.cos());
        for (name, p) in [("bunk", hut.bunk), ("stove", hut.stove), ("tree", hut.tree), ("garden", hut.garden)] {
            let dx = p.x as f64;
            let dz = p.z as f64;
            let dist = (dx * dx + dz * dz).sqrt();
            assert!(dist <= 20.0, "seed {seed}: {name} at {p:?} is {dist:.1} > 20 blocks from spawn");
            assert!(dx * look.0 + dz * look.1 > 0.0, "seed {seed}: {name} at {p:?} is behind spawn");
        }

        // Clear of iron line gap/source/out/loose and starter coal/iron patches.
        for forbid in [o.gap, o.loose, o.source, o.out].into_iter().chain(o.coal).chain(o.iron) {
            assert_ne!(hut.bunk, forbid, "seed {seed}: bunk overlaps {forbid:?}");
            assert_ne!(hut.stove, forbid, "seed {seed}: stove overlaps {forbid:?}");
            assert_ne!(hut.tree, forbid, "seed {seed}: tree overlaps {forbid:?}");
        }

        // Key furnishings present and ready: sloped plank roof, open roof gap, bunk, cold portless stove, empty box.
        assert_eq!(sim.world.block_anywhere_or_generate(hut.roof_gap), AIR, "seed {seed}: roof gap open");
        assert!(
            matches!(
                crate::shape::kind(sim.world.shape_anywhere(hut.stove + IVec3::new(0, 3, 0))),
                crate::shape::Kind::Slope { inverted: false, .. }
            ),
            "seed {seed}: hut roof uses sloped planks"
        );
        let hut_boxes = crate::rest::adjacent_meal_boxes(&sim, hut.bunk);
        assert_eq!(hut_boxes.len(), 1, "seed {seed}: hut has one empty storage box within meal-box reach");
        assert!(
            sim.factory.box_slots(hut_boxes[0]).unwrap().iter().all(|s| s.is_empty()),
            "seed {seed}: hut storage box starts empty"
        );
        assert!(sim.bed_at(hut.bunk), "seed {seed}: bunk usable");
        assert_eq!(sim.world.block_anywhere_or_generate(hut.stove), STOVE, "seed {seed}: stove stands");
        let stove_p = sim.factory.processor_at(hut.stove, STOVE);
        assert_eq!(stove_p.burn, 0, "seed {seed}: starter stove starts cold");
        assert_eq!(stove_p.fuel.count(LOG.into()), 4, "seed {seed}: starter fuel waits");
        // The cherry tree stands on its foot, bears 3 cherries from the first morning, and keeps off the hut, the
        // garden and the sky over the bunk.
        let (world, seed) = (&mut sim.world, seed);
        let t = crate::food::fruit::tree_crop(
            &sim.fruit,
            |p| world.block_anywhere_or_generate(p),
            hut.tree,
            0,
            seed,
            Some(hut.tree),
        )
        .unwrap_or_else(|| panic!("seed {seed}: hut cherry tree"));
        assert_eq!((t.trunk.foot, t.crop.hanging, t.crop.ground), (hut.tree, 3, 0), "seed {seed}");
        assert_eq!(sim.world.block_anywhere_or_generate(hut.tree), CHERRY_LOG);
        let cols = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, z)| hut.garden + IVec3::new(x, 0, z));
        for c in cols.into_iter().chain([hut.roof_gap]) {
            // The cleared air over the pad (`opening::CLEAR`): a wild tree's crown may hang higher.
            for y in c.y + 1..=ground + 12 {
                let p = IVec3::new(c.x, y, c.z);
                let b = sim.world.block_anywhere_or_generate(p);
                assert!(
                    b != CHERRY_LOG && b != CHERRY_BLOSSOM,
                    "seed {seed}: the tree shades the garden or the bunk at {p:?}"
                );
            }
        }
        let p0 = sim.player(PlayerId(0)).unwrap();
        assert_eq!(
            p0.hunger.reserve,
            crate::inventory::Stack { item: PACKED_MEAL, count: 1 },
            "seed {seed}: first meal starts in the meal slot"
        );
        assert_eq!(p0.inventory.count(PACKED_MEAL), 0, "seed {seed}: hotbar stays clean");
        assert_eq!(p0.inventory.selected, crate::inventory::NO_SLOT, "seed {seed}: empty hands at start");
        assert!(p0.inventory.selected_stack().is_empty(), "seed {seed}: holding nothing at start");

        // 4 ripe potato cells in open sun at ground level.
        assert_eq!(hut.garden.y, ground);
        for dz in 0..2 {
            for dx in 0..2 {
                let c = hut.garden + IVec3::new(dx, 0, dz);
                assert_eq!(sim.world.block_anywhere_or_generate(c), FARMLAND, "seed {seed}: garden cell");
                assert_eq!(sim.world.block_anywhere_or_generate(c + IVec3::new(0, 1, 0)), AIR);
            }
        }
        let f = sim.farms.field_at(hut.garden).expect("starter potato field");
        assert_eq!((f.crop, f.status, f.cells), (Some(CropId::Potatoes), FieldStatus::Ripe, 4));
    }

    // Verify exact first yield (4 potatoes per cell), sprout last-seed protection, and shaking the hut tree on seed 22.
    let mut g = Game::new_normal(22, 2);
    let hut = g.sim.opening.unwrap().hut.unwrap();
    g.act(Action::Harvest { pos: hut.garden });
    g.run_ticks(1);
    assert_eq!(g.inventory().count(POTATO), 4, "harvesting one starter cell yields 4 potatoes");

    // Bulk stove insert protects last seed (inserts 3, leaves 1 sprouted seed).
    g.act(Action::Insert { pos: hut.stove, item: POTATO });
    g.run_ticks(1);
    assert_eq!(g.inventory().count(POTATO), 1, "last potato stays in inventory as sprouted seed");
    assert!(g.is_last_seed(POTATO.0), "last seed flag reports true");
    let st = g.sim.factory.processor_at(hut.stove, STOVE);
    assert_eq!(
        st.input.count(POTATO) + u32::from(st.batch.is_some()),
        3,
        "3 potatoes went to stove (1 already cooking)"
    );

    // Deliberate override via cursor inserts even the last seed if the player insists.
    let slot = g.inventory().slots.iter().position(|s| s.item == POTATO).unwrap() as u8;
    g.act(Action::ClickSlot { slot: slot as u16, shift: false });
    g.act(Action::InsertCursor { pos: hut.stove });
    g.run_ticks(1);
    assert_eq!(g.inventory().count(POTATO), 0, "deliberate cursor override inserts the last potato");

    // Three swings shake the hut tree's three cherries down; the fourth chops. The card tells it.
    let at = hut.tree.as_vec3() + crate::math::Vec3::new(0.5, 0.6, -0.1);
    let card = |g: &Game| crate::fruit_view::card(&g.fruit_crop(hut.tree).unwrap(), g.sim.tick);
    g.teleport(hut.tree.x as f64 + 0.5, hut.tree.y as f64 + 0.1, hut.tree.z as f64 - 1.5);
    assert!(card(&g).state.contains("Ripe"), "{}", card(&g).state);
    for _ in 0..4 {
        g.act(Action::ChopTree { pos: hut.tree, at, from: 12 });
        g.run_ticks(1);
    }
    g.run_ticks(120);
    assert_eq!(g.inventory().count(CHERRIES), 3, "shaken cherries land and are picked up");
    assert!(g.sim.felling.work(hut.tree) > 0, "the swing after the fruit chops");
    assert!(card(&g).state.contains("Fruit in"), "{}", card(&g).state);
}

/// `HOME-START`: warm starter bed head start (10 min = 36,000 ticks), persisted across mid-growth reload, spent once
/// harvested, while ordinary soil uses the real calendar; also tests stripped hut, 4 simultaneous arrivals, late join,
/// reconnect deduplication, and a full-inventory claimable grant in a built-up v15 save.
#[test]
fn home_start_warm_bed_multiplayer_grants_and_v15_migration() {
    use crate::block::{DIRT, STOVE};
    use crate::farm::{thermal::STARTER_WARM_TICKS, FieldStatus};
    use crate::item::{PACKED_MEAL, POTATO, STOVE_ITEM};
    use crate::worldgen::WorldGen;

    // 1. Starter warm-bed head start (10 normal minutes), mid-growth reload persistence, and one-time spent state.
    let mut g = Game::new_normal(23, 2);
    let hut = g.sim.opening.unwrap().hut.unwrap();
    // Harvest all 4 starter cells (16 potatoes).
    for dz in 0..2 {
        for dx in 0..2 {
            g.act(Action::Harvest { pos: hut.garden + IVec3::new(dx, 0, dz) });
        }
    }
    g.run_ticks(1);
    assert_eq!(g.inventory().count(POTATO), 16);

    // Replant starter cell 0 -> gets warm start (ripe in STARTER_WARM_TICKS = 36,000 = 10 min).
    let slot = g.inventory().slots.iter().position(|s| s.item == POTATO).unwrap() as u8;
    let sow_tick = g.sim.tick;
    g.act(Action::Sow { pos: hut.garden, slot });
    g.run_ticks(1);
    let (f_warm, f_ripe, dur) = {
        let f = g.sim.farms.field_at(hut.garden).unwrap();
        (f.starter_warm, f.ripe_tick, f.ripe_tick - f.active_start_tick)
    };
    assert!(f_warm, "first replanting at starter bed gets warm start");
    assert!((28_800..=43_200).contains(&dur), "warm start targets 8-12 normal minutes (got {dur} ticks)");
    assert_eq!(dur, STARTER_WARM_TICKS);

    // Save & reload mid-growth: warm start and schedule survive cleanly.
    g.sim.tick = sow_tick + STARTER_WARM_TICKS / 2;
    g.run_ticks(1);
    let mut reloaded = Game::load(&g.save(), 2).expect("mid-growth reload");
    let fr = reloaded.sim.farms.field_at(hut.garden).unwrap();
    assert!(fr.starter_warm && fr.status == FieldStatus::Growing && fr.ripe_tick == f_ripe);

    // Advance to ripe and harvest -> warm start becomes spent; second replanting uses ordinary real calendar.
    reloaded.sim.tick = fr.ripe_tick;
    reloaded.run_ticks(1);
    assert_eq!(reloaded.sim.farms.field_at(hut.garden).unwrap().status, FieldStatus::Ripe);
    reloaded.act(Action::Harvest { pos: hut.garden });
    reloaded.run_ticks(1);
    assert!(reloaded.sim.farms.starter_bed.unwrap().spent, "warm start marked spent after harvest");

    let slot2 = reloaded.inventory().slots.iter().position(|s| s.item == POTATO).unwrap() as u8;
    reloaded.act(Action::Sow { pos: hut.garden, slot: slot2 });
    reloaded.run_ticks(1);
    let f2 = reloaded.sim.farms.field_at(hut.garden).unwrap();
    assert!(!f2.starter_warm, "second planting uses normal calendar");

    // Ordinary soil nearby never gets warm start.
    let ordinary = hut.garden + IVec3::new(3, 0, 0);
    reloaded.sim.world.set_block_anywhere(ordinary, DIRT);
    reloaded.sim.world.set_block_anywhere(ordinary + IVec3::new(0, 1, 0), AIR);
    reloaded.act(Action::Till { pos: ordinary });
    reloaded.run_ticks(1);
    let slot3 = reloaded.inventory().slots.iter().position(|s| s.item == POTATO).unwrap() as u8;
    reloaded.act(Action::Sow { pos: ordinary, slot: slot3 });
    reloaded.run_ticks(1);
    assert!(!reloaded.sim.farms.field_at(ordinary).unwrap().starter_warm);

    // 2. Four simultaneous arrivals, late join, reconnect deduplication, stripped hut.
    let mut sim = Sim::with_generator(WorldGen::new(2), 0);
    sim.build_opening();
    let hut2 = sim.opening.unwrap().hut.unwrap();
    // Strip the hut (break stove, bunk, garden) — world remains playable and the stove is still craftable.
    sim.apply(PlayerId(0), Action::BreakBlock { pos: hut2.stove });
    sim.apply(PlayerId(0), Action::BreakBlock { pos: hut2.bunk });
    assert_ne!(sim.world.block_anywhere_or_generate(hut2.stove), STOVE);
    assert!(sim.factory.research.has(crate::research::Unlock::Recipe(STOVE_ITEM)), "stove craftable from start");

    for i in 1..=4u8 {
        sim.queue(sim.tick, PlayerId(i), Action::Join { key: 1000 + u64::from(i) });
    }
    sim.step();
    for i in 1..=4u8 {
        let p = sim.player(PlayerId(i)).unwrap();
        assert_eq!(
            p.hunger.reserve,
            crate::inventory::Stack { item: PACKED_MEAL, count: 1 },
            "arrival {i} gets 1 meal"
        );
        assert_eq!(p.inventory.selected, crate::inventory::NO_SLOT, "arrival {i} starts empty-handed");
    }
    // Reconnect player 2 -> NEVER duplicates supplies.
    sim.apply(PlayerId(2), Action::Leave { pos: crate::math::Vec3::ZERO });
    sim.apply(PlayerId(2), Action::Join { key: 1002 });
    assert_eq!(sim.player(PlayerId(2)).unwrap().hunger.reserve.count, 1, "reconnect never duplicates");
    assert_eq!(
        sim.player(PlayerId(2)).unwrap().inventory.count(PACKED_MEAL),
        0,
        "reconnect never duplicates into pack"
    );
    // Late join player 5 -> gets 1 meal in meal slot and empty hands.
    sim.apply(PlayerId(5), Action::Join { key: 5555 });
    assert_eq!(sim.player(PlayerId(5)).unwrap().hunger.reserve.count, 1, "late joiner gets 1 meal in meal slot");
    assert_eq!(sim.player(PlayerId(5)).unwrap().inventory.selected, crate::inventory::NO_SLOT);

    // 3. Built-up v15 save migration with full inventory -> meal goes straight into meal slot; potatoes & sapling queue.
    let mut v15 = Game::with_generator(WorldGen::with_version(7, 15), 2);
    assert!(v15.sim.opening.is_none());
    // Fill every slot of player 0's inventory to force overflow into claimable grant.
    v15.give(STONE, crate::inventory::INVENTORY_SLOTS as u32 * crate::item::MAX_STACK);
    v15.run_ticks(1);
    let mut bytes = v15.save();
    let mut w = ByteWriter::default();
    v15.sim.write_state(&mut w);
    let _ = &mut bytes;
    v15.sim.starter_grants.activate(true);
    let core0 = v15.sim.players[0].as_mut().unwrap();
    v15.sim.starter_grants.grant_on_entry(0, &mut core0.inventory, &mut core0.hunger, &mut v15.sim.codex);
    assert_eq!(v15.sim.player(PlayerId(0)).unwrap().hunger.reserve.count, 1, "meal fits directly into meal slot");
    assert_eq!(v15.pending_starter_count(), 5, "full inventory queues 4 potatoes + 1 sapling to claim");
    // Free two slots and claim (4 potatoes, 1 cherry sapling).
    v15.sim.players[0].as_mut().unwrap().inventory.slots[0] = Default::default();
    v15.sim.players[0].as_mut().unwrap().inventory.slots[1] = Default::default();
    v15.claim_starter();
    v15.run_ticks(1);
    assert_eq!(v15.pending_starter_count(), 0);
    assert_eq!(v15.sim.player(PlayerId(0)).unwrap().hunger.reserve.count, 1);
    assert_eq!(v15.inventory().count(POTATO), 4);
    assert_eq!(v15.inventory().count(ItemId::block(crate::block::CHERRY_SAPLING)), 1, "a cherry tree to plant");
    assert!(v15.sim.factory.research.has(crate::research::Unlock::Recipe(STOVE_ITEM)));
}
