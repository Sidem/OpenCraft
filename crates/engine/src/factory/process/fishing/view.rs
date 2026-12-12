//! How a Fishing Platform looks (presentation only): a timber lift-net hut on a deck, as the ones on stilts along the
//! French Atlantic coast. The hut is `PARTS`; its pilings (down to the seabed) and the net are drawn each frame, the
//! net hanging from a boom out over the sea and going down and up with the haul's progress.
//!
//! The model's frame: front towards +z, the sea side towards -z, the deck's foot (the water's surface) at y = -1.

use crate::block::tex;
use crate::fish::haul::HAUL_TICKS;
use crate::math::Vec3;
use crate::TICK;

use super::super::super::power::FULL_SPEED;
use super::super::super::render::{push_box, push_round, push_strand, Axis};
use super::super::model::{leaned, local, part, round, round_x, Look, Part};
use super::super::{Extra, Processor, Status};

const WOOD: Look = Look::Tex([tex::PLANKS; 3]);
const POST: Look = Look::Tex([tex::LOG_TOP, tex::LOG_SIDE, tex::LOG_TOP]);
const IRON: Look = Look::Tex([tex::MAT_GUNMETAL; 3]);
/// The roof's slope, in radians.
const ROOF: f32 = 0.5;

pub(super) const PARTS: [Part; 16] = [
    // The deck, a rail post at each sea corner, and the hut.
    part([0.0, -0.87, 0.0], [1.96, 0.14, 1.96], WOOD),
    part([0.0, -0.2, 0.02], [1.44, 1.2, 1.12], Look::Tex([tex::PLANKS, tex::PLANKS, tex::PLANKS])),
    round([-0.84, -0.55, -0.84], [0.16, 0.5, 0.16], POST),
    round([0.84, -0.55, -0.84], [0.16, 0.5, 0.16], POST),
    // A pitched roof, its ridge across, over a filled gable.
    leaned([0.0, 0.61, 0.36], [1.7, 0.08, 0.86], Look::Tex([tex::STRAW; 3]), 0.0, ROOF),
    leaned([0.0, 0.61, -0.32], [1.7, 0.08, 0.86], Look::Tex([tex::STRAW; 3]), 0.0, -ROOF),
    part([0.0, 0.5, 0.02], [1.36, 0.22, 0.56], WOOD),
    // Front: door, window, the fish chute and the lamp.
    part([-0.38, -0.36, 0.59], [0.42, 0.84, 0.04], Look::Tex([tex::FRAME; 3])),
    part([0.3, -0.08, 0.59], [0.46, 0.34, 0.04], Look::Tex([tex::CAB_GLASS; 3])),
    part([0.0, -0.74, 0.78], [0.8, 0.12, 0.34], Look::Tex([tex::STEEL; 3])),
    part([0.62, 0.22, 0.6], [0.12, 0.12, 0.06], Look::Lamp),
    // Sea side: the mast, its boom and the winch.
    round([0.0, 0.14, -0.72], [0.16, 1.88, 0.16], POST),
    leaned([0.0, 1.14, -1.38], [0.1, 0.1, 1.5], WOOD, 0.0, BOOM),
    round_x([0.0, -0.5, -0.86], [0.5, 0.2, 0.2], IRON),
    part([0.0, -0.5, -0.92], [0.12, 0.28, 0.12], IRON),
    part([0.0, 0.0, 0.0], [0.1, 0.1, 0.1], Look::Net),
];

/// The boom's rise towards the sea, in radians.
const BOOM: f32 = 0.2;
/// The boom's tip, where the net's lines run from.
const TIP: [f64; 3] = [0.0, 1.27, -2.08];
/// The net: half its side, how far behind the hut's middle it hangs, its height when up, how deep its belly sags, and
/// the knots along a side.
const HALF: f64 = 0.82;
const OUT_AT: f64 = -2.08;
const UP_AT: f64 = -0.1;
const SAG: f64 = 0.36;
const KNOTS: usize = 5;
/// Its cords' texture: pale twine, which reads against the sea.
const CORD: u16 = tex::WOOL_FLEECE;
/// How far under the surface it fishes at most.
const DOWN: f64 = 4.0;
/// Shares of a haul at which the net is down, starts up, and is up.
const LOWERED: f64 = 0.15;
const RISING: f64 = 0.8;
/// The pilings: where, how wide, and how far into the seabed.
const PILE_AT: f64 = 0.8;
const PILE: f32 = 0.24;
const BURIED: f64 = 0.4;

/// Draws a platform's pilings and its net; `centre` is the machine's camera-relative centre.
pub(in crate::factory::process) fn draw_net(p: &Processor, out: &mut Vec<f32>, centre: Vec3, yaw: f32, time: f64) {
    let Extra::Net(net) = &p.extra else { return };
    let depth = f64::from(net.depth);
    if net.depth > 0 {
        let long = depth + BURIED;
        for (x, z) in [(-PILE_AT, -PILE_AT), (PILE_AT, -PILE_AT), (-PILE_AT, PILE_AT), (PILE_AT, PILE_AT)] {
            let at = local(centre, yaw, [x, -1.0 - long / 2.0, z]);
            let wood = [tex::LOG_TOP, tex::LOG_SIDE, tex::LOG_TOP];
            push_round(out, at, yaw, Axis::Up, [PILE, long as f32, PILE], 1.0, wood, true);
        }
    }
    let share = if net.hauling { share(p, time) } else { 1.0 };
    let deepest = UP_AT + 1.0 + (depth - SAG - 0.1).clamp(0.0, DOWN);
    let y = UP_AT - deepest * lowered(share);
    let knot = |i: usize, k: usize| {
        let [u, v] = [i, k].map(|n| 2.0 * n as f64 / (KNOTS - 1) as f64 - 1.0);
        let belly = SAG * (1.0 - u * u) * (1.0 - v * v);
        local(centre, yaw, [u * HALF, y - belly, OUT_AT + v * HALF])
    };
    let last = KNOTS - 1;
    for i in 0..KNOTS {
        let edge = if i == 0 || i == last { 0.07 } else { 0.035 };
        let layer = if i == 0 || i == last { tex::PLANKS } else { CORD };
        for k in 0..last {
            push_strand(out, knot(i, k), knot(i, k + 1), edge, layer);
            push_strand(out, knot(k, i), knot(k + 1, i), edge, layer);
        }
    }
    let tip = local(centre, yaw, TIP);
    for (i, k) in [(0, 0), (0, last), (last, 0), (last, last)] {
        push_strand(out, tip, knot(i, k), 0.035, CORD);
    }
    // The catch, on the way up.
    if net.hauling && share > RISING {
        let bottom = local(centre, yaw, [0.0, y - SAG, OUT_AT]);
        for (x, z, turn) in [(-0.12, 0.05, 0.4), (0.14, -0.08, 1.3), (0.02, 0.16, 2.2)] {
            let at = bottom + Vec3::new(x, 0.06, z);
            push_box(out, at, turn, [0.1, 0.1, 0.34], 0.0, [tex::STEEL; 3], false);
        }
    }
}

/// How far down the net is at `share` of a haul: 0 up, 1 down, eased at both ends.
fn lowered(share: f64) -> f64 {
    let s = if share < RISING { share / LOWERED } else { (1.0 - share) / (1.0 - RISING) }.clamp(0.0, 1.0);
    s * s * (3.0 - 2.0 * s)
}

/// How far through its haul `p` is at render time, blended into the tick.
fn share(p: &Processor, time: f64) -> f64 {
    let ahead = if p.status == Status::Working { (time / TICK).fract() * f64::from(p.speed) } else { 0.0 };
    ((f64::from(p.progress) + ahead) / (HAUL_TICKS as f64 * f64::from(FULL_SPEED))).min(1.0)
}
