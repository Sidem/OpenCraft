//! The rod in the hand: raised at rest, drawn back and whipped ahead on a cast, low while the line is out, bent hard by
//! a fish; the line leaves and comes home; the first-person tip never leaves the body.

use super::*;
use crate::avatars::motion::Motion;
use crate::avatars::{model, view_hand};
use crate::item::FISHING_ROD;
use crate::math::IVec3;
use crate::player::HALF_WIDTH;

const DT: f64 = 1.0 / 60.0;
const CAST: Cast = Cast { pos: IVec3::new(3, 60, -9), bite: Some(400) };

/// Runs `m` from tick `from` for `ticks` with the line out or in, calling `each` after every step.
fn run(m: &mut Motion, cast: Option<Cast>, from: u64, ticks: u64, mut each: impl FnMut(&Motion)) {
    for tick in from..from + ticks {
        m.rod.advance(true, cast, tick, DT);
        each(m);
    }
}

#[test]
fn a_cast_draws_back_and_whips_ahead_and_the_line_flies_out_and_comes_home() {
    let mut m = Motion::default();
    run(&mut m, None, 0, 60, |_| {});
    assert!(matches!(m.rod.line(), Line::Hanging) && m.rod.pose().lean.abs() < 0.01, "at rest");

    let (mut back, mut ahead, mut furthest) = (0.0f64, 0.0f64, 0.0f64);
    run(&mut m, Some(CAST), 60, 60, |m| {
        (back, ahead) = (back.max(m.rod.pose().lean), ahead.min(m.rod.pose().lean));
        if let Line::Out { out, .. } = m.rod.line() {
            assert!(out >= furthest && back > 0.6, "the float flies once the rod was drawn back");
            furthest = out;
        }
    });
    assert!(back > 0.7 && ahead < -0.5, "a wide cast: {back} {ahead}");
    assert_eq!(furthest, 1.0, "the float is on the water");

    let calm = m.rod.pose().bend;
    let mut tug = 0.0f64;
    run(&mut m, Some(CAST), 400, 60, |m| tug = tug.max(m.rod.pose().bend));
    assert!(tug > calm + 0.4, "a bite shows on the rod: {calm} {tug}");

    let (mut load, mut raised, mut turns) = (0.0f64, 0.0f64, 0.0f64);
    run(&mut m, None, 461, 60, |m| {
        load = load.max(m.rod.pose().bend);
        raised = raised.max(m.rod.pose().lean);
        turns = turns.max(m.rod.pose().crank);
    });
    assert!(load > 0.8 && raised > 0.25 && turns > TAU, "pulled up, bent and reeled: {load} {raised} {turns}");
    assert!(matches!(m.rod.line(), Line::Hanging) && m.rod.act == Act::Idle);
}

#[test]
fn only_a_reel_on_the_bite_brings_a_fish_up() {
    for (reeled, want) in [(300, false), (430, true), (600, false)] {
        let mut m = Motion::default();
        run(&mut m, Some(CAST), reeled - 80, 80, |_| {});
        let mut fish = false;
        run(&mut m, None, reeled, 30, |m| fish |= matches!(m.rod.line(), Line::Out { fish: true, .. }));
        assert_eq!(fish, want, "reeled at {reeled}");
    }
}

#[test]
fn the_first_person_rod_stays_inside_the_body_and_an_avatars_tip_is_high_ahead() {
    for pitch in [-1.5, -0.8, 0.0, 0.5, 0.9, 1.5] {
        let mut m = Motion::default();
        let mut check = |m: &Motion| {
            let mut out = Vec::new();
            let tip = view_hand::push_view_hand(&mut out, 0.0, pitch, m, FISHING_ROD).0.expect("a tip").tip;
            let r = (tip.x * tip.x + tip.z * tip.z).sqrt();
            assert!(r < HALF_WIDTH && tip.y < 0.18, "the tip leaves the body at pitch {pitch}: {tip:?}");
        };
        check(&m);
        run(&mut m, Some(CAST), 0, 70, &mut check);
        run(&mut m, Some(CAST), 400, 40, &mut check);
        run(&mut m, None, 441, 60, &mut check);
    }
    let (mut out, mut skins, mut muzzle) = (Vec::new(), Vec::new(), None);
    let outfit = crate::avatars::worn::Outfit::bare([FISHING_ROD, ItemId::NONE]);
    let at = Vec3::new(0.0, 0.0, -5.0);
    model::push_avatar_muzzle(
        &mut out,
        &mut skins,
        at,
        0.0,
        0.0,
        &Motion::default(),
        &outfit,
        0xf0,
        &mut muzzle,
        &mut Vec::new(),
    );
    let tip = muzzle.expect("a tip").tip - at;
    assert!(tip.y > 1.4 && tip.z < -0.6, "carried tip up and ahead: {tip:?}");
}
