//! Block timers: leaf decay and grass spreading, on bare cores (no loaded chunks), compared by hash.

use super::*;
use crate::action::Action;
use crate::block::{LEAVES, LOG, STONE};
use crate::sim::tests::SEED;
use crate::sim::PlayerId;

const A: PlayerId = PlayerId(0);
/// High enough to be open sky everywhere near the origin.
const SKY: i32 = 230;

fn run(sim: &mut Sim, seconds: u32) -> usize {
    let mut decayed = 0;
    for _ in 0..seconds * TICK_RATE {
        sim.step();
        decayed += sim.events.iter().filter(|e| matches!(e, SimEvent::LeafDecayed { .. })).count();
        sim.events.clear();
    }
    decayed
}

fn at(x: i32, y: i32, z: i32) -> IVec3 {
    IVec3::new(x, y, z)
}

fn place(sim: &mut Sim, pos: IVec3, block: BlockId) {
    sim.apply(A, Action::Give { item: block.into(), count: 1 });
    let slot = sim.player(A).unwrap().inventory.slots.iter().position(|s| s.item == block.into()).unwrap();
    sim.apply(A, Action::PlaceBlock { pos, slot: slot as u8, facing: 0, against: pos - at(0, 1, 0) });
    assert_eq!(sim.block(pos), block, "placed");
}

/// A generated tree near the origin: its log positions (trunk and limbs, joined edge or corner), bottom first. Its wood
/// is turned into the oak's LOG, as an old world's trees are, so it mines block by block.
fn tree(sim: &mut Sim) -> Vec<IVec3> {
    for z in -48..48 {
        for x in -48..48 {
            let h = sim.world.generator().height_at(x, z);
            let Some(y) = (h - 3..h + 4)
                .find(|&y| crate::block::is_log(sim.block(at(x, y, z))) && sim.block(at(x, y - 1, z)) == DIRT)
            else {
                continue;
            };
            let mut logs = vec![at(x, y, z)];
            let mut i = 0;
            while i < logs.len() {
                let p = logs[i];
                for n in cube(p, 1) {
                    if crate::block::is_log(sim.block(n)) && !logs.contains(&n) {
                        logs.push(n);
                    }
                }
                i += 1;
            }
            logs.sort_by_key(|p| p.y);
            for &p in &logs {
                sim.world.set_block_anywhere_later(p, LOG);
            }
            return logs;
        }
    }
    panic!("no tree near the origin");
}

fn leaves_near(sim: &mut Sim, top: IVec3) -> Vec<IVec3> {
    cube(top, 3).filter(|&p| crate::block::is_leaves(sim.block(p))).collect()
}

#[test]
fn a_felled_tree_loses_its_leaves_within_a_minute_on_every_core() {
    let (mut a, mut b) = (Sim::new(SEED, 2), Sim::new(SEED, 2));
    let logs = tree(&mut a);
    tree(&mut b);
    let top = *logs.last().unwrap();
    let before = leaves_near(&mut a, top).len();
    assert!(before > 15, "{before} leaves");
    for sim in [&mut a, &mut b] {
        for &p in &logs {
            sim.queue(0, A, Action::BreakBlock { pos: p });
        }
    }
    let decayed = run(&mut a, 60);
    run(&mut b, 60);
    assert_eq!(a.state_hash(), b.state_hash());
    // Whatever is left belongs to a neighbouring tree.
    let left = leaves_near(&mut a, top);
    assert!(left.iter().all(|&p| a.leaf_supported(p)), "{} unsupported leaves left", left.len());
    assert!(decayed + left.len() >= before && decayed > 15, "{decayed} decayed of {before}");
    assert_eq!(a.timers.list.iter().filter(|t| t.kind == TimerKind::LeafDecay).count(), 0);
}

#[test]
fn leaves_held_by_another_log_stay() {
    let mut sim = Sim::new(SEED, 2);
    // Logs at x = 0 and x = 3, leaves bridging them, and a leaf only the first log holds.
    for (x, b) in [(0, LOG), (1, LEAVES), (2, LEAVES), (3, LOG), (-1, LEAVES)] {
        sim.world.set_block_anywhere(at(x, SKY, 0), b);
    }
    sim.apply(A, Action::BreakBlock { pos: at(0, SKY, 0) });
    assert!(sim.timers.pending(at(-1, SKY, 0), TimerKind::LeafDecay));
    assert!(!sim.timers.pending(at(1, SKY, 0), TimerKind::LeafDecay));
    assert_eq!(run(&mut sim, 60), 1);
    assert_eq!(sim.block(at(-1, SKY, 0)), AIR);
    assert_eq!((sim.block(at(1, SKY, 0)), sim.block(at(2, SKY, 0))), (LEAVES, LEAVES));

    // A log appearing (e.g. a neighbouring tree growing) before a leaf's timer fires saves it.
    for (x, b) in [(10, LOG), (11, LEAVES)] {
        sim.world.set_block_anywhere(at(x, SKY, 0), b);
    }
    sim.apply(A, Action::BreakBlock { pos: at(10, SKY, 0) });
    sim.world.set_block_anywhere(at(12, SKY, 0), LOG);
    run(&mut sim, 60);
    assert_eq!(sim.block(at(11, SKY, 0)), LEAVES);
}

#[test]
fn a_save_mid_decay_resumes() {
    let mut a = Sim::new(SEED, 2);
    for &p in &tree(&mut a) {
        a.queue(0, A, Action::BreakBlock { pos: p });
    }
    run(&mut a, 2);
    assert!(a.timers.len() > 5, "decay under way");
    let mut w = ByteWriter::default();
    a.write_state(&mut w);
    let mut b = Sim::new(SEED, 2);
    b.read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    assert_eq!(a.state_hash(), b.state_hash());
    for t in 0..60 * TICK_RATE {
        a.step();
        b.step();
        assert_eq!(a.state_hash(), b.state_hash(), "tick {t}");
    }
    assert_eq!(b.timers.len(), a.timers.len());
}

/// A two-layer platform in the sky: dirt under grass, `r` blocks around the origin.
fn meadow(sim: &mut Sim, r: i32) {
    for z in -r..=r {
        for x in -r..=r {
            sim.world.set_block_anywhere(at(x, SKY - 1, z), DIRT);
            sim.world.set_block_anywhere(at(x, SKY, z), GRASS);
        }
    }
}

#[test]
fn dug_dirt_stays_bare_for_long_then_greens_from_the_edge_on_every_core() {
    let (mut a, mut b) = (Sim::new(SEED, 2), Sim::new(SEED, 2));
    for sim in [&mut a, &mut b] {
        meadow(sim, 3);
        // Dig the grass off a 3 × 3 patch, baring (disturbing) the dirt below.
        for z in -1..=1 {
            for x in -1..=1 {
                sim.apply(A, Action::BreakBlock { pos: at(x, SKY, z) });
            }
        }
    }
    let (edge, middle) = (at(1, SKY - 1, 0), at(0, SKY - 1, 0));
    assert_eq!(a.world.bare_anywhere(edge), 1 << 2, "the dug top is disturbed soil");
    assert!(a.timers.pending(edge, TimerKind::GrassGrow));
    run(&mut a, 600);
    run(&mut b, 600);
    assert_eq!(a.state_hash(), b.state_hash());
    let patch = || (-1..=1).flat_map(|z| (-1..=1).map(move |x| at(x, SKY - 1, z)));
    assert!(patch().all(|p| a.block(p) == DIRT), "ten minutes after digging, the soil is still bare");
    // Then the edge greens first.
    let mut seconds = 600;
    while patch().all(|p| a.block(p) == DIRT) {
        assert!(seconds < 4 * 3600, "an edge cell greens within four hours");
        run(&mut a, 60);
        seconds += 60;
    }
    assert!(f64::from(seconds) > QUICKEST_DISTURBED, "{seconds} s");
    assert_eq!(a.block(middle), DIRT, "the middle waits for an edge cell to green");
}

/// The shortest wait of grass on disturbed soil, in seconds: spring halves it (a world starts in spring) and the
/// heaviest rain halves it again (`weather::growth_due`).
const QUICKEST_DISTURBED: f64 = DISTURBED_GRASS_MIN / 4.0;

#[test]
fn placed_dirt_is_disturbed_and_waits() {
    let mut sim = Sim::new(SEED, 2);
    meadow(&mut sim, 2);
    sim.apply(A, Action::BreakBlock { pos: at(0, SKY, 0) });
    place(&mut sim, at(0, SKY, 0), DIRT);
    assert_eq!(sim.world.bare_anywhere(at(0, SKY, 0)), 1 << 2, "its open top is bare");
    assert_eq!(sim.world.bare_anywhere(at(0, SKY - 1, 0)), 0, "covered again below");
    let timer = sim.timers.list.iter().find(|t| t.pos == at(0, SKY, 0) && t.kind == TimerKind::GrassGrow);
    let wait = timer.expect("it can green").due - sim.tick;
    assert!(wait as f64 >= QUICKEST_DISTURBED * f64::from(TICK_RATE), "{wait} ticks");
}

#[test]
fn natural_dirt_beside_grass_greens_quickly_edge_inwards_on_every_core() {
    let (mut a, mut b) = (Sim::new(SEED, 2), Sim::new(SEED, 2));
    for sim in [&mut a, &mut b] {
        meadow(sim, 5);
        // A 5 × 5 patch of soil the world left bare (no edit touched it), seeded the way the grass sweep does.
        for z in -2..=2 {
            for x in -2..=2 {
                sim.world.set_block_anywhere(at(x, SKY, z), AIR);
            }
        }
        for z in -2..=2 {
            for x in -2..=2 {
                sim.apply(A, Action::GrowGrass { pos: at(x, SKY - 1, z) });
            }
        }
    }
    let ring = |x: i32, z: i32| 2 - x.abs().max(z.abs()); // 0 = the patch's edge, 2 = its middle
    assert!(a.timers.pending(at(2, SKY - 1, 0), TimerKind::GrassGrow));
    assert_eq!(a.world.bare_anywhere(at(2, SKY - 1, 0)), 0, "natural soil");
    assert!(!a.grass_can_grow(at(1, SKY - 1, 0)), "only the edge touches grass");
    let mut greened = [[0u32; 5]; 5];
    for s in 1..=600 {
        run(&mut a, 1);
        run(&mut b, 1);
        for z in -2..=2 {
            for x in -2..=2 {
                let cell = &mut greened[(z + 2) as usize][(x + 2) as usize];
                if *cell == 0 && a.block(at(x, SKY - 1, z)) == GRASS {
                    *cell = s;
                }
            }
        }
    }
    assert_eq!(a.state_hash(), b.state_hash());
    let when = |x: i32, z: i32| greened[(z + 2) as usize][(x + 2) as usize];
    assert!(greened.iter().flatten().all(|&s| s > 0 && s <= 300), "all green within five minutes: {greened:?}");
    // Edge inwards: a cell inside the patch greens only once a cell next to it has.
    for (x, z) in (-1..=1).flat_map(|z| (-1..=1).map(move |x| (x, z))) {
        let first_neighbour = RING.iter().map(|&(dx, dz)| when(x + dx, z + dz)).min().unwrap();
        assert!(when(x, z) >= first_neighbour, "{x}, {z}: {greened:?}");
    }
    let edge_first = (-2..=2).flat_map(|z| (-2..=2).map(move |x| (x, z))).filter(|&(x, z)| ring(x, z) == 0);
    assert!(edge_first.map(|(x, z)| when(x, z)).min() < Some(when(0, 0)), "{greened:?}");
}

#[test]
fn covered_grass_turns_to_dirt_and_grows_back_slowly_when_uncovered() {
    let mut sim = Sim::new(SEED, 2);
    meadow(&mut sim, 2);
    place(&mut sim, at(0, SKY + 1, 0), STONE);
    assert!(sim.timers.pending(at(0, SKY, 0), TimerKind::GrassDie));
    run(&mut sim, 180);
    assert_eq!(sim.block(at(0, SKY, 0)), DIRT);
    sim.apply(A, Action::BreakBlock { pos: at(0, SKY + 1, 0) });
    assert!(sim.timers.pending(at(0, SKY, 0), TimerKind::GrassGrow));
    run(&mut sim, 300);
    assert_eq!(sim.block(at(0, SKY, 0)), DIRT, "uncovered soil is disturbed: grass takes days, not minutes");
}

/// A 7 × 7 sod on a stone slab in the sky: stone, dirt, grass. The dirt's rim faces open air.
fn sod(sim: &mut Sim) {
    for z in -3..=3 {
        for x in -3..=3 {
            sim.world.set_block_anywhere(at(x, SKY - 2, z), STONE);
            sim.world.set_block_anywhere(at(x, SKY - 1, z), DIRT);
            sim.world.set_block_anywhere(at(x, SKY, z), GRASS);
        }
    }
}

#[test]
fn bare_sides_green_from_one_seed_and_buried_dirt_stays_dirt() {
    let mut sim = Sim::new(SEED, 2);
    sod(&mut sim);
    assert!(can_green(&mut |q| sim.world.block_anywhere_or_generate(q), at(3, SKY - 1, 0)), "a rim face is open");
    assert!(!sim.grass_can_grow(at(0, SKY - 1, 0)), "the middle is buried");
    // No edit touched the rim, so nothing grows until the sweep's action seeds it.
    run(&mut sim, 60);
    assert_eq!(sim.block(at(3, SKY - 1, 0)), DIRT);
    sim.apply(A, Action::GrowGrass { pos: at(3, SKY - 1, 0) });
    sim.apply(A, Action::GrowGrass { pos: at(0, SKY - 1, 0) });
    assert!(!sim.timers.pending(at(0, SKY - 1, 0), TimerKind::GrassGrow), "the core checks again");
    run(&mut sim, 600);
    let rim = (-3..=3).flat_map(|i| [at(i, SKY - 1, -3), at(i, SKY - 1, 3), at(-3, SKY - 1, i), at(3, SKY - 1, i)]);
    assert!(rim.into_iter().all(|p| sim.block(p) == GRASS), "the whole rim greened from one seed");
    assert!((-2..=2).all(|i| sim.block(at(i, SKY - 1, 0)) == DIRT), "buried dirt stays dirt");
}

#[test]
fn grass_lives_while_any_face_is_open() {
    let mut sim = Sim::new(SEED, 2);
    sod(&mut sim);
    let edge = at(3, SKY, 0);
    place(&mut sim, edge + at(0, 1, 0), STONE);
    run(&mut sim, 120);
    assert_eq!(sim.block(edge), GRASS, "its top is covered, its outer side is open");
    // Nothing to stand a placed block on out there: set the stone as a world edit would.
    sim.world.set_block_anywhere(edge + at(1, 0, 0), STONE);
    sim.block_changed(edge + at(1, 0, 0), AIR);
    assert!(sim.timers.pending(edge, TimerKind::GrassDie));
    run(&mut sim, 180);
    assert_eq!(sim.block(edge), DIRT, "every face covered");
}

#[test]
fn timers_are_capped_and_ordered() {
    let mut timers = BlockTimers::default();
    for i in 0..MAX_TIMERS as i32 + 10 {
        timers.schedule(Timer { due: (i % 7) as u64, pos: at(i, 0, 0), kind: TimerKind::GrassGrow });
    }
    assert_eq!(timers.len(), MAX_TIMERS);
    timers.schedule(Timer { due: 0, pos: at(0, 0, 0), kind: TimerKind::GrassGrow });
    assert_eq!(timers.len(), MAX_TIMERS, "no duplicates");
    assert!(timers.list.windows(2).all(|w| (w[0].due, w[0].pos.x) < (w[1].due, w[1].pos.x)));
}
