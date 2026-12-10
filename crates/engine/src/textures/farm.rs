//! Procedural textures for `FARM-FIELD` and `FOOD-MILL`: furrowed dark-loam `FARMLAND_TOP`, eight distinct crops,
//! botanical blossoms, straw, milled flour/bran, golden bread crust, soy oil/meal, and food-machine surfaces.

use crate::block::tex;
use crate::math::{hash3, unit};

fn noise(seed: u32, x: i32, y: i32) -> f64 {
    unit(hash3(seed, x.rem_euclid(16), y.rem_euclid(16), 0))
}

fn shade(base: [u8; 3], delta: i32) -> [u8; 4] {
    [
        (i32::from(base[0]) + delta).clamp(0, 255) as u8,
        (i32::from(base[1]) + delta).clamp(0, 255) as u8,
        (i32::from(base[2]) + delta).clamp(0, 255) as u8,
        255,
    ]
}

/// Dispatches `tex::FARMLAND_TOP..=tex::PRESS_BRASS`.
pub(super) fn pixel(layer: u16, x: i32, y: i32) -> [u8; 4] {
    match layer {
        tex::FARMLAND_TOP => farmland_top(x, y),
        tex::BARLEY_GRAIN => grain(x, y, [196, 174, 118], [234, 214, 154], 701),
        tex::WHEAT_GRAIN => grain(x, y, [206, 152, 42], [244, 196, 74], 702),
        tex::MAIZE_GRAIN => grain(x, y, [224, 178, 28], [250, 218, 62], 703),
        tex::RICE_GRAIN => grain(x, y, [224, 224, 218], [248, 248, 244], 704),
        tex::SOYBEANS => grain(x, y, [120, 166, 72], [174, 206, 98], 705),
        tex::POTATO => potato(x, y),
        tex::CLOVER_SEED => grain(x, y, [46, 128, 56], [84, 174, 86], 707),
        tex::COVER_SEED => grain(x, y, [68, 122, 50], [116, 164, 72], 708),
        tex::STRAW => straw(x, y),
        tex::FLOUR => grain(x, y, [232, 224, 204], [248, 244, 232], 710),
        tex::BRAN => grain(x, y, [152, 104, 58], [188, 138, 82], 711),
        tex::BREAD_CRUST => bread_crust(x, y),
        tex::SOY_OIL => grain(x, y, [206, 154, 24], [242, 198, 58], 713),
        tex::SOYMEAL => grain(x, y, [182, 148, 82], [216, 182, 112], 714),
        tex::CLOVER_BLOOM => grain(x, y, [198, 54, 112], [236, 98, 154], 715),
        tex::MUSTARD_BLOOM => grain(x, y, [224, 192, 24], [252, 232, 72], 716),
        tex::MILL_STONE => mill_stone(x, y),
        tex::BAKERY_BRICK => bakery_brick(x, y),
        tex::PRESS_BRASS => press_brass(x, y),
        tex::GRAIN_SILO_STEEL => grain_silo_steel(x, y),
        tex::GRAIN_SILO_ROOF => grain_silo_roof(x, y),
        tex::TRACTOR_GREEN => tractor_green(x, y),
        tex::GROW_DIODE => grow_diode(x, y),
        tex::WOOD_ASH => wood_ash(x, y),
        tex::WOOD_FENCE => wood_fence(x, y),
        tex::MILK_CHURN => grain(x, y, [224, 232, 238], [244, 248, 252], 724),
        tex::EGG_SHELL => grain(x, y, [218, 186, 152], [240, 212, 180], 725),
        tex::WOOL_FLEECE => grain(x, y, [226, 222, 210], [248, 246, 238], 726),
        tex::MANURE_FYM => manure_fym(x, y),
        tex::CHEESE_WHEEL => grain(x, y, [232, 182, 42], [250, 206, 72], 729),
        tex::BUTTER_GOLD => grain(x, y, [242, 222, 126], [252, 238, 162], 730),
        tex::WHEY_CREAM => grain(x, y, [218, 224, 198], [238, 242, 222], 731),
        tex::MEAT_CUT => grain(x, y, [176, 56, 52], [216, 108, 96], 732),
        tex::HIDE_LEATHER => grain(x, y, [132, 82, 48], [164, 108, 66], 733),
        tex::BONE_MEAL => grain(x, y, [222, 216, 202], [244, 240, 230], 734),
        tex::BLOOD_MEAL => grain(x, y, [104, 24, 26], [142, 38, 38], 735),
        tex::TALLOW_WAX => grain(x, y, [224, 204, 154], [244, 228, 184], 736),
        _ => [255, 0, 255, 255],
    }
}

/// Rich dark-loam tilled soil with four parallel east-west planting furrows per block.
fn farmland_top(x: i32, y: i32) -> [u8; 4] {
    let row = y.rem_euclid(4);
    let n = noise(700, x, y);
    let ridge = match row {
        0 => -22,
        1 => 10,
        2 => 16,
        _ => -6,
    };
    let speckle = ((n - 0.5) * 20.0) as i32;
    shade([88, 60, 40], ridge + speckle)
}

fn grain(x: i32, y: i32, dark: [u8; 3], light: [u8; 3], seed: u32) -> [u8; 4] {
    let n = noise(seed, x, y);
    let t = if (x + y * 2) % 3 == 0 { 0.72 } else { 0.28 } * 0.5 + n * 0.5;
    [
        (dark[0] as f64 * (1.0 - t) + light[0] as f64 * t) as u8,
        (dark[1] as f64 * (1.0 - t) + light[1] as f64 * t) as u8,
        (dark[2] as f64 * (1.0 - t) + light[2] as f64 * t) as u8,
        255,
    ]
}

fn potato(x: i32, y: i32) -> [u8; 4] {
    let n = noise(706, x, y);
    let eye = (x == 5 && y == 6) || (x == 11 && y == 10);
    let base = if eye { [112, 82, 50] } else { [186, 146, 92] };
    shade(base, ((n - 0.5) * 22.0) as i32)
}

fn straw(x: i32, y: i32) -> [u8; 4] {
    let n = noise(709, x, y);
    let stalk = if y % 2 == 0 { 14 } else { -12 };
    let band = if x == 7 || x == 8 { -34 } else { 0 };
    shade([206, 174, 88], stalk + band + ((n - 0.5) * 16.0) as i32)
}

fn bread_crust(x: i32, y: i32) -> [u8; 4] {
    let n = noise(712, x, y);
    let slash = (x + y) % 6 == 0;
    let base = if slash { [234, 204, 146] } else { [188, 122, 54] };
    shade(base, ((n - 0.5) * 18.0) as i32)
}

/// Dressed millstone with radial grinding grooves and warm buff limestone grain.
fn mill_stone(x: i32, y: i32) -> [u8; 4] {
    let n = noise(717, x, y);
    let groove = if (x + y * 2) % 4 == 0 { -22 } else { 8 };
    shade([168, 158, 138], groove + ((n - 0.5) * 16.0) as i32)
}

/// Warm terracotta bakery bricks in a running bond with pale lime mortar.
fn bakery_brick(x: i32, y: i32) -> [u8; 4] {
    let n = noise(718, x, y);
    let mortar = y % 4 == 0 || ((x + (y / 4) * 4) % 8 == 0);
    let base = if mortar { [196, 184, 166] } else { [164, 78, 52] };
    shade(base, ((n - 0.5) * 18.0) as i32)
}

/// Ribbed brass press barrel with machined grooves.
fn press_brass(x: i32, y: i32) -> [u8; 4] {
    let n = noise(719, x, y);
    let rib = if x % 3 == 0 { -24 } else { 12 };
    shade([174, 142, 72], rib + ((n - 0.5) * 14.0) as i32)
}

/// Corrugated galvanized steel rings with riveted vertical panel seams for the Grain Silo.
fn grain_silo_steel(x: i32, y: i32) -> [u8; 4] {
    let n = noise(720, x, y);
    let corr = match y.rem_euclid(4) {
        0 => -20,
        1 => 14,
        2 => 20,
        _ => -8,
    };
    let seam = if x == 0 || x == 8 { -18 } else { 0 };
    shade([176, 184, 192], corr + seam + ((n - 0.5) * 12.0) as i32)
}

/// Brushed zinc standing-seam conical roof panels for the Grain Silo.
fn grain_silo_roof(x: i32, y: i32) -> [u8; 4] {
    let n = noise(721, x, y);
    let rib = if x % 4 == 0 { 16 } else { -6 };
    shade([142, 152, 162], rib + ((n - 0.5) * 10.0) as i32)
}

/// Painted agricultural tractor enamel green with subtle louvered panel trim.
fn tractor_green(x: i32, y: i32) -> [u8; 4] {
    let n = noise(722, x, y);
    let stripe = if y == 12 || y == 13 { 48 } else { 0 };
    let base = if stripe > 0 { [218, 174, 42] } else { [52, 128, 56] };
    shade(base, ((n - 0.5) * 14.0) as i32)
}

/// Full-spectrum magenta-warm horticulture LED diode array for the Grow Light.
fn grow_diode(x: i32, y: i32) -> [u8; 4] {
    let dot = (x % 4 == 1 || x % 4 == 2) && (y % 4 == 1 || y % 4 == 2);
    if dot {
        if (x + y) % 3 == 0 {
            [255, 198, 244, 255]
        } else {
            [244, 134, 232, 255]
        }
    } else {
        [188, 148, 196, 255]
    }
}

/// Pale silver-grey wood ash with fine dark charcoal flecks (`FARM-SOIL` potash fertiliser).
fn wood_ash(x: i32, y: i32) -> [u8; 4] {
    let n = noise(723, x, y);
    if n < 0.12 {
        [72, 74, 78, 255]
    } else {
        shade([196, 198, 202], ((n - 0.5) * 34.0) as i32)
    }
}

/// Cutout split-rail timber fence texture: vertical end/centre posts with two horizontal cedar rails & clear open gaps.
fn wood_fence(x: i32, y: i32) -> [u8; 4] {
    let px = x.rem_euclid(16);
    let py = y.rem_euclid(16);
    let post = px <= 2 || px >= 13 || (7..=8).contains(&px);
    let rail = (3..=5).contains(&py) || (10..=12).contains(&py);
    if !post && !rail {
        return [0, 0, 0, 0];
    }
    let n = noise(727, x, y);
    let d = ((n - 0.5) * 28.0) as i32 + if post { -14 } else { 8 };
    shade([148, 108, 66], d)
}

/// Rich composted farmyard manure (`FARM-STOCK` FYM fertiliser: dark organic humus laced with golden straw bits).
fn manure_fym(x: i32, y: i32) -> [u8; 4] {
    let n = noise(728, x, y);
    if n > 0.84 {
        shade([198, 162, 78], ((n - 0.9) * 80.0) as i32)
    } else {
        shade([84, 58, 36], ((n - 0.5) * 30.0) as i32)
    }
}
