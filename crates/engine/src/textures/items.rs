//! Small manufactured-part surfaces, science liquid and tool materials (a wooden handle, forged
//! steel), shaped by `item_models` geometry. Keep these restrained so the model silhouette remains
//! readable at hotbar size.

use super::{n, rgb, smooth};
use crate::block::tex;

pub(super) fn pixel(layer: u16, x: i32, y: i32) -> [u8; 4] {
    match layer {
        tex::IRON_ROD => {
            let groove = (y + x / 4).rem_euclid(4) == 0;
            rgb(if groove { [100.0, 111.0, 120.0] } else { [185.0, 196.0, 204.0] }, 0.94 + 0.08 * n(231, x, y))
        }
        tex::SCREW => {
            // Threads wrap around the cylindrical shank (texture y runs along the shaft, x around it).
            let c = match y.rem_euclid(4) {
                0 => [76.0, 86.0, 96.0],
                1 => [212.0, 222.0, 230.0],
                2 => [164.0, 174.0, 184.0],
                _ => [118.0, 128.0, 138.0],
            };
            rgb(c, 0.94 + 0.08 * n(232, x, y))
        }
        tex::FLASK_GLASS => {
            let glint = x == 2 || x == 3 || (y == 2 && x < 9);
            rgb(if glint { [224.0, 241.0, 244.0] } else { [137.0, 177.0, 184.0] }, 0.96 + 0.06 * n(233, x, y))
        }
        tex::RED_PACK | tex::GREEN_PACK => {
            let red = layer == tex::RED_PACK;
            let meniscus = y < 3;
            let edge = x <= 1 || x >= 14;
            let c = if meniscus {
                [188.0, 215.0, 218.0]
            } else if edge {
                if red {
                    [125.0, 45.0, 50.0]
                } else {
                    [36.0, 118.0, 71.0]
                }
            } else if red {
                [193.0, 68.0, 65.0]
            } else {
                [62.0, 179.0, 105.0]
            };
            rgb(c, 0.94 + 0.1 * n(if red { 234 } else { 235 }, x, y))
        }
        tex::HANDLE => {
            // Planed ash: long grain lines that wander a little, lengthwise (along y).
            let grain = smooth(236, x, y, 2) * 3.0 + x as f64;
            let line = (grain as i32).rem_euclid(4) == 0;
            rgb(if line { [118.0, 84.0, 54.0] } else { [158.0, 118.0, 78.0] }, 0.95 + 0.08 * n(237, x, y))
        }
        tex::STEEL => {
            // Forged steel: blue-grey with hammer marks and a bright brushed streak.
            let mark = n(238, x, y) > 0.9;
            let streak = (y + (smooth(239, x, 0, 4) * 2.0) as i32).rem_euclid(8) == 2;
            let c = if streak {
                [196.0, 204.0, 212.0]
            } else if mark {
                [104.0, 112.0, 122.0]
            } else {
                [148.0, 156.0, 166.0]
            };
            rgb(c, 0.95 + 0.07 * n(240, x, y))
        }
        tex::GEAR => {
            // A cog seen face on: eight teeth round a ring, a hub and a bore, on dark oiled steel.
            let (dx, dy) = (x as f64 - 7.5, y as f64 - 7.5);
            let r = (dx * dx + dy * dy).sqrt();
            let tooth = (dy.atan2(dx) / std::f64::consts::TAU * 8.0).rem_euclid(1.0) < 0.5;
            let c = if r < 1.6 {
                [52.0, 56.0, 62.0]
            } else if r < 3.2 {
                [150.0, 158.0, 166.0]
            } else if r < 5.6 || (r < 7.6 && tooth) {
                [186.0, 194.0, 202.0]
            } else {
                [72.0, 78.0, 86.0]
            };
            let rim = (r - 5.6).abs() < 0.5 || (r - 3.2).abs() < 0.5;
            rgb(c, if rim { 0.72 } else { 0.95 + 0.07 * n(241, x, y) })
        }
        _ => [255, 0, 255, 255],
    }
}
