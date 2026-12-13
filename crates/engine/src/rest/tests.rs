//! Beds and co-op rest: the core's rules on a bare `Sim`, the faster world in a solo `Game`, and two peers in lockstep.

use super::*;
use crate::action::Action;
use crate::item::BED_ITEM;
use crate::sim::tests::SEED;
use crate::Game;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

/// A free cell on the ground near the origin.
fn ground(sim: &Sim) -> IVec3 {
    IVec3::new(3, sim.world.generator().height_at(3, 3) + 1, 3)
}

/// Puts a bed at `pos` straight into the world, as placing one would.
fn bed(sim: &mut Sim, pos: IVec3) {
    assert!(sim.put_bed(A, pos));
}

#[test]
fn a_bed_places_as_a_half_slab_and_lying_needs_one() {
    let mut sim = Sim::new(SEED, 2);
    let at = ground(&sim);
    sim.apply(A, Action::Give { item: BED_ITEM, count: 1 });
    let slot = sim.player(A).unwrap().inventory.slots.iter().position(|s| s.item == BED_ITEM).unwrap() as u8;
    sim.apply(A, Action::PlaceBlock { pos: at, slot, facing: 0, against: at - IVec3::new(0, 1, 0) });
    assert_eq!(sim.world.block_anywhere_or_generate(at), BED);
    assert_eq!(sim.world.shape_anywhere(at), shape::SLAB_B2, "a bed is a bottom half slab");
    assert_eq!(sim.player(A).unwrap().inventory.count(BED_ITEM), 0, "the item went into the world");

    sim.apply(A, Action::Rest(Lying { at: at + IVec3::new(1, 0, 0), pace: 8 }));
    assert_eq!(sim.rest.of(A), None, "no bed there");
    sim.apply(A, Action::Rest(Lying { at, pace: 8 }));
    assert_eq!(sim.rest.of(A), Some(Lying { at, pace: 8 }));
    assert_eq!(sim.rest_speed(), 8, "alone and lying: the world runs at this player's pace");

    // The bed is broken: the next check gets the player up.
    sim.apply(A, Action::BreakBlock { pos: at });
    for _ in 0..CHECK_TICKS {
        sim.step();
    }
    assert_eq!((sim.rest.of(A), sim.rest_speed()), (None, 1));
}

#[test]
fn the_world_waits_for_everyone_and_runs_at_the_slowest_pace() {
    let mut sim = Sim::new(SEED, 2);
    let at = ground(&sim);
    bed(&mut sim, at);
    bed(&mut sim, at + IVec3::new(2, 0, 0));
    sim.apply(B, Action::Join { key: 0 });
    sim.apply(A, Action::Rest(Lying { at, pace: 8 }));
    assert_eq!(sim.rest_speed(), 1, "B is still up");
    sim.apply(B, Action::Rest(Lying { at: at + IVec3::new(2, 0, 0), pace: 5 }));
    assert_eq!(sim.rest_speed(), 5, "the slower machine sets the speed");
    sim.apply(B, Action::Rest(Lying { at: at + IVec3::new(2, 0, 0), pace: 200 }));
    assert_eq!(sim.rest_speed(), u32::from(MAX_SPEED), "a pace is clamped");
    sim.apply(A, Action::Rest(Lying { at, pace: 1 }));
    assert_eq!(sim.rest_speed(), u32::from(MIN_SPEED), "never slower than the least rest gives");
    sim.apply(B, Action::Rest(Lying { at, pace: 0 }));
    assert_eq!(sim.rest_speed(), 1, "B got up");

    // Joining and leaving get a player up, so a newcomer never inherits a bed.
    sim.apply(B, Action::Rest(Lying { at, pace: 6 }));
    sim.apply(B, Action::Leave { pos: crate::math::Vec3::ZERO });
    assert_eq!((sim.rest.of(B), sim.rest_speed()), (None, 4), "only A is left, lying at 4");
    sim.apply(B, Action::Join { key: 0 });
    assert_eq!((sim.rest.of(B), sim.rest_speed()), (None, 1));
}

#[test]
fn a_finished_town_house_counts_as_a_bed() {
    let mut sim = Sim::new(SEED, 2);
    let mut town = crate::settlements::Town::new(IVec3::new(400, 40, 400), 0);
    let plot = crate::settlements::Plot { slot: 0, stage: 1, building: 0, base: 41, walk: Vec::new() };
    let (lo, hi) = plot.room(town.pos);
    town.plots.push(plot);
    sim.settlements.towns.push(town);
    let inside = IVec3::new((lo.x + hi.x) / 2, lo.y, (lo.z + hi.z) / 2);
    assert!(!sim.bed_at(inside), "a house still being built is no bed");
    sim.settlements.towns[0].cursor = 1;
    assert!(sim.bed_at(inside), "inside the finished house, at floor level");
    assert!(!sim.bed_at(inside + IVec3::new(0, 3, 0)), "not up in the roof");
    assert!(!sim.bed_at(IVec3::new(hi.x + 1, lo.y, lo.z)), "not outside its walls");
}

#[test]
fn rest_is_not_saved_but_the_state_hash_ignores_it() {
    let mut sim = Sim::new(SEED, 2);
    let at = ground(&sim);
    bed(&mut sim, at);
    let up = sim.state_hash();
    sim.apply(A, Action::Rest(Lying { at, pace: 6 }));
    assert_eq!(sim.state_hash(), up, "rest never changes what a tick does");
}

/// A solo game with a bed under the player, lying down through the hands.
fn lying_solo() -> Game {
    let mut g = Game::new(SEED, 2);
    crate::tests::run_until_ready(&mut g);
    let at = g.body().pos.floor() + IVec3::new(2, 0, 0);
    g.sim.world.set_shaped_anywhere(at, BED, shape::SLAB_B2);
    let spot = at.as_vec3() + crate::math::Vec3::new(0.5, 0.5, 0.5);
    g.rest_hands.lying = Some((at, spot, g.sim.tick));
    g.act(Action::Rest(Lying { at, pace: 8 }));
    g.update(1.0 / 60.0);
    g
}

#[test]
fn lying_down_runs_a_solo_world_faster_and_moving_gets_up() {
    let mut g = lying_solo();
    let speed = g.world_speed();
    assert!((u32::from(MIN_SPEED)..=u32::from(MAX_SPEED)).contains(&speed), "speed {speed}");
    let from = g.sim.tick;
    for _ in 0..60 {
        g.update(1.0 / 60.0);
    }
    let ran = g.sim.tick - from;
    assert!(ran >= 60 * u64::from(MIN_SPEED) - 2, "a second at {speed}x ran {ran} ticks");
    let spot = g.rest_hands.lying.unwrap().1;
    assert_eq!(g.body().pos, spot, "the body stays on the bed");

    g.set_move(1.0, 0.0, false, false, false);
    for _ in 0..3 {
        g.update(1.0 / 60.0);
    }
    assert_eq!((g.sim.rest.of(A), g.rest_hands.lying, g.world_speed()), (None, None, 1), "walking gets up");
}

#[test]
fn the_pace_follows_what_a_tick_costs_here() {
    let mut g = Game::new(SEED, 2);
    for (ms, pace) in [(0.2, 8), (1.0, 6), (1.4, 4), (5.0, 4)] {
        g.rest_hands.cost = ms;
        assert_eq!(g.pace(), pace, "{ms} ms a tick");
    }
}

/// A host (A) and a client (B) who joined before the first tick, both with a bed (the same edit on both).
fn resting_pair() -> (Game, Game, [IVec3; 2]) {
    let mut host = Game::new(SEED, 2);
    host.start_host();
    assert_eq!(host.host_join(0), Ok(1));
    let mut client = Game::new(SEED, 2);
    assert!(client.start_client(1));
    let at = ground(&host.sim);
    let beds = [at, at + IVec3::new(2, 0, 0)];
    for g in [&mut host, &mut client] {
        for b in beds {
            g.sim.world.set_shaped_anywhere(b, BED, shape::SLAB_B2);
        }
    }
    (host, client, beds)
}

/// One frame for both: the client's actions to the host, the host's frame, its frames to the client, the client's
/// frame.
fn frame(host: &mut Game, client: &mut Game) {
    assert!(host.host_stamp(1, &client.take_outbox()));
    host.update(1.0 / 60.0);
    assert!(client.push_frames(&host.take_frames()));
    client.update(1.0 / 60.0);
}

#[test]
fn co_op_rest_runs_both_peers_faster_in_step() {
    let (mut host, mut client, beds) = resting_pair();
    for _ in 0..30 {
        frame(&mut host, &mut client);
    }
    host.act(Action::Rest(Lying { at: beds[0], pace: 8 }));
    for _ in 0..30 {
        frame(&mut host, &mut client);
    }
    assert_eq!(host.world_speed(), 1, "the host waits for the client");
    client.act(Action::Rest(Lying { at: beds[1], pace: 5 }));
    for _ in 0..30 {
        frame(&mut host, &mut client);
    }
    assert_eq!((host.world_speed(), client.sim.rest_speed()), (5, 5), "both agree on the slower pace");
    assert_eq!(client.world_speed(), 1, "a client follows the host's frames instead of running ahead");

    let from = host.sim.tick;
    for _ in 0..120 {
        frame(&mut host, &mut client);
    }
    assert!(host.sim.tick - from >= 120 * 5 - 2, "two seconds at 5x ran {} ticks", host.sim.tick - from);
    assert_eq!(client.sim.tick, host.sim.tick, "the client keeps up");
    let (h, c) = (host.take_checksums(), client.take_checksums());
    assert!(h.len() >= 2 * 10, "{} checked", h.len() / 2);
    assert_eq!(h, c, "every 60th tick's hash agrees");

    // A joiner's snapshot carries who lies down, and the newcomer, still up, stops the fast world.
    let id = host.host_join(0xbed).unwrap();
    let joiner = Game::from_snapshot(&host.snapshot(), id, 2).expect("starts");
    assert_eq!(joiner.sim.rest, host.sim.rest);
    host.update(1.0 / 60.0);
    host.update(1.0 / 60.0);
    assert_eq!(host.sim.rest_speed(), 1, "the joiner is up");
}
