//! Biomechanical 22-bone human surveyor rig: writes skinned bone palettes (`skeleton.rs`) for the sculpted WebGL
//! character mesh (`web/src/render/avatars.ts`), and attaches held tools (`grip.rs`) and worn gear (`worn.rs`)
//! directly to the solved hand, chest, pelvis, head, forearm and boot bones.

use super::grasp;
use super::grip::{self, apply, mul, rx_m, rz_m, yaw_m, HeldPart, M3};
use super::motion::Motion;
use super::skeleton::{
    basis_down, euler_yxz, solve_two_bone, Bone, Skeleton, BIND, CHEST, FOOT_L, FOOT_R, FOREARM_L, FOREARM_R,
    GRIP_BARE, GRIP_ITEM, GRIP_TOOL, HAIR_TAIL, HAND_L, HAND_R, HEAD, MASK_FULL, NECK, PELVIS, SCARF_TAIL, SHIN_L,
    SHIN_R, SKIRT_BACK, SPINE, THIGH_L, THIGH_R, TOE_L, TOE_R, UPPER_ARM_L, UPPER_ARM_R,
};
use super::tool_hold::{self, Pose, Stroke};
use super::worn::{self, Outfit};
use crate::factory::{make_round, push_box, Axis, INSTANCE_FLOATS};
use crate::item::{self, ItemId};
use crate::math::Vec3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const NEAR: f64 = 0.85;
/// Center of the cylinder enclosed by the curled palm, fingers and thumb when gripping a tool handle (grip-local).
pub(super) const GRIP_POCKET: Vec3 = Vec3::new(0.0, -0.035, -0.067);
/// How steep a fishing rod is carried (radians over level).
const ROD_SLOPE: f64 = 1.0;

/// Camera-relative nozzle mouth, barrel forward axis and bell diameter of a held flamethrower, or a fishing rod's tip.
#[derive(Clone, Copy)]
pub(super) struct Muzzle {
    pub tip: Vec3,
    pub dir: Vec3,
    pub bell: f32,
}

/// Camera-relative ember-crown tip and diameter of a held torch, anchoring its live moving flame.
#[derive(Clone, Copy, Debug)]
pub(super) struct TorchFlame {
    pub tip: Vec3,
    pub width: f32,
}

/// Hand grip mode and curl intensity (0..1) encoded for the skinned hand shader.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct HandPose {
    pub mode: f32,
    pub curl: f32,
}

pub(super) fn grip_for(held: ItemId, mining: f64) -> HandPose {
    if tool_hold::hold(held).is_some() {
        HandPose { mode: GRIP_TOOL, curl: 1.0 }
    } else if held != ItemId::NONE {
        HandPose { mode: GRIP_ITEM, curl: 0.65 }
    } else {
        HandPose { mode: GRIP_BARE, curl: (mining * 1.6).clamp(0.0, 1.0) as f32 }
    }
}

/// Converts a `grip.rs` hand basis (col 0 = pinky/thumb edge, col 1 = dorsal, col 2 = wrist) into our bind-pose
/// `HandR` (`side > 0`) or `HandL` (`side < 0`) bone rotation matrix.
pub(super) fn grip_to_hand_rot(basis: M3, side: f64) -> M3 {
    let map = if side > 0.0 {
        [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
    } else {
        [[0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
    };
    mul(basis, map)
}

#[cfg(test)]
pub(super) fn push_avatar(out: &mut Vec<f32>, at: Vec3, yaw: f64, pitch: f64, m: &Motion, hands: [ItemId; 2]) -> bool {
    let mut skins = Vec::new();
    push_avatar_muzzle(out, &mut skins, at, yaw, pitch, m, &Outfit::bare(hands), 0xf0, &mut None, &mut Vec::new())
}

/// Solves the 22-bone biomechanical pose, writes the skinned avatar record into `skins`, and pushes worn gear and
/// held item boxes into `out`.
#[allow(clippy::too_many_arguments)]
pub(super) fn push_avatar_muzzle(
    out: &mut Vec<f32>,
    skins: &mut Vec<f32>,
    at: Vec3,
    yaw: f64,
    pitch: f64,
    m: &Motion,
    outfit: &Outfit,
    light: u8,
    muzzle: &mut Option<Muzzle>,
    torches: &mut Vec<TorchFlame>,
) -> bool {
    let pelvis_base_y = BIND[PELVIS].y - m.crouch * 0.27 - m.land_dip * 0.20;
    if (at + Vec3::new(0.0, pelvis_base_y + 0.72, 0.0)).length() < NEAR {
        return false;
    }
    let hands = outfit.hands;
    let lay = m.lying.clamp(0.0, 1.0);
    let stand = 1.0 - lay;
    let gait = m.stride * (1.0 - m.air * 0.85) * (1.0 - m.swim * 0.65) * stand;
    let move_w = gait.clamp(0.0, 1.0);
    let idle_w = (1.0 - move_w) * (1.0 - m.air) * (1.0 - m.swim) * stand;

    let stroke = tool_hold::stroke_of(hands[0]);
    let work_arm = tool_hold::arm(hands[0], m.work_phase);
    let work_pose = tool_hold::pose(stroke, m.work_phase, m.mining);

    // 1. Pelvis: phase-synchronized with left heel-strike at phase = 0 (cos = +1) and left mid-stance at phase = PI/2 (sin = +1).
    // Drops naturally below full leg extension (0.94 -> 0.87 walk / 0.83 sprint) so knees NEVER lock into rigid stilts!
    let stride_cos = m.phase.cos(); // +1 left heel-strike, -1 right heel-strike
    let stride_sin = m.phase.sin(); // +1 left mid-stance,  -1 right mid-stance
    let vault = -(2.0 * m.phase).cos(); // -1 lowest at heel-strike, +1 highest at mid-stance vault
    let base_drop = 0.018 * idle_w + (0.052 * move_w + 0.044 * m.sprint) * (1.0 - m.air);
    let bob = vault * (0.026 * move_w + 0.022 * m.sprint);
    let idle_shift = (m.idle_time * 0.65).sin() * 0.014 * idle_w;
    // Weight shifts smoothly LEFT (-X) over the planted left foot at left mid-stance (+sin), tightening when sprinting.
    let lat_shift = -stride_sin * 0.032 * move_w * (1.0 - 0.60 * m.sprint) + idle_shift;
    // Left hip twists FORWARD (-Z, positive yaw) at left heel-strike (+cos)!
    let pelvis_yaw = stride_cos * (0.145 * move_w + 0.085 * m.sprint) + 0.055 * idle_w - work_pose.sweep * 0.16;
    // Unsupported swing-side hip drops gently at mid-stance (right hip dips during left mid-stance -> negative roll).
    let pelvis_roll = -stride_sin * (0.052 * move_w * (1.0 - 0.35 * m.sprint))
        - 0.020 * idle_w
        - m.strafe * 0.05
        - m.turn_rate * 0.032;
    let pelvis_pitch = -0.06 * m.lean - 0.18 * m.sprint - 0.25 * m.crouch - 0.14 * m.land_dip - 0.85 * m.swim;

    let mut sk = Skeleton::bind();
    let pelvis_pos = Vec3::new(lat_shift, pelvis_base_y - base_drop + bob, 0.04 * m.crouch + 0.02 * m.land_dip);
    sk.bones[PELVIS] = Bone { rot: euler_yxz(pelvis_yaw, pelvis_pitch, pelvis_roll), pos: pelvis_pos };

    // 2. Spine & Chest: strong natural counter-rotation against pelvis so shoulders swing opposite the hips!
    let breath = m.breath.sin();
    let work_lean = -work_arm * 0.10 * m.mining;
    let work_twist = -work_pose.sweep * 0.32;
    let spine_yaw = -pelvis_yaw * 0.58 + work_twist * 0.45;
    let chest_yaw = -pelvis_yaw * 0.78 + work_twist * 0.55;
    let torso_pitch = -0.07 * m.lean - 0.19 * m.sprint - 0.22 * m.crouch + work_lean + breath * 0.012 * idle_w;
    let torso_roll = -pelvis_roll * 0.72 - m.turn_rate * 0.038 - m.strafe * 0.04 + work_pose.sweep * 0.10;

    sk.bones[SPINE] =
        sk.bones[PELVIS].child(BIND[SPINE] - BIND[PELVIS], euler_yxz(spine_yaw, torso_pitch * 0.48, torso_roll * 0.45));
    sk.bones[CHEST] = sk.bones[SPINE]
        .child(BIND[CHEST] - BIND[SPINE], euler_yxz(chest_yaw, torso_pitch * 0.52 + breath * 0.014, torso_roll * 0.55));

    // 3. Neck & Head: gaze tracks crosshair focus (or body pitch), split 30% neck / 70% head for natural turn.
    let neck_pos = sk.bones[CHEST].point(BIND[NECK] - BIND[CHEST]);
    let head_approx = neck_pos + (BIND[HEAD] - BIND[NECK]);
    let (head_world_yaw, head_pitch) = m.focus.map_or((yaw, pitch), |focus| {
        let head_world = at + apply(yaw_m(yaw), head_approx + Vec3::new(0.0, 0.075, 0.0));
        let to = focus - head_world;
        (to.x.atan2(-to.z), to.y.atan2((to.x * to.x + to.z * to.z).sqrt()))
    });
    let rel_yaw = ((head_world_yaw - yaw + PI).rem_euclid(TAU) - PI).clamp(-1.15, 1.15);
    let idle_glance = (m.idle_time * 0.42).sin() * 0.045 * idle_w * f64::from(u8::from(m.focus.is_none()));
    let head_target_yaw = (rel_yaw + idle_glance) * stand;
    let head_target_pitch = head_pitch.clamp(-0.95, 0.95) * stand - 0.22 * lay;

    // Compute neck and head directly in rig-local space so gaze stays rock-steady while torso twists/leans!
    let neck_rot = euler_yxz(head_target_yaw * 0.35 + chest_yaw * 0.35, head_target_pitch * 0.30, torso_roll * 0.25);
    sk.bones[NECK] = Bone { rot: neck_rot, pos: neck_pos };
    let head_pos = sk.bones[NECK].point(BIND[HEAD] - BIND[NECK]);
    sk.bones[HEAD] = Bone { rot: euler_yxz(head_target_yaw, head_target_pitch, -torso_roll * 0.12), pos: head_pos };

    // 4. Dynamic secondary motion: flowing hair tail, scarf tail, and tunic skirt hem.
    sk.bones[HAIR_TAIL] = sk.bones[HEAD]
        .child(BIND[HAIR_TAIL] - BIND[HEAD], euler_yxz(m.scarf_sway * 0.35, m.hair_pitch, m.scarf_sway * 0.25));
    sk.bones[SCARF_TAIL] = sk.bones[CHEST]
        .child(BIND[SCARF_TAIL] - BIND[CHEST], euler_yxz(m.scarf_sway * 0.55, m.scarf_pitch, m.scarf_sway * 0.45));
    let skirt_pitch = (0.08 * move_w + 0.16 * m.sprint + 0.14 * m.air + 0.12 * stride_cos.abs() * move_w).min(0.45);
    sk.bones[SKIRT_BACK] = sk.bones[PELVIS].child(BIND[SKIRT_BACK] - BIND[PELVIS], rx_m(skirt_pitch));

    // 5. Foot-locked 2-bone IK legs + high-knee heel-kick swing + 4-stage Heel-Strike -> Toe-Off foot roll!
    let thigh_len = (BIND[SHIN_L] - BIND[THIGH_L]).length();
    let shin_len = (BIND[FOOT_L] - BIND[SHIN_L]).length();
    let duty = 0.56 - 0.14 * m.sprint;
    // Real adult stride distance (~0.64 m walk -> ~0.96 m sprint) so feet match ground speed with crisp knee fold!
    let step_len = (0.64 + 0.32 * m.sprint - 0.18 * m.crouch) * gait.min(1.20);
    let step_lift = (0.145 + 0.135 * m.sprint) * gait.min(1.20);
    let foot_y0 = BIND[FOOT_L].y;

    for (side, thigh_i, shin_i, foot_i, toe_i) in
        [(-1.0, THIGH_L, SHIN_L, FOOT_L, TOE_L), (1.0, THIGH_R, SHIN_R, FOOT_R, TOE_R)]
    {
        let u = ((m.phase / TAU) + if side > 0.0 { 0.5 } else { 0.0 }).rem_euclid(1.0);
        let (foot_z, foot_y, ankle_pitch, toe_bend) = if m.swim > 0.5 {
            let kick = (m.phase * 1.4 + if side > 0.0 { PI } else { 0.0 }).sin();
            (0.28 + kick * 0.16, foot_y0 + 0.28 + kick * 0.14, -0.55, 0.25)
        } else if m.air > 0.35 {
            let lead = if side > 0.0 { 1.0 } else { 0.0 };
            let rise = (m.vel_y * 0.03).clamp(-0.10, 0.12);
            (
                (-0.16 * lead + 0.18 * (1.0 - lead)) * m.air,
                foot_y0 + (0.26 * lead + 0.10 * (1.0 - lead) + rise) * m.air,
                (-0.24 - 0.18 * (1.0 - lead)) * m.air,
                0.15 * m.air,
            )
        } else {
            let (z_gait, y_gait, a_pitch, t_bend) = if u < duty {
                // Stance: constant backward foot glide matching ground motion + 4-stage foot roll!
                let s = u / duty;
                let z = (-0.50 + s * 1.00) * step_len;
                let (ap, tb, lift_heel) = if s < 0.18 {
                    let k = 1.0 - s / 0.18;
                    (0.32 * k * (1.0 - 0.55 * m.sprint), 0.0, 0.018 * k)
                } else if s > 0.68 {
                    let k = (s - 0.68) / 0.32;
                    let sk = k * k * (3.0 - 2.0 * k);
                    ((-0.52 - 0.28 * m.sprint) * sk, (0.55 + 0.30 * m.sprint) * sk, 0.056 * sk)
                } else {
                    (0.0, 0.0, 0.0)
                };
                (z, lift_heel * move_w, ap * move_w, tb * move_w)
            } else {
                // Swing: crisp early hamstring heel-kick followed by smooth forward knee-drive!
                let s = (u - duty) / (1.0 - duty);
                let ease = s * s * (3.0 - 2.0 * s);
                let z = (0.50 - ease * 1.00) * step_len;
                let kick_env = (PI * s).sin().powf(0.78) * (1.28 - 0.42 * s);
                let y = step_lift * kick_env;
                let ap = (-0.48 * (1.0 - s).powi(2) + 0.30 * s * s) * move_w;
                let tb = (0.42 * (1.0 - s)) * move_w;
                (z, y, ap, tb)
            };
            let idle_z = if side < 0.0 { -0.050 } else { 0.050 } * idle_w;
            let crouch_z = 0.07 * m.crouch;
            (z_gait + idle_z + crouch_z, foot_y0 + y_gait, a_pitch, t_bend)
        };

        let hip = sk.bones[PELVIS].point(BIND[thigh_i] - BIND[PELVIS]);
        let stance_w = 0.098 + 0.020 * idle_w + 0.024 * m.crouch - 0.020 * m.sprint;
        let ankle = Vec3::new(side * stance_w, foot_y, foot_z);
        let pole = Vec3::new(side * (0.14 + 0.18 * m.crouch), 0.05, -1.0);
        let knee = solve_two_bone(hip, ankle, thigh_len, shin_len, pole);

        let right_hint = apply(sk.bones[PELVIS].rot, Vec3::new(1.0, 0.0, 0.0));
        sk.bones[thigh_i] = Bone { rot: basis_down(knee - hip, right_hint), pos: hip };
        sk.bones[shin_i] = Bone { rot: basis_down(ankle - knee, right_hint), pos: knee };
        let foot_yaw = side * (0.10 * idle_w + 0.05 * move_w);
        sk.bones[foot_i] = Bone { rot: euler_yxz(foot_yaw, ankle_pitch, 0.0), pos: ankle };
        sk.bones[toe_i] = sk.bones[foot_i].child(BIND[toe_i] - BIND[foot_i], rx_m(toe_bend));
    }

    // 6. Synchronized Arm Pendulum (opposite-leg cos phase, elbow lag, cross-body sprint pump) + Held Items!
    let mut rig = Rig { out, at, yaw, head_yaw: head_world_yaw, muzzle: None, torch_flames: Vec::new() };
    let upper_len = (BIND[FOREARM_R] - BIND[UPPER_ARM_R]).length();
    let fore_len = (BIND[HAND_R] - BIND[FOREARM_R]).length();
    let mut hand_poses = [HandPose { mode: GRIP_BARE, curl: 0.0 }; 2];

    for (side, ua_i, fa_i, ha_i) in [(-1.0, UPPER_ARM_L, FOREARM_L, HAND_L), (1.0, UPPER_ARM_R, FOREARM_R, HAND_R)] {
        // Right arm (+1) swings FORWARD (+1) at Left Heel Strike (cos(phase) = +1); left arm (-1) swings opposite!
        let swing = side * stride_cos * gait.min(1.25);
        let lag_swing = side * (m.phase - 0.45).cos() * gait.min(1.25);
        let fwd_swing = lag_swing.max(0.0);
        let mut upper =
            swing * (0.50 + 0.46 * m.sprint) + 0.05 * idle_w + m.crouch * 0.24 + m.air * 0.35 + m.swim * 0.85;
        let mut elbow = 0.24 + 0.44 * fwd_swing + 1.05 * m.sprint * (0.62 + 0.38 * fwd_swing) + m.crouch * 0.38;
        let mut abduct = side * (0.075 + 0.04 * idle_w + 0.15 * m.air - (0.10 + 0.14 * m.sprint) * fwd_swing);
        let mut item_pose = Pose::default();

        if side > 0.0 {
            let work_upper = match stroke {
                Stroke::Pick => 1.25 - work_arm * 0.88 + pitch * 0.65,
                Stroke::Axe => 1.08 - work_arm * 0.65 + pitch * 0.60,
                Stroke::Dig => 0.85 + work_arm * 0.42 + pitch * 0.55,
                Stroke::Sweep => 1.05 + pitch * 0.55,
                Stroke::Aim => 0.95 + pitch * 0.75,
                Stroke::Rod => 0.4,
                Stroke::Punch => 0.85 + work_arm * 0.65 + pitch * 0.60,
            };
            let work_elbow = match stroke {
                Stroke::Pick => 0.85 - work_arm * 0.25,
                Stroke::Axe => 0.72 - work_arm * 0.20,
                Stroke::Dig => 0.55 - work_arm * 0.30,
                Stroke::Sweep => 0.45,
                Stroke::Aim => 0.35,
                Stroke::Rod => 0.5,
                Stroke::Punch => 0.95 - work_arm * 0.65,
            };
            upper = upper * (1.0 - m.mining) + work_upper * m.mining;
            elbow = elbow * (1.0 - m.mining) + (0.22 + work_elbow) * m.mining;
            if matches!(stroke, Stroke::Axe | Stroke::Sweep) {
                abduct = work_pose.sweep * 0.55;
                item_pose = Pose { roll: work_pose.roll, sweep: work_pose.sweep * 0.5, ..Pose::default() };
            } else if stroke == Stroke::Dig {
                item_pose = Pose { lean: work_pose.lean, ..Pose::default() };
            }
            if stroke == Stroke::Aim {
                upper = 0.85 + pitch;
                elbow = FRAC_PI_2 - 0.85;
                abduct = 0.0;
            } else if stroke == Stroke::Rod {
                let rod = work_pose.with(&m.rod.pose());
                let slope = (ROD_SLOPE + rod.lean).max(0.1);
                (upper, elbow, abduct) = (slope * 0.4, slope * 0.6, 0.0);
                item_pose = Pose { lean: 0.0, ..rod };
            } else {
                upper = upper * (1.0 - m.using) + (1.35 + pitch * 0.6 + m.use_phase.sin() * 0.13) * m.using;
                elbow *= 1.0 - m.using * 0.75;
            }
        } else if stroke == Stroke::Aim {
            upper = 0.78 + pitch * 0.85;
            elbow = 0.76;
            abduct = 0.12;
        } else {
            upper += m.mining * (0.28 - work_arm * 0.22) + m.using * 0.55;
            elbow += m.mining * 0.35;
            let reel = m.rod.off_hand();
            let round = m.rod.pose().crank.sin() * 0.12;
            upper += (0.62 + round - upper) * reel;
            elbow += (1.0 - round - elbow) * reel;
            abduct += 0.62 * reel;
        }

        let held = if lay > 0.5 { ItemId::NONE } else { hands[usize::from(side < 0.0)] };
        if lay > 0.01 {
            upper = upper * stand + 0.06 * lay;
            elbow = elbow * stand + 0.20 * lay;
            abduct = abduct * stand + side * 0.14 * lay;
        }
        let is_tool = tool_hold::hold(held).is_some();
        let is_item = held != ItemId::NONE && !is_tool;
        if held == ItemId::block(crate::block::TORCH) && stroke != Stroke::Aim {
            upper = upper.max(0.36 + pitch * 0.35);
            elbow = elbow.max(0.88);
            abduct += side * 0.14;
        } else if is_item {
            // Bend elbow naturally forward to cradle a carried block/item in the cupped palm!
            upper = upper * 0.45 + 0.26;
            elbow = elbow.max(0.95);
            abduct -= side * 0.08;
        }

        let shoulder = sk.bones[CHEST].point(BIND[ua_i] - BIND[CHEST]);
        let swing_m = mul(yaw_m(abduct), rz_m(side * 0.055));
        let elbow_pos = shoulder + apply(swing_m, rotate(Vec3::new(0.0, -upper_len, 0.0), upper));
        let wrist_pos = elbow_pos + apply(swing_m, rotate(Vec3::new(0.0, -fore_len, 0.0), upper + elbow));

        let arm_right = apply(swing_m, Vec3::new(1.0, 0.0, 0.0));
        sk.bones[ua_i] = Bone { rot: basis_down(elbow_pos - shoulder, arm_right), pos: shoulder };
        sk.bones[fa_i] = Bone { rot: basis_down(wrist_pos - elbow_pos, arm_right), pos: elbow_pos };

        let arm_pitch = upper + elbow;
        let item_pitch = arm_pitch - FRAC_PI_2;
        let (hand_basis, hp, anchor) = if is_item {
            if let Some(g) = grasp::analyze_item(held, 1.0, side) {
                let item_own =
                    mul(yaw_m(item_pose.sweep * 0.6), mul(rz_m(item_pose.roll * 0.5), rx_m(item_pose.lean * 0.7)));
                let item_rot = mul(rx_m(item_pitch), item_own);
                let hb = mul(item_rot, g.hand_local);
                let contact_pos = wrist_pos - grasp::wrist_from_contact(&g, hb, 1.0);
                let item_center = contact_pos - apply(item_rot, g.contact);
                let anc = item_center - apply(rx_m(item_pitch), grip::HOLD_OFFSET);
                (hb, HandPose { mode: g.mode, curl: g.curl }, anc)
            } else {
                let base_hand = [[0.0, side, 0.0], [0.0, 0.0, 1.0], [side, 0.0, 0.0]];
                let hb = mul(swing_m, mul(rx_m(arm_pitch), mul(base_hand, rz_m(-side * 0.72))));
                (hb, grip_for(held, 0.0), wrist_pos + apply(hb, Vec3::new(0.0, -0.025, -0.055)))
            }
        } else {
            let base_hand = [[0.0, side, 0.0], [0.0, 0.0, 1.0], [side, 0.0, 0.0]];
            let hb = mul(swing_m, mul(rx_m(arm_pitch), mul(base_hand, rz_m(item_pose.roll * 0.5))));
            let anc = if is_tool { wrist_pos + apply(hb, GRIP_POCKET) } else { wrist_pos };
            (hb, grip_for(held, if side > 0.0 { m.mining } else { 0.0 }), anc)
        };
        sk.bones[ha_i] = Bone { rot: grip_to_hand_rot(hand_basis, side), pos: wrist_pos };
        hand_poses[usize::from(side > 0.0)] = hp;

        rig.held_item(anchor, item_pitch, 0.0, held, 1.0, false, &item_pose);
        worn::wrist(&mut rig, &outfit.worn, elbow_pos, wrist_pos);
    }

    // 7. Worn equipment attached directly to the solved chest, pelvis, head and boot bones (omitted while asleep).
    if lay < 0.5 {
        worn::back(&mut rig, &outfit.worn, sk.bones[CHEST].pos, sk.bones[PELVIS].pos, torso_pitch, torso_roll, m);
        worn::waist(&mut rig, &outfit.worn, sk.bones[PELVIS].pos, torso_pitch);
        worn::head(&mut rig, &outfit.worn, sk.bones[HEAD].pos + Vec3::new(0.0, 0.095, 0.0), head_target_pitch);
        worn::ankle(&mut rig, &outfit.worn, sk.bones[FOOT_L].pos, -1.0);
        worn::ankle(&mut rig, &outfit.worn, sk.bones[FOOT_R].pos, 1.0);
    }

    // 7b. Supine resting transform: smoothly reclines the 22-bone rig onto its back on the mattress/pillow!
    if lay > 0.001 {
        let rot_lay = rx_m(lay * FRAC_PI_2);
        let pivot = Vec3::new(0.0, 0.89, 0.0);
        let target = Vec3::new(0.0, 0.89 * (1.0 - lay) + 0.14 * lay, -0.05 * lay);
        for b in &mut sk.bones {
            b.pos = target + apply(rot_lay, b.pos - pivot);
            b.rot = mul(rot_lay, b.rot);
        }
    }

    // 8. Pack the 22 skinning matrices + metadata for the WebGL skinned character renderer!
    let meta = [
        f32::from(light),
        m.blink.max(lay) as f32,
        hand_poses[0].mode,
        hand_poses[1].mode,
        hand_poses[0].curl,
        hand_poses[1].curl,
        MASK_FULL as f32,
        m.idle_time as f32,
    ];
    sk.push_skinned(skins, at, yaw, meta);

    *muzzle = rig.muzzle;
    torches.extend_from_slice(&rig.torch_flames);
    true
}

pub(super) struct Rig<'a> {
    pub out: &'a mut Vec<f32>,
    pub at: Vec3,
    pub yaw: f64,
    pub head_yaw: f64,
    pub muzzle: Option<Muzzle>,
    pub torch_flames: Vec<TorchFlame>,
}

impl Rig<'_> {
    pub(super) fn world(&self, center: Vec3) -> Vec3 {
        let (s, c) = self.yaw.sin_cos();
        self.at + Vec3::new(c * center.x - s * center.z, center.y, s * center.x + c * center.z)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn part(&mut self, center: Vec3, size: [f32; 3], pitch: f64, roll: f64, taper: f32, layer: u16) {
        let center = self.world(center);
        push_box(self.out, center, self.yaw as f32, size, 0.0, [layer; 3], false);
        let i = self.out.len() - INSTANCE_FLOATS;
        self.out[i + 12] = pitch as f32;
        self.out[i + 13] = roll as f32;
        self.out[i + 14] = taper;
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn round_part(&mut self, center: Vec3, size: [f32; 3], pitch: f64, roll: f64, taper: f32, layer: u16) {
        self.part(center, size, pitch, roll, taper, layer);
        make_round(self.out, Axis::Up, taper);
    }

    pub(super) fn round_link(&mut self, from: Vec3, to: Vec3, mut size: [f32; 3], layer: u16) {
        let delta = to - from;
        size[1] = delta.length() as f32;
        self.round_part((from + to) * 0.5, size, (-delta.z).atan2(-delta.y), 0.0, 0.92, layer);
    }

    /// `held` in the hand at `hand` turned by `pitch`, at `scale` times its size on an avatar.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn held_item(
        &mut self,
        hand: Vec3,
        pitch: f64,
        tip: f64,
        held: ItemId,
        scale: f64,
        view: bool,
        pose: &Pose,
    ) {
        let parts = grip::held_parts(held, hand, pitch, tip, scale, view, pose);
        if matches!(held, item::FLAMETHROWER | item::PAINT_SPRAYER | item::FISHING_ROD) && parts.len() >= 2 {
            let rim = self.world(parts[parts.len() - 1].center);
            let bell = self.world(parts[parts.len() - 2].center);
            let d = rim - bell;
            let len = d.length().max(1e-6);
            let dir = d * (1.0 / len);
            let last = &parts[parts.len() - 1];
            let tip = rim + dir * (f64::from(last.size[1]) * 0.55);
            self.muzzle = Some(Muzzle { tip, dir, bell: last.size[0] });
        } else if held == ItemId::block(crate::block::TORCH) && parts.len() >= 2 {
            let crown = self.world(parts[parts.len() - 1].center);
            let head = self.world(parts[parts.len() - 2].center);
            let d = crown - head;
            let len = d.length().max(1e-6);
            let dir = d * (1.0 / len);
            let last = &parts[parts.len() - 1];
            let tip = crown + dir * (f64::from(last.size[1]) * 0.12);
            self.torch_flames.push(TorchFlame { tip, width: last.size[0] });
        }
        self.model_parts(&parts);
    }

    /// Item-model parts (`grip::held_parts`, `grip::placed_parts`) in the rig's frame.
    pub(super) fn model_parts(&mut self, parts: &[HeldPart]) {
        for p in parts {
            self.part(p.center, p.size, p.pitch, p.roll, 1.0, p.tex[1]);
            let i = self.out.len() - INSTANCE_FLOATS;
            self.out[i + 8..i + 11].copy_from_slice(&p.tex.map(f32::from));
            self.out[i + 3] += p.yaw as f32;
            if let Some(taper) = p.taper {
                make_round(self.out, Axis::Up, taper);
            }
        }
    }
}

pub(super) fn rotate(p: Vec3, pitch: f64) -> Vec3 {
    let (s, c) = pitch.sin_cos();
    Vec3::new(p.x, p.y * c - p.z * s, p.y * s + p.z * c)
}
