//! Ore washing (Milestone 10): washed iron, copper and bauxite (clean, rounded pebbles, brighter than the jagged
//! crushed ore they come from), tailings (a grey-brown wet gravel block) and the washer's plating and deck.
//! Placeholder looks until the art pass (`docs/ART_HANDOVER.md`).
//! To add a washed ore: a `tex` layer in the range `pixel` matches and its colour here.

use crate::block::tex;

use super::{n, rgb, smooth};

pub fn pixel(layer: u16, x: i32, y: i32) -> [u8; 4] {
    match layer {
        tex::WASHED_IRON => washed(x, y, [190.0, 194.0, 208.0]),
        tex::WASHED_COPPER => washed(x, y, [226.0, 140.0, 96.0]),
        tex::WASHED_BAUXITE => washed(x, y, [226.0, 150.0, 120.0]),
        tex::TAILINGS => tailings(x, y),
        tex::WASHER_SIDE => washer_side(x, y),
        _ => washer_top(x, y),
    }
}

/// Smooth pebbles of `c` with a pale wet glint on some and dark gaps between them.
fn washed(x: i32, y: i32, c: [f64; 3]) -> [u8; 4] {
    let bit = smooth(521, x, y, 4);
    if bit < 0.3 {
        return rgb([c[0] * 0.45, c[1] * 0.45, c[2] * 0.45], 1.0);
    }
    let glint = if n(522, x, y) > 0.9 { 1.25 } else { 1.0 };
    rgb(c, (0.85 + 0.3 * bit) * glint)
}

/// Wet grey-brown gravel with darker silt patches.
fn tailings(x: i32, y: i32) -> [u8; 4] {
    let silt = smooth(523, x, y, 8);
    let base = if silt > 0.55 { [92.0, 84.0, 76.0] } else { [128.0, 120.0, 108.0] };
    rgb(base, 0.8 + 0.3 * n(524, x, y) + 0.1 * smooth(525, x, y, 4))
}

/// Marine-teal riveted settling tank wall with a circular porthole sight-glass showing wash water and bronze rivets.
fn washer_side(x: i32, y: i32) -> [u8; 4] {
    if x == 0 || y == 0 || x == 15 || y == 15 {
        return rgb([42.0, 50.0, 62.0], 0.95);
    }
    let r2 = (x - 8) * (x - 8) + (y - 7) * (y - 7);
    if r2 <= 22 && r2 > 14 {
        return rgb([174.0, 126.0, 56.0], 0.96);
    }
    if r2 <= 14 {
        let wave = if y >= 7 { [54.0, 148.0, 214.0] } else { [28.0, 56.0, 74.0] };
        return rgb(wave, 0.90 + 0.16 * n(527, x, y));
    }
    if y >= 13 {
        return rgb([68.0, 78.0, 92.0], 0.92 + 0.1 * n(526, x, y));
    }
    rgb([52.0, 118.0, 124.0], 0.88 + 0.14 * n(528, x, y) + 0.08 * smooth(529, x, y, 4))
}

/// Perforated stainless-steel rotary trommel screen drum with dewatering slots over dark wet interior and bronze bands.
fn washer_top(x: i32, y: i32) -> [u8; 4] {
    if y <= 1 || y >= 14 {
        return rgb([166.0, 122.0, 56.0], 0.95);
    }
    let hole = (x + (y / 3) * 2).rem_euclid(4) == 1 && y.rem_euclid(3) == 1;
    if hole {
        return rgb([32.0, 76.0, 112.0], 0.92 + 0.15 * n(530, x, y));
    }
    rgb([156.0, 168.0, 184.0], 0.90 + 0.12 * n(531, x, y))
}
