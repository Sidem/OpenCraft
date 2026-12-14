//! Item models for `FARM-STOCK`: the Pasture Gate and Wood Fence, what animals give (milk, eggs, wool, manure), and the
//! four livestock crates, each with its animal looking out. Food made from them is in `larder.rs`.
//! Every item's lowest part sits at `-size[1] / 2`. Another species: its parts and a `livestock_crate` round them.

use std::f32::consts::FRAC_PI_2;

use crate::block::tex;
use crate::item::{self, ItemId};

use super::shapes::{self, flank, Build};
use super::{part, turned, Part};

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

/// A steel milk churn: full body, sloping shoulder with a handle on each side, narrow neck and a wide lid
/// (bottom = -0.36).
const MILK_ICON: [Part; 12] = [
    shapes::cylinder([0.0, -0.34, 0.0], 0.50, 0.04, tex::MAT_METAL),
    shapes::cylinder([0.0, -0.14, 0.0], 0.47, 0.36, tex::MILK_CHURN),
    shapes::cylinder([0.0, 0.05, 0.0], 0.49, 0.03, tex::MAT_METAL),
    part([-0.27, 0.15, 0.0], [0.035, 0.15, 0.05], tex::MAT_GUNMETAL),
    part([-0.20, 0.215, 0.0], [0.14, 0.035, 0.05], tex::MAT_GUNMETAL),
    shapes::frustum([0.0, 0.135, 0.0], 0.47, 0.15, 0.58, tex::MILK_CHURN),
    part([0.20, 0.215, 0.0], [0.14, 0.035, 0.05], tex::MAT_GUNMETAL),
    part([0.27, 0.15, 0.0], [0.035, 0.15, 0.05], tex::MAT_GUNMETAL),
    shapes::cylinder([0.0, 0.25, 0.0], 0.27, 0.08, tex::MILK_CHURN),
    shapes::cylinder([0.0, 0.31, 0.0], 0.36, 0.04, tex::MAT_METAL),
    shapes::cylinder([0.0, 0.345, 0.0], 0.26, 0.03, tex::MAT_METAL),
    shapes::cylinder([0.0, 0.375, 0.0], 0.09, 0.03, tex::MAT_GUNMETAL),
];

/// Six brown and cream eggs standing in a moulded pulp tray (bottom = -0.18).
const EGGS_ICON: [Part; 20] = Build::new()
    .with(part([0.0, -0.15, 0.0], [0.76, 0.06, 0.54], tex::FISHMEAL))
    .with(part([0.0, -0.095, 0.0], [0.70, 0.05, 0.48], tex::FISHMEAL))
    .all(shapes::egg([-0.22, -0.07, -0.12], 0.19, 0.25, tex::EGG_SHELL))
    .all(shapes::egg([0.0, -0.07, -0.12], 0.19, 0.25, tex::EGG_SHELL))
    .all(shapes::egg([-0.22, -0.07, 0.12], 0.19, 0.25, tex::EGG_SHELL))
    .all(shapes::egg([0.22, -0.07, -0.12], 0.19, 0.25, tex::EGG_SHELL))
    .all(shapes::egg([0.0, -0.07, 0.12], 0.19, 0.25, tex::EGG_SHELL))
    .all(shapes::egg([0.22, -0.07, 0.12], 0.19, 0.25, tex::EGG_SHELL))
    .done();

/// A bundle of fleece bulging round its two cords (bottom = -0.27).
const WOOL_ICON: [Part; 8] = [
    flank([-0.34, 0.0, 0.0], [0.12, 0.36, 0.36], 1.42, 0.0, tex::WOOL_FLEECE),
    flank([-0.22, 0.0, 0.0], [0.12, 0.51, 0.51], 0.84, 0.0, tex::WOOL_FLEECE),
    flank([-0.145, 0.0, 0.0], [0.03, 0.43, 0.43], 1.0, 0.0, tex::HANDLE),
    flank([-0.065, 0.0, 0.0], [0.13, 0.43, 0.43], 1.26, 0.0, tex::WOOL_FLEECE),
    flank([0.065, 0.0, 0.0], [0.13, 0.54, 0.54], 0.80, 0.0, tex::WOOL_FLEECE),
    flank([0.145, 0.0, 0.0], [0.03, 0.43, 0.43], 1.0, 0.0, tex::HANDLE),
    flank([0.22, 0.0, 0.0], [0.12, 0.43, 0.43], 1.19, 0.0, tex::WOOL_FLEECE),
    flank([0.34, 0.0, 0.0], [0.12, 0.51, 0.51], 0.70, 0.0, tex::WOOL_FLEECE),
];

/// A muck heap with straw in it and a fork standing in its top (bottom = -0.25).
const MANURE_ICON: [Part; 10] = [
    shapes::frustum([0.0, -0.20, 0.0], 0.74, 0.10, 0.88, tex::MANURE_FYM),
    shapes::frustum([0.02, -0.10, -0.01], 0.62, 0.11, 0.74, tex::MANURE_FYM),
    turned([0.12, -0.10, 0.24], [0.20, 0.018, 0.025], 0.5, tex::STRAW),
    turned([0.25, -0.06, 0.06], [0.15, 0.018, 0.025], -0.8, tex::STRAW),
    shapes::frustum([-0.01, 0.0, 0.0], 0.44, 0.10, 0.62, tex::MANURE_FYM),
    turned([-0.02, 0.0, 0.18], [0.17, 0.018, 0.025], -0.3, tex::STRAW),
    shapes::frustum([0.0, 0.075, 0.0], 0.26, 0.06, 0.4, tex::MANURE_FYM),
    part([0.0, 0.11, 0.0], [0.10, 0.05, 0.025], tex::MAT_GUNMETAL),
    part([0.0, 0.29, 0.0], [0.035, 0.34, 0.035], tex::HANDLE),
    part([0.0, 0.47, 0.0], [0.15, 0.035, 0.035], tex::HANDLE),
];

/// A slatted timber crate `2 * half` high round `animal`, whose head looks out over its near sides: floor, posts and
/// slats, the far ones before the animal and the near ones after it.
const fn livestock_crate<const A: usize, const N: usize>(half: f32, animal: [Part; A]) -> [Part; N] {
    let (low, mid) = (-half + 0.14, -half + 0.28);
    let post = half * 1.25;
    let up = -half + post * 0.5;
    Build::new()
        .with(part([0.0, -half + 0.03, 0.0], [0.80, 0.06, 0.72], tex::PLANKS))
        .with(part([-0.37, up, -0.33], [0.06, post, 0.06], tex::LOG_SIDE))
        .with(part([0.0, low, -0.33], [0.70, 0.08, 0.03], tex::PLANKS))
        .with(part([0.0, mid, -0.33], [0.70, 0.08, 0.03], tex::PLANKS))
        .with(part([-0.37, low, 0.0], [0.03, 0.08, 0.62], tex::PLANKS))
        .with(part([-0.37, mid, 0.0], [0.03, 0.08, 0.62], tex::PLANKS))
        .all(animal)
        .with(part([0.37, up, -0.33], [0.06, post, 0.06], tex::LOG_SIDE))
        .with(part([-0.37, up, 0.33], [0.06, post, 0.06], tex::LOG_SIDE))
        .with(part([0.0, low, 0.33], [0.70, 0.08, 0.03], tex::PLANKS))
        .with(part([0.0, mid, 0.33], [0.70, 0.08, 0.03], tex::PLANKS))
        .with(part([0.37, low, 0.0], [0.03, 0.08, 0.62], tex::PLANKS))
        .with(part([0.37, mid, 0.0], [0.03, 0.08, 0.62], tex::PLANKS))
        .with(part([0.37, up, 0.33], [0.06, post, 0.06], tex::LOG_SIDE))
        .done()
}

/// The animals face the icon's viewer, down z. A cow: brown back, pale muzzle, ears and a pair of horns.
const COW: [Part; 9] = [
    flank([0.0, -0.04, -0.12], [0.36, 0.40, 0.52], 1.0, FRAC_PI_2, tex::BRAN),
    part([0.0, 0.16, 0.10], [0.20, 0.22, 0.14], tex::BRAN),
    part([-0.16, 0.24, 0.12], [0.12, 0.06, 0.04], tex::BRAN),
    part([0.16, 0.24, 0.12], [0.12, 0.06, 0.04], tex::BRAN),
    shapes::frustum([-0.10, 0.32, 0.10], 0.05, 0.10, 0.3, tex::PIGMENT_WHITE),
    shapes::frustum([0.10, 0.32, 0.10], 0.05, 0.10, 0.3, tex::PIGMENT_WHITE),
    part([0.0, 0.18, 0.18], [0.07, 0.18, 0.02], tex::PIGMENT_WHITE),
    part([0.0, 0.08, 0.19], [0.17, 0.10, 0.08], tex::PORCELAIN),
    part([0.0, 0.08, 0.235], [0.10, 0.03, 0.01], tex::PIGMENT_BLACK),
];

/// A sheep: a round fleece, a dark face under a woolly brow, dark ears.
const SHEEP: [Part; 7] = [
    flank([0.0, -0.06, -0.14], [0.20, 0.42, 0.50], 1.15, FRAC_PI_2, tex::WOOL_FLEECE),
    flank([0.0, -0.05, 0.04], [0.18, 0.46, 0.56], 0.72, FRAC_PI_2, tex::WOOL_FLEECE),
    part([-0.14, 0.16, 0.14], [0.11, 0.05, 0.04], tex::PIGMENT_BLACK),
    part([0.14, 0.16, 0.14], [0.11, 0.05, 0.04], tex::PIGMENT_BLACK),
    part([0.0, 0.10, 0.17], [0.16, 0.20, 0.14], tex::PIGMENT_BLACK),
    shapes::oval([0.0, 0.22, 0.14], [0.20, 0.09, 0.17], 0.7, tex::WOOL_FLEECE),
    part([0.0, 0.03, 0.245], [0.10, 0.04, 0.01], tex::MAT_GUNMETAL),
];

/// A pig: a long pink barrel, pricked ears and a flat snout with two nostrils.
const PIG: [Part; 8] = [
    flank([0.0, -0.06, -0.12], [0.44, 0.38, 0.46], 1.0, FRAC_PI_2, tex::PORK_CUT),
    part([0.0, 0.10, 0.14], [0.24, 0.22, 0.16], tex::PORK_CUT),
    turned([-0.10, 0.24, 0.14], [0.08, 0.09, 0.03], 0.3, tex::PORK_CUT),
    turned([0.10, 0.24, 0.14], [0.08, 0.09, 0.03], -0.3, tex::PORK_CUT),
    flank([0.0, 0.06, 0.25], [0.06, 0.11, 0.14], 1.0, FRAC_PI_2, tex::PORK_CUT),
    part([-0.032, 0.06, 0.282], [0.025, 0.04, 0.006], tex::PIGMENT_BLACK),
    part([0.032, 0.06, 0.282], [0.025, 0.04, 0.006], tex::PIGMENT_BLACK),
    part([0.0, 0.14, 0.222], [0.17, 0.025, 0.006], tex::PIGMENT_BLACK),
];

/// A white hen: round body, upright tail, red comb and wattle, yellow beak.
const HEN: [Part; 8] = [
    part([0.0, 0.08, -0.20], [0.10, 0.18, 0.08], tex::PIGMENT_WHITE),
    flank([0.0, -0.03, -0.12], [0.16, 0.16, 0.18], 1.8, FRAC_PI_2, tex::PIGMENT_WHITE),
    flank([0.0, -0.03, 0.04], [0.16, 0.28, 0.32], 0.6, FRAC_PI_2, tex::PIGMENT_WHITE),
    shapes::frustum([0.0, 0.13, 0.08], 0.16, 0.18, 0.75, tex::PIGMENT_WHITE),
    part([0.0, 0.245, 0.08], [0.03, 0.07, 0.11], tex::LAMP_RED),
    part([0.0, 0.16, 0.165], [0.045, 0.035, 0.07], tex::PIGMENT_YELLOW),
    part([0.0, 0.11, 0.15], [0.035, 0.05, 0.03], tex::LAMP_RED),
    part([0.0, 0.19, 0.12], [0.13, 0.025, 0.025], tex::PIGMENT_BLACK),
];

const CATTLE_CRATE_ICON: [Part; 22] = livestock_crate(0.37, COW);
const SHEEP_CRATE_ICON: [Part; 20] = livestock_crate(0.34, SHEEP);
const PIG_CRATE_ICON: [Part; 21] = livestock_crate(0.32, PIG);
const CHICKEN_CRATE_ICON: [Part; 21] = livestock_crate(0.28, HEN);

pub(super) fn parts(item: ItemId) -> &'static [Part] {
    match item {
        item::PASTURE_GATE_ITEM => &PASTURE_GATE_ICON,
        item::WOOD_FENCE_ITEM => &WOOD_FENCE_ICON,
        item::MILK => &MILK_ICON,
        item::EGGS => &EGGS_ICON,
        item::WOOL => &WOOL_ICON,
        item::MANURE => &MANURE_ICON,
        item::CATTLE_CRATE | item::CATTLE_PAIR => &CATTLE_CRATE_ICON,
        item::SHEEP_CRATE | item::SHEEP_PAIR => &SHEEP_CRATE_ICON,
        item::PIG_CRATE | item::PIG_PAIR => &PIG_CRATE_ICON,
        item::CHICKEN_CRATE | item::CHICKEN_PAIR => &CHICKEN_CRATE_ICON,
        _ => &[],
    }
}
