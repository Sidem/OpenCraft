//! 3D placed torches (presentation only): draws nearby floor torches (`block::TORCH`) and wall-mounted sconce torches
//! (`block::WALL_TORCH_N..=WALL_TORCH_W`) from `world.glows()` using the shared 14-part frontier torch model
//! (`item_models/fire.rs`) plus a forged iron wall sconce bracket for wall mounts. Also provides each torch's exact
//! cell-local flame anchor (`torch_flame_offset`, shared with `hand_torch.rs` and `halos.rs`) and slim aim/outline
//! hitbox (`torch_hit_boxes`, for `interaction.rs`).

use std::f64::consts::{FRAC_PI_2, PI};

use crate::block::{self, tex, BlockId};
use crate::chunk::CHUNK_SIZE;
use crate::factory::{make_round, push_box, Axis, Form, INSTANCE_FLOATS};
use crate::hitbox::Boxes;
use crate::item::ItemId;
use crate::item_models;
use crate::math::{sort_small_by_key, Vec3};
use crate::physics::Aabb;
use crate::Game;

/// Distance (blocks) within which placed torches draw their full 3D model (farther ones keep their warm halo).
const FAR: f64 = 96.0;
/// Cap on simultaneous 3D placed torch models per frame so massive torch halls stay fast.
const MAX_MODELS: usize = 256;

/// Scale of a floor-standing torch model (`0.779 * 0.84 ≈ 0.65` blocks tall, base at `y = 0`).
const FLOOR_SCALE: f64 = 0.84;
/// Scale of a wall-mounted torch model (`0.779 * 0.78 ≈ 0.61` blocks long).
const WALL_SCALE: f64 = 0.78;
/// Outward lean of a wall-mounted torch away from its supporting wall, radians (~25°).
const WALL_LEAN: f64 = -0.44;
/// Grip offset on `TORCH_MODEL` where the forged iron sconce ring clamps the shaft.
const WALL_GRIP_Y: f64 = -0.195;
/// Canonical wall-mount pivot relative to cell centre (wall at `+Z`, torch leans toward `-Z`).
const WALL_PIVOT: Vec3 = Vec3::new(0.0, -0.06, 0.32);

/// Yaw turning canonical `+Z` (wall side) onto wall `dir` (`0` N `-Z`, `1` E `+X`, `2` S `+Z`, `3` W `-X`).
fn wall_yaw(dir: u8) -> f64 {
    match dir & 3 {
        0 => PI,
        1 => -FRAC_PI_2,
        2 => 0.0,
        _ => FRAC_PI_2,
    }
}

/// Rotates a canonical cell-centre-relative vector `(x, y, z)` by `yaw` (matching `box-glsl.ts`).
fn turn_y(v: Vec3, yaw: f64) -> Vec3 {
    let (s, c) = yaw.sin_cos();
    Vec3::new(c * v.x - s * v.z, v.y, s * v.x + c * v.z)
}

/// Exact cell-local offset (in `[0..1]³`) of the glowing ember crown where the moving flame rises for torch `b`.
pub(crate) fn torch_flame_offset(b: BlockId) -> Vec3 {
    let Some(dir) = block::wall_torch_dir(b) else {
        // Floor torch: pommel bottom at y = 0, crown at y = (0.437 + 0.320) * FLOOR_SCALE ≈ 0.636.
        return Vec3::new(0.5, 0.62, 0.5);
    };
    let (sp, cp) = WALL_LEAN.sin_cos();
    let dy = (0.320 - WALL_GRIP_Y) * WALL_SCALE;
    let local = Vec3::new(0.0, WALL_PIVOT.y + dy * cp, WALL_PIVOT.z + dy * sp);
    let turned = turn_y(local, wall_yaw(dir));
    Vec3::new(0.5 + turned.x, 0.5 + turned.y - 0.02, 0.5 + turned.z)
}

/// Slim aim & selection-outline hitbox in cell-local `[0..1]³` coordinates for a floor or wall torch.
pub(crate) fn torch_hit_boxes(b: BlockId) -> Option<Boxes> {
    if !block::is_torch(b) {
        return None;
    }
    let aabb = match block::wall_torch_dir(b) {
        None => Aabb { min: Vec3::new(0.35, 0.0, 0.35), max: Vec3::new(0.65, 0.72, 0.65) },
        Some(0) => Aabb { min: Vec3::new(0.35, 0.20, 0.0), max: Vec3::new(0.65, 0.86, 0.44) },
        Some(1) => Aabb { min: Vec3::new(0.56, 0.20, 0.35), max: Vec3::new(1.0, 0.86, 0.65) },
        Some(2) => Aabb { min: Vec3::new(0.35, 0.20, 0.56), max: Vec3::new(0.65, 0.86, 1.0) },
        Some(_) => Aabb { min: Vec3::new(0.0, 0.20, 0.35), max: Vec3::new(0.44, 0.86, 0.65) },
    };
    Boxes::from_aabbs(&[aabb])
}

impl Game {
    /// Emits 3D models for nearby placed floor and wall-mounted torches into `self.instances` (lit by `light_boxes`).
    pub(crate) fn write_placed_torches(&mut self, eye: Vec3) {
        let max_d2 = FAR * FAR;
        let chunk_reach = FAR + f64::from(CHUNK_SIZE);
        let mut near: Vec<(u32, Vec3, BlockId)> = Vec::new();
        for (chunk, cells) in self.sim.world.glows() {
            let mid = Vec3::new(f64::from(chunk.x), f64::from(chunk.y), f64::from(chunk.z)) * f64::from(CHUNK_SIZE)
                + Vec3::new(1.0, 1.0, 1.0) * (f64::from(CHUNK_SIZE) * 0.5)
                - eye;
            if mid.length() > chunk_reach {
                continue;
            }
            for &(cell, b) in cells {
                if !block::is_torch(b) {
                    continue;
                }
                let c = cell.as_vec3() + Vec3::new(0.5, 0.5, 0.5) - eye;
                let d2 = c.x * c.x + c.y * c.y + c.z * c.z;
                if d2 <= max_d2 {
                    near.push(((d2 * 4.0) as u32, c, b));
                }
            }
        }
        if near.len() > MAX_MODELS {
            sort_small_by_key(&mut near, |x| x.0);
            near.truncate(MAX_MODELS);
        }
        let parts = item_models::parts(ItemId::block(block::TORCH));
        for (_, centre, b) in near {
            match block::wall_torch_dir(b) {
                None => push_floor_torch(&mut self.instances, centre, parts),
                Some(dir) => push_wall_torch(&mut self.instances, centre, dir, parts),
            }
        }
    }
}

fn push_floor_torch(out: &mut Vec<f32>, cell_centre: Vec3, parts: &[item_models::Part]) {
    // Forged iron floor socket resting flush on y = 0.
    let foot = cell_centre + Vec3::new(0.0, -0.5 + 0.018, 0.0);
    push_box(out, foot, 0.0, [0.135, 0.036, 0.135], 0.0, [tex::MAT_GUNMETAL; 3], false);
    make_round(out, Axis::Up, 0.85);
    let base_y = -0.5 + 0.437 * FLOOR_SCALE;
    for p in parts {
        let pos = cell_centre
            + Vec3::new(
                f64::from(p.center[0]) * FLOOR_SCALE,
                base_y + f64::from(p.center[1]) * FLOOR_SCALE,
                f64::from(p.center[2]) * FLOOR_SCALE,
            );
        let size = p.size.map(|s| (f64::from(s) * FLOOR_SCALE) as f32);
        push_box(out, pos, p.yaw, size, 0.0, p.tex, false);
        if let Form::Round(axis, taper) = p.form {
            make_round(out, axis, taper);
        }
    }
}

fn push_wall_torch(out: &mut Vec<f32>, cell_centre: Vec3, dir: u8, parts: &[item_models::Part]) {
    let yaw = wall_yaw(dir);
    let yaw_f = yaw as f32;
    let push_local =
        |out: &mut Vec<f32>, local: Vec3, size: [f32; 3], pitch: f32, tex: [u16; 3], taper: Option<f32>| {
            let pos = cell_centre + turn_y(local, yaw);
            push_box(out, pos, yaw_f, size, 0.0, tex, false);
            let i = out.len() - INSTANCE_FLOATS;
            out[i + 12] = pitch;
            if let Some(t) = taper {
                make_round(out, Axis::Up, t);
            }
        };
    // Forged iron wall mounting plate + brass studs + horizontal bracket arm + sconce collar ring.
    push_local(out, Vec3::new(0.0, -0.06, 0.478), [0.13, 0.28, 0.044], 0.0, [tex::MAT_GUNMETAL; 3], None);
    push_local(out, Vec3::new(0.0, 0.03, 0.452), [0.036, 0.036, 0.022], 0.0, [tex::MAT_BRASS; 3], None);
    push_local(out, Vec3::new(0.0, -0.15, 0.452), [0.036, 0.036, 0.022], 0.0, [tex::MAT_BRASS; 3], None);
    push_local(out, Vec3::new(0.0, -0.06, 0.395), [0.042, 0.042, 0.145], 0.0, [tex::MAT_GUNMETAL; 3], None);
    push_local(
        out,
        Vec3::new(0.0, WALL_PIVOT.y + 0.01, WALL_PIVOT.z - 0.005),
        [0.125, 0.056, 0.125],
        WALL_LEAN as f32,
        [tex::MAT_GUNMETAL; 3],
        Some(1.06),
    );

    // Angled 3D frontier torch seated inside the iron sconce collar.
    let (sp, cp) = WALL_LEAN.sin_cos();
    let lean_f = WALL_LEAN as f32;
    for p in parts {
        let dx = f64::from(p.center[0]) * WALL_SCALE;
        let dy = (f64::from(p.center[1]) - WALL_GRIP_Y) * WALL_SCALE;
        let dz = f64::from(p.center[2]) * WALL_SCALE;
        let local = Vec3::new(WALL_PIVOT.x + dx, WALL_PIVOT.y + dy * cp - dz * sp, WALL_PIVOT.z + dy * sp + dz * cp);
        let size = p.size.map(|s| (f64::from(s) * WALL_SCALE) as f32);
        let taper = match p.form {
            Form::Round(_, t) => Some(t),
            _ => None,
        };
        push_local(out, local, size, lean_f, p.tex, taper);
    }
}
