//! 22-bone human skeleton, 3×4 affine skinning math, and 2-bone analytical IK for the surveyor avatar.
//! Bind pose is 1.80 m tall, feet at y = 0, facing -Z, +X right, +Y up; `web/src/render/avatar-geo.ts` mirrors `BIND`.
//! Each rendered avatar packs `BONE_COUNT * 12 + META_FLOATS` floats (`AVATAR_FLOATS`) as zero-copy GPU bone rows.

use super::grip::{apply, mul, rx_m, rz_m, yaw_m, M3};
use crate::math::Vec3;

pub const BONE_COUNT: usize = 22;
/// Metadata floats appended after the 22 × 12 bone-row floats:
/// `[light, blink, grip_l, grip_r, curl_l, curl_r, part_mask, wind_phase]`.
pub const META_FLOATS: usize = 8;
pub const AVATAR_FLOATS: usize = BONE_COUNT * 12 + META_FLOATS;

/// Part-visibility bitmask in `meta[6]`: body+head+legs, left arm+hand, right arm+hand.
pub const MASK_BODY: u32 = 1;
pub const MASK_ARM_L: u32 = 2;
pub const MASK_ARM_R: u32 = 4;
pub const MASK_FULL: u32 = MASK_BODY | MASK_ARM_L | MASK_ARM_R;

/// Hand grip modes in `meta[2..4]`, matching `avatar-shaders.ts`.
pub const GRIP_BARE: f32 = 0.0;
pub const GRIP_ITEM: f32 = 1.0;
pub const GRIP_TOOL: f32 = 2.0;
pub const GRIP_PINCH: f32 = 3.0;

pub const PELVIS: usize = 0;
pub const SPINE: usize = 1;
pub const CHEST: usize = 2;
pub const NECK: usize = 3;
pub const HEAD: usize = 4;
pub const HAIR_TAIL: usize = 5;
pub const SCARF_TAIL: usize = 6;
pub const UPPER_ARM_L: usize = 7;
pub const FOREARM_L: usize = 8;
pub const HAND_L: usize = 9;
pub const UPPER_ARM_R: usize = 10;
pub const FOREARM_R: usize = 11;
pub const HAND_R: usize = 12;
pub const THIGH_L: usize = 13;
pub const SHIN_L: usize = 14;
pub const FOOT_L: usize = 15;
pub const TOE_L: usize = 16;
pub const THIGH_R: usize = 17;
pub const SHIN_R: usize = 18;
pub const FOOT_R: usize = 19;
pub const TOE_R: usize = 20;
pub const SKIRT_BACK: usize = 21;

/// Bind-pose joint origins (metres, feet on y = 0, facing -Z). Keep synced with `BIND` in `web/src/render/avatar-geo.ts`.
pub const BIND: [Vec3; BONE_COUNT] = [
    Vec3::new(0.000, 0.940, 0.000),   // 0 Pelvis
    Vec3::new(0.000, 1.070, 0.000),   // 1 Spine
    Vec3::new(0.000, 1.240, 0.000),   // 2 Chest
    Vec3::new(0.000, 1.430, 0.000),   // 3 Neck
    Vec3::new(0.000, 1.545, 0.000),   // 4 Head (eyes at 1.655, crown at 1.80)
    Vec3::new(0.000, 1.560, 0.095),   // 5 HairTail
    Vec3::new(-0.045, 1.400, 0.105),  // 6 ScarfTail
    Vec3::new(-0.205, 1.385, 0.005),  // 7 UpperArmL
    Vec3::new(-0.220, 1.115, 0.015),  // 8 ForearmL
    Vec3::new(-0.215, 0.865, 0.005),  // 9 HandL
    Vec3::new(0.205, 1.385, 0.005),   // 10 UpperArmR
    Vec3::new(0.220, 1.115, 0.015),   // 11 ForearmR
    Vec3::new(0.215, 0.865, 0.005),   // 12 HandR
    Vec3::new(-0.095, 0.920, 0.000),  // 13 ThighL
    Vec3::new(-0.098, 0.495, -0.005), // 14 ShinL
    Vec3::new(-0.098, 0.090, 0.008),  // 15 FootL
    Vec3::new(-0.098, 0.032, -0.105), // 16 ToeL
    Vec3::new(0.095, 0.920, 0.000),   // 17 ThighR
    Vec3::new(0.098, 0.495, -0.005),  // 18 ShinR
    Vec3::new(0.098, 0.090, 0.008),   // 19 FootR
    Vec3::new(0.098, 0.032, -0.105),  // 20 ToeR
    Vec3::new(0.000, 0.900, 0.025),   // 21 SkirtBack
];

pub const ID3: M3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// Rigid (or uniformly scaled) 3D bone transform `(rot, pos)` in rig-local or camera-relative space.
#[derive(Clone, Copy)]
pub struct Bone {
    pub rot: M3,
    pub pos: Vec3,
}

impl Bone {
    pub fn identity(pos: Vec3) -> Self {
        Self { rot: ID3, pos }
    }

    /// Child bone positioned at `parent.pos + parent.rot * offset` with orientation `parent.rot * local_rot`.
    pub fn child(self, offset: Vec3, local_rot: M3) -> Self {
        Self { rot: mul(self.rot, local_rot), pos: self.pos + apply(self.rot, offset) }
    }

    /// Transforms a point in this bone's local space (relative to its joint origin) into the parent/world frame.
    pub fn point(self, local: Vec3) -> Vec3 {
        self.pos + apply(self.rot, local)
    }

    /// Scales the rotation part uniformly (used for 1st-person POV hands so the same mesh fits inside the body cylinder).
    pub fn scaled(self, s: f64) -> Self {
        let r = self.rot;
        Self {
            rot: [
                [r[0][0] * s, r[0][1] * s, r[0][2] * s],
                [r[1][0] * s, r[1][1] * s, r[1][2] * s],
                [r[2][0] * s, r[2][1] * s, r[2][2] * s],
            ],
            pos: self.pos,
        }
    }
}

/// Complete posed skeleton in rig-local space (before rig yaw and camera-relative translation `at`).
pub struct Skeleton {
    pub bones: [Bone; BONE_COUNT],
}

impl Skeleton {
    pub fn bind() -> Self {
        let mut bones = [Bone::identity(Vec3::ZERO); BONE_COUNT];
        for i in 0..BONE_COUNT {
            bones[i] = Bone::identity(BIND[i]);
        }
        Self { bones }
    }

    /// Packs the 22 skinning matrices (transformed by `yaw` and `at`) plus 8 metadata floats into `out`.
    pub fn push_skinned(&self, out: &mut Vec<f32>, at: Vec3, yaw: f64, meta: [f32; META_FLOATS]) {
        let root_r = yaw_m(yaw);
        out.reserve(AVATAR_FLOATS);
        for (i, b) in self.bones.iter().enumerate() {
            let r = mul(root_r, b.rot);
            let p = at + apply(root_r, b.pos);
            // Skinning matrix M = (R, P - R * BIND[i]) stored as 3 row-major vec4s for `dot(row, vec4(v, 1))`.
            let t = p - apply(r, BIND[i]);
            out.extend_from_slice(&[
                r[0][0] as f32,
                r[0][1] as f32,
                r[0][2] as f32,
                t.x as f32,
                r[1][0] as f32,
                r[1][1] as f32,
                r[1][2] as f32,
                t.y as f32,
                r[2][0] as f32,
                r[2][1] as f32,
                r[2][2] as f32,
                t.z as f32,
            ]);
        }
        out.extend_from_slice(&meta);
    }
}

/// Builds a right-handed Euler matrix `yaw_m(yaw) * rx_m(pitch) * rz_m(roll)` (all radians, local -Z forward).
pub fn euler_yxz(yaw: f64, pitch: f64, roll: f64) -> M3 {
    mul(yaw_m(yaw), mul(rx_m(pitch), rz_m(roll)))
}

/// Orthonormal basis whose `-Y` axis points along `dir` (unit), with `+X` aligned as closely as possible to `right_hint`.
/// Used to orient downward-pointing bind-pose limbs (thigh, shin, upper arm, forearm) seamlessly along solved joints.
pub fn basis_down(dir: Vec3, right_hint: Vec3) -> M3 {
    let len = dir.length().max(1e-6);
    let neg_y = dir * (1.0 / len);
    let y = neg_y * -1.0;
    let proj = right_hint - y * dot(right_hint, y);
    let x = if proj.length() > 1e-4 {
        proj * (1.0 / proj.length())
    } else {
        let fb = if y.x.abs() < 0.9 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::new(0.0, 0.0, 1.0) };
        let f = fb - y * dot(fb, y);
        f * (1.0 / f.length())
    };
    let z = cross(x, y);
    [[x.x, y.x, z.x], [x.y, y.y, z.y], [x.z, y.z, z.z]]
}

/// Analytical 2-bone IK: returns the middle joint (knee or elbow) connecting `root` to `target` with segment lengths
/// `len1`, `len2`, bending toward `pole_dir` (e.g., `-Z` forward for knees, `+Z` backward for elbows).
pub fn solve_two_bone(root: Vec3, target: Vec3, len1: f64, len2: f64, pole_dir: Vec3) -> Vec3 {
    let d = target - root;
    let max_reach = (len1 + len2) * 0.996;
    let min_reach = (len1 - len2).abs() + 0.02;
    let dist = d.length().clamp(min_reach, max_reach);
    let fwd = if d.length() > 1e-6 { d * (1.0 / d.length()) } else { Vec3::new(0.0, -1.0, 0.0) };
    let along = (len1 * len1 + dist * dist - len2 * len2) / (2.0 * dist);
    let perp = (len1 * len1 - along * along).max(0.0).sqrt();
    let p = pole_dir - fwd * dot(pole_dir, fwd);
    let pole = if p.length() > 1e-5 { p * (1.0 / p.length()) } else { Vec3::new(0.0, 0.0, -1.0) };
    root + fwd * along + pole * perp
}

pub fn dot(a: Vec3, b: Vec3) -> f64 {
    a.x * b.x + a.y * b.y + a.z * b.z
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}
