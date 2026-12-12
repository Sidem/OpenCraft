use super::*;
use crate::action::Action;
use crate::block::{self, LIQUID, TOWN_DEPOT};
use crate::item::ItemId;
use crate::save::SAVE_VERSION;
use crate::settlements::{raise, Town, ORDERS};
use crate::sim::{PlayerId, SimEvent};
use crate::worldgen::{Water, SEA_LEVEL};
use crate::Game;

const SEED: u32 = 2024;
const P: PlayerId = PlayerId(0);

/// A harbour camp at a shore found on a grid, its depot `up` blocks over the ground, its houses planned but not built.
fn harbour(up: i32) -> (Sim, IVec3) {
    harbour_with(up, |_, _| ())
}

/// The same, with what the player built round the depot before the camp came.
fn harbour_with(up: i32, build: impl Fn(&mut Sim, IVec3)) -> (Sim, IVec3) {
    let mut sim = Sim::new(SEED, 2);
    let gen = sim.world.generator();
    let spots = (8..100).flat_map(|r| (-r..=r).map(move |k| (k * 24, -r * 24)));
    let (x, z) = { spots }.find(|&(x, z)| gen.open_water(x, z) == Some(Water::Sea)).expect("a shore");
    let at = IVec3::new(x, gen.height_at(x, z).max(SEA_LEVEL) + 1 + up, z);
    sim.apply(P, Action::Give { item: ItemId::block(TOWN_DEPOT), count: 1 });
    sim.apply(P, Action::PlaceBlock { pos: at, slot: 0, facing: 0, against: at - IVec3::new(0, 1, 0) });
    build(&mut sim, at);
    let t = sim.settlements.towns.last_mut().expect("founded");
    (t.built, t.due, t.delivered) = (1, u64::MAX, vec![0; ORDERS[1].len()]);
    sim.step();
    (sim, at)
}

fn town(sim: &Sim) -> &Town {
    &sim.settlements.towns[0]
}

/// Steps `sim` until its town has built all it planned.
fn finish(sim: &mut Sim) {
    for _ in 0..20 * 60 * crate::TICK_RATE {
        sim.step();
        if town(sim).cursor as usize == town(sim).plots.len() && town(sim).drones.is_empty() {
            return;
        }
    }
    panic!("not built within 20 minutes");
}

#[test]
fn a_harbours_drones_lay_jetties_over_the_water_in_the_streets_and_lay_a_broken_plank_again() {
    let (mut sim, at) = harbour(0);
    let t = town(&sim).clone();
    let steps: Vec<Step> = t.plots.iter().flat_map(|p| p.walk.clone()).collect();
    let wet = |sim: &mut Sim, s: &Step| {
        LIQUID[sim.world.block_anywhere_or_generate(s.pos - IVec3::new(0, 1, 0)) as usize] && s.depth > 0
    };
    let over: Vec<Step> = steps.iter().filter(|s| wet(&mut sim, s)).copied().collect();
    assert!(over.len() >= 8, "{} decks lie on the water", over.len());
    // Nothing is laid where another building could come, or twice.
    let off = |v: i32| (v + PITCH / 2).rem_euclid(PITCH) - PITCH / 2;
    for (k, p) in t.plots.iter().enumerate() {
        let own = at + super::super::plans::slot_offset(p.slot);
        for s in &p.walk {
            let near = |c: IVec3| (s.pos.x - c.x).abs().max((s.pos.z - c.z).abs()) <= HALF_PLOT;
            let street = off(s.pos.x - at.x).abs().max(off(s.pos.z - at.z).abs()) > HALF_PLOT;
            assert!(street || near(own) || near(at), "{s:?} of plot {k} stands on another plot");
        }
    }
    for (k, s) in steps.iter().enumerate().filter(|(_, s)| s.depth > 0) {
        assert!(!steps[..k].iter().any(|o| o.depth > 0 && (o.pos.x, o.pos.z) == (s.pos.x, s.pos.z)), "{s:?} twice");
    }

    finish(&mut sim);
    let palette = &super::super::PALETTES[0];
    for s in &over {
        let deck = s.pos - IVec3::new(0, 1, 0);
        assert_eq!(sim.world.block_anywhere_or_generate(deck), palette.trim, "{s:?} is laid");
        assert_eq!(sim.world.block_anywhere_or_generate(s.pos + IVec3::new(0, 1, 0)), block::AIR);
    }
    let deck = over[0].pos - IVec3::new(0, 1, 0);
    assert!(sim.settlements.in_plot(deck));
    sim.events.clear();
    sim.apply(P, Action::BreakBlock { pos: deck });
    assert_ne!(sim.world.block_anywhere_or_generate(deck), palette.trim);
    assert!(!sim.events.iter().any(|e| matches!(e, SimEvent::Dropped { .. })), "a town's plank can't be farmed");
    finish(&mut sim);
    assert_eq!(sim.world.block_anywhere_or_generate(deck), palette.trim, "laid again");

    // The ways survive a save.
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut back = Sim::new(SEED, 2);
    back.read_state(&mut ByteReader::new(&w.bytes)).expect("reads");
    assert_eq!(back.settlements.towns, sim.settlements.towns);
    assert_eq!(back.state_hash(), sim.state_hash());
}

#[test]
fn a_depot_high_in_the_air_gets_houses_but_no_ways() {
    let (sim, _) = harbour(100);
    assert!(!town(&sim).plots.is_empty());
    assert!(town(&sim).plots.iter().all(|p| p.walk.is_empty()));
}

#[test]
fn a_walled_off_depot_leaves_each_house_a_jetty_to_dry_ground() {
    // A wall four high in the water and on the ground, close round the depot.
    let (mut sim, at) = harbour_with(0, |sim, at| {
        for (x, z) in
            (-5..=5).flat_map(|x| (-5..=5).map(move |z| (x, z))).filter(|c: &(i32, i32)| c.0.abs().max(c.1.abs()) == 5)
        {
            for y in -3..12 {
                sim.world.set_block_anywhere(at + IVec3::new(x, y, z), block::CONCRETE);
            }
        }
    });
    let t = town(&sim).clone();
    let mut jetties = 0;
    for p in t.plots.iter().filter(|p| !p.walk.is_empty()) {
        let far = |s: &Step| (s.pos.x - at.x).abs().max((s.pos.z - at.z).abs());
        assert!(p.walk.iter().all(|s| far(s) > 5), "stays outside the wall");
        // Its far end lies beside dry ground, or joins a neighbour's jetty.
        let mut floors = Floors::default();
        let end = p.walk[0].pos;
        let dry = DIRS.iter().any(|&d| {
            let f = sim.floor(end.x + d.x, end.z + d.z, &mut floors);
            f.is_some_and(|f| f.top == f.surface && (f.top + 1 - end.y).abs() <= 1)
        });
        let others = t.plots.iter().filter(|o| o.slot != p.slot).flat_map(|o| &o.walk);
        let joins = { others }.any(|s| (s.pos.x - end.x).abs() + (s.pos.z - end.z).abs() == 1);
        assert!(dry || joins, "{end:?} leads ashore");
        jetties += usize::from(dry);
    }
    assert!(jetties > 0, "a house of the camp stands over water");
}

#[test]
fn belts_are_stepped_over_and_machines_walked_round() {
    let (mut sim, at) = harbour(0);
    let mut floors = Floors::default();
    let dry = (-40..40).flat_map(|x| (-40..40).map(move |z| (at.x + x, at.z + z)));
    let dry = { dry }.find(|&(x, z)| sim.floor(x, z, &mut floors).is_some_and(|f| f.natural(f.top + 1) && !f.grown));
    let (x, z) = dry.expect("dry ground");
    let top = sim.floor(x, z, &mut floors).unwrap().top;
    let on = IVec3::new(x, top + 1, z);
    let prices = |sim: &mut Sim, b| {
        sim.world.set_block_anywhere(on, b);
        let mut floors = Floors::default();
        [0, 1].map(|dy| sim.price(on + IVec3::new(0, dy, 0), true, &mut floors))
    };
    assert_eq!(prices(&mut sim, block::AIR), [Some(WALK), Some(LAY + HIGH)]);
    assert_eq!(prices(&mut sim, block::BELT), [Some(WALK), None], "over a belt, with nothing laid on it");
    assert_eq!(prices(&mut sim, block::WOOD_FENCE), [None, None]);
    assert_eq!(prices(&mut sim, block::STONE), [None, Some(WALK)], "the player's floor is ground");
    sim.factory.add_storage(on);
    assert_eq!(prices(&mut sim, block::STORAGE), [None, None]);
}

#[test]
fn a_stair_runs_on_below_the_porch_and_bare_ground_keeps_its_own_steps() {
    let mut floors = Floors::default();
    // Bare ground climbing one, level, one: then the porch a step up, and the floor inside.
    let tops = [10, 11, 11, 12];
    for (x, top) in tops.into_iter().enumerate() {
        let f = Floor { top, surface: top, grown: false, run: false, laid: false, stair: false };
        floors.insert((x as i32, 0), Some(f));
    }
    let mut way: Vec<Node> = tops.iter().enumerate().map(|(x, t)| IVec3::new(x as i32, t + 1, 0)).collect();
    way.push(IVec3::new(4, 14, 0));
    let laid = lay(&way, Some(way[3]), &floors);
    assert_eq!(laid, [Step { pos: way[2], rise: Some(1), depth: 0 }]);
    // The same over water: decks, with a stair at the foot of each climb.
    for f in floors.values_mut().flatten() {
        f.top = 5;
        f.surface = 9;
    }
    let laid = lay(&way, None, &floors);
    let rises: Vec<_> = laid.iter().map(|s| (s.rise, s.depth)).collect();
    assert_eq!(rises, [(Some(1), 5), (None, 6), (Some(1), 6), (Some(1), 7)]);
}

/// Saved at version 117: a harbour camp at (-192, 63, -192), its three houses planned, the first built and four drones
/// out at the second.
const V117_SAVE: &[u8] = include_bytes!("v117.ocworld");

#[test]
fn a_save_117_keeps_its_houses_without_ways_and_its_next_stage_gets_them() {
    assert_eq!(u32::from_le_bytes(V117_SAVE[4..8].try_into().unwrap()), 117);
    let mut g = Game::load(V117_SAVE, 2).expect("loads");
    let old = town(&g.sim).clone();
    assert_eq!((old.built, old.cursor, old.drones.len()), (1, 1, 4));
    let plots: Vec<_> = old.plots.iter().map(|p| (p.slot, p.stage, p.building, p.base)).collect();
    assert_eq!(plots, [(10, 1, 0, 63), (23, 1, 1, 63), (33, 1, 2, 63)]);
    assert!(old.plots.iter().all(|p| p.walk.is_empty()));
    let first = old.plots[0].cells(old.pos, old.kind);
    let before: Vec<_> = first.iter().map(|c| g.sim.world.block_anywhere_or_generate(c.pos)).collect();

    let saved = g.save();
    assert_eq!(u32::from_le_bytes(saved[4..8].try_into().unwrap()), SAVE_VERSION);
    assert_eq!(Game::load(&saved, 2).expect("loads").sim.state_hash(), g.sim.state_hash());

    let t = &mut g.sim.settlements.towns[0];
    (t.built, t.due, t.delivered, t.stalled) = (2, u64::MAX, vec![0; ORDERS[2].len()], false);
    g.sim.step();
    let t = town(&g.sim).clone();
    assert_eq!(t.plots[..3], old.plots[..], "the old houses stay as they were");
    assert!(t.plots[3..].iter().any(|p| !p.walk.is_empty()), "the hamlet's get their ways");
    raise(&mut g.sim, 0);
    let after: Vec<_> = first.iter().map(|c| g.sim.world.block_anywhere_or_generate(c.pos)).collect();
    assert_eq!(before, after, "nothing of the first house changed");
}
