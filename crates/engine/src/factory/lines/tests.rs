//! Lines as drawn (`lines.rs`): a power line is one unbroken round cable in its grid's skin.

use std::f64::consts::FRAC_PI_2;

use super::*;
use crate::factory::render::is_round;

/// Each round piece of a power line starts where the last ended, however steep the span, and all of it is the thin
/// cable in the skin of its grid's colour.
#[test]
fn a_power_line_is_one_round_unbroken_cable_in_its_grids_skin() {
    let (a, b) = (Vec3::new(0.5, 2.0, 0.5), Vec3::new(6.5, 40.0, -3.5));
    let mut out = Vec::new();
    power_line(&mut out, a, b, tex::GRID_FIRST + 2);
    // A round body laid along its length is pitched a quarter turn past its climb, its length the middle size.
    let ends = |p: &[f32]| {
        let (yaw, climb, half) = (p[3] as f64, p[PITCH] as f64 - FRAC_PI_2, f64::from(p[5] - LINE_THICK) / 2.0);
        let dir = Vec3::new(yaw.sin() * climb.cos(), climb.sin(), -yaw.cos() * climb.cos()) * half;
        let c = Vec3::new(p[0] as f64, p[1] as f64, p[2] as f64);
        (c - dir, c + dir)
    };
    let pieces: Vec<_> = out.chunks(INSTANCE_FLOATS).map(ends).collect();
    assert!(pieces.len() > 4);
    let near = |p: Vec3, q: Vec3| (p - q).length() < 0.01;
    assert!(near(pieces[0].0, a) && near(pieces[pieces.len() - 1].1, b));
    for w in pieces.windows(2) {
        assert!(near(w[0].1, w[1].0), "{:?} then {:?}", w[0].1, w[1].0);
    }
    for p in out.chunks(INSTANCE_FLOATS) {
        assert!(is_round(p));
        assert_eq!([p[4], p[6]], [LINE_THICK; 2]);
        assert_eq!(p[8] as u16, tex::CABLE_FIRST + 2);
    }
}

/// The art pack paints the skins at these layers (`tools/art/registry.py`, `CABLES`): appended, so they never move.
#[test]
fn the_cable_skins_sit_where_the_art_pack_paints_them() {
    assert_eq!(tex::CABLE_FIRST, 625);
    assert_eq!(tex::LOOKS_FIRST, 631);
}
