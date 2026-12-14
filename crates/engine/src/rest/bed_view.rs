//! 3D sculpted 2×1×1 bed renderer (presentation only; nothing here changes the core).
//! Draws every nearby placed `block::BED` (`world.loaded_beds`) as a cozy frontier timber-and-wool bed: four dark
//! timber posts with finial caps, plank headboard & footboard, slatted frame, plush wool mattress, angled linen
//! pillow, folded linen sheet cuff, and warm terracotta quilt blanket. Legacy 1×1 `SLAB_B2` beds scale to fit 1 cell.

use std::f32::consts::FRAC_PI_2;

use crate::block::tex;
use crate::factory::{push_box, DIRS, INSTANCE_FLOATS};
use crate::math::Vec3;
use crate::Game;

/// Distance (blocks) within which placed beds draw their full 3D model.
const FAR: f64 = 112.0;

/// One box part of the canonical 2×1×1 bed (local origin at ground center of the 2-cell footprint, `-Z` toward head).
struct BedPart {
    pos: [f64; 3],
    size: [f32; 3],
    pitch: f32,
    tex: u16,
}

const BED_PARTS: &[BedPart] = &[
    // 4 dark-wood corner posts + finial caps.
    BedPart { pos: [-0.40, 0.48, -0.89], size: [0.09, 0.96, 0.09], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.40, 0.48, -0.89], size: [0.09, 0.96, 0.09], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [-0.40, 0.98, -0.89], size: [0.115, 0.055, 0.115], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.40, 0.98, -0.89], size: [0.115, 0.055, 0.115], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [-0.40, 0.30, 0.89], size: [0.09, 0.60, 0.09], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.40, 0.30, 0.89], size: [0.09, 0.60, 0.09], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [-0.40, 0.62, 0.89], size: [0.11, 0.045, 0.11], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.40, 0.62, 0.89], size: [0.11, 0.045, 0.11], pitch: 0.0, tex: tex::TORCH_WOOD },
    // Bedframe side rails and slatted plank base.
    BedPart { pos: [-0.40, 0.22, 0.0], size: [0.06, 0.15, 1.78], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.40, 0.22, 0.0], size: [0.06, 0.15, 1.78], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.0, 0.21, 0.0], size: [0.78, 0.08, 1.72], pitch: 0.0, tex: tex::PLANKS },
    // Tall sculpted headboard & lower footboard panels + top rails.
    BedPart { pos: [0.0, 0.55, -0.89], size: [0.74, 0.66, 0.055], pitch: 0.0, tex: tex::PLANKS },
    BedPart { pos: [0.0, 0.90, -0.89], size: [0.84, 0.08, 0.085], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.0, 0.22, -0.89], size: [0.76, 0.14, 0.07], pitch: 0.0, tex: tex::TORCH_WOOD },
    BedPart { pos: [0.0, 0.36, 0.89], size: [0.74, 0.32, 0.055], pitch: 0.0, tex: tex::PLANKS },
    BedPart { pos: [0.0, 0.54, 0.89], size: [0.84, 0.07, 0.085], pitch: 0.0, tex: tex::TORCH_WOOD },
    // Plush cream wool mattress (top at y = 0.46).
    BedPart { pos: [0.0, 0.36, 0.0], size: [0.78, 0.20, 1.72], pitch: 0.0, tex: tex::WOOL_FLEECE },
    // Plump pillow angled gently against the headboard.
    BedPart { pos: [0.0, 0.51, -0.63], size: [0.64, 0.13, 0.34], pitch: 0.18, tex: tex::LINEN },
    // Warm terracotta quilt blanket draping slightly over the mattress sides + crisp folded linen cuff.
    BedPart { pos: [0.0, 0.425, 0.24], size: [0.83, 0.14, 1.24], pitch: 0.0, tex: tex::TERRACOTTA },
    BedPart { pos: [0.0, 0.475, -0.34], size: [0.84, 0.075, 0.18], pitch: 0.0, tex: tex::LINEN },
];

impl Game {
    /// Emits 3D sculpted models for all placed beds within `FAR` of `eye` into `self.instances` (lit by `light_boxes`).
    pub(crate) fn write_beds(&mut self, eye: Vec3) {
        let beds = self.sim.world.loaded_beds(eye, FAR);
        for (pos, dir, legacy_single) in beds {
            let step = DIRS[(dir & 3) as usize].as_vec3();
            let mid = if legacy_single {
                pos.as_vec3() + Vec3::new(0.5, 0.0, 0.5) - eye
            } else {
                pos.as_vec3() + Vec3::new(0.5, 0.0, 0.5) + step * 0.5 - eye
            };
            if mid.length() > FAR {
                continue;
            }
            let yaw = (dir & 3) as f32 * FRAC_PI_2;
            let (s, c) = f64::from(yaw).sin_cos();
            let z_scale = if legacy_single { 0.5 } else { 1.0 };
            for p in BED_PARTS {
                let lx = p.pos[0];
                let lz = p.pos[2] * z_scale;
                let world_off = Vec3::new(c * lx - s * lz, p.pos[1], s * lx + c * lz);
                let size = [p.size[0], p.size[1], p.size[2] * z_scale as f32];
                push_box(&mut self.instances, mid + world_off, yaw, size, 0.0, [p.tex; 3], true);
                if p.pitch != 0.0 {
                    let i = self.instances.len() - INSTANCE_FLOATS;
                    self.instances[i + 12] = p.pitch;
                }
            }
        }
    }
}
