//! Worn gear on the surveyor rig (GEAR-BODY): each equipment slot attaches directly to its solved skeleton bone
//! (`skeleton.rs`), sized and contoured to the sculpted hard-hat workwear surveyor (`avatar-body.ts`, `avatar-head.ts`,
//! `avatar-hand.ts`). With nothing worn the surveyor is bare. When a hauler pack is worn with a hover pack or jetpack,
//! both share the upper back as one integrated rig (outboard lift fans + docked power core, or side-mounted thruster
//! tanks) instead of dropping the pack below the waist. Presentation only.

use super::grip::{euler, mul, placed_parts, rz_m, yaw_m, HeldPart, M3};
use super::model::Rig;
use super::motion::Motion;
use super::skeleton::{
    Bone, Skeleton, CHEST, FOOT_L, FOOT_R, FOREARM_L, FOREARM_R, HAND_L, HAND_R, HEAD, ID3, PELVIS, SHIN_L, SHIN_R,
    THIGH_L, THIGH_R,
};
use crate::block::tex;
use crate::equipment::{self, BACK, BOOTS, GLOVES, HEAD as HEAD_SLOT, JET, SLOTS, TORSO};
use crate::item::{ItemId, HEADLAMP, HOVER_PACK, JETPACK, SPRING_BOOTS};
use crate::math::Vec3;
use std::f64::consts::PI;

/// Model units to blocks for item-model-driven worn pieces.
const K_PACK: f64 = 0.55;
const K_JET: f64 = 0.56;
const K_BELT: f64 = 0.34;
const K_GOGGLES: f64 = 0.28;
const K_HEADLAMP: f64 = 0.24;

/// Hauler pack origin in `CHEST`-local space: snug on the upper/mid back above the leather belt.
const PACK_AT: Vec3 = Vec3::new(0.0, -0.045, 0.212);

/// What a player holds and wears.
pub(super) struct Outfit {
    /// The right and then the left hand.
    pub hands: [ItemId; 2],
    pub worn: [ItemId; SLOTS],
}

impl Outfit {
    /// Hands only, nothing worn.
    #[cfg(test)]
    pub fn bare(hands: [ItemId; 2]) -> Outfit {
        Outfit { hands, worn: [ItemId::NONE; SLOTS] }
    }
}

/// Draws every worn equipment piece locked to the solved 22-bone skeleton.
pub(super) fn dress(rig: &mut Rig, worn: &[ItemId; SLOTS], sk: &Skeleton, m: &Motion) {
    back(rig, worn, sk.bones[CHEST], m);
    exo_frame(rig, worn, sk);
    tool_belt(rig, worn, sk.bones[PELVIS]);
    head(rig, worn, sk.bones[HEAD]);
    for (side, shin, foot) in [(-1.0, SHIN_L, FOOT_L), (1.0, SHIN_R, FOOT_R)] {
        boots(rig, worn, sk.bones[shin], sk.bones[foot], side);
    }
    for (side, fa, ha) in [(-1.0, FOREARM_L, HAND_L), (1.0, FOREARM_R, HAND_R)] {
        gloves(rig, worn, sk.bones[fa], sk.bones[ha], side);
    }
}

/// Places one box or tapered cylinder in `bone`-local space with full 3D bone rotation.
fn part_on(rig: &mut Rig, bone: Bone, local: Vec3, rot: M3, size: [f32; 3], layer: u16, taper: Option<f32>) {
    let (yaw, roll, pitch) = euler(mul(bone.rot, rot));
    rig.model_parts(&[HeldPart { center: bone.point(local), size, yaw, pitch, roll, tex: [layer; 3], taper }]);
}

/// The back: hauler pack, flight pack (hover pack or coal jetpack), and thrust flames, all on `CHEST`.
/// Wearing a hauler pack with a flight pack docks the flight hardware onto the pack's frame at the same back height.
fn back(rig: &mut Rig, worn: &[ItemId; SLOTS], chest: Bone, m: &Motion) {
    let pack = worn[BACK];
    let flight = worn[JET];
    let has_pack = pack != ItemId::NONE;
    if has_pack {
        rig.model_parts(&placed_parts(pack, chest.point(PACK_AT), chest.rot, K_PACK));
        // Comms whip antenna mounted on the left upper frame rail, rotating with the chest.
        let mast = Vec3::new(-0.149, 0.195, 0.157);
        part_on(rig, chest, mast, rz_m(0.10), [0.018, 0.21, 0.018], tex::MAT_GUNMETAL, Some(0.75));
        part_on(rig, chest, mast + Vec3::new(-0.011, 0.11, 0.0), ID3, [0.034, 0.028, 0.034], tex::MAT_BRASS, Some(1.0));
    }
    match flight {
        HOVER_PACK => hover_pack(rig, chest, has_pack, m),
        JETPACK => jetpack(rig, chest, has_pack, m),
        _ => {}
    }
}

/// Hover pack: slim white power core with cyan status strip and outboard twin ducted lift fans.
/// When worn with a hauler pack, the power core docks onto the pack's upper spine and the wing fans flank the pack.
fn hover_pack(rig: &mut Rig, chest: Bone, has_pack: bool, m: &Motion) {
    let (fan_x, fan_y, fan_z, fan_d) = if has_pack {
        // Slim power spine docked flush onto the rear of the rucksack between its two brass buckles (tier stripe clear).
        part_on(rig, chest, Vec3::new(0.0, 0.015, 0.308), ID3, [0.076, 0.175, 0.056], tex::PLASTIC, None);
        part_on(rig, chest, Vec3::new(0.0, 0.024, 0.338), ID3, [0.022, 0.115, 0.008], tex::LAMP_BLUE, None);
        // Steel wing spar and frame clamps bolting the outboard lift fans to the hauler pack's side rails.
        part_on(rig, chest, Vec3::new(0.0, 0.045, 0.252), ID3, [0.556, 0.030, 0.036], tex::MAT_METAL, None);
        for side in [-1.0, 1.0] {
            part_on(
                rig,
                chest,
                Vec3::new(side * 0.152, 0.045, 0.236),
                ID3,
                [0.032, 0.052, 0.070],
                tex::MAT_GUNMETAL,
                None,
            );
        }
        (0.278, 0.045, 0.244, 0.200f32)
    } else {
        // Solo hover pack: harness plate flush on the jacket back, white power core, and outboard wing fans.
        part_on(rig, chest, Vec3::new(0.0, 0.015, 0.120), ID3, [0.20, 0.26, 0.024], tex::MAT_FABRIC, None);
        part_on(rig, chest, Vec3::new(0.0, 0.030, 0.172), ID3, [0.150, 0.250, 0.104], tex::PLASTIC, None);
        part_on(rig, chest, Vec3::new(0.0, 0.050, 0.226), ID3, [0.028, 0.155, 0.008], tex::LAMP_BLUE, None);
        part_on(rig, chest, Vec3::new(0.0, 0.015, 0.225), ID3, [0.49, 0.028, 0.036], tex::MAT_METAL, None);
        (0.245, 0.015, 0.225, 0.210f32)
    };
    for side in [-1.0, 1.0] {
        let c = Vec3::new(side * fan_x, fan_y, fan_z);
        part_on(rig, chest, c + Vec3::new(0.0, -0.024, 0.0), ID3, [fan_d, 0.012, fan_d], tex::LAMP_BLUE, Some(1.0));
        part_on(rig, chest, c, ID3, [fan_d * 0.95, 0.044, fan_d * 0.95], tex::MAT_GUNMETAL, Some(1.0));
        part_on(
            rig,
            chest,
            c + Vec3::new(0.0, 0.003, 0.0),
            ID3,
            [fan_d * 0.70, 0.046, fan_d * 0.70],
            tex::MAT_RUBBER,
            Some(1.0),
        );
        part_on(
            rig,
            chest,
            c + Vec3::new(0.0, 0.006, 0.0),
            ID3,
            [fan_d * 0.25, 0.050, fan_d * 0.25],
            tex::MAT_METAL,
            Some(1.0),
        );
    }
    if m.thrust > 0.02 {
        flame(rig, chest, fan_x, fan_y - 0.030, fan_z, tex::LAMP_BLUE, tex::LAMP_BLUE, m);
    }
}

/// Coal jetpack: twin gunmetal thruster tanks with ember bands and steel nozzles.
/// When worn with a hauler pack, the twin tanks clamp cleanly to the left and right frame rails of the pack.
fn jetpack(rig: &mut Rig, chest: Bone, has_pack: bool, m: &Motion) {
    let (nozzle_x, nozzle_y, nozzle_z) = if has_pack {
        let k = 0.54f32;
        part_on(rig, chest, Vec3::new(0.0, -0.020, 0.218), ID3, [0.41, 0.038, 0.036], tex::MAT_GUNMETAL, None);
        for side in [-1.0, 1.0] {
            let base = Vec3::new(side * 0.204, -0.025, 0.220);
            part_on(
                rig,
                chest,
                base + Vec3::new(0.0, -0.28 * f64::from(k), 0.0),
                ID3,
                [0.15 * k, 0.10 * k, 0.15 * k],
                tex::MAT_METAL,
                Some(0.7),
            );
            part_on(
                rig,
                chest,
                base + Vec3::new(0.0, -0.08 * f64::from(k), 0.0),
                ID3,
                [0.20 * k, 0.30 * k, 0.20 * k],
                tex::MAT_GUNMETAL,
                Some(1.0),
            );
            part_on(
                rig,
                chest,
                base + Vec3::new(0.0, 0.10 * f64::from(k), 0.0),
                ID3,
                [0.21 * k, 0.06 * k, 0.21 * k],
                tex::MAT_EMBER,
                Some(1.0),
            );
            part_on(
                rig,
                chest,
                base + Vec3::new(0.0, 0.20 * f64::from(k), 0.0),
                ID3,
                [0.20 * k, 0.14 * k, 0.20 * k],
                tex::MAT_GUNMETAL,
                Some(1.0),
            );
            part_on(
                rig,
                chest,
                base + Vec3::new(0.0, 0.285 * f64::from(k), 0.0),
                ID3,
                [0.10 * k, 0.03 * k, 0.10 * k],
                tex::MAT_METAL,
                None,
            );
        }
        (0.204, -0.025 - 0.33 * 0.54, 0.220)
    } else {
        let at = Vec3::new(0.0, -0.025, 0.202);
        rig.model_parts(&placed_parts(JETPACK, chest.point(at), chest.rot, K_JET));
        (0.12 * K_JET, at.y - 0.33 * K_JET, at.z)
    };
    if m.thrust > 0.02 {
        flame(rig, chest, nozzle_x, nozzle_y, nozzle_z, tex::LAMP_YELLOW, tex::LAMP, m);
    }
}

/// Exo frame: dorsal spine, shoulder yoke and ember pauldrons on `CHEST`, hip servos on `PELVIS`, and articulated
/// outer-thigh struts with teal knee joints on `THIGH_L/R`.
fn exo_frame(rig: &mut Rig, worn: &[ItemId; SLOTS], sk: &Skeleton) {
    if worn[TORSO] == ItemId::NONE {
        return;
    }
    let chest = sk.bones[CHEST];
    let pelvis = sk.bones[PELVIS];
    let has_back = worn[BACK] != ItemId::NONE || worn[JET] != ItemId::NONE;
    // Dorsal spine rail and power core (slimmed under a worn pack so it never pokes through).
    part_on(rig, chest, Vec3::new(0.0, -0.020, 0.130), ID3, [0.054, 0.36, 0.030], tex::MAT_GUNMETAL, None);
    if has_back {
        part_on(rig, chest, Vec3::new(0.0, 0.088, 0.136), ID3, [0.126, 0.052, 0.026], tex::MAT_GUNMETAL, None);
        part_on(rig, chest, Vec3::new(0.0, 0.118, 0.138), ID3, [0.082, 0.012, 0.022], tex::LAMP_BLUE, None);
    } else {
        part_on(rig, chest, Vec3::new(0.0, -0.015, 0.156), ID3, [0.145, 0.190, 0.050], tex::MAT_GUNMETAL, None);
        part_on(rig, chest, Vec3::new(0.0, 0.085, 0.156), ID3, [0.084, 0.012, 0.030], tex::LAMP_BLUE, None);
    }
    // Shoulder yoke behind the upper back, shoulder rails, contoured ember pauldrons over deltoids, and collarbone clamps.
    part_on(rig, chest, Vec3::new(0.0, 0.158, 0.114), ID3, [0.40, 0.040, 0.042], tex::MAT_GUNMETAL, None);
    for side in [-1.0, 1.0] {
        part_on(rig, chest, Vec3::new(side * 0.200, 0.168, 0.056), ID3, [0.034, 0.032, 0.112], tex::MAT_GUNMETAL, None);
        part_on(
            rig,
            chest,
            Vec3::new(side * 0.212, 0.180, 0.004),
            rz_m(-side * 0.18),
            [0.102, 0.036, 0.128],
            tex::MAT_EMBER,
            None,
        );
        part_on(rig, chest, Vec3::new(side * 0.165, 0.154, -0.094), ID3, [0.032, 0.042, 0.044], tex::MAT_METAL, None);
    }
    // Hip harness plate and ember hip servos sitting cleanly at belt height (above the left hip satchel).
    part_on(rig, pelvis, Vec3::new(0.0, 0.034, 0.128), ID3, [0.30, 0.056, 0.024], tex::MAT_GUNMETAL, None);
    for side in [-1.0, 1.0] {
        part_on(rig, pelvis, Vec3::new(side * 0.184, 0.042, 0.008), ID3, [0.050, 0.080, 0.090], tex::MAT_EMBER, None);
        part_on(rig, pelvis, Vec3::new(side * 0.211, 0.042, 0.008), ID3, [0.012, 0.048, 0.052], tex::MAT_METAL, None);
    }
    // Articulated outer-thigh assist struts and teal knee servos following the solved thigh bones.
    for (side, thigh_i) in [(-1.0, THIGH_L), (1.0, THIGH_R)] {
        let thigh = sk.bones[thigh_i];
        part_on(rig, thigh, Vec3::new(side * 0.096, -0.255, 0.002), ID3, [0.024, 0.30, 0.032], tex::MAT_METAL, None);
        part_on(rig, thigh, Vec3::new(side * 0.092, -0.415, -0.006), ID3, [0.044, 0.064, 0.068], tex::MAT_AETHER, None);
    }
}

/// Tool belt fitted flush over the surveyor's leather waist belt on `PELVIS`, with an elliptical webbing wrap.
fn tool_belt(rig: &mut Rig, worn: &[ItemId; SLOTS], pelvis: Bone) {
    let belt = worn[equipment::BELT];
    if belt == ItemId::NONE {
        return;
    }
    let at = pelvis.point(Vec3::new(0.0, -0.014, -0.130));
    rig.model_parts(&placed_parts(belt, at, mul(pelvis.rot, yaw_m(PI)), K_BELT));
    part_on(rig, pelvis, Vec3::new(0.0, 0.027, 0.002), ID3, [0.330, 0.044, 0.256], tex::MAT_FABRIC, Some(1.0));
}

/// Head gear locked to `HEAD`: X-ray goggles tucked under the hard hat brim over the eyes, or the headlamp mounted
/// onto the front graphite band of the hard hat with a round elastic strap hugging the shell and a rear battery pack.
fn head(rig: &mut Rig, worn: &[ItemId; SLOTS], head: Bone) {
    let item = worn[HEAD_SLOT];
    if item == ItemId::NONE {
        return;
    }
    let turn = mul(head.rot, yaw_m(PI));
    if item == HEADLAMP {
        let parts: Vec<_> = placed_parts(item, head.point(Vec3::new(0.0, 0.184, -0.142)), turn, K_HEADLAMP)
            .into_iter()
            .filter(|p| p.tex[1] != tex::MAT_FABRIC)
            .collect();
        rig.model_parts(&parts);
        part_on(rig, head, Vec3::new(0.0, 0.172, 0.006), ID3, [0.246, 0.024, 0.262], tex::MAT_FABRIC, Some(1.0));
        part_on(rig, head, Vec3::new(0.0, 0.174, 0.142), ID3, [0.066, 0.042, 0.024], tex::MAT_GUNMETAL, None);
        part_on(rig, head, Vec3::new(0.0, 0.174, 0.155), ID3, [0.018, 0.010, 0.006], tex::MAT_EMBER, None);
    } else {
        let parts: Vec<_> = placed_parts(item, head.point(Vec3::new(0.0, 0.094, -0.114)), turn, K_GOGGLES)
            .into_iter()
            .filter(|p| p.tex[1] != tex::MAT_FABRIC)
            .collect();
        rig.model_parts(&parts);
        part_on(rig, head, Vec3::new(0.0, 0.098, 0.005), ID3, [0.214, 0.022, 0.228], tex::MAT_FABRIC, Some(1.0));
    }
}

/// Boots on one leg: cuff hugging the folded leather boot top on `SHIN`, plus spring-boot heel coils or servo-boot
/// outer actuator strut and ankle servo locked to `SHIN`/`FOOT`.
fn boots(rig: &mut Rig, worn: &[ItemId; SLOTS], shin: Bone, foot: Bone, side: f64) {
    let boots = worn[BOOTS];
    if boots == ItemId::NONE {
        return;
    }
    let spring = boots == SPRING_BOOTS;
    let cuff = if spring { tex::MAT_EMBER } else { tex::MAT_AETHER };
    part_on(rig, shin, Vec3::new(0.0, -0.147, 0.010), ID3, [0.152, 0.042, 0.162], cuff, Some(1.0));
    if spring {
        part_on(rig, foot, Vec3::new(0.0, 0.018, 0.002), ID3, [0.118, 0.024, 0.128], tex::MAT_EMBER, Some(1.0));
        part_on(rig, foot, Vec3::new(0.0, 0.004, 0.066), ID3, [0.056, 0.024, 0.046], tex::MAT_GUNMETAL, None);
        for (y, turn) in [(-0.048, 0.0), (-0.022, 0.8)] {
            part_on(rig, foot, Vec3::new(0.0, y, 0.080), yaw_m(turn), [0.068, 0.020, 0.068], tex::MAT_METAL, Some(1.0));
        }
        part_on(rig, foot, Vec3::new(0.0, -0.070, 0.080), ID3, [0.072, 0.018, 0.072], tex::MAT_RUBBER, Some(1.0));
    } else {
        part_on(rig, shin, Vec3::new(side * 0.070, -0.270, 0.010), ID3, [0.022, 0.235, 0.028], tex::MAT_METAL, None);
        part_on(rig, foot, Vec3::new(side * 0.064, 0.006, 0.002), ID3, [0.032, 0.066, 0.070], tex::MAT_METAL, None);
        part_on(rig, foot, Vec3::new(side * 0.081, 0.006, 0.002), ID3, [0.006, 0.026, 0.026], tex::LAMP_BLUE, None);
    }
}

/// Work gloves on one arm: fitted tier-coloured cuff hugging the leather wrist bracer on `FOREARM`, plus a dorsal
/// armoured hand plate (glowing cyan on Mk5) on `HAND`.
fn gloves(rig: &mut Rig, worn: &[ItemId; SLOTS], forearm: Bone, hand: Bone, side: f64) {
    let Some(tier) = equipment::ladder_tier(worn[GLOVES]) else { return };
    let cuff = if tier == 0 { tex::MAT_FABRIC } else { tex::stripe(tier) };
    let pad = if tier == 4 { tex::LAMP_BLUE } else { cuff };
    part_on(rig, forearm, Vec3::new(0.0, -0.206, 0.0), ID3, [0.084, 0.062, 0.092], cuff, Some(0.92));
    if tier > 0 {
        part_on(
            rig,
            hand,
            Vec3::new(side * 0.0215, -0.046, -0.002),
            ID3,
            [0.008, 0.050, 0.054],
            tex::MAT_GUNMETAL,
            None,
        );
    }
    part_on(rig, hand, Vec3::new(side * 0.0235, -0.046, -0.002), ID3, [0.010, 0.040, 0.044], pad, None);
}

/// Twin thrust plumes emitted directly from the `CHEST`-local nozzles or hover fan ducts.
#[allow(clippy::too_many_arguments)]
fn flame(rig: &mut Rig, chest: Bone, spread: f64, nozzle_y: f64, nozzle_z: f64, outer: u16, inner: u16, m: &Motion) {
    let long = m.thrust * (0.42 + 0.07 * m.flicker.sin() + 0.04 * (m.flicker * 2.7).cos());
    for (side, beat) in [(-1.0, 0.0), (1.0, 1.9)] {
        let core = long * (0.55 + 0.06 * (m.flicker + beat).sin());
        let top = Vec3::new(side * spread, nozzle_y, nozzle_z);
        part_on(rig, chest, top - Vec3::new(0.0, long * 0.5, 0.0), ID3, [0.036, long as f32, 0.036], outer, Some(1.9));
        part_on(rig, chest, top - Vec3::new(0.0, core * 0.5, 0.0), ID3, [0.022, core as f32, 0.022], inner, Some(1.8));
    }
}

#[cfg(test)]
mod tests;
