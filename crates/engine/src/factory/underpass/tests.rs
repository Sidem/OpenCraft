use super::*;
use crate::block::{BlockId, UNDERPASS_IN, UNDERPASS_OUT};
use crate::factory::links::Link;
use crate::factory::tests::run;
use crate::factory::Factory;
use crate::math::IVec3;
use crate::world::World;

const EAST: u8 = 1;

fn place(f: &mut Factory, block: BlockId, pos: IVec3, dir: u8, tier: u8) {
    f.place(&mut World::new(1, 2), block, pos, dir, pos, tier);
}

/// Underpasses of `tier` at `xs` along z = 0, all facing east, and the role each ends up with.
fn roles(f: &mut Factory, xs: &[i32], tier: u8) -> Vec<Shape> {
    for &x in xs {
        place(f, UNDERPASS_IN, IVec3::new(x, 0, 0), EAST, tier);
    }
    run(f, 0.1, |_| {});
    xs.iter().map(|&x| f.belt_at(IVec3::new(x, 0, 0)).shape).collect()
}

#[test]
fn spans_grow_two_blocks_a_tier() {
    assert_eq!(UNDERPASS_SPAN, [4, 6, 8, 10]);
    assert_eq!([0, 1, 2, 3, 9].map(span), [4, 6, 8, 10, 10]);
}

#[test]
fn pieces_in_a_line_pair_up_in_order_and_a_lone_one_dangles() {
    use Shape::{Entry, Exit};
    let mut f = Factory::default();
    // Mk1 reaches an exit at most 5 cells ahead (four blocks under).
    assert_eq!(roles(&mut f, &[0, 5, 6, 11, 20], 0), [Entry, Exit, Entry, Exit, Entry]);
    assert_eq!(f.belt_at(IVec3::new(0, 0, 0)).out, Link::Belt { belt: 1, mid: false });
    assert_eq!(f.belt_at(IVec3::new(20, 0, 0)).out, Link::None, "nothing ahead: a dangling entry");
    assert!(f.describe(IVec3::new(20, 0, 0)).unwrap().contains("Needs exit underpass"));
}

#[test]
fn a_piece_too_far_for_its_tier_does_not_pair_and_a_higher_tier_reaches_further() {
    use Shape::{Entry, Exit};
    // Six cells apart is five blocks under: past a Mk1's four, within a Mk2's six.
    assert_eq!(roles(&mut Factory::default(), &[0, 6], 0), [Entry, Entry]);
    assert_eq!(roles(&mut Factory::default(), &[0, 6], 1), [Entry, Exit]);
    assert_eq!(roles(&mut Factory::default(), &[0, 11], 3), [Entry, Exit], "a Mk4 passes under ten blocks");
    assert_eq!(roles(&mut Factory::default(), &[0, 12], 3), [Entry, Entry]);
}

#[test]
fn only_pieces_facing_the_same_way_in_the_same_line_pair() {
    use Shape::{Entry, Exit};
    let mut f = Factory::default();
    place(&mut f, UNDERPASS_IN, IVec3::new(0, 0, 0), EAST, 0);
    place(&mut f, UNDERPASS_IN, IVec3::new(3, 0, 1), EAST, 0); // the next row over
    place(&mut f, UNDERPASS_IN, IVec3::new(3, 1, 0), EAST, 0); // a level up
    place(&mut f, UNDERPASS_IN, IVec3::new(4, 0, 0), 3, 0); // facing back
    run(&mut f, 0.1, |_| {});
    let shape = |f: &Factory, x, y, z| f.belt_at(IVec3::new(x, y, z)).shape;
    let alone = [shape(&f, 0, 0, 0), shape(&f, 3, 0, 1), shape(&f, 3, 1, 0), shape(&f, 4, 0, 0)];
    assert_eq!(alone, [Entry; 4]);
    place(&mut f, UNDERPASS_IN, IVec3::new(2, 0, 0), EAST, 0);
    run(&mut f, 0.1, |_| {});
    assert_eq!((shape(&f, 0, 0, 0), shape(&f, 2, 0, 0)), (Entry, Exit));
}

/// An entry at x = 0 facing east fed from a box behind it, and an exit at x = 3 turned by `bend`: where its items go.
fn turned_line(bend: u8) -> Factory {
    use crate::block::IRON_ORE;
    use crate::factory::tests::stocked_box;
    let mut f = Factory::default();
    stocked_box(&mut f, IVec3::new(-1, 0, 0), IRON_ORE.into(), 6);
    place(&mut f, UNDERPASS_IN, IVec3::new(0, 0, 0), EAST, 0);
    place(&mut f, UNDERPASS_IN, IVec3::new(3, 0, 0), EAST, 0);
    run(&mut f, 0.1, |_| {});
    assert!(f.set_bend(IVec3::new(3, 0, 0), bend), "Shift+R turns an exit");
    // Boxes straight on and to both sides of the exit.
    for p in [IVec3::new(4, 0, 0), IVec3::new(3, 0, -1), IVec3::new(3, 0, 1)] {
        f.add_storage(p);
    }
    f
}

#[test]
fn a_turned_exit_stays_paired_and_puts_items_out_to_its_side() {
    use crate::block::IRON_ORE;
    use crate::factory::{BEND_LEFT, BEND_RIGHT};
    let count = |f: &Factory, x, z| f.storage_count_at(IVec3::new(x, 0, z), IRON_ORE.into());
    for (bend, heading, x, z) in [(BEND_STRAIGHT, EAST, 4, 0), (BEND_LEFT, 0, 3, -1), (BEND_RIGHT, 2, 3, 1)] {
        let mut f = turned_line(bend);
        run(&mut f, 0.1, |_| {});
        let exit = f.belt_at(IVec3::new(3, 0, 0));
        assert_eq!((exit.shape, exit.dir, exit.line_dir()), (Shape::Exit, heading, EAST), "bend {bend}");
        run(&mut f, 20.0, |_| {});
        assert_eq!(count(&f, x, z), 6, "bend {bend}: every item comes up and turns");
        assert_eq!(count(&f, 4, 0) + count(&f, 3, -1) + count(&f, 3, 1), 6);
    }
}

#[test]
fn a_reached_turned_piece_is_an_exit_a_lone_one_an_entry_and_both_survive_a_save() {
    use crate::bytes::{ByteReader, ByteWriter};
    use crate::factory::{belt_facing, BEND_LEFT};
    let mut f = Factory::default();
    place(&mut f, UNDERPASS_IN, IVec3::new(0, 0, 0), EAST, 0);
    // Heading north and taking items in from its left (the west): it comes up on the entry's east line.
    place(&mut f, UNDERPASS_IN, IVec3::new(4, 0, 0), belt_facing(0, BEND_LEFT), 0);
    place(&mut f, UNDERPASS_IN, IVec3::new(9, 0, 0), belt_facing(0, BEND_LEFT), 0); // nothing in reach
    run(&mut f, 0.1, |_| {});
    let shapes = |f: &Factory| [0, 4, 9].map(|x| f.belt_at(IVec3::new(x, 0, 0)).shape);
    assert_eq!(shapes(&f), [Shape::Entry, Shape::Exit, Shape::Entry], "alone, a turned piece is an entry");
    assert!(f.describe(IVec3::new(9, 0, 0)).unwrap().contains("Turn entry"));
    assert_eq!(f.belt_at(IVec3::new(0, 0, 0)).out, Link::Belt { belt: 1, mid: false });
    let mut w = ByteWriter::default();
    f.write_state(&mut w);
    let mut g = Factory::read_state(&mut World::new(1, 2), &mut ByteReader::new(&w.bytes)).unwrap();
    run(&mut g, 0.1, |_| {});
    assert_eq!(shapes(&g), shapes(&f));
    assert_eq!(g.placed_as(IVec3::new(4, 0, 0)), Some((belt_facing(0, BEND_LEFT), 0)), "blueprints keep the turn");
}

/// An entry at x = 0 facing east and turned by `bend`, a box of ore on each side of it and one of stone behind it, and
/// `exit` (a placing facing) at x = 3 with an empty box at `out`: how much of each reaches `out`.
fn fed_turned_entry(bend: u8, exit: u8, out: IVec3) -> (Factory, u32, u32) {
    use crate::block::{IRON_ORE, STONE};
    use crate::factory::belt_facing;
    use crate::factory::tests::stocked_box;
    let mut f = Factory::default();
    stocked_box(&mut f, IVec3::new(0, 0, -1), IRON_ORE.into(), 6); // its left
    stocked_box(&mut f, IVec3::new(0, 0, 1), IRON_ORE.into(), 6); // its right
    stocked_box(&mut f, IVec3::new(-1, 0, 0), STONE.into(), 6); // its back
    place(&mut f, UNDERPASS_IN, IVec3::new(0, 0, 0), belt_facing(EAST, bend), 0);
    place(&mut f, UNDERPASS_IN, IVec3::new(3, 0, 0), exit, 0);
    f.add_storage(out);
    run(&mut f, 20.0, |_| {});
    let (ore, stone) = (f.storage_count_at(out, IRON_ORE.into()), f.storage_count_at(out, STONE.into()));
    (f, ore, stone)
}

#[test]
fn a_turned_entry_takes_items_in_from_its_side_only_and_sends_them_under_ahead() {
    use crate::factory::{BEND_LEFT, BEND_RIGHT};
    for bend in [BEND_LEFT, BEND_RIGHT] {
        let (f, ore, stone) = fed_turned_entry(bend, EAST, IVec3::new(4, 0, 0));
        let entry = f.belt_at(IVec3::new(0, 0, 0));
        assert_eq!((entry.shape, entry.dir, entry.pass_line()), (Shape::Entry, EAST, EAST), "bend {bend}");
        assert_eq!((ore, stone), (6, 0), "bend {bend}: one side's ore goes under, nothing from behind");
    }
}

#[test]
fn a_turned_entry_pairs_with_a_turned_exit() {
    use crate::factory::{belt_facing, BEND_LEFT};
    // In from the north side, under eastwards, up turning north again (an exit heading north takes items in from
    // its left, the west).
    let (f, ore, _) = fed_turned_entry(BEND_LEFT, belt_facing(0, BEND_LEFT), IVec3::new(3, 0, -1));
    let shapes = [0, 3].map(|x| f.belt_at(IVec3::new(x, 0, 0)).shape);
    assert_eq!(shapes, [Shape::Entry, Shape::Exit]);
    assert_eq!(ore, 6);
}

#[test]
fn shift_r_on_an_entry_turns_the_side_it_takes_items_from_and_keeps_the_pair() {
    use crate::factory::{BEND_LEFT, BEND_RIGHT};
    let mut f = Factory::default();
    roles(&mut f, &[0, 3], 0);
    for bend in [BEND_LEFT, BEND_RIGHT, BEND_STRAIGHT] {
        assert!(f.set_bend(IVec3::new(0, 0, 0), bend), "Shift+R turns an entry");
        run(&mut f, 0.1, |_| {});
        let entry = f.belt_at(IVec3::new(0, 0, 0));
        assert_eq!((entry.shape, entry.dir, entry.bend), (Shape::Entry, EAST, bend));
        assert_eq!(entry.out, Link::Belt { belt: 1, mid: false }, "bend {bend}: still paired");
    }
}

#[test]
fn the_old_exit_block_is_just_an_underpass_and_the_roles_survive_a_save() {
    use crate::bytes::{ByteReader, ByteWriter};
    use Shape::{Entry, Exit};
    let mut f = Factory::default();
    place(&mut f, UNDERPASS_IN, IVec3::new(0, 0, 0), EAST, 0);
    place(&mut f, UNDERPASS_OUT, IVec3::new(3, 0, 0), EAST, 0);
    run(&mut f, 0.1, |_| {});
    assert_eq!((f.belt_at(IVec3::new(0, 0, 0)).shape, f.belt_at(IVec3::new(3, 0, 0)).shape), (Entry, Exit));
    let mut w = ByteWriter::default();
    f.write_state(&mut w);
    let mut g = Factory::read_state(&mut World::new(1, 2), &mut ByteReader::new(&w.bytes)).unwrap();
    run(&mut g, 0.1, |_| {});
    assert_eq!((g.belt_at(IVec3::new(0, 0, 0)).shape, g.belt_at(IVec3::new(3, 0, 0)).shape), (Entry, Exit));
    assert_eq!(g.tiered_at(IVec3::new(3, 0, 0)), Some((UNDERPASS_IN, 0)));
}
