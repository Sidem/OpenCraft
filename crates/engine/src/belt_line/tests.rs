use super::*;
use crate::block::{AIR, STONE, STORAGE, UNDERPASS_IN};
use crate::inventory::Stack;
use crate::item::{self, GREEN_KIT};
use crate::raycast::RayHit;
use crate::tests::{belt_test_slab, run_until_ready};

const EAST: u8 = 1;
const NORTH: u8 = 0;
const SOUTH: u8 = 2;

/// Stone below the ground height `top(x, z)`, air above; `extra` overrides single cells.
fn terrain<'a>(
    top: impl Fn(i32, i32) -> i32 + 'a,
    extra: &'a [(IVec3, BlockId)],
) -> impl Fn(IVec3) -> Option<BlockId> + 'a {
    move |p| {
        if let Some(&(_, b)) = extra.iter().find(|(q, _)| *q == p) {
            return Some(b);
        }
        Some(if p.y < top(p.x, p.z) { STONE } else { AIR })
    }
}

fn flat(_: i32, _: i32) -> i32 {
    10
}

/// The planned cells only (the tests of the underpass behaviour look at where the line was blocked too).
fn plan(block: impl Fn(IVec3) -> Option<BlockId>, start: IVec3, end: IVec3, facing: u8, lifts: usize) -> Vec<LineCell> {
    super::plan(block, start, end, facing, lifts).0
}

fn positions(cells: &[LineCell]) -> Vec<(i32, i32, i32)> {
    cells.iter().map(|c| (c.pos.x, c.pos.y, c.pos.z)).collect()
}

#[test]
fn a_straight_line_on_flat_ground() {
    let cells = plan(terrain(flat, &[]), IVec3::new(0, 10, 0), IVec3::new(5, 10, 1), NORTH, 0);
    let mut expected: Vec<_> = (0..6).map(|x| (x, 10, 0)).collect();
    expected.push((5, 10, 1));
    assert_eq!(positions(&cells), expected, "the longer axis first, then the turn");
    assert!(cells[..5].iter().all(|c| c.dir == EAST && c.shape == Shape::Flat));
    assert_eq!((cells[5].dir, cells[6].dir), (SOUTH, SOUTH));
}

#[test]
fn a_click_without_dragging_lays_one_belt_the_way_you_face() {
    let cells = plan(terrain(flat, &[]), IVec3::new(3, 10, 3), IVec3::new(3, 10, 3), NORTH, 0);
    assert_eq!(cells, vec![LineCell::belt(IVec3::new(3, 10, 3), NORTH, Shape::Flat)]);
}

#[test]
fn a_line_turns_once_and_the_corner_runs_the_new_way() {
    let cells = plan(terrain(flat, &[]), IVec3::new(0, 10, 0), IVec3::new(4, 10, -2), NORTH, 0);
    assert_eq!(cells.len(), 7);
    assert_eq!((cells[4].pos, cells[4].dir), (IVec3::new(4, 10, 0), NORTH));
    assert_eq!((cells[3].dir, cells[6].pos), (EAST, IVec3::new(4, 10, -2)));
}

#[test]
fn a_line_follows_steps_up_and_down() {
    // A one-block hill from x = 3 to x = 5.
    let hill = |x: i32, _: i32| if (3..=5).contains(&x) { 11 } else { 10 };
    let cells = plan(terrain(hill, &[]), IVec3::new(0, 10, 0), IVec3::new(8, 10, 0), NORTH, 0);
    let ys: Vec<i32> = cells.iter().map(|c| c.pos.y).collect();
    assert_eq!(ys, [10, 10, 10, 11, 11, 11, 10, 10, 10]);
    let shapes: Vec<Shape> = cells.iter().map(|c| c.shape).collect();
    use Shape::{Down, Flat, Up};
    assert_eq!(shapes, [Flat, Flat, Up, Flat, Flat, Flat, Down, Flat, Flat]);
}

#[test]
fn a_line_stays_level_over_a_short_hole_but_follows_a_wide_one() {
    // A stepped hole two deep from x = 3 to x = 5 (one deep at its rims), a wide dip from x = 10 to x = 20.
    let ground = |x: i32, _: i32| match x {
        4 => 8,
        3 | 5 => 9,
        10..=20 => 9,
        _ => 10,
    };
    let ys = |end: i32| -> Vec<i32> {
        plan(terrain(ground, &[]), IVec3::new(0, 10, 0), IVec3::new(end, 10, 0), NORTH, 0)
            .iter()
            .map(|c| c.pos.y)
            .collect()
    };
    assert_eq!(ys(8), [10; 9], "straight over the hole, no stairs down and back up");
    assert_eq!(ys(4), [10, 10, 10, 9, 8], "a line that ends in the hole goes down into it");
    let wide = ys(22);
    assert_eq!(wide[15], 9, "a dip wider than MAX_HOLE is followed: {wide:?}");
}

#[test]
fn a_line_stops_at_a_wall_or_a_machine() {
    let wall = |x: i32, _: i32| if x >= 4 { 12 } else { 10 };
    let (cells, blocked) = super::plan(terrain(wall, &[]), IVec3::new(0, 10, 0), IVec3::new(8, 10, 0), NORTH, 0);
    assert_eq!(cells.len(), 4, "a two-block wall too wide to go under ends the line");
    assert_eq!(blocked, Some(IVec3::new(4, 10, 0)), "and is marked");
    let with_box = [(IVec3::new(3, 10, 0), STORAGE)];
    let cells = plan(terrain(flat, &with_box), IVec3::new(0, 10, 0), IVec3::new(2, 10, 0), NORTH, 0);
    assert_eq!(cells.len(), 3, "a line ending before the box feeds it");
    assert!(cells.iter().all(|c| c.shape == Shape::Flat));
}

#[test]
fn a_line_dives_under_a_box_in_the_way_and_comes_back_up() {
    let with_box = [(IVec3::new(3, 10, 0), STORAGE)];
    let (cells, blocked) = super::plan(terrain(flat, &with_box), IVec3::new(0, 10, 0), IVec3::new(6, 10, 0), NORTH, 0);
    assert_eq!(blocked, None);
    assert_eq!(positions(&cells), (0..=6).filter(|&x| x != 3).map(|x| (x, 10, 0)).collect::<Vec<_>>());
    let pieces: Vec<Piece> = cells.iter().map(|c| c.piece).collect();
    use Piece::{Belt, Entry, Exit};
    assert_eq!(pieces, [Belt, Belt, Entry(1), Exit, Belt, Belt]);
    assert_eq!((cells[2].shape, cells[3].shape), (Shape::Entry, Shape::Exit));
}

#[test]
fn the_width_it_can_go_under_is_the_best_underpass_reach() {
    // A row of boxes x = 3..=(2 + width) with ground beyond: ten blocks are fine, eleven stop the line.
    let boxes = |width: i32| (3..3 + width).map(|x| (IVec3::new(x, 10, 0), STORAGE)).collect::<Vec<_>>();
    for (width, ok) in [(4, true), (10, true), (11, false)] {
        let extra = boxes(width);
        let (cells, blocked) =
            super::plan(terrain(flat, &extra), IVec3::new(0, 10, 0), IVec3::new(20, 10, 0), NORTH, 0);
        assert_eq!(blocked.is_none(), ok, "{width} wide");
        assert_eq!(cells.iter().filter(|c| c.piece == Piece::Exit).count(), usize::from(ok));
        if ok {
            assert_eq!(cells[2].piece, Piece::Entry(width as u8));
        }
    }
}

#[test]
fn a_line_that_ends_inside_the_obstacle_is_blocked() {
    let with_box = [(IVec3::new(3, 10, 0), STORAGE), (IVec3::new(4, 10, 0), STORAGE)];
    let (cells, blocked) = super::plan(terrain(flat, &with_box), IVec3::new(0, 10, 0), IVec3::new(4, 10, 0), NORTH, 0);
    assert_eq!((cells.len(), blocked), (3, Some(IVec3::new(3, 10, 0))), "no free cell before the path ends");
}

#[test]
fn the_cheapest_stocked_underpass_that_covers_the_width_is_chosen() {
    let with_boxes: Vec<_> = (3..8).map(|x| (IVec3::new(x, 10, 0), STORAGE)).collect(); // five wide: Mk2 or better
    let plan5 = || super::plan(terrain(flat, &with_boxes), IVec3::new(0, 10, 0), IVec3::new(10, 10, 0), NORTH, 0).0;
    let pick = |belt_tier: u8, have: [u32; 4]| {
        let mut cells = plan5();
        pass::assign(&mut cells, belt_tier, have);
        let e = cells.iter().find(|c| matches!(c.piece, Piece::Entry(_))).unwrap();
        let x = cells.iter().find(|c| c.piece == Piece::Exit).unwrap();
        assert_eq!((e.tier, e.short), (x.tier, x.short));
        (e.tier, e.short)
    };
    assert_eq!(pick(0, [9, 2, 2, 2]), (1, false), "a Mk1 is too short for five blocks");
    assert_eq!(pick(0, [9, 0, 0, 2]), (3, false), "any longer one will do");
    assert_eq!(pick(2, [9, 9, 0, 2]), (3, false), "and never one slower than the belt");
    assert_eq!(pick(0, [9, 1, 1, 1]), (1, false), "one item is a pair");
    assert_eq!(pick(0, [2, 0, 0, 0]), (1, true), "a Mk1 pair doesn't reach");
}

#[test]
fn only_the_underpass_pairs_and_belts_in_stock_are_built() {
    let cells = |short: bool| {
        let mut c = vec![LineCell::belt(IVec3::ZERO, 1, Shape::Flat); 5];
        c[1] = LineCell { piece: Piece::Entry(2), shape: Shape::Entry, short, ..c[1] };
        c[2] = LineCell { piece: Piece::Exit, shape: Shape::Exit, short, ..c[2] };
        c
    };
    assert_eq!(pass::affordable(&cells(false), 9), [true; 5]);
    assert_eq!(pass::affordable(&cells(true), 9), [true, false, false, true, true], "no pair: left out");
    assert_eq!(pass::affordable(&cells(false), 2), [true, true, true, true, false], "belts run out");
}

#[test]
fn a_line_is_at_most_max_line_long_and_needs_a_free_start() {
    let cells = plan(terrain(flat, &[]), IVec3::new(0, 10, 0), IVec3::new(500, 10, 0), NORTH, 0);
    assert_eq!(cells.len(), MAX_LINE);
    assert!(plan(terrain(flat, &[]), IVec3::new(0, 9, 0), IVec3::new(5, 9, 0), NORTH, 0).is_empty());
}

#[test]
fn an_upgrade_line_follows_belts_and_picks_the_tier_below_the_kit() {
    // Belts along x = 0..=6 at y 10, stepping up to y 11 from x 4; x 2 is already Mk2; x 7 has none.
    let tier_at = |p: IVec3| match (p.x, p.y, p.z) {
        (2, 10, 0) => Some(1),
        (0..=3, 10, 0) | (4..=6, 11, 0) | (9, 11, 0) => Some(0),
        _ => None,
    };
    let cells = plan_upgrade(tier_at, IVec3::new(0, 10, 0), IVec3::new(9, 11, 0), 0);
    assert_eq!(positions(&cells), [(0, 10, 0), (1, 10, 0), (3, 10, 0), (4, 11, 0), (5, 11, 0), (6, 11, 0)]);
    assert!(cells.iter().all(|c| c.dir == EAST));
    // Nothing to upgrade from a Mk2 kit's point of view but the Mk2 belt (tier 1 to 2).
    assert_eq!(positions(&plan_upgrade(tier_at, IVec3::new(0, 10, 0), IVec3::new(9, 11, 0), 1)), [(2, 10, 0)]);
}

/// Replaces the local player's slots with these stacks (slot, item, count) and selects `selected`.
fn stock(g: &mut Game, stacks: &[(usize, ItemId, u32)], selected: usize) {
    let inv = &mut g.sim.players[0].as_mut().unwrap().inventory;
    inv.slots = crate::inventory::Inventory::EMPTY.slots;
    for &(slot, item, count) in stacks {
        inv.slots[slot] = Stack { item, count };
    }
    inv.selected = selected;
}

#[test]
fn a_line_longer_than_the_held_stack_takes_belts_from_the_other_stacks() {
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    belt_test_slab(&mut g);
    stock(&mut g, &[(2, BELT.into(), 3), (0, BELT.into(), 4), (20, BELT.into(), 7)], 2);
    let east = std::f64::consts::FRAC_PI_2;
    g.set_look(east, -1.3);
    g.update(1.0 / 60.0);
    g.set_using(true);
    g.update(1.0 / 60.0);
    g.set_look(east, -0.15);
    for _ in 0..3 {
        g.update(1.0 / 60.0);
    }
    let planned = g.line.cells.len();
    assert!(planned > 7, "the line is longer than the held stack and the next: {planned}");
    assert!(g.line_label().contains(&format!("{planned} belts")) && !g.line_label().contains("you have"));
    g.set_using(false);
    for _ in 0..60 {
        g.update(1.0 / 60.0);
    }
    let built = planned.min(14);
    assert_eq!(g.sim.factory.count(factory::Kind::Belt), built, "every cell the stacks pay for");
    assert_eq!(g.item_total(BELT), 14 - built as u32);
    assert_eq!(g.slot_count(20), 0, "the backpack stack refilled the held hotbar slot");
    assert_eq!(g.slot_count(2), 0, "the held hotbar slot drained its refilled stack first");
    assert_eq!(g.slot_count(0), 14 - built as u32, "the other hotbar slot holds what remains");
}

/// Drags a line east along the test slab (y 201) over a box at x = 1, with the inventory as given, builds it
/// and returns the game after the placements landed.
fn line_over_a_box(stacks: &[(usize, ItemId, u32)]) -> Game {
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    belt_test_slab(&mut g);
    g.sim.world.set_block(IVec3::new(1, 201, 0), STORAGE);
    stock(&mut g, stacks, 0);
    let (start, end) = (IVec3::new(-2, 201, 0), IVec3::new(4, 201, 0));
    g.line.start = Some((start, EAST));
    g.line.cells = super::plan(|p| g.sim.world.get_block(p), start, end, EAST, 0).0;
    g.assign_passes();
    let planned = g.line.cells.clone();
    g.queue_build(&planned, false);
    for _ in 0..60 {
        g.update(1.0 / 60.0);
    }
    g
}

#[test]
fn a_line_over_a_box_builds_an_underpass_pair_from_the_inventory() {
    use crate::factory::Kind;
    let pass = ItemId::block(UNDERPASS_IN);
    let g = line_over_a_box(&[(0, BELT.into(), 10), (1, pass, 3)]);
    let f = &g.sim.factory;
    assert_eq!(f.count(Kind::Belt), 6, "four belts and the two ends of the tunnel");
    let at = |x| IVec3::new(x, 201, 0);
    assert_eq!((f.belt_at(at(0)).shape, f.belt_at(at(2)).shape), (Shape::Entry, Shape::Exit));
    assert!(!f.describe(at(0)).unwrap().contains("needs another underpass"), "the entry found its exit");
    assert_eq!((g.item_total(BELT), g.item_total(pass.0)), (6, 2), "belts for belts, one underpass for the pair");
}

#[test]
fn without_underpasses_the_line_is_built_but_the_tunnel_is_left_out() {
    use crate::factory::Kind;
    let g = line_over_a_box(&[(0, BELT.into(), 10)]);
    assert_eq!(g.sim.factory.count(Kind::Belt), 4, "the belts either side, no tunnel");
    assert_eq!(g.item_total(BELT), 6);
    // The preview marks the pair red (flag 0) and the belts ok (1) before building.
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    belt_test_slab(&mut g);
    g.sim.world.set_block(IVec3::new(1, 201, 0), STORAGE);
    stock(&mut g, &[(0, BELT.into(), 10)], 0);
    g.line.cells = super::plan(|p| g.sim.world.get_block(p), IVec3::new(-2, 201, 0), IVec3::new(4, 201, 0), EAST, 0).0;
    g.assign_passes();
    let flags: Vec<i32> = g.planned_cells().chunks(4).map(|c| c[3]).collect();
    assert_eq!(flags, [1, 1, 0, 0, 1, 1]);
    assert!(g.belt_line_label().contains("1 underpass") && g.belt_line_label().contains("1 underpass missing"));
}

/// Belts `0..n` along x at y 70, a lone Mk2 at the far end, all registered in the factory.
fn kit_line(g: &mut Game, n: i32) {
    for (t, tech) in crate::research::TECHS.iter().enumerate() {
        (0..tech.units).for_each(|_| g.sim.factory.research.add_unit(t as u8));
    }
    for x in 0..n {
        g.sim.factory.add_belt(IVec3::new(x, 70, 0), 1);
    }
    g.run_ticks(1);
}

#[test]
fn shift_clicking_a_belt_upgrades_its_whole_line_with_kits_from_every_stack() {
    let mut g = Game::new(7, 2);
    kit_line(&mut g, 6);
    // The held stack is in the higher slot, which the core empties first.
    stock(&mut g, &[(5, GREEN_KIT, 3), (0, GREEN_KIT, 2)], 5);
    g.target = Some(RayHit { block: IVec3::new(0, 70, 0), normal: IVec3::ZERO, id: BELT });
    g.body_mut().input.sprint = true;
    g.using = true;
    assert!(g.update_belt_line());
    assert!(!g.using, "one click, one line");
    g.run_ticks(60);
    let tiers: Vec<u8> = (0..6).map(|x| g.sim.factory.belt_at(IVec3::new(x, 70, 0)).tier).collect();
    assert_eq!(tiers, [1, 1, 1, 1, 1, 0], "five kits upgrade the five belts nearest the click");
    assert_eq!(g.item_total(GREEN_KIT.0), 0);
}

/// `kit_line` with an underpass pair after it (x 6 and 9) and two more belts (x 10, 11): 10 pieces at y 70.
fn kit_line_with_underpass(g: &mut Game) -> Vec<IVec3> {
    kit_line(g, 6);
    g.sim.factory.add_pass(
        &factory::PassPlan {
            entry: IVec3::new(6, 70, 0),
            exit: IVec3::new(9, 70, 0),
            slot: 0,
            facing: 1,
            exit_facing: 1,
        },
        0,
    );
    for x in [10, 11] {
        g.sim.factory.add_belt(IVec3::new(x, 70, 0), 1);
    }
    g.run_ticks(1);
    [0, 1, 2, 3, 4, 5, 6, 9, 10, 11].map(|x| IVec3::new(x, 70, 0)).to_vec()
}

/// Holds the use button on `hit` for half a second, as the host does: `using` again every frame.
fn hold(g: &mut Game, hit: RayHit) {
    for _ in 0..30 {
        (g.target, g.using) = (Some(hit), true);
        g.update_belt_line();
        g.run_ticks(1);
    }
}

/// Kits for every tier, the green ones held: a green click must never spend the others.
const ALL_KITS: [(usize, ItemId, u32); 4] =
    [(0, GREEN_KIT, 40), (1, item::BLUE_KIT, 40), (2, item::VIOLET_KIT, 40), (3, item::GOLD_KIT, 40)];

#[test]
fn shift_clicking_upgrades_the_underpasses_in_the_line_to_the_kits_tier_only() {
    let mut g = Game::new(7, 2);
    let pieces = kit_line_with_underpass(&mut g);
    stock(&mut g, &ALL_KITS, 0);
    let hit = RayHit { block: IVec3::new(0, 70, 0), normal: IVec3::ZERO, id: BELT };
    g.target = Some(hit);
    g.body_mut().input.sprint = true;
    g.update_belt_line();
    assert!(g.line.aim.label.contains("8 belts + 1 underpass"), "{}", g.line.aim.label);
    assert!(g.line.aim.label.contains("12 × "), "an underpass takes two kits: {}", g.line.aim.label);
    hold(&mut g, hit);
    let tiers: Vec<u8> = pieces.iter().map(|&p| g.sim.factory.tiered_at(p).unwrap().1).collect();
    assert_eq!(tiers, [1; 10], "every piece of the line, underpasses too, at Mk2 and no higher");
    assert_eq!(g.item_total(GREEN_KIT.0), 40 - 12);
    assert_eq!(g.item_total(item::BLUE_KIT.0), 40, "no blue kit spent");
}

#[test]
fn holding_the_button_on_an_underpass_raises_it_one_tier() {
    let mut g = Game::new(7, 2);
    kit_line_with_underpass(&mut g);
    stock(&mut g, &ALL_KITS, 0);
    let pass = IVec3::new(6, 70, 0);
    hold(&mut g, RayHit { block: pass, normal: IVec3::ZERO, id: UNDERPASS_IN });
    g.using = false;
    g.update_belt_line();
    g.run_ticks(30);
    assert_eq!(g.sim.factory.tiered_at(pass), Some((UNDERPASS_IN, 1)), "a green kit makes Mk2, not Mk4");
    assert_eq!(g.item_total(item::BLUE_KIT.0) + g.item_total(item::VIOLET_KIT.0), 80);
}

#[test]
fn without_shift_a_click_upgrades_only_the_dragged_belts() {
    let mut g = Game::new(7, 2);
    kit_line(&mut g, 4);
    stock(&mut g, &[(0, GREEN_KIT, 9)], 0);
    g.target = Some(RayHit { block: IVec3::new(1, 70, 0), normal: IVec3::ZERO, id: BELT });
    g.using = true;
    g.update_belt_line();
    g.using = false;
    g.update_belt_line();
    g.run_ticks(30);
    let tiers: Vec<u8> = (0..4).map(|x| g.sim.factory.belt_at(IVec3::new(x, 70, 0)).tier).collect();
    assert_eq!(tiers, [0, 1, 0, 0]);
}

/// A cliff: ground at height 10 for x < 4 and `high` from x = 4 on.
fn cliff(high: i32) -> impl Fn(i32, i32) -> i32 {
    move |x, _| if x >= 4 { high } else { 10 }
}

#[test]
fn with_lifts_in_hand_a_line_climbs_a_cliff_on_a_lift_column() {
    let (start, end) = (IVec3::new(0, 10, 0), IVec3::new(8, 13, 0));
    let cells = plan(terrain(cliff(13), &[]), start, end, NORTH, 10);
    let at = |x: i32, y: i32| cells.iter().find(|c| c.pos == IVec3::new(x, y, 0)).copied();
    for y in 10..13 {
        let lift = at(3, y).unwrap();
        assert_eq!((lift.piece, lift.shape, lift.dir), (Piece::Lift, Shape::Lift, EAST), "a lift at y {y}");
    }
    assert!((4..=8).all(|x| at(x, 13).is_some_and(|c| c.piece == Piece::Belt)), "on along the top: {cells:?}");
    assert_eq!(cells.len(), 3 + 3 + 5);
    // Too few lifts for the height: the line stops at the cliff as it did before lifts.
    let (cells, blocked) = super::plan(terrain(cliff(13), &[]), start, end, NORTH, 2);
    assert_eq!((cells.len(), blocked), (4, Some(IVec3::new(4, 10, 0))));
}

#[test]
fn with_lifts_in_hand_a_line_goes_down_a_cliff_towards_a_lower_end() {
    // Ground at 13 up to x = 3, at 10 from x = 4: dragging from the top towards the foot.
    let low = |x: i32, _: i32| if x >= 4 { 10 } else { 13 };
    let cells = plan(terrain(low, &[]), IVec3::new(0, 13, 0), IVec3::new(8, 10, 0), NORTH, 10);
    let drops: Vec<_> = cells.iter().filter(|c| c.piece == Piece::Lift).map(|c| (c.pos.x, c.pos.y, c.shape)).collect();
    assert_eq!(drops, [(4, 12, Shape::Drop), (4, 11, Shape::Drop), (4, 10, Shape::Drop)]);
    assert!((5..=8).all(|x| cells.iter().any(|c| c.pos == IVec3::new(x, 10, 0))), "on along the foot");
    // Towards an end level with the top, the line stays level over the drop, as before.
    let level = plan(terrain(low, &[]), IVec3::new(0, 13, 0), IVec3::new(8, 13, 0), NORTH, 10);
    assert!(level.iter().all(|c| c.pos.y == 13 && c.piece == Piece::Belt));
}

#[test]
fn a_line_dragged_down_a_cliff_builds_drops_that_the_factory_turns_downwards() {
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    belt_test_slab(&mut g);
    // A ledge three blocks over the slab for x < 2 (row z = 0).
    for x in -2..2 {
        for y in 201..204 {
            g.sim.world.set_block(IVec3::new(x, y, 0), STONE);
        }
    }
    g.teleport(3.5, 202.0, 2.5);
    stock(&mut g, &[(0, BELT.into(), 10), (1, ItemId::block(block::LIFT), 5)], 0);
    let (start, end) = (IVec3::new(-2, 204, 0), IVec3::new(4, 201, 0));
    g.line.start = Some((start, EAST));
    let lifts = g.inventory().count(ItemId::block(block::LIFT)) as usize;
    g.line.cells = super::plan(|p| g.sim.world.get_block(p), start, end, EAST, lifts).0;
    assert!(g.belt_line_label().contains("3 lifts"), "{}", g.belt_line_label());
    let planned = g.line.cells.clone();
    g.queue_build(&planned, false);
    for _ in 0..60 {
        g.update(1.0 / 60.0);
    }
    let f = &g.sim.factory;
    for y in 201..204 {
        assert_eq!(f.belt_at(IVec3::new(2, y, 0)).shape, Shape::Drop, "a drop at y {y}");
    }
    assert_eq!((g.item_total(BELT), g.item_total(ItemId::block(block::LIFT).0)), (4, 2));
    assert!(f.describe(IVec3::new(2, 202, 0)).unwrap().contains("lowering items down"));
}

#[test]
fn dragging_belts_up_and_down_a_wall_plans_a_vertical_lift_column() {
    // A tall wall at x = 4, y = 10..=15.
    let wall = |x: i32, _: i32| if x >= 4 { 16 } else { 10 };
    // Dragging UP the wall from y = 10 to y = 14 facing EAST (into the wall).
    let up = plan(terrain(wall, &[]), IVec3::new(3, 10, 0), IVec3::new(3, 14, 0), EAST, 10);
    assert_eq!(positions(&up), [(3, 10, 0), (3, 11, 0), (3, 12, 0), (3, 13, 0), (3, 14, 0)]);
    assert!(up.iter().all(|c| c.piece == Piece::Lift && c.shape == Shape::Lift && c.dir == EAST && !c.short));
    // Slight horizontal drift along the wall still snaps to the vertical lift column.
    let drifted = plan(terrain(wall, &[]), IVec3::new(3, 10, 0), IVec3::new(3, 14, 1), EAST, 10);
    assert_eq!(drifted, up);
    // Dragging DOWN the wall from y = 14 to y = 10 facing EAST (looking at the wall) faces drops AWAY (WEST).
    let down = plan(terrain(wall, &[]), IVec3::new(3, 14, 0), IVec3::new(3, 10, 0), EAST, 10);
    assert_eq!(positions(&down), [(3, 14, 0), (3, 13, 0), (3, 12, 0), (3, 11, 0), (3, 10, 0)]);
    assert!(down.iter().all(|c| c.piece == Piece::Lift && c.shape == Shape::Drop && c.dir == 3 && !c.short));
    // Short on lifts: first 2 are affordable, remaining 3 are marked short.
    let short = plan(terrain(wall, &[]), IVec3::new(3, 10, 0), IVec3::new(3, 14, 0), EAST, 2);
    let shorts: Vec<bool> = short.iter().map(|c| c.short).collect();
    assert_eq!(shorts, [false, false, true, true, true]);
    // Starting on flat ground and dragging into the wall and then up its face climbs on lifts.
    let approach = plan(terrain(wall, &[]), IVec3::new(0, 10, 0), IVec3::new(3, 13, 0), NORTH, 10);
    assert_eq!(
        positions(&approach),
        [(0, 10, 0), (1, 10, 0), (2, 10, 0), (3, 10, 0), (3, 11, 0), (3, 12, 0), (3, 13, 0)]
    );
    assert!(approach[..3].iter().all(|c| c.piece == Piece::Belt && c.dir == EAST));
    assert!(approach[3..]
        .iter()
        .all(|c| c.piece == Piece::Lift && c.shape == Shape::Lift && c.dir == EAST && !c.short));
}

#[test]
fn dragging_a_mk2_belt_line_down_a_cliff_uses_mk2_lifts_from_stock() {
    use crate::block::FAST_BELT;
    use crate::item::LIFT_MK2;
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    belt_test_slab(&mut g);
    for x in -2..2 {
        for y in 201..204 {
            g.sim.world.set_block(IVec3::new(x, y, 0), STONE);
        }
    }
    g.teleport(3.5, 202.0, 2.5);
    stock(&mut g, &[(0, ItemId::block(FAST_BELT), 10), (1, LIFT_MK2, 5)], 0);
    let (start, end) = (IVec3::new(-2, 204, 0), IVec3::new(4, 201, 0));
    g.line.start = Some((start, EAST));
    let lifts = g.stocked_lifts(ItemId::block(FAST_BELT));
    g.line.cells = super::plan(|p| g.sim.world.get_block(p), start, end, EAST, lifts).0;
    g.assign_passes();
    let planned = g.line.cells.clone();
    g.queue_build(&planned, false);
    for _ in 0..60 {
        g.update(1.0 / 60.0);
    }
    let f = &g.sim.factory;
    for y in 201..204 {
        assert_eq!(f.tiered_at(IVec3::new(2, y, 0)), Some((block::LIFT, 1)), "Mk2 drop at y {y}");
    }
    assert_eq!(g.item_total(LIFT_MK2.0), 2);
}

#[test]
fn a_straight_belt_line_never_drops_segments_across_hotbar_auto_refill_boundaries() {
    // Regression: when a hotbar stack has 1 or 2 belts left (not a multiple of BUILD_PER_TICK = 3) and a
    // backpack stack refills it mid-tick, the next 1-2 placements in the same tick must still land with zero gaps.
    for stacks in [
        vec![(2usize, ItemId::block(BELT), 1u32), (20, ItemId::block(BELT), 10)],
        vec![(2, ItemId::block(BELT), 2), (20, ItemId::block(BELT), 10)],
        vec![(2, ItemId::block(BELT), 1), (0, ItemId::block(BELT), 1), (20, ItemId::block(BELT), 10)],
        vec![(2, ItemId::block(BELT), 1), (20, ItemId::block(BELT), 1), (21, ItemId::block(BELT), 10)],
    ] {
        let mut g = Game::new(2024, 3);
        run_until_ready(&mut g);
        belt_test_slab(&mut g);
        stock(&mut g, &stacks, 2);
        let (start, end) = (IVec3::new(-2, 201, 0), IVec3::new(5, 201, 0));
        let cells = super::plan(|p| g.sim.world.get_block(p), start, end, EAST, 0).0;
        assert_eq!(cells.len(), 8);
        g.queue_build(&cells, false);
        for _ in 0..30 {
            g.update(1.0 / 60.0);
        }
        for x in -2..=5 {
            assert_eq!(
                g.sim.world.get_block(IVec3::new(x, 201, 0)),
                Some(BELT),
                "missing belt at x={x} for stacks {stacks:?}"
            );
        }
        assert_eq!(g.sim.factory.count(factory::Kind::Belt), 8, "all 8 belts placed for {stacks:?}");
    }
}

#[test]
fn dragging_from_surface_into_a_deep_hole_builds_belts_and_drops_not_a_rotated_lift() {
    // Surface at y = 10, 1x1 hole at (4, 0) down to floor at y = 4.
    let hole = |x: i32, z: i32| if x == 4 && z == 0 { 4 } else { 10 };
    // Starting 1 cell or 3 cells before the hole (|dy| > horiz) must lay belts to the lip then drop in.
    for start_x in [3, 1] {
        let cells = plan(terrain(hole, &[]), IVec3::new(start_x, 10, 0), IVec3::new(4, 4, 0), NORTH, 10);
        let belts: Vec<_> =
            cells.iter().filter(|c| c.piece == Piece::Belt).map(|c| (c.pos.x, c.pos.y, c.dir)).collect();
        let drops: Vec<_> =
            cells.iter().filter(|c| c.piece == Piece::Lift).map(|c| (c.pos.x, c.pos.y, c.dir, c.shape)).collect();
        assert_eq!(belts, (start_x..=3).map(|x| (x, 10, EAST)).collect::<Vec<_>>(), "start_x={start_x}");
        assert_eq!(drops, (4..=9).rev().map(|y| (4, y, EAST, Shape::Drop)).collect::<Vec<_>>(), "start_x={start_x}");
    }
    // Aiming at the top wall block (1 below surface) of a deep hole still drops to its floor.
    let top_aim = plan(terrain(hole, &[]), IVec3::new(2, 10, 0), IVec3::new(4, 9, 0), NORTH, 10);
    let drops: Vec<_> = top_aim.iter().filter(|c| c.piece == Piece::Lift).map(|c| (c.pos.x, c.pos.y)).collect();
    assert_eq!(drops, [(4, 9), (4, 8), (4, 7), (4, 6), (4, 5), (4, 4)]);
    // A 1-block terrain step down stays a down ramp, never a lift.
    let step = |x: i32, _: i32| if x >= 4 { 9 } else { 10 };
    let ramp = plan(terrain(step, &[]), IVec3::new(2, 10, 0), IVec3::new(4, 9, 0), NORTH, 10);
    assert!(ramp.iter().all(|c| c.piece == Piece::Belt));
    assert_eq!(ramp.last().unwrap().shape, Shape::Down);
}

#[test]
fn dragging_down_a_tunnel_wall_builds_drops_facing_away_from_the_wall_without_a_top_belt() {
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    belt_test_slab(&mut g);
    // A north wall at z = -1, y = 201..=206; no belt at the top.
    for y in 201..=206 {
        g.sim.world.set_block(IVec3::new(0, y, -1), STONE);
    }
    stock(&mut g, &[(0, BELT.into(), 10), (1, ItemId::block(block::LIFT), 10)], 0);
    let (start, end) = (IVec3::new(0, 206, 0), IVec3::new(0, 201, 0));
    let ctx = path::Context { start_wall: Some(NORTH), belt_dir: &|_| None, lift_at: &|_| None };
    let lifts = g.stocked_lifts(BELT.into());
    g.line.cells = path::plan_with(|p| g.sim.world.get_block(p), &ctx, start, end, EAST, lifts).0;
    g.assign_passes();
    // Clicked the north wall while facing east: mounts flush against the north wall, facing south (away from it).
    assert_eq!(g.line.cells.len(), 6);
    assert!(g.line.cells.iter().all(|c| c.piece == Piece::Lift && c.shape == Shape::Drop && c.dir == SOUTH));
    let planned = g.line.cells.clone();
    g.queue_build(&planned, false);
    for _ in 0..60 {
        g.update(1.0 / 60.0);
    }
    for y in 201..=206 {
        let b = g.sim.factory.belt_at(IVec3::new(0, y, 0));
        assert_eq!((b.shape, b.dir), (Shape::Drop, SOUTH), "built lift at y {y} must stay a south drop");
    }
    let desc = g.sim.factory.describe(IVec3::new(0, 203, 0)).unwrap();
    assert!(desc.contains("lowering items down") && !desc.contains(", lowering"), "clean HUD chip: {desc}");
}

#[test]
fn dragging_down_from_an_existing_belt_at_a_hole_lip_connects_the_drop_column() {
    // Surface at y = 10, shaft at (4, 0) down to y = 4, tunnel going east at y = 4 from x = 5..=6.
    let block = |p: IVec3| -> Option<BlockId> {
        let air = p.y >= 10
            || (p.x == 4 && p.z == 0 && (4..10).contains(&p.y))
            || ((5..=6).contains(&p.x) && p.z == 0 && p.y == 4);
        Some(if air { AIR } else { STONE })
    };
    let belt_dir = |p: IVec3| (p == IVec3::new(3, 10, 0)).then_some(EAST);
    let lift_at = |_: IVec3| None;
    // 1. Clicking ahead of the existing belt at (4, 10, 0) and dragging down leaves (4, 10, 0) open for the lip.
    let ctx = path::Context { start_wall: Some(3), belt_dir: &belt_dir, lift_at: &lift_at };
    let down = path::plan_with(block, &ctx, IVec3::new(4, 10, 0), IVec3::new(4, 4, 0), NORTH, 10).0;
    assert_eq!(positions(&down), (4..=9).rev().map(|y| (4, y, 0)).collect::<Vec<_>>());
    assert!(down.iter().all(|c| c.piece == Piece::Lift && c.shape == Shape::Drop && c.dir == EAST));
    // 2. Clicking the far wall inside the hole at (4, 9, 0) still aligns with the feeder belt over the top.
    let far = path::Context { start_wall: Some(EAST), belt_dir: &belt_dir, lift_at: &lift_at };
    let inside = path::plan_with(block, &far, IVec3::new(4, 9, 0), IVec3::new(4, 4, 0), EAST, 10).0;
    assert_eq!(inside, down);
    // 3. Starting at (4, 10, 0) and dragging into the tunnel at (6, 4, 0) drops at x = 4 then continues east.
    let into_tunnel = path::plan_with(block, &ctx, IVec3::new(4, 10, 0), IVec3::new(6, 4, 0), EAST, 10).0;
    let drops: Vec<_> =
        into_tunnel.iter().filter(|c| c.piece == Piece::Lift).map(|c| (c.pos.x, c.pos.y, c.dir)).collect();
    let floor: Vec<_> =
        into_tunnel.iter().filter(|c| c.piece == Piece::Belt).map(|c| (c.pos.x, c.pos.y, c.dir)).collect();
    assert_eq!(drops, (4..=9).rev().map(|y| (4, y, EAST)).collect::<Vec<_>>());
    assert_eq!(floor, [(5, 4, EAST), (6, 4, EAST)]);
}

#[test]
fn dragging_along_a_tunnel_and_up_an_end_wall_climbs_the_end_wall_not_a_side_wall() {
    // 1-wide tunnel along z = 0 (walls at z = -1, z = 1, and east end wall at x = 4).
    let block = |p: IVec3| -> Option<BlockId> {
        let air = p.z == 0 && p.x <= 3 && p.y >= 10;
        Some(if air { AIR } else { STONE })
    };
    let cells = plan(block, IVec3::new(2, 10, 0), IVec3::new(3, 14, 0), EAST, 10);
    assert_eq!(cells[0], LineCell::belt(IVec3::new(2, 10, 0), EAST, Shape::Flat));
    let lifts: Vec<_> = cells[1..].iter().map(|c| (c.pos.x, c.pos.y, c.dir, c.shape)).collect();
    assert_eq!(lifts, (10..=14).map(|y| (3, y, EAST, Shape::Lift)).collect::<Vec<_>>());
}

#[test]
fn ghost_mode_drag_down_a_wall_plants_and_builds_downward_drops_with_one_lift_in_pack() {
    let mut g = Game::new(2024, 3);
    run_until_ready(&mut g);
    belt_test_slab(&mut g);
    for (t, tech) in crate::research::TECHS.iter().enumerate() {
        (0..tech.units).for_each(|_| g.sim.factory.research.add_unit(t as u8));
    }
    for y in 201..=205 {
        g.sim.world.set_block(IVec3::new(0, y, -1), STONE);
    }
    stock(&mut g, &[(0, BELT.into(), 1), (1, ItemId::block(block::LIFT), 1)], 0);
    g.toggle_ghost_mode();
    let ctx = path::Context { start_wall: Some(NORTH), belt_dir: &|_| None, lift_at: &|_| None };
    let lifts = g.stocked_lifts(BELT.into());
    g.line.cells =
        path::plan_with(|p| g.sim.world.get_block(p), &ctx, IVec3::new(0, 205, 0), IVec3::new(0, 201, 0), NORTH, lifts)
            .0;
    g.assign_passes();
    assert!(g.line.cells.iter().all(|c| !c.short), "ghost mode needs only one lift in pack");
    let planned = g.line.cells.clone();
    g.queue_ghosts(&planned);
    g.run_ticks(30);
    assert_eq!(g.sim.ghosts.len(), 5);
    stock(&mut g, &[(0, BELT.into(), 1), (1, ItemId::block(block::LIFT), 5)], 0);
    for y in 201..=205 {
        let p = IVec3::new(0, y, 0);
        assert_eq!(g.sim.ghosts.at(p, block::LIFT).unwrap().facing, SOUTH | factory::LIFT_DROP);
        g.act(Action::BuildGhost { pos: p });
    }
    g.run_ticks(10);
    for y in 201..=205 {
        let b = g.sim.factory.belt_at(IVec3::new(0, y, 0));
        assert_eq!((b.shape, b.dir), (Shape::Drop, SOUTH));
    }
}
