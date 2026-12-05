//! Coarse distant terrain mesh past the loaded render distance (GFX-FAR, presentation only).
//! Samples `WorldGen::height_at` and `biome_at` on two concentric grids around a snapped centre
//! (mid ring step 16 out to 512 blocks, outer ring step 32 out to 1152 blocks) so distant mountain
//! ranges show on the horizon without loading chunks. Never touches core state, saves or the hash.

use wasm_bindgen::prelude::*;

use crate::worldgen::{Biome, WorldGen, SEA_LEVEL};
use crate::Game;

const ROCK_LEVEL: i32 = 165;
const SNOW_LEVEL: i32 = 196;

#[wasm_bindgen]
impl Game {
    /// Builds coarse distant terrain triangles outside `inner_blocks` around snapped `(center_x, center_z)`:
    /// 9 floats per vertex `(x, y, z, nx, ny, nz, r, g, b)`, 6 vertices per cell.
    pub fn far_terrain_mesh(&self, center_x: i32, center_z: i32, inner_blocks: f32) -> Vec<f32> {
        build_far_mesh(self.sim.world.generator(), center_x, center_z, inner_blocks)
    }
}

pub(crate) fn build_far_mesh(gen: &WorldGen, cx: i32, cz: i32, inner_blocks: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(64_000 * 9);
    // Mid ring: step 16, half-extent 512 (64×64 cells), skipping inside loaded chunks.
    emit_ring(gen, cx, cz, 16, 32, inner_blocks.max(64.0), None, &mut out);
    // Outer ring: step 32, half-extent 1152 (72×72 cells), skipping inside mid ring.
    emit_ring(gen, cx, cz, 32, 36, 0.0, Some(512), &mut out);
    out
}

#[allow(clippy::too_many_arguments)]
fn emit_ring(
    gen: &WorldGen,
    cx: i32,
    cz: i32,
    step: i32,
    half_cells: i32,
    inner_rad: f32,
    skip_box: Option<i32>,
    out: &mut Vec<f32>,
) {
    let side = (half_cells * 2 + 1) as usize;
    let mut ys = vec![0f32; side * side];
    let mut cols = vec![[0f32; 3]; side * side];
    let inner_sq = (inner_rad - step as f32 * 1.25).max(0.0).powi(2);
    let skirt_sq = (inner_rad + step as f32 * 1.5).powi(2);

    // 1. Sample heights and biome colours once per grid vertex.
    for gz in 0..side {
        let wz = cz + (gz as i32 - half_cells) * step;
        for gx in 0..side {
            let wx = cx + (gx as i32 - half_cells) * step;
            let idx = gz * side + gx;
            let h = gen.height_at(wx, wz);
            let water = h <= SEA_LEVEL;
            let mut y = if water { SEA_LEVEL as f32 + 0.85 } else { h as f32 + 0.5 };
            let dx = (wx - cx) as f32;
            let dz = (wz - cz) as f32;
            // Drop the inner overlap edge slightly so loaded chunks always win the depth buffer cleanly.
            if inner_rad > 0.0 && dx * dx + dz * dz < skirt_sq {
                y -= 1.6;
            }
            ys[idx] = y;
            cols[idx] = if water { [0.16, 0.42, 0.66] } else { biome_colour(gen.biome_at(wx, wz, h), h) };
        }
    }

    // 2. Compute smooth normals on the grid and tint steep alpine slopes rocky grey.
    let mut norms = vec![[0f32, 1.0, 0.0]; side * side];
    let inv_2s = 1.0 / (2.0 * step as f32);
    for gz in 0..side {
        let zm = gz.saturating_sub(1);
        let zp = (gz + 1).min(side - 1);
        for gx in 0..side {
            let xm = gx.saturating_sub(1);
            let xp = (gx + 1).min(side - 1);
            let idx = gz * side + gx;
            let dhx = (ys[gz * side + xp] - ys[gz * side + xm]) * inv_2s;
            let dhz = (ys[zp * side + gx] - ys[zm * side + gx]) * inv_2s;
            let len = (dhx * dhx + 1.0 + dhz * dhz).sqrt();
            let ny = 1.0 / len;
            norms[idx] = [-dhx / len, ny, -dhz / len];
            if ny < 0.78 && ys[idx] > SEA_LEVEL as f32 + 3.0 {
                let rock = ((0.78 - ny) / 0.25).clamp(0.0, 1.0);
                let c = &mut cols[idx];
                c[0] += (0.48 - c[0]) * rock;
                c[1] += (0.50 - c[1]) * rock;
                c[2] += (0.52 - c[2]) * rock;
            }
        }
    }

    // 3. Emit two CCW triangles per visible cell outside the inner cutout.
    let cells = side - 1;
    for gz in 0..cells {
        let wz0 = cz + (gz as i32 - half_cells) * step;
        let cz_mid = wz0 + step / 2 - cz;
        for gx in 0..cells {
            let wx0 = cx + (gx as i32 - half_cells) * step;
            let cx_mid = wx0 + step / 2 - cx;
            if let Some(b) = skip_box {
                if cx_mid.abs() < b && cz_mid.abs() < b {
                    continue;
                }
            }
            if inner_sq > 0.0 && ((cx_mid * cx_mid + cz_mid * cz_mid) as f32) < inner_sq {
                continue;
            }
            let i00 = gz * side + gx;
            let i10 = i00 + 1;
            let i01 = i00 + side;
            let i11 = i01 + 1;
            let x0 = wx0 as f32;
            let x1 = (wx0 + step) as f32;
            let z0 = wz0 as f32;
            let z1 = (wz0 + step) as f32;
            let push = |out: &mut Vec<f32>, x: f32, z: f32, i: usize| {
                let n = norms[i];
                let c = cols[i];
                out.extend_from_slice(&[x, ys[i], z, n[0], n[1], n[2], c[0], c[1], c[2]]);
            };
            push(out, x0, z0, i00);
            push(out, x0, z1, i01);
            push(out, x1, z1, i11);
            push(out, x0, z0, i00);
            push(out, x1, z1, i11);
            push(out, x1, z0, i10);
        }
    }
}

fn biome_colour(b: Biome, h: i32) -> [f32; 3] {
    if h >= SNOW_LEVEL {
        return [0.88, 0.91, 0.96];
    }
    if h >= ROCK_LEVEL {
        return [0.50, 0.52, 0.55];
    }
    if h <= SEA_LEVEL + 2 {
        return [0.76, 0.70, 0.52]; // beach sand
    }
    match b {
        Biome::Plains | Biome::Lowlands => [0.36, 0.56, 0.22],
        Biome::Woodland | Biome::BambooForest => [0.27, 0.48, 0.19],
        Biome::Boreal | Biome::Redwoods => [0.22, 0.40, 0.22],
        Biome::Savanna => [0.54, 0.56, 0.24],
        Biome::Desert => [0.78, 0.69, 0.46],
        Biome::Highlands => [0.38, 0.48, 0.29],
        Biome::BasaltFields => [0.26, 0.27, 0.30],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_mesh_produces_valid_horizon_ring() {
        let gen = WorldGen::new(42);
        let mesh = build_far_mesh(&gen, 0, 0, 256.0);
        assert!(mesh.len() > 9 * 6 * 1000 && mesh.len().is_multiple_of(9 * 6), "unexpected mesh len {}", mesh.len());
        for v in mesh.chunks_exact(9) {
            let nlen = (v[3] * v[3] + v[4] * v[4] + v[5] * v[5]).sqrt();
            assert!((nlen - 1.0).abs() < 1e-3, "normal not unit: {nlen}");
            assert!(v[4] > 0.0, "terrain normal must face upward");
        }
    }
}
