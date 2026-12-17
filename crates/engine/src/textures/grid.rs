//! The power grids' accent tiles: one solid colour per palette entry of `factory/grid_colour.rs` (pole rings and cable
//! knots wear them), with a light grain so a long run isn't flat; and the power lines' skins (`tex::CABLE_FIRST..`):
//! silver strands with a thin diagonal thread of the grid's colour. Fallbacks for the painted pack (`tools/art/later.py`).

use crate::block::tex;
use crate::factory::grid_colour::PALETTE;

use super::{n, rgb};

pub fn pixel(layer: u16, x: i32, y: i32) -> [u8; 4] {
    let [r, g, b] = PALETTE[(layer - tex::GRID_FIRST) as usize].1;
    rgb([r as f64, g as f64, b as f64], 0.94 + 0.12 * n(620 + layer as u32, x, y))
}

/// A power line's skin: grey-silver strands running diagonally, every fourth texel the grid's colour.
pub fn cable(layer: u16, x: i32, y: i32) -> [u8; 4] {
    if (x + y).rem_euclid(4) == 0 {
        let [r, g, b] = PALETTE[(layer - tex::CABLE_FIRST) as usize].1;
        return rgb([r as f64, g as f64, b as f64], 1.0);
    }
    let shine = if (x + y).rem_euclid(4) == 2 { 1.12 } else { 0.92 };
    rgb([176.0, 182.0, 188.0], shine + 0.06 * n(640, x, y))
}
