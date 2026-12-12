//! Fishing Platforms in a whole core: where they may stand, the hauls they land, the floor they keep, and that power is
//! drawn only while a haul is under way.

use crate::action::Action;
use crate::block::{AIR, COAL_ORE, FISHING_PLATFORM, GENERATOR, MACHINE_PART, POLE, STONE, WATER};
use crate::bytes::{ByteReader, ByteWriter};
use crate::fish::haul::{floor_kg, HAUL_TICKS};
use crate::fish::rod::{catch_of, CAUGHT};
use crate::fish::Ground;
use crate::item::FISHING_PLATFORM_ITEM;
use crate::math::IVec3;
use crate::sim::{PlayerId, Sim};

use super::{Extra, PLATFORM_KW, REST_TICKS};

const UP: IVec3 = IVec3::new(0, 1, 0);

/// A core with a spot over a fishing ground near spawn: the cell above the water, and the ground.
fn sea() -> (Sim, IVec3, Ground) {
    let mut sim = Sim::new(1337, 1);
    let found = (-4..=4).flat_map(|z| (-4..=4).map(move |x| (x, z))).find_map(|id| {
        let ground = sim.fish.ground(sim.world.generator(), id)?;
        let &(x, z) = ground.hot.first()?;
        let mut pos = IVec3::new(x, 80, z);
        while pos.y > 40 && sim.world.block_anywhere_or_generate(pos - UP) == AIR {
            pos.y -= 1;
        }
        let deck = |dx, dz| IVec3::new(pos.x + dx, pos.y - 1, pos.z - dz);
        let open = [deck(0, 0), deck(1, 0), deck(0, 1), deck(1, 1)]
            .into_iter()
            .all(|c| sim.world.block_anywhere_or_generate(c) == WATER);
        let owner = sim.fish.ground_at(sim.world.generator(), x, z)?;
        (open && owner.id == id).then(|| (pos, (*ground).clone()))
    });
    let (pos, ground) = found.expect("open sea over a ground near spawn");
    (sim, pos, ground)
}

/// Builds a platform at `pos` the way a player does, the deck running away from them to -z; whether it stood.
fn build(sim: &mut Sim, pos: IVec3) -> bool {
    let me = PlayerId(0);
    sim.apply(me, Action::Give { item: FISHING_PLATFORM_ITEM, count: 1 });
    let slots = &sim.player(me).expect("player 0").inventory.slots;
    let slot = slots.iter().position(|s| s.item == FISHING_PLATFORM_ITEM).expect("a platform in hand") as u8;
    let north = crate::factory::DIRS.iter().position(|d| *d == IVec3::new(0, 0, -1)).expect("north") as u8;
    sim.apply(me, Action::PlaceBlock { pos, slot, facing: north, against: pos - UP });
    sim.world.block_anywhere_or_generate(pos) == FISHING_PLATFORM
}

/// A coal generator and a pole beside the platform at `pos`.
fn wire(sim: &mut Sim, pos: IVec3) {
    let (pole, gen) = (pos + IVec3::new(-2, 0, 0), pos + IVec3::new(-4, 0, 0));
    sim.factory.place(&mut sim.world, POLE, pole, 0, pole - UP, 0);
    sim.factory.place(&mut sim.world, GENERATOR, gen, 0, gen - UP, 0);
    sim.factory.insert(gen, COAL_ORE.into(), 64);
}

/// Whether a haul is under way, and how many fish lie in its output.
fn net(sim: &Sim, pos: IVec3) -> (bool, u32) {
    let p = sim.factory.processor_at(pos, FISHING_PLATFORM);
    let Extra::Net(n) = &p.extra else { panic!("no net") };
    (n.hauling, CAUGHT.iter().map(|&i| p.out.count(i)).sum())
}

fn run(sim: &mut Sim, ticks: u64) {
    for _ in 0..ticks {
        sim.step();
    }
}

#[test]
fn a_platform_stands_only_on_the_sea_over_a_ground() {
    let (mut sim, pos, _) = sea();
    // One block of stone in the water under its deck, and it can't stand.
    let stone = pos - UP + IVec3::new(1, 0, 0);
    sim.world.set_block_anywhere(stone, STONE);
    assert!(!build(&mut sim, pos), "not on a rock");
    sim.world.set_block_anywhere(stone, WATER);
    assert!(build(&mut sim, pos));
    assert_eq!(sim.world.block_anywhere_or_generate(pos + IVec3::new(1, 1, -1)), MACHINE_PART);

    // Water where no fish live: a pool dug into dry land.
    let gen = sim.world.generator();
    let (x, z) = (0..200).map(|x| (x * 16, 0)).find(|&(x, z)| sim.fish.ground_at(gen, x, z).is_none()).unwrap();
    let pool = IVec3::new(x, 100, z);
    for (dx, dz) in [(0, 0), (1, 0), (0, -1), (1, -1)] {
        sim.world.set_block_anywhere(pool + IVec3::new(dx, 0, dz), WATER);
    }
    assert!(!build(&mut sim, pool + UP), "no fish there");
}

#[test]
fn a_platform_lands_whole_fish_and_draws_power_only_while_it_hauls() {
    let (mut sim, pos, ground) = sea();
    let (fish, kg) = catch_of(&ground);
    assert!(build(&mut sim, pos));
    run(&mut sim, 30);
    assert_eq!(net(&sim, pos), (true, 0), "the net goes down, and waits there without power");
    assert_eq!(sim.factory.platform_at(pos).map(|p| p.1), Some("No power"));

    wire(&mut sim, pos);
    let mut drew = [false; 2];
    let mut watch = |sim: &mut Sim, ticks: u64| {
        for _ in 0..ticks {
            let hauling = net(sim, pos).0;
            sim.step();
            let grid = sim.factory.power.demand.iter().sum::<u32>();
            assert_eq!(grid, if hauling { PLATFORM_KW } else { 0 }, "hauling {hauling}");
            drew[usize::from(hauling)] = true;
        }
    };
    watch(&mut sim, 3 * HAUL_TICKS + 60);
    let caught = net(&sim, pos).1;
    assert!(caught > 0, "three hauls land fish");
    assert_eq!(sim.factory.processor_at(pos, FISHING_PLATFORM).out.count(fish), caught);
    assert_eq!(sim.fish.stock_kg(&ground, 0), ground.k_kg - u64::from(caught * kg), "they came from its ground");

    // Fished down to half: it stops at the floor, lets the fish regrow and draws nothing.
    let spare = ground.k_kg - u64::from(caught * kg) - floor_kg(&ground);
    sim.fish.take_kg(&ground, 0, spare as u32);
    watch(&mut sim, HAUL_TICKS + 2 * u64::from(REST_TICKS));
    assert_eq!(net(&sim, pos), (false, caught), "nothing taken below half");
    assert_eq!(sim.fish.stock_kg(&ground, 0), floor_kg(&ground));
    assert_eq!(sim.factory.platform_at(pos + UP).map(|p| p.1), Some("Letting the fish regrow"));
    assert_eq!(drew, [true, true], "both were seen");
}

#[test]
fn a_full_platform_stops_fishing_and_a_save_keeps_its_haul() {
    let (mut sim, pos, ground) = sea();
    let (fish, _) = catch_of(&ground);
    assert!(build(&mut sim, pos));
    wire(&mut sim, pos);
    run(&mut sim, HAUL_TICKS / 2);
    let mut w = ByteWriter::default();
    sim.write_state(&mut w);
    let mut loaded = Sim::new(1337, 1);
    loaded.read_state(&mut ByteReader::new(&w.bytes)).expect("the save loads");
    run(&mut sim, HAUL_TICKS);
    run(&mut loaded, HAUL_TICKS);
    assert_eq!(net(&sim, pos), net(&loaded, pos), "the haul goes on where it was");
    assert_eq!(sim.state_hash(), loaded.state_hash());

    let out = &mut sim.factory.processor_at_mut(pos, FISHING_PLATFORM).out;
    out.add(fish, out.space_for(fish));
    let full = out.count(fish);
    let stock = sim.fish.stock_kg(&ground, 0);
    run(&mut sim, 2 * HAUL_TICKS);
    assert_eq!(net(&sim, pos), (false, full));
    assert_eq!(sim.fish.stock_kg(&ground, 0), stock, "what does not fit stays in the sea");
    assert_eq!(sim.factory.platform_at(pos).map(|p| p.1), Some("Output full"));
}
