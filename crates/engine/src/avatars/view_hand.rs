//! First-person POV sculpted arms and hands: drives the exact same skinned forearm, rolled cuff, leather bracer,
//! anatomical palm and articulated fingers as the third-person avatar (`skeleton.rs`, `avatar-hand.ts`), scaled to
//! [`VIEW_SCALE`] so they look life-size while staying strictly inside the player's body cylinder. No walking bob.

use super::grasp::{self, GraspKind};
use super::grip::{self, apply, mul, rx_m, rz_m, yaw_m};
use super::model::{grip_for, grip_to_hand_rot, rotate, HandPose, Muzzle, Rig, TorchFlame, GRIP_POCKET};
use super::motion::Motion;
use super::skeleton::{
    basis_down, Bone, Skeleton, BIND, CHEST, FOREARM_L, FOREARM_R, GRIP_BARE, GRIP_ITEM, GRIP_TOOL, HAND_L, HAND_R,
    MASK_ARM_L, MASK_ARM_R, UPPER_ARM_L, UPPER_ARM_R,
};
use super::tool_hold::{self, Pose, Stroke};
use crate::item::ItemId;
use crate::math::Vec3;
use std::f64::consts::FRAC_PI_2;

/// First-person POV right (and optional left) skinned arms + held items.
#[allow(clippy::too_many_arguments)]
pub(super) fn push_view_hands(
    out: &mut Vec<f32>,
    skins: &mut Vec<f32>,
    yaw: f64,
    pitch: f64,
    m: &Motion,
    right_item: ItemId,
    left_item: ItemId,
    left_raise: f64,
    light: u8,
) -> (Option<Muzzle>, Option<TorchFlame>, Option<TorchFlame>) {
    let mut sk = Skeleton::bind();
    // Place CHEST cleanly below/behind the POV camera scaled by VIEW_SCALE so no upper-arm blend can ever stretch.
    sk.bones[CHEST] =
        Bone { rot: rx_m(pitch), pos: rotate(Vec3::new(0.0, -0.55, 0.10) * VIEW_SCALE, pitch) }.scaled(VIEW_SCALE);
    let mut mask = MASK_ARM_R;
    let mut grip_l = HandPose { mode: GRIP_BARE, curl: 0.0 };

    let (muzzle, right_torch, grip_r) = solve_right_arm(out, &mut sk, yaw, pitch, m, right_item);
    let left_torch = if left_item != ItemId::NONE {
        mask |= MASK_ARM_L;
        let (lt, gl) = solve_left_arm(out, &mut sk, yaw, pitch, m, left_item, left_raise);
        grip_l = gl;
        lt
    } else {
        None
    };

    let meta =
        [f32::from(light), 0.0, grip_l.mode, grip_r.mode, grip_l.curl, grip_r.curl, mask as f32, m.idle_time as f32];
    sk.push_skinned(skins, Vec3::ZERO, yaw, meta);
    (muzzle, right_torch, left_torch)
}

#[cfg(test)]
pub(super) fn push_view_hand(
    out: &mut Vec<f32>,
    yaw: f64,
    pitch: f64,
    m: &Motion,
    held: ItemId,
) -> (Option<Muzzle>, Option<TorchFlame>) {
    let mut skins = Vec::new();
    let (muzzle, torch, _) = push_view_hands(out, &mut skins, yaw, pitch, m, held, ItemId::NONE, 0.0, 0xf0);
    (muzzle, torch)
}

#[cfg(test)]
pub(super) fn push_view_left_hand(
    out: &mut Vec<f32>,
    yaw: f64,
    pitch: f64,
    m: &Motion,
    held: ItemId,
    raise: f64,
) -> Option<TorchFlame> {
    if held == ItemId::NONE {
        return None;
    }
    let mut sk = Skeleton::bind();
    let (torch, _) = solve_left_arm(out, &mut sk, yaw, pitch, m, held, raise);
    torch
}

fn solve_right_arm(
    out: &mut Vec<f32>,
    sk: &mut Skeleton,
    yaw: f64,
    pitch: f64,
    m: &Motion,
    held: ItemId,
) -> (Option<Muzzle>, Option<TorchFlame>, HandPose) {
    let mut rig = Rig { out, at: Vec3::ZERO, yaw, head_yaw: yaw, muzzle: None, torch_flames: Vec::new() };
    let tool = tool_hold::hold(held).map(|h| h.stroke);
    let stroke = tool.unwrap_or(Stroke::Punch);
    let sweeping = stroke == Stroke::Sweep && m.using > m.mining;
    let mut pose = if sweeping {
        tool_hold::pose(Stroke::Sweep, m.use_phase, m.using)
    } else {
        tool_hold::pose(stroke, m.work_phase, m.mining)
    };
    if stroke == Stroke::Rod {
        pose = pose.with(&m.rod.pose());
        pose.lean += ROD_RISE * pitch.max(0.0);
    }
    let aiming = stroke == Stroke::Aim;
    let push = if sweeping || aiming || stroke == Stroke::Rod { 0.0 } else { m.using * m.use_phase.sin().abs() };
    let brace = if aiming { m.using } else { 0.0 };
    let idle = (1.0 - m.mining).max(0.0) * (1.0 - m.using).max(0.0);
    let breath_y = m.breath.sin() * 0.008 * idle;
    let breath_x = (m.breath * 0.5).cos() * 0.004 * idle;

    let item_hold = held != ItemId::NONE && tool.is_none();
    let near = if stroke == Stroke::Rod { 0.18 } else { 0.09 * f64::from(u8::from(tool.is_some())) };
    let thrust_scale = if item_hold { 0.45 } else { 1.0 };
    let strike_drop = if item_hold { -0.05 * pose.thrust.max(0.0) / 0.15 } else { 0.0 };
    let sweep_x = match stroke {
        Stroke::Axe => 0.24 * pose.sweep,
        Stroke::Sweep => 0.34 * pose.sweep,
        _ => 0.26 * pose.sweep,
    };
    let eff_thrust = pose.thrust * thrust_scale;
    let eff_lift = if item_hold { pose.lift * 0.3 + strike_drop } else { pose.lift };
    let aim_dx = if aiming { -0.03 } else { 0.0 };
    let aim_dy = if aiming { 0.03 } else { 0.0 };
    let rest_y = if stroke == Stroke::Rod { -0.342 } else { -0.291 };
    let hand = Vec3::new(
        0.325 + aim_dx + sweep_x + breath_x - 0.03 * push,
        rest_y + aim_dy + 0.045 * push + eff_lift + 0.04 * eff_thrust + breath_y + 0.012 * brace,
        -0.46 + near - 0.36 * eff_thrust - 0.03 * push + 0.025 * brace,
    ) * VIEW_SCALE;
    let elbow = Vec3::new(
        0.52 + sweep_x * 0.35 + breath_x * 0.5,
        -0.60 + eff_lift * 0.40 - 0.03 * eff_thrust,
        -0.21 - 0.12 * eff_thrust,
    ) * VIEW_SCALE;

    let at = |p: Vec3| rotate(p, pitch);
    let (elbow_p, hand_p) = (at(elbow), at(hand));
    let mut hp = grip_for(held, m.mining);
    if item_hold {
        if let Some(g) = grasp::analyze_item(held, grip::VIEW_GROW, 1.0) {
            let tip = if g.kind == GraspKind::Shaft { 0.22 } else { VIEW_TIP_BACK } + 0.18 * push;
            let item_own = mul(yaw_m(pose.sweep * 0.6), mul(rz_m(pose.roll * 0.5), rx_m(tip + pose.lean * 0.7)));
            let item_rot = mul(rx_m(pitch), item_own);
            let item_center = hand_p + apply(rx_m(pitch), grip::HOLD_OFFSET * VIEW_SCALE);
            let contact_p = item_center + apply(item_rot, g.contact * VIEW_SCALE);
            let hand_basis = mul(item_rot, g.hand_local);
            let wrist_p = contact_p + grasp::wrist_from_contact(&g, hand_basis, VIEW_SCALE);
            let adj_elbow = elbow_p + (wrist_p - hand_p) * 0.45;
            place_pov_arm(sk, UPPER_ARM_R, FOREARM_R, HAND_R, adj_elbow, wrist_p, hand_basis, 1.0);
            rig.held_item(hand_p, pitch, tip, held, VIEW_SCALE, true, &pose);
            hp = HandPose { mode: g.mode, curl: g.curl };
            return (rig.muzzle, rig.torch_flames.pop(), hp);
        }
    }
    let hand_own = match tool {
        Some(s) => {
            let (_, rest_lean, rest_roll) = grip::rest(s, true);
            let twist = if s == Stroke::Rod { 0.74 } else { -0.42 };
            let wrist_lean = if s == Stroke::Dig { 0.35 } else { rest_lean };
            let wrist_swing = if matches!(s, Stroke::Pick | Stroke::Axe) { -pose.swing * 0.75 } else { 0.0 };
            mul(
                yaw_m(pose.sweep),
                mul(
                    rx_m(wrist_lean + pose.lean + wrist_swing + 0.2 * push),
                    mul(rz_m(rest_roll + pose.roll), mul(rz_m(-FRAC_PI_2), rx_m(twist))),
                ),
            )
        }
        None => {
            let q = f64::from(hp.curl);
            let (rest_yaw, rest_pitch, rest_roll) = (-0.64 + 0.38 * q, 0.41 - 0.22 * q, 0.46 - 0.81 * q);
            mul(
                yaw_m(rest_yaw + pose.sweep * 0.90),
                mul(rx_m(rest_pitch + pose.lean * 0.85 + 0.25 * push), rz_m(rest_roll + pose.roll * 0.85)),
            )
        }
    };
    let hand_basis = mul(rx_m(pitch), hand_own);
    place_pov_arm(sk, UPPER_ARM_R, FOREARM_R, HAND_R, elbow_p, hand_p, hand_basis, 1.0);

    let tip = VIEW_TIP_BACK + 0.18 * push;
    let item_anchor = if tool.is_some() { hand_p + apply(hand_basis, GRIP_POCKET * VIEW_SCALE) } else { hand_p };
    rig.held_item(item_anchor, pitch, tip, held, VIEW_SCALE, true, &pose);
    (rig.muzzle, rig.torch_flames.pop(), hp)
}

fn solve_left_arm(
    out: &mut Vec<f32>,
    sk: &mut Skeleton,
    yaw: f64,
    pitch: f64,
    m: &Motion,
    held: ItemId,
    raise: f64,
) -> (Option<TorchFlame>, HandPose) {
    let mut rig = Rig { out, at: Vec3::ZERO, yaw, head_yaw: yaw, muzzle: None, torch_flames: Vec::new() };
    let breath_y = m.breath.sin() * 0.006 * (1.0 - raise);
    let breath_x = (m.breath * 0.5).cos() * 0.003 * (1.0 - raise);
    let at = |p: Vec3| rotate(p, pitch);
    let elbow = Vec3::new(-0.54 + 0.03 * raise, -0.64 + 0.05 * raise, -0.20) * VIEW_SCALE;
    if let Some(hold) = tool_hold::hold(held) {
        let hand = Vec3::new(-0.38 + 0.04 * raise + breath_x, -0.37 + 0.07 * raise + breath_y, -0.40 + 0.03 * raise)
            * VIEW_SCALE;
        let left_lean = -0.24 + 0.14 * raise;
        let left_roll = 0.08;
        let hand_own = mul(rx_m(left_lean), mul(rz_m(left_roll), mul(rz_m(FRAC_PI_2), rx_m(-0.42))));
        let basis = mul(rx_m(pitch), hand_own);
        let (elbow_p, hand_p) = (at(elbow), at(hand));
        place_pov_arm(sk, UPPER_ARM_L, FOREARM_L, HAND_L, elbow_p, hand_p, basis, -1.0);
        let anchor = hand_p + apply(basis, GRIP_POCKET * VIEW_SCALE);
        let pose = Pose { lean: left_lean, roll: left_roll, ..Pose::default() };
        let scale = VIEW_SCALE * LEFT_TORCH_SCALE * hold.size[1] / hold.size[0];
        rig.held_item(anchor, pitch, 0.0, held, scale, false, &pose);
        return (rig.torch_flames.pop(), HandPose { mode: GRIP_TOOL, curl: 1.0 });
    }
    let hand = Vec3::new(-0.37 + 0.05 * raise, -0.43 + 0.09 * raise + breath_y, -0.46 + 0.04 * raise) * VIEW_SCALE;
    let (elbow_p, hand_p) = (at(elbow), at(hand));
    let is_light = crate::held_light::reach(held) > 0.0;
    let size_mult = if is_light { LEFT_LIGHT_SCALE } else { LEFT_ITEM_SCALE };
    let item_scale = VIEW_SCALE * size_mult;
    if let Some(g) = grasp::analyze_item(held, size_mult, -1.0) {
        let tip = if g.kind == GraspKind::Shaft { 0.18 } else { VIEW_TIP_BACK * 0.6 };
        let item_rot = mul(rx_m(pitch), rx_m(tip));
        let item_center = hand_p + apply(rx_m(pitch), grip::HOLD_OFFSET * item_scale);
        let contact_p = item_center + apply(item_rot, g.contact * VIEW_SCALE);
        let hand_basis = mul(item_rot, g.hand_local);
        let wrist_p = contact_p + grasp::wrist_from_contact(&g, hand_basis, VIEW_SCALE);
        let adj_elbow = elbow_p + (wrist_p - hand_p) * 0.45;
        place_pov_arm(sk, UPPER_ARM_L, FOREARM_L, HAND_L, adj_elbow, wrist_p, hand_basis, -1.0);
        rig.held_item(hand_p, pitch, tip, held, item_scale, false, &Pose::default());
        return (rig.torch_flames.pop(), HandPose { mode: g.mode, curl: g.curl });
    }
    let basis = mul(rx_m(pitch), mul(yaw_m(0.34), mul(rx_m(0.18 + 0.30 * raise), rz_m(1.92))));
    place_pov_arm(sk, UPPER_ARM_L, FOREARM_L, HAND_L, elbow_p, hand_p, basis, -1.0);
    rig.held_item(hand_p, pitch, VIEW_TIP_BACK * 0.6, held, item_scale, false, &Pose::default());
    (rig.torch_flames.pop(), HandPose { mode: GRIP_ITEM, curl: 0.65 })
}

/// Places one POV arm's upper-arm, forearm and hand bones scaled by `VIEW_SCALE` so the wrist seats exactly at `hand`
/// and the forearm runs smoothly back toward `elbow` with dorsal orientation matching the hand.
fn place_pov_arm(
    sk: &mut Skeleton,
    ua_i: usize,
    fa_i: usize,
    ha_i: usize,
    elbow: Vec3,
    hand: Vec3,
    hand_basis: super::grip::M3,
    side: f64,
) {
    let dir = hand - elbow;
    let len = dir.length().max(1e-5);
    let fwd = dir * (1.0 / len);
    let fore_len = (BIND[ha_i] - BIND[fa_i]).length() * VIEW_SCALE;
    let upper_len = (BIND[fa_i] - BIND[ua_i]).length() * VIEW_SCALE;
    // Place the elbow exactly `fore_len` behind the wrist along the forearm axis so skinning has zero stretch!
    let true_elbow = hand - fwd * fore_len;
    let true_shoulder = true_elbow - fwd * upper_len;
    let dorsal = apply(hand_basis, Vec3::new(0.0, side, 0.0));
    let arm_rot = basis_down(fwd, dorsal);
    sk.bones[ua_i] = Bone { rot: arm_rot, pos: true_shoulder }.scaled(VIEW_SCALE);
    sk.bones[fa_i] = Bone { rot: arm_rot, pos: true_elbow }.scaled(VIEW_SCALE);
    sk.bones[ha_i] = Bone { rot: grip_to_hand_rot(hand_basis, side), pos: hand }.scaled(VIEW_SCALE);
}

const LEFT_ITEM_SCALE: f64 = 0.78;
const LEFT_LIGHT_SCALE: f64 = 0.56;
const LEFT_TORCH_SCALE: f64 = 0.90;
const ROD_RISE: f64 = 1.0;
pub(super) const VIEW_TIP_BACK: f64 = 0.45;
pub(super) const VIEW_SCALE: f64 = 0.33;
