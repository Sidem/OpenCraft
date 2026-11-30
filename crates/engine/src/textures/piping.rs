//! Pipe, pump and outlet surfaces (`factory/pipe_model.rs`): brushed steel water pipes with cobalt bands, insulated
//! lagged steam pipes with crimson bands, marine-blue centrifugal pump housings, and cast-iron discharge valve bodies.

use crate::block::tex;

use super::{n, rgb};

pub fn pixel(layer: u16, x: i32, y: i32) -> [u8; 4] {
    match layer {
        tex::PIPE_WATER => {
            if y <= 1 || y >= 14 {
                let bolt = x % 4 == 1;
                return rgb(if bolt { [198.0, 152.0, 74.0] } else { [124.0, 92.0, 48.0] }, 0.94);
            }
            if y == 5 || y == 10 {
                return rgb([206.0, 214.0, 224.0], 0.96);
            }
            if (6..=9).contains(&y) {
                return rgb([48.0, 114.0, 198.0], 0.90 + 0.12 * n(410, x, y));
            }
            rgb([132.0, 146.0, 166.0], 0.88 + 0.14 * n(411, x, y))
        }
        tex::PIPE_STEAM => {
            if y <= 1 || y == 3 || y == 12 || y >= 14 {
                return rgb([128.0, 138.0, 152.0], 0.92 + 0.08 * n(412, x, y));
            }
            if (6..=9).contains(&y) {
                return rgb([184.0, 56.0, 46.0], 0.90 + 0.12 * n(413, x, y));
            }
            let rib = if y % 2 == 0 { 0.98 } else { 0.90 };
            rgb([214.0, 208.0, 196.0], rib + 0.08 * n(414, x, y))
        }
        tex::PUMP_SIDE => {
            if x == 0 || y == 0 || x == 15 || y == 15 {
                return rgb([44.0, 52.0, 68.0], 0.95);
            }
            if y <= 2 || y >= 13 {
                return rgb([86.0, 98.0, 118.0], 0.94);
            }
            if (9..=13).contains(&x) && (5..=10).contains(&y) {
                let face = (x - 11).abs() <= 1 && (y - 7).abs() <= 1;
                return rgb(if face { [214.0, 220.0, 226.0] } else { [176.0, 128.0, 54.0] }, 0.96);
            }
            if (2..=7).contains(&x) && y % 2 == 0 {
                return rgb([24.0, 34.0, 50.0], 0.94);
            }
            rgb([52.0, 94.0, 156.0], 0.90 + 0.12 * n(415, x, y))
        }
        tex::PUMP_TOP => {
            if x <= 1 || y <= 1 || x >= 14 || y >= 14 {
                return rgb([78.0, 90.0, 108.0], 0.94);
            }
            let r2 = (x - 8) * (x - 8) + (y - 8) * (y - 8);
            if r2 <= 18 {
                let blade = (x == 8 || y == 8) && r2 > 2;
                return rgb(if blade { [134.0, 146.0, 162.0] } else { [28.0, 34.0, 44.0] }, 0.95);
            }
            rgb([48.0, 86.0, 142.0], 0.92 + 0.10 * n(416, x, y))
        }
        _ => {
            // tex::OUTLET_SIDE
            if x == 0 || y == 0 || x == 15 || y == 15 {
                return rgb([42.0, 48.0, 60.0], 0.95);
            }
            if y <= 2 || y >= 13 {
                return rgb([168.0, 122.0, 54.0], 0.95);
            }
            let dy = (y - 8).abs();
            if (4..=11).contains(&x) && (x - 8).abs() == (4 - dy).max(0) {
                return rgb([56.0, 132.0, 214.0], 0.98);
            }
            rgb([62.0, 72.0, 88.0], 0.92 + 0.12 * n(417, x, y))
        }
    }
}
