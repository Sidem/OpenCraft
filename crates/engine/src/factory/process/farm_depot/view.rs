//! Presentation for the Farm Depot (`FARM-HARVEST`): open-backed 2×2×2 timber-and-steel equipment bay plus an
//! articulated mobile tractor / combine harvester driving smoothly along the 16×16 field's serpentine rows, swapping
//! front implements between a disc harrow (`Till`), seed drill (`Sow`), and spinning combine reel (`Harvest`).

use std::f64::consts::TAU;

use crate::block::tex;
use crate::math::{anim_angle, anim_sin, Vec3};

use super::super::super::render::{push_box, push_framed, Framed};
use super::super::super::DIRS;
use super::super::model::{part, Look, Part};
use super::super::{Extra, Processor, Status};
use super::{serpentine_place, FarmJob, FarmState, CELL_TICKS, FIELD_CELLS, FIELD_SPAN, RETURN_TICKS};

/// Static 2×2×2 Farm Depot bay (open on `-z` / `Side::Back` toward the field; verified zero coplanar faces & clear
/// of port frames at `±0.95`).
pub(super) const PARTS: [Part; 12] = [
    // Concrete equipment bay slab (y = -1.00 .. -0.82).
    part([0.0, -0.91, 0.0], [1.74, 0.18, 1.74], Look::Tex([tex::CONCRETE; 3])),
    // Four corner steel shelter columns (y = -0.82 .. +0.62).
    part([-0.76, -0.10, -0.76], [0.16, 1.44, 0.16], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.76, -0.10, -0.76], [0.16, 1.44, 0.16], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([-0.76, -0.10, 0.76], [0.16, 1.44, 0.16], Look::Tex([tex::MAT_GUNMETAL; 3])),
    part([0.76, -0.10, 0.76], [0.16, 1.44, 0.16], Look::Tex([tex::MAT_GUNMETAL; 3])),
    // Overhead galvanized equipment shelter roof deck + green fascia trim (y = +0.62 .. +0.94).
    part([0.0, 0.72, 0.0], [1.84, 0.20, 1.84], Look::Tex([tex::GRAIN_SILO_ROOF, tex::TRACTOR_GREEN, tex::FRAME])),
    part([0.0, 0.88, 0.0], [1.56, 0.12, 1.56], Look::Tex([tex::GRAIN_SILO_ROOF; 3])),
    // Left seed-intake hopper bin, front crop discharge chute, right straw chute (all inside ±0.86).
    part([-0.70, -0.44, 0.0], [0.28, 0.56, 0.76], Look::Tex([tex::PLANKS; 3])),
    part([0.0, -0.48, 0.70], [0.76, 0.48, 0.28], Look::Tex([tex::STEEL, tex::MAT_GUNMETAL, tex::FRAME])),
    part([0.70, -0.48, 0.0], [0.28, 0.48, 0.76], Look::Tex([tex::STRAW, tex::PLANKS, tex::PLANKS])),
    // Overhead status beacon protruding from the front fascia.
    part([0.62, 0.72, 0.94], [0.16, 0.14, 0.12], Look::Lamp),
    // Dynamic articulated mobile tractor/combine rig and field corner markers.
    part([0.0, -0.82, 0.0], [0.1, 0.1, 0.1], Look::FarmRig),
];

/// Draws the animated mobile tractor/combine rig and subtle 16×16 field corner survey posts.
pub(in crate::factory::process) fn draw_farm_rig(p: &Processor, out: &mut Vec<f32>, rel: Vec3, time: f64) {
    let Extra::Farm(f) = &p.extra else { return };
    let back = DIRS[p.dir as usize % 4].as_vec3();
    let right = DIRS[(p.dir as usize + 1) % 4].as_vec3();
    let up = Vec3::new(0.0, 1.0, 0.0);

    // Subtle timber-and-amber corner survey posts marking the 16×16 managed field footprint.
    for &(ahead, side) in &[(2.0, -7.0), (2.0, 8.0), (1.0 + FIELD_SPAN as f64, -7.0), (1.0 + FIELD_SPAN as f64, 8.0)] {
        let post = rel + back * ahead + right * side + Vec3::new(0.0, -0.18, 0.0);
        push_box(out, post, 0.0, [0.10, 0.64, 0.10], 0.0, [tex::PLANKS; 3], false);
        push_box(out, post + Vec3::new(0.0, 0.36, 0.0), 0.0, [0.14, 0.10, 0.14], 0.0, [tex::MAT_BRASS; 3], false);
    }

    let (rig_pos, fwd) = rig_pose(f, rel, back, right, p.status == Status::Working, time);
    let rig_right = Vec3::new(-fwd.z, 0.0, fwd.x);
    let frame = RigFrame { origin: rig_pos, right: rig_right, up, fwd };

    let working = p.status == Status::Working && f.job.working();
    draw_tractor_body(&frame, out, f.job, working, time);
    match f.job {
        FarmJob::Till => draw_disc_harrow(&frame, out, working, time),
        FarmJob::Sow => draw_seed_drill(&frame, out),
        FarmJob::Harvest => draw_combine_header(&frame, out, working, time),
        FarmJob::Idle | FarmJob::Return => {}
    }
}

/// Computes camera-relative ground position and horizontal driving heading of the tractor/combine rig.
fn rig_pose(f: &FarmState, rel: Vec3, back: Vec3, right: Vec3, working: bool, time: f64) -> (Vec3, Vec3) {
    let bay = rel + back * 0.65 + right * 0.50 + Vec3::new(0.0, -0.32, 0.0);
    let ground_y = -0.50;
    let to_world =
        |(ahead, side): (i32, i32)| rel + back * ahead as f64 + right * side as f64 + Vec3::new(0.0, ground_y, 0.0);

    match f.job {
        FarmJob::Idle => (bay, back),
        FarmJob::Return => {
            let t = (f64::from(f.step_ticks) / f64::from(RETURN_TICKS)).clamp(0.0, 1.0);
            let ease = t * t * (3.0 - 2.0 * t);
            let last = to_world(serpentine_place(FIELD_CELLS - 1));
            let pos = last + (bay - last) * ease;
            let dir = unit_xz(bay - last, back * -1.0);
            (pos, dir)
        }
        FarmJob::Till | FarmJob::Sow | FarmJob::Harvest => {
            let col = f.col.min(FIELD_CELLS - 1);
            let cur = to_world(serpentine_place(col));
            let next = to_world(serpentine_place((col + 1).min(FIELD_CELLS - 1)));
            let frac = (f64::from(f.step_ticks) / f64::from(CELL_TICKS)).clamp(0.0, 1.0);
            let bob = if working { anim_sin(time * 14.0) * 0.015 } else { 0.0 };
            let pos = cur + (next - cur) * frac + Vec3::new(0.0, bob, 0.0);
            let row = i32::from(col) / FIELD_SPAN;
            let row_dir = if row % 2 == 0 { right } else { right * -1.0 };
            let heading = unit_xz(next - cur, row_dir);
            (pos, heading)
        }
    }
}

#[inline]
fn unit_xz(v: Vec3, fallback: Vec3) -> Vec3 {
    let len = (v.x * v.x + v.z * v.z).sqrt();
    if len > 1e-4 {
        Vec3::new(v.x / len, 0.0, v.z / len)
    } else {
        fallback
    }
}

struct RigFrame {
    origin: Vec3,
    right: Vec3,
    up: Vec3,
    fwd: Vec3,
}

const BOX: Framed = Framed { taper: None, slide: None };
const ROUND: Framed = Framed { taper: Some(1.0), slide: None };

impl RigFrame {
    fn at(&self, r: f64, u: f64, f: f64) -> Vec3 {
        self.origin + self.right * r + self.up * u + self.fwd * f
    }

    fn draw_box(&self, out: &mut Vec<f32>, r: f64, u: f64, f: f64, size: [f32; 3], tex: [u16; 3]) {
        push_framed(out, self.at(r, u, f), [self.right, self.up, self.fwd], size, tex, BOX);
    }

    /// Draws a horizontal round wheel/drum whose axis lies along `self.right`.
    fn draw_wheel(&self, out: &mut Vec<f32>, [r, u, f]: [f64; 3], width: f32, diam: f32, tex: [u16; 3]) {
        // Right-handed basis with local y along `self.right`: [x = -up, y = right, z = fwd].
        let neg_up = Vec3::new(-self.up.x, -self.up.y, -self.up.z);
        push_framed(out, self.at(r, u, f), [neg_up, self.right, self.fwd], [diam, width, diam], tex, ROUND);
    }
}

fn draw_tractor_body(f: &RigFrame, out: &mut Vec<f32>, job: FarmJob, working: bool, time: f64) {
    let green = [tex::TRACTOR_GREEN; 3];
    let dark = [tex::MAT_GUNMETAL; 3];
    let brass = [tex::MAT_BRASS; 3];
    let cab = [tex::CAB_GLASS; 3];
    let steel = [tex::STEEL; 3];

    // Undercarriage chassis & front engine hood.
    f.draw_box(out, 0.0, 0.36, 0.0, [0.84, 0.24, 1.48], dark);
    f.draw_box(out, 0.0, 0.64, 0.28, [0.76, 0.36, 0.84], green);
    // Rear combine grain tank (larger when harvesting) or counterweight deck.
    let tank_h = if job == FarmJob::Harvest { 0.56 } else { 0.26 };
    f.draw_box(out, 0.0, 0.48 + f64::from(tank_h) * 0.5, -0.46, [0.82, tank_h, 0.64], green);
    if job == FarmJob::Harvest {
        f.draw_box(out, 0.0, 1.07, -0.46, [0.68, 0.06, 0.50], [tex::WHEAT_GRAIN; 3]);
    }
    // Glazed operator cab & roof with amber warning beacon.
    f.draw_box(out, 0.0, 1.02, 0.14, [0.68, 0.44, 0.56], cab);
    f.draw_box(out, 0.0, 1.28, 0.14, [0.74, 0.08, 0.62], green);
    let beacon = if working && (time * 4.0) as i64 % 2 == 0 { [tex::LAMP_YELLOW; 3] } else { brass };
    f.draw_box(out, 0.0, 1.38, 0.14, [0.14, 0.12, 0.14], beacon);
    // Vertical round steel exhaust stack on right hood flank.
    push_framed(out, f.at(0.36, 1.02, 0.52), [f.right, f.up, f.fwd], [0.09, 0.58, 0.09], steel, ROUND);

    // Four round agricultural tires (larger rear drive wheels, smaller front steer wheels) + brass hubs.
    for sx in [-0.50, 0.50] {
        f.draw_wheel(out, [sx, 0.34, -0.44], 0.22, 0.64, dark);
        f.draw_wheel(out, [sx * 1.18, 0.34, -0.44], 0.06, 0.32, brass);
        f.draw_wheel(out, [sx, 0.24, 0.48], 0.18, 0.46, dark);
        f.draw_wheel(out, [sx * 1.16, 0.24, 0.48], 0.05, 0.22, brass);
    }
}

/// Wide steel disc-harrow cultivator mounted during `Till`.
fn draw_disc_harrow(f: &RigFrame, out: &mut Vec<f32>, working: bool, time: f64) {
    let steel = [tex::STEEL; 3];
    let dark = [tex::MAT_GUNMETAL; 3];
    f.draw_box(out, 0.0, 0.28, 0.94, [1.56, 0.12, 0.22], dark);
    let jitter = if working { anim_sin(time * 18.0) * 0.02 } else { 0.0 };
    for i in -3..=3 {
        f.draw_wheel(out, [f64::from(i) * 0.22, 0.16 + jitter, 1.04], 0.06, 0.30, steel);
    }
}

/// Wide seed-drill planter bar mounted during `Sow`.
fn draw_seed_drill(f: &RigFrame, out: &mut Vec<f32>) {
    let hopper = [tex::PLANKS; 3];
    let dark = [tex::MAT_GUNMETAL; 3];
    f.draw_box(out, 0.0, 0.42, 0.96, [1.56, 0.30, 0.34], hopper);
    for i in -3..=3 {
        f.draw_box(out, f64::from(i) * 0.22, 0.16, 0.98, [0.07, 0.28, 0.07], dark);
    }
}

/// Wide combine cutterbar + rotating amber/brass harvesting reel during `Harvest`.
fn draw_combine_header(f: &RigFrame, out: &mut Vec<f32>, working: bool, time: f64) {
    let green = [tex::TRACTOR_GREEN; 3];
    let brass = [tex::MAT_BRASS; 3];
    let steel = [tex::STEEL; 3];
    // Cutterbar trough & side crop dividers.
    f.draw_box(out, 0.0, 0.26, 1.02, [1.84, 0.24, 0.44], green);
    f.draw_box(out, -0.92, 0.34, 1.14, [0.08, 0.34, 0.56], brass);
    f.draw_box(out, 0.92, 0.34, 1.14, [0.08, 0.34, 0.56], brass);
    // Central reel axle + 4 spinning golden tines revolving around the axle.
    let axle_u = 0.54;
    let axle_f = 1.18;
    f.draw_box(out, 0.0, axle_u, axle_f, [1.80, 0.08, 0.08], steel);
    let angle = if working { f64::from(anim_angle(time * 5.2)) } else { 0.4 };
    for k in 0..4 {
        let a = angle + f64::from(k) * (TAU / 4.0);
        let du = a.sin() * 0.22;
        let df = a.cos() * 0.22;
        f.draw_box(out, 0.0, axle_u + du, axle_f + df, [1.76, 0.06, 0.06], brass);
    }
}
