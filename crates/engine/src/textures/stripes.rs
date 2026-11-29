//! Tier stripes: a band of the tier colour (as painted: `tier_palette::PAINTED`, recoloured by the host) across brushed metal,
//! with one bright pip per Mk so colour is never the only cue. Belts wear them on their rails, miners as
//! a band, kits on every face. Tier paints: the flat colour of the Mk studs (`factory/tier_mark.rs`), a
//! pale tint of the tier colour so a stud stands out on its band; no edge, as a layer repeats across a face. The Mk1
//! belts' rails (`tex::BELT_RAIL_1`) are the Mk1 stripe in the Mk1 chevrons' colour, which no palette recolours.

use super::{n, rgb};
use crate::tier_palette::PAINTED as TIER_COLOURS;

/// The Mk1 belt's chevrons (`tex::BELT_TOP`) and rails, 0xRRGGBB.
pub(super) const MK1_BELT: u32 = 0xc07746;

pub(super) fn stripe(x: i32, y: i32, tier: u8) -> [u8; 4] {
    band(x, y, tier, TIER_COLOURS[tier as usize])
}

/// A Mk1 belt's rail: the Mk1 stripe in the chevrons' colour.
pub(super) fn belt_rail(x: i32, y: i32) -> [u8; 4] {
    band(x, y, 0, MK1_BELT)
}

/// A stripe of tier `tier`'s pips on a band of colour `c`.
fn band(x: i32, y: i32, tier: u8, c: u32) -> [u8; 4] {
    let base = [(c >> 16) as f64, (c >> 8 & 0xff) as f64, (c & 0xff) as f64];
    let pips = tier as i32 + 1;
    // Pips 2 px square, 3 px apart, centred along x on the middle rows.
    let first = 8 - (pips * 3 - 1) / 2;
    let pip = (7..=8).contains(&y) && x >= first && x < first + pips * 3 - 1 && (x - first) % 3 < 2;
    if pip {
        rgb([245.0, 245.0, 240.0], 1.0)
    } else if !(4..=11).contains(&y) {
        rgb([122.0, 128.0, 136.0], 0.92 + 0.1 * n(249, x, y))
    } else if y == 4 || y == 11 {
        rgb(base, 0.6)
    } else {
        rgb(base, 0.93 + 0.08 * n(250 + u32::from(tier), x, y))
    }
}

/// A kit's case: the whole face in the tier colour, a darker rim, and the Mk's pips (white, as on the stripe).
pub(super) fn kit(x: i32, y: i32, tier: u8) -> [u8; 4] {
    let c = TIER_COLOURS[tier as usize];
    let base = [(c >> 16) as f64, (c >> 8 & 0xff) as f64, (c & 0xff) as f64];
    let pips = tier as i32 + 1;
    let first = 8 - (pips * 3 - 1) / 2;
    let pip = (7..=8).contains(&y) && x >= first && x < first + pips * 3 - 1 && (x - first) % 3 < 2;
    if pip {
        rgb([245.0, 245.0, 240.0], 1.0)
    } else if x == 0 || y == 0 || x == 15 || y == 15 {
        rgb(base, 0.6)
    } else {
        rgb(base, 0.97 + 0.06 * n(260 + u32::from(tier), x, y))
    }
}

pub(super) fn paint(x: i32, y: i32, tier: u8) -> [u8; 4] {
    let c = TIER_COLOURS[tier as usize];
    let base = [(c >> 16) as f64, (c >> 8 & 0xff) as f64, (c & 0xff) as f64];
    // Mostly white, like the stripe's pips: the studs sit on the tier's band, so a stud of the band's own colour
    // vanished into it (a judge counted 6 of 22 right at 16 blocks); a pale tint keeps the hue.
    let pale = base.map(|v| v * 0.3 + 255.0 * 0.7);
    rgb(pale, 0.97 + 0.04 * n(255 + u32::from(tier), x, y))
}
