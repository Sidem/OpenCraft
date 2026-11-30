//! The torch and the rope on crossed transparent quads (a stick with a flame, a twisted strand; the plants are in
//! `hires.rs`). Transparent
//! texels keep a nearby RGB to avoid dark fringes in the mip chain.

use super::{n, rgb};

/// A carved wooden torch with leather grip, iron fire cup, glowing ember head and curved flickering flame.
pub fn torch(x: i32, y: i32) -> [u8; 4] {
    let stick = (7..=8).contains(&x);
    if stick && (11..=13).contains(&y) {
        let wrap = if (x + y) & 1 == 0 { 0.85 } else { 1.05 };
        return rgb([74.0, 48.0, 32.0], wrap + 0.1 * n(282, x, y));
    }
    if stick && y >= 9 {
        return rgb([122.0, 84.0, 48.0], 0.84 + 0.2 * n(283, x, y));
    }
    if (6..=9).contains(&x) && y == 8 {
        return rgb([84.0, 74.0, 68.0], 0.9 + 0.15 * n(284, x, y));
    }
    if stick && (6..=7).contains(&y) {
        let glow = if y == 6 && x == 7 { 1.0 } else { 0.0 };
        return rgb([54.0 + 180.0 * glow, 38.0 + 72.0 * glow, 32.0], 0.9 + 0.15 * n(284, x, y));
    }
    let bend = ((5 - y).max(0) as f64) * 0.12;
    let (dx, dy) = (x as f64 - 7.5 - bend, y as f64 - 3.6);
    let r = dx * dx / 3.8 + dy * dy / 6.2;
    if r <= 1.0 {
        let hot = 1.0 - r;
        let c = [255.0, 128.0 + 122.0 * hot, 26.0 + 175.0 * hot * hot];
        return rgb(c, 0.94 + 0.1 * n(285, x, y));
    }
    let mut c = rgb([255.0, 160.0, 48.0], 0.8);
    c[3] = 0;
    c
}

/// A twisted hemp strand two texels wide down the middle, its turns shaded on a diagonal.
pub fn rope(x: i32, y: i32) -> [u8; 4] {
    if (7..=8).contains(&x) {
        let turn = (x + y).rem_euclid(3) == 0;
        return rgb([176.0, 140.0, 88.0], if turn { 0.68 } else { 0.92 } + 0.12 * n(286, x, y));
    }
    let mut c = rgb([176.0, 140.0, 88.0], 0.8);
    c[3] = 0;
    c
}
