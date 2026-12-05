use super::super::tests::{aim_at, build};
use super::*;
use crate::block::{BELT, STORAGE};

/// A player in ghost mode beside a row of 4 belts, a box and 30 more belts.
fn beside_a_row() -> (Game, IVec3) {
    let mut g = Game::new(2024, 3);
    crate::tests::run_until_ready(&mut g);
    g.sim.factory.research.finish("Assembly");
    let base = g.body().eye().floor() + IVec3::new(3, 3, 3);
    for x in 0..35 {
        build(&mut g.sim, if x == 4 { STORAGE } else { BELT }, base + IVec3::new(x, 0, 0), 1);
    }
    g.run_ticks(1);
    g.toggle_ghost_mode();
    (g, base)
}

/// Z down on `at` for `ticks`.
fn hold(g: &mut Game, at: IVec3, ticks: u32) {
    aim_at(g, at);
    g.mark_blueprint_corner(false);
    for _ in 0..ticks {
        g.hold_line(true);
        g.run_ticks(1);
    }
    g.hold_line(true);
}

#[test]
fn holding_z_takes_the_line_as_far_as_it_is_held() {
    let (mut g, base) = beside_a_row();
    hold(&mut g, base + IVec3::new(4, 0, 0), 25);
    let first = g.library.line.taken;
    assert!((2..8).contains(&first), "a few pieces at first: {first}");
    assert_eq!((g.ghost_stage_now(), g.library.corner), (4, None), "no corner any more");
    assert_eq!(g.blueprint_label().unwrap(), format!("{first} pieces"));
    assert_eq!(g.blueprint_boxes().len(), 7, "one gold box round a straight row");
    for _ in 0..60 {
        g.hold_line(true);
        g.run_ticks(1);
    }
    assert!(g.library.line.taken > first + 4, "more the longer it is held");
    let taken = g.library.line.taken;
    g.hold_line(false);
    let held = g.library.held.expect("copied into the hand");
    assert_eq!(g.library.list[held].entries.len(), taken, "what glowed is what is copied");
    assert_eq!(g.library.line.taken, 0);
}

#[test]
fn a_tap_stays_a_corner_and_leaving_ghost_mode_copies_nothing() {
    let (mut g, base) = beside_a_row();
    hold(&mut g, base, 10);
    g.hold_line(false);
    assert!(g.library.corner.is_some() && g.library.list.is_empty(), "a tap marks a corner");
    g.library.corner = None;
    hold(&mut g, base, 60);
    assert!(g.library.line.taken > 0);
    g.toggle_ghost_mode();
    g.hold_line(true);
    assert!(g.library.list.is_empty() && g.blueprint_boxes().is_empty(), "dropped");
}
