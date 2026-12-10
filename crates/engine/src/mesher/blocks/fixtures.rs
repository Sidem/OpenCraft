//! 3D chunk-meshed flat wall ladders and 1×2 doors (`mesher/blocks`), emitted into the chunk's
//! rigid `Shaped` stream so they carry crisp depth, handles, hinges, rungs, and zero per-frame CPU cost.

use crate::block::{self, tex, BlockId, SOLID};
use crate::shape::{self, dir_face, to_local};

use super::{neighbor_pidx, rot_normal, vert, Ctx, P2};

impl Ctx<'_> {
    /// Emits all six faces of a box `[r0..r1, y0..y1, b0..b1]` in `(r, y, b)` space with an explicit
    /// texture `layer` and `light` byte.
    #[allow(clippy::too_many_arguments)]
    fn emit_tex_box(
        &mut self,
        dir: u8,
        r0: f32,
        y0: f32,
        b0: f32,
        r1: f32,
        y1: f32,
        b1: f32,
        layer: u16,
        cutout: bool,
        light: u8,
    ) {
        type TexFace = ([[f32; 3]; 4], [[f32; 2]; 4], [f32; 3]);
        let faces: [TexFace; 6] = [
            (
                [[r0, y0, b0], [r1, y0, b0], [r1, y1, b0], [r0, y1, b0]],
                [[r0, 1.0 - y0], [r1, 1.0 - y0], [r1, 1.0 - y1], [r0, 1.0 - y1]],
                [0.0, 0.0, -1.0],
            ),
            (
                [[r1, y0, b1], [r0, y0, b1], [r0, y1, b1], [r1, y1, b1]],
                [[1.0 - r1, 1.0 - y0], [1.0 - r0, 1.0 - y0], [1.0 - r0, 1.0 - y1], [1.0 - r1, 1.0 - y1]],
                [0.0, 0.0, 1.0],
            ),
            (
                [[r1, y0, b0], [r1, y0, b1], [r1, y1, b1], [r1, y1, b0]],
                [[b0, 1.0 - y0], [b1, 1.0 - y0], [b1, 1.0 - y1], [b0, 1.0 - y1]],
                [1.0, 0.0, 0.0],
            ),
            (
                [[r0, y0, b1], [r0, y0, b0], [r0, y1, b0], [r0, y1, b1]],
                [[1.0 - b1, 1.0 - y0], [1.0 - b0, 1.0 - y0], [1.0 - b0, 1.0 - y1], [1.0 - b1, 1.0 - y1]],
                [-1.0, 0.0, 0.0],
            ),
            (
                [[r0, y1, b0], [r1, y1, b0], [r1, y1, b1], [r0, y1, b1]],
                [[r0, 1.0 - b0], [r1, 1.0 - b0], [r1, 1.0 - b1], [r0, 1.0 - b1]],
                [0.0, 1.0, 0.0],
            ),
            (
                [[r0, y0, b1], [r1, y0, b1], [r1, y0, b0], [r0, y0, b0]],
                [[r0, b1], [r1, b1], [r1, b0], [r0, b0]],
                [0.0, -1.0, 0.0],
            ),
        ];
        let layer = layer & 0x7FF;
        for (ryb, uvs, n_ryb) in faces {
            let n = rot_normal(dir, n_ryb[0], n_ryb[1], n_ryb[2]);
            let pts = ryb.map(|[r, y, b]| {
                let (x, z) = to_local(dir, r, b);
                [x, y, z]
            });
            let q = std::array::from_fn(|i| vert(self.cell, pts[i], n, uvs[i], 7, light));
            self.out.packed(cutout, q, layer);
        }
    }
}

/// Emits a flat 3D wooden ladder pressed against wall `DIRS[dir]` (`b ∈ [0.89, 1.0]`).
pub(super) fn emit_ladder(mut ctx: Ctx<'_>, s: u8) {
    let dir = shape::ladder_dir(s).unwrap_or_else(|| infer_ladder_dir(&ctx));
    let light = ctx.light[ctx.p];
    // Left and right vertical side stiles (rails), offset slightly from the wall.
    ctx.emit_tex_box(dir, 0.11, 0.0, 0.89, 0.21, 1.0, 0.97, tex::PLANKS, false, light);
    ctx.emit_tex_box(dir, 0.79, 0.0, 0.89, 0.89, 1.0, 0.97, tex::PLANKS, false, light);
    // Four evenly spaced hardwood rungs spanning between the two rails.
    for k in 0..4 {
        let ym = 0.125 + k as f32 * 0.25;
        ctx.emit_tex_box(dir, 0.21, ym - 0.038, 0.90, 0.79, ym + 0.038, 0.96, tex::HANDLE, false, light);
    }
    // Iron mounting cleats anchoring the rails flush against the wall.
    for ym in [0.27, 0.73] {
        ctx.emit_tex_box(dir, 0.12, ym - 0.03, 0.97, 0.20, ym + 0.03, 1.0, tex::MAT_GUNMETAL, false, light);
        ctx.emit_tex_box(dir, 0.80, ym - 0.03, 0.97, 0.88, ym + 0.03, 1.0, tex::MAT_GUNMETAL, false, light);
    }
}

/// Emits a flat 1×2 architectural door (wood species or riveted iron), closed across the jamb or
/// swung 90° open against the hinge edge.
pub(super) fn emit_door(mut ctx: Ctx<'_>, s: u8) {
    let (dir, upper, single) = match shape::door_part(s) {
        Some((d, u)) => (d, u, false),
        None => {
            let below = block::is_door(ctx.pad[ctx.p - P2]);
            let above = block::is_door(ctx.pad[ctx.p + P2]);
            if below {
                (0, true, false)
            } else if above {
                (0, false, false)
            } else {
                (0, false, true)
            }
        }
    };
    let open = block::is_open_door(ctx.b);
    let iron = block::is_iron_door(ctx.b);
    let (frame_tex, panel_tex) = block::door_material_tex(ctx.b);
    let light = door_light(&ctx, dir);

    // Fixed doorframe / jamb around the doorway opening (`b ∈ [0.78, 1.0]`).
    ctx.emit_tex_box(dir, 0.0, 0.0, 0.78, 0.07, 1.0, 1.0, frame_tex, false, light);
    ctx.emit_tex_box(dir, 0.93, 0.0, 0.78, 1.0, 1.0, 1.0, frame_tex, false, light);
    if upper || single {
        ctx.emit_tex_box(dir, 0.07, 0.93, 0.78, 0.93, 1.0, 1.0, frame_tex, false, light);
    }
    if !upper {
        let sill = if iron { tex::MAT_GUNMETAL } else { frame_tex };
        ctx.emit_tex_box(dir, 0.07, 0.0, 0.78, 0.93, 0.04, 1.0, sill, false, light);
    }

    // Maps leaf coordinates `(u ∈ [0.07..0.93], y, t ∈ [-0.055..0.055])` to closed or 90° swung-open cell coords.
    let mut leaf = |u0: f32, y0: f32, t0: f32, u1: f32, y1: f32, t1: f32, layer: u16, cutout: bool| {
        if open {
            let r0 = 0.125 + t0;
            let r1 = 0.125 + t1;
            let b0 = (0.89 - (u1 - 0.07)).max(0.01);
            let b1 = (0.89 - (u0 - 0.07)).min(0.99);
            ctx.emit_tex_box(dir, r0, y0, b0, r1, y1, b1, layer, cutout, light);
        } else {
            ctx.emit_tex_box(dir, u0, y0, 0.89 + t0, u1, y1, 0.89 + t1, layer, cutout, light);
        }
    };

    let y_bot = if upper { 0.0 } else { 0.04 };
    let y_top = if upper || single { 0.93 } else { 1.0 };

    // Outer stiles of the door leaf.
    leaf(0.07, y_bot, -0.055, 0.18, y_top, 0.055, frame_tex, false);
    leaf(0.82, y_bot, -0.055, 0.93, y_top, 0.055, frame_tex, false);

    if iron {
        emit_iron_leaf(&mut leaf, upper, single, y_bot, y_top, frame_tex, panel_tex);
    } else {
        emit_wood_leaf(&mut leaf, upper, single, y_bot, y_top, frame_tex, panel_tex);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_wood_leaf(
    leaf: &mut impl FnMut(f32, f32, f32, f32, f32, f32, u16, bool),
    upper: bool,
    single: bool,
    y_bot: f32,
    y_top: f32,
    frame_tex: u16,
    panel_tex: u16,
) {
    if !upper && !single {
        // Lower half of 1×2 wooden door: bottom rail, lock rail, twin recessed timber panels, hinge & brass handle.
        leaf(0.18, y_bot, -0.055, 0.82, 0.16, 0.055, frame_tex, false);
        leaf(0.18, 0.84, -0.055, 0.82, y_top, 0.055, frame_tex, false);
        leaf(0.18, 0.16, -0.028, 0.82, 0.84, 0.028, panel_tex, false);
        leaf(0.47, 0.16, -0.046, 0.53, 0.84, 0.046, frame_tex, false);
        // Iron hinge strap.
        leaf(0.07, 0.22, -0.066, 0.24, 0.30, 0.066, tex::MAT_GUNMETAL, false);
        // Brass escutcheon & lever/knob handle at waist height.
        leaf(0.81, 0.84, -0.068, 0.89, 0.98, 0.068, tex::MAT_BRASS, false);
        leaf(0.75, 0.89, -0.105, 0.87, 0.94, 0.105, tex::MAT_BRASS, false);
    } else if upper {
        // Upper half of 1×2 wooden door: middle rail, top rail, 4-pane mullioned window & upper iron hinge.
        leaf(0.18, 0.0, -0.055, 0.82, 0.11, 0.055, frame_tex, false);
        leaf(0.18, 0.80, -0.055, 0.82, y_top, 0.055, frame_tex, false);
        // 2×2 wooden mullions + thin glazed pane.
        leaf(0.475, 0.11, -0.040, 0.525, 0.80, 0.040, frame_tex, false);
        leaf(0.18, 0.43, -0.040, 0.82, 0.48, 0.040, frame_tex, false);
        leaf(0.18, 0.11, -0.012, 0.82, 0.80, 0.012, tex::GLASS, true);
        // Upper iron hinge strap.
        leaf(0.07, 0.68, -0.066, 0.24, 0.76, 0.066, tex::MAT_GUNMETAL, false);
    } else {
        // Compact standalone 1×1 legacy door fallback.
        leaf(0.18, y_bot, -0.055, 0.82, 0.16, 0.055, frame_tex, false);
        leaf(0.18, 0.80, -0.055, 0.82, y_top, 0.055, frame_tex, false);
        leaf(0.18, 0.16, -0.028, 0.82, 0.80, 0.028, panel_tex, false);
        leaf(0.07, 0.20, -0.066, 0.23, 0.28, 0.066, tex::MAT_GUNMETAL, false);
        leaf(0.07, 0.70, -0.066, 0.23, 0.78, 0.066, tex::MAT_GUNMETAL, false);
        leaf(0.76, 0.46, -0.105, 0.88, 0.54, 0.105, tex::MAT_BRASS, false);
    }
}

#[allow(clippy::too_many_arguments)]
fn emit_iron_leaf(
    leaf: &mut impl FnMut(f32, f32, f32, f32, f32, f32, u16, bool),
    upper: bool,
    single: bool,
    y_bot: f32,
    y_top: f32,
    frame_tex: u16,
    panel_tex: u16,
) {
    if !upper && !single {
        // Lower armored steel door half with cross-rib, heavy hinge and forged iron lever.
        leaf(0.18, y_bot, -0.055, 0.82, 0.16, 0.055, frame_tex, false);
        leaf(0.18, 0.84, -0.055, 0.82, y_top, 0.055, frame_tex, false);
        leaf(0.18, 0.16, -0.032, 0.82, 0.84, 0.032, panel_tex, false);
        leaf(0.18, 0.46, -0.050, 0.82, 0.54, 0.050, frame_tex, false);
        leaf(0.07, 0.20, -0.070, 0.26, 0.30, 0.070, frame_tex, false);
        leaf(0.75, 0.88, -0.105, 0.88, 0.95, 0.105, tex::MAT_METAL, false);
    } else if upper {
        // Upper steel door half with barred viewport grille and upper heavy hinge.
        leaf(0.18, 0.0, -0.055, 0.82, 0.22, 0.055, frame_tex, false);
        leaf(0.18, 0.78, -0.055, 0.82, y_top, 0.055, frame_tex, false);
        // Three steel grille bars across open viewport.
        for ym in [0.34, 0.50, 0.66] {
            leaf(0.18, ym - 0.025, -0.026, 0.82, ym + 0.025, 0.026, frame_tex, false);
        }
        leaf(0.47, 0.22, -0.030, 0.53, 0.78, 0.030, frame_tex, false);
        leaf(0.07, 0.68, -0.070, 0.26, 0.78, 0.070, frame_tex, false);
    } else {
        leaf(0.18, y_bot, -0.055, 0.82, 0.16, 0.055, frame_tex, false);
        leaf(0.18, 0.80, -0.055, 0.82, y_top, 0.055, frame_tex, false);
        leaf(0.18, 0.16, -0.032, 0.82, 0.80, 0.032, panel_tex, false);
        leaf(0.76, 0.46, -0.105, 0.88, 0.54, 0.105, tex::MAT_METAL, false);
    }
}

/// Infers wall attachment direction for a legacy unshaped ladder (`shape == 0`) from adjacent solid blocks.
fn infer_ladder_dir(ctx: &Ctx<'_>) -> u8 {
    for dir in 0..4u8 {
        let nb: BlockId = ctx.pad[neighbor_pidx(ctx.p, dir_face(dir) as usize)];
        if SOLID[nb as usize] && !block::is_door(nb) {
            return dir;
        }
    }
    0
}

/// Brightest light across the door cell and the two doorway air cells in front and behind it.
fn door_light(ctx: &Ctx<'_>, dir: u8) -> u8 {
    let f_back = dir_face(dir) as usize;
    let f_front = f_back ^ 1;
    let a = ctx.light[ctx.p];
    let b = ctx.light[neighbor_pidx(ctx.p, f_back)];
    let c = ctx.light[neighbor_pidx(ctx.p, f_front)];
    let sky = (a & 15).max(b & 15).max(c & 15);
    let blk = (a >> 4).max(b >> 4).max(c >> 4);
    sky | (blk << 4)
}

/// Emits a slim, auto-connecting 3D split-rail pasture fence matching `PASTURE_GATE`'s thin profile:
/// a 0.16 m central timber post with plank cap plus twin horizontal rails extending toward every
/// adjacent fence, Pasture Gate, railing, door, or solid wall.
pub(super) fn emit_wood_fence(mut ctx: Ctx<'_>) {
    let light = ctx.light[ctx.p];
    // Slim central log post + slightly overhanging hardwood cap (zero coplanar faces with rails).
    ctx.emit_tex_box(0, 0.42, 0.0, 0.42, 0.58, 0.94, 0.58, tex::LOG_SIDE, false, light);
    ctx.emit_tex_box(0, 0.41, 0.94, 0.41, 0.59, 0.99, 0.59, tex::PLANKS, false, light);
    // Twin slim horizontal rails extending smoothly from the post to every connected neighbour edge.
    for dir in 0..4u8 {
        let nb = ctx.pad[neighbor_pidx(ctx.p, dir_face(dir) as usize)];
        if block::connects_wood_fence(nb) {
            ctx.emit_tex_box(dir, 0.455, 0.25, 0.58, 0.545, 0.37, 1.0, tex::PLANKS, false, light);
            ctx.emit_tex_box(dir, 0.455, 0.64, 0.58, 0.545, 0.76, 1.0, tex::PLANKS, false, light);
        }
    }
}
