//! Moving torch flames (presentation only): emits dedicated living flame billboards (`kind` around `4.5`, decoded
//! in `web/src/render/fire.ts`) for handheld torches in both first-person hands, 3rd-person/co-op avatars
//! (`Avatars::torch_flames`), and nearby placed `block::TORCH` blocks (`world.glows()`). Handheld flames lean
//! smoothly into player movement, camera turns and ambient wind so carrying a torch feels alive.

use std::f64::consts::{PI, TAU};

use super::placed_torch::torch_flame_offset;
use super::{push_emitter, MAX_FIRE_HALOS};
use crate::block;
use crate::chunk::CHUNK_SIZE;
use crate::halos::HALO_FLOATS;
use crate::math::{anim_cos, anim_sin, hash3, sort_small_by_key, Vec3};
use crate::Game;

/// Nearest placed torches that receive an animated GLSL flame (farther ones keep their warm halo).
const MAX_PLACED_FLAMES: usize = 64;
/// Distance (blocks) within which placed torches emit an animated moving flame.
const PLACED_FLAME_RANGE: f64 = 48.0;
/// Base `kind` value for realistic torch flames in `web/src/render/fire.ts` (`lean = kind - 4.5`).
const TORCH_FLAME_KIND: f32 = 4.5;

#[derive(Default)]
pub(super) struct TorchFlameState {
    prev_yaw: f64,
    has_prev_yaw: bool,
    pub lean: f32,
}

impl Game {
    /// Emits animated torch flames and warm glow halos for every rendered handheld torch (left/right hand, 1st and
    /// 3rd person) plus nearby placed `block::TORCH` blocks.
    pub(super) fn write_hand_and_placed_torches(&mut self, dt: f32, eye: Vec3, time: f64) {
        let yaw = if self.strategy.active() || self.third_person.active() {
            self.strategy.render_yaw
        } else {
            self.body().yaw
        };
        let r = self.reading_here();
        let wind_ms = f64::from(r.wind()) * 0.01;
        let wind_rad = f64::from(r.wind_from()).to_radians();
        // Downwind vector (0° north = -z, 90° east = +x, so blowing from `wind_rad` pushes toward (-sin, cos)).
        let (wx, wz) = (-wind_rad.sin() * wind_ms, wind_rad.cos() * wind_ms);
        let (sy, cy) = yaw.sin_cos();
        let wind_right = wx * cy + wz * sy;

        // Smooth motion + turn lag for first-person held torches.
        let dyaw = if self.fire_view.hand_torch.has_prev_yaw && dt > 1e-4 {
            ((yaw - self.fire_view.hand_torch.prev_yaw + PI).rem_euclid(TAU) - PI) / f64::from(dt)
        } else {
            0.0
        };
        self.fire_view.hand_torch.prev_yaw = yaw;
        self.fire_view.hand_torch.has_prev_yaw = true;
        let vel = self.body().vel;
        let move_right = -(vel.x * cy + vel.z * sy);
        let target_lean = (wind_right * 0.032 + move_right * 0.085 - dyaw * 0.14).clamp(-0.62, 0.62) as f32;
        let k = 1.0 - (-11.0 * dt).exp();
        self.fire_view.hand_torch.lean += (target_lean - self.fire_view.hand_torch.lean) * k;
        let held_lean = self.fire_view.hand_torch.lean;
        let placed_lean = (wind_right * 0.042).clamp(-0.38, 0.38) as f32;

        // 1. Handheld torches (first-person right/left hands and 3rd-person/co-op avatars).
        for t in &self.avatars.torch_flames {
            let width = (t.width * 3.8).clamp(0.046, 0.28);
            let height = (t.width * 4.5).clamp(0.058, 0.36);
            let lean = if t.first_person { held_lean } else { placed_lean };
            let flicker = 0.90
                + 0.06 * (anim_sin(time * 11.3 + f64::from(t.seed)) as f32)
                + 0.04 * (anim_cos(time * 19.7 + f64::from(t.seed) * 2.1) as f32);
            // Seat the flame base slightly inside the glowing ember crown so it wraps cleanly around the coals.
            let base = t.rel - Vec3::new(0.0, f64::from(height) * 0.12, 0.0);
            push_emitter(&mut self.fire_view.emitters, base, width, height, t.seed, 0.96, TORCH_FLAME_KIND + lean);
            if self.fire_view.halos.len() < MAX_FIRE_HALOS * HALO_FLOATS {
                let halo_at = t.rel + Vec3::new(0.0, f64::from(height) * 0.24, 0.0);
                let (radius, strength) = if t.first_person {
                    ((width * 1.85).clamp(0.075, 0.17), 0.36 * flicker)
                } else {
                    (0.55, 0.62 * flicker)
                };
                self.fire_view.halos.extend_from_slice(&[
                    halo_at.x as f32,
                    halo_at.y as f32,
                    halo_at.z as f32,
                    radius,
                    1.0,
                    0.56,
                    0.18,
                    strength,
                ]);
            }
        }

        // 2. Nearby placed floor and wall torches from the render cache's glow list: animated moving flame on top.
        let max_d2 = PLACED_FLAME_RANGE * PLACED_FLAME_RANGE;
        let chunk_reach = PLACED_FLAME_RANGE + f64::from(CHUNK_SIZE);
        let mut near: Vec<(u32, Vec3, f32)> = Vec::new();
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
                let rel = cell.as_vec3() + torch_flame_offset(b) - eye;
                let d2 = rel.x * rel.x + rel.y * rel.y + rel.z * rel.z;
                if d2 <= max_d2 {
                    let seed = (hash3(313, cell.x, cell.y, cell.z) % 1000) as f32 * 0.1;
                    near.push(((d2 * 4.0) as u32, rel, seed));
                }
            }
        }
        if near.len() > MAX_PLACED_FLAMES {
            sort_small_by_key(&mut near, |x| x.0);
            near.truncate(MAX_PLACED_FLAMES);
        }
        for (d2q, rel, seed) in near {
            let dist = (f64::from(d2q) * 0.25).sqrt();
            let fade = ((PLACED_FLAME_RANGE - dist) / 8.0).clamp(0.0, 1.0) as f32;
            push_emitter(
                &mut self.fire_view.emitters,
                rel,
                0.30,
                0.38,
                seed,
                0.96 * fade,
                TORCH_FLAME_KIND + placed_lean,
            );
        }
    }
}
