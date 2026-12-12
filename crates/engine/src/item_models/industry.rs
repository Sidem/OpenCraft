//! Hotbar-scale versions of vessels whose surrounding rings would cover the body in the icon painter.
//! Stack the courses bottom to top, with a cap and one contrasting fitting per vessel.

use super::shapes::{bar_x, cylinder, faced, frustum, Build};
use super::{part, Part};
use crate::block::{self, tex, BlockId};

pub(super) fn parts(block: BlockId) -> &'static [Part] {
    match block {
        block::SILO => &SILO,
        block::REACTOR => &REACTOR,
        block::ARC_FURNACE => &ARC,
        block::GAS_PLANT => &GAS,
        block::REFINERY => &REFINERY,
        block::CHEMICAL_PLANT => &CHEMICAL,
        block::ELECTROLYSER => &ELECTROLYSER,
        _ => &[],
    }
}

const BED: Part = faced([0.0, -0.46, 0.0], [0.92, 0.08, 0.86], tex::MAT_METAL, tex::FRAME);
const BRASS: u16 = tex::MAT_BRASS;
const DARK: u16 = tex::MAT_GUNMETAL;
const SILO: [Part; 7] = [
    cylinder([0.0, -0.46, 0.0], 0.70, 0.08, DARK),
    cylinder([0.0, -0.30, 0.0], 0.62, 0.24, tex::SILO_SIDE),
    cylinder([0.0, -0.155, 0.0], 0.66, 0.05, tex::FRAME),
    cylinder([0.0, 0.01, 0.0], 0.62, 0.28, tex::SILO_SIDE),
    cylinder([0.0, 0.175, 0.0], 0.66, 0.05, tex::FRAME),
    frustum([0.0, 0.29, 0.0], 0.63, 0.18, 0.58, tex::MAT_METAL),
    cylinder([0.0, 0.40, 0.0], 0.32, 0.04, tex::SILO_TOP),
];
const REACTOR: [Part; 10] = [
    BED,
    cylinder([0.0, -0.34, 0.0], 0.88, 0.16, tex::REACTOR_SIDE),
    cylinder([0.0, -0.065, 0.0], 0.76, 0.39, tex::REACTOR_SIDE),
    cylinder([0.0, 0.155, 0.0], 0.82, 0.05, DARK),
    frustum([0.0, 0.245, 0.0], 0.77, 0.13, 0.79, tex::CONCRETE),
    frustum([0.0, 0.36, 0.0], 0.61, 0.10, 0.50, tex::CONCRETE),
    cylinder([0.0, 0.43, 0.0], 0.32, 0.04, tex::REACTOR_TOP),
    cylinder([-0.07, 0.47, 0.0], 0.07, 0.04, BRASS),
    cylinder([0.07, 0.47, 0.0], 0.07, 0.04, BRASS),
    bar_x([0.38, -0.15, 0.0], 0.06, 0.23, BRASS),
];
const ARC: [Part; 12] = [
    BED,
    part([0.0, -0.02, -0.35], [0.14, 0.80, 0.12], tex::MAT_METAL),
    cylinder([0.0, -0.25, 0.0], 0.77, 0.34, tex::ARC_SIDE),
    cylinder([0.0, -0.05, 0.0], 0.81, 0.06, BRASS),
    frustum([0.0, 0.055, 0.0], 0.76, 0.15, 0.54, tex::ARC_TOP),
    cylinder([0.0, 0.26, -0.10], 0.07, 0.34, DARK),
    cylinder([-0.11, 0.26, 0.08], 0.07, 0.34, DARK),
    cylinder([0.11, 0.26, 0.08], 0.07, 0.34, DARK),
    part([0.0, 0.355, -0.24], [0.07, 0.06, 0.38], tex::COPPER_INGOT),
    part([-0.11, 0.33, -0.12], [0.075, 0.06, 0.49], tex::COPPER_INGOT),
    part([0.11, 0.33, -0.12], [0.075, 0.06, 0.49], tex::COPPER_INGOT),
    part([0.0, -0.28, 0.38], [0.23, 0.08, 0.07], tex::MAT_EMBER),
];

/// One capped column standing on the skid.
const fn vessel(x: f32, z: f32, d: f32, h: f32, shell: u16, cap: u16) -> [Part; 3] {
    [
        cylinder([x, -0.42 + h * 0.5, z], d, h, shell),
        cylinder([x, -0.39 + h, z], d * 1.08, 0.06, cap),
        frustum([x, -0.33 + h, z], d, 0.06, 0.6, shell),
    ]
}

const GAS: [Part; 10] = Build::new()
    .with(BED)
    .all(vessel(-0.2, -0.18, 0.31, 0.77, tex::GAS_PLANT_SIDE, BRASS))
    .all(vessel(0.20, -0.18, 0.23, 0.58, tex::GAS_PLANT_SIDE, BRASS))
    .with(bar_x([0.0, -0.25, 0.22], 0.8, 0.33, tex::GAS_PLANT_SIDE))
    .with(bar_x([0.40, -0.25, 0.22], 0.034, 0.32, BRASS))
    .with(bar_x([0.42, -0.25, 0.22], 0.025, 0.23, DARK))
    .done();
const REFINERY: [Part; 13] = Build::new()
    .with(BED)
    .all(vessel(-0.19, -0.18, 0.30, 0.79, tex::REFINERY_SIDE, tex::MAT_EMBER))
    .all(vessel(0.19, -0.23, 0.21, 0.59, tex::REFINERY_SIDE, tex::MAT_EMBER))
    .with(faced([0.0, -0.29, 0.20], [0.81, 0.26, 0.35], tex::REFINERY_TOP, tex::REFINERY_SIDE))
    .with(cylinder([-0.21, -0.05, 0.22], 0.20, 0.22, tex::REFINERY_SIDE))
    .with(cylinder([-0.21, 0.08, 0.22], 0.24, 0.04, BRASS))
    .with(cylinder([0.24, -0.02, 0.24], 0.08, 0.28, DARK))
    .with(frustum([0.24, 0.21, 0.24], 0.12, 0.18, 0.12, tex::LAMP_YELLOW))
    .with(bar_x([0.0, 0.10, -0.20], 0.38, 0.05, tex::MAT_METAL))
    .done();
const CHEMICAL: [Part; 10] = Build::new()
    .with(BED)
    .all(vessel(-0.22, -0.14, 0.40, 0.74, tex::CHEM_SIDE, tex::MAT_AETHER))
    .all(vessel(0.22, -0.14, 0.38, 0.48, tex::CHEM_SIDE, tex::MAT_AETHER))
    .with(bar_x([0.0, 0.26, -0.14], 0.46, 0.06, BRASS))
    .with(cylinder([0.22, 0.22, -0.14], 0.065, 0.15, BRASS))
    .with(bar_x([0.0, -0.28, 0.26], 0.74, 0.28, tex::CHEM_SIDE))
    .done();
const ELECTROLYSER: [Part; 9] = Build::new()
    .with(BED)
    .all(vessel(-0.22, -0.18, 0.36, 0.74, tex::ELECTROLYSER_SIDE, tex::MAT_AETHER))
    .all(vessel(0.22, -0.18, 0.36, 0.53, tex::PLASTIC, tex::MAT_EMBER))
    .with(faced([0.0, -0.27, 0.20], [0.86, 0.30, 0.38], tex::ELECTROLYSER_TOP, tex::ELECTROLYSER_SIDE))
    .with(bar_x([0.0, -0.08, 0.20], 0.70, 0.075, tex::COPPER_INGOT))
    .done();
