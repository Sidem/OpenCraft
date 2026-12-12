//! Item models for fishing (`FISH-HAND`): the two whole fish (a speckled cod, a silver herring) and the fishing rod;
//! and the Fish House's goods (`FOOD-FISH`): a tray of fillets, a tin of oil, a sack of meal.
//! A fish lies along x, head at -x: a pale belly under a darker back, narrowing to a forked tail. The rod
//! has two models: bowed with its line out for the icon and the ground, straight for the hand, which bends it.

use std::f32::consts::FRAC_PI_4;

use crate::block::tex;
use crate::item::{self, ItemId};

use super::machines::lean;
use super::shapes::{bar_x, cylinder, flank, frustum, open_sack, Build};
use super::{part, turned, Form, Part};

/// A fish `long` blocks long and `deep` deep, its back `back` and its belly `belly`, its head at -x: a snout, a full
/// body narrowing to the tail, two lobes of tail fin, an eye on each side, and `dark` fins.
const fn fish(long: f32, deep: f32, back: u16, belly: u16, dark: u16) -> [Part; 15] {
    let wide = deep * 0.58;
    let low = -deep * 0.09;
    [
        turned([-0.36 * long, deep * 0.10, -wide * 0.40], [0.035, 0.035, 0.02], 0.0, tex::PIGMENT_BLACK),
        flank([-0.39 * long, low, 0.0], [0.16 * long, deep * 0.42, wide * 0.5], 1.9, 0.0, belly),
        flank([-0.17 * long, low, 0.0], [0.28 * long, deep * 0.86, wide], 1.06, 0.0, belly),
        flank([0.09 * long, low, 0.0], [0.24 * long, deep * 0.88, wide], 0.55, 0.0, belly),
        flank([-0.41 * long, 0.0, 0.0], [0.16 * long, deep * 0.40, wide * 0.5], 1.9, 0.0, back),
        turned([-0.12 * long, deep * 0.50, 0.0], [0.16 * long, deep * 0.28, 0.018], 0.0, dark),
        flank([-0.19 * long, deep * 0.02, 0.0], [0.28 * long, deep * 0.80, wide * 1.02], 1.2, 0.0, back),
        turned([0.07 * long, deep * 0.43, 0.0], [0.12 * long, deep * 0.24, 0.018], 0.0, dark),
        flank([0.08 * long, deep * 0.02, 0.0], [0.26 * long, deep * 0.96, wide * 1.04], 0.52, 0.0, back),
        flank([0.29 * long, deep * 0.02, 0.0], [0.16 * long, deep * 0.50, wide * 0.54], 0.42, 0.0, back),
        turned([0.40 * long, deep * 0.02, 0.0], [0.07 * long, deep * 0.34, 0.02], 0.0, dark),
        turned([0.46 * long, deep * 0.26, 0.0], [0.08 * long, deep * 0.34, 0.02], 0.0, dark),
        turned([0.46 * long, -deep * 0.22, 0.0], [0.08 * long, deep * 0.34, 0.02], 0.0, dark),
        turned([-0.36 * long, deep * 0.10, wide * 0.40], [0.035, 0.035, 0.02], 0.0, tex::PIGMENT_BLACK),
        turned([-0.14 * long, -deep * 0.16, wide * 0.53], [0.12 * long, deep * 0.16, 0.02], 0.0, dark),
    ]
}

/// A cod: short and deep, sand-brown over a white belly (bottom = -0.19).
const WHITE_FISH_MODEL: [Part; 15] = fish(0.88, 0.38, tex::SAND, tex::PIGMENT_WHITE, tex::HANDLE);

/// A herring: long and slim, steel-blue over silver, so the two differ in outline too (bottom = -0.09).
const OILY_FISH_MODEL: [Part; 15] = fish(0.98, 0.18, tex::MAT_METAL, tex::PIGMENT_WHITE, tex::MAT_GUNMETAL);

/// A thin box leaned by `pitch` towards +z: a length of the bent rod.
const fn leant(center: [f32; 3], size: [f32; 3], pitch: f32, layer: u16) -> Part {
    Part { center, size, yaw: 0.0, tex: [layer; 3], form: Form::Lean(pitch) }
}

/// Fishing rod as it lies and on its icon (bottom = -0.48): a wooden rod with a wrapped grip and a drum reel, bowing
/// over to a red tip, with its line, a red and white float and a hook hanging from it.
const FISHING_ROD_MODEL: [Part; 17] = [
    part([0.0, 0.23, -0.213], [0.012, 0.42, 0.012], tex::PIGMENT_WHITE),
    part([0.0, -0.17, -0.213], [0.012, 0.16, 0.012], tex::PIGMENT_WHITE),
    part([0.0, -0.275, -0.213], [0.018, 0.07, 0.018], tex::STEEL),
    part([0.0, -0.31, -0.188], [0.018, 0.018, 0.068], tex::STEEL),
    part([0.0, -0.285, -0.162], [0.018, 0.05, 0.018], tex::STEEL),
    cylinder([0.0, -0.065, -0.213], 0.10, 0.07, tex::PIGMENT_WHITE),
    cylinder([0.0, 0.005, -0.213], 0.10, 0.07, tex::LAMP_RED),
    cylinder([0.0, 0.055, -0.213], 0.03, 0.05, tex::LAMP_RED),
    bar_x([0.0, -0.225, 0.144], 0.07, 0.15, tex::HANDLE),
    bar_x([0.04, -0.225, 0.144], 0.02, 0.06, tex::MAT_BRASS),
    leant([0.0, 0.4235, -0.1854], [0.022, 0.075, 0.022], -1.15, tex::LAMP_RED),
    leant([0.0, 0.3698, -0.1079], [0.026, 0.14, 0.026], -0.88, tex::STICK),
    leant([0.0, 0.2592, -0.0084], [0.032, 0.18, 0.032], -0.62, tex::STICK),
    leant([0.0, 0.0915, 0.0899], [0.038, 0.23, 0.038], -0.46, tex::STICK),
    leant([0.0, -0.1194, 0.181], [0.044, 0.25, 0.044], -0.36, tex::STICK),
    leant([0.0, -0.3558, 0.2616], [0.07, 0.27, 0.07], -0.30, tex::SAND),
    leant([0.0, -0.47, 0.297], [0.078, 0.025, 0.078], -0.30, tex::MAT_BRASS),
];

/// The middle of the held rod's reel (up, ahead) and how many of [`ROD_IN_HAND`]'s first parts turn with it.
pub const ROD_REEL: ([f64; 2], usize) = ([-0.27, -0.085], 5);
/// Width of the held rod's wood above the grip and at its tip.
const ROD_BUTT: f32 = 0.030;
const ROD_TIP: f32 = 0.011;

/// The same rod straight, as a hand holds it (`avatars/rod.rs` bends it): upright, its reel ahead (-z), gripped at the
/// wrapped butt. First the reel's drum, rims, crank and knob, last the wood in short lengths, butt to tip.
pub const ROD_IN_HAND: [Part; 20] = {
    let (y, z) = (ROD_REEL.0[0] as f32, ROD_REEL.0[1] as f32);
    let mut p = [part([0.0; 3], [0.0; 3], tex::STICK); 20];
    p[0] = bar_x([0.0, y, z], 0.05, 0.10, tex::PIGMENT_WHITE);
    p[1] = bar_x([-0.03, y, z], 0.014, 0.14, tex::HANDLE);
    p[2] = bar_x([0.03, y, z], 0.014, 0.14, tex::HANDLE);
    p[3] = part([-0.043, y + 0.022, z], [0.012, 0.075, 0.02], tex::MAT_BRASS);
    p[4] = bar_x([-0.064, y + 0.05, z], 0.04, 0.024, tex::MAT_GUNMETAL);
    p[5] = part([0.0, y, -0.022], [0.022, 0.11, 0.03], tex::MAT_BRASS);
    p[6] = cylinder([0.0, -0.395, 0.0], 0.05, 0.19, tex::SAND);
    p[7] = cylinder([0.0, -0.492, 0.0], 0.056, 0.016, tex::MAT_BRASS);
    p[8] = cylinder([0.0, -0.185, 0.0], 0.044, 0.05, tex::SAND);
    // The line's guides.
    p[9] = part([0.0, 0.0, -0.022], [0.012, 0.012, 0.03], tex::MAT_BRASS);
    p[10] = part([0.0, 0.2, -0.018], [0.010, 0.010, 0.026], tex::MAT_BRASS);
    p[11] = part([0.0, 0.36, -0.014], [0.008, 0.008, 0.022], tex::MAT_BRASS);
    // The wood: 0.8 long in eight lengths, each a little over so a bend leaves no gap; the last is the red tip.
    let mut i = 0;
    while i < 8 {
        let width = ROD_BUTT + (ROD_TIP - ROD_BUTT) * i as f32 / 8.0;
        let next = ROD_BUTT + (ROD_TIP - ROD_BUTT) * (i + 1) as f32 / 8.0;
        let layer = if i == 7 { tex::LAMP_RED } else { tex::STICK };
        let long = if i == 7 { 0.1 } else { 0.106 };
        p[12 + i] = frustum([0.0, -0.25 + 0.1 * i as f32, 0.0], width, long, next / width, layer);
        i += 1;
    }
    p
};

/// One long fillet at (z), its thick end at -x (two parts: the flesh, flat and tapering).
const fn fillet(x: f32, y: f32, z: f32) -> [Part; 2] {
    [
        flank([x - 0.12, y, z], [0.30, 0.075, 0.17], 0.92, 0.0, tex::FISH_FILLET),
        flank([x + 0.15, y, z], [0.24, 0.069, 0.156], 0.35, 0.0, tex::FISH_FILLET),
    ]
}

/// A timber tray of ice with three pale fillets laid side by side (bottom = -0.20).
const FISH_FILLET_MODEL: [Part; 13] = Build::new()
    .with(part([0.0, -0.17, 0.0], [0.76, 0.06, 0.60], tex::PLANKS))
    .with(part([0.0, -0.07, -0.28], [0.76, 0.14, 0.04], tex::PLANKS))
    .with(part([-0.36, -0.07, 0.0], [0.04, 0.14, 0.52], tex::PLANKS))
    .with(part([0.0, -0.08, 0.0], [0.68, 0.12, 0.52], tex::ICE))
    .all(fillet(-0.02, 0.01, -0.17))
    .all(fillet(0.02, 0.015, 0.0))
    .all(fillet(-0.02, 0.01, 0.17))
    .with(part([0.0, -0.07, 0.28], [0.76, 0.14, 0.04], tex::PLANKS))
    .with(part([0.36, -0.07, 0.0], [0.04, 0.14, 0.52], tex::PLANKS))
    .with(turned([0.24, 0.0, 0.17], [0.06, 0.05, 0.06], 0.6, tex::ICE))
    .done();

/// A square tin of amber Fish Oil: bright rims, a painted belly with a pale fish on it, a spout and a handle
/// (bottom = -0.36).
const FISH_OIL_MODEL: [Part; 11] = [
    part([0.0, -0.34, 0.0], [0.42, 0.04, 0.30], tex::MAT_METAL),
    part([0.0, -0.06, 0.0], [0.40, 0.52, 0.28], tex::FISH_OIL),
    part([0.0, 0.22, 0.0], [0.42, 0.04, 0.30], tex::MAT_METAL),
    flank([-0.05, -0.06, 0.141], [0.10, 0.06, 0.012], 2.0, 0.0, tex::PIGMENT_WHITE),
    flank([0.045, -0.06, 0.141], [0.10, 0.12, 0.012], 0.3, 0.0, tex::PIGMENT_WHITE),
    turned([0.11, -0.06, 0.142], [0.035, 0.10, 0.01], 0.0, tex::PIGMENT_WHITE),
    part([-0.13, 0.275, 0.0], [0.03, 0.07, 0.04], tex::MAT_GUNMETAL),
    part([-0.03, 0.32, 0.0], [0.23, 0.03, 0.04], tex::MAT_GUNMETAL),
    part([0.07, 0.275, 0.0], [0.03, 0.07, 0.04], tex::MAT_GUNMETAL),
    cylinder([0.14, 0.26, 0.05], 0.09, 0.05, tex::MAT_METAL),
    cylinder([0.14, 0.305, 0.05], 0.11, 0.05, tex::MAT_BRASS),
];

/// An open sack of brown Fishmeal, a fish's tail standing out of it: nothing like Bone Meal's tied sack, even small
/// (bottom = -0.34).
const FISHMEAL_MODEL: [Part; 9] = Build::new()
    .all(open_sack([0.0, -0.34, 0.0], 0.50, 0.38, tex::SAND, tex::FISHMEAL))
    .with(frustum([0.0, 0.09, 0.0], 0.20, 0.18, 0.40, tex::MAT_METAL))
    .with(lean([0.06, 0.245, -0.06], [0.04, 0.20, 0.09], FRAC_PI_4, -0.75, tex::MAT_METAL))
    .with(lean([-0.06, 0.245, 0.06], [0.04, 0.20, 0.09], FRAC_PI_4, 0.75, tex::MAT_METAL))
    .done();

pub(super) fn parts(id: ItemId) -> &'static [Part] {
    match id {
        item::WHITE_FISH => &WHITE_FISH_MODEL,
        item::OILY_FISH => &OILY_FISH_MODEL,
        item::FISHING_ROD => &FISHING_ROD_MODEL,
        item::FISH_FILLET => &FISH_FILLET_MODEL,
        item::FISH_OIL => &FISH_OIL_MODEL,
        item::FISHMEAL => &FISHMEAL_MODEL,
        _ => &[],
    }
}
