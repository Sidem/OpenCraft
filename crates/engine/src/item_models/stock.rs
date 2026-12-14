//! Item models of raw and semi-finished stock: the stick, heaps of crushed and washed ore, sulfur and quicklime, the
//! silicon boule, aluminium, plastic sheets, coins, the wafer, scrap and the logs of every wood (round, though blocks). Mostly one material each; the shape says
//! what the thing is. Add a model as a const and a row in `parts`.

use std::f32::consts::FRAC_PI_4;

use super::shapes::{bar_x, cone_x, cylinder, pile, Build};
use super::{part, turned, Part};
use crate::block::{self, tex};
use crate::item::{
    ItemId, ALUMINIUM_INGOT, ALUMINIUM_PLATE, COIN, COPPER_INGOT, CRUSHED_BAUXITE, CRUSHED_COPPER, CRUSHED_IRON,
    FIRST_WOOD_LOG, IRON_INGOT, IRON_PLATE, PIGMENT_BLACK, PIGMENT_BLUE, PIGMENT_GREEN, PIGMENT_RED, PIGMENT_WHITE,
    PIGMENT_YELLOW, PLASTIC, QUICKLIME, SCRAP_METAL, SILICON, STEEL_INGOT, STEEL_PLATE, STICK, SULFUR, WAFER,
    WASHED_BAUXITE, WASHED_COPPER, WASHED_IRON,
};

/// Whether `item` is a heap of loose stuff (crushed and washed ore, sulfur, quicklime): small lumps that ride a belt
/// bigger than their proportions say (`factory::belt::ride_unit`).
pub fn is_heap(item: ItemId) -> bool {
    tint_pigment(item).is_some()
        || matches!(
            item,
            CRUSHED_IRON
                | CRUSHED_COPPER
                | CRUSHED_BAUXITE
                | WASHED_IRON
                | WASHED_COPPER
                | WASHED_BAUXITE
                | SULFUR
                | QUICKLIME
                | PIGMENT_RED
                | PIGMENT_GREEN
                | PIGMENT_BLACK
                | PIGMENT_WHITE
                | PIGMENT_YELLOW
        )
}

/// The `HUES` index of a mixed-hue pigment (ids `PIGMENT_BLUE` on, in order), if `item` is one.
fn tint_pigment(item: ItemId) -> Option<usize> {
    let i = item.0.checked_sub(PIGMENT_BLUE.0)? as usize;
    (i < block::TINT_COUNT).then_some(i)
}

pub(super) fn parts(item: ItemId) -> &'static [Part] {
    if let Some(i) = tint_pigment(item) {
        return &TINT_HEAPS[i];
    }
    match item {
        STICK => &STICK_MODEL,
        CRUSHED_IRON => &CRUSHED_IRON_HEAP,
        CRUSHED_COPPER => &CRUSHED_COPPER_HEAP,
        CRUSHED_BAUXITE => &CRUSHED_BAUXITE_HEAP,
        WASHED_IRON => &WASHED_IRON_HEAP,
        WASHED_COPPER => &WASHED_COPPER_HEAP,
        WASHED_BAUXITE => &WASHED_BAUXITE_HEAP,
        SULFUR => &SULFUR_HEAP,
        QUICKLIME => &QUICKLIME_HEAP,
        PIGMENT_RED => &RED_PIGMENT_HEAP,
        PIGMENT_GREEN => &GREEN_PIGMENT_HEAP,
        PIGMENT_BLACK => &BLACK_PIGMENT_HEAP,
        PIGMENT_WHITE => &WHITE_PIGMENT_HEAP,
        PIGMENT_YELLOW => &YELLOW_PIGMENT_HEAP,
        IRON_INGOT => &IRON_BAR,
        COPPER_INGOT => &COPPER_BAR,
        IRON_PLATE => &IRON_SHEET,
        STEEL_INGOT => &STEEL_BAR,
        STEEL_PLATE => &STEEL_SHEET,
        SILICON => &BOULE,
        ALUMINIUM_INGOT => &ALUMINIUM_BAR,
        ALUMINIUM_PLATE => &ALUMINIUM_SHEET,
        PLASTIC => &PLASTIC_SHEETS,
        COIN => &COINS,
        WAFER => &WAFER_DISC,
        SCRAP_METAL => &SCRAP_HEAP,
        LOG_ITEM => &OAK_LOG,
        BIRCH_ITEM => &BIRCH_LOG_MODEL,
        SNAG_ITEM => &SNAG_LOG_MODEL,
        id if (FIRST_WOOD_LOG.0..FIRST_WOOD_LOG.0 + WOOD_LOGS.len() as u16).contains(&id.0) => {
            &WOOD_LOGS[(id.0 - FIRST_WOOD_LOG.0) as usize]
        }
        _ => &[],
    }
}

const LOG_ITEM: ItemId = ItemId::block(block::LOG);
const BIRCH_ITEM: ItemId = ItemId::block(block::BIRCH_LOG);
const SNAG_ITEM: ItemId = ItemId::block(block::SNAG_LOG);

/// A log lying along x, as round and as thick as its trunk in the world (`mesher/logs.rs` `radius`), end grain on its
/// cut ends, resting on the cube's floor.
const fn log(d: f32, side: u16) -> [Part; 1] {
    let mut p = bar_x([0.0, -0.5 + d * 0.5, 0.0], 0.92, d, side);
    p.tex = [tex::LOG_TOP, side, tex::LOG_TOP];
    [p]
}
const OAK_LOG: [Part; 1] = log(0.8, tex::LOG_SIDE);
const BIRCH_LOG_MODEL: [Part; 1] = log(0.6, tex::BIRCH_SIDE);
const SNAG_LOG_MODEL: [Part; 1] = log(0.7, tex::DEAD_SIDE);
/// The other woods' logs (item::FIRST_WOOD_LOG order), each as thick as its trunk, then a bamboo cane.
static WOOD_LOGS: [[Part; 1]; 9] = [
    log(0.6, tex::BIRCH_SIDE),
    log(0.72, tex::PINE_SIDE),
    log(0.68, tex::PALM_SIDE),
    log(0.76, tex::CHERRY_SIDE),
    log(0.84, tex::BAOBAB_SIDE),
    log(0.76, tex::ACACIA_SIDE),
    log(0.84, tex::REDWOOD_SIDE),
    log(0.72, tex::EUCALYPTUS_SIDE),
    log(0.26, tex::BAMBOO_SIDE),
];

/// A crooked stick: two lengths meeting at a slight bend, and a twig.
const STICK_MODEL: [Part; 3] = [
    turned([-0.21, 0.0, 0.01], [0.52, 0.09, 0.09], 0.07, tex::STICK),
    turned([0.22, 0.0, -0.01], [0.46, 0.08, 0.08], -0.05, tex::STICK),
    turned([0.08, -0.005, 0.08], [0.18, 0.05, 0.05], -0.7, tex::STICK),
];

const CRUSHED_IRON_HEAP: [Part; 8] = pile(tex::CRUSHED_IRON);
const CRUSHED_COPPER_HEAP: [Part; 8] = pile(tex::CRUSHED_COPPER);
const CRUSHED_BAUXITE_HEAP: [Part; 8] = pile(tex::CRUSHED_BAUXITE);
const WASHED_IRON_HEAP: [Part; 8] = pile(tex::WASHED_IRON);
const WASHED_COPPER_HEAP: [Part; 8] = pile(tex::WASHED_COPPER);
const WASHED_BAUXITE_HEAP: [Part; 8] = pile(tex::WASHED_BAUXITE);
const SULFUR_HEAP: [Part; 8] = pile(tex::SULFUR);
const QUICKLIME_HEAP: [Part; 8] = pile(tex::QUICKLIME);
/// The mixed-hue pigments' heaps, textured with their concrete's layer (no layer of their own).
static TINT_HEAPS: [[Part; 8]; block::TINT_COUNT] = {
    let mut t = [pile(tex::tint_layer(0)); block::TINT_COUNT];
    let mut i = 1;
    while i < block::TINT_COUNT {
        t[i] = pile(tex::tint_layer(i as u16));
        i += 1;
    }
    t
};
const RED_PIGMENT_HEAP: [Part; 8] = pile(tex::PIGMENT_RED);
const GREEN_PIGMENT_HEAP: [Part; 8] = pile(tex::PIGMENT_GREEN);
const BLACK_PIGMENT_HEAP: [Part; 8] = pile(tex::PIGMENT_BLACK);
const WHITE_PIGMENT_HEAP: [Part; 8] = pile(tex::PIGMENT_WHITE);
const YELLOW_PIGMENT_HEAP: [Part; 8] = pile(tex::PIGMENT_YELLOW);

/// A silicon boule lying on its side, as it is pulled from the melt: a short cone of a tail, the long round body, the
/// shoulder narrowing to the thin seed neck at the front (+x). Back to front for the icon.
const BOULE: [Part; 4] = Build::new()
    .with(cone_x([-0.37, 0.0, 0.0], 0.12, 0.2, 1.8, tex::SILICON))
    .with(bar_x([0.0, 0.0, 0.0], 0.62, 0.36, tex::SILICON))
    .with(cone_x([0.36, 0.0, 0.0], 0.1, 0.36, 0.3, tex::SILICON))
    .with(bar_x([0.435, 0.0, 0.0], 0.05, 0.07, tex::SILICON))
    .done();

/// Warm sand-cast pig-iron ingot: wide base flange, tapered foundry body, recessed top pouring trough between raised
/// end lips (`-x` then `+x` back-to-front). Floor at -0.225.
const IRON_BAR: [Part; 5] = [
    part([0.0, -0.175, 0.0], [0.88, 0.10, 0.50], tex::IRON_INGOT),
    part([0.0, -0.065, 0.0], [0.78, 0.12, 0.42], tex::IRON_INGOT),
    part([0.0, 0.040, 0.0], [0.66, 0.09, 0.34], tex::IRON_INGOT),
    part([-0.25, 0.105, 0.0], [0.14, 0.04, 0.30], tex::IRON_PLATE),
    part([0.25, 0.105, 0.0], [0.14, 0.04, 0.30], tex::IRON_PLATE),
];

/// Warm orange cast copper bar: stepped trapezoidal bar with a bright stamped centre ridge. Floor at -0.225.
const COPPER_BAR: [Part; 4] = [
    part([0.0, -0.175, 0.0], [0.88, 0.10, 0.50], tex::COPPER_INGOT),
    part([0.0, -0.060, 0.0], [0.78, 0.13, 0.42], tex::COPPER_INGOT),
    part([0.0, 0.050, 0.0], [0.66, 0.09, 0.34], tex::COPPER_INGOT),
    part([0.0, 0.110, 0.0], [0.42, 0.03, 0.16], tex::COPPER_INGOT),
];

/// Dark blued carbon-steel billets: a 2+1 pyramid bundle of three heavy squared mill billets bound with steel
/// strapping bands. Floor at -0.225.
const STEEL_BAR: [Part; 7] = [
    part([0.0, -0.115, -0.145], [0.92, 0.22, 0.22], tex::STEEL_INGOT),
    part([0.0, -0.115, 0.145], [0.92, 0.22, 0.22], tex::STEEL_INGOT),
    part([-0.24, -0.110, 0.0], [0.06, 0.23, 0.53], tex::MAT_METAL),
    part([0.24, -0.110, 0.0], [0.06, 0.23, 0.53], tex::MAT_METAL),
    part([0.0, 0.095, 0.0], [0.92, 0.20, 0.22], tex::STEEL_INGOT),
    part([-0.24, 0.095, 0.0], [0.06, 0.215, 0.24], tex::MAT_METAL),
    part([0.24, 0.095, 0.0], [0.06, 0.215, 0.24], tex::MAT_METAL),
];

/// Bright mirror-silver extruded aluminium T-ingot: narrow cast keel under a wide overhanging flange deck topped with
/// three transverse remelt cooling ribs. Floor at -0.225.
const ALUMINIUM_BAR: [Part; 5] = [
    part([0.0, -0.155, 0.0], [0.88, 0.14, 0.24], tex::ALUMINIUM_INGOT),
    part([0.0, -0.025, 0.0], [0.92, 0.12, 0.52], tex::ALUMINIUM_INGOT),
    part([-0.28, 0.070, 0.0], [0.16, 0.07, 0.48], tex::ALUMINIUM_PLATE),
    part([0.0, 0.070, 0.0], [0.16, 0.07, 0.48], tex::ALUMINIUM_PLATE),
    part([0.28, 0.070, 0.0], [0.16, 0.07, 0.48], tex::ALUMINIUM_PLATE),
];

/// Warm rolled iron plate: classic flat square sheet with a stamped recessed inner panel and four dark forged corner
/// rivets. Floor at -0.070.
const IRON_SHEET: [Part; 6] = [
    part([0.0, -0.030, 0.0], [0.84, 0.08, 0.84], tex::IRON_PLATE),
    part([0.0, 0.020, 0.0], [0.62, 0.025, 0.62], tex::IRON_INGOT),
    part([-0.34, 0.022, -0.34], [0.07, 0.03, 0.07], tex::MAT_GUNMETAL),
    part([0.34, 0.022, -0.34], [0.07, 0.03, 0.07], tex::MAT_GUNMETAL),
    part([-0.34, 0.022, 0.34], [0.07, 0.03, 0.07], tex::MAT_GUNMETAL),
    part([0.34, 0.022, 0.34], [0.07, 0.03, 0.07], tex::MAT_GUNMETAL),
];

/// Heavy dark blued-steel armor plate: thick notched-corner structural slab reinforced with bold raised H-frame
/// stiffening ribs and four bright machined hex bolts. Floor at -0.070.
const STEEL_SHEET: [Part; 10] = [
    part([0.0, 0.005, 0.0], [0.90, 0.15, 0.58], tex::STEEL_PLATE),
    part([0.0, 0.005, -0.37], [0.58, 0.15, 0.16], tex::STEEL_PLATE),
    part([0.0, 0.005, 0.37], [0.58, 0.15, 0.16], tex::STEEL_PLATE),
    part([0.0, 0.115, -0.24], [0.76, 0.08, 0.15], tex::STEEL_INGOT),
    part([0.0, 0.115, 0.0], [0.22, 0.08, 0.44], tex::STEEL_BEAM),
    part([0.0, 0.115, 0.24], [0.76, 0.08, 0.15], tex::STEEL_INGOT),
    part([-0.28, 0.170, -0.24], [0.08, 0.04, 0.08], tex::MAT_METAL),
    part([0.28, 0.170, -0.24], [0.08, 0.04, 0.08], tex::MAT_METAL),
    part([-0.28, 0.170, 0.24], [0.08, 0.04, 0.08], tex::MAT_METAL),
    part([0.28, 0.170, 0.24], [0.08, 0.04, 0.08], tex::MAT_METAL),
];

/// Ultra-bright mirror-silver aerospace aluminium sheet stock: a rolled cylindrical metal coil along the back edge
/// unrolling into a wafer-thin flat silver sheet with three crisp parallel stiffening flutes. Floor at -0.070.
const ALUMINIUM_SHEET: [Part; 6] = [
    bar_x([0.0, 0.06, -0.28], 0.86, 0.26, tex::ALUMINIUM_PLATE),
    bar_x([0.425, 0.06, -0.28], 0.02, 0.10, tex::MAT_GUNMETAL),
    part([0.0, -0.048, 0.08], [0.86, 0.044, 0.68], tex::ALUMINIUM_PLATE),
    part([0.0, -0.016, -0.08], [0.82, 0.024, 0.065], tex::ALUMINIUM_INGOT),
    part([0.0, -0.016, 0.10], [0.82, 0.024, 0.065], tex::ALUMINIUM_INGOT),
    part([0.0, -0.016, 0.28], [0.82, 0.024, 0.065], tex::ALUMINIUM_INGOT),
];

/// A stack of three white plastic sheets, each turned a little off the one below.
const PLASTIC_SHEETS: [Part; 3] = [
    turned([0.0, -0.04, 0.0], [0.78, 0.035, 0.52], 0.0, tex::PLASTIC),
    turned([0.01, -0.005, 0.01], [0.78, 0.035, 0.52], 0.07, tex::PLASTIC),
    turned([-0.01, 0.03, 0.0], [0.76, 0.035, 0.5], -0.05, tex::PLASTIC),
];

/// A brass coin centred at `c`: a disc with a raised face.
const fn coin(c: [f32; 3]) -> [Part; 2] {
    Build::new()
        .with(cylinder(c, 0.46, 0.05, tex::MAT_BRASS))
        .with(cylinder([c[0], c[1] + 0.006, c[2]], 0.3, 0.05, tex::MAT_BRASS))
        .done()
}

/// Two coins, the top one slid aside onto the first.
const COINS: [Part; 4] = Build::new().all(coin([-0.05, -0.035, -0.03])).all(coin([0.06, 0.025, 0.05])).done();

/// A polished silicon wafer: one thin round disc, its face etched all over with a grid of dies (`tex::WAFER`, cut off
/// by its round edge as a real wafer's are).
const WAFER_DISC: [Part; 1] =
    [Part { tex: [tex::WAFER, tex::MAT_GUNMETAL, tex::WAFER], ..cylinder([0.0, -0.025, 0.0], 0.66, 0.03, 0) }];

/// A jumble of scrap: bent rusty plates, a length of girder, a broken housing, a pipe and a bolt.
const SCRAP_HEAP: [Part; 7] = [
    turned([-0.12, -0.11, -0.1], [0.4, 0.05, 0.3], 0.4, tex::RUST_PLATE),
    turned([0.1, -0.1, -0.12], [0.36, 0.08, 0.1], 1.2, tex::RUST_GIRDER),
    turned([-0.16, -0.06, 0.1], [0.3, 0.05, 0.22], -0.5, tex::RUST_PLATE),
    turned([0.14, -0.08, 0.12], [0.2, 0.14, 0.18], 0.3, tex::RUST_MACHINE),
    turned([-0.02, -0.01, 0.0], [0.32, 0.06, 0.06], 0.9, tex::MAT_GUNMETAL),
    turned([0.04, 0.04, -0.06], [0.22, 0.04, 0.16], -0.2, tex::RUST_PLATE),
    turned([0.21, -0.12, -0.03], [0.07, 0.06, 0.07], FRAC_PI_4, tex::MAT_METAL),
];
