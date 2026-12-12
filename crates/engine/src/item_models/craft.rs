//! Item models of vehicles and containers: the three quad-rotor drones, the locomotive and wagon (scaled from their
//! models on the rails, `factory/trains/model.rs`), the rail signal, the fluid barrels and the light frame.
//! Add a const and a `parts` row.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use super::shapes::{cylinder, Build, EMPTY};
use super::{part, turned, Axis, Form, Part};
use crate::block::tex;
use crate::factory::trains::model::{CarBox, LOCOMOTIVE_BOXES, WAGON_BOXES};
use crate::item::{
    ItemId, ACID_BARREL, CARGO_DRONE, CRUDE_BARREL, DIESEL_BARREL, DRONE, EMPTY_BARREL, ETHANE_BARREL, ETHYLENE_BARREL,
    FORKLIFT, HEAVY_OIL_BARREL, HYDROGEN_BARREL, LIGHT_FRAME, LOCOMOTIVE, LPG_BARREL, LUBRICANT_BARREL, LYE_BARREL,
    METHANE_BARREL, NAPHTHA_BARREL, OXYGEN_BARREL, PALLET_JACK, PERSONAL_DRONE, PURE_WATER_BARREL, RAIL_SIGNAL,
    RAW_GAS_BARREL, ROCKET_FUEL_BARREL, WAGON,
};

const METAL: u16 = tex::MAT_METAL;
const GUNMETAL: u16 = tex::MAT_GUNMETAL;
const RUBBER: u16 = tex::MAT_RUBBER;

pub(super) fn parts(item: ItemId) -> &'static [Part] {
    match item {
        DRONE => &DRONE_MODEL,
        PERSONAL_DRONE => &PERSONAL_DRONE_MODEL,
        CARGO_DRONE => &CARGO_DRONE_MODEL,
        LOCOMOTIVE => &LOCO,
        WAGON => &WAGON_MODEL,
        RAIL_SIGNAL => &SIGNAL,
        PALLET_JACK => &PALLET_JACK_MODEL,
        FORKLIFT => &FORKLIFT_MODEL,
        EMPTY_BARREL => &EMPTY_DRUM,
        CRUDE_BARREL => &CRUDE_DRUM,
        NAPHTHA_BARREL => &NAPHTHA_DRUM,
        DIESEL_BARREL => &DIESEL_DRUM,
        HEAVY_OIL_BARREL => &HEAVY_OIL_DRUM,
        ACID_BARREL => &ACID_DRUM,
        LYE_BARREL => &LYE_DRUM,
        LUBRICANT_BARREL => &LUBRICANT_DRUM,
        HYDROGEN_BARREL => &HYDROGEN_DRUM,
        OXYGEN_BARREL => &OXYGEN_DRUM,
        PURE_WATER_BARREL => &PURE_WATER_DRUM,
        ROCKET_FUEL_BARREL => &ROCKET_FUEL_DRUM,
        RAW_GAS_BARREL => &RAW_GAS_DRUM,
        METHANE_BARREL => &METHANE_DRUM,
        ETHANE_BARREL => &ETHANE_DRUM,
        LPG_BARREL => &LPG_DRUM,
        ETHYLENE_BARREL => &ETHYLENE_DRUM,
        LIGHT_FRAME => &FRAME,
        _ => &[],
    }
}

/// A quad-rotor `s` times the size of a drone: skids, two crossed gunmetal arms with a motor at each tip, a white
/// body under a cover in `cover`, `under` slung beneath it, and a two-blade rotor on each motor.
const fn quad(cover: u16, s: f32, under: Part) -> [Part; 15] {
    let t = 0.233 * s;
    const fn motor(x: f32, z: f32, s: f32) -> Part {
        turned([x, 0.0, z], [0.08 * s, 0.08 * s, 0.08 * s], FRAC_PI_4, GUNMETAL)
    }
    const fn rotor(x: f32, z: f32, yaw: f32, s: f32) -> Part {
        turned([x, 0.05 * s, z], [0.32 * s, 0.008, 0.04 * s], yaw, RUBBER)
    }
    [
        part([-0.1 * s, -0.12 * s, 0.0], [0.03 * s, 0.03 * s, 0.36 * s], GUNMETAL),
        part([0.1 * s, -0.12 * s, 0.0], [0.03 * s, 0.03 * s, 0.36 * s], GUNMETAL),
        turned([0.0, -0.02 * s, 0.0], [0.66 * s, 0.04 * s, 0.05 * s], FRAC_PI_4, GUNMETAL),
        turned([0.0, -0.02 * s, 0.0], [0.66 * s, 0.04 * s, 0.05 * s], -FRAC_PI_4, GUNMETAL),
        motor(-t, -t, s),
        motor(t, -t, s),
        motor(-t, t, s),
        under,
        part([0.0, -0.02 * s, 0.0], [0.22 * s, 0.1 * s, 0.26 * s], tex::PLASTIC),
        part([0.0, 0.04 * s, 0.0], [0.16 * s, 0.03 * s, 0.2 * s], cover),
        motor(t, t, s),
        rotor(-t, -t, 0.3, s),
        rotor(t, -t, 1.2, s),
        rotor(-t, t, 2.0, s),
        rotor(t, t, 0.7, s),
    ]
}

/// The construction drone: an ember cover and a camera under its nose.
const DRONE_MODEL: [Part; 15] = quad(tex::MAT_EMBER, 1.0, part([0.0, -0.08, 0.12], [0.07, 0.05, 0.07], GUNMETAL));
/// The personal drone as it flies (`companion_view.rs`), nose to +x: skids, carbon arms out to four round motors, a
/// pale moulded shell with a teal canopy and a battery on its back, a camera on its gimbal under the nose, and a
/// two-blade prop on each motor. Back to front for the icon.
const PERSONAL_DRONE_MODEL: [Part; 22] = {
    const T: f32 = 0.2;
    const fn motor(x: f32, z: f32) -> Part {
        cylinder([x, -0.01, z], 0.065, 0.055, GUNMETAL)
    }
    const fn prop(x: f32, z: f32, yaw: f32) -> Part {
        turned([x, 0.03, z], [0.26, 0.006, 0.035], yaw, RUBBER)
    }
    Build::new()
        .with(part([0.0, -0.11, -0.065], [0.26, 0.014, 0.014], GUNMETAL))
        .with(part([0.0, -0.11, 0.065], [0.26, 0.014, 0.014], GUNMETAL))
        .with(turned([0.0, -0.02, 0.0], [0.58, 0.024, 0.032], FRAC_PI_4, tex::DRONE_CARBON))
        .with(turned([0.0, -0.02, 0.0], [0.58, 0.024, 0.032], -FRAC_PI_4, tex::DRONE_CARBON))
        .with(motor(-T, -T))
        .with(prop(-T, -T, 0.4))
        .with(motor(T, -T))
        .with(prop(T, -T, 1.9))
        .with(motor(-T, T))
        .with(prop(-T, T, 2.6))
        .with(part([0.0, -0.06, 0.0], [0.24, 0.03, 0.17], GUNMETAL))
        .with(part([0.0, -0.025, 0.0], [0.28, 0.06, 0.19], tex::DRONE_SHELL))
        .with(part([0.02, 0.015, 0.0], [0.19, 0.025, 0.14], tex::MAT_AETHER))
        .with(part([-0.06, 0.035, 0.0], [0.1, 0.022, 0.1], GUNMETAL))
        .with(part([-0.06, 0.047, 0.0], [0.07, 0.004, 0.03], tex::LAMP_GREEN))
        .with(part([0.15, -0.025, 0.0], [0.02, 0.045, 0.11], tex::DRONE_SHELL))
        .with(part([0.12, -0.075, 0.0], [0.03, 0.04, 0.03], GUNMETAL))
        .with(cylinder([0.13, -0.1, 0.0], 0.05, 0.045, GUNMETAL))
        .with(part([0.158, -0.1, 0.0], [0.01, 0.026, 0.026], tex::CAB_GLASS))
        .with(motor(T, T))
        .with(prop(T, T, 0.9))
        .with(part([T, -0.045, T], [0.02, 0.012, 0.02], tex::LAMP_GREEN))
        .done()
};
/// The cargo drone: a crate slung under it.
const CARGO_DRONE_MODEL: [Part; 15] =
    quad(tex::MAT_EMBER, 1.0, part([0.0, -0.19, 0.0], [0.26, 0.16, 0.26], tex::BOX_SIDE));

/// A train car's boxes as an item: scaled by `s`, nose to +x (the car's nose is at -z), its middle height `mid` at the
/// centre, sorted back to front (by x + y + z) for the icon.
const fn car<const N: usize>(boxes: &[CarBox; N], s: f32, mid: f32) -> [Part; N] {
    let mut out = [EMPTY; N];
    let mut i = 0;
    while i < N {
        let (x, y, z, size, layer, shape) = boxes[i];
        let c = [-z as f32 * s, (y as f32 - mid) * s, x as f32 * s];
        // The car's x is the item's z and the other way round; a leaning part (it leans about its own x) is turned a
        // quarter instead.
        out[i] = match shape {
            Form::Lean(_) => turned(c, [size[0] * s, size[1] * s, size[2] * s], FRAC_PI_2, layer),
            _ => part(c, [size[2] * s, size[1] * s, size[0] * s], layer),
        };
        out[i].form = match shape {
            Form::Round(Axis::X, t) => Form::Round(Axis::Z, t),
            Form::Round(Axis::Z, t) => Form::Round(Axis::X, t),
            s => s,
        };
        let mut j = i;
        while j > 0 && depth(&out[j - 1]) > depth(&out[j]) {
            out.swap(j - 1, j);
            j -= 1;
        }
        i += 1;
    }
    out
}

const fn depth(p: &Part) -> f32 {
    p.center[0] + p.center[1] + p.center[2]
}

const LOCO: [Part; 37] = car(&LOCOMOTIVE_BOXES, 0.35, 0.667);
const WAGON_MODEL: [Part; 17] = car(&WAGON_BOXES, 0.36, 0.515);

/// A rail signal: a gunmetal footing, a steel post, the signal head with green over red lamps under their hoods.
const SIGNAL: [Part; 7] = [
    part([0.0, -0.37, 0.0], [0.2, 0.06, 0.2], GUNMETAL),
    part([0.0, -0.06, 0.0], [0.05, 0.56, 0.05], METAL),
    part([0.0, 0.24, 0.0], [0.14, 0.3, 0.1], GUNMETAL),
    part([0.0, 0.32, 0.06], [0.07, 0.07, 0.02], tex::LAMP_GREEN),
    part([0.0, 0.17, 0.06], [0.07, 0.07, 0.02], tex::LAMP_RED),
    part([0.0, 0.365, 0.08], [0.1, 0.015, 0.05], GUNMETAL),
    part([0.0, 0.215, 0.08], [0.1, 0.015, 0.05], GUNMETAL),
];

/// A barrel: a round steel drum painted in its fluid's colour (`paint`), as an oil drum is made: a gunmetal chime at
/// its foot and its top rim, two painted rolling hoops standing out of it in thirds, the painted lid inside the top chime and a brass
/// bung and vent on it. Stacked bottom up (the icon has no depth test, so a hoop drawn after a taller body would paint
/// over it).
const fn drum(paint: u16) -> [Part; 10] {
    Build::new()
        .with(cylinder([0.0, -0.28, 0.0], 0.43, 0.04, GUNMETAL))
        .with(cylinder([0.0, -0.19, 0.0], 0.42, 0.14, paint))
        .with(cylinder([0.0, -0.11, 0.0], 0.44, 0.02, paint))
        .with(cylinder([0.0, -0.01, 0.0], 0.42, 0.18, paint))
        .with(cylinder([0.0, 0.09, 0.0], 0.44, 0.02, paint))
        .with(cylinder([0.0, 0.17, 0.0], 0.42, 0.14, paint))
        .with(cylinder([0.0, 0.26, 0.0], 0.43, 0.04, GUNMETAL))
        .with(cylinder([0.0, 0.2825, 0.0], 0.39, 0.005, paint))
        .with(cylinder([-0.11, 0.29, -0.07], 0.04, 0.012, tex::MAT_BRASS))
        .with(cylinder([0.1, 0.295, 0.08], 0.07, 0.02, tex::MAT_BRASS))
        .done()
}
const EMPTY_DRUM: [Part; 10] = drum(tex::EMPTY_BARREL);
const CRUDE_DRUM: [Part; 10] = drum(tex::CRUDE_BARREL);
const NAPHTHA_DRUM: [Part; 10] = drum(tex::NAPHTHA_BARREL);
const DIESEL_DRUM: [Part; 10] = drum(tex::DIESEL_BARREL);
const HEAVY_OIL_DRUM: [Part; 10] = drum(tex::HEAVY_OIL_BARREL);
const ACID_DRUM: [Part; 10] = drum(tex::ACID_BARREL);
const LYE_DRUM: [Part; 10] = drum(tex::LYE_BARREL);
const LUBRICANT_DRUM: [Part; 10] = drum(tex::LUBRICANT_BARREL);
const HYDROGEN_DRUM: [Part; 10] = drum(tex::HYDROGEN_BARREL);
const OXYGEN_DRUM: [Part; 10] = drum(tex::OXYGEN_BARREL);
const PURE_WATER_DRUM: [Part; 10] = drum(tex::PURE_WATER_BARREL);
const ROCKET_FUEL_DRUM: [Part; 10] = drum(tex::ROCKET_FUEL_BARREL);
const RAW_GAS_DRUM: [Part; 10] = drum(tex::RAW_GAS_BARREL);
const METHANE_DRUM: [Part; 10] = drum(tex::METHANE_BARREL);
const ETHANE_DRUM: [Part; 10] = drum(tex::ETHANE_BARREL);
const LPG_DRUM: [Part; 10] = drum(tex::LPG_BARREL);
const ETHYLENE_DRUM: [Part; 10] = drum(tex::ETHYLENE_BARREL);

/// A light frame: an aluminium space frame of two square rings of bars on four corner posts, each ring crossed by
/// a diagonal brace.
const fn ring(y: f32) -> [Part; 4] {
    [
        part([0.0, y, -0.37], [0.78, 0.05, 0.05], METAL),
        part([-0.37, y, 0.0], [0.05, 0.05, 0.78], METAL),
        part([0.37, y, 0.0], [0.05, 0.05, 0.78], METAL),
        part([0.0, y, 0.37], [0.78, 0.05, 0.05], METAL),
    ]
}
const FRAME: [Part; 14] = Build::new()
    .all(ring(-0.12))
    .with(turned([0.0, -0.12, 0.0], [1.0, 0.04, 0.04], FRAC_PI_4, METAL))
    .with(part([-0.37, 0.0, -0.37], [0.05, 0.29, 0.05], METAL))
    .with(part([0.37, 0.0, -0.37], [0.05, 0.29, 0.05], METAL))
    .with(part([-0.37, 0.0, 0.37], [0.05, 0.29, 0.05], METAL))
    .with(part([0.37, 0.0, 0.37], [0.05, 0.29, 0.05], METAL))
    .all(ring(0.12))
    .with(turned([0.0, 0.12, 0.0], [1.0, 0.04, 0.04], -FRAC_PI_4, METAL))
    .done();

/// A wheel lying along the Z axle (`d` diameter, `w` tread width).
const fn wheel_z(c: [f32; 3], d: f32, w: f32, layer: u16) -> Part {
    Part { center: c, size: [d, d, w], yaw: 0.0, tex: [layer; 3], form: Form::Round(Axis::Z, 1.0) }
}

/// Manual Pallet Jack (bottom at -0.28): twin orange-red forks with front steel load rollers, hydraulic pump head
/// on rear steer wheels, and upright tiller handle with a T-grip.
const PALLET_JACK_MODEL: [Part; 12] = [
    // Front load rollers under fork tips.
    wheel_z([0.34, -0.24, -0.18], 0.08, 0.09, RUBBER),
    wheel_z([0.34, -0.24, 0.18], 0.08, 0.09, RUBBER),
    // Twin forged steel forks (orange safety paint).
    part([0.06, -0.20, -0.18], [0.68, 0.06, 0.11], tex::MAT_EMBER),
    part([0.06, -0.20, 0.18], [0.68, 0.06, 0.11], tex::MAT_EMBER),
    // Crossbar apron and rear steer wheels.
    wheel_z([-0.32, -0.20, -0.10], 0.16, 0.07, RUBBER),
    wheel_z([-0.32, -0.20, 0.10], 0.16, 0.07, RUBBER),
    part([-0.26, -0.14, 0.0], [0.14, 0.16, 0.48], tex::MAT_EMBER),
    // Hydraulic pump cylinder.
    cylinder([-0.30, -0.02, 0.0], 0.14, 0.24, GUNMETAL),
    // Tiller handle stem, yoke and black rubber grip bar.
    part([-0.34, 0.14, 0.0], [0.05, 0.30, 0.05], METAL),
    part([-0.34, 0.26, -0.08], [0.04, 0.09, 0.04], GUNMETAL),
    part([-0.34, 0.26, 0.08], [0.04, 0.09, 0.04], GUNMETAL),
    part([-0.34, 0.28, 0.0], [0.05, 0.04, 0.22], RUBBER),
];

/// Electric Forklift (bottom at -0.44): rubber tires, safety-yellow counterweight body, dual steel mast rails with
/// fork carriage and twin forged forks, overhead ROPS roll-cage, and amber roof beacon.
const FORKLIFT_MODEL: [Part; 17] = [
    // Four solid rubber tires.
    wheel_z([0.06, -0.34, -0.26], 0.20, 0.09, RUBBER),
    wheel_z([0.06, -0.34, 0.26], 0.20, 0.09, RUBBER),
    wheel_z([-0.28, -0.35, -0.24], 0.18, 0.08, RUBBER),
    wheel_z([-0.28, -0.35, 0.24], 0.18, 0.08, RUBBER),
    // Twin forged forks & carriage plate.
    part([0.30, -0.36, -0.15], [0.38, 0.045, 0.08], GUNMETAL),
    part([0.30, -0.36, 0.15], [0.38, 0.045, 0.08], GUNMETAL),
    part([0.13, -0.24, 0.0], [0.06, 0.26, 0.44], GUNMETAL),
    // Dual vertical mast rails + hydraulic lift cylinder.
    part([0.10, -0.02, -0.17], [0.06, 0.80, 0.06], tex::STEEL),
    part([0.10, -0.02, 0.17], [0.06, 0.80, 0.06], tex::STEEL),
    cylinder([0.09, -0.08, 0.0], 0.07, 0.64, METAL),
    // Counterweight chassis body (safety yellow) & rear bumper.
    part([-0.14, -0.20, 0.0], [0.46, 0.28, 0.48], tex::GRADER_YELLOW),
    part([-0.36, -0.24, 0.0], [0.08, 0.18, 0.44], GUNMETAL),
    // Operator cab posts + overhead ROPS roof + amber beacon.
    part([-0.32, 0.14, -0.20], [0.05, 0.44, 0.05], GUNMETAL),
    part([-0.32, 0.14, 0.20], [0.05, 0.44, 0.05], GUNMETAL),
    part([-0.12, 0.36, 0.0], [0.46, 0.05, 0.46], tex::GRADER_YELLOW),
    part([-0.16, -0.02, 0.0], [0.16, 0.14, 0.22], RUBBER),
    cylinder([-0.16, 0.41, 0.0], 0.09, 0.06, tex::MAT_EMBER),
];
