//! Quarries in a whole core (`Sim`), on hand-built ground far from spawn, placed and set by actions
//! like a player does it.

use super::*;
use crate::action::Action;
use crate::block::{
    BEDROCK, BELT, COAL_ORE, DIRT, GENERATOR, GRASS, LAMP, LOG, OUTLET, PIPE, POLE, PUMP, QUARRY, STONE, STORAGE, WATER,
};
use crate::bytes::{ByteReader, ByteWriter};
use crate::sim::{PlayerId, Sim};

const P: PlayerId = PlayerId(0);
const O: IVec3 = IVec3::new(-4000, 0, 4000);
const EAST: u8 = 1;
const WEST: u8 = 3;
/// The quarry's cell: on the ground, whose top (grass) is at y 100.
const Q: IVec3 = IVec3::new(-4000, 101, 4000);

fn at(x: i32, y: i32, z: i32) -> IVec3 {
    O + IVec3::new(x, y, z)
}

fn fill(sim: &mut Sim, lo: IVec3, hi: IVec3, b: BlockId) {
    for y in lo.y..=hi.y {
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                sim.world.set_block_anywhere(IVec3::new(x, y, z), b);
            }
        }
    }
}

fn put(sim: &mut Sim, block: BlockId, pos: IVec3, facing: u8) {
    sim.apply(P, Action::Give { item: block.into(), count: 1 });
    sim.apply(P, Action::PlaceBlock { pos, slot: 0, facing, against: pos - IVec3::new(0, 1, 0) });
    assert_eq!(sim.world.block_anywhere_or_generate(pos), block);
}

fn run(sim: &mut Sim, seconds: u32) {
    for _ in 0..seconds * crate::TICK_RATE {
        sim.step();
    }
}

/// Stone up to y 99 under a layer of grass, air above; a quarry at `Q` facing east set to a 5 × 5 box
/// 8 deep (x 1..5, z -2..2, y 93..101), with a pole and a generator (with coal if `fuelled`) behind it.
fn quarry_on_flat_ground(fuelled: bool) -> Sim {
    let mut sim = Sim::new(1337, 2);
    fill(&mut sim, at(-12, 85, -8), at(30, 99, 8), STONE);
    fill(&mut sim, at(-12, 100, -8), at(30, 100, 8), GRASS);
    fill(&mut sim, at(-12, 101, -8), at(30, 110, 8), AIR);
    put(&mut sim, QUARRY, Q, EAST);
    sim.apply(P, Action::SetQuarry { pos: Q, width: 5, depth: 8, paused: false, mode: 0 });
    put(&mut sim, POLE, at(0, 101, -3), 0);
    put(&mut sim, GENERATOR, at(-1, 101, -3), 0);
    if fuelled {
        assert_eq!(sim.factory.insert(at(-1, 101, -3), COAL_ORE.into(), 64), 64);
    }
    sim
}

/// Belts leading west from the quarry into a box.
fn belt_to_box(sim: &mut Sim) -> IVec3 {
    for x in -3..=-1 {
        put(sim, BELT, at(x, 101, 0), WEST);
    }
    put(sim, STORAGE, at(-4, 101, 0), 0);
    at(-4, 101, 0)
}

fn dug_cells(sim: &mut Sim) -> Vec<IVec3> {
    let dug = sim.events.iter().filter_map(|e| match *e {
        SimEvent::QuarryDug { pos, .. } => Some(pos),
        _ => None,
    });
    let dug = dug.collect();
    sim.events.clear();
    dug
}

fn quarry(sim: &Sim) -> &Quarry {
    &sim.factory.quarries[0]
}

#[test]
fn the_box_lies_in_front_and_runs_back_and_forth() {
    let dig = DigBox::new(IVec3::new(0, 70, 0), EAST, 5, 8, QuarryMode::Shaft);
    assert_eq!((dig.width, dig.layers(), dig.cells()), (5, 9, 225));
    assert_eq!(dig.bounds(), (IVec3::new(1, 62, -2), IVec3::new(5, 70, 2)));
    let first: Vec<IVec3> = (0..7).map(|i| dig.cell(i)).collect();
    assert_eq!(first[0], IVec3::new(1, 70, -2), "nearest row first");
    assert_eq!(first[4], IVec3::new(1, 70, 2));
    assert_eq!(first[5], IVec3::new(2, 70, 2), "the next row comes back");
    assert_eq!(first[6], IVec3::new(2, 70, 1));
    assert_eq!(dig.cell(25), IVec3::new(1, 69, -2), "then the next layer down");
    assert_eq!(
        DigBox::new(IVec3::new(0, 70, 0), 0, 7, 200, QuarryMode::Shaft).bottom,
        1,
        "never below bedrock's floor"
    );
    assert_eq!(DigBox::new(IVec3::new(0, 70, 0), 0, 7, 0, QuarryMode::Shaft).layers(), 1, "0 deep: its own level");
}

#[test]
fn any_odd_width_and_any_depth_down_to_bedrock() {
    assert!((MIN_WIDTH..=MAX_WIDTH).step_by(2).all(valid_width));
    assert!(!valid_width(4) && !valid_width(MIN_WIDTH - 2) && !valid_width(MAX_WIDTH + 2));
    assert_eq!(max_depth(101), 100, "down to the layer above bedrock");
    let mut sim = quarry_on_flat_ground(true);
    for (width, depth, layers) in [(9, 3, 4), (13, 1, 2), (15, 37, 38)] {
        sim.apply(P, Action::SetQuarry { pos: Q, width, depth, paused: false, mode: 0 });
        let dig = quarry(&sim).dig_box();
        assert_eq!((dig.width, dig.layers(), dig.bottom), (i32::from(width), layers, 101 - i32::from(depth)));
    }
    // An even width is refused; a depth past bedrock stops at it.
    sim.apply(P, Action::SetQuarry { pos: Q, width: 8, depth: 2, paused: false, mode: 0 });
    assert_eq!(quarry(&sim).width, 15);
    sim.apply(P, Action::SetQuarry { pos: Q, width: 7, depth: 250, paused: false, mode: 0 });
    assert_eq!((quarry(&sim).depth, quarry(&sim).dig_box().bottom), (100, 1));
}

#[test]
fn saves_before_96_keep_their_quarry_boxes() {
    // The old layout: width and depth indices into [5, 7, 9, 11] and [8 deep, 16 deep, to sea level, to bedrock].
    let old = |pos: IVec3, width: u8, depth: u8, next: u32| {
        let mut q = Quarry::new(pos, EAST);
        (q.width, q.depth, q.next) = (width, depth, next);
        let mut w = ByteWriter::default();
        q.write_state(&mut w);
        let mut r = ByteReader::new(&w.bytes);
        r.version = 95;
        Quarry::read_state(&mut r).expect("an old quarry reads")
    };
    let pos = IVec3::new(0, 101, 0);
    for (wi, di, width, bottom) in [(0, 0, 5, 93), (1, 1, 7, 85), (2, 2, 9, 63), (3, 3, 11, 1)] {
        let q = old(pos, wi, di, 40);
        let dig = q.dig_box();
        assert_eq!((dig.width, dig.top, dig.bottom, q.next), (width, 101, bottom, 40), "indices {wi}, {di}");
    }
    // "To sea level" from below the sea dug nothing: it stays finished.
    let low = old(IVec3::new(0, 50, 0), 1, 2, 0);
    assert_eq!(low.next, low.dig_box().cells());
    let mut r = ByteReader::new(&[]);
    r.version = 95;
    assert!(Quarry::read_state(&mut r).is_none());
}

#[test]
fn a_quarry_digs_its_box_in_order_onto_a_belt() {
    let mut sim = quarry_on_flat_ground(true);
    let store = belt_to_box(&mut sim);
    run(&mut sim, 30);
    let mut dug = dug_cells(&mut sim);
    let done = dug.len();
    assert!((56..=62).contains(&done), "about 2 blocks a second: {done}");

    // A save made mid-dig carries on identically.
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut again = Sim::new(1337, 2);
    again.read_state(&mut ByteReader::new(&w.bytes)).expect("reads back");
    for _ in 0..80 * crate::TICK_RATE {
        sim.step();
        again.step();
    }
    assert_eq!(sim.state_hash(), again.state_hash());
    dug.extend(dug_cells(&mut sim));

    // Every ground cell of the box, in the box's order (its top layer is air), and nothing else.
    let dig = quarry(&sim).dig_box();
    let want: Vec<IVec3> = (0..dig.cells()).map(|i| dig.cell(i)).filter(|c| c.y <= 100).collect();
    assert_eq!(want.len(), 200);
    assert_eq!(dug, want);
    assert_eq!(quarry(&sim).status, QuarryStatus::Done);
    assert_eq!(quarry(&sim).dug, 200);
    assert_eq!(sim.world.block_anywhere_or_generate(at(3, 92, 0)), STONE, "it stops at its depth");
    assert_eq!(sim.world.block_anywhere_or_generate(at(6, 100, 0)), GRASS, "and at its sides");

    let slots = sim.factory.box_slots(store).unwrap();
    let count = |item: BlockId| slots.iter().filter(|s| s.item == item.into()).map(|s| s.count).sum::<u32>();
    assert_eq!((count(DIRT), count(STONE)), (25, 175), "the grass came as dirt");
}

#[test]
fn it_skips_ore_bedrock_and_what_is_not_ground() {
    let mut sim = quarry_on_flat_ground(true);
    let keep = [(at(1, 100, -2), LOG), (at(2, 99, 0), LAMP), (at(3, 97, 1), COAL_ORE), (at(4, 95, 2), BEDROCK)];
    for (p, b) in keep {
        sim.world.set_block_anywhere(p, b);
    }
    put(&mut sim, STORAGE, at(0, 101, 1), 0);
    run(&mut sim, 110);
    assert_eq!(quarry(&sim).status, QuarryStatus::Done);
    assert_eq!(quarry(&sim).dug, 196);
    for (p, b) in keep {
        assert_eq!(sim.world.block_anywhere_or_generate(p), b);
    }
}

#[test]
fn a_pit_dug_in_a_meadow_stays_soil_long_after() {
    // Grass over four layers of dirt; the quarry takes the grass and one dirt layer, baring a dirt floor and walls.
    let mut sim = quarry_on_flat_ground(true);
    fill(&mut sim, at(-12, 96, -8), at(30, 99, 8), DIRT);
    sim.apply(P, Action::SetQuarry { pos: Q, width: 5, depth: 2, paused: false, mode: 0 });
    belt_to_box(&mut sim);
    run(&mut sim, 60);
    assert_eq!(quarry(&sim).status, QuarryStatus::Done);
    let wall = at(6, 99, 0);
    assert_ne!(sim.world.bare_anywhere(wall), 0, "the pit's wall is disturbed soil");
    assert!(sim.timers.pending(wall, crate::sim::TimerKind::GrassGrow), "it can green, in time");
    run(&mut sim, 600);
    let floor = (1..=5).flat_map(|x| (-2..=2).map(move |z| at(x, 98, z)));
    let walls = (1..=5).flat_map(|x| [at(x, 99, -3), at(x, 99, 3)]).chain((-2..=2).map(|z| at(6, 99, z)));
    let green = floor.chain(walls).filter(|&p| sim.world.block_anywhere_or_generate(p) == GRASS).count();
    assert_eq!(green, 0, "ten minutes after digging, the floor and walls are still soil");
}

#[test]
fn it_waits_while_paused_full_or_unpowered_then_carries_on() {
    let mut sim = quarry_on_flat_ground(false);
    run(&mut sim, 3);
    assert_eq!((quarry(&sim).status, quarry(&sim).dug), (QuarryStatus::NoPower, 0));
    assert_eq!(sim.factory.insert(at(-1, 101, -3), COAL_ORE.into(), 64), 64);
    run(&mut sim, 3);
    assert!(quarry(&sim).dug >= 5, "powered, it digs");

    sim.apply(P, Action::SetQuarry { pos: Q, width: 5, depth: 8, paused: true, mode: 0 });
    let dug = quarry(&sim).dug;
    run(&mut sim, 3);
    assert_eq!((quarry(&sim).status, quarry(&sim).dug), (QuarryStatus::Paused, dug));
    sim.apply(P, Action::SetQuarry { pos: Q, width: 5, depth: 8, paused: false, mode: 0 });

    // Four full stacks of something else leave no room for what it digs.
    for (i, item) in [LOG, LAMP, BEDROCK, COAL_ORE].into_iter().enumerate() {
        sim.factory.quarries[0].out.slots[i] = Stack { item: item.into(), count: 64 };
    }
    let dug = quarry(&sim).dug;
    run(&mut sim, 3);
    assert_eq!((quarry(&sim).status, quarry(&sim).dug), (QuarryStatus::OutputFull, dug));
    sim.apply(P, Action::TakeContents { pos: Q });
    run(&mut sim, 3);
    assert!(quarry(&sim).dug > dug, "emptied, it carries on");
}

#[test]
fn a_pit_that_breaks_into_a_pond_floods_until_a_pump_drains_it() {
    let mut sim = quarry_on_flat_ground(true);
    // A pond whose near edge is the box's far row (x 5), and a canyon to pour it into.
    let pond = (at(5, 98, -2), at(8, 100, 2));
    fill(&mut sim, pond.0, pond.1, WATER);
    fill(&mut sim, at(16, 86, -8), at(30, 100, 8), AIR);
    put(&mut sim, STORAGE, at(0, 101, 1), 0);
    run(&mut sim, 20);
    assert_eq!(quarry(&sim).status, QuarryStatus::Flooded);
    let dug = quarry(&sim).dug;
    assert!((15..=20).contains(&dug), "it stopped in the top layer: {dug}");
    run(&mut sim, 10);
    assert_eq!(quarry(&sim).dug, dug, "and waits");

    // A pump in the pond's far bottom corner, piped up and east to an outlet over the canyon.
    put(&mut sim, PUMP, at(8, 98, 2), 0);
    for y in 99..=101 {
        put(&mut sim, PIPE, at(8, y, 2), 0);
    }
    for x in 9..=15 {
        put(&mut sim, PIPE, at(x, 101, 2), 0);
    }
    put(&mut sim, OUTLET, at(16, 101, 2), EAST);
    put(&mut sim, POLE, at(7, 101, 3), 0);
    run(&mut sim, 60);
    let wet = |sim: &mut Sim| {
        let (lo, hi) = (at(1, 93, -2), at(8, 101, 2));
        let cells = (lo.y..=hi.y).flat_map(|y| (lo.z..=hi.z).flat_map(move |z| (lo.x..=hi.x).map(move |x| (x, y, z))));
        cells.filter(|&(x, y, z)| LIQUID[sim.world.block_anywhere_or_generate(IVec3::new(x, y, z)) as usize]).count()
    };
    assert_eq!(wet(&mut sim), 0, "the pond and the pit are dry");
    assert!(quarry(&sim).dug > dug + 20, "digging again: {}", quarry(&sim).dug);
}

#[test]
fn quarries_dig_two_four_and_six_blocks_a_second_for_more_power() {
    for (tier, blocks, kw) in [(0, 60, 10), (1, 120, 20), (2, 180, 30)] {
        let mut sim = quarry_on_flat_ground(true);
        (0..tier).for_each(|_| assert!(sim.factory.upgrade(Q)));
        run(&mut sim, 30);
        let q = quarry(&sim);
        assert!(q.dug.abs_diff(blocks) <= 3, "Mk{} dug {} in 30 s", tier + 1, q.dug);
        assert_eq!(sim.factory.power.demand[0], kw, "Mk{}", tier + 1);
    }
}

#[test]
fn quarry_structure_reaches_the_full_set_depth() {
    use crate::factory::render::INSTANCE_FLOATS;
    use crate::factory::Machine;
    for depth in [4u8, 12, 24] {
        let mut q = Quarry::new(IVec3::new(0, 40, 0), 0);
        q.set(7, depth, false, QuarryMode::Shaft);
        let mut out = Vec::new();
        q.model(&mut out, Vec3::ZERO, 0.0);
        let lowest = out
            .chunks_exact(INSTANCE_FLOATS)
            .map(|r| f64::from(r[1]) - f64::from(r[5]) * 0.5)
            .fold(f64::INFINITY, f64::min);
        let want_bottom = f64::from(q.dig_box().bottom) - (f64::from(q.pos.y) + 0.5);
        assert!(
            (lowest - want_bottom).abs() <= 0.15,
            "depth {depth}: structure bottom {lowest:.2} should reach pit bottom {want_bottom:.2}"
        );
    }
}

#[test]
fn terraced_mode_carves_concentric_open_pit_benches_down_to_a_3x3_floor() {
    let dig = DigBox::new(IVec3::new(0, 70, 0), EAST, 9, 8, QuarryMode::Terraced);
    let count_layer = |layer: u32| {
        (0..dig.width).flat_map(|r| (0..dig.width).map(move |c| (r, c))).filter(|&(r, c)| dig.digs(layer, r, c)).count()
    };
    assert_eq!(count_layer(0), 81, "top bench is full 9×9");
    assert_eq!(count_layer(1), 81, "2-block tall bench keeps 9×9");
    assert_eq!(count_layer(2), 49, "second bench steps inward to 7×7");
    assert_eq!(count_layer(4), 25, "third bench steps inward to 5×5");
    assert_eq!(count_layer(6), 9, "fourth bench steps inward to 3×3");
    assert_eq!(count_layer(8), 9, "never narrows below a 3×3 pit floor");
}

#[test]
fn ramp_mode_leaves_a_continuous_walkable_spiral_haul_road_and_excavates_the_pit() {
    let dig = DigBox::new(IVec3::new(0, 70, 0), EAST, 7, 10, QuarryMode::Ramp);
    // Entry corner (0, 0) stays at surface (not dug at layer 0); two steps along the rim drops 1 layer.
    assert!(!dig.digs(0, 0, 0), "ramp entry stays solid at surface");
    assert!(dig.digs(0, 0, 2) && !dig.digs(1, 0, 2), "two steps along rim drops 1 block");
    // Interior 5×5 is excavated all the way down to the bottom layer.
    for r in 1..6 {
        for c in 1..6 {
            assert!(dig.digs(10, r, c), "interior ({r}, {c}) is excavated to the bottom floor");
        }
    }
    // Deep pit (depth > first loop drop): steps cleanly into ring 1 with a 1-block drop from ring 0's end.
    let deep = DigBox::new(IVec3::new(0, 70, 0), EAST, 9, 24, QuarryMode::Ramp);
    let end_r0 = deep.ramp_depth(1, 0).unwrap();
    let start_r1 = deep.ramp_depth(1, 1).unwrap();
    assert_eq!(start_r1, end_r0 + 1, "ring 1 continues smoothly 1 block below ring 0's end");
}

#[test]
fn hillside_mode_strips_hills_above_the_quarry_with_stepped_highwall_benches() {
    let mut sim = quarry_on_flat_ground(true);
    let store = belt_to_box(&mut sim);
    // Build a 5-block tall hill directly in front of the quarry (y 101..105).
    fill(&mut sim, at(1, 101, -2), at(5, 105, 2), STONE);
    sim.apply(P, Action::SetQuarry { pos: Q, width: 5, depth: 5, paused: false, mode: QuarryMode::Hillside as u8 });
    assert_eq!(quarry(&sim).dig_box().top, 106);
    assert_eq!(quarry(&sim).dig_box().bottom, 101);
    run(&mut sim, 90);
    assert_eq!(quarry(&sim).status, QuarryStatus::Done);
    // Near floor at y 101 is cleared flat; the far highwall at x = 5 preserves a stepped bench at the base!
    assert_eq!(sim.world.block_anywhere_or_generate(at(1, 101, 0)), AIR, "front quarry floor is level");
    assert_eq!(sim.world.block_anywhere_or_generate(at(5, 105, 0)), AIR, "crest is stripped back");
    assert_eq!(sim.world.block_anywhere_or_generate(at(5, 101, 0)), STONE, "highwall bench stays at base");
    assert!(sim.factory.box_slots(store).unwrap().iter().map(|s| s.count).sum::<u32>() >= 90);
}

#[test]
fn quarry_mode_roundtrips_through_save_and_old_saves_default_to_shaft() {
    let mut q = Quarry::new(IVec3::new(10, 80, 10), EAST);
    q.set(9, 12, false, QuarryMode::Ramp);
    let mut w = ByteWriter::default();
    q.write_state(&mut w);

    let loaded = Quarry::read_state(&mut ByteReader::new(&w.bytes)).expect("current save reads");
    assert_eq!(loaded.mode, QuarryMode::Ramp);

    let mut old_r = ByteReader::new(&w.bytes);
    old_r.version = 124;
    let legacy = Quarry::read_state(&mut old_r).expect("pre-125 save reads");
    assert_eq!(legacy.mode, QuarryMode::Shaft);
}
