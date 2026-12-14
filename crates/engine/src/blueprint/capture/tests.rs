use super::*;
use crate::action::Action;
use crate::block::*;
use crate::factory::MAX_WIDTH;
use crate::inventory::Stack;
use crate::item::{BELT_MK3, BOX_MK3, COPPER_INGOT, IRON_INGOT, IRON_PLATE, POLE_MK3};
use crate::recipes::{Category, MACHINE_RECIPES};
use crate::research::TECHS;
use crate::sim::PlayerId;

const P: PlayerId = PlayerId(0);
const BASE: IVec3 = IVec3::new(500, 200, -500);

fn at(x: i32, y: i32, z: i32) -> IVec3 {
    BASE + IVec3::new(x, y, z)
}

pub(crate) fn researched(seed: u32) -> Sim {
    let mut sim = Sim::new(seed, 2);
    sim.factory.by_hand = true; // wires are as drawn, not by reach as tests usually have them
    TECHS.iter().for_each(|t| sim.factory.research.finish(t.name));
    sim
}

/// Plants `bp` at `origin` and builds it as far as it goes, the lowest pieces first. What could not be built is left.
pub(crate) fn build_all(sim: &mut Sim, bp: &Blueprint, origin: IVec3, turns: u8) -> usize {
    for e in bp.turned(turns).1 {
        let g = e.ghost_at(origin);
        sim.apply(P, Action::PlantGhost { pos: g.pos, block: g.block, facing: g.facing, tier: g.tier });
        for setup in e.setup {
            sim.apply(P, Action::SetGhost { pos: g.pos, setup });
        }
    }
    loop {
        let mut todo: Vec<_> = sim.ghosts.iter().copied().collect();
        todo.sort_by_key(|g| (g.pos.y, g.pos.x, g.pos.z));
        let before = todo.len();
        for g in todo {
            sim.raise_ghost(P, &g, g.item());
        }
        if sim.ghosts.len() == before || sim.ghosts.len() == 0 {
            return sim.ghosts.len();
        }
    }
}

fn put(sim: &mut Sim, item: impl Into<ItemId>, pos: IVec3, facing: u8, against: IVec3) {
    assert!(sim.put_block(P, pos, item.into(), facing, against), "placed at {pos:?}");
}

/// Ground for poles and miners to stand on.
fn floor(sim: &mut Sim) {
    for (x, z) in (-4..60).flat_map(|x| (-8..60).map(move |z| (x, z))) {
        sim.world.set_block_anywhere_later(at(x, 0, z), STONE);
        sim.world.set_block_anywhere_later(at(x, 19, z + 30), STONE);
    }
}

/// A corner of a factory with one of everything a player sets up by hand.
fn workshop() -> Sim {
    let mut sim = researched(7);
    floor(&mut sim);
    let down = |p: IVec3| p - UP;
    let mut stand = |item: ItemId, x: i32, z: i32, facing: u8| {
        let p = at(x, 1, z);
        put(&mut sim, item, p, facing, down(p));
        p
    };
    let maker = stand(CONSTRUCTOR.into(), 0, 0, 2);
    let filter = stand(FILTER.into(), 2, 0, 1);
    let sensor = stand(SENSOR.into(), 4, 0, 3);
    let chest = stand(BOX_MK3, 6, 0, 0);
    let (near, far) = (stand(POLE_MK3, 0, 3, 0), stand(POLE_MK3, 5, 3, 0));
    let off = stand(CONSTRUCTOR.into(), 2, 3, 1);
    let quarry = stand(QUARRY.into(), 9, 0, 1);
    stand(BELT_MK3, 3, 5, 1);
    stand(BELT.into(), 4, 5, 2);
    let lamp = stand(LED.into(), 8, 5, 0);
    let wall = stand(CONCRETE.into(), 6, 5, 0);
    put(&mut sim, TORCH, wall + IVec3::new(1, 0, 0), 0, wall);
    put(&mut sim, MINER, wall + UP, 0, wall);
    let stair = stand_shape(&mut sim, at(0, 1, 5));
    sim.world.set_paint_anywhere(stair, crate::colour::set_face(0, 1, 3));

    let pressing = MACHINE_RECIPES.iter().position(|r| r.category == Category::Pressing).unwrap() as u16;
    sim.factory.set_recipe(maker, Some(pressing + 1));
    for (item, out) in [(IRON_INGOT, 0), (COPPER_INGOT, 0), (IRON_PLATE, 2)] {
        sim.factory.filter_pick(filter, item, out);
    }
    sim.factory.set_sensor(sensor, 2);
    sim.factory.set_box_label(chest, 5);
    sim.factory.keep_in_slot(chest, 3, Stack { item: IRON_PLATE, count: 40 });
    sim.factory.set_enabled(off, false);
    sim.factory.set_quarry(quarry, MAX_WIDTH.min(7), 6, false, 0);
    sim.set_led(lamp, 1, 0x3366cc);
    // Only the wires named here: placing things wired some by itself.
    for a in [near, far] {
        for b in sim.factory.wires_of(a) {
            sim.factory.disconnect(a, b);
        }
    }
    for to in [far, maker, off] {
        sim.factory.connect(near, to);
    }
    sim
}

fn stand_shape(sim: &mut Sim, p: IVec3) -> IVec3 {
    sim.world.set_shaped_anywhere(p, CONCRETE, crate::shape::SLAB_B2);
    p
}

fn copy(sim: &Sim, lo: IVec3, hi: IVec3) -> Blueprint {
    Blueprint::copy(sim, lo, hi, String::new()).expect("copied")
}

#[test]
fn a_copy_built_elsewhere_is_the_original_whichever_way_it_is_turned() {
    let sim = workshop();
    let original = copy(&sim, at(-3, 0, -3), at(16, 4, 8));
    let has = |s: fn(&Setup) -> bool| original.entries.iter().flat_map(|e| &e.setup).filter(|x| s(x)).count();
    assert!(has(|s| matches!(s, Setup::Recipe(_))) == 1 && has(|s| matches!(s, Setup::Pick { .. })) == 3);
    assert_eq!((has(|s| matches!(s, Setup::Keep { .. })), has(|s| matches!(s, Setup::Wire(_)))), (1, 6));
    assert!(has(|s| matches!(s, Setup::Paint(_) | Setup::Shape(_))) == 2 && has(|s| *s == Setup::Off) == 1);
    for turns in 0..4 {
        let mut sim = workshop();
        let origin = at(40, 20, 40);
        assert_eq!(build_all(&mut sim, &original, origin, turns), 0, "everything stands, turned {turns}");
        let (size, entries) = original.turned(turns);
        let again = copy(&sim, origin, origin + size - IVec3::new(1, 1, 1));
        let want = Blueprint::new(String::new(), size, entries);
        assert_eq!(again.entries.len(), want.entries.len());
        for e in &want.entries {
            let got = again.entries.iter().find(|x| x.off == e.off).unwrap_or_else(|| panic!("{e:?} is missing"));
            let sorted = |e: &Entry| {
                // Which pole of a closed grid takes the power in is the first one met, so it depends on the turn.
                let mut s: Vec<String> =
                    e.setup.iter().filter(|s| **s != Setup::Feed).map(|s| format!("{s:?}")).collect();
                s.sort();
                (e.block, e.facing, e.tier, s)
            };
            assert_eq!(sorted(got), sorted(e), "turned {turns}");
        }
        assert!(turns > 0 || again.id == original.id, "the same layout is the same blueprint");
    }
}

#[test]
fn a_copied_pole_takes_power_from_the_nearest_grid() {
    let mut sim = researched(7);
    floor(&mut sim);
    let gen = at(0, 1, 0);
    for (item, x) in [(GENERATOR, 0), (POLE, 2), (POLE, 6), (CONSTRUCTOR, 7)] {
        put(&mut sim, item, at(x, 1, 0), 0, at(x, 0, 0));
    }
    sim.factory.connect(at(2, 1, 0), gen);
    sim.factory.connect(at(2, 1, 0), at(6, 1, 0));
    sim.factory.connect(at(6, 1, 0), at(7, 1, 0));
    // The second pole and its machine are copied; the wire to the first pole leads out of the box.
    let bp = copy(&sim, at(5, 1, 0), at(9, 3, 2));
    let pole = bp.entries.iter().find(|e| e.block == POLE).unwrap();
    assert!(pole.setup.contains(&Setup::Feed), "{pole:?}");
    let there = at(8, 1, -4);
    assert_eq!(build_all(&mut sim, &bp, there, 0), 0);
    let wired = sim.factory.wires_of(there + pole.off);
    assert_eq!(wired.len(), 2, "its machine, and one wire into the standing grid: {wired:?}");
}

#[test]
fn the_ground_and_town_buildings_are_not_copied() {
    let mut sim = Sim::new(7, 2);
    for (x, id) in [(0, STONE), (1, DIRT), (2, LOG), (3, IRON_ORE)] {
        sim.world.set_block_anywhere(at(x, 1, 0), id);
    }
    assert_eq!(sim.pieces_in(at(0, 1, 0), at(3, 1, 0)), Vec::new());
}

#[test]
fn a_machine_is_taken_by_any_of_its_cells() {
    let mut sim = researched(7);
    put(&mut sim, ASSEMBLER, at(0, 1, 0), 1, at(0, 0, 0));
    let cells = sim.factory.footprint_at(at(0, 1, 0)).unwrap().2;
    for c in cells {
        assert_eq!(sim.pieces_in(c, c).len(), 1, "{c:?}");
    }
}
