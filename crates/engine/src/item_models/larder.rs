//! Item models for what the Dairy and the Abattoir make (`FARM-STOCK`): a cut cheese, butter in its paper, a cask of
//! whey, the four meats each as the cut it is known by on a board, tallow in a tin, and a sack of bone meal.
//! Every item's lowest part sits at `-size[1] / 2` of its `ItemDef`.

use crate::block::tex;
use crate::item::{self, ItemId};

use super::shapes::{bar_x, cylinder, flank, frustum, oval, plump, sack, Build};
use super::{part, turned, Part};

/// One slice across the cheese wedge, the `i`th from its point: its cut face flush with the others' at z = 0.43.
const fn slice(i: usize) -> Part {
    let deep = 0.04 + 0.04 * i as f32;
    part([-0.19 + 0.07 * i as f32, -0.07, 0.43 - deep * 0.5], [0.07, 0.22, deep], tex::BUTTER_GOLD)
}

/// A waxed wheel of cheese, and before it a wedge with its cut face and two holes to the viewer (bottom = -0.18).
const CHEESE: [Part; 14] = [
    cylinder([-0.10, -0.16, -0.12], 0.56, 0.04, tex::CHEESE_WHEEL),
    cylinder([-0.10, -0.02, -0.12], 0.60, 0.24, tex::CHEESE_WHEEL),
    cylinder([-0.10, 0.115, -0.12], 0.56, 0.03, tex::CHEESE_WHEEL),
    cylinder([-0.10, 0.135, -0.12], 0.46, 0.01, tex::BUTTER_GOLD),
    slice(0),
    slice(1),
    slice(2),
    slice(3),
    slice(4),
    slice(5),
    slice(6),
    part([0.28, -0.07, 0.28], [0.03, 0.225, 0.305], tex::CHEESE_WHEEL),
    part([0.02, -0.11, 0.431], [0.05, 0.05, 0.004], tex::CHEESE_WHEEL),
    part([0.16, -0.04, 0.431], [0.07, 0.06, 0.004], tex::CHEESE_WHEEL),
];

/// A block of butter half out of its paper, two pats cut from its end (bottom = -0.16).
const BUTTER: [Part; 6] = [
    part([0.0, -0.15, 0.0], [0.72, 0.02, 0.50], tex::PIGMENT_WHITE),
    part([-0.21, 0.0, 0.0], [0.22, 0.29, 0.33], tex::PIGMENT_WHITE),
    turned([-0.085, 0.0, 0.0], [0.04, 0.31, 0.35], 0.0, tex::PIGMENT_WHITE),
    part([0.03, -0.01, 0.0], [0.20, 0.26, 0.30], tex::BUTTER_GOLD),
    part([0.19, -0.01, 0.02], [0.05, 0.26, 0.30], tex::BUTTER_GOLD),
    turned([0.29, -0.01, 0.05], [0.05, 0.26, 0.30], 0.15, tex::BUTTER_GOLD),
];

/// An open hooped cask of pale whey (bottom = -0.33).
const WHEY: [Part; 8] = [
    frustum([0.0, -0.28, 0.0], 0.46, 0.10, 1.08, tex::PLANKS),
    cylinder([0.0, -0.205, 0.0], 0.52, 0.05, tex::MAT_METAL),
    frustum([0.0, -0.09, 0.0], 0.51, 0.18, 1.06, tex::PLANKS),
    frustum([0.0, 0.07, 0.0], 0.54, 0.14, 0.95, tex::PLANKS),
    cylinder([0.0, 0.165, 0.0], 0.53, 0.05, tex::MAT_METAL),
    frustum([0.0, 0.25, 0.0], 0.51, 0.12, 0.94, tex::PLANKS),
    cylinder([0.0, 0.315, 0.0], 0.42, 0.015, tex::WHEY_CREAM),
    cylinder([0.07, 0.326, 0.05], 0.12, 0.01, tex::PIGMENT_WHITE),
];

/// The board a cut lies on.
const BOARD: Part = part([0.0, -0.19, 0.0], [0.76, 0.06, 0.60], tex::PLANKS);

/// A thick steak at (x, z) on y: a rim of fat round red meat, a T of bone in its top (five parts).
const fn steak(x: f32, y: f32, z: f32) -> [Part; 5] {
    [
        oval([x, y, z], [0.46, 0.12, 0.40], 1.0, tex::ANIMAL_FAT),
        oval([x, y + 0.063, z], [0.40, 0.012, 0.34], 1.0, tex::BEEF_CUT),
        part([x, y + 0.072, z - 0.11], [0.26, 0.012, 0.045], tex::PIGMENT_WHITE),
        part([x - 0.02, y + 0.072, z + 0.0], [0.045, 0.012, 0.20], tex::PIGMENT_WHITE),
        part([x + 0.09, y + 0.071, z + 0.03], [0.02, 0.008, 0.12], tex::ANIMAL_FAT),
    ]
}

/// Beef: two T-bone steaks, one leaning on the other (bottom = -0.22).
const BEEF: [Part; 11] = Build::new().with(BOARD).all(steak(-0.12, -0.10, -0.06)).all(steak(0.11, 0.0, 0.07)).done();

/// Mutton: a leg, its thick end towards the viewer, the shank bone out of the thin one (bottom = -0.22).
const MUTTON: [Part; 8] = [
    BOARD,
    cylinder([-0.37, -0.02, -0.05], 0.09, 0.08, tex::PIGMENT_WHITE),
    cylinder([-0.37, -0.02, 0.04], 0.09, 0.08, tex::PIGMENT_WHITE),
    bar_x([-0.28, -0.02, 0.0], 0.18, 0.07, tex::PIGMENT_WHITE),
    flank([-0.14, -0.01, 0.0], [0.16, 0.15, 0.16], 1.7, 0.0, tex::MUTTON_CUT),
    flank([0.03, 0.0, 0.0], [0.18, 0.255, 0.272], 1.35, 0.0, tex::MUTTON_CUT),
    flank([0.21, 0.0, 0.0], [0.18, 0.34, 0.37], 0.86, 0.0, tex::MUTTON_CUT),
    flank([0.32, 0.0, 0.0], [0.05, 0.29, 0.315], 0.7, 0.0, tex::ANIMAL_FAT),
];

/// Pork: a ham cut across, its pale fat ring, pink meat and round bone facing the viewer (bottom = -0.22).
const PORK: [Part; 7] = [
    BOARD,
    flank([-0.27, 0.02, 0.0], [0.14, 0.20, 0.24], 1.5, 0.0, tex::CHICKEN_CUT),
    flank([-0.11, 0.02, 0.0], [0.18, 0.30, 0.36], 1.25, 0.0, tex::CHICKEN_CUT),
    flank([0.09, 0.02, 0.0], [0.22, 0.375, 0.45], 1.0, 0.0, tex::CHICKEN_CUT),
    flank([0.205, 0.02, 0.0], [0.012, 0.36, 0.43], 1.0, 0.0, tex::ANIMAL_FAT),
    flank([0.216, 0.02, 0.0], [0.012, 0.29, 0.35], 1.0, 0.0, tex::PORK_CUT),
    flank([0.227, 0.04, 0.02], [0.012, 0.08, 0.09], 1.0, 0.0, tex::PIGMENT_WHITE),
];

/// A drumstick at z, its bone's end towards the viewer (three parts).
const fn drumstick(z: f32) -> [Part; 3] {
    [
        flank([0.17, 0.0, z], [0.20, 0.17, 0.15], 0.42, 0.0, tex::CHICKEN_CUT),
        bar_x([0.30, 0.0, z], 0.08, 0.045, tex::PIGMENT_WHITE),
        cylinder([0.345, 0.0, z], 0.07, 0.06, tex::PIGMENT_WHITE),
    ]
}

/// Chicken: a whole plucked bird on its back, legs up towards the viewer (bottom = -0.22).
const CHICKEN: [Part; 13] = Build::new()
    .with(BOARD)
    .with(flank([-0.06, -0.06, -0.20], [0.22, 0.10, 0.10], 0.7, 0.35, tex::CHICKEN_CUT))
    .all(plump([-0.07, 0.0, 0.0], 0.50, 0.34, 0.0, (1.0, 0.0), tex::CHICKEN_CUT))
    .all(drumstick(-0.11))
    .with(flank([-0.06, -0.06, 0.20], [0.22, 0.10, 0.10], 0.7, -0.35, tex::CHICKEN_CUT))
    .all(drumstick(0.12))
    .done();

/// Tallow set in a tin, scooped to a peak (bottom = -0.20).
const ANIMAL_FAT: [Part; 7] = [
    cylinder([0.0, -0.185, 0.0], 0.54, 0.03, tex::MAT_GUNMETAL),
    cylinder([0.0, -0.08, 0.0], 0.52, 0.18, tex::MAT_METAL),
    cylinder([0.0, 0.025, 0.0], 0.55, 0.03, tex::MAT_GUNMETAL),
    frustum([0.0, 0.06, 0.0], 0.48, 0.05, 0.88, tex::ANIMAL_FAT),
    frustum([0.0, 0.115, 0.0], 0.38, 0.06, 0.66, tex::ANIMAL_FAT),
    frustum([0.01, 0.165, 0.01], 0.22, 0.05, 0.5, tex::ANIMAL_FAT),
    frustum([0.03, 0.20, 0.03], 0.10, 0.04, 0.3, tex::ANIMAL_FAT),
];

/// A sack of bone meal with a bone lying at its foot (bottom = -0.34).
const BONE_MEAL: [Part; 12] = Build::new()
    .all(sack([-0.04, -0.34, -0.06], 0.50, 0.68, tex::SAND, tex::BONE_MEAL))
    .with(cylinder([-0.15, -0.30, 0.25], 0.08, 0.07, tex::PIGMENT_WHITE))
    .with(cylinder([-0.15, -0.30, 0.32], 0.08, 0.07, tex::PIGMENT_WHITE))
    .with(bar_x([0.0, -0.30, 0.285], 0.28, 0.055, tex::PIGMENT_WHITE))
    .with(cylinder([0.15, -0.30, 0.25], 0.08, 0.07, tex::PIGMENT_WHITE))
    .with(cylinder([0.15, -0.30, 0.32], 0.08, 0.07, tex::PIGMENT_WHITE))
    .done();

/// Three cherries on their joined stems, so they hang from a tree as well as lie in a hand (bottom = -0.17).
const CHERRIES: [Part; 6] = [
    oval([-0.10, -0.08, 0.0], [0.18, 0.18, 0.18], 1.0, tex::PIGMENT_RED),
    oval([0.10, -0.08, 0.02], [0.18, 0.18, 0.18], 1.0, tex::PIGMENT_RED),
    oval([0.0, -0.07, -0.12], [0.17, 0.17, 0.17], 1.0, tex::PIGMENT_RED),
    part([-0.05, 0.06, 0.0], [0.02, 0.16, 0.02], tex::LEAVES),
    part([0.05, 0.06, 0.01], [0.02, 0.16, 0.02], tex::LEAVES),
    part([0.0, 0.14, -0.02], [0.08, 0.02, 0.06], tex::LOG_SIDE),
];

/// A brown husked coconut, a little longer than wide, with its three dark eyes on top (bottom = -0.19).
const COCONUT: [Part; 4] = [
    oval([0.0, 0.0, 0.0], [0.40, 0.38, 0.46], 1.0, tex::LOG_SIDE),
    cylinder([-0.05, 0.185, 0.06], 0.05, 0.02, tex::MAT_GUNMETAL),
    cylinder([0.05, 0.185, 0.06], 0.05, 0.02, tex::MAT_GUNMETAL),
    cylinder([0.0, 0.185, 0.14], 0.05, 0.02, tex::MAT_GUNMETAL),
];

/// A waxed-paper lunch tin of cooked food with strap (bottom = -0.18).
const PACKED_MEAL: [Part; 6] = [
    part([0.0, -0.06, 0.0], [0.58, 0.24, 0.44], tex::TERRACOTTA),
    part([0.0, 0.08, 0.0], [0.62, 0.06, 0.48], tex::PLANKS),
    part([0.0, 0.0, 0.0], [0.10, 0.28, 0.50], tex::PIGMENT_WHITE),
    part([0.0, 0.12, 0.0], [0.14, 0.03, 0.14], tex::MAT_BRASS),
    part([-0.24, -0.06, 0.23], [0.06, 0.16, 0.03], tex::MAT_METAL),
    part([0.24, -0.06, 0.23], [0.06, 0.16, 0.03], tex::MAT_METAL),
];

/// A double-tier brass-clamped field bento for a hearty mixed meal (bottom = -0.20).
const MIXED_MEAL: [Part; 8] = [
    part([0.0, -0.11, 0.0], [0.64, 0.18, 0.48], tex::TERRACOTTA),
    part([0.0, 0.06, 0.0], [0.62, 0.16, 0.46], tex::PLANKS),
    part([0.0, 0.16, 0.0], [0.66, 0.05, 0.50], tex::MAT_BRASS),
    part([-0.33, 0.0, 0.0], [0.04, 0.34, 0.12], tex::MAT_BRASS),
    part([0.33, 0.0, 0.0], [0.04, 0.34, 0.12], tex::MAT_BRASS),
    part([0.0, 0.20, 0.0], [0.22, 0.04, 0.06], tex::MAT_GUNMETAL),
    cylinder([-0.14, 0.19, 0.0], 0.06, 0.03, tex::MAT_BRASS),
    cylinder([0.14, 0.19, 0.0], 0.06, 0.03, tex::MAT_BRASS),
];

pub(super) fn parts(item: ItemId) -> &'static [Part] {
    match item {
        item::CHEESE => &CHEESE,
        item::BUTTER => &BUTTER,
        item::WHEY => &WHEY,
        item::BEEF => &BEEF,
        item::MUTTON => &MUTTON,
        item::PORK => &PORK,
        item::CHICKEN => &CHICKEN,
        item::ANIMAL_FAT => &ANIMAL_FAT,
        item::BONE_MEAL => &BONE_MEAL,
        item::CHERRIES => &CHERRIES,
        item::COCONUT => &COCONUT,
        item::PACKED_MEAL => &PACKED_MEAL,
        item::MIXED_MEAL => &MIXED_MEAL,
        _ => &[],
    }
}
