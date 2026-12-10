//! Bespoke 3D item icons for `FARM-STOCK` livestock, grazing enclosures, and animal products:
//! Pasture Gate, Wood Fence, Milk Churn, Egg Tray, Wool Bale, Farmyard Manure, and four species Livestock Crates.
//! Every item's lowest part sits exactly at `-size[1] / 2`, with zero plain cubes and zero coplanar faces.

use crate::block::tex;
use crate::item::{self, ItemId};

use super::{part, shapes, Part};

/// Pasture Gate icon (bottom = -0.50): heavy timber gate posts, cross-braced pasture gate frame, brass latch, and feed trough.
const PASTURE_GATE_ICON: [Part; 9] = [
    part([0.0, -0.45, 0.0], [0.88, 0.10, 0.72], tex::CONCRETE),
    part([-0.34, 0.02, 0.0], [0.14, 0.84, 0.14], tex::LOG_SIDE),
    part([0.34, 0.02, 0.0], [0.14, 0.84, 0.14], tex::LOG_SIDE),
    part([0.0, 0.36, 0.0], [0.84, 0.10, 0.12], tex::PLANKS),
    part([0.0, 0.12, 0.0], [0.58, 0.09, 0.08], tex::PLANKS),
    part([0.0, -0.10, 0.0], [0.58, 0.09, 0.08], tex::PLANKS),
    part([0.18, 0.12, 0.07], [0.10, 0.10, 0.05], tex::MAT_BRASS),
    part([0.0, -0.32, 0.22], [0.56, 0.16, 0.24], tex::PLANKS),
    part([0.0, -0.22, 0.22], [0.46, 0.06, 0.18], tex::WHEAT_GRAIN),
];

/// Split-rail Wood Fence icon (bottom = -0.50): three cedar posts joined by twin horizontal rails.
const WOOD_FENCE_ICON: [Part; 5] = [
    part([-0.36, -0.05, 0.0], [0.12, 0.90, 0.12], tex::LOG_SIDE),
    part([0.0, -0.05, 0.0], [0.12, 0.90, 0.12], tex::LOG_SIDE),
    part([0.36, -0.05, 0.0], [0.12, 0.90, 0.12], tex::LOG_SIDE),
    part([0.0, 0.16, 0.0], [0.86, 0.10, 0.08], tex::PLANKS),
    part([0.0, -0.20, 0.0], [0.86, 0.10, 0.08], tex::PLANKS),
];

/// Classic steel dairy Milk Churn (bottom = -0.36): tapered shoulder, brass collar, lid, and twin handles.
const MILK_ICON: [Part; 6] = [
    shapes::cylinder([0.0, -0.08, 0.0], 0.52, 0.56, tex::MILK_CHURN),
    shapes::cylinder([0.0, 0.25, 0.0], 0.40, 0.10, tex::STEEL),
    shapes::cylinder([0.0, 0.35, 0.0], 0.28, 0.10, tex::MILK_CHURN),
    shapes::cylinder([0.0, 0.43, 0.0], 0.32, 0.06, tex::MAT_BRASS),
    part([-0.26, 0.16, 0.0], [0.08, 0.16, 0.08], tex::MAT_GUNMETAL),
    part([0.26, 0.16, 0.0], [0.08, 0.16, 0.08], tex::MAT_GUNMETAL),
];

/// Molded farm Egg Tray (bottom = -0.18) holding six warm speckled eggs in two rows.
const EGGS_ICON: [Part; 7] = [
    part([0.0, -0.12, 0.0], [0.76, 0.12, 0.56], tex::BRAN),
    shapes::cylinder([-0.22, 0.04, -0.12], 0.16, 0.20, tex::EGG_SHELL),
    shapes::cylinder([0.0, 0.04, -0.12], 0.16, 0.20, tex::EGG_SHELL),
    shapes::cylinder([0.22, 0.04, -0.12], 0.16, 0.20, tex::EGG_SHELL),
    shapes::cylinder([-0.22, 0.04, 0.12], 0.16, 0.20, tex::EGG_SHELL),
    shapes::cylinder([0.0, 0.04, 0.12], 0.16, 0.20, tex::EGG_SHELL),
    shapes::cylinder([0.22, 0.04, 0.12], 0.16, 0.20, tex::EGG_SHELL),
];

/// Fluffy cream Wool Fleece Bale (bottom = -0.29) cinched with two hemp twine bands on a slatted base.
const WOOL_ICON: [Part; 5] = [
    part([0.0, -0.26, 0.0], [0.76, 0.06, 0.60], tex::PLANKS),
    part([0.0, 0.02, 0.0], [0.74, 0.50, 0.56], tex::WOOL_FLEECE),
    part([0.0, 0.06, 0.0], [0.64, 0.54, 0.48], tex::WOOL_FLEECE),
    part([-0.18, 0.03, 0.0], [0.06, 0.56, 0.59], tex::STRAW),
    part([0.18, 0.03, 0.0], [0.06, 0.56, 0.59], tex::STRAW),
];

/// Wooden spreader tub heaped with dark composted Farmyard Manure (bottom = -0.25).
const MANURE_ICON: [Part; 5] = [
    part([0.0, -0.11, 0.0], [0.72, 0.28, 0.62], tex::PLANKS),
    part([0.0, -0.16, 0.0], [0.76, 0.06, 0.66], tex::MAT_GUNMETAL),
    part([0.0, 0.10, 0.0], [0.64, 0.14, 0.54], tex::MANURE_FYM),
    part([0.0, 0.21, 0.0], [0.46, 0.08, 0.38], tex::MANURE_FYM),
    part([0.08, 0.26, -0.04], [0.16, 0.04, 0.14], tex::STRAW),
];

/// Ventilated slatted timber Livestock Crate with species colour badge (`half_h = size[1] / 2`).
const fn livestock_crate(badge_tex: u16, half_h: f32) -> [Part; 8] {
    let base_y = -half_h + 0.05;
    let body_h = (half_h * 2.0) - 0.18;
    let post_y = base_y + 0.05 + body_h * 0.5;
    let rail1_y = base_y + 0.05 + body_h * 0.30;
    let rail2_y = base_y + 0.05 + body_h * 0.72;
    let lid_y = half_h - 0.06;
    [
        part([0.0, base_y, 0.0], [0.78, 0.10, 0.70], tex::PLANKS),
        part([-0.33, post_y, -0.29], [0.10, body_h, 0.10], tex::LOG_SIDE),
        part([0.33, post_y, -0.29], [0.10, body_h, 0.10], tex::LOG_SIDE),
        part([-0.33, post_y, 0.29], [0.10, body_h, 0.10], tex::LOG_SIDE),
        part([0.33, post_y, 0.29], [0.10, body_h, 0.10], tex::LOG_SIDE),
        part([0.0, rail1_y, 0.0], [0.76, 0.12, 0.68], tex::PLANKS),
        part([0.0, rail2_y, 0.0], [0.76, 0.12, 0.68], tex::PLANKS),
        part([0.0, lid_y, 0.0], [0.56, 0.12, 0.48], badge_tex),
    ]
}

const CATTLE_CRATE_ICON: [Part; 8] = livestock_crate(tex::BRAN, 0.37);
const SHEEP_CRATE_ICON: [Part; 8] = livestock_crate(tex::WOOL_FLEECE, 0.34);
const PIG_CRATE_ICON: [Part; 8] = livestock_crate(tex::CLOVER_BLOOM, 0.32);
const CHICKEN_CRATE_ICON: [Part; 8] = livestock_crate(tex::EGG_SHELL, 0.28);

/// Wax-rinded aged golden Cheese Wheel on a wooden board (bottom = -0.18).
const CHEESE_ICON: [Part; 4] = [
    part([0.0, -0.15, 0.0], [0.76, 0.06, 0.76], tex::PLANKS),
    shapes::cylinder([0.0, 0.01, 0.0], 0.66, 0.26, tex::CHEESE_WHEEL),
    shapes::cylinder([0.0, 0.16, 0.0], 0.62, 0.04, tex::PRESS_BRASS),
    part([0.24, 0.02, 0.16], [0.22, 0.22, 0.18], tex::BUTTER_GOLD),
];

/// Creamy churned Butter block wrapped on parchment board (bottom = -0.16).
const BUTTER_ICON: [Part; 3] = [
    part([0.0, -0.13, 0.0], [0.70, 0.06, 0.48], tex::PIGMENT_WHITE),
    part([0.0, 0.03, 0.0], [0.60, 0.26, 0.38], tex::BUTTER_GOLD),
    part([0.0, 0.04, 0.0], [0.16, 0.28, 0.40], tex::PIGMENT_WHITE),
];

/// Hooped oak Whey cask with pale cream top (bottom = -0.33).
const WHEY_ICON: [Part; 4] = [
    shapes::cylinder([0.0, -0.01, 0.0], 0.54, 0.64, tex::PLANKS),
    shapes::cylinder([0.0, -0.18, 0.0], 0.56, 0.06, tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, 0.16, 0.0], 0.56, 0.06, tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, 0.32, 0.0], 0.48, 0.04, tex::WHEY_CREAM),
];

/// Chilled wooden butcher Meat crate with marbled cuts inside (bottom = -0.22).
const MEAT_ICON: [Part; 5] = [
    part([0.0, -0.16, 0.0], [0.76, 0.12, 0.60], tex::PLANKS),
    part([-0.34, 0.02, 0.0], [0.08, 0.24, 0.56], tex::PLANKS),
    part([0.34, 0.02, 0.0], [0.08, 0.24, 0.56], tex::PLANKS),
    part([-0.14, 0.04, 0.0], [0.26, 0.24, 0.46], tex::MEAT_CUT),
    part([0.14, 0.06, 0.0], [0.24, 0.28, 0.44], tex::MEAT_CUT),
];

/// Rolled tanned Leather Hide bundle tied with leather cord (bottom = -0.20).
const HIDE_ICON: [Part; 4] = [
    shapes::bar_x([0.0, -0.08, -0.11], 0.72, 0.24, tex::HIDE_LEATHER),
    shapes::bar_x([0.0, -0.08, 0.11], 0.72, 0.24, tex::HIDE_LEATHER),
    shapes::bar_x([0.0, 0.10, 0.0], 0.72, 0.22, tex::HIDE_LEATHER),
    part([0.0, 0.0, 0.0], [0.10, 0.36, 0.48], tex::STRAW),
];

/// Tied agricultural fertiliser sack (bottom = -0.34) for Bone Meal (P) and Blood Meal (N).
const fn meal_sack(fill_tex: u16, band_tex: u16) -> [Part; 4] {
    [
        shapes::cylinder([0.0, -0.12, 0.0], 0.58, 0.44, tex::BRAN),
        shapes::cylinder([0.0, -0.08, 0.0], 0.60, 0.12, band_tex),
        shapes::cylinder([0.0, 0.18, 0.0], 0.44, 0.16, fill_tex),
        shapes::cylinder([0.0, 0.30, 0.0], 0.26, 0.08, tex::STRAW),
    ]
}

const BONE_MEAL_ICON: [Part; 4] = meal_sack(tex::BONE_MEAL, tex::PIGMENT_WHITE);
const BLOOD_MEAL_ICON: [Part; 4] = meal_sack(tex::BLOOD_MEAL, tex::LAMP_RED);

/// Cast golden-ivory Tallow wax ingot cake on timber tray (bottom = -0.20).
const TALLOW_ICON: [Part; 3] = [
    part([0.0, -0.16, 0.0], [0.68, 0.08, 0.56], tex::PLANKS),
    part([0.0, 0.0, 0.0], [0.58, 0.24, 0.46], tex::TALLOW_WAX),
    part([0.0, 0.15, 0.0], [0.44, 0.06, 0.34], tex::TALLOW_WAX),
];

pub(super) fn parts(item: ItemId) -> &'static [Part] {
    match item {
        item::PASTURE_GATE_ITEM => &PASTURE_GATE_ICON,
        item::WOOD_FENCE_ITEM => &WOOD_FENCE_ICON,
        item::MILK => &MILK_ICON,
        item::EGGS => &EGGS_ICON,
        item::WOOL => &WOOL_ICON,
        item::MANURE => &MANURE_ICON,
        item::CATTLE_CRATE => &CATTLE_CRATE_ICON,
        item::SHEEP_CRATE => &SHEEP_CRATE_ICON,
        item::PIG_CRATE => &PIG_CRATE_ICON,
        item::CHICKEN_CRATE => &CHICKEN_CRATE_ICON,
        item::CHEESE => &CHEESE_ICON,
        item::BUTTER => &BUTTER_ICON,
        item::WHEY => &WHEY_ICON,
        item::MEAT => &MEAT_ICON,
        item::HIDE => &HIDE_ICON,
        item::BONE_MEAL => &BONE_MEAL_ICON,
        item::BLOOD_MEAL => &BLOOD_MEAL_ICON,
        item::TALLOW => &TALLOW_ICON,
        _ => &[],
    }
}
