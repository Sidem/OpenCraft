use super::*;
use crate::action::Action;
use crate::daytime::{DAY_TICKS, START};
use crate::item::stack_size;
use crate::math::Vec3;
use crate::sim::{PlayerId, Sim, SimEvent};
use crate::Game;

const CHERRY: &FruitTree = &FRUIT_TREES[0];
const FOOT: IVec3 = IVec3::new(10, 70, -4);
const SEED: u32 = 7;

/// The first tick of autumn in `year`.
fn autumn(year: u64) -> u64 {
    year * 4 * SEASON_TICKS + 2 * SEASON_TICKS - START
}

#[test]
fn a_tree_bears_its_fruit_through_autumn_and_none_in_other_seasons() {
    let f = Fruit::default();
    let crop = |tick| f.crop(CHERRY, FOOT, tick, SEED, false);
    assert_eq!(crop(0), Crop::default(), "nothing in spring");
    assert_eq!(crop(autumn(0) - 1), Crop::default(), "nothing in the last tick of summer");
    assert_eq!(crop(autumn(0)), Crop { hanging: 3, ground: 0 }, "ripe on autumn's first tick");
    let mut last = crop(autumn(0));
    for day in 0..9 {
        let c = crop(autumn(0) + day * DAY_TICKS + DAY_TICKS / 2);
        assert_eq!(c.hanging + c.ground, 3, "day {day}: none lost in autumn");
        assert!(c.hanging <= last.hanging, "day {day}: fruit only falls");
        last = c;
    }
    assert_eq!(crop(autumn(0) + SEASON_TICKS - 1), Crop { hanging: 0, ground: 3 }, "all fallen by autumn's end");
    assert_eq!(crop(autumn(0) + SEASON_TICKS), Crop::default(), "gone by winter");
    assert_eq!(crop(autumn(3)), Crop { hanging: 3, ground: 0 }, "every year again");
    // Trees drop at their own hours: some have dropped one in the first third, some not.
    let first = (0..64).map(|i| f.crop(CHERRY, FOOT + IVec3::new(i, 0, 0), autumn(0) + SEASON_TICKS / 6, SEED, false));
    let dropped = first.filter(|c| c.ground > 0).count();
    assert!((10..54).contains(&dropped), "{dropped} of 64 trees dropped one early");
}

#[test]
fn shaking_picking_and_felling_never_give_more_than_a_tree_bears() {
    let mut f = Fruit::default();
    let mid = autumn(0) + SEASON_TICKS / 2;
    let c = f.crop(CHERRY, FOOT, mid, SEED, false);
    assert_eq!(c.hanging + c.ground, 3);
    let mut shaken = 0;
    while f.shake(CHERRY, FOOT, mid, SEED, false) {
        shaken += 1;
    }
    assert_eq!(shaken, c.hanging, "every hanging fruit shakes down once");
    assert!(f.pick(FOOT, mid, c.ground));
    assert_eq!(f.crop(CHERRY, FOOT, mid, SEED, false), Crop::default());
    assert_eq!(f.crop(CHERRY, FOOT, autumn(0) + SEASON_TICKS - 1, SEED, false), Crop::default(), "none falls later");
    assert_eq!(f.fell(CHERRY, FOOT, mid, SEED, false), 0, "a bare tree gives nothing when felled");

    // Felled full: half the 3 hanging (1) and nothing on the ground; the stump bears no more this year.
    let other = FOOT + IVec3::new(5, 0, 0);
    assert_eq!(f.fell(CHERRY, other, autumn(0), SEED, false), 1);
    assert_eq!(f.crop(CHERRY, other, autumn(0) + 1, SEED, false), Crop::default());
    // Felled late: everything on the ground comes too.
    let late = FOOT + IVec3::new(9, 0, 0);
    let end = autumn(0) + SEASON_TICKS - 1;
    assert_eq!(f.fell(CHERRY, late, end, SEED, false), 3);
    assert_eq!(f.crop(CHERRY, FOOT, autumn(1), SEED, false).hanging, 3, "next year it bears again");
    assert!(f.shake(CHERRY, FOOT, autumn(1), SEED, false));
    assert_eq!(f.records.len(), 1, "last year's records went with the first change of this year");
}

#[test]
fn the_hut_tree_bears_from_the_first_morning_until_its_first_autumn() {
    let mut f = Fruit::default();
    assert_eq!(f.crop(CHERRY, FOOT, 0, SEED, true), Crop { hanging: 3, ground: 0 });
    assert!(f.shake(CHERRY, FOOT, SEASON_TICKS, SEED, true), "shaken in summer");
    let c = f.crop(CHERRY, FOOT, autumn(0) + SEASON_TICKS - 1, SEED, true);
    assert_eq!(c.hanging + c.ground, 2, "the summer's shake counts against its first autumn");
    assert_eq!(f.crop(CHERRY, FOOT, autumn(0) + SEASON_TICKS, SEED, true), Crop::default(), "bare in winter");
    assert_eq!(f.crop(CHERRY, FOOT, autumn(1) - SEASON_TICKS, SEED, true), Crop::default(), "bare its second summer");
}

#[test]
fn a_full_record_refuses_new_trees_and_saves_read_back() {
    let mut f = Fruit::default();
    for i in 0..MAX_FRUIT_RECORDS as i32 {
        assert!(f.shake(CHERRY, IVec3::new(i, 70, 0), autumn(0), SEED, false));
    }
    assert!(!f.shake(CHERRY, IVec3::new(-1, 70, 0), autumn(0), SEED, false), "full: a new tree is refused");
    assert!(f.shake(CHERRY, IVec3::new(0, 70, 0), autumn(0), SEED, false), "a known tree still shakes");
    let mut w = ByteWriter::default();
    f.write_state(&mut w);
    assert_eq!(Fruit::read_state(&mut ByteReader::new(&w.bytes)), Some(f.clone()));
    // Out of order is a damaged save.
    let mut bad = Fruit::default();
    bad.records = vec![f.records[1], f.records[0]];
    let mut w = ByteWriter::default();
    bad.write_state(&mut w);
    assert_eq!(Fruit::read_state(&mut ByteReader::new(&w.bytes)), None);
    // Save 121's berry regrowth list is read past.
    let mut w = ByteWriter::default();
    w.count(2);
    for _ in 0..2 {
        w.ivec3(FOOT);
        w.u64(9);
        w.u64(36_000);
    }
    w.u8(0xAB);
    let mut r = ByteReader::new(&w.bytes);
    r.version = 121;
    assert_eq!(Fruit::read_state(&mut r), Some(Fruit::default()));
    assert_eq!(r.u8(), Some(0xAB), "exactly the old list was read");
}

/// A swing at the hut tree's bark from the south.
fn swing(g: &Game) -> Action {
    let pos = g.sim.opening.unwrap().hut.unwrap().tree;
    Action::ChopTree { pos, at: pos.as_vec3() + Vec3::new(0.5, 0.6, -0.1), from: 12 }
}

#[test]
fn two_players_shaking_on_one_tick_take_one_fruit_each_and_peers_agree() {
    let peer = || {
        let mut g = Game::new_normal(22, 2);
        g.sim.apply(PlayerId(1), Action::Join { key: 77 });
        g
    };
    let (mut a, mut b) = (peer(), peer());
    let tree = a.sim.opening.unwrap().hut.unwrap().tree;
    for g in [&mut a, &mut b] {
        let tick = g.sim.tick;
        let act = swing(g);
        g.sim.queue(tick, PlayerId(0), act.clone());
        g.sim.queue(tick, PlayerId(1), act);
        g.sim.step();
        let drops = g.sim.events.iter().filter(|e| matches!(e, SimEvent::Dropped { item: CHERRIES, .. })).count();
        assert_eq!(drops, 2, "each swing shakes one down");
        assert_eq!(g.fruit_crop(tree).unwrap().crop, Crop { hanging: 1, ground: 0 });
    }
    assert_eq!(a.sim.state_hash(), b.sim.state_hash(), "both peers hold the same record");
}

#[test]
fn windfall_is_gathered_once_and_survives_a_reload_mid_autumn() {
    let mut g = Game::new_normal(22, 2);
    let tree = g.sim.opening.unwrap().hut.unwrap().tree;
    g.sim.tick = autumn(0) + SEASON_TICKS - DAY_TICKS;
    let c = g.fruit_crop(tree).unwrap().crop;
    assert_eq!((c.hanging, c.ground), (0, 3), "by autumn's last day all three lie under the tree");
    assert!(crate::fruit_view::card(&g.fruit_crop(tree).unwrap(), g.sim.tick).action == Some("Gather"));

    // Room for one only: one is gathered, two stay.
    let stone = ItemId::block(crate::block::STONE);
    let inv = &mut g.sim.players[0].as_mut().unwrap().inventory;
    inv.add(stone, u32::MAX / 2);
    assert!(inv.remove(stone, stack_size(stone)));
    assert_eq!(inv.add(CHERRIES, stack_size(CHERRIES) - 1), 0);
    g.act(Action::Gather { pos: tree });
    g.run_ticks(1);
    assert_eq!(g.inventory().count(CHERRIES), stack_size(CHERRIES));
    assert_eq!(g.fruit_crop(tree).unwrap().crop.ground, 2);

    let mut loaded = Game::load(&g.save(), 2).unwrap();
    assert_eq!(loaded.sim.state_hash(), g.sim.state_hash());
    assert_eq!(loaded.fruit_crop(tree).unwrap().crop.ground, 2, "what was taken is saved");
    assert!(loaded.sim.players[0].as_mut().unwrap().inventory.remove(stone, stack_size(stone)));
    loaded.act(Action::Gather { pos: tree });
    loaded.run_ticks(1);
    loaded.act(Action::Gather { pos: tree });
    loaded.run_ticks(1);
    assert_eq!(loaded.fruit_crop(tree).unwrap().crop.ground, 0, "the rest is gathered, once");
    assert_eq!(loaded.inventory().count(CHERRIES), stack_size(CHERRIES) + 2);
}

#[test]
fn a_felled_fruit_tree_drops_its_windfall_with_its_wood() {
    let mut sim = Sim::with_generator(crate::worldgen::WorldGen::new(22), 0);
    sim.build_opening();
    let tree = sim.opening.unwrap().hut.unwrap().tree;
    let at = tree.as_vec3() + Vec3::new(0.5, 0.6, -0.1);
    // Late in autumn all three lie under it: no swing shakes, every swing chops, and the windfall comes with the wood.
    sim.tick = autumn(0) + SEASON_TICKS - DAY_TICKS;
    for _ in 0..400 {
        sim.apply(PlayerId(0), Action::ChopTree { pos: tree, at, from: 12 });
        if sim.world.block_anywhere_or_generate(tree) != crate::block::CHERRY_LOG {
            break;
        }
    }
    assert_ne!(sim.world.block_anywhere_or_generate(tree), crate::block::CHERRY_LOG, "the tree came down");
    let dropped = |sim: &Sim| -> u32 {
        sim.events
            .iter()
            .filter_map(|e| match *e {
                SimEvent::Dropped { item: CHERRIES, count, .. } => Some(count),
                _ => None,
            })
            .sum()
    };
    assert_eq!(dropped(&sim), 0, "nothing shaken");
    for _ in 0..200 {
        sim.step();
    }
    assert_eq!(dropped(&sim), 3, "the windfall lands with the wood");
    let world = &mut sim.world;
    assert!(tree_crop(&sim.fruit, |p| world.block_anywhere_or_generate(p), tree, sim.tick, 1, None).is_none());
    assert_eq!(sim.fruit.crop(CHERRY, tree, sim.tick, sim.world.generator().seed(), true), Crop::default(), "gone");
}
