use std::collections::HashSet;

use super::*;
use crate::action::Action;
use crate::block::{AIR, ASSEMBLER, BOILER, MACHINE_PART, POLE, PUMPJACK, QUARRY, SMELTER, STONE, STORAGE, WASHER};
use crate::factory::footprint::{self, Footprint};
use crate::math::IVec3;
use crate::sim::{PlayerId, Sim};

const P: PlayerId = PlayerId(0);

fn clear_box(sim: &mut Sim, lo: IVec3, hi: IVec3) {
    for y in lo.y..=hi.y {
        for z in lo.z..=hi.z {
            for x in lo.x..=hi.x {
                sim.world.set_block_anywhere_later(IVec3::new(x, y, z), AIR);
            }
        }
    }
}

fn place(sim: &mut Sim, block: BlockId, pos: IVec3, facing: u8) {
    sim.apply(P, Action::Give { item: block.into(), count: 1 });
    let slot = sim.player(P).unwrap().inventory.open().iter().position(|s| s.item == block.into()).unwrap() as u8;
    sim.apply(P, Action::PlaceBlock { pos, slot, facing, against: pos });
}

#[test]
fn four_clockwise_turns_return_every_footprint_to_exact_start() {
    for size in [[1, 1, 1], [2, 2, 2], [3, 3, 3], [5, 5, 2], [2, 1, 2], [1, 2, 2], [2, 3, 3], [3, 1, 1], [4, 2, 2]] {
        let fp = Footprint { size, ports: &[] };
        let start = IVec3::new(10, 40, -12);
        let start_cells: HashSet<IVec3> = fp.cells(start, 0).into_iter().collect();
        let (mut anchor, mut dir) = (start, 0u8);
        for step in 1..=4 {
            anchor = rotated_anchor(&fp, anchor, dir);
            dir = (dir + 1) % 4;
            if size[0] == size[1] {
                let cur: HashSet<IVec3> = fp.cells(anchor, dir).into_iter().collect();
                assert_eq!(cur, start_cells, "square {size:?} keeps exact cells on turn {step}");
            }
        }
        assert_eq!((anchor, dir), (start, 0), "size {size:?} returns to start after 4 turns");
    }
}

#[test]
fn single_cell_buildings_and_quarry_rotate_in_place() {
    let mut sim = Sim::new(7, 2);
    let base = IVec3::new(0, 120, 0);
    clear_box(&mut sim, base - IVec3::new(4, 1, 4), base + IVec3::new(6, 4, 6));

    place(&mut sim, SMELTER, base, 0);
    place(&mut sim, WASHER, base + IVec3::new(2, 0, 0), 1);
    place(&mut sim, QUARRY, base + IVec3::new(4, 0, 0), 2);
    place(&mut sim, STORAGE, base + IVec3::new(6, 0, 0), 0);

    assert!(sim.factory.can_rotate_machine(base));
    assert!(sim.factory.can_rotate_machine(base + IVec3::new(2, 0, 0)));
    assert!(sim.factory.can_rotate_machine(base + IVec3::new(4, 0, 0)));
    assert!(!sim.factory.can_rotate_machine(base + IVec3::new(6, 0, 0)), "storage box does not rotate");

    sim.apply(P, Action::Rotate { pos: base });
    sim.apply(P, Action::Rotate { pos: base + IVec3::new(2, 0, 0) });
    sim.apply(P, Action::Rotate { pos: base + IVec3::new(4, 0, 0) });

    assert_eq!(sim.factory.facing_at(base), Some(1));
    assert_eq!(sim.factory.facing_at(base + IVec3::new(2, 0, 0)), Some(2));
    assert_eq!(sim.factory.quarry(base + IVec3::new(4, 0, 0)).unwrap().facing, 3);
}

#[test]
fn square_multiblock_rotates_in_place_from_any_part_cell_and_keeps_wires_and_off_state() {
    let mut sim = Sim::new(7, 2);
    let anchor = IVec3::new(10, 120, 10);
    clear_box(&mut sim, anchor - IVec3::new(4, 1, 4), anchor + IVec3::new(6, 5, 6));

    place(&mut sim, ASSEMBLER, anchor, 0);
    // Surround the 2×2 assembler tightly with stone on all 4 sides: a square building still rotates cleanly in place!
    let fp = footprint::of(ASSEMBLER).unwrap();
    let initial_cells: HashSet<IVec3> = fp.cells(anchor, 0).into_iter().collect();
    for x in (anchor.x - 1)..=(anchor.x + 2) {
        for z in (anchor.z - 2)..=(anchor.z + 1) {
            let p = IVec3::new(x, anchor.y, z);
            if !initial_cells.contains(&p) {
                sim.world.set_block_anywhere_later(p, STONE);
            }
        }
    }
    // Wire a pole to it and switch it off so we verify both follow the shifted anchor.
    let pole = anchor + IVec3::new(3, 0, 0);
    place(&mut sim, POLE, pole, 0);
    sim.apply(P, Action::Connect { pole, to: anchor });
    sim.apply(P, Action::SetMachineEnabled { pos: anchor, on: false });
    assert!(sim.factory.is_off(anchor));

    // Aim at a non-anchor MACHINE_PART cell of the assembler.
    let part = *initial_cells.iter().find(|&&c| c != anchor).unwrap();
    assert_eq!(sim.world.block_anywhere_or_generate(part), MACHINE_PART);
    sim.apply(P, Action::Rotate { pos: part });

    let (new_anchor, block, after_cells) = sim.factory.footprint_at(part).expect("assembler still occupies part");
    assert_eq!(block, ASSEMBLER);
    assert_ne!(new_anchor, anchor, "anchor shifts to next corner of the 2x2 square");
    assert_eq!(after_cells.iter().copied().collect::<HashSet<_>>(), initial_cells, "exact same cells occupied");
    assert_eq!(sim.world.block_anywhere_or_generate(new_anchor), ASSEMBLER);
    assert_eq!(sim.world.block_anywhere_or_generate(anchor), MACHINE_PART);
    assert_eq!(sim.factory.facing_at(new_anchor), Some(1));
    assert!(sim.factory.is_off(new_anchor), "manual_off followed the rotated anchor");
    assert_eq!(sim.factory.slots_used(pole), 1, "power wire stayed connected across rotation");
}

#[test]
fn rectangular_multiblock_rotates_when_clear_and_refuses_when_blocked_by_overlap() {
    let mut sim = Sim::new(7, 2);
    let anchor = IVec3::new(20, 120, 20);
    clear_box(&mut sim, anchor - IVec3::new(6, 1, 6), anchor + IVec3::new(6, 6, 6));

    // Pumpjack is 2×3×3 (rectangular): turning CW claims new cells on the perpendicular axis.
    place(&mut sim, PUMPJACK, anchor, 0);
    let plan = sim.factory.rotate_plan(anchor).expect("plan");
    assert!(!plan.added_cells.is_empty(), "rectangular turn claims new cells");
    let blocker = plan.added_cells[0];

    // Put a stone block in one of the cells the turn would claim -> rotation MUST be prevented.
    sim.world.set_block_anywhere_later(blocker, STONE);
    sim.apply(P, Action::Rotate { pos: anchor });
    assert_eq!(sim.factory.facing_at(anchor), Some(0), "blocked rotation must not happen");
    assert_eq!(sim.world.block_anywhere_or_generate(blocker), STONE, "obstacle must stay intact");

    // Clear the obstacle -> rotation now succeeds and edits world blocks cleanly.
    sim.world.set_block_anywhere_later(blocker, AIR);
    sim.apply(P, Action::Rotate { pos: anchor });
    assert_eq!(sim.factory.facing_at(plan.new_anchor), Some(1));
    assert_eq!(sim.world.block_anywhere_or_generate(plan.new_anchor), PUMPJACK);
    for &c in &plan.old_cells {
        if !plan.new_cells.contains(&c) {
            assert_eq!(sim.world.block_anywhere_or_generate(c), AIR, "vacated cell cleared");
            assert!(!sim.factory.has_machine_at(c), "vacated cell removed from Factory.at");
        }
    }
    for &c in &plan.new_cells[1..] {
        assert_eq!(sim.world.block_anywhere_or_generate(c), MACHINE_PART);
        assert!(sim.factory.has_machine_at(c));
    }

    // 4 unobstructed turns return cleanly to original cells and facing (and Boiler works too).
    let pj = IVec3::new(30, 120, 30);
    clear_box(&mut sim, pj - IVec3::new(6, 1, 6), pj + IVec3::new(6, 6, 6));
    place(&mut sim, PUMPJACK, pj, 0);
    let mut cur = pj;
    for expected_dir in [1u8, 2, 3, 0] {
        let next = sim.factory.rotate_plan(cur).unwrap().new_anchor;
        sim.apply(P, Action::Rotate { pos: cur });
        cur = next;
        assert_eq!(sim.factory.facing_at(cur), Some(expected_dir));
    }
    assert_eq!(cur, pj, "pumpjack returned to exact start after 4 turns");

    let bo = IVec3::new(40, 120, 40);
    clear_box(&mut sim, bo - IVec3::new(4, 1, 4), bo + IVec3::new(4, 4, 4));
    place(&mut sim, BOILER, bo, 0);
    sim.apply(P, Action::Rotate { pos: bo });
    assert_eq!(sim.factory.facing_at(bo), Some(1));
}
