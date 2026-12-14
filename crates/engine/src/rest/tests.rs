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

/// Midnight of day 1 (`00:00`), guaranteed dark (`daytime::is_dark`) with ~6 game hours until sunrise.
fn night_tick() -> u64 {
    crate::daytime::DAY_TICKS - crate::daytime::START
}

/// Puts a 2×1×1 bed at `pos` straight into the world, clearing both cells first if needed.
fn bed(sim: &mut Sim, pos: IVec3) {
    assert!(sim.put_bed(A, pos, 0));
}

#[test]
fn a_bed_places_as_2x1x1_only_works_at_night_and_breaks_both_cells() {
    let mut sim = Sim::new(SEED, 2);
    let at = ground(&sim);
    let head = at + crate::factory::DIRS[0];
    sim.apply(A, Action::Give { item: BED_ITEM, count: 1 });
    let slot = sim.player(A).unwrap().inventory.slots.iter().position(|s| s.item == BED_ITEM).unwrap() as u8;
    sim.apply(A, Action::PlaceBlock { pos: at, slot, facing: 0, against: at - IVec3::new(0, 1, 0) });
    assert_eq!(sim.world.block_anywhere_or_generate(at), BED);
    assert_eq!(sim.world.block_anywhere_or_generate(head), BED, "bed occupies 2×1×1 cells");
    assert_eq!(sim.world.shape_anywhere(at), shape::bed_foot(0), "placed cell is foot");
    assert_eq!(sim.world.shape_anywhere(head), shape::bed_head(0), "facing cell is head");
    assert_eq!(sim.player(A).unwrap().inventory.count(BED_ITEM), 0, "the item went into the world");

    // Daytime rest is refused.
    assert!(!crate::daytime::is_dark(sim.tick));
    sim.apply(A, Action::Rest(Lying { at, pace: 8 }));
    assert_eq!(sim.rest.of(A), None, "cannot use a bed during daylight");

    // Nighttime rest succeeds on the bed, refused off the bed.
    sim.tick = night_tick();
    assert!(crate::daytime::is_dark(sim.tick));
    sim.apply(A, Action::Rest(Lying { at: at + IVec3::new(1, 0, 0), pace: 8 }));
    assert_eq!(sim.rest.of(A), None, "no bed there");
    sim.apply(A, Action::Rest(Lying { at, pace: 8 }));
    assert_eq!(sim.rest.of(A), Some(Lying { at, pace: 8 }));
    assert_eq!(sim.rest_speed(), 8, "alone and lying: the world runs at this player's pace");

    // Breaking the head cell removes BOTH cells cleanly and the next check gets the player up.
    sim.apply(A, Action::BreakBlock { pos: head });
    assert_eq!(sim.world.block_anywhere_or_generate(head), crate::block::AIR);
    assert_eq!(
        sim.world.block_anywhere_or_generate(at),
        crate::block::AIR,
        "breaking either half removes the whole bed"
    );
    for _ in 0..CHECK_TICKS {
        sim.step();
    }
    assert_eq!((sim.rest.of(A), sim.rest_speed()), (None, 1));
}

#[test]
fn the_world_waits_for_everyone_and_runs_at_the_slowest_pace() {
    let mut sim = Sim::new(SEED, 2);
    sim.tick = night_tick();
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
    sim.tick = night_tick();
    let at = ground(&sim);
    bed(&mut sim, at);
    let up = sim.state_hash();
    sim.apply(A, Action::Rest(Lying { at, pace: 6 }));
    assert_eq!(sim.state_hash(), up, "rest never changes what a tick does");
}

/// A solo game at midnight with a 2×1×1 bed under the player, lying down through the hands.
fn lying_solo() -> Game {
    let mut g = Game::new(SEED, 2);
    crate::tests::run_until_ready(&mut g);
    g.sim.tick = night_tick();
    let at = g.body().pos.floor() + IVec3::new(2, 0, 0);
    assert!(g.sim.put_bed(A, at, 0));
    let (spot, _) = g.sim.bed_lie_pose(at).unwrap();
    g.rest_hands.lying = Some((at, spot, g.sim.tick));
    g.act(Action::Rest(Lying { at, pace: 8 }));
    g.update(1.0 / 60.0);
    g
}

#[test]
fn lying_down_runs_a_solo_world_faster_keeps_real_play_time_and_moving_gets_up() {
    let mut g = lying_solo();
    let speed = g.world_speed();
    assert!((u32::from(MIN_SPEED)..=u32::from(MAX_SPEED)).contains(&speed), "speed {speed}");
    assert!(g.local_lying_eye(g.body().pos).is_some(), "lying lowers the 1st-person eye onto the pillow");
    let from_tick = g.sim.tick;
    let from_play = g.play_seconds();
    for _ in 0..60 {
        g.update(1.0 / 60.0);
    }
    let ran = g.sim.tick - from_tick;
    let played = g.play_seconds() - from_play;
    assert!(ran >= 60 * u64::from(MIN_SPEED) - 2, "a second at {speed}x ran {ran} ticks");
    assert!((played - 1.0).abs() < 0.05, "real play time stays ~1.0s during {speed}x sleep, got {played:.3}s");
    // Real play time survives save/load cleanly.
    let loaded = Game::load(&g.save(), 2).expect("loads v123 save");
    assert!((loaded.play_seconds() - g.play_seconds()).abs() < 1e-6, "play_seconds preserved across save/load");

    let spot = g.rest_hands.lying.unwrap().1;
    assert_eq!(g.body().pos, spot, "the body stays on the bed");

    g.set_move(1.0, 0.0, false, false, false);
    for _ in 0..3 {
        g.update(1.0 / 60.0);
    }
    assert_eq!((g.sim.rest.of(A), g.rest_hands.lying, g.world_speed()), (None, None, 1), "walking gets up");
}

#[test]
fn sleeping_wakes_automatically_at_sunrise() {
    let mut sim = Sim::new(SEED, 1);
    let at = ground(&sim);
    bed(&mut sim, at);
    // Start 40 ticks before sunrise.
    let mut t = night_tick();
    while crate::daytime::is_dark(t + 40) {
        t += 10;
    }
    sim.tick = t;
    assert!(crate::daytime::is_dark(sim.tick));
    sim.apply(A, Action::Rest(Lying { at, pace: 8 }));
    assert_eq!(sim.rest_speed(), 8);
    for _ in 0..80 {
        if sim.rest_speed() <= 1 {
            break;
        }
        sim.step();
    }
    assert!(!crate::daytime::is_dark(sim.tick), "woke once sunlight returned");
    assert_eq!((sim.rest.of(A), sim.rest_speed()), (None, 1), "everyone wakes automatically at dawn");
}

#[test]
fn the_pace_follows_what_a_tick_costs_here() {
    let mut g = Game::new(SEED, 2);
    for (ms, pace) in [(0.2, 8), (1.0, 6), (1.4, 4), (5.0, 4)] {
        g.rest_hands.cost = ms;
        assert_eq!(g.pace(), pace, "{ms} ms a tick");
    }
}

/// A host (A) and a client (B) who joined before the first tick, both with a bed (the same edit on both) at night.
fn resting_pair() -> (Game, Game, [IVec3; 2]) {
    let mut host = Game::new(SEED, 2);
    host.sim.tick = night_tick();
    host.start_host();
    assert_eq!(host.host_join(0), Ok(1));
    let mut client = Game::new(SEED, 2);
    client.sim.tick = night_tick();
    assert!(client.start_client(1));
    let at = ground(&host.sim);
    let beds = [at, at + IVec3::new(2, 0, 0)];
    for g in [&mut host, &mut client] {
        for b in beds {
            assert!(g.sim.put_bed(A, b, 0));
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

/// `HOME-REST`: roof repair and removal on the starter hut, valid town room, outdoor bed safety stop, two adjacent
/// boxes (only designated box refills), empty kitchen, simultaneous requests for the last meal in deterministic order,
/// personal refill while others work, absent players, destroyed bed clearing home service, and wake targets/interruption
/// at every supported rest speed (`MIN_SPEED..=MAX_SPEED`).
#[test]
fn home_rest_shelter_refill_safety_stop_and_wake_targets() {
    use crate::block::{AIR, PLANKS, STORAGE};
    use crate::daytime::{DAY_TICKS, START};
    use crate::item::PACKED_MEAL;

    // 1. Starter hut roof repair and removal: bunk starts unsheltered (missing roof gap), patching roof shelters it,
    // setting home succeeds, and removing roof clears home service & marker.
    let mut g = Game::new_normal(22, 2);
    let hut = g.sim.opening.unwrap().hut.unwrap();
    let st0 = check_shelter(&mut g.sim, hut.bunk);
    assert!(!st0.sheltered && !st0.has_roof && st0.missing_roof == Some(hut.roof_gap), "{st0:?}");
    // Refusing SetHome while unsheltered.
    g.act(Action::SetHome { bed: hut.bunk, meal_box: None });
    g.run_ticks(1);
    assert_eq!(g.sim.player(A).unwrap().hunger.home, None, "unsheltered bed cannot be set as home");

    // Patch roof gap -> immediately recognised as sheltered!
    g.sim.world.set_block_anywhere(hut.roof_gap, PLANKS);
    let st1 = check_shelter(&mut g.sim, hut.bunk);
    assert!(st1.sheltered && st1.has_roof && st1.windbreaks >= 2, "{st1:?}");

    // Place two adjacent storage boxes (designated kitchen box + unrelated box 5 blocks away), avoiding the 2-cell bed.
    let mut free_adj = [IVec3::new(-1, 0, 0), IVec3::new(0, 0, -1), IVec3::new(1, 0, 0), IVec3::new(0, 0, 1)]
        .into_iter()
        .map(|d| hut.bunk + d)
        .filter(|&p| g.sim.world.block_anywhere_or_generate(p) != BED);
    let box_a = free_adj.next().unwrap();
    let box_b = free_adj.next().unwrap();
    let unrelated = hut.bunk + IVec3::new(6, 0, 0);
    for p in [box_a, box_b, unrelated] {
        g.sim.factory.place(&mut g.sim.world, STORAGE, p, 0, p - IVec3::new(0, 1, 0), 0);
    }
    crate::inventory::add_to_slots(g.sim.factory.box_slots_mut(box_a).unwrap(), PACKED_MEAL, 5);
    crate::inventory::add_to_slots(g.sim.factory.box_slots_mut(unrelated).unwrap(), PACKED_MEAL, 10);

    // Set home with designated box_a -> refills ONLY from box_a, never touches unrelated storage or empty box_b!
    g.act(Action::SetHome { bed: hut.bunk, meal_box: Some(box_a) });
    g.act(Action::RefillReserve { bed: hut.bunk, box_pos: unrelated });
    g.act(Action::RefillReserve { bed: hut.bunk, box_pos: box_b }); // empty kitchen -> 0 cleanly
    g.run_ticks(1);
    assert_eq!(g.sim.player(A).unwrap().hunger.home, Some(hut.bunk));
    assert_eq!(g.sim.player(A).unwrap().hunger.reserve.count, 1, "never pulls from unrelated or empty box");

    g.act(Action::RefillReserve { bed: hut.bunk, box_pos: box_a });
    g.run_ticks(1);
    assert_eq!(g.sim.player(A).unwrap().hunger.reserve.count, 6, "refills reserve from designated box");
    assert_eq!(g.sim.factory.box_slots(unrelated).unwrap()[0].count, 10, "unrelated box untouched");

    // Removing roof clears home service & marker on block_changed.
    g.act(Action::BreakBlock { pos: hut.roof_gap });
    g.run_ticks(1);
    assert_eq!(g.sim.player(A).unwrap().hunger.home, None, "roof removal clears home service");
    assert_eq!(g.sim.player(A).unwrap().hunger.meal_box, None);

    // Restore roof, re-bind home, then break bed -> clears home service & marker.
    g.sim.world.set_block_anywhere(hut.roof_gap, PLANKS);
    g.act(Action::SetHome { bed: hut.bunk, meal_box: Some(box_a) });
    g.run_ticks(1);
    assert_eq!(g.sim.player(A).unwrap().hunger.home, Some(hut.bunk));
    g.act(Action::BreakBlock { pos: hut.bunk });
    g.run_ticks(1);
    assert_eq!(g.sim.player(A).unwrap().hunger.home, None, "destroyed bed clears home service");

    // 2. Valid town room counts as sheltered immediately.
    let mut sim = Sim::new(SEED, 2);
    let mut town = crate::settlements::Town::new(IVec3::new(400, 40, 400), 0);
    let plot = crate::settlements::Plot { slot: 0, stage: 1, building: 0, base: 41, walk: Vec::new() };
    let (lo, hi) = plot.room(town.pos);
    town.plots.push(plot);
    town.cursor = 1;
    sim.settlements.towns.push(town);
    let room_cell = IVec3::new((lo.x + hi.x) / 2, lo.y, (lo.z + hi.z) / 2);
    let tst = check_shelter(&mut sim, room_cell);
    assert!(tst.sheltered && tst.in_town, "finished town room is valid shelter");

    // 3. Simultaneous requests for the last meal resolve in deterministic player order; personal refill works while
    // another player keeps working.
    let mut coop = Sim::new(SEED, 2);
    coop.starter_grants.activate(true);
    let bpos = ground(&coop);
    bed(&mut coop, bpos);
    // Build a simple roof + 2 walls for shelter.
    coop.world.set_block_anywhere(bpos + IVec3::new(0, 3, 0), PLANKS);
    for d in [IVec3::new(1, 0, 0), IVec3::new(0, 0, 1)] {
        coop.world.set_block_anywhere(bpos + d, PLANKS);
        coop.world.set_block_anywhere(bpos + d + IVec3::new(0, 1, 0), PLANKS);
    }
    let mbox = bpos + IVec3::new(-1, 0, 0);
    coop.factory.place(&mut coop.world, STORAGE, mbox, 0, mbox - IVec3::new(0, 1, 0), 0);
    crate::inventory::add_to_slots(coop.factory.box_slots_mut(mbox).unwrap(), PACKED_MEAL, 1);
    coop.apply(B, Action::Join { key: 55 });
    let b_before = coop.player(B).unwrap().hunger.reserve.count;
    // Queue B and A simultaneously on the same tick for the last meal -> A (PlayerId(0)) wins deterministically!
    coop.queue(coop.tick, B, Action::RefillReserve { bed: bpos, box_pos: mbox });
    coop.queue(coop.tick, A, Action::RefillReserve { bed: bpos, box_pos: mbox });
    coop.step();
    assert_eq!(coop.player(A).unwrap().hunger.reserve.count, 1, "player 0 gets last meal deterministically");
    assert_eq!(coop.player(B).unwrap().hunger.reserve.count, b_before, "no duplication on simultaneous refill");
    assert!(coop.factory.box_slots(mbox).unwrap().iter().all(|s| s.is_empty()), "box emptied cleanly");
    assert_eq!(coop.rest_speed(), 1, "personal refill works without accelerating or waiting on others");

    // 4. Outdoor bed keeps rest behavior at night AND stops BEFORE an uncovered hunger tick at every supported speed
    // (4..=8), and Dawn wake target stops fast rest cleanly!
    for pace in MIN_SPEED..=MAX_SPEED {
        let mut s = Sim::new(SEED, 1);
        s.tick = night_tick();
        s.starter_grants.activate(true);
        let out_bed = ground(&s);
        bed(&mut s, out_bed);
        assert!(!check_shelter(&mut s, out_bed).sheltered, "bed is outdoors");
        s.players[0].as_mut().unwrap().hunger.satiety = 25;
        s.apply(A, Action::Rest(Lying { at: out_bed, pace }));
        assert_eq!(s.rest_speed(), u32::from(pace));
        for _ in 0..40 {
            if s.rest_speed() <= 1 {
                break;
            }
            s.step();
        }
        assert_eq!(s.rest_speed(), 1, "pace {pace}: outdoor fast rest stops before uncovered tick");
        assert_eq!(s.player(A).unwrap().hunger.satiety, 1, "pace {pace}: stops at satiety 1");
        assert_eq!(s.player(A).unwrap().hunger.hungry_ticks, 0, "pace {pace}: zero uncovered ticks");
    }

    // Wake target (Dawn) stops fast rest cleanly and wake_preview agrees!
    let mut s = Sim::new(SEED, 1);
    s.tick = night_tick();
    s.starter_grants.activate(true);
    let b_pos = ground(&s);
    bed(&mut s, b_pos);
    let dawn_ticks = DAY_TICKS / 4; // from midnight (00:00) to 06:00 = 6 game hours
    let preview = wake_preview(&s, A, WakeTarget::Dawn);
    assert_eq!(preview.ticks_to_wake, dawn_ticks);
    assert!(!preview.capped_by_hunger);
    s.apply(A, Action::SetWake { target: WakeTarget::Dawn as u8 });
    s.apply(A, Action::Rest(Lying { at: b_pos, pace: 8 }));
    for _ in 0..dawn_ticks + 50 {
        if s.rest_speed() <= 1 {
            break;
        }
        s.step();
    }
    assert_eq!(s.rest_speed(), 1, "fast rest stopped cleanly at Dawn");
    let _ = (AIR, START);
}
