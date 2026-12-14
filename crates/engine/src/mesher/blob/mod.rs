//! Material-hardness blob tiling for soft natural terrain (`mesher/faces.rs`, presentation only).
//!
//! Hard materials (stone, granite, basalt, sandstone, ores, bricks, concrete, wood, machines) have zero softness
//! (`block::SOFTNESS`) and stay as crisp 90° cubes in the greedy cube mesher. Softer natural materials (dirt/turf,
//! clay/kaolin, sand) round their exposed outer edges and inner creases where they border air or water by relaxing
//! each shared grid corner along the 6-edge surface Laplacian (`LAPLACIAN`) with smooth outward normals
//! (`SMOOTH_NORMAL`), emitted into the chunk's `Shaped::opaque` stream (`KIND_END + axis` seamless world-planar UVs).
//!
//! Invariants:
//! - Any corner touching a hard solid block, machine, log, glass, or shaped building block is pinned to its exact
//!   integer grid coordinate (`[0, 0, 0]`), so soft terrain meets stone and player builds with zero cracks.
//! - Flat interior faces of soft blocks have zero corner displacement and fall back to the greedy cube mesher.
//! - Soft corners bordering water round freely in all 3 axes; `mesher/water.rs` (`emit_shore_overlap`) extends the
//!   water surface into soft shoreline cells so depth testing clips the water cleanly along the curved bank.
//!   Only a 1-block dam vertex where surface water and dry air both sit at `iy = 0` clamps horizontally so water
//!   cannot peek out into dry air.
//! - Corner positions depend only on the 8 cells around `(vx, vy, vz)` inside `pad`, so chunk borders match bit-for-bit.
//!
//! To tune softness per material: `crate::block::soft` (`SOFT_EARTH`, `SOFT_CLAY`, `SOFT_SAND`, `SOFTNESS`), `MAX_DISP` and
//! `CORNER_SCALE` (outer corners only, sets how big a lone soft block stays).

pub use crate::block::SOFTNESS;
use crate::block::{BlockId, AIR, ICE, LIQUID};

use super::shaped::{pack, Shaped, Vert, HIDES, KIND_END};
use super::{pidx, FACES};

/// Hard cap on per-axis vertex displacement (strictly < 0.5 so 1-block features never self-intersect).
const MAX_DISP: f32 = 0.28;
/// Extra scale for outer corners touching a single solid cell (every corner of a lone block, hill tips), which
/// otherwise pull in on all 3 axes and shrink a lone block into a small cube.
const CORNER_SCALE: f32 = 0.5;
/// Waterline kiss offset used only when clamping a thin dry-air dam corner.
const WATERLINE_DROP: f32 = -0.06;

/// Cardinal face normals matching `mesher::FACES` (`+X, -X, +Y, -Y, +Z, -Z`).
const FACE_NORMAL: [[f32; 3]; 6] =
    [[1.0, 0.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0], [0.0, 0.0, -1.0]];

/// Maps cube AO (`0..=3`) onto shaped occlusion (`0..=7`).
const AO_TO_OCC: [u32; 4] = [0, 2, 5, 7];
/// Bit 30 marks rigid non-tree terrain geometry in `shaped` word 0 (matches `mesher/blocks/mod.rs`).
const RIGID_BIT: u32 = 1 << 30;

/// Compile-time Newton-Raphson square root for normalizing `SMOOTH_NORMAL` entries (`x` in `1..=48`).
const fn const_sqrt(x: f32) -> f32 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut g = x * 0.5 + 0.5;
    let mut i = 0;
    while i < 8 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

/// 6-edge surface Laplacian for every 8-cell solid occupancy mask (`bit = ix | iy<<1 | iz<<2`).
/// Flat planes evaluate to `[0, 0, 0]`; convex edges pull inward (`±0.25`); concave creases fillet outward (`±0.25`).
const LAPLACIAN: [[f32; 3]; 256] = {
    let mut lut = [[0.0; 3]; 256];
    let mut occ = 1usize;
    while occ < 255 {
        let mut sx = 0.0;
        let mut sy = 0.0;
        let mut sz = 0.0;
        let mut deg = 0.0;
        let mx0 = occ & 0x55;
        if mx0 != 0 && mx0 != 0x55 {
            sx -= 1.0;
            deg += 1.0;
        }
        let mx1 = occ & 0xAA;
        if mx1 != 0 && mx1 != 0xAA {
            sx += 1.0;
            deg += 1.0;
        }
        let my0 = occ & 0x33;
        if my0 != 0 && my0 != 0x33 {
            sy -= 1.0;
            deg += 1.0;
        }
        let my1 = occ & 0xCC;
        if my1 != 0 && my1 != 0xCC {
            sy += 1.0;
            deg += 1.0;
        }
        let mz0 = occ & 0x0F;
        if mz0 != 0 && mz0 != 0x0F {
            sz -= 1.0;
            deg += 1.0;
        }
        let mz1 = occ & 0xF0;
        if mz1 != 0 && mz1 != 0xF0 {
            sz += 1.0;
            deg += 1.0;
        }
        if deg > 0.0 {
            lut[occ] = [sx / deg, sy / deg, sz / deg];
        }
        occ += 1;
    }
    lut
};

/// Smooth outward unit normal for every 8-cell occupancy mask (`[0, 0, 0]` when symmetric/degenerate).
const SMOOTH_NORMAL: [[f32; 3]; 256] = {
    let mut lut = [[0.0; 3]; 256];
    let mut occ = 1usize;
    while occ < 255 {
        let mut nx = 0.0;
        let mut ny = 0.0;
        let mut nz = 0.0;
        let mut bit = 0usize;
        while bit < 8 {
            if (occ >> bit) & 1 != 0 {
                nx -= if bit & 1 == 0 { -1.0 } else { 1.0 };
                ny -= if bit & 2 == 0 { -1.0 } else { 1.0 };
                nz -= if bit & 4 == 0 { -1.0 } else { 1.0 };
            }
            bit += 1;
        }
        let len = const_sqrt(nx * nx + ny * ny + nz * nz);
        if len > 0.0 {
            lut[occ] = [nx / len, ny / len, nz / len];
        }
        occ += 1;
    }
    lut
};

#[derive(Clone, Copy)]
pub(crate) struct VertexInfo {
    pub off: [f32; 3],
    /// Smooth outward normal, or `[0, 0, 0]` when pinned by a hard neighbour or degenerate (use flat face normal).
    pub normal: [f32; 3],
    /// Count of soft solid cells around this corner (`1..=7`), or `0` when pinned by a hard neighbour.
    pub solid_n: u8,
    pub displaced: bool,
}

/// Computes the smoothed offset and normal for a grid corner from its 8 surrounding cells
/// `cell(ix, iy, iz) -> (block, is_shaped)` for `ix, iy, iz` in `0..2`.
/// Shared by the chunk mesher and `surroundings/grass.rs` so 3D grass tufts match the rendered mesh identically.
pub(crate) fn corner_info(mut cell: impl FnMut(usize, usize, usize) -> (BlockId, bool)) -> VertexInfo {
    let mut occ = 0usize;
    let mut soft_sum = 0.0f32;
    let mut solid_n = 0u8;
    let mut blocks = [AIR; 8];
    let mut lower_dry_air = false;
    let mut lower_surf_water = 0u8;

    for iz in 0..2 {
        for iy in 0..2 {
            for ix in 0..2 {
                let idx = ix | (iy << 1) | (iz << 2);
                let (b, shaped) = cell(ix, iy, iz);
                blocks[idx] = b;
                if !shaped && (b == AIR || LIQUID[b as usize]) {
                    if iy == 0 && b == AIR {
                        lower_dry_air = true;
                    }
                    continue;
                }
                let s = if shaped { 0.0 } else { SOFTNESS[b as usize] };
                if s == 0.0 {
                    return VertexInfo { off: [0.0; 3], normal: [0.0; 3], solid_n: 0, displaced: false };
                }
                occ |= 1 << idx;
                soft_sum += s;
                solid_n += 1;
            }
        }
    }
    if solid_n == 0 || solid_n == 8 {
        return VertexInfo { off: [0.0; 3], normal: [0.0; 3], solid_n: 0, displaced: false };
    }

    let scale = soft_sum / f32::from(solid_n) * if solid_n == 1 { CORNER_SCALE } else { 1.0 };
    let lap = LAPLACIAN[occ];
    let mut off = [
        (lap[0] * scale).clamp(-MAX_DISP, MAX_DISP),
        (lap[1] * scale).clamp(-MAX_DISP, MAX_DISP),
        (lap[2] * scale).clamp(-MAX_DISP, MAX_DISP),
    ];

    // On normal shorelines (soft terrain + water, no dry air at `iy = 0`), `water::emit_shore_overlap` extends the
    // water surface seamlessly into the soft bank, so all corners round freely in 3D. Only clamp a 1-block dam corner
    // where surface water and dry air both touch `iy = 0` (where no overlap water quad can be emitted).
    if lower_dry_air {
        for iz in 0..2 {
            for ix in 0..2 {
                let b_lo = blocks[ix | (iz << 2)];
                let b_hi = blocks[ix | 2 | (iz << 2)];
                if LIQUID[b_lo as usize] && !LIQUID[b_hi as usize] && !HIDES[b_hi as usize] && b_hi != ICE {
                    lower_surf_water |= 1 << (ix | (iz << 1));
                }
            }
        }
        if lower_surf_water != 0 {
            for iz in 0..2 {
                for ix in 0..2 {
                    if lower_surf_water & (1 << (ix | (iz << 1))) != 0 {
                        let sx = if ix == 0 { -1.0 } else { 1.0 };
                        let sz = if iz == 0 { -1.0 } else { 1.0 };
                        if off[0] * sx < 0.0 {
                            off[0] = 0.0;
                        }
                        if off[2] * sz < 0.0 {
                            off[2] = 0.0;
                        }
                        if off[1] < WATERLINE_DROP {
                            off[1] = WATERLINE_DROP;
                        }
                    }
                }
            }
        }
    }

    let displaced = off[0] != 0.0 || off[1] != 0.0 || off[2] != 0.0;
    VertexInfo { off, normal: SMOOTH_NORMAL[occ], solid_n, displaced }
}

/// The rendered offsets of a block's 8 corners (`ix | iy << 1 | iz << 2`), read from `cell(dx, dy, dz)` with each
/// offset from the block in `-1..=1`; `None` when no corner moves (hard or fully buried blocks keep their cube).
pub(crate) fn block_corners(mut cell: impl FnMut(i32, i32, i32) -> (BlockId, bool)) -> Option<[[f32; 3]; 8]> {
    let mut out = [[0.0; 3]; 8];
    let mut moved = false;
    for (k, corner) in out.iter_mut().enumerate() {
        let (cx, cy, cz) = ((k & 1) as i32, ((k >> 1) & 1) as i32, ((k >> 2) & 1) as i32);
        let info = corner_info(|ix, iy, iz| cell(cx + ix as i32 - 1, cy + iy as i32 - 1, cz + iz as i32 - 1));
        moved |= info.displaced;
        *corner = info.off;
    }
    moved.then_some(out)
}

/// Computes the smoothed offset and normal for chunk-local grid corner `(vx, vy, vz)` (each in `0..=32`).
pub(super) fn vertex_info(pad: &[BlockId], shapes: Option<&[u8]>, vx: usize, vy: usize, vz: usize) -> VertexInfo {
    corner_info(|ix, iy, iz| {
        let p = pidx(vx + ix, vy + iy, vz + iz);
        (pad[p], shapes.is_some_and(|s| s[p] != 0))
    })
}

/// Attempts to emit a visible face of a soft block as a smooth blob quad into `out`.
/// Returns `true` when emitted (at least one corner displaced); returns `false` for flat faces so `faces.rs`
/// keeps greedy-merging them as ordinary cubes.
#[allow(clippy::too_many_arguments)]
pub(super) fn try_emit_face(
    pad: &[BlockId],
    shapes: Option<&[u8]>,
    c: [usize; 3],
    face: usize,
    layer: u16,
    paint: u8,
    corner_ao_light: [u32; 4],
    out: &mut Shaped,
) -> bool {
    let (d, sign, u, v_axis) = FACES[face];
    let plane_offset = usize::from(sign > 0);
    let base = [c[0] - 1, c[1] - 1, c[2] - 1];
    let mut coords = [[0usize; 3]; 4];
    let mut infos = [VertexInfo { off: [0.0; 3], normal: [0.0; 3], solid_n: 0, displaced: false }; 4];
    let mut any_displaced = false;

    for (i, (du, dv)) in [(0, 0), (1, 0), (1, 1), (0, 1)].into_iter().enumerate() {
        let mut vc = base;
        vc[d] += plane_offset;
        vc[u] += du;
        vc[v_axis] += dv;
        coords[i] = vc;
        let info = vertex_info(pad, shapes, vc[0], vc[1], vc[2]);
        any_displaced |= info.displaced;
        infos[i] = info;
    }

    if !any_displaced {
        return false;
    }

    let fallback_n = FACE_NORMAL[face];
    let kind = KIND_END + d as u32;
    let packed_layer = (layer & 0x7FF) | (u16::from(paint & 31) << 11);
    let mut verts = [[0u32; 3]; 4];
    let mut bright = [0u32; 4];
    let mut disp2 = [0.0f32; 4];

    for i in 0..4 {
        let info = infos[i];
        let n = if info.normal[0] == 0.0 && info.normal[1] == 0.0 && info.normal[2] == 0.0 {
            fallback_n
        } else {
            info.normal
        };
        let ao = corner_ao_light[i] & 3;
        let light = (corner_ao_light[i] >> 2) as u8;
        // Hard-pinned seams keep crisp voxel AO; smoothed soft slopes replace dark 90-degree corner AO with gentle
        // curvature shading so diagonal hillsides never get dark pothole dimples at concave inner corners.
        let occ = if info.solid_n == 0 {
            AO_TO_OCC[ao as usize]
        } else {
            let smooth_occ = match info.solid_n {
                1..=4 => 7,
                5 | 6 => 6,
                _ => 5,
            };
            AO_TO_OCC[ao as usize].max(smooth_occ)
        };
        let mut v = pack(&Vert {
            cell: [coords[i][0] as i32, coords[i][1] as i32, coords[i][2] as i32],
            off: info.off,
            normal: n,
            u: 0.0,
            kind,
            occlusion: occ,
            light,
            layer: 0,
        });
        v[0] |= RIGID_BIT;
        verts[i] = v;
        bright[i] = occ * 8 + u32::from((light & 15).max(light >> 4));
        disp2[i] = info.off[0] * info.off[0] + info.off[1] * info.off[1] + info.off[2] * info.off[2];
    }

    // Prefer splitting across the bevel diagonal on rounded corners (keeps corners convex instead of spiked),
    // falling back to the brighter AO/light diagonal when both diagonals are symmetric.
    let diff02 = (disp2[0] - disp2[2]).abs();
    let diff13 = (disp2[1] - disp2[3]).abs();
    let flip =
        if (diff02 - diff13).abs() > 0.005 { diff02 > diff13 } else { bright[0] + bright[2] < bright[1] + bright[3] };

    let quad = if flip { [verts[1], verts[2], verts[3], verts[0]] } else { verts };
    out.packed(false, quad, packed_layer);
    true
}

/// The 4 top-face corner offsets `[(0,0), (1,0), (0,1), (1,1)]` in `(x, z)` for the ground block directly beneath
/// chunk-local air cell `(x, y, z)`, plus whether any corner is displaced.
pub(super) fn top_corners(
    pad: &[BlockId],
    shapes: Option<&[u8]>,
    x: usize,
    y: usize,
    z: usize,
) -> ([[f32; 3]; 4], bool) {
    let below = pad[pidx(x + 1, y, z + 1)];
    if SOFTNESS[below as usize] == 0.0 {
        return ([[0.0; 3]; 4], false);
    }
    let c00 = vertex_info(pad, shapes, x, y, z);
    let c10 = vertex_info(pad, shapes, x + 1, y, z);
    let c01 = vertex_info(pad, shapes, x, y, z + 1);
    let c11 = vertex_info(pad, shapes, x + 1, y, z + 1);
    let any = c00.displaced || c10.displaced || c01.displaced || c11.displaced;
    ([c00.off, c10.off, c01.off, c11.off], any)
}

/// Bilinear interpolation of a 3D offset across the 4 corners `[(0,0), (1,0), (0,1), (1,1)]` at `(fx, fz)`.
#[inline]
pub(super) fn bilerp3(c: &[[f32; 3]; 4], fx: f32, fz: f32) -> [f32; 3] {
    std::array::from_fn(|k| {
        let a = c[0][k] + (c[1][k] - c[0][k]) * fx;
        let b = c[2][k] + (c[3][k] - c[2][k]) * fx;
        a + (b - a) * fz
    })
}

#[cfg(test)]
mod tests;
