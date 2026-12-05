use super::super::tests::{aim_at, build};
use super::*;
use crate::block::BELT;
use std::f64::consts::FRAC_PI_2;

/// A player in ghost mode beside a row of 3 belts, one more 3 cells under the middle one and one 4 cells over it (too
/// far up for the box to grow over by itself).
fn beside_a_tall_group() -> (Game, IVec3) {
    let mut g = Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    g.sim.factory.research.finish("Assembly");
    let base = g.body().eye().floor() + IVec3::new(3, 3, 3);
    for at in [(0, 0), (1, 0), (2, 0), (1, -3), (1, 4)] {
        build(&mut g.sim, BELT, base + IVec3::new(at.0, at.1, 0), 1);
    }
    g.run_ticks(1);
    g.toggle_ghost_mode();
    (g, base)
}

/// Z at `a`, then Z down at `b` and kept down.
fn hold_box_from(g: &mut Game, a: IVec3, b: IVec3) {
    aim_at(g, a);
    g.mark_blueprint_corner(false);
    aim_at(g, b);
    g.mark_blueprint_corner(false);
    g.set_marking(true);
}

fn look(g: &mut Game, pitch: f64, yaw: f64) {
    let body = g.body_mut();
    (body.pitch, body.yaw) = (pitch, yaw);
}

#[test]
fn held_z_lets_the_wheel_take_what_no_aim_reaches() {
    let (mut g, base) = beside_a_tall_group();
    hold_box_from(&mut g, base, base + IVec3::new(2, 0, 0));
    assert!(g.library.list.is_empty(), "nothing is copied while Z is down");
    look(&mut g, -1.4, 0.0);
    for _ in 0..3 {
        assert!(g.resize_box(-1), "forward pushes the bottom down");
    }
    look(&mut g, 1.4, 0.0);
    for _ in 0..4 {
        g.resize_box(-1);
    }
    look(&mut g, 0.0, FRAC_PI_2);
    g.resize_box(1); // back pulls the east side in: the last belt of the row is left out
    g.update_plans();
    assert_eq!(g.blueprint_label().unwrap(), "4 pieces · 2 × 8 × 1");
    let boxes = g.blueprint_boxes();
    let east = base.x + 2; // the face past the last cell
    let lit = [east, base.y - 3, base.z, east, base.y + 4, base.z, LIT | 1 << FLAT_SHIFT];
    assert_eq!(boxes[7..14], lit, "the east side is lit, flat");

    g.set_marking(false);
    let bp = &g.library.list[g.library.held.expect("copied on letting go")];
    assert_eq!((bp.entries.len(), bp.size), (4, IVec3::new(2, 8, 1)));
    assert_eq!((g.library.selection, g.library.sizing), (None, None));
}

#[test]
fn the_box_never_gets_thinner_than_a_cell_or_wider_than_a_blueprint() {
    let (mut g, base) = beside_a_tall_group();
    hold_box_from(&mut g, base, base);
    look(&mut g, -1.4, 0.0);
    g.resize_box(1);
    assert_eq!(g.library.selection, Some((base, base)), "the bottom cannot pass the top");
    look(&mut g, 1.4, 0.0);
    for _ in 0..MAX_SPAN + 5 {
        g.resize_box(-1);
    }
    let (lo, hi) = g.library.selection.unwrap();
    assert_eq!(hi.y - lo.y + 1, MAX_SPAN);
}

#[test]
fn the_wheel_picks_a_slot_unless_z_holds_a_box() {
    let (mut g, base) = beside_a_tall_group();
    aim_at(&mut g, base);
    g.mark_blueprint_corner(false);
    assert!(!g.resize_box(-1), "one corner: the box follows the aim, the wheel is the hotbar's");
    aim_at(&mut g, base + IVec3::new(2, 0, 0));
    g.mark_blueprint_corner(false);
    assert!(g.resize_box(-1));
    g.set_marking(false);
    assert_eq!(g.library.list.len(), 1, "a tap copies, as ever");
    assert!(!g.resize_box(-1), "a blueprint in hand: the hotbar's again");
    g.library.held = None;

    hold_box_from(&mut g, base, base + IVec3::new(2, 0, 0));
    g.toggle_ghost_mode();
    g.set_marking(false);
    assert_eq!((g.library.list.len(), g.library.sizing), (1, None), "B while Z is down copies nothing");
}

#[test]
fn a_tap_flashes_nothing_and_a_hold_shows_the_resize_soon() {
    let (mut g, base) = beside_a_tall_group();
    hold_box_from(&mut g, base, base + IVec3::new(2, 0, 0));
    assert_eq!((g.ghost_stage_now(), g.blueprint_boxes().len()), (1, 7), "just pressed: as before the press");
    g.run_ticks(SHOW as u32);
    assert_eq!((g.ghost_stage_now(), g.blueprint_boxes().len()), (5, 14), "held: the resize rows and the lit side");
    g.set_marking(false);
    g.library.held = None;
    hold_box_from(&mut g, base, base + IVec3::new(2, 0, 0));
    assert_eq!(g.ghost_stage_now(), 1);
    g.resize_box(-1);
    assert_eq!(g.ghost_stage_now(), 5, "a wheel step shows it at once");
}

#[test]
fn ctrl_z_clears_a_marked_corner_before_any_plan() {
    let (mut g, base) = beside_a_tall_group();
    aim_at(&mut g, base);
    g.mark_blueprint_corner(false);
    assert_eq!(g.undo_blueprint(), "", "the corner just goes");
    assert_eq!((g.library.corner, g.ghost_stage_now()), (None, 0));
    assert_eq!(g.undo_blueprint(), "Nothing to undo", "then it is the plans' undo again");
}
